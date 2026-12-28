//! Hangul (HWP 5.0) documents to EPUB.
//!
//! The format is described in Hancom's published "Hangul Word Processor
//! File Format 5.0". Headings (the "개요" outline styles), character
//! formatting, tables, pictures, footnotes, equations (as their script) and
//! page breaks are kept.

use std::collections::HashMap;

use crate::Error;
use crate::builder::{Builder, Format, esc};
use crate::cfb::{Cfb, summary, utf16};

/// The most a compressed stream may unpack to.
const MAX_STREAM: usize = 128 << 20;
/// How deeply tables and text boxes may nest.
const MAX_DEPTH: usize = 8;

const DOC_BIN_DATA: u16 = 0x12;
const DOC_CHAR_SHAPE: u16 = 0x15;
const DOC_STYLE: u16 = 0x1A;
const PARA_HEADER: u16 = 0x42;
const PARA_TEXT: u16 = 0x43;
const PARA_CHAR_SHAPE: u16 = 0x44;
const CTRL_HEADER: u16 = 0x47;
const LIST_HEADER: u16 = 0x48;
const SHAPE_PICTURE: u16 = 0x55;
const EQEDIT: u16 = 0x58;

struct Record<'a> {
    tag: u16,
    level: u16,
    data: &'a [u8],
}

fn records(data: &[u8]) -> Vec<Record<'_>> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(h) = data.get(at..at + 4) {
        let h = u32::from_le_bytes([h[0], h[1], h[2], h[3]]);
        at += 4;
        let mut size = (h >> 20) as usize;
        if size == 0xFFF {
            let Some(n) = data.get(at..at + 4) else { break };
            size = u32::from_le_bytes([n[0], n[1], n[2], n[3]]) as usize;
            at += 4;
        }
        let Some(body) = data.get(at..at.saturating_add(size)) else {
            break;
        };
        at += size;
        out.push(Record {
            tag: (h & 0x3FF) as u16,
            level: ((h >> 10) & 0x3FF) as u16,
            data: body,
        });
    }
    out
}

/// The index just past the records below `records[i]`.
fn subtree_end(records: &[Record<'_>], i: usize) -> usize {
    let level = records[i].level;
    records[i + 1..]
        .iter()
        .position(|r| r.level <= level)
        .map_or(records.len(), |n| i + 1 + n)
}

fn u16_at(d: &[u8], at: usize) -> u16 {
    d.get(at..at + 2)
        .map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))
}

fn u32_at(d: &[u8], at: usize) -> u32 {
    d.get(at..at + 4)
        .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// A length-prefixed UTF-16 string; returns it and where it ends.
fn string_at(d: &[u8], at: usize) -> (String, usize) {
    let end = at + 2 + 2 * usize::from(u16_at(d, at));
    (d.get(at + 2..end).map(utf16).unwrap_or_default(), end)
}

fn inflate(data: &[u8]) -> Option<Vec<u8>> {
    miniz_oxide::inflate::decompress_to_vec_with_limit(data, MAX_STREAM).ok()
}

struct BinItem {
    path: String,
    compressed: bool,
}

struct Doc<'a> {
    cfb: Cfb<'a>,
    compressed: bool,
    shapes: Vec<Format>,
    /// Heading level of each style (0: body text).
    styles: Vec<u8>,
    bins: Vec<BinItem>,
    notes: usize,
}

/// A piece of a paragraph: a run of text, or a block of its own.
enum Piece {
    Text(String),
    Block(String),
}

/// The heading level a style name means.
fn heading_level(name: &str, english: &str) -> u8 {
    for (n, prefix) in [(name, "개요"), (english, "Outline")] {
        if let Some(rest) = n.strip_prefix(prefix)
            && let Ok(level) = rest.trim().parse::<u8>()
        {
            return level.min(6);
        }
    }
    0
}

impl Doc<'_> {
    fn stream(&self, name: &str) -> Option<Vec<u8>> {
        let raw = self.cfb.stream(name)?;
        if self.compressed {
            inflate(&raw)
        } else {
            Some(raw)
        }
    }

    fn read_info(&mut self, info: &[u8]) {
        for r in records(info) {
            let d = r.data;
            match r.tag {
                DOC_BIN_DATA => {
                    let attr = u16_at(d, 0);
                    let mut item = BinItem {
                        path: String::new(),
                        compressed: self.compressed,
                    };
                    // Embedded files and storages; links are left out.
                    if attr & 0xF != 0 {
                        let id = u16_at(d, 2);
                        let (ext, _) = string_at(d, 4);
                        let ext: String = ext.chars().filter(char::is_ascii_alphanumeric).collect();
                        item.path = format!("BinData/BIN{id:04X}.{ext}");
                        match (attr >> 4) & 3 {
                            1 => item.compressed = true,
                            2 => item.compressed = false,
                            _ => {}
                        }
                    }
                    self.bins.push(item);
                }
                DOC_CHAR_SHAPE => {
                    let p = u32_at(d, 46);
                    self.shapes.push(Format {
                        italic: p & 1 != 0,
                        bold: p & 2 != 0,
                        underline: (p >> 2) & 3 != 0,
                        sup: p & (1 << 15) != 0,
                        sub: p & (1 << 16) != 0,
                        strike: (p >> 18) & 7 != 0,
                    });
                }
                DOC_STYLE => {
                    let (name, at) = string_at(d, 0);
                    let (english, _) = string_at(d, at);
                    self.styles.push(heading_level(&name, &english));
                }
                _ => {}
            }
        }
    }

    /// The paragraphs among `records`, written to `out` as blocks (or to the
    /// builder itself when `out` is `None`).
    fn paragraphs(
        &mut self,
        b: &mut Builder,
        records: &[Record<'_>],
        depth: usize,
        mut out: Option<&mut String>,
    ) {
        let mut i = 0;
        while i < records.len() {
            if records[i].tag != PARA_HEADER {
                i += 1;
                continue;
            }
            let end = subtree_end(records, i);
            let header = records[i].data;
            let level = self
                .styles
                .get(usize::from(header.get(10).copied().unwrap_or(0)))
                .copied()
                .unwrap_or(0);
            let page_break = header.get(11).is_some_and(|t| t & 4 != 0);
            let pieces = self.paragraph(b, &records[i..end], depth);
            i = end;
            if let Some(out) = out.as_deref_mut() {
                for p in pieces {
                    match p {
                        Piece::Text(t) => {
                            out.push_str(&format!("<p>{t}</p>"));
                        }
                        Piece::Block(h) => out.push_str(&h),
                    }
                }
                continue;
            }
            if page_break {
                b.page_break();
            }
            for p in pieces {
                match p {
                    Piece::Text(t) if level > 0 => {
                        let label = crate::builder::strip_tags(&t);
                        b.heading(level, &t, &label);
                    }
                    Piece::Text(t) => b.block(&format!("<p>{t}</p>")),
                    Piece::Block(h) => b.block(&h),
                }
            }
        }
    }

    /// The text and blocks of the paragraph `records[0]` with its subtree.
    fn paragraph(&mut self, b: &mut Builder, records: &[Record<'_>], depth: usize) -> Vec<Piece> {
        let child_level = records[0].level + 1;
        let mut text: &[u8] = &[];
        let mut runs: Vec<(u32, u32)> = Vec::new();
        let mut controls = Vec::new();
        for (i, r) in records.iter().enumerate().skip(1) {
            if r.level != child_level {
                continue;
            }
            match r.tag {
                PARA_TEXT => text = r.data,
                PARA_CHAR_SHAPE => {
                    runs = r
                        .data
                        .as_chunks::<8>()
                        .0
                        .iter()
                        .map(|c| (u32_at(c, 0), u32_at(c, 4)))
                        .collect();
                }
                CTRL_HEADER => controls.push(i),
                _ => {}
            }
        }
        let units: Vec<u16> = text
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| u16::from_le_bytes(c))
            .collect();

        let mut pieces = Vec::new();
        let mut line = String::new();
        let mut run = String::new();
        let mut format = Format::default();
        let mut next_run = 0;
        let mut controls = controls.into_iter();
        let mut pos = 0;
        macro_rules! end_run {
            () => {
                line.push_str(&format.wrap(&run));
                run.clear();
            };
        }
        while pos < units.len() {
            while runs.get(next_run).is_some_and(|r| r.0 as usize <= pos) {
                let f = self
                    .shapes
                    .get(runs[next_run].1 as usize)
                    .copied()
                    .unwrap_or_default();
                if f != format {
                    end_run!();
                    format = f;
                }
                next_run += 1;
            }
            let c = units[pos];
            match c {
                // Controls of one code unit.
                0 | 13 => pos += 1,
                10 => {
                    run.push_str("<br/>");
                    pos += 1;
                }
                24 => {
                    run.push('-');
                    pos += 1;
                }
                30 | 31 => {
                    run.push('\u{a0}');
                    pos += 1;
                }
                25..=29 => pos += 1,
                // Inline controls of eight code units.
                4..=9 | 19 | 20 => {
                    if c == 9 {
                        run.push('\u{3000}');
                    }
                    pos += 8;
                }
                // Controls with a `CTRL_HEADER` record of their own.
                1..=3 | 11 | 12 | 14..=18 | 21..=23 => {
                    if let Some(at) = controls.next() {
                        let end = subtree_end(records, at);
                        let (inline, block) = self.control(b, &records[at..end], depth);
                        run.push_str(&inline);
                        if let Some(block) = block {
                            end_run!();
                            if !line.trim().is_empty() {
                                pieces.push(Piece::Text(std::mem::take(&mut line)));
                            }
                            line.clear();
                            pieces.push(Piece::Block(block));
                        }
                    }
                    pos += 8;
                }
                _ => {
                    let pair = char::decode_utf16(units[pos..].iter().copied().take(2))
                        .next()
                        .and_then(Result::ok)
                        .unwrap_or('\u{fffd}');
                    b.plain.push(pair);
                    fumi_text::escape(&mut run, pair.encode_utf8(&mut [0; 4]));
                    pos += pair.len_utf16();
                }
            }
        }
        end_run!();
        if !line.trim().is_empty() {
            pieces.push(Piece::Text(line));
        }
        pieces
    }

    /// What the control `records[0]` adds: inline markup, and a block.
    fn control(
        &mut self,
        b: &mut Builder,
        records: &[Record<'_>],
        depth: usize,
    ) -> (String, Option<String>) {
        let id = u32_at(records[0].data, 0).to_be_bytes();
        if depth >= MAX_DEPTH {
            return Default::default();
        }
        match &id {
            b"tbl " => (String::new(), Some(self.table(b, records, depth))),
            b"fn  " | b"en  " => {
                let mut body = String::new();
                self.paragraphs(b, records, depth + 1, Some(&mut body));
                self.notes += 1;
                let n = self.notes;
                (b.note(&format!("fn{n}"), &n.to_string(), &body), None)
            }
            // Page headers and footers, and hidden comments.
            b"head" | b"foot" | b"tcmt" => Default::default(),
            b"eqed" => {
                let script = records
                    .iter()
                    .find(|r| r.tag == EQEDIT)
                    .map(|r| string_at(r.data, 4).0)
                    .unwrap_or_default();
                (
                    format!("<code class=\"equation\">{}</code>", esc(&script)),
                    None,
                )
            }
            _ => {
                // Pictures and text boxes.
                let mut block = String::new();
                for r in records.iter().filter(|r| r.tag == SHAPE_PICTURE) {
                    if let Some(img) = self.picture(b, u16_at(r.data, 71)) {
                        block.push_str(&img);
                    }
                }
                self.paragraphs(b, records, depth + 1, Some(&mut block));
                (String::new(), (!block.is_empty()).then_some(block))
            }
        }
    }

    fn table(&mut self, b: &mut Builder, records: &[Record<'_>], depth: usize) -> String {
        // Each cell is a list header followed by its paragraphs.
        let cell_level = records
            .iter()
            .find(|r| r.tag == LIST_HEADER)
            .map(|r| r.level);
        let starts: Vec<usize> = records
            .iter()
            .enumerate()
            .filter(|(_, r)| r.tag == LIST_HEADER && Some(r.level) == cell_level)
            .map(|(i, _)| i)
            .collect();
        let mut rows: HashMap<u16, Vec<(u16, String)>> = HashMap::new();
        for (n, &at) in starts.iter().enumerate() {
            let end = starts.get(n + 1).copied().unwrap_or(records.len());
            let d = records[at].data;
            let (col, row) = (u16_at(d, 8), u16_at(d, 10));
            let (colspan, rowspan) = (u16_at(d, 12), u16_at(d, 14));
            let mut body = String::new();
            self.paragraphs(b, &records[at + 1..end], depth + 1, Some(&mut body));
            let mut td = String::from("<td");
            if colspan > 1 {
                td.push_str(&format!(" colspan=\"{}\"", colspan.min(256)));
            }
            if rowspan > 1 {
                td.push_str(&format!(" rowspan=\"{}\"", rowspan.min(1024)));
            }
            td.push('>');
            td.push_str(&body);
            td.push_str("</td>");
            rows.entry(row).or_default().push((col, td));
        }
        let mut order: Vec<u16> = rows.keys().copied().collect();
        order.sort_unstable();
        let mut html = String::from("<table>");
        for row in order {
            let mut cells = rows.remove(&row).unwrap_or_default();
            cells.sort_by_key(|c| c.0);
            html.push_str("<tr>");
            for (_, td) in cells {
                html.push_str(&td);
            }
            html.push_str("</tr>");
        }
        html.push_str("</table>");
        html
    }

    /// The `<img>` of the 1-based `BIN_DATA` item `id`.
    fn picture(&mut self, b: &mut Builder, id: u16) -> Option<String> {
        let item = self.bins.get(usize::from(id).checked_sub(1)?)?;
        if !crate::builder::is_web_image(&item.path) {
            return None;
        }
        let raw = self.cfb.stream(&item.path)?;
        let data = if item.compressed {
            inflate(&raw).unwrap_or(raw)
        } else {
            raw
        };
        let path = b.resource(
            &item
                .path
                .replace("BinData/", "images/")
                .to_ascii_lowercase(),
            data,
        );
        Some(format!("<img src=\"{path}\" alt=\"\"/>"))
    }
}

/// Whether a compound file is a HWP 5 document.
pub(crate) fn is_hwp_cfb(cfb: &Cfb<'_>) -> bool {
    cfb.stream("FileHeader")
        .is_some_and(|h| h.starts_with(b"HWP Document File"))
}

/// Converts a HWP 5 document to an EPUB 3. Document properties in legacy
/// encodings are decoded by `decode(label, bytes)`.
pub fn hwp_to_epub(bytes: &[u8], decode: &dyn Fn(&str, &[u8]) -> String) -> Result<Vec<u8>, Error> {
    let cfb = Cfb::open(bytes).ok_or(Error::Missing("the compound file"))?;
    let header = cfb
        .stream("FileHeader")
        .ok_or(Error::Missing("FileHeader"))?;
    if !header.starts_with(b"HWP Document File") {
        return Err(Error::Missing("the HWP signature"));
    }
    let flags = u32_at(&header, 36);
    if flags & 2 != 0 {
        return Err(Error::Protected("it is password protected"));
    }
    if flags & 4 != 0 {
        return Err(Error::Protected("it is a distribution-only document"));
    }
    let mut doc = Doc {
        cfb,
        compressed: flags & 1 != 0,
        shapes: Vec::new(),
        styles: Vec::new(),
        bins: Vec::new(),
        notes: 0,
    };
    let info = doc.stream("DocInfo").ok_or(Error::Missing("DocInfo"))?;
    doc.read_info(&info);

    let mut b = Builder::default();
    if let Some(s) = doc.cfb.stream("\u{5}HwpSummaryInformation") {
        let (title, author) = summary(&s, decode);
        b.title = title;
        if !author.is_empty() {
            b.authors.push(author);
        }
    }
    let mut sections = 0;
    while let Some(data) = doc.stream(&format!("BodyText/Section{sections}")) {
        let records = records(&data);
        doc.paragraphs(&mut b, &records, 0, None);
        b.page_break();
        sections += 1;
    }
    if sections == 0 {
        return Err(Error::Missing("BodyText/Section0"));
    }
    Ok(b.finish().to_epub())
}
