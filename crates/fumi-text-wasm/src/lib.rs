//! WebAssembly converters from plain text, Markdown and HTML to EPUB for
//! the fumi reader. Kept apart from `fumi-wasm` so their code is downloaded
//! only when such a book is opened. Each converter returns an EPUB, which the
//! core module opens.

#![forbid(unsafe_code)]

use fumi_core::zip::ZipArchive;
use wasm_bindgen::prelude::*;

fn js(e: impl std::fmt::Display) -> JsError {
    JsError::new(&e.to_string())
}

/// Converts plain text (a Project Gutenberg text, a Chinese `.txt` novel…)
/// to an EPUB 3. `name` is the file name or URL, a fallback for the title.
#[wasm_bindgen(js_name = textToEpub)]
pub fn text_to_epub(text: &str, name: &str) -> Vec<u8> {
    fumi_text::plain_to_epub(text, name)
}

/// Converts Markdown to an EPUB 3.
#[wasm_bindgen(js_name = markdownToEpub)]
pub fn markdown_to_epub(text: &str, name: &str) -> Vec<u8> {
    fumi_text::markdown_to_epub(text, name)
}

/// Converts a single HTML document to an EPUB 3.
#[wasm_bindgen(js_name = htmlToEpub)]
pub fn html_to_epub(text: &str, name: &str) -> Vec<u8> {
    fumi_text::html_to_epub(text, name)
}

/// An MHTML file repacked as a ZIP holding an HTML book, for the
/// `htmlZip…` functions.
#[wasm_bindgen(js_name = mhtmlToZip)]
pub fn mhtml_to_zip(bytes: &[u8]) -> Result<Vec<u8>, JsError> {
    fumi_text::mhtml_to_zip(bytes).ok_or_else(|| JsError::new("not an MHTML file"))
}

/// The encoding an HTML document declares, or `""`.
#[wasm_bindgen(js_name = htmlCharset)]
pub fn html_charset(bytes: &[u8]) -> String {
    fumi_text::html_charset(bytes)
}

/// The path of the main HTML document of a ZIP (Project Gutenberg `-h.zip`,
/// calibre HTMLZ), for `htmlZipDocument` and `htmlZipToEpub`.
#[wasm_bindgen(js_name = htmlZipPath)]
pub fn html_zip_path(zip: &[u8]) -> Result<String, JsError> {
    fumi_text::html_zip_entry(zip)
        .map(|(p, _)| p)
        .ok_or_else(|| JsError::new("no HTML file in the archive"))
}

/// The bytes of a ZIP entry, for decoding with `TextDecoder`.
#[wasm_bindgen(js_name = zipEntry)]
pub fn zip_entry(zip: &[u8], path: &str) -> Result<Vec<u8>, JsError> {
    let archive = ZipArchive::new(zip).map_err(js)?;
    Ok(archive.read(path).map_err(js)?.into_owned())
}

/// Converts a ZIP holding an HTML book to an EPUB 3: `path` is its main
/// document and `text` that document, decoded.
#[wasm_bindgen(js_name = htmlZipToEpub)]
pub fn html_zip_to_epub(zip: &[u8], path: &str, text: &str) -> Vec<u8> {
    fumi_text::html_zip_to_epub(zip, path, text)
}
