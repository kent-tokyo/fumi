//! Converts plain text, Markdown and HTML books into EPUB 3, so that the
//! fumi reader opens them like any EPUB, and guesses the language of a text.
//!
//! These are the formats in which many free and public-domain books are
//! distributed: Project Gutenberg plain text and HTML (in English, Chinese
//! and many other languages), Chinese `.txt` novels, Markdown manuscripts and
//! calibre HTMLZ archives.
//!
//! Every converter works on already-decoded text; decoding is left to the
//! caller (in the browser, `TextDecoder`).

#![forbid(unsafe_code)]

mod epub;
mod html;
mod lang;
#[cfg(feature = "markdown")]
mod markdown;
mod mhtml;
mod plain;
#[cfg(test)]
mod tests;

pub use fumi_core::xml::escape;

pub use epub::{DOCUMENT_TAIL, Package, Resource, Section, TocItem, document_head};
pub use html::{html_charset, html_to_epub, html_zip_entry, html_zip_to_epub};
pub use lang::{guess_language, is_cjk_language};
#[cfg(feature = "markdown")]
pub use markdown::{MarkdownBook, markdown_to_epub, parse_markdown};
pub use mhtml::{is_mhtml, mhtml_to_zip};
pub use plain::{PlainBook, parse_plain, plain_to_epub};

/// The file name of a path or URL without its directory and extension, as a
/// fallback title.
pub(crate) fn stem(name: &str) -> String {
    let name = name.split(['?', '#']).next().unwrap_or(name);
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let base = base.split_once('.').map_or(base, |(s, _)| s);
    base.replace(['_', '-'], " ").trim().to_owned()
}
