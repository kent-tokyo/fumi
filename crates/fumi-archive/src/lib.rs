//! RAR (`.cbr`) and 7z (`.cb7`) comic archives.
//!
//! Page images and `ComicInfo.xml` are extracted in a single pass (solid
//! archives decode front to back) and repacked as an uncompressed ZIP, which
//! [`fumi_comic::Comic`] opens like any CBZ.

use std::cell::RefCell;
use std::io::{Cursor, Write};
use std::rc::Rc;

/// An archive family this crate can repack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// RAR 1.5 to 7 (`.cbr`).
    Rar,
    /// 7z (`.cb7`).
    SevenZ,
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
            Self::Unsupported => f.write_str("not a RAR or 7z archive"),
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
    } else {
        None
    }
}

/// Whether a member is worth keeping: a page image or the comic metadata.
fn wanted(name: &str) -> bool {
    fumi_comic::is_page_image(name) || name.rsplit('/').next() == Some("ComicInfo.xml")
}

/// Archive member paths use `/`; old RAR versions stored `\`.
fn normalize(name: &str) -> String {
    name.replace('\\', "/").trim_start_matches('/').to_string()
}

/// Repacks a RAR or 7z archive as a ZIP of its pages and `ComicInfo.xml`.
pub fn to_zip(data: &[u8]) -> Result<Vec<u8>, Error> {
    let files = match detect(data).ok_or(Error::Unsupported)? {
        Kind::Rar => rar(data)?,
        Kind::SevenZ => sevenz(data)?,
    };
    if !files.iter().any(|(n, _)| fumi_comic::is_page_image(n)) {
        return Err(Error::NoPages);
    }
    zip(&files)
}

/// A `Write` that appends to a buffer shared with the caller.
struct Shared(Rc<RefCell<Vec<u8>>>);

impl Write for Shared {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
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
                m.meta.unpacked_size.min(64 << 20) as usize,
            )));
            picked.push((name, buf.clone()));
            Ok(rars::ExtractionDecision::Extract(Box::new(Shared(buf))))
        })
        .map_err(|e| Error::Archive(e.to_string()))?;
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
    reader
        .for_each_entries(|entry, r| {
            let name = normalize(entry.name());
            if entry.is_directory() || !entry.has_stream() || !wanted(&name) {
                // Solid blocks still need the bytes consumed to reach later entries.
                std::io::copy(r, &mut std::io::sink())?;
                return Ok(true);
            }
            let mut buf = Vec::with_capacity(entry.size().min(64 << 20) as usize);
            r.read_to_end(&mut buf)?;
            files.push((name, buf));
            Ok(true)
        })
        .map_err(|e| match e {
            sevenz_rust2::Error::PasswordRequired => Error::Encrypted,
            e => Error::Archive(e.to_string()),
        })?;
    Ok(files)
}

/// Writes an uncompressed ZIP (CRCs are left zero: the reader does not check them).
fn zip(files: &[(String, Vec<u8>)]) -> Result<Vec<u8>, Error> {
    let total: usize = files.iter().map(|(n, d)| 2 * n.len() + d.len() + 76).sum();
    if total > u32::MAX as usize || files.len() > u16::MAX as usize {
        return Err(Error::TooLarge);
    }
    let mut out = Vec::with_capacity(total + 22);
    let mut central = Vec::new();
    for (name, data) in files {
        let offset = out.len() as u32;
        let size = (data.len() as u32).to_le_bytes();
        let fields = |h: &mut Vec<u8>| {
            h.extend_from_slice(&20u16.to_le_bytes()); // version needed
            h.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 names
            h.extend_from_slice(&[0; 2]); // stored
            h.extend_from_slice(&[0; 8]); // time, date, crc
            h.extend_from_slice(&size);
            h.extend_from_slice(&size);
            h.extend_from_slice(&(name.len() as u16).to_le_bytes());
            h.extend_from_slice(&[0; 2]); // extra
        };
        out.extend_from_slice(b"PK\x03\x04");
        fields(&mut out);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);
        central.extend_from_slice(b"PK\x01\x02");
        central.extend_from_slice(&20u16.to_le_bytes()); // made by
        fields(&mut central);
        central.extend_from_slice(&[0; 10]); // comment, disk, attrs
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let cd_offset = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(b"PK\x05\x06");
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&[0; 2]);
    Ok(out)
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
    }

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
            ("neko/p2.png", png(300, 450)),
        ] {
            let entry = sevenz_rust2::ArchiveEntry::new_file(name);
            w.push_archive_entry(entry, Some(data.as_slice())).unwrap();
        }
        let data = w.finish().unwrap().into_inner();
        assert_eq!(detect(&data), Some(Kind::SevenZ));
        check(&to_zip(&data).unwrap());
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
