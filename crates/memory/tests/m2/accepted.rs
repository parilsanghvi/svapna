//! Trees earlier builds accepted, which every later build must accept too (T-M2-13).

use std::path::Path;

use serde_json::Value;
use svapna_memory::{MemoryPath, MemoryView, render_entry, render_open};

use crate::build::*;
use crate::judge::*;

struct Accepted {
    name: String,
    tree: Files,
    /// By view, then by file: the lengths of the entry line and of the open output.
    lengths: Value,
}

fn accepted() -> Vec<Accepted> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/accepted");
    let mut all = Vec::new();
    for entry in std::fs::read_dir(dir).expect("the accepted trees") {
        let path = entry.expect("an entry").path();
        let text = std::fs::read_to_string(&path).expect("a tree");
        let mut tree: Value = serde_json::from_str(&text).expect("json");
        let mut files = Files::default();
        for (at, text) in tree["files"].as_object().expect("files") {
            let at = MemoryPath::parse(at).expect("a memory path");
            files.0.insert(at, text.as_str().expect("text").into());
        }
        all.push(Accepted {
            name: path
                .file_name()
                .expect("a name")
                .to_string_lossy()
                .into_owned(),
            tree: files,
            lengths: tree["lengths"].take(),
        });
    }
    all.sort_by(|a, b| a.name.cmp(&b.name));
    all
}

#[test]
fn t13_what_was_accepted_still_is() {
    let all = accepted();
    let names: Vec<_> = all.iter().map(|one| one.name.as_str()).collect();
    for first in ["at-the-caps.json", "every-feature.json"] {
        assert!(names.contains(&first), "{names:?}");
    }
    for Accepted {
        name,
        tree,
        lengths,
    } in all
    {
        assert_eq!(found(&tree), Vec::<String>::new(), "{name}");
        let mut count = 0;
        for (scope, nodes) in lengths.as_object().expect("views") {
            let project = (scope != "user").then(|| project_id(scope));
            let view = MemoryView::build(&tree.view(), project.as_ref()).expect("a view");
            for (at, sizes) in nodes.as_object().expect("nodes") {
                let node = tree.node(at);
                let now = [render_entry(&node).len(), render_open(&view, &node).len()];
                for (now, was) in now.iter().zip(sizes.as_array().expect("two sizes")) {
                    let was = was.as_u64().expect("a size");
                    assert!(*now as u64 <= was, "{name} {scope} {at}: {now} over {was}");
                }
                count += 1;
            }
        }
        assert!(count > 5, "{name} has sizes");
    }
}
