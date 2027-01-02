//! T-B5-01: the rule for a chat's thinking level, on the table that the window's test reads too (b5 TL1).

use std::path::Path;

use serde_json::{Value, json};
use svapna_provider::levels::{has_level, level_of, thinking_of};

fn rows(all: &Value, of: &str) -> Vec<Value> {
    all[of].as_array().expect("rows").clone()
}

#[test]
fn t01_one_table_for_the_rule() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let file = root.join("app/src/tests/fixtures/thinking-levels.json");
    let text = std::fs::read_to_string(file).expect("the table");
    let all: Value = serde_json::from_str(&text).expect("JSON");
    let real = rows(&all, "real");
    let names = real.iter().map(|row| row["model"].as_str());
    let models: Vec<&str> = names.map(|name| name.expect("a model")).collect();

    let mut told = thinking_of(models.iter().copied().chain(["gemini-9-unlisted"]));
    told.sort_by_key(|one| models.iter().position(|model| *model == one.model));
    assert_eq!(json!(told), all["real"], "the table of models");

    let made = rows(&all, "made");
    let mut looked = 0;
    for row in rows(&all, "rows") {
        let model = row["model"].as_str().expect("a model");
        if made.iter().any(|one| one["model"] == model) {
            continue;
        }
        let level = level_of(model, row["pick"].as_str());
        assert_eq!(json!(level), row["level"], "{row}");
        assert!(level.is_none_or(|level| has_level(model, level)), "{row}");
        looked += 1;
    }
    assert!(looked > 15, "{looked} rows");
    assert!(!has_level("gemini-helium", "max"));
    assert!(!has_level("gemini-9-unlisted", "high"));
}
