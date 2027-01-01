//! A task book's fields as text, the same in the crash stand-in and in the tests (T-A3-82).

use std::fmt::Debug;

use serde_json::{Value, json};
use svapna_agent::auto::AutoBook;

fn each<T: Debug>(items: &[T]) -> Vec<String> {
    items.iter().map(|item| format!("{item:?}")).collect()
}

/// Every public field, each a list with one text per entry.
pub fn fields(book: &AutoBook) -> Value {
    let task = &book.current;
    json!({
        "pins": each(&book.pins),
        "messages": each(&task.messages),
        "earlier": each(&task.earlier),
        "denied": each(&task.denied),
        "sticky": each(&task.sticky),
        "allows": each(&task.allows),
        "denials": each(&task.denials),
        "blocks": each(&task.blocks),
    })
}
