//! RAR (`.cbr`), 7z (`.cb7`), tar (`.cbt`) and LZH comic archives.
//!
//! Page images, `ComicInfo.xml` and the panel sidecar are extracted in a single pass (solid
//! archives decode front to back) and repacked as an uncompressed ZIP, which
//! [`fumi_comic::Comic`] opens like any CBZ.

mod tar;

use std::cell::{Cell, RefCell};
use std::io::{Cursor, Read, Write};
use std::rc::Rc;

/// An archive family this crate can repack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// RAR 1.5 to 7 (`.cbr`).
    Rar,
    /// 7z (`.cb7`).
    SevenZ,
    /// tar (`.cbt`).
    Tar,
    /// LZH / LHA (`.lzh`), common for Japanese comics.
    Lzh,
}

/// Errors while repacking.
#[derive(Debug)]
pub enum Error {
    /// Neither a RAR nor a 7z archive.
    Unsupported,
    /// The archive is password protected.
    Encrypted,
    /// No page images were found.
    NoPages,
    /// The pages do not fit in a 4 GiB ZIP.
    TooLarge,
    /// The archive could not be read.
    Archive(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unsupported => f.write_str("not a RAR, 7z, tar or LZH archive"),
            Self::Encrypted => f.write_str("the archive is password protected"),
            Self::NoPages => f.write_str("no page images in the archive"),
            Self::TooLarge => f.write_str("the archive is too large"),
            Self::Archive(e) => write!(f, "unreadable archive: {e}"),
        }
    }
}

impl std::error::Error for Error {}

/// Identifies an archive from its leading bytes.
pub fn detect(data: &[u8]) -> Option<Kind> {
    if data.starts_with(b"Rar!\x1a\x07") || data.starts_with(b"RE~^") {
        Some(Kind::Rar)
    } else if data.starts_with(b"7z\xbc\xaf\x27\x1c") {
        Some(Kind::SevenZ)
    } else if tar::is_tar(data) {
        Some(Kind::Tar)
    } else if is_lzh(data) {
        Some(Kind::Lzh)
    } else {
        None
    }
}

/// An LHA header names its method (`-lh5-`) at offset 2.
fn is_lzh(data: &[u8]) -> bool {
    matches!(data.get(2..7), Some([b'-', b'l', b'h' | b'z', _, b'-']))
}

/// Whether a member is worth keeping: a page image or the comic metadata.
fn wanted(name: &str) -> bool {
    fumi_comic::is_page_image(name)
        || matches!(
            name.rsplit('/').next(),
            Some("ComicInfo.xml" | fumi_comic::PANELS_FILE)
        )
}

/// Archive member paths use `/`; old RAR versions stored `\`.
fn normalize(name: &str) -> String {
    name.replace('\\', "/").trim_start_matches('/').to_string()
}

/// Repacks a RAR or 7z archive as a ZIP of its pages, `ComicInfo.xml` and
/// `fumi-panels.json`.
pub fn to_zip(data: &[u8]) -> Result<Vec<u8>, Error> {
    let files = match detect(data).ok_or(Error::Unsupported)? {
        Kind::Rar => rar(data)?,
        Kind::SevenZ => sevenz(data)?,
        Kind::Tar => tar_files(data),
        Kind::Lzh => lzh(data)?,
    };
    if !files.iter().any(|(n, _)| fumi_comic::is_page_image(n)) {
        return Err(Error::NoPages);
    }
    zip(&files)
}

/// The most the files kept from one archive may unpack to.
const MAX_TOTAL: usize = 1 << 30;

/// A `Write` that appends to a buffer shared with the caller, up to the room
/// left in a total shared by all of them.
struct Shared(Rc<RefCell<Vec<u8>>>, Rc<Cell<Option<usize>>>);

impl Write for Shared {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        // `None` once the total has been exceeded.
        let left = self.1.get().and_then(|room| room.checked_sub(buf.len()));
        self.1.set(left);
        if left.is_none() {
            return Err(std::io::Error::other("the archive is too large"));
        }
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn rar(data: &[u8]) -> Result<Vec<(String, Vec<u8>)>, Error> {
    let archive = rars::ArchiveReader::read(data).map_err(|e| Error::Archive(e.to_string()))?;
    let mut picked: Vec<(String, Rc<RefCell<Vec<u8>>>)> = Vec::new();
    let mut encrypted = false;
    let room = Rc::new(Cell::new(Some(MAX_TOTAL)));
    archive
        .extract_with_control(rars::ArchiveReadOptions::new(), |m| {
            let name = m
                .decoded_name(Some(rars::filename::LegacyNameEncoding::Utf8))
                .map(|n| normalize(&String::from_utf8_lossy(&n)))
                .unwrap_or_else(|_| normalize(&m.meta.name_lossy()));
            if m.meta.is_directory || m.meta.is_redirection || !wanted(&name) {
                return Ok(rars::ExtractionDecision::Skip);
            }
            if m.meta.is_encrypted {
                encrypted = true;
                return Ok(rars::ExtractionDecision::Stop);
            }
            let buf = Rc::new(RefCell::new(Vec::with_capacity(
                m.meta.unpacked_size.min(1 << 20) as usize,
            )));
            picked.push((name, buf.clone()));
            Ok(rars::ExtractionDecision::Extract(Box::new(Shared(
                buf,
                room.clone(),
            ))))
        })
        .map_err(|e| match room.get() {
            None => Error::TooLarge,
            Some(_) => Error::Archive(e.to_string()),
        })?;
    if encrypted {
        return Err(Error::Encrypted);
    }
    Ok(picked
        .into_iter()
        .map(|(n, b)| {
            (
                n,
                Rc::try_unwrap(b).map_or_else(|b| b.borrow().clone(), RefCell::into_inner),
            )
        })
        .collect())
}

fn sevenz(data: &[u8]) -> Result<Vec<(String, Vec<u8>)>, Error> {
    let mut reader =
        sevenz_rust2::ArchiveReader::new(Cursor::new(data), sevenz_rust2::Password::empty())
            .map_err(|e| match e {
                sevenz_rust2::Error::PasswordRequired => Error::Encrypted,
                e => Error::Archive(e.to_string()),
            })?;
    let mut files = Vec::new();
    let mut room = MAX_TOTAL;
    let mut too_large = false;
    let mut skip_room = 4 * MAX_TOTAL as u64;
    reader
        .for_each_entries(|entry, r| {
            let name = normalize(entry.name());
            if entry.is_directory() || !entry.has_stream() || !wanted(&name) {
                // Solid blocks still need the bytes consumed to reach later entries.
                let skipped = std::io::copy(
                    &mut Read::take(&mut *r, skip_room + 1),
                    &mut std::io::sink(),
                )?;
                let Some(left) = skip_room.checked_sub(skipped) else {
                    too_large = true;
                    return Ok(false);
                };
                skip_room = left;
                return Ok(true);
            }
            let mut buf = Vec::with_capacity(entry.size().min(1 << 20) as usize);
            Read::take(&mut *r, room as u64 + 1).read_to_end(&mut buf)?;
            let Some(left) = room.checked_sub(buf.len()) else {
                too_large = true;
                return Ok(false);
            };
            room = left;
            files.push((name, buf));
            Ok(true)
        })
        .map_err(|e| match e {
            sevenz_rust2::Error::PasswordRequired => Error::Encrypted,
            e => Error::Archive(e.to_string()),
        })?;
    if too_large {
        return Err(Error::TooLarge);
    }
    Ok(files)
}

fn tar_files(data: &[u8]) -> Vec<(String, Vec<u8>)> {
    // Members are stored as they are: the total is at most the file's size.
    tar::members(data)
        .map(|(n, b)| (normalize(&n), b))
        .filter(|(n, _)| wanted(n))
        .map(|(n, b)| (n, b.to_vec()))
        .collect()
}

fn lzh(data: &[u8]) -> Result<Vec<(String, Vec<u8>)>, Error> {
    let unreadable = |e: String| Error::Archive(e);
    let mut reader =
        delharc::LhaDecodeReader::new(Cursor::new(data)).map_err(|e| unreadable(e.to_string()))?;
    let mut files = Vec::new();
    let mut room = MAX_TOTAL;
    loop {
        let header = reader.header();
        // Japanese archives store names in Shift_JIS; page order and the
        // image type only need the ASCII parts, which survive.
        let name = normalize(&header.parse_pathname().to_string_lossy());
        if !header.is_directory() && wanted(&name) {
            if !reader.is_decoder_supported() {
                return Err(unreadable("unsupported compression".into()));
            }
            let mut buf = Vec::new();
            Read::take(&mut reader, room as u64 + 1)
                .read_to_end(&mut buf)
                .map_err(|e| unreadable(e.to_string()))?;
            room = room.checked_sub(buf.len()).ok_or(Error::TooLarge)?;
            reader.crc_check().map_err(|e| unreadable(e.to_string()))?;
            files.push((name, buf));
        }
        if !reader.next_file().map_err(|e| unreadable(e.to_string()))? {
            return Ok(files);
        }
    }
}

fn zip(files: &[(String, Vec<u8>)]) -> Result<Vec<u8>, Error> {
    fumi_core::zip::write_stored(files).ok_or(Error::TooLarge)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fumi_comic::Comic;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut p = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        p.extend(w.to_be_bytes());
        p.extend(h.to_be_bytes());
        p.extend([0u8; 64]);
        p
    }

    const INFO: &[u8] =
        b"<ComicInfo><Series>Neko</Series><Manga>YesAndRightToLeft</Manga></ComicInfo>";

    fn check(zip: &[u8]) {
        let comic = Comic::open(zip.to_vec()).unwrap();
        let names: Vec<_> = comic.pages.iter().map(|p| p.path.as_str()).collect();
        assert_eq!(names, ["neko/p2.png", "neko/p10.png"]);
        assert_eq!((comic.pages[0].width, comic.pages[1].width), (300, 600));
        assert_eq!(comic.info.series, "Neko");
        assert_eq!(comic.panel_data.as_deref(), Some(PANELS));
    }

    const PANELS: &str = r#"{"fumiPanels":1,"pages":[]}"#;

    #[test]
    fn rar_family() {
        for (version, store) in [
            (rars::ArchiveVersion::Rar50, false),
            (rars::ArchiveVersion::Rar50, true),
            (rars::ArchiveVersion::Rar29, false),
        ] {
            let mut b = rars::Builder::new(version).store(store);
            b.add_bytes(b"ComicInfo.xml".to_vec(), INFO.to_vec(), None, None)
                .unwrap();
            b.add_directory(b"neko".to_vec(), None, None).unwrap();
            b.add_bytes(
                b"neko/fumi-panels.json".to_vec(),
                PANELS.as_bytes().to_vec(),
                None,
                None,
            )
            .unwrap();
            b.add_bytes(b"neko/p10.png".to_vec(), png(600, 450), None, None)
                .unwrap();
            b.add_bytes(b"neko/notes.txt".to_vec(), b"skip".to_vec(), None, None)
                .unwrap();
            b.add_bytes(b"neko/p2.png".to_vec(), png(300, 450), None, None)
                .unwrap();
            let data = b.to_bytes().unwrap();
            assert_eq!(detect(&data), Some(Kind::Rar));
            check(&to_zip(&data).unwrap());
        }
    }

    #[test]
    fn sevenz_archive() {
        let mut w = sevenz_rust2::ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
        for (name, data) in [
            ("ComicInfo.xml", INFO.to_vec()),
            ("neko/p10.png", png(600, 450)),
            ("neko/notes.txt", b"skip".to_vec()),
            ("neko/fumi-panels.json", PANELS.as_bytes().to_vec()),
            ("neko/p2.png", png(300, 450)),
        ] {
            let entry = sevenz_rust2::ArchiveEntry::new_file(name);
            w.push_archive_entry(entry, Some(data.as_slice())).unwrap();
        }
        let data = w.finish().unwrap().into_inner();
        assert_eq!(detect(&data), Some(Kind::SevenZ));
        check(&to_zip(&data).unwrap());
    }

    /// A ustar entry, after a GNU long-name record when `long`.
    fn tar_entry(name: &str, data: &[u8], kind: u8) -> Vec<u8> {
        let mut h = vec![0u8; 512];
        h[..name.len().min(100)].copy_from_slice(&name.as_bytes()[..name.len().min(100)]);
        h[124..135].copy_from_slice(format!("{:011o}", data.len()).as_bytes());
        h[156] = kind;
        h[257..262].copy_from_slice(b"ustar");
        h.extend_from_slice(data);
        h.resize(512 + data.len().next_multiple_of(512), 0);
        h
    }

    #[test]
    fn tar_archive() {
        let mut data = tar_entry("ComicInfo.xml", INFO, b'0');
        data.extend(tar_entry("././@LongLink", b"neko/p10.png\0", b'L'));
        data.extend(tar_entry("truncated", &png(600, 450), b'0'));
        data.extend(tar_entry("neko/fumi-panels.json", PANELS.as_bytes(), b'0'));
        data.extend(tar_entry("neko/p2.png", &png(300, 450), b'0'));
        data.extend([0u8; 1024]);
        assert_eq!(detect(&data), Some(Kind::Tar));
        check(&to_zip(&data).unwrap());
        for end in (0..data.len()).step_by(100) {
            let _ = to_zip(&data[..end]);
        }
    }

    #[test]
    fn rejects_other_input() {
        assert!(matches!(to_zip(b"PK\x03\x04"), Err(Error::Unsupported)));
        let mut b = rars::Builder::new(rars::ArchiveVersion::Rar50);
        b.add_bytes(b"a.txt".to_vec(), b"text".to_vec(), None, None)
            .unwrap();
        assert!(matches!(
            to_zip(&b.to_bytes().unwrap()),
            Err(Error::NoPages)
        ));
    }
}
