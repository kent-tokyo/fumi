//! WebAssembly bindings used by the `<fumi-reader>` web component.
//!
//! Calls cross the JS boundary once per section or resource, never per
//! glyph or per pixel, so the bridge cost stays negligible. The book's bytes
//! are moved into WASM memory once and parsed lazily from there.

#![forbid(unsafe_code)]

mod json;
mod sniff;

use sniff::classify;
pub use sniff::detect;

use fumi_aozora::AozoraBook;
use fumi_comic::Comic;
use fumi_core::zip::ZipArchive;
use fumi_core::{PageProgression, Slot};
use fumi_epub::{Epub, NavPoint};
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

#[wasm_bindgen]
extern "C" {
    /// `globalThis.fumiTryDecode(label, bytes)`: decodes text with
    /// `TextDecoder`; `undefined` for an unknown label. Set by the worker.
    #[wasm_bindgen(js_namespace = globalThis, js_name = fumiTryDecode)]
    fn try_decode(label: &str, bytes: &[u8]) -> Option<String>;
}

/// The text of a file, kept in WASM memory so that opening it as a book
/// copies it no more than needed.
#[wasm_bindgen]
pub struct Text(String);

#[wasm_bindgen]
impl Text {
    /// Decodes a file: by its byte order mark, the encoding it declares, if
    /// any, or else the one it seems to be in.
    pub fn decode(bytes: &[u8], declared: Option<String>) -> Text {
        Text(fumi_core::charset::decode_text_with(
            bytes,
            declared.as_deref(),
            &try_decode,
        ))
    }

    /// Whether the text is Japanese, to be opened as Aozora Bunko text.
    #[wasm_bindgen(getter)]
    pub fn japanese(&self) -> bool {
        is_japanese(&self.0)
    }

    /// Whether it has notes that name characters (see `fumi-gaiji-wasm`).
    #[wasm_bindgen(getter, js_name = hasNotes)]
    pub fn has_notes(&self) -> bool {
        fumi_aozora::gaiji::has_notes(&self.0)
    }

    /// The text, which is given away.
    #[wasm_bindgen(js_name = intoString)]
    pub fn into_string(self) -> String {
        self.0
    }

    /// Opens the text as an Aozora Bunko book (see `Book.openAozora`).
    pub fn open(self, zip: Option<Box<[u8]>>) -> Result<Book, JsError> {
        Book::open_aozora(&self.0, zip)
    }
}

/// The start of `text`, at most `chars` characters.
fn head(text: &str, chars: usize) -> &str {
    text.char_indices()
        .nth(chars)
        .map_or(text, |(i, _)| &text[..i])
}

/// Whether text is Japanese: Aozora Bunko annotations, or the language of
/// its characters. A Project Gutenberg text takes the Aozora path only with
/// Aozora notation (ruby in 《》); hard-wrapped Japanese without it reads
/// better as plain text, whose converter joins the lines (and sets Japanese
/// vertically).
fn is_japanese(text: &str) -> bool {
    if text.contains("［＃") {
        return true;
    }
    let start = head(text, 32_768);
    if fumi_core::gutenberg::split(start).is_some() {
        return start
            .lines()
            .filter_map(|l| l.split_once(':'))
            .any(|(k, v)| {
                k.eq_ignore_ascii_case("language")
                    && fumi_core::gutenberg::language_code(v) == Some("ja")
            })
            && has_kana_ruby(text);
    }
    fumi_text::guess_language(head(text, 65_536)) == "ja"
}

/// Whether the text has ruby: kana in 《》 after a kana or kanji.
fn has_kana_ruby(text: &str) -> bool {
    let kana = |c: char| ('\u{3041}'..='\u{30ff}').contains(&c);
    text.match_indices('《').any(|(i, open)| {
        let base = text[..i].chars().next_back();
        let ruby = &text[i + open.len()..];
        let n = ruby.chars().take(21).take_while(|&c| kana(c)).count();
        base.is_some_and(|c| kana(c) || ('\u{4e00}'..='\u{9fff}').contains(&c))
            && (1..=20).contains(&n)
            && ruby.chars().nth(n) == Some('》')
    })
}

/// Style sheets or `style` attributes with the standard form added after each
/// prefixed EPUB declaration.
#[wasm_bindgen(js_name = standardizeCss)]
pub fn standardize_css(css: Vec<String>) -> Vec<String> {
    css.iter()
        .map(|c| fumi_epub::standardize_css(c).into_owned())
        .collect()
}

/// Author-defined comic panels (`fumi-panels.json`) for the pages at `paths`:
/// for each page given, its index, the number of its panels and x, y, width
/// and height of each. `undefined` when the data is unusable as a whole.
#[wasm_bindgen(js_name = parsePanelData)]
pub fn parse_panel_data(json: &str, paths: Vec<String>) -> Option<Vec<f64>> {
    let pages = fumi_core::panel_data::parse(json, &paths)?;
    let mut out = Vec::new();
    for (index, panels) in pages {
        out.extend([index as f64, panels.len() as f64]);
        out.extend(panels.iter().flatten());
    }
    Some(out)
}

/// Returns the raw bytes of the first `.txt` entry of an Aozora Bunko ZIP,
/// for `Text.decode`.
#[wasm_bindgen(js_name = aozoraTextEntry)]
pub fn aozora_text_entry(bytes: &[u8]) -> Result<Vec<u8>, JsError> {
    let zip = ZipArchive::new(bytes).map_err(js)?;
    let entry = text_entry(&zip).ok_or_else(|| JsError::new("no .txt file in the archive"))?;
    Ok(zip.read_entry(entry).map_err(js)?.into_owned())
}

fn text_entry<D: AsRef<[u8]>>(zip: &ZipArchive<D>) -> Option<&fumi_core::zip::ZipEntry> {
    zip.entries()
        .iter()
        .find(|e| !e.is_dir() && e.name.to_ascii_lowercase().ends_with(".txt"))
}

/// A stable 16-hex-digit fingerprint of a file, used to key saved reading
/// positions and bookmarks.
#[wasm_bindgen]
pub fn fingerprint(bytes: &[u8]) -> String {
    // A ZIP is identified by its central directory (names, sizes and CRCs of
    // every entry), so that a book loaded in parts gets the same id.
    if bytes.starts_with(b"PK\x03\x04")
        && let Ok(zip) = ZipArchive::new(bytes)
    {
        return fumi_core::fingerprint_hex(zip.central_directory());
    }
    fumi_core::fingerprint_hex(bytes)
}

/// Ranges flattened as `[start0, end0, start1, end1, …]`.
fn ranges_from(flat: &[f64]) -> Vec<(u64, u64)> {
    flat.as_chunks::<2>()
        .0
        .iter()
        .map(|r| (r[0] as u64, r[1] as u64))
        .collect()
}

fn ranges_to(ranges: &[(u64, u64)]) -> Vec<f64> {
    ranges
        .iter()
        .flat_map(|&(a, b)| [a as f64, b as f64])
        .collect()
}

/// Finds the panels of a comic page from RGBA pixels (a downscaled copy is
/// enough), in reading order (`rtl`: right to left within a row). Returns
/// `[x0, y0, w0, h0, x1, …]` as fractions of the page, or nothing when the
/// page is one panel.
#[wasm_bindgen(js_name = detectPanels)]
pub fn detect_panels(rgba: &[u8], width: usize, height: usize, rtl: bool) -> Vec<f32> {
    fumi_core::panels::detect(rgba, width, height, rtl)
        .iter()
        .flat_map(|p| [p.x, p.y, p.w, p.h])
        .collect()
}

/// Reads `[format, width, height]` from an image's leading bytes (64 KB is
/// usually enough), or returns `None`.
#[wasm_bindgen(js_name = imageSize)]
pub fn image_size(bytes: &[u8]) -> Option<Vec<u32>> {
    let s = fumi_core::image::image_size(bytes)?;
    Some(vec![s.format as u32, s.width, s.height])
}

/// Pairs pages into spreads. `slots` has one byte per page (0 auto, 1 left,
/// 2 right, 3 alone). Returns pairs flattened as `[first, second, …]` with
/// `-1` for a missing second page.
#[wasm_bindgen(js_name = pairSpreads)]
pub fn pair_spreads(slots: &[u8], rtl: bool, cover_alone: bool) -> Vec<i32> {
    let slots: Vec<Slot> = slots.iter().map(|&b| slot_from_u8(b)).collect();
    flatten(&fumi_core::pair_spreads(
        &slots,
        progression(rtl),
        cover_alone,
    ))
}

fn slot_from_u8(b: u8) -> Slot {
    match b {
        1 => Slot::Left,
        2 => Slot::Right,
        3 => Slot::Alone,
        _ => Slot::Auto,
    }
}

fn slot_to_u8(s: Slot) -> u8 {
    match s {
        Slot::Auto => 0,
        Slot::Left => 1,
        Slot::Right => 2,
        Slot::Alone => 3,
    }
}

fn progression(rtl: bool) -> PageProgression {
    if rtl {
        PageProgression::Rtl
    } else {
        PageProgression::Ltr
    }
}

fn flatten(spreads: &[fumi_core::Spread]) -> Vec<i32> {
    let idx = |i: usize| i32::try_from(i).unwrap_or(-1);
    spreads
        .iter()
        .flat_map(|s| [idx(s.first), s.second.map_or(-1, idx)])
        .collect()
}

fn js(e: impl std::fmt::Display) -> JsError {
    JsError::new(&e.to_string())
}

enum Inner {
    Epub(Box<Epub<Box<[u8]>>>),
    Aozora {
        book: Box<AozoraBook>,
        /// The distribution ZIP, for inserted images.
        archive: Option<ZipArchive<Box<[u8]>>>,
        /// Directory of the `.txt` inside the ZIP (`""` or `"dir/"`).
        dir: String,
    },
    Comic(Box<Comic<Box<[u8]>>>),
}

/// An opened book.
#[wasm_bindgen]
pub struct Book {
    inner: Inner,
    /// Plain text of each section, extracted on first search.
    texts: Vec<Option<String>>,
}

#[wasm_bindgen]
impl Book {
    /// Opens an EPUB. The bytes are moved into WASM memory.
    #[wasm_bindgen(js_name = openEpub)]
    pub fn open_epub(bytes: Box<[u8]>) -> Result<Book, JsError> {
        let epub = Epub::open(bytes).map_err(js)?;
        Ok(Book {
            inner: Inner::Epub(Box::new(epub)),
            texts: Vec::new(),
        })
    }

    /// Opens a comic archive (CBZ / ZIP of images).
    #[wasm_bindgen(js_name = openComic)]
    pub fn open_comic(bytes: Box<[u8]>) -> Result<Book, JsError> {
        let comic = Comic::open(bytes).map_err(js)?;
        Ok(Book {
            inner: Inner::Comic(Box::new(comic)),
            texts: Vec::new(),
        })
    }

    /// Opens an EPUB or comic ZIP of `size` bytes of which only some ranges
    /// are loaded (fetched with HTTP range requests, say): `ranges` is
    /// `[start, end, …]` and `bytes` their contents, concatenated. Throws
    /// `missing bytes: a-b,…` until what opening needs is loaded; `fill()`
    /// and `takeMissing()` then load the rest as it is read.
    #[wasm_bindgen(js_name = openSparse)]
    pub fn open_sparse(size: f64, ranges: &[f64], bytes: &[u8]) -> Result<Book, JsError> {
        let present = ranges_from(ranges);
        let mut data = vec![0u8; size as usize].into_boxed_slice();
        let mut at = 0usize;
        for &(a, b) in &present {
            let n = (b - a) as usize;
            let (Some(dst), Some(src)) = (
                data.get_mut(a as usize..a as usize + n),
                bytes.get(at..at + n),
            ) else {
                return Err(JsError::new("range outside the file"));
            };
            dst.copy_from_slice(src);
            at += n;
        }
        let kind = classify(&ZipArchive::sparse(&*data, &present).map_err(js)?);
        let inner = match kind {
            "epub" => Inner::Epub(Box::new(Epub::open_sparse(data, &present).map_err(js)?)),
            "comic" => Inner::Comic(Box::new(Comic::open_sparse(data, &present).map_err(js)?)),
            other => return Err(JsError::new(&format!("cannot load {other} in parts"))),
        };
        Ok(Book {
            inner,
            texts: Vec::new(),
        })
    }

    /// Loads `bytes` at `offset` into a book opened with `openSparse`.
    pub fn fill(&mut self, offset: f64, bytes: &[u8]) {
        match &mut self.inner {
            Inner::Epub(e) => e.archive_mut().fill(offset as u64, bytes),
            Inner::Comic(c) => c.archive_mut().fill(offset as u64, bytes),
            Inner::Aozora { .. } => {}
        }
    }

    /// Byte ranges that reads since the last call needed and did not find,
    /// as `[start, end, …]`: load them with `fill()` and read again.
    #[wasm_bindgen(js_name = takeMissing)]
    pub fn take_missing(&self) -> Vec<f64> {
        match &self.inner {
            Inner::Epub(e) => ranges_to(&e.archive().take_missing()),
            Inner::Comic(c) => ranges_to(&c.archive().take_missing()),
            Inner::Aozora { .. } => Vec::new(),
        }
    }

    /// The book's fingerprint, as `fingerprint()` gives for the whole file.
    #[wasm_bindgen(getter)]
    pub fn id(&self) -> String {
        match &self.inner {
            Inner::Epub(e) => fumi_core::fingerprint_hex(e.archive().central_directory()),
            Inner::Comic(c) => fumi_core::fingerprint_hex(c.archive().central_directory()),
            Inner::Aozora { .. } => String::new(),
        }
    }

    /// Opens Aozora Bunko text. `zip` is the distribution archive when the
    /// text came from one (its images are then available as resources).
    #[wasm_bindgen(js_name = openAozora)]
    pub fn open_aozora(text: &str, zip: Option<Box<[u8]>>) -> Result<Book, JsError> {
        let book = fumi_aozora::parse_text(text);
        let (archive, dir) = match zip {
            Some(bytes) => {
                let archive = ZipArchive::new(bytes).map_err(js)?;
                let dir = text_entry(&archive)
                    .and_then(|e| e.name.rsplit_once('/'))
                    .map(|(d, _)| format!("{d}/"))
                    .unwrap_or_default();
                (Some(archive), dir)
            }
            None => (None, String::new()),
        };
        Ok(Book {
            inner: Inner::Aozora {
                book: Box::new(book),
                archive,
                dir,
            },
            texts: Vec::new(),
        })
    }

    /// `"epub"` or `"aozora"`.
    #[wasm_bindgen(getter)]
    pub fn format(&self) -> String {
        match self.inner {
            Inner::Epub(_) => "epub".into(),
            Inner::Aozora { .. } => "aozora".into(),
            Inner::Comic(_) => "comic".into(),
        }
    }

    /// Title.
    #[wasm_bindgen(getter)]
    pub fn title(&self) -> String {
        match &self.inner {
            Inner::Epub(e) => e.package.metadata.title.clone(),
            Inner::Aozora { book, .. } => book.title.clone(),
            Inner::Comic(c) => c.title(),
        }
    }

    /// Authors, comma-separated.
    #[wasm_bindgen(getter)]
    pub fn author(&self) -> String {
        match &self.inner {
            Inner::Epub(e) => e.package.metadata.creators.join(", "),
            Inner::Aozora { book, .. } => book.author.clone(),
            Inner::Comic(c) => c.info.writer.clone(),
        }
    }

    /// The colophon (底本, input and proofreading credits…) of an Aozora
    /// Bunko book as plain text, one line per line; empty for other formats.
    #[wasm_bindgen(getter)]
    pub fn colophon(&self) -> String {
        match &self.inner {
            Inner::Aozora { book, .. } => book.colophon_text(),
            _ => String::new(),
        }
    }

    /// BCP 47 language tag, when known.
    #[wasm_bindgen(getter)]
    pub fn language(&self) -> String {
        match &self.inner {
            Inner::Epub(e) => e.package.metadata.language.clone(),
            Inner::Aozora { .. } => "ja".into(),
            Inner::Comic(c) => c.info.language.clone(),
        }
    }

    /// A comic's author-defined panel sidecar (`fumi-panels.json`) as text,
    /// unparsed; empty without one.
    #[wasm_bindgen(getter, js_name = panelData)]
    pub fn panel_data(&self) -> String {
        match &self.inner {
            Inner::Comic(c) => c.panel_data.clone().unwrap_or_default(),
            _ => String::new(),
        }
    }

    /// Page progression: `"ltr"` or `"rtl"`.
    #[wasm_bindgen(getter)]
    pub fn direction(&self) -> String {
        let p = match &self.inner {
            Inner::Epub(e) => e.page_progression(),
            Inner::Aozora { .. } => PageProgression::Rtl,
            Inner::Comic(c) => c.page_progression(),
        };
        match p {
            PageProgression::Ltr => "ltr".into(),
            PageProgression::Rtl => "rtl".into(),
        }
    }

    /// Whether the book is fixed-layout.
    #[wasm_bindgen(getter, js_name = fixedLayout)]
    pub fn fixed_layout(&self) -> bool {
        match &self.inner {
            Inner::Epub(e) => e.package.fixed_layout,
            Inner::Aozora { .. } => false,
            Inner::Comic(_) => true,
        }
    }

    /// When fixed-layout pages pair into two-page spreads: EPUB
    /// `rendition:spread` (`auto`, `none`, `landscape` or `both`).
    #[wasm_bindgen(getter, js_name = renditionSpread)]
    pub fn rendition_spread(&self) -> String {
        match &self.inner {
            Inner::Epub(e) => e.package.spread.as_str().into(),
            _ => "auto".into(),
        }
    }

    /// Number of sections (EPUB spine items or Aozora page-break sections).
    #[wasm_bindgen(getter, js_name = sectionCount)]
    pub fn section_count(&self) -> usize {
        match &self.inner {
            Inner::Epub(e) => e.package.spine.len(),
            Inner::Aozora { book, .. } => book.sections.len().max(1),
            Inner::Comic(c) => c.pages.len(),
        }
    }

    /// Path of section `index`, used as the base for relative URLs.
    #[wasm_bindgen(js_name = sectionPath)]
    pub fn section_path(&self, index: usize) -> String {
        match &self.inner {
            Inner::Epub(e) => e
                .spine_item(index)
                .map(|m| m.path.clone())
                .unwrap_or_default(),
            Inner::Aozora { dir, .. } => format!("{dir}fumi-section-{index}.xhtml"),
            Inner::Comic(c) => c
                .pages
                .get(index)
                .map(|p| p.path.clone())
                .unwrap_or_default(),
        }
    }

    /// Index of the section whose path is `path` (fragment ignored), or -1.
    #[wasm_bindgen(js_name = sectionIndex)]
    pub fn section_index(&self, path: &str) -> i32 {
        let path = path.split('#').next().unwrap_or(path);
        (0..self.section_count())
            .find(|&i| self.section_path(i) == path)
            .and_then(|i| i32::try_from(i).ok())
            .unwrap_or(-1)
    }

    /// The XHTML document of section `index`.
    pub fn section(&self, index: usize) -> Result<String, JsError> {
        match &self.inner {
            Inner::Epub(e) => e.read_spine_text(index).map_err(js),
            Inner::Aozora { book, .. } => Ok(fumi_aozora::section_document(book, index, None)),
            Inner::Comic(_) => Err(JsError::new("comic pages are images")),
        }
    }

    /// Whether a section is a fixed-layout page.
    #[wasm_bindgen(js_name = sectionFixed)]
    pub fn section_fixed(&self, index: usize) -> bool {
        matches!(&self.inner, Inner::Epub(e) if e.package.spine.get(index).is_some_and(|s| s.fixed_layout))
    }

    /// Whether section `index` is linear (part of the main reading order).
    #[wasm_bindgen(js_name = sectionLinear)]
    pub fn section_linear(&self, index: usize) -> bool {
        match &self.inner {
            Inner::Epub(e) => e.package.spine.get(index).is_some_and(|s| s.linear),
            Inner::Aozora { .. } | Inner::Comic(_) => true,
        }
    }

    /// Whether spine item `index` is narrated by a Media Overlay.
    #[wasm_bindgen(js_name = sectionNarrated)]
    pub fn section_narrated(&self, index: usize) -> bool {
        match &self.inner {
            Inner::Epub(e) => e
                .spine_item(index)
                .is_some_and(|m| m.media_overlay.is_some()),
            _ => false,
        }
    }

    /// The Media Overlay of section `index` as JSON:
    /// `[{"text": "path#id", "audio": "path", "begin": ms, "end": ms | null}]`.
    pub fn overlay(&self, index: usize) -> Result<String, JsError> {
        let Inner::Epub(e) = &self.inner else {
            return Ok("[]".into());
        };
        let mut out = String::from("[");
        for (i, c) in e.overlay(index).map_err(js)?.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str("{\"text\":");
            json::string(&mut out, &c.text);
            out.push_str(",\"audio\":");
            json::string(&mut out, &c.audio);
            out.push_str(",\"begin\":");
            out.push_str(&c.begin.to_string());
            out.push_str(",\"end\":");
            match c.end {
                Some(end) => out.push_str(&end.to_string()),
                None => out.push_str("null"),
            }
            out.push('}');
        }
        out.push(']');
        Ok(out)
    }

    /// The EPUB CFI path to spine item `index` in the package document, such
    /// as `/6/4[chap01]`; empty for other formats.
    #[wasm_bindgen(js_name = sectionCfi)]
    pub fn section_cfi(&self, index: usize) -> String {
        let Inner::Epub(e) = &self.inner else {
            return String::new();
        };
        let Some(item) = e.package.spine.get(index) else {
            return String::new();
        };
        let id = &e.package.manifest[item.manifest].id;
        let mut out = format!("/{}/{}", e.package.spine_cfi_step, item.cfi_step);
        if !id.is_empty() {
            out.push('[');
            for c in id.chars() {
                if matches!(c, '^' | '[' | ']' | '(' | ')' | ',' | ';' | '=') {
                    out.push('^');
                }
                out.push(c);
            }
            out.push(']');
        }
        out
    }

    /// Resolves `href` against `base` (both paths inside the book).
    pub fn resolve(&self, base: &str, href: &str) -> String {
        fumi_epub::resolve(base, href)
    }

    /// Reads a resource (image, stylesheet, font…) by full path.
    pub fn resource(&self, path: &str) -> Option<Vec<u8>> {
        let path = path.split('#').next().unwrap_or(path);
        match &self.inner {
            Inner::Epub(e) => e.read(e.resource_path(path)).ok().map(|c| c.into_owned()),
            Inner::Aozora {
                archive: Some(a), ..
            } => a.read(path).ok().map(|c| c.into_owned()),
            Inner::Aozora { archive: None, .. } => None,
            Inner::Comic(c) => c.read(path).map(|c| c.into_owned()),
        }
    }

    /// Media type of a resource, from the manifest or the file extension.
    #[wasm_bindgen(js_name = mediaType)]
    pub fn media_type(&self, path: &str) -> String {
        let path = path.split('#').next().unwrap_or(path);
        match &self.inner {
            Inner::Epub(e) => {
                let path = e.resource_path(path);
                if let Some(m) = e.package.manifest.iter().find(|m| m.path == path) {
                    return m.media_type.clone();
                }
            }
            Inner::Comic(c) => {
                if let Some(p) = c.pages.iter().find(|p| p.path == path) {
                    return p.format.media_type().into();
                }
            }
            Inner::Aozora { .. } => {}
        }
        media_type_from_extension(path).into()
    }

    /// The table of contents as JSON:
    /// `[{"label": "...", "href": "path#frag", "children": [...]}]`.
    #[wasm_bindgen(js_name = tocJson)]
    pub fn toc_json(&self) -> String {
        let mut out = String::from("[");
        match &self.inner {
            Inner::Epub(e) => json::nav_points(&mut out, &e.package.toc),
            Inner::Aozora { book, dir, .. } => {
                let points: Vec<NavPoint> = book
                    .toc
                    .iter()
                    .map(|t| NavPoint {
                        label: t.text.clone(),
                        href: format!("{dir}fumi-section-{}.xhtml#{}", t.section, t.id),
                        children: Vec::new(),
                    })
                    .collect();
                json::nav_points(&mut out, &points);
            }
            Inner::Comic(_) => {}
        }
        out.push(']');
        out
    }
}

#[wasm_bindgen]
impl Book {
    /// Spread placement of each section, one byte per section (0 auto,
    /// 1 left, 2 right, 3 alone): from EPUB `page-spread-*` properties, or
    /// from the page images' shapes for comics.
    pub fn slots(&self) -> Vec<u8> {
        match &self.inner {
            Inner::Epub(e) => e
                .package
                .spine
                .iter()
                .map(|s| match s.spread {
                    Some(fumi_epub::PageSpread::Left) => 1,
                    Some(fumi_epub::PageSpread::Right) => 2,
                    Some(fumi_epub::PageSpread::Center) => 3,
                    None => 0,
                })
                .collect(),
            Inner::Comic(c) => c.pages.iter().map(|p| slot_to_u8(p.slot)).collect(),
            Inner::Aozora { .. } => vec![0; self.section_count()],
        }
    }

    /// Searches the text of every section (ruby readings excluded; case and
    /// full-/half-width insensitive). Returns JSON:
    /// `[{"section", "occurrence", "before", "match", "after"}]`, where
    /// `occurrence` counts matches within the section.
    pub fn search(&mut self, query: &str, limit: usize) -> String {
        let n = self.section_count();
        if self.texts.len() != n {
            self.texts = vec![None; n];
        }
        let mut out = String::from("[");
        let mut found = 0;
        for i in 0..n {
            if found >= limit || matches!(self.inner, Inner::Comic(_)) {
                break;
            }
            // A section not yet loaded (a book read in parts) is not cached,
            // so the search finds it once it is.
            if self.texts[i].is_none()
                && let Ok(x) = self.section(i)
            {
                self.texts[i] = Some(fumi_epub::text::plain_text(&x));
            }
            let text = self.texts[i].as_deref().unwrap_or("");
            for hit in fumi_core::search::find(text, query, 24, limit - found) {
                if found > 0 {
                    out.push(',');
                }
                found += 1;
                out.push_str(&format!(
                    "{{\"section\":{i},\"occurrence\":{},\"before\":",
                    hit.occurrence
                ));
                json::string(&mut out, &hit.before);
                out.push_str(",\"match\":");
                json::string(&mut out, &hit.matched);
                out.push_str(",\"after\":");
                json::string(&mut out, &hit.after);
                out.push('}');
            }
        }
        out.push(']');
        out
    }

    /// Relative length of each section (uncompressed bytes), for mapping
    /// whole-book progress to sections.
    #[wasm_bindgen(js_name = sectionWeights)]
    pub fn section_weights(&self) -> Vec<u32> {
        let clamp = |v: u64| u32::try_from(v).unwrap_or(u32::MAX).max(1);
        match &self.inner {
            Inner::Epub(e) => (0..e.package.spine.len())
                .map(|i| {
                    e.spine_item(i)
                        .and_then(|m| e.archive().entry(&m.path))
                        .map_or(1, |z| clamp(z.uncompressed_size))
                })
                .collect(),
            Inner::Aozora { book, .. } => {
                if book.sections.is_empty() {
                    vec![1]
                } else {
                    book.sections
                        .iter()
                        .map(|s| clamp(s.xhtml.len() as u64))
                        .collect()
                }
            }
            Inner::Comic(c) => vec![1; c.pages.len()],
        }
    }

    /// Pixel sizes of comic pages, flattened as `[w0, h0, w1, h1, …]` (zeros
    /// when unknown). Empty for other formats.
    #[wasm_bindgen(js_name = pageSizes)]
    pub fn page_sizes(&self) -> Vec<u32> {
        match &self.inner {
            Inner::Comic(c) => c.pages.iter().flat_map(|p| [p.width, p.height]).collect(),
            _ => Vec::new(),
        }
    }
}

fn media_type_from_extension(path: &str) -> &'static str {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "svg" => "image/svg+xml",
        "css" => "text/css",
        "xhtml" => "application/xhtml+xml",
        "html" | "htm" => "text/html",
        "otf" => "font/otf",
        "ttf" => "font/ttf",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fumi_core::zip::testing::build;

    #[test]
    fn detects_fb2() {
        let xml = b"<?xml version=\"1.0\"?>\n<FictionBook xmlns=\"http://www.gribuser.ru/xml/fictionbook/2.0\"/>";
        assert_eq!(detect(xml), "fb2");
        assert_eq!(detect(&build(&[("a.fb2", xml)], true)), "fb2-zip");
        assert_eq!(detect(b"plain text"), "text");
        let mut mobi = vec![0u8; 78];
        mobi[60..68].copy_from_slice(b"BOOKMOBI");
        assert_eq!(detect(&mobi), "mobi");
    }

    #[test]
    fn aozora_book() {
        let book =
            Book::open_aozora("題\n著者\n\n本文《ほんぶん》\n［＃改ページ］\n二\n", None).unwrap();
        assert_eq!(
            (book.title(), book.author(), book.direction()),
            ("題".into(), "著者".into(), "rtl".into())
        );
        assert_eq!(book.section_count(), 2);
        assert_eq!(book.colophon(), "");
        let with =
            Book::open_aozora("題\n著者\n\n本文\n\n底本：「本」\n入力：誰か\n", None).unwrap();
        assert_eq!(with.colophon(), "底本：「本」\n入力：誰か");
        assert!(with.section(0).unwrap().contains("<p>入力：誰か</p>"));
        assert!(
            book.section(0)
                .unwrap()
                .contains("<ruby>本文<rt>ほんぶん</rt></ruby>")
        );
        assert_eq!(book.section_index("fumi-section-1.xhtml#x"), 1);
    }

    #[test]
    fn detection_and_zip_text() {
        let aozora = build(&[("a/b.txt", "題".as_bytes()), ("a/fig.png", b"PNG")], true);
        assert_eq!(detect(&aozora), "aozora-zip");
        assert_eq!(aozora_text_entry(&aozora).unwrap(), "題".as_bytes());
        assert_eq!(detect(b"plain"), "text");
        assert_eq!(detect(b"\n<!DOCTYPE html><html>"), "html");
        assert_eq!(
            detect(b"<?xml version=\"1.0\"?>\n<html xmlns=\"\">"),
            "html"
        );
        let html = build(
            &[
                ("1-h/1-h.htm", b"<html>".as_slice()),
                ("1-h/images/a.jpg", b"JPEG"),
            ],
            true,
        );
        assert_eq!(detect(&html), "html-zip");
        let docx = build(
            &[
                ("word/document.xml", b"<w:document/>".as_slice()),
                ("word/media/a.png", b"PNG"),
            ],
            true,
        );
        assert_eq!(detect(&docx), "docx");
        let odt = build(
            &[
                (
                    "mimetype",
                    b"application/vnd.oasis.opendocument.text".as_slice(),
                ),
                ("Pictures/a.png", b"PNG"),
            ],
            false,
        );
        assert_eq!(detect(&odt), "odt");
        assert_eq!(detect(b"{\\rtf1\\ansi hello}"), "rtf");
        assert_eq!(detect(b"ITSF\x03\0\0\0"), "chm");
        assert_eq!(detect(&[0x89, 0x9B, 0x9A, 0xDE, b'#']), "umd");
        assert_eq!(detect(b"!!8-Bit!!"), "tcr");
        let mut pdb = vec![0u8; 120];
        pdb[60..68].copy_from_slice(b"TEXtREAd");
        pdb[78..82].copy_from_slice(&86u32.to_be_bytes());
        assert_eq!(detect(&pdb), "palmdoc");
        pdb[86 + 16..86 + 20].copy_from_slice(b"MOBI");
        assert_eq!(detect(&pdb), "mobi");
        pdb[60..68].copy_from_slice(b"zTXTGPlm");
        assert_eq!(detect(&pdb), "palmdoc");
        assert!(!is_japanese("這個們說"));
        assert_eq!(detect(b"%PDF-1.7\n"), "pdf");
        assert_eq!(detect(b"Rar!\x1a\x07\x01\x00"), "cbr");
        assert_eq!(detect(b"7z\xbc\xaf\x27\x1c\x00\x04"), "cb7");
        let book =
            Book::open_aozora("t\na\n\n［＃挿絵（fig.png）入る］\n", Some(aozora.into())).unwrap();
        let base = book.section_path(0);
        assert_eq!(base, "a/fumi-section-0.xhtml");
        let path = book.resolve(&base, "fig.png");
        assert_eq!(book.resource(&path).unwrap(), b"PNG");
        assert_eq!(book.media_type(&path), "image/png");
    }

    #[test]
    fn japanese_texts() {
        assert!(is_japanese("吾輩は猫である。名前はまだ無い。"));
        assert!(is_japanese("English［＃改ページ］"));
        assert!(!is_japanese("It was a dark and stormy night."));
        let gutenberg = |body: &str| {
            format!("Language: Japanese\n\n*** START OF THE PROJECT GUTENBERG EBOOK X ***\n{body}")
        };
        assert!(is_japanese(&gutenberg("吾輩《わがはい》は猫である。")));
        assert!(!is_japanese(&gutenberg("吾輩は猫である。《題》")));
    }

    #[test]
    fn panel_data_is_flat() {
        let json = r#"{"fumiPanels":1,"pages":[{"page":1,"panels":[{"x":0,"y":0,"w":1,"h":0.5}]},{"page":0,"panels":[]}]}"#;
        let pages = vec!["1.png".into(), "2.png".into()];
        assert_eq!(
            parse_panel_data(json, pages),
            Some(vec![1.0, 1.0, 0.0, 0.0, 1.0, 0.5, 0.0, 0.0])
        );
        assert_eq!(parse_panel_data("{", vec![]), None);
    }

    /// A small vertical Chinese EPUB, for the detection tests.
    fn cjk_epub() -> Vec<u8> {
        let opf = "<?xml version=\"1.0\"?><package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\"><metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>紅樓夢</dc:title><dc:language>zh-Hant</dc:language></metadata><manifest><item id=\"c1\" href=\"c1.xhtml\" media-type=\"application/xhtml+xml\"/></manifest><spine page-progression-direction=\"rtl\"><itemref idref=\"c1\"/></spine></package>";
        build(
            &[
                ("mimetype", b"application/epub+zip".as_slice()),
                (
                    "META-INF/container.xml",
                    b"<container><rootfiles><rootfile full-path=\"OEBPS/book.opf\"/></rootfiles></container>",
                ),
                ("OEBPS/book.opf", opf.as_bytes()),
                ("OEBPS/c1.xhtml", "<html><body><p>滿紙荒唐言</p></body></html>".as_bytes()),
            ],
            true,
        )
    }

    #[test]
    fn detects_epub_after_other_bytes() {
        let epub = cjk_epub();
        assert_eq!(detect(&epub), "epub");
        // Text, HTML or another ZIP before the archive.
        let other = build(&[("readme.txt", b"hi".as_slice())], false);
        for prefix in [
            b"downloaded from example.org\n".as_slice(),
            "前置きの文字列\n".as_bytes(),
            b"<html><body>wrapper</body></html>\n",
            other.as_slice(),
        ] {
            let data = [prefix, epub.as_slice()].concat();
            assert_eq!(detect(&data), "epub", "{prefix:?}");
            let book = Book::open_epub(data.into()).unwrap();
            assert_eq!(
                (book.title(), book.direction(), book.section_count()),
                ("紅樓夢".into(), "rtl".into(), 1)
            );
        }
        // Junk after the archive too.
        let data = [b"junk".as_slice(), &epub, b"trailer"].concat();
        assert_eq!(detect(&data), "epub");
        // A damaged EPUB is not taken for a book, and text that merely
        // contains a ZIP signature stays text.
        assert_eq!(detect(&epub[..epub.len() / 2]), "zip");
        assert_eq!(
            detect(&[b"text ".as_slice(), &epub[epub.len() - 22..]].concat()),
            "text"
        );
    }

    #[test]
    fn comic_book() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend(800u32.to_be_bytes());
        png.extend(1200u32.to_be_bytes());
        let zip = fumi_core::zip::testing::build(&[("b/2.png", &png), ("b/1.png", &png)], false);
        assert_eq!(detect(&zip), "comic");
        let book = Book::open_comic(zip.into()).unwrap();
        assert_eq!((book.format(), book.title()), ("comic".into(), "b".into()));
        assert_eq!(book.section_path(0), "b/1.png");
        assert_eq!(book.page_sizes(), [800, 1200, 800, 1200]);
        assert_eq!(book.slots(), [0, 0]);
        assert_eq!(book.media_type("b/1.png"), "image/png");
        assert_eq!(image_size(&png), Some(vec![1, 800, 1200]));
        assert_eq!(pair_spreads(&[0, 0, 0], true, true), [0, -1, 1, 2]);
    }

    #[test]
    fn search_sections() {
        let mut book = Book::open_aozora(
            "題\n著者\n\n吾輩《わがはい》は猫である。\n［＃改ページ］\n猫\"の\"名前。ＮＥＫＯ\n",
            None,
        )
        .unwrap();
        let r = book.search("猫", 10);
        assert!(
            r.starts_with(r#"[{"section":0,"occurrence":0,"before":"#),
            "{r}"
        );
        assert!(r.contains(r#"{"section":1,"occurrence":0,"before":"","match":"猫","after":"\"の\"名前。ＮＥＫＯ"#), "{r}");
        assert!(
            !book.search("わがはい", 10).contains("section"),
            "ruby is not searched"
        );
        assert!(book.search("neko", 10).contains(r#""match":"ＮＥＫＯ""#));
        assert_eq!(book.search("猫", 1).matches("section").count(), 1);
        assert_eq!(book.section_weights().len(), 2);
    }

    #[test]
    fn toc_json_escapes() {
        let book =
            Book::open_aozora("t\na\n\n\"見出し\"［＃「\"見出し\"」は大見出し］\n", None).unwrap();
        assert_eq!(
            book.toc_json(),
            r#"[{"label":"\"見出し\"","href":"fumi-section-0.xhtml#midashi1","children":[]}]"#
        );
    }
}
