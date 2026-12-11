//! PDF support for the fumi reader, built on
//! [harumi](https://crates.io/crates/harumi): page sizes, the outline,
//! page text as glyphs with their boxes (for search, selection and
//! highlights), links, and rendering pages to RGBA pixels.
//!
//! Pages are numbered from 0 here, like sections in the rest of fumi.

use std::ops::{Deref, Range};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use fumi_core::search::{self, Hit};
use harumi::{
    ChunkedSource, Document, FallbackFamily, FontFallbacks, LazyDocument, RangeSource, RenderCache,
    RenderOptions, TextChar,
};

pub use harumi;

/// An error opening or reading a PDF.
#[derive(Debug)]
pub struct Error {
    message: String,
    missing: Vec<Range<u64>>,
}

impl Error {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            missing: Vec::new(),
        }
    }

    fn missing(ranges: Vec<Range<u64>>) -> Self {
        let list: Vec<String> = ranges
            .iter()
            .map(|r| format!("{}-{}", r.start, r.end))
            .collect();
        Self {
            message: format!("missing bytes: {}", list.join(",")),
            missing: ranges,
        }
    }

    /// For a PDF read in parts: the byte ranges (end exclusive) to load
    /// before trying again. Empty for other errors.
    pub fn missing_ranges(&self) -> &[Range<u64>] {
        &self.missing
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

impl From<harumi::Error> for Error {
    fn from(e: harumi::Error) -> Self {
        match e {
            harumi::Error::RangeNotLoaded(r) => Self::missing(r),
            e => Self::new(e.to_string()),
        }
    }
}

/// Bytes of a PDF read in parts, shared between the reader and whoever
/// fetches them.
#[derive(Debug, Clone)]
struct Shared(Arc<ChunkedSource>);

impl RangeSource for Shared {
    fn byte_len(&self) -> u64 {
        self.0.byte_len()
    }
    fn read_range(&self, offset: u64, len: usize) -> harumi::Result<Vec<u8>> {
        self.0.read_range(offset, len)
    }
}

/// The document: all of it in memory, or read in parts.
enum Engine {
    Full(Box<Document>),
    Lazy {
        doc: Box<Mutex<LazyDocument<Shared>>>,
        src: Arc<ChunkedSource>,
        /// Ranges found missing since the last `take_missing`.
        missing: Mutex<Vec<Range<u64>>>,
    },
}

/// The document as loaded so far.
enum DocRef<'a> {
    Full(&'a Document),
    Lazy(MutexGuard<'a, LazyDocument<Shared>>),
}

impl Deref for DocRef<'_> {
    type Target = Document;
    fn deref(&self) -> &Document {
        match self {
            DocRef::Full(d) => d,
            DocRef::Lazy(g) => g.document(),
        }
    }
}

/// Granularity of the byte ranges a PDF read in parts asks for.
const CHUNK: usize = 8 << 10;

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
    /// Japanese sans-serif (Gothic), and the sans-serif of any CJK script
    /// whose own family has no font.
    Gothic,
    /// Japanese serif (Mincho), and the serif of any CJK script whose own
    /// family has no font.
    Mincho,
    /// Simplified Chinese serif (Song, e.g. SimSun).
    SongSc,
    /// Simplified Chinese sans-serif (Hei, e.g. SimHei).
    HeiSc,
    /// Traditional Chinese serif (Ming, e.g. MingLiU).
    MingTc,
    /// Traditional Chinese sans-serif (Hei, e.g. Microsoft JhengHei).
    HeiTc,
    /// Korean serif (Batang, Myeongjo).
    BatangKr,
    /// Korean sans-serif (Gulim, Dotum, Gothic).
    GothicKr,
}

impl Family {
    pub const ALL: [Family; 11] = [
        Family::Sans,
        Family::Serif,
        Family::Mono,
        Family::Gothic,
        Family::Mincho,
        Family::SongSc,
        Family::HeiSc,
        Family::MingTc,
        Family::HeiTc,
        Family::BatangKr,
        Family::GothicKr,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Family::Sans => "sans",
            Family::Serif => "serif",
            Family::Mono => "mono",
            Family::Gothic => "gothic",
            Family::Mincho => "mincho",
            Family::SongSc => "song-sc",
            Family::HeiSc => "hei-sc",
            Family::MingTc => "ming-tc",
            Family::HeiTc => "hei-tc",
            Family::BatangKr => "batang-kr",
            Family::GothicKr => "gothic-kr",
        }
    }

    /// The family drawn in place of this one when it has no font: Chinese
    /// and Korean serif families map to [`Family::Mincho`], their
    /// sans-serif families to [`Family::Gothic`], the rest to themselves.
    pub fn generic(self) -> Self {
        match self {
            Family::SongSc | Family::MingTc | Family::BatangKr => Family::Mincho,
            Family::HeiSc | Family::HeiTc | Family::GothicKr => Family::Gothic,
            other => other,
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
            FallbackFamily::SongSC => Family::SongSc,
            FallbackFamily::HeiSC => Family::HeiSc,
            FallbackFamily::MingTC => Family::MingTc,
            FallbackFamily::HeiTC => Family::HeiTc,
            FallbackFamily::BatangKR => Family::BatangKr,
            FallbackFamily::GothicKR => Family::GothicKr,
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
            Family::SongSc => FallbackFamily::SongSC,
            Family::HeiSc => FallbackFamily::HeiSC,
            Family::MingTc => FallbackFamily::MingTC,
            Family::HeiTc => FallbackFamily::HeiTC,
            Family::BatangKr => FallbackFamily::BatangKR,
            Family::GothicKr => FallbackFamily::GothicKR,
        }
    }

    /// The generic family a PDF font name calls for (as harumi would choose
    /// it when only the generic families have fonts). The script-specific
    /// family of a CID font depends on more than its name: see
    /// [`Pdf::needed_fonts`].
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
                "myeongjo",
                "myungjo",
                "gungsuh",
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
                "mincho", "ming", "song", "simsun", "batang", "myeongjo", "myungjo", "gungsuh",
                "ryumin", "kozmin", "serif",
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
    engine: Engine,
    /// Displayed size of each page in points (after /Rotate); `None` for
    /// pages of a PDF read in parts whose boxes are not read yet.
    sizes: Mutex<Vec<Option<(f32, f32)>>>,
    /// The size assumed for pages not read yet: the first page's.
    guess: (f32, f32),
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
        Ok(Self::with_engine(Engine::Full(Box::new(doc))))
    }

    /// Opens a PDF of `len` bytes of which only `chunks` (offset, bytes)
    /// are at hand, reading the rest as it is needed. Fails with
    /// [`Error::missing_ranges`] naming what to load first: add those and
    /// call again. Afterwards, reads that need more bytes return nothing
    /// (or an error) and note the ranges for [`take_missing`](Self::take_missing).
    pub fn open_sparse(
        len: u64,
        chunks: impl IntoIterator<Item = (u64, Vec<u8>)>,
    ) -> Result<Self, Error> {
        Self::open_chunked(len, chunks, CHUNK)
    }

    fn open_chunked(
        len: u64,
        chunks: impl IntoIterator<Item = (u64, Vec<u8>)>,
        chunk: usize,
    ) -> Result<Self, Error> {
        let src = Arc::new(ChunkedSource::new(len, chunk));
        for (at, bytes) in chunks {
            src.add_range(at, bytes);
        }
        let mut lazy = LazyDocument::open(Shared(src.clone()))?;
        // Only the first page's boxes are read now: every page dictionary
        // can be a separate request, so the others are read as pages are
        // shown or with `load_sizes`, the first page's size standing in.
        if lazy.page_count() > 0 {
            match lazy.page_size(1) {
                Err(harumi::Error::RangeNotLoaded(r)) => return Err(Error::missing(merge(r))),
                Err(e) => return Err(e.into()),
                Ok(_) => {}
            }
        }
        Ok(Self::with_engine(Engine::Lazy {
            doc: Box::new(Mutex::new(lazy)),
            src,
            missing: Mutex::new(Vec::new()),
        }))
    }

    /// Whether the PDF is read in parts.
    pub fn is_sparse(&self) -> bool {
        matches!(self.engine, Engine::Lazy { .. })
    }

    /// Adds bytes of a PDF read in parts.
    pub fn fill(&self, offset: u64, bytes: Vec<u8>) {
        if let Engine::Lazy { src, .. } = &self.engine {
            src.add_range(offset, bytes);
        }
    }

    /// Byte ranges reads found missing since the last call (merged, end
    /// exclusive). Load them with [`fill`](Self::fill) and read again.
    pub fn take_missing(&self) -> Vec<Range<u64>> {
        match &self.engine {
            Engine::Lazy { missing, .. } => merge(std::mem::take(
                &mut *missing.lock().unwrap_or_else(|e| e.into_inner()),
            )),
            Engine::Full(_) => Vec::new(),
        }
    }

    fn doc(&self) -> DocRef<'_> {
        match &self.engine {
            Engine::Full(d) => DocRef::Full(d),
            Engine::Lazy { doc, .. } => DocRef::Lazy(doc.lock().unwrap_or_else(|e| e.into_inner())),
        }
    }

    /// Loads what reading `page` needs (or the outline, for `None`);
    /// false when bytes are missing (noted for `take_missing`).
    fn prepare(&self, page: Option<usize>) -> bool {
        let Engine::Lazy { doc, missing, .. } = &self.engine else {
            return true;
        };
        let mut lazy = doc.lock().unwrap_or_else(|e| e.into_inner());
        let r = match page {
            Some(p) => match page_number(p) {
                Ok(n) if p < self.page_count() => lazy.load_page(n).inspect(|()| {
                    // The page's boxes come with it.
                    if let Ok(size) = lazy.page_size(n) {
                        self.sizes()[p] = Some(size);
                    }
                }),
                _ => return true,
            },
            None => lazy.load_outline(),
        };
        match r {
            Err(harumi::Error::RangeNotLoaded(r)) => {
                missing.lock().unwrap_or_else(|e| e.into_inner()).extend(r);
                false
            }
            // Other errors surface from the read itself.
            _ => true,
        }
    }

    fn with_engine(engine: Engine) -> Self {
        let (n, sizes, meta) = {
            let mut sizes = Vec::new();
            let measure = RenderOptions::new().with_scale(MEASURE);
            let meta = match &engine {
                Engine::Full(doc) => {
                    for p in 1..=doc.page_count() {
                        sizes.push(Some(
                            doc.render_size(p, &measure)
                                .map(|(w, h)| (w as f32 / MEASURE, h as f32 / MEASURE))
                                .unwrap_or((612.0, 792.0)),
                        ));
                    }
                    doc.metadata().unwrap_or_default()
                }
                Engine::Lazy { doc, .. } => {
                    let mut lazy = doc.lock().unwrap_or_else(|e| e.into_inner());
                    for p in 1..=lazy.page_count() {
                        // Only the first page is read when opening.
                        sizes.push(if p == 1 { lazy.page_size(p).ok() } else { None });
                    }
                    lazy.document().metadata().unwrap_or_default()
                }
            };
            (sizes.len(), sizes, meta)
        };
        let guess = sizes.first().copied().flatten().unwrap_or((612.0, 792.0));
        let clean = |s: Option<String>| {
            s.map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty() && s != "untitled")
                .unwrap_or_default()
        };
        Self {
            title: clean(meta.title),
            author: clean(meta.author),
            sizes: Mutex::new(sizes),
            guess,
            cache: Arc::new(RenderCache::with_limit(64 << 20)),
            fonts: FontFallbacks::new(),
            outline: OnceLock::new(),
            glyphs: (0..n).map(|_| OnceLock::new()).collect(),
            engine,
        }
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn author(&self) -> &str {
        &self.author
    }

    pub fn page_count(&self) -> usize {
        self.glyphs.len()
    }

    fn sizes(&self) -> MutexGuard<'_, Vec<Option<(f32, f32)>>> {
        self.sizes.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Displayed size of a page in points. For a PDF read in parts, the
    /// first page's size stands in for pages whose boxes are not read yet
    /// (see [`load_sizes`](Self::load_sizes)).
    pub fn page_size(&self, page: usize) -> Option<(f32, f32)> {
        self.sizes().get(page).map(|s| s.unwrap_or(self.guess))
    }

    /// How many pages' sizes are not read yet (always 0 for a PDF in
    /// memory).
    pub fn sizes_unknown(&self) -> usize {
        self.sizes().iter().filter(|s| s.is_none()).count()
    }

    /// Reads the boxes of up to `max` pages whose sizes are not read yet,
    /// noting the bytes they lack for [`take_missing`](Self::take_missing)
    /// (all at once, so they can be fetched together). Returns how many
    /// pages' sizes are still not read: call again after loading the
    /// missing bytes until it is 0.
    pub fn load_sizes(&self, max: usize) -> usize {
        let Engine::Lazy { doc, missing, .. } = &self.engine else {
            return 0;
        };
        let mut lazy = doc.lock().unwrap_or_else(|e| e.into_inner());
        let mut sizes = self.sizes();
        let mut lacking = Vec::new();
        for (i, slot) in sizes
            .iter_mut()
            .enumerate()
            .filter(|(_, s)| s.is_none())
            .take(max)
        {
            let Ok(p) = page_number(i) else { continue };
            match lazy.page_size(p) {
                Ok(size) => *slot = Some(size),
                Err(harumi::Error::RangeNotLoaded(r)) => lacking.extend(r),
                // An unreadable page keeps the stand-in size.
                Err(_) => *slot = Some(self.guess),
            }
        }
        missing
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .extend(lacking);
        sizes.iter().filter(|s| s.is_none()).count()
    }

    /// The document outline (bookmarks), read on first use. Empty while
    /// a PDF read in parts lacks its bytes (see [`take_missing`](Self::take_missing)).
    pub fn outline(&self) -> &[OutlineItem] {
        if let Some(o) = self.outline.get() {
            return o;
        }
        if !self.prepare(None) {
            return &[];
        }
        self.outline.get_or_init(|| {
            self.doc()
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
        if !self.prepare(Some(page)) {
            return Vec::new();
        }
        page_number(page)
            .ok()
            .and_then(|p| self.doc().fallback_families(p).ok())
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
        if !self.prepare(Some(page)) {
            // The ranges stay noted for `take_missing`.
            return Err(Error::new("missing bytes of the page"));
        }
        let r = self.doc().render_page(page_number(page)?, &opts)?;
        // "font NAME is not embedded and no fallback font is configured; …"
        // The renderer draws with any font that is set, so this only
        // happens with none: then every family the page needs is missing.
        let skipped = r
            .warnings
            .iter()
            .any(|w| w.message.contains(" is not embedded and no fallback"));
        let missing = if skipped {
            self.needed_fonts(page)
        } else {
            Vec::new()
        };
        Ok(Raster {
            width: r.width,
            height: r.height,
            data: r.data,
            missing,
        })
    }

    /// The glyphs of a page, in content order, read on first use.
    /// Empty while a PDF read in parts lacks the page's bytes.
    pub fn glyphs(&self, page: usize) -> &[Glyph] {
        match self.glyphs.get(page) {
            Some(cell) => {
                if let Some(g) = cell.get() {
                    return g;
                }
                if !self.prepare(Some(page)) {
                    return &[];
                }
                cell.get_or_init(|| {
                    let Ok(p) = page_number(page) else {
                        return Vec::new();
                    };
                    let doc = self.doc();
                    let size = doc.page_size(p).ok().or(self.page_size(page));
                    match (doc.extract_text_chars(p), size) {
                        (Ok(chars), Some(size)) => to_glyphs(&chars, size),
                        _ => Vec::new(),
                    }
                })
            }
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
        if !self.prepare(Some(page)) {
            return Vec::new();
        }
        let doc = self.doc();
        let Some((pw, ph)) = doc.page_size(p).ok().or(self.page_size(page)) else {
            return Vec::new();
        };
        let n = self.page_count();
        let mut out = Vec::new();
        for link in doc.links(p).unwrap_or_default() {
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

/// Bytes of a PDF's start and end that [`fingerprint`] reads.
pub const ID_HEAD: usize = 1024;
/// See [`ID_HEAD`].
pub const ID_TAIL: usize = 2048;

/// A stable id for a PDF of `len` bytes from its first [`ID_HEAD`] and
/// last [`ID_TAIL`] bytes (the header, and the trailer with its `/ID`), so
/// a PDF read in parts gets the same id as when it is downloaded whole.
pub fn fingerprint(len: u64, head: &[u8], tail: &[u8]) -> String {
    let head = &head[..head.len().min(ID_HEAD)];
    let tail = &tail[tail.len().saturating_sub(ID_TAIL)..];
    let mut data = Vec::with_capacity(8 + head.len() + tail.len());
    data.extend_from_slice(&len.to_le_bytes());
    data.extend_from_slice(head);
    data.extend_from_slice(tail);
    fumi_core::fingerprint_hex(&data)
}

fn page_number(page: usize) -> Result<u32, Error> {
    u32::try_from(page + 1).map_err(|_| Error::new("page out of range"))
}

/// Sorted, merged ranges.
fn merge(mut ranges: Vec<Range<u64>>) -> Vec<Range<u64>> {
    ranges.sort_by_key(|r| r.start);
    let mut out: Vec<Range<u64>> = Vec::new();
    for r in ranges {
        match out.last_mut() {
            Some(last) if last.end >= r.start => last.end = last.end.max(r.end),
            _ => out.push(r),
        }
    }
    out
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
#[cfg(test)]
mod tests_real;
