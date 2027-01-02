//! T-USE-26 and 35: the words of each stop, typed here and not taken from the code.

use svapna_agent::limit::copy_of;
use svapna_provider::ProviderId;
use svapna_store::layout::usage_totals_path;
use svapna_store::{LimitUnit, NoRoom, Unreadable};

use crate::limited::*;

const TABLE: &str = "svapna can't read your daily limits in config.toml, so it makes no Gemini or Claude calls. Correct them in the file and start svapna again.";
const FILE: &str = "svapna can't read config.toml, so it can't tell whether you set a daily limit, and makes no Gemini or Claude calls. Correct the file and start svapna again.";

fn damaged(model: &str) -> String {
    let name = name(model);
    format!(
        "svapna can't read your daily limit for {name} in config.toml, so it makes no {name} calls. Set the limit again or clear it."
    )
}

/// The limits that were reached.
#[tokio::test]
async fn t26_a_limit_is_reached() {
    type Limits = [Option<u64>; 2];
    let rows: [(Limits, (u64, u64), (&str, u64), &str, &str); 6] = [
        ([Some(500), None], (500, 5), ("calls", 500), "call", "500"),
        (
            [Some(1_000_000), None],
            (1_000_000, 5),
            ("calls", 1_000_000),
            "call",
            "1,000,000",
        ),
        (
            [None, Some(2_000_000)],
            (5, 2_000_000),
            ("tokens", 2_000_000),
            "token",
            "2,000,000",
        ),
        ([Some(3), Some(30)], (3, 30), ("calls", 3), "call", "3"),
        ([Some(1), None], (1, 5), ("calls", 1), "call", "1"),
        ([None, Some(1)], (1, 5), ("tokens", 1), "token", "1"),
    ];
    for model in MODELS {
        for (limits, used, stop, unit, amount) in rows {
            let mut one = Limited::new("use26", model);
            one.others(model, used.0, used.1);
            one.lim(limits[0], limits[1]);
            let ran = one.goes(true).await;
            assert_eq!(ran.outcome, REACHED, "{model}, {limits:?}");
            stopped(&ran, 0, model, Some(stop), &words(model, unit, amount));
            assert_eq!(one.sent(), (0, 0, 0));
        }
    }
}

/// The limits that can't be kept.
#[tokio::test]
async fn t26_a_limit_cannot_be_read() {
    for model in MODELS {
        let key = if name(model) == "Gemini" {
            "gemini"
        } else {
            "claude"
        };
        let calls = format!("[daily_limits]\n{key}_calls = \"x\"\n{key}_tokens = 1\n");
        let meter = format!(
            "svapna can't read what it used today, so it can't keep your daily limit for {}. Finished steps are kept.",
            name(model)
        );
        let good = format!("[daily_limits]\n{key}_calls = 9\n");
        let rows = [
            (calls, damaged(model), false),
            ("daily_limits = 5\n".to_owned(), TABLE.to_owned(), false),
            ("[daily_limits\n".to_owned(), FILE.to_owned(), false),
            (good, meter, true),
        ];
        for (config, text, is_meter) in rows {
            let mut one = Limited::new("use26u", model);
            one.others(model, 1, 5);
            if is_meter {
                let provider = svapna_provider::provider_of(model).into();
                let totals = usage_totals_path(&home(one.rig()), provider);
                std::fs::remove_file(&totals).expect("the totals");
                std::fs::create_dir(&totals).expect("a folder in its place");
            }
            one.start_with(&config);
            let ran = one.goes(true).await;
            assert_eq!(ran.outcome, UNREADABLE, "{model}, {config}");
            stopped(&ran, 0, model, None, &text);
            assert_eq!(one.sent(), (0, 0, 0));
            for word in ["quota", "Google", "Pacific", "Console"] {
                assert!(!text.contains(word), "{text}");
            }
        }
    }
}

/// T-USE-35: a setup run can't go on, so its words differ where the others speak of finished steps.
#[test]
fn t35_the_words_of_a_setup_run() {
    for (provider, name) in [
        (ProviderId::Gemini, "Gemini"),
        (ProviderId::Claude, "Claude"),
    ] {
        let reached = |unit, limit| NoRoom::Reached {
            unit,
            limit,
            used: limit,
        };
        let setup = |why| copy_of(&why, provider, true);
        let then = "Run the setup again once the count has started over, or change the limit.";
        assert_eq!(
            setup(reached(LimitUnit::Calls, 2)),
            format!("You've reached your limit of 2 {name} calls for today. {then}")
        );
        assert_eq!(
            setup(reached(LimitUnit::Tokens, 2_000_000)),
            format!("You've reached your limit of 2,000,000 {name} tokens for today. {then}")
        );
        assert_eq!(setup(NoRoom::Unreadable(Unreadable::Limit)), {
            format!(
                "svapna can't read your daily limit for {name} in config.toml, so it makes no {name} calls. Set the limit again or clear it."
            )
        });
        assert_eq!(setup(NoRoom::Unreadable(Unreadable::Table)), TABLE);
        assert_eq!(setup(NoRoom::Unreadable(Unreadable::File)), FILE);
        assert_eq!(
            setup(NoRoom::Unreadable(Unreadable::Meter)),
            format!(
                "svapna can't read what it used today, so it can't keep your daily limit for {name}."
            )
        );
    }
}
