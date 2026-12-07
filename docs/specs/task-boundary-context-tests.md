# Task-boundary shortening and the handoff note: test cases (written from the spec, before any code)

Test agent, 7 Dec. Source: `docs/specs/task-boundary-context.md` on `claude/project-thread-7w48zk` at 6eeeca2, base origin/main c9b01d4. Also used: P1.3 V12, P1.4 (C3, C5, T1, G1, H1, H7), P1.5 (C3, W4, W5, the C3 checker and seeded homes of `p1.5-resume-tests.md`), thinking-level TH13, P2.5 (O1, F2, F4, C1, C7, Q7, R1 and `p2.5-tasks-tests.md`'s fixtures and checks), P2.8 (W3, W5, H1), P2.6 T2 and T-P2.6-72, and prompt-v4.md (the shared final turn). No code for this change was read.

Paril's 7 Dec chat records (`<svapna home>\chats\01a24e2f-de91-7316-a9c9-524b4a1922f6\`: `messages.jsonl`, `tasks.jsonl`, `log.jsonl`) were read to compute CB-A1's expected stubs: value sizes, displays, paths and counts only. No file content or command text from them is in this document.

Case ids are T-CB-01 to T-CB-30. "Pending Qn" points to the questions at the end; each case tests the default written there.

## Conventions

| Tag | Meaning | Runs in |
| --- | --- | --- |
| **[U]** | Unit test of a pure part: the shortener over a list of history entries and a task boundary, the stub builder, the handoff text builder, the repair planner | `cargo test` |
| **[D]** | Daemon integration on P2.5's harness: `TestDaemon`, temp `SVAPNA_HOME`, Tt recording every request, pipe clients with AA, real git | `cargo test` |
| **[DS]** | A [D] case whose home is seeded before start: chats from before this package, crash images (record files cut at a chosen point, P1.5 "Seeded homes") | same |
| **[P]** | Real process: P1.5's stand-in daemon killed at a named kill point, restarted on the same home | same |
| **[C]** | vitest component test against FR (`p2.6-cards-tests.md` conventions) | `pnpm test` |
| **[S]** | Static check over repo files | `ci.ps1` |
| **[R]** | Code review | PR review |
| **[M]** | Manual, on Paril's key | build agent, before merge |

**Needs:** **git**, **GB** as in `p2.5-tasks-tests.md`.

**Fixtures and notation.** P2.5's R, CL(chat), Tt turns (`call`, `calls([..])`, `say`, `fin(s)`, `ed`, `wr`, `sh`), REQ(n), `contents(REQ)`, MSG, TASKS, LOG, CLOSED(...), CONT(t). Also:

- **EST(b)** = ceil(b ÷ 3), P1.3 V12's estimate for b bytes. "Over 500" means EST > 500, so **1,500 bytes is not over and 1,501 bytes is over**.
- **BIG(n)** = an ASCII string of exactly n UTF-8 bytes (`x` repeated, LF every 80). **WIDE(n)** = n × `é` (2n bytes).
- **ARGSTUB(display)** = `[shortened by svapna: <display>, from an earlier task. Read the file if you need its current text.]`; **CMDSTUB(display)** = `[shortened by svapna: a long command from an earlier task, <display>.]`; **RESSTUB(display)** = `[shortened by svapna: <display>, from an earlier task. Run or read it again if you need it.]`; **PFX** = `[shortened by svapna:`.
- **SIG(k)** = a fake thought signature, base64 of k fixed random bytes, set on a scripted model part's provider data (Tt replays it as Gemini would).
- **FULL(REQ)** = the request BASE (c9b01d4) builds from the same records (recorded once as GOLD, as perf-speed does, or built by BASE's context builder in a [U] case). **DIFF(a, b)** = the list of JSON paths where two request bodies differ.
- **C3+** = P1.5's C3 checker, amended by TH13 and by CB6 (see "Tests to update"): within a task, unchanged; across a task boundary, call n+1's `contents` starts with SHORT(call n's `contents` ∪ the ended task's later entries), element by element.
- **HANDOFF(paths)** = `[svapna harness note, not from the user] The previous task is finished. Its summary is in your finish_task call above. Files it changed: <paths>. File contents and long results from earlier tasks are shortened in this history; read a file again before you rely on it.`

---

## What gets shortened (CB1 to CB5)

**T-CB-01 Only entries before the current task's opening message are shortened**
- Verifies: CB1, CB2, CN2, P1.4 T1.
- Pre: [D] git. AA.
- Steps: task T1: `wr(src/big.txt, BIG(4000))`, `fin("t1")`. Message 2 opens T2: `wr(src/big2.txt, BIG(4000))`, then `say("more?")` (T2 ends `waiting`). Message 3 (continues T2): `say("ok")`.
- Expected: T2's first request: T1's `write_file.content` is ARGSTUB(`wrote src/big.txt (N lines)`) (N from the stored display); T2's message 2 and everything after it as BASE sends it. T2's later requests (after big2's write, and message 3's) send big2's content in full: the boundary is T2's open record's `requestSeq`, not the latest message (CB7). MSG, TASKS and LOG are byte-identical to what BASE stores for the same script (nothing stored changes); `chat.get` returns T1's full content.

**T-CB-02 write_file.content at the threshold**
- Verifies: CB2, CB-A5, P1.3 V12.
- Pre: [U] and [D] (the [D] rows through T1/T2 as T-CB-01).
- Rows (T1's content → in T2's request):
  a. BIG(1500) → sent in full. b. BIG(1501) → ARGSTUB. c. WIDE(750) (1,500 bytes, 750 characters) → in full. d. WIDE(751) (1,502 bytes) → ARGSTUB (bytes, not characters). e. BIG(1400) plus 200 `"` characters (1,600 raw bytes) → ARGSTUB. f. BIG(1480) with 30 LFs and no other escapable character, raw 1,480 bytes, JSON-escaped over 1,500 → in full (pending Q3: raw bytes).
- Expected: as listed; the stubbed value is a string; nothing else in the call changes (T-CB-05).

**T-CB-03 edit_file's two strings are judged one by one**
- Verifies: CB2, CB4.
- Pre: [U] + [D].
- Rows (oldString, newString): (BIG(100), BIG(2000)); (BIG(2000), BIG(100)); (BIG(2000), BIG(2000)); (BIG(1500), BIG(1500)).
- Expected: only the strings over 500 are replaced, each by ARGSTUB(the call's display, for example `edited src/a.txt (+20 −1 lines)`), the same text for both strings of one call; the fourth row is sent in full; `path` and any other argument of the call are byte-identical.

**T-CB-04 run_shell.command, and its own stub**
- Verifies: CB2, CB4.
- Pre: [U] + [D] GB.
- Rows: a heredoc write `cat > out.txt <<'EOF'` + BIG(3000) + `EOF` (one call); a 1,500-byte command; a 1,501-byte command.
- Expected: over 500: `command` is CMDSTUB(the stored display), and the stub itself is at most 500 estimated tokens (pending Q11); `description` and `timeoutSeconds` unchanged; the 1,500-byte command in full. The stub is CMDSTUB, never ARGSTUB. The result of that call is judged separately (T-CB-06).

**T-CB-05 Every other part of a shortened call is byte for byte**
- Verifies: CB2, CB-A3, CN2.
- Pre: [D]. T1's model turn is `calls([wr(a.txt, BIG(3000)), call(read_file a.txt), ed(b.txt, BIG(2000), BIG(10))])` with SIG(64) on the first call, Gemini `functionCall.id`s on all three, and a text part `Writing.` before them; results ok; then `fin("t1")`. Message 2.
- Expected: in T2's first request, T1's model content has the same number of parts in the same order; each part's `thoughtSignature`, `functionCall.id`, `name` and every argument other than `content`/`oldString` are byte-identical to FULL(REQ); the argument object's key order is unchanged; svapna's `callId` pairing (each `functionResponse` matches its call) holds. DIFF(REQ, FULL(REQ)) lists exactly `content` of call 1 and `oldString` of call 3. Other arguments never stubbed even when huge: `write_file.path` of 2,000 bytes, a `search` pattern of 3,000 bytes, a `read_file` with a 2,000-byte path (each sent in full).

**T-CB-06 Tool results over 500 become stub results**
- Verifies: CB3, CB4, CB-A5, P1.4 G1.
- Pre: [U] + [D] GB.
- Rows (T1's call → result):
  a. `read_file` of a file whose model copy makes the serialised `functionResponse` 1,500 bytes → in full; 1,501 bytes → RESSTUB (pending Q4 for the serialised form).
  b. `run_shell` printing BIG(5000), exit 0 (`ok`).
  c. `run_shell` printing BIG(5000), exit 1 (`error`).
  d. `search` with a long result; `list` of 400 entries; an `edit_file` whose result is over 500.
  e. a denied call (`error`, short) and a `notRun` (short) → in full.
- Expected: over 500: the `functionResponse` keeps the same svapna `callId` pairing, Gemini id, `name` and outcome (ok stays ok, error stays error, P1.4 G1's shapes, pending Q4) and its text is exactly RESSTUB(the stored display, for example `ran <cmd> (exit 1, 0.4 s)`); at or under 500, byte-identical to FULL(REQ).

**T-CB-07 Stub wording**
- Verifies: CB4.
- Pre: [U].
- Rows: a. display `wrote src/ui-html.js (961 lines)` → ARGSTUB = `[shortened by svapna: wrote src/ui-html.js (961 lines), from an earlier task. Read the file if you need its current text.]`. b. a call whose stored result has no `display` (a seeded record) → `<display>` is the tool's name: `[shortened by svapna: write_file, from an earlier task. Read the file if you need its current text.]`, and for a result `[shortened by svapna: run_shell, from an earlier task. Run or read it again if you need it.]`. c. a display holding `"`, `\`, a newline and non-ASCII → embedded as stored, the stub still a valid JSON string in the request. d. `run_shell` display `ran npm test (exit 1, 3.8 s)` → `[shortened by svapna: a long command from an earlier task, ran npm test (exit 1, 3.8 s).]`.
- Expected: exactly as listed; every stub starts with PFX; no stub holds any byte of the replaced value.

**T-CB-08 What is never shortened**
- Verifies: CB5, CN2.
- Pre: [D] git, GB. T1 holds, each over 500 estimated tokens: a user message of BIG(4000) (typed and pasted spans); a model text part BIG(4000); a layer 1 re-ask after a malformed turn; a `reminder` note (P2.5 R1); a resume note (P1.5 W4, via a restart mid-task); a `finish_task` call whose summary is 2,000 characters (about 2,000 bytes, over 500) and its result. T1 closed by `finish_task`, then message 2. Rows also with T1 closed by Mark done (the `closed` note) and by Discard (the `discarded` note).
- Expected: in T2's requests every item listed is byte-identical to FULL(REQ); the `closed`, `discarded` and `handoff` notes are sent in full. A `write_file` in the same turn as T1's `finish_task` is still shortened (only the `finish_task` part is exempt).

**T-CB-09 Earlier tasks however they ended**
- Verifies: CB1, CH2, CB-A6.
- Pre: [D] and [DS] git. T1 holds a BIG(3000) write; rows by how T1 ended: closed by `finish_task`; Mark done; Close task; Discard (its files are gone from the clone); a Phase 1 legacy task (P2.5 O3, ended `legacy`, seeded).
- Expected: in every row T2's first request stubs T1's content (ARGSTUB with T1's stored display) and nothing in T2.

## Prefix stability (CB6, CB7)

**T-CB-10 Within a task, C3 holds byte for byte**
- Verifies: CB6, P1.5 C3, TH13, CB-A2.
- Pre: [D] git, GB. T1 closed with big values; T2 runs 5 model calls: a parallel turn of 3 calls, a layer 1 re-ask, a Stop and continue (F4), a `waiting` end and continue (O1).
- Expected: every consecutive pair of T2's requests passes P1.5's unamended C3 checker: T1's stubs are identical in all of T2's requests (shortening depends only on records and the boundary).

**T-CB-11 Across a boundary, the next request is the previous one shortened, then the new entries**
- Verifies: CB6, CB-A2.
- Pre: [D] git, GB. T1: turn 1 `calls([wr(a.txt, BIG(3000)), sh("printf …BIG(5000)…")])`, turn 2 `calls([wr(b.txt, BIG(3000)), sh("exit 0"), fin("t1")])` (prompt v4's shared final turn). Message 2.
- Expected: let n = T1's last request (turn 2's) and n+1 = T2's first. `contents(n+1)` = SHORT(`contents(n)`) followed by: T1's turn 2 model content with b.txt's content stubbed (pending Q2), its results (the `sh` result short, `finish_task`'s in full), the handoff note (one user text part, T-CB-19), the user message. SHORT stubs a.txt's content and the 5,000-byte result; C3+ passes for (n, n+1); every other request field is byte-identical (TH13).

**T-CB-12 Task k+2 keeps everything before task k+1 identical**
- Verifies: CB6, CB-A2.
- Pre: [D] git. T1, T2, T3 each with one BIG(3000) write and a `fin`; T2 also has a 5,000-byte result.
- Expected: every request of T2 and the first request of T3 hold T1's entries byte-identical to one another; T3's first request differs from T2's last request only in T2's entries (now stubbed) and the new entries after; every T3 request sends T2's entries identically.

**T-CB-13 An existing chat changes once, at its first request after the upgrade**
- Verifies: CB6 (one-time reset), TH13.
- Pre: [DS] git. A chat recorded on BASE: T1 closed by `fin` with a BIG(3000) write, T2 left `waiting`. GOLD = BASE's request bodies for the same records.
- Steps: start on the new build; send a message (continues T2); 3 model calls.
- Expected: request 1 differs from GOLD's next request only in T1's stubbed values (and, if both packages ship together, the prompt and tools of prompt-v4's T-PV-12); T2's entries are byte-identical to GOLD; requests 2 and 3 pass C3 against their predecessor. No handoff note appears for T1 unless repair adds one (pending Q8).

**T-CB-14 The finishing turn's own entries are shortened at the next task**
- Verifies: CB6 (pending Q2), CB2, CB3.
- Pre: [U].
- Steps: a T1 whose only model turn is `calls([wr(a.txt, BIG(3000)), sh(...) with a 5,000-byte ok result, fin("t1")])` (one request, so no T1 request ever held these entries), then T2's first request.
- Expected: a.txt's content is ARGSTUB and the 5,000-byte result is RESSTUB in T2's first request, although they were never sent in full in any earlier request.

**T-CB-15 A task that stays open is never shortened**
- Verifies: CB7, CB-A5, P2.5 O1, F4, P1.5 W4.
- Pre: [D] and [P] git, GB. One task, no close: turn with BIG(3000) write and a 5,000-byte result, then the run ends: rows a. `waiting`, then a new message (CONT); b. a user Stop, then a new message; c. a daemon kill mid-task, restart and resume (P1.5); d. a message queued while the run is busy and delivered inside it (P1.6 Q5); e. a quota stop (`quotaExhausted`), then a new message.
- Expected: in every row every later request sends the write's content and the result in full; no PFX anywhere in any request; C3 holds across each continue.

**T-CB-16 The history budget is checked on what is sent**
- Verifies: CB7, P1.4 C5.
- Pre: [D] git. T1 with three BIG(30000) writes, closed; T2's message. S = EST of T2's first request's history as shortened, F = as BASE would send it (F > S).
- Rows: `context.budget_tokens.history` = S → the model is called; = S − 1 → `contextLimit`, no request; = F − 1 (≥ S) → the model is called (BASE would have stopped).
- Expected: as listed; `contextLimit` copy and records as P1.4's existing cases.

## Paril's 7 Dec chat (CB-A1)

**T-CB-17 The first request of task 2 in the 7 Dec chat**
- Verifies: CB-A1, CB2 to CB5, CB-A3.
- Pre: [U] (primary) and [DS] (secondary). **CBFIX**, a fixture committed under the agent crate's test fixtures, built once from chat `01a24e2f-…`'s `messages.jsonl` and `tasks.jsonl`: every record kept (types, seqs, ids, call ids, names, part order, outcomes, displays, paths, the `finished` record's `files`), with every user text, model text, `write_file.content`, `edit_file` string, `run_shell` command and description, and tool result output replaced by ASCII filler of **the same UTF-8 byte length** (and each result's model copy padded so its serialised length is unchanged); command text inside displays replaced by `CMD-<seq>`; thought signatures replaced by fake base64 of the same length. [S] guard: every replaced value in CBFIX consists only of the filler characters, so no text from the original chat is committed.
- Facts from the records (task 1 = seqs 1 to 127, closed by `finish_task` at 124, brought back at 127; task 2 opens at 128): task 1 has 13 `write_file` calls, 4 `edit_file` calls (8 strings), 4 `run_shell` calls, 3 `list`, 1 `read_file`, 1 `finish_task`.
- Steps: [U] build task 2's first request from CBFIX seqs 1 to 128 with task 2's `requestSeq` = 128. [DS] seed a home with CBFIX cut after seq 127 (with `tasks.jsonl` through `broughtBack`), start, send `USER-2`, and take Tt's first request.
- Expected, stubbed (10 values):
  - `write_file.content` at seqs 34 (`src/rational.js`, 6,136 bytes), 40 (`src/parser.js`, 5,617), 46 (`src/calculator.js`, 10,582), 52 (`src/openapi.js`, 19,448), 59 (`src/docs-html.js`, 6,563), 68 (`src/server.js`, 5,910), 79 (`test/calculator.test.js`, 11,000), 110 (`README.md`, 4,303), each ARGSTUB(its display, for example `wrote src/rational.js (234 lines)`).
  - results at seq 92 (`run_shell`, `error`, about 3,250 bytes serialised) and 119 (`run_shell`, `ok`, about 2,140 bytes), each RESSTUB(`ran CMD-88 (exit 1, 3.8 s)`, `ran CMD-116 (exit 0, 2.3 s)`), outcome kept.
- Expected, sent in full: the other 5 contents (seqs 18 `.gitignore` 35 bytes, 19 `package.json` 529, 28 `src/errors.js` 536, 58 `scripts/generate-schema.js` 458, 69 `src/index.js` 719); all 8 `edit_file` strings (the largest 635 bytes); all 4 commands; every other result, including `read_file` at 104 (about 390 estimated tokens) and the `edit_file` results at 99 and 108 (about 330 and 357); the `finish_task` call (122) and result (125); both user messages. DIFF(REQ, FULL(REQ)) is exactly those 10 values (pending Q1: CB-A1's prose says 13 contents and 4 edit strings).
- Expected, size: the test prints EST of the history as sent and as FULL; the drop equals EST(the replaced values' serialised bytes) − EST(the stubs') within ±2 (about 25k estimated tokens: about 75k bytes of values replaced by about 1.3k bytes of stubs). For reference, Gemini counted 35,980 input tokens for the original request (its `modelCall` record); the test does not assert against that number.
- [DS] variant: as [U], plus whatever repair adds (pending Q8): if repair appends a handoff note for task 1, it is the last entry before `USER-2`, with HANDOFF of the 14 paths (T-CB-18 row a).

**T-CB-18 The same chat, continued and then closed**
- Verifies: CB7, CB1, CB3 on real sizes.
- Pre: [U] over CBFIX (all 171 records: task 2 ended `stopped quotaExhausted`, still open).
- Rows: a. a new message continues task 2 (O1/F4); b. task 2 then closed (Mark done) and message 3 opens task 3.
- Expected: a: task 1 stubbed exactly as T-CB-17; task 2 in full, including `src/ui-html.js`'s 33,686-byte content (seq 137) and its large `read_file` results (134, 135). b: additionally task 2's content at seq 137 (ARGSTUB `wrote src/ui-html.js (961 lines)`) and 4 results: `read_file` at 134 and 135, `edit_file` at 163 (about 565 estimated tokens, RESSTUB `edited test/calculator.test.js (+27 −5 lines)`) and `run_shell` at 167; task 2's 18 `edit_file` strings (largest 1,056 bytes) and the `edit_file` result at 150 (about 410) in full; the Mark done `closed` note in full; no handoff note for task 2 (CH2).

## Handoff note (CH)

**T-CB-19 The handoff note's text and paths**
- Verifies: CH1, CB-A4.
- Pre: [U] (text builder over a `finished` record) + [D] git (rows b to e end to end).
- Rows (the task record's `files[]` → `<paths>`):
  a. the 7 Dec task 1 record (14 files, all `added`, including `openapi.json`, which a command wrote) → `".gitignore", "README.md", "openapi.json", "package.json", "scripts/generate-schema.js", "src/calculator.js", "src/docs-html.js", "src/errors.js", "src/index.js", "src/openapi.js", "src/parser.js", "src/rational.js", "src/server.js", "test/calculator.test.js"` (record order).
  b. `src/a.txt` modified, `src/old.txt` deleted, `src/new.txt` added → `"src/a.txt", "src/old.txt" (deleted), "src/new.txt"`.
  c. no changes (`fin` with nothing changed) → the sentence is `Files it changed: none.`
  d. 50 files → all 50 listed, no `and`; 51 → the first 50, then `and 1 more`; 120 → the first 50, then `and 70 more` (pending Q6 for the exact join).
  e. paths `dir with space/a b.txt`, `q"uote.txt`, `back\slash.txt` (where the file system allows; otherwise [U] only), `ünï.txt`, `日本.txt` → each JSON-quoted (`"q\"uote.txt"`, `"back\\slash.txt"`; non-ASCII as raw UTF-8, pending Q7).
- Expected: the note's `text` is HANDOFF(`<paths>`) exactly, prefix included; `kind: "handoff"`; `taskId` = the closed task; no `author`; LF only.

**T-CB-20 Where the note is stored**
- Verifies: CH1, P2.5 C1, P2.8 W3, H1.
- Pre: [D] git. AA.
- Rows: a. `fin` with changes, brought back (P2.8): MSG `taskFinished`, `finish_task`'s `toolResult`, any `notRun`s after it, `taskState finished`, `taskBroughtBack`, then `harnessNote handoff`. b. as a with the bring-back held (`taskBringBackHeld changedSince`) → the note after `taskBringBackHeld`. c. a read-only chat (`midOperation`), `fin` with no changes, no bring-back → the note right after `taskState finished`. d. `fin` then, in the same turn, `wr(late.txt)` (`notRun` being finished) → the note after the `notRun` and the bring-back.
- Expected: as listed, consecutive seqs with nothing between; the note is sent to every subscriber once as a `harnessNote` event, returned by `chat.get` and on replay; it is stored before the next message's run start; no model call follows the close (F4: Tt request count unchanged by the note).

**T-CB-21 User closes keep Q7's notes and store no handoff**
- Verifies: CH2, CB-A6, P2.5 Q7.
- Pre: [D] git. A task with a BIG(3000) write; rows Mark done, Close task, Discard; each followed by message 2.
- Expected: MSG holds exactly the Q7 note (`closed` or `discarded`, text unchanged from T-P2.5-16) and no `handoff` note; T2's first request stubs T1's content and sends the Q7 note in full.

**T-CB-22 Stored once; repair adds it once**
- Verifies: CH3, CB-A4, P2.5 C7, P2.8 W5.
- Pre: [DS] crash images and [P] kill points, git. A task closed by `fin` with changes. Cut points (new kill points named for [P]): a. after `taskFinished`, before its mirror record; b. after `finish_task`'s `toolResult`; c. after `taskState finished`; d. after `bringBackStarted` (tasks.jsonl), before `broughtBack`; e. after `taskBroughtBack`, before the note; f. after the note. Control: g. before `taskFinished` (task still open).
- Expected: after restart: a to e: repair completes C1 and P2.8's steps as their own tests say, then MSG holds exactly one `handoff` note for the task, after the bring-back records; f: nothing added; g: no note (the task is open; closing it later stores one). A second restart changes nothing in any row (idempotent). The note's text equals T-CB-19's for the record's files. A user close cut at the same points never gains a `handoff` note.

**T-CB-23 The note in the model's history**
- Verifies: CH4, CB-A4, P1.4 H1, P1.5 W5, CB5.
- Pre: [D] git. T1 closed by `fin`, a restart, then message 2.
- Expected: T2's first request holds the note as a `user`-role text part with exactly its stored text, as its own content (W5: never merged into the user message or the `finish_task` response content), between T1's last content and the user message; it is sent in full (CB5). The record has no `author` field and no `spans`; nothing counts it as user-typed text: `chat.list`'s chat title or preview (if any), the composer's last-message recall (if any) and the P2.5 R1 reminder condition ignore it.

**T-CB-24 The window shows nothing for a handoff note**
- Verifies: CH4, CH5, P2.6 T2.
- Pre: [C]. T-P2.6-72's rows plus: `harnessNote { kind: "handoff", text: HANDOFF(…) }` after a `taskEnd`; and a kind the app does not know, `kind: "laterKind"` (pending Q9).
- Expected: `handoff` adds no row: DROWS are the same with and without it; its text ("not from the user", "File contents and long results") is nowhere in the DOM; no console error. The reminder, `closed`, `discarded` and no-kind rows are as T-P2.6-72. `laterKind`: the app does not crash or drop later events; it renders the note's text as today (pending Q9).

**T-CB-25 Wire names and protocol version**
- Verifies: CH5.
- Pre: [S] + [D].
- Expected: [S] `HarnessNoteKind` serialises `handoff` as `"handoff"`; `PROTOCOL_VERSION` is BASE's plus one (pending Q10); the generated TypeScript `HarnessNoteKind` includes `"handoff"`; the PR lists every new wire name. [D] a client on BASE's protocol gets -32003 at `daemon.hello` (as T-P2.5-49); `chat.get` and replay carry `kind: "handoff"`.

## Prompt (CP)

**T-CB-26 The prompt bullet**
- Verifies: CP1.
- Pre: [S] + [R].
- Expected: [S] the "Finishing a task" section holds, once, `- After a task is finished, file contents and long results from earlier tasks are shortened. Read a file again before you edit it or rely on it.`; the version is BASE's plus one (pending Q10); every other line equal to BASE's. [R] Paril reviews the wording with prompt v4's bullets.

## Must nots

**T-CB-27 No new store, config, tool or model call**
- Verifies: CN1.
- Pre: [S] + [D].
- Expected: [S] no new config key in the config schema, no new folder or file name under the svapna home in code or docs, `declarations()` unchanged by this package. [D] after T-CB-11's run, the home's file tree has the same set of names (by pattern) as BASE's run of the same script; Tt received exactly one request per model turn (no summarising call at the boundary); LOG has no extra `modelCall`.

**T-CB-28 Stored and shown text stays full**
- Verifies: CN3, CB1, CN2.
- Pre: [D] + [C].
- Expected: after T-CB-11's run: `messages.jsonl` holds T1's full values (equal byte for byte to a BASE run's); `chat.get` returns them; `chat.toolResult` for T1's 5,000-byte result returns the full model copy; in the window (FR fed those events), expanding T1's write line shows the full content argument; no PFX in any stored record or event. [R] dreams read records, not requests.

## Build-time check (CK1)

**T-CB-29 Gemini accepts a shortened history**
- Verifies: CK1.
- Pre: [M], Paril's key, about 3 calls, gemini-4-hydrogen. A chat built through svapna (or a seeded home) where task 1 has a stubbed `write_file.content`, a stubbed `edit_file` string, a stubbed result and a turn of parallel calls whose thought signatures are kept; task 1 closed by `fin`; task 2 asks a question about the stubbed file's content; then task 2 closed and task 3 opened with one message.
- Expected: no 400 on any request; in task 2 the model calls `read_file` on the stubbed file before answering; on task 3's first call `cachedInputTokens` is recorded as an observation (no pass mark). Results (accepted or the error body, the read, the cached count) go in `docs/versions.md` and the PR. A refusal stops the merge and goes to Paril with the evidence.

## Review

**T-CB-30 Review items**
- [R] Shortening is a pure function of stored records and the current task's `requestSeq`: no clock, config, counter or memory of earlier requests.
- [R] Provider data (thought signatures, Gemini ids) is copied, never rebuilt.
- [R] The 500 threshold uses P1.3 V12's estimate, one constant, used for both arguments and results.
- [R] Repair's planner handles the `handoff` note as C7 handles `closed` (one place, keyed on stored records).

---

## Tests to update

| Existing case or check | Amended expectation |
| --- | --- |
| P1.5's **C3 checker** (`p1.5-resume-tests.md`, Conventions) | Becomes C3+: for a pair of consecutive requests in the same task, unchanged; for a pair across a task boundary (call n+1 is the first of a new task), `contents(n+1)` starts with SHORT(`contents(n)` plus the ended task's entries stored after call n), element by element. Pairs whose earlier tasks hold no value over 500 estimated tokens still pass byte for byte. |
| T-P1.5-68 to 71 | Unchanged (within one task); any variant that crosses a close with a value over 500 uses C3+. |
| TH13's "level change between tasks" case (thinking-level) | Checks `generationConfig` as before and `contents` with C3+. |
| P2.5's **CLOSED** check, step 1 (`p2.5-tasks-tests.md`) | For `by: agent`, after `taskState finished` and after the close's P2.8 records, MSG holds exactly one `harnessNote { taskId: t, kind: "handoff", text: HANDOFF(files) }`. |
| T-P2.5-16 row a | "no note" becomes: exactly one `handoff` note (T-CB-19 text) after `taskState finished` and the bring-back records, before message 2's run start; still no `closed` note. The closing line "never for a `fin` close" applies to `closed`/`discarded` only. |
| T-P2.5-10 | MSG after the close also holds the `handoff` note; Tt still received exactly 2 requests. |
| T-P2.5-49 | Historical (protocol 6); T-CB-25 covers the new kind and version. |
| T-P2.6-72 | Adds a `handoff` row: no row shown (T-CB-24). |
| P2.8's order checks (`p2.8-bring-back-tests.md`, BROUGHT and the cases that check MSG order after a `fin` close) | A `handoff` note follows `taskBroughtBack` or `taskBringBackHeld` for agent closes; checks that assert nothing follows them in MSG leave it out, as they already leave out P2.8 records in P2.5's world. |
| P1.4's `contextLimit` cases | Unchanged (single task); T-CB-16 adds the shortened budget. |

## Questions for the planner

| Q | Item | Question | Default tested | Who |
| --- | --- | --- | --- | --- |
| Q1 | CB-A1 vs CB2 | **Contradiction.** CB-A1 says task 2's first request sends "task 1's 13 `write_file` contents and 4 `edit_file` strings as stubs", but with CB2's 500-token threshold only 8 of the 13 contents are over 500 (5 are 35 to 719 bytes) and none of task 1's 8 `edit_file` strings is (the largest is 635 bytes). Which wins: the threshold (8 + 0 stubs), or the acceptance text (stub every `write_file`/`edit_file` value of an earlier task)? | CB2's threshold: 8 contents, 0 edit strings, 0 commands, 2 results (T-CB-17). | Paril |
| Q2 | CB6 | "call n+1's `contents` equals call n's with CB2 to CB4 applied to the task that just ended, then the new entries": the ended task's own entries stored after call n (its final model turn and results, which under prompt v4 may hold a big write or test output) are "new entries". Are they shortened too? | Yes: every entry before the new task's `requestSeq` is shortened (T-CB-11, T-CB-14). | engineering |
| Q3 | CB2 | "over 500 estimated tokens (P1.3 V12, over its UTF-8 bytes)" for an argument: the raw string's bytes, or its JSON-escaped form as sent? | Raw string bytes (T-CB-02 f). | engineering |
| Q4 | CB3 | "the serialised `functionResponse`": which serialisation (the part object as sent, with Gemini's id, `name` and `response`, compact)? And the stub result's shape: the original result's shape for its outcome (P1.4 G1) with only its text replaced by the stub? | The part as sent, compact JSON, Gemini id included; the stub keeps the outcome's shape. | engineering |
| Q5 | CB2 | A listed argument whose value is not a string (a malformed call's array or object) over 500: stubbed? | No: only string values are replaced. | engineering |
| Q6 | CH1 | "after 50 paths, `and N more`": the exact join. | `…, "p50", and N more.`; 1 extra gives `and 1 more`. | engineering |
| Q7 | CH1 | "each path JSON-quoted": non-ASCII raw or `\u` escaped? | Raw UTF-8; `"`, `\` and control characters escaped (serde_json's default). | engineering |
| Q8 | CH3 | A chat from before this package whose last task was closed by `finish_task` looks to repair exactly like a crash between `taskFinished` and the note. Does repair add a `handoff` note to such old chats at first start? Closes followed by later records cannot gain one (append-only). | Yes, once, only when the close is the chat's last record group; never in the middle of history. | Paril |
| Q9 | CH4, CH5 | CH4 says today an unknown kind falls through to showing the note's text; CH5 says "the app ignores a harness note kind it doesn't show". Do unknown future kinds now become hidden, or only `handoff`? | Only `handoff` is hidden; other unknown kinds show their text as today, without crashing. | engineering |
| Q10 | CH5, CP1 | Version numbers: the base prompt is already `version: 4` (prompt-v4-tests Q1), so CP1's "5 if prompt v4 merges first" would be 6; `PROTOCOL_VERSION` "8 if nothing else takes it first" collides with thinking-level TH9's same wording. | Both are BASE + 1 at merge; tests never assert a literal. | engineering |
| Q11 | CB4 | The `run_shell` stub embeds the stored display, which itself names the command. Is that display bounded, so the stub of a long heredoc stays short? | Assumed bounded by P1.4's display rule; T-CB-04 asserts the stub is at most 500 estimated tokens. | engineering |
