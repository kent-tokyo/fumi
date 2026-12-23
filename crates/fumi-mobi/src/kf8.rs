//! KF8 (AZW3): the XHTML files are rebuilt by inserting fragments into
//! skeletons; `kindle:` links, embeds and flows become plain file names.

use crate::index::{self, Entry, be32};
use crate::package::{Book, File, TocItem, tree};
use crate::{Error, Header, Resource, book_text};

struct Part {
    /// Position of the part in the virtual text the fragments point into.
    start: usize,
    end: usize,
    data: Vec<u8>,
}

struct Frag {
    insert: usize,
}

/// Base-32 number as used in `kindle:` URLs (`0`-`9`, `A`-`V`).
fn base32(s: &[u8]) -> Option<usize> {
    let mut v = 0usize;
    for &c in s {
        let d = match c {
            b'0'..=b'9' => c - b'0',
            b'A'..=b'V' => c - b'A' + 10,
            b'a'..=b'v' => c - b'a' + 10,
            _ => return None,
        };
        v = v.checked_mul(32)?.checked_add(usize::from(d))?;
    }
    Some(v)
}

fn part_name(i: usize) -> String {
    format!("part{i:04}.xhtml")
}

pub(crate) fn convert(records: &[&[u8]], h: &Header, res: &[Resource]) -> Result<Book, Error> {
    let text = book_text(records, h)?;
    let flows: Vec<(usize, usize)> = match h.rel(h.fdst).and_then(|i| records.get(i)) {
        Some(fdst) if fdst.starts_with(b"FDST") => {
            let n = (be32(fdst, 8) as usize).min(fdst.len() / 8);
            (0..n)
                .map(|i| {
                    let a = (be32(fdst, 12 + 8 * i) as usize).min(text.len());
                    let b = (be32(fdst, 16 + 8 * i) as usize).clamp(a, text.len());
                    (a, b)
                })
                .collect()
        }
        _ => vec![(0, text.len())],
    };
    // Flows and parts are pieces of the text; tables that repeat them would
    // multiply it.
    let budget = text.len().saturating_mul(2).saturating_add(1 << 20);
    let too_large = Error::Malformed("the tables repeat the text");
    if flows
        .iter()
        .map(|f| f.1 - f.0)
        .try_fold(0usize, |t, n| t.checked_add(n).filter(|&t| t <= budget))
        .is_none()
    {
        return Err(too_large);
    }
    let (f0a, f0b) = flows.first().copied().unwrap_or((0, text.len()));
    let flow0 = &text[f0a..f0b];

    let skel_at = h.rel(h.skel).ok_or(Error::Malformed("no skeleton index"))?;
    let frag_at = h.rel(h.frag).ok_or(Error::Malformed("no fragment index"))?;
    let (skels, _) = index::read(records, skel_at)?;
    let (frag_entries, _) = index::read(records, frag_at)?;
    let frags: Vec<(Frag, usize, usize)> = frag_entries
        .iter()
        .map(|e| {
            let insert = std::str::from_utf8(&e.name)
                .ok()
                .and_then(|s| s.trim().parse().ok())
                .unwrap_or(0);
            let pos = e.tag(6).unwrap_or(&[]);
            (
                Frag { insert },
                pos.first().copied().unwrap_or(0) as usize,
                pos.get(1).copied().unwrap_or(0) as usize,
            )
        })
        .collect();

    // Rebuild each file: its skeleton with its fragments inserted.
    let mut parts = Vec::with_capacity(skels.len());
    let mut fi = 0usize;
    let mut used = 0usize;
    for s in &skels {
        let count = s.first(1).unwrap_or(0) as usize;
        let pos = s.tag(6).unwrap_or(&[]);
        let skel_pos = pos.first().copied().unwrap_or(0) as usize;
        let skel_len = pos.get(1).copied().unwrap_or(0) as usize;
        let mut base = skel_pos.saturating_add(skel_len);
        let mut data = flow0
            .get(skel_pos..base.min(flow0.len()))
            .unwrap_or(&[])
            .to_vec();
        for _ in 0..count {
            let Some((frag, _, len)) = frags.get(fi) else {
                break;
            };
            fi += 1;
            let slice = flow0
                .get(base..base.saturating_add(*len).min(flow0.len()))
                .unwrap_or(&[]);
            let at = frag.insert.saturating_sub(skel_pos).min(data.len());
            data.splice(at..at, slice.iter().copied());
            base = base.saturating_add(*len);
            if data.len() > budget {
                return Err(too_large);
            }
        }
        used = used.saturating_add(data.len());
        if used > budget {
            return Err(too_large);
        }
        parts.push(Part {
            start: skel_pos,
            end: base,
            data,
        });
    }

    // Where a `kindle:pos:fid:…:off:…` points: a part and an element id.
    let target = |fid: usize, off: usize| -> Option<(usize, Option<String>)> {
        let (frag, _, _) = frags.get(fid)?;
        let pos = frag.insert.saturating_add(off);
        let pi = parts
            .iter()
            .position(|p| p.start <= pos && pos < p.end)
            .or_else(|| parts.iter().rposition(|p| p.start <= pos))?;
        let block = &parts[pi].data;
        let mut npos = (pos - parts[pi].start).min(block.len());
        let gt = find(block, npos, b'>');
        let lt = find(block, npos, b'<');
        if let Some(g) = gt
            && (lt == Some(npos) || lt.is_none_or(|l| g < l))
        {
            npos = g + 1;
        }
        Some((pi, id_before(&block[..npos])))
    };

    let res_name = |n: usize| res.iter().find(|r| r.number == n).map(|r| r.name.as_str());
    let flow_name = |n: usize, data: &[u8]| {
        if looks_svg(data) {
            format!("flow{n:04}.svg")
        } else {
            format!("flow{n:04}.css")
        }
    };
    let rewrite = |data: &[u8]| -> Vec<u8> {
        let mut out = Vec::with_capacity(data.len());
        let mut i = 0;
        while i < data.len() {
            if data[i] == b'k' && data[i..].starts_with(b"kindle:") {
                let rest = &data[i + 7..];
                if let Some(r) = rest.strip_prefix(b"pos:fid:") {
                    // kindle:pos:fid:XXXX:off:YYYYYYYYYY
                    let fid_end = r.iter().position(|&c| c == b':').unwrap_or(r.len());
                    let off = r[fid_end..].strip_prefix(b":off:").unwrap_or(&[]);
                    let off_end = off
                        .iter()
                        .position(|c| !c.is_ascii_alphanumeric())
                        .unwrap_or(off.len());
                    if let (Some(fid), Some(o)) = (base32(&r[..fid_end]), base32(&off[..off_end])) {
                        if let Some((pi, id)) = target(fid, o) {
                            out.extend_from_slice(part_name(pi).as_bytes());
                            if let Some(id) = id {
                                out.push(b'#');
                                out.extend_from_slice(id.as_bytes());
                            }
                        }
                        i += 7 + 8 + fid_end + 5 + off_end;
                        continue;
                    }
                } else if let Some(r) = rest.strip_prefix(b"embed:") {
                    let end = r
                        .iter()
                        .position(|c| !c.is_ascii_alphanumeric())
                        .unwrap_or(r.len());
                    if let Some(name) = base32(&r[..end]).and_then(res_name) {
                        out.extend_from_slice(name.as_bytes());
                        i += 7 + 6 + end;
                        i += query_len(&data[i..]);
                        continue;
                    }
                } else if let Some(r) = rest.strip_prefix(b"flow:") {
                    let end = r
                        .iter()
                        .position(|c| !c.is_ascii_alphanumeric())
                        .unwrap_or(r.len());
                    if let Some(n) = base32(&r[..end]) {
                        let fd = flows.get(n).map_or(&[][..], |&(a, b)| &text[a..b]);
                        out.extend_from_slice(flow_name(n, fd).as_bytes());
                        i += 7 + 5 + end;
                        i += query_len(&data[i..]);
                        continue;
                    }
                }
            }
            out.push(data[i]);
            i += 1;
        }
        out
    };

    let mut book = Book::default();
    for (i, p) in parts.iter().enumerate() {
        book.files.push(File {
            name: part_name(i),
            media_type: "application/xhtml+xml",
            data: aid_ids(&rewrite(&p.data)),
            spine: true,
        });
    }
    for (n, &(a, b)) in flows.iter().enumerate().skip(1) {
        let data = &text[a..b];
        let svg = looks_svg(data);
        book.files.push(File {
            name: flow_name(n, data),
            media_type: if svg { "image/svg+xml" } else { "text/css" },
            data: rewrite(data),
            spine: false,
        });
    }

    if let Some(at) = h.rel(h.ncx)
        && let Ok((entries, cncx)) = index::read(records, at)
    {
        book.toc = tree(
            entries
                .iter()
                .map(|e| (parent(e), toc_item(e, &cncx, &target)))
                .collect(),
        );
    }
    Ok(book)
}

fn parent(e: &Entry) -> Option<usize> {
    e.first(21).map(|p| p as usize)
}

fn toc_item(
    e: &Entry,
    cncx: &[&[u8]],
    target: &dyn Fn(usize, usize) -> Option<(usize, Option<String>)>,
) -> TocItem {
    let label = e
        .first(3)
        .map(|o| index::cncx_string(cncx, o))
        .unwrap_or_default();
    let href = e
        .tag(6)
        .filter(|v| v.len() >= 2)
        .and_then(|v| target(v[0] as usize, v[1] as usize))
        .map(|(pi, id)| match id {
            Some(id) => format!("{}#{id}", part_name(pi)),
            None => part_name(pi),
        })
        .unwrap_or_else(|| part_name(0));
    TocItem {
        label,
        href,
        children: Vec::new(),
    }
}

fn looks_svg(data: &[u8]) -> bool {
    let head = &data[..data.len().min(512)];
    head.windows(4).any(|w| w == b"<svg")
}

/// Length of a `?mime=…` query after a `kindle:` URL.
fn query_len(d: &[u8]) -> usize {
    if d.first() != Some(&b'?') {
        return 0;
    }
    d.iter()
        .position(|&c| matches!(c, b'"' | b'\'' | b')' | b' ' | b'>'))
        .unwrap_or(d.len())
}

fn find(d: &[u8], from: usize, c: u8) -> Option<usize> {
    d.get(from..)?
        .iter()
        .position(|&b| b == c)
        .map(|p| p + from)
}

/// The value of attribute `name` in a tag (`<p id="x" …>`).
fn attr<'a>(tag: &'a [u8], name: &[u8]) -> Option<&'a [u8]> {
    let mut i = 0;
    while let Some(p) = tag
        .get(i..)?
        .windows(name.len() + 1)
        .position(|w| w[..name.len()].eq_ignore_ascii_case(name) && w[name.len()] == b'=')
    {
        let at = i + p;
        let before = at.checked_sub(1).map(|j| tag[j]);
        i = at + name.len() + 1;
        if before.is_some_and(|b| !b.is_ascii_whitespace()) {
            continue;
        }
        let q = *tag.get(i)?;
        if q == b'"' || q == b'\'' {
            let end = tag[i + 1..].iter().position(|&c| c == q)?;
            return Some(&tag[i + 1..i + 1 + end]);
        }
        let end = tag[i..]
            .iter()
            .position(|c| c.is_ascii_whitespace() || *c == b'>' || *c == b'/')
            .unwrap_or(tag.len() - i);
        return Some(&tag[i..i + end]);
    }
    None
}

/// The id (or name, or `aid` turned into an id) of the nearest tag before
/// the end of `d` that has one.
fn id_before(d: &[u8]) -> Option<String> {
    let mut end = d.len();
    while let Some(lt) = d[..end].iter().rposition(|&c| c == b'<') {
        let gt = find(d, lt, b'>').unwrap_or(d.len());
        let tag = &d[lt..gt.min(d.len())];
        // A place in the body itself is the top of the file.
        if tag.starts_with(b"<body ") || tag == b"<body" {
            return None;
        }
        if tag.starts_with(b"<meta ") {
            end = lt;
            continue;
        }
        if let Some(v) = attr(tag, b"id").or_else(|| attr(tag, b"name")) {
            return Some(String::from_utf8_lossy(v).into_owned());
        }
        if let Some(v) = attr(tag, b"aid") {
            return Some(format!("aid-{}", String::from_utf8_lossy(v)));
        }
        end = lt;
    }
    None
}

/// Gives every tag with an `aid` and no `id` the id `aid-…`, so links that
/// resolved to an aid have a target.
fn aid_ids(d: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(d.len() + d.len() / 32);
    let mut i = 0;
    while let Some(p) = find(d, i, b'<') {
        out.extend_from_slice(&d[i..p]);
        let gt = find(d, p, b'>').unwrap_or(d.len() - 1);
        let tag = &d[p..=gt];
        match attr(tag, b"aid") {
            Some(aid) if attr(tag, b"id").is_none() && tag.get(1) != Some(&b'/') => {
                let name_end = tag[1..]
                    .iter()
                    .position(|c| c.is_ascii_whitespace() || *c == b'>' || *c == b'/')
                    .map_or(tag.len(), |e| e + 1);
                out.extend_from_slice(&tag[..name_end]);
                out.extend_from_slice(b" id=\"aid-");
                out.extend_from_slice(aid);
                out.push(b'"');
                out.extend_from_slice(&tag[name_end..]);
            }
            _ => out.extend_from_slice(tag),
        }
        i = gt + 1;
    }
    out.extend_from_slice(d.get(i..).unwrap_or(&[]));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helpers() {
        assert_eq!(base32(b"0001"), Some(1));
        assert_eq!(base32(b"000V"), Some(31));
        assert_eq!(base32(b"0010"), Some(32));
        assert_eq!(attr(b"<p class=x id=\"a1\">", b"id"), Some(&b"a1"[..]));
        assert_eq!(attr(b"<p aid='7'>", b"id"), None);
        assert_eq!(
            id_before(b"<div id=\"top\"><p aid=\"3\">x</p><span>"),
            Some("aid-3".into())
        );
        assert_eq!(id_before(b"<body aid=\"0\">"), None);
        assert_eq!(
            aid_ids(b"<p aid=\"3\">x</p><b id=\"k\" aid=\"4\"/>"),
            b"<p id=\"aid-3\" aid=\"3\">x</p><b id=\"k\" aid=\"4\"/>"
        );
        assert_eq!(query_len(b"?mime=image/jpg\" />"), 15);
    }
}
