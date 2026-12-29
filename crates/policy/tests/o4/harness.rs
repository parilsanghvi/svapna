//! The cases' set-up, notation and shared assertions (SH-PART to SH-DET).

use svapna_policy::{
    Cause, Change, ChangeStatus, ConfigEdit, ConfigEdits, GateFlag, GateLists, GuardInput,
    GuardResult, SurfaceClass, has_test_files, test_change_guard,
};

use crate::fuzz_gen::Rng;

pub const R0: &str = "C:/w/c1";

pub fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|i| (*i).to_owned()).collect()
}

/// One set-up: the lists, clone root, run files and edit facts.
#[derive(Debug, Clone)]
pub struct S {
    pub tf: Vec<String>,
    pub cc: Vec<String>,
    pub root: String,
    pub runs: Vec<String>,
    pub edits: ConfigEdits,
}

/// Reads `M:path` as a change.
pub fn change(text: &str) -> Change {
    let (status, path) = text.split_at(2);
    Change {
        path: path.to_owned(),
        status: match status {
            "A:" => ChangeStatus::Added,
            "M:" => ChangeStatus::Modified,
            "D:" => ChangeStatus::Deleted,
            "T:" => ChangeStatus::TypeChanged,
            other => panic!("status {other}"),
        },
    }
}

pub fn changes(texts: &[&str]) -> Vec<Change> {
    texts.iter().map(|t| change(t)).collect()
}

fn letter(status: ChangeStatus) -> char {
    match status {
        ChangeStatus::Added => 'A',
        ChangeStatus::Modified => 'M',
        ChangeStatus::Deleted => 'D',
        ChangeStatus::TypeChanged => 'T',
    }
}

fn class_name(class: SurfaceClass) -> &'static str {
    match class {
        SurfaceClass::CheckConfig => "cc",
        SurfaceClass::TestFile => "tf",
    }
}

pub fn edit_name(edit: ConfigEdit) -> &'static str {
    match edit {
        ConfigEdit::InApp => "inApp",
        ConfigEdit::AgentWrite => "agentWrite",
        ConfigEdit::Outside => "outside",
    }
}

/// A result in the case document's notation: flag and floor, causes, first section, the rest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    flag: &'static str,
    causes: Vec<String>,
    first: Vec<String>,
    rest: Vec<String>,
}

pub fn show(r: &GuardResult) -> Shown {
    let surface = |c: &svapna_policy::SurfaceChange| {
        format!("{}:{} {}", letter(c.status), c.path, class_name(c.class))
    };
    Shown {
        flag: match (r.flag, r.raises_floor) {
            (GateFlag::Weakening, true) => "W F+",
            (GateFlag::Weakening, false) => "W F-",
            (GateFlag::Adding, false) => "AD F-",
            (GateFlag::None, false) => "N F-",
            (GateFlag::Adding | GateFlag::None, true) => "a raised floor without weakening",
        },
        causes: r
            .causes
            .iter()
            .map(|c| match c {
                Cause::Path(p) => surface(p),
                Cause::Edit(e) => edit_name(*e).to_owned(),
            })
            .collect(),
        first: r.tests_and_check_config.iter().map(surface).collect(),
        rest: r
            .rest
            .iter()
            .map(|c| format!("{}:{}", letter(c.status), c.path))
            .collect(),
    }
}

/// The shared assertions over one answer.
fn shared(input: &[Change], r: &GuardResult) {
    let (mut first, mut rest) = (r.tests_and_check_config.iter().peekable(), r.rest.iter());
    for c in input {
        if first
            .peek()
            .is_some_and(|f| f.path == c.path && f.status == c.status)
        {
            first.next();
        } else {
            assert_eq!(rest.next(), Some(c), "SH-PART, SH-VERB");
        }
    }
    assert!(
        first.next().is_none() && rest.next().is_none(),
        "SH-PART: extra entries"
    );

    let weakens: Vec<Cause> = r
        .tests_and_check_config
        .iter()
        .filter(|c| c.class == SurfaceClass::CheckConfig || c.status != ChangeStatus::Added)
        .cloned()
        .map(Cause::Path)
        .collect();
    let (paths, edits) = r.causes.split_at(weakens.len().min(r.causes.len()));
    assert_eq!(paths, weakens, "SH-CAUSE: path causes");
    let order: Vec<u8> = edits
        .iter()
        .map(|c| match c {
            Cause::Edit(ConfigEdit::InApp) => 0,
            Cause::Edit(ConfigEdit::AgentWrite) => 1,
            Cause::Edit(ConfigEdit::Outside) => 2,
            Cause::Path(p) => panic!("SH-CAUSE: {p:?} is not a weakening"),
        })
        .collect();
    assert!(order.is_sorted_by(|a, b| a < b), "SH-CAUSE: edit order");

    let new_test = r
        .tests_and_check_config
        .iter()
        .any(|c| c.class == SurfaceClass::TestFile && c.status == ChangeStatus::Added);
    let flag = match (r.causes.is_empty(), new_test) {
        (false, _) => GateFlag::Weakening,
        (true, true) => GateFlag::Adding,
        (true, false) => GateFlag::None,
    };
    assert_eq!(r.flag, flag, "SH-FLAG");
    let floor = r
        .causes
        .iter()
        .any(|c| *c != Cause::Edit(ConfigEdit::InApp));
    assert_eq!(r.raises_floor, floor, "SH-FLOOR");
}

impl S {
    /// No lists, the root `R0`, no run files, no edits.
    pub fn empty() -> Self {
        Self {
            tf: Vec::new(),
            cc: Vec::new(),
            root: R0.to_owned(),
            runs: Vec::new(),
            edits: ConfigEdits::default(),
        }
    }

    /// The acceptance checks' defaults.
    pub fn def() -> Self {
        Self::empty()
            .tf(&["tests/**", "**/*_test.go"])
            .cc(&["jest.config.*", ".github/workflows/**"])
    }

    pub fn tf(mut self, entries: &[&str]) -> Self {
        self.tf = strings(entries);
        self
    }

    pub fn cc(mut self, entries: &[&str]) -> Self {
        self.cc = strings(entries);
        self
    }

    pub fn root(mut self, root: &str) -> Self {
        root.clone_into(&mut self.root);
        self
    }

    pub fn runs(mut self, files: &[&str]) -> Self {
        self.runs = strings(files);
        self
    }

    pub fn edits(mut self, in_app: bool, agent_write: bool, outside: bool) -> Self {
        self.edits = ConfigEdits {
            in_app,
            agent_write,
            outside,
        };
        self
    }

    pub fn lists(&self) -> GateLists {
        GateLists::new(&self.tf, &self.cc).expect("valid lists")
    }

    /// One guard call with no shared assertions.
    pub fn raw(&self, lists: &GateLists, changes: &[Change]) -> GuardResult {
        test_change_guard(&GuardInput {
            changes,
            lists,
            clone_root: &self.root,
            run_files: &self.runs,
            edits: self.edits,
        })
    }

    /// The guard's answer, with the shared assertions.
    pub fn run(&self, changes: &[Change]) -> GuardResult {
        let lists = self.lists();
        let r = self.raw(&lists, changes);
        shared(changes, &r);
        assert_eq!(r, self.raw(&lists, changes), "SH-DET");
        r
    }

    /// Asserts the whole answer, written as `W F+`, causes, first section and the rest.
    pub fn is(
        &self,
        input: &[&str],
        flag: &'static str,
        causes: &[&str],
        first: &[&str],
        rest: &[&str],
    ) {
        let want = Shown {
            flag,
            causes: strings(causes),
            first: strings(first),
            rest: strings(rest),
        };
        assert_eq!(show(&self.run(&changes(input))), want, "{self:?} {input:?}");
    }

    /// Asserts one change's class (`cc`, `tf` or `ot`) and everything that follows from it when there are no edits.
    pub fn one(&self, text: &str, class: &str) {
        let entry = format!("{text} {class}");
        let adds = text.starts_with("A:");
        match class {
            "ot" => self.is(&[text], "N F-", &[], &[], &[text]),
            "tf" if adds => self.is(&[text], "AD F-", &[], &[&entry], &[]),
            "cc" | "tf" => self.is(&[text], "W F+", &[&entry], &[&entry], &[]),
            other => panic!("class {other}"),
        }
    }

    pub fn each(&self, rows: &[(&str, &str)]) {
        for (text, class) in rows {
            self.one(text, class);
        }
    }

    pub fn has_tests(&self, paths: &[&str]) -> bool {
        has_test_files(&self.lists(), &strings(paths))
    }
}

/// Runs a property over seeded cases (`SVAPNA_O4_CASES`, else `default`; `SVAPNA_FUZZ_SEED`, else a fixed seed).
pub fn property(default: u64, body: impl Fn(&mut Rng)) {
    let _heavy = crate::support::fuzz_guard();
    let var = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u64>().ok());
    let cases = var("SVAPNA_O4_CASES").unwrap_or(default);
    let seed = var("SVAPNA_FUZZ_SEED").unwrap_or(0x0004_5eed_2026_1219);
    for i in 0..cases {
        let mut rng = Rng::new(seed.wrapping_add(i).wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let run = std::panic::AssertUnwindSafe(|| body(&mut rng));
        assert!(
            std::panic::catch_unwind(run).is_ok(),
            "failed at case {i}; SVAPNA_FUZZ_SEED={} SVAPNA_O4_CASES=1 repeats it",
            seed.wrapping_add(i)
        );
    }
}
