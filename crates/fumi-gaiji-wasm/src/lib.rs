//! Replaces the character notes of Aozora Bunko texts for the fumi reader.
//! Kept apart from `fumi-wasm` so that the table of JIS X 0213 characters is
//! downloaded only for a text that needs it.

#![forbid(unsafe_code)]

use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    /// `globalThis.fumiTryDecode(label, bytes)`: decodes text with
    /// `TextDecoder`. Set by the worker.
    #[wasm_bindgen(js_namespace = globalThis, js_name = fumiTryDecode)]
    fn try_decode(label: &str, bytes: &[u8]) -> Option<String>;
}

/// `text` with its notes on 外字 and accented letters replaced by the
/// characters they stand for.
#[wasm_bindgen(js_name = replaceNotes)]
pub fn replace_notes(text: &str) -> String {
    fumi_aozora::gaiji::replace_notes(text, &try_decode)
}
