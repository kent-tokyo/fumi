//! Ground truth from real Japanese, Chinese and Korean PDFs whose CJK fonts
//! are not embedded (see `tests/data/real/SOURCES.md`): text, search hits,
//! copied text and selection rectangles.
//!
//! Tests marked `#[ignore]` state what the documents really say where
//! harumi still gets it wrong; each names its harumi issue. Run them with
//! `cargo test -p fumi-pdf -- --ignored` to see whether a new harumi fixes
//! them, then drop the `ignore`.

use super::*;

fn open(bytes: &[u8]) -> Pdf {
    Pdf::open(bytes.to_vec().into()).unwrap()
}

fn ja() -> Pdf {
    open(include_bytes!("../tests/data/real/ja-judgment.pdf"))
}

fn zh() -> Pdf {
    open(include_bytes!("../tests/data/real/zh-hant-vertical.pdf"))
}

fn ko() -> Pdf {
    open(include_bytes!("../tests/data/real/ko-decree.pdf"))
}

/// The text without spaces or line breaks (of any kind).
fn squash(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

/// Index of the first glyph of the first occurrence of `text` written
/// without separators.
fn glyph_index(pdf: &Pdf, page: usize, text: &str) -> usize {
    let glyphs = pdf.glyphs(page);
    let want: Vec<char> = text.chars().collect();
    (0..glyphs.len())
        .find(|&i| {
            glyphs[i..]
                .iter()
                .take(want.len())
                .map(|g| g.text.as_str())
                .collect::<String>()
                == text
        })
        .unwrap_or_else(|| panic!("{text:?} not found"))
}

fn near(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol
}

// ---------------------------------------------------------------------------
// Japanese: Supreme Court judgment, MS-Mincho (not embedded), 90msp-RKSJ-H.
// ---------------------------------------------------------------------------

/// The judgment's lines as its content stream draws them (Shift_JIS decoded).
const JA_LINES: [&str; 15] = [
    "　　　　　　　　　主　　　　文",
    "　　　　　本件上告を棄却する。",
    "　　　　　上告費用は上告人の負担とする。",
    "　　　　　　　　　理　　　　由",
    "　論旨は、原審の事実認定乃至証拠の取捨選択を非難し、これを前提として法令遠",
    "背ありと主張するものであって、採用のかぎりでない。",
    "　よって、民訴四〇一条、九五条、八九条に従い、裁判官全員の一致で、主文のと",
    "おり判決する。",
    "　　　　　最高裁判所第一小法廷",
    "　　　　　　　　　裁判長裁判官　　　　斎　　　藤　　　悠　　　輔",
    "　　　　　　　　　　　　裁判官　　　　入　　　江　　　俊　　　郎",
    "　　　　　　　　　　　　裁判官　　　　下　飯　坂　　　潤　　　夫",
    "　　　　　　　　　　　　裁判官　　　　高　　　木　　　常　　　七",
    "- 1 -",
    "",
];

#[test]
fn ja_judgment_text() {
    let pdf = ja();
    assert_eq!(pdf.page_count(), 1);
    assert_eq!(pdf.needed_fonts(0), [Family::Mincho]);
    assert_eq!(squash(&pdf.text(0)), squash(&JA_LINES.join("\n")));
    let lines: Vec<String> = pdf.text(0).lines().map(squash).collect();
    let want: Vec<String> = JA_LINES
        .iter()
        .map(|l| squash(l))
        .filter(|l| !l.is_empty())
        .collect();
    assert_eq!(lines, want, "one line of text per line of the page");
}

#[test]
#[ignore = "harumi #191: CID 633 (ideographic space) is read as U+2003"]
fn ja_judgment_ideographic_spaces() {
    let pdf = ja();
    assert_eq!(pdf.text(0).trim_end(), JA_LINES.join("\n").trim_end());
}

#[test]
fn ja_judgment_search() {
    let pdf = ja();
    let count = |q: &str| pdf.search(0, q, 5, 100).len();
    assert_eq!(count("上告"), 3);
    assert_eq!(count("裁判官"), 5);
    assert_eq!(count("〇"), 1);
    // A match across a line break of the page.
    assert_eq!(count("法令遠背"), 0, "the page breaks the line after 遠");
    let hit = &pdf.search(0, "棄却", 6, 10)[0];
    assert_eq!(
        (hit.before.as_str(), hit.after.as_str()),
        ("本件上告を", "する。")
    );
}

#[test]
fn ja_judgment_rects_and_copy() {
    let pdf = ja();
    let (w, h) = (595.28, 841.89);
    // Line 2 starts at x = 87.87 pt with five 12 pt ideographic spaces;
    // its baseline is 705.06 pt from the bottom.
    let rects = pdf.match_rects(0, "本件上告を棄却する。");
    assert_eq!(rects.len(), 1, "{rects:?}");
    let [x, y, rw, rh] = rects[0];
    assert!(near(x, (87.87 + 5.0 * 12.0) / w, 0.002), "{x}");
    assert!(near(rw, 10.0 * 12.0 / w, 0.002), "{rw}");
    assert!(near(y + rh, 1.0 - 705.06 / h, 0.004), "bottom {}", y + rh);
    assert!(near(rh, 12.0 / h, 0.003), "{rh}");
    // Copying the same glyphs gives the line's text.
    let i = glyph_index(&pdf, 0, "本件上告を棄却する。");
    assert_eq!(pdf.span_text(0, i, i + 9), "本件上告を棄却する。");
    // A selection over a line break: two rectangles, text with "\n".
    let i = glyph_index(&pdf, 0, "法令遠");
    let j = glyph_index(&pdf, 0, "背あり");
    assert_eq!(pdf.span_text(0, i, j + 2), "法令遠\n背あり");
    let two = pdf.span_rects(0, i, j + 2);
    assert_eq!(two.len(), 2, "{two:?}");
    assert!(near(two[1][1] - two[0][1], (620.02 - 591.68) / h, 0.002));
    // The second line starts at the left margin.
    assert!(near(two[1][0], 87.87 / w, 0.002), "{two:?}");
}

// ---------------------------------------------------------------------------
// Chinese: 中華民國權度標準, vertical on a /Rotate 90 page; PMingLiU
// embedded with and without /ToUnicode, SimSun not embedded.
// ---------------------------------------------------------------------------

/// The columns of the page, right to left (the seal 中華民國國民政府印
/// and the page number left out).
const ZH_COLUMNS: [&str; 15] = [
    "中華民國國民政府令",
    "茲制定中華民國權度標準公布之此令",
    "中華民國十七年七月十八日",
    "中華民國權度標準",
    "︵一︶標準制定萬國公制︵即米突制︶爲中華民國權度之標準",
    "長度以一公尺︵卽一米突尺︶爲標準尺",
    "容量以一公升︵卽一立特或一千立方生的米突︶爲標準升",
    "重量以一公斤︵卽一千格蘭姆︶爲標準斤",
    "︵二︶市用制以與標準制有最簡單之比率而與民間習慣相近者爲市用制",
    "長度以標準尺三分之一爲一市尺計算地積時以六千平方市尺爲畝",
    "容量卽以一標準升爲升",
    "重量以標準斤二分之一爲市斤︵卽五百格蘭姆︶一斤爲十六兩︵每兩等於",
    "三十一格蘭姆又四分之一︶",
    "中華民國國民政府印",
    "1",
];

#[test]
fn zh_vertical_characters() {
    let pdf = zh();
    assert_eq!(pdf.page_size(0), Some((842.0, 595.0)), "rotated page");
    // Every character of the page is read, whichever font draws it. The
    // PDF's own /ToUnicode gives 年令度量… as CJK compatibility
    // ideographs (U+F98E…); the text keeps them, search folds them.
    let text = pdf.text(0);
    assert_eq!(text.matches('\u{F98E}').count(), 1, "年 as in the PDF");
    let mut got: Vec<char> = squash(&text).chars().map(search::fold).collect();
    let mut want: Vec<char> = ZH_COLUMNS.concat().chars().map(search::fold).collect();
    got.sort_unstable();
    want.sort_unstable();
    assert_eq!(
        got.iter().collect::<String>(),
        want.iter().collect::<String>()
    );
    // The Chinese text is vertical.
    let glyphs = pdf.glyphs(0);
    assert!(
        glyphs
            .iter()
            .filter(|g| !g.text.is_ascii())
            .all(|g| g.vertical)
    );
}

#[test]
fn zh_vertical_search_folds_vertical_punctuation() {
    let pdf = zh();
    // The PDF's text has the vertical forms ︵︶; ordinary brackets find them.
    for q in ["（即米突制）", "(即米突制)", "︵即米突制︶"] {
        let hits = pdf.search(0, q, 2, 10);
        assert_eq!(hits.len(), 1, "{q}");
        assert_eq!(hits[0].matched, "︵即米突制︶");
    }
    assert_eq!(pdf.match_rects(0, "（即米突制）").len(), 1);
    // 度 (U+5EA6) finds the compatibility ideograph U+FA01 of the PDF.
    assert_eq!(pdf.search(0, "度", 0, 10).len(), 5);
    assert_eq!(pdf.match_rects(0, "度").len(), 5);
}

#[test]
fn zh_vertical_column_rects_and_copy() {
    let pdf = zh();
    // 中華民國國民政府 is one run: `0 12 -12 0 89.05 754.32 Tm`, 12 pt
    // glyphs advancing along x in user space, which /Rotate 90 shows top
    // to bottom; x 754 pt from the left edge of the unrotated page is
    // 754 / 842 of the shown width.
    let rects = pdf.match_rects(0, "中華民國國民政府");
    assert_eq!(rects.len(), 1, "one column: {rects:?}");
    let [x, y, w, h] = rects[0];
    assert!(h > 4.0 * w, "tall and narrow: {rects:?}");
    assert!(near(y, 89.05 / 595.0, 0.01), "{y}");
    assert!(near(h, 8.0 * 12.0 / 595.0, 0.01), "{h}");
    assert!(x < 754.32 / 842.0 && x + w > 754.32 / 842.0, "{rects:?}");
    let i = glyph_index(&pdf, 0, "中華民國國民政府");
    assert_eq!(pdf.span_text(0, i, i + 7), "中華民國國民政府");
}

#[test]
#[ignore = "harumi #190: Td/TD/T* ignore the rotated text matrix"]
fn zh_vertical_reading_order() {
    let pdf = zh();
    let lines: Vec<String> = pdf.text(0).lines().map(squash).collect();
    for col in &ZH_COLUMNS[..13] {
        assert!(lines.iter().any(|l| l.contains(col)), "{col}: {lines:?}");
    }
    assert_eq!(pdf.search(0, "中華民國權度標準", 0, 10).len(), 2);
    // 令 continues the first column right below 府.
    let fu = pdf.match_rects(0, "府令");
    assert_eq!(fu.len(), 1, "{fu:?}");
    // Nothing is placed off the page.
    for g in pdf.glyphs(0) {
        let [x, y, w, h] = g.rect;
        assert!(
            x >= 0.0 && y >= 0.0 && x + w <= 1.0 && y + h <= 1.0,
            "{g:?}"
        );
    }
}

#[test]
#[ignore = "harumi #192: SimSun is given the Hei fallback"]
fn zh_vertical_simsun_is_song() {
    let fonts = zh().needed_fonts(0);
    assert!(fonts.contains(&Family::SongSc), "{fonts:?}");
    assert!(!fonts.contains(&Family::HeiSc), "{fonts:?}");
}

// ---------------------------------------------------------------------------
// Korean: decree printed by iText, HYSMyeongJo / HYGoThic (not embedded),
// UniKS-UCS2-H without /ToUnicode.
// ---------------------------------------------------------------------------

const KO_TEXT: &str = include_str!("../tests/data/real/ko-decree.txt");

fn ko_pages() -> Vec<&'static str> {
    KO_TEXT.split('\u{c}').collect()
}

#[test]
fn ko_decree_text() {
    let pdf = ko();
    let pages = ko_pages();
    assert_eq!(pdf.page_count(), 7);
    assert_eq!(pages.len(), 7);
    assert_eq!(pdf.needed_fonts(1), [Family::GothicKr, Family::BatangKr]);
    // Page 1 (contents) has none of the characters of harumi #189.
    assert_eq!(squash(&pdf.text(0)), squash(pages[0]));
    // Nor has this article on page 2.
    let p2 = squash(&pdf.text(1));
    assert!(p2.contains(&squash(
        "제1조(목적) 이 영은 소방청과 그 소속기관의 조직과 직무범위, 그 밖에 필요한 사항을 규정함을 목적으로 한다."
    )));
}

#[test]
#[ignore = "harumi #189: \\b and \\f string escapes (예 초 파 브 금 「)"]
fn ko_decree_text_all_pages() {
    let pdf = ko();
    for (p, want) in ko_pages().iter().enumerate() {
        assert_eq!(squash(&pdf.text(p)), squash(want), "page {}", p + 1);
    }
    assert_eq!(pdf.search(2, "예산", 0, 10).len(), 2);
    let i = glyph_index(&pdf, 1, "「책임운영기관의");
    assert_eq!(pdf.span_text(1, i, i + 7), "「책임운영기관의");
}

#[test]
fn ko_decree_search_and_rects() {
    let pdf = ko();
    let count = |p: usize, q: &str| pdf.search(p, q, 5, 100).len();
    assert_eq!(count(0, "소방청과 그 소속기관 직제"), 2);
    assert_eq!(count(0, "하부조직"), 4);
    assert_eq!(count(1, "중앙119구조본부"), 1);
    // The title: `189.51 -18 Td` puts it at x = 219.51 pt, baseline 769 pt
    // (A4, 595 × 842), in 12 pt full-width Hangul.
    let rects = pdf.match_rects(0, "소방청과");
    assert_eq!(rects.len(), 2, "running head and title: {rects:?}");
    let [x, y, w, h] = rects[1];
    assert!(near(x, 219.51 / 595.0, 0.002), "{x}");
    assert!(near(w, 4.0 * 12.0 / 595.0, 0.002), "{w}");
    assert!(near(y + h, 1.0 - 769.0 / 842.0, 0.004), "bottom {}", y + h);
    assert!(near(h, 12.0 / 842.0, 0.004), "{h}");
    // The running head, 10 pt at x = 445.01 pt.
    assert!(near(rects[0][0], 445.01 / 595.0, 0.002), "{rects:?}");
    let i = glyph_index(&pdf, 0, "소방청과");
    assert_eq!(pdf.span_text(0, i, i + 8), "소방청과 그 소속");
}

#[test]
#[ignore = "harumi #193: widths of UniKS-UCS2-H fonts use the Unicode code as CID"]
fn ko_decree_latin_widths() {
    let pdf = ko();
    // `[시행 2019. 5. 14.]` at 10 pt: digits 625, `.` 291 / 1000 em.
    let r = pdf.match_rects(0, "2019.");
    assert!(!r.is_empty());
    assert!(near(r[0][2], (4.0 * 6.25 + 2.91) / 595.0, 0.003), "{r:?}");
    // The footer stays on the page.
    for g in pdf.glyphs(0) {
        assert!(g.rect[0] + g.rect[2] <= 1.0, "{g:?}");
    }
}
