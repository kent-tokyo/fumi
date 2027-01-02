//! Decoding a book's text: declared, Unicode or a legacy encoding that is
//! guessed from the text itself.
//!
//! The tables of the legacy encodings are not here: the caller passes a
//! [`Decoder`], which is the browser's `TextDecoder` on the web (so that the
//! WASM module stays small) and `encoding_rs` on native targets
//! (`decode_text`, with the `encoding` feature).

/// Decodes bytes in the encoding of a WHATWG label, broken bytes as U+FFFD
/// and a byte order mark left out; `None` when the label is unknown.
pub type Decoder<'a> = dyn Fn(&str, &[u8]) -> Option<String> + 'a;

/// How much of a text is looked at to guess its encoding.
const SAMPLE: usize = 64 * 1024;

/// Common characters of Chinese and Japanese text (both scripts), Korean
/// syllables and CJK punctuation: decoding with the right encoding yields many
/// of them, a wrong one almost none. (Not hangul at large: most common Chinese
/// characters in GB18030 are some hangul syllable in EUC-KR.)
const FREQUENT: &str = "的一是不了在人有我他这這个個们們中来來上大为為和国國地到以说說时時要就出会會可也你对對生能而子那得于於着著下自之年过過发發后後作里裡用道行所然家种種事成方多经經么麼去法学學如都同现現当當没沒动動面起看定天分还還进進好小部其些主样樣理心她本前开開把日見见月王曰今无無与與长長书書三女已\
이다는을의에가은로하고지한도를그나사어서기아자리들있인게었라수시대해했일것부정과니만오내여보없으상제스전장주구\
，。、「」『』：；！？“”‘’《》（）…—　";

/// Decodes text: a byte order mark, the declared encoding if any, UTF-16
/// without a mark and the 7-bit ISO-2022-JP and HZ (before UTF-8, which all of
/// those bytes also are), UTF-8, or else the most likely legacy encoding.
pub fn decode_text_with(bytes: &[u8], declared: Option<&str>, decode: &Decoder) -> String {
    let known = |label: &str| {
        decode(label, bytes).unwrap_or_else(|| String::from_utf8_lossy(bytes).into_owned())
    };
    if bytes.starts_with(&[0xff, 0xfe]) {
        return known("utf-16le");
    }
    if bytes.starts_with(&[0xfe, 0xff]) {
        return known("utf-16be");
    }
    if let Some(text) = declared
        .filter(|label| !label.is_empty())
        .and_then(|label| decode(label, bytes))
    {
        return text;
    }
    if let Some(label) = utf16_without_mark(bytes) {
        return known(label);
    }
    if let Some(text) = seven_bit(bytes, decode) {
        return text;
    }
    let utf8 = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    if let Ok(text) = std::str::from_utf8(utf8) {
        return text.to_owned();
    }
    if mostly_utf8(bytes) {
        return String::from_utf8_lossy(utf8).into_owned();
    }
    known(guess(bytes, decode))
}

/// [`decode_text_with`] the encodings of `encoding_rs`.
#[cfg(feature = "encoding")]
pub fn decode_text(bytes: &[u8], declared: Option<&str>) -> String {
    decode_text_with(bytes, declared, &decode_label)
}

/// A [`Decoder`] on `encoding_rs`.
#[cfg(feature = "encoding")]
pub fn decode_label(label: &str, bytes: &[u8]) -> Option<String> {
    let encoding = encoding_rs::Encoding::for_label(label.as_bytes())?;
    Some(encoding.decode_with_bom_removal(bytes).0.into_owned())
}

/// The start of a text, and whether more follows.
fn sample(bytes: &[u8]) -> &[u8] {
    &bytes[..bytes.len().min(SAMPLE)]
}

/// Decodes a sample; a character cut off at its end is no broken one.
fn decode_sample(label: &str, sample: &[u8], decode: &Decoder) -> Option<String> {
    let mut text = decode(label, sample)?;
    if text.ends_with('\u{fffd}') {
        text.pop();
    }
    Some(text)
}

/// The byte order of UTF-16 text without a byte order mark. ASCII characters
/// in UTF-16 have a zero byte, always on the same side; text in other
/// encodings has none.
fn utf16_without_mark(bytes: &[u8]) -> Option<&'static str> {
    let head = &bytes[..bytes.len().min(4096) & !1];
    let n = head.len();
    let even = head.iter().step_by(2).filter(|&&b| b == 0).count();
    let odd = head.iter().skip(1).step_by(2).filter(|&&b| b == 0).count();
    // (At least 4: a stray zero, such as a terminator, is not enough.)
    if odd >= 4 && odd * 6 > n && even * 50 < n {
        return Some("utf-16le");
    }
    (even >= 4 && even * 6 > n && odd * 50 < n).then_some("utf-16be")
}

/// ISO-2022-JP and HZ-GB-2312 are all ASCII bytes, so valid UTF-8 too.
fn seven_bit(bytes: &[u8], decode: &Decoder) -> Option<String> {
    let head = sample(bytes);
    if !head.is_ascii() {
        return None;
    }
    let escapes = [b"\x1b$@".as_slice(), b"\x1b$B", b"\x1b$(D"];
    let mut hz = false;
    for (i, &b) in head.iter().enumerate() {
        if b == 0x1b && escapes.iter().any(|e| head[i..].starts_with(e)) {
            return decode("iso-2022-jp", bytes);
        }
        hz = hz || (b == b'~' && hz_run(&head[i..]).is_some_and(|run| !run.is_empty()));
    }
    if !hz {
        return None;
    }
    // GB2312 between "~{" and "~}", with the high bits taken off: put back,
    // it is GB18030, whose ASCII is the rest of the text.
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let rest = &bytes[i..];
        if let Some(run) = hz_run(rest) {
            out.extend(run.iter().map(|b| b | 0x80));
            i += run.len() + 4;
        } else if rest.starts_with(b"~~") {
            out.push(b'~');
            i += 2;
        } else if rest.starts_with(b"~\n") {
            i += 2;
        } else if rest.starts_with(b"~\r\n") {
            i += 3;
        } else {
            out.push(rest[0]);
            i += 1;
        }
    }
    decode("gb18030", &out)
}

/// The byte pairs of a `~{…~}` run at the start of `s`.
fn hz_run(s: &[u8]) -> Option<&[u8]> {
    let body = s.strip_prefix(b"~{")?;
    let pairs = body
        .as_chunks()
        .0
        .iter()
        .take_while(|p| matches!(p, [b'!'..=b'w', b'!'..=b'~']))
        .count();
    body[pairs * 2..]
        .starts_with(b"~}")
        .then(|| &body[..pairs * 2])
}

/// Whether text that is not valid UTF-8 is still UTF-8, with a few broken bytes.
fn mostly_utf8(bytes: &[u8]) -> bool {
    let text = String::from_utf8_lossy(sample(bytes));
    let text = text.strip_suffix('\u{fffd}').unwrap_or(&text);
    let bad = text.chars().filter(|&c| c == '\u{fffd}').count();
    let good = text.chars().filter(|c| !c.is_ascii()).count() - bad;
    good > bad * 8
}

/// The encoding of non-UTF-8 text: the CJK encoding, or byte order of UTF-16
/// without a byte order mark, that decodes the start of it into the most common
/// characters; else Cyrillic (windows-1251, KOI8-R); else the Latin code page
/// (windows-1252, -1250 or -1254) whose letters fit a language. A few broken
/// bytes are tolerated.
fn guess(bytes: &[u8], decode: &Decoder) -> &'static str {
    let head = sample(bytes);
    // One bit per character of the basic plane.
    let mut frequent = vec![0u8; 0x2000];
    for c in FREQUENT.chars() {
        frequent[c as usize >> 3] |= 1 << (c as usize & 7);
    }
    let mut best = "";
    let mut best_score = 0.15;
    for label in [
        "gb18030",
        "big5",
        "shift_jis",
        "euc-jp",
        "euc-kr",
        "utf-16le",
        "utf-16be",
    ] {
        let utf16 = label.starts_with("utf-16");
        // (A few Latin words can look like UTF-16; a text is longer.)
        if utf16 && (bytes.len() % 2 == 1 || bytes.len() < 32) {
            continue;
        }
        let Some(text) = decode_sample(label, head, decode) else {
            continue;
        };
        let japanese = matches!(label, "shift_jis" | "euc-jp");
        let (mut n, mut hit, mut bad, mut kana) = (0usize, 0usize, 0usize, 0usize);
        for c in text.chars().filter(|c| !c.is_ascii()) {
            n += 1;
            let code = c as usize;
            if c == '\u{fffd}' {
                bad += 1;
            } else if (utf16 || japanese) && ('\u{3041}'..='\u{30fa}').contains(&c) {
                hit += 1;
                kana += 1;
            } else if frequent
                .get(code >> 3)
                .is_some_and(|b| b >> (code & 7) & 1 == 1)
            {
                hit += 1;
            }
        }
        // EUC-JP and GB2312 share their ranges: Japanese has kana.
        if label == "euc-jp" && kana * 10 < n {
            continue;
        }
        // A damaged byte or two is no reason to give up on an encoding.
        if bad > 4 && bad * 25 > n {
            continue;
        }
        let score = (hit as f64 - bad as f64) / n.max(1) as f64;
        if score > best_score {
            best = label;
            best_score = score;
        }
    }
    if best_score < 0.35
        && let Some(label) = guess_cyrillic(head, decode)
    {
        return label;
    }
    if best.is_empty() {
        guess_latin(head, decode)
    } else {
        best
    }
}

/// windows-1251 or KOI8-R, if the text reads as Russian and the like.
fn guess_cyrillic(sample: &[u8], decode: &Decoder) -> Option<&'static str> {
    let high = |i: usize| sample.get(i).is_some_and(|&b| b >= 0xc0);
    let letters = (0..sample.len()).filter(|&i| high(i));
    let (count, joined) = letters.fold((0, 0), |(n, joined), i| {
        (
            n + 1,
            joined + usize::from(high(i + 1) || (i > 0 && high(i - 1))),
        )
    });
    // Cyrillic words are all high bytes; accented Latin letters stand alone.
    if count < 4 || joined * 10 < count * 7 {
        return None;
    }
    ["windows-1251", "koi8-r"].into_iter().find(|label| {
        let text = decode(label, sample).unwrap_or_default();
        let (mut n, mut lower, mut frequent) = (0, 0, 0);
        for c in text.chars().filter(|c| ('\u{400}'..='\u{4ff}').contains(c)) {
            n += 1;
            lower += usize::from(('а'..='я').contains(&c));
            frequent += usize::from("оеаинтсрвл".contains(c));
        }
        lower * 4 > n * 3 && frequent * 20 > n * 9
    })
}

/// The non-ASCII letters of languages, by the code page they are written in.
const ALPHABETS: [(&str, &[&str]); 3] = [
    (
        "windows-1252",
        &[
            "éèêàçùâîôûëïœ",
            "äöüß",
            "áéíóúñü¿¡",
            "ãõçáéíóúâêôà",
            "àèéìòù",
            "æøåé",
            "åäöé",
            "áðéíóúýþæö",
        ],
    ),
    (
        "windows-1250",
        &[
            "ąćęłńóśźż",
            "áčďéěíňóřšťúůýž",
            "áéíóöőúüű",
            "čćžšđ",
            "ăâîşţ",
            "áäčďéíĺľňóôŕšťúýž",
        ],
    ),
    ("windows-1254", &["çğıöşüâîûİ"]),
];

/// Signs and typographic punctuation, which say nothing about the language.
const SIGNS: &str = "‘’‚“”„«»‹›–—…•°§·×÷©®™€\u{a0}\u{ad}";

/// The Latin code page whose letters fit one language; windows-1252 when in
/// doubt.
fn guess_latin(sample: &[u8], decode: &Decoder) -> &'static str {
    let mut best = "windows-1252";
    let (mut western, mut best_score) = (0.0, 0.0);
    for (label, alphabets) in ALPHABETS {
        let text = decode(label, sample).unwrap_or_default();
        let mut n = 0usize;
        let mut hits = [0usize; 8];
        for c in text
            .chars()
            .filter(|&c| !c.is_ascii() && !SIGNS.contains(c))
        {
            n += 1;
            let lower = match c {
                'İ' => c,
                _ => c.to_lowercase().next().unwrap_or(c),
            };
            for (hit, letters) in hits.iter_mut().zip(alphabets) {
                *hit += usize::from(letters.contains(lower));
            }
        }
        let most = hits.into_iter().max().unwrap_or(0);
        let score = most as f64 / n.max(1) as f64;
        if label == "windows-1252" {
            western = score;
            best_score = score;
        } else if score > best_score && score >= 0.9 && score >= western + 0.1 {
            // Another page has to explain clearly more, and nearly everything.
            best = label;
            best_score = score;
        }
    }
    best
}

#[cfg(all(test, feature = "encoding"))]
mod tests;
