# Spec: system prompt v4, fewer model calls per task

**Decided by Paril, 7 Dec 2026** (thread "V1 feedback", [options doc](https://claude.ai/artifact/VezNh46KFyALvMan6tkEoE), ask 4; Fable settled "several, not all" and the acceptance measure, both on Paril's veto list). Amends P1.4 C2 (prompt version), P2.4 SP1, P2.5 F1 (the `finish_task` description), P2.5 F2's `notRun` text (wording only, PT2) and P2.5 PR2 with its test T-P2.5-50 (finishing "on its own in a later turn" becomes "last in the same turn"). F2's behaviour is unchanged. Revision 2 after an Opus review. Base: origin/main c9b01d4. Tests come from the separate test agent.

## Why

Paril's 7 Dec calculator chat (gemini-4-hydrogen, prompt v3, Ask mode): task 1 took 18 model calls for 26 tool calls. Thirteen new files went out over ten turns, one or two per turn, and `npm test` and `finish_task` took separate turns because v3 says to call `finish_task` "on its own", although F2 already refuses it after a failed call. Gemini 4 caches the full previous request only when a new turn adds at least 2,050 tokens (https://aistudio.google.com/docs/caching), so tiny turns also leave the prompt cache a step behind. Expected effect on that task: about 18 calls down to 11. Output tokens do not change.

## Prompt (PV)

- **PV1** `crates/agent/prompts/system.md` takes the next version number (4 if nothing else changes the prompt first; every "4" below means that number). Only the lines below change; every other line stays byte-identical.
- **PV2** "How to work" gains one bullet, right after the "Look before you act." bullet:

  ```text
  - Put calls that don't depend on each other in the same turn: read the files you need together, create several new files in one turn, and run a check alongside other work. Calls in one turn run in the order you give them. Keep a turn to a size you can finish in one answer; split a very large batch over two turns.
  ```

- **PV3** The first "Finishing a task" bullet becomes:

  ```text
  - Call `finish_task` once what the user asked for is done, including when you have answered their question. You can make it the last call of the same turn as your final check: it runs only if every earlier call in that turn succeeded, and otherwise it isn't run and you carry on.
  ```

- **PV4** The other "Finishing a task" bullets are unchanged.

## Tool text (PT)

- **PT1** The `finish_task` description that `declarations()` sends (from the struct's doc text in crates/agent/src/tools/finish_task.rs, moved out of the schema by tools/mod.rs `spec`) becomes exactly: "Ends the task once the user's request is done, including a question you have answered: svapna commits the task's changes as one commit. Don't call it to pause or to ask the user something; just reply instead. You can make it the last call of the same turn as your final check; it runs only if every earlier call in that turn succeeded." The `summary` field's description is unchanged.
- **PT2** F2's `notRun` text becomes "not run: an earlier call in this turn failed. Deal with that first, then call finish_task again." (was "... If the work is done, call finish_task again on its own."), so it no longer contradicts PV3. `NOT_RUN_FINISHING` is unchanged.
- **PT3** The tools list is part of every request, so this change resets the prompt cache once per chat at its first request after the upgrade, as any prompt version change does. Nothing else in the request body changes (P1.5 C3, TH13 hold).

## Records (PR)

- **PR1** New tasks record the new `systemPromptVersion` (P1.4 T1). Nothing else in records, protocol or UI changes; `PROTOCOL_VERSION` is unchanged.

## Must nots

- **PN1** No new tool, no call cap, no change to F2's rule or to the order calls run in (P1.4 L2).
- **PN2** No instruction to batch "all" calls: a reply cut off at the output limit ends the task `waiting` (P1.4 T2), and calls not yet complete when it was cut are lost, so very large batches waste output.

## Acceptance

- **PV-A1** The prompt parses with the new version, is LF, and the sent prompt omits the version line (P1.4 A11 holds).
- **PV-A2** `declarations()`'s `finish_task` entry has exactly PT1's description; F2's `notRun` result has exactly PT2's text.
- **PV-A3** F2 still holds with the fake provider (as T-P2.5-10 and 11): `[run_shell ok, finish_task]` closes the task; `[edit_file error, finish_task]` gives finish_task `notRun` with PT2's text and the loop continues.
- **PV-A4** T-P2.5-50 [R] is amended: the prompt and description say `finish_task` may be the last call of the same turn as the final check, and runs only if every earlier call succeeded.
- **PV-A5** (Measured, not a CI test.) One live run of the 7 Dec calculator request in a fresh empty folder, Ask mode, compared with the 7 Dec chat's records: model calls, tool calls per model call, uncached input tokens, and model time (wall time minus time a permission card waited). It needs Paril's yes for about 12 to 18 calls on his key; the numbers go in the PR. Cache hit is reported both as cached ÷ all input and as cached ÷ tokens already sent in an earlier request of the chat; Paril's 95 to 99% target applies to the second if he accepts that definition (asked 7 Dec).

## Settled by Fable (on Paril's veto list)

"Several", not "all" (PN2); the live replay as the acceptance measure (PV-A5); F2's `notRun` rewording (PT2) and the T-P2.5-50 amendment.

## Clarifications for the test agent, 7 Dec (override earlier wording)

- **H1** The new version is the next number after the base (4 on c9b01d4, where the base is 3).
- **H2** PV-A5 has no pass bar: the numbers are reported. Permission cards are answered Always allow, as on 7 Dec. Model time is the sum of `total_ms` from the `model call timing` lines; wall time runs from the task's open record to `taskFinished`, minus the time cards waited.
- **H3** A task opened under v3 and continued after the upgrade keeps 3 in its record, as with any prompt change.
- **H4** The `finish_task` description is absent from its parameters schema (tools/mod.rs moves it out).
