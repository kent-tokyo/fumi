//! Guessing the language of a text from its characters and common words.

/// Characters used (almost) only in Simplified Chinese, each with its
/// Traditional counterpart at the same position in [`TRADITIONAL`].
const SIMPLIFIED: &str = "这们说国来时个为会对发过还后么样进现里经头话见种让应长东间开关问门车书马听写觉爱师实将无与给从边亲";
const TRADITIONAL: &str = "這們說國來時個為會對發過還後麼樣進現裡經頭話見種讓應長東間開關問門車書馬聽寫覺愛師實將無與給從邊親";

/// Frequent function words of some languages written in the Latin or
/// Cyrillic alphabet.
const WORDS: &[(&str, &[&str])] = &[
    (
        "en",
        &[
            "the", "and", "of", "to", "in", "that", "was", "he", "it", "his", "with", "is",
        ],
    ),
    (
        "fr",
        &[
            "le", "la", "les", "et", "des", "est", "un", "une", "que", "qui", "dans", "il",
        ],
    ),
    (
        "de",
        &[
            "der", "die", "und", "das", "nicht", "ist", "ich", "zu", "den", "sie", "es", "mit",
        ],
    ),
    (
        "es",
        &[
            "el", "la", "que", "y", "los", "en", "las", "por", "con", "del", "se", "una",
        ],
    ),
    (
        "it",
        &[
            "il", "che", "di", "e", "la", "non", "per", "un", "una", "del", "della", "si",
        ],
    ),
    (
        "pt",
        &[
            "o", "que", "e", "do", "da", "em", "um", "uma", "não", "os", "com", "para",
        ],
    ),
    (
        "nl",
        &[
            "de", "het", "en", "van", "een", "niet", "dat", "ik", "zijn", "op", "te", "met",
        ],
    ),
    (
        "la",
        &[
            "et", "in", "est", "non", "ad", "cum", "quod", "sed", "ut", "qui", "quae", "enim",
        ],
    ),
    (
        "fi",
        &[
            "ja", "on", "hän", "oli", "että", "ei", "se", "niin", "mutta", "kuin", "hänen", "minä",
        ],
    ),
    (
        "sv",
        &[
            "och", "att", "det", "som", "en", "på", "är", "av", "för", "med", "inte", "han",
        ],
    ),
    (
        "ru",
        &[
            "и", "в", "не", "на", "что", "он", "с", "как", "я", "его", "она", "но",
        ],
    ),
];

/// Guesses the language of a text as a BCP 47 tag: `"ja"`, `"zh-Hans"`,
/// `"zh-Hant"`, `"ko"`, one of the European languages in the word lists
/// (`"en"`, `"fr"`, `"de"`, …), or `""` when unsure. Looks at the first
/// 64 KiB only.
#[must_use]
pub fn guess_language(text: &str) -> &'static str {
    let mut end = text.len().min(64 * 1024);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let text = &text[..end];
    let (mut kana, mut han, mut hangul, mut latin, mut cyrillic) = (0usize, 0, 0, 0, 0);
    let (mut simp, mut trad) = (0usize, 0usize);
    for c in text.chars() {
        match c {
            '\u{3041}'..='\u{3096}' | '\u{30A1}'..='\u{30FA}' => kana += 1,
            '\u{4E00}'..='\u{9FFF}' | '\u{3400}'..='\u{4DBF}' | '\u{F900}'..='\u{FAFF}' => {
                han += 1;
                if SIMPLIFIED.contains(c) {
                    simp += 1;
                } else if TRADITIONAL.contains(c) {
                    trad += 1;
                }
            }
            '\u{AC00}'..='\u{D7A3}' | '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}' => {
                hangul += 1;
            }
            'a'..='z' | 'A'..='Z' | '\u{C0}'..='\u{24F}' => latin += 1,
            '\u{400}'..='\u{4FF}' => cyrillic += 1,
            _ => {}
        }
    }
    let cjk = kana + han + hangul;
    // A few CJK characters in a Western text (a quoted name) do not count.
    if cjk * 2 > latin + cyrillic && cjk >= 10 {
        if kana * 20 >= kana + han && kana >= 5 {
            return "ja";
        }
        if hangul >= han {
            return "ko";
        }
        return match (simp, trad) {
            (s, t) if s > t * 2 => "zh-Hans",
            (s, t) if t > s * 2 => "zh-Hant",
            _ => "zh",
        };
    }
    // Western languages: count frequent words.
    let mut counts = [0usize; WORDS.len()];
    let mut total = 0usize;
    for w in text
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| !w.is_empty())
        .take(20_000)
    {
        total += 1;
        if w.len() > 8 {
            continue;
        }
        let lower = w.to_lowercase();
        for (i, (_, list)) in WORDS.iter().enumerate() {
            if list.contains(&lower.as_str()) {
                counts[i] += 1;
            }
        }
    }
    let Some((best, &n)) = counts.iter().enumerate().max_by_key(|&(_, n)| n) else {
        return "";
    };
    // Function words make up a fifth or more of running text.
    if total >= 20 && n * 10 >= total {
        WORDS[best].0
    } else if cyrillic > latin {
        "ru"
    } else {
        ""
    }
}

/// Whether a language tag is Chinese, Japanese or Korean (whose lines are
/// joined without a space and whose paragraphs are indented by full-width
/// spaces).
#[must_use]
pub fn is_cjk_language(lang: &str) -> bool {
    let primary = lang.split(['-', '_']).next().unwrap_or("");
    matches!(
        primary.to_ascii_lowercase().as_str(),
        "zh" | "ja" | "ko" | "lzh" | "yue" | "wuu" | "cmn"
    )
}
