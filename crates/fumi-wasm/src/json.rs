//! Minimal JSON output (avoids pulling serde into the WASM module).

pub(crate) use fumi_core::json::string;
use fumi_epub::NavPoint;

pub(crate) fn nav_points(out: &mut String, points: &[NavPoint]) {
    for (i, p) in points.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str("{\"label\":");
        string(out, &p.label);
        out.push_str(",\"href\":");
        string(out, &p.href);
        out.push_str(",\"children\":[");
        nav_points(out, &p.children);
        out.push_str("]}");
    }
}
