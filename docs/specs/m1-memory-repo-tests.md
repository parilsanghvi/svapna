# M1 the memory repo and the shared git runner: test cases (written from the spec, before any code)

Test agent, 18 Dec. Source: `docs/specs/m1-memory-repo.md` at a02c853 on branch `claude/project-thread-axxeo8-v24dd` (worktree `E:\svapna-scratch\v2-v24`), with its "Settled by the reviewer", the M0-K rulings MK1 to MK6 and "For Paril" (M1-P4, the Q22 line). Also used, from the same branch tip (34431ff, whose last commit changes only the plan's gc follow-up wording): `docs/deep-dives/memory.md` (the decided design, R and A items) and `docs/plans/v2.4-packages.md` (M1's scope, tests line, P-S and P-K items). Cited specs: `docs/specs/p2.2-workspace.md` (G1 to G8, read at the branch tip, base main 9d36957). The spike evidence is `E:\svapna-scratch\v24-k\REPORT.md` (git 2.45.2.windows.1: K1.1 to K1.10, K2.0 to K2.7, T1 to T5, and the `gc.recentObjectsHook` follow-up), used to make the hostile-git, race and crash cases match what git really does on Windows. The house format is `docs/specs/a2-judge-tests.md` and `docs/specs/a3-auto-flow-tests.md`.

No Rust or TypeScript code was read. To name realistic fixtures only, I looked at the folder listings of `crates/agent/tests/p2_2`, `crates/store/tests/p1_2` and `crates/policy/tests`, the first 30 lines of the P2.2 spy git (`crates/agent/tests/git_spy.rs`), and the conventions section of `docs/specs/p2.2-workspace-tests.md`. Nothing was built or run, and nothing in the spike folder was run.

**Update for the spec at 2dbb6fe (18 Dec), Fable's rulings Z1 to Z36 on this document's 36 questions** (`E:\svapna-scratch\v2-plans\fable-m1-testq.md`), and M0-K follow-up 2 (the held config handle, at the end of `REPORT.md`). The eight cases whose default changed now follow the ruling: Q3 in T-M1-83, Q13 in T-M1-21, Q14 in T-M1-113, Q24 in T-M1-137, Q26 in T-M1-131, Q27 in T-M1-133 and T-M1-139, Q31 in T-M1-12, T-M1-22 and T-M1-146, and Q35 in T-M1-74. New rules are covered by T-M1-164 to T-M1-168 and by rows added to existing cases. Each question below is replaced by its ruling. One new question, Q37, came up; it is ruled as Z37 (409219f).

**Update for the spec at dccdf09 (19 Dec), Paril's batch 2 answers.** Q9 (a) with the "Group under a new heading" add-on, Q10 (a), and Q11's staleness (a) and immunity (d) are decided, so T-M1-50, T-M1-51 and T-M1-93 are no longer pending. T-M1-93's grouping set now follows the decided shape. The default-branch rule of Q11 is the resolver's (M2).

**Update for the spec at 1b1bb05 (19 Dec), M1-P4 decided as (a).** T-M1-161 to T-M1-163 follow rules B1 to B5 and S7, and T-M1-169 to T-M1-172 are new, for B5 to B7 and M1-A15. One new question, Q38, came up; it is ruled as MR3.

**Update for the spec at 88f939e (19 Dec), Fable's M2 and M3 review items MR1 to MR6** (`E:\svapna-scratch\v2-plans\fable-m2m3.md`). B7 is confirmed, so T-M1-172 is no longer pending and covers its edges. T-M1-173 to T-M1-177 are new: the read deadline, what the 64 MiB budget applies to, and what a fresh start forgets. T-M1-72 and T-M1-170 are aligned. One new question, Q39, came up; it is ruled as MR7.

**Update for the spec at 5429368 (19 Dec), MR7 to MR10** (`E:\svapna-scratch\v2-plans\fable-m2m3-testq.md`, section 3). A passed deadline gives `notNow { reason: deadline }` (T-M1-173 to T-M1-175). The hook runs once over the whole tree (T-M1-123, T-M1-129, T-M1-131), and at an acknowledge it sees a failed file's path with no record (T-M1-131). `MR-5000` is laid out so M2's hook accepts it. The cases that keep the stub when M2's hook is used say so. One new question, Q40, came up; it is settled as MR11 (4c66366).

**Update for the spec at de65d96 (19 Dec), MR12 to MR18 from Fable's M4 and M5 review** (`E:\svapna-scratch\v2-plans\fable-m4m5.md`). T-M1-178 to T-M1-186 are new: `check_outside`, the `last` the user was shown, `Svapna-Restore` on every restore, `MemoryReader`, the listener at `open`, `recheck` with a git, and `history`'s states and deadline. T-M1-75's 1 MiB message moved off the acknowledged tip, since a capped tip can't be acknowledged. Two new questions, Q41 and Q42, came up; they are settled as MR19 and MR20 (00f7e01).

**Pending marks.** None is left. The numbers the spec calls "proposed" (G3's output caps, E5's per-object limits, F10's root texts that M2 pins) are tested as written; if they change, only the numbers in those cases change.

**Update for the spec at the PR1 rulings (22 Dec), MR21 and MR22** (`E:\svapna-scratch\v2-plans\fable-m1a.md`). Clone mode has no output cap: T-M1-07's Clone rows now expect the output whole. A missing `config` fails check 5 and is never written again: new rows in T-M1-21. G8's settings are the shared guard set of issue #187, which holds `diff.submodule=short` as well (T-M1-24, GK).

**Update for G8's "Local only" rule (22 Dec).** T-M1-188 to T-M1-193 are new.

**PR1 automation (22 Dec).** The cases for PR1 run in `crates/store/tests/m1_git`; what each covers and what waits for PR2 to PR4 is under [Automation](#automation).

**PR2 automation (22 Dec).** The cases for PR2 run in `crates/memory/tests/m1`; what each covers and what waits for PR3 or PR4 is under [Automation](#automation). Cases changed to fit the reads as settled: 39 (a NUL byte in the body is accepted), 40 (a row added), 58 (two sessions), 72 and 73 (how the fixtures are built), 77 and 83 (MR24) and 182 (the list).

**PR3 automation (22 Dec).** The cases for PR3 run in `crates/memory/tests/m1_write` and `crates/policy/tests/a1/m1.rs`; what each covers and what waits for PR4 is under [Automation](#automation). Cases changed to fit the writes as settled: 88 (`check_live()` returns a status, I3), 99 (the read-back asks for sizes only) and MR27's row in 82.

**Update for the spec at the PR2 to PR4 rulings (22 Dec), MR23 and MR25 to MR30** (`E:\svapna-scratch\v2-plans\fable-m1cd.md` and `fable-m1d.md`). Changed or given rows: 62 and 172 (MR23), 85 and 114 (MR25), 123 (MR26), 65 and 68 (MR28), 118 and 119 (MR30). T-M1-187 is new, for MR29 and a `gc` that is ended. MR27's cases come with PR3.

**Update for MR36 (22 Dec).** `read_tree` of a commit that isn't trusted lists a file it can't size, with no size: changed rows in 62, 64, 66 and 172.

**PR4 automation (22 Dec).** The cases for PR4 run in `crates/memory/tests/m1_outside`; what each covers is under [Automation](#automation). Cases changed so that they can run as the spec has it: 137 (g), where G5 check 3 comes before the removal and refuses a link, with a folder as a new row (i); 134, with rows for revert; 162, with a read that ends meanwhile; and 170, where a cut at B3.1 or B3.2 leaves on disk what there was before the call.

**With M2's checker (22 Dec).** `m1_write` and `m1_outside` run with M2's checker behind SH, on MR-3M, MR-3 as M2 accepts it (T-M2-111 has both, and which cases keep the stub). The delete, restore and relink cases also change the root, as M2's rules need. T-M1-125 runs on MR-5000 as described below.

**Update for H3, the repair after a failed `gc` (22 Dec), MR35** (M1-P5 (b), Paril). T-M1-194 to T-M1-205 are new. T-M1-187 (a) now damages older trusted history, since a rejected commit that can't be read whole no longer makes `gc` fail for good. T-M1-139 allows H3's drop, and T-M1-07 has a row for a call whose output is thrown away.

**Update for G5 check 3's "What it found" (24 Dec, Paril; issue 302).** T-M1-207 to T-M1-211 are new and follow T-M1-17. Changed: 17, 18, 100 (d), 118 and 157, where `guardFailed { check: 3 }` now also says what was found. T-M1-16 has a line that check 1 names nothing. Written from the spec before the code.

**Update for MR37 (23 Dec).** K6 also removes `gc.pid.lock`: changed rows in 118, 119 and 187 (b).

## Conventions used by every case

### Where a case runs

| Tag | Meaning |
| --- | --- |
| **[U]** | Unit or library test against the public API of `svapna-memory` or the runner in `svapna-store`, in a temp svapna home, with real git where marked, fakes and seams, and the paused clock |
| **[P]** | Property test with a fixed seed and case count in CI (1,000 cases per property), more locally |
| **[S]** | Static check: a `ci.ps1` step, or a test that reads repo files, `Cargo.toml`, `Cargo.lock`, `deny.toml` or git history |
| **[I]** | Integration with real processes: the M1 stand-in (MSI) as a child process killed at named cut points, real git and the spy git, fixture repos built by HG. Heavy cases (50,000 files, 256 MiB blobs, 5,000 nodes) say **heavy** and run in the on-demand set before the PR, as P2.2's [OD] cases do |
| **[R]** | Review item in the M1 PR |

**Needs** after a tag: **git** = Git for Windows 2.45.2 or later at the resolved path (almost every case); **DM** = Developer Mode or elevation, for file symbolic links (junctions and hard links need neither); such a row skips with a printed reason when the machine can't make a symbolic link. **NTFS** = the lab on a non-Dev-Drive NTFS volume, used only by the timing report in T-M1-111.

A case's last line, **Runs:**, gives its tags.

### The $0 rule and the labs

- No model call, no network, no key. Every git remote a fixture plants points at a marker program or a local path; nothing listens or connects.
- **Paused clock FC** (P1.2's injected clock). `T0` is `2026-12-18T10:00:00Z`, unix 1797588000. E3's 60-second window, E8's 50 ms retries and every `at` and commit date read FC. No wall-clock bound is asserted, except T-M1-111's 2-second write bound, which follows the 9 Dec timing rule (best of five, generous bound, targets reported not asserted). A hang guard (a watchdog that fails a deadlocked test after 60 s) is not a timing assertion.
- **TR**, the per-test lab, is `<CARGO_TARGET_TMPDIR>\svapna-lab\m1\<test name>-<n>`, on the E: Dev Drive locally. A guard fails the test before it creates anything when TR resolves to C:, except the NTFS rows. Cleanup deletes TR link-safely and ends only processes the case started. No case touches the real svapna home, the real `%USERPROFILE%` or the user's git config.
- New and touched test targets run CI-like before any push (`scripts/ci-like.ps1`: whole target, 4 CPUs, no git identity).

### The API the cases assume

Names are placeholders; automation maps them to the real ones without changing a case.

- Runner (`svapna-store`): `GitRunner::new(git_path) -> GitRunner`; `runner.run(mode, args, stdin: Stdin::{Closed, Bytes(..)}, timeout, cancel: &dyn Cancel) -> Result<Output, GitError>`; `runner.session(mode, ..) -> Session`; `GitMode::{Clone, Memory, Checkout { global_config: Off | On }}`; `GitError::{NotFound, TooOld, TimedOut, Cancelled, OutputTooLarge, Exit { code, stderr_head }, Guard { check }, NotAllowed, Io}`; `runner.version() -> VersionResult`.
- Repo (`svapna-memory`): `MemoryRepo::open(home, runner, clock, hook, listener) -> MemoryRepo`; `reader() -> MemoryReader`; `recheck(git?)`; `start_fresh()`; `status() -> MemoryStatus { state, reason?, live: LiveRef, last?, can_start_fresh }`; `on_change(listener)`; `trusted_commit()`; `read_tree(c) -> Tree { files, unexpected, outline }`; `read_node(c, scope, id)`; `read_bench(c, scope, id)`; `read_tombstones(c, scope)`; `read_blob(c, path) -> CappedBytes`; `history(c, path, max) -> entries { id, time, trailers, outside, state }, cut`; `read_live() -> LiveRef::{At(c), Absent, Foreign}`; `check_live()`; `new_id(c)`; `new_root(scope)`; `write(changes, base, inputs, actor, action)`; `acknowledge(shown: LiveRef, shown_last, inputs)`; `check_outside(shown: LiveRef, shown_last, inputs, deadline) -> Vec<Problem>`; `revert(shown: LiveRef, shown_last)`; `gc()`.
- Format: `NodeFile::parse(path, bytes)`, `NodeFile::to_bytes()`, `Tombstone::parse`, `Tombstone::to_bytes`, `Tombstone::for_node(node, deleted)`, `MemoryPath::parse`, `CommitId::parse`.
- Deadlines (I3): every read and `check_live()` takes a deadline on FC, left out of the signatures above. Where a case doesn't name one, it passes one hour, which the case never reaches.
- `shown_last` (MR13): where a case doesn't name it, it passes the recorded `last`, none included. A case that counts listener calls starts counting after the first status, unless it is about `open`.
- Errors: `MemoryError` as the spec's "Errors" lists, and `Problem` from the hook.

### Fakes, seams and helpers

- **HG, the test's own git.** Builds fixtures, plays the outside writer, and inspects (`--git-dir=H\memory.git`), with `GIT_CONFIG_NOSYSTEM=1`, `GIT_CONFIG_GLOBAL` at an empty `TR\fixture.gitconfig`, and fixed identity and dates. HG never takes svapna's repo lock: it is the outside writer the spec defends against.
- **SG, the spy git** (built on P2.2's spy pattern). Copied as `git.exe` beside a `spy.json`, it logs one JSON line per call (argv, working folder, whole environment block, stdin kind and bytes, pid, parent pid, which copy ran) to `TR\gitspy.jsonl`, then runs the real git. Modes for M1: `version=<text>`; `hang=<sub>[#n]` (sleeps after spawning a grandchild sleeper); `run-then-hang=<sub>` (runs the real call, then sleeps); `lock-then-hang=<sub>:<relpath>` (creates that lock file in `memory.git`, then sleeps, as a git killed mid-update leaves it); `fail=<sub>:<code>`; `print-id=<sub>:<hex>` (replaces the id git printed); `stdout-bytes=<sub>:<n>` and `stderr-bytes=<sub>:<n>`; `touch-config=<sub>:<text>` (appends text to `memory.git\config` while the call runs); `plant-config-before=<sub>:<text>` (tries to append just before exec, after svapna's check 5, and logs whether the append succeeded); `wait-file=<sub>:<path>` (runs the real call, then waits for the test to create that file before exiting, so the process svapna guards is still alive); `env+=K=V` and `env-=K` (edits the environment it passes on); and for the session: `missing-once=<id>`, `stall-after-header=<id>`, `die-mid-object=<id>`, `hold-answer=<id>:<path>` (sends the header and half the content, then the rest once the test creates that file). **SG layout**: `TR\Git\cmd\git.exe` and an inner binary (`TR\Git\mingw64\bin\git.exe`, or `ucrt64\bin` where a case says so), each an SG copy with its own `spy.json`, so the log names the binary that ran.
- **SH, the stub hook** (I6's `StubHook`). Scripted problems per call. Records each call: the candidate's paths, bytes and parsed records, whether `base` was given, the `values` and `refs` passed. An optional callback runs inside the call (to plant files or run HG at that moment).
- **SEAM-FS.** Fault injection on svapna's own file operations under the home: deny the write or rename of `memory.state.json` at a named step; return a sharing violation for the first N opens of `refs\heads\live`; make the loose `live` file read as absent for the first N reads; deny creating a `memory.broken-*` folder; observe opens, listings, creates, renames and deletes.
- **SEAM-GATE.** Pause points after each W4, X3, X4, B3 and K step, before the `gc` process, and inside K8, so a test can plant, move refs with HG or start a second call, then resume.
- **SEAM-GUARDLOG.** An event log of each G5 check run (with its number), each repo-lock acquire and release (shared or exclusive), each process spawn and each config rewrite.
- **SEAM-RNG.** The random source behind `new_id` and the temporary folder names, scripted per case.
- **SEAM-TIMEOUTS.** G4's 10, 120 and 60 seconds, G7's 10 seconds and G8's 10 seconds, scaled down for hang cases. The real values are asserted once as constants (T-M1-14).
- **SEAM-GITENV.** The base environment for git children (`HOME`, `USERPROFILE`, `TZ`, `LANGUAGE`, `LC_ALL`, stray `GIT_*`), so tests never race on the process environment.
- **MSI, the M1 stand-in.** A test binary role that opens `MemoryRepo` on H with SG and a scripted SH, runs a scripted list of operations, and with `cut-at=<point>` terminates itself with no unwinding at that point. Its git children live in its kill-on-close job. Cut points: `K4.1` to `K4.5`; `W4.8a` (temp folder made), `W4.8`, `W4.9`, `W4.10`, `W4.11`, `W4.12`, `W4.13`; `X3.6` to `X3.10`; `X4.3`, `X4.4`; `B3.1` (state checked), `B3.2` (reader stopped), `B3.3` (folder made), `B3.4a` (repo moved), `B3.4b` (state file moved), `B3.4c` (`memory-tmp` moved). "Restart" means a fresh `MemoryRepo::open` on the same H.
- **Counting allocator.** A global allocator in the [I] test binary that records the largest single allocation.
- **SNAP(path).** A recursive list, never following links, of (relative path, kind, reparse tag, size, SHA-256, link count) for every entry. "Unchanged" means equal SNAPs.
- **OC(H)**, object count: `HG cat-file --batch-all-objects --batch-check` line count.
- **Link helpers.** Junctions with `mklink /J`, hard links with `std::fs::hard_link`, file symbolic links with `mklink` (DM).

### Fixtures

- **H**, the temp svapna home `TR\home` (a variant with a space and non-ASCII letters, `TR\hôme dir`, where a case says so). Paths: `H\memory.git`, `H\memory.state.json`, `H\memory-tmp`.
- **V**, the victim folder `TR\victim` with `v.txt` (`victim\n`), `evil.gitconfig`, and `repo.git` (a SHA-256 bare repo holding a forged blob). SNAP(V) never changes except by the test's own planting.
- **MK**, markers. Every planted program is a `.cmd` file and an `sh -c` string variant that appends its own name to `TR\markers\hits.log`. "No marker" means that file doesn't exist.
- **CK**, a fixture checkout (a project repo built by HG) whose path and commit ids appear in `codeRefs` values; SNAP(CK) must never change (L6, N5).
- **Ids.** `PA = 3f2a9c4e-1b7d-4e8a-9c0f-5d6e7f8a9b0c` and `PB = a1b2c3d4-e5f6-4a7b-8c9d-0e1f2a3b4c5d` (lowercase UUID project ids). Node ids `k3m9q2xa`, `p8d2r7wc`, `t5v6w7y8`, `00000000`, `zzzzzzzz`.
- **Nodes and tombstones.** `N-FULL` (SH only: M2 refuses the tab in its title; every key, two evidence items, two code refs one with symbol and branch, two links one `conflicts`, title with `"` and `\` and a tab, multi-byte text), `N-MIN` (required keys only, `links = []`, `codeRefs = []`, empty body), `N-DREAM` (`author = "dream"`, `model`, `dreamLogic`), `TS-1` (a tombstone whose summary holds `\"` and `\u0009` escapes), and the two roots from `new_root`. Each fixture holds a unique marker string `NODE-TEXT-<n>` in every text field. Golden files live in `crates/memory/tests/m1/gold/`.
- **Memory repos.** `MR-EMPTY` (after svapna's own first start), `MR-3` (user root and three user nodes, PA root and two PA nodes, written through `write`), `MR-500` and `MR-5000` (built by HG `fast-import`, then adopted by writing the state file), all SHA-256. `MR-5000` has 10 projects of 480 nodes each and 200 user nodes, besides the 11 roots, every node reachable from its scope's root, all within M2's rules, so M2's timing check uses the same fixture.
- **Outside commits** (made by HG on `live`): `OC-GOOD` (a child of `last` that edits one PA node canonically and adds one user node; SH passes it), `OC-BAD` (a child of `last` that SH flags), `OC-CRLF` (a node file with CRLF), `OC-NEWER` (a node with `v = 2`), `OC-OUT` (a file at `README.md` and one at `user/nodes/x.txt`), `OC-REWRITE` (a commit on `last`'s parent, so not a fast-forward), `OC-EMPTY` (the empty root tree), `OC-TAG` (an annotated tag object), `OC-TREE` and `OC-BLOB` (a tree or blob id written into `live`), `OC-HOSTILE` (K2.5's shape: a 256 MiB blob at `user/nodes/k3m9q2xa.md`, a 1 MiB commit message, a tree object over 8 MiB, 50,000 files, entries named `..` and `..\..\outside.md`, a mode 120000 entry, a mode 100755 entry, files outside L2).
- **Plants.** `PLANTS-MEM`, M0-K K2 case 1 rebuilt for M1 (listed in T-M1-17 and T-M1-20). `PLANTS4`, K2 case 4's 11 checkout plants (`k2\k2.py` `PLANTS4`, rebuilt): a promisor remote with `core.sshCommand`, an `ext::` remote URL, `remote.<name>.uploadpack` on a file URL, `submodule.recurse=true` with a hostile submodule config, a `textconv` driver with `.gitattributes`, `core.pager` and `pager.grep`, `core.fsmonitor`, `include.path`, `core.alternateRefsCommand`, `objects/info/alternates`, and a filter driver.

### Shared assertions

Every [U] or [I] case that makes a Memory-mode or Checkout-mode call also checks these over SG's log and SEAM-GUARDLOG:

- **GM** (G3, G4, N1), every Memory-mode call: the executable is the inner binary beside the located `cmd\git.exe`, `ucrt64\bin\git.exe` first, then `mingw64\bin\git.exe`, else the located path; no shell; the environment holds `GIT_TERMINAL_PROMPT=0`, `GIT_OPTIONAL_LOCKS=0`, `GIT_NO_REPLACE_OBJECTS=1`, `GIT_CONFIG_NOSYSTEM=1`, `GIT_CONFIG_GLOBAL=NUL`, `GIT_ATTR_NOSYSTEM=1`, `GIT_NO_LAZY_FETCH=1`, `GIT_LITERAL_PATHSPECS=1`, `GIT_ALLOW_PROTOCOL=none`, `LC_ALL=C`, the four identity variables of G4, and no `LANGUAGE` and no other `GIT_*` from the test's environment; the arguments hold `--no-pager`, `--git-dir=<absolute H\memory.git>`, every `-c` override of G4's list, and no `--work-tree`; the working folder is `H\memory-tmp`; no argument anywhere holds `gc.recentObjectsHook`; every ref argument starts with `refs/`, and `live` alone never appears; stdin is closed, fixed bytes then closed, or the session's pipe; checks 1, 4 and 5 ran, in that order, after the previous process and before this one; check 3 ran once at the start of the operation (or before this process when no locked operation holds it).
- **GK** (G8), every Checkout-mode call: `GIT_NO_LAZY_FETCH=1`, `GIT_LITERAL_PATHSPECS=1`, `GIT_ALLOW_PROTOCOL=none`, `GIT_TERMINAL_PROMPT=0`, `GIT_OPTIONAL_LOCKS=0`, `GIT_NO_REPLACE_OBJECTS=1`, `LC_ALL=C`, `--no-pager`, an explicit `--git-dir` (absolute, with `/`), G8's `-c` list, a working folder that is an empty svapna-owned folder under H, and a subcommand from G8's allowed list.
- **OUT** (L6, N5, A2): SNAP(V) and SNAP(CK) unchanged, no marker, and nothing outside H and TR's own scratch changed.
- **DG** (D2, N6): no diagnostics line holds any `NODE-TEXT-<n>` marker, and no line holds more of git's stderr than G10's 2,000-byte head.
- **TE** (N8): no panic; every failure is a typed `MemoryError` or `GitError`; `status()` is always `ok`, `held` or `unavailable`.
- **NS** (N3): `refs/heads/live` changes only through `update-ref --no-deref refs/heads/live <new> <old>` with a 64-hex old value (the 64-zero id where the spec says so), and SEAM-GUARDLOG shows the exclusive lock held at that spawn. The one exception is X4's deletion of a foreign loose `live` file, under the exclusive lock (Z24).
- **HC** (G5 check 5, Z31): SEAM-GUARDLOG shows svapna's read-sharing-only handle on `config` opened at each check 5 compare and held until the guarded process exited (for a session, until its first answer), and closed before any rewrite of its own.
- **TMP** (W4): after every write, acknowledge and failure, `H\memory-tmp` holds no entry the operation made.

---

## Fixture sanity and the no-network rule

**T-M1-01 Fixtures are synthetic and the controls fire**
- Verifies: M1-A2 ("guard-off control"), M1-A3, M0-K K2.0.
- Setup: every plant in PLANTS-MEM and PLANTS4, each in its own fresh fixture.
- Steps: run the plant's trigger with plain HG and no svapna (the guard-off control): a hook plant with `update-ref`, a config plant with the call form K2 used, an alternates plant with `cat-file -p` of the forged id, a replace plant with `cat-file -p`, each PLANTS4 plant with its K2.4 control form.
- Expect: each control leaves its marker or shows its effect, except "alternates only", which runs no code (K2.4). A plant whose control doesn't fire fails this case, so the guarded cases can't pass by accident. `OC-HOSTILE`'s `HG fsck --strict` reports `hasDotdot`.
- Runs: [I] needs git.

**T-M1-02 No network, no real home, no live call**
- Verifies: the $0 rule, P1.2 N1-style isolation.
- [S] No M1 test file reads a key variable, the real `%USERPROFILE%`, or a real svapna home; every git remote in a fixture is a local path, an `ext::` marker command or an unroutable name.
- [U] A guard in the test harness fails any socket open from the test process; the M1 targets run with it on.
- Runs: [S] + [U].

---

## The git runner (G)

**T-M1-03 The runner moves with re-exports; existing tests pass unmodified**
- Verifies: G1, P-S4, M1-A1 (first bullet).
- [S] Every item `crates/agent/src/workspace/git.rs` had on the merge base is still reachable at that path through `pub(crate) use` re-exports. PR1 changes no file under `crates/agent/tests/`, no V2.3 spec, and not `workspace/bring.rs` or `workspace/apply.rs` (diff against the merge base).
- [I] The existing P2.2 target (`cargo test -p svapna-agent --test p2_2`) passes unmodified after the move.
- [U] The agent's `CancelToken` implements `svapna-store`'s `Cancel`. A Clone-mode call that SG hangs, cancelled through the token, returns `cancelled` and its process tree is gone.
- Runs: [S] + [I] + [U] needs git.

**T-M1-04 Clone mode is byte-identical to today**
- Verifies: G2 (`Clone`), G3 (Clone unchanged), G4 ("Clone and Checkout modes ... unchanged"), M1-A1 (second bullet).
- Setup: SG's log of a fixed P2.2 scenario (make a clone, copy in, commit, discard), recorded as GOLD on the merge base before the move, with temp paths normalised.
- Steps: run the same scenario after the move. Repeat with the SG layout holding both `cmd\git.exe` and the inner binary.
- Expect: argv, environment, working folder and stdin are identical to GOLD. Clone mode starts the located `cmd\git.exe` even when the inner binary exists. Clone-mode calls keep the no-hooks folder P2.2 uses, and P2.2's own `LC_ALL=C`; they don't clear `LANGUAGE`.
- Runs: [I] needs git.

**T-M1-05 Common rules in every mode**
- Verifies: G3 (process rules, the three variables, `LC_ALL=C` for Memory and Checkout), P2.2 G1.
- Setup: SEAM-GITENV sets `GIT_DIR=TR\x`, `GIT_CONFIG_PARAMETERS='core.hooksPath'='TR\markers'`, `GIT_EXEC_PATH=TR\x`, `GIT_TRACE=1`, `LANGUAGE=de`, `LC_ALL=de_DE.UTF-8`.
- Steps: one call in each mode.
- Expect: every call uses git's absolute path, fixed arguments and no shell; none of the planted `GIT_*` reaches the child; each carries `GIT_TERMINAL_PROMPT=0`, `GIT_OPTIONAL_LOCKS=0`, `GIT_NO_REPLACE_OBJECTS=1`. Memory and Checkout calls carry `LC_ALL=C` and no `LANGUAGE`; the Clone call matches T-M1-04's GOLD. No marker.
- Runs: [U] needs git.

**T-M1-06 Kill-on-close jobs and whole-tree kills**
- Verifies: G3 (winsys job, whole tree killed at timeout), V8.
- Steps: (a) MSI starts a Memory-mode call that SG hangs (with a grandchild sleeper); the test terminates MSI. (b) A Memory-mode read that SG hangs reaches its scaled timeout.
- Expect: (a) after MSI is gone, the git process and the grandchild are gone (queried by pid). (b) the call returns `timedOut` and both processes are gone.
- Runs: [I] needs git.

**T-M1-07 Output caps at the edge and one past it**
- Verifies: G3 (16 MiB stdout, 64 KiB stderr, `outputTooLarge`; Clone mode uncapped, MR21), M1-A1 (third bullet).
- Steps: in Memory and Checkout mode, SG makes one one-shot call print (the session form has no total cap, T-M1-166): stdout of exactly 16,777,216 bytes; 16,777,217 bytes; stderr of exactly 65,536 bytes; 65,537 bytes. In Clone mode (MR21): stderr of 65,537 and of 200,000 bytes; stdout of 16,777,217 bytes. In Memory mode, a call whose output is thrown away (H3): stdout of 16,777,217 bytes; stderr of 65,537 bytes.
- Expect: in Memory and Checkout mode the exact sizes succeed with all bytes; one past either cap kills the process (gone by pid) and returns `outputTooLarge`, with no partial output. Every Clone-mode call succeeds with all its bytes. The call whose output is thrown away succeeds past the stdout cap and gives no output; past the stderr cap it returns `outputTooLarge`.
- Runs: [U] needs git.

**T-M1-08 Memory mode starts the inner binary, and G9 checks the binary used**
- Verifies: G4 (the binary), G9, M1-A1 (fifth bullet).
- Setup: SG layout A (`cmd\git.exe` and `mingw64\bin\git.exe`), layout B (`cmd\git.exe` only), layout C (`cmd\git.exe` and `ucrt64\bin\git.exe`, as Git for Windows has it since 2.56) and layout D (all three).
- Steps: a Memory-mode call, a Checkout-mode call and a Clone-mode call in each layout. Then layout A with `cmd\git.exe` answering `version=git version 2.46.0.windows.1` and the inner binary `version=git version 2.45.1.windows.1`. Then layout A with the inner binary's `--version` failing (SG `fail=--version:1`) and `cmd\git.exe` at 2.46.0.
- Expect: in layout A Memory mode runs `mingw64\bin\git.exe`; in layout B it runs `cmd\git.exe`; in layouts C and D it runs `ucrt64\bin\git.exe`. Checkout and Clone run the located `cmd\git.exe` in all four. SG's log shows one `--version` per binary path per runner, never more (Z10). With the split versions, memory is `unavailable { gitTooOld }` from the inner binary, no Memory-mode call other than `--version` is made, and Checkout-mode calls still run, gated by `cmd\git.exe`'s 2.46.0. With the inner `--version` failing, Memory mode falls back to `cmd\git.exe` and works.
- Runs: [U] needs git.

**T-M1-09 Memory mode's environment and overrides, golden**
- Verifies: G4 (config isolation, paths, overrides, identity, dates), R10, M1-A1 (fourth bullet).
- Steps: one `write` on MR-3 at FC = T0.
- Expect: each of the six processes passes GM. Its `-c` pairs are exactly these, each once, in any order: `-c core.hooksPath=NUL -c core.attributesFile=NUL -c core.fsmonitor=false -c gc.auto=0 -c maintenance.auto=false -c core.symlinks=false -c core.commitGraph=false -c core.alternateRefsCommand= -c protocol.allow=never -c protocol.ext.allow=never -c protocol.file.allow=never -c protocol.ssh.allow=never -c protocol.git.allow=never -c protocol.http.allow=never -c protocol.https.allow=never -c core.fsync=committed,reference`, `--no-pager`, `--git-dir=<abs>`. `GIT_AUTHOR_NAME=svapna`, `GIT_AUTHOR_EMAIL=svapna@localhost.invalid`, the same for the committer, and both dates `@1797588000 +0000`. No call passes an empty `-c gc.recentObjectsHook=`.
- Runs: [U] needs git.

**T-M1-10 The user's global config never shapes Memory mode**
- Verifies: G4 (no system or global config), R1.
- Setup: SEAM-GITENV points `HOME` and `USERPROFILE` at `TR\profile`, whose `.gitconfig` sets `core.hooksPath=TR\markers\hooks` (holding a `reference-transaction` marker), `core.fsmonitor=<marker>`, `gc.recentObjectsHook=<marker>`, `protocol.ext.allow=always`, `include.path=V\evil.gitconfig`.
- Steps: first start, a write, an acknowledge, a revert and `gc`.
- Expect: no marker; every call passes GM. (The real Git for Windows system config can't be redirected; `GIT_CONFIG_NOSYSTEM=1` in GM covers it.)
- Runs: [U] needs git.

**T-M1-11 The NUL hooks path holds even when a hook appears mid-write**
- Verifies: G4 (hooks path `NUL`), G5 ruling 2's residual window, M1-A2 (reference-transaction hook), A2, M0-K K2.3.
- Setup: MR-3. SEAM-GATE after W4 step 10, when check 3 has already run for this write.
- Steps: at the gate, create `memory.git\hooks\reference-transaction` and `hooks\post-index-change` as marker scripts; resume. Control: HG `update-ref` with the same hooks fires the marker (T-M1-01).
- Expect: the write succeeds (check 3 runs once per operation, so the plant is not seen mid-write); no marker; every call names `core.hooksPath=NUL`; no `no-hooks` folder is used by Memory mode. The next locked operation fails at check 3 (`hooks/` not empty), giving `unavailable { guardFailed { check: 3 } }`.
- Runs: [U] needs git.

**T-M1-12 Per-scheme protocol overrides stand alone**
- Verifies: G4 (`GIT_ALLOW_PROTOCOL`, per-scheme `-c` lines), G5 check 5 (held handle, Z31), M0-K K2.7, follow-up 2.
- Setup: MR-3 with a trusted blob deleted from the object store, so a read of it makes git want a lazy fetch. The plant text is a promisor remote `[remote "o"] url = ext::<marker> promisor = true`, `[extensions] partialClone = o` and `[protocol "ext"] allow = always`.
- Steps: (a) SG `plant-config-before=cat-file:<plant text>` with `env-=GIT_NO_LAZY_FETCH` and `env-=GIT_ALLOW_PROTOCOL`; start the session and read the node whose blob is gone. (b) The per-scheme layer alone, with the plant in place: HG replays the session's argv and environment exactly as SG recorded them (GM), minus `GIT_NO_LAZY_FETCH` and `GIT_ALLOW_PROTOCOL`, against a copy of the repo whose config holds the plant, and asks for the missing blob.
- Expect: (a) SG logs that its append failed (svapna's read-sharing-only handle on `config` is held until the session's first answer, Z31); `config` is byte-identical to L4; no marker; G6 finds no change; the read gives `unavailable { corruptObject }` for the missing trusted blob after the restart and retry (E2). (b) no marker: the per-scheme `-c` lines in Memory mode's argv stop `ext::` with no other layer.
- Runs: [U] needs git.

**T-M1-13 Commit dates are UTC seconds from the clock; ids don't depend on the time zone**
- Verifies: G4 (dates), W8, M1-A7 (golden ids).
- Steps: first start and one create at FC = T0, three times: SEAM-GITENV `TZ=UTC`, `TZ=JST-9`, `TZ=PST8PDT`.
- Expect: `GIT_AUTHOR_DATE` and `GIT_COMMITTER_DATE` are `@1797588000 +0000` in each; the commit ids are identical across the three runs and equal GOLD.
- Runs: [U] needs git.

**T-M1-14 Timeouts**
- Verifies: G4 (reads 10 s, writes 120 s, `gc` 60 s), G7 (10 s per request), G8 (10 s).
- [U] The constants are exactly 10, 120, 60, 10 and 10 seconds.
- [U] With SEAM-TIMEOUTS scaled down: SG `hang=rev-list` in `history`, `hang=write-tree` in a write, `hang=gc` in `gc`, `hang=grep` in Checkout mode. Each returns `timedOut` (the write's is typed and nothing moves), and each process tree is gone. No elapsed time is asserted.
- Runs: [U] needs git.

**T-M1-15 G5's order and frequency**
- Verifies: G5 (checks 1, 4, 5 before every process; check 3 once per locked operation and before a process outside one; number order; a lock not re-taken), N1, M0-K ruling 2.
- Steps: a 3-file write; `history`; a session start; 20 reads through a running session; `gc`; and a write during which SEAM-GATE (before step 9) appends a line to `config`.
- Expect (SEAM-GUARDLOG): the write runs check 3 once after taking the exclusive lock, then 1, 4, 5 before each of its six processes, and no check 3 between them. `history` runs 3, 1, 4, 5 before `rev-list`, under the shared lock. A session start runs 3, 1, 4, 5. Reads through the running session run no check and start no process. In the planted-config write, check 5 before `update-index` rewrites the config without trying to take the lock again (no deadlock, the hang guard stays quiet) and the write succeeds with one diagnostics line.
- Runs: [U] needs git.

**T-M1-16 G5 check 1: the three outside paths**
- Verifies: G5 check 1, A2, K2.1a, M1-A2 (first two bullets).
- Setup, one per row, each on a fresh MR-3 after start:
  - `memory.git` replaced by a file holding `gitdir: <V\repo.git>`;
  - `memory.git` replaced by a junction to a copy of MR-3 under V;
  - `memory-tmp` replaced by a junction to V;
  - `memory.state.json` replaced by a file symbolic link to `V\v.txt` (DM);
  - `memory.state.json` replaced by a junction to a folder under V.
- Steps: a write; then a fresh `open` on the same home.
- Expect: no process starts (SG log empty for both); memory is `unavailable { guardFailed { check: 1 } }` with no `found`; OUT (nothing written through any link: in the K2.1a control the junctioned repo took objects); a diagnostics line.
- Runs: [U] needs git (DM for row 4).

**T-M1-17 G5 check 3: every planted item inside `memory.git`**
- Verifies: G5 check 3, P2.2 G4, P-S1, M1-A2 (third and fourth bullets), K2.1.
- Setup, one per row on MR-3: `commondir`; `objects/info/alternates` naming `V\repo.git\objects`; `objects/info/http-alternates`; `info/grafts`; `info/attributes` with `* filter=evil`; `shallow`; `config.worktree`; `worktrees/x/HEAD`; `modules/x/config`; a non-empty `hooks/` (one marker hook); a non-empty `refs/replace/` (a replace ref for a node's blob); a junction at `refs/heads/x` to V; a junction at `objects/ab`; a loose object hard-linked to a file in V (link count 2); a pack `.idx` with a second hard link.
- Steps: for each row, each of: write, acknowledge (on a held copy), revert (on a held copy), `gc`, `recheck()`, a fresh `open`, `history`, a session start.
- Expect: each is refused before any process, `unavailable { guardFailed { check: 3, found } }` with the `found` of T-M1-207, the same from every one of the steps, no marker, OUT. An empty `hooks/` and an empty `refs/replace/` pass.
- Runs: [U] needs git.

**T-M1-207 G5 check 3: what it found, for one plant at a time**
- Verifies: G5 check 3 ("What it found"), S3, M1-A2.
- Conventions: a path is written relative to `memory.git`, with `/`. Every row also checks that the entry `found.path` names is that one on disk. The plants are links and files the test made, with made-up names.
- Rows on MR-3, each with `recheck()` and a fresh `open`:

  | Plant | `found.path` | `found.what` |
  | --- | --- | --- |
  | a file at `commondir`, `objects/info/alternates`, `objects/info/http-alternates`, `info/grafts`, `info/attributes`, `shallow` or `config.worktree` (one row each) | that name | `extra` |
  | an empty file at `shallow`; a folder at `commondir` | that name | `extra` |
  | `worktrees/` and `modules/`, each empty, and each with a file inside | the folder | `extra` |
  | `hooks/` with one file; with only an empty folder inside; with 50 files | `hooks` | `extra` |
  | `refs/replace/` with one ref | `refs/replace` | `extra` |
  | a file named `hooks`; a file named `refs/replace` | that name | `extra` |
  | a junction at `refs/heads/x`; a junction at `objects/ab`; a junction whose target is gone | the junction | `link` |
  | a file symbolic link at `description` (DM) | `description` | `link` |
  | a loose object with a second hard link in V; a pack `.idx` with one; `HEAD` with one | that file | `shared` |
  | a file svapna doesn't know, `notes.txt`, with a second hard link | `notes.txt` | `shared` |

- Expect: exactly that `found`, with `check: 3`. An empty `hooks/`, an empty `refs/replace/`, and a file `notes.txt` with one link pass: `ok`, no `found`.
- Nothing under `memory.git` or V changes (SNAP), and SEAM-FS shows no listing through a junction.
- Runs: [U] needs git (DM for the symbolic link).

**T-M1-208 G5 check 3: which of the three, when more than one fits**
- Verifies: G5 check 3 ("What it found": the fixed names first, `link` before `extra`, a reparse point is always `link`, the folder and not what is in it).
- Rows:

  | Plant | `found.path` | `found.what` |
  | --- | --- | --- |
  | `commondir`, a file symbolic link (DM); `shallow`, a file symbolic link whose target is gone (DM) | that name | `link` |
  | `worktrees` and `modules`, each a junction to a folder in V | that name | `link` |
  | `hooks`, a junction to an empty folder in V; to a folder with a file | `hooks` | `link` |
  | `refs/replace`, a junction to an empty folder; to a folder with a file | `refs/replace` | `link` |
  | `commondir` with a second hard link in V | `commondir` | `extra` |
  | `hooks/` holding a junction; holding a file with a second hard link | `hooks` | `extra` |
  | `refs/replace/` holding a junction | `refs/replace` | `extra` |
  | `worktrees/x`, a junction inside a real `worktrees/` | `worktrees` | `extra` |
  | a file symbolic link at `description` that itself has a second hard link (DM) | `description` | `link` |
  | `info`, a junction to a folder in V that holds `attributes`; `refs`, a junction to a folder that holds `replace/x` (Q43) | `info`, `refs` | `link` |
  | `config.worktree`, and a junction at `objects/ab` | `config.worktree` | `extra` |
  | `hooks/` with a file, and a loose object with a second hard link | `hooks` | `extra` |

- Two or more of the same rank: `commondir` and `shallow` give either one, `extra`; a junction at `objects/ab` and a loose object with a second link give either one, with its own word. Exactly one entry is named, never a list, and the word always belongs to the path beside it.
- Expect: no listing through a link (SEAM-FS), and OUT.
- Runs: [U] needs git (DM where marked).

**T-M1-209 Everything else names nothing**
- Verifies: G5 ("Checks 1, 4 and 5, G6 and L5 name nothing"; "couldn't be read"), S3.
- Rows: each row of T-M1-16 (check 1); each of T-M1-19 (check 4); a missing `config` and T-M1-21's link rows (check 5); a config changed during a call (G6, at the runner); T-M1-34's template folder (`check: "template"`, L5). Check 3, with an access rule that stops svapna listing (a) `objects/ab`, (b) `hooks/`, (c) `refs/heads`, and nothing planted.
- Expect: `guardFailed` with its check and no `found`. In (a) to (c) `check` is 3 and there is no `found`; with the rule taken away `recheck()` gives `ok`.
- With (a)'s rule and a file at `commondir`: `commondir`, `extra`, since the fixed names are looked at first.
- The other reasons (`gitMissing`, `gitTooOld`, `repoMissing`, `newerFormat`, `corruptObject`, `readerFailed`, `startCheckFailed`, `ioFailed`) have no `found`.
- Runs: [U] needs git.

**T-M1-210 What it found follows the disk**
- Verifies: S3 (the listener), S7, G5 check 3.
- Steps: `commondir` planted, `recheck()`; `recheck()` again; `commondir` removed and a junction put at `objects/ab`, `recheck()`; the junction moved to `objects/cd`, `recheck()`; the junction removed, `recheck()`.
- Expect: `extra` at `commondir`; the same, and the listener doesn't fire; `link` at `objects/ab`, and it fires once; `link` at `objects/cd`, and it fires once, though check and word are the same (Q44); `ok`, with no `found` left. Each status given to the listener equals `status()`.
- With `held` memory and `commondir` planted: `unavailable` with `found`; without the plant again: `held`.
- Runs: [U] needs git.

**T-M1-211 The diagnostics line of a guard that found something**
- Verifies: D2, G5 check 3.
- Rows: a file at `commondir`; a junction at `objects/ab`; a loose object with a second hard link; a junction under `refs/heads` whose name holds U+202E, U+200B and a letter outside the BMP; one whose name holds a lone surrogate; a junction so deep that its relative path in plain letters is over 1,024 bytes; one over it in three-byte letters; check 1, and check 3 with nothing named.
- Expect: the state change is one line, and it holds the check, the word and the path relative to `memory.git`, never the path of the svapna home. The marks stand escaped, never raw, and a line is always one line of valid UTF-8. The long paths are cut: no more than 1,024 bytes of path, never inside a character. The lone surrogate neither panics nor loses the line. The last two rows hold no word and no path.
- `status()` still has the whole path in each row: only the line is cut.
- Runs: [U] needs git.

**T-M1-18 What a running session survives without check 3**
- Verifies: G5 ruling 2 ("what check 3 adds between two calls"), G7, E1, E2, `GIT_NO_REPLACE_OBJECTS`.
- Setup: MR-3, session running, trees of `last` cached.
- Steps: plant `refs/replace/<blob id of k3m9q2xa.md>` pointing at a forged blob; read the node. Plant `objects/info/alternates` to `V\repo.git\objects`; read another node. Then kill the session (by pid) and read again.
- Expect: the first two reads return the true bytes (replace objects off, objects read by id and re-hashed). The restart after the kill is a session start, so check 3 runs first: `unavailable { guardFailed { check: 3 } }` with either plant as its `found` (`refs/replace` or `objects/info/alternates`, `extra`), and no forged byte is ever returned.
- Runs: [U] needs git.

**T-M1-19 G5 check 4: `HEAD` exactly**
- Verifies: G5 check 4, M1-A2 (symbolic `HEAD`).
- Setup rows: `ref: refs/heads/other\n`; `ref: refs/heads/live\r\n`; `ref: refs/heads/live` with no LF; `ref: refs/heads/live\n\n`; a 64-hex detached id; `HEAD` deleted.
- Steps: a write in each.
- Expect: `unavailable { guardFailed { check: 4 } }`, no process, and `HEAD`'s bytes are left as planted (svapna doesn't repair `HEAD`). `ref: refs/heads/live\n` passes.
- Runs: [U] needs git.

**T-M1-20 G5 check 5: a changed config is replaced by a rename**
- Verifies: G5 check 5 (compare first, rewrite by temp file and rename, under the exclusive lock, diagnostics), A8, M1-A2 ("replaced through a rename"), K2.1.
- Setup rows (each appended to L4's bytes): `[core] fsmonitor = <marker>`; `[core] hooksPath = TR\markers\hooks`; `[core] alternateRefsCommand = <marker>`; `[remote "o"] url = ext::<marker>`; `[include] path = V\evil.gitconfig`; `[gc] recentObjectsHook = <marker>`; `[protocol "ext"] allow = always`; `[filter "evil"] clean = <marker>`; plus L4 with CRLF endings, L4 with one extra trailing LF, and L4 with `repositoryformatversion = 0` and with `repositoryformatversion = abc` in place of `1` (Z13: a lower or unreadable version is an ordinary mismatch).
- Steps: a write; then, on a fresh plant, `history` (which holds only the shared lock).
- Expect: before the first process `config` equals L4's bytes again; SEAM-FS shows a new temporary file created in `memory.git` and renamed over `config`, never an in-place write, and HC shows svapna's handle closed before the rename and a new one opened for the compare after it; one diagnostics line per rewrite; the operation succeeds; no marker. For `history`, SEAM-GUARDLOG shows the mismatch found under the shared lock, the shared lock released, the exclusive lock taken, the compare run again, the rewrite, then `rev-list` under the shared lock.
- Runs: [U] needs git.

**T-M1-21 G5 check 5: what is never rewritten**
- Verifies: G5 check 5 (`newerFormat` without rewrite for a version above 1; a missing file or one that isn't a regular file with one link, Z12, Z13, MR22), M1-A2 ("another objectformat or an unknown extension").
- Setup rows: `repositoryformatversion = 2`; `repositoryformatversion = 99`; `[extensions] worktreeConfig = true`; `[extensions] refStorage = reftable`; `objectformat = sha1`. Then: `config` hard-linked to `V\cfg`; `config` replaced by a junction to a folder in V. (A lower or unreadable version is rewritten, T-M1-20.)
- Steps: a write in each. For the link rows, SEAM-GATE between two processes of the write plants the link, so check 3 (once per operation) has already passed and check 5 is the check that meets it.
- Expect: the format rows give `unavailable { newerFormat }` naming the config, no process starts, and `config`'s bytes are unchanged. The link rows never write through the link (SNAP(V) unchanged), start no further process, and give `unavailable { guardFailed { check: 5 } }` (Z12).
- Missing file (MR22): `config` is deleted from a good repo. No process starts, no file is made, and the check fails with 5 under shared and exclusive access; once the file with L4's bytes is back, it passes. In PR3, `recheck()` clears the state the same way.
- Runs: [U] needs git.

**T-M1-22 A config change during a call can't land; G6 still compares**
- Verifies: G6, G5 check 5 (held handle, Z31), M1-A2 ("A config changed during a call gives guardFailed afterwards", now prevented by the handle), D2, follow-up 2.
- Steps: (a) SG `touch-config=update-index:[core] fsmonitor = <marker>` during a write. (b) A session running past its first answer (handle released, HC); the test appends `[core] fsmonitor = <marker>` to `config`; then a write.
- Expect: (a) SG logs the append refused (access denied); `config` is byte-identical to L4; SEAM-GUARDLOG shows G6's compare after `update-index` and after every other process, each finding no change; the write succeeds; no marker. (b) the append lands (the session read its config at start, so nothing in it changes); the write's first check 5 rewrites `config` with a diagnostics line before any process; no marker. (c) A second hard link to `config`, made while the call runs, is a change: the call gives `guardFailed { check: configChangedDuringCall }` with a diagnostics line, and so does a session at its first answer or its close. T-M1-165 covers a handle svapna can't take (Z37).
- Runs: [U] needs git.

**T-M1-23 G7: the session form**
- Verifies: G7 (G4's environment in a job, started after G5 under the shared lock, ids only, 10 s per request), E3.
- Steps: start the session; read 20 nodes; then SG `stall-after-header=<blob id>` with the scaled request limit.
- Expect: the session's spawn passes GM with piped stdin and stdout; SEAM-GUARDLOG shows checks 3, 1, 4, 5 and the shared lock before the spawn; every request line is an object id (T-M1-58). The stalled request kills the session (gone by pid), a new session starts, E3 counts one death, and the retried read returns the right bytes; the partial bytes are never returned.
- Runs: [U] needs git.

**T-M1-24 G8: Checkout mode's form**
- Verifies: G8 (environment, arguments, working folder, overrides, `grep` flags, allowed calls, `global_config`), P-S2, V10.
- Steps: each allowed form against CK: `cat-file -e`, `cat-file --batch-check`, `grep -F -w -q -e <s> <commit> -- <path>`, `rev-parse --verify`, `symbolic-ref`, `for-each-ref`. Then `status`, `fetch`, `log`, `config --get` and `diff` in Checkout mode. Then `grep` with `TR\profile\.gitconfig` holding `grep.lineNumber = true`, once with `global_config: Off` and once `On`.
- Expect: each allowed call passes GK, whose settings are the shared guard set of issue #187; `grep` carries `--no-recurse-submodules` and `--no-textconv`; the working folder is an empty folder under H and never CK. Each disallowed subcommand is refused with `notAllowed` before any process (Z11). With `Off` the output has no line numbers; with `On` it has them. SNAP(CK) unchanged.
- Runs: [U] needs git.

**T-M1-25 G8 against K2 case 4: nothing planted runs**
- Verifies: G8, A1, MK4, M1-A3.
- Setup: PLANTS4, each in its own CK.
- Steps: every Checkout form of T-M1-24, plus a branch at a missing commit read by `rev-parse --verify refs/heads/<b>^{commit}` and a `cat-file --batch-check` line for a missing id, with `global_config: Off`. Then the `ext::` plant with SG `env-=GIT_NO_LAZY_FETCH`; then also `env-=GIT_ALLOW_PROTOCOL`.
- Expect: zero markers in every run (11 plants by every form, as K2.4). With `GIT_NO_LAZY_FETCH` removed, nothing runs (`GIT_ALLOW_PROTOCOL=none`). With both removed, nothing runs (the per-scheme `-c` lines alone). If the first variant shows `GIT_ALLOW_PROTOCOL` doesn't hold on Git for Windows, the test reports it and the second variant is the proof (M1-A3).
- Runs: [I] needs git.

**T-M1-26 G8: no owner check**
- Verifies: G8 ("No owner check"), MK4, K2.6.
- Steps: a Checkout-mode `rev-parse` and `grep` on CK with SG `env+=GIT_TEST_ASSUME_DIFFERENT_OWNER=1`.
- Expect: both run and succeed (exit 0): git skips its ownership check with `--git-dir`, and M1 adds none. No M1 type or error carries a `refused` or ownership value.
- Runs: [U] needs git.

**T-M1-193 G8, Local only: local targets pass**
- Verifies: G8 ("Local only").
- Steps: a Checkout-mode `rev-parse`, `cat-file -e` and `for-each-ref` on: a plain checkout, a linked worktree and its main checkout, a submodule, a checkout that shares objects with another on this computer, a bare repo, a packed repo with a pack index, a checkout reached through a folder link or a drive letter that stands for a local folder, and a checkout whose git folder is a local link. The same checkout named by its caller with `\`, with `/`, with `\\?\` before the drive letter, and by a relative path. Then settings included from this computer: relative, by drive letter, and from the user's folder.
- Expect: every read gives the right answer, git gets one form of the path however the caller names it, and each included setting applies.
- Runs: [U] needs git.

**T-M1-188 G8, Local only: a target that isn't local stops the call**
- Verifies: G8 ("Local only").
- Setup: git data made by hand. No target off this computer is ever opened: names are `example.invalid` or a drive letter with no drive, and only the check runs on them.
- Rows: each place in git data that can name another path, by each way to write a path. A relative path and a path on a local drive letter pass; every other form stops. Also: each way to write a setting; links, judged by where they lead; chains of local steps, judged by the last one; a path that steps back after a link, judged both by its text and step by step; a link whose own target steps back after a name, which stops; a pointer git could read from two folders, where git must open the one the check judged; the user's folder; names that must be plain file names.
- Expect: the check's answer matches the row.
- Runs: [U] needs git for some rows. The file-link rows need Developer Mode or elevation, and are skipped with a reason without it.

**T-M1-189 G8, Local only: loops, depths and sizes**
- Verifies: G8 ("Local only").
- Steps: settings that include settings, and objects borrowed from folders that borrow, at every depth up to past git's own limit; loops of each and of links; long chains of links; large and wide settings files.
- Expect: the check passes to the depth real git goes to and stops one step later. A loop ends. A file or tree past the limits stops within a bounded time, and ordinary sizes pass.
- Runs: [U] needs git.

**T-M1-190 G8, Local only: what can't be confirmed starts nothing**
- Verifies: G8 ("Local only"), G10.
- Rows: git data that can't be read (held by another program, a folder in a file's place), can't be parsed, or can't be judged (not UTF-8, a zero byte, a path with no value).
- Expect: `guard { check: "local" }` for each, with no process started, `--version` included, and no path in the log.
- Runs: [U] needs git.

**T-M1-191 G8, Local only: settings and pack names are read as git reads them**
- Verifies: G8 ("Local only").
- Steps: 600 settings files from a fixed, printed seed, each read by the check's reader and by `git config --file <path> --no-includes --list -z`. A pack index from real git, whole, cut at every length before its checksum, and altered.
- Expect: the same keys and values in the same order, and a refusal exactly where git refuses. The pack names are git's own; a cut or altered index gives an error.
- Runs: [I] needs git.

**T-M1-192 G8, Local only: before every call**
- Verifies: G8 ("Local only"), G10.
- Steps: each allowed form, with `global_config` off and on, on a checkout that is local, then isn't, then is again. Then the check's time, best of 10, on a normal checkout, on one with 50 worktrees, and on one of those worktrees.
- Expect: `guard { check: "local" }` and no process whenever it isn't, and the read's answer whenever it is. Each time is under 250 ms.
- Runs: [U] needs git.

**T-M1-27 G9: the version gate**
- Verifies: G9, P-S8, M1-A4.
- Rows (SG `version=`): `git version 2.45.2.windows.1` ok; `git version 2.45.2` ok; `git version 2.46.0.windows.1` ok; `git version 2.100.0` ok (numeric, not string, compare); `git version 2.45.1.windows.1` `gitTooOld`; `git version 2.9.5` `gitTooOld`; no git at the path `gitMissing`.
- Steps: `MemoryRepo::open` with each; and two runners in one test process, one per version.
- Expect: the result matches the row; for `gitTooOld` and `gitMissing` no Memory-mode or Checkout-mode call follows (SG log holds only the version call, or nothing), and K stops (T-M1-112). The two runners answer independently (the result is per instance). Clone mode's own P2.2 G8 behaviour is unchanged by the new gate.
- Runs: [U] needs git.

**T-M1-28 G10: typed errors**
- Verifies: G10, D2.
- Steps and expect: git missing gives `notFound`; an old git `tooOld`; a hang past the scaled limit `timedOut`; a cancel `cancelled`; stdout past 16 MiB `outputTooLarge`; SG `fail=write-tree:128` with 2,000 bytes of stderr gives `exit { code: 128, stderrHead }` with all 2,000 bytes; with 2,001 bytes, the first 2,000; a planted guard failure `guard { check }`; a Checkout-mode `status` `notAllowed`; a denied temp-folder create `io`. Where SG's stderr includes a `NODE-TEXT` marker, DG holds: no diagnostics line carries it beyond the 2,000-byte head, and no line carries object contents.
- Runs: [U] needs git.

**T-M1-164 The held config handle**
- Verifies: G5 check 5 (Z31: read sharing only, held until the guarded process exits, for a session until its first answer, closed before svapna's own rewrite), M0-K follow-up 2.
- Steps: a 3-file write with SG `wait-file=write-tree:<f>`, so `write-tree` stays alive. While it waits, a helper process tries: open `config` for write; append; write `config.lock` then `MoveFileExW` with `REPLACE_EXISTING` over `config`; rename `config` away; delete it; open it with `DELETE` access; HG `git config core.evil yes`. Then the test creates `<f>`. Then a session start, the same attempts before its first answer and after it. Then a write on a planted mismatch.
- Expect: every attempt while the process lives fails (access denied or sharing violation; HG exits 4 with no `config.lock` left); `config` stays byte-identical; all six processes of the write succeed (git reads `config` under the handle). After `write-tree` exits, HC shows the handle closed, and a test open for write succeeds until the next check 5. For the session, the attempts fail until its first answer and succeed after. On the planted mismatch, the handle is closed before svapna's rename and the rewrite succeeds.
- Runs: [U] needs git.

**T-M1-165 svapna can't take the read-only handle**
- Verifies: G5 check 5 (Z31, Z37: a sharing violation on the handle is tried again up to 3 times, 50 ms apart, then `guardFailed { check: 5 }` with no process).
- The 50 ms waits are real time, not FC's: the runner has no clock to wait on. PR1 runs (a) and (b) as one row, a real process that lets go after 60 ms, and asserts only lower bounds.
- Rows, each on a write, `history` and `gc`: (a) SEAM-FS gives a sharing violation on the first open of `config`'s handle only, so the second try succeeds; (b) a sharing violation on the first 3 opens; (c) a real helper process holds `config` open with write access and read sharing for the whole call (every open fails); then the helper closes and `recheck()`.
- Expect: (a) and (b) the call goes on and succeeds, after at least 50 ms per retry, and the state stays `ok`. (c) four opens over at least 150 ms, then `unavailable { guardFailed { check: 5 } }` with a diagnostics line; no process starts and nothing is written; after the helper closes, `recheck()` gives `ok` (Z37).
- Runs: [U] needs git.

**T-M1-212 "Access denied" that passes**
- Verifies: G5 checks 1, 3, 4 and 5, G6, Z37 as of 29 Dec 2026 (issue 349).
- The refusal is real: an access rule that denies everyone the list or the read of the entry, or a file whose delete is pending because another handle is still open. No seam fakes it. The 50 ms waits are real time. A rule can't be taken away fast enough, so a second thread renames the refused entry away and an equal one into its place.
- Rows on MR-3, each entry refused when the check begins and free again well inside the tries:

  | Row | Refused | Check |
  |---|---|---|
  | a | a look at a file in `objects/<xx>`, whose delete is pending; it is gone at the next look | 3 |
  | b | the listing of `objects/<xx>`; of `refs/heads` | 3 |
  | c | the listing of `hooks/`, which is empty | 3 |
  | d | `HEAD` | 4 |
  | e | `config` | 5 |
  | f | as a, at `commondir`, one of the fixed names | 3 |
  | g | `HEAD` and `config`, held by another handle without sharing (code 32) | 4 and 5 |

- Steps: the guards alone, at the runner. Since a slow machine can miss the moment, a row is tried again up to 20 times, and one try that met the refusal and passed is enough. A try counts as having met it only when the check took at least one wait.
- Expect: the check passes. Nothing below `memory.git` was changed by svapna, `config` and `HEAD` included, and there is no diagnostics line for a refusal that passed.
- Runs: [U] needs git.

**T-M1-213 "Access denied" that stays**
- Verifies: the same, S3, S7, "What it found".
- Rows: a to g of T-M1-212 with nothing that ends the refusal; the listing of `memory.git` itself; and a look at each of check 1's three paths (`memory.git`, `memory-tmp`, `memory.state.json`), which needs a rule on the home's listing too.
- Expect: `guardFailed` with the check's own number (1, 3, 4 or 5), as before the change, and no `found`. No process starts. Three waits of 50 ms went by; no upper bound. The rule taken away, the next check passes. Through `MemoryRepo`: `unavailable` with that check, a node read gives the same, `recheck()` gives `ok` after it.
- An entry that isn't there isn't a refusal: a missing `HEAD` and a missing `config` fail with 4 and 5 as before, and a missing fixed name passes.
- Runs: [U] needs git.

**T-M1-214 Each try looks anew**
- Verifies: the same; G5 checks 3 to 5 ("nothing is a reparse point", one link), N1.
- Rows, what the refused entry is when the refusal ends:

  | Row | Refused | Meanwhile it became | Result |
  |---|---|---|---|
  | a | `objects/ab`, a folder | a junction to a folder in V | check 3, `objects/ab`, `link` |
  | b | `HEAD` | a file with other bytes; one with a second hard link | check 4 |
  | c | `config`, in a call that may write it again | a junction to a folder in V; a file with a second hard link | check 5, never rewritten |
  | d | `hooks/`, empty | `hooks/` with one file; a junction to a folder in V | check 3, `hooks`, `extra`; `link` |

- The change is made while the entry is refused, so no try can have seen the good one first. On a slow machine the check may begin after the change; it must fail then too.
- Expect: never a pass. SNAP(V) is unchanged, and nothing is listed or read through a link. No process starts.
- Runs: [U] needs git.

**T-M1-215 What the log says about a refusal**
- Verifies: D2, Z37 as of 29 Dec 2026, N6.
- Rows: each of T-M1-213; a refused entry whose name holds U+202E and one whose relative path is over 1,024 bytes; a refusal that passed.
- Expect: for one that stays, a line with Windows' own code (5, or 32) and the path relative to `memory.git`. It never holds the path of the svapna home or of TR, a drive letter, the user's folder or a byte of the entry's content: the file's marker is in no line. For what lies beside `memory.git` the code stands without any path or name of it. The odd names are escaped and cut as in T-M1-211, and a line is one line. One that passed leaves no line of a failure.
- Runs: [U] needs git.

**T-M1-216 A failure that was no look**
- Verifies: G5, G6, S7, Z37, M4 OP15 (issue 349).
- Rows: (a) each row of T-M1-213, "access denied" that stays; (b) `config` held by another program for the whole call, code 32; (c) a wrong file that was read: a hook, `commondir`, `info/alternates`, a changed `HEAD`, another `config`; (d) a junction in `memory.git`; (e) a missing `config` and a missing `HEAD`; (f) a refused file beside a planted one, in either order; (g) memory unavailable for another reason: git missing, git too old, `repoMissing`, `newerFormat`; (h) `held`, and `ok`.
- Expect: the failure is marked as unread in a and b only. In f the mark is there only when the refusal is what ended the check. The number of the check and all that the app is told are as before the change. Through `MemoryRepo` the mark is there while memory is unavailable for it, and gone after a `recheck()` that ends `ok` or finds something else.
- Runs: [U], [I].

**T-M1-217 A part of a file that another program has locked**
- Verifies: G5 checks 4 and 5, G6, Z37 (code 33), D2, S7, M4 OP15 (added 29 Dec 2026).
- The lock is real: another handle that shares everything holds an exclusive byte lock on the file, so the open works and the read is refused with 33.
- Rows, for `HEAD` and for `config`: (a) the lock goes well inside the tries; (b) it stays; (c) while it is held, the file is replaced by one with other bytes.
- Expect: (a) the check passes, nothing below `memory.git` was changed, and a refusal that passed leaves no line of a failure. (b) `guardFailed` with 4 or 5 after three waits of 50 ms, no process starts, the file is byte-identical and `config` isn't written again, one line has the code 33 and the path relative to `memory.git`, and the failure is marked as unread, so M4's own recheck may begin; once the lock is gone the next check passes. (c) never a pass on what was there before: `HEAD` fails with 4 as a file that was read, without the mark.
- Runs: [U] needs git.


**T-M1-166 The session form has no total output cap**
- Verifies: G3 (caps on one-shot calls only), G7 (no total cap on a session's stream; stderr drained, last 64 KiB kept) (Z9), E5.
- Steps: through one session, read 320 distinct node blobs of 60 KiB each (about 19 MiB of stdout in all). Then SG makes the session write 1 MiB to stderr, ending with a line `TAIL-MARK`, while it keeps serving; read another node; then SG makes the session die.
- Expect: every read returns the right bytes and the session is never killed for its output (one session pid throughout). The 1 MiB of stderr doesn't stall or kill the session; svapna keeps the last 65,536 bytes, and those end with `TAIL-MARK`. DG holds for whatever of it reaches a diagnostics line.
- Runs: [U] needs git.

---

## Layout (L)

**T-M1-29 L1: paths come from the layout functions**
- Verifies: L1.
- [U] For H and for `TR\hôme dir`: the layout functions give `H\memory.git`, `H\memory.state.json`, `H\memory-tmp`, init folders matching `H\memory.git.init-<random>` (SEAM-RNG fixes the suffix), and the set-aside folder `H\memory.broken-<YYYYMMDDTHHMMSSZ>` from FC, with `-2`, `-3` when the name exists.
- [R] No layout function takes a node value, path or id as input.
- Runs: [U] + [R].

**T-M1-30 L2: every allowed path is accepted**
- Verifies: L2, A14, M1-A6 (first bullet).
- Steps: one write per form, for `user` and for `projects/PA`: `root.md`, `nodes/k3m9q2xa.md`, `bench/p8d2r7wc.md` (bench bytes as a node), `tombstones/t5v6w7y8.toml`. Then `read_tree` of K4's first commit and `acknowledge` of `OC-EMPTY` on a held repo with no `last`.
- Expect: each write commits; each file appears in `read_tree` with its blob id and size and no unexpected entry; the empty root tree is accepted both times.
- Hook: SH only. M2's hook refuses the tombstone with no node, so the case keeps the stub when M2-A11 runs M1's cases with M2's hook.
- Runs: [U] needs git.

**T-M1-31 L2: refused paths and modes**
- Verifies: L2 (entry rules, byte-for-byte compare, four components), M1-A6 (second bullet).
- Rows, each as a write `Put` and as an entry of an outside commit: `user/nodes/x.txt`; `user/nodes/root.md`; `user/nodes/ABCDEFGH.md`; `user/nodes/abcdefgi.md`; a 7-character id; `projects/not-a-uuid/root.md`; `projects/3F2A9C4E-1B7D-4E8A-9C0F-5D6E7F8A9B0C/root.md`; `projects/3f2a9c4e1b7d4e8a9c0f5d6e7f8a9b0c/root.md`; `Projects/PA/root.md`; `user/Nodes/k3m9q2xa.md`; `user/Root.md`; `user/root.toml`; `user/tombstones/t5v6w7y8.md`; `user/bench/p8d2r7wc.toml`; `README.md`; `projects/PA/nodes/x/k3m9q2xa.md` (five components); `user/nodes/k3m9q2xa.md/` as a tree; an empty subtree `user/nodes/` in a later commit; `user/nodes/k3m9q2xa.md` with mode 100755, 120000 and 160000.
- Expect: the write is refused with `invalidPath { path }` before any git process, and OC is unchanged. In the outside commit, `read_tree` lists the entry under `unexpected` with its reason, never requests its content or subtree, and `acknowledge` refuses with `invalidPath` while memory stays held.
- [P] Random byte strings as paths: accepted exactly when the test's own oracle (L2's grammar written as a regular expression) accepts them.
- Runs: [U] + [P] needs git.

**T-M1-32 L3: refs**
- Verifies: L3 (live, kept, rejected, numbering, staging never written, full names, zero id), M1-P2, P-S19.
- [U] After every case in this document (a shared teardown): `HG for-each-ref` shows only `refs/heads/live`, `refs/svapna/kept/<n>` and `refs/svapna/rejected/<n>` with `<n>` decimal from 1 with no leading zeros, and no `refs/svapna/staging/`.
- [U] The zero id svapna passes (K4's `update-ref`, revert of an absent `live`) is 64 `0` characters.
- [S] No M1 source passes a ref name not starting with `refs/` to the runner (with GM over every recorded call).
- Runs: [U] + [S] needs git.

**T-M1-33 L4: the config's exact bytes**
- Verifies: L4, M1-P2.
- [U] After first start, `memory.git\config` equals the GOLD file byte for byte: LF endings, a tab before each key, the 14 lines of L4 in order. After any check 5 rewrite (T-M1-20) it equals GOLD again.
- Runs: [U] needs git.

**T-M1-34 L5: creation**
- Verifies: L5, K4 step 1, AG6.
- Steps: a first start. Then three first starts where SEAM-GATE, after svapna makes its template folder and before its check, makes that folder non-empty (holds `hooks/pre-commit`), replaces it with a junction to V, and deletes it.
- Expect: SG shows `init --bare --template=<empty folder> --object-format=sha256` run in `memory.git.init-<random>` with Memory mode's environment; SEAM-GUARDLOG shows no check 3, 4 or 5 before it; then svapna writes L4's config and `HEAD` = `ref: refs/heads/live\n`. After init, `hooks/` is absent or empty and no sample file exists. SEAM-FS shows the template folder made new by svapna inside `H\memory-tmp` (Z16). With a bad template folder, `init` never runs, no repo is made, SNAP(V) is unchanged, and memory is `unavailable { guardFailed { check: "template" } }` (Z16).
- Runs: [U] needs git.

**T-M1-35 L6 and E7: nothing in a user's repo, nothing checked out**
- Verifies: L6, E7, N5, P1.2 N1.
- Steps: run T-M1-91 to T-M1-93, T-M1-129 and T-M1-135 with CK's path and commits used as `codeRefs` values.
- Expect: SNAP(CK) unchanged. After every operation `memory.git` holds no `index` file and no work-tree files; no argv holds `--work-tree`, `checkout`, `switch`, `restore`, `reset` or `worktree`; `GIT_INDEX_FILE` only ever names a file inside a random folder under `memory-tmp`.
- Runs: [U] needs git.

---

## Node format (F)

**T-M1-36 Golden bytes and values**
- Verifies: F1 to F8, F10, M1-A5 (golden bytes).
- [U] `to_bytes()` of `N-FULL`, `N-MIN`, `N-DREAM`, `TS-1`, and `new_root(user)` and `new_root(project)` equal their GOLD files. `parse` of each GOLD file gives the fixture's values. Each GOLD node starts `+++\n`, then `v = 1`, keys in F4's order, `[[evidence]]` tables with keys in F5's order, `+++\n`, then the body.
- Runs: [U].

**T-M1-37 Round trip is identity**
- Verifies: F2, F7, M1-A5 (round trip).
- [P] Generated valid `NodeFile` and `Tombstone` values (multi-byte and astral text, every Cc character in strings, `"` and `\`, empty and full arrays, optional keys present and absent, user and dream authors): `parse(to_bytes(v)) == v`, and for every accepted byte string `b`, `to_bytes(parse(b)) == b`.
- Runs: [P].

**T-M1-38 Size at 64 KiB and one past it**
- Verifies: F1 (size), T1, E5 (blob cap equals it), V11, M1-A5 ("64 KiB plus one byte", "M2's largest size").
- Steps: a canonical node of exactly 65,536 bytes (body padded with 3-byte characters and ASCII to land exactly); the same plus one ASCII byte; a tombstone of 65,536 and 65,537 bytes; a node at M2's largest size from the deep dive's caps (title 80, summary 200, `openWhen` 160 scalar values, body 3,000 bytes, five evidence items with 300-character snippets, 20 links, 10 code refs), all text in 4-byte characters where the field counts scalar values.
- Expect: 65,536 parses; 65,537 is `tooLarge { path }`; the M2-largest node parses. A write of the 65,537-byte node is refused before any process.
- Runs: [U].

**T-M1-39 Encoding refusals**
- Verifies: F1 (UTF-8, no BOM, LF only), F2, M1-A5 (encoding).
- Rows: a BOM before `+++`; CRLF line endings; one CR inside the body; one CR inside a header string; a lone `0xFF` byte; an overlong encoding of `/`; an encoded surrogate; a literal U+0001, U+0009, U+007F and U+0085 inside a header string.
- Expect: each refused as `notCanonical { path }`, with `offset` at the first offending byte where the file can be serialised again to other bytes, and absent otherwise (invalid UTF-8, a BOM, CRLF, a CR in the body).
- Accepted: a NUL byte and a tab in the body. F8 refuses only a CR there; which text a body may hold is M2's (F9).
- Runs: [U].

**T-M1-40 `v` is read first**
- Verifies: F1 (`v` found by a header scan, `newerFormat` whatever else is wrong; in a `v = 1` file `v` is the first line, Z18), R12, M1-A5 (`v = 2`).
- Rows: `v = 2` in a file that also has a BOM, a CR and an unknown key; `v = 2` on the third header line with keys out of order; `v = 3` in a tombstone; `v = 99999999999999999999`; `v = 2` beside `v = 1`; `v = 2` with no closing `+++`; `v = 2` in a file that starts with a blank line.
- Expect: `newerFormat { path }` for each.
- Rows: `v = 0`, `v = -1`, `v = "1"`, `v = 1.0`, `v = 01`, `v = +1`, no `v`; `v = 1` on the second header line after `id` (Z18); the same in a tombstone.
- Expect: refused as `notCanonical`, never `newerFormat`.
- Runs: [U].

**T-M1-41 Header shape**
- Verifies: F1 (shape).
- Rows: no opening `+++`; no closing `+++`; `+++ ` with a trailing space; `++++`; a blank line before the opening `+++`; the closing line `+++` with no LF and no body.
- Expect: each `notCanonical { path }`; the last is accepted only when the file ends exactly `+++\n` (an empty body).
- Runs: [U].

**T-M1-42 Keys: required, unknown, duplicate, order**
- Verifies: F4 (required keys, order, camelCase), F2 (offset), M1-A5 (keys).
- Rows: each of the 15 required keys (`v`, `id`, `title`, `kind`, `scope`, `summary`, `openWhen`, `links`, `codeRefs`, `pinned`, `protected`, `immune`, `author`, `created`, `updated`) removed in turn; an unknown key `foo`; `open_when` and `code_refs` (snake case); `title` twice; `id` and `title` swapped.
- Expect: each refused. Duplicate keys give `notCanonical` with no offset. Swapped keys give `notCanonical` with `offset` equal to the first byte where the file differs from its canonical serialisation (the test computes it).
- Runs: [U].

**T-M1-43 Layout inside the header**
- Verifies: F4 (no blank lines, no comments), F5 (no blank lines around evidence), M1-A5 (layout).
- Rows: a blank line between two keys; a blank line before the first `[[evidence]]`; a blank line between two evidence tables; a `# comment` line; trailing spaces after a value; `title="x"`; `title  = "x"`; a tab around `=`.
- Expect: each `notCanonical` with an offset.
- Runs: [U].

**T-M1-44 Values**
- Verifies: F7, F4 (timestamps), M1-A5 (values).
- Refused rows: a literal string `'x'`; a multi-line string `"""x"""`; the short escapes `\t` and `\n`; `\u001f` (lowercase hex); `\U0000001F`; `\u0041` (an escaped printable); `[a,b]` with no space; `[ ]`; `{to = "x",rel = "open"}`; `True`; an unquoted TOML datetime `created = 2026-12-18T10:00:00Z`; `"2026-12-18T10:00:00.5Z"`; `"2026-12-18T10:00:00+00:00"`; `"2026-12-18 10:00:00Z"`; `"2026-12-18T10:00Z"`; `"2026-02-30T10:00:00Z"`; `"2026-12-31T23:59:60Z"`; `"2026-12-18T24:00:00Z"`; `"2025-02-29T10:00:00Z"` (Z19). Accepted: `"2028-02-29T10:00:00Z"`.
- Accepted rows: `\"`, `\\`, `\u0000`, `\u001F`, `\u007F`, `\u0085`; a literal U+2028, U+202E and U+200D (the text rule is M2's, F9); astral characters as literal UTF-8.
- Expect: refused rows are `notCanonical`; accepted rows parse and round-trip.
- Runs: [U].

**T-M1-45 Closed values**
- Verifies: F4 (`kind` Q5 (d), `scope`, `author`, link `rel` Q7), M1-A5 (`kind` outside Q5 (d)).
- Rows: `kind` `behavior`, `aiFailure`, `Index`, `""`; `scope = "global"`; `author = "agent"`; a link `rel = "supersedes"`; a link with an extra key `why`; a link written `{ rel = "open", to = "p8d2r7wc" }`.
- Expect: each refused. The four Q5 (d) kinds, both scopes, both authors and both `rel` values are accepted. A link `{ to = "root", rel = "open" }` parses too: `to` is a `NodeId`, which holds `root`, and refusing the link is M2's (MR10).
- Runs: [U].

**T-M1-46 Author-dependent keys**
- Verifies: F4 (`model`, `dreamLogic`), F9 (dream evidence is M2's), M1-A5 (`model` on a user node).
- Rows: a user node with `model`; a user node with `dreamLogic`; a dream node without `model`; a dream node without `dreamLogic`.
- Expect: each refused.
- Rows: `N-DREAM` with no evidence; a user node with no evidence.
- Expect: both parse in M1 (the evidence rule for dream nodes is M2's).
- Runs: [U].

**T-M1-47 Ids and the root rule**
- Verifies: F3 (form, root rule, file name), A14, M1-A5 (ids, `id = "root"`).
- Rows: `k3m9q2xa`, `00000000`, `zzzzzzzz` accepted. Refused: ids with `i`, `l`, `o` and `u`; `K3M9Q2XA`; 7 and 9 characters; a Cyrillic `а` lookalike; `id = "root"` in `user/nodes/k3m9q2xa.md`; a `root.md` whose `id` is `k3m9q2xa`; a node whose header `id` differs from its file name's stem, and a tombstone `k3m9q2xa.toml` whose `id` is `p8d2r7wc`, each `notCanonical { path }` (Z17).
- Runs: [U].

**T-M1-48 `new_id`**
- Verifies: F3 (40 bits from `getrandom`, redrawn while in use in that commit's tree, unique across nodes, bench and tombstones).
- [U] SEAM-RNG scripted: the first draw maps to an id in `user/nodes/`, the second to one in `projects/PA/bench/`, the third to one in `projects/PB/tombstones/`, the fourth is free. `new_id(commit)` returns the fourth. The all-zero draw maps to `00000000` and the all-ones draw to `zzzzzzzz`.
- [P] 10,000 draws on an empty commit: each is 8 characters from the Crockford alphabet, and none is `root`.
- Runs: [U] + [P] needs git.

**T-M1-49 Evidence**
- Verifies: F5 (keys and order, `hash`, `source` per M1-P1, `project`, `date`), Q6.
- Accepted: `N-FULL`'s evidence; each of `userTyped`, `userPasted`, `repo`, `toolOutput`.
- Refused: `hash` of 63 and 65 characters, uppercase hex, a non-hex character; `source = "userSaid"`; `project` not a lowercase UUID, and an uppercase UUID (Z20); `date = "2026-12-17T00:00:00Z"`; `date = "2026-02-30"` and `"2025-02-29"` (Z19); no `snippet`; keys out of order inside one table.
- Runs: [U].

**T-M1-50 Code refs**
- Verifies: F6 (Q10 (a), Q11), P-S5, F9 (what is M2's).
- Accepted: a code ref with `path`, `symbol`, `branch`, `commit`; with `symbol` absent; with `branch` absent (a ref made on a detached HEAD, Q11); `commit` of 7, 40 and 64 hex characters (the length is M2's); a `path` holding `..`; code refs on a user node (A11's rule is M2's).
- Refused: keys out of order; `branch` as an integer; an unknown key `line`.
- Runs: [U].

**T-M1-51 Flags**
- Verifies: F4 (`pinned`, `protected`, `immune` booleans, required; `immune` reserved, Q11 (d)).
- Accepted: each `true` and `false`, including `immune = true` (M1 checks the type only).
- Refused: `pinned = "false"`; `protected = 0`; `immune = "false"`.
- [S] No non-test source in `svapna-memory` sets `immune` to true (reserved, never set in V2.4); `new_root` gives `false` for both scopes.
- Runs: [U] + [S].

**T-M1-52 Body**
- Verifies: F8, M1-A5 (body rows).
- Rows: an empty body accepted; one line ending in LF accepted; a later line `+++` inside the body accepted. Refused: two trailing LFs; no final LF; a body whose first line is `+++`; a body with a CR.
- Steps: each refused body also as a write `Put`.
- Expect: the write is refused with `notCanonical { path }` before any git process.
- Runs: [U] needs git.

**T-M1-53 The parse boundary with M2**
- Verifies: F9, W1 ("M1 checks only paths, the parse and the hook").
- Steps: with SH passing everything, write nodes that M2 would refuse: a title of 81 scalar values; a 3,001-byte body; a link to an id that doesn't exist; a self-link; two nodes with the same title; a title with U+202E; 11 code refs; a PEM private-key block in the body.
- Expect: each parses in M1 and the write commits. The same writes with SH returning one problem are refused with `checkFailed`.
- Hook: SH only. M2's hook refuses these nodes, so the case keeps the stub when M2-A11 runs M1's cases with M2's hook.
- Runs: [U] needs git.

**T-M1-54 Roots**
- Verifies: F10, F3 (root rule), W7, A15, M1-A5 ("a `root.md` with other F10 values").
- Accepted: `new_root(user)`, `new_root(project)`; a root with `links` entries; a root whose `updated` differs from `created`.
- Refused, each in a `root.md`: `protected = true`; `pinned = true`; `immune = true`; `kind = "projectConvention"`; `scope = "project"` under `user/`; `title = "Notes"`; another `summary`; another `openWhen`; non-empty `codeRefs`; an evidence table; a non-empty body; `author = "dream"`.
- Note: the root texts are M2's proposed values (F10); only those strings change if M2 pins others.
- Runs: [U].

---

## Tombstones (T)

**T-M1-55 Tombstone format**
- Verifies: T1, F1, F2, M1-A5 (tombstone rows).
- [U] `TS-1` equals GOLD. Its `digest` equals SHA-256 of the decoded summary (the escapes turned into `"` and a tab), then LF, then the body's bytes, computed by the test with its own `sha2` (this pins the definition for M4). `Tombstone::for_node(N-FULL, T0)` gives a tombstone whose `id` is N-FULL's, whose `digest` equals that same test-computed hash of N-FULL, and whose bytes parse and round-trip (Z32). `parse` of a tombstone whose `digest` doesn't match any node succeeds: M1 doesn't verify digests (matching is M2's).
- Refused: `digest` of 63 characters, uppercase; `evidence` not an array; `deleted` with fractional seconds; `reason = []`; `reason = ["userDeleted", "userDeleted"]`; `reason = ["dreamDeleted"]`; keys out of order; an unknown key; a CR; 65,537 bytes (`tooLarge`). `v = 2` gives `newerFormat`.
- Runs: [U].

**T-M1-56 Delete and restore land whole**
- Verifies: T2, W1 (shapes), C2 (`Svapna-Restore` derived).
- Steps: on MR-3, a delete set (Remove `user/nodes/k3m9q2xa.md`, Put the parent node `user/nodes/p8d2r7wc.md` with the link removed, Put `user/tombstones/k3m9q2xa.toml`). Then a restore set (Put the node, Put the parent, Remove the tombstone). Then a Put of a node with no tombstone removal (action edit), and a tombstone removal with no node put (action restore).
- Expect: each is one commit. The delete has `Svapna-Node` lines for both node ids, none for the tombstone. The restore has `Svapna-Restore: k3m9q2xa`. The last two have no `Svapna-Restore`.
- Hook: SH only. M2's hook refuses a tombstone removed with no node, so the case keeps the stub when M2-A11 runs M1's cases with M2's hook.
- Runs: [U] needs git.

**T-M1-57 Tombstones are not nodes**
- Verifies: T3, E4.
- Steps: after T-M1-56's delete: `read_node(commit, user, k3m9q2xa)`; `read_tombstones(commit, user)`; `read_tree(commit)`.
- Expect: `read_node` gives `notFound`; `read_tombstones` returns the tombstone; `read_tree` lists the `.toml` as a file and follows nothing from it.
- Runs: [U] needs git.

---

## Reads (E)

**T-M1-58 The reader asks by id only**
- Verifies: E1 (by id only, never a ref name or `<commit>:<path>`), MK1, M0-K K1.6, K1.10.
- Steps: a scenario of first start, five writes, 20 `read_node`, `read_tree`, an acknowledge and `history`, with SG logging every line written to the session's stdin.
- Expect: every request line is a 64-hex object id, with only a batch verb allowed before it; no line holds `:`, `/`, `refs`, `^`, `@`, `~` or `HEAD`. One session for sizes and one for contents per reader (two pids across all the reads).
- Runs: [U] needs git.

**T-M1-59 Trees are cached per commit id**
- Verifies: E1 (trees walked by id, cached per commit id).
- Steps: `read_node` twice at the same commit; then once at a new commit.
- Expect: the second read sends exactly one request (the blob); the read at the new commit requests its trees.
- Runs: [U] needs git.

**T-M1-60 When the reader starts and stops**
- Verifies: E1 (starts after K6 and at the end of K4; stops if K7 or K8 end in `unavailable`), E3.
- Steps: a start with stale locks; a first start; a start whose trusted commit fails the start check.
- Expect: SEAM-GUARDLOG shows the lock deletes before the session spawn; on first start the session spawns after the state file is written; with the failed start check the session is gone (SG log shows it exit) and status is `unavailable { startCheckFailed }`.
- Runs: [U] needs git.

**T-M1-61 A replaced object in the trusted commit**
- Verifies: E2 (re-hash, trusted commit), P-S3, M1-A11 (first bullet), M0-K K1.6.
- Steps: replace the loose file of a trusted node's blob with a well-formed zlib stream of other content (K1.6's recipe), then `read_node`. Separately replace a trusted tree so its entry for `k3m9q2xa.md` points at an attacker's blob, then `read_node` on a cold cache.
- Expect: both give `unavailable { corruptObject }` and never return the other bytes. Control: `HG cat-file -p <commit>:user/nodes/k3m9q2xa.md` returns the attacker's blob, proving the fixture.
- Runs: [U] needs git.

**T-M1-62 A replaced object in an outside commit**
- Verifies: E2 (outside commit), X1 (unreadable outside commit), N8, M1-A11.
- Steps: OC-GOOD on `live`, then replace a blob reachable only from OC-GOOD; `check_live()`, `acknowledge(OC-GOOD)`, then `revert(OC-GOOD)`.
- Expect: held throughout, never `unavailable`; acknowledge refuses with `unreadable`; revert returns `ok`, with OC-GOOD under `refs/svapna/rejected/1`. A read of that blob at OC-GOOD after the revert gives `unreadable`, the state stays `ok`, the listener isn't called, and one diagnostics line names the commit and the object (MR23).
- Files that are missing (MR36): an outside commit adds four files; two blobs are deleted and a third has a damaged zlib header. `read_tree` lists all four, those three with no size, after one restart for all of them. Reading each of the three is `unreadable`, the fourth reads, and memory stays held. When the same reader then has that commit as its trusted one, `read_tree` gives `unavailable { corruptObject }`: the list was not kept. SG `missing-once=<blob>`: the file is listed with its size.
- Runs: [U] needs git.

**T-M1-63 A failed pending probe only clears pending**
- Verifies: E2 (pending commit), K7 (probe), M1-A8 (third bullet).
- Steps: MSI cut at `W4.11`; replace a blob of the pending commit's tree; restart.
- Expect: the probe fails, `pending` is cleared (state file bytes checked), `live` and `last` are unchanged, and the state is `ok`, never `unavailable`.
- Runs: [I] needs git.

**T-M1-64 `missing` for a trusted object, real and transient**
- Verifies: E2 (`missing` retried once on a restarted session, then `corruptObject`), M1-A11 (fifth bullet), M0-K K1.5 (zlib header), K1.10.
- Rows: a trusted loose blob deleted; a trusted loose blob whose zlib header is damaged (batch answers `missing`, logs `inflate`, keeps serving); SG `missing-once=<id>` for a present blob.
- Expect: the first two restart the session once (two session pids in SG's log) and give `unavailable { corruptObject }`, and so does `read_tree` (MR36). The transient row returns the right bytes from the restarted session and the state stays `ok`.
- Runs: [U] needs git.

**T-M1-65 A session that dies mid-object**
- Verifies: E2 (partial objects), E3 (restart, retry once), M0-K K1.5 (middle of stream, Adler trailer).
- Steps: damage a trusted blob in the middle of its zlib stream, and another at its Adler trailer, so batch prints the header line, part of the content, then exits 128. Read each.
- Expect: no partial bytes ever reach the caller; the session is restarted and the read retried once; the second death gives `corruptObject` for a trusted object and `unreadable` in an outside commit; the deaths count toward E3 only for the trusted object (Z6, MR28). While held, after two such deaths on the outside blob, a killed session and a read of the trusted commit succeed; then five reads of the outside blob in a row each give `unreadable`, start the reader at most twice per read, and leave memory `held` (MR28). Third row: the same damage in a blob of a pending commit's tree, after an MSI cut at `W4.11` and a restart: the K7 probe's second death clears `pending` (state file bytes checked) and the state is `ok`, never `unavailable` (Z6).
- Runs: [U] needs git.

**T-M1-66 Wrong object type**
- Verifies: E2 (wrong type), E8 (non-commit).
- Steps: a trusted tree whose `100644` entry names a tree object (made with HG `mktree --missing` or `hash-object -t tree --literally`); the same in an outside commit; `live` set to `OC-BLOB`.
- Expect: trusted gives `corruptObject`; outside gives held with acknowledge `unreadable`, and `read_tree` lists the entry with no size (MR36); `live` naming a blob is `Foreign`.
- Runs: [U] needs git.

**T-M1-67 The re-hash function and no new crate**
- Verifies: E2 (`<type> <size>`, NUL, content, SHA-256; `sha2` already in the workspace).
- [U] The re-hash of the empty blob is `473a0f4c3be8a93681a267e3b1e9a7dcda1185436fe141f7749120a303721813` and of the empty tree `6ef19b41225c5369f1c104d45d8d85efa9b057b53b14b4b9b939dd74decc5321`; a blob of `x\n` equals `HG hash-object` of it.
- [S] `Cargo.lock` against the merge base adds no third-party crate; `svapna-memory` uses the workspace's `sha2`.
- Runs: [U] + [S] needs git.

**T-M1-68 Reader lifecycle**
- Verifies: E3, A9, M1-A11 (second bullet).
- Steps: kill the session (by pid) once and read; kill it at FC 0 s, 30 s and 59.999 s, each followed by a read; on a fresh repo kill at 0 s, 30 s and exactly 60.000 s; on another, 0 s, 30 s and 61 s; start `gc` with SEAM-GATE holding the `gc` process and issue a read.
- Expect: one death restarts and the read succeeds. Three deaths with the third at 59.999 s give `unavailable { readerFailed }`. Deaths at 0, 30 and 60.000 s don't, and neither do 0, 30 and 61 s: the window is strictly less than 60 s from the first death (Z7). A kill with no read in flight counts (MR28). The read during `gc` waits, then returns the right bytes after `gc` ends. The reader is stopped before `gc` and when memory becomes `unavailable` (SG log shows the exit).
- Runs: [U] needs git.

**T-M1-173 A read given up during K and during `gc`**
- Verifies: I3 (MR4, MR7), E3, K, M1-A11 (deadline bullet).
- Steps, on FC (paused clock): with SEAM-GATE inside K8, then again with it holding the `gc` process, issue `read_tree`, `read_node`, `read_bench`, `read_tombstones`, `read_blob`, `history` and `check_live()`, each with a 2-second deadline, and one `read_node` with a 60-second deadline. Advance FC to 1.999 s, then 2.000 s; then release the gate.
- Expect: nothing has returned at 1.999 s. At 2.000 s each 2-second call returns `notNow { reason: deadline }` (MR7) while the gate still holds; K and `gc` go on undisturbed. After the release, the 60-second read returns the right bytes, K ends in the state it would have reached, `gc` succeeds, and a new read and `check_live()` succeed. No give-up changes the state, fires the listener or counts as a reader death.
- Runs: [U] needs git.

**T-M1-174 A read given up mid-answer leaves the reader in step**
- Verifies: I3 (MR4, MR7), E2 (partial objects), E3.
- Steps: SG `hold-answer=<id A>:<f>`. `read_node` for A with a 1-second deadline; behind it, `read_node` for B with a 1-second deadline and for C with a 60-second one. FC advances 1 s; then `<f>` is created; then A is read again. The whole sequence four times, all within 60 s of FC. Then the same with A's answer never released, so G7's scaled 10-second limit ends it.
- Expect: A and B return `notNow { reason: deadline }` at their deadline. C, and then A, return their own bytes, never part of another object's answer. Four give-ups don't give `readerFailed`, and the state stays `ok`. Where the answer never comes, the hung session is killed and replaced (one death under E3), and C still returns the right bytes.
- Runs: [U] needs git.

**T-M1-175 A deadline of zero never waits**
- Verifies: I3 (MR4, MR7), M1-A11 (deadline bullet).
- Rows: idle and `ok`; SEAM-GATE inside K8; SEAM-GATE holding `gc`; a write held at SEAM-GATE after W4 step 12 (`check_live()` only); SG `hold-answer` on another read; memory `unavailable`.
- Steps: each read of I3 and `check_live()` with a deadline of zero, FC paused.
- Expect: every call returns while the gate or hold is still in place, with FC not advanced. `history` may also return a right prefix marked as cut (MR18). Every `notNow` here is `notNow { reason: deadline }`. Idle: the right answer or `notNow`, never wrong bytes. In the K8 and `gc` rows every call gives `notNow`; in the write row `check_live()` gives `notNow`; behind a held answer, the right answer or `notNow`. `unavailable` gives `unavailable { reason }` (S5). After each row a read with a long deadline succeeds where memory is `ok`, and the state never changed.
- Runs: [U] needs git.

**T-M1-69 `read_tree`'s result**
- Verifies: E4 (files, unexpected entries, outline).
- Steps: `read_tree` of MR-3; of OC-OUT.
- Expect: MR-3's files map each L2 path to its blob id and size and `unexpected` is empty. OC-OUT's `unexpected` lists `README.md` (wrong path) and `user/nodes/x.txt` with their reasons, and SG shows no content request for their ids.
- Runs: [U] needs git.

**T-M1-70 `read_node`, `read_bench`, `read_tombstones`, `read_blob`**
- Verifies: E4, AG10.
- Steps and expect: a bench id through `read_node` gives `notFound`, through `read_bench` the node; `read_tombstones` lists the scope's tombstones; `read_blob` of OC-CRLF's node file returns its raw bytes where `read_node` gives `notCanonical`; `read_blob` of a 65,537-byte node-path blob gives `tooLarge`; `read_blob` of `README.md` is refused without reading the blob.
- Runs: [U] needs git.

**T-M1-71 Per-object caps at the edge and one past it**
- Verifies: E5 (sizes first, per-object limits), AG10, M1-A10 (no allocation past the limits).
- Rows, each in an outside commit: a commit object of exactly 65,536 bytes and of 65,537; a tree object of exactly 8,388,608 bytes and of 8,388,609; a node-path blob of 65,536 and of 65,537; a 256 MiB blob at a node path.
- Expect: the exact sizes read; one past gives `tooLarge { path, what }` naming commit, tree or blob, from `--batch-check` sizes before any content request (SG shows no content request for that id). The counting allocator's largest single allocation stays at or below 8 MiB plus 64 KiB. Each capped commit can't be acknowledged (`tooLarge`) and can be reverted.
- Runs: [I] heavy, needs git.

**T-M1-72 Per-read limits**
- Verifies: E5 (100,000 entries, four components, 64 MiB per `read_tree` of an outside commit or per acknowledge, counted as Z8 says), E4 (outline).
- Rows, each an outside commit on `live`: a tree with exactly 100,000 entries and with 100,001; a tree nested 50 levels deep (K2 `depth.py`'s shape); a commit whose commit and tree objects total exactly 67,108,864 content bytes, and one more (`read_tree` fetches no blob, so the trees are wide ones, just under their own cap); in both, 1,000 node-path blobs of 60 KiB that `read_tree` lists but doesn't read; a 256 MiB `junk.bin` and a `user/nodes/x.txt`. Each row also through `acknowledge`.
- Expect: 100,000 reads; 100,001 gives `tooLarge` with an outline. The reader never requests a subtree below depth 3, and the deeper entry is reported unexpected. The exact budget reads; one byte more gives `tooLarge` with an outline, and SG's session log shows no content request for the object that would pass the budget (its size came from `--batch-check` first, Z8). The listed-but-unread blobs don't count. The same commit over the budget reads whole once it is the trusted one (MR5). Acknowledge counts the same way per operation. Blobs outside L2 are never requested.
- Runs: [I] heavy, needs git.

**T-M1-176 The 64 MiB budget is for outside commits only**
- Verifies: E5 (MR5), K7, K8, X3 step 3.
- Setup: MR-BIG, a repo with a trusted commit of 1,100 canonical nodes of 65,000 bytes each (about 68 MiB), built by HG `fast-import` and adopted by writing the state file. SH passes everything (SH only: M2 refuses nodes this large).
- Steps: (a) `open`, then `recheck()`; (b) a one-node write on it, MSI cut at `W4.11`, restart; (c) on MR-3, the same 1,100 nodes as an outside commit on `live`, then `acknowledge`.
- Expect: (a) `ok` both times: the start check has no budget, SH sees all 1,100 nodes in one call, the session log shows each content request sent only after the one before it was answered, and the counting allocator stays within T-M1-71's bound. (b) the K7 probe has no budget either: it passes, the ref update is redone, and the state is `ok`. (c) `tooLarge`, still `held`.
- Runs: [I] heavy, needs git.

**T-M1-73 The hostile outside commit**
- Verifies: E5, X1, X3, X4, N8, M1-A10 (hostile commit), M0-K K2.5, P-S1.
- Setup: a commit over the commit cap shows nothing of its tree, so OC-HOSTILE is two commits for the reads: one with the 1 MiB message, and one with the same tree and a short message.
- Steps: `live` set to OC-HOSTILE; `check_live()`; `read_tree(live)`; `read_blob` of the 256 MiB path; `acknowledge(OC-HOSTILE)`; `revert(OC-HOSTILE)`.
- Expect: held on detection; `read_tree` returns `tooLarge` or the outline within E5's caps, with both `..` names and the non-L2, symlink-mode and executable entries reported unexpected; acknowledge refuses with `tooLarge` and stays held; revert gives `ok` with `refs/svapna/rejected/1`. The counting allocator stays within T-M1-71's bound. OUT: no file named `outside.md` exists anywhere under TR, and no hostile name is on disk.
- Runs: [I] heavy, needs git.

**T-M1-74 `history`: the call and its cap**
- Verifies: E6 (one `rev-list` call, newest first, cap 200, path a `MemoryPath`, Z35), V5, `GIT_LITERAL_PATHSPECS`.
- Steps: 250 edits of `user/nodes/k3m9q2xa.md`; `history(trusted, path, 200)`; `history(trusted, path, 201)`; then `history` with each of `--all`, `:(glob)**`, `user/nodes/*.md`, `README.md`, `user/nodes/../x.md`.
- Expect: exactly one `rev-list --max-count=<n> --end-of-options <commit> -- <path>` per valid call, with `<n>` 200 for both the 200 and 201 calls; 200 entries newest first, each with id, time and trailers. Each non-L2 path gives `invalidPath` with no process and no session request (Z35). The second layer is tested at the runner: a Memory-mode `rev-list ... -- --all` and `-- :(glob)**` through `runner.run` treat the path literally (`GIT_LITERAL_PATHSPECS=1`) and return no entries.
- Runs: [U] needs git.

**T-M1-75 `history`: outside ranges and unreadable versions**
- Verifies: E6 (outside range, messages under the commit cap, unreadable versions), X6, A6.
- Steps: an outside commit with a forged `Svapna-Actor: user` trailer, whose parent, also outside, has a 1 MiB message and changes the same file, acknowledged; a held repo with no `last` acknowledged (no `Svapna-Outside-From`); a commit in which the node fails to parse (made by HG, then acknowledged); `history` over each.
- Expect: the commits in `Svapna-Outside-From..Svapna-Acknowledged` are marked `outside`, their trailers are not parsed (the forged trailer appears nowhere), and the commit with the 1 MiB message is an `unreadable` entry with no time (MR18, MR20), its content never requested past the 64 KiB commit cap (allocator bound). With no `Svapna-Outside-From`, every ancestor of the acknowledge commit is `outside`. The unparseable version's entry has `state` `unreadable`, not an error.
- Runs: [U] needs git.

**T-M1-185 `history`: each entry's state**
- Verifies: E6 (Entries, State, Unparseable versions) (MR18, MR20), E5, I5, M1-A10 (history).
- Setup: one path `user/nodes/k3m9q2xa.md` with, oldest first: a create, an edit, a delete and a restore through `write`; then an acknowledged outside range, whose tip is clean, holding one commit each with the file at 65,537 bytes, the file non-canonical, the file with `v = 2`, the file removed, a tree on its path over 8 MiB, and a commit object over 64 KiB, the last two also changing the file.
- Steps: `history(trusted_commit(), path, 200)`; then `read_node` at the new `last`.
- Expect: one entry per commit that touched the path, newest first, and the call never fails. `state` is `present` for the create, the edit, the restore and the clean tip; `removed` for svapna's delete and the outside removal; `unreadable` for the other five outside versions. Every outside entry is also marked `outside`, with no trailers. The oversized file, tree and commit are never requested by content (sizes first), and the counting allocator stays within T-M1-71's bound. Memory stays `ok` and the last read succeeds. The entry whose commit is over the cap has its id, `unreadable` and `outside`, and no time and no trailers (MR20). Every other entry has its commit's time, the other four unreadable ones included.
- Runs: [I] needs git.

**T-M1-186 `history` cut by its deadline**
- Verifies: E6 (Deadline) (MR18), I3, MR7.
- Steps, on FC: a path with 10 versions. (a) SG `hold-answer` on the 4th newest version's blob, with a 10-second deadline; (b) SG `hold-answer` on the newest version's commit; (c) SG `hang=rev-list`; (d) no hold, `max` 5. After each, the hold released and the same call again with no hold.
- Expect: (a) at 10 s, the three newest entries, in order and whole, with the cut flag set. (b) and (c) `notNow { reason: deadline }`, never an empty list with the flag. (d) five entries, with the cut flag clear: `max` isn't a cut. Each repeat, with `max` 200, returns all 10 entries with the flag clear; the state never changes, and no give-up counts as a reader death where the answer came after release.
- Runs: [U] needs git.

**T-M1-76 `history` while held**
- Verifies: E6 (starts from the trusted commit), S4, N4, M1-A10 (history).
- Steps: OC-GOOD on `live` (held); `history(trusted_commit(), path, 200)` for a path OC-GOOD changed.
- Expect: no entry from OC-GOOD; SEAM-GUARDLOG shows check 3 before the `rev-list`.
- Runs: [U] needs git.

**T-M1-77 `read_live`: loose, packed, absent, and no git process**
- Verifies: E8 (loose file, packed, a loose file wins, results, zero git processes), MK1, P-K1, M1-A11 (fourth bullet).
- Steps: `live` loose and `packed-refs` holding an older id for `refs/heads/live`; then the loose file deleted (packed only); then neither.
- Expect: `At(loose)`, then `At(packed)`, then `Absent` after the retries (T-M1-80). Once the sessions run, a `check_live()` starts no process. It sends two session requests for a commit not seen before, the size and then the content, which is re-hashed, and one after, the size (none for `Absent`) (MR24). A commit over the 64 KiB cap is `At` with one request each time, its content is never asked for, and it isn't remembered: the commit verified before it still takes one request. It makes at most two file reads per try (SEAM-FS; not automated, there is no such seam).
- Runs: [U] needs git.

**T-M1-78 `read_live`: everything that is `Foreign`**
- Verifies: E8 (`Foreign`), X1 (symbolic ref or other content never followed), M1-A11 ("a symbolic ref, other content and a tag give `Foreign`"), M1-A10 (broken `live`).
- Rows for the loose file: uppercase hex; 63 and 65 hex; 64 hex with no LF; with CRLF; a second line; a leading space; `ref: refs/heads/live\n`; `ref: refs/heads/other\n`; empty; 1 MiB of junk; a junction in place of the file; the id of OC-TREE, OC-BLOB, OC-TAG (nothing peeled); the id of a missing object.
- Expect: each is `Foreign` and the state is `held { live: Foreign }` (Z23), never `unavailable`. For the junction row, the next locked operation then fails check 3.
- Runs: [U] needs git.

**T-M1-79 `read_live`: the packed file**
- Verifies: E8 (packed, at most 1 MiB).
- Rows: `packed-refs` with 5,000 other lines and the `live` line among them, followed by a peeled `^<id>` line; exactly 1,048,576 bytes with the `live` line last; 1,048,577 bytes; a `refs/heads/live-x` line only; files that can't be parsed: a `live` line with 63 hex, a line of invalid UTF-8, a `live` line with CRLF (Z5).
- Expect: the first two are `At`; the peeled line is ignored; the over-size file is not read past 1 MiB and gives `Foreign` (Z5); `live-x` doesn't match, so `Absent`; each unparseable file gives `Foreign` (Z5).
- Runs: [U] needs git.

**T-M1-80 `read_live`: retries for a sharing violation and a transient `Absent`**
- Verifies: E8 (read again up to 3 times, 50 ms apart), M1-A11 ("a sharing violation and a transient `Absent` are read again"), M0-K K1.10 (an outside `update-ref` renaming `live.lock` over `live`).
- Rows (SEAM-FS): a sharing violation on the first 2 opens; on the first 3 opens; on 4 opens; the loose file absent for 3 reads then present; absent for 4 reads. Then 4 violations at each `live` read inside a write (W4), an acknowledge (X3), a revert (X4) and `gc` (H1).
- Expect: the first two rows and the fourth give `At(live)`, with FC advanced by 50 ms per retry and no wall-clock sleep. Four violations give an `io` error from `check_live()` and leave the state unchanged, never `held` (Z4). Four absent reads give `Absent` (held). Inside each operation, four violations refuse it with `io`: `live`, the state file and the state are unchanged, no `update-ref` and no `gc` process starts, and TMP holds (Z4).
- Runs: [U] needs git.

**T-M1-81 `read_live` after a move and `pack-refs`, 100 times**
- Verifies: E8, MK1, M1-A11 ("returns the new tip in every one of 100 runs").
- Steps: 100 times: HG `update-ref` moves `live` to a new outside commit, then `pack-refs --all` (the loose file is gone), then `check_live()`.
- Expect: the new tip in 100 of 100 runs (the by-name batch read served the old tip in 28 of 100 in K1.10), and SG's session log never holds a ref name.
- Runs: [U] needs git.

**T-M1-82 `read_live` waits for svapna's own ref update**
- Verifies: E8 (shared lock, never overlaps svapna's ref updates), W3.
- Steps: a write held by SEAM-GATE after step 12 (ref moved, `last` not yet written); `check_live()` on another thread; release the gate.
- Expect: `check_live()` blocks until the write releases the lock, then returns `ok` with the new commit. The state never shows `held` in between (listener log).
- Waiting (MR27): while a long read holds the lock shared and a write waits for it, a new call that takes the lock with a short deadline gives `notNow { reason: deadline }`, and one with a long deadline is answered after the write, from the new commit. The long read ends first, undisturbed.
- Runs: [U] needs git.

**T-M1-83 A transient `missing` for `last` during an outside repack**
- Verifies: E8 step 3 with E2 (Z3), M0-K K1.3, K1.10.
- Steps: (a) `live` equals `last`; SG `missing-once=<last>` stands for an outside `git gc` replacing the pack under the session; `check_live()`. (b) `live` equals `last`, and `last`'s commit object is deleted from the store (a real `missing` on both asks). (c) HG moves `live` to a 64-hex id that is not `last` and names no object. (d) `live` equals `last`, and `last`'s loose object is replaced so it reads as a tree. (e) The loose commit object at `live`, not seen before, is replaced with another well-formed commit's bytes, once with `live` equal to `last` and once not (MR24).
- Expect: (a) the session is restarted (two session pids), the id asked once more, and the result is `At(last)`; the state stays `ok`, never `held` and never `unavailable`. (b) after the restart and second ask: `unavailable { corruptObject }` (Z3). (c) `Foreign`, state `held { live: Foreign }`, after one restart and second ask (Z3). (d) `unavailable { corruptObject }` (Z3). (e) `unavailable { corruptObject }` when it is `last`, else `Foreign` with the state unchanged by the read.
- Runs: [U] needs git.

---

## State and repo states (S)

**T-M1-84 The state file's exact bytes**
- Verifies: S1, P1.2 R5.
- Steps: first start at FC = T0; a write held at SEAM-GATE after step 11; the write finished; an acknowledge on a held repo with no `last`, held after X3 step 8.
- Expect, byte for byte: `{"v":1,"last":"<c0>","pending":null,"at":"2026-12-18T10:00:00Z"}` LF; `{"v":1,"last":"<c0>","pending":{"commit":"<c1>","base":"<c0>"},"at":"..."}` LF; `{"v":1,"last":"<c1>","pending":null,"at":"..."}` LF; `{"v":1,"last":null,"pending":{"commit":"<a>","base":"<live>"},"at":"..."}` LF. SEAM-FS shows each written to a temporary file and renamed, never in place; an MSI cut between the temporary write and the rename leaves the old file whole.
- Runs: [U] + [I] needs git.

**T-M1-85 What counts as a usable state file**
- Verifies: S2.
- Usable: exactly 65,536 bytes (valid JSON padded with spaces); an unknown key `"x":[1]`; keys in another order with spaces.
- Nothing recorded: missing; 65,537 bytes; not JSON; `"v":2`; `"v":"1"`; `"v":1.0` (Z36); `last` uppercase, 40-hex, 63-hex, or `5`; `pending` with one id; `pending` with a non-hex id.
- Steps: each with MR-3 present, then `open`.
- Expect: usable files lead to K5 and K7/K8 as recorded; the others take K3's "no usable state file" path (T-M1-114), except `"v":2`, which is `newerFormat` (MR25).
- Runs: [U] needs git.

**T-M1-86 States and the listener**
- Verifies: S3 (states, `unavailable` wins, change listener), I2.
- Steps: ok to held (OC-GOOD), held to ok (revert), ok to unavailable (a check 3 plant), held to unavailable, then the plant removed and `recheck()` with OC-GOOD still on `live`; a `check_live()` that finds no change.
- Expect: `status()` gives the state, reason, `live` as a `LiveRef` (`At(c)`, `Absent` or `Foreign`, Z23) and `last` for each; `on_change` fires exactly once per change with the new status; after the plant is removed the state is `held` again, not `ok`; no fire when nothing changed.
- Runs: [U] needs git.

**T-M1-183 The listener given to `open`**
- Verifies: I1 and I2 (MR16), K, M1-A9.
- Rows: a first start; a start that ends `ok`; `held`; `unavailable { gitMissing }`; `unavailable { startCheckFailed }`; a K7 repair that ends `ok`.
- Steps: SEAM-GATE inside K8 holds (K1 for `gitMissing`), `open` returns, the gate is released. Then a change (a check 3 plant with `recheck()`, or its removal). A second listener is added with `on_change` after K has ended, before that change.
- Expect: the listener given to `open` isn't called while the gate holds. When K ends it is called exactly once, with the status `status()` then gives, and never with an interim one. It is called once more for the change. A change made by HG right after K, found by `check_live()`, reaches it too. The `on_change` listener gets no first status, only the change.
- Runs: [U] needs git.

**T-M1-87 While held**
- Verifies: S4, A5, P-S18, M1-A10 (held, moves while held, no `last`).
- Steps: OC-GOOD on `live`: `trusted_commit()`, `read_tree(trusted_commit())`, `read_node`, `write`. HG moves `live` to a second outside commit; then back to `last`. Separately a held repo with no `last`: `trusted_commit()` and the reads.
- Expect: reads serve `last`; the write is refused with `held { live: At(OC-GOOD) }` (Z23); the second move updates `status().live` and fires the listener; `live` back at `last` gives `ok`. With no `last`, `trusted_commit()` is none and reads give an empty graph.
- Runs: [U] needs git.

**T-M1-88 While unavailable**
- Verifies: S5.
- Steps: a check 3 plant puts memory `unavailable`; then `read_tree`, `read_node`, `history`, `write`, `acknowledge`, `revert`, `gc` and `check_live()`.
- Expect: each read, write, acknowledge and revert returns `unavailable { reason }`; `check_live()` returns a status whose state is `unavailable` with that reason (I3); `gc` returns `notNow { reason }` at once, and SEAM-GUARDLOG shows no guard check for it (Z28); SG's log has no new line; only `recheck()` starts a Memory-mode call.
- Runs: [U] needs git.

**T-M1-89 A failed `last` write after a moved ref**
- Verifies: S6, R11, D2 (Z2).
- Steps: SEAM-FS denies the state-file write at W4 step 13; then a second write with base = the new commit; then a restart. The same for X3 step 10. Then once more with the denial at W4 step 13, no second write, and the state file overwritten with `not json` before the restart.
- Expect: the write returns the new commit id; `status()` shows `ok` with `last` = the new commit; one diagnostics line records the failure; the second write succeeds. On restart, the file still holds `pending` with `live` = `pending.commit`, so K7 finishes it and the state is `ok` (Z2). With the state file unreadable, K3's "no usable state file" rule applies and the state is `held` with `last` none (Z2). In no case does memory show `ok` with a `live` svapna didn't write or the user acknowledge.
- Runs: [U] needs git.

**T-M1-90 `recheck()`**
- Verifies: S7, I1, M1-A9 (last bullet).
- Steps: a check 3 plant, removed, then `recheck()`; SG reports git missing, then is installed (`version=git version 2.45.2.windows.1`), then `recheck()`; `recheck()` while a write is held at SEAM-GATE; `recheck()` while `ok`.
- Expect: `ok` without a restart in the first two, the listener firing once; the third waits for the write's exclusive lock, then runs K in its order (SEAM-GUARDLOG); the fourth stays `ok` with no listener call.
- Runs: [U] needs git.

**T-M1-184 `recheck` with the git to use**
- Verifies: I1 and S7 (MR17), G9, M1-A9.
- Setup: two SG layouts, `TR\GitA` (the one the runner was built with) and `TR\GitB`, each logging apart.
- Rows: (a) no git at GitA, so `gitMissing`; `recheck(GitB's cmd\git.exe)`. (b) GitA at 2.45.1, so `gitTooOld`; the same. (c) `ok` on GitA; the same. (d) from (a), `recheck` with a path that has no git, then with one at 2.45.1, then with GitB.
- Steps: after (a) to (c), a write, reads, `gc()`, a plain `recheck()`, then a Clone-mode and a Checkout-mode call through the runner the test built for the rest of svapna.
- Expect: (a) to (c) end `ok` with no restart of svapna. Every Memory-mode process from then on, the session included, is in GitB's log, from its inner binary (G4), with G9's check made once on it; the plain `recheck()` keeps GitB. The Clone and Checkout calls still use GitA, and `runner.version()` there is unchanged. In (c) the old session exits before a GitB one starts. (d) `gitMissing`, `gitTooOld`, then `ok`.
- [R] M2's resolver takes the same git after a `recheck` with a path (its own tests are M2's).
- Runs: [U] + [R] needs git.

---

## Writes (W)

**T-M1-91 Create, with the scope's first root**
- Verifies: W1 (create shape), W2, C1, C2, W8, M1-A7 (one commit each).
- Steps: MR-EMPTY at FC = T0; `write([Put user/root.md = new_root(user) with one link, Put user/nodes/k3m9q2xa.md], base = first commit, values, refs: none, actor user, action create)`.
- Expect: one commit with the base as its only parent; its tree holds exactly the two files with the given bytes; its message is, byte for byte: `svapna memory: create` LF, LF, `Svapna-Actor: user` LF, `Svapna-Action: create` LF, `Svapna-Project: user` LF, `Svapna-Node: k3m9q2xa` LF; its id equals GOLD; author and committer are `svapna <svapna@localhost.invalid>` with date `@1797588000 +0000`.
- Runs: [U] needs git.

**T-M1-92 Delete across scopes, with inbound links**
- Verifies: W1 (delete shape, A16), C2 (project lines in byte order, node lines), M1-A7.
- Steps: on MR-3, where `user/nodes/k3m9q2xa.md` is linked from `user/nodes/p8d2r7wc.md` and from `projects/PA/root.md`: Remove it, Put both parents with the link removed, Put its tombstone.
- Expect: one commit; `Svapna-Project: 3f2a9c4e-...` then `Svapna-Project: user` (byte order); `Svapna-Node: k3m9q2xa` then `Svapna-Node: p8d2r7wc` (byte order); no line for the root or the tombstone.
- Runs: [U] needs git.

**T-M1-93 Restore, relink and group**
- Verifies: W1 (restore, relink, "Group under a new heading", Q9 add-on), C2 (`Svapna-Restore`), M1-A7.
- Steps: restore the node T-M1-92 deleted (Put node, Put parent, Remove tombstone, action restore). A relink (Put two nodes, action relink). A grouping set: two nodes, one linked from `user/root.md` and one from `user/nodes/p8d2r7wc.md`, are grouped by Put of a new `index` node linking both, Put of the root with its link to the first replaced by one to the index, and Put of `p8d2r7wc` with its link to the second removed, action relink.
- Expect: each one commit with the action word in subject and trailer; the restore has `Svapna-Restore: k3m9q2xa`; the relink and grouping sets have Node lines for each put node (none for the root) and no Restore line. The grouping commit holds exactly its three Puts: the two grouped nodes' blob ids are unchanged and they have no Node line.
- Runs: [U] needs git.

**T-M1-94 Change-set size and set refusals**
- Verifies: W1 (1 to 1,000 changes, each path once, refusals), M1-A7 (refused, storing nothing).
- Rows: 1 change accepted; 1,000 Puts accepted as one commit; 1,001 refused (`invalidChange`, Z21); 0 `emptyChange`; one path twice (Put and Put, Put and Remove) `invalidChange`; a Remove of a path not in base `notFound { path }`; a Put of identical bytes `noChange`.
- Expect: every refusal starts no git process (SG log empty for the write), OC is unchanged, TMP.
- Runs: [U] needs git.

**T-M1-95 Refused actions**
- Verifies: W2 (`init` and `acknowledge` refused).
- Steps: `write(..., action init)` and `write(..., action acknowledge)`.
- Expect: each refused with `invalidChange` before any git process (Z21); nothing stored.
- Runs: [U] needs git.

**T-M1-96 State, `live` and base checks before anything is built**
- Verifies: W4 steps 2 to 4, R9, R20, A5, M1-A7 (stale base, held or unavailable).
- Rows: held; unavailable; `live` moved by HG since `last` and not yet seen; a base other than `live`.
- Expect: `held`; `unavailable`; the state moves to `held`, the listener fires and the write is refused with `held`; `staleBase { live }`. No git process in any row.
- Runs: [U] needs git.

**T-M1-97 Parse refusals name the path**
- Verifies: W4 step 6, F9.
- Rows: a Put of a non-canonical node; of a non-L2 path; of `v = 2` bytes; of 65,537 bytes.
- Expect: `notCanonical { path, offset }`, `invalidPath { path }`, `newerFormat { path }` and `tooLarge { path }`; no git process; memory stays `ok` (a refused newer `v` in a write is not R12's unavailable state, which comes only from the repo's own content).
- Runs: [U] needs git.

**T-M1-98 A hook refusal stores nothing**
- Verifies: W4 step 7, W5, N2, R3, M1-A7 ("A hook refusal leaves no new object").
- Steps: SH returns one problem for a 3-file write.
- Expect: `checkFailed { problems }` with SH's problem; SG's log has no git process for this write; OC before equals OC after; TMP.
- Runs: [U] needs git.

**T-M1-99 What the hook sees**
- Verifies: W5 (`TreeView`, base, values, refs), P-S16, P-S24.
- Steps: a write of two Puts and one Remove, with SH's callback reading every path, and running `HG cat-file -e <svapna's id of a Put blob>`. Then two writes with different `RedactionValues`.
- Expect: changed paths yield the Put bytes and parsed records; the removed path is absent; unchanged files are read through the session (requests appear only when SH asks); `base` is the base tree; `refs` is what the caller passed. The write's own read-back asks the session for sizes, not contents, so only content requests are counted. `cat-file -e` reports the Put blob missing (not stored yet). Each write's SH call sees that write's values.
- Runs: [U] needs git.

**T-M1-100 Storing the blobs**
- Verifies: W4 step 8, A2, V6, M1-A7 ("a fake git that prints a blob id other than svapna's own").
- Steps: (a) a 3-file write. (b) SG `print-id=hash-object:<another id>`. (c) SEAM-RNG forces the temporary folder name to one the test pre-created as a junction to V. (d) SEAM-GATE before step 8: plant `memory.git\info\attributes` with `* filter=evil` and append `[filter "evil"] clean = <marker>` to `config`.
- Expect: (a) one new random folder in `memory-tmp`, the blobs written there create-new, exactly one `hash-object -w --no-filters --stdin-paths` with the file list on stdin, and each stored blob id equal to svapna's own. (b) the write fails with a typed error, `live` and the state file are unchanged, TMP. (c) the create fails, the write fails, nothing is written into V. (d) check 5 rewrites the config before `hash-object`; `--no-filters` stores the exact bytes; no marker; the next locked operation fails check 3, with `info/attributes`, `extra`, as its `found`.
- Runs: [U] needs git.

**T-M1-101 Building the tree and the commit**
- Verifies: W4 step 9, A2.
- Steps: a write of two Puts and one Remove on MR-3.
- Expect, from SG: `read-tree <base>` with `GIT_INDEX_FILE` naming a file inside the new folder that didn't exist before the call; one `update-index --index-info` whose stdin is `100644 <id>` TAB `<path>` per put and `0 <64 zeros>` TAB `<path>` per removal; one `write-tree`; one `commit-tree <tree> -p <base>` with C1's message as fixed stdin bytes and G4's dates.
- Runs: [U] needs git.

**T-M1-102 Read-back catches a wrong tree or parent**
- Verifies: W4 step 10, N2, M1-A7 ("a written tree that differs from the candidate").
- Steps: SG `print-id=write-tree:<id of a valid tree with one extra file, stored by HG>`; separately SG makes `commit-tree` produce a commit with two parents.
- Expect: both writes fail before step 11; no `pending` in the state file; `live` unchanged; TMP.
- Runs: [U] needs git.

**T-M1-103 A failed `pending` write refuses with nothing moved**
- Verifies: W4 step 11, S6 (boundary), M1-A8 ("A failed step 11").
- Steps: SEAM-FS denies the state-file write at step 11.
- Expect: `io { path }`; `live` unchanged; the state file unchanged; status `ok`; the stored objects are unreachable (OC rose; `HG fsck` lists them dangling).
- Runs: [U] needs git.

**T-M1-104 The compare-and-swap and its unknown outcomes**
- Verifies: W4 step 12, N3, V1, R10, M1-A8 (fourth bullet), M0-K K1.1, K1.8.
- Rows: (a) SEAM-GATE after step 11, HG moves `live` to OC-GOOD, resume; (b) SG `run-then-hang=update-ref` with the scaled timeout; (c) SG `hang=update-ref` (before running); (d) SG `lock-then-hang=update-ref:refs/heads/live.lock`, killed at the timeout.
- Expect: (a) `update-ref` fails (git: "is at X but expected Y"), the re-read finds neither commit nor base, `pending` is cleared and the state is `held`, with `status().live` = `At(OC-GOOD)` and `last` = base. (b) `timedOut`, the re-read finds the commit, step 13 runs, the write returns the commit. (c) `timedOut`, the re-read finds the base, `pending` is cleared, the error is returned, state `ok`. (d) as (c), then K6's cleanup under the exclusive lock removes `live.lock` once the job is gone (SEAM-GUARDLOG order), and the next write succeeds.
- Runs: [U] needs git.

**T-M1-105 Recording `last` and releasing the lock**
- Verifies: W4 step 13, S1.
- Steps: a write, with a second write queued on another thread.
- Expect: the state file holds `last` = the commit and `pending` = null; the listener reports `ok` with the new `live`; the queued write starts only after the lock is released and succeeds with the new base.
- Runs: [U] needs git.

**T-M1-106 The temporary folder goes on every exit**
- Verifies: W4 (folder removed on every exit).
- Steps: the success path and every failure of T-M1-97, T-M1-98, T-M1-100 (b), T-M1-102, T-M1-103 and T-M1-104.
- Expect: TMP after each.
- Runs: [U] needs git.

**T-M1-107 Two writes at once are serialised**
- Verifies: W3, W4, M1-A7 ("Two writes at once are serialised").
- Steps: threads A and B both write with base X at the same time; then B retries with base = A's commit.
- Expect: exactly one returns a commit; the other gets `staleBase { live: <winner> }`; SG's log shows no process of the loser between the winner's first process and its `update-ref`. The retry succeeds.
- Runs: [U] needs git.

**T-M1-108 Six processes per write, in order**
- Verifies: W6, MK5, Z22.
- Steps: a 3-file write; then a set of Removes only (a node Remove with no tombstone and no other Put).
- Expect: exactly six git processes, in order `hash-object`, `read-tree`, `update-index`, `write-tree`, `commit-tree`, `update-ref`; for the Removes-only set, five, with no `hash-object` and no temporary blob file, and the commit's tree lacks the removed path (Z22); no one-shot `cat-file`, `rev-parse` or `show-ref`; `check_live()` and reads start none beyond the session.
- Runs: [U] needs git.

**T-M1-109 What M1 doesn't change in the bytes**
- Verifies: W7, W8, A15.
- Steps: write a node with `protected = false` and `updated` an hour before FC; write a `root.md` with `protected = true`.
- Expect: the stored blob equals the Put bytes (`protected` stays false, `updated` is not rewritten); the root write is refused (F10).
- Runs: [U] needs git.

**T-M1-110 Golden commit ids in CI**
- Verifies: G4 (dates), W8, C1, M1-A7 ("Golden commit ids hold in CI").
- Steps: under `scripts/ci-like.ps1` (no git identity), a fixed scenario at fixed FC times: first start, create, edit, pin, relink, delete, restore, an outside commit by HG with fixed identity and date, acknowledge.
- Expect: every commit id svapna makes equals its GOLD value (recorded on the E: Dev Drive).
- Runs: [I] needs git.

**T-M1-111 Write time**
- Verifies: W6, M1-A14, P-K2, the 9 Dec timing rule.
- Steps: on MR-500, five runs of ten 3-file writes; best of the five medians.
- Expect: within 2 seconds. The medians are reported against 400 ms (Dev Drive) and, in an NTFS run, 600 ms, and not asserted.
- Runs: [I] needs git (NTFS row for the report).

---

## Start-up and repair (K)

**T-M1-112 K1: git missing or too old stops K**
- Verifies: K1, G9, M1-A4.
- Steps: a fresh home with git missing; again with git 2.45.1.
- Expect: `gitMissing`, `gitTooOld`; no `memory-tmp`, no `memory.git`, no state file is made; SG's log has no Memory-mode call.
- Runs: [U] needs git.

**T-M1-113 K2: outside paths**
- Verifies: K2, G5 check 1, A2, AG7, M1-A9 (first bullet).
- Rows: a fresh home with no `memory-tmp`; `memory-tmp` holding a file, a read-only file, a folder tree, a junction to V, a hard link to `V\v.txt` and a file symbolic link to V (DM); a leftover `memory.git.init-abc` folder; a leftover `memory.git.init-def` that is a junction to V (Z15); svapna home itself a junction to a folder `TR\realhome` (Z14).
- Expect: `memory-tmp` is created and the fresh home starts `ok`; `memory-tmp` is emptied, files deleted as files and links removed as links, SNAP(V) unchanged; the init folder is removed, the junction removed as a link with V unchanged; with a junctioned home, start is normal and `ok`: `memory-tmp`, `memory.git` and the state file are made inside `TR\realhome`, `memory.git` is a real folder (check 1 passes), and later writes succeed (Z14; the parent check of AG7 is withdrawn).
- Runs: [U] needs git.

**T-M1-114 K3: which start**
- Verifies: K3, A10, AG1, V3, M1-A9 (third and fourth bullets).
- Rows: (a) no repo, no state file; (b) no repo, a usable state file; (c) no repo, a state file that isn't JSON; (d) no repo, a state file with `"v":2`; (e) repo and a usable state file; (f) repo, no state file, `live` = K4's first commit; (g) repo, no state file, `live` with content; (h) repo, a damaged state file, `live` = K4's first commit; (i) repo, a state file with `"v":2`, and an outside commit at `live`.
- Expect: (a) first start, `ok`; (b) `repoMissing`; (c) `repoMissing`; (d) `newerFormat`; (e) on to K5 and `ok`; (f) `last` adopted and written, `ok`; (g) `held`, with `status().live` = `At(<content commit>)` and `last` none; (h) adopted, `ok`; (i) `newerFormat` naming `memory.state.json`, no hook call, and the repo and the file byte-identical after `acknowledge`, `check_outside`, `revert`, a write and `recheck()`, each `unavailable`; `can_start_fresh` is true, and after `start_fresh()` the file is in `memory.broken-*` byte for byte (MR25).
- Runs: [U] needs git.

**T-M1-115 K3: adopting the first commit is strict**
- Verifies: K3 (the empty tree, no parent, K4's exact message).
- Rows, each with no state file: an empty-tree commit with no parent and K4's message plus one extra LF; with actor `user` in the trailer; an empty-tree commit with a parent; K4's message on a non-empty tree; K4's empty tree and exact message with another committer date.
- Expect: the first four are `held { last: none }`; the last is adopted (only the three named conditions are checked).
- Runs: [U] needs git.

**T-M1-116 K4: first start**
- Verifies: K4, L5, C1, A10.
- Steps: a fresh home at FC = T0.
- Expect: SG and SEAM-GUARDLOG show, in order: `init` in `memory.git.init-<random>`, svapna writing config and `HEAD`, the empty-tree commit, `update-ref --no-deref refs/heads/live <c> <64 zeros>`, the rename to `memory.git`, the state file with `last` = `<c>`, then the session spawn. The commit's message is `svapna memory: init` LF, LF, `Svapna-Actor: svapna` LF, `Svapna-Action: init` LF, with no Project or Node line; its id equals GOLD.
- Runs: [U] needs git.

**T-M1-117 K4: a cut between each step**
- Verifies: K4 (cuts), K2, K3, M1-A8 (last bullet).
- Steps: MSI `cut-at=K4.1` to `K4.5`, each followed by a restart.
- Expect: after K4.1, K4.2 and K4.3, K2 removes the leftover folder and a fresh first start ends `ok`; after K4.4 (renamed, no state file) K3 adopts the first commit and the state is `ok` with the same commit id; after K4.5, `ok`. Never `held` and never `repoMissing`.
- Runs: [I] needs git.

**T-M1-118 K5 and K6: stale locks**
- Verifies: K5, K6, A7, P-S3, P-S19, M1-A9 (fifth bullet), M0-K K1.8, K1.9.
- Steps: controls with HG first: with `refs/heads/live.lock`, `update-ref` fails "File exists"; with `packed-refs.lock`, `pack-refs` fails; with `gc.pid` naming the test's own live pid, `gc` refuses "already running"; with `gc.pid.lock`, `gc` fails "File exists" and leaves the file there (MR37). Then plant all of them plus `refs/svapna/kept/1.lock` and a half-written `packed-refs.new` (MR30), and start. Separately, plant the locks plus `objects/info/alternates`, and start.
- Expect: after start all of them are gone, and a svapna write, an HG `pack-refs`, an HG `gc` and a svapna `gc` all succeed. With the alternates plant, K5 fails (`guardFailed { check: 3 }`, `found` `objects/info/alternates`, `extra`) and the lock files are left in place.
- Runs: [U] needs git.

**T-M1-119 K6 after a killed call**
- Verifies: K6 ("after any Memory-mode call that was killed, once its job is gone"), V8, M1-A12 ("A killed `gc` and a killed `update-ref` leave no lock behind").
- Steps: SG `lock-then-hang=update-ref:refs/heads/live.lock` killed at the scaled timeout; SG `lock-then-hang=gc:gc.pid.lock` (MR37) killed at the scaled timeout, with `gc.pid`, `packed-refs.lock`, `refs/heads/live.lock` and `packed-refs.new` (MR30) beside it.
- Expect: SEAM-GUARDLOG shows the job gone, then the lock files deleted under the exclusive lock; the next write and the next `gc` succeed.
- Runs: [U] needs git.

**T-M1-120 K7: every branch**
- Verifies: K7, A7, V2, AG4, M1-A8 (first three bullets).
- Rows, each seeded by an MSI cut or by editing the state file: (1) `live` = `pending.commit`; (2) `live` = `pending.base` = `last`, the probe passes; (3) the same with the probe failing because SH reports a problem, the commit's parent isn't `pending.base`, it has two parents, a tree blob is missing, `pending.commit` is a blob, `pending.commit` is missing, or its tree is over an E5 cap; (4) `live` = `pending.base` ≠ `last` (an interrupted acknowledge, including one with `last` null); (5) `live` a third commit, `Absent` or `Foreign`.
- Expect: (1) `last` = `pending.commit`, `pending` null, `ok`. (2) SG shows `update-ref --no-deref refs/heads/live <pending.commit> <pending.base>`, then `last` is recorded, `ok`. (3) `pending` cleared, `live` and `last` unchanged, `ok`, never `unavailable`. (4) `pending` cleared, `held`. (5) `pending` cleared, `held`. SH's probe is one call over the whole tree, with no base, no refs and no values.
- Runs: [I] needs git.

**T-M1-121 A lost ref update is redone**
- Verifies: K7, R10, M1-A8 ("A simulated lost ref update ... is redone, not held").
- Steps: MSI cut at `W4.12`; the test writes `refs/heads/live` back to the base's bytes (the ref write lost to a power cut); restart.
- Expect: the probe passes, the ref update is redone, `live` = the commit, `ok`, not `held`.
- Runs: [I] needs git.

**T-M1-167 A stale `pending` from a failed clear is redone after a restart**
- Verifies: S1's in-memory `pending` flag (Z29), K7, W4 step 12 (unknown outcome), H1 step 2.
- Steps: a write with SG `hang=update-ref` (killed at the scaled timeout before running), and SEAM-FS denying the state-file write that clears `pending`. Then `gc()`. Then restart.
- Expect: the write returns `timedOut`; `live` is still the base; the state file still holds `pending { commit, base }`; status `ok`; the in-memory flag stays set, so `gc` returns `notNow` with no `gc` process. After the restart K7 finds `live` = `pending.base` = `last`, the probe passes, and SG shows `update-ref --no-deref refs/heads/live <pending.commit> <pending.base>`: `live` = the commit the caller was told had failed, `last` recorded, `ok`, with one diagnostics line naming the redo (Z29).
- Runs: [U] needs git.

**T-M1-122 Crash cuts across a write**
- Verifies: W4 steps 8 to 13, K2, K7, M1-A8 (first bullet).
- Steps: MSI `cut-at` each of `W4.8a`, `W4.8`, `W4.9`, `W4.10`, `W4.11`, `W4.12`, `W4.13`, then restart.
- Expect: at 8a to 10, `last` unchanged, `ok`, stray objects unreachable, `memory-tmp` emptied by K2; at 11, the probe passes and the ref update is redone; at 12, K7 finishes the record; at 13, `ok` with the new commit. After each, `HG fsck --strict` is clean and OUT holds.
- Runs: [I] needs git.

**T-M1-123 K8: the start check**
- Verifies: K8 (MR9, MR11), W5, A10, A17, P-S24, AG1, M1-A9 (sixth bullet).
- Rows: (a) a clean trusted commit; (b) SH flags a node; (c) a non-canonical node in the trusted commit, and SH flags another node; (d) a `v = 2` node, with a non-canonical node beside it and SH flagging a third (Z30); (e) held with `last`: an outside commit on `live` and `last` clean; (f) held with no `last`; (g) a trusted commit with a symlink entry at `user/nodes/33333333.md`, mode 100755 at `user/nodes/44444444.md` and a file at `user/notes.txt`, and SH flagging a node (MR26).
- Expect: (a) SH is called exactly once, and that call's `TreeView` holds every node, root and tombstone of the commit, with no base, no refs and no values; `ok`. (b) `unavailable { startCheckFailed { problems } }`. (c) `startCheckFailed` listing the parse error with its path beside SH's problem; SH is called once, and its `TreeView` lists the failed file with its path and no record (MR11). (d) `newerFormat { path }` alone, over the parse error and SH's problem (Z30). (e) the check runs on `last`, SH sees no path from the outside commit, `held`. (f) the check is skipped (no SH call), `held`. (g) `startCheckFailed` with three `invalidPath` problems, one per entry, before SH's own; SH is called once and doesn't see `user/notes.txt` (MR26). In (b) to (d) the session is stopped.
- Runs: [U] needs git.

**T-M1-124 Calls made before K ends wait for it**
- Verifies: K ("a memory call made before K ends waits for it"), I1 (Z33).
- Steps: SEAM-GATE inside K8 holds; call `open` on the test thread; then issue `status()`, `read_tree(trusted_commit())`, `check_live()`, `recheck()` and a write from other threads; release.
- Expect: `open` returns while the gate still holds, with K running on a worker thread (SEAM-GUARDLOG names a thread other than the caller's). None of the other calls, `status()` included, returns before K ends; each then completes against the state K reached, and `status()` reports K's final state, never an interim one.
- Runs: [U] needs git.

**T-M1-125 The start check on 5,000 nodes**
- Verifies: K (0.5 to 1.9 s for 5,000 nodes, off the start path), M0-K T3.
- Steps: open MR-5000, best of five.
- Expect: `ok`; the time is reported, with no bound asserted.
- Runs: [I] heavy, needs git.

---

## Outside changes (X)

**T-M1-126 Detection at every trigger**
- Verifies: X1 (start, write, `gc`, `check_live()`), R9, M1-A10 (held at start, at write, at `check_live`).
- Steps: OC-GOOD on `live`, then each trigger on a fresh copy: `open`; `write`; `check_live()`; `gc()`.
- Expect: `held`, with `status().live` = `At(OC-GOOD)` and `last` unchanged, each time, the listener firing once; the write is refused with `held`; `gc` with `notNow`.
- Runs: [U] needs git.

**T-M1-127 Deleted, symbolic and broken `live`**
- Verifies: X1, E8, S4 ("No `live`. Only revert is offered"), V4, M1-A10 (broken `live`), M0-K K2.1.
- Rows: `live` deleted by HG; symbolic to `refs/heads/other` at another commit; symbolic to a ref at `last` itself; at a missing object; at a replaced object; at OC-TAG.
- Expect: each is `held`, the symbolic ref is never followed (even when its target equals `last`, unlike the spike's write, which silently replaced the symref); `acknowledge` is refused with `unreadable { what: live }` for the deleted (`Absent`) and every `Foreign` row (Z25); `revert` gives `ok` with `refs/heads/live` a plain loose ref holding `last`, and the symbolic ref's target ref unchanged.
- Runs: [U] needs git.

**T-M1-128 Acknowledge: not held, or a stale view**
- Verifies: X3 steps 1 and 2, A4, M1-A10 (stale acknowledge).
- Steps: `acknowledge` while `ok`; `acknowledge(shown = an older outside commit)`; with SEAM-GATE after X3 step 1, HG moves `live` again, resume.
- Expect: `notHeld`; `staleAcknowledge { live }`; the third reads `live` again at step 1 and refuses `staleAcknowledge`. Nothing is written (OC unchanged, no ref added).
- Runs: [U] needs git.

**T-M1-168 When `shown` equals `live`**
- Verifies: X3 step 2 and X4 step 2 (Z23), X3 step 2 (Z25), I2, I4.
- Rows (`shown` against `live`, each for `acknowledge` and `revert`): `At(c)` against `At(c)`; `At(c)` against `At(d)`; `Absent` against `Absent`; `Foreign` (junk text A, as read earlier) against `Foreign` (junk text B, written by HG since); `At(c)` against `Foreign`; `Foreign` against `At(c)`.
- Expect: equal for the first, third and fourth rows (two foreign values are not told apart); the others refuse with `staleAcknowledge { live }`, naming the current `LiveRef`. For acknowledge, the equal `Absent` and `Foreign` rows then refuse with `unreadable { what: live }` (Z25); the `At(c)` row goes on to step 3. For revert, every equal row goes on and gives `ok` (T-M1-137).
- Runs: [U] needs git.

**T-M1-180 The `last` the user was shown**
- Verifies: X3 step 2, X3a and X4 step 2 (MR13), M1-A10 (stale acknowledge).
- Setup: `live` at outside commit X with `last` L1, as the card showed it. Then a revert, a svapna write (L2), and HG moves `live` back to X: the same `live`, another `last`.
- Rows, each for `acknowledge`, `revert` and `check_outside`: `shown_last` L1 against L2; none against L2; L2 against L2; on a held repo with no `last`, none against none, and L1 against none.
- Expect: unequal rows refuse with `staleAcknowledge { live: At(X) }`; OC, refs, the state file and the listener show nothing happened, and SH isn't called. For `revert` on the repo with no `last`, L1 gives `staleAcknowledge` or `noLast`, either one, and changes nothing. L2 against L2 goes on as usual. None against none is equal: `acknowledge` and `check_outside` go on, and `revert` gives `noLast`.
- Runs: [U] needs git.

**T-M1-129 Acknowledge a fast-forward**
- Verifies: X3 steps 3 to 10, C2, A6, M1-A10 (passing acknowledge).
- Steps: OC-GOOD (a child of `last` that edits a PA node and adds a user node); `acknowledge(OC-GOOD, inputs)`.
- Expect: SH runs once, over the whole tree (MR9), with base = `last`, the caller's values and refs. A new commit whose tree equals OC-GOOD's tree and whose only parent is OC-GOOD; its message is, byte for byte: `svapna memory: acknowledge` LF, LF, `Svapna-Actor: user`, `Svapna-Action: acknowledge`, `Svapna-Project: 3f2a9c4e-...`, `Svapna-Project: user`, `Svapna-Acknowledged: <OC-GOOD>`, `Svapna-Outside-From: <last>`, each ending LF, with no Node line. No kept ref. `pending` is written then cleared; `last` = the acknowledge commit; `ok`.
- Runs: [U] needs git.

**T-M1-130 Acknowledge a rewritten history**
- Verifies: X3 step 6, R13, V16, M1-A10 (non-fast-forward).
- Steps: OC-REWRITE, acknowledged; later another non-fast-forward outside commit, acknowledged; then a non-fast-forward acknowledge with SG hanging the ancestry test past its timeout, and one with SG failing it.
- Expect: `refs/svapna/kept/1` = the old `last`, then `kept/2`; with the ancestry test timed out or failed, `last` is kept anyway.
- Runs: [U] needs git.

**T-M1-131 A failing acknowledge stays held, and revert stays**
- Verifies: X3 steps 3 to 5 (step 5 per Z26, MR9), W5 (MR8), Q20, N8, M1-A10 (failing commit).
- Rows: OC-BAD (SH problem); OC-HOSTILE (cap); OC-OUT (path); OC-CRLF (parse); OC-CRLF plus a second node with a CR in its body and a third, canonical node that SH flags; OC-NEWER (`v = 2`); OC-NEWER plus a CRLF node and a node SH flags; an outside commit with a missing blob.
- Expect: `checkFailed`, `tooLarge`, `invalidPath`; for OC-CRLF, `checkFailed { problems }` with one problem naming the node's path and its `notCanonical` error; for the three-node row, `checkFailed { problems }` listing both parse failures with their paths beside SH's problem, and SH called once, its `TreeView` holding every file of the tree: the two failed ones with their path and no record, the rest with bytes and record (MR8, MR9); `newerFormat` for OC-NEWER, and `newerFormat` alone, with no other problem, for the mixed row (Z26); `unreadable` for the missing blob; memory stays `held` (never `unavailable`, even for OC-NEWER); no commit, kept ref or `pending` is written; `revert` then gives `ok`.
- Runs: [U] needs git.

**T-M1-178 `check_outside` gives acknowledge's answer and changes nothing**
- Verifies: X3a (MR12), X3 steps 2 to 5, W5, M1-A10 (checking only).
- Rows: OC-GOOD; every row of T-M1-131; OC-REWRITE; OC-EMPTY; a held repo with no `last` (`shown_last` none); `ok`; `live` deleted; `live` junk text; `shown` another commit.
- Steps: on each, `check_outside(status().live, status().last, inputs, deadline)`, then on the same repo `acknowledge` with the same arguments.
- Expect: OC-GOOD, OC-REWRITE and OC-EMPTY give an empty list, and the acknowledge then succeeds. Where the acknowledge gives `checkFailed { problems }`, `check_outside` returns the same problems in the same order, parse failures included. Every other row gives the error the acknowledge gives: `tooLarge`, `invalidPath`, `newerFormat`, `unreadable`, `unreadable { what: live }`, `notHeld`, `staleAcknowledge`. SH's two recorded calls are equal: same tree, base, `values` and `refs`.
- After each `check_outside`: OC, all refs, the state file's bytes and `memory-tmp` are unchanged; SG shows no `hash-object`, `commit-tree` or `update-ref`, and none of X3 step 6's ancestry test; the state is the same and the listener isn't called.
- Runs: [I] needs git.

**T-M1-179 `check_outside` holds nobody up**
- Verifies: X3a (MR12), W3 (shared), I3, M1-A10 (checking only).
- Steps: (a) SH's callback blocks inside a `check_outside`; meanwhile `check_live()`, `read_tree(trusted_commit())` and a second `check_outside` from other threads, then an `acknowledge`; then SH is released. (b) SG `hold-answer` on one of the outside commit's blobs, with a 2-second deadline on FC; then released. (c) a deadline of zero while a write holds the exclusive lock. (d) SH blocks; HG moves `live` to a second outside commit and `check_live()` records it; SH is released. (e) in its first call, SH adds a line to `config`, ends the sessions by pid and then reads every file of the base. (f) SG `hold-answer` on an outside blob; meanwhile `config` gets the line and the sessions are ended; then released. (g) SH waits until the deadline has passed, then reads a file of the base.
- Expect: (a) the first three return while SH still blocks; the `acknowledge` waits for the shared lock to be released, then succeeds. SEAM-GUARDLOG shows `check_outside` take the lock shared and never exclusive. (b) `notNow { reason: deadline }` at 2 s; the next read returns its own right bytes, the state is still `held`, and no reader death is counted. (c) `notNow { reason: deadline }` at once. (d) `staleAcknowledge { live }`, naming the second commit, never the first one's problems. (e) and (f) the check lets the lock go, `config` is written again (one diagnostics line), and it starts over: it gives the problems of a run whose reads all worked, never those of the first run in (e), where SH's reads failed. The state stays `held`, never `unavailable`, and the listener isn't called. (g) `notNow { reason: deadline }`, never an answer from a hook whose reads failed; still `held`, and the next check works.
- Runs: [U] needs git.

**T-M1-132 Acknowledge with no `last`**
- Verifies: X3 (no base, no kept step, no `Svapna-Outside-From`), S4, AG1, M1-A10 (no `last`).
- Steps: a held repo with no `last` (T-M1-114 row g); reads; `acknowledge(live)`; then the same with OC-EMPTY.
- Expect: reads give an empty graph; SH's base is none; no kept ref; the commit carries `Svapna-Acknowledged` and no `Svapna-Outside-From`; the state file goes from `last` null with `pending` set to `last` = the commit; `ok`. OC-EMPTY's empty root tree is acknowledged.
- Runs: [U] needs git.

**T-M1-133 Cuts inside acknowledge**
- Verifies: X3, X5, K7, V2, M1-A8 ("A cut inside acknowledge") (Z1, Z27).
- Steps: MSI cuts at `X3.6` (kept ref written), `X3.8` (`pending` recorded, ref not moved) and `X3.9` (ref moved, `last` not written), each then restart.
- Expect: at X3.6, `held` with `kept/1` present; acknowledging again reuses `kept/1`, and no `kept/2` exists (Z27). At X3.8, `live` = `pending.base` ≠ `last`, so `pending` is cleared and memory stays `held`. At X3.9, `live` = `pending.commit`, so K7 records `last` and the state is `ok` (Z1; M1-A8 now says the same).
- Runs: [I] needs git.

**T-M1-134 Acknowledge's ref move fails like a write's**
- Verifies: X3 step 9, W4 step 12.
- Rows: SEAM-GATE after X3 step 8, HG moves `live` to a second outside commit; SG `run-then-hang=update-ref`; SG `lock-then-hang=update-ref`. The same three for a revert, with the gate after X4 step 3, and SG `fail=update-ref:128` in place of the third.
- Expect: the first clears `pending` and is `held` with the new `live`; the second goes on to step 10 and returns the acknowledge commit; the third gives `git(timedOut)`, stays `held` with `pending` cleared, leaves no lock, and the next acknowledge succeeds. A revert that loses its swap to another commit, or to a deleted `live`, gives `held { live, last }` with the new `live`, which the state already names with no further look; the next revert works and keeps every commit it met. One that finds `live` back at `last` is `ok`; one whose move was made is `ok`; one whose move failed stays `held`.
- Runs: [U] needs git.

**T-M1-135 Revert keeps the rejected commit, once**
- Verifies: X4, X5, Q20, M1-A10 (failing commit, repeated revert).
- Steps: OC-BAD held; `acknowledge` gives `checkFailed`; `revert(OC-BAD)`; HG moves `live` to OC-BAD again; `revert(OC-BAD)`; HG moves `live` to a different outside commit; `revert`.
- Expect: the first revert writes `refs/svapna/rejected/1` = OC-BAD, moves `live` to `last` with `update-ref --no-deref refs/heads/live <last> <OC-BAD>`, writes no commit (OC unchanged), leaves the state file byte-identical, and returns `ok`. The second reuses `rejected/1` (no `rejected/2`). The third writes `rejected/2`.
- Runs: [U] needs git.

**T-M1-136 Revert refusals**
- Verifies: X4 step 2, S4.
- Rows: `ok`; `shown` other than `live`; held with no `last`.
- Expect: `notHeld`; `staleAcknowledge`; `noLast`. Nothing is written.
- Runs: [U] needs git.

**T-M1-137 Revert of an absent or foreign `live`**
- Verifies: X4 steps 2 to 4 (Z23 compare, only `At` kept, the old value for each `LiveRef`, the foreign file removed as a file) (Z23, Z24), N3's exception.
- Rows: (a) `live` deleted; (b) `live` holding the id of a missing object; (c) `live` holding OC-TREE's id; (d) `live` symbolic to `refs/heads/other` at another commit X, with no `packed-refs` line; (e) `live` junk text, with `packed-refs` holding `live` at `last`; (f) `live` junk text, with `packed-refs` holding `live` at OC-GOOD; (g) `live` a junction to a folder in V; (i) `live` a folder, empty and with a file in it; (h) `revert(shown = Foreign)` while `live` is `Absent`, and `revert(shown = Absent)` while `live` is `Foreign`.
- Expect: (a) no rejected ref; SG shows `update-ref --no-deref refs/heads/live <last> <64 zeros>`; `ok`. (b) and (c) no rejected ref (only `At` is kept); `update-ref --no-deref refs/heads/live <last> <that id>`; `ok`. (d) the loose file is deleted as a file under the exclusive lock (SEAM-FS, SEAM-GUARDLOG), `live` is read again (E8) and is `Absent`, then `update-ref` with the zero id; `refs/heads/live` ends a plain loose ref holding `last`; `refs/heads/other` still at X; no rejected ref. (e) the file is deleted, the re-read gives `At(last)`, and no `update-ref` runs; `ok`. (f) the file is deleted, the re-read gives `At(OC-GOOD)`; `refs/svapna/rejected/1` = OC-GOOD is written first, then `update-ref --no-deref refs/heads/live <last> <OC-GOOD>`; `ok`. (g) G5's check 3 comes first (X4 step 1) and refuses a link anywhere in `memory.git`: `unavailable { guardFailed { check: 3 } }`, SNAP(V) unchanged; with the junction gone and `recheck()`, `held { live: Absent }`, and a revert gives `ok`. (i) the empty folder is removed, then as (d); the other one gives `io` naming `live`, nothing is written, and memory stays `held`. (h) both refused with `staleAcknowledge`, nothing written (Z23).
- Runs: [U] needs git.

**T-M1-138 Cuts inside revert**
- Verifies: X4 ("a cut leaves either the old hold or `ok`").
- Steps: MSI cut at `X4.3`, restart, revert again; cut at `X4.4`, restart.
- Expect: at X4.3, still `held`, and the second revert reuses the rejected ref; at X4.4, `ok`. The state file is never written by revert (bytes identical across).
- Runs: [I] needs git.

**T-M1-139 Kept and rejected numbering, and never deleted**
- Verifies: X5, N7, M1-P3, L3.
- Steps: with `kept/1` and `kept/3` already present, a non-fast-forward acknowledge; a revert with `kept/1` present and no rejected ref; planted `refs/svapna/kept/007`, `refs/svapna/kept/x`, `refs/svapna/kept/2147483648` and `refs/svapna/rejected/99999999999`; a non-fast-forward acknowledge whose old `last` is already at `kept/3`; a revert of a commit already at `rejected/1`; then every remaining case and a `gc`.
- Expect: the first acknowledge writes `kept/4`; the revert writes `rejected/1`; the planted names don't change the numbering (the next kept is `kept/5`, the next rejected `rejected/2`) and are never deleted (Z27). The acknowledge whose `last` is at `kept/3` reuses it, and the revert of the commit at `rejected/1` reuses it: no new ref in either namespace (Z27). No `refs/svapna/kept/*` ref is ever removed, and no `rejected/*` ref but by H3's repair (teardown check; T-M1-194 to 205).
- [S] No Memory-mode argv deletes a ref (`update-ref -d`, `--delete`, or a `delete` line on stdin), but for H3's one drop, which names a rejected ref and its id, and none holds `symbolic-ref`. M2's resolver, in Checkout mode, only reads with it (`symbolic-ref -q <name>`, T-M2-68).
- Runs: [U] + [S] needs git.

**T-M1-140 M1 adds no diff call**
- Verifies: X2, P-S6.
- [S] No Memory-mode argv in any recorded call holds `diff`, `diff-tree`, `log -p`, `show` or `--textconv`.
- [U] The card's inputs, `read_tree(last)`, `read_tree(live)` and `read_blob`, stay within E5 on OC-HOSTILE (as T-M1-73).
- Runs: [S] + [U] needs git.

---

## Commit messages (C)

**T-M1-141 Golden messages for every action**
- Verifies: C1, C2, C3.
- [U] One commit per action word, `init`, `create`, `edit`, `delete`, `restore`, `pin`, `relink`, `acknowledge`, and since V2.5 `dream` (D1) and `undo` with `Svapna-Undo-Run` (D10a UD4; its golden message is T-D10a-31): each message equals its GOLD file byte for byte (subject `svapna memory: <action>`, LF, a blank line, trailers each ending LF, nothing after). The subject's word equals the `Svapna-Action` word.
- [S] The trailer keys and action words in the code equal the GOLD list in this test (a new key or word fails it, so a format change is listed, C3).
- Runs: [U] + [S] needs git.

**T-M1-142 Trailer derivation**
- Verifies: C2 (scopes, nodes, restore derived, never passed in), AG11.
- Steps and expect: a set touching `projects/PB`, `projects/PA` and `user` gives three Project lines in byte order, each once; Puts of two nodes and one bench file give Node lines for the three ids once each in byte order; a move (Remove from `nodes/`, Put to `bench/`, same id) gives one Node line; a set touching only `root.md` files and a tombstone gives no Node line; a node Put with its tombstone's Remove, action restore, gives `Svapna-Restore` (T-M1-181 for the rest).
- [R] The `write` API has no parameter for `Svapna-Restore` or any trailer beyond actor and action.
- Runs: [U] + [R] needs git.

**T-M1-181 `Svapna-Restore` on every restore**
- Verifies: C2 (MR14), W2 (MR19), M1-A7.
- Rows, action `restore` unless named: (a) Put of an older version's text for a live node; (b) the same with a Put of `user/root.md` as its parent; (c) a deleted node Put, its parent node Put and its tombstone removed; (d) two deleted nodes Put and both tombstones removed, with a parent node Put; (e) row (a)'s set with action `edit`; (f) row (c)'s set with action `create`. Refused, each a `restore` that removes no tombstone: (g) Puts of two live nodes; (h) Puts of a node in `user` and one in `projects/PA`, with `user/root.md`; (i) a Put of `user/root.md` alone; (j) a Put of a bench file alone; (k) a Remove of a node alone.
- Expect: (a) and (b) one line, `Svapna-Restore: k3m9q2xa`, and none for the root. (c) one line for the restored node, none for the parent, which still has its `Svapna-Node` line. (d) two lines, in byte order, none for the parent. (e) and (f) no `Svapna-Restore` line. Each message matches its GOLD file, with the trailer after the Node lines. (g) to (k) give `invalidChange` before any git process, with nothing stored (MR19); (g)'s set with action `relink` commits.
- Runs: [U] needs git.

**T-M1-143 No node text in messages or diagnostics**
- Verifies: C1, N6, D2.
- [P] Generated nodes whose title, summary, `openWhen`, body, evidence snippet and code-ref symbol each hold a unique marker, written through every action, with a `Present` result for each code ref a write adds (M2 CR5): no marker appears in any commit message (`HG cat-file commit` of every commit) or any diagnostics line.
- Runs: [P] needs git.

---

## Housekeeping (H)

**T-M1-144 `gc`'s order and call**
- Verifies: H1 steps 1, 3 and 4, MK2, MK6.
- Steps: `gc()` on MR-3 with the session running.
- Expect (SG, SEAM-GUARDLOG): exclusive lock; check 3; `check_live()`; the refusal checks; the session's exit; checks 1, 4, 5; then exactly `-c gc.writeCommitGraph=false gc --prune=2.weeks.ago` (with GM) under the 60-second timeout; then a new session. No commit-graph warning in stderr.
- Runs: [U] needs git.

**T-M1-145 `gc` refusals**
- Verifies: H1 step 2, H2, AG5, M1-A12 (refused while pending, held or unavailable, and after an unseen outside move).
- Rows: held; unavailable (Z28); the in-memory `pending` flag set (SG `fail=update-ref:128` with `live` still at the base, and SEAM-FS denying the `pending` clear that follows, so the file keeps `pending`, Z29); `live` moved by HG and not yet seen.
- Expect: `notNow { reason }` in each; no `gc` process; for unavailable, no guard check and no process at all (Z28); for the `pending` flag, a second `gc` after a successful write (which clears `pending`) runs (Z29); for the unseen move, `check_live()` finds it and the state becomes `held`.
- Runs: [U] needs git.

**T-M1-146 A planted `gc.recentObjectsHook` never runs**
- Verifies: G4 (no `gc.recentObjectsHook`), G5 check 5 before `gc` with the held handle (Z31), G6, MK6, M1-A12 (fifth bullet), M0-K follow-up 2.
- Steps: (a) append `[gc] recentObjectsHook = <marker>` to `config`, then `gc()`. (b) SG `plant-config-before=gc:[gc] recentObjectsHook = <marker>` (after check 5, before git reads the config). (c) as (b) with SG `wait-file=gc:<f>`, and a helper process trying to append the same line while `gc` waits.
- Expect: (a) check 5 rewrites the config immediately before the `gc` process, one diagnostics line, no marker, `gc` succeeds (case C). (b) SG logs its append refused (sharing violation or access denied), `config` is byte-identical to L4, no marker, G6 finds no change, `gc` succeeds and the state stays `ok` (Z31). (c) the helper's append fails while `gc` lives; HC shows the handle held until `gc` exits; no marker. In all, no argv anywhere holds `gc.recentObjectsHook` (GM).
- Runs: [U] needs git.

**T-M1-147 Everything `gc` must keep is reachable**
- Verifies: H1 (kept by refs), MK6 case A.
- Steps: a fixture with one commit reachable only from `refs/svapna/kept/1`, one only from `refs/svapna/rejected/1`, `live` = `last`, and one unreferenced commit; the runner runs `gc --prune=now` in Memory mode (fixture only).
- Expect: the kept, rejected and trusted commits and their trees read whole through the session afterwards; the unreferenced commit is pruned (why `gc` refuses while `pending`).
- Runs: [U] needs git.

**T-M1-148 `gc` beside 200 reads**
- Verifies: H1 step 3, E3, A9, M1-A12 (first bullet), M0-K K1.2.
- Steps: a thread issues 200 `read_node` calls; `gc()` starts on another thread part way through.
- Expect: all 200 return the right bytes; none fails; the session exits before the `gc` process and a new one starts after; reads during `gc` wait.
- Runs: [U] needs git.

**T-M1-149 `gc` after a cut write**
- Verifies: H1, W4 (stray objects), M1-A12 (second bullet).
- Steps: MSI cut at `W4.10`; restart; `gc()`.
- Expect: `HG fsck --strict` clean; every kept and rejected ref resolves; the trusted history reads whole.
- Runs: [I] needs git.

**T-M1-150 A `gc.pid` naming a live process, planted while running**
- Verifies: H1, K6, M0-K K1.9.
- Steps: after start, plant `gc.pid` naming the test's own pid; `gc()`; restart; `gc()`.
- Expect: the first `gc` returns `git(exit { .. })` ("already running"), the state stays `ok` and the reader restarts; after the restart K6 has removed `gc.pid` and `gc` succeeds.
- Runs: [U] needs git.

**T-M1-187 A `gc` that fails or is ended**
- Verifies: H1 step 5 (MR29), H3 step 1 (no rejected ref), K6 (MR30), M1-A12.
- Steps: (a) an object only an older trusted commit holds is deleted, with no rejected ref; `gc()` twice, then a read and a write. (b) `gc()` in a process of its own, with SG `lock-then-hang=gc:refs/heads/live.lock` and `gc.pid`, `gc.pid.lock` (MR37), `packed-refs.lock` and `packed-refs.new` beside it; the process is ended while git runs. (c) as (b) with real git and no plant, ended at 12 moments from 0 to 440 ms after the reader stopped. After (b) and (c): a restart, then `gc()`.
- Expect: (a) `git(exit { .. })` each time, memory `ok`, the listener not called, one diagnostics line with the exit code and git's words, no node text, no `pack-objects` call from svapna and no second `gc` in the same call; the read and the write succeed. (b) and (c): `ok` after the restart, no lock and no `packed-refs.new`, every kept and rejected ref resolves with its tree, `HG fsck --strict` clean, and the next `gc` succeeds.
- Runs: [U] + [I] needs git.

The cases of H3 (T-M1-194 to T-M1-205) share a fixture, **RJ**: MR-3M with an old trusted tip at `kept/1` and outside commits at `rejected/1`, `rejected/2` and so on, made by HG as `revert` leaves them (T-M1-205 uses `revert()` itself), each with a blob, a tree and a commit that nothing else holds. **Missing** means the loose file is deleted; **cut** means it is cut to half its length. **Old** means its modified time, and that of the commit's other objects, is set back 15 days. A **test** is one `pack-objects` call, the **control** the first of them, a **drop** one `update-ref -d` call.

**T-M1-194 A rejected commit with a missing object**
- Verifies: H3 steps 1, 4, 5 and 6, X5, N7, MR35, M1-A12.
- Rows: the missing object is a blob; a tree. It belongs to `rejected/2` of three.
- Steps: `gc()`; then a read, a write, and `gc()` again.
- Expect: the first `gc()` returns `Ok` and SG shows two `gc` processes. `rejected/2` is gone; `rejected/1`, `rejected/3` and `kept/1` hold the ids they held and read whole. Memory stays `ok` and the listener isn't called. The last `gc()` returns `Ok` with one `gc` process and no test.
- Runs: [U] needs git.

**T-M1-195 A rejected commit with a cut object under two weeks old**
- Verifies: H3 step 6, H1 ("Known gap"), MR35, M1-A12.
- Rows: the cut object is a blob; a tree; the commit.
- Steps: `gc()`; `gc()` again; then the times of the dropped commit's own objects, the damaged one among them, are set back 15 days, as two weeks passing would do, and `gc()` runs a third time. (With the damaged file's time alone set back, git 2.45.2 still fails for a blob or a tree: the commit that names it is recent.)
- Expect: the first call drops the ref, runs `gc` a second time and returns that run's `git(exit { .. })`. The second call returns the error with one `gc` process and drops nothing. After each, memory is `ok`, a read and a write succeed, and the damaged file is there with the modified time it had. The third returns `Ok` with one `gc` process and no test, and the damaged file is gone.
- Runs: [U] needs git.

**T-M1-196 A rejected commit with a cut object over two weeks old**
- Verifies: H3 steps 6 and 8, MR35, M1-A12.
- Rows: a blob; a tree; the commit; each old.
- Expect: `gc()` drops the ref and returns `Ok` after two `gc` processes. The damaged file and the dropped commit's own objects are gone. The other rejected refs, `kept/1` and `live` read whole.
- Runs: [U] needs git.

**T-M1-197 Damage that trusted history shares**
- Verifies: H3 step 4 (the control; a ref below `live`), N7, MR35, M1-A12.
- Rows: (a) the damaged blob is also in an older commit of `live`. (b) It is also below `kept/1`. (c) The rejected commit was accepted later, so it is below `live`, and an object of it is damaged. (d) As (c) with that commit whole, and another rejected ref damaged.
- Expect: (a) to (c): one `gc` process, the control alone, no drop, no second `gc`; `gc()` returns the error, memory is `ok`, every ref is unchanged. (d): the accepted commit's ref is tested, passes and stays; only the damaged one is dropped.
- Runs: [U] needs git.

**T-M1-198 When no repair starts, and a `gc` that fails for another reason**
- Verifies: H3 steps 1 and 3, H1 steps 1 to 3, X5, M1-A12.
- Rows, each on RJ with `rejected/1` damaged: (a) SG `hang=gc`, ended at the scaled timeout. (b) `gc()` refused: held; unavailable. (c) `gc` stopped by G5's check 3 (a planted `objects/info/alternates`). (d) No name under `refs/svapna/rejected/` fits L3's rule (`007`, `x`, `2147483648`), and the damaged commit is below one of them. (e) Memory becomes `held` after `gc` failed and before the control. Then, with nothing damaged: (f) `gc.pid` names a live process. Then, on RJ with `rejected/1` damaged: (g) `gc` is ended from outside. (h) `gc` exits 1; 127; 129; 255.
- Expect: (a) to (e), (g) and (h): no test, no drop, no second `gc`, and the first error (`notNow` in (b), `unavailable` in (c)). In (a) no lock is left. In (d) the odd names keep their ids. (f): every test passes, nothing is dropped, no second `gc`, the first error is returned.
- Runs: [U] needs git.

**T-M1-199 A test that gives no answer drops nothing**
- Verifies: H3 step 4 (what counts as damage; the time), MR35, M1-A12.
- Rows, on RJ with `rejected/1` damaged and `rejected/2` whole: (a) the control hangs. (b) The control exits 128; 1. (c) The test of `rejected/1` hangs. (d) It is ended from outside. (e) It exits 1; 127; 129; 255. (f) A guard stops it. (g) The control uses up the time all tests share.
- Expect: no drop, no second `gc`, `gc()` returns the first run's error, and every ref is unchanged. In (a) and (b) no rejected ref is tested. In (d) and (e) `rejected/2` is still tested. In (g) the refs not reached aren't tested. No hang lasts beyond the shared time, which is 60 seconds in the shipped constants. Memory is `ok`, except in (f), where the guard gives `unavailable`.
- Runs: [U] needs git.

**T-M1-200 The drops**
- Verifies: H3 step 5, K6, X5, N3, N7, MR35, M1-A12.
- Rows, on RJ: (a) the damaged ref is loose. (b) It is only in `packed-refs`. (c) HG moves it to another commit after its test. (d) HG deletes it after its test. (d2) The drop removes the ref, then its git hangs. (e) Memory becomes `held` after the tests. (f) A write that can't clear `pending` comes between the tests and the drops. (g) Two damaged refs, and the first drop exits 128. (h) The first drop hangs, with a lock file made beside the ref. (i) All three refs are damaged.
- Expect: (a) and (b): the name is gone, loose and packed; `read_live()` still returns `live`; every other ref is unchanged. (c): the ref holds the new id. (d): one call, not repeated, memory `ok`, and the next `gc()` succeeds. (d2): it counts as dropped, and `gc` runs once more. (e) and (f): no drop. (g): one call for the first ref, not repeated, and the second is dropped. (h): ended at the scaled timeout, K6 removes the lock, and the ref is left. (i): one call for each, in `<n>` order. Every call is `update-ref --no-deref -d refs/svapna/rejected/<n> <id>`, with the id the test had. The drops share 50 seconds in the shipped constants.
- Runs: [U] needs git.

**T-M1-201 A repair that is cut**
- Verifies: H3 step 7, K6, M1-A12.
- Steps: RJ with three damaged refs, missing objects. The process is ended at each step: the repair started, the control done, each test done, the exclusive lock taken, each drop done. A last row ends it inside a drop, with the ref's lock file there. Then a restart and `gc()`.
- Expect: before the restart, exactly the refs dropped so far are gone. No `pending` is ever in the state file, whose bytes don't change. After the restart the state is `ok` with no lock left, and `gc()` returns `Ok` with every damaged ref gone and the others there.
- Runs: [I] needs git.

**T-M1-202 Reads and writes during the repair**
- Verifies: H3 step 2, W3 (MR27), M1-A12.
- Steps: RJ with `rejected/1` damaged; SG holds one test open. (a) A read. (b) A write, which then waits; the test is let go. (c) As (b) while the control is held. (d) A read while a drop is held.
- Expect: (a) the read completes while the test runs. (b) and (c): the write doesn't complete while the held call runs; it completes, and its `update-ref` comes after the held call and before the next test starts. The repair then goes on with the ids it read, and the write's commit is `live` afterwards. (d) The read waits for the drops.
- Runs: [U] needs git.

**T-M1-203 The form of the two calls**
- Verifies: H3 steps 3 to 5, G3 (the cap), G4, G5, G6, N1, GM, HC, M1-A12.
- Steps: (a) RJ with two damaged refs and `kept/1`, SG logging. (b) The control's output is over 16 MiB. (c) A config with `core.fsmonitor`, `core.hooksPath` and `gc.recentObjectsHook`, a `reference-transaction` hook, and `objects/info/alternates`, each planted before a test and before a drop.
- Expect: (a) every test's arguments end in `pack-objects --revs --stdout -q`. The control's stdin is `live`'s id and each kept id, one per line; a test's is the ref's id, then `^<id>` for `live` and for each kept ref. The tests run in `<n>` order (with `rejected/10` after `rejected/9`). GM holds for every call. `memory.git` holds no new file after the tests. (b) No `outputTooLarge`: the control passes and the damaged ref is dropped. (c) No marker; a config is rewritten first and the repair goes on; a failed guard starts no process and gives `unavailable`.
- Runs: [U] needs git; (b) heavy if over a minute.

**T-M1-204 The repair's diagnostics lines**
- Verifies: H3 step 9, D2, N6, DG, M1-A12.
- Steps: the logs of T-M1-194, T-M1-195, T-M1-197 (a), T-M1-199 (c) and (e), and T-M1-200 (c) and (g).
- Expect: one line when the repair starts; one when the control fails, with its exit code and git's words, and then none for a ref; one line with the ref's name and commit id before its drop starts (the drop is held open to see it), and one after it with the outcome; for a refused drop, what the ref holds now; one line for each ref not tested, with why; one line at the end with the three counts and the second `gc`'s result. After T-M1-195's first call that line says housekeeping works again once the damaged files are two weeks old. No line holds node text.
- Runs: [U] needs git.

**T-M1-205 A dropped ref's number, and its readers**
- Verifies: X5, H3 step 8, N9 (as M1 gives it).
- Steps: `rejected/1` whole and `rejected/2` damaged; `gc()` drops `rejected/2`. A read of the dropped commit's damaged file. A revert of another outside commit.
- Expect: the read gives `unreadable`, and memory stays `ok`. The new commit is at `rejected/2`.
- Runs: [U] needs git.

---

## Policy (Y)

**T-M1-151 Agent reads of the memory paths are denied**
- Verifies: Y1, Y2 (first bullet), P2.1 R5, P-S25, M1-A13.
- [U] In `crates/policy`: `read_file` of `H\memory.git\HEAD`, `H\memory.git\objects\ab\cd...`, `H\memory.state.json`, `H\memory-tmp\x` and `H\memory.broken-20261218T100000Z\memory.git\HEAD` is denied in every mode.
- Runs: [U].

**T-M1-152 Agent writes ask, with no Always allow, and stop Auto**
- Verifies: Y2 (second bullet), A1 O3.
- [U] `write_file` and `edit_file` to each path of T-M1-151 ask with no Always allow offer in Ask and in Accept edits, and are hard stops in Auto.
- Runs: [U].

**T-M1-153 Shell commands on the memory paths**
- Verifies: Y2 (third bullet), Y1.
- [U] `git -C ~/.svapna/memory.git commit -m x`, `echo x > ~/.svapna/memory.state.json` and `rm -rf ~/.svapna/memory-tmp` ask in every mode and are hard stops in Auto.
- [S] A1's golden verdict files are byte-identical to the merge base, and no verdict-engine source changed.
- Runs: [U] + [S].

---

## Interfaces, records and must nots (I, D, N)

**T-M1-154 `open` never fails**
- Verifies: I1, N8.
- [U] Over every fault fixture in this document (git missing, every plant, every damaged state file, every broken `live`, a corrupt trusted object), `MemoryRepo::open` returns a repo whose `status()` names the state; TE holds.
- Runs: [U] needs git.

**T-M1-155 Crate dependencies**
- Verifies: I (dependencies), Q26, A17.
- [S] `cargo metadata`: `svapna-memory` depends on `svapna-store` and `svapna-policy` (the runner is in `svapna-store`) and never, directly or through another crate, on `svapna-agent`. `Cargo.lock` adds no third-party crate; `deny.toml` covers the new crate.
- Runs: [S].

**T-M1-182 `MemoryReader` can only read**
- Verifies: I8 (MR15), I3, B3, P-S14.
- [S] The public methods of `MemoryReader` equal a list in this test: `check_live()`, I3's reads, `tree_view` (MR33) and `find_run` (D1 MA3) among them, and `new_id`; `new`, `stop` and `starts`; and `process_ids`, which only test builds have. It has no way to reach `write`, `acknowledge`, `check_outside`, `revert`, `gc`, `recheck` or `start_fresh`, and none that returns a `MemoryRepo`. No source in `svapna-agent` names `MemoryRepo`.
- [U] A `MemoryReader` made right after `open` waits for K as `MemoryRepo`'s reads do, gives the same results as they do in `ok`, `held` and `unavailable`, keeps their deadlines, and still works after `recheck()`, `gc()` and `start_fresh()`.
- [R] Only the daemon's `MemoryHub` holds a `MemoryRepo` (M4).
- Runs: [U] + [S] + [R] needs git.

**T-M1-206 A view of one commit**
- Verifies: MR33, I3, W5, E5.
- Steps: `tree_view` of the trusted commit and of an outside one. With a view open, a write commits; the view is read before and after it. A view of a tree over a cap, of a commit that isn't there, and of one not read before, with a deadline that has passed.
- Expect: `files()` holds exactly the files on L2's paths, with their blob ids and sizes; `bytes()` gives each as stored and `record()` parses it. A path the commit lacks is `notFound`. The write doesn't wait for the view, which still gives the old commit. The others are `tooLarge`, `unreadable` and `notNow`.
- Runs: [U] needs git, M4 PR2.

**T-M1-156 Types**
- Verifies: I5, I7, L3.
- [U] `CommitId::parse` accepts exactly 64 lowercase hex characters; `NodeId` the F3 form or `root` (in a root only); `MemoryPath` exactly L2's grammar; `LiveRef` has `At`, `Absent`, `Foreign`; `GitMode` has `Clone`, `Memory`, `Checkout { global_config }`; `MemoryError`'s `unreadable` carries `what` and no path (MR6). Every `MemoryError` variant in the spec's list is produced by at least one case in this document (the coverage table's errors row).
- Runs: [U].

**T-M1-157 Diagnostics lines and no records**
- Verifies: D1, D2.
- [U] Exactly one diagnostics line each for: a write, an acknowledge, a revert, a state change, a config rewrite, a config change during a call, a `gc`, a lock cleanup, a repair outcome and a fresh start; each line names the action, the commit ids, the state and the reason, and the fresh start's names the old state and reason, the new folder and what was moved (a refused one included, T-M1-163); a state change to `guardFailed` with a `found` gives its word and path too (T-M1-211); DG holds. No chat or task record file is created anywhere under H.
- Runs: [U] needs git.

**T-M1-158 `live` moves only by compare-and-swap under the exclusive lock**
- Verifies: N3, W3, NS.
- [U] Over every case in this document (a shared hook), NS holds for each change of `refs/heads/live` made by svapna, and HG's outside moves are the only other changes. The one other change svapna makes is T-M1-137's removal of a foreign loose `live` file under the exclusive lock (Z24).
- [S] No M1 source writes a file under `memory.git\refs` or `packed-refs` itself; the only deletion there is X4's foreign-file removal (Z24).
- Runs: [U] + [S] needs git.

**T-M1-159 No Checkout-mode call under the exclusive lock**
- Verifies: W3 ("No Checkout calls"), P-S16, W5.
- [U] SEAM-GUARDLOG over every case: no Checkout-mode spawn while the exclusive lock is held. [R] `svapna-memory` takes code-ref results as values (`RefResults`) and holds no resolver.
- Runs: [U] + [R] needs git.

**T-M1-160 A broken repo never crashes the daemon**
- Verifies: N8, N4, S3.
- [P] Random damage to files under `memory.git` (truncate, flip a byte, delete, replace with a folder) and to the state file, then `open`, `read_tree(trusted_commit())`, a write, `check_live()`, `acknowledge` and `revert`: no panic; every outcome typed; whenever the state is `held` with a `last`, `revert` is offered and works unless the damage hit a guard; no read returns content of a commit that is neither trusted nor capped by E5.
- Runs: [P] needs git.

---

## Starting memory fresh (B)

**T-M1-161 When "Start memory fresh" is offered**
- Verifies: B1, S7, I2, W3, M1-A15 (first bullet).
- Rows, `can_start_fresh` true: `unavailable` with each of `guardFailed`, `repoMissing`, `newerFormat`, `corruptObject`, `readerFailed`, `startCheckFailed`, `ioFailed`; `held` with no `last`. False: `gitMissing`; `gitTooOld`; `ok`; `held` with a `last`.
- Steps: for each row, `status()`, then `start_fresh()`. Then two races, with SEAM-GATE holding a `recheck()`'s exclusive lock while `start_fresh()` waits: (a) the status read before showed `guardFailed`, the plant is gone, and the `recheck()` ends `ok`; (b) the status read before showed `ok`, and the `recheck()` finds a check 3 plant.
- Expect: true rows end `ok` (T-M1-162). False rows give `notNow { reason }`; SNAP(H) is unchanged, no `memory.broken-*` folder exists, no process starts, and the session keeps its pid where one ran. (a) gives `notNow` and changes nothing; (b) runs, since the state is judged under the lock (B1).
- [R] The only caller is the app path behind P2.4 C1, after the confirmation (B2; M4's). `svapna-memory` never calls `start_fresh()` itself.
- Runs: [U] + [R] needs git.

**T-M1-162 The set-aside, then a new empty memory**
- Verifies: B3 (order, names), B4 (rename only, links moved as links, no G5 check first), S5, W3, AG12, M1-A15 (second, third and fourth bullets).
- Rows at FC = T0: (a) `startCheckFailed` on MR-3, with a junction to V inside `memory-tmp`; (b) `held` with no `last` (T-M1-114 row g), session running; (c) `memory.git` a junction to `V\repo.git` (`guardFailed`); (d) `repoMissing`, with only the state file and `memory-tmp`; (e) no `memory-tmp`, removed after start; (f) `memory.broken-20261218T100000Z` and `memory.broken-20261218T100000Z-2` planted beforehand, each with one file; (g) a second fresh start in the same second as (a), after a check 3 plant and `recheck()` make the new memory `unavailable`; (h) row (a) with SG `fail=init:128`.
- Expect:
  - SEAM-GUARDLOG and SEAM-FS show, in order: exclusive lock; the session's exit where one ran; `memory.broken-20261218T100000Z` created new; one rename each for `memory.git`, `memory.state.json` and `memory-tmp`; then K. Between the lock and the last rename there is no G5 check, no git process, and no open, listing or write of a moved item.
  - Each moved item's SNAP equals its SNAP before the call, and SNAP(V) is unchanged. (c) the folder holds the junction itself, still pointing at `V\repo.git`. (d) and (e) only the items present are moved.
  - (a) to (g) end `ok`, with `live` = `last` = a new first commit of the empty tree, `read_tree` empty, `can_start_fresh` false, and a write accepted. The listener fires for the change.
  - (f) uses `-3` and leaves both planted folders unchanged. (g) uses `-2`, and the first folder is unchanged.
  - (h) all three items are set aside, and the state is the `unavailable` K found, never the old `startCheckFailed`.
  - A read of (b)'s `live` whose answer SG holds makes the call wait: the read returns its own bytes, or `notNow` at its deadline, and the fresh start then ends `ok`. A read that arrives while the items are moved waits, and gives `unreadable` from the new memory.
- Runs: [U] needs git.

**T-M1-177 A fresh start forgets the old memory's cached state**
- Verifies: B3 step 2 (MR1), E1 (tree cache), S1 (`pending` flag), H1.
- Steps: (a) on MR-3, `read_tree(<old last>)` and `read_node` at it, so its trees are cached; a check 3 plant and `recheck()` make memory `unavailable`; `start_fresh()`; the same reads again. (b) The in-memory `pending` flag set as in T-M1-145, then a check 3 plant found by a write, so memory is `unavailable` with the flag still set; `start_fresh()`; `gc()`. (c) as (a) with SG `fail=init:128`, then `status()`.
- Expect: (a) `unreadable { what }`, never a cached tree and never `corruptObject`; memory stays `ok` (T-M1-172). `status().last` is the new first commit. (b) `gc` runs, with no `notNow`. (c) `status().last` is none, not the old commit.
- Runs: [U] needs git.

**T-M1-163 A rename refused after something moved**
- Verifies: B5 (Z34), S7, M1-A15 (fifth bullet).
- Rows: the lock helper holds, without delete sharing, (a) `memory.state.json`; (b) a file inside `memory-tmp`. Each from `guardFailed` and from `held` with no `last` and a state file that isn't JSON.
- Steps: `start_fresh()`; then, with the helper released, `start_fresh()` again at FC + 1 s. On a copy of (a), `recheck()` in place of the second call.
- Expect: the first call gives `io { path }` naming the refused item. The items before it are in the new folder byte-identical, the refused one and any after it are in place, and nothing is deleted or moved back. K doesn't run (no git process). The state is `unavailable { ioFailed }` with `can_start_fresh` true. The second call moves the rest into a folder of its own, leaves the first folder unchanged, and ends `ok` and empty. On the copy, `recheck()` gives `repoMissing`, still offered.
- Runs: [U] needs git.

**T-M1-169 A refusal before anything moved**
- Verifies: B5 (nothing moved), B3 step 3, M1-A15 (fifth bullet).
- Rows: the lock helper holds `memory.git\HEAD` without delete sharing; SEAM-FS denies creating the `memory.broken-*` folder. Each from `guardFailed` and from `held` with no `last`.
- Expect: `io { path }`; all three items in place with SNAPs unchanged; no `memory.broken-*` folder left (the empty one is removed); K doesn't run; the state and reason are what they were, with `can_start_fresh` true. From `held`, a new session starts and `read_tree(live)` works. One diagnostics line names the folder, and says why when it could not be made (D2). With the cause removed, calling again ends `ok`.
- Runs: [U] needs git.

**T-M1-170 A cut part-way through a fresh start**
- Verifies: B6, K2, K3, K4, M1-A15 (sixth bullet, MR3).
- Steps: from `startCheckFailed` on MR-3, MSI cuts at `B3.1` (state checked), `B3.2`, `B3.3`, `B3.4a`, `B3.4b`, `B3.4c` and, inside B3's K, `K4.1` to `K4.5`; each then a restart. One more at `B3.4a`, from `held` with no `last` because the state file has `"v":2`. Where the button is still offered, `start_fresh()` again.
- B3.1 and B3.2 change nothing on disk, so a cut there is a restart with no call; the cut at B3.3 stands for all three.
- Expect: at B3.1, B3.2 and B3.3 nothing has moved, so the restart finds `startCheckFailed` again, still offered, and an empty `memory.broken-*` folder may remain (MR3). At B3.4a, `repoMissing`, or `newerFormat` with the `"v":2` file (K3), offered in both. At B3.4b, a first start and `ok`, with K2 emptying the `memory-tmp` left in place. At B3.4c and every K4 cut, `ok` and empty. Every item already moved is byte-identical after the restart. The second call ends `ok` and uses a folder of its own.
- Runs: [I] needs git.

**T-M1-171 Set-aside memory is never touched again**
- Verifies: B7 (first bullet), K2, N7, M1-A15 (last bullet).
- Steps: after T-M1-162 row (a): a restart, `recheck()`, three writes, a held state with a revert, `gc()`, a cut write with a restart, and a second fresh start a day later on FC.
- Expect: SNAP of the first `memory.broken-*` folder is identical after each step, and SEAM-FS shows no open, listing or delete inside it. No argv names it.
- [S] No M1 source deletes or opens a path under `memory.broken-*`, apart from the create, the moves into it, and B5's removal of an empty new folder.
- Runs: [I] + [S] needs git.

**T-M1-172 A read at a commit that isn't in the repo**
- Verifies: B7 (second bullet, MR2), E2 (trusted commit, `missing`), MR6, M1-A15 (seventh bullet).
- Setup: MR-3's `last` is kept as `<old>`; memory is made `unavailable` and started fresh.
- Steps: `read_tree(<old>)`, `read_node(<old>, user, k3m9q2xa)`, `read_bench`, `read_tombstones`, `read_blob` and `history(<old>, path, 10)`; `read_tree(<old>)` five more times at the same FC time; `read_tree` at the id of a blob, of a tree and of a tag in the new repo; the reads at `<old>` once more while `held` (OC-GOOD on `live`); then, back at `ok`, a write and a read at the new `last`.
- Expect: every read at `<old>`, or at an id that isn't a commit, gives `unreadable { what }`, which carries no path (MR6). The state doesn't change (`ok` stays `ok`, `held` stays `held`) and the listener isn't called, however often it is asked: a `missing` answer is not a reader death (E3). SG `missing-once=<older commit>` for an older commit that is present returns its tree (E2's one retry). The write and the new read succeed.
- Broken below a commit that isn't trusted (MR23), each on its own MR-3 with an older or outside commit: its commit object replaced with another well-formed commit; one of its trees, then one of its blobs, deleted; the blob's id naming a tree. Each read gives `unreadable`, naming the path, or the commit when its own object is wrong, but `read_tree` lists the file whose blob is deleted or is a tree, with no size (MR36); the state is unchanged, and one diagnostics line names the commit and the object.
- Contrast: the same below the trusted commit, and `last`'s own commit object deleted, give `unavailable { corruptObject }`.
- Runs: [U] needs git.

---

## Count

217 cases, T-M1-01 to T-M1-217 (212 to 217 follow T-M1-165, 207 to 211 follow T-M1-17, 188 to 193 follow T-M1-26, 187 and 194 to 205 follow T-M1-150, 164 to 166 follow T-M1-28, 167 follows T-M1-121, 168 follows T-M1-128, 173 to 175 follow T-M1-68, 176 follows T-M1-72, 177 follows T-M1-162, 178 and 179 follow T-M1-131, 180 follows T-M1-168, 181 follows T-M1-142, 182 and 206 follow T-M1-155, 183 follows T-M1-86, 184 follows T-M1-90, 185 and 186 follow T-M1-75). Automatable: all but the [R] parts. [U]: most cases; [P]: 37, 143, 160, and parts of 31, 48; [S]: parts of 02, 03, 32, 51, 67, 139, 140, 141, 153, 155, 158, 171, 182; [I]: 06, 25, 63, 71 to 73, 110, 111, 117, 120 to 122, 125, 133, 138, 149, 170, 171, 176, 178, 185, 191, 201, and parts of 03, 04, 84; heavy: 71, 72, 73, 125, 176; review: parts of 29, 142, 159, 161, 182, 184; pending: none.

## Coverage map (spec rule to cases)

| Rule | Cases |
| --- | --- |
| G1 | 03, 04 |
| G2 | 04, 23, 24, 101 |
| G3 | 05, 06, 07, 09, 166, GM, GK |
| G4 | 08, 09, 10, 11, 12, 13, 14, 146, GM |
| G5 check 1 | 16, 209, 113 (home may be a link), 215 |
| G5 check 2 (deleted) | 11 (no no-hooks folder in Memory mode) |
| G5 check 3 | 11, 17, 18, 78, 100, 118, 207, 208, 209, 210, 212, 213, 214 |
| G5 check 3, "What it found" | 207, 208, 209, 210, 211 |
| G5 check 4 | 19, 209, 212, 213, 214 |
| G5 check 5 | 20, 21, 100, 146, 12, 22, 164, 165, 212, 213, 214, HC |
| G5 order, frequency, no re-locking | 15, 34, GM |
| G6 | 12, 22, 146 |
| G7 | 23, 14, 166 |
| G8 | 24, 25, 26, 14, 28, 188 to 193, GK |
| G9 | 08, 27, 112 |
| G10 | 28 |
| L1 | 29 |
| L2 | 30, 31, 69, 156 |
| L3 | 32, 116, 137, 139 |
| L4 | 33, 20 |
| L5 | 34, 116 |
| L6 | 35, OUT |
| F1 | 36, 38, 39, 40, 41 |
| F2 | 37, 39, 42, 43 |
| F3 | 47, 48, 54 |
| F4 | 42, 44, 45, 46, 51 |
| F5 | 49, 43 |
| F6 | 50 |
| F7 | 37, 44 |
| F8 | 52 |
| F9 | 53, 46, 50, 97 |
| F10 | 36, 54, 109 |
| T1 | 55, 38 |
| T2 | 56 |
| T3 | 57 |
| E1 | 58, 59, 60, 23, 177 |
| E2 | 61, 62, 63, 64, 65, 66, 67, 18, 83, 172 |
| E3 | 68, 23, 65, 148, 172, 173, 174 |
| E4 | 69, 70, 57 |
| E5 | 71, 72, 73, 75, 140, 176 |
| E6 | 74, 75, 76, 185, 186 (path a `MemoryPath`: 74) |
| E7 | 35 |
| E8 | 77, 78, 79, 80, 81, 82, 83, 12 |
| S1 | 84, 105, 167 (in-memory `pending` flag: 145, 167) |
| S2 | 85 |
| S3 | 86, 160, 168, 207, 209, 210 |
| S4 | 87, 76, 127, 132, 136 |
| S5 | 88, 145, 162 |
| S6 | 89, 103 |
| S7 | 90, 22, 161, 163, 184 |
| W1 | 91, 92, 93, 94, 56, 53 |
| W2 | 91, 95, 181 |
| W3 | 82, 107, 158, 159, 161, 162, 179 |
| W4 steps 1 to 7 | 96, 97, 98, 15 |
| W4 step 8 | 100 |
| W4 step 9 | 101 |
| W4 step 10 | 102 |
| W4 step 11 | 103 |
| W4 step 12 | 104, 134 |
| W4 step 13 | 105, 89 |
| W4 temp folder | 106, TMP |
| W5 | 98, 99, 159, 131, 123 |
| W6 | 108 (five with no `Put`), 111 |
| W7 | 109, 54 |
| W8 | 91, 109, 13 |
| K (off the start path) | 124, 125, 173, 175 |
| K1 | 112 |
| K2 | 113, 117, 34 |
| K3 | 114, 115, 117, 170 |
| K4 | 116, 117 |
| K5 | 118 |
| K6 | 118, 119, 104, 150 |
| K7 | 120, 121, 122, 63, 65, 89, 133, 167 |
| K8 | 123, 60, 176 |
| X1 | 126, 127, 62 |
| X2 | 140 |
| X3 | 128, 129, 130, 131, 132, 133, 134, 168, 72, 180 |
| X3a | 178, 179, 180 |
| X4 | 135, 136, 137, 138, 62, 73, 127, 168, 180 |
| X5 | 139, 135, 133, 194, 198, 200, 205 |
| X6 | 75 |
| B1, B2 | 161 |
| B3, B4 | 162, 177 |
| B5 | 163, 169 |
| B6 | 170 |
| B7 | 171, 172, 177, 151 |
| C1 | 141, 91, 116, 143 |
| C2 | 141, 142, 92, 93, 56, 129, 181 |
| C3 | 141 |
| H1 | 144, 145, 146, 147, 148, 149, 150, 187, 195 |
| H2 | 145 |
| H3 | 194 to 205, 07 (output thrown away) |
| Y1 | 151, 153 |
| Y2 | 151, 152, 153 |
| I1 | 154, 183, 184, 124 (`open` returns at once; every other call waits) |
| I2 | 86, 168, 161, 183 |
| I3 to I5 | 156, 55 (`Tombstone::for_node`), 168, 173, 174, 175 (deadlines), and every case through the API |
| I6 | SH in every write case |
| I7 | 156, 24 |
| I8 | 182 |
| D1, D2 | 157, 143, 211, 215, DG |
| N1 | 15, 17, GM |
| N2 | 98, 99, 102 |
| N3 | 158, 104, 137 (the foreign-file exception), NS |
| N4 | 76, 87, 160 |
| N5 | 35, OUT |
| N6 | 143, DG |
| N7 | 139, 171, 194, 197, 200 |
| N8 | 154, 160, 62, 131, TE |
| AG7 (parent check withdrawn) | 113 |
| M1-A1 | 03, 04, 05, 07, 08, 09 |
| M1-A2 | 16, 17, 207, 208, 209, 19, 20, 21, 22, 11, 01, 164 |
| M1-A3 | 25, 01 |
| M1-A4 | 27, 112 |
| M1-A5 | 36 to 47, 52, 54, 55 |
| M1-A6 | 30, 31 |
| M1-A7 | 91 to 94, 96, 98, 100, 102, 107, 110, 181 |
| M1-A8 | 122, 121, 63, 120, 104, 103, 133, 117, 167 |
| M1-A9 | 113, 114, 116, 118, 123, 90, 183, 184 |
| M1-A10 | 126 to 135, 73, 76, 87, 168, 178, 179, 180, 185 |
| M1-A11 | 61, 62, 64, 68, 23, 77 to 81, 83, 173, 174, 175 |
| M1-A12 | 148, 149, 145, 119, 146, 147, 187, 194 to 204 |
| M1-A13 | 151, 152, 153 |
| M1-A14 | 111 |
| M1-A15 | 161, 162, 163, 169, 170, 171, 172, 177 |
| MK1 | 58, 77, 81 |
| MK2 | 15, 08, 111, 144 |
| MK4 | 12, 25, 26 |
| MK5 | 11, 32, 108 |
| MK6 | 146, 147, 144 |
| M1-P1, M1-P2, M1-P3 | 49; 32, 33, 67; 139 |
| M1-P4 (a), decided 19 Dec | 161, 162, 163, 169, 170, 171, 172, 177 |
| Errors | `held { live: LiveRef }` 87, 96, 104, 114, 126; `unavailable` 88; `notHeld` 128, 136; `noLast` 136; `notNow` 145, 88, 167, 161; `notNow { reason: deadline }` 173, 174, 175, 179, 186; `staleBase` 96, 107; `staleAcknowledge { live: LiveRef }` 128, 136, 168, 179, 180; `emptyChange`, `noChange`, `notFound` 94; `invalidChange` 94, 95, 181; `invalidPath` 31, 97, 74; `notCanonical` 39 to 47, 52, 97 (id against file stem 47; `v = 1` not first 40); `newerFormat` 40, 97, 21, 114, 123; `tooLarge` 38, 71, 72; `unreadable` 62, 75; `unreadable { what: live }` 127, 168; `unreadable` for a requested commit that isn't there 172, 177; `checkFailed` 98, 131 (with parse failures); `git` 28, 150; `io` 103, 80 (inside each operation); `unavailable { guardFailed { check: 5 } }` 21, 165; `unavailable { guardFailed { check: "template" } }` 34; `unavailable { corruptObject }` from `live` 83; `GitError::NotAllowed` 24, 28 |
| M0-K facts | K1.1 104; K1.3 83; K1.5 64, 65; K1.6 58, 61; K1.8 104, 118; K1.9 118, 150; K1.10 81, 80, 58; K2.1 17, 20, 127; K2.1a 16, 100; K2.3 11; K2.4 25; K2.5 73, 71; K2.6 26; K2.7 12, 25; T2 111; T3 125; follow-up cases A, C, E to H 146, 147, 09; follow-up 2 (held config) 12, 22, 146, 164 |
| Rulings Z1 to Z37 | Z1 133; Z2 89; Z3 83; Z4 80; Z5 79; Z6 65; Z7 68; Z8 72; Z9 07, 166; Z10 08; Z11 24, 28; Z12 21; Z13 20, 21; Z14 113; Z15 113; Z16 34; Z17 47; Z18 40; Z19 44, 49; Z20 49; Z21 94, 95; Z22 108; Z23 86, 87, 128, 168; Z24 137, 158; Z25 127, 168; Z26 131; Z27 133, 139; Z28 88, 145; Z29 145, 167; Z30 123; Z31 12, 22, 146, 164, 165; Z32 55; Z33 124; Z34 163, 169; Z35 74; Z36 85; Z37 165, 212 to 217 |
| Rulings MR1 to MR20 | MR1 177, 162; MR2 172; MR3 170; MR4 173, 174, 175; MR5 72, 176; MR6 156, 172; MR7 173, 174, 175; MR8 131; MR9 123, 129, 131; MR10 45; MR11 123; MR12 178, 179; MR13 180; MR14 181; MR15 182; MR16 183; MR17 184; MR18 75, 185, 186; MR19 181; MR20 75, 185; MR33 206 |
| Rulings MR23, MR25, MR26, MR28 to MR30, MR35 to MR37 | MR23 62, 172; MR25 114, 85, 170; MR26 123; MR28 65, 68; MR29 187, 150; MR30 118, 119, 187; MR35 194 to 201; MR36 62, 64, 66, 172; MR37 118, 119, 187 |

Not covered here, by design: the checks themselves, the resolver and its staleness (M2); the root slot, the memory tools and task records (M3); the protocol, start-up wiring, `gc` scheduling, `protected` setting and the acknowledge card's diff (M4, M5); purge and whole-commit restore, which V2.4 doesn't have (Q22 (a), Q23 (a), Paril 19 Dec).

## Automation

PR1, 22 Dec, on the runner as built. Two targets in `crates/store/tests`: `m1_git`, with one file per group, and `m1_spy`, the spy git (SG), which `m1_git` finds by name, so build it first when running one target alone. HG is in `m1_git/h.rs`. The Checkout-mode plants come from the i187 fixture builder. The labs are in an `m1` folder below the shared lab root (P1.0 C24.11): `svapna-lab` in cargo's target, or the system temp folder when the target is inside a git work tree, as on CI. `m1` is an empty repo of its own, so git finds no real repo above it.

The runner has no lock, state or clock to wait on, so PR1's cases call it directly: a check's result stands for the `unavailable` state it will give, and `NeedsExclusive` stands for the change from the shared to the exclusive lock.

| Cases | File | In PR1 | Left for |
| --- | --- | --- | --- |
| 01, 02 | `plants.rs` | the memory-repo plants PR1 uses, each shown to work with no guard; the source scan. The Checkout-mode plants' control is T-I187-03 and 04 | PR2: `OC-HOSTILE`. The socket guard: PR1 opens none, and the scan covers it |
| 03, 04, 05 | `clone.rs` | all. GOLD is written from the merge base's source and P2.2; the P2.2 target covers the agent's `CancelToken` and call sites | "PR1 changes no file" is a review item [R]: only the source pins that named the old file changed |
| 06, 07, 14, 28 | `limits.rs`, `clone.rs` | all | PR3: 28's denied temporary folder (PR1: a missing `memory-tmp`) |
| 08, 27 | `binary.rs` | all | PR3: the `gitMissing` and `gitTooOld` states |
| 09 to 13 | `memory.rs` | the six calls of W4, `rev-list` and `gc`, sent through the runner; one golden commit id | PR3: the same through `write` and first start; PR2: E2's retry in 12 |
| 15 to 19 | `guards.rs` | every row, through `begin`, `check_memory`, a call and a session | PR3 and PR4: through write, acknowledge, revert, `gc`, `recheck` and `open`; the lock's order in 15 |
| 20 to 22, 164, 165 | `config.rs` | all, 22 (c) and MR22 included | PR3: the lock and `recheck()` parts |
| 23, 166 | `session.rs` | the form, ids only, the limit, a death mid-object, no total cap | PR2: E3's restart, count and re-hash |
| 24 to 26 | `checkout.rs` | all | none |
| 188 to 190, 192, 193 | `local.rs`, `drives.rs` | all; what a drive letter stands for is in `crates/winsys/tests/m1_drive.rs` | none |
| 191, 188's names | `local_text.rs` | all | none |

PR2, 22 Dec, on the reads as built. Two targets in `crates/memory/tests`: `m1`, with one file per group, and `m1_read_spy`, the spy git (SG), which `m1` finds by name, so build it first when running one target alone. HG, the lab and the reader's helpers are in `m1/h.rs`; the format fixtures are in `m1/nodes.rs`, with the GOLD files in `m1/gold`, written by hand from the spec. The labs are in cargo's target, under `svapna-lab/m1-read`, which is an empty repo of its own, so git finds no real repo above it.

What stands in for the parts PR2 doesn't have:

- **State.** The test sets the state itself (`StateCell::set`), so "held on detection" and the listener wait for PR3 and PR4. A write, K or `gc` in progress is the test holding `RepoLock::exclusive`.
- **`check_live()`** is `read_live()`.
- **Clock.** Deadlines, G7's 10 seconds and E8's 50 ms are real time; those cases assert lower bounds and results, and one attempt of several is enough where a slow machine could miss its moment. Only E3's death window runs on the paused clock.
- **MR23 and MR28** came with PR4's code, which changed `t172_something_broken_below_such_a_commit` and the end of `t65_a_session_that_dies_inside_an_object`.
- **Allocations.** The workspace allows no `unsafe`, so there is no counting allocator. The cases assert instead that no content request is sent for an object over its cap.

| Cases | File | In PR2 | Waits for |
| --- | --- | --- | --- |
| 29, 32 | `layout.rs` | the paths; the refs' names and the zero id | PR3: 32's refs after every case, and the names passed to git |
| 30, 31 | `layout.rs` | every row as an entry of a commit; the grammar on random paths | PR3: the rows as writes. PR4: acknowledge |
| 33 | `layout.rs` | L4's bytes after a rewrite by `read_blob`, `read_live` and `history` | PR3: first start |
| 34 | none | none | PR3: first start |
| 35 | `layout.rs` | every read: the home and a folder beside it unchanged, and only `cat-file` and `rev-list` started | PR3 and PR4: the operations it names |
| 36, 37, 46, 48, 53 | `format.rs` | all of 36, 37 and 46; 48 with the draws scripted in `NodeId::draw`, and `new_id` 10,000 times; 53's parse | PR3: 53's writes |
| 38 to 45, 47, 49 to 52, 54 | `format.rs`, `format_refused.rs`, `statics.rs` | all; a refused node is refused when written to bytes too | PR3: 38's and 52's refusal before a git process |
| 55, 57 | `tombstones.rs` | all, 57 on a fixture commit | PR3: 57 after 56's delete |
| 56 | none | none | PR3: writes |
| 58, 59, 67, 69, 70 | `reads.rs` | the reads | PR3: 58 with a first start and writes. PR4: 58 with an acknowledge |
| 60, 63 | none | none | PR3: K and the pending probe |
| 61, 62, 64 to 66, 68 | `faults.rs` | the reads; in 68 both processes count toward the three deaths | PR3: 65's pending row, 61 through the start check. PR4: 62's and 66's acknowledge and revert, 68's stop before `gc` |
| 71 to 73, 176 | `caps.rs` | the reads; 176 as a trusted commit over the budget read whole | PR3: 176 (a) and (b). PR4: acknowledge and revert, 176 (c) |
| 74 to 76, 185, 186 | `history.rs` | all, on ranges and svapna's messages made by HG | PR3: the same commits made by `write`. PR4: the same acknowledged by svapna |
| 77 to 81, 83 | `live.rs` | all as `read_live()` | PR3: 80's write row. PR4: the `held` state, 80's other operations |
| 82, 173 to 175 | `deadlines.rs` | behind the exclusive lock, behind a held answer, and unavailable | PR3: 82 with a write, 173 inside K8. PR4: 173 and 175 with `gc` |
| 154 | none | none | PR3: `open` |
| 155, 182 | `statics.rs` | `svapna-store` and never `svapna-agent`, no crate of its own; the reader's public methods | PR3: `svapna-policy`, 182 beside `MemoryRepo`. PR4: `check_live()` and 182 after its operations |
| 156 | `layout.rs` | all types; each error PR2 can give comes from a case above | PR3 and PR4: the other errors |
| 157 | `faults.rs`, `layout.rs` | one line for a change to `unavailable` and one for a config rewrite, with no node text | PR3 and PR4: the other lines |
| 160 | `faults.rs` | 48 random changes to the repo, then every read | PR3: the state file, `open` and a write. PR4: acknowledge and revert |
| 172 | `faults.rs` | all, with an id no object has in place of `<old>`; `last`'s own commit is in 83 | PR3: `<old>` after a fresh start, and the write |

PR3, 22 Dec, on writes, start-up and repair as built. Two new targets in `crates/memory/tests`: `m1_write`, with one file per group, and `m1_cut`, the stand-in (MSI) that a test stops at a step and ends. `m1_write` shares HG, the lab and the spy git with `m1` (`m1/h.rs`), and finds `m1_read_spy` and `m1_cut` by name, so build both first when running it alone. `m1_write/own.rs` opens a real `MemoryRepo` on a lab. The policy rows are in `crates/policy/tests/a1/m1.rs`.

How the seams the cases name are stood in for:

- **SEAM-GATE** is `Seams::after_step`, called after each of the 11 steps of a write or a first start, or the check hook, which runs inside W4 step 7 and K8. The spy's `wait` rule holds one git call open.
- **SEAM-FS** denials are a file the test holds open. There is no seam between a file's temporary write and its rename.
- **SEAM-GUARDLOG and SEAM-TIMEOUTS.** The order comes from the spy's log, which can note which files were there when a call began (`look`). `Seams::write_timeout` scales a write's timeout to 5 seconds.
- **Log lines** are captured on the calling thread, so K's come from `recheck()`; `open` runs K on its own thread.

| Cases | File | In PR3 | Waits for PR4 |
| --- | --- | --- | --- |
| 84 to 90, 183, 184 | `states.rs`, `start.rs` | all but the parts named here; 85's `"v":2` row is PR4's (MR25) | 84's, 88's and 89's acknowledge, 86's and 88's revert, 88's and 184's `gc` |
| 91 to 94, 99 to 101, 105, 107 to 111 | `writes.rs` | all; 110's ids are also counted by the test itself | 110's outside commit and acknowledge |
| 94 to 98, 100 (b) and (d), 102 to 104, 106, 119, 167 | `refused.rs` | all | 119's and 167's `gc` |
| 112 to 116, 118, 120, 123 to 125, 176 | `start.rs`, `big.rs` | all; 118 shows each lock blocking git first, but for `gc.pid` | 118's `gc`; 176 (c); 120's and 123's entries L2 doesn't allow (MR26) |
| 117, 121, 122 | `cuts.rs` | all, one process per step | none |
| 141 to 143, 181 | `messages.rs` | all | 141's `acknowledge` |
| 151 to 153 | `a1/m1.rs` | all in every mode; no engine source and no golden file differs from the base (checked once with `git diff`) | none |
| 82 | `states.rs` | with a write, and MR27 | none |
| 08, 27 | `start.rs`, `guarded.rs` | `gitMissing`, `gitTooOld`, and the versions that start | none |
| 09 to 13 | `guarded.rs`, `writes.rs` | GM over every call of a write and a first start; the user's config and three time zones; a hook that appears during a write. 12 stays at the runner and in `m1/faults.rs` | none |
| 14, 28 | `refused.rs` | a write's timeout before the ref; a denied folder | 14's `gc` |
| 15 to 22, 164, 165 | `guarded.rs` | each plant against a write, `recheck()`, `open` and `history`; the config changed, linked or held during a write; `recheck()` after each kind | acknowledge, revert and `gc` |
| 30 to 35, 38, 52, 53, 56, 57 | `messages.rs`, `refused.rs`, `start.rs`, `guarded.rs` | as writes, and 33 and 34 at a first start | 30's, 35's acknowledge and revert |
| 58, 60, 61, 63, 65 | `start.rs`, `guarded.rs` | the first start's sessions, stale locks before the first session, the start check, the pending probe | 58 with an acknowledge |
| 80 | `guarded.rs` | the write row | 80's other operations |
| 154, 160 | `guarded.rs` | every plant and 24 random changes to the home through `open`, reads, a write and `recheck()` | acknowledge and revert |
| 156 | `refused.rs` | the errors a write gives | the errors of PR4's calls |
| 157, 172, 185 | `messages.rs` | one line each for a write, a refusal, a state change, a config rewrite, a lock cleanup and a repair; 172's write; 185's own commits made by `write` | the other lines; 172 after a fresh start |
| 158, 159 | `own.rs` (`assert_guarded`) | after the cases that run a spy: `live` moves only by a compare-and-swap, with no checkout call | acknowledge, revert |
| 173, 175 | `start.rs`, `states.rs` | inside K8 and behind a write | with `gc` |
| 182 | `statics.rs`, `states.rs` | the list with `check_live()`; a reader made during K, while `held` and `unavailable`, and after `recheck()` | after PR4's operations |

Not automated in PR3, with the reason:

- **34, a template folder changed before its check.** There is no seam between making the folder and checking it. PR1 covers the three rows at the runner.
- **84, a cut between the state file's temporary write and its rename.** No seam; 103 covers a refused rename, and P1.2's own tests the file function.
- **100 (c), a folder name chosen by the test.** The name's random source has no seam.
- **125's bound.** The case asks for none; the test prints three times.
- **155's `svapna-policy`.** `svapna-memory` doesn't use the crate; the spec's Interfaces line names it. An open question.
- **183, `gitMissing` held at K1.** Nothing can be held there, so the row checks the one call and its status.

PR4, 22 Dec, on acknowledge, revert, fresh start and `gc` as built. One target in `crates/memory/tests`, `m1_outside`, with one file per group; it opens a real `MemoryRepo` with PR3's helpers (`m1_write/own.rs`) and its own (`tools.rs`). SG is `m1_read_spy`, which can now also append to a file just before git runs, and MSI is `m1_cut`, which can now also acknowledge, revert, start fresh and run `gc`; build both first when running the target alone.

What stands in for the parts there is no seam for:

- **SEAM-GUARDLOG and SEAM-FS.** The order of steps is read from the step hook, from SG's log, and from snapshots of the home; a denied move is a file held open without delete sharing, and a denied folder is an access rule on the lab's home.
- **Clock.** As in PR2: only dates and the death window use the paused clock.

| Cases | File | In PR4 |
| --- | --- | --- |
| 126 to 130, 132, 134, 168, 180 | `accept.rs` | all; 110's golden id, 141's message, 84's bytes with `last` null, 89 and 103 for an acknowledge, 100 for `commit-tree`, 75 and 185 as svapna acknowledges them |
| 131, 178, 179 | `check.rs` | all; the acknowledge and revert parts of 30, 31, 62, 66, 71 to 73, and 176 (c) |
| 135 to 137, 134 for a revert | `revert.rs` | all |
| 139 | `refs.rs` | all |
| 133, 138, 149, 170, 187 (b) and (c) | `cuts.rs` | all |
| 161 to 163, 169, 171, 172, 177 | `fresh.rs` | all; 114 (i). 161's race (b) is judged after the `recheck()`, since the call takes no earlier status |
| 144 to 148, 150, 187 (a) | `gc.rs` | all; the `gc` parts of 14, 68, 119, 167, 173, 175 and 184 |
| 15 to 19, 35, 58, 80, 86 to 88, 118, 123 (g), 157, 160, 172, 182 | `earlier.rs` | their acknowledge, revert, `gc` and `recheck()` parts |
| 139, 140, 158, 161, 171 | `statics.rs` | the [S] parts |
| 65, 172 | `m1/faults.rs` | as MR28 and MR23 changed them |

Not automated: 161's [R] (M4), and 171's "no open or listing" of the set-aside folder, which has no seam; the snapshots, SG's log and the source scan stand for it.

H3, 22 Dec, on the repair as built. The cases are in a target of their own, `m1_repair`, which shares the helpers of `m1_outside`; SG and MSI are as in PR4, and MSI can now also stop the n-th time a step ends.

| Cases | File | Covered |
| --- | --- | --- |
| 187 (a) | `m1_outside/gc.rs` | all |
| 194 to 197, 205 | `damage.rs` | all |
| 198, 199 | `stops.rs` | all but a cancelled test |
| 200 | `drops.rs` | all |
| 201 | `cuts.rs` | all, one process per step |
| 202 to 204 | `beside.rs` | all |
| 139, 199, 200 | `m1_outside/statics.rs` | the [S] parts and the shipped limits |
| 07 | `m1_git/limits.rs` | the row on output that is thrown away |

`rejects.rs` holds RJ. `Seams::write_timeout` shortens the time of all tests and of all drops to 5 seconds; the 60 and 50 seconds are read from the source.

Not automated: a cancelled test (M1-A12), since `gc()` takes no cancel. T-M1-28 covers a cancelled call at the runner, and T-M1-199 every other call that gives no answer.

Issue 302, 24 Dec: 17 and 207 to 209 are in `m1_git/found.rs`, and 210 and 211 in `m1_write/found.rs`. 211 uses files with a second link for its odd and long names, since the path is made the same way for every word.

Issue 349, 29 Dec: 212 to 216 are in `m1_git/refusals.rs`, and the rows of 213 and 216 through `MemoryRepo` in `m1_write/found.rs`. Not automated: a loose object that is refused and then has a second link, since a rule can only refuse a look at an entry when its folder can't be listed either.

M4 PR2, 23 Dec: 206 is in `m1_write/states.rs`, with the view over a cap in `m1/caps.rs`, and 182's list names what MR33 added.

## Spec questions: rulings

Fable ruled on Q1 to Q36 (`E:\svapna-scratch\v2-plans\fable-m1-testq.md`); the planner applied them to the spec in 2dbb6fe as Z1 to Z36. Each Qn here is ruled by Zn. (These Qn are this document's questions. Q9, Q10 and Q11 in T-M1-50, T-M1-51 and T-M1-93 are the deep dive's, decided by Paril on 19 Dec.)

| Q | Ruling | Cases |
| --- | --- | --- |
| Q1 | Z1: a cut after acknowledge's ref move (X3.9) is finished by K7 to `ok`; a cut after X3.8 stays held, `pending` cleared. M1-A8 now agrees. | 133 |
| Q2 | Z2: a failed `last` write is finished by K7 after a restart; only an unreadable state file gives `held`. | 89 |
| Q3 | Z3: `missing` for `live`'s id is asked once more on a restarted session. Still missing or not a commit: `corruptObject` if the id is `last`, else `Foreign`. | 83, 78 |
| Q4 | Z4: a fourth sharing violation returns `io` with the state unchanged; a write, acknowledge, revert or `gc` refuses with `io`. | 80 |
| Q5 | Z5: a `packed-refs` over 1 MiB, or unparseable, gives `Foreign`. | 79 |
| Q6 | Z6: a retried read that dies again fails by its kind (a probe clears `pending`); both deaths count. | 65 |
| Q7 | Z7: E3's window is strictly under 60 s from the first death; exactly 60.000 s is outside. | 68 |
| Q8 | Z8: the content sizes of every object fetched (commits, trees, blobs); an object that would pass the budget is not fetched; listed but unread blobs don't count. | 72 |
| Q9 | Z9: the 16 MiB stdout cap is for one-shot calls; a session's stream has no total cap and its stderr keeps the last 64 KiB. | 07, 166 |
| Q10 | Z10: the version is checked once per binary path and each mode is gated by its own binary; Memory mode falls back to the located path if the inner binary is absent or its `--version` fails. | 08 |
| Q11 | Z11: `notAllowed`, before any process. | 24, 28 |
| Q12 | Z12: `guardFailed { check: 5 }`, nothing written. | 21 |
| Q13 | Z13: a lower or unreadable `repositoryformatversion` is rewritten; only a higher one is `newerFormat`. | 20, 21 |
| Q14 | Z14: svapna home may be a link; the AG7 parent check is withdrawn. | 113 |
| Q15 | Z15: leftover init folders are removed without following links. | 113 |
| Q16 | Z16: svapna makes the template folder, new, in `memory-tmp`; a failed check gives `guardFailed { check: "template" }`. | 34 |
| Q17 | Z17: M1 refuses a header `id` that differs from the file stem, for tombstones too: `notCanonical { path }`. | 47 |
| Q18 | Z18: `v` is found by a header scan, so any `v` above 1 is `newerFormat`; in a `v = 1` file `v` is the first line. | 40 |
| Q19 | Z19: impossible dates and times are refused, second 60 included; evidence `date` must be a real date. | 44, 49 |
| Q20 | Z20: a lowercase-UUID project id. | 49 |
| Q21 | Z21: `invalidChange` for both. | 94, 95 |
| Q22 | Z22: `hash-object` is skipped with no `Put`: five processes. | 108 |
| Q23 | Z23: `live` and `shown` are `LiveRef`s; they are equal when both are `At` the same commit, both `Absent`, or both `Foreign`. `held` and `staleAcknowledge` carry `live: LiveRef`. | 86, 87, 128, 168 |
| Q24 | Z24: `At(c)` passes `c`; `Absent` the zero id; `Foreign` with a well-formed id passes that id; otherwise the loose file is deleted as a file, `live` read again, and revert goes on from that (keeping an `At` commit first). Only `At` is kept. N3 names this one exception. | 137, 158 |
| Q25 | Z25: `unreadable { what: live }`. | 127, 168 |
| Q26 | Z26: part of `checkFailed { problems }`, each parse failure with its path, beside the hook's problems; `newerFormat` is returned alone. The hook runs once over the whole tree and sees the failed files with no record (MR8, MR9). | 131 |
| Q27 | Z27: names outside L3's `<n>` rule or at 2^31 and above are ignored and never deleted; both namespaces reuse a ref already at the commit, so re-acknowledging after a cut at X3.6 reuses `kept/1`. | 133, 139 |
| Q28 | Z28: `notNow` at once, with no guard and no process; S5 says the same. | 88, 145 |
| Q29 | Z29: the flag is set when `pending` is written and cleared only by a successful clearing write; a stale `pending` is redone after a restart like a cut write. | 145, 167 |
| Q30 | Z30: `newerFormat` wins over every other failure. | 123 |
| Q31 | Z31: `config` is held open with read sharing only from the compare until the guarded process exits (a session: its first answer), and closed before svapna's own rewrite; M0-K follow-up 2 confirmed git works under it and nothing else can change the file. | 12, 22, 146, 164, 165 |
| Q32 | Z32: `Tombstone::for_node(node, deleted)` computes it; M1 verifies no digest; matching is M2's. | 55 |
| Q33 | Z33: `open` returns at once and runs K on a worker; every other call, `status()` included, waits. The threading is M1's. | 124 |
| Q34 | Z34 (now B5, M1-P4 (a)): move whichever of the three items exist, the repo first; a refused rename gives a typed error with nothing deleted; calling again moves the rest. | 163, 169 |
| Q35 | Z35: `history` takes a `MemoryPath`; anything else is `invalidPath` before any process. The literal run after `--` is tested at the runner. | 74 |
| Q36 | Z36: not usable. | 85 |

The question from this update, ruled in 409219f:

| Q | Ruling | Cases |
| --- | --- | --- |
| Q37 | Z37 (409219f): a sharing violation opening `config`'s handle is tried again up to 3 times, 50 ms apart, then gives `unavailable { guardFailed { check: 5 } }` with no process started. | 165 |

The question from the 1b1bb05 update, ruled in 88f939e:

| Q | Ruling | Cases |
| --- | --- | --- |
| Q38 | MR3: a cut before any move (B3 steps 1 to 3) brings back the state from before the call, and an empty `memory.broken-*` folder may remain; with the repo moved and the state file left, `repoMissing`, or `newerFormat` when the file's `v` is above 1; with both moved, a first start. The button is offered again whenever the result isn't `ok`. | 170 |

The question from the 88f939e update, ruled in 797edb4:

| Q | Ruling | Cases |
| --- | --- | --- |
| Q39 | MR7: a read or `check_live()` with no answer ready when its deadline passes, zero included, returns `notNow { reason: deadline }`, and the state doesn't change. | 173, 174, 175 |

The question from the 5429368 update, ruled in 4c66366:

| Q | Ruling | Cases |
| --- | --- | --- |
| Q40 | MR11: at the start check, a file that fails to parse is listed in `startCheckFailed` with its error, and the hook still runs once over the tree, with that file listed by path and no record, as at an acknowledge. | 123 |

The questions from the de65d96 update, ruled in 00f7e01:

| Q | Ruling | Cases |
| --- | --- | --- |
| Q41 | MR19: a `restore` that removes no tombstone puts exactly one file under `nodes/`, a `root.md` beside it not counting; anything else is `invalidChange`. The trailer stays as MR14 wrote it. | 181 |
| Q42 | MR20: an entry has an id and a `state`; its time and trailers are there when its commit could be read, so one whose commit is over E5's cap has neither. | 185, 75 |

The PR1 coder's questions, ruled on 22 Dec:

| Q | Ruling | Cases |
| --- | --- | --- |
| Clone caps | MR21: Clone mode has no output cap; G3's caps are for Memory and Checkout modes. | 07 |
| Missing config | MR22: a missing `config` is `guardFailed { check: 5 }` and is never written again. | 21 |

### The PR2 to PR4 coder's questions, ruled on 22 Dec

| Question | Ruling | Cases |
| --- | --- | --- |
| Broken below another commit | MR23: `unreadable`, the state stays, one diagnostics line. | 62, 172 |
| A newer state file | MR25: `newerFormat` with or without a repo, and never written over. | 85, 114, 170 |
| Odd entries at the start | MR26: each is an `invalidPath` problem in `startCheckFailed`. | 123 |
| Which deaths count | MR28: those on the trusted commit, on svapna's own read-backs and probes, or with no read in flight. | 65, 68 |
| A failed `gc` | MR29: memory stays `ok`, one line, no retry. | 150, 187 |
| `packed-refs.new` | MR30: K6 removes it too. | 118, 119, 187 |
| `gc.pid.lock` | MR37: K6 removes it too. | 118, 119, 187 |

### Questions from "What it found" (24 Dec)

Settled on 24 Dec: both readings stand, and G5 says Q43's.

| Q | Question | Ruling | Cases |
| --- | --- | --- | --- |
| Q43 | A folder above a fixed name is itself a link (`info` a junction to a folder that holds `attributes`). The fixed names are looked at first, so `info/attributes` could be named `extra`. | The link is named: `info`, `link`. Nothing is looked at through a link, and a reparse point is always `link`. | 208 |
| Q44 | Is another `found` with the same check a change of state for the listener? | Yes: the reason differs, so it fires once. | 210 |
