# O8 the Auto project default and the notice bump: test cases (written from the spec, before any code)

Test agent, 18 Dec. Source: `docs/specs/o8-auto-default.md` at 9edf980 (`E:\svapna-scratch\v2-o8`, branch `claude/project-thread-axxeo8-o8spec`, HEAD 999d414), with its "Settled by the reviewer" items (Fable's and the Antigravity findings Fable triaged, 18 Dec) and the three open items O8-P1 to O8-P3, whose provisional defaults are written into V5, V6, F11 and N5. Also used, from the same worktree: `docs/specs/o1-project-config.md` (C3, C9, H1 to H5, H7, I1, W1, W5, Y3, R2, O1-Q10), `docs/specs/a3-auto-flow.md` (M1 to M9, D1 to D4, A3-A1), `docs/specs/a4-auto-app.md` (M1 to M7, N1 to N4, I2, X8, A4-A1 to A4-A5), `docs/specs/a4-auto-app-tests.md` (T-A4-05, T-A4-15, T-A4-16, T-A4-18, and its test file names), `docs/specs/a3-auto-flow-tests.md` (seams FJ, SEAM-ELEV, SEAM-NOTICE, SEAM-AVAIL, SEAM-SHELL, SEAM-WS, SEAM-ENGINE-LOG), `docs/deep-dives/auto-mode.md` ("The mode", "Project default", "Proving the judge"), `docs/deep-dives/onboarding-and-gates.md` sections 2 and 3 and "What V2.3 needs from V2.2", `docs/plans/v2.3-packages.md` (O8 and the order), `docs/architecture.md` sections 2 and 8, `docs/development-process.md` "Testing", and only the clauses O8 cites from P2.4 (M1, M2, C1), P1.1 (H1, H4, L5), P1.4 M1, P1.5 M3 and P2.2 W1. From other branches: `docs/specs/o7-onboarding-run.md` at 23dbc71 (`claude/project-thread-axxeo8-o7spec`; H2 and C2 only) and `docs/specs/o1-project-config-tests.md` at db2bf87 (`claude/project-thread-axxeo8-o0s`; its fixture names, reused so O1's and O8's cases read alike). The house format is that of `a2-judge-tests.md` and `a3-auto-flow-tests.md`. To name realistic test targets I listed the folder names under `crates/daemon/tests/` and `crates/agent/tests/` and the file names under `app/src/tests/` (for example `harness.tsx`, `a4-mode.test.tsx`, `a4-bump.test.tsx`); I opened none of them. No Rust or TypeScript file was read, no file under `crates/` or `app/src/` was opened, and nothing was built or run.

**Aligned 18 Dec** with the spec as the planner settled the test agent's questions (184ff23 and 84d2ac1; Fable's rulings in `E:\svapna-scratch\v2-plans\fable-test-questions.md`, "O8 Auto default"): R2's precedence and bullet order (T-O8-03, 06, 39), F1's no-push rule (T-O8-23), F11's list of first readers (new T-O8-56, T-O8-38), and the silent crash-cut chat (T-O8-28). No code was read for the alignment either.

**Paril's answers (18 Dec, spec b485db1).** Paril accepted the recommendation on O8-P1, O8-P2 and O8-P3, the defaults these cases already tested, so the PENDING tags are gone and no case changed:

- **O8-P1 (a)**: the new notice item is V5's text, one item, placed last (T-O8-44, 46).
- **O8-P2 (a)**: the closing paragraph is V6's, with E4's, E6's and E7's changes, in the one bump (T-O8-44 to 47, 51).
- **O8-P3 (a)**: forged files in svapna home are architecture section 8's accepted same-user risk, said in F11, N5 and E7b (T-O8-38, 56).

**The closing paragraph since 24 Dec** (Paril; A4 N2, N3). It is general now: the judge is an adviser, not a gate, and can't catch everything, with no figures. The change isn't material, so the version stays 2 and version 2's hash is replaced. T-O8-44 to 47 and 51 expect the new text.

The Antigravity findings marked "Paril may veto" are tested as written; a veto changes the cases that cite the clause.

**As automated for PR2 (20 Dec)**, against the built code; what each case checks is unchanged unless listed here:

- `chat.create` answers only `{ chatId, projectId }`, so "the answer's `ChatInfo`" is read from a `chat.list` sent right after the answer.
- The crash points of T-O8-28 are copies of the home taken at each point (P2.4's crash image), not killed processes.
- SEAM-HOLD-C is `TestDaemon::on_chat_creating`. SEAM-REC-FAULT is the same hook putting a folder in the place of `messages.jsonl`. There is no SEAM-HOLD-C2 and no SEAM-WS-PREP: T-O8-20 reads the record straight after the answer, T-O8-23's second hold is dropped (F1 hides the chat only until F5's record is written or has failed), and T-O8-18 clones a repo of 3,000 files so the workspace is still being prepared at the first `chat.list`.
- A config can't be absent and have a default other than Ask (O1 C9), so T-O8-03 leaves those cells out. It checks every other cell, so T-O8-04's properties need no random inputs.
- The fakes of T-O8-01 and 02 are the shared A3 harness's and are checked by its own target.

## Conventions used by every case

### Where a case runs

| Tag | Meaning |
| --- | --- |
| **[U]** | Unit test of a pure part: the first-mode step (F3) over its inputs, the shared Auto predicate (A3 M7), the R2 line builder |
| **[P]** | Property test over the first-mode step, fixed seed and case count in CI (2,000 cases per property), more locally |
| **[I]** | Integration: `TestDaemon` in the test process with a temporary `SVAPNA_HOME`, pipe clients, P1.4's scripted agent transport Tt, the fake judge FJ and the paused clock FC. **[I-K]** is an [I] case that runs P1.5's stand-in daemon as a child killed at a named point, or needs a process truly inside the agent job |
| **[A]** | App test: vitest in jsdom, the real `App` and `AppStore` against the fake relay FR in `app/src/tests/harness.tsx`, or a pure model function (`modeAt`) |
| **[S]** | Static check over repo files: a `ci.ps1` step, or a test that reads repo files, generated files or the merge base |
| **[R]** | Review item in the O8 PR named in the case (PR1 bump and copy, PR2 the new chat's mode) |

A case's last line, **Runs:**, gives its tags and the PR it belongs to. Daemon cases belong in `crates/daemon/tests/o8/`; the pure step in the daemon crate's unit tests or `crates/daemon/tests/o8/`; app cases in `app/src/tests/a4-mode.test.tsx` and `a4-bump.test.tsx` (PR1, the existing files edited) and a new `app/src/tests/o8-mode.test.tsx` (PR2). Automation picks the files; the cases don't depend on it.

### The $0 rule and the clock

- **No network, no model, no key.** Tt is the only agent transport and FJ the only judge; FJ-0 asserts FJ got no call. A guard transport fails the test on any socket attempt. No case reads `GEMINI_API_KEY`, any key variable, Credential Manager or the user's store.
- **Paused clock.** FC (P1.2 S10) is the only clock. No wall-clock bound is asserted. A wait on a hold seam or an event (WAIT) uses a generous bound, at least ten times the expected time, and never a ratio (noisy runners rule).
- **Labs on the Dev Drive.** **TR**, the per-test lab, is `<CARGO_TARGET_TMPDIR>\svapna-lab\o8\<test name>-<n>`. A guard fails the test before it creates anything when TR resolves to the system drive. No case touches the real svapna home or `%USERPROFILE%`. Cleanup is link-safe and ends only processes the case started.
- **Elevation is injected.** GitHub's runners run elevated, so every [I] case gives the daemon "not elevated" through SEAM-ELEV unless it says otherwise (A3 Q4).

### The API the cases assume

Names are placeholders; automation maps them to the real ones without changing a case.

- Pure (daemon): `first_mode(FirstModeInputs { kind, config: { state, exists, current_default, acknowledged_default }, availability, acknowledged_notice: Option<u32>, notice_version }) -> FirstMode { mode, write_record: bool, diag: Option<{ default: ChatMode | Unknown, reason }> }` (F2, F3, R2); `kind` is `Normal` or `Onboarding` (F12). `auto_allowed(availability, acknowledged_notice, notice_version) -> Result<(), AutoRefusal::{AutoUnavailable, NoticeNotAcknowledged}>`, the one predicate A3 M7's `chat.setMode` and F3.4 call (today `check_auto`, which takes a chat id).
- Wire (unchanged): `chat.create`, `chat.list` (result `{ chats, autoAvailability }`), `chat.subscribe`, `chat.send`, `chat.setMode`, `autoNotice.acknowledge`, `autoNotice.status`, `chat.autoDegraded`, `projectConfig.set`, `projectConfig.acknowledge`, `ChatInfo { mode, autoNoticeVersion, autoDegraded, … }`, record `modeChanged { mode }`, errors -32602 `unknownChat`, `autoUnavailable`, `noticeNotAcknowledged`, `staleNotice`, -32003 (P1.1 H4).
- Constants: `AUTO_NOTICE_VERSION`, `AUTO_RELEASED`, `PROTOCOL_VERSION` in `crates/protocol`; `app/src/generated/AutoConstants.ts`; `AUTO_NOTICE` in `app/src/model/copy.ts`; `NOTICE_SHA256` in `app/src/tests/a4-mode.test.tsx`.
- R2 reasons: `configHeld`, `configUnreadable`, `autoUnavailable`, `noticeNotAcknowledged`, `writeFailed`.

### Fakes and seams

- **FJ**, **Tt**, **PROBE** (P2.4's `pipe-probe`, started from a chat's `run_shell` so it runs inside the agent job), **SPY-SHELL**: as in the A3 cases.
- **SEAM-AVAIL**: availability given by the test (`off`, `dev`, `on`). Default `dev` (a debug test build).
- **SEAM-NOTICE**: the daemon's notice version in place of `AUTO_NOTICE_VERSION` (test-only). Default: the real constant, 2.
- **SEAM-ELEV**, **SEAM-SHELL** (Git Bash, or kind `powershell`), **SEAM-WS** (workspace forced `readOnly`, `failed` or `damaged`), **SEAM-ENGINE-LOG** (records each engine call's mode): as in the A3 cases.
- **SEAM-HOLD-C** (new for O8): a gate inside `chat.create` after `Store::create_chat` has written the chat's meta and before F3's decision.
- **SEAM-REC-FAULT** (new for O8): makes the first append to a new chat's `messages.jsonl` fail with an I/O error.
- **Kill points** for [I-K]: `createAfterMeta` (meta written, F3 not decided), `createMidRecord` (half of the seq-1 line written and flushed), `createAfterRecord` (record written, answer not sent).

### Fixtures

- **SH** = `TR\home`. **R** = `TR\repo`, a git repo with one commit; **P** its project id, registered. **P2** a second registered project on `TR\repo2`. **NG** = `TR\plain`, a folder outside git. **CFG** = `SH\projects\<P>.config.toml`, **ST** = `SH\projects\<P>.config.state.json`, **ACK** = `SH\auto\<P>.json`.
- **CFG(m)**: a config written through `projectConfig.set` with `defaultMode = m` and the other values default, so its state is `ok` and `acknowledged.defaultMode = m`. **CFG-K(m)**: the same with canary strings of at least 12 characters in a check's name and command, `install` and `criteria` (O1's KFULL style), for NL.
- **HELD-CO(m, n)**: CFG(n) written by `set`, then CFG rewritten by the test (O1's OUT-EDIT) with `defaultMode = m`, so the state is `changedOutside`, `current.defaultMode = m`, `acknowledged.defaultMode = n`. **HELD-CO(m, none)**: CFG written by the test with nothing recorded (no ST), `changedOutside`, `acknowledged` null. **HELD-UR(n)**: CFG(n), then CFG replaced by bytes that aren't TOML, `unreadable`. **HELD-UR(none)**: such bytes with nothing recorded.
- **NOFILE**: no CFG and no ST (`ok`, `exists: false`).
- **Notice states**: **CUR** = ACK seeded `{ v: 1, noticeVersion: 2, acknowledgedAt }` (or acknowledged over the pipe); **STALE** = ACK with `noticeVersion: 1`; **NONE** = no ACK; **NEWER** = ACK with `noticeVersion: 3`; **DAMAGED** = ACK not JSON. Seeded before start ([I] seeded) unless the case acknowledges over the pipe.
- **A**, **B**: pipe clients past `daemon.hello`. **WAIT(event)**, **NOEVENT(client)**: as in the O1 cases.
- **DIAG**: the daemon's diagnostics log (P1.1 L5). **D2LINES(chatId)**: DIAG's R2 lines for that chat.
- **RECS(chatId)**: the parsed records of the chat's `messages.jsonl`; **BYTES(chatId)**: its raw bytes, or "absent".
- **NEW(folder)**: `chat.create` from A on that folder; returns the answer and the chat id.

### Shared assertions

Every [I] case also checks:

- **NL** (R2, O1 R2): DIAG holds no config content: none of CFG-K's canaries, no command, criteria or install text.
- **NJ0**: FJ got no call during `chat.create` itself, in every case (creation never judges).
- **ONE** (F5, N6): every new chat has at most one `modeChanged` before its first `userMessage`, and it is at seq 1 if present.
- **NR3** (R3): no file under SH other than those P1.2 and O1 already make; `meta.json` has the same keys as a chat created before O8 (no mode field).

---

## Fixture sanity and the $0 rule

**T-O8-01 Labs stay on the Dev Drive; nothing reaches a model or the network**
- Verifies: the $0 rule, development-process.md "Testing".
- [U] The lab helper fails before creating anything when TR is on the system drive, naming the path; under `CARGO_TARGET_TMPDIR` it creates `svapna-lab\o8\…`.
- [U] The guard transport fails the test on any connect attempt.
- [S] No O8 test file reads a key variable, names `USERPROFILE`, holds an `#[ignore]`d live test, or sleeps on the wall clock (`std::thread::sleep`, `tokio::time::sleep` outside FC, `setTimeout` without fake timers).
- Runs: [U] + [S]. PR1 and PR2.

**T-O8-02 The fakes and seams fail closed**
- Verifies: FJ, SEAM-HOLD-C, SEAM-REC-FAULT, SEAM-ELEV defaults.
- [U] FJ fails the test on an unscripted call and on a step left at the end; FJ-0 fails on any call.
- [I] A `TestDaemon` built with no seam values is not elevated, has availability `dev` and notice version 2.
- [I] SEAM-HOLD-C held and never released fails the test at its generous bound, naming the gate; released, `chat.create` answers. SEAM-REC-FAULT armed but never hit fails the test at the end.
- [S] SEAM-HOLD-C and SEAM-REC-FAULT exist only under the daemon's test cfg; no product setting or environment variable reaches them.
- Runs: [U] + [I] + [S]. PR2.

---

## The first-mode step (F2, F3, F12, F13)

**T-O8-03 F3's order, every cell of the pure step**
- Verifies: F2, F3 steps 0 to 4, F13, N1, N2, O8-A1 (unit level).
- [U] For every combination of kind (`Normal`, `Onboarding`) × state (`ok`, `changedOutside`, `unreadable`) × exists (true, false) × `current_default` (`ask`, `acceptEdits`, `auto`, or none while `unreadable`) × `acknowledged_default` (each mode, or none) × availability (`off`, `dev`, `on`) × acknowledged notice (`None`, 1, 2, 3) with notice version 2, `first_mode` returns exactly:
  - kind `Onboarding`: `ask`, no record, no diag (step 0, whatever else holds);
  - else `changedOutside`: `ask`, no record, diag `configHeld`; `unreadable`: `ask`, no record, diag `configUnreadable` (step 1), whatever `current_default` says;
  - else `exists: false`: `ask`, no record, no diag (step 2);
  - else `ask`: `ask`, no record, no diag; `acceptEdits`: `acceptEdits`, record (step 3);
  - else `auto`: `auto` with record only when availability is not `off` and the notice is exactly 2; otherwise `ask`, no record, diag `autoUnavailable` when availability is `off` (whatever the notice, R2's precedence, A3 M7's order), else `noticeNotAcknowledged` (step 4).
- [U] Named rows (O8-A1's "among them"): `auto`/`on`/2/`ok` gives `auto`; `auto` with `off`, with 1, with `None` gives `ask`; `acceptEdits` with `changedOutside` gives `ask`; `exists: false` gives `ask`.
- Runs: [U]. PR2.

**T-O8-04 Properties that hold for any input**
- Verifies: N1, N2, F3.4, F13.
- [P] Over random inputs from T-O8-03's domain (and acknowledged notice any `u32`, notice version any value 1 to 10):
  - the mode is `auto` only if kind is `Normal`, state `ok`, `exists`, `current_default` `auto`, availability not `off` and acknowledged notice equals the notice version (N1);
  - when `current_default` is `auto` the mode is never `acceptEdits` (N2);
  - the mode is `acceptEdits` only if `current_default` is `acceptEdits`, state `ok`, `exists`, kind `Normal`;
  - `write_record` is true exactly when the mode is not `ask` (F5, N6);
  - swapping `dev` and `on` never changes the output (F13);
  - the step is deterministic: the same input twice gives the same output.
- Runs: [P]. PR2.

**T-O8-05 One predicate for the new chat and `chat.setMode`**
- Verifies: F3.4 ("shared, not copied"), A3 M7.
- [U] `auto_allowed` gives `AutoUnavailable` for `off` (any notice), `NoticeNotAcknowledged` for `None`, 1 and 3 under version 2, and `Ok` for `dev` and `on` with 2.
- [I] For each availability (SEAM-AVAIL) × notice state (CUR, STALE, NONE, NEWER, DAMAGED), with CFG(auto): a new chat starts in Auto exactly when `chat.setMode auto` on an existing Ask chat of the same project succeeds, and when it starts in Ask, R2's reason equals the error `chat.setMode` got (`autoUnavailable` or `noticeNotAcknowledged`).
- [R] PR2: the new-chat path and `chat.setMode` call one function taking a project id; no second copy of the check.
- Runs: [U] + [I] + [R]. PR2.

**T-O8-06 Onboarding chats start in Ask (step 0)**
- Verifies: F3 step 0, F12, R2 (onboarding writes none), O8-A10, O7 H2.
- [U] `first_mode` with kind `Onboarding` and each of: CFG(auto) with CUR and `on`; CFG(acceptEdits); HELD-CO(auto, auto); HELD-UR(none); NOFILE: `ask`, no record, no diag. Step 0 wins over a held config's "always writes": R2 puts the onboarding rule first, and the held-config rule applies to any other chat.
- [U] The kind is an input of the step, so O7 can pass it (F12's unit seam): the step with kind `Normal` and the same inputs gives T-O8-03's answers.
- [I] (once O7 lands; O7 adds it) An onboarding chat created by O7's method in a project with CFG(auto), CUR, `on`: `ChatInfo.mode` `ask`, BYTES absent, D2LINES empty.
- Runs: [U] now; [I] with O7. PR2 (and O7).

**T-O8-07 Availability: `dev` and `on` alike; `off` only from the seam**
- Verifies: F13, A3 M6, E6's fact.
- [S] `AUTO_RELEASED` in `crates/protocol/src/auto.rs` is `true`.
- [I] CFG(auto), CUR: with SEAM-AVAIL `dev` and `on` the new chat is Auto with identical records apart from ids and times; with `off`, Ask with `autoUnavailable`.
- [I] `chat.list`'s `autoAvailability` in the same daemon reads `dev`, `on` or `off` as seeded, matching the decision.
- Runs: [S] + [I]. PR2.

---

## The new chat's mode through the daemon (F3, O8-A1)

**T-O8-08 The O8-A1 matrix**
- Verifies: F3, O8-A1, N1, N2.
- [I] seeded. For every `defaultMode` (`ask`, `acceptEdits`, `auto`) × availability (`off`, `dev`, `on`) × notice (CUR, STALE, NONE) × config (CFG(m) `ok`, NOFILE, HELD-CO(m, m), HELD-UR(m)), 108 cells, each in a fresh daemon: NEW(R)'s answer, `ChatInfo.mode` in a later `chat.list`, and RECS give F3's mode (T-O8-03's table); RECS holds one `modeChanged` at seq 1 exactly when the mode is not Ask; D2LINES holds T-O8-39's line or none.
- [I] The cells may share one daemon per (availability, notice) with one project per config; a cell's result never depends on another cell's chat.
- Runs: [I]. PR2.

**T-O8-09 No config and a brand-new project start in Ask**
- Verifies: F3 step 2, O1 C9, R2.
- [I] NOFILE, CUR, `on`: NEW(R) is Ask, BYTES absent, D2LINES empty.
- [I] `chat.create` on a folder never seen before (P1.4 M1 registers its project): Ask, BYTES absent, D2LINES empty, and no CFG or ST is created by the decision.
- [I] A project whose config was deleted and the deletion acknowledged (O1 H7): Ask, no line.
- Runs: [I]. PR2.

**T-O8-10 A held config gives Ask whatever the default**
- Verifies: F3 step 1, S2, O1 H5, N1.
- [I] HELD-CO(auto, auto) with CUR and `on`: Ask; reason `configHeld`. HELD-CO(acceptEdits, acceptEdits): Ask, not Accept edits; `configHeld`. HELD-CO(ask, ask): Ask; `configHeld` (a held config always logs).
- [I] HELD-UR(auto), HELD-UR(none): Ask; `configUnreadable`.
- [I] HELD-CO(auto, none) (a config svapna never wrote, with `defaultMode = "auto"`): Ask.
- [I] After `projectConfig.acknowledge` of HELD-CO(auto, acceptEdits) (O1 P3), the next new chat is Auto (CUR, `on`); before it, Ask.
- Runs: [I]. PR2.

**T-O8-11 The default is read fresh for each new chat**
- Verifies: F2, O1-Q10, O1 W5, F3.4.
- [I] CFG(ask): NEW is Ask. `projectConfig.set { defaultMode: "acceptEdits" }`: the next NEW is Accept edits. `set` to `auto` with NONE: accepted (O1-Q10), and the next NEW is Ask with `noticeNotAcknowledged`. Then `autoNotice.acknowledge { P, 2 }`: the next NEW is Auto, with no second `set`.
- [I] Two projects P (CFG(auto), CUR) and P2 (CFG(auto), NONE) in one daemon: P's new chats are Auto, P2's Ask; acknowledging P2 changes P2's next chat only.
- Runs: [I]. PR2.

**T-O8-12 Every unacknowledged notice state gives Ask**
- Verifies: F3.4, A3 M4, N1, V7.
- [I] seeded. CFG(auto), `on`, with STALE (1 stored, constant 2), NONE, NEWER (3) and DAMAGED: each NEW is Ask; `ChatInfo.autoNoticeVersion` reads 1, null, null and null (A3 M4: newer or damaged is nothing acknowledged); R2 reason `noticeNotAcknowledged`.
- [I] With SEAM-NOTICE 3 and ACK storing 3: Auto (the seam is the version F3 compares with).
- Runs: [I]. PR2.

**T-O8-13 A failed Auto default never becomes Accept edits**
- Verifies: N2, F3.4.
- [I] CFG(auto) with each failing input (`off`; STALE; NONE): `ChatInfo.mode` is `ask`, never `acceptEdits`; no record. Then a `chat.send` whose agent edits a file in the clone gets a permission prompt (Ask), not an unprompted edit.
- Runs: [I]. PR2.

---

## Lasting causes (F4, D1, D3, O8-A2)

**T-O8-14 Elevated: starts in Auto, degraded once ready**
- Verifies: F4, S26, N3, A3 D1, D3, D4, O8-A2.
- [I] CFG(auto), CUR, `on`, SEAM-ELEV true. NEW(R): the answer's `ChatInfo.mode` is `auto`; RECS seq 1 is `modeChanged { mode: "auto" }`; no `chat.autoDegraded` reaches A or B before the answer (NOEVENT up to a sentinel request sent right after it).
- [I] WAIT for the workspace to leave `preparing`: one `chat.autoDegraded { chatId, causes: ["elevated"] }`, and `ChatInfo.autoDegraded` in `chat.list` is `["elevated"]`.
- [I] A `chat.send` whose agent runs a command Ask would prompt for: the prompt carries `stop: { kind: "degraded", causes: ["elevated"] }` with Ask's offers; SEAM-ENGINE-LOG shows `Mode::Ask` for the decision; FJ-0.
- Runs: [I]. PR2.

**T-O8-15 PowerShell only**
- Verifies: F4, N3, O8-A2.
- [I] As T-O8-14 with SEAM-SHELL kind `powershell` and SEAM-ELEV false: starts in Auto; after `preparing`, causes `["powershellOnly"]`; prompts degraded; FJ-0.
- Runs: [I]. PR2.

**T-O8-16 No private copy: a folder outside git, and a failed or damaged workspace**
- Verifies: F4, N3, A3 D1 (`noClone`), O8-A2.
- [I] P registered on NG (outside git, workspace read-only, P2.2), CFG(auto), CUR, `on`: starts in Auto; after `preparing`, causes `["noClone"]`; prompts degraded (a read outside the folder, since a command there gets P2.4 N2's init offer instead); FJ-0.
- [I] On R with SEAM-WS `failed`, and with `damaged`: the same.
- Runs: [I]. PR2.

**T-O8-17 Several causes, in D1's order**
- Verifies: F4, A3 D1 and D3 order, O8-A2.
- [I] On NG with SEAM-ELEV true and SEAM-SHELL `powershell`: starts in Auto; after `preparing`, exactly one `chat.autoDegraded` with `["elevated", "powershellOnly", "noClone"]`; `ChatInfo.autoDegraded` the same list.
- Runs: [I]. PR2.

**T-O8-18 No cause and no `noticeChanged` at creation**
- Verifies: F4 ("a chat still preparing has no cause"; "`noticeChanged` can't hold at creation"), F5 (no D3 refresh at creation).
- [I] Elevated, CUR, a large repo, once with an Ask default and once with an Auto default: a `chat.list` during `preparing` gives `autoDegraded: []`; the one `chat.autoDegraded` (`["elevated"]`) comes once the workspace is `ready`.
- [I] For every Auto start in T-O8-08 and T-O8-14 to 17, neither the answer's `ChatInfo.autoDegraded` nor any later `chat.autoDegraded` contains `noticeChanged`.
- [I] A chat with no lasting cause and an Auto start: no `chat.autoDegraded` is ever sent for it (A3 D3: none means no cause).
- Runs: [I]. PR2.

**T-O8-19 A lasting cause doesn't rescue a failed predicate**
- Verifies: F3 before F4, N1.
- [I] CFG(auto), NONE, SEAM-ELEV true: Ask with `noticeNotAcknowledged`. `ChatInfo.autoDegraded` lists `elevated` (A3 D3 computes it whatever the mode); prompts carry no `degraded` stop (D4 is for Auto only).
- Runs: [I]. PR2.

---

## How the mode is stored and when the chat appears (F1, F5, F6, F7, R1, O8-A3)

**T-O8-20 One `modeChanged` at seq 1, written before the answer**
- Verifies: F5, R1, F6, Protocol (existing shape), O8-A3.
- [I] CFG(acceptEdits) and CFG(auto) with CUR, `on`, read from disk right after the answer: RECS is exactly one record, seq 1, `modeChanged { mode }` with the default's mode.
- [I] The answer's `ChatInfo.mode` matches; `chat.subscribe` from A replays the `modeChanged` first, at seq 1, then nothing else; `chat.list` from B shows the same mode.
- [I] After a `chat.send`, the first `userMessage` is at seq 2; the `modeChanged` record is byte-identical to one `chat.setMode` would write (field set and order, P2.4 M2).
- Runs: [I]. PR2.

**T-O8-21 An Ask chat writes nothing, so its bytes are today's**
- Verifies: F5 (Ask), N6, R1, R3, O8-A3.
- [I] For CFG(ask), NOFILE, HELD-CO(auto, auto), and CFG(auto) with NONE: BYTES absent after the answer (as a chat created before O8), no `modeChanged` in the replay; after the same scripted `chat.send`, BYTES equal those of a chat created with NOFILE, with ids and times masked.
- [I] NR3 on each: `meta.json` keys are those of a pre-O8 chat; no new file under SH.
- Runs: [I]. PR2.

**T-O8-22 The first run uses the stored mode**
- Verifies: F6 (the run reads the mode from the records), O8-A3.
- [I] Auto start (CFG(auto), CUR, `on`), `chat.send` right after the answer, the agent calls `run_shell` with a command A3 sends to the judge, FJ scripted `ALLOW-L`: SEAM-ENGINE-LOG shows `Mode::Auto`, FJ got one call, the command runs with no prompt.
- [I] Accept edits start: an edit in the clone runs with no prompt. Ask start: the same edit raises a prompt.
- Runs: [I]. PR2.

**T-O8-23 The chat is invisible while it is being created**
- Verifies: F1, F6, N10, O8-A3.
- [I] CFG(auto), CUR, `on`; NEW(R) from A with SEAM-HOLD-C held. The test learns the new chat id from SH (the new chat folder). While held:
  - `chat.list` from B, and from A on a second request, doesn't list it;
  - from B, each of `chat.subscribe`, `chat.send`, `chat.setMode { mode: "ask" }`, `chat.setMode { mode: "auto" }` and every other method that takes a chat id gets the same error, code and data, as for an id that never existed (`unknownChat`);
  - NOEVENT(A) apart from the coming answer, and NOEVENT(B): no notification names the chat id, `chat.stateChanged` or any other push (F1's no-push rule).
- [I] Release: A gets the answer; RECS seq 1 is the `modeChanged`; none of B's refused calls left a record; `chat.list` from B now lists it in Auto.
- Runs: [I]. PR2.

**T-O8-24 No other connection can take seq 1**
- Verifies: F1, F6, N10.
- [I] CFG(acceptEdits); NEW from A held at SEAM-HOLD-C; B sends `chat.setMode { chatId, mode: "auto" }` (refused, T-O8-23); release; then B sends `chat.setMode ask`: RECS is seq 1 `modeChanged acceptEdits`, seq 2 `modeChanged ask`.
- [I] Two `chat.create` on the same folder from A and B at once, both held at SEAM-HOLD-C, released in either order: two chats, each with its own seq-1 `modeChanged acceptEdits`; neither lists the other while held.
- [I] A third connection C opened during the hold and its first `chat.list` doesn't list the chat.
- Runs: [I]. PR2.

**T-O8-25 Setting the mode publishes as `chat.setMode` does, with no D3 refresh**
- Verifies: F5 (write lock, hub mode, event; no A3 D3 refresh at creation).
- [I] Auto start with no lasting cause: B subscribed to nothing; after the answer, A subscribes: the replay holds the seq-1 `modeChanged` once, and no second live copy of it arrives (WAIT on a sentinel).
- [I] Auto start with SEAM-ELEV true: no `chat.autoDegraded` before the answer (T-O8-14), and exactly one after `preparing`, up to the first run (a run prepares a chat outside git again, so its causes may go and come back, D1).
- [I] A `chat.setMode ask` sent by A immediately after the answer lands at seq 2 and `ChatInfo.mode` then reads `ask` (the hub was set to the default first, not left at Ask).
- Runs: [I]. PR2.

**T-O8-26 A failed record write leaves the chat in Ask**
- Verifies: F7, R2 (`writeFailed`), O8-A4.
- [I] CFG(auto), CUR, `on`, SEAM-REC-FAULT armed: the answer succeeds; its `ChatInfo.mode` is `ask`; `chat.list` from B shows `ask`; `chat.subscribe` replays nothing; NOEVENT(A) and NOEVENT(B) for any `modeChanged`; D2LINES is one line with default `auto`, started `ask`, reason `writeFailed`.
- [I] The same with CFG(acceptEdits): Ask, reason `writeFailed`, default `acceptEdits`.
- [I] The chat is then usable: SEAM-REC-FAULT disarmed, a `chat.send` runs in Ask (SEAM-ENGINE-LOG `Mode::Ask`), its `userMessage` is at seq 1; a `chat.setMode auto` afterwards succeeds (CUR) and stores seq 2.
- [I] After a restart, the chat is Ask (no record).
- Runs: [I]. PR2.

---

## Restart and crash (F8, O8-A4)

**T-O8-27 The mode survives a restart**
- Verifies: F8, P1.5 M3, O8-A4.
- [I] Chats created in Auto, Accept edits and Ask; daemon stopped and started on the same SH: `chat.list` shows the same three modes; the Auto chat's next action runs in `Mode::Auto` (CUR) or shows `noticeChanged` (after a SEAM-NOTICE raise, T-O8-32).
- [I] After the restart with CFG changed to `ask` by `set`, the Auto chat is still Auto (F9 across a restart).
- Runs: [I]. PR2.

**T-O8-28 Crash points inside `chat.create`**
- Verifies: F8, F1, R1.
- [I-K] Kill at `createAfterMeta` (Auto default, CUR): after restart the chat is listed, `ChatInfo.mode` `ask`, BYTES absent, and it can be sent to (in Ask). It is silent: D2LINES is empty for it, before and after the restart (F8, F10; Fable's ruling on Q5).
- [I-K] Kill at `createMidRecord`: after restart the half line is handled by P1.2's torn-tail rule; the chat is Ask; the next record appended is well-formed.
- [I-K] Kill at `createAfterRecord` (the client never got an answer): after restart the chat is listed in Auto with RECS seq 1 `modeChanged auto`.
- [I-K] No crash point leaves a chat whose `ChatInfo.mode` disagrees with its records.
- Runs: [I-K]. PR2.

**T-O8-29 A restart never re-applies the default**
- Verifies: F8, F9.
- [I] CFG(auto), NONE: a chat starts in Ask. Acknowledge 2; restart: that chat is still Ask; a new chat is Auto.
- Runs: [I]. PR2.

---

## Only at creation (F9, O8-A5)

**T-O8-30 Changing the default leaves existing chats alone**
- Verifies: F9, N4, A3 M9, O8-A5.
- [I] With CUR, `on`: chats X (from CFG(auto), Auto) and Y (from CFG(ask), Ask). `set` defaultMode to `ask`: X stays Auto, no record added. `set` to `acceptEdits`, then `auto`: Y stays Ask, no record added. New chats follow each new value.
- [I] CFG(auto) made held by an outside edit (HELD-CO): X stays Auto and its records are unchanged by O8 (other packages' held-config rules are theirs); only new chats start in Ask.
- Runs: [I]. PR2.

**T-O8-31 Changing availability leaves existing chats alone**
- Verifies: F9, N4, A3 M6, A4 M6, O8-A5.
- [I] X created in Auto with SEAM-AVAIL `on`; restart with `off`: X is still Auto in `ChatInfo.mode` and its records; `chat.setMode auto` on another chat fails `autoUnavailable`; a new chat is Ask with `autoUnavailable`.
- Runs: [I]. PR2.

**T-O8-32 Raising the notice version puts an Auto chat into `noticeChanged`, still in Auto**
- Verifies: F9, V7, A3 D1, M5, N4, O8-A5.
- [I] X created in Auto (CUR); restart with SEAM-NOTICE 3: X's `ChatInfo.mode` is `auto`, `autoDegraded` contains `noticeChanged`; a prompt in X carries the `degraded` stop; FJ-0; a new chat is Ask with `noticeNotAcknowledged`.
- [I] `autoNotice.acknowledge { P, 3 }`: `{}`; X's `noticeChanged` clears with no `modeChanged` added; a new chat is Auto.
- Runs: [I]. PR2.

---

## No agent route (F11, N5, O8-A6)

**T-O8-33 An allowed agent write to the config holds it**
- Verifies: F11, N5, O1 Y3, O8-A6.
- [I] CFG(ask), CUR, `on`; a first NEW (so the daemon has read the config). In that chat the agent writes CFG with `defaultMode = "auto"` by `run_shell`; the user allows it at its prompt: the config is `changedOutside`; the next NEW is Ask with `configHeld` and default `ask` (the acknowledged value, not the file's `auto`).
- Runs: [I]. PR2.

**T-O8-34 A forged config and matching state file, after the first read**
- Verifies: F11, N5, O1 H2, H3, O8-A6.
- [I] Project with a config: CFG(ask), CUR; a first NEW reads it. The test (as code running as the user) then writes CFG with `defaultMode = "auto"` and ST `{ v: 1, hash: H(CFG), text: CFG, at }` matching it: the next NEW is Ask, `configHeld`.
- [I] Project with none: NOFILE, CUR; a first NEW reads "no config". The test writes CFG with `defaultMode = "auto"` and a matching ST: the next NEW is Ask, `configHeld`, default `unknown`.
- Runs: [I]. PR2.

**T-O8-35 Editing the acknowledgement while the daemon runs changes nothing**
- Verifies: F11, A3 M4, O8-A6.
- [I] CFG(auto), NONE: the test writes a valid ACK with `noticeVersion: 2` while the daemon runs: the next NEW is Ask (`noticeNotAcknowledged`).
- [I] CFG(auto), CUR: the test deletes ACK, and in a second run replaces it with `noticeVersion: 1`: the next NEW is Auto in both (the acknowledgement is held from start).
- Runs: [I]. PR2.

**T-O8-36 No agent process reaches the methods that set the inputs**
- Verifies: N5, F11 (only the app writes the config and the acknowledgement), P2.4 C1.
- [I-K] PROBE from an agent command sends `daemon.hello` then `projectConfig.set { defaultMode: "auto" }`, `autoNotice.acknowledge { P, 2 }` and `chat.create`: refused with -32004 before any method runs; CFG, ST and ACK unchanged; no new chat folder.
- Runs: [I-K]. PR2.

**T-O8-37 An agent command writing the inputs asks first**
- Verifies: F11 ("allowed at its prompt"), P2.1 R5.
- [I] In an Auto chat (CUR), an agent `run_shell` writing CFG, ST or ACK by name gets a prompt (never runs unasked), as P2.1's always-ask list and A3's structural stop give; denied, the file is unchanged and the next NEW keeps its mode.
- Runs: [I]. PR2.

**T-O8-38 The accepted same-user risk, pinned**
- Verifies: F11, N5 (accepted part), O8-P3 option (a), E7b.
- [I] ACK seeded CUR before start, P with NOFILE. Before the daemon has read P's config (no call of `view` or a `projectConfig.*` method for P since start, F11's list; `chat.list` may have run), the test writes CFG with `defaultMode = "auto"` and a matching ST while the daemon runs: the next NEW starts in Auto at once (the accepted risk, as F11 states).
- [I] A forged ACK written while the daemon runs, then a restart: new chats of P with CFG(auto) start in Auto (accepted at the next start).
- [R] PR2: architecture section 8 gains E7b's sentence (forged acknowledgement, config with an Auto default and a matching state file; at once before the first read, else after a restart).
- Runs: [I] + [R]. PR2.

**T-O8-56 The first read of a project's config is exactly F11's list**
- Verifies: F11 (the first read is the first `view` or `projectConfig.*` call; daemon start and `chat.list` read no config), N5, O1 H2, H3.
- Setup for every row: ACK seeded CUR before start, P with CFG(ask) written by `set` in an earlier daemon run (so ST matches); the daemon restarted. The forgery F: the test writes CFG with `defaultMode = "auto"` and ST matching it, while the daemon runs.
- [I] After daemon start only, then F: the next NEW is Auto (the window is open; the accepted risk).
- [I] After `chat.list` from A (several times, also with an existing chat of P listed), then F: the next NEW is Auto (`chat.list` read no config).
- [I] After each of these as the first read, then F: the next NEW is Ask, `configHeld`: `chat.create` in P (F2); the app's `projectConfig.get { P }`.
- [I] The readers of other packages, each added by its package's cases with the same shape: a run start (O1 X5, which lands with the summary in the system instruction), a clone (O2 F1), a gate (O3 B4), a close (O6 I6), `onboarding.start` (O7 G2).
- [I] A first read for P2 doesn't close P's window: after `projectConfig.get { P2 }`, then F on P, the next NEW in P is Auto.
- Runs: [I]. PR2.

---

## Diagnostics (R2, O8-A7)

**T-O8-39 Each reason writes one line with the acknowledged default**
- Verifies: R2, O8-A7.
- [I] Each line carries exactly: chat id, project id, the default, the mode started (`ask`) and the reason (and the I/O error for `writeFailed`, null otherwise), and nothing from the config:
  - HELD-CO(auto, acceptEdits): default `acceptEdits` (acknowledged, never the file's `auto`), reason `configHeld`;
  - HELD-CO(auto, none): default `unknown`, `configHeld`;
  - HELD-UR(auto): default `auto`, `configUnreadable`; HELD-UR(none): `unknown`, `configUnreadable`;
  - CFG(auto), `off`: `auto`, `autoUnavailable`;
  - CFG(auto), STALE and NONE: `auto`, `noticeNotAcknowledged`;
  - CFG(auto), `off` with NONE, and `off` with STALE: `auto`, `autoUnavailable` (both refusals: A3 M7's order, the error `chat.setMode` returns);
  - SEAM-REC-FAULT with CFG(auto) and CFG(acceptEdits): `writeFailed`.
- Runs: [I]. PR2.

**T-O8-40 No line when the default was taken, and exactly one otherwise**
- Verifies: R2 ("otherwise a line is written only for…"), F10.
- [I] CFG(ask), CFG(acceptEdits) taken, CFG(auto) taken, NOFILE: D2LINES empty.
- [I] HELD-CO(ask, ask): one line (a held config always logs, whatever the default).
- [I] Every chat in T-O8-08: at most one R2 line; it is written during `chat.create`, before the answer.
- [I] No chat line or extra field tells the user (F10): the answer's `ChatInfo` has no new field, and the replay holds no record for the fallback.
- Runs: [I]. PR2.

**T-O8-41 No config content in the diagnostics**
- Verifies: R2 ("never config content"), O1 R2, NL.
- [I] CFG-K(auto) held (outside edit adding more canaries), and CFG-K(auto) with NONE: DIAG holds none of the canaries; the R2 line's fields are only the five named.
- Runs: [I]. PR2.

---

## The notice bump (V, Protocol, O8-A8, O8-A9)

**T-O8-42 The constants**
- Verifies: V1, Protocol, O8-A8, PR1.
- [S] `AUTO_NOTICE_VERSION` is `2` in `crates/protocol/src/auto.rs`, and `app/src/generated/AutoConstants.ts` holds the same value (P1.0's freshness check passes).
- [S] `PROTOCOL_VERSION` is exactly one more than on the merge base (or, in a stack, one more than main's for the whole stack).
- [S] The notice version went up by one against the merge base (1 to 2), not more.
- Runs: [S]. PR1.

**T-O8-43 A mismatched app and daemon fail at the hello**
- Verifies: Protocol, P1.1 H1, H4, O8-A8.
- [I] A client sending `daemon.hello` with `PROTOCOL_VERSION - 1` (the old 9) gets -32003 with the daemon's protocol version in its data; `chat.list` on that connection gets -32003 again; `daemon.shutdown` is accepted. With the new version, the hello succeeds.
- [A] The app's relay, given a hello error -32003, shows P1.6's version-mismatch state, as before (no new path).
- Runs: [I] + [A]. PR1.

**T-O8-44 The notice text, character for character**
- Verifies: V2, V5, V6, V8, A4 N2 (title, opening, first four items kept), E3.
- [A] The test file holds its own copy of the expected text (never imported from `copy.ts`): A4 N2's title and opening paragraph, unchanged; "Before you turn it on, know that:"; the four existing items, unchanged and in order; then V5's item as the fifth and last; then A4 N2's closing paragraph (24 Dec, in place of V6's). `AUTO_NOTICE` equals it exactly.
- [A] Rendered in the dialog for project display name `alpha`: five list items in that order; the fifth starts "If this project's settings have an install command or checks"; the closing paragraph is the last text before the buttons.
- [A] `<project>` is still filled escaped: a project named with HS (A4's hostile string) shows as escaped plain text; no element from it.
- [A] The text is plain: no element other than the dialog's own structure comes from it (no `strong`, `em`, `a` or `code` from markdown in V5 or V6).
- Runs: [A]. PR1.

**T-O8-45 The pinned hash follows the text**
- Verifies: V3, V4, A4 N4, T-A4-16, O8-A8, E4.
- [A] SHA-256 of `AUTO_NOTICE` (UTF-8) equals `NOTICE_SHA256`'s entry for version 2; the record has an entry for the current version, 2.
- [A] If the record keeps a version 1 entry, it is version 1's old hash, unchanged, and differs from version 2's.
- [A] The mutation probe changes one word of the closing paragraph ("an adviser") and gets a different hash, so the pin can fail.
- [A] The generated `AUTO_NOTICE_VERSION` equals the Rust value read by pattern.
- [S] Reverting only the text (or only the constant) on the PR1 branch makes T-A4-16 fail (V4: either half alone fails); run as a mutation check in the PR's test notes, or [R] if not automated.
- Runs: [A] + [S]. PR1.

**T-O8-46 What the notice must and must not say (T-A4-15 as amended)**
- Verifies: V5, V6, E4, A4-A4 as amended, O8-A8, O8-A9, N9.
- [A] Contains: `install command or checks`, `without the judge`, `without asking you`, `in every mode`, `with your rights and network access`, `nothing in Auto stops them from downloading or publishing`; the four old items' key phrases (publishing, sending data out, administrator rights, machine settings, shared systems, logins other than git's credential manager; the judge checks the command, not what it runs; allowing a script allows that file; `Auto works as Ask mode does`); `Auto lowers risk; it is not a security boundary`; `Auto's judge is an adviser, not a gate`; `it can't catch everything`.
- [A] Doesn't contain: `svapna measured the judge`, `Measured is not proved`, `before turning Auto on`. T-A4-15's old `not.toMatch(/install|onboarding|when svapna creates/i)` is gone, replaced by the rows above.
- [A] With availability `dev` and `on` the dialog's text is identical, and there is no dev-build line (V8, A4 N3).
- Runs: [A]. PR1.

**T-O8-47 Copy rules over the new text**
- Verifies: N9, A4 X8, P2.6 A14, O8-A9.
- [A] P2.6 A14's string test passes over `copy.ts` with the new text.
- [A] Over `AUTO_NOTICE`: no `proved`, `proven`, `measure`, `sandbox` or `guarantee`, with no exception; no digit and no `%`; `boundary` only in `not a security boundary`; no `Always allow`.
- [S] No other string in `copy.ts` or the daemon's error texts says the judge was measured (`/\b(svapna|we|it|the judge)\s+(has\s+|was\s+)?measured\b/i` finds nothing).
- Runs: [A] + [S]. PR1.

**T-O8-48 What the bump does in the daemon**
- Verifies: V7, A3 M5, M7, D1, A3-A1, O8-A8.
- [I] seeded STALE (1 stored, constant 2): `ChatInfo.autoNoticeVersion` is 1; `chat.setMode auto` on an Ask chat fails -32602 `noticeNotAcknowledged`, no record; a chat whose records say `auto` has `autoDegraded` containing `noticeChanged`, its prompts carry the `degraded` stop and FJ-0.
- [I] `autoNotice.acknowledge { P, 1 }` gets -32602 `staleNotice`, ACK unchanged; `{ P, 2 }` returns `{}`, ACK stores 2, every connection gets `autoNotice.status { P, 2 }`, the Auto chat's `noticeChanged` clears with no `modeChanged`, and `chat.setMode auto` now works.
- [I] A3-A1's existing daemon cases pass unchanged against the real constant 2 with version 1 stored.
- Runs: [I]. PR1.

**T-O8-49 What the bump does in the app**
- Verifies: V7, A4 M3, M5, I2, A4-A2, T-A4-05, O8-A8.
- [A] With the real generated version 2 and a chat whose `autoNoticeVersion` is 1, in Accept edits: the press that would reach Auto opens the notice with T-O8-44's text and sends nothing; Turn on Auto sends `autoNotice.acknowledge { projectId, version: 2 }` then `chat.setMode auto`.
- [A] A chat in Auto with `autoDegraded: ["noticeChanged"]` and version 1 stored: the indicator reads A4 I2's `noticeChanged` label; a click opens the notice; Turn on Auto sends only the acknowledge with version 2.
- [A] T-A4-05 and A4-A2's cases pass with version 1 stored and the constant 2 (no `vi.mock` needed for the stale row any more; `a4-bump.test.tsx`'s raised-version row still passes at 3).
- Runs: [A]. PR1.

**T-O8-50 The protocol surface doesn't grow**
- Verifies: Protocol, V4, "O8 adds no method, notification, wire field or store", R3.
- [S] Against the merge base, PR1 changes under `app/src/generated/` only `AutoConstants.ts` (and the file carrying `PROTOCOL_VERSION`, if generated); PR2 changes nothing there.
- [S] No new method, notification, `InvalidParamsReason`, record type or `ChatInfo` field in `crates/protocol`; the relay's allow-list and latest-only keys (P2.6 L1, L2) are byte-identical to the merge base.
- [R] PR1 records the text change as material, gives the new hash, and lands the constant, `PROTOCOL_VERSION`, the generated TypeScript, the text, the hash, the A4 test changes and the doc amendments together (V4).
- Runs: [S] + [R]. PR1 and PR2.

---

## Spec and doc amendments (E)

**T-O8-51 PR1's amendments**
- Verifies: E2, E3, E4, E6, E7.
- [S] `docs/specs/a4-auto-app.md` N2's quoted block, with its `> ` markers and `<project>` placeholder stripped, equals `AUTO_NOTICE` with `<project>` in place of the name (one text, two places).
- [S] `docs/specs/a3-auto-flow.md` M3 holds a fifth item naming the clone-time install and the checks running without asking and without the judge, and no longer holds "V1 leaves out the clone-time install line".
- [S] `docs/specs/a4-auto-app.md` A4-A4 says the notice has the install-and-checks item and requires "Auto's judge is an adviser, not a gate"; it no longer says "has no install line" or requires "Measured is not proved" or "Even a measured judge isn't proved".
- [S] A3 M6 and A4 M2 hold "Paril released Auto on 11 Dec, ahead of A5; the constant is true"; A4 N3's reason no longer cites "the measured line above" or says the judge is unmeasured.
- [R] auto-mode.md's threat-table row and "Proving the judge", architecture section 8's measured sentence, and the deep dive's stale Order note carry E7's notes.
- Runs: [S] + [R]. PR1.

**T-O8-52 PR2's amendments**
- Verifies: E1, E5, E7b, F6 (app comment), "Where it lives" (plan's Touches line).
- [S] A3 M1 no longer says "A new chat still starts in `ask`" and names O8 F3; P2.4 M1 holds "(since V2.3, the project's default mode, O8 F3)".
- [R] Architecture section 8's E7b sentence (with T-O8-38); `modeAt`'s comment in `app/src/model/chat.ts` no longer cites A3 M1's "before the first, ask"; the plan's O8 Touches line names `conn.rs` and `daemon/src/auto.rs`.
- Runs: [S] + [R]. PR2.

---

## The app with a seq-1 mode (F6, O8-A3)

**T-O8-53 Nothing is drawn for a `modeChanged` before the first message**
- Verifies: F6, O8-A3 (app part), P2.4 M1 as amended.
- [A] FR chat `n1` (`ChatInfo.mode: "auto"`, acknowledged), events: seq 1 `modeChanged auto`, seq 2 `userMessage`, seq 3 assistant message: the transcript shows exactly the two messages, no line for the mode; the indicator reads `Auto`.
- [A] Events seq 1 `modeChanged acceptEdits`, seq 2 `modeChanged ask` (a switch before the first message), seq 3 `userMessage`: no mode line; the indicator reads `Ask`.
- [A] A chat with only seq 1 `modeChanged auto` and no message: the empty-chat view as today, the indicator `Auto`.
- [A] The rendered DOM of the seq-2 `userMessage` equals that of the same message at seq 1 in a chat with no `modeChanged` (ids masked).
- Runs: [A]. PR2.

**T-O8-54 `modeAt` reads the first record**
- Verifies: F6, P2.4 M1 (no `modeChanged` is Ask).
- [A] `modeAt(events, seq)`: with no `modeChanged`, the chat's current mode (`ask`, since a chat with no record is in Ask) at every seq; with seq 1 `modeChanged auto`, `auto` from seq 1 on; with seq 1 `auto` and seq 4 `ask`, `auto` at 1 to 3 and `ask` from 4.
- [A] A pending prompt at seq 3 in a chat whose seq 1 is `modeChanged auto` is drawn as an Auto prompt (A4's `pendingAskMode` and card rules), as when the mode came from a later `chat.setMode`.
- [A] A chat created in Auto whose `chat.autoDegraded ["elevated"]` arrives after load shows A4 I2's elevated label (no change from A4).
- Runs: [A]. PR2.

---

## Merge order and release (N7, PR split)

**T-O8-55 The order holds**
- Verifies: N7, V4, PR split ("PR2 merges after PR1"; "no release build from main before PR1").
- [R] PR1 merges before, or in one stack with, the first PR that runs a clone-time install in an Auto chat (O2's Auto path) or a check in an Auto chat (O3's Auto branch); until PR1 is on main, O2 U4 answers `autoPending` and O3 runs no check in an Auto chat.
- [R] PR2 merges after PR1 (otherwise new chats start in Auto under the version 1 notice).
- [R] No release tag is cut from main before PR1 merges; Paril approved V5 and V6 on 18 Dec (O8-P1, O8-P2), so PR1 is free to merge once built.
- [S] On the PR2 branch, `AUTO_NOTICE_VERSION` is already 2 (PR2 is built on PR1).
- Runs: [R] + [S]. PR1 and PR2.

---

## Count

56 cases, T-O8-01 to T-O8-56. [U]: 01 to 06; [P]: 04; [I]: 02, 05, 07 to 27, 29 to 35, 37 to 41, 43, 48, 56; [I-K]: 28, 36; [A]: 43 to 47, 49, 53, 54; [S]: 01, 02, 07, 42, 45, 47, 50 to 52, 55; review only: parts of 05, 38, 45, 50 to 52, 55. PR1: 01, 42 to 51, 55. PR2: 01 to 41, 50, 52 to 56.

## Coverage map (spec clause to cases)

| Spec item | Cases |
| --- | --- |
| What this package delivers (default mode, bump, amendments) | 03, 08, 42, 44, 51, 52 |
| "O8 adds no method, notification, wire field or store" | 50, NR3 (21) |
| Where it lives (`conn.rs`, `daemon/src/auto.rs`, one predicate; Touches line; `ProjectConfigBook::view`) | 05, 52 |
| F1 When (after meta, before answer; hidden from `chat.list`; unknown-chat errors; no notification names the chat) | 20, 23, 24, 28 |
| F2 Inputs (kind, state, exists, current and acknowledged default, availability, notice) | 03, 06, 11, 39 |
| F3 step 0 | 03, 06 |
| F3 step 1 | 03, 10, 33, 34 |
| F3 step 2 | 03, 09 |
| F3 step 3 | 03, 08, 13 |
| F3 step 4 (predicate shared; never Accept edits) | 03, 04, 05, 08, 12, 13 |
| F4 Lasting causes (Auto start; preparing has no cause; `autoDegraded` after preparing; no `noticeChanged` at creation) | 14, 15, 16, 17, 18, 19 |
| F5 Storage (seq 1, write lock, hub, event; no D3 refresh; Ask writes nothing) | 20, 21, 25, ONE |
| F6 No race, nothing drawn (run reads records; app draws nothing; comment) | 22, 23, 24, 52, 53, 54 |
| F7 Write failure | 26 |
| F8 Restart (a crash-cut chat is Ask, silently) | 26, 27, 28, 29 |
| F9 Only at creation | 27, 29, 30, 31, 32 |
| F10 Silent fallback | 40 |
| F11 No agent route (after first read; acknowledgement held from start; same-user risk) | 33, 34, 35, 36, 37, 38 |
| F11 The first read (the first `view` or `projectConfig.*` call, by caller; daemon start and `chat.list` read none) | 38, 56 |
| F12 Onboarding chats | 06 |
| F13 Availability values | 03, 04, 07 |
| V1 The version | 42 |
| V2 The text | 44 |
| V3 The pinned hash | 45 |
| V4 One PR | 45, 50, 55 |
| V5 The new item | 44, 46 |
| V6 The closing paragraph | 44, 46, 47 |
| V7 What the bump does | 12, 32, 48, 49 |
| V8 Unchanged (no dev line; dialog and flow) | 46, 49 |
| E1 | 52 |
| E2 | 51 |
| E3 | 44, 51 |
| E4 | 45, 46, 51 |
| E5 | 52 |
| E6 | 07, 51 |
| E7 | 51 |
| E7b | 38, 52 |
| Protocol (no new surface; constant; existing `modeChanged` shape; `PROTOCOL_VERSION` +1; hello mismatch; `staleNotice` second guard) | 20, 42, 43, 48, 50 |
| R1 | 20, 21 |
| R2 (fields; acknowledged default or `unknown`; onboarding none, first; held always for any other chat; otherwise only fallbacks and F7; no content) | 06, 26, 39, 40, 41 |
| R2 both refusals: `autoUnavailable` (A3 M7's order) | 03, 05, 39 |
| R3 | 21, NR3 |
| PR split and order | 50, 55 |
| Tests line ($0; separate agent; CI-like) | 01, 02 |
| N1 | 03, 04, 08, 10, 12, 19 |
| N2 | 03, 04, 13 |
| N3 | 14, 15, 16, 17 |
| N4 | 30, 31, 32 |
| N5 | 33 to 38 |
| N6 | 04, 21 |
| N7 | 55 |
| N8 | 42, 45 |
| N9 | 46, 47 |
| N10 | 23, 24 |
| O8-A1 | 03, 08 |
| O8-A2 | 14 to 18 |
| O8-A3 | 20 to 24, 53 |
| O8-A4 | 26, 27, 28 |
| O8-A5 | 30, 31, 32 |
| O8-A6 | 33, 34, 35 |
| O8-A7 | 39, 40, 41 |
| O8-A8 | 42, 43, 45, 46, 48, 49 |
| O8-A9 | 46, 47 |
| O8-A10 | 06 ([I] row with O7) |
| Settled O8-Q1 (silent) | 40 |
| Settled O8-Q4 (seq-1 record; failed write leaves Ask) | 20, 26 |
| Settled O8-Q5 (onboarding Ask) | 06 |
| Settled O8-Q6 (amend P2.4 M1) | 52 |
| Settled O8-Q7 (`PROTOCOL_VERSION` rises in PR1) | 42, 43 |
| Settled O8-Q8 (two PRs, PR1 first) | 55 |
| Settled: app draws nothing for seq-1 `modeChanged` | 53 |
| Settled: Auto released, `on` in release | 07 |
| O8-P1 (Paril, 18 Dec: (a)) | 44, 46 |
| O8-P2 (Paril, 18 Dec: (a)) | 44 to 47, 51 |
| O8-P3 (Paril, 18 Dec: (a)) | 38, 56 |
| Test agent's questions as ruled (R2 both refusals; F1 no push; F11 first read; R2 order; crash-cut chat) | 39; 23; 56; 06; 28 |

**Coverage gaps (not automatable here, or not covered by design):**

- `on` from a real release-profile build: only SEAM-AVAIL and the [S] check of `AUTO_RELEASED`; no release build runs in tests (as in A3).
- O8-A10 runs only once O7 lands; until then step 0 is covered at the unit seam (T-O8-06).
- N7 and the release rule are merge-order rules: review only, plus the one [S] row in T-O8-55.
- The accepted same-user risk (T-O8-38, 56) is pinned, not prevented. The first readers owned by O2, O3, O6 and O7 are tested by those packages, in T-O8-56's shape.
- V4's "either half alone fails" is a mutation check on the branch; if the PR's CI can't run it, it is review only.
- The F1 hold relies on SEAM-HOLD-C; a race without the seam is not exercised (no timing test, by the noisy-runners rule).
- E7's doc notes in auto-mode.md, architecture.md and the deep dive are prose: review only.

## Spec questions (ruled by Fable, 18 Dec)

- **Q1** R2's reason when availability is `off` and the notice is unacknowledged: spec fix, `autoUnavailable`, A3 M7's order (R2). T-O8-03, 05, 39.
- **Q2** Does F1's hiding cover notifications: spec fix, yes, no notification names the chat (`chat.stateChanged` or any other push) until its first mode is set (F1). T-O8-23.
- **Q3** What counts as the config's first read: spec fix, the first `view` or `projectConfig.*` call for the project, listed by caller; daemon start and `chat.list` read none (F11). O8-P3 gains option (d), reading every config at start. T-O8-38, 56.
- **Q4** Onboarding chat versus held config in R2: spec fix, the onboarding rule comes first; the held-config rule applies to any other chat (R2). T-O8-06.
- **Q5** A chat cut off between meta and record: test-only, Ask, silently, with no R2 line (F8, F10); no spec change. T-O8-28.
