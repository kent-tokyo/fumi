//! Packing an [`Fb2Book`] as an EPUB 3, so the reader opens it like any EPUB.

use fumi_core::epub::{self, Item};

use crate::{BINARY_PREFIX, Fb2Book, TocEntry, section_document};

/// The book as an uncompressed EPUB 3: one XHTML document per section,
/// a navigation document from the contents, and the images.
pub fn to_epub(book: &Fb2Book) -> Vec<u8> {
    let sections: Vec<String> = (0..book.sections.len())
        .map(|i| section_document(book, i))
        .collect();
    let mut items: Vec<Item<'_>> = sections
        .iter()
        .enumerate()
        .map(|(i, doc)| Item {
            id: format!("s{i}"),
            href: format!("fumi-section-{i}.xhtml"),
            media_type: "application/xhtml+xml",
            cover: false,
            spine: true,
            data: doc.as_bytes(),
        })
        .collect();
    items.extend(book.binaries.iter().enumerate().map(|(i, b)| Item {
        id: format!("b{i}"),
        href: format!("{BINARY_PREFIX}{}", b.id),
        media_type: if b.content_type.is_empty() {
            "application/octet-stream"
        } else {
            &b.content_type
        },
        cover: book.cover.as_deref() == Some(b.id.as_str()),
        spine: false,
        data: &b.data,
    }));
    epub::write(&epub::Epub {
        dir: "OEBPS/",
        nav: "nav.xhtml",
        identifier: if book.id.is_empty() { "fb2" } else { &book.id },
        title: &book.title,
        authors: &book.authors,
        language: &book.language,
        rtl: false,
        items,
        toc: &toc(&book.toc),
    })
}

fn toc(entries: &[TocEntry]) -> Vec<epub::TocEntry> {
    entries
        .iter()
        .map(|t| epub::TocEntry {
            label: t.text.clone(),
            href: format!("fumi-section-{}.xhtml#{}", t.section, t.id),
            children: toc(&t.children),
        })
        .collect()
}
