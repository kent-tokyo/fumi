//! The official Aozora Bunko XHTML pages already mark up ruby and emphasis,
//! so they only need to be unwrapped.

use crate::{AozoraBook, Section};

/// Extracts title, author, body and colophon from an Aozora Bunko XHTML page
/// (already decoded to a string).
pub fn parse_xhtml(html: &str) -> AozoraBook {
    let mut book = AozoraBook {
        title: element_text(html, "<h1 class=\"title\">", "</h1>"),
        author: element_text(html, "<h2 class=\"author\">", "</h2>"),
        ..AozoraBook::default()
    };
    let main = div_contents(html, "<div class=\"main_text\">");
    if !main.trim().is_empty() {
        book.sections.push(Section {
            xhtml: main.trim().to_owned(),
        });
    }
    book.colophon = div_contents(html, "<div class=\"bibliographical_information\">")
        .trim()
        .to_owned();
    book
}

fn element_text(html: &str, open: &str, close: &str) -> String {
    let Some(start) = html.find(open).map(|i| i + open.len()) else {
        return String::new();
    };
    let end = html[start..].find(close).map_or(html.len(), |i| start + i);
    strip_tags(&html[start..end])
}

/// Returns the contents of the `<div>` opened by `open`, honoring nesting.
fn div_contents<'a>(html: &'a str, open: &str) -> &'a str {
    let Some(start) = html.find(open).map(|i| i + open.len()) else {
        return "";
    };
    let mut depth = 0usize;
    let mut i = start;
    while let Some(off) = html[i..]
        .find("<div")
        .into_iter()
        .chain(html[i..].find("</div>"))
        .min()
    {
        let at = i + off;
        if html[at..].starts_with("</div>") {
            if depth == 0 {
                return &html[start..at];
            }
            depth -= 1;
            i = at + "</div>".len();
        } else {
            depth += 1;
            i = at + "<div".len();
        }
    }
    &html[start..]
}

fn strip_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    let mut in_rt = false;
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        if c == '<' {
            in_tag = true;
            if rest.starts_with("<rt") || rest.starts_with("<rp") {
                in_rt = true;
            } else if rest.starts_with("</rt") || rest.starts_with("</rp") {
                in_rt = false;
            }
        } else if c == '>' {
            in_tag = false;
        } else if !in_tag && !in_rt {
            out.push(c);
        }
        rest = &rest[c.len_utf8()..];
    }
    out.trim().to_owned()
}
