//! The one text form of node headers and tombstones (M1 F1, F7): a writer, and a reader loose enough to say where another form differs.

use std::fmt::Write as _;
use std::time::SystemTime;

use svapna_store::rfc3339_utc;

/// A closed list of words, each with its text in the file.
macro_rules! words {
    ($(#[$meta:meta])* $name:ident { $($(#[$doc:meta])* $variant:ident = $text:literal,)+ }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum $name {
            $($(#[$doc])* $variant,)+
        }

        impl $name {
            /// The word itself.
            #[must_use]
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text,)+
                }
            }

            /// The value a word names.
            #[must_use]
            pub fn parse(word: &str) -> Option<Self> {
                match word {
                    $($text => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

/// The version of a file's format, its `v` (V2.5 D3 FM1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Format {
    /// What V2.4 writes and reads.
    One,
    /// What a dream's kinds, sources and keys need.
    Two,
}

impl Format {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::One => "1",
            Self::Two => "2",
        }
    }
}

/// A real UTC date, `YYYY-MM-DD` (F5).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date(String);

impl Date {
    /// Validates a date; 30 February is refused (Z19).
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let number = |from: usize, len: usize| -> Option<u32> {
            let digits = text.get(from..from + len)?;
            let all = digits.bytes().all(|b| b.is_ascii_digit());
            all.then(|| digits.parse().ok()).flatten()
        };
        let bytes = text.as_bytes();
        if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
            return None;
        }
        let (year, month, day) = (number(0, 4)?, number(5, 2)?, number(8, 2)?);
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let days = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if leap => 29,
            2 => 28,
            _ => return None,
        };
        (1..=days).contains(&day).then(|| Self(text.to_owned()))
    }

    /// The date as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A real UTC time to the second, `YYYY-MM-DDTHH:MM:SSZ` (F4).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Timestamp(String);

impl Timestamp {
    /// Validates a time; second 60 is refused (Z19).
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let (date, time) = text.split_once('T')?;
        Date::parse(date)?;
        let mut parts = time.strip_suffix('Z')?.split(':');
        for limit in [24, 60, 60] {
            let part = parts.next()?;
            let digits = part.len() == 2 && part.bytes().all(|b| b.is_ascii_digit());
            if !digits || part.parse::<u32>().ok()? >= limit {
                return None;
            }
        }
        parts.next().is_none().then(|| Self(text.to_owned()))
    }

    /// The second `at` falls in.
    #[must_use]
    pub fn at(at: SystemTime) -> Self {
        let mut text = rfc3339_utc(at);
        text.truncate(text.rfind('.').unwrap_or(text.len()));
        text.push('Z');
        Self(text)
    }

    /// The time as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Whether a header line `v = <digits>` names a version above 2, whatever else is wrong with the file (F1, R12).
pub(crate) fn is_newer(file: &[u8]) -> bool {
    let mut opened = false;
    for line in file.split(|b| *b == b'\n') {
        let line = line.trim_ascii_end();
        if line == b"+++" {
            if opened {
                return false;
            }
            opened = true;
        }
        if let Some(version) = line.strip_prefix(b"v = ")
            && version.iter().all(u8::is_ascii_digit)
            && above_two(version)
        {
            return true;
        }
    }
    false
}

/// Whether a decimal of any length is above 2.
fn above_two(digits: &[u8]) -> bool {
    let zeros = digits.iter().take_while(|b| **b == b'0').count();
    !matches!(&digits[zeros..], b"" | b"1" | b"2")
}

/// The first byte at which two texts differ; `None` when they are equal.
pub(crate) fn first_difference(a: &[u8], b: &[u8]) -> Option<usize> {
    let same = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    (a.len() != b.len() || same < a.len()).then_some(same)
}

/// A string as F7 writes it.
pub(crate) fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// An array as F7 writes it, of items already written.
pub(crate) fn list(items: impl IntoIterator<Item = String>) -> String {
    let items: Vec<String> = items.into_iter().collect();
    format!("[{}]", items.join(", "))
}

/// One header value.
#[derive(Debug)]
pub(crate) enum Value {
    Text(String),
    Integer(u64),
    Flag(bool),
    List(Vec<Item>),
}

/// One item of an array.
#[derive(Debug)]
pub(crate) enum Item {
    Text(String),
    Table(Fields),
}

/// A table's keys and values, taken out one by one; what is left at the end is unknown or repeated.
#[derive(Debug, Default)]
pub(crate) struct Fields(Vec<(String, Value)>);

impl Fields {
    fn take(&mut self, key: &str) -> Option<Value> {
        let at = self.0.iter().position(|(k, _)| k == key)?;
        Some(self.0.swap_remove(at).1)
    }

    /// `None` when the key is absent; a value that isn't text stays, so [`Fields::done`] refuses it.
    pub(crate) fn text(&mut self, key: &str) -> Option<String> {
        let found = self.0.iter_mut().enumerate().find(|(_, (k, _))| k == key);
        let (at, (_, Value::Text(text))) = found? else {
            return None;
        };
        let text = std::mem::take(text);
        self.0.swap_remove(at);
        Some(text)
    }

    pub(crate) fn flag(&mut self, key: &str) -> Option<bool> {
        match self.take(key)? {
            Value::Flag(flag) => Some(flag),
            _ => None,
        }
    }

    /// Takes `v`, which must be 1 or 2.
    pub(crate) fn version(&mut self) -> Option<Format> {
        match self.take("v")? {
            Value::Integer(1) => Some(Format::One),
            Value::Integer(2) => Some(Format::Two),
            _ => None,
        }
    }

    pub(crate) fn texts<T>(
        &mut self,
        key: &str,
        read: impl Fn(&str) -> Option<T>,
    ) -> Option<Vec<T>> {
        self.list(key)?
            .into_iter()
            .map(|item| match item {
                Item::Text(text) => read(&text),
                Item::Table(_) => None,
            })
            .collect()
    }

    pub(crate) fn tables<T>(
        &mut self,
        key: &str,
        read: impl Fn(Self) -> Option<T>,
    ) -> Option<Vec<T>> {
        self.list(key)?
            .into_iter()
            .map(|item| match item {
                Item::Table(fields) => read(fields),
                Item::Text(_) => None,
            })
            .collect()
    }

    fn list(&mut self, key: &str) -> Option<Vec<Item>> {
        match self.take(key)? {
            Value::List(items) => Some(items),
            _ => None,
        }
    }

    /// `None` when a key was unknown or repeated.
    pub(crate) fn done(self) -> Option<()> {
        self.0.is_empty().then_some(())
    }
}

/// A header's own keys, then each `[[evidence]]` table's.
#[derive(Debug, Default)]
pub(crate) struct Header {
    pub(crate) fields: Fields,
    pub(crate) evidence: Vec<Fields>,
}

/// Reads the TOML a header may use, in any order and spacing; nesting is fixed by the grammar, so nothing recurses.
pub(crate) fn scan(text: &str) -> Option<Header> {
    let mut scan = Scan { rest: text };
    let mut header = Header::default();
    loop {
        scan.blank_lines();
        if scan.rest.is_empty() {
            return Some(header);
        }
        if scan.eat("[[") {
            scan.spaces();
            if scan.key()? != "evidence" {
                return None;
            }
            scan.spaces();
            if !scan.eat("]]") {
                return None;
            }
            header.evidence.push(Fields::default());
        } else {
            let key = scan.assigned_key()?;
            let value = scan.value()?;
            let fields = header.evidence.last_mut().unwrap_or(&mut header.fields);
            fields.0.push((key, value));
        }
        scan.line_end()?;
    }
}

struct Scan<'a> {
    rest: &'a str,
}

impl<'a> Scan<'a> {
    fn eat(&mut self, token: &str) -> bool {
        match self.rest.strip_prefix(token) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }

    fn take_while(&mut self, keep: impl Fn(char) -> bool) -> &'a str {
        let end = self.rest.find(|c| !keep(c)).unwrap_or(self.rest.len());
        let (taken, rest) = self.rest.split_at(end);
        self.rest = rest;
        taken
    }

    fn spaces(&mut self) {
        self.take_while(|c| matches!(c, ' ' | '\t'));
    }

    fn spaces_and_comment(&mut self) {
        self.spaces();
        if self.rest.starts_with('#') {
            self.take_while(|c| c != '\n');
        }
    }

    fn blank_lines(&mut self) {
        self.spaces_and_comment();
        while self.eat("\n") {
            self.spaces_and_comment();
        }
    }

    fn line_end(&mut self) -> Option<()> {
        self.spaces_and_comment();
        (self.eat("\n") || self.rest.is_empty()).then_some(())
    }

    fn key(&mut self) -> Option<&'a str> {
        let key = self.take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'));
        (!key.is_empty()).then_some(key)
    }

    /// A key and its `=`.
    fn assigned_key(&mut self) -> Option<String> {
        let key = self.key()?;
        self.spaces();
        if !self.eat("=") {
            return None;
        }
        self.spaces();
        Some(key.to_owned())
    }

    fn value(&mut self) -> Option<Value> {
        if self.eat("\"") {
            self.string().map(Value::Text)
        } else if self.eat("[") {
            self.items().map(Value::List)
        } else if self.rest.starts_with(|c: char| c.is_ascii_digit()) {
            let digits = self.take_while(|c| c.is_ascii_digit());
            digits.parse().ok().map(Value::Integer)
        } else {
            match self.key()? {
                "true" => Some(Value::Flag(true)),
                "false" => Some(Value::Flag(false)),
                _ => None,
            }
        }
    }

    /// The rest of a basic string on one line, its opening quote taken.
    fn string(&mut self) -> Option<String> {
        let mut out = String::new();
        loop {
            out.push_str(self.take_while(|c| !matches!(c, '"' | '\\' | '\n')));
            if self.eat("\"") {
                return Some(out);
            }
            if !self.eat("\\") {
                return None;
            }
            let escape = self.rest.chars().next()?;
            self.rest = &self.rest[escape.len_utf8()..];
            out.push(match escape {
                'b' => '\u{8}',
                't' => '\t',
                'n' => '\n',
                'f' => '\u{c}',
                'r' => '\r',
                '"' | '\\' => escape,
                'u' => self.code(4)?,
                'U' => self.code(8)?,
                _ => return None,
            });
        }
    }

    fn code(&mut self, digits: usize) -> Option<char> {
        let (hex, rest) = self.rest.split_at_checked(digits)?;
        self.rest = rest;
        let all = hex.bytes().all(|b| b.is_ascii_hexdigit());
        all.then(|| u32::from_str_radix(hex, 16).ok())
            .flatten()
            .and_then(char::from_u32)
    }

    /// The rest of an array, its opening bracket taken.
    fn items(&mut self) -> Option<Vec<Item>> {
        let mut items = Vec::new();
        loop {
            self.blank_lines();
            if self.eat("]") {
                return Some(items);
            }
            items.push(if self.eat("\"") {
                Item::Text(self.string()?)
            } else if self.eat("{") {
                Item::Table(self.inline_table()?)
            } else {
                return None;
            });
            self.blank_lines();
            if !self.eat(",") && !self.rest.starts_with(']') {
                return None;
            }
        }
    }

    /// The rest of an inline table of strings, its opening brace taken.
    fn inline_table(&mut self) -> Option<Fields> {
        let mut fields = Fields::default();
        loop {
            self.spaces();
            if self.eat("}") {
                return Some(fields);
            }
            let key = self.assigned_key()?;
            if !self.eat("\"") {
                return None;
            }
            fields.0.push((key, Value::Text(self.string()?)));
            self.spaces();
            if !self.eat(",") && !self.rest.starts_with('}') {
                return None;
            }
        }
    }
}
