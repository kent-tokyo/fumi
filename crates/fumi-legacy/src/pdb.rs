//! PalmDOC (`TEXtREAd`) and zTXT (Weasel Reader, `zTXTGPlm`) books: plain
//! text in a Palm database.

use crate::{Error, MAX_BYTES, be16, be32};

/// The type and creator of a Palm database.
fn kind(bytes: &[u8]) -> Option<&[u8]> {
    bytes.get(60..68)
}

/// Whether a file is a plain-text Palm book: PalmDOC (without a
/// Mobipocket header) or zTXT.
#[must_use]
pub fn is_text_pdb(bytes: &[u8]) -> bool {
    match kind(bytes) {
        Some(b"zTXTGPlm") => true,
        Some(k) if &k[..4] == b"TEXt" || k == b"TEXtREAd" => {
            // A Mobipocket book also says TEXtREAd; it has a MOBI header.
            records(bytes)
                .ok()
                .and_then(|r| r.first().map(|r0| r0.get(16..20) != Some(b"MOBI")))
                .unwrap_or(false)
        }
        _ => false,
    }
}

/// The database name (usually the title), in the book's encoding.
#[must_use]
pub fn pdb_name(bytes: &[u8]) -> Vec<u8> {
    let name = bytes.get(..32).unwrap_or(&[]);
    let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
    name[..end].to_vec()
}

fn records(bytes: &[u8]) -> Result<Vec<&[u8]>, Error> {
    let n = usize::from(be16(bytes, 76).ok_or(Error::NotThisFormat)?);
    let mut offsets = Vec::with_capacity(n);
    for i in 0..n {
        offsets.push(be32(bytes, 78 + 8 * i).ok_or(Error::Malformed("record list"))? as usize);
    }
    let mut out = Vec::with_capacity(n);
    for (i, &start) in offsets.iter().enumerate() {
        let end = offsets
            .get(i + 1)
            .copied()
            .unwrap_or(bytes.len())
            .min(bytes.len());
        out.push(
            bytes
                .get(start..end.max(start))
                .ok_or(Error::Malformed("record outside the file"))?,
        );
    }
    if offsets.windows(2).any(|w| w[1] < w[0]) {
        return Err(Error::Malformed("record list"));
    }
    if out.is_empty() {
        return Err(Error::Malformed("no records"));
    }
    Ok(out)
}

/// The text of a PalmDOC or zTXT book, in its original encoding (often
/// windows-1252, or GBK/Big5 for Chinese books).
pub fn pdb_text(bytes: &[u8]) -> Result<Vec<u8>, Error> {
    let recs = records(bytes)?;
    let header = recs[0];
    match kind(bytes) {
        Some(b"zTXTGPlm") => {
            // Record 0: version, text record count, text size, record size…
            let count = usize::from(be16(header, 2).ok_or(Error::Malformed("zTXT header"))?);
            let size = be32(header, 4).ok_or(Error::Malformed("zTXT header"))? as usize;
            // In random-access mode each record ends with a full flush, so
            // the records together are one zlib stream.
            let mut stream = Vec::new();
            for r in recs.iter().skip(1).take(count) {
                stream.extend_from_slice(r);
            }
            let limit = size.min(MAX_BYTES);
            let mut out = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&stream, limit)
                .or_else(|e| {
                    if e.output.is_empty() {
                        Err(())
                    } else {
                        Ok(e.output)
                    }
                })
                .map_err(|()| Error::Malformed("zTXT data"))?;
            out.truncate(size);
            Ok(out)
        }
        _ => {
            let compression = be16(header, 0).ok_or(Error::Malformed("PalmDOC header"))?;
            let count = usize::from(be16(header, 8).ok_or(Error::Malformed("PalmDOC header"))?);
            let mut out = Vec::new();
            for r in recs.iter().skip(1).take(count) {
                match compression {
                    2 => out.extend(fumi_mobi::palmdoc_decompress(r)),
                    1 => out.extend_from_slice(r),
                    _ => return Err(Error::Malformed("unknown PalmDOC compression")),
                }
                if out.len() > MAX_BYTES {
                    return Err(Error::Malformed("the text is too large"));
                }
            }
            Ok(out)
        }
    }
}
