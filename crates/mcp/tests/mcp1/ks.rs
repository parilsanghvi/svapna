//! KS: a key store in memory with Windows' size limit, which lists its entries and can fail, or run a step of the test, at the n-th read, write or delete.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use svapna_protocol::Secret;
use svapna_provider::{KeyEntry, KeyStore, KeyStoreError};

/// The most Windows takes in one entry, in bytes of UTF-16.
pub const WINDOWS_LIMIT: usize = 2_560;

/// What every test key starts with.
pub const MARK: &str = "TESTONLY-key-";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Read,
    Write,
    Delete,
}

type Step = Box<dyn FnOnce() + Send>;

enum Then {
    FailOnce(KeyStoreError),
    FailOn(KeyStoreError),
    Run(Step),
}

struct Rule {
    op: Op,
    left: usize,
    then: Then,
}

#[derive(Default)]
struct State {
    entries: BTreeMap<(String, String), String>,
    calls: Vec<(Op, KeyEntry)>,
    rules: Vec<Rule>,
}

/// Clones share their entries; [`Ks::image`] doesn't.
#[derive(Clone, Default)]
pub struct Ks {
    state: Arc<Mutex<State>>,
}

impl Ks {
    /// Fails the `nth` call of `op` from now, counted from 1.
    pub fn fail_at(&self, op: Op, nth: usize, error: KeyStoreError) {
        self.rule(op, nth, Then::FailOnce(error));
    }

    /// Fails the `nth` call of `op` from now and every later one, until [`Ks::heal`].
    pub fn fail_from(&self, op: Op, nth: usize, error: KeyStoreError) {
        self.rule(op, nth, Then::FailOn(error));
    }

    /// Runs `step` just before the `nth` call of `op` from now takes effect; `step` may use this store.
    pub fn run_at(&self, op: Op, nth: usize, step: impl FnOnce() + Send + 'static) {
        self.rule(op, nth, Then::Run(Box::new(step)));
    }

    /// Drops every failure and step that is still planned.
    pub fn heal(&self) {
        self.lock().rules.clear();
    }

    /// A store of its own with the entries as they are now.
    pub fn image(&self) -> Self {
        let copy = Self::default();
        copy.lock().entries.clone_from(&self.lock().entries);
        copy
    }

    /// Every entry's user name and text, in the order of the names.
    pub fn entries(&self) -> Vec<(String, String)> {
        let entries = self.lock().entries.clone();
        entries
            .into_iter()
            .map(|((_, user), text)| (user, text))
            .collect()
    }

    pub fn names(&self) -> Vec<String> {
        self.entries().into_iter().map(|(user, _)| user).collect()
    }

    /// The names of the entries that hold any 8 characters in a row of `value`, what every test key starts with left out.
    pub fn holding(&self, value: &str) -> Vec<String> {
        let letters: Vec<char> = value.strip_prefix(MARK).unwrap_or(value).chars().collect();
        let runs: Vec<String> = letters
            .windows(8.min(letters.len().max(1)))
            .map(|run| run.iter().collect())
            .collect();
        assert!(!runs.is_empty(), "nothing to look for");
        let mut entries = self.entries();
        entries.retain(|(_, text)| runs.iter().any(|run| text.contains(run)));
        entries.into_iter().map(|(user, _)| user).collect()
    }

    /// The calls since the last time this was asked, in order.
    pub fn take_calls(&self) -> Vec<(Op, KeyEntry)> {
        std::mem::take(&mut self.lock().calls)
    }

    /// Changes an entry behind svapna's back; `None` takes it away.
    pub fn tamper(&self, user: &str, text: Option<&str>) {
        let mut state = self.lock();
        let key = state
            .entries
            .keys()
            .find(|(_, name)| name == user)
            .cloned()
            .unwrap_or_else(|| panic!("no entry {user}"));
        match text {
            Some(text) => state.entries.insert(key, text.to_owned()),
            None => state.entries.remove(&key),
        };
    }

    fn rule(&self, op: Op, nth: usize, then: Then) {
        assert!(nth > 0, "calls are counted from 1");
        self.lock().rules.push(Rule {
            op,
            left: nth,
            then,
        });
    }

    fn pass(&self, op: Op, entry: &KeyEntry) -> Result<(), KeyStoreError> {
        let mut steps = Vec::new();
        let mut failed = None;
        {
            let mut state = self.lock();
            state.calls.push((op, entry.clone()));
            for mut rule in std::mem::take(&mut state.rules) {
                if rule.op == op {
                    rule.left = rule.left.saturating_sub(1);
                }
                if rule.op != op || rule.left > 0 {
                    state.rules.push(rule);
                    continue;
                }
                match rule.then {
                    Then::FailOnce(error) => failed = Some(error),
                    Then::FailOn(error) => {
                        failed = Some(error);
                        state.rules.push(Rule {
                            op,
                            left: 0,
                            then: Then::FailOn(error),
                        });
                    }
                    Then::Run(step) => steps.push(step),
                }
            }
        }
        for step in steps {
            step();
        }
        failed.map_or(Ok(()), Err)
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl KeyStore for Ks {
    fn get(&self, entry: &KeyEntry) -> Result<Option<Secret>, KeyStoreError> {
        self.pass(Op::Read, entry)?;
        let state = self.lock();
        let text = state.entries.get(&place(entry));
        Ok(text.map(|text| Secret::new(text.clone())))
    }

    fn set(&self, entry: &KeyEntry, key: &Secret) -> Result<(), KeyStoreError> {
        self.pass(Op::Write, entry)?;
        let text = key.expose();
        if text.encode_utf16().count() * 2 > WINDOWS_LIMIT {
            return Err(KeyStoreError::Failed);
        }
        self.lock().entries.insert(place(entry), text.to_owned());
        Ok(())
    }

    fn delete(&self, entry: &KeyEntry) -> Result<(), KeyStoreError> {
        self.pass(Op::Delete, entry)?;
        self.lock().entries.remove(&place(entry));
        Ok(())
    }
}

fn place(entry: &KeyEntry) -> (String, String) {
    (entry.service.clone(), entry.user.clone())
}

/// [`MARK`] and letters and digits up to `len` characters, the same for the same `seed`, with no piece that comes twice.
pub fn long_key(len: usize, seed: u64) -> String {
    const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    let mut x = seed;
    let rest = std::iter::repeat_with(|| {
        x = x
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let at = usize::try_from(x >> 40).expect("24 bits") % LETTERS.len();
        char::from(LETTERS[at])
    });
    MARK.chars().chain(rest).take(len).collect()
}
