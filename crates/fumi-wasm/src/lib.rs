//! WebAssembly bindings used by the `<fumi-reader>` web component.
//!
//! Calls cross the JS boundary once per section or resource, never per
//! glyph or per pixel, so the bridge cost stays negligible. The book's bytes
//! are moved into WASM memory once and parsed lazily from there.

#![forbid(unsafe_code)]

mod json;

use fumi_aozora::AozoraBook;
use fumi_core::PageProgression;
use fumi_core::zip::ZipArchive;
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

/// Guesses the format of a file from its first bytes and contents:
/// `"epub"`, `"aozora-zip"` (a ZIP containing a `.txt`), `"zip"` (any other
/// ZIP) or `"text"`.
#[wasm_bindgen]
pub fn detect(bytes: &[u8]) -> String {
    if !bytes.starts_with(b"PK\x03\x04") {
        return "text".into();
    }
    let Ok(zip) = ZipArchive::new(bytes) else {
        return "zip".into();
    };
    let kind = if zip.entry("META-INF/container.xml").is_some() {
        "epub"
    } else if zip
        .entries()
        .iter()
        .any(|e| e.name.to_ascii_lowercase().ends_with(".txt"))
    {
        "aozora-zip"
    } else {
        "zip"
    };
    kind.into()
}

/// Returns the raw bytes of the first `.txt` entry of an Aozora Bunko ZIP,
/// for decoding with `TextDecoder` (UTF-8 or Shift_JIS) on the JS side.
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
}

/// An opened book.
#[wasm_bindgen]
pub struct Book {
    inner: Inner,
}

#[wasm_bindgen]
impl Book {
    /// Opens an EPUB. The bytes are moved into WASM memory.
    #[wasm_bindgen(js_name = openEpub)]
    pub fn open_epub(bytes: Box<[u8]>) -> Result<Book, JsError> {
        let epub = Epub::open(bytes).map_err(js)?;
        Ok(Book {
            inner: Inner::Epub(Box::new(epub)),
        })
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
        })
    }

    /// `"epub"` or `"aozora"`.
    #[wasm_bindgen(getter)]
    pub fn format(&self) -> String {
        match self.inner {
            Inner::Epub(_) => "epub".into(),
            Inner::Aozora { .. } => "aozora".into(),
        }
    }

    /// Title.
    #[wasm_bindgen(getter)]
    pub fn title(&self) -> String {
        match &self.inner {
            Inner::Epub(e) => e.package.metadata.title.clone(),
            Inner::Aozora { book, .. } => book.title.clone(),
        }
    }

    /// Authors, comma-separated.
    #[wasm_bindgen(getter)]
    pub fn author(&self) -> String {
        match &self.inner {
            Inner::Epub(e) => e.package.metadata.creators.join(", "),
            Inner::Aozora { book, .. } => book.author.clone(),
        }
    }

    /// BCP 47 language tag, when known.
    #[wasm_bindgen(getter)]
    pub fn language(&self) -> String {
        match &self.inner {
            Inner::Epub(e) => e.package.metadata.language.clone(),
            Inner::Aozora { .. } => "ja".into(),
        }
    }

    /// Page progression: `"ltr"` or `"rtl"`.
    #[wasm_bindgen(getter)]
    pub fn direction(&self) -> String {
        let p = match &self.inner {
            Inner::Epub(e) => e.page_progression(),
            Inner::Aozora { .. } => PageProgression::Rtl,
        };
        match p {
            PageProgression::Ltr => "ltr".into(),
            PageProgression::Rtl => "rtl".into(),
        }
    }

    /// Whether the book is fixed-layout.
    #[wasm_bindgen(getter, js_name = fixedLayout)]
    pub fn fixed_layout(&self) -> bool {
        matches!(&self.inner, Inner::Epub(e) if e.package.fixed_layout)
    }

    /// Number of sections (EPUB spine items or Aozora page-break sections).
    #[wasm_bindgen(getter, js_name = sectionCount)]
    pub fn section_count(&self) -> usize {
        match &self.inner {
            Inner::Epub(e) => e.package.spine.len(),
            Inner::Aozora { book, .. } => book.sections.len().max(1),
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
            Inner::Epub(e) => {
                let bytes = e.read_spine(index).map_err(js)?;
                let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
                Ok(String::from_utf8_lossy(bytes).into_owned())
            }
            Inner::Aozora { book, .. } => Ok(fumi_aozora::section_document(book, index, None)),
        }
    }

    /// Whether section `index` is linear (part of the main reading order).
    #[wasm_bindgen(js_name = sectionLinear)]
    pub fn section_linear(&self, index: usize) -> bool {
        match &self.inner {
            Inner::Epub(e) => e.package.spine.get(index).is_some_and(|s| s.linear),
            Inner::Aozora { .. } => true,
        }
    }

    /// Resolves `href` against `base` (both paths inside the book).
    pub fn resolve(&self, base: &str, href: &str) -> String {
        fumi_epub::resolve(base, href)
    }

    /// Reads a resource (image, stylesheet, font…) by full path.
    pub fn resource(&self, path: &str) -> Option<Vec<u8>> {
        let path = path.split('#').next().unwrap_or(path);
        match &self.inner {
            Inner::Epub(e) => e.read(path).ok().map(|c| c.into_owned()),
            Inner::Aozora {
                archive: Some(a), ..
            } => a.read(path).ok().map(|c| c.into_owned()),
            Inner::Aozora { archive: None, .. } => None,
        }
    }

    /// Media type of a resource, from the manifest or the file extension.
    #[wasm_bindgen(js_name = mediaType)]
    pub fn media_type(&self, path: &str) -> String {
        let path = path.split('#').next().unwrap_or(path);
        if let Inner::Epub(e) = &self.inner
            && let Some(m) = e.package.manifest.iter().find(|m| m.path == path)
        {
            return m.media_type.clone();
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
        }
        out.push(']');
        out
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
    fn aozora_book() {
        let book =
            Book::open_aozora("題\n著者\n\n本文《ほんぶん》\n［＃改ページ］\n二\n", None).unwrap();
        assert_eq!(
            (book.title(), book.author(), book.direction()),
            ("題".into(), "著者".into(), "rtl".into())
        );
        assert_eq!(book.section_count(), 2);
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
        let book =
            Book::open_aozora("t\na\n\n［＃挿絵（fig.png）入る］\n", Some(aozora.into())).unwrap();
        let base = book.section_path(0);
        assert_eq!(base, "a/fumi-section-0.xhtml");
        let path = book.resolve(&base, "fig.png");
        assert_eq!(book.resource(&path).unwrap(), b"PNG");
        assert_eq!(book.media_type(&path), "image/png");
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
