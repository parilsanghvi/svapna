//! Bash words after quote removal (P3): known words carry their text, anything else is unknown.

/// One evaluated word.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Word {
    /// The word as written.
    pub(crate) raw: String,
    /// The text bash would pass, when known; partial otherwise.
    pub(crate) text: String,
    /// Whether it holds only literal text, `~`, `~/…` and the known variables (P3).
    pub(crate) known: bool,
    /// Whether it holds a command substitution.
    pub(crate) substitution: bool,
}

impl Word {
    /// The text when known, else the word as written.
    pub(crate) fn shown(&self) -> &str {
        if self.known { &self.text } else { &self.raw }
    }
}

/// The values of the variables a word may use (I4).
#[derive(Debug, Clone, Default)]
pub(crate) struct WordEnv {
    pub(crate) home: Option<String>,
    pub(crate) user_profile: Option<String>,
    pub(crate) tilde: Option<String>,
}

/// Whether `c` may continue a variable name.
fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Characters that make an unquoted expansion split or glob.
fn splits_or_globs(value: &str) -> bool {
    value
        .chars()
        .any(|c| c.is_whitespace() || matches!(c, '*' | '?' | '['))
}

/// More open braces than this in one word make it unknown.
const MOST_BRACES: usize = 64;

struct Evaluator<'a> {
    chars: Vec<char>,
    env: &'a WordEnv,
    out: String,
    known: bool,
    substitution: bool,
    braces: Vec<bool>,
    /// Every `{` so far, as bash looks for its `}`: how many later ones are open, and whether a comma or `..` came between them.
    lists: Vec<(usize, bool)>,
    /// Whether the word holds a comma; bash counts one in quotes too once `..` was found.
    comma: bool,
}

impl<'a> Evaluator<'a> {
    /// A known variable at `i` (pointing at `$`): its value and length; `None` if not one.
    fn known_var(&self, i: usize) -> Option<(Option<&'a str>, usize)> {
        let rest: String = self.chars[i..].iter().take(16).collect();
        let forms: [(&str, bool, bool); 4] = [
            ("${HOME}", true, false),
            ("${USERPROFILE}", false, false),
            ("$HOME", true, true),
            ("$USERPROFILE", false, true),
        ];
        for (form, home, bare) in forms {
            if rest.starts_with(form) {
                let len = form.chars().count();
                if bare && self.chars.get(i + len).is_some_and(|c| is_name_char(*c)) {
                    return None;
                }
                let env: &'a WordEnv = self.env;
                let value = if home {
                    env.home.as_deref()
                } else {
                    env.user_profile.as_deref()
                };
                return Some((value, len));
            }
        }
        None
    }

    /// A `$` that is not a known variable: the word is unknown.
    fn unknown_dollar(&mut self, i: usize) -> usize {
        self.known = false;
        if self.chars.get(i + 1) == Some(&'(') {
            self.substitution = true;
        }
        self.out.push('$');
        i + 1
    }

    /// Handles a `$` at `i`; returns the index after what it consumed.
    fn dollar(&mut self, i: usize, quoted: bool) -> usize {
        if let Some((value, len)) = self.known_var(i) {
            match value {
                Some(v) if quoted || !splits_or_globs(v) => self.out.push_str(v),
                _ => self.known = false,
            }
            return i + len;
        }
        self.unknown_dollar(i)
    }

    /// Reads double-quoted text starting after its `"`; returns the index after the closing `"`.
    fn double(&mut self, mut i: usize) -> usize {
        while i < self.chars.len() {
            match self.chars[i] {
                '"' => return i + 1,
                '\\' => match self.chars.get(i + 1) {
                    Some('\n') => i += 2,
                    Some(c @ ('$' | '`' | '"' | '\\')) => {
                        self.out.push(*c);
                        i += 2;
                    }
                    _ => {
                        self.out.push('\\');
                        i += 1;
                    }
                },
                '$' => i = self.dollar(i, true),
                '`' => {
                    self.known = false;
                    self.substitution = true;
                    i += 1;
                }
                c => {
                    self.out.push(c);
                    i += 1;
                }
            }
        }
        self.known = false;
        i
    }

    /// Reads ANSI-C quoted text starting after its `$'`; returns the index after the closing `'`.
    fn ansi_c(&mut self, start: usize) -> usize {
        let mut i = start;
        while i < self.chars.len() {
            match self.chars[i] {
                '\'' => return i + 1,
                '\\' => i = self.ansi_escape(i + 1),
                c => {
                    self.out.push(c);
                    i += 1;
                }
            }
        }
        self.known = false;
        i
    }

    /// Reads up to `max` digits of `radix` from `i`; returns the value and the index after them.
    fn digits(&self, i: usize, max: usize, radix: u32) -> (Option<u32>, usize) {
        let mut value: u32 = 0;
        let mut j = i;
        while j < self.chars.len() && j - i < max {
            let Some(d) = self.chars[j].to_digit(radix) else {
                break;
            };
            value = value.saturating_mul(radix).saturating_add(d);
            j += 1;
        }
        ((j > i).then_some(value), j)
    }

    /// Pushes a decoded code point; the word stays known only for one from 1 to 0x7f, which bash reads the same in every locale.
    fn push_code(&mut self, code: Option<u32>) {
        self.known &= code.is_some_and(|c| (1..0x80).contains(&c));
        self.out
            .extend(code.and_then(char::from_u32).filter(|c| *c != '\0'));
    }

    /// Decodes one escape after a backslash at `i - 1`; returns the index after it.
    fn ansi_escape(&mut self, i: usize) -> usize {
        let Some(&c) = self.chars.get(i) else {
            self.out.push('\\');
            return i;
        };
        let simple = match c {
            'a' => Some('\u{7}'),
            'b' => Some('\u{8}'),
            'e' | 'E' => Some('\u{1b}'),
            'f' => Some('\u{c}'),
            'n' => Some('\n'),
            'r' => Some('\r'),
            't' => Some('\t'),
            'v' => Some('\u{b}'),
            '\\' | '\'' | '"' | '?' => Some(c),
            _ => None,
        };
        if let Some(s) = simple {
            self.out.push(s);
            return i + 1;
        }
        match c {
            '0'..='7' => {
                let (code, next) = self.digits(i, 3, 8);
                self.push_code(code);
                next
            }
            'x' => {
                let (code, next) = self.digits(i + 1, 2, 16);
                self.push_code(code);
                next
            }
            'u' | 'U' => {
                let (code, next) = self.digits(i + 1, if c == 'u' { 4 } else { 8 }, 16);
                self.push_code(code);
                next
            }
            'c' => {
                self.known = false;
                i + 1
            }
            other => {
                self.out.push('\\');
                self.out.push(other);
                i + 1
            }
        }
    }
}

impl Evaluator<'_> {
    /// A single-quoted string starting after its `'`; returns the index after the closing `'`.
    fn single(&mut self, start: usize) -> usize {
        if let Some(close) = (start..self.chars.len()).find(|j| self.chars[*j] == '\'') {
            let text: String = self.chars[start..close].iter().collect();
            self.out.push_str(&text);
            close + 1
        } else {
            self.known = false;
            self.chars.len()
        }
    }

    /// A `~` at the start of the word: `~` and `~/…` are known, `~user` and the like are not.
    fn tilde(&mut self) -> usize {
        match self.chars.get(1) {
            None | Some('/') => match self.env.tilde.as_deref() {
                Some(t) => self.out.push_str(t),
                None => self.known = false,
            },
            Some(_) => {
                self.known = false;
                self.out.push('~');
            }
        }
        1
    }

    /// Follows bash's own search for a list: a `{` ends at the first `}` after a comma or `..` with nothing else open, also past other `}`.
    fn list(&mut self, i: usize, c: char) {
        let ends = |(open, parted): &(usize, bool)| *open == 0 && *parted;
        let is_range = self.chars.get(i + 1) == Some(&'.');
        match c {
            '{' if self.lists.len() == MOST_BRACES => self.known = false,
            '{' => {
                self.lists.iter_mut().for_each(|(open, _)| *open += 1);
                if i > 0 || self.chars.get(1) != Some(&'}') {
                    self.lists.push((0, false));
                }
            }
            ',' | '.' if c == ',' || is_range => self
                .lists
                .iter_mut()
                .for_each(|(open, parted)| *parted |= *open == 0),
            '}' if self.comma && self.lists.iter().any(ends) => self.known = false,
            '}' => {
                for (open, _) in &mut self.lists {
                    *open = open.saturating_sub(1);
                }
            }
            _ => {}
        }
    }

    /// Tracks brace expansion (`{a,b}`, `{1..3}`), which makes the word unknown.
    fn brace(&mut self, i: usize, c: char) {
        self.list(i, c);
        match c {
            '{' => self.braces.push(false),
            ',' => {
                if let Some(top) = self.braces.last_mut() {
                    *top = true;
                }
            }
            '.' => {
                if self.chars.get(i + 1) == Some(&'.')
                    && let Some(top) = self.braces.last_mut()
                {
                    *top = true;
                }
            }
            _ => {
                if self.braces.pop() == Some(true) {
                    self.known = false;
                }
            }
        }
        self.out.push(c);
    }

    /// Reads one unquoted element at `i`; returns the index after it.
    fn unquoted(&mut self, i: usize) -> usize {
        let c = self.chars[i];
        match c {
            '\\' => {
                match self.chars.get(i + 1) {
                    Some('\n') => {}
                    Some(next) => self.out.push(*next),
                    None => self.out.push('\\'),
                }
                i + 2
            }
            '\'' => self.single(i + 1),
            '"' => self.double(i + 1),
            '$' => match self.chars.get(i + 1) {
                Some('\'') => self.ansi_c(i + 2),
                Some('"') => self.double(i + 2),
                _ => self.dollar(i, false),
            },
            '`' => {
                self.known = false;
                self.substitution = true;
                self.out.push('`');
                i + 1
            }
            '~' if i == 0 => self.tilde(),
            '*' | '?' | '[' => {
                self.known = false;
                self.out.push(c);
                i + 1
            }
            '{' | ',' | '.' | '}' => {
                self.brace(i, c);
                i + 1
            }
            _ => {
                self.out.push(c);
                i + 1
            }
        }
    }
}

/// Evaluates one word as bash would pass it (P3); `C:\x` unquoted becomes `C:x`.
pub(crate) fn evaluate(raw: &str, env: &WordEnv) -> Word {
    let mut ev = Evaluator {
        chars: raw.chars().collect(),
        env,
        out: String::new(),
        known: true,
        substitution: false,
        braces: Vec::new(),
        lists: Vec::new(),
        comma: raw.contains(','),
    };
    let mut pos = 0;
    while pos < ev.chars.len() {
        pos = ev.unquoted(pos);
    }
    Word {
        raw: raw.to_owned(),
        text: ev.out,
        known: ev.known,
        substitution: ev.substitution,
    }
}
