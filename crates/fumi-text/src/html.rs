//! HTML books (a single file, or a ZIP of one with its images, as Project
//! Gutenberg `-h.zip` and calibre HTMLZ archives) to EPUB.

use std::collections::HashMap;

use fumi_core::zip::ZipArchive;

use crate::epub::{Package, Resource, Section};
use crate::lang::guess_language;
use crate::{escape, stem};

/// A tag found in the document.
#[derive(Debug, Clone)]
struct TagPos {
    start: usize,
    end: usize,
    /// Lowercase element name.
    name: String,
    closing: bool,
    self_closing: bool,
}

const VOID: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];
const RAW: &[&str] = &["script", "style", "textarea", "title", "xmp"];

/// All tags of a document, skipping comments, doctypes, processing
/// instructions and the contents of script and style elements.
fn tags(s: &str) -> Vec<TagPos> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(off) = s[i..].find('<') {
        let at = i + off;
        let rest = &s[at..];
        if rest.starts_with("<!--") {
            i = rest.find("-->").map_or(s.len(), |e| at + e + 3);
            continue;
        }
        if rest.starts_with("<![CDATA[") {
            i = rest.find("]]>").map_or(s.len(), |e| at + e + 3);
            continue;
        }
        if rest.starts_with("<!") || rest.starts_with("<?") {
            i = rest.find('>').map_or(s.len(), |e| at + e + 1);
            continue;
        }
        let closing = b.get(at + 1) == Some(&b'/');
        let name_start = at + 1 + usize::from(closing);
        let name_len = s[name_start..]
            .bytes()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == b':' || *c == b'-')
            .count();
        if name_len == 0 {
            i = at + 1;
            continue;
        }
        let name = s[name_start..name_start + name_len].to_ascii_lowercase();
        // The end of the tag, past quoted attribute values.
        let mut j = name_start + name_len;
        let mut quote = 0u8;
        while j < b.len() {
            let c = b[j];
            if quote != 0 {
                if c == quote {
                    quote = 0;
                }
            } else if c == b'"' || c == b'\'' {
                quote = c;
            } else if c == b'>' {
                break;
            }
            j += 1;
        }
        let end = (j + 1).min(s.len());
        let self_closing = s[..end].ends_with("/>");
        let raw = !closing && RAW.contains(&name.as_str());
        out.push(TagPos {
            start: at,
            end,
            name: name.clone(),
            closing,
            self_closing,
        });
        i = end;
        if raw && !self_closing {
            // Skip to the matching end tag.
            // (Searched in place: a lowercased copy per element would be
            // quadratic.)
            let end_tag = s[i..].match_indices("</").find(|&(p, _)| {
                b.get(i + p + 2..i + p + 2 + name.len())
                    .is_some_and(|n| n.eq_ignore_ascii_case(name.as_bytes()))
            });
            i = end_tag.map_or(s.len(), |(p, _)| i + p);
        }
    }
    out
}

/// The value of an attribute in a start tag.
fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(p) = lower[from..].find(name) {
        let at = from + p;
        from = at + name.len();
        let before = lower
            .as_bytes()
            .get(at.wrapping_sub(1))
            .copied()
            .unwrap_or(b' ');
        if !before.is_ascii_whitespace() {
            continue;
        }
        let rest = tag[from..].trim_start();
        let Some(rest) = rest.strip_prefix('=') else {
            continue;
        };
        let rest = rest.trim_start();
        return Some(match rest.as_bytes().first() {
            Some(&q @ (b'"' | b'\'')) => {
                let rest = &rest[1..];
                &rest[..rest.find(q as char).unwrap_or(rest.len())]
            }
            _ => {
                let end = rest
                    .find(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/')
                    .unwrap_or(rest.len());
                &rest[..end]
            }
        });
    }
    None
}

/// Decodes the common character references in text.
fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        let semi = after.bytes().take(11).position(|b| b == b';');
        let c = semi.and_then(|n| {
            let name = &after[..n];
            match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                "mdash" => Some('—'),
                "ndash" => Some('–'),
                "rsquo" => Some('’'),
                "lsquo" => Some('‘'),
                "rdquo" => Some('”'),
                "ldquo" => Some('“'),
                _ => name
                    .strip_prefix("#x")
                    .or_else(|| name.strip_prefix("#X"))
                    .and_then(|h| u32::from_str_radix(h, 16).ok())
                    .or_else(|| name.strip_prefix('#').and_then(|d| d.parse().ok()))
                    .and_then(char::from_u32),
            }
        });
        match (c, semi) {
            (Some(c), Some(n)) => {
                out.push(c);
                rest = &after[n + 1..];
            }
            _ => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The text of a fragment without tags, whitespace collapsed.
fn text_of(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(lt) = rest.find('<') {
        out.push_str(&rest[..lt]);
        rest = rest[lt..].find('>').map_or("", |gt| &rest[lt + gt + 1..]);
        out.push(' ');
    }
    out.push_str(rest);
    unescape(&out)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The character encoding an HTML document declares in its first bytes
/// (`<meta charset>`, `http-equiv` or the XML declaration), or `""`.
#[must_use]
pub fn html_charset(bytes: &[u8]) -> String {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]).to_ascii_lowercase();
    for key in ["charset=", "encoding="] {
        if let Some(p) = head.find(key) {
            let v = head[p + key.len()..].trim_start_matches(['"', '\'', ' ']);
            let end = v
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
                .unwrap_or(v.len());
            if end > 0 {
                return v[..end].to_owned();
            }
        }
    }
    String::new()
}

/// Metadata from the head.
#[derive(Default)]
struct Meta {
    title: String,
    author: String,
    language: String,
}

fn meta(doc: &str, tags: &[TagPos]) -> Meta {
    let mut m = Meta::default();
    for (i, t) in tags.iter().enumerate() {
        if t.closing {
            continue;
        }
        let tag = &doc[t.start..t.end];
        match t.name.as_str() {
            "html" => {
                if let Some(l) = attr(tag, "lang").or_else(|| attr(tag, "xml:lang")) {
                    l.trim().clone_into(&mut m.language);
                }
            }
            "title" if m.title.is_empty() => {
                if let Some(close) = tags[i + 1..]
                    .iter()
                    .find(|c| c.closing && c.name == "title")
                {
                    m.title = text_of(&doc[t.end..close.start]);
                }
            }
            "meta" => {
                let name = attr(tag, "name").unwrap_or("").to_ascii_lowercase();
                let content = unescape(attr(tag, "content").unwrap_or(""))
                    .trim()
                    .to_owned();
                match name.as_str() {
                    "author" | "dc.creator" | "dcterms.creator" if m.author.is_empty() => {
                        m.author = content;
                    }
                    "dc.title" | "dcterms.title" if !content.is_empty() => m.title = content,
                    "dc.language" | "dcterms.language" if m.language.is_empty() => {
                        m.language = content;
                    }
                    _ => {}
                }
            }
            "body" => break,
            _ => {}
        }
    }
    // "The Project Gutenberg eBook of Pride and Prejudice, by Jane Austen"
    for prefix in [
        "The Project Gutenberg eBook of ",
        "The Project Gutenberg EBook of ",
        "Project Gutenberg's ",
    ] {
        if let Some(t) = m.title.strip_prefix(prefix) {
            let t = t.to_owned();
            match t.rsplit_once(", by ") {
                Some((title, author)) => {
                    if m.author.is_empty() {
                        author.trim().clone_into(&mut m.author);
                    }
                    title.trim().clone_into(&mut m.title);
                }
                None => m.title = t,
            }
        }
    }
    m
}

/// Whether a start tag belongs to Project Gutenberg's licence boilerplate.
fn is_boilerplate(tag: &str) -> bool {
    let id = attr(tag, "id").unwrap_or("");
    let class = attr(tag, "class").unwrap_or("");
    matches!(
        id,
        "pg-header" | "pg-footer" | "pg-machine-header" | "pg-start-separator" | "pg-end-separator"
    ) || class.split_whitespace().any(|c| c == "pg-boilerplate")
}

/// A converted HTML book before packaging.
struct Split {
    /// Body pieces, each to be wrapped in the document's head.
    pieces: Vec<String>,
}

/// The index of the end tag matching each start tag, by depth, in one pass
/// (a search from each start tag would be quadratic).
fn matching_ends(tags: &[TagPos]) -> Vec<Option<usize>> {
    let mut ends = vec![None; tags.len()];
    let mut open: HashMap<&str, Vec<usize>> = HashMap::new();
    for (k, t) in tags.iter().enumerate() {
        if t.self_closing {
            continue;
        }
        let stack = open.entry(&t.name).or_default();
        if !t.closing {
            stack.push(k);
        } else if let Some(start) = stack.pop() {
            ends[start] = Some(k);
        }
    }
    ends
}

/// The most markup between a heading and a subtitle heading of one chapter.
const MAX_TITLE_GAP: usize = 4096;

/// The longest heading listed in the contents, in bytes of markup.
const MAX_HEADING: usize = 8192;

/// The most bytes that splitting into chapters may add to a book.
const MAX_REPEATED: usize = 16 << 20;

/// Splits a body (the text between `<body …>` and `</body>`) into chapters
/// at its headings, re-opening the elements that wrap them.
fn split_body(body: &str, overhead: usize) -> Split {
    let tags = tags(body);
    // Depth of every start tag; elements are nested well enough when every
    // end tag matches the innermost open element.
    let mut stack: Vec<usize> = Vec::new();
    let mut parent: Vec<Option<usize>> = vec![None; tags.len()];
    let mut ok = true;
    for (k, t) in tags.iter().enumerate() {
        if VOID.contains(&t.name.as_str()) || t.self_closing {
            parent[k] = stack.last().copied();
            continue;
        }
        if t.closing {
            // Tolerate unclosed <p>, <li> and the like inside the element.
            match stack.iter().rposition(|&o| tags[o].name == t.name) {
                Some(p) => {
                    let implied_ok = stack[p + 1..].iter().all(|&o| {
                        matches!(
                            tags[o].name.as_str(),
                            "p" | "li" | "dt" | "dd" | "td" | "th" | "tr" | "option"
                        )
                    });
                    ok &= implied_ok;
                    stack.truncate(p);
                }
                None => ok = false,
            }
        } else {
            parent[k] = stack.last().copied();
            stack.push(k);
            // Not a book's markup; every heading's chain would be as long.
            if stack.len() > 256 {
                ok = false;
                break;
            }
        }
    }
    let whole = || Split {
        pieces: vec![body.to_owned()],
    };
    if !ok {
        return whole();
    }
    let ancestors = |k: usize| {
        let mut chain = vec![k];
        let mut cur = parent[k];
        while let Some(p) = cur {
            chain.push(p);
            cur = parent[p];
        }
        chain.reverse();
        chain
    };
    let headings: Vec<Vec<usize>> = tags
        .iter()
        .enumerate()
        .filter(|(_, t)| !t.closing && matches!(t.name.as_str(), "h1" | "h2"))
        .map(|(k, _)| ancestors(k))
        .collect();
    if headings.len() < 2 {
        return whole();
    }
    // The shallowest depth at which the headings fall into two or more
    // different elements: those elements are the chapters.
    let max_depth = headings.iter().map(Vec::len).max().unwrap_or(0);
    let mut chosen: Option<(usize, Vec<usize>)> = None;
    for d in 0..max_depth {
        let mut points: Vec<usize> = headings.iter().filter_map(|c| c.get(d).copied()).collect();
        points.dedup();
        if points.len() >= 2 {
            chosen = Some((d, points));
            break;
        }
    }
    let Some((depth, points)) = chosen else {
        return whole();
    };
    let points_at = points[0];
    // A heading that immediately follows another split point's heading
    // (title, then subtitle) is part of the same chapter: keep points apart
    // by some text.
    let mut cuts: Vec<usize> = Vec::new();
    for &p in &points {
        let at = tags[p].start;
        if let Some(&last) = cuts.last()
            && at - last < MAX_TITLE_GAP
            && text_of(&body[last..at]).chars().count() < 40
            && !body[last..at].contains("<p")
        {
            continue;
        }
        cuts.push(at);
    }
    // Wrapping elements to re-open in every piece.
    let wrappers: Vec<&TagPos> = ancestors(points_at)[..depth]
        .iter()
        .map(|&k| &tags[k])
        .collect();
    let opens: String = wrappers.iter().map(|t| &body[t.start..t.end]).collect();
    let closes: String = wrappers
        .iter()
        .rev()
        .map(|t| format!("</{}>", t.name))
        .collect();
    // The head and the wrappers are repeated in every piece.
    if cuts.len().saturating_mul(overhead + 2 * opens.len()) > MAX_REPEATED {
        return whole();
    }
    let mut pieces = Vec::new();
    let mut prev = 0;
    for (n, &c) in cuts.iter().enumerate() {
        if n == 0 && text_of(&body[..c]).is_empty() && !body[..c].contains("<img") {
            // Nothing before the first chapter but the wrappers' tags.
            continue;
        }
        let mut piece = String::new();
        if n > 0 && prev > 0 {
            piece.push_str(&opens);
        }
        piece.push_str(&body[prev..c]);
        piece.push_str(&closes);
        pieces.push(piece);
        prev = c;
    }
    let mut last = String::new();
    if prev > 0 {
        last.push_str(&opens);
    }
    last.push_str(&body[prev..]);
    pieces.push(last);
    Split { pieces }
}

/// Removes Project Gutenberg's licence header and footer elements.
fn strip_boilerplate(body: &str) -> String {
    strip_elements(body, |_, tag| is_boilerplate(tag))
}

/// Removes the elements (with their contents) whose start tag `drop(name,
/// tag)` picks.
fn strip_elements(body: &str, drop: impl Fn(&str, &str) -> bool) -> String {
    let t = tags(body);
    let ends = matching_ends(&t);
    let mut cut: Vec<(usize, usize)> = Vec::new();
    let mut k = 0;
    while k < t.len() {
        if !t[k].closing && drop(&t[k].name, &body[t[k].start..t[k].end]) {
            let end = if t[k].self_closing || VOID.contains(&t[k].name.as_str()) {
                Some(k)
            } else {
                ends[k]
            };
            if let Some(e) = end {
                cut.push((t[k].start, t[e].end));
                k = e + 1;
                continue;
            }
        }
        k += 1;
    }
    if cut.is_empty() {
        return body.to_owned();
    }
    let mut out = String::with_capacity(body.len());
    let mut at = 0;
    for (s, e) in cut {
        out.push_str(&body[at..s]);
        at = e;
    }
    out.push_str(&body[at..]);
    out
}

/// Styles for a MediaWiki article without the wiki's own.
const MEDIAWIKI_CSS: &str = "img{max-width:100%;height:auto}table{border-collapse:collapse;max-width:100%}.wikitable td,.wikitable th{border:1px solid #a2a9b1;padding:.2em .4em}.wikitable th{background:rgba(128,128,128,.12)}figure{margin:1em 0;text-align:center}figcaption,.thumbcaption{font-size:.9em}pre{white-space:pre-wrap;overflow-wrap:anywhere}sup.reference{font-size:.75em}.mw-heading{margin:1em 0 .5em}math[display=block]{margin:.5em 0}";

/// Whether a document is a MediaWiki page (Wikibooks, Wikisource,
/// Wikipedia: saved from the browser, the printable version, or the REST
/// API's Parsoid HTML).
fn is_mediawiki(doc: &str) -> bool {
    doc.contains("mw-parser-output")
        || doc.contains("content=\"MediaWiki")
        || doc.contains("typeof=\"mw:")
        || doc.contains("parsoid-body")
}

/// The article of a MediaWiki page without the wiki around it (menus, edit
/// links, navigation boxes), with its maths and images made to work offline
/// or from the book: `(body, page title)`.
fn mediawiki(doc: &str, body: &str) -> (String, String) {
    let t = tags(body);
    let ends = matching_ends(&t);
    let class_of = |k: usize| {
        attr(&body[t[k].start..t[k].end], "class")
            .unwrap_or("")
            .to_owned()
    };
    let has_class = |c: &str, name: &str| c.split_whitespace().any(|x| x == name);
    // The page heading, then the article (`.mw-parser-output`).
    let heading = t
        .iter()
        .enumerate()
        .find(|(_, x)| {
            !x.closing
                && x.name == "h1"
                && attr(&body[x.start..x.end], "id") == Some("firstHeading")
        })
        .and_then(|(k, _)| ends[k].map(|e| (k, e)));
    let mut title = heading.map_or_else(String::new, |(k, e)| text_of(&body[t[k].end..t[e].start]));
    let mut out = String::new();
    if let Some(k) =
        (0..t.len()).find(|&k| !t[k].closing && has_class(&class_of(k), "mw-parser-output"))
        && let Some(e) = ends[k]
    {
        // The heading goes inside the article, so that chapters split at
        // the article's own headings.
        out.push_str(&body[t[k].start..t[k].end]);
        if let Some((hk, he)) = heading {
            out.push_str(&body[t[hk].start..t[he].end]);
        }
        out.push_str(&body[t[k].end..t[e].end]);
    } else {
        out.push_str(body);
    }
    let out = strip_elements(&out, |name, tag| {
        let class = attr(tag, "class").unwrap_or("");
        let id = attr(tag, "id").unwrap_or("");
        matches!(
            name,
            "script" | "noscript" | "mjx-container" | "link" | "meta"
        ) || id == "toc"
            || class.split_whitespace().any(|c| {
                matches!(
                    c,
                    "mw-editsection"
                        | "navbox"
                        | "navbox-styles"
                        | "noprint"
                        | "mw-jump-link"
                        | "catlinks"
                        | "printfooter"
                        | "toc"
                        | "mw-empty-elt"
                        | "mwe-math-fallback-image-inline"
                        | "mwe-math-fallback-image-display"
                )
            })
    });
    // MathML hidden for a script that is not here; scheme-relative links.
    let host = mediawiki_host(doc);
    let mut out = out
        .replace(
            "class=\"mwe-math-mathml-a11y\" style=\"display: none;\"",
            "class=\"mwe-math-mathml-a11y\"",
        )
        .replace(" style=\"display: none;\"><math", "><math")
        .replace("src=\"//", "src=\"https://")
        .replace("srcset=\"//", "srcset=\"https://")
        .replace(", //upload.", ", https://upload.");
    if let Some(host) = host {
        out = out
            .replace("href=\"/wiki/", &format!("href=\"https://{host}/wiki/"))
            .replace("href=\"./", &format!("href=\"https://{host}/wiki/"))
            .replace("href=\"/w/", &format!("href=\"https://{host}/w/"));
    }
    if title.is_empty() {
        title = meta(doc, &tags(doc)).title;
        // "LaTeX/Mathematics - Wikibooks, open books for an open world"
        if doc.contains("mw-parser-output")
            && let Some((page, _site)) = title.rsplit_once(" - ")
        {
            title = page.to_owned();
        }
    }
    (out, title)
}

/// The wiki's host name, from the canonical link or Parsoid's `<base>`.
fn mediawiki_host(doc: &str) -> Option<String> {
    for t in tags(doc) {
        if t.closing || !matches!(t.name.as_str(), "link" | "base") {
            continue;
        }
        let tag = &doc[t.start..t.end];
        if t.name == "link" && attr(tag, "rel") != Some("canonical") {
            continue;
        }
        let Some(href) = attr(tag, "href") else {
            continue;
        };
        let rest = href
            .strip_prefix("https:")
            .or_else(|| href.strip_prefix("http:"))
            .unwrap_or(href);
        let host = rest.strip_prefix("//")?.split('/').next()?;
        if !host.is_empty()
            && host
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'-')
        {
            return Some(host.to_owned());
        }
    }
    None
}

/// Converts an HTML document into an EPUB package. `dir` is the directory
/// (with a trailing `/`, or empty) of the document inside the EPUB, so that
/// its relative links to images and styles keep working; `file` its file
/// name, whose links to itself (`file#id`) are rewritten too.
fn convert(doc: &str, name: &str, dir: &str, file: &str) -> Package {
    let doc = doc.strip_prefix('\u{FEFF}').unwrap_or(doc);
    let all = tags(doc);
    let m = meta(doc, &all);
    let html_tag = all
        .iter()
        .find(|t| !t.closing && t.name == "html")
        .map(|t| &doc[t.start..t.end]);
    let mut head = match (
        all.iter().find(|t| !t.closing && t.name == "head"),
        all.iter().find(|t| t.closing && t.name == "head"),
    ) {
        (Some(s), Some(e)) if s.end <= e.start => doc[s.end..e.start].to_owned(),
        _ => String::new(),
    };
    let body_open = all.iter().find(|t| !t.closing && t.name == "body");
    let body_close = all.iter().rev().find(|t| t.closing && t.name == "body");
    let (body_tag, body) = match (body_open, body_close) {
        (Some(s), Some(e)) if s.end <= e.start => (&doc[s.start..s.end], &doc[s.end..e.start]),
        (Some(s), None) => (&doc[s.start..s.end], &doc[s.end..]),
        _ => {
            // No body tag: everything after the head (or the whole text).
            let from = all
                .iter()
                .find(|t| t.closing && t.name == "head")
                .map_or(0, |t| t.end);
            ("<body>", &doc[from..])
        }
    };
    let body = strip_boilerplate(body);
    let wiki = is_mediawiki(doc);
    let (body, wiki_title) = if wiki {
        // The wiki's scripts and site styles stay behind: a few rules for
        // its tables and figures instead.
        let mut h = String::from("<meta charset=\"utf-8\"/><title>");
        escape(&mut h, &m.title);
        h.push_str("</title><style>");
        h.push_str(MEDIAWIKI_CSS);
        h.push_str("</style>");
        head = h;
        mediawiki(doc, &body)
    } else {
        (body, String::new())
    };
    let mut language = m.language;
    if language.is_empty()
        && let Some(l) = attr(body_tag, "lang").or_else(|| attr(body_tag, "xml:lang"))
    {
        l.trim().clone_into(&mut language);
    }
    if language.is_empty() {
        guess_language(&text_of(&body)).clone_into(&mut language);
    }
    let Split { pieces } = split_body(&body, head.len() + body_tag.len());
    let path = |i: usize| format!("{dir}fumi-section-{i}.xhtml");
    let rel = |i: usize| format!("fumi-section-{i}.xhtml");

    // Ids per piece, and headings for the contents (given ids if missing).
    let mut where_id: HashMap<String, usize> = HashMap::new();
    let mut pieces: Vec<String> = pieces;
    let mut flat: Vec<(u8, String, String)> = Vec::new();
    let mut n = 0usize;
    for (i, piece) in pieces.iter_mut().enumerate() {
        let t = tags(piece);
        let ends = matching_ends(&t);
        let mut out = String::with_capacity(piece.len() + 64);
        let mut at = 0;
        for (k, tag) in t.iter().enumerate() {
            if tag.closing {
                continue;
            }
            let src = &piece[tag.start..tag.end];
            if let Some(id) =
                attr(src, "id").or_else(|| (tag.name == "a").then(|| attr(src, "name")).flatten())
            {
                where_id.entry(unescape(id)).or_insert(i);
            }
            if let Some(level @ 1..=3) = tag
                .name
                .strip_prefix('h')
                .and_then(|d| d.parse::<u8>().ok())
                .filter(|_| tag.name.len() == 2)
            {
                let label = ends[k]
                    .filter(|&e| t[e].start - tag.end <= MAX_HEADING)
                    .map(|e| text_of(&piece[tag.end..t[e].start]))
                    .unwrap_or_default();
                if label.is_empty() {
                    continue;
                }
                let id = match attr(src, "id") {
                    Some(id) => unescape(id),
                    None => {
                        n += 1;
                        let id = format!("fumi-h{n}");
                        // Insert the id after the element name.
                        let name_end = tag.start + 1 + tag.name.len();
                        out.push_str(&piece[at..name_end]);
                        out.push_str(&format!(" id=\"{id}\""));
                        at = name_end;
                        id
                    }
                };
                flat.push((level, label, format!("{}#{id}", path(i))));
            }
        }
        out.push_str(&piece[at..]);
        *piece = out;
    }

    // Links to ids now in another piece.
    for (i, piece) in pieces.iter_mut().enumerate() {
        let t = tags(piece);
        let mut out = String::with_capacity(piece.len());
        let mut at = 0;
        for tag in t.iter().filter(|t| !t.closing && t.name == "a") {
            let src = &piece[tag.start..tag.end];
            let Some(href) = attr(src, "href") else {
                continue;
            };
            let frag = if let Some(f) = href.strip_prefix('#') {
                f
            } else if !file.is_empty()
                && href.starts_with(file)
                && href[file.len()..].starts_with('#')
            {
                &href[file.len() + 1..]
            } else {
                continue;
            };
            let target = where_id.get(&unescape(frag)).copied().unwrap_or(i);
            if target == i && href.starts_with('#') {
                continue;
            }
            // Replace the value inside the tag.
            let Some(vpos) = src.find(href) else {
                continue;
            };
            let mut new_href = String::new();
            if target != i {
                new_href.push_str(&rel(target));
            }
            new_href.push('#');
            new_href.push_str(frag);
            out.push_str(&piece[at..tag.start + vpos]);
            out.push_str(&new_href);
            at = tag.start + vpos + href.len();
        }
        out.push_str(&piece[at..]);
        *piece = out;
    }

    let mut html_open = html_tag.map_or_else(
        || "<html xmlns=\"http://www.w3.org/1999/xhtml\">".to_owned(),
        str::to_owned,
    );
    if attr(&html_open, "lang").is_none() && !language.is_empty() {
        let mut a = String::from(" lang=\"");
        escape(&mut a, &language);
        a.push('"');
        html_open.insert_str(5, &a);
    }
    let is_xml = doc.trim_start().starts_with("<?xml") || html_open.contains("xmlns");
    let sections = pieces
        .iter()
        .enumerate()
        .map(|(i, piece)| {
            let mut content = String::with_capacity(piece.len() + head.len() + 200);
            if is_xml {
                content.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
            }
            content.push_str("<!DOCTYPE html>\n");
            content.push_str(&html_open);
            content.push_str("\n<head>");
            content.push_str(&head);
            content.push_str("</head>\n");
            content.push_str(body_tag);
            content.push_str(piece);
            content.push_str("</body>\n</html>\n");
            Section {
                path: path(i),
                content,
            }
        })
        .collect();
    let mut title = if wiki_title.is_empty() {
        m.title
    } else {
        wiki_title
    };
    if title.is_empty() {
        title = stem(name);
    }
    // A long contents list of a single chapter level reads best flat.
    Package {
        title,
        authors: if m.author.is_empty() {
            Vec::new()
        } else {
            vec![m.author]
        },
        language: if language.is_empty() {
            "und".into()
        } else {
            language
        },
        sections,
        toc: Package::toc_tree(&flat),
        resources: Vec::new(),
        page_progression: String::new(),
    }
}

/// Converts a single HTML document to an EPUB 3. `name` (a file name, may
/// be empty) is a fallback for the title.
#[must_use]
pub fn html_to_epub(text: &str, name: &str) -> Vec<u8> {
    let file = name.rsplit(['/', '\\']).next().unwrap_or("");
    let file = file.split(['?', '#']).next().unwrap_or("");
    convert(text, name, "", file).to_epub()
}

/// The main HTML document of a ZIP (`index.html`, else the largest HTML
/// file), as `(path, bytes)` for decoding, or `None`.
#[must_use]
pub fn html_zip_entry(zip: &[u8]) -> Option<(String, Vec<u8>)> {
    let archive = ZipArchive::new(zip).ok()?;
    let htmls: Vec<_> = archive
        .entries()
        .iter()
        .filter(|e| {
            let n = e.name.to_ascii_lowercase();
            !e.is_dir() && (n.ends_with(".html") || n.ends_with(".htm") || n.ends_with(".xhtml"))
        })
        .collect();
    let main = htmls
        .iter()
        .find(|e| {
            let base = e
                .name
                .rsplit('/')
                .next()
                .unwrap_or(&e.name)
                .to_ascii_lowercase();
            base == "index.html" || base == "index.htm"
        })
        .or_else(|| htmls.iter().max_by_key(|e| e.uncompressed_size))?;
    let bytes = archive.read_entry(main).ok()?.into_owned();
    Some((main.name.clone(), bytes))
}

/// Converts a ZIP holding an HTML book (`path` is its main document, `text`
/// that document decoded) and its images and styles to an EPUB 3.
#[must_use]
pub fn html_zip_to_epub(zip: &[u8], path: &str, text: &str) -> Vec<u8> {
    let (dir, file) = match path.rsplit_once('/') {
        Some((d, f)) => (format!("{d}/"), f),
        None => (String::new(), path),
    };
    let mut package = convert(text, file, &dir, file);
    if let Ok(archive) = ZipArchive::new(zip) {
        for e in archive.entries() {
            if e.is_dir()
                || e.name == path
                || e.name == "mimetype"
                || e.name == "content.opf"
                || e.name == "fumi-nav.xhtml"
                || e.name.starts_with("META-INF/")
            {
                continue;
            }
            if let Ok(data) = archive.read_entry(e) {
                package.resources.push(Resource {
                    path: e.name.clone(),
                    data: data.into_owned(),
                });
            }
        }
    }
    package.to_epub()
}

#[cfg(test)]
mod split_tests {
    use super::*;

    #[test]
    fn headings_inside_headings() {
        split_body("<h1><div><h1>a</h1><h1>b</h1></div></h1>", 0);
        split_body(&"<div><h1>a</h1>".repeat(10_000), 0);
    }

    #[test]
    fn crafted_documents_stay_linear() {
        for doc in [
            "<h1>".repeat(100_000),
            "<h1></h1>".repeat(50_000),
            format!("{}{}", "<h1>a".repeat(20_000), "</h1>".repeat(20_000)),
            "<title></title>".repeat(20_000),
            "<style></STYLE>".repeat(20_000),
            "&".repeat(200_000),
        ] {
            assert!(!html_to_epub(&doc, "x").is_empty());
        }
    }

    #[test]
    fn repeated_head_is_capped() {
        let doc = format!(
            "<html><head><style>{}</style></head><body>{}</body></html>",
            "a".repeat(100_000),
            format!("<div><h1>t</h1><p>{}</p></div>", "b".repeat(50)).repeat(500)
        );
        assert!(html_to_epub(&doc, "x").len() < 2 << 20);
    }
}
