use super::*;

const SCAN: &[u8] = include_bytes!("../testdata/scan.djvu");

#[test]
fn pages_outline_and_metadata() {
    let d = Djvu::open(SCAN).unwrap();
    assert_eq!(d.page_count(), 2);
    assert_eq!(d.title(), "銀河鉄道の夜");
    assert_eq!(d.author(), "宮沢賢治");
    assert_eq!(d.page_size(0), Some((288.0, 384.0)));
    let outline = d.outline();
    assert_eq!(outline.len(), 2);
    assert_eq!((outline[1].title.as_str(), outline[1].page), ("第二章", 1));
}

#[test]
fn text_layer_and_links() {
    let d = Djvu::open(SCAN).unwrap();
    let glyphs = d.glyphs(0);
    assert_eq!(fumi_core::glyph::text(glyphs), "銀河鉄道の夜\nHello world");
    assert_eq!(fumi_core::glyph::match_rects(glyphs, "鉄道").len(), 1);
    // The box of 銀 is at the top left.
    let [x, y, ..] = glyphs[0].rect;
    assert!(
        (x - 0.1).abs() < 0.01 && (y - 0.125).abs() < 0.01,
        "{x} {y}"
    );
    let links = d.links(0);
    assert_eq!(links[0].target, LinkTarget::Page(1));
    assert!((links[0].rect[1] - 0.2).abs() < 0.01, "{:?}", links[0].rect);
}

#[test]
fn renders_and_rejects_damage() {
    let d = Djvu::open(SCAN).unwrap();
    let r = d.render(0, 300, 400).unwrap();
    assert_eq!((r.width, r.height), (300, 400));
    assert_eq!(r.data.len(), 300 * 400 * 4);
    // The first word is black on white.
    let at = |x: usize, y: usize| r.data[(y * 300 + x) * 4];
    assert!(at(40, 57) < 60 && at(5, 5) > 200);
    assert!(Djvu::open(b"not a djvu file").is_err());
    for end in (0..SCAN.len()).step_by(97) {
        if let Ok(d) = Djvu::open(&SCAN[..end]) {
            let _ = d.render(0, 60, 80);
            d.glyphs(0);
        }
    }
}
