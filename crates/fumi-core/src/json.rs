//! Minimal JSON input and output (keeps serde out of the WASM modules).

/// Appends `s` to `out` as a quoted JSON string.
pub fn string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// A parsed JSON value.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Value>),
    /// Members in the order written.
    Object(Vec<(String, Value)>),
}

/// The deepest nesting read: parsing recurses once per level.
const MAX_DEPTH: u32 = 64;

impl Value {
    /// Parses a JSON text; `None` when it is malformed or nested too deeply.
    pub fn parse(text: &str) -> Option<Self> {
        let mut p = Parser { text, at: 0 };
        let value = p.value(MAX_DEPTH)?;
        p.space();
        (p.at == text.len()).then_some(value)
    }

    /// A member of an object (the last of that name, as in JavaScript).
    pub fn get(&self, key: &str) -> Option<&Self> {
        match self {
            Self::Object(members) => members.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Number(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Self]> {
        match self {
            Self::Array(items) => Some(items),
            _ => None,
        }
    }
}

struct Parser<'a> {
    text: &'a str,
    at: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    fn eat(&mut self, token: &str) -> Option<()> {
        self.text.as_bytes()[self.at..]
            .starts_with(token.as_bytes())
            .then(|| self.at += token.len())
    }

    fn space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }

    fn value(&mut self, depth: u32) -> Option<Value> {
        self.space();
        match self.peek()? {
            b'n' => self.eat("null").map(|()| Value::Null),
            b't' => self.eat("true").map(|()| Value::Bool(true)),
            b'f' => self.eat("false").map(|()| Value::Bool(false)),
            b'"' => self.string().map(Value::String),
            b'[' => {
                let mut items = Vec::new();
                self.items(b']', |p| {
                    items.push(p.value(depth.checked_sub(1)?)?);
                    Some(())
                })?;
                Some(Value::Array(items))
            }
            b'{' => {
                let mut members = Vec::new();
                self.items(b'}', |p| {
                    let key = p.string()?;
                    p.space();
                    p.eat(":")?;
                    members.push((key, p.value(depth.checked_sub(1)?)?));
                    Some(())
                })?;
                Some(Value::Object(members))
            }
            _ => self.number().map(Value::Number),
        }
    }

    /// Comma-separated items up to `close`; `self.at` is at the opening bracket.
    fn items(&mut self, close: u8, mut item: impl FnMut(&mut Self) -> Option<()>) -> Option<()> {
        self.at += 1;
        self.space();
        if self.peek()? == close {
            self.at += 1;
            return Some(());
        }
        loop {
            self.space();
            item(self)?;
            self.space();
            let next = self.peek()?;
            self.at += 1;
            if next == close {
                return Some(());
            }
            if next != b',' {
                return None;
            }
        }
    }

    /// Reads digits onto `digits`, and returns how many there were.
    fn digits(&mut self, digits: &mut f64) -> Option<i32> {
        let from = self.at;
        while let Some(d @ b'0'..=b'9') = self.peek() {
            *digits = *digits * 10.0 + f64::from(d - b'0');
            self.at += 1;
        }
        i32::try_from(self.at - from).ok().filter(|&n| n > 0)
    }

    /// Exact for numbers of up to 15 digits, as people write them, and within
    /// rounding of the last place or so beyond: `str::parse` would add 10 KB
    /// of tables to the WASM module.
    fn number(&mut self) -> Option<f64> {
        let negative = self.eat("-").is_some();
        let mut n = 0.0;
        if self.eat("0").is_none() {
            self.digits(&mut n)?;
        }
        let mut exponent = 0;
        if self.eat(".").is_some() {
            exponent -= self.digits(&mut n)?;
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.at += 1;
            let down = self.eat("-").is_some();
            if !down {
                let _ = self.eat("+");
            }
            let mut e = 0.0;
            self.digits(&mut e)?;
            // (`as` saturates.)
            let e = e as i32;
            exponent = exponent.saturating_add(if down { -e } else { e });
        }
        // Powers of ten are exact up to 22.
        while exponent != 0 && n != 0.0 && n.is_finite() {
            let step = exponent.clamp(-22, 22);
            let power = (0..step.abs()).fold(1.0, |p, _| p * 10.0);
            n = if step < 0 { n / power } else { n * power };
            exponent -= step;
        }
        Some(if negative { -n } else { n })
    }

    fn string(&mut self) -> Option<String> {
        self.eat("\"")?;
        let mut out = String::new();
        loop {
            let from = self.at;
            while self
                .peek()
                .is_some_and(|b| b != b'"' && b != b'\\' && b >= 0x20)
            {
                self.at += 1;
            }
            out.push_str(&self.text[from..self.at]);
            let end = self.peek()?;
            self.at += 1;
            match end {
                b'"' => return Some(out),
                b'\\' => {
                    let escape = self.peek()?;
                    self.at += 1;
                    out.push(match escape {
                        b'"' | b'\\' | b'/' => escape as char,
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => self.unicode()?,
                        _ => return None,
                    });
                }
                _ => return None,
            }
        }
    }

    fn hex4(&mut self) -> Option<u32> {
        let digits = self.text.as_bytes().get(self.at..self.at + 4)?;
        let mut code = 0;
        for &d in digits {
            code = code << 4 | (d as char).to_digit(16)?;
        }
        self.at += 4;
        Some(code)
    }

    /// The character of a `\u` escape, or of two that are a surrogate pair;
    /// a lone surrogate becomes U+FFFD.
    fn unicode(&mut self) -> Option<char> {
        let high = self.hex4()?;
        if (0xd800..0xdc00).contains(&high) {
            let after = self.at;
            if self.eat("\\u").is_some() {
                let low = self.hex4()?;
                if (0xdc00..0xe000).contains(&low) {
                    return char::from_u32(0x10000 + ((high - 0xd800) << 10) + (low - 0xdc00));
                }
            }
            self.at = after;
        }
        Some(char::from_u32(high).unwrap_or('\u{fffd}'))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values() {
        let v = Value::parse(
            " {\"a\": [1, -0.5e1, true, null], \"b\\u3042\\ud842\\udfb7\\ud800\": \"x\\n\", \"a\": {}} ",
        )
        .unwrap();
        assert_eq!(v.get("a"), Some(&Value::Object(vec![])), "the last wins");
        let Value::Object(members) = &v else {
            unreachable!()
        };
        assert_eq!(
            members[0].1.as_array().unwrap(),
            [
                Value::Number(1.0),
                Value::Number(-5.0),
                Value::Bool(true),
                Value::Null
            ]
        );
        assert_eq!(members[1].0, "bあ𠮷\u{fffd}");
        assert_eq!(members[1].1, Value::String("x\n".into()));
    }

    #[test]
    fn numbers() {
        for text in [
            "0",
            "-0",
            "0.4",
            "0.3333",
            "0.123456789012345",
            "12.5e-3",
            "1E+3",
            "1e22",
            "2048",
            "0e999999999999",
        ] {
            assert_eq!(
                Value::parse(text),
                Some(Value::Number(text.parse().unwrap())),
                "{text}"
            );
        }
        assert_eq!(Value::parse("1e999"), Some(Value::Number(f64::INFINITY)));
        assert_eq!(Value::parse("1e-99999999999"), Some(Value::Number(0.0)));
        let long = Value::parse("0.33333333333333331483").unwrap();
        assert!((long.as_f64().unwrap() - 1.0 / 3.0).abs() < 1e-15);
    }

    #[test]
    fn malformed() {
        for bad in [
            "",
            "{",
            "[1,]",
            "[1 2]",
            "{\"a\"}",
            "{a:1}",
            "01",
            "1.",
            ".5",
            "+1",
            "1e",
            "-",
            "nul",
            "\"",
            "\"\n\"",
            "\"\\x\"",
            "\"\\u12\"",
            "\"\\u12あ\"",
            "1 2",
            "NaN",
        ] {
            assert_eq!(Value::parse(bad), None, "{bad}");
        }
        assert_eq!(Value::parse(&"[".repeat(1_000_000)), None);
        assert!(Value::parse(&format!("{}{}", "[".repeat(60), "]".repeat(60))).is_some());
    }
}
