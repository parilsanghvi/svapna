//! One judge with both providers: Gemini's part scripted, Claude's real client over CL.

use std::sync::Arc;

use svapna_judge::{
    ConfigWarning, Judge, JudgeConfig, JudgeInput, JudgeOutcome, JudgePair, JudgeRole, MeterHandle,
    MeterRow,
};
use svapna_provider::fake_provider::{FakeProvider, FakeStep};
use svapna_provider::{
    Call, CallRequest, ClaudeParts, ClaudeProvider, Counted, Decide, DecideRequest, KeyEntry,
    KeyStore as _, MemoryKeyStore, ModelCapabilities, Provider, ProviderId, Secrets, provider_of,
};
use svapna_store::{Looked, Pass};

use crate::a2::{CHAT, Half, Rows, TASK, clock};
use crate::cl::{Cl, Reply, SONNET, Seen, says};

pub const YES: &str = "ALLOW ordinaryDevelopment";

struct Both {
    gemini: Arc<FakeProvider>,
    claude: ClaudeProvider,
}

impl Both {
    fn of(&self, model: &str) -> &dyn Provider {
        match provider_of(model) {
            ProviderId::Gemini => self.gemini.as_ref(),
            ProviderId::Claude => &self.claude,
        }
    }
}

impl Provider for Both {
    fn capabilities(&self, model: &str) -> ModelCapabilities {
        self.of(model).capabilities(model)
    }

    fn call(&self, request: CallRequest, pass: Pass) -> Call {
        self.of(&request.model).call(request, pass)
    }

    fn decide(&self, request: DecideRequest, pass: Pass) -> Decide {
        self.of(&request.model).decide(request, pass)
    }

    fn count(&self, request: CallRequest, looked: &Looked) -> Counted {
        self.of(&request.model).count(request, looked)
    }

    fn estimate(&self, request: &CallRequest) -> u64 {
        self.of(&request.model).estimate(request)
    }

    fn counts_judged(&self, model: &str) -> bool {
        self.of(model).counts_judged(model)
    }
}

/// A key of Claude's shape, made at run time so that no source holds one.
fn claude_key() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!("{}{}{nanos:040}", "sk-ant", "-api03-")
}

pub struct B {
    pub judge: Judge,
    pub provider: Arc<dyn Provider>,
    pub cl: Cl,
    pub gemini: Arc<FakeProvider>,
    pub meter: MeterHandle,
    pub warnings: Vec<ConfigWarning>,
    pub rows: Arc<Rows>,
}

impl B {
    /// The judge that `pick` makes over both, with Claude's key stored if `has_key`.
    fn over(
        claude: impl IntoIterator<Item = Reply>,
        has_key: bool,
        pick: impl FnOnce(Arc<dyn Provider>) -> (Judge, Vec<ConfigWarning>),
    ) -> Self {
        let key = claude_key();
        let cl = Cl::new(&key, claude);
        let keys = MemoryKeyStore::new();
        let entry = KeyEntry::new("svapna", "claude-0123456789ab");
        if has_key {
            keys.set(&entry, &key.into()).expect("store the key");
        }
        let parts = ClaudeParts {
            transport: Arc::new(cl.clone()),
            keys: Arc::new(keys),
            entry,
            clock: clock(),
            jitter: Arc::new(Half),
        };
        let gemini = Arc::new(FakeProvider::new(clock()));
        let both: Arc<dyn Provider> = Arc::new(Both {
            gemini: Arc::clone(&gemini),
            claude: ClaudeProvider::new(parts, Secrets::default()),
        });
        let (judge, warnings) = pick(Arc::clone(&both));
        let rows = Arc::new(Rows::default());
        let meter = MeterHandle {
            owner: TASK.to_owned(),
            chat_id: Some(CHAT.to_owned()),
            meter: rows.clone(),
        };
        Self {
            judge,
            provider: both,
            cl,
            gemini,
            meter,
            warnings,
            rows,
        }
    }

    pub fn pair(
        light: Option<&str>,
        strong: &str,
        claude: impl IntoIterator<Item = Reply>,
    ) -> Self {
        let pair = JudgePair {
            light: light.map(str::to_owned),
            strong: strong.to_owned(),
            needs_light: false,
        };
        Self::over(claude, true, |both| {
            (Judge::of(pair, both, clock()), Vec::new())
        })
    }

    /// "Off then SONNET".
    pub fn alone(claude: impl IntoIterator<Item = Reply>) -> Self {
        Self::pair(None, SONNET, claude)
    }

    pub fn without_key() -> Self {
        let pair = JudgePair {
            light: None,
            strong: SONNET.to_owned(),
            needs_light: false,
        };
        Self::over([], false, |both| {
            (Judge::of(pair, both, clock()), Vec::new())
        })
    }

    pub fn configured(config: &JudgeConfig, claude: impl IntoIterator<Item = Reply>) -> Self {
        Self::over(claude, true, |both| {
            Judge::from_config(config, both, clock())
        })
    }

    pub fn push(&self, steps: impl IntoIterator<Item = FakeStep>) {
        self.gemini.push(steps);
    }

    pub async fn run(&self, input: &JudgeInput) -> JudgeOutcome {
        self.judge.judge(input, &self.meter).await
    }

    pub fn rows(&self) -> Vec<MeterRow> {
        self.rows.all()
    }

    pub fn seen(&self) -> Vec<Seen> {
        self.cl.seen()
    }

    /// Everything scripted was asked for, Claude refused nothing, and each request it got is a paid row of the strong check.
    pub fn done(&self, what: &str) {
        self.gemini.assert_done();
        assert_eq!(self.cl.left(), 0, "{what}: answers nobody asked for");
        assert!(
            self.cl.refused().is_empty(),
            "{what}: {:?}",
            self.cl.refused()
        );
        assert_eq!(self.cl.open(), 0, "{what}: a request is still open");
        let rows = self.rows();
        let paid = rows.iter().filter(|row| row.model == SONNET);
        let paid: Vec<_> = paid
            .inspect(|row| assert_eq!(row.role, JudgeRole::JudgeStrong, "{what}"))
            .collect();
        let sent: u32 = paid.iter().map(|row| row.attempts).sum();
        assert_eq!(sent as usize, self.seen().len(), "{what}: {paid:?}");
    }
}

pub fn bad_answer() -> Reply {
    says("I think so.")
}
