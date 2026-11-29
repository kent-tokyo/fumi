//! WebAssembly bindings. Calls cross the JS boundary once per page, never per
//! glyph or per pixel, to keep the bridge cost negligible.

#![forbid(unsafe_code)]

use wasm_bindgen::prelude::*;

/// Returns the crate version, so the web component can check it loaded the
/// matching WASM build.
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

/// Sorts file names in natural order (`p2` before `p10`).
#[wasm_bindgen(js_name = sortNatural)]
pub fn sort_natural(names: Vec<String>) -> Vec<String> {
    let mut names = names;
    fumi_core::sort_natural(&mut names);
    names
}
