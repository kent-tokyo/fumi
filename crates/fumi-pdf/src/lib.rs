//! PDF support for the fumi reader, built on
//! [harumi](https://crates.io/crates/harumi): page sizes, the outline,
//! page text for search (with match rectangles for highlighting), and
//! rendering pages to RGBA pixels.
//!
//! Pages are numbered from 0 here, like sections in the rest of fumi.

use std::sync::{Arc, OnceLock};

use fumi_core::search::{self, Hit};
use harumi::{Document, FallbackFamily, FontFallbacks, RenderCache, RenderOptions, TextFragment};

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
    /// Fallback fonts the page needed but did not have: text in those
    /// fonts was not drawn. Supply one with [`Pdf::set_font`] and render
    /// again.
    pub missing: Vec<Family>,
}

/// A family of stand-in font, for fonts a PDF names but does not embed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    /// Latin sans-serif (Helvetica, Arial…).
    Sans,
    /// Latin serif (Times…).
    Serif,
    /// Monospaced (Courier…).
    Mono,
    /// CJK sans-serif (Gothic, Hei, Gulim…).
    Gothic,
    /// CJK serif (Mincho, Song, Ming, Batang…).
    Mincho,
}

impl Family {
    pub const ALL: [Family; 5] = [
        Family::Sans,
        Family::Serif,
        Family::Mono,
        Family::Gothic,
        Family::Mincho,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Family::Sans => "sans",
            Family::Serif => "serif",
            Family::Mono => "mono",
            Family::Gothic => "gothic",
            Family::Mincho => "mincho",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.name() == name)
    }

    fn harumi(self) -> FallbackFamily {
        match self {
            Family::Sans => FallbackFamily::SansSerif,
            Family::Serif => FallbackFamily::Serif,
            Family::Mono => FallbackFamily::Monospace,
            Family::Gothic => FallbackFamily::Gothic,
            Family::Mincho => FallbackFamily::Mincho,
        }
    }

    /// The family a PDF font name calls for (as harumi would choose it).
    pub fn for_font(base_font: &str) -> Self {
        // Strip a subset tag ("ABCDEF+") and decode #xx escapes.
        let name = base_font.split_once('+').map_or(base_font, |(_, n)| n);
        let lower = decode_name(name).to_lowercase();
        let has = |keys: &[&str]| keys.iter().any(|k| lower.contains(k));
        let cjk = !lower.is_ascii()
            || has(&[
                "mincho",
                "gothic",
                "ming",
                "song",
                "hei",
                "kai",
                "batang",
                "gulim",
                "dotum",
                "ryumin",
                "gothicbbb",
                "kozmin",
                "kozgo",
                "hiragino",
                "meiryo",
                "msgothic",
                "ms-gothic",
                "msmincho",
                "ms-mincho",
                "yugothic",
                "yumincho",
                "simsun",
                "simhei",
                "mingliu",
                "heisei",
                "sourcehan",
                "notosanscjk",
                "notoserifcjk",
                "-90ms-rksj",
                "unijis",
                "utf16-h",
                "-rksj",
            ]);
        if cjk {
            if has(&[
                "mincho", "ming", "song", "batang", "ryumin", "kozmin", "serif",
            ]) {
                Family::Mincho
            } else {
                Family::Gothic
            }
        } else if has(&["courier", "mono"]) {
            Family::Mono
        } else if has(&["times", "roman", "georgia", "garamond", "serif"]) && !has(&["sans"]) {
            Family::Serif
        } else {
            Family::Sans
        }
    }
}

fn decode_name(name: &str) -> String {
    let b = name.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'#'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(&name[i + 1..i + 3], 16)
        {
            out.push(v);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    // Names of Japanese fonts are often Shift_JIS; any non-ASCII byte is
    // enough to mark them as CJK, so a lossy decode is fine.
    String::from_utf8_lossy(&out).into_owned()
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
    fonts: FontFallbacks,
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
            fonts: FontFallbacks::new(),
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

    /// Uses `data` (a TrueType / OpenType font) for text in fonts of
    /// `family` that the PDF does not embed. Any font that is set also
    /// stands in for families that have none.
    pub fn set_font(&mut self, family: Family, data: impl Into<Arc<[u8]>>) {
        self.fonts = std::mem::take(&mut self.fonts).with(family.harumi(), data);
        // Fonts are cached per document with their stand-ins.
        self.cache.clear();
    }

    /// Whether a stand-in font is set for `family`.
    pub fn has_font(&self, family: Family) -> bool {
        self.fonts.has(family.harumi())
    }

    /// Renders a page to fit inside `width` × `height` pixels, keeping its
    /// aspect ratio, on a white background.
    pub fn render(&self, page: usize, width: u32, height: u32) -> Result<Raster, Error> {
        let opts = RenderOptions::new()
            .with_fit(width.max(1), height.max(1))
            .with_cache(self.cache.clone())
            .with_fallback_fonts(self.fonts.clone());
        let r = self.doc.render_page(page_number(page)?, &opts)?;
        let mut missing = Vec::new();
        for w in &r.warnings {
            // "font NAME is not embedded and no fallback font is configured; …"
            if let Some(rest) = w.message.strip_prefix("font ")
                && let Some((name, _)) = rest.split_once(" is not embedded and no fallback")
            {
                let f = Family::for_font(name);
                if !missing.contains(&f) {
                    missing.push(f);
                }
            }
        }
        Ok(Raster {
            width: r.width,
            height: r.height,
            data: r.data,
            missing,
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
