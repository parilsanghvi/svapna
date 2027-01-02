# Spec UI-2: stage 1 fixes that need the daemon

**Status:** approved by Paril on 23 Dec 2026. Base: `a678305`.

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

`PROTOCOL_VERSION` goes up once for the package, to the next number at merge; whichever of this and M4 merges second takes the number after. It has to go up even with no release in between: a daemon from before this ignores `ifUnused`, so it would delete a chat without the check (UC3), and the handshake compares only this number. If M3 PR3 is in first, `taskFinished`'s fields here go beside its `memories`. No new crate, store, knob or model call. Every new field is optional, so records written before it still load.

## Gate card (GC): #222

- **GC1 The chat waits.** `ChatInfo` and `chat.stateChanged` gain `pendingGateCardId?`, set while a gate card is pending (O3 E9).
  - It is held and rebuilt exactly as `pendingReviewId` is (O6 W1): start-up repair sets it for every chat from the records, before `chat.list` is served.
  - It is cleared whenever O3 E9 ends the card: an answer, a message sent or queued, the task's end by any road (Mark done, Close task, Discard), or a new gate run.
  - Each change of it sends `chat.stateChanged`, also when the chat stays idle, so no window keeps an old pill.
- **GC2 What follows** (reverses O9's reading of O3-Q12 for the pill; the "no notification" part stands). A chat with it, and not running, counts as waiting everywhere the app asks that: the sidebar shows "waiting on you", Ctrl+J counts it, and the open chat's live region says "waiting for your answer" instead of "Finished." No Windows notification is ever sent for it: the notification rule keys on ask and review ids only. Ctrl+J on that chat brings the card into view, as it does for a permission card, and moves no focus. Coming from another chat, it waits until the card is drawn (O9 V8). With several cards pending: a permission first, then the newest.
- **GC3 The failing check.** Under the card's title, svapna's own line names the failing check and how it ended, in O9 G11's words ("lint · failed (exit code 1) · 12 s"). It comes from the task's latest failed `gateFinished` before the card, which the app already gets; if the check isn't in its layers, only the name shows. For the completion judge it is O9 G10's item.
- **GC4 Its last output.** `gateFinished` gains `failedOutput?: { text, cut? }`, sent and stored in the chat's record but left out of `tasks.jsonl` (amends O3 D1, which kept output out of the gate's events).
  - It is taken after redaction, from the copy O3 F2 makes before its own 8,000 cut, never from the raw output. White space at the end is dropped, line breaks included; then the last 20 lines are kept, and of those the last 2,000 characters (whole characters, never bytes). `cut` is true when the 20 or the 2,000 dropped anything; GC-2 then stands above the text.
  - Absent for the judge, for a check that couldn't start, when nothing is left, and in older records.
  - It is no new exposure: the same redacted text is already in the chat's record as `finish_task`'s result (O3 F2). Repair still writes O3 R10's "output isn't shown" and never reads this field, so no model gets it.
- **GC5 Order on the card.** Title, GC3's line, O9 G7's line when there is no plan, then what svapna didn't write, then the buttons (O9 E2). What svapna didn't write is GC-1 with the output, or the judge's reasons under "The completion judge says:". Both keep their line breaks and are escaped (O9 E1, E3a), never drawn as Markdown or a link. The output is at most 10 lines high, or as many as the list has room for in a small window but never under 3, then scrolls, and opens at its end. All of it folds away with the card.
- **GC6 One "Mark done".** While the card is pending, the task actions below hide Mark done; Close task and Discard stay (Paril). `task.markDone` still works if sent (O3 M4).

## Task usage (US): #166

- **US1 Cause.** A failed or cut-off model call has no token counts, and today one such call turns the whole task's sum into "?" (A3 U2). Confirmed from local meter files.
- **US2 Sum what is known** (amends A3 U2; follows P1.2 S40's totals). `calls` counts every call. Input, cached and output each add up the counts that are known. `unknownCalls?`, left out when 0, is how many calls lack at least one of the three counts. An unknown count is still never written as 0: it is counted, not guessed. A sum with no known count at all stays `null`. A reader that treats a role's tokens as a cost reads `unknownCalls` with them.
- **US3 Shown** as "Agent: 11 calls · 138k in (57.5k cached) · 25.6k out · 1 call without counts". The last part shows whenever `unknownCalls` is there, on each role's line.
- **US4** Tasks finished before this keep their "?": their sum is already stored.

## A task's files (FL): #149

- **FL1 Field.** `taskFinished` gains `files?: [{ path, status }]`, at most 100 in O3 T3's order, and `filesMore?`, how many were left out. It is the commit's own list with its own statuses (P2.2 K4; a rename is one removed and one added file), so it always agrees with `filesChanged`. Every way of closing a task that commits fills it. Both are left out when there is nothing to say. `tasks.jsonl` already has the full list and gains nothing.
- **FL2 Shown.** On the divider, "7 files changed" becomes a toggle that opens the list: path, then what happened (O9 V-16's words). The list opens right under that line, and the check results, which have their own toggle, then stand on a line below. Closed by default. Paths are escaped. A path is text, not a link (O9 L2). With `filesMore`, the last line is FL-1.
- **FL3** A task with no changes, or from before this, shows the count alone, as today.
- **FL4** The full diff stays on the review card; the divider gets none (not asked for).

## Tool labels (TL): #100

- **TL1 The daemon words it** (TL-P1 (b), Paril, 23 Dec: one source of truth). `toolCall` gains `label?`: "Editing src/model.rs…", "Reading a.ts…", "Running pnpm test…", "Searching for useVirtualizer…". The daemon sets it on every call as it stores the event, so the live event and the stored one match, and the same part of the daemon words this line and the finished one (`toolResult.display`). The window shows it as it comes and builds no label of its own.
- **TL2 Rules.** Each tool has its verb and its argument in TL-1's table. A path shows relative to the workspace and is cut from the front, so the file name stays; a command or pattern is cut at the end.
  - In this order, in the daemon: line breaks and tabs become spaces, then the cut to 60 whole characters. The 60 count the argument alone, without the ellipses. The argument is taken as `display` takes it (same slashes, same cleaning); one of only white space counts as empty. One ellipsis at most at each end. The window escapes the label when it draws it, as it does `display`.
  - An argument that is missing, empty or not text gives today's words for that tool ("Editing a file…"), and a tool without a row in the table gives today's words for an unknown one; the daemon sends those too.
  - A call stored before this has no `label` and shows today's words from the window, which keeps them for those alone.
  - Once the result arrives, `display` replaces it, as today. It shows nothing new: the finished line and the opened call already show the same command.
- **TL3** `label` is for the window only. It is stored in the `toolCall` body, so what builds a model's history drops it. It is never part of what a model is sent, as `display` isn't.

## Times (TM): #146

- **TM1 Stored.** Each stored event, except `textDelta`, gets `storedAt` (RFC 3339, UTC), set by the store's own clock as it writes the line, to the second, so tests can pin it. The append hands it back, so the live event and the stored one always match. The store owns it as it owns `v` and `seq`: one in a body handed to it is dropped, and on reading it comes beside the body, not in it, so no reader passes it to a model by accident. `chat.event` and `chat.get` send it beside `seq`. An event from before this has none and shows no time.
- **TM2 Shown** (TM-P1 (a), Paril, 23 Dec). The time ("14:05", in the PC's own format) shows quietly on each message of the user and on each task divider; an answer or a tool line shows its time on hover, and when focus is on a control in it. The time is when the message was sent, the answer or call began, or the task ended. A row has the date above it when its day, by the PC's own calendar, differs from that of the row before it. A fold counts as one row with the time of its first row, and its date sits above the fold. Rows inside an open fold are compared only with each other, starting from the fold's day, so opening a fold moves no date outside it (UI-4 BC8). The date is written out and never as "Today", so it needs no timer. The full date and time is in the tooltip. A queued message's time is when it was delivered.
- **TM3** Times are for the user only. Nothing the model gets changes, so no request grows and no cached prefix moves.

## Unused chats (UC): #148

- **UC1 Unused** means: kind `chat`, no `userMessage` stored or queued, no run going, and nothing typed in its composer. A copy still being made doesn't count: `chat.delete` stops it, as today.
- **UC2 When** (UC-P1 (a), Paril, 23 Dec). When the user leaves it for another chat or a new one, and once at app start, after the first `chat.list`, for every chat in it with no `title` (the title is the first message, so no transcript is read, and `lastSeq` is never used, O9 C1) other than the one the window opens. New chat in the same folder, from an unused chat whose copy is ready or being made, stays on it instead of copying the folder again. The same folder is the same path as the daemon gives it, ignoring letter case and a last slash. The app sends the start-up deletes one after another and draws without waiting for them. A chat that is open in this window when its turn comes is skipped. If the connection drops, the rest are not sent after the reconnect.
- **UC3 How** (amends P2.6 X1's confirmation and N1's "switching chats send nothing", for `ifUnused` only). The app sends `chat.delete { chatId, ifUnused: true }`, and `chat.delete`'s answer gains `deleted`: true when this call removed the chat, with or without `ifUnused`. With `{ deleted: false }`, `cloneDeleted` is false and the other fields are absent.
  - The daemon checks for itself, holding the claim that keeps out a new message and a new subscriber for that chat. It answers `{ deleted: false }`, with nothing touched, when the chat holds a stored or queued message, a run is going, another connection has it open (only that window knows what is typed there), it isn't kind `chat`, its records or its queue can't be read, or it is gone. The connection that made a chat counts as having it open from `chat.create`'s answer until it subscribes, unsubscribes or drops.
  - So a message that reaches the daemon before the delete takes the claim always wins. One that comes after waits until the delete is over (issue 426): one that comes before the last look, which follows the copy's entry in `pending-delete.json`, keeps the chat and is answered as usual, unless it is a delete or its preview, an unsubscribe, a Stop or the window's own question for memory's notices; a later one is answered `unknownChat`. One sent while the copy is still being made has already started a run that waits (P2.2 W1).
- **UC4 A copy worth keeping keeps its chat.** With `ifUnused`, if P2.2 X2 would keep the private copy, or can't tell, nothing is deleted and the answer is `{ deleted: false }`. What an install committed or copied in isn't work (O2 E4, I12). With `ifUnused`, when there is a private copy and the checkout's folder is gone or refused, nothing is deleted: the copy may then be the last copy of the project on this PC. The daemon looks at the folder for this alone. X2's other stops about the checkout (its base commit is missing, too many commits, the scan runs out of time) can't arise for an unused chat, which has no task commit to look for: with the folder there, the chat goes when its copy has no changes against T6's start, and stays when that can't be told. It goes at the next `ifUnused` after the folder is back. The delete runs in P2.2 Y9's order: under the claim, the copy's path is recorded in `workspaces/pending-delete.json`, then the chat's record goes, then the folder. A crash before the record goes leaves the chat whole; one after it is finished by the start-up sweep. So no copy is left without its chat, and no listed chat has half a copy. The sweep removes from the file each entry it skips for a live chat (adds to P2.2 Y10), so none outlives a start. A delete that fails before the record goes, or whose copy P2.2 X2 keeps, removes any entry for that copy. A copy that is gone holds nothing: the chat then goes at the next `ifUnused`.
- **UC5 Kept while needed.** While a project has an onboarding chat or a draft waiting for review, and no settings yet, its unused chats stay, since the app returns to one of them. The daemon alone checks this: the app sends the delete and is answered `{ deleted: false }`. With settings or the draft form open, the chat stays open behind them; going from there to another chat counts as leaving it.
- **UC6** No question, no notice: there is nothing in it to lose. If the call fails, the chat simply stays. While the window's own `ifUnused` delete for a chat is unanswered, that chat's composer is disabled, as a control in flight is (O9 G5). If the chat is open when it goes, P2.6 X4 applies.
- **UC7 Typed text holds the chat** (amends P1.6 S5 and N5 for this case only). A window that leaves an unused chat with text in its composer stays subscribed to it, and subscribes again after a reconnect (P1.6 S9), until the text is gone or the chat has a message; then P1.6 S5 applies. A first message still being sent counts as such text, since it comes back if the send fails. Nothing streams, since an unused chat has no run. So UC3's "another connection has it open" also covers text typed in a window that isn't showing the chat. Accepted (Paril, 23 Dec): while a window has no connection, the daemon can't see it, so another window that leaves the chat or starts up can delete it, and text typed there but never sent is lost.

## Coding order

One stack, daemon first, as O9's packages did. It takes the cargo slot when V2.4 frees it, and the app half follows UI-1's third pull request and goes before or after UI-3's screens for `Tasks.tsx` and `Rows.tsx`, never beside them.

1. Protocol, store and daemon: every field above, `label` included, `ifUnused`, and the version bump.
2. App: GC, FL, US3, TL, TM2, UC.

## Must nots

- **N1** No check output reaches the window unredacted or unescaped, and none is drawn as anything but plain text.
- **N2** No chat with a stored or queued message is ever deleted by UC, whatever the app believes.
- **N3** No unknown count is shown or stored as 0.
- **N4** No notification for a gate card (Paril).
- **N5** Nothing here changes what a model is sent.

## Acceptance checks

- **A1** GC1: set, and cleared by each answer, a message, Mark done, Close task, Discard and a new gate run, each telling a second window; GC2's three places, and Ctrl+J from another chat; GC6 hides only Mark done; the same after a restart and for a card repair stored; two connections agree; no notification.
- **A2** GC4: 21 lines, one 5,000-character line, a secret in the last line, control and bidi characters, no output, a timeout, a check that couldn't start, a judge failure, an older record; `tasks.jsonl` holds no output, and R10's repaired result is unchanged; GC5's order with and without a plan.
- **A3** US2 with none, some and all calls unknown, and with one count missing, for each role; the stored bytes hold no invented 0.
- **A4** FL1 at 0, 1, 100 and 101 files, with a rename, a delete, a file the commit left out (P2.2 G6, G7) and a file another process holds open; the count and the list agree.
- **A5** TL2 for each tool, a missing argument, a 500-character command, an emoji at the cut, a line break, a bidi path, a tool without a row, a call stored before this; live and stored labels are the same; no request to a model holds one.
- **A6** TM1 on every event but `textDelta`; an old chat loads and shows no time; the request bytes sent to the model, and what any other reader hands to a model, are unchanged.
- **A7** UC: leave, app start (with a chat whose mode was changed and never used), leaving by way of settings, typed text, a queued message, a message racing the delete, a running install, a pending onboarding draft, work in the copy, a second window on the chat, a message sent while the copy is being made, New chat in the same folder.

## Proposed copy

| Id | Text |
|---|---|
| GC-1 | The end of its output: |
| GC-2 | Earlier output isn't shown. |
| US-1 | 1 call without counts / 2 calls without counts |
| FL-1 | and 20 more |
| TL-1 | `edit_file`, `path`: Editing … / `write_file`, `path`: Writing … / `read_file`, `path`: Reading … / `list`, `path`: Listing … / `search`, `pattern`: Searching for … / `run_shell`, `command`: Running … |

## Calls for Paril (answered 23 Dec 2026 with the recommended option)

- **TL-P1 Who names a running tool's target?** You asked for "Editing src/model.rs…" and, on 6 December, left it as a daemon label for V2. (a) The window builds it from the call's arguments, which it already gets: no Rust, no stored field. (b) The daemon sends a label: one place for the words, but it needs Rust and a new field on every call. Chosen: (b). The daemon already words and stores the finished line, so both lines' words live in one place.
- **TM-P1 Where do times show?** (a) On your messages and task dividers always, on answers and tool lines on hover, with a date line per day. (b) On hover everywhere. (c) On every message always. Recommended: (a).
- **UC-P1 When does an unused chat go?** (a) When you leave it, and at app start. (b) At app start only. Either way, a chat you typed in, or that another connected window has open or holds text in, is never removed. The cost of (a): glance at another chat, and the empty one is gone and has to be made again. Recommended: (a), since (b) lets them pile up within a day.
- **UI2-P1 The words.** The copy table above. Recommended: approve them, with any edits.

## Choices Fable settled, for Paril's veto

GC4's 20 lines and 2,000 characters; GC5's height; US2's sum of known counts; US4, old tasks keep "?"; UC3's check in the daemon; UC5's rule for a project being set up; FL1's cap of 100; FL4, no diff on the divider.

Added on 23 Dec 2026 from the test author's questions: UC7, typed text keeps the chat open to the daemon; the window that made a chat counts as having it open; UC3's sentence on a message against a delete; UC4's order turned round to P2.2 Y9's (record the path, then the chat's record, then the folder), the sweep drops the entries it skips, and a failed or kept delete removes its own; GC4's blank lines at the end; TM2's dates and folds; UC6's disabled composer during the window's own delete; TM2's delivered time for a queued message; `failedOutput`'s shape. UC5: only the daemon checks it, and after a set-up run that ended with no draft, a project's unused chats stay until it has settings.
