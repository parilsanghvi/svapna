//! The rules a second time, as simply as they can be written, from d4-reading-chats.md and the layout in its test cases, and never from the code.

use std::ops::Range;

use svapna_dream::reading::{Citation, Piece};
use svapna_dream::{Label, Origin};

use crate::talk::{Ended, Script, Turn};

const QUESTION: [char; 3] = ['?', '\u{FF1F}', '\u{61F}'];
const LINE_ENDS: [char; 6] = ['\r', '\u{B}', '\u{C}', '\u{85}', '\u{2028}', '\u{2029}'];

/// The lines of a text; a CR LF is one end (IN2).
pub fn split(text: &str) -> Vec<String> {
    let text = text.replace("\r\n", "\n").replace(LINE_ENDS, "\n");
    text.split('\n').map(str::to_owned).collect()
}

fn is_quoted(line: &str) -> bool {
    line.trim_start().starts_with('>')
}

/// The text without its lines that start with `>`.
pub fn own_text(text: &str) -> String {
    let mut lines = split(text);
    lines.retain(|line| !is_quoted(line));
    lines.join("\n")
}

/// The words of a text outside its `>` lines, without the signs around them, in lower case.
fn bare_words(text: &str) -> Vec<String> {
    let own = own_text(text);
    let trimmed = own
        .split_whitespace()
        .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()));
    trimmed.map(str::to_lowercase).collect()
}

fn count(typed: &[&str]) -> usize {
    let own = |text: &&str| own_text(text).split_whitespace().count();
    typed.iter().map(own).sum()
}

/// OUT8.
pub fn is_bare_no(typed: &[&str]) -> bool {
    let words: Vec<String> = typed.iter().flat_map(|text| bare_words(text)).collect();
    let no = ["no", "nope", "nah", "stop", "wrong", ""];
    words.iter().all(|word| no.contains(&word.as_str()))
}

/// Whether the words are only yes with polite ones, or only yes with no (N1).
pub fn is_bare_yes(typed: &[&str]) -> bool {
    let polite = "yup alright sounds looks good great nice cool perfect lgtm please thanks thank you \
        that s proceed continue to me for works now";
    let own: Vec<String> = typed
        .iter()
        .map(|text| own_text(text).to_lowercase())
        .collect();
    let is_only = |others: &str| {
        let known = format!("yes yeah yep ok okay sure fine agreed go ahead do it {others}");
        let known: Vec<&str> = known.split_whitespace().collect();
        let mut words = own
            .iter()
            .flat_map(|text| text.split(|c: char| !c.is_alphanumeric()));
        words.all(|word| word.is_empty() || known.contains(&word))
    };
    is_only(polite) || is_only("no nope nah stop wrong")
}

/// Whether the words start with an assent or the label of an option (OUT5).
fn starts_with_assent(typed: &[&str]) -> bool {
    let words = typed.iter().flat_map(|text| bare_words(text));
    let words: Vec<String> = words.filter(|word| !word.is_empty()).collect();
    let one = ["yes", "yeah", "yep", "ok", "okay", "sure", "fine", "agreed"];
    let first = words.first().map_or_default(String::as_str);
    let second = words.get(1).map_or_default(String::as_str);
    if one.contains(&first) || matches!((first, second), ("go", "ahead") | ("do", "it")) {
        return true;
    }
    let is_number = !first.is_empty() && first.chars().all(char::is_numeric);
    let is_letter = first.chars().count() == 1 && first.chars().all(char::is_alphabetic);
    let own = typed.iter().map(|text| own_text(text)).collect::<Vec<_>>();
    let mut raw = own.iter().flat_map(|text| text.split_whitespace());
    let raw = raw.find(|word| word.contains(char::is_alphanumeric));
    let sign = raw.unwrap_or_default().ends_with(['.', ')', ':', ',']);
    (is_number || is_letter) && (sign || words.len() == 1)
}

/// Whose words a typed span holds, by what the agent said before it.
pub fn reply_or_typed(typed: &[&str], agent: Option<&str>) -> Origin {
    let words = count(typed);
    let is_reply = agent.is_some_and(|agent| {
        (words <= 8 && paragraphs(agent).iter().any(|(_, asks)| *asks))
            || (words <= 25 && starts_with_assent(typed))
            || is_bare_yes(typed)
    });
    if is_reply {
        Origin::Reply
    } else {
        Origin::Typed
    }
}

/// Whether a cited text is about a task: its facts, a record in it, or one of the user's after it that comes before the agent's first text in the next task (N4).
pub fn is_about(script: &Script, task: usize, source: &Source) -> bool {
    let turns: Vec<_> = script.walk().collect();
    let own = turns.iter().find(|(seq, ..)| *seq == source.seq);
    if own.expect("a record").1 == Some(task) {
        return true;
    }
    let of = |wanted: usize| {
        turns
            .iter()
            .filter(move |(_, task, _)| *task == Some(wanted))
    };
    let end = of(task).find(|(.., turn)| matches!(turn, Turn::Close(_)));
    let Some((end, ..)) = end else {
        return false;
    };
    let limit = of(task + 1).find(|(.., turn)| matches!(turn, Turn::Agent(_) | Turn::Close(_)));
    matches!(source.by, "typed" | "pasted")
        && source.seq > *end
        && limit.is_none_or(|(limit, ..)| source.seq < *limit)
}

/// A line without its code in backticks; a run of them is closed by the next one of the same length.
fn without_code(line: &str) -> String {
    let (mut rest, mut prose) = (line, String::new());
    while let Some(at) = rest.find('`') {
        prose.push_str(&rest[..at]);
        rest = &rest[at..];
        let sign = &rest[..rest.len() - rest.trim_start_matches('`').len()];
        rest = &rest[sign.len()..];
        let is_end = |(at, _): &(usize, &str)| {
            !rest[..*at].ends_with('`') && !rest[at + sign.len()..].starts_with('`')
        };
        if let Some((end, _)) = rest.match_indices(sign).find(is_end) {
            rest = &rest[end + sign.len()..];
            prose.push('x');
        }
    }
    prose + rest
}

/// Whether a line outside a fence asks; the last sign of a link belongs to the sentence, also before closing marks.
fn asks(line: &str) -> bool {
    let prose = without_code(line);
    let mut words = prose.split_whitespace();
    words.any(|word| {
        if word.contains("://") {
            let is_mark = |c: char| !c.is_alphanumeric() && !QUESTION.contains(&c);
            word.trim_end_matches(is_mark).ends_with(QUESTION)
        } else {
            word.contains(QUESTION)
        }
    })
}

/// The paragraphs of an agent's text, each with whether it asks outside code and links (OUT5).
fn paragraphs(agent: &str) -> Vec<(String, bool)> {
    // One sign stands for a CR LF while the lines are cut, so that both of its characters come back.
    let text = agent.replace("\r\n", "\u{E000}");
    let is_end = |c: char| matches!(c, '\n' | '\u{E000}') || LINE_ENDS.contains(&c);
    let mut texts = vec![(String::new(), false)];
    let mut fence: Option<String> = None;
    for whole in text.split_inclusive(is_end) {
        let line = whole.trim_end_matches(is_end).trim();
        let sign = |c: char| line[..line.len() - line.trim_start_matches(c).len()].to_owned();
        let own = if line.starts_with('~') {
            sign('~')
        } else {
            sign('`')
        };
        let is_inline = own.starts_with('`') && line[own.len()..].contains('`');
        let is_fence = own.len() >= 3 && !is_inline;
        let mut is_code = true;
        match &fence {
            Some(open) => {
                if own.starts_with(open.as_str()) && own.len() == line.len() {
                    fence = None;
                }
            }
            None if is_fence => fence = Some(own),
            None => is_code = false,
        }
        if line.is_empty() {
            texts.push((String::new(), false));
        } else if let Some((open, does_ask)) = texts.last_mut() {
            open.push_str(whole);
            *does_ask |= !is_code && asks(line);
        }
    }
    texts.retain(|(text, _)| !text.is_empty());
    let whole = |text: String| text.trim_end_matches(is_end).replace('\u{E000}', "\r\n");
    texts
        .into_iter()
        .map(|(text, asks)| (whole(text), asks))
        .collect()
}

/// The question kept beside typed words (OUT5).
pub fn question(typed: &[&str], agent: Option<&str>) -> Option<String> {
    let agent = agent?;
    if count(typed) > 25 {
        return None;
    }
    let texts = paragraphs(agent);
    let asking = texts.iter().rfind(|(_, asks)| *asks);
    let (text, _) = asking.or(texts.last())?;
    let left = text.chars().count().saturating_sub(1_000);
    Some(text.chars().skip(left).collect())
}

/// The agent's last text before this `seq`.
pub fn agent_before(script: &Script, seq: u64) -> Option<&str> {
    let earlier = script.walk().take_while(|(at, ..)| *at < seq);
    let texts = earlier.filter_map(|(.., turn)| match turn {
        Turn::Agent(text) if !text.trim().is_empty() => Some(text.as_str()),
        _ => None,
    });
    texts.last()
}

/// The typed spans of a user message.
pub fn typed_of(spans: &[(String, String)]) -> Vec<&str> {
    let typed = spans.iter().filter(|(origin, _)| origin == "typed");
    typed.map(|(_, text)| text.as_str()).collect()
}

fn turn_of<'a>(script: &'a Script, cited: &Citation) -> &'a Turn {
    let found = script.walk().find(|(seq, ..)| *seq == cited.message);
    found.expect("a record of this chat").2
}

/// Whether every piece of the snippet stands in `text`.
fn holds(text: &str, cited: &Citation) -> bool {
    let mut texts = cited.snippet.0.iter().filter_map(|piece| match piece {
        Piece::Text(text) => Some(text.as_str()),
        Piece::LeftOut(_) => None,
    });
    texts.all(|piece| text.contains(piece))
}

/// R1: whether a citation names the span its words are in; 0 for anything but the user's own words.
pub fn is_in_its_span(script: &Script, cited: &Citation) -> bool {
    match turn_of(script, cited) {
        Turn::User(spans) => spans.get(cited.span).is_some_and(|(origin, text)| {
            let is_typed = matches!(cited.origin, Origin::Typed | Origin::Reply);
            holds(text, cited) && is_typed == (origin == "typed")
        }),
        _ => cited.span == 0,
    }
}

/// SPAN: the origin of a citation, from what was stored for the span its snippet is in.
pub fn origin_of(script: &Script, cited: &Citation) -> Origin {
    match turn_of(script, cited) {
        Turn::Agent(_) => Origin::Agent,
        Turn::Close(_) => Origin::Fact,
        Turn::User(spans) => {
            let own = spans.iter().filter(|(_, text)| holds(text, cited));
            let mut stored: Vec<&str> = own.map(|(origin, _)| origin.as_str()).collect();
            stored.dedup();
            // A text that was typed and pasted in one message can't tell which was cited.
            if stored.len() > 1 {
                return cited.origin;
            }
            if stored != ["typed"] {
                return Origin::Pasted;
            }
            reply_or_typed(&typed_of(spans), agent_before(script, cited.message))
        }
        other => panic!("nobody can cite {other:?}"),
    }
}

// OUT3

/// Whether a quote stands in a text, as far as the simple rule can say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Yes,
    No,
    /// A sign that may join two words is beside every place that fits.
    Unsure,
}

/// The characters of a span that are sent, by its origin (IN4).
pub fn sent(chars: usize, origin: &str) -> Vec<Range<usize>> {
    match origin {
        "typed" if chars > 6_000 => vec![0..3_000, chars - 3_000..chars],
        "pasted" => vec![0..chars.min(600)],
        "agent" => vec![chars.saturating_sub(1_500)..chars],
        _ => vec![0..chars],
    }
}

/// Each character that isn't white space, and one space for each run of white space; beside it, the piece that was sent it is in, none for one that may not be quoted.
fn squeezed(text: &str, sent: &[Range<usize>]) -> Vec<(char, Option<usize>)> {
    let chars: Vec<char> = text.chars().collect();
    let mut quoted = vec![false; chars.len()];
    let mut start = 0;
    for at in 0..=chars.len() {
        if at < chars.len() && chars[at] != '\n' && !LINE_ENDS.contains(&chars[at]) {
            continue;
        }
        let line: String = chars[start..at].iter().collect();
        quoted[start..at].fill(is_quoted(&line));
        start = at + 1;
    }
    let mut out: Vec<(char, Option<usize>)> = Vec::new();
    for (at, c) in chars.iter().enumerate() {
        let piece = sent.iter().position(|part| part.contains(&at));
        if c.is_whitespace() {
            match out.last_mut() {
                Some((' ', last)) if *last != piece => *last = None,
                Some((' ', _)) => {}
                _ => out.push((' ', piece)),
            }
        } else {
            out.push((*c, piece.filter(|_| !quoted[at])));
        }
    }
    out
}

/// OUT3 for one quote.
pub fn stands(text: &str, sent: &[Range<usize>], quote: &str) -> Look {
    let words: Vec<&str> = quote.split_whitespace().collect();
    let wanted: Vec<char> = words.join(" ").chars().collect();
    let text = squeezed(text, sent);
    if wanted.is_empty() || wanted.len() > text.len() {
        return Look::No;
    }
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let is_doubtful = |c: char| !c.is_ascii() || matches!(c, '-' | '\'');
    let mut look = Look::No;
    for (at, window) in text.windows(wanted.len()).enumerate() {
        let same = window.iter().map(|(c, _)| *c).eq(wanted.iter().copied());
        let piece = window[0].1;
        if !same || piece.is_none() || window.iter().any(|(_, own)| *own != piece) {
            continue;
        }
        let before = at.checked_sub(1).map(|at| text[at].0);
        let after = text.get(at + wanted.len()).map(|(c, _)| *c);
        let ends = [(wanted[0], before), (wanted[wanted.len() - 1], after)];
        if ends
            .iter()
            .any(|(own, next)| is_word(*own) && next.is_some_and(is_word))
        {
            continue;
        }
        let doubt = |c: Option<char>| c.is_some_and(is_doubtful);
        if ends
            .iter()
            .any(|(own, next)| doubt(Some(*own)) || doubt(*next))
        {
            look = Look::Unsure;
        } else {
            return Look::Yes;
        }
    }
    look
}

/// OUT2 for a quote's length.
pub fn has_length(quote: &str, span: &str) -> bool {
    let words = quote.split_whitespace().count();
    let is_whole = span.split_whitespace().eq(quote.split_whitespace());
    words > 0 && words <= 40 && quote.chars().count() <= 600 && (words >= 3 || is_whole)
}

/// Whether a command stands word for word in typed words outside `>` lines; a comma or a full stop may follow it, and backticks don't count (OUT7).
pub fn has_command(command: &str, span: &str) -> bool {
    let own = own_text(span);
    let words: Vec<&str> = own.split_whitespace().collect();
    let words: Vec<&str> = words
        .iter()
        .map(|word| word.trim_matches(['`', ',', '.']))
        .collect();
    let wanted: Vec<&str> = command.split_whitespace().collect();
    words.windows(wanted.len()).any(|own| own == wanted)
}

// The layout (IN9)

/// One piece of the text: its header, and its lines as a reader finds them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub head: String,
    pub rows: Vec<Row>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    /// A line of a text, without its `| `.
    Line(String),
    /// A line that svapna made.
    Cut(String),
}

/// Reads a text by its layout alone.
pub fn read(text: &str) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    if text.is_empty() {
        return blocks;
    }
    let body = text.strip_suffix('\n').expect("the last line has its end");
    for line in body.split('\n') {
        assert!(!line.contains(LINE_ENDS), "a line end inside {line:?}");
        let row = if let Some(line) = line.strip_prefix("| ") {
            Row::Line(line.to_owned())
        } else if line.starts_with("[... ") {
            Row::Cut(line.to_owned())
        } else {
            blocks.push(Block {
                head: line.to_owned(),
                rows: Vec::new(),
            });
            continue;
        };
        blocks.last_mut().expect("a header first").rows.push(row);
    }
    blocks
}

/// A number with commas.
fn commas(number: usize) -> String {
    if number < 1_000 {
        return number.to_string();
    }
    format!("{},{:03}", commas(number / 1_000), number % 1_000)
}

pub fn cut_mark(left: usize) -> String {
    format!("[... {} characters left out ...]", commas(left))
}

/// A text cut as its origin asks, line by line.
pub fn rows(text: &str, origin: &str) -> Vec<Row> {
    let chars: Vec<char> = text.chars().collect();
    let mut rows = Vec::new();
    let mut at = 0;
    for part in sent(chars.len(), origin) {
        if part.start > at {
            rows.push(Row::Cut(cut_mark(part.start - at)));
        }
        at = part.end;
        let kept: String = chars[part].iter().collect();
        rows.extend(split(&kept).into_iter().map(Row::Line));
    }
    if chars.len() > at {
        rows.push(Row::Cut(cut_mark(chars.len() - at)));
    }
    rows
}

fn camel(label: Label) -> String {
    let name = format!("{label:?}");
    name[..1].to_lowercase() + &name[1..]
}

/// The words and numbers of a facts line, without its commands.
pub fn facts_line(script: &Script, task: usize, ended: &Ended) -> String {
    let yes = |is: bool| if is { "yes" } else { "no" };
    let list = |ids: &[&str]| match ids {
        [] => "none".to_owned(),
        ids => ids.join(", "),
    };
    let seen = script.seen.get(&task).copied().unwrap_or_default();
    let stops = script.walk();
    let stops = stops.filter(|(_, of, turn)| *of == Some(task) && matches!(turn, Turn::Stop));
    let twice = ended.failing.iter().filter(|(_, times)| *times > 1).count();
    format!(
        "label: {}; gate runs: {}; gate runs that failed: {}; loop guard stops: {}; discarded: {}; kept back: {}; undone: {}; files changed: {}; memories shown: {}; opened: {}; declared: {}; commands that failed twice or more: {twice}",
        camel(ended.label),
        ended.runs,
        ended.failed,
        stops.count(),
        yes(ended.label == Label::Discarded),
        yes(ended.kept),
        yes(ended.undone),
        ended.files,
        list(seen.shown),
        list(seen.opened),
        list(seen.declared),
    )
}

/// `a` to `z`, then `aa`.
fn letter(at: usize) -> String {
    let one = |at: usize| char::from(b'a' + u8::try_from(at).expect("a letter")).to_string();
    if at < 26 {
        one(at)
    } else {
        one(at / 26 - 1) + &one(at % 26)
    }
}

/// The messages and facts of the whole chat as the layout asks; the facts' commands are left to the caller.
pub fn blocks(script: &Script) -> Vec<Block> {
    let blocks = numbered(script).into_iter();
    blocks.map(|(_, block)| block).collect()
}

/// A block that may be cited: its record's `seq`, its origin, and the text a quote is looked for in.
#[derive(Debug, Clone)]
pub struct Source {
    pub seq: u64,
    pub by: &'static str,
    pub text: String,
}

/// The same, each with what it stands for.
pub fn numbered(script: &Script) -> Vec<(Source, Block)> {
    let turns: Vec<_> = script.walk().collect();
    let mut wanted = Vec::new();
    for (at, (_, task, turn)) in turns.iter().enumerate() {
        let is_end = matches!(turn, Turn::Close(_));
        if !is_end && !matches!(turn, Turn::User(_)) {
            continue;
        }
        let before = turns[..at].iter().rposition(|(_, of, turn)| {
            matches!(turn, Turn::Agent(text) if !text.trim().is_empty()) && (!is_end || of == task)
        });
        wanted.extend(before);
    }
    let (mut messages, mut facts) = (0, 0);
    let mut blocks = Vec::new();
    for (at, (seq, task, turn)) in turns.iter().enumerate() {
        let mut add = |by: &'static str, text: &str, head: String, rows: Vec<Row>| {
            let source = Source {
                seq: *seq,
                by,
                text: text.to_owned(),
            };
            blocks.push((source, Block { head, rows }));
        };
        match turn {
            Turn::Agent(text) if wanted.contains(&at) => {
                messages += 1;
                add(
                    "agent",
                    text,
                    format!("[m{messages} | the agent]"),
                    rows(text, "agent"),
                );
            }
            Turn::User(spans) => {
                messages += 1;
                for (at, (origin, text)) in spans.iter().enumerate() {
                    let by = if origin == "typed" { "typed" } else { "pasted" };
                    let end = match spans.len() {
                        1 => String::new(),
                        _ => letter(at),
                    };
                    add(
                        by,
                        text,
                        format!("[m{messages}{end} | {by} by the user]"),
                        rows(text, by),
                    );
                }
            }
            Turn::Close(ended) => {
                facts += 1;
                let line = facts_line(script, task.expect("a task"), ended);
                add(
                    "facts",
                    &line.clone(),
                    format!("[f{facts} | facts from svapna]"),
                    vec![Row::Line(line)],
                );
            }
            _ => {}
        }
    }
    blocks
}
