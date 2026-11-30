//! A minimal EPUB 3 writer shared by the converters.

use crate::escape;

/// A book ready to be written as an EPUB.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Package {
    /// Title.
    pub title: String,
    /// Authors.
    pub authors: Vec<String>,
    /// BCP 47 language tag (`"und"` when unknown).
    pub language: String,
    /// Content documents in reading order.
    pub sections: Vec<Section>,
    /// Table of contents.
    pub toc: Vec<TocItem>,
    /// Images, stylesheets and other files referenced by the sections.
    pub resources: Vec<Resource>,
    /// Page progression: `"rtl"` for right-to-left (vertical CJK books), or
    /// empty for the default.
    pub page_progression: String,
}

/// One content document.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Section {
    /// Path inside the EPUB (relative to the package document).
    pub path: String,
    /// The complete (X)HTML document.
    pub content: String,
}

/// A table of contents entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TocItem {
    /// Label.
    pub label: String,
    /// Target, relative to the package document (`path#id`).
    pub href: String,
    /// Nested entries.
    pub children: Vec<TocItem>,
}

/// A file other than a content document.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Resource {
    /// Path inside the EPUB (relative to the package document).
    pub path: String,
    /// Contents.
    pub data: Vec<u8>,
}

/// Media type from a file extension.
pub(crate) fn media_type(path: &str) -> &'static str {
    let ext = path.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    match ext.as_deref() {
        Some("xhtml" | "xht") => "application/xhtml+xml",
        Some("html" | "htm") => "text/html",
        Some("css") => "text/css",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("png") => "image/png",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("svg") => "image/svg+xml",
        Some("avif") => "image/avif",
        Some("ttf") => "font/ttf",
        Some("otf") => "font/otf",
        Some("woff") => "font/woff",
        Some("woff2") => "font/woff2",
        Some("mp3") => "audio/mpeg",
        Some("ogg" | "oga") => "audio/ogg",
        Some("mp4" | "m4a") => "audio/mp4",
        _ => "application/octet-stream",
    }
}

impl Package {
    /// Builds the TOC tree from flat `(level, label, href)` entries.
    #[must_use]
    pub fn toc_tree(flat: &[(u8, String, String)]) -> Vec<TocItem> {
        fn build(flat: &[(u8, String, String)], i: &mut usize, level: u8) -> Vec<TocItem> {
            let mut out = Vec::new();
            while let Some((l, label, href)) = flat.get(*i) {
                if *l < level {
                    break;
                }
                *i += 1;
                let children = build(flat, i, l + 1);
                out.push(TocItem {
                    label: label.clone(),
                    href: href.clone(),
                    children,
                });
            }
            out
        }
        let min = flat.iter().map(|e| e.0).min().unwrap_or(1);
        let mut i = 0;
        let mut out = Vec::new();
        while i < flat.len() {
            out.extend(build(flat, &mut i, min));
        }
        out
    }

    /// Writes the book as an uncompressed EPUB 3.
    #[must_use]
    pub fn to_epub(&self) -> Vec<u8> {
        let mut files: Vec<(String, Vec<u8>)> = vec![
            ("mimetype".into(), b"application/epub+zip".to_vec()),
            (
                "META-INF/container.xml".into(),
                b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\"><rootfiles><rootfile full-path=\"content.opf\" media-type=\"application/oebps-package+xml\"/></rootfiles></container>\n".to_vec(),
            ),
            ("content.opf".into(), self.opf().into_bytes()),
            ("fumi-nav.xhtml".into(), self.nav().into_bytes()),
        ];
        for s in &self.sections {
            files.push((s.path.clone(), s.content.clone().into_bytes()));
        }
        for r in &self.resources {
            files.push((r.path.clone(), r.data.clone()));
        }
        fumi_core::zip::write_stored(&files).unwrap_or_default()
    }

    fn opf(&self) -> String {
        let mut o = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"uid\">\n<metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n<dc:identifier id=\"uid\">fumi-text</dc:identifier>\n<dc:title>",
        );
        escape(&mut o, &self.title);
        o.push_str("</dc:title>\n");
        for a in &self.authors {
            o.push_str("<dc:creator>");
            escape(&mut o, a);
            o.push_str("</dc:creator>\n");
        }
        o.push_str("<dc:language>");
        escape(
            &mut o,
            if self.language.is_empty() {
                "und"
            } else {
                &self.language
            },
        );
        o.push_str("</dc:language>\n</metadata>\n<manifest>\n<item id=\"nav\" href=\"fumi-nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>\n");
        for (i, s) in self.sections.iter().enumerate() {
            o.push_str(&format!("<item id=\"s{i}\" href=\""));
            escape(&mut o, &s.path);
            o.push_str("\" media-type=\"application/xhtml+xml\"/>\n");
        }
        for (i, r) in self.resources.iter().enumerate() {
            o.push_str(&format!("<item id=\"r{i}\" href=\""));
            escape(&mut o, &r.path);
            o.push_str("\" media-type=\"");
            o.push_str(media_type(&r.path));
            o.push_str("\"/>\n");
        }
        if self.page_progression == "rtl" {
            o.push_str("</manifest>\n<spine page-progression-direction=\"rtl\">\n");
        } else {
            o.push_str("</manifest>\n<spine>\n");
        }
        for i in 0..self.sections.len() {
            o.push_str(&format!("<itemref idref=\"s{i}\"/>\n"));
        }
        o.push_str("</spine>\n</package>\n");
        o
    }

    fn nav(&self) -> String {
        let mut o = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\">\n<head><title>",
        );
        escape(&mut o, &self.title);
        o.push_str("</title></head>\n<body>\n<nav epub:type=\"toc\">\n");
        list(&mut o, &self.toc);
        o.push_str("</nav>\n</body>\n</html>\n");
        o
    }
}

fn list(o: &mut String, items: &[TocItem]) {
    if items.is_empty() {
        return;
    }
    o.push_str("<ol>\n");
    for t in items {
        o.push_str("<li><a href=\"");
        escape(o, &t.href);
        o.push_str("\">");
        escape(o, &t.label);
        o.push_str("</a>");
        list(o, &t.children);
        o.push_str("</li>\n");
    }
    o.push_str("</ol>\n");
}

/// The start of an XHTML content document up to and including `<body>`,
/// with the EPUB namespace declared (for `epub:type`).
#[must_use]
pub fn document_head(title: &str, lang: &str, css: &str) -> String {
    let mut o = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\"",
    );
    if !lang.is_empty() {
        o.push_str(" lang=\"");
        escape(&mut o, lang);
        o.push_str("\" xml:lang=\"");
        escape(&mut o, lang);
        o.push('"');
    }
    o.push_str(">\n<head>\n<meta charset=\"utf-8\"/>\n<title>");
    escape(&mut o, title);
    o.push_str("</title>\n<style>");
    o.push_str(css);
    o.push_str("</style>\n</head>\n<body>\n");
    o
}

/// The end of a content document.
pub const DOCUMENT_TAIL: &str = "</body>\n</html>\n";
