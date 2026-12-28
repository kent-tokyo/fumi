//! WebAssembly bindings for DjVu in the fumi reader. `DjvuBook` answers the
//! same calls as the PDF module's `PdfBook`, so the reader shows the two the
//! same way.

#![forbid(unsafe_code)]

use fumi_core::glyph;
use fumi_core::json::string;
use fumi_core::search;
use fumi_djvu::{Djvu, LinkTarget, OutlineItem};
use wasm_bindgen::prelude::*;

/// An opened DjVu document.
#[wasm_bindgen]
pub struct DjvuBook {
    djvu: Djvu,
}

fn js(e: impl std::fmt::Display) -> JsError {
    JsError::new(&e.to_string())
}

#[wasm_bindgen]
impl DjvuBook {
    pub fn open(bytes: &[u8]) -> Result<DjvuBook, JsError> {
        Ok(Self {
            djvu: Djvu::open(bytes).map_err(js)?,
        })
    }

    #[wasm_bindgen(getter)]
    pub fn title(&self) -> String {
        self.djvu.title().into()
    }

    #[wasm_bindgen(getter)]
    pub fn author(&self) -> String {
        self.djvu.author().into()
    }

    #[wasm_bindgen(getter, js_name = pageCount)]
    pub fn page_count(&self) -> usize {
        self.djvu.page_count()
    }

    /// Page sizes in points, flattened as `[w0, h0, w1, h1, …]`.
    #[wasm_bindgen(js_name = pageSizes)]
    pub fn page_sizes(&self) -> Vec<f32> {
        (0..self.djvu.page_count())
            .flat_map(|i| {
                let (w, h) = self.djvu.page_size(i).unwrap_or((612.0, 792.0));
                [w, h]
            })
            .collect()
    }

    /// The outline as JSON: `[{"label", "page", "children"}]`.
    #[wasm_bindgen(js_name = outlineJson)]
    pub fn outline_json(&self) -> String {
        let mut out = String::new();
        outline(&mut out, self.djvu.outline());
        out
    }

    /// Renders a page to fit `width` × `height` pixels.
    pub fn render(&self, page: usize, width: u32, height: u32) -> Result<Rendered, JsError> {
        let r = self.djvu.render(page, width, height).map_err(js)?;
        Ok(Rendered {
            width: r.width,
            height: r.height,
            data: r.data,
        })
    }

    /// DjVu pages are images: no fonts are needed.
    #[wasm_bindgen(js_name = setFont)]
    pub fn set_font(&mut self, _family: &str, _data: &[u8]) {}

    #[wasm_bindgen(js_name = neededFonts)]
    pub fn needed_fonts(&self, _page: usize) -> String {
        String::new()
    }

    /// Searches every page. JSON: `[{"section", "occurrence", "before",
    /// "match", "after"}]`, like `Book.search`.
    pub fn search(&self, query: &str, limit: usize) -> String {
        let mut out = String::from("[");
        let mut found = 0;
        for page in 0..self.djvu.page_count() {
            if found >= limit {
                break;
            }
            let text = glyph::text(self.djvu.glyphs(page));
            for hit in search::find(&text, query, 24, limit - found) {
                if found > 0 {
                    out.push(',');
                }
                found += 1;
                out.push_str(&format!(
                    "{{\"section\":{page},\"occurrence\":{},\"before\":",
                    hit.occurrence
                ));
                string(&mut out, &hit.before);
                out.push_str(",\"match\":");
                string(&mut out, &hit.matched);
                out.push_str(",\"after\":");
                string(&mut out, &hit.after);
                out.push('}');
            }
        }
        out.push(']');
        out
    }

    #[wasm_bindgen(js_name = matchRects)]
    pub fn match_rects(&self, page: usize, query: &str) -> Vec<f32> {
        glyph::match_rects(self.djvu.glyphs(page), query)
            .into_iter()
            .flatten()
            .collect()
    }

    #[wasm_bindgen(js_name = glyphsJson)]
    pub fn glyphs_json(&self, page: usize) -> String {
        glyph::json(self.djvu.glyphs(page))
    }

    #[wasm_bindgen(js_name = glyphRects)]
    pub fn glyph_rects(&self, page: usize) -> Vec<f32> {
        self.djvu.glyphs(page).iter().flat_map(|g| g.rect).collect()
    }

    #[wasm_bindgen(js_name = spanRects)]
    pub fn span_rects(&self, page: usize, from: usize, to: usize) -> Vec<f32> {
        glyph::span_rects(self.djvu.glyphs(page), from, to)
            .into_iter()
            .flatten()
            .collect()
    }

    #[wasm_bindgen(js_name = spanText)]
    pub fn span_text(&self, page: usize, from: usize, to: usize) -> String {
        glyph::span_text(self.djvu.glyphs(page), from, to)
    }

    /// Links of a page as JSON, rects as page fractions.
    #[wasm_bindgen(js_name = linksJson)]
    pub fn links_json(&self, page: usize) -> String {
        let mut out = String::from("[");
        for (i, l) in self.djvu.links(page).iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let [x, y, w, h] = l.rect;
            out.push_str(&format!("{{\"rect\":[{x},{y},{w},{h}],"));
            match &l.target {
                LinkTarget::Uri(uri) => {
                    out.push_str("\"uri\":");
                    string(&mut out, uri);
                }
                LinkTarget::Page(p) => out.push_str(&format!("\"page\":{p}")),
            }
            out.push('}');
        }
        out.push(']');
        out
    }
}

/// RGBA8 pixels of a rendered page.
#[wasm_bindgen]
pub struct Rendered {
    #[wasm_bindgen(readonly)]
    pub width: u32,
    #[wasm_bindgen(readonly)]
    pub height: u32,
    data: Vec<u8>,
}

#[wasm_bindgen]
impl Rendered {
    /// Takes the pixels (leaves this empty).
    pub fn take(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.data)
    }

    /// Always `""`: there are no fonts to miss.
    #[wasm_bindgen(getter)]
    pub fn missing(&self) -> String {
        String::new()
    }
}

fn outline(out: &mut String, items: &[OutlineItem]) {
    out.push('[');
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str("{\"label\":");
        string(out, &item.title);
        out.push_str(&format!(",\"page\":{},\"children\":", item.page));
        outline(out, &item.children);
        out.push('}');
    }
    out.push(']');
}
