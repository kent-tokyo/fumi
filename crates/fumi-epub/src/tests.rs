use super::*;
use fumi_core::zip::testing::build;

const CONTAINER: &[u8] = br#"<?xml version="1.0"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles><rootfile full-path="item/standard.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>"#;

const OPF3: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="uid" xml:lang="ja">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
  <dc:title id="title">吾輩は猫である &amp; その他</dc:title>
  <dc:creator id="c1">夏目 漱石</dc:creator>
  <dc:creator id="c2">編集部</dc:creator>
  <dc:language>ja</dc:language>
  <dc:identifier id="other">urn:isbn:0000</dc:identifier>
  <dc:identifier id="uid">urn:uuid:1234</dc:identifier>
  <meta property="rendition:layout">pre-paginated</meta>
  <meta name="primary-writing-mode" content="vertical-rl"/>
</metadata>
<manifest>
  <item id="nav" href="navigation-documents.xhtml" media-type="application/xhtml+xml" properties="nav"/>
  <item id="cover" href="image/cover.jpg" media-type="image/jpeg" properties="cover-image"/>
  <item id="p-001" href="xhtml/p%2D001.xhtml" media-type="application/xhtml+xml" properties="svg"/>
  <item id="p-002" href="xhtml/p-002.xhtml" media-type="application/xhtml+xml"/>
  <item id="p-003" href="xhtml/p-003.xhtml" media-type="application/xhtml+xml"/>
</manifest>
<spine page-progression-direction="rtl">
  <itemref linear="yes" idref="p-001" properties="rendition:page-spread-center"/>
  <itemref idref="p-002" properties="page-spread-left"/>
  <itemref idref="p-003" properties="page-spread-right rendition:layout-reflowable"/>
  <itemref idref="missing"/>
  <itemref idref="nav" linear="no"/>
</spine>
</package>"#;

const NAV: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
<body>
<nav epub:type="landmarks"><ol><li><a href="xhtml/p-002.xhtml">ignored</a></li></ol></nav>
<nav epub:type="toc" id="toc"><h1>目次</h1>
<ol>
  <li><a href="xhtml/p-001.xhtml">表紙</a></li>
  <li><span>第一部</span>
    <ol>
      <li><a href="xhtml/p-002.xhtml#c1">第一章
         猫</a></li>
      <li><a href="xhtml/p-003.xhtml">第二章 &amp; 犬</a></li>
    </ol>
  </li>
</ol>
</nav>
</body></html>"#;

fn epub3() -> Vec<u8> {
    build(
        &[
            ("mimetype", b"application/epub+zip"),
            ("META-INF/container.xml", CONTAINER),
            ("item/standard.opf", OPF3.as_bytes()),
            ("item/navigation-documents.xhtml", NAV.as_bytes()),
            ("item/xhtml/p-001.xhtml", b"<html>1</html>"),
            ("item/xhtml/p-002.xhtml", b"<html>2</html>"),
            ("item/xhtml/p-003.xhtml", b"<html>3</html>"),
            ("item/image/cover.jpg", b"\xFF\xD8\xFF"),
        ],
        true,
    )
}

#[test]
fn epub3_metadata() {
    let data = epub3();
    let book = Epub::open(&data).unwrap();
    let p = &book.package;
    assert_eq!(p.opf_path, "item/standard.opf");
    assert_eq!(p.version, "3.0");
    assert_eq!(p.metadata.title, "吾輩は猫である & その他");
    assert_eq!(p.metadata.creators, ["夏目 漱石", "編集部"]);
    assert_eq!(p.metadata.language, "ja");
    assert_eq!(p.metadata.identifier, "urn:uuid:1234");
    assert_eq!(
        p.metadata.primary_writing_mode.as_deref(),
        Some("vertical-rl")
    );
    assert_eq!(p.page_progression, Some(PageProgression::Rtl));
    assert!(p.fixed_layout);
    assert_eq!(
        p.manifest[p.cover_image.unwrap()].path,
        "item/image/cover.jpg"
    );
}

#[test]
fn epub3_spine() {
    let data = epub3();
    let book = Epub::open(&data).unwrap();
    let s = &book.package.spine;
    assert_eq!(s.len(), 4, "unknown idrefs are skipped");
    assert_eq!(book.spine_item(0).unwrap().path, "item/xhtml/p-001.xhtml");
    assert_eq!(s[0].spread, Some(PageSpread::Center));
    assert_eq!(s[1].spread, Some(PageSpread::Left));
    assert_eq!(s[2].spread, Some(PageSpread::Right));
    assert!(s[0].fixed_layout && !s[2].fixed_layout);
    assert!(!s[3].linear);
    // CFI steps count every itemref, including the one with a missing item.
    let steps: Vec<_> = s.iter().map(|i| i.cfi_step).collect();
    assert_eq!(steps, [2, 4, 6, 10]);
    assert_eq!(book.package.spine_cfi_step, 6);
    assert_eq!(&*book.read_spine(1).unwrap(), b"<html>2</html>");
    assert_eq!(book.page_progression(), PageProgression::Rtl);
}

#[test]
fn epub3_nav() {
    let data = epub3();
    let toc = Epub::open(&data).unwrap().package.toc;
    assert_eq!(toc.len(), 2);
    assert_eq!(toc[0].label, "表紙");
    assert_eq!(toc[0].href, "item/xhtml/p-001.xhtml");
    assert_eq!(toc[1].label, "第一部");
    assert_eq!(toc[1].href, "");
    assert_eq!(toc[1].children.len(), 2);
    assert_eq!(toc[1].children[0].label, "第一章 猫");
    assert_eq!(toc[1].children[0].href, "item/xhtml/p-002.xhtml#c1");
    assert_eq!(toc[1].children[1].label, "第二章 & 犬");
}

#[test]
fn epub2_ncx_and_defaults() {
    let opf = r#"<?xml version="1.0"?>
<package version="2.0" xmlns="http://www.idpf.org/2007/opf" unique-identifier="id">
<metadata><dc:title xmlns:dc="http://purl.org/dc/elements/1.1/">Old</dc:title>
<meta name="cover" content="cov"/></metadata>
<manifest>
 <item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>
 <item id="cov" href="images/c.png" media-type="image/png"/>
 <item id="a" href="text/a.html" media-type="application/xhtml+xml"/>
</manifest>
<spine toc="ncx"><itemref idref="a"/></spine></package>"#;
    let ncx = r#"<?xml version="1.0"?>
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1"><navMap>
 <navPoint id="n1" playOrder="1"><navLabel><text>Chapter 1</text></navLabel><content src="text/a.html"/>
  <navPoint id="n2" playOrder="2"><navLabel><text>Section 1.1</text></navLabel><content src="text/a.html#s1"/></navPoint>
 </navPoint>
</navMap></ncx>"#;
    let container = br#"<container><rootfiles><rootfile full-path="OEBPS/content.opf"/></rootfiles></container>"#;
    let data = build(
        &[
            ("META-INF/container.xml", container),
            ("OEBPS/content.opf", opf.as_bytes()),
            ("OEBPS/toc.ncx", ncx.as_bytes()),
        ],
        false,
    );
    let book = Epub::open(&data).unwrap();
    let p = &book.package;
    assert_eq!(p.metadata.title, "Old");
    assert_eq!(
        p.manifest[p.cover_image.unwrap()].path,
        "OEBPS/images/c.png"
    );
    assert!(!p.fixed_layout);
    assert_eq!(book.page_progression(), PageProgression::Ltr);
    assert_eq!(p.toc[0].label, "Chapter 1");
    assert_eq!(p.toc[0].children[0].href, "OEBPS/text/a.html#s1");
}

#[test]
fn errors() {
    assert!(matches!(Epub::open(&b"nope"[..]), Err(Error::Zip(_))));
    let data = build(&[("mimetype", b"application/epub+zip")], false);
    assert_eq!(
        Epub::open(&data).unwrap_err(),
        Error::Missing("META-INF/container.xml")
    );
}

#[test]
fn path_resolution() {
    assert_eq!(resolve("a/b/c.opf", "/x/y.html"), "x/y.html");
    assert_eq!(resolve("c.opf", "./x/../y.html"), "y.html");
    assert_eq!(resolve("OPS/p.opf", "%E7%8C%AB.xhtml"), "OPS/猫.xhtml");
    assert_eq!(resolve("OPS/p.opf", "bad%2"), "OPS/bad%2");
}

fn minimal(metadata: &str, extra: &[(&str, &[u8])]) -> Vec<u8> {
    let opf = format!(
        r#"<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="uid">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">{metadata}</metadata>
<manifest><item id="a" href="a.xhtml" media-type="application/xhtml+xml"/></manifest>
<spine><itemref idref="a"/></spine></package>"#
    );
    let container =
        br#"<container><rootfiles><rootfile full-path="o.opf"/></rootfiles></container>"#;
    let mut files: Vec<(&str, &[u8])> = vec![
        ("META-INF/container.xml", container),
        ("o.opf", opf.as_bytes()),
        ("a.xhtml", b"<html/>"),
    ];
    files.extend_from_slice(extra);
    build(&files, true)
}

#[test]
fn default_progression() {
    let dir = |meta: &str| Epub::open(minimal(meta, &[])).unwrap().page_progression();
    // pkg-spine-progression-default: a right-to-left language.
    assert_eq!(dir("<dc:language>ar</dc:language>"), PageProgression::Rtl);
    assert_eq!(
        dir("<dc:language>he-IL</dc:language>"),
        PageProgression::Rtl
    );
    assert_eq!(
        dir("<dc:language>pa-Arab</dc:language>"),
        PageProgression::Rtl
    );
    assert_eq!(
        dir("<dc:language>uz-Latn</dc:language>"),
        PageProgression::Ltr
    );
    assert_eq!(dir("<dc:language>en</dc:language>"), PageProgression::Ltr);
    // Vertical right-to-left text in any language.
    let vertical = r#"<meta name="primary-writing-mode" content="vertical-rl"/>"#;
    assert_eq!(
        dir(&format!("<dc:language>zh-Hant</dc:language>{vertical}")),
        PageProgression::Rtl
    );
    assert_eq!(
        dir(&format!("<dc:language>ja</dc:language>{vertical}")),
        PageProgression::Rtl
    );
    assert_eq!(
        dir(
            r#"<dc:language>mn</dc:language><meta name="primary-writing-mode" content="vertical-lr"/>"#
        ),
        PageProgression::Ltr
    );
}

#[test]
fn rendition_spread() {
    let spread = |v: &str| {
        let meta = format!(r#"<meta property="rendition:spread">{v}</meta>"#);
        Epub::open(minimal(&meta, &[])).unwrap().package.spread
    };
    assert_eq!(spread("none"), Spread::None);
    assert_eq!(spread("landscape"), Spread::Landscape);
    assert_eq!(spread("both"), Spread::Both);
    assert_eq!(spread("portrait"), Spread::Both);
    assert_eq!(spread("auto"), Spread::Auto);
    assert_eq!(
        Epub::open(minimal("", &[])).unwrap().package.spread,
        Spread::Auto
    );
}

#[test]
fn obfuscated_fonts() {
    let font: Vec<u8> = (0..1500u32).map(|i| (i * 7 % 256) as u8).collect();
    let id = "urn:uuid:0123abcd-0000-1111-2222-333344445555";
    let mut idpf = font.clone();
    for (i, b) in idpf.iter_mut().take(1040).enumerate() {
        *b ^= super::obfuscation::sha1(id.as_bytes())[i % 20];
    }
    let enc = br#"<encryption xmlns="urn:oasis:names:tc:opendocument:xmlns:container" xmlns:enc="http://www.w3.org/2001/04/xmlenc#">
<enc:EncryptedData><enc:EncryptionMethod Algorithm="http://www.idpf.org/2008/embedding"/><enc:CipherData><enc:CipherReference URI="f.ttf"/></enc:CipherData></enc:EncryptedData>
</encryption>"#;
    let meta = format!(
        r#"<dc:identifier id="uid">  {id}
 </dc:identifier>"#
    );
    let data = minimal(
        &meta,
        &[
            ("META-INF/encryption.xml", enc),
            ("f.ttf", &idpf),
            ("g.ttf", &font),
        ],
    );
    let book = Epub::open(&data).unwrap();
    assert_eq!(book.obfuscation("f.ttf"), Some(Obfuscation::Idpf));
    assert_eq!(&*book.read("f.ttf").unwrap(), &font[..]);
    assert_eq!(book.obfuscation("g.ttf"), None);
    assert_eq!(&*book.read("g.ttf").unwrap(), &font[..]);
}

/// Project Gutenberg's EPUBs made from plain text list only the licence:
/// the chapter lines in the text make the contents, with anchors inserted
/// for those inside a paragraph.
#[test]
fn chapters_found_in_the_text() {
    let opf = r#"<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">x</dc:identifier><dc:title>紅樓夢</dc:title><dc:language>zh</dc:language></metadata><manifest><item id="t" href="t.xhtml" media-type="application/xhtml+xml"/><item id="f" href="f.xhtml" media-type="application/xhtml+xml"/><item id="nav" href="toc.xhtml" media-type="application/xhtml+xml" properties="nav"/></manifest><spine><itemref idref="t"/><itemref idref="f"/></spine></package>"#;
    let nav = r#"<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><body><nav epub:type="toc"><ol><li><a href="f.xhtml#pg-footer-heading">THE FULL PROJECT GUTENBERG™ LICENSE</a></li></ol></nav></body></html>"#;
    let text = "<html xmlns=\"http://www.w3.org/1999/xhtml\"><body><p id=\"id00000\">第一回　甄士隱夢幻識通靈</p>\n<p id=\"id00001\">此開卷第一回也．作者自云．\n家內的人來告訴這邊，意欲喚取進京之\n第四回</p>\n<p id=\"id00002\">----------------------\n\n薄命女偏逢薄命郎　葫蘆僧亂判葫蘆案\n卻說黛玉同姊妹們至王夫人處．</p></body></html>";
    let footer = "<html xmlns=\"http://www.w3.org/1999/xhtml\"><body><h2 id=\"pg-footer-heading\">THE FULL PROJECT GUTENBERG™ LICENSE</h2></body></html>";
    let zip = fumi_core::zip::write_stored(&[
        ("mimetype", b"application/epub+zip".as_slice()),
        ("META-INF/container.xml", CONTAINER),
        ("item/standard.opf", opf.as_bytes()),
        ("item/toc.xhtml", nav.as_bytes()),
        ("item/t.xhtml", text.as_bytes()),
        ("item/f.xhtml", footer.as_bytes()),
    ])
    .unwrap();
    let epub = Epub::open(zip).unwrap();
    let toc: Vec<(&str, &str)> = epub
        .package
        .toc
        .iter()
        .map(|p| (p.label.as_str(), p.href.as_str()))
        .collect();
    assert_eq!(
        toc,
        [
            ("第一回 甄士隱夢幻識通靈", "item/t.xhtml#id00000"),
            (
                "第四回\u{3000}薄命女偏逢薄命郎　葫蘆僧亂判葫蘆案",
                "item/t.xhtml#fumi-ch-2"
            ),
            (
                "THE FULL PROJECT GUTENBERG™ LICENSE",
                "item/f.xhtml#pg-footer-heading"
            ),
        ]
    );
    let doc = epub.read_spine_text(0).unwrap();
    assert!(
        doc.contains("進京之\n<span id=\"fumi-ch-2\"></span>第四回</p>"),
        "{doc}"
    );
    // A book with a real contents list is left alone.
    assert_eq!(epub.read_spine_text(1).unwrap(), footer);
}

fn with_opf(manifest: &str, spine: &str, extra: &[(&str, &[u8])]) -> Vec<u8> {
    let opf = format!(
        r#"<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="uid">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>t</dc:title></metadata>
<manifest>{manifest}</manifest><spine>{spine}</spine></package>"#
    );
    let container =
        br#"<container><rootfiles><rootfile full-path="o.opf"/></rootfiles></container>"#;
    let mut files: Vec<(&str, &[u8])> = vec![
        ("META-INF/container.xml", container),
        ("o.opf", opf.as_bytes()),
    ];
    files.extend_from_slice(extra);
    build(&files, true)
}

// W3C epub-tests pub-foreign_json-spine, pub-foreign_bad-fallback.
#[test]
fn foreign_spine_items_use_their_fallback() {
    let data = with_opf(
        r#"<item id="j" href="moby.json" media-type="application/json" fallback="x"/>
<item id="x" href="c.xhtml" media-type="application/xhtml+xml"/>
<item id="d" href="foo.dmg" media-type="application/octet-stream" fallback="p"/>
<item id="p" href="bar.psd" media-type="image/psd"/>
<item id="old" href="old.html" media-type="text/x-oeb1-document"/>
<item id="img" href="i.png" media-type="image/png"/>"#,
        r#"<itemref idref="j"/><itemref idref="d"/><itemref idref="old"/><itemref idref="img"/>"#,
        &[("c.xhtml", b"<html/>")],
    );
    let epub = Epub::open(&data).unwrap();
    let paths: Vec<_> = (0..epub.package.spine.len())
        .map(|i| epub.spine_item(i).unwrap().path.as_str())
        .collect();
    // The DMG's chain ends at a PSD: nothing to show, so it is left out.
    assert_eq!(paths, ["c.xhtml", "old.html", "i.png"]);
    assert_eq!(epub.package.spine[1].cfi_step, 6);

    let only_foreign = with_opf(
        r#"<item id="d" href="foo.dmg" media-type="application/octet-stream" fallback="p"/>
<item id="p" href="bar.psd" media-type="image/psd" fallback="d"/>"#,
        r#"<itemref idref="d"/>"#,
        &[],
    );
    assert!(Epub::open(&only_foreign).is_err());
}

// W3C epub-tests nav-non-text_img.
#[test]
fn image_links_in_the_toc_use_the_alt_text() {
    let nav = br#"<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><body>
<nav epub:type="toc"><ol>
<li><a href="c.xhtml">Start page</a></li>
<li><a href="c.xhtml#s"><img src="s.jpg" alt="Description of the Abbey" title="Image"/></a></li>
</ol></nav></body></html>"#;
    let data = with_opf(
        r#"<item id="x" href="c.xhtml" media-type="application/xhtml+xml"/>
<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>"#,
        r#"<itemref idref="x"/>"#,
        &[("c.xhtml", b"<html/>"), ("nav.xhtml", nav)],
    );
    let toc = Epub::open(&data).unwrap().package.toc;
    assert_eq!(toc[1].label, "Description of the Abbey");
}

// W3C epub-tests pub-foreign_image.
#[test]
fn foreign_images_use_their_fallback() {
    let data = with_opf(
        r#"<item id="x" href="c.xhtml" media-type="application/xhtml+xml"/>
<item id="psd" href="star.psd" media-type="image/vnd.adobe.photoshop" fallback="png"/>
<item id="png" href="star.png" media-type="image/png"/>
<item id="jpg" href="a.jpg" media-type="image/jpeg" fallback="png"/>"#,
        r#"<itemref idref="x"/>"#,
        &[("c.xhtml", b"<html/>")],
    );
    let epub = Epub::open(&data).unwrap();
    assert_eq!(epub.resource_path("star.psd"), "star.png");
    assert_eq!(epub.resource_path("a.jpg"), "a.jpg");
    assert_eq!(epub.resource_path("not/listed.png"), "not/listed.png");
}

#[test]
fn metadata_whitespace_is_collapsed() {
    let data = minimal(
        "<dc:title>  A \n  title </dc:title><dc:creator>\n Dave    Cramer </dc:creator>",
        &[],
    );
    let m = Epub::open(&data).unwrap().package.metadata;
    assert_eq!(
        (m.title.as_str(), m.creators[0].as_str()),
        ("A title", "Dave Cramer")
    );
}
