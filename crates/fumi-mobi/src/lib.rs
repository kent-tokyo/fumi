//! MOBI, AZW and AZW3 (KF8) to EPUB conversion for the fumi reader.
//!
//! [`to_epub`] reads a DRM-free Mobipocket or Kindle book and repacks it as
//! an EPUB 3: KF8 books (AZW3, and the KF8 half of combined MOBI files) are
//! rebuilt from their skeleton and fragment tables with links, styles,
//! images, fonts and the table of contents; older MOBI 6 books are split at
//! their page breaks with `filepos` links and `recindex` images resolved.

#![forbid(unsafe_code)]

mod index;
mod kf8;
mod mobi6;
mod package;
mod text;

use index::be32;

/// Error reading a book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Not a PalmDB `BOOKMOBI` / `TEXtREAd` file.
    NotMobi,
    /// The book is encrypted (DRM).
    Encrypted,
    /// Text compression this reader does not know.
    UnsupportedCompression(u16),
    /// The file is damaged or truncated.
    Malformed(&'static str),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotMobi => f.write_str("not a MOBI / AZW3 book"),
            Error::Encrypted => f.write_str("the book is protected by DRM"),
            Error::UnsupportedCompression(c) => write!(f, "unsupported text compression {c}"),
            Error::Malformed(m) => write!(f, "malformed MOBI: {m}"),
        }
    }
}

impl std::error::Error for Error {}

/// Whether `bytes` look like a Mobipocket / Kindle book (PalmDB type
/// `BOOKMOBI` or `TEXtREAd`).
pub fn is_mobi(bytes: &[u8]) -> bool {
    matches!(bytes.get(60..68), Some(b"BOOKMOBI") | Some(b"TEXtREAd"))
}

/// Decompresses one PalmDOC (LZ77) compressed record, as used by plain
/// PalmDOC (`TEXtREAd`) e-books.
#[must_use]
pub fn palmdoc_decompress(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() * 2);
    text::palmdoc(data, &mut out);
    out
}

/// The PalmDB records of a file.
fn records(bytes: &[u8]) -> Result<Vec<&[u8]>, Error> {
    if !is_mobi(bytes) {
        return Err(Error::NotMobi);
    }
    let n = bytes
        .get(76..78)
        .map(|b| usize::from(u16::from_be_bytes([b[0], b[1]])))
        .ok_or(Error::Malformed("record list"))?;
    let offsets: Vec<usize> = (0..n).map(|i| be32(bytes, 78 + 8 * i) as usize).collect();
    // Records follow each other; overlapping ones would multiply the text.
    if offsets.windows(2).any(|w| w[1] < w[0]) {
        return Err(Error::Malformed("record list out of order"));
    }
    let mut out = Vec::with_capacity(n);
    for (i, &start) in offsets.iter().enumerate() {
        let end = offsets.get(i + 1).copied().unwrap_or(bytes.len());
        out.push(
            bytes
                .get(start..end.max(start).min(bytes.len()))
                .ok_or(Error::Malformed("record outside the file"))?,
        );
    }
    if out.is_empty() {
        return Err(Error::Malformed("no records"));
    }
    Ok(out)
}

/// The fields of a record-0 style header used here.
#[derive(Debug, Clone, Default)]
pub(crate) struct Header {
    /// Index of this header's record.
    pub base: usize,
    pub compression: u16,
    pub text_records: usize,
    pub encryption: u16,
    pub has_mobi: bool,
    pub utf8: bool,
    pub version: u32,
    pub full_name: String,
    pub first_resource: u32,
    pub huff_offset: u32,
    pub huff_count: u32,
    pub extra_flags: u16,
    pub fdst: u32,
    pub fdst_count: u32,
    pub ncx: u32,
    pub skel: u32,
    pub frag: u32,
    pub exth: Vec<(u32, Vec<u8>)>,
}

pub(crate) const NULL: u32 = 0xFFFF_FFFF;

impl Header {
    fn parse(rec: &[u8], base: usize) -> Result<Header, Error> {
        if rec.len() < 16 {
            return Err(Error::Malformed("short header"));
        }
        let u16_at = |at: usize| {
            rec.get(at..at + 2)
                .map_or(0, |b| u16::from_be_bytes([b[0], b[1]]))
        };
        let mut h = Header {
            base,
            compression: u16_at(0),
            text_records: usize::from(u16_at(8)),
            encryption: u16_at(12),
            first_resource: NULL,
            fdst: NULL,
            ncx: NULL,
            skel: NULL,
            frag: NULL,
            ..Header::default()
        };
        if rec.get(16..20) != Some(b"MOBI") {
            return Ok(h);
        }
        h.has_mobi = true;
        let len = be32(rec, 20) as usize;
        h.utf8 = be32(rec, 28) == 65001;
        h.version = be32(rec, 0x68);
        let name_off = be32(rec, 0x54) as usize;
        let name_len = be32(rec, 0x58) as usize;
        if let Some(n) = rec.get(name_off..name_off.saturating_add(name_len)) {
            h.full_name = decode(n, h.utf8);
        }
        h.first_resource = be32(rec, 0x6C);
        h.huff_offset = be32(rec, 0x70);
        h.huff_count = be32(rec, 0x74);
        if len >= 0xE4 && h.version >= 5 && rec.len() >= 0xF4 {
            h.extra_flags = u16_at(0xF2);
        }
        if len + 16 >= 0xF8 {
            h.ncx = be32(rec, 0xF4);
        }
        if h.version >= 8 {
            h.fdst = be32(rec, 0xC0);
            h.fdst_count = be32(rec, 0xC4);
            if h.fdst_count <= 1 {
                h.fdst = NULL;
            }
            h.frag = be32(rec, 0xF8);
            h.skel = be32(rec, 0xFC);
        }
        if be32(rec, 0x80) & 0x40 != 0 {
            let at = 16 + len;
            if rec.get(at..at + 4) == Some(b"EXTH") {
                let count = be32(rec, at + 8) as usize;
                let mut p = at + 12;
                for _ in 0..count {
                    let kind = be32(rec, p);
                    let size = be32(rec, p + 4) as usize;
                    if size < 8 {
                        break;
                    }
                    if let Some(d) = rec.get(p + 8..p + size) {
                        h.exth.push((kind, d.to_vec()));
                    }
                    p += size;
                }
            }
        }
        Ok(h)
    }

    pub(crate) fn exth(&self, kind: u32) -> impl Iterator<Item = &[u8]> {
        self.exth
            .iter()
            .filter(move |(k, _)| *k == kind)
            .map(|(_, v)| v.as_slice())
    }

    fn exth_u32(&self, kind: u32) -> Option<u32> {
        self.exth(kind)
            .next()
            .filter(|v| v.len() >= 4)
            .map(|v| be32(v, 0))
    }

    /// A record index relative to this header, if set.
    pub(crate) fn rel(&self, index: u32) -> Option<usize> {
        (index != NULL).then(|| self.base + index as usize)
    }
}

/// The most text one book may expand to.
pub(crate) const MAX_TEXT: usize = 256 << 20;

/// The decompressed text of the book that `h` heads.
pub(crate) fn book_text(records: &[&[u8]], h: &Header) -> Result<Vec<u8>, Error> {
    if h.encryption != 0 {
        return Err(Error::Encrypted);
    }
    let mut huff = None;
    if h.compression == 17480 {
        let first = h
            .rel(h.huff_offset)
            .ok_or(Error::Malformed("no HUFF record"))?;
        let huff_rec = records
            .get(first)
            .ok_or(Error::Malformed("no HUFF record"))?;
        let cdics: Vec<&[u8]> = (1..(h.huff_count as usize).min(records.len()))
            .filter_map(|i| records.get(first + i).copied())
            .collect();
        huff = Some(text::Huff::new(huff_rec, &cdics)?);
    } else if h.compression != 1 && h.compression != 2 {
        return Err(Error::UnsupportedCompression(h.compression));
    }
    let mut out = Vec::new();
    for i in 1..=h.text_records {
        let Some(rec) = records.get(h.base + i) else {
            break;
        };
        let rec = &rec[..rec.len() - text::trailing_size(rec, h.extra_flags)];
        match (&mut huff, h.compression) {
            (Some(huff), _) => huff.unpack(rec, &mut out, 0)?,
            (None, 2) => text::palmdoc(rec, &mut out),
            _ => out.extend_from_slice(rec),
        }
        if out.len() > MAX_TEXT {
            return Err(Error::Malformed("the text is too large"));
        }
    }
    Ok(out)
}

/// The PDF inside a Kindle "Print Replica" book (AZW4): its text is a
/// `%MOP` table followed by the PDF. `None` for other books.
#[must_use]
pub fn print_replica(bytes: &[u8]) -> Option<Vec<u8>> {
    let records = records(bytes).ok()?;
    let header = Header::parse(records.first()?, 0).ok()?;
    // Look at the first text record before unpacking the whole book (PalmDOC
    // compression leaves this ASCII as it is).
    if !records.get(1)?.starts_with(b"%MOP") {
        return None;
    }
    let text = book_text(&records, &header).ok()?;
    if !text.starts_with(b"%MOP") {
        return None;
    }
    let start = text.windows(5).position(|w| w == b"%PDF-")?;
    let end = text.windows(5).rposition(|w| w == b"%%EOF")? + 5;
    Some(text.get(start..end)?.to_vec())
}

/// Decodes UTF-8 or Windows-1252 text.
pub(crate) fn decode(bytes: &[u8], utf8: bool) -> String {
    if utf8 {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    bytes
        .iter()
        .map(|&b| match b {
            0x80..=0x9F => HIGH[usize::from(b - 0x80)],
            _ => char::from(b),
        })
        .collect()
}

/// An image or font from the resource records.
pub(crate) struct Resource {
    /// 1-based number, as `kindle:embed:` and `recindex` count.
    pub number: usize,
    pub name: String,
    pub media_type: &'static str,
    pub data: Vec<u8>,
}

fn resources(records: &[&[u8]], first: usize, end: usize) -> Vec<Resource> {
    let mut out = Vec::new();
    for (i, rec) in records.iter().enumerate().take(end).skip(first) {
        let number = i - first + 1;
        let (ext, media_type, data) = if rec.starts_with(b"\xFF\xD8\xFF") {
            ("jpg", "image/jpeg", rec.to_vec())
        } else if rec.starts_with(b"\x89PNG") {
            ("png", "image/png", rec.to_vec())
        } else if rec.starts_with(b"GIF8") {
            ("gif", "image/gif", rec.to_vec())
        } else if rec.starts_with(b"BM") && rec.len() > 14 {
            ("bmp", "image/bmp", rec.to_vec())
        } else if rec.starts_with(b"FONT") {
            let Some(data) = font(rec) else { continue };
            let (ext, mt) = match data.get(..4) {
                Some(b"OTTO") => ("otf", "font/otf"),
                Some(b"wOFF") => ("woff", "font/woff"),
                _ => ("ttf", "font/ttf"),
            };
            (ext, mt, data)
        } else {
            continue;
        };
        out.push(Resource {
            number,
            name: format!("res-{number:05}.{ext}"),
            media_type,
            data,
        });
    }
    out
}

/// A `FONT` record's font: de-obfuscated and inflated.
fn font(rec: &[u8]) -> Option<Vec<u8>> {
    let flags = be32(rec, 8);
    let start = be32(rec, 12) as usize;
    let xor_len = be32(rec, 16) as usize;
    let xor_start = be32(rec, 20) as usize;
    let mut data = rec.get(start..)?.to_vec();
    if flags & 2 != 0 && xor_len > 0 {
        let key = rec.get(xor_start..xor_start.checked_add(xor_len)?)?;
        for (n, b) in data.iter_mut().take(1040).enumerate() {
            *b ^= key[n % xor_len];
        }
    }
    if flags & 1 != 0 {
        data = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&data, 64 << 20).ok()?;
    }
    Some(data)
}

/// Converts a DRM-free MOBI, AZW or AZW3 book to an EPUB 3.
pub fn to_epub(bytes: &[u8]) -> Result<Vec<u8>, Error> {
    let records = records(bytes)?;
    let h0 = Header::parse(records[0], 0)?;
    if h0.encryption != 0 {
        return Err(Error::Encrypted);
    }
    // A combined MOBI 6 + KF8 file: the KF8 header follows a BOUNDARY
    // record (EXTH 121 names it).
    let boundary = h0
        .exth_u32(121)
        .filter(|&k| k != NULL && (k as usize) < records.len())
        .map(|k| k as usize)
        .or_else(|| {
            records
                .iter()
                .position(|r| *r == b"BOUNDARY")
                .map(|i| i + 1)
                .filter(|&k| k < records.len())
        })
        .filter(|_| h0.version < 8);
    let kf8 = if h0.version >= 8 {
        Some(h0.clone())
    } else if let Some(k) = boundary {
        Some(Header::parse(records[k], k)?).filter(|k| k.skel != NULL && k.frag != NULL)
    } else {
        None
    };
    // Images and fonts follow each header's text; a combined file's MOBI 6
    // half stops at the boundary.
    let main = kf8.as_ref().unwrap_or(&h0);
    let first = main.rel(main.first_resource).unwrap_or(records.len());
    let end = match (&kf8, boundary) {
        (None, Some(k)) => k - 1,
        _ => records.len(),
    };
    let res = resources(&records, first, end);

    let mut meta = package::Metadata {
        title: h0
            .exth(503)
            .next()
            .map(|t| decode(t, h0.utf8))
            .unwrap_or_else(|| h0.full_name.clone()),
        authors: h0.exth(100).map(|a| decode(a, h0.utf8)).collect(),
        language: h0
            .exth(524)
            .next()
            .map(|l| decode(l, h0.utf8))
            .unwrap_or_default(),
        identifier: h0
            .exth(104)
            .chain(h0.exth(113))
            .next()
            .map(|i| decode(i, h0.utf8))
            .unwrap_or_default(),
        cover: None,
        rtl: h0
            .exth(527)
            .next()
            .is_some_and(|v| v.eq_ignore_ascii_case(b"rtl")),
    };
    if let Some(off) = main
        .exth_u32(201)
        .or_else(|| h0.exth_u32(201))
        .filter(|&o| o != NULL)
    {
        meta.cover = res
            .iter()
            .find(|r| r.number == off as usize + 1)
            .map(|r| r.name.clone());
    }
    let book = match &kf8 {
        Some(k) => kf8::convert(&records, k, &res)?,
        None => mobi6::convert(&records, &h0, &res)?,
    };
    Ok(package::write(&meta, &book, &res))
}

#[cfg(test)]
mod tests;
