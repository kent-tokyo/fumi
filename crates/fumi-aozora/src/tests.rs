use super::*;

const SAMPLE: &str = "\
吾輩は猫である
夏目漱石

-------------------------------------------------------
【テキスト中に現れる記号について】

《》：ルビ
（例）吾輩《わがはい》
-------------------------------------------------------

［＃８字下げ］一［＃「一」は中見出し］

　吾輩《わがはい》は猫である。名前はまだ無い。
　どこで生れたかとんと｜見当《けんとう》がつかぬ。
［＃改ページ］
二［＃「二」は大見出し］
　これは傍点［＃「傍点」に傍点］です。

底本：「夏目漱石全集1」ちくま文庫、筑摩書房
入力：柴田卓治
";

fn body(text: &str) -> String {
    parse_text(text)
        .sections
        .iter()
        .map(|s| s.xhtml.as_str())
        .collect()
}

#[test]
fn header_body_colophon() {
    let book = parse_text(SAMPLE);
    assert_eq!(book.title, "吾輩は猫である");
    assert_eq!(book.author, "夏目漱石");
    assert_eq!(book.sections.len(), 2);
    assert!(!book.sections[0].xhtml.contains("テキスト中に現れる記号"));
    assert!(
        book.colophon
            .contains("<p>底本：「夏目漱石全集1」ちくま文庫、筑摩書房</p>")
    );
    assert!(book.warnings.is_empty(), "{:?}", book.warnings);
}

#[test]
fn ruby_implicit_and_explicit() {
    let book = parse_text(SAMPLE);
    let s = &book.sections[0].xhtml;
    assert!(
        s.contains("　<ruby>吾輩<rt>わがはい</rt></ruby>は猫である。"),
        "{s}"
    );
    assert!(
        s.contains("とんと<ruby>見当<rt>けんとう</rt></ruby>がつかぬ"),
        "{s}"
    );
}

#[test]
fn ruby_base_is_trailing_kanji_run() {
    let out = body("t\na\n\n本文は青空文庫《あおぞらぶんこ》です\n");
    assert!(
        out.contains("本文は<ruby>青空文庫<rt>あおぞらぶんこ</rt></ruby>です"),
        "{out}"
    );
    let out = body("t\na\n\nカタカナ《かたかな》とABC《エービーシー》\n");
    assert!(
        out.contains(
            "<ruby>カタカナ<rt>かたかな</rt></ruby>と<ruby>ABC<rt>エービーシー</rt></ruby>"
        ),
        "{out}"
    );
}

#[test]
fn headings_and_toc() {
    let book = parse_text(SAMPLE);
    assert!(book.sections[0].xhtml.contains(
        "<h4 id=\"midashi1\" class=\"naka-midashi\" style=\"margin-inline-start:8em;\">一</h4>"
    ));
    assert!(
        book.sections[1]
            .xhtml
            .contains("<h3 id=\"midashi2\" class=\"o-midashi\">二</h3>")
    );
    assert_eq!(book.toc.len(), 2);
    assert_eq!((book.toc[1].level, book.toc[1].section), (1, 1));
    assert_eq!(book.toc[1].text, "二");
}

#[test]
fn emphasis_back_reference() {
    let book = parse_text(SAMPLE);
    assert!(
        book.sections[1]
            .xhtml
            .contains("これは<em class=\"sesame_dot\">傍点</em>です。")
    );
    // Target spanning ruby.
    let out = body("t\na\n\n猫《ねこ》が好き［＃「猫が好き」に白丸傍点］\n");
    assert!(
        out.contains("<em class=\"white_circle\"><ruby>猫<rt>ねこ</rt></ruby>が好き</em>"),
        "{out}"
    );
}

#[test]
fn emphasis_range_and_tcy() {
    let out = body("t\na\n\n［＃傍線］ここ［＃傍線終わり］と第12［＃「12」は縦中横］回\n");
    assert!(
        out.contains("<em class=\"underline_solid\">ここ</em>と第<span class=\"tcy\">12</span>回"),
        "{out}"
    );
}

#[test]
fn block_indent_and_alignment() {
    let out = body(
        "t\na\n\n［＃ここから２字下げ、折り返して３字下げ］\n一行目\n［＃ここで字下げ終わり］\n普通\n［＃地付き］署名\n［＃地から２字上げ］日付\n",
    );
    assert!(
        out.contains("<p style=\"margin-inline-start:3em;text-indent:-1em;\">一行目</p>"),
        "{out}"
    );
    assert!(out.contains("<p>普通</p>"), "{out}");
    assert!(
        out.contains("<p style=\"text-align:end;\">署名</p>"),
        "{out}"
    );
    assert!(
        out.contains("<p style=\"text-align:end;margin-inline-end:2em;\">日付</p>"),
        "{out}"
    );
    assert!(
        !out.contains("ここから"),
        "directive lines must not produce paragraphs: {out}"
    );
}

#[test]
fn page_break_after_text_and_blank_lines() {
    let book = parse_text("t\na\n\n一頁［＃改丁］\n\n二頁\n");
    assert_eq!(book.sections.len(), 2);
    assert_eq!(book.sections[0].xhtml, "<p>一頁</p>\n");
    assert_eq!(book.sections[1].xhtml, "<p><br /></p>\n<p>二頁</p>\n");
}

#[test]
fn gaiji_and_images() {
    let book = parse_text(
        "t\na\n\n※［＃「山＋奇」、U+5D0E、12-3］と※［＃「てへん＋劣」、第4水準2-13-28］\n［＃挿絵（fig01.png、横320×縦240）入る］\n",
    );
    let out: String = book.sections.iter().map(|s| s.xhtml.as_str()).collect();
    assert!(
        out.contains("崎と<span class=\"gaiji\" title=\"「てへん＋劣」、第4水準2-13-28\">※</span>"),
        "{out}"
    );
    assert!(
        out.contains("<img class=\"sashie\" src=\"fig01.png\" alt=\"\" />"),
        "{out}"
    );
    assert_eq!(book.images, ["fig01.png"]);
}

#[test]
fn escaping_and_unknown_annotations() {
    let book = parse_text("t\na\n\nA<B&C［＃ほげ］\n");
    assert!(book.sections[0].xhtml.contains("A&lt;B&amp;C"));
    assert_eq!(book.warnings, ["unsupported annotation: ［＃ほげ］"]);
    // Editorial notes are silently dropped.
    let book = parse_text("t\na\n\n誤字［＃「誤字」は底本では「誤時」］\n");
    assert!(book.warnings.is_empty());
}

#[test]
fn unbalanced_markup_is_kept_as_text() {
    let out = body("t\na\n\nあ《い と［＃閉じない\n");
    assert!(out.contains("あ《い と［＃閉じない"), "{out}");
}

#[test]
fn zip_and_shift_jis() {
    let utf8 = SAMPLE.replace('\n', "\r\n");
    let zip = fumi_core::zip::testing::build(&[("wagahai.txt", utf8.as_bytes())], true);
    let book = parse_zip(&zip).unwrap();
    assert_eq!(book.title, "吾輩は猫である");

    #[cfg(feature = "sjis")]
    {
        let (sjis, _, _) = encoding_rs::SHIFT_JIS.encode(SAMPLE);
        assert!(std::str::from_utf8(&sjis).is_err());
        assert_eq!(decode(&sjis).unwrap(), SAMPLE);
    }
}

#[test]
fn section_documents() {
    let book = parse_text(SAMPLE);
    let doc = section_document(&book, 0, Some("aozora.css"));
    assert!(doc.contains("<link rel=\"stylesheet\" type=\"text/css\" href=\"aozora.css\" />"));
    assert!(doc.contains("<title>吾輩は猫である</title>"));
    assert!(section_document(&book, 0, None).contains("writing-mode: vertical-rl"));
}

#[test]
fn official_xhtml() {
    let html = "<html><body><h1 class=\"title\">羅生門</h1><h2 class=\"author\">芥川龍之介</h2>\
        <div class=\"main_text\"><ruby><rb>下人</rb><rp>（</rp><rt>げにん</rt><rp>）</rp></ruby>が<div class=\"jisage_2\">x</div></div>\
        <div class=\"bibliographical_information\">底本：…</div></body></html>";
    let book = parse_xhtml(html);
    assert_eq!(book.title, "羅生門");
    assert_eq!(book.author, "芥川龍之介");
    assert!(
        book.sections[0]
            .xhtml
            .ends_with("<div class=\"jisage_2\">x</div>")
    );
    assert_eq!(book.colophon, "底本：…");
}

#[test]
fn numbers() {
    assert_eq!(super::inline_number_for_tests("１２"), Some(12));
    assert_eq!(super::inline_number_for_tests("十二"), Some(12));
    assert_eq!(super::inline_number_for_tests("二十"), Some(20));
    assert_eq!(super::inline_number_for_tests("x"), None);
}

#[test]
fn colophon_closes_the_last_section() {
    let book = parse_text(SAMPLE);
    let last = section_document(&book, book.sections.len() - 1, None);
    assert!(last.contains("<div class=\"colophon\" role=\"doc-colophon\">"));
    assert!(last.contains("底本：「夏目漱石全集1」ちくま文庫、筑摩書房"));
    assert!(!section_document(&book, 0, None).contains("class=\"colophon\""));

    // A book without page breaks still shows it.
    let one = parse_text("題\n著者\n\n本文\n\n底本：「本」\n入力：誰か\n");
    assert_eq!(one.sections.len(), 1);
    assert!(section_document(&one, 0, None).contains("<p>入力：誰か</p>"));

    // No colophon, no element.
    let none = parse_text("題\n著者\n\n本文\n");
    assert!(!section_document(&none, 0, None).contains("colophon\""));
}

#[test]
fn colophon_text() {
    let book = parse_text("題\n著者\n\n本文\n\n底本：「A&B」\n\n入力：誰か\n");
    assert_eq!(book.colophon_text(), "底本：「A&B」\n入力：誰か");

    let html = "<html><body><div class=\"main_text\">x</div>\
        <div class=\"bibliographical_information\"><hr />\n<br />\n底本：「羅生門」&amp;<br />\n入力：&#x91CE;口<br /></div></body></html>";
    assert_eq!(
        parse_xhtml(html).colophon_text(),
        "底本：「羅生門」&\n入力：野口"
    );
    assert_eq!(AozoraBook::default().colophon_text(), "");
}

/// Aozora notation inside a Project Gutenberg text (#31617, 刺靑).
#[test]
fn gutenberg_wrapped_aozora_text() {
    let text = "The Project Gutenberg eBook of 刺靑\n\nTitle: 刺靑\n\nAuthor: Jun'ichiro Tanizaki\n\nLanguage: Japanese\n\n*** START OF THE PROJECT GUTENBERG EBOOK 刺靑 ***\n\n\nProduced by Kaoru Tanaka\n\nTitle: 刺靑 (Shisei)\nAuthor: 谷崎潤一郞 (Junichiro Tanizaki)\n\n-------------------------------------------------------\n《...》 shows ruby.\n-------------------------------------------------------\n\n　刺靑　谷崎潤一郞\n\n　其《そ》れはまだ人々が「愚《おろか》」と云ふ貴い德を持つて居て、\n\n*** END OF THE PROJECT GUTENBERG EBOOK 刺靑 ***\n\nSection 1. General Terms of Use\n";
    let book = parse_text(text);
    assert_eq!(book.title, "刺靑");
    assert_eq!(book.author, "谷崎潤一郞");
    let body: String = book.sections.iter().map(|s| s.xhtml.as_str()).collect();
    assert!(body.contains("<rt>そ</rt>"), "{body}");
    for gone in [
        "Project Gutenberg",
        "PROJECT GUTENBERG",
        "Produced by",
        "shows ruby",
        "General Terms",
    ] {
        assert!(!body.contains(gone), "{gone}");
    }
}

#[test]
fn kanbun_left_side_and_block_annotations() {
    let book = parse_text(
        "t\na\n\n不［＃レ］知［＃（ル）］\n傍［＃「傍」の左に傍点］と訓［＃「訓」の左に「くん」のルビ］\nH2［＃「2」は下付き小文字］\n［＃ここから罫囲み］\n一\n［＃改ページ］\n二\n［＃ここで罫囲み終わり］\n",
    );
    let s = &book.sections[0].xhtml;
    for part in [
        "<sub class=\"kaeriten\">レ</sub>",
        "<sup class=\"okurigana\">ル</sup>",
        "<em class=\"sesame_dot left\">傍</em>",
        "<ruby class=\"left\">訓<rt>くん</rt></ruby>",
        "<sub class=\"kogaki\">2</sub>",
        "<div class=\"keigakomi\">\n<p>一</p>\n</div>",
    ] {
        assert!(s.contains(part), "{part}: {s}");
    }
    assert_eq!(
        book.sections[1].xhtml,
        "<div class=\"keigakomi\">\n<p>二</p>\n</div>\n"
    );
    assert!(book.warnings.is_empty(), "{:?}", book.warnings);
}

#[test]
fn crafted_lines_neither_overflow_nor_hang() {
    let nested = format!("t\n\nx{}", "［＃「x」に傍点］".repeat(20_000));
    let html = &parse_text(&nested).sections[0].xhtml;
    assert_eq!(html.matches("<em").count(), 32);

    let ranges = format!(
        "t\n\n{}x{}",
        "［＃傍点］".repeat(20_000),
        "［＃傍点終わり］".repeat(20_000)
    );
    assert!(parse_text(&ranges).sections[0].xhtml.matches("<em").count() <= 32);

    let markers = "*** START OF THE PROJECT GUTENBERG EBOOK X ***\n".repeat(20_000);
    let _ = parse_text(&markers);

    let blocks = "［＃ここから太字］\n".repeat(1_000) + "x\n［＃改ページ］\ny\n";
    let book = parse_text(&format!("t\n\n{blocks}"));
    assert_eq!(book.sections[1].xhtml.matches("<div").count(), 16);

    let _ = parse_xhtml(&format!(
        "<div class=\"main_text\">{}",
        "<div>".repeat(200_000)
    ));
}

#[test]
fn annotation_targets_span_nodes() {
    let book = parse_text("t\n\nあ漢字《かんじ》だ［＃「漢字だ」に傍点］\n");
    assert_eq!(
        book.sections[0].xhtml,
        "<p>あ<em class=\"sesame_dot\"><ruby>漢字<rt>かんじ</rt></ruby>だ</em></p>\n"
    );
    let book = parse_text("t\n\n漢字《かんじ》［＃「字」に傍点］\n");
    assert!(!book.sections[0].xhtml.contains("<em"));
}
