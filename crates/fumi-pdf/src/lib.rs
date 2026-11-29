//! PDF support for the fumi reader, built on
//! [harumi](https://crates.io/crates/harumi): page sizes, the outline,
//! page text for search (with match rectangles for highlighting), and
//! rendering pages to RGBA pixels.
//!
//! Pages are numbered from 0 here, like sections in the rest of fumi.

use std::sync::{Arc, OnceLock};

use fumi_core::search::{self, Hit};
use harumi::{Document, RenderCache, RenderOptions, TextFragment};

pub use harumi;

/// An error opening or reading a PDF.
#[derive(Debug)]
pub struct Error(String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

impl From<harumi::Error> for Error {
    fn from(e: harumi::Error) -> Self {
        Self(e.to_string())
    }
}

/// One entry of the document outline.
#[derive(Debug, Clone, PartialEq)]
pub struct OutlineItem {
    pub title: String,
    /// Target page (0-based).
    pub page: usize,
    pub children: Vec<OutlineItem>,
}

/// A rendered page: straight RGBA8 pixels, row-major, top row first.
#[derive(Debug, Clone)]
pub struct Raster {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

/// An opened PDF.
pub struct Pdf {
    doc: Document,
    bytes: Box<[u8]>,
    /// Displayed size of each page in points (after /Rotate).
    sizes: Vec<(f32, f32)>,
    title: String,
    author: String,
    cache: Arc<RenderCache>,
    outline: OnceLock<Vec<OutlineItem>>,
    runs: Vec<OnceLock<Vec<TextFragment>>>,
}

/// Points are measured at this scale, so sizes keep sub-point precision.
const MEASURE: f32 = 8.0;

impl Pdf {
    /// Opens a PDF from its bytes.
    pub fn open(bytes: Box<[u8]>) -> Result<Self, Error> {
        let doc = Document::from_bytes(&bytes)?;
        let n = doc.page_count();
        let measure = RenderOptions::new().with_scale(MEASURE);
        let sizes = (1..=n)
            .map(|p| {
                doc.render_size(p, &measure)
                    .map(|(w, h)| (w as f32 / MEASURE, h as f32 / MEASURE))
                    .unwrap_or((612.0, 792.0))
            })
            .collect();
        let meta = doc.metadata().unwrap_or_default();
        let clean = |s: Option<String>| {
            s.map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty() && s != "untitled")
                .unwrap_or_default()
        };
        Ok(Self {
            title: clean(meta.title),
            author: clean(meta.author),
            sizes,
            cache: Arc::new(RenderCache::with_limit(64 << 20)),
            outline: OnceLock::new(),
            runs: (0..n).map(|_| OnceLock::new()).collect(),
            doc,
            bytes,
        })
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn author(&self) -> &str {
        &self.author
    }

    pub fn page_count(&self) -> usize {
        self.sizes.len()
    }

    /// Displayed size of a page in points.
    pub fn page_size(&self, page: usize) -> Option<(f32, f32)> {
        self.sizes.get(page).copied()
    }

    /// The document outline (bookmarks), read on first use.
    pub fn outline(&self) -> &[OutlineItem] {
        self.outline.get_or_init(|| read_outline(&self.bytes))
    }

    /// Renders a page to fit inside `width` × `height` pixels, keeping its
    /// aspect ratio, on a white background.
    pub fn render(&self, page: usize, width: u32, height: u32) -> Result<Raster, Error> {
        let opts = RenderOptions::new()
            .with_fit(width.max(1), height.max(1))
            .with_cache(self.cache.clone());
        let r = self.doc.render_page(page_number(page)?, &opts)?;
        Ok(Raster {
            width: r.width,
            height: r.height,
            data: r.data,
        })
    }

    fn runs(&self, page: usize) -> &[TextFragment] {
        match self.runs.get(page) {
            Some(cell) => cell.get_or_init(|| {
                page_number(page)
                    .ok()
                    .and_then(|p| self.doc.extract_text_runs(p).ok())
                    .unwrap_or_default()
            }),
            None => &[],
        }
    }

    /// The text of a page, in content order.
    pub fn text(&self, page: usize) -> String {
        self.runs(page).iter().map(|r| r.text.as_str()).collect()
    }

    /// Searches a page's text (case and full-/half-width insensitive).
    pub fn search(&self, page: usize, query: &str, context: usize, limit: usize) -> Vec<Hit> {
        search::find(&self.text(page), query, context, limit)
    }

    /// Rectangles of the matches of `query` on a page, as fractions of the
    /// page (`[left, top, width, height]`, origin top-left).
    pub fn match_rects(&self, page: usize, query: &str) -> Vec<[f32; 4]> {
        let Some((pw, ph)) = self.page_size(page) else {
            return Vec::new();
        };
        let needle: Vec<char> = query.chars().map(search::fold).collect();
        if needle.is_empty() {
            return Vec::new();
        }
        let runs = self.runs(page);
        // Every character with the run it belongs to and its index there.
        let mut chars = Vec::new();
        for (ri, run) in runs.iter().enumerate() {
            let n = run.text.chars().count();
            for (ci, c) in run.text.chars().enumerate() {
                chars.push((search::fold(c), ri, ci, n));
            }
        }
        let mut out = Vec::new();
        let mut i = 0;
        while i + needle.len() <= chars.len() {
            if chars[i..i + needle.len()]
                .iter()
                .zip(&needle)
                .all(|(a, b)| a.0 == *b)
            {
                // One rectangle per run the match touches.
                let mut j = i;
                while j < i + needle.len() {
                    let (_, ri, start, n) = chars[j];
                    let mut end = start;
                    while j + 1 < i + needle.len() && chars[j + 1].1 == ri {
                        j += 1;
                        end = chars[j].2;
                    }
                    out.push(run_rect(&runs[ri], start, end + 1, n, pw, ph));
                    j += 1;
                }
                i += needle.len();
            } else {
                i += 1;
            }
        }
        out
    }
}

fn page_number(page: usize) -> Result<u32, Error> {
    u32::try_from(page + 1).map_err(|_| Error("page out of range".into()))
}

/// The box of characters `start..end` of a run of `n` characters, assuming
/// equal advances, as page fractions.
fn run_rect(run: &TextFragment, start: usize, end: usize, n: usize, pw: f32, ph: f32) -> [f32; 4] {
    let n = n.max(1) as f32;
    let a = run.width * start as f32 / n;
    let b = run.width * end as f32 / n;
    let h = run.height.max(1.0);
    // Corners in PDF space (origin bottom-left, y up).
    let (x0, y0, x1, y1) = match (run.rotation_degrees.rem_euclid(360.0) / 90.0).round() as i32 {
        // Vertical writing, top to bottom.
        3 => (run.x - h / 2.0, run.y - b, run.x + h / 2.0, run.y - a),
        // Bottom to top.
        1 => (run.x - h / 2.0, run.y + a, run.x + h / 2.0, run.y + b),
        // Right to left (upside down).
        2 => (run.x - b, run.y - 0.8 * h, run.x - a, run.y + 0.2 * h),
        _ => (run.x + a, run.y - 0.2 * h, run.x + b, run.y + 0.8 * h),
    };
    [x0 / pw, (ph - y1) / ph, (x1 - x0) / pw, (y1 - y0) / ph]
}

fn read_outline(bytes: &[u8]) -> Vec<OutlineItem> {
    let Ok(doc) = harumi::lopdf::Document::load_mem(bytes) else {
        return Vec::new();
    };
    let Ok(toc) = doc.get_toc() else {
        return Vec::new();
    };
    // Flat (level, title, page) entries to a tree.
    let mut root: Vec<OutlineItem> = Vec::new();
    for e in toc.toc {
        let item = OutlineItem {
            title: e.title.trim().to_owned(),
            page: e.page.saturating_sub(1),
            children: Vec::new(),
        };
        let mut list = &mut root;
        for _ in 1..e.level.max(1) {
            if list.is_empty() {
                break;
            }
            let last = list.len() - 1;
            list = &mut list[last].children;
        }
        list.push(item);
    }
    root
}

#[cfg(test)]
mod tests;
