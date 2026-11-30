//! PDF support for the fumi reader, built on
//! [harumi](https://crates.io/crates/harumi): page sizes, the outline,
//! page text as glyphs with their boxes (for search, selection and
//! highlights), links, and rendering pages to RGBA pixels.
//!
//! Pages are numbered from 0 here, like sections in the rest of fumi.

use std::sync::{Arc, OnceLock};

use fumi_core::search::{self, Hit};
use harumi::{Document, FallbackFamily, FontFallbacks, RenderCache, RenderOptions, TextChar};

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

    fn from_harumi(f: FallbackFamily) -> Option<Self> {
        Some(match f {
            FallbackFamily::SansSerif => Family::Sans,
            FallbackFamily::Serif => Family::Serif,
            FallbackFamily::Monospace => Family::Mono,
            FallbackFamily::Gothic => Family::Gothic,
            FallbackFamily::Mincho => Family::Mincho,
            _ => return None,
        })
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
    /// Displayed size of each page in points (after /Rotate).
    sizes: Vec<(f32, f32)>,
    title: String,
    author: String,
    cache: Arc<RenderCache>,
    fonts: FontFallbacks,
    outline: OnceLock<Vec<OutlineItem>>,
    glyphs: Vec<OnceLock<Vec<Glyph>>>,
}

/// One glyph of a page's text, for search, selection and highlights.
#[derive(Debug, Clone, PartialEq)]
pub struct Glyph {
    /// What comes between the previous glyph and this one in the page's
    /// text: `""`, a word space `" "` or a line break `"\n"`.
    pub sep: &'static str,
    /// Its text: usually one character (a ligature gives its letters).
    pub text: String,
    /// Its box as fractions of the page: `[left, top, width, height]`,
    /// origin top-left.
    pub rect: [f32; 4],
    /// Set for glyphs of vertical writing.
    pub vertical: bool,
}

/// A link on a page.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    /// Clickable area as page fractions, `[left, top, width, height]`.
    pub rect: [f32; 4],
    pub target: LinkTarget,
}

/// Where a [`Link`] goes.
#[derive(Debug, Clone, PartialEq)]
pub enum LinkTarget {
    /// A web address (or another URI).
    Uri(String),
    /// A page of this document (0-based).
    Page(usize),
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
            glyphs: (0..n).map(|_| OnceLock::new()).collect(),
            doc,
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
        self.outline.get_or_init(|| {
            self.doc
                .outline()
                .map(|items| convert_outline(&items))
                .unwrap_or_default()
        })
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

    /// Families of stand-in font a page needs (for fonts it names but does
    /// not embed), found without rendering it, so they can be fetched first.
    pub fn needed_fonts(&self, page: usize) -> Vec<Family> {
        page_number(page)
            .ok()
            .and_then(|p| self.doc.fallback_families(p).ok())
            .unwrap_or_default()
            .into_iter()
            .filter_map(Family::from_harumi)
            .collect()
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

    /// The glyphs of a page, in content order, read on first use.
    pub fn glyphs(&self, page: usize) -> &[Glyph] {
        match self.glyphs.get(page) {
            Some(cell) => cell.get_or_init(|| {
                let Ok(p) = page_number(page) else {
                    return Vec::new();
                };
                let size = self.doc.page_size(p).ok().or(self.page_size(page));
                match (self.doc.extract_text_chars(p), size) {
                    (Ok(chars), Some(size)) => to_glyphs(&chars, size),
                    _ => Vec::new(),
                }
            }),
            None => &[],
        }
    }

    /// The text of a page, in content order, with word spaces and line
    /// breaks between glyphs where the layout has them.
    pub fn text(&self, page: usize) -> String {
        let mut out = String::new();
        for g in self.glyphs(page) {
            out.push_str(g.sep);
            out.push_str(&g.text);
        }
        out
    }

    /// Searches a page's text (case and full-/half-width insensitive).
    pub fn search(&self, page: usize, query: &str, context: usize, limit: usize) -> Vec<Hit> {
        search::find(&self.text(page), query, context, limit)
    }

    /// Rectangles of the matches of `query` on a page, as fractions of the
    /// page (`[left, top, width, height]`, origin top-left): one per line
    /// a match runs over.
    pub fn match_rects(&self, page: usize, query: &str) -> Vec<[f32; 4]> {
        let needle: Vec<char> = query.chars().map(search::fold).collect();
        if needle.is_empty() {
            return Vec::new();
        }
        let glyphs = self.glyphs(page);
        // Every character of the page text with the glyph it belongs to
        // (none for separators).
        let mut chars = Vec::new();
        for (gi, g) in glyphs.iter().enumerate() {
            chars.extend(g.sep.chars().map(|c| (search::fold(c), None)));
            chars.extend(g.text.chars().map(|c| (search::fold(c), Some(gi))));
        }
        let mut out = Vec::new();
        let mut i = 0;
        while i + needle.len() <= chars.len() {
            let window = &chars[i..i + needle.len()];
            if window.iter().zip(&needle).all(|(a, b)| a.0 == *b) {
                let mut first = None;
                let mut last = None;
                for gi in window.iter().filter_map(|c| c.1) {
                    if last == Some(gi) {
                        continue;
                    }
                    first.get_or_insert(gi);
                    last = Some(gi);
                }
                if let (Some(a), Some(b)) = (first, last) {
                    out.extend(span_rects(glyphs, a, b));
                }
                i += needle.len();
            } else {
                i += 1;
            }
        }
        out
    }

    /// Rectangles covering glyphs `from..=to` of a page, one per line, as
    /// page fractions.
    pub fn span_rects(&self, page: usize, from: usize, to: usize) -> Vec<[f32; 4]> {
        let glyphs = self.glyphs(page);
        if glyphs.is_empty() {
            return Vec::new();
        }
        let to = to.min(glyphs.len() - 1);
        if from > to {
            return Vec::new();
        }
        span_rects(glyphs, from, to)
    }

    /// The text of glyphs `from..=to` of a page.
    pub fn span_text(&self, page: usize, from: usize, to: usize) -> String {
        let glyphs = self.glyphs(page);
        let mut out = String::new();
        for (i, g) in glyphs
            .iter()
            .enumerate()
            .take(to.saturating_add(1))
            .skip(from)
        {
            if i > from {
                out.push_str(g.sep);
            }
            out.push_str(&g.text);
        }
        out
    }

    /// The links of a page: web addresses and places in this document.
    /// Links of other kinds (other files, scripts…) are left out.
    pub fn links(&self, page: usize) -> Vec<Link> {
        let Ok(p) = page_number(page) else {
            return Vec::new();
        };
        let Some((pw, ph)) = self.doc.page_size(p).ok().or(self.page_size(page)) else {
            return Vec::new();
        };
        let n = self.page_count();
        let mut out = Vec::new();
        for link in self.doc.links(p).unwrap_or_default() {
            let target = match &link.target {
                harumi::LinkTarget::Uri(uri) if !uri.trim().is_empty() => {
                    LinkTarget::Uri(uri.trim().to_owned())
                }
                harumi::LinkTarget::Page { page, .. } if *page >= 1 && (*page as usize) <= n => {
                    LinkTarget::Page(*page as usize - 1)
                }
                _ => continue,
            };
            let to_rect = |[x, y, w, h]: [f32; 4]| [x / pw, (ph - (y + h)) / ph, w / pw, h / ph];
            if link.quad_points.is_empty() {
                out.push(Link {
                    rect: to_rect(link.rect),
                    target,
                });
            } else {
                for q in &link.quad_points {
                    let xs = [q[0], q[2], q[4], q[6]];
                    let ys = [q[1], q[3], q[5], q[7]];
                    let x0 = xs.iter().copied().fold(f32::INFINITY, f32::min);
                    let x1 = xs.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                    let y0 = ys.iter().copied().fold(f32::INFINITY, f32::min);
                    let y1 = ys.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                    out.push(Link {
                        rect: to_rect([x0, y0, x1 - x0, y1 - y0]),
                        target: target.clone(),
                    });
                }
            }
        }
        out
    }
}

fn page_number(page: usize) -> Result<u32, Error> {
    u32::try_from(page + 1).map_err(|_| Error("page out of range".into()))
}

/// Glyphs with their boxes as page fractions and the separators between
/// them, from harumi's characters (page-local points, origin bottom-left).
fn to_glyphs(chars: &[TextChar], (pw, ph): (f32, f32)) -> Vec<Glyph> {
    let pw = pw.max(1.0);
    let ph = ph.max(1.0);
    let mut out: Vec<Glyph> = Vec::with_capacity(chars.len());
    let mut prev: Option<&TextChar> = None;
    for c in chars {
        if c.text.is_empty() {
            continue;
        }
        let sep = match prev {
            None => "",
            Some(p) => separator(p, c),
        };
        let [x, top, w, h] = c.bbox_top_left(ph);
        out.push(Glyph {
            sep,
            text: c.text.clone(),
            rect: [x / pw, top / ph, w / pw, h / ph],
            vertical: c.vertical,
        });
        prev = Some(c);
    }
    out
}

/// What separates glyph `b` from the glyph `a` before it: nothing, a word
/// space (a gap of more than 0.15 em, or 1 em between CJK characters) or a
/// line break (`b` is not on `a`'s line, or goes back along it).
fn separator(a: &TextChar, b: &TextChar) -> &'static str {
    let size = a.font_size.max(b.font_size).max(1.0);
    let (sin, cos) = a.rotation_degrees.to_radians().sin_cos();
    let dx = b.origin[0] - a.origin[0];
    let dy = b.origin[1] - a.origin[1];
    let along = dx * cos + dy * sin;
    let across = -dx * sin + dy * cos;
    if a.vertical != b.vertical
        || (a.rotation_degrees - b.rotation_degrees).abs() > 1.0
        || across.abs() > 0.5 * size
        || along < -0.5 * size
    {
        return "\n";
    }
    let space = |t: &str| t.chars().all(char::is_whitespace);
    if space(&a.text) || space(&b.text) {
        return "";
    }
    let gap = along - a.advance;
    let cjk = |t: &str| t.chars().any(is_cjk);
    let em = if cjk(&a.text) && cjk(&b.text) {
        1.0
    } else {
        0.15
    };
    if gap > em * size { " " } else { "" }
}

fn is_cjk(c: char) -> bool {
    matches!(c as u32,
        0x1100..=0x11FF | 0x2E80..=0x9FFF | 0xA960..=0xA97F | 0xAC00..=0xD7FF
        | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFFEF | 0x20000..=0x3FFFF)
}

/// Rectangles covering glyphs `from..=to`: one box per line.
fn span_rects(glyphs: &[Glyph], from: usize, to: usize) -> Vec<[f32; 4]> {
    let mut out: Vec<[f32; 4]> = Vec::new();
    let mut cur: Option<[f32; 4]> = None;
    for (i, g) in glyphs.iter().enumerate().take(to + 1).skip(from) {
        let [x, y, w, h] = g.rect;
        let (x1, y1) = (x + w, y + h);
        cur = Some(match cur {
            Some([cx, cy, cw, ch]) if i > from && g.sep != "\n" => {
                let (l, t) = (cx.min(x), cy.min(y));
                [l, t, (cx + cw).max(x1) - l, (cy + ch).max(y1) - t]
            }
            Some(r) => {
                out.push(r);
                g.rect
            }
            None => g.rect,
        });
    }
    out.extend(cur);
    out
}

/// harumi's outline tree (1-based pages, some unresolved) to ours.
/// An entry that goes nowhere takes its first child's page.
fn convert_outline(items: &[harumi::OutlineItem]) -> Vec<OutlineItem> {
    let mut out = Vec::new();
    for item in items {
        let children = convert_outline(&item.children);
        let page = match item.page {
            Some(p) if p >= 1 => Some(p as usize - 1),
            _ => children.first().map(|c| c.page),
        };
        let title = item.title.trim().to_owned();
        // An entry that goes nowhere (and has no children) is dropped.
        if let Some(page) = page {
            out.push(OutlineItem {
                title,
                page,
                children,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests;
