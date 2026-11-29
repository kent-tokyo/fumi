//! `ComicInfo.xml` (the ComicRack / Anansi metadata schema).

use quick_xml::Reader;
use quick_xml::events::Event;

/// Metadata from `ComicInfo.xml`. Missing fields are empty.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ComicInfo {
    pub title: String,
    pub series: String,
    pub number: String,
    pub writer: String,
    /// `LanguageISO`, e.g. `ja`.
    pub language: String,
    /// `Manga` is `YesAndRightToLeft`.
    pub manga_rtl: bool,
    pub pages: Vec<InfoPage>,
}

/// A `<Page>` entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InfoPage {
    /// Zero-based page index (`Image`).
    pub image: usize,
    /// `Type`, e.g. `FrontCover`, `Story`.
    pub kind: String,
    /// `DoublePage="True"`.
    pub double: bool,
}

pub(crate) fn parse(xml: &str) -> ComicInfo {
    let mut info = ComicInfo::default();
    let mut r = Reader::from_str(xml);
    let mut field: Option<String> = None;
    let mut text = String::new();
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) => {
                let name = e.name().into_inner().to_owned();
                if name == "Page" {
                    info.pages.push(page(&e));
                }
                field = Some(name);
                text.clear();
            }
            Ok(Event::Empty(e)) if e.name().into_inner() == "Page" => info.pages.push(page(&e)),
            Ok(Event::Text(t)) if field.is_some() => text.push_str(&t.xml10_content()),
            Ok(Event::GeneralRef(g)) if field.is_some() => {
                if let Ok(Some(c)) = g.resolve_char_ref() {
                    text.push(c);
                } else {
                    text.push_str(match g.xml10_content().as_ref() {
                        "amp" => "&",
                        "lt" => "<",
                        "gt" => ">",
                        "quot" => "\"",
                        "apos" => "'",
                        _ => "",
                    });
                }
            }
            Ok(Event::End(_)) => {
                let value = text.trim().to_owned();
                match field.take().as_deref() {
                    Some("Title") => info.title = value,
                    Some("Series") => info.series = value,
                    Some("Number") => info.number = value,
                    Some("Writer") => info.writer = value,
                    Some("LanguageISO") => info.language = value,
                    Some("Manga") => {
                        info.manga_rtl = value.eq_ignore_ascii_case("YesAndRightToLeft")
                    }
                    _ => {}
                }
                text.clear();
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    info
}

fn page(e: &quick_xml::events::BytesStart<'_>) -> InfoPage {
    let mut p = InfoPage::default();
    for a in e.attributes().flatten() {
        let v = a
            .normalized_value(quick_xml::XmlVersion::Implicit1_0)
            .map(|v| v.into_owned())
            .unwrap_or_default();
        match a.key.into_inner() {
            "Image" => p.image = v.trim().parse().unwrap_or(usize::MAX),
            "Type" => p.kind = v,
            "DoublePage" => p.double = v.eq_ignore_ascii_case("true"),
            _ => {}
        }
    }
    p
}
