//! Plain text (Project Gutenberg texts, Chinese `.txt` novels and the like)
//! to EPUB.

use crate::epub::{DOCUMENT_TAIL, Package, Section, document_head};
use crate::lang::{guess_language, is_cjk_language};
use crate::{escape, stem};
use fumi_core::gutenberg::{header_fields, split as gutenberg};
use fumi_core::heading::{heading_level, is_standalone_heading, width};

/// Sections longer than this (in bytes of text) are split at a paragraph
/// boundary even without a heading, to keep page layout fast.
const MAX_SECTION: usize = 96 * 1024;

const CSS_WESTERN: &str = "body{margin:0 1em}p{margin:0;text-indent:1.5em;text-align:justify;hyphens:auto;-webkit-hyphens:auto}h1,h2{text-align:center;margin:2em 0 1em;hyphens:manual}h1+p,h2+p,hr+p,.verse+p{text-indent:0}p.verse{text-indent:0;margin:1em 0 1em 2em;white-space:pre-wrap;text-align:start}hr{border:0;text-align:center;margin:1em 0}hr::after{content:'*\\2003*\\2003*'}";
const CSS_JAPANESE: &str = "html{writing-mode:vertical-rl;-epub-writing-mode:vertical-rl;-webkit-writing-mode:vertical-rl}body{margin:1em 0}p{margin:0;text-indent:1em;text-align:justify}h1,h2{margin:0 1em 0 2em}p.verse{text-indent:0;margin:0 1em;white-space:pre-wrap}hr{border:0;margin:0 1em}hr::after{content:'\\FF0A\\3000\\FF0A\\3000\\FF0A'}";
const CSS_CHINESE: &str = "html{writing-mode:vertical-rl;-epub-writing-mode:vertical-rl;-webkit-writing-mode:vertical-rl}body{margin:1em 0}p{margin:0;text-indent:2em;text-align:justify}h1,h2{margin:0 1em 0 2em}p.verse{text-indent:0;margin:0 1em;white-space:pre-wrap}hr{border:0;margin:0 1em}hr::after{content:'\\FF0A\\3000\\FF0A\\3000\\FF0A'}";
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

fn is_indented(line: &str) -> bool {
    line.starts_with('\u{3000}') || line.starts_with("  ") || line.starts_with('\t')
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
    // A CJK chapter line inside wrapped text without blank lines around it
    // ("…之\n第四回\n----\n…"): set it apart, unless its neighbours are
    // headings too (a contents list). A rule of hyphens right after a
    // chapter line only underlines it.
    let lines: Vec<&str> = if wrapped && cjk {
        let is_head = |k: usize| lines.get(k).is_some_and(|l| heading_level(l).is_some());
        let is_rule = |l: &str| {
            let t = l.trim();
            t.chars().count() >= 5
                && t.chars()
                    .all(|c| matches!(c, '-' | '—' | '=' | '_' | '－' | '＝'))
        };
        let mut out: Vec<&str> = Vec::with_capacity(lines.len() + 16);
        let mut after_heading = false;
        for (k, l) in lines.iter().enumerate() {
            if after_heading && is_rule(l) {
                out.push("");
                continue;
            }
            if !l.trim().is_empty() {
                after_heading = false;
            }
            let apart = is_standalone_heading(l) && !is_head(k.wrapping_sub(1)) && !is_head(k + 1);
            if apart {
                if out.last().is_some_and(|p| !p.trim().is_empty()) {
                    out.push("");
                }
                out.push(l);
                out.push("");
                after_heading = true;
            } else {
                out.push(l);
            }
        }
        out
    } else {
        lines
    };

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
            // Two chapter lines in a row are a contents list, not a heading.
            let short = run.len() <= 2
                && run.iter().all(|l| width(l.trim()) <= 70)
                && !(run.len() == 2 && heading_level(run[1]).is_some());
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
    if cjk {
        merge_chapter_titles(&mut out);
    }
    out
}

/// A bare chapter number (`第四回`) followed by a short line of its own is
/// that chapter's title: one heading of two lines.
fn merge_chapter_titles(blocks: &mut Vec<Block>) {
    // Rebuilt rather than removed from in place, which would be quadratic.
    let mut rest = std::mem::take(blocks).into_iter().peekable();
    while let Some(mut block) = rest.next() {
        if let Block::Heading { lines, .. } = &mut block
            && lines.len() == 1
            && lines[0].starts_with('第')
            && width(&lines[0]) <= 12
            && let Some(title) = rest.peek().and_then(chapter_title)
        {
            lines.push(title);
            rest.next();
        }
        blocks.push(block);
    }
}

/// The text of a block that can be the title of a bare chapter number.
fn chapter_title(block: &Block) -> Option<String> {
    let t = match block {
        Block::Para(p) => p,
        Block::Heading { lines, .. } if lines.len() == 1 => &lines[0],
        _ => return None,
    };
    (heading_level(t).is_none()
        && width(t) <= 50
        && !t.contains(['。', '．', '，', '、', '「', '“', '.', ',']))
    .then(|| t.trim().trim_start_matches('\u{3000}').to_owned())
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
        // Japanese and Chinese read vertically, right to left, as Aozora
        // Bunko texts and printed Chinese novels do. Korean stays horizontal.
        let japanese = self.language == "ja" || self.language.starts_with("ja-");
        let chinese = is_cjk_language(&self.language)
            && !japanese
            && !self.language.to_ascii_lowercase().starts_with("ko");
        let vertical = japanese || chinese;
        let css = if japanese {
            CSS_JAPANESE
        } else if chinese {
            CSS_CHINESE
        } else if is_cjk_language(&self.language) {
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
            page_progression: if vertical {
                "rtl".into()
            } else {
                String::new()
            },
        }
    }
}

/// Converts a plain-text book to an EPUB 3. `name` (a file name or URL, may
/// be empty) is a fallback for the title.
#[must_use]
pub fn plain_to_epub(text: &str, name: &str) -> Vec<u8> {
    parse_plain(text, name).to_package().to_epub()
}
