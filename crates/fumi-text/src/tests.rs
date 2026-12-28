use super::*;

const GUTENBERG: &str = "\u{FEFF}The Project Gutenberg eBook of Alice's Adventures in Wonderland\r
\r
Title: Alice's Adventures in Wonderland\r
\r
Author: Lewis Carroll\r
\r
Release date: June 27, 2008 [eBook #11]\r
\r
Language: English\r
\r
*** START OF THE PROJECT GUTENBERG EBOOK ALICE'S ADVENTURES IN WONDERLAND ***\r
\r
Alice's Adventures in Wonderland\r
\r
by Lewis Carroll\r
\r
\r
\r
\r
CHAPTER I.\r
Down the Rabbit-Hole\r
\r
\r
Alice was beginning to get very tired of sitting by her sister on the\r
bank, and of having nothing to do: once or twice she had peeped into the\r
book her sister was reading, but it had no pictures or conversations in\r
it, \"and what is the use of a book,\" thought Alice \"without pictures or\r
conversations?\"\r
\r
So she was considering in her own mind (as well as she could, for the\r
hot day made her feel very sleepy and stupid), whether the pleasure of\r
making a daisy-chain would be worth the trouble of getting up and _picking_\r
the daisies, when suddenly a White Rabbit with pink eyes ran close by her.\r
\r
     How doth the little crocodile\r
       Improve his shining tail,\r
     And pour the waters of the Nile\r
       On every golden scale!\r
\r
* * *\r
\r
There was nothing so very remarkable in that; nor did Alice think it so\r
very much out of the way to hear the Rabbit say to itself, \"Oh dear!\r
\r
\r
\r
\r
CHAPTER II.\r
The Pool of Tears\r
\r
\r
\"Curiouser and curiouser!\" cried Alice (she was so much surprised, that\r
for the moment she quite forgot how to speak good English); \"now I'm\r
opening out like the largest telescope that ever was! Good-bye, feet!\"\r
\r
*** END OF THE PROJECT GUTENBERG EBOOK ALICE'S ADVENTURES IN WONDERLAND ***\r
\r
Updated editions will replace the previous one--the old editions will\r
be renamed.\r
";

#[test]
fn gutenberg_text() {
    let b = parse_plain(GUTENBERG, "pg11.txt");
    assert_eq!(b.title, "Alice's Adventures in Wonderland");
    assert_eq!(b.author, "Lewis Carroll");
    assert_eq!(b.language, "en");
    // Front matter, then one section per chapter.
    assert_eq!(b.sections.len(), 3);
    let labels: Vec<_> = b.toc.iter().map(|t| (t.1.as_str(), t.2)).collect();
    assert_eq!(
        labels,
        [
            ("CHAPTER I. Down the Rabbit-Hole", 1),
            ("CHAPTER II. The Pool of Tears", 2)
        ]
    );
    let ch1 = &b.sections[1];
    assert!(ch1.starts_with("<h2 id=\"h1\">CHAPTER I.<br/>Down the Rabbit-Hole</h2>"));
    // Wrapped lines joined into paragraphs.
    assert!(ch1.contains("<p>Alice was beginning to get very tired of sitting by her sister on the bank, and of having"));
    assert!(ch1.contains("getting up and <i>picking</i> the daisies"));
    assert!(
        ch1.contains(
            "<p class=\"verse\">How doth the little crocodile\n  Improve his shining tail,"
        )
    );
    assert!(ch1.contains("<hr/>"));
    assert!(ch1.contains("&quot;Oh dear!</p>"));
    // No licence text.
    let all = b.sections.concat();
    assert!(!all.contains("Updated editions"));
    assert!(!all.contains("START OF"));
}

#[test]
fn gutenberg_epub() {
    let epub = fumi_epub::Epub::open(plain_to_epub(GUTENBERG, "")).unwrap();
    let m = &epub.package.metadata;
    assert_eq!(m.title, "Alice's Adventures in Wonderland");
    assert_eq!(m.creators, ["Lewis Carroll"]);
    assert_eq!(m.language, "en");
    assert_eq!(epub.package.spine.len(), 3);
    assert_eq!(epub.package.toc.len(), 2);
    assert_eq!(epub.package.toc[1].href, "fumi-section-2.xhtml#h2");
    let doc = String::from_utf8(epub.read_spine(1).unwrap().into_owned()).unwrap();
    assert!(doc.contains("lang=\"en\""));
    assert!(doc.contains("hyphens:auto"));
}

const CHINESE: &str = "紅樓夢\n作者：曹雪芹\n\n第一回　甄士隱夢幻識通靈　賈雨村風塵懷閨秀\n　　此開卷第一回也。作者自云：因曾歷過一番夢幻之後，故將真事隱去，而借「通靈」之說，撰此《石頭記》一書也。\n　　故曰「甄士隱」云云。但書中所記何事何人？自又云：「今風塵碌碌，一事無成，忽念及當日所有之女子，一一細考較去，覺其行止見識，皆出於我之上。」\n第二回　賈夫人仙逝揚州城　冷子興演說榮國府\n　　詩云：一局輸贏料不真，香銷茶盡尚逡巡。這個說來，他們都為了國事。\n";

#[test]
fn chinese_text() {
    let b = parse_plain(CHINESE, "hlm.txt");
    assert_eq!(b.language, "zh-Hant");
    assert_eq!(b.author, "曹雪芹");
    assert_eq!(b.title, "hlm");
    assert_eq!(b.sections.len(), 3);
    assert_eq!(b.toc.len(), 2);
    assert_eq!(b.toc[0].1, "第一回　甄士隱夢幻識通靈　賈雨村風塵懷閨秀");
    // One paragraph per line, the full-width indent left to CSS.
    assert!(b.sections[1].contains("<p>此開卷第一回也。"));
    assert!(b.sections[1].contains("<p>故曰「甄士隱」云云。"));
    let doc = String::from_utf8(
        fumi_epub::Epub::open(plain_to_epub(CHINESE, ""))
            .unwrap()
            .read_spine(1)
            .unwrap()
            .into_owned(),
    )
    .unwrap();
    assert!(doc.contains("lang=\"zh-Hant\""));
    assert!(doc.contains("text-indent:2em"));
}

#[test]
fn wrapped_chinese_joins_without_spaces() {
    let line =
        "这是一个很长的句子，用来测试中文文本在固定宽度换行时是否能够正确地合并成为一个段落。";
    let mut text = String::new();
    for _ in 0..10 {
        // Hard-wrapped at 20 characters, paragraphs separated by blank lines.
        let chars: Vec<char> = line.chars().collect();
        for c in chars.chunks(20) {
            text.extend(c);
            text.push('\n');
        }
        text.push('\n');
    }
    let b = parse_plain(&text, "");
    assert_eq!(b.language, "zh-Hans");
    assert!(b.sections[0].contains(&format!("<p>{line}</p>")));
}

#[test]
fn headings() {
    for (line, level) in [
        ("第十二回 林黛玉", Some(2)),
        ("第三章", Some(2)),
        ("第一卷 天下", Some(1)),
        ("卷一", Some(1)),
        ("第2节", Some(2)),
        ("楔子", Some(2)),
        ("CHAPTER IV.", Some(2)),
        ("Chapter 12", Some(2)),
        ("BOOK ONE", Some(1)),
        ("STAVE I: MARLEY'S GHOST", Some(2)),
        ("PREFACE", Some(2)),
        ("Chapter and verse were quoted to him", None),
        ("第一个人走了进来。", None),
        ("The end", None),
    ] {
        let b = parse_plain(&format!("{line}\n"), "");
        assert_eq!(b.toc.first().map(|t| t.0), level, "{line}");
    }
}

#[test]
fn language_guess() {
    assert_eq!(
        guess_language("吾輩は猫である。名前はまだ無い。どこで生れたかとんと見当がつかぬ。"),
        "ja"
    );
    assert_eq!(
        guess_language("这是一个测试。我们说中国话，他们来了。这个时候"),
        "zh-Hans"
    );
    assert_eq!(
        guess_language("這是一個測試。我們說中國話，他們來了。這個時候"),
        "zh-Hant"
    );
    assert_eq!(
        guess_language("대한민국은 민주공화국이다. 모든 권력은 국민으로부터"),
        "ko"
    );
    assert_eq!(
        guess_language(
            "It was the best of times, it was the worst of times, it was the age of wisdom, it was the age of foolishness, and the epoch of belief"
        ),
        "en"
    );
    assert_eq!(
        guess_language(
            "Longtemps, je me suis couché de bonne heure. Parfois, à peine ma bougie éteinte, mes yeux se fermaient si vite que je n'avais pas le temps de me dire : « Je m'endors. » Et, une demi-heure après, la pensée qu'il était temps de chercher le sommeil m'éveillait ; je voulais poser le volume que je croyais avoir dans les mains"
        ),
        "fr"
    );
    assert_eq!(guess_language("12345"), "");
    assert!(is_cjk_language("zh-Hant"));
    assert!(!is_cjk_language("en"));
}

#[cfg(feature = "markdown")]
#[test]
fn markdown() {
    let md = "---\ntitle: \"My Book\"\nauthor: Jane Doe\n---\n\n# Part One\n\nSome *text* with a [link](#later).\n\n## Section\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n# Part Two {#later}\n\nMore.\n";
    let b = parse_markdown(md, "x.md");
    assert_eq!(b.title, "My Book");
    assert_eq!(b.author, "Jane Doe");
    assert_eq!(b.language, "");
    assert_eq!(b.sections.len(), 2);
    assert!(b.sections[0].contains("<em>text</em>"));
    assert!(b.sections[0].contains("<table>"));
    let toc: Vec<_> = b
        .toc
        .iter()
        .map(|t| (t.0, t.1.as_str(), t.2, t.3.as_str()))
        .collect();
    assert_eq!(
        toc,
        [
            (1, "Part One", 0, "h1"),
            (2, "Section", 0, "h2"),
            (1, "Part Two", 1, "later")
        ]
    );
    let epub = fumi_epub::Epub::open(markdown_to_epub(md, "")).unwrap();
    assert_eq!(epub.package.toc.len(), 2);
    assert_eq!(epub.package.toc[0].children[0].label, "Section");
    assert_eq!(epub.package.metadata.language, "und");
}

const HTML: &str = r##"<?xml version="1.0" encoding="utf-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" lang="en">
<head>
<meta charset="utf-8"/>
<title>The Project Gutenberg eBook of A Christmas Carol, by Charles Dickens</title>
<link rel="stylesheet" href="css/style.css"/>
</head>
<body>
<section class="pg-boilerplate pgheader" id="pg-header"><h2>The Project Gutenberg eBook</h2><p>Licence.</p></section>
<div class="wrapper">
<h1>A CHRISTMAS CAROL</h1>
<p class="toc"><a href="#stave1">Stave I</a> <a href="book.html#stave2">Stave II</a></p>
<div class="chapter">
<h2><a id="stave1"></a>STAVE I.</h2>
<h3>MARLEY’S GHOST</h3>
<p>Marley was dead: to begin with. There is no doubt whatever about that. <img src="images/ill.jpg" alt=""/></p>
<p>Scrooge knew he was dead? Of course he did. <a href="#stave2">Next</a>.</p>
</div>
<div class="chapter">
<h2 id="stave2">STAVE II.</h2>
<p>When Scrooge awoke, it was so dark, that looking out of bed, he could scarcely distinguish.</p>
<br>
</div>
</div>
<section class="pg-boilerplate" id="pg-footer"><p>More licence.</p></section>
</body>
</html>
"##;

#[test]
fn html_book() {
    let epub = fumi_epub::Epub::open(html_to_epub(HTML, "book.html")).unwrap();
    let m = &epub.package.metadata;
    assert_eq!(m.title, "A Christmas Carol");
    assert_eq!(m.creators, ["Charles Dickens"]);
    assert_eq!(m.language, "en");
    assert_eq!(epub.package.spine.len(), 3);
    let read = |i| String::from_utf8(epub.read_spine(i).unwrap().into_owned()).unwrap();
    let (s0, s1, s2) = (read(0), read(1), read(2));
    assert!(!s0.contains("Licence"));
    assert!(!s2.contains("More licence"));
    // Wrappers re-opened and closed in every piece.
    assert!(s1.contains("<div class=\"wrapper\"><div class=\"chapter\">"));
    assert!(s1.contains("</div>\n</div></body>"));
    assert!(s0.contains("<link rel=\"stylesheet\" href=\"css/style.css\"/>"));
    // Links follow their targets into other sections.
    assert!(s0.contains("href=\"fumi-section-1.xhtml#stave1\""));
    assert!(s0.contains("href=\"fumi-section-2.xhtml#stave2\""));
    assert!(s1.contains("href=\"fumi-section-2.xhtml#stave2\""));
    let toc: Vec<_> = epub
        .package
        .toc
        .iter()
        .map(|t| (t.label.as_str(), t.children.len()))
        .collect();
    assert_eq!(toc, [("A CHRISTMAS CAROL", 2)]);
    assert_eq!(
        epub.package.toc[0].children[0].href,
        "fumi-section-1.xhtml#fumi-h2"
    );
    assert_eq!(
        epub.package.toc[0].children[0].children[0].label,
        "MARLEY’S GHOST"
    );
}

#[test]
fn html_zip() {
    let zip = fumi_core::zip::write_stored(&[
        ("1-h/book.html", HTML.as_bytes()),
        ("1-h/images/ill.jpg", b"JPEG".as_slice()),
        ("1-h/css/style.css", b"p{}".as_slice()),
    ])
    .unwrap();
    let (path, bytes) = html_zip_entry(&zip).unwrap();
    assert_eq!(path, "1-h/book.html");
    let epub = fumi_epub::Epub::open(html_zip_to_epub(
        &zip,
        &path,
        std::str::from_utf8(&bytes).unwrap(),
    ))
    .unwrap();
    assert_eq!(epub.package.spine.len(), 3);
    assert_eq!(epub.spine_item(0).unwrap().path, "1-h/fumi-section-0.xhtml");
    assert_eq!(&epub.read("1-h/images/ill.jpg").unwrap()[..], b"JPEG");
}

#[test]
fn charset_sniffing() {
    assert_eq!(
        html_charset(b"<html><head><meta charset=\"GB2312\">"),
        "gb2312"
    );
    assert_eq!(
        html_charset(b"<meta http-equiv=\"Content-Type\" content=\"text/html; charset=big5\">"),
        "big5"
    );
    assert_eq!(
        html_charset(b"<?xml version=\"1.0\" encoding=\"iso-8859-1\"?>"),
        "iso-8859-1"
    );
    assert_eq!(html_charset(b"<html>"), "");
}

#[test]
fn single_line_files_and_empty_input() {
    let b = parse_plain("", "");
    assert_eq!(b.sections.len(), 1);
    let epub = fumi_epub::Epub::open(plain_to_epub("Hello", "")).unwrap();
    assert_eq!(epub.package.spine.len(), 1);
    let _ = html_to_epub("<p>no body", "");
    let _ = html_to_epub("", "");
}

/// Project Gutenberg's 紅樓夢 (#24264): hard-wrapped, chapter lines without
/// blank lines around them, underlined by hyphens, titles on a later line.
#[test]
fn chinese_chapters_inside_wrapped_text() {
    let line = "此開卷第一回也．作者自云：因曾歷過一番夢幻之后，故將真事隱去，而借通靈之說，撰此";
    let mut text = String::from(
        "Title: 紅樓夢\nLanguage: Chinese\n\n*** START OF THE PROJECT GUTENBERG EBOOK 紅樓夢 ***\n\n\n\n",
    );
    text.push_str("第一回　甄士隱夢幻識通靈　賈雨村風塵怀閨秀\n");
    text.push_str("-----------------------------------------------------------------\n");
    for _ in 0..6 {
        text.push_str(line);
        text.push('\n');
    }
    text.push_str(
        "第四回\n\n-----------------------------------------------------------------\n\n\n\n",
    );
    text.push_str("　　　　　　　　　 薄命女偏逢薄命郎　葫蘆僧亂判葫蘆案\n\n");
    for _ in 0..4 {
        text.push_str(line);
        text.push('\n');
    }
    // Prose that merely starts with a chapter number stays prose.
    text.push_str(
        "\n第四回中既將薛家母子在榮府內寄居等事略已表明，此回則暫不能寫矣．如今且說林黛玉\n",
    );
    for _ in 0..3 {
        text.push_str(line);
        text.push('\n');
    }
    text.push_str("*** END OF THE PROJECT GUTENBERG EBOOK 紅樓夢 ***\n");
    let book = parse_plain(&text, "");
    let labels: Vec<&str> = book.toc.iter().map(|t| t.1.as_str()).collect();
    assert_eq!(
        labels,
        [
            "第一回　甄士隱夢幻識通靈　賈雨村風塵怀閨秀",
            "第四回　薄命女偏逢薄命郎　葫蘆僧亂判葫蘆案"
        ]
    );
    assert!(book.sections.concat().contains("<p>第四回中既將"));
}

/// 論語 (#23839): chapters named 學而第一, 為政第二…
#[test]
fn classical_chapter_names() {
    let text = "學而第一\n\n子曰：「學而時習之，不亦說乎？」\n\n為政第二\n\n子曰：「為政以德。」\n";
    let book = parse_plain(text, "lunyu.txt");
    let labels: Vec<&str> = book.toc.iter().map(|t| t.1.as_str()).collect();
    assert_eq!(labels, ["學而第一", "為政第二"]);
}

/// A contents list of two chapter lines is no two-line heading.
#[test]
fn contents_lines_are_not_one_heading() {
    let mut text =
        String::from("Chapitre I Monsieur Myriel\nChapitre II Monseigneur Bienvenu\n\n\n\n");
    let para = "Il y avait dans la ville un homme qui vivait seul depuis de longues années, et\n";
    text.push_str("Chapitre I\n\n");
    for _ in 0..5 {
        text.push_str(para);
    }
    let book = parse_plain(&text, "");
    assert!(
        book.toc.iter().all(|t| !t.1.contains("Chapitre II")),
        "{:?}",
        book.toc
    );
}

/// Japanese plain text (Gutenberg's 羅生門) reads vertically, right to left.
#[test]
fn japanese_text_is_vertical() {
    let text = "Title: 羅生門\nLanguage: Japanese\n\n*** START OF THE PROJECT GUTENBERG EBOOK 羅生門 ***\n\n羅生門\n\n　或日の暮方の事である。一人の下人が、羅生門の下で雨やみを待っていた。\n*** END OF THE PROJECT GUTENBERG EBOOK 羅生門 ***\n";
    let epub = fumi_epub::Epub::open(plain_to_epub(text, "")).unwrap();
    assert_eq!(
        epub.package.page_progression,
        Some(fumi_core::PageProgression::Rtl)
    );
    let s0 = String::from_utf8(epub.read_spine(0).unwrap().into_owned()).unwrap();
    assert!(s0.contains("writing-mode:vertical-rl"));
}

/// Chinese plain text reads vertically, right to left; Korean does not.
#[test]
fn chinese_text_is_vertical() {
    let zh = "第一回　甄士隱夢幻識通靈\n\n　　此開卷第一回也。作者自云：因曾歷過一番夢幻之後，故將真事隱去。\n\n第二回　賈夫人仙逝揚州城\n\n　　卻說封肅因聽見公差傳喚，忙出來陪笑啟問。\n";
    let epub = fumi_epub::Epub::open(plain_to_epub(zh, "")).unwrap();
    assert!(
        epub.package.metadata.language.starts_with("zh"),
        "{}",
        epub.package.metadata.language
    );
    assert_eq!(
        epub.package.page_progression,
        Some(fumi_core::PageProgression::Rtl)
    );
    let s0 = String::from_utf8(epub.read_spine(0).unwrap().into_owned()).unwrap();
    assert!(s0.contains("writing-mode:vertical-rl"));

    let ko = "제1장\n\n옛날 옛적에 한 마을에 착한 농부가 살았습니다. 그는 매일 밭을 갈았습니다.\n";
    let epub = fumi_epub::Epub::open(plain_to_epub(ko, "")).unwrap();
    assert_ne!(
        epub.package.page_progression,
        Some(fumi_core::PageProgression::Rtl)
    );
    let s0 = String::from_utf8(epub.read_spine(0).unwrap().into_owned()).unwrap();
    assert!(!s0.contains("vertical-rl"));
}

/// A Wikibooks page saved from the browser: the article alone, its title
/// without the site's name, MathML shown, links and images absolute.
#[test]
fn mediawiki_page() {
    let page = r##"<!DOCTYPE html><html lang="en"><head><meta charset="UTF-8"><title>LaTeX/Mathematics - Wikibooks, open books for an open world</title>
<script>var x = 1;</script><link rel="stylesheet" href="/w/load.php?modules=site"><link rel="canonical" href="https://en.wikibooks.org/wiki/LaTeX/Mathematics"><meta name="generator" content="MediaWiki 1.48"></head>
<body class="mediawiki"><a class="mw-jump-link" href="#content">Jump to content</a><nav>Main menu Navigation Random book</nav>
<h1 id="firstHeading" class="firstHeading"><span class="mw-page-title-main">LaTeX/Mathematics</span></h1>
<div id="mw-content-text"><div class="mw-content-ltr mw-parser-output" lang="en">
<p>Intro text that is long enough to stand on its own as the first chapter of the page here.</p>
<div class="mw-heading mw-heading2"><h2 id="Symbols">Symbols</h2><span class="mw-editsection">[edit]</span></div>
<p>A sum: <span class="mwe-math-mathml-a11y" style="display: none;"><math><mi>x</mi></math></span><mjx-container>SVG</mjx-container> and <a href="/wiki/LaTeX/Fractions">fractions</a>.</p>
<p><img src="//upload.wikimedia.org/a.png" loading="lazy"></p>
<table class="navbox"><tr><td>Book navigation</td></tr></table>
<div class="mw-heading mw-heading2"><h2 id="Greek">Greek letters</h2></div><p>Alpha, beta and gamma are written with a backslash before their names.</p>
</div></div><div class="printfooter">Retrieved from</div><div id="catlinks" class="catlinks">Categories</div><footer>Privacy policy</footer></body></html>"##;
    let epub = fumi_epub::Epub::open(html_to_epub(page, "LaTeX.html")).unwrap();
    assert_eq!(epub.package.metadata.title, "LaTeX/Mathematics");
    let all: String = (0..epub.package.spine.len())
        .map(|i| String::from_utf8(epub.read_spine(i).unwrap().into_owned()).unwrap())
        .collect();
    for gone in [
        "Jump to content",
        "Main menu",
        "[edit]",
        "Book navigation",
        "Retrieved from",
        "Categories",
        "Privacy policy",
        "<script",
        "load.php",
        "mjx-container",
    ] {
        assert!(!all.contains(gone), "{gone}");
    }
    assert!(all.contains("<span class=\"mwe-math-mathml-a11y\"><math>"));
    assert!(all.contains("href=\"https://en.wikibooks.org/wiki/LaTeX/Fractions\""));
    assert!(all.contains("src=\"https://upload.wikimedia.org/a.png\""));
    let labels: Vec<&str> = epub.package.toc[0]
        .children
        .iter()
        .map(|t| t.label.as_str())
        .collect();
    assert_eq!(epub.package.toc[0].label, "LaTeX/Mathematics");
    assert_eq!(labels, ["Symbols", "Greek letters"]);
    assert!(epub.package.spine.len() >= 3);
}

#[test]
fn mhtml_parts_are_repacked_and_relinked() {
    let mht = b"MIME-Version: 1.0\r\nContent-Type: multipart/related;\r\n boundary=\"b\"\r\n\r\n--b\r\nContent-Type: text/html; charset=\"gbk\"\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\n<img src=3D\"http://a/x.png\"><img src=3D'cid:y@z'>ab=\r\ncd\r\n--b\r\nContent-Type: image/png\r\nContent-Transfer-Encoding: base64\r\nContent-Location: http://a/x.png\r\n\r\naGVsbG8=\r\n--b\r\nContent-Type: image/gif\r\nContent-ID: <y@z>\r\n\r\nGIF\r\n--b--\r\n";
    assert!(crate::is_mhtml(mht));
    let zip = crate::mhtml_to_zip(mht).unwrap();
    let zip = fumi_core::zip::ZipArchive::new(&zip[..]).unwrap();
    assert_eq!(
        zip.read_to_string("index.html").unwrap(),
        "<meta charset=\"gbk\"><img src=\"res/1.png\"><img src='res/2.gif'>abcd"
    );
    assert_eq!(&*zip.read("res/1.png").unwrap(), b"hello");
    assert_eq!(&*zip.read("res/2.gif").unwrap(), b"GIF");
    assert!(crate::mhtml_to_zip(b"MIME-Version: 1.0\r\n\r\nplain").is_none());
    for end in 0..mht.len() {
        let _ = crate::mhtml_to_zip(&mht[..end]);
    }
}
