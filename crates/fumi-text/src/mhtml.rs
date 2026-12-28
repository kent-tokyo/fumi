//! MHTML (`.mht`, "web page, complete" in one file): a MIME multipart of an
//! HTML document and what it uses, repacked as a ZIP for the HTML converter.

/// The most parts read from one file.
const MAX_PARTS: usize = 2000;

struct Part<'a> {
    content_type: String,
    encoding: String,
    location: String,
    id: String,
    body: &'a [u8],
}

fn find(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    haystack
        .get(from..)?
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| p + from)
}

/// The header lines before the first blank line, and where the body starts.
fn headers(data: &[u8]) -> (Vec<(String, String)>, usize) {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut at = 0;
    while at < data.len() {
        let end = find(data, b"\n", at).unwrap_or(data.len());
        let line = String::from_utf8_lossy(&data[at..end]);
        let line = line.trim_end_matches('\r');
        at = end + 1;
        if line.is_empty() {
            break;
        }
        if line.starts_with([' ', '\t']) {
            if let Some(last) = out.last_mut() {
                last.1.push(' ');
                last.1.push_str(line.trim());
            }
        } else if let Some((name, value)) = line.split_once(':') {
            out.push((name.to_ascii_lowercase(), value.trim().to_owned()));
        }
    }
    (out, at.min(data.len()))
}

fn header<'h>(headers: &'h [(String, String)], name: &str) -> &'h str {
    headers
        .iter()
        .find(|h| h.0 == name)
        .map_or("", |h| h.1.as_str())
}

/// The value of `key=` in a header such as `Content-Type`.
fn parameter(value: &str, key: &str) -> Option<String> {
    value.split(';').skip(1).find_map(|p| {
        let (k, v) = p.split_once('=')?;
        k.trim()
            .eq_ignore_ascii_case(key)
            .then(|| v.trim().trim_matches('"').to_owned())
    })
}

fn quoted_printable(data: &[u8]) -> Vec<u8> {
    let hex = |b: u8| (b as char).to_digit(16);
    let mut out = Vec::with_capacity(data.len());
    let mut i = 0;
    while i < data.len() {
        if data[i] != b'=' {
            out.push(data[i]);
            i += 1;
            continue;
        }
        match (data.get(i + 1), data.get(i + 2)) {
            // A soft line break.
            (Some(b'\r'), Some(b'\n')) => i += 3,
            (Some(b'\n'), _) => i += 2,
            (Some(&a), Some(&b)) => match (hex(a), hex(b)) {
                (Some(a), Some(b)) => {
                    out.push((a * 16 + b) as u8);
                    i += 3;
                }
                _ => {
                    out.push(b'=');
                    i += 1;
                }
            },
            _ => {
                out.push(b'=');
                i += 1;
            }
        }
    }
    out
}

fn decode(part: &Part<'_>) -> Vec<u8> {
    match part.encoding.as_str() {
        "quoted-printable" => quoted_printable(part.body),
        "base64" => std::str::from_utf8(part.body)
            .ok()
            .and_then(fumi_core::base64::decode)
            .unwrap_or_default(),
        _ => part.body.to_vec(),
    }
}

fn extension(content_type: &str) -> &'static str {
    match content_type.split(';').next().unwrap_or("").trim() {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/svg+xml" => "svg",
        "text/css" => "css",
        "text/html" | "application/xhtml+xml" => "html",
        _ => "bin",
    }
}

/// Whether a file is MHTML: MIME headers announcing `multipart/related`.
#[must_use]
pub fn is_mhtml(bytes: &[u8]) -> bool {
    let (h, _) = headers(&bytes[..bytes.len().min(4096)]);
    header(&h, "content-type")
        .to_ascii_lowercase()
        .starts_with("multipart/related")
}

/// Repacks an MHTML file as a ZIP holding `index.html` and its resources,
/// with the references to them rewritten. `None` when it is not MHTML.
#[must_use]
pub fn mhtml_to_zip(bytes: &[u8]) -> Option<Vec<u8>> {
    let (top, start) = headers(bytes);
    let boundary = parameter(header(&top, "content-type"), "boundary")?;
    let marker = format!("--{boundary}").into_bytes();
    let mut parts = Vec::new();
    let mut at = find(bytes, &marker, start)?;
    while parts.len() < MAX_PARTS {
        let from = at + marker.len();
        // The closing delimiter ends with two more hyphens.
        if bytes.get(from..from + 2) == Some(b"--") {
            break;
        }
        let from = find(bytes, b"\n", from)? + 1;
        let end = find(bytes, &marker, from).unwrap_or(bytes.len());
        let (h, body_at) = headers(&bytes[from..end]);
        let mut body = &bytes[from + body_at..end];
        body = body.strip_suffix(b"\n").unwrap_or(body);
        body = body.strip_suffix(b"\r").unwrap_or(body);
        parts.push(Part {
            content_type: header(&h, "content-type").to_owned(),
            encoding: header(&h, "content-transfer-encoding").to_ascii_lowercase(),
            location: header(&h, "content-location").to_owned(),
            id: header(&h, "content-id").trim_matches(['<', '>']).to_owned(),
            body,
        });
        if end == bytes.len() {
            break;
        }
        at = end;
    }
    let main = parts.iter().position(|p| {
        let t = p.content_type.to_ascii_lowercase();
        t.starts_with("text/html") || t.starts_with("application/xhtml+xml")
    })?;

    let mut files = Vec::new();
    // What to replace in the document: each way a part is referred to.
    let mut references: Vec<(Vec<u8>, String)> = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        if i == main {
            continue;
        }
        let name = format!("res/{i}.{}", extension(&part.content_type));
        if !part.location.is_empty() {
            references.push((part.location.clone().into_bytes(), name.clone()));
            if part.location.contains('&') {
                references.push((
                    part.location.replace('&', "&amp;").into_bytes(),
                    name.clone(),
                ));
            }
        }
        if !part.id.is_empty() {
            references.push((format!("cid:{}", part.id).into_bytes(), name.clone()));
        }
        files.push((name, decode(part)));
    }
    // Longest first, so that a URL does not replace part of a longer one.
    references.sort_by_key(|r| std::cmp::Reverse(r.0.len()));

    let html = decode(&parts[main]);
    let mut out = Vec::with_capacity(html.len());
    if let Some(charset) = parameter(&parts[main].content_type, "charset")
        && crate::html_charset(&html).is_empty()
        && charset
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        out.extend_from_slice(format!("<meta charset=\"{charset}\">").as_bytes());
    }
    let mut i = 0;
    while i < html.len() {
        // References are quoted attribute values or `url(…)`.
        let opens = i > 0 && matches!(html[i - 1], b'"' | b'\'' | b'(');
        let found = opens
            .then(|| {
                references.iter().find(|(from, _)| {
                    html[i..].starts_with(from)
                        && matches!(html.get(i + from.len()), Some(b'"' | b'\'' | b')' | b'#'))
                })
            })
            .flatten();
        match found {
            Some((from, to)) => {
                out.extend_from_slice(to.as_bytes());
                i += from.len();
            }
            None => {
                out.push(html[i]);
                i += 1;
            }
        }
    }
    files.insert(0, ("index.html".to_owned(), out));
    fumi_core::zip::write_stored(&files)
}
