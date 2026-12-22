# Spec UI-2: stage 1 fixes that need the daemon

**Status:** planner draft, not yet approved by Paril. Base: `a678305`.

**Package:** batch 2 of 4 of the A+ plan's stages 1 and 2 ([plan](https://claude.ai/artifact/57YfnQH7fB4g2RKQGfC9QU)). **Issues:** #222, #166, #149, #100, #146, #148. **Decided design:** Paril's answers of 22 Dec 2026 on #222; his requests in the others. **Builds on:** [O3](o3-gate-runner.md), [O9](o9-app.md), [A3](a3-auto-flow.md), [P2.2](p2.2-workspace.md), [P2.5](p2.5-task-lifecycle.md), [UI-1](ui1-app-fixes.md).

## What this package delivers

- A chat whose checks keep failing says it waits for the user, names the check and shows the end of its output.
- A finished task lists its files, and its usage shows real numbers.
- A running tool line says what it works on. Messages show when they were sent.
- A new chat that was never used goes away by itself.

## Where it lives

| File | Change | V2.4 touches it too |
|---|---|---|
| `crates/protocol/src/chat.rs`, `gate.rs`, `auto.rs` | the fields below | M3 PR3 (`taskFinished.memories`) |
| `crates/store/src/chat.rs` | the time on a stored event (TM1) | no |
| `crates/agent/src/gate/`, `run/gate.rs`, `task.rs` | the output tail, the usage sum, the file list | M3 PR2 edits `task.rs`'s close |
| `crates/daemon/src/chats.rs`, `conn.rs` | the pending card, the unused-chat delete, sending TM1 | M4 (`conn.rs`), M3 PR1 and PR2 (`chats.rs`) |
| `app/src` | drawing them | M5, which starts later |

`PROTOCOL_VERSION` goes up once for the package, to the next number at merge; whichever of this and M4 merges second takes the number after. If M3 PR3 is in first, `taskFinished`'s fields here go beside its `memories`. No new crate, store, knob or model call. Every new field is optional, so records written before it still load.

## Gate card (GC): #222

- **GC1 The chat waits.** `ChatInfo` and `chat.stateChanged` gain `pendingGateCardId?`, set while a gate card is pending (O3 E9). It comes from the same rebuilt state as the card itself (O3 R5), so it survives a restart, and it is cleared in the same step that stores the answer. It is held where `pendingReviewId` is (O6 W1), so `chat.list` reads no transcript for it, and a card that repair stores at start sends `chat.stateChanged` like any other.
- **GC2 What follows** (reverses O9's reading of O3-Q12 for the pill; the "no notification" part stands). A chat with it, and not running, counts as waiting everywhere the app asks that: the sidebar shows "waiting on you", Ctrl+J counts it, and the open chat's live region says "waiting for your answer" instead of "Finished." No Windows notification is ever sent for it: the notification rule keys on ask and review ids only. Ctrl+J on that chat brings the card into view, as it does for a permission card, and moves no focus.
- **GC3 The failing check.** The card's second line names the failing check and how it ended, in O9 G11's words ("lint · failed (exit code 1) · 12 s"). It comes from the `gateFinished` before the card (`failed` and its layers), which the app already gets. For the completion judge it is O9 G10's item, with the reasons under "The completion judge says:".
- **GC4 Its last output.** `GateFailed` gains `output?`: the last 20 lines of the check's output, at most 2,000 characters, cut at the front with O3 F2's marker. It is taken after redaction, from the copy O3 F2 makes before its own 8,000 cut, never from the raw output (amends O3 D1, which kept output out of the gate's events). It is no new exposure: the same redacted text is already in the chat's record as `finish_task`'s result (O3 F2), so no model or memory reader gains anything. Absent for the judge, for a check that couldn't start or printed nothing, and for a run repair rebuilt (O3 R10).
- **GC5 Drawn as untrusted.** The output shows in a fixed-width block under GC-1, escaped (O9 E1), never as Markdown or a link, at most 10 lines high and then scrolling, opened at its end.
- **GC6 One "Mark done".** While the card is pending, the task actions below hide Mark done; Close task and Discard stay (Paril). `task.markDone` still works if sent (O3 M4).

## Task usage (US): #166

- **US1 Cause.** A failed or cut-off model call has no token counts, and today one such call turns the whole task's sum into "?" (A3 U2). Confirmed from local meter files.
- **US2 Sum what is known** (amends A3 U2; follows P1.2 S40's totals). Each role's usage adds up the calls whose counts are known, and gains `unknownCalls?`: how many had none. An unknown count is still never written as 0 (P1.2 S40): it is counted, not guessed. A role with no known count at all stays `null`. A reader that treats a role's tokens as a cost reads `unknownCalls` with them.
- **US3 Shown** as "Agent: 11 calls · 138k in (57.5k cached) · 25.6k out · 1 call without counts". The last part shows only when there is one.
- **US4** Tasks finished before this keep their "?": their sum is already stored.

## A task's files (FL): #149

- **FL1 Field.** `taskFinished` gains `files?: [{ path, status }]`, at most 100 in path order, and `filesMore?`, how many were left out. It is the commit's own list, the one `filesChanged` counts, held files included.
- **FL2 Shown.** On the divider, "7 files changed" becomes a toggle that opens the list: path, then what happened (O9 V-16's words). Closed by default. Paths are escaped. A path is text, not a link (O9 L2). With `filesMore`, the last line is FL-1.
- **FL3** A task with no changes, or from before this, shows the count alone, as today.
- **FL4** The full diff stays on the review card; the divider gets none (not asked for).

## Tool labels (TL): #100

- **TL1 In the app, not the daemon** (TL-P1, for Paril; changes #100's way, not its result). `toolCall` already carries its arguments, so the window can name the target itself: "Editing src/model.rs…", "Reading a.ts…", "Running pnpm test…", "Searching for useVirtualizer…". No protocol change.
- **TL2 Rules.** The target is the call's `path`, `command` or `pattern`. A path shows relative to the workspace as P2.6 P2 does and is cut from the front, so the file name stays. A command or pattern is cut at the end. Each is escaped, on one line, at most 60 characters. A missing or odd argument, or a tool the window doesn't know, gives today's verb alone. Once the result arrives, the daemon's `display` replaces it, as today.

## Times (TM): #146

- **TM1 Stored.** Each stored event, except `textDelta`, gets `storedAt` (RFC 3339, UTC), set by the store's own clock as it writes the line, to the second, so tests can pin it. A `storedAt` in a body handed to the store is dropped, as `v` and `seq` are. `chat.event` and `chat.get` send it beside `seq`. An event from before this has none and shows no time.
- **TM2 Shown** (TM-P1, for Paril). Recommended: the time ("14:05", in the PC's own format) shows quietly on each message of the user and on each task divider; an answer or a tool line shows its time on hover and on focus. A day's first message has the date above it. The full date and time is in the tooltip.
- **TM3** Times are for the user only. Nothing the model gets changes, so no request grows and no cached prefix moves. Any reader that hands records to a model (dreams, memory) leaves `storedAt` out.

## Unused chats (UC): #148

- **UC1 Unused** means: kind `chat`, no `userMessage` stored or queued, no run or install going, and nothing typed in its composer.
- **UC2 When** (UC-P1, for Paril). Recommended: when the user leaves it for another chat or a new one, and at app start, for every unused chat in the list other than the one the window opens. New chat in the same folder, from an unused chat, stays on it instead of copying the folder again.
- **UC3 How** (amends P2.6 X1's confirmation and N1's "switching chats send nothing", for `ifUnused` only). The app sends `chat.delete { chatId, ifUnused: true }`. The daemon checks UC1's stored parts itself, under the lock that a new message takes, and answers `{ deleted: false }` with nothing touched if the chat was used after all. So a message sent at the same moment always wins. It answers the same when any other connection is subscribed to the chat, since only that window knows what is typed there. A message sent while the copy is still being made has already started a run that waits (P2.2 W1), so that chat isn't unused.
- **UC4 A copy worth keeping keeps its chat.** With `ifUnused`, if P2.2 X2 would keep the private copy, nothing is deleted and the answer is `{ deleted: false }`. UC never leaves a copy without its chat.
- **UC5 Kept while needed.** A chat whose setup card started an onboarding run stays until that run's draft is accepted or skipped, since the app returns to it. Opening its settings, or the draft form, isn't leaving it.
- **UC6** No question, no notice: there is nothing in it to lose. If the call fails, the chat simply stays.

## Coding order

One stack, daemon first, as O9's packages did. It takes the cargo slot when V2.4 frees it, and the app half follows UI-1's third pull request and goes before or after UI-3's screens for `Tasks.tsx` and `Rows.tsx`, never beside them.

1. Protocol, store and daemon: every field above, `ifUnused`, and the version bump.
2. App: GC, FL, US3, TM2, UC.
3. TL alone, app only; it can go at any time after UI-1.

## Must nots

- **N1** No check output reaches the window unredacted or unescaped, and none is drawn as anything but plain text.
- **N2** No chat with a stored or queued message is ever deleted by UC, whatever the app believes.
- **N3** No unknown count is shown or stored as 0.
- **N4** No notification for a gate card (Paril).
- **N5** Nothing here changes what a model is sent.

## Acceptance checks

- **A1** GC1: set, cleared by each answer, by a message, by the task's end; the same after a restart and for a card repair stored; two connections agree; no notification.
- **A2** GC4: 21 lines, one 5,000-character line, a secret in the last line, control and bidi characters, no output, a timeout, a judge failure, a repaired run.
- **A3** US2 with none, some and all calls unknown, for each role; the stored bytes hold no invented 0.
- **A4** FL1 at 0, 1, 100 and 101 files, with a rename, a delete and a held file; the count and the list agree.
- **A5** TL2 for each tool, a missing argument, a 500-character command, a bidi path.
- **A6** TM1 on every event but `textDelta`; an old chat loads and shows no time; the request bytes sent to the model, and what any other reader hands to a model, are unchanged.
- **A7** UC: leave, app start, typed text, a queued message, a message racing the delete, a running install, a pending onboarding draft, work in the copy, a second window on the chat, a message sent while the copy is being made, New chat in the same folder.

## Proposed copy

| Id | Text |
|---|---|
| GC-1 | The end of its output: |
| US-1 | 1 call without counts / 2 calls without counts |
| FL-1 | and 20 more |
| TL-1 | Editing `<path>`… / Writing `<path>`… / Reading `<path>`… / Listing `<path>`… / Searching for `<pattern>`… / Running `<command>`… |

## Calls for Paril

- **TL-P1 Who names a running tool's target?** You asked for "Editing src/model.rs…" on 3 December, and on 6 December left it as a daemon label for V2. (a) The window builds it from the call's arguments, which it already gets: no Rust, no stored field. (b) The daemon sends a label: one place for the words, but every stored call grows, and older ones still need (a). Recommended: (a).
- **TM-P1 Where do times show?** (a) On your messages and task dividers always, on answers and tool lines on hover, with a date line per day. (b) On hover everywhere. (c) On every message always. Recommended: (a).
- **UC-P1 When does an unused chat go?** (a) When you leave it, and at app start. (b) At app start only. The cost of (a): glance at another chat, and the empty one is gone and has to be made again. Recommended: (a), since (b) lets them pile up within a day.

## Choices Fable settled, for Paril's veto

GC4's 20 lines and 2,000 characters; GC5's height; US2's sum of known counts; US4, old tasks keep "?"; UC3's check in the daemon; FL1's cap of 100; FL4, no diff on the divider.
