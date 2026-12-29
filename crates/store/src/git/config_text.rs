//! The entries of a config file, read by git's own grammar (M1 G8).

/// One `key = value`: section and variable name in lower case, the subsection as written.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Entry {
    pub(super) key: Vec<u8>,
    /// `None` for a name with no `=`.
    pub(super) value: Option<Vec<u8>>,
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    eof: bool,
}

/// git's `isspace`.
fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\r')
}

fn is_key_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'-'
}

/// Every entry in order, or `None` where git would refuse the file.
pub(super) fn entries(bytes: &[u8]) -> Option<Vec<Entry>> {
    let mut r = Reader {
        bytes: bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes),
        at: 0,
        eof: false,
    };
    let mut out = Vec::new();
    let mut section = Vec::new();
    let mut comment = false;
    loop {
        let c = r.next();
        match c {
            b'\n' if r.eof => return Some(out),
            b'\n' => comment = false,
            _ if comment || is_space(c) => {}
            b'#' | b';' => comment = true,
            b'[' => {
                section = r.section()?;
                section.push(b'.');
            }
            _ if c.is_ascii_alphabetic() => {
                let mut key = section.clone();
                key.push(c.to_ascii_lowercase());
                out.push(r.entry(key)?);
            }
            _ => return None,
        }
    }
}

impl Reader<'_> {
    /// The next byte, with CRLF as one newline and a newline at the end.
    fn next(&mut self) -> u8 {
        let Some(&c) = self.bytes.get(self.at) else {
            self.eof = true;
            return b'\n';
        };
        self.at += 1;
        if c == b'\r' && self.bytes.get(self.at) == Some(&b'\n') {
            self.at += 1;
            return b'\n';
        }
        c
    }

    fn section(&mut self) -> Option<Vec<u8>> {
        let mut name = Vec::new();
        loop {
            let c = self.next();
            match c {
                _ if self.eof => return None,
                b']' => return (!name.is_empty()).then_some(name),
                _ if is_space(c) => return self.subsection(name, c),
                _ if is_key_char(c) || c == b'.' => name.push(c.to_ascii_lowercase()),
                _ => return None,
            }
        }
    }

    fn subsection(&mut self, mut name: Vec<u8>, mut c: u8) -> Option<Vec<u8>> {
        while is_space(c) {
            if c == b'\n' {
                return None;
            }
            c = self.next();
        }
        if c != b'"' {
            return None;
        }
        name.push(b'.');
        loop {
            let mut c = self.next();
            if c == b'"' {
                break;
            }
            if c == b'\\' {
                c = self.next();
            }
            if c == b'\n' {
                return None;
            }
            name.push(c);
        }
        (self.next() == b']').then_some(name)
    }

    fn entry(&mut self, mut key: Vec<u8>) -> Option<Entry> {
        let mut c = self.next();
        while is_key_char(c) {
            key.push(c.to_ascii_lowercase());
            c = self.next();
        }
        while matches!(c, b' ' | b'\t') {
            c = self.next();
        }
        let value = match c {
            b'\n' => None,
            b'=' => Some(self.value()?),
            _ => return None,
        };
        Some(Entry { key, value })
    }

    fn value(&mut self) -> Option<Vec<u8>> {
        let mut value = Vec::new();
        let (mut quoted, mut comment) = (false, false);
        // Where trailing space began; 0 is none, as in git.
        let mut trim = 0;
        loop {
            let c = self.next();
            if c == b'\n' {
                if quoted {
                    return None;
                }
                if trim > 0 {
                    value.truncate(trim);
                }
                return Some(value);
            }
            if comment {
                continue;
            }
            if is_space(c) && !quoted {
                if trim == 0 {
                    trim = value.len();
                }
                if !value.is_empty() {
                    value.push(c);
                }
                continue;
            }
            if !quoted && matches!(c, b';' | b'#') {
                comment = true;
                continue;
            }
            trim = 0;
            match c {
                b'"' => quoted = !quoted,
                b'\\' => match self.next() {
                    b'\n' => {}
                    b't' => value.push(b'\t'),
                    b'b' => value.push(8),
                    b'n' => value.push(b'\n'),
                    c @ (b'\\' | b'"') => value.push(c),
                    _ => return None,
                },
                _ => value.push(c),
            }
        }
    }
}
