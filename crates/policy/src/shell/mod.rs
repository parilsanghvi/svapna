//! Reading a bash command (P1 to P8): raw guards, then brush-parser behind svapna's own tree.

pub(crate) mod analyze;
pub(crate) mod tree;
pub(crate) mod word;

use std::panic::{AssertUnwindSafe, catch_unwind};

use brush_parser::{ParserOptions, Token};

use crate::context::EnvVars;
use crate::model::{ParseCause, ParseIssue};

/// Commands over this many characters are not parsed (P4).
pub(crate) const MAX_CHARS: usize = 100_000;
/// Nesting deeper than this is not parsed (P8).
const MAX_DEPTH: usize = 64;
/// More tokens than this are not parsed, which keeps judging within P8's time.
const MAX_TOKENS: usize = 5_000;

/// A parsed command: its tree when it could be read, and every cause found so far.
pub(crate) struct Parsed {
    pub(crate) script: Option<tree::Script>,
    pub(crate) issues: Vec<ParseIssue>,
}

/// A parse issue with no detail.
pub(crate) fn issue(cause: ParseCause) -> ParseIssue {
    ParseIssue {
        cause,
        detail: None,
        path_problem: None,
    }
}

/// Whether `c` is a Unicode bidirectional control character.
fn is_bidi_control(c: char) -> bool {
    matches!(
        c,
        '\u{200e}' | '\u{200f}' | '\u{061c}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
    )
}

/// The raw character checks of P4 (W14: a carriage return is a control character).
fn character_issues(text: &str, issues: &mut Vec<ParseIssue>) {
    if text
        .chars()
        .any(|c| c.is_ascii_control() && c != '\t' && c != '\n')
    {
        issues.push(issue(ParseCause::ControlCharacter));
    }
    if text.chars().any(is_bidi_control) {
        issues.push(issue(ParseCause::BidiControl));
    }
}

/// The P4 guard on top of the parse: `$(` or a backtick anywhere outside single quotes, comments included.
fn has_substitution_outside_single_quotes(text: &str) -> bool {
    #[derive(PartialEq)]
    enum State {
        Normal,
        Single,
        AnsiC,
        Double,
        Comment,
    }
    let chars: Vec<char> = text.chars().collect();
    let mut state = State::Normal;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        let word_start = i == 0
            || chars[i - 1].is_whitespace()
            || matches!(chars[i - 1], ';' | '&' | '|' | '(' | ')' | '<' | '>');
        match state {
            State::Normal => match c {
                '\\' => i += 1,
                '\'' => state = State::Single,
                '"' => state = State::Double,
                '$' if next == Some('\'') => {
                    state = State::AnsiC;
                    i += 1;
                }
                '$' if next == Some('(') => return true,
                '`' => return true,
                '#' if word_start => state = State::Comment,
                _ => {}
            },
            State::Single => {
                if c == '\'' {
                    state = State::Normal;
                }
            }
            State::AnsiC => match c {
                '\\' => i += 1,
                '\'' => state = State::Normal,
                _ => {}
            },
            State::Double => match c {
                '\\' => i += 1,
                '"' => state = State::Normal,
                '$' if next == Some('(') => return true,
                '`' => return true,
                _ => {}
            },
            State::Comment => match c {
                '\n' => state = State::Normal,
                '$' if next == Some('(') => return true,
                '`' => return true,
                _ => {}
            },
        }
        i += 1;
    }
    false
}

/// A frame of nesting the parser recurses into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Frame {
    Paren,
    Group,
    Test,
    TestOp,
    If,
    Case,
    Loop,
    Lasting,
}

/// The deepest nesting the parser would recurse into, from the tokens; overcounts rather than under.
fn nesting_depth(tokens: &[Token]) -> usize {
    let mut stack: Vec<Frame> = Vec::new();
    let mut deepest = 0;
    let mut command_start = true;
    for token in tokens {
        let in_test = stack.contains(&Frame::Test);
        match token {
            Token::Operator(op, _) => {
                match op.as_str() {
                    "(" => stack.push(Frame::Paren),
                    ")" => {
                        if stack.last() == Some(&Frame::Paren) {
                            stack.pop();
                        }
                    }
                    "&&" | "||" if in_test => stack.push(Frame::TestOp),
                    _ => {}
                }
                command_start = matches!(
                    op.as_str(),
                    "(" | ")" | ";" | "&" | "|" | "&&" | "||" | "\n" | ";;" | ";&" | ";;&" | "|&"
                );
            }
            Token::Word(w, _) => {
                let mut next_start = false;
                match w.as_str() {
                    "[[" => stack.push(Frame::Test),
                    "]]" => {
                        if in_test {
                            while let Some(f) = stack.pop() {
                                if f == Frame::Test {
                                    break;
                                }
                            }
                        }
                    }
                    "!" if in_test => stack.push(Frame::TestOp),
                    "{" => {
                        stack.push(Frame::Group);
                        next_start = true;
                    }
                    "}" => {
                        if command_start && stack.last() == Some(&Frame::Group) {
                            stack.pop();
                        }
                    }
                    "if" | "while" | "until" => {
                        stack.push(if w == "if" { Frame::If } else { Frame::Loop });
                        next_start = true;
                    }
                    "for" | "select" => stack.push(Frame::Loop),
                    "case" => stack.push(Frame::Case),
                    "coproc" => {
                        stack.push(Frame::Lasting);
                        next_start = true;
                    }
                    "function" => stack.push(Frame::Lasting),
                    "fi" | "esac" | "done" => {
                        let want = match w.as_str() {
                            "fi" => Frame::If,
                            "esac" => Frame::Case,
                            _ => Frame::Loop,
                        };
                        if command_start && stack.last() == Some(&want) {
                            stack.pop();
                        }
                    }
                    "then" | "do" | "else" | "elif" | "time" | "!" => next_start = true,
                    "in" => next_start = stack.last() == Some(&Frame::Case),
                    _ => {}
                }
                command_start = next_start;
            }
        }
        deepest = deepest.max(stack.len());
    }
    deepest
}

/// Whether a `((` holds a comment, a heredoc or, outside a `for` header, several commands, which bash reads another way than the parser.
fn is_unsure_in_double_parens(text: &str, tokens: &[Token]) -> bool {
    let mut depth = 0_usize;
    let mut before = 0;
    let mut is_for = false;
    for (i, token) in tokens.iter().enumerate() {
        let (Token::Operator(_, span) | Token::Word(_, span)) = token;
        let (start, end) = (span.start.byte_offset, span.end.byte_offset);
        let op = match token {
            Token::Operator(op, _) => op.as_str(),
            Token::Word(..) => "",
        };
        if depth > 0 {
            let skipped = text.get(before..if op == "\n" { end } else { start });
            let is_split = !is_for && matches!(op, ";" | "\n");
            if is_split || op.starts_with("<<") || skipped.is_none_or(|s| s.contains('#')) {
                return true;
            }
        }
        before = end;
        match op {
            "(" if depth > 0 => depth += 1,
            "(" if text.get(end..).is_some_and(|t| t.starts_with('(')) => {
                depth = 1;
                is_for = i > 0 && tokens[i - 1].to_str() == "for";
            }
            ")" => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    false
}

/// The `{name}` before a redirect, which bash sets to the stream's number.
fn redirect_name<'t>(text: &str, tokens: &'t [Token]) -> Option<&'t str> {
    tokens.windows(2).find_map(|pair| {
        let [Token::Word(word, at), Token::Operator(op, next)] = pair else {
            return None;
        };
        let name = word.strip_prefix('{')?.strip_suffix('}')?;
        let gap = text.get(at.end.byte_offset..next.start.byte_offset);
        let is_glued = gap.is_none_or(str::is_empty);
        let base = name.split('[').next()?;
        let is_name = base.starts_with(|c: char| c.is_alphabetic() || c == '_')
            && base.chars().all(|c| c.is_alphanumeric() || c == '_');
        (is_glued && is_name && op.starts_with(['<', '>'])).then_some(word.as_str())
    })
}

/// The parser options: bash, not POSIX or sh mode.
fn options() -> ParserOptions {
    ParserOptions::default()
}

/// Reads a bash command into svapna's tree, recording every P4 cause found on the way.
pub(crate) fn parse(text: &str) -> Parsed {
    let mut issues = Vec::new();
    if text.chars().count() > MAX_CHARS {
        issues.push(issue(ParseCause::TooLong));
        return Parsed {
            script: None,
            issues,
        };
    }
    character_issues(text, &mut issues);
    if has_substitution_outside_single_quotes(text) {
        issues.push(issue(ParseCause::CommandSubstitution));
    }
    let opts = options();
    let tokens = catch_unwind(AssertUnwindSafe(|| {
        brush_parser::uncached_tokenize_str(text, &opts.tokenizer_options())
    }));
    let Ok(Ok(tokens)) = tokens else {
        issues.push(issue(ParseCause::ParseError));
        return Parsed {
            script: None,
            issues,
        };
    };
    if tokens.len() > MAX_TOKENS {
        issues.push(issue(ParseCause::TooManyTokens));
        return Parsed {
            script: None,
            issues,
        };
    }
    if nesting_depth(&tokens) > MAX_DEPTH {
        issues.push(issue(ParseCause::TooDeep));
        return Parsed {
            script: None,
            issues,
        };
    }
    if is_unsure_in_double_parens(text, &tokens) {
        issues.push(issue(ParseCause::ParseError));
    }
    if let Some(name) = redirect_name(text, &tokens) {
        issues.push(ParseIssue {
            detail: Some(name.to_owned()),
            ..issue(ParseCause::Assignment)
        });
    }
    let program = catch_unwind(AssertUnwindSafe(|| {
        brush_parser::parse_tokens(&tokens, &opts)
    }));
    if let Ok(Ok(program)) = program {
        Parsed {
            script: Some(tree::from_program(&program)),
            issues,
        }
    } else {
        issues.push(issue(ParseCause::ParseError));
        Parsed {
            script: None,
            issues,
        }
    }
}

/// The words of a shell rule typed as command text (R3): `None` unless it is one plain simple command with every word known (P3).
#[must_use]
pub fn rule_words(text: &str, env: &EnvVars) -> Option<Vec<String>> {
    let parsed = parse(text);
    let script = parsed.script.filter(|_| parsed.issues.is_empty())?;
    let [item] = script.items.as_slice() else {
        return None;
    };
    let pipeline = &item.list.first;
    let [tree::Command::Simple(simple)] = pipeline.commands.as_slice() else {
        return None;
    };
    let plain = !item.background
        && item.list.rest.is_empty()
        && !pipeline.bang
        && pipeline.timed == tree::Timed::No
        && simple.assignments.is_empty()
        && simple.redirects.is_empty()
        && simple.substitutions.is_empty();
    if !plain {
        return None;
    }
    let env = word::WordEnv {
        home: env.home.clone(),
        user_profile: env.user_profile.clone(),
        tilde: env.home.clone().or_else(|| env.user_profile.clone()),
    };
    simple
        .words
        .iter()
        .map(|raw| {
            let word = word::evaluate(raw, &env);
            word.known.then_some(word.text)
        })
        .collect()
}
