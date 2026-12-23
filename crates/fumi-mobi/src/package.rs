//! Writing the converted book as an EPUB 3.

pub(crate) use fumi_core::epub::TocEntry as TocItem;
use fumi_core::epub::{self, Item};
pub(crate) use fumi_core::xml::escape;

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

#[derive(Default)]
pub(crate) struct Book {
    pub files: Vec<File>,
    pub toc: Vec<TocItem>,
}

pub(crate) fn write(meta: &Metadata, book: &Book, res: &[Resource]) -> Vec<u8> {
    let files = book.files.iter().enumerate().map(|(i, f)| Item {
        id: format!("f{i}"),
        href: f.name.clone(),
        media_type: f.media_type,
        cover: false,
        spine: f.spine,
        data: &f.data,
    });
    let resources = res.iter().enumerate().map(|(i, r)| Item {
        id: format!("r{i}"),
        href: r.name.clone(),
        media_type: r.media_type,
        cover: meta.cover.as_deref() == Some(r.name.as_str()),
        spine: false,
        data: &r.data,
    });
    epub::write(&epub::Epub {
        dir: "OEBPS/",
        nav: "nav.xhtml",
        identifier: if meta.identifier.is_empty() {
            "mobi"
        } else {
            &meta.identifier
        },
        title: &meta.title,
        authors: &meta.authors,
        language: &meta.language,
        rtl: meta.rtl,
        items: files.chain(resources).collect(),
        toc: &book.toc,
    })
}

const MAX_DEPTH: usize = 32;

/// Builds a nested contents tree from entries with optional parent indices.
pub(crate) fn tree(items: Vec<(Option<usize>, TocItem)>) -> Vec<TocItem> {
    let n = items.len();
    // Parents come before their children. Levels beyond MAX_DEPTH become
    // siblings, so that walking the tree cannot overflow the stack.
    let mut parents: Vec<Option<usize>> = Vec::with_capacity(n);
    let mut depth: Vec<usize> = Vec::with_capacity(n);
    for (i, (p, _)) in items.iter().enumerate() {
        let mut p = p.filter(|&p| p < i);
        if let Some(q) = p
            && depth[q] >= MAX_DEPTH
        {
            p = parents[q];
        }
        depth.push(p.map_or(0, |p| depth[p] + 1));
        parents.push(p);
    }
    let mut slots: Vec<Option<TocItem>> = items.into_iter().map(|(_, t)| Some(t)).collect();
    // Children come after their parents: attach from the end backwards, and
    // put each item's children in order once they are all there.
    for i in (0..n).rev() {
        if let Some(p) = parents[i]
            && let Some(mut child) = slots[i].take()
            && let Some(parent) = slots[p].as_mut()
        {
            child.children.reverse();
            parent.children.push(child);
        }
    }
    let mut roots: Vec<TocItem> = slots.into_iter().flatten().collect();
    for root in &mut roots {
        root.children.reverse();
    }
    roots
}
