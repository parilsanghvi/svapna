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
- Expected: exactly one new LINES("workspace timing") per call; KEYS = {chat, op, duration_ms, git_calls, slowest_git, slowest_git_ms, outcome} (the two `slowest` fields since 27 Dec, both null exactly when `git_calls` is 0, T-PERF-136 to 140); `chat` = the chat id, `op` = `prepare`, `outcome` as the row; `duration_ms` is an integer ≤ the wall time the test measured around the call (+1) and, in row d, ≥ the time until cancel; `git_calls` = SPYN.

**T-PERF-02 `commit_task` and `bring_back` lines**
- Covers: Z0.2. [I] `perf_log.rs`.
- Setup: P2.8 `W` world, SPY.
- Rows: a. T1 changes one file, closes done: one `commit_task` line `ok`, then one `bring_back` line `ok`. b. a G4 row (task commit deleted from the clone, P2.2 `c_git` plant): `commit_task` `error`. c. a held bring-back (checkout file edited by the user): `bring_back` `ok` (pending Q3). d. `discard_task`: no `workspace timing` line.
- Expected: KEYS as 01; `git_calls` = SPYN for each operation; `duration_ms` ≤ wall time.

**T-PERF-03 `git_calls` counts what the spy cannot see**
- Covers: Z0.2. [I] `perf_log.rs`.
- Rows: a. git set to a missing exe: `prepare` `readOnly`, `git_calls` = number of start attempts (≥ 1, pending Q4), SPY untouched. b. SPY `version: "<fail>"`: the `--version` call is counted. c. SPY `hang: rev-parse` (10 s timeout): counted; `duration_ms` ≥ 10,000. d. row d of 01: the cancelled call is counted.
- Expected: `git_calls` = SPYN + failed starts in every row. `slowest_git` is `--version` in a and b, and `rev-parse` in c (d is T-PERF-137 c).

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
- Replaced on 24 Dec 2026 ([issue 280](i280-process-starts-tests.md)): a process is created inside its jobs, so there is no assign or resume step. Row a is now PS-T7 (a full job refuses the start); row b is gone.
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

**T-PERF-19 Redaction byte-identical to main** (dropped: Paril dropped Z1.4)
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

## PR 2: fewer git calls per close

Written from Z2.1 to Z2.9 and Paril's call 2 (about 38 to 40 calls per close), before any PR 2 code was read.

**SAME(row)** = a digest of one scenario: every workspace record field but times and ids; for each task the commit's tree id, parent count, trailers, patch id, changed list, flags and identity fallbacks; every `bringBack*` record and the outcome; FORM-checked bytes of every checkout path the close touched; SNAPGIT of the checkout. Commit ids and times are left out (they hold the clock). The digest is recorded with `SVAPNA_PERF_RECORD=1` on the stack base (the PR 1 branch), committed under `crates/agent/tests/fixtures/perf/`, and compared byte for byte on PR 2. New target: `crates/agent/tests/perf_same/` (P2.2 `Lab`, P2.8 `W`, SPY).

**T-PERF-22 One config read gives every consumer what it had**
- Covers: Z2.2, Z2.3, P2.2 G2, K3, P2.8 G1 to G7. [I] `perf_same`.
- Rows, each a prepare, a task changing one file closed by Done, then a bring-back: a. identity from repo config; b. from global only; c. none (each fallback); d. `core.autocrlf` true, input, false; e. `core.eol` crlf with `* text=auto`; f. a `filter.up` clean and smudge driver on `*.up`; g. LFS attributes (`filter=lfs`, no lfs installed); h. `core.hooksPath` inside the repo, and outside; i. global `core.attributesFile` and `core.excludesFile` with the daemon given no global excludes, then given one; j. `~/attrs` as the attributes value and `~bob` as `user.name`; k. keys that match the union but not their consumer (`diff.x.textconv` for the filter check, `core.autocrlfx`, `xfilter.y.clean`, `remote.o.partialclonefilter` with no `extensions.partialClone`); l. `core.hooksPath` set in global and repo config (the last wins); m. a sha256 repo.
- Expected: SAME equals the recorded digest in every row; the commit in row j is authored `~bob` (no `--path` expansion of names); row l uses the repo value.

**T-PERF-23 The union config read failing or finding nothing**
- Covers: Z2.2. [I] `perf_same`.
- Rows: a. SPY hook on the first `config -z --get-regexp` in the checkout, exit 128: prepare refuses `gitRefused`, no clone made. b. same with exit 1 and no output: treated as no keys, `ready`. c. the path-config call failing: as main for each consumer.
- Expected: records equal the digest; SPY shows the union call at the step where the partial-clone read was, and no other `config` read of those keys in the checkout.

**T-PERF-24 One rev-parse for object format and base**
- Covers: Z2.4. [I] `perf_same` + `crates/agent/tests/p2_2/` rows.
- Rows: born HEAD, unborn HEAD with no commits, unborn HEAD with other branches, sha256, a bare repo, a folder inside `.git`.
- Expected: records equal the digest (bare stays `unsupportedRepo`, never `gitRefused`); SPY shows `rev-parse --show-object-format -q --verify HEAD^{commit}` once in `check_folder` and no separate `--show-object-format` call, or, if Z2.4 was dropped, the two calls as main. Prints the git version used; on git 2.45.2 (the G8 floor) when available.

**T-PERF-25 Commit diff shared, reverts kept**
- Covers: Z2.5, Z2.6, P2.2 K1, K6. [I] `perf_same`.
- Rows: a task that adds, deletes, modifies and changes type (file to junction-free link where DEV allows, else file to folder); a task that adds a link (DEV) and a gitlink (`update-index --cacheinfo 160000`), which `stage` reverts; a revert plus an ordinary change; no net change.
- Expected: changed lists with A, D, T and M letters, flags, holds and patch ids equal the digest; SPY shows one `diff-tree -r -z --raw --no-renames` against the start tree and a second only in the revert rows; one `ls-tree`/`rev-parse` of the start tree, not two.

**T-PERF-26 One hash-object for staged files**
- Covers: Z2.7, P2.8 W1 to W3. [I] `perf_same` + P2.8 `W`.
- Rows: a. the `filter.up` driver; b. LFS attributes; c. `core.autocrlf` true with CRLF and LF files; d. a path starting with `"` and an ordinary one in the same close; e. spaces and non-ASCII in a path; f. 50 changed files. A newline in a path cannot exist on NTFS, so that branch is checked by review.
- Expected: outcome, held reasons and checkout bytes (FORM) equal the digest; SPY shows one `hash-object --stdin-paths` with `-C <staging>` and the write timeout, plus one `hash-object --path=` call for the `"` path only. `back_up`, `differing` and `checkout_blob` still hash per file. If any row differs from the digest, Z2.7 fails (spec: dropped).

**T-PERF-27 Batched G4 commit check**
- Covers: Z2.8, P2.2 G4. [I] `perf_same` + `p2_2/c_git.rs` rows.
- Rows: a. a task commit missing from the clone; b. the baseline missing; c. a `finished` record whose commit names a tree; d. two missing, the second task's and the baseline: the first named is the task's.
- Expected: `damaged`, naming the same commit as main; SPY shows one `cat-file --batch-check` per check and no `cat-file -e`; G4 and G5 still run before every clone call (SPY order).

**T-PERF-28 `--version` once per operation, never kept**
- Covers: Z2.1, P2.2 G8, Y14, Q38. [I] `p2_2/` new test.
- Steps: prepare, commit_task, discard_task, bring_back with SPY.
- Expected: each operation's first SPY call is `--version`, and it has exactly one; two operations give two. Rows: SPY answers `git version 2.44.0` between operations: `prepare` and `bring_back` refuse with no git call after `--version` and the workspace not `damaged`; `commit_task` and `discard_task` behave as T-P2.2-49 (passes unchanged). `bring_back`'s checkout re-check runs no second `--version`.

**T-PERF-29 Calls per small close**
- Covers: Z2.9, Paril's call 2. [I] `perf_same` + PR 0's `git_calls`.
- Steps: the measured small close (one changed file, close by Done), with and without an untracked file.
- Expected: SPY counts `commit_task` 18 (19 with the untracked file) and `bring_back` 18, close at most 40 (37 or 38 expected, 38 or 39 if Z2.4 was dropped); PR 0's `git_calls` equals SPY's. `make_clone` still runs `for-each-ref` twice.

**T-PERF-30 PR 2 keeps every earlier suite**
- Covers: PR 2 "Keeps". [S] + CI.
- Expected: P2.2 (T-P2.2-49 included), P2.5, P2.8, PR 0's `perf_log` and PR 1's cases pass with no test edited.

## PR 3: project probe

Written from Z3.1 to Z3.7 with Paril's call 1: call 3 is always `rev-list --ignore-missing --max-parents=0 HEAD --branches`, no HEAD file read. Harness: P1.2 `support` (`Home`, `repo`, `resolver`, `roots`) and SPY as the resolver's git. Expected roots are named from the fixture's own commits, not computed by the same call.

**T-PERF-31 Results and roots as main**
- Covers: Z3.1 to Z3.5, P1.2 S24 to S26, S31. [I] `crates/store/tests/p1_2/perf_probe.rs` (new module).
- Rows: a. two roots (an orphan branch merged in): both; b. unborn HEAD with other branches: the branches' roots; c. empty repo: `None`; d. detached HEAD at an orphan commit on no branch: its root and the branches' roots; e. shallow clone: `None`; f. bare: `Bare`; g. inside `.git`: `Bare`; h. linked worktree on a branch, and detached: the main repo's roots, `lastKnownPath` unchanged; i. a submodule: its own roots; j. sha256: 64-hex roots; k. HEAD rewritten with a trailing CRLF: as git reads it.
- Expected: result and roots equal the named ones and main's (T-P1.2-61 to 87 pass unchanged).

**T-PERF-32 HEAD naming a missing object, and reftable**
- Covers: Z3.4 (alternative), Z3.5. [I] same module.
- Rows: a. HEAD detached to a 40-hex id that is not in the repo: roots are the branches' roots (the one intended difference from main, which gave `None`); b. a reftable repo (`init --ref-format=reftable`, skipped below git 2.45) detached at an orphan: its root included; c. call 3 forced to fail (SPY hook on `rev-list`, exit 128): `None`, path-keyed.

**T-PERF-33 Spawns per probe**
- Covers: Z3.6. [I] same module, SPY.
- Expected: normal repo 3, empty repo 3, linked worktree 4, shallow 2, not-a-repo 1, refused 1, bare 1; PR 0's probe `git_calls` equals SPY's; no `rev-list` without `--ignore-missing`.

**T-PERF-34 Refusals, timeouts and missing git**
- Covers: Z3.1, Z3.6, S28, S33, S39. [I] `p1_2/git_seams.rs` rows.
- Rows: dubious ownership (Recorder `refuse`): `Refused`, not `NotRepo`; SPY `hang` on `rev-parse` and on `rev-list` with a 3 s timeout: `Refused { timeout: true }`, child gone; SPY `hang` on `worktree` in a linked worktree: the same; git `None`: `Missing`.
- Each hung call returns in under 15 s (raised from 8 s, 22 Dec 2026). That limit is checked only at full strength (`SVAPNA_TESTS_FULL` exactly `1`; P1.0 C24.23, T-P1.0-368). The 3 s timeout and `Refused { timeout: true }` are checked on every run.

**T-PERF-35 Nothing written in the repo**
- Covers: Z3.6, N1. [I] same module.
- Expected: for rows a, b, d, h and 32 a, SNAP (P2.2 `snap`) of the repo, its `.git` and the worktree's git dir are equal before and after the probe, last-write times included; no `index.lock` ever appears (polled during the probe).

## Questions (each case tests the default)

- **Q1** A seam for the git that runs `--exec-path` (and for the registry values), so a test can supply SPY. Default: `ShellLocatorInputs` gains the git path or a lazy exec-path source; `from_system` fills it.
- **Q2** (gone with T-PERF-12's rows, 24 Dec 2026) A fault seam for assign and resume failures in `spawn_in_job`. Default: a test-only hook; if the caller passes the job, row 12 a uses the process-limit job.
- **Q3** `bring_back` held or nothing to bring: `ok` or `error`? Default `ok`; `error` only when the operation returns an error.
- **Q4** A missing git exe: is the failed start one `git_calls`? Default: yes, one per attempt.
- **Q5** 16 c: main's outcome is recorded as GOLD first; the PR must match it.

## PR 2B (Z5)

Test agent, 10 Dec. Written from `docs/specs/perf-speed.md` "PR 2B (V2.1, #136)" (Z5.0 to Z5.7 and its "Test agent covers" line) and the context specs P1.2 (R1 to R8, S4 to S6, D6, the `meta.json` row, T-P1.2-124 to 131), P1.5 (M3, M6, W2), P1.1 (K12, G1), P2.5 (taskState, open task), P2.8 (R1.3, W3). No `crates/` file was read. Ids T-PERF-36 to T-PERF-67. Questions are at the end (Q6 onward); each case tests the default.

Extra conventions for this section:

- **STORE** = the P1.2 `support` harness (`Home`, temp root, injected clock) at store level. **DAEMON** = the daemon's in-process test harness (as `p1_4_log.rs`: real pipe, fake provider) with a `chat.list` / `chat.subscribe` client.
- **ORACLE** = `jsonl::parse` (and, for derived values, the test's own reading of its result under the P1.2 T1 and T2 rules) run on the same bytes. **GOLD** as in PR 0: recorded once on main (`origin/main` before 2B) with `SVAPNA_PERF_RECORD=1`, committed under `crates/<crate>/tests/fixtures/perf/`, compared exactly (typed error variant, file name, line number, values). Where ORACLE can be computed in the test, ORACLE is preferred and GOLD is the fallback.
- **Tails:** *clean* (ends in `\n`, every line valid); *torn* (last line non-JSON, no `\n`); *nonl* (last line a valid record, no `\n`).
- **MARK** = whether the store holds the file as `Checked` and the bytes it read (seam in Q6). **MARKTASK** = the chat slot's last task mark (Q7). **CNT(file)** = the test-only counter of tail checks (full last-line inspections) the store did for a file (Q6).

### Z5.0 probe

**T-PERF-36 The probe runs and prints every metric**
- Covers: Z5.0. [OD] `--ignored`, in the other agent's probe file; this case only checks the output.
- Setup: the probe's seeded home (50 chats, about 300 MB, one 50 MB chat, some `broughtBack` / `bringBackHeld` records).
- Steps: run the probe once on main and once on the PR.
- Expected: exit 0 on both; the output has one line each for: daemon cold start (`repair_all` and `repair_bring_backs` until the pipe accepts), first `chat.list`, daemon peak memory, send-to-first-record in the 50 MB chat, replay of the 50 MB chat daemon side, replay client side; each a number with its unit; no assertion on any value; seeding is deterministic (a second run seeds the same record counts and byte sizes).

### Z5.1 streaming load

**T-PERF-37 `chat_meta` equals `jsonl::parse` on every file shape**
- Covers: Z5.1, R1, R3, R4, R8, S5. [I] STORE, `crates/store/tests/p1_2/perf_stream.rs` (new module).
- Rows (one chat folder each, `meta.json` valid, the file written by the test, not the store): a. missing `messages.jsonl`; b. empty (0 bytes); c. one record, clean; d. 1000 records, clean; e. torn tail after clean lines; f. nonl tail; g. last line a valid JSON object with `v` missing or 0, no final `\n`; h. the same with a final `\n`; i. last line valid with `seq` missing, no `\n`; j. last line with `seq` 0, final `\n`; k. a non-JSON line in the middle, clean lines after; l. a non-JSON line in the middle and a torn last line; m. a higher `v` on a middle line; n. a higher `v` on the last line; o. CRLF line endings throughout; p. a blank line in the middle; q. a UTF-8 BOM at the start; r. an invalid UTF-8 byte inside a middle line; s. an invalid UTF-8 byte in the last line (no `\n`); t. a whitespace-only last line; u. a JSON array and a JSON string as lines (valid JSON, not objects), in the middle and as the last line; v. a 3 MB single line with non-ASCII text; w. a record with `v` as a string, and one with `seq` as a float.
- Steps: for each row call `chat_meta` (through `load_chat` and `list_chats`, the paths that use it) and ORACLE on the same bytes.
- Expected: for `Ok` rows, `last_seq` is the highest stored `seq` (R8), the tail class (clean, torn, nonl) and the returned meta fields equal ORACLE's. For `Err` rows, the typed error variant (`CorruptLine`, `NewerFormat`, other), the file name and the 1-based line number equal ORACLE's, in every row. Rows g to j are `CorruptLine` (never torn); row n is `NewerFormat`; row l is `CorruptLine` for the middle line (its own number); rows e and s end torn. After an `Err` row, a following append returns the same error (S5).

**T-PERF-38 Error precedence and line numbers**
- Covers: Z5.1 (corrupt then newer, bad `seq` then newer), R4, S5. [I] STORE, same module.
- Rows: a. line 3 non-JSON, line 7 higher `v`: `CorruptLine` line 3 (not `NewerFormat`); b. line 3 higher `v`, line 7 non-JSON: ORACLE's choice and line; c. line 4 bad `seq` (a duplicate of line 3), line 9 higher `v`: `NewerFormat`, not the `seq` error; d. line 4 bad `seq`, rest clean: the `seq` error with line 4; e. line 4 bad `seq` and line 6 non-JSON in the middle: `CorruptLine` line 6; f. bad `seq` on the last line, nothing after: the `seq` error with its own line number; g. line 4 bad `seq` and a torn last line: ORACLE's; h. row a with 100 000 valid lines between line 3 and line 7 (line numbers hold at scale).
- Expected: every variant and line number equals ORACLE's on the same bytes. "Bad `seq`" rows use each rule `jsonl::parse` enforces: a duplicate, a decrease, zero, and a gap if ORACLE rejects a gap (Q11).

**T-PERF-39 `load_chat` returns every record; `last_seq` is the stored maximum**
- Covers: Z5.1, R8. [I] STORE.
- Steps: a chat with 500 records of every record type the store writes (user, parts, tool, `taskState`, `harnessNote`, `broughtBack`, `bringBackHeld`, repair records); `meta.json` `lastSeq` set once lower and once higher than the file's maximum; `load_chat`.
- Expected: all 500 records returned in order, each equal to `jsonl::parse`'s for that file; the meta's `lastSeq` is the highest stored `seq` in both cases, on disk after the reconcile as before; the next append has `seq` = max + 1, never a reused or skipped number.

**T-PERF-40 Title and `lastActivityAt` from the same pass**
- Covers: Z5.1 (T1, T2), T-P1.2-124 to 131. [I] STORE.
- Rows: a. `meta.json` with neither field, first user message `["fix ", "the bug"]`: title `fix the bug`; b. `meta.json` with a title, transcript with a different first message: the meta title kept; c. no user message: no `title` key; d. the first user message after 30 assistant records; e. the cleaning cases of T-P1.2-126 (a) to (e) and the cuts of T-P1.2-127; f. `meta.json` without `lastActivityAt`, file mtime W set: the loaded value is W to the second; g. the same with no records: `createdAt` or absent as T-P1.2-131 (b); h. `meta.json` with `lastActivityAt`: kept, mtime ignored; i. the user message is the last line with no `\n` (nonl): title still set.
- Expected: every value equals ORACLE's (derived from `jsonl::parse` records by the T1 and T2 rules) and main's GOLD; T-P1.2-124 to 131 pass unchanged.

**T-PERF-41 Constant memory on a large file**
- Covers: Z5.1. [OD] store only, run as a child process so the peak working set is its own.
- Setup: a 300 MB `messages.jsonl` of 100-byte to 4 KB valid lines, clean; a second file of 40 000 small lines plus one 50 MB line.
- Steps: the child runs `chat_meta` only (not `load_chat`), reads `PeakWorkingSetSize` before and after, prints both.
- Expected: for the 300 MB file the growth is at most 32 MB; for the 50 MB-line file at most twice the longest line plus 32 MB; results equal ORACLE's. On main the same child prints a growth near the file size (both go in the PR). Time is printed, not asserted.

### Z5.2 checked after load

**T-PERF-42 Marked only after a clean load**
- Covers: Z5.2, R3-1, S5. [I] STORE, `perf_stream.rs`.
- Rows: a. clean tail, `seq` valid: MARK `Checked` with bytes read equal to the file length; b. torn: unmarked; c. nonl: unmarked; d. missing file: unmarked; e. a failed load (`CorruptLine`, `NewerFormat`, a `seq` error): unmarked, and a file marked by an earlier good load is forgotten (S5); f. empty file: as ORACLE's tail class (Q8); g. `load_chat` twice: MARK as after the first, bytes read equal to the current length; h. the file grows by store appends: MARK follows the bytes as today.
- Expected: as listed; no case marks a file whose tail is not clean.

**T-PERF-43 First append after each tail state**
- Covers: Z5.2, R3, R3-1, S4, P1.2-A15. [I] STORE.
- Rows: a. torn tail `{"v":1,"seq":4,"ty`: the first append cuts back to the last good newline, the cut bytes go to `messages.jsonl.torn` after a UTC time header line, the new line follows the last good line; b. a second cut later appends to the same `.torn` (S4); c. nonl tail: the first append inserts one `\n`, the record is kept, the new line follows, no `.torn`; d. missing file: the append creates the file (and the folder if absent) and writes one line; e. failed load (corrupt middle line): the append fails with the same typed error and the file is byte-identical; f. clean tail: one line written, no `.torn`, no extra `\n`.
- Expected: resulting bytes and `.torn` contents equal main's GOLD for each row (same fixtures, injected clock); `lastSeq` is max + 1; a reload gives ORACLE-clean records.

**T-PERF-44 A marked file's first append does not re-parse**
- Covers: Z5.2. [I] STORE.
- Steps: load a clean chat (1000 records), append one record; load a second clean chat, append twice; a torn chat (unmarked after load), append twice.
- Expected: CNT(messages.jsonl) is 0 for the first and second append of a marked file; for the unmarked torn file CNT is 1 for the first append and 0 for the next; written lines equal main's GOLD.

**T-PERF-45 A marked file whose length changed outside is checked as between two appends today**
- Covers: Z5.2 ("compares the length as between any two appends today"). [I] STORE.
- Steps: load a clean chat (marked); outside the store append a torn fragment (`{"v":1,"se`); append through the store. Then repeat with an outside append of a full valid line and `\n`.
- Expected: the first case cuts the fragment to `.torn`, then writes the new line, exactly as two store appends with an outside change between them do on main (GOLD), CNT 1. The second case: the length differs, a check runs (CNT 1); the foreign record is kept; the new `seq` is the file's maximum + 1 as main gives.

**T-PERF-46 Torn and nonl files after repair at start**
- Covers: Z5.2, R3, W2. [I] DAEMON.
- Setup: a home with three chats, tails torn, nonl and clean, each with a run left open (a `messageStarted` with no end).
- Steps: start the daemon, wait until the pipe accepts, read each chat's file and `.torn`.
- Expected: bytes equal main's GOLD in all three (repair records after the cut or the inserted `\n`); the torn chat has a `.torn` with the cut bytes; no file holds two half-lines; no panic in `daemon.log`.

### Z5.3 last task mark

**T-PERF-47 The mark equals `ChatHistory::apply` over the same records**
- Covers: Z5.3, P2.5 taskState. [I] STORE, new module `perf_taskmark.rs`.
- Rows (each a sequence of `taskState` records appended, then MARKTASK read, with the same sequence fed to `ChatHistory::apply` as the oracle): a. `running` t1; b. `running` t1, `waiting` t1; c. `running` t1, `stopped` t1, `running` t2; d. `finished` and `discarded`; e. an unknown `state` (`"bogus"`) after `running` t1: kept `running` t1; f. a record with no `taskId`: kept; g. a `taskId` that is a number, null or an object: kept; h. a `state` that is not a string: kept; i. a valid state with a new `taskId` replaces both; j. only unknown states ever: no mark; k. 5000 alternating records.
- Expected: after each record MARKTASK equals `ChatHistory::apply`'s last task mark for the same prefix (task id and `TaskRunState`).

**T-PERF-48 The mark after load equals the mark after appends**
- Covers: Z5.3 (set by Z5.1's pass). [I] STORE.
- Steps: build the rows of T-PERF-47 as files (written by the test); open a new store; load (and separately list without load, the cold path).
- Expected: MARKTASK equals the oracle for every row; loading twice leaves it the same; a torn or nonl tail gives the mark from the valid records only; a failed load (`CorruptLine`) leaves no mark.

**T-PERF-49 Quiet appends update the mark (repair records)**
- Covers: Z5.3 (quiet appends included), W2. [I] DAEMON.
- Setup: a chat whose last run was `running` t1 with no end (crash), `tasks.jsonl` has t1 open; a second chat whose task `tasks.jsonl` already ended.
- Steps: start the daemon (repair appends its `taskState` quietly); `chat.list`; read MARKTASK.
- Expected: MARKTASK equals the oracle over the stored records including the repair record; `chat.list` shows `openTask: true` for the first chat and `false` for the second.

**T-PERF-50 `chat.list`'s flag equals main's, without reading the transcript**
- Covers: Z5.3, P2.5 (`ChatInfo.openTask`, O1, O3, X6). [I] DAEMON.
- Rows: a. no task ever; b. a running task, no end in `tasks.jsonl`; c. `finished`; d. `discarded`; e. `ended` reason `legacy`; f. `ended` `chatDeleted`; g. a workspace record that says the clone is missing or damaged (as `open_task`'s rules need); h. no `tasks.jsonl`; i. `tasks.jsonl` with a torn last line; j. a chat with an open task and a `stopped` last state; k. a `waiting` last turn (task stays open); l. 50 chats in one list, mixed.
- Steps: `chat.list` on the new daemon and compare with main's GOLD (flags per chat). Then, with the chats loaded and warm, lock each `messages.jsonl` with deny-read sharing (Windows share mode 0) and call `chat.list` again.
- Expected: `openTask` per chat equals GOLD in every row; with the transcripts locked, `chat.list` answers with the same flags and no error.

**T-PERF-51 The mark survives meta replacement and goes with the slot**
- Covers: Z5.3 ("dropped with the slot on `delete_chat`, carried or reset wherever `slot.meta` is replaced"). [I] STORE.
- Steps: a chat with mark `(t1, running)`; then (a) a lazy `meta.json` write (M3: run start, run end, throttled); (b) a `title` or `lastActivityAt` update by an append; (c) a `lastSeq` reconcile on reload; (d) a state change `running` to `idle`; (e) `delete_chat`, then create and load a new chat; (f) `delete_chat`, then `load_chat` of the same id.
- Expected: (a) to (d) MARKTASK stays `(t1, running)` unless an append changed it; (e) the new chat has no mark and the deleted one has no slot; (f) the load fails with main's error (R3-3: `tasks.jsonl` remains) and no old mark appears. `meta.json` never holds a task field (bytes equal GOLD).

### Z5.4 directory checks

**T-PERF-52 Folder removed mid-run fails the run**
- Covers: Z5.4, D6. [I] STORE row and DAEMON row.
- Steps: STORE: load a clean chat (marked), remove the chat folder with the test's own `remove_dir_all`, append. DAEMON: start a run (fake provider streaming), remove the folder after the first record, let the provider continue.
- Expected: STORE: the append returns an I/O not-found error naming the path, and the folder is not recreated. DAEMON: the run ends as main ends a run whose append failed (Q12, GOLD for the shape), the daemon stays up, `chat.list` still answers, the folder is not recreated, no panic.

**T-PERF-53 Directories are still created where the file is not marked**
- Covers: Z5.4, R2. [I] STORE.
- Rows: a. the first append to a brand-new chat creates folder and file; b. a torn (unmarked) file in an existing folder: append works; c. a never-loaded chat whose folder was removed: the append creates the folder as today; d. `log.jsonl` and `tasks.jsonl` appends with the folder missing: the folder is created; e. after `delete_chat` (R3-3: the folder keeps `tasks.jsonl`) remove the folder and append to `tasks.jsonl`: created as today; f. after a daemon-side delete the file is forgotten: MARK empty, and a chat created again with the same folder name (test only) creates the folder.
- Expected: results equal main's (GOLD); the directory call is skipped only for a file whose MARK is `Checked`.

**T-PERF-54 No directory call for a marked file**
- Covers: Z5.4. [OD] STORE.
- Steps: 10 000 appends to a marked chat file, with the harness's file-system call counter (or a process-monitor trace).
- Expected: zero directory-create calls during the appends; on main one per append (both printed).

### Z5.5 events serialized once

**T-PERF-55 Old and new lines parse to equal JSON for every `ChatEvent`**
- Covers: Z5.5, G1, M6. [U] in the protocol or daemon crate.
- Setup: one fixture per `ChatEvent` variant, with every optional field present and absent; an exhaustive `match` helper so a new variant fails the test.
- Steps: for each, build the line the old way (`serde_json::to_value(params)` into the notification, then to string) and the new way (the production function); parse both.
- Expected: equal `serde_json::Value`s; one line (no raw `\n` inside, one trailing `\n`); `jsonrpc`, `method: "chat.event"` and the `params` shape unchanged, no id; `seq` present on every stored event (R8); key order is the struct's declared order, not alphabetical (asserted on at least three variants), so the bytes may differ from the old line; strings with ` `, quotes, backslashes, control characters and 4-byte scalars round-trip equal; a 1 MB text event is equal.

**T-PERF-56 Live equals replayed**
- Covers: Z5.5, P1.5 P1, G1, M6. [I] DAEMON.
- Steps: a scripted run produces every kind of record (user message, parts, tool call and result, `taskState`, `taskFinished`, `harnessNote`, `broughtBack`, errors); client A subscribes before and collects live lines; client B subscribes afterwards with `afterSeq` 0 and collects replayed lines; `chat.get` for the same chat.
- Expected: per `seq`, A's and B's lines parse to equal JSON and equal the `chat.get` event; the `seq` list has no gap or duplicate; no line carries a stored-only field (`partEnd.provider`, `partEnd.text`, `toolCall.provider`, `toolResult.modelCopy`, `userMessage.author`); the subscribe answer's `lastSeq` is the highest `seq`; every event is JSON-equal to main's GOLD.

**T-PERF-57 Replay filtering is unchanged (consuming `event_of_record`)**
- Covers: Z5.5 (keeps the `from_value` check). [I] DAEMON.
- Setup: a stored file of valid records with, between them, records that are valid for the store but not events the protocol accepts: an unknown `type`, a known type with a wrong-typed field, a stored-only record kind such as `bringBackStarted`.
- Steps: subscribe from 0; `chat.get`.
- Expected: the replayed `seq` list and event JSON equal main's GOLD; the failing records are skipped exactly as before (same warning if main logs one); no line carries a stored-only field; `messages.jsonl` is byte-identical after the replay.

**T-PERF-58 A serialization failure sends nothing and still updates the run state**
- Covers: Z5.5. [I] DAEMON with the test-only failing payload (Q9).
- Steps: with one subscriber, publish a `taskState running` whose params fail to serialize; then a normal event; then `chat.list`. Repeat with a failing `taskState finished`.
- Expected: no line for the failing event reaches the subscriber, the next line is the normal event with the right `seq`; the log has one warning naming the event kind (not its content); the run continues; `open_task` is updated: after the failing `running`, `chat.list` shows `openTask: true`; after the failing `finished`, `false`; the stored record is intact and a later subscriber replays it if it serializes; no panic, other subscribers' connections stay open.

**T-PERF-59 Event path cost**
- Covers: Z5.5. [OD] daemon.
- Steps: the probe's replay of the 50 MB chat and a 50-subscriber live run, each printing time and peak memory.
- Expected: no assertion; main and PR numbers printed.

### Z5.6 read cursor

**T-PERF-60 Limits are measured from the line start**
- Covers: Z5.6, K12. [U] `LineReader` over a fake `AsyncRead`.
- Rows: a. one line of exactly 16 MiB (16 × 2^20 bytes) plus `\n`, alone: returned whole; b. 16 MiB + 1 byte then `\n`: TooLong; c. 16 MiB + 1 byte with no `\n`, then the reader pends: TooLong at once, without waiting for a `\n`; d. exactly 16 MiB with no `\n` yet: pending, not an error, then `\n`: the line; e. a 10 MB line consumed first, then a 16 MiB line in the same buffer: accepted (the head moved: `len - head` counts, not `len`); f. a 10 MB line consumed, then 16 MiB + 1 with no `\n`: TooLong; g. 1000 short lines consumed, then a 16 MiB + 1 line with no `\n`: TooLong as soon as more than 16 MiB are buffered after the head; h. 10 MB of consumed lines at the front and a new 1 MB line: accepted.
- Expected: as listed, with chunk sizes 1 byte, 4 KB, 64 KB, 1 MiB and 16 MiB + 1; at the protocol level the error uses `id: null` (K12).

**T-PERF-61 TooLong and invalid UTF-8 are unchanged (W2)**
- Covers: Z5.6, W2, K12. [U] and [I] DAEMON over the real pipe.
- Rows: a. an invalid byte in the middle of a line; b. at the start; c. a lone continuation byte before `\n`; d. a truncated multi-byte sequence at the end of a line; e. an invalid byte after 5 valid lines in the same chunk (the 5 lines are delivered first, then the error); f. TooLong after 5 valid lines in the same chunk; g. a valid multi-byte character split across two reads (not an error); h. on the pipe: -32700, `id: null`, connection closed for a and f.
- Expected: the same errors, in the same order after the lines before them, as main (GOLD from a fixed script of chunks); what the reader returns on the next call after the error equals main's (GOLD).

**T-PERF-62 Many lines in one read, and one line over many reads**
- Covers: Z5.6. [U].
- Rows: a. 100 000 lines of 40 bytes in one 4 MB read: every line in order, none lost or repeated; b. a line split across reads at every byte position (for a 200-byte line, and a line with 2-, 3- and 4-byte characters), alone and followed by a second line; c. `\n` at the very start of a read and at the very end of one; d. an empty line (`\n\n`) and a final line without `\n` at end of input (as main, GOLD); e. `\r\n` endings (as main); f. end of input with a partial line (as main); g. a property test: 200 seeds, a script of lines (lengths 0 to 5000, ASCII and UTF-8 mixed), random chunk sizes 1 to 70 000; the lines and errors equal the in-test reference splitter on `\n` (and main's GOLD for a fixed set of seeds).
- Expected: lines equal the script's; no call returns a partial line or joins two lines.

**T-PERF-63 Cancel safety mid-line**
- Covers: Z5.6 (every head, scan and compaction update happens before an `.await`). [U] with a fake reader that pends on demand and `select!` / `timeout` to cancel.
- Rows: a. half a line, then the reader pends; cancel `next_line`; the reader gives the rest: the next call returns the whole line once; b. cancel at each await point of a script (a loop cancelling after the first 1 to 200 polls); c. cancel just after a read that completed a line: the line is never lost and never delivered twice; d. cancel when the head is at the compaction threshold; e. cancel during a TooLong-sized partial line, then continue to the TooLong; f. 1000 random cancellations over a 10 000-line script.
- Expected: across every cancellation the delivered lines equal the script's, in order, no loss, no duplicate, no corruption; an error appears once, at the same place as without cancellation.

**T-PERF-64 The buffer stays bounded**
- Covers: Z5.6 (compact when the head reaches the end or passes one read chunk). [U] with the test accessor for capacity and head (Q10).
- Steps: a. 500 MB of 100-byte lines in 64 KB chunks, each line consumed; b. the same with a few lines left unconsumed at each chunk end; c. 1 MB lines for 200 MB; d. 1-byte lines for 50 million bytes; e. 10 lines of 16 MiB in a row; f. a reader that stalls mid-line for 1 000 000 polls.
- Expected: capacity never exceeds the longest line in flight plus two read chunks plus a fixed slack stated in the test; the head is 0 when the buffer is empty, and at most one read chunk plus the line being read otherwise (checked after every call); in f the buffer does not grow; memory printed.

**T-PERF-65 Same answers as main on a real pipe**
- Covers: Z5.6, W2. [I] DAEMON.
- Steps: a client sends 10 000 requests in one write, then in 1-byte writes, then a request split mid-character; then one oversized line.
- Expected: every request answered exactly once, in order, JSON-equal to main's GOLD; the oversized line closes the connection with -32700 `id: null` after the earlier answers.

### Z5.7 bring-back repair

**T-PERF-66 `missing_events` yields the events main yielded**
- Covers: Z5.7, P2.8 R1.3, W3, W5, M6. [I] DAEMON, with P2.8 `W` fixtures.
- Setup: a transcript of 2000 mixed records (some large) with `broughtBack` records (some with their `taskBroughtBack` event stored, some without), `bringBackHeld` records (same), a `bringBackStarted` with neither, odd bring-back shapes (a missing `taskIds`, wrong-typed `paths`, an unknown field), and one record of another `type` that has a field no bring-back event could parse.
- Steps: run the bring-back repair at start; read the events stored or sent, and the resulting file.
- Expected: the missing events (which records, order, `seq`, content) equal main's GOLD in every row; records that are not bring-back events are ignored as before, with no error and no warning main did not give; a bring-back record that fails to deserialize is handled as on main; repair is idempotent (a second start adds nothing).

### Whole PR

**T-PERF-67 Stored and wire formats unchanged; earlier suites pass**
- Covers: "Wire and stored types unchanged", R1 to R8, M3, K12, G1, #144's sidebar fields. [S] + CI + [I] DAEMON.
- Steps: run T-PERF-56's scripted session on main and on the PR from the same seed and a fixed clock; compare the home trees.
- Expected: `messages.jsonl`, `tasks.jsonl`, `log.jsonl` and `meta.json` byte-identical (only the live wire line may differ in key order, T-PERF-55); the count of `meta.json` writes in a 60-second fake-clock run is equal (M3); `PROTOCOL_VERSION` unchanged; P1.1, P1.2 (T-P1.2-124 to 131 included), P1.4, P1.5, P2.5 and P2.8 suites, PR 0's `perf_log` and PR 1 to 3's cases pass with no test edited.

## PR 2B questions (each case tests the default)

- **Q6** A seam to observe MARK (`Checked` plus bytes read) and CNT (tail checks per file). Default: test-only accessors on the store behind `cfg(any(test, feature = "test-seams"))`.
- **Q7** A seam to read MARKTASK. Default: a test-only store accessor; the flag through `chat.list` is also tested without it (T-PERF-50).
- **Q8** The empty file, and a file of one blank line: is the tail clean (and so marked)? Default: as `jsonl::parse` classifies it; an empty file is clean, marked with 0 bytes read.
- **Q9** A seam to force `chat.event` serialization to fail (T-PERF-58). Default: a test-only payload whose `Serialize` returns an error, published through `publish_event`.
- **Q10** A test accessor for `LineReader`'s buffer capacity and head. Default: `cfg(test)` methods `capacity()` and `head()`, or the `test-seams` feature if the reader is only visible to integration tests.
- **Q11** What a "bad `seq`" is in T-PERF-38: the spec lists no rules. Default: whatever `jsonl::parse` rejects (duplicate, decrease, zero; a gap only if it rejects one); the cases follow ORACLE.
- **Q12** What a run ends with when its folder vanishes (T-PERF-52). Default: what main gives for any failed append (an `error` outcome and a stopped run), no new error kind.
- **Q13** Lines over 16 MiB inside `messages.jsonl`: `jsonl::parse` has no limit. Default: no limit in the store; the 50 MB line loads, as the probe's 50 MB chat needs.
- **Q14** Is the `.torn` header time fixed in tests? Default: yes, the injected clock, so `.torn` bytes are compared exactly with main.

### Answers to Q6 to Q14 (10 Dec, engineering defaults, on Paril's veto list in the PR)

All nine defaults stand. Seams (Q6, Q7, Q9, Q10) follow whatever test-seam pattern the crates already use; a new cargo feature is added only if none fits, and never in a default build. Q8, Q11, Q12, Q13, Q14 behave as main and as `jsonl::parse`, with GOLD fixtures recorded on main first.

## PR 2C (Z6)

Test agent, 10 Dec. Written from `docs/specs/perf-speed.md` "PR 2C (V2.1, #136)" (Z6.0 to Z6.6 and its "Test agent covers" line) and the context specs P1.4 (R1, G6 to G8, H14 final, H19, H24 to H27, H35), P2.2 (C1 to C5, W6, W7, Y2 to Y5, the `.gitignore` order) and P2.4 (R3 to R6). No `crates/` product file was read in this phase. Ids T-PERF-68 to T-PERF-110. Questions are at the end (Q15 onward); each case tests the default. Nothing was built or run by the test agent.

Extra conventions for this section:

- **GOLD** as in 2B: recorded once on main fed839f by the same test with `SVAPNA_PERF_RECORD=1`, committed under `crates/agent/tests/fixtures/perf/z6-*.json`, compared exactly. **ORACLE** where computable in the test: the Win32 calls made directly by the test (`GetFileInformationByHandle`, `GetFileInformationByHandleEx`), a SHA-256 of the source bytes, or a plain `std::fs` reading. ORACLE is preferred; GOLD is the fallback and the proof of "as today".
- **TREE** = the P1.4 `lab`/`fixture` tree builders (tools) and the P2.2 `Lab` with R1 (clone side). Every tree is built under the test's own temp folder, which the harness removes on exit and on panic.
- **WALK** = the clone walk's output: the ordered list of `(path relative to the checkout, kind, include or skip reason)` plus, per folder, whether a `.gitignore` matcher was pushed. **COPYOUT** = what a `prepare` leaves: the copy report (C5: counts, bytes, skipped entries with reasons), a SHA-256 tree hash of the clone's work tree, the clone's `git status --porcelain`, and the list of files in the clone's `.git` folder.
- **SEAM** = a test-only counter or hook (Q15). A case using SEAM falls back to [OD] with a process-monitor trace if no seam is allowed.
- **Tags** as in PR 0, plus **[M]** manual step (the result is written in the PR) and **[NC]** cannot run on the GitHub CI runner (needs a feature or privilege the runner lacks); an [NC] case skips itself with a printed reason when its precondition fails, and runs on Paril's PC.
- Each case that compares with main passes against the GOLD main recorded; the PR edits no GOLD file.

### Z6.0 probe

**T-PERF-68 The probe runs and prints every metric**
- Covers: Z6.0. [OD] `--ignored`, in `crates/agent/tests/perf_tools.rs` (the other agent's file); this case only checks the output.
- Steps: run `cargo test --release -p svapna-agent --test perf_tools -- --ignored --nocapture --test-threads=1` once on main fed839f and once on the PR.
- Expected: exit 0 on both; free space printed before seeding; two trees reported (2,000 files / about 20 MB and 20,000 files / about 200 MB; 2,000 folders, half CRLF, UTF-16 and invalid-UTF-8 counts, `.gitignore` in 1 in 10 folders, 50 binaries, 3 files over 10 MiB, git-initialised); one line each, with first run and median of 5 and a unit, for: `search` (no match, about 50 matches, anchored over CRLF, maxMatches 200, a glob matching nothing), the I/O floor, `list` 500 and 2,000, `read_file` 200 MiB, `RulesBook::current` with 50 rules, `fsinfo::open` and `entry_info` per file, the clone walk, and `prepare` in five rows (clean, 20 modified over 10 folders, 1,000 modified in one 2,000-entry folder, 5,000 small untracked, one 1 GiB untracked with peak commit); whether Defender real-time protection was on is printed. No assertion on any value. Afterwards the seeded folders are gone, also when a row panics (checked once with an injected panic). Seeding is deterministic (a second run prints the same counts and sizes).

### Z6.1 one info query per handle

**T-PERF-69 Handle info equals ORACLE on every kind of entry**
- Covers: Z6.1, G6, G7, G8, H14. [I] `crates/agent/tests/p1_4/` (new module `perf_fsinfo.rs`).
- Rows: a. a plain file, 0 bytes; b. 1 byte; c. 10 MiB; d. 10 MiB + 1; e. read-only, hidden and system attributes; f. FILE_ATTRIBUTE_OFFLINE set by `SetFileAttributes`; g. not-content-indexed and archive bits; h. a junction to a local folder; i. a symlink to a file and one to a folder ([NC]); j. a hard link (link count 2) and a file with 3 links; k. a folder; l. a folder that is a junction; m. a file with an NTFS stream, and a sparse file; n. a compressed file; o. a path longer than 260 characters.
- Steps: for each row call `fsinfo::open` / `entry_info`; ORACLE is the attributes, link count, size and (for reparse points) tag from `GetFileInformationByHandle` and `GetFileInformationByHandleEx(FileAttributeTagInfo)` on a handle the test opens itself.
- Expected: attributes, link count, size and reparse tag equal ORACLE in every row; the old fields also equal main's GOLD (`size` is new: ORACLE only). Rows h, i and l carry the tag the volume gives (mount point, symlink), with `FileAttributes` taken from the tag query as today; plain files have no tag. Row f reports the offline bit.

**T-PERF-70 The tag query runs only for reparse points**
- Covers: Z6.1. [U] SEAM (calls of `GetFileInformationByHandleEx` and of `GetFileInformationByHandle` per `open`).
- Rows: a. plain file; b. folder; c. hard link; d. offline file (attribute only); e. junction; f. symlink ([NC]); g. sparse file; h. 1,000 plain files in a loop.
- Expected: tag query count 0 in a, b, c, d, g and h (1,000 calls give 0), exactly 1 in e and f; the basic query count is exactly 1 per `open` in every row. On main a process-monitor trace ([M]) shows 2 per open; both numbers go in the PR.

**T-PERF-71 `size` comes from the handle `search` already opened**
- Covers: Z6.1, H27, H35. [I] `p1_4/perf_fsinfo.rs`.
- Rows: a. files of 0, 1, 10 MiB - 1, 10 MiB, 10 MiB + 1 and 10 MiB + 1 KiB, each holding the term; b. a 10 MiB + 1 file and a 1-byte file with the same term in one tree; c. a file grows from 10 MiB to 10 MiB + 1 after the walk found it and before `search` opens it; d. the reverse (shrinks); e. the path is swapped (rename) between the walk and the open, a 11 MiB file for a small one (H35).
- Expected: output equals main's GOLD for a to d: files up to and including 10 MiB (10 × 2^20 bytes) are searched, larger ones are skipped with main's reason and counted as main counts them (H27); in e the verdict follows the opened handle's size. With SEAM, no separate size query (`std::fs::metadata` or equivalent) runs per searched file.

**T-PERF-72 Every skip reason in `search`, `list` and `read_file` equals main**
- Covers: Z6.1, G6, G7, G8, H14, H19, H27, H35. [I] `p1_4/perf_fsinfo.rs`.
- Setup: one TREE, each file holding a line that matches the term: a secret file (`.env`, `keys.pem`), a file inside `.env/` (H19), a hard-linked file (one link outside the folder), a junction out of the folder and one inside, a symlink out ([NC]), a UNC-target link (never opened), a binary file, a UTF-16 file with BOM (H26), one without BOM, an invalid-UTF-8 file, an offline file (attribute), a 10 MiB + 1 file, a 270-character path, and a normal file.
- Steps: `search` (a term matching all) and `list` on the folder, then `read_file` on each file by name.
- Expected: `search` and `list` output and every `read_file` result and refusal text equal main's GOLD byte for byte, including "hard-linked file, not readable" (H14 final), the online-only refusal text (G8), the counts in notes, the order (H24); skipped secrets are not counted (H27).

**T-PERF-73 [M] [NC] A real online-only OneDrive file (recall-on-data-access)**
- Covers: Z6.1, G8. [M], run by Paril once on main and once on the PR; the result goes in the PR.
- Setup: a folder under OneDrive (Files On-Demand on) with three files holding the term: one online-only (cloud icon, never opened), one "always keep on this device", one created locally.
- Steps: with the OneDrive activity pane and Explorer's Status column visible, run `search` and `list` on the folder, then `read_file` on each file; record each file's attributes (`attrib`, `fsutil`) before and after.
- Expected: identical output on main and the PR; the online-only file is skipped (`search`) or refused (`read_file`, "this file is online-only; open it once in Explorer to download it") and stays online-only (no download started, no change of attributes, no sync activity); the other two are searched and read. If either build recalls the file at the info query, the case fails.

### Z6.2 rule sets per snapshot

T-PERF-74 to 77 dropped with Z6.2 (Paril, 10 Dec): `rules.rs` is unchanged, and the P2.4 suites cover it.

### Z6.3 relative path on demand

**T-PERF-78 `search` output equals main**
- Covers: Z6.3. [I] `p1_4/perf_search.rs` (new module).
- Rows (TREE): a. no match; b. matches in 50 of 2,000 files; c. a match on line 1 and on the last line; d. matches only 8 folders deep; e. non-ASCII and emoji names; f. a 270-character path; g. names differing only in case across folders; h. a glob matching nothing; i. a glob matching half; j. `maxMatches` 1, 200 and exactly the match count; k. an anchored pattern over CRLF files; l. matches only in skipped files (binary, too big); m. a folder named like a secret; n. the 20,000-file tree, no match.
- Expected: output text, order (H24), counts and truncation notes (including the token cap note) equal main's GOLD byte for byte.

**T-PERF-79 The relative path is built only for files with a match**
- Covers: Z6.3. [U] SEAM (count of relative-path builds).
- Steps: rows a, b and j of T-PERF-78.
- Expected: builds are 0, 50 and the number of files that produced a match line, never one per visited file; output equals T-PERF-78's.

### Z6.4 clone walk lists first

**T-PERF-80 Walk output equals main for `.gitignore` in every spelling**
- Covers: Z6.4, C1, C2, P2.2 order. [I] `crates/agent/tests/p2_2/perf_walk.rs` (new module).
- Rows: a. `.gitignore`; b. `.GITIGNORE`; c. `.GitIgnore`; d. in the root only; e. in the root and 3 nested folders; f. none anywhere; g. a folder holding only that file; h. empty; i. CRLF, a BOM, `!` negations, a rule ignoring a subfolder that has its own `.gitignore`; j. a `.gitignore` that ignores itself; k. `.gitignore.bak` and `gitignore` (not matchers); l. under a 270-character folder path.
- Expected: WALK equals main's GOLD in every row (same entries, order, ignore decisions, skip reasons); COPYOUT of a `prepare` on the same trees equals main's.

**T-PERF-81 NTFS upcase look-alike names**
- Covers: Z6.4 (non-ASCII, 10 characters, starts with `.`). [I] `p2_2/perf_walk.rs`; first probes which look-alikes the volume folds onto `.gitignore` (Q20).
- Rows: a. `.gitıgnore` (dotless i); b. `.gıtignore`; c. a 10-character non-ASCII name starting with `.` that folds to nothing relevant; d. a 10-character non-ASCII name not starting with `.`; e. a 9- and an 11-character look-alike; f. the real `.gitignore` and a look-alike in one folder; g. a look-alike alone in a folder with a rule that would ignore a sibling.
- Expected: where the volume folds the name onto `.gitignore`, the matcher is read and applied (siblings ignored); where it does not, none is read; WALK equals main's GOLD in every row; a look-alike is never missed on this volume.

**T-PERF-82 `.gitignore` as a folder, a link, a hard link**
- Covers: Z6.4 (today's checks). [I] `p2_2/perf_walk.rs`.
- Rows: a. `.gitignore` is a folder (with a file inside); b. a symlink to a real `.gitignore` ([NC]); c. a junction named `.gitignore`; d. a hard link to a `.gitignore` in another folder; e. a hard link to a file outside the checkout; f. a placeholder `.gitignore` (offline attribute); g. locked by another process (deny read); h. a 50 MB `.gitignore`.
- Expected: WALK and COPYOUT equal main's GOLD per row: no matcher is read from a folder, a reparse point or a hard-linked file; skip reasons the same; nothing is read through a link (G6); no download starts for f.

**T-PERF-83 A case-sensitive folder**
- Covers: Z6.4. [I] `p2_2/perf_walk.rs` [NC] (Q21).
- Rows: a. `.gitignore` only; b. `.GitIgnore` only; c. both spellings; d. `.gitignore` and `.GITIGNORE` as different files with different rules; e. subfolders (case-sensitive too) with their own matchers.
- Expected: WALK and COPYOUT equal main's GOLD; in b the lookup of the literal `.gitignore` finds nothing and no matcher applies (as main); in c and d only the literal `.gitignore` is read.

**T-PERF-84 Matcher order: before any sibling, before any subfolder**
- Covers: Z6.4, P2.2 order. [I] `p2_2/perf_walk.rs`.
- Rows: a. `.gitignore` sorts last in its listing, with rules ignoring `a.log`, `b/`, `z.txt`; b. a rule ignoring a subfolder listed before `.gitignore`; c. a nested `.gitignore` re-including (`!keep.log`) what the parent ignored; d. a subfolder listed before its parent's `.gitignore` whose matcher depends on the parent's; e. a folder whose listing is in a non-alphabetical order (created in reverse); f. a tracked file under an ignore rule (Y2); g. an untracked ignored folder holding a nested repo.
- Expected: WALK equals main's GOLD in every row; SEAM: in each folder the matcher-push event precedes the first sibling evaluation and the first subfolder entry in the walk's event log.

**T-PERF-85 `.gitignore` lookups only where the name is listed**
- Covers: Z6.4. [U] SEAM (`entry_info` calls on `.gitignore` paths, `.git` probes).
- Steps: the 2,000-folder tree (`.gitignore` in 1 in 10), the same with ten look-alikes added, and a tree with none.
- Expected: `entry_info(abs.join(".gitignore"))` calls are 200, 210 (the look-alikes of the right shape) and 0 (main: one per folder, 2,000); the `.git` probe per subfolder equals main's count (GOLD) in each tree; WALK equals T-PERF-80's rules.

**T-PERF-86 A folder's listing is dropped before the walk recurses**
- Covers: Z6.4. [U] SEAM (live listings) and [OD] memory.
- Steps: a. a tree 40 deep, each level holding 5,000 names and one subfolder; b. [OD] 100 deep with 20,000 names per level, in a child process printing `PeakWorkingSetSize` growth.
- Expected: a. at most one listing is live at any time and none when the walk enters a subfolder; b. growth is bounded by one level's listing plus a stated slack, not depth times level size; on main the child shows growth scaling with depth (both printed). WALK equals main's GOLD.

**T-PERF-87 Unreadable, locked and vanishing folders**
- Covers: Z6.4. [I] `p2_2/perf_walk.rs`.
- Rows: a. a folder with list access denied by ACL ([NC] if ACLs can't be set); b. a folder removed between the parent's listing and its entry; c. replaced by a file in that gap; d. a name Win32 can't open (trailing dot or space); e. a name that is invalid UTF-16 (lone surrogate); f. a subfolder with a `.git` file or empty `.git` folder (T-P2.2-48 shapes).
- Expected: WALK, COPYOUT and any error or skip entry equal main's GOLD; no panic; the `.git` probe per subfolder unchanged.

**T-PERF-88 `prepare` copy-in output equals main on the standard rows**
- Covers: Z6.4, C1 to C5, Y2 to Y5, W6, W7. [I] `p2_2/perf_walk.rs`, R1 then the 2,000-file seeded tree.
- Steps: R1 with modified and untracked files, `.gitignore` in 3 folders in different cases, a nested repo, a link, a hard link, a secret-named file, an ignored folder; then the seeded tree with 20 modified files.
- Expected: COPYOUT equals main's GOLD (counts, bytes, every skip and its reason, tree hash); git calls equal PR 2's count for the same row; outcome `ready`.

### Z6.5 one listing per folder in a status pass

**T-PERF-89 Copy-in output equals main for spelling cases**
- Covers: Z6.5, C1, T-P2.2-24, Y14. [I] `crates/agent/tests/p2_2/perf_status.rs` (new module).
- Rows (R1 variants): a. staged `git mv foo.txt Foo.txt`; b. a plain on-disk case-only rename `foo.txt` to `FOO.txt`, unstaged; c. a case-only folder rename (`Src/` to `src/`) with files; d. a tracked file deleted from the checkout; e. a tracked file deleted plus an untracked file whose name differs only in case; f. a rename that changes case and extension; g. a non-ASCII case rename (`Ä.txt` to `ä.txt`); h. 1,000 modified files in one 2,000-entry folder; i. 20 modified over 10 folders; j. a deleted file whose parent folder is also deleted; k. a parent folder spelled differently in git and on disk.
- Expected: the copied, deleted and skipped sets and the clone's final tree (names exactly as spelled; never both or neither, T-P2.2-24 b) equal main's GOLD; COPYOUT equal.

**T-PERF-90 One listing per parent per call; no cache across calls**
- Covers: Z6.5. [U] SEAM (listings and `symlink_metadata` calls inside `parse_status`).
- Rows: a. 1,000 modified files in one folder: 1 listing, 1,000 `symlink_metadata`; b. 20 files over 10 folders: 10 listings, 20 `symlink_metadata`; c. files under two spellings of one path (`Src`, `src`): 2 listings (no case folding in the key); d. two `parse_status` calls with a rename between: each lists again and the second sees the new spelling; e. an empty status: 0 listings; f. one file at the root: 1 listing.
- Expected: counts as listed (main: one listing per file); `symlink_metadata` still runs once per file; results equal T-PERF-89's.

**T-PERF-91 A failed listing is "no names": Delete**
- Covers: Z6.5. [I] `p2_2/perf_status.rs`; [NC] where listing can't be denied.
- Rows: a. the parent folder disappears between the status and the listing; b. list access denied on the parent; c. the parent replaced by a file; d. one failed and one good folder in the same call; e. the failed listing for 100 files in one folder.
- Expected: for each file under a failed listing the outcome equals main's (`false`, so Delete, per GOLD); the other folder's files are unaffected; SEAM: a failed listing is kept, not retried per file; no panic.

**T-PERF-92 Exact keys, exact names, case-sensitive folder**
- Covers: Z6.5. [I] `p2_2/perf_status.rs`; row d [NC] (Q21).
- Rows: a. `a.txt` and `A.txt` in git, only `A.txt` on disk; b. folder `Docs` on disk, `docs` in git's output; c. a name differing only in a trailing dot or a Unicode normalisation form; d. a case-sensitive folder holding both `a.txt` and `A.txt`; e. a 255-character name.
- Expected: equal main's GOLD in every row; a case-only rename is detected (names compared exactly); in b the key is the exact parent path (two listings).

### Z6.6 large files stream through a temp file

**T-PERF-93 Sizes around 8 MiB: bytes equal the source, temp only when over**
- Covers: Z6.6, C1, C3. [I] `crates/agent/tests/p2_2/perf_copy.rs` (new module).
- Rows (an untracked file in the checkout, then `prepare`; 8 MiB = 8 × 2^20): a. 0 bytes; b. 1 byte; c. 8 MiB - 1; d. 8 MiB; e. 8 MiB + 1; f. 8 MiB + 64 KB - 1; g. 8 MiB + 64 KB; h. 8 MiB + 64 KB + 1; i. 20 MiB; j. 300 MiB; k. content with CRLF, NUL, a BOM and a partial last line; l. a sparse file with a 100 MiB hole; m. a read-only source; n. a source with an NTFS stream.
- Steps: copy; SHA-256 of the destination against the source (ORACLE); watch the clone's `.git` with a change-notification handle for `svapna-copy-*.tmp`.
- Expected: size and SHA-256 equal the source's in every row; the destination's attributes and times equal main's GOLD for the same row; a temp appears in rows e to j, l and n and never in a to d; no temp is visible after `prepare` returns; COPYOUT's counts and bytes equal main's.

**T-PERF-94 A growing or shrinking file**
- Covers: Z6.6 ("grows past 8 MiB mid-read"). [I] `p2_2/perf_copy.rs`.
- Rows: a. 8 MiB - 1 grown by a writer thread to 12 MiB during the read; b. exactly 8 MiB grown by 1 byte after the first read; c. a source growing without end (1 MiB every 10 ms) with a 3-second deadline; d. shrinking from 12 MiB to 1 MiB mid-stream; e. grows only after the copy finished; f. appended at the instant the stream reaches EOF.
- Expected: a, b, e, f: the destination holds a consistent read of the source up to the EOF the reader saw (at least the size at the start; never a mix of two versions at one offset, never padding), no error (Q17); c: the deadline path (C4, W7), not an endless loop, destination untouched; d: no panic, bytes read until EOF; no temp left in any row.

**T-PERF-95 Temp name, place and uniqueness**
- Covers: Z6.6. [I] `p2_2/perf_copy.rs`.
- Steps: three 20 MiB files in sequence, and two at once from two chats' clones, watching `.git`.
- Expected: each temp is directly in that clone's `.git` folder (not the work tree, not `.git\objects`), named `svapna-copy-` + unique part + `.tmp`; names never repeat across copies or clones; the clone's `git status` never lists it and `git add -A` does not stage it; the test can open it for reading while the copy streams.

**T-PERF-96 A locked source**
- Covers: Z6.6, C3. [I] `p2_2/perf_copy.rs`.
- Rows: a. a 1 MiB file with reads denied (share mode) throughout; b. a 20 MiB file locked from the start; c. a 20 MiB file locked after the first chunk (`LockFileEx` on the range after 1 MiB, held to the end); d. the same lock released after 500 ms; e. released at 1.8 s; f. released at 2.5 s.
- Expected: a, b, c, f: `Skipped(Locked)` with its reason after about 2 seconds (1.9 to 6 s on a loaded runner; time printed), destination untouched, no temp; d, e: the copy succeeds, destination bytes equal the source (hash; nothing doubled, the retry restarts the temp), no temp remains; a equals main's GOLD.

**T-PERF-97 Cancel mid-copy**
- Covers: Z6.6, C4. [I] `p2_2/perf_copy.rs`.
- Rows: a. cancel when the temp first appears (200 MiB source); b. before the first chunk; c. during the rename retry (T-PERF-101 a's lock); d. during a locked-read retry; e. on the last chunk; f. for an 8 MiB file (in-memory path).
- Expected: the cancelled outcome equals main's for a cancelled `prepare` (GOLD); at most 1 second from cancel to return, in the best of up to three runs; the destination is untouched (bytes, mtime, file id) or still absent; no temp; no handle on the source stays open (the test can delete the source afterwards).

**T-PERF-98 Deadline mid-copy**
- Covers: Z6.6, C4, W7. [I] `p2_2/perf_copy.rs` with a short injected deadline (Q29).
- Rows: a. the deadline passes during the stream of a 300 MiB file; b. before the first chunk; c. during a locked-read retry; d. during the rename retry.
- Expected: the copy stops at the next chunk (within 1 s); W7 applies as for a time-out on main (state `failed`, partial clone deleted, chat read-only on the picked folder, error shown); destination untouched; no temp survives (the clone's `.git` is gone with the clone); the logged `workspace timing` duration is at least the deadline.

**T-PERF-99 A read-only destination**
- Covers: Z6.6. [I] `p2_2/perf_copy.rs`.
- Rows: a. the clone holds the file with the read-only attribute and the source is 20 MiB; b. the same with 100 KB (in-memory path, GOLD); c. read-only and hidden destination; d. read-only and open by another process with share-delete; e. no destination yet.
- Expected: the destination holds the source bytes (hash); the read-only attribute of the result equals main's GOLD for the in-memory path (b) and a, c give what b gives for the same prior attributes; temp gone; the clone's other files untouched.

**T-PERF-100 A rename that fails transiently, then succeeds**
- Covers: Z6.6 (`fsops::retry(true, …)`, temp handle closed before the rename). [I] `p2_2/perf_copy.rs`.
- Rows: a. the destination held open without share-delete, released after 300 ms; b. after 1 s; c. open with share-delete (succeeds at once); d. the destination name replaced by a file at that moment; e. a fault hook failing the first two attempts (Q15).
- Expected: the rename completes once the lock is gone; destination bytes equal the source (hash); at any moment a poll every 10 ms reads either the old bytes or the new, never a mix; temp gone; in c the rename succeeds on the first attempt (the process's own temp handle was closed).

**T-PERF-101 A rename that keeps failing**
- Covers: Z6.6. [I] `p2_2/perf_copy.rs`.
- Rows: a. the destination held open without share-delete for the whole test, a 20 MiB source; b. the same with a 100 KB source (GOLD for main's write failure); c. the destination folder made read-only by ACL ([NC]); d. the destination is a non-empty folder.
- Expected: retry gives up within a bounded time (Q16; at most 10 s here); the failure is a write failure as today, with the same error kind, entry and reason text as b gives (equal main's GOLD in kind); the destination keeps its old bytes; temp removed; the clone's other files as copied; no panic.

**T-PERF-102 No temp is left behind, on any path**
- Covers: Z6.6 (drop guard). [I] `p2_2/perf_copy.rs` and [U] with SEAM hooks.
- Rows: a. success; b. `Skipped(Locked)`; c. cancel; d. deadline; e. rename gives up; f. a read error mid-stream (a range lock after the first chunk, or [M] a removable disk pulled); g. the destination folder vanishes mid-stream; h. a write error to the temp ([M] on a small VHD, else a SEAM fault); i. a panic in the chunk loop (SEAM hook) caught at the test boundary; j. the process killed between chunks (child process): the temp stays, and the next `prepare` of another chat is unaffected (Q23).
- Expected: after a to i, the clone's `.git` lists no `svapna-copy-*.tmp` and equals its list before the copy; j leaves the file and breaks nothing.

**T-PERF-103 The destination is untouched on every skip or failure**
- Covers: Z6.6, C3. [I] `p2_2/perf_copy.rs`.
- Rows: the paths of T-PERF-96 (a, b, c, f), T-PERF-97 (a, d), T-PERF-98 (a, c), T-PERF-101 (a, c), and a skip for a secret name, a reparse point in the path, a link count above 1 and a placeholder; each with an existing destination and with none.
- Expected: for an existing destination: bytes, size, mtime, attributes and file id (`nFileIndex`; proves no rename) all unchanged; for a missing one: still missing; nothing else in the folder changed; skip reason text equals main's GOLD for the same cause.

**T-PERF-104 Peak memory per copied file**
- Covers: Z6.6 (at most 8 MiB + 64 KB per file). [OD] child process (its own peak working set).
- Steps: the child copies a 1 GiB file and prints `PeakWorkingSetSize` and `PeakPagefileUsage` before and after; a second run copies 100 files of 9 MiB in a loop; a third copies one 8 MiB file.
- Expected: 1 GiB: peak commit growth at most 8 MiB + 64 KB plus a stated slack (24 MiB), time printed; 100 files: the same bound, not 100 times it; 8 MiB: at most 8 MiB + 1 plus the slack. On main the 1 GiB run grows by about 1 GiB; both go in the PR. A [U] variant with a counting allocator asserts the largest single allocation in the copy is at most 8 MiB + 1.

**T-PERF-105 `prepare` end to end with large files**
- Covers: Z6.6, C1, C5, W6. [I] `p2_2/perf_copy.rs`.
- Steps: R1 plus an untracked 20 MiB file, a tracked file modified to 12 MiB, an untracked 9 MiB file beside an ignored sibling, a tracked file modified to exactly 8 MiB and one to 8 MiB + 1; `prepare`, the baseline, then a task commit on a change.
- Expected: COPYOUT equals main's GOLD; each file's blob in the baseline commit has the hash of the source (`git hash-object`); no stray temp in `.git`; `git fsck` in the clone is clean.

### Whole PR

**T-PERF-106 No new dependency, no spec change**
- Covers: "No memchr, no new dependency, no spec line of P1.4, P2.2 or P2.4 changes". [S].
- Steps: diff `Cargo.lock` and every `Cargo.toml` against main; diff `docs/specs/p1.4-*`, `p2.2-*`, `p2.4-*`; search the diff for `memchr`.
- Expected: no dependency added or changed; those specs unchanged; no `memchr`.

**T-PERF-107 Earlier suites pass with no test edited**
- Covers: Z6 as a whole. CI.
- Steps: run `p1_4`, `p2_2`, `p2_4`, PR 0 to 2B's cases, and the non-ignored `perf_same` and `perf_tools` tests.
- Expected: all pass; the diff shows only added test files and, in `perf_tools.rs`, the probe agent's additions; no GOLD file changed.

**T-PERF-108 Search and list timing no worse (printed, loosely bounded)**
- Covers: Z6.1 to Z6.3. [OD], with a CI-safe loose version.
- Steps: best of 5 for `search` (no match, 2,000-file tree) and `list`, alternating main and PR (A, B, A, B).
- Expected: printed; CI asserts only that the PR's best of 5 is at most 1.5 times main's best of 5 (never a single-sample ratio); Paril's PC numbers go in the PR.

**T-PERF-109 Clone walk and `prepare` timing no worse (printed, loosely bounded)**
- Covers: Z6.4 to Z6.6. [OD].
- Steps: the walk on the 20,000-file tree and the `prepare` rows of Z6.0, alternating main and PR, best of 5.
- Expected: printed; CI asserts the PR's best is at most 1.5 times main's best; the 1,000-modified-in-one-folder row is expected to show Z6.5's gain (printed, not asserted).

**T-PERF-110 [M] A session on the PR build**
- Covers: Z6 as a whole. [M] by Paril.
- Steps: with the PR build, open a project holding OneDrive files, a pnpm `node_modules` and a 1 GiB untracked file; run `search`, `list`, `read_file`, start a chat (`prepare`), edit the rules file by hand and ask for an action, finish a task.
- Expected: behaviour as on main at each step; no `svapna-copy-*.tmp` in the clone's `.git` afterwards; no memory spike while the 1 GiB file is copied (Task Manager); the rules edit applies at the next action.

### Z6.7 each clone folder created once per copy-in

**T-PERF-111 Copy-in output equals main with many files in one folder and in nested new folders**
- Covers: Z6.7, C1, C5. [I] `p2_2/perf_copy.rs` (or a new `perf_dirs.rs`), GOLD from main.
- Rows (checkout changes, then `prepare`; COPYOUT compared): a. 2,000 untracked files in one new folder; b. 1,000 modified tracked files in one existing folder (T-PERF-89 h's tree); c. 100 untracked files spread over 25 new nested folders, 6 levels deep (cut from 500 over 100 on 10 Dec: git timed out on the loaded CI runner, on the 10 s read budget main also has); d. untracked files in a new folder whose name needs creation of several levels at once (`a/b/c/d/f.txt`) and, in the same copy, a sibling `a/b/g.txt`; e. a new folder holding one file, then a second file in the same folder copied later in the list (order from git status); f. a folder name differing only in case from an existing clone folder (Y14); g. a 270-character nested path; h. an empty file in a new folder; i. a mix of copies and deletes in the same folders.
- Expected: the report (counts, bytes, skips), the clone's tree with hashes, `git status` and the baseline tree equal main's GOLD in every row; no temp left.

**T-PERF-112 One `create_dir_all` per distinct parent, not per file**
- Covers: Z6.7. [U] SEAM (count and paths of `create_dir_all` calls inside one `copy_in`, Q30).
- Rows: a. row 111 a: 2,000 files, 1 call; b. row 111 b: 1,000 files in an existing folder: 1 call (the parent is seen for the first time, so it is created or confirmed once); c. row 111 c: 25 calls, one per distinct parent folder, none repeated; d. row 111 d: 2 calls (`a/b/c/d` and `a/b`), each parent once; e. a copy of 0 files: 0 calls; f. two files in the root: 1 call for the root; g. two `prepare`s of two chats in a row: the second starts again from an empty set (the count is per call, T-PERF-112 h); h. a second `prepare` of the same chat after a failed first (W7 retry) creates its folders again.
- Expected: the number of calls equals the number of distinct parents of the copied files (main: one per file); the set of paths called equals the set of distinct parents; the set is empty at the start of each `copy_in` and nothing is kept after it.

**T-PERF-113 A failed `create_dir_all` fails as today and leaves the parent unmarked**
- Covers: Z6.7. [I] `p2_2/perf_copy.rs`, SEAM fault on `create_dir_all` (Q31) and a real failure.
- Rows: a. a real failure: a file named `blocked` in the clone's work tree where a copied path needs a folder `blocked/x.txt` (the checkout holds a folder `blocked` that git status reports; the clone side is a file, via a case where tracked `blocked` is a file in the base commit and the checkout replaced it with a folder: P2.2 Y4 shape); b. an injected error on the first call for a parent and success on the second: the first file fails the prepare as a failing `create_dir_all` does on main (same state, same message class); c. an injected error for one parent while other parents are fine; d. after the failure the same parent is not treated as created (SEAM: a second file under the same parent would call `create_dir_all` again; the test checks by a hook that fails once and ends the copy at the first failure, so the observable part is the error and the unmarked set in the seam log).
- Expected: the prepare ends `failed` (W7) with the message equal in kind to main's for the same failure (GOLD for row a; rows b to d compare with an injected failure recorded on main through the same hook shape where main has no seam, so the message class and state only); the partial clone is deleted; no temp; the parent is not in the seam's marked list.

**T-PERF-114 A parent folder removed mid-copy fails the prepare**
- Covers: Z6.7 (W7), D6 in spirit. [I] `p2_2/perf_copy.rs` with the chunk hook (test-support).
- Rows: a. two untracked files in a new folder `n/`: the chunk hook for the second file removes the clone's `n/` folder (with `remove_dir_all`); b. the same with an existing (tracked) folder `src/`; c. the folder removed after its last file (no later file: the prepare is ready, nothing fails); d. the folder removed between two files of different new parents (`p/` removed while `q/` is copied: only `q/` matters, the prepare is ready); e. the folder removed and the second file is big (streamed): the temp is created in `.git` (not in the removed folder) and the rename fails; the temp is removed; f. a parent removed from outside and a later file under another new folder: still fails for the first, as W7.
- Expected: a, b, e, f: the prepare ends `failed` with a not-found (or access) message, the partial clone folder is deleted, no temp, the chat read-only on the picked folder; the folder is not recreated before the failure (SEAM: no second `create_dir_all` call for that parent); c, d: ready, output equal to a run without the removal for the paths copied. On main (GOLD for row a, hook-less variant: the removal is done by a thread after a lock-stall as T-PERF-99's `stalled_prepare`) the same removal is recreated and the prepare is ready: the difference is recorded in the PR as the intended change.

**T-PERF-115 The set does not outlive the call; copy-in still creates folders for later chats**
- Covers: Z6.7. [I] `p2_2/perf_copy.rs`.
- Steps: prepare chat 1 with files in `n/`; prepare chat 2 on the same checkout; remove chat 1's clone from outside between them; prepare chat 3 on a changed checkout.
- Expected: each prepare is ready; each clone holds `n/`; the seam counts for each prepare are equal (1 call for `n/` in each).

## PR 2C questions (each case tests the default)

- **Q15** Seams for the counters and hooks these cases name (tag-query and basic-query calls, `RuleSet::new` builds, `Arc` identity, directory listings and live listings, relative-path builds, `entry_info` calls on `.gitignore`, the walk event log, a rename and a write fault hook, a panic hook in the chunk loop). Default: test-only accessors under `cfg(any(test, feature = "test-seams"))` following the crates' existing pattern; a case whose seam is refused falls back to a process-monitor trace marked [OD].
- **Q16** The rename retry budget under `fsops::retry(true, …)`. Default: the spec gives none; cases assume it gives up within 10 seconds and succeeds when the lock goes within 1 second, and assert no exact value.
- **Q17** A file that grows or shrinks during the streamed copy: which bytes does the destination hold, and is it flagged? Default: the bytes read until the EOF the reader saw (as main's read-to-end), no error, no flag; the next status pass reports it as modified like any edited file.
- **Q18** `EntryInfo.size` for folders and reparse points. Default: the struct's size field as the OS gives it, used only for regular files; no case relies on it for others.
- **Q19** Simulating G8's attributes. Default: FILE_ATTRIBUTE_OFFLINE is set with `SetFileAttributes`; recall-on-data-access can't be set without a cloud provider, so only T-PERF-73 [M] covers it.
- **Q20** NTFS upcase look-alikes depend on the volume's `$UpCase` table. Default: T-PERF-81 probes the test volume first; the GOLD records which look-alikes folded on the recording machine and the case compares only those where both machines agree.
- **Q21** Case-sensitive folders need `fsutil file setCaseSensitiveInfo` (WSL optional feature, often admin). Default: [NC], skipped with a printed reason on the runner, run on Paril's PC.
- **Q22** Symlinks need Developer Mode or elevation. Default: symlink rows are [NC] and skip with a reason; junctions and hard links run everywhere.
- **Q23** A `svapna-copy-*.tmp` left by a killed process. Default: nothing sweeps it (the spec has no sweep); a later copy uses another name and is unaffected; it goes with the clone on discard.
- **Q24** A disk-full error while writing the temp. Default: fails as a write fails today, temp removed; tested only by [M] on a small VHD (T-PERF-102 h).
- **Q25** The threshold: a file of exactly 8 MiB is written in memory and 8 MiB + 1 is streamed? Default: yes (the read takes at most 8 MiB + 1 bytes), as T-PERF-93 d and e assume.
- **Q26** Error text containing paths in GOLD comparisons. Default: compared with the clone and checkout roots replaced by placeholders, as the P2.2 harness does.
- **Q27** Does Z6.5's cache cover concurrent calls (two chats)? Default: each `parse_status` call has its own cache; concurrent calls list separately (T-PERF-90 d).
- **Q28** What "walk output" is for the equality cases. Default: WALK as defined above, plus COPYOUT.
- **Q29** A way to set a short copy deadline (C4's 10 minutes) in a test. Default: a test-settable deadline or clock on the prepare options, as 2B uses an injected clock; without it T-PERF-98 becomes [OD] with a hook.

### Answers to Q15 to Q29 (10 Dec, engineering defaults, on Paril's veto list in the PR)

Defaults stand, with these changes. Q15: seams follow the crates' existing `test-support` feature pattern (as 2B did), never in a default build. Q16: the rename uses `fsops::retry(true, …)`'s existing budget; tests assert success when the lock clears well inside it and the write-failure outcome when it never clears, not an exact time. Q29: a copy deadline settable only through the test-support feature; no new user setting. 108 and 109 are [OD] only (no CI timing gate; noisy runners have no main baseline to compare against).
- **Q30** A seam counting and listing the `create_dir_all` calls of one `copy_in` and its marked parents. Default: `svapna_agent::seams::take_dir_creates() -> Vec<PathBuf>` (the calls in order) and `take_marked_dirs()`, thread-local, behind `test-support`.
- **Q31** A fault hook that makes a `create_dir_all` call fail. Default: `seams::set_dir_create_fault(Option<Box<dyn FnMut(&Path) -> Option<io::Error>>>)`, called before each real call.
- **Q32** Is the parent marked when the folder already exists (the call succeeds)? Default: yes, any success marks it; so an existing parent costs one call per `copy_in`.
- **Q33** Are deletes (tracked files missing from the checkout) part of the set? Default: no, they create nothing; only copied files' parents are called.

## PR 2D (Z7)

Test agent, 23 Dec. Written from `docs/specs/perf-speed.md` "PR 2D (#248)" (Z7.1 to Z7.9 and its "Test agent covers" line), Z2.1 to Z2.4 and Z2.9, P2.2 (W1 to W7, C1 to C6, N1, G1 to G9, Y6, Y8, Y12) and O2 (I1, I4, I6, I12). Only test files under `crates/*/tests` were read, no file under `crates/*/src`. Ids T-PERF-116 to T-PERF-135. Questions are at the end (Q34 onward); each case tests the default. Facts marked "probed" were seen on git 2.45.2.windows.1 with plain git commands. Nothing was built.

Extra conventions for this section:

- **Target:** all cases go in a new module `crates/agent/tests/perf_same/z7.rs` unless the case says otherwise. It reuses `Case`, `run`, `Scrub`, `same`, `count` and the P2.2 `Lab`.
- **LAYOUT** = a fake Git for Windows install inside the lab: `Git\cmd\git.exe`, and `Git\ucrt64\bin\git.exe` or `Git\mingw64\bin\git.exe` or both. Each is a copy of the P2.2 spy with its own `spy.json` (`name` = `cmd`, `ucrt64` or `mingw64`) and one shared log. `cmd` runs the real launcher, the others run the real git behind it (found as `real_inner` does in the M1 lab). `WorkspaceEnv.git` is `Git\cmd\git.exe`. The layout has no other git programs, so the inner copies' `env` key gives the real git the real install's folders on `PATH` (probed: without them the fetch can't find `git-upload-pack`). The log still holds the environment svapna gave. No junction into the real install is ever made.
- **Hermetic:** the spies' `env` key sets `GIT_CONFIG_NOSYSTEM=1` and points `HOME` and `XDG_CONFIG_HOME` at a lab folder whose `.gitconfig` is the user's file. `GIT_CONFIG_GLOBAL` is not set, because the spy would set it for svapna's neutral calls too and undo their `NUL`, so the trust rows would prove nothing. T-PERF-134 keeps `hermetic_spy`'s environment, which its fixtures were recorded with.
- **Names:** `z7_gold_*` tests record on the base commit, `z7_new_*` tests pass only with the change, `z7_any_*` tests pass with and without it. In a `z7_gold_*` test the SPY checks that need the change are off while recording.
- **OUT** = the digest of one prepare: the scrubbed record (state, reason, message, base, branch, start folder, identity, report), and for a clone its COPYOUT, `ls-files -s`, refs, `HEAD`, config and `info/exclude`. In a `failed` row git's own error text is left out. The checkout's SNAP is equal before and after, except for what a hook of the row changed.
- **GOLD** = OUT recorded with `SVAPNA_PERF_RECORD=1` on the commit this PR branches from, as `tests/fixtures/perf/z7-*.json`. On that commit LAYOUT runs `cmd`, on the PR the git behind it, so each GOLD row also proves the two gits agree. ORACLE is used where the test can work the value out itself.
- **CHILD** = the test starts its own binary again (`--exact`, an `#[ignore]` entry, as O2's `o2_env_child`) with a chosen environment, because the environment of a test process with threads must not be changed. The child gets `USERPROFILE`, `HOMEDRIVE`, `HOMEPATH`, `HOME` and `TEMP` inside the lab and no `XDG_CONFIG_HOME`.
- **[real]** needs the real Git for Windows, **[spy]** needs only the spy's own answers. LAYOUT cases are [real] through the spy.
- Fixtures over 20 files are built with one `git fast-import`. The whole section should add under a minute to the run; this is printed, not asserted. No case asserts a time, except that a wait for an event gives up after 30 s.

### Z7.1 and Z7.2 joined reads

**T-PERF-116 The first `rev-parse` with the top folder keeps every reason**
- Covers: Z7.1, N1, Y7, T1, T3. [I] [real], LAYOUT.
- Rows: a. a bare repo; b. `.git` itself, `.git\hooks`, and `.GIT`; c. a plain folder, no repo; d. a `.git` file naming a missing folder; e. `core.worktree` set to another folder, to a subfolder of the repo, to the repo itself, and to a missing drive path; f. `core.bare = true` in a normal repo; g. `safe.bareRepository = explicit` in the global file, on a bare repo; h. another owner (`GIT_TEST_ASSUME_DIFFERENT_OWNER=1` in the spy's `env`, skipped with a reason if this git ignores it); i. the first `rev-parse` answered with exit 128 and no output; j. the same call with exit 1; k. a subfolder pick, a pick in another letter case, and a path with spaces and non-ASCII characters; l. a linked worktree.
- Expected: OUT equals GOLD in every row. Named: a, b, f and the first two of e are `unsupportedRepo`; c is `notGit`; h, i and j are `gitRefused`; e's repo itself, k and l are `ready` with today's checkout and start folder. SPY: one `rev-parse` asks for bare, git folder, work tree and top folder, with `--show-toplevel` last, and no other call asks `--show-toplevel`. A refused row makes no clone folder. d has no GOLD: git 2.56 changed its message for it from "not a git repository" to "gitfile does not point to a valid repository", so it is `notGit` when the git in use says the former, else `gitRefused`, as on main.

**T-PERF-117 Base commit, format and branch from one call**
- Covers: Z7.2, Z2.4, W4, W5, B1. [I] [real], LAYOUT.
- Rows: a. branch `main`; b. branch `main` and a tag `main`; c. a branch named `heads/main`, beside `main` and alone; d. `main` with a stray `refs/main`; e. `fünf/ß`; f. detached; g. detached with a tag `HEAD`; h. a repo with no commits; i. h with a file named `HEAD^{commit}`; j. an unborn branch in a repo with other branches; k. on a branch named `HEAD` (made with `symbolic-ref`, since `git branch` refuses it); l. on `main` with another branch named `HEAD`, and one named `head` (probed: a loose `head` makes the call print two lines on NTFS); m. on an unborn branch `none` with a tag or branch `HEAD` that names a commit; n. `HEAD` on `refs/foo/bar`; o. SHA-256: on a branch, detached, unborn; p. `HEAD` detached at an id that isn't in the repo, and a branch naming one; q. the joined call answered by the spy with exit 0 and: three lines, five lines, nothing, `sha512` as line 1, a 39-digit or 41-digit id, a 40-digit id with `sha256`, an id with a letter `g`, an empty line 3 or 4, a line 3 that is `main`, `refs/heads/`, `refs/heads/HEAD` or `refs/tags/HEAD`, and `HEAD` in only one of lines 3 and 4.
- Expected: OUT equals GOLD in rows a to p. ORACLE: `sourceBranch` is what `git symbolic-ref -q --short HEAD` gives (null when it gives nothing), and the base commit is what `rev-parse -q --verify HEAD^{commit}` gives. So b is `heads/main` as today, c beside `main` is `heads/heads/main`, and m keeps the branch `none`. SPY: the joined call runs once in every row. In g to n, p, SHA-256 unborn and q the two calls of Z2.4 follow it, once each, and their answer is used; in the other rows they don't run; every q row ends `ready` with OUT as in row a.

**T-PERF-118 The checks keep their order, and nothing is read before the partial check**
- Covers: PR 2D's opening rule, Y6, Y8, N1, G2. [I] [real], LAYOUT.
- Rows, by cause: a. shallow; b. partial (promisor settings, no network); c. shallow and mid-merge; d. mid-merge and `filter=lfs`; e. a committed submodule and `filter=lfs`; f. trusted only through `safe.directory`, and shallow; g. git too old, on a bare repo; h. an unmerged index with no `MERGE_HEAD`; i. a staged submodule entry not in the base commit; j. a clean repo.
- Expected: OUT equals GOLD, so the same reason wins in each two-cause row; h is `midOperation`; i is `ready` and lists the skipped entry. SPY: in a and b no call names `HEAD^{commit}`, and there is no `cat-file`, `ls-tree`, `status` or `fetch`. In j Z7.1's and Z7.2's calls carry no `GIT_CONFIG_NOSYSTEM` (the user's config), the trust check of Y6 is still its own call with it, and no `config` read moved into a neutral call. Every call sets `GIT_NO_LAZY_FETCH=1`.

### Z7.8 counts

**T-PERF-119 Git calls per operation**
- Covers: Z7.8, Z2.1, Z2.9, Z0.2. [I] [real], LAYOUT.
- Rows, `prepare`: a. a clean small repo; b. one file changed and one untracked, and apart from it one changed and one deleted (a deletion makes one more call, `update-index --force-remove`); c. clean, with a branch named `HEAD` (Z7.2's fallback); d. clean, with one extra ref in the copy (T-PERF-120 a); e. clean, with one ignored file copied; f. a repo with no commits and no files. Then in b: `commit_task`, `discard_task`, `bring_back`, and the check before a delete (`check_unbrought`). On a's repo also `clone_check`, the check before onboarding.
- Expected: a is 17 and b is 25, or 26 with the deletion (23, 29 and 30 on the base commit). The other rows follow from the count recorded on the base commit for the same row, less 1 for Z7.1, 1 for Z7.2, 2 for Z7.3 and 2 for Z7.4: a fallback adds 1 instead of saving 1 (c is 19), a deleted ref saves 1 in Z7.3 instead of 2 (d), and e saves nothing in Z7.4. f is at most today's. `commit_task` and `discard_task` equal today's; `bring_back` and `clone_check` make two fewer than today, so `bring_back` is 16 (18 again since issue 304 and catch-up B7); `check_unbrought` is at most today's (Q36). Each operation runs `--version` once, first. The timing line's `git_calls` equals SPY's in every row. The calls are printed when a count is wrong.

### Z7.3 refs of the copy

**T-PERF-120 Extra refs go, and svapna's branch must be right**
- Covers: Z7.3, W3, M2. [I] [real], LAYOUT. A spy hook after `fetch` writes into the clone's `.git` (its path is known: `svwt\<short>`).
- Rows: a. one extra tag; b. another branch, a note, a remote-tracking ref and a tag naming a tag object, together; c. an extra ref in `packed-refs`; d. an extra ref that a second hook writes again after its delete; e. svapna's branch file removed; f. it names another commit the clone holds; g. it names a tree; h. it names a blob; i. no extra ref.
- Expected: a to c are `ready`, SHAPE (P2.2) holds, and svapna's branch is the only ref. d equals GOLD. e to h are `failed` with "the checkout's HEAD moved while it was copied" in the message, no baseline is recorded and the clone folder is gone. SPY: `for-each-ref` runs twice in a to d, once in e to i; its format asks for object id, type and name; no call reads the fetched tip on its own.

**T-PERF-121 `HEAD` moves while the copy is made**
- Covers: Z7.3, Z2.4 (the later re-read stays), W3, W7. [I] [real], LAYOUT with R1. A hook after the clone's `init` acts before the fetch; a hook after `fetch` acts before the status.
- Rows, at each of the two points: a. the branch goes back one commit; b. it goes forward one commit; c. `HEAD` switches to a branch at another commit; d. `HEAD` switches to a branch at the same commit; e. `HEAD` becomes unborn.
- Expected: OUT equals GOLD in all ten rows. Named: before the fetch, a, b and c are `failed` with "the checkout's HEAD moved while it was copied", and e is `failed`. In every row the state is `ready` only when the clone's base is the recorded base commit. A `failed` row leaves no clone folder, and the next `prepare` with no hook is `ready` at the new commit.

### Z7.4 the index

**T-PERF-122 After a clean copy the index is right and later edits are seen**
- Covers: Z7.4, G9, K1, C6, M6. [I] [real], LAYOUT.
- Rows (clean checkouts): a. LF files; b. `core.autocrlf = true` with LF and CRLF blobs; c. SHA-256; d. detached; e. 150 files (T-PERF-131's, so written by workers).
- Steps: `prepare`; check the index; edit two files at once with no sleep, both to the same size, one with its old last-write time put back; `commit_task`; `commit_task` again with no change.
- Expected: after `prepare`, `read-tree` ran once (the checkout) and `update-index --refresh` never. The test's own `diff-files --quiet` on the clone, run without a refresh, exits 0, `status --porcelain` is empty, `ls-files -s` equals the base tree, no `index.lock` is left, and svapna's own index (the one file under svapna home that starts with `DIRC`) is byte-equal to the clone's. `git status` in the clone shows the edit with the new time. The first commit holds both edits with the right blobs; the second makes no commit. The agent's staging in the clone still changes nothing (T-P2.2-52 on this path).

**T-PERF-123 In every other case both index calls run**
- Covers: Z7.4, C1 to C5, O2 I1, I4, I6, I12. [I] [real], LAYOUT, `prepare_clone` with a `copyIgnored` list.
- Rows: a. copy-in copies only; b. it deletes only; c. it only skips (an untracked secret-named file, a hard link); d. the ignored copy writes one ignored file; e. a list that matches nothing; f. a list whose only match is skipped (a hard link); g. `local.cfg` is in the base commit and in `.gitignore`, the user ran `git rm --cached` on it and changed it, and the list names it; h. the same file, clean, and a hook after `status` puts in place a saved index without `local.cfg` and new content; i. an item of two files whose second one fails (`set_ignored_copy_fault`), so the first is taken out again.
- Expected: `read-tree --reset` (without `-u`) and `update-index --refresh` run in a, b, d, g and i, and not in c, e, f and h. OUT equals GOLD in a to h, the next `commit_task` included, and the two indexes are byte-equal in every row. In g the clone's `local.cfg` has the user's bytes. In h it is skipped as `notIgnored` and keeps the base's bytes: the ignored copy never writes over a file the clone's own base holds, so a row where it does can't be made. In i the item is listed as `ioError` and nothing of it is left. In c, e, f and h the baseline is the base commit.

### Z7.5 and Z7.6 the git behind the launcher

**T-PERF-124 Which git each operation starts**
- Covers: Z7.5, Z2.1, G1. [I] [spy] for a to h, answers only as far as `--version` and `notGit`; [real] for i.
- Rows, on a plain folder: a. `ucrt64` and `mingw64`; b. `ucrt64` only; c. `mingw64` only; d. neither; e. `ucrt64\bin` exists without `git.exe`, with `mingw64`; f. `ucrt64\bin\git.exe` is a folder, with `mingw64`; g. the located git is `Git\bin\git.exe` or in a folder of another name, with `mingw64` beside it; h. the located path is spelled `CMD\GIT.EXE`. i. on a repo, in layout c: `clone_check`, `prepare`, `commit_task`, `discard_task`, `bring_back`, `check_unbrought`, `take_tree`, `review_diff`, then `init_repo` on a plain folder, then `ProjectResolver::resolve` and `ShellLocatorInputs::detect` on the same located git.
- Expected: every call of a, b and h (with both folders) is logged by `ucrt64`, of c, e and f by `mingw64`, of d and g by the located git; `--version` included. In i every workspace call is logged by `mingw64` and none by `cmd`, while the project probe and shell detection are logged by `cmd` only, with no `MSYSTEM` and no folder added to `PATH`. T-M1-08 passes unedited (Checkout mode keeps the located git). `risky_paths` is private to the crate, so no test here calls it by itself.

**T-PERF-125 The version that counts is that of the git in use**
- Covers: Z7.5, Z2.1, G8, Y14 on Q38. [I] [spy], and [real] for e.
- Rows: a. the inner git says 2.44.0, the launcher 2.46.0; b. the inner git says 2.46.0, the launcher 2.44.0; c. the inner git's `--version` fails, or says `banana`; d. the inner `git.exe` is an empty file that can't start; e. after a clone was made, the inner git says 2.44.0: `commit_task`, `discard_task`, `bring_back`.
- Expected: a is `gitTooOld` after one call, and the record names 2.44.0; b goes on, and the record names the inner git's version; c and d are refused with the reason T-P2.2-48 accepts for the same answer, and the launcher is not tried instead (Q37); e: each refuses after one call and the workspace isn't `damaged`. `cmd` has no call in any row.

**T-PERF-126 One runner per operation, none kept: Git upgraded between and during operations**
- Covers: Z7.5, Z7.6, Z2.1. [I] [real], LAYOUT with `mingw64`, and `ucrt64\bin` holding only its `spy.json`.
- Steps: 1. `prepare`, with a hook after `init` that copies `git.exe` into `ucrt64\bin`; 2. `commit_task`; 3. remove both inner `git.exe` files, then `discard_task`; 4. put `mingw64`'s back, then `commit_task` and `bring_back`, with hooks after `bring_back`'s first `rev-parse`, `cat-file` and `config` that copy `ucrt64`'s in again.
- Expected: all calls of 1 are `mingw64` with `MSYSTEM=MINGW64`, also after the copy; all of 2 are `ucrt64` with `UCRT64`; all of 3 are `cmd` with `MSYSTEM` and `PATH` as inherited; all of 4 are `mingw64`, `bring_back`'s re-check of the checkout included. Each operation has one `--version`, first, by the same git as its other calls. Results are those of the same steps with one git throughout.

**T-PERF-127 Exactly this environment is added**
- Covers: Z7.6, G1, G3, P2.2-A11. [I] [spy], CHILD, `--version` and one refused read are enough. The spy logs `MSYSTEM`, `PATH` and the names of all variables only when `spy.json` asks for it.
- Rows: a. `ucrt64`, a normal `PATH`; b. `mingw64`; c. `MSYSTEM=MSYS` inherited, with `ucrt64`; d. `PATH` unset, and `PATH` empty; e. the variable spelled `Path`; f. the layout with no inner git, `MSYSTEM` unset, then inherited; g. `GIT_DIR`, `GIT_CONFIG_PARAMETERS`, `GIT_EXEC_PATH` and `GIT_SSH` inherited.
- Expected: in a to c `MSYSTEM` is `UCRT64` or `MINGW64` by folder, and `PATH` is exactly `<install>\<folder>\bin;<install>\usr\bin;<inherited>`. d: the two folders alone, with no empty entry (Q39). e: one `PATH` variable, not two. The set of names equals that of the same row with no inner git plus `MSYSTEM`: no `EXEPATH`, `PLINK_PROTOCOL`, `TERM` or `HOME` appears that wasn't inherited. f: `MSYSTEM` and `PATH` as inherited. g: no inherited `GIT_*` reaches git in either layout. The rules hold for every call, `--version` too.

**T-PERF-128 The real install works whatever svapna inherited**
- Covers: Z7.5, Z7.6, Z7.9. [I] [real], CHILD, the located git as it is, no spy. The fixture sets identity and line endings in the repo, so the machine's config can't change the result. Prints both paths and versions; fails if no git is found behind a launcher in `cmd`.
- Rows: a. `MSYSTEM=MINGW64` inherited, `PATH` only `System32`: `prepare` with a changed file, `commit_task`, `discard_task`, `bring_back`; b. the same with `MSYSTEM=MSYS`, `prepare` only; c. no `MSYSTEM`, a decoy `sh.exe` in `<HOME>\bin`; d. a decoy `sh.exe` in a folder that is first on the inherited `PATH`. The decoy is a program that writes a marker and exits 0.
- Expected: every operation succeeds with OUT equal to the same steps in a child with an ordinary environment. No marker is written. Printed only: whether the inner git, started by the test with row a's and c's environment and no help, fails the fetch (it does on 2.45.2).

**T-PERF-129 Both gits read the same global config**
- Covers: Z7.6, G2, Y6, W4, K3. [I] [real], CHILD, LAYOUT with and without the inner git, no `GIT_CONFIG_GLOBAL`, `global_excludes` none.
- Setup: three lab folders with a `.gitconfig` of their own (name, email, `core.autocrlf`, `core.excludesFile`, `safe.directory`): H for `HOME`, D for `HOMEDRIVE` and `HOMEPATH`, U for `USERPROFILE`.
- Rows: `HOME` a. set to H; b. unset; c. empty; d. unset, and no `HOMEDRIVE` and `HOMEPATH`. In each: a normal repo, a repo of another owner that the file lists in `safe.directory`, and one it doesn't list.
- Expected: in each row the two layouts give the same OUT: identity, the clone's `autocrlf`, which files count as ignored, and `safeDirectoryOnly` for the listed repo and `gitRefused` for the other. a uses H's values. The owner rows skip with a reason if this git ignores `GIT_TEST_ASSUME_DIFFERENT_OWNER`. One child per row, so four children.

**T-PERF-130 Every rule for svapna's git calls holds on the inner git**
- Covers: G1 to G6, Y12, M1, M3, W4, Z7.7 (one call). [I] [real], LAYOUT, R1 with U.
- Setup: markers planted as a global hook, alias, `fsmonitor`, filter driver and credential helper, and as hooks in the checkout; the global file also sets `checkout.workers = 7`.
- Steps: `prepare`, `commit_task`, `discard_task`, `bring_back`.
- Expected: T-P2.2-43's checks pass for every call of all four (fixed overrides, cleaned environment, explicit git dir, neutral config in the clone, working folder outside the workspace). No marker is written. The checkout, its `.git` included, is byte-identical after the first three. `checkout.workers` appears in exactly one call of the whole run: `prepare`'s `read-tree --reset -u HEAD`, as the pair `-c checkout.workers=4`. The clone's config holds W4's keys only.

### Z7.7 checkout workers

**T-PERF-131 A four-worker copy equals a one-worker copy**
- Covers: Z7.7, W3, W4. [I] [real], LAYOUT. The one-worker copy is a second `prepare` through a spy that changes `checkout.workers=4` to `=1` in the arguments before it runs git.
- Rows, 150 files in 5 folders: a. `core.autocrlf = true`, LF, CRLF and mixed blobs; b. SHA-256, `autocrlf = false`; c. `* text=auto eol=crlf`, with an empty file, a binary file, an executable entry, a symlink entry, a non-ASCII name and a path over 260 characters.
- Expected: both copies hold the same paths, spellings and bytes, `ls-files -s`, attributes, status and OUT. In a the bytes equal the checkout's. `GIT_TRACE2_EVENT`, set through the spy's `env`, shows four `checkout--worker` processes in the first copy and none in the second, so the case can't pass without workers.

**T-PERF-132 Paths that differ only by case: no workers, same winner**
- Covers: Z7.7. [I] [real], LAYOUT. Trees are written by `fast-import`; the checkout's index marks the twins `assume-unchanged`, so copy-in doesn't cover up which twin won. ORACLE: the test's own one-worker checkout of the same commit with W4's config.
- Rows: a. 200 files with 12 pairs in one folder; b. `Dir/x` and `dir/x`; c. `A/b` and `a/B`; d. three spellings of one name; e. `É.txt` and `é.txt`, and `Ж` and `ж` (first checked that this volume folds them); f. `Dir/x` and `dir/y`; g. `a/x` and `b/X`; h. one pair in a SHA-256 repo; i. a file and a folder: `a` and `A/b`, `A` and `a/b` (both sort orders), and `d/a` and `D/A/b`. b to i are small repos.
- Expected: in a to e, h and i the call has no `checkout.workers`, and paths, spellings and bytes equal ORACLE. In f and g the option is there and the copy equals ORACLE. The count stays 17 when copy-in has nothing to do: finding the pairs starts no git.

**T-PERF-133 A cancel or a failure during the checkout leaves nothing behind**
- Covers: Z7.7, G1, W7, X1. [I] [spy] for a, [real] for b and c, LAYOUT.
- Rows: a. the spy hangs in `read-tree` with a child of its own, then the token is cancelled; b. a real checkout of 1,500 small files, cancelled when the trace file shows the first `checkout--worker` start; c. the checkout call exits 128.
- Expected: a and b return `Cancelled`; within the wait none of these is still a running `git.exe`: the hung git and its child, and in b every process id in the trace's session ids. The clone folder is gone. c is `failed` with one attempt counted and no clone folder. In each row a new `prepare` of the same chat is `ready` with every file.

### Whole PR

**T-PERF-134 The recorded digests of PR 2 stay equal**
- Covers: "every outcome equals today's" for a whole chat. [I] [real].
- Steps: run T-PERF-22, 25 and 26's rows once more with the LAYOUT in place of the bare spy: 22a, 22d (three rows), 22f, 22i (two rows), 22j, 22m, 25a, 25b-gitlink, 26c and 26e.
- Expected: each digest equals the existing `22*`, `25*` and `26*` fixtures, which this PR doesn't edit. So commits, patch ids, changed lists, flags, bring-back records and the checkout's files are the same through the inner git.

**T-PERF-135 Earlier suites pass on the git behind the launcher**
- Covers: Z7.9. CI, and [M] for 2.45.2.
- Steps: run `p2_2`, `p2_8` and `o3` (agent and daemon), then all other suites. T-PERF-128 prints which git ran. On CI this is CI's version. On Paril's PC it is 2.45.2 today (Q42); the version and result go in the PR.
- Expected: `p2_2`, `p2_8` and `o3` pass with no test edited. The only edits to earlier tests are the pinned counts in Q41. No fixture file of an earlier PR changes, no dependency is added. If a target fails on the inner git on either version, Z7.5 and Z7.6 are left out, T-PERF-124 to 129 go with them, and the others run on the located git.

## PR 2D questions (each case tests the default)

- **Q34** Z7.2, "line 3 is the branch", is not always true. Probed on 2.45.2: with a tag `main` (or a stray `refs/main`) the branch `main` prints as `heads/main`, and so does a branch really named `heads/main`, so the line can't tell them apart. `HEAD` on `refs/foo/bar` prints `foo/bar`. Default: the recorded branch is today's in every case (T-PERF-117 b, c, d, n). A fix that keeps one call: ask `--symbolic-full-name HEAD` instead of `--abbrev-ref=loose HEAD`, and count the answer only when line 3 is `refs/heads/<name>` or exactly `HEAD`.
- **Q35** An unborn `HEAD` in a repo that has a branch or tag named `HEAD`: the joined call exits 0 with three valid lines and `HEAD`, which Z7.2 reads as detached, while today's record names the unborn branch. Default: as today (T-PERF-117 m). The fix in Q34 covers it if `refs/heads/HEAD` is also not counted: line 3 is then `refs/heads/HEAD` or `refs/tags/HEAD`.
- **Q36** Z7.8 gives no number for `bring_back`, and "`clone_check`" in the covers line is named in no spec or test. Default: `bring_back` is below 18, `clone_check` means the check before a delete (`check_unbrought`) and is at most today's. The spec should state both numbers; the case then pins them.
- **Q37** The inner git is there but its `--version` fails. M1 G9 falls back to the located git; Z2.1 says an unreadable version refuses. Default: refuse, no fallback (T-PERF-125 c, d).
- **Q38** Z7.5 lists copy, commit, discard and bring back. Do `init_repo`, `check_unbrought`, `take_tree` and `review_diff` also use the inner git? Default: yes, everything that makes its runner from `WorkspaceEnv` does (T-PERF-124 i).
- **Q39** No inherited `PATH`, or an empty one. Default: the two folders alone, with no trailing `;`, because an empty entry can mean the current folder (T-PERF-127 d).
- **Q40** How "differ only by case" is compared. Default: at least every pair the volume folds, non-ASCII and folder names included; a pair that is wrongly taken as a twin only costs time (T-PERF-132 b to e).
- **Q41** Earlier tests that pin counts this PR changes: T-PERF-24 (one `--show-object-format` call on an unborn `HEAD`, now two) and T-PERF-29 (`for-each-ref` twice in `prepare`, now once; `bring_back` 18). Default: only those numbers are edited, no digest.
- **Q42** CI has one git version. Default: the 2.45.2 run of Z7.9 is done by hand on Paril's PC and written in the PR.
- **Q43** Z7.4, "the ignored copy wrote nothing": an item written and then removed whole (it grew past a cap, or an I/O error). Default: that counts as written, so both calls run. A seam for it exists already (`set_ignored_copy_fault`), so T-PERF-123 i tests it.
- **Q44** Additions to the P2.2 spy (test code only): `name` and `pid` in the log, the environment of T-PERF-127 on request, an argument replacement (T-PERF-131), and a marker when it runs as `sh.exe` (T-PERF-128). Default: all are off unless `spy.json` asks, so earlier cases log what they log now.

### Answers to Q34 to Q44 (23 Dec, engineering defaults, on Paril's veto list in the PR)

- **Q34, Q35** Both were errors in the spec. Z7.2 now asks for the full name and the short one in the same call and counts four lines. Tried by hand on 2.45.2 in 14 states: the branch equals `symbolic-ref -q --short HEAD` in each, or the two calls run. T-PERF-117 needs two corrections to match: the oracle for `sourceBranch` is `symbolic-ref -q --short HEAD`, so row b stays `heads/main` as today and row c is `heads/heads/main` for a branch `heads/main` beside `main`, else what that command prints; the two calls follow in g to n and p, and q's wrong answers are three and five lines.
- **Q36** `bring_back` is 16. `clone_check` is the function onboarding calls (O7 G2), not `check_unbrought`: two fewer than on the base commit. `check_unbrought` is at most today's.
- **Q37** Refuse. The launcher would start the same broken git.
- **Q38** Yes, everything that makes its runner from `WorkspaceEnv`, `clone_check` and `risky_paths` included.
- **Q39, Q40, Q42, Q43, Q44** The defaults.
- **Q41** Only those numbers change.

## The slowest git call (issue 362)

Test agent, 27 Dec. Written from Z0.1 to Z0.3 and issue 362, before the change was read. SLOW(sub) = SPY makes the first call of `sub` sleep 4 s, far above every other call; its `sleep` hook action is new. A case never compares two times it didn't set: it checks the name, `slowest_git_ms` >= the time set, and `slowest_git_ms` <= `duration_ms`.

**T-PERF-136 The line names the call that took longest**
- Covers: Z0.2. [I] `perf_log`; e in `crates/store/tests/m1_git/slowest.rs`.
- Rows: a. `prepare`, SLOW(`fetch`), then SLOW(`init`), which has a `-c` pair before its subcommand. b. `commit_task`, SLOW(`commit-tree`). c. `bring_back`, SLOW(`apply`). d. the staging of a check (`take_tree`, the operation of issue 362), SLOW(`write-tree`). e. two slow calls in one piece of work, 1 s and then 4 s, and the same two the other way round.
- Expected: `slowest_git` is the slow subcommand alone, `slowest_git_ms` >= 4,000 and <= `duration_ms`; `git_calls` and `outcome` as without the delay. e: the 4 s call in both orders.

**T-PERF-137 A call that fails counts too**
- Covers: Z0.2. [I] `perf_log`: a and c in `perf137`, b and d in T-PERF-03's test.
- Rows: a. SLOW(`fetch`) that then exits 1. b. SPY `hang: rev-parse` until the 10 s timeout. c. SPY `hang: init`, cancelled 4 s after it hung. d. git set to a missing exe, so nothing starts.
- Expected: a to c name the call; b `slowest_git_ms` >= 10,000; c >= 4,000. d: `slowest_git` is `--version`, `slowest_git_ms` is there and <= `duration_ms`.

**T-PERF-138 A slow call on a helper thread is the operation's**
- Covers: Z0.2. [I] `m1_git/slowest.rs`, on `slowest_in` and `beside`, which are public.
- Rows: a. the slow call is on the helper thread, the quick one on the main thread. b. the other way round. c. on a helper's own helper.
- Expected: the slow call is named in each row, and `starts` counts every thread's.

**T-PERF-139 Each operation has its own slowest call**
- Covers: Z0.2. [I] `m1_git/slowest.rs`; b also in `perf137` for the line.
- Rows, on one thread: a. an operation with a slow call, then one with quick calls only. b. an operation with a slow call, then one that makes no git call.
- Expected: a: the second names its own call. b: the second has `git_calls` 0 and both `slowest` fields null.

**T-PERF-140 Only a plain subcommand is written**
- Covers: Z0.1 to Z0.3. [I] `m1_git/slowest.rs` for the name, `perf_log` for the lines.
- Rows: a. `add`, `--version`, `cat-file`. b. a name with a capital, digit, space, `\`, `/`, `:`, `.`, `=`, a non-ASCII letter, or no argument. c. T-PERF-05's lines. d. `project probe timing`. e. `-c` and a pair before the subcommand.
- Expected: a: as is. b: `other`. c: `slowest_git` is made of a to z and `-`, so no config value, path or argument passed before or after the subcommand is in it. d: KEYS as T-PERF-04, no `slowest` field. e: the subcommand.
