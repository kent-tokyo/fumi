//! Author-defined comic panels for panel view: fumi's panel metadata, read
//! from a `fumi-panels.json` sidecar in the comic (or beside loose page
//! images) or given by the embedding page. It is a fumi extension, not part
//! of ComicInfo.xml.
//!
//! Version 1:
//!
//! ```json
//! {
//!   "fumiPanels": 1,
//!   "pages": [
//!     { "page": 0, "panels": [{ "x": 0.5, "y": 0, "w": 0.5, "h": 0.4 }] },
//!     { "path": "vol1/p002.jpg", "panels": [] }
//!   ]
//! }
//! ```
//!
//! - A page is named by `page`, its zero-based index in reading order, or by
//!   `path`, the image's path in the archive (or the file name of a loose
//!   image; a bare file name also matches a page in a folder when no other
//!   page has that name). An entry naming no page of the book is ignored, and
//!   so is a later entry for a page already given.
//! - `panels` are visited in the order listed. Each is a rectangle in
//!   fractions of the page image: `x`, `y` from its top left corner, `w`, `h`
//!   its size. Overlapping and gutter-crossing panels are fine.
//! - A panel with coordinates that are not finite numbers, a size that is
//!   not positive or that lies outside the page is ignored (values within
//!   0.001 of the edge are clamped). A page whose panels are all ignored
//!   falls back to detection; `"panels": []` shows the page whole.
//! - Data of another version, or not an object of this shape, is ignored as
//!   a whole: panels are detected from the images as without it.

use std::collections::HashMap;

use crate::json::Value;

/// At most this many page entries are read.
pub const MAX_PAGES: usize = 100_000;
/// At most this many panels are read per page.
pub const MAX_PANELS: usize = 256;

const SLACK: f64 = 0.001;

/// A panel as fractions of the page: x, y, width, height in 0..=1.
pub type Rect = [f64; 4];

/// Parses and validates panel metadata against a book's pages (`paths`, in
/// reading order): the panels per page index, in the order given, or `None`
/// when the data is unusable as a whole.
pub fn parse(json: &str, paths: &[impl AsRef<str>]) -> Option<Vec<(usize, Vec<Rect>)>> {
    let doc = Value::parse(json)?;
    if doc.get("fumiPanels")?.as_f64()? != 1.0 {
        return None;
    }
    let pages = doc.get("pages")?.as_array()?;
    let mut by_path: HashMap<String, usize> = HashMap::new();
    // File names, those of several pages as `usize::MAX`.
    let mut by_name: HashMap<String, usize> = HashMap::new();
    if pages.iter().any(|p| p.get("path").is_some()) {
        for (i, path) in paths.iter().map(AsRef::as_ref).enumerate() {
            by_path.insert(path.to_owned(), i);
            let name = path.rfind('/').map_or(path, |at| &path[at + 1..]);
            by_name
                .entry(name.to_owned())
                .and_modify(|page| *page = usize::MAX)
                .or_insert(i);
        }
    }
    let mut taken = vec![false; paths.len()];
    let mut out = Vec::new();
    for entry in pages.iter().take(MAX_PAGES) {
        let index = match (entry.get("page"), entry.get("path")) {
            (Some(page), _) => page
                .as_f64()
                .filter(|&n| n >= 0.0 && n < paths.len() as f64 && n as usize as f64 == n)
                .map(|n| n as usize),
            (None, Some(Value::String(path))) => {
                let path = path.trim_start_matches('/');
                let page = by_path.get(path).or_else(|| by_name.get(path));
                page.copied().filter(|&page| page != usize::MAX)
            }
            _ => None,
        };
        let (Some(index), Some(panels)) = (index, entry.get("panels").and_then(|p| p.as_array()))
        else {
            continue;
        };
        if taken[index] {
            continue;
        }
        let rects: Vec<Rect> = panels.iter().take(MAX_PANELS).filter_map(rect).collect();
        // Every panel invalid: leave the page to detection.
        if rects.is_empty() && !panels.is_empty() {
            continue;
        }
        taken[index] = true;
        out.push((index, rects));
    }
    Some(out)
}

/// One validated rectangle.
fn rect(p: &Value) -> Option<Rect> {
    let side = |key| p.get(key)?.as_f64().filter(|v| v.is_finite());
    let [x, y, w, h] = [side("x")?, side("y")?, side("w")?, side("h")?];
    let fits = |at: f64, size: f64| size > 0.0 && at >= -SLACK && at + size <= 1.0 + SLACK;
    if !fits(x, w) || !fits(y, h) {
        return None;
    }
    let (x, y) = (x.max(0.0), y.max(0.0));
    let (w, h) = (w.min(1.0 - x), h.min(1.0 - y));
    (w > 0.0 && h > 0.0).then_some([x, y, w, h])
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATHS: [&str; 3] = ["vol/p1.png", "vol/p2.png", "vol/p3.png"];

    fn pages(entries: &str) -> Vec<(usize, Vec<Rect>)> {
        parse(
            &format!(r#"{{"fumiPanels":1,"pages":[{entries}]}}"#),
            &PATHS,
        )
        .unwrap()
    }

    #[test]
    fn pages_by_index_path_and_name() {
        assert_eq!(
            pages(
                r#"{"page":0,"panels":[{"x":0.5,"y":0,"w":0.5,"h":0.4},{"x":0,"y":0,"w":0.5,"h":0.4}]},
                {"path":"/vol/p3.png","panels":[{"x":0,"y":0,"w":1,"h":1}]},{"path":"p2.png","panels":[]}"#
            ),
            [
                (0, vec![[0.5, 0.0, 0.5, 0.4], [0.0, 0.0, 0.5, 0.4]]),
                (2, vec![[0.0, 0.0, 1.0, 1.0]]),
                (1, vec![]),
            ]
        );
        // A file name shared by two pages names neither.
        let json = r#"{"fumiPanels":1,"pages":[{"path":"p.png","panels":[]}]}"#;
        assert_eq!(parse(json, &["a/p.png", "b/p.png"]), Some(vec![]));
    }

    #[test]
    fn unusable_data_as_a_whole() {
        for bad in [
            "",
            "{",
            "null",
            "[]",
            "42",
            "{}",
            r#"{"fumiPanels":2,"pages":[]}"#,
            r#"{"fumiPanels":"1","pages":[]}"#,
            r#"{"fumiPanels":1,"pages":{}}"#,
        ] {
            assert_eq!(parse(bad, &PATHS), None, "{bad}");
        }
    }

    #[test]
    fn malformed_entries_and_panels_are_ignored() {
        let full = r#""panels":[{"x":0,"y":0,"w":1,"h":1}]"#;
        let entries = format!(
            r#"null,"x",{{"page":9,{full}}},{{"page":-1,{full}}},{{"page":0.5,{full}}},{{"page":1e999,{full}}},
            {{"page":null,"path":"p1.png",{full}}},{{"path":"missing.png",{full}}},{{"page":1}},
            {{"page":0,"panels":[
                {{"x":0,"y":0,"w":0,"h":1}},{{"x":0,"y":0,"w":1,"h":-1}},{{"x":null,"y":0,"w":1,"h":1}},
                {{"x":0,"y":0,"w":1e999,"h":1}},{{"x":"0","y":0,"w":1,"h":1}},{{"x":0.5,"y":0.5,"w":0.6,"h":0.5}},
                {{"x":-0.0005,"y":0,"w":1.0005,"h":0.5}},{{"x":0.2,"y":0.5,"w":0.3,"h":0.5}}]}},
            {{"page":0,{full}}},{{"page":2,"panels":[{{"x":2,"y":2,"w":1,"h":1}}]}}"#
        );
        assert_eq!(
            pages(&entries),
            [(0, vec![[0.0, 0.0, 1.0, 0.5], [0.2, 0.5, 0.3, 0.5]])]
        );
    }

    #[test]
    fn panel_counts_are_capped() {
        let many = vec![r#"{"x":0,"y":0,"w":1,"h":1}"#; MAX_PANELS + 10].join(",");
        let out = pages(&format!(r#"{{"page":0,"panels":[{many}]}}"#));
        assert_eq!(out[0].1.len(), MAX_PANELS);
    }
}
