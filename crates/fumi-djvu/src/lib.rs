//! DjVu documents (scanned books) for the fumi reader.

#![forbid(unsafe_code)]

use std::sync::OnceLock;

use djvu_rs::annotation::Shape;
use djvu_rs::djvu_render::{RenderOptions, render_pixmap};
use djvu_rs::text::{TextZone, TextZoneKind};
use djvu_rs::{DjVuBookmark, DjVuDocument, DjVuPage, Rotation};
use fumi_core::glyph::Glyph;

/// The most pixels one page is rendered to.
const MAX_PIXELS: u64 = 64 << 20;

/// Why a document could not be opened or a page rendered.
#[derive(Debug)]
pub struct Error(String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DjVu: {}", self.0)
    }
}

impl std::error::Error for Error {}

/// An entry of the outline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutlineItem {
    pub title: String,
    /// Zero-based page.
    pub page: usize,
    pub children: Vec<OutlineItem>,
}

/// Where a link goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkTarget {
    Uri(String),
    /// Zero-based page.
    Page(usize),
}

/// A link on a page: its box as page fractions from the top left.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub rect: [f32; 4],
    pub target: LinkTarget,
}

/// RGBA8 pixels of a rendered page.
#[derive(Debug)]
pub struct Raster {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

/// An opened DjVu document.
pub struct Djvu {
    doc: DjVuDocument,
    title: String,
    author: String,
    /// Component ids and titles of the pages, for internal links.
    names: Vec<(String, String)>,
    outline: OnceLock<Vec<OutlineItem>>,
    glyphs: Vec<OnceLock<Vec<Glyph>>>,
}

/// The size a page is shown at, in pixels: rotated by its own flag.
fn display_size(page: &DjVuPage) -> (u32, u32) {
    let (w, h) = (u32::from(page.width()), u32::from(page.height()));
    match page.rotation() {
        Rotation::Cw90 | Rotation::Ccw90 => (h, w),
        _ => (w, h),
    }
}

impl Djvu {
    pub fn open(bytes: &[u8]) -> Result<Self, Error> {
        let doc = DjVuDocument::parse(bytes).map_err(|e| Error(e.to_string()))?;
        if doc.page_count() == 0 {
            return Err(Error("no pages".into()));
        }
        let meta = doc.metadata().ok().flatten().unwrap_or_default();
        let names = doc
            .component_directory()
            .unwrap_or_default()
            .into_iter()
            .filter(|c| c.kind == 'P')
            .map(|c| (c.id, c.title))
            .collect();
        Ok(Self {
            title: meta.title.unwrap_or_default(),
            author: meta.author.unwrap_or_default(),
            names,
            outline: OnceLock::new(),
            glyphs: std::iter::repeat_with(OnceLock::new)
                .take(doc.page_count())
                .collect(),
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
        self.doc.page_count()
    }

    /// The size of a page in points (1/72 inch), from its pixels and dpi.
    pub fn page_size(&self, page: usize) -> Option<(f32, f32)> {
        let p = self.doc.page(page).ok()?;
        let (w, h) = display_size(p);
        let dpi = f32::from(p.dpi().max(25));
        Some((w as f32 * 72.0 / dpi, h as f32 * 72.0 / dpi))
    }

    /// The page an internal link (`#…`) names: a page's id or title, or its
    /// number.
    fn resolve(&self, url: &str) -> Option<usize> {
        let name = url.strip_prefix('#')?;
        self.names
            .iter()
            .position(|(id, _)| id == name)
            .or_else(|| self.names.iter().position(|(_, title)| title == name))
            .or_else(|| name.parse::<usize>().ok()?.checked_sub(1))
            .filter(|&p| p < self.page_count())
    }

    pub fn outline(&self) -> &[OutlineItem] {
        self.outline
            .get_or_init(|| self.outline_of(self.doc.bookmarks(), 0))
    }

    fn outline_of(&self, marks: &[DjVuBookmark], depth: usize) -> Vec<OutlineItem> {
        let mut out = Vec::new();
        for m in marks {
            let children = if depth < 16 {
                self.outline_of(&m.children, depth + 1)
            } else {
                Vec::new()
            };
            // An entry without a page of its own takes its first child's.
            match self
                .resolve(&m.url)
                .or_else(|| children.first().map(|c| c.page))
            {
                Some(page) => out.push(OutlineItem {
                    title: m.title.trim().to_owned(),
                    page,
                    children,
                }),
                None => out.extend(children),
            }
        }
        out
    }

    /// Renders a page to fit `width` × `height` pixels.
    pub fn render(&self, page: usize, width: u32, height: u32) -> Result<Raster, Error> {
        let p = self.doc.page(page).map_err(|e| Error(e.to_string()))?;
        if u64::from(width) * u64::from(height) > MAX_PIXELS {
            return Err(Error("page too large to render".into()));
        }
        let mut opts = RenderOptions::fit_to_box(p, width.max(1), height.max(1));
        // Show what decodes of a damaged page.
        opts.permissive = true;
        let px = render_pixmap(p, &opts).map_err(|e| Error(e.to_string()))?;
        Ok(Raster {
            width: px.width,
            height: px.height,
            data: px.data,
        })
    }

    /// The glyphs of a page's text layer; empty for a scan without one.
    pub fn glyphs(&self, page: usize) -> &[Glyph] {
        match (self.glyphs.get(page), self.doc.page(page)) {
            (Some(cell), Ok(p)) => cell.get_or_init(|| {
                let (w, h) = display_size(p);
                let layer = p.text_layer_at_size(w, h).ok().flatten();
                let mut out = Vec::new();
                if let Some(layer) = layer {
                    let mut brk = Break::None;
                    for zone in &layer.zones {
                        collect(
                            zone,
                            (w.max(1) as f32, h.max(1) as f32),
                            &mut brk,
                            &mut out,
                            0,
                        );
                    }
                }
                out
            }),
            _ => &[],
        }
    }

    /// The links of a page.
    pub fn links(&self, page: usize) -> Vec<Link> {
        let Ok(p) = self.doc.page(page) else {
            return Vec::new();
        };
        let (w, h) = (f32::from(p.width().max(1)), f32::from(p.height().max(1)));
        p.hyperlinks()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|a| {
                let (Shape::Rect(r) | Shape::Oval(r) | Shape::Text(r)) = a.shape else {
                    return None;
                };
                let target = match self.resolve(&a.url) {
                    Some(page) => LinkTarget::Page(page),
                    None if ["http://", "https://", "mailto:"]
                        .iter()
                        .any(|s| a.url.starts_with(s)) =>
                    {
                        LinkTarget::Uri(a.url)
                    }
                    None => return None,
                };
                // Annotation coordinates start at the bottom left.
                let rect = [
                    r.x as f32 / w,
                    (h - (r.y as f32 + r.height as f32)) / h,
                    r.width as f32 / w,
                    r.height as f32 / h,
                ];
                Some(Link { rect, target })
            })
            .collect()
    }
}

/// What separates the next glyph from the last.
#[derive(Clone, Copy, PartialEq)]
enum Break {
    None,
    Word,
    Line,
}

fn is_cjk(c: char) -> bool {
    matches!(c as u32,
        0x1100..=0x11FF | 0x2E80..=0x9FFF | 0xA960..=0xA97F | 0xAC00..=0xD7FF
        | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFFEF | 0x20000..=0x3FFFF)
}

/// Adds the glyphs of `zone`: the box of a zone without children is shared
/// out among its characters.
fn collect(zone: &TextZone, size: (f32, f32), brk: &mut Break, out: &mut Vec<Glyph>, depth: usize) {
    let level = match zone.kind {
        TextZoneKind::Character => Break::None,
        TextZoneKind::Word => Break::Word,
        _ => Break::Line,
    };
    if level == Break::Line || (level == Break::Word && *brk == Break::None) {
        *brk = level;
    }
    if !zone.children.is_empty() {
        if depth < 16 {
            for child in &zone.children {
                collect(child, size, brk, out, depth + 1);
            }
        }
        return;
    }
    let chars: Vec<char> = zone
        .text
        .chars()
        .filter(|c| !c.is_control() && *c != ' ')
        .collect();
    if chars.is_empty() {
        return;
    }
    let (w, h) = size;
    let r = &zone.rect;
    let n = chars.len() as f32;
    let vertical = r.height > r.width.saturating_mul(3) / 2 && chars.len() > 1 && is_cjk(chars[0]);
    for (i, c) in chars.into_iter().enumerate() {
        let sep = match (out.last(), *brk) {
            (None, _) => "",
            (_, Break::Line) => "\n",
            // No space between CJK words.
            (Some(prev), Break::Word) if !(is_cjk(c) && prev.text.chars().all(is_cjk)) => " ",
            _ => "",
        };
        let at = i as f32 / n;
        let rect = if vertical {
            [
                r.x as f32 / w,
                (r.y as f32 + r.height as f32 * at) / h,
                r.width as f32 / w,
                r.height as f32 / n / h,
            ]
        } else {
            [
                (r.x as f32 + r.width as f32 * at) / w,
                r.y as f32 / h,
                r.width as f32 / n / w,
                r.height as f32 / h,
            ]
        };
        out.push(Glyph {
            sep,
            text: c.to_string(),
            rect,
            vertical,
        });
        *brk = Break::None;
    }
}

#[cfg(test)]
mod tests;
