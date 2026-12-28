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

/// Whether a file is a flat OpenDocument text (FODT).
#[wasm_bindgen(js_name = isFodt)]
pub fn is_fodt(bytes: &[u8]) -> bool {
    fumi_office::is_fodt(bytes)
}

/// The PDF inside a Kindle Print Replica book (AZW4), or an empty array.
#[wasm_bindgen(js_name = printReplica)]
pub fn print_replica(bytes: &[u8]) -> Vec<u8> {
    fumi_mobi::print_replica(bytes).unwrap_or_default()
}

/// Converts a Word document (DOCX) to an EPUB 3.
#[wasm_bindgen(js_name = docxToEpub)]
pub fn docx_to_epub(bytes: &[u8]) -> Result<Vec<u8>, JsError> {
    fumi_office::docx_to_epub(bytes).map_err(js)
}

/// Converts an OpenDocument text (ODT) to an EPUB 3.
#[wasm_bindgen(js_name = odtToEpub)]
pub fn odt_to_epub(bytes: &[u8]) -> Result<Vec<u8>, JsError> {
    fumi_office::odt_to_epub(bytes).map_err(js)
}

#[wasm_bindgen]
extern "C" {
    /// `globalThis.fumiDecode(label, bytes)`: decodes text in a legacy code
    /// page with `TextDecoder`. Set by the worker before calling `rtfToEpub`,
    /// `docToEpub` or `hwpToEpub`.
    #[wasm_bindgen(js_namespace = globalThis, js_name = fumiDecode)]
    fn fumi_decode(label: &str, bytes: &[u8]) -> String;
}

/// Converts an RTF document to an EPUB 3. Text in legacy code pages other
/// than windows-1252 is decoded by `globalThis.fumiDecode(label, bytes)`.
#[wasm_bindgen(js_name = rtfToEpub)]
pub fn rtf_to_epub(bytes: &[u8]) -> Vec<u8> {
    fumi_office::rtf_to_epub(bytes, &|label, data| fumi_decode(label, data))
}

/// Converts a Word 97-2003 document (DOC) to an EPUB 3.
#[wasm_bindgen(js_name = docToEpub)]
pub fn doc_to_epub(bytes: &[u8]) -> Result<Vec<u8>, JsError> {
    fumi_office::doc_to_epub(bytes, &|label, data| fumi_decode(label, data)).map_err(js)
}

/// Converts a Hangul document (HWP 5) to an EPUB 3.
#[wasm_bindgen(js_name = hwpToEpub)]
pub fn hwp_to_epub(bytes: &[u8]) -> Result<Vec<u8>, JsError> {
    fumi_office::hwp_to_epub(bytes, &|label, data| fumi_decode(label, data)).map_err(js)
}

/// Converts a Hangul document in its XML form (HWPX) to an EPUB 3.
#[wasm_bindgen(js_name = hwpxToEpub)]
pub fn hwpx_to_epub(bytes: &[u8]) -> Result<Vec<u8>, JsError> {
    fumi_office::hwpx_to_epub(bytes).map_err(js)
}

/// `"doc"`, `"hwp"` or `""`: what kind of document a compound (OLE2) file is.
#[wasm_bindgen(js_name = compoundKind)]
pub fn compound_kind(bytes: &[u8]) -> String {
    fumi_office::compound_kind(bytes).into()
}

/// `"docx"`, `"odt"`, `"hwpx"` or `""`: what kind of word-processor document a ZIP is.
#[wasm_bindgen(js_name = officeKind)]
pub fn office_kind(bytes: &[u8]) -> String {
    let Ok(zip) = ZipArchive::new(bytes) else {
        return String::new();
    };
    if fumi_office::is_docx(&zip) {
        "docx".into()
    } else if fumi_office::is_odt(&zip) {
        "odt".into()
    } else if fumi_office::is_hwpx(&zip) {
        "hwpx".into()
    } else {
        String::new()
    }
}
