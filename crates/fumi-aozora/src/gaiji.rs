//! Characters written as notes: 外字 by their JIS X 0213 position, and
//! accented Latin letters spelled in ASCII inside 〔〕.

mod table;

use fumi_core::charset::Decoder;

/// The start of a note on a character that Shift_JIS text cannot hold.
const NOTE: &str = "※［＃";

/// The longest note looked at, in characters, so that unclosed ones cannot
/// take quadratic time.
const MAX_NOTE: usize = 400;

/// Whether [`replace_notes`] would find anything to look at.
pub fn has_notes(text: &str) -> bool {
    text.match_indices(NOTE)
        .any(|(i, _)| position_note(&text[i..]).is_some())
        || text
            .match_indices('〔')
            .any(|(i, _)| accent_note(&text[i..]).is_some())
}

/// Replaces notes such as `※［＃「てへん＋劣」、第3水準1-84-77］` and
/// `〔Cafe'〕` by the characters they stand for. Those that name none are left
/// as they are. `decode` is asked for EUC-JP, which covers JIS X 0208.
pub fn replace_notes(text: &str, decode: &Decoder) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(['※', '〔']) {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let replaced = if rest.starts_with('〔') {
            accent_note(rest).and_then(|inner| {
                let letters = accents(inner);
                // Brackets that spell no accent stay as they are.
                (letters != inner).then_some((letters, inner.len() + 2 * '〔'.len_utf8()))
            })
        } else {
            position_note(rest)
                .and_then(|(position, len)| Some((character(position, decode)?, len)))
        };
        let (with, len) = replaced.unwrap_or_else(|| {
            let first = rest.chars().next().unwrap_or('※');
            (first.into(), first.len_utf8())
        });
        out.push_str(&with);
        rest = &rest[len..];
    }
    out.push_str(rest);
    out
}

/// A JIS X 0213 position: plane, row, cell (面区点).
type Position = (usize, usize, usize);

/// The position named by the note at the start of `s`, such as
/// `※［＃「…」、第3水準1-85-54］` (also without the 水準, for signs), and the
/// length of the note.
fn position_note(s: &str) -> Option<(Position, usize)> {
    let body = s.strip_prefix(NOTE)?;
    let (end, close) = body
        .char_indices()
        .take(MAX_NOTE)
        .find(|(_, c)| matches!(c, '［' | '］'))?;
    if close != '］' {
        return None;
    }
    let note = &body[..end];
    let position = note.char_indices().find_map(|(i, c)| {
        let tail = &note[i..];
        match c {
            '、' => position(&tail[c.len_utf8()..]),
            '水' => position(tail.strip_prefix("水準")?),
            _ => None,
        }
    })?;
    Some((position, NOTE.len() + end + close.len_utf8()))
}

/// `1-85-54`, not followed by another digit or hyphen.
fn position(s: &str) -> Option<Position> {
    let end = s
        .find(|c: char| !c.is_ascii_digit() && c != '-')
        .unwrap_or(s.len());
    let mut parts = s[..end].split('-');
    let mut number = |digits: usize| {
        let part = parts.next()?;
        (part.len() <= digits).then(|| part.parse::<usize>().ok())?
    };
    let found = (number(1)?, number(2)?, number(2)?);
    (parts.next().is_none() && matches!(found.0, 1 | 2)).then_some(found)
}

/// The character at a JIS X 0213 position.
fn character((plane, row, cell): Position, decode: &Decoder) -> Option<String> {
    if !(1..=94).contains(&row) || !(1..=94).contains(&cell) {
        return None;
    }
    let at = (plane - 1) * 8836 + (row - 1) * 94 + cell - 1;
    let key = u16::try_from(at).ok()?;
    if let Ok(i) = table::PAIRS.binary_search_by_key(&key, |p| p.0) {
        return Some(table::PAIRS[i].1.to_owned());
    }
    // The last run starting at or before the position.
    let run = table::RUNS.partition_point(|r| r.0 <= key);
    if let Some((from, chars)) = run.checked_sub(1).map(|i| table::RUNS[i])
        && let Some(c) = chars.chars().nth(usize::from(key - from))
    {
        return Some(c.into());
    }
    if plane != 1 {
        return None;
    }
    let euc = [row as u8 + 0xa0, cell as u8 + 0xa0];
    decode("euc-jp", &euc).filter(|c| !c.is_empty() && !c.contains('\u{fffd}'))
}

/// The ASCII text of the `〔…〕` at the start of `s`.
fn accent_note(s: &str) -> Option<&str> {
    let inner = s.strip_prefix('〔')?;
    let end = inner.find(|c: char| !matches!(c, ' '..='~'))?;
    (end > 0 && inner[end..].starts_with('〕')).then(|| &inner[..end])
}

/// The letters a mark goes on, each followed by the accented letter.
const ACCENTS: [(char, &str); 9] = [
    ('\'', "aáeéiíoóuúyýAÁEÉIÍOÓUÚYÝ"),
    ('`', "aàeèiìoòuùyỳAÀEÈIÌOÒUÙYỲ"),
    ('^', "aâeêiîoôuûyŷAÂEÊIÎOÔUÛYŶ"),
    (':', "aäeëiïoöuüyÿAÄEËIÏOÖUÜYŸ"),
    ('~', "aãnñoõAÃNÑOÕ"),
    ('_', "aāeēiīoōuūAĀEĒIĪOŌUŪ"),
    (',', "cçCÇ"),
    ('/', "oøOØ"),
    ('&', "sßaåAÅ"),
];

/// Ligatures, which two letters and `&` spell.
const LIGATURES: [(&str, char); 4] = [("ae&", 'æ'), ("AE&", 'Æ'), ("oe&", 'œ'), ("OE&", 'Œ')];

fn accents(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        if let Some((spelled, ligature)) = LIGATURES.iter().find(|(l, _)| rest.starts_with(l)) {
            out.push(*ligature);
            rest = &rest[spelled.len()..];
            continue;
        }
        rest = &rest[c.len_utf8()..];
        let accented = rest.chars().next().and_then(|mark| {
            let (_, letters) = ACCENTS.iter().find(|(m, _)| *m == mark)?;
            let mut pairs = letters.chars();
            while let (Some(plain), Some(accented)) = (pairs.next(), pairs.next()) {
                if plain == c {
                    return Some(accented);
                }
            }
            None
        });
        if accented.is_some() {
            rest = &rest[1..];
        }
        out.push(accented.unwrap_or(c));
    }
    out
}

#[cfg(all(test, feature = "sjis"))]
mod tests {
    use super::*;
    use fumi_core::charset::decode_label;

    fn replaced(text: &str) -> String {
        replace_notes(text, &decode_label)
    }

    #[test]
    fn gaiji_by_position() {
        for (note, c) in [
            ("※［＃「てへん＋劣」、第3水準1-84-77］", "挘"),
            ("※［＃「言＋墟のつくり」、第4水準2-88-74］", "譃"),
            ("※［＃二の字点、1-2-22］", "〻"),
            ("※［＃半濁点付き平仮名か、1-4-87］", "か\u{309a}"),
            ("※［＃「亜」、第1水準1-16-1］", "亜"),
        ] {
            assert!(has_notes(note));
            assert_eq!(replaced(&format!("前{note}後")), format!("前{c}後"));
        }
        // Unknown positions, page references and U+ notes are left to the parser.
        for note in [
            "※［＃「x」、第3水準1-95-1］",
            "※［＃「山＋奇」、U+5D0E、12-3］",
            "※［＃「x」、1-2-3-4］",
            "※［＃「x」、第3水準1-84-77",
            "※※［＃",
            "〔",
        ] {
            assert_eq!(replaced(note), note);
        }
    }

    #[test]
    fn accented_latin_letters() {
        let text = "〔Cafe' de la pe:che, fac,ade, ae&ther〕";
        assert!(has_notes(text));
        assert_eq!(replaced(text), "Café de la pëche, façade, æther");
        assert_eq!(
            replaced("〔plain words〕と〔注〕"),
            "〔plain words〕と〔注〕"
        );
        assert!(!has_notes("と〔注〕"));
    }

    #[test]
    fn a_distribution_zip_has_its_gaiji() {
        let text = "題\n著者\n\n※［＃「てへん＋劣」、第3水準1-84-77］\n";
        let zip = fumi_core::zip::testing::build(&[("a.txt", text.as_bytes())], true);
        assert!(
            crate::parse_zip(&zip).unwrap().sections[0]
                .xhtml
                .contains('挘')
        );
    }
}
