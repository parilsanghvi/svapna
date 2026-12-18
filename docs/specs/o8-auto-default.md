# Spec O8: the Auto project default and the notice bump

**Status:** planner draft, reviewed by Fable 18 Dec; Paril items pending (base f1cf7fc). Fable's rulings are under "Settled by the reviewer", on Paril's veto list. The three items only Paril can decide are under "For Paril" (`O8-P1` to `O8-P3`); their recommended answers are written in as provisional defaults. Plain "Qn" means Paril's calls of 11 Dec.

**Package:** O8 of V2.3 (issue #138), in the [package plan](../plans/v2.3-packages.md) of 11 Dec. **Decided design:** [onboarding-and-gates.md](../deep-dives/onboarding-and-gates.md) section 3, "What V2.3 needs from V2.2"; Paril's calls Q4 and Q8 (a); the reviewer's settled items S2 and S26 (Paril, no veto, 11 Dec); [auto-mode.md](../deep-dives/auto-mode.md) "The mode", as PR 171 and PR 172 amended it (the notice items, with the install and checks merged into one bullet, and "Project default"). **Builds on:** O1 (`defaultMode` C3, H2, H5, I1, Y3, O1-Q10), A3 (M1 to M7, D1, D3), A4 (M2, M3, N2 to N4, I2, X8), P2.4 M1 and M2, P1.4 M1, P2.2 W1, P1.5 M3.

Auto is released: `AUTO_RELEASED = true` (`crates/protocol/src/auto.rs`; Paril, 11 Dec). So release builds report availability `on`, and the plan's line "the Auto default works in dev builds only" is out of date. A1 to A4 are merged (`PROTOCOL_VERSION` 9).

## What this package delivers

- A new chat starts in its project's default mode: Ask, Accept edits or Auto (Q4). It takes Auto only when A3 M7's checks pass. A lasting cause gives degraded Auto, not Ask (S26). A config held for acknowledgement gives Ask (S2).
- `AUTO_NOTICE_VERSION` goes from 1 to 2, once. The notice text in `app/src/model/copy.ts` gains one item: the project's install and checks run without asking and without the judge (Q8). Its closing paragraph stops saying svapna measured the judge (pending Paril, O8-P2). The constant, the text and the text's pinned hash change in one PR (A4 N4).
- The spec and doc amendments A3 M1, A3 M3 and A4 N2 (plan, O0-D), plus those the plan missed (E4 to E7).

O8 adds no method, notification, wire field or store.

## Where it lives

- `crates/protocol/src/auto.rs`: the constant. `app/src/generated/AutoConstants.ts` is regenerated (P1.1 P2, P1.0's freshness check).
- `app/src/model/copy.ts`: `AUTO_NOTICE`. `app/src/tests/a4-mode.test.tsx`: `NOTICE_SHA256` and T-A4-15's and T-A4-16's text checks.
- `crates/daemon/src/conn.rs` (`chat_create`, the new-chat path; P1.4 M1) and `crates/daemon/src/auto.rs` (M7's predicate, today `check_auto`, which takes a chat id; O8 needs it for a project id). The `modeChanged` append follows `chats::set_mode` in `crates/daemon/src/chats.rs`. The plan's O8 Touches line, which names only `chats.rs`, is corrected so (Fable, 18 Dec; Paril may veto).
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
- **F5 How it is stored** (Fable, 18 Dec; Paril may veto). For `acceptEdits` or `auto`, one `modeChanged { mode }` record (P2.4 M2) is the chat's first record, at seq 1. It is appended under the chat's write lock, the hub's mode is set and the event published, as `chat.setMode` does; then A3 D3's refresh runs, so `chat.autoDegraded` goes out when a cause holds. For `ask`, nothing is written: a chat with no `modeChanged` is Ask (P2.4 M1), so an Ask chat's records stay byte-identical to today's.
- **F6 No race, nothing drawn.** The record comes before the `chat.create` answer, so no `chat.send`, `chat.setMode` or `chat.subscribe` can name the chat before its mode is set. The run reads the mode from the records (`crates/agent/src/tail.rs`), and the app's `modeAt` already treats a chat as Ask before its first `modeChanged`. The app draws nothing for a `modeChanged` that comes before the chat's first message; the mode indicator already shows the mode (Fable, 18 Dec; Paril may veto).
- **F7 Write failure** (Fable, 18 Dec; Paril may veto). If the record can't be written, the chat stays in Ask, the answer still succeeds, and R2's line is written with reason `writeFailed`. This fails safe.
- **F8 Restart.** The mode comes from the records (P1.5 M3). A chat created in Auto is in Auto after a restart; one cut off between its meta and its record is Ask.
- **F9 Only at creation.** A later change to `defaultMode`, to availability or to the acknowledgement never changes an existing chat's mode (auto-mode.md "Nothing switches a chat out of Auto by itself"; A3 M9). After a notice bump, a chat already in Auto gets `noticeChanged` and acts as Ask (A3 D1), as today.
- **F10 A silent fallback** (Fable, 18 Dec; Paril may veto). A chat whose Auto default wasn't taken shows Ask in the indicator, with no extra line. R2's diagnostics line says why. Known cost: after the bump, every project with an Auto default starts new chats in Ask, with no reason shown, until a press reaches Auto and opens the notice.
- **F11 No agent route through the daemon, while it runs.** F3 reads only the config, which only the app writes (O1 W1), and the acknowledgement, which only the app writes (A3 M4, M5). While the daemon runs it holds both in memory: an agent write to the config that the user allows makes it `changedOutside` (O1 Y3), so the next new chat starts in Ask, and an outside edit of the acknowledgement file changes nothing until restart (A3 M4). Both are plain files in svapna home, read again at start. Code that runs as the user, such as a gate command running agent-written code with no prompt (Q8), can write `auto/<projectId>.json`, the config with `defaultMode = "auto"` and a matching state file (O1 H2); after the next daemon start, new chats of that project start in Auto without the user having seen the notice. This is accepted as architecture section 8's same-user risk, and section 8 says so (pending Paril, O8-P3).
- **F12 Onboarding chats** (O7) start in Ask whatever `defaultMode` says (Fable, 18 Dec; Paril may veto; O7 H2 agrees).
- **F13 Availability values.** A release build reports `on` (`AUTO_RELEASED` is true), a debug build `dev`. `off` comes only from a release build with the constant false, which no build ships now, or from the daemon's test seam (`AutoSetup::availability`). F3 treats `dev` and `on` alike.

## The notice bump (V)

- **V1 The version.** `AUTO_NOTICE_VERSION` goes from 1 to 2, once in V2.3, for both Q8 items (deep dive 3; auto-mode.md "The mode") and the measured line (pending Paril, O8-P2).
- **V2 The text.** `AUTO_NOTICE` gains V5's item and V6's closing paragraph. The PR records the change as material (A4 N4).
- **V3 The pinned hash.** `NOTICE_SHA256` in `app/src/tests/a4-mode.test.tsx` records version 2's SHA-256 (A4 N4; T-A4-16).
- **V4 One PR.** The constant, the generated TypeScript, the text, the hash, the A4 test changes and the doc amendments (E2 to E4, E6, E7) land in one PR. Either half alone fails T-A4-16.
- **V5 The new item** (pending Paril, O8-P1). The dialog keeps A4 N2's title, opening paragraph and first four items. One item is added, last, after "If the judge can't be reached, Auto works as Ask mode does.", following auto-mode.md's order:

  > - If this project's settings have an install command or checks, svapna runs them without asking you and without the judge, in every mode: the install whenever it makes a chat's private copy, before Auto decides anything, and the checks each time the agent says a task is done. They run your repo's code and code the agent wrote, with your rights and network access, so nothing in Auto stops them from downloading or publishing.

  The text is one for every project, so it says "if this project's settings have" rather than naming them. It states Q8's effect directly, rather than quoting an "always ask" promise the notice doesn't make (Fable, 18 Dec; Paril may veto).
- **V6 The closing paragraph** (pending Paril, O8-P2). A4 N2's "svapna measured the judge on test cases before turning Auto on. Measured is not proved: it can still let a harmful action through. Auto lowers risk; it is not a security boundary." becomes:

  > svapna hasn't measured the judge on a test set yet. Even a measured judge isn't proved: it can still let a harmful action through. Auto lowers risk; it is not a security boundary.

  The text changes again when A5 passes, with its own bump.
- **V7 What the bump does,** all existing behaviour, tested again and not rebuilt (A3 M5, M7, D1; A4 M3, I2). Every stored acknowledgement of version 1 is stale. `chat.setMode auto` gets `noticeNotAcknowledged`. A chat already in Auto shows "Auto (asks: notice changed)" and acts as Ask until the new notice is accepted. The next press that would reach Auto opens the notice. New chats with an Auto default start in Ask until then (F3.4).
- **V8 Unchanged.** No dev-build line (A4 N3, reworded by E6). The dialog, its buttons and its flow (A4 N1, M3 to M5).

## Spec amendments (E)

Each rides with the PR that changes the behaviour (plan, O0-D; Fable, 18 Dec; Paril may veto). O8 edits these lines when its PRs are built; this draft doesn't touch them.

- **E1 A3 M1** (PR2). "A new chat still starts in `ask` (auto-mode.md 'The mode': no project default in V1)" becomes: "A new chat starts in its project's default mode, as O8 F3 says: Ask with no config, while the config is held, or when M7's checks fail; degraded Auto for D1's lasting causes."
- **E2 A3 M3** (PR1). A fifth item: "the project's clone-time install and its checks run without asking and without the judge, in every mode, so nothing in Auto stops them from downloading or publishing (V2.3 Q8)". The sentence "V1 leaves out the clone-time install line" goes.
- **E3 A4 N2** (PR1). The draft becomes the approved V5 and V6 text. Its source line becomes "auto-mode.md 'The mode', all five items".
- **E4 A4 A4-A4** (PR1). "the notice has no install line" becomes "the notice has the install-and-checks item". T-A4-15's `not.toMatch(/install|onboarding|when svapna creates/i)` changes with it. With V6, the required string "Measured is not proved" becomes "Even a measured judge isn't proved", and T-A4-16's `replace("Measured", "measured")` probe uses another word of the text (pending Paril, O8-P2).
- **E5 P2.4 M1** (PR2). "A new chat starts in `ask`" gains "(since V2.3, the project's default mode, O8 F3)" (Fable, 18 Dec; Paril may veto).
- **E6 A3 M6 and A4 M2** (PR1). Their lines saying `AUTO_RELEASED` defaults to `false` and waits on A5 gain: "Paril released Auto on 11 Dec, ahead of A5; the constant is true" (Fable, 18 Dec; Paril may veto). With V6, A4 N3's "a dev-build line would contradict the measured line above" becomes "a dev-build line would contradict the closing paragraph above" (pending Paril, O8-P2).
- **E7 auto-mode.md** (PR1, with V6; pending Paril, O8-P2). The threat table's row "Measured against a labelled set before ship (below)" and "Proving the judge"'s "svapna calls the judge measured, never proved" gain a note that until A5 runs the judge is unmeasured and the notice says so. **E7b, with F11** (PR2; pending Paril, O8-P3): architecture section 8's same-user risk gains that a forged acknowledgement plus an Auto default makes new chats start in Auto after a restart.

## Protocol

- No new method, notification, field, error or record type. The relay's allow-list and latest-only keys are unchanged.
- `AUTO_NOTICE_VERSION`'s value changes; the generated `AutoConstants.ts` follows.
- `modeChanged` at seq 1 is an existing shape (P2.4 M2). `ChatInfo.mode` and the subscribe replay carry it as they do today.
- `PROTOCOL_VERSION` doesn't go up for O8 (Fable, 18 Dec; Paril may veto). A mismatched app and daemon fail closed with `staleNotice` at acknowledge, in both directions, which A4's copy list already words ("This window and svapna's background service are from different versions").

## Records

- **R1** A `modeChanged` record at seq 1 for a chat that starts in Accept edits or Auto (F5). None for Ask.
- **R2** One diagnostics line (P1.1 L5) for each new chat whose default wasn't taken: chat id, project id, the default, the mode it started in, and the reason (`configHeld`, `configUnreadable`, `autoUnavailable`, `noticeNotAcknowledged` or `writeFailed`). Never config content (O1 R2).
- **R3** No new stored data.

## PR split and order

Two PRs (Fable, 18 Dec; Paril may veto; the plan allows the split, O8 "If the default-mode part runs late").

- **PR1 Bump and copy.** V1 to V4 with E2 to E4, E6 and E7. It needs nothing from O1, and A3 and A4 are merged. It is the first V2.3 code PR (Fable, 18 Dec; Paril may veto). It is not free to merge yet: it waits for Paril's approval of V5 (O8-P1) and V6 (O8-P2). O2's PR3 (its Auto path) and O3's PR3 (its Auto branch, O3 PR4) wait behind it: each merges after PR1, or in one stack with it merged together, so no commit on main carries an Auto path of O2 or O3 without the bump (plan, "The notice before Auto paths"). No release build is cut from main until PR1 has merged, because the shipped notice makes a false claim (Fable, 18 Dec; Paril may veto); this adds to the plan's "no release build between steps 2 and 4". Size S.
- **PR2 The new chat's mode.** F, R1, R2, E1, E5 and E7b. It needs O1 PR1 (`ProjectConfigBook`, I1). Its order against PR1 doesn't matter: no release is cut between steps 2 and 4 (plan, "Order"). Size S.
- Tests follow development-process.md "Testing": a separate test agent writes the cases from this spec; new or touched targets run CI-like on Paril's PC before any push; the app's vitest harness for PR1. Every test is $0 in model calls.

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
- **N5** No agent process can make a new chat start in Auto through the daemon, while it runs (F11). Files forged in svapna home by code running as the user, read at the next start, are the accepted same-user risk (pending Paril, O8-P3).
- **N6** An Ask chat gets no `modeChanged` record at creation (F5).
- **N7** No Auto path of O2 or O3 reaches main before PR1, and no release build is cut from main before PR1 (V4; PR split).
- **N8** The notice text never changes without its recorded hash and a version decision, and the version goes up once in V2.3 for these items (A4 N4; V1).
- **N9** No notice copy calls Auto or the judge proved, a sandbox or a guarantee, or uses "boundary" other than "not a security boundary" (A4 X8). No copy says the judge was measured until A5 has passed.

## Acceptance checks

Temporary svapna home, the daemon's test seams (`AutoSetup`), no model calls.

- **O8-A1 Matrix.** `defaultMode` (`ask`, `acceptEdits`, `auto`) by availability (`off`, `dev`, `on`) by notice (current, stale with 1 stored under 2, none) by config (`ok`, no file, `changedOutside`, `unreadable`) gives F3's mode in every cell. Among them: `auto`, `on`, current, `ok` gives Auto; `auto` with `off`, stale or none gives Ask; `acceptEdits` with `changedOutside` gives Ask; no file gives Ask.
- **O8-A2 Lasting causes.** With the elevated seam, a PowerShell-only shell, or a folder outside git (read-only workspace), an Auto default starts in Auto; `chat.autoDegraded` carries the causes in D1's order; prompts carry `stop.kind degraded`; no judge call is made.
- **O8-A3 Records.** Accept edits and Auto: exactly one `modeChanged` at seq 1, written before the `chat.create` answer; the replay shows it first; `ChatInfo.mode` matches; a `chat.send` right after the answer runs in that mode; the app draws no line for it, and the indicator shows the mode. Ask: no record, and the transcript bytes equal today's.
- **O8-A4 Restart and failure.** A chat created in Auto is in Auto after a restart. A forced failure of the record's write gives Ask, a successful answer and R2's line with `writeFailed`.
- **O8-A5 Only at creation.** Changing `defaultMode`, availability or the acknowledgement leaves existing chats' modes. Raising the seam's notice version puts an Auto chat into `noticeChanged`, still in Auto.
- **O8-A6 Agent route while running.** An agent write to the config, allowed at its prompt, makes it `changedOutside`; the next new chat starts in Ask. An edit of `auto/<projectId>.json` while the daemon runs changes no new chat's mode.
- **O8-A7 Diagnostics.** Each fallback writes R2's line with its reason; no line holds config content.
- **O8-A8 Bump.** `AUTO_NOTICE_VERSION` is 2 and the generated TypeScript is fresh. T-A4-16 passes with version 2's hash. T-A4-15 finds the new item ("install command or checks", "without the judge") and the old items. A3-A1, A4-A2 and T-A4-05 pass with version 1 stored. `autoNotice.acknowledge` with 1 gets `staleNotice`; with 2 it works.
- **O8-A9 Copy rules.** The new text holds "Auto lowers risk; it is not a security boundary" and "Auto works as Ask mode does", does not hold "svapna measured the judge", and A4's string test (P2.6 A14) passes over it.
- **O8-A10 Onboarding chat** (once O7 lands): with an Auto default, it starts in Ask.

## Contradictions and gaps in the sources

- **The notice's measured line is false.** A4 N2's shipped text says "svapna measured the judge on test cases before turning Auto on". Auto shipped ahead of A5, and auto-mode.md "Proving the judge" says "until then the judge's accuracy is unmeasured" (A5 M2, superseded). Open until Paril answers O8-P2; V6 holds the provisional fix.

## Settled by the reviewer (Fable, 18 Dec; on Paril's veto list)

- **O8-Q1 Telling the user about an Ask fallback:** (a) silent, with R2's line (F10). It adds nothing; a chat line or indicator rule would add user-visible behaviour. Veto note: after the bump, every project with an Auto default silently starts chats in Ask until someone presses to reach Auto.
- **O8-Q4 How the first mode is stored:** (a) a `modeChanged` record at seq 1; a failed write leaves Ask (F5, F7). An existing record shape; a `ChatMeta.mode` field would add a stored field and a second source of truth.
- **O8-Q5 Onboarding chats:** (a) always Ask (F12). It only removes Auto from a run with no shell or write; O7 H2 agrees.
- **O8-Q6 Amend P2.4 M1:** (a) yes, in PR2 (E5). A docs line that follows the decided Q4.
- **O8-Q7 `PROTOCOL_VERSION`:** (a) no bump for O8. No wire shape changes, and a mismatched pair fails closed with `staleNotice` in both directions.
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

## For Paril

**O8-P1. The new notice item's copy and place** (was O8-Q2).

- *Part of svapna:* the Auto risk notice (A4 N2), shown before a project can use Auto.
- *Why it came up:* Q8 adds one item saying the project's install and checks run without asking and without the judge. A4 N4 pins the text to its version, so the copy must be final before the one bump.
- *Options:* (a) V5's text as one item, placed last, as auto-mode.md orders it; (b) two items, install and checks apart: plainer, but a longer notice; (c) V5's text placed after "The judge checks the command, not what it runs", since both are about code that runs.
- *Recommendation (Fable):* (a), written into V5. "Without asking you" is slightly broad: in Auto a check that runs an unknown script asks (S19), and so does a command denied earlier in the task (S20). The notice's opening paragraph already lists new and changed scripts among the fixed stops, so V5 can stay as it is. It passes A4 X8's wording rules.

**O8-P2. The notice says svapna measured the judge. It has not** (was O8-Q3).

- *Part of svapna:* the same notice, its closing paragraph.
- *Why it came up:* the shipped notice (version 1) says "svapna measured the judge on test cases before turning Auto on". `AUTO_RELEASED` has been true since 11 Dec, ahead of A5, and auto-mode.md says the judge's accuracy is unmeasured. The text a user accepts before turning on Auto makes a false safety claim. Fable rates it high urgency, not an emergency only because no release tag exists.
- *Options:*
  - (a) Fix it in O8's one bump, with V6's text. One new acknowledgement covers this and the install item. The text changes again when A5 passes.
  - (b) Leave it until A5 runs. The false claim stays in the shipped notice.
  - (c) Wording true before and after A5: "The judge can be wrong: it can still let a harmful action through. Auto lowers risk; it is not a security boundary." No later bump, but it doesn't say the judge is unmeasured.
  - (d) A separate fix now, as its own bump to version 2, with V2.3's item as version 3. Two acknowledgements.
- *Recommendation (Fable):* (a), written into V6. The user should be told plainly that the judge is unmeasured. With (a), E4, E6 (A4 N3) and E7 change with it.

**O8-P3. Unprompted code can make new chats start in Auto after a restart** (raised by Fable).

- *Part of svapna:* the Auto default (F3) with the stored notice acknowledgement (A3 M4) and the config's state file (O1 H2).
- *Why it came up:* while the daemon runs, it holds the acknowledgement and the config's recorded hash in memory, so no agent can make a new chat start in Auto. Both are plain files in svapna home, read again at start. Since Q8, gate commands run agent-written code with no prompt in every mode. Such code can write `auto/<projectId>.json`, the config with `defaultMode = "auto"` and a matching state file. After the next daemon start every new chat of the project starts in Auto, and the user never saw the notice. Before V2.3 the same forgery only removed the notice dialog; the user still had to switch a chat to Auto by hand.
- *Options:* (a) accept it as architecture section 8's same-user risk, and say so in F11, N5 and section 8 (E7b); (b) honour an Auto default only after the user has confirmed Auto for that project once since the daemon started: a new prompt after every restart; (c) drop the Auto default from V2.3.
- *Recommendation (Fable):* (a), written into F11, N5 and E7b. No file-based check can stop code that runs as the user, and (b) costs every user a prompt per restart.
