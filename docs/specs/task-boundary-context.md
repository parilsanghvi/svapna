# Spec: shorten earlier tasks at a task boundary, with a handoff note

**Decided by Paril, 7 Dec 2026** (thread "V1 feedback", [options doc](https://claude.ai/artifact/VezNh46KFyALvMan6tkEoE), asks 5 and 6: deterministic stubs for earlier tasks when a new task starts, no model call; the finish summary plus the changed files as the next task's starting note). Amends P1.5 C3 and thinking-level TH13 (prefix stability, CB6), and narrows the wake-loop line "older turns are summarised in place" (the chat-limit fallback stays deferred; P1.4 C5 is unchanged). Spilling big results within a task (ask 7) is a later package. Base: origin/main c9b01d4. Tests come from the separate test agent.

## Why

In Paril's 7 Dec chat, task 2 started with 36k tokens of history, most of it file contents task 1 had written and that sat on disk. Every later call re-sent them. Gemini rejects a request whose current-turn tool calls lost their thought signatures, and its "turn" runs from the user's last message, so only earlier tasks can be shortened safely; that boundary is also where a new user message usually arrives after a pause.

## What gets shortened (CB)

- **CB1 Earlier tasks.** When the context builder (crates/agent/src/history.rs, context.rs) builds a request, every history entry stored before the current task's opening `userMessage` (the task's `requestSeq`, P1.4 T1) belongs to an earlier task. Entries from the current task are sent exactly as today. Nothing stored changes: records stay append-only and the chat store keeps the full text; only what is sent changes.
- **CB2 Tool-call arguments.** In earlier tasks' model turns, each of these argument values is replaced by a stub string when the value alone is over 500 estimated tokens (P1.3 V12, over its UTF-8 bytes); every other argument, the part's order, its `callId` and its provider data (thought signature) are kept byte for byte:
  - `write_file.content`
  - `edit_file.oldString` and `edit_file.newString`
  - `run_shell.command` (heredoc file writes)
- **CB3 Tool results.** In earlier tasks, a tool result whose model copy is over 500 estimated tokens (P1.3 V12, over the serialised `functionResponse`) is replaced by a stub result with the same `callId`, `name` and outcome. Results at or under 500 are sent as today.
- **CB4 Stub text.** Arguments: `[shortened by svapna: <display>, from an earlier task. Read the file if you need its current text.]` (for `run_shell.command`: `[shortened by svapna: a long command from an earlier task, <display>.]`). Results: `[shortened by svapna: <display>, from an earlier task. Run or read it again if you need it.]`. `<display>` is the stored `toolResult.display` for that call ("wrote src/ui-html.js (961 lines)"); when there is none, the tool's name. Both stubs start with the fixed prefix `[shortened by svapna:` so the model and tests can recognise them.
- **CB5 Never shortened:** user messages, model text parts, harness notes, layer 1 re-asks, `finish_task` calls and results, and anything in the current task.

## Prefix stability (CB6, amends P1.5 C3 and TH13)

- **CB6** C3 holds between two consecutive model calls of the same task. Between the last call of one task and the first call of the next, call n+1's `contents` equals call n's with CB2 to CB4 applied to the task that just ended, then the new entries. Since shortening depends only on records and the task boundary, every request of task k+1 sends earlier tasks identically, and task k+2 changes only task k+1's entries, so tasks before k+1 keep their prefix on svapna's side (whether Gemini serves that partial prefix from its cache is measured in CK1, not assumed). The first request of an existing chat after this package ships changes earlier tasks once, a one-time cache reset per chat, as TH13's first call did.
- **CB7** The C5 history budget is checked on the shortened request (`estimate_history` over what is sent). A task that stays open (ended `waiting` and continued, P2.5 O1, or stopped and continued, F4) is one task, so nothing in it is shortened until it is closed; shortening big results inside a running task is the later spill package.

## Handoff note (CH)

- **CH1** When a task is closed by `finish_task`, svapna stores a `harnessNote` of kind `handoff` at the same point P2.5 Q7 stores its notes: right after the terminal `taskState finished`, under the same write lock, before the run's claim is released and so before any bring-back records (P2.8); a new `chat.send` can't land between them. Text: `[svapna harness note, not from the user] The previous task is finished. Its summary is in your finish_task call above. Files it changed: <paths>. File contents and long results from earlier tasks are shortened in this history; read a file again before you rely on it.` `<paths>` are the task record's `files[]` in record order, each path JSON-quoted, with ` (deleted)` after a deleted one, separated by ", "; after 50 paths, `and N more`. For no changes, `Files it changed: none.`
- **CH2** Mark done, Close task and Discard keep P2.5 Q7's `closed` and `discarded` notes unchanged and store no handoff note; earlier tasks are still shortened (CB1), and the prompt line (CP1) tells the model so.
- **CH3** The note is stored once. If a crash falls between `taskFinished` and the note, repair adds it exactly once, as P2.5 C7 does for `closed`, but only for a task whose open record has a `systemPromptVersion` that ships this package or later, so chats closed before the upgrade get no note at daemon start.
- **CH4** The window does not show the `handoff` note (the task-end divider and the closing summary already say it): app/src/model/chat.ts's `harnessNote` case adds no row for kind `handoff`, where today an unknown kind falls through to showing the note's text. It is a `user`-role text part to the model like every harness note (P1.4 H1, P2.5 R1) and never counts as user-typed text.
- **CH5 Wire.** `HarnessNoteKind` (crates/protocol/src/chat.rs) gains `handoff`; `PROTOCOL_VERSION` goes up by one (8 if nothing else takes it first), and the app adds no row for `handoff`; every other kind, known or not, shows as today. Every new wire name is listed in the PR.

## Prompt (CP)

- **CP1** The system prompt's "Finishing a task" section gains one bullet: `- After a task is finished, file contents and long results from earlier tasks are shortened. Read a file again before you edit it or rely on it.` This is part of the prompt version that ships with this package (5 if prompt v4 merges first).

## Build-time check (needs Paril's key, about 3 calls)

- **CK1** One live request to gemini-4-hydrogen with two tasks of history where the first task has a stubbed `write_file.content`, a stubbed `edit_file`, a stubbed result and a turn of parallel calls, with its thought signatures kept: the request is accepted (no 400), and the model reads the file when asked about its content. Results go in docs/versions.md and the PR. Also record, as an observation only, `cachedInputTokens` on the first call of a third task. If Gemini refuses it, this goes back to Paril with the evidence before any merge.

## Must nots

- **CN1** No new store, folder, config key or tool. No model call to summarise.
- **CN2** Never touch the current task's entries or any provider data (thought signatures).
- **CN3** Dreams and the chat store see full text; only the model's request is shortened.

## Acceptance

- **CB-A1** With Paril's 7 Dec chat records, the first request of task 2 sends as stubs exactly the task 1 values over CB2's and CB3's 500-token line (8 of the 13 `write_file` contents, none of the `edit_file` strings, and the 2 `run_shell` results over it), and everything else byte-identical; the request's history estimate drops from about 36k tokens (number measured by the test, not assumed).
- **CB-A2** Two requests in the same task are prefix-identical (C3); the first request of task k+2 keeps every entry before task k+1 byte-identical to task k+1's requests.
- **CB-A3** Thought signatures and `callId`s survive stubbing byte for byte.
- **CB-A4** The handoff note is stored once per `finish_task` close, with the record's paths in order, survives restart and repair, and is never `author: user`.
- **CB-A5** A task continued after a stop (F4) or after ending `waiting` (O1) is the same task: nothing in it is shortened. Arguments and results at or under 500 tokens are never stubbed.
- **CB-A6** Mark done, Close task and Discard store only their Q7 notes, and the next task's request still shortens the closed task.

## Settled by Fable (on Paril's veto list)

The 500-token threshold, applied to arguments as well as results; `run_shell.command` stubbed too; the stub wording; earlier turns kept and stubbed rather than dropped (dropping breaks call and result pairing); the handoff stored as a `harnessNote` record, placed where Q7 stores its notes; Q7's notes unchanged; the handoff note hidden in the window; capped, quoted paths; CK1's three calls and what they cover.

FYI for Paril: only closed tasks are shortened, so one long open task gets nothing until the spill package.

## Clarifications for the test agent, 7 Dec (override earlier wording)

- **H1** The ended task's entries after its last request (for example a big write in the turn that called `finish_task`) belong to that task and are shortened at the next task.
- **H2** A string argument is measured by its raw UTF-8 bytes; any other value by its JSON bytes. A result is measured over its `functionResponse` serialised as the request sends it. A stub result keeps the shape the outcome's normal result has, with the stub text as its text.
- **H3** "and N more" reads `, and N more` after the 50th path. Paths are quoted with serde_json's string escaping (non-ASCII kept as is).
- **H4** `run_shell`'s display is already cut to 60 characters (P2.3 R1), so its stub stays short.
- **H5** Version numbers: the prompt and `PROTOCOL_VERSION` take the next free number when this merges (prompt 4 and protocol 8 on c9b01d4; if thinking-level merges first, protocol 9).
- **H6** CB-A1's counts come from CB2 and CB3, never the other way round.
