//! Converts word-processor documents to EPUB 3 for the fumi reader: Word
//! (DOCX, and DOC of Word 97-2003), OpenDocument Text (ODT), RTF and
//! Hangul (HWP 5 and HWPX).
//!
//! Many free books (Wikisource and Project Gutenberg volunteers' sources,
//! public-domain translations, self-published manuscripts) circulate in these
//! formats. Headings become chapters and the table of contents; formatting,
//! lists, tables, links, images, footnotes, ruby and vertical writing are
//! kept.

#![forbid(unsafe_code)]

mod builder;
mod cfb;
mod doc;
mod docx;
mod hwp;
mod hwpx;
mod odt;
mod rtf;
#[cfg(test)]
mod tests;

pub use doc::doc_to_epub;
pub use docx::{docx_to_epub, is_docx};
pub use hwp::hwp_to_epub;
pub use hwpx::{hwpx_to_epub, is_hwpx};
pub use odt::{is_fodt, is_odt, odt_to_epub};
pub use rtf::{is_rtf, rtf_to_epub};

/// Errors from the converters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The ZIP container could not be read.
    Archive(String),
    /// A required part is missing.
    Missing(&'static str),
    /// The document is encrypted or of an unsupported version.
    Protected(&'static str),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Archive(e) => write!(f, "cannot read the document: {e}"),
            Self::Missing(part) => write!(f, "not a valid document: {part} is missing"),
            Self::Protected(why) => write!(f, "cannot open the document: {why}"),
        }
    }
}

impl std::error::Error for Error {}

/// `"doc"`, `"hwp"` or `""`: what kind of document a compound (OLE2) file is.
#[must_use]
pub fn compound_kind(bytes: &[u8]) -> &'static str {
    let Some(cfb) = cfb::Cfb::open(bytes) else {
        return "";
    };
    if doc::is_doc_cfb(&cfb) {
        "doc"
    } else if hwp::is_hwp_cfb(&cfb) {
        "hwp"
    } else {
        ""
    }
}
