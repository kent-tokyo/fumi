//! CHM (Microsoft Compiled HTML Help): an ITSF container of HTML pages,
//! mostly LZX-compressed, with a contents file (`.hhc`).
//!
//! Pages keep their HTML (decoded to UTF-8) and their paths, so links,
//! images and styles between them still resolve; the reading order and the
//! contents come from the `.hhc` file.

use std::collections::{HashMap, HashSet};

use fumi_text::{Package, Resource, Section, guess_language, html_charset};

use crate::{Error, MAX_BYTES, le16, le32, le64};

/// More directory entries than any real help file has.
const MAX_ENTRIES: usize = 100_000;

/// Whether a file is CHM.
#[must_use]
pub fn is_chm(bytes: &[u8]) -> bool {
    bytes.starts_with(b"ITSF")
}

struct Entry {
    section: u64,
    offset: u64,
    length: u64,
}

/// Reads a variable-length big-endian 7-bit integer.
fn encint(d: &[u8], at: &mut usize) -> Option<u64> {
    let mut v: u64 = 0;
    for _ in 0..10 {
        let b = *d.get(*at)?;
        *at += 1;
        v = (v << 7) | u64::from(b & 0x7F);
        if b & 0x80 == 0 {
            return Some(v);
        }
    }
    None
}

fn directory(bytes: &[u8]) -> Result<(Vec<(String, Entry)>, usize), Error> {
    let header_len = le32(bytes, 8).ok_or(Error::Malformed("CHM header"))? as usize;
    let dir = le64(bytes, 0x48).ok_or(Error::Malformed("CHM header"))? as usize;
    let dir_len = le64(bytes, 0x50).ok_or(Error::Malformed("CHM header"))? as usize;
    let content = if header_len >= 0x60 {
        le64(bytes, 0x58).ok_or(Error::Malformed("CHM header"))? as usize
    } else {
        dir.saturating_add(dir_len)
    };
    if dir > bytes.len() || bytes.get(dir..dir + 4) != Some(b"ITSP") {
        return Err(Error::Malformed("CHM directory"));
    }
    let itsp_len = le32(bytes, dir + 8).ok_or(Error::Malformed("CHM directory"))? as usize;
    let chunk = le32(bytes, dir + 0x10).ok_or(Error::Malformed("CHM directory"))? as usize;
    let chunks = le32(bytes, dir + 0x2C).ok_or(Error::Malformed("CHM directory"))? as usize;
    if chunk < 0x14 {
        return Err(Error::Malformed("CHM directory"));
    }
    let mut out = Vec::new();
    for i in 0..chunks {
        let start = dir
            .saturating_add(itsp_len)
            .saturating_add(i.saturating_mul(chunk));
        let Some(c) = bytes.get(start..start.saturating_add(chunk)) else {
            break;
        };
        if &c[..4] != b"PMGL" {
            continue;
        }
        let free = le32(c, 4).unwrap_or(0) as usize;
        let end = chunk.saturating_sub(free);
        let mut at = 0x14;
        while at < end {
            let Some(len) = encint(c, &mut at) else { break };
            let end_of_name = usize::try_from(len).map_or(usize::MAX, |l| at.saturating_add(l));
            let Some(name) = c.get(at..end_of_name) else {
                break;
            };
            at = end_of_name;
            let (Some(section), Some(offset), Some(length)) =
                (encint(c, &mut at), encint(c, &mut at), encint(c, &mut at))
            else {
                break;
            };
            if out.len() >= MAX_ENTRIES {
                return Err(Error::Malformed("too many files in the CHM file"));
            }
            out.push((
                String::from_utf8_lossy(name).into_owned(),
                Entry {
                    section,
                    offset,
                    length,
                },
            ));
        }
    }
    Ok((out, content))
}

fn window(size: u64) -> Option<lzxd::WindowSize> {
    use lzxd::WindowSize as W;
    Some(match size {
        0x8000 => W::KB32,
        0x1_0000 => W::KB64,
        0x2_0000 => W::KB128,
        0x4_0000 => W::KB256,
        0x8_0000 => W::KB512,
        0x10_0000 => W::MB1,
        0x20_0000 => W::MB2,
        0x40_0000 => W::MB4,
        0x80_0000 => W::MB8,
        0x100_0000 => W::MB16,
        0x200_0000 => W::MB32,
        _ => return None,
    })
}

const MS_COMPRESSED: &str = "::DataSpace/Storage/MSCompressed/";
const RESET_TABLE: &str =
    "Transform/{7FC28940-9D31-11D0-9B27-00A0C91E9C7C}/InstanceData/ResetTable";

/// The files of a CHM: path → bytes.
struct Chm<'a> {
    bytes: &'a [u8],
    entries: Vec<(String, Entry)>,
    /// Name → first entry of that name.
    index: HashMap<String, usize>,
    content: usize,
    /// Section 1 (MSCompressed), decompressed, when any file needs it.
    section1: Option<Vec<u8>>,
}

impl<'a> Chm<'a> {
    fn open(bytes: &'a [u8]) -> Result<Self, Error> {
        if !is_chm(bytes) {
            return Err(Error::NotThisFormat);
        }
        let (entries, content) = directory(bytes)?;
        let mut index = HashMap::with_capacity(entries.len());
        for (i, (name, _)) in entries.iter().enumerate() {
            index.entry(name.clone()).or_insert(i);
        }
        let mut chm = Chm {
            bytes,
            entries,
            index,
            content,
            section1: None,
        };
        if chm
            .entries
            .iter()
            .any(|(_, e)| e.section == 1 && e.length > 0)
        {
            chm.section1 = Some(chm.decompress()?);
        }
        Ok(chm)
    }

    fn raw(&self, name: &str) -> Option<&'a [u8]> {
        let e = &self.entries[*self.index.get(name)?].1;
        if e.section != 0 {
            return None;
        }
        let start = self.content.checked_add(usize::try_from(e.offset).ok()?)?;
        self.bytes
            .get(start..start.checked_add(usize::try_from(e.length).ok()?)?)
    }

    fn decompress(&self) -> Result<Vec<u8>, Error> {
        let err = Error::Malformed("CHM compressed section");
        let control = self
            .raw(&format!("{MS_COMPRESSED}ControlData"))
            .ok_or(err.clone())?;
        let data = self
            .raw(&format!("{MS_COMPRESSED}Content"))
            .ok_or(err.clone())?;
        let table = self
            .raw(&format!("{MS_COMPRESSED}{RESET_TABLE}"))
            .ok_or(err.clone())?;
        if control.get(4..8) != Some(b"LZXC") {
            return Err(err);
        }
        let version = le32(control, 8).ok_or(err.clone())?;
        let mut reset_interval = u64::from(le32(control, 12).ok_or(err.clone())?);
        let mut window_size = u64::from(le32(control, 16).ok_or(err.clone())?);
        let windows_per_reset = u64::from(le32(control, 20).unwrap_or(1).max(1));
        if version == 2 {
            reset_interval = reset_interval.saturating_mul(0x8000);
            window_size = window_size.saturating_mul(0x8000);
        }
        let blocks = le32(table, 4).ok_or(err.clone())? as usize;
        let table_at = le32(table, 12).ok_or(err.clone())? as usize;
        let total = le64(table, 16).ok_or(err.clone())? as usize;
        let compressed = (le64(table, 24).ok_or(err.clone())? as usize).min(data.len());
        let block_len = le64(table, 32).ok_or(err.clone())? as usize;
        if block_len != 0x8000 {
            return Err(Error::Malformed("CHM block size"));
        }
        let half = (window_size / 2).max(1);
        let reset_every =
            usize::try_from((reset_interval / half).saturating_mul(windows_per_reset))
                .unwrap_or(usize::MAX)
                .max(1);
        if total > MAX_BYTES {
            return Err(Error::Malformed("CHM content is too large"));
        }
        let mut lzx =
            lzxd::Lzxd::new(window(window_size).ok_or(Error::Malformed("CHM window size"))?);
        let mut out = Vec::with_capacity(total.min(64 << 20));
        for i in 0..blocks {
            if out.len() >= total {
                break;
            }
            if i > 0 && i % reset_every == 0 {
                lzx.reset();
            }
            let entry = |i: usize| {
                let at = table_at.saturating_add(i.saturating_mul(8));
                table.get(at..).and_then(|t| le64(t, 0))
            };
            let from = entry(i).ok_or(err.clone())? as usize;
            let to = if i + 1 < blocks {
                entry(i + 1).ok_or(err.clone())? as usize
            } else {
                compressed
            };
            let chunk = data.get(from..to.max(from)).ok_or(err.clone())?;
            let len = block_len.min(total - out.len());
            let frame = lzx.decompress_next(chunk, len).map_err(|_| err.clone())?;
            out.extend_from_slice(frame);
        }
        Ok(out)
    }

    fn file(&self, name: &str) -> Option<&[u8]> {
        let e = &self.entries[*self.index.get(name)?].1;
        match e.section {
            0 => self.raw(name),
            1 => {
                let s = self.section1.as_deref()?;
                let start = usize::try_from(e.offset).ok()?;
                s.get(start..start.checked_add(usize::try_from(e.length).ok()?)?)
            }
            _ => None,
        }
    }
}

/// The `#SYSTEM` file: contents file, default page, title.
#[derive(Default)]
struct System {
    contents: String,
    default: String,
    title: Vec<u8>,
}

fn system(chm: &Chm<'_>) -> System {
    let mut s = System::default();
    let Some(d) = chm.file("/#SYSTEM") else {
        return s;
    };
    let mut at = 4;
    while let (Some(code), Some(len)) = (le16(d, at), le16(d, at + 2)) {
        let Some(v) = d.get(at + 4..at + 4 + usize::from(len)) else {
            break;
        };
        let v = &v[..v.iter().position(|&b| b == 0).unwrap_or(v.len())];
        match code {
            0 => s.contents = String::from_utf8_lossy(v).into_owned(),
            2 => s.default = String::from_utf8_lossy(v).into_owned(),
            3 => s.title = v.to_vec(),
            _ => {}
        }
        at += 4 + usize::from(len);
    }
    s
}

/// The encoding and language for a Windows language id.
fn lcid(id: u32) -> (&'static str, &'static str) {
    match id & 0xFFFF {
        0x0804 | 0x1004 => ("gbk", "zh-Hans"),
        0x0404 | 0x0C04 | 0x1404 => ("big5", "zh-Hant"),
        0x0411 => ("shift_jis", "ja"),
        0x0412 => ("euc-kr", "ko"),
        0x0419 => ("windows-1251", "ru"),
        0x0422 => ("windows-1251", "uk"),
        0x0415 => ("windows-1250", "pl"),
        0x0405 => ("windows-1250", "cs"),
        0x0408 => ("windows-1253", "el"),
        0x041F => ("windows-1254", "tr"),
        0x040D => ("windows-1255", "he"),
        0x0401 => ("windows-1256", "ar"),
        0x041E => ("windows-874", "th"),
        0x042A => ("windows-1258", "vi"),
        0x0407 => ("windows-1252", "de"),
        0x040C => ("windows-1252", "fr"),
        0x0410 => ("windows-1252", "it"),
        0x0C0A | 0x040A => ("windows-1252", "es"),
        0x0416 | 0x0816 => ("windows-1252", "pt"),
        0x0413 => ("windows-1252", "nl"),
        0x0409 | 0x0809 => ("windows-1252", "en"),
        _ => ("windows-1252", ""),
    }
}

/// Replaces the declared charset of an HTML document with UTF-8.
fn declare_utf8(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let mut head_end = lower.find("<body").unwrap_or(lower.len().min(4096));
    while !lower.is_char_boundary(head_end) {
        head_end -= 1;
    }
    let mut out = String::with_capacity(html.len());
    let mut at = 0;
    let mut from = 0;
    while let Some(p) = lower.get(from..head_end).and_then(|h| h.find("charset=")) {
        let v = from + p + "charset=".len();
        let v = v + lower[v..].len() - lower[v..].trim_start_matches(['"', '\'']).len();
        let end = lower[v..]
            .find(|c: char| {
                !(c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' || c == ':')
            })
            .map_or(lower.len(), |e| v + e);
        out.push_str(&html[at..v]);
        out.push_str("utf-8");
        at = end;
        from = end;
    }
    out.push_str(&html[at..]);
    out
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(p) = rest.find('&') {
        out.push_str(&rest[..p]);
        rest = &rest[p..];
        let Some(e) = rest.bytes().take(12).position(|b| b == b';') else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let name = &rest[1..e];
        let c = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some('\u{A0}'),
            _ => name.strip_prefix('#').and_then(|n| {
                match n.strip_prefix(['x', 'X']) {
                    Some(h) => u32::from_str_radix(h, 16).ok(),
                    None => n.parse().ok(),
                }
                .and_then(char::from_u32)
            }),
        };
        match c {
            Some(c) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(p) = lower[from..].find(name) {
        let p = from + p;
        from = p + name.len();
        let before = lower[..p].chars().next_back();
        if !before.is_some_and(char::is_whitespace) {
            continue;
        }
        let rest = lower[from..].trim_start();
        let Some(rest) = rest.strip_prefix('=') else {
            continue;
        };
        let start = lower.len() - rest.trim_start().len();
        let tail = &tag[start..];
        let value = match tail.chars().next() {
            Some(q @ ('"' | '\'')) => tail[1..].split(q).next().unwrap_or(""),
            _ => tail
                .split(|c: char| c.is_whitespace() || c == '>' || c == '/')
                .next()
                .unwrap_or(""),
        };
        return Some(unescape(value));
    }
    None
}

/// Contents entries from an `.hhc` file: (depth, name, local).
fn hhc(text: &str) -> Vec<(u8, String, String)> {
    let mut out = Vec::new();
    let mut depth: u8 = 0;
    let mut current: Option<(String, String)> = None;
    let mut rest = text;
    while let Some(p) = rest.find('<') {
        rest = &rest[p..];
        let end = rest.find('>').map_or(rest.len(), |e| e + 1);
        let tag = &rest[..end];
        rest = &rest[end..];
        let lower = tag.to_ascii_lowercase();
        let name: String = lower[1..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '/')
            .collect();
        match name.as_str() {
            "ul" => depth = depth.saturating_add(1),
            "/ul" => depth = depth.saturating_sub(1),
            "object" => {
                if attr(tag, "type").is_some_and(|t| t.eq_ignore_ascii_case("text/sitemap")) {
                    current = Some((String::new(), String::new()));
                }
            }
            "param" => {
                if let Some((n, l)) = current.as_mut() {
                    let key = attr(tag, "name").unwrap_or_default().to_ascii_lowercase();
                    let value = attr(tag, "value").unwrap_or_default();
                    if key == "name" && n.is_empty() {
                        *n = value.trim().to_string();
                    } else if key == "local" && l.is_empty() {
                        *l = value.trim().to_string();
                    }
                }
            }
            "/object" => {
                if let Some((n, l)) = current.take()
                    && !n.is_empty()
                {
                    out.push((depth.max(1), n, l));
                }
            }
            _ => {}
        }
    }
    out
}

/// A contents link as a path inside the book (no leading `/`) and its
/// fragment.
fn local_path(local: &str) -> (String, String) {
    // "ms-its:book.chm::/page.htm" and "book.chm::/page.htm" point inside
    // the (same) file.
    let local = local.rsplit("::").next().unwrap_or(local);
    let local = local.trim_start_matches('/').replace('\\', "/");
    match local.split_once('#') {
        Some((p, f)) => (p.to_string(), f.to_string()),
        None => (local, String::new()),
    }
}

fn is_html(path: &str) -> bool {
    let p = path.to_ascii_lowercase();
    p.ends_with(".htm") || p.ends_with(".html") || p.ends_with(".xhtml")
}

/// Converts a CHM book to an EPUB 3. `decode(label, bytes)` decodes text
/// in a legacy encoding (a WHATWG encoding label) to a string.
pub fn chm_to_epub(bytes: &[u8], decode: &dyn Fn(&str, &[u8]) -> String) -> Result<Vec<u8>, Error> {
    let chm = Chm::open(bytes)?;
    let (charset, lcid_lang) = lcid(le32(bytes, 0x14).unwrap_or(0));
    let decode_html = |data: &[u8]| -> String {
        let declared = html_charset(data);
        let label = if !declared.is_empty() {
            declared
        } else if std::str::from_utf8(data).is_ok() {
            "utf-8".into()
        } else {
            charset.into()
        };
        if label == "utf-8" {
            String::from_utf8_lossy(data).into_owned()
        } else {
            decode(&label, data)
        }
    };
    let sys = system(&chm);
    // Files by lowercase path (CHM paths are case-insensitive).
    let files: Vec<&str> = chm
        .entries
        .iter()
        .map(|(n, _)| n.as_str())
        .filter(|n| {
            n.starts_with('/') && !n.starts_with("/#") && !n.starts_with("/$") && !n.ends_with('/')
        })
        .collect();
    let by_lower: HashMap<String, &str> = files
        .iter()
        .map(|n| (n[1..].to_ascii_lowercase(), &n[1..]))
        .collect();
    let find = |p: &str| by_lower.get(&p.to_ascii_lowercase()).copied();

    // Contents.
    let hhc_path = find(&local_path(&sys.contents).0)
        .map(str::to_string)
        .or_else(|| {
            files
                .iter()
                .find(|n| n.to_ascii_lowercase().ends_with(".hhc"))
                .map(|n| n[1..].to_string())
        });
    let entries = hhc_path
        .as_deref()
        .and_then(|p| chm.file(&format!("/{p}")))
        .map(|d| hhc(&decode_html(d)))
        .unwrap_or_default();
    let mut order: Vec<&str> = Vec::new();
    let mut ordered: HashSet<&str> = HashSet::new();
    let mut flat: Vec<(u8, String, String)> = Vec::new();
    // For each entry, the first page at or below it: a folder without a page
    // points there.
    let mut targets = vec![None; entries.len()];
    let mut next = None;
    for (i, (_, _, local)) in entries.iter().enumerate().rev() {
        let (p, f) = local_path(local);
        if let Some(p) = find(&p).filter(|p| is_html(p)) {
            next = Some((p, f));
        }
        targets[i] = next.clone();
    }
    for ((depth, name, _), target) in entries.iter().zip(targets) {
        let Some((path, frag)) = target else { continue };
        if ordered.insert(path) {
            order.push(path);
        }
        let href = if frag.is_empty() {
            path.to_string()
        } else {
            format!("{path}#{frag}")
        };
        flat.push(((*depth).min(6), name.clone(), href));
    }
    if let Some(d) = find(&local_path(&sys.default).0).filter(|p| is_html(p))
        && ordered.insert(d)
    {
        order.insert(0, d);
    }
    if order.is_empty() {
        let mut all: Vec<&str> = files
            .iter()
            .map(|n| &n[1..])
            .filter(|n| is_html(n))
            .collect();
        all.sort_unstable();
        order = all;
    }
    if order.is_empty() {
        return Err(Error::Malformed("no pages in the CHM file"));
    }

    // Entries may share bytes, so the pages and resources are bounded too.
    let mut total = 0usize;
    for n in &files {
        total = total.saturating_add(chm.file(n).map_or(0, <[u8]>::len));
        if total > MAX_BYTES {
            return Err(Error::Malformed("CHM content is too large"));
        }
    }
    let ordered: HashSet<&str> = order.iter().copied().collect();

    let mut sections = Vec::new();
    let mut sample = String::new();
    for path in &order {
        let Some(data) = chm.file(&format!("/{path}")) else {
            continue;
        };
        let html = declare_utf8(&decode_html(data));
        if sample.len() < 8192 {
            sample.push_str(&html);
        }
        sections.push(Section {
            path: (*path).to_string(),
            content: html,
        });
    }
    let mut resources = Vec::new();
    for n in &files {
        let path = &n[1..];
        let lower = path.to_ascii_lowercase();
        if ordered.contains(path)
            || lower.ends_with(".hhc")
            || lower.ends_with(".hhk")
            || matches!(path, "mimetype" | "content.opf" | "fumi-nav.xhtml")
            || lower.starts_with("meta-inf/")
        {
            continue;
        }
        let Some(data) = chm.file(n) else { continue };
        let data = if is_html(path) {
            declare_utf8(&decode_html(data)).into_bytes()
        } else {
            data.to_vec()
        };
        resources.push(Resource {
            path: path.to_string(),
            data,
        });
    }

    let mut title = if sys.title.is_empty() {
        String::new()
    } else if std::str::from_utf8(&sys.title).is_ok() {
        String::from_utf8_lossy(&sys.title).into_owned()
    } else {
        decode(charset, &sys.title)
    };
    if title.trim().is_empty() {
        title = flat.first().map(|f| f.1.clone()).unwrap_or_default();
    }
    let language = if lcid_lang.is_empty() {
        guess_language(&sample).to_string()
    } else {
        lcid_lang.to_string()
    };
    let package = Package {
        title: title.trim().to_string(),
        authors: Vec::new(),
        language,
        sections,
        toc: Package::toc_tree(&flat),
        resources,
        page_progression: String::new(),
    };
    Ok(package.to_epub())
}

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn text_that_is_not_ascii() {
        // Slicing at a fixed byte count would cut these characters in half.
        assert_eq!(unescape("&ああああ &amp;"), "&ああああ &");
        let html = format!("<meta charset=x>{}é", " ".repeat(4096 - 17));
        assert!(declare_utf8(&html).contains("charset=utf-8"));
    }
}
