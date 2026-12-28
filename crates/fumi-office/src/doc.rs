//! Word 97-2003 (`.doc`) documents to EPUB.
//!
//! Follows Microsoft's published [MS-DOC] specification. Headings,
//! character formatting, tables, inline pictures, footnotes, endnotes, page
//! breaks and vertical text are kept.

use crate::Error;
use crate::builder::{Builder, Format, esc, strip_tags};
use crate::cfb::{Cfb, summary};

const SPRM_P_IN_TABLE: u16 = 0x2416;
const SPRM_P_TTP: u16 = 0x2417;
const SPRM_P_PAGE_BREAK_BEFORE: u16 = 0x2407;
const SPRM_P_OUT_LVL: u16 = 0x2640;
const SPRM_C_BOLD: u16 = 0x0835;
const SPRM_C_ITALIC: u16 = 0x0836;
const SPRM_C_STRIKE: u16 = 0x0837;
const SPRM_C_UNDERLINE: u16 = 0x2A3E;
const SPRM_C_ISS: u16 = 0x2A48;
const SPRM_C_VANISH: u16 = 0x083C;
const SPRM_C_DELETED: u16 = 0x0800;
const SPRM_C_SPEC: u16 = 0x0855;
const SPRM_C_PIC_LOCATION: u16 = 0x6A03;
const SPRM_S_TEXT_FLOW: u16 = 0x5033;

fn u16_at(d: &[u8], at: usize) -> u16 {
    d.get(at..at + 2)
        .map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))
}

fn u32_at(d: &[u8], at: usize) -> u32 {
    d.get(at..at + 4)
        .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn slice(d: &[u8], at: usize, len: usize) -> &[u8] {
    d.get(at..at.saturating_add(len)).unwrap_or(&[])
}

/// Each `(opcode, operand)` of a list of property modifiers.
fn sprms(mut d: &[u8]) -> impl Iterator<Item = (u16, &[u8])> {
    std::iter::from_fn(move || {
        if d.len() < 2 {
            return None;
        }
        let op = u16_at(d, 0);
        let (skip, len) = match op >> 13 {
            0 | 1 => (0, 1),
            2 | 4 | 5 => (0, 2),
            3 => (0, 4),
            7 => (0, 3),
            // Variable: a length byte, or two for the table definition.
            _ if op == 0xD608 => (2, usize::from(u16_at(d, 2)).saturating_sub(1)),
            _ => (1, usize::from(d.get(2).copied().unwrap_or(0))),
        };
        let operand = d.get(2 + skip..2 + skip + len)?;
        d = &d[2 + skip + len..];
        Some((op, operand))
    })
}

/// A run of bytes of the document stream and the properties that apply.
struct Run<'a> {
    start: u32,
    end: u32,
    grpprl: &'a [u8],
    /// The paragraph's style index (paragraph runs only).
    style: u16,
}

fn find<'r, 'a>(runs: &'r [Run<'a>], fc: u32) -> Option<&'r Run<'a>> {
    let i = runs.partition_point(|r| r.start <= fc).checked_sub(1)?;
    runs.get(i).filter(|r| fc < r.end)
}

/// The runs listed by a bin table (`PlcfBte…`) at `table`, whose pages of
/// properties are in the document stream.
fn runs<'a>(word: &'a [u8], table: &[u8], paragraphs: bool) -> Vec<Run<'a>> {
    let count = table.len().saturating_sub(4) / 8;
    let mut out = Vec::new();
    for i in 0..count {
        let page = u32_at(table, 4 * (count + 1) + 4 * i) as usize & 0x3F_FFFF;
        let page = slice(word, page * 512, 512);
        let Some(&n) = page.get(511) else { continue };
        let n = usize::from(n);
        let entry = if paragraphs { 13 } else { 1 };
        if 4 * (n + 1) + entry * n > 511 {
            continue;
        }
        for k in 0..n {
            let at = usize::from(page[4 * (n + 1) + entry * k]) * 2;
            let (mut grpprl, mut style): (&[u8], u16) = (&[], 0);
            if at != 0 && at < 511 {
                if paragraphs {
                    let mut cb = usize::from(page[at]);
                    let mut start = at + 1;
                    let len = if cb == 0 {
                        cb = usize::from(page[at + 1]);
                        start += 1;
                        2 * cb
                    } else {
                        (2 * cb).saturating_sub(1)
                    };
                    let data = slice(page, start, len.min(511_usize.saturating_sub(start)));
                    style = u16_at(data, 0);
                    grpprl = data.get(2..).unwrap_or(&[]);
                } else {
                    let len = usize::from(page[at]);
                    grpprl = slice(page, at + 1, len.min(510 - at));
                }
            }
            out.push(Run {
                start: u32_at(page, 4 * k),
                end: u32_at(page, 4 * k + 4),
                grpprl,
                style,
            });
        }
    }
    out.sort_by_key(|r| r.start);
    out
}

/// The built-in style identifier of each style of the style sheet.
fn style_ids(stsh: &[u8]) -> Vec<u16> {
    let header = usize::from(u16_at(stsh, 0));
    let count = usize::from(u16_at(stsh, 2));
    let mut at = 2 + header;
    let mut out = Vec::new();
    for _ in 0..count {
        if at + 2 > stsh.len() {
            break;
        }
        let len = usize::from(u16_at(stsh, at));
        out.push(if len >= 2 {
            u16_at(stsh, at + 2) & 0x0FFF
        } else {
            0x0FFF
        });
        at += 2 + len + (len & 1);
    }
    out
}

struct Char {
    code: u16,
    /// Where it is in the document stream, for finding its properties.
    fc: u32,
}

/// The text of the document, in order, from the piece table.
fn text(word: &[u8], clx: &[u8]) -> Option<Vec<Char>> {
    let mut at = 0;
    while clx.get(at) == Some(&1) {
        at += 3 + usize::from(u16_at(clx, at + 1));
    }
    if clx.get(at) != Some(&2) {
        return None;
    }
    let plc = slice(clx, at + 5, u32_at(clx, at + 1) as usize);
    let count = plc.len().checked_sub(4)? / 12;
    let mut out = Vec::new();
    for i in 0..count {
        let cps = u32_at(plc, 4 * (i + 1)).checked_sub(u32_at(plc, 4 * i))? as usize;
        let fc = u32_at(plc, 4 * (count + 1) + 8 * i + 2);
        // No file holds more characters than bytes.
        if out.len() + cps > word.len() {
            return None;
        }
        if fc & 0x4000_0000 != 0 {
            let start = (fc & 0x3FFF_FFFF) / 2;
            for k in 0..cps {
                let b = *word.get(start as usize + k)?;
                out.push(Char {
                    code: cp1252(b),
                    fc: start + k as u32,
                });
            }
        } else {
            for k in 0..cps {
                let at = fc as usize + 2 * k;
                word.get(at..at + 2)?;
                out.push(Char {
                    code: u16_at(word, at),
                    fc: at as u32,
                });
            }
        }
    }
    Some(out)
}

/// The character a byte of an 8-bit piece stands for.
fn cp1252(b: u8) -> u16 {
    const HIGH: [u16; 32] = [
        0x20AC, 0x81, 0x201A, 0x192, 0x201E, 0x2026, 0x2020, 0x2021, 0x2C6, 0x2030, 0x160, 0x2039,
        0x152, 0x8D, 0x17D, 0x8F, 0x90, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014,
        0x2DC, 0x2122, 0x161, 0x203A, 0x153, 0x9D, 0x17E, 0x178,
    ];
    match b {
        0x80..=0x9F => HIGH[usize::from(b - 0x80)],
        _ => u16::from(b),
    }
}

/// The picture at `at` in the `Data` stream: the first PNG or JPEG among its
/// drawing records.
fn picture(data: &[u8], at: usize) -> Option<(&'static str, Vec<u8>)> {
    let size = u32_at(data, at) as usize;
    let header = usize::from(u16_at(data, at + 4));
    let body = slice(data, at + header, size.checked_sub(header)?);
    blip(body, 0)
}

fn blip(mut d: &[u8], depth: usize) -> Option<(&'static str, Vec<u8>)> {
    while d.len() >= 8 {
        let (ver_instance, kind) = (u16_at(d, 0), u16_at(d, 2));
        let len = (u32_at(d, 4) as usize).min(d.len() - 8);
        let body = &d[8..8 + len];
        let found = match kind {
            // A blip store entry: a fixed header, then the blip.
            0xF007 if depth < 4 => blip(body.get(36..).unwrap_or(&[]), depth + 1),
            0xF01D | 0xF01E => {
                // One or two 16-byte digests and a tag byte precede the image.
                let skip = if (ver_instance >> 4) & 1 != 0 { 33 } else { 17 };
                let ext = if kind == 0xF01E { "png" } else { "jpg" };
                body.get(skip..).map(|b| (ext, b.to_vec()))
            }
            _ if ver_instance & 0xF == 0xF && depth < 4 => blip(body, depth + 1),
            _ => None,
        };
        if found.is_some() {
            return found;
        }
        d = &d[8 + len..];
    }
    None
}

/// Whether a compound file is a Word document.
pub(crate) fn is_doc_cfb(cfb: &Cfb<'_>) -> bool {
    cfb.contains("WordDocument")
}

struct Converter<'a> {
    b: Builder,
    chars: Vec<Char>,
    chpx: Vec<Run<'a>>,
    papx: Vec<Run<'a>>,
    /// Style index → built-in style identifier.
    styles: Vec<u16>,
    data: &'a [u8],
    /// Character ranges of footnotes then endnotes, and the positions that
    /// refer to them.
    notes: Vec<(u32, usize, usize)>,
    pictures: usize,
}

#[derive(Default)]
struct Table {
    rows: String,
    cells: String,
    cell: String,
}

impl Table {
    fn end_cell(&mut self) {
        self.cells.push_str("<td>");
        self.cells.push_str(&self.cell);
        self.cells.push_str("</td>");
        self.cell.clear();
    }

    fn end_row(&mut self) {
        self.rows.push_str("<tr>");
        self.rows.push_str(&self.cells);
        self.rows.push_str("</tr>");
        self.cells.clear();
    }

    fn finish(mut self) -> Option<String> {
        if !self.cell.is_empty() {
            self.end_cell();
        }
        if !self.cells.is_empty() {
            self.end_row();
        }
        (!self.rows.is_empty()).then(|| format!("<table>{}</table>", self.rows))
    }
}

impl Converter<'_> {
    /// The formatting of the character at `fc`, and whether it is hidden or
    /// special, and the picture it may stand for.
    fn properties(&self, fc: u32) -> (Format, bool, bool, Option<u32>) {
        let mut f = Format::default();
        let (mut hidden, mut special, mut picture) = (false, false, None);
        if let Some(run) = find(&self.chpx, fc) {
            for (op, v) in sprms(run.grpprl) {
                let on = v[0] == 1 || v[0] == 129;
                match op {
                    SPRM_C_BOLD => f.bold = on,
                    SPRM_C_ITALIC => f.italic = on,
                    SPRM_C_STRIKE => f.strike = on,
                    SPRM_C_UNDERLINE => f.underline = v[0] != 0,
                    SPRM_C_ISS => {
                        f.sup = v[0] == 1;
                        f.sub = v[0] == 2;
                    }
                    SPRM_C_VANISH | SPRM_C_DELETED => hidden |= on,
                    SPRM_C_SPEC => special = on,
                    SPRM_C_PIC_LOCATION => picture = Some(u32_at(v, 0)),
                    _ => {}
                }
            }
        }
        (f, hidden, special, picture)
    }

    /// Writes the characters `from..to` as paragraphs and tables: to `out`,
    /// or to the builder when it is `None`.
    fn story(&mut self, from: usize, to: usize, mut out: Option<&mut String>, depth: usize) {
        let to = to.min(self.chars.len());
        let mut table = Table::default();
        let mut line = String::new();
        let mut run = String::new();
        let mut format = Format::default();
        // Field instructions are skipped, their results kept: one entry per
        // open field, true while inside its instructions.
        let mut fields: Vec<bool> = Vec::new();
        let mut page_break = false;
        let mut i = from;
        while i < to {
            let (code, fc) = (self.chars[i].code, self.chars[i].fc);
            i += 1;
            match code {
                19 => {
                    fields.push(true);
                    continue;
                }
                20 => {
                    if let Some(f) = fields.last_mut() {
                        *f = false;
                    }
                    continue;
                }
                21 => {
                    fields.pop();
                    continue;
                }
                13 | 7 | 12 => {}
                _ if fields.contains(&true) => continue,
                _ => {}
            }
            if matches!(code, 13 | 7 | 12) {
                line.push_str(&format.wrap(&run));
                run.clear();
                // A paragraph's properties are those of its mark.
                let (mut in_table, mut row_end, mut level, mut break_before) =
                    (false, false, 0, false);
                if let Some(p) = find(&self.papx, fc) {
                    let style = self.styles.get(usize::from(p.style)).copied();
                    if let Some(s @ 1..=9) = style {
                        level = s as u8;
                    }
                    for (op, v) in sprms(p.grpprl) {
                        match op {
                            SPRM_P_IN_TABLE => in_table = v[0] != 0,
                            SPRM_P_TTP => row_end = v[0] != 0,
                            SPRM_P_PAGE_BREAK_BEFORE => break_before = v[0] != 0,
                            SPRM_P_OUT_LVL if v[0] < 6 => level = v[0] + 1,
                            _ => {}
                        }
                    }
                }
                let text = std::mem::take(&mut line);
                if in_table {
                    if row_end {
                        table.end_row();
                    } else {
                        if !text.is_empty() {
                            table.cell.push_str(&format!("<p>{text}</p>"));
                        }
                        if code == 7 {
                            table.end_cell();
                        }
                    }
                    continue;
                }
                if let Some(t) = std::mem::take(&mut table).finish() {
                    match out.as_deref_mut() {
                        Some(o) => o.push_str(&t),
                        None => self.b.block(&t),
                    }
                }
                if (break_before || page_break) && out.is_none() {
                    self.b.page_break();
                }
                // A section or page break ends its paragraph too.
                page_break = code == 12;
                if text.trim().is_empty() {
                    continue;
                }
                match out.as_deref_mut() {
                    Some(o) => o.push_str(&format!("<p>{text}</p>")),
                    None if level > 0 => {
                        let label = strip_tags(&text);
                        self.b.heading(level, &text, &label);
                    }
                    None => self.b.block(&format!("<p>{text}</p>")),
                }
                continue;
            }
            let (f, hidden, special, pic) = self.properties(fc);
            if hidden {
                continue;
            }
            if f != format {
                line.push_str(&format.wrap(&run));
                run.clear();
                format = f;
            }
            match code {
                9 => run.push('\u{3000}'),
                11 => run.push_str("<br/>"),
                14 => page_break = true,
                30 => run.push('-'),
                31 => {}
                1 if special => {
                    if let Some(img) = pic.and_then(|at| self.image(at as usize)) {
                        run.push_str(&img);
                    }
                }
                // A footnote or endnote reference mark.
                2 if special => {
                    let note = self.notes.iter().position(|n| n.0 as usize == i - 1);
                    if let Some(n) = note
                        && depth == 0
                    {
                        let (_, a, b) = self.notes[n];
                        let mut body = String::new();
                        self.story(a, b, Some(&mut body), depth + 1);
                        let link =
                            self.b
                                .note(&format!("fn{}", n + 1), &(n + 1).to_string(), &body);
                        run.push_str(&link);
                    }
                }
                _ if code < 32 => {}
                _ => {
                    // Join surrogate pairs.
                    let mut units = vec![code];
                    if (0xD800..0xDC00).contains(&code) && i < to {
                        units.push(self.chars[i].code);
                        i += 1;
                    }
                    let s = String::from_utf16_lossy(&units);
                    self.b.plain.push_str(&s);
                    run.push_str(&esc(&s));
                }
            }
        }
        line.push_str(&format.wrap(&run));
        let table = table.finish();
        match out {
            Some(o) => {
                o.extend(table);
                if !line.trim().is_empty() {
                    o.push_str(&format!("<p>{line}</p>"));
                }
            }
            None => {
                if let Some(t) = table {
                    self.b.block(&t);
                }
                if !line.trim().is_empty() {
                    self.b.block(&format!("<p>{line}</p>"));
                }
            }
        }
    }

    fn image(&mut self, at: usize) -> Option<String> {
        let (ext, data) = picture(self.data, at)?;
        self.pictures += 1;
        let path = self
            .b
            .resource(&format!("images/{}.{ext}", self.pictures), data);
        Some(format!("<img src=\"{path}\" alt=\"\"/>"))
    }
}

/// Converts a Word 97-2003 document to an EPUB 3. Document properties in
/// legacy encodings are decoded by `decode(label, bytes)`.
pub fn doc_to_epub(bytes: &[u8], decode: &dyn Fn(&str, &[u8]) -> String) -> Result<Vec<u8>, Error> {
    let cfb = Cfb::open(bytes).ok_or(Error::Missing("the compound file"))?;
    let word = cfb
        .stream("WordDocument")
        .ok_or(Error::Missing("WordDocument"))?;
    if u16_at(&word, 0) != 0xA5EC || u16_at(&word, 2) < 0x00C0 {
        return Err(Error::Protected(
            "it was saved by Word 95 or earlier, which is not supported",
        ));
    }
    let flags = u16_at(&word, 10);
    if flags & 0x0100 != 0 {
        return Err(Error::Protected("it is password protected"));
    }
    let table = cfb
        .stream(if flags & 0x0200 != 0 {
            "1Table"
        } else {
            "0Table"
        })
        .ok_or(Error::Missing("the table stream"))?;
    let data = cfb.stream("Data").unwrap_or_default();

    // The file information block: its counted arrays of words, longs and
    // (offset, length) pairs into the table stream.
    let rg_w = 34;
    let rg_lw = rg_w + 2 * usize::from(u16_at(&word, 32)) + 2;
    let pairs = rg_lw + 4 * usize::from(u16_at(&word, rg_lw - 2)) + 2;
    let part = |i: usize| {
        let at = pairs + 8 * i;
        slice(
            &table,
            u32_at(&word, at) as usize,
            u32_at(&word, at + 4) as usize,
        )
    };
    let count = |i: usize| u32_at(&word, rg_lw + 4 * i) as usize;
    let (body, footnotes) = (count(3), count(4));
    let endnote_base = body + footnotes + count(5) + count(7);

    let chars = text(&word, part(33)).ok_or(Error::Missing("the piece table"))?;
    let mut notes = Vec::new();
    for (refs, ranges, base) in [(part(2), part(3), body), (part(46), part(47), endnote_base)] {
        let n = refs.len().saturating_sub(4) / 6;
        for i in 0..n {
            notes.push((
                u32_at(refs, 4 * i),
                base.saturating_add(u32_at(ranges, 4 * i) as usize),
                base.saturating_add(u32_at(ranges, 4 * (i + 1)) as usize),
            ));
        }
    }

    // Vertical text is a property of the first section.
    let sections = part(6);
    let mut vertical = false;
    if sections.len() >= 16 {
        let n = (sections.len() - 4) / 16;
        let at = u32_at(sections, 4 * (n + 1) + 2) as usize;
        if at != 0xFFFF_FFFF {
            let grpprl = slice(&word, at + 2, usize::from(u16_at(&word, at)));
            vertical = sprms(grpprl).any(|(op, v)| op == SPRM_S_TEXT_FLOW && matches!(v[0], 1 | 5));
        }
    }

    let mut builder = Builder::default();
    builder.vertical = vertical;
    let mut c = Converter {
        b: builder,
        chars,
        chpx: runs(&word, part(12), false),
        papx: runs(&word, part(13), true),
        styles: style_ids(part(1)),
        data: &data,
        notes,
        pictures: 0,
    };
    if let Some(s) = cfb.stream("\u{5}SummaryInformation") {
        let (title, author) = summary(&s, decode);
        c.b.title = title;
        if !author.is_empty() {
            c.b.authors.push(author);
        }
    }
    c.story(0, body, None, 0);
    Ok(c.b.finish().to_epub())
}
