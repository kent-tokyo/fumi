use super::*;

fn sample() -> Pdf {
    let bytes = include_bytes!("../tests/data/sample.pdf");
    Pdf::open(bytes.to_vec().into()).unwrap()
}

#[test]
fn metadata_and_sizes() {
    let pdf = sample();
    assert_eq!((pdf.title(), pdf.author()), ("Sample", "fumi"));
    assert_eq!(pdf.page_count(), 3);
    assert_eq!(pdf.page_size(0), Some((400.0, 600.0)));
    assert_eq!(pdf.page_size(2), Some((600.0, 400.0)));
    assert_eq!(pdf.page_size(3), None);
}

#[test]
fn outline_tree() {
    let pdf = sample();
    let o = pdf.outline();
    assert_eq!(o.len(), 2, "{o:?}");
    assert_eq!((o[0].title.as_str(), o[0].page), ("Part one", 0));
    assert_eq!(
        (o[0].children[0].title.as_str(), o[0].children[0].page),
        ("Chapter two", 1)
    );
    assert_eq!((o[1].title.as_str(), o[1].page), ("Part three", 2));
}

#[test]
fn render_fits() {
    let pdf = sample();
    let r = pdf.render(0, 200, 200).unwrap();
    assert_eq!((r.width, r.height), (134, 200));
    assert_eq!(r.data.len(), 134 * 200 * 4);
    // White background, black square at (50..150, 100..200) pt from the bottom.
    let px = |x: u32, y: u32| &r.data[((y * r.width + x) * 4) as usize..][..4];
    assert_eq!(px(2, 2), [255, 255, 255, 255]);
    assert_eq!(px(33, 150), [0, 0, 0, 255]);
    assert!(pdf.render(9, 10, 10).is_err());
}

#[test]
fn text_search_and_rects() {
    let pdf = sample();
    assert!(pdf.text(0).contains("Hello cat world"));
    let hits = pdf.search(1, "CAT", 10, 10);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].matched, "cat");
    let rects = pdf.match_rects(0, "cat");
    assert_eq!(rects.len(), 1);
    let [x, y, w, h] = rects[0];
    // "cat" sits after "Hello " at x = 50 pt, baseline 500 pt from the bottom.
    assert!(x > 50.0 / 400.0 && x + w < 1.0 && w > 0.0, "{rects:?}");
    assert!(
        (y - (600.0 - 516.0) / 600.0).abs() < 0.01 && (h - 20.0 / 600.0).abs() < 0.001,
        "{rects:?}"
    );
    assert!(pdf.match_rects(0, "dog").is_empty());
}

#[test]
fn fallback_fonts() {
    let mut pdf = sample();
    // Helvetica is not embedded: its text is skipped and reported.
    let dark = |r: &Raster| r.data.chunks(4).filter(|p| p[0] < 128).count();
    let before = pdf.render(0, 400, 600).unwrap();
    assert_eq!(before.missing, [Family::Sans]);
    assert!(!pdf.has_font(Family::Sans));
    pdf.set_font(
        Family::Gothic,
        include_bytes!("../tests/data/box.ttf").to_vec(),
    );
    let after = pdf.render(0, 400, 600).unwrap();
    assert!(after.missing.is_empty(), "{:?}", after.missing);
    // The box font draws every letter as a solid block.
    assert!(
        dark(&after) > dark(&before) + 1000,
        "{} vs {}",
        dark(&after),
        dark(&before)
    );
}

#[test]
fn font_families() {
    assert_eq!(Family::for_font("Helvetica-Bold"), Family::Sans);
    assert_eq!(Family::for_font("Times-Roman"), Family::Serif);
    assert_eq!(Family::for_font("Courier"), Family::Mono);
    assert_eq!(
        Family::for_font("ABCDEF+Ryumin-Light-83pv-RKSJ-H"),
        Family::Mincho
    );
    assert_eq!(Family::for_font("GothicBBB-Medium"), Family::Gothic);
    assert_eq!(Family::for_font("#82l#82r#83S#83V#83b#83N"), Family::Gothic);
    assert_eq!(Family::for_font("MS-Mincho"), Family::Mincho);
    assert_eq!(Family::from_name("mincho"), Some(Family::Mincho));
    assert_eq!(Family::from_name("x"), None);
}
