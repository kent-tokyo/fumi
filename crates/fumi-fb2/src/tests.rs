use super::*;

const BOOK: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<FictionBook xmlns="http://www.gribuser.ru/xml/fictionbook/2.0" xmlns:l="http://www.w3.org/1999/xlink">
<description><title-info>
  <author><first-name>Anton</first-name><last-name>Chekhov</last-name></author>
  <author><nickname>anon</nickname></author>
  <book-title>Short Stories</book-title>
  <lang>en</lang>
  <coverpage><image l:href="#cover.png"/></coverpage>
</title-info></description>
<body>
  <title><p>Short Stories</p></title>
  <epigraph><p>Brevity is the sister of talent.</p><text-author>A. C.</text-author></epigraph>
  <section id="s1">
    <title><p>Chapter 1</p><p>The Beginning</p></title>
    <p>It was <emphasis>dark</emphasis> &amp; cold.<a l:href="#n1" type="note">1</a></p>
    <empty-line/>
    <section><title><p>Part A</p></title><p>Inner <strong>text</strong>.</p></section>
  </section>
  <section>
    <p>Untitled, with a picture:</p>
    <image l:href="#cover.png"/>
    <section><title><p>Part B</p></title><poem><stanza><v>Line one</v><v>Line two</v></stanza></poem></section>
    <p>See <a l:href="#s1">chapter one</a>.</p>
  </section>
</body>
<body name="notes">
  <title><p>Notes</p></title>
  <section id="n1"><title><p>1</p></title><p>A note.</p></section>
</body>
<binary id="cover.png" content-type="image/png">iVBORw0K
GgoAAAAN</binary>
</FictionBook>"##;

#[test]
fn metadata() {
    let b = parse(BOOK).unwrap();
    assert_eq!(b.title, "Short Stories");
    assert_eq!(b.authors, ["Anton Chekhov", "anon"]);
    assert_eq!(b.language, "en");
    assert_eq!(b.cover.as_deref(), Some("cover.png"));
    assert_eq!(b.binaries.len(), 1);
    assert_eq!(b.binaries[0].content_type, "image/png");
    assert!(b.binaries[0].data.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert!(b.binary("fb2/cover.png").is_some());
    assert!(b.binary("cover.png").is_none());
}

#[test]
fn sections_and_toc() {
    let b = parse(BOOK).unwrap();
    // Front matter, two top-level sections, the notes.
    assert_eq!(b.sections.len(), 4);
    assert!(b.sections[0].contains("<img src=\"fb2/cover.png\""));
    assert!(b.sections[0].contains("<h1 class=\"title\">Short Stories</h1>"));
    assert!(b.sections[0].contains("<blockquote class=\"epigraph\">"));
    let s1 = &b.sections[1];
    assert!(s1.contains("<h2 class=\"title\">Chapter 1<br />The Beginning</h2>"));
    assert!(s1.contains("It was <em>dark</em> &amp; cold."));
    assert!(
        s1.contains("<sup><a href=\"fumi-section-3.xhtml#n1\" role=\"doc-noteref\">1</a></sup>")
    );
    assert!(s1.contains("<h3 class=\"title\">Part A</h3>"));
    assert!(s1.contains("<p class=\"empty-line\"><br /></p>"));
    let s2 = &b.sections[2];
    assert!(s2.contains("<div class=\"image\"><img src=\"fb2/cover.png\" alt=\"\" /></div>"));
    assert!(s2.contains("<p class=\"v\">Line one</p>"));
    assert!(s2.contains("<a href=\"fumi-section-1.xhtml#s1\">chapter one</a>"));
    assert!(b.sections[3].contains("<section id=\"n1\">"));

    let labels: Vec<_> = b.toc.iter().map(|t| (t.text.as_str(), t.section)).collect();
    // The untitled second section lifts its titled child.
    assert_eq!(
        labels,
        [("Chapter 1 The Beginning", 1), ("Part B", 2), ("Notes", 3)]
    );
    assert_eq!(b.toc[0].id, "s1");
    assert_eq!(b.toc[0].children[0].text, "Part A");
}

#[test]
fn document() {
    let b = parse(BOOK).unwrap();
    let doc = section_document(&b, 1);
    assert!(doc.starts_with("<?xml"));
    assert!(doc.contains("lang=\"en\""));
    assert!(doc.contains("<title>Short Stories</title>"));
    // Well-formed XHTML.
    let mut r = quick_xml::Reader::from_str(&doc);
    loop {
        match r.read_event() {
            Ok(quick_xml::events::Event::Eof) => break,
            Ok(_) => {}
            Err(e) => panic!("{e}"),
        }
    }
}

#[test]
fn detection_and_errors() {
    assert!(is_fb2(BOOK.as_bytes()));
    assert!(!is_fb2(b"<html/>"));
    assert_eq!(
        declared_encoding(b"<?xml version=\"1.0\" encoding='windows-1251'?><FictionBook/>"),
        Some("windows-1251".into())
    );
    assert_eq!(declared_encoding(b"<FictionBook/>"), None);
    assert_eq!(parse("<html/>"), Err(Error::NotFictionBook));
    // A body with no sections is one document.
    let b = parse("<FictionBook><body><p>Only text</p></body></FictionBook>").unwrap();
    assert_eq!(b.sections.len(), 1);
    assert!(b.sections[0].contains("<p>Only text</p>"));
    // No body at all still gives one (empty) section.
    assert_eq!(parse("<FictionBook/>").unwrap().sections.len(), 1);
}

#[test]
fn epub() {
    let b = parse(BOOK).unwrap();
    let epub = to_epub(&b);
    let zip = fumi_core::zip::ZipArchive::new(&epub[..]).unwrap();
    assert_eq!(
        zip.read("mimetype").unwrap().as_ref(),
        b"application/epub+zip"
    );
    let opf = zip.read_to_string("OEBPS/content.opf").unwrap();
    assert!(opf.contains("<dc:title>Short Stories</dc:title>"));
    assert!(opf.contains("<dc:creator>Anton Chekhov</dc:creator>"));
    assert!(
        opf.contains("href=\"fb2/cover.png\" media-type=\"image/png\" properties=\"cover-image\"")
    );
    assert_eq!(opf.matches("<itemref").count(), 4);
    let nav = zip.read_to_string("OEBPS/nav.xhtml").unwrap();
    assert!(nav.contains("<a href=\"fumi-section-1.xhtml#s1\">Chapter 1 The Beginning</a><ol>"));
    assert!(
        zip.read("OEBPS/fb2/cover.png")
            .unwrap()
            .starts_with(b"\x89PNG")
    );
    assert!(
        zip.read_to_string("OEBPS/fumi-section-3.xhtml")
            .unwrap()
            .contains("id=\"n1\"")
    );
}

#[test]
fn epub_opens() {
    let b = parse(BOOK).unwrap();
    let epub = fumi_epub::Epub::open(to_epub(&b)).unwrap();
    assert_eq!(epub.package.metadata.title, "Short Stories");
    assert_eq!(epub.package.spine.len(), 4);
    assert_eq!(epub.package.toc.len(), 3);
    assert_eq!(epub.package.toc[0].children[0].label, "Part A");
    assert!(epub.read("OEBPS/fb2/cover.png").is_ok());
}
