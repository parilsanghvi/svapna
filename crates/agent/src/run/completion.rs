//! Layer 5 in a gate run (O5 G, K7, H8): the completion judge asked about the one tree, between the guard and the commit.

use std::sync::Arc;

use serde_json::Map;
use svapna_judge::{CompletionCall, CompletionCalls, CompletionJudge, MeterHandle};
use svapna_protocol::{ChatEvent, GateLayerKind, ProjectConfig};
use svapna_provider::clock::BoxFuture;

use super::gate::Running;
use super::{Fault, Loop, Recorder, blocking};
use crate::auto::StoreMeter;
use crate::gate::{self, Facts, GatePass, NoInput};
use crate::workspace::TakenTree;

/// How layer 5 ended.
pub(super) enum Asked {
    /// It holds nothing back (H1, H3, H4), or wasn't asked (G3).
    Passed,
    /// The task's first `notDone`, with its reasons (H2).
    NotDone(String),
    /// Stop or Mark done came during it (K7).
    Stopped,
}

/// Writes each call's record as it returns, so a crash during the re-ask keeps the first (D3).
struct Logged<'a> {
    rec: &'a Recorder,
    run: u32,
    content: &'a str,
    sha256: String,
    calls: Vec<CompletionCall>,
}

impl CompletionCalls for Logged<'_> {
    fn returned(&mut self, call: CompletionCall) -> BoxFuture<'_, ()> {
        Box::pin(async move {
            let record = gate::call_record(
                &call,
                &self.rec.task_id,
                self.run,
                self.content,
                &self.sha256,
            );
            self.rec.log(record).await;
            self.calls.push(call);
        })
    }
}

impl Loop {
    pub(super) async fn ask_completion(
        &mut self,
        config: &ProjectConfig,
        tree: &TakenTree,
        pass: &GatePass,
        going: &mut Running,
    ) -> Result<Asked, Fault> {
        if tree.is_start() || !gate::completion_will_run(&config.criteria) {
            return Ok(Asked::Passed);
        }
        self.rec
            .put(
                ChatEvent::GateProgress {
                    task_id: self.rec.task_id.clone(),
                    run: going.run,
                    layer: GateLayerKind::Completion,
                    name: None,
                    index: None,
                    count: None,
                },
                Map::new(),
            )
            .await?;
        let judge = self.services.completion.now();
        let content = self
            .completion_content(&judge, config, tree, pass, going)
            .await?;
        if self.gate_over(going) {
            return Ok(stopped(going));
        }
        let outcome = match content {
            Err(NoInput::Stopped) => return Ok(stopped(going)),
            Err(NoInput::Outcome(outcome)) => outcome,
            Ok(content) => {
                let meter = MeterHandle {
                    owner: self.rec.task_id.clone(),
                    chat_id: Some(self.rec.chat_id.as_str().to_owned()),
                    meter: Arc::new(StoreMeter {
                        store: Arc::clone(&self.rec.store),
                    }),
                };
                let mut calls = Logged {
                    rec: &self.rec,
                    run: going.run,
                    content: &content,
                    sha256: crate::rules::sha256_hex(content.as_bytes()),
                    calls: Vec::new(),
                };
                let verdict = tokio::select! {
                    biased;
                    () = self.cancel.cancelled() => None,
                    () = going.cancel.cancelled() => None,
                    verdict = judge.judge_rendered(&content, &meter, &gate::NoUserQuota, &mut calls) => Some(verdict),
                };
                let calls = calls.calls;
                match verdict {
                    Some(verdict) if !self.gate_over(going) => judge.outcome(verdict, calls),
                    _ => return Ok(stopped(going)),
                }
            }
        };
        let not_done_before = self.rec.history.gate().not_done(&self.rec.task_id);
        let layer = gate::completion_layer(outcome, not_done_before);
        let failed = (layer.state == svapna_protocol::GateLayerState::Failed)
            .then(|| layer.verdict.as_ref().and_then(|v| v.reasons.clone()))
            .flatten();
        going.layers.push(layer);
        Ok(failed.map_or(Asked::Passed, Asked::NotDone))
    }

    async fn completion_content(
        &self,
        judge: &CompletionJudge,
        config: &ProjectConfig,
        tree: &TakenTree,
        pass: &GatePass,
        going: &Running,
    ) -> Result<Result<String, NoInput>, Fault> {
        let store = Arc::clone(&self.rec.store);
        let chat = self.rec.chat_id.clone();
        let task_id = self.rec.task_id.clone();
        let services = Arc::clone(&self.services);
        let cancel = Arc::clone(&self.cancel);
        let (config, tree) = (config.clone(), tree.clone());
        let (guard, layers) = (pass.guard.clone(), going.layers.clone());
        let judge = judge.clone();
        blocking(move || {
            Facts {
                env: &services.workspace_env,
                store: &store,
                chat: &chat,
                task_id: &task_id,
                config: &config,
                layers: &layers,
                tree: &tree,
                guard: guard.as_ref(),
                held_keys: &*services.held_keys,
                cancel: &cancel,
            }
            .content(&judge)
        })
        .await
        .ok_or(Fault)
    }
}

fn stopped(going: &mut Running) -> Asked {
    going.layers.push(gate::completion_stopped());
    Asked::Stopped
}
