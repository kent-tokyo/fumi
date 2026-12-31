//! Rich Text Format (RTF) to EPUB.

use crate::builder::{Builder, Format, esc, strip_tags};

/// Whether bytes look like RTF.
#[must_use]
pub fn is_rtf(bytes: &[u8]) -> bool {
    bytes.starts_with(b"{\\rtf")
}

/// windows-1252 bytes 0x80–0x9F.
const CP1252: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];

/// The `TextDecoder` label of a Windows code page, or of an RTF font
/// charset.
fn codepage_label(cp: u32) -> &'static str {
    match cp {
        932 => "shift_jis",
        936 => "gbk",
        949 => "euc-kr",
        950 => "big5",
        1250 => "windows-1250",
        1251 => "windows-1251",
        1253 => "windows-1253",
        1254 => "windows-1254",
        1255 => "windows-1255",
        1256 => "windows-1256",
        1257 => "windows-1257",
        1258 => "windows-1258",
        874 => "windows-874",
        10000 => "macintosh",
        65001 => "utf-8",
        _ => "windows-1252",
    }
}

fn charset_codepage(charset: u32) -> Option<u32> {
    Some(match charset {
        128 => 932,
        129 => 949,
        134 => 936,
        136 => 950,
        161 => 1253,
        162 => 1254,
        177 => 1255,
        178 => 1256,
        186 => 1257,
        204 => 1251,
        222 => 874,
        238 => 1250,
        _ => return None,
    })
}

/// BCP 47 tag of a Windows language id (LCID), or `""`.
fn lcid_tag(lcid: i32) -> &'static str {
    match lcid {
        1033 => "en-US",
        2057 => "en-GB",
        3081 => "en-AU",
        4105 => "en-CA",
        2052 => "zh-CN",
        1028 => "zh-TW",
        3076 => "zh-HK",
        4100 => "zh-SG",
        1041 => "ja",
        1042 => "ko",
        1036 => "fr",
        1031 => "de",
        3082 | 1034 => "es",
        1040 => "it",
        2070 => "pt-PT",
        1046 => "pt-BR",
        1043 => "nl",
        1049 => "ru",
        1045 => "pl",
        1053 => "sv",
        1035 => "fi",
        1032 => "el",
        _ => "",
    }
}

/// Decodes legacy bytes; windows-1252 is built in, other code pages go to
/// `decode(label, bytes)`.
fn decode_bytes(label: &str, bytes: &[u8], decode: &dyn Fn(&str, &[u8]) -> String) -> String {
    if label == "windows-1252" {
        return bytes
            .iter()
            .map(|&b| match b {
                0x80..=0x9F => CP1252[usize::from(b - 0x80)],
                b => char::from(b),
            })
            .collect();
    }
    decode(label, bytes)
}

/// Destination groups whose content is not text.
const SKIP: &[&str] = &[
    "fonttbl",
    "colortbl",
    "stylesheet",
    "info",
    "header",
    "headerl",
    "headerr",
    "headerf",
    "footer",
    "footerl",
    "footerr",
    "footerf",
    "listtable",
    "listoverridetable",
    "revtbl",
    "rsidtbl",
    "generator",
    "xmlnstbl",
    "latentstyles",
    "datastore",
    "themedata",
    "colorschememapping",
    "nonshppict",
    "bkmkend",
    "fldinst",
    "object",
    "objdata",
    "pgdsctbl",
    "filetbl",
    "mmathPr",
    "wgrffmtfilter",
    "background",
    "shpinst",
    "sp",
    "pnseclvl",
    "pntext",
    "pntxtb",
    "pntxta",
    "listtext",
    "xe",
    "tc",
    "template",
];

#[derive(Clone, Default)]
struct State {
    fmt: Format,
    /// Characters to skip after `\uN`.
    uc: usize,
    codepage: u32,
    /// Inside a destination that is not shown.
    skip: bool,
    /// What special destination this group is.
    dest: Dest,
}

impl State {
    /// The state at the start of a document: one fallback character after
    /// each `\\uN`.
    fn initial() -> Self {
        Self {
            uc: 1,
            ..Self::default()
        }
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
enum Dest {
    #[default]
    Body,
    Title,
    Author,
    Pict,
    Footnote,
    FieldInst,
    FieldResult,
    Bookmark,
    StyleSheet,
    FontTable,
}

struct Parser<'a> {
    data: &'a [u8],
    pos: usize,
    decode: &'a dyn Fn(&str, &[u8]) -> String,
    /// Default code page (`\ansicpgN`).
    ansi: u32,
    /// Font number → code page.
    fonts: Vec<(i32, u32)>,
    /// Style number → heading level.
    heading_styles: Vec<(i32, u8)>,
    b: Builder,
    /// Current paragraph (escaped XHTML).
    para: String,
    para_heading: Option<u8>,
    para_center: bool,
    /// Pending text of the current run, and its format.
    run: String,
    run_fmt: Format,
    bytes: Vec<u8>,
    bytes_cp: u32,
    title: String,
    author: String,
    pict: (String, &'static str),
    pictures: usize,
    notes: Vec<String>,
    note_depth: Option<usize>,
    field_inst: String,
    /// The URL of a HYPERLINK field whose result comes next.
    pending_link: Option<String>,
    /// Where in the paragraph a link's text starts, and its URL.
    link_start: Option<(usize, String)>,
    /// The paragraph interrupted by a footnote.
    saved_para: String,
    /// The document's default language (`\deflang`).
    default_lang: String,
    stack: Vec<State>,
    /// Text collected for a style or font table entry.
    entry: String,
    entry_no: i32,
    entry_heading: Option<u8>,
}

impl Parser<'_> {
    fn state(&mut self) -> &mut State {
        if self.stack.is_empty() {
            self.stack.push(State::initial());
        }
        let n = self.stack.len() - 1;
        &mut self.stack[n]
    }

    fn flush_bytes(&mut self) {
        if self.bytes.is_empty() {
            return;
        }
        let label = codepage_label(self.bytes_cp);
        let text = decode_bytes(label, &std::mem::take(&mut self.bytes), self.decode);
        self.text_out(&text);
    }

    fn flush_run(&mut self) {
        self.flush_bytes();
        if !self.run.is_empty() {
            let html = self.run_fmt.wrap(&esc(&std::mem::take(&mut self.run)));
            self.para.push_str(&html);
        }
    }

    /// Text reaching the current destination.
    fn text_out(&mut self, t: &str) {
        let st = self.state().clone();
        match st.dest {
            Dest::Title => self.title.push_str(t),
            Dest::Author => self.author.push_str(t),
            Dest::FieldInst => self.field_inst.push_str(t),
            Dest::StyleSheet | Dest::FontTable => self.entry.push_str(t),
            Dest::Pict => self.pict.0.push_str(t),
            _ if st.skip => {}
            _ => {
                if st.fmt != self.run_fmt && !self.run.is_empty() {
                    let html = self.run_fmt.wrap(&esc(&std::mem::take(&mut self.run)));
                    self.para.push_str(&html);
                }
                self.run_fmt = st.fmt;
                self.run.push_str(t);
                self.b.plain.push_str(t);
            }
        }
    }

    fn byte_out(&mut self, byte: u8) {
        let cp = self.state().codepage;
        let cp = if cp == 0 { self.ansi } else { cp };
        if !self.bytes.is_empty() && self.bytes_cp != cp {
            self.flush_bytes();
        }
        self.bytes_cp = cp;
        self.bytes.push(byte);
    }

    fn end_paragraph(&mut self) {
        self.flush_run();
        let html = std::mem::take(&mut self.para);
        let html = html.trim().to_owned();
        if self.note_depth.is_some() {
            if !html.is_empty()
                && let Some(n) = self.notes.last_mut()
            {
                n.push_str(&format!("<p>{html}</p>"));
            }
            return;
        }
        self.b.plain.push('\n');
        if strip_tags(&html).trim().is_empty() && !html.contains("<img") {
            return;
        }
        match self.para_heading {
            Some(level) => {
                let label = strip_tags(&html);
                self.b.heading(level, &html, &label);
            }
            None => {
                let class = if self.para_center {
                    " class=\"center\""
                } else {
                    ""
                };
                self.b.block(&format!("<p{class}>{html}</p>"));
            }
        }
    }

    fn control(&mut self, word: &str, param: Option<i32>) {
        let p = param.unwrap_or(1);
        let flag = param != Some(0);
        // Destinations.
        if SKIP.contains(&word) {
            let dest = match word {
                "stylesheet" => Dest::StyleSheet,
                "fonttbl" => Dest::FontTable,
                _ => Dest::Body,
            };
            let st = self.state();
            st.skip = true;
            if dest != Dest::Body {
                st.dest = dest;
            }
            if word == "fldinst" {
                st.dest = Dest::FieldInst;
            }
            return;
        }
        match word {
            "title" => self.state().dest = Dest::Title,
            "author" => self.state().dest = Dest::Author,
            "pict" => {
                self.flush_run();
                let st = self.state();
                st.dest = Dest::Pict;
                self.pict = (String::new(), "");
            }
            "pngblip" => self.pict.1 = "png",
            "jpegblip" => self.pict.1 = "jpg",
            "footnote" => {
                self.flush_run();
                self.saved_para = std::mem::take(&mut self.para);
                self.state().dest = Dest::Footnote;
                self.notes.push(String::new());
                self.note_depth = Some(self.stack.len());
                // The reference is the footnote mark; the text follows.
            }
            "fldrslt" => {
                self.flush_run();
                self.state().dest = Dest::FieldResult;
                if let Some(url) = self.pending_link.take() {
                    self.link_start = Some((self.para.len(), url));
                }
            }
            "bkmkstart" => {
                let st = self.state();
                st.dest = Dest::Bookmark;
                st.skip = true;
            }
            "ansicpg" => self.ansi = u32::try_from(p).unwrap_or(1252),
            "deflang" | "deflangfe" if self.default_lang.is_empty() => {
                lcid_tag(p).clone_into(&mut self.default_lang);
            }
            "f" => {
                let st_dest = self.state().dest.clone();
                if st_dest == Dest::FontTable {
                    self.entry_no = p;
                } else {
                    let cp = self
                        .fonts
                        .iter()
                        .find(|(n, _)| *n == p)
                        .map_or(0, |(_, cp)| *cp);
                    self.state().codepage = cp;
                }
            }
            "fcharset" => {
                if let Some(cp) = u32::try_from(p).ok().and_then(charset_codepage) {
                    self.fonts.push((self.entry_no, cp));
                }
            }
            "cpg" => {
                if let Ok(cp) = u32::try_from(p) {
                    self.fonts.push((self.entry_no, cp));
                }
            }
            "s" => {
                if self.state().dest == Dest::StyleSheet {
                    self.entry_no = p;
                } else {
                    self.para_heading = self
                        .heading_styles
                        .iter()
                        .find(|(n, _)| *n == p)
                        .map(|(_, l)| *l);
                }
            }
            "outlinelevel" => {
                if self.state().dest == Dest::StyleSheet {
                    self.entry_heading = u8::try_from(p).ok().map(|l| l.min(8) + 1);
                } else {
                    self.para_heading = u8::try_from(p).ok().map(|l| l.min(8) + 1);
                }
            }
            "pard" => {
                self.para_heading = None;
                self.para_center = false;
            }
            "qc" => self.para_center = true,
            "par" | "sect" => self.end_paragraph(),
            "page" => {
                self.end_paragraph();
                if self.note_depth.is_none() {
                    self.b.page_break();
                }
            }
            "line" => {
                self.flush_run();
                self.para.push_str("<br/>");
            }
            "tab" => self.text_out("\u{2003}"),
            "emdash" => self.text_out("—"),
            "endash" => self.text_out("–"),
            "lquote" => self.text_out("‘"),
            "rquote" => self.text_out("’"),
            "ldblquote" => self.text_out("“"),
            "rdblquote" => self.text_out("”"),
            "bullet" => self.text_out("•"),
            "emspace" => self.text_out("\u{2003}"),
            "enspace" => self.text_out("\u{2002}"),
            "b" => self.state().fmt.bold = flag,
            "i" => self.state().fmt.italic = flag,
            "ul" => self.state().fmt.underline = flag,
            "ulnone" => self.state().fmt.underline = false,
            "strike" | "striked" => self.state().fmt.strike = flag,
            "super" => self.state().fmt.sup = true,
            "sub" => self.state().fmt.sub = true,
            "nosupersub" => {
                let st = self.state();
                st.fmt.sup = false;
                st.fmt.sub = false;
            }
            "plain" => self.state().fmt = Format::default(),
            "uc" => self.state().uc = usize::try_from(p).unwrap_or(1),
            "u" => {
                let v = param.unwrap_or(0);
                let v = if v < 0 { v + 65536 } else { v };
                if let Some(c) = u32::try_from(v).ok().and_then(char::from_u32) {
                    self.flush_bytes();
                    self.text_out(&c.to_string());
                }
                // Skip the fallback characters.
                let mut n = self.state().uc;
                while n > 0 && self.pos < self.data.len() {
                    match self.data[self.pos] {
                        b'\\' if self.data.get(self.pos + 1) == Some(&b'\'') => self.pos += 4,
                        b'{' | b'}' => break,
                        b'\\' => {
                            // A control word counts as one character.
                            self.pos += 1;
                            while self.pos < self.data.len()
                                && self.data[self.pos].is_ascii_alphabetic()
                            {
                                self.pos += 1;
                            }
                            while self.pos < self.data.len()
                                && (self.data[self.pos].is_ascii_digit()
                                    || self.data[self.pos] == b'-')
                            {
                                self.pos += 1;
                            }
                            if self.data.get(self.pos) == Some(&b' ') {
                                self.pos += 1;
                            }
                        }
                        b'\r' | b'\n' => {
                            self.pos += 1;
                            continue;
                        }
                        _ => self.pos += 1,
                    }
                    n -= 1;
                }
            }
            _ => {}
        }
    }

    fn group_end(&mut self) {
        self.flush_bytes();
        let Some(st) = self.stack.pop() else { return };
        match st.dest {
            Dest::Pict => {
                if !st.skip && !self.pict.1.is_empty() {
                    let hex: Vec<u8> = self.pict.0.bytes().filter(u8::is_ascii_hexdigit).collect();
                    let data: Vec<u8> = hex
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .filter_map(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok())
                        .collect();
                    if !data.is_empty() {
                        self.pictures += 1;
                        let path = format!("images/rtf{}.{}", self.pictures, self.pict.1);
                        let p = self.b.resource(&path, data);
                        let img = format!("<img src=\"{}\" alt=\"\"/>", esc(&p));
                        if self.note_depth.is_some() {
                            self.para.push_str(&img);
                        } else {
                            self.flush_run();
                            self.para.push_str(&img);
                        }
                    }
                }
                self.pict = (String::new(), "");
            }
            Dest::Footnote if self.note_depth == Some(self.stack.len() + 1) => {
                self.end_paragraph();
                self.note_depth = None;
                let n = self.notes.len();
                let body = self.notes.last().cloned().unwrap_or_default();
                let link = self.b.note(&format!("note{n}"), &n.to_string(), &body);
                self.para = std::mem::take(&mut self.saved_para);
                self.para.push_str(&link);
            }
            Dest::StyleSheet | Dest::FontTable
                if self.stack.last().is_some_and(|p| p.dest == st.dest) =>
            {
                // End of one table entry.
                let name = std::mem::take(&mut self.entry)
                    .trim()
                    .trim_end_matches(';')
                    .to_ascii_lowercase();
                if st.dest == Dest::StyleSheet {
                    let level = name
                        .strip_prefix("heading ")
                        .and_then(|n| n.trim().parse::<u8>().ok())
                        .or(if name == "title" { Some(1) } else { None })
                        .or(self.entry_heading.take());
                    if let Some(l) = level {
                        self.heading_styles.push((self.entry_no, l));
                    }
                }
                self.entry_heading = None;
            }
            Dest::FieldResult
                if self
                    .stack
                    .last()
                    .is_none_or(|p| p.dest != Dest::FieldResult) =>
            {
                // The end of a HYPERLINK field's result: wrap it in a link.
                if let Some((start, url)) = self.link_start.take() {
                    self.flush_run();
                    // The paragraph may have been replaced since the field began.
                    if self.para.is_char_boundary(start) {
                        let inner = self.para.split_off(start);
                        self.para
                            .push_str(&format!("<a href=\"{}\">{inner}</a>", esc(&url)));
                    }
                }
            }
            Dest::FieldInst if self.stack.last().is_none_or(|p| p.dest != Dest::FieldInst) => {
                let inst = std::mem::take(&mut self.field_inst);
                let inst = inst.trim();
                if let Some(rest) = inst.strip_prefix("HYPERLINK") {
                    let rest = rest.trim();
                    let (url, anchor) = if let Some(r) = rest.strip_prefix("\\l") {
                        (r.trim().trim_matches('"').to_owned(), true)
                    } else {
                        (rest.split('"').nth(1).unwrap_or(rest).to_owned(), false)
                    };
                    if !url.is_empty() {
                        self.pending_link = Some(if anchor { format!("#{url}") } else { url });
                    }
                }
            }
            _ => {}
        }
    }

    fn run(&mut self) {
        while self.pos < self.data.len() {
            let c = self.data[self.pos];
            self.pos += 1;
            match c {
                b'{' => {
                    self.flush_bytes();
                    let st = self.stack.last().cloned().unwrap_or_else(State::initial);
                    let mut st = st;
                    // A new table entry inside the style sheet or font table.
                    if matches!(st.dest, Dest::StyleSheet | Dest::FontTable) {
                        self.entry.clear();
                        self.entry_heading = None;
                    }
                    if st.dest == Dest::Footnote {
                        st.dest = Dest::Body;
                        st.skip = false;
                    }
                    self.stack.push(st);
                    // "{\*\dest": an optional destination, skipped unless known.
                    if self.data[self.pos..].starts_with(b"\\*") {
                        self.pos += 2;
                        let start = self.pos + 1;
                        let end = start
                            + self.data[start.min(self.data.len())..]
                                .iter()
                                .take_while(|c| c.is_ascii_alphabetic())
                                .count();
                        let word =
                            std::str::from_utf8(&self.data[start.min(end)..end]).unwrap_or("");
                        if !matches!(word, "shppict" | "fldinst" | "bkmkstart" | "ud" | "upr") {
                            self.state().skip = true;
                            self.state().dest = Dest::Body;
                        }
                    }
                }
                b'}' => self.group_end(),
                b'\\' => {
                    let Some(&n) = self.data.get(self.pos) else {
                        break;
                    };
                    if n == b'\'' {
                        let hex = self.data.get(self.pos + 1..self.pos + 3);
                        self.pos += 3;
                        if let Some(v) = hex
                            .and_then(|h| std::str::from_utf8(h).ok())
                            .and_then(|h| u8::from_str_radix(h, 16).ok())
                        {
                            let st = self.state().clone();
                            if st.dest == Dest::Pict
                                || (st.skip
                                    && !matches!(st.dest, Dest::StyleSheet | Dest::FontTable))
                            {
                                continue;
                            }
                            if matches!(st.dest, Dest::StyleSheet | Dest::FontTable) {
                                self.entry.push(char::from(v));
                            } else {
                                self.byte_out(v);
                            }
                        }
                    } else if n.is_ascii_alphabetic() {
                        let start = self.pos;
                        while self.pos < self.data.len()
                            && self.data[self.pos].is_ascii_alphabetic()
                        {
                            self.pos += 1;
                        }
                        let word = std::str::from_utf8(&self.data[start..self.pos])
                            .unwrap_or("")
                            .to_owned();
                        let ns = self.pos;
                        if self.data.get(self.pos) == Some(&b'-') {
                            self.pos += 1;
                        }
                        while self.pos < self.data.len() && self.data[self.pos].is_ascii_digit() {
                            self.pos += 1;
                        }
                        let param = std::str::from_utf8(&self.data[ns..self.pos])
                            .ok()
                            .and_then(|s| s.parse::<i32>().ok());
                        if self.data.get(self.pos) == Some(&b' ') {
                            self.pos += 1;
                        }
                        self.flush_bytes();
                        self.control(&word, param);
                    } else {
                        self.pos += 1;
                        match n {
                            b'\\' | b'{' | b'}' => self.text_out(&char::from(n).to_string()),
                            b'~' => self.text_out("\u{a0}"),
                            b'-' => self.text_out("\u{ad}"),
                            b'_' => self.text_out("\u{2011}"),
                            b'\n' | b'\r' => self.end_paragraph(),
                            _ => {}
                        }
                    }
                }
                b'\r' | b'\n' => {}
                _ => {
                    let st = self.state().clone();
                    if st.dest == Dest::Pict {
                        self.pict.0.push(char::from(c));
                    } else if matches!(st.dest, Dest::StyleSheet | Dest::FontTable) {
                        self.entry.push(char::from(c));
                    } else if c >= 0x80 {
                        self.byte_out(c);
                    } else if !st.skip
                        || matches!(st.dest, Dest::Title | Dest::Author | Dest::FieldInst)
                    {
                        self.flush_bytes();
                        self.text_out(&char::from(c).to_string());
                    }
                }
            }
        }
        self.end_paragraph();
    }
}

/// Converts an RTF document to an EPUB 3. Text in legacy code pages other
/// than windows-1252 is decoded by `decode(label, bytes)`, where `label` is
/// a WHATWG encoding label (`"gbk"`, `"shift_jis"`, `"big5"`…).
#[must_use]
pub fn rtf_to_epub(bytes: &[u8], decode: &dyn Fn(&str, &[u8]) -> String) -> Vec<u8> {
    let mut p = Parser {
        data: bytes,
        pos: 0,
        decode,
        ansi: 1252,
        fonts: Vec::new(),
        heading_styles: Vec::new(),
        b: Builder::default(),
        para: String::new(),
        para_heading: None,
        para_center: false,
        run: String::new(),
        run_fmt: Format::default(),
        bytes: Vec::new(),
        bytes_cp: 1252,
        title: String::new(),
        author: String::new(),
        pict: (String::new(), ""),
        pictures: 0,
        notes: Vec::new(),
        note_depth: None,
        field_inst: String::new(),
        pending_link: None,
        link_start: None,
        saved_para: String::new(),
        default_lang: String::new(),
        stack: Vec::new(),
        entry: String::new(),
        entry_no: 0,
        entry_heading: None,
    };
    p.run();
    let mut b = p.b;
    // The language the text reads as, else the declared default.
    fumi_text::guess_language(&b.plain).clone_into(&mut b.language);
    if b.language.is_empty() {
        b.language = p.default_lang;
    }
    b.title = p.title.trim().to_owned();
    if !p.author.trim().is_empty() {
        b.authors.push(p.author.trim().to_owned());
    }
    b.finish().to_epub()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_pages_and_languages() {
        for (charset, label) in [
            (128, "shift_jis"),
            (129, "euc-kr"),
            (134, "gbk"),
            (136, "big5"),
            (161, "windows-1253"),
            (162, "windows-1254"),
            (177, "windows-1255"),
            (178, "windows-1256"),
            (186, "windows-1257"),
            (204, "windows-1251"),
            (222, "windows-874"),
            (238, "windows-1250"),
        ] {
            assert_eq!(codepage_label(charset_codepage(charset).unwrap()), label);
        }
        assert_eq!(charset_codepage(1), None);
        for (cp, label) in [
            (1258, "windows-1258"),
            (10000, "macintosh"),
            (65001, "utf-8"),
            (437, "windows-1252"),
        ] {
            assert_eq!(codepage_label(cp), label);
        }
        for (lcid, tag) in [
            (1033, "en-US"),
            (2057, "en-GB"),
            (3081, "en-AU"),
            (4105, "en-CA"),
            (2052, "zh-CN"),
            (1028, "zh-TW"),
            (3076, "zh-HK"),
            (4100, "zh-SG"),
            (1041, "ja"),
            (1042, "ko"),
            (1036, "fr"),
            (1031, "de"),
            (1034, "es"),
            (1040, "it"),
            (2070, "pt-PT"),
            (1046, "pt-BR"),
            (1043, "nl"),
            (1049, "ru"),
            (1045, "pl"),
            (1053, "sv"),
            (1035, "fi"),
            (1032, "el"),
            (0, ""),
        ] {
            assert_eq!(lcid_tag(lcid), tag);
        }
    }
}
