use super::*;
use std::ops::Range;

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
    assert_eq!(Family::for_font("SimSun"), Family::Mincho);
    assert_eq!(Family::for_font("HYSMyeongJo-Medium"), Family::Mincho);
    assert_eq!(Family::for_font("HYGoThic-Medium"), Family::Gothic);
    assert_eq!(Family::from_name("mincho"), Some(Family::Mincho));
    assert_eq!(Family::from_name("x"), None);
    assert_eq!(Family::from_name("song-sc"), Some(Family::SongSc));
    for f in Family::ALL {
        assert_eq!(Family::from_name(f.name()), Some(f));
    }
    assert_eq!(Family::HeiTc.generic(), Family::Gothic);
    assert_eq!(Family::BatangKr.generic(), Family::Mincho);
    assert_eq!(Family::Sans.generic(), Family::Sans);
}

#[test]
fn glyphs_and_spans() {
    let pdf = sample();
    let g = pdf.glyphs(0);
    let text = pdf.text(0);
    assert!(text.contains("Hello cat world"), "{text:?}");
    // Every glyph has a box on the page.
    for x in g {
        let [l, t, w, h] = x.rect;
        assert!(
            l >= 0.0 && t >= 0.0 && w > 0.0 && h > 0.0 && l + w <= 1.01 && t + h <= 1.01,
            "{x:?}"
        );
    }
    let c = g.iter().position(|x| x.text == "c").unwrap();
    assert_eq!(pdf.span_text(0, c, c + 2), "cat");
    let rects = pdf.span_rects(0, c, c + 2);
    assert_eq!(rects, pdf.match_rects(0, "cat"));
    assert_eq!(rects.len(), 1);
    assert!(pdf.span_rects(0, 5, 2).is_empty());
    assert!(pdf.span_rects(7, 0, 2).is_empty());
}

#[test]
fn needed_fonts_before_rendering() {
    let pdf = sample();
    assert_eq!(pdf.needed_fonts(0), [Family::Sans]);
    assert!(pdf.needed_fonts(9).is_empty());
}

#[test]
fn links() {
    let mut doc = harumi::Document::from_bytes(include_bytes!("../tests/data/sample.pdf")).unwrap();
    doc.page(1)
        .unwrap()
        .add_link_url([50.0, 100.0, 100.0, 20.0], "https://example.com/")
        .unwrap();
    doc.page(1)
        .unwrap()
        .add_link_internal([50.0, 50.0, 40.0, 10.0], 3)
        .unwrap();
    let pdf = Pdf::open(doc.save_to_bytes().unwrap().into()).unwrap();
    let links = pdf.links(0);
    assert_eq!(links.len(), 2, "{links:?}");
    assert_eq!(
        links[0].target,
        LinkTarget::Uri("https://example.com/".into())
    );
    let [x, y, w, h] = links[0].rect;
    assert!(
        (x - 50.0 / 400.0).abs() < 1e-4 && (y - 480.0 / 600.0).abs() < 1e-4,
        "{:?}",
        links[0]
    );
    assert!((w - 0.25).abs() < 1e-4 && (h - 20.0 / 600.0).abs() < 1e-4);
    assert_eq!(links[1].target, LinkTarget::Page(2));
    assert!(pdf.links(1).is_empty());
}

#[test]
fn separators() {
    let pdf = sample();
    let g = pdf.glyphs(0);
    // No glyph starts with a separator it already is.
    assert_eq!(g[0].sep, "");
    assert!(g.iter().all(|x| !(x.sep == " " && x.text == " ")));
}

#[test]
fn lines_and_word_gaps() {
    let mut doc = harumi::Document::from_bytes(include_bytes!("../tests/data/sample.pdf")).unwrap();
    let font = doc
        .embed_font(include_bytes!("../tests/data/box.ttf"))
        .unwrap();
    let mut page = doc.page(2).unwrap();
    page.add_text("ab", font, [50.0, 300.0], 10.0, [0.0, 0.0, 0.0])
        .unwrap();
    // 10 pt after "ab" (2 x 6 pt): a word gap.
    page.add_text("cd", font, [72.0, 300.0], 10.0, [0.0, 0.0, 0.0])
        .unwrap();
    page.add_text("ef", font, [50.0, 280.0], 10.0, [0.0, 0.0, 0.0])
        .unwrap();
    let pdf = Pdf::open(doc.save_to_bytes().unwrap().into()).unwrap();
    let text = pdf.text(1);
    assert!(text.ends_with("ab cd\nef"), "{text:?}");
    let g = pdf.glyphs(1);
    let a = g.iter().rposition(|x| x.text == "a").unwrap();
    assert_eq!(pdf.span_text(1, a, a + 5), "ab cd\nef");
    // One box per line.
    assert_eq!(pdf.span_rects(1, a, a + 5).len(), 2);
    assert_eq!(pdf.match_rects(1, "b c").len(), 1);
}

/// Opens `bytes` in parts, fetching what each attempt asks for.
fn open_in_parts(bytes: &[u8]) -> (Pdf, usize) {
    let fetch = |r: &Range<u64>| (r.start, bytes[r.start as usize..r.end as usize].to_vec());
    let mut have: Vec<(u64, Vec<u8>)> = Vec::new();
    for round in 1..20 {
        match Pdf::open_chunked(bytes.len() as u64, have.clone(), 64) {
            Ok(pdf) => return (pdf, round),
            Err(e) => {
                assert!(!e.missing_ranges().is_empty(), "{e}");
                assert!(e.to_string().starts_with("missing bytes: "), "{e}");
                have.extend(e.missing_ranges().iter().map(fetch));
            }
        }
    }
    panic!("never opened");
}

/// Runs `read` until the PDF has every byte it needs.
fn complete<T>(pdf: &Pdf, bytes: &[u8], read: impl Fn(&Pdf) -> T) -> T {
    for _ in 0..20 {
        let v = read(pdf);
        let missing = pdf.take_missing();
        if missing.is_empty() {
            return v;
        }
        for r in missing {
            pdf.fill(r.start, bytes[r.start as usize..r.end as usize].to_vec());
        }
    }
    panic!("never complete");
}

#[test]
fn read_in_parts() {
    let bytes = include_bytes!("../tests/data/sample.pdf");
    let full = sample();
    let (pdf, rounds) = open_in_parts(bytes);
    assert!(Pdf::open_sparse(bytes.len() as u64, [(0, bytes.to_vec())]).is_ok());
    assert!(pdf.is_sparse() && !full.is_sparse());
    assert!(rounds >= 2, "{rounds}");
    assert_eq!(pdf.page_count(), 3);
    // Only the first page's boxes are read when opening; it stands in
    // for the others until their sizes are read.
    assert_eq!(pdf.page_size(0), full.page_size(0));
    assert_eq!(pdf.page_size(2), full.page_size(0));
    assert_ne!(full.page_size(2), full.page_size(0));
    assert_eq!(full.sizes_unknown(), 0);
    assert_eq!(full.load_sizes(10), 0);
    assert_eq!(pdf.sizes_unknown(), 2);
    assert_eq!(complete(&pdf, bytes, |p| p.load_sizes(1)), 1);
    assert_eq!(pdf.page_size(1), full.page_size(1));
    assert_eq!(complete(&pdf, bytes, |p| p.load_sizes(10)), 0);
    assert_eq!(pdf.page_size(2), full.page_size(2));
    // Loading a page reads its size too.
    let (pdf2, _) = open_in_parts(bytes);
    complete(&pdf2, bytes, |p| p.text(2));
    assert_eq!(pdf2.page_size(2), full.page_size(2));
    assert_eq!(pdf2.sizes_unknown(), 1);
    assert_eq!(complete(&pdf, bytes, |p| p.text(1)), full.text(1));
    assert_eq!(
        complete(&pdf, bytes, |p| p.outline().to_vec()),
        full.outline()
    );
    let r = complete(&pdf, bytes, |p| {
        p.render(0, 100, 100).map(|r| r.data).unwrap_or_default()
    });
    assert_eq!(r, full.render(0, 100, 100).unwrap().data);
    assert_eq!(complete(&pdf, bytes, |p| p.needed_fonts(0)), [Family::Sans]);
    assert!(full.take_missing().is_empty());
}

#[test]
fn cjk_cid_fonts_without_tounicode() {
    let bytes = include_bytes!("../tests/data/cjk.pdf");
    let mut pdf = Pdf::open(bytes.to_vec().into()).unwrap();
    // Text, the family each page needs, and whether it is vertical.
    let pages = [
        ("中文", Family::SongSc, false),
        ("中文", Family::HeiTc, false),
        ("한글", Family::GothicKr, false),
        ("한글", Family::BatangKr, true),
        ("日本", Family::Mincho, true),
    ];
    for (i, (text, family, vertical)) in pages.into_iter().enumerate() {
        assert_eq!(pdf.text(i).trim(), text, "page {i}");
        assert_eq!(pdf.needed_fonts(i), [family], "page {i}");
        let g = pdf.glyphs(i);
        assert!(g.iter().all(|g| g.vertical == vertical), "page {i}: {g:?}");
        assert_eq!(pdf.render(i, 300, 300).unwrap().missing, [family]);
    }
    // Only the Japanese families are set: Chinese and Korean text is drawn
    // with them, upright or down the page as its CMap says.
    pdf.set_font(
        Family::Mincho,
        include_bytes!("../tests/data/box.ttf").to_vec(),
    );
    pdf.set_font(
        Family::Gothic,
        include_bytes!("../tests/data/box.ttf").to_vec(),
    );
    for (i, (_, _, vertical)) in pages.into_iter().enumerate() {
        let r = pdf.render(i, 300, 300).unwrap();
        assert!(r.missing.is_empty(), "page {i}: {:?}", r.missing);
        // Bounding box of the dark pixels: wider than tall for horizontal
        // text, taller than wide for vertical text.
        let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
        for (n, p) in r.data.chunks(4).enumerate() {
            if p[0] < 128 {
                let (x, y) = (n as u32 % r.width, n as u32 / r.width);
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            }
        }
        assert!(x1 > x0 && y1 > y0, "page {i}: nothing drawn");
        let (w, h) = (x1 - x0, y1 - y0);
        assert_eq!(h > w, vertical, "page {i}: {w} x {h}");
    }
}
