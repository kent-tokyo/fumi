//! Telling what format a file is in.

use fumi_core::zip::ZipArchive;
use wasm_bindgen::prelude::*;

/// Guesses the format of a file from its first bytes and contents:
/// `"epub"`, `"fb2"`, `"fb2-zip"` (a ZIP containing a `.fb2`), `"aozora-zip"`
/// (a ZIP containing a `.txt`), `"html-zip"` (a ZIP containing an HTML
/// book: Project Gutenberg `-h.zip`, calibre HTMLZ), `"comic"` (a ZIP of
/// images), `"docx"`, `"odt"`, `"zip"` (any other ZIP), `"pdf"`, `"cbr"`,
/// `"cb7"`, `"mobi"` (MOBI, AZW, AZW3), `"palmdoc"` (PalmDOC or zTXT text),
/// `"chm"`, `"umd"`, `"tcr"`, `"rtf"`, `"html"` or `"text"`.
#[wasm_bindgen]
pub fn detect(bytes: &[u8]) -> String {
    // "%PDF-" may follow a little junk (allowed in the first 1 KiB).
    if bytes[..bytes.len().min(1024)]
        .windows(5)
        .any(|w| w == b"%PDF-")
    {
        return "pdf".into();
    }
    // RAR and 7z comics: repacked by the separate archive module.
    if bytes.starts_with(b"Rar!\x1a\x07") || bytes.starts_with(b"RE~^") {
        return "cbr".into();
    }
    if bytes.starts_with(b"7z\xbc\xaf\x27\x1c") {
        return "cb7".into();
    }
    // PalmDB type of Mobipocket and Kindle books. Plain PalmDOC books say
    // TEXtREAd too, without a MOBI header in record 0.
    match bytes.get(60..68) {
        Some(b"BOOKMOBI") => return "mobi".into(),
        Some(b"TEXtREAd") => {
            let record0 = bytes
                .get(78..82)
                .map(|o| u32::from_be_bytes([o[0], o[1], o[2], o[3]]) as usize);
            let mobi = record0.and_then(|r| bytes.get(r + 16..r + 20)) == Some(b"MOBI");
            return if mobi { "mobi" } else { "palmdoc" }.into();
        }
        Some(b"zTXTGPlm") => return "palmdoc".into(),
        _ => {}
    }
    // Older formats, converted by the separate legacy module.
    if bytes.starts_with(b"ITSF") {
        return "chm".into();
    }
    if bytes.starts_with(&[0x89, 0x9B, 0x9A, 0xDE]) {
        return "umd".into();
    }
    if bytes.starts_with(b"!!8-Bit!!") {
        return "tcr".into();
    }
    if !bytes.starts_with(b"PK\x03\x04") {
        // A ZIP after other bytes (a stray header, a self-extractor stub, a
        // download wrapper): the central directory at the end still names
        // its entries, and its offsets are corrected for the prefix.
        if let Ok(zip) = ZipArchive::new(bytes) {
            let kind = classify(&zip);
            if kind != "zip" {
                return kind.into();
            }
        }
        return if fumi_fb2::is_fb2(bytes) {
            "fb2"
        } else if bytes.starts_with(b"{\\rtf") {
            "rtf"
        } else if is_html(bytes) {
            "html"
        } else {
            "text"
        }
        .into();
    }
    let Ok(zip) = ZipArchive::new(bytes) else {
        return "zip".into();
    };
    classify(&zip).into()
}

/// What a ZIP holds, from its entry names.
pub(crate) fn classify<D: AsRef<[u8]>>(zip: &ZipArchive<D>) -> &'static str {
    if zip.entry("META-INF/container.xml").is_some() {
        "epub"
    } else if zip.entry("word/document.xml").is_some() {
        "docx"
    } else if zip
        .read("mimetype")
        .is_ok_and(|m| m.starts_with(b"application/vnd.oasis.opendocument.text"))
    {
        "odt"
    } else if zip
        .entries()
        .iter()
        .any(|e| e.name.to_ascii_lowercase().ends_with(".fb2"))
    {
        "fb2-zip"
    } else if zip
        .entries()
        .iter()
        .any(|e| e.name.to_ascii_lowercase().ends_with(".txt"))
    {
        "aozora-zip"
    } else if zip.entries().iter().any(|e| {
        let n = e.name.to_ascii_lowercase();
        n.ends_with(".html") || n.ends_with(".htm") || n.ends_with(".xhtml")
    }) {
        "html-zip"
    } else if zip
        .entries()
        .iter()
        .any(|e| fumi_comic::is_page_image(&e.name))
    {
        "comic"
    } else {
        "zip"
    }
}

/// Whether a file starts like an HTML document.
fn is_html(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(1024)];
    let head = head.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(head);
    let start = head
        .iter()
        .position(|c| !c.is_ascii_whitespace())
        .unwrap_or(head.len());
    let lower = head[start..].to_ascii_lowercase();
    lower.starts_with(b"<!doctype html")
        || lower.starts_with(b"<html")
        || (lower.starts_with(b"<?xml") && lower.windows(5).any(|w| w == b"<html"))
}
