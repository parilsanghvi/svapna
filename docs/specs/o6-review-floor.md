# Spec O6: the review floor and layer 6

**Status:** planner draft, reviewed by Fable 18 Dec; Paril items pending. Base 96e94aa (branch `claude/project-thread-axxeo8-o6spec`, on main 9d36957 with the decided O1, O4 and O3 specs). Rules Fable settled are marked "(O6-Qn, Fable, 18 Dec; Paril may veto)" and listed under "Settled by the reviewer"; the one rule waiting on Paril is marked "(pending Paril, O6-P1)" and listed under "For Paril". The `O6-` prefix keeps these apart from Paril's Q1 to Q15 of 11 Dec, which plain "Qn" means here.

**Package:** O6 of V2.3 (issue #138), in the [package plan](../plans/v2.3-packages.md) of 11 Dec. **Decided design:** [onboarding-and-gates.md](../deep-dives/onboarding-and-gates.md) sections 6, 7, 11 and 12; Paril's calls Q6, Q7 (a), Q13 (a) and Q14 (paths only; no built-in table; the struggle signal is a second failed gate run, a judge `NOT_DONE` or `UNSURE`, or a third Auto block); the reviewer's settled items S2, S7, S8, S18, S20, S23, S24, S25 and S27, and structural call B1 (Paril, no veto, 11 Dec); [architecture.md](../architecture.md) sections 2 and 4 and [auto-mode.md](../deep-dives/auto-mode.md) "Review", as PR 172 amended them: bring-back is automatic at `auto`; at `approve` or `inspect` the commit is held on a review card, to bring back or keep in the clone. **Builds on:** O1 (C3 `criticalPaths` and `reviewMinimum`, H4, H5, I1, P6 `ReviewLevel`), O3 (H1 to H4, T1, T3, E1, U4, W3, W4, D3, D5, P1, P2), O4 (I1 to I5, M1 to M4, C1 to C4, G1 to G8, D1, W3, O4-Q7), P2.8 (B1 to B4, G7, W1 to W5, H1 to H3, Q1, R1), P2.5 (C1, C3, C7, F2, X2, X5), P2.2 K1, K4 and K7, A3 (C5, R2, P10), A4 W, P1.4 M6, P2.1 R2.

O5's judge answer reaches O6 only through O3 H2's outcome and O5 D1's completion layer states (`disputed` for a second `notDone` or `unsure`, `couldNotRun`; O5 H3). It is stubbed as `skipped` until O5 lands, so O6 runs beside O5 (plan, step 3). The whole change's base is P2.8 B4's as O2 E2 amends it: the install commit when there is one, else the baseline commit. Auto is released and A1 to A4 are merged, so nothing in V2.2 holds O6 back.

## What this package delivers

When a task closes with a commit, svapna computes its review floor in code: `auto`, `approve` or `inspect`, highest signal wins, from the paths it changed and from facts about how it went. At `auto` the commit is brought back on its own, exactly as P2.8 does today. At `approve` or `inspect` it is held on a review card with Bring back and Keep in the private copy. Later tasks of the chat wait behind it, and when several tasks wait, one card covers the whole change Bring back would write, at the floor of all of them. At `inspect`, Bring back works only once each flagged section has been opened. Pressing Bring back stores the answer first, so a restart finishes the bring-back, and the press counts as P2.8 G7's consent. The agent can ask for a stricter review through `finish_task`'s `review` argument; the project's review minimum can only raise the floor. A held review in an Auto chat notifies the user while the window isn't focused. The floor, its reasons and the answer are recorded.

## Where it lives (L)

- **L1 Pure floor** (B1). A new module in `crates/policy/src/`, beside O4's guard module. It reuses O4's compiled list type and matching (O4 I2, M1 to M4), adds only public types and functions, and leaves `Verdict`, `CommandReport`, `Rule`, the engine and `BUILTIN_RULES` unchanged, so A1's golden verdict files stay byte-identical (plan, O6). No file system, process, clock or randomness (P2.1 I).
- **L2 Wiring at the close.** `crates/agent`: the floor's inputs are gathered where the task closes (O3's `gate` module hook H3 for `finish_task`; P2.5's close for Mark done), in `task.rs` and the gate module. `tools/finish_task.rs` reads the `review` argument (I3).
- **L3 The review step.** A new module `crates/agent/src/workspace/review.rs` beside `bring.rs`: the hold, the union over waiting tasks, the card, the answer and its repair. `bring.rs` gains one trigger for an answered card (A3). `apply.rs` exposes G7's `is_risky` and the hooks prefix to O6 (I2) and is otherwise unchanged.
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
  | `agent` | The agent's `review` argument | its level | deep dive 11 |
  | `minimum` | The project's `reviewMinimum`, when not `auto` | its level | S7; O1 C3 |

- **F3 Paths only** (Q14). No row reads diff size, a cut diff (S14), a reverse-reference count (S16), or a built-in manifest, lockfile, CI, hook or agent-instruction table. Such files raise the floor only through the user's critical paths and gate surface and P2.8 G7's list.
- **F4 Raise only** (S7, S8). Nothing lowers the floor: not a `done` verdict, not the agent, not a knob. `reviewMinimum` and the agent's argument can only add a row. The user loosens only by changing their own lists for later tasks, or by pressing Bring back on a held card.
- **F5 Critical paths** (S22). Each changed path is matched against `criticalPaths` with O4's matching (M1 to M4): P2.1's matcher, case-insensitive, anchored at the clone root as O4 M2 is. The list comes compiled by O4's constructor (O4 I2), which refuses what O1 C4 refuses. A malformed path (O4 C4) counts as a match, so the floor fails closed at `inspect` (O6-Q14, Fable, 18 Dec; Paril may veto). A clone root `parse_absolute` refuses makes every change a match (O4 I3's fail-closed rule).
- **F6 Struggle** (Q14). Failed gate runs are O3 E1's: `gateFinished` with `result: "failed"`, a first `notDone` included, never a stopped, cut-off or cancelled run. One failed run raises nothing; a second raises `approve`. Any `notDone` or `unsure` in the task raises `approve`, as Q14 reads (O6-Q1, Fable, 18 Dec; Paril may veto). The Auto block count is A3 C5's for the task, from A3 R2's rebuilt state: every judge block, a third-block prompt included, and blocks the user later lifted.
- **F7 At every close.** The floor uses the task's facts at every close with a commit, Mark done and Mark done anyway included: failed runs and Auto blocks count there too. The override itself adds no row (deep dive 7; O6-Q2, Fable, 18 Dec; Paril may veto).
- **F8 Output.** Type sketch: `Floor { level, reasons: [Reason] }`, a reason being `{ row, level, paths?, detail? }`: `paths` for `criticalPath`, `testChange` (the path causes) and `riskyPath`, at most 100 each with the number left out; `detail` for `judge` (`disputed` or `couldNotRun`, O5 D1's states), `layerNotRun` (the layer), `configHeld` (the state), `struggle` (`failedRuns`, `judgeNotDone`, `judgeUnsure`, `thirdBlock`, one reason per kind that holds), `agent` and `minimum` (the level). The same input always gives the same output in the same order.

## Inputs at a close (I)

The pure function's input, type sketch: `{ changes: [{ path, status }], cloneRoot, criticalPaths, riskyPaths: [path], guard?, failedRuns, notDoneCount, unsure, couldNotRun, layersNotRun: [layer], autoBlocks, configHeld, agent?, minimum }`.

- **I1 Changes.** The task's changed paths against its start commit, with P2.2 K4's statuses and no rename detection, from the tree the task commits: O3 T1 for a gate pass (O3 T2), K1's staged tree for Mark done. They are the `finished` record's `files` (P2.5 C3).
- **I2 Risky paths.** The changed paths that P2.8 G7's own check (`is_risky` in `crates/agent/src/workspace/apply.rs`) names, with the checkout's `core.hooksPath` read as G7 reads it at that moment. When the checkout or its config can't be read, the fixed names only. The caller computes them and passes them in, so G7's list stays in one place (O6-Q7, Fable, 18 Dec; Paril may veto). P2.8's own G7 check still runs at bring-back, so a hooks path set later still holds the task there (U7).
- **I3 The agent's argument.** `finish_task` gains `review?: { level, reason }`: `level` is `approve` or `inspect` (`auto` is refused by the schema, since it could raise nothing), and `reason` is 1 to 500 characters (O6-Q13, Fable, 18 Dec; Paril may veto). A bad value fails the call's argument check as any malformed call does; the task stays open. The input is the `review` of the call that closes the task; for Mark done and Mark done anyway, that of the task's last `finish_task` call that passed P2.5 F2's clean-turn rule, if any (O6-Q3, Fable, 18 Dec; Paril may veto). The reason is model-written text: stored with the call, shown escaped and marked as the agent's words, never user-typed, so it can't reach memory by the instruction route (S25's rule, applied to it).
- **I4 Gate facts** (O3 H3). For a close that follows a gate run: O3 W1's guard result, the task's failed runs (O3 E1), each layer "not run" with reason `denied` in the passing run (O3 U4), and layer 5's answer (O3 H2). Until O5 lands, the answer is O3 H1's `skipped`, so the judge rows never hold.
- **I5 The guard where no gate ran** (O4 W3, O4-Q7). On Mark done and Mark done anyway, O6 calls O4 on the commit's changes (I1), with O4 I4's run files from an engine report resolved against a lexical view of the task's commit, never the live work tree, and the config-edit facts O3 W3 stored for the task. It records O4's result as the `finished` record's `surface`, and `has_test_files` on the start commit's listing as `testFilesAtStart` (O3 W4, D5).
- **I6 The config** (O1 I1). The state at that moment gives `configHeld`. While `ok`, `criticalPaths` and `reviewMinimum` come from `current`. While held, they come from `acknowledged`, or the defaults when nothing is recorded; the floor is `approve` at least anyway (O6-Q12, Fable, 18 Dec; Paril may veto, following O4-Q7's lists).
- **I7 Auto blocks.** The task's A3 C5 count from the chat's rebuilt state (A3 R2). Outside Auto chats it is whatever the task gathered while in Auto, often 0.
- **I8 When.** The floor is computed after P2.5 C1 step 1 (K1's commit) and before step 2 (`taskFinished`), so the commit point carries the level (D1). A close with no commit (no changes, P2.5 C4; a read-only chat, P2.5 X5) computes no floor and brings nothing back. A task closed as abandoned computes its floor when the review step first covers it (U3, U5), from the same inputs.

## The review step (S)

Q7 (a): layers 3 to 5, then the commit, then layer 6, then bring-back.

- **S1 Replaces B1's call.** Where P2.8 B1 calls `bring_back` with `Closed` (after a run ends `Finished`, and after Mark done with a commit, `crates/daemon/src/chats.rs`), the daemon runs the review step instead, under the same conditions: a task closed as done with a commit, in a chat with a ready clone.
- **S2 Waiting tasks.** The waiting tasks are P2.8's: the finished tasks with a commit after the last brought-back one, not brought back, in order (B2, B4; `waiting` in `bring.rs`).
- **S3 Alone at `auto`.** When the closing task is the only waiting task and its floor is `auto`, P2.8 B1 runs exactly as today: `bring_back` with `Closed`, and G7 still holds a risky path (U7).
- **S4 Otherwise, the union.** The step computes the union floor over every waiting task (U2).
  - At `auto`, P2.8 runs as today: `bring_back` with `Closed`, which holds the task `earlierNotBroughtBack` behind an earlier one (P2.8 Q1).
  - At `approve` or `inspect`, nothing is written. The step stores a review card over all waiting tasks (K) and sends it. That is the hold (Q7, PR 172): the tasks stay committed in the clone, and later tasks of the chat wait behind them (P2.8 B2).
- **S5 No new held reason.** A review hold stores no `bringBackHeld` record; the card is its record. P2.8's records, reasons and R1 rules are unchanged.

## Held tasks and one card (U)

- **U1 One card per chat** (S24). At most one card is pending in a chat. A new card supersedes the pending one, which stops being pending.
- **U2 The union floor** (S24). Over a set of waiting tasks, the highest of:
  - each task's own floor, as stored at its close (D1), or computed now for a task closed as abandoned (I8);
  - the floor of the whole change Bring back would write (P2.8 B4 as O2 E2 amends it: from the last brought-back commit, or else the install commit when there is one, or else the baseline, to the newest task's commit; so the install's own changes are never read), using only the rows that read paths or the present: `criticalPath`, `riskyPath`, `configHeld` and `minimum`, with I6's values as they are now.
  A task's stored floor is not recomputed with today's lists, so removing a critical path loosens later tasks, not a held one; the user loosens a held one by pressing Bring back (O6-Q5, Fable, 18 Dec; Paril may veto).
- **U3 Abandoned tasks.** A task closed as abandoned in the set has no stored floor; its floor is computed when a union first covers it, at a later done close or at Bring back now, with I5's guard call on its commit (O4 W3, O4-Q7; O6-Q15, Fable, 18 Dec; Paril may veto). It is recorded on the card (K1), not on its `finished` record.
- **U4 The card covers what Bring back writes** (S24; P2.8 B4). A card's tasks are the waiting tasks when it is stored, a prefix of the chat's waiting list. Its Bring back writes exactly those tasks, from the card's base (U2: the last brought-back commit, else the install commit, else the baseline; O2 E2) to the card's newest task's commit, never a later task closed after the card.
- **U5 Bring back now** (S24; P2.8 H3). `task.bringBack` runs the review step over every waiting task before it writes anything:
  - when the union floor is `auto`, or every waiting task is covered by a stored `broughtBack` answer (A5), it brings back as P2.8 H3 does today, its click being G7's consent;
  - otherwise it writes nothing, stores a card over the waiting tasks (or keeps the pending card when it covers exactly them), and answers `{ taskIds, broughtBack: false, reviewCardId }` (P6). The app opens the card (O6-Q11, Fable, 18 Dec; Paril may veto).
  So an abandoned task's Bring back now, and a kept task's, go through the same card at its floor.
- **U6 Later tasks wait** (P2.8 B2). While a card is pending or its tasks were kept, a later done task never reaches the folder on its own: its close runs S4 over all waiting tasks, so its card covers the earlier ones too.
- **U7 G7 as the backstop.** A card's Bring back is G7's consent only for the risky paths the card showed (A3a). A risky path the floor missed at an `auto` close (a hooks path set after the close) is still held by P2.8 G7, as today, and its Bring back now goes through U5.

## The review card (K)

- **K1 What it holds** (deep dive 11). Type sketch: `reviewCard { cardId, taskIds, level, reasons, tasks: [{ taskId, level, summary? }], sections }`:
  - `level` and `reasons`, the union floor (U2), and each task's own level;
  - `summary`, each task's `finish_task` summary, shown marked as the agent's words (deep dive 11); the agent's `review` reason is in the task's `reasons`;
  - `sections` (K2). The gate strip and the judge's verdict and reasons (S25) come from each task's `taskFinished.gate` (O3 P2; O5), which the app already has.
- **K2 Sections.** Each `{ id, kind, flagged, paths: [{ path, status }], omitted }`, over the whole change (U4), in this order, a section with no path left out:
  - `criticalPaths`: the paths `criticalPath` matched; flagged when the level is `inspect`;
  - `weakenedTests`: the path causes of each covered task's guard result that are in the whole change; flagged when the level is `inspect`;
  - `testsAndCheckConfig`: O4's first section (D1) for the whole change, from one O4 call on it with I6's lists, shown on its own (deep dive 7, 11);
  - `riskyPaths`: I2's paths for the whole change (auto-mode "Review": the separate section runs off the user's lists and G7);
  - `changedByChecks`: the union of the covered tasks' O3 T3 lists that are in the whole change (S23);
  - `rest`: every other path.
  A path may sit in more than one section. Each list holds at most 500 paths in change order, with `omitted` the number left out, so a card event names at most 3,000 paths: about 300 KiB at 100 bytes a path, and one more such event in `messages.jsonl` each time a card is superseded (O6-Q14, Fable, 18 Dec; Paril may veto; cap lowered from 2,000 by Fable's fix 6). The card also stores, as a stored-only field (P1.4 M6), the full set of `riskyPaths` it showed, uncut, for A3a.
- **K3 `inspect`** (deep dive 11). The flagged sections are `criticalPaths` and `weakenedTests`; resolved merge conflicts and files a child didn't own wait for the orchestrator. When the level is `inspect` and no section is flagged, the section `diff` (the whole change) must be opened instead. Bring back at `inspect` must carry every flagged section's id, or `diff`, in `opened` (A2) (O6-Q8, Fable, 18 Dec; Paril may veto).
- **K4 The diff** (deep dive 11: the card shows the diff). `review.diff { chatId, cardId, path, reveal? }` returns one path's diff over the card's whole change, as plain text cut at 256 KiB with a marker (O6-Q9, Fable, 18 Dec; Paril may veto).
  - **Commits, never the work tree.** It diffs the card's base commit (U4) against its newest task's commit, by harness git with P2.2 G4's and G5's checks and K7's flags (`--binary --no-renames --no-ext-diff --no-textconv`), so no textconv, external diff or `.gitattributes` rule applies (auto-mode.md "Review"). It takes no chat claim, since it never reads the work tree the agent may be changing for the next task, and writes nothing.
  - A binary file gives its name and status only.
  - **Secret-named files.** A path matching P2.1 R5's secret-file rules is hidden at first: without `reveal`, the answer gives its name and status with `secret: true`; with `reveal: true`, the text, as for any file. The app shows it after one click (pending Paril, O6-P1).
- **K5 Escaping.** Every path, summary and reason on the card is shown escaped, control and bidi characters included (P2.6; S25).

## The answer (A)

- **A1 Method.** `review.answer { chatId, cardId, answer, opened? }`, `answer` being `bringBack` or `keep` (deep dive 11: Bring back and Keep in the private copy). It takes the chat's claim as `task.bringBack` does (P2.8 H3): `chatBusy` while a run or task action holds it.
- **A2 Checks**, in order, each -32602: `unknownChat`; `unknownCard` (not the chat's pending card, U1; O3 P4's reason reused); `chatBusy`; `shuttingDown`; for `bringBack` at `inspect`, `sectionsNotOpened` when `opened` lacks a flagged section's id, or `diff` when none is flagged (K3). `opened` is ignored otherwise.
- **A3 Bring back: the commit point** (S27). The daemon appends `reviewAnswered { cardId, taskIds, answer: "broughtBack", level, at }` to the chat's `tasks.jsonl`, then stores and sends `reviewCardAnswered { cardId, answer }`, then calls `bring_back` with a new trigger `Answered(taskIds)`: exactly the card's tasks (U4), with G7's consent as P2.8 H3's click has (S24: no second prompt). Every other P2.8 check still applies (G1 to G6, W1 to W5). The answer then returns P2.8 H3's `{ taskIds, broughtBack, reason? }`.
- **A3a G7 checked again before the answer is stored** (Fable fix 2, 18 Dec; Paril may veto). Before A3 stores anything, `review.answer` with `bringBack` computes G7's risky set again over the card's change (I2's way, with the checkout's `core.hooksPath` as it is now). If it holds a path the card's stored risky set (K2) lacks, nothing is stored or written: a new card is stored over the same tasks (superseding this one, U1), and the method answers `{ taskIds, broughtBack: false, reviewCardId }` with the new card's id, as U5 does (P5). So the press is consent only for risky paths the user was shown.
- **A4 A P2.8 hold after Bring back.** If P2.8 then holds the tasks (`changedSince`, `addedExists` and so on), its record, event and R1 rules apply as today, and the stored answer stands.
- **A5 One answer per set** (O6-Q6, Fable, 18 Dec; Paril may veto). A waiting task named by a stored `broughtBack` answer needs no new card while it waits: a later Bring back now over only such tasks runs P2.8 H3 at once (U5). A set holding any other task gets a new card.
- **A6 Keep in the private copy** (deep dive 11). The daemon appends `reviewAnswered` with `answer: "kept"`, then stores and sends `reviewCardAnswered`. Nothing is written or reset: the commits stay in the clone under later tasks, there is no roll-back, and a fix is a new task. The tasks stay waiting, so the next done close or Bring back now shows a card over them again (U5, U6). The divider's "Not brought back" line and Bring back now are O9c's.
- **A7 Recorded overrides** (S8). Bring back on a held card is the only per-task loosening, a user click, and it is recorded (A3).

## Repair (R)

At daemon start, after P2.8 W5's repair and before P2.8 R1.3's missing events (`repair_bring_backs` in `chats.rs`), for each chat:

- **R1 An answer with no bring-back** (S27). A `reviewAnswered` with `broughtBack` and no later `bringBackStarted`, `broughtBack` or `bringBackHeld` record naming any of its tasks: the bring-back runs with `Answered(taskIds)` (A3). The answer is never asked again.
- **R2 A missing answer event.** A `reviewAnswered` whose `reviewCardAnswered` is not stored: the event is stored and sent, in `tasks.jsonl` order, as P2.8 R1.3 does for its events.
- **R3 A missing card.** When the chat's last waiting task closed as done has no `reviewCard`, `reviewAnswered` or P2.8 bring-back record after its `taskFinished`, and the union floor over the waiting tasks (U2) is above `auto`, the card is stored and nothing is written. A crash between the commit point and an `auto` bring-back stays as P2.8 leaves it today (settled by the reviewer).
- **R4 Rebuilt state.** The pending card, each task's level and the stored answers come from the records, in the chat's single load pass, updated on each append, as A3 R2 does; a test checks the rebuilt state equals the live one.

## The notification (W)

- **W1 Fields** (A4 W; deep dive 11). `chat.stateChanged` and `ChatInfo` gain `pendingReviewId?` (the pending card's id) and `pendingReviewMode?` (the chat's mode when the card was stored), sent to every connection while a card is pending, as A3 P10's `pendingAskId` is (O6-Q10, Fable, 18 Dec; Paril may veto).
- **W2 When it fires.** A4 W2 and W3 apply to a new `pendingReviewId` whose mode is `auto`, degraded or not, as to a new `pendingAskId`: once per id, never while the window is focused, never for an id present at connect or in replay. The app calls `notify_waiting` with the card id; the text is A4 W4's fixed text. Clicking opens the chat. The app side is O9c's.

## Records (D)

- **D1 `taskFinished.review`.** The close's commit point (P2.5 C1 step 2) carries `review: { level, reasons }` (F8) when the close has a commit. Repair (P2.5 C7) copies it into the mirror from there, so a crash between steps 2 and 3 loses nothing.
- **D2 The `finished` record's `gate.review`** (deep dive 12; O3 D5). `{ level, reasons, agent?, minimum, configState }`: `agent` the argument's level and reason (I3), `minimum` the `reviewMinimum` used, `configState` O1 I1's state. Present when the close has a commit, also beside `gate: { ran: false }` on Mark done. On Mark done and Mark done anyway, O6 also fills O3 D5's `surface` and `testFilesAtStart` (I5).
- **D3 `reviewAnswered`** in `tasks.jsonl`: `{ type, cardId, taskIds, answer, level, at }`, `answer` being `broughtBack` or `kept` (deep dive 12's values). `broughtBack` here means the user pressed Bring back; only P2.8's `broughtBack` record (W3) means the files were written. It is stored before any P2.8 record of the bring-back it starts (S27). A task's review answer is the last `reviewAnswered` naming it, else `auto` (no review). A task brought back at `auto` is not an approval; silence is neutral (deep dive 12).
- **D4 Chat events** in `messages.jsonl`, with their own `seq`: `reviewCard` (K1) and `reviewCardAnswered { cardId, answer }`.
- **D5 Facts only.** No outcome label (S9), no reward rule (S6). Old `finished` records with no `review` read as tasks with no floor.

## Protocol (P)

- **P1 `TaskFinished`** gains `review?: TaskReview { level, reasons }` (D1). `ReviewReason { row, level, paths?, omitted?, detail? }`. `ReviewLevel` is O1 P6's.
- **P2 Events** `reviewCard` and `reviewCardAnswered` (D4); `ReviewSection { id, kind, flagged, paths, omitted }`; `ReviewAnswer` (`bringBack`, `keep`).
- **P3 `review.answer { chatId, cardId, answer, opened? }`** answers `{}` for `keep`, and P2.8's `TaskBringBackResult` for `bringBack` (A3). Errors: A2's.
- **P4 `review.diff { chatId, cardId, path, reveal? }`** answers `{ path, status, text?, binary, secret, cut }` (K4). Errors: `unknownChat`, `unknownCard`, `unknownPath`, `readOnly`.
- **P5 `TaskBringBackResult`** gains `reviewCardId?` (U5).
- **P6 `ChatInfo` and `chat.stateChanged`** gain `pendingReviewId?` and `pendingReviewMode?` (W1).
- **P7** New `InvalidParamsReason` values: `sectionsNotOpened`, `unknownPath`. `unknownCard` is O3's.
- **P8 Bookkeeping.** `review.answer` and `review.diff` join the relay's allow-list (P2.6 L1, `app/src-tauri/src/relay.rs`). Types are exported with ts-rs (P1.1 P2). `PROTOCOL_VERSION` goes up by one for O6's stack, the next number at merge. The PR lists every new wire name and on-disk field (P2.4 PR1).
- **P9 The tool's schema.** `FinishTaskArgs` gains `review` (I3). Its field descriptions, and any change to `finish_task`'s description, are O0-P's text (plan, O0-P). O0-P's PR carries `FinishTaskArgs.review` with its full schema (the level's two values, `approve` and `inspect`; the reason's 1 to 500 characters), so the cached prefix changes once and O6 changes no declaration byte; O6's tests pin the tool declaration's bytes as unchanged. Until O6 merges, a `review` the agent sends is stored with the call and does nothing (O6-Q4, Fable, 18 Dec; Paril may veto).

## PR split and order (PR)

- **PR1 The pure floor.** L1, F, the input type, table tests. Needs O4 merged (its list type and matching).
- **PR2 Wiring, the hold and the answer.** L2 to L4, I, S, U, K1 to K3, K5, A, R, D, P1 to P3, P5, P7, P8 for `review.answer`. Needs merged: O1's PR1, O3's PR1 and PR2 (H3, the records, Mark done), O4, O0-P (the `review` field), PR1. O5's answer stubbed (I4). U5 lands with S, so no Bring back now can write a held task without its card.
- **PR3 The card's diff and the notification fields.** K4, W1, P4, P6, P8 for `review.diff`. O9c draws the card, the sections, `inspect`'s gating and the notification once PR3 and O5 have merged (B4).
- **Order.** O6 runs beside O5 (plan, step 3); O9c comes after both. O3's T8 and H3 stubs are replaced by PR2.

## Not in O6

- The completion judge and its answer (O5); the gate, retries and Mark done (O3); the guard's rules (O4); the config, its states and the acknowledge card (O1, O9a).
- Every screen: the card, its sections, `inspect`'s gating, the divider's lines, the notification's app side (O9c).
- The wording of `finish_task`'s `review` field and description (O0-P).
- Orchestrator rows: a child's files it doesn't own, resolved conflicts, the merged diff (not built).
- "What the change depends on", a reverse-reference count, diff size (Q14, S16, S14); a built-in name table (Q14); a loosening knob (S7); typed per-task overrides (S8).
- Roll-back of a kept commit; a reject answer (deep dive 11).
- Changes to P2.8's checks, writing, records or held reasons, beyond the `Answered` trigger.

## Must nots

- **N1** No commit whose floor or union floor is above `auto` reaches the user's folder without a Bring back press on a card covering it (S4, U4, U5; Q7).
- **N2** Nothing lowers the floor: no verdict, agent argument, knob or later list edit lowers a stored floor (F4, U2; S7).
- **N3** No floor row reads diff size, a cut, a reference count or a built-in name table (F3; Q14).
- **N4** The floor never uses a tree other than the one the task commits (I1; S23).
- **N5** No bring-back starts from an answer that isn't stored first, and a stored answer is never lost or asked again (A3, R1; S27).
- **N6** At `inspect`, Bring back is refused until every flagged section, or the diff, is reported opened (A2).
- **N7** A card's Bring back never writes a task the card doesn't name (U4).
- **N8** The pure floor does no I/O and doesn't change the verdict types or A1's golden files (L1).
- **N9** Model-written text (the agent's reason and summaries) is never shown unescaped or stored as user-typed (I3, K5; S25).

## Acceptance checks

Pure table tests in `crates/policy`; end-to-end on fixture clones in temporary folders, the agent loop on P1.3's fake provider, A2 F2's fake judge in Auto; no model calls and no network (plan, O6 "Tests").

- **O6-A1 Floor table.** Each row alone gives its level and one reason. Several rows give the highest, every reason in table order. None gives `auto` and no reason.
- **O6-A2 Struggle.** One failed run raises nothing; two raise `approve` with `failedRuns`. One `notDone` (the run then passing) raises `approve` through the `struggle` row with `judgeNotDone`, not the `judge` row; a second adds `judge` `disputed`; `unsure` gives `judge` `disputed` and `struggle` `judgeUnsure`; `couldNotRun` gives `judge` `couldNotRun`. Two Auto blocks raise nothing; three raise `approve` with `thirdBlock`, a lifted block counted.
- **O6-A3 Critical paths.** `SRC/Auth/x` against `src/auth/**` gives `inspect`; anchoring as O4-A6; a malformed path and a refused clone root give `inspect`.
- **O6-A4 Guard row.** O4's result with only `inApp` raises nothing; with `agentWrite`, `outside` or a modified test it raises `approve`.
- **O6-A5 Raise only.** `reviewMinimum` `approve` with no other row gives `approve`; `inspect` gives `inspect`. The agent's `inspect` raises an `approve` floor; its argument never lowers one. `review: { level: "auto" }` is refused by the schema and the task stays open. Determinism as O4-A13.
- **O6-A6 Auto level.** A task with no signal is brought back exactly as P2.8 does, with no card and `review.level` `auto` on `taskFinished`; a `.husky/pre-commit` change gives `riskyPath`, a card, and no `bringBackHeld` record.
- **O6-A7 Hold.** A task touching a critical path: `taskFinished.review.level` `inspect`, a `reviewCard` with `criticalPaths` flagged, nothing in the checkout. A later done task with no signal is not brought back, and its close stores a new card over both at `inspect`, the first card no longer pending.
- **O6-A8 Answer.** Bring back on an `approve` card stores `reviewAnswered` before `bringBackStarted`, then brings back both tasks with a risky path allowed. At `inspect`, Bring back without `opened` answers `sectionsNotOpened` and writes nothing; with each flagged id it brings back; with none flagged it needs `diff`. A stale card id answers `unknownCard`. During a run it answers `chatBusy`. With `core.hooksPath` set in the checkout after the card was stored, so that a changed file is newly risky, Bring back stores nothing, writes nothing, stores a new card whose `riskyPaths` lists the file, and answers with its `reviewCardId`.
- **O6-A9 Keep.** Keep stores `reviewAnswered` `kept`, leaves the commits and the checkout as they were, and the next done close shows a card over the kept task and the new one.
- **O6-A10 Bring back now.** An abandoned task touching a critical path: `task.bringBack` writes nothing and answers `reviewCardId`; the card's Bring back brings it back. An abandoned task with no signal is brought back at once, as today. After a Bring back answer followed by a `changedSince` hold, the user fixes the file and Bring back now brings it back with no new card.
- **O6-A11 Union.** Task A adds `tests/x.rs`, task B modifies it: the card's level is at least B's own `approve`, and `weakenedTests` lists `tests/x.rs`. A critical path added to the config after A closed raises the next card's level.
- **O6-A12 Mark done.** Mark done on a change to an existing test records `surface` `weakening`, `testFilesAtStart`, and level `approve`. Mark done anyway after three failed runs gives `approve` with `failedRuns`. Mark done with no changes stores no `review`.
- **O6-A13 Config held.** With the config edited outside the app, a task with no other signal closes at `approve` with `configHeld`, and `criticalPaths` and `reviewMinimum` come from the acknowledged content.
- **O6-A14 Repair.** Records cut between `reviewAnswered` and `bringBackStarted`: the start brings the tasks back with no prompt. Cut between `reviewAnswered` and `reviewCardAnswered`: the event is added once. Cut between `taskFinished` (level above `auto`) and `reviewCard`: the card is stored and nothing is written. The rebuilt pending card equals the live one.
- **O6-A15 Notification.** With a fake notifier: a card stored in an Auto chat sets `pendingReviewId` and `pendingReviewMode: auto` on `chat.stateChanged`; in Ask it sets mode `ask`; the field clears when the card is answered or superseded.
- **O6-A16 Diff.** `review.diff` returns a text file's diff over the whole change, read from the commits: an edit to the work tree after the card leaves the answer unchanged, and a `.gitattributes` textconv or diff driver is not applied. A binary gives its name only; a `.env` path gives name and `secret: true` without `reveal`, and its text with `reveal: true`; a large file cut at 256 KiB with the marker, and `unknownPath` for a path not in the change.
- **O6-A17 Wire.** `taskFinished` with `review` and `reviewCard` match golden JSON; `review.answer` and `review.diff` are on the relay's allow-list; `PROTOCOL_VERSION` is one higher; the generated TypeScript is fresh; A1's golden verdict files pass unchanged.
- **O6-A18 Install base** (O2 E2). In a clone with an `svapna install` commit that rewrote a lockfile on a critical path, the first task, which doesn't touch it, closes at `auto`, and its card or bring-back never lists the lockfile.
- **O6-A19 Tool bytes** (P9). The `finish_task` declaration's bytes are the same before and after O6's PRs.

## Settled by the reviewer (Fable, 18 Dec; on Paril's veto list)

Questions:

- **O6-Q1 (a)** Any judge `notDone` or `unsure` in the task raises `approve` through `struggle` (F6). Q14's own words, repeated in tension 7 and section 11, have no "twice"; the judge row still covers the second one. Cost: a task the judge doubted once is held even after a later `DONE`.
- **O6-Q2 (a)** Failed runs count at Mark done anyway (F7). O3 H3 hands them at every close, and it only adds a stop. Cost: Mark done anyway is nearly always followed by a card.
- **O6-Q3 (a)** The closing call's `review`, or the last call that passed F2 (I3). "Highest in the task" adds no safety, since the agent can simply not recommend.
- **O6-Q4 (a)** The `review` field lands with O0-P's PR, its bytes pinned (P9). The declaration is part of the cached prefix.
- **O6-Q5 (a)** The union uses stored task floors plus the whole change's path and present-state rows (U2). It never loosens a held task; removing a critical path loosens later tasks.
- **O6-Q6 (a)** A stored Bring back answer covers its tasks (A5). The answer names commits, which can't change; Fix 2 (A3a) guards the risky set.
- **O6-Q7 (a)** The caller passes the paths P2.8's own G7 check names (I2). One list, no change to P2.8.
- **O6-Q8 (a)** `inspect` is checked by the daemon (K3, A2). A UI bug can't skip it.
- **O6-Q9 (a)** `review.diff` per path, from commits (K4, Fix 3). The card shows the diff and nothing served one. Its secret-file part is O6-P1.
- **O6-Q10 (a)** New `pendingReviewId` and `pendingReviewMode` fields; A4 W2 gains held reviews, with A4 W4's text unchanged (W1). Reusing `pendingAskId` would read as a permission prompt.
- **O6-Q11 (a)** Bring back now on a held set stores the card and answers `reviewCardId` (U5). One flow; nothing written without a card.
- **O6-Q12 (a)** Acknowledged `criticalPaths` and `reviewMinimum` while held (I6), as O4-Q7. An outside edit removing a critical path is ignored.
- **O6-Q13 (a)** `review` is `{ level, reason }`, reason 1 to 500 characters, `auto` refused (I3). The card shows why.
- **O6-Q14** Caps and fail-closed paths as written, the section cap lowered to 500 (F5, F8, K2; Fix 6). A malformed path fails closed at `inspect`.
- **O6-Q15 (a)** An abandoned task's floor is computed when a union first covers it (U3). The user gets a card, not a silent hold.

Fixes applied: the whole change's base follows O2 E2 (U2, U4, K4); Bring back checks G7 again before storing anything (A3a, U7); `review.diff` reads commits, not the work tree (K4); P9 pins the declaration's bytes; F8's judge details follow O5 D1 (`disputed`, `couldNotRun`); the card's size is bounded (K2); O6-A2 names the `struggle` row.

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

## For Paril

**O6-P1 Does the review card show the diff of a secret-named file?**

- *Part of svapna:* the held review card's diff (K4, `review.diff`), which the user reads before pressing Bring back.
- *Why it came up:* the planner hid the diff of any path matching the secret-file names (`.env`, `.env.*`, `*.pem`, `.npmrc` and the rest), as the completion judge does (S14). The judge's rule exists because the agent's read rules deny those files; the user is not the agent. With the diff hidden, the user approves a change to their own `.env.example` or `.npmrc` without seeing it, and at `inspect` "open the diff" shows nothing for it. If O2-P1 is answered (a), a copied `.env` could be in the change, which makes this matter more.
- *Options:* (a) name and status only, as first drafted; (b) shown like any file; (c) hidden at first, with one click to show it.
- *Fable's recommendation:* (c). The user must be able to see what Bring back writes into their folder, and a hidden default keeps a secret off a shared screen. K4 is written to (c) for now (pending Paril, O6-P1).
