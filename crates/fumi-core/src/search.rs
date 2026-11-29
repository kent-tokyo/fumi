//! Full-text search over plain text, with a folding that makes searches
//! forgiving: case-insensitive, and full-width ASCII (ＡＢＣ１２３) matches
//! half-width.
//!
//! Matches are reported as the n-th (non-overlapping) occurrence within a
//! text, so a front end holding the same text (for example a DOM with the
//! same characters) can find the match itself by counting with [`fold`].

/// Folds one character for matching. The mapping is one character to one
/// character, so positions in folded and original text correspond.
pub fn fold(c: char) -> char {
    let c = match c {
        '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
        '\u{3000}' => ' ',
        _ => c,
    };
    let mut lower = c.to_lowercase();
    match (lower.next(), lower.next()) {
        (Some(l), None) => l,
        _ => c,
    }
}

/// One search hit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// Index of the occurrence within its text (0 for the first).
    pub occurrence: usize,
    /// Up to `context` characters before the match.
    pub before: String,
    /// The matched text, as written.
    pub matched: String,
    /// Up to `context` characters after the match.
    pub after: String,
}

/// Finds non-overlapping occurrences of `query` in `text`, at most `limit`.
/// Whitespace in excerpts is collapsed to single spaces and trimmed at
/// their outer ends.
pub fn find(text: &str, query: &str, context: usize, limit: usize) -> Vec<Hit> {
    let needle: Vec<char> = query.trim().chars().map(fold).collect();
    if needle.is_empty() || limit == 0 {
        return Vec::new();
    }
    let chars: Vec<char> = text.chars().collect();
    let folded: Vec<char> = chars.iter().map(|&c| fold(c)).collect();
    let mut hits = Vec::new();
    let mut i = 0;
    while i + needle.len() <= folded.len() {
        if folded[i] == needle[0] && folded[i..i + needle.len()] == needle[..] {
            let end = i + needle.len();
            let excerpt = |s: &[char]| -> String {
                let mut out = String::new();
                let mut space = false;
                for &c in s {
                    if c.is_whitespace() {
                        space = true;
                    } else {
                        if space {
                            out.push(' ');
                        }
                        space = false;
                        out.push(c);
                    }
                }
                if space {
                    out.push(' ');
                }
                out
            };
            hits.push(Hit {
                occurrence: hits.len(),
                before: excerpt(&chars[i.saturating_sub(context)..i])
                    .trim_start()
                    .to_owned(),
                matched: chars[i..end].iter().collect(),
                after: excerpt(&chars[end..(end + context).min(chars.len())])
                    .trim_end()
                    .to_owned(),
            });
            if hits.len() == limit {
                break;
            }
            i = end;
        } else {
            i += 1;
        }
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folding() {
        assert_eq!(fold('Ａ'), 'a');
        assert_eq!(fold('１'), '1');
        assert_eq!(fold('É'), 'é');
        assert_eq!(fold('猫'), '猫');
        assert_eq!(fold('\u{3000}'), ' ');
    }

    #[test]
    fn finds_occurrences_with_context() {
        let hits = find("吾輩は猫である。名前はまだ無い。猫は猫。", "猫", 3, 10);
        assert_eq!(hits.len(), 3);
        assert_eq!(
            (hits[0].before.as_str(), hits[0].after.as_str()),
            ("吾輩は", "である")
        );
        assert_eq!(hits[2].occurrence, 2);
        assert_eq!(find("The CAT and the cat", "ｃａｔ", 4, 10).len(), 2);
        assert_eq!(find("aaaa", "aa", 0, 10).len(), 2, "non-overlapping");
        assert_eq!(find("abc", "", 3, 10).len(), 0);
        assert_eq!(find("x y\n\n  z x", "x", 5, 1).len(), 1);
        assert_eq!(find("x y\n\n  z", "y", 5, 9)[0].after, " z");
    }
}
