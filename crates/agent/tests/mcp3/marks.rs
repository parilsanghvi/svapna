//! svapna's marks around outside text, read by hand: each block's word with what it holds, and what stands outside every block.

const OPEN: &str = "<outside-text ";

/// The blocks of `text` as word and inside, and the rest of it.
#[track_caller]
pub fn blocks(text: &str) -> (Vec<(String, String)>, String) {
    let (mut found, mut rest) = (Vec::new(), String::new());
    let mut left = text;
    while let Some((before, after)) = left.split_once(OPEN) {
        let (word, after) = after.split_once(">\n").expect("the end of an open mark");
        assert!(
            word.len() >= 8 && word.bytes().all(|b| b.is_ascii_alphanumeric()),
            "no random word: {word:?}"
        );
        let end = format!("\n</outside-text {word}>");
        let (inside, after) = after.split_once(&end).expect("the mark that closes it");
        assert!(!inside.contains(word), "the word is in its own text");
        rest.push_str(before);
        found.push((word.to_owned(), inside.to_owned()));
        left = after;
    }
    rest.push_str(left);
    (found, rest)
}

/// What stands in a text's blocks, one after another, and what stands outside them.
#[track_caller]
pub fn inside_and_outside(text: &str) -> (String, String) {
    let (found, rest) = blocks(text);
    let inside: Vec<String> = found.into_iter().map(|(_, inside)| inside).collect();
    (inside.join("\n"), rest)
}
