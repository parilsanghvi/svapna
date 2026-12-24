# Tool fold: test cases (written from the spec, before any code)

Test agent, 7 Dec. Source: `docs/specs/tool-fold.md` (revision 2) on `claude/project-thread-7w48zk` at 6eeeca2, base origin/main c9b01d4. Also used: P1.6 (S4, I5, A1, A10, C5, C6), P2.6 (P1 to P8, W3, T1, T3, the UI fix round's U6), P2.5 F2 and F4, P2.8 (the `taskBroughtBack` line), and the test docs `p1.6-app-tests.md`, `p2.6-cards-tests.md`, `p2.6-rest-tests.md`, `ui-fix-round-tests.md` (cases, harness and fixtures). No code for this change was read for this case list.

**Revision 2 (7 Dec): the planner's clarifications H1 to H8 and the new TC2 wording applied.** Answered ask rows after a run's last tool row are in its fold, and TF1's list is every other kind (H1); the rules count follows lines that still offer Undo (H2); paths compared as given (H3); later pending calls show inside an open fold (H4); a run becomes a closed fold at its first counted result (H5); closing holds the line too (H6); the divider may lead the summary (H7); the fixture replaces command text in displays and rule strings (H8); a task with only `finish_task` and a text row gets no closing message (TC2). Paril, 9 Dec: "N rules added" stays in the fold line (Q0); Q3 has no ruling and its cases test the spec as written.

Paril's 7 Dec chat records (`<svapna home>\chats\01a24e2f-de91-7316-a9c9-524b4a1922f6\messages.jsonl`, 171 records) were read to derive TF-A1's fixture and counts; no file content or command text from them is in this document.

**24 Dec 2026: T-TF-37 to T-TF-42 for TC2's last sentences and P2.5 AO4, as amended that day**, written before the changed code was read. They stand with the other closing message cases.

Case ids are T-TF-01 to T-TF-42. "Pending Qn" points to the questions at the end.

## Conventions

Layers, harness and fixtures are the card slice's (`p2.6-cards-tests.md`, Conventions): **[C]** vitest component tests against FR (`app/src/tests/harness.tsx`) with the layout mock (600 px viewport, 40 px rows); **[CM]** vitest model tests of a pure part (the display-row builder and the fold-line deriver, if the code has them; otherwise the rows run as [C]); **[RS]** static checks; **[E]** end to end on the test-seam app and the stand-in daemon (on demand); **[M]** manual; **[V]** visual or code review. The card slice's `ev()`, `asked()`, `initOffer()`, `answered()`, `cancelled()`, `undone()`, KEY, NEUTRAL, SENT, LIVE, FOLDED, the reference chats **PA**, **PE**, **IO** and the copy table carry over; P2.6 rest's `finished()`, `discarded()` and TASK carry over.

New helpers and checks:

- `tc(seq, callId, name, args)` a `toolCall`; `tr(seq, callId, outcome, display)` a `toolResult` (`outcome` `ok`, `error` or `notRun`); `txt(seq, text)` a model text part (with `messageStarted` and `partEnd` as P1.6's run); `note(seq, kind, text)` a `harnessNote`.
- **FL** = the fold line element (the button). **FL(text)**: a fold line whose visible text, without the caret, is exactly `text`. **CLOSEDF** / **OPENF**: the fold's `aria-expanded` is `false` / `true`. **OPEN(f)** = click f's FL.
- **DROWS** = the rendered display rows, in DOM order, by kind: `user`, `text`, `fold`, `tool` (a tool line outside any fold), `pending` (TF5's line), `ask`, `closing` (TC1's message), `taskEnd`, `stop`, `retry`, `note`, and others as the code names them.
- **INSIDE(f)** = the rows rendered inside fold f when it is open, in order.
- **MODELROWS** = `view.rows` from the chat model (`app/src/model/chat.ts`) for the same events, used as the reference order.

**Copy used in assertions** (TF3; the PR lists all copy):

| Kind | One | N |
| --- | --- | --- |
| `read_file` | `Read 1 file` | `Read N files` |
| `list` | `Listed 1 folder` | `Listed N folders` |
| `search` | `Searched once` | `Searched N times` |
| `write_file` | `Wrote 1 file` | `Wrote N files` |
| `edit_file` | `Edited 1 file` | `Edited N files` |
| `run_shell` | `Ran 1 command` | `Ran N commands` |
| any other name except `finish_task` | `1 other` | `N other` |
| failed | `1 failed` | `N failed` |
| rules | `1 rule added` | `N rules added` |

Order: the seven kind segments in the table's order joined with `, `; then `failed` and `rules`, each joined with ` · `. A zero segment is left out.

---

## What folds (TF1)

**T-TF-01 Consecutive tool rows and the ask rows between them form one fold**
- Verifies: TF1, TF2, TR1.
- Pre: [CM] + [C]. Events: user; one model message with `tc` c1 `list {}`, c2 `write_file { path: "a.txt" }`, c3 `run_shell`; `tr` c1 ok; `asked` a1 for c2, `answered(a1, "allowOnce")`, `tr` c2 ok; `asked` a2 for c3, `answered(a2, "deny")`, `tr` c3 error; a second model message with `tc` c4 `read_file { path: "a.txt" }`, `tr` c4 ok; `taskState waiting`.
- Expected: DROWS = user, one fold (CLOSEDF) with FL(`Read 1 file, Listed 1 folder, Wrote 1 file, Ran 1 command · 1 failed`). The fold spans both model messages (`messageStarted`/`messageEnded` add no row and do not split). INSIDE = c1, c2, a1's line `Allowed once`, c3, a2's line `Denied`, c4, the same order as MODELROWS.

**T-TF-02 Every other row kind ends the run**
- Verifies: TF1, TF-A2.
- Pre: [CM] + [C]. Template: `tc`/`tr` t1 ok, then the splitting row X, then `tc`/`tr` t2 ok, each a `read_file` on its own path.
- Rows (X): a user message (queued and delivered, same task); a model text part; a harness note (`reminder`, `closed`, a resume note with no kind); a `stop` (user stop `error` + `taskState stopped`); a `retrying` event; a `taskEnd` (`taskFinished`); a `taskDiscarded`; and one row of every other row kind `chat.ts` defines that is not `tool` or `ask` (listed by the test from the code's `Row` union at automation).
- Expected: two folds, each FL(`Read 1 file`), with X's row between them; X itself is never inside a fold. `taskState` events (no row) never split.

**T-TF-03 A run of one tool row is a fold**
- Verifies: TF1, TF-A2.
- Pre: [C]. Rows: a. user, `tc`/`tr` c1 `read_file` ok, text. b. the same with c1's `asked`/`answered(allowOnce)` before its result.
- Expected: one fold, CLOSEDF, FL(`Read 1 file`); INSIDE = c1 (a) or c1 and `Allowed once` (b).

**T-TF-04 An answered ask after the last tool row of a run**
- Verifies: TF1, H1.
- Pre: [C]. user; `tc` c1 `read_file` ok; `tc` c2 `run_shell`; `asked` a1 for c2; `answered(a1, "deny")`; `tr` c2 error; then a model text.
- Expected: one fold holding c1, c2 and a1's `Denied` (the ask belongs to its tool's fold even though no tool row follows it); FL(`Read 1 file, Ran 1 command · 1 failed`); the text row after the fold.

## Collapsed by default (TF2)

**T-TF-05 A fold is closed by default and opens to today's lines**
- Verifies: TF2, P1.6 S4, I5, A1.
- Pre: [C] T-TF-01's chat; FR holds `chat.toolResult` answers.
- Steps: render; OPEN the fold; click c1's line; answer `{ modelCopy: "OUT" }`; collapse and expand c1 again; close the fold.
- Expected: before OPEN no tool line or ask line is in the DOM (the virtualiser counts one row) and no `chat.toolResult` is sent; OPEN sends nothing. Inside, each tool line is a collapsed line with its `display`; clicking c1 sends exactly one `chat.toolResult { chatId, seq: <c1's result seq> }` and shows the arguments from the `toolCall` event and the result; re-expanding sends no second call. Closing the fold hides the lines; reopening shows them again and sends nothing (whether c1 is still expanded is not checked, H9).

**T-TF-06 Answered ask lines and Undo work inside an open fold**
- Verifies: TF2, P2.6 P5, P6, TF-A4.
- Pre: [C] PA, then `answered(a1, "alwaysAllow", "r1")`, `tr` c2 ok.
- Steps: OPEN; click Undo; resolve `{}`; push `undone(a1, "r1")`.
- Expected: inside: c1, c2, `Always allowed: npm test` with Undo. One `rules.remove { projectId: "p-c1", ruleId: "r1", chatId: "c1", askId: "a1" }`; the line becomes `Rule removed` (P2.6 Q25: after the result or the event, whichever first); the fold stays open. FL before Undo: `Listed 1 folder, Ran 1 command · 1 rule added`; once the line reads `Rule removed` (after the result or the event, H2): `Listed 1 folder, Ran 1 command`.

**T-TF-07 Open or closed is kept per chat by first row id, and resets at app start**
- Verifies: TF2, P1.6 C5.
- Pre: [C] chats c1 and c2, each with two folds F1, F2 (split by a text row).
- Steps: in c1 OPEN F2; switch to c2 (F1 and F2 there closed); OPEN c2's F1; switch back to c1; push a new tool row that extends c1's F2 at the end; remount the app (a fresh AppStore, as at app start) and open c1.
- Expected: after switching back, c1's F1 CLOSEDF, F2 OPENF; c2's F1 stays OPENF when revisited; extending F2 (same first row) keeps it open. After the remount every fold in both chats is CLOSEDF. No fold state is written to `localStorage`, `sessionStorage` or any relay call (SENT records no new method).

**T-TF-08 Opening keeps the clicked fold line in place; stick-to-bottom resumes only at the bottom**
- Verifies: TF2, P1.6 S4 (stick to bottom).
- Pre: [C] layout mock. A chat whose rows end with a fold of 30 tool lines, then a text row, all scrolled to the bottom (following).
- Steps: note FL's top; OPEN; push 5 new rows; scroll to the bottom; push 1 row. Also close the fold again from the middle of the list (H6).
- Expected: after OPEN, FL's `getBoundingClientRect().top` is unchanged (± 1 px) and the scroll position is not moved to the bottom; the 5 pushed rows do not move the view (following stopped); after scrolling to the bottom, the next pushed row is followed. Closing keeps the clicked FL in place too (H6).

## The fold line (TF3)

**T-TF-09 Copy, order and joins**
- Verifies: TF3.
- Pre: [CM] the fold-line deriver, plus [C] rows rendered.
- Rows (calls in the fold, all `ok` unless named → FL):
  a. one of each kind, one path each: `read_file a`, `list b`, `search`, `write_file c`, `edit_file d`, `run_shell`, `mystery_tool` → `Read 1 file, Listed 1 folder, Searched once, Wrote 1 file, Edited 1 file, Ran 1 command, 1 other`.
  b. the same calls in reverse model order → the same text (kind order is fixed, not call order).
  c. two of each kind with distinct paths → `Read 2 files, Listed 2 folders, Searched 2 times, Wrote 2 files, Edited 2 files, Ran 2 commands, 2 other`.
  d. `run_shell` × 3 → `Ran 3 commands`.
  e. `write_file a` ok, `run_shell` error → `Wrote 1 file, Ran 1 command · 1 failed`.
  f. e plus an answered `alwaysAllow` with `r1` → `Wrote 1 file, Ran 1 command · 1 failed · 1 rule added`.
  g. `write_file a` ok plus two `alwaysAllow` answers with rules → `Wrote 1 file · 2 rules added`.
  h. `run_shell` × 2, both error → `Ran 2 commands · 2 failed`.
- Expected: exactly as listed; a caret precedes the text (visible or as an icon, marker from the code); no trailing separator; no zero segment.

**T-TF-10 Kinds: names to segments, finish_task never counted**
- Verifies: TF3.
- Pre: [CM].
- Rows: `finish_task` ok alongside `read_file a` → `Read 1 file`; `finish_task` ok alone → no counts (T-TF-14); tool names `Read_File`, `read-file`, `shell`, `bash`, `glob`, `""` → each `1 other` (exact names only map to kinds).
- Expected: as listed.

**T-TF-11 What counts**
- Verifies: TF3.
- Pre: [CM].
- Rows (→ FL):
  a. `read_file a` × 3, all ok → `Read 1 file` (distinct paths).
  b. `read_file a` ok, `read_file a` error, `read_file b` ok → `Read 2 files · 1 failed`.
  c. `list {}`, `list { path: "." }`, `list { includeIgnored: true }` → `Listed 1 folder` (a missing `path` counts as `.`).
  d. `list { path: "src" }`, `list { path: "src/" }`, `list { path: "./src" }` → `Listed 3 folders` (paths compared as given, H3).
  e. `edit_file a` × 4 ok → `Edited 1 file`; `write_file a` ok then `edit_file a` ok → `Wrote 1 file, Edited 1 file` (kinds count separately).
  f. `search` × 3 with the same arguments → `Searched 3 times`; `run_shell` × 2 same command → `Ran 2 commands`; `mystery_tool` × 2 → `2 other` (per call).
  g. `write_file a` ok, `write_file b` `notRun` → `Wrote 1 file` (`notRun` counts nowhere, not even in failed).
  h. `write_file a` ok, `write_file b` with no result yet → `Wrote 1 file`; when b's result `ok` arrives → `Wrote 2 files`.
  i. `write_file` with no `path` argument, ok → `Wrote 1 file` (counted as `.`).
- Expected: as listed.

**T-TF-12 Failed counts every `error`, finish_task included**
- Verifies: TF3, P2.6 W3, P2.5 F2.
- Pre: [CM] + [C].
- Rows (→ FL):
  a. PA answered `deny`, `tr` c2 error `The user denied this action.` → `Listed 1 folder, Ran 1 command · 1 failed`.
  b. a user stop during a call: c2 error `interrupted by the user`, c3 `notRun` → the stop row splits; the fold before it: `…, Ran 1 command · 1 failed`; c3 counted nowhere.
  c. `read_file a` ok, `finish_task` error (summary too long) → `Read 1 file · 1 failed`.
  d. a refused write in a read-only chat (`workspace("c1", { state: "readOnly", reason: "midOperation" })`): `tc` `edit_file src/a.txt`, `tr` error with the daemon's display → `Edited 1 file · 1 failed`; OPEN: the line shows that display, equal to the W3 header copy (T-P2.6-80).
  e. `read_file a` ok, `finish_task` `notRun` (an earlier call failed) → `Read 1 file` plus the earlier failure only.
- Expected: as listed; an `error` outcome is counted in its kind segment and in `failed`.

**T-TF-13 "N rules added"**
- Verifies: TF3 (open item), P2.6 P5, P6.
- Pre: [CM] + [C]. A fold whose calls are all ok, with asks answered per row.
- Rows (answers in the fold → rules segment):
  a. `alwaysAllow` r1, r2, r3 → `3 rules added`.
  b. `alwaysAllow` with no `ruleId` (`Allowed once (the rule couldn't be saved)`) → no segment.
  c. `allowOnce`, `deny`, `permissionCancelled`, an init offer answered yes → no segment.
  d. a with `undone(a2, "r2")` → `2 rules added`; then r1 and r3 undone → no segment.
  e. a with Undo clicked on r1 and the result `{}` but no `permissionRuleUndone` yet → `2 rules added` (the line reads `Rule removed` and offers no Undo, H2).
  f. a with Undo on r1 answered `unknownRule` (no event follows) → `2 rules added` (the line reads `That rule was already removed.`, H2).
  g. a, then `rulesStatus("p-c1", "changedOutside")` → the segment is unchanged (only inner lines gain P2.6 P5's suffix).
- Expected: as listed.

## No counts (TF4)

**T-TF-14 An all-zero fold shows its tool lines unfolded**
- Verifies: TF4, TF-A2.
- Pre: [C].
- Rows:
  a. a question task: text `The answer is 4.`, then `tc`/`tr` `finish_task` ok, `taskFinished` by agent.
  b. a run whose only calls got `notRun` (after an F2 failure in an earlier fold split by a text row).
  c. a running chat, `tc` c1 `read_file` with no result yet.
  d. `finish_task` error alone → this fold has a failed count: CLOSEDF with FL(`1 failed`) (no leading separator).
  e. c, then c1's result `ok` arrives.
- Expected: a, b, c: no FL; the tool lines show as today (one collapsed line each, c with U6's pending label `Reading a file…`). d: FL(`1 failed`). e: the run becomes a fold, CLOSEDF, FL(`Read 1 file`), keyed by c1's row, also when the user had expanded c1's line before (H5).

## While running (TF5)

**T-TF-15 Counts grow live and the first pending call shows once, below the fold line**
- Verifies: TF5, TF-A3, U6 (pending label).
- Pre: [C] fake timers; chat `running`.
- Steps: push `tc` c1 `read_file a`, c2 `write_file b`, c3 `run_shell` in one message; then `tr` c1 ok; `tr` c2 ok; `tr` c3 ok; `taskState waiting`. After each push, check; repeat the run with the fold OPEN before c1's result.
- Expected: before c1's result: unfolded (TF4), three pending lines as today. After c1: FL(`Read 1 file`) CLOSEDF, and directly below it (outside the fold) one pending line `Writing a file…` (c2, U6's verb); c3's pending line is not below the fold line. After c2: FL(`Read 1 file, Wrote 1 file`), below it `Running a command…` (c3). After c3: FL(`Read 1 file, Wrote 1 file, Ran 1 command`), no pending line. With the fold open: the pending line still shows below FL and the same call is not repeated inside; INSIDE holds the finished calls and, for calls after the first pending one, their own pending lines (H4).

**T-TF-16 No pending line when the chat is not running**
- Verifies: TF5.
- Pre: [C].
- Rows: a. `tc` c1 ok, `tc` c2 with no result, chat `interrupted` (a resume is queued). b. the same with chat `stopped`. c. a replay (subscribe held) of a running chat with a pending call, then the answer with `chat.stateChanged running`.
- Expected: a, b: FL(`Read 1 file`) and no pending line below it; OPEN shows c2's line as today. c: the pending line appears below FL only once the chat is `running`.

## Waiting card (TF6)

**T-TF-17 A waiting permission card never sits inside a fold**
- Verifies: TF6, TN2, TF-A4, P2.6 P1, P3, P7.
- Pre: [C] PA (c1 `list` ok, c2 `run_shell` waiting on a1).
- Rows: fold closed; fold open; a long fold (40 finished tool lines before c2).
- Expected: DROWS = user, fold FL(`Listed 1 folder`), the pending line `Running a command…` (c2's tool line, U6 label), the LIVE card, in that order; the card is never inside INSIDE, open or closed, and c2's line is not repeated inside. The card is the only accented element (FL carries no accent class). Y, A, N from NEUTRAL each send one `permission.answer` (one per row run); Ctrl+J from another chat opens c1 with the card in view (T-TF-29); `waiting for your answer` shows in the status line.

**T-TF-18 During a replay the waiting card is outside the fold too**
- Verifies: TF6 (the row's own status, not `liveAsk`), P2.6 P1.
- Pre: [C] PA; `chat.subscribe` held; events 1 to 8 pushed and acked.
- Expected: before the subscribe answer, the card row sits below FL and its pending line, outside the fold, not LIVE (KEY("y") sends nothing). After the answer `{ lastSeq: 8 }` it is LIVE in the same place.

**T-TF-19 Once answered, the card's line joins the fold**
- Verifies: TF6, TF-A4, P2.6 P5, P6.
- Pre: [C] PA, LIVE.
- Rows: KEY("y") then `answered(a1, "allowOnce")`; `answered(a1, "alwaysAllow", "r1")` then Undo inside the open fold; `answered(a1, "deny")`, `tr` c2 error; `cancelled(a1)`, `tr` c2 notRun, user stop.
- Expected: while the press is pending (before the event) the card stays outside, showing the pending choice. At the event the card leaves the area below FL and its folded line is inside the fold, right after c2's tool row position in MODELROWS order (Q3, no ruling: as written, while c2 has no result yet). FL after each row's last event: `Listed 1 folder, Ran 1 command`; `Listed 1 folder, Ran 1 command · 1 rule added`, and after Undo's `undone` event without the segment; `Listed 1 folder, Ran 1 command · 1 failed`; `Listed 1 folder` then the stop row. Undo inside the fold sends one `rules.remove` (T-TF-06).

**T-TF-20 A waiting init offer is never hidden**
- Verifies: TN2, TF6, P2.6 P8.
- Pre: [C] IO.
- Expected: as T-TF-17 with the init offer card: outside the fold, below FL and c2's pending line; Y and N answer; after `answered(a1, "allowOnce")` its folded line `You chose to initialise git` is inside the fold; an init offer never adds to the rules segment.

## Closing message (TC)

**T-TF-21 A finish_task close shows its summary above the divider**
- Verifies: TC1, TF-A5, P2.6 T1.
- Pre: [C] TASK-like chat: user; `tc`/`tr` c1 `edit_file a` ok; `tc` c2 `finish_task { summary: "Fixed **a**.\n\n- one\n- two" }`; then, as F4 orders them, `taskFinished` (by agent, done, 1 file), `tr` c2 ok `finished the task (1 file)`, `taskState finished`.
- Expected: DROWS = user, fold FL(`Edited 1 file`), closing message, `taskEnd` divider (`Task finished`). The closing message uses the `text` row's style and the same Markdown component as a model text row: `a` in bold, a two-item list; HTML in a summary (`<img src=x onerror=…>`) renders as a model text row would (no element created, as P1.6's Markdown rules). INSIDE holds c1 and c2 (the `finish_task` line stays in the fold). The summary appears once in the DOM.

**T-TF-22 Live order, replay and reconnect**
- Verifies: TC1, TF-A5, P1.6 S5.
- Pre: [C] T-TF-21's events.
- Rows: a. pushed one per batch; b. replayed in one batch on subscribe; c. a reconnect (`conn("reconnecting")`, `conn("connected")`, re-subscribe from the last seq, nothing new); d. a `seqAhead` reload from 0 (T-P1.6-143's step b).
- Expected: a: after `taskFinished` and before c2's result, no closing message (c2 has no `ok` yet) and the divider shows; after the result the closing message appears above the divider; `taskState finished` changes nothing. b, c, d: exactly one closing message, in the same place, after the catch-up.

**T-TF-23 Which finish_task's summary**
- Verifies: TC1.
- Pre: [C].
- Rows: a. turn 1 `edit_file` error + `finish_task "first"` (`notRun`); turn 2 `edit_file` ok + `finish_task "second"` ok; close. b. `finish_task "x"` ok then `finish_task "y"` `notRun` (being finished) in the same turn. c. two tasks, each closed by `finish_task` with its own summary.
- Expected: a: `second` only, once. b: `x` only. c: each task's summary above its own divider; neither repeats in the other task.

**T-TF-24 No closing message**
- Verifies: TC2, TF-A5.
- Pre: [C].
- Rows: a. Mark done (`finished(t1, "user", "done")`) after a `finish_task` that got `notRun`; b. Close task (`abandoned`); c. Discard (`discarded(t1, 2)`); d. a closing `finish_task` whose `summary` is a number, missing, or `null` in the event; e. tools, then a text answer `Here is what I found…`, then `finish_task` ok in a later turn (the text follows the last non-finish tool row); f. as e with the text in the same model message just before the `finish_task` call; g. a task that stopped (`taskState stopped`) with no `taskFinished`.
- Expected: no closing message in any row; the divider (or stop row) shows as today.

**T-TF-25 An opening line does not cancel the closing message**
- Verifies: TC2.
- Pre: [C].
- Rows: a. text `I'll start by reading the files.`, tools, `finish_task` ok; b. a model message with text `Checking.` then `run_shell` then `finish_task` in the same message (prompt v4's shared final turn), where the text comes before the check; c. text only, then `finish_task` ok, with no other tool in the task (TC2's new wording).
- Expected: a, b: the closing message shows (no text row follows the last non-finish tool row). c: no closing message (TC2).

Shapes for T-TF-37 to 42. **ALONE**: a model message that holds only `finish_task { summary: "SUM" }`, ok, then `taskFinished` by the agent. **RESTART**: `messageEnded` with `interruptedByRestart`, `error` of that kind, `taskState stopped`, then `resumed` and the resume note (P1.5 R2, W3, W4). **PROVIDER**: the same with `transient`, and `resumed` with cause `providerError` (P1.6 I8). **USERSTOP**: `error` and `taskState stopped` with `userStopped`. All rows are in one task unless said.

**T-TF-37 Text before a stop is not the answer**
- Verifies: TC2.
- Pre: [C]. The task changed 1 file, and each row ends with ALONE.
- Rows: a. text, RESTART; b. text, PROVIDER; c. text, USERSTOP, the user's message `go on`; d. `edit_file`, text, RESTART; e. text, RESTART, text, RESTART; f. a whole answer (`messageEnded` with a normal end, then a tool-less next call that fails), PROVIDER; g. text, RESTART, a text of only spaces.
- Expected: `SUM` is shown once, right above the divider. The earlier text stays where it was, once, and so do the stop row and the note.

**T-TF-38 Text before the user's last message is not the answer**
- Verifies: TC2.
- Pre: [C]. The task changed 1 file, and each row ends with ALONE.
- Rows: a. the text `Should it be blue?`, the user's message `yes`; b. a tool, that text, that message; c. text, a message, text, a second message.
- Expected: `SUM` is shown once, right above the divider, and every text and message stays in its order.

**T-TF-39 Text after both is the answer**
- Verifies: TC2.
- Pre: [C]. The task changed 1 file; `NEW` is a model text.
- Rows: a. text, RESTART, `NEW`, ALONE; b. text, USERSTOP, a message, `NEW`, ALONE; c. text, a message, `NEW`, ALONE; d. text, PROVIDER, a tool, `NEW`, ALONE; e. text, RESTART, `NEW` and `finish_task` in one message; f. text, RESTART, `NEW`, a tool, ALONE.
- Expected: a to e: no closing message; `NEW` is shown once and `SUM` nowhere outside the tool line. f: `SUM` is shown, since a tool line follows `NEW`.

**T-TF-40 A note between the answer and the finish changes nothing**
- Verifies: TC2.
- Pre: [C]. The task changed 1 file. A text answer, then X, then ALONE.
- Rows (X): a `reminder` note; a note with no kind; a `finish_task` with outcome `error`; a `retrying` event of the next call.
- Expected: no closing message, as before the change.

**T-TF-41 A task that changed nothing (P2.5 AO4)**
- Verifies: P2.5 AO4, TC2.
- Pre: [C]. 0 files, `noneRan`, no flags.

| Order | Expect at the task's end |
| --- | --- |
| text, RESTART, ALONE | `SUM` and the folded line `Finished` |
| text, a message, ALONE | the same |
| text, USERSTOP, a message, closed by `harness` with no new text | the folded line `Finished`, never nothing |
| text, RESTART, `NEW`, closed by `harness`; the same with ALONE | nothing |
| text, a message, `NEW`, closed by `harness` | nothing |
| an answer, a `reminder` note, ALONE | nothing |

**T-TF-42 Other tasks, and live or replayed**
- Verifies: TC2, TF-A5.
- Pre: [C]. Rows: a. task 1: text, RESTART, ALONE; task 2: an answer, ALONE; b. task 1: an answer, ALONE; task 2: text, USERSTOP; c. T-TF-37 a and T-TF-39 a, pushed one event at a time and replayed in one batch.
- Expected: a: `SUM` above task 1's divider only. b: no closing message for task 1, before and after task 2's stop. c: the same rows both ways.

## Rendering (TR)

**T-TF-26 view.rows is unchanged; the model's tests keep working**
- Verifies: TR1, TN1.
- Pre: [CM] + [RS].
- Expected: for every fixture in this document, MODELROWS is equal (deep) to what BASE's `chat.ts` builds for the same events (the model's existing tests pass unmodified, and this PR does not change how `chat.ts` builds rows). `isWorking` and `liveAsk` give the same values as BASE for PA, PE, IO and the TF-A1 fixture at every seq. Folds, fold lines, pending lines and closing messages are built in a separate step from MODELROWS.

**T-TF-27 Virtualisation and idle with folds**
- Verifies: TR1, TF-A6, P1.6-A10, N4.
- Pre: [C] fake timers, layout mock. A 5,000-event chat: 50 tasks, each a user message, a fold of 40 tool calls with 10 answered asks, a closing message and a divider.
- Rows: all folds closed; every fold open; the last fold open and scrolled to the middle of it.
- Expected: at most 60 rows mounted in each row (a closed fold counts as one display row; an open fold as its line plus its rows); the scroll height reflects the open folds; after settling, the IDLE check holds (no timer, no interval, no rAF loop). Opening and closing a fold leaves no timer.

**T-TF-28 Finished folds are memoised**
- Verifies: TR1.
- Pre: [C] with a render counter on the fold line and tool line components (a React Profiler `onRender`, or a test-only counter, decided at automation).
- Steps: a chat with two finished folds and a running third; push 20 events into the third.
- Expected: the first two folds' FL and their tool lines do not re-render; only the third fold's rows do.

**T-TF-29 Ctrl+J scrolls to the waiting card's display row**
- Verifies: TR2, P2.6 P7, TF-A4.
- Pre: [C] as T-P2.6-44, with each of `c2` and `c3`'s 100 history rows being finished tool calls (one closed fold of 100 lines above the card), and a variant where the fold is open.
- Expected: Ctrl+J opens `c2` with the card's row within the 600 px viewport (scrolled to its display index, not its MODELROWS index); the fold stays as it was (closed or open); then `c3` likewise.

**T-TF-30 The fold line is a button; live regions are unchanged**
- Verifies: TR3, U6.
- Pre: [C].
- Expected: FL is a `button` with `aria-expanded="false"` closed and `"true"` open, reachable by Tab; Enter and Space toggle it; Y, A, N with focus on FL do nothing to it (P2.6 P3 still applies to a waiting card). Opening and closing a fold leaves the polite and the assertive live region's text unchanged; a run starting and ending still changes the polite region as T-UI-U6-11.

## Must nots

**T-TF-31 Window only**
- Verifies: TN1.
- Pre: [RS].
- Expected: the PR changes no file under `crates/`, `app/src-tauri/`, `app/src/generated/` or `crates/agent/prompts/`; the relay allow-list is unchanged (no `PROTOCOL_VERSION` check, H10).

**T-TF-32 No auto-open on error**
- Verifies: TN3.
- Pre: [C].
- Steps: a closed fold receives an `error` result; then a `finish_task` `notRun`; then a user stop.
- Expected: the fold stays CLOSEDF throughout; FL gains `· 1 failed`; nothing scrolls or moves focus.

**T-TF-33 A waiting card or init offer is never hidden (sweep)**
- Verifies: TN2, P2.6 P1, P8.
- Pre: [CM] over every fixture in this document and the card slice's PA, PE, IO, PA-noAA at every seq.
- Expected: whenever a `permissionAsked` or `initGitOffered` has no later answer or cancel, its row is in DROWS outside every fold, after FL and the pending line of its fold.

## Acceptance

**T-TF-34 Paril's 7 Dec chat as a fixture**
- Verifies: TF-A1, TF1 to TF4, TC1.
- Pre: [C]. **CALC7**, a fixture committed under `app/src/tests/fixtures/` (name decided at automation), built once from `messages.jsonl` of chat `01a24e2f-de91-7316-a9c9-524b4a1922f6` (171 records; task 1 is seqs 1 to 127, task 2 is seqs 128 to 171) as the events the daemon would send (stored-only fields `provider`, `modelCopy` and `author` removed, P1.4 G1). Kept: every event type, `seq`, `messageId`, `callId`, `partIndex`, `name`, `outcome`, `finishReason`, `taskId`, `state`, `reason`, `askId`, `tool`, `reasons`, `answer`, `ruleId`, `taskFinished` and `taskBroughtBack` fields, every `path` argument, and every `display` except as below. Replaced: user message text by `USER-1` and `USER-2`; `write_file.content` by `CONTENT-<seq>`; `edit_file.oldString`/`newString` by `OLD-<seq>`/`NEW-<seq>`; `run_shell.command` by `CMD-<seq>` and its `description` by `DESC-<seq>`; in `permissionAsked` for `run_shell`, `summary` by the same `CMD-<seq>`, `description` by `DESC-<seq>` and `alwaysAllow` by `allow shell CMD-<seq>`; a `run_shell` display `ran <command> (exit N, T s)` by `ran CMD-<seq> (exit N, T s)` (exit code and time kept); the `finish_task` summary by `Task 1 summary placeholder with **bold**.`; FR answers `chat.toolResult` with `{ modelCopy: "OUT-<seq>" }`. `chat.list` gives `state: "stopped"`, `lastSeq: 171`, `pendingAsk: false`. [RS] guard: in CALC7, every value of those replaced keys matches its placeholder pattern, and no string value is longer than 200 characters.
- Facts the fixture holds (from the records): task 1 has 18 model messages and 26 tool calls: `list` × 3 (no `path`), `run_shell` × 4 (one `error`, exit 1), `write_file` × 13 (13 distinct paths), `edit_file` × 4 (one path, `src/calculator.js`), `read_file` × 1, `finish_task` × 1; 17 asks: the git init offer (answered yes) and 16 permission asks (one `allowOnce` with `alwaysAllow: null`, 15 `alwaysAllow` each with a `ruleId`, none undone); the model wrote no text. Task 2 has 13 tool calls (`read_file` × 2 on 2 paths, `write_file` × 1, `edit_file` × 9 on 5 paths, `run_shell` × 1, all ok) and 1 ask (`alwaysAllow` with a rule), then a quota stop (`error quotaExhausted`, `taskState stopped`).
- Steps: replay CALC7 through FR in one batch; then again one event per batch; open each fold.
- Expected, folds closed: DROWS = `user` USER-1; one fold, CLOSEDF, FL(`Read 1 file, Listed 1 folder, Wrote 13 files, Edited 1 file, Ran 4 commands · 1 failed · 15 rules added`) (the last segment); the closing message `Task 1 summary placeholder with **bold**.` (bold rendered); the task end as P2.6 T1a's folded line, `Finished · 14 files changed · No checks ran`; opened, it has commit `9d87e7a` and P2.8's brought-back line; `user` USER-2; one fold FL(`Read 2 files, Wrote 1 file, Edited 5 files, Ran 1 command · 1 rule added`); the quota stop row; no closing message for task 2; P2.6 T3's task actions under task 2 as today. Nothing else.
- Expected, task 1's fold open: 43 rows, the 26 tool lines (first `list . (0 entries)`, last `finished the task (14 files)`, the failed one `ran CMD-88 (exit 1, 3.8 s)`) and 17 answered ask lines (`You chose to initialise git`, one `Allowed once`, 15 `Always allowed: …` each with Undo), in exactly MODELROWS's order for those seqs. Task 2's fold open: 14 rows (13 tool lines, 1 `Always allowed: …`). Both replay modes give the same rows.

**T-TF-35 End to end: a live run with a card**
- Verifies: TF-A3, TF-A4, TF5, TF6, TC1.
- Pre: [E] git, GB. The stand-in daemon with a scripted transport: turn 1 `calls([read_file, write_file new.txt, run_shell "exit 0"])` in Ask mode (two cards), turn 2 `calls([run_shell "exit 0", finish_task "done"])`.
- Expected: as the read result arrives FL shows `Read 1 file` with `Writing a file…` below it and then the write's card below that; Y answers through real keyboard input; the card's folded line joins the fold; the counts grow to `Read 1 file, Wrote 1 file, Ran 2 commands`; the closing message `done` then the divider. Ctrl+J from another chat while a card waits brings it into view. A window reopened mid-run shows the same.

**T-TF-36 Look and feel**
- Verifies: TF2, TF3 (look), the Claude Code baseline.
- Pre: [M] + [V], screenshots through `scripts/tests/ui-shots.ps1` in light, dark and forced colours.
- Expected: the fold line reads as a quiet, collapsed group (caret, muted text), never as a card or an accent; an open fold's lines are visibly nested under it; the pending line and a waiting card below a closed fold are clearly outside it. Paril checks against Claude Code's collapsed tool groups.

---

## Tests to update

Each listed case either opens the fold first (OPEN) and then asserts as before, or asserts the fold line, whichever the case is about. Fold lines below assume the copy table.

| Case | Amended expectation |
| --- | --- |
| T-P1.6-02 | Exactly four display rows: user `hi`; model `Looking.`; one closed fold FL(`Read 1 file, Listed 1 folder`); model `It says hi.`. OPEN: INSIDE = the tool line `list . (3 entries)` then `read README.md (3 lines)`, both collapsed. The rest unchanged. |
| T-P1.6-03 | Step (a) adds: OPEN the fold first; OPEN sends no `chat.toolResult`. Steps (b) to (e) unchanged, inside the open fold. |
| T-P1.6-04 | Before seq 9 (no results): no fold (TF4); both lines show as today, c1 with its name and arguments, no `chat.toolResult` call. After seq 9: a closed fold FL(`Listed 1 folder`) with c2's pending line `Reading a file…` below it (the chat is running, TF5); OPEN: c1's line (not a second line) shows `list . (3 entries)`, and expanding fetches `seq: 9` once; c2 is not repeated inside. |
| T-P1.6-143 | SEQ is checked over display rows with every fold opened: after the replay the view holds exactly seqs 1 to 35 once, nothing from 36 to 40. |
| T-P1.6-144 | "the view shows A's events once each" is checked with every fold opened; a fold OPEN in A before switching to B is still open when A is reopened (TF2). |
| T-P2.6-01 | DROWS: user, fold FL(`Listed 1 folder`) closed, c2's pending line `Running a command…`, then the LIVE card right after it. c1's tool line is inside the fold and unchanged when opened; c2's line is not inside. The card is the only accented element (FL has no accent). |
| T-P2.6-02 | Through every batch the card row is outside the fold (TF6 uses the row's status) and never LIVE. End state, after OPEN: a, b: `Allowed once` inside, FL(`Listed 1 folder, Ran 1 command`); c: `Not answered (stopped)` inside, FL(`Listed 1 folder`) (c2's `notRun` counts nowhere). |
| T-P2.6-04 | (a) after catch-up: OPEN shows FOLDED `Denied`; FL(`Listed 1 folder, Ran 1 command · 1 failed`). (b) the LIVE card is outside the fold below c2's pending line. |
| T-P2.6-05 | Per row, after seq 9: the card is gone from below FL and, after OPEN, its P5 line is inside; c2's pending line stays below FL (no result yet); the `alwaysAllow r1` row's FL adds `· 1 rule added`. |
| T-P2.6-17 | Before the answer: unchanged (card outside). After `answered(a1, "alwaysAllow", "r1")`: OPEN shows the same rule string on the folded line; FL ends `· 1 rule added`; `null` row unchanged. |
| T-P2.6-28 | After events 9 to 12: OPEN shows FOLDED `Not answered (stopped)`; FL(`Listed 1 folder`); the stop line is a separate row after the fold. |
| T-P2.6-29 | Between the press and the event the pending choice shows on the card outside the fold; the event moves its `Allowed once` line inside (OPEN to assert). |
| T-P2.6-30 | The pending card stays outside the fold until the outcome; then FOLDED `Denied` or `Not answered (stopped)` inside (OPEN). |
| T-P2.6-32 | (a) FOLDED `Allowed once` inside (OPEN). (b) LIVE outside, below c2's pending line. |
| T-P2.6-33 | "The line sits where the card was, under c2's tool line" becomes: after OPEN, the line is inside the fold after c2's position in MODELROWS (Q3, no ruling: c2 has no result yet, so c2's own line is the pending line below FL). FL per row: `Listed 1 folder`, with `· 1 rule added` for the r1 row only. |
| T-P2.6-34 | Lines asserted after OPEN; FL has `· 1 rule added` in (c) and (d) only. |
| T-P2.6-35 | The six lines are asserted after opening every fold; FL counts one live rule (r1): `· 1 rule added` (r2 undone, the no-rule answer not counted). |
| T-P2.6-36 | Lines asserted after OPEN; the suffix applies to inner lines only, FL is unchanged by `rulesStatus`. |
| T-P2.6-37 | Undo is clicked inside the open fold; the request is the same; FL drops `· 1 rule added` as soon as the line reads `Rule removed` (the result or the event, whichever first, H2). |
| T-P2.6-38 | `Rule removed` inside (OPEN); FL drops the rules segment. |
| T-P2.6-39 | Lines inside (OPEN); for `unknownRule`, FL drops `· 1 rule added` (the line no longer offers Undo, H2); for the other errors it keeps it. |
| T-P2.6-44 | `c2` and `c3`'s 100 history rows are finished tool calls, so a long closed fold sits above each card; after Ctrl+J the card's display row is within the 600 px viewport (T-TF-29). |
| T-P2.6-46 | The init offer card is outside the fold while waiting; each fold line (`You chose to initialise git`, `Kept read-only`, `Not answered (stopped)`) is asserted inside after OPEN, live and replayed. |
| T-P2.6-51 | The earlier `Always allowed: npm test` line with Undo is inside a closed fold: OPEN it before clicking Undo; the LIVE card is outside. Nothing is sent during the outage, as before. |
| T-P2.6-80 | A refused edit's line is inside a fold FL(`Edited 1 file · 1 failed`); after OPEN it shows the daemon's `display`, equal to the header copy for `midOperation`. |
| T-UI-U6-08 | Two rows: a lone pending call (no result in its run): unfolded, the verb line as before; a pending call after an `ok` call in the same run: the verb line shows once, below FL, not inside the open fold. Raw names never show. |
| T-UI-U6-09 | Once the result arrives the call's line is inside the fold (FL counts it); OPEN shows the result's display as before; no pending line remains below FL. |

## Questions for the planner (answered 7 Dec unless marked)

| Q | Item | Answer | Cases |
| --- | --- | --- | --- |
| Q0 | TF3 "N rules added" in the fold line | **Open with Paril.** Cases test the spec as written and are marked [pending Paril]. | 06, 09 f, g, 13, 19, 34 and the "rules" amendments |
| Q1 | Answered ask after the run's last tool row | H1: inside its fold. | 04 |
| Q2 | Other row kinds | H1: TF1's list is every kind besides `tool` and `ask`. | 02 |
| Q3 | An answered card joins the fold while its call still runs | **No ruling**; tested as the spec says (the answered line joins the fold at the answer). | 19, T-P2.6-33 |
| Q4 | Rules count after Undo's result or `unknownRule` | H2: counts lines that still offer Undo, so it drops at `Rule removed` or `That rule was already removed.` | 06, 13 e, f, T-P2.6-37, 39 |
| Q5 | Text plus only `finish_task` | TC2 now says no closing message. | 25 c |
| Q6 | Path comparison | H3: exact, as given. | 11 d |
| Q7 | Later pending calls in an open fold | H4: shown inside as usual pending lines. | 15 |
| Q8 | Unfolded run becoming a fold | H5: becomes a closed fold at its first counted result. | 14 e |
| Q9 | Closing holds the clicked line | H6: yes. | 08 |
| Q10 | Divider before summary | H7: fine. | 22 a |
| Q11 | Fixture placeholders in displays and rules | H8: yes. | 34 |
