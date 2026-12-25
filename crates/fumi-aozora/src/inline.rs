//! Single-line parser for Aozora Bunko notation.

use std::fmt::Write as _;

/// A layout instruction that spans lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Directive {
    PageBreak,
    BlockIndent {
        first: u32,
        rest: u32,
    },
    BlockIndentEnd,
    BlockAlignEnd(u32),
    BlockAlignEndEnd,
    /// `ここから太字` … `ここで太字終わり`: a `<div>` of this class.
    Div(&'static str),
    DivEnd,
}

/// The result of parsing one line.
#[derive(Debug, Default)]
pub(crate) struct Line {
    pub html: String,
    /// `(level, inner html, plain text)` when the whole line is a heading.
    pub heading: Option<(u8, String, String)>,
    pub indent: Option<u32>,
    pub align_end: Option<u32>,
    pub before: Vec<Directive>,
    pub after: Vec<Directive>,
    /// The line held nothing but annotations that produce no text.
    pub only_directives: bool,
    pub warnings: Vec<String>,
    pub images: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Style {
    tag: &'static str,
    class: &'static str,
    heading: Option<u8>,
}

#[derive(Debug)]
enum Node {
    Text(String),
    Ruby {
        base: String,
        rt: String,
        left: bool,
    },
    Wrap {
        style: Style,
        left: bool,
        children: Vec<Node>,
        /// Levels of `Wrap` in this node, at most [`MAX_DEPTH`].
        depth: u8,
    },
    Raw(String),
    /// `｜`: explicit start of a ruby base.
    Mark,
    /// Start of a `［＃傍点］…［＃傍点終わり］` range.
    Open(Style),
}

const fn em(class: &'static str) -> Style {
    Style {
        tag: "em",
        class,
        heading: None,
    }
}

const fn span(class: &'static str) -> Style {
    Style {
        tag: "span",
        class,
        heading: None,
    }
}

fn style_for(name: &str) -> Option<Style> {
    Some(match name {
        "傍点" => em("sesame_dot"),
        "白ゴマ傍点" => em("white_sesame_dot"),
        "丸傍点" => em("black_circle"),
        "白丸傍点" => em("white_circle"),
        "黒三角傍点" => em("black_up-pointing_triangle"),
        "白三角傍点" => em("white_up-pointing_triangle"),
        "二重丸傍点" => em("bullseye"),
        "蛇の目傍点" => em("fisheye"),
        "ばつ傍点" => em("saltire"),
        "傍線" => em("underline_solid"),
        "二重傍線" => em("underline_double"),
        "鎖線" => em("underline_dotted"),
        "破線" => em("underline_dashed"),
        "点線" => em("underline_dotted"),
        "波線" => em("underline_wave"),
        "太字" => span("futoji"),
        "斜体" => span("shatai"),
        "縦中横" => span("tcy"),
        "罫囲み" => span("keigakomi"),
        "割り注" => span("warichu"),
        "横組み" => span("yokogumi"),
        "上付き小文字" | "行右小書き" => Style {
            tag: "sup",
            class: "kogaki",
            heading: None,
        },
        "下付き小文字" | "行左小書き" => Style {
            tag: "sub",
            class: "kogaki",
            heading: None,
        },
        "キャプション" => span("caption"),
        "大見出し" => Style {
            tag: "span",
            class: "o-midashi",
            heading: Some(1),
        },
        "中見出し" => Style {
            tag: "span",
            class: "naka-midashi",
            heading: Some(2),
        },
        "小見出し" => Style {
            tag: "span",
            class: "ko-midashi",
            heading: Some(3),
        },
        "同行大見出し" | "窓大見出し" => span("o-midashi"),
        "同行中見出し" | "窓中見出し" => span("naka-midashi"),
        "同行小見出し" | "窓小見出し" => span("ko-midashi"),
        _ => return None,
    })
}

pub(crate) fn parse_line(line: &str) -> Line {
    let mut out = Line::default();
    let mut nodes: Vec<Node> = Vec::new();
    let mut had_annotation = false;
    let mut rest = line;

    while let Some(c) = rest.chars().next() {
        let after = &rest[c.len_utf8()..];
        match c {
            '｜' => {
                nodes.push(Node::Mark);
                rest = after;
            }
            '《' => match after
                .char_indices()
                .take(MAX_SPAN)
                .find_map(|(i, c)| (c == '》').then_some(i))
            {
                Some(end) => {
                    let rt = &after[..end];
                    if !attach_ruby(&mut nodes, rt) {
                        push_text(&mut nodes, "《");
                        push_text(&mut nodes, rt);
                        push_text(&mut nodes, "》");
                    }
                    rest = &after[end + '》'.len_utf8()..];
                }
                None => {
                    push_text(&mut nodes, "《");
                    rest = after;
                }
            },
            '［' if after.starts_with('＃') => {
                let body = &after['＃'.len_utf8()..];
                match matching_close(body) {
                    Some(end) => {
                        had_annotation = true;
                        let text_before = has_text(&nodes);
                        annotation(&body[..end], &mut nodes, &mut out, text_before);
                        rest = &body[end + '］'.len_utf8()..];
                    }
                    None => {
                        push_text(&mut nodes, "［");
                        rest = after;
                    }
                }
            }
            _ => {
                // Copy a run of ordinary characters in one go.
                let n = rest
                    .find(['｜', '《', '［'])
                    .unwrap_or(rest.len())
                    .max(c.len_utf8());
                push_text(&mut nodes, &rest[..n]);
                rest = &rest[n..];
            }
        }
    }

    out.only_directives = had_annotation && !has_text(&nodes);

    // A line that is exactly one heading becomes a heading element.
    let mut content = nodes.iter().filter(|n| !is_invisible(n));
    if let (
        Some(Node::Wrap {
            style, children, ..
        }),
        None,
    ) = (content.next(), content.next())
        && let Some(level) = style.heading
    {
        let mut html = String::new();
        render(children, &mut html);
        let mut text = String::new();
        plain(children, &mut text);
        out.heading = Some((level, html, text));
        return out;
    }
    render(&nodes, &mut out.html);
    out
}

fn is_invisible(n: &Node) -> bool {
    match n {
        Node::Mark | Node::Open(_) => true,
        Node::Text(t) => t.trim().is_empty(),
        _ => false,
    }
}

fn has_text(nodes: &[Node]) -> bool {
    nodes.iter().rev().take(MAX_BACK).any(|n| !is_invisible(n))
}

fn push_text(nodes: &mut Vec<Node>, s: &str) {
    if s.is_empty() {
        return;
    }
    if let Some(Node::Text(t)) = nodes.last_mut() {
        t.push_str(s);
    } else {
        nodes.push(Node::Text(s.to_owned()));
    }
}

/// The longest ruby or annotation looked for, in characters: unclosed ones
/// would otherwise each search the rest of the line.
const MAX_SPAN: usize = 2000;

/// How many nodes back a `｜`, a range start or an annotation's target is
/// looked for, so that a long line of them stays linear.
const MAX_BACK: usize = 1000;

/// The deepest nesting of styles: rendering recurses once per level.
const MAX_DEPTH: u8 = 32;

/// The position of the last node matching `f` within [`MAX_BACK`].
fn last_within(nodes: &[Node], f: impl Fn(&Node) -> bool) -> Option<usize> {
    let back = nodes.iter().rev().take(MAX_BACK).position(f)?;
    Some(nodes.len() - 1 - back)
}

/// Wraps the nodes from `from` on, unless that would nest too deeply.
fn wrap_from(nodes: &mut Vec<Node>, from: usize, style: Style, left: bool) -> bool {
    let depth = nodes[from..]
        .iter()
        .map(|n| match n {
            Node::Wrap { depth, .. } => *depth,
            _ => 0,
        })
        .max()
        .unwrap_or(0);
    if depth >= MAX_DEPTH {
        return false;
    }
    let children: Vec<Node> = nodes.drain(from..).collect();
    nodes.push(Node::Wrap {
        style,
        left,
        children,
        depth: depth + 1,
    });
    true
}

/// Finds the `］` closing an annotation, allowing nested `［…］`.
fn matching_close(s: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (i, c) in s.char_indices().take(MAX_SPAN) {
        match c {
            '［' => depth += 1,
            '］' if depth == 0 => return Some(i),
            '］' => depth -= 1,
            _ => {}
        }
    }
    None
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Class {
    Kanji,
    Katakana,
    Latin,
}

fn class(c: char) -> Option<Class> {
    match c {
        '\u{4E00}'..='\u{9FFF}'
        | '\u{3400}'..='\u{4DBF}'
        | '\u{F900}'..='\u{FAFF}'
        | '\u{20000}'..='\u{3FFFF}'
        | '々'
        | '〆'
        | '〇'
        | 'ヶ'
        | 'ヵ'
        | '〻' => Some(Class::Kanji),
        '\u{30A1}'..='\u{30FA}' | 'ー' | 'ヽ' | 'ヾ' => Some(Class::Katakana),
        'A'..='Z' | 'a'..='z' | '0'..='9' | 'Ａ'..='Ｚ' | 'ａ'..='ｚ' | '０'..='９' => {
            Some(Class::Latin)
        }
        _ => None,
    }
}

/// Attaches ruby text to the explicit (`｜`) or implicit base before it.
fn attach_ruby(nodes: &mut Vec<Node>, rt: &str) -> bool {
    if let Some(mark) = last_within(nodes, |n| matches!(n, Node::Mark)) {
        let taken: Vec<Node> = nodes.drain(mark + 1..).collect();
        nodes.pop(); // the mark
        let mut base = String::new();
        plain(&taken, &mut base);
        if base.is_empty() {
            return false;
        }
        nodes.push(Node::Ruby {
            base,
            rt: rt.to_owned(),
            left: false,
        });
        return true;
    }

    let Some(Node::Text(text)) = nodes.last_mut() else {
        return false;
    };
    let Some(cls) = text.chars().next_back().and_then(class) else {
        return false;
    };
    let start = text
        .char_indices()
        .rev()
        .take_while(|&(_, c)| class(c) == Some(cls))
        .last()
        .map_or(text.len(), |(i, _)| i);
    let base = text.split_off(start);
    if text.is_empty() {
        nodes.pop();
    }
    nodes.push(Node::Ruby {
        base,
        rt: rt.to_owned(),
        left: false,
    });
    true
}

/// Matches the end of `target` against the text of `n`: what is left to
/// match before it, and whether `n` has more text before the match. Stops
/// at the first difference.
fn strip_end<'t>(n: &Node, mut target: &'t str) -> Option<(&'t str, bool)> {
    let text = match n {
        Node::Text(t) => t,
        Node::Ruby { base, .. } => base,
        Node::Wrap { children, .. } => {
            for c in children.iter().rev() {
                let (left, over) = strip_end(c, target)?;
                if over {
                    return Some((left, over));
                }
                target = left;
            }
            return Some((target, false));
        }
        Node::Raw(_) | Node::Mark | Node::Open(_) => return Some((target, false)),
    };
    if text.ends_with(target) {
        Some(("", text.len() > target.len()))
    } else {
        Some((target.strip_suffix(text.as_str())?, false))
    }
}

/// Wraps the trailing nodes whose plain text equals `target`.
fn wrap_suffix(nodes: &mut Vec<Node>, target: &str, style: Style, left: bool) -> bool {
    if target.is_empty() {
        return false;
    }
    let mut remaining = target;
    for k in (nodes.len().saturating_sub(MAX_BACK)..nodes.len()).rev() {
        let Some((next, over)) = strip_end(&nodes[k], remaining) else {
            return false;
        };
        if !next.is_empty() {
            remaining = next;
            continue;
        }
        let mut from = k;
        if over {
            let Node::Text(t) = &mut nodes[k] else {
                return false;
            };
            let tail = t.split_off(t.len() - remaining.len());
            nodes.insert(k + 1, Node::Text(tail));
            from = k + 1;
        }
        return wrap_from(nodes, from, style, left);
    }
    false
}

fn annotation(a: &str, nodes: &mut Vec<Node>, out: &mut Line, text_before: bool) {
    // Gaiji: ※［＃「…」、U+XXXX、…］ or ※［＃「…」、第3水準1-85-54］.
    if let Some(Node::Text(t)) = nodes.last_mut()
        && t.ends_with('※')
        && (a.contains("水準") || a.contains("U+") || a.contains("、"))
    {
        t.truncate(t.len() - '※'.len_utf8());
        if t.is_empty() {
            nodes.pop();
        }
        match unicode_gaiji(a) {
            Some(ch) => push_text(nodes, ch.encode_utf8(&mut [0; 4])),
            None => {
                let mut html = String::from("<span class=\"gaiji\" title=\"");
                escape_into(&mut html, a);
                html.push_str("\">※</span>");
                nodes.push(Node::Raw(html));
            }
        }
        return;
    }

    let directive = |d: Directive, out: &mut Line| {
        if text_before {
            out.after.push(d)
        } else {
            out.before.push(d)
        }
    };

    // ［＃「対象」に傍点］ / ［＃「対象」は大見出し］
    if let Some(inner) = a.strip_prefix('「') {
        let close = inner
            .match_indices('」')
            .map(|(i, _)| i)
            .find(|&i| inner[i + '」'.len_utf8()..].starts_with(['に', 'は', 'の']))
            .or_else(|| inner.rfind('」'));
        if let Some(close) = close {
            let target = &inner[..close];
            let tail = &inner[close + '」'.len_utf8()..];
            if tail.contains("底本では") || tail.contains("ママ") || tail.contains("注記") {
                return; // editorial notes have no visual effect
            }
            let left = tail.strip_prefix("の左に");
            // ［＃「対象」の左に「よみ」のルビ］
            if let Some(rt) = left
                .and_then(|t| t.strip_prefix('「'))
                .and_then(|t| t.strip_suffix("」のルビ"))
            {
                if wrap_suffix(nodes, target, span(""), true)
                    && let Some(Node::Wrap { children, .. }) = nodes.pop()
                {
                    let mut base = String::new();
                    plain(&children, &mut base);
                    nodes.push(Node::Ruby {
                        base,
                        rt: rt.to_owned(),
                        left: true,
                    });
                }
                return;
            }
            let name = left
                .or_else(|| tail.strip_prefix('に'))
                .or_else(|| tail.strip_prefix('は'));
            if let Some(style) = name.and_then(style_for) {
                if !wrap_suffix(nodes, target, style, left.is_some()) {
                    out.warnings.push(format!("target not found: ［＃{a}］"));
                }
                return;
            }
            if !tail.contains("入る") {
                out.warnings
                    .push(format!("unsupported annotation: ［＃{a}］"));
                return;
            }
        }
    }

    // Images: ［＃挿絵（fig1.png）入る］, ［＃「説明」のキャプション付きの図（fig.png、横321×縦123）入る］
    if a.ends_with("入る")
        && let Some(open) = a.find('（')
    {
        let inner = &a[open + '（'.len_utf8()..];
        let end = inner.find(['、', '）']).unwrap_or(inner.len());
        let src = inner[..end].trim();
        if !src.is_empty() {
            let alt = a
                .strip_prefix('「')
                .and_then(|s| s.split_once('」'))
                .map_or("", |(alt, _)| alt);
            let mut html = String::from("<img class=\"sashie\" src=\"");
            escape_into(&mut html, src);
            html.push_str("\" alt=\"");
            escape_into(&mut html, alt);
            html.push_str("\" />");
            nodes.push(Node::Raw(html));
            out.images.push(src.to_owned());
            return;
        }
    }

    match a {
        "改ページ" | "改丁" | "改段" | "改見開き" => {
            return directive(Directive::PageBreak, out);
        }
        "ここで字下げ終わり" => return directive(Directive::BlockIndentEnd, out),
        "ここで地付き終わり" | "ここで字上げ終わり" => {
            return directive(Directive::BlockAlignEndEnd, out);
        }
        "レ" | "一" | "二" | "三" | "四" | "上" | "中" | "下" | "甲" | "乙" | "丙" | "丁"
        | "天" | "地" | "人" | "一レ" | "上レ" => {
            return mark(nodes, "sub", "kaeriten", a);
        }
        "ここで太字終わり"
        | "ここで斜体終わり"
        | "ここで罫囲み終わり"
        | "ここで横組み終わり"
        | "ここで大見出し終わり"
        | "ここで中見出し終わり"
        | "ここで小見出し終わり" => {
            return directive(Directive::DivEnd, out);
        }
        "地付き" => {
            out.align_end = Some(0);
            return;
        }
        "ページの左右中央" | "左右中央" => return,
        _ => {}
    }

    // Okurigana of kanbun: ［＃（ス）］.
    if let Some(kana) = a.strip_prefix('（').and_then(|a| a.strip_suffix('）')) {
        return mark(nodes, "sup", "okurigana", kana);
    }

    if let Some(body) = a.strip_prefix("ここから") {
        if let Some(style) = style_for(body) {
            return directive(Directive::Div(style.class), out);
        }
        if let Some((first, wrapped)) = body.split_once("、折り返して") {
            let first = if first == "改行天付き" {
                Some(0)
            } else {
                indent_amount(first)
            };
            if let (Some(first), Some(rest)) = (first, indent_amount(wrapped)) {
                return directive(Directive::BlockIndent { first, rest }, out);
            }
        } else if let Some(n) = indent_amount(body) {
            return directive(Directive::BlockIndent { first: n, rest: n }, out);
        } else if body == "地付き" {
            return directive(Directive::BlockAlignEnd(0), out);
        } else if let Some(n) = raise_amount(body) {
            return directive(Directive::BlockAlignEnd(n), out);
        }
    }

    if let Some(n) = indent_amount(a.strip_prefix("天から").unwrap_or(a)) {
        out.indent = Some(n);
        return;
    }
    if let Some(n) = raise_amount(a) {
        out.align_end = Some(n);
        return;
    }

    // Ranges: ［＃傍点］…［＃傍点終わり］
    if let Some(name) = a.strip_suffix("終わり")
        && let Some(style) = style_for(name)
    {
        if let Some(pos) = last_within(nodes, |n| matches!(n, Node::Open(s) if *s == style)) {
            nodes.remove(pos);
            wrap_from(nodes, pos, style, false);
        }
        return;
    }
    if let Some(style) = style_for(a) {
        nodes.push(Node::Open(style));
        return;
    }

    out.warnings
        .push(format!("unsupported annotation: ［＃{a}］"));
}

/// A small mark set beside the line (返り点, 送り仮名).
fn mark(nodes: &mut Vec<Node>, tag: &str, class: &str, text: &str) {
    let mut html = String::new();
    let _ = write!(html, "<{tag} class=\"{class}\">");
    escape_into(&mut html, text);
    let _ = write!(html, "</{tag}>");
    nodes.push(Node::Raw(html));
}

/// `３字下げ` → 3.
fn indent_amount(s: &str) -> Option<u32> {
    number(s.strip_suffix("字下げ")?)
}

/// `地から２字上げ` → 2.
fn raise_amount(s: &str) -> Option<u32> {
    number(s.strip_prefix("地から")?.strip_suffix("字上げ")?)
}

fn number(s: &str) -> Option<u32> {
    if s.is_empty() {
        return None;
    }
    let mut n: u32 = 0;
    let mut kanji_tens = false;
    for c in s.chars() {
        let d = match c {
            '0'..='9' => c as u32 - '0' as u32,
            '０'..='９' => c as u32 - '０' as u32,
            '一' => 1,
            '二' => 2,
            '三' => 3,
            '四' => 4,
            '五' => 5,
            '六' => 6,
            '七' => 7,
            '八' => 8,
            '九' => 9,
            '十' => {
                n = if n == 0 { 10 } else { n * 10 };
                kanji_tens = true;
                continue;
            }
            _ => return None,
        };
        n = if kanji_tens {
            n + d
        } else {
            n.checked_mul(10)?.checked_add(d)?
        };
    }
    Some(n)
}

/// Extracts `U+XXXX` from a gaiji description.
fn unicode_gaiji(a: &str) -> Option<char> {
    let start = a.find("U+").or_else(|| a.find("u+"))? + 2;
    let hex: String = a[start..]
        .chars()
        .take_while(char::is_ascii_hexdigit)
        .collect();
    u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32)
}

fn plain(nodes: &[Node], out: &mut String) {
    for n in nodes {
        match n {
            Node::Text(t) => out.push_str(t),
            Node::Ruby { base, .. } => out.push_str(base),
            Node::Wrap { children, .. } => plain(children, out),
            Node::Raw(_) | Node::Mark | Node::Open(_) => {}
        }
    }
}

fn render(nodes: &[Node], out: &mut String) {
    for n in nodes {
        match n {
            Node::Text(t) => escape_into(out, t),
            Node::Ruby { base, rt, left } => {
                out.push_str(if *left {
                    "<ruby class=\"left\">"
                } else {
                    "<ruby>"
                });
                escape_into(out, base);
                out.push_str("<rt>");
                escape_into(out, rt);
                out.push_str("</rt></ruby>");
            }
            Node::Wrap {
                style,
                left,
                children,
                ..
            } => {
                let left = if *left { " left" } else { "" };
                let _ = write!(out, "<{} class=\"{}{left}\">", style.tag, style.class);
                render(children, out);
                let _ = write!(out, "</{}>", style.tag);
            }
            Node::Raw(html) => out.push_str(html),
            Node::Mark | Node::Open(_) => {}
        }
    }
}

/// Appends `s` with `&`, `<`, `>` and `"` escaped.
pub(crate) fn escape_into(out: &mut String, s: &str) {
    let mut last = 0;
    for (i, b) in s.bytes().enumerate() {
        let rep = match b {
            b'&' => "&amp;",
            b'<' => "&lt;",
            b'>' => "&gt;",
            b'"' => "&quot;",
            _ => continue,
        };
        out.push_str(&s[last..i]);
        out.push_str(rep);
        last = i + 1;
    }
    out.push_str(&s[last..]);
}

#[cfg(test)]
pub(crate) fn number_for_tests(s: &str) -> Option<u32> {
    number(s)
}
