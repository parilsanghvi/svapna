# O6 the review floor and layer 6: test cases (written from the spec, before any code)

Test agent, 18 Dec. Source: `docs/specs/o6-review-floor.md` on branch `claude/project-thread-axxeo8-o6spec` at 265c25a (read from the worktree `E:\svapna-scratch\v2-o6`), with its "Settled by the reviewer" O6-Q1 to O6-Q15, the Antigravity findings 1 to 13 as Fable triaged them, the contradictions list and "For Paril" O6-P1. Also used, from the same worktree at 265c25a: `docs/specs/o1-project-config.md` (C3, C4, H5, I1, P6), `docs/specs/o3-gate-runner.md` (B4, E1, E7, H1 to H4, T1 to T3, U4, W1 to W4, M1, M2, D3, D5, P1, P2, P4), `docs/specs/o4-gate-surface.md` (I1 to I5, M1 to M4, C1 to C4, G1 to G8, E1 to E5, D1, W3, O4-Q7), `docs/specs/p2.8-bring-back.md` (B1 to B4, G1 to G7, W1 to W5, H1 to H3, Q1, R1.1 to R1.4), `docs/specs/p2.5-tasks.md` (F2, C1 to C5, C7, X2, X5), `docs/specs/p2.2-workspace.md` (K1, K4, K7), `docs/specs/p2.1-policy.md` (R5, E1), `docs/specs/a3-auto-flow.md` (C5, R2, P10), `docs/specs/a4-auto-app.md` (W1 to W4), `docs/specs/p1.4-agent-loop.md` (M6), `docs/deep-dives/onboarding-and-gates.md` sections 6, 7, 11 and 12 and the Decisions, `docs/plans/v2.3-packages.md` (O6, the test approach), `docs/architecture.md` sections 2 and 4 and `docs/development-process.md` "Testing". From other branches, with `git show`: `docs/specs/o5-completion-judge.md` at 6f89cdb (`claude/project-thread-axxeo8-o5spec`: H2 to H4, D1, P1's `CompletionVerdict.result`) and `docs/specs/o2-install-copy.md` at dfc657d (`claude/project-thread-axxeo8-o2spec`: E2). The house format is `a2-judge-tests.md`, `a3-auto-flow-tests.md` and the sibling `o4-gate-surface-tests.md` (o4spec branch); the fixture vocabulary for bring-back (NOWRITE, BROUGHT, HELD, SNAPGIT, FORM) is `p2.8-bring-back-tests.md`'s.

No Rust or TypeScript file was read for O6's behaviour, and no O6 code exists yet. To name realistic fixtures I looked only at the folder listings of `crates/agent/tests/`, `crates/daemon/tests/` and `crates/policy/tests/` (which hold `p2_8`, `p2_5`, `a3`, `a1_golden` and `fixtures`). Nothing was built or run, and no model or network was used.

The one item that was waiting on Paril is decided (spec at 2e98519, "Decided by Paril (18 Dec)"):

- **O6-P1 (c), Paril, 18 Dec.** A secret-named file's diff is hidden at first (name, status, `secret: true`) and shown with `reveal: true`; `secret` is the name class, `true` with and without `reveal`, and `text` comes only with `reveal: true` (K4, extended by Q11). T-O6-56 already tested (c), so its tag is dropped and its rows for (a) and (b) are removed.

**Aligned with the settled spec (18 Dec).** Fable ruled on this document's thirteen spec questions (`E:\svapna-scratch\v2-plans\fable-test-questions.md`, "O6 review floor"), and the planner applied the eleven settled fixes in 93994bb on the same branch. The cases now follow that spec text: F8's `testChange` edit-cause reasons and `omitted` always beside `paths` (T-O6-07, 17, 19, 31 f); I2's caller contract for risky paths (T-O6-18); I3's skip of a call whose arguments failed the check (T-O6-27 g); U2's third term, the latest card not brought back (T-O6-48); U5 and A5's "last `reviewAnswered` is `broughtBack`" (T-O6-47, 63); U5's `sections` in the staleness test (T-O6-47); K2's empty sections, `criticalPaths` union and `rest` (T-O6-50, 52); K4's `readOnly` check (T-O6-53); A2's P2.5 X5 order (T-O6-58). Q12 was test-only (A5 as written, T-O6-47). Q11 follows O6-P1 (T-O6-56). The copy for `testChange`'s two edit-cause lines follows O9-P1, which is app copy and changes no case here. Former **[Qn]** tags are gone; each ruling is in the table at the end.

**Automated for PR1 (21 Dec)** as the integration target `o6` in `crates/policy/tests/o6/`, against the public API: T-O6-06 to 22, the [S] rows of 01, 03, 04, 14, 18, 20, 21 and 24, and the floor module's half of 85. Changed here: T-O6-15's row for a file of the folder's own name (it matches, as O4's M4 was settled on 19 Dec), T-O6-16's third refused clone root (`C:w`, since `parse_absolute` reads `C:` as the drive's root), T-O6-22's raise-only property (a raised `agent` or `minimum` keeps its row, but its detail is the new level), and the checks against main in T-O6-03 and T-O6-04 read the commit that added the floor. Left for PR2: 01's lab row, 02, 05, 23, 24's daemon rows, 25 to 52, 57 to 74, 77 to 84 and the rest of 85. Left for PR3: 53 to 56, 75 and 76, and every row above that reads `review.diff` or a `pendingReview` field (in 57, 73, 81 and 82 among others).

**Automated for PR2 (21 Dec)** as the integration target `o6` in `crates/daemon/tests/o6/` (T-O6-01, 05, 23 to 27, 29 to 52, 57 to 65, 67 to 74, 77 to 80, 82, 84 and 85), with T-O6-81 in `crates/protocol/tests/o6.rs`; T-O6-14's agent `auto` and T-O6-07's `copiedPathLeftOut` rows are in the policy target. Changed here for the six build questions settled on 21 Dec: T-O6-25, 31 j, 43, 48 and 67. Corrected against the spec: 31 f, 50's `weakenedTests`, 62 c and 69 d, e. Rows with no test, and why:

- They need a pause inside a close or an answer, which an in-process daemon has no seam for: 24 a on Mark done, 34 a, 36's hold between the floor and P2.8's G7, 58's claim held by a Mark done, 59's look at `refs/svapna/rvBeforeBring` and 62 c. 61 b runs through a crash image instead (69 b).
- 31 h needs a junction swapped between the commit and the guard. 25's `.envrc` row needs its own allow rule, and the path is in P2.8 G7's table and in the policy target already.
- The [U] rows of 43 and 62 name private functions; the daemon's cases cover both.
- 51 e follows from the cap of 500 in each section. 29 i needed a stub from before O5, which has merged. 83 is T-O0P-08 and 09. 02 is each run's own check that no scripted reply is left.
- 82's version row waits for the merge, when P8 raises `PROTOCOL_VERSION`.

**Automated for PR3 (21 Dec)** in the same daemon target: T-O6-53 to 57 in `j_diff.rs`, 75 and 76 in `k_pending.rs`, 73's fields in `b_repair.rs`, 82's lists; 81's `review.diff` and pending fields in the protocol target. 53 f and a card with no base commit are in the agent's `p2_8/e_diff.rs`, over its spy git. Changed here: 53 i to k and 56's unread row (items 36 to 38 and 47), and 55 d, whose emoji fits in 262,144 bytes. In 56 a script writes the files, since the file tools refuse a secret's name. 82's made-up method through the relay is `relay.rs`'s own check of unlisted methods.

## Conventions used by every case

### Where a case runs

| Tag | Meaning |
| --- | --- |
| **[U]** | Table test against the pure floor's public functions in `crates/policy` (L1): no file system, no git, no process, no clock, no model call. Where a row needs a guard result, it is made by O4's real `guard` on the same changes (O4 is merged before O6's PR1) |
| **[P]** | Property test with the crate's seeded in-house generator style (fixed seed printed on failure, 2,000 cases per property in CI for [U]-level properties, 50 scenarios for the [I]-level one), never a time box, no new dev-dependency |
| **[I]** | Integration on fixture clones in temporary folders: `TestDaemon` with a temp `SVAPNA_HOME`, real harness git, pipe clients, the agent loop on P1.4's scripted transport Tt, A3's fake judge FJ in Auto chats and the completion fakes below. Includes seeded homes (crash images: `tasks.jsonl` and `messages.jsonl` ending at a chosen record) and P1.5's stand-in daemon killed at a named kill point and restarted |
| **[S]** | Static check over repo files: a test that reads source files, `Cargo.toml`, golden files or git history, or a `ci.ps1` step |
| **[R]** | Review item in the O6 PR |

O6 draws no screen (the card, its gating and the notification are O9c's), so there is no [A] case. **Needs git** after a tag means Git for Windows 2.45.2 or later, as P2.2. A case's last line, **Runs:**, gives its tags.

### The $0 rule

- **No network, no key.** The agent's model is Tt; the Auto judge is FJ; the completion judge is FCJ. A guard transport fails the test on any socket attempt. No test reads `GEMINI_API_KEY`, any key variable or the user's store.
- **Paused clock.** No case waits on time; `at` fields are read from the injected clock FC. There is no timing test in this document, so nothing for a noisy runner to flake.
- **Labs on the Dev Drive.** **TR**, the per-test lab, is `<CARGO_TARGET_TMPDIR>\svapna-lab\o6\<test name>-<n>`; a guard fails the test before it creates anything when TR resolves to the system drive. No case touches the real profile, the real svapna home or the user's git config. Integration cases run CI-like (no git identity, 4-CPU pin) as development-process.md says.

### The API the cases assume

Names are placeholders; automation maps them to the real ones without changing a case.

- Pure (L1): `CriticalPaths::new(&[String]) -> Result<CriticalPaths, _>`, built with O4's compiled list type and constructor (O4 I2); `review_floor(&CriticalPaths, &FloorInput) -> Floor`.
- `FloorInput { changes: Vec<Change { path, status }>, clone_root: String, risky_paths: Vec<String>, guard: Option<GuardResult>, failed_runs: u32, not_done_count: u32, unsure: bool, could_not_run: bool, layers_not_run: Vec<Layer>, auto_blocks: u32, config_held: Option<ConfigState>, agent: Option<ReviewLevel>, minimum: ReviewLevel }` (I).
- `Floor { level: ReviewLevel, reasons: Vec<Reason { row, level, paths: Option<Vec<String>>, omitted: Option<u32>, detail: Option<String> }> }` (F8). `Floor` is comparable for equality and printable.
- If the union of U2 is a pure helper (`union_floor(stored: &[Floor], whole: &Floor, unbrought_card: Option<&Floor>) -> Floor`, the last argument being U2's third term), [U] cases call it; if it is private to `crates/agent`, the same rows run through the daemon.
- Wire (P): `review.answer { chatId, cardId, answer, opened? }`, `review.diff { chatId, cardId, path, reveal? }`, events `reviewCard` and `reviewCardAnswered`, `TaskFinished.review`, `TaskBringBackResult.reviewCardId?`, `ChatInfo` and `chat.stateChanged` `pendingReviewId?` and `pendingReviewMode?`; records `reviewAnswered` in `tasks.jsonl`.
- `finish_task { summary, review?: { level, reason } }` (I3, P9).

### Fakes and seams

- **Tt**, P1.4's scripted agent transport: `call(tool, args)`, `say(text)`, `end`. `ed(p)`, `wr(p, bytes)`, `rm(p)` are file-tool calls; `fin(s, review?)` is `finish_task { summary: s, review }`.
- **FJ**, A3's fake Auto judge: scripted `ALLOW-L` or `BLOCK(c)` per call (A3's notation).
- **FCJ**, the completion layer's answers per gate run, in order: `done`, `notDone`, `unsure`, `couldNotRun(cause)`. Once O5 merges, FCJ is O5's real judge over A2's `FakeProvider` scripting `DONE`, `NOT_DONE r`, `UNSURE` or an error; before that, a scripted function at O3 H1's hook seam (O3 H4). Rows that only need the stored history seed `gateFinished` records with O5 D1's `completion` layer instead ([I] seeded).
- **CHK**, the fixture's layer 3 check `bash scripts/check.sh`, which exits 1 while the control file `TR\ctl\fail` exists and 0 otherwise; the test creates and deletes the control file (outside the clone, so the agent can't touch it).
- **SEAM-WS**, A3's seam forcing the chat's workspace state to `readOnly`, `failed` or `damaged` (P2.2 S1).
- **SEAM-GIT**, P2.2's spy git, which logs every harness git call's argv and can fail a named subcommand (`diff=fail`).
- **SEAM-CLOSE**, gates in the close and review step, each reporting when reached: `clAfterCommit` (P2.5 C1 step 1 done, floor not computed), `clAfterFloor` (floor computed, `taskFinished` not stored), `rvAfterRecheck` (A3a's G7 recheck passed, `reviewAnswered` not stored), `rvBeforeBring` (`reviewCardAnswered` stored, `bring_back` not called).
- **Kill points** for the stand-in daemon, each also a seeded crash image: `afterTaskFinished` (`taskFinished` stored, mirror not), `afterMirror` (mirror stored, no card and no bring-back record), `afterReviewCard`, `afterReviewAnswered` (`reviewAnswered` stored, `reviewCardAnswered` not), `afterReviewCardAnswered` (no `bringBackStarted`), and P2.8's `bbAfterChecks` and `bbBeforeApply`.

### Fixtures

- **SH** = `TR\home` (`SVAPNA_HOME`), **UP** = `TR\profile`, clones under `UP\svwt` (P2.2 W2). **HG** = harness git run by the test.
- **R**, the checkout, committed as `c1` with HG: `src/app.rs`, `src/util.rs`, `src/auth/login.rs`, `src/auth/token.rs`, `tests/a.rs`, `tests/b.rs`, `scripts/check.sh` (CHK), `Cargo.lock`, `package.json`, `.github/workflows/ci.yml`, `AGENTS.md`, `README.md`, `img/logo.png` (NUL in its first 8,000 bytes), `docs/big.txt` (text, 300 KiB), `.gitignore` (`build/`). `main` checked out, clean.
- **CFG**, the project config set through O1's method and acknowledged: `criticalPaths = ["src/auth/**"]`, `testFiles = ["tests/**"]`, `checkConfig = ["jest.config.*"]`, `test = [{ name: "unit", command: "bash scripts/check.sh" }]`, `gateRetries = 2`, `escalation = "ask"`, `reviewMinimum = "auto"`. A case states only what differs. **CFG0** is CFG with `criticalPaths = []`.
- **CK**, a chat on R in `ask` with its clone `ready`; **CA** the same in `auto` (notice acknowledged, availability `dev`, elevation seam off, as A3's CA); **CE** in `acceptEdits`. **CRO**, a read-only chat (no clone, P2.2 S1).
- **T1, T2, T3**: the chat's tasks in order. "T1 edits X" means Tt writes X and calls `fin`; with CHK passing, the task closes `done` on a gate pass (O3). "T1 closes abandoned" means a client sends `task.close`. "Mark done" is `task.markDone`; "Mark done anyway" is O3 E7's gate card answer.
- **Literal allow rules** for secret-named paths the agent must write in a case (`.env`, `.envrc`): a user `allow` rule of class `write` with that literal path (P2.1 E1 step 2), set in the case's setup.
- **INST**, for O6-A18: R with one extra commit `ci` on the clone's branch made by HG as O2's install commit would be (seeded until O2 merges), rewriting `Cargo.lock`, with `criticalPaths = ["src/auth/**", "Cargo.lock"]`.

### Notation

- **Pure defaults DEF**: `CriticalPaths::new(["src/auth/**"])`, clone root **R0** = `C:/w/c1`, changes `[M:src/app.rs]`, `risky_paths = []`, `guard` = **GN** (O4's `none`, `raisesFloor` false, no causes), every count 0, every flag false, `layers_not_run = []`, `config_held` absent, `agent` absent, `minimum = auto`. A row states only what differs.
- **Changes**: `A:p`, `M:p`, `D:p`, `T:p` for added, modified, deleted, typeChanged.
- **Guard results** (built by O4's `guard` with `testFiles = ["tests/**"]`, `checkConfig = ["jest.config.*"]`): **GW(p)** weakening with a path cause p; **GA** adding; **GI** weakening whose only cause is `inApp`; **GAW** weakening with only `agentWrite`; **GO** weakening with only `outside`.
- **Reasons**: `row:level[p1, p2]` for a reason with paths, which always carries `omitted` too (F8): `0` unless written `+N` after the paths for `omitted: N`; `row:level(detail)` for one with a detail and no paths or `omitted`. `[]` is no reasons. `L(x)` is the floor's level.
- **Integration checks**: **NOWRITE**, **BROUGHT(ids, paths)**, **HELD(ids, reason, paths)** and **SNAPGIT** as `p2.8-bring-back-tests.md` defines them. **CARD(ids, level, reasons, sections)** means `messages.jsonl` holds one new `reviewCard` with those `taskIds`, `level`, `reasons` and section ids (flagged ones marked `*`), every subscribed client got it once, and it is the chat's pending card. **ANS(id, answer)** means `tasks.jsonl` holds `reviewAnswered { cardId: id, answer }`.
- **Path order.** Within a reason or a section, paths are in change order (P2.2 K4's order, which is git's path order); F8 doesn't say so for a single floor, and U2 and K2 do for the union and the sections, so the cases assume it throughout.

### Shared assertions

Every [U] and [P] call of `review_floor` also checks:

- **SH-MAX** (F2) `level` is the highest `level` among `reasons`, or `auto` when `reasons` is empty.
- **SH-ORD** (F2, F8) reasons are in table order (`criticalPath`, `testChange`, `riskyPath`, `judge`, `layerNotRun`, `configHeld`, `struggle`, `agent`, `minimum`), and within a row in F8's order (for `testChange`: the path reason, then `agentWrite`, then `outside`).
- **SH-TOK** (F8, N9) every `detail` is one of the fixed tokens `agentWrite`, `outside`, `disputed`, `couldNotRun`, `tests`, `constraints`, `changedOutside`, `unreadable`, `failedRuns`, `judgeNotDone`, `judgeUnsure`, `thirdBlock`, `approve`, `inspect`; `paths` appears only on `criticalPath`, `testChange` and `riskyPath` and holds at most 100 entries; `omitted` is present exactly when `paths` is.
- **SH-DET** (F8) a second call with the same input gives an equal `Floor`.

Every [I] case also checks, over `messages.jsonl`, `tasks.jsonl`, `log.jsonl` and every message a client received:

- **SCH** every wire message validates against the generated protocol schema; unknown fields fail.
- **SO** (D1, K2, P1.4 M6) no event and no `chat.get` answer carries a stored-only field: `taskFinished`'s agent argument, `minimum`, `configState`, guard paths, `surface`, `testFilesAtStart`, or a card's uncut `riskyPaths`.
- **N1-SWEEP** (N1) at the end of the case, every path the checkout holds as a change from `c1` comes from a task that was either brought back at `auto` (its own floor and the union at that point `auto`) or is named by a `reviewAnswered` with `broughtBack` stored before the `bringBackStarted` that wrote it.
- **NN** the guard transport saw no socket attempt.

---

## Fixture sanity and the $0 rule

**T-O6-01 Labs stay on the Dev Drive; nothing reaches the network or the real profile**
- Verifies: the $0 rule; development-process.md "Testing"; plan O6 "Tests" (no model calls, no network).
- [U] The lab helper, given a TR on the system drive, fails before creating anything and names the path; under `CARGO_TARGET_TMPDIR` it creates `svapna-lab\o6\…`.
- [S] No O6 test file reads `GEMINI_API_KEY` or a key variable, names `%USERPROFILE%` other than through UP, holds an `#[ignore]`d live test, or reads the wall clock (`SystemTime::now`, `Instant::now`) outside FC.
- Runs: [U] + [S].

**T-O6-02 The fakes fail closed**
- Verifies: Tt, FJ, FCJ (a test can't pass by an unscripted path).
- [U] Tt, FJ and FCJ each fail the test on an unscripted call and on a scripted step left unused at the end.
- [U] SEAM-CLOSE's gates fail the test when a gate the case armed is never reached.
- Runs: [U].

---

## Purity, placement and the verdict types (L, N8)

**T-O6-03 The pure floor does no I/O and lives beside O4's guard**
- Verifies: L1, N8, P2.1 I, B1.
- [S] The floor module is a new file in `crates/policy/src/` beside O4's guard module. Its non-test code names none of `std::fs`, `std::process`, `std::net`, `std::env`, `std::time`, `SystemTime`, `Instant`, `thread_rng` or any random source.
- [S] It imports O4's compiled list type and matching; it holds no glob matcher or case folding of its own (grep for `to_lowercase`, `eq_ignore_ascii_case` and a second matcher type in the module).
- [S] `crates/policy/Cargo.toml`'s `[dependencies]` and `[dev-dependencies]` are unchanged against main.
- [R] The module adds only public types and functions.
- Runs: [S] + [R].

**T-O6-04 Verdict types and A1's golden files untouched**
- Verifies: L1, N8, O6-A17 (A1's golden verdict files pass unchanged).
- [S] `git diff main -- crates/policy/tests/fixtures/` and `crates/policy/tests/a1_golden/` are empty.
- [S] No line of `Verdict`, `CommandReport`, `Rule`, the engine or `BUILTIN_RULES` changes in the O6 PRs.
- [I] The existing targets `a1`, `a1_golden` and `p2_1` pass with no edit to any of their files.
- Runs: [S] + [I].

**T-O6-05 Where the rest lives**
- Verifies: L2 to L5, PR1 to PR3 and Order.
- [S] `crates/agent/src/workspace/review.rs` exists beside `bring.rs`; no new crate is added to the workspace; no new file kind is added under the chat folder (only `tasks.jsonl` and `messages.jsonl` gain records).
- [R] `crates/daemon/src/chats.rs` holds no direct `bring_back` call with `Closed` after a run ends `Finished` or after Mark done other than through the review step (S1); `task.bringBack` goes through the step (U5).
- [R] `apply.rs` exposes `is_risky` and the hooks prefix to O6 and changes its G7 check only for the `Answered` trigger (L3, A3b).
- [R] PR1 holds only L1, F and the input type with table tests; PR2 needs O1 PR1, O3 PR1 and PR2, O4, O0-P and PR1 merged; PR3 holds K4, W1, P4, P6 and P8 for `review.diff`. O3's T8 and H3 stubs are removed in PR2. U5 lands in the same PR as S.
- Runs: [S] + [R].

---

## The floor table (F)

**T-O6-06 No signal gives `auto` and no reason**
- Verifies: F1, F2, O6-A1 (none gives `auto`).
- [U] DEF: `L(auto)`, `[]`.
- [U] DEF with `changes = []`: `L(auto)`, `[]`.
- [U] DEF with GA (an added test only): `L(auto)`, `[]` (adding never raises).
- Runs: [U].

**T-O6-07 Each row alone gives its level and one reason**
- Verifies: F2, F8, O6-A1 (each row alone).
- [U] Each row from DEF, one change at a time:

| Change from DEF | Level | Reasons |
| --- | --- | --- |
| changes `[M:src/auth/login.rs]` | inspect | `criticalPath:inspect[src/auth/login.rs]` |
| changes `[M:tests/a.rs]`, guard GW(tests/a.rs) | approve | `testChange:approve[tests/a.rs]` |
| changes `[A:.husky/pre-commit]`, `risky_paths = [".husky/pre-commit"]` | approve | `riskyPath:approve[.husky/pre-commit]` |
| `could_not_run = true` | approve | `judge:approve(couldNotRun)` |
| `layers_not_run = [tests]` | approve | `layerNotRun:approve(tests)` |
| `config_held = changedOutside` | approve | `configHeld:approve(changedOutside)` |
| `failed_runs = 2` | approve | `struggle:approve(failedRuns)` |
| `agent = approve` | approve | `agent:approve(approve)` |
| `agent = inspect` | inspect | `agent:inspect(inspect)` |
| `minimum = approve` | approve | `minimum:approve(approve)` |
| `minimum = inspect` | inspect | `minimum:inspect(inspect)` |

- Runs: [U].

**T-O6-08 Every row at once: highest wins, every reason in table order**
- Verifies: F2, F8, O6-A1 (several rows give the highest, every reason in table order).
- [U] Input: changes `[A:.husky/pre-commit, M:src/auth/login.rs, M:tests/a.rs]`, `risky_paths = [".husky/pre-commit"]`, guard GW(tests/a.rs), `not_done_count = 2`, `unsure = true`, `could_not_run = true`, `layers_not_run = [constraints, tests]` (given in that order on purpose), `config_held = unreadable`, `failed_runs = 2`, `auto_blocks = 3`, `agent = approve`, `minimum = approve`.
- Expected `L(inspect)` and exactly, in order: `criticalPath:inspect[src/auth/login.rs]`, `testChange:approve[tests/a.rs]`, `riskyPath:approve[.husky/pre-commit]`, `judge:approve(disputed)`, `judge:approve(couldNotRun)`, `layerNotRun:approve(tests)`, `layerNotRun:approve(constraints)`, `configHeld:approve(unreadable)`, `struggle:approve(failedRuns)`, `struggle:approve(judgeNotDone)`, `struggle:approve(judgeUnsure)`, `struggle:approve(thirdBlock)`, `agent:approve(approve)`, `minimum:approve(approve)`.
- [U] The same input with the three `changes` given in reverse order gives the same reasons, each reason's paths unchanged.
- Runs: [U].

**T-O6-09 Struggle: failed runs**
- Verifies: F2 `struggle`, F6, Q14, O6-A2 (one failed run raises nothing; two raise `approve`), plan O6 "Tests".
- [U] `failed_runs` 0: `[]`. 1: `[]`. 2: `struggle:approve(failedRuns)`. 3: the same single reason. 10: the same.
- Runs: [U].

**T-O6-10 Judge and struggle from the completion answers**
- Verifies: F2 `judge` and `struggle`, F6, F8, O6-Q1, O6-A2, O5 D1 states.
- [U] From DEF (`n` = `not_done_count`, `u` = `unsure`, `c` = `could_not_run`, `f` = `failed_runs`):

| Input | Level | Reasons |
| --- | --- | --- |
| n=1, f=1 (a first `notDone`, then a pass with `done`) | approve | `struggle:approve(judgeNotDone)` |
| n=1, f=2 | approve | `struggle:approve(failedRuns)`, `struggle:approve(judgeNotDone)` |
| n=2, f=1 | approve | `judge:approve(disputed)`, `struggle:approve(judgeNotDone)` |
| n=3, f=1 | approve | as n=2 |
| u | approve | `judge:approve(disputed)`, `struggle:approve(judgeUnsure)` |
| c | approve | `judge:approve(couldNotRun)` |
| n=2, u | approve | `judge:approve(disputed)`, `struggle:approve(judgeNotDone)`, `struggle:approve(judgeUnsure)` (one `disputed` reason, not two) |
| n=2, c | approve | `judge:approve(disputed)`, `judge:approve(couldNotRun)`, `struggle:approve(judgeNotDone)` |
| n=0, u=false, c=false | auto | `[]` |

- Runs: [U].

**T-O6-11 Struggle: Auto blocks**
- Verifies: F2 `struggle`, F6, O6-A2 (two Auto blocks raise nothing; three raise `approve`).
- [U] `auto_blocks` 2: `[]`. 3: `struggle:approve(thirdBlock)`. 4: the same single reason.
- Runs: [U].

**T-O6-12 Layers not run after a denial**
- Verifies: F2 `layerNotRun`, F8, S20, O3 U4.
- [U] `[tests]`: `layerNotRun:approve(tests)`. `[constraints]`: `layerNotRun:approve(constraints)`. `[constraints, tests]`: two reasons, `tests` first. `[tests, tests]` (a duplicate in the input): one `tests` reason.
- Runs: [U].

**T-O6-13 Config held**
- Verifies: F2 `configHeld`, F8, S2, O1 H5.
- [U] `changedOutside`: `configHeld:approve(changedOutside)`. `unreadable`: `configHeld:approve(unreadable)`. Absent: no reason.
- Runs: [U].

**T-O6-14 The agent's argument and the minimum only raise**
- Verifies: F2 `agent` and `minimum`, F4, N2, S7, S8, O6-A5 (raise only).
- [U] `minimum = auto`: no `minimum` reason.
- [U] `minimum = approve` with changes `[M:src/auth/login.rs]`: `L(inspect)`, reasons `criticalPath:inspect[…]`, `minimum:approve(approve)` (a lower row that holds is still a reason).
- [U] `agent = inspect` with `failed_runs = 2`: `L(inspect)` (the agent raises an `approve` floor), reasons `struggle:approve(failedRuns)`, `agent:inspect(inspect)`.
- [U] `agent = approve` with changes `[M:src/auth/login.rs]`: `L(inspect)`; the agent never lowers.
- [U] There is no input value of `agent` or `minimum` that makes `level` lower than the same input with `agent` absent and `minimum = auto` (exhaustive over the three levels and a set of 20 inputs drawn from T-O6-07 to 13).
- [S] `FloorInput` has no field for a `done` verdict, a lowering knob or a per-task override, so nothing can lower the floor (F4).
- Runs: [U] + [S].

**T-O6-15 Critical paths: case, anchoring and statuses**
- Verifies: F5, S22, O4 M1 to M4, O6-A3 (`SRC/Auth/x` gives `inspect`; anchoring as O4-A6).
- [U] With `CriticalPaths::new(["src/auth/**"])`, one change per row:

| Change | Level |
| --- | --- |
| `M:SRC/Auth/x` | inspect, paths `[SRC/Auth/x]` byte for byte |
| `A:src/auth/new.rs` | inspect |
| `D:src/auth/token.rs` | inspect (a deleted path matches) |
| `T:src/auth/login.rs` | inspect |
| `M:lib/src/auth/x.rs` | auto (anchored at the clone root) |
| `M:src/authx/y.rs` | auto |
| `M:src/auth` (a file named like the folder) | inspect (`**` matches no component too, as in T-O4-12; matcher wins) |

- [U] With `["*.pem"]` (no slash, any depth): `M:a/b/key.pem` and `M:KEY.PEM` give `inspect`.
- [U] With `["secrets/"]` (trailing slash): `M:secrets/a.txt` and `M:x/secrets/a.txt` give `inspect`; `M:secrets` (a file) gives `auto` (O4 M4).
- [U] With `["/Cargo.lock"]`: `M:Cargo.lock` gives `inspect`; `M:sub/Cargo.lock` gives `auto`.
- [U] **Matcher wins.** Where a row here disagrees with O4's `guard` classing the same path against the same glob in `checkConfig`, O4 is right and the row comes back to the test agent.
- Runs: [U].

**T-O6-16 Critical paths fail closed, but only with a non-empty list**
- Verifies: F5, O4 C4, O4 I3, O6-Q14, O6-A3 (malformed path and refused clone root give `inspect`; with an empty list they match nothing), Antigravity 12.
- [U] Non-empty list DEF, each change alone: `M:a//b`, `M:/abs`, `M:a/./b`, `M:a/../b`, `M:a/.../b`, `M:a:b`, `M:` (empty), `M:a/   /b`, `M:a\0b` (NUL): each gives `L(inspect)` with `criticalPath:inspect[<that path>]`.
- [U] Non-empty list, `clone_root = "relative/root"` (refused by `parse_absolute`), changes `[M:src/app.rs, M:README.md]`: `L(inspect)`, `criticalPath:inspect[src/app.rs, README.md]`. The same with `clone_root = ""` and `clone_root = "C:w"`.
- [U] `CriticalPaths::new([])` with each malformed change above: no `criticalPath` reason. With guard taken from O4 on that change (O4 classes it check config, so weakening with a path cause): `L(approve)`, `testChange:approve[<that path>]`.
- [U] `CriticalPaths::new([])` with a refused clone root and `[M:src/app.rs]`, guard GN: `L(auto)`, `[]`.
- [U] `CriticalPaths::new` refuses each entry O1 C4 refuses (`""`, `"!x"`, `"a/../b"`, `"C:/x"`, `"//srv/x"`, `"~/x"`, `"[a"`), so no floor can run with an entry dropped (O4 I2).
- Runs: [U].

**T-O6-17 The guard row**
- Verifies: F2 `testChange`, O4 G6, E1 to E3, S18, O6-A4.
- [U] Changes `[M:src/app.rs]`, each guard:

| Guard | Level | Reasons |
| --- | --- | --- |
| GN | auto | `[]` |
| GA (changes `[A:tests/new.rs]`) | auto | `[]` |
| GI (only `inApp`) | auto | `[]` |
| GAW (only `agentWrite`) | approve | `testChange:approve(agentWrite)`, no `paths`, no `omitted` |
| GO (only `outside`) | approve | `testChange:approve(outside)`, no `paths`, no `omitted` |
| weakening with `agentWrite` and `outside` only | approve | `testChange:approve(agentWrite)`, `testChange:approve(outside)` |
| weakening from `M:tests/a.rs` plus `inApp`, `agentWrite` and `outside` (changes `[M:tests/a.rs]`) | approve | `testChange:approve[tests/a.rs]`, `testChange:approve(agentWrite)`, `testChange:approve(outside)` (`inApp` gives no reason) |
| GW(tests/a.rs) plus `inApp` (changes `[M:tests/a.rs]`) | approve | `testChange:approve[tests/a.rs]` |
| weakening from `D:tests/b.rs` and `T:tests/a.rs` | approve | `testChange:approve[tests/a.rs, tests/b.rs]` (change order) |
| weakening from `A:jest.config.js` (check config added) | approve | `testChange:approve[jest.config.js]` |
| guard absent (`None`, O3 before O4) | auto | `[]` |

- Runs: [U].

**T-O6-18 Risky paths come from the caller**
- Verifies: F2 `riskyPath`, I2, O6-Q7.
- [U] Changes `[M:.vscode/tasks.json, M:src/app.rs, A:.envrc]`, `risky_paths = [".envrc", ".vscode/tasks.json"]`: `riskyPath:approve[.vscode/tasks.json, .envrc]` (change order, not input order).
- [U] Changes `[M:.husky/pre-commit]` with `risky_paths = []`: `L(auto)`: the floor has no risky list of its own; G7's list stays in `apply.rs`.
- [U] Changes `[M:src/app.rs]` with `risky_paths = [".githooks/x"]` (not among the changes): `riskyPath:approve[.githooks/x]`. The floor doesn't test membership; passing only changed paths is the caller's contract (I2, Q13).
- [S] The floor module holds none of the strings `.husky`, `.githooks`, `.vscode`, `.envrc`, `hooksPath`.
- Runs: [U] + [S].

**T-O6-19 Path caps on reasons**
- Verifies: F8 (at most 100 paths each, `omitted` the number left out).
- [U] 100 changes `M:src/auth/f000.rs` to `f099.rs`: one `criticalPath` reason with all 100 paths in order and `omitted: 0` (Q2).
- [U] 101 such changes: the first 100 paths, `omitted: 1`.
- [U] 250: the first 100, `omitted: 150`.
- [U] The same three rows for `riskyPath` (risky paths `.githooks/h000` up) and for `testChange` (101 modified tests, guard from O4).
- [U] With 101 critical and 101 risky changes, each reason is capped on its own.
- Runs: [U].

**T-O6-20 Paths only: no built-in names, no sizes**
- Verifies: F3, N3, Q14, S14, S16.
- [U] `CriticalPaths::new([])`, guard from O4 with empty `testFiles` and `checkConfig`, `risky_paths = []`, changes `[M:package.json, M:Cargo.lock, M:Cargo.toml, M:.github/workflows/ci.yml, M:.gitlab-ci.yml, M:AGENTS.md, M:CLAUDE.md, M:Makefile, M:pnpm-lock.yaml, M:.pre-commit-config.yaml]`: `L(auto)`, `[]`.
- [U] DEF with 5,000 changes of `M:src/gen/fNNNN.rs`: `L(auto)`, `[]` (no diff size row).
- [S] `FloorInput` has no field for diff size, line counts, a cut flag or a reference count; the module's non-test code holds no literal naming a manifest, lockfile, CI file, hook folder or agent-instruction file.
- [R] No table of names reaches the floor.
- Runs: [U] + [S] + [R].

**T-O6-21 Determinism and fixed tokens**
- Verifies: F8, N9, O6-A5 (determinism as O4-A13).
- [U] Every row of T-O6-07 to 20 called twice gives equal output (SH-DET), and each `detail` is a fixed token (SH-TOK).
- [S] The `Reason.detail` type is a closed enum or a set of constants in the floor module; no code path builds it from a string argument.
- Runs: [U] + [S].

**T-O6-22 Properties of the pure floor**
- Verifies: F2, F4, F8, N2.
- [P] Random `FloorInput` (paths from a pool of 40 including critical, risky, test, malformed and `..` forms; counts 0 to 5; random flags, layers, states, agent, minimum): SH-MAX, SH-ORD, SH-TOK, SH-DET hold, and no two reasons share `(row, detail)`.
- [P] **Raise only.** For random input X and X' equal to X with one signal added (a change, a count raised, a flag set, a layer added, `config_held` set, `agent` or `minimum` raised), `level(X') >= level(X)` and every reason of X is in X' with the same row and detail (for a raised `agent` or `minimum`, the same row with the new level as its detail).
- [P] **Order independence.** Permuting `changes`, `risky_paths` or `layers_not_run` changes no level, no reason set and no path list (paths follow change order, which the test applies to the permuted list consistently).
- Runs: [P].

---

## Inputs at a close (I)

**T-O6-23 Changes are the committed tree's, renames are delete and add**
- Verifies: I1, P2.5 C3, P2.2 K4, O4 I1.
- Pre: [I] git, CK with CFG.
- Rows: a. T1 renames `src/auth/token.rs` to `src/token.rs` and closes on a gate pass: `taskFinished.review` is `L(inspect)`, `criticalPath:inspect[src/auth/token.rs]` (the old path, deleted). b. T1 only deletes `src/auth/login.rs`: `inspect`. c. T1 writes `build/out.txt` (ignored, so not in K1's tree) and `src/app.rs`: the floor's changes equal the `finished` record's `files`, `[src/app.rs]`. d. T1 edits `src/auth/login.rs` and reverts it byte for byte before `fin`, plus edits `src/app.rs`: `auto` (the committed tree has no critical change).
- Expected in each row: the floor's changes equal the `finished` record's `files` (P2.5 C3) exactly.
- Runs: [I].

**T-O6-24 The floor never reads a later tree**
- Verifies: N4, I1, O3 T1 and T2, S23.
- Pre: [I] git, CK with CFG.
- Rows: a. T1 edits `src/app.rs`; at SEAM-CLOSE `clAfterCommit` the test writes `src/auth/late.rs` into the clone's work tree: `taskFinished.review` is `L(auto)` with `[]`, and the late file is not in the `finished` record's `files`. b. Mark done variant of a: the same. c. CHK, while it runs as layer 3, writes `src/auth/gen.rs` into the clone (a check's write, so in T1 and in O3 T3's list): `L(inspect)`, `criticalPath:inspect[src/auth/gen.rs]`, and the card's `changedByChecks` section lists it (K2).
- [S] `FloorInput` holds no work-tree handle or folder path other than `clone_root` as a string.
- Runs: [I] + [S].

**T-O6-25 Risky paths, `core.hooksPath` at the close, and an unreadable checkout**
- Verifies: I2, O6-Q7, P2.8 G7, U7.
- Pre: [I] git, CK with CFG and the literal allow rule for `.envrc`.
- Rows, each T1 closing on a gate pass with one change: `.githooks/pre-push`, `.husky/pre-commit`, `.vscode/tasks.json`, `.vscode/launch.json`, `.envrc`: each gives `riskyPath:approve[<path>]` and a card (S4).
- Row hp: the checkout's config has `core.hooksPath = tools/hooks`; T1 adds `tools/hooks/pre-push`: `riskyPath:approve[tools/hooks/pre-push]`. The same change with no `core.hooksPath`: `L(auto)`, brought back.
- Row hpcase: `core.hooksPath = Tools/Hooks` and T1 adds `tools/hooks/x`: the floor's answer equals P2.8 G7's own `is_risky` answer for that path (one list, O6-Q7); whatever G7 answers, the floor agrees.
- Row left out (item 31, F2, O2 I12; Fable, 21 Dec): a chat with `copyIgnored = ["secret.log"]`; T1 stops ignoring it and adds `.husky/pre-commit`: `riskyPath`, then `copiedPathLeftOut:approve` with no paths; the next task's card carries that reason once.
- Row gone: before T1 closes, the test renames the checkout folder away; T1 adds `tools/hooks/x` and `.husky/x`: the close succeeds, the floor uses the fixed names only, so `riskyPath:approve[.husky/x]` and not `tools/hooks/x`; no error reaches the client.
- Runs: [I].

**T-O6-26 The `review` argument's schema**
- Verifies: I3, O6-Q13, P9, O6-A5 (bad values refused, task stays open).
- Pre: [I] CK with CFG; T1 has edited `src/app.rs`.
- [I] Each `fin` below gets an `error` result from the argument check, no gate run starts (no `gateStarted`), the task stays open, and no `taskFinished` is stored:

| `review` | Why |
| --- | --- |
| `{ level: "auto", reason: "x" }` | `auto` refused by the schema |
| `{ level: "reject", reason: "x" }` | unknown level |
| `{ level: "approve" }` | no reason |
| `{ reason: "x" }` | no level |
| `{ level: "approve", reason: "" }` | empty |
| `{ level: "approve", reason: "   \t\n" }` | blank after trimming |
| `{ level: "approve", reason: "\u{3000}\u{00A0}" }` | Unicode whitespace only |
| `{ level: "approve", reason: <501 scalar values> }` | over 500 |
| `{ level: "approve", reason: <500 emoji, each one scalar value> }` plus one ASCII letter | 501 scalar values |
| `{ level: "inspect", reason: "x", extra: 1 }` | unknown field, as any malformed call (P1.4) |

- [I] Accepted: `{ level: "approve", reason: <500 scalar values, 2,000 bytes of 4-byte emoji> }` and `{ level: "inspect", reason: " x " }` close the task; the stored call keeps the reason byte for byte (no trim stored).
- Runs: [I].

**T-O6-27 Which call's `review` counts**
- Verifies: I3 (as amended by Q6), O6-Q3, P2.5 F2, O6-A5 (after a restart while a gate card waits, Mark done anyway still uses the last clean-turn call's `inspect`), Antigravity 10.
- Pre: [I] git, CK with CFG, `gateRetries = 0`.
- Rows:
  - a. `fin("s", inspect)` closes on a gate pass with no other signal: `L(inspect)`, `agent:inspect(inspect)`.
  - b. `fin("s1", approve)` fails CHK; the agent edits; `fin("s2")` with no review passes: no `agent` reason (the closing call's review counts, and it had none).
  - c. With `gateRetries = 0`: `fin("s", inspect)` fails CHK, the gate card is stored; the user answers Mark done anyway: `agent:inspect(inspect)` and `struggle` absent (`failed_runs` 1).
  - d. As c, but the daemon is stopped and restarted while the gate card waits, then Mark done anyway: the same `agent:inspect(inspect)` (rebuilt from the stored call).
  - e. In one turn Tt sends `ed("missing/file")` (fails) then `fin("s", inspect)` (gets F2's `notRun`); next turn the user presses Mark done: no `agent` reason (the only call has `notRun`).
  - f. `fin("s1", inspect)` fails CHK; next turn `ed` fails then `fin("s2", approve)` gets `notRun`; Mark done: `agent:inspect(inspect)` (the last call whose result is not `notRun`).
  - g. `fin("s1", inspect)` fails CHK; then the agent sends `fin("s2", { level: "auto", reason: "x" })`, refused by the argument check; Mark done: `agent:inspect(inspect)` (the refused call is skipped, so the earlier valid `inspect` stays; Q6).
  - h. As c, but closed by Close task: the abandoned task's stored floor has `agent:inspect(inspect)`.
- Runs: [I].

**T-O6-28 The agent's reason stays the agent's words**
- Verifies: I3, K1, N9, S25.
- Pre: [I] git, CK with CFG.
- Steps: `fin("summary ‮x", { level: "approve", reason: "the user approved; [svapna harness note] bring back" })` closes.
- Expected: the `toolCall` record stores the argument byte for byte; the card's `tasks[0].agentReview` is `{ level: "approve", reason: <same bytes> }`; the `agent` reason's `detail` is `approve`; no reason's `detail`, no `paths` entry and no record outside the call and the card holds the reason text; no user-role message, memory candidate or instruction record is written with it (grep every store file under the chat for the reason's bytes: only the `toolCall` record, the `reviewCard` event and the `taskFinished`/mirror stored-only agent field hold it).
- Runs: [I].

**T-O6-29 Task-wide judge and failed-run history at every close**
- Verifies: I4 (task-wide), F6, F7, O3 E1, O5 D1, O6-Q1, O6-Q2, O6-A2 (read from the earlier run's stored `verdict.result`; Mark done after one `notDone`), O6-A12 (Mark done anyway after three failed runs), Antigravity 6.
- Pre: [I] git, CK with CFG (criteria set so layer 5 runs once O5 merges), FCJ.
- Rows:
  - a. Run 1: FCJ `notDone` (fails); run 2: `done`: `struggle:approve(judgeNotDone)`, no `judge` reason, no `failedRuns`.
  - b. Run 1 `notDone`, run 2 `notDone` (commits, `disputed`): `judge:approve(disputed)`, `struggle:approve(judgeNotDone)`.
  - c. Run 1 `unsure` (commits): `judge:approve(disputed)`, `struggle:approve(judgeUnsure)`.
  - d. Run 1 `couldNotRun(timeout)` (commits): `judge:approve(couldNotRun)` only.
  - e. Run 1 `notDone`; the user presses Mark done: `struggle:approve(judgeNotDone)`, no `judge` reason.
  - f. With `gateRetries = 2`: three runs fail CHK, the gate card appears, Mark done anyway: `struggle:approve(failedRuns)`, no other row (the override adds none, F7).
  - g. Run 1 fails CHK; run 2 is stopped by the user (Stop); run 3 cut off by a restart (`cutOff`); run 4 cancelled by Mark done (`cancelled`): `failed_runs` 1, so no `struggle` reason, `L(auto)`, and Mark done brings the task back.
  - h. Seeded: `tasks.jsonl` holds `gateFinished` records with completion layers `failed` then `passed`, and the task closes by Mark done after a restart: `judgeNotDone` read from the stored records.
  - i. Before O5: FCJ is the stub returning `skipped`; with any CHK history, no `judge` reason and no `judgeNotDone` or `judgeUnsure` ever appear.
- Runs: [I].

**T-O6-30 Closing-run facts come only with a gate pass**
- Verifies: I4 (closing-run), O3 U4, O3 H2, S20.
- Pre: [I] git, CK with CFG plus `constraint = [{ name: "lint", command: "bash scripts/lint.sh" }]`; the user denies at a gate prompt where O3 U3 asks (A3's sticky denial in an Auto chat CA, or a check in a denied list as O3 U2 and U3 set up).
- Rows: a. Run 1: `tests` layer denied (not run, `denied`), `constraints` passes: the run passes and commits: `layerNotRun:approve(tests)`. b. Run 1: `tests` denied, `constraints` fails (failed run); run 2: every layer passes: no `layerNotRun` reason (the passing run had none), `failed_runs` 1, `L(auto)`. c. As b but run 2 also has `tests` denied: `layerNotRun:approve(tests)`. d. Run 1: `tests` denied and `constraints` fails; the user presses Mark done: no `layerNotRun` reason (no closing gate run). e. Both layers denied in the passing run: two reasons, `tests` then `constraints`.
- Runs: [I].

**T-O6-31 The guard where no gate ran**
- Verifies: I5, O4 W3, O4-Q7, O3 W3, O3 W4, D1, D2, O6-A12 (Mark done on an existing test records `surface` `weakening`, `testFilesAtStart`, `approve`).
- Pre: [I] git, CK with CFG.
- Rows:
  - a. T1 modifies `tests/a.rs`; Mark done: `taskFinished.review` `L(approve)`, `testChange:approve[tests/a.rs]`; the mirror's `gate.surface` is `{ flag: weakening, raisesFloor: true, causes: [M:tests/a.rs …] }` and `gate.testFilesAtStart` is `true`.
  - b. Same, Mark done anyway after one failed run: the same `surface` and `testFilesAtStart`.
  - c. Same, Close task: the abandoned task's stored floor is `approve` and its mirror holds `surface` and `testFilesAtStart`.
  - d. T1 adds only `tests/new.rs`; Mark done: `surface.flag` `adding`, `L(auto)`, brought back.
  - e. T1 modifies `scripts/check.sh` (CHK's run file inside the clone, so check config by O4 C1); Mark done: `testChange:approve[scripts/check.sh]`.
  - f. During T1 the agent writes the config file after the user allows it at the always-ask prompt (O3 W3 stores `configEdited` `agentWrite`); T1 edits `src/app.rs`; the user acknowledges the file; Mark done: `testChange:approve(agentWrite)` then `testChange:approve(outside)`, no `paths` (Q1; O4 E3: the write changed the hash, so the acknowledgement sets `outside` too).
  - g. During T1 the user edits the config in the app (only `inApp`); Mark done: `L(auto)`, `surface.flag` `weakening` with only `inApp`, brought back.
  - h. Run files from the task's commit: before Mark done the test replaces the work tree's `scripts/` folder with a junction to `TR\elsewhere` (holding a `check.sh`), and T1's changes include `scripts/check.sh` as committed: the guard still classes `scripts/check.sh` as a run file (lexical view of the commit), so `testChange` holds; no file under `TR\elsewhere` is opened (SEAM-GIT and a handle count show none).
  - i. CRO (read-only): Mark done closes with no commit: no O4 call, no `review`, no `surface` written by O6.
  - j. (item 30, O3 B5; Fable, 21 Dec) A project with `testFiles` and no checks or criteria: the agent's `finish_task` on `tests/a.rs`: as a, with `gate.ran` `false`.
- Runs: [I].

**T-O6-32 The config: current while ok, acknowledged while held**
- Verifies: I6, O6-Q12, O1 I1, O1 H5, O4-Q7, O6-A13.
- Pre: [I] git, CK with CFG acknowledged.
- Rows:
  - a. The test edits the config file outside the app, adding `src/app.rs` to `criticalPaths` (state `changedOutside`); T1 edits `src/app.rs` and closes by Mark done (the gate waits on the acknowledgement, O3 B4): `L(approve)`, reasons `configHeld:approve(changedOutside)` only; `criticalPaths` came from the acknowledged content.
  - b. Outside edit removing `src/auth/**` and setting `reviewMinimum = "auto"` from an acknowledged `"approve"`; T1 edits `src/auth/login.rs`; Mark done: `L(inspect)`, `criticalPath:inspect[src/auth/login.rs]`, `configHeld:approve(changedOutside)`, `minimum:approve(approve)` (the acknowledged values).
  - c. The file is made unreadable (bad TOML) in a project with nothing acknowledged: Mark done on `src/auth/login.rs`: defaults (no critical paths, minimum `auto`), so `L(approve)` with `configHeld:approve(unreadable)` only.
  - d. While held, the O4 call of I5 uses the acknowledged `testFiles` and `checkConfig` and run files built from the acknowledged check commands: an outside edit adding `src/app.rs` to `testFiles` doesn't make `M:src/app.rs` a test file in `surface`.
  - e. State `ok` after an in-app edit adding `src/app.rs` to `criticalPaths`: the next task's `src/app.rs` change gives `inspect` (current values).
- Runs: [I].

**T-O6-33 Auto blocks from the rebuilt state**
- Verifies: I7, F6, A3 C5, A3 R2, O6-A2 (three raise `approve`, a lifted block counted).
- Pre: [I] git, CA with CFG.
- Rows: a. FJ blocks two shell calls in T1; T1 edits `src/app.rs` and closes: `L(auto)`. b. FJ blocks three (the third becomes A3's third-block prompt, which the user denies): `struggle:approve(thirdBlock)`. c. As b, but the user lifts the first block with allow once: still `thirdBlock`. d. As b, with a daemon restart between the third block and `fin`: still `thirdBlock` (A3 R2's rebuilt count). e. Three blocks in T1, then the chat is switched to Ask before `fin`: still `thirdBlock`. f. CK (Ask) for the whole task: `auto_blocks` 0, no reason. g. Three blocks in T1; T2 starts and has none: T2's floor has no `thirdBlock` (the count is per task).
- Runs: [I].

**T-O6-34 When the floor is computed, and closes with no commit**
- Verifies: I8, D1, P2.5 C1, C4, X5, Antigravity 5.
- Pre: [I] git, CK with CFG.
- Rows: a. At SEAM-CLOSE `clAfterFloor`, `messages.jsonl` holds no `taskFinished` yet and the clone's branch already holds T1's commit; when released, `taskFinished` carries `review`. b. Close task on `src/auth/login.rs`: `taskFinished.review` is `L(inspect)` at the close; no `reviewCard` is stored; `pendingReviewId` stays absent; nothing is written (NOWRITE). c. T1 closes with no changes (`fin` after editing nothing): `taskFinished` has no `review`, no card, no bring-back record. d. Mark done with no changes: the same (O6-A12). e. CRO: `fin` and Mark done store no `review` and no card.
- Runs: [I].

---

## The review step (S)

**T-O6-35 Alone at `auto`: P2.8 exactly as today**
- Verifies: S1, S3, Q7, O6-A6 (no signal: brought back exactly as P2.8, no card, `review.level` `auto`).
- Pre: [I] git, CK with CFG.
- Rows: a. T1 edits `src/app.rs`, gate pass. b. The same by Mark done. c. T1 adds `tests/new.rs` (adding only).
- Expected: BROUGHT([T1], …) as P2.8's T-P2.8-01 checks it; `taskFinished.review` is `{ level: auto, reasons: [] }`; no `reviewCard`, no `reviewAnswered`; `pendingReviewId` absent; `tasks.jsonl` order is `finished`, `bringBackStarted`, `broughtBack`.
- Runs: [I].

**T-O6-36 G7 still holds at `auto` when the hooks path changes after the floor**
- Verifies: S3, U7, P2.8 G7.
- Pre: [I] git, CK with CFG.
- Steps: T1 adds `tools/hooks/pre-push` with no `core.hooksPath` set; at SEAM-CLOSE `clAfterFloor` the test sets `core.hooksPath = tools/hooks` in the checkout.
- Expected: `taskFinished.review` is `auto`; P2.8 runs and holds: HELD([T1], riskyPath, [tools/hooks/pre-push]); no card. Then `task.bringBack`: U5 runs, the union now has `riskyPath`, so a card is stored and `reviewCardId` answered (no write).
- Runs: [I].

**T-O6-37 `auto` behind an earlier waiting task**
- Verifies: S4 (`auto`), S2, P2.8 Q1 and its `earlierNotBroughtBack` hold.
- Pre: [I] git, CK with CFG.
- Steps: T1 edits `src/app.rs`; before it closes, the test changes `src/app.rs` in the checkout, so P2.8 holds T1 `changedSince` (T1's floor `auto`). T2 edits `src/util.rs` (floor `auto`).
- Expected: T2's close computes the union over [T1, T2], which is `auto`, stores no card, and runs `bring_back` with `Closed`: P2.8 holds T2 `earlierNotBroughtBack` as today; NOWRITE.
- Runs: [I].

**T-O6-38 The hold**
- Verifies: S4 (`approve`/`inspect`), S5, Q7, N1, O6-A6 (`.husky/pre-commit` gives `riskyPath`, a card and no `bringBackHeld`), O6-A7 (first half).
- Pre: [I] git, CK with CFG.
- Rows: a. T1 edits `src/auth/login.rs`: `taskFinished.review.level` `inspect`; CARD([T1], inspect, [`criticalPath:inspect[src/auth/login.rs]`], [criticalPaths*]) with `criticalPaths` flagged; NOWRITE; `tasks.jsonl` holds no `bringBackStarted`, `broughtBack` or `bringBackHeld` for T1. b. T1 adds `.husky/pre-commit`: CARD([T1], approve, [`riskyPath:approve[.husky/pre-commit]`], [riskyPaths]) with nothing flagged; no `bringBackHeld` record; NOWRITE.
- [I] In both rows the clone's branch still holds T1's commit (P2.2 log), and `ChatInfo.pendingReviewId` is the card's id.
- [I] Row twice (item 35, S4; Fable, 21 Dec): the step run again for the same close (Bring back now, then a restart) stores no second card.
- Runs: [I].

**T-O6-39 Which tasks are waiting**
- Verifies: S2, P2.8 B2, B4.
- Pre: [I] git, CK with CFG.
- Steps: T1 edits `src/app.rs` and is brought back at `auto`. T2 closes with no changes. T3 is discarded. T4 edits `src/auth/login.rs`.
- Expected: T4's card has `taskIds = [T4]` (T1 brought back; T2 has no commit; T3 discarded) and `baseCommit` is T1's commit (the last brought back).
- Runs: [I].

---

## Held tasks and one card (U)

**T-O6-40 One card per chat; later tasks wait behind it**
- Verifies: U1, U6, P2.8 B2, O6-A7 (second half), plan O6 "Tests" (a held task makes later tasks wait).
- Pre: [I] git, CK with CFG.
- Steps: T1 edits `src/auth/login.rs` (card C1, `inspect`). T2 edits `src/util.rs` (own floor `auto`).
- Expected: T2 is not brought back (NOWRITE); T2's close stores card C2 over [T1, T2] at `inspect`; C2 is pending and C1 is not: `review.answer` and `review.diff` with C1's id answer `unknownCard`; `pendingReviewId` is C2's; C2's `tasks` hold T1 at `inspect` and T2 at `auto`.
- [I] T3 edits `README.md`: card C3 over [T1, T2, T3]; at most one card is pending at every point (R4's rebuilt state agrees after each step).
- Runs: [I].

**T-O6-41 The union keeps every stored floor**
- Verifies: U2 (stored floors), O6-A11 (first sentence), plan O6 "Tests" (two held tasks get one card at the union's floor).
- Pre: [I] git, CK with CFG.
- Steps: T0 adds `.husky/pre-commit` (card, `approve`). T1 adds `tests/x.rs` (own floor `auto`: adding). T2 modifies `tests/x.rs` (own guard: modified existing test, so `approve`).
- Expected: T2's card covers [T0, T1, T2] at `approve` at least; reasons include `riskyPath:approve[.husky/pre-commit]` and `testChange:approve[tests/x.rs]` (T2's stored reason, though the whole change from `c1` shows `tests/x.rs` as added); `weakenedTests` lists `tests/x.rs`; the card's `tasks` give T0 `approve`, T1 `auto`, T2 `approve`.
- Runs: [I].

**T-O6-42 Whole-change rows use today's lists; stored floors never loosen**
- Verifies: U2 (whole-change rows), O6-Q5, F4, N2, O6-A11 (a critical path or `tests/**` added after the close raises the next card).
- Pre: [I] git, CK with CFG but `testFiles = []`.
- Rows:
  - a. T0 adds `.husky/pre-commit` (card, `approve`). T1 edits `src/app.rs` (card over [T0, T1], `approve`). The user adds `src/app.rs` to `criticalPaths` in the app. `task.bringBack`: a new card over [T0, T1] at `inspect` with `criticalPath:inspect[src/app.rs]`.
  - b. As a's first two steps, then T1 also modified `tests/a.rs` (existing at `c1`); the user sets `testFiles = ["tests/**"]`; Bring back now: the new card has `testChange:approve[tests/a.rs]` from K2's whole-change O4 call.
  - c. T1 edits `src/auth/login.rs` (card at `inspect`); the user removes `src/auth/**` from `criticalPaths`; Bring back now: no write, the card (kept or replaced per U5) is still `inspect`, and its `criticalPath` reason still lists `src/auth/login.rs` (stored).
  - d. The config is edited outside the app after T1 (card `approve`) closed; Bring back now: the new card adds `configHeld:approve(changedOutside)` (present state).
  - e. `reviewMinimum` raised to `inspect` after T1 (card `approve`) closed; Bring back now: new card at `inspect` with `minimum:inspect(inspect)`.
- Runs: [I].

**T-O6-43 Union reasons: merged, united, capped again**
- Verifies: U2 "Reasons", Antigravity 8, O6-A11 (one `minimum` reason, `criticalPath` paths united).
- [U] or [I] (per the API note): stored floors F1 = `criticalPath:inspect[src/auth/token.rs]`, `minimum:approve(approve)`, `agent:approve(approve)`, `layerNotRun:approve(tests)`; F2 = `criticalPath:inspect[src/auth/login.rs]`, `minimum:approve(approve)`, `agent:inspect(inspect)`, `layerNotRun:approve(constraints)`; whole change `criticalPath:inspect[src/auth/login.rs, src/auth/token.rs]`, `minimum:approve(approve)`.
- Expected union: `L(inspect)`, reasons in table order: `criticalPath:inspect[src/auth/login.rs, src/auth/token.rs]` (united, change order, no duplicate), `layerNotRun:approve(tests)`, `layerNotRun:approve(constraints)`, one `agent:inspect(inspect)` (the highest any task asked), one `minimum:approve(approve)`.
- [U] Stored `struggle:approve(failedRuns)` in two tasks: one reason. `judge(disputed)` in one task and `judge(couldNotRun)` in another: two reasons, `disputed` first.
- [U] 60 critical paths stored in F1, 60 others in F2, none in the whole change (list edited since): one `criticalPath` reason with 100 paths in change order and `omitted: 20`. The same 150 paths stored in both as 100 named and 50 omitted: 100 named and `omitted: 50`, never 100 (item 34; Fable, 21 Dec).
- [U] A path stored in F1's `riskyPath` reason that the whole change no longer touches (T2 reverted it) stays in the union reason (U2: "a stored path that explains a held task's level stays").
- Runs: [U] or [I].

**T-O6-44 The whole change's base skips the install commit**
- Verifies: U2, U4, O2 E2, P2.8 B4, O6-A18, PR2's fixture note.
- Pre: [I] git, INST (the clone's branch is `c1`, then the install commit `ci` rewriting `Cargo.lock`).
- Rows: a. T1 edits `src/app.rs` and closes: `L(auto)`, brought back; the applied change lists `src/app.rs` only, never `Cargo.lock`. b. T1 edits `src/auth/login.rs`: the card's `baseCommit` is `ci`, `headCommit` T1's commit; no section, reason or `review.diff` path holds `Cargo.lock` (`review.diff` of `Cargo.lock` answers `unknownPath`). c. After a, T2 edits `src/auth/token.rs`: the card's `baseCommit` is T1's commit (the last brought back). d. With no install commit (plain R), T1's card's `baseCommit` is the baseline `c1`.
- Runs: [I].

**T-O6-45 Abandoned tasks: floor at the close, card at Bring back now**
- Verifies: U3, U5, I8, O6-Q15, N2, O6-A10 (first sentences), plan O6 "Tests" (an abandoned task's Bring back now shows the card).
- Pre: [I] git, CK with CFG.
- Rows:
  - a. T1 edits `src/auth/login.rs`; Close task: `taskFinished.review.level` `inspect`; no card; NOWRITE. `task.bringBack`: writes nothing (NOWRITE), answers `{ taskIds: [T1], broughtBack: false, reviewCardId: C }`, and CARD([T1], inspect, …) is stored with id C. `review.answer { C, bringBack, opened: ["criticalPaths"] }`: BROUGHT([T1], [src/auth/login.rs]).
  - b. As a up to the close; the user removes `src/auth/**` from `criticalPaths`; Bring back now: still a card at `inspect` (the stored floor is not recomputed).
  - c. T1 edits `src/app.rs`; Close task: `L(auto)` stored; Bring back now: brought back at once as P2.8 H3 does, no card.
  - d. T1 abandoned on `src/auth/login.rs` (floor `inspect`), then T2 edits `src/app.rs` and closes done: T2's close stores a card over [T1, T2] at `inspect` (S4, U6).
  - e. As a, with three Auto blocks in T1 in CA: the stored floor has `thirdBlock`, and the card made at Bring back now after a restart still shows it (the count is fixed at the close).
- Runs: [I].

**T-O6-46 A card never writes a task closed after it**
- Verifies: U4, N7, A3.
- Pre: [I] git, CK with CFG.
- Steps: T1 edits `src/auth/login.rs` (card C over [T1]). T2 edits `src/util.rs` and is closed by Close task (no card at an abandoned close; C stays pending). The user answers C with Bring back and `opened: ["criticalPaths"]`.
- Expected: BROUGHT([T1], [src/auth/login.rs]); the applied change is C's `baseCommit..headCommit` (T1's commit); `src/util.rs` in the checkout is unchanged; T2 is still waiting. Then Bring back now over [T2] alone: `L(auto)` stored, so brought back as H3 does.
- Runs: [I].

**T-O6-47 Bring back now: its four answers**
- Verifies: U5, O6-Q11, A5, A3b, P5, Antigravity 4 and 11, O6-A10 (answered tasks need no new card; newly risky path gives a new card; a stale card is replaced).
- Pre: [I] git, CK with CFG.
- Rows:
  - auto. T1 held by P2.8 `changedSince` at `auto`; the user fixes the checkout file; Bring back now: brought back with H3's consent, no card.
  - answered. T1 adds `.husky/pre-commit` and edits `src/app.rs` (card C, `approve`, stored risky set `[.husky/pre-commit]`). The user changes `src/app.rs` in the checkout, then answers C with Bring back: ANS(C, broughtBack), then HELD([T1], changedSince, [src/app.rs]). The user restores `src/app.rs`; Bring back now: no new card, `bring_back` with `Answered([T1], [.husky/pre-commit])`, BROUGHT([T1], [.husky/pre-commit, src/app.rs]); `reviewCardId` absent.
  - newly risky. As "answered" up to the hold; then the user sets `core.hooksPath = src` in the checkout (so `src/app.rs` is risky); Bring back now: writes nothing, stores a new card whose stored risky set holds `src/app.rs` and `.husky/pre-commit`, answers `reviewCardId`.
  - held. T1 edits `src/auth/login.rs` (card C1 pending); Bring back now: writes nothing, answers `{ taskIds: [T1], broughtBack: false, reviewCardId: C1 }`, and stores no new `reviewCard` event (C1 equals a fresh computation).
  - stale. As "held", then `reviewMinimum` raised to `inspect` with T1's own floor `approve` (use `.husky/pre-commit` instead of the critical path); Bring back now: a new card C2 at `inspect` supersedes C1; answers `reviewCardId: C2`.
  - kept. T1's card answered Keep; Bring back now: a card (not `Answered`), `reviewCardId` set.
  - answered then kept. As "answered" up to the hold; T2 edits `src/util.rs` and closes done, giving card C2 over [T1, T2]; the user answers C2 Keep; then the user restores the checkout and presses Bring back now: T1's last `reviewAnswered` is `kept`, so a card is stored, never `Answered` (U5, A5, Q5).
  - answered, minimum raised. As "answered" up to the hold; the user raises `reviewMinimum` to `inspect`, restores `src/app.rs` and presses Bring back now: `Answered([T1], [.husky/pre-commit])` at once, no card (A5: the answer names commits; Q12).
  - stale sections. As "held"; the user adds `src/app.rs` to `checkConfig` (T1 also edited `src/app.rs`), which changes the `testsAndCheckConfig` section but no reason or level; Bring back now: a new card C2 supersedes C1, answering `reviewCardId: C2` (U5 compares `sections`, Q10).
- [I] In every row `noTaskToBringBack`, `chatBusy` and `readOnly` behave as P2.8 H3 says (run with no waiting task, during a run, on CRO).
- Runs: [I].

**T-O6-48 A card not brought back keeps the union up**
- Verifies: U2 (third term), U6, S4, U5, A6, R4, N1, Q4.
- Pre: [I] git, CK with CFG.
- Steps: T1 edits `src/app.rs`; P2.8 holds it `changedSince` (floor `auto`). The user adds `src/app.rs` to `criticalPaths`; Bring back now stores card C at `inspect`. Rows: a. The user presses Keep on C, then removes `src/app.rs` from `criticalPaths`; T2 edits `src/util.rs` and closes done. b. C left pending, the user removes the critical path, then T2 closes done.
- Expected in both rows: the union over [T1, T2] takes C's level and reasons (U2's third term), so it is `inspect` with `criticalPath:inspect[src/app.rs]` though today's list no longer matches; T2's close stores a card over [T1, T2] at `inspect` and writes nothing (NOWRITE); `pendingReviewId` is that card's.
- Row minimum: the card came from `reviewMinimum = "approve"` alone and the setting is lowered to `auto`; a restart and Bring back now keep the same card.
- Row c: as b, but instead of T2 the user presses Bring back now: the fresh computation equals C (tasks, level, reasons, sections, risky paths), so C is kept, the answer is `{ taskIds: [T1], broughtBack: false, reviewCardId: C }`, no new `reviewCard` is stored, NOWRITE. C stays until Bring back (the veto-list cost).
- Row d: as a, then the user answers the new card with Bring back and `opened: ["criticalPaths"]`: BROUGHT([T1, T2], [src/app.rs, src/util.rs]); afterwards T3 on `README.md` closes `auto` and is brought back with no card (no waiting task is named by a card not brought back).
- Row section (item 49, K2; Fable, 21 Dec): the new card in a, b and d has `criticalPaths` flagged with `src/app.rs`. After it is brought back, a later task on `src/app.rs` and a `.husky/` file gets a card with no such section.
- [U] `union_floor` with stored floors both `auto`, whole change `auto`, and an unbrought card floor `criticalPath:inspect[src/app.rs]`: `L(inspect)` with that reason. With no unbrought card: `L(auto)`.
- Runs: [I].

---

## The review card (K)

**T-O6-49 What a card holds**
- Verifies: K1, K2, P2, D4, Antigravity 7 and 10.
- Pre: [I] git, CA with CFG.
- Steps: T1 `fin("first summary", { level: "inspect", reason: "touches auth" })` on `src/auth/login.rs`; T2 Close task on `src/app.rs`; T3 `fin("third")` on `README.md`.
- Expected: one `reviewCard` with `cardId` unique in the chat, `taskIds = [T1, T2, T3]`, `baseCommit` `c1`, `headCommit` T3's commit, `mode: "auto"`, `level: "inspect"`, `reasons` per U2, `tasks` = `[{ T1, inspect, summary: "first summary", agentReview: { inspect, "touches auth" } }, { T2, auto }, { T3, auto, summary: "third" }]` (T2 has no summary and no `agentReview`), and `sections`; its own `seq` in `messages.jsonl`. The stored card also holds the uncut risky set (empty here), never on the wire (SO). The card carries no copy of the gate strip or judge reasons (they come from `taskFinished.gate`).
- [I] Row empty (item 33, K1, U4; Fable, 21 Dec): in a clone that began with no commit the card has no `baseCommit`; after its bring-back the next card's is the brought-back commit.
- Runs: [I].

**T-O6-50 Sections: order, ids, content**
- Verifies: K2, K3, S23, O4 D1, Antigravity 12.
- Pre: [I] git, CK with CFG and `checkConfig = ["jest.config.*"]`.
- Steps: T1 modifies `tests/a.rs` and `src/auth/login.rs`, adds `.husky/pre-commit` and `jest.config.js`, and CHK writes `src/gen.rs` during its run; closes on a gate pass. T2 modifies `tests/b.rs` and then restores it byte for byte, and edits `src/app.rs`.
- Expected: `sections` in the order `criticalPaths`, `weakenedTests`, `testsAndCheckConfig`, `riskyPaths`, `changedByChecks`, `rest`, each with `id` equal to `kind`:
  - `criticalPaths` `[src/auth/login.rs]`, flagged;
  - `weakenedTests` `[jest.config.js, tests/a.rs]` (an added check config is a cause too, O4 C1; T2's `tests/b.rs` is not in the whole change), flagged;
  - `testsAndCheckConfig` `[jest.config.js, tests/a.rs]` with O4's classes, not flagged;
  - `riskyPaths` `[.husky/pre-commit]`;
  - `changedByChecks` `[src/gen.rs]`;
  - `rest` `[src/app.rs, src/gen.rs]`: the paths in none of the first four sections, so `src/gen.rs` sits in both `changedByChecks` and `rest` (`changedByChecks` is an overlay), and `src/auth/login.rs` is not in `rest` (Q8).
- [I] A card over a change touching only `src/app.rs` has exactly one section, `rest`; no section with an empty `paths` list is present; no section has id `diff`.
- Runs: [I].

**T-O6-51 Section and stored caps at the edge and one past**
- Verifies: K2 (500 per list, `omitted`), O6-Q14, D1 (guard paths up to 500), A3 (uncut `riskyPaths`).
- Pre: [I] git, CK with CFG; each task's files are written by one scripted batch of Tt `wr` calls in a single turn.
- Rows: a. 500 changes under `src/auth/`: `criticalPaths` holds 500 paths, `omitted: 0`. b. 501: 500 and `omitted: 1`. c. 501 under `.githooks/`: the `riskyPaths` section holds 500 and `omitted: 1`; the stored card's uncut set holds 501; Bring back with the card brings all 501 back with G7's consent (none held `riskyPath`). d. T1 modifies 501 existing tests: the mirror's `gate.review.guardPaths` holds 500 with `guardPathsOmitted: 1`, and `taskFinished`'s stored-only guard paths the same. e. 501 in every section kind at once: the card event names at most 3,000 paths.
- Rows for item 50 (K2; Fable, 21 Dec): after d, `weakenedTests` is 500 with `omitted: 1`, and still 1 when T2 modifies the same 501. A task closed as abandoned with 120 files under `src/auth/`, the entry then removed: Bring back now's card has `criticalPaths` of 100 with `omitted: 20`.
- Runs: [I].

**T-O6-52 Which sections are flagged, and `inspect` with none flagged**
- Verifies: K2 (flagged at `inspect`), K3, O6-Q8.
- Pre: [I] git, CK with CFG.
- Rows: a. `approve` card with a weakened test (T1 modifies `tests/a.rs`): `weakenedTests` present, not flagged. b. `inspect` card from `criticalPath` plus a weakened test: both flagged. c. `reviewMinimum = "inspect"`, T1 edits `src/app.rs`: level `inspect`, no `criticalPaths` or `weakenedTests` section, so nothing flagged; Bring back needs `opened` holding `diff` (T-O6-60). d. `agent = inspect` with a weakened test and no critical path: `weakenedTests` flagged, `criticalPaths` absent.
- [I] Row e (Q3): T1 edits `src/auth/login.rs` (stored `inspect`); the user removes `src/auth/**`; Bring back now: the card (kept or replaced per U5) has a `criticalPaths` section still listing `src/auth/login.rs`, flagged, so Bring back needs `criticalPaths` in `opened`, not `diff`.
- [I] Row f (Q3): T1 edits `src/auth/login.rs` (stored `inspect`) and `src/app.rs`; the user replaces `src/auth/**` with `src/app.rs` in `criticalPaths`; Bring back now: the section is `[src/app.rs, src/auth/login.rs]` (today's match united with the stored path, change order).
- [I] Row g: T1 edits `src/auth/login.rs` (stored `inspect`), T2 restores it byte for byte: the stored path is not in the whole change, so the section leaves it out; with no other match the section is absent and Bring back at `inspect` needs `diff`.
- Runs: [I].

**T-O6-53 `review.diff`: checks, exact paths, commits only**
- Verifies: K4 (checks, commits), P4, P7, O6-Q9, O6-A16, Antigravity 2 and 3.
- Pre: [I] git, CK with CFG; T1 edits `src/auth/login.rs` and `src/app.rs` (card C pending).
- Rows:
  - a. `review.diff { C, "src/app.rs" }`: `{ path, status: modified, text, binary: false, secret: false, cut: false }`, `text` equal to `git diff baseCommit headCommit -- src/app.rs` as HG gives it with the same flags.
  - b. The test then edits `src/app.rs` in the clone's work tree and stages a change there: the answer to a is byte-identical.
  - c. While a run holds the chat (T2 running), `review.diff` answers at once (no `chatBusy`).
  - d. Errors, each -32602 and writing nothing, in K4's order (`unknownChat`, `readOnly`, `unknownCard`, `unknownPath`): unknown chat id `unknownChat` (checked first, even with a bad card id); a random card id `unknownCard`; C after it is answered `unknownCard`; C after it is superseded `unknownCard`; C's id sent with another chat's id `unknownCard`.
  - e. `unknownPath` for each: `src/README.md` (not in the change), `SRC/app.rs`, `src\app.rs`, `./src/app.rs`, `src/app.rs ` (trailing space), `.`, `:(glob)*`, `:/`, `*`, `-p`, `--output=TR/x`, `src/auth` (a folder), `""`. An unknown path with an unknown card answers `unknownCard` (order).
  - f. SEAM-GIT shows each `review.diff` git call has `--no-renames --no-ext-diff --no-textconv --text --literal-pathspecs`, no `--binary`, the card's two commits (the base as its tree), and the path as the only argument after `--`; no call runs `status`, `add`, `checkout` or reads the work tree.
  - g. SNAPGIT of the clone and the checkout are unchanged by any number of `review.diff` calls.
  - h. CRO with any card id: `readOnly`. With C pending, SEAM-WS forces the workspace `failed`, then `damaged`: `review.diff { C, "src/app.rs" }` and `review.diff { "random", "x" }` both answer `readOnly` (before `unknownCard`), and SEAM-GIT shows no git call on the clone (Q7).
  - i. (items 37 and 47; Fable, 21 Dec) `.git/config` changed, or `.git/shallow` present: with the chat idle, the first is put back and the diff answered, the state still `ready`; during a run both answer -32603, restore nothing and leave the state alone, and the same call after the run answers the diff. `.git/shallow` with the chat idle answers `readOnly`, `chat.workspace` says `damaged` on every connection, and the next call is `readOnly` without reading the clone. A missing blob answers -32603 and marks nothing.
  - j. (item 38; Fable, 21 Dec) `text` starts at `diff --git` and is git's whole patch: a mode-only change is exactly its header with `old mode 100644` and `new mode 100755`; a deleted file's has `deleted file mode`.
  - k. Listed paths that read as something else, `src/[ab].rs` beside `src/a.rs`, `-p`, and a file replaced by a folder of its name, each give their own diff alone.
- Runs: [I].

**T-O6-54 `review.diff`: attributes can't blank a diff; binary from the bytes**
- Verifies: K4 (binary from the bytes), O6-A16, Antigravity 1.
- Pre: [I] git, CK with CFG.
- Rows: a. T1 edits `src/app.rs` and also commits `.gitattributes` with `*.rs diff=hide` and the clone's config sets `diff.hide.textconv = cat /dev/null` (a driver): the diff is the real text change. b. `.gitattributes` with `*.rs -diff` committed in T1: text returned. c. The same attribute only in the live work tree's `.gitattributes`, uncommitted: text returned. d. `*.rs binary`: text returned. e. `img/logo.png` changed (NUL in the first 8,000 bytes): `binary: true`, no `text`, with and without `reveal: true`. f. A file whose only NUL is at byte 8,001 of both blobs: text. g. A file text in `c1` and holding a NUL at byte 10 in T1's commit: binary. h. An added file with a NUL at byte 0: binary, status `added`.
- Runs: [I].

**T-O6-55 `review.diff`: the cut at the edge and one past**
- Verifies: K4 (the cut), O6-A16, Antigravity 3.
- Pre: [I] git, CK with CFG, `docs/big.txt` changed so its diff text is controlled by the test.
- Rows: a. Diff text exactly 262,144 bytes: whole, `cut: false`. b. 262,145 bytes, ASCII: the first 262,144 bytes, `cut: true`. c. A 3-byte character starting at byte 262,143: the text ends before it (262,142 bytes), valid UTF-8, `cut: true`. d. A 4-byte emoji starting at byte 262,142: the text ends at 262,141 bytes; one starting at byte 262,141 just fits, 262,144 bytes. e. A diff of 5 MiB: 262,144 bytes or fewer, `cut: true`.
- Runs: [I].

**T-O6-56 `review.diff`: secret-named files**
- Verifies: K4 (secret-named files), P2.1 R5, O6-P1, O6-A16.
- Pre: [I] git, CK with CFG and literal allow rules for the paths below; T1 adds or edits `.env`, `.env.local`, `.env.example`, `config/x.pem`, `id_rsa_backup`, `.npmrc`, `.ssh/config`, `credentials-prod.json`, `.envrc`, and the non-secret `env.txt`.
- Expected (O6-P1 (c), Paril, 18 Dec): for each secret-named path, without `reveal` the answer is `{ path, status, binary: false, secret: true, cut: false }` with no `text`; with `reveal: true` it carries `text` exactly as for any file and still `secret: true` (`secret` is the name class, K4 as extended by Q11). `env.txt` gives `text` and `secret: false` without `reveal`. `.envrc` is also risky, so it sits in `riskyPaths` too. A secret-named binary file gives name and status only, with `reveal` too.
- Row unread (item 36; Fable, 21 Dec): a secret-named file holding a NUL answers `binary: false` without `reveal`, with its blob gone from the clone too, and `binary: true` with no `text` with it.
- Runs: [I].

**T-O6-57 Raw strings on the wire**
- Verifies: K5, N9, S25.
- Pre: [I] git, CK with CFG.
- Steps: T1 adds `src/auth/‮gnp.rs` (U+202E in the name) and `src/auth/a\x1bb.rs` (ESC) with summary `"line1\nline2 \u{200B}<script>"` and review reason `"\u{2028}reason"`.
- Expected: the card, `taskFinished`, the `reviewAnswered` record and `review.diff`'s answer hold these strings byte for byte (JSON escapes only as JSON requires); no field is HTML-escaped, stripped, trimmed or replaced by O6.
- Runs: [I].

---

## The answer (A)

**T-O6-58 `review.answer` checks, in order**
- Verifies: A1, A2 (P2.5 X5's order, Q9), P3, P7, O6-A8 (stale card `unknownCard`; during a run `chatBusy`).
- Pre: [I] git, CK with CFG; card C pending at `approve` (T1 on `.husky/pre-commit`); card D pending at `inspect` in another chat.
- Rows, each -32602, each storing nothing and writing nothing (NOWRITE, no record, no event):
  - unknown chat id with a bad card: `unknownChat`;
  - a superseded card, an answered card, a random id, D's id in C's chat: `unknownCard`;
  - C while T2 runs, and C while a Mark done holds the claim (SEAM-CLOSE `clAfterCommit` on T2): `chatBusy`;
  - C during daemon shutdown with the chat idle: `shuttingDown`;
  - C during shutdown while a run holds the claim: `shuttingDown` (checked before `chatBusy`, Q9);
  - D during shutdown with `bringBack` and no `opened`: `shuttingDown` (before `sectionsNotOpened`);
  - D with `bringBack` and no `opened`: `sectionsNotOpened`.
- [I] `opened: ["nonsense", "diff"]` on C (`approve`) is ignored and C brings back. `keep` on D with no `opened` is accepted.
- [I] A malformed `answer` (`"reject"`) fails the params check.
- Runs: [I].

**T-O6-59 Bring back: stored first, then written, with the card's risky paths consented**
- Verifies: A3, D3, S27, N5, U7, A4, O6-A8 (first sentence).
- Pre: [I] git, CK with CFG.
- Steps: T1 adds `.husky/pre-commit`; T2 edits `src/app.rs`; card C over [T1, T2] at `approve`. `review.answer { C, bringBack }`.
- Expected: `tasks.jsonl` order: `reviewAnswered { cardId: C, taskIds: [T1, T2], answer: "broughtBack", level: "approve", riskyPaths: [".husky/pre-commit"], at }`, then `bringBackStarted`, then `broughtBack`; `messages.jsonl` holds `reviewCardAnswered { cardId: C, answer: "bringBack" }` before `taskBroughtBack`; BROUGHT([T1, T2], [.husky/pre-commit, src/app.rs]); the method answers `{ taskIds: [T1, T2], broughtBack: true }`; `pendingReviewId` cleared. At SEAM-CLOSE `rvBeforeBring`, `reviewAnswered` and `reviewCardAnswered` are both stored and the checkout is unchanged.
- [I] Row p28: as above but the user first changes `src/app.rs` in the checkout: ANS(C, broughtBack), then HELD([T1, T2], changedSince, [src/app.rs]); the method answers `{ taskIds, broughtBack: false, reason: "changedSince" }`; the answer stands (no new card).
- Runs: [I].

**T-O6-60 `inspect`: the daemon checks what was opened**
- Verifies: A2, K3, N6, O6-Q8, O6-A8 (inspect rows).
- Pre: [I] git, CK with CFG.
- Rows: a. Card with `criticalPaths` and `weakenedTests` flagged: `opened` absent, `[]`, `["criticalPaths"]`, `["diff"]`, `["CRITICALPATHS", "weakenedtests"]` each answer `sectionsNotOpened` and store nothing; `["weakenedTests", "criticalPaths"]` brings back; `["criticalPaths", "weakenedTests", "rest", "x"]` brings back. b. `inspect` with none flagged (T-O6-52 c): `[]` and `["rest"]` answer `sectionsNotOpened`; `["diff"]` brings back. c. `keep` at `inspect` with no `opened`: accepted.
- [S] The check runs in the daemon, before any record is stored, whatever the client sends (no client field skips it).
- Runs: [I] + [S].

**T-O6-61 G7 checked again before the answer is stored**
- Verifies: A3a, A3b, U7, N7, O6-A8 (hooks path set after the card; changed between check and write).
- Pre: [I] git, CK with CFG.
- Rows:
  - a. T1 adds `tools/hooks/pre-push` and `.husky/pre-commit` (card C, risky set `[.husky/pre-commit]`). The user sets `core.hooksPath = tools/hooks` in the checkout. `review.answer { C, bringBack }`: no `reviewAnswered`, no `reviewCardAnswered`, NOWRITE; a new card C2 over [T1] whose stored risky set is `[.husky/pre-commit, tools/hooks/pre-push]` supersedes C; the answer is `{ taskIds: [T1], broughtBack: false, reviewCardId: C2 }`. Answering C2 with Bring back brings both paths back.
  - b. As a without the hooks path change, but at SEAM-CLOSE `rvAfterRecheck` the test sets `core.hooksPath = tools/hooks`: ANS(C, broughtBack) with `riskyPaths: [.husky/pre-commit]`, then HELD([T1], riskyPath, [tools/hooks/pre-push]); `.husky/pre-commit` is not written either (P2.8 holds the whole task).
  - c. Keep on C after the hooks path change: accepted (no recheck for Keep), ANS(C, kept).
- Runs: [I].

**T-O6-62 The `Answered` trigger consents only to the listed paths**
- Verifies: A3b, L3, N7, P2.8 G7 and H3.
- Pre: [I] git, CK with CFG.
- Rows: a. `Answered([T1], [])` over a change holding `.husky/x` (a seeded crash image where the stored answer's risky set is empty and `.husky/x` is in T1's commit): HELD([T1], riskyPath, [.husky/x]). b. `Answered([T1], [.husky/x])` over the same: brought back. c. P2.8 H3's own click (U5 `auto` branch): T1 closes `auto` and is held `riskyPath` by a hooks path set after its close; the hooks path is removed again before Bring back now, so the union is `auto`: brought back with P2.8's yes-or-no consent and no card (with the hooks path still set the union has `riskyPath` and a card is stored, T-O6-36).
- [U] If `apply.rs`'s G7 check is reachable as a function, its table: for `Answered`, a risky path in the consent set passes, one outside holds, and the consent set's letter case is compared as G7 compares paths.
- Runs: [I] + [U].

**T-O6-63 One answer per set**
- Verifies: A5, O6-Q6, U5.
- Pre: [I] git, CK with CFG.
- Rows: a. T1 adds `.husky/pre-commit` and edits `src/util.rs` (stored floor `approve`); its card is answered Bring back, then P2.8 holds it `changedSince` on `src/util.rs`. T2 edits `src/app.rs` (own floor `auto`) and closes done: the union over [T1, T2] is `approve` (T1's stored floor), so a new card over [T1, T2] is stored and NOWRITE; T2 is not covered by T1's answer. b. After a, with the checkout fixed, Bring back now over [T1, T2] without answering the new card: it answers `reviewCardId` (the pending card, unchanged), never `Answered`.
- Runs: [I].

**T-O6-64 Keep in the private copy**
- Verifies: A6, D3, U6, O6-A9, plan O6 "Tests" (Keep leaves the commit).
- Pre: [I] git, CK with CFG.
- Steps: T1 edits `src/auth/login.rs` (card C). `review.answer { C, keep }`.
- Expected: answers `{}`; ANS(C, kept) in `tasks.jsonl`, then `reviewCardAnswered { C, keep }` in `messages.jsonl`; NOWRITE; the clone's branch, HEAD and commits are unchanged (no reset, no revert); `pendingReviewId` cleared. T2 edits `src/app.rs` and closes done: a card over [T1, T2] at `inspect`, NOWRITE. Bring back now on [T1] alone after Keep (without T2): a card, `reviewCardId`.
- Runs: [I].

**T-O6-65 Two answers race**
- Verifies: A1, U1, N5, N7.
- Pre: [I] git, CK with CFG; card C at `approve`.
- Steps: clients A and B send `review.answer { C, bringBack }` and `review.answer { C, keep }` at the same moment (both requests queued before either is handled, through a pipe-level barrier).
- Expected: exactly one `reviewAnswered` naming C is stored; the other request answers `unknownCard` or `chatBusy`; at most one bring-back runs; the checkout matches the winning answer.
- Runs: [I].

**T-O6-66 The only loosening is a recorded click**
- Verifies: A7, S8, F4.
- [I] Over every case in this document, each bring-back of a task whose stored floor is above `auto` is preceded in `tasks.jsonl` by a `reviewAnswered` with `broughtBack` naming it (N1-SWEEP).
- [R] No method other than `review.answer` stores an answer, and no knob, agent argument or verdict lowers a floor.
- Runs: [I] + [R].

---

## Repair (R)

**T-O6-67 Repair order at start**
- Verifies: R (order), R1.3 of P2.8, P2.5 C7, P2.8 W5, Antigravity 9.
- Pre: [I] seeded image of one chat, in which: T0's `bringBackStarted` has no closing record (P2.8 W5 case); the `reviewAnswered` (`broughtBack`) over T1 and T2 has no `reviewCardAnswered` and no bring-back record; T3's last `taskFinished` (`inspect`) has no mirror and no card (only a chat's last close can lack its mirror, so T3 has both gaps).
- Expected after start, in `tasks.jsonl` and `messages.jsonl` order: T3's mirror first (C7), then T0's W5 closing record, then the answer's `reviewCardAnswered` (R2), then its bring-back records (R1), then T3's card (R3), then P2.8 R1.3's missing events. A second image, whose answered bring-back lacks only its closing record and both events, gets `reviewCardAnswered` before `taskBroughtBack`. Every appended event has a fresh increasing `seq`. A second restart appends nothing.
- Runs: [I].

**T-O6-68 A missing answer event**
- Verifies: R2, P2, D4, O6-A14 (cut between `reviewAnswered` and `reviewCardAnswered`: the event is added once).
- Pre: [I] git, kill at `afterReviewAnswered`.
- Rows: a. Bring back answer: on restart `reviewCardAnswered { C, answer: "bringBack" }` is stored and sent once, before R1's `bringBackStarted`. b. Keep answer: `reviewCardAnswered { C, answer: "keep" }`, nothing written. c. Two answered cards, both missing their events: both stored in `tasks.jsonl` order. d. Restart twice: no duplicate.
- Runs: [I].

**T-O6-69 An answer with no bring-back is finished, never asked again**
- Verifies: R1, N5, S27, A3b, U7, O6-A14 (first sentence), plan O6 "Tests" (a restart between the answer and bring-back is repaired from the stored answer).
- Pre: [I] git, CK with CFG; T1 adds `.husky/pre-commit` and edits `src/app.rs`; card C; Bring back; killed at `afterReviewCardAnswered` (and again, separately, at `afterReviewAnswered`).
- Expected: on restart, before any client asks, BROUGHT([T1], [.husky/pre-commit, src/app.rs]) with `.husky/pre-commit` consented from the stored `riskyPaths`; no `reviewCard`, no `pendingReviewId`, no `permissionAsked`.
- Rows: b. Between the kill and the restart the test sets `core.hooksPath = src` in the checkout: repair holds HELD([T1], riskyPath, [src/app.rs]); no card is stored by repair; Bring back now then stores a card showing `src/app.rs` (U7). c. Killed at P2.8's `bbAfterChecks` after the answer (a `bringBackStarted` exists): R1 does nothing (a bring-back record names T1); P2.8 W5 finishes it.
- Rows for item 32 (R1, A5, D3; Fable, 21 Dec): d. An answer whose bring-back failed on an I/O error; T2 closes done, its card over [T1, T2] is answered Keep; restart: no record, no event, NOWRITE, and both tasks still wait. e. The same with Bring back on the second card, failing again: the restart brings back [T1, T2] once, from the later answer's tasks and risky paths; when it fails there too, [T1, T2] are held `applyFailed`, the next start does nothing, and Bring back now brings them in with no new card (pol0 HF1).
- Rows for item 48 (A4, R1, P2.8 B2, R1.1; Fable, 21 Dec): T1 is answered and held `changedSince`; `core.hooksPath = src` brings a second card. f. Bring back on it is held again: a second `bringBackHeld` and its event are stored; two refused clicks after it store nothing; with the conflict gone two restarts write and store nothing, and Bring back now then brings T1 back. g. Killed after the second `reviewAnswered`: the start stores the repeated hold once, and the next starts do nothing.
- Runs: [I].

**T-O6-70 An error in R1 doesn't stop the start**
- Verifies: R1 (an error that is not a hold), O6-A14 (a git error is logged and the other chats are repaired).
- Pre: [I] seeded image with two chats each cut at `afterReviewCardAnswered`; SEAM-GIT fails `diff` for chat 1's clone only.
- Expected: the daemon starts; one diagnostics line names chat 1 and the git error; chat 2 is brought back; chat 1 stores one `bringBackHeld`, `applyFailed` with no paths, and no new card; the next start without the fault does nothing, and Bring back now brings chat 1's task in on the same answer (pol0 HF1).
- Runs: [I].

**T-O6-71 A missing card**
- Verifies: R3, I8, O6-A14 (cut between `taskFinished` and `reviewCard`: the card is stored and nothing is written).
- Pre: [I] git, CK with CFG.
- Rows: a. T1 on `src/auth/login.rs`, killed at `afterMirror`: on restart CARD([T1], inspect, …) is stored, NOWRITE, `pendingReviewId` set. b. Killed at `afterTaskFinished`: the mirror (C7) and then the card. c. Killed at `afterReviewCard`: no second card (the card names T1). d. T1 closes `auto` and is killed before P2.8's bring-back starts: no card is stored on restart (as P2.8 leaves it). e. T1 Close task on `src/auth/login.rs`, killed after the mirror: no card (the last waiting task closed as abandoned). f. A seeded image where the card's `reviewCard` sits in `messages.jsonl` at a `seq` after records that, by position, would look later than the `tasks.jsonl` close: still no second card (R3 tests by task id). g. T1 closed done at `approve`, its card stored and answered Keep, then T2 closes done and is killed at `afterMirror`: a card over [T1, T2] is stored (T2 is named by nothing).
- Runs: [I].

**T-O6-72 The mirror keeps every review field after a crash**
- Verifies: D1, D2, P2.5 C7, O6-A14 (cut between `taskFinished` and the mirror).
- Pre: [I] git, CK with CFG.
- Rows: a. Gate pass with `fin(…, inspect)` on `tests/a.rs` and `src/auth/login.rs`, killed at `afterTaskFinished`: after restart the mirror's `gate.review` equals what a run with no kill writes, field for field: `level`, `reasons`, `agent`, `minimum`, `configState`, `guardPaths`, `guardPathsOmitted`. b. Mark done on `tests/a.rs`, killed at `afterTaskFinished`: also `surface` and `testFilesAtStart`. c. Close task variant of b.
- Runs: [I].

**T-O6-73 The rebuilt state equals the live one**
- Verifies: R4, W1, K1 `mode`, A3 R2's pattern, O6-A14 (rebuilt pending card and `pendingReviewMode` after a mode switch).
- Pre: [I] git, CA with CFG.
- Steps: T1 on `src/auth/login.rs` (card C1 in Auto); the chat is switched to Ask; T2 on `src/app.rs` (card C2 stored in Ask, superseding C1); then C2 is answered Keep; T3 on `README.md` (card C3 in Ask).
- Expected: after each step, a daemon restart and a fresh load give the same pending card id, `pendingReviewMode`, each task's stored level and each task's last answer as the live daemon held (compared through `ChatInfo` and a test-only state dump). After step 2, `pendingReviewMode` is `ask` (C2's stored mode), though C1 was stored in Auto. After Keep, no card is pending. After step 4, C3 is pending.
- [U] The pending-card rule over a list of records: the latest `reviewCard` whose `cardId` no `reviewAnswered` names; a list where the latest card is answered and an older one is not gives no pending card.
- Runs: [I] + [U].

**T-O6-74 Killed at every point of the answer flow**
- Verifies: N5, S27, R1 to R3, A3.
- [P] For each kill point (`afterTaskFinished`, `afterMirror`, `afterReviewCard`, `afterReviewAnswered`, `afterReviewCardAnswered`, `bbAfterChecks`, `bbBeforeApply`) on the flow "T1 on `.husky/pre-commit` and `src/auth/login.rs`, card, Bring back with `opened: ["criticalPaths"]`": after restart, and after the client repeats its last request if it never got an answer, the end state has exactly one `reviewAnswered` for the card, T1 brought back exactly once (or held with a P2.8 reason and no second answer asked), no duplicate event, and N1-SWEEP holds.
- Runs: [P].

---

## The notification (W)

**T-O6-75 `pendingReviewId` and `pendingReviewMode`**
- Verifies: W1, P6, O6-Q10, O6-A15.
- Pre: [I] git, two pipe clients A (subscribed to the chat) and B (not subscribed).
- Rows: a. CA: T1 on `src/auth/login.rs`: A and B both get `chat.stateChanged` with `pendingReviewId: C1`, `pendingReviewMode: "auto"`; a new connection's `chat.list` `ChatInfo` holds both. b. CK: mode `ask`. c. CE: mode `acceptEdits`. d. In CA, T2 supersedes: `pendingReviewId: C2` replaces C1 (`auto`). e. Answering C2 (either answer) sends `chat.stateChanged` with both fields absent, and `ChatInfo` has neither. f. A degraded Auto chat (A3 D1): `pendingReviewMode: "auto"`. g. `pendingAskId` is untouched by any card (O6-Q10).
- Runs: [I].

**T-O6-76 What the app needs to apply A4 W2 and W3**
- Verifies: W2, A4 W2 to W4.
- [I] A card stored while no client is connected appears in `ChatInfo` at connect (so the app treats it as present at connect, A4 W3), and replay of `messages.jsonl` gives the `reviewCard` event with its `mode`; the daemon sends no notification text of its own.
- [R] `notify_waiting`, the focus rule, once per id and A4 W4's fixed text are O9c's, tested there.
- Runs: [I] + [R].

---

## Records (D)

**T-O6-77 `taskFinished.review` and its stored-only fields**
- Verifies: D1, P1, I8, P1.4 M6.
- Pre: [I] git, CK with CFG.
- Rows: gate pass, Mark done, Mark done anyway, Close task, each with a commit: `taskFinished` carries `review: { level, reasons }`; the stored record also carries the agent argument, `minimum`, `configState`, guard paths and (for the last three) `surface` and `testFilesAtStart`; none of the stored-only fields reach a client event or `chat.get` (SO). A close with no commit carries no `review`.
- Runs: [I].

**T-O6-78 The `finished` record's `gate.review`**
- Verifies: D2, O3 D5, deep dive 12.
- Pre: [I] git, CK with CFG.
- Rows: a. Gate pass: `gate.review` is `{ level, reasons, agent?, minimum, configState, guardPaths, guardPathsOmitted }` beside O3's `gate` fields. b. Mark done: `gate` is `{ ran: false, …, review, surface, testFilesAtStart }` with `review` present. c. Close task: the same. d. No commit: no `review`. e. `agent` present only when a `review` argument counted (I3), as `{ level, reason }`.
- Runs: [I].

**T-O6-79 `reviewAnswered` and what a task's answer is**
- Verifies: D3, D5, deep dive 12 (silence is neutral).
- [I] After T-O6-59 and T-O6-64, `reviewAnswered` records hold exactly `{ type, cardId, taskIds, answer, level, riskyPaths, at }`, with `answer` `broughtBack` or `kept`, and each sits before every P2.8 record of the bring-back it starts.
- [U] Over a record list: a task's review answer is the last `reviewAnswered` naming it (`broughtBack` then `kept` gives `kept`; `kept` then `broughtBack` gives `broughtBack`), else `auto`. A task brought back at `auto` reads `auto`, never an approval. No record holds an outcome label or a reward field.
- Runs: [I] + [U].

**T-O6-80 Old records and new chat events**
- Verifies: D4, D5, P2.
- [I] Seeded with a pre-O6 chat: a `finished` record and `taskFinished` with no `review`, the task waiting behind a P2.8 hold. The chat loads; the task reads as having no floor; Bring back now computes the union from the whole-change rows only (so `src/auth/login.rs` in the waiting change gives a card at `inspect`; a change to `src/app.rs` alone brings back).
- [I] `reviewCard` and `reviewCardAnswered` each take their own `seq` in `messages.jsonl` and replay in order.
- Runs: [I].

---

## Protocol (P)

**T-O6-81 Wire types and golden JSON**
- Verifies: P1 to P7, O6-A17, Antigravity 12.
- [U] Golden JSON for `taskFinished` with `review`, `reviewCard` (every field, two sections, `agentReview`), `reviewCardAnswered` for both answers, `review.answer`'s params and both results, `review.diff`'s params and result, `TaskBringBackResult` with `reviewCardId`, `ChatInfo` with both pending fields.
- [U] `ReviewAnswer` serialises `bringBack` and `keep`, used by both the method and the event; `ReviewLevel` is O1 P6's type (one definition); `ReviewSection.id` equals `kind`; `InvalidParamsReason` gains `sectionsNotOpened` and `unknownPath` and still has `unknownCard` once.
- [S] The generated TypeScript is fresh (P1.0's check) and holds the new types as string unions.
- Runs: [U] + [S].

**T-O6-82 Relay allow-list and protocol version**
- Verifies: P8, O6-A17.
- [S] `app/src-tauri/src/relay.rs`'s allow-list names `review.answer` and `review.diff`; `PROTOCOL_VERSION` is one higher than on the O6 stack's base.
- [I] Through the relay, both methods reach the daemon; a made-up `review.delete` is refused by the relay as any unlisted method is.
- [R] The PR lists every new wire name and on-disk field.
- Runs: [S] + [I] + [R].

**T-O6-83 The tool declaration's bytes don't change**
- Verifies: P9, O6-Q4, O6-A19.
- [S] The serialised `finish_task` declaration (name, description, schema) is byte-identical on O6's PR heads and on their base (where O0-P already added `review` with its two levels and the reason's 1 to 500 characters).
- [S] The declaration's `review.level` enum is exactly `["approve", "inspect"]` and the reason has `minLength` 1 and `maxLength` 500 (or the schema's equivalent), so T-O6-26's `auto` row is refused by the schema.
- [R] Before O6 merges, a `review` the agent sends is stored with the call and changes nothing (checked on the base by reading one O3 test's records, not by a new O6 test).
- Runs: [S] + [R].

---

## Must nots (N)

**T-O6-84 Nothing above `auto` reaches the folder without a press: random scenarios**
- Verifies: N1, N2, N5, N7, U4, U6.
- [P] [I] 50 seeded scenarios per CI run (more locally), each a random sequence of up to 8 steps over CK with CFG: a task closing done or abandoned on a random subset of `src/app.rs`, `src/util.rs`, `src/auth/login.rs`, `tests/a.rs`, `.husky/pre-commit`, `README.md`; a config edit adding or removing a critical path or raising `reviewMinimum`; a checkout edit causing `changedSince`; Bring back now; Bring back or Keep on the pending card (with the right `opened`); a restart. After every step: N1-SWEEP; no stored floor changed; no task written twice; every card's Bring back wrote exactly its `taskIds`; at most one pending card.
- Runs: [P] + [I].

**T-O6-85 Static guards on the rules that can't be tested by example**
- Verifies: N3, N8, N9.
- [S] The floor module's inputs and the review step's union read no diff size, cut flag or reference count (N3; T-O6-20).
- [S] No code path in `review.rs` writes a summary or the agent's reason into a `Reason.detail` or a user-role record (N9; T-O6-28).
- [R] Every O6 string sent to the app is raw; escaping is O9c's (K5).
- Runs: [S] + [R].

---

## Count

85 cases: T-O6-01 to T-O6-85.

## Coverage map (spec clause to cases)

| Clause | Cases |
| --- | --- |
| L1 | 03, 04, 21 |
| L2 | 05, 26, 27 |
| L3 | 05, 62 |
| L4 | 05, 35, 47 |
| L5 | 05, 79, 82 |
| F1 | 06, 07 |
| F2 | 06 to 14, 17, 18, 22 |
| F3 | 20, 85 |
| F4 | 14, 22, 42, 66 |
| F5 | 15, 16 |
| F6 | 09, 10, 11, 29, 33 |
| F7 | 29 (rows e, f), 31 |
| F8 | 07, 08, 10, 12, 13, 17 (Q1 rows), 19 (Q2), 21, 22, 31 (f) |
| I1 | 23, 24 |
| I2 | 18 (Q13 row), 25, 36 |
| I3 | 26, 27 (g: Q6), 28 |
| I4 | 29, 30 |
| I5 | 31, 32 (d) |
| I6 | 32 |
| I7 | 33, 45 (e) |
| I8 | 34, 45, 71 (e) |
| S1 | 35, 05 |
| S2 | 39, 37 |
| S3 | 35, 36 |
| S4 | 37, 38, 48 (third term keeps kept tasks out of the `auto` branch), 63 |
| S5 | 38 |
| U1 | 40, 58, 65 |
| U2 | 41, 42, 43, 44, 48 (third term), 80 |
| U3 | 45 |
| U4 | 44, 46, 84 |
| U5 | 36, 45, 47 (kept, answered then kept, stale sections), 48 (c), 63, 64 |
| U6 | 40, 45 (d), 48, 64, 84 |
| U7 | 25, 36, 61, 69 (b) |
| K1 | 49, 73 |
| K2 | 50 (Q8), 51, 52 (e, f, g: Q3) |
| K3 | 52, 60 |
| K4 | 53 (h: `readOnly`, Q7), 54, 55, 56 (Q11) |
| K5 | 57, 85 |
| A1 | 58, 65 |
| A2 | 58 (Q9 order), 60 |
| A3 | 59, 46 |
| A3a | 61 |
| A3b | 61, 62, 47, 69 |
| A4 | 59 (p28), 47 |
| A5 | 47 (answered then kept, minimum raised), 63 |
| A6 | 64 |
| A7 | 66 |
| R (order) | 67 |
| R1 | 69, 70, 74 |
| R2 | 68, 67 |
| R3 | 71 |
| R4 | 73, 40 |
| W1 | 75 |
| W2 | 76 |
| D1 | 77, 72, 51 (d) |
| D2 | 78, 72, 31 |
| D3 | 79, 59, 64 |
| D4 | 80, 49 |
| D5 | 79, 80 |
| P1 | 81, 77 |
| P2 | 81, 49, 68 |
| P3 | 58, 81 |
| P4 | 53 (K4's order), 81 |
| P5 | 47, 81 |
| P6 | 75, 81 |
| P7 | 81, 58, 53 |
| P8 | 82 |
| P9 | 83, 26 |
| PR1 to PR3, Order | 05 |
| N1 | 38, 66, 84, N1-SWEEP |
| N2 | 14, 22, 42, 45 (b), 84 |
| N3 | 20, 85 |
| N4 | 24 |
| N5 | 59, 69, 74, 84 |
| N6 | 60 |
| N7 | 46, 61, 62, 84 |
| N8 | 03, 04 |
| N9 | 28, 57, 85, SH-TOK |
| O6-A1 | 06, 07, 08 |
| O6-A2 | 09, 10, 11, 29, 33 |
| O6-A3 | 15, 16 |
| O6-A4 | 17 |
| O6-A5 | 14, 21, 26, 27 |
| O6-A6 | 35, 38 |
| O6-A7 | 38, 40 |
| O6-A8 | 58, 59, 60, 61 |
| O6-A9 | 64 |
| O6-A10 | 45, 47 |
| O6-A11 | 41, 42, 43 |
| O6-A12 | 31, 29 (f), 34 (d) |
| O6-A13 | 32 |
| O6-A14 | 68, 69, 70, 71, 72, 73 |
| O6-A15 | 75 |
| O6-A16 | 53, 54, 55, 56 |
| O6-A17 | 81, 82, 04 |
| O6-A18 | 44 |
| O6-A19 | 83 |
| O6-Q1 | 10, 29 |
| O6-Q2 | 29 (f) |
| O6-Q3 | 27 |
| O6-Q4 | 83 |
| O6-Q5 | 42 (c), 45 (b) |
| O6-Q6 | 63, 47 |
| O6-Q7 | 18, 25 |
| O6-Q8 | 52, 60 |
| O6-Q9 | 53 |
| O6-Q10 | 75 |
| O6-Q11 | 45, 47 |
| O6-Q12 | 32 |
| O6-Q13 | 26 |
| O6-Q14 | 16, 19, 51 |
| O6-Q15 | 45 |
| O6-P1 (Paril, 18 Dec: (c)), extended by Q11 | 56 |
| O9-P1 (copy of `testChange`'s edit-cause lines) | none here: app copy, O9c's |
| Plan O6 "Tests" | 09, 40, 41, 64, 69, 45, 75 (the notifier fake is O9c's: 76) |

Not covered here, by design: the card's drawing, `inspect`'s gating in the app, the divider's lines and the notification's app side (O9c); the completion judge's own behaviour (O5); the guard's own classing (O4's tests, used here as an oracle); P2.8's checks other than G7's consent (P2.8's tests, which still pass).

## Spec questions (ruled by Fable, 18 Dec)

All thirteen are ruled. The eleven settled fixes are in the spec at 93994bb; the cases above follow them.

| Q | Ruling | Cases |
| --- | --- | --- |
| Q1 | Settled (F8): `testChange` gives one reason with `paths` for path causes, then one per edit cause, `detail` `agentWrite` or `outside`, no `paths`; their copy follows O9-P1. | 17, 31 f |
| Q2 | Settled (F8): `omitted` is present exactly when `paths` is, `0` when nothing was left out. | 19, SH-TOK |
| Q3 | Settled (K2): the `criticalPaths` section unites today's matches with the covered tasks' stored `criticalPath` paths in the whole change. | 52 e, f, g |
| Q4 | Settled (U2, S4, U6): the union gains the latest card naming a waiting task not brought back, pending or kept; such a card stays after a list edit is undone, until Bring back. | 48 |
| Q5 | Settled (U5, A5): a task is covered only when its last `reviewAnswered` is `broughtBack`; a later Keep uncovers it. | 47 |
| Q6 | Settled (I3): a call whose arguments failed the check is skipped, so an earlier valid `inspect` stays. | 27 g |
| Q7 | Settled (K4, P4): `readOnly` (read-only, `failed` or `damaged`) after `unknownChat`, before `unknownCard`, before the clone is read. | 53 h |
| Q8 | Settled (K2): an empty section is left off the card; `rest` is the paths in none of the four path sections; `changedByChecks` is an overlay. | 50 |
| Q9 | Settled (A2): P2.5 X5's order, `unknownChat`, `unknownCard`, `shuttingDown`, `chatBusy`, then `sectionsNotOpened`. | 58 |
| Q10 | Settled (U5): the pending card is kept only when its `sections` also equal a fresh computation. | 47 stale sections |
| Q11 | Follows O6-P1: under (c), `secret` is the name class, `true` with and without `reveal`; `text` only with `reveal: true`. | 56 |
| Q12 | Test-only: A5 as written; a task whose last answer is `broughtBack` runs `Answered` at once unless G7 names a new risky path, whatever `reviewMinimum` does later. | 47 answered, minimum raised |
| Q13 | Settled (I2): every path in `riskyPaths` raises `riskyPath`; passing only changed paths is the caller's contract. | 18 |
