# O3 the gate runner: test cases (written from the spec, before any code)

Test agent, 18 Dec. Source: `docs/specs/o3-gate-runner.md` at 164cd75 on branch `claude/project-thread-axxeo8-o3spec` (worktree `E:\svapna-scratch\v2-push`), with "Decisions (Paril, 13 Dec)" O3-Q1 to O3-Q12, "Settled by the reviewer" Z1 to Z22, and "For Paril" O3-P1 and AGY-O3-P1. Also used, from the same worktree: `docs/specs/o1-project-config.md` (d61dda3: C1 to C9, H1, H4, H5, I1, I3, I4, P1 to P4, W1, R1, R2), `docs/specs/o4-gate-surface.md` (c377783: I1 to I4, E1 to E5, G8, D1, W1 to W3), and only the clauses O3 cites from P2.3 (X1, X3 to X7, X11, E1 to E4, J1 to J3, T1, T2, K1, K2, O2 to O4, R1, R2, N3), P2.5 (O1, O2, F1 to F5, C1 to C5, C7, R1, X1, X2, X5, M1), P2.2 (G4, G9, K1, K2, K4, K6, Q36), P2.4 (L3, L8, A4, A5, C1, PR1), P2.8 (B1, G4, W5), P1.4 (M5, M6, T2, K1, K2, L7, H32), P1.5 (S2, S3, R2, P1.5-A3), P1.6 (Q5), P1.2 (S10) and A3 (D1, F1, J1, J4, C3, C4, C6, P3, P5, P8, P10, S1, S2, S5, S6, G1, R1, R2, N9). For the use case: `docs/deep-dives/onboarding-and-gates.md` sections 6 to 9 and 12, `docs/plans/v2.3-packages.md` (O3, O0-P, order), `docs/architecture.md`, `docs/development-process.md` "Testing". The realistic kill, tree and timing scenarios come from spike K1's report, `E:\svapna-scratch\v23-k\k1\REPORT.md` (18 Dec). The house format is `a2-judge-tests.md` and `a3-auto-flow-tests.md`; fixture and seam names follow `p2.5-tasks-tests.md` and `a3-auto-flow-tests.md`.

No Rust or TypeScript file was read. Under `crates/` only the folder names of `crates/agent/tests/` and `crates/daemon/tests/` were listed, to name the target folders (`crates/agent/tests/o3`, `crates/daemon/tests/o3`); no file in them was opened. Nothing was built or run, and no model was called.

**Aligned with the settled spec (18 Dec, still before any code).** Fable ruled on the twelve spec questions (`E:\svapna-scratch\v2-plans\fable-test-questions.md`, "O3 gate runner"), and the planner applied the eight settled fixes plus two cross-package ones in d14112e (Z23 to Z32). The cases now follow d14112e: T-O3-19 (Z30), 21 (Z23), 23 (Z25), 26 and 31 (Z26 and SQ6's test-only half), 34 (Z27), 35 (Z32), 48 (Z28), 54 (Z24, SQ3), 56 and 60 (Z29, Z31), 84 (SQ9 corrected: `outside` raises the floor), and a new T-O3-96 (Z31). No new Paril item touches O3.

**Paril's answers (18 Dec, spec ecdedc7).** Both open items are decided, so no case carries a PENDING tag:

- **O3-P1: (a).** O1 I3 gains `gateConfigChanged: bool`, which `set` computes (W3). This is what T-O3-83 already tested; its tag is dropped.
- **AGY-O3-P1: (b).** When an elevated daemon is the only A3 D1 cause, U2's unknown-script stop still applies; with any other cause it doesn't (U1). T-O3-74 was written to the old text (a) and is rewritten to (b), and gets a row for elevated plus another cause.

**Automated for PR1 (19 Dec), with Fable's rulings on the coder's choices** (`E:\svapna-scratch\v2-plans\fable-v23-code.md`). Changed here: T-O3-05 (a task with no gate run stores exactly `{ ran: false }`), 10 and 86 (`startedAt` is a fourth stored-only field of `gateStarted`), 16 and 22 (the runner's timer isn't on an injected clock, so the timeout rows run on the real one), 22 (a check that never started has no output part), 25 (U+200B is neither a control nor a bidi character), 54 (the diagnostics line counts the locks), 56 (the rebuilt failure's text), 83 (`configBaseline`), and 26 (F7's reminder). `changedByChecks` entries are `{ path, status }`.

Until SEAM-GIT and the named kill points reach a daemon in the test process, a git failure is made with a lock file (the kept index's for T0 and T1, the clone's branch's for the commit), and a kill point is a home cut back to the record it names.

**Automated for PR2 (20 Dec).** Changed here: T-O3-29 (the request's flag is `no_tool_calls`), 37 (the rows run at the same time and share one 30 s watch), 48 and 97 (a staging is held by a large sparse file, not SEAM-GIT), and 91 (the protocol version). Still waiting for a seam or a later package: T-O3-35's `workspaceBusy` row, 48 b (O5's call) and c (a hold between `gateStarted` and the first check), and 52's `k1Start` row; 52's plan-call row covers M4.

**Automated for PR3 (20 Dec).** T-O3-63 to 75, the PR3 rows of 14, 19, 20, 48 a, 53, 57 and 81, and two new cases for U2's later text: 98 (a path the engine refuses or can't follow) and 99 (the engine fails). Changed here: 63 gets rows for a command that isn't fully parsed and for an interpreter named by its full path (Paril, 20 Dec); 82 is retired, replaced by 20 and 63. The stored `stop` also carries the prompt's `reasons`, `alwaysAllow` is `null`, and a `ScriptView` names a file of the clone by its full path. Waiting for O6: 72's FF row, whose input is checked through H3's list of denied layers instead.

## Conventions used by every case

### Where a case runs

| Tag | Meaning |
| --- | --- |
| **[U]** | Unit test of a pure part with fakes: the output cut (F2), the display line (F4), the allowance arithmetic (E1 to E3), the `TaskGate` builder (P2), the repair planner over a list of records (R), the `toolConfig` body (E5) |
| **[P]** | Property test, fixed seed and 2,000 cases in CI, more locally: the output cut and redaction (F2, N7), the allowance over random run sequences (E), the rebuilt state against the live one (R5) |
| **[I]** | Integration with fakes and no network: `TestDaemon` in the test process with a temp `SVAPNA_HOME`, a temp profile, real harness git, P1.4's scripted transport Tt or P1.3's `FakeProvider` FP, pipe clients, O1's real `ProjectConfigBook` on the temp home, and SPY-SHELL or real Git Bash as the case says. **[IS]** is an [I] case whose home is seeded before start (a crash image: record files that end at a chosen point) |
| **[L]** | Lab case: real Git Bash, real job objects, real child processes (Node, PowerShell, `cmd`) and a real clone. **[L-OD]** is a heavy lab case run on demand (`cargo test -- --ignored o3_heavy`) before the PR, not in every CI run |
| **[K]** | Real process: P1.5's stand-in daemon as a child, killed at a named kill point, restarted on the same home |
| **[S]** | Static check over repo files (a `ci.ps1` step or a test that reads repo files or git history) |
| **[R]** | Review item in the O3 PR |

**Needs** after a tag: **git** = Git for Windows at or above P2.2's minimum; **GB** = Git Bash as P2.3 B finds it; **ND** = Node on `PATH`; **PS** = Windows PowerShell; **DM** = Developer Mode or elevation, for symbolic links (a row needing DM skips with a printed reason when the machine can't make one). A missing GB, ND or PS fails the case, naming the tool (A3 Q18's rule).

A case's last line, **Runs:**, gives its tags.

### The $0 rule and time

- **No network, no key.** The agent's model is Tt or FP; Auto's judge is FJ, which fails the test if called. A guard transport fails the test on any socket attempt. No test reads `GEMINI_API_KEY`, Credential Manager or the user's store; held keys come from SEAM-KEYS.
- **Paused clock.** Every timer the gate owns or reaches (a check's `timeoutMinutes`, `at` and `startedAt` fields, `durationMs` in [I] cases) runs on the injected clock FC (P1.2 S10, P1.3 V15) where the runner accepts it. Lab cases wait on signal files (`started`, `go`), never on a guessed time.
- **The few real-time bounds** (R1's one-second kill, the K1 tree timings) follow the noisy-runners rule: best of five runs against the spec's number, every run under a generous ceiling, never a ratio of two samples. Each is marked **(timing)**.
- **Labs on the Dev Drive.** **TR**, the per-test lab, is `<CARGO_TARGET_TMPDIR>\svapna-lab\o3\<test name>-<n>`; a guard fails the test before it creates anything when TR is on the system drive. The K1 rows that K1 ran on C: too run there only as [L-OD] with an explicit `O3_LAB_C=<folder>`. No case touches the real `%USERPROFILE%`, svapna home, `svwt` folder or git config. Cleanup ends only processes the case started, by pid **and** a command line naming `svapna-lab` (K1 note 3: a reused pid must never be killed).
- **Credential-shaped values** are built at run time from pieces (P2.5 tests' rule).

### The API the cases assume

Names are placeholders; automation maps them to the real ones without changing a case.

- Agent: `gate::run(ctx) -> GateOutcome` called from `Run::finish`; `gate::layer5(ctx) -> Layer5Answer` and `gate::layer5_will_run(snapshot) -> bool` (H1); `gate::floor_inputs(ctx) -> FloorInputs` handed to `gate::floor_hook` (H3); `gate::cut_output(model_copy) -> String` (F2); `gate::display(result) -> String` (F4); `gate::allowance(records, task) -> (failed_runs, allowance)` (E1, E2); `gate::task_gate(runs) -> Option<TaskGate>` (P2).
- Records (D): `gateStarted { taskId, run, callId }` plus stored-only `configHash`, `gateRetries`, `escalation`, `startedAt`; `gateProgress { taskId, run, layer, name?, index?, count? }`; `gateFinished { taskId, run, result, layers, failed? }`; `gateCard { taskId, cardId, failedRuns, allowance, plan? }`; `gateCardAnswered { cardId, answer }`; log `{ type: "gateCheck", taskId, run, layer, name, outcome, exitCode, timedOut, stopped, leftoversStopped, shell, durationMs, output }`; `tasks.jsonl` `configEdited { taskId, at, edit, hash?, gateChange? }`; the start record's `configHash`, `configState`; the `finished` record's `gate { ran, runs, failedRuns, allowance, changedByChecks, surface, testFilesAtStart, cardAnswers }`.
- Wire (P): `taskFinished { …, checks: "ran" | "noneRan", gate?: TaskGate }`; `TaskGate { runs, failedRuns, last, layers, changedByChecks, surface }`; `GateLayer { layer, state, reason?, checks }`; `GateCheck { name, result, exitCode?, durationMs }`; `gate.answer { chatId, cardId, answer }`; `permissionAsked.gateCheck?: { layer, name }`; `HarnessNoteKind::{gateRetry, planRequest}`.
- Provider: `CallRequest.tool_calls: ToolCalls::{Allowed, None}` (the new no-tool-calls mode, E5); `FakeProvider` records it per request.
- O0-P's texts as constants the tests import, never retyped: **TXT-HELD** (B4's result), **TXT-CANCEL** (M2's `ok` result), **TXT-CUTOFF** (R2's result), **TXT-PLANREQ** (the `planRequest` note), **TXT-RETRY** (the `gateRetry` note), **TXT-L5LINE** and **TXT-HELDLINE** (F4's own lines). P1.5's "interrupted by the user" and P2.5's `NOT_RUN_FINISHING` are imported the same way.

### Fakes

- **Tt**, P1.4's scripted agent transport: `call(tool, args)`, `calls([…])`, `say(text)`, `hold(name)`. **ed(path, old, new)**, **wr(path, text)**, **sh(cmd)**, **fin(s)** = `call(finish_task { summary: s })`. Tt records every request: **REQ(n)**.
- **FP**, P1.3's `FakeProvider` with the real Gemini request builder over FT, the injected transport, for the cases that check request bytes (E5, O3-A13). Steps: `text(…)`, `parts([…])` (text and function-call parts), `err(kind)` for each P1.4 L7 kind, `stream(…, cutAfter=n)`, `hang`.
- **FJ**, A2's fake judge at A3's seam, scripted to fail the test on any call (FJ-0) unless a case scripts a block for an agent call.
- **FL5**, the layer 5 hook replaced through SEAM-L5: `willRun: bool`, then per run one scripted `skipped`, `done`, `notDone { reasons }`, `unsure`, `couldNotRun { cause }` or `hang`; it records each call's inputs (tree, start commit, guard sections, layer states). With no SEAM-L5 the shipped stub runs.
- **FG**, O4's guard behind SEAM-O4: a spy that records every argument and returns a scripted `{ flag, raisesFloor, causes, sections }`; or "real" (O4 merged); or "absent" (before O4).
- **FF**, the floor hook behind SEAM-O6: a spy that records every `FloorInputs` it gets.
- **SPY-SHELL**, P2.3's test shell: records command line, working folder and environment, then runs the command's steps.
- **PROBE**, P2.4's `pipe-probe` binary (connects to the daemon pipe with the token from disk, sends frames, records replies).

### Seams

- **SEAM-KEYS**: the held-keys input (a list of fake keys, or a read failure, `KEYS_UNREADABLE`).
- **SEAM-GIT**: P2.2's spy git: records every harness git process (arguments, `GIT_INDEX_FILE`, working folder), `fail=<subcommand>:<code>`, `hang=<subcommand>#n`.
- **SEAM-HOLD-G**: gates in the gate, each reporting when reached: `afterT0`, `afterGateStarted`, `beforeCheck#n`, `beforePrompt#n`, `afterCheck#n` (runner returned, job empty), `afterT1`, `afterGuard`, `inLayer5`, `afterGateFinished`, `beforeCommit`, `inPlanCall`, `afterPlanEnded`, `afterGateCard`.
- **SEAM-HOLD-K**: P2.5 tests' gates inside P2.2 K1 (`k1Start`, `k1BeforeRef`).
- **SEAM-ELEV**, **SEAM-WS**, **SEAM-SHELL**, **SEAM-IO-COUNT**, **SEAM-ENGINE-LOG**: as A3's tests define them.
- **SEAM-PR**: which O3 PRs the build carries; `pre-PR3` gives PR4's behaviour (no check in Auto), `PR3` the U clauses. In practice the [I] cases for PR4 live on the PR1 and PR2 stack and are retired when PR3 lands (T-O3-82).
- **Kill points** for [K] cases (each also run as a crash image [IS] where it falls between two records): `afterT0`, `afterGateStarted`, `inCheck#n` (a check running), `afterGateCheckLog#n`, `beforePrompt#n`, `atPrompt#n`, `afterGateFinished`, `afterFinishResult`, `afterTrailingNotRun`, `afterPlanRequest`, `inPlanStream`, `afterPlanEnded`, `afterGateCard`, `afterTaskFinished`, `afterMirror`, `afterCardAnsweredTryAgain`, `afterGateRetryNote`, `afterCancelResult` (M2 step 3), `afterHeldResult`.

### Fixtures

- **SH** = `TR\home`, **UP** = `TR\profile`, clones under `UP\svwt`. **MK** = `TR\marks`, outside every clone: checks write marker files there, so a marker never shows in a tree.
- **R**, the checkout, committed as the base commit with the test's own git: `src/a.txt` (`a1` to `a10`, LF), `src/b.txt`, `sub/` (a folder with `sub/s.txt`), `tests/unit_test.sh`, `scripts/pass.sh`, `scripts/fail.sh`, `scripts/test.sh` (the baseline script for U2), `scripts/x.sh`, `w.sh`, `w.js`, `w.ps1` (K1's writers), `.gitignore` (`build/`).
- **CK**, a chat on R in `ask` with its clone `ready`; **CE** the same in `acceptEdits`; **CA** in `auto` (notice acknowledged, availability `dev`, SEAM-ELEV false, kind `bash`). A client **A** answers every agent `permissionAsked` with `allowOnce` (so agent edits run in Ask); a case that needs a prompt pending says so.
- **Checks** (each a `{ name, command, folder, timeoutMinutes }`; every command carries a unique canary argument `CANARY-<n>` that no output, file name or record may otherwise contain):
  - `pass` exits 0; `fail` prints `FAIL-OUT` and exits 1; `ex(n)` exits n; `mk(x)` creates `MK\x` then exits 0; `wait(x)` creates `MK\x.started`, waits for `MK\x.go`, exits 0 (a running check the test controls); `slp(s)` sleeps s seconds; `big(n)` prints n bytes of a fixed pattern holding a known line every 1,000 bytes; `pwdc` writes `pwd` to `MK\pwd`; `envc` writes its environment to `MK\env`; `stdin` reads standard input and exits 0 on end-of-file; `snap` writes the new file `snap/out.snap`; `fmt` rewrites tracked `src/a.txt` (same lines, CRLF to LF and a trailing space removed, so its entry changes); `ren` renames `src/b.txt` to `src/b2.txt`; `del` deletes `src/new.txt` (a file the agent added); `undo` puts back every file the agent changed; `late` is O3-A11's `(sleep 2 && echo x > late.txt) &`; `lock(p)` creates `.git/<p>` and waits like `wait`.
  - **K1's writer forms** (K1 "Method"), each writing `pre-<form>.txt` itself, then starting a writer that appends a timestamped line to `bg-<form>.log` and rewrites tracked `tracked-<form>.txt` every 100 ms for up to 2 minutes, then sleeping 3 s and exiting: `bgBash` (`bash w.sh … &`), `bgNode` (a Node child with `detached: true`, `stdio: 'ignore'`, `unref()`), `bgPs` (`powershell Start-Process -WindowStyle Hidden powershell -File w.ps1`), `bgCmd` (`cmd /c start "" /b node w.js`), `delay` (as `late`), `all` (the four writers from one command).
- **CFG(…)**, a project config written through `projectConfig.set` (state `ok`): `CFG(test=[pass, fail], constraint=[mk(c)], gateRetries=2, escalation=ask, criteria="")`, defaults for what's left out. **OUT(…)** writes the file outside the app (state `changedOutside`); **BAD** writes invalid TOML (`unreadable`); **ACK** is `projectConfig.acknowledge` with the current hash.
- **TASK** = A sends `change a`; Tt: `ed(src/a.txt, a2, A2)`, then `fin("did a")`. **TASK0** is the same with no edit.
- **T0(t, n)**, **T1(t, n)**: the trees run n of task t took (read from SEAM-GIT's `write-tree` outputs). **S(t)**: the task's start commit. **TIP**, **TREE(x)**, **WT**: as P2.5's tests.

### Notation

- **Results.** `ERR-F(layer, name, code|timeout(N)|cns(reason))` = `finish_task`'s `error` result for a failed check; `NOTRUN-F` = P2.5's `NOT_RUN_FINISHING` result; `INT-U` = "interrupted by the user".
- **Runs.** `GF(result, layers, failed?)` = a `gateFinished`. `L(tests: passed[pass, pass])` = a `GateLayer` with its checks' results.
- **CLOSED-G(t, by, files, gate)**: P2.5 tests' CLOSED bundle with two changes: `taskFinished.checks` is `ran` and `taskFinished.gate` equals `gate` when the close is on a gate pass or after a failed run, else `noneRan` with no `gate` (P1); the mirror's `gate` is D5's shape, not `{ ran: false }`.

### Shared assertions

Every [I], [IS], [L] and [K] case also checks, over `messages.jsonl`, `tasks.jsonl`, `log.jsonl`, the diagnostics log and every message a connected client received:

- **NC** (N12, C10, O3-Q8, Z16): no record, log line or message holds any check's `command` text or `CANARY-` string, or the config's `criteria`, except a U2 or U3 `permissionAsked.summary`, which equals the command after P2.3 O4's redaction.
- **ONE** (D3, S27): every `gateStarted` has exactly one `gateFinished` after it with the same `taskId` and `run`, from the run or from repair; no `gateFinished` without one; a task's `run` values are 1, 2, 3, … with no gap.
- **NOPERM** (C7, Q8): no `permission` record and no `started` marker (P2.4 L3, L8) for any check, and no `autoVerdict`; the only permission records a check causes are a U2 or U3 prompt's `permissionAsked` and `permissionAnswered`.
- **SCH** (P8): every wire message validates against the generated protocol schema; unknown fields fail.
- **CALLS** (M2, R2): every provider request Tt or FP got is valid: every function call in its history has exactly one response, `finish_task`'s included.
- **NN**: the guard transport saw no socket attempt.
- **HC** (U2, A3 S2): at the case's end every run file any check held can be opened for write and deleted.

---

## Fixture sanity and the $0 rule

**T-O3-01 Labs, fakes and canaries fail closed**
- Verifies: the $0 rule, NC's canary, development-process.md "Testing".
- [U] The lab helper refuses a TR on the system drive before creating anything; the cleanup helper never kills a pid whose command line lacks `svapna-lab` (K1 note 3).
- [U] FL5, FG and FF with a scripted step left at the end fail the test; FJ-0 fails on any call.
- [U] NC's scanner finds a planted `CANARY-7` in a `gateFinished` record, a `gateCheck` line and a diagnostics line (so a passing NC means something).
- [S] No O3 test file reads a key variable, names `%USERPROFILE%` other than through UP, or holds an `#[ignore]`d live test.
- Runs: [U] + [S].

---

## Where it lives (L)

**T-O3-02 The module, its reuse, and how it reads the config**
- Verifies: L1, L2, L4, L5, W5, H4.
- [S] A `gate` module exists in `svapna-agent` beside `task.rs` and `workspace/`; `Run::finish` calls it before P2.5 C1's close; no new crate is added to the workspace.
- [S] The gate module starts no process except through P2.3's `shell::run` and P2.2's harness git; it opens no path under svapna home's `projects/` (no read of `*.config.toml` or its state file): every config value comes through `ProjectConfigBook` (I1 `view`, I3 events).
- [S] No new config key is added to P1.2's config, and no new file kind under svapna home.
- [R] Tree and commit come from P2.2 K1's split (take a tree, later commit that tree); Auto's stops reuse `crates/agent/src/auto/`.
- Runs: [S] + [R].

---

## Before the gate (B)

**T-O3-03 The gate is inside the `finish_task` call**
- Verifies: B1, C8, P7.
- [I] git, GB. CK, `CFG(test=[wait(w)])`, TASK. While `w` waits: `chat.list` shows the chat `running`; MSG holds the `finish_task` tool call with no `toolResult`; no `messageStarted` after it; a `gateProgress { layer: tests, name: "wait(w)", index: 1, count: 1 }` is stored and sent. After `go`: the result follows and the close.
- [I] F2's clean-turn rule first: Tt `calls([ed(src/missing.txt, x, y), fin("x")])` (the edit fails): `finish_task` gets F2's `notRun`, no `gateStarted`, no marker from any check.
- Runs: [I].

**T-O3-04 Read-only, failed and damaged chats run no gate**
- Verifies: B2, O3-A2, P2.5 F5.
- [I] git, GB. A chat on R0 (not git, read-only); a chat whose workspace SEAM-WS forces to `readOnly`, `failed`, `damaged`; each with `CFG(test=[mk(x)])` and a `fin("x")`: the task closes with no commit as P2.5 F5 says; no `MK\x`; no gate event; `checks: "noneRan"`.
- Runs: [I].

**T-O3-05 No changes, no gate (O3-A1)**
- Verifies: B3, P2.5 C4, O3-A1, Z18.
- [I] git, GB. `CFG(test=[mk(x)], constraint=[mk(y)])`. Rows: a. TASK0. b. the agent edits `src/a.txt` then puts it back byte for byte before `fin`. c. the agent commits an edit and then reverts it with two `sh("git commit …")` calls, so `HEAD` moved but the tree equals S. d. the agent writes only `build/out.o` (ignored).
- Expected each: no `MK\x`, no `MK\y`; no `gateStarted`, `gateProgress` or `gateFinished`; `finish_task` gets P2.5 F4's "nothing had changed" result; `taskFinished.checks` `noneRan`, no `gate`; the mirror's `gate` is exactly `{ ran: false }` (D5, D7); TIP = S.
- Runs: [I].

**T-O3-06 T0 is staged in the kept index with K1's rule (Z4)**
- Verifies: B3, Z4, P2.2 G9, P2.2 Q36.
- [I] git, GB. SEAM-GIT spy. CK, `CFG(test=[pass])`, TASK. Expected: the gate's staging for T0 and T1 uses `GIT_INDEX_FILE` = svapna's kept index for the clone (P2.2 G9), never a new temporary file and never the clone's `.git/index`; the clone's `.git/index` bytes are unchanged by the gate; no `read-tree` that empties the kept index.
- [I] Same-size edit with its timestamp put back (P2.2 Q36): the agent's edit to `src/a.txt` keeps the size and the test resets the mtime before `fin`. The gate runs (T0 differs from S's tree), and the commit holds the edit. P2.5 R1's stat-only check is not what decides: with the same edit, R1's reminder would not fire, the gate still does.
- [I] T0's test and P2.5 C4's agree: over rows a to d of T-O3-05 and three changed rows (an edit, an add, a delete), "no gate" holds exactly where K1 would find "nothing changed".
- Runs: [I].

**T-O3-07 Staging T0 fails: no gate, `commitFailed` (Z22)**
- Verifies: B3, Z22, P2.5 C5.
- [I] git, GB. SEAM-GIT `fail=update-index:128` on T0's staging. Expected: no `gateStarted`, no check runs (no marker), the run stops with `error { kind: "commitFailed" }` and `taskState stopped commitFailed`, `finish_task` gets an `error` result, the task stays open, nothing is counted (a later failed run's `failedRuns` is 1).
- Runs: [I].

**T-O3-08 Held config: no check, no gate run, `waiting` (O3-A3)**
- Verifies: B4, H5 (O1), N1, R7 (held part), P7, O3-Q4, Z11, O3-A3.
- [I] git, GB. CK, `CFG(test=[mk(old)])`, then a TASK started; before `fin`, rows: a. OUT(`test=[mk(new)]`) (`changedOutside`). b. BAD (`unreadable`). c. the config file deleted outside the app while a hash was recorded (`changedOutside`).
- Tt for the turn: `calls([fin("x"), sh("echo after")])`.
- Expected each: no `MK\old`, no `MK\new`; no `gateStarted` or any gate event; `finish_task` gets an `error` result with TXT-HELD and the stored-only `gate: "held"` marker on the record, stripped by `chat.get` and absent on the wire; `sh` gets `NOTRUN-F`, stored before `taskState waiting`; then `taskState waiting`; Tt got no further request; the task stays open; the tool line is TXT-HELDLINE; `projectConfig.status` reaches the client with the held state (O1 P4).
- [I] Then ACK; A sends `go on`; Tt: `fin("x")`. The checks run from the acknowledged file (row a: `MK\new` exists, `MK\old` doesn't); the task's `failedRuns` stays 0 through the held turn.
- [I] Mark done while held: `task.markDone` closes with no check run (no marker) and `checks: "noneRan"`.
- [I] SEAM-GIT and a file-open spy on SH: while held, the gate opens no byte of the config file (only O1's book reads it, for `view`).
- Runs: [I].

**T-O3-09 Nothing to run (O3-A4)**
- Verifies: B5, O3-Q5, H1, P1, Z18, O3-A4, architecture 6.
- [I] git, GB. TASK with rows: a. no config file (`exists: false`, every default). b. `CFG()` with no checks and no criteria. c. `CFG(constraint=[mk(c)])` only. d. `CFG(criteria="does it")`, no checks, the shipped L5 stub. e. as d with FL5 `willRun: true`, `done`.
- Expected: a, b, d: no gate event, P2.5 C1's close, `checks: "noneRan"`. c: `MK\c` exists; one gate run; `gateFinished.layers` holds `constraints` only. e: a gate run starts, T1 is taken at once with no check (T-O3-44 holds), FL5 is called once, `gateProgress` names layer `completion`, the run passes.
- [I] An earlier failed run, then nothing to run: `CFG(test=[fail])`, TASK, the failure goes back; the user then sets `CFG()` in the app; Tt: `fin("x")`. The task closes with no new gate run, `checks: "ran"` and `TaskGate { runs: 1, failedRuns: 1, last: "failed" }` (O3-Q5).
- Runs: [I].

**T-O3-10 One snapshot per run; `gateStarted` first (Z12)**
- Verifies: B6, D2, Z12, R5.
- [I] git, GB. `CFG(test=[wait(w), mk(b)], gateRetries=2, escalation=ask)`. While `w` waits, the app sets `CFG(test=[mk(z)], gateRetries=0, escalation=showPlan)`. Expected: after `go`, `mk(b)` runs and `mk(z)` doesn't (this run's snapshot); the next run uses the new config.
- [I] `gateStarted` is the first record of the run: no `gateProgress`, `gateCheck` log line or check process before it (SEAM-HOLD-G `afterGateStarted`: no marker exists yet). Its stored line holds `configHash` (O1 H1's hash of the bytes the run used), `gateRetries`, `escalation` and `startedAt`; `chat.get` and the wire event carry only `{ taskId, run, callId }`.
- [I] Allowance from `gateStarted`, not the config: `CFG(test=[fail], gateRetries=1)`; run 1 fails and goes back; the app sets `gateRetries=5`; run 2 fails: its allowance is 5 (the failing run's), so it goes back. Then the app sets `gateRetries=0`; run 3 fails: allowance 0, card (E2 reads the failing run's knob).
- [I] An outside edit during the run (OUT while `w` waits): the run finishes on its snapshot; the next `finish_task` meets the held config (T-O3-08).
- Runs: [I].

---

## Running the checks (C)

**T-O3-11 Order and the first failure (O3-A5)**
- Verifies: C1, Z15, D3, O3-A5.
- [I] git, GB. `CFG(test=[pass, fail, mk(t3)], constraint=[mk(c1)])`, TASK. Expected: `MK\t3` and `MK\c1` don't exist; `gateFinished` is `GF(failed, [L(tests: failed[pass: passed, fail: failed])], failed: { layer: tests, name: "fail" })`; `layers` holds `tests` only; `gateCheck` log lines exist for `pass` and `fail` only, in that order.
- [I] Config order, not name order: `test=[mk(z), mk(a)]`: `MK\z` is created before `MK\a` (file times or a sequence file each check appends to).
- [I] Layer 4 runs after layer 3 passed: `test=[pass], constraint=[fail]`: `failed: { layer: constraints, name: "fail" }`, `layers` holds both.
- Runs: [I].

**T-O3-12 Each check runs through P2.3's runner, as an agent command does**
- Verifies: C2, P2.3 X3, X6, X7, X11, J1, J2.
- [L] GB. Rows, each a single check in `CFG(test=[…])`:
  - a. `stdin`: passes at once (standard input is the null device).
  - b. a check printing `o1` to stdout, `e1` to stderr, `o2` to stdout: the log's `output` is `o1\ne1\no2` in that order (one pipe).
  - c. exact text: a command `printf '%s' "q\"b\\s \$HOME !x ^y %z é 🙂" > $MK/t` (canary appended as a comment): `MK\t` holds exactly the characters between the quotes as bash reads them.
  - d. a leftover `sleep 600 &`: no `sleep` process of the lab is alive when the check's `gateCheck` line is written; the line has `leftoversStopped: true`.
  - e. a check that runs PROBE: PROBE's `daemon.hello` is refused with -32004 (the check is an agent process, inside the agent job).
  - f. two checks in one run start two different shell processes (pids differ; the second sees none of the first's shell variables: the first `export Q=1`, the second writes `${Q:-unset}`).
- [I] SPY-SHELL: the shell kind is the machine's (P2.3 B), the command line is exactly P2.3 X3's quoting of the check's `command`.
- Runs: [L] + [I].

**T-O3-13 A command the runner refuses can't start**
- Verifies: C2, C6, P2.3 X4, O3-Q6.
- [U] The gate maps each runner refusal (X4 "too long", R2 launch failure, E2 keys unreadable) to `GateCheck.result: "couldNotStart"` with its reason, never to `failed` with an exit code.
- [I] SEAM-SHELL launch failure (the shell missing): the check is `couldNotStart`, the run fails as F says, and the agent's result says why.
- Note: a valid config can't reach X4 (O1 caps a command at 500 characters, far inside the 8,000-unit bash limit even when every character is `"`), so X4 is tested at the mapping only (SQ4, ruled test-only: a mapping is all there is).
- Runs: [U] + [I].

**T-O3-14 The working folder (O3-A9, Z7)**
- Verifies: C3, O3-Q6, Z7, P2.8 G4, O3-A9.
- [I] git, GB. Rows (`pwdc` with `folder` as given):
  - a. `.`: `MK\pwd` is the clone's root, not the chat's start folder (a chat started in `sub` still gets the root).
  - b. `sub`: the clone's `sub`.
  - c. `sub/inner` missing: `couldNotStart`, reason "folder missing"; no marker.
  - d. `src/a.txt` (a file): `couldNotStart`, "not a folder".
  - e. `j` where the test made `j` a junction to `sub`: `couldNotStart`, the reason names the link; the shell never starts (SPY-SHELL: no launch).
  - f. `sub` where `sub` itself is replaced by a junction to a folder outside the clone holding a `pwdc` marker: `couldNotStart`.
  - g. (DM) `l/inner` where `l` is a directory symbolic link: `couldNotStart`.
- [I] Z7 order, in CA with SEAM-PR `PR3`: a check `./scripts/x.sh` (changed by the agent, so U2 would ask) in folder `j` (a junction): no `permissionAsked`, SEAM-IO-COUNT shows no file opened or hashed, the check is `couldNotStart`.
- Runs: [I].

**T-O3-15 The environment (O3-A9)**
- Verifies: C4, P2.3 E1 to E4, O3-Q6, O3-A9.
- [I] git, GB. SEAM-KEYS `[K1]`; the daemon's environment holds `SVAPNA_HOME`, `GIT_DIR=x`, `BASH_ENV=y`, `MY_URL=https://h/?k=<K1>`, `PROJ_TOKEN=<a 12-character value>`. A check `envc`: `MK\env` has no `SVAPNA_HOME`, `GIT_DIR`, `BASH_ENV` or `MY_URL`; it has `PROJ_TOKEN` (not a held key), `GIT_TERMINAL_PROMPT=0`, `GCM_INTERACTIVE=never`, `GIT_ASKPASS=` and `SSH_ASKPASS_REQUIRE=never`. In CK and CE alike, no `GIT_CONFIG_COUNT` (G1 is Auto's, T-O3-79).
- [I] SEAM-KEYS read failure: the check is `couldNotStart` with the `KEYS_UNREADABLE` reason, no marker exists (it never ran, not even with an empty list), and the run fails as F says.
- [I] SEAM-KEYS `[]` (svapna holds no key) is not a failure: the check runs.
- Runs: [I].

**T-O3-16 The time limit (O3-A8)**
- Verifies: C5, C6, S10, P2.3 T1, T2.
- [L-OD] git, GB, the real timer (the runner has no injected clock). `timeoutMinutes = 1`, a check that leaves `.git/HEAD.lock` and a `sleep 300`, prints `partial` and waits: `GateCheck.result: "timedOut"` with no exit code and a duration of at least 60 s and under 180 s **(timing)**; the log line has `timedOut: true`; the agent's result says the check was stopped at its time limit of 1 minutes, then `partial` (F1); no `sleep` of the lab is alive and the lock is gone (R1).
- [I] `shell.max_timeout_seconds = 2`, `timeoutMinutes = 1`, check `slp(5)`: it passes. The limit is not cut to 2 s.
- [R] `timeoutMinutes = 60` with `shell.max_timeout_seconds` at its default 600: the runner's limit is 3,600 s. Only a review item: with no injected clock it would take the hour.
- Runs: [I] + [L-OD].

**T-O3-17 Pass and fail by exit code**
- Verifies: C6, O3-Q6.
- [I] git, GB. `ex(0)` passes; `ex(1)`, `ex(2)`, `ex(3)`, `ex(255)` fail with that exit code; a check whose process ends by an access violation (`powershell -c "[Environment]::FailFast('x')"`, Needs PS) fails with the code Windows reports, never as `passed`.
- [U] Every `couldNotStart` cause from C6 (folder, launch, X4, keys, `targetChanged`) maps to a failed run.
- Runs: [I] + [U].

**T-O3-18 No permission prompt for a check (O3-A6)**
- Verifies: C7, N2, O3-Q7, Q8, O3-A6.
- [I] git, GB. CK and CE, each with a user ask rule and a user deny rule both matching `bash scripts/pass.sh` (prefix): `CFG(test=[pass])`, TASK. The check runs (`passed`); no `permissionAsked`, no `permission` record, no `started` marker (NOPERM); the agent's own `sh("bash scripts/pass.sh")` in the same chat is denied, so the rules are live.
- [I] A check that writes the svapna config file (always-ask under P2.1 R5 for an agent call) runs with no prompt in CK; see T-O3-84 for what it flags.
- Runs: [I].

**T-O3-19 Exactly one progress record per check**
- Verifies: C8, P3, Z20, Z30, R1.
- [I] git, GB. `CFG(test=[pass, pass2], constraint=[pass3])`: `gateProgress` in order `{ tests, pass, 1, 2 }`, `{ tests, pass2, 2, 2 }`, `{ constraints, pass3, 1, 1 }`, each stored before that check's shell starts (SEAM-HOLD-G `beforeCheck#n`: the record exists, the shell hasn't launched); exactly three `gateProgress` records for the three checks.
- [I] With FL5 `willRun: true`: a `gateProgress { layer: completion }` with no `name`, `index` or `count`, before FL5's call.
- [I] CA, SEAM-PR `PR3`, a U2 prompt for the second check: its one `gateProgress` is stored before the `permissionAsked` (Z20); after Allow once, no second `gateProgress` is stored before the check starts, so the run holds exactly one per check (Z30). The same with a U3 prompt, and with a deny (the denied check keeps its one record).
- [I] The app's Stop is `chat.cancel` (T-O3-53 covers what it does).
- Runs: [I].

**T-O3-20 The mode is read as each check starts**
- Verifies: C9, A3 M9.
- [I] git, GB, SPY-SHELL environment. CK, `CFG(test=[wait(w), envc])`. While `w` runs, `chat.setMode acceptEdits`. Expected: `w`'s environment is Ask's; `envc` runs with Accept edits' (the same set, read at its start: SEAM-ENGINE-LOG shows the mode read at `envc`'s start is `acceptEdits`).
- [I] CK, two checks, the second one's script changed by the agent: `chat.setMode auto` while the first runs. The first ends as usual, and the second asks as T-O3-63 says (C9).
- Runs: [I].

**T-O3-21 One `gateCheck` log record per attempted check**
- Verifies: C10, Z20, Z23, O3-Q8, P2.3 O3, N12.
- [I] git, GB. `CFG(test=[pass, fail])` with SEAM-KEYS `[K1]` and `fail` printing K1: two `gateCheck` lines beside the run's `toolCall` lines, each `{ type, taskId, run, layer: "tests", name, outcome, exitCode, timedOut, stopped, leftoversStopped, shell, durationMs, output }`; `outcome` `passed` then `failed`; `output` is the redacted log copy (`[redacted:svapna key]` in place of K1); no key named `command`, `args` or `folder`; NC holds.
- [I] `outcome` takes each `GateCheck.result` value across cases: `timedOut` (T-O3-16), `stopped` (T-O3-53), `couldNotStart` (T-O3-14 c).
- [I] Every check in `GateLayer.checks` has exactly one line, and no other check has one (Z23): a `couldNotStart` check (missing folder, keys unreadable, `targetChanged`) writes its line with `outcome: "couldNotStart"`, `exitCode` null, `durationMs` 0 and `output` empty; a check stopped at its U2 prompt (in `checks` per Z20) writes one with `stopped: true`; a check skipped after a deny, or after the first failure, writes none.
- [I] `big(2 MiB)`: the line's `output` is bounded as P2.3 O3 says (the first and last 512 KB with a note).
- Runs: [I].

---

## A failure (F)

**T-O3-22 What the agent gets (O3-A7)**
- Verifies: F1, F3, O3-A7.
- [I] git, GB. `CFG(test=[ex(3)])`: `finish_task`'s result is `error`, naming layer `tests`, the check's name and exit code 3, then the cut output; it doesn't hold the command (NC).
- [L-OD] A timed-out constraint (T-O3-16's heavy row): names layer `constraints` and "was stopped at its time limit of 1 minutes", no exit code. [U] The same text over each outcome.
- [I] T-O3-14 c's folder: names why it couldn't start, with no exit code and no output part (O0-P: only a check that ran has one).
- The result's wording is O0-P's: the tests pin it as literal text.
- Runs: [I] + [U] + [L-OD].

**T-O3-23 The output cut at its edges (O3-A7)**
- Verifies: F2, S11, N7, P2.3 O2, O4.
- [U] `cut_output` over model copies of exactly 8,000 characters: returned whole, no marker. 8,001: the first 4,000 and the last 4,000 with P2.3 O2's marker line between them, saying 1 character left out. 1,000,000: first 4,000, marker (992,000 left out), last 4,000.
- [U] Characters are Unicode scalar values: 8,000 `🙂` (32,000 bytes) is whole; 8,001 is cut, and no scalar is split.
- [U] Output empty after O2's cleanup and redaction reads `(no output)` (Z25): no bytes; only ANSI escape sequences; only `\r` characters. Output that is only a redacted value is not empty (it reads as its marker); output that is only spaces is kept as is.
- [I] GB. `big(1 MB)` with ANSI colour codes on every line and a CR progress bar (`10%\r50%\r100%\n`): the agent's output has no `ESC` byte, the progress line reads `100%`, the head is the pattern's first 4,000 characters after cleanup, the tail its last 4,000; the log's `output` is P2.3 O3's copy, with the escape bytes still in it.
- [I] Redaction, `FOO_TOKEN` set in the daemon's environment to a 40-character value V: the check prints V three times, once split by a colour code (`V[:20]` `ESC[31m` `V[20:]`). The result and the log hold no V (P2.3 O4's second pass catches the split copy in the model copy); markers read `[redacted:FOO_TOKEN]`.
- [P] For random outputs (lengths 0 to 40,000 around the 8,000 edge, random escape sequences, CRs, and up to three redaction values placed anywhere, overlapping the cut edges included): the result is never longer than 8,000 characters plus the marker line, holds no redaction value, and equals O2-cleanup-then-cut of the input.
- Runs: [U] + [I] + [P].

**T-O3-24 A failed run leaves the task open**
- Verifies: F3, S1, N4, P2.5 M1.
- [I] git, GB. `CFG(test=[fmt, fail])` (a check changes `src/a.txt`, then the run fails), TASK with `calls([fin("x"), sh("echo z")])`. Expected: TIP and the clone's `HEAD` are unchanged; WT keeps the agent's edit and `fmt`'s change (nothing reset); MSG order is `gateFinished { result: failed }`, then `finish_task`'s `error` result, then `sh`'s `NOTRUN-F` with P2.5's exact text; no `taskFinished`; the loop goes on with the next model call (REQ count grows by one).
- Runs: [I].

**T-O3-25 The tool line**
- Verifies: F4, Z20, P2.3 R1.
- [U] `display` for a failed check named `unit tests`: `checks failed: unit tests`. Names of 60 and 61 characters: whole, then cut to 60. A name with a TAB, U+202E and U+2066: each shown as a space (F4: control and bidi characters; U+200B is neither and stays).
- [U] A layer 5 `notDone` failure shows TXT-L5LINE; B4's result shows TXT-HELDLINE; neither starts with `checks failed:`.
- [I] The stored `toolResult`'s display equals `display`'s output.
- Runs: [U] + [I].

**T-O3-26 K2's breaker, with E first**
- Verifies: F5, F6, P1.4 K2, E1.
- [I] git, GB. `CFG(test=[fail], gateRetries=5)`; Tt `fin("same")` after each failure, three times: the third identical failure stops the run with `repeatedToolFailure` (K2), with no card; the task stays open; `failedRuns` is 3 (an agent that calls `finish_task` again without doing anything; SQ6, ruled test-only).
- [I] `gateRetries=2`, identical summaries: the third failure escalates (a card, `waiting`), never `repeatedToolFailure`.
- [I] `gateRetries=5`, summaries `s1`, `s2`, `s3`: no K2 stop; the loop goes on.
- [I] `gateRetries=5`, identical summaries, but the agent makes an `ok` edit between failures (`fin`, `ed`, `fin`, `ed`, `fin`, `ed`, `fin`): K2's count resets on each `ok` result (P1.4 K2 counts in a row), so no K2 stop; the 4th and 5th failures still go back.
- [I] F7 (O0-P 3b; Fable, 19 Dec): a failed run, then a turn that changes files and ends with no `finish_task`: no reminder, the run ends `waiting`. A later message's run of the same task with changes, no `finish_task` and no failure still gets its one reminder.
- Runs: [I].

---

## Retries and escalation (E)

**T-O3-27 Counting and the allowance (O3-A12)**
- Verifies: E1, E2, E3, O3-Q1, Q4, Q11, N5.
- [U] `allowance` over record lists: failed runs are the `gateFinished` with `result: "failed"` only; `stopped`, `cutOff`, `cancelled` and `passed` count nothing; allowance = the failing run's `gateRetries` plus the task's `tryAgain` answers.
- [I] git, GB. `CFG(test=[fail], gateRetries=2)`: runs 1 and 2 go back to the agent; run 3 stores the card. `gateRetries=0`: run 1 stores the card. `gateRetries=10`: runs 1 to 10 go back, run 11 stores the card.
- [I] Between runs 1 and 2, a Stop during run 2's check (stopped), a restart during run 3 (cutOff), then runs 4 and 5 fail with `gateRetries=2`: run 4 goes back (2 failed runs), run 5 stores the card (3 failed runs); `run` values are 1 to 5 (ONE).
- [P] Over random sequences of run outcomes and `tryAgain` answers with random `gateRetries` per run: a failed run goes back exactly when the failed runs so far, it included, are at most its allowance.
- Runs: [U] + [I] + [P].

**T-O3-28 Escalation `ask`: the card**
- Verifies: E4, P4, P7, D4.
- [I] git, GB. `CFG(test=[fail], gateRetries=0)`, TASK with `calls([fin("x"), sh("y")])`. Expected MSG order: `gateFinished failed`, `finish_task`'s `error` result (F1, still stored), `sh`'s `NOTRUN-F`, `gateCard { taskId, cardId, failedRuns: 1, allowance: 0 }` with no `plan`, `taskState waiting`. Tt got no request after the failure. `chat.list` shows the chat `idle` with its task open.
- Runs: [I].

**T-O3-29 Escalation `showPlan`: the request (O3-A13)**
- Verifies: E5, N10, Z19, O3-Q11, O3-A13.
- [I] git, GB, FP over FT. `CFG(test=[fail], gateRetries=0, escalation=showPlan)`, TASK; FP answers the plan call `text("plan: fix x")`.
- Expected for the plan request against the previous agent request: the model and `systemInstruction` bytes equal; `tools` bytes equal; the body adds `toolConfig: { functionCallingConfig: { mode: "NONE" } }` and nothing else outside `contents`; the call's `CallRequest.no_tool_calls` is true; `contents` is the previous request's plus the `finish_task` call, its failure result, the trailing calls' `notRun` results, then the `planRequest` note with TXT-PLANREQ, last. The note is stored before the call (MSG: `harnessNote { kind: "planRequest" }` precedes the request's send).
- [U] `request_body` with `no_tool_calls` and the same `tools`: byte-equal to the body without it except the added `toolConfig`. The `countTokens` body for the same request carries the same `toolConfig` (or, if the live check below finds `countTokens` refuses it, omits only it).
- [R] Before PR2: a live check (outside the test suite, by hand) that Gemini's `countTokens` accepts `toolConfig`; the PR records the answer (Z19).
- Runs: [I] + [U] + [R].

**T-O3-30 `showPlan`: the answer and its failures (O3-A13)**
- Verifies: E5, Z1, Z19, N10, P1.4 L7.
- [I] git, GB, FP. As T-O3-29, rows for FP's plan answer:
  - a. `text("plan")`: stored as a model message, then `gateCard { plan: "shown" }`, then `taskState waiting`.
  - b. `parts([text("plan"), functionCall(run_shell, {command: "rm -rf x"})])`: no tool runs (SPY-SHELL: no launch), no `toolCall` record for it, the stored message holds only the text; `plan: "shown"`.
  - c. `parts([functionCall(…)])` only, and d. `text("")`: no model message stored; `plan: "unavailable"`; `waiting`.
  - e. each error kind P1.4 L7 lists, one row per kind: `plan: "unavailable"`; the run ends `waiting`, not `stopped`.
  - f. `hang`, then `chat.cancel`: the call is aborted, no `gateCard` is stored, the run stops `userStopped` as P1.5 S2 says.
  - g. `hang`, then A queues a message: when FP answers `text("plan")`, no `gateCard` is stored; the queued message is delivered (P1.6 Q5) and counts as Keep working (T-O3-34).
- [I] Metering: one meter row for the plan call, role `wake`, owned by the task; with 60 model calls already made in the task the plan call is still made (no call cap, Z1).
- Runs: [I].

**T-O3-31 Let it try again**
- Verifies: E6, R9, P6, O3-Q10, N9, O3-A12.
- [I] git, GB. `CFG(test=[fail], gateRetries=2)`, three failed runs, card pending. A sends `gate.answer { tryAgain }`: result `{}`; MSG gains `gateCardAnswered { cardId, answer: "tryAgain" }`, then `harnessNote { kind: "gateRetry" }` with TXT-RETRY, then a run starts with exactly one model call next (Tt REQ count grows by one, its history ends with the note). The chat is `running`.
- [I] After the answer the allowance is 3, so the agent's next failed run (the 4th) stores a card again. Answering `tryAgain` on that card too makes the allowance 4: the 5th failed run stores the next card.
- [I] The retry's run appends P1.4 H7's `continued` record (with the note's `seq` as `requestSeq`) and restarts K2's count (Z26): with `gateRetries=2` and identical `fin("same")` summaries through runs 1 to 3, the card, Let it try again, then a 4th identical failure: it is the first in K2's new count, so no `repeatedToolFailure`; it stores the card (allowance 3).
- [I] The `gateRetry` note is a run start: `chat.get`'s run detection and the tail (`RunStart`) treat it as a user message (a later restart during this run is repaired as a run, T-O3-62).
- Runs: [I].

**T-O3-32 Mark done anyway**
- Verifies: E7, M1, R8, S8, D5, Q6, P4.
- [I] git, GB. Card pending after failed runs (`CFG(test=[mk(x), fail])`; delete `MK\x` before answering). `gate.answer { markDone }`: no check runs (no `MK\x`); the method answers `{ taskId, commit }` with the commit; MSG gains `taskFinished { by: "user", closedAs: "done", checks: "ran", gate }` with Mark done's message (P2.5 C2), then `gateCardAnswered { markDone }`; the mirror's `gate.cardAnswers` holds `{ cardId, answer: "markDone", at }` and is on `taskFinished`'s stored-only mirror.
- [I] SEAM-GIT `fail=commit-tree:128`: the method answers -32602 `commitFailed`; nothing is stored (no `taskFinished`, no `gateCardAnswered`); the card is still pending and can be answered again.
- [I] The override raises nothing by itself: FF's inputs at this close carry the failed runs and no extra raise.
- Runs: [I].

**T-O3-33 Keep working**
- Verifies: E8, O3-Q10, P2.5 O1.
- [I] git, GB. Card pending with `gateRetries=2`. `gate.answer { keepWorking }`: `{}`; MSG gains only `gateCardAnswered { keepWorking }`; no model call. A sends `fix it`: the task continues (P2.5's `continued`), and its next failed run (the 4th) stores a card again (allowance still 2).
- Runs: [I].

**T-O3-34 A pending card and messages**
- Verifies: E9, O3-Q10, P2.5 R1, P1.6 Q5.
- [I] git, GB. Card pending; A sends `chat.send "try y"` with no `gate.answer`: `gateCardAnswered { keepWorking }` is stored before the user message's own record (Z27), also for a message queued into the task while the card is pending, the task continues, and the card is no longer pending (`gate.answer` on it: `unknownCard`).
- [I] A message queued while the run is about to store the card (Tt `hold` before the failure result, A queues, release): no `gateCard`, no plan call (also with `showPlan`), the queued message is delivered, and the task's records count it as Keep working (the next failed run with no new allowance stores a card).
- [I] A card stops being pending when its task ends (Mark done, T-O3-52) and when a new gate run of its task starts (Keep working, then the agent's `fin` starts run n+1: the old `cardId` answers `unknownCard`).
- Runs: [I].

**T-O3-35 `gate.answer` errors**
- Verifies: P4, E9.
- [I] Error order (Z32, P2.5 X5's order): an unknown chat with any `cardId`: `unknownChat`; a wrong `cardId` during `daemon.shutdown`: `unknownCard`; the pending card during shutdown while a run is going: `shuttingDown`; the pending card while a run is going: `chatBusy`; `markDone` on the pending card while the workspace is `preparing` and no run is going: `workspaceBusy`.
- [I] git. A malformed `chatId`: P1.4 H40's plain error; an unknown chat: -32602 `unknownChat`; a `cardId` that is not the chat's pending card (never existed, already answered, an earlier card of the task): `unknownCard`; while a run is going (the agent is mid-turn): `chatBusy`; during `daemon.shutdown`: `shuttingDown`; `markDone` while the workspace is `preparing` (SEAM-HOLD): `workspaceBusy`; `markDone` with K1 failing: `commitFailed`. Each error stores nothing.
- [I] Answering the same card twice: the first succeeds, the second answers `unknownCard`.
- Runs: [I].

---

## A pass and the one tree (T)

**T-O3-36 Files the checks change are in the commit (O3-A11)**
- Verifies: T1, T3, T5, S23, O3-A11, P2.2 K4.
- [I] git, GB. The agent edits `src/a.txt` and adds `src/new.txt`; `CFG(test=[snap, fmt, ren, del])`. Expected: the commit's tree is T1 and holds `snap/out.snap`, `fmt`'s version of `src/a.txt`, `src/b2.txt` and no `src/b.txt`, no `src/new.txt`; `changedByChecks` (in `taskFinished.gate` and the mirror) is, in path order, `snap/out.snap` added, `src/a.txt` modified, `src/b.txt` deleted, `src/b2.txt` added, `src/new.txt` deleted (no rename detection; statuses are T0 against T1).
- [I] A check that touches a file without changing its bytes: not in `changedByChecks`.
- Runs: [I].

**T-O3-37 Nothing in the check's job writes after T1 (K1's forms)**
- Verifies: T1, Z3, S23, N6, P2.3 X11, O3-A11.
- [L] GB, ND, PS, on the Dev Drive. For each K1 writer form (`bgBash`, `bgNode`, `bgPs`, `bgCmd`, `delay`, `all`) as the only check, repeated 5 times each, each form in its own chat and all at the same time; the check ends once its writers have written. After the gate closes the task,
  - the commit's tree holds `pre-<form>.txt`, `bg-<form>.log` and `tracked-<form>.txt` exactly as they were when the check's runner returned (the commit's tree is a T1, and every file of the clone equals it once the task is closed);
  - a recursive watch on the clone (outside `.git`), started before the run, sees no event after `afterCheck#1` for 30 s (the test takes two snapshots, 30 s apart, after the last run of every form, and they are equal);
  - no writer whose pid the form recorded is alive at `afterCheck#1` (a process that started after the pid was recorded is a later one with the same id, and one that can't be read counts as the writer); the `gateCheck` line has `leftoversStopped: true`; no line in `bg-<form>.log` is stamped after the runner returned; there is no `late.txt` (O3-A11).
- [L-OD] The same 30 runs on an NTFS folder given by `O3_LAB_C` (K1 ran both drives).
- Not a case: a writer started through WMI, Task Scheduler, a service or a COM broker is outside every job and can write on (K1 note 1); no case claims anything about it (Z3). T-O3-38 tests what S23 does promise there.
- Runs: [L] + [L-OD].

**T-O3-38 One tree for the guard, layer 5, the floor and the commit**
- Verifies: T2, N6, Z3, W1, H1, H3.
- [I] git, GB, FG spy, FL5 `willRun: true` `done`, FF spy. `CFG(test=[pass], criteria="c")`, TASK. At SEAM-HOLD-G `afterT1` the test writes `src/late.txt` into the clone and changes `src/b.txt` (standing in for a writer outside the job). Expected: FG got T1's change list (only `src/a.txt`); FL5 got T1 and S; FF got `changedByChecks` from T0 against T1; the commit's tree is T1 (no `src/late.txt`, the old `src/b.txt`); SEAM-GIT shows no staging after T1 (K1 commits T1 itself).
- [I] The late writes are the next task's: A sends `next`, Tt `fin("n")`: that task's T0 holds them and its close commits them.
- Runs: [I].

**T-O3-39 Staging T1 fails (Z22)**
- Verifies: T1, D3, Z22, E1.
- [I] git, GB. SEAM-GIT `fail=write-tree:128` at T1. Expected: `gateFinished { result: "cutOff", layers: [] }`; no FG, FL5 or FF call; `finish_task` gets an `error` result; the run stops `commitFailed`; the task stays open; `failedRuns` unchanged; the next `fin` starts run 2.
- Runs: [I].

**T-O3-40 Tree cost on a big clone (K1 timings)**
- Verifies: B3, T1, Z4 (K1 "Results" timing table).
- [L-OD] git, GB. A clone of R plus 50,000 tracked files (500 folders of 100), preparation done (its `sync_indexes` warms svapna's kept index). A task editing 10 files, `CFG(test=[pass])`, 5 runs. **(timing)** On the Dev Drive: T0 and T1 each take best-of-five under 2 s (K1 measured 0.25 to 0.5 s) and every run under 10 s. With `O3_LAB_C`: best-of-five under 5 s (K1: 1.0 to 1.7 s), every run under 20 s. SEAM-GIT shows no new temporary index in any run (a cold index costs 10 to 60 s, K1).
- Runs: [L-OD].

**T-O3-41 The commit after a pass**
- Verifies: T5, T6, P2.5 C1, C2, P2.2 K1, K2, K6.
- [I] git, GB. `CFG(test=[pass])`, the agent edits and makes two commits of its own with `sh("git commit …")`. Expected: MSG order `gateFinished passed`, then P2.5 C1's close; one commit on S with T1's tree, the summary's message and the two trailers, flag `agentCommitsFolded`; `finish_task`'s result and display are P2.5 F4's.
- [I] `CFG(test=[undo])` (the check puts back every agent change): no commit, P2.5 C4's "nothing had changed" result, TIP = S; `checks: "ran"` with `TaskGate.last: "passed"`.
- Runs: [I].

**T-O3-42 The loop, end to end (O3-A10)**
- Verifies: T6, P1, P2, D5, O3-A10, E3.
- [I] git, GB. `CFG(test=[scripts/check.sh])` where `check.sh` fails unless `src/a.txt` holds `fixed`. Tt: `ed(src/a.txt, a2, A2)`, `fin("x")`; after the failure, `ed(src/a.txt, a3, fixed)`, `fin("y")`. Expected: the branch holds exactly one new commit; `taskFinished { checks: "ran", gate: { runs: 2, failedRuns: 1, last: "passed", layers: [L(tests: passed[check: passed])], changedByChecks: [], surface } }`; the mirror's `gate.runs` lists both runs with their `startedAt` and `layers`, `ran: true`, `failedRuns: 1`, `allowance: 2`.
- Runs: [I].

**T-O3-43 A commit failure after a pass**
- Verifies: T7, P2.5 C5, Z13, P2, E1.
- [I] git, GB. `CFG(test=[pass])`, SEAM-GIT `fail=commit-tree:128` once. Expected: `gateFinished passed`, then `finish_task` gets P2.5 C5's "commit failed" result, the run stops `commitFailed`, the task stays open, `failedRuns` 0. The agent's next `fin` (A sends `retry`) starts run 2, which passes and commits.
- [I] Instead of retrying, `task.markDone`: the close has `checks: "noneRan"` and no `gate` (the passed run didn't close the task, Z13); the mirror's `gate.runs` still lists the passed run.
- [I] With a failed run before the passed one, then Mark done: `TaskGate { runs: 1, failedRuns: 1, last: "failed" }`, `changedByChecks` empty.
- Runs: [I].

**T-O3-44 Criteria only: T1 at once**
- Verifies: T1, T4, H1.
- [I] git, FL5 `willRun: true`, `done`. `CFG(criteria="c")`: SEAM-HOLD-G shows `afterT1` reached with no shell launched; FL5 got T1; the run passes and commits.
- Runs: [I].

**T-O3-45 Until O6, P2.8 brings the task back as today**
- Verifies: T8, H3.
- [I] git, GB. Shipped floor stub. A gate pass closes the task; P2.8 B1's behaviour after the close is byte-identical to the same task closed before O3 (same records after `taskFinished`, apart from the `gate` fields).
- Runs: [I].

---

## Mark done and other ends (M)

**T-O3-46 Mark done, Close task and Discard run no gate**
- Verifies: M1, N8, Q6.
- [I] git, GB. `CFG(test=[mk(x)], constraint=[mk(y)])`, the agent edits, the run ends `waiting` with no `fin`. `task.markDone`: no marker, no gate event, `checks: "noneRan"`, one commit. Same for Close task (`closedAs: "abandoned"`) and Discard.
- Runs: [I].

**T-O3-47 Mark done while a check runs (O3-A16)**
- Verifies: M2, R1 (stale locks), N5, S17, P7, O3-A16.
- [I] git, GB. `CFG(test=[lock(index.lock)], constraint=[mk(c)])`, Tt `calls([fin("x"), sh("y")])`. While `lock` waits, `task.markDone`. Expected, in order: the check's job is killed (its shell pid gone); `gateFinished { result: "cancelled", layers: [L(tests: stopped[lock: stopped])] }`; `finish_task` gets an `ok` result with TXT-CANCEL; `sh` gets `NOTRUN-F`; then P2.5 C1 with `by: "user"`, `closedAs: "done"`, Mark done's message, K1 staging the work tree; the method answers `{ taskId, commit }` only after these are stored. No `MK\c`. `.git/index.lock` is gone before K1 runs and one diagnostics line records it. `failedRuns` unchanged.
- [I] The answered call means CALLS holds for the next task's first request.
- Runs: [I].

**T-O3-48 Mark done during a gate prompt, layer 5 or between checks**
- Verifies: M2, Z28, Z28a, R1, P2.4 A4.
- [I] git, GB. Rows: a. CA, SEAM-PR `PR3`, a U2 prompt pending: the prompt is cancelled with `permissionCancelled`, then rows of T-O3-47. b. FL5 `hang`: FL5's future is dropped, `cancelled`, the close. c. SEAM-HOLD-G `afterGateStarted` (before any check): `cancelled` with `layers: []`. d. `afterT1`, before the guard: `cancelled`; K1 stages the work tree afresh (Mark done's staging, not T1). e. Mid-T1 staging (the check leaves a 300 MB sparse file, so staging takes a second or more; the request comes once the check's log line is there): the staging is finished or abandoned first, its tree is used nowhere (the commit's tree is K1's fresh staging, which includes a file the test wrote into the clone during the hang), then the M2 steps (Z28). T0's staging is outside M2: T-O3-97 (Z28a).
- Runs: [I].

**T-O3-49 Mark done during a gate, then K1 fails**
- Verifies: M2, P2.5 C5, P2.5 Q27.
- [I] git, GB. As T-O3-47 with SEAM-GIT `fail=commit-tree:128` at the close. Expected: `gateFinished cancelled` and `finish_task`'s `ok` result are stored; nothing more; the task stays open; the run stops `commitFailed`; the method answers -32602 `commitFailed`. A second `task.markDone` (K1 healthy) closes the task, with no gate.
- Runs: [I].

**T-O3-50 A cut after M2's step 3 leaves no unanswered call**
- Verifies: M2, R10, CALLS, P1.5 R2.
- [K] git, GB, kill point `afterCancelResult`; also [IS] as a crash image ending at `finish_task`'s TXT-CANCEL result. After restart: the task is open; `gateFinished cancelled` is there; `finish_task` is answered once (repair adds nothing to it); the run is repaired as P1.5 R2 says; `task.markDone` closes the task; the next task's first provider request passes CALLS.
- Runs: [K] + [IS].

**T-O3-51 Close task and Discard during a gate**
- Verifies: M3, P2.5 X5.
- [I] git, GB. While a check waits: `task.close` and `task.discard` answer -32602 `chatBusy`; nothing is stored; the check keeps running and the gate finishes normally after `go`.
- Runs: [I].

**T-O3-52 Mark done past `gateFinished`, and with a card pending**
- Verifies: M4, E9.
- [I] git, GB. SEAM-HOLD-K `k1Start` after a passed run: `task.markDone` answers `chatBusy`. SEAM-HOLD-G `inPlanCall` (`showPlan`): `chatBusy`.
- [I] A card pending (run ended `waiting`): `task.markDone` closes the task as usual (no check), and the card is no longer pending.
- Runs: [I].

---

## Stop, restart and repair (R)

**T-O3-53 Stop during a check (O3-A14)**
- Verifies: R1, N5, P2.3 K1, P1.5 S2, P2.5 X1, O3-A14.
- [L] GB. `CFG(test=[pass, slp(600)], constraint=[mk(c)])`. Once `slp` runs, `chat.cancel`. Expected: the shell and `sleep` are gone **(timing)** best of five runs within 1 s of the request, every run within 5 s; `gateFinished { result: "stopped", layers: [L(tests: stopped[pass: passed, slp: stopped])] }`; `finish_task` gets INT-U; trailing calls `notRun`; `taskState stopped userStopped`; the task open; WT and TIP unchanged; no `MK\c`; `failedRuns` unchanged; the `gateCheck` line has `stopped: true`.
- [I] SPY-SHELL variant (no timing): the same records.
- [I] Stop at a U2 prompt (CA, `PR3`): `permissionCancelled`, `stopped`. Stop during FL5 `hang`: FL5 dropped, `stopped`.
- Runs: [L] + [I].

**T-O3-54 Stale git locks after a killed check, and before T1 (O3-A14)**
- Verifies: R1, Z5, Z24, K2 (spike), P2.2 G4, N4.
- [I] git, GB. For each lock `index.lock`, `HEAD.lock`, `config.lock`, `packed-refs.lock`, `refs/heads/svapna/x.lock`, `refs/tags/a/b.lock`, a check `lock(<p>)` killed three ways: Stop, a timeout (FC), Mark done. Expected each: the lock file is gone before any later tree or commit, after the job is empty (SEAM-HOLD-G shows the job's process count 0 when the delete happens); one diagnostics line says how many were deleted; the next gate run (after Stop or timeout) passes and commits.
- [I] (DM) `refs/heads/z.lock` made a symbolic link to `TR\outside\victim`: G4's check fails, nothing is deleted through the link, `victim` still exists, and the gate's next git step fails with G4's typed error (no silent success).
- [I] Locks outside K2's closed list (`.git/shallow.lock`, `.git/logs/HEAD.lock`, `.git/objects/info/x.lock`) are left in place, and the commit still succeeds (SQ3, ruled test-only).
- [I] Before T1 (Z24): a check that exits 0 after creating `.git/HEAD.lock`, and another that leaves a backgrounded `bash -c 'touch .git/refs/heads/y.lock; sleep 600' &` killed by P2.3 X11's wind-down: the cleanup runs once after the last check's job is empty and before T1 is staged (SEAM-HOLD-G `afterT1`: the locks are already gone), one diagnostics line says how many, and the run passes and commits. With no lock present, the cleanup deletes nothing and writes no line.
- [I] The cleanup before T1 runs only on a run whose layers finished without a failure (T1 is taken); after a failed run, locks a normally-exiting check left stay until the next kill or the next run's cleanup.
- Runs: [I].

**T-O3-55 A restart during a check**
- Verifies: R2, R6, N11, P2.3 J3, K2, P1.5 R2, P2.8 W5.
- [K] git, GB. Kill point `inCheck#1` with `CFG(test=[wait(w), mk(b)])`. Before restart: the `wait` shell is gone (it died with the agent job). After restart, repair stores `gateFinished { result: "cutOff", layers: [] }`, then `finish_task`'s `error` result TXT-CUTOFF (not P1.5's `notRun`), then P1.5 R2's rows; `failedRuns` unchanged; no `MK\b`, and `MK\w.started` was written once only (no check re-run).
- [K] Running repair twice (a second restart) changes nothing more.
- Runs: [K].

**T-O3-56 The repair sweep between `gateStarted` and `taskFinished` (O3-A15)**
- Verifies: R2, R3, R7, R10, P2.5 C7, Z11, P1.5-A3.
- [K] + [IS] git, GB. One run per kill point; each expected repair, and the same on a second restart:

  | Cut after | Repair |
  | --- | --- |
  | `afterGateStarted`, `inCheck#n`, `afterGateCheckLog#n` | `cutOff`, TXT-CUTOFF, no retry (R2) |
  | `afterT1` (before `gateFinished`) | `cutOff`, TXT-CUTOFF (R2) |
  | `afterGateFinished` with `failed`, within the allowance | `finish_task` gets the `error` result built from `gateFinished.failed` (layer, name), trailing `notRun`, then P1.5 R2's resumable row (R10) |
  | `afterGateFinished` with `failed`, beyond the allowance | the `error` result, `notRun`, then the card and `taskState waiting` (R10, R7); under `showPlan` with no `planRequest` stored, the card has `plan: "unavailable"` and FP gets no call (Z29) |
  | `afterGateFinished` with `failed`, layer `completion` | O5 H2's result and its stored-only `gateFailure` rebuilt from the `completion` layer's verdict (T-O3-96, Z31) |
  | `afterGateFinished` with `stopped` | INT-U (R10) |
  | `afterGateFinished` with `cancelled` | TXT-CANCEL; the task stays open (R10) |
  | `afterGateFinished` with `passed` | TXT-CUTOFF; the task stays open; a later `fin` commits once (R3) |
  | `afterTaskFinished`, `afterMirror` | P2.5 C7 completes the close |

- The rebuilt failure (Fable, 19 Dec): the exit code, the time limit (from the duration, to the nearest minute, at least 1) or "could not start", then "svapna restarted before it could pass on the check's output, so it is not shown here.", with no output part; the run still counts as failed.
- Expected throughout: ONE and CALLS hold; no check runs during repair (marker counts unchanged).
- Runs: [K] + [IS].

**T-O3-57 A pending gate prompt at a restart**
- Verifies: R4, P2.4 A5, A3 R1.
- [K] git, GB. CA, `PR3`, kill point `atPrompt#1`. After restart: the prompt is cancelled first (`permissionCancelled`), then `cutOff` and TXT-CUTOFF; `pendingAsk` false.
- Runs: [K].

**T-O3-58 Rebuilt state equals the live one**
- Verifies: R5, D2, W3, O3-A15.
- [I] git, GB. A task with: run 1 failed (`gateRetries=2`), run 2 stopped, run 3 failed with `gateRetries=0` in its `gateStarted` (card pending), one `configEdited inApp`. The live gate state (failed runs 2, allowance 0, pending card, edit facts) equals the state rebuilt by a fresh load of the same records, field by field.
- [I] After a normal restart the card is still pending and `gate.answer { tryAgain }` works.
- [I] The config changed after the runs (the app sets `gateRetries=9`): the rebuilt allowance still comes from `gateStarted` (0).
- [P] Over random record sequences built from the D events: rebuilt = live after every append.
- Runs: [I] + [P].

**T-O3-59 Repair never runs a check; a resumed task starts a new run**
- Verifies: R6, N11.
- [K] git, GB. After T-O3-55's repair, the task resumes (P1.5); Tt `fin("again")`: a new `gateStarted { run: 2 }`; the checks run once each in run 2; run 1 stays `cutOff`.
- Runs: [K].

**T-O3-60 Repair to `waiting` on a card or a held config (R7)**
- Verifies: R7, Z11, Z19, Z29, E5, B4.
- [IS] + [K] git, GB. Rows:
  - a. `ask`, records ending with a failed run beyond the allowance and its result, no `gateCard`: repair stores `gateCard`, then `taskState waiting` (not P1.5's plain `waiting`).
  - b. `showPlan`, cut `afterPlanEnded` (the plan's `messageEnded` stored): card with `plan: "shown"`, `waiting`.
  - c. `showPlan`, cut `inPlanStream`: the plan message is closed as P1.5 R2 closes any message; card with `plan: "unavailable"`; FP gets no plan call after restart.
  - d. `showPlan`, cut `afterPlanRequest` (note stored, no output): card `unavailable`; no call is made again; a resume (or a `chat.send`) never sends a tool-enabled request whose last item is the `planRequest` note.
  - d2. `showPlan`, cut after the failure result and trailing `notRun`, before the `planRequest` note: repair stores the card with `plan: "unavailable"` and `taskState waiting`, stores no `planRequest` note, and FP gets no call (Z29).
  - e. a clean Stop during the plan call (T-O3-30 f), then restart: no card (the run ended `stopped`).
  - f. records ending with `gateCard` and no `taskState`: repair stores `taskState waiting`, not `interruptedByRestart`.
  - g. records ending with B4's held result (with `gate: "held"`) and, in a second image, held result then a trailing `notRun`: `taskState waiting` in both (the marker is found whatever follows it).
  - h. the allowance for row a comes from `gateStarted` after the app changed `gateRetries`.
- [I] B4 and E5 store the trailing calls' `notRun` before `waiting` or the `planRequest` note (record order).
- Runs: [IS] + [K] + [I].

**T-O3-61 A cut inside Mark done anyway**
- Verifies: R8, E7, Z17, P2.5 C7.
- [K] + [IS] git, GB. Cut `afterTaskFinished` (its mirror holds the card answer, `gateCardAnswered` missing): repair completes the close and appends `gateCardAnswered { markDone }` once; a second restart adds nothing.
- Runs: [K] + [IS].

**T-O3-62 A retry's run**
- Verifies: R9, E6, Z11.
- [K] + [IS] git, GB. a. Cut `afterCardAnsweredTryAgain`: repair appends the `gateRetry` note once, and the run is repaired as a run start (resumable, as a user message). b. Cut mid-stream in the model call after the note: repaired as P1.5 R2 repairs a run started by a user message.
- Runs: [K] + [IS].

---

## Auto chats and sticky checks (U)

All [I] cases here use SEAM-PR `PR3`, FJ-0 and SEAM-ELEV false unless a row says otherwise.

**T-O3-63 An unknown script asks before it runs (O3-A17)**
- Verifies: U1, U2, U7, N2, N3, S19, P5, A3 P3, S5, S6.
- [I] git, GB. CA, `CFG(test=[{ name: "t", command: "./scripts/test.sh CANARY-1" }])`. The agent edits `scripts/test.sh`, then `fin("x")`. Expected: before the script runs, `permissionAsked { callId: <finish_task's id>, tool: "run_shell", summary: "./scripts/test.sh CANARY-1" after O4 redaction, reasons: [unpinnedRun], scripts: [ScriptView with a diff against BASE], stop: { kind: "structural" }, offers: [allowOnce, deny], gateCheck: { layer: "tests", name: "t" } }`; FJ got no call; no `autoVerdict`; `pendingAskId` set (A3 P10).
- [I] Allow once: A3 P5's re-check passes, the script runs held (a write to it from a test thread during the run fails with a sharing violation), `permissionAnswered.pins` holds it, and the next gate run doesn't ask.
- [I] The baseline `scripts/test.sh` unchanged: no prompt.
- [I] A command that isn't fully parsed (`bash ./scripts/test.sh $X`, A1 V2), script changed by the agent: asks with the script, is pinned by Allow once, and the next gate run doesn't ask.
- [I] In such a command, an interpreter outside the clone named by its full path (Paril, 20 Dec): with `-m checks` there is no prompt and the check runs. Still asking: an interpreter inside the clone that Auto doesn't know, and the agent's changed script given to the outside interpreter.
- [I] An argument that no file name can hold (Paril, 22 Dec), on two gate runs in a row: `grep -E 'a|b' src/a.txt`, `grep 'a*' src/a.txt`, and the same with each of `?`, `<`, `>` and `"`; and such a word after a baseline script (`bash ok.sh 'a*'`, `python ok.py 'a*'`) or a module's name (`python -m this 'a*'`): no prompt, and each check runs.
- [I] Still asking, on two gate runs in a row, with `unpinnedRun` and no pin after Allow once: a script word (`bash 'x*.sh'`, `python 'x*.py'`), one after the interpreter's options (`bash -x 'x*.sh'`, `python -u 'x*.py'`, and with a value, `bash -o pipefail 'x*.sh'`, `python -W ignore 'x*.py'`), a command word (`'./x*.sh'`), and an argument that is a link to a remote target.
- Runs: [I].

**T-O3-64 U2 decides from the report, not the verdict (Z6)**
- Verifies: U2, Z6, Q8.
- [I] git, GB. CA, a user deny rule matching `./scripts/test.sh` and a check `./scripts/test.sh .env CANARY-2`, script changed by the agent: the prompt still comes, with `unpinnedRun`; the deny rule and the secret-file deny decide nothing; Allow once runs the script held.
- Runs: [I].

**T-O3-65 Two prompts in one run (Z21)**
- Verifies: U2, Z21, C8.
- [I] git, GB. CA, two checks whose scripts the agent changed: two `permissionAsked` with the same `callId` and different `askId`s, each preceded by its own `gateProgress`; answering the first doesn't answer the second.
- Runs: [I].

**T-O3-66 The target changed while the prompt waited**
- Verifies: U2, C6, Z21, A3 P5.
- [I] git, GB. CA, U2 prompt pending; the test rewrites `scripts/test.sh`; A answers Allow once. Expected: no denial is stored (no `actionKey` deny), no pin; the check doesn't run (SPY-SHELL: no launch); `GateCheck.result: "couldNotStart"` with reason `targetChanged`; the run fails as F says and counts one failed run; the layer is `failed`, never `notRun`.
- Runs: [I].

**T-O3-67 A tool outside the clone asks every time**
- Verifies: U2, A3 S1, S5 (never pinned outside the workspace).
- [I] git, GB. CA, a check whose command word is an absolute path under `TR\tools\lint.sh` (outside the clone): asks at every gate run, with Allow once each time; `pins` is empty after each allow.
- Runs: [I].

**T-O3-68 Held until the check's run ends**
- Verifies: U2, N3, A3 S2.
- [I] git, GB. CA, a check whose command runs two known run files (`bash scripts/a.sh && bash scripts/b.sh`, both pinned or unchanged): during the run, writes to both fail; after `gateCheck` is logged, both can be written (HC).
- Runs: [I].

**T-O3-69 Denied or blocked in the task asks (O3-A18)**
- Verifies: U3, U7, Z21, A3 C3, C4, C6, P8, J4.
- [I] git, GB. CA. Earlier in the task, an agent `sh("npm test")` answered Deny. Then `CFG(test=[{ command: "npm test" }])` (SPY-SHELL), `fin`: `permissionAsked { stop: { kind: "deniedInTask" }, offers: [allowOnce, deny], gateCheck }`; Allow once lifts the key after A3 P5's re-check and the check runs.
- [I] A judge block earlier in the task (FJ `BLOCK` on an agent `taskkill /im x`), then a check `taskkill /im x`: asks with `blockedInTask`.
- [I] The key resolves against the check's folder (Z21): the agent's denied `./x.sh` run in the root, and a check `./x.sh` in folder `sub` (a different file): no prompt; the same check in folder `.`: asks.
- [I] A deny counts in A3 J1's `taskDenials`; the check is not in the next agent call's `earlierActions` (FJ records the input of a later scripted agent call).
- Runs: [I].

**T-O3-70 U3 in every mode (O3-Q2 (b))**
- Verifies: U1, U3, O3-Q2, A3 N9.
- [I] git, GB. CK and CE: an earlier denied `npm test` makes the `npm test` check ask with `deniedInTask`; SEAM-ENGINE-LOG shows the key call in `Mode::Auto` with `known_run: None`, report-only (no file opened, SEAM-IO-COUNT 0).
- [I] A block in Auto, then `chat.setMode ask`: the check still asks with `blockedInTask`.
- Runs: [I].

**T-O3-71 U2 and U3 together: one prompt**
- Verifies: U3, A3 F1.
- [I] git, GB. CA, a changed script whose key was denied earlier: one `permissionAsked` with `reasons: [unpinnedRun]`, `scripts`, and `stop: { kind: "deniedInTask" }` (A3 F1's order); Allow once pins the script and lifts the key.
- Runs: [I].

**T-O3-72 A deny at a gate prompt: the layer is "not run" (O3-A17)**
- Verifies: U4, Z15, C1, W1, H1, H3, O3-Q3, S20.
- [I] git, GB, FG spy, FL5 spy (`willRun: true`, `done`), FF spy. CA, `CFG(test=[t1 (changed script), mk(t2)], constraint=[mk(c)])`. Deny at `t1`'s prompt. Expected: `permissionAnswered { deny, actionKey }` stored; `t1` and `t2` don't run (no `MK\t2`); `MK\c` exists; FG and FL5 were called; the run is `passed` and commits; `gateFinished.layers` holds `L(tests, notRun, reason: denied, checks: [t1: stopped])` (the check stopped at its prompt, Z20) and `L(constraints: passed)`; FF's inputs list `tests` "not run" with `denied`; the next gate run asks again for `t1` with `deniedInTask`.
- [I] Deny in layer 4: layer 4 `notRun`, the run passes.
- Runs: [I].

**T-O3-73 The Auto environment for checks**
- Verifies: U5, A3 G1, G2.
- [I] git, GB, SPY-SHELL. CA: an `envc` check sees `GIT_CONFIG_COUNT=1`, `GIT_CONFIG_KEY_0=credential.helper`, `GIT_CONFIG_VALUE_0=` (empty). CA with SEAM-ELEV true (degraded): the same three. CK: none of them.
- [I] A U2 prompt raised in CA, then `chat.setMode ask`, then Allow once: the check runs with G1's three variables.
- Runs: [I].

**T-O3-74 Degraded Auto: an elevated daemon keeps the unknown-script stop**
- Verifies: U1, U2, AGY-O3-P1 (Paril, 18 Dec), A3 D1, A1 C1, O3-A18.
- [I] git, GB. CA with the agent's changed `./scripts/test.sh` check and an earlier denied key on a second check. Rows:
  - a. SEAM-ELEV true, the only D1 cause (`autoDegraded` = `[elevated]`): the changed script asks before it runs, exactly as T-O3-63 says (`unpinnedRun`, `scripts`, `stop: { kind: "structural" }`, allow once and deny, `gateCheck`); FJ got no call. Allow once runs it held and pins it, and the next gate run doesn't ask. The unchanged baseline script doesn't ask. The denied key asks with `deniedInTask`.
  - b. SEAM-ELEV true and SEAM-SHELL kind `powershell` (`[elevated, powershellOnly]`, a PowerShell-form check): no U2 prompt, since a cause other than elevation is present; U3 still asks.
  - c. SEAM-SHELL kind `powershell` alone: no U2 prompt; U3 still asks.
  - d. notice raised (`noticeChanged`) alone, and with SEAM-ELEV true as well: no U2 prompt in either; U3 still asks.
  - Each row: G1's variables are present (T-O3-73).
- Runs: [I].

**T-O3-75 No judge and ordinary prompt records**
- Verifies: U6, U7, N2, A3 P10, A4 W.
- [I] git, GB. Over T-O3-63 to 74: FJ got no call for any check, and no `autoVerdict` was stored; every gate `permissionAsked` set `pendingAskId` and `pendingAskMode: "auto"` in CA (so A4 notifies), `askId` unique.
- Runs: [I].

---

## Hooks for later packages (H)

**T-O3-76 Layer 5's hook: when and with what**
- Verifies: H1, B5, T4, Z15, Q10, Q12.
- [I] git, GB, FL5. `CFG(test=[pass], constraint=[ex(0)], criteria="c")`, FL5 `willRun: true`, `done`: FL5 got T1, S, FG's sections (or none before O4), and `[L(tests: passed[pass]), L(constraints: passed[ex0])]` with no output field; `gateProgress { layer: completion }` precedes the call.
- [I] FL5 is never asked on a task with no change (T-O3-05 rows with FL5 `willRun: true`: no call).
- [I] The shipped stub: `layer5_will_run` is false for any config, and `layer5` returns `skipped`.
- Runs: [I].

**T-O3-77 Layer 5's answers**
- Verifies: H2, E1, E3, S25, Q11, D3.
- [I] git, GB, FL5. `CFG(test=[pass], criteria="c", gateRetries=2)`. Rows of FL5's answers per run:
  - `skipped`, and `done`: the run passes and commits.
  - `notDone { reasons: ["r1"] }` first in the task: `gateFinished { failed, failed: { layer: "completion" } }` with no `name`; the agent's result holds the reasons in place of output, marked as the judge's words; one failed run; the tool line is TXT-L5LINE.
  - `notDone` then `notDone`: run 2 passes and commits T1; FF gets both answers.
  - `unsure`, and `couldNotRun { cause }`: passes, commits, the answer reaches FF.
  - `gateRetries=0`, first `notDone`: the card (E applies).
- Runs: [I].

**T-O3-78 Floor inputs at every close**
- Verifies: H3, Z14, Z15, S20, Q14.
- [I] git, GB, FF, FG. Closes: a gate pass after a failed run; a pass with a layer "not run" (T-O3-72); a Mark done with no gate run; a Mark done anyway. FF is called once per close with: FG's result or none; the task's failed runs; the closing run's "not run" layers with reasons; every layer 5 answer of the task, from every run, read from the records (an earlier run's `notDone` included); T3's paths (empty for a Mark done).
- [I] The shipped stub does nothing: the close's records equal the same close with FF absent.
- Runs: [I].

**T-O3-79 The hooks are seams that change no record**
- Verifies: H4, D5.
- [S] Both hooks are plain functions in the `gate` module.
- [U] The mirror's `gate` serialised with the stubs matches a golden file whose O5 and O6 fields are absent (not `null`); a fixture with those fields added still reads.
- Runs: [S] + [U].

---

## Wiring O4 and O1 (W)

**T-O3-80 The guard's call (O3-A20)**
- Verifies: W1, Z15, O4 W1, I1 to I3.
- [I] git, GB, FG spy. `CFG(test=[pass], testFiles=["tests/**"], checkConfig=["ci/**"])`, TASK: FG called once, after T1 and before FL5, with T1's changes against S (K4's statuses, no renames), `testFiles` and `checkConfig` from the run's snapshot, the clone root, the run files and the edit facts; `surface` in the mirror holds FG's `{ flag, raisesFloor, causes }`, `TaskGate.surface` holds `{ flag, causes }`.
- [I] Not called on a failed run; called on a run passed with a denied layer (T-O3-72).
- [I] FG absent (before O4): `surface: null` in both places, never `none`; `testFilesAtStart: null`.
- [I] FG real (O4 merged): an agent edit of existing `tests/unit_test.sh` gives `surface.flag` `weakening`.
- Runs: [I].

**T-O3-81 Run files for the guard**
- Verifies: W2, O4 I4, O4-Q4.
- [I] git, GB, FG spy. `CFG(test=[./scripts/a.sh], constraint=[bash scripts/b.sh])` in CK: FG's run files hold both scripts' paths; SEAM-IO-COUNT shows no file opened or hashed for them (report-only, no predicate).
- [I] In CA (`PR3`), the report U2 made serves for each check that ran (SEAM-ENGINE-LOG: one Auto call per check, not two).
- [I] A layer skipped after a deny (T-O3-72): its checks' run files are still in FG's input.
- Runs: [I].

**T-O3-82 Retired: no check in an Auto chat before PR3 (O3-A19)**
- Verifies: U8, PR4, C9, N13, Z22.
- Pinned PR4's rule while only PR1 and PR2 were on main. With PR3, checks run in Auto: T-O3-63 to 75 and 20 replace it.
- [R] The PR3 that retires these cases merges after O8's bump-and-copy PR or in one stack with it.
- Runs: [R].

**T-O3-83 Config-edit facts (O3-A20)**
- Verifies: W3, Z8, Z9, Z10, O4 E1 to E5, O1 I3.
- [I] git. A task opens with the config `ok`: its start record holds `configHash` and `configState: "ok"`.
- [I] The app sets a config that changes `test`: O1's I3 event carries `gateConfigChanged: true`, and the chat's `tasks.jsonl` gains `configEdited { edit: "inApp", hash, gateChange: true }`. A set that changes only `defaultMode`: `gateConfigChanged: false`, a record with `gateChange: false`, and FG's facts have no `inApp`. Each field of `test`, `constraint`, `criteria`, `testFiles`, `checkConfig` alone gives `true`.
- [I] `outside`: an outside edit, then ACK: `configEdited { edit: "outside" }`. A hold present when the task started, then ACK during the task: no `outside` record. An outside edit found by a read (`projectConfig.get`) during the task: `outside`.
- [I] Every chat of the project with an open task gets the record, a chat not loaded included (its `tasks.jsonl` gains it while unloaded); a chat with no open task gets none.
- [I] Backstop (Z8, O3-A20): the daemon stopped, the file edited outside, the daemon started, then ACK: FG gets `outside: true`. Again with a test hook that drops O1 I3 events for the project (a missed event): no `configEdited` record exists, and at the guard's call O3's direct compare still gives FG `outside: true`; a hold that was there at the task's start still doesn't flag.
- [IS] A start record with no `configHash` (opened before V2.3): the first read in the task is the baseline, stored once as `configBaseline { taskId, at, configHash, configState }`; a later outside edit flags, the baseline itself doesn't. A second `configBaseline`, or one for a task whose start record has a hash, changes nothing.
- [I] `agentWrite`: an agent `sh("echo x >> <config path>")` and a `write_file` to the state file, each allowed at the always-ask prompt: `configEdited { edit: "agentWrite" }` is stored before the action runs (SEAM-HOLD before the shell launch: the record exists). Denied: no record.
- Runs: [I] + [IS].

**T-O3-84 A check that writes svapna's config**
- Verifies: W3 backstop, C7, B4, N1.
- [I] git, GB. `CFG(test=[a check appending a line to the project's `*.config.toml`])` in CK: the check runs unprompted (C7); at the guard's call, in the same run, the backstop finds the hash changed and FG gets `outside: true`; with FG real the result is `raisesFloor: true` (`outside` raises the floor, O4 E3, G6), recorded in the mirror's `surface`, and FF's inputs carry it, so this task closes at `approve` at least once O6 lands; the next `finish_task` meets `changedOutside` and holds (T-O3-08). (SQ9, ruled test-only: the earlier "reward only" was a misreading.)
- Runs: [I].

**T-O3-85 Test files at the start**
- Verifies: W4, O4 G8, Z18.
- [I] git, GB, FG real. A gate pass: `testFilesAtStart` is O4's answer over S's `ls-tree -r --name-only` (SEAM-GIT shows that call against S, not the work tree). FG absent: `null`. A Mark done close: O6 fills both `testFilesAtStart` and `surface` (O6 I5, D2; it was `null` until O6).
- Runs: [I].

---

## Records (D)

**T-O3-86 Gate events in `messages.jsonl`**
- Verifies: D1, D2, D3, D4, P1.4 M5, M6.
- [I] git, GB. Over a passed run, a failed run with a card and an answered card: each of `gateStarted`, `gateProgress`, `gateFinished`, `gateCard`, `gateCardAnswered` is one stored record with its own `seq`, sent to subscribers as `chat.event` after it's stored; `gateStarted`'s stored-only fields are absent from `chat.get` and from every client message; `gateFinished.layers` lists only the layers that started; `failed` is present exactly for `failed`.
- [I] Check output appears only in `log.jsonl` (no gate event and no `tasks.jsonl` record holds a byte of `FAIL-OUT`, except the `finish_task` result that the agent gets).
- Runs: [I].

**T-O3-87 The `finished` record's `gate`**
- Verifies: D5, D6, D7, Z13, Z17.
- [I] git, GB. After T-O3-42's loop: the mirror's `gate` is `{ ran: true, runs: [2 entries], failedRuns: 1, allowance: 2, changedByChecks, surface, testFilesAtStart, cardAnswers: [] }`; `runs` entries `{ run, result, startedAt, layers, failed? }`; a cut-off run is listed too (T-O3-55 then a pass).
- [I] `ran` is false when `runs` holds only `stopped`, `cutOff` or `cancelled` runs.
- [S] No `outcome`, `label`, `reward` or `accepted` key in the mirror's schema (S6, S9).
- [IS] A home whose `finished` record has `gate: { ran: false }` only: reads as a task with no gate run.
- Runs: [I] + [S] + [IS].

---

## Protocol (P)

**T-O3-88 `checks` and `TaskGate` on every close path (Z13, Z18)**
- Verifies: P1, P2, O3-Q9, Z13, Z18.
- [U] `task_gate` over run lists, giving `(checks, gate)`:

  | Runs of the task, close | `checks` | `TaskGate` |
  | --- | --- | --- |
  | none (B3 no change, B5 empty) | `noneRan` | absent |
  | `passed` closing | `ran` | `runs 1, failedRuns 0, last passed` |
  | `failed`, `passed` closing | `ran` | `runs 2, failedRuns 1, last passed` |
  | `failed`, then Mark done | `ran` | `runs 1, failedRuns 1, last failed`, `changedByChecks []` |
  | `passed` not closing (T7), then Mark done | `noneRan` | absent |
  | `failed`, `passed` not closing, Mark done | `ran` | `last failed`, the failed run's `layers` |
  | `stopped`, `cutOff`, `cancelled` only, Mark done | `noneRan` | absent |
  | `failed`, `stopped`, Mark done | `ran` | `runs 1, last failed` |
  | B5 after a failed run | `ran` | `last failed` |
  | PR4's close in Auto before PR3 | `noneRan` | absent |

- [U] `stopped` never appears in a `TaskGate`'s `layers`; it appears in `gateFinished.layers` and the mirror's `runs`.
- [U] Golden JSON for `taskFinished` with `checks: "ran"` and `gate` (O3-A21).
- Runs: [U].

**T-O3-89 New wire shapes**
- Verifies: P2, P3, P4, P5, P6, SCH.
- [U] Round-trip and golden JSON: `GateLayer` with each `state` and `reason: denied`; `GateCheck` with each `result`, `exitCode` absent for `timedOut`, `couldNotStart`, `stopped`; `gateProgress` for a test check and for `completion`; `gateCard` with and without `plan`; `gateCardAnswered` with each answer; `gate.answer` params and results; `permissionAsked.gateCheck`; `HarnessNoteKind` `gateRetry` and `planRequest`. Unknown fields fail SCH.
- Runs: [U].

**T-O3-90 `waiting` after a card or a held config**
- Verifies: P7, P1.4 T2.
- [I] git, GB. After T-O3-28's card and T-O3-08's held result, `taskState.state` is `waiting` and a reconnecting client's `chat.list` shows the task open and the chat `idle`; P1.5's repair treats both as `waiting` (T-O3-60).
- Runs: [I].

**T-O3-91 Bookkeeping**
- Verifies: P8, PR3, Z22, O3-A21.
- [S] `gate.answer` is on `app/src-tauri/src/relay.rs`'s allow-list; the relay refuses a method not on it.
- [S] The generated TypeScript is fresh (the ts-rs check); every new type is exported.
- [S] `PROTOCOL_VERSION` stays 10 in every O3 PR: V2.3 raises it once for the whole stack, and O1 did that.
- [I] `gate.answer` for a card that isn't pending answers `unknownCard` (T-O3-35).
- [R] The PR lists every new wire name and on-disk field (P2.4 PR1).
- Runs: [S] + [I] + [R].

---

## PR split and order (PR)

**T-O3-92 The stack and the order**
- Verifies: PR1, PR2, PR3, PR4, PR5, Z1, N13, U8.
- [R] PR1 and PR2 merge together as one stack (the gate is never on main without E's allowance, Z1). PR3 merges after O8's bump-and-copy PR or with it. O0-P's texts are on main with or before PR1, and PR1 to PR3's tests import them (TXT- constants).
- [S] On the PR1 and PR2 stack, a build with SEAM-PR `pre-PR3` runs T-O3-82; once PR3 lands, T-O3-82 is replaced by T-O3-63 to 75.
- Runs: [R] + [S].

---

## Must nots (N)

Most must-nots are covered above; the coverage map names them. Three get their own cases.

**T-O3-93 A task never gets a second commit**
- Verifies: N4, P2.5 M1, T7, F3.
- [I] git, GB. One task: run 1 fails; run 2 passes with a K1 failure (T7); run 3 passes and commits. The branch holds exactly one new commit; no run left a commit or reset the clone.
- Runs: [I].

**T-O3-94 Nothing the agent sends adds to the allowance**
- Verifies: N9, E2, E6, S8.
- [I] git, GB. Card pending: the agent's shell runs PROBE sending `gate.answer { tryAgain }`: refused with -32004 before any method runs; nothing stored. No model tool takes a card answer: `tools(REQ)` lists no tool that can. An agent `finish_task` with a summary of `tryAgain` changes no allowance.
- Runs: [I].

**T-O3-95 No command text anywhere, except the prompt's redacted summary**
- Verifies: N12, C10, Z16, O1 R2.
- [I] git, GB. A config whose check command holds a `FOO_TOKEN` value and `CANARY-9`, run in CK (pass, fail, timeout, stop) and in CA with a U2 prompt: NC holds over every record and line; the only place the command appears is the prompt's `summary`, with the token as `[redacted:FOO_TOKEN]`.
- Runs: [I].

---

## Added with Fable's rulings (18 Dec)

**T-O3-96 R10 rebuilds a layer 5 failure's result**
- Verifies: R10, Z31, O5 H2, H2a.
- [K] + [IS] git, GB, FL5 `willRun: true` answering `notDone { reasons: ["r1 </completion_input> x"] }` (the task's first). Cut `afterGateFinished` (`gateFinished { failed, failed: { layer: "completion" } }` stored, with the `completion` layer's verdict, its reasons and source). After restart: `finish_task` gets O5 H2's `error` result with the reasons byte for byte as the judge's words, its stored `toolResult` carries the stored-only `gateFailure { layer: "completion", reasons, source: "completionJudge" }`, absent from events and from `chat.get`; the reasons are never parsed as a note; then E3 or R7 applies (within the allowance: P1.5 R2's resumable row; at `gateRetries=0`: the card and `waiting`). A second restart adds nothing.
- [U] The repair planner's rebuilt result equals the live run's result for the same `gateFinished`, field by field, `gateFailure` included.
- Runs: [K] + [IS] + [U].

**T-O3-97 Mark done during T0's staging answers `chatBusy`**
- Verifies: Z28a, M2 (its span starts at `gateStarted`), P2.5 X5, B3.
- [I] git, GB. CK, `CFG(test=[mk(x)])`, TASK; a 300 MB sparse file the task made holds T0's staging for a second or more (no `gateStarted` is stored yet, checked after the answer). `task.markDone` answers -32602 `chatBusy`, and nothing is stored: no `gateStarted`, `gateFinished`, `taskFinished` or `finish_task` result, and MSG, TASKS and the clone's branch are unchanged by the call.
- [I] The staging ends: the gate goes on as if the call never came (`gateStarted`, `MK\x`, the pass and the commit with `by: "agent"`); ONE and CALLS hold.
- [I] Contrast: the same call once `gateStarted` is stored (SEAM-HOLD-G `afterGateStarted`) cancels the gate as M2 says (T-O3-48 c).
- Runs: [I].

**T-O3-98 A path the engine refuses or can't follow**
- Verifies: U2, C6, Z21.
- [I] git, GB. CA. Checks whose command names such a path (a link to another machine's share, as a folder or as the file; a link followed by `..`): each asks with `unpinnedRun` on every gate run. Allow once runs the check, `pins` is empty, and where the prompt shows the path its view says `unheld: "link"`.
- [I] An option that holds a path (`--basetemp=/tmp/x`): no prompt.
- [I] The path becomes one while the prompt waits, or stops being one; A answers Allow once: `couldNotStart` with `targetChanged`, and nothing is denied, pinned or lifted.
- Runs: [I].

**T-O3-99 The engine fails on a check's command**
- Verifies: U2, U3, U4, C6.
- [I] git, GB. CA, the engine fails on the check's command: the prompt has `stop: { kind: "structural" }`, no reasons and no `scripts`. Allow once runs the check and pins nothing, and the next gate run asks again. When the engine answers again at the answer, the check is `couldNotStart` with `targetChanged`.
- [I] CK, the same failure: no prompt while the task holds no denial or block. After the user denies another command in the task, the check asks, and a deny leaves its layer out (U4).
- Runs: [I].

---

## Count

99 cases, T-O3-01 to T-O3-99, of which 82 is retired. [U]: 01, 13, 17, 23, 25, 27, 29, 79, 88, 89, 96 (some with other parts). [P]: 23, 27, 58. [I] or [IS]: 03 to 36, 38, 39, 41 to 54, 56, 58, 60 to 78, 80, 81, 83 to 87, 90, 91, 93 to 99. [L]: 12, 37, 53. [L-OD]: 16, 37, 40. [K]: 50, 55 to 57, 59 to 62, 96. [S]: 01, 02, 79, 87, 91, 92. [R] parts: 02, 22, 29, 82, 91, 92.

## Coverage map (spec clause to cases)

L1: 02. L2: 02, 06, 38. L3: 31, 35, 47, 83. L4: 02, 08. L5: 02. B1: 03. B2: 04. B3: 05, 06, 07, 40. B4: 08, 60, 84. B5: 09, 76. B6: 10. C1: 11, 72. C2: 12, 13. C3: 14. C4: 15. C5: 16. C6: 13, 14, 15, 16, 17, 66, 98, 99. C7: 18, 84, NOPERM. C8: 03, 19, 65. C9: 20, 73, 82. C10: 21, 95, NC. F1: 22. F2: 23. F3: 24, 93. F4: 25. F5: 26, 27. F6: 26. E1: 27, 39, 77. E2: 10, 27, 94. E3: 27, 42, 77. E4: 28. E5: 29, 30, 60. E6: 31, 62, 94. E7: 32, 61. E8: 33. E9: 34, 52. T1: 36, 37, 39, 40, 44. T2: 38. T3: 36. T4: 44, 76. T5: 41. T6: 41, 42. T7: 43, 54, 93. T8: 45. M1: 32, 46. M2: 47, 48, 49, 50, 97. M3: 51. M4: 52. R1: 47, 48, 53, 54. R2: 55, 56. R3: 56. R4: 57. R5: 58. R6: 55, 59. R7: 08, 60. R8: 61. R9: 31, 62. R10: 50, 56, 96. U1: 63, 70, 74. U2: 63 to 68, 98, 99. U3: 69, 70, 71, 99. U4: 72, 99. U5: 73, 74. U6: 75. U7: 63, 69, 75. U8: 82, 92. H1: 09, 44, 76. H2: 77. H3: 45, 72, 78. H4: 79. W1: 38, 72, 80. W2: 81. W3: 58, 83, 84. W4: 85. W5: 02. D1: 86. D2: 10, 86. D3: 11, 39, 86, ONE. D4: 86. D5: 42, 87. D6: 87. D7: 87. P1: 05, 09, 42, 88. P2: 42, 43, 88, 89. P3: 19, 89. P4: 28, 35, 89. P5: 63, 89. P6: 31, 89. P7: 08, 28, 90. P8: 91, SCH. PR1 to PR5: 92; PR3 and PR4 also 82, 91.

Must nots: N1: 08, 84. N2: 18, 63, 75. N3: 63, 68. N4: 24, 93. N5: 27, 47, 53, 55. N6: 37, 38. N7: 23. N8: 46. N9: 31, 94. N10: 29, 30. N11: 55, 59. N12: 95, NC. N13: 82, 92.

Acceptance checks: O3-A1: 05. O3-A2: 04. O3-A3: 08. O3-A4: 09. O3-A5: 11. O3-A6: 18. O3-A7: 22, 23. O3-A8: 16. O3-A9: 14, 15. O3-A10: 42. O3-A11: 36, 37, 38. O3-A12: 27, 28, 31, 32, 33, 34. O3-A13: 29, 30. O3-A14: 53, 54. O3-A15: 55, 56, 58, 60, 61, 62. O3-A16: 47, 49, 50, 51. O3-A17: 63, 64, 65, 66, 72. O3-A18: 69, 70, 71, 73, 74. O3-A19: 82. O3-A20: 43, 80, 83. O3-A21: 88, 89, 91, NC.

Decisions and rulings: O3-Q1: 27. O3-Q2: 70. O3-Q3: 72. O3-Q4: 08. O3-Q5: 09. O3-Q6: 13 to 15, 17. O3-Q7: 18. O3-Q8: 21, 86, NC. O3-Q9: 88. O3-Q10: 31, 33, 34. O3-Q11: 29. O3-Q12: not testable as a behaviour (no notification exists; A4's notification tests stay as they are). Z1: 30, 92. Z2: 83. Z3: 37, 38. Z4: 06, 40. Z5: 54. Z6: 64. Z7: 14. Z8: 83. Z9: 83. Z10: 83. Z11: 31, 56, 60, 62. Z12: 10, 58. Z13: 43, 87, 88. Z14: 78. Z15: 11, 72, 76, 80. Z16: 95. Z17: 32, 61, 87. Z18: 05, 09, 85, 88. Z19: 29, 30, 60. Z20: 19, 21, 25, 72. Z21: 65, 66, 69. Z22: 07, 39, 82, 91. O3-P1 (Paril, 18 Dec, (a)): 83. AGY-O3-P1 (Paril, 18 Dec, (b)): 74. Z23: 21. Z24: 54. Z25: 23. Z26: 26, 31. Z27: 34. Z28: 48. Z28a: 97. Z29: 56, 60. Z30: 19. Z31: 56, 96. Z32: 35.

K1 report scenarios: the four writer forms plus `delay` and `all`: 37; "tree lists every file written before it": 37, 36; "no writer alive at return", `leftoversStopped`: 12 d, 37; the WMI probe: named as out of scope in 37, with what S23 promises tested in 38; warm and cold tree timings: 40; the kept index: 06, 40; the pid-reuse slip: 01.

**Coverage gaps (not automatable here, or not covered by design):**

- Writers outside every job (WMI, Task Scheduler, services, COM brokers) can write after T1; no case claims otherwise (Z3). T-O3-38 tests that such writes never reach this task's commit.
- K1's C: (NTFS) rows run only on demand ([L-OD] with `O3_LAB_C`); CI runs the Dev Drive rows.
- The live `countTokens` check (Z19) is a hand check before PR2, not a test.
- O3-Q12 (no notification for a card) has nothing to observe beyond A4's existing notification tests.
- O0-P's wording is pinned by importing its constants; whether the words are right is Paril's review (P2.4 SP1), not a test.
- The real elevated daemon: only SEAM-ELEV (as A3's tests).

## Spec questions (ruled by Fable, 18 Dec)

- **SQ1** (C10, `couldNotStart`'s log line): SETTLED, Z23: every check in `GateLayer.checks` logs one line; `couldNotStart` with `exitCode` null, `durationMs` 0, empty `output`. T-O3-21.
- **SQ2** (R1, cleanup after a normal end): SETTLED, Z24: the cleanup also runs once before T1 is staged. T-O3-54.
- **SQ3** (R1, locks outside the list): TEST-ONLY: K2's closed list; others are left, and the commit doesn't take them. T-O3-54.
- **SQ4** (C2, C6, X4 unreachable): TEST-ONLY: a mapping only. T-O3-13.
- **SQ5** (F2, empty output): SETTLED, Z25: empty after O2's cleanup and redaction. T-O3-23.
- **SQ6** (F6, E6, K2 and retries): first half TEST-ONLY (K2 counts in a row; an `ok` result resets it; T-O3-26 stands); second half SETTLED, Z26: a retry's run appends `continued` and restarts K2's count. T-O3-26, 31.
- **SQ7** (E9, record order): SETTLED, Z27: `keepWorking` is stored before the message's own record. T-O3-34.
- **SQ8** (M2, Mark done mid-staging): SETTLED, Z28: the staging is finished or abandoned, its tree unused, K1 stages afresh. T-O3-48.
- **SQ9** (W3, C7, a check writing the config): TEST-ONLY, misread: `outside` raises the floor (O4 E3, G6); the backstop runs at the same run's guard call. T-O3-84 corrected.
- **SQ10** (R7, no `planRequest` stored): SETTLED, Z29: card with `plan: "unavailable"`, no model call. T-O3-56, 60.
- **SQ11** (C8, progress for a prompted check): SETTLED, Z30: exactly one `gateProgress` per check, none after the answer. T-O3-19.
- **SQ12** (PR4, C9, a switch to Auto before PR3): TEST-ONLY: the same result and `userStopped` as R1; only between PR2 and PR3. T-O3-82.
- Also applied from other packages' rulings: Z31 (O5 SQ1, R10 rebuilds a `completion` failure's result; T-O3-96) and Z32 (O6 Q9, `gate.answer`'s error order; T-O3-35).
- **NQ1** (M2, Mark done during T0's staging): SETTLED, Z28a: T0's staging is outside M2's span, which starts at `gateStarted`; `task.markDone` answers `chatBusy` (P2.5 X5) and nothing is stored. M2 step 1 names only T1. T-O3-97, T-O3-48 e.
