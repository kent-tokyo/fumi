//! Minimal JSON output (avoids pulling serde into the WASM module).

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

pub(crate) fn string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}
