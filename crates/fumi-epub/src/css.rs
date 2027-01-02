//! EPUB 3 and older Japanese books style vertical text with prefixed
//! properties: `-epub-writing-mode`, `-epub-text-combine` (tate-chu-yoko),
//! `-epub-text-emphasis` (boten) and `-webkit-` forms that only some engines
//! know. Each such declaration is kept and followed by its standard form.

use std::borrow::Cow;

/// The prefixed properties that have a standard form.
const PROPERTIES: [&str; 15] = [
    "writing-mode",
    "text-orientation",
    "text-combine",
    "text-combine-horizontal",
    "text-combine-upright",
    "text-emphasis",
    "text-emphasis-style",
    "text-emphasis-color",
    "text-emphasis-position",
    "text-align-last",
    "hyphens",
    "line-break",
    "word-break",
    "text-underline-position",
    "ruby-position",
];

/// Adds the standard form after each prefixed EPUB declaration of a style
/// sheet or a `style` attribute.
pub fn standardize_css(css: &str) -> Cow<'_, str> {
    let bytes = css.as_bytes();
    let mut out = String::new();
    // What of `css` is in `out`.
    let mut done = 0;
    let mut i = 0;
    while let Some(at) = bytes[i..]
        .iter()
        .position(|&b| b == b'-' || b == b't' || b == b'T')
    {
        let at = i + at;
        i = at + 1;
        if bytes[at] != b'-' {
            // `-epub-fullwidth` is a value.
            let Some(value) = after_name(css, at, "text-transform") else {
                continue;
            };
            i = value_end(css, value);
            let mut from = value;
            while let Some(k) = find(&css[from..i], "-epub-fullwidth") {
                out.push_str(&css[done..from + k]);
                out.push_str("full-width");
                from += k + "-epub-fullwidth".len();
                done = from;
            }
            continue;
        }
        let declares = at == 0 || matches!(bytes[at - 1], b'{' | b';') || space_before(css, at);
        let Some(prefix) = ["-epub-", "-webkit-"]
            .into_iter()
            .find(|p| declares && starts_with(&css[at..], p))
        else {
            continue;
        };
        let name = at + prefix.len();
        let Some((property, value)) = PROPERTIES
            .iter()
            .find_map(|p| Some((*p, after_name(css, name, p)?)))
        else {
            continue;
        };
        i = value_end(css, value);
        // A selector, not a declaration.
        if bytes.get(i) == Some(&b'{') {
            continue;
        }
        out.push_str(css[done..i].trim_end());
        done = i;
        standard(&mut out, property, css[value..i].trim());
    }
    if done == 0 {
        return Cow::Borrowed(css);
    }
    out.push_str(&css[done..]);
    Cow::Owned(out)
}

/// Appends the standard declarations for a prefixed one.
fn standard(out: &mut String, property: &str, value: &str) {
    let (value, important) = match value.rfind('!') {
        Some(i) if value[i + 1..].trim().eq_ignore_ascii_case("important") => {
            (value[..i].trim_end(), " !important")
        }
        _ => (value, ""),
    };
    let mut add = |property: &str, value: &str| {
        for part in ["; ", property, ": ", value, important] {
            out.push_str(part);
        }
    };
    let keyword = value.to_ascii_lowercase();
    match property {
        "writing-mode" => add(
            property,
            match keyword.as_str() {
                "tb-rl" | "tb" => "vertical-rl",
                "tb-lr" => "vertical-lr",
                "lr-tb" | "rl-tb" | "lr" | "rl" => "horizontal-tb",
                _ => value,
            },
        ),
        "text-orientation" => add(
            property,
            match keyword.as_str() {
                "vertical-right" => "mixed",
                "rotate-right" | "sideways-right" | "sideways-left" => "sideways",
                _ => value,
            },
        ),
        "text-combine" | "text-combine-horizontal" | "text-combine-upright" => {
            match keyword.as_str() {
                "horizontal" | "all" | "upright" => {
                    add("text-combine-upright", "all");
                    add("-webkit-text-combine", "horizontal");
                }
                "none" => add("text-combine-upright", "none"),
                _ => add("text-combine-upright", value),
            }
        }
        "ruby-position" => add(
            property,
            match keyword.as_str() {
                "before" => "over",
                "after" => "under",
                _ => value,
            },
        ),
        _ => {
            add(property, value);
            if property.starts_with("text-emphasis") {
                add(&format!("-webkit-{property}"), value);
            }
        }
    }
}

fn starts_with(s: &str, lower: &str) -> bool {
    s.as_bytes()
        .get(..lower.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(lower.as_bytes()))
}

fn find(s: &str, lower: &str) -> Option<usize> {
    s.as_bytes()
        .windows(lower.len())
        .position(|w| w.eq_ignore_ascii_case(lower.as_bytes()))
}

/// Where the value starts, if a declaration of `property` starts at `at`.
fn after_name(css: &str, at: usize, property: &str) -> Option<usize> {
    if !starts_with(&css[at..], property) {
        return None;
    }
    let rest = css[at + property.len()..].trim_start();
    Some(css.len() - rest.strip_prefix(':')?.len())
}

fn value_end(css: &str, value: usize) -> usize {
    css[value..]
        .find([';', '{', '}'])
        .map_or(css.len(), |n| value + n)
}

fn space_before(css: &str, at: usize) -> bool {
    css[..at].ends_with(char::is_whitespace)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefixed_declarations_gain_their_standard_form() {
        for (css, standard) in [
            (
                "html { -epub-writing-mode: vertical-rl; }",
                "html { -epub-writing-mode: vertical-rl; writing-mode: vertical-rl; }",
            ),
            (
                "body{-webkit-writing-mode:vertical-rl}",
                "body{-webkit-writing-mode:vertical-rl; writing-mode: vertical-rl}",
            ),
            (
                "p { -epub-writing-mode: tb-rl !important }",
                "p { -epub-writing-mode: tb-rl !important; writing-mode: vertical-rl !important}",
            ),
            (
                "-epub-writing-mode: vertical-rl",
                "-epub-writing-mode: vertical-rl; writing-mode: vertical-rl",
            ),
            (
                ".tcy { -epub-text-combine: horizontal; }",
                ".tcy { -epub-text-combine: horizontal; text-combine-upright: all; -webkit-text-combine: horizontal; }",
            ),
            (
                ".tcy { -epub-text-combine-horizontal: all }",
                ".tcy { -epub-text-combine-horizontal: all; text-combine-upright: all; -webkit-text-combine: horizontal}",
            ),
            (
                ".em { -epub-text-emphasis-style: filled sesame; }",
                ".em { -epub-text-emphasis-style: filled sesame; text-emphasis-style: filled sesame; -webkit-text-emphasis-style: filled sesame; }",
            ),
            (
                ".u { -epub-text-orientation: upright; }",
                ".u { -epub-text-orientation: upright; text-orientation: upright; }",
            ),
            (
                ".s { -epub-text-orientation: sideways-right; }",
                ".s { -epub-text-orientation: sideways-right; text-orientation: sideways; }",
            ),
            (
                "ruby { -webkit-ruby-position: after; }",
                "ruby { -webkit-ruby-position: after; ruby-position: under; }",
            ),
            (
                "p { -epub-line-break: strict; -epub-word-break: keep-all; }",
                "p { -epub-line-break: strict; line-break: strict; -epub-word-break: keep-all; word-break: keep-all; }",
            ),
            (
                "p { -epub-text-align-last: center; }",
                "p { -epub-text-align-last: center; text-align-last: center; }",
            ),
            (
                ".fw { text-transform: -epub-fullwidth; }",
                ".fw { text-transform: full-width; }",
            ),
            ("p { color: red }", "p { color: red }"),
            (
                "p { a:-webkit-hyphens: auto {} }",
                "p { a:-webkit-hyphens: auto {} }",
            ),
            (
                "a { -EPUB-Ruby-Position : Before ! important; }",
                "a { -EPUB-Ruby-Position : Before ! important; ruby-position: over !important; }",
            ),
            // Not a name that has a standard form, and no declaration.
            (
                "a{-epub-text-combine-x: 1} /*傍点*/-epub-hyphens: none",
                "a{-epub-text-combine-x: 1} /*傍点*/-epub-hyphens: none",
            ),
        ] {
            assert_eq!(standardize_css(css), standard);
        }
    }

    #[test]
    fn leaves_the_rest_alone() {
        let css = "@supports (-epub-writing-mode: vertical-rl) { a::-webkit-scrollbar { color: red } } p { writing-mode: horizontal-tb; -webkit-user-select: none }";
        assert!(matches!(standardize_css(css), Cow::Borrowed(c) if c == css));
    }

    #[test]
    fn long_unclosed_values_stay_quick() {
        let start = std::time::Instant::now();
        for part in [
            "-epub-word-break:a ",
            "-epub-word-break: ",
            "-epub-word-break ",
            "text-transform:-webkit-",
            "text-transform ",
            " ",
        ] {
            standardize_css(&format!("-webkit-{}", part.repeat(20_000)));
        }
        assert!(start.elapsed().as_secs() < 2);
    }
}
