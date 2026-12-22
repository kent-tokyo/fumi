//! Writing an uncompressed EPUB 3, for the converters from other formats.

use crate::xml::escape;

/// A table of contents entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TocEntry {
    /// Label.
    pub label: String,
    /// Target, relative to the package document (`path#id`).
    pub href: String,
    /// Nested entries.
    pub children: Vec<TocEntry>,
}

/// A file listed in the manifest.
#[derive(Debug)]
pub struct Item<'a> {
    /// Manifest id.
    pub id: String,
    /// Path relative to the package document.
    pub href: String,
    /// Media type.
    pub media_type: &'a str,
    /// Whether this is the cover image.
    pub cover: bool,
    /// Whether it is part of the reading order.
    pub spine: bool,
    /// Contents.
    pub data: &'a [u8],
}

/// What [`write`] puts in an EPUB.
#[derive(Debug)]
pub struct Epub<'a> {
    /// Directory of the package document (`""` or `"OEBPS/"`).
    pub dir: &'a str,
    /// File name of the navigation document.
    pub nav: &'a str,
    /// `dc:identifier`.
    pub identifier: &'a str,
    /// Title.
    pub title: &'a str,
    /// Authors.
    pub authors: &'a [String],
    /// BCP 47 language tag; `""` is written as `und`.
    pub language: &'a str,
    /// Pages advance right to left.
    pub rtl: bool,
    /// The manifest, in order; spine items are read in this order.
    pub items: Vec<Item<'a>>,
    /// Table of contents.
    pub toc: &'a [TocEntry],
}

/// Writes the book; empty if it is too large for a ZIP without ZIP64.
#[must_use]
pub fn write(book: &Epub<'_>) -> Vec<u8> {
    let container = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\"><rootfiles><rootfile full-path=\"{}content.opf\" media-type=\"application/oebps-package+xml\"/></rootfiles></container>\n",
        book.dir
    );
    let opf = package_document(book);
    let nav = nav_document(book);
    let mut files: Vec<(String, &[u8])> = vec![
        ("mimetype".into(), b"application/epub+zip"),
        ("META-INF/container.xml".into(), container.as_bytes()),
        (format!("{}content.opf", book.dir), opf.as_bytes()),
        (format!("{}{}", book.dir, book.nav), nav.as_bytes()),
    ];
    for item in &book.items {
        files.push((format!("{}{}", book.dir, item.href), item.data));
    }
    crate::zip::write_stored(&files).unwrap_or_default()
}

fn package_document(book: &Epub<'_>) -> String {
    let mut o = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"uid\">\n<metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n<dc:identifier id=\"uid\">",
    );
    escape(&mut o, book.identifier);
    o.push_str("</dc:identifier>\n<dc:title>");
    escape(&mut o, book.title);
    o.push_str("</dc:title>\n");
    for a in book.authors {
        o.push_str("<dc:creator>");
        escape(&mut o, a);
        o.push_str("</dc:creator>\n");
    }
    o.push_str("<dc:language>");
    escape(
        &mut o,
        if book.language.is_empty() {
            "und"
        } else {
            book.language
        },
    );
    o.push_str("</dc:language>\n</metadata>\n<manifest>\n<item id=\"nav\" href=\"");
    escape(&mut o, book.nav);
    o.push_str("\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>\n");
    for item in &book.items {
        o.push_str("<item id=\"");
        o.push_str(&item.id);
        o.push_str("\" href=\"");
        escape(&mut o, &item.href);
        o.push_str("\" media-type=\"");
        escape(&mut o, item.media_type);
        o.push('"');
        if item.cover {
            o.push_str(" properties=\"cover-image\"");
        }
        o.push_str("/>\n");
    }
    o.push_str("</manifest>\n<spine");
    if book.rtl {
        o.push_str(" page-progression-direction=\"rtl\"");
    }
    o.push_str(">\n");
    for item in book.items.iter().filter(|i| i.spine) {
        o.push_str("<itemref idref=\"");
        o.push_str(&item.id);
        o.push_str("\"/>\n");
    }
    o.push_str("</spine>\n</package>\n");
    o
}

fn nav_document(book: &Epub<'_>) -> String {
    let mut o = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\">\n<head><title>",
    );
    escape(&mut o, book.title);
    o.push_str("</title></head>\n<body>\n<nav epub:type=\"toc\">\n");
    list(&mut o, book.toc);
    o.push_str("</nav>\n</body>\n</html>\n");
    o
}

fn list(o: &mut String, entries: &[TocEntry]) {
    if entries.is_empty() {
        return;
    }
    o.push_str("<ol>\n");
    for t in entries {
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
