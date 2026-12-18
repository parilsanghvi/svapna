# Spec O8: the Auto project default and the notice bump

**Status:** planner draft, 18 Dec 2026 (base f1cf7fc). Not reviewed. Reviewer: Opus at maximum effort (plan, O0-S). The notice copy in V5 needs Paril's approval. Open questions are `O8-Q1` to `O8-Q8`; plain "Qn" means Paril's calls of 11 Dec.

**Package:** O8 of V2.3 (issue #138), in the [package plan](../plans/v2.3-packages.md) of 11 Dec. **Decided design:** [onboarding-and-gates.md](../deep-dives/onboarding-and-gates.md) section 3, "What V2.3 needs from V2.2"; Paril's calls Q4 and Q8 (a); the reviewer's settled items S2 and S26 (Paril, no veto, 11 Dec); [auto-mode.md](../deep-dives/auto-mode.md) "The mode", as PR 171 and PR 172 amended it (the notice items, with the install and checks merged into one bullet, and "Project default"). **Builds on:** O1 (`defaultMode` C3, H5, I1, Y3, O1-Q10), A3 (M1 to M7, D1, D3), A4 (M2, M3, N2 to N4, I2, X8), P2.4 M1 and M2, P1.4 M1, P2.2 W1, P1.5 M3.

Auto is released: `AUTO_RELEASED = true` (`crates/protocol/src/auto.rs`; Paril, 11 Dec). So release builds report availability `on`, and the plan's line "the Auto default works in dev builds only" is out of date. A1 to A4 are merged (`PROTOCOL_VERSION` 9).

## What this package delivers

- A new chat starts in its project's default mode: Ask, Accept edits or Auto (Q4). It takes Auto only when A3 M7's checks pass. A lasting cause gives degraded Auto, not Ask (S26). A config held for acknowledgement gives Ask (S2).
- `AUTO_NOTICE_VERSION` goes from 1 to 2, once. The notice text in `app/src/model/copy.ts` gains one item: the project's install and checks run without asking and without the judge (Q8). The constant, the text and the text's pinned hash change in one PR (A4 N4).
- The spec amendments A3 M1, A3 M3 and A4 N2 (plan, O0-D), plus two the plan missed (E4, E5).

O8 adds no method, notification, wire field or store.

## Where it lives

- `crates/protocol/src/auto.rs`: the constant. `app/src/generated/AutoConstants.ts` is regenerated (P1.1 P2, P1.0's freshness check).
- `app/src/model/copy.ts`: `AUTO_NOTICE`. `app/src/tests/a4-mode.test.tsx`: `NOTICE_SHA256` and T-A4-15's text checks.
- `crates/daemon/src/conn.rs` (`chat_create`, the new-chat path; P1.4 M1) and `crates/daemon/src/auto.rs` (M7's predicate, today `check_auto`, which takes a chat id; O8 needs it for a project id). The `modeChanged` append follows `chats::set_mode` in `crates/daemon/src/chats.rs`.
- The project config is read through O1's `ProjectConfigBook::view` (O1 I1), in `svapna-agent`.

## The new chat's mode (F)

- **F1 When.** In `chat.create` (P1.4 M1), after `Store::create_chat` writes the chat's meta, and before the answer is sent and the workspace starts (P2.2 W1).
- **F2 Inputs.** O1 I1's `state`, `exists` and `current.defaultMode` for the chat's project. Availability (A3 M6). The project's acknowledged notice version (A3 M4, M8).
- **F3 Decision,** in order:
  1. The config is `changedOutside` or `unreadable`: Ask, whatever `defaultMode` says (S2; O1 H5). This covers an Accept edits default too.
  2. No config file (`exists: false`): `defaultMode` is its default, Ask (O1 C3, C9).
  3. `defaultMode` is `ask` or `acceptEdits`: that mode.
  4. `defaultMode` is `auto`: Auto when availability is not `off` and the project acknowledged the current `AUTO_NOTICE_VERSION`. This is the predicate `chat.setMode` applies (A3 M7), shared, not copied. Otherwise Ask, as `chat.setMode` would refuse it (S26; deep dive 3). The fallback is never Accept edits.
- **F4 Lasting causes.** `elevated`, `powershellOnly` and `noClone` don't change F3's answer. The chat starts in Auto and A3 D1 makes it act as Ask, with A4 I2's indicator (S26; auto-mode.md "Project default"). A chat still preparing has no cause yet (A3 D1); its causes follow the workspace record (A3 D3). `noticeChanged` can't hold at creation, since F3.4 needs the current version.
- **F5 How it is stored** (planner default, O8-Q4). For `acceptEdits` or `auto`, one `modeChanged { mode }` record (P2.4 M2) is the chat's first record, at seq 1. It is appended under the chat's write lock, the hub's mode is set and the event published, as `chat.setMode` does; then A3 D3's refresh runs, so `chat.autoDegraded` goes out when a cause holds. For `ask`, nothing is written: a chat with no `modeChanged` is Ask (P2.4 M1), so an Ask chat's records stay byte-identical to today's.
- **F6 No race.** The record comes before the `chat.create` answer, so no `chat.send`, `chat.setMode` or `chat.subscribe` can name the chat before its mode is set. The run reads the mode from the records (`crates/agent/src/tail.rs`), and the app's `modeAt` already treats a chat as Ask before its first `modeChanged`.
- **F7 Write failure** (planner default, O8-Q4). If the record can't be written, the chat stays in Ask, the answer still succeeds, and a diagnostics warning is written. This fails safe.
- **F8 Restart.** The mode comes from the records (P1.5 M3). A chat created in Auto is in Auto after a restart; one cut off between its meta and its record is Ask.
- **F9 Only at creation.** A later change to `defaultMode`, to availability or to the acknowledgement never changes an existing chat's mode (auto-mode.md "Nothing switches a chat out of Auto by itself"; A3 M9). After a notice bump, a chat already in Auto gets `noticeChanged` and acts as Ask (A3 D1), as today.
- **F10 A silent fallback** (planner default, O8-Q1). A chat whose Auto default wasn't taken shows Ask in the indicator, with no extra line. R2's diagnostics line says why.
- **F11 No agent route.** F3 reads only the config, which only the app writes (O1 W1), and the acknowledgement, which only the app writes (A3 M4, M5). An agent write to the config that the user allows makes it `changedOutside` (O1 Y3), so the next new chat starts in Ask.
- **F12 Onboarding chats** (O7) start in Ask whatever `defaultMode` says (planner default, O8-Q5).
- **F13 Availability values.** A release build reports `on` (`AUTO_RELEASED` is true), a debug build `dev`. `off` comes only from a release build with the constant false, which no build ships now, or from the daemon's test seam (`AutoSetup::availability`). F3 treats `dev` and `on` alike.

## The notice bump (V)

- **V1 The version.** `AUTO_NOTICE_VERSION` goes from 1 to 2, once in V2.3, for both Q8 items (deep dive 3; auto-mode.md "The mode").
- **V2 The text.** `AUTO_NOTICE` gains V5's item. The PR records the change as material (A4 N4).
- **V3 The pinned hash.** `NOTICE_SHA256` in `app/src/tests/a4-mode.test.tsx` records version 2's SHA-256 (A4 N4; T-A4-16).
- **V4 One PR.** The constant, the generated TypeScript, the text, the hash and the A4 test changes (E4) land in one PR. Either half alone fails T-A4-16.
- **V5 Proposed copy (needs Paril's approval; O8-Q2, O8-Q3).** The dialog keeps A4 N2's title, opening paragraph, first four items and closing paragraph. One item is added, last, after "If the judge can't be reached, Auto works as Ask mode does.", following auto-mode.md's order:

  > - If this project's settings have an install command or checks, svapna runs them without asking you and without the judge, in every mode: the install whenever it makes a chat's private copy, before Auto decides anything, and the checks each time the agent says a task is done. They run your repo's code and code the agent wrote, with your rights and network access, so nothing in Auto stops them from downloading or publishing.

  The text is one for every project, so it says "if this project's settings have" rather than naming them.
- **V6 What the bump does,** all existing behaviour, tested again and not rebuilt (A3 M5, M7, D1; A4 M3, I2). Every stored acknowledgement of version 1 is stale. `chat.setMode auto` gets `noticeNotAcknowledged`. A chat already in Auto shows "Auto (asks: notice changed)" and acts as Ask until the new notice is accepted. The next press that would reach Auto opens the notice. New chats with an Auto default start in Ask until then (F3.4).
- **V7 Unchanged.** No dev-build line (A4 N3). The dialog, its buttons and its flow (A4 N1, M3 to M5).

## Spec amendments (E)

Each rides with the PR that changes the behaviour (plan, O0-D). O8 edits these lines when its PRs are built; this draft doesn't touch them.

- **E1 A3 M1** (PR2). "A new chat still starts in `ask` (auto-mode.md 'The mode': no project default in V1)" becomes: "A new chat starts in its project's default mode, as O8 F3 says: Ask with no config, while the config is held, or when M7's checks fail; degraded Auto for D1's lasting causes."
- **E2 A3 M3** (PR1). A fifth item: "the project's clone-time install and its checks run without asking and without the judge, in every mode, so nothing in Auto stops them from downloading or publishing (V2.3 Q8)". The sentence "V1 leaves out the clone-time install line" goes.
- **E3 A4 N2** (PR1). The draft becomes V5's approved text. Its source line becomes "auto-mode.md 'The mode', all five items".
- **E4 A4 A4-A4** (PR1). "the notice has no install line" becomes "the notice has the install-and-checks item". T-A4-15's `not.toMatch(/install|onboarding|when svapna creates/i)` changes with it. Not in the plan's list.
- **E5 P2.4 M1** (PR2). "A new chat starts in `ask`" gains "(since V2.3, the project's default mode, O8 F3)" (planner default, O8-Q6). Not in the plan's list.

## Protocol

- No new method, notification, field, error or record type. The relay's allow-list and latest-only keys are unchanged.
- `AUTO_NOTICE_VERSION`'s value changes; the generated `AutoConstants.ts` follows.
- `modeChanged` at seq 1 is an existing shape (P2.4 M2). `ChatInfo.mode` and the subscribe replay carry it as they do today.
- `PROTOCOL_VERSION` doesn't go up for O8 (planner default, O8-Q7). An app and daemon of different builds then meet `staleNotice` at acknowledge, which A4's copy list already words ("This window and svapna's background service are from different versions").

## Records

- **R1** A `modeChanged` record at seq 1 for a chat that starts in Accept edits or Auto (F5). None for Ask.
- **R2** One diagnostics line (P1.1 L5) for each new chat whose default wasn't taken: chat id, project id, the default, the mode it started in, and the reason (`configHeld`, `configUnreadable`, `autoUnavailable` or `noticeNotAcknowledged`). Never config content (O1 R2).
- **R3** No new stored data.

## PR split and order

Two PRs (planner default, O8-Q8; the plan allows the split, O8 "If the default-mode part runs late").

- **PR1 Bump and copy.** V1 to V4 with E2 to E4. It needs only A3 and A4, which are merged, so it can merge now. It merges before O2's Auto path and before O3's PR3 (O3 PR4), or in one stack with them merged together, so no commit on main carries an Auto path of O2 or O3 without the bump (plan, "The notice before Auto paths"). Size S.
- **PR2 The new chat's mode.** F, R1, R2, E1, E5. It needs O1 PR1 (`ProjectConfigBook`, I1). Its order against PR1 doesn't matter: no release is cut between steps 2 and 4 (plan, "Order"). Size S.
- Tests follow development-process.md "Testing": a separate test agent writes the cases from this spec; new or touched targets run CI-like on Paril's PC before any push; the app's vitest harness for PR1. Every test is $0 in model calls.

## Not in O8

- Storing `defaultMode` and accepting `auto` at `set` (O1 C3, O1-Q10).
- The notice shown when Auto is picked in onboarding or settings (deep dive 3; O9a, O9b), and the knob control (O9a).
- The install and its Auto environment (O2). The gate's Auto branch, S19 and S20 (O3).
- A chat line explaining an Ask fallback (O8-Q1 (b)).
- Orchestrator children, which inherit the parent's mode (deep dive 3; not built).
- Measuring the judge (A5, postponed).

## Must nots

- **N1** A new chat never starts in Auto while availability is `off`, the project hasn't acknowledged the current notice, or the config is `changedOutside` or `unreadable` (F3; S2, S26; A3 M7).
- **N2** A failed Auto default never falls back to Accept edits (F3.4).
- **N3** A lasting cause never turns an Auto default into Ask (F4; S26).
- **N4** No existing chat's mode changes because the default, availability or acknowledgement changed (F9).
- **N5** No agent process can make a new chat start in Auto (F11).
- **N6** An Ask chat gets no `modeChanged` record at creation (F5).
- **N7** No Auto path of O2 or O3 reaches main before PR1 (V4; plan, "The notice before Auto paths").
- **N8** The notice text never changes without its recorded hash and a version decision, and the version goes up once in V2.3 for these items (A4 N4; V1).
- **N9** No notice copy calls Auto or the judge proved, a sandbox or a guarantee, or uses "boundary" other than "not a security boundary" (A4 X8).

## Acceptance checks

Temporary svapna home, the daemon's test seams (`AutoSetup`), no model calls.

- **O8-A1 Matrix.** `defaultMode` (`ask`, `acceptEdits`, `auto`) by availability (`off`, `dev`, `on`) by notice (current, stale with 1 stored under 2, none) by config (`ok`, no file, `changedOutside`, `unreadable`) gives F3's mode in every cell. Among them: `auto`, `on`, current, `ok` gives Auto; `auto` with `off`, stale or none gives Ask; `acceptEdits` with `changedOutside` gives Ask; no file gives Ask.
- **O8-A2 Lasting causes.** With the elevated seam, a PowerShell-only shell, or a folder outside git (read-only workspace), an Auto default starts in Auto; `chat.autoDegraded` carries the causes in D1's order; prompts carry `stop.kind degraded`; no judge call is made.
- **O8-A3 Records.** Accept edits and Auto: exactly one `modeChanged` at seq 1, written before the `chat.create` answer; the replay shows it first; `ChatInfo.mode` matches; a `chat.send` right after the answer runs in that mode. Ask: no record, and the transcript bytes equal today's.
- **O8-A4 Restart and failure.** A chat created in Auto is in Auto after a restart. A forced failure of the record's write gives Ask, a successful answer and a diagnostics warning.
- **O8-A5 Only at creation.** Changing `defaultMode`, availability or the acknowledgement leaves existing chats' modes. Raising the seam's notice version puts an Auto chat into `noticeChanged`, still in Auto.
- **O8-A6 Agent route.** An agent write to the config, allowed at its prompt, makes it `changedOutside`; the next new chat starts in Ask.
- **O8-A7 Diagnostics.** Each fallback writes R2's line with its reason; no line holds config content.
- **O8-A8 Bump.** `AUTO_NOTICE_VERSION` is 2 and the generated TypeScript is fresh. T-A4-16 passes with version 2's hash. T-A4-15 finds the new item ("install command or checks", "without the judge") and the old items. A3-A1, A4-A2 and T-A4-05 pass with version 1 stored. `autoNotice.acknowledge` with 1 gets `staleNotice`; with 2 it works.
- **O8-A9 Copy rules.** The new text holds "Auto lowers risk; it is not a security boundary" and "Auto works as Ask mode does", and A4's string test (P2.6 A14) passes over it.
- **O8-A10 Onboarding chat** (once O7 lands): with an Auto default, it starts in Ask.

## Contradictions and gaps in the sources

- **Auto's release.** The plan's headline and O8 Tests ("availability `off` and `dev`"), the deep dive's section 3 bullet ("A3 M6: `dev` builds now; release builds once `AUTO_RELEASED` is true, which waits on A5") and its "What V2.3 needs", Order ("`AUTO_RELEASED` stays false") are out of date. Release builds report `on`; F13 and O8-A1 cover `off`, `dev` and `on`. A3 M6 and A4 M2 still describe the constant as `false` by default and waiting on A5.
- **The notice's measured line is false.** A4 N2's shipped text says "svapna measured the judge on test cases before turning Auto on". Auto shipped ahead of A5, and auto-mode.md "Proving the judge" says "until then the judge's accuracy is unmeasured" (A5 M2, superseded). See O8-Q3.
- **Q8's wording** ("so 'publishing and downloads always ask' does not cover them") quotes a promise the notice text doesn't make. V5 states the effect directly instead.
- **The new-chat path.** The plan's O8 Touches names `chats.rs`; `chat.create` lives in `conn.rs` (`chat_create`), and M7's predicate in `daemon/src/auto.rs` (`check_auto`, by chat id).
- **Amendments the plan missed.** P2.4 M1 also says a new chat starts in Ask (E5). A4's acceptance check A4-A4 and T-A4-15 assert the notice has no install line (E4).
- **Merge order wording.** The plan says the bump merges "before, or together with" the first Auto path; O3 PR4 says O3 PR3 merges "after O8's bump-and-copy PR, or in one stack with it"; this package's brief says "before". PR1 reads them as one rule: no commit on main has an Auto path without the bump.
- **The plan's order table** has O8 need O1. Only PR2 does; PR1 needs nothing from O1.
- **Item order.** A4 N2 calls the install "item 3"; auto-mode.md after PR 172 lists the merged item last. V5 follows auto-mode.md. Its phrase "once onboarding exists" is design history, not copy.

## Open questions

- **O8-Q1 Telling the user about an Ask fallback** (F10). (a) Silent: the indicator shows Ask, and R2 logs why. No new wire or UI. Cost: after the bump, a user with an Auto default sees new chats in Ask with no reason until a press reaches Auto and opens the notice. (b) A one-line note in the new chat, such as "Started in Ask: the Auto notice changed." Clearer, but a new event or `ChatInfo` field, plus O9 copy: user-visible behaviour. (c) A click on the Ask indicator opens the notice when the project's default is Auto. A new UI rule. **Recommendation:** (a) for V2.3; (b) in O9a if Paril wants it.
- **O8-Q2 The notice item's copy and place** (V5; needs Paril's approval). (a) V5's text as one item, last, as auto-mode.md has it. (b) Two items, install and checks apart: plainer, but a longer notice. (c) V5's text placed after "The judge checks the command, not what it runs", since both are about code that runs. **Recommendation:** (a).
- **O8-Q3 The measured line.** (a) Fix it in this bump, for example: "svapna hasn't measured the judge on a test set yet. Even a measured judge isn't proved: it can still let a harmful action through. Auto lowers risk; it is not a security boundary." One bump, one new acknowledgement. A4-A4's string "Measured is not proved" and T-A4-16's `replace("Measured", ...)` probe change with it. (b) Leave it until A5 runs. The shipped notice keeps a false claim, and a later fix needs a second bump and acknowledgement. **Recommendation:** (a); wording needs Paril's approval.
- **O8-Q4 How the first mode is stored** (F5, F7). (a) A `modeChanged` record at seq 1, existing shape, read today by the run, the replay and the app's `modeAt`; a failed write leaves Ask. (b) A new `ChatMeta.mode` field: a new on-disk field and a second source of truth beside the records. **Recommendation:** (a).
- **O8-Q5 Onboarding chats** (F12). (a) Always Ask: O7's run has no shell, write or mode change, so Auto would add nothing but a judge path. (b) The project's default. O7's spec isn't written. **Recommendation:** (a), confirmed in O7's spec.
- **O8-Q6 Amend P2.4 M1 too** (E5). (a) Yes, one line in PR2. (b) Leave it, relying on A3 M1's amendment. **Recommendation:** (a).
- **O8-Q7 `PROTOCOL_VERSION`.** (a) No bump for O8: no wire shape changes, and a mismatched build meets `staleNotice` with A4's worded line. (b) A bump, so a mismatched app and daemon fail at hello instead. If PR1 stacks with O2 or O3 protocol PRs, the stack's one bump covers it either way. **Recommendation:** (a).
- **O8-Q8 PR shape.** (a) Two PRs: the bump and copy first, which can merge now and unblocks O3 PR3 and O2's Auto path; the default mode after O1 PR1. (b) One PR after O1, the plan's size S. **Recommendation:** (a).
