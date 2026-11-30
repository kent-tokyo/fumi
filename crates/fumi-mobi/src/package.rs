//! Writing the converted book as an EPUB 3.

use crate::Resource;

pub(crate) struct Metadata {
    pub title: String,
    pub authors: Vec<String>,
    pub language: String,
    pub identifier: String,
    /// File name of the cover resource.
    pub cover: Option<String>,
    pub rtl: bool,
}

/// A file of the book besides the images and fonts.
pub(crate) struct File {
    pub name: String,
    pub media_type: &'static str,
    pub data: Vec<u8>,
    /// Part of the reading order.
    pub spine: bool,
}

pub(crate) struct TocItem {
    pub label: String,
    pub href: String,
    pub children: Vec<TocItem>,
}

#[derive(Default)]
pub(crate) struct Book {
    pub files: Vec<File>,
    pub toc: Vec<TocItem>,
}

pub(crate) fn escape(out: &mut String, s: &str) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
}

pub(crate) fn write(meta: &Metadata, book: &Book, res: &[Resource]) -> Vec<u8> {
    let mut opf = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"uid\">\n<metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n<dc:identifier id=\"uid\">",
    );
    escape(
        &mut opf,
        if meta.identifier.is_empty() {
            "mobi"
        } else {
            &meta.identifier
        },
    );
    opf.push_str("</dc:identifier>\n<dc:title>");
    escape(&mut opf, &meta.title);
    opf.push_str("</dc:title>\n");
    for a in &meta.authors {
        opf.push_str("<dc:creator>");
        escape(&mut opf, a);
        opf.push_str("</dc:creator>\n");
    }
    opf.push_str("<dc:language>");
    escape(
        &mut opf,
        if meta.language.is_empty() {
            "und"
        } else {
            &meta.language
        },
    );
    opf.push_str("</dc:language>\n</metadata>\n<manifest>\n<item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>\n");
    let item = |opf: &mut String, id: &str, name: &str, mt: &str, cover: bool| {
        opf.push_str("<item id=\"");
        opf.push_str(id);
        opf.push_str("\" href=\"");
        escape(opf, name);
        opf.push_str("\" media-type=\"");
        opf.push_str(mt);
        opf.push('"');
        if cover {
            opf.push_str(" properties=\"cover-image\"");
        }
        opf.push_str("/>\n");
    };
    for (i, f) in book.files.iter().enumerate() {
        item(&mut opf, &format!("f{i}"), &f.name, f.media_type, false);
    }
    for (i, r) in res.iter().enumerate() {
        let cover = meta.cover.as_deref() == Some(r.name.as_str());
        item(&mut opf, &format!("r{i}"), &r.name, r.media_type, cover);
    }
    opf.push_str("</manifest>\n<spine");
    if meta.rtl {
        opf.push_str(" page-progression-direction=\"rtl\"");
    }
    opf.push_str(">\n");
    for (i, f) in book.files.iter().enumerate() {
        if f.spine {
            opf.push_str(&format!("<itemref idref=\"f{i}\"/>\n"));
        }
    }
    opf.push_str("</spine>\n</package>\n");

    let mut nav = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\">\n<head><title>",
    );
    escape(&mut nav, &meta.title);
    nav.push_str("</title></head>\n<body>\n<nav epub:type=\"toc\">\n");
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
    list(&mut nav, &book.toc);
    nav.push_str("</nav>\n</body>\n</html>\n");

    let mut files: Vec<(String, &[u8])> = vec![
        ("mimetype".into(), b"application/epub+zip"),
        (
            "META-INF/container.xml".into(),
            b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\"><rootfiles><rootfile full-path=\"OEBPS/content.opf\" media-type=\"application/oebps-package+xml\"/></rootfiles></container>\n",
        ),
        ("OEBPS/content.opf".into(), opf.as_bytes()),
        ("OEBPS/nav.xhtml".into(), nav.as_bytes()),
    ];
    for f in &book.files {
        files.push((format!("OEBPS/{}", f.name), &f.data));
    }
    for r in res {
        files.push((format!("OEBPS/{}", r.name), &r.data));
    }
    fumi_core::zip::write_stored(&files).unwrap_or_default()
}

/// Builds a nested contents tree from entries with optional parent indices.
pub(crate) fn tree(items: Vec<(Option<usize>, TocItem)>) -> Vec<TocItem> {
    let n = items.len();
    let parents: Vec<Option<usize>> = items
        .iter()
        .enumerate()
        .map(|(i, (p, _))| p.filter(|&p| p < n && p != i))
        .collect();
    let mut slots: Vec<Option<TocItem>> = items.into_iter().map(|(_, t)| Some(t)).collect();
    // Children come after their parents: attach from the end backwards.
    for i in (0..n).rev() {
        if let Some(p) = parents[i].filter(|&p| p < i)
            && let Some(child) = slots[i].take()
            && let Some(parent) = slots[p].as_mut()
        {
            parent.children.insert(0, child);
        }
    }
    slots.into_iter().flatten().collect()
}
