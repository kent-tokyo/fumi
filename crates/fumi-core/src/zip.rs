//! A minimal, allocation-light ZIP reader for EPUB, CBZ and Aozora Bunko
//! archives.
//!
//! Only the central directory is parsed up front; entry data is read on
//! demand. Stored (uncompressed) entries are returned as borrowed slices
//! without copying, which is the common case for images in comic archives.
//! Deflated entries are inflated straight into a buffer of the exact final
//! size. ZIP64 is supported; encrypted entries are rejected.

use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt;

const SIG_LOCAL: u32 = 0x0403_4b50;
const SIG_CENTRAL: u32 = 0x0201_4b50;
const SIG_EOCD: u32 = 0x0605_4b50;
const SIG_EOCD64: u32 = 0x0606_4b50;
const SIG_EOCD64_LOCATOR: u32 = 0x0706_4b50;

/// Errors produced while reading an archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ZipError {
    /// The data is not a ZIP archive or is truncated.
    Malformed(&'static str),
    /// The entry uses a compression method other than stored or deflate.
    UnsupportedMethod(u16),
    /// The entry is encrypted.
    Encrypted,
    /// No entry with the requested name exists.
    NotFound,
    /// The deflate stream is corrupt.
    Inflate,
}

impl fmt::Display for ZipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(what) => write!(f, "malformed zip: {what}"),
            Self::UnsupportedMethod(m) => write!(f, "unsupported zip compression method {m}"),
            Self::Encrypted => f.write_str("encrypted zip entries are not supported"),
            Self::NotFound => f.write_str("zip entry not found"),
            Self::Inflate => f.write_str("corrupt deflate stream"),
        }
    }
}

impl std::error::Error for ZipError {}

/// One file in the archive's central directory.
#[derive(Debug, Clone)]
pub struct ZipEntry {
    /// The entry name. Decoded as UTF-8 when valid, lossily otherwise; see
    /// [`ZipEntry::raw_name`] for the original bytes (often Shift_JIS in
    /// archives made on Japanese Windows).
    pub name: String,
    /// The undecoded name bytes.
    pub raw_name: Vec<u8>,
    /// Compression method (0 = stored, 8 = deflate).
    pub method: u16,
    /// Size of the compressed data in bytes.
    pub compressed_size: u64,
    /// Size of the data once decompressed.
    pub uncompressed_size: u64,
    flags: u16,
    local_header_offset: u64,
}

impl ZipEntry {
    /// Whether the entry is a directory.
    pub fn is_dir(&self) -> bool {
        self.name.ends_with('/')
    }
}

/// A ZIP archive held in memory.
///
/// `D` is any byte container: a borrowed `&[u8]`, or an owned `Vec<u8>` /
/// `Box<[u8]>` when the archive must outlive the caller's buffer (as in the
/// WebAssembly bindings).
pub struct ZipArchive<D> {
    data: D,
    entries: Vec<ZipEntry>,
    by_name: HashMap<String, usize>,
}

impl<D> fmt::Debug for ZipArchive<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ZipArchive")
            .field("entries", &self.entries.len())
            .finish()
    }
}

impl<D: AsRef<[u8]>> ZipArchive<D> {
    /// Parses the central directory of `data`.
    pub fn new(data: D) -> Result<Self, ZipError> {
        let (entries, by_name) = parse_central_directory(data.as_ref())?;
        Ok(Self {
            data,
            entries,
            by_name,
        })
    }

    /// The underlying bytes.
    pub fn data(&self) -> &[u8] {
        self.data.as_ref()
    }

    /// All entries in central-directory order.
    pub fn entries(&self) -> &[ZipEntry] {
        &self.entries
    }

    /// Looks up an entry by exact name.
    pub fn entry(&self, name: &str) -> Option<&ZipEntry> {
        self.by_name.get(name).map(|&i| &self.entries[i])
    }

    /// Reads an entry by name.
    pub fn read(&self, name: &str) -> Result<Cow<'_, [u8]>, ZipError> {
        let entry = self.entry(name).ok_or(ZipError::NotFound)?;
        self.read_entry(entry)
    }

    /// Reads an entry's data. Stored entries are borrowed without copying.
    pub fn read_entry(&self, entry: &ZipEntry) -> Result<Cow<'_, [u8]>, ZipError> {
        let raw = self.raw(entry)?;
        match entry.method {
            0 => Ok(Cow::Borrowed(raw)),
            8 => inflate(raw, to_usize(entry.uncompressed_size)?).map(Cow::Owned),
            m => Err(ZipError::UnsupportedMethod(m)),
        }
    }

    /// Reads at most the first `limit` bytes of an entry, inflating no more
    /// than needed. Useful to sniff image headers without decompressing
    /// whole files.
    pub fn read_prefix(&self, entry: &ZipEntry, limit: usize) -> Result<Cow<'_, [u8]>, ZipError> {
        let raw = self.raw(entry)?;
        let size = to_usize(entry.uncompressed_size)?;
        match entry.method {
            0 => Ok(Cow::Borrowed(&raw[..raw.len().min(limit)])),
            8 if limit >= size => inflate(raw, size).map(Cow::Owned),
            8 => inflate_prefix(raw, limit).map(Cow::Owned),
            m => Err(ZipError::UnsupportedMethod(m)),
        }
    }

    /// The stored (possibly compressed) bytes of an entry.
    fn raw(&self, entry: &ZipEntry) -> Result<&[u8], ZipError> {
        let data = self.data.as_ref();
        if entry.flags & 1 != 0 {
            return Err(ZipError::Encrypted);
        }
        let off = to_usize(entry.local_header_offset)?;
        if le32(data, off)? != SIG_LOCAL {
            return Err(ZipError::Malformed("local header signature"));
        }
        let name_len = usize::from(le16(data, off + 26)?);
        let extra_len = usize::from(le16(data, off + 28)?);
        let start = off + 30 + name_len + extra_len;
        let end = start
            .checked_add(to_usize(entry.compressed_size)?)
            .filter(|&e| e <= data.len())
            .ok_or(ZipError::Malformed("entry data out of bounds"))?;
        Ok(&data[start..end])
    }

    /// Reads an entry and decodes it as UTF-8 (a leading BOM is stripped).
    pub fn read_to_string(&self, name: &str) -> Result<String, ZipError> {
        let bytes = self.read(name)?;
        let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
        String::from_utf8(bytes.to_vec()).map_err(|_| ZipError::Malformed("entry is not UTF-8"))
    }
}

type Directory = (Vec<ZipEntry>, HashMap<String, usize>);

fn parse_central_directory(data: &[u8]) -> Result<Directory, ZipError> {
    let eocd = find_eocd(data).ok_or(ZipError::Malformed("end of central directory not found"))?;
    let mut count = u64::from(le16(data, eocd + 10)?);
    let mut cd_size = u64::from(le32(data, eocd + 12)?);
    let mut cd_offset = u64::from(le32(data, eocd + 16)?);

    if (count == 0xFFFF || cd_size == 0xFFFF_FFFF || cd_offset == 0xFFFF_FFFF)
        && eocd >= 20
        && le32(data, eocd - 20)? == SIG_EOCD64_LOCATOR
    {
        let e64 = usize::try_from(le64(data, eocd - 20 + 8)?)
            .map_err(|_| ZipError::Malformed("zip64 offset"))?;
        if le32(data, e64)? != SIG_EOCD64 {
            return Err(ZipError::Malformed("zip64 end of central directory"));
        }
        count = le64(data, e64 + 32)?;
        cd_size = le64(data, e64 + 40)?;
        cd_offset = le64(data, e64 + 48)?;
    }

    let start = to_usize(cd_offset)?;
    let end = start
        .checked_add(to_usize(cd_size)?)
        .filter(|&e| e <= data.len())
        .ok_or(ZipError::Malformed("central directory out of bounds"))?;

    // Cap the pre-allocation so a hostile count cannot exhaust memory.
    let mut entries = Vec::with_capacity(count.min(65_536) as usize);
    let mut by_name = HashMap::with_capacity(entries.capacity());
    let mut p = start;
    while p + 46 <= end && le32(data, p)? == SIG_CENTRAL {
        let flags = le16(data, p + 8)?;
        let method = le16(data, p + 10)?;
        let mut compressed_size = u64::from(le32(data, p + 20)?);
        let mut uncompressed_size = u64::from(le32(data, p + 24)?);
        let name_len = usize::from(le16(data, p + 28)?);
        let extra_len = usize::from(le16(data, p + 30)?);
        let comment_len = usize::from(le16(data, p + 32)?);
        let mut local_header_offset = u64::from(le32(data, p + 42)?);

        let name_start = p + 46;
        let extra_start = name_start + name_len;
        let next = extra_start + extra_len + comment_len;
        if next > end {
            return Err(ZipError::Malformed("central directory entry out of bounds"));
        }
        let raw_name = data[name_start..extra_start].to_vec();
        parse_zip64_extra(
            &data[extra_start..extra_start + extra_len],
            &mut uncompressed_size,
            &mut compressed_size,
            &mut local_header_offset,
        );

        let name = match String::from_utf8(raw_name.clone()) {
            Ok(s) => s,
            Err(_) => String::from_utf8_lossy(&raw_name).into_owned(),
        };
        by_name.insert(name.clone(), entries.len());
        entries.push(ZipEntry {
            name,
            raw_name,
            method,
            compressed_size,
            uncompressed_size,
            flags,
            local_header_offset,
        });
        p = next;
    }

    Ok((entries, by_name))
}

fn inflate(input: &[u8], size: usize) -> Result<Vec<u8>, ZipError> {
    use miniz_oxide::inflate::TINFLStatus;
    use miniz_oxide::inflate::core::{DecompressorOxide, decompress, inflate_flags};

    let mut out = vec![0u8; size];
    let mut state = DecompressorOxide::new();
    let flags = inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF;
    let (status, _, written) = decompress(&mut state, input, &mut out, 0, flags);
    match status {
        TINFLStatus::Done if written == size => Ok(out),
        _ => Err(ZipError::Inflate),
    }
}

fn inflate_prefix(input: &[u8], limit: usize) -> Result<Vec<u8>, ZipError> {
    use miniz_oxide::inflate::TINFLStatus;
    use miniz_oxide::inflate::core::{DecompressorOxide, decompress, inflate_flags};

    let mut out = vec![0u8; limit];
    let mut state = DecompressorOxide::new();
    let flags = inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF;
    let (status, _, written) = decompress(&mut state, input, &mut out, 0, flags);
    match status {
        TINFLStatus::Done | TINFLStatus::HasMoreOutput => {
            out.truncate(written);
            Ok(out)
        }
        _ => Err(ZipError::Inflate),
    }
}

fn parse_zip64_extra(
    mut extra: &[u8],
    uncompressed: &mut u64,
    compressed: &mut u64,
    offset: &mut u64,
) {
    while extra.len() >= 4 {
        let id = u16::from_le_bytes([extra[0], extra[1]]);
        let len = usize::from(u16::from_le_bytes([extra[2], extra[3]]));
        let Some(body) = extra.get(4..4 + len) else {
            return;
        };
        if id == 0x0001 {
            let mut fields = body
                .as_chunks::<8>()
                .0
                .iter()
                .map(|c| u64::from_le_bytes(*c));
            for target in [uncompressed, compressed, offset] {
                if *target == 0xFFFF_FFFF {
                    match fields.next() {
                        Some(v) => *target = v,
                        None => return,
                    }
                }
            }
            return;
        }
        extra = &extra[4 + len..];
    }
}

fn find_eocd(data: &[u8]) -> Option<usize> {
    if data.len() < 22 {
        return None;
    }
    let lowest = data.len().saturating_sub(22 + 65_535);
    (lowest..=data.len() - 22)
        .rev()
        .find(|&i| data[i..i + 4] == SIG_EOCD.to_le_bytes())
}

fn to_usize(v: u64) -> Result<usize, ZipError> {
    usize::try_from(v).map_err(|_| ZipError::Malformed("size exceeds address space"))
}

fn le16(d: &[u8], at: usize) -> Result<u16, ZipError> {
    d.get(at..at + 2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .ok_or(ZipError::Malformed("truncated"))
}

fn le32(d: &[u8], at: usize) -> Result<u32, ZipError> {
    d.get(at..at + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or(ZipError::Malformed("truncated"))
}

fn le64(d: &[u8], at: usize) -> Result<u64, ZipError> {
    d.get(at..at + 8)
        .and_then(|b| b.try_into().ok())
        .map(u64::from_le_bytes)
        .ok_or(ZipError::Malformed("truncated"))
}

/// Test helper: builds a ZIP archive in memory.
#[doc(hidden)]
pub mod testing {
    /// Builds an archive. `deflate` compresses every entry with deflate.
    pub fn build(files: &[(&str, &[u8])], deflate: bool) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();
        for (name, data) in files {
            let (method, body) = if deflate {
                (8u16, miniz_oxide::deflate::compress_to_vec(data, 6))
            } else {
                (0u16, data.to_vec())
            };
            let offset = out.len() as u32;
            let header = |sig: u32, central: bool| {
                let mut h = Vec::new();
                h.extend_from_slice(&sig.to_le_bytes());
                if central {
                    h.extend_from_slice(&20u16.to_le_bytes());
                }
                h.extend_from_slice(&20u16.to_le_bytes()); // version needed
                h.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 names
                h.extend_from_slice(&method.to_le_bytes());
                h.extend_from_slice(&[0; 4]); // time, date
                h.extend_from_slice(&[0; 4]); // crc (not checked)
                h.extend_from_slice(&(body.len() as u32).to_le_bytes());
                h.extend_from_slice(&(data.len() as u32).to_le_bytes());
                h.extend_from_slice(&(name.len() as u16).to_le_bytes());
                h.extend_from_slice(&0u16.to_le_bytes());
                if central {
                    h.extend_from_slice(&[0; 6]); // comment len, disk, internal attrs
                    h.extend_from_slice(&[0; 4]); // external attrs
                    h.extend_from_slice(&offset.to_le_bytes());
                }
                h.extend_from_slice(name.as_bytes());
                h
            };
            out.extend(header(super::SIG_LOCAL, false));
            out.extend_from_slice(&body);
            central.extend(header(super::SIG_CENTRAL, true));
        }
        let cd_offset = out.len() as u32;
        out.extend_from_slice(&central);
        out.extend_from_slice(&super::SIG_EOCD.to_le_bytes());
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&(files.len() as u16).to_le_bytes());
        out.extend_from_slice(&(files.len() as u16).to_le_bytes());
        out.extend_from_slice(&(central.len() as u32).to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_entries_are_borrowed() {
        let zip = testing::build(&[("a.txt", b"hello"), ("dir/b.jpg", b"\xFF\xD8")], false);
        let ar = ZipArchive::new(&zip).unwrap();
        assert_eq!(ar.entries().len(), 2);
        let data = ar.read("a.txt").unwrap();
        assert!(matches!(data, Cow::Borrowed(_)));
        assert_eq!(&*data, b"hello");
        assert_eq!(&*ar.read("dir/b.jpg").unwrap(), b"\xFF\xD8");
    }

    #[test]
    fn deflated_entries() {
        let text = "吾輩は猫である。".repeat(200);
        let zip = testing::build(&[("neko.txt", text.as_bytes())], true);
        let ar = ZipArchive::new(&zip).unwrap();
        assert!(ar.entry("neko.txt").unwrap().compressed_size < text.len() as u64);
        assert_eq!(ar.read_to_string("neko.txt").unwrap(), text);
    }

    #[test]
    fn prefix_reads() {
        let big: Vec<u8> = (0..100_000u32).map(|i| (i % 251) as u8).collect();
        for deflate in [false, true] {
            let data = testing::build(&[("a.bin", &big)], deflate);
            let zip = ZipArchive::new(&data[..]).unwrap();
            let e = zip.entry("a.bin").unwrap();
            assert_eq!(&*zip.read_prefix(e, 1000).unwrap(), &big[..1000]);
            assert_eq!(&*zip.read_prefix(e, 1 << 20).unwrap(), &big[..]);
        }
    }

    #[test]
    fn errors() {
        assert!(ZipArchive::new(b"not a zip").is_err());
        let zip = testing::build(&[("a", b"x")], false);
        let ar = ZipArchive::new(&zip).unwrap();
        assert_eq!(ar.read("missing").unwrap_err(), ZipError::NotFound);
        assert!(ZipArchive::new(&zip[..zip.len() - 30]).is_err());
    }
}
