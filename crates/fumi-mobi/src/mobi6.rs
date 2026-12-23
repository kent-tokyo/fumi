//! MOBI 6: one HTML text split at `<mbp:pagebreak>`, with `filepos` links
//! (byte offsets into the text) and `recindex` images.

use crate::index::{self, Entry};
use crate::package::{Book, File, TocItem, escape, tree};
use crate::{Error, Header, Resource, book_text, decode};

fn part_name(i: usize) -> String {
    format!("part{i:04}.html")
}

/// More link targets than any real book has.
const MAX_TARGETS: usize = 100_000;

fn find_ci(d: &[u8], from: usize, pat: &[u8]) -> Option<usize> {
    d.get(from..)?
        .windows(pat.len())
        .position(|w| w.eq_ignore_ascii_case(pat))
        .map(|p| p + from)
}

/// The digits of an attribute value starting at `d` (quoted or not):
/// (value, bytes used).
fn number_at(d: &[u8]) -> Option<(usize, usize)> {
    let mut i = 0;
    while matches!(d.get(i), Some(b'"' | b'\'')) {
        i += 1;
    }
    let start = i;
    while d.get(i).is_some_and(u8::is_ascii_digit) {
        i += 1;
    }
    let v = std::str::from_utf8(&d[start..i]).ok()?.parse().ok()?;
    while matches!(d.get(i), Some(b'"' | b'\'')) {
        i += 1;
    }
    Some((v, i))
}

pub(crate) fn convert(records: &[&[u8]], h: &Header, res: &[Resource]) -> Result<Book, Error> {
    let raw = book_text(records, h)?;

    // Every place a link or the contents points at.
    let mut targets: Vec<usize> = Vec::new();
    let mut at = 0;
    while let Some(p) = find_ci(&raw, at, b"filepos=") {
        if let Some((v, _)) = number_at(&raw[p + 8..]) {
            targets.push(v);
        }
        at = p + 8;
    }
    let ncx: Vec<Entry> = h
        .rel(h.ncx)
        .and_then(|i| index::read(records, i).ok())
        .map(|(e, cncx)| {
            e.into_iter()
                .map(|mut e| {
                    // Keep the label text in the name slot.
                    let label = e.first(3).map(|o| index::cncx_string(&cncx, o));
                    e.name = label.unwrap_or_default().into_bytes();
                    e
                })
                .collect()
        })
        .unwrap_or_default();
    targets.extend(ncx.iter().filter_map(|e| e.first(1).map(|v| v as usize)));
    targets.sort_unstable();
    targets.dedup();
    targets.truncate(MAX_TARGETS);
    // A target inside a tag moves to the start of that tag.
    let anchor = |t: usize| {
        let t = t.min(raw.len());
        // Tags are short, so only the bytes just before are looked at.
        let from = t.saturating_sub(4096);
        match raw[from..t].iter().rposition(|&c| c == b'<' || c == b'>') {
            Some(p) if raw[from + p] == b'<' => from + p,
            _ => t,
        }
    };
    let mut targets: Vec<usize> = targets.into_iter().map(anchor).collect();
    targets.sort_unstable();
    targets.dedup();

    // Sections: the body, split at page breaks.
    let body_start = find_ci(&raw, 0, b"<body")
        .and_then(|p| raw[p..].iter().position(|&c| c == b'>').map(|q| p + q + 1))
        .unwrap_or(0);
    let body_end = find_ci(&raw, body_start, b"</body").unwrap_or(raw.len());
    let mut cuts = vec![body_start];
    let mut at = body_start;
    while let Some(p) = find_ci(&raw, at, b"<mbp:pagebreak") {
        if p >= body_end {
            break;
        }
        let end = raw[p..]
            .iter()
            .position(|&c| c == b'>')
            .map_or(raw.len(), |q| p + q + 1);
        if p > *cuts.last().unwrap_or(&0) {
            cuts.push(p);
        }
        at = end;
    }
    cuts.push(body_end);
    let section_of = |pos: usize| {
        cuts[1..]
            .partition_point(|&c| c <= pos)
            .min(cuts.len().saturating_sub(2))
    };

    let res_name = |n: usize| res.iter().find(|r| r.number == n).map(|r| r.name.as_str());
    let mut book = Book::default();
    let mut tp = 0usize;
    // Repeated in every section, so kept short.
    let title: String = h.full_name.chars().take(200).collect();
    for (si, w) in cuts.windows(2).enumerate() {
        let (a, b) = (w[0], w[1]);
        let mut out: Vec<u8> = Vec::with_capacity(b - a + 256);
        // Targets before the body land at the start of the first section.
        let mut i = a;
        while i < b {
            while tp < targets.len() && targets[tp] <= i {
                if targets[tp] >= a || si == 0 {
                    out.extend_from_slice(
                        format!("<a id=\"filepos{}\"></a>", targets[tp]).as_bytes(),
                    );
                }
                tp += 1;
            }
            let rest = &raw[i..b];
            if (rest[0] == b'f' || rest[0] == b'F')
                && rest.len() > 8
                && rest[..8].eq_ignore_ascii_case(b"filepos=")
                && let Some((v, used)) = number_at(&rest[8..])
            {
                let t = anchor(v);
                let href = format!("href=\"{}#filepos{t}\"", part_name(section_of(t)));
                out.extend_from_slice(href.as_bytes());
                i += 8 + used;
                continue;
            } else if (rest[0] == b'r' || rest[0] == b'R')
                && rest.len() > 9
                && rest[..9].eq_ignore_ascii_case(b"recindex=")
                && let Some((v, used)) = number_at(&rest[9..])
            {
                // hirecindex / lorecindex are left as harmless attributes.
                let prefixed = i > 0 && raw[i - 1].is_ascii_alphabetic();
                match res_name(v).filter(|_| !prefixed) {
                    Some(name) => out.extend_from_slice(format!("src=\"{name}\"").as_bytes()),
                    None => out.extend_from_slice(format!("data-recindex=\"{v}\"").as_bytes()),
                }
                i += 9 + used;
                continue;
            }
            out.push(raw[i]);
            i += 1;
        }
        let mut doc =
            String::from("<!DOCTYPE html>\n<html><head><meta charset=\"utf-8\" /><title>");
        escape(&mut doc, &title);
        doc.push_str("</title></head><body>\n");
        doc.push_str(&decode(&out, h.utf8));
        doc.push_str("\n</body></html>\n");
        book.files.push(File {
            name: part_name(si),
            media_type: "text/html",
            data: doc.into_bytes(),
            spine: true,
        });
    }

    book.toc = tree(
        ncx.iter()
            .map(|e| {
                let t = anchor(e.first(1).unwrap_or(0) as usize);
                (
                    e.first(21).map(|p| p as usize),
                    TocItem {
                        label: String::from_utf8_lossy(&e.name).into_owned(),
                        href: format!("{}#filepos{t}", part_name(section_of(t))),
                        children: Vec::new(),
                    },
                )
            })
            .collect(),
    );
    Ok(book)
}
