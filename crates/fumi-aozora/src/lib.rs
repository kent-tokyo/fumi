//! Converts Aozora Bunko (青空文庫) texts into XHTML ready for vertical
//! (縦書き) display with ruby.
//!
//! Supported input:
//!
//! - the plain-text distribution (`*_ruby_*.zip` containing a `.txt` file, or
//!   the `.txt` itself), in UTF-8 or — with the default `sjis` feature —
//!   Shift_JIS;
//! - the official XHTML pages ([`parse_xhtml`]).
//!
//! The text format is converted in a single pass over each line without
//! regular expressions. The output is split into [`Section`]s at page breaks
//! (改ページ・改丁…) so that a reader can lay out one section at a time.
//!
//! Supported notation: ruby (`漢字《かんじ》`, `｜青空《あおぞら》`), emphasis dots
//! and side lines (傍点・傍線 and their variants), headings (大・中・小見出し),
//! 縦中横, bold/italic, indentation (字下げ, including ranges and hanging
//! indents), bottom alignment (地付き・地からN字上げ), page breaks, inserted
//! images (挿絵) and Unicode-coded gaiji (`※［＃「…」、U+5D5C、…］`); gaiji by
//! their JIS X 0213 position and accented letters with [`gaiji::replace_notes`].
//! Unknown annotations are dropped and reported in [`AozoraBook::warnings`].

#![forbid(unsafe_code)]

pub mod gaiji;
mod inline;
mod xhtml;

use std::borrow::Cow;
use std::fmt::Write as _;

use fumi_core::zip::{ZipArchive, ZipError};

pub use xhtml::parse_xhtml;

/// Default stylesheet for the generated XHTML (vertical writing, ruby,
/// emphasis marks, headings).
pub const STYLESHEET: &str = include_str!("aozora.css");

/// A converted book.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AozoraBook {
    /// Work title (first header line).
    pub title: String,
    /// Author (last header line).
    pub author: String,
    /// Body, split at page breaks. Each section is an XHTML body fragment.
    pub sections: Vec<Section>,
    /// Headings for a table of contents, in reading order.
    pub toc: Vec<TocEntry>,
    /// The colophon (底本 and credits) as an XHTML fragment.
    pub colophon: String,
    /// Image file names referenced by 挿絵 annotations, in order of appearance.
    pub images: Vec<String>,
    /// Annotations that were not understood (and therefore dropped).
    pub warnings: Vec<String>,
}

impl AozoraBook {
    /// The colophon as plain text, one line per paragraph (or line break),
    /// without markup.
    #[must_use]
    pub fn colophon_text(&self) -> String {
        let mut out = String::with_capacity(self.colophon.len());
        let mut rest = self.colophon.as_str();
        while let Some(lt) = rest.find('<') {
            unescape_into(&mut out, &rest[..lt]);
            let Some(gt) = rest[lt..].find('>') else {
                rest = "";
                break;
            };
            let tag = &rest[lt + 1..lt + gt];
            let name = tag
                .trim_start_matches('/')
                .split(|c: char| c.is_ascii_whitespace() || c == '/')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            let breaks =
                (tag.starts_with('/') && matches!(name.as_str(), "p" | "div")) || name == "br";
            if breaks && !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            rest = &rest[lt + gt + 1..];
        }
        unescape_into(&mut out, rest);
        let lines: Vec<&str> = out
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        lines.join("\n")
    }
}

/// Decodes the XML character references and the common named entities.
fn unescape_into(out: &mut String, s: &str) {
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        let Some(semi) = after.bytes().take(11).position(|b| b == b';') else {
            out.push('&');
            rest = after;
            continue;
        };
        let name = &after[..semi];
        let c = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some('\u{a0}'),
            _ => name
                .strip_prefix("#x")
                .or_else(|| name.strip_prefix("#X"))
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| name.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        match c {
            Some(c) => {
                out.push(c);
                rest = &after[semi + 1..];
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
}

/// One page-break-delimited part of the body.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Section {
    /// XHTML body fragment (`<p>`, `<h3>`… elements).
    pub xhtml: String,
}

/// A heading found in the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TocEntry {
    /// 1 = 大見出し, 2 = 中見出し, 3 = 小見出し.
    pub level: u8,
    /// Heading text without ruby.
    pub text: String,
    /// Index into [`AozoraBook::sections`].
    pub section: usize,
    /// `id` attribute of the heading element.
    pub id: String,
}

/// Errors from [`parse_zip`] and [`decode`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The archive could not be read.
    Zip(ZipError),
    /// The archive contains no `.txt` file.
    NoText,
    /// The text is neither UTF-8 nor (with the `sjis` feature) Shift_JIS.
    Encoding,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Zip(e) => e.fmt(f),
            Self::NoText => f.write_str("no .txt file in the archive"),
            Self::Encoding => f.write_str("text is neither UTF-8 nor Shift_JIS"),
        }
    }
}

impl std::error::Error for Error {}

impl From<ZipError> for Error {
    fn from(e: ZipError) -> Self {
        Self::Zip(e)
    }
}

/// Decodes Aozora Bunko text bytes: UTF-8 (with or without BOM) is borrowed
/// as-is; anything else is decoded as Shift_JIS when the `sjis` feature is
/// enabled. On the web, prefer the browser's `TextDecoder("shift_jis")` and
/// call [`parse_text`] directly to keep the WASM module small.
pub fn decode(bytes: &[u8]) -> Result<Cow<'_, str>, Error> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    if let Ok(s) = std::str::from_utf8(bytes) {
        return Ok(Cow::Borrowed(s));
    }
    #[cfg(feature = "sjis")]
    {
        let (text, had_errors) = encoding_rs::SHIFT_JIS.decode_without_bom_handling(bytes);
        if !had_errors {
            return Ok(text);
        }
    }
    Err(Error::Encoding)
}

/// Reads an Aozora Bunko ZIP distribution: finds the first `.txt` entry,
/// decodes it and converts it. With the `sjis` feature, notes on characters
/// become the characters ([`gaiji::replace_notes`]).
pub fn parse_zip(data: &[u8]) -> Result<AozoraBook, Error> {
    let archive = ZipArchive::new(data)?;
    let entry = archive
        .entries()
        .iter()
        .find(|e| !e.is_dir() && e.name.to_ascii_lowercase().ends_with(".txt"))
        .ok_or(Error::NoText)?;
    let bytes = archive.read_entry(entry)?;
    let text = decode(&bytes)?;
    #[cfg(feature = "sjis")]
    if gaiji::has_notes(&text) {
        let text = gaiji::replace_notes(&text, &fumi_core::charset::decode_label);
        return Ok(parse_text(&text));
    }
    Ok(parse_text(&text))
}

/// Converts Aozora Bunko text (already decoded) into XHTML sections.
pub fn parse_text(text: &str) -> AozoraBook {
    parse_gutenberg(text).unwrap_or_else(|| parse_plain(text))
}

/// [`parse_text`] without looking for a Project Gutenberg wrapper.
fn parse_plain(text: &str) -> AozoraBook {
    let lines: Vec<&str> = text.lines().collect();
    let mut book = AozoraBook::default();

    // Header: lines up to the first blank line (title … author).
    let header_end = lines
        .iter()
        .take(12)
        .position(|l| l.trim().is_empty())
        .unwrap_or_else(|| lines.len().min(2));
    let header: Vec<&str> = lines[..header_end].iter().map(|l| l.trim()).collect();
    book.title = header.first().copied().unwrap_or_default().to_owned();
    if header.len() >= 2 {
        book.author = header[header.len() - 1].to_owned();
    }

    // Skip the notation explanation block delimited by lines of hyphens.
    let mut i = header_end;
    while i < lines.len() && lines[i].trim().is_empty() {
        i += 1;
    }
    if i < lines.len()
        && is_rule(lines[i])
        && let Some(close) = lines[i + 1..].iter().position(|l| is_rule(l))
    {
        i += close + 2;
    }

    // Body until the colophon (底本：…).
    let body_end = lines[i..]
        .iter()
        .position(|l| l.starts_with("底本：") || l.starts_with("底本:"))
        .map_or(lines.len(), |p| i + p);
    let mut body = &lines[i..body_end];
    while body.first().is_some_and(|l| l.trim().is_empty()) {
        body = &body[1..];
    }
    while body.last().is_some_and(|l| l.trim().is_empty()) {
        body = &body[..body.len() - 1];
    }

    let mut conv = Converter::new(&mut book);
    for line in body {
        conv.line(line);
    }
    conv.finish();

    let mut colophon = String::new();
    for line in &lines[body_end..] {
        let line = line.trim_end();
        if line.trim().is_empty() {
            continue;
        }
        colophon.push_str("<p>");
        inline::escape_into(&mut colophon, line);
        colophon.push_str("</p>\n");
    }
    book.colophon = colophon;
    book
}

/// Wraps a section in a complete XHTML document that links `stylesheet_href`
/// (or embeds [`STYLESHEET`] when `None`).
pub fn section_document(book: &AozoraBook, index: usize, stylesheet_href: Option<&str>) -> String {
    let mut out =
        String::with_capacity(book.sections.get(index).map_or(0, |s| s.xhtml.len()) + 512);
    out.push_str(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n\
         <html xmlns=\"http://www.w3.org/1999/xhtml\" xml:lang=\"ja\" lang=\"ja\" class=\"vrtl\">\n<head>\n<meta charset=\"UTF-8\" />\n<title>",
    );
    inline::escape_into(&mut out, &book.title);
    out.push_str("</title>\n");
    match stylesheet_href {
        Some(href) => {
            out.push_str("<link rel=\"stylesheet\" type=\"text/css\" href=\"");
            inline::escape_into(&mut out, href);
            out.push_str("\" />\n");
        }
        None => {
            out.push_str("<style>\n");
            out.push_str(STYLESHEET);
            out.push_str("</style>\n");
        }
    }
    out.push_str("</head>\n<body>\n");
    if let Some(section) = book.sections.get(index) {
        out.push_str(&section.xhtml);
    }
    // The colophon (底本 and credits) closes the last section, so that it is
    // read and searched with the book.
    if index + 1 == book.sections.len().max(1) && !book.colophon.trim().is_empty() {
        out.push_str("<div class=\"colophon\" role=\"doc-colophon\">\n");
        out.push_str(&book.colophon);
        out.push_str("</div>\n");
    }
    out.push_str("</body>\n</html>\n");
    out
}

/// Aozora Bunko notation inside a Project Gutenberg text (Gutenberg's
/// Japanese books prepared by Kaoru Tanaka and others): the licence header
/// and footer go, and its `Title:` / `Author:` lines head the book.
fn parse_gutenberg(text: &str) -> Option<AozoraBook> {
    let (header, body) = fumi_core::gutenberg::split(text)?;
    let (mut title, mut author, _) = fumi_core::gutenberg::header_fields(header);
    let lines: Vec<&str> = body.lines().collect();
    // "Produced by …", "Title: 刺靑 (Shisei)", "Author: 谷崎潤一郞 (…)", then
    // the notation notes between two rules.
    let mut start = 0;
    if let Some(open) = lines.iter().take(60).position(|l| is_rule(l)) {
        let native = |v: &str| v.split(" (").next().unwrap_or(v).trim().to_owned();
        for l in &lines[..open] {
            if let Some(v) = l.strip_prefix("Title:") {
                title = native(v);
            } else if let Some(v) = l.strip_prefix("Author:") {
                author = native(v);
            }
        }
        start = lines[open + 1..]
            .iter()
            .position(|l| is_rule(l))
            .map_or(open + 1, |close| open + close + 2);
    }
    let mut rest = &lines[start..];
    while rest.first().is_some_and(|l| l.trim().is_empty()) {
        rest = &rest[1..];
    }
    // The book's own title line ("　刺靑　谷崎潤一郞") repeats the header.
    if rest
        .first()
        .is_some_and(|l| !title.is_empty() && l.contains(title.as_str()) && l.chars().count() < 40)
    {
        rest = &rest[1..];
    }
    let mut synthesized = String::with_capacity(body.len() + 64);
    synthesized.push_str(title.trim());
    synthesized.push('\n');
    if !author.trim().is_empty() {
        synthesized.push_str(author.trim());
        synthesized.push('\n');
    }
    synthesized.push('\n');
    for l in rest {
        synthesized.push_str(l);
        synthesized.push('\n');
    }
    // Not `parse_text`: a second START marker must not recurse.
    Some(parse_plain(&synthesized))
}

fn is_rule(line: &str) -> bool {
    let t = line.trim();
    t.len() >= 10 && t.chars().all(|c| c == '-' || c == '－' || c == '―')
}

const MAX_DIVS: usize = 16;

/// Line-level layout state shared across lines.
#[derive(Default, Clone, Copy)]
struct Block {
    indent: Option<u32>,
    hanging_first: Option<u32>,
    align_end: Option<u32>,
}

struct Converter<'b> {
    book: &'b mut AozoraBook,
    current: String,
    block: Block,
    heading_count: usize,
    /// Classes of the open `ここから…` blocks.
    divs: Vec<&'static str>,
}

impl<'b> Converter<'b> {
    fn new(book: &'b mut AozoraBook) -> Self {
        Self {
            book,
            current: String::new(),
            block: Block::default(),
            heading_count: 0,
            divs: Vec::new(),
        }
    }

    fn line(&mut self, line: &str) {
        let parsed = inline::parse_line(line.trim_end_matches(['\r', '\n']));
        self.book.warnings.extend(parsed.warnings);
        self.book.images.extend(parsed.images);

        for d in &parsed.before {
            self.directive(*d);
        }

        if !parsed.only_directives {
            let mut style = String::new();
            let indent = parsed.indent.or(self.block.indent);
            let first = if parsed.indent.is_some() {
                None
            } else {
                self.block.hanging_first
            };
            if let Some(n) = indent.filter(|&n| n > 0) {
                let _ = write!(style, "margin-inline-start:{n}em;");
            }
            if let (Some(f), Some(n)) = (first, indent)
                && f != n
            {
                let _ = write!(style, "text-indent:{}em;", i64::from(f) - i64::from(n));
            }
            let align = parsed.align_end.or(self.block.align_end);
            if let Some(n) = align {
                style.push_str("text-align:end;");
                if n > 0 {
                    let _ = write!(style, "margin-inline-end:{n}em;");
                }
            }

            let section = self.book.sections.len();
            match parsed.heading {
                Some((level, html, text)) => {
                    self.heading_count += 1;
                    let id = format!("midashi{}", self.heading_count);
                    let tag = ["h3", "h4", "h5"][usize::from(level - 1)];
                    let class = ["o-midashi", "naka-midashi", "ko-midashi"][usize::from(level - 1)];
                    let _ = write!(self.current, "<{tag} id=\"{id}\" class=\"{class}\"");
                    push_style(&mut self.current, &style);
                    let _ = writeln!(self.current, ">{html}</{tag}>");
                    self.book.toc.push(TocEntry {
                        level,
                        text,
                        section,
                        id,
                    });
                }
                None => {
                    self.current.push_str("<p");
                    push_style(&mut self.current, &style);
                    self.current.push('>');
                    if parsed.html.is_empty() {
                        self.current.push_str("<br />");
                    } else {
                        self.current.push_str(&parsed.html);
                    }
                    self.current.push_str("</p>\n");
                }
            }
        }

        for d in &parsed.after {
            self.directive(*d);
        }
    }

    fn directive(&mut self, d: inline::Directive) {
        use inline::Directive::*;
        match d {
            PageBreak => self.flush(),
            BlockIndent { first, rest } => {
                self.block.indent = Some(rest);
                self.block.hanging_first = Some(first);
            }
            BlockIndentEnd => {
                self.block.indent = None;
                self.block.hanging_first = None;
            }
            BlockAlignEnd(n) => self.block.align_end = Some(n),
            BlockAlignEndEnd => self.block.align_end = None,
            // Capped: every section reopens the blocks still open.
            Div(class) if self.divs.len() < MAX_DIVS => {
                self.divs.push(class);
                self.open_div(class);
            }
            Div(_) => {}
            DivEnd => {
                if self.divs.pop().is_some() {
                    self.current.push_str("</div>\n");
                }
            }
        }
    }

    fn open_div(&mut self, class: &str) {
        let _ = writeln!(self.current, "<div class=\"{class}\">");
    }

    /// Ends the section; blocks still open continue in the next one.
    fn flush(&mut self) {
        if !self.current.is_empty() {
            for _ in &self.divs {
                self.current.push_str("</div>\n");
            }
            let xhtml = std::mem::take(&mut self.current);
            self.book.sections.push(Section { xhtml });
            for class in self.divs.clone() {
                self.open_div(class);
            }
        }
    }

    fn finish(mut self) {
        self.flush();
    }
}

fn push_style(out: &mut String, style: &str) {
    if !style.is_empty() {
        out.push_str(" style=\"");
        out.push_str(style);
        out.push('"');
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
fn inline_number_for_tests(s: &str) -> Option<u32> {
    inline::number_for_tests(s)
}
