//! Packing an [`Fb2Book`] as an EPUB 3, so the reader opens it like any EPUB.

use crate::{BINARY_PREFIX, Fb2Book, TocEntry, escape, section_document};

/// The book as an uncompressed EPUB 3: one XHTML document per section,
/// a navigation document from the contents, and the images.
pub fn to_epub(book: &Fb2Book) -> Vec<u8> {
    let mut files: Vec<(String, Vec<u8>)> = vec![
        ("mimetype".into(), b"application/epub+zip".to_vec()),
        (
            "META-INF/container.xml".into(),
            b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\"><rootfiles><rootfile full-path=\"OEBPS/content.opf\" media-type=\"application/oebps-package+xml\"/></rootfiles></container>\n".to_vec(),
        ),
    ];
    files.push(("OEBPS/content.opf".into(), opf(book).into_bytes()));
    files.push(("OEBPS/nav.xhtml".into(), nav(book).into_bytes()));
    for i in 0..book.sections.len() {
        files.push((
            format!("OEBPS/fumi-section-{i}.xhtml"),
            section_document(book, i).into_bytes(),
        ));
    }
    for b in &book.binaries {
        files.push((format!("OEBPS/{BINARY_PREFIX}{}", b.id), b.data.clone()));
    }
    fumi_core::zip::write_stored(&files).unwrap_or_default()
}

fn opf(book: &Fb2Book) -> String {
    let mut o = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"uid\">\n<metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n<dc:identifier id=\"uid\">",
    );
    escape(&mut o, if book.id.is_empty() { "fb2" } else { &book.id });
    o.push_str("</dc:identifier>\n<dc:title>");
    escape(&mut o, &book.title);
    o.push_str("</dc:title>\n");
    for a in &book.authors {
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
            &book.language
        },
    );
    o.push_str("</dc:language>\n</metadata>\n<manifest>\n<item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>\n");
    for i in 0..book.sections.len() {
        o.push_str(&format!(
            "<item id=\"s{i}\" href=\"fumi-section-{i}.xhtml\" media-type=\"application/xhtml+xml\"/>\n"
        ));
    }
    for (i, b) in book.binaries.iter().enumerate() {
        o.push_str(&format!("<item id=\"b{i}\" href=\""));
        escape(&mut o, BINARY_PREFIX);
        escape(&mut o, &b.id);
        o.push_str("\" media-type=\"");
        escape(
            &mut o,
            if b.content_type.is_empty() {
                "application/octet-stream"
            } else {
                &b.content_type
            },
        );
        o.push('"');
        if book.cover.as_deref() == Some(b.id.as_str()) {
            o.push_str(" properties=\"cover-image\"");
        }
        o.push_str("/>\n");
    }
    o.push_str("</manifest>\n<spine>\n");
    for i in 0..book.sections.len() {
        o.push_str(&format!("<itemref idref=\"s{i}\"/>\n"));
    }
    o.push_str("</spine>\n</package>\n");
    o
}

fn nav(book: &Fb2Book) -> String {
    let mut o = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\">\n<head><title>",
    );
    escape(&mut o, &book.title);
    o.push_str("</title></head>\n<body>\n<nav epub:type=\"toc\">\n");
    list(&mut o, &book.toc);
    o.push_str("</nav>\n</body>\n</html>\n");
    o
}

fn list(o: &mut String, entries: &[TocEntry]) {
    if entries.is_empty() {
        return;
    }
    o.push_str("<ol>\n");
    for t in entries {
        o.push_str(&format!("<li><a href=\"fumi-section-{}.xhtml#", t.section));
        escape(o, &t.id);
        o.push_str("\">");
        escape(o, &t.text);
        o.push_str("</a>");
        list(o, &t.children);
        o.push_str("</li>\n");
    }
    o.push_str("</ol>\n");
}
