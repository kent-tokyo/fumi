//! A minimal EPUB 3 writer shared by the converters.

pub use fumi_core::epub::TocEntry as TocItem;
use fumi_core::epub::{self, Item};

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
        let sections = self.sections.iter().enumerate().map(|(i, s)| Item {
            id: format!("s{i}"),
            href: s.path.clone(),
            media_type: "application/xhtml+xml",
            cover: false,
            spine: true,
            data: s.content.as_bytes(),
        });
        let resources = self.resources.iter().enumerate().map(|(i, r)| Item {
            id: format!("r{i}"),
            href: r.path.clone(),
            media_type: media_type(&r.path),
            cover: false,
            spine: false,
            data: &r.data,
        });
        epub::write(&epub::Epub {
            dir: "",
            nav: "fumi-nav.xhtml",
            identifier: "fumi-text",
            title: &self.title,
            authors: &self.authors,
            language: &self.language,
            rtl: self.page_progression == "rtl",
            items: sections.chain(resources).collect(),
            toc: &self.toc,
        })
    }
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
