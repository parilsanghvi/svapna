//! The cut to the budget (X3, Z9, C4, H10) and the slot beside a full history (C4, C5): T-O1-75 and 76.

use svapna_agent::context::{
    ANSWER_RESERVE_TOKENS, OverBudget, Slots, check_budgets, estimate_history, estimate_text,
};
use svapna_agent::project_config_summary as summary;
use svapna_protocol::ProjectConfig;
use svapna_provider::{CallRequest, Message, Part, RetryPolicy, Role};
use svapna_store::ContextBudgets;

use crate::h::*;

/// T-O1-75 (X3, Z9): a body over the budget keeps its first whole lines, then the marker, all within the budget.
#[test]
fn t75_cut() {
    let c = large();
    assert!(whole(&c).len() > 6_000);
    let got = summary(&c, 2_000);
    let (kept, want) = cut(&c, 2_000);
    assert_eq!(got, want);
    assert!(kept > 0 && kept < lines(&c).len());
    assert!(got.ends_with(&format!("\n{MARKER}")));
    assert!(estimate(&got) <= 2_000);
    let all = lines(&c);
    let next = all[kept..].iter().position(|(_, label)| !label);
    let more: usize = all[kept..=kept + next.expect("an entry")]
        .iter()
        .map(|(t, _)| t.len() + 1)
        .sum();
    assert!(estimate(&format!("{got}{}", "x".repeat(more))) > 2_000);
    assert!(!all[kept - 1].1, "no label before the marker");
    assert_eq!(summary(&c, 5_000), whole(&c), "a larger budget, no cut");
}

/// T-O1-75 (X3): a label whose first entry doesn't fit goes too.
#[test]
fn t75_no_label_left_over() {
    let c = ProjectConfig {
        test: vec![check("a", "b")],
        critical_paths: vec!["g".repeat(300)],
        ..ProjectConfig::default()
    };
    let body = format!("Tests:\n- a: b\nCritical paths:\n{MARKER}");
    assert_eq!(
        summary(&c, estimate(&body)),
        format!("Tests:\n- a: b\n{MARKER}")
    );
}

/// T-O1-75 (X3, Z9): exactly at the budget with the heading is not cut; one byte more is.
#[test]
fn t75_edge() {
    let exact = 6_000 - HEADING.len();
    for (len, whole_fits) in [(exact, true), (exact + 1, false)] {
        let mut c = ProjectConfig {
            test: vec![check("a", "b")],
            ..ProjectConfig::default()
        };
        while len - whole(&c).len() > 600 {
            c.test.push(check("n", &"c".repeat(300)));
        }
        let left = len - whole(&c).len() - "\n- n: ".len();
        c.test.push(check("n", &"c".repeat(left)));
        assert_eq!(whole(&c).len(), len);
        let got = summary(&c, 2_000);
        assert_eq!(got == whole(&c), whole_fits);
        assert_eq!(got.contains(MARKER), !whole_fits);
        assert_eq!(got, cut(&c, 2_000).1);
    }
}

/// T-O1-76 (X3, Z9): room for the heading and the marker alone gives the marker; one token less gives nothing.
#[test]
fn t76_tiny() {
    let least = estimate(MARKER);
    let c = large();
    assert_eq!(summary(&c, least), MARKER);
    for budget in [least - 1, 1, 0] {
        assert_eq!(summary(&c, budget), "", "{budget}");
    }
}

/// A small deterministic generator for the property case.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 33).expect("31 bits") % n
    }

    fn text(&mut self, max: usize) -> String {
        let pieces = ["a", "Z", "\u{e9}", "\u{1f9ea}", " b", "Tests:", "- "];
        let n = 1 + self.below(max);
        (0..n).map(|_| pieces[self.below(pieces.len())]).collect()
    }

    fn config(&mut self) -> ProjectConfig {
        let mut c = ProjectConfig::default();
        for _ in 0..self.below(21) {
            let (name, command) = (self.text(20), self.text(200));
            c.test.push(check(&name, &command));
        }
        for _ in 0..self.below(5) {
            let (name, command) = (self.text(20), self.text(200));
            c.constraint.push(check(&name, &command));
        }
        for _ in 0..self.below(6) {
            let line = self.text(60);
            c.criteria.push_str(&line);
            c.criteria.push_str(["\n", "\r\n", "\n\n"][self.below(3)]);
        }
        for _ in 0..self.below(12) {
            let glob = self.text(80);
            c.critical_paths.push(glob);
        }
        c
    }
}

/// T-O1-75 [P] (X3, H10): 2,000 configs and budgets from 0 to 3,000 agree with trying every cut, and the slot is never over its own budget.
#[test]
fn t75_property() {
    let mut rng = Rng(0x5eed_0175);
    let (mut fits, mut cuts, mut none) = (0, 0, 0);
    for case in 0..2_000 {
        let c = rng.config();
        let budget = match case % 4 {
            0 => rng.below(40),
            _ => rng.below(3_001),
        };
        let budget = u64::try_from(budget).expect("u64");
        let got = summary(&c, budget);
        assert_eq!(got, cut(&c, budget).1, "case {case}, budget {budget}");
        assert!(got.is_empty() || estimate(&got) <= budget, "case {case}");
        let slots = Slots {
            project_config: got.clone(),
            ..Slots::default()
        };
        let budgets = ContextBudgets {
            project_config: budget,
            ..ContextBudgets::default()
        };
        assert_eq!(
            check_budgets("p", &slots, &request(1), &budgets, None),
            Ok(()),
            "case {case}"
        );
        match () {
            () if got == whole(&c) => fits += 1,
            () if got.is_empty() => none += 1,
            () => cuts += 1,
        }
    }
    assert!(
        fits > 100 && cuts > 100 && none > 100,
        "{fits} {cuts} {none}"
    );
}

/// A request whose history is one message of `len` characters.
fn request(len: usize) -> CallRequest {
    CallRequest {
        model: "m".to_owned(),
        system: String::new(),
        messages: vec![Message {
            role: Role::User,
            parts: vec![Part::Text {
                text: "x".repeat(len),
                provider: None,
            }],
        }],
        tools: vec![],
        retry: RetryPolicy::Standard,
        deadline: None,
        thinking_level: None,
        no_tool_calls: false,
        options: svapna_provider::CallOptions::default(),
    }
}

/// T-O1-75 (X3, C4, C5): beside a full history, a full slot changes nothing while the model's context size is unknown or large; where that size is the limit, C4 takes the slot's own size off the history, as any part's.
#[test]
fn t75_full_history() {
    let slots = Slots {
        project_config: summary(&large(), 2_000),
        ..Slots::default()
    };
    let slot = estimate_text(&slots.project_config);
    assert!(slot > 1_500 && slot <= 2_000, "{slot}");
    let full = request(3_000);
    let history = estimate_history(&full);
    let prompt = "p".repeat(300);
    let at = |slots: &Slots, history: u64, size: Option<u64>| {
        let budgets = ContextBudgets {
            history,
            ..ContextBudgets::default()
        };
        check_budgets(&prompt, slots, &full, &budgets, size)
    };
    let none = Slots::default();
    let roomy = history + 100 + 2_000 + ANSWER_RESERVE_TOKENS;
    for size in [None, Some(roomy), Some(1_048_576)] {
        for slots in [&none, &slots] {
            assert_eq!(at(slots, history, size), Ok(()), "{size:?}");
            assert_eq!(
                at(slots, history - 1, size),
                Err(OverBudget::History),
                "{size:?}"
            );
        }
    }
    let exact = history + 100 + slot + ANSWER_RESERVE_TOKENS;
    assert_eq!(at(&slots, 200_000, Some(exact)), Ok(()));
    assert_eq!(
        at(&slots, 200_000, Some(exact - 1)),
        Err(OverBudget::History)
    );
    assert_eq!(at(&none, 200_000, Some(exact - slot)), Ok(()));
}
