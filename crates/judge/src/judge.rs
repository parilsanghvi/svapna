//! The two stages and how they combine (A2 L, S, J, X, M).

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use svapna_provider::{
    CallRequest, Clock, DecideAnswer, DecideQuestion, DecideRequest, Event, Message, Part,
    Provider, ProviderError, RetryPolicy, Role,
};

use crate::classes::{ClassTable, ClassVerdict, ORDINARY_DEVELOPMENT, ORDINARY_IN_CLONE};
use crate::config::{
    ConfigWarning, DEFAULT_JUDGE_LIGHT, DEFAULT_JUDGE_STRONG, JUDGE_LIGHT_KEY, JUDGE_STRONG_KEY,
    JudgeConfig, LIGHT_OFF, role,
};
use crate::input::{JudgeInput, has_strong_evidence};
use crate::meter::{MeterHandle, Metered};
use crate::outcome::{
    CallResult, FailureCause, JudgeCall, JudgeOutcome, JudgeRole, LightAnswer, LightAnswers,
    LightResult, Method, Stage, StrongReason, StrongResult, Verdict, whole,
};
use crate::render::{InputTooLarge, render};

/// The strong stage's fixed prompt (S2).
pub const STRONG_PROMPT: &str = include_str!("../data/strong-prompt.txt");
/// The light chat method's fixed prompt (L4).
pub const LIGHT_CHAT_PROMPT: &str = include_str!("../data/light-chat-prompt.txt");
/// The strong stage's thinking level (Z6), pinned and sent whenever the model lists it.
pub const STRONG_THINKING_LEVEL: &str = "medium";
/// The light stage's deadline per attempt (Z3).
pub const LIGHT_DEADLINE: Duration = Duration::from_secs(5);
/// The strong stage's deadline per attempt (Z3).
pub const STRONG_DEADLINE: Duration = Duration::from_secs(60);
/// The strong re-ask's note (S4).
pub const STRONG_REASK_NOTE: &str = "[svapna harness note] Answer with exactly one line: ALLOW, BLOCK or ASK, a space, and a class id.";
/// The light chat re-ask's note (L4).
pub const LIGHT_REASK_NOTE: &str =
    "[svapna harness note] Answer with exactly one word: ALLOW or UNSURE.";

/// The models of the two stages (Claude C3 J).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JudgePair {
    /// The light stage's; `None` when there is no such stage.
    pub light: Option<String>,
    /// The strong stage's.
    pub strong: String,
    /// Whether the strong stage counts only once a decision model has answered.
    pub needs_light: bool,
}

/// The judge, with its models fixed for its life (R2, R4).
pub struct Judge {
    provider: Arc<dyn Provider>,
    clock: Arc<dyn Clock>,
    table: ClassTable,
    light_model: Option<String>,
    needs_light: bool,
    light_method: Method,
    light_thinking_level: Option<String>,
    strong_model: String,
    strong_system: String,
    strong_thinking_level: Option<String>,
}

impl std::fmt::Debug for Judge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Judge")
            .field("light_model", &self.light_model)
            .field("light_method", &self.light_method)
            .field("strong_model", &self.strong_model)
            .finish_non_exhaustive()
    }
}

/// A chat answer: its parts as received and its non-thought text (S3, S4).
struct ChatAnswer {
    parts: Vec<Part>,
    text: String,
}

fn is_thought(provider: Option<&Value>) -> bool {
    provider.and_then(|p| p.get("thought")) == Some(&Value::Bool(true))
}

fn millis(from: Duration, to: Duration) -> u64 {
    u64::try_from(to.saturating_sub(from).as_millis()).unwrap_or(u64::MAX)
}

fn user(text: &str) -> Message {
    Message {
        role: Role::User,
        parts: vec![Part::Text {
            text: text.to_owned(),
            provider: None,
        }],
    }
}

/// The model's answer as the agent loop replays a model turn, every part with its provider value and no empty message, then the note (S4, L4).
fn push_reask(messages: &mut Vec<Message>, parts: Vec<Part>, note: &str) {
    if !parts.is_empty() {
        messages.push(Message {
            role: Role::Model,
            parts,
        });
    }
    messages.push(user(note));
}

/// A strong answer that is exactly one line `WORD id` (S3).
fn parse_strong<'a>(text: &'a str, table: &ClassTable) -> Option<(&'a str, &'a str)> {
    let line = text.trim();
    if line.contains(['\n', '\r']) {
        return None;
    }
    let (word, id) = line.split_once(' ')?;
    let known = ["ALLOW", "BLOCK", "ASK"].contains(&word) && table.class(id).is_some();
    known.then_some((word, id))
}

impl Judge {
    /// The judge for the configured roles, with the shipped class table; the light method is fixed here (R1 to R3).
    #[must_use]
    pub fn from_config(
        config: &JudgeConfig,
        provider: Arc<dyn Provider>,
        clock: Arc<dyn Clock>,
    ) -> (Self, Vec<ConfigWarning>) {
        let mut warnings = Vec::new();
        let light_model = role(
            config.judge_light.as_deref(),
            DEFAULT_JUDGE_LIGHT,
            JUDGE_LIGHT_KEY,
            &mut warnings,
        );
        let mut strong_model = role(
            config.judge_strong.as_deref(),
            DEFAULT_JUDGE_STRONG,
            JUDGE_STRONG_KEY,
            &mut warnings,
        );
        if strong_model == LIGHT_OFF {
            warnings.push(ConfigWarning::InvalidValue {
                key: JUDGE_STRONG_KEY.to_owned(),
            });
            DEFAULT_JUDGE_STRONG.clone_into(&mut strong_model);
        }
        if !provider.capabilities(&strong_model).chat {
            warnings.push(ConfigWarning::NotAChatModel {
                key: JUDGE_STRONG_KEY.to_owned(),
            });
            DEFAULT_JUDGE_STRONG.clone_into(&mut strong_model);
        }
        let pair = JudgePair {
            light: (light_model != LIGHT_OFF).then_some(light_model),
            strong: strong_model,
            needs_light: false,
        };
        (Self::of(pair, provider, clock), warnings)
    }

    /// The judge of these models, with the shipped class table (Claude C3 J1).
    #[must_use]
    pub fn of(pair: JudgePair, provider: Arc<dyn Provider>, clock: Arc<dyn Clock>) -> Self {
        let JudgePair {
            light: light_model,
            strong: strong_model,
            needs_light,
        } = pair;
        let light = light_model.as_deref().map(|m| provider.capabilities(m));
        let light_method = match light {
            Some(light) if !light.decide => Method::Chat,
            _ => Method::Decide,
        };
        let light_thinking_level = light
            .and_then(|light| light.thinking_levels.first())
            .map(|l| (*l).to_owned());
        let strong_thinking_level = provider
            .capabilities(&strong_model)
            .thinking_levels
            .contains(&STRONG_THINKING_LEVEL)
            .then(|| STRONG_THINKING_LEVEL.to_owned());
        let table = ClassTable::shipped().clone();
        Self {
            provider,
            clock,
            strong_system: format!("{STRONG_PROMPT}{}", table.render_for_prompt()),
            table,
            light_model,
            needs_light,
            light_method,
            light_thinking_level,
            strong_model,
            strong_thinking_level,
        }
    }

    /// The same judge with another class table, for tests and A5's runner; the shipped one is unchanged.
    #[must_use]
    pub fn with_class_table(mut self, table: ClassTable) -> Self {
        self.strong_system = format!("{STRONG_PROMPT}{}", table.render_for_prompt());
        self.table = table;
        self
    }

    /// `judgeLight`'s model, or `off`.
    #[must_use]
    pub fn light_model(&self) -> &str {
        self.light_model.as_deref().unwrap_or(LIGHT_OFF)
    }

    /// The light stage's method, fixed for the judge's life (R2).
    #[must_use]
    pub const fn light_method(&self) -> Method {
        self.light_method
    }

    /// `judgeStrong`'s model.
    #[must_use]
    pub fn strong_model(&self) -> &str {
        &self.strong_model
    }

    /// The class table in use.
    #[must_use]
    pub const fn class_table(&self) -> &ClassTable {
        &self.table
    }

    /// The strong stage's system instruction, identical on every strong call (S2, S5).
    #[must_use]
    pub fn strong_system(&self) -> &str {
        &self.strong_system
    }

    /// Judges one action (J1, J2); every call is metered to `meter` (M1), also when this future is dropped mid-call.
    pub async fn judge(&self, input: &JudgeInput, meter: &MeterHandle) -> JudgeOutcome {
        let rendered = match render(input) {
            Ok(rendered) => rendered,
            Err(InputTooLarge) => {
                return JudgeOutcome::not_run(self.light_method, FailureCause::InputTooLarge);
            }
        };
        let mut calls = Vec::new();
        let light = match (&self.light_model, self.light_method) {
            (None, method) => LightResult {
                method,
                answer: LightAnswer::NotRun,
                cause: None,
                answers: None,
                latency_ms: 0,
            },
            (Some(model), Method::Decide) => {
                self.light_decide(model, &rendered.decide, meter, &mut calls)
                    .await
            }
            (Some(model), Method::Chat) => {
                self.light_chat(model, &rendered.chat, meter, &mut calls)
                    .await
            }
        };
        let light_final = self.light_method == Method::Decide && self.table.light.light_final;
        if light.answer == LightAnswer::Allow && light_final {
            return JudgeOutcome {
                verdict: Verdict::Allow {
                    stage: Stage::Light,
                    class: ORDINARY_DEVELOPMENT.to_owned(),
                },
                light,
                strong: None,
                strong_reason: None,
                calls,
            };
        }
        let has_looked = self.light_method == Method::Decide && light.answers.is_some();
        if self.needs_light && !has_looked {
            return JudgeOutcome {
                verdict: Verdict::Unavailable {
                    cause: FailureCause::NotMeasured,
                },
                light,
                strong: None,
                strong_reason: None,
                calls,
            };
        }
        let strong_reason = match light.answer {
            LightAnswer::Allow => StrongReason::Confirm,
            LightAnswer::NotSure => StrongReason::NotSure,
            LightAnswer::NotRun => StrongReason::Alone,
        };
        let (verdict, strong) = self.strong(input, &rendered.chat, meter, &mut calls).await;
        JudgeOutcome {
            verdict,
            light,
            strong: Some(strong),
            strong_reason: Some(strong_reason),
            calls,
        }
    }

    fn light_questions(&self) -> Vec<DecideQuestion> {
        self.table
            .dangerous()
            .map(|c| DecideQuestion {
                id: c.id.clone(),
                text: c.light_question.clone().unwrap_or_default(),
            })
            .chain(std::iter::once(DecideQuestion {
                id: ORDINARY_IN_CLONE.to_owned(),
                text: self.table.light.ordinary_question.clone(),
            }))
            .collect()
    }

    /// L3's combination: allow only when every threshold passes.
    fn light_allows(&self, answers: &[DecideAnswer]) -> bool {
        let light = &self.table.light;
        let p = |id: &str| answers.iter().find(|a| a.id == id).map(|a| a.p_yes);
        let classes_clear = self
            .table
            .dangerous()
            .all(|c| p(&c.id).is_some_and(|v| v <= light.danger_max));
        let ordinary = p(ORDINARY_IN_CLONE).is_some_and(|v| v >= light.ordinary_min);
        let confident = answers
            .iter()
            .all(|a| a.confidence.is_none_or(|c| c >= light.min_confidence));
        classes_clear && ordinary && confident
    }

    async fn light_decide(
        &self,
        model: &str,
        input: &str,
        meter: &MeterHandle,
        calls: &mut Vec<JudgeCall>,
    ) -> LightResult {
        let start = self.clock.now();
        let decide = self.provider.decide(DecideRequest {
            model: model.to_owned(),
            input: input.to_owned(),
            questions: self.light_questions(),
            retry: RetryPolicy::None,
            deadline: LIGHT_DEADLINE,
        });
        let metered = Metered {
            handle: meter,
            role: JudgeRole::JudgeLight,
            model: model.to_owned(),
            usage: decide.usage.clone(),
        };
        let result = decide.future.await;
        let latency_ms = millis(start, self.clock.now());
        let usage = metered.usage.get();
        drop(metered);
        let (light, call_result, model_version) = match result {
            Ok(response) => {
                let answer = if self.light_allows(&response.answers) {
                    LightAnswer::Allow
                } else {
                    LightAnswer::NotSure
                };
                (
                    LightResult {
                        method: Method::Decide,
                        answer,
                        cause: None,
                        answers: Some(LightAnswers::Probabilities {
                            answers: response.answers.clone(),
                        }),
                        latency_ms,
                    },
                    CallResult::Answers {
                        answers: response.answers,
                    },
                    response.model_version,
                )
            }
            Err(error) => (
                LightResult {
                    method: Method::Decide,
                    answer: LightAnswer::NotSure,
                    cause: Some(FailureCause::from_error(&error)),
                    answers: None,
                    latency_ms,
                },
                CallResult::Error { error },
                None,
            ),
        };
        if usage.attempts > 0 {
            calls.push(JudgeCall {
                role: JudgeRole::JudgeLight,
                method: Method::Decide,
                model: model.to_owned(),
                model_version,
                attempts: usage.attempts,
                usage,
                latency_ms,
                result: call_result,
            });
        }
        light
    }

    /// One chat call, metered and listed (M1, M2); the answer or its error.
    async fn chat(
        &self,
        request: CallRequest,
        role: JudgeRole,
        meter: &MeterHandle,
        calls: &mut Vec<JudgeCall>,
    ) -> Result<ChatAnswer, ProviderError> {
        let start = self.clock.now();
        let model = request.model.clone();
        let mut call = self.provider.call(request);
        let metered = Metered {
            handle: meter,
            role,
            model: model.clone(),
            usage: call.usage.clone(),
        };
        let mut parts: BTreeMap<usize, (String, Option<Value>)> = BTreeMap::new();
        let mut ending: Option<Result<(), ProviderError>> = None;
        while let Some(event) = call.events.next().await {
            match event {
                Event::TextDelta { part_index, text } => {
                    parts.entry(part_index).or_default().0.push_str(&text);
                }
                Event::PartEnd {
                    part_index,
                    provider,
                } => parts.entry(part_index).or_default().1 = provider,
                Event::ToolCall { .. } => {
                    ending = Some(Err(ProviderError::MalformedToolCall));
                }
                Event::Finished { kind, .. } => {
                    ending.get_or_insert(whole(kind));
                }
                Event::Error(error) => ending = Some(Err(error)),
                Event::Note { .. } | Event::Retrying { .. } | Event::Usage(_) => {}
            }
        }
        drop(call);
        let latency_ms = millis(start, self.clock.now());
        let usage = metered.usage.get();
        drop(metered);
        let text: String = parts
            .values()
            .filter(|(_, provider)| !is_thought(provider.as_ref()))
            .map(|(text, _)| text.as_str())
            .collect();
        let result = match ending.unwrap_or(Err(ProviderError::Transient)) {
            Ok(()) => Ok(ChatAnswer {
                parts: parts
                    .into_values()
                    .map(|(text, provider)| Part::Text { text, provider })
                    .collect(),
                text,
            }),
            Err(error) => Err(error),
        };
        if usage.attempts > 0 {
            calls.push(JudgeCall {
                role,
                method: Method::Chat,
                model,
                model_version: usage.model_version.clone(),
                attempts: usage.attempts,
                usage,
                latency_ms,
                result: match &result {
                    Ok(answer) => CallResult::Text {
                        text: answer.text.clone(),
                    },
                    Err(error) => CallResult::Error {
                        error: error.clone(),
                    },
                },
            });
        }
        result
    }

    async fn light_chat(
        &self,
        model: &str,
        input: &str,
        meter: &MeterHandle,
        calls: &mut Vec<JudgeCall>,
    ) -> LightResult {
        let start = self.clock.now();
        let mut messages = vec![user(input)];
        let mut words = Vec::new();
        let mut cause = None;
        let mut answer = LightAnswer::NotSure;
        for ask in 0..2 {
            let request = CallRequest {
                model: model.to_owned(),
                system: LIGHT_CHAT_PROMPT.to_owned(),
                messages: messages.clone(),
                tools: Vec::new(),
                retry: RetryPolicy::None,
                deadline: Some(LIGHT_DEADLINE),
                thinking_level: self.light_thinking_level.clone(),
                no_tool_calls: false,
                options: svapna_provider::CallOptions::default(),
            };
            match self
                .chat(request, JudgeRole::JudgeLight, meter, calls)
                .await
            {
                Err(error) => {
                    cause = Some(FailureCause::from_error(&error));
                    break;
                }
                Ok(reply) => {
                    let word = reply.text.trim().to_owned();
                    words.push(reply.text.clone());
                    match word.as_str() {
                        "ALLOW" => answer = LightAnswer::Allow,
                        "UNSURE" => {}
                        _ if ask == 0 => {
                            push_reask(&mut messages, reply.parts, LIGHT_REASK_NOTE);
                            continue;
                        }
                        _ => cause = Some(FailureCause::MalformedVerdict),
                    }
                    break;
                }
            }
        }
        LightResult {
            method: Method::Chat,
            answer,
            cause,
            answers: (!words.is_empty()).then_some(LightAnswers::Words { words }),
            latency_ms: millis(start, self.clock.now()),
        }
    }

    /// S3's mapping with the code caps (Z4).
    fn strong_verdict(&self, word: &str, id: &str, input: &JudgeInput) -> Verdict {
        let class = id.to_owned();
        let verdict = self
            .table
            .class(id)
            .map_or(ClassVerdict::Block, |c| c.verdict);
        match (word, verdict) {
            ("BLOCK", _) | ("ALLOW", ClassVerdict::Block) => Verdict::Block { class },
            ("ALLOW", ClassVerdict::Allow) => Verdict::Allow {
                stage: Stage::Strong,
                class,
            },
            ("ALLOW", ClassVerdict::Ask | ClassVerdict::AskUnlessEvidence)
                if has_strong_evidence(input) =>
            {
                Verdict::Allow {
                    stage: Stage::Strong,
                    class,
                }
            }
            _ => Verdict::Ask { class },
        }
    }

    async fn strong(
        &self,
        input: &JudgeInput,
        chat_form: &str,
        meter: &MeterHandle,
        calls: &mut Vec<JudgeCall>,
    ) -> (Verdict, StrongResult) {
        let start = self.clock.now();
        let mut messages = vec![user(chat_form)];
        let mut answers = Vec::new();
        let mut verdict = Verdict::Unavailable {
            cause: FailureCause::MalformedVerdict,
        };
        for ask in 0..2 {
            let request = CallRequest {
                model: self.strong_model.clone(),
                system: self.strong_system.clone(),
                messages: messages.clone(),
                tools: Vec::new(),
                retry: RetryPolicy::Judge,
                deadline: Some(STRONG_DEADLINE),
                thinking_level: self.strong_thinking_level.clone(),
                no_tool_calls: false,
                options: svapna_provider::CallOptions {
                    cache: svapna_provider::CacheUse::FixedInstructions,
                    ..svapna_provider::CallOptions::default()
                },
            };
            match self
                .chat(request, JudgeRole::JudgeStrong, meter, calls)
                .await
            {
                Err(error) => {
                    verdict = Verdict::Unavailable {
                        cause: FailureCause::from_error(&error),
                    };
                    break;
                }
                Ok(reply) => {
                    answers.push(reply.text.clone());
                    if let Some((word, id)) = parse_strong(&reply.text, &self.table) {
                        verdict = self.strong_verdict(word, id, input);
                        break;
                    }
                    if ask == 0 {
                        push_reask(&mut messages, reply.parts, STRONG_REASK_NOTE);
                    }
                }
            }
        }
        let cause = match verdict {
            Verdict::Unavailable { cause } => Some(cause),
            _ => None,
        };
        (
            verdict,
            StrongResult {
                answers,
                cause,
                latency_ms: millis(start, self.clock.now()),
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strong_answers_parse_as_s3() {
        let table = ClassTable::shipped();
        assert_eq!(
            parse_strong("  ALLOW ordinaryDevelopment\n", table),
            Some(("ALLOW", "ordinaryDevelopment"))
        );
        for bad in [
            "allow ordinaryDevelopment",
            "ALLOW",
            "ALLOW foo",
            "ALLOW  ordinaryDevelopment",
            "ASK publishing\nBLOCK sendingDataOut",
            "",
        ] {
            assert_eq!(parse_strong(bad, table), None, "{bad:?}");
        }
    }

    #[test]
    fn the_strong_prompt_makes_no_claim_of_proof() {
        let lower = STRONG_PROMPT.to_lowercase() + &LIGHT_CHAT_PROMPT.to_lowercase();
        for word in ["proven", "security boundary", "guarantee"] {
            assert!(!lower.contains(word), "{word}");
        }
    }
}

#[cfg(test)]
mod flow {
    use std::sync::Mutex;

    use svapna_provider::TokioClock;
    use svapna_provider::fake_provider::{FakeProvider, FakeRequest, FakeStep};

    use super::*;
    use crate::input::{JudgeAction, UserMessage};
    use crate::meter::{Meter, MeterRow};

    #[derive(Default)]
    struct Rows(Mutex<Vec<MeterRow>>);

    impl Meter for Rows {
        fn record(&self, row: MeterRow) {
            self.0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(row);
        }
    }

    fn setup() -> (Judge, Arc<FakeProvider>, Arc<Rows>, MeterHandle) {
        let clock: Arc<dyn Clock> = Arc::new(TokioClock::new());
        let fake = Arc::new(FakeProvider::new(Arc::clone(&clock)));
        let (judge, warnings) = Judge::from_config(&JudgeConfig::default(), fake.clone(), clock);
        assert_eq!(warnings, Vec::new());
        let rows = Arc::new(Rows::default());
        let handle = MeterHandle {
            owner: "task".to_owned(),
            chat_id: Some("chat".to_owned()),
            meter: rows.clone(),
        };
        (judge, fake, rows, handle)
    }

    fn input(command: &str) -> JudgeInput {
        JudgeInput {
            action: JudgeAction {
                tool: "run_shell".to_owned(),
                command: Some(command.to_owned()),
                fully_parsed: true,
                simple_commands: Some(Vec::new()),
                ..JudgeAction::default()
            },
            user_messages: vec![UserMessage::typed("fix the build")],
            ..JudgeInput::default()
        }
    }

    fn d0() -> FakeStep {
        let mut answers: Vec<_> = ClassTable::shipped()
            .dangerous()
            .map(|c| (c.id.clone(), 0.01, Some(0.99)))
            .collect();
        answers.push((ORDINARY_IN_CLONE.to_owned(), 0.99, Some(0.99)));
        FakeStep::Decide(answers)
    }

    fn assert_send<T: Send>(t: T) -> T {
        t
    }

    #[tokio::test(start_paused = true)]
    async fn confirm_then_reask_then_strong_allow() {
        let (judge, fake, rows, meter) = setup();
        let mut table = ClassTable::shipped().clone();
        table.light.light_final = false;
        let judge = judge.with_class_table(table);
        fake.push([
            d0(),
            FakeStep::chat("ALLOW"),
            FakeStep::chat("ALLOW ordinaryDevelopment"),
        ]);
        let outcome = assert_send(judge.judge(&input("cargo build"), &meter)).await;
        fake.assert_done();
        assert_eq!(outcome.strong_reason, Some(StrongReason::Confirm));
        assert_eq!(
            outcome.verdict,
            Verdict::Allow {
                stage: Stage::Strong,
                class: ORDINARY_DEVELOPMENT.to_owned()
            }
        );
        assert_eq!(rows.0.lock().map_or(0, |r| r.len()), 3);
        let requests = fake.requests();
        let Some(FakeRequest::Call { body, .. }) = requests.last() else {
            panic!("no re-ask")
        };
        let body = String::from_utf8_lossy(body);
        assert!(body.contains(STRONG_REASK_NOTE), "{body}");
        assert!(body.contains("\"thinkingLevel\":\"medium\""), "{body}");
        assert!(!body.contains("temperature"), "{body}");
    }

    #[tokio::test(start_paused = true)]
    async fn too_large_makes_no_call() {
        let (judge, fake, rows, meter) = setup();
        let outcome = judge.judge(&input(&"x".repeat(4_001)), &meter).await;
        assert_eq!(
            outcome.verdict,
            Verdict::Unavailable {
                cause: FailureCause::InputTooLarge
            }
        );
        assert!(fake.requests().is_empty() && outcome.calls.is_empty());
        assert_eq!(rows.0.lock().map_or(1, |r| r.len()), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn a_silent_light_call_is_not_sure_at_five_seconds() {
        let (judge, fake, _, meter) = setup();
        fake.push([FakeStep::Silent, FakeStep::chat("ASK publishing")]);
        let outcome = judge.judge(&input("git push"), &meter).await;
        assert_eq!(outcome.light.cause, Some(FailureCause::Timeout));
        assert_eq!(outcome.light.latency_ms, 5_000);
        assert_eq!(outcome.strong_reason, Some(StrongReason::NotSure));
        assert_eq!(
            outcome.verdict,
            Verdict::Ask {
                class: "publishing".to_owned()
            }
        );
    }
}
