//! XML helpers shared by the parsers and converters.

#[cfg(feature = "xml-tree")]
pub mod tree;

/// Appends `s` to `out` with the XML special characters escaped, for text
/// and attribute values. Characters XML does not allow are left out.
pub fn escape(out: &mut String, s: &str) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' | '\n' | '\r' => out.push(c),
            c if (c as u32) < 0x20 || c == '\u{FFFE}' || c == '\u{FFFF}' => {}
            c => out.push(c),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_and_drops() {
        let mut o = String::new();
        escape(&mut o, "<a b=\"&\">\u{1}\n\u{FFFF}");
        assert_eq!(o, "&lt;a b=&quot;&amp;&quot;&gt;\n");
    }
}
