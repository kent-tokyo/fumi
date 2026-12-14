use super::*;
use fumi_core::zip::testing::build;

fn png(w: u32, h: u32) -> Vec<u8> {
    let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    b.extend(w.to_be_bytes());
    b.extend(h.to_be_bytes());
    b.extend([0u8; 64]);
    b
}

#[test]
fn natural_order_sizes_and_spreads() {
    let p = png(800, 1200);
    let wide = png(1600, 1200);
    let zip = build(
        &[
            ("vol1/p10.png", &p),
            ("vol1/p2.png", &p),
            ("vol1/p1.png", &p),
            ("vol1/p3.png", &wide),
            ("vol1/.DS_Store", b"x"),
            ("__MACOSX/vol1/._p1.png", b"x"),
            ("vol1/notes.txt", b"x"),
            ("vol1/p4.png", &p),
        ],
        true,
    );
    let c = Comic::open(&zip[..]).unwrap();
    let paths: Vec<_> = c.pages.iter().map(|p| p.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "vol1/p1.png",
            "vol1/p2.png",
            "vol1/p3.png",
            "vol1/p4.png",
            "vol1/p10.png"
        ]
    );
    assert_eq!((c.pages[0].width, c.pages[0].height), (800, 1200));
    assert_eq!(c.pages[2].slot, Slot::Alone);
    assert_eq!(c.title(), "vol1");
    assert_eq!(c.page_progression(), PageProgression::Ltr);
    let s: Vec<_> = c
        .spreads(PageProgression::Ltr)
        .iter()
        .map(|s| (s.first, s.second))
        .collect();
    assert_eq!(s, [(0, None), (1, None), (2, None), (3, Some(4))]);
    assert_eq!(&*c.read_page(4).unwrap(), &p[..]);
}

#[test]
fn comic_info() {
    let xml = r#"<?xml version="1.0"?>
<ComicInfo>
  <Series>Neko &amp; Co</Series><Number>3</Number><Writer>Natsume</Writer>
  <LanguageISO>ja</LanguageISO><Manga>YesAndRightToLeft</Manga>
  <Pages><Page Image="0" Type="FrontCover"/><Page Image="2" DoublePage="True"/></Pages>
</ComicInfo>"#;
    let p = png(800, 1200);
    let zip = build(
        &[
            ("a.png", &p),
            ("b.png", &p),
            ("c.png", &p),
            ("ComicInfo.xml", xml.as_bytes()),
        ],
        false,
    );
    let c = Comic::open(&zip[..]).unwrap();
    assert_eq!(c.title(), "Neko & Co #3");
    assert_eq!(c.info.writer, "Natsume");
    assert_eq!(c.page_progression(), PageProgression::Rtl);
    assert_eq!(c.pages.len(), 3);
    assert_eq!(c.pages[2].slot, Slot::Alone);
    assert_eq!(c.info.pages[0].kind, "FrontCover");
}

#[test]
fn errors() {
    let zip = build(&[("a.txt", b"x")], false);
    assert!(matches!(Comic::open(&zip[..]), Err(Error::NoPages)));
    assert!(matches!(Comic::open(&b"nope"[..]), Err(Error::Zip(_))));
}

#[test]
fn panel_sidecar_is_read_unparsed() {
    let p = png(800, 1200);
    let json = br#"{"fumiPanels":1,"pages":[{"page":0,"panels":[{"x":0,"y":0,"w":1,"h":0.5}]}]}"#;
    let zip = build(
        &[("p1.png", &p), ("p2.png", &p), ("fumi-panels.json", json)],
        true,
    );
    let c = Comic::open(&zip[..]).unwrap();
    assert_eq!(c.pages.len(), 2, "the sidecar is no page");
    assert_eq!(c.panel_data.as_deref().map(str::as_bytes), Some(&json[..]));

    // The shallowest sidecar wins; none at all is None.
    let zip = build(
        &[
            ("a/b/fumi-panels.json", b"deep"),
            ("a/fumi-panels.json", b"top"),
            ("a/p1.png", &p),
        ],
        false,
    );
    assert_eq!(
        Comic::open(&zip[..]).unwrap().panel_data.as_deref(),
        Some("top")
    );
    let zip = build(&[("p1.png", &p)], true);
    assert_eq!(Comic::open(&zip[..]).unwrap().panel_data, None);
    // Not UTF-8: ignored.
    let zip = build(&[("p1.png", &p), ("fumi-panels.json", b"\xff\xfe")], true);
    assert_eq!(Comic::open(&zip[..]).unwrap().panel_data, None);
}
