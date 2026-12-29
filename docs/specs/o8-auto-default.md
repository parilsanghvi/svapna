# Spec O8: the Auto project default and the notice bump

**Status:** Fable- and Antigravity-reviewed; Paril answered every open item 18 Dec by accepting the recommendations (PR content not yet reviewed by him). Planner draft (base f1cf7fc). Fable's rulings are under "Settled by the reviewer", on Paril's veto list. The three items only Paril can decide are under "Decided by Paril (18 Dec)" (`O8-P1` to `O8-P3`); the recommended answers written in are now his decisions. Plain "Qn" means Paril's calls of 11 Dec.

**Package:** O8 of V2.3 (issue #138), in the [package plan](../plans/v2.3-packages.md) of 11 Dec. **Decided design:** [onboarding-and-gates.md](../deep-dives/onboarding-and-gates.md) section 3, "What V2.3 needs from V2.2"; Paril's calls Q4 and Q8 (a); the reviewer's settled items S2 and S26 (Paril, no veto, 11 Dec); [auto-mode.md](../deep-dives/auto-mode.md) "The mode", as PR 171 and PR 172 amended it (the notice items, with the install and checks merged into one bullet, and "Project default"). **Builds on:** O1 (`defaultMode` C3, H2, H5, I1, Y3, O1-Q10), A3 (M1 to M7, D1, D3), A4 (M2, M3, N2 to N4, I2, X8), P2.4 M1 and M2, P1.4 M1, P2.2 W1, P1.5 M3.

Auto is released: `AUTO_RELEASED = true` (`crates/protocol/src/auto.rs`; Paril, 11 Dec). So release builds report availability `on`, and the plan's line "the Auto default works in dev builds only" is out of date. A1 to A4 are merged (`PROTOCOL_VERSION` 9).

## What this package delivers

- A new chat starts in its project's default mode: Ask, Accept edits or Auto (Q4). It takes Auto only when A3 M7's checks pass. A lasting cause gives degraded Auto, not Ask (S26). A config held for acknowledgement gives Ask (S2).
- `AUTO_NOTICE_VERSION` goes from 1 to 2, once. The notice text in `app/src/model/copy.ts` gains one item: the project's install and checks run without asking and without the judge (Q8). Its closing paragraph stops saying svapna measured the judge (Paril, 18 Dec, O8-P2). The constant, the text and the text's pinned hash change in one PR (A4 N4).
- The spec and doc amendments A3 M1, A3 M3 and A4 N2 (plan, O0-D), plus those the plan missed (E4 to E7).

O8 adds no method, notification, wire field or store.

## Where it lives

- `crates/protocol/src/auto.rs`: the constant. `app/src/generated/AutoConstants.ts` is regenerated (P1.1 P2, P1.0's freshness check).
- `app/src/model/copy.ts`: `AUTO_NOTICE`. `app/src/tests/a4-mode.test.tsx`: `NOTICE_SHA256` and T-A4-15's and T-A4-16's text checks.
- `crates/daemon/src/conn.rs` (`chat_create`, the new-chat path; P1.4 M1) and `crates/daemon/src/auto.rs` (M7's predicate, today `check_auto`, which takes a chat id; O8 needs it for a project id). The `modeChanged` append follows `chats::set_mode` in `crates/daemon/src/chats.rs`. The plan's O8 Touches line, which names only `chats.rs`, is corrected so (Fable, 18 Dec; Paril may veto).
- The project config is read through O1's `ProjectConfigBook::view` (O1 I1), in `svapna-agent`.

## The new chat's mode (F)

- **F1 When.** In `chat.create` (P1.4 M1), after `Store::create_chat` writes the chat's meta, and before the answer is sent and the workspace starts (P2.2 W1). The new chat is not visible to any connection until F3 is decided and F5's record is written or has failed: `chat.list` leaves it out, and a method naming it fails as for an unknown chat. Today `Store::list_chats` lists a chat once its folder holds `meta.json`, so the daemon hides the chat while it is being created, for example in a set of chats in creation that `chat.list` and the chat lookup check. So no other connection can see the chat in Ask, send to it, or take seq 1 before the record (Antigravity finding, Fable 18 Dec; Paril may veto). No notification names the chat either (`chat.stateChanged` or any other push) until F3 is decided and F5's record is written or has failed (test agent's question, Fable 18 Dec; Paril may veto).
- **F2 Inputs.** The chat's kind: normal, or onboarding (O7); normal until O7 lands. O1 I1's `state`, `exists`, `current.defaultMode` and `acknowledged.defaultMode` for the chat's project. Availability (A3 M6). The project's acknowledged notice version (A3 M4, M8).
- **F3 Decision,** in order:
  0. An onboarding chat (O7): Ask, with no record and no R2 line (F12) (Antigravity finding, Fable 18 Dec; Paril may veto).
  1. The config is `changedOutside` or `unreadable`: Ask, whatever `defaultMode` says (S2; O1 H5). This covers an Accept edits default too.
  2. No config file (`exists: false`): `defaultMode` is its default, Ask (O1 C3, C9).
  3. `defaultMode` is `ask` or `acceptEdits`: that mode.
  4. `defaultMode` is `auto`: Auto when availability is not `off` and the project acknowledged the current `AUTO_NOTICE_VERSION`. This is the predicate `chat.setMode` applies (A3 M7), shared, not copied. Otherwise Ask, as `chat.setMode` would refuse it (S26; deep dive 3). The fallback is never Accept edits.
- **F4 Lasting causes.** `elevated`, `powershellOnly` and `noClone` don't change F3's answer. The chat starts in Auto and A3 D1 makes it act as Ask, with A4 I2's indicator (S26; auto-mode.md "Project default"). A chat still preparing has no cause yet (A3 D1). `chat.autoDegraded` goes out when the workspace leaves `preparing` (A3 D3), after the `chat.create` answer, never at creation. `noticeChanged` can't hold at creation, since F3.4 needs the current version.
- **F5 How it is stored** (Fable, 18 Dec; Paril may veto). For `acceptEdits` or `auto`, one `modeChanged { mode }` record (P2.4 M2) is the chat's first record, at seq 1. It is appended under the chat's write lock, the hub's mode is set and the event published, as `chat.setMode` does. No A3 D3 refresh runs at creation: a preparing chat has no cause, so it would send nothing or send too early (F4) (Antigravity finding, Fable 18 Dec; Paril may veto). For `ask`, nothing is written: a chat with no `modeChanged` is Ask (P2.4 M1), so an Ask chat's records stay byte-identical to today's.
- **F6 No race, nothing drawn.** The record comes before the chat is visible (F1) and before the `chat.create` answer, so no `chat.list`, `chat.send`, `chat.setMode` or `chat.subscribe` on any connection can see or name the chat before its mode is set. The run reads the mode from the records (`crates/agent/src/tail.rs`), and the app's `modeAt` already treats a chat as Ask before its first `modeChanged`. The app draws nothing for any `modeChanged` before the chat's first message; the mode indicator already shows the mode (Fable, 18 Dec; one predicate, Antigravity finding, Fable 18 Dec; Paril may veto). Today the app already draws no line for any `modeChanged`: `app/src/model/chat.ts` keeps them only for `modeAt`. So PR2 changes no app behaviour; it updates `modeAt`'s comment (which cites A3 M1's "before the first, ask") in `app/src/model/chat.ts`, adds O8-A3's app case under `app/src/tests/`, and runs the app's tests.
- **F7 Write failure** (Fable, 18 Dec; Paril may veto). If the record can't be written, the chat stays in Ask: the hub's mode stays Ask, no event is published, and `ChatInfo.mode` shows Ask. The answer still succeeds, and R2's line is written with reason `writeFailed`. This fails safe (Antigravity finding, Fable 18 Dec; Paril may veto).
- **F8 Restart.** The mode comes from the records (P1.5 M3). A chat created in Auto is in Auto after a restart; one cut off between its meta and its record is Ask.
- **F9 Only at creation.** A later change to `defaultMode`, to availability or to the acknowledgement never changes an existing chat's mode (auto-mode.md "Nothing switches a chat out of Auto by itself"; A3 M9). After a notice bump, a chat already in Auto gets `noticeChanged` and acts as Ask (A3 D1), as today.
- **F10 A silent fallback** (Fable, 18 Dec; Paril may veto). A chat whose Auto default wasn't taken shows Ask in the indicator, with no extra line. R2's diagnostics line says why. Known cost: after the bump, every project with an Auto default starts new chats in Ask, with no reason shown, until a press reaches Auto and opens the notice.
- **F11 No agent route through the daemon, once it has read the project's config.** F3 reads only the config, which only the app writes (O1 W1), and the acknowledgement, which only the app writes (A3 M4, M5). The daemon reads every acknowledgement at start and holds it (A3 M4), so an outside edit of `auto/<projectId>.json` changes nothing until restart. It reads a project's config state file when that config is first needed (O1 H2, H3), not at start, and then holds the recorded hash: after that read, an agent write to the config, even with a matching state file, makes it `changedOutside` (O1 Y3), so the next new chat starts in Ask. Both are plain files in svapna home. Code that runs as the user, such as a gate command running agent-written code with no prompt (Q8), can write `auto/<projectId>.json`, the config with `defaultMode = "auto"` and a matching state file (O1 H2). The forged config and state file take effect at once for a project whose config the daemon hasn't read since it started, and the forged acknowledgement at the next start; new chats of that project then start in Auto without the user having seen the notice (Antigravity finding, Fable 18 Dec; Paril may veto). The first read of a project's config since the daemon started is the first call of O1 I1's `view` or of a `projectConfig.*` method for it: `chat.create` (F2), a run start (O1 X5), a clone (O2 F1), a gate (O3 B4), a close (O6 I6), `onboarding.start` (O7 G2), or the app's `projectConfig.get`. Daemon start and `chat.list` read no config (test agent's question, Fable 18 Dec; Paril may veto). This is accepted as architecture section 8's same-user risk, and section 8 says so (Paril, 18 Dec, O8-P3).
- **F12 Onboarding chats** (O7) start in Ask whatever `defaultMode` says, with no record and no R2 line (F3 step 0) (Fable, 18 Dec; Paril may veto; O7 H2 agrees). PR2 exposes the chat's kind as an input of the first-mode step, tested as a unit seam; O7 passes its onboarding kind into it and adds O8-A10 (Antigravity finding, Fable 18 Dec; Paril may veto).
- **F13 Availability values.** A release build reports `on` (`AUTO_RELEASED` is true), a debug build `dev`. `off` comes only from a release build with the constant false, which no build ships now, or from the daemon's test seam (`AutoSetup::availability`). F3 treats `dev` and `on` alike.

## The notice bump (V)

- **V1 The version.** `AUTO_NOTICE_VERSION` goes from 1 to 2, once in V2.3, for both Q8 items (deep dive 3; auto-mode.md "The mode") and the measured line (Paril, 18 Dec, O8-P2).
- **V2 The text.** `AUTO_NOTICE` gains V5's item and V6's closing paragraph. The PR records the change as material (A4 N4).
- **V3 The pinned hash.** `NOTICE_SHA256` in `app/src/tests/a4-mode.test.tsx` records version 2's SHA-256 (A4 N4; T-A4-16).
- **V4 One PR.** The constant, `PROTOCOL_VERSION`'s rise (Protocol), the generated TypeScript, the text, the hash, the A4 test changes and the doc amendments (E2 to E4, E6, E7) land in one PR. Either half alone fails T-A4-16.
- **V5 The new item** (Paril, 18 Dec, O8-P1). The dialog keeps A4 N2's title, opening paragraph and first four items. One item is added, last, after "If the judge can't be reached, Auto works as Ask mode does.", following auto-mode.md's order:

  > - If this project's settings have an install command or checks, svapna runs them without asking you and without the judge, in every mode: the install whenever it makes a chat's private copy, before Auto decides anything, and the checks each time the agent says a task is done. They run your repo's code and code the agent wrote, with your rights and network access, so nothing in Auto stops them from downloading or publishing.

  The text is one for every project, so it says "if this project's settings have" rather than naming them. It states Q8's effect directly, rather than quoting an "always ask" promise the notice doesn't make (Fable, 18 Dec; Paril may veto).
- **V6 The closing paragraph** (Paril, 18 Dec, O8-P2; replaced 24 Dec, after A5's first run, by the text in A4 N2). A4 N2's "svapna measured the judge on test cases before turning Auto on. Measured is not proved: it can still let a harmful action through. Auto lowers risk; it is not a security boundary." becomes:

  > svapna hasn't measured the judge on a test set yet. Even a measured judge isn't proved: it can still let a harmful action through. Auto lowers risk; it is not a security boundary.

  The text changed again on 24 Dec, after A5's first run, without a bump (A4 N2, N4).
- **V7 What the bump does,** all existing behaviour, tested again and not rebuilt (A3 M5, M7, D1; A4 M3, I2). Every stored acknowledgement of version 1 is stale. `chat.setMode auto` gets `noticeNotAcknowledged`. A chat already in Auto shows "Auto (asks: notice changed)" and acts as Ask until the new notice is accepted. The next press that would reach Auto opens the notice. New chats with an Auto default start in Ask until then (F3.4).
- **V8 Unchanged.** No dev-build line (A4 N3, reworded by E6). The dialog, its buttons and its flow (A4 N1, M3 to M5).

## Spec amendments (E)

Each rides with the PR that changes the behaviour (plan, O0-D; Fable, 18 Dec; Paril may veto). O8 edits these lines when its PRs are built; this draft doesn't touch them.

- **E1 A3 M1** (PR2). "A new chat still starts in `ask` (auto-mode.md 'The mode': no project default in V1)" becomes: "A new chat starts in its project's default mode, as O8 F3 says: Ask with no config, while the config is held, or when M7's checks fail; degraded Auto for D1's lasting causes."
- **E2 A3 M3** (PR1). A fifth item: "the project's clone-time install and its checks run without asking and without the judge, in every mode, so nothing in Auto stops them from downloading or publishing (V2.3 Q8)". The sentence "V1 leaves out the clone-time install line" goes.
- **E3 A4 N2** (PR1). The draft becomes the approved V5 and V6 text. Its source line becomes "auto-mode.md 'The mode', all five items".
- **E4 A4 A4-A4** (PR1). (The closing paragraph's wording here is replaced by A4 N2 and N3 as of 24 Dec.) "the notice has no install line" becomes "the notice has the install-and-checks item". T-A4-15's `not.toMatch(/install|onboarding|when svapna creates/i)` changes with it. With V6, the required string "Measured is not proved" becomes "Even a measured judge isn't proved", and T-A4-16's `replace("Measured", "measured")` probe uses another word of the text (Paril, 18 Dec, O8-P2).
- **E5 P2.4 M1** (PR2). "A new chat starts in `ask`" gains "(since V2.3, the project's default mode, O8 F3)" (Fable, 18 Dec; Paril may veto).
- **E6 A3 M6 and A4 M2** (PR1). (The closing paragraph's wording here is replaced by A4 N2 and N3 as of 24 Dec.) Their lines saying `AUTO_RELEASED` defaults to `false` and waits on A5 gain: "Paril released Auto on 11 Dec, ahead of A5; the constant is true" (Fable, 18 Dec; Paril may veto). With V6, A4 N3's reason "a dev-build line would contradict the measured line above" becomes "no dev-build line is added, because the closing paragraph already says in every build that the judge is unmeasured" (Paril, 18 Dec, O8-P2; reason, Antigravity finding, Fable 18 Dec; Paril may veto).
- **E7 auto-mode.md, architecture.md and the deep dive** (PR1, with V6; Paril, 18 Dec, O8-P2). auto-mode.md's threat table row "Measured against a labelled set before ship (below)" and "Proving the judge"'s "svapna calls the judge measured, never proved" gain a note that until A5 runs the judge is unmeasured and the notice says so. Architecture section 8's "measured against a labelled set before ship and described as measured, never proved" gains the same note. The deep dive's stale "What V2.3 needs from V2.2", Order note ("`AUTO_RELEASED` stays false and the Auto default works only in dev builds") is marked superseded by Paril's release of 11 Dec (Antigravity finding, Fable 18 Dec; Paril may veto). **E7b, with F11** (PR2; Paril, 18 Dec, O8-P3): architecture section 8's same-user risk gains that forged files in svapna home (an acknowledgement, a config with an Auto default and a matching state file) make new chats start in Auto, at once for a project whose config the daemon hasn't read since it started, else after a restart.

## Protocol

- No new method, notification, field, error or record type. The relay's allow-list and latest-only keys are unchanged.
- `AUTO_NOTICE_VERSION`'s value changes; the generated `AutoConstants.ts` follows.
- `modeChanged` at seq 1 is an existing shape (P2.4 M2). `ChatInfo.mode` and the subscribe replay carry it as they do today.
- `PROTOCOL_VERSION` goes up by one in PR1, with `AUTO_NOTICE_VERSION`: 9 to 10, or the next number at merge, once for the stack if PR1 stacks with other protocol PRs (plan, "Order") (Antigravity finding, Fable 18 Dec, reversing Fable's O8-Q7; Paril may veto). The daemon keeps running when the window closes (architecture section 2), so a new app can meet an old daemon. Without the rise the handshake succeeds, and the old daemon keeps existing Auto chats fully in Auto under the version 1 notice, since its check finds them current; an old app with a new daemon skips the notice for a project that acknowledged version 1. With it, a mismatched app and daemon fail at the hello (P1.1 H1). `staleNotice` at acknowledge stays as a second guard, with A4's copy-list line ("This window and svapna's background service are from different versions").

## Records

- **R1** A `modeChanged` record at seq 1 for a chat that starts in Accept edits or Auto (F5). None for Ask.
- **R2** One diagnostics line (P1.1 L5) for each new chat whose default wasn't taken: chat id, project id, the default, the mode it started in, and the reason (`configHeld`, `configUnreadable`, `autoUnavailable`, `noticeNotAcknowledged` or `writeFailed`). Never config content (O1 R2). Exactly when (Antigravity finding, Fable 18 Dec; Paril may veto):
  - "The default" is read from the acknowledged values (O1 I1 `acknowledged.defaultMode`), or `unknown` when nothing is acknowledged; never from a file the user hasn't accepted.
  - An onboarding chat writes no line (F3 step 0).
  - For any other chat, a held config (`changedOutside` or `unreadable`) always writes its line, `configHeld` or `configUnreadable`, whatever the default.
  - Otherwise a line is written only for an Auto default that fell back to Ask (`autoUnavailable`, `noticeNotAcknowledged`) and for F7 (`writeFailed`).
  - When availability is `off` and the notice is also not acknowledged, the reason is the one `chat.setMode` returns, in A3 M7's order: `autoUnavailable`.
  - The bullet order and the last two rules: (test agent's question, Fable 18 Dec; Paril may veto).
- **R3** No new stored data.

## PR split and order

Two PRs (Fable, 18 Dec; Paril may veto; the plan allows the split, O8 "If the default-mode part runs late").

- **PR1 Bump and copy.** V1 to V4 with E2 to E4, E6 and E7. It needs nothing from O1, and A3 and A4 are merged. It is the first V2.3 code PR (Fable, 18 Dec; Paril may veto). It is not free to merge yet: it waits for Paril's approval of V5 (O8-P1) and V6 (O8-P2). The gated behaviour waits behind it: a clone-time install in an Auto chat (O2's Auto path; until then O2 U4 answers `autoPending`) and a check in an Auto chat (O3's Auto branch; until then O3 PR4 runs no check in an Auto chat). Each lands after PR1, or in one stack with it merged together, so no commit on main runs an install or a check in an Auto chat without the bump (plan, "The notice before Auto paths"; Antigravity finding, Fable 18 Dec; Paril may veto). No release build is cut from main until PR1 has merged, because the shipped notice makes a false claim (Fable, 18 Dec; Paril may veto); this adds to the plan's "no release build between steps 2 and 4". Size S.
- **PR2 The new chat's mode.** F, R1, R2, E1, E5 and E7b, plus the app comment and test in F6. It needs O1 PR1 (`ProjectConfigBook`, I1), and it merges after PR1, or main would start chats in Auto under the version 1 notice (Antigravity finding, Fable 18 Dec; Paril may veto). Size S.
- Tests follow development-process.md "Testing": a separate test agent writes the cases from this spec; new or touched targets run CI-like on Paril's PC before any push; the app's vitest harness for PR1 and PR2. Every test is $0 in model calls.

## Not in O8

- Storing `defaultMode` and accepting `auto` at `set` (O1 C3, O1-Q10).
- The notice shown when Auto is picked in onboarding or settings (deep dive 3; O9a, O9b), and the knob control (O9a).
- The install and its Auto environment (O2). The gate's Auto branch, S19 and S20 (O3).
- A chat line explaining an Ask fallback (F10).
- Orchestrator children, which inherit the parent's mode (deep dive 3; not built).
- Measuring the judge (A5, postponed).

## Must nots

- **N1** A new chat never starts in Auto while availability is `off`, the project hasn't acknowledged the current notice, or the config is `changedOutside` or `unreadable` (F3; S2, S26; A3 M7).
- **N2** A failed Auto default never falls back to Accept edits (F3.4).
- **N3** A lasting cause never turns an Auto default into Ask (F4; S26).
- **N4** No existing chat's mode changes because the default, availability or acknowledgement changed (F9).
- **N5** No agent process can make a new chat start in Auto through the daemon, once the daemon has read the project's config (F11). Files forged in svapna home by code running as the user, read before that or at the next start, are the accepted same-user risk (Paril, 18 Dec, O8-P3).
- **N6** An Ask chat gets no `modeChanged` record at creation (F5).
- **N7** No commit on main runs a clone-time install or a check in an Auto chat before PR1, and no release build is cut from main before PR1 (V4; PR split).
- **N10** A new chat is never visible to a connection before its first mode is set (F1).
- **N8** The notice text never changes without its recorded hash and a version decision, and the version goes up once in V2.3 for these items (A4 N4; V1).
- **N9** No notice copy calls Auto or the judge proved, a sandbox or a guarantee, or uses "boundary" other than "not a security boundary" (A4 X8). No copy says the judge was measured until A5 has passed.

## Acceptance checks

Temporary svapna home, the daemon's test seams (`AutoSetup`), no model calls.

- **O8-A1 Matrix.** `defaultMode` (`ask`, `acceptEdits`, `auto`) by availability (`off`, `dev`, `on`) by notice (current, stale with 1 stored under 2, none) by config (`ok`, no file, `changedOutside`, `unreadable`) gives F3's mode in every cell. Among them: `auto`, `on`, current, `ok` gives Auto; `auto` with `off`, stale or none gives Ask; `acceptEdits` with `changedOutside` gives Ask; no file gives Ask.
- **O8-A2 Lasting causes.** With the elevated seam, a PowerShell-only shell, or a folder outside git (read-only workspace), an Auto default starts in Auto. No `chat.autoDegraded` goes out at creation; once the workspace leaves `preparing`, `chat.autoDegraded` carries the causes in D1's order and `ChatInfo.autoDegraded` matches. Prompts carry `stop.kind degraded`; no judge call is made.
- **O8-A3 Records.** Accept edits and Auto: exactly one `modeChanged` at seq 1, written before the `chat.create` answer; the replay shows it first; `ChatInfo.mode` matches; a `chat.send` right after the answer runs in that mode. A `chat.list` from another connection while the chat is being created doesn't list it, and a method naming it fails as for an unknown chat. The app draws no line for any `modeChanged` before the first message (also after a switch before it), and the indicator shows the mode. Ask: no record, and the transcript bytes equal today's.
- **O8-A4 Restart and failure.** A chat created in Auto is in Auto after a restart. A forced failure of the record's write gives Ask in the hub and in `ChatInfo.mode`, no published event, a successful answer and R2's line with `writeFailed`.
- **O8-A5 Only at creation.** Changing `defaultMode`, availability or the acknowledgement leaves existing chats' modes. Raising the seam's notice version puts an Auto chat into `noticeChanged`, still in Auto.
- **O8-A6 Agent route after the config is read.** After the daemon has read the project's config, an agent write to the config, allowed at its prompt, makes it `changedOutside`; so does a forged config with `defaultMode = "auto"` plus a matching state file, for a project with a config and for one with none and an acknowledged notice. The next new chat starts in Ask. An edit of `auto/<projectId>.json` while the daemon runs changes no new chat's mode.
- **O8-A7 Diagnostics.** Each case of R2 writes its line with its reason and the acknowledged default (or `unknown`); a held config always writes one; an onboarding chat writes none; no line holds config content.
- **O8-A8 Bump.** `AUTO_NOTICE_VERSION` is 2, `PROTOCOL_VERSION` is one higher, and the generated TypeScript is fresh. An app and a daemon with different `PROTOCOL_VERSION` fail at the hello. T-A4-16 passes with version 2's hash. T-A4-15 finds the new item ("install command or checks", "without the judge") and the old items. A3-A1, A4-A2 and T-A4-05 pass with version 1 stored. `autoNotice.acknowledge` with 1 gets `staleNotice`; with 2 it works.
- **O8-A9 Copy rules.** The new text holds "Auto lowers risk; it is not a security boundary" and "Auto works as Ask mode does", does not hold "svapna measured the judge", and A4's string test (P2.6 A14) passes over it.
- **O8-A10 Onboarding chat** (once O7 lands): with an Auto default, it starts in Ask.

## Contradictions and gaps in the sources

- **The notice's measured line is false.** A4 N2's shipped text says "svapna measured the judge on test cases before turning Auto on". Auto shipped ahead of A5, and auto-mode.md "Proving the judge" says "until then the judge's accuracy is unmeasured" (A5 M2, superseded). Open until Paril answers O8-P2; V6 holds the provisional fix.

## Settled by the reviewer (Fable, 18 Dec; on Paril's veto list)

- **O8-Q1 Telling the user about an Ask fallback:** (a) silent, with R2's line (F10). It adds nothing; a chat line or indicator rule would add user-visible behaviour. Veto note: after the bump, every project with an Auto default silently starts chats in Ask until someone presses to reach Auto.
- **O8-Q4 How the first mode is stored:** (a) a `modeChanged` record at seq 1; a failed write leaves Ask (F5, F7). An existing record shape; a `ChatMeta.mode` field would add a stored field and a second source of truth.
- **O8-Q5 Onboarding chats:** (a) always Ask (F12). It only removes Auto from a run with no shell or write; O7 H2 agrees.
- **O8-Q6 Amend P2.4 M1:** (a) yes, in PR2 (E5). A docs line that follows the decided Q4.
- **O8-Q7 `PROTOCOL_VERSION`:** reversed to (b), it goes up in PR1 with the notice (Protocol) (Antigravity finding, Fable 18 Dec; Paril may veto). The daemon outlives the window, so with no rise a new app meets an old daemon that keeps existing Auto chats fully in Auto under the version 1 notice; `staleNotice` stays as a second guard.
- **O8-Q8 PR shape:** (a) two PRs, bump and copy first. The plan allows the split, and PR1 must go first.
- **PR1 first:** O8's PR1 is the first V2.3 code PR; it needs nothing from O1 and waits only for Paril's copy approval.
- **No release from main before PR1:** the shipped notice makes a false safety claim; no release tag exists yet, so no user but Paril has seen it.
- **The app draws nothing for the seq-1 `modeChanged`** (F6): the indicator already shows the mode.
- **Auto's release:** Paril's release of 11 Dec is later than the plan and A3 M6, so release builds report `on`. The plan's headline and O8 Tests (`off` and `dev`), the deep dive's section 3 bullet and its "What V2.3 needs", Order, are out of date; E6 amends A3 M6 and A4 M2.
- **Q8's wording** quotes an "always ask" promise the notice doesn't make: state the effect directly, as V5 does. The final words are O8-P1.
- **The new-chat path's files:** `conn.rs` and `daemon/src/auto.rs`; the plan's Touches line is corrected.
- **Amendments the plan missed** (E4, E5): both ride with their PRs.
- **Merge order wording** (plan "before, or together with"; O3 PR4 "after, or in one stack"): one rule, no commit on main has an Auto path of O2 or O3 without the bump.
- **The order table has O8 need O1:** only PR2 needs O1.
- **Item order:** auto-mode.md as PR 172 left it, the merged item last; A4 N2's "item 3" is superseded.

Antigravity's review, as Fable triaged it (18 Dec):

- **F11, N5, O8-A6:** the guarantee holds once the daemon has read the project's config, not for its whole run, because O1 reads a project's state file on first need; O8-A6 forges config and state after that read (Antigravity finding, Fable 18 Dec; Paril may veto). O8-P3 gains this.
- **F4, F5, O8-A2:** no A3 D3 refresh at creation; `chat.autoDegraded` goes out when the workspace leaves `preparing` (Antigravity finding, Fable 18 Dec; Paril may veto).
- **F1, F6, F7:** the chat isn't visible to any connection before its mode is set; on F7 the hub stays Ask, no event is published, and the answer shows Ask (Antigravity finding, Fable 18 Dec; Paril may veto).
- **F6:** one predicate, nothing drawn for any `modeChanged` before the first message; PR2 names the app file and runs the app's tests (Antigravity finding, Fable 18 Dec; Paril may veto).
- **R2:** the default comes from the acknowledged values or `unknown`; a held config always logs; an onboarding chat never does (Antigravity finding, Fable 18 Dec; Paril may veto).
- **F2, F3, F12:** the chat's kind is an input, and an onboarding chat is F3's step 0; PR2 exposes the input and O7 passes its kind (Antigravity finding, Fable 18 Dec; Paril may veto).
- **PR2 after PR1:** otherwise main would start chats in Auto under the version 1 notice (Antigravity finding, Fable 18 Dec; Paril may veto).
- **E6, E7** (A4 N3's reason is replaced as of 24 Dec): A4 N3's reason is that the closing paragraph already says the judge is unmeasured; architecture section 8's measured claim and the deep dive's stale Order note change too (Antigravity finding, Fable 18 Dec; Paril may veto).
- **N7:** names the gated behaviour (an install or a check in an Auto chat), not PR numbers (Antigravity finding, Fable 18 Dec; Paril may veto).
- **Rejected: "earlier O2 and O3 PRs run in Auto under notice 1".** Both specs already skip Auto: O2 U4 answers `autoPending`, and O3 PR4 runs no check in an Auto chat until its PR3.

Test agent's questions, as Fable ruled them (18 Dec):

- **R2, both refusals:** availability `off` with no acknowledgement logs `autoUnavailable`, A3 M7's order (test agent's question, Fable 18 Dec; Paril may veto).
- **F1, no push:** no notification names the chat until its first mode is set (test agent's question, Fable 18 Dec; Paril may veto).
- **F11, the first read:** the first `view` or `projectConfig.*` call for the project, listed by caller; daemon start and `chat.list` read no config, so the forgery window is exact (test agent's question, Fable 18 Dec; Paril may veto).
- **R2, order:** the onboarding rule comes first; the held-config rule applies to any other chat (test agent's question, Fable 18 Dec; Paril may veto).
- **Test-only, a chat cut off between meta and record:** Ask, silently, with no R2 line (F8, F10); no spec change.

## Decided by Paril (18 Dec)

**O8-P1. The new notice item's copy and place** (was O8-Q2).

- *Part of svapna:* the Auto risk notice (A4 N2), shown before a project can use Auto.
- *Why it came up:* Q8 adds one item saying the project's install and checks run without asking and without the judge. A4 N4 pins the text to its version, so the copy must be final before the one bump.
- *Options:* (a) V5's text as one item, placed last, as auto-mode.md orders it; (b) two items, install and checks apart: plainer, but a longer notice; (c) V5's text placed after "The judge checks the command, not what it runs", since both are about code that runs.
- *Recommendation (Fable):* (a), written into V5. "Without asking you" is slightly broad: in Auto a check that runs an unknown script asks (S19), and so does a command denied earlier in the task (S20). The notice's opening paragraph already lists new and changed scripts among the fixed stops, so V5 can stay as it is. It passes A4 X8's wording rules.
- Decided: (a), V5's text as one item, placed last, Paril, 18 Dec (accepted the reviewer's recommendation)

**O8-P2. The notice says svapna measured the judge. It has not** (was O8-Q3).

- *Part of svapna:* the same notice, its closing paragraph.
- *Why it came up:* the shipped notice (version 1) says "svapna measured the judge on test cases before turning Auto on". `AUTO_RELEASED` has been true since 11 Dec, ahead of A5, and auto-mode.md says the judge's accuracy is unmeasured. The text a user accepts before turning on Auto makes a false safety claim. Fable rates it high urgency, not an emergency only because no release tag exists.
- *Options:*
  - (a) Fix it in O8's one bump, with V6's text. One new acknowledgement covers this and the install item. The text changes again when A5 passes.
  - (b) Leave it until A5 runs. The false claim stays in the shipped notice.
  - (c) Wording true before and after A5: "The judge can be wrong: it can still let a harmful action through. Auto lowers risk; it is not a security boundary." No later bump, but it doesn't say the judge is unmeasured.
  - (d) A separate fix now, as its own bump to version 2, with V2.3's item as version 3. Two acknowledgements.
- *Recommendation (Fable):* (a), written into V6. The user should be told plainly that the judge is unmeasured. With (a), E4, E6 (A4 N3) and E7 change with it.
- Decided: (a), fix it in O8's one bump with V6's text, with E4, E6 and E7 changing with it, Paril, 18 Dec (accepted the reviewer's recommendation)

**O8-P3. Unprompted code can make new chats start in Auto, after a restart or before the daemon reads the project's config** (raised by Fable; widened by the Antigravity finding, Fable 18 Dec).

- *Part of svapna:* the Auto default (F3) with the stored notice acknowledgement (A3 M4) and the config's state file (O1 H2).
- *Why it came up:* the daemon holds the acknowledgement in memory from its start, and a project's config hash once it has first read that config (O1 reads the state file on first need, not at start). After that, no agent can make a new chat start in Auto. Both are plain files in svapna home: a forged config and state file take effect at once for a project the daemon hasn't read since it started, and a forged acknowledgement at the next start (Antigravity finding, Fable 18 Dec). Since Q8, gate commands run agent-written code with no prompt in every mode. Such code can write `auto/<projectId>.json`, the config with `defaultMode = "auto"` and a matching state file. After the next daemon start every new chat of the project starts in Auto, and the user never saw the notice. Before V2.3 the same forgery only removed the notice dialog; the user still had to switch a chat to Auto by hand.
- *Options:* (a) accept it as architecture section 8's same-user risk, and say so in F11, N5 and section 8 (E7b); (b) honour an Auto default only after the user has confirmed Auto for that project once since the daemon started: a new prompt after every restart; (c) drop the Auto default from V2.3; (d) read every project's config at daemon start, which narrows the window to restarts only but changes decided O1 H2 and H3 (test agent's question, Fable 18 Dec).
- *Recommendation (Fable):* (a), written into F11, N5 and E7b. No file-based check can stop code that runs as the user, and (b) costs every user a prompt per restart.
- Decided: (a), accept it as architecture section 8's same-user risk, said in F11, N5 and section 8 (E7b), Paril, 18 Dec (accepted the reviewer's recommendation)
