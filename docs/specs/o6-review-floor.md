# Spec O6: the review floor and layer 6

**Status:** Fable- and Antigravity-reviewed; Paril answered every open item 18 Dec by accepting the recommendations (PR content not yet reviewed by him). Planner draft. Base 96e94aa (branch `claude/project-thread-axxeo8-o6spec`, on main 9d36957 with the decided O1, O4 and O3 specs). Rules Fable settled are marked "(O6-Qn, Fable, 18 Dec; Paril may veto)" and listed under "Settled by the reviewer"; the one rule Paril decided is marked "(Paril, 18 Dec, O6-P1)" and listed under "Decided by Paril (18 Dec)". The `O6-` prefix keeps these apart from Paril's Q1 to Q15 of 11 Dec, which plain "Qn" means here.

**Package:** O6 of V2.3 (issue #138), in the [package plan](../plans/v2.3-packages.md) of 11 Dec. **Decided design:** [onboarding-and-gates.md](../deep-dives/onboarding-and-gates.md) sections 6, 7, 11 and 12; Paril's calls Q6, Q7 (a), Q13 (a) and Q14 (paths only; no built-in table; the struggle signal is a second failed gate run, a judge `NOT_DONE` or `UNSURE`, or a third Auto block); the reviewer's settled items S2, S7, S8, S18, S20, S23, S24, S25 and S27, and structural call B1 (Paril, no veto, 11 Dec); [architecture.md](../architecture.md) sections 2 and 4 and [auto-mode.md](../deep-dives/auto-mode.md) "Review", as PR 172 amended them: bring-back is automatic at `auto`; at `approve` or `inspect` the commit is held on a review card, to bring back or keep in the clone. **Builds on:** O1 (C3 `criticalPaths` and `reviewMinimum`, H4, H5, I1, P6 `ReviewLevel`), O3 (H1 to H4, T1, T3, E1, U4, W3, W4, D3, D5, P1, P2), O4 (I1 to I5, M1 to M4, C1 to C4, G1 to G8, D1, W3, O4-Q7), P2.8 (B1 to B4, G7, W1 to W5, H1 to H3, Q1, R1), P2.5 (C1, C3, C7, F2, X2, X5), P2.2 K1, K4 and K7, A3 (C5, R2, P10), A4 W, P1.4 M6, P2.1 R2.

O5's judge answer reaches O6 through the stored gate records: each run's completion layer carries O5 D1's `verdict.result` (`done`, `notDone`, `unsure`, `couldNotRun`), which tells `notDone` from `unsure`; the layer's `disputed` state alone does not (I4) (Antigravity finding, Fable 18 Dec; Paril may veto). It is stubbed as `skipped` until O5 lands, so O6 runs beside O5 (plan, step 3). The whole change's base is P2.8 B4's as O2 E2 amends it: the install commit when there is one, else the baseline commit. Auto is released and A1 to A4 are merged, so nothing in V2.2 holds O6 back.

## What this package delivers

When a task closes with a commit, svapna computes its review floor in code: `auto`, `approve` or `inspect`, highest signal wins, from the paths it changed and from facts about how it went. At `auto` the commit is brought back on its own, exactly as P2.8 does today. At `approve` or `inspect` it is held on a review card with Bring back and Keep in the private copy. Later tasks of the chat wait behind it, and when several tasks wait, one card covers the whole change Bring back would write, at the floor of all of them. At `inspect`, Bring back works only once each flagged section has been opened. Pressing Bring back stores the answer first, so a restart finishes the bring-back, and the press counts as P2.8 G7's consent. The agent can ask for a stricter review through `finish_task`'s `review` argument; the project's review minimum can only raise the floor. A held review in an Auto chat notifies the user while the window isn't focused. The floor, its reasons and the answer are recorded.

## Where it lives (L)

- **L1 Pure floor** (B1). A new module in `crates/policy/src/`, beside O4's guard module. It reuses O4's compiled list type and matching (O4 I2, M1 to M4), adds only public types and functions, and leaves `Verdict`, `CommandReport`, `Rule`, the engine and `BUILTIN_RULES` unchanged, so A1's golden verdict files stay byte-identical (plan, O6). No file system, process, clock or randomness (P2.1 I).
- **L2 Wiring at the close.** `crates/agent`: the floor's inputs are gathered at every close with a commit, in `task.rs` and the gate module: O3's hook H3 for `finish_task`, and P2.5's close for Mark done, Mark done anyway and Close task (I4, I8). `tools/finish_task.rs` reads the `review` argument (I3).
- **L3 The review step.** A new module `crates/agent/src/workspace/review.rs` beside `bring.rs`: the hold, the union over waiting tasks, the card, the answer and its repair. `bring.rs` gains one trigger for an answered card, `Answered(taskIds, consentedRiskyPaths)` (A3). `apply.rs` exposes G7's `is_risky` and the hooks prefix to O6 (I2), and for that trigger its G7 check takes a consented path set instead of a yes-or-no consent (A3b).
- **L4 Daemon.** `crates/daemon/src/chats.rs`: the review step replaces P2.8 B1's two automatic `bring_back` calls (after a run ends `Finished`, and after Mark done); `task.bringBack` goes through the step (U5); the new methods (P3, P4); the notification fields (W1); the repair at start (R).
- **L5 Protocol** (`crates/protocol/src/chat.rs`; the relay's allow-list in `app/src-tauri/src/relay.rs`, P8) and **records** (`crates/store`, through `tasks.jsonl` and chat events). No new crate, file kind or knob. The knob O6 reads, `reviewMinimum`, is O1's.

## The floor (F)

- **F1 Levels** (Q13 (a)): `auto` (brought back on its own), `approve` (one click), `inspect` (a click after opening each flagged section). They are O1 P6's `ReviewLevel`, ordered `auto` < `approve` < `inspect`.
- **F2 Highest wins** (deep dive 11, Q14). The floor is the highest level among the rows below that hold; `auto` when none holds. Every row that holds is a reason, in the table's order.

  | Row | Signal | Level | Source |
  |---|---|---|---|
  | `criticalPath` | A changed path matches a critical path | `inspect` | deep dive 11; O1 C3 |
  | `testChange` | O4's `raisesFloor`: a weakening cause other than `inApp` alone, which covers an allowed agent write to the config and an outside edit | `approve` | O4 G6, E2, E3; S18 |
  | `riskyPath` | A changed path is on P2.8 G7's risky list | `approve` | P2.8 G7; Q14 |
  | `judge` | Layer 5's second `notDone` in the task, `unsure`, or `couldNotRun` | `approve` | Q11; O3 H2 |
  | `layerNotRun` | A gate layer recorded "not run" after a user denial | `approve` | S20; O3 U4 |
  | `configHeld` | The config is `changedOutside` or `unreadable` | `approve` | S2; O1 H5 |
  | `struggle` | The task's failed gate runs are 2 or more; or layer 5 said `notDone` or `unsure` in the task; or the task's Auto blocks are 3 or more | `approve` | Q14 |
  | `agent` | The agent's `review` argument, when not `auto` | its level | deep dive 11 |
  | `minimum` | The project's `reviewMinimum`, when not `auto` | its level | S7; O1 C3 |

- **F3 Paths only** (Q14). No row reads diff size, a cut diff (S14), a reverse-reference count (S16), or a built-in manifest, lockfile, CI, hook or agent-instruction table. Such files raise the floor only through the user's critical paths and gate surface and P2.8 G7's list.
- **F4 Raise only** (S7, S8). Nothing lowers the floor: not a `done` verdict, not the agent, not a knob. `reviewMinimum` and the agent's argument can only add a row. The user loosens only by changing their own lists for later tasks, or by pressing Bring back on a held card.
- **F5 Critical paths** (S22). Each changed path is matched against `criticalPaths` with O4's matching (M1 to M4): P2.1's matcher, case-insensitive, anchored at the clone root as O4 M2 is. The list comes compiled by O4's constructor (O4 I2), which refuses what O1 C4 refuses. With a non-empty list, a malformed path (O4 C4) counts as a match, and a clone root `parse_absolute` refuses makes every change a match (O4 I3's fail-closed rule), so the floor fails closed at `inspect` (O6-Q14, Fable, 18 Dec; Paril may veto). With an empty list nothing matches, a malformed path included: O4 already classes it as check config, so it raises `testChange` (Antigravity finding, Fable 18 Dec; Paril may veto).
- **F6 Struggle** (Q14). Failed gate runs are O3 E1's: `gateFinished` with `result: "failed"`, a first `notDone` included, never a stopped, cut-off or cancelled run. One failed run raises nothing; a second raises `approve`. Any `notDone` or `unsure` in the task raises `approve`, as Q14 reads (O6-Q1, Fable, 18 Dec; Paril may veto). The Auto block count is A3 C5's for the task, from A3 R2's rebuilt state: every judge block, a third-block prompt included, and blocks the user later lifted.
- **F7 At every close.** The floor uses the task's facts at every close with a commit, Mark done and Mark done anyway included: failed runs and Auto blocks count there too. The override itself adds no row (deep dive 7; O6-Q2, Fable, 18 Dec; Paril may veto).
- **F8 Output.** Type sketch: `Floor { level, reasons: [Reason] }`, a reason being `{ row, level, paths?, omitted?, detail? }`: `paths` for `criticalPath`, `testChange` (the path causes) and `riskyPath`, at most 100 each, with `omitted` the number left out. `detail` is always a fixed token, never model-written text (Antigravity finding, Fable 18 Dec; Paril may veto): for `judge`, `disputed` (a second `notDone`, or `unsure`) and `couldNotRun`, one reason each, in that order when both hold in a test input (O5 D1's states); for `layerNotRun`, O3's layer name, `tests` before `constraints`, one reason per layer; for `configHeld`, the state (`changedOutside` or `unreadable`); for `struggle`, `failedRuns`, `judgeNotDone`, `judgeUnsure` and `thirdBlock`, one reason per kind that holds, in that order; for `agent` and `minimum`, the level. `testChange` gives one reason with `paths` when the guard has path causes, then one reason per true edit cause with `detail` `agentWrite` or `outside` and no `paths`; with edit causes only, no reason carries `paths` (test agent's question, Fable 18 Dec; Paril may veto); their two lines of copy follow O9-P1. On a reason, `omitted` is present exactly when `paths` is, and is `0` when nothing was left out, as a section's is (test agent's question, Fable 18 Dec; Paril may veto). `riskyPath`'s `paths` are in change order, then any not among `changes` in the order given, and the cap of 100 applies after that ordering (test agent's question, 21 Dec; Paril may veto). The same input always gives the same output in the same order.

## Inputs at a close (I)

The pure function's input, type sketch: `{ changes: [{ path, status }], cloneRoot, criticalPaths, riskyPaths: [path], guard?, failedRuns, notDoneCount, unsure, couldNotRun, layersNotRun: [layer], autoBlocks, configHeld?: ConfigState, agent?, minimum }`, `configHeld` being the held state (`changedOutside` or `unreadable`) or absent (Antigravity finding, Fable 18 Dec; Paril may veto).

- **I1 Changes.** The task's changed paths against its start commit, with P2.2 K4's statuses and no rename detection, from the tree the task commits: O3 T1 for a gate pass (O3 T2), K1's staged tree for Mark done. They are the `finished` record's `files` (P2.5 C3).
- **I2 Risky paths.** The changed paths that P2.8 G7's own check (`is_risky` in `crates/agent/src/workspace/apply.rs`) names, with the checkout's `core.hooksPath` read as G7 reads it at that moment. When the checkout or its config can't be read, the fixed names only. The caller computes them and passes them in, so G7's list stays in one place (O6-Q7, Fable, 18 Dec; Paril may veto). The floor does not test that a risky path is among `changes`: every path in `riskyPaths` raises `riskyPath`. Passing only changed paths is the caller's contract (test agent's question, Fable 18 Dec; Paril may veto). P2.8's own G7 check still runs at bring-back, so a hooks path set later still holds the task there (U7).
- **I3 The agent's argument.** `finish_task` gains `review?: { level, reason }`: `level` is `approve` or `inspect` (`auto` is refused by the schema, since it could raise nothing; the floor function, given `auto` all the same, adds no row and no reason), and `reason` is 1 to 500 Unicode scalar values and not blank after trimming (O6-Q13, Fable, 18 Dec; Paril may veto; scalar values and non-blank (Antigravity finding, Fable 18 Dec; Paril may veto)). A bad value fails the call's argument check as any malformed call does; the task stays open. The input is the `review` of the call that closes the task; for Mark done, Mark done anyway and Close task, that of the task's last `finish_task` call that passed P2.5 F2's clean-turn rule, if any (O6-Q3, Fable, 18 Dec; Paril may veto). That call is found in the stored records, so it survives a restart while a gate card waits: the task's last `finish_task` tool call whose arguments passed the argument check and whose stored result is not F2's `notRun` (Antigravity finding, Fable 18 Dec; Paril may veto). A call whose `review` failed the check is skipped, so an earlier valid `inspect` stays (test agent's question, Fable 18 Dec; Paril may veto). The reason is model-written text: stored with the call, carried on the card as `agentReview` (K1), never in a reason's `detail`, never user-typed, so it can't reach memory by the instruction route (S25's rule, applied to it).
- **I4 Gate facts, in two kinds** (O3 H3) (Antigravity finding, Fable 18 Dec; Paril may veto).
  - **Task-wide history, at every close with a commit** (gate pass, Mark done, Mark done anyway, Close task): `failedRuns` (O3 E1), and from every run's completion layer the judge's `verdict.result` (O5 D1): `notDoneCount` counts `notDone`, and `unsure` is whether any run said `unsure`. Both come from the task's stored `gateFinished` records (O3 D3), so a first `notDone` in an earlier run still counts after a later run passes with `done`.
  - **Closing-run facts, on a gate pass only:** O3 W1's guard result, each layer "not run" with reason `denied` in the passing run (O3 U4), and the closing run's answer (O3 H2), which gives `couldNotRun`.
  Until O5 lands, every completion answer is O3 H1's `skipped`, so the judge rows never hold.
- **I5 The guard where no gate ran** (O4 W3, O4-Q7). On Mark done, Mark done anyway and Close task, O6 calls O4 on the commit's changes (I1), with O4 I4's run files from an engine report resolved against a lexical view of the task's commit, never the live work tree, and the config-edit facts O3 W3 stored for the task. It records O4's result as the `finished` record's `surface`, and `has_test_files` on the start commit's listing as `testFilesAtStart` (O3 W4, D5). For a task closed as abandoned this runs at its close, not at its Bring back now as O4 W3 first put it, since its floor is fixed then (I8). While the config is held, this call and K2's whole-change O4 call take the acknowledged `testFiles`, `checkConfig` and checks, as O4-Q7 says.
- **I6 The config** (O1 I1). The state at that moment gives `configHeld`. While `ok`, `criticalPaths` and `reviewMinimum` come from `current`. While held, they come from `acknowledged`, or the defaults when nothing is recorded; the floor is `approve` at least anyway (O6-Q12, Fable, 18 Dec; Paril may veto, following O4-Q7's lists).
- **I7 Auto blocks.** The task's A3 C5 count from the chat's rebuilt state (A3 R2). Outside Auto chats it is whatever the task gathered while in Auto, often 0.
- **I8 When.** The floor is computed after P2.5 C1 step 1 (K1's commit) and before step 2 (`taskFinished`), so the commit point carries the level (D1). That holds for every close with a commit, Close task included: a task closed as abandoned gets its floor at its close, from inputs that are all live then, and the floor never changes after (Antigravity finding, Fable 18 Dec; Paril may veto); this replaces part of O6-Q15. No card is stored at an abandoned close and S1 doesn't run: the card comes at a later done close or at Bring back now (U3). A close with no commit (no changes, P2.5 C4; a read-only chat, P2.5 X5) computes no floor and brings nothing back.

## The review step (S)

Q7 (a): layers 3 to 5, then the commit, then layer 6, then bring-back.

- **S1 Replaces B1's call.** Where P2.8 B1 calls `bring_back` with `Closed` (after a run ends `Finished`, and after Mark done with a commit, `crates/daemon/src/chats.rs`), the daemon runs the review step instead, under the same conditions: a task closed as done with a commit, in a chat with a ready clone.
- **S2 Waiting tasks.** The waiting tasks are P2.8's: the finished tasks with a commit after the last brought-back one, not brought back, in order (B2, B4; `waiting` in `bring.rs`).
- **S3 Alone at `auto`.** When the closing task is the only waiting task and its floor is `auto`, P2.8 B1 runs exactly as today: `bring_back` with `Closed`, and G7 still holds a risky path (U7).
- **S4 Otherwise, the union.** The step computes the union floor over every waiting task (U2).
  - At `auto`, P2.8 runs as today: `bring_back` with `Closed`, which holds the task `earlierNotBroughtBack` behind an earlier one (P2.8 Q1). A kept task's card keeps the union above `auto` (U2's third term), so this branch never writes kept tasks (test agent's question, Fable 18 Dec; Paril may veto).
  - At `approve` or `inspect`, nothing is written. The step stores a review card over all waiting tasks (K) and sends it. That is the hold (Q7, PR 172): the tasks stay committed in the clone, and later tasks of the chat wait behind them (P2.8 B2).
- **S5 No new held reason.** A review hold stores no `bringBackHeld` record; the card is its record. P2.8's records, reasons and R1 rules are unchanged.

## Held tasks and one card (U)

- **U1 One card per chat** (S24). At most one card is pending in a chat. A new card supersedes the pending one, which stops being pending.
- **U2 The union floor** (S24). Over a set of waiting tasks, the highest of:
  - each task's own floor, as stored at its close (D1), abandoned tasks included (I8);
  - the floor of the whole change Bring back would write (P2.8 B4 as O2 E2 amends it: from the last brought-back commit, or else the install commit when there is one, or else the baseline, to the newest task's commit; so the install's own changes are never read), using only the rows that read paths or the present: `criticalPath`, `testChange` (from K2's O4 call on the whole change, with no config-edit facts, since those are per task and already in the stored floors; S24 applies the table to the whole change (Antigravity finding, Fable 18 Dec; Paril may veto)), `riskyPath`, `configHeld` and `minimum`, with I6's values as they are now;
  - the level and reasons of the latest card that names any waiting task whose last review answer (D3) is not `broughtBack`, that is, a pending card or one answered Keep. So a union is never below a card the user was shown and did not bring back, and a pending card always equals or is replaced by a fresh computation (U5), never left stale. A card raised only by a list edit stays after the edit is undone, until Bring back (test agent's question, Fable 18 Dec; Paril may veto).

  **Reasons** (Antigravity finding, Fable 18 Dec; Paril may veto): in F2's table order; identical `(row, detail)` reasons merged into one; for `criticalPath`, `testChange` and `riskyPath`, the paths of each covered task's stored reason and of the whole-change reason united, in change order, then capped again at 100 with `omitted`, so a stored path that explains a held task's level stays even after a list edit; one `agent` reason at the highest level any covered task asked.

  A task's stored floor is not recomputed with today's lists, so removing a critical path loosens later tasks, not a held one; the user loosens a held one by pressing Bring back (O6-Q5, Fable, 18 Dec; Paril may veto).
- **U3 Abandoned tasks.** A task closed as abandoned has its floor stored at its close (I8) (Antigravity finding, Fable 18 Dec; Paril may veto). A union reuses it like any stored floor and never recomputes it, so a list edit can't lower it and a card that covers it never needs a fresh computation of it. Its card still comes at a later done close or at Bring back now (O6-Q15, as Fable changed it 18 Dec; Paril may veto).
- **U4 The card covers what Bring back writes** (S24; P2.8 B4). A card's tasks are the waiting tasks when it is stored, a prefix of the chat's waiting list. Its Bring back writes exactly those tasks, from the card's base (U2: the last brought-back commit, else the install commit, else the baseline; O2 E2) to the card's newest task's commit, never a later task closed after the card.
- **U5 Bring back now** (S24; P2.8 H3). `task.bringBack` runs the review step over every waiting task before it writes anything:
  - when the union floor is `auto`, it brings back as P2.8 H3 does today, its click being G7's consent;
  - when every waiting task's last `reviewAnswered` (D3) is `broughtBack` (A5; a later Keep uncovers the task (test agent's question, Fable 18 Dec; Paril may veto)) and G7's risky set, computed now over the change (I2), holds no path outside those answers' stored risky paths, it brings back with `Answered(taskIds, consentedRiskyPaths)`, the union of those stored sets (A3b) (Antigravity finding, Fable 18 Dec; Paril may veto);
  - otherwise it writes nothing and answers `{ taskIds, broughtBack: false, reviewCardId }` (P5); the app opens the card (O6-Q11, Fable, 18 Dec; Paril may veto). It keeps the pending card only when the pending card's tasks, level, reasons, `sections` (ids, flags, paths, `omitted`) (test agent's question, Fable 18 Dec; Paril may veto) and stored risky paths all equal a fresh computation over the waiting tasks; otherwise it stores a new card superseding it, so a card is never stale (Antigravity finding, Fable 18 Dec; Paril may veto).
  So an abandoned task's Bring back now, and a kept task's, go through the same card at its floor.
- **U6 Later tasks wait** (P2.8 B2). While a card is pending or its tasks were kept, a later done task never reaches the folder on its own: its close runs S4 over all waiting tasks, so its card covers the earlier ones too.
- **U7 G7 as the backstop.** A card's Bring back is G7's consent only for the risky paths the card showed (A3a, A3b), on every route: the press, a later Bring back now over answered tasks, and the restart repair. A risky path outside them is held by P2.8 G7 as today (`riskyPath`), and its next Bring back now goes through U5, which then stores a card showing it.

## The review card (K)

- **K1 What it holds** (deep dive 11). Type sketch: `reviewCard { cardId, taskIds, baseCommit, headCommit, mode, level, reasons, tasks: [{ taskId, level, summary?, agentReview? }], sections }`, with a stored-only uncut `riskyPaths` (K2):
  - `baseCommit` and `headCommit`: the card's whole change (U4), fixed when the card is stored, which `review.diff` reads (K4) (Antigravity finding, Fable 18 Dec; Paril may veto);
  - `mode`: the chat's mode when the card was stored, for `pendingReviewMode` (W1), so the rebuilt state equals the live one (R4) (Antigravity finding, Fable 18 Dec; Paril may veto);
  - `level` and `reasons`, the union floor (U2), and each task's own level;
  - `summary`, each task's `finish_task` summary, and `agentReview`, the agent's `{ level, reason }` (I3), both model-written and marked as the agent's words (deep dive 11) (Antigravity finding, Fable 18 Dec; Paril may veto);
  - `sections` (K2). The gate strip and the judge's verdict and reasons (S25) come from each task's `taskFinished.gate` (O3 P2; O5), which the app already has.
- **K2 Sections.** Each `{ id, kind, flagged, paths: [{ path, status }], omitted }`, over the whole change (U4), in this order; a section with no path is omitted from the card (test agent's question, Fable 18 Dec; Paril may veto). A section's `id` equals its `kind`; the id `diff` is reserved for the whole change (K3) (Antigravity finding, Fable 18 Dec; Paril may veto):
  - `criticalPaths`: the paths today's `criticalPaths` match in the whole change, united with each covered task's stored `criticalPath` reason paths (F8, up to 100 a task) that are in the whole change; in change order; flagged when the level is `inspect`. So a held task's section is never empty because a list entry was removed (test agent's question, Fable 18 Dec; Paril may veto);
  - `weakenedTests`: the guard path causes stored with each covered task (D1, up to 500 per task with the number left out) that are in the whole change; flagged when the level is `inspect`;
  - `testsAndCheckConfig`: O4's first section (D1) for the whole change, from one O4 call on it with I6's lists, shown on its own (deep dive 7, 11);
  - `riskyPaths`: I2's paths for the whole change (auto-mode "Review": the separate section runs off the user's lists and G7);
  - `changedByChecks`: the union of the covered tasks' O3 T3 lists that are in the whole change (S23). It is an overlay: its paths also sit wherever the other rules put them (test agent's question, Fable 18 Dec; Paril may veto);
  - `rest`: every path of the whole change that is in none of `criticalPaths`, `weakenedTests`, `testsAndCheckConfig` and `riskyPaths` (test agent's question, Fable 18 Dec; Paril may veto).
  A path may sit in more than one section. Each list holds at most 500 paths in change order, with `omitted` the number left out, so a card event names at most 3,000 paths: about 300 KiB at 100 bytes a path, and one more such event in `messages.jsonl` each time a card is superseded (O6-Q14, Fable, 18 Dec; Paril may veto; cap lowered from 2,000 by Fable's fix 6). The card also stores, as a stored-only field (P1.4 M6), the full set of `riskyPaths` it showed, uncut, for A3a.
- **K3 `inspect`** (deep dive 11). The flagged sections are `criticalPaths` and `weakenedTests`; resolved merge conflicts and files a child didn't own wait for the orchestrator. When the level is `inspect` and no section is flagged, the section `diff` (the whole change) must be opened instead. Bring back at `inspect` must carry every flagged section's id, or `diff`, in `opened` (A2) (O6-Q8, Fable, 18 Dec; Paril may veto).
- **K4 The diff** (deep dive 11: the card shows the diff). `review.diff { chatId, cardId, path, reveal? }` returns one path's diff over the card's whole change (O6-Q9, Fable, 18 Dec; Paril may veto).
  - **Checks, in order**, each -32602: `unknownChat`; `readOnly` when the chat's workspace is read-only, `failed` or `damaged`, checked before the clone is read, as P2.5 X5 does (test agent's question, Fable 18 Dec; Paril may veto); `unknownCard` unless `cardId` is the chat's pending card; `unknownPath` unless `path` equals, exactly as a string, one of the paths the card's `baseCommit` to `headCommit` change lists (Antigravity finding, Fable 18 Dec; Paril may veto).
  - **Commits, never the work tree.** It reads `baseCommit` and `headCommit` from the card (K1), by harness git with P2.2 G4's and G5's checks, `--no-renames --no-ext-diff --no-textconv --text --literal-pathspecs`, and the path after `--`, so a pathspec such as `.` can't return other files and a leading `-` can't become an option. `--binary` is not passed (Antigravity finding, Fable 18 Dec; Paril may veto). It takes no chat claim, since it never reads the work tree the agent may be changing for the next task, and writes nothing.
  - **Binary from the bytes.** Whether a file is binary is decided from its two blobs' bytes (a NUL byte in the first 8,000 bytes, git's own test), never from `.gitattributes`, in the commit or in the work tree; a text file is diffed with `--text`, so a `-diff` or `binary` attribute can't blank it (Antigravity finding, Fable 18 Dec; Paril may veto). A binary file gives its name and status only, with `reveal` too.
  - **The cut.** The text is cut at 262,144 bytes on a character boundary, with `cut: true` (Antigravity finding, Fable 18 Dec; Paril may veto).
  - **Secret-named files.** A path matching P2.1 R5's secret-file rules is hidden at first: without `reveal`, the answer gives its name and status with `secret: true`; with `reveal: true`, the text, as for any file. The app shows it after one click (Paril, 18 Dec, O6-P1). `secret` is the name class: `true` with and without `reveal`; `text` is present only with `reveal: true` (test agent's question, Fable 18 Dec; Paril, 18 Dec, O6-P1).
- **K5 Raw on the wire.** O6 stores and sends paths, summaries and the agent's reason as raw UTF-8 strings, and `review.diff` returns raw text. Escaping them for display, control and bidi characters included (P2.6; S25), is O9c's (Antigravity finding, Fable 18 Dec; Paril may veto).

## The answer (A)

- **A1 Method.** `review.answer { chatId, cardId, answer, opened? }`, `answer` being `bringBack` or `keep` (deep dive 11: Bring back and Keep in the private copy). It takes the chat's claim as `task.bringBack` does (P2.8 H3): `chatBusy` while a run or task action holds it.
- **A2 Checks**, in order, each -32602, as P2.5 X5 orders them (test agent's question, Fable 18 Dec; Paril may veto): `unknownChat`; `unknownCard` (not the chat's pending card, U1; O3 P4's reason reused); `shuttingDown`; `chatBusy`; then, for `bringBack` at `inspect`, `sectionsNotOpened` when `opened` lacks a flagged section's id, or `diff` when none is flagged (K3). `opened` is ignored otherwise.
- **A3 Bring back: the commit point** (S27). The daemon appends `reviewAnswered { cardId, taskIds, answer: "broughtBack", level, riskyPaths, at }` to the chat's `tasks.jsonl`, `riskyPaths` being the card's stored uncut set, then stores and sends `reviewCardAnswered { cardId, answer: "bringBack" }`, then calls `bring_back` with `Answered(taskIds, consentedRiskyPaths)`: exactly the card's tasks (U4), with G7's consent for exactly the card's risky paths (S24: no second prompt for what the card showed; A3b). Every other P2.8 check still applies (G1 to G6, W1 to W5). The answer then returns P2.8 H3's `{ taskIds, broughtBack, reason? }`.
- **A3a G7 checked again before the answer is stored** (Fable fix 2, 18 Dec; Paril may veto). Before A3 stores anything, `review.answer` with `bringBack` computes G7's risky set again over the card's change (I2's way, with the checkout's `core.hooksPath` as it is now). If it holds a path the card's stored risky set (K2) lacks, nothing is stored or written: a new card is stored over the same tasks (superseding this one, U1), and the method answers `{ taskIds, broughtBack: false, reviewCardId }` with the new card's id, as U5 does (P5). So the press is consent only for risky paths the user was shown.
- **A3b Consent for the paths shown** (Antigravity finding, Fable 18 Dec; Paril may veto). For `Answered`, P2.8's G7 check lets through only the risky paths in `consentedRiskyPaths`; any other risky path holds the tasks `riskyPath`, as today. This changes P2.8's G7 check for that trigger only, and it only adds a hold. P2.8 H3's own click (U5's `auto` branch) keeps its yes-or-no consent.
- **A4 A P2.8 hold after Bring back.** If P2.8 then holds the tasks (`changedSince`, `addedExists` and so on), its record, event and R1 rules apply as today, and the stored answer stands.
- **A5 One answer per set** (O6-Q6, Fable, 18 Dec; Paril may veto). A waiting task whose last `reviewAnswered` (D3) is `broughtBack` needs no new card while it waits, as long as G7 names no risky path outside that answer's stored set: a later Bring back now over only such tasks runs `Answered` at once (U5, A3b). A later Keep uncovers the task (test agent's question, Fable 18 Dec; Paril may veto). A set holding any other task, or a newly risky path, gets a new card.
- **A6 Keep in the private copy** (deep dive 11). The daemon appends `reviewAnswered` with `answer: "kept"`, then stores and sends `reviewCardAnswered { cardId, answer: "keep" }`. Nothing is written or reset: the commits stay in the clone under later tasks, there is no roll-back, and a fix is a new task. The tasks stay waiting, so the next done close or Bring back now shows a card over them again (U5, U6). The divider's "Not brought back" line and Bring back now are O9c's.
- **A7 Recorded overrides** (S8). Bring back on a held card is the only per-task loosening, a user click, and it is recorded (A3).

## Repair (R)

At daemon start, for each chat, in this order (Antigravity finding, Fable 18 Dec; Paril may veto) (`repair_bring_backs` in `chats.rs`): P2.5 C7 (so every `finished` mirror exists), P2.8 W5, then R2, R1 and R3 below, then P2.8 R1.3's missing events.

- **R2 A missing answer event.** A `reviewAnswered` whose `reviewCardAnswered` is not stored: the event is stored and sent, in `tasks.jsonl` order, as P2.8 R1.3 does for its events, mapping the record's `broughtBack` to `bringBack` and `kept` to `keep` (P2). It runs before R1, so the answer's event precedes the bring-back's.
- **R1 An answer with no bring-back** (S27). A `reviewAnswered` with `broughtBack` and no later `bringBackStarted`, `broughtBack` or `bringBackHeld` record naming any of its tasks: the bring-back runs with `Answered(taskIds, riskyPaths)` from the record (A3, A3b), so a risky path the card didn't show is held, not consented. The answer is never asked again. An error there that is not a hold (I/O, git) is logged, and the start goes on with the next chat.
- **R3 A missing card.** When the chat's last waiting task closed as done is named in the `taskIds` of no `reviewCard`, `reviewAnswered` or P2.8 bring-back record (`bringBackStarted`, `broughtBack`, `bringBackHeld`), and the union floor over the waiting tasks (U2) is above `auto`, the card is stored and nothing is written. It tests by task id, never by order across `messages.jsonl` and `tasks.jsonl` (Antigravity finding, Fable 18 Dec; Paril may veto). A crash between the commit point and an `auto` bring-back stays as P2.8 leaves it today (settled by the reviewer).
- **R4 Rebuilt state.** The pending card is the latest `reviewCard` whose `cardId` no `reviewAnswered` in `tasks.jsonl` names (Antigravity finding, Fable 18 Dec; Paril may veto). It, each task's level and the stored answers come from the records, in the chat's single load pass, updated on each append, as A3 R2 does; a test checks the rebuilt state equals the live one.

## The notification (W)

- **W1 Fields** (A4 W; deep dive 11). `chat.stateChanged` and `ChatInfo` gain `pendingReviewId?` (the pending card's id) and `pendingReviewMode?` (the card's stored `mode`, K1), sent to every connection while a card is pending, as A3 P10's `pendingAskId` is. A superseding card replaces the id; answering clears it (O6-Q10, Fable, 18 Dec; Paril may veto).
- **W2 When it fires.** A4 W2 and W3 apply to a new `pendingReviewId` whose mode is `auto`, degraded or not, as to a new `pendingAskId`: once per id, never while the window is focused, never for an id present at connect or in replay. The app calls `notify_waiting` with the card id; the text is A4 W4's fixed text. Clicking opens the chat. The app side is O9c's.

## Records (D)

- **D1 `taskFinished.review`.** The close's commit point (P2.5 C1 step 2) carries `review: { level, reasons }` (F8) when the close has a commit, Close task included (I8). It also carries, stored-only (P1.4 M6), everything D2 needs: the agent's argument (I3), the `minimum` used, the `configState`, the task's guard path causes up to 500 with the number left out (for K2's `weakenedTests`), and on Mark done, Mark done anyway and Close task the `surface` and `testFilesAtStart` (I5) (Antigravity finding, Fable 18 Dec; Paril may veto). Repair (P2.5 C7) copies them into the mirror, so a crash between steps 2 and 3 loses nothing.
- **D2 The `finished` record's `gate.review`** (deep dive 12; O3 D5). `{ level, reasons, agent?, minimum, configState, guardPaths, guardPathsOmitted }`: `agent` the argument's level and reason (I3), `minimum` the `reviewMinimum` used, `configState` O1 I1's state. Present when the close has a commit, also beside `gate: { ran: false }` on Mark done and Close task. On Mark done, Mark done anyway and Close task, O6 also fills O3 D5's `surface` and `testFilesAtStart` (I5).
- **D3 `reviewAnswered`** in `tasks.jsonl`: `{ type, cardId, taskIds, answer, level, riskyPaths, at }`, `answer` being `broughtBack` or `kept` (deep dive 12's values), `riskyPaths` the card's stored set (A3). `broughtBack` here means the user pressed Bring back; only P2.8's `broughtBack` record (W3) means the files were written. It is stored before any P2.8 record of the bring-back it starts (S27). A task's review answer is the last `reviewAnswered` naming it, else `auto` (no review). A task brought back at `auto` is not an approval; silence is neutral (deep dive 12).
- **D4 Chat events** in `messages.jsonl`, with their own `seq`: `reviewCard` (K1) and `reviewCardAnswered { cardId, answer }`, `answer` being `ReviewAnswer` (`bringBack` or `keep`) (Antigravity finding, Fable 18 Dec; Paril may veto).
- **D5 Facts only.** No outcome label (S9), no reward rule (S6). Old `finished` records with no `review` read as tasks with no floor.

## Protocol (P)

- **P1 `TaskFinished`** gains `review?: TaskReview { level, reasons }` (D1). `ReviewReason { row, level, paths?, omitted?, detail? }`. `ReviewLevel` is O1 P6's.
- **P2 Events** `reviewCard` (with `baseCommit`, `headCommit`, `mode` and `tasks[].agentReview`, K1) and `reviewCardAnswered` (D4); `ReviewSection { id, kind, flagged, paths, omitted }`, `id` equal to `kind`; `ReviewAnswer` (`bringBack`, `keep`), used by both the method and `reviewCardAnswered`; `AgentReview { level, reason }`.
- **P3 `review.answer { chatId, cardId, answer, opened? }`** answers `{}` for `keep`, and P2.8's `TaskBringBackResult` for `bringBack` (A3). Errors: A2's.
- **P4 `review.diff { chatId, cardId, path, reveal? }`** answers `{ path, status, text?, binary, secret, cut }` (K4). Errors, in K4's order: `unknownChat`, `readOnly`, `unknownCard` (not the pending card), `unknownPath`.
- **P5 `TaskBringBackResult`** gains `reviewCardId?` (U5).
- **P6 `ChatInfo` and `chat.stateChanged`** gain `pendingReviewId?` and `pendingReviewMode?` (W1).
- **P7** New `InvalidParamsReason` values: `sectionsNotOpened`, `unknownPath`. `unknownCard` is O3's.
- **P8 Bookkeeping.** `review.answer` and `review.diff` join the relay's allow-list (P2.6 L1, `app/src-tauri/src/relay.rs`). Types are exported with ts-rs (P1.1 P2). `PROTOCOL_VERSION` goes up by one for O6's stack, the next number at merge. The PR lists every new wire name and on-disk field (P2.4 PR1).
- **P9 The tool's schema.** `FinishTaskArgs` gains `review` (I3). Its field descriptions, and any change to `finish_task`'s description, are O0-P's text (plan, O0-P). O0-P's PR carries `FinishTaskArgs.review` with its full schema (the level's two values, `approve` and `inspect`; the reason's 1 to 500 characters), so the cached prefix changes once and O6 changes no declaration byte; O6's tests pin the tool declaration's bytes as unchanged. Until O6 merges, a `review` the agent sends is stored with the call and does nothing (O6-Q4, Fable, 18 Dec; Paril may veto).

## PR split and order (PR)

- **PR1 The pure floor.** L1, F, the input type, table tests. Needs O4 merged (its list type and matching).
- **PR2 Wiring, the hold and the answer.** L2 to L4, I, S, U, K1 to K3, A (A3b's change to P2.8's G7 check included), R, D, P1 to P3, P5, P7, P8 for `review.answer`. The wire carries raw strings; K5's escaping is O9c's. Needs merged: O1's PR1, O3's PR1 and PR2 (H3, the records, Mark done), O4, O0-P (the `review` field), PR1. O2 E2's install base is read through P2.8 B4's base lookup; O6-A18 seeds an install commit in its fixture, or waits for O2 (Antigravity finding, Fable 18 Dec; Paril may veto). U5 lands with S, so no Bring back now can write a held task without its card.
- **PR3 The card's diff and the notification fields.** K4, W1, P4, P6, P8 for `review.diff`. O9c draws the card, the sections, `inspect`'s gating and the notification once PR3 and O5 have merged (B4).
- **Order.** O6 runs beside O5 (plan, step 3); O9c comes after both. O3's T8 and H3 stubs are replaced by PR2.

## Not in O6

- The completion judge and its answer (O5); the gate, retries and Mark done (O3); the guard's rules (O4); the config, its states and the acknowledge card (O1, O9a).
- Every screen: the card, its sections, `inspect`'s gating, the divider's lines, the notification's app side, and the escaping of every string O6 sends (O9c).
- The wording of `finish_task`'s `review` field and description (O0-P).
- Orchestrator rows: a child's files it doesn't own, resolved conflicts, the merged diff (not built).
- "What the change depends on", a reverse-reference count, diff size (Q14, S16, S14); a built-in name table (Q14); a loosening knob (S7); typed per-task overrides (S8).
- Roll-back of a kept commit; a reject answer (deep dive 11).
- Changes to P2.8's checks, writing, records or held reasons, beyond the `Answered` trigger and its path-scoped G7 consent (A3b).

## Must nots

- **N1** No commit whose floor or union floor is above `auto` reaches the user's folder without a Bring back press on a card covering it (S4, U4, U5; Q7).
- **N2** Nothing lowers the floor: no verdict, agent argument, knob or later list edit lowers a stored floor (F4, U2; S7).
- **N3** No floor row reads diff size, a cut, a reference count or a built-in name table (F3; Q14).
- **N4** The floor never uses a tree other than the one the task commits (I1; S23).
- **N5** No bring-back starts from an answer that isn't stored first, and a stored answer is never lost or asked again (A3, R1; S27).
- **N6** At `inspect`, Bring back is refused until every flagged section, or the diff, is reported opened (A2).
- **N7** A card's Bring back never writes a task the card doesn't name, and never gives G7 consent for a risky path the card didn't show (U4, A3b).
- **N8** The pure floor does no I/O and doesn't change the verdict types or A1's golden files (L1).
- **N9** Model-written text (the agent's reason and summaries) is never put in a reason's `detail` and never stored as user-typed (I3, K1; S25); O9c shows it escaped.

## Acceptance checks

Pure table tests in `crates/policy`; end-to-end on fixture clones in temporary folders, the agent loop on P1.3's fake provider, A2 F2's fake judge in Auto; no model calls and no network (plan, O6 "Tests").

- **O6-A1 Floor table.** Each row alone gives its level and one reason. Several rows give the highest, every reason in table order. None gives `auto` and no reason.
- **O6-A2 Struggle.** One failed run raises nothing; two raise `approve` with `failedRuns`. One `notDone` (the run then passing with `done`) raises `approve` through the `struggle` row with `judgeNotDone`, read from the earlier run's stored `verdict.result`, not the `judge` row; a second adds `judge` `disputed`; `unsure` gives `judge` `disputed` and `struggle` `judgeUnsure`; `couldNotRun` gives `judge` `couldNotRun`. Mark done after one `notDone` still gives `judgeNotDone`. Two Auto blocks raise nothing; three raise `approve` with `thirdBlock`, a lifted block counted. A pure input with both `disputed` and `couldNotRun` gives both judge reasons in that order.
- **O6-A3 Critical paths.** `SRC/Auth/x` against `src/auth/**` gives `inspect`; anchoring as O4-A6; with a non-empty list, a malformed path and a refused clone root give `inspect`; with an empty list they match nothing.
- **O6-A4 Guard row.** O4's result with only `inApp` raises nothing; with `agentWrite`, `outside` or a modified test it raises `approve`.
- **O6-A5 Raise only.** `reviewMinimum` `approve` with no other row gives `approve`; `inspect` gives `inspect`. The agent's `inspect` raises an `approve` floor; its argument never lowers one. `review: { level: "auto" }`, an empty reason, a whitespace-only reason and a 501-scalar reason are refused and the task stays open. After a restart while a gate card waits, Mark done anyway still uses the last clean-turn call's `inspect`. Determinism as O4-A13.
- **O6-A6 Auto level.** A task with no signal is brought back exactly as P2.8 does, with no card and `review.level` `auto` on `taskFinished`; a `.husky/pre-commit` change gives `riskyPath`, a card, and no `bringBackHeld` record.
- **O6-A7 Hold.** A task touching a critical path: `taskFinished.review.level` `inspect`, a `reviewCard` with `criticalPaths` flagged, nothing in the checkout. A later done task with no signal is not brought back, and its close stores a new card over both at `inspect`, the first card no longer pending.
- **O6-A8 Answer.** Bring back on an `approve` card stores `reviewAnswered` before `bringBackStarted`, then brings back both tasks with the card's risky path allowed. At `inspect`, Bring back without `opened` answers `sectionsNotOpened` and writes nothing; with each flagged id it brings back; with none flagged it needs `diff`. A stale card id answers `unknownCard`. During a run it answers `chatBusy`. With `core.hooksPath` set in the checkout after the card was stored, so that a changed file is newly risky, Bring back stores nothing, writes nothing, stores a new card whose `riskyPaths` lists the file, and answers with its `reviewCardId`. If the hooks path changes between that check and the write, the newly risky path is held `riskyPath` (A3b).
- **O6-A9 Keep.** Keep stores `reviewAnswered` `kept`, leaves the commits and the checkout as they were, and the next done close shows a card over the kept task and the new one.
- **O6-A10 Bring back now.** An abandoned task touching a critical path: its `taskFinished` carries `inspect` at the close and no card is stored then; `task.bringBack` writes nothing and answers `reviewCardId`; the card's Bring back brings it back. Removing the critical path and pressing Bring back now again still needs the card. An abandoned task with no signal is brought back at once, as today. After a Bring back answer followed by a `changedSince` hold, the user fixes the file and Bring back now brings it back with no new card; if `core.hooksPath` changed meanwhile so a file is newly risky, Bring back now stores a new card instead. A pending card whose level is stale after a `reviewMinimum` raise is replaced by a new card.
- **O6-A11 Union.** Task A adds `tests/x.rs`, task B modifies it: the card's level is at least B's own `approve`, and `weakenedTests` lists `tests/x.rs`. A critical path added to the config after A closed raises the next card's level, and so does `tests/**` added to `testFiles` after a task changed an existing test. Two tasks with `minimum` give one `minimum` reason, and their `criticalPath` paths are united.
- **O6-A12 Mark done.** Mark done on a change to an existing test records `surface` `weakening`, `testFilesAtStart`, and level `approve`. Mark done anyway after three failed runs gives `approve` with `failedRuns`. Mark done with no changes stores no `review`.
- **O6-A13 Config held.** With the config edited outside the app, a task with no other signal closes at `approve` with `configHeld`, and `criticalPaths` and `reviewMinimum` come from the acknowledged content.
- **O6-A14 Repair.** Records cut between `reviewAnswered` and `bringBackStarted`: the start stores the missing `reviewCardAnswered` first, then brings the tasks back with no prompt, consenting only to the stored risky paths. Cut between `reviewAnswered` and `reviewCardAnswered`: the event is added once. Cut between `taskFinished` (level above `auto`) and `reviewCard`: the card is stored and nothing is written. Cut between `taskFinished` and the mirror: the mirror's `gate.review` holds every D2 field. A git error in R1 is logged and the other chats are repaired. The rebuilt pending card and its `pendingReviewMode`, after a mode switch, equal the live ones.
- **O6-A15 Notification fields.** A card stored in an Auto chat sets `pendingReviewId` and `pendingReviewMode: auto` on `chat.stateChanged` and `ChatInfo`; in Ask it sets mode `ask`. A superseding card replaces the id with its own; answering clears it. The notifier itself is tested in O9c.
- **O6-A16 Diff.** `review.diff` returns a text file's diff over the card's `baseCommit` to `headCommit`: an edit to the work tree after the card leaves the answer unchanged; a textconv or diff driver is not applied; a `-diff` or `binary` attribute on a source file, in the commit and again in the live work tree, still gives its text. A file with a NUL byte gives its name only, with `reveal` too. A `.env` path gives name and `secret: true` without `reveal`, and its text with `reveal: true`. A large file is cut at 262,144 bytes on a character boundary with `cut: true`. `unknownPath` answers a path not in the change, `.`, `:(glob)*` and `-p`; `unknownCard` answers an answered card.
- **O6-A17 Wire.** `taskFinished` with `review` and `reviewCard` match golden JSON; `review.answer` and `review.diff` are on the relay's allow-list; `PROTOCOL_VERSION` is one higher; the generated TypeScript is fresh; A1's golden verdict files pass unchanged.
- **O6-A18 Install base** (O2 E2). In a clone with an `svapna install` commit (seeded by the fixture, or O2's once merged) that rewrote a lockfile on a critical path, the first task, which doesn't touch it, closes at `auto`, and its card or bring-back never lists the lockfile.
- **O6-A19 Tool bytes** (P9). The `finish_task` declaration's bytes are the same before and after O6's PRs.

## Settled by the reviewer (Fable, 18 Dec; on Paril's veto list)

Questions:

- **O6-Q1 (a)** Any judge `notDone` or `unsure` in the task raises `approve` through `struggle` (F6). Q14's own words, repeated in tension 7 and section 11, have no "twice"; the judge row still covers the second one. Cost: a task the judge doubted once is held even after a later `DONE`.
- **O6-Q2 (a)** Failed runs count at Mark done anyway (F7). O3 H3 hands them at every close, and it only adds a stop. Cost: Mark done anyway is nearly always followed by a card.
- **O6-Q3 (a)** The closing call's `review`, or the last call that passed F2 (I3). "Highest in the task" adds no safety, since the agent can simply not recommend.
- **O6-Q4 (a)** The `review` field lands with O0-P's PR, its bytes pinned (P9). The declaration is part of the cached prefix.
- **O6-Q5 (a)** The union uses stored task floors plus the whole change's path and present-state rows (U2). It never loosens a held task; removing a critical path loosens later tasks.
- **O6-Q6 (a)** A stored Bring back answer covers its tasks (A5). The answer names commits, which can't change; A3a and A3b keep its consent to the risky paths the card showed.
- **O6-Q7 (a)** The caller passes the paths P2.8's own G7 check names (I2). One list, no change to P2.8.
- **O6-Q8 (a)** `inspect` is checked by the daemon (K3, A2). A UI bug can't skip it.
- **O6-Q9 (a)** `review.diff` per path, from commits (K4, Fix 3). The card shows the diff and nothing served one. Its secret-file part is O6-P1.
- **O6-Q10 (a)** New `pendingReviewId` and `pendingReviewMode` fields; A4 W2 gains held reviews, with A4 W4's text unchanged (W1). Reusing `pendingAskId` would read as a permission prompt.
- **O6-Q11 (a)** Bring back now on a held set stores the card and answers `reviewCardId` (U5). One flow; nothing written without a card.
- **O6-Q12 (a)** Acknowledged `criticalPaths` and `reviewMinimum` while held (I6), as O4-Q7. An outside edit removing a critical path is ignored.
- **O6-Q13 (a)** `review` is `{ level, reason }`, reason 1 to 500 characters, `auto` refused (I3). The card shows why.
- **O6-Q14** Caps and fail-closed paths as written, the section cap lowered to 500 (F5, F8, K2; Fix 6). A malformed path fails closed at `inspect`.
- **O6-Q15, changed by Fable 18 Dec after the Antigravity review.** An abandoned task's floor is fixed at its close (I8, U3); its card still comes at a later done close or at Bring back now. Computed later, the floor could be lowered by a list edit, leave a card pending for ever, and need inputs (Auto blocks, failed runs, edit facts) that are gone by then. The first ruling, a floor computed when a union first covers it, is replaced.

Fixes applied: the whole change's base follows O2 E2 (U2, U4, K4); Bring back checks G7 again before storing anything (A3a, U7); `review.diff` reads commits, not the work tree (K4); P9 pins the declaration's bytes; F8's judge details follow O5 D1 (`disputed`, `couldNotRun`); the card's size is bounded (K2); O6-A2 names the `struggle` row.

Antigravity review (18 Dec), as Fable triaged it: ten findings, all accepted, none rejected, no Paril item. Each applied fix is marked (Antigravity finding, Fable 18 Dec; Paril may veto) in the body:

1. `.gitattributes` can't blank a diff: binary from the blob's bytes, text with `--text`, `--binary` dropped (K4, O6-A16).
2. `review.diff`'s path must be one of the card's changed paths exactly, passed with `--literal-pathspecs --` (K4, P4).
3. The card stores `baseCommit` and `headCommit`; `review.diff` serves the pending card only; the cut is 262,144 bytes on a character boundary with `cut: true` (K1, K4).
4. G7 consent covers only the risky paths a card showed, on the press, on Bring back now over answered tasks, and in repair; a change inside P2.8's G7 check that only adds a hold (A3, A3b, A5, U5, U7, R1).
5. An abandoned task's floor is fixed at its close (I8, U3; changes O6-Q15).
6. Task-wide judge and failed-run history is read at every close from the stored runs' `verdict.result`; closing-run facts come only with a gate pass (I4, intro).
7. `reviewCard.tasks[]` gains `agentReview`; `detail` is always a fixed token (K1, F8, I3).
8. Union reasons: table order, identical rows merged, paths united and capped again, one `agent` reason at the highest level (U2).
9. Repair order P2.5 C7, P2.8 W5, R2, R1, R3, P2.8 R1.3; R3 by task id; the pending card is the latest one no answer names; an R1 error doesn't stop the start (R).
10. `taskFinished` carries, stored-only, every D2 field and the guard paths up to 500; the card stores its `mode`; the last clean-turn `review` is rebuilt from stored calls (D1, D2, K1, I3, W1).
11. A pending card is kept only when it equals a fresh computation; the whole-change rows include `testChange` (U5, U2).
12. Types: `reviewCardAnswered.answer` is `ReviewAnswer`, with repair's mapping; a section's `id` is its `kind`, `diff` reserved; `layerNotRun` uses O3's layer names; `configHeld` is the state; with no critical paths a malformed path matches nothing; the reason is 1 to 500 scalar values, not blank (P2, K2, F5, F8, I, I3, R2).
13. Tests and PR2: O6-A15 replaces the id on supersede and leaves the notifier to O9c; the wire carries raw strings and K5's escaping is O9c's; O6-A18 seeds an install commit or waits for O2 (O6-A15, K5, PR2, O6-A18).

Test agent's questions (18 Dec), as Fable ruled: eleven settled, applied in the body and marked (test agent's question, Fable 18 Dec; Paril may veto):

1. Q1: `testChange` gives one reason with `paths` for path causes, then one per edit cause, `agentWrite` or `outside`, with no `paths` (F8). Its two V-3 lines follow O9-P1.
2. Q2: `omitted` is present exactly when `paths` is, `0` when nothing was left out (F8).
3. Q3: the `criticalPaths` section unites today's matches with the covered tasks' stored `criticalPath` paths in the whole change (K2).
4. Q4: the union gains the latest card naming a waiting task not brought back, pending or kept (U2, S4, U6). Cost: a card raised only by a list edit stays after the edit is undone, until Bring back.
5. Q5: a task is covered only when its last `reviewAnswered` is `broughtBack`; a later Keep uncovers it (U5, A5).
6. Q6: the last clean-turn `review` skips calls whose arguments failed the check, so an earlier valid `inspect` stays (I3).
7. Q7: `review.diff` checks `readOnly` (read-only, `failed` or `damaged`) after `unknownChat` and before `unknownCard` (K4, P4).
8. Q8: an empty section is left off the card; `rest` is the paths in none of the four path sections; `changedByChecks` is an overlay (K2).
9. Q9: `review.answer` checks in P2.5 X5's order: `unknownChat`, `unknownCard`, `shuttingDown`, `chatBusy`, then `sectionsNotOpened` (A2).
10. Q10: a pending card is kept only when its `sections` also equal a fresh computation (U5).
11. Q13: every path in `riskyPaths` raises `riskyPath`; passing only changed paths is the caller's contract (I2).

Test-only: Q12, A5 as written (a task whose last answer is `broughtBack` needs no new card unless G7 names a new risky path). Follows: Q11, under O6-P1 (K4, Decided by Paril (18 Dec)).

Contradictions:

- **Q14's judge signal against deep dive 11's "twice":** settled by O6-Q1. The plan's test "one failed gate run raising nothing" means a run a check failed.
- **The answer in the `finished` record:** its own `reviewAnswered` record (D3), since the `finished` record is written before any answer exists.
- **The `review` field and "O6 changes no prompt bytes":** settled by O6-Q4.
- **Mark done anyway and "the override doesn't raise the floor":** settled by O6-Q2.
- **"Loosen by removing a critical path" against a held task's stored floor:** settled by O6-Q5.
- **A4 W knows only `pendingAskId`:** settled by O6-Q10; an amendment to A4 W2.
- **No method serves the card's diff:** settled by O6-Q9.
- **G7 needs the checkout:** settled by O6-Q7, with A3a.
- **Two meanings of "held" and "brought back":** deep dive 12's values stay; D3 says what each means.
- **`inspect`'s orchestrator sections:** they wait for the orchestrator (K3).
- **A missed `auto` bring-back after a crash:** O6 doesn't widen P2.8 (R3).
- **The plan's O6 Touches:** `relay.rs` added (L5, P8); the allowed agent write is inside O4's `raisesFloor`.
- **`chatBusy` on the card:** as P2.8 H3 (A1). O9c's card must say why it can't be answered while the agent works; that line is copy for Paril.
- **O3 H3's "changed by checks":** it feeds the card (K2), not the floor.

## Decided by Paril (18 Dec)

**O6-P1 Does the review card show the diff of a secret-named file?**

- *Part of svapna:* the held review card's diff (K4, `review.diff`), which the user reads before pressing Bring back.
- *Why it came up:* the planner hid the diff of any path matching the secret-file names (`.env`, `.env.*`, `*.pem`, `.npmrc` and the rest), as the completion judge does (S14). The judge's rule exists because the agent's read rules deny those files; the user is not the agent. With the diff hidden, the user approves a change to their own `.env.example` or `.npmrc` without seeing it, and at `inspect` "open the diff" shows nothing for it. If O2-P1 is answered (a), a copied `.env` could be in the change, which makes this matter more.
- *Options:* (a) name and status only, as first drafted; (b) shown like any file; (c) hidden at first, with one click to show it.
- *Fable's recommendation:* (c). The user must be able to see what Bring back writes into their folder, and a hidden default keeps a secret off a shared screen. K4 is written to (c) for now (Paril, 18 Dec, O6-P1).
- *Added from the test agent's question Q11:* what `secret` means with `reveal`. Under (c), `secret` is the name class, `true` with and without `reveal`, and `text` is present only with `reveal: true`; K4 says so (Paril, 18 Dec, O6-P1). Under (a) or (b) that line changes with the option.
- Decided: (c), hidden at first, with one click to show it; `secret` is the name class and `text` comes only with `reveal: true`, Paril, 18 Dec (accepted the reviewer's recommendation)
