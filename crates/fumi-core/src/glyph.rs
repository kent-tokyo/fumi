//! Text laid out on a page image (PDF, DjVu): glyphs with their boxes, for
//! search, selection and highlights.

use crate::json::string;
use crate::search;

/// One glyph of a page's text.
#[derive(Debug, Clone, PartialEq)]
pub struct Glyph {
    /// What comes between the previous glyph and this one in the page's
    /// text: `""`, a word space `" "` or a line break `"\n"`.
    pub sep: &'static str,
    /// Its text: usually one character (a ligature gives its letters).
    pub text: String,
    /// Its box as fractions of the page: `[left, top, width, height]`,
    /// origin top-left.
    pub rect: [f32; 4],
    /// Set for glyphs of vertical writing.
    pub vertical: bool,
}

/// The text of `glyphs`, with their separators.
#[must_use]
pub fn text(glyphs: &[Glyph]) -> String {
    let mut out = String::new();
    for g in glyphs {
        out.push_str(g.sep);
        out.push_str(&g.text);
    }
    out
}

/// Rectangles of the matches of `query` among `glyphs`: one per line a match
/// runs over.
#[must_use]
pub fn match_rects(glyphs: &[Glyph], query: &str) -> Vec<[f32; 4]> {
    let needle: Vec<char> = query.chars().map(search::fold).collect();
    if needle.is_empty() {
        return Vec::new();
    }
    // Every character of the page text with the glyph it belongs to (none
    // for separators).
    let mut chars = Vec::new();
    for (gi, g) in glyphs.iter().enumerate() {
        chars.extend(g.sep.chars().map(|c| (search::fold(c), None)));
        chars.extend(g.text.chars().map(|c| (search::fold(c), Some(gi))));
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i + needle.len() <= chars.len() {
        let window = &chars[i..i + needle.len()];
        if window.iter().zip(&needle).all(|(a, b)| a.0 == *b) {
            let mut first = None;
            let mut last = None;
            for gi in window.iter().filter_map(|c| c.1) {
                first.get_or_insert(gi);
                last = Some(gi);
            }
            if let (Some(a), Some(b)) = (first, last) {
                out.extend(boxes(glyphs, a, b));
            }
            i += needle.len();
        } else {
            i += 1;
        }
    }
    out
}

/// Rectangles covering glyphs `from..=to`, one per line.
#[must_use]
pub fn span_rects(glyphs: &[Glyph], from: usize, to: usize) -> Vec<[f32; 4]> {
    if glyphs.is_empty() {
        return Vec::new();
    }
    let to = to.min(glyphs.len() - 1);
    if from > to {
        return Vec::new();
    }
    boxes(glyphs, from, to)
}

fn boxes(glyphs: &[Glyph], from: usize, to: usize) -> Vec<[f32; 4]> {
    let mut out: Vec<[f32; 4]> = Vec::new();
    let mut cur: Option<[f32; 4]> = None;
    for (i, g) in glyphs.iter().enumerate().take(to + 1).skip(from) {
        let [x, y, w, h] = g.rect;
        let (x1, y1) = (x + w, y + h);
        cur = Some(match cur {
            Some([cx, cy, cw, ch]) if i > from && g.sep != "\n" => {
                let (l, t) = (cx.min(x), cy.min(y));
                [l, t, (cx + cw).max(x1) - l, (cy + ch).max(y1) - t]
            }
            Some(r) => {
                out.push(r);
                g.rect
            }
            None => g.rect,
        });
    }
    out.extend(cur);
    out
}

/// The text of glyphs `from..=to`.
#[must_use]
pub fn span_text(glyphs: &[Glyph], from: usize, to: usize) -> String {
    let mut out = String::new();
    for (i, g) in glyphs
        .iter()
        .enumerate()
        .take(to.saturating_add(1))
        .skip(from)
    {
        if i > from {
            out.push_str(g.sep);
        }
        out.push_str(&g.text);
    }
    out
}

/// The text layer as JSON: `{"text": [..], "sep": "..", "vertical": [..]}`,
/// one entry per glyph (`sep` has one character per glyph: `_` for none, ` `
/// for a word space, `n` for a line break).
#[must_use]
pub fn json(glyphs: &[Glyph]) -> String {
    let mut out = String::from("{\"text\":[");
    for (i, g) in glyphs.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        string(&mut out, &g.text);
    }
    out.push_str("],\"sep\":\"");
    for g in glyphs {
        out.push(match g.sep {
            " " => ' ',
            "\n" => 'n',
            _ => '_',
        });
    }
    out.push_str("\",\"vertical\":[");
    for (i, g) in glyphs.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push(if g.vertical { '1' } else { '0' });
    }
    out.push_str("]}");
    out
}
