//! UMD, a Chinese mobile e-book format: UTF-16LE text in zlib blocks, with
//! a chapter list and an optional cover.
//!
//! The file is a run of `#` chunks (id, flag, length, data) and `$` blocks
//! (check, length, data). A chunk that announces a block ends with that
//! block's check; the other blocks hold the text.

use std::collections::HashMap;

use fumi_text::{PlainBook, escape, guess_language};
use miniz_oxide::inflate::TINFLStatus;

use crate::{Error, MAX_BYTES, le16, le32, utf16le};

const MAGIC: [u8; 4] = [0x89, 0x9B, 0x9A, 0xDE];

/// Whether a file is UMD.
#[must_use]
pub fn is_umd(bytes: &[u8]) -> bool {
    bytes.starts_with(&MAGIC)
}

#[derive(Default)]
struct Umd<'a> {
    title: String,
    author: String,
    /// Chapter start offsets, in bytes of the UTF-16LE text.
    offsets: Vec<usize>,
    titles: Vec<String>,
    /// Text blocks in file order, with their checks.
    blocks: Vec<(u32, &'a [u8])>,
    /// The order of the text blocks, by check.
    order: Vec<u32>,
    cover: Option<&'a [u8]>,
}

fn parse(bytes: &[u8]) -> Result<Umd<'_>, Error> {
    if !is_umd(bytes) {
        return Err(Error::NotThisFormat);
    }
    let mut u = Umd::default();
    // Blocks announced by a chunk: check → chunk id.
    let mut announced: HashMap<u32, u16> = HashMap::new();
    let mut at = 4;
    while at < bytes.len() {
        match bytes[at] {
            b'#' => {
                let id = le16(bytes, at + 1).ok_or(Error::Malformed("UMD chunk"))?;
                let len = usize::from(*bytes.get(at + 4).ok_or(Error::Malformed("UMD chunk"))?);
                if len < 5 {
                    return Err(Error::Malformed("UMD chunk length"));
                }
                let data = bytes
                    .get(at + 5..at + len)
                    .ok_or(Error::Malformed("UMD chunk"))?;
                match id {
                    0x01 if data.first() == Some(&2) => {
                        return Err(Error::Malformed("picture UMD books are not supported"));
                    }
                    0x02 => u.title = utf16le(data),
                    0x03 => u.author = utf16le(data),
                    0x81..=0x87 if data.len() >= 4 => {
                        announced
                            .entry(le32(data, data.len() - 4).unwrap_or(0))
                            .or_insert(id);
                    }
                    0x0C => break,
                    _ => {}
                }
                at += len;
            }
            b'$' => {
                let check = le32(bytes, at + 1).ok_or(Error::Malformed("UMD block"))?;
                let len = le32(bytes, at + 5).ok_or(Error::Malformed("UMD block"))? as usize;
                if len < 9 {
                    return Err(Error::Malformed("UMD block length"));
                }
                let data = bytes
                    .get(at + 9..at + len)
                    .ok_or(Error::Malformed("UMD block"))?;
                match announced.get(&check).copied() {
                    Some(0x81) => {
                        u.order = data
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .map(|&c| u32::from_le_bytes(c))
                            .collect();
                    }
                    Some(0x82) => u.cover = Some(data),
                    Some(0x83) => {
                        u.offsets = data
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .map(|&c| u32::from_le_bytes(c) as usize)
                            .collect();
                    }
                    Some(0x84) => {
                        let mut i = 0;
                        while let Some(&n) = data.get(i) {
                            let n = usize::from(n);
                            u.titles
                                .push(utf16le(data.get(i + 1..i + 1 + n).unwrap_or(&[])));
                            i += 1 + n;
                        }
                    }
                    Some(_) => {}
                    None => u.blocks.push((check, data)),
                }
                at += len;
            }
            _ => return Err(Error::Malformed("UMD structure")),
        }
    }
    Ok(u)
}

impl Umd<'_> {
    /// The whole text, UTF-16LE.
    fn text(&self) -> Result<Vec<u8>, Error> {
        let mut blocks: Vec<&[u8]> = Vec::with_capacity(self.blocks.len());
        if self.order.is_empty() {
            blocks.extend(self.blocks.iter().map(|b| b.1));
        } else {
            let mut by_check = HashMap::with_capacity(self.blocks.len());
            for &(check, b) in &self.blocks {
                by_check.entry(check).or_insert(b);
            }
            blocks.extend(self.order.iter().filter_map(|c| by_check.get(c).copied()));
        }
        let mut out = Vec::new();
        for b in blocks {
            let left = MAX_BYTES - out.len();
            match miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(b, left) {
                Ok(d) => out.extend(d),
                Err(e) if e.status == TINFLStatus::HasMoreOutput => {
                    return Err(Error::Malformed("the text is too large"));
                }
                Err(e) if !e.output.is_empty() => out.extend(e.output),
                Err(_) => return Err(Error::Malformed("UMD text block")),
            }
        }
        Ok(out)
    }
}

fn paragraphs(out: &mut String, text: &str) {
    for line in text.lines() {
        let line = line.trim_matches(|c: char| c.is_whitespace() || c == '\u{3000}');
        if !line.is_empty() {
            out.push_str("<p>");
            escape(out, line);
            out.push_str("</p>\n");
        }
    }
}

/// Converts a UMD text book to an EPUB 3.
pub fn umd_to_epub(bytes: &[u8]) -> Result<Vec<u8>, Error> {
    let u = parse(bytes)?;
    let raw = u.text()?;
    let text = |a: usize, b: usize| -> String {
        let a = a.min(raw.len()) & !1;
        let b = b.min(raw.len()).max(a);
        utf16le(&raw[a..b]).replace(['\u{2029}', '\r'], "\n")
    };
    let all = text(0, raw.len());
    let language = guess_language(&all).to_string();
    let mut book = PlainBook {
        title: if u.title.trim().is_empty() {
            u.titles.first().cloned().unwrap_or_default()
        } else {
            u.title.trim().to_string()
        },
        author: u.author.trim().to_string(),
        language,
        sections: Vec::new(),
        toc: Vec::new(),
    };
    let mut starts = u.offsets.clone();
    // Chapters follow each other; one that points back would copy text.
    let mut last = 0;
    for start in &mut starts {
        last = last.max(*start);
        *start = last;
    }
    starts.dedup();
    if starts.is_empty() {
        let mut body = String::new();
        paragraphs(&mut body, &all);
        book.sections.push(body);
    } else {
        if starts[0] > 0 {
            let mut body = String::new();
            paragraphs(&mut body, &text(0, starts[0]));
            if !body.is_empty() {
                book.sections.push(body);
            }
        }
        for (i, &start) in starts.iter().enumerate() {
            let end = starts.get(i + 1).copied().unwrap_or(raw.len());
            let chunk = text(start, end);
            let label = u
                .titles
                .get(i)
                .map(|t| t.trim().to_string())
                .unwrap_or_default();
            let mut body = String::new();
            let id = format!("fumi-c{}", i + 1);
            let mut lines = chunk.trim_start().splitn(2, '\n');
            let first = lines.next().unwrap_or("").trim();
            // The chapter text usually repeats its title as the first line.
            let (heading, rest) = if !label.is_empty() && first == label {
                (label.clone(), lines.next().unwrap_or(""))
            } else {
                (label.clone(), chunk.as_str())
            };
            if !heading.is_empty() {
                body.push_str("<h2 id=\"");
                body.push_str(&id);
                body.push_str("\">");
                escape(&mut body, &heading);
                body.push_str("</h2>\n");
                book.toc.push((1, heading, book.sections.len(), id));
            }
            paragraphs(&mut body, rest);
            book.sections.push(body);
        }
    }
    let mut package = book.to_package();
    if let Some(cover) = u.cover {
        let ext = if cover.starts_with(b"\x89PNG") {
            "png"
        } else if cover.starts_with(b"GIF8") {
            "gif"
        } else {
            "jpg"
        };
        package.resources.push(fumi_text::Resource {
            path: format!("images/cover.{ext}"),
            data: cover.to_vec(),
        });
        let mut content = fumi_text::document_head(
            &package.title,
            &package.language,
            "body{margin:0;text-align:center}img{max-width:100%;max-height:100vh}",
        );
        content.push_str(&format!("<img src=\"images/cover.{ext}\" alt=\"\"/>\n"));
        content.push_str(fumi_text::DOCUMENT_TAIL);
        package.sections.insert(
            0,
            fumi_text::Section {
                path: "fumi-cover.xhtml".into(),
                content,
            },
        );
    }
    Ok(package.to_epub())
}
