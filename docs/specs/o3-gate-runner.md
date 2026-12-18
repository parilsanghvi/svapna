# Spec O3: the gate runner (layers 3 and 4, retries, escalation)

**Status:** reviewed and decided by Paril, 13 Dec (PR 175 review). O3-Q1 to O3-Q12 are settled (see "Decisions (Paril, 13 Dec)"); O3-Q13, raised by the review, goes to Paril and is marked "(pending Paril, O3-P1)". Fable's rulings of 18 Dec are under "Settled by the reviewer". Base main 9d36957. It cites the O1 spec as Paril decided it on 13 Dec (a9dbe86 and cb7994c, all of O1-Q1 to O1-Q14 settled) and the O4 spec as Paril decided it (45af4e2, PR 174, O4-Q1 to O4-Q7 settled). The `O3-` prefix keeps them apart from Paril's Q1 to Q15 of 11 Dec, which plain "Qn" means here. Spikes K1 and K2 (O0-K) ran on 18 Dec; their results are applied (Z3 to Z5).

**Package:** O3 of V2.3 (issue #138), in the [package plan](../plans/v2.3-packages.md) of 11 Dec. **Decided design:** [onboarding-and-gates.md](../deep-dives/onboarding-and-gates.md) sections 6 to 9, 10 (the hook only) and 12; Paril's calls Q4, Q6, Q8 and Q11; the reviewer's settled items S1, S2, S8, S10, S11, S17, S18, S19, S20, S23, S25 and S27, and structural call B3 (Paril, no veto, 11 Dec); [architecture.md](../architecture.md) section 4 (gate order), section 5 rule 1 (task boundaries) and section 8 (agent code runs before review in every mode), as PRs 171 and 172 amended them. **Builds on:** P1.4 (T2, K2, H32), P1.5 (Stop S1 to S3, repair R2), P1.6 Q5 (queued messages), P2.2 K1 to K7 (the task commit), P2.3 (the runner X, environment E, jobs J, limits T, Stop K, output O, result R), P2.4 (L1, L3, L8, prompts A1 to A5), P2.5 (`finish_task` F, closing C, the task actions X), P2.8 B1, A1 (O3, S1, S2 to S2f, V2), A3 (M9, D1, F1, J1, J4, C3 to C6, P3, P5, P8, P10, S1, S2, S5, S6, G1, R1, R2), A4 W, O1 (C3, H4, H5, I1, I3, I4, X2), O4 (the guard, I4, E, G8, W1, W2).

Auto is released (`AUTO_RELEASED = true`, `crates/protocol/src/auto.rs`; Paril, 11 Dec), and A1 to A4 are merged (`PROTOCOL_VERSION` 9). So of the plan's "after A3 and after O8's notice bump", only O8 still holds back O3's Auto branch (PR3, ordered by PR4).

## What this package delivers

When the agent calls `finish_task` on a task that changed files, svapna runs the project's checks before it commits: the tests (layer 3), then the constraints (layer 4), one at a time in the chat's private copy, with no permission prompt, stopping at the first failure. The chat names the running check and offers Stop. A failure goes back to the agent as `finish_task`'s result, with the check's name, its exit code and the head and tail of its output, and the task stays open. After the project's number of failed runs, svapna asks the user what to do, first asking the agent for a plan when the project says so. When the checks pass, svapna takes one tree of the copy, lists the files the checks changed, and commits that tree as the task's one commit; the task's divider gets the results. Records bracket each run, so a run cut off by Stop or a restart is told apart and costs no retry. Mark done runs no check. In Auto chats, a check that would run a script svapna doesn't know asks first, and a command the user denied or the judge blocked in the task asks again. O3 leaves hooks for the completion judge (O5) and the review floor (O6), stubbed until they land.

## Where it lives (L)

- **L1 Module.** A new `gate` module in `svapna-agent` (structural call B3), beside `task.rs` and `workspace/`, which it drives. The loop's `finish_task` path (`Run::finish` in `crates/agent/src/run.rs`) calls it before P2.5 C1's close.
- **L2 Reuse.** Each check runs through P2.3's runner (`crates/agent/src/shell/run.rs`). Trees and the commit are P2.2 K1's staging and commit (`crates/agent/src/workspace/commit.rs`), split so the gate can take a tree and later commit that same tree (T1, T5). Auto's stops reuse A3's predicate, holding, prompt and task-check code (`crates/agent/src/auto/`).
- **L3 Daemon.** `crates/daemon/src/chats.rs` relays the new events, takes `gate.answer` (P4), routes Mark done during a gate (M2), and stores O1's config-change events as task facts (W3).
- **L4 Config.** O3 reads the project's config only through O1's `ProjectConfigBook` (`crates/agent/src/project_config.rs`, beside `rules.rs`; O1-Q13 (b)): I1's state and `current`, and I3's change events (W5). It never reads the file itself.
- **L5** No new crate, file kind or knob. The knobs O3 reads are O1's.

## Before the gate (B)

- **B1 Where.** The gate is part of the `finish_task` call, after P2.5 F2's clean-turn rule lets the call close the task. The call has no result until the gate ends, and the chat stays `running`.
- **B2 Read-only.** A chat with no ready clone (read-only, `failed` or `damaged`) runs no gate: P2.5 F5 closes the task with no commit. The checks run only in the clone (deep dive 7).
- **B3 No changes** (deep dive 7 step 1). svapna takes tree T0 of the clone's work tree in svapna's kept index (P2.2 G9), never a new temporary index and never the clone's, with exactly P2.2 K1's staging rule, its handling of same-size edits included, so the tree the checks ran on and the tree committed can't differ (Z4). Preparation's `sync_indexes` leaves that index warm: K1 measured 0.25 to 0.5 s per tree on E: (Dev Drive) and 1.0 to 1.7 s on C: (NTFS) for a 50,000-file clone, against 38 to 60 s on C: and 10 to 14 s on E: for a cold or new index. When T0 equals the start commit's tree, no gate runs and the task closes as P2.5 C1 does, with "no changes". This is the same test as P2.5 C4's "nothing changed", so the two never disagree, and T0 is the "before" side of "changed by checks" (T3). P2.5 R1's stat-only check is not used here.
- **B4 Config held** (S2; O1 H5). svapna then reads O1 I1's `view`. While its state is `changedOutside` or `unreadable`, no check runs and nothing is read from the file for the gate. `finish_task` gets an `error` result saying the checks wait for the user to acknowledge the project's settings, and the run ends `waiting` with no further model call (O3-Q4), so the gate stops on the acknowledge card (O1 H5). The task stays open; no gate run starts and nothing is counted. The app shows O1's acknowledge card from `projectConfig.status` (O1 P4; O9a). After the acknowledgement, the user's next message continues the task (P2.5 O1), and the agent's next `finish_task` runs the gate. Mark done works as always.
- **B5 Nothing to run.** When the config has no layer 3 or layer 4 check, and the layer 5 hook says it won't run (H1), no gate run starts. The task closes as P2.5 C1 does, with `checks: "noneRan"` and no gate records (O3-Q5). Empty gates give no signal (architecture 6).
- **B6 Snapshot.** Otherwise a gate run starts. It reads O1 I1's `current` once: the checks, `gateRetries`, `escalation`, and the two gate-surface lists it passes to O4 (W1). A config change during the run applies from the next run. The run stores `gateStarted` before anything else (D2; S27).

## Running the checks (C)

- **C1 Order** (architecture 4; deep dive 8, 9). Layer 3's checks in config order, then layer 4's (O1 C3), one at a time. Layer 4 runs only after every layer 3 check passed. The run stops at its first failing check.
- **C2 Runner.** Each check runs through P2.3's runner as an agent command does: a fresh shell of the machine's kind (P2.3 B), its own command job inside the agent job (J1, J2), standard input the null device (X6), output in one pipe (X7), leftovers killed when the shell exits (X11). The text run is the check's `command` exactly (X3). A command line that wouldn't fit (X4) is a check that can't start (C6).
- **C3 Folder.** The working folder is the check's `folder` (O1 C3) under the clone's root, not the chat's start folder (P2.3 X5). It must exist as a folder, and no component from the clone's root down may be a link, junction or other reparse point, as P2.8 G4 requires of touched paths. Otherwise the check can't start, with that reason (O3-Q6).
- **C4 Environment** (deep dive 8). P2.3 E1 to E4, held keys removed (E2), in every mode. A check never runs with an empty held-keys list: when the keys can't be read, it doesn't start (C6); in an Auto chat, A3 G1's credential reset too (U5). So a check gets the environment an agent command gets in the chat's mode at that moment.
- **C5 Time limit** (S10). The runner's limit is the check's `timeoutMinutes` (O1 C3). It is not cut to `shell.max_timeout_seconds` (P2.3 T1), whose default of 600 seconds would cut a 60-minute check.
- **C6 Pass and fail.** Exit code 0 passes (deep dive 8). Any other exit code fails, as does a timeout (P2.3 T2, no exit code) and a check that can't start: C3's folder, P2.3 R2's launch failure, X4's length, or P2.3 E2's refusal when svapna can't read the keys it holds (`KEYS_UNREADABLE`, `crates/agent/src/shell/run.rs`), which the gate reports as `couldNotStart`, never as a run with empty held keys (O3-Q6; Paril, PR 175 review). U2's `targetChanged` is one more (U2).
- **C7 No prompt** (Q8). No check gets a permission verdict, and the rules list doesn't apply, user deny and ask rules included (O3-Q7). Only U's stops ask: U3's sticky denials and blocks in every mode (O3-Q2 (b)), and U2's unknown scripts in Auto. No check writes P2.4 L3's `permission` record or L8's `started` marker; `gateStarted` and `gateProgress` serve repair (R2).
- **C8 Progress.** Before each check starts, the run stores `gateProgress` (P3). The app's status line names the running check from it and offers Stop, which is `chat.cancel` (P1.5; R1).
- **C9 Mode changes.** The chat's mode is read as each check starts; a change during a check applies from the next one (A3 M9).
- **C10 Log.** Each check that started writes one `log.jsonl` record, beside P1.4 H32's `toolCall` records: `{ type: "gateCheck", taskId, run, layer, name, outcome, exitCode, timedOut, stopped, leftoversStopped, shell, durationMs, output }`, with `output` P2.3 O3's log copy (redacted, at most 1 MB). The command text is in no gate record; `gateStarted`'s stored `configHash` (O1 H1) names the config the run used, since commands may hold secrets (O1 R2) (O3-Q8).

## A failure (F)

- **F1 What the agent gets** (deep dive 7 step 5, 8). A failed check makes `finish_task`'s result an `error` holding: the layer (`tests` or `constraints`); the check's name; its exit code, or that it timed out after N minutes, or why it couldn't start; and its output (F2). The command is not repeated: the agent has it from the context slot (O1 X2). The wording is O0-P's (plan, O3 "Prompt"); O3 fixes only these fields.
- **F2 Output cut** (S11). The output is P2.3 O2's model copy before O2's own cut: escape sequences removed, carriage-return progress collapsed, redacted by P2.3 O4's two passes. When it is longer than 8,000 characters (Unicode scalar values), the agent gets the first 4,000 and the last 4,000, with P2.3 O2's marker line between them giving the number left out. Empty output reads `(no output)`. The log keeps P2.3 O3's larger copy (C10).
- **F3 The task stays open** (S1). Nothing is committed or reset. The run stores `gateFinished` with `result: "failed"` (D3), then the result. Calls after `finish_task` in its turn get the `notRun` result they get today (`NOT_RUN_FINISHING`, `crates/agent/src/tools/finish_task.rs`).
- **F4 Display.** The tool line reads `checks failed: <name>`, the name cut to 60 characters with control and bidi characters shown as spaces, as P2.3 R1 cuts a command.
- **F5** The failed run counts one retry (deep dive 7 step 5); E decides whether the loop goes on.
- **F6 Breaker.** The result is `error`, so P1.4 K2 counts it: three identical `finish_task` calls in a row that each fail stop the run with `repeatedToolFailure`. E is applied first: a failure that escalates ends the run as E4 or E5 says, never as K2.

## Retries and escalation (E)

- **E1 Counting** (S27; Q11). The task's failed runs are its `gateFinished` events with `result: "failed"`, whatever failed: a check, or layer 5's first `notDone` (H2). Stopped, cut-off and cancelled runs count nothing (M2, R1, R2).
- **E2 Allowance** (Q4). The number of failed runs the task may send back to the agent is the failing run's `gateRetries` (B6; 0 to 10, default 2), plus one for each "Let it try again" answer in the task (E6).
- **E3 Within the allowance.** When the task's failed runs, this one included, are at most the allowance, the failure goes back to the agent (F) and the loop goes on with the next model call. So with the default 2, the first two failed runs go back and the third escalates; with 0, the first escalates (O3-Q1).
- **E4 Escalation `ask`** (deep dive 6, 7 step 6). Beyond the allowance, the result is still stored (F1). Then the run stores the gate card, `gateCard` (P4), and ends `waiting` with no further model call. The card offers Let it try again, Mark done anyway and Keep working; its copy, such as "Checks still fail after 2 tries", is O9c's.
- **E5 Escalation `showPlan`** (deep dive 6, 7 step 6; O3-Q11). Before the card, one model call asks the agent for a plan:
  - The request carries the agent's role (`wake`), model, system instruction and tool declarations, byte for byte as the agent's calls do, so the cached prefix holds. It sets a new no-tool-calls mode on `CallRequest` (`crates/provider/src/types.rs`), which `request_body` (`crates/provider/src/gemini/request.rs`) emits as `toolConfig: { functionCallingConfig: { mode: "NONE" } }` while `tools` stays byte-identical, so tool calls are refused and the prefix is unchanged. P1.3's `countTokens` request takes the same body, so its estimate matches; `FakeProvider` records the mode (O3-A13). PR2 adds this to `crates/provider`, which the plan's O3 Touches leaves out.
  - Its history is the task's history as the next agent call would send it: the failure result last, then a harness note of kind `planRequest` (text O0-P's), stored before the call.
  - The answer is stored as a model message (P1.4 M5) and shown above the card. Then the run stores `gateCard`, then `taskState waiting`; R7 repairs a cut between any two of these. A function-call part in the answer is not run and not stored.
  - The call is metered as an agent call owned by the task. There is no call cap (P1.4 K1's cap was dropped on 29 Nov; Z1). When the call fails with any of P1.4 L7's errors, there is no plan: the card says so (`plan: "unavailable"`), and the run still ends `waiting`. A Stop cancels the call; the run stops as P1.5 says, and no card is stored.
- **E6 Let it try again** (`gate.answer` with `tryAgain`). It adds one to the allowance (E2), stores a harness note of kind `gateRetry` (text O0-P's), and starts a run that continues the task as a sent message does, with a model call next (O3-Q10). The note is a run start: `RunStart` in `crates/agent/src/tail.rs` and the run detection in `crates/agent/src/repair.rs` treat a `gateRetry` note as they treat a user message or a resume (R9).
- **E7 Mark done anyway** (`markDone`). The task closes as `task.markDone` does (M1): no check runs (Q6). The answer is recorded (S8: every override is a user click, recorded). After P2.2 K1 succeeds, `taskFinished` is stored first, its mirror's `cardAnswers` already holding the answer, then `gateCardAnswered`. If K1 fails, nothing is stored and the card stays pending (P2.5 C5). Repair appends a missing `gateCardAnswered` (R8). The override doesn't raise the floor by itself; layer 6 still applies by paths (deep dive 7; O6).
- **E8 Keep working** (`keepWorking`). It stores the answer and nothing else. The user writes in the composer, and the next message continues the task (P2.5 O1). It adds nothing to the allowance, so the task's next failed run shows the card again (O3-Q10).
- **E9 Pending card.** A card is pending from its `gateCard` until it is answered, its task ends, or a new gate run of its task starts. A message sent or queued into the task answers it as Keep working first. When a queued message is waiting as the run would store the card, no card is stored and no plan is asked: P1.6 Q5 delivers the message, and it counts as Keep working (P2.5 R1's precedent).

## A pass and the one tree (T)

- **T1 The one tree** (S23). Once every layer 3 and layer 4 check has passed and the last check's run has returned, its job killed and empty (P2.3 X11), svapna takes tree T1 of the clone's work tree, in the same kept index with the same staging rule as T0 (B3; Z4). No process in the check's job writes to the clone after this (K1: 60 runs, no write after the runner returned). A process started outside the job, through WMI, Task Scheduler, a service or a COM broker, can; its writes are not in T1, so they are in neither the commit nor the review, and they count as the next task's changes, under that task's floor (architecture 8; Z3). With no layer 3 or layer 4 check (criteria only), T1 is taken at once.
- **T2 One tree for everything** (S23). The guard (W1), layer 5 (H1), the floor inputs (H3) and the commit (T5) all come from T1, never from a later look at the work tree.
- **T3 Changed by checks** (S23). The paths whose entry differs between T0 and T1, with P2.2 K4's statuses and no rename detection, in path order. They go on the record and on `taskFinished.gate` (D5, P2), for the review card (O6, O9c).
- **T4 Layer 5.** Then the layer 5 hook runs on T1 (H1). Its outcome can still fail the run (H2).
- **T5 Commit**. The run stores `gateFinished` with `result: "passed"`, then closes as P2.5 C1 does, with P2.2 K1 committing T1 itself instead of staging again. The rest of K1 is unchanged: the start commit from records, folding and flags (K2, K6), the message and trailers (P2.5 C2), the patch id. If T1 equals the start commit's tree (the checks undid every change), there is no commit, as P2.5 C4 says.
- **T6** `taskFinished` carries `checks: "ran"` and `gate` (P1, P2); the mirror record carries the full `gate` (D5). `finish_task`'s result and display are P2.5 F4's.
- **T7 Commit failure.** A K1 failure after a passed run is P2.5 C5: the task stays open and the run stops `commitFailed`. The passed run counts nothing.
- **T8 Then layer 6** decides what happens to the commit (deep dive 7 step 8; O6). Until O6 lands, P2.8 B1 brings the task back as today.

## Mark done and other ends (M)

- **M1 No gate** (Q6). `task.markDone`, and Mark done anyway (E7), close as P2.5 X2 does, with no check run, whatever the config. Close task and Discard run no gate either (deep dive 7).
- **M2 During a gate** (S17). `task.markDone` while the chat's run is between a `gateStarted` and its `gateFinished` (a gate prompt (U) or the layer 5 call included) no longer answers `chatBusy` (amends P2.5 X5). It cancels the gate, and the run closes the task as Mark done does:
  1. the running check's job is killed (P2.3 K1), a pending gate prompt is cancelled with `permissionCancelled` (P2.4 A4), or the layer 5 call is cancelled (H1);
  2. `gateFinished` with `result: "cancelled"`;
  3. `finish_task` gets an `ok` result saying the user stopped the checks to mark the task done (text O0-P's), and calls after it F3's `notRun`;
  4. P2.5 C1 with `by: "user"` and `closedAs: "done"`, K1 staging the work tree as Mark done does, with Mark done's message (P2.5 C2).

  `finish_task` is answered before the close, because `repair_close` (`crates/agent/src/repair.rs`) answers an unanswered `finish_task` only for an agent close (`pending.by_agent`), and an unanswered call would break every later request of the chat (Paril, PR 175 review). A cut after step 3 leaves the task open, with the gate cancelled and the call answered; the run ends as P1.5 R2 repairs it, and the user can Mark done again. When K1 fails at step 4, P2.5 C5 applies: nothing more is stored, the task stays open, the run stops `commitFailed`, and the method answers `commitFailed`; the gate stays cancelled. The method answers after these are stored (P2.5 Q27). The cancelled run counts no retry.
- **M3** Close task and Discard during a gate still answer `chatBusy` (P2.5 X5): Stop first.
- **M4** Past `gateFinished` (the commit, or the `showPlan` call), `task.markDone` answers `chatBusy` as P2.5 X5 says. While a card is pending the run has ended, so Mark done works as usual, and the card stops being pending (E9).

## Stop, restart and repair (R)

- **R1 Stop** (S27). `chat.cancel` during a gate kills the running check's job within one second (P2.3 K1), cancels a pending gate prompt (P2.4 A4), or cancels the layer 5 call (H1). The run stores `gateFinished` with `result: "stopped"`, `finish_task` gets P1.5 S2's "interrupted by the user", and the run stops `userStopped`. The task stays open (P2.5 X1), and no retry is counted.
  - **Stale git locks** (K2; Z5). Whenever a check's job is killed, on Stop, on a timeout (C6) or on Mark done (M2), svapna then deletes stale lock files in the clone's `.git`, once the job is empty and before any tree or commit: `index.lock`, `HEAD.lock`, `config.lock`, `packed-refs.lock`, and any `*.lock` under `refs`. It deletes them as files, never through a link, after P2.2 G4's checks. This is safe because no process of the job is alive and svapna's own git calls are serialised. One diagnostics line records it. Without it, a stale `HEAD.lock` or ref lock fails svapna's next commit.
- **R2 Restart** (S27). A daemon exit kills every check with the agent job (P2.3 J3, K2). At the next start, repair finds the `finish_task` call unanswered and its `gateStarted` with no `gateFinished`. It stores `gateFinished` with `result: "cutOff"` and no layers, then gives `finish_task` the `error` result "interrupted by a restart while the checks ran; the task is still open" (text O0-P's) in place of P1.5's `notRun`, then P1.5 R2's rows. No retry is counted. Repair writing the closing record follows P2.8 W5.
- **R3 After a pass.** A crash between a passed run's `gateFinished` and `taskFinished` leaves the task open (P2.5 C7), and repair gives `finish_task` R2's result. Once `taskFinished` is stored, P2.5 C7 completes the close.
- **R4** A gate prompt pending at a restart is cancelled first (P2.4 A5; A3 R1).
- **R5 Rebuilt state.** Failed runs, the allowance, the pending card and the config-edit facts come from the records, built in the chat's single load pass and updated on each append, as A3 R2 does. So a pending card survives a restart and can be answered after it; a test checks the rebuilt state equals the live one.
- **R6 No re-run.** Repair never runs a check again (P2.3 K2). A resumed task's agent sees R2's result and may call `finish_task` again, which starts a new run.
- **R7 Cut before `waiting`** (Paril, PR 175 review). A run that ends `waiting` on a card (E4, E5) or on a held config (B4) is repaired to the same end:
  - When the records end with a failed run beyond the allowance (E3) and no `gateCard` after it, repair stores the card, then `taskState waiting`, instead of P1.5's `waiting` with no card. Under `showPlan`, `plan` is `shown` when the plan's model message ended (`messageEnded`), else `unavailable`; a cut plan call is not made again.
  - When the records end with a pending `gateCard`, or with B4's held-config result, and no `taskState`, repair stores `taskState waiting`, not `interruptedByRestart`. B4's result carries a stored-only `gate: "held"` marker (P1.4 M6), so repair can tell it from another `error`.
- **R8 Cut in Mark done anyway.** When `taskFinished` holds a card answer in its mirror and the `gateCardAnswered` is missing, `repair_close` appends it (P2.5 C7).
- **R9 A retry's run.** A run started by a `gateRetry` note is repaired as any run (P1.5 R2): the tail and repair find it as a run start (E6).

## Auto chats and sticky checks (U)

- **U1 When.** U2 applies to a check that starts while the chat is in Auto (C9); U3 applies to every check, in every mode (O3-Q2 (b); Paril, PR 175 review: a switch to a stricter mode never drops a sticky denial or block). U2 needs Auto with no A3 D1 cause: with one, Auto acts exactly as Ask (A3 D1), no `Mode::Auto` verdict decides anything (A1 C1), and S19's stop doesn't apply. U5 applies in degraded Auto too (A3 G1). A chat with no clone runs no gate (B2).
- **U2 Unknown scripts** (S19). Before the check starts, svapna asks the engine about the check's command as the `run_shell` action P2.4 L1 would build (P2.1 T3), in `Mode::Auto`, with A3 S1's predicate, the check's folder as the folder relative paths resolve against, and the chat's rules. It uses only the report and the verdict's `unpinnedRun` reasons (A1 O3, S2 to S2f). Every other reason, rule and decision is ignored, since checks run without layer 2 and without the judge (Q8). With an `unpinnedRun` reason, svapna raises A3's prompt before the check runs:
  - `permissionAsked` with the `finish_task` call's id, `tool: "run_shell"`, the command as `summary`, the reasons, `scripts` (A3 S6), `stop: { kind: "structural" }`, allow once and deny only (A3 P3), and `gateCheck` (P5);
  - an allow pins what A3 S5 pins;
  - every run file the predicate can hold, known or just allowed, stays held until the check's run ends (A3 S2);
  - A3 P5's re-check runs at the answer. Where the target changed while the prompt waited, no denial is stored (the user allowed; nothing sticks), the check doesn't run, and it fails as `couldNotStart` with reason `targetChanged` (C6), so the run fails as F says. A changed file never makes a layer "not run" or skips later checks (Paril, PR 175 review).
- **U3 Denied or blocked in the task** (S20). Before the check starts, svapna computes its action key (A3 J4) and checks A3 C3 and C4. With a user denial or a sticky block for that key in the task, it asks: `permissionAsked` as in U2, with `stop` `deniedInTask` or `blockedInTask`, allow once and deny only (A3 C6, P3). An allow lifts the key (A3 C3, C4), and the check runs. When U2 applies too, one prompt carries both, in A3 F1's order: U2's reasons and scripts, U3's stop. U3 applies in every chat mode, as A3 C6 and N9 apply the task checks (O3-Q2 (b)). The key comes from A3 J4's report-only call, with `known_run: None` outside Auto.
- **U4 Deny** (S20). A deny at a U2 or U3 prompt is stored with its key (A3 P8), so it sticks for the task (A3 C4). The check doesn't run, its layer is recorded "not run" with reason `denied`, the layer's later checks are skipped, and the gate goes on with the next layer (O3-Q3). Such a run doesn't fail: it can pass and commit, and the floor is at least `approve` (S20; O6, through H3).
- **U5 Environment** (A3 G1). Every check started while the chat is in Auto, degraded or not, gets G1's three variables. So does a check allowed at a U2 or U3 prompt raised in Auto, even after a switch to another mode. G2 never applies, since no gate prompt is a `judge` prompt.
- **U6 No judge** (Q8). No check reaches A2's judge, and no `autoVerdict` is stored. The notice says project checks run without the judge (O8).
- **U7 Prompt records.** A gate prompt's `permissionAsked` and `permissionAnswered` are ordinary records. A3 P10's `pendingAskId` and A4 W's notification apply; a deny counts in A3 J1's `taskDenials`. Checks are not tool calls, so they don't enter J1's `earlierActions`.
- **U8 Order.** No check runs in an Auto chat until PR3, which merges with or after O8's notice bump (PR4; plan "The notice before Auto paths").

## Hooks for later packages (H)

- **H1 Layer 5** (O5). After T1 and the guard (W1), the run calls the hook with T1, the start commit, the guard's sections (O4 D1) or none, and the passing layers' check names and results, without output (Q10). Before a run starts, the hook answers whether it will run (B5): O5 runs only when the project has criteria (Q12), and never on a task with no change (B3). It returns `skipped`, `done`, `notDone { reasons }`, `unsure` or `couldNotRun { cause }`. While it runs, `gateProgress` names layer `completion`, and Stop and Mark done cancel it (R1, M2). Until O5 lands, it says it won't run and returns `skipped`.
- **H2 Its answer** (Q11; architecture 4, 5). `skipped` and `done`: the run passes. The task's first `notDone`: the run fails like a failed check (F), with the judge's reasons, as the judge's words (S25), in place of output, and counts one retry; E applies, escalation included. A second `notDone` in the task, `unsure` or `couldNotRun`: the run passes and commits T1, and the answer goes to the floor (H3). The reasons' cap and stamp are O5's (S25).
- **H3 Floor inputs** (O6). At every close, the run hands O6's hook: the guard's result (W1) or none; the task's failed runs (Q14: a second failed run is a struggle signal); each layer recorded "not run" after a deny, with its reason (S20); layer 5's answer (H2); T3's "changed by checks". O6 adds its own inputs (critical paths, P2.8 G7, the agent's `review` argument, the third Auto block, S2), and computes the floor for closes with no gate run (O4-Q7). Until O6 lands, the hook does nothing, and P2.8 brings the task back as today (T8).
- **H4 Seams.** Both hooks are plain functions in the `gate` module. Landing O5 or O6 changes no record O3 writes: it fills fields O3 leaves out (D5).

## Wiring O4 and O1 (W)

- **W1 Guard** (O4 W1). On each run whose layers 3 and 4 passed, after T1 and before layer 5, O3 calls O4's guard with T1's changes against the start commit (P2.2 K4's list; O4 I1), the run's `testFiles` and `checkConfig` (B6), the clone's root (O4 I3), the run files (W2) and the config-edit facts (W3). It records the flag, `raisesFloor` and the causes (D5), and hands the sections to layer 5 (H1) and the result to O6 (H3). Until O4 merges, O3 records `surface: null`, never `none`.
- **W2 Run files** (O4 I4; O4-Q4). For every layer 3 and layer 4 check in the run's config, whether or not it ran, the `runs_file` and `run_files` of an engine report in `Mode::Auto` from the check's folder. In an Auto chat, U2's report serves for each check that ran. Otherwise it is a report-only engine call with no predicate, as A3 J4's key call is: no file is opened, hashed or held.
- **W3 Config-edit facts** (O4 E; O4-Q2, O4-Q3, O4-Q6; O1 R1). Each fact is stored when it happens, so it survives a restart: `configEdited { taskId, at, edit, hash }` in the chat's `tasks.jsonl`. O3 turns the records into O4's booleans (O4 E5) and passes them in (O1 readers table, cb7994c).
  - **Task start.** When a task opens, its start record in `tasks.jsonl` (P2.5 O2) gains stored `configHash` and `configState`, from O1 I1, the baseline for `outside` (O4 E3).
  - **`inApp`** (O4 E1). On each O1 I3 event with cause `set`, the daemon stores a record with `edit: "inApp"`, the new hash, and `gateChange`: whether `test`, `constraint`, `criteria`, `testFiles` or `checkConfig` changed. O1 I3 fires after `set` has updated `current` and carries only `{ projectId, cause, state, hash }`, so the daemon can't compare before and after. The default: O1 I3 gains `gateConfigChanged: bool`, which `set` computes from the values it replaced; this amends O1 I3 (pending Paril, O3-P1; Fable recommends (a): `gateConfigChanged` on O1 I3). Only records with `gateChange` true count as `inApp`; every record's hash counts as app-written for `outside`.
  - **`outside`** (O4 E3). On an O1 I3 event with cause `read`, the daemon stores `edit: "outside"` when the hash differs from the task-start hash and from every app-written hash in the window, or the state is `changedOutside` or `unreadable` and the task started `ok`. Cause `acknowledged` never stores it, so accepting a hold that predates the task doesn't flag the task.
  - The agent loop writes `agentWrite` when the user allows, at an always-ask prompt (P2.1 R5; a hard stop in Auto, A1 O3), an action that writes a path O1 I4 names.
  - The guard gets the facts stored before its call (O4 E4). O6 reads the same facts when it calls O4 where no gate runs (O4 W3).
- **W4 Test files at the start** (O4 G8; O4-Q5). At a close that follows a gate run, O3 lists the start commit's files with harness git (`ls-tree -r --name-only`) and records O4's answer as `testFilesAtStart`; `null` until O4 merges. On Mark done and Mark done anyway, O6 records it when it calls O4 on the commit (O4 W3, O4-Q7), with the same listing, so V2.5's reward facts aren't `null` there once O6 lands; until then they are.
- **W5 What O3 reads from O1** (O1 readers table). I1's state (B4); while `ok`, `current`'s `test`, `constraint`, `gateRetries` and `escalation`, plus the two lists it passes to O4 (W1); and I3's events (W3).

## Records (D)

- **D1 Where** (O3-Q8). The gate's events are chat events, stored in `messages.jsonl` with their own `seq` and sent to subscribers, as `autoVerdict` is: `gateStarted`, `gateProgress`, `gateFinished`, `gateCard` and `gateCardAnswered`. The task's summary goes into the `finished` mirror in `tasks.jsonl` (D5), the config-edit facts into `tasks.jsonl` (W3), and check output only into `log.jsonl` (C10).
- **D2 `gateStarted { taskId, run, callId }`** is stored before anything of the run runs (S27), with a stored-only `configHash` (O1 H1), never sent (P1.4 M6). `run` numbers the task's gate runs from 1, cut-off ones included.
- **D3 `gateFinished { taskId, run, result, layers, failed? }`.** `result` is `passed`, `failed`, `stopped`, `cutOff` (a restart, R2) or `cancelled` (Mark done, M2). `layers` lists the layers that started, as P2's `GateLayer`; it is empty for `cutOff`. `failed` names the failing layer and check, or layer `completion` (H2). There is exactly one per `gateStarted`, from the run or from repair.
- **D4** `gateProgress`, `gateCard` and `gateCardAnswered` are P3's and P4's.
- **D5 The `finished` record's `gate`** (amends P2.5 C3; deep dive 12; plan O0-D, "P2.5 C3 (O3)"). Today it is `{ ran: false }`. It becomes `{ ran, runs, failedRuns, allowance, changedByChecks, surface, testFilesAtStart, cardAnswers }`:
  - `runs`: every gate run of the task, cut-off ones included, each `{ run, result, startedAt, layers, failed? }`;
  - `ran`: whether `runs` holds a passed or failed run;
  - `failedRuns` (E1) and `allowance` (E2), at the close;
  - `changedByChecks`: T3's paths for a gate pass, else empty;
  - `surface`: O4's `{ flag, raisesFloor, causes }`, or `null` when not computed (W1);
  - `testFilesAtStart`: W4's answer, or `null`;
  - `cardAnswers`: each `{ answer, at }` (S8).

  O5 adds the judge's verdict, reasons and model, and O6 the floor, its reasons, the agent's recommendation, the raises, the final level and the review answer (deep dive 12).
- **D6 Facts only.** No outcome label (S9) and no reward rule (S6).
- **D7 Old records.** A `finished` record whose `gate` is only `{ ran: false }` reads as a task with no gate run.

## Protocol (P)

- **P1 `taskFinished`.** `TaskChecks` gains `ran`. `taskFinished` gains `gate?: TaskGate`, present exactly when `checks` is `ran`: when the task had a passed or failed gate run, also when it then closed by Mark done (O3-Q9).
- **P2 `TaskGate { runs, failedRuns, last, layers, changedByChecks, surface }`.** `runs` counts the task's passed and failed runs; `last` is the last such run's `result`; `layers` is that run's; `changedByChecks` is T3's, empty unless `last` is `passed`; `surface` is `{ flag, causes }`, or `null`.
  - `GateLayer { layer, state, reason?, checks }`: `layer` is `tests` or `constraints` (O5 adds `completion`); `state` is `passed`, `failed`, `notRun` or `stopped`; `stopped` (a `stopped` or `cancelled` run) appears only in `gateFinished.layers` (D3) and the mirror's `runs` (D5), never in `TaskGate`, whose `last` is `passed` or `failed`; with `reason` `denied` for `notRun` (U4); `checks` are the checks that started.
  - `GateCheck { name, result, exitCode?, durationMs }`: `result` is `passed`, `failed`, `timedOut`, `couldNotStart` or `stopped`.
  - A layer that never started is absent: the strip shows each layer that ran (deep dive 7 step 7).
- **P3 `gateProgress { taskId, run, layer, name?, index?, count? }`.** `index` (from 1) and `count` are among the layer's checks; layer `completion` (H1) has no name.
- **P4 The gate card** (O3-Q10).
  - `gateCard { taskId, cardId, failedRuns, allowance, plan? }`, with `plan` `shown` or `unavailable` under `showPlan` (E5).
  - `gateCardAnswered { cardId, answer }`, with `answer` `tryAgain`, `markDone` or `keepWorking`.
  - Method `gate.answer { chatId, cardId, answer }` answers `{}`, or for `markDone` `{ taskId, commit? }` as `task.markDone` does (P2.5 X5). Errors, all -32602: `unknownChat`; `unknownCard` (not the chat's pending card, E9); `chatBusy`; `shuttingDown`; and for `markDone`, P2.5 X5's `workspaceBusy` and `commitFailed`.
- **P5** `permissionAsked` gains `gateCheck?: { layer, name }` on U's prompts.
- **P6** `HarnessNoteKind` gains `gateRetry` (E6) and `planRequest` (E5).
- **P7 Amended meanings.** `task.markDone` cancels a gate (M2). P1.4 T2's `waiting` also ends a run that stored a held-config result (B4) or a gate card (E4), not only a turn with no tool call.
- **P8 Bookkeeping.** `gate.answer` joins the relay's allow-list (P2.6 L1, `app/src-tauri/src/relay.rs`). The new events are stored chat events, so no latest-only key is added. Types are exported with ts-rs (P1.1 P2). `PROTOCOL_VERSION` goes up by one for the stack that carries these changes (plan, "Order and parallel work"): the next number at merge, 11 if O1's PR1 took 10. The PR lists every new wire name and on-disk field (P2.4 PR1).

## PR split and order (PR)

- **PR1 Runner and records.** L, B, C, F, T, R, W, D, P1 to P3, P8, P7's `waiting` for B4, H1 and H3 as stubs, and P2.2 K1's split (L2). PR1 and PR2 are one stack and merge together, so the gate is never on main without E's retry allowance: with no call cap, nothing else bounds a loop of failing runs (Z1). R7's held-config part lands here with B4. Needs merged: O1's PR1 (the book, I1, I3, I4, and I3's `gateConfigChanged` if O3-P1 (a) holds); spike K1 passed; O0-P with or before it (plan "One prompt change"). W1 is wired if O4 has merged, else it records `null`.
- **PR2 Retries, escalation and Mark done,** stacked on PR1 and merged with it (Z1). E, M2 to M4, P4, P6, P7, R7's card part, R8, R9, and `crates/provider`'s no-tool-calls mode (E5).
- **PR3 Auto stops.** U and P5.
- **PR4 Order.** A1 to A4 are merged, so A3 holds nothing back. The PR1 and PR2 stack can merge before O8. Until PR3, no check runs while the chat is in Auto: in an Auto chat `finish_task` closes as P2.5 C1 does (`checks: "noneRan"`, as before V2.3), and a switch to Auto during a gate stops the run as R1 does, with no retry. PR3 merges after O8's bump-and-copy PR, or in one stack with it, so no build runs a check in Auto under a notice that leaves it out (plan "The notice before Auto paths").
- **PR5 After O3.** O5 and O6 replace H1's and H3's stubs (plan step 3). O9c draws the status line, the card, the plan view and the strip once O3, O5 and O6 have merged (structural call B4). PR1 to PR3's tests pin O0-P's text.

## Not in O3

- The completion judge (O5); the floor, the hold and the review card (O6); the guard's rules (O4); the config file, its states and its acknowledge card (O1, O9a).
- The notice bump and its copy (O8); the install and the copied ignored files (O2); onboarding (O7).
- Every screen: the status line, the gate card, the plan view and the divider's strip (O9c).
- The wording of the new model-facing texts: `finish_task`'s description and results, and the two harness notes (O0-P).
- A gate on Mark done, Close task or Discard (Q6); typed per-task overrides (S8); a loosening knob (S7).
- A rule language or a model call in layer 4 (S5); a separate test writer, plan review or working in place (Q15).
- A sandbox for checks (parked; architecture 8): checks run with the user's rights.
- Orchestrator children's gates; any live model measurement.
- A notification for a pending gate card (O3-Q12).

## Must nots

- **N1** No check runs, and nothing from the file is used for the gate, while the config is `changedOutside` or `unreadable` (B4; S2).
- **N2** No check gets a permission prompt except U3's (every mode) and U2's (Auto), and no check reaches the judge (C7, U6; Q8).
- **N3** In Auto, no check runs a run file the predicate doesn't know without the user's allow, and no held run file can change while its check runs (U2; S19, A3 S2).
- **N4** A failed run never commits or closes the task, and a task never gets a second commit (F3; S1, P2.5 M1).
- **N5** A run cut off by Stop, a restart or Mark done never counts a retry (E1; S27, S17).
- **N6** The guard, layer 5, the floor inputs and the commit never use a tree other than T1 (T2; S23).
- **N7** No redaction-list value reaches the agent's result or the log, and the agent never gets more than 4,000 plus 4,000 characters of a check's output, plus the marker (F2; S11, P2.3 N3).
- **N8** Mark done never runs a check (M1; Q6).
- **N9** Only a user's card answer adds to the allowance; nothing the agent sends does (E2, E6; S8).
- **N10** The `showPlan` call never runs a tool and never changes the cached prefix's bytes (E5).
- **N11** Repair never runs a check again (R6).
- **N12** No gate record or log line holds a check's command or other config content (C10; O1 R2).
- **N13** No check runs in an Auto chat before PR3, and PR3 never merges before O8's notice bump (U8, PR4).

## Acceptance checks

Fixture clones in temporary folders, with checks that are small bash scripts; the agent loop on P1.3's fake provider, and A2 F2's fake judge in Auto; no model calls and no network (plan, O3 "Tests"). Timing checks take the best of several runs with generous bounds.

- **O3-A1 No changes.** `finish_task` on a task with no change runs no check (a check that touches a marker in the test's folder leaves no marker), stores no gate event, and closes with "no changes" and `checks: "noneRan"`. A change undone before `finish_task` counts as none.
- **O3-A2 Read-only.** In a read-only chat, `finish_task` closes with no commit and runs no check.
- **O3-A3 Held config.** With the config edited outside the app, and again with it `unreadable`: no check runs, no `gateStarted` is stored, `finish_task` gets an `error` result, the run ends `waiting` with no request to the fake provider, and the task stays open. After `projectConfig.acknowledge`, the next `finish_task` runs the checks. Mark done while held closes with no check run.
- **O3-A4 Nothing to run.** An empty config closes as P2.5 does, with no gate event. A config with only a layer 4 check runs that check alone.
- **O3-A5 Order and the first failure.** Layer 3 `[pass, fail, marker]` and layer 4 `[marker]`: the second check fails, no marker is written, `gateFinished` is `failed` and names the second check, and its `layers` holds layer 3 only.
- **O3-A6 No prompt.** In Ask and in Accept edits, with a user ask rule and a user deny rule both matching a check's command, the check runs, with no `permissionAsked` and no `permission` record.
- **O3-A7 Failure content.** A check exiting 3: the result names the layer, the check and exit code 3. A check printing 1 MB: the agent gets the first 4,000 and the last 4,000 characters around P2.3 O2's marker, with ANSI codes removed, and the log holds P2.3 O3's copy. A 40-character `FOO_TOKEN` value the check prints is redacted in the result and the log. Empty output reads `(no output)`.
- **O3-A8 Limits.** With `timeoutMinutes = 1`, a check that sleeps 5 minutes fails as timed out after about 60 seconds. With `shell.max_timeout_seconds = 2` and `timeoutMinutes = 1`, a check that sleeps 5 seconds passes.
- **O3-A9 Folder and environment.** A check runs in its `folder` (`pwd` prints it). A missing folder, and a folder reached through a junction the test makes, can't start, with the reason. A held key and `SVAPNA_HOME` set in the daemon's environment are absent in the check. With the keychain read failing, the check is `couldNotStart` and never runs.
- **O3-A10 The loop.** The agent edits, calls `finish_task`, gets the failure, edits and calls again, and the second run passes. The branch holds one commit; `taskFinished` has `checks: "ran"`, `gate.runs` 2, `failedRuns` 1 and the passing run's layers; the mirror's `gate.runs` lists both runs.
- **O3-A11 The one tree**. A check that writes a snapshot file and one that reformats a tracked file: both changes are in the commit and in `changedByChecks`. A check that leaves `sleep 2 && echo x > late.txt &` behind: `late.txt` is in neither the commit nor the clone 30 seconds later (an in-job writer; no case claims anything about writers outside the job, Z3). The commit's tree is T1, and the guard and the layer 5 stub got T1.
- **O3-A12 Retries and the card.** With `gateRetries = 2`, the first two failed runs go back to the agent; the third stores the card, and the run ends `waiting` with no request to the fake provider. With 0, the first failed run shows the card. Let it try again stores a `gateRetry` note and makes one model call, and the next failed run shows the card again. After Keep working, the next message continues the task, and its next failed run shows the card again. Mark done anyway closes with no check run and stores the answer in `cardAnswers`. A message sent while the card is pending answers it as Keep working.
- **O3-A13 `showPlan`.** The fake provider records the plan request: its system instruction and tool declarations equal the previous agent request's bytes, the request carries `toolConfig` mode NONE and `FakeProvider` recorded the no-tool-calls mode, and the history ends with the failure result and the `planRequest` note. A function call in the answer is neither run nor stored. The card follows with `plan: "shown"`. A scripted provider error gives `plan: "unavailable"`, and the run still ends `waiting`.
- **O3-A14 Stop.** A Stop during a sleeping check ends it within one second; `gateFinished` is `stopped`, `finish_task` gets "interrupted by the user", the task stays open, and the failed-run count is unchanged. A check killed while it holds `.git/index.lock` (and, separately, a ref lock): the lock is gone afterwards, a diagnostics line records it, and the next gate run commits.
- **O3-A15 Restart.** Records cut at every point between `gateStarted` and `taskFinished`, as P1.5-A3 sweeps: a cut before `gateFinished` is repaired with `cutOff` and R2's result, with no retry counted; a cut after a passed `gateFinished` leaves the task open with R2's result; a cut after `taskFinished` completes the close (P2.5 C7). Failed runs, the allowance and a pending card read the same after a restart, and the card can still be answered. R7: a cut after the plan's `messageEnded` and before `gateCard` gets the card and `waiting`; a cut after `gateCard`, or after B4's result, and before `taskState` gets `waiting`, not `interruptedByRestart`. R8: a cut between `taskFinished` and `gateCardAnswered` gets the answer appended. R9: a cut in a run started by Let it try again is repaired as a run.
- **O3-A16 Mark done during a gate.** `task.markDone` while a check sleeps: the check is killed, `gateFinished` is `cancelled`, the task closes with `by: "user"`, no later check runs, and the method answers with the commit. A cut between `finish_task`'s result and `taskFinished` leaves no unanswered call, and every later provider request is valid. A scripted K1 failure: the task stays open, the run stops `commitFailed`, the method answers `commitFailed`. Close task and Discard during a gate answer `chatBusy`.
- **O3-A17 Auto scripts** (S19). In an Auto chat, with a fake judge that fails the test if called: a check `./scripts/test.sh` that the agent changed asks with `unpinnedRun`, `gateCheck` and a diff. Allow once runs it held (a write to the script from another process during the run fails) and pins it, and the next gate run doesn't ask. The unchanged baseline script doesn't ask. A deny records layer 3 as `notRun` with `denied`, layer 4 still runs, the task commits, and the deny sticks for the task. A script changed by another process while the prompt waits: Allow stores no denial, the check fails as `couldNotStart` with `targetChanged`, and the run fails. No `autoVerdict` is stored.
- **O3-A18 Auto sticky checks** (S20). After a user deny of `npm test` as an agent call earlier in the task, the gate's `npm test` check asks with `deniedInTask`, and allow once runs it. A sticky block on the key asks with `blockedInTask`. In degraded Auto (the fake elevated cause), a changed script doesn't ask, and the denied key still does. In Ask and in Accept edits, the same denied key asks too, and after a switch from Auto to Ask a judge-blocked key still asks. A check in Auto sees G1's three variables; in Ask it doesn't.
- **O3-A19 Before PR3.** An Auto chat's `finish_task` closes with `checks: "noneRan"` and runs no check; a switch to Auto during a gate stops the run with no retry.
- **O3-A20 Guard wiring.** With O4 merged: a modified existing test gives `surface.flag` `weakening`; an app `set` that changes `test` while the task is open stores `configEdited` `inApp`, and the flag's causes hold it; an app `set` that changes only `defaultMode` stores a record with `gateChange` false and doesn't flag. Acknowledging a hold that was there when the task started doesn't flag; an outside edit found by a read during the task does. Before O4, `surface` and `testFilesAtStart` are `null`.
- **O3-A21 Wire and records.** `taskFinished` with `checks: "ran"` and `gate` matches golden JSON. A record with only `gate: { ran: false }` reads. `gate.answer` is on the relay's allow-list and answers `unknownCard` for a card that isn't pending. No gate event or log record holds a check's command. `PROTOCOL_VERSION` is one higher, and the generated TypeScript is fresh.

## Contradictions and gaps in the sources

- **P2.3 T1 against S10.** P2.3 cuts every command's limit to `shell.max_timeout_seconds` (default 600 seconds); S10 allows a check 60 minutes. S10 is the later, gate-specific decision, so C5 skips the cut.
- **P2.3 X5 against O1 C3.** P2.3 runs a command in the chat's start folder; a check's `folder` is relative to the clone's root (O1-Q1 (a)). C3 passes the check's folder to the runner.
- **P2.3 O2 against S11.** P2.3's model copy keeps 15,000 plus 15,000 characters; S11 keeps 4,000 plus 4,000 for a check. F2 applies S11 and reuses O2's cleanup and marker.
- **Q11 with no retry left.** The first `NOT_DONE` "counts one retry" and goes back "like a failed check", but nothing says what happens when the allowance is used up. H2 treats it as a failed run, so E escalates.
- **P2.5 X5 against S17.** X5 answers `chatBusy` while a run is going; S17 lets Mark done cancel a gate. M2 amends X5 for a gate only.
- **P2.5 C1 and C3.** `checks: "noneRan"` and `gate: { ran: false }` are P2.5's; P1 and D5 amend them, as the plan's O0-D line ("P2.5 C3 (O3)") says. Deep dive 7 step 7 has `taskFinished` carry the gate results "instead of `checks: "noneRan"`", while the plan names `taskFinished.gate`. P1 reads both: `checks` becomes `ran`, and the results go in `gate`. See O3-Q9.
- **P1.4 T2's `waiting`** means "the model ended its turn with no tool call"; deep dive 7 step 6 ends the run `waiting` right after `finish_task`'s result. P7 widens the meaning.
- **O0-P's scope.** The plan's O0-P lists only lines of `system.md`, and says "the `finish_task` failure text is in O0-P". O3 adds more model-facing text: `finish_task`'s description (which still says svapna commits the changes), its held-config, cancelled and interrupted results, and the `gateRetry` and `planRequest` notes. O3 assumes all are O0-P's, so prompt bytes change once.
- **The card's method.** Deep dive 7 names the card's three answers but no method, and P2.5 has none for them. P4 adds `gate.answer`.
- **"Changed by checks" needs a "before".** S23's list needs a tree taken before layer 3, which the deep dive doesn't name. B3's T0 is that tree, and it doubles as the "no changes" test.
- **The two surface lists.** O1's readers table gives O3 `test`, `constraint`, `gateRetries` and `escalation`, and gives O4 `testFiles` and `checkConfig` "as arguments"; O4 W1 has O3 pass them. W5 reads them for that.
- **Degraded Auto.** Deep dive 7 doesn't say whether S19 applies when Auto acts as Ask. A3 D1 and A1 C1 settle it: no `Mode::Auto` verdict decides anything there, so U2 doesn't apply, while G1 and the task checks still do (U1).
- **A tool outside the clone.** A run file outside the clone is never known or pinned (A3 S1, Z3), so a check whose command word is an absolute path outside the clone, such as `/c/tools/lint.exe`, asks at every gate run in Auto. The onboarding form (O9b) may want to say so.
- **The plan's O3 Touches** leaves out `app/src-tauri/src/relay.rs`, which `gate.answer` needs (P8), as O1 notes for its own methods, and `crates/provider`, which E5's no-tool-calls mode needs.
- **Stale locks outside the gate** (K2-3). Stop can kill an agent's own `git add` and leave the same stale lock; R1's cleanup covers only gate checks. Fable asks for a P2.2 issue.
- **O1 I3 and O4 E1.** O4 E1 needs to know whether an app write changed the gate fields, but O1 I3 carries no before-and-after. See O3-P1.
- **Auto's release.** The plan's "the Auto branch lands after A3 merges" is met: A1 to A4 are merged and `AUTO_RELEASED` is true, so only O8 holds PR3 back. O1 already notes the plan's outdated `AUTO_RELEASED` lines.

## Decisions (Paril, 13 Dec)

O3-Q1 to O3-Q12 are resolved (PR 175 review) and written into the spec above:

- **O3-Q1 What `gateRetries` counts** (E2, E3): **(a)** the failed runs that go back to the agent; with 2 the third escalates, with 0 the first; each Let it try again adds one.
- **O3-Q2 S20 outside Auto** (U1, U3): **(b)** sticky denials and blocks ask in every mode, so a stricter mode never drops them (Q8, A3 C6 and N9).
- **O3-Q3 A deny at a gate prompt** (U4): **(a)** that layer is "not run", its later checks are skipped, the gate goes on, and the floor is at least `approve`.
- **O3-Q4 `finish_task` while the config is held** (B4): **(a)** an `error` result, and the run ends `waiting`.
- **O3-Q5 A gate with nothing to run** (B5): **(a)** no gate run and no gate events.
- **O3-Q6 A check that can't start** (C3, C6): **(a)** a failure like any other, `KEYS_UNREADABLE` and `targetChanged` included.
- **O3-Q7 The rules list and checks** (C7): **(a)** it doesn't apply to checks.
- **O3-Q8 Where the records go** (D1, C10, W3): **(a)** stored chat events, the `finished` mirror, `configEdited` in `tasks.jsonl`, output only in the log, no command text.
- **O3-Q9 The wire shape** (P1, P2): **(a)** `checks: "ran"` plus `taskFinished.gate`, also on a Mark done after failed runs.
- **O3-Q10 The card's method and answers** (E6, E8, E9, P4): **(a)** `gate.answer`; Keep working adds no retry; a message answers a pending card as Keep working.
- **O3-Q11 `showPlan`'s call** (E5): **(a)** the agent's own prefix with tool calls off, through the new provider mode.
- **O3-Q12 A notification for a pending gate card**: **(a)** none.

## Settled by the reviewer (Fable, 18 Dec; on Paril's veto list)

- **Z1 No call cap.** P1.4 K1's per-task model-call cap was dropped on 29 Nov, so O3 cites no cap (E5, O3-A13). The only bound on failing gate runs is E's retry allowance, so PR1 and PR2 are stacked and merge together: the gate is never on main without it (PR1, PR2).
- **Z2 O3-Q13 goes to Paril** as O3-P1, below. Fable recommends (a). W3 is written with (a) as its default.
- **Z3 S23 is scoped to the check's job** (K1-1; Fable, 18 Dec). K1 proved that nothing in the check's job writes after the kill. A process started outside every job can still write; that is architecture section 8's standing limit (no sandbox), and T2 never looks at the work tree again, so S23's one tree holds (T1, O3-A11; N6 unchanged).
- **Z4 The kept index** (K1-2). T0 and T1 are staged in svapna's kept index with P2.2 K1's staging rule, never a new one, with K1's measured times (B3, T1).
- **Z5 Stale git locks** (K2-3). svapna deletes stale lock files in the clone's `.git` after a killed check (R1). The same gap exists when Stop kills an agent's own `git add`; that is P2.2's, outside this spec (see gaps).

## Pending Paril

- **O3-P1 (was O3-Q13) How the daemon learns that an app write changed the gate fields** (W3). (a) O1 I3 gains `gateConfigChanged: bool`, computed by `set` from the values it replaced: exact and cheap, but an amendment to decided O1. (b) The daemon keeps a shadow copy of each project's last `current` and compares on each `set` event: no O1 change, but a second copy of the config in memory that must be seeded at first read and can drift from the book. **Fable recommends (a).**
