use super::*;

fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    fumi_core::zip::write_stored(files).unwrap()
}

fn spine(epub: &fumi_epub::Epub<Vec<u8>>) -> Vec<String> {
    (0..epub.package.spine.len())
        .map(|i| String::from_utf8(epub.read_spine(i).unwrap().into_owned()).unwrap())
        .collect()
}

const W: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#;

fn docx(body: &str, styles: &str, extra: &[(&str, &[u8])]) -> Vec<u8> {
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document {W}><w:body>{body}</w:body></w:document>"#
    );
    let styles = format!(r#"<?xml version="1.0"?><w:styles {W}>{styles}</w:styles>"#);
    let mut files: Vec<(&str, &[u8])> = vec![
        ("[Content_Types].xml", br#"<Types><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#),
        ("_rels/.rels", br#"<Relationships><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#),
        ("word/document.xml", document.as_bytes()),
        ("word/styles.xml", styles.as_bytes()),
        ("word/_rels/document.xml.rels", br#"<Relationships><Relationship Id="rIdImg" Type="image" Target="media/image1.png"/><Relationship Id="rIdLink" Type="hyperlink" Target="https://example.org/" TargetMode="External"/></Relationships>"#),
        ("word/media/image1.png", b"\x89PNG fake"),
        ("docProps/core.xml", br#"<cp:coreProperties xmlns:cp="x" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Leaves of Grass</dc:title><dc:creator>Walt Whitman</dc:creator></cp:coreProperties>"#),
    ];
    files.extend_from_slice(extra);
    zip(&files)
}

const STYLES: &str = r#"<w:docDefaults><w:rPrDefault><w:rPr><w:lang w:val="en-US" w:eastAsia="ja-JP"/></w:rPr></w:rPrDefault></w:docDefaults>
<w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/></w:style>
<w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/></w:style>
<w:style w:type="character" w:styleId="Strong"><w:name w:val="Strong"/><w:rPr><w:b/></w:rPr></w:style>"#;

#[test]
fn docx_book() {
    let body = r#"
<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Inscriptions</w:t></w:r></w:p>
<w:p><w:r><w:t xml:space="preserve">One's-self I </w:t></w:r><w:r><w:rPr><w:i/></w:rPr><w:t>sing</w:t></w:r><w:r><w:rPr><w:rStyle w:val="Strong"/></w:rPr><w:t>, a simple</w:t></w:r><w:r><w:t xml:space="preserve"> separate person</w:t></w:r><w:r><w:footnoteReference w:id="1"/></w:r><w:r><w:t>.</w:t></w:r></w:p>
<w:p><w:hyperlink w:anchor="later"><w:r><w:t>See later</w:t></w:r></w:hyperlink><w:r><w:t xml:space="preserve"> or </w:t></w:r><w:hyperlink r:id="rIdLink"><w:r><w:t>the web</w:t></w:r></w:hyperlink></w:p>
<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>First</w:t></w:r></w:p>
<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>Second</w:t></w:r></w:p>
<w:tbl><w:tr><w:tc><w:p><w:r><w:t>a</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:gridSpan w:val="2"/></w:tcPr><w:p><w:r><w:t>b</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Starting from Paumanok</w:t></w:r></w:p>
<w:p><w:pPr><w:pStyle w:val="Heading2"/></w:pPr><w:bookmarkStart w:id="0" w:name="later"/><w:r><w:t>Part 1</w:t></w:r></w:p>
<w:p><w:r><w:drawing><wp:inline><wp:docPr id="1" name="Picture" descr="A leaf"/><a:graphic><a:graphicData><a:blip r:embed="rIdImg"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>
<w:p><w:r><w:ruby><w:rt><w:r><w:t>かん</w:t></w:r></w:rt><w:rubyBase><w:r><w:t>漢</w:t></w:r></w:rubyBase></w:ruby></w:r></w:p>
<w:p><w:r><w:br w:type="page"/></w:r><w:r><w:t>After the break.</w:t></w:r></w:p>
<w:sectPr/>"#;
    let numbering = format!(
        r#"<w:numbering {W}><w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:numFmt w:val="decimal"/></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num></w:numbering>"#
    );
    let footnotes = format!(
        r#"<w:footnotes {W}><w:footnote w:type="separator" w:id="-1"><w:p/></w:footnote><w:footnote w:id="1"><w:p><w:r><w:t>A note.</w:t></w:r></w:p></w:footnote></w:footnotes>"#
    );
    let bytes = docx(
        body,
        STYLES,
        &[
            ("word/numbering.xml", numbering.as_bytes()),
            ("word/footnotes.xml", footnotes.as_bytes()),
        ],
    );
    let epub = fumi_epub::Epub::open(docx_to_epub(&bytes).unwrap()).unwrap();
    let m = &epub.package.metadata;
    assert_eq!(m.title, "Leaves of Grass");
    assert_eq!(m.creators, ["Walt Whitman"]);
    // Too little text to tell: the styles' default language.
    assert_eq!(m.language, "en-US");
    let s = spine(&epub);
    // Two chapters, the page break, and the notes.
    assert_eq!(s.len(), 4, "{s:#?}");
    assert!(s[0].contains("<h1 id=\"fumi-h1\">Inscriptions</h1>"));
    assert!(s[0].contains(
        "One's-self I <i>sing</i><b>, a simple</b> separate person<sup><a epub:type=\"noteref\""
    ));
    assert!(s[0].contains("href=\"fumi-notes.xhtml#fn1\""));
    assert!(s[0].contains("<a href=\"fumi-section-1.xhtml#later\">See later</a>"));
    assert!(s[0].contains("<a href=\"https://example.org/\">the web</a>"));
    assert!(s[0].contains("<ol><li>First</li><li>Second</li></ol>"));
    assert!(s[0].contains("<td colspan=\"2\"><p>b</p></td>"));
    assert!(s[1].contains("<img src=\"word/media/image1.png\" alt=\"A leaf\"/>"));
    assert!(s[1].contains("<ruby>漢<rt>かん</rt></ruby>"));
    assert!(s[2].contains("After the break."));
    assert!(s[3].contains("<aside epub:type=\"footnote\" role=\"doc-footnote\" id=\"fn1\">"));
    assert!(s[3].contains("A note."));
    assert_eq!(
        &epub.read("word/media/image1.png").unwrap()[..],
        b"\x89PNG fake"
    );
    let toc: Vec<_> = epub
        .package
        .toc
        .iter()
        .map(|t| (t.label.as_str(), t.children.len()))
        .collect();
    assert_eq!(toc, [("Inscriptions", 0), ("Starting from Paumanok", 1)]);
}

#[test]
fn docx_vertical_japanese() {
    let body = r#"<w:p><w:r><w:t>吾輩は猫である。名前はまだ無い。どこで生れたかとんと見当がつかぬ。</w:t></w:r></w:p><w:sectPr><w:textDirection w:val="tbRl"/></w:sectPr>"#;
    let epub = fumi_epub::Epub::open(docx_to_epub(&docx(body, STYLES, &[])).unwrap()).unwrap();
    assert_eq!(epub.package.metadata.language, "ja");
    assert_eq!(epub.page_progression(), fumi_core::PageProgression::Rtl);
    assert!(spine(&epub)[0].contains("writing-mode:vertical-rl"));
}

#[test]
fn not_documents() {
    assert!(docx_to_epub(b"not a zip").is_err());
    assert!(
        odt_to_epub(&zip(&[(
            "mimetype",
            b"application/vnd.oasis.opendocument.text"
        )]))
        .is_err()
    );
}

#[test]
fn odt_book() {
    let content = r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:xlink="http://www.w3.org/1999/xlink">
<office:automatic-styles>
<style:style style:name="T1" style:family="text"><style:text-properties fo:font-weight="bold"/></style:style>
<style:style style:name="P1" style:family="paragraph"><style:paragraph-properties fo:break-before="page" fo:text-align="center"/></style:style>
</office:automatic-styles>
<office:body><office:text>
<text:h text:outline-level="1">第一回</text:h>
<text:p>話說<text:span text:style-name="T1">天下</text:span>大勢，<text:s text:c="2"/>分久必合<text:note text:id="ftn1" text:note-class="footnote"><text:note-citation>1</text:note-citation><text:note-body><text:p>註釋。</text:p></text:note-body></text:note>。</text:p>
<text:list><text:list-item><text:p>甲</text:p></text:list-item><text:list-item><text:p>乙</text:p></text:list-item></text:list>
<table:table><table:table-row><table:table-cell><text:p>x</text:p></table:table-cell></table:table-row></table:table>
<text:p><text:a xlink:href="https://zh.wikisource.org/">維基文庫</text:a><draw:frame draw:name="pic"><draw:image xlink:href="Pictures/a.png"/></draw:frame></text:p>
<text:p text:style-name="P1">新的一頁。</text:p>
<text:h text:outline-level="1">第二回</text:h>
<text:p><text:ruby><text:ruby-base>漢</text:ruby-base><text:ruby-text>hàn</text:ruby-text></text:ruby>這個們說國來</text:p>
</office:text></office:body></office:document-content>"#;
    let meta = r#"<office:document-meta xmlns:office="o" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:meta="m"><office:meta><dc:title>三國演義</dc:title><meta:initial-creator>羅貫中</meta:initial-creator></office:meta></office:document-meta>"#;
    let styles = r#"<office:document-styles xmlns:office="o" xmlns:style="s"><office:automatic-styles><style:page-layout style:name="pm1"><style:page-layout-properties style:writing-mode="tb-rl"/></style:page-layout></office:automatic-styles></office:document-styles>"#;
    let bytes = zip(&[
        ("mimetype", b"application/vnd.oasis.opendocument.text"),
        ("content.xml", content.as_bytes()),
        ("meta.xml", meta.as_bytes()),
        ("styles.xml", styles.as_bytes()),
        ("Pictures/a.png", b"PNG"),
    ]);
    let archive = fumi_core::zip::ZipArchive::new(&bytes[..]).unwrap();
    assert!(is_odt(&archive));
    assert!(!is_docx(&archive));
    let epub = fumi_epub::Epub::open(odt_to_epub(&bytes).unwrap()).unwrap();
    let m = &epub.package.metadata;
    assert_eq!(m.title, "三國演義");
    assert_eq!(m.creators, ["羅貫中"]);
    assert_eq!(m.language, "zh-Hant");
    assert_eq!(epub.page_progression(), fumi_core::PageProgression::Rtl);
    let s = spine(&epub);
    assert_eq!(s.len(), 4, "{s:#?}");
    assert!(
        s[0].contains("話說<b>天下</b>大勢，\u{a0}\u{a0}分久必合<sup><a epub:type=\"noteref\"")
    );
    assert!(s[0].contains("<ul><li>甲</li><li>乙</li></ul>"));
    assert!(s[0].contains("<td><p>x</p></td>"));
    assert!(s[0].contains("<a href=\"https://zh.wikisource.org/\">維基文庫</a><img src=\"Pictures/a.png\" alt=\"pic\"/>"));
    assert!(s[1].contains("<p class=\"center\">新的一頁。</p>"));
    assert!(s[2].contains("<ruby>漢<rt>hàn</rt></ruby>"));
    assert!(s[3].contains("註釋。"));
    assert_eq!(epub.package.toc.len(), 2);
}

#[test]
fn rtf_book() {
    let rtf = br#"{\rtf1\ansi\ansicpg1252\deff0\deflang1033{\fonttbl{\f0\froman Times;}{\f1\fnil\fcharset134 SimSun;}}
{\stylesheet{\s0 Normal;}{\s1\outlinelevel0 heading 1;}}
{\info{\title The Raven}{\author Edgar Allan Poe}}
{\pard\s1 THE RAVEN\par}
\pard Once upon a midnight \b dreary\b0 , while I pondered, \i weak\i0  and weary,\par
Caf\'e9 \u8220?quoted\u8221?{\footnote \pard A footnote.\par} end.\par
{\field{\*\fldinst{HYPERLINK "https://poets.org/"}}{\fldrslt{Poets}}} site.\line next line\par
{\f1 \'d6\'d0\'ce\'c4}\par
{\*\shppict{\pict\pngblip\picw10\pich10 89504e47}}\par
\page After.\par
}"#;
    let decode = |label: &str, bytes: &[u8]| -> String {
        assert_eq!(label, "gbk");
        assert_eq!(bytes, [0xd6, 0xd0, 0xce, 0xc4]);
        "中文".to_owned()
    };
    assert!(is_rtf(rtf));
    let epub = fumi_epub::Epub::open(rtf_to_epub(rtf, &decode)).unwrap();
    let m = &epub.package.metadata;
    assert_eq!(m.title, "The Raven");
    assert_eq!(m.creators, ["Edgar Allan Poe"]);
    assert_eq!(m.language, "en-US");
    let s = spine(&epub);
    assert_eq!(s.len(), 3, "{s:#?}");
    assert!(s[0].contains("<h1 id=\"fumi-h1\">THE RAVEN</h1>"));
    assert!(s[0].contains(
        "<p>Once upon a midnight <b>dreary</b>, while I pondered, <i>weak</i> and weary,</p>"
    ));
    assert!(s[0].contains("<p>Café “quoted”<sup>"), "{}", s[0]);
    assert!(s[0].contains("<p>Café “quoted”<sup><a epub:type=\"noteref\""));
    assert!(s[0].contains("<a href=\"https://poets.org/\">Poets</a> site.<br/>next line"));
    assert!(s[0].contains("<p>中文</p>"));
    assert!(s[0].contains("<img src=\"images/rtf1.png\""));
    assert!(s[1].contains("After."));
    assert!(s[2].contains("A footnote."));
    assert_eq!(&epub.read("images/rtf1.png").unwrap()[..], b"\x89PNG");
    assert!(!s.concat().contains("Times"));
}

#[test]
fn docx_note_referring_to_itself() {
    let footnotes = format!(
        r#"<w:footnotes {W}><w:footnote w:id="1"><w:p><w:r><w:t>Again</w:t></w:r><w:r><w:footnoteReference w:id="1"/></w:r></w:p></w:footnote></w:footnotes>"#
    );
    let bytes = docx(
        r#"<w:p><w:r><w:t>Text</w:t></w:r><w:r><w:footnoteReference w:id="1"/></w:r></w:p>"#,
        STYLES,
        &[("word/footnotes.xml", footnotes.as_bytes())],
    );
    let epub = fumi_epub::Epub::open(docx_to_epub(&bytes).unwrap()).unwrap();
    assert!(spine(&epub).concat().contains("Again"));
}

#[test]
fn rtf_link_across_a_paragraph_break() {
    let rtf = br#"{\rtf1 a{\field{\*\fldinst HYPERLINK "u"}{\fldrslt \par \'e9}}\par}"#;
    fumi_epub::Epub::open(rtf_to_epub(rtf, &|_, _| String::new())).unwrap();
}
