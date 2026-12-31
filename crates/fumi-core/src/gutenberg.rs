//! Project Gutenberg plain texts: the licence header and footer around
//! the book, and the `Title:` / `Author:` / `Language:` fields.

/// Language names used in Project Gutenberg headers.
pub fn language_code(name: &str) -> Option<&'static str> {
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
pub fn split(text: &str) -> Option<(&str, &str)> {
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
pub fn header_fields(header: &str) -> (String, String, String) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_and_long_fields() {
        for (name, code) in [
            ("english", "en"),
            ("chinese", "zh"),
            ("japanese", "ja"),
            ("korean", "ko"),
            ("french", "fr"),
            ("german", "de"),
            ("spanish", "es"),
            ("italian", "it"),
            ("portuguese", "pt"),
            ("dutch", "nl"),
            ("russian", "ru"),
            ("latin", "la"),
            ("finnish", "fi"),
            ("swedish", "sv"),
            ("danish", "da"),
            ("norwegian", "no"),
            ("greek", "el"),
            ("polish", "pl"),
            ("hungarian", "hu"),
            ("czech", "cs"),
            ("esperanto", "eo"),
            ("tagalog", "tl"),
            ("catalan", "ca"),
            ("welsh", "cy"),
            ("hebrew", "he"),
            ("arabic", "ar"),
            ("sanskrit", "sa"),
        ] {
            assert_eq!(language_code(name), Some(code));
        }
        assert_eq!(language_code("Chinese; English"), Some("zh"));
        assert_eq!(language_code("Klingon"), None);
        let (title, author, lang) =
            header_fields("Title: A very\n    long one\nAuthor: B\n    C\nLanguage: Korean\n");
        assert_eq!(
            (title.as_str(), author.as_str(), lang.as_str()),
            ("A very long one", "B C", "ko")
        );
    }
}
