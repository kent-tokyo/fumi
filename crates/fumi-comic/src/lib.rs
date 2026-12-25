//! Comic archives for the fumi reader: CBZ (ZIP) files of page images.
//!
//! Opening an archive reads only the central directory and the first few
//! kilobytes of each image (to learn its size, for spread detection); page
//! images are handed out undecoded and, when stored uncompressed as is usual
//! for CBZ, without copying.
//!
//! Pages are ordered naturally by path (`p2` before `p10`). Reading
//! direction and per-page hints come from `ComicInfo.xml` when present.
//! Author-defined panels for guided panel view come from a fumi sidecar,
//! [`PANELS_FILE`], whose JSON the reader validates (see the reader's
//! documentation of `panelData`).

#![forbid(unsafe_code)]

mod info;

use std::borrow::Cow;
use std::fmt;

use fumi_core::image::{HEADER_BYTES, image_size};
pub use fumi_core::image::{ImageFormat, ImageSize};
use fumi_core::zip::{ZipArchive, ZipError};
pub use fumi_core::{PageProgression, Slot, Spread, WritingMode};
pub use info::{ComicInfo, InfoPage};

/// Errors from opening a comic.
#[derive(Debug)]
pub enum Error {
    Zip(ZipError),
    /// The archive contains no page images.
    NoPages,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Zip(e) => write!(f, "zip: {e}"),
            Self::NoPages => f.write_str("no images in the archive"),
        }
    }
}

impl std::error::Error for Error {}

impl From<ZipError> for Error {
    fn from(e: ZipError) -> Self {
        Self::Zip(e)
    }
}

/// One page image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// Path inside the archive.
    pub path: String,
    pub format: ImageFormat,
    /// Pixel size, or 0 × 0 when the header could not be read.
    pub width: u32,
    pub height: u32,
    /// Spread placement: [`Slot::Alone`] for landscape pages (already a
    /// two-page spread) and pages marked as double in `ComicInfo.xml`.
    pub slot: Slot,
}

impl Page {
    /// Whether the page is wider than tall.
    pub fn is_landscape(&self) -> bool {
        self.width > self.height
    }
}

/// An opened comic archive.
pub struct Comic<D> {
    archive: ZipArchive<D>,
    /// Pages in reading order.
    pub pages: Vec<Page>,
    /// Parsed `ComicInfo.xml`, or defaults.
    pub info: ComicInfo,
    /// The text of the panel sidecar ([`PANELS_FILE`]), unparsed; `None`
    /// without one or when it is not UTF-8 or larger than
    /// [`PANELS_MAX_BYTES`].
    pub panel_data: Option<String>,
}

/// File name of fumi's panel metadata sidecar: author-defined panel
/// rectangles and reading order, as JSON. It is a fumi extension, not part
/// of `ComicInfo.xml`.
pub const PANELS_FILE: &str = "fumi-panels.json";

/// Larger sidecars are ignored (about 10,000 pages of 30 panels).
pub const PANELS_MAX_BYTES: u64 = 8 * 1024 * 1024;

/// How much of a page image is read first for its size: enough for the
/// header of a PNG, GIF or WebP, or of a JPEG without large metadata.
const FIRST_BYTES: usize = 16 * 1024;

/// The most that is read in whole just to learn page sizes.
const MAX_SIZING_BYTES: u64 = 256 << 20;

/// Whether an archive path looks like a page image (and not OS metadata).
pub fn is_page_image(path: &str) -> bool {
    !path.starts_with("__MACOSX/")
        && !path.split('/').any(|c| c.starts_with('.'))
        && ImageFormat::from_name(path).is_some()
}

impl<D: AsRef<[u8]>> Comic<D> {
    /// Opens a CBZ / ZIP archive of images.
    pub fn open(data: D) -> Result<Self, Error> {
        Self::from_archive(ZipArchive::new(data)?)
    }

    /// Opens a sparse archive (see [`ZipArchive::sparse`]). Fails with
    /// [`ZipError::Missing`] naming the start of every page (for its size)
    /// and `ComicInfo.xml` until they are loaded.
    pub fn open_sparse(data: D, present: &[(u64, u64)]) -> Result<Self, Error> {
        Self::from_archive(ZipArchive::sparse(data, present)?)
    }

    fn from_archive(archive: ZipArchive<D>) -> Result<Self, Error> {
        let info = archive
            .entries()
            .iter()
            .find(|e| e.name.rsplit('/').next() == Some("ComicInfo.xml"))
            .and_then(|e| archive.read_entry(e).ok())
            .map(|b| info::parse(&String::from_utf8_lossy(&b)))
            .unwrap_or_default();
        // Like ComicInfo.xml, read up front (and so loaded first in parts).
        let panel_data = archive
            .entries()
            .iter()
            .filter(|e| !e.is_dir() && e.name.rsplit('/').next() == Some(PANELS_FILE))
            .min_by_key(|e| e.name.matches('/').count())
            .filter(|e| e.uncompressed_size <= PANELS_MAX_BYTES)
            .and_then(|e| archive.read_entry(e).ok())
            .and_then(|b| String::from_utf8(b.into_owned()).ok());

        let mut names: Vec<&str> = archive
            .entries()
            .iter()
            .filter(|e| !e.is_dir() && is_page_image(&e.name))
            .map(|e| e.name.as_str())
            .collect();
        if names.is_empty() {
            return Err(Error::NoPages);
        }
        names.sort_by(|a, b| fumi_core::natural_cmp(a, b));

        let mut doubles = vec![false; names.len()];
        for p in info.pages.iter().filter(|p| p.double) {
            if let Some(d) = doubles.get_mut(p.image) {
                *d = true;
            }
        }
        // What may be unpacked in whole to find sizes: entries can overlap,
        // so their number times their size is not bounded by the archive's.
        let mut room = MAX_SIZING_BYTES;
        let pages = names
            .iter()
            .enumerate()
            .map(|(i, &name)| {
                let entry = archive.entry(name).expect("listed entry");
                // A small prefix first: in a book read in parts every page
                // is read this far just for its size. Then the usual header
                // allowance (large metadata), then all of it.
                let mut prefix = archive.read_prefix(entry, FIRST_BYTES);
                if matches!(&prefix, Ok(b) if image_size(b).is_none() && b.len() == FIRST_BYTES) {
                    prefix = archive.read_prefix(entry, HEADER_BYTES);
                }
                let absent = matches!(prefix, Err(ZipError::Missing(_)));
                let size = prefix.ok().and_then(|b| image_size(&b)).or_else(|| {
                    // Large metadata before the frame header: read it all.
                    let len = entry.uncompressed_size;
                    (!absent && len > HEADER_BYTES as u64 && len <= room)
                        .then(|| {
                            room -= len;
                            archive.read_entry(entry).ok()
                        })
                        .flatten()
                        .and_then(|b| image_size(&b))
                });
                let (width, height) = size.map_or((0, 0), |s| (s.width, s.height));
                let format = size
                    .map(|s| s.format)
                    .or_else(|| ImageFormat::from_name(name))
                    .unwrap_or(ImageFormat::Jpeg);
                let double = doubles[i];
                let slot = if double || width > height {
                    Slot::Alone
                } else {
                    Slot::Auto
                };
                Page {
                    path: name.to_owned(),
                    format,
                    width,
                    height,
                    slot,
                }
            })
            .collect();
        let missing = archive.take_missing();
        if !missing.is_empty() {
            return Err(Error::Zip(ZipError::Missing(missing)));
        }
        Ok(Self {
            archive,
            pages,
            info,
            panel_data,
        })
    }

    /// The underlying archive, to load more of a sparse one.
    pub fn archive_mut(&mut self) -> &mut ZipArchive<D> {
        &mut self.archive
    }

    /// The underlying archive.
    pub fn archive(&self) -> &ZipArchive<D> {
        &self.archive
    }

    /// The image bytes of page `index` (borrowed when stored uncompressed).
    pub fn read_page(&self, index: usize) -> Option<Cow<'_, [u8]>> {
        self.read(&self.pages.get(index)?.path)
    }

    /// Reads any file in the archive.
    pub fn read(&self, path: &str) -> Option<Cow<'_, [u8]>> {
        self.archive.read(path).ok()
    }

    /// Title from `ComicInfo.xml` (or "Series #Number"), else the name of
    /// the single top-level folder, else empty.
    pub fn title(&self) -> String {
        if !self.info.title.is_empty() {
            return self.info.title.clone();
        }
        if !self.info.series.is_empty() {
            return match self.info.number.as_str() {
                "" => self.info.series.clone(),
                n => format!("{} #{n}", self.info.series),
            };
        }
        let mut dirs = self
            .pages
            .iter()
            .map(|p| p.path.split_once('/').map(|(d, _)| d));
        match dirs.next().flatten() {
            Some(d) if dirs.all(|x| x == Some(d)) => d.to_owned(),
            _ => String::new(),
        }
    }

    /// Reading direction: right-to-left for manga marked as such in
    /// `ComicInfo.xml`, left-to-right otherwise.
    pub fn page_progression(&self) -> PageProgression {
        if self.info.manga_rtl {
            PageProgression::Rtl
        } else {
            PageProgression::Ltr
        }
    }

    /// Two-page spreads for the given direction, with the cover alone.
    pub fn spreads(&self, progression: PageProgression) -> Vec<Spread> {
        let slots: Vec<Slot> = self.pages.iter().map(|p| p.slot).collect();
        fumi_core::pair_spreads(&slots, progression, true)
    }
}

#[cfg(test)]
mod tests;
