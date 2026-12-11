//! Chapter headings in plain text ("CHAPTER IV", "第十二回", "學而第一").

/// Display width: CJK characters count as two columns.
pub fn width(s: &str) -> usize {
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

const CJK_NUMERALS: &str = "〇一二三四五六七八九十百千万萬零两兩壹贰貳叁參肆伍陆陸柒捌玖拾佰仟廿卅0123456789０１２３４５６７８９";

/// Heading level of a line that looks like a chapter heading, if it does.
pub fn heading_level(line: &str) -> Option<u8> {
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
    // Classical chapter names: 學而第一, 為政第二, 梁惠王上第一.
    if let Some((name, number)) = t.rsplit_once('第') {
        let n = name.chars().count();
        if (1..=6).contains(&n)
            && name.chars().all(is_ideograph)
            && !number.is_empty()
            && number.chars().count() <= 4
            && number.chars().all(|c| CJK_NUMERALS.contains(c))
        {
            return Some(2);
        }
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

fn is_ideograph(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{20000}'..='\u{3FFFD}')
}

/// Whether a line is a chapter heading standing on its own, also when it
/// sits inside a run of wrapped text without blank lines around it
/// (`第四回` alone, or `第一回　甄士隱…`, but not prose such as
/// `第四回中既將…` that merely starts with a chapter number).
pub fn is_standalone_heading(line: &str) -> bool {
    if heading_level(line).is_none() {
        return false;
    }
    let t = line.trim().trim_start_matches('\u{3000}');
    let Some(rest) = t.strip_prefix('第') else {
        return true;
    };
    let mut after = rest.chars().skip_while(|c| CJK_NUMERALS.contains(*c));
    let _unit = after.next();
    match after.next() {
        None => true,
        Some(c) => c.is_whitespace() || matches!(c, '：' | ':' | '・' | '·'),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chapter_headings() {
        assert_eq!(heading_level("第十二回　甄士隱"), Some(2));
        assert_eq!(heading_level("學而第一"), Some(2));
        assert_eq!(heading_level("梁惠王上第一"), Some(2));
        assert_eq!(heading_level("天下の第一人者である"), None);
        assert_eq!(heading_level("CHAPTER IV."), Some(2));
        assert!(is_standalone_heading("第四回"));
        assert!(is_standalone_heading("第一回　甄士隱夢幻識通靈"));
        assert!(!is_standalone_heading(
            "第四回中既將薛家母子在榮府內寄居等事略已表明"
        ));
    }
}
