//! Reads and writes JSON, for the `--json` output and for talking to the Studio plugin.

use std::fmt::Write;

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(f64),
    Text(String),
    List(Vec<Json>),
    /// In the order that they were written. Of two equal names the first one counts.
    Map(Vec<(String, Json)>),
}

/// Lists in lists in lists: nobody needs more, and each one takes stack.
const DEEPEST: usize = 64;

impl Json {
    /// Reads a whole text, or says what is wrong with it.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut reader = Reader::new(text);
        let value = reader.value(0)?;
        reader.space();
        if reader.at < text.len() {
            return Err(reader.problem("more text after the end"));
        }
        Ok(value)
    }

    /// The same for a text that a person wrote: also says at which byte each value begins, or each name with its value.
    /// They are in the order of the text, so a value comes right before what is in it. See [`Json::len`].
    pub fn parse_with_places(text: &str) -> Result<(Self, Vec<usize>), (usize, String)> {
        let mut reader = Reader { places: Some(Vec::new()), ..Reader::new(text) };
        let value = reader.value(0).map_err(|_| reader.problem_apart())?;
        reader.space();
        if reader.at < text.len() {
            return Err((reader.at, "more text after the end".into()));
        }
        Ok((value, reader.places.unwrap_or_default()))
    }

    /// How many values are in this one, with itself.
    pub fn len(&self) -> usize {
        1 + match self {
            Self::List(items) => items.iter().map(Self::len).sum(),
            Self::Map(entries) => entries.iter().map(|(_, value)| value.len()).sum::<usize>(),
            _ => 0,
        }
    }

    /// Nothing is in it, and it isn't something by itself either.
    pub fn is_empty(&self) -> bool {
        match self {
            Self::List(items) => items.is_empty(),
            Self::Map(entries) => entries.is_empty(),
            _ => false,
        }
    }

    /// The value with this name in a map.
    pub fn get(&self, name: &str) -> Option<&Self> {
        match self {
            Self::Map(entries) => entries.iter().find(|(key, _)| key == name).map(|(_, value)| value),
            _ => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }

    pub fn list(&self) -> Option<&[Self]> {
        match self {
            Self::List(items) => Some(items),
            _ => None,
        }
    }

    /// A whole number from 0.
    pub fn index(&self) -> Option<usize> {
        match self {
            Self::Number(n) if *n >= 0.0 && *n < 1e15 && n.fract() == 0.0 => Some(*n as usize),
            _ => None,
        }
    }

    fn write(&self, out: &mut String) {
        match self {
            Self::Null => out.push_str("null"),
            Self::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
            // JSON has no infinity.
            Self::Number(n) if !n.is_finite() => out.push_str("null"),
            Self::Number(n) => {
                let _ = write!(out, "{n}");
            }
            Self::Text(text) => write_text(text, out),
            Self::List(items) => {
                out.push('[');
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        out.push(',');
                    }
                    item.write(out);
                }
                out.push(']');
            }
            Self::Map(entries) => {
                out.push('{');
                for (index, (name, value)) in entries.iter().enumerate() {
                    if index > 0 {
                        out.push(',');
                    }
                    write_text(name, out);
                    out.push(':');
                    value.write(out);
                }
                out.push('}');
            }
        }
    }
}

/// What is shorter than this stays on one line in [`Json::pretty`].
const SHORT: usize = 100;

impl Json {
    /// The same text, but with lines that a person can read and change.
    pub fn pretty(&self) -> String {
        let mut out = String::new();
        self.write_lines(0, &mut out);
        out
    }

    fn write_lines(&self, depth: usize, out: &mut String) {
        let compact = self.to_string();
        let inside: Vec<(Option<&str>, &Self)> = match self {
            Self::List(items) => items.iter().map(|item| (None, item)).collect(),
            Self::Map(entries) => entries.iter().map(|(name, value)| (Some(name.as_str()), value)).collect(),
            _ => Vec::new(),
        };
        if inside.is_empty() || compact.len() <= SHORT && depth > 0 {
            out.push_str(&compact);
            return;
        }
        let is_map = matches!(self, Self::Map(_));
        out.push(if is_map { '{' } else { '[' });
        for (at, (name, value)) in inside.iter().enumerate() {
            out.push_str(if at > 0 { ",\n" } else { "\n" });
            out.extend(std::iter::repeat_n('\t', depth + 1));
            if let Some(name) = name {
                write_text(name, out);
                out.push_str(": ");
            }
            value.write_lines(depth + 1, out);
        }
        out.push('\n');
        out.extend(std::iter::repeat_n('\t', depth));
        out.push(if is_map { '}' } else { ']' });
    }
}

impl std::fmt::Display for Json {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let mut out = String::new();
        self.write(&mut out);
        f.write_str(&out)
    }
}

impl From<&str> for Json {
    fn from(text: &str) -> Self {
        Self::Text(text.into())
    }
}

impl From<usize> for Json {
    fn from(number: usize) -> Self {
        Self::Number(number as f64)
    }
}

/// Makes a map out of names and values.
pub fn map<const N: usize>(entries: [(&str, Json); N]) -> Json {
    Json::Map(entries.into_iter().map(|(name, value)| (name.into(), value)).collect())
}

fn write_text(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c < ' ' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
    /// Where each value begins, if somebody wants to know.
    places: Option<Vec<usize>>,
    /// The first thing that was wrong.
    wrong: Option<(usize, String)>,
}

impl<'a> Reader<'a> {
    fn new(text: &'a str) -> Self {
        Self { text, at: 0, places: None, wrong: None }
    }

    fn problem(&mut self, what: &str) -> String {
        self.wrong.get_or_insert_with(|| (self.at, what.to_owned()));
        format!("{what} (at byte {})", self.at)
    }

    /// The same with the place apart from the words.
    fn problem_apart(&mut self) -> (usize, String) {
        self.wrong.take().unwrap_or_default()
    }

    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    fn space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\r' | b'\n')) {
            self.at += 1;
        }
    }

    /// Steps over this symbol, if it is next.
    fn skip(&mut self, symbol: u8) -> bool {
        self.space();
        let found = self.peek() == Some(symbol);
        self.at += usize::from(found);
        found
    }

    fn value(&mut self, depth: usize) -> Result<Json, String> {
        if depth > DEEPEST {
            return Err(self.problem("too many lists inside each other"));
        }
        self.space();
        let at = self.at;
        self.note(at);
        self.inner_value(depth)
    }

    fn note(&mut self, at: usize) {
        if let Some(places) = &mut self.places {
            places.push(at);
        }
    }

    fn inner_value(&mut self, depth: usize) -> Result<Json, String> {
        match self.peek() {
            Some(b'"') => Ok(Json::Text(self.string()?)),
            Some(b'[') => {
                self.at += 1;
                let mut items = Vec::new();
                if self.skip(b']') {
                    return Ok(Json::List(items));
                }
                loop {
                    items.push(self.value(depth + 1)?);
                    if self.skip(b']') {
                        return Ok(Json::List(items));
                    }
                    if !self.skip(b',') {
                        return Err(self.problem("expected ',' or ']'"));
                    }
                }
            }
            Some(b'{') => {
                self.at += 1;
                let mut entries = Vec::new();
                if self.skip(b'}') {
                    return Ok(Json::Map(entries));
                }
                loop {
                    self.space();
                    let at = self.at;
                    let name = self.string()?;
                    if !self.skip(b':') {
                        return Err(self.problem("expected ':'"));
                    }
                    let number = self.places.as_ref().map(Vec::len);
                    entries.push((name, self.value(depth + 1)?));
                    if let (Some(places), Some(number)) = (&mut self.places, number) {
                        places[number] = at;
                    }
                    if self.skip(b'}') {
                        return Ok(Json::Map(entries));
                    }
                    if !self.skip(b',') {
                        return Err(self.problem("expected ',' or '}'"));
                    }
                }
            }
            Some(b'-' | b'0'..=b'9') => {
                let rest = &self.text[self.at..];
                let is_part = |c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '.' | 'e' | 'E');
                let number = rest[..rest.find(|c| !is_part(c)).unwrap_or(rest.len())].to_owned();
                let value = number.parse().map_err(|_| self.problem("not a number"))?;
                self.at += number.len();
                Ok(Json::Number(value))
            }
            _ => {
                for (word, value) in [("null", Json::Null), ("true", Json::Bool(true)), ("false", Json::Bool(false))] {
                    if self.text[self.at..].starts_with(word) {
                        self.at += word.len();
                        return Ok(value);
                    }
                }
                Err(self.problem("expected a value"))
            }
        }
    }

    fn string(&mut self) -> Result<String, String> {
        if self.peek() != Some(b'"') {
            return Err(self.problem("expected '\"'"));
        }
        self.at += 1;
        let mut out = String::new();
        loop {
            let rest = &self.text[self.at..];
            let Some(end) = rest.find(['"', '\\']) else { return Err(self.problem("a text that never ends")) };
            out.push_str(&rest[..end]);
            self.at += end + 1;
            if rest.as_bytes()[end] == b'"' {
                return Ok(out);
            }
            let escape = self.peek();
            self.at += 1;
            out.push(match escape {
                Some(c @ (b'"' | b'\\' | b'/')) => c.into(),
                Some(b'b') => '\u{8}',
                Some(b'f') => '\u{c}',
                Some(b'n') => '\n',
                Some(b'r') => '\r',
                Some(b't') => '\t',
                Some(b'u') => self.unicode()?,
                _ => {
                    self.at -= 1;
                    return Err(self.problem("an unknown escape"));
                }
            });
        }
    }

    fn unicode(&mut self) -> Result<char, String> {
        let first = self.hex()?;
        // Letters outside the first 65,536 are written as two halves.
        if (0xd800..0xdc00).contains(&first) && self.text[self.at..].starts_with("\\u") {
            let before = self.at;
            self.at += 2;
            let second = self.hex()?;
            if (0xdc00..0xe000).contains(&second) {
                let code = 0x10000 + ((first - 0xd800) << 10) + (second - 0xdc00);
                return Ok(char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER));
            }
            self.at = before;
        }
        Ok(char::from_u32(first).unwrap_or(char::REPLACEMENT_CHARACTER))
    }

    fn hex(&mut self) -> Result<u32, String> {
        let digits = self.text.get(self.at..self.at + 4).filter(|text| text.bytes().all(|b| b.is_ascii_hexdigit()));
        let code = digits.and_then(|digits| u32::from_str_radix(digits, 16).ok());
        let Some(code) = code else { return Err(self.problem("expected four hexadecimal digits")) };
        self.at += 4;
        Ok(code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes() {
        for text in [
            "null",
            "[true,false,null]",
            "[-1.5,0,120]",
            r#"{"a":[],"b":{},"c":"x"}"#,
            r#""quote \" slash \\ line \u000a é 😀""#,
        ] {
            assert_eq!(Json::parse(text).expect(text).to_string(), text);
        }
        let text = Json::parse(r#" { "a" : "\n\t\/\u00e9\ud83d\ude00" , "a" : 2 } "#).expect("valid");
        assert_eq!(text.get("a").and_then(Json::text), Some("\n\t/é😀"));
        assert_eq!(Json::parse("1e3").expect("valid").index(), Some(1000));
        assert_eq!(Json::parse("1.5").expect("valid").index(), None);
    }

    #[test]
    fn says_where_each_value_is() {
        let text = "{\n \"a\": [1, {\"b\": null}],\n \"c\" : 2 }";
        let (value, places) = Json::parse_with_places(text).expect("valid");
        assert_eq!(places.len(), value.len());
        let at = |place: usize| &text[places[place]..];
        assert!(at(1).starts_with("\"a\""));
        assert!(at(2).starts_with('1'));
        assert!(at(3).starts_with("{\"b\""));
        assert!(at(4).starts_with("\"b\""));
        assert!(at(5).starts_with("\"c\""));
        assert_eq!(Json::parse_with_places("[1,\n 2 3]"), Err((7, "expected ',' or ']'".into())));
        assert_eq!(Json::parse_with_places("[] x"), Err((3, "more text after the end".into())));
    }

    #[test]
    fn refuses_what_is_not_json() {
        let deep = "[".repeat(100_000);
        for text in [
            "",
            "nul",
            "[1",
            "[1,]",
            "{1:2}",
            r#"{"a" 1}"#,
            r#""abc"#,
            r#""\x""#,
            r#""\u12"#,
            r#""\u12é4""#,
            "1 2",
            "--1",
            "\"\\",
            &deep,
        ] {
            assert!(Json::parse(text).is_err(), "{:.20}", text);
        }
        // Half a letter is replaced, not refused: Studio may cut a name anywhere.
        assert_eq!(Json::parse(r#""\ud83d!""#), Ok("\u{fffd}!".into()));
    }
}
