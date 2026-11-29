//! Plain text of an XHTML document, for search.

use quick_xml::Reader;
use quick_xml::events::Event;

use crate::xml::{local, push_ref};

/// Returns the text of the `<body>` (or of the whole document when it has
/// none), leaving out ruby annotations (`<rt>`, `<rp>`), scripts and styles,
/// in document order. This is the same text a browser shows outside ruby, so
/// match positions found in it can be located again in the rendered DOM.
pub fn plain_text(xhtml: &str) -> String {
    let has_body = xhtml.contains("<body");
    let mut out = String::with_capacity(xhtml.len() / 2);
    let mut r = Reader::from_str(xhtml);
    r.config_mut().check_end_names = false;
    let mut in_body = !has_body;
    // Depth of elements whose text is skipped.
    let mut skip = 0usize;
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) => match local(e.name().into_inner()) {
                b"body" => in_body = true,
                b"rt" | b"rp" | b"script" | b"style" | b"head" => skip += 1,
                _ => {}
            },
            Ok(Event::End(e)) => match local(e.name().into_inner()) {
                b"body" => in_body = false,
                b"rt" | b"rp" | b"script" | b"style" | b"head" => skip = skip.saturating_sub(1),
                _ => {}
            },
            Ok(Event::Text(t)) if in_body && skip == 0 => out.push_str(&t.xml10_content()),
            Ok(Event::CData(t)) if in_body && skip == 0 => out.push_str(&t.xml10_content()),
            Ok(Event::GeneralRef(g)) if in_body && skip == 0 => push_ref(&mut out, &g),
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_ruby_and_head() {
        let doc = r#"<?xml version="1.0"?><html xmlns="http://www.w3.org/1999/xhtml"><head><title>T</title><style>p{}</style></head>
<body><p><ruby>吾輩<rp>(</rp><rt>わがはい</rt><rp>)</rp></ruby>は猫&amp;<![CDATA[犬]]>&#x3002;</p></body></html>"#;
        assert_eq!(plain_text(doc), "吾輩は猫&犬。");
        assert_eq!(plain_text("<p>a<rt>x</rt>b</p>"), "ab");
    }
}
