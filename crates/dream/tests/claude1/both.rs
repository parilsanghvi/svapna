//! One home with both providers' real clients: Gemini's over TF, Claude's over CL, and a pause check that also hands out new models.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde_json::{Map, Value, json};
use svapna_dream::{
    Ask, Asked, Caller, Models, Parts, Pause, PauseCheck, Phase, Reply, Run, Wanted,
};
use svapna_provider::{
    ClaudeParts, ClaudeProvider, GeminiOptions, GeminiParts, GeminiProvider, KeyEntry,
    KeyStore as _, Message, Part, Providers, Secrets, TokioClock, Transport,
};

use crate::cl::{self, COUNT, Cl, MESSAGES, Reply as Sends, SONNET};
use crate::lab::{CH1, chat};
use crate::rig::{Checks, DREAM, N22, Q, Rig, SKEPTIC, TPM, entry};

pub const HELIUM: &str = DREAM;
pub const KEY: &str = "lab-claude";

pub fn claudes() -> KeyEntry {
    KeyEntry::claude("0123456789ab")
}

pub fn models(dream: &str, skeptic: &str) -> Models {
    Models {
        dream: dream.to_owned(),
        skeptic: skeptic.to_owned(),
    }
}

/// D6's pause check, with the models the user has set by now.
pub struct Switch {
    checks: Arc<Checks>,
    begun: tokio::time::Instant,
    /// What was set, and how long after the start it holds.
    set: Mutex<Vec<(Duration, Models)>>,
    cap: Mutex<u64>,
}

impl Switch {
    pub fn to(&self, dream: &str, skeptic: &str) {
        self.after(0, dream, skeptic);
    }

    /// The user picks these so many seconds from now.
    pub fn after(&self, wait: u64, dream: &str, skeptic: &str) {
        let at = self.begun.elapsed() + Duration::from_secs(wait);
        let mut set = self.set.lock().unwrap_or_else(PoisonError::into_inner);
        set.push((at, models(dream, skeptic)));
    }

    pub fn cap(&self, cap: u64) {
        *self.cap.lock().unwrap_or_else(PoisonError::into_inner) = cap;
    }

    pub fn models(&self) -> Models {
        let set = self.set.lock().unwrap_or_else(PoisonError::into_inner);
        let now = self.begun.elapsed();
        let last = set.iter().rev().find(|(at, _)| *at <= now);
        last.expect("the first models").1.clone()
    }
}

impl PauseCheck for Switch {
    fn check(&self, model: &str) -> Result<(), Pause> {
        self.checks.check(model)
    }

    fn wanted(&self) -> Option<Wanted> {
        Some(Wanted {
            models: self.models(),
            cap: *self.cap.lock().unwrap_or_else(PoisonError::into_inner),
            stopped: false,
        })
    }
}

pub struct Two {
    pub rig: Rig,
    pub cl: Cl,
    pub switch: Arc<Switch>,
    provider: Arc<Providers>,
}

impl Two {
    pub fn new(label: &str, dream: &str, skeptic: &str) -> Self {
        let cl = Cl::new(KEY, []);
        Self::over(label, (dream, skeptic), &cl, Arc::new(cl.clone()))
    }

    /// The same with this way to Claude.
    pub fn over(
        label: &str,
        (dream, skeptic): (&str, &str),
        cl: &Cl,
        transport: Arc<dyn Transport>,
    ) -> Self {
        let rig = Rig::at(label, crate::rig::TUE_2205, 1.0);
        let keys = Arc::new(rig.keys.clone());
        keys.set(&claudes(), &KEY.to_owned().into()).expect("a key");
        let gemini = GeminiProvider::new(GeminiParts {
            transport: Arc::new(rig.tf.clone()),
            keys: keys.clone(),
            entry: entry(),
            clock: Arc::new(TokioClock::new()),
            jitter: rig.parts().jitter,
            options: GeminiOptions {
                input_tpm: [DREAM, SKEPTIC].map(|one| (one.to_owned(), TPM)).into(),
            },
        });
        let claude = ClaudeProvider::new(
            ClaudeParts {
                transport,
                keys,
                entry: claudes(),
                clock: Arc::new(TokioClock::new()),
                jitter: rig.parts().jitter,
            },
            Secrets::default(),
        );
        let switch = Switch {
            checks: Arc::clone(&rig.checks),
            begun: tokio::time::Instant::now(),
            set: Mutex::new(vec![(Duration::ZERO, models(dream, skeptic))]),
            cap: Mutex::new(rig.cap),
        };
        Self {
            rig,
            cl: cl.clone(),
            switch: Arc::new(switch),
            provider: Arc::new(Providers::new(gemini).with_claude_client(claude)),
        }
    }

    pub fn caller<'a>(&self, run: &'a Run) -> Caller<'a> {
        let parts = Parts {
            provider: self.provider.clone(),
            pause: self.switch.clone(),
            ..self.rig.parts()
        };
        let wanted = self.switch.wanted().expect("the settings");
        Caller::new(parts, run, wanted.models, wanted.cap)
    }

    /// The next question on Claude counts so many tokens and gets this.
    pub fn next(&self, count: u64, reply: Sends) {
        self.cl.push(cl::counted(count));
        self.cl.push(reply);
    }

    /// The models of the questions Claude got, without the counts.
    pub fn asked(&self) -> Vec<String> {
        let seen = self.cl.seen().into_iter();
        let asked = seen.filter(|seen| seen.path == MESSAGES);
        asked
            .map(|seen| seen.json()["model"].as_str().expect("a model").to_owned())
            .collect()
    }

    pub fn counts(&self) -> usize {
        let seen = self.cl.seen();
        seen.iter().filter(|seen| seen.path == COUNT).count()
    }

    /// The seconds between the questions Claude got.
    pub fn gaps(&self) -> Vec<u64> {
        let seen = self.cl.seen().into_iter();
        let asked = seen.filter(|seen| seen.path == MESSAGES);
        let at: Vec<Duration> = asked.map(|seen| seen.at).collect();
        let pairs = at.windows(2);
        pairs
            .map(|two| two[1].saturating_sub(two[0]).as_secs())
            .collect()
    }

    pub fn spent(&self) -> u64 {
        self.rig.spent(N22)
    }

    /// Every scripted answer was asked for, and Claude refused no request's form.
    pub fn finish(&self) {
        assert_eq!(self.cl.left(), 0, "answers nobody asked for");
        assert_eq!(self.cl.refused(), [""; 0]);
        self.rig.finish();
    }
}

/// A whole answer with Claude's own word for its end, and what it reports: fresh, written and read tokens, and those out.
pub fn ended(text: &str, stop: &str, [fresh, written, cached, out]: [u64; 4]) -> Sends {
    let usage = cl::usage(fresh, written, cached, out);
    let mut events = vec![cl::start(SONNET, &usage)];
    if !text.is_empty() {
        events.extend(cl::block(0, &cl::text(text)));
    }
    events.push(cl::ending(stop, &Value::Null, &usage));
    events.push(cl::stop());
    cl::stream(&events)
}

/// A good answer that used this much.
pub fn fine(input: u64, output: u64) -> Sends {
    ended("fine", "end_turn", [input, 0, 0, output])
}

pub fn declined(input: u64, output: u64) -> Sends {
    ended("", "refusal", [input, 0, 0, output])
}

/// What a step keeps: a whole answer's text, unless it is `bad`.
fn keep(reply: &Reply) -> Option<Map<String, Value>> {
    let kept = json!({ "text": reply.text, "finish": reply.finish });
    let is_good = reply.is_whole() && reply.text != "bad";
    is_good.then(|| kept.as_object().cloned())?
}

/// Asks with this thinking level and this answer format.
pub async fn ask_with(
    caller: &mut Caller<'_>,
    q: &Q,
    thinking: Option<&str>,
    schema: Option<&'static str>,
) -> Asked {
    let messages = [Message {
        role: svapna_provider::Role::User,
        parts: vec![Part::Text {
            text: q.text.clone(),
            provider: None,
        }],
    }];
    let chats = [chat(CH1)];
    let ask = Ask {
        role: q.role,
        phase: q.phase,
        trace: q.trace(),
        key: &q.key,
        chats: &chats,
        system: "DREAM-TEXT system",
        messages: &messages,
        thinking,
        output_limit: q.limit,
        schema,
    };
    let asked = caller.ask(&ask, &keep).await;
    asked.unwrap_or_else(|e| panic!("{}: {e}", q.key))
}

pub async fn ask(caller: &mut Caller<'_>, q: &Q) -> Asked {
    ask_with(caller, q, Some("low"), None).await
}

/// A question of the debates, so that the whole night's limit is what counts.
pub fn q(key: &str) -> Q {
    Q {
        phase: Phase::Debate,
        ..Q::read(key, 1_000, 2_000)
    }
}
