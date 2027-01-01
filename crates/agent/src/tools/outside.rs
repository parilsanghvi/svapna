//! The marks around a server's text (V2.6 MCP3 O1, O2): a random word per block, so a text can't close its own mark.

/// A word for one block that its text doesn't hold.
#[must_use]
pub fn word_for(text: &str) -> String {
    loop {
        let word = uuid::Uuid::now_v7().simple().to_string()[20..].to_owned();
        if !text.contains(&word) {
            return word;
        }
    }
}

/// The text between its marks, then svapna's own sentence outside them.
#[must_use]
pub fn marked(text: &str, word: &str, note: Option<&str>) -> String {
    let block = format!("<outside-text {word}>\n{text}\n</outside-text {word}>");
    match note {
        Some(note) => format!("{block}\n{note}"),
        None => block,
    }
}

/// The same text with `stub` in place of what stands between each pair of marks; `None` when it has no marks.
#[must_use]
pub fn shortened(text: &str, stub: &str) -> Option<String> {
    const OPEN: &str = "<outside-text ";
    let mut out = String::new();
    let mut rest = text;
    let mut found = false;
    while let Some((before, after)) = rest.split_once(OPEN) {
        let Some((word, inside)) = after.split_once(">\n") else {
            break;
        };
        let end = format!("\n</outside-text {word}>");
        let Some((_, after)) = inside.split_once(&end) else {
            break;
        };
        out.push_str(before);
        out.push_str(&marked(stub, word, None));
        rest = after;
        found = true;
    }
    out.push_str(rest);
    found.then_some(out)
}
