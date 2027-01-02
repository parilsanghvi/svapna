# Five repairs (issues 426, 430, 431, 434 and 435): test cases

Test agent, 1 Jan 2027. Source: the five issues and the task's description of what each repair must achieve. Also used: [P1.5](p1.5-resume.md), [P1.6](p1.6-app.md), [P2.2](p2.2-workspace.md), [P2.3](p2.3-shell.md), [UI-2](ui2-stage1-daemon.md), [M2](m2-memory-checker.md), [M4](m4-memory-daemon.md), [MCP1](mcp1-server-list-and-keys.md), [MCP3](mcp3-finding-and-calling.md), [D3](d3-memory-changes.md), [D4](d4-reading-chats.md), [D5](d5-debate.md), [D9](d9-waiting-list.md), [D10a](d10a-note-and-undo.md), and their cases. The cases were written before any code was read. Then they were automated against commit d2a4f03; each line that changed then says "changed after reading the code", and [the table at the end](#where-each-case-is-automated) says where each case is. The cases of 426 and 432 were written again on 2 Jan 2027, after a design review changed both repairs; those lines say "changed by the design review", and were again written before the new code was read. None of these tests has been run yet: they were written on Linux, where svapna can't be linked. "(Qn)" points to a question at the end; the case then holds my assumption.

## Where a case runs

- **[U]** unit, one crate alone. **[A]** agent, the library called directly. **[D]** daemon, over the pipe with the stand-in model. **[V]** the window's tests, with a scripted daemon.
- Dreams are off in the shipped build, so the dream cases of 434 run in a daemon whose test parts switch them on.
- Seam and hold names are placeholders. A race is made by holding a step, never by a sleep.

## Fixtures

- **QUEUED**: a running task whose turn has just ended with a tool result; A, B and C are queued in that order, B with a typed and a pasted span. The next step is a boundary.
- **FAIL(x)**: the append of message x to `messages.jsonl` fails. **FAILQ**: the write of `queue.json` fails.
- **WORDS**: the text `interrupted by the user`.
- **CUT**: the daemon ends with no last record of the run. `resume_after_restart` is on.
- **MK**: a kept MCP key, `mcp-test-9f8e7d6c5b4a`. **VAL**: a value svapna learns to be a secret only after memory or candidates hold it. **SWEEP(v)**: v is in no request, answer, event, notification, log line, temporary file or error.
- **NEUTRAL**: the fixed text of the marker (Q12).
- **HOLDDEL(step)**: a delete stopped at `claim`, `check` (the git checks), `record` (before the chat's files go) or `folder` (in the middle of the private copy). The first three are *before* the record goes, the last is *after* it.
- **ASK**: a request about the chat under delete that keeps an unused one: `chat.send`, `chat.queue`, `chat.subscribe`, `chat.setMode`, `chat.rename`, `chat.get`. **NOASK**: one that doesn't: `chat.delete` of either kind, `chat.unsubscribe`, `chat.cancel`, and `chat.deletePreview` and `memory.chatNotices`, which a window sends by itself.

---

## 430 A queued message that can't be stored

**T-430-01 It comes back with the ones after it** [D]
- Setup: QUEUED, a second window subscribed too.

| Row | Fails | Delivered | `returned` |
| --- | --- | --- | --- |
| a | FAIL(A) | none | A, B, C |
| b | FAIL(B) | A | B, C |
| c | FAIL(C) | A, B | C |
| d | only A is queued, FAIL(A) | none | A |

- Expected: `pending` is empty, in `queue.json` and in the last `chat.queueChanged` on both windows. Queue ids, order and spans are as queued, pasted origin included. No model call follows the failure.
- Then `chat.unqueue` of each returned entry gives its spans, and a second one is `notQueued`.
- Rests on: P1.6 C13, Q4, Q7; the missing row of T-P1.6-125.
- Mistakes it catches: only the failed one comes back; the order is turned round; a delivered one comes back too; the file is right and no window is told.

**T-430-02 After a restart nothing comes twice** [D]
- Setup: each row of 01, then CUT and a start, twice.
- Expected: every text is either in one `userMessage` or in `returned`, never both, never neither. What was returned is never delivered by itself, also when the cut-off run goes on.
- Rests on: P1.6 Q3, Q7; T-M3-106, which has the same at a turn's start.

**T-430-03 The failed line is on disk after all** [D]
- Setup: QUEUED. Rows: a. the whole line of B is written, then the append reports an error. b. half of it is written.
- Expected after a start: a. B is recorded once and is in neither list; C is in `returned`. b. B and C are in `returned`, and the half line is no message.
- Rests on: P1.6 Q3 (recorded entries are dropped on load), P1.2 R3.

**T-430-04 `queue.json` can't be written either** [D]
- Setup: QUEUED, FAIL(B) and FAILQ. Rows: a. the daemon lives on and the file becomes writable. b. CUT and a start with resume on (Q1). c. the same with resume off.
- Expected: a. both windows show B and C as returned, and both can be taken back; once they are, a start brings neither again. b. each is delivered once, at the resumed run's first boundary. c. both are in `returned`.
- In all rows A is delivered once.
- Rests on: P1.6 C13 (last sentence), Q8; T-P1.6-178.

**T-430-05 Meanwhile in the queue** [D]
- Rows, with the append of B held and then failed: a. D is queued. b. C is taken back. c. Stop. d. Quit.
- Expected: a. `returned` is B, C, D, or B, C with D answered `delivered: true` after the run ended. b. C goes to the one who took it, and only B returns. c, d. the same lists as without the Stop. Nothing is in both lists.
- Rests on: P1.6 Q1, C12, Q7; P1.5 T3.
- Changed after reading the code: b: taken back while the append is held, the answer may also be `notQueued`; then B and C are both returned. Never both the text in the answer and in `returned`. a: D may also be the next turn.

**T-430-06 What stays** [D]
- Rows: a. no failure: A, B and C are delivered in order, one `userMessage` each, and `queue.json` is empty. b. the file is locked for 1 second and then free: as a, nothing returned. c. the other stops of T-P1.6-125. d. the failure at a turn's start (T-M3-106).
- Expected: as today.
- Changed after reading the code: b holds the file for 300 ms, well inside the store's 2 seconds of retries, so that a slow machine doesn't fail it.

## 431 Only svapna's own stop is the user's Stop

**T-431-01 A tool that fails by itself with the words** [D]
- Setup: the call ends as below, the task goes on to another model call, then CUT and a start. Each row once with records written now and once with the mark removed, as an earlier version wrote them.
- Changed after reading the code: the cut run may still end its task before the queued message, which is then the next turn. It is delivered once and not returned.

| Row | The result |
| --- | --- |
| a | a command, exit code 1, whose output holds WORDS in the middle |
| b | the same, WORDS as the last line, and as the only output |
| c | the same, whose last lines are `[stopped by the user]` and WORDS, as svapna ends a stopped one |
| d | a command that timed out after printing WORDS |
| e | an MCP tool's error that is WORDS; one that is `not run: interrupted by the user` |
| f | an MCP result marked as an error with a field named like svapna's mark |
| g | a command that ended with 0, and a file read, holding WORDS |
| h | a failed project check holding WORDS (exempt today) |

- Expected: no `error userStopped` and no "You stopped this answer." The run is repaired as an ordinary cut-off, resumes by itself once, and a queued message is delivered in it, not returned.
- Rests on: P1.5 W1, R2, R4; P1.6 Q8; P2.3 R1 (the status line is svapna's).
- Mistakes it catches: in c, a search for the footer anywhere in the text; in f, the mark read from what the tool sent.

**T-431-02 With resume off, and a second cut** [D]
- Setup: row a of 01. Rows: `resume_after_restart = false`; the resumed run is cut again.
- Expected: `stopped interruptedByRestart` in both, Continue is accepted, and the chat doesn't say that the user stopped it.
- Rests on: P1.5 R4, W9.

**T-431-03 A real Stop, in every wording** [D]
- Setup: Stop, then CUT after each record of the Stop from the first result on. Each row twice: with `cancelRequested` stored, and with its append failing, so the result is the only trace.

| Row | Stopped during |
| --- | --- |
| a | a command that printed nothing; one that printed 3 lines; one whose output is cut in the middle |
| b | a command whose own output already held WORDS |
| c | a command before it was launched |
| d | a search |
| e | two calls in one turn: the second is `not run: interrupted by the user` |
| f | a permission prompt |
| g | a project check inside `finish_task`; a close before the branch moved |
| h | an MCP call under way, whose text says that it may have run |
| i | the model's answer, no tool: `messageEnded interruptedByUser` |

- Expected: the missing records are completed, then `error userStopped` and `taskState stopped userStopped`. No resume, no model call, queued messages in `returned`. A second start changes nothing.
- Rests on: P1.5 S2, S3, W1, N3; P2.3 K1, T-P2.3-56, 57; P2.4 A4; O3 R1; P2.5 C6; MCP3 R2.

**T-431-04 A real Stop in older records** [A]
- Setup: homes recorded before this repair, for rows a to g and i of 03, without `cancelRequested`.
- Expected: as 03. An older MCP call that says only "may have run" isn't a Stop (Q2).
- Rests on: P1.5 W1; T-P1.5-40.

**T-431-05 Only the run that was cut counts** [D]
- Setup: the user stops a command, sends a message that continues the task, and that run is CUT, with `cancelRequested` of the first run stored and not.
- Expected: it resumes. The old Stop stands in the chat as it did.
- Rests on: P1.5 R4 (the latest run).

**T-431-06 Nothing else shows the mark** [D]
- Expected: for a stopped call, what the model and the window get is byte for byte what T-P1.5-05 and T-P2.3-56 expect. The mark is in no event, no `chat.get` and no request.
- Rests on: P1.5 P1 (events carry no stored-only fields).

## 435 An opened chat shows the newest state

**T-435-01 The queue changes while the subscribe is answered** [D]
- Setup: a running task with A queued. The subscribe is held after it has noted the state.
- Rows: a. A is delivered. b. B is queued. c. A is taken back and B queued. d. Stop returns A. e. two changes, one before and one after the answer is sent.
- Expected: the last `chat.queueChanged` the window gets is the state at the end, the same as in `queue.json`, and no older one comes after a newer one.
- Rests on: P1.6 Q4, C16, A3 (latest-only).
- Changed after reading the code: d: the Stop may come after the boundary, so A is returned or delivered, never both.

**T-435-02 The newer state has already left** [D]
- Setup: as 01 a, but the newer state is written to the pipe before the noted one is taken up, so none is waiting in the queue.
- Expected: the older one isn't sent after it.
- Mistake it catches: only the queue is looked at, as the issue proposes.
- Changed after reading the code: it can't happen: a connection writes its notifications only between two requests, so nothing leaves between the noting and the answer. No test.

**T-435-03 The workspace changes while the subscribe is answered** [D]
- Rows: a. `preparing` to `ready`. b. `preparing` to `failed`. c. an install ends. d. the chat is deleted.
- Expected: a to c: the last `chat.workspace` is the new state, with its path and report, and "checking the folder" ends. d: no state of that chat after `chat.deleted`.
- Rests on: P2.2 S2; T-P2.2-97 b.

**T-435-04 The notice isn't lost** [D]
- Setup: a `queue.json` that can't be read (the seeds of T-P1.6-115). The subscribe is held, and a message is queued or returned meanwhile.
- Expected: the window gets `queueUnreadable` exactly once, and its last state is the newest. A later subscribe and a later change carry no notice. The same with two windows that open the chat at once: none is left without the newest state, and no window gets the notice twice.
- Rests on: P1.6 C15, Q2; T-P1.6-115.

**T-435-05 Nothing changed** [D]
- Expected: after the subscribe's answer exactly one `chat.queueChanged`, also with both lists empty, and one `chat.workspace`. The same on a second subscribe on the same connection and after a reconnect. A change in chat 2 during the subscribe of chat 1 reaches the window and leaves chat 1's states alone.
- Rests on: P1.6 C16, P2.2 S2, P1.5 P4.
- Mistake it catches: a noted state is skipped because some newer state of any chat is waiting.

**T-435-06 What the window shows** [V]
- Setup: the messages of 01 a and 03 a in the order the daemon sends them, with the replayed rows before and after.
- Expected: A stands once, as sent, with no queued row, Edit or Remove. The composer isn't held by "checking the folder".

## 434 Grouping sends no known secret

**T-434-01 Every kind of line** [U]
- Setup: VAL stands in the text below when it is stored, then svapna learns it. A night has one clean new observation in the same bucket.
- Rows: an observation left `ungrouped` the night before, in its claim and in when it applies; a waiting item; an open, a refused (for a secret, D5 DB6) and an `unseen` candidate; a live and a benched memory, in title, summary and hint; a rejected memory's title and summary; a rejected candidate's claim; a live, a benched and a rejected one of the user scope.
- Expected: no request holds VAL or 8 characters in a row of it. `[redacted:<name>]` stands in its place, as in the reading step. The number of lines, their order, ids, kinds and marks are as without a secret.
- Rests on: D5 GR4, D4 IN8, T-D4-23.
- Mistake it catches: the line is left out.

**T-434-02 The stored texts stay** [U]
- Setup: 01, with a good answer that puts the new observation (a) in a group with a candidate that holds VAL, (b) with a memory that holds it, (c) alone, where the new one holds VAL.
- Expected: candidates and memory are what the same answer gives without the repair: a and b gain the source, in c the candidate has the claim as it was said. No stored text has `[redacted:`. The debate then does with it what D5 DB6 says.
- Rests on: D5 GR8, DB6; D10a SK1 (nothing is changed by itself).

**T-434-03 A rejected claim doesn't come back** [U]
- Setup: the user rejected a claim that holds VAL. The same claim is said again in a new task, and the answer groups the two.
- Expected: the candidate is `rejectedBefore` and isn't debated before D5 SO6 is met.

**T-434-04 The list can't be read** [U] and [D]
- Setup: a night with something to group and an unreadable key store.
- Expected: no grouping request at all. Nothing is lost: the observations are there the next night, when the list can be read and grouping goes on. It isn't counted as one of GR6's three failed nights.
- Rests on: D4 IN8 (last sentence), D3 WR9, D5 GR6.

**T-434-05 Every request of a night** [U]
- Rows: the repeat after a bad answer; 121 lines split over two calls; an `unseen` one asked about alone; VAL learned between the first call and the next.
- Expected: no request made after svapna knew VAL holds it. The repeat after a bad answer is byte for byte the first one when nothing was learned between.
- Rests on: D5 GR5, GR6, T-D5-07.
- Changed after reading the code: **known gap** in the last row: the list of secrets is made once for a grouping step, so a value learned in the middle of a night is hidden only from the next step on. That row isn't automated.

**T-434-06 Only the texts are touched** [U]
- Rows: a. a secret whose value is the word `preference`, so it equals a kind. b. one that equals a candidate's id. c. two secrets, one inside the other. d. no secret in any line.
- Expected: a, b: kind, id and marks are as they were, and the answer is understood. c: nothing of the longer one is left. d: the request is byte for byte today's golden one (T-D5-01).

## 426 A delete doesn't hold up the window

**T-426-01 The window works while a delete is held** [D]
- Setup: on one connection a task runs in A, another waits at a permission prompt in C, and D is idle. B is deleted with HOLDDEL at each of its four steps. Once B is deleted by hand, once as an unused chat.
- Steps, in this order, with the delete still held: A's stand-in model sends text; a permission answer for C; a send to D; `chat.subscribe` for A and D; `chat.create`; Stop for A; `chat.list`.
- Expected: each is answered, and its effect is seen, before the delete is released: A's new text, C's tool runs, D's answer streams, both chats' stored rows and states arrive, A ends as `userStopped`. Released, the delete answers as it does today, with one `chat.deleted` on every connection.
- Rests on: P1.5 S1, S2, P5; P2.2 X1; M4 SV2 and T-M4-23 (the same for memory).

**T-426-02 Going back to a task from a new chat** [D]
- Steps: a task runs in A; a new chat B is opened and left empty; on one connection, without waiting: `chat.subscribe` for A, then the unused delete of B, held at `folder`. A's task finishes meanwhile.
- Expected: A's stored rows, its summary and its "Finished" all come before B's delete is released.
- Rests on: UI-2 UC2, UC3; the steps of issue 426.
- Changed after the first run on Windows: the summary is the one of the `finish_task` call, which `taskFinished` doesn't carry. Also a window that left A before the end and comes back after it, with the last `seq` it had (issue 421).

**T-426-03 A message racing the delete** [D]
- Rows, for a delete by hand and an unused one, on one connection and on two, for `chat.send` and `chat.queue`: a. sent before the delete. b. sent at each HOLDDEL step. c. sent after its answer. Rows a and b also while B's copy is being made.
- Expected: a: the message always wins: `chatBusy` by hand while its run goes, `{ deleted: false }` for an unused one. b: by hand: a send always loses, with `unknownChat`. Unused: before the record goes the send wins (T-426-10), after it it loses. Never both a send that worked and a chat that is gone, and no run, folder or record of a dead chat is left. c: `unknownChat`. While a send to B waits for the outcome, Stop in A is answered.
- Rests on: UI-2 UC3, U2-67; P2.2 X1.
- Mistake it catches: the delete claims the chat only after the loop has gone on, so a later message gets in front.
- Changed after reading the code: a request with this chat's id waits in order from every window, not only from the one that deletes.
- Changed by the design review: b, for an unused chat.

**T-426-04 Opening the chat that is being deleted** [D]
- Rows: `chat.subscribe`, `chat.setMode`, `chat.cancel` and a second delete for B, from the same window and from another, at each HOLDDEL step.
- Expected: when B goes: `unknownChat`, and for the second unused delete `{ deleted: false }`; no event of B after `chat.deleted`. An unused B goes only after the record step or when nothing but NOASK was sent. When the check keeps B (a file was changed in an unused chat's copy): the subscribe then works and B is whole. None of these waits holds up A's Stop (Q16).
- Rests on: UI-2 UC3, UC4, U2-66, U2-68; P1.5 W10.
- Changed after reading the code: a second delete by hand waits and then gets `unknownChat`.
- Changed by the design review: a subscribe or a change of mode keeps an unused chat while its record is there (T-426-10).

**T-426-05 The results stay the same** [D]
- Rows: T-P2.2-92 (all brought back), 93 (an unbrought commit), 94 (changes), 97 (running, being made, unknown, malformed), 99 (a locked file); U2-65, 69 and 71.
- Expected: answers, what is kept, `pending-delete.json` and the user's checkout are as those cases say. A chat refused with `chatBusy` is untouched, and that answer doesn't wait for anything.
- Rests on: P2.2 X1 to X3; UI-2 UC3 to UC5.

**T-426-06 The connection drops in the middle** [D]
- Rows: the window's connection drops at each HOLDDEL step, then connects again.
- Expected: the delete is finished all the same, or, at `claim`, hasn't touched anything. Another window gets `chat.deleted` once. The reconnected window's list is without B, and B's folder and its entry in `pending-delete.json` are gone. Nothing stays claimed: where B is still there, it opens and takes a message.
- Rests on: UI-2 UC2 (the rest isn't sent again), UC4; P2.2 Y9.
- Changed after the first run on Windows: at `folder` the windows have been told already, so the one that connects then only has a list without B.

**T-426-07 The daemon ends in the middle** [D]
- Rows: killed, and Quit from the window, at each HOLDDEL step.
- Expected: after the start each step is as U2-70's table: before the record goes, the chat is listed with its copy whole and no entry; after it, chat, folder and entry are gone. Never a listed chat with half a copy, nor a folder with no chat and no entry. Quit still ends within 5 seconds, and a task that runs beside it is stored as stopped by the user (Q17).
- Rests on: P2.2 Y9, T-P2.2-103; UI-2 UC4, U2-70; P1.5 T3, W17.
- Changed after reading the code: in a test the process lives on, so after Quit the delete always ends and the chat is gone. Whole or gone after a real end is U2-70's.

**T-426-08 Several deletes** [D]
- Rows: a. 20 deletes of different chats sent at once, one held. b. B deleted from two windows at once. c. 8 memory reads are held and a chat is deleted; then the other way round.
- Expected: a. each gets exactly one answer with its own id, and the other 19 don't wait for the held one (Q15). No entry of one delete is lost from `pending-delete.json` by another's. b. one removes the chat, the other gets `unknownChat`, or `{ deleted: false }` with `ifUnused`. c. neither takes the other's places.
- Rests on: P1.1 W3, P2.2 X3, M4 SV3.
- Changed after reading the code: a: the 20 are a few with private copies and the rest without.

**T-426-10 Asked for before the record goes: the unused chat stays** [D]
- Setup: an unused chat with a private copy, its `ifUnused` delete sent by W1 and held at each step before the last look (UC3), which follows the copy's entry in `pending-delete.json`.
- Rows: each of ASK, sent by W1 itself and by a second window W2; a. as the only one; b. two of them, from both windows; c. W2 closes its connection before the delete is released.
- Expected: the delete answers `{ deleted: false }` with no other field but `cloneDeleted: false`. The request is answered as on any chat: the send starts a run that answers, the queued message is delivered, the subscribe gets `lastSeq` and later events, the mode is stored. No `chat.deleted` on any window. Record and copy are byte for byte as before, but for what the request itself did, and no entry is left in `pending-delete.json`, so the next start doesn't take the copy. The chat can be deleted afterwards. c: the chat stays or goes whole, never half.
- Rests on: UI-2 UC3, UC4.
- Mistakes it catches: only the deleting window's requests are looked at, or only the others'; the last look is before the entry is written, so a request at `record` is lost; the entry stays, and the next start removes a kept chat's copy; the request is still answered `unknownChat`; a chat with no message but a new mode goes.

**T-426-11 What doesn't keep it** [D]
- Setup: as 10. Rows: each of NOASK alone, from W1 and W2; all of them in front of an ASK of the same window; a third window's `ifUnused` delete beside an ASK of the second, and a fourth's beside both, in many rounds.
- Expected: alone: the chat goes, `{ deleted: true }`, and the waiting one gets `unknownChat` (`{ deleted: false }` for an `ifUnused` one). With an ASK: the chat stays, and then the waiting requests are done: a second `ifUnused` delete and the ASK after it can't both win. An ASK that waits stands against every later `ifUnused` delete, of any window, until it is taken up: all of them answer `{ deleted: false }`, in every round. Once it was taken up, or its window has closed, it stands against none: the chat goes when nobody has it open.
- Mistakes it catches: every waiting request keeps the chat, so a window that leaves it (`unsubscribe`, then the delete by another window) never gets rid of it; the notices that a window asks for by itself keep every empty chat; the next delete forgets who asked; a request is counted and never taken off, so the chat can't go any more.

**T-426-12 Asked for after the record went** [D]
- Setup: a chat with a private copy, held once the record is gone and the folder is still whole; once unused, once by hand.
- Rows: each of ASK and NOASK, from W1 and from W2, sent before the hold is reached (by hand only) and during it.
- Expected, with the delete not answered: each is answered `unknownChat` (`{ deleted: false }` for an `ifUnused` delete), and every window has one `chat.deleted`; `chat.list` is without the chat. Released: the folder goes, and then the delete answers `{ deleted: true, cloneDeleted: true }`. No second `chat.deleted`, and nothing of the chat after the first.
- Changed after reading the code: the seam after the record lies before the answers go out, and the next one after the folder has gone. So these rows show that nothing waits for the delete's own answer, and 13 that nothing waits for the folder.
- Mistakes it catches: the answers wait for the folder; `chat.deleted` comes after it; the delete answers before the folder is gone, so `cloneDeleted` is a guess; a request in this gap makes the chat's folder or its state in memory again.

**T-426-13 A slow folder** [D]
- Setup: a file in the copy is held open, so that removing the folder is tried again and again (T-P2.2-99), and is let go once the answers below are there.
- Expected: a send from W1 and a subscribe from W2, both sent while the delete goes on, get `unknownChat`, and both windows `chat.deleted`, while the folder is still there and the delete has no answer. Then the folder goes, no entry is left, and the delete answers `{ deleted: true, cloneDeleted: true }`. Once unused, once by hand.
- Changed after reading the code: the store gives up after 2 seconds, so a slow machine has three tries. With the answers after the folder no try succeeds.
- Mistakes it catches: as 12, on the real path and not only between two seams.

**T-426-14 By hand nothing keeps it** [D]
- Setup: the same chat, never used; `chat.delete` without `ifUnused`, held at each step.
- Rows: each of ASK and NOASK from W1 and W2.
- Expected: the chat goes in every row, `{ deleted: true }`, each of them gets `unknownChat`, and no run was started.
- Rests on: P2.2 X1: the user said so.
- Mistake it catches: the rule for an unused chat is used for every delete, so an open second window makes a delete by hand fail without a word.

**T-426-15 A request that was already on its way** [D]
- Setup: an unused chat. A send, a queue or a subscribe of W2 has passed the place where requests about a going chat are put aside, and waits for the claim; then W1's `ifUnused` delete claims the chat and is held at each step before the record goes, and once after it.
- Expected: before the record goes the chat stays: `{ deleted: false }`, and the request is answered as usual, exactly once. Until it is through it also stands against the `ifUnused` deletes of two other windows that wait beside it: both answer `{ deleted: false }`. After the last look: `unknownChat`, and nothing of the chat comes back.
- Without a hold, on two connections at once in many rounds: a request and a delete never both win, and never both lose: the chat is gone with `unknownChat`, or it is there with the message in it.
- Changed after reading the code: no seam lies between that place and the claim. The request is made slow by a locked `queue.json`, which it reads in between, and only the step `claim` can be met this way; the later ones and the time after the record are left to the rounds. That the request has come as far as the claim is seen by a damaged `queue.json`, which it sets aside just before. With such a queue no `ifUnused` delete goes, so the two later deletes have a whole one and rounds: a round in which the request comes too late is a loss to the first delete, and not every round may be one.
- Mistakes it catches: only requests that were put aside count, so the earliest of all is the one that loses; the send is refused with `chatBusy` because the delete holds the chat; the request counts for the delete it met and not for the next.

**T-426-16 The copy is still being made** [D]
- Setup: an unused chat whose private copy is being made, slowly; the `ifUnused` delete is held.
- Rows: a. an ASK comes before the delete has stopped the copying. b. an ASK comes after that and before the record goes. c. only NOASK. d. a delete by hand with an ASK. e. the copy gets ready by itself once the delete has begun, and the ASK comes after that.
- Expected: a: the chat stays and the copying goes on: what was copied stands, the copy isn't begun again, no window is told of a stop or a new start, and it gets ready. b: the chat stays and its copy gets ready. c, d: the chat and the half copy go, with no entry left. e: the chat stays with the copy it has, and there is no second one.
- Changed after reading the code: e is new.
- Mistakes it catches: the copying is stopped before anyone looks who asked, so the user waits for it twice; in b, the copy stays half or the chat stays in `preparing` for ever; in e, the copying is started again only because it went on when the delete began.

**T-426-09 The window's own side** [V]
- Setup: an unused delete of B that isn't answered; then the same for a delete by hand.
- Expected: B's composer is disabled for the unused one and every other chat's works. Stop and the permission card in A work. Answers that come in another order than the requests reach the right one. `chat.deleted` before or after the answer gives one removed row and no error.
- Rests on: UI-2 UC6, U2-79, U2-80; P2.6 X3, X4.

---

## Existing lines and cases that change

| Line or case | Change |
| --- | --- |
| P1.5 W1; T-P1.5-40 and its note on W1 | a result counts as a Stop by svapna's mark, or in older records by svapna's own fixed texts, not by the words anywhere in it |
| T-P1.6-125 | the store failure's row points to T-430-01 and 04 |
| T-M4-24 | a chat's delete is another method whose answer may come out of order |
| U2-67, U2-68 | a message, a subscribe or a change of mode that comes while an unused chat is being deleted keeps it while its record is there; `chat.deleted` comes before the folder goes |
| D5 GR4 | the lines are redacted, and no list means no call |

## Not tested

- How long a delete takes on a large copy. 426 is about order, and no case measures it.
- Chats that an earlier version has already marked "You stopped this answer." by mistake: they stay as they are.
- `task.markDone`, `task.close`, `task.discard`, `task.bringBack`, `gate.answer`, `chat.moveBranch`, `review.answer` and `review.diff` holding up the window (Q14).

## Questions

Each has the assumption the cases are written for.

| | Issue | Question | Assumption |
| --- | --- | --- | --- |
| Q1 | 430 | Both writes failed and the daemon restarts. T-P1.6-125 says A moves to `returned` at the next start, C13 and Q8 say that a chat whose cut-off run resumes keeps its queue. Which? | The resumed run delivers it once; with resume off it returns |
| Q2 | 431 | An older record of an MCP call that says only "may have run", with no `cancelRequested`. A lost connection wrote the same. Is it a Stop? | No. New records have the mark |
| Q3 | 431 | An older result that is letter for letter svapna's own text and can't be told apart. | It counts as a Stop, the side that only adds a stop. No case |
| Q8 | 434 | Does grouping also hide a private-key line, which M2 refuses but the redaction list doesn't have? | No, only known values. No case |
| Q14 | 426 | The issue asks whether the other slow methods get the same mechanism. | Only the delete. **Settled by the code: Only the delete** |
| Q15 | 426 | Is there a limit on deletes at the same time, as memory's 8 with `busy`? | No refusal. If there is a limit, the rest wait beside the loop. **Settled by the code: No limit** |
| Q16 | 426 | Does a request for the chat being deleted wait for the outcome, or is it refused at once? And may `chat.list` still show that chat meanwhile? | It waits beside the loop, in order for that chat, since the chat may be kept. The list shows it until its record is gone. **Changed by the design review: for an unused chat the request itself keeps it while its record is there; once the record is gone it is answered at once, not after the folder (T-426-10 to 14)** |
| Q17 | 426 | Does Quit wait for a delete under way, and may a newer svapna replace the daemon during one? | Quit doesn't wait beyond its 5 seconds, and the next start finishes the delete. A replace is allowed in the same way. No case for the replace |

## Where each case is automated

Files are under `crates/`. Tests are named after the case (`t430_01_…`) unless a name is given.

| Case | Where | Not automated, and why |
| --- | --- | --- |
| T-430-01, 02, 03, 04, 05 | `daemon/tests/p1_6/unstored.rs` | |
| T-430-06 | a, b: `daemon/tests/p1_6/unstored.rs`; c: T-P1.6-125 in `p1_6/queue.rs`; d: T-M3-106 in `m3_1/i_pending.rs` | |
| T-431-01 | a to d, g: `daemon/tests/p2_5/u_words.rs`; e, f: `daemon/tests/mcp3/f_broken_off.rs`; h: `agent/tests/p2_3/k_stop_words.rs` | |
| T-431-02, 05 | `daemon/tests/p2_5/u_words.rs` | |
| T-431-03 | a, b, e, f: `daemon/tests/p2_5/u_words.rs`; d, i: `daemon/tests/p1_5/repair.rs`; h: `daemon/tests/mcp3/f_broken_off.rs` | c and g as cuts of a real Stop: no hold stands just before a launch or a branch move. Their texts are in `agent/tests/p2_3/k_stop_words.rs`, the Stops themselves in T-P2.3-57, T-P2.5-21 and O3's `g_repair.rs` |
| T-431-04 | `agent/tests/p2_3/k_stop_words.rs`, and the same cuts as 03 with the mark taken out | |
| T-431-06 | at the end of `t05_stop_during_search` in `daemon/tests/p1_5/stop.rs` | |
| T-435-01 | `daemon/tests/p1_6/opened.rs` | |
| T-435-02 | | can't arise, see the case |
| T-435-03 | `daemon/tests/o2/g_opened.rs` | |
| T-435-04 | `daemon/tests/p1_6/opened.rs`: two windows at once, a later change and a later subscribe | a change *during* the subscribe: there is no hold between taking the notice and sending it, and the code can lose it there (reported) |
| T-435-05 | `daemon/tests/p1_6/opened.rs`, with T-P1.6-118 and T-P2.2-40 | |
| T-435-06, T-426-09 | | the window wasn't changed, and its tests couldn't be checked here (no installed packages) |
| T-434-01, 02, 03 | `dream/tests/d5/hidden.rs`; the debate of 02: T-D5-29 | |
| T-434-05 | `dream/tests/d5/hidden.rs` | the last row, a known gap |
| T-434-06 | a, b, d: `dream/tests/d5/hidden.rs`; c: `d4_places_of_held_values` in `agent/tests/p2_3/f_output.rs` | |
| T-426-01, 02, 03, 04, 06, 07 | `daemon/tests/ui2_delete/d_beside.rs`; 03 a: U2-67 | a killed daemon (07): U2-70 in `ui2_delete/a_order.rs` |
| T-426-10, 11, 13, 15, 16 | `daemon/tests/ui2_delete/e_asked.rs`; 15's rounds: U2-67, 68 in `ui2_unused/c_at_once.rs`; 16 b: U2-67 in `ui2_delete/c_held.rs`; 10 also while the copy is made: U2-67 in `ui2_delete/c_held.rs` | |
| T-426-12, 14 | `t426_03_and_04_requests_about_it` in `daemon/tests/ui2_delete/d_beside.rs` | |
| T-426-05 | the existing T-P2.2-92 to 99 and U2-65, 69, 71; `chatBusy` beside a held delete: `daemon/tests/ui2_delete/d_beside.rs` | |
| T-426-08 | a: `daemon/tests/ui2_delete/d_beside.rs`; b: with 03 | c: deletes and memory's methods are kept in two separate lists, so neither has places to take from the other; T-M4-23 and 24 stay as they are |

Existing tests that had to change, because a request for a chat under delete now waits: U2-67 (`ui2_delete/c_held.rs`) and T-POL3-76, 77 (`pol3/e_race.rs`) let go of the delete while the request waits. T-POL3-76 deletes by hand and expects `unknownChat` alone; T-POL3-77 takes either winner; U2-67 expects `unknownChat` only once the record is gone. T-M4-136 (`m4/s_static.rs`) follows the list of secrets to `workspaces.rs`.


One test showed a gap that is repaired now: `t426_08_by_hand_beside_an_unused_one` (T-426-08 a).
