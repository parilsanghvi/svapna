//! Raw-text reading of a whole shell command (R4, W6, W7): segments and tokens.

use std::borrow::Cow;

use crate::path::is_sep;

/// Removes line continuations, as bash does before reading words.
pub(crate) fn without_continuations(text: &str) -> Cow<'_, str> {
    if text.contains("\\\n") || text.contains("\\\r\n") {
        Cow::Owned(text.replace("\\\r\n", "").replace("\\\n", ""))
    } else {
        Cow::Borrowed(text)
    }
}

/// Segments split at `;`, `&`, `|`, newlines, parentheses and backticks; tokens at whitespace, quotes, `<` and `>`.
pub(crate) fn segments(text: &str) -> Vec<Vec<&str>> {
    text.split([';', '&', '|', '\n', '(', ')', '`'])
        .map(|seg| {
            seg.split(|c: char| c.is_whitespace() || matches!(c, '\'' | '"' | '<' | '>'))
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
        })
        .filter(|tokens| !tokens.is_empty())
        .collect()
}

/// The pieces of a token R4 and A5 read: the token, without a leading `\` before `$` or `~`, and its parts split at `=`, `@`, `,` and `:`.
pub(crate) fn pieces(token: &str) -> Vec<&str> {
    let mut out = vec![token];
    if let Some(unescaped) = token.strip_prefix('\\')
        && unescaped.starts_with(['$', '~'])
    {
        out.push(unescaped);
    }
    if token.contains(['=', '@', ',', ':']) {
        out.extend(
            token
                .split(['=', '@', ',', ':'])
                .filter(|p| !p.is_empty() && *p != token),
        );
    }
    out
}

/// Every separator-split component of every piece of a token, for name checks.
pub(crate) fn components(token: &str) -> Vec<&str> {
    pieces(token)
        .into_iter()
        .flat_map(|p| p.split(is_sep))
        .filter(|c| !c.is_empty())
        .collect()
}
