# Seven repairs (issues 426, 430 to 435): test cases

Test agent, 1 Jan 2027. Source: the seven issues and the task's description of what each repair must achieve. Also used: [P1.5](p1.5-resume.md), [P1.6](p1.6-app.md), [P2.2](p2.2-workspace.md), [P2.3](p2.3-shell.md), [UI-2](ui2-stage1-daemon.md), [M2](m2-memory-checker.md), [M4](m4-memory-daemon.md), [MCP1](mcp1-server-list-and-keys.md), [MCP3](mcp3-finding-and-calling.md), [D3](d3-memory-changes.md), [D4](d4-reading-chats.md), [D5](d5-debate.md), [D9](d9-waiting-list.md), [D10a](d10a-note-and-undo.md), and their cases. The cases were written before any code was read. Then they were automated against commit d2a4f03; each line that changed then says "changed after reading the code", and [the table at the end](#where-each-case-is-automated) says where each case is. The cases of 426 and 432 were written again on 2 Jan 2027, after a design review changed both repairs; those lines say "changed by the design review", and were again written before the new code was read. None of these tests has been run yet: they were written on Linux, where svapna can't be linked. "(Qn)" points to a question at the end; the case then holds my assumption.

## Where a case runs

- **[U]** unit, one crate alone. **[A]** agent, the library called directly. **[D]** daemon, over the pipe with the stand-in model. **[V]** the window's tests, with a scripted daemon.
- Dreams are off in the shipped build, so the dream cases of 432 to 434 run in a daemon whose test parts switch them on.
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

## 432 MCP keys are secrets for memory and dreams

**T-432-01 Every way into memory refuses it** [D]
- Setup: a server with MK as its key. The text holds MK inside a sentence.
- Rows: `/remember`; the preferences box with one good line and one with MK; on the Memory page create, edit, restore and group, with MK in the title, summary, hint and body; an outside change, checked and accepted.
- Expected: the same refusal as with a provider key: `secret`, or `checkFailed` with `secret` and the field, under the name `svapna key` for a key and under its own name for a header or a variable (Q7, T-432-08). The box stores nothing, its good line neither. Memory and the waiting list are as before. SWEEP(MK), and no server name, length or hash of MK either.
- Rests on: D9 W7, M2; M2 SE1 to SE3; M4 SL1, OC; MCP1 K7; T-D9-06, T-M4-133.

**T-432-02 Which servers** [D]
- Rows: a server of this project; of another project; for all projects; switched off; a service whose key goes in another header; a further ticked header; a program's ticked environment value; MK kept in three parts (over 1,200 characters).
- Expected: refused in each, also for a memory of the user scope.
- Rests on: MCP3 S3 (on or off), MCP1 K2, L2.

**T-432-03 Ordinary texts stay allowed** [D]
- Setup: a service at `https://mcp.example.com/v1/open-00000001` whose address isn't ticked; a second one whose address is; a program with the ticked argument `--workspace=ARGUMENT-1`; a ticked value of 7 characters, `staging`; an unticked environment value of 20 characters and an unticked argument.
- Rows, each remembered: with the first server alone, "open-00000001"; with all of them, "staging", "mcp.example.com", "--workspace", the name of a value in the ticked address, the unticked values.
- Expected: all are accepted (Q4).
- Control: kept keys of 7 and 8 characters: only the one of 8 is refused (P2.3 E3, MCP3 S3).
- Changed by the design review: what is ticked counts with its parts, in an argument and an address too (T-432-09 to 11). The former rule, that arguments and every piece of an address are ordinary words, is gone.
- Changed after reading the code: svapna keeps the part of an address from `?` on also without a tick (MCP1 C2, L1), so that part counts like a ticked one (Q18, T-432-14 for its plain words); the unticked address here has none. A command's output and a tool's answer have a list of their own (MCP3 S3), which this change leaves as it was, so nothing is said about them here.
- Mistakes it catches: an address is taken apart though nobody ticked it; the name before `=` counts; the host counts.

**T-432-04 A kept value can't be read** [D]
- Setup: two servers in two projects. Rows: a. the value of the other project's server can't be read now. b. a part of it is missing (Q5). c. the server list itself can't be read (Q5). d. no server at all.
- Expected: a to c: the writes of 01 are refused with `secretsUnavailable`, also when the text holds a provider key, and nothing is stored. Revert, start fresh and reading memory work. Readable again, the next write works. d: everything works as before this repair.
- Rests on: M4 SL2, D9 M5; T-M4-135.
- Changed after reading the code: b: a value that is gone for good is skipped, and the writes go on. c: an unreadable list file stops nothing while svapna's own record of it can be read; an unreadable record does.

**T-432-05 The list is made fresh** [D]
- Steps, with no restart: remember a text with MK (accepted, no server yet); add the server with MK; remember it again in other words; change the key; remember the old one; remove the server; remember it once more (Q6); restart; once more.
- Expected: accepted, then refused at once after the server was added, and until the restart; accepted after it.
- Also: one change from outside takes out two servers and the user accepts it. The first one's key can't be read at that moment; the second one's is a secret until the restart all the same.
- Rests on: M4 SL1; T-M4-134.

**T-432-06 What memory already holds blocks nothing** [D]
- Setup: a memory was saved with MK before the server was added.
- Expected: memory is `ok` at the next start. Another memory can be edited. An edit of this one that keeps MK is refused, one that takes it out is accepted.
- Rests on: M2 SE2, SE6.

**T-432-07 Dreams** [D]
- Setup: MK typed in a chat; a candidate, a benched memory and a live memory that hold MK from before.
- Expected: no request of the reading, grouping, debate or later steps holds MK. The candidate is `refused`, the benched one isn't promoted, and the live one is in "needs you" as `secret`. Nothing with MK is written to candidates, traces, notes or memory.
- With the value of any server unreadable: no request and no memory write that night, and the night goes on once it can be read.
- Rests on: D4 IN8, OUT10; D5 DB6; D3 WR9; D10a SK1.
- Changed after reading the code: "any server unreadable" means a value that can't be read right now, as in 04.

**T-432-08 A secret has the name the user gave it** [U] and [D]
- Setup: one server with a key K1 in the header `Authorization`, a further ticked header `X-Team` with K2; a program with the ticked variable `NODE_ENV` = V, a ticked argument `--token=K3` and one without a `=`; a hidden address with K4 in its path.
- Rows: the list itself; a memory text with each; a chat with the variable's value, read and sorted by a night.
- Expected: K2 goes by `X-Team`, V by `NODE_ENV`, all others by `svapna key`. A refusal says that name with the field, and a hidden text shows `[redacted:NODE_ENV]`. A part has the name of its whole. No server's name, argument name or address is in any of these. After the variable was changed or removed, its old value is still refused under its name until the restart.
- Rests on: M2 SE1, SE3; P2.3 O4; MCP1 K7.
- Changed after reading the code: a command's output keeps `svapna key` for all of them. A value that stands under two names goes by the first one seen.
- Mistakes it catches: every secret is called `svapna key`; the name and the value change places (the refusal then shows the secret); the old values lose their name; only the whole value is named.

**T-432-09 The parts of a key or a header** [U]
- Setup: the same rows once as the server's key, in the header `X-Api-Key`, and once as a further header.

| The value | Counts besides the whole | Doesn't count |
| --- | --- | --- |
| `Bearer TOKEN-aaaaaaaa`; `Whatever TOKEN-aaaaaaaa`; `Api-Token TOKEN-aaaaaaaa`, a first word of letters and hyphens | the token | the first word |
| `ApiKey-v1 TOKEN-aaaaaaaa`, a first word with a digit | the first word and the token | |
| `Digest first-00000001 second-0000002` | each word after the first | `Digest` |
| `Digest short first-00000001` | `first-00000001` | `short` (5 characters) |
| `TOKEN-aaaaaaaa`, one word | | |
| `Bearer` and a token that ends with `=` or `==` | the token as it is | |
| `session=SESSION12345; theme=dark`; `theme=dark; session=SESSION12345`; the same with no space, and with `,`; `session=SESSION12345` alone | `SESSION12345` | `session`, `dark`, and nothing with a `;` at its end |
| `Token token="abcdefgh12"`; `Digest username="someuser1", response="RESPONSE-0001"` | `abcdefgh12`; `someuser1`, `RESPONSE-0001` | `Token`, `response`, and nothing with a quote or a comma at its end |
| `Basic` and the base64 of `some-user:pass-word-01` | the base64 text, `pass-word-01` | `some-user`, which has no digit |
| the same with `:` in the password, `some-user:pass:word-01` | `pass:word-01` | `word-01` |
| the same in the URL alphabet, `-` and `_` in it, and each without its `=` | as with them | |
| `Basic` and the base64 of `APIKEY-00000001:`, and of `APIKEY-00000001:x-short` | the base64 text, `APIKEY-00000001`, which has a letter and a digit | `x-short` (7 characters) |
| the same of `APIKEY-00000001:pass-word-01` | both | |
| the same of `APIKEY-00000001`, no colon | the base64 text, `APIKEY-00000001` | |
| the same of `some-user:`, `0000-00001:x-short` and `user1:pass` | the base64 text | the user name: no digit, no letter, too short |
| `Basic` and text that isn't base64, or base64 that isn't UTF-8 | the text after `Basic` | no error, and the other servers' values are all there |

- Expected: a memory text with what counts is refused, one with what doesn't is accepted.
- Changed by the design review: this replaces "`Digest x` counts only whole" and the fixed list `Bearer`, `Basic`, `Token`. Changed again after the second review (2 Jan 2027): the first word with a digit, `name=value`, quotes, and `Basic` with the key in front of the colon; and after the third: words are parted at spaces, `;` and `,`, and a user name counts beside the password, by its letter and digit.
- Changed after reading the code: in the header `Authorization` a key loses its `Bearer ` when it is entered, so the key's rows use another header.
- Mistakes it catches: a list of known first words; the first word is left out also when it is the secret; only the last word is taken; a value is looked for with its quote or its `;` and never found; a token that ends with `=` is taken for a name; the whole `user:password` is taken and not the password; the last `:` splits; a login whose key stands in front of the colon gives nothing, or only when the password is short; an ordinary user name blocks memory; one base64 alphabet, or padding is a must; an undecodable header makes the list fail, and every write with it; the 8 characters are measured on the whole and not on the part.

**T-432-10 The parts of an argument** [U]
- Rows, each ticked:

| The argument | Counts besides the whole | Doesn't count |
| --- | --- | --- |
| `--api-key=VALUE-aaaaaa`; `api_token=VALUE-aaaaaa` | `VALUE-aaaaaa` | the name |
| `--key=a=bbbbbbbb` | `a=bbbbbbbb` | |
| `VALUE-aaaaaa`; `say TOKEN-aaaaaaaa twice` | | any word of it |
| `--api-key=short`; `--api-token=` with nothing after it | | the name, `short` |
| `Authorization: Bearer TOKEN1234567` | `TOKEN1234567` | `Authorization`, `Bearer` |
| `X-Api-Key: VALUE-aaaaaa`; `--header=X-Api-Key: VALUE-aaaaaa` | `VALUE-aaaaaa` | `X-Api-Key`, `--header` |
| `Cookie: session=SESSION12345; theme=dark` | `SESSION12345` | `session`, `dark` |
| `Authorization: Basic` and the base64 of `some-user:pass-word-01` | `pass-word-01` | `some-user`, `Authorization` |
| `Authorization:Bearer TOKEN1234567`; `X-Api-Key:VALUE-aaaaaa`; `--header=X-Api-Key:VALUE-aaaaaa`; `Cookie:session=SESSION12345`, no space | as with one | |
| `x_api_key: VALUE-aaaaaa`, with and without the space | `VALUE-aaaaaa` | `x_api_key` |
| `--password=SECRETPART: x` | `SECRETPART: x` | `SECRETPART` |
| `https://tools.example.test/open-00000001`; `C:\folders\open-00000001 first-00000001` | | any piece: a slash or a backslash follows the colon |

- Expected: all under `svapna key`, each from 8 characters on.
- Changed after the second and third review: the rows with a colon, and `--api-token=` (Q19).
- Mistakes it catches: the name counts; the split is at the last `=`; `short` counts because its whole is long enough; an argument is cut at spaces like a header; a header that a program gets as an argument is looked for only as a whole, so its token slips through; an address or a path is taken for a header.
- Not decided, no case: an argument that holds a login with no header's name, `Bearer TOKEN-aaaaaaaa` or `--auth=Bearer TOKEN-aaaaaaaa`, and one with the option and the header in one, `--header X-Api-Key: VALUE-aaaaaa`. The token alone doesn't count there.

**T-432-11 The parts of a hidden address** [U]
- Setup: a service at `https://mcp.example.com/v1/team-00000001/mcp?api_token=QUERY-aaaaaa&mode=x&flag-0000001`, once with its address ticked and once without.
- Expected: ticked, `team-00000001`, `QUERY-aaaaaa` and `flag-0000001` count alone. `v1`, `mcp`, `mode`, `x`, `api_token` and `mcp.example.com` don't. Without the tick `team-00000001` doesn't count, and `QUERY-aaaaaa` and `flag-0000001` do (Q18).
- Changed after reading the code: a `#` part is refused when an address is entered.
- Mistakes it catches: a piece that is a name and a value is only looked for together, so the value alone slips through; the name counts; one of the separators is forgotten; the host counts; the tick isn't looked at.

**T-432-12 An environment value only whole, unless it is a header** [U]
- Rows, each ticked: a. `postgres://app:pass-word-01@db/main-00001`; `name=VALUE-aaaaaa`; `Whatever TOKEN-aaaaaaaa`; `Bearer-TOKEN-aaaaaaaa first-00000001`; `token=VALUE-aaaaaa first-00000001`; `session=SESSION12345; theme=dark`; `Authorization: Bearer TOKEN-aaaaaaaa`; a value with CRLF. b. `Bearer`, `Basic` or `Token`, in any case of letters, and a token; `BASIC` and the base64 of `some-user:pass-word-01`.
- Expected: a: each counts as it is, and no part of it does. b: the whole, and the parts of T-432-09. All under the variable's own name.
- Changed after the third review: b.
- Mistakes it catches: a variable is taken apart whatever it is, so ordinary words of it block memory; a token in a variable is looked for only with its `Bearer`; the first word is only compared by its start, or in one case; a part loses the variable's name.

**T-432-13 Gone for good, or only not readable now** [U] and [D]
- Setup: three servers with a key, a variable and an argument. Rows: a. a part of the second one's value is gone for good. b. it can't be read now. c. b, and the text holds the first one's secret. d. b, with the value that can't be read belonging to an argument or an address. e. b is over.
- Expected: a: the others' values and parts all count. b to d: there is no list at all: no write and no grouping. Never a list with one value less. e: the list is whole again.
- Rests on: M2 SE3 ("It never passes a shorter list"), M4 SL2.
- Mistakes it catches: the two kinds of failure change places; a list that is shorter without a word; only keys, not parts, are checked.

**T-432-14 A plain word counts only by its name** [U] and [D]
- Decided by Paril on 2 Jan 2027 (Q18, Q20). All rows about plain words are here.
- A plain word is a value, or a part of one, of small letters only, also with accents or of another alphabet (`größenwahn`), and also with a slash in front, behind or both (`/projects/`). Everything else counts as in 08 to 12, whatever its name: `Production`, `PRODUCTION`, `production1`, `pre-production`, `pre_production`, `pre.production`, `pre production`, `/production1`, `Größenwahn`, and letters that are neither small nor capital.
- A name says that it is a secret when one of its words, parted at anything but letters and digits, ends in AUTH, AUTHORIZATION, COOKIE, CREDENTIAL, CREDENTIALS, KEY, PASS, PASSCODE, PASSPHRASE, PASSWD, PASSWORD, PWD, SECRET or TOKEN, in any case of letters, also in the plural or with a number behind.

| The name, of a variable, a header, an option and before `=` | The word `hunterhunter` |
| --- | --- |
| each ending, alone, as `DB_…` and `db-…`, in capitals, in small letters and with one capital; `apiKey`, `PGPASSWORD`, `MONKEY` (it ends so too); each ending in the plural and with a number behind, so `API_KEYS`, `API_KEY2`, `PASSWORD1`, `PASSWORD12`; `TOKEN_TYPE`, `KEY-ID`, where it is the first word | counts |
| `NODE_ENV`, `WORKSPACE`, `team`, `AUTHOR`, `KEYBOARD`, `PASSPORT`, `TOKENIZER`, `SECRETARY`, `COOKIECUTTER`, `AUTHORS`, `AUTHOR2`, `KEYBOARDS`, `NODE_ENV2` | doesn't count |

| Where the word stands | Counts | Doesn't count |
| --- | --- | --- |
| a variable `DB_PASSWORD` = `hunterhunter`; `NODE_ENV` = `production`; `DB_PASSWORD` = `hunters` (7 letters) | `hunterhunter`, under `DB_PASSWORD` | `production`, `hunters` |
| a further header `X-Auth-Token: hunterhunter`; `X-Team: production`; `X-Session-Cookie: hunterhunter` | `hunterhunter` | `production` |
| a further header's words, `X-Auth-Token: Whatever hunterhunter`; `X-Team: Whatever production` | `hunterhunter` | `production` |
| `name=value` in a further header, `X-Session-Cookie: lang=production; token=hunterhunter`; `X-Auth-Token: team=production`; `X-Team: token="hunterhunter"` | `hunterhunter` | `production`, whose own name is `lang` or `team`, not the header's |
| the server's own key, whatever its header is called | `hunterhunter` | |
| every piece of it too: `Whatever production`; `lang=production; theme=hunterhunter`; `Digest username="production"` | `production`, `hunterhunter` | |
| `name=value` after `Bearer`, `Basic` or `Token`, `Token team=production`, in the same three places as the next row | `production` | |
| `Bearer production`, `Basic production`, `Token production`, in any case of letters, in the header `X-Team`, in the variable `NODE_ENV` and in the argument `X-Team: Bearer production` | `production` | |
| the password in a `Basic` login, in the same places | `hunterhunter` | |
| arguments `--api-key=hunterhunter`, `password=hunterhunter`, `X-Api-Key: hunterhunter`, `X-Api-Key:hunterhunter`, `--header=X-Api-Key: hunterhunter`, `Cookie: token=hunterhunter`, `--db.password=hunterhunter` | `hunterhunter` | |
| arguments `--workspace=production`, `X-Team: production`, `X-Team:production`, `--header=X-Team: production`, `Cookie: lang=production` | | `production` |
| added after reading the code: `--env=DB_PASSWORD=hunterhunter`; `--env=NODE_ENV=production`; `--env=NODE_ENVIRONMENT=x` | `hunterhunter` | `production`, and no name: `DB_PASSWORD`, `NODE_ENVIRONMENT` |
| `--password`, or `--password=x`, not ticked, and then `hunterhunter` | `hunterhunter` | |
| `hunterhunter` as the first argument; after `--workspace`; after `--workspace=x`; after `--password`, `x`; after a ticked `--password`; in front of `--password` | | `hunterhunter` |
| `--password=admin:swordfish`; `--auth=admin:swordfish`; `--auth`, not ticked, and then `admin:swordfish`; `--password`, not ticked, and then `X-Team:production`, which without a space is a login too | `swordfish`; `production` | |
| added after reading the code: `--auth=me@example.com:swordfish`; `--auth`, not ticked, and then `me@example.com:swordfish`; `--env=DB_AUTH=admin:swordfish` | `swordfish` | |
| `--workspace=admin:swordfish`; `--workspace`, not ticked, and then `admin:swordfish`; `admin:swordfish` or `--header=X-Team:production` alone | | `swordfish`, `production` |
| `--env=NODE_ENV=Abc12345=zz`; `--password=SECRETPART=x` | `Abc12345=zz`; `SECRETPART` | `NODE_ENV`, `Abc12345` |
| `--password`, not ticked, and then `team=production` or `X-Team: production` | | `production`, which has a name of its own |
| a hidden address `/projects`, `/projects/`, of which nothing at all counts; `/v1/projects?production`; `?team=production` | | `projects`, `production` |
| a variable, a header and the argument `--path=…` with `/projects`, `projects/`, `/projects/` | | the word, with its slashes and without |
| a variable `DB_PASSWORD` = `/hunterhunter` | `/hunterhunter` | |
| a hidden address `?token=hunterhunter`; `?api_key=hunterhunter` | `hunterhunter` | |
| an address without the tick, `/v1/projects?team=production&token=hunterhunter` | `hunterhunter` | `projects`, `production` |

- Also: one server has `NODE_ENV` = `APP_SECRET` = `hunterhunter`: it counts, under `APP_SECRET`, in either order. After both variables are changed the old word still counts until the restart; an old `production` of `NODE_ENV` never does.
- [D]: with `NODE_ENV` = `production` and `DB_PASSWORD` = `hunterhunter` ticked, a text with "production" is remembered and one with "hunterhunter" is refused with the name `DB_PASSWORD`.
- Only the word alone is said not to count. The whole text around it isn't a plain word, so `--workspace=production` still counts as it is written.
- Mistakes it catches: the rule is in one of the places and not in the others; a name is taken from the wrong place (the header's for a `name=value`, a ticked argument, two arguments back); the name is compared as a whole or anywhere in it; capitals; a word with one capital or digit is taken for a plain one; the server's own key needs a name; the name of a harmless variable hides the same word under a telling one.
- Settled on 2 Jan 2027, after the first tests: plurals and numbers, slashes, accents, every piece of the own key, `name=value` after `Token`, and an argument before that has a `=` itself.

## 433 The cleaning after a deleted chat gets through

In every case CH1 is deleted, its words are behind the memories named, and VAL became known after they were written. "Goes through" means: the purge is taken out of `deleted.json`, `dream.status` no longer names it, and `/dream now` starts a night.

**T-433-01 A buried memory's marker has no secret** [D]
- Rows: a. a benched memory with VAL in its title. b. a ticked live memory with VAL in its title. c. a benched and a live one both, and a clean benched one. d. taken out, see below. e. VAL only in the body.
- Expected: it goes through in one commit with the chat's trailer. a to c: the marker has the id, reason (`dropped` or `userDeleted`), times and digest of today and NEUTRAL as its title. c: the two markers may have the same title, and the clean one keeps its own. e: the marker keeps its real title. SWEEP(VAL), and VAL is in no file of memory's newest commit that the cleaning wrote.
- Rests on: D10a CD1 to CD4, CD6; M2 SE3, LK6 (markers are exempt from unique titles).
- Changed after reading the code: the neutral text is `Text not kept: it held a secret`, and only the field that holds the secret gets it: a title with VAL is neutral, a clean summary stays, and the other way round.
- Changed after the first Windows run: row d was a private-key line in the title (Q9). No running svapna can have such a memory, since the start check refuses it (M2 SE2, SE4, SE6) and VAL is refused only from when it is known. That form is in `memory/tests/m2/secrets.rs`.

**T-433-02 On trial, and it can't be rewritten** [D]
- Setup: a benched memory that CH1 and CH2 both support, with enough left without CH1. VAL is in (a) its body, (b) its summary, (c) the snippet from CH2, (d) the snippet from CH1 only. (e) a clean one. (f) a benched one that the user had accepted, with VAL in its body.
- Expected: a to c, f: buried with the reason `dropped`, which isn't a rejection. Its record among the candidates goes too. The same claim said again later can be learned. d: it stays, without CH1's snippet, since what is left holds no secret. e: thinned as today, its day unchanged.
- Rests on: D10a CD1, T-D10a-39 b.
- Changed after reading the code: the claim's record is open again under a new id, so the same claim can be learned.
- Added after the first Windows run: a to c and f are buried as they were, CH1's source included, or memory's checker refuses the marker (M2 LK9) and the cleaning never goes through.

**T-433-03 A memory that only links to a buried one** [D]
- Setup: L1 is ticked. VAL is in the body of (a) a benched memory that links to L1, (b) a live memory of the user's that links to L1, (c) the index or the root that leads to L1, (d) a live memory that gets L1's child.
- Expected: it goes through. a: buried, as 02. b to d: only the link changes, and every other byte stays; none is buried, since nobody ticked it (Q11).
- Rests on: D10a CD2, MN2 (no memory goes unasked); M4 OP7.
- Changed after reading the code: a can't arise: a memory on the bench isn't written again when what it links to goes. A changed file whose only difference is its links or `updated` isn't searched for secrets.

**T-433-04 A cleaning that was stuck already** [D]
- Setup: a home with a benched and a ticked live memory, VAL in both titles, the choice in `deleted.json` and its cleaning waiting since before the start. VAL is still the key of a server after the start. A second deleted chat waits behind it.
- Expected: both go through at the next start, and the same with a cut at each of T-D10a-41's cleaning points. One commit for each chat, never two.
- Rests on: D10a CD4.

**T-433-05 What still makes it wait** [D]
- Rows: a. the list of secrets can't be read (Q10). b. memory is on hold. c. a run is in doubt. d. VAL is learned between the look at the texts and the commit.
- Expected: a to c: nothing is written, and it goes through when the cause is gone, by the same triggers as today. d: it goes through at the next try at the latest, with NEUTRAL.
- Rests on: M4 SL2, D10a CD4, T-D10a-43.

**T-433-06 Reject** [D]
- Rows: "This is wrong" on a live memory with VAL in (a) its title, (b) its summary, (c) its body only; (d) on a benched one with VAL in its title; (e) on a clean one whose child is deleted with it and has VAL in its title.
- Expected: each is rejected in one commit, `userRejected`. a, b, d: NEUTRAL for the title and the summary (Q13), the kind stays. c: title and summary as they are. e: the child's marker is neutral, `userDeleted`. The next night sends no VAL, and no line of a marker is missing from grouping.
- Rests on: D10a RJ2, D3 FM6, T-D10a-21, 22.
- Changed after reading the code: a, b, d: only the field that holds VAL is neutral.

**T-433-07 Undo last night** [D]
- Setup: the night promoted one memory and benched another, both with VAL in title or summary, and deleted a live one that holds VAL.
- Expected: the preview lists the first two under what goes, and the undo takes them away with the reason `undone` and NEUTRAL. The third stays deleted, `secret`, with no title. With the list unreadable the undo is refused with `secretsUnavailable`.
- Rests on: D10a UD2, UD4, T-D10a-33 d.
- Changed after reading the code: field by field, as in 01.

**T-433-08 What keeps today's refusal** [D]
- Rows: a. the user deletes a live memory with VAL in its title on the Memory page: refused with `secret`; after an edit of the title it works, and the marker has the new title. b. a night wants to delete such a memory by itself: it waits with `secretTitle`. c. a neutral marker is restored: refused with `secret` while VAL is one, and accepted with the old text once it isn't.
- Rests on: M2 "For other specs" (edit the title first), T-M4-115; T-D3-84; D10a RJ6.

**T-433-09 The question counts them** [D]
- Added on 2 Jan 2027, decided by Paril: what 433 takes away on top is told before.
- Setup: 02's rows. `chat.deletePreview` for CH1, before VAL is a secret and after.
- Expected: before, `goes.benched` is 0, as all six would stay without CH1. After, it is 4, the rows a to c and f, and `stays` has `tombstones`. The other counts don't change, and VAL isn't in the answer. While the secrets can't be listed it is 0 again. The delete then buries exactly as many.
- Rests on: D10a CD1, CD6, T-D10a-38.
- Mistake it catches: the question counts only what loses its last support, and more goes than it said.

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
| M4 SL1, M2 SE3, T-M4-136 | the list is no longer only a command's list: MCP's kept values join it, without the pieces a command hides |
| T-M4-134 | "the key store is read once per write" now includes the servers' values |
| T-M4-24 | a chat's delete is another method whose answer may come out of order |
| U2-67, U2-68 | a message, a subscribe or a change of mode that comes while an unused chat is being deleted keeps it while its record is there; `chat.deleted` comes before the folder goes |
| D5 GR4 | the lines are redacted, and no list means no call |
| D3 FM6, D10a CD1, CD6, RJ2, UD2 | the neutral marker; a memory on trial may be buried for a secret |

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
| Q4 | 432 | Which kept values count: whole keys and header values for certain. Also a program's ticked environment values, ticked arguments, and the kept rest of an address? And the token alone, when the kept value is `Bearer <token>` or `--token=<token>`? | Environment values yes, whole, from 8 characters on. Arguments and address rests no. The token alone isn't caught, so such a key could be remembered; I would count the part after `Bearer ` too. **Changed by the design review: everything ticked, with its parts, from 8 characters on (T-432-09 to 12)** |
| Q5 | 432 | A kept value that is broken for good (a part missing, or svapna's folder was moved), or a server list that can't be read: does memory refuse every write until the user enters the key again or repairs the list? | Yes, as "can't be read" says. The message (`secretsUnavailable`, "Try again") then doesn't say what to do. **Changed after reading the code: No: a value gone for good is skipped, and a list file that can't be read stops nothing** |
| Q6 | 432 | Does the key of a changed or removed server stay a secret until svapna restarts, as a provider key does (Claude C1 N5)? | Yes. **Settled by the code: Yes, until the restart** |
| Q7 | 432 | Which name does the refusal give? | `svapna key`, so the page says "a key saved in svapna". **Changed by the design review: a variable's or a header's own name, else `svapna key` (T-432-08)** |
| Q8 | 434 | Does grouping also hide a private-key line, which M2 refuses but the redaction list doesn't have? | No, only known values. No case |
| Q9 | 433 | Does a private-key line in a title also get the neutral marker? | Yes, since M2 refuses it in the same way. **Settled after the first Windows run: it can't arise beside a running svapna (T-433-01)** |
| Q10 | 433 | "Always gets through", but the list of secrets can't be read. | It waits, and no dream starts, as today |
| Q11 | 433 | A live memory, an index or the root holds the secret in its own text and only loses or gains a link in the cleaning. It can't be buried unasked. | The link change is let through, and the text stays. **Settled by the code: The link change goes through** |
| Q12 | 433 | The neutral wording. | One fixed text, the same for all. The cases import it. **Settled by the code: `Text not kept: it held a secret`** |
| Q13 | 433 | When only the title or only the summary holds the secret, are both neutral? A rejected claim with a fully neutral marker can't be recognised when it is said again, so it could be learned again. | Both, as the issue proposes. Keeping the clean one would protect the rejection better. **Changed after reading the code: Only the field that holds the secret** |
| Q14 | 426 | The issue asks whether the other slow methods get the same mechanism. | Only the delete. **Settled by the code: Only the delete** |
| Q15 | 426 | Is there a limit on deletes at the same time, as memory's 8 with `busy`? | No refusal. If there is a limit, the rest wait beside the loop. **Settled by the code: No limit** |
| Q16 | 426 | Does a request for the chat being deleted wait for the outcome, or is it refused at once? And may `chat.list` still show that chat meanwhile? | It waits beside the loop, in order for that chat, since the chat may be kept. The list shows it until its record is gone. **Changed by the design review: for an unused chat the request itself keeps it while its record is there; once the record is gone it is answered at once, not after the folder (T-426-10 to 14)** |
| Q17 | 426 | Does Quit wait for a delete under way, and may a newer svapna replace the daemon during one? | Quit doesn't wait beyond its 5 seconds, and the next start finishes the delete. A replace is allowed in the same way. No case for the replace |
| Q18 | 432 | svapna keeps the part of an address from `?` on without a tick. Does it count, pieces included? Then `?team=production` keeps the word "production" out of memory though nobody ticked anything. | Yes: it is kept like a secret, so it is treated as one. **Decided by Paril on 2 Jan: it counts, but for a plain word, which counts only when its name says that it is a secret** (T-432-14) |
| Q19 | 432 | A ticked argument that ends with `=`, like `--api-token=`: does the name count? | No. **Settled: only the whole counts (T-432-10)** |
| Q20 | 432 | Should a ticked value or a part that is a plain word, like "production" or "projects", count? Then no memory can hold the word. | Yes, as the code does. **Decided by Paril on 2 Jan: only when its name says so, like `DB_PASSWORD`; always as the server's own key, after `Bearer`, `Basic` or `Token`, and as a login's password** (T-432-14) |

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
| T-434-04 | `daemon/tests/d10a/tool_key.rs` | |
| T-434-05 | `dream/tests/d5/hidden.rs` | the last row, a known gap |
| T-434-06 | a, b, d: `dream/tests/d5/hidden.rs`; c: `d4_places_of_held_values` in `agent/tests/p2_3/f_output.rs` | |
| T-432-01, 04 | `daemon/tests/m4/v_tool_keys.rs`, `daemon/tests/d9/tool_keys.rs`, `mcp/tests/mcp1/n_secrets.rs` | |
| T-432-02 | `mcp/tests/mcp1/n_secrets.rs`, `daemon/tests/m4/v_tool_keys.rs` | |
| T-432-03, 05, 08, 11 | `mcp/tests/mcp1/n_secrets.rs`, `daemon/tests/d9/tool_keys.rs`; 08 also in `daemon/tests/m4/v_tool_keys.rs` and `daemon/tests/d10a/tool_key.rs` | |
| T-432-14 | `mcp/tests/mcp1/n_secrets.rs`; [D]: `daemon/tests/d9/tool_keys.rs` | |
| T-432-09, 10, 12, 13 | `mcp/tests/mcp1/n_secrets.rs`; what the daemon does without a list: T-432-04 and T-434-04 | |
| T-432-06 | `daemon/tests/m4/v_tool_keys.rs` | |
| T-432-07 | `daemon/tests/d10a/tool_key.rs`; "needs you": `daemon/tests/m4/v_tool_keys.rs` | |
| T-433-01, 03 | `daemon/tests/d10a/withheld.rs`, `memory/tests/m2/secrets.rs` | 03 a can't arise |
| T-433-02, 04, 06, 07, 09 | `daemon/tests/d10a/withheld.rs`; 02 also in `dream/tests/d10a/cleaning.rs`, on real memory with its checker | |
| T-433-05 | a, b: `daemon/tests/d10a/withheld.rs`; c: `t43_a_run_in_doubt` in `d10a/chat.rs` | d: no hold stands between the look at the texts and the commit |
| T-433-08 | a: `t115_t134` in `daemon/tests/m4/n_saves.rs`; b: T-D3-84; c: `daemon/tests/d10a/withheld.rs` | |
| T-426-01, 02, 03, 04, 06, 07 | `daemon/tests/ui2_delete/d_beside.rs`; 03 a: U2-67 | a killed daemon (07): U2-70 in `ui2_delete/a_order.rs` |
| T-426-10, 11, 13, 15, 16 | `daemon/tests/ui2_delete/e_asked.rs`; 15's rounds: U2-67, 68 in `ui2_unused/c_at_once.rs`; 16 b: U2-67 in `ui2_delete/c_held.rs`; 10 also while the copy is made: U2-67 in `ui2_delete/c_held.rs` | |
| T-426-12, 14 | `t426_03_and_04_requests_about_it` in `daemon/tests/ui2_delete/d_beside.rs` | |
| T-426-05 | the existing T-P2.2-92 to 99 and U2-65, 69, 71; `chatBusy` beside a held delete: `daemon/tests/ui2_delete/d_beside.rs` | |
| T-426-08 | a: `daemon/tests/ui2_delete/d_beside.rs`; b: with 03 | c: deletes and memory's methods are kept in two separate lists, so neither has places to take from the other; T-M4-23 and 24 stay as they are |

Existing tests that had to change, because a request for a chat under delete now waits: U2-67 (`ui2_delete/c_held.rs`) and T-POL3-76, 77 (`pol3/e_race.rs`) let go of the delete while the request waits. T-POL3-76 deletes by hand and expects `unknownChat` alone; T-POL3-77 takes either winner; U2-67 expects `unknownChat` only once the record is gone. T-M4-136 (`m4/s_static.rs`) follows the list of secrets to `workspaces.rs`.

Two tests showed gaps that are repaired now: `t05_beside_one_that_cant_be_read` (T-432-05) and `t426_08_by_hand_beside_an_unused_one` (T-426-08 a).
