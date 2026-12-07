# Prompt v4: test cases (written from the spec, before any code)

Test agent, 7 Dec. Source: `docs/specs/prompt-v4.md` (revision 2) on `claude/project-thread-7w48zk` at 6eeeca2, base origin/main c9b01d4. Also used: P1.4 (C2, T1, T2, L2, G1, A11), P1.5 C3, thinking-level TH13, P2.4 SP1, P2.5 (F1, F2, F4, PR2, Q26) and their test docs (`p1.4-agent-loop-tests.md`, `p1.5-resume-tests.md`, `p2.5-tasks-tests.md`). No code for this change was read. While checking the base prompt version, the first line of `crates/agent/prompts/system.md` on c9b01d4 was seen: it already says `version: 4` (Q1).

Paril's 7 Dec chat records (`<svapna home>\chats\01a24e2f-…\`) were read for the PV-A5 baseline numbers only (counts and token totals, no content).

Case ids are T-PV-01 to T-PV-18. "Pending Qn" points to the questions at the end; each case tests the default written there.

## Conventions

| Tag | Meaning | Runs in |
| --- | --- | --- |
| **[U]** | Unit test inside a crate (`declarations()`, the prompt parser, F2's result builder) | `cargo test` |
| **[D]** | Daemon integration on P2.5's harness: `TestDaemon`, temp `SVAPNA_HOME`, P1.4's scripted transport Tt, pipe client A with AA (every prompt answered `allowOnce`), real git | `cargo test` |
| **[DS]** | A [D] case whose temp home is seeded before start | same |
| **[S]** | Static check over repo files | `ci.ps1` |
| **[R]** | Code or text review | PR review |
| **[M]** | Measured by hand, on Paril's key | before the PR, with Paril's yes |

**Needs:** **git** and **GB** as in `p2.5-tasks-tests.md`.

**Fixtures** are P2.5's (`p2.5-tasks-tests.md`, Fixtures): R, CL(chat), Tt turns `call`, `calls([..])`, `say`, `fin(s)`, `ed`, `wr`, `sh`; REQ(n) the chat's nth model request; CLOSED(...) the C1 bundle. **BASE** = the same file or value on c9b01d4 (read by the test with `git show c9b01d4:<path>`). **NV** = the new prompt version, the integer after `version:` in the new `system.md` (expected BASE + 1, pending Q1). Every case that names "4" in the spec uses NV.

**Exact texts used in assertions:**

| What | Exact text |
| --- | --- |
| PV2 bullet | `- Put calls that don't depend on each other in the same turn: read the files you need together, create several new files in one turn, and run a check alongside other work. Calls in one turn run in the order you give them. Keep a turn to a size you can finish in one answer; split a very large batch over two turns.` |
| PV3 bullet | ``- Call `finish_task` once what the user asked for is done, including when you have answered their question. You can make it the last call of the same turn as your final check: it runs only if every earlier call in that turn succeeded, and otherwise it isn't run and you carry on.`` |
| PT1 description | `Ends the task once the user's request is done, including a question you have answered: svapna commits the task's changes as one commit. Don't call it to pause or to ask the user something; just reply instead. You can make it the last call of the same turn as your final check; it runs only if every earlier call in that turn succeeded.` |
| PT2 `notRun` | `not run: an earlier call in this turn failed. Deal with that first, then call finish_task again.` |
| `NOT_RUN_FINISHING` (unchanged) | `not run: the task was being finished` |

---

## Prompt (PV)

**T-PV-01 The prompt parses with the new version and is LF**
- Verifies: PV1, PV-A1, P1.4 C2.
- Pre: [S] + [U].
- Expected: `system.md`'s first line is exactly `version: NV` with NV = BASE's version + 1 (pending Q1); the file holds no CR byte, ends with LF and has no BOM; the prompt loader parses it and returns NV. A new task's open record carries NV (T-PV-15).

**T-PV-02 Only the two changed lines differ from base**
- Verifies: PV1, PV4.
- Pre: [S].
- Steps: diff the new `system.md` against BASE's, line by line.
- Expected: the diff is exactly: line 1 (`version:`) changed; one line added (PV2's bullet) directly after the line that starts `- Look before you act.`; one line replaced in the "Finishing a task" section (its first bullet, now PV3's text). Every other line is byte-identical, including every other "Finishing a task" bullet and their order (PV4), blank lines and trailing whitespace. No line is moved.

**T-PV-03 The batching bullet**
- Verifies: PV2, PN2.
- Pre: [S].
- Expected: the "How to work" section holds PV2's bullet byte for byte, once, immediately after the "Look before you act." bullet (no blank line between, same indent and `- ` marker as its neighbours). The string occurs nowhere else in the file.

**T-PV-04 The first "Finishing a task" bullet**
- Verifies: PV3, PV4.
- Pre: [S].
- Expected: the first bullet under the `Finishing a task:` heading is PV3's text byte for byte. BASE's first bullet text occurs nowhere in the new file. No line in the file still says to call `finish_task` "on its own".

**T-PV-05 The sent system instruction**
- Verifies: PV-A1, P1.4 A11, C2.
- Pre: [D]. A runs a chat on R; Tt: `say("hi")`.
- Expected: REQ(1)'s system instruction text equals `system.md` minus its first line (the `version:` line is not sent, nothing else is cut), holds PV2's and PV3's bullets byte for byte, and holds no CR. P1.4's existing A11 cases pass unchanged.

## Tool text (PT)

**T-PV-06 The finish_task declaration**
- Verifies: PT1, PV-A2, P2.5 F1.
- Pre: [U] over `declarations()`; [D] over REQ(1)'s `tools`.
- Expected: the `finish_task` entry's `description` is exactly PT1's text. The `summary` field's description is byte-identical to BASE's. The parameters schema is otherwise unchanged from BASE (same fields, types, required list, 1 to 2,000 character bound); the struct's doc text appears only as the declaration's description, not also inside the schema (as today, pending Q4). No other tool's entry changed (T-PV-13). The description no longer contains "on its own".

**T-PV-07 F2's notRun text after a failed earlier call**
- Verifies: PT2, PV-A2, P2.5 F2, P1.4 G1.
- Pre: [D] git, GB. AA unless a row says otherwise. The rows of T-P2.5-11 a to h (failed edit, missing read, `exit 1`, `grep` no match, timeout, denied write, layer 2 denial, an `ok` then an `error`), each `calls([<call>, fin("done")])` then `say("ok")`.
- Expected: in every row `finish_task`'s result is `notRun` with exactly PT2's text (stored model copy, display, and the `error { message }` part REQ(2) sends to Gemini, P1.4 G1); no `taskFinished`, no commit; the next model call is made and holds that text; the task stays open. Row i (control) closes. The old text ("If the work is done, call finish_task again on its own.") appears nowhere in MSG, LOG or any request.

**T-PV-08 The "being finished" text is unchanged**
- Verifies: PT2 (`NOT_RUN_FINISHING` unchanged), P2.5 F2.
- Pre: [D] git, GB. T-P2.5-12's rows a to c (calls after `finish_task` in the same turn).
- Expected: every call after `finish_task` gets `notRun` with exactly `not run: the task was being finished`; T-P2.5-12's other expectations hold unchanged.

**T-PV-09 F2 still holds with the fake provider**
- Verifies: PV-A3, P2.5 F2, F4, PN1.
- Pre: [D] git, GB. AA.
- Rows:
  a. turn 1 `calls([sh("exit 0"), fin("checked")])`.
  b. turn 1 `calls([ed(src/a.txt, nomatch, x), fin("done")])`; turn 2 `say("ok")`.
- Expected: a: CLOSED(T, agent, done, []) after exactly 1 request (no call after the close); `finish_task`'s result `ok`. b: the edit's result is `error`; `finish_task` gets `notRun` with PT2's text; REQ(2) is made and its last user content holds both results in call order (`error`, then the `notRun`); the run ends `waiting`; the task stays open (as T-P2.5-10 and 11).

**T-PV-10 The final check and finish_task share one turn**
- Verifies: PV3, PT1, PN1, P1.4 L2, P2.5 F2.
- Pre: [D] git, GB. AA.
- Steps: turn 1 `calls([wr(src/x.txt, "x\n"), wr(src/y.txt, "y\n"), sh("exit 0"), fin("added x and y")])`.
- Expected: Tt receives exactly 1 request; the four calls run in the given order (LOG's `toolCall` records and MSG's `toolResult` seqs in part order); CLOSED(T, agent, done, [src/x.txt added, src/y.txt added]) with one commit. The same with `sh("exit 1")` in third place: both writes `ok`, the command `error`, `finish_task` `notRun` with PT2's text, REQ(2) made, the task open, then a turn `calls([sh("exit 0"), fin("fixed")])` closes with the same two files.

**T-PV-11 No call cap and no reordering**
- Verifies: PN1, P1.4 L2.
- Pre: [D] git. AA.
- Steps: one turn with 30 `read_file` calls on R's files (some repeated), then `say("done")`.
- Expected: all 30 run, in order; 30 results stored and sent back in one user content in that order; no `notRun`, no error about the count. Same with 30 `write_file` calls to distinct new paths in Ask mode with AA: 30 prompts, 30 results.

**T-PV-12 Nothing else in the request changes; the cache resets once per chat**
- Verifies: PT3, P1.5 C3, TH13.
- Pre: [DS] git. **GOLDV**: the request bodies recorded once on BASE by the same test (`SVAPNA_PERF_RECORD=1`, as perf-speed's GOLD) for a seeded chat with one finished task and one task left `waiting`, and committed as a fixture.
- Steps: start on the new build with the same seeded home; send a message (continues the waiting task, P2.5 O1); the scripted turns make 3 model calls.
- Expected: request 1's body differs from what BASE would send for the same records (GOLDV's next request) only in the system instruction text and in `finish_task`'s description inside `tools`; `contents`, `generationConfig` (TH13), `toolConfig`, `safetySettings` and every other field are byte-identical. Requests 2 and 3 pass P1.5's C3 checker (as amended by TH13) against their predecessor: one cache reset per chat, at its first request after the upgrade, and none after.

**T-PV-13 No new tool**
- Verifies: PN1.
- Pre: [U].
- Expected: `declarations()` holds the same tool names, in the same order, as BASE's; every entry other than `finish_task` is byte-identical to BASE's.

## Records (PR)

**T-PV-14 Prompt changes leave records and protocol alone**
- Verifies: PR1, PT3.
- Pre: [S] + [D].
- Expected: [S] `PROTOCOL_VERSION` equals BASE's; the generated TypeScript types under `app/src/generated/` are byte-identical to BASE's; no file under `crates/protocol/` or `crates/store/` changed. [D] MSG, TASKS and LOG for T-PV-10's run hold the same record types and fields as on BASE for the same script (values aside).

**T-PV-15 New tasks record the new version; old records stay**
- Verifies: PR1, P1.4 T1.
- Pre: [D] and [DS].
- Rows: a. a new chat's first task. b. a seeded chat whose open task was opened under BASE's version (record says BASE), continued by a new message on the new build (pending Q3).
- Expected: a: the open record's `systemPromptVersion` = NV. b: no new open record (CONT); the existing record still says BASE's version (nothing is rewritten); the request sends the new prompt (T-PV-05's text). A new task opened after b's task closes records NV.

## Must nots and review

**T-PV-16 No "batch everything" instruction**
- Verifies: PN2.
- Pre: [S] + [R].
- Expected: [S] in the lines this change adds, none of "all calls", "every call", "all your calls", "as many calls as" occurs (case-insensitive). [R] the prompt asks for "several" independent calls per turn and to split a very large batch; nothing invites one maximal turn.

**T-PV-17 The prompt and the tool description agree (amended T-P2.5-50)**
- Verifies: PV-A4, PV3, PT1, PT2, P2.5 PR2.
- Pre: [R] (Paril reviews).
- Expected: the prompt and the `finish_task` description both say: call it once the request is done, including a question answered; not to pause or to ask; it may be the last call of the same turn as the final check; it runs only if every earlier call in that turn succeeded, and otherwise it isn't run and the model carries on. Nothing says to call it "on its own" or "in a later turn". PT2's text tells the model to deal with the failure, then call it again, and does not contradict PV3. The reminder and the `closed`/`discarded` rows (T-P2.5-50) are unchanged.

## Measured (PV-A5)

**T-PV-18 Live replay of the 7 Dec calculator request**
- Verifies: PV-A5, the "Why" estimate (about 18 calls down to 11).
- Pre: [M], needs Paril's yes (about 12 to 18 calls on his key). gemini-4-hydrogen, a fresh empty folder, Ask mode, default thinking level, the release build of this PR. The first message is the 7 Dec chat's first user message, copied from its record by whoever runs it (not stored in the repo). Permission cards are answered as on 7 Dec: the git init offer yes, the first command Allow once, later writes and commands Always allow (pending Q2).
- Baseline, from the 7 Dec records (task 1, `log.jsonl` `modelCall` records): 18 model calls; 26 tool calls (1.44 per model call); input 351,861 tokens, of which 299,393 cached (85.1% of all input), so 52,468 uncached; output 29,544. Model time and the second cache-hit ratio are computed by the same script from the 7 Dec records, so both sides use one method.
- Steps: run until the task closes (or stops); then run one script over both chats' `log.jsonl`, `messages.jsonl` and `tasks.jsonl`.
- Expected (reported in the PR, no CI gate; pending Q2): for task 1 of each chat: model calls; tool calls per model call; input, cached and uncached input tokens; output tokens; model time = the span from the task's `userMessage` to its terminal `taskState`, minus the sum of every `permissionAsked` to `permissionAnswered` interval (pending Q5); cache hit both as cached ÷ all input and as cached ÷ tokens already sent in an earlier request of the chat (for each call, the previous call's `inputTokens`, summed; the first call counts 0). The PR states whether the new run used fewer model calls than 18 and how many turns held two or more independent calls. Paril's 95 to 99% target is checked against the second ratio only if he accepts that definition.

---

## Tests to update

| Existing case | Amended expectation |
| --- | --- |
| T-P2.5-11 (`p2.5-tasks-tests.md`) | rows a to h: `finish_task`'s `notRun` text is PT2's, exactly `not run: an earlier call in this turn failed. Deal with that first, then call finish_task again.`; "A later turn `fin("done")` alone, after a failed turn, closes" stays, and a later turn `calls([<fixing call>, fin("done")])` also closes (T-PV-10). |
| T-P2.5-41 c | `finish_task` gets `notRun` with PT2's text (via 11). |
| T-P2.5-50 | [S] the version is BASE + 1 (pending Q1). [R] as T-PV-17: "that after a failed call it finishes with `finish_task` on its own in a later turn (F2's result text)" becomes "that it may be the last call of the same turn as the final check and runs only if every earlier call in that turn succeeded; after a failed call it deals with the failure, then calls it again". |
| P2.5's Q26 answered-questions row | Historical; no change. Any automated test holding the old `notRun` string (search the tests for "again on its own") takes PT2's text. |
| P1.5's C3 checker and TH13 | Unchanged; T-PV-12 relies on them as they stand. |

## Questions for the planner

| Q | Item | Question | Default tested | Who |
| --- | --- | --- | --- | --- |
| Q1 | PV1, P2.5-50, task-boundary CP1 | The base prompt at c9b01d4 already says `version: 4` (seen in its first line), so "4 if nothing else changes the prompt first" is already taken: this prompt is 5, and task-boundary CP1's "5 if prompt v4 merges first" becomes 6. Confirm the numbers are simply "next". | Tests assert BASE + 1, never a literal; the PR states the number. | engineering |
| Q2 | PV-A5 | Is there a pass bar for the live replay (for example "at most 13 model calls"), or is it report-only? And are cards answered as on 7 Dec (Always allow on writes), so the run matches the baseline? | Report-only; cards answered as on 7 Dec. | Paril |
| Q3 | PR1 | A task opened under the old version and continued after the upgrade keeps its old `systemPromptVersion` in TASKS while the new prompt is sent. Is that intended, given dreams may group tasks by prompt version? | Yes: records are not rewritten; the mismatch is accepted. | Paril |
| Q4 | PT1 | "moved out of the schema by tools/mod.rs `spec`": should the test assert that the description is absent from `parameters` (today's behaviour), or only that the declaration's description is exact? | Both: exact declaration description, and no copy inside `parameters`. | engineering |
| Q5 | PV-A5 | "Wall time minus time a permission card waited": wall time from which event to which? | From the task's `userMessage` to its terminal `taskState`, minus every `permissionAsked` → `permissionAnswered` interval (and init offers). | engineering |
| Q6 | PV-A5 | Paril's cache-hit definition (cached ÷ tokens already sent) was asked on 7 Dec and is open. | Both ratios reported; the target is judged only on the second if accepted. | Paril |
