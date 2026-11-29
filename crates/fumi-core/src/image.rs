//! Image dimensions from file headers, without decoding pixels.
//!
//! Comic readers need every page's aspect ratio up front (to detect
//! two-page spreads), and decoding hundreds of images just for their size
//! would be wasteful. These parsers read only the first few kilobytes.

/// Image container formats recognised by [`image_size`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageFormat {
    Jpeg,
    Png,
    Gif,
    WebP,
    Avif,
    Bmp,
}

impl ImageFormat {
    /// The MIME type.
    pub const fn media_type(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
            Self::Gif => "image/gif",
            Self::WebP => "image/webp",
            Self::Avif => "image/avif",
            Self::Bmp => "image/bmp",
        }
    }

    /// Guesses the format from a file name's extension.
    pub fn from_name(name: &str) -> Option<Self> {
        let ext = name.rsplit_once('.')?.1;
        Some(match ext.to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" | "jpe" | "jfif" => Self::Jpeg,
            "png" => Self::Png,
            "gif" => Self::Gif,
            "webp" => Self::WebP,
            "avif" => Self::Avif,
            "bmp" => Self::Bmp,
            _ => return None,
        })
    }
}

/// Size and format of an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageSize {
    pub format: ImageFormat,
    pub width: u32,
    pub height: u32,
}

/// How many leading bytes [`image_size`] usually needs. JPEG files with
/// large EXIF blocks may need more; callers can retry with the whole file.
pub const HEADER_BYTES: usize = 64 * 1024;

/// Reads the pixel size of a JPEG, PNG, GIF, WebP, AVIF or BMP image from
/// its leading bytes. Returns `None` for other formats or truncated input.
pub fn image_size(b: &[u8]) -> Option<ImageSize> {
    let (format, (width, height)) = if b.starts_with(b"\xFF\xD8") {
        (ImageFormat::Jpeg, jpeg(b)?)
    } else if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        (ImageFormat::Png, (be32(b, 16)?, be32(b, 20)?))
    } else if b.starts_with(b"GIF8") {
        (
            ImageFormat::Gif,
            (u32::from(le16(b, 6)?), u32::from(le16(b, 8)?)),
        )
    } else if b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP") {
        (ImageFormat::WebP, webp(b)?)
    } else if b.get(4..8) == Some(b"ftyp") && matches!(b.get(8..12), Some(b"avif" | b"avis")) {
        (ImageFormat::Avif, avif(b)?)
    } else if b.starts_with(b"BM") {
        let w = i32::from_le_bytes(b.get(18..22)?.try_into().ok()?);
        let h = i32::from_le_bytes(b.get(22..26)?.try_into().ok()?);
        (ImageFormat::Bmp, (w.unsigned_abs(), h.unsigned_abs()))
    } else {
        return None;
    };
    (width > 0 && height > 0).then_some(ImageSize {
        format,
        width,
        height,
    })
}

fn jpeg(b: &[u8]) -> Option<(u32, u32)> {
    let mut p = 2;
    loop {
        // Skip fill bytes before a marker.
        while *b.get(p)? == 0xFF && *b.get(p + 1)? == 0xFF {
            p += 1;
        }
        if *b.get(p)? != 0xFF {
            return None;
        }
        let marker = *b.get(p + 1)?;
        p += 2;
        match marker {
            // Standalone markers without a length.
            0x01 | 0xD0..=0xD7 => continue,
            0xD9 | 0xDA => return None,
            _ => {}
        }
        let len = usize::from(be16(b, p)?);
        // Start of frame (baseline, progressive, lossless…), not DHT/JPG/DAC.
        if matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
            let h = u32::from(be16(b, p + 3)?);
            let w = u32::from(be16(b, p + 5)?);
            return Some((w, h));
        }
        p += len;
    }
}

fn webp(b: &[u8]) -> Option<(u32, u32)> {
    match b.get(12..16)? {
        b"VP8 " => {
            // Frame tag (3 bytes) and start code (3 bytes), then 14-bit sizes.
            Some((
                u32::from(le16(b, 26)? & 0x3FFF),
                u32::from(le16(b, 28)? & 0x3FFF),
            ))
        }
        b"VP8L" => {
            let v = u32::from_le_bytes(b.get(21..25)?.try_into().ok()?);
            Some(((v & 0x3FFF) + 1, ((v >> 14) & 0x3FFF) + 1))
        }
        b"VP8X" => Some((le24(b, 24)? + 1, le24(b, 27)? + 1)),
        _ => None,
    }
}

/// Finds the first `ispe` (image spatial extent) box inside `meta`/`iprp`.
fn avif(b: &[u8]) -> Option<(u32, u32)> {
    fn boxes(b: &[u8], depth: u8) -> Option<(u32, u32)> {
        let mut p = 0;
        while p + 8 <= b.len() {
            let size = be32(b, p)? as usize;
            let kind = b.get(p + 4..p + 8)?;
            let (head, size) = match size {
                1 => (
                    16,
                    usize::try_from(u64::from_be_bytes(b.get(p + 8..p + 16)?.try_into().ok()?))
                        .ok()?,
                ),
                0 => (8, b.len() - p),
                s => (8, s),
            };
            if size < head {
                return None;
            }
            let body = b.get(p + head..(p + size).min(b.len()))?;
            match kind {
                b"ispe" => return Some((be32(body, 4)?, be32(body, 8)?)),
                // `meta` is a full box: skip version and flags.
                b"meta" if depth < 4 => {
                    if let Some(r) = boxes(body.get(4..)?, depth + 1) {
                        return Some(r);
                    }
                }
                b"iprp" | b"ipco" if depth < 4 => {
                    if let Some(r) = boxes(body, depth + 1) {
                        return Some(r);
                    }
                }
                _ => {}
            }
            p += size;
        }
        None
    }
    boxes(b, 0)
}

fn be16(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(b.get(at..at + 2)?.try_into().ok()?))
}
fn be32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}
fn le16(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}
fn le24(b: &[u8], at: usize) -> Option<u32> {
    let s = b.get(at..at + 3)?;
    Some(u32::from(s[0]) | u32::from(s[1]) << 8 | u32::from(s[2]) << 16)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(b: &[u8]) -> Option<(ImageFormat, u32, u32)> {
        image_size(b).map(|s| (s.format, s.width, s.height))
    }

    #[test]
    fn png() {
        let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        b.extend(1200u32.to_be_bytes());
        b.extend(800u32.to_be_bytes());
        assert_eq!(size(&b), Some((ImageFormat::Png, 1200, 800)));
    }

    #[test]
    fn jpeg_skips_app_segments() {
        let mut b = vec![0xFF, 0xD8];
        // APP1 (EXIF) with 6 bytes of payload.
        b.extend([0xFF, 0xE1, 0, 8, 1, 2, 3, 4, 5, 6]);
        // DHT must not be mistaken for a frame header.
        b.extend([0xFF, 0xC4, 0, 4, 0, 0]);
        // SOF2 (progressive): length, precision, height 1600, width 1100.
        b.extend([0xFF, 0xC2, 0, 11, 8, 0x06, 0x40, 0x04, 0x4C, 3, 0, 0, 0, 0]);
        assert_eq!(size(&b), Some((ImageFormat::Jpeg, 1100, 1600)));
        assert_eq!(size(&b[..12]), None);
    }

    #[test]
    fn gif_bmp() {
        let mut g = b"GIF89a".to_vec();
        g.extend(640u16.to_le_bytes());
        g.extend(480u16.to_le_bytes());
        assert_eq!(size(&g), Some((ImageFormat::Gif, 640, 480)));

        let mut m = b"BM".to_vec();
        m.resize(18, 0);
        m.extend(300i32.to_le_bytes());
        m.extend((-200i32).to_le_bytes()); // top-down
        assert_eq!(size(&m), Some((ImageFormat::Bmp, 300, 200)));
    }

    #[test]
    fn webp_variants() {
        let mut lossy = b"RIFF\0\0\0\0WEBPVP8 \0\0\0\0".to_vec();
        lossy.extend([0, 0, 0, 0x9D, 0x01, 0x2A]);
        lossy.extend(1024u16.to_le_bytes());
        lossy.extend(768u16.to_le_bytes());
        assert_eq!(size(&lossy), Some((ImageFormat::WebP, 1024, 768)));

        let mut ext = b"RIFF\0\0\0\0WEBPVP8X\0\0\0\0".to_vec();
        ext.extend([0, 0, 0, 0]);
        ext.extend(&(999u32).to_le_bytes()[..3]);
        ext.extend(&(1499u32).to_le_bytes()[..3]);
        assert_eq!(size(&ext), Some((ImageFormat::WebP, 1000, 1500)));

        let mut lossless = b"RIFF\0\0\0\0WEBPVP8L\0\0\0\0\x2F".to_vec();
        let v: u32 = (100 - 1) | ((50 - 1) << 14);
        lossless.extend(v.to_le_bytes());
        assert_eq!(size(&lossless), Some((ImageFormat::WebP, 100, 50)));
    }

    #[test]
    fn avif_ispe() {
        let mut ispe = 20u32.to_be_bytes().to_vec();
        ispe.extend(b"ispe\0\0\0\0");
        ispe.extend(2000u32.to_be_bytes());
        ispe.extend(3000u32.to_be_bytes());
        let wrap = |kind: &[u8], body: &[u8], full: bool| {
            let mut v = ((8 + body.len() + if full { 4 } else { 0 }) as u32)
                .to_be_bytes()
                .to_vec();
            v.extend(kind);
            if full {
                v.extend([0, 0, 0, 0]);
            }
            v.extend(body);
            v
        };
        let ipco = wrap(b"ipco", &ispe, false);
        let iprp = wrap(b"iprp", &ipco, false);
        let meta = wrap(b"meta", &iprp, true);
        let mut b = wrap(b"ftyp", b"avif\0\0\0\0", false);
        b.extend(meta);
        assert_eq!(size(&b), Some((ImageFormat::Avif, 2000, 3000)));
    }

    #[test]
    fn unknown() {
        assert_eq!(size(b"hello"), None);
        assert_eq!(ImageFormat::from_name("p/001.JPG"), Some(ImageFormat::Jpeg));
        assert_eq!(ImageFormat::from_name("notes.txt"), None);
    }
}
