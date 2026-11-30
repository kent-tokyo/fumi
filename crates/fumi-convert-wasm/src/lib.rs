//! WebAssembly converters for the fumi reader. Kept apart from `fumi-wasm`
//! so their code is downloaded only when a book in one of these formats is
//! opened. Each converter returns an EPUB, which the core module opens.

#![forbid(unsafe_code)]

use fumi_core::zip::ZipArchive;
use wasm_bindgen::prelude::*;

fn js(e: impl std::fmt::Display) -> JsError {
    JsError::new(&e.to_string())
}

/// The bytes of the FB2 document in `bytes`: the file itself, or the `.fb2`
/// entry of a `.fb2.zip`.
#[wasm_bindgen(js_name = fb2Document)]
pub fn fb2_document(bytes: Vec<u8>) -> Result<Vec<u8>, JsError> {
    if !bytes.starts_with(b"PK\x03\x04") {
        return Ok(bytes);
    }
    let zip = ZipArchive::new(&bytes[..]).map_err(js)?;
    let entry = zip
        .entries()
        .iter()
        .find(|e| !e.is_dir() && e.name.to_ascii_lowercase().ends_with(".fb2"))
        .ok_or_else(|| JsError::new("no .fb2 file in the archive"))?;
    Ok(zip.read_entry(entry).map_err(js)?.into_owned())
}

/// The encoding an FB2 document declares (`windows-1251`, say), or `""`, for
/// decoding it with `TextDecoder`.
#[wasm_bindgen(js_name = fb2Encoding)]
pub fn fb2_encoding(bytes: &[u8]) -> String {
    fumi_fb2::declared_encoding(bytes).unwrap_or_default()
}

/// Converts a decoded FB2 document to an EPUB 3.
#[wasm_bindgen(js_name = fb2ToEpub)]
pub fn fb2_to_epub(text: &str) -> Result<Vec<u8>, JsError> {
    let book = fumi_fb2::parse(text).map_err(js)?;
    Ok(fumi_fb2::to_epub(&book))
}

/// Converts a DRM-free MOBI, AZW or AZW3 (KF8) book to an EPUB 3. Throws
/// for an encrypted book.
#[wasm_bindgen(js_name = mobiToEpub)]
pub fn mobi_to_epub(bytes: &[u8]) -> Result<Vec<u8>, JsError> {
    fumi_mobi::to_epub(bytes).map_err(js)
}
