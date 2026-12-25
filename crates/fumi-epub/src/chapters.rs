//! A table of contents for books whose own lists no chapters: Project
//! Gutenberg's EPUBs made from plain text (most of its Chinese and Japanese
//! books) carry a navigation document with only the licence in it, while the
//! chapter lines (`第一回　…`, `學而第一`, `CHAPTER I.`) are paragraphs.

use fumi_core::zip::ZipArchive;

use crate::{NavPoint, Package};

/// CJK numerals in chapter numbers.
const NUMERALS: &str = "〇一二三四五六七八九十百千万萬零两兩壹贰貳叁參肆伍陆陸柒捌玖拾佰仟廿卅0123456789０１２３４５６７８９";

/// Whether a line is a CJK chapter heading (`第十二回　…`, `第三章`,
/// `學而第一`); `alone` also requires the chapter number to stand apart
/// from what follows (`第四回` but not the prose `第四回中既將…`). Kept small:
/// this module is in the core WASM, and other books list their chapters.
fn is_chapter(line: &str, alone: bool) -> bool {
    let t = line.trim().trim_start_matches('\u{3000}');
    if t.is_empty() || t.chars().count() > 35 {
        return false;
    }
    if let Some(rest) = t.strip_prefix('第') {
        let mut c = rest.chars();
        let mut n = 0;
        let mut unit = None;
        for ch in c.by_ref() {
            if NUMERALS.contains(ch) {
                n += 1;
            } else {
                unit = Some(ch);
                break;
            }
        }
        let unit_ok = unit.is_some_and(|u| "回章节節卷巻部篇冊册集话話幕折则則".contains(u));
        return (1..=8).contains(&n)
            && unit_ok
            && (!alone
                || c.next()
                    .is_none_or(|x| x.is_whitespace() || "：:・·".contains(x)));
    }
    // 學而第一: a short name of ideographs, then 第 and a number.
    if let Some((name, number)) = t.rsplit_once('第') {
        let k = name.chars().count();
        return (1..=6).contains(&k)
            && name.chars().all(|c| ('\u{3400}'..='\u{9FFF}').contains(&c))
            && !number.is_empty()
            && number.chars().count() <= 4
            && number.chars().all(|c| NUMERALS.contains(c));
    }
    false
}

/// At most this many chapters are listed.
const MAX: usize = 2000;

/// The most text searched for chapters: a spine can name one large document
/// over and over.
const MAX_BYTES: usize = 64 << 20;

/// Whether the book's contents list no chapters of the book itself: none, or
/// only Project Gutenberg's licence and header.
pub(crate) fn is_trivial(toc: &[NavPoint]) -> bool {
    fn count(points: &[NavPoint]) -> usize {
        points
            .iter()
            .map(|p| {
                let boilerplate = p.href.contains("pg-footer")
                    || p.href.contains("pg-header")
                    || p.label.contains("PROJECT GUTENBERG");
                usize::from(!boilerplate) + count(&p.children)
            })
            .sum()
    }
    count(toc) < 2
}

/// Anchors to insert into a content document: `(byte offset, id)`, in order.
pub(crate) type Anchors = Vec<(usize, String)>;

/// Chapter headings found in the spine's documents: elements with an `id`
/// whose whole text reads as a chapter heading, and chapter lines inside
/// paragraphs (which get an anchor of their own, see [`insert`]). Empty when
/// fewer than two are found.
pub(crate) fn find<D: AsRef<[u8]>>(
    archive: &ZipArchive<D>,
    package: &Package,
) -> (Vec<NavPoint>, Vec<(String, Anchors)>) {
    let mut out: Vec<NavPoint> = Vec::new();
    let mut anchors: Vec<(String, Anchors)> = Vec::new();
    let mut room = MAX_BYTES;
    for item in &package.spine {
        let Some(m) = package.manifest.get(item.manifest) else {
            continue;
        };
        if !m.media_type.contains("html") {
            continue;
        }
        let Ok(text) = archive.read_to_string(&m.path) else {
            continue;
        };
        let Some(left) = room.checked_sub(text.len()) else {
            break;
        };
        room = left;
        let mut here = Anchors::new();
        scan(&text, &m.path, &mut out, &mut here);
        if !here.is_empty() {
            anchors.push((m.path.clone(), here));
        }
        if out.len() >= MAX {
            break;
        }
    }
    if out.len() < 2 {
        (Vec::new(), Vec::new())
    } else {
        (out, anchors)
    }
}

/// A content document with its chapter anchors inserted.
pub(crate) fn insert(doc: &str, anchors: &Anchors) -> String {
    let mut out = String::with_capacity(doc.len() + anchors.len() * 32);
    let mut at = 0;
    for (pos, id) in anchors {
        if *pos < at || *pos > doc.len() || !doc.is_char_boundary(*pos) {
            continue;
        }
        out.push_str(&doc[at..*pos]);
        out.push_str("<span id=\"");
        out.push_str(id);
        out.push_str("\"></span>");
        at = *pos;
    }
    out.push_str(&doc[at..]);
    out
}

/// Finds `<p id="…">第一回　…</p>`, `<h2 id="…">…</h2>` and the like, and
/// chapter lines inside a paragraph of hard-wrapped text.
fn scan(doc: &str, path: &str, out: &mut Vec<NavPoint>, anchors: &mut Anchors) {
    let mut rest = doc;
    let mut offset = 0;
    // Bytes that may still be searched for closing tags: without a limit,
    // unclosed ones would each search the rest of the document.
    let mut budget = doc.len().saturating_mul(32).saturating_add(1 << 16);
    while let Some(lt) = rest.find('<') {
        let at = offset + lt;
        let tail = &doc[at..];
        offset = at + 1;
        rest = &doc[offset..];
        let name_len = tail[1..]
            .bytes()
            .take_while(u8::is_ascii_alphanumeric)
            .count();
        let name = &tail[1..=name_len];
        if !matches!(name, "p" | "h1" | "h2" | "h3" | "h4" | "div") {
            continue;
        }
        let Some(gt) = tail.find('>') else {
            break;
        };
        let tag = &tail[..=gt];
        let close = format!("</{name}>");
        let end = tail[gt + 1..].find(&close);
        let Some(left) = budget.checked_sub(gt + end.unwrap_or(tail.len() - gt)) else {
            break;
        };
        budget = left;
        let Some(end) = end else {
            continue;
        };
        let inner_at = at + gt + 1;
        let inner = &tail[gt + 1..gt + 1 + end];
        if inner.contains("<p") || inner.contains("<div") {
            continue;
        }
        // The whole element is a heading.
        if inner.len() <= 400
            && let Some(id) = id_of(tag)
        {
            let label = text_of(inner);
            let label = label.trim();
            if !label.is_empty() && is_chapter(label, false) {
                out.push(NavPoint {
                    label: label.to_owned(),
                    href: format!("{path}#{id}"),
                    children: Vec::new(),
                });
                if out.len() >= MAX {
                    return;
                }
                continue;
            }
        }
        // Chapter lines inside a paragraph of wrapped lines.
        if name != "p" || !inner.contains('\n') {
            continue;
        }
        let mut line_at = 0;
        let lines: Vec<&str> = inner.split('\n').collect();
        for (k, line) in lines.iter().enumerate() {
            let start = line_at;
            line_at += line.len() + 1;
            let text = text_of(line);
            if text.is_empty() || !is_chapter(&text, true) || line.contains('<') {
                continue;
            }
            // Not a contents list: the lines around are no headings.
            let neighbour = |j: Option<usize>| {
                j.and_then(|j| lines.get(j))
                    .is_some_and(|l| is_chapter(&text_of(l), false))
            };
            if neighbour(k.checked_sub(1)) || neighbour(Some(k + 1)) {
                continue;
            }
            let lead = line.len() - line.trim_start().len();
            let id = format!("fumi-ch-{}", out.len() + 1);
            anchors.push((inner_at + start + lead, id.clone()));
            let mut label = text.clone();
            if label.chars().count() <= 6
                && let Some(title) = title_after(&doc[inner_at + start + line.len()..])
            {
                label.push('\u{3000}');
                label.push_str(&title);
            }
            out.push(NavPoint {
                label,
                href: format!("{path}#{id}"),
                children: Vec::new(),
            });
            if out.len() >= MAX {
                return;
            }
        }
    }
}

/// The title line after a bare chapter number (`第四回`, then a rule, then
/// `薄命女偏逢薄命郎　葫蘆僧亂判葫蘆案`), if one follows closely.
fn title_after(rest: &str) -> Option<String> {
    let mut plain = String::new();
    let mut in_tag = false;
    for c in rest.chars().take(600) {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => plain.push(c),
            _ => {}
        }
    }
    for line in plain.lines().skip(1).take(8) {
        let t = line.trim().trim_matches('\u{3000}');
        if t.is_empty()
            || t.chars()
                .all(|c| matches!(c, '-' | '—' | '=' | '_' | '－' | '＝'))
        {
            continue;
        }
        let ok = t.chars().count() <= 25
            && !is_chapter(t, false)
            && !t.contains(['。', '．', '，', '、', '「', '“', '.', ',']);
        return ok.then(|| t.to_owned());
    }
    None
}

fn id_of(tag: &str) -> Option<&str> {
    let mut from = 0;
    while let Some(p) = tag[from..].find("id=") {
        let at = from + p;
        from = at + 3;
        if !tag[..at].ends_with([' ', '\t', '\n', '\r']) {
            continue;
        }
        let q = tag[from..].chars().next()?;
        if q != '"' && q != '\'' {
            return None;
        }
        let v = &tag[from + 1..];
        return v.find(q).map(|e| &v[..e]);
    }
    None
}

/// The text of an XHTML fragment: tags dropped, a few entities decoded,
/// white space collapsed.
fn text_of(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    let out = out
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&#160;", " ")
        .replace("&nbsp;", " ");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod scan_tests {
    use super::*;

    #[test]
    fn unclosed_tags_are_scanned_once() {
        // Quadratic work here would not finish.
        for tag in ["<div>", "<h1>", "<p>", "<p "] {
            let (mut out, mut anchors) = (Vec::new(), Anchors::new());
            scan(&tag.repeat(200_000), "a.xhtml", &mut out, &mut anchors);
            assert!(out.is_empty());
        }
    }
}
