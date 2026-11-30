//! WebAssembly converters for older e-book formats in the fumi reader. Kept
//! apart from the other modules so their code (LZX and zlib decoders among
//! it) is downloaded only when such a book is opened.

#![forbid(unsafe_code)]

use wasm_bindgen::prelude::*;

fn js(e: impl std::fmt::Display) -> JsError {
    JsError::new(&e.to_string())
}

#[wasm_bindgen]
extern "C" {
    /// `globalThis.fumiDecode(label, bytes)`: decodes text in a legacy code
    /// page with `TextDecoder`. Set by the worker before calling `chmToEpub`.
    #[wasm_bindgen(js_namespace = globalThis, js_name = fumiDecode)]
    fn fumi_decode(label: &str, bytes: &[u8]) -> String;
}

/// `"chm"`, `"umd"`, `"pdb"` (PalmDOC or zTXT text), `"tcr"` or `""`.
#[wasm_bindgen(js_name = legacyKind)]
pub fn legacy_kind(bytes: &[u8]) -> String {
    if fumi_legacy::is_chm(bytes) {
        "chm"
    } else if fumi_legacy::is_umd(bytes) {
        "umd"
    } else if fumi_legacy::is_text_pdb(bytes) {
        "pdb"
    } else if fumi_legacy::is_tcr(bytes) {
        "tcr"
    } else {
        ""
    }
    .into()
}

/// Converts a CHM book to an EPUB 3. Pages in legacy encodings are decoded
/// by `globalThis.fumiDecode(label, bytes)`.
#[wasm_bindgen(js_name = chmToEpub)]
pub fn chm_to_epub(bytes: &[u8]) -> Result<Vec<u8>, JsError> {
    fumi_legacy::chm_to_epub(bytes, &|label, data| fumi_decode(label, data)).map_err(js)
}

/// Converts a UMD book to an EPUB 3.
#[wasm_bindgen(js_name = umdToEpub)]
pub fn umd_to_epub(bytes: &[u8]) -> Result<Vec<u8>, JsError> {
    fumi_legacy::umd_to_epub(bytes).map_err(js)
}

/// The text of a PalmDOC or zTXT `.pdb` book or a TCR file, still in its
/// original encoding, for decoding and the plain-text converter.
#[wasm_bindgen(js_name = legacyText)]
pub fn legacy_text(bytes: &[u8]) -> Result<Vec<u8>, JsError> {
    if fumi_legacy::is_tcr(bytes) {
        fumi_legacy::tcr_text(bytes).map_err(js)
    } else {
        fumi_legacy::pdb_text(bytes).map_err(js)
    }
}

/// The database name of a `.pdb` book (usually its title), in the book's
/// encoding.
#[wasm_bindgen(js_name = pdbName)]
pub fn pdb_name(bytes: &[u8]) -> Vec<u8> {
    fumi_legacy::pdb_name(bytes)
}
