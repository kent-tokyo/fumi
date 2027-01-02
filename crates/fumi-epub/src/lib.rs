//! EPUB 2 / 3 reader for fumi.
//!
//! [`Epub::open`] parses only what is needed to start reading:
//! `META-INF/container.xml`, the package document (OPF) and the navigation
//! document (EPUB 3 NAV, falling back to the EPUB 2 NCX). Content documents
//! and images are read lazily with [`Epub::read`]; stored entries are
//! returned without copying.
//!
//! Layout metadata is exposed directly: `page-progression-direction`
//! (left- or right-bound), `rendition:layout` (fixed-layout comics) and
//! per-page `page-spread-left/right` (two-page spreads).

#![forbid(unsafe_code)]

mod chapters;
mod css;
mod nav;
mod obfuscation;
mod opf;
mod path;
pub mod smil;
pub mod text;
mod xml;

use std::borrow::Cow;
use std::fmt;

use fumi_core::PageProgression;
use fumi_core::zip::{ZipArchive, ZipError};

pub use css::standardize_css;
pub use obfuscation::Algorithm as Obfuscation;
pub use path::resolve;

/// Errors from [`Epub::open`] and [`Epub::read`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The container could not be read.
    Zip(ZipError),
    /// A required XML document is malformed.
    Xml(String),
    /// A required part of the package is missing.
    Missing(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Zip(e) => e.fmt(f),
            Self::Xml(e) => write!(f, "malformed XML: {e}"),
            Self::Missing(what) => write!(f, "missing {what}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<ZipError> for Error {
    fn from(e: ZipError) -> Self {
        Self::Zip(e)
    }
}

/// The longest manifest `fallback` chain followed.
const MAX_FALLBACKS: usize = 32;

/// Dublin Core metadata.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Metadata {
    /// `dc:title` (the first one).
    pub title: String,
    /// `dc:creator`, in document order.
    pub creators: Vec<String>,
    /// `dc:language` (the first one).
    pub language: String,
    /// `dc:identifier` (the unique identifier when it can be determined).
    pub identifier: String,
    /// `primary-writing-mode` meta (e.g. `vertical-rl`), when declared.
    pub primary_writing_mode: Option<String>,
}

/// `rendition:spread`: when fixed-layout pages are shown two at a time.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Spread {
    /// `auto` (the default): the reading system decides.
    #[default]
    Auto,
    /// `none`: always one page at a time.
    None,
    /// `landscape`: two pages in landscape orientation only.
    Landscape,
    /// `both` (and the deprecated `portrait`): two pages in either orientation.
    Both,
}

impl Spread {
    fn from_property(value: &str) -> Self {
        match value.trim() {
            "none" => Self::None,
            "landscape" => Self::Landscape,
            "both" | "portrait" => Self::Both,
            _ => Self::Auto,
        }
    }

    /// The property value (`auto`, `none`, `landscape`, `both`).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::None => "none",
            Self::Landscape => "landscape",
            Self::Both => "both",
        }
    }
}

/// A resource listed in the manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestItem {
    /// `id` attribute.
    pub id: String,
    /// Full path inside the container (resolved and percent-decoded).
    pub path: String,
    /// `media-type` attribute.
    pub media_type: String,
    /// `properties` attribute, split on whitespace (`nav`, `cover-image`…).
    pub properties: Vec<String>,
    /// `media-overlay` attribute: the id of the SMIL item that narrates it.
    pub media_overlay: Option<String>,
    /// `fallback` attribute: the id of the item to use where this one's
    /// media type is not supported (foreign spine items).
    pub fallback: Option<String>,
}

/// Which side of a spread a page belongs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageSpread {
    /// `page-spread-left`.
    Left,
    /// `page-spread-right`.
    Right,
    /// `rendition:page-spread-center` (a page shown alone, centered).
    Center,
}

/// One entry of the reading order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpineItem {
    /// Index into [`Package::manifest`].
    pub manifest: usize,
    /// `linear="no"` items are auxiliary content outside the main flow.
    pub linear: bool,
    /// The EPUB CFI step of this item's `<itemref>` within `<spine>` (2 for
    /// the first, counting items whose manifest entry is missing).
    pub cfi_step: usize,
    /// Requested spread position, if any.
    pub spread: Option<PageSpread>,
    /// Whether this page is fixed-layout (from the package default or the
    /// item's own `rendition:layout-*` property).
    pub fixed_layout: bool,
}

/// One node of the table of contents.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NavPoint {
    /// Label text.
    pub label: String,
    /// Target path inside the container, with fragment (`text/ch1.xhtml#p3`).
    /// Empty for unlinked headings.
    pub href: String,
    /// Nested entries.
    pub children: Vec<NavPoint>,
}

/// The parsed package document.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Package {
    /// Path of the OPF inside the container.
    pub opf_path: String,
    /// `version` attribute of `<package>` (`"2.0"`, `"3.0"`…).
    pub version: String,
    /// Metadata.
    pub metadata: Metadata,
    /// Manifest in document order.
    pub manifest: Vec<ManifestItem>,
    /// Reading order.
    pub spine: Vec<SpineItem>,
    /// The EPUB CFI step of `<spine>` within `<package>` (usually 6).
    pub spine_cfi_step: usize,
    /// `page-progression-direction` on `<spine>`, if declared.
    pub page_progression: Option<PageProgression>,
    /// Whether the whole book is fixed-layout (`rendition:layout` =
    /// `pre-paginated`).
    pub fixed_layout: bool,
    /// `rendition:spread`.
    pub spread: Spread,
    /// Index into [`Package::manifest`] of the cover image.
    pub cover_image: Option<usize>,
    /// Table of contents.
    pub toc: Vec<NavPoint>,
}

/// An opened EPUB. `D` is the byte container (`&[u8]`, `Vec<u8>`…).
#[derive(Debug)]
pub struct Epub<D> {
    archive: ZipArchive<D>,
    /// The parsed package.
    pub package: Package,
    /// Obfuscated fonts (from `META-INF/encryption.xml`) with their keys.
    obfuscated: Vec<(String, Obfuscation, Vec<u8>)>,
    /// Chapter anchors to insert into content documents, per path, for a
    /// table of contents found in the text (see [`Epub::read_spine_text`]).
    anchors: Vec<(String, chapters::Anchors)>,
}

impl<D: AsRef<[u8]>> Epub<D> {
    /// Opens an EPUB held in memory.
    pub fn open(data: D) -> Result<Self, Error> {
        Self::from_archive(ZipArchive::new(data)?)
    }

    /// Opens a sparse EPUB (see [`ZipArchive::sparse`]). Fails with
    /// [`ZipError::Missing`] until the package documents are loaded.
    pub fn open_sparse(data: D, present: &[(u64, u64)]) -> Result<Self, Error> {
        Self::from_archive(ZipArchive::sparse(data, present)?)
    }

    fn from_archive(archive: ZipArchive<D>) -> Result<Self, Error> {
        // Bytes still to load win over a missing part.
        let required = |what| {
            move |e: ZipError| match e {
                ZipError::Missing(_) => Error::Zip(e),
                _ => Error::Missing(what),
            }
        };
        let container = archive
            .read_to_string("META-INF/container.xml")
            .map_err(required("META-INF/container.xml"))?;
        let opf_path = opf::rootfile(&container)?;
        let opf_text = archive
            .read_to_string(&opf_path)
            .map_err(required("package document"))?;
        let mut package = opf::parse(&opf_text, &opf_path)?;

        // Navigation: EPUB 3 nav document first, then the EPUB 2 NCX.
        let nav = package
            .manifest
            .iter()
            .find(|m| m.properties.iter().any(|p| p == "nav"));
        let ncx = package
            .manifest
            .iter()
            .find(|m| m.media_type == "application/x-dtbncx+xml");
        if let Some(item) = nav
            && let Ok(text) = archive.read_to_string(&item.path)
        {
            package.toc = nav::parse_nav(&text, &item.path);
        }
        if package.toc.is_empty()
            && let Some(item) = ncx
            && let Ok(text) = archive.read_to_string(&item.path)
        {
            package.toc = nav::parse_ncx(&text, &item.path);
        }
        // No chapters listed (Gutenberg's EPUBs made from plain text): the
        // chapter lines in the text, when the whole book is at hand.
        let mut anchors = Vec::new();
        if !archive.is_sparse() && chapters::is_trivial(&package.toc) {
            let (found, inserted) = chapters::find(&archive, &package);
            if !found.is_empty() {
                // Keep the licence entry at the end.
                let mut toc = found;
                toc.append(&mut package.toc);
                package.toc = toc;
                anchors = inserted;
            }
        }
        let obfuscated = match archive.read_to_string("META-INF/encryption.xml") {
            Ok(xml) => obfuscation::parse(&xml)
                .into_iter()
                .map(|(path, alg)| {
                    let key = obfuscation::key(alg, &package.metadata.identifier);
                    (path, alg, key)
                })
                .collect(),
            Err(_) => Vec::new(),
        };
        let missing = archive.take_missing();
        if !missing.is_empty() {
            return Err(Error::Zip(ZipError::Missing(missing)));
        }

        Ok(Self {
            archive,
            package,
            obfuscated,
            anchors,
        })
    }

    /// The underlying archive.
    pub fn archive(&self) -> &ZipArchive<D> {
        &self.archive
    }

    /// The underlying archive, to load more of a sparse one.
    pub fn archive_mut(&mut self) -> &mut ZipArchive<D> {
        &mut self.archive
    }

    /// Reads a resource by its full path inside the container. Obfuscated
    /// fonts are returned de-obfuscated.
    pub fn read(&self, path: &str) -> Result<Cow<'_, [u8]>, Error> {
        let data = self.archive.read(path)?;
        match self.obfuscated.iter().find(|(p, ..)| p == path) {
            Some((_, alg, key)) => {
                let mut data = data.into_owned();
                obfuscation::deobfuscate(&mut data, *alg, key);
                Ok(Cow::Owned(data))
            }
            None => Ok(data),
        }
    }

    /// How the resource at `path` is obfuscated, if it is.
    pub fn obfuscation(&self, path: &str) -> Option<Obfuscation> {
        self.obfuscated
            .iter()
            .find(|(p, ..)| p == path)
            .map(|&(_, alg, _)| alg)
    }

    /// The content document of spine item `index` as text, with the anchors
    /// of a table of contents found in the text inserted.
    pub fn read_spine_text(&self, index: usize) -> Result<String, Error> {
        let bytes = self.read_spine(index)?;
        let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
        let text = String::from_utf8_lossy(bytes);
        let path = &self.package.manifest[self.package.spine[index].manifest].path;
        Ok(match self.anchors.iter().find(|(p, _)| p == path) {
            Some((_, a)) => chapters::insert(&text, a),
            None => text.into_owned(),
        })
    }

    /// The path to load for a resource: a foreign image (one browsers do not
    /// decode, such as PSD) is replaced by the first item of its manifest
    /// `fallback` chain that is a core image type. Other paths are returned
    /// as they are.
    pub fn resource_path<'a>(&'a self, path: &'a str) -> &'a str {
        const CORE: [&str; 6] = [
            "image/gif",
            "image/jpeg",
            "image/png",
            "image/svg+xml",
            "image/webp",
            "image/avif",
        ];
        let manifest = &self.package.manifest;
        let Some(mut at) = manifest.iter().position(|m| m.path == path) else {
            return path;
        };
        let foreign = |m: &ManifestItem| {
            let t = m.media_type.trim().to_ascii_lowercase();
            !CORE.contains(&t.as_str())
                && (t.starts_with("image/") || t == "application/octet-stream")
        };
        if !foreign(&manifest[at]) {
            return path;
        }
        for _ in 0..manifest.len().min(MAX_FALLBACKS) {
            let Some(next) = manifest[at].fallback.as_deref() else {
                break;
            };
            let Some(i) = manifest.iter().position(|m| m.id == next) else {
                break;
            };
            at = i;
            if !foreign(&manifest[at]) {
                return &manifest[at].path;
            }
        }
        path
    }

    /// Reads the content document of spine item `index`.
    pub fn read_spine(&self, index: usize) -> Result<Cow<'_, [u8]>, Error> {
        let item = self
            .package
            .spine
            .get(index)
            .ok_or(Error::Missing("spine item"))?;
        self.read(&self.package.manifest[item.manifest].path)
    }

    /// The Media Overlay clips that narrate spine item `index`, in reading
    /// order; empty when it has none.
    pub fn overlay(&self, index: usize) -> Result<Vec<smil::Clip>, Error> {
        let Some(id) = self
            .spine_item(index)
            .and_then(|m| m.media_overlay.as_deref())
        else {
            return Ok(Vec::new());
        };
        let Some(item) = self.package.manifest.iter().find(|m| m.id == id) else {
            return Ok(Vec::new());
        };
        let text = self.archive.read_to_string(&item.path)?;
        Ok(smil::parse(&text, &item.path))
    }

    /// The manifest item of spine entry `index`.
    pub fn spine_item(&self, index: usize) -> Option<&ManifestItem> {
        self.package
            .spine
            .get(index)
            .map(|s| &self.package.manifest[s.manifest])
    }

    /// Effective page progression: the declared direction, else right-to-left
    /// for books whose primary writing mode is `vertical-rl` and for books in
    /// a right-to-left script (Arabic, Hebrew, Persian…), else left-to-right.
    pub fn page_progression(&self) -> PageProgression {
        if let Some(p) = self.package.page_progression {
            return p;
        }
        let m = &self.package.metadata;
        let vertical_rl = m
            .primary_writing_mode
            .as_deref()
            .is_some_and(|w| w.trim() == "vertical-rl");
        if vertical_rl || rtl_language(&m.language) {
            PageProgression::Rtl
        } else {
            PageProgression::Ltr
        }
    }
}

/// Whether a BCP 47 language tag is written right to left.
fn rtl_language(tag: &str) -> bool {
    let tag = tag.trim().to_ascii_lowercase();
    let mut parts = tag.split(['-', '_']);
    let lang = parts.next().unwrap_or("");
    // An explicit script subtag wins (az-Arab, pa-Arab, uz-Latn…).
    if let Some(script) = parts.find(|p| p.len() == 4) {
        return matches!(
            script,
            "arab" | "hebr" | "syrc" | "thaa" | "nkoo" | "adlm" | "rohg"
        );
    }
    matches!(
        lang,
        "ar" | "arc"
            | "ckb"
            | "dv"
            | "fa"
            | "he"
            | "iw"
            | "ku"
            | "ps"
            | "sd"
            | "syr"
            | "ug"
            | "ur"
            | "yi"
    )
}

#[cfg(test)]
mod tests;
