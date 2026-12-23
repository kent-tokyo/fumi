//! TCR (Psion text compression): a 256-entry phrase dictionary, then one
//! byte per phrase.

use crate::{Error, MAX_BYTES};

const MAGIC: &[u8] = b"!!8-Bit!!";

/// Whether a file is TCR.
#[must_use]
pub fn is_tcr(bytes: &[u8]) -> bool {
    bytes.starts_with(MAGIC)
}

/// The text of a TCR file, in its original encoding.
pub fn tcr_text(bytes: &[u8]) -> Result<Vec<u8>, Error> {
    if !is_tcr(bytes) {
        return Err(Error::NotThisFormat);
    }
    let mut at = MAGIC.len();
    let mut dict: Vec<&[u8]> = Vec::with_capacity(256);
    for _ in 0..256 {
        let len = usize::from(*bytes.get(at).ok_or(Error::Malformed("TCR dictionary"))?);
        let entry = bytes
            .get(at + 1..at + 1 + len)
            .ok_or(Error::Malformed("TCR dictionary"))?;
        dict.push(entry);
        at += 1 + len;
    }
    let mut out = Vec::with_capacity(((bytes.len() - at) * 3).min(64 << 20));
    for &b in &bytes[at..] {
        out.extend_from_slice(dict[usize::from(b)]);
        if out.len() > MAX_BYTES {
            return Err(Error::Malformed("the text is too large"));
        }
    }
    Ok(out)
}
