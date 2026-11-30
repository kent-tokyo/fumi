//! Converts word-processor documents to EPUB 3 for the fumi reader: Word
//! (DOCX), OpenDocument Text (ODT) and RTF.
//!
//! Many free books (Wikisource and Project Gutenberg volunteers' sources,
//! public-domain translations, self-published manuscripts) circulate in these
//! formats. Headings become chapters and the table of contents; formatting,
//! lists, tables, links, images, footnotes, ruby and vertical writing are
//! kept.

#![forbid(unsafe_code)]

mod builder;
mod docx;
mod odt;
mod rtf;
#[cfg(test)]
mod tests;
mod tree;

pub use docx::{docx_to_epub, is_docx};
pub use odt::{is_odt, odt_to_epub};
pub use rtf::{is_rtf, rtf_to_epub};

/// Errors from the converters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The ZIP container could not be read.
    Archive(String),
    /// A required part is missing.
    Missing(&'static str),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Archive(e) => write!(f, "cannot read the document: {e}"),
            Self::Missing(part) => write!(f, "not a valid document: {part} is missing"),
        }
    }
}

impl std::error::Error for Error {}
