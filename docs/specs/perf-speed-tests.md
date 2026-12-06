# Perf speed PR 0 and PR 1: test cases (written from the spec, before any code)

Test agent, 6 Dec. Source: `E:\svapna-scratch\perf-spec\perf-speed.md` (Z0.1 to Z0.6, Z1.1 to Z1.5; Z1.6 is out of scope). Harnesses read from `origin/main` fae95ec; no `crates/*/src` file was read. Ids T-PERF-01 to T-PERF-21. Open questions for the coder are at the end; each case tests the default written there.

## Conventions

- **Tags:** [U] unit test inside the crate, [I] integration test (target file named), [S] static check, [OD] on demand (`--ignored`).
- **LOG** = an own-binary daemon test target that installs the real log with `svapna_daemon_lib::log::init(<home>\logs\daemon.log)`, as `p1_4_log.rs` does. New target: `crates/daemon/tests/perf_log.rs`. It drives `svapna_agent::workspace` (P2.2 `Lab`, P2.8 `W` via `#[path]`), `svapna_store::ProjectResolver` (P1.2 `Recorder`) and the provider (P1.3 `H`, `Timed`) in one process.
- **LINES(msg)** = the log's JSON lines whose `fields.message` is `msg`. **KEYS(line)** = the keys of `fields` minus `message`; it must equal the set named, no more, no fewer.
- **SPY** = P2.2's spy git (`lab.spy`, `env_with_git`); **SPYN(op)** = spy log lines added during one operation.
- **Timing:** bounds are medians of N runs with a generous per-run ceiling; raw times are printed.
- **GOLD** = a fixture recorded once on fae95ec by the same test with `SVAPNA_PERF_RECORD=1`, committed under `crates/<crate>/tests/fixtures/perf/`, then compared byte for byte.

## PR 0: diagnostics

**T-PERF-01 `prepare` writes one `workspace timing` line per call**
- Covers: Z0.1, Z0.2. [I] `perf_log.rs`.
- Setup: `Lab` with R1, SPY.
- Rows: a. R1 → `ready`. b. a folder that is not a repo → `readOnly`. c. SPY hook `{sub: clone, real: false, exit: 1}` → `failed`. d. SPY `hang: rev-parse`, `CancelToken` cancelled once `grandchild.pid` exists → `cancelled`.
- Expected: exactly one new LINES("workspace timing") per call; KEYS = {chat, op, duration_ms, git_calls, outcome}; `chat` = the chat id, `op` = `prepare`, `outcome` as the row; `duration_ms` is an integer ≤ the wall time the test measured around the call (+1) and, in row d, ≥ the time until cancel; `git_calls` = SPYN.

**T-PERF-02 `commit_task` and `bring_back` lines**
- Covers: Z0.2. [I] `perf_log.rs`.
- Setup: P2.8 `W` world, SPY.
- Rows: a. T1 changes one file, closes done: one `commit_task` line `ok`, then one `bring_back` line `ok`. b. a G4 row (task commit deleted from the clone, P2.2 `c_git` plant): `commit_task` `error`. c. a held bring-back (checkout file edited by the user): `bring_back` `ok` (pending Q3). d. `discard_task`: no `workspace timing` line.
- Expected: KEYS as 01; `git_calls` = SPYN for each operation; `duration_ms` ≤ wall time.

**T-PERF-03 `git_calls` counts what the spy cannot see**
- Covers: Z0.2. [I] `perf_log.rs`.
- Rows: a. git set to a missing exe: `prepare` `readOnly`, `git_calls` = number of start attempts (≥ 1, pending Q4), SPY untouched. b. SPY `version: "<fail>"`: the `--version` call is counted. c. SPY `hang: rev-parse` (10 s timeout): counted; `duration_ms` ≥ 10,000. d. row d of 01: the cancelled call is counted.
- Expected: `git_calls` = SPYN + failed starts in every row.

**T-PERF-04 `project probe timing`**
- Covers: Z0.1, Z0.3. [I] `perf_log.rs`.
- Setup: P1.2 `Home`, `Recorder`, `ProjectResolver`.
- Rows: a normal repo → `repo`; bare → `bare`; plain folder → `notRepo`; Recorder `refuse` → `refused`; Recorder `sleep` with `with_git_timeout(3 s)` → `refused`; git `None` → `missing`, `git_calls` 0.
- Expected: one line per probe; KEYS = {duration_ms, git_calls, result}; `git_calls` = the Recorder's `ARGS` lines for that probe; the timeout row's `duration_ms` ≥ 3,000.

**T-PERF-05 No new line holds a path or text**
- Covers: Z0.1, Z0.4. [I] `perf_log.rs`.
- Setup: temp root, repo folder, file names, commit summary, prompt and model reply each holding a distinct sentinel (`PERFPATH-`, `PERFFILE-`, `PERFSUM-`, `PERFPROMPT-`, `PERFREPLY-`); a run-time canary key.
- Steps: 01 a, 02 a, 04 (all rows), 06 a.
- Expected: in the four new messages, no value holds a sentinel, the temp root (long or 8.3 form, `\` or `/`), `:\`, any P1.3 key encoding, or a git argument; every value is an integer, null, the chat id, the model name, or one of the listed enum words.

**T-PERF-06 `model call timing` fields and times**
- Covers: Z0.4. [I] `crates/provider/tests/perf_timing.rs` (own binary, a JSON tracing layer equal to log.rs's; or `perf_log.rs` through `daemon_lib::provider`).
- Setup: `H` with a transport wrapper on tokio's paused clock that waits 300 ms before the response and 200 ms before the first body chunk, 100 ms between chunks; fixture `synthetic-text-answer`.
- Expected: one line when the stream ends; KEYS = {model, attempts, headers_ms, ttfb_ms, total_ms, candidates_tokens, thoughts_tokens}; no `chat`, no connect field; `model` = the request's; `attempts` 1; `headers_ms` 300; `ttfb_ms` 500; `total_ms` = 500 + 100 × (chunks − 1); tokens = the last `usageMetadata`'s `candidatesTokenCount` and `thoughtsTokenCount`.

**T-PERF-07 Retries, usage and first-byte edges**
- Covers: Z0.4, P1.3 I7. [I] same target as 06.
- Rows: a. 429 (0 s retry) then success: `attempts` 2; `headers_ms`, `ttfb_ms` of the second attempt only; `total_ms` from the first send. b. `usageMetadata` without `thoughtsTokenCount`: `thoughts_tokens` 0. c. no `usageMetadata` (`synthetic-stream-cut` before any): both tokens null. d. empty body chunks before data: `ttfb_ms` counts the first non-empty one. e. 200 headers, then the stream fails with no body chunk: `ttfb_ms` null.

**T-PERF-08 One line per logical call, at its end**
- Covers: Z0.4, P1.3 I8, P1.5 S2. [I] same target as 06.
- Rows: a. final chunk. b. `synthetic-in-stream-error`. c. the caller drops the stream after the first chunk: the line appears once, at the drop. d. no key stored (no request sent): no line. e. abort during a back-off after one sent request: one line, `attempts` 1. f. three calls: three lines.
- Also, end to end: a P1.4 `D` session's `model call timing` lines match its meter rows one to one (`attempts` equal), counting only rows with attempts ≥ 1.

**T-PERF-09 Everything else unchanged**
- Covers: Z0.5. [I] `crates/daemon/tests/perf_log.rs` plus GOLD.
- Setup: a scripted P1.4 session (text answer, tool call, 429 retry, dropped stream) and a P2.5 close by Done, fixed ids where the harness allows.
- Expected: equal to GOLD after normalizing timestamps, durations and generated ids: meter rows (`usage.jsonl`), `modelCall` records in `log.jsonl`, every wire message the client got, and the existing `model call` line's KEYS; `Usage` values per call. The P1.1, P1.2, P1.3, P1.4 suites pass unchanged.

**T-PERF-10 Perf probes run and assert nothing**
- Covers: Z0.6. [OD] + [S], probes in `crates/agent/tests/perf_probe.rs` (and winsys for c).
- Steps: `cargo test --release -p svapna-agent --test perf_probe -- --ignored --nocapture`; same for winsys.
- Expected: exit 0; output names (a) `prepare` and close medians over ≥ 5 runs on the 2-file and 5,000-file repos, (b) git calls per operation from SPY, (c) median and p90 of 50 `git --version` spawns, job and plain. Static: every probe is `#[ignore]` and holds no `assert`; a plain `cargo test` runs none of them; the fixtures are made at test time and deleted.

## PR 1: spawn path

**T-PERF-11 In the job from the first instruction**
- Covers: Z1.1, P2.3 J1, X10. [I] `crates/winsys/tests/perf_spawn.rs`.
- Setup: the P2.3 launch spy (`p2_3_spy`) started through `spawn_in_job`, with a step that starts a grandchild at once.
- Expected: the spy and the grandchild each report being in the job (`IsProcessInJob`) from their first report; both die when the job closes; the spy inherits only its standard handles (as T-P2.3-29). Repeat 20 times.

**T-PERF-12 A failed assign or resume leaves no process**
- Covers: Z1.1. [I] `perf_spawn.rs`.
- Rows: a. assign fails: a job already at `JOB_OBJECT_LIMIT_ACTIVE_PROCESS` = 1 (or the coder's fault seam, Q2). b. resume fails: fault seam (Q2).
- Expected: an error is returned; the spy wrote no report (it never ran); no process with the spy's image runs 1 s later; the job's accounting shows no live process. 20 repeats leave no handle growth (heavy, [OD]).

**T-PERF-13 Returns as soon as the process exits**
- Covers: Z1.2. [U] in winsys (the helper), `crates/agent/src/workspace/git.rs`, `crates/store/src/git.rs`, `crates/agent/src/shell/find.rs`.
- Setup: SPY with `version` set, so `--version` prints and exits without real git; a spy step that exits after 200 ms.
- Steps: 30 calls through each caller and 30 plain `Command::output` spawns of the same exe.
- Expected: median(caller) − median(plain) < 25 ms (half a slice); for the 200 ms child, median(return − 200 ms) < 25 ms. A fixed 50 ms wait fails both.

**T-PERF-14 Timeout kills the tree in all three callers**
- Covers: Z1.2, P2.2 G1, P1.2 S27, S33. [I] `crates/agent/tests/p2_2/` (new `j_perf.rs`), `crates/store/tests/p1_2/git_seams.rs`, `crates/agent/tests/p2_3/` (new `i_perf.rs`).
- Rows: a. workspace: SPY `hang: rev-parse`: `gitRefused`, took 10 to 12 s. b. store: SPY `hang: rev-parse` as the resolver's git, `with_git_timeout(3 s)`: `Refused { timeout: true }`, 3 to 5 s. c. exec path: SPY `hang: ""` (the `--exec-path` call has no subcommand) through the Q1 seam: no exec path, the shell as with none, 10 to 12 s.
- Expected: in every row `grandchild.pid`'s process is gone within 3 s.

**T-PERF-15 Cancel returns within one slice plus the kill**
- Covers: Z1.2. [I] `crates/agent/tests/p2_2/j_perf.rs`.
- Rows: a. `prepare` with SPY `hang: rev-parse`; cancel when `grandchild.pid` appears; measure cancel → return. b. token cancelled before the call.
- Expected: `Prepared::Cancelled`; row a, 5 runs: each ≤ 1 s, median ≤ 250 ms; the grandchild is gone within 3 s; row b: no git process left. Record state as main's for a cancelled `prepare`.

**T-PERF-16 Output, exit codes and races unchanged**
- Covers: Z1.2. [I] `j_perf.rs`.
- Rows: a. `prepare` on a 5,000-file repo with 100-character names (more than 1 MB through git's pipes): `ready`, clone files equal the checkout's. b. a SPY hook forcing exit 1 with stderr: the same refusal as main. c. a git call that exits while a child it started holds its stdout: the same outcome as main within the call's timeout, the child gone (Q5).

**T-PERF-17 `--exec-path` only without an accepted registry install**
- Covers: Z1.3, P2.3 B1. [I] `crates/agent/tests/p2_3/a_find.rs` (new test).
- Setup: T-P2.3-01's rows and fake installs, with the exec path coming from SPY through the Q1 seam.
- Expected: every row gives T-P2.3-01's shell; SPY logs no `--exec-path` call when the machine or user value is accepted, and exactly one otherwise (no values, empty install, `Git`, `""`, a file, an install with only one of the two exes). T-P2.3-01 to 11 pass unchanged.

**T-PERF-18 Live detection at start and on ready**
- Covers: Z1.3, B3. [I] `crates/daemon/tests/p2_4/` or `perf_log.rs`.
- Setup: the machine's registry holds an accepted Git for Windows (else skip with a printed reason); a child copy of the test binary started in a fresh job by the test.
- Steps: daemon start, then a chat's workspace becoming ready.
- Expected: the job's accounting (`TotalProcesses`) shows no process started by detection itself (workspace git calls are SPY-counted and subtracted); with the Q1 seam's registry values removed, one `--exec-path` per detection; a Git for Windows made visible after start is found on ready (B3).

**T-PERF-19 Redaction byte-identical to main**
- Covers: Z1.4, P2.3 O4, A5. [I] `crates/agent/tests/p2_3/f_output.rs` + GOLD.
- Setup: corpus from T-P2.3-65, 66, 68 and 69 (held keys `HK`, `HK2`, `GH`, env secrets): one write, across writes, one byte per write, escapes and CR inside a value, values at cut points, overlapping and touching values, a tie on length, an empty redaction list, 1,000 values over 5 MB ([OD]).
- Expected: model text, log text and display line equal GOLD byte for byte; T-P2.3-65 to 69 pass unchanged.

**T-PERF-20 A command with no leftovers ends normally**
- Covers: Z1.5, X11, A9. [I] `crates/agent/tests/p2_3/d_jobs.rs`.
- Rows: a. Git Bash `echo hi`, `exit 3`; PowerShell `Write-Output hi`. b. `sleep 1000 &`.
- Expected: a: outcome as the exit code, no leftovers note, `leftoversStopped` false, median of 10 returns within 2 s. b: leftovers stopped, the sleeper gone when `run` returns (unchanged).

**T-PERF-21 Earlier suites and decided lines unchanged**
- Covers: PR 0 and PR 1 "Keeps". [S] + CI.
- Expected: P2.2, P2.3, P2.8, P1.2 `git_seams`, X10 (T-P2.3-29) suites pass with no test file edited; on the PR 1 branch 01 to 04 still pass and the small close's `git_calls` equals PR 0's; `crates/winsys/src/launch.rs` is unchanged from fae95ec; `SETTLE` is still 100 ms; the X10 lock in `spawn.rs` is untouched.

## Questions (each case tests the default)

- **Q1** A seam for the git that runs `--exec-path` (and for the registry values), so a test can supply SPY. Default: `ShellLocatorInputs` gains the git path or a lazy exec-path source; `from_system` fills it.
- **Q2** A fault seam for assign and resume failures in `spawn_in_job`. Default: a test-only hook; if the caller passes the job, row 12 a uses the process-limit job.
- **Q3** `bring_back` held or nothing to bring: `ok` or `error`? Default `ok`; `error` only when the operation returns an error.
- **Q4** A missing git exe: is the failed start one `git_calls`? Default: yes, one per attempt.
- **Q5** 16 c: main's outcome is recorded as GOLD first; the PR must match it.
