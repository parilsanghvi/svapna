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

**T-PERF-35 Nothing written in the repo**
- Covers: Z3.6, N1. [I] same module.
- Expected: for rows a, b, d, h and 32 a, SNAP (P2.2 `snap`) of the repo, its `.git` and the worktree's git dir are equal before and after the probe, last-write times included; no `index.lock` ever appears (polled during the probe).

## Questions (each case tests the default)

- **Q1** A seam for the git that runs `--exec-path` (and for the registry values), so a test can supply SPY. Default: `ShellLocatorInputs` gains the git path or a lazy exec-path source; `from_system` fills it.
- **Q2** A fault seam for assign and resume failures in `spawn_in_job`. Default: a test-only hook; if the caller passes the job, row 12 a uses the process-limit job.
- **Q3** `bring_back` held or nothing to bring: `ok` or `error`? Default `ok`; `error` only when the operation returns an error.
- **Q4** A missing git exe: is the failed start one `git_calls`? Default: yes, one per attempt.
- **Q5** 16 c: main's outcome is recorded as GOLD first; the PR must match it.
