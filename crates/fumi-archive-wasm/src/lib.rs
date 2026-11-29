//! WebAssembly bindings for CBR / CB7 comics in the fumi reader. Kept apart
//! from `fumi-wasm` so the RAR and 7z decoders are downloaded only when needed.

use wasm_bindgen::prelude::*;

/// Repacks a RAR or 7z comic as an uncompressed ZIP of its pages, which the
/// core module then opens like a CBZ.
#[wasm_bindgen(js_name = toZip)]
pub fn to_zip(bytes: &[u8]) -> Result<Vec<u8>, JsError> {
    fumi_archive::to_zip(bytes).map_err(|e| JsError::new(&e.to_string()))
}
