//! Stand-in fonts for the fonts a PDF does not embed.

use harumi::FallbackFamily;

/// A family of stand-in font, for fonts a PDF names but does not embed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    /// Latin sans-serif (Helvetica, Arial…).
    Sans,
    /// Latin serif (Times…).
    Serif,
    /// Monospaced (Courier…).
    Mono,
    /// Japanese sans-serif (Gothic), and the sans-serif of any CJK script
    /// whose own family has no font.
    Gothic,
    /// Japanese serif (Mincho), and the serif of any CJK script whose own
    /// family has no font.
    Mincho,
    /// Simplified Chinese serif (Song, e.g. SimSun).
    SongSc,
    /// Simplified Chinese sans-serif (Hei, e.g. SimHei).
    HeiSc,
    /// Traditional Chinese serif (Ming, e.g. MingLiU).
    MingTc,
    /// Traditional Chinese sans-serif (Hei, e.g. Microsoft JhengHei).
    HeiTc,
    /// Korean serif (Batang, Myeongjo).
    BatangKr,
    /// Korean sans-serif (Gulim, Dotum, Gothic).
    GothicKr,
}

impl Family {
    pub const ALL: [Family; 11] = [
        Family::Sans,
        Family::Serif,
        Family::Mono,
        Family::Gothic,
        Family::Mincho,
        Family::SongSc,
        Family::HeiSc,
        Family::MingTc,
        Family::HeiTc,
        Family::BatangKr,
        Family::GothicKr,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Family::Sans => "sans",
            Family::Serif => "serif",
            Family::Mono => "mono",
            Family::Gothic => "gothic",
            Family::Mincho => "mincho",
            Family::SongSc => "song-sc",
            Family::HeiSc => "hei-sc",
            Family::MingTc => "ming-tc",
            Family::HeiTc => "hei-tc",
            Family::BatangKr => "batang-kr",
            Family::GothicKr => "gothic-kr",
        }
    }

    /// The family drawn in place of this one when it has no font: Chinese
    /// and Korean serif families map to [`Family::Mincho`], their
    /// sans-serif families to [`Family::Gothic`], the rest to themselves.
    pub fn generic(self) -> Self {
        match self {
            Family::SongSc | Family::MingTc | Family::BatangKr => Family::Mincho,
            Family::HeiSc | Family::HeiTc | Family::GothicKr => Family::Gothic,
            other => other,
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.name() == name)
    }

    pub(crate) fn from_harumi(f: FallbackFamily) -> Option<Self> {
        Some(match f {
            FallbackFamily::SansSerif => Family::Sans,
            FallbackFamily::Serif => Family::Serif,
            FallbackFamily::Monospace => Family::Mono,
            FallbackFamily::Gothic => Family::Gothic,
            FallbackFamily::Mincho => Family::Mincho,
            FallbackFamily::SongSC => Family::SongSc,
            FallbackFamily::HeiSC => Family::HeiSc,
            FallbackFamily::MingTC => Family::MingTc,
            FallbackFamily::HeiTC => Family::HeiTc,
            FallbackFamily::BatangKR => Family::BatangKr,
            FallbackFamily::GothicKR => Family::GothicKr,
            _ => return None,
        })
    }

    pub(crate) fn harumi(self) -> FallbackFamily {
        match self {
            Family::Sans => FallbackFamily::SansSerif,
            Family::Serif => FallbackFamily::Serif,
            Family::Mono => FallbackFamily::Monospace,
            Family::Gothic => FallbackFamily::Gothic,
            Family::Mincho => FallbackFamily::Mincho,
            Family::SongSc => FallbackFamily::SongSC,
            Family::HeiSc => FallbackFamily::HeiSC,
            Family::MingTc => FallbackFamily::MingTC,
            Family::HeiTc => FallbackFamily::HeiTC,
            Family::BatangKr => FallbackFamily::BatangKR,
            Family::GothicKr => FallbackFamily::GothicKR,
        }
    }

    /// The generic family a PDF font name calls for (as harumi would choose
    /// it when only the generic families have fonts). The script-specific
    /// family of a CID font depends on more than its name: see
    /// [`Pdf::needed_fonts`].
    pub fn for_font(base_font: &str) -> Self {
        // Strip a subset tag ("ABCDEF+") and decode #xx escapes.
        let name = base_font.split_once('+').map_or(base_font, |(_, n)| n);
        let lower = decode_name(name).to_lowercase();
        let has = |keys: &[&str]| keys.iter().any(|k| lower.contains(k));
        let cjk = !lower.is_ascii()
            || has(&[
                "mincho",
                "gothic",
                "ming",
                "song",
                "hei",
                "kai",
                "batang",
                "gulim",
                "dotum",
                "ryumin",
                "gothicbbb",
                "kozmin",
                "kozgo",
                "hiragino",
                "meiryo",
                "msgothic",
                "ms-gothic",
                "msmincho",
                "ms-mincho",
                "yugothic",
                "yumincho",
                "simsun",
                "simhei",
                "myeongjo",
                "myungjo",
                "gungsuh",
                "mingliu",
                "heisei",
                "sourcehan",
                "notosanscjk",
                "notoserifcjk",
                "-90ms-rksj",
                "unijis",
                "utf16-h",
                "-rksj",
            ]);
        if cjk {
            if has(&[
                "mincho", "ming", "song", "simsun", "batang", "myeongjo", "myungjo", "gungsuh",
                "ryumin", "kozmin", "serif",
            ]) {
                Family::Mincho
            } else {
                Family::Gothic
            }
        } else if has(&["courier", "mono"]) {
            Family::Mono
        } else if has(&["times", "roman", "georgia", "garamond", "serif"]) && !has(&["sans"]) {
            Family::Serif
        } else {
            Family::Sans
        }
    }
}

fn decode_name(name: &str) -> String {
    let b = name.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'#'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(&name[i + 1..i + 3], 16)
        {
            out.push(v);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    // Names of Japanese fonts are often Shift_JIS; any non-ASCII byte is
    // enough to mark them as CJK, so a lossy decode is fine.
    String::from_utf8_lossy(&out).into_owned()
}
