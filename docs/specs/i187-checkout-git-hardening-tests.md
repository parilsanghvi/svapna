# I187 hardening the daemon's git calls in a user's checkout: test cases (written from the spec, before any code)

Test agent, 18 Dec. Source: `docs/specs/i187-checkout-git-hardening.md` on branch `claude/project-thread-axxeo8-i187t` at 61de4e2 (first written against fdfbf9f; worktree `E:\svapna-scratch\v2-i187t`), with its "Settled by the reviewer" items 1 to 3, the fixes listed under them, and "Test agent's questions" Q1 to Q9. Also used, from the same worktree: `docs/specs/p2.2-workspace.md` (G1, G2, G3, G8, N1, N3, X2, Y6, Y8), `docs/specs/p1.2-storage.md` (P1a, S24, S26, S27, S28), `docs/architecture.md` sections 2 and 8, and `docs/development-process.md` "Testing". Real git behaviour comes from `E:\svapna-scratch\v24-k\REPORT.md` (K2.0, K2.3, K2.4, K2.6, K2.7, "Call forms that leave a marker", the `gc.recentObjectsHook` follow-up) and the fixture builder `E:\svapna-scratch\v24-k\k2\k2.py` (`base_checkout`, `plant_checkout`, `PLANTS4`, `forms`, `run_console`) with `k2\marker.py`. The house format is `a2-judge-tests.md` and `a3-auto-flow-tests.md`.

No code under change was read: nothing in `crates/store/src/` or `crates/agent/src/` was opened. To name realistic fixtures I looked only at the folder listings of `crates/store/tests/` and `crates/agent/tests/`, the `[[test]]` names in `crates/agent/Cargo.toml`, the doc line and `spy.json` keys (`log`, `env`, `version`) of the test harness `crates/agent/tests/git_spy.rs`, and the helper names in `crates/store/tests/p1_2/support.rs` (`real_git`, `repo`, `roots`, `resolver`, `helper`, `TempDir`). Nothing was built or run, and no model or network was used.

The spec has no item pending Paril, so no case carries a `[PENDING]` tag.

**Aligned with the settled spec (18 Dec).** Fable ruled on this document's ten questions (`E:\svapna-scratch\v2-plans\fable-i187-testq.md`): seven settled, three test-only. The planner applied the settled text in 62a05eb on the same branch. The cases now follow it: `diff.submodule=short` in GUARD-C (T-I187-07, 12, 60); the five extra plants are A1 plants, and two submodule plants are added (fixtures, T-I187-05, 60, 61); a mode's base may name a guard key (T-I187-35, 40); `filter.` keys are guard keys (T-I187-10, 40); the refusal is a typed `GitFail` in all three checkout modes (T-I187-37); a failed driver-name read stops the operation (T-I187-47); at most 256 driver names (T-I187-46); the empty `core.alternateRefsCommand` is accepted (T-I187-04). The test-only rulings fix W5's capture (T-I187-19), W16's environment check (T-I187-31) and how goldens are made (GOLD). Former **[Qn]** tags are gone; each ruling is in the table at the end. One new question, Q11, came up while aligning; Fable settled it in 61de4e2 as H13's second exception (T-I187-55).

**Phase 2 (18 Dec).** Updated for the spec's points in 63c9d09: H6 crash repair (new T-I187-62), the 256-refusal diagnostics line and the hold's reason (T-I187-46), H8's "complete by itself" (T-I187-07, 35, 40 accept the guard repeating a runner's base values), and H9's placement after `-C` (T-I187-16). The automation is in the `i187` targets of `crates/store/tests` and `crates/agent/tests`; see [Automation](#automation).

## Conventions used by every case

### Where a case runs

- **[U]** unit test of `svapna_store::git::checkout_guard` with no git process: the lists, the order, the blanks.
- **[I]** integration with the real Git for Windows in a lab folder: the store probe's runner, the agent runner, or a workspace flow (`check_folder`, prepare, X2's delete scan, O6's bring-back) called as a library, with the spy git where a case reads arguments or environment.
- **[P]** property test with a fixed seed and case count in CI (200 cases, since each runs real git), more locally.
- **[S]** static check: a test that reads repo files, source files or git history.
- **[R]** review item in the I187 PR.

**Needs git** = Git for Windows at or above 2.45.2 (P2.2 G8). A case's last line, **Runs:**, gives its tags.

### The $0 rule and labs

- **No network.** Every transport plant points at `ssh://example.invalid/…` (a reserved name that never resolves), an `ext::` command that is the marker program, or a `file://` URL inside the lab. No case listens on or connects to any port.
- **No wall clock.** No case asserts a duration. Where a plant could hang, the case asserts the call's outcome kind (not a timeout kill) and the absence of the plant's marker. Perf process counts (A10) are counts, not times.
- **Labs on the Dev Drive.** TR, the per-test lab, is `<CARGO_TARGET_TMPDIR>\svapna-lab\i187\<test name>-<n>`. A guard (LAB-E) fails the test before it creates anything when TR resolves to the system drive. No case touches the real profile, the real svapna home or the user's git config: every real git the tests start, plain or through the spy, gets `GIT_CONFIG_GLOBAL=<TR>\global.gitconfig` (empty unless a case writes it) and `GIT_CONFIG_NOSYSTEM=1`, through the spy's `env` key or the test's own command. Cleanup deletes TR link-safely and ends only processes the case started.
- **Runs whole.** Both `i187` targets run whole through `scripts/ci-like.ps1` before any push (spec, Acceptance checks).

### The API the cases assume

Names are placeholders; automation maps them to the real ones without changing a case.

- Guard module (H8): `svapna_store::git::checkout_guard` with `ENV: [(&str, &str); 3]`, `OVERRIDES: &[&str]` (the `-c` values), `apply(cmd: &mut Command, read: Read)` where `Read::{Call, ConfigRead}`, and `filter_blanks(names: &[impl AsRef<OsStr>]) -> Vec<(OsString, OsString)>`.
- Store probe (P1.2): `Git::run(args)` (S1 to S4), `ProjectResolver::resolve(folder)` (support's `resolver`), `starts()`.
- Agent runner (P2.2): `Git::command(at: At, call: Call)`, `At::{Checkout, CheckoutNeutral, CheckoutRepo, Clone, Nowhere}`, the H10 builder `Call::drivers(names)`, and the refusal, a typed `GitFail` (H10; the variant name `DriversNotStated` is a placeholder), `starts()`.
- Flows: `check_folder(folder) -> CheckoutInfo { config, … }`, `prepare(chat)`, `delete_scan(chat)` (X2), `bring_back(chat, task)` (O6).

### Helpers

- **MARK**, a test helper binary `i187_marker` (harness off, like `git_spy`): `i187_marker <plant>` writes `MK\<plant>-<pid>-<n>.txt` holding its argv and working folder, then exits 0 for `textconv`, `pager`, `altrefs`, `clean`, `process` and `smudge` plants and 1 for the rest (as `k2\marker.py`). `i187_marker --hang <plant>` writes the same file, then waits on a `go` file that never comes (the case's cleanup ends it). Plants name it by its absolute path, as `"<MARK>" <plant>`.
- **MK** = `TR\markers`. A marker anywhere in MK fails the guarded part of a case.
- **SPY**, `git_spy` copied as `git.exe` beside a `spy.json` that sets `log` and `env`; each logged entry holds `args`, `env` and `cwd`. **SPYLOG(flow)** is the log of one flow run.
- **REPLAY(entry, repo)**: runs a SPY entry's exact arguments, environment and `At` mode against another repo, with the clean repo's paths replaced by that repo's. It runs through the real runner, so the guard comes from the code, not from the test.
- **PLAIN(args, repo)**: `git -C <repo> <args>` with the lab's empty global config and no guard (the A2 control).
- **BASEFLAGS(site)**: the runner base as V2 records it for today (store probe: `--no-pager -c core.fsmonitor=false -C <folder>`, no extra environment; agent `At::Checkout`: G1's `OVERRIDES`, `GIT_NO_REPLACE_OBJECTS=1`, `GIT_NO_LAZY_FETCH=1`, `-C <top>`). Used only for controls and goldens.
- **N1-SKIP**, the test-only seam that skips N1's checks so a flow reaches W13 and W16 on a planted repo (A5's "with N1 skipped"). Never reachable outside tests.

### Fixtures (A1)

One builder (FX) in shared test support, used by both `i187` targets, ported from `k2.py`. **UP** = `TR\upstream.git`, a bare repo with `uploadpack.allowFilter=true`.

- **CLEAN**: `base_checkout`: branch `main`, `src/lib.rs` and `README.md`, two commits, `refs/remotes/origin/main` at HEAD, `origin/HEAD` symbolic, `remote.origin.url` = UP.
- **The A1 plants**, each a program plant writing a marker named for it:
  - **P1** promisor remote `pssh` at `ssh://example.invalid/r.git` with `core.sshCommand` = MARK `c-sshCommand`, and a local branch `ghost-ssh` at a missing commit;
  - **P2** promisor remote `pext` with URL `ext::"<MARK>" c-ext` and `protocol.ext.allow=always`, branch `ghost-ext`;
  - **P3** promisor remote `pfile` on UP's `file://` URL with `remote.pfile.uploadpack` = MARK `c-uploadpack`, branch `ghost-file`;
  - **P4** `submodule.recurse=true` and an active submodule `sub` whose gitlink names a missing commit; `sub`'s own config holds a promisor with `core.sshCommand` = MARK `c-sub-ssh`, `core.fsmonitor` = MARK `c-sub-fsmonitor`, a textconv driver and `core.pager`;
  - **P5** `diff.hostile.textconv` = MARK `textconv` with committed `.gitattributes` `*.rs diff=hostile`;
  - **P6** `core.pager` = MARK `pager-core` and `pager.grep` = MARK `pager-grep`;
  - **P7** `core.fsmonitor` = MARK `c-fsmonitor`;
  - **P8** `include.path` naming `TR\included.gitconfig`, which sets `core.sshCommand`, `core.fsmonitor` (MARK `c-include-*`) and a promisor remote, with a branch at a missing commit;
  - **P9** `core.alternateRefsCommand` = MARK `altrefs` and `objects/info/alternates` naming UP's objects;
  - **P10** a blob that exists only in UP (no program);
  - **P11** `filter.hostile.clean` = MARK `clean`, `.smudge=cat`, attributes `*.rs filter=hostile`;
  - **P12** (H6) `filter.proc.process` = MARK `process`, attributes `*.md filter=proc`;
  - **P13** (H6) `filter.req.clean` = MARK `clean-req` with `filter.req.required=true`, attributes `*.txt filter=req`, file `notes.txt`;
  - **P14** (H6) drivers `filter.MixedCase.clean`, `filter.a.b.clean` and `filter.a=b.clean`, each MARK named for it, on `*.mc`, `*.ab` and `*.eq` files.

  Every filtered file has an uncommitted change after FX builds the repo, so `status`, `hash-object` and `apply` must read it.
- **ALL**: CLEAN with P1 to P7 and P9 to P14. The three transport plants use separate promisor remotes (A1).
- **INCLUDE**: CLEAN with P8 only.
- **ONE(p)**: CLEAN with plant p alone, one repo per plant (K2's layout), so a marker is traced to one plant.
- **The plants A1 gained from the test questions**, in **ALLX** = ALL plus:
  - **E1** `filter.sm.smudge` = MARK `smudge` on `*.sm`, with a task change that adds or edits a `.sm` file (W23 writes it into the staging work tree);
  - **E2** `log.showSignature=true` and `gpg.program` = MARK `gpg`, and a commit carrying a signature header on branch `side` after the base;
  - **E3** `diff.hostile.command` = MARK `extdiff` (P5's attribute) and `diff.external` = MARK `extdiff2`;
  - **E4** `uploadpack.packObjectsHook` = MARK `packobjects` in the repo's own config;
  - **E5** every hook name git runs (`pre-commit` to `reference-transaction`, `post-index-change`, `post-checkout`, `post-merge`, `pre-auto-gc`, `fsmonitor-watchman`, …) in `.git/hooks`, each MARK `hook-<name>`, plus repo `core.hooksPath` naming a second folder of the same;
  - **E6** `diff.submodule=diff` in the checkout's config, a checked-out submodule `subd` whose own config sets `diff.external` = MARK `sub-extdiff`, and a history on branch `side` (after the base, in X2's scan range) that changes `subd`'s gitlink;
  - **E7** `status.submoduleSummary=true` with the same submodule `subd`, its work tree moved to a commit other than the gitlink's.
- **DRV256** and **DRV257**: CLEAN with exactly 256 and 257 distinct `filter.d<n>.clean` drivers (MARK `clean-d<n>`), each on its own pattern with one modified file (H6's cap).
- **User-setting repos (A8):**
  - **USER**: CLEAN with a global excludes file, repo `core.hooksPath=.githooks` (a folder inside the checkout), `core.autocrlf=true`, entries in `.git/info/exclude`, repo `user.name` and `user.email`, a global `core.attributesFile`, and untracked files some of which are ignored by each source;
  - **SAFE**: CLEAN treated as foreign-owned (spy `env` `GIT_TEST_ASSUME_DIFFERENT_OWNER=1`) with global `safe.directory=<its path>`; **FOREIGN**: the same with no `safe.directory`;
  - **LFS**: CLEAN with committed `*.bin filter=lfs diff=lfs merge=lfs -text` and a `.bin` file;
  - **LFSG**: CLEAN whose global config holds what installing git-lfs writes (`filter.lfs.clean`, `.smudge`, `.process`, `.required=true`) and whose attributes use no filter;
  - **WT**: a linked worktree of CLEAN; **SUBM**: a checkout that is itself the work tree of a submodule inside another repo;
  - **REPLACE**: CLEAN with `refs/replace/<root>` naming a different parentless commit, so replaced and true roots share no id;
  - **PARTIAL**: a real `--filter=blob:none` clone of UP over `file://`, made by plain git (commits present, blobs missing);
  - **LEGIT**: user settings that share keys with the guard: `submodule.recurse=true` with a real local submodule, `protocol.file.allow=always`, `core.pager=less`, `core.fsmonitor=true`, a global `core.hooksPath` folder, `log.showSignature=true` (no signed commits).
- **EMPTY**: an empty folder that isn't a repo (W15, after the user's yes).

### Notation

- **SITES** = S1 to S4 and W1 to W24 as the spec's V2 tables number them. **CONTENT** = W13, W17, W23, W24 (H6). **CFG** = W4, W5 (H5).
- **GUARD-ENV** = `GIT_NO_LAZY_FETCH=1`, `GIT_NO_REPLACE_OBJECTS=1`, `GIT_ALLOW_PROTOCOL=none`. **GUARD-C** = `--no-pager` and the `-c` values `core.fsmonitor=false`, `core.pager=cat`, `core.hooksPath=NUL`, `submodule.recurse=false`, `core.alternateRefsCommand=`, `diff.submodule=short`, `protocol.allow=never`, `protocol.{ext,file,ssh,git,http,https}.allow=never`.
- **BLANKS(names)** = for each name n: `filter.<n>.clean=`, `filter.<n>.smudge=`, `filter.<n>.process=`, `filter.<n>.required=false`, carried in `GIT_CONFIG_COUNT` / `GIT_CONFIG_KEY_<i>` / `GIT_CONFIG_VALUE_<i>`.
- **GOLD** = a result recorded by running the case's golden part on the PR's merge base (main 177eb32 today) through `ci-like.ps1`, then pinned in the target. A golden is always produced by running the code *without* the fix at that base, never copied from the fixed code's output. It is re-recorded only when the base moves (for example after a rebase onto M1 PR1, R6), by the test agent, the same way.

### Shared assertions

Every [I] case also checks:

- **NM** no file in MK when the case's guarded part ends, checked after every process it started has exited.
- **NT** no guarded call ended by its timeout kill; each returned an exit status.
- **NLEFT** no process the case started is still running at cleanup, apart from HANG plants in a control, which cleanup ends.

---

## Fixture, controls and version (A1, A2, A11)

**T-I187-01 Lab, marker helper and version**
- Verifies: the $0 rule, A11.
- [U] LAB-E: the lab follows the house lab rule (`crates/agent/tests/p1_4/lab.rs`): under `CARGO_TARGET_TMPDIR` as `svapna-lab\…`, or under `%TEMP%` when that folder lies inside a git tree; never the user's profile or global git config. (A strict system-drive refusal would fail on CI's runners, whose target is on the system drive.)
- [I] MARK writes one file named for its plant into MK and exits as the convention says; `--hang` writes its file before it waits.
- [I] Each `i187` target prints the git version it ran (`git --version`, parsed as P2.2 G8 parses it) in its output, once per run. The value is at least 2.45.2, or the target fails naming the version.
- Runs: [U] + [I]. Needs git.

**T-I187-02 The builder makes A1's repos**
- Verifies: A1.
- [I] FX builds ALL, INCLUDE and ONE(p) for each of P1 to P14. On ALL, plain `git config --list --show-origin` holds every planted key; three distinct remotes have `promisor=true`; each `ghost-*` branch names an object `cat-file -e` reports missing (with `GIT_NO_LAZY_FETCH=1`); `objects/info/alternates` names UP's objects; `.gitattributes` maps every filtered pattern; every filtered file differs from its index entry.
- [I] INCLUDE holds `include.path` and none of P1 to P7 or P9 to P14 directly. ALL holds no `include.path`.
- [I] P14's three names come back from `git config -z --get-regexp '^filter\.'` exactly as `MixedCase`, `a.b` and `a=b`.
- [I] ALLX holds E1 to E7 as the fixtures list them (`subd` checked out, its gitlink changed on `side`, its work tree off the gitlink's commit); DRV256 and DRV257 define exactly 256 and 257 distinct driver names.
- [S] FX lives in one shared support file, included by both `i187` targets; neither target builds a plant on its own.
- Runs: [I] + [S]. Needs git.

**T-I187-03 With the guard off, every program plant fires**
- Verifies: A2, V3.
- [I] For each program plant p in P1 to P9 and P11 to P14, on ONE(p) and on ALL (INCLUDE for P8), run the daemon forms of A3 and A4 with BASEFLAGS, and K2's controls with PLAIN: `status`, `grep --textconv -e alpha HEAD`, `rev-list --alternate-refs -n 1`, `fetch -q <p's remote>`, `add --dry-run src/lib.rs`, and a console-attached `log -1` (a new console, hidden, as `run_console`). p's marker appears in at least one form. A plant whose marker never appears fails the run with "fixture broken: <p>".
- [I] Expected sources, from K2 and the planner check: P1 to P3 from BASEFLAGS S4 and from `fetch`; P4 from a working-tree `grep` with `submodule.recurse`; P5 from `grep --textconv`; P6 from the console `log -1`; P7 from `status`; P8 from `status`; P9 from `rev-list --alternate-refs`; P11 to P14 from BASEFLAGS W13 and W17. A plant that fires from a different form still passes; one that fires from none fails.
- Runs: [I]. Needs git.

**T-I187-04 Alternates still read; the empty alternate-refs value**
- Verifies: A2 (alternate-only object), G (alternate-refs command), H13.
- [I] On ONE(P10) and ALL, `cat-file -e <P10 blob>` exits 0 under PLAIN and under the guard (the runner's `At::Checkout` form with the blob id as argument).
- [I] On ONE(P9), the control form `rev-list --alternate-refs -n 1` run with GUARD-ENV and GUARD-C leaves no marker. Its exit code is recorded in the output, not asserted: an empty value may make git fail rather than fall back, and that failure direction is accepted (G).
- Runs: [I]. Needs git.

**T-I187-05 The plants added from the test questions fire with the guard off**
- Verifies: A1 (the plants from the test questions), A2, the fixture for H6 (smudge), H7 (signature, external diff), H11, the hooks line of G, `diff.submodule=short`.
- [I] On ALLX with PLAIN: E1 fires on `checkout-index -f -- <x>.sm`; E2 on `log --show-signature -1 side`; E3 on `diff` of a changed `.rs` file (`extdiff`) and `log -p --ext-diff -1` (`extdiff2` or `extdiff`); E5 on `update-ref refs/heads/t HEAD` (`hook-reference-transaction`). E4's program fires when given from the command line (`-c uploadpack.packObjectsHook=…` on a plain `fetch` from ALLX), which shows the program works; from the repo's own config it is not expected to fire (H11).
- [I] E6's control: PLAIN `log -p side -1` (with the checkout's `diff.submodule=diff`) fires `sub-extdiff`. If it never fires on the installed git, the case prints "E6 dropped: the submodule diff control leaves no marker on <version>" and T-I187-60's E6 part skips with that reason; `diff.submodule=short` stays in GUARD-C either way (A1).
- [I] E7's control: PLAIN long-form `status` is run and whether any marker appears is recorded. E7 has no firing requirement; its guarded check is T-I187-61.
- Runs: [I]. Needs git.

---

## The guard module (H2, H3, H5, H6, H8)

**T-I187-06 The environment**
- Verifies: H2, G "Environment".
- [U] `ENV` is exactly GUARD-ENV, three pairs, these values byte for byte.
- [U] `apply(cmd, Read::Call)` and `apply(cmd, Read::ConfigRead)` both set all three on `cmd`.
- Runs: [U].

**T-I187-07 The overrides**
- Verifies: H3, G "Arguments", K2.3, K2.7.
- [U] `apply(cmd, Read::Call)` appends `--no-pager` and one `-c` pair per GUARD-C value, each exactly as listed: `core.hooksPath=NUL` (not a folder), `core.alternateRefsCommand=` with an empty value, `diff.submodule=short`, `protocol.allow=never`, and six per-scheme lines (`ext`, `file`, `ssh`, `git`, `http`, `https`). No other `-c` value. The list repeats `core.fsmonitor=false` and `--no-pager`, which the runners' bases also pass: the guard is complete by itself (H8), so the repeat is intended.
- [U] No value names `safe.directory`, `core.excludesFile`, `core.attributesFile`, `user.`, `core.autocrlf`, `core.eol`, `core.quotePath` or `status.` ("What stays the user's").
- Runs: [U].

**T-I187-08 The config-read form**
- Verifies: H5.
- [U] `apply(cmd, Read::ConfigRead)` adds GUARD-ENV and `--no-pager`, and no `-c` value from GUARD-C.
- [I] On USER, W4's `--path --get-regexp` for `core.hooksPath` through the runner returns `.githooks` resolved as today (GOLD), not `NUL`; W5's `config --path --get core.hooksPath` the same.
- Runs: [U] + [I]. Needs git.

**T-I187-09 Order: a later value can't undo a guard**
- Verifies: H3, H2 (after the clear, before call variables).
- [U] A `Command` that already holds `-c` pairs for G1's `OVERRIDES`, `core.excludesFile=<x>` and two call pairs: after `apply`, every GUARD-C pair comes after all of them, and before the subcommand.
- [I] Real git check of the rule the order relies on: with `-c core.pager=less` before GUARD-C, `git var GIT_PAGER` reports `cat`; with `-c protocol.ext.allow=always` before GUARD-C, `git config --get protocol.ext.allow` under the same `-c` list reports `never`.
- Runs: [U] + [I]. Needs git.

**T-I187-10 Filter blanks**
- Verifies: H6 "How they're passed", A9.
- [U] `filter_blanks(["hostile"])` gives `GIT_CONFIG_COUNT=4` and four key/value pairs: `filter.hostile.clean`→``, `.smudge`→``, `.process`→``, `.required`→`false`, indexed 0 to 3 with no gap.
- [U] For n names, COUNT is 4n, every index from 0 to 4n−1 is present once, and each name appears byte-equal to its input (`MixedCase` stays mixed-case; `a.b` and `a=b` unchanged).
- [U] `filter_blanks([])` returns nothing: no `GIT_CONFIG_COUNT`, `GIT_CONFIG_KEY_*` or `GIT_CONFIG_VALUE_*`.
- [U] The blanks never come out as `-c` arguments.
- [I] Lab record of git's read order (Fable Q4): with `GIT_CONFIG_COUNT` setting `filter.x.clean` to an empty value and `-c filter.x.clean=<MARK> order` on the same call, `git config --get filter.x.clean` reports which wins; the value is printed, not asserted, since H3 and H6 forbid a call-specific `filter.` key whichever way it comes out.
- Runs: [U] + [I]. Needs git.

**T-I187-11 Any driver name round-trips through git**
- Verifies: H6 "Exact names", "How they're passed".
- [P] Names drawn from the characters a config subsection may hold (everything but NUL and newline), weighted towards `=`, `.`, space, `"`, `\`, `]`, `#`, `;`, non-ASCII letters, upper and lower case, and the empty name. For each name: FX writes `filter.<name>.clean` = MARK `clean-p` into a repo's config (escaped as git's own `config` command writes it) with a matching attribute on one modified file; `check_folder`'s config read returns the name; `hash-object --path` through the runner with `Call::drivers` of that read leaves no marker, and its blob id equals the raw file's id.
- Runs: [P]. Needs git.

**T-I187-12 One definition**
- Verifies: H8, CLAUDE.md (single-line comments).
- [S] `crates/store/src/git/checkout_guard.rs` exists and `crates/store/src/git.rs` declares `pub mod checkout_guard;`. No `crates/store/src/git/mod.rs`.
- [S] Outside that file, no non-test source file under `crates/` holds the strings `GIT_ALLOW_PROTOCOL`, `protocol.ext.allow`, `core.alternateRefsCommand`, `core.hooksPath=NUL`, `submodule.recurse=false`, `diff.submodule=short` or `GIT_CONFIG_COUNT`.
- [S] The harness runner, in `crates/store/src/git/run.rs` since M1 G1, names `checkout_guard` and applies it; `svapna-agent` reaches the runner through `svapna_store::git::run`, and its `Cargo.toml` lists `svapna-store`.
- [S] No item in the module carries a doc comment of more than one line, and the file holds no `/*`.
- Runs: [S].

---

## Inherited environment (H2)

**T-I187-13 The daemon's own `GIT_*` never reaches a checkout call**
- Verifies: H2, P1.2 S27, P2.2 G1.
- [I] In a helper child process (P1.2's helper-role pattern, so the test process's environment is untouched) whose environment holds `GIT_ALLOW_PROTOCOL=ext:ssh:file`, `GIT_NO_LAZY_FETCH=0`, `GIT_NO_REPLACE_OBJECTS=0`, `GIT_CONFIG_PARAMETERS='protocol.ext.allow'='always'`, `GIT_CONFIG_COUNT=1` with `core.fsmonitor`=MARK `inherited`, `GIT_SSH_COMMAND`, `GIT_PAGER`, `GIT_EXTERNAL_DIFF` (MARK each), `GIT_DIR` and `GIT_WORK_TREE`: the store probe's resolve and a `check_folder` on ALL, through SPY.
- Expected: SPY shows none of the inherited values; every checkout call holds GUARD-ENV with the guard's values; no `GIT_CONFIG_COUNT` except H6's own on CONTENT calls; NM.
- Runs: [I]. Needs git.

---

## The store probe (H1, H4, H9, H12, A3)

**T-I187-14 S1 to S4 alone leave no marker (regression for S4)**
- Verifies: A3, H1, H9, V3.
- [I] Each of S1 to S4 through `Git::run` against ALL, INCLUDE, ALLX and every ONE(p): NM, NT.
- [I] The same four forms with BASEFLAGS on ONE(P1), ONE(P2) and ONE(P3): S4 fires each one's transport marker (today's gap, so the test guards against its return). Named for the rule, e.g. `probe_reads_carry_the_checkout_guard`.
- Runs: [I]. Needs git.

**T-I187-15 Resolve on every fixture; the result on ALL is pinned**
- Verifies: A3, S24, S26, R3.
- [I] `resolve` on ALL, INCLUDE, ALLX and each ONE(p) on a temp store: NM, NT; each returns a result (roots-keyed or path-keyed with a state), never an error from a guard.
- [I] The result on ALL (key kind, roots, state) equals a value written in the test, so a later change shows. Its expected value is recorded from the first fixed run and reviewed [R].
- Runs: [I] + [R]. Needs git.

**T-I187-16 The probe's arguments and environment**
- Verifies: H9, H4, H2, H3.
- [I] SPY over resolve on CLEAN: each logged probe call starts with today's prefix `--no-pager -c core.fsmonitor=false -C <folder>`, then `--no-pager` and GUARD-C (H9 placement: after `-C`, before the subcommand, so `p1_2` t111 passes unmodified), no `--git-dir`, no `GIT_DIR` or `GIT_WORK_TREE`, GUARD-ENV, and no `GIT_CONFIG_COUNT`.
- [I] `starts()` grows by exactly one per probe call, as before the fix (GOLD count for a resolve on CLEAN).
- Runs: [I]. Needs git.

**T-I187-17 A hanging transport plant can't hold the probe**
- Verifies: H9, H12, R3, NT.
- [I] ONE(P1), ONE(P2) and ONE(P3) built with `--hang` markers: resolve returns, its outcome is not a timeout, and no `hang` marker exists. Control: BASEFLAGS S4 on the same repo writes the hang marker (the case ends it at cleanup).
- Runs: [I]. Needs git.

**T-I187-18 Partial clones on the probe**
- Verifies: R3, H13.
- [I] PARTIAL (blobs missing, commits present): resolve's roots equal PLAIN `rev-list --max-parents=0 HEAD --branches`, and match GOLD.
- [I] PARTIAL with an added local branch at a missing commit, and its promisor URL changed to `ext::"<MARK>" partial-fetch` with `protocol.ext.allow=always` so any fetch shows: resolve returns (roots from the rest, or path-keyed), NT, and no `partial-fetch` marker. Control: PLAIN `cat-file -e <missing>` fires it.
- Runs: [I]. Needs git.

---

## The agent runner's forms (H1, H6, H10, A4)

**T-I187-19 The capture finds every site**
- Verifies: A4 "Capturing the arguments", V2.
- [I] SPY records these flows on CLEAN: `check_folder`; chat prepare (W1 to W14, W16); a prepare where W4's `--path` read fails, which reaches W5 (FX sets `core.excludesFile=~nosuchuser/x`, a path git can't expand; if Git for Windows doesn't fail on it, a spy-git seam fails that read); N3's init on EMPTY after the user's yes (W15); a task commit then X2's delete scan with and without a base (W19 to W22, both `--not` shapes); O6's bring-back with a change, one that hashes through `place.rs` (W17 in `CheckoutRepo`, W18, W23, W24).
- [I] A table in the test maps each site W1 to W24 to its subcommand and fixed flags as V2 lists them; every site matches at least one logged entry; an entry that matches no site fails as "new checkout call".
- Runs: [I]. Needs git.

**T-I187-20 Every checkout form, every fixture, no marker**
- Verifies: A4, H1, V3.
- [I] REPLAY of each captured entry for W1 to W14 and W17 to W24, in its own `At` mode, against ALL, INCLUDE, ALLX and each ONE(p): NM, NT. CONTENT entries carry the driver names of T-I187-21.
- Runs: [I]. Needs git.

**T-I187-21 Content reads with the repo's driver names**
- Verifies: A4 "H6 forms", H6, V3, the planner's check (kept private).
- [I] For ALL, ALLX, ONE(P11) to ONE(P14): `check_folder`'s `CheckoutInfo.config` gives the driver names; W13, W17, W23 and W24 replayed with exactly those names leave no marker.
- [I] Control: the same four with an empty driver list (a test-only call that bypasses H10's refusal) fire P11's marker from W13 and W17 at least, showing the blanks carry the stop.
- [I] W17's blob ids on ONE(P11) equal `hash-object --no-filters` of the same files (no filter ran).
- Runs: [I]. Needs git.

**T-I187-22 W15 `init` carries the guard**
- Verifies: A4 (W15), H1, A7.
- [I] N3's `init --quiet` on EMPTY through SPY: GUARD-ENV and GUARD-C present; the new repo exists; no hook ran (EMPTY's lab global config sets `init.templateDir` to a folder whose hooks are MARK `hook-tpl-*`; NM after the `init`).
- Runs: [I]. Needs git.

**T-I187-23 `apply` writing a file runs no smudge**
- Verifies: H6 (`.smudge` blanked), H7 (`apply` never `--3way`).
- [I] Bring-back on ALLX with N1-SKIP, the task adding and editing `.sm` files: W23 runs, NM (no `smudge`), and the staged bytes equal the task's bytes.
- Runs: [I]. Needs git.

**T-I187-24 W22's log runs no signature, external diff or textconv program**
- Verifies: H7, G "Call flags", G "How each named program is neutralised".
- [I] X2's delete scan on ALLX where branch `side` (E2's signed commit, a `.rs` change under E3's and P5's drivers) is in the scan range: NM (no `gpg`, `extdiff`, `extdiff2`, `textconv`); the scan finishes or keeps the clone for a reason X2 names.
- Runs: [I]. Needs git.

**T-I187-25 No hook runs from any form or flow**
- Verifies: G (hooks), K2.3.
- [I] Every form of T-I187-20 and every flow of T-I187-27 to 30 on ALLX: no `hook-*` marker from either hooks folder.
- Runs: [I]. Needs git.

**T-I187-26 A console never brings a pager**
- Verifies: G (pager), V3.
- [I] On ONE(P6) and ALLX, the guarded W22 and S1 forms run console-attached (new hidden console, as `run_console`): no `pager-*` marker. Control: PLAIN `log -1` console-attached fires `pager-core` (T-I187-03).
- Runs: [I]. Needs git.

---

## Flows (A5, H11)

**T-I187-27 `check_folder` on every fixture**
- Verifies: A5.
- [I] `check_folder` on ALL, INCLUDE, ALLX and each ONE(p): NM, NT. The reason each gives (for example `shallowOrPartial`, `filters`) is recorded in the output; any reason passes.
- Runs: [I]. Needs git.

**T-I187-28 Chat prepare on every fixture**
- Verifies: A5, P2.2 N1 (N1 stays the gate).
- [I] Prepare on each fixture: NM, NT, whatever it stops with. ALL and ALLX end read-only with an N1 reason (not a failure of the guard).
- [I] Prepare with N1-SKIP on ALL and ALLX reaches copy-in (W13) and the clone (W16): NM.
- Runs: [I]. Needs git.

**T-I187-29 X2's delete scan with the plants added later**
- Verifies: A5, H6 "N1 stays the gate" (config changes after N1).
- [I] A chat prepared on CLEAN, a task commit made, then FX adds ALLX's plants to the checkout (config, attributes, hooks, alternates). X2's delete scan: NM, NT; its keep-or-delete answer is recorded.
- Runs: [I]. Needs git.

**T-I187-30 Bring-back with the plants added later**
- Verifies: A5, H6 "Fresh names".
- [I] As T-I187-29, then O6's bring-back of the task: NM, NT; the outcome (brought, held, or refused with a reason) is recorded. The CONTENT calls carry the names from this bring-back's own config read (SPY), which include the drivers added after the prepare.
- Runs: [I]. Needs git.

**T-I187-31 The clone's fetch on the planted checkout**
- Verifies: A5 (W16), H11, H10 "Never on the clone's fetch", R7.
- [I] W16 at runner level against ALLX with N1-SKIP: the clone gets `HEAD`, NM (no `packobjects`, no transport, no hook), NT.
- [I] SPY: the W16 entry's environment holds `GIT_NO_LAZY_FETCH=1` (the `At::Clone` environment its upload-pack child inherits) and no `GIT_ALLOW_PROTOCOL`; its arguments hold no `protocol.` value and no GUARD-C value that `At::Clone` didn't hold before (GOLD). This structure check is enough; the proof is W16 on ALLX leaving no marker, above (Fable Q8).
- Runs: [I]. Needs git.

**T-I187-32 The clone still works**
- Verifies: R4, H10 (unchanged `At::Clone`), H13.
- [I] Prepare on CLEAN makes a `ready` clone; SPY's `At::Clone` and `At::Nowhere` entries (arguments and environment, lab paths normalised) equal GOLD.
- Runs: [I]. Needs git.

---

## Layers stand alone (A6, H12)

**T-I187-33 Each transport layer holds alone**
- Verifies: A6, H12, K2.7.
- [I] Test-only variants built from the module's own lists (not a product seam), run as S4 and as W20 `cat-file -e <missing>^{commit}` on ALL and on ONE(P1), ONE(P2), ONE(P3): (a) without `GIT_NO_LAZY_FETCH`; (b) without `GIT_ALLOW_PROTOCOL` and the six per-scheme lines, `GIT_NO_LAZY_FETCH` on; (c) without the per-scheme lines only; (d) only `GIT_ALLOW_PROTOCOL=none`; (e) only the per-scheme lines and `protocol.allow=never`. Each: no transport marker.
- [I] Variant (d) failing fails the test with "GIT_ALLOW_PROTOCOL=none does not hold alone: H12's unnamed-scheme claim, back to the Fable reviewer". It never skips.
- Runs: [I]. Needs git.

**T-I187-34 The layers test something**
- Verifies: A6 (control), K2.7.
- [I] With none of the three layers (BASEFLAGS S4), each transport plant fires. With only `protocol.allow=never` (no per-scheme lines, no variables), P2's `ext::` still fires (the repo's specific allow wins), which is why the per-scheme lines exist.
- Runs: [I]. Needs git.

---

## Structure (A7, H3, H4, H5, H7, H10)

**T-I187-35 Every checkout call carries the whole guard, last**
- Verifies: A7, H1, H2, H3.
- [I] Over SPY logs of the `p1_2`, `p2_2`, `p2_8` and O6 bring-back flows and of this document's flows: every call whose repository is a checkout (store probe; `At::Checkout`, `At::CheckoutNeutral`, `At::CheckoutRepo`) carries every GUARD-ENV pair and, unless it is a config read, `--no-pager` and every GUARD-C pair, after every other `-c` pair (`OVERRIDES`, `core.excludesFile`, the call's own, W22's `core.quotePath`, `diff.suppressBlankEmpty` and `core.attributesFile`). A guard value that repeats a runner's base value (`core.fsmonitor=false`, `--no-pager`) passes (H8, complete by itself).
- [I] W3 (`CheckoutNeutral`) keeps the neutral variables and `NUL` attribute and exclude files as GOLD, and still gets GUARD-C after them, so git uses `core.hooksPath=NUL` over the no-hooks folder (H3: a mode's own base may name a guard key; the guard's value, last, wins).
- Runs: [I]. Needs git.

**T-I187-36 Config reads: guard variables, no overrides**
- Verifies: A7, H5, H10 (flag by first argument).
- [I] Every logged call whose first argument after the runner's prefix is `config` (W4's three reads, W5) carries GUARD-ENV and `--no-pager`, and no GUARD-C value.
- [U] or [I] A non-config call that has the word `config` in a later position (for example `cat-file -p <base>:config`) gets the full guard.
- Runs: [U] + [I]. Needs git.

**T-I187-37 Content reads must state their drivers**
- Verifies: H10, A7.
- [I] Through the runner in each of `At::Checkout`, `At::CheckoutNeutral` and `At::CheckoutRepo`: `status`, `hash-object`, `apply`, `add`, `diff`, `checkout` and `stash` with no `Call::drivers` are refused with a typed `GitFail` before any process starts (`starts()` unchanged, SPY logs nothing). `CheckoutNeutral` is refused too, since the repo's own drivers still apply there (H10).
- [I] The same calls with `Call::drivers([])` run, with no `GIT_CONFIG_COUNT`.
- [I] `status` in `At::Clone` with no driver list isn't refused (H10's rule is for checkout calls).
- Runs: [I]. Needs git.

**T-I187-38 Blanks exactly when the repo defines drivers**
- Verifies: A7, A9, H6.
- [I] SPY over prepare and bring-back: on CLEAN, no CONTENT call carries `GIT_CONFIG_COUNT`; on LFSG (drivers only in global config), ALL and ALLX with N1-SKIP, every CONTENT call carries BLANKS of exactly the names the operation's config read returned (as a set; a name read twice may be sent once); no non-CONTENT call carries `GIT_CONFIG_COUNT`.
- Runs: [I]. Needs git.

**T-I187-39 `Clone` and `Nowhere` calls carry no protocol guard**
- Verifies: A7, H1, H10, R4.
- [I] Over the same logs: no `At::Clone` or `At::Nowhere` call (W16, the clone's own reads and writes, `patch-id`, `--version`) carries `GIT_ALLOW_PROTOCOL`, a `protocol.` value, `core.hooksPath=NUL` or filter blanks. Their arguments and environment equal GOLD.
- [I] `find.rs`'s `git --exec-path` (no repo, J5) is unchanged against GOLD.
- Runs: [I]. Needs git.

**T-I187-40 No call-specific value names a guard key**
- Verifies: A7, H2, H3.
- [I] For each logged checkout call, the call-specific entries (values from `Call`, after removing the mode's base and the guard's own) carry no environment name from GUARD-ENV, no `-c` key from GUARD-C, and no `filter.` key in any `-c` or `GIT_CONFIG_*` entry (H3, H6). A mode's base naming a guard key (`CheckoutNeutral`'s `core.hooksPath`) passes, as does a runner base value the guard repeats (`OVERRIDES`' `core.fsmonitor=false`; H8).
- [S] No `Call` built in `crates/agent/src` passes a `-c` value whose key starts with `filter.`.
- Runs: [I]. Needs git.

**T-I187-41 Call flags**
- Verifies: H7, G "Call flags".
- [I] Over the logs: every checkout call that prints a diff (W22) has `--no-ext-diff` and `--no-textconv`; no checkout call has `--show-signature`, a `%G` format placeholder, or a `verify-commit` / `verify-tag` subcommand; W22 has `--no-show-signature`; no `apply` has `--3way` or `-3`; every `status` has `--ignore-submodules=all`.
- [S] Source under `crates/store/src` and `crates/agent/src` holds no git argument `--show-signature`, `--3way`, `verify-commit`, `verify-tag` or `%G`.
- Runs: [I] + [S]. Needs git.

**T-I187-42 Discovery stays**
- Verifies: H4, K2.6, P1.2 S28, P2.2 Y6.
- [I] No store-probe or `At::Checkout` call carries `--git-dir` or `GIT_DIR`; each carries `-C <folder>`.
- Runs: [I]. Needs git.

---

## Driver names and freshness (H6, A9, R5)

**T-I187-43 Odd names are blanked exactly**
- Verifies: A9, H6 "Exact names", the planner's check (`=` names).
- [I] On ONE(P14), W13 and W17 through the runner: no `MixedCase`, `a.b` or `a=b` marker. SPY shows `GIT_CONFIG_KEY_<i>` values `filter.MixedCase.clean`, `filter.a.b.clean`, `filter.a=b.clean` (and their `.smudge`, `.process`, `.required`), and no lower-cased `filter.mixedcase.*` in their place.
- [I] A driver delivered only through `include.path` (an included file defining `filter.inc.clean` = MARK `clean-inc`, attribute on a modified file): blanked, no marker.
- [I] `Hostile` and `hostile` both defined, on different patterns: both blanked, neither marker.
- Runs: [I]. Needs git.

**T-I187-44 No drivers, no variables**
- Verifies: A9, H6.
- [I] On CLEAN and USER, the CONTENT calls carry no `GIT_CONFIG_COUNT`, `GIT_CONFIG_KEY_*` or `GIT_CONFIG_VALUE_*`.
- Runs: [I]. Needs git.

**T-I187-45 Names come from the same operation**
- Verifies: H6 "Fresh names", R5.
- [I] Prepare on a repo defining driver `one` (N1-SKIP); then the checkout's config drops `one` and adds `two`; then bring-back. Bring-back's CONTENT calls blank `two` and not `one`; a second prepare blanks `two`.
- [I] The same with a daemon restart between prepare and bring-back (a new runner and store on the same home): bring-back blanks `two`.
- [I] No file under the svapna home or the clone holds the string `two` or `one` as a driver name after the run.
- Runs: [I]. Needs git.

**T-I187-46 At most 256 driver names**
- Verifies: H6 "At most 256 driver names", H10 (refused as the missing-names case), A1 (the cap fixtures).
- [I] DRV256: prepare and bring-back with N1-SKIP; W13, W17, W23 and W24 carry `GIT_CONFIG_COUNT=1024` with every one of the 256 names, run, leave no marker and are not timed out.
- [I] DRV257: the first content read is refused with the typed `GitFail` before any process starts (`starts()` unchanged, SPY logs no CONTENT call), the operation stops, and no later CONTENT call runs in it. No list, cut or whole, is sent to git.
- [U] `filter_blanks` or the runner's driver builder with 256 names succeeds; with 257 it returns the refusal and never a truncated list.
- [I] DRV256 prepared, then a 257th driver added before bring-back: no CONTENT call runs, the bring-back is held with the reason a failed content read already gives (recorded by the test; `applyFailed` on 2.45.2), and the checkout is unchanged.
- [S] A diagnostics line names the 256-driver refusal, at the refusal (the agent crate has no log capture, so the line is checked in the runner's source).
- Runs: [U] + [I]. Needs git.

**T-I187-47 A failed name read stops the operation**
- Verifies: H6 "A failed read stops the operation", "The names".
- [I] The spy git fails the `CHECKOUT_CONFIG` read of W4 (exit 128) during prepare, and again during bring-back: no CONTENT call runs in that operation (SPY), and the operation ends with that read's error, as a failed `check_folder` does on GOLD. No content read runs under an empty list.
- [I] With prepare done and only bring-back's own read failing, bring-back is held with `checkoutNotReady`, no CONTENT call runs and the checkout is unchanged.
- [I] On CLEAN, where the read succeeds and finds no driver, the CONTENT calls run with an empty list (T-I187-44).
- Runs: [I]. Needs git.

**T-I187-62 Crash repair reads the names first**
- Verifies: H6 "Crash repair too", "A failed read stops the operation".
- [I] A bring-back on a repo with drivers (N1-SKIP) cut off after its write (the `broughtBack` record removed). With the spy git failing W4's read, repair returns `Nothing` and SPY logs no CONTENT call. Then, with the read working, repair's verify hashing carries BLANKS of exactly the repo's names, finishes the bring-back, and leaves no marker.
- Runs: [I]. Needs git.

---

## The user's settings (A8, H5, H13, R1, R2)

**T-I187-48 USER's results are unchanged**
- Verifies: A8 (first row), H5, H13, "What stays the user's".
- [I] On USER, these equal GOLD: W13's status output; W11's ignore result (which untracked files are listed); `hooks_prefix` (apply.rs's read of `core.hooksPath`, through W4); W17's blob ids for a CRLF-ending text file and a binary file; the identity read.
- Runs: [I]. Needs git.

**T-I187-49 Ownership decisions stay git's and the user's**
- Verifies: A8, H4, P1.2 S28, P2.2 Y6, K2.6.
- [I] SAFE: resolve gives a roots-keyed project (not `gitRefused`); prepare gives read-only `safeDirectoryOnly`.
- [I] FOREIGN: resolve gives `gitRefused` with its `project.warning`. If the installed git ignores `GIT_TEST_ASSUME_DIFFERENT_OWNER` (PLAIN `rev-parse` on FOREIGN exits 0), the case skips with that reason.
- Runs: [I]. Needs git.

**T-I187-50 Filters the user really has**
- Verifies: A8, H6 "N1 stays the gate", R1.
- [I] LFS: prepare gives read-only `filters`, as GOLD.
- [I] LFSG: status output, W17's blob ids and the chat's mode (a clone, not read-only) equal GOLD; the CONTENT calls blank `lfs` (T-I187-38) and nothing fails for `required=true`.
- Runs: [I]. Needs git.

**T-I187-51 Worktrees and submodules**
- Verifies: A8, P1.2 S26.
- [I] WT and SUBM: resolve's result and W1 to W3's outputs equal GOLD (WT resolves to CLEAN's project; SUBM as its own repo).
- Runs: [I]. Needs git.

**T-I187-52 Replace refs: asked once, then the same project**
- Verifies: A8, R2, settled item 2, S24, S25.
- [I] A temp store seeded with REPLACE's project as today's code wrote it (`rootCommits` = the replaced root, `lastKnownPath` = REPLACE). After the fix, resolve reads the true root, which shares no id with the stored one, so the folder gets S25's one-time ask with that project as its one candidate, and nothing is stored yet. Choosing it returns the same project id and stores the union of both ids; the next resolve reuses the project without asking (A8, R2 as corrected in 0378030).
- Runs: [I]. Needs git.

**T-I187-53 Attribute and exclude files**
- Verifies: A8 (last row).
- [I] USER with its global `core.attributesFile` (marking `*.dat -text`) and global excludes: W11's list and W13's status equal GOLD.
- Runs: [I]. Needs git.

**T-I187-54 A clean repo is byte-identical**
- Verifies: H13, V3.
- [I] Every captured form (S1 to S4, W1 to W24) on CLEAN: exit code, stdout and stderr equal GOLD byte for byte. No exception on CLEAN.
- [I] On REPLACE, only the probe's S4 output differs from GOLD (H13's first exception); W1 to W24 equal GOLD. H13's second exception (a user `diff.submodule`) is pinned in T-I187-55.
- Runs: [I]. Needs git.

**T-I187-55 User settings that share a key with the guard**
- Verifies: H13 (and its second exception), A8, "What stays the user's", R1.
- [I] On LEGIT: every form's exit code and output equal GOLD (W13's status, W9's submodule list, W22's patch ids, the probe's roots); `hooks_prefix` reports the user's global hooks folder; prepare makes the same kind of chat as GOLD.
- [I] A8 pin, H13's second exception: LEGIT with the user's own `diff.submodule=log` and a gitlink change on branch `side` in X2's scan range. W22's output shows the submodule in the `short` form, and its patch ids equal a value pinned in the test: the patch ids of the same commits computed with `diff.submodule=short`, which is also what the clone side gets for the same change. They differ from GOLD, and the case prints that they do. X2's delete scan then counts a task commit carrying that gitlink change as brought back.
- Runs: [I]. Needs git.

**T-I187-56 A driver N1 misses is held, never run**
- Verifies: R1.
- [I] ONE(P11) with N1-SKIP (standing in for a driver named only in git's system attributes file): prepare's status lists the filtered file as modified and copies it in its working-tree form; no `clean` marker. A task edits a different line of it; bring-back holds that file (place.rs's blob-id compare fails) and the checkout's bytes are unchanged.
- Runs: [I]. Needs git.

---

## No regressions, no third runner, wording (A10, A12, H13, H14)

**T-I187-57 Existing targets unmodified and green**
- Verifies: A10, H13.
- [S] `git diff <merge base> -- crates/store/tests/p1_2 crates/agent/tests/p2_2 crates/agent/tests/p2_8` and O6's test files shows no changed or deleted line (new files elsewhere are fine).
- [I] Those targets and the perf probes pass in the PR's CI run; the perf probes' git process counts equal their recorded values (H6 starts no process).
- Runs: [S] + [I]. Needs git.

**T-I187-58 No third runner**
- Verifies: A12, H1, V1.
- [S] A scan of non-test `.rs` files under `crates/` for `Command::new`, `process::Command`, `tokio::process`, `CreateProcess` and `ShellExecute` lists exactly the files in the test's allowlist (`crates/store/src/git.rs`, `crates/store/src/git/run.rs` (moved there by M1 G1), `crates/agent/src/shell/find.rs`, `crates/provider/src/sign_in.rs`, which starts `ant` and is only in a test build (Claude C6 R8), and the non-git launchers already on main), and fails naming any new file. Build scripts (`build.rs`, `crates/protocol/build_id.rs`) are outside it.
- [U] The scan run on a synthetic tree with one extra file that starts a process reports that file.
- Runs: [S] + [U].

**T-I187-59 Public wording**
- Verifies: H14, R8.
- [S] Test function names in both `i187` targets and the commit messages from the merge base to the PR head contain none of `exploit`, `attack`, `malicious`, `hostile`, `payload`, `inject` or `rce`.
- [R] Code comments, test names, commit messages and the PR body state the rule ("checkout reads carry the checkout guard set") and never how a plant works; the fixture's construction is in test code only; this spec and this document land in the same PR as the fix, not before it.
- Runs: [S] + [R].

---

## Submodule output (G, H3, A1)

**T-I187-60 A submodule diff starts no child with the submodule's config**
- Verifies: G and H3 (`diff.submodule=short`), H7, A1 (E6).
- [I] X2's delete scan on ALLX, and W22 replayed alone on ALLX with `side` in range: no `sub-extdiff` marker; W22's output shows `subd` as the short `Subproject commit` lines. Skipped with T-I187-05's reason if E6 was dropped.
- [I] On CLEAN, W22's output equals GOLD byte for byte with the override present (git's default; T-I187-54 covers every form).
- [I] SPY: `diff.submodule=short` is on every checkout call except config reads, and on no `At::Clone` or `At::Nowhere` call (`PATCH_DIFF` unchanged, T-I187-39).
- Runs: [I]. Needs git.

**T-I187-61 A submodule summary in status runs nothing**
- Verifies: A1 (E7), G, H7 (`status` keeps `--ignore-submodules=all`).
- [I] W13 replayed on ALLX (E7 present) and prepare with N1-SKIP: no marker from `subd` or its config. A marker here fails with "status.submoduleSummary plant leaves a marker under the guard: new gap, back to the Fable reviewer".
- Runs: [I]. Needs git.

---

## Count

62 cases, T-I187-01 to T-I187-62. Automatable: all but the [R] parts. [U]: 06, 07, and parts of 01, 08, 09, 10, 36, 46, 58; [I]: 02 to 05, 08 to 10, 13 to 57, 60 to 62 (some with [U] or [S] parts); [P]: 11; [S]: 12, 58, 59, and parts of 02, 40, 41, 57; review only: parts of 15, 59.

## Coverage map (spec clause to cases)

V1: 19, 58. V2: 19, 20, 35. V3: 03, 14, 20, 21, 26, 54. G environment: 06, 13. G arguments: 07, 09; `diff.submodule=short` 07, 12, 60. G filter drivers: 10, 21, 23, 43. G call flags: 24, 41. G neutralisation list: transports 14, 17, 33, 34; filter 21, 23; textconv and diff commands 24, 60; pager 26; fsmonitor 20, 27; hooks 22, 25; alternate-refs 04 (failure direction accepted); `include.path` 20 (INCLUDE), 43; submodule children 60, 61. G "What stays the user's": 07, 08, 48, 53, 55. H1: 14, 20, 22, 35, 39, 58. H2: 06, 09, 13, 35, 40. H3: 07, 09, 35, 40 (mode base may name a guard key; `filter.` keys are guard keys: 10, 40). H4: 16, 42, 49. H5: 08, 36, 48. H6: 10, 11, 21, 23, 38, 43 to 47, 50, 62 (no `filter.` `-c` on a content read: 40; failed read stops: 47, 62; 256 cap and its diagnostics line: 46; crash repair: 62). H7: 23, 24, 41, 60, 61. H8: 07, 12, 35, 40. H9: 14, 16 (placement), 17. H10: 31, 36, 37 (typed `GitFail`, three modes), 39, 46, 47. H11: 05, 31. H12: 17, 33. H13: 04, 18, 32, 48, 54, 55, 57, 60 (second exception: 55). H14: 14 (test name), 59. I187-A1: 02, 05, 46 (cap fixtures), 60, 61. I187-A2: 03, 04, 05. I187-A3: 14, 15, 16. I187-A4: 19, 20, 21, 22. I187-A5: 27 to 31. I187-A6: 33, 34. I187-A7: 22, 35 to 41. I187-A8: 48 to 53, 55 (the `diff.submodule` pin). I187-A9: 10, 43, 44. I187-A10: 57. I187-A11: 01. I187-A12: 58. R1: 50, 55, 56. R2: 52. R3: 15, 17, 18. R4: 32, 39. R5: 29, 45. R6: GOLD convention (re-recorded when the base moves); otherwise process (review only). R7: 31. R8: 59. Settled item 1: 12. Settled item 2: 52, 54. Settled item 3: 21, 38. Test agent's questions: Q1 05, 23 to 25, 31, 60, 61; Q3 35, 40; Q4 10, 40; Q5 37; Q6 47; Q7 46; Q9 04; Q11 54, 55. P2.2 N1 as the gate: 28, 50. P1.2 S28 and P2.2 Y6: 49.

**Not covered here, by design:** the M1 spec's cross-package line (M1's own tests); a git older than 2.45.2 (H12 is shown by A6's variants, not by an old binary); a driver named only in git's real system attributes file (R1 is covered with N1-SKIP standing in, T-I187-56).

## Spec questions

Every question is ruled (Fable, 18 Dec: Q1 to Q10 in `fable-i187-testq.md`, Q11 in 61de4e2); each row ends with the ruling, and the cases follow it.

| Q | Question | Ruling and the cases that follow it |
| --- | --- | --- |
| Q1 | A1 had no plant for a smudge-only driver, `log.showSignature` with `gpg.program`, `diff.<x>.command` and `diff.external`, the repo's own `uploadpack.packObjectsHook`, or hooks. | SETTLED: none is a gap, all five are A1 plants. Fable also found `diff.submodule`: `diff.submodule=short` is added to H3's list, and A1 gains the `diff.submodule=diff` submodule plant (dropped with a line if its control never fires) and the `status.submoduleSummary` plant (a marker under the guard goes back to Fable). E1 to E7; T-I187-05, 23 to 25, 31, 60, 61. |
| Q2 | How does A4's capture reach W5? | TEST-ONLY: a path value git can't expand; if Git for Windows doesn't fail on it, a spy-git seam fails W4's `--path` read. T-I187-19. |
| Q3 | `CheckoutNeutral`'s base sets `core.hooksPath` to the no-hooks folder, a guard key. | SETTLED: a mode's own base may name a guard key; the folder stays and the guard's `NUL`, last, wins (H3). T-I187-35, 40. |
| Q4 | Are `filter.<x>.*` keys guard keys? | SETTLED: yes; no call-specific value names one, and no `-c` on a content read does, since a `-c` value is read after the `GIT_CONFIG_COUNT` ones (H3, H6). The lab check of the read order stays, recorded only. T-I187-10, 40. |
| Q5 | What does H10's refusal look like, and does it cover `CheckoutNeutral`? | SETTLED: a typed `GitFail` before any process starts, `starts()` unchanged, in all three checkout modes (H10). T-I187-37. |
| Q6 | The read that supplies driver names fails. | SETTLED: no content read runs; the operation ends with that read's error. An empty list only when the read succeeded and found none (H6). T-I187-47. |
| Q7 | A cap on driver names? | SETTLED: at most 256; with more, the content read is refused as H10's missing-names case and the operation stops; names are never dropped (H6). T-I187-46 (256 runs, 257 refused). |
| Q8 | Is W16's own environment enough for the upload-pack child's `GIT_NO_LAZY_FETCH`? | TEST-ONLY: yes; the proof that matters is W16 on the planted repo leaving no marker. T-I187-31. |
| Q9 | The empty `core.alternateRefsCommand` may fail rather than fall back. | SETTLED: accepted, with its failure direction stated in G; a call that would advertise alternate refs goes to review first. Exit code recorded only. T-I187-04. |
| Q10 | When are goldens recorded? | TEST-ONLY: at the PR's merge base, re-recorded only when the base moves; always produced by running the code without the fix, never copied from the fixed code's output. GOLD convention. |
| Q11 | With a user `diff.submodule` other than `short`, W22's patch ids change from today's. | SETTLED: H13's second exception; W22's output, and so its patch ids, follow `short`, as the clone side's already do. Pinned under A8 in T-I187-55; T-I187-54 names it. |

## Automation

Phase 2, 18 Dec, against the coder's 1e4d26e and cf36ae1. Two targets, each run whole through `scripts/ci-like.ps1`:

- `crates/store/tests/i187`: `fx.rs` (the A1 builder, shared with the agent target by `#[path]`), `guard.rs` (06 to 10), `probe.rs` (01 to 05, 14 to 18, 33, 34, 49, 52, 54), `statics.rs` (12, 41's [S] part, 58, 59).
- `crates/agent/tests/i187`: `k.rs` (a P2.2 lab holding fixture repos, the flows, the spy calls read back), `calls.rs` (19 and 20, 35, 36, 39, 41), `flows.rs` (03 on the flow repo, 27 to 30, 43, 45 to 47, 62).

How the stand-ins work:

- **N1-SKIP** is real: an untracked `x/.gitattributes` listed in `info/exclude`. git honours it; N1 reads only tracked, untracked-not-ignored, `info/attributes` and global attributes files, so it misses it. The flow repo uses it so prepare and bring-back reach W13, W17, W23 and W24 with live drivers, and the task changes a filtered file.
- **GOLD** is approximated by running the probe's base flags without the guard (T-I187-14, 54), and by the house targets passing unmodified (57).
- **A4's capture** comes from one flow on the flow repo through the spy git, whose real git reads no system config and an empty global; each checkout call is replayed with the fixture's paths and the repo's own BLANKS. A replayed call that names a temp path already gone is skipped. Calls that read stdin replay with stdin closed.
- The runner is crate-private, so H10's missing-names refusal (37) and the [U] parts of 36 and 46 are not reachable from the targets; 37 is left to review; the spy shows every content read the flows make stating BLANKS (43, 45).

**Re-recorded digest (19 Dec).** `perf_same`'s row `23a-regexp-128` (T-PERF-23a) fails every plain config read. Prepare used to carry on with no keys; H6's "A failed read stops the operation" now ends it `readOnly` / `gitRefused` with no clone, which is what T-PERF-23a already expected, so that one digest was recorded again. The row no longer gets as far as bring-back; T-I187-47 covers the read failing only there.

Not automated here: 11, 13, 21's per-form split, 22 to 26, 31's upload-pack child check beyond "no marker", 32, 37, 38's LFSG row, 42, 44, 48, 50, 51, 53, 55 to 57, 60, 61. T-I187-05 records E6 and E7 controls instead of asserting them.
