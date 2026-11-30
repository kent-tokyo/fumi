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

mod nav;
mod opf;
mod path;
pub mod smil;
pub mod text;
mod xml;

use std::borrow::Cow;
use std::fmt;

use fumi_core::PageProgression;
use fumi_core::zip::{ZipArchive, ZipError};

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
        let missing = archive.take_missing();
        if !missing.is_empty() {
            return Err(Error::Zip(ZipError::Missing(missing)));
        }

        Ok(Self { archive, package })
    }

    /// The underlying archive.
    pub fn archive(&self) -> &ZipArchive<D> {
        &self.archive
    }

    /// The underlying archive, to load more of a sparse one.
    pub fn archive_mut(&mut self) -> &mut ZipArchive<D> {
        &mut self.archive
    }

    /// Reads a resource by its full path inside the container.
    pub fn read(&self, path: &str) -> Result<Cow<'_, [u8]>, Error> {
        Ok(self.archive.read(path)?)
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
    /// for books whose primary writing mode is `vertical-rl`, else
    /// left-to-right.
    pub fn page_progression(&self) -> PageProgression {
        if let Some(p) = self.package.page_progression {
            return p;
        }
        let m = &self.package.metadata;
        let vertical = m
            .primary_writing_mode
            .as_deref()
            .is_some_and(|w| w.starts_with("vertical"));
        if vertical && m.language.starts_with("ja") {
            PageProgression::Rtl
        } else {
            PageProgression::Ltr
        }
    }
}

#[cfg(test)]
mod tests;
