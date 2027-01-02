//! The limits in `config.toml`: damaged, unreadable, saved (T-USE-19 to 21, 60, 70).

use std::fs;

use svapna_store::{
    DailyLimit, LimitUnit, LimitsFile, NoDreamRoom, NoRoom, Provider, SaveLimitsError, Unreadable,
};

use crate::rig::{BOTH, Lab, ReadOnly, WAKE, change, other, used};

const CALLS: LimitUnit = LimitUnit::Calls;
const TOKENS: LimitUnit = LimitUnit::Tokens;

fn refusal(lab: &Lab, provider: Provider) -> Option<Unreadable> {
    match lab.asks(provider, 1) {
        Ok(()) => None,
        Err(NoRoom::Unreadable(why)) => Some(why),
        Err(why) => panic!("{why:?}"),
    }
}

fn key(provider: Provider, unit: LimitUnit) -> String {
    svapna_store::limit_key(provider, unit)
}

/// T-USE-20.
#[test]
fn t20_damaged_values() {
    for provider in BOTH {
        let name = provider.as_str();
        let for_both = [
            "0",
            "-1",
            "\"500\"",
            "5.0",
            "true",
            "[500]",
            "{ n = 5 }",
            "2027-01-05",
            "9223372036854775807",
        ];
        let rows = for_both
            .iter()
            .flat_map(|value| [(CALLS, *value), (TOKENS, *value)])
            .chain([(CALLS, "1000001"), (TOKENS, "10000000001")]);
        for (unit, value) in rows {
            let mut lab = Lab::new("use20");
            let key = key(provider, unit);
            let text = format!("[daily_limits]\n{key} = {value}\n");
            let warned = lab.start_with(&text);
            assert_eq!(warned, [Some(format!("daily_limits.{key}"))], "{value}");
            let limits = lab.store().daily_limits();
            assert_eq!(limits.file, LimitsFile::Ok);
            assert_eq!(limits.of(provider).of(unit), DailyLimit::Damaged);
            assert_eq!(refusal(&lab, provider), Some(Unreadable::Limit), "{value}");
            assert!(matches!(
                lab.store().look_for_dream(provider, used(1, 1)),
                Err(NoDreamRoom::Unreadable(Unreadable::Limit))
            ));
            assert_eq!(refusal(&lab, other(provider)), None);
            let value = (value.len() % 2 == 0).then_some(7);
            lab.save(&[change(provider, unit, value)]).expect("saved");
            assert_eq!(refusal(&lab, provider), None);
            assert_eq!(lab.start(), []);
        }
        for value in ["1", "1_000_000"] {
            let mut lab = Lab::new("use20b");
            let text = format!("[daily_limits]\n{name}_calls = {value}\n");
            assert_eq!(lab.start_with(&text), [], "{value}");
            assert_eq!(refusal(&lab, provider), None);
        }
        let mut lab = Lab::new("use20c");
        let text = format!("[daily_limits]\n{name}_calls = 0\n{name}_tokens = 1_000_000\n");
        lab.start_with(&text);
        assert_eq!(refusal(&lab, provider), Some(Unreadable::Limit));
        assert!(!lab.sends(provider, 1), "one damaged field is enough");
    }
}

/// T-USE-20: the rows about the table itself and its keys.
#[test]
fn t20_the_table_and_its_keys() {
    for text in ["daily_limits = 5\n", "daily_limits = []\n"] {
        let mut lab = Lab::new("use20d");
        assert_eq!(
            lab.start_with(text),
            [Some("daily_limits".to_owned())],
            "{text}"
        );
        for provider in BOTH {
            assert_eq!(refusal(&lab, provider), Some(Unreadable::Table));
            for value in [None, Some(5)] {
                let refused = lab.save(&[change(provider, CALLS, value)]);
                assert!(matches!(refused, Err(SaveLimitsError::Unreadable)));
            }
        }
        assert_eq!(fs::read_to_string(lab.config()).expect("the file"), text);
        lab.start_with("[daily_limits]\ngemini_calls = 1\n");
        assert!(lab.sends(Provider::Gemini, 1) && !lab.sends(Provider::Gemini, 1));
    }
    let mut lab = Lab::new("use20e");
    assert_eq!(lab.start_with("[daily_limits]\n"), []);
    assert!(BOTH.iter().all(|provider| lab.sends(*provider, 1)));

    let text = "[daily_limits]\ngemini_call = 50\nopenai_calls = 5\n[no_such]\nkey = 1\n";
    let keys = ["daily_limits.gemini_call", "daily_limits.openai_calls"];
    let keys = keys.map(|key| Some(key.to_owned()));
    for _ in 0..2 {
        assert_eq!(lab.start_with(text), keys);
        assert!(BOTH.iter().all(|provider| lab.sends(*provider, 1)));
        assert!(!lab.store().daily_limits().of(Provider::Gemini).is_set());
    }
    lab.limit(Provider::Gemini, Some(5), None);
    assert_eq!(lab.start(), keys);
    let after = fs::read_to_string(lab.config()).expect("the file");
    assert!(after.contains("gemini_call = 50\nopenai_calls = 5\n"));
}

/// T-USE-21, and the two numbers of T-USE-20 that are no valid TOML.
#[test]
fn t21_the_whole_file_cannot_be_read() {
    let limit = "[daily_limits]\ngemini_calls = 100\nclaude_calls = 100\n";
    for broken in [
        "[models\n",
        "a = 1\na = 2\n",
        "a = 9223372036854775808\n",
        "a = 1__0\n",
    ] {
        for limit in [limit, ""] {
            let mut lab = Lab::new("use21");
            let text = format!("{broken}{limit}");
            assert_eq!(lab.start_with(&text), [None], "{text}");
            assert_eq!(lab.store().daily_limits().file, LimitsFile::Unreadable);
            for provider in BOTH {
                assert_eq!(refusal(&lab, provider), Some(Unreadable::File));
                assert!(matches!(
                    lab.store().take_dream_place(provider, 1),
                    Err(NoDreamRoom::Unreadable(Unreadable::File))
                ));
            }
            let save = |lab: &Lab| lab.save(&[change(Provider::Gemini, CALLS, Some(9))]);
            assert!(matches!(save(&lab), Err(SaveLimitsError::Unreadable)));
            assert_eq!(fs::read_to_string(lab.config()).expect("the file"), text);
            lab.type_config(limit);
            assert!(matches!(save(&lab), Err(SaveLimitsError::Unreadable)));
            assert_eq!(fs::read_to_string(lab.config()).expect("the file"), limit);
            assert_eq!(refusal(&lab, Provider::Gemini), Some(Unreadable::File));
            assert_eq!(lab.start(), []);
            assert_eq!(refusal(&lab, Provider::Gemini), None);
        }
    }
    let mut lab = Lab::new("use21b");
    assert_eq!(lab.start(), [], "a missing file is no broken one");
    assert_eq!(lab.store().daily_limits().file, LimitsFile::Ok);
    assert!(BOTH.iter().all(|provider| lab.sends(*provider, 1)));
    lab.limit(Provider::Gemini, Some(9), None);
    lab.type_config("[models\n");
    assert!(lab.sends(Provider::Gemini, 1), "broken while svapna runs");
}

/// T-USE-19.
#[test]
fn t19_a_save_that_cannot_be_written() {
    for provider in BOTH {
        let mut lab = Lab::new("use19");
        lab.limit(provider, Some(5), None);
        lab.use_up(provider, WAKE, 5, 0);
        let before = fs::read(lab.config()).expect("the file");
        let shut = ReadOnly::new(&lab.config());
        let failed = lab.save(&[change(provider, CALLS, Some(50))]);
        assert!(
            matches!(failed, Err(SaveLimitsError::Failed(_))),
            "{failed:?}"
        );
        assert!(!lab.sends(provider, 1));
        drop(shut);
        assert_eq!(fs::read(lab.config()).expect("the file"), before);
        lab.start();
        assert!(!lab.sends(provider, 1));
        lab.save(&[change(provider, CALLS, Some(50))])
            .expect("saved");
        assert!(lab.sends(provider, 1));
    }
}

/// T-USE-60: what is refused changes nothing, good entries beside it included.
#[test]
fn t60_wrong_changes() {
    let gemini = Provider::Gemini;
    let good = change(Provider::Claude, TOKENS, Some(9));
    let wrong = [
        vec![],
        vec![change(Provider::Fake, CALLS, Some(5))],
        vec![change(Provider::Fake, CALLS, None)],
        vec![
            change(gemini, CALLS, Some(5)),
            change(gemini, CALLS, Some(5)),
        ],
        vec![change(gemini, CALLS, Some(5)), change(gemini, CALLS, None)],
        vec![change(gemini, CALLS, Some(0))],
        vec![change(gemini, CALLS, Some(1_000_001))],
        vec![change(gemini, TOKENS, Some(0))],
        vec![change(gemini, TOKENS, Some(10_000_000_001))],
        vec![change(gemini, TOKENS, Some(u64::MAX))],
    ];
    let lab = Lab::new("use60");
    lab.limit(gemini, Some(3), Some(30));
    let before = fs::read(lab.config()).expect("the file");
    let limits = lab.store().daily_limits();
    for changes in wrong {
        let with_good = (!changes.is_empty()).then(|| [vec![good], changes.clone()].concat());
        for changes in [Some(changes), with_good].into_iter().flatten() {
            let refused = lab.save(&changes);
            assert!(
                matches!(refused, Err(SaveLimitsError::Invalid)),
                "{changes:?}: {refused:?}"
            );
            assert_eq!(fs::read(lab.config()).expect("the file"), before);
            assert_eq!(lab.store().daily_limits(), limits);
        }
    }
}

/// T-USE-60: one write, and nothing but the changed lines.
#[test]
fn t60_what_a_save_writes() {
    let mut lab = Lab::new("use60b");
    lab.save(&[change(Provider::Gemini, CALLS, None)])
        .expect("nothing to clear");
    assert!(!lab.store().daily_limits().of(Provider::Gemini).is_set());
    assert_eq!(lab.start(), []);
    let all = [
        change(Provider::Gemini, CALLS, Some(1_000_000)),
        change(Provider::Gemini, TOKENS, Some(10_000_000_000)),
        change(Provider::Claude, CALLS, Some(1)),
        change(Provider::Claude, TOKENS, Some(2)),
    ];
    lab.save(&all).expect("saved");
    let holds = |lab: &Lab| {
        for change in all {
            let limit = lab
                .store()
                .daily_limits()
                .of(change.provider)
                .of(change.unit);
            assert_eq!(limit, DailyLimit::At(change.value.unwrap()));
        }
    };
    holds(&lab);
    assert_eq!(lab.start(), []);
    holds(&lab);

    let text = "# mine\r\n[models]\r\nwake = \"gemini-helium\" # fast\r\n\r\n[providers.gemini.input_tpm]\r\n\"gemini-helium\" = 5\r\n\r\n[daily_limits] # why\r\nlater = 1\r\ngemini_calls = 5 # not more\r\n";
    lab.start_with(text);
    lab.save(&[change(Provider::Gemini, CALLS, Some(6))])
        .expect("saved");
    let now = || fs::read_to_string(lab.config()).expect("the file");
    assert_eq!(now(), text.replace("calls = 5", "calls = 6"));
    lab.save(&[change(Provider::Gemini, CALLS, None)])
        .expect("cleared");
    let without = text.replace("gemini_calls = 5 # not more\r\n", "");
    assert_eq!(now(), without);
}

/// T-USE-70.
#[test]
fn t70_a_save_and_what_is_in_the_file_by_then() {
    for provider in BOTH {
        let (here, there) = (provider, other(provider));
        let (mine, theirs) = (key(here, CALLS), key(there, CALLS));
        let save = |lab: &Lab| lab.save(&[change(here, CALLS, Some(500))]);
        let of = |lab: &Lab, provider| lab.store().daily_limits().of(provider).calls;

        let mut lab = Lab::new("use70");
        lab.type_config(&format!("[daily_limits]\n{theirs} = 50\n"));
        assert_eq!(of(&lab, there), DailyLimit::None);
        save(&lab).expect("saved");
        assert_eq!(of(&lab, there), DailyLimit::At(50));
        assert_eq!(of(&lab, here), DailyLimit::At(500));
        lab.start();
        assert_eq!(of(&lab, there), DailyLimit::At(50));

        lab.type_config(&format!("[daily_limits]\n{mine} = 30\n{theirs} = \"x\"\n"));
        save(&lab).expect("saved");
        assert_eq!(of(&lab, here), DailyLimit::At(500));
        assert_eq!(refusal(&lab, there), Some(Unreadable::Limit));
        let text = fs::read_to_string(lab.config()).expect("the file");
        assert!(text.contains(&format!("{theirs} = \"x\"\n")), "{text}");
        lab.start();
        assert_eq!(refusal(&lab, there), Some(Unreadable::Limit));

        let tokens = key(here, TOKENS);
        lab.start_with(&format!("[daily_limits]\n{tokens} = \"x\"\n"));
        save(&lab).expect("saved");
        assert_eq!(refusal(&lab, here), Some(Unreadable::Limit));

        for broken in ["[daily_limits\n", "daily_limits = 5\n"] {
            lab.start_with(&format!("[daily_limits]\n{mine} = 3\n"));
            lab.type_config(broken);
            for value in [None, Some(500)] {
                let refused = lab.save(&[change(here, CALLS, value)]);
                assert!(matches!(refused, Err(SaveLimitsError::Unreadable)));
            }
            assert_eq!(fs::read_to_string(lab.config()).expect("it"), broken);
            assert_eq!(of(&lab, here), DailyLimit::At(3));
            lab.type_config(&format!("[daily_limits]\n{theirs} = 4\n"));
            save(&lab).expect("no new start is needed");
            assert_eq!(of(&lab, there), DailyLimit::At(4));
        }

        fs::remove_file(lab.config()).expect("deleted");
        save(&lab).expect("saved");
        assert_eq!(of(&lab, there), DailyLimit::None);
        let text = fs::read_to_string(lab.config()).expect("the file");
        assert_eq!(text, format!("[daily_limits]\n{mine} = 500\n"));
    }
}

/// T-USE-18, 70: two windows at the same moment.
#[test]
fn t18_t70_two_saves_at_once() {
    let first = [change(Provider::Gemini, CALLS, Some(500))];
    for second in [
        change(Provider::Claude, TOKENS, Some(9_000)),
        change(Provider::Gemini, CALLS, Some(600)),
    ] {
        for _ in 0..5 {
            let mut lab = Lab::new("use70b");
            std::thread::scope(|scope| {
                for changes in [first, [second]] {
                    let lab = &lab;
                    scope.spawn(move || lab.save(&changes).expect("saved"));
                }
            });
            let held = lab.store().daily_limits();
            let gemini = held.of(Provider::Gemini).calls;
            if second.provider == Provider::Claude {
                let claude = held.of(Provider::Claude).tokens;
                assert_eq!(
                    (gemini, claude),
                    (DailyLimit::At(500), DailyLimit::At(9_000))
                );
            } else {
                assert!([DailyLimit::At(500), DailyLimit::At(600)].contains(&gemini));
            }
            lab.start();
            assert_eq!(lab.store().daily_limits(), held, "file and memory agree");
        }
    }
}
