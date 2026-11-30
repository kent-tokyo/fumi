//! Plain text (Project Gutenberg texts, Chinese `.txt` novels and the like)
//! to EPUB.

use crate::epub::{DOCUMENT_TAIL, Package, Section, document_head};
use crate::lang::{guess_language, is_cjk_language};
use crate::{escape, stem};

/// Sections longer than this (in bytes of text) are split at a paragraph
/// boundary even without a heading, to keep page layout fast.
const MAX_SECTION: usize = 96 * 1024;

const CSS_WESTERN: &str = "body{margin:0 1em}p{margin:0;text-indent:1.5em;text-align:justify;hyphens:auto;-webkit-hyphens:auto}h1,h2{text-align:center;margin:2em 0 1em;hyphens:manual}h1+p,h2+p,hr+p,.verse+p{text-indent:0}p.verse{text-indent:0;margin:1em 0 1em 2em;white-space:pre-wrap;text-align:start}hr{border:0;text-align:center;margin:1em 0}hr::after{content:'*\\2003*\\2003*'}";
const CSS_CJK: &str = "body{margin:0 1em}p{margin:0;text-indent:2em;text-align:justify}h1,h2{text-align:center;margin:1.5em 0 1em}p.verse{text-indent:0;margin:1em 0 1em 2em;white-space:pre-wrap}hr{border:0;text-align:center;margin:1em 0}hr::after{content:'\\FF0A\\3000\\FF0A\\3000\\FF0A'}";

/// A block of the body.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Block {
    Para(String),
    Verse(Vec<String>),
    Heading { level: u8, lines: Vec<String> },
    Break,
}

/// A plain-text book: metadata and blocks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlainBook {
    /// Title (from a Project Gutenberg header, else the file name or the
    /// first line).
    pub title: String,
    /// Author.
    pub author: String,
    /// BCP 47 language tag.
    pub language: String,
    /// Chapters: each an XHTML body fragment.
    pub sections: Vec<String>,
    /// `(level, label, section index, id)` for each heading.
    pub toc: Vec<(u8, String, usize, String)>,
}

/// Language names used in Project Gutenberg headers.
fn language_code(name: &str) -> Option<&'static str> {
    let name = name
        .split([',', ';', '('])
        .next()?
        .trim()
        .to_ascii_lowercase();
    Some(match name.as_str() {
        "english" => "en",
        "chinese" => "zh",
        "japanese" => "ja",
        "korean" => "ko",
        "french" => "fr",
        "german" => "de",
        "spanish" => "es",
        "italian" => "it",
        "portuguese" => "pt",
        "dutch" => "nl",
        "russian" => "ru",
        "latin" => "la",
        "finnish" => "fi",
        "swedish" => "sv",
        "danish" => "da",
        "norwegian" => "no",
        "greek" => "el",
        "polish" => "pl",
        "hungarian" => "hu",
        "czech" => "cs",
        "esperanto" => "eo",
        "tagalog" => "tl",
        "catalan" => "ca",
        "welsh" => "cy",
        "hebrew" => "he",
        "arabic" => "ar",
        "sanskrit" => "sa",
        _ => return None,
    })
}

/// The licence header and footer of a Project Gutenberg text: the body
/// between the `*** START OF …` and `*** END OF …` lines, and the header.
fn gutenberg(text: &str) -> Option<(&str, &str)> {
    let marker = |line: &str, word: &str| {
        let l = line.trim_start_matches('*').trim_start();
        let upper: String = l.chars().take(40).collect::<String>().to_ascii_uppercase();
        line.starts_with("***")
            && (upper.starts_with(&format!("{word} OF THE PROJECT GUTENBERG"))
                || upper.starts_with(&format!("{word} OF THIS PROJECT GUTENBERG")))
    };
    let mut start = None;
    let mut end = text.len();
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let next = at + line.len();
        if start.is_none() && marker(line, "START") {
            start = Some((at, next));
        } else if start.is_some() && marker(line, "END") {
            end = at;
            break;
        }
        at = next;
    }
    let (header_end, body_start) = start?;
    Some((&text[..header_end], &text[body_start..end]))
}

/// `Title:`, `Author:` and `Language:` fields of a Project Gutenberg header.
fn header_fields(header: &str) -> (String, String, String) {
    let (mut title, mut author, mut lang) = (String::new(), String::new(), String::new());
    let mut last: Option<&mut String> = None;
    for line in header.lines() {
        if let Some((key, value)) = line.split_once(':') {
            let value = value.trim();
            match key.trim() {
                "Title" => {
                    title = value.to_owned();
                    last = Some(&mut title);
                    continue;
                }
                "Author" => {
                    author = value.to_owned();
                    last = Some(&mut author);
                    continue;
                }
                "Language" => {
                    if let Some(code) = language_code(value) {
                        code.clone_into(&mut lang);
                    }
                    last = None;
                    continue;
                }
                _ => {}
            }
        }
        // Continuation lines of a long title are indented.
        match last.as_deref_mut() {
            Some(field) if line.starts_with(' ') && !line.trim().is_empty() => {
                field.push(' ');
                field.push_str(line.trim());
            }
            _ => last = None,
        }
    }
    (title, author, lang)
}

/// Display width: CJK characters count as two columns.
fn width(s: &str) -> usize {
    s.chars()
        .map(|c| match c {
            '\u{1100}'..='\u{115F}'
            | '\u{2E80}'..='\u{A4CF}'
            | '\u{AC00}'..='\u{D7A3}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{FE30}'..='\u{FE4F}'
            | '\u{FF00}'..='\u{FF60}'
            | '\u{FFE0}'..='\u{FFE6}'
            | '\u{20000}'..='\u{3FFFD}' => 2,
            _ => 1,
        })
        .sum()
}

fn is_indented(line: &str) -> bool {
    line.starts_with('\u{3000}') || line.starts_with("  ") || line.starts_with('\t')
}

const CJK_NUMERALS: &str = "〇一二三四五六七八九十百千万萬零两兩壹贰貳叁參肆伍陆陸柒捌玖拾佰仟廿卅0123456789０１２３４５６７８９";

/// Heading level of a line that looks like a chapter heading, if it does.
fn heading_level(line: &str) -> Option<u8> {
    let t = line.trim().trim_start_matches('\u{3000}');
    if t.is_empty() || width(t) > 70 {
        return None;
    }
    // 第十二回, 第三章, 第一卷, 卷一, 第2节…
    let mut chars = t.chars();
    let first = chars.next()?;
    if first == '第' || first == '卷' || first == '巻' {
        let rest: String = chars.collect();
        let numeral_len = rest
            .chars()
            .take_while(|c| CJK_NUMERALS.contains(*c) || c.is_ascii_digit())
            .count();
        if numeral_len > 0 && numeral_len <= 8 {
            if first != '第' {
                return Some(1);
            }
            let unit = rest.chars().nth(numeral_len)?;
            return match unit {
                '卷' | '巻' | '部' | '篇' | '冊' | '册' | '集' => Some(1),
                '回' | '章' | '节' | '節' | '话' | '話' | '幕' | '折' | '出' | '则' | '則' => {
                    Some(2)
                }
                _ => None,
            };
        }
        return None;
    }
    if matches!(
        t,
        "序" | "序言"
            | "序章"
            | "自序"
            | "前言"
            | "楔子"
            | "引子"
            | "尾声"
            | "尾聲"
            | "后记"
            | "後記"
            | "跋"
            | "终章"
            | "終章"
    ) {
        return Some(2);
    }
    // CHAPTER IV, Chapter 12., BOOK ONE, PART II: THE…, STAVE I, LETTER 3
    let mut words = t.split_whitespace();
    let word = words
        .next()?
        .trim_end_matches(['.', ':'])
        .to_ascii_lowercase();
    let level = match word.as_str() {
        "book" | "part" | "volume" | "livre" | "buch" | "libro" | "tome" => 1,
        "chapter" | "chap" | "stave" | "letter" | "canto" | "act" | "chapitre" | "kapitel"
        | "capítulo" | "capitulo" | "capitolo" | "hoofdstuk" | "глава" => 2,
        "prologue" | "epilogue" | "preface" | "introduction" | "foreword" | "afterword"
        | "conclusion" | "appendix" | "postscript" | "prelude" | "interlude" => {
            // Only when the line is just that word, maybe with a title.
            return (t.len() <= 60 && !t.ends_with([',', ';'])).then_some(2);
        }
        _ => return None,
    };
    let number = words.next()?;
    let number = number.trim_end_matches(['.', ':', ',', '—', '-']);
    let is_roman = !number.is_empty()
        && number.chars().all(|c| {
            matches!(
                c.to_ascii_uppercase(),
                'I' | 'V' | 'X' | 'L' | 'C' | 'D' | 'M'
            )
        });
    let is_digit = !number.is_empty() && number.chars().all(|c| c.is_ascii_digit());
    let is_word = matches!(
        number.to_ascii_lowercase().as_str(),
        "one"
            | "two"
            | "three"
            | "four"
            | "five"
            | "six"
            | "seven"
            | "eight"
            | "nine"
            | "ten"
            | "eleven"
            | "twelve"
            | "the"
            | "first"
            | "second"
            | "third"
            | "fourth"
            | "fifth"
            | "last"
    );
    (is_roman || is_digit || is_word).then_some(level)
}

/// Writes inline text: `_italics_` become `<i>`.
fn inline(out: &mut String, text: &str) {
    let underscores = text.matches('_').count();
    if underscores < 2 || underscores % 2 == 1 {
        escape(out, text);
        return;
    }
    let mut open = false;
    for (i, part) in text.split('_').enumerate() {
        if i > 0 {
            out.push_str(if open { "</i>" } else { "<i>" });
            open = !open;
        }
        escape(out, part);
    }
    if open {
        out.push_str("</i>");
    }
}

/// Splits the body into blocks.
#[allow(clippy::too_many_lines)]
fn blocks(body: &str, cjk: bool) -> Vec<Block> {
    let lines: Vec<&str> = body.lines().map(|l| l.trim_end()).collect();
    // How the text is laid out: hard-wrapped at a fixed width (most
    // Project Gutenberg texts), or one paragraph per line.
    let mut widths: Vec<usize> = lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| width(l))
        .collect();
    widths.sort_unstable();
    let wrap = widths
        .get(widths.len().saturating_mul(95) / 100)
        .copied()
        .unwrap_or(0);
    let full = widths.iter().filter(|&&w| w * 10 >= wrap * 8).count();
    let wrapped = (20..=110).contains(&wrap) && full * 10 >= widths.len() * 3;

    // Blank lines before each run of text.
    let mut out = Vec::new();
    let mut i = 0;
    let mut blank_before = 0usize;
    while i < lines.len() {
        if lines[i].trim().is_empty() {
            blank_before += 1;
            i += 1;
            continue;
        }
        // A blank-line-delimited run.
        let start = i;
        while i < lines.len() && !lines[i].trim().is_empty() {
            i += 1;
        }
        let run = &lines[start..i];
        let gap = blank_before;
        blank_before = 0;

        // Scene breaks: "* * *", "*****", "———".
        if run.len() == 1 {
            let t = run[0].trim();
            let marks = t.chars().filter(|c| !c.is_whitespace()).collect::<String>();
            if marks.len() >= 3
                && marks
                    .chars()
                    .all(|c| matches!(c, '*' | '＊' | '-' | '—' | '~' | '#' | '§' | '·'))
                || matches!(t, "* * *" | "*   *   *")
            {
                out.push(Block::Break);
                continue;
            }
        }
        // Headings: a short line that reads like one, possibly with its title
        // on the next line ("CHAPTER I.\nDown the Rabbit-Hole").
        if let Some(level) = heading_level(run[0]) {
            let short = run.len() <= 2 && run.iter().all(|l| width(l.trim()) <= 70);
            if short {
                out.push(Block::Heading {
                    level,
                    lines: run.iter().map(|l| l.trim().to_owned()).collect(),
                });
                continue;
            }
            if !wrapped {
                // One paragraph per line: the heading line alone.
                out.push(Block::Heading {
                    level,
                    lines: vec![run[0].trim().to_owned()],
                });
                push_lines(&mut out, &run[1..], cjk, wrapped, wrap);
                continue;
            }
        }
        // A short, separate line after a wide gap in a wrapped text is a
        // heading too (Gutenberg puts four blank lines before chapters).
        if wrapped && gap >= 3 && run.len() <= 2 && run.iter().all(|l| width(l.trim()) * 2 <= wrap)
        {
            let t = run[0].trim();
            let looks_title = !t.ends_with([',', ';']) && t.chars().any(char::is_alphanumeric);
            if looks_title && out.len() > 1 {
                out.push(Block::Heading {
                    level: 2,
                    lines: run.iter().map(|l| l.trim().to_owned()).collect(),
                });
                continue;
            }
        }
        push_lines(&mut out, run, cjk, wrapped, wrap);
    }
    out
}

/// Turns a run of non-blank lines into paragraphs or verse.
fn push_lines(out: &mut Vec<Block>, run: &[&str], cjk: bool, wrapped: bool, wrap: usize) {
    if run.is_empty() {
        return;
    }
    if !wrapped {
        // One paragraph per line; a single line may still be a heading.
        for l in run {
            if let Some(level) = heading_level(l) {
                out.push(Block::Heading {
                    level,
                    lines: vec![l.trim().to_owned()],
                });
            } else {
                out.push(Block::Para(
                    l.trim().trim_start_matches('\u{3000}').to_owned(),
                ));
            }
        }
        return;
    }
    // Verse: several lines, none of them reaching the wrap width.
    if run.len() >= 2 && run.iter().all(|l| width(l) * 4 < wrap * 3) {
        let indent = run
            .iter()
            .map(|l| l.len() - l.trim_start_matches(' ').len())
            .min()
            .unwrap_or(0);
        out.push(Block::Verse(
            run.iter()
                .map(|l| l.get(indent..).unwrap_or(l).to_owned())
                .collect(),
        ));
        return;
    }
    // Join wrapped lines; a short line followed by an indented one ends a
    // paragraph (texts that indent paragraphs instead of separating them).
    let mut para = String::new();
    let mut prev_width = 0usize;
    for l in run {
        let indented = is_indented(l);
        let t = l.trim().trim_start_matches('\u{3000}');
        if !para.is_empty() && indented && prev_width * 10 < wrap * 9 {
            out.push(Block::Para(std::mem::take(&mut para)));
        }
        if !para.is_empty() {
            let last = para.chars().last().unwrap_or(' ');
            let first = t.chars().next().unwrap_or(' ');
            let cjk_join = cjk && (width(&last.to_string()) == 2 || width(&first.to_string()) == 2);
            if !cjk_join {
                para.push(' ');
            }
        }
        para.push_str(t);
        prev_width = width(l);
    }
    if !para.is_empty() {
        out.push(Block::Para(para));
    }
}

/// Parses a plain-text book. `name` (a file name or URL, may be empty) is a
/// fallback for the title.
#[must_use]
pub fn parse_plain(text: &str, name: &str) -> PlainBook {
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let normalized;
    let text = if text.contains('\r') {
        normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        normalized.as_str()
    } else {
        text
    };
    let (mut title, mut author, mut language, body) = match gutenberg(text) {
        Some((header, body)) => {
            let (t, a, l) = header_fields(header);
            (t, a, l, body)
        }
        None => (String::new(), String::new(), String::new(), text),
    };
    let guessed = guess_language(body);
    // "Chinese" in a header does not say which script.
    if language.is_empty() || (language == "zh" && guessed.starts_with("zh-")) {
        guessed.clone_into(&mut language);
    }
    let cjk = is_cjk_language(&language);
    let blocks = blocks(body, cjk);
    if title.is_empty() {
        title = stem(name);
    }
    if title.is_empty() {
        title = body
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .map(|l| l.chars().take(60).collect())
            .unwrap_or_default();
    }
    // Some texts put "作者：…" near the top.
    if author.is_empty() {
        for l in body.lines().take(20) {
            let l = l.trim();
            for p in ["作者：", "作者:", "著者：", "By ", "by "] {
                if let Some(a) = l.strip_prefix(p)
                    && !a.is_empty()
                    && a.chars().count() <= 40
                {
                    author = a.trim().to_owned();
                }
            }
            if !author.is_empty() {
                break;
            }
        }
    }

    let mut book = PlainBook {
        title,
        author,
        language,
        ..PlainBook::default()
    };
    let mut cur = String::new();
    let mut heading_no = 0usize;
    for b in blocks {
        if let Block::Heading { level, lines } = &b {
            if !cur.trim().is_empty() {
                book.sections.push(std::mem::take(&mut cur));
            }
            heading_no += 1;
            let id = format!("h{heading_no}");
            let tag = if *level == 1 { "h1" } else { "h2" };
            cur.push_str(&format!("<{tag} id=\"{id}\">"));
            for (i, l) in lines.iter().enumerate() {
                if i > 0 {
                    cur.push_str("<br/>");
                }
                inline(&mut cur, l);
            }
            cur.push_str(&format!("</{tag}>\n"));
            let label = lines
                .join(if cjk { "\u{3000}" } else { " " })
                .replace('_', "");
            book.toc.push((*level, label, book.sections.len(), id));
            continue;
        }
        if cur.len() > MAX_SECTION {
            book.sections.push(std::mem::take(&mut cur));
        }
        match b {
            Block::Para(p) => {
                cur.push_str("<p>");
                inline(&mut cur, &p);
                cur.push_str("</p>\n");
            }
            Block::Verse(lines) => {
                cur.push_str("<p class=\"verse\">");
                for (i, l) in lines.iter().enumerate() {
                    if i > 0 {
                        cur.push('\n');
                    }
                    inline(&mut cur, l);
                }
                cur.push_str("</p>\n");
            }
            Block::Break => cur.push_str("<hr/>\n"),
            Block::Heading { .. } => {}
        }
    }
    if !cur.trim().is_empty() || book.sections.is_empty() {
        book.sections.push(cur);
    }
    book
}

impl PlainBook {
    /// The book as an EPUB package.
    #[must_use]
    pub fn to_package(&self) -> Package {
        let css = if is_cjk_language(&self.language) {
            CSS_CJK
        } else {
            CSS_WESTERN
        };
        let path = |i: usize| format!("fumi-section-{i}.xhtml");
        let sections = self
            .sections
            .iter()
            .enumerate()
            .map(|(i, body)| {
                let mut content = document_head(&self.title, &self.language, css);
                content.push_str(body);
                content.push_str(DOCUMENT_TAIL);
                Section {
                    path: path(i),
                    content,
                }
            })
            .collect();
        let flat: Vec<(u8, String, String)> = self
            .toc
            .iter()
            .map(|(level, label, s, id)| (*level, label.clone(), format!("{}#{id}", path(*s))))
            .collect();
        Package {
            title: self.title.clone(),
            authors: if self.author.is_empty() {
                Vec::new()
            } else {
                vec![self.author.clone()]
            },
            language: if self.language.is_empty() {
                "und".into()
            } else {
                self.language.clone()
            },
            sections,
            toc: Package::toc_tree(&flat),
            resources: Vec::new(),
            page_progression: String::new(),
        }
    }
}

/// Converts a plain-text book to an EPUB 3. `name` (a file name or URL, may
/// be empty) is a fallback for the title.
#[must_use]
pub fn plain_to_epub(text: &str, name: &str) -> Vec<u8> {
    parse_plain(text, name).to_package().to_epub()
}
