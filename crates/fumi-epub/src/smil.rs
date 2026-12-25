//! EPUB Media Overlays: SMIL documents that pair text fragments with
//! audio clips, for narrated books.

use quick_xml::Reader;
use quick_xml::events::Event;

use crate::xml::{attr, local};

/// One narrated fragment: an element of a content document and the audio
/// clip that reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    /// The content document path with the element's `#id`.
    pub text: String,
    /// The audio file path inside the container.
    pub audio: String,
    /// Start of the clip, in milliseconds.
    pub begin: u64,
    /// End of the clip, in milliseconds; `None` plays to the end of the file.
    pub end: Option<u64>,
}

/// Parses a SMIL document at `path` into its clips, in reading order.
/// `<par>` elements without both a text and an audio child are skipped.
pub fn parse(smil: &str, path: &str) -> Vec<Clip> {
    let mut r = Reader::from_str(smil);
    let mut out = Vec::new();
    let mut text: Option<String> = None;
    let mut audio: Option<(String, u64, Option<u64>)> = None;
    loop {
        match r.read_event() {
            Ok(Event::Start(e) | Event::Empty(e)) => match local(e.name().into_inner()) {
                b"par" => {
                    text = None;
                    audio = None;
                }
                b"text" => text = attr(&e, "src").map(|s| crate::resolve(path, &s)),
                b"audio" => {
                    audio = attr(&e, "src").map(|s| {
                        (
                            crate::resolve(path, &s),
                            attr(&e, "clipBegin").and_then(|v| clock(&v)).unwrap_or(0),
                            attr(&e, "clipEnd").and_then(|v| clock(&v)),
                        )
                    });
                }
                _ => {}
            },
            Ok(Event::End(e)) if local(e.name().into_inner()) == b"par" => {
                if let (Some(text), Some((audio, begin, end))) = (text.take(), audio.take()) {
                    out.push(Clip {
                        text,
                        audio,
                        begin,
                        end,
                    });
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

/// A SMIL clock value in milliseconds: `1:02:03.5`, `02:03.5`, `3.5s`,
/// `500ms`, `2min`, `1h` or a bare number of seconds. (Parsed by hand: float
/// parsing would add kilobytes to the WebAssembly build.)
pub fn clock(v: &str) -> Option<u64> {
    let v = v.trim();
    if v.contains(':') {
        let mut parts = v.rsplit(':');
        let mut total = decimal(parts.next()?, 1000)?;
        for (part, unit) in parts.zip([60_000, 3_600_000]) {
            total = total.saturating_add(decimal(part, unit)?);
        }
        return Some(total);
    }
    let (num, unit) = if let Some(n) = v.strip_suffix("ms") {
        (n, 1)
    } else if let Some(n) = v.strip_suffix("min") {
        (n, 60_000)
    } else if let Some(n) = v.strip_suffix('h') {
        (n, 3_600_000)
    } else if let Some(n) = v.strip_suffix('s') {
        (n, 1000)
    } else {
        (v, 1000)
    };
    decimal(num, unit)
}

/// `12.345` times `unit`, rounded down to a whole number.
fn decimal(s: &str, unit: u64) -> Option<u64> {
    let s = s.trim();
    let (int, frac) = s.split_once('.').unwrap_or((s, ""));
    if int.is_empty() && frac.is_empty() {
        return None;
    }
    let digits = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    if !digits(int) || !digits(frac) {
        return None;
    }
    let whole: u64 = if int.is_empty() { 0 } else { int.parse().ok()? };
    let mut value = whole.checked_mul(unit)?;
    let mut scale = unit;
    for b in frac.bytes().take(9) {
        scale /= 10;
        value += u64::from(b - b'0') * scale;
        if scale == 0 {
            break;
        }
    }
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clocks() {
        assert_eq!(clock("0:00:01.500"), Some(1500));
        assert_eq!(clock("1:00:00"), Some(3_600_000));
        assert_eq!(clock("01:02.5"), Some(62_500));
        assert_eq!(clock("3.25s"), Some(3250));
        assert_eq!(clock("250ms"), Some(250));
        assert_eq!(clock("1.5min"), Some(90_000));
        assert_eq!(clock("1h"), Some(3_600_000));
        assert_eq!(clock("7"), Some(7000));
        assert_eq!(clock(".5"), Some(500));
        assert_eq!(clock("soon"), None);
        assert_eq!(clock("1e3"), None);
    }

    #[test]
    fn clips() {
        let smil = r##"<smil xmlns="http://www.w3.org/ns/SMIL" version="3.0"><body>
<seq epub:textref="../text/ch1.xhtml">
  <par id="p1"><text src="../text/ch1.xhtml#s1"/><audio src="../audio/ch1.mp3" clipBegin="0:00:00.000" clipEnd="0:00:02.500"/></par>
  <seq><par><text src="../text/ch1.xhtml#s2"/><audio src="../audio/ch1.mp3" clipBegin="2.5s" clipEnd="5s"/></par></seq>
  <par><text src="../text/ch1.xhtml#s3"/></par>
  <par><text src="../text/ch1.xhtml#s4"/><audio src="../audio/ch1.mp3" clipBegin="5s"/></par>
</seq></body></smil>"##;
        let c = parse(smil, "OEBPS/smil/ch1.smil");
        assert_eq!(c.len(), 3, "a par without audio is skipped");
        assert_eq!(c[0].text, "OEBPS/text/ch1.xhtml#s1");
        assert_eq!(c[0].audio, "OEBPS/audio/ch1.mp3");
        assert_eq!((c[0].begin, c[0].end), (0, Some(2500)));
        assert_eq!((c[1].begin, c[1].end), (2500, Some(5000)));
        assert_eq!((c[2].begin, c[2].end), (5000, None));
    }
}
