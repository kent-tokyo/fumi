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
