# UI-2, stage 1 fixes that need the daemon: test cases (written from the spec, before any code)

Test agent, 23 Dec 2026. Source: [ui2-stage1-daemon.md](ui2-stage1-daemon.md) as approved on 23 Dec, with the answers added in `28b2b69` and `00b09cc`, at main `6049eca`. Also read: the specs whose rules it cites, the protocol types, and existing tests and their helpers. No file under `crates/*/src` (but the protocol types) or `app/src` (but its tests) was opened. Selectors, seams and names the spec doesn't fix are placeholders. "(Qn)" points to an answer listed at the end. U2-90 to U2-96 came with those answers and stand in their groups, so no number changed. U2-97 came later the same day, with UC7's sentence on a first message still being sent.

## Conventions

- **[D]** a Rust test of the daemon, store or agent, over the pipe unless it says store. **[V]** vitest in jsdom: the real app on the fake relay (FR). **[B]** the browser, `ui-shots.mjs` on the preview page, on demand; both themes.
- **GW** is O3's world: a git repo, `gateRetries: 0`, one test check `lint`. **Card** means its task ran `finish_task`, `lint` failed and the gate card is pending. **W2** is a second connection that never subscribed; it learns only from notifications and its own `chat.list`.
- **ID** is `pendingGateCardId`. "ID gone" means the key is absent, not null, in the last `chat.stateChanged` W2 got, in `chat.list` and in `chat.get`.
- **HS** is UI-1's hostile string: a bidi control, a zero-width space, HTML and a link. **LS** is 200 characters with no space.
- **SENT(m)** is the requests FR saw for method m. Exact strings come from a table in the test file, typed from the spec's copy.
- A "character" is a Unicode scalar value. Path order is byte order.
- **Every [D] case that calls a model also ends with BODY:** no captured request, of any role, has a key `storedAt`, `label`, `failedOutput`, `unknownCalls` or `filesMore`, or holds a label or a `storedAt` value from the records. (A key inside a call's own arguments is the model's, and stays.)
- **Every [V] case also ends with:** no `gate.answer`, `permission.answer`, `review.answer` or `task.*` without the case's own press; `notify_waiting` never got a gate card's id; every string from the wire shows escaped; no known-command or storage change.

## GC: the gate card

### GC1: the chat waits

**U2-01 Set when the card is stored** [D]
- Rows: `gateRetries` 0; 1, first failure; 1, second failure; `showPlan` with a plan; `showPlan` whose plan call fails.
- Expect: ID equals the stored `gateCard`'s `cardId` in W2's `chat.stateChanged`, `chat.list` and `chat.get`, also once the state is `idle`. After a failure that goes back to the agent, and during the plan call, there is no ID.

**U2-02 What clears it** [D]
- From Card, once per row; ID gone, and W2 is told each time.

| Act | Also |
|---|---|
| `gate.answer` `tryAgain`; `markDone` | |
| `gate.answer` `keepWorking` | the chat stays idle, and W2 still gets a `chat.stateChanged`, though the state is the same |
| `chat.send`; `chat.queue` | `gateCardAnswered keepWorking` is stored before the message |
| `task.markDone`; `task.close`; `task.discard` | |

**U2-03 What doesn't** [D]
- From Card: `gate.answer` for an unknown card; `markDone` whose commit fails; `chat.send` with an empty span list; `chat.setMode`; `chat.cancel` on the idle chat; another connection subscribing and leaving; the daemon refusing with `workspaceBusy`.
- Expect: ID unchanged. Catches a clear done before the act succeeded.

**U2-04 The next card's id** [D]
- Do: Keep working, a message, a second failure; then Let it try again and a third failure.
- Expect: each new card gives its own id. In W2's notes, no older id comes back once it was cleared.

**U2-05 Rebuilt at start** [D]
- Setup: one home with a chat per row, then a daemon start. Read the first `chat.list`, with no subscribe before it.

| Records | ID |
|---|---|
| Card | the card's |
| Card, cut right after `gateCard`, before `taskState waiting` | the card's |
| cut after the failed `gateFinished`, so repair stores the card (O3 R7) | the repaired card's |
| answered in each of the three ways; task finished; task discarded | none |
| `taskFinished` with the answer in its mirror, `gateCardAnswered` missing (O3 R8) | none |
| Card, then a `gateStarted` of the same task with no answer | none |
| Card written by a V2.3 daemon, with no `failedOutput` and no `storedAt` | the card's |

- After it, U2-02's rows work the same on the rebuilt card.

**U2-06 Rebuilt equals live** [D]
- Do: 200 fixed-seed random acts from U2-02 and U2-03 over 3 chats, with a restart after every tenth.
- Expect: before and after each restart, ID in `chat.list` is the same, and equals what a plain reading of the records by O3 E9 gives.

**U2-07 Two at once** [D]
- Rows, 50 times each: two connections answer the same card differently; one answers as the other sends a message; a message is queued just as the failing run ends.
- Expect: one act wins. The last `chat.stateChanged` on every connection, `chat.list` and the records agree. When the queued message was delivered in place of the card (O3 E9), no connection ever saw an ID.

**U2-08 Beside a review card** [D]
- Setup: an earlier task's review card pending, then Card in the next task.
- Expect: `pendingReviewId` and ID are both there. Answering either leaves the other as it was.

### GC2: what follows

**U2-09 The pill and the count** [V]

| Chat not on screen | Pill |
|---|---|
| idle with ID, from `chat.list`; the same from a live `chat.stateChanged` | waiting on you |
| stopped with ID | waiting on you |
| running with ID | working |
| ID gone by a `chat.stateChanged` with the same state | none |
| a stale `chat.list` (lower `lastSeq`) that still has ID | none |

- With the sidebar hidden, SB-3 counts the first, second and third, not the fourth; on screen it isn't counted. Once UI-3 is in, a run that ends on a gate card leaves no finished dot.

**U2-10 What is announced** [V]
- Do: in the open chat push `gateFinished` failed, `gateCard`, `taskState waiting`, `chat.stateChanged` idle with ID. Then the same without a card.
- Expect: the polite region says "waiting for your answer" once and never "Finished."; without a card it says "Finished." as today. Opening a chat whose card is already pending says what it says today for a waiting permission.

**U2-11 Ctrl+J in the open chat** [V]
- Setup: the card scrolled out of view; focus in the composer with text, then on the page.
- Expect: the card comes into view; focus and text are unchanged; typing `a` or Enter afterwards answers nothing.

**U2-12 Ctrl+J from another chat** [V]
- Setup: a chat with 300 rows and a card near its end; its replay arrives in 5 parts, the card in the last.
- Expect: nothing scrolls to a wrong row before the card is drawn; then it is in view. Focus ends where it does for a waiting permission, on none of the card's buttons. When the card is answered elsewhere before it is drawn: no scroll, no error, and the next open chat isn't scrolled later.

**U2-13 Which card** [V]
- Rows: permission and gate; an older review and a gate; two gate cards, the first folded.
- Expect: the permission; the gate; the live gate.

**U2-14 Which chat** [V]
- Setup: A waits on a gate card, then B on a permission, then C on a review.
- Expect: Ctrl+J opens A; with A answered, B; then C.

**U2-15 No notification** (N4) [V]
- Setup: window not focused; chats in Ask, Accept edits, Auto and degraded Auto.
- Do: push an ID on each, live, twice; then a `pendingReviewId` in Auto on a chat that also has an ID.
- Expect: no `notify_waiting` for the first part; exactly one for the second, with the review's id.

### GC3: the failing check

**U2-16 Its line** [V]

| Latest failed `gateFinished` | Line under the title |
|---|---|
| `lint`, exit code 1, 12,000 ms | lint · failed (exit code 1) · 12 s |
| `e2e`, timed out, 600,000 ms | e2e · timed out · 10 min 0 s |
| `e2e`, couldn't start | its name and "couldn't start", with the duration as O9 G11 draws it |
| a passed check before the failed one in the layer | the failed one only |
| `failed.name` not in `layers`; `layers` empty | the name alone |
| completion, `notDone` | Judge: not done |
| name HS; name LS | escaped; wrapped inside the card |

**U2-17 Which run** [V]
- Setup: failed run 1 (`unit`), stopped run 2, failed run 3 (`lint`), cut-off run 4, then the card; then a second card after a failed run 5 (`e2e`). Live, and as one replay.
- Expect: the first card names `lint`, the second `e2e`.

### GC4: its last output

**U2-18 The cut** [D]

| Output, after cleaning (n = numbered lines) | `text` | `cut` (Q1) |
|---|---|---|
| 20 lines, with and without a last line break | all 20 | absent |
| 21 lines, with and without | lines 2 to 21 | true |
| 20 lines, then one empty line, or 25 lines that are empty or only spaces and tabs | all 20 | absent |
| 21 lines, then the same | lines 2 to 21 | true |
| 20 lines with an empty line in the middle | the last 20, the empty one counted | true |
| an error, then 25 empty lines; then 3,000 | the error | absent |
| 1,990 characters, then 50 empty lines | all 1,990 | absent |
| one line of 2,000 characters | all | absent |
| one line of 2,001; of 5,000 | its last 2,000 | true |
| 20 lines of 150 | the last 2,000, line breaks counted | true |
| 1,999 `a`, then an emoji, then `b` | from the second `a`: 2,000 characters, the emoji whole | true |
| 2,100 emoji of 4 bytes | the last 2,000 emoji (8,000 bytes) | true |
| 1 MB, where `finish_task`'s copy leaves out the middle | the true last 20 lines, with no "characters left out" marker | true |

- Expect: stored, sent live and in `chat.get`, all equal. The text ends in no line break and no blank line.

**U2-19 Cleaned and redacted first** (N1) [D]
- Setup: a key K of 40 characters from the daemon's environment.

| Output | Expect in `text` |
|---|---|
| K in the last line | `[redacted:…]`, no part of K |
| K over the 2,000 cut: 1,980 characters follow its middle | no run of 6 characters of K |
| K broken by a colour code | no part of K |
| K broken by a CR | as `finish_task`'s copy has it |
| colour codes, a title sequence, `10%\r50%\r100%` | text only; `100%`; no ESC |
| CR LF line ends | 20 lines, no CR |
| U+202E, U+200B, NUL, invalid UTF-8 | as `finish_task`'s copy has them |

- The first two rows catch a cut made before the redaction.

**U2-20 Against a plain model** [D]
- Do: 2,000 fixed-seed outputs (0 to 60 lines, then 0 to 40 blank ones, 0 to 3,000 characters, line breaks, emoji, redacted values across every edge).
- Expect: equal to the rule written the slow way over the redacted full copy; never over 20 lines or 2,000 characters; `cut` is true exactly when the 20 or the 2,000 dropped something, and the field absent exactly when nothing is left.

**U2-21 When it is absent** [D]
- Rows: the judge failed; a check that couldn't start; no output; only colour codes; only line breaks, spaces and tabs; a passed, stopped, cancelled or cut-off run; a run within which an earlier check printed and passed and the failing one printed nothing.
- Expect: the key is absent. A timed-out check that printed has it.

**U2-22 Where it is kept** [D]
- Setup: a check that prints a canary, fails, and later Mark done.
- Expect: the canary is in `messages.jsonl` in `gateFinished` and `finish_task`'s result only, and in `log.jsonl`'s `gateCheck` and `finish_task`'s `toolCall.fullResult` as today. `tasks.jsonl` (the mirror's `runs` included), `taskFinished.gate`, `meta.json` and the diagnostics log have none. `finish_task`'s result is byte for byte what O3 F1 gives.

**U2-23 Repair never reads it** (N5) [D]
- Do: cut after a failed `gateFinished` that has `failedOutput`, before the result; restart; then a message.
- Expect: the rebuilt result is O3 R10's text, "not shown", equal to the one from the same record without the field. No later request holds the canary. The next task's handoff note and the completion judge's next input don't either.

### GC5 and GC6: the card

**U2-24 Order** [V]

| Card | From top to bottom |
|---|---|
| output, cut | title; GC3's line; GC-1; GC-2; the output; buttons |
| output, not cut; `plan: "shown"` | the plan's message above the card; title; line; GC-1; output; buttons |
| output, `plan: "unavailable"` | title; line; G-5; GC-1; output; buttons |
| judge, with reasons | title; line; `The completion judge says:`; reasons; buttons; no GC-1 |
| no output, or an older record | title; line; buttons; no GC-1, no empty box |

- GC-2 follows `cut` alone: exactly 20 lines, or 2,000 characters, without it show none; one line with it shows GC-2.

**U2-25 Plain text** (N1) [V]
- Setup: output and judge reasons with HS, `**b**`, a fence, `# h`, a URL, `<img onerror>`, a tab and 3 lines.
- Expect: shown as typed, HS escaped, 3 lines kept; no link, heading, image or bold element; a click opens nothing. A line "Mark done anyway" in the output is no button.

**U2-26 Folded** [V]
- Expect: after an answer, a task end, a new run or a message, the card is O9 G6's one line; neither GC3's line, GC-1, the output nor the reasons are left. A replay of the whole story shows the same.

**U2-27 The output's box** [B]
- Rows: 20 short lines; 3 lines; one of 2,000 characters with no space.
- Expect: at most 10 lines high; it opens with its last line in view, and scrolls to the first; 3 lines give 3 lines' height. The long line wraps; nothing scrolls sideways. The box can be scrolled by key, and its focus ring shows whole.

**U2-28 The worst card** [B]
- Setup: check name LS, 20 lines of output with one of 2,000 characters, `plan: "unavailable"`; then judge reasons of 1,000 characters. At 720x480, at 720x480 with double text, at 1440x900.
- Expect: the three buttons can be brought wholly into view and pressed; Stop, Send and the composer stay in view; the page doesn't scroll sideways.

**U2-29 One "Mark done"** [V]

| State | Task actions below |
|---|---|
| Card | Close task, Discard |
| after Keep working; after a message's run ends with no card | Mark done, Close task, Discard |
| after Let it try again, while checks run | Mark done alone (O9 G2) |
| a permission or a review card pending, no gate card | as today |
| the card pending while disconnected | Close task, Discard, both disabled |

**U2-30 `task.markDone` still works** [D]
- Expect: sent with the card pending, it closes the task with no check run, and ID is gone.

## US: task usage

**U2-31 What is summed** (N3) [D]
- Setup: meter rows of one task; the counts are input / cached / output. `-` is unknown.

| Rows | calls | Sums | `unknownCalls` |
|---|---|---|---|
| none | 0 | 0 / 0 / 0, as today | absent |
| 10/0/2, 20/5/3 | 2 | 30 / 5 / 5 | absent |
| 10/0/2, -/-/- | 2 | 10 / 0 / 2 | 1 |
| -/-/-, -/-/- | 2 | null / null / null | 2 |
| 10/-/2, 20/5/3 | 2 | 30 / 5 / 5 | 1 |
| 10/-/2, 20/-/3 | 2 | 30 / null / 5 | 2 |
| -/4/-, 7/-/-, -/-/1 | 3 | 7 / 4 / 1 | 3 |
| 10/0/2 marked `tokensComplete: false` | 1 | 10 / 0 / 2 | absent (Q6) |
| a row with no `cachedInputTokens` key | as `-` in that place | | 1 |

- Run each row for the agent, for the judge and for the completion judge, with the other two filled, so a count put on the wrong role fails.

**U2-32 From real calls** [D]
- Setup: one task with a good call, a 503 that a retry clears, a call cut mid-stream, and a call that fails for good, then a message and `finish_task`.
- Expect: `taskFinished.usage.agent` is U2-31's rule over the meter file's rows for that task; no sum is null. Another task's and another chat's rows aren't counted.

**U2-33 Every end** [D]
- Expect: the same usage object on `finish_task`, Mark done, Mark done anyway, Close task and Discard. The stored bytes of the event and, where it holds usage, of the mirror have no `"unknownCalls":0`, and no 0 for a sum with no known count.

**U2-34 What shows** [V]

| Usage | Line |
|---|---|
| 11 calls, 138,000 / 57,500 / 25,600, 1 unknown | Agent: 11 calls · 138k in (57.5k cached) · 25.6k out · 1 call without counts |
| 2 unknown | … · 2 calls without counts |
| 2 calls, all null, 2 unknown | Agent: 2 calls · ? in (? cached) · ? out · 2 calls without counts |
| cached null alone | `?` in that place only |
| no `unknownCalls` | as today, with no last part |
| the judge's and completion judge's `unknownCalls` | the same last part on their own lines (Q6) |

**U2-35 Older tasks** (US4) [D] [V]
- Setup: a `taskFinished` from before, with null sums beside a meter file that has the counts.
- Expect: `chat.get` gives the stored nulls, not a new sum; the window shows `?` and no "without counts".

## FL: a task's files

**U2-36 The count and the list** [D]

| Changed paths | `files` | `filesMore` | `filesChanged` |
|---|---|---|---|
| 0 | absent | absent | 0 |
| 1 | 1 | absent | 1 |
| 100 | 100 | absent | 100 |
| 101 | the first 100 in path order | 1 | 101 |
| 1,200 | the first 100 | 1,100 | 1,200 |

- Always: `files` and `filesMore` add up to `filesChanged`, and `files` begins the list `tasks.jsonl` has.

**U2-37 What it lists** [D]
- Setup: one task adds, edits and deletes files, renames one unchanged, turns a file into a link where the disk allows, makes a no-op edit, and leaves out a copied ignored file that stopped being ignored, a nested repository and a junction (Q7). Names include `B`, `a`, `é`, a space, a quote and U+202E.
- Expect: `git diff --name-status --no-renames` of the commit gives the same paths and statuses: the rename is one `deleted` and one `added`; the no-op and what the commit left out are absent and not counted. Names are exact, not git's quoted form. Order is by bytes.
- A changed file another process holds open (Q7): with reading shared, it is listed as any other. With nothing shared, the commit, the count and the list still agree, or the commit fails and the task stays open with no `taskFinished` (P2.5 C5); once it is let go, the next close lists it. No `files` list, stored or sent, ever names something no commit holds.

**U2-38 Every way of closing** [D]
- Rows: `finish_task` with no checks; after a passed gate whose checks changed a file; Mark done; Mark done during a gate; Mark done anyway; Close task; the close in Auto. Then a read-only chat, and a task whose commit nets to nothing.
- Expect: the first seven have `files`, the check's own change included; the last two don't.

**U2-39 A crash after the commit point** [D]
- Do: stop right after `taskFinished` is stored; restart.
- Expect: the event keeps its `files`; `tasks.jsonl`'s repaired `finished` record has the full list, for 101 files too. `finished` records have the same keys as before, with no `filesMore`.

**U2-40 The toggle** [V]
- Setup: `taskFinished` with 7 files, one of each status and one unknown.
- Expect: the divider's words are as before; "7 files changed" is a button, closed. Enter, Space and a click open the list: each path, then `added`, `changed`, `deleted`, `type changed`, and `changed` for the unknown. A second press closes it. `filesMore: 20` ends the list with "and 20 more"; 1 gives "and 1 more". 1 file: "1 file changed" is the button. Nothing is sent.

**U2-41 A path is text** (N1) [V]
- Setup: paths HS, LS, `http://x/a.md`, `[a](http://x)`.
- Expect: escaped; no link, no button, nothing opens.

**U2-42 No toggle** (FL3) [V]
- Rows: `filesChanged: 0`; an older record with 3 files and no `files`; "Changes discarded (4 files)".
- Expect: today's text, no button. With `filesChanged: 0` the task is P2.6 T1a's folded line: opened, it has "0 files changed", no button for it and no empty list.

**U2-43 Beside the rest of the divider** [V]
- Setup: a divider with a check strip, usage and judge reasons, all opened with the files, and a review card for the same task.
- Expect: the judge's reasons are still last, below the file list (O9 E2). The divider offers no diff; the review card is unchanged.

**U2-44 100 files** [B]
- Setup: 100 paths, some LS, and `filesMore`; 720x480, also with double text, and 1440x900.
- Expect: no sideways scroll; each status is in view beside or below its path; opening the list keeps the pressed line where it was.

## TL: tool labels

**U2-45 Each tool** [D]

| Call | `label` |
|---|---|
| `edit_file` `src/model.rs` | Editing src/model.rs… |
| `write_file` `a.ts`; `read_file` `a.ts` | Writing a.ts…; Reading a.ts… |
| `list` `src` | Listing src… |
| `search` pattern `useVirtualizer`, path `src` | Searching for useVirtualizer… |
| `run_shell` `pnpm test`, with a description | Running pnpm test… |

- Expect: only the row's own argument shows, never `content`, `newString`, `description` or `search`'s path.

**U2-46 The cut** [D]

| Argument | Shown (Q8) |
|---|---|
| command of 60 characters | whole, one ellipsis |
| command of 61; of 500 | its first 60, one ellipsis |
| command: 59 `a`, an emoji, more | 59 `a` and the whole emoji |
| command ending in `…` | one ellipsis, not two |
| path of 60 | whole, none in front |
| path of 61 and of 300, ending `/model.rs` | an ellipsis, its last 60 characters, an ellipsis |
| file name of 100 characters | an ellipsis, the name's last 60 |
| pattern of 500 | its first 60 |
| `a\r\n\tb` | `a`, spaces, `b`; no line break or tab |
| 58 `a`, a line break, `bcd` | 58 `a`, a space, `b`: replaced first, then cut |

**U2-47 Paths** [D]
- Rows: relative, with or without a leading `./`; absolute inside the workspace, with either slash and another drive-letter case; absolute outside it; `..\x`; absolute with `..` in it; a folder whose name only starts like the workspace's (`C:\w2\a` beside `C:\w`).
- Expect: the first two show the relative path, the others the path as given. Slashes are those `display` uses for the same call, and `list` of `.` names what `display` names (Q8). The `C:\w2` row catches a match on the bare prefix. In a read-only chat the picked folder is the workspace.

**U2-48 Nothing to name** [D]
- Rows, for each tool: argument missing; empty; only spaces and tabs; a number, a list, null; no arguments. Then `finish_task`, `propose_project_config`, a memory tool, and a made-up name such as `HS`.
- Expect: `label` is there and is today's words for that tool ("Editing a file…", "Reading a file…", "Listing a folder…", "Running a command…"), and today's words for an unknown tool; the made-up name isn't in it. The app's own words for calls without a label are the same strings, compared in one table by both tests.

**U2-49 Hostile arguments** [D] [V]
- [D] A path and a command with U+202E, U+200B, NUL and HTML: the label's argument is what `display` shows of the same argument. In a command, control and bidi characters are spaces (P2.3 R1), and one of nothing else gives today's words.
- [V] The line shows them escaped, with no link.

**U2-50 Live equals stored** [D]
- Expect: over a run with every tool and a denied, a failed and a never-run call, each `toolCall`'s `label` is the same in the live event, `messages.jsonl`, `chat.get` and a replay after a restart in another folder state.

**U2-51 The window** [V]

| State | Tool line |
|---|---|
| no result yet, label sent | the label, exactly; also below a fold's line, once |
| the label disagrees with the arguments | the label |
| no `label` (older) | today's words, naming no file |
| result arrived: ok, error, not run | `display`, never the label |
| result before the call is drawn (replay) | `display` only |

- With a permission card for the call, the card is as today.

**U2-52 Not for a model** (TL3, N5) [D]
- Do: a task with edits and a command; a retry; a restart and a resume; an Auto chat with the action judge; the completion judge; a second task with its handoff.
- Expect: BODY over every request. Three identical calls in a row still stop the run (P1.4 K2).
- The history built from stored calls is the same with `label` in their bodies and without, live, after a restart and in a handoff. A call whose own arguments hold a key `label` keeps that one: catches a drop by name at any depth.

## TM: times

**U2-53 Every stored event** [D]
- Setup: the store's clock pinned and moved one minute before each act. A scripted chat that stores as many event kinds as the harness can, start-up repair included.
- Expect: each `messages.jsonl` line except `textDelta` has `storedAt` of the form `2026-12-23T14:05:09Z`, the pinned time, no fraction. No `textDelta` has one. `v` is still 1 and `seq` has no gap.

**U2-54 The store owns it** [D], store
- Rows: a body with `storedAt` as a date, a number, null; a `textDelta` body with one; a body whose nested arguments hold a key `storedAt`; the quiet append; several records in one write.
- Expect: the caller's top-level one is dropped, the nested one is kept as it is; every record of one write has its time. The append hands back exactly the time in the line; on reading, it comes beside the body and isn't a key in it.

**U2-55 The clock** [D], store
- Rows: 14:05:09.999; a clock that goes back an hour between two appends; the last second of a year.
- Expect: `…:09Z`; the second line has the earlier time and the higher `seq`, and both load; the right year.

**U2-56 On the wire** [D]
- Expect: `chat.event` and `chat.get` have `storedAt` beside `seq`, never inside `event`; equal live, on replay after a reconnect, and on a second connection. For `textDelta` and older events the key is absent. An event stored while a second passes has one value everywhere.

**U2-57 An old chat goes on** [D]
- Setup: a chat written before this; then a message, a torn last line, and a restart.
- Expect: it loads; its old lines are byte for byte unchanged; new ones have times; a torn line that holds half a `storedAt` is cut as P1.2 R3 says. `title` and `lastActivityAt` are as before.

**U2-58 Only there** [D]
- Expect: `tasks.jsonl`, `log.jsonl` and `meta.json` records gain no `storedAt`.

**U2-59 The request doesn't move** (TM3, N5) [D]
- Do: record at `6049eca`, before any code, the bodies of a scripted run with ids evened out: tools, a failed gate, a retry, a restart, a second task, an onboarding run, both judges, the token count. Run it at the tip with the clock pinned to 2026, then to 2031.
- Expect: byte for byte the same three times. Since prompt version 8 (24 Dec, `a5-judge-eval.md` D24) the agent's system text differs from the recording in exactly three class lines; the test puts version 7's lines back in each request before it hashes and compares it, so everything else is still byte for byte the recording.

**U2-60 Where times show** [V]
- Setup: the PC's zone Asia/Kolkata, 24-hour format; a stored time of `2026-12-23T08:35:00Z`.

| Row | Time |
|---|---|
| the user's message; a task divider; "Changes discarded" | 14:05, always there |
| an answer; a tool line | there, for hover and focus: the time the answer or call began, not its end |
| any row from before this | none, and no gap or "Invalid Date" |
| `storedAt` `"soon"`, `""`, `9` | none |

- The tooltip has the full date and time. In a 12-hour locale the short form follows it.

**U2-61 Hover and focus** [B]
- Expect: an answer's and a tool line's time are invisible at rest; hovering the row shows it, and so does focus by key on the tool line or on the answer's Copy. No text or control moves by a pixel. Times are muted and meet 4.5:1. At 720x480 with double text no time covers a word or a button.

**U2-62 The date above a day** [V]

| Rows, local time | Dates |
|---|---|
| 22 Dec 23:59, 23 Dec 00:00 | above both; the second though UTC says the same day |
| 3 rows on one day | above the first only |
| two old rows, then a new one | above the new one |
| all old | none |
| 23 Dec, then 22 Dec (the clock went back), then 23 Dec | above all three (Q9) |
| the day changes in the middle of an answer | above the next row that begins that day |
| a fold wholly on a new day | above the fold; none on the row after it that day |
| a closed fold from 22 Dec 23:58 to 23 Dec 00:05, then a row of 23 Dec | 22 Dec stands above the fold if the row before it is older; 23 Dec above the row after |
| the same, opened | as when closed, and 23 Dec also above the first row of that day inside |
| that fold, then a row of 22 Dec (the clock went back) | none above that row: the fold's day is 22 Dec |
| a fold whose first row has no time (older) and whose next has one | none above the fold; inside, above the row with a time |

- Opening and closing a fold changes no date outside it, and gives the same dates every time.
- The date is written out, with its year in the tooltip at least, and never "Today" or "Yesterday". It isn't a heading and isn't in the row a card or tool line answers to.

**U2-63 Another zone, and no timer** [V]
- Expect: the same records in America/Los_Angeles put the date elsewhere. The timer count equals the count without times. Passing midnight with the window open changes nothing until a row arrives, which then gets the new date.

**U2-64 Long chats** [V]
- Expect: with 5,000 events P1.6-A10's row limit holds; scrolling up and back, or switching chats, gives the same dates. A date line doesn't break a fold into two or hide a waiting card.

**U2-95 A queued message** (Q14) [D] [V]
- [D] Clock pinned. Queue two messages at 14:00 during a run; they are delivered at a boundary at 14:10. In a second chat, stop the daemon at 14:01, start it at 14:20 and deliver.
- Expect: each `userMessage` has the time it was delivered, live and stored. `queue.json` gains no time.
- [V] While it waits, a queued message shows no time; once delivered it shows 14:10.

## UC: unused chats

### The daemon

**U2-65 What may go** [D]
- Do: `chat.delete { chatId, ifUnused: true }` on a new chat, per row.

| Chat | `deleted` |
|---|---|
| its copy ready; read-only folder; its copy failed | true |
| its copy being made | true, and the copy stops |
| an install running in it | true; no process of it is left |
| only a `modeChanged` record, so `lastSeq` 1 | true |
| the project's default mode stored it | true |
| this same connection is subscribed | true |
| another connection was subscribed and left, or dropped | true |

- After true: the answer comes with `chat.deleted` on every connection; no entry is left in `pending-delete.json`; `chat.list`, `chats/<id>/messages.jsonl` and the folder under `svwt` are gone; the user's repo is byte for byte the same.
- In every row the chat's whole folder is gone, with no `deleted.json` in it, also when a `modeChanged` record was there (UC3).

**U2-66 What stays** (N2) [D]
- Rows: one `userMessage`; the same with its run stopped at once; a first message of only bidi characters, so no title; the only message queued; a message sent as the copy was being made; a permission waiting; another connection subscribed; kind `onboarding`, preparing, running and ended; unknown id; already deleted.
- Rows that can't be read (Q3): `meta.json` damaged; a broken line in the middle of `messages.jsonl`; `queue.json` that isn't JSON, has `v: 2`, or is held by another program.
- Expect: exactly `{ deleted: false, cloneDeleted: false }` (Q2), an answer and not an error, no `chat.deleted`. "Nothing touched": the chat's folder and the copy are byte for byte the same, a copy being made goes on to `ready`, no `chat.workspace` is sent, no damaged file is repaired or moved, and `pending-delete.json` is as it was.
- A malformed id is still a plain -32602.

**U2-67 A message against the delete** (N2) [D]
- Rows, 200 times each: on one connection, `chat.send` then the delete without waiting; the two on two connections at once; `chat.queue` in place of send; the same while the copy is being made; held by a seam at each step of the delete.
- Expect: never both a send that succeeded and `deleted: true`. Sent first on the same connection, the message always wins. Held before the chat's record goes, it wins too: the delete answers `deleted: false` (UC3 as amended by issue 426; T-426-10). A send that lost gets `unknownChat`, and no folder, run or meter row of a dead chat is left (Q4).

**U2-68 Another window against the delete** [D]
- As U2-67 with `chat.subscribe`, `chat.setMode` and a second `ifUnused` delete.
- Expect: a subscribe that succeeded means the chat is there and stays; one that lost gets `unknownChat`. Of two deletes one says true. While the record is there, a subscribe and a mode change keep the chat (T-426-10), a second delete doesn't (T-426-11); after it none brings the chat back.

**U2-90 Who has it open** (UC3) [D]
- Do: W1 makes a chat; W2 sends the `ifUnused` delete.

| W1 | `deleted` |
|---|---|
| has `chat.create`'s answer and no more; the same with its copy still being made | false |
| is subscribed, and has since subscribed to another chat too (a window that holds typed text, UC7) | false |
| made two chats and subscribed to the second | false for both |
| unsubscribed, having subscribed before or not | true |
| dropped, or the daemon restarted, and W1 came back without subscribing | true |
| sends the delete itself, before it subscribes | true |

- 100 times: W2 sends the delete the moment the new chat shows in `chat.list`, as W1's create is being answered. Once W1 has its answer, the chat is there and W1's subscribe works.

**U2-69 A copy worth keeping** (UC4) [D]

| The copy | `deleted` |
|---|---|
| an install committed changes; ignored files were copied in; both | true |
| a new file; an edited file; a deleted tracked file | false |
| an ignored file made by hand | as P2.2 X2 has it: true |
| a copied ignored file edited by hand | true |
| its folder is gone | true (Q5) |
| the checkout's folder is gone, or can't be opened | false, and nothing is touched, neither the chat nor its copy |
| the checkout's folder is there, but git can't open its `.git` (HEAD emptied or removed) | false, and nothing is touched |
| the folder is back, or its `.git` repaired, and the delete is sent again | true |
| its base commit is missing from the checkout; the copy has no changes | true: no task commit is looked for |
| the same, with a new or edited file in the copy | false |
| a changed file held open by another program | false |
| the workspace is damaged; its recorded path is the user's checkout, or a link | false, and nothing there is touched |

- After each false, the chat still opens, lists and takes a message.
- The same chat with its folder gone, deleted from the menu (no `ifUnused`), goes as today.

**U2-70 The order of a delete** (UC4) [D]
- Do: stop the daemon at each point below, look at `workspaces/pending-delete.json`, and start it again. For an `ifUnused` delete, and for a plain one of a chat with a message whose work was brought back.

| Stopped | In the file | After the start |
|---|---|---|
| after the check | no entry | the chat listed, its copy byte for byte whole |
| entry written, record untouched | the copy's path | the same, and the entry gone |
| while the record goes | the copy's path | listed and whole, or gone with its copy |
| record gone, folder untouched; in the middle of the folder | the copy's path | the chat, folder and entry gone |
| after the folder | not pinned | the same |

- Expect: never a listed chat with half a copy, and never a folder under `svwt` with no chat and no entry. After the first two rows, the same delete sent again answers true; in another run the chat opens and takes a message.
- A delete that is refused, or whose copy P2.2 X2 keeps, writes no entry.
- A crash just before the last file of the record leaves a folder with only `workspace.json`, which no list shows; that is accepted.
- One of the chat's files taken by a program after the check: at the next start the chat is listed with its copy whole, or both are gone.
- An unchanged file held open for 30 s: true after about 2 s, and the folder goes at the next start (P2.2 X3).

**U2-96 An old entry takes no work** (UC4, P2.2 X2, Y10) [D]
- Do: stop the daemon right after the entry is written; start it. Send a message, let the task commit, leave an edit too, and delete the chat by hand: X2 keeps the folder. Start twice more. Run it with the first delete `ifUnused`, then plain.
- Expect: the kept folder is byte for byte whole after each start, and the file names it at no time after the first start. Catches a sweep that skips the entry and leaves it.
- The same with the entry in another spelling (forward slashes, another letter case, a `\\?\` prefix). Entries of other, deleted chats in the file are still worked off.
- The same with no crash (Q5): the record can't be removed because a program holds it, so the delete fails and the chat stays; then the message, the delete by hand, and the start.

**U2-71 While a project is set up** (UC5) [D]

| The unused chat's project | `deleted` |
|---|---|
| no settings; an onboarding chat preparing, running, or ended with a draft | false |
| no settings; an onboarding chat that ended with no draft | false (Q10) |
| no settings and no onboarding chat | true |
| settings saved by Accept or Skip, onboarding chat still listed | true |
| the onboarding chat deleted, no settings | true |
| another project is being set up | true |

- A set-up started at the same moment as the delete, 50 times: never `deleted: true` after `onboarding.start` had succeeded.

**U2-72 Plain delete is as before** [D]
- Expect: without `ifUnused`, or with `false`: `chatBusy`, `unknownChat`, the kept copy's path and reason, and a chat with a message deleted, all as P2.2 X1 has it. `deleted` is true whenever the call removed the chat, a kept copy included, and the other fields are unchanged (Q2).
- A chat with only a `modeChanged` record, deleted without `ifUnused` or with `false`: its `deleted.json` stays, with its project and the `shape` `{ messages: 1, spans: 1, tasks: [] }` (V2.5 D10a CD4).

**U2-73 Many at once** [D]
- Do: 50 deletes sent together while another chat's answer streams.
- Expect: all go; the other run's events have no gap, and `chat.create` works meanwhile.

### The app

**U2-74 Leaving** [V]
- Setup: c1 open, kind `chat`, no message, nothing typed.

| Do | SENT(`chat.delete`) |
|---|---|
| open c2 by a click, by key, by Ctrl+J, by SB-3 | one, `{ chatId: "c1", ifUnused: true }` |
| New chat with another folder | one, once the new chat is open |
| New chat, picker cancelled; `chat.create` refused | none; c1 stays open |
| Set up on the setup card | none removed: the chat is there to return to |
| open settings, Back | none |
| open settings or the draft form, then c2 | one |
| settings of another project, then c2 | one |
| close the window; reconnect; c1 deleted elsewhere | none |
| leave while disconnected | none, also not after the reconnect |

- The new view doesn't wait for the answer: with it held back, c2 opens and takes text.

**U2-75 Not unused** [V]
- c1 has, in turn: a `userMessage`; a title; a run going; a queued message; a send in flight; one typed letter; one space; a pasted chip; text typed, then settings, then c2; a failed send whose text came back; kind `onboarding`; history still loading.
- Expect: leaving it sends no `chat.delete`, and the typed text is there on return. Text typed and cleared again counts as unused. Catches a test on `lastSeq` or on the title alone.

**U2-76 At app start** [V]
- Setup: the first `chat.list` has: no title and `lastSeq` 0; no title and `lastSeq` 1; a title and `lastSeq` 0; no title, kind `onboarding`; no title and running; the untitled one the window opens.
- Expect: one `ifUnused` delete each for the first two only. No `chat.subscribe` or `chat.get` is sent to find out. A second `chat.list`, a reconnect and a daemon restart send none. When the first `chat.list` fails, the first one that succeeds counts.

**U2-94 One after another** (UC2) [V]
- Setup: five unused chats in the first `chat.list`; the deletes' answers are held.
- Expect: with one delete sent and none answered, the sidebar and the start screen are drawn, and another chat opens and takes text. The second goes only after the first's answer, and so on; `deleted: false` and an error let the next one go too.
- Before their turns, one chat is opened and typed in, one is only opened, and one gets a title by `chat.stateChanged`: none of them is sent. Leaving the one only opened later sends its one delete. No chat is sent twice.
- The connection drops after the second is sent: the other three are not sent, during the drop or after the reconnect.

**U2-77 Set-up in progress** (UC5) [V]
- Setup: alpha has no settings, an onboarding chat with a waiting draft, and unused c1 and c4; beta has settings and an unused c3.
- Expect: at start and on leaving c1, the window's list keeps c1 and c4; c3 goes. From the draft form, Skip still returns to c1. After Accept, leaving c1 removes it.

**U2-78 New chat in the same folder** [V]

| From unused c1 | Expect |
|---|---|
| New chat in this folder: the header's +, the group's +, the row's menu, Ctrl+Shift+N; the picker with c1's folder; copy ready, and preparing | no `chat.create`, no delete; c1 stays open, its mode as it was |
| the same, copy failed or read-only | `chat.create`; then c1's delete |
| c1 has typed text, or a message | `chat.create`; c1 stays |
| another folder of the same repo | `chat.create`; then c1's delete |
| the same folder in another letter case, or with a last `\` | no `chat.create` (Q11) |
| c1 is unused but c2 is open | `chat.create` |

**U2-79 The answer** (UC6) [V]
- Rows: `deleted: true`; `deleted: false` with `cloneDeleted: false`; an error; no answer at all; the connection drops.
- Expect: the first takes the row away once; the others leave it. No dialog, notice, banner or announcement in any row, not "svapna will finish deleting it at its next start" (P2.6 X2) and not "This chat was deleted". Nothing is sent again by itself.

**U2-80 Going back at once** (UC6) [V]
- Do: from c1 to c2 and back to c1 with the delete unanswered; type, paste, drop a file's text, press Enter. The same for a chat opened while its start-up delete is out.
- Expect: c1's composer is disabled: nothing can be typed until the answer, and nothing is sent. c2's composer works.
- Then: `deleted: false`, an error, or a drop and a reconnect: c1's composer works and is empty. `chat.deleted` and true, in either order: P2.6 X4's view, no message taken, no later subscribe, and no error beside it when c1's own subscribe got `unknownChat` (Q12).

**U2-91 Typed text holds the chat** (UC7) [V]
- Setup: c1 unused, holding, in turn, a letter, a space, a pasted chip, and text that came back from a failed send.
- Do: go to c2; through settings to c2; to a new chat in another folder.
- Expect: no `chat.unsubscribe` and no `chat.delete` for c1. Back on c1, the text is there. Three chats can be held like this at once.
- A chat that isn't unused (a message, a run going, kind `onboarding`) is unsubscribed on leaving as today, typed text or not.

**U2-92 What ends the hold** (UC7) [V]

| While c1 is held | Then |
|---|---|
| another window changes its mode, twice | still subscribed; on return the new mode and each row once |
| `chat.workspace` says its copy is ready, or failed | still subscribed |
| another window's message arrives in it | one `chat.unsubscribe`, no delete; the text is there on return |
| back to c1, the text cleared, away again | one `chat.unsubscribe` and one `ifUnused` delete |
| back to c1, the text sent, away again | one `chat.unsubscribe`, no delete |
| `chat.deleted` for it | the row goes; no subscribe, also after a reconnect |

**U2-93 After a reconnect** (UC7) [V]
- Setup: c2 open; c1 and c3 held; c4 left with a message in it and text typed.
- Do: drop and reconnect, twice; then `chat.subscriptionEnded` for c1.
- Expect: each time one `chat.subscribe` for c2, c1 and c3, from its last `seq`, and none for c4; no delete. When the list after the reconnect shows c3 with a title, c3 ends up not subscribed. After `subscriptionEnded`, c1 subscribes again once (P1.6 S5).

**U2-97 Left while its first message is being sent** (UC7) [V]
- Setup: c1 unused; its first message is typed and sent, the answer held; then c2 is opened.
- Expect: until the answer, no `chat.unsubscribe` and no `chat.delete` for c1.

| Then | Expect |
|---|---|
| the send fails | c1 is still held: no unsubscribe, no delete. Back on c1, the text is there; text cleared, then away: one unsubscribe and one `ifUnused` delete |
| it works, the `userMessage` and the title before the answer, or after it | one unsubscribe, no delete. Back on c1, the composer is empty |
| the connection drops, the call failing before or after the window hears of it; the message was not stored | after the reconnect one `chat.subscribe` for c1; no unsubscribe, no delete, no second send; the text is there |
| the same, but the message was stored: the list after the reconnect shows a title | c1 ends up not subscribed; no delete, no second send |
| back on c1 before the answer, then it fails | the text is there; away again: still held |
| back on c1 before the answer, then it works | the composer is empty, no unsubscribe while c1 is open; away: one unsubscribe, no delete |

**U2-81 Delete chat by hand** [V]
- Expect: the menu's Delete still asks once and sends `{ chatId }` with no `ifUnused`, also for an unused chat, and shows P2.6 X2's notices.

## Versions and older records

**U2-82 One step** [D]
- Expect: `PROTOCOL_VERSION` is one above main's at the merge (main has 11 today), for the package as a whole: the app's pull request changes nothing in it. A window of the version before is refused by the handshake with its usual words.

**U2-83 Every new field is optional** [D]
- Do: read as today's types: each changed event, `ChatInfo`, `chat.stateChanged`, `chat.delete`'s params and answer, and `RoleUsage` without the new fields; then write them again.
- Expect: they load, and are written back with no new key, not even null. The generated TypeScript has each new field as optional, but `deleted` in `chat.delete`'s answer, which is always there, and matches the types.

**U2-84 A home from before** [D]
- Setup: a data folder written by `6049eca`, kept as a fixture: a pending gate card, a finished task with null usage, tool calls, an unused chat, a stopped run, a queued message.
- Expect: it starts with no warning; everything lists, opens, resumes and closes; no old line changes. Its next requests are the ones `6049eca` would send.

**U2-85 Mixed old and new** [V]
- Setup: one chat, old events then new ones, with a gate card, dividers and tool lines on each side.
- Expect: the old side is drawn as today, the new side with every addition, and nothing on the page reads "undefined", "null" or "NaN".

## Must nots over the whole package

**U2-86 No model sees any of it** (N5) [D]
- Do: U2-59's run again, with a canary in the check's output, a file path, a command and a chat title.
- Expect: BODY, for the agent, the plan call, the action judge's two stages, the completion judge, the onboarding run and the token counts. The canary output is in a request only through `finish_task`'s result.

**U2-87 Nothing new is asked of the window** [V]
- Do: replay a chat with a card, files, labels and times; switch chats; reconnect; another window's answers; Ctrl+J; every toggle of this package, by click, Enter and Space.
- Expect: SENT has only reads, subscribes and `ifUnused` deletes of unused chats. The relay's method list and the Tauri commands are the same as before.

**U2-88 The words** [V]
- Expect: GC-1, GC-2, US-1, FL-1 and TL-1 exactly as the copy table has them.

**U2-89 The additions together** [B]
- Setup: a chat with a date line, a message, tool lines, an open file list, usage with an unknown call, and a pending card with output. 720x480 and 2560x1440, normal and double text, light, dark and forced colours.
- Expect: no sideways scroll, no page or console error; the card's buttons, the file toggle and Send can be reached by Tab, in order, each with its whole focus ring.

## Coverage

| Rule | Cases | Rule | Cases |
|---|---|---|---|
| GC1 | 01 to 08 | TL1 | 45, 50, 51 |
| GC2 | 09 to 15 | TL2 | 45 to 49, 51 |
| GC3 | 16, 17 | TL3 | 52, 86 |
| GC4 | 18 to 23 | TM1 | 53 to 58 |
| GC5 | 24 to 28 | TM2 | 60 to 64, 95 |
| GC6 | 29, 30 | TM3 | 59, 86 |
| US1 | 32 | UC1 | 65, 66, 75 |
| US2 | 31 to 33 | UC2 | 74 to 78, 94 |
| US3 | 34 | UC3 | 65 to 68, 72, 73, 90 |
| US4 | 35 | UC4 | 69, 70, 96 |
| FL1 | 36 to 39 | UC5 | 71, 74, 77 |
| FL2 | 40, 41, 43, 44 | UC6 | 79 to 81 |
| FL3 | 42 | Version, optional fields | 82 to 85 |
| FL4 | 43 | Copy | 88 |
| All, together | 87, 89 | UC7 | 90 to 93, 97 |

- **Must nots:** N1: 19, 25, 41, 49. N2: 66 to 68, 70, 75, 90, 96. N3: 31, 33 to 35. N4: 15 and every [V] case. N5: 23, 52, 59, 86 and BODY.
- **Acceptance:** A1: 01 to 15, 29, 30. A2: 18 to 25. A3: 31, 33. A4: 36, 37. A5: 45 to 52. A6: 53 to 60, 86, 95. A7: 65 to 80, 90 to 94, 96, 97.

## Existing tests that change

Found by searching the tests at `6049eca` for today's behaviour; nothing was run.

**Must change: the spec reverses what they check**

| Test | Why |
|---|---|
| `crates/daemon/tests/o3/g_config.rs`, about line 545, and T-O3's "check output appears only in `log.jsonl`" | the output is now in `gateFinished` too, stored and sent (GC4) |
| `crates/daemon/tests/o5/b_call.rs` `t78_the_third_bucket` | one unknown call no longer makes the sums null (US2) |
| `app/src/tests/o9-gate.test.tsx` T-O9-98 "never on the gate card" | the judge's reasons are now on the card, and its text gains GC3's line (GC5) |
| `crates/protocol/tests/p1_6.rs` (two), `p2_2.rs`, `protocol.rs`; `crates/daemon/tests/o9/d_records.rs` | they name version 11 |
| `app/src/tests/followups.test.tsx` T-P1.6-195, 197 and perhaps 199, 200 | from an unused chat, New chat in the same folder now stays on it (UC2) |
| T-P2.6-94 in `rest.test.tsx`; `ui-fix.test.tsx` T-UI-U2-13 to 16 and about line 788; `rest.test.tsx` T-P2.6-66, 83, 84 | they expect no `chat.delete`, or exactly one, but their chats have no title, so start-up and leaving now send one |
| [ui1-app-fixes-tests.md](ui1-app-fixes-tests.md) U1-70 | says a gate card isn't counted "until batch 2" |
| T-P1.6-174's text, "at most one chat subscribed" | a chat holding typed text stays subscribed too (UC7); its test types nothing and stays green |

**Helpers and exact shapes**

- `app/src/tests/harness.tsx` `chatInfo()` has no `title`: give it one, or every [V] test that counts requests sees sweeps. New-chat fixtures keep none. `sidebar.test.tsx`, `app.test.tsx` and `cards.test.tsx` make their own lists; check each.
- `crates/daemon/tests/p1_4/support.rs` `as_event` (used by every `store_parity` and `audit`), `perf_z5.rs` `expected_event` and `crates/agent/tests/o2/j_run.rs` `trimmed` take `v` and `seq` off a stored line; they must take `storedAt` off too, and the first should compare it with the wire's.
- `crates/protocol/tests/protocol.rs` builds `ToolCall` and `ChatEventParams`, and `p2_2.rs` builds `ChatDeleteResult`, field by field: they won't compile.
- `crates/daemon/tests/p2_2/ws.rs` (T-P2.2-92, 98 and 102) compares the whole answer of `chat.delete`; it gains `deleted`.
- `crates/store/tests/p1_2/perf_gold.rs` (T-PERF-37) compares the file after an append with a recorded one: pin the clock and record it again, and check that only the time was added.
- `ui-shots.mjs`: the `gate-card` and `gate-card-far` states change. The preview page needs a failed `gateFinished` with output, files, labels, times and unknown calls, and titles on its chats.
- `cards.test.tsx` T-P2.6-48 (the status line waits only for a live card): add the gate card.

**Should pass unchanged**, and prove what must not move: `ui-fix.test.tsx` T-UI-U6-08 (calls with no label), `a4-lines.test.tsx` T-A4-48 (old `?`), T-P2.6-71 (the divider's words), T-O3-56 and 58 (repair and the rebuilt state), T-P2.2-99, 101 and 103 (the order of a delete, and the sweep skipping a live chat's copy), `crates/agent/tests/perf_same`, `prompt_v4` and `o5/c_input.rs`.

## Questions

Settled on 23 Dec 2026; the cases follow these.

- **Q1** `failedOutput` is `{ text, cut? }`, absent when nothing is left. Blank lines at the end go before the cut and don't set `cut`.
- **Q2** A refusal is `{ deleted: false, cloneDeleted: false }`; `deleted` is true only when this call removed the chat, with or without `ifUnused`.
- **Q3** A chat whose records or queue can't be read stays.
- **Q4** Whichever takes the claim first wins; a message that comes after is answered `unknownChat`.
- **Q5** P2.2 Y9's order: the path into `pending-delete.json`, then the chat's record, then the folder. The start-up sweep skips a live chat's copy and drops that entry. A copy that is gone holds nothing.
- **Q6** "Without counts" shows on every role's line; a call lacking at least one count is counted once.
- **Q7** Both are tested: a file the commit left out, and one another process holds open.
- **Q8** The 60 count the argument alone, taken as `display` takes it; only white space is empty.
- **Q9** A date stands where a row's day differs from the row before it. A fold is one row with the time of its first row; rows inside an open fold are compared only with each other.
- **Q10** Any onboarding chat keeps the unused ones until the project has settings.
- **Q11** The same folder is the same path, ignoring letter case and a last slash.
- **Q12** The composer is disabled until the window's own delete is answered; P2.6 X4 applies if the chat goes.
- **Q13** Typed text keeps the window subscribed (UC7), and the window that made a chat counts as having it open.
- **Q14** A queued message's time is when it was delivered.

**Settled by Paril, 23 Dec:** a window that holds typed text, or has just made a chat, can be disconnected for a moment while another window leaves that chat or starts up. The daemon then sees nobody on the chat and may delete it, and the text is lost. This is accepted, with no extra code, so no case pins it: U2-90's dropped row uses a window that never comes back to the chat, and U2-93 has no second window.
