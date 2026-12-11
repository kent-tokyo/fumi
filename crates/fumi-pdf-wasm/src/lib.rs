//! WebAssembly bindings for PDF in the fumi reader. Kept apart from
//! `fumi-wasm` so the PDF engine is downloaded only when a PDF is opened.

use fumi_pdf::{Family, LinkTarget, OutlineItem, Pdf};
use wasm_bindgen::prelude::*;

/// An opened PDF.
#[wasm_bindgen]
pub struct PdfBook {
    pdf: Pdf,
}

fn js(e: impl std::fmt::Display) -> JsError {
    JsError::new(&e.to_string())
}

#[wasm_bindgen]
impl PdfBook {
    pub fn open(bytes: Box<[u8]>) -> Result<PdfBook, JsError> {
        Ok(Self {
            pdf: Pdf::open(bytes).map_err(js)?,
        })
    }

    /// Opens a PDF of `size` bytes of which only some ranges are loaded
    /// (HTTP range requests): `ranges` is `[start, end, …]` and `bytes`
    /// their contents, concatenated. Throws `missing bytes: a-b,…` until
    /// what opening needs is there; `fill()` and `takeMissing()` then load
    /// the rest as pages are read.
    #[wasm_bindgen(js_name = openSparse)]
    pub fn open_sparse(size: f64, ranges: &[f64], bytes: &[u8]) -> Result<PdfBook, JsError> {
        let mut chunks = Vec::new();
        let mut at = 0usize;
        for pair in ranges.as_chunks::<2>().0 {
            let n = (pair[1] - pair[0]).max(0.0) as usize;
            let Some(src) = bytes.get(at..at + n) else {
                return Err(JsError::new("range outside the bytes"));
            };
            chunks.push((pair[0] as u64, src.to_vec()));
            at += n;
        }
        Ok(Self {
            pdf: Pdf::open_sparse(size as u64, chunks).map_err(js)?,
        })
    }

    /// Loads `bytes` at `offset` into a PDF opened with `openSparse`.
    pub fn fill(&self, offset: f64, bytes: Box<[u8]>) {
        self.pdf.fill(offset as u64, bytes.into_vec());
    }

    /// Byte ranges reads since the last call needed and did not find, as
    /// `[start, end, …]`: load them with `fill()` and read again.
    #[wasm_bindgen(js_name = takeMissing)]
    pub fn take_missing(&self) -> Vec<f64> {
        self.pdf
            .take_missing()
            .iter()
            .flat_map(|r| [r.start as f64, r.end as f64])
            .collect()
    }

    #[wasm_bindgen(getter)]
    pub fn title(&self) -> String {
        self.pdf.title().into()
    }

    #[wasm_bindgen(getter)]
    pub fn author(&self) -> String {
        self.pdf.author().into()
    }

    #[wasm_bindgen(getter, js_name = pageCount)]
    pub fn page_count(&self) -> usize {
        self.pdf.page_count()
    }

    /// Page sizes in points, flattened as `[w0, h0, w1, h1, …]`.
    #[wasm_bindgen(js_name = pageSizes)]
    pub fn page_sizes(&self) -> Vec<f32> {
        (0..self.pdf.page_count())
            .flat_map(|i| {
                let (w, h) = self.pdf.page_size(i).unwrap_or((612.0, 792.0));
                [w, h]
            })
            .collect()
    }

    /// For a PDF read in parts: reads the sizes of up to `max` more pages
    /// (noting missing bytes for `takeMissing`) and returns how many are
    /// still unread. `pageSizes` gives the first page's size for those.
    #[wasm_bindgen(js_name = loadSizes)]
    pub fn load_sizes(&self, max: usize) -> usize {
        self.pdf.load_sizes(max)
    }

    /// The outline as JSON: `[{"label", "page", "children"}]`.
    #[wasm_bindgen(js_name = outlineJson)]
    pub fn outline_json(&self) -> String {
        let mut out = String::new();
        outline(&mut out, self.pdf.outline());
        out
    }

    /// Renders a page to fit `width` × `height` pixels.
    pub fn render(&self, page: usize, width: u32, height: u32) -> Result<Rendered, JsError> {
        let r = self.pdf.render(page, width, height).map_err(js)?;
        Ok(Rendered {
            width: r.width,
            height: r.height,
            data: r.data,
            missing: r
                .missing
                .iter()
                .map(|f| f.name())
                .collect::<Vec<_>>()
                .join(","),
        })
    }

    /// Sets the stand-in font for `family` ("sans", "serif", "mono",
    /// "gothic", "mincho", "song-sc", "hei-sc", "ming-tc", "hei-tc",
    /// "batang-kr" or "gothic-kr"), for fonts the PDF does not embed.
    #[wasm_bindgen(js_name = setFont)]
    pub fn set_font(&mut self, family: &str, data: Box<[u8]>) -> Result<(), JsError> {
        let f = Family::from_name(family).ok_or_else(|| JsError::new("unknown font family"))?;
        self.pdf.set_font(f, data);
        Ok(())
    }

    /// Searches every page. JSON: `[{"section", "occurrence", "before",
    /// "match", "after"}]`, like `Book.search`.
    pub fn search(&self, query: &str, limit: usize) -> String {
        let mut out = String::from("[");
        let mut found = 0;
        for page in 0..self.pdf.page_count() {
            if found >= limit {
                break;
            }
            for hit in self.pdf.search(page, query, 24, limit - found) {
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

    /// Match rectangles on a page as page fractions, flattened as
    /// `[left, top, width, height, …]`.
    #[wasm_bindgen(js_name = matchRects)]
    pub fn match_rects(&self, page: usize, query: &str) -> Vec<f32> {
        self.pdf
            .match_rects(page, query)
            .into_iter()
            .flatten()
            .collect()
    }
}

#[wasm_bindgen]
impl PdfBook {
    /// The text layer of a page as JSON: `{"text": [..], "sep": "..",
    /// "vertical": [..]}`, one entry per glyph (`sep` has one character per
    /// glyph: `_` for none, ` ` for a word space, `n` for a line break).
    /// Boxes come from [`glyphRects`](Self::glyph_rects).
    #[wasm_bindgen(js_name = glyphsJson)]
    pub fn glyphs_json(&self, page: usize) -> String {
        let glyphs = self.pdf.glyphs(page);
        let mut out = String::from("{\"text\":[");
        for (i, g) in glyphs.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            string(&mut out, &g.text);
        }
        out.push_str("],\"sep\":\"");
        for g in glyphs {
            out.push(match g.sep {
                " " => ' ',
                "\n" => 'n',
                _ => '_',
            });
        }
        out.push_str("\",\"vertical\":[");
        for (i, g) in glyphs.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push(if g.vertical { '1' } else { '0' });
        }
        out.push_str("]}");
        out
    }

    /// Glyph boxes of a page as page fractions, flattened as
    /// `[left, top, width, height, …]`.
    #[wasm_bindgen(js_name = glyphRects)]
    pub fn glyph_rects(&self, page: usize) -> Vec<f32> {
        self.pdf.glyphs(page).iter().flat_map(|g| g.rect).collect()
    }

    /// Boxes covering glyphs `from..=to` of a page, one per line, flattened
    /// like `matchRects`.
    #[wasm_bindgen(js_name = spanRects)]
    pub fn span_rects(&self, page: usize, from: usize, to: usize) -> Vec<f32> {
        self.pdf
            .span_rects(page, from, to)
            .into_iter()
            .flatten()
            .collect()
    }

    /// The text of glyphs `from..=to` of a page.
    #[wasm_bindgen(js_name = spanText)]
    pub fn span_text(&self, page: usize, from: usize, to: usize) -> String {
        self.pdf.span_text(page, from, to)
    }

    /// Links of a page as JSON: `[{"rect": [l, t, w, h], "uri": ".."} |
    /// {"rect": [..], "page": n}]`, rects as page fractions.
    #[wasm_bindgen(js_name = linksJson)]
    pub fn links_json(&self, page: usize) -> String {
        let mut out = String::from("[");
        for (i, l) in self.pdf.links(page).iter().enumerate() {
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

    /// Comma-separated font families a page needs for fonts it does not
    /// embed, found without rendering it.
    #[wasm_bindgen(js_name = neededFonts)]
    pub fn needed_fonts(&self, page: usize) -> String {
        self.pdf
            .needed_fonts(page)
            .iter()
            .map(|f| f.name())
            .collect::<Vec<_>>()
            .join(",")
    }
}

/// A PDF's id from its size, its first 1024 and its last 2048 bytes (the
/// same whether it is read whole or in parts).
#[wasm_bindgen(js_name = pdfId)]
pub fn pdf_id(size: f64, head: &[u8], tail: &[u8]) -> String {
    fumi_pdf::fingerprint(size as u64, head, tail)
}

/// RGBA8 pixels of a rendered page.
#[wasm_bindgen]
pub struct Rendered {
    #[wasm_bindgen(readonly)]
    pub width: u32,
    #[wasm_bindgen(readonly)]
    pub height: u32,
    data: Vec<u8>,
    missing: String,
}

#[wasm_bindgen]
impl Rendered {
    /// Takes the pixels (leaves this empty).
    pub fn take(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.data)
    }

    /// Comma-separated font families the page needed but did not have
    /// (their text was not drawn).
    #[wasm_bindgen(getter)]
    pub fn missing(&self) -> String {
        self.missing.clone()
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

fn string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outline_and_search_json() {
        let bytes = include_bytes!("../../fumi-pdf/tests/data/sample.pdf");
        let book = PdfBook::open(bytes.to_vec().into()).unwrap();
        assert_eq!(book.page_count(), 3);
        assert_eq!(book.page_sizes()[..2], [400.0, 600.0]);
        assert_eq!(
            book.outline_json(),
            r#"[{"label":"Part one","page":0,"children":[{"label":"Chapter two","page":1,"children":[]}]},{"label":"Part three","page":2,"children":[]}]"#
        );
        let r = book.search("cat", 10);
        assert!(
            r.starts_with(r#"[{"section":0,"occurrence":0,"before":"Hello ","match":"cat""#),
            "{r}"
        );
        assert_eq!(r.matches("section").count(), 2);
        assert_eq!(book.match_rects(1, "cat").len(), 4);
        let mut book = book;
        assert_eq!(book.render(0, 100, 100).unwrap().missing(), "sans");
        let font = include_bytes!("../../fumi-pdf/tests/data/box.ttf");
        book.set_font("sans", font.to_vec().into()).unwrap();
        assert_eq!(book.render(0, 100, 100).unwrap().missing(), "");
    }

    #[test]
    fn text_layer_json() {
        let bytes = include_bytes!("../../fumi-pdf/tests/data/sample.pdf");
        let book = PdfBook::open(bytes.to_vec().into()).unwrap();
        let j = book.glyphs_json(0);
        assert!(
            j.starts_with(r#"{"text":["H","e","l","l","o"," ","c""#),
            "{j}"
        );
        assert!(j.contains(r#""sep":"_____"#), "{j}");
        let n = j.matches(',').count();
        assert!(n > 10);
        assert_eq!(book.glyph_rects(0).len() % 4, 0);
        assert_eq!(book.span_text(0, 6, 8), "cat");
        assert_eq!(book.span_rects(0, 6, 8).len(), 4);
        assert_eq!(book.links_json(0), "[]");
        assert_eq!(book.needed_fonts(0), "sans");
    }
}
