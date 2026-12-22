//! Turning the characters of a page into glyphs, separators and boxes.

use harumi::TextChar;

use crate::Glyph;

/// Glyphs with their boxes as page fractions and the separators between
/// them, from harumi's characters (page-local points, origin bottom-left).
pub(crate) fn to_glyphs(chars: &[TextChar], (pw, ph): (f32, f32)) -> Vec<Glyph> {
    let pw = pw.max(1.0);
    let ph = ph.max(1.0);
    let mut out: Vec<Glyph> = Vec::with_capacity(chars.len());
    let mut prev: Option<&TextChar> = None;
    for c in chars {
        if c.text.is_empty() {
            continue;
        }
        let sep = match prev {
            None => "",
            Some(p) => separator(p, c),
        };
        let [x, top, w, h] = c.bbox_top_left(ph);
        out.push(Glyph {
            sep,
            text: c.text.clone(),
            rect: [x / pw, top / ph, w / pw, h / ph],
            vertical: c.vertical,
        });
        prev = Some(c);
    }
    out
}

/// What separates glyph `b` from the glyph `a` before it: nothing, a word
/// space (a gap of more than 0.15 em, or 1 em between CJK characters) or a
/// line break (`b` is not on `a`'s line, or goes back along it).
fn separator(a: &TextChar, b: &TextChar) -> &'static str {
    let size = a.font_size.max(b.font_size).max(1.0);
    let (sin, cos) = a.rotation_degrees.to_radians().sin_cos();
    let dx = b.origin[0] - a.origin[0];
    let dy = b.origin[1] - a.origin[1];
    let along = dx * cos + dy * sin;
    let across = -dx * sin + dy * cos;
    if a.vertical != b.vertical
        || (a.rotation_degrees - b.rotation_degrees).abs() > 1.0
        || across.abs() > 0.5 * size
        || along < -0.5 * size
    {
        return "\n";
    }
    let space = |t: &str| t.chars().all(char::is_whitespace);
    if space(&a.text) || space(&b.text) {
        return "";
    }
    let gap = along - a.advance;
    let cjk = |t: &str| t.chars().any(is_cjk);
    let em = if cjk(&a.text) && cjk(&b.text) {
        1.0
    } else {
        0.15
    };
    if gap > em * size { " " } else { "" }
}

fn is_cjk(c: char) -> bool {
    matches!(c as u32,
        0x1100..=0x11FF | 0x2E80..=0x9FFF | 0xA960..=0xA97F | 0xAC00..=0xD7FF
        | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFFEF | 0x20000..=0x3FFFF)
}

/// Rectangles covering glyphs `from..=to`: one box per line.
pub(crate) fn span_rects(glyphs: &[Glyph], from: usize, to: usize) -> Vec<[f32; 4]> {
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
