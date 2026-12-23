//! Older e-book formats for the fumi reader: CHM, UMD, PalmDOC / zTXT and
//! TCR.
//!
//! CHM and UMD books are converted to EPUB 3; PalmDOC, zTXT and TCR hold
//! plain text, which is extracted (still in its original encoding) for
//! decoding and conversion by [`fumi_text`].

#![forbid(unsafe_code)]

mod chm;
mod pdb;
mod tcr;
#[cfg(test)]
mod tests;
mod umd;

pub use chm::{chm_to_epub, is_chm};
pub use pdb::{is_text_pdb, pdb_name, pdb_text};
pub use tcr::{is_tcr, tcr_text};
pub use umd::{is_umd, umd_to_epub};

/// The most text or files one book may expand to.
pub(crate) const MAX_BYTES: usize = 256 << 20;

/// Errors from the converters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Not a file of this format.
    NotThisFormat,
    /// The file is damaged or uses an unsupported variant.
    Malformed(&'static str),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotThisFormat => f.write_str("not a file of this format"),
            Self::Malformed(what) => write!(f, "damaged or unsupported file: {what}"),
        }
    }
}

impl std::error::Error for Error {}

pub(crate) fn le16(d: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(at..at + 2)?.try_into().ok()?))
}

pub(crate) fn le32(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

pub(crate) fn le64(d: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(d.get(at..at + 8)?.try_into().ok()?))
}

pub(crate) fn be16(d: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(d.get(at..at + 2)?.try_into().ok()?))
}

pub(crate) fn be32(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

/// Decodes UTF-16LE bytes.
pub(crate) fn utf16le(d: &[u8]) -> String {
    let units: Vec<u16> = d
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&c| u16::from_le_bytes(c))
        .collect();
    String::from_utf16_lossy(&units)
}
