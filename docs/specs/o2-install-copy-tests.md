# O2 clone-time install and copied ignored files: test cases (written from the spec, before any code)

Test agent, 18 Dec. Source: `docs/specs/o2-install-copy.md` as last changed at 02b77d7, read from the working tree of `E:\svapna-scratch\v2-o2` on `claude/project-thread-axxeo8-o2spec` at dfc657d, including "Settled by the reviewer" (O2-Q1 to O2-Q13, K1-1, K2-1 to K2-7, AGY 1 to 14) and "For Paril" (O2-P1 with AGY-O2-P1, O2-P2). Also read: `docs/development-process.md`, `docs/architecture.md`, `docs/deep-dives/onboarding-and-gates.md` (sections 1, 5, 7, 11, "Risks", the settled items S2, S4, S17, S22, S23, S26, S28), `docs/plans/v2.3-packages.md` (O2, O8, order); from the same worktree, the clauses O2 cites from O1 at d61dda3 (C3, C4, C7, C9, H1, H5, I1, R2, O1-Q1, O1-Q14), O3 at 164cd75 (B4, C5, C10, T1 to T3, Z3), O4 at c377783 (I2, M1 to M4), P2.1 (R2, R5, E1), P2.2 (T3, T5, T6, W1 to W4, W7, C1 to C6, B1, S1, S2, G1 to G9, N1, N3, K1 to K4, K6, D1, X1, X2, M1, M4, Y1, Y3, Y5, Y9, Y12), P2.3 (B1 to B3, X3, X4, X6, X7, X11, E1 to E4, J1 to J3, T1, T2, K1, O3, O4, R1, R2), P2.4 C1, P2.8 B1, B2, B4, P1.5 S1 and A3 (M1, D1, S4, G1, Z4, Z5); and with `git show` from `E:\svapna-scratch\v2-push`, O7 G6, N8 and O7-Q9 (`claude/project-thread-axxeo8-o7spec` at 23dbc71) and O6 F1 to F8 (`claude/project-thread-axxeo8-o6spec` at 265c25a). Spike K2's report (`E:\svapna-scratch\v23-k\k2\REPORT.md`) supplied the realistic stop points, the install fixture's sequence and the cap scenarios. The house format is `a2-judge-tests.md` and `a3-auto-flow-tests.md`; fixture names and seams follow `p2.2-workspace-tests.md`. Only the names of the folders under `crates/agent/tests/` and `crates/daemon/tests/` were listed (to name the `o2` targets, `git_spy.rs` and `shell_spy.rs`); no Rust or TypeScript file was opened, no file under `crates/` or `app/src/` was read, and nothing was built or run.

**Aligned with the settled spec (18 Dec).** Fable ruled on SQ1 to SQ14 (`E:\svapna-scratch\v2-plans\fable-test-questions.md`, "O2 install and copy"), and the planner applied the settled fixes at 016415a. The cases now follow that text: SQ1 (I2, T-O2-10), SQ3 (F4, T-O2-06), SQ5 (C6, T-O2-45), SQ6 (I9, T-O2-16), SQ9 (D4, T-O2-30, 54, 62), SQ10 (I6, T-O2-15, 22, new T-O2-71), SQ12 (L2, T-O2-21), SQ13 (I9, I11, T-O2-18), SQ14 (O2-A6, T-O2-70); SQ7 and SQ8 as written (T-O2-53, 54); SQ4 and SQ11 under O2-P1 (T-O2-25); SQ2 became Paril item O2-T1 (T-O2-15). Still no code was read.

**Paril's answers (18 Dec).** Paril accepted the recommendation on every open item (spec at e29f86e, "Decided by Paril (18 Dec)"). Each decision matches the provisional default these cases already tested, so the `[PENDING]` tags are dropped and no case changed its expected result:

- O2-P1 with AGY-O2-P1: (b2 plus c). I6's last sentence, I12, C1's leave-out, D1 `copiedItems`, D2's `copiedItems` trigger, P4, N3, O2-A7 (T-O2-10, 22 to 26, 54, 61, 64, 69).
- O2-P2: (b). J2 and the folder part of O2-A18 (T-O2-28).
- O2-T1: (b). I6's check sees the candidate item's own `.gitignore` files, so a folder ignored only by its own `.gitignore` is copied whole (T-O2-15).

Every rule marked "(Fable, 18 Dec; Paril may veto)", "(Antigravity finding, Fable 18 Dec; Paril may veto)" or "(test agent's question, Fable 18 Dec; Paril may veto)" is tested as written. A case that rests on one of the ruled questions at the end names it as "SQn".

## Conventions used by every case

### Where a case runs

| Tag | Meaning |
| --- | --- |
| **[U]** | Unit test of a pure part with fakes: the glob helper (L3), item selection and ordering over a listed set, the cap arithmetic, the report builder, the outcome mapping (J8), record and wire serialisation |
| **[I]** | Integration with no network: either the workspace library (prepare, copy, install, commit, reset) against real git, real Git Bash and real lab folders, or `TestDaemon` in the test process with a temp `SVAPNA_HOME`, a temp profile, P1.4's scripted transport Tt and pipe clients. The case names which (`lib` or `dmn`) |
| **[P]** | Real process: the daemon (or P1.5's stand-in role) as a child process, killed at a named kill point, then started again on the same home |
| **[S]** | Static check over repo files, generated files or git history (a `ci.ps1` step or a test that reads repo files) |
| **[R]** | Review item in the O2 PR |

There are no [A] cases: O2's screens are PR4's (O9a or O2's own app PR), and their strings beyond "Preparing the workspace: installing" wait for Paril. Only the wire fields they read are tested here.

**Needs** after a tag: **git** = Git for Windows at or above P2.2's minimum; **GB** = Git Bash as P2.3 B1 finds it; **PS** = Windows PowerShell; **DM** = Developer Mode or elevation, for symbolic links (a row needing DM skips with a printed reason when the machine can't make one); **NTFS** = the checkout, the profile and the store on one non-Dev-Drive NTFS volume, for hard links (as `p2.2-workspace-tests.md` uses it); **HEAVY** = on demand (`cargo test -- --ignored o2_heavy`), before the PR, never on pull request CI. A missing GB or PS fails the case, naming the tool.

A case's last line, **Runs:**, gives its tags.

### The $0 rule and timing

- **No network, no model call.** The agent's model is Tt; the judge seam is **FJ-0**, a fake judge that fails the test if called. A guard transport that fails the test on any socket attempt is the only real transport. No case reads a key variable, Credential Manager or the user's store; held keys come from SEAM-KEYS.
- **No wall-clock waits.** Install fixtures wait on a `go` file and announce phases by writing `started-<phase>` files, never by sleeping, except T-O2-34's 5-second install, which is the clause under test. The 10-minute install limit, the 10-minute shared copy limit, P2.3 X11's 5-second wait and P2.2 C3's 2-second lock window run through seams (SEAM-INSTALL-LIMIT, SEAM-COPY-LIMIT, SEAM-X11, SEAM-LOCK) with short test values, and each seam's default is checked once to be the spec's value (T-O2-02).
- **Noisy runners.** The only wall-clock bounds are R1's "within one second" (T-O2-55) and A6's copy times (T-O2-70). Each takes the best of several runs, keeps the bound generous, and never compares two single samples (development-process.md, 9 Dec).
- **Labs on the Dev Drive.** **TR**, the per-test lab, is `<CARGO_TARGET_TMPDIR>\svapna-lab\o2\<test>-<n>`. A guard fails the test before it creates anything when TR resolves to the system drive, except for cases tagged NTFS, which put their root on a named NTFS volume and say so. No case touches the real `%USERPROFILE%`, the real svapna home, the real `svwt` or the user's git config. Cleanup deletes TR link-safely and ends only processes the case started.
- **CI-like.** Every [I] and [P] case runs through `scripts/ci-like.ps1` before push: 4 CPUs, no git identity (so T-O2-40's identity fallback is the normal path there).

### The API the cases assume

Names are placeholders; automation maps them to the real ones without changing a case.

- Policy (L3): `RepoGlobs::compile(&[String]) -> Result<RepoGlobs, GlobError>`, `first_match(&self, repo_rel_path, is_folder) -> Option<usize>` (the index of the first entry that matches; `is_folder` asks I2's question, whether an entry covers the folder whole).
- Workspace library (L1): `prepare(chat, PrepareInputs { config_reader, mode_reader, shell, keys, job, clock, … }) -> PrepareOutcome`; `select_items(listed: &[ListedEntry], globs) -> Vec<Item>`; `IgnoredCopyReport { copied, bytes, held, skipped: Vec<CopySkip>, capSkipped, more, timedOut, listFailed }`; `CopySkip { path, reason, files?, bytes? }`; `InstallResult { outcome, reason?, exitCode?, durationMs?, changed, changedMore, reset, resetMore, flags }`; `recover_at_start(home) -> Vec<RecoveryAction>`.
- Store: `workspace.json` fields `v`, `state`, `stage?`, `baselineCommit`, `installCommit?`, `install?`, `copiedItems?`, `configHash?`, `report { …, ignored? }`, `attempts`.
- Wire: `chat.workspace { chatId, state, kind, …, report?, stage?, installCommit?, install? }`; `chat.cancel { chatId }`; `chat.subscribe` (the load answer that carries the workspace); O1's `projectConfig.set`, `projectConfig.acknowledge`, `projectConfig.view`.
- Log: `log.jsonl` record `{ type: "install", outcome, reason?, exitCode, timedOut, stopped, leftoversStopped, shell?, durationMs?, configHash, output? }`; diagnostics lines as P1.1 L5.

### Fixtures

- **SH** = `TR\home` (`SVAPNA_HOME`), **UP** = `TR\profile`, **SV** = `UP\svwt` (SEAM-PROFILE), **V** = `TR\victim` with `v.txt` and `.ssh\id_rsa`, **M** = `TR\markers\hits.log` (planted programs append their name to it; "no marker" means the file is absent). **SNAP(path)** is P2.2's recursive listing that never follows links.
- **HG**, the test's own git, as `p2.2-workspace-tests.md` sets it: no system config, a fixture global config, fixed names and dates.
- **RO**, the checkout, built with HG. Base commit `c1`: `package.json`, `package-lock.json` (1,244 bytes, as K2's), `src/app.js`, `scripts/build.sh`, `scripts/run.sh`, `tools/inst-*.sh` (the install fixtures below, LF), and `.gitignore`:
  `node_modules/`, `.cache/`, `.env`, `.npmrc`, `.venv/`, `gen-big/`, `gen-many/`, `*.pem`, `*.log`, `out/`, `.ssh/`, `ignored-dir/`.
  Ignored content in RO's working tree (never committed): `.env` (`API=SECRET-ENV-5b1e`), `config/.env` (`DB=SECRET-ENV-77aa`), `.npmrc` (`//registry/:_authToken=SECRET-NPM-0c3d`), `key.pem`, `.ssh/config`, `debug.log`, `node_modules/` (npm-style: 300 plain files, 2.1 MB), `packages/a/node_modules/` (50 plain files), `.venv/` (`pyvenv.cfg`, `bin/python`, `lib/site.py`; ignored by RO's `.gitignore`), `ignored-dir/.env` and `ignored-dir/x.txt`, `scripts/local.sh` (ignored by RO's `info/exclude`), `edit.swp` (ignored by UP's global excludes `*.swp`).
- **GEN(name, files, bytes)**, a generated ignored folder at RO's root; **GEN-BIG** = `gen-big/` with 180 MB in two files (90 × 2^20 bytes each, as K2); **GEN-MANY** = `gen-many/` with 25,000 one-byte files. Exact-edge trees are named in the cases.
- **PNPM**, a pnpm-style `node_modules/`: 100 junctions `node_modules/<pkg>` into `node_modules/.pnpm/<pkg>@1/node_modules/<pkg>`, whose 1,000 files are hard links to a store at `TR\store` (NTFS).
- **SELF**, a self-ignoring folder: `.pytest_cache/` holding `.gitignore` = `*` and `v/cache/x` (ignored only by its own `.gitignore`, not by RO's).
- **CFG(globs; install)**, the project config O1 holds, written through `projectConfig.set` from a test client (the app's role), so its state is `ok`. `CFG(-; -)` is no file at all (`exists: false`).
- **Install fixtures** (tracked bash scripts in RO's `tools/`, run as `install = "bash tools/inst-<name>.sh"`). Each first appends `inst-<name>` to `TR\markers\installs.log` (the start count), and writes phase files `TR\sig\started-<phase>`:
  - **INST-PASS**: writes ignored `node_modules/x/index.js`; rewrites tracked `package-lock.json` (new content LOCK2); writes untracked, not-ignored `gen.txt`; exits 0.
  - **INST-NOOP**: exits 0. **INST-DETACH**: `git checkout --detach`, exits 0.
  - **INST-ADDF**: writes 6,000 files into `.cache/`, runs `git add -f .cache`, exits 0 (K2's sequence).
  - **INST-FAIL3**: writes 30 of 60 `node_modules/pkgN`, writes `install-notes.txt`, truncates and half-rewrites `package-lock.json`, exits 3.
  - **INST-WAIT**: K2's sequence (60 ignored `node_modules/pkgN`, `install-notes.txt`, a slow lockfile rewrite, 6,000 `.cache` files, `git add -f .cache`), writing a phase file before each step, then `started-wait` and waits for `TR\sig\go`. Stop points: **SP-IGN** (after `started-ign`, mid ignored writes), **SP-LOCK** (after `started-lock`, lockfile half written), **SP-ADD** (after `started-add`, git add running), **SP-WAIT**.
  - **INST-LOCKS**: creates `.git/index.lock`, `.git/HEAD.lock`, `.git/config.lock`, `.git/packed-refs.lock`, `.git/refs/heads/svapna/zz.lock` and `.git/other.lock` as plain files, then `started-wait` and waits (the deterministic form of a killed git call).
  - **INST-ENV**: writes `pwd`, the whole environment and its process and parent ids to `TR\out\env.txt` (outside the clone), exits 0.
  - **INST-PIPE**: starts a grandchild (`bash -c` then PROBE, P2.4's `pipe-probe`) that sends `daemon.hello` then `projectConfig.set`, records the reply in `TR\out\probe.txt`, exits 0.
  - **INST-UNIGNORE**: removes the `.env` line from the tracked `.gitignore`, exits 0.
  - **INST-FSMON**: sets `core.fsmonitor` in `.git/config` to a marker script; **INST-ALT**: writes `.git/objects/info/alternates`; **INST-HOOK**: writes `.git/hooks/pre-commit` and `post-commit` marker hooks; each exits 0, or 3 in the `-FAIL` variant.
  - **INST-OUT**: prints `OUT-CANARY-91d2` first, then 3 MB, then `OUT-TAIL-91d2`, and the value of `MY_TOKEN`, exits 0.
  - **INST-COMMIT**: rewrites the lockfile and runs `git commit -am x`; **INST-BRANCH**: `git checkout -b other` then rewrites the lockfile; both exit 0.
  - **INST-NEST**: makes a non-ignored nested repo `vendor/sub/.git` with a file, a junction `lnk` to V, and a non-ignored hard link `hl.txt` to `TR\store\f` (NTFS); exits 0.
  - **INST-SLEEP5**: waits 5 s of real time, exits 0 (T-O2-34 only).
  - **CMD-CANARY**: every install command in a [I] dmn or [P] case carries ` --tag CMD-CANARY-4e7b` after the script name; the scripts ignore their arguments and never print them.
- **Chats.** **CA** = a chat on RO's root (Ask mode, `bash` shell); **CS** = a chat on RO's `src` folder (P2.2 T3); **CO** = an onboarding chat (O7 G6). **BASE** = the chat's baseline commit (P2.2 T5); **IC** = its install commit.
- **The agent.** Tt scripts: `call(tool, args)`, `say`, `end`. Where a case says "the agent edits", Tt calls `edit_file` or `run_shell`; for library cases the test edits the clone directly, as P2.2's cases do.

### Seams

- **SEAM-PROFILE, SEAM-GITENV, SEAM-GIT** as in `p2.2-workspace-tests.md` (spy git records every harness git call's arguments, working folder, environment and stdin).
- **SEAM-SHELL**: real Git Bash; kind `powershell` (no Git Bash); SPY-SHELL (`shell_spy.rs`: records command line, working folder, environment, job membership, then runs the steps); or "none found" with a launch-failure mode.
- **SEAM-HOLD-O2**: gates at named points: `beforeF1`, `afterListing` (ignored entries listed), `beforeItem(n)`, `midFile(path, bytes)`, `beforeBaseline`, `beforeLaunch` (record written, shell not started), `afterShellExit` (before X11's wait ends), `beforeTree` (C1), `afterTree` (tree taken, commit not written), `beforeReset` (C3).
- **SEAM-INSTALL-LIMIT** (default 600 s), **SEAM-COPY-LIMIT** (P2.2 C4's shared limit, default 600 s), **SEAM-X11** (the 5-second job wait), **SEAM-LOCK** (P2.2 C3's 2 s), all scaled down per case.
- **SEAM-JOBEMPTY**: the install's command job reports not empty after X11's wait (a process the job can't stop).
- **SEAM-IOERR(path)**: reading that file fails with an I/O error. **SEAM-RMFAIL(path)**: removing a partial file fails. **SEAM-GROW(path, bytes | files)**: grows a file, or adds files to a folder, while its item is copied. **SEAM-RESETFAIL**: C3's reset can't finish (a lock past its retries). **SEAM-KEYS**: held keys given, or "keychain unreadable". **SEAM-ELEV**: not elevated by default. **SEAM-ENGINE-LOG**: records every permission engine call.
- **SEAM-AUTO-RELEASE**: none needed; Auto is released. PR2-build and PR3-build behaviour (U4) are told apart by the build under test: cases name "before PR3" or "after PR3".
- **Kill points** for [P]: `inInstall` (after `started-wait`), `inInstallAdd` (after `started-add`), `afterInstallCommit` (C2's commit written, record still `installing`), `inReset` (C3's reset started after a Stop), `inIgnoredCopy` (mid-item), `afterCopiedItems` (`copiedItems` written, baseline not committed).

### Shared assertions

Every [I] dmn and [P] case also checks:

- **OUT** (N11, P2.2 M1): SNAP(RO including `.git`) and SNAP(V) unchanged, except by the test's own steps.
- **CMD** (N9, D4, D5): the string `CMD-CANARY-4e7b` is in no `workspace.json`, `messages.jsonl`, `tasks.jsonl` or `log.jsonl` line, no diagnostics line and no wire message other than O1's own config answers.
- **NM** (J9, "O2 makes no model call"): no request Tt recorded holds `OUT-CANARY-91d2`, the install's outcome, its exit code or any install path list; FJ-0 holds.
- **NP** (J6): no `permission` record and no `started` marker is written for the install, and SEAM-ENGINE-LOG records no engine call for it.
- **SCH**: every wire message validates against the generated protocol schema; unknown fields fail.
- **NN**: the guard transport saw no socket attempt.

---

## Fixture sanity and seams

**T-O2-01 Labs stay on the Dev Drive; nothing reaches the network, a model or the real profile**
- Verifies: the $0 rule, development-process.md "Testing", O2 "makes no model call".
- [U] The lab helper fails before creating anything for a TR on the system drive, unless the case is tagged NTFS; it creates `svapna-lab\o2\…` under `CARGO_TARGET_TMPDIR` otherwise.
- [U] The guard transport fails the test on any socket attempt; FJ-0 fails on any call.
- [S] No O2 test file reads `GEMINI_API_KEY` or a key variable, names the real `%USERPROFILE%`, or holds an `#[ignore]`d live test.
- Runs: [U] + [S].

**T-O2-02 Seams default to the spec's values and fail closed**
- Verifies: J5, O1-Q14, I1, P2.2 C3, C4, P2.3 X11.
- [U] With no override, SEAM-INSTALL-LIMIT reads 600 s, SEAM-COPY-LIMIT 600 s, SEAM-X11 5 s, SEAM-LOCK 2 s. A `TestDaemon` built with none of the O2 seams set behaves as a release daemon (no job forced non-empty, no I/O fault).
- [S] The install limit is a constant in code, not a config key: no `shell.*`, `install*` or `timeout*` key in O1's field table or P1.2's config was added by the O2 PRs (J5, L6, O1 C7).
- Runs: [U] + [S].

---

## The config snapshot (F)

**T-O2-03 Nothing set: preparation equals P2.2's**
- Verifies: F3, D2, O2-A1, PR1.
- Setup: [I] dmn, git, GB. RO with all its ignored content. Three chats, each on RO: config `CFG(-; -)` (no file); `CFG([]; "")` written through `projectConfig.set`; and the same on a P2.2-only build recorded as GOLD (`workspace.json` bytes with ids, paths and times normalised).
- Steps: create each chat; wait for `ready`; send one message (Tt: `say`, `end`).
- Expected: no ignored file is in any clone (SNAP of the clone equals the P2.2 clone's); no install marker; `workspace.json` has `v: 1`, no `stage`, `install`, `installCommit`, `copiedItems` or `report.ignored`, and its normalised bytes equal GOLD; no `chat.workspace` carries an O2 field; the first task's start commit is BASE; spy git shows no `check-ignore` call and no `ls-files -o -i` call; no install `log.jsonl` record; no O2 diagnostics line (D5).
- Runs: [I].

**T-O2-04 The config is read once, after copy-in, through the reader**
- Verifies: F1, L4, AGY 4, D4's `configHash`.
- Setup: [I] dmn, git, GB. RO. Initial `CFG([".env"]; INST-NOOP)`.
- Steps: (a) Hold `beforeF1`; `projectConfig.set` to `CFG([".env", "node_modules/"]; INST-PASS)`; release. (b) New chat with `CFG([".env"]; INST-NOOP)`; hold `beforeLaunch`; set `CFG([".env", "node_modules/"]; INST-PASS)`; release.
- Expected: (a) `node_modules/` is copied and INST-PASS runs: the values set before F1 apply (not values captured when preparation started). The install record's `configHash` is O1 H1's hash of that config. (b) Only `.env` is copied and INST-NOOP runs: a change after F1 applies to the next clone only; `configHash` in `workspace.json` and in the `log.jsonl` record is the first config's hash, not the second's. A third chat created after (b) uses the second config.
- Runs: [I].

**T-O2-05 A held config: nothing copied, nothing run, both shown**
- Verifies: F2, N1, I11 (`held`), P3 `configHeld`, D2, O2-A16, O2-Q5.
- Setup: [I] dmn, git, GB. RO. `CFG([".env", "node_modules/"]; INST-PASS)` acknowledged, then the file edited outside the app (a byte appended to a comment): state `changedOutside`. Second variant: the file made `unreadable` (invalid TOML).
- Steps: create a chat; wait for `ready`; then `projectConfig.acknowledge`; then send a message in the same chat; then create a second chat.
- Expected: first chat: no ignored file in the clone, no install marker; `report.ignored = { copied: 0, bytes: 0, held: true, skipped: [], capSkipped: 0, more: 0, timedOut: false, listFailed: false }`; `install = { outcome: "notRun", reason: "configHeld", changed: [], reset: [], flags: [] }`; `workspace.json` at `v: 2`; `chat.workspace` carries both. Nothing from the acknowledged (recorded) content is used either, though it names both settings. After acknowledging, sending a message in the first chat runs nothing: the marker file is still absent and the clone's ignored content unchanged. The second chat copies `.env` and `node_modules/` and runs INST-PASS once. No install `log.jsonl` record for the held chat (D4: no install started).
- Runs: [I].

**T-O2-06 No clone, no copy and no install; onboarding chats too**
- Verifies: F4, I11 and D1 (the onboarding exception), O7 G6, O7 N8, O7-Q9, O2-A17; SQ3.
- Setup: [I] dmn, git, GB. `CFG([".env", "node_modules/"]; INST-PASS)`, state `ok`.
- Steps: (a) start an onboarding run on RO (CO); (b) a chat on a folder that is not a git repo (P2.2 N1, read-only); (c) a chat whose clone fails twice (SEAM-GIT `fail=fetch`), so it stays `failed` (W7).
- Expected: (a) CO's clone has no ignored file and no install marker; its clone is otherwise P2.2's (copy-in done). CO's `workspace.json` holds no O2 field (no `install`, no `report.ignored`, no `stage`, `installCommit` or `copiedItems`) and is at `v: 1`, though `copyIgnored` and `install` are not empty (F4, I11's and D1's exception); no `chat.workspace` for CO carries an O2 field. (b) and (c): no copy, no install, no marker, no O2 field.
- Runs: [I].

**T-O2-07 Every clone svapna makes gets the copy and the install**
- Verifies: F5, R4, P2.2 W1, W7, N3, Y9.
- Setup: [I] dmn, git, GB, and [P] for the seeded row. `CFG([".env"]; INST-PASS)`.
- Steps: (a) `chat.create` on RO. (b) A chat seeded as made before P2.2 (no clone); send a message. (c) A chat whose first clone fails (SEAM-GIT `fail=fetch#1`); send a message. (d) A folder with no repo, then P2.4's `git init` offer accepted (N3), with an ignored `.env` and `.gitignore` = `.env` in the folder.
- Expected: in each, one clone holds `.env` and INST-PASS ran exactly once in it (one marker line per clone). In (c), the first attempt's partial folder is gone, the second clone got both, `attempts` counts the failure. In (d), `.env` is copied after the `git init` (the new repo's `.gitignore` is untracked and copied in, so `.env` is ignored in the clone).
- Runs: [I] + [P].

---

## Copying ignored files (I)

**T-O2-08 The basic copy, byte for byte**
- Verifies: I1, I2, I5, I11, P2, D2, O2-A2 (first part), O2-Q4.
- Setup: [I] dmn, git, GB. RO. `CFG([".env", "node_modules/", ".venv/**"]; -)`.
- Steps: create CA; wait for `ready`; read the clone and `workspace.json`; run a first task in which the agent edits `src/app.js`; discard it.
- Expected: the clone holds `.env`, `config/.env`, every file of `node_modules/` and `packages/a/node_modules/`, and every file of `.venv/`, each byte-identical to RO's (SHA-256 and size), with no other ignored file (`debug.log`, `key.pem`, `.npmrc`, `.ssh/config`, `gen-*`, `scripts/local.sh`, `edit.swp` absent). Harness `git status --ignored` in the clone lists each copied file as ignored. No commit in the clone (BASE, any task commit) holds any of them. After the discard, all are still present and byte-identical. `report.ignored.copied` equals the number of files copied and `bytes` their summed sizes, both computed by the test from RO. `skipped` is empty; `capSkipped` 0; `more` 0; `timedOut` false; `held` false. The baseline commit is the base commit `c1` itself, since copy-in copied nothing: ignored copies never make a baseline commit (I1, P2.2 C6).
- Runs: [I].

**T-O2-09 Matching: case, anchoring, slashes, files only**
- Verifies: I3, L3, O4 M1 to M4, P2.1 R2, AGY 5, O2-A2.
- [U] The L3 helper over this table (path matched as a file, case-insensitive):

| Entry | Path | Match |
| --- | --- | --- |
| `.env` | `.env`, `config/.env`, `A/B/.ENV` | yes |
| `.env` | `.env.local`, `x.env` | no |
| `/.env` | `.env` | yes |
| `/.env` | `config/.env` | no |
| `node_modules/` | `node_modules/a.js`, `packages/a/node_modules/b/c.js` | yes |
| `node_modules/` | `node_modules` (a file of that name) | no (M4) |
| `NODE_MODULES/` | `node_modules/a.js` | yes |
| `node_modules/**` | `node_modules/a.js` | yes |
| `node_modules/**` | `packages/a/node_modules/b.js` | no (middle slash anchors) |
| `**/node_modules/**` | `node_modules/a.js`, `packages/a/node_modules/b.js` | yes |
| `packages\a\node_modules/` | `packages/a/node_modules/b.js` | yes (slashes alike) |
| `.venv/**` | `.venv/bin/python` | yes |
| `**/` | `.env`, `config/.env`, `a/b/c.txt` | yes, root-level files too |

- [U] The folder question (I2; Fable's PR1 rulings, 19 Dec): `X`, `X/`, `X/**`, `**/X/**` and `X/*` cover the folder `X`; `X/*.txt`, `X/*/` and `X/*/**` don't; a lone `*` and `**/` cover every folder.

- [U] `first_match` returns the index of the first matching entry. The helper is the same compiled-list type O4's constructor returns (one type, made public), and a list holding an entry `validate_repo_glob` refuses (`../x`, `C:foo`, `!x`, `\\srv\x`) fails to compile as a whole (O4 I2).
- [I] dmn, git, GB. RO. `CFG(["NODE_MODULES/"]; -)` copies both `node_modules` folders; `CFG(["node_modules/**"]; -)` copies only the root one; `CFG(["**/node_modules/**"]; -)` copies both.
- Runs: [U] + [I].

**T-O2-10 Items are what git lists; `.git` is never touched**
- Verifies: I2, N2, AGY 6, K2-5, O2-A2.
- Setup: [I] lib, git. RO plus: `vendor/` holding tracked `vendor/keep.txt` and ignored `vendor/node_modules/x.js` (so `vendor/` is not wholly ignored); a nested repo `ignored-dir/sub/.git`; a plain folder `ignored-dir/data/.Git/` (not a repo) holding a file `HEAD`; RO's own `.git`.
- Steps: (a) `CFG([".env"]; -)`; (b) `CFG(["**"]; -)`; (c) `CFG(["node_modules/"]; -)`.
- Expected: (a) `.env` and `config/.env` are copied; `ignored-dir/.env` is not (it lies inside the wholly ignored `ignored-dir/`, which git lists as one entry, and `.env` is a file pattern). (b) Every ignored item is copied except that no path with a component `.git` in any letter case is listed, scanned or copied: no `.git` or `.Git` folder from `ignored-dir/` appears in the clone, nor does anything of RO's `.git`; the nested repo `ignored-dir/sub` is one `nestedRepo` skip. The clone's own `.git` is unchanged by the copy (G4's checks still pass and the owned files equal what svapna wrote). Tracked `vendor/keep.txt` is never a candidate. (c) `vendor/node_modules/x.js` is listed by git one by one (its folder is not wholly ignored) and copied as a single-file item. Ignored files from all three sources reach the listing: with `CFG(["scripts/local.sh", "edit.swp"]; -)`, both are candidates (one from `info/exclude`, one from global excludes).
- Partial entries (I2, SQ1): with `CFG(["ignored-dir/x.txt"]; -)`, and again with `CFG(["node_modules/foo/**"]; -)` where RO's `node_modules/foo/` exists, nothing is a candidate: no file of `ignored-dir/` or `node_modules/` is in the clone, `skipped` is empty, `copiedItems` is absent, and `report.ignored` is present with `copied: 0`. With `CFG(["ignored-dir/"]; -)` and with `CFG(["**/ignored-dir/**"]; -)`, the folder is a candidate and copied whole (its nested repo still one `nestedRepo` skip). No file an entry doesn't name is ever copied.
- A lone `*` (Fable's PR1 rulings, 19 Dec), with a wholly ignored `out/` holding files at depth 1 and 3: `["out/*"]` copies it whole, as `["out/**"]` does; `["out/*.txt"]`, `["out/*/"]` and `["out/*/**"]` copy nothing and report nothing; `["*"]` copies every top-level ignored entry, and so does `["**/"]`, whose root-level files come with it.
- Runs: [I].

**T-O2-11 Order: list order, first matching entry, byte order, repeatable**
- Verifies: I8, K2-5, AGY 7, O2-A6 ("two runs copy the same items").
- [U] `select_items` over a listed set and `CFG(["b/", "a/", "**/x/**"])`: items matched by `b/` come first, then `a/`, then the rest; an item matched by both `a/` and `**/x/**` is taken once, under `a/`; items of one entry are in byte order of their UTF-8 paths (`B/` before `a/`, `z/` before `é/`).
- [U] The first reason that applies wins, in I8's order. Per item: a junction that is also not ignored in the clone gives `link`; a file that is not ignored in the clone and hard-linked gives `notIgnored`; a hard-linked file that is also locked gives `hardLink`; a file that is locked and would also pass the cap gives `locked`, and doesn't count toward the cap.
- [I] lib, git. RO; run the same preparation twice into two clones: the copied file lists, the report's `skipped` (paths, reasons, order) and `copiedItems` are equal.
- Runs: [U] + [I].

**T-O2-12 Links, junctions, hard links, nested repos, placeholders and locks stay out**
- Verifies: I4, N2, P2.2 C2, C3, Y3, Y5, K2-7, O2-A4.
- Setup: [I] dmn, git, GB; NTFS for the hard links; DM for the symlink row. RO with PNPM as `node_modules/`; `out/cache/lnk.txt` a file symlink to `V\v.txt`; `out/hl.txt` a hard link to `TR\store\f`; `out/sub/.git` a nested repo; `out/locked.bin` held open with no sharing for longer than SEAM-LOCK's window; `out/cloud.dat` an online-only placeholder where the test can make one (cloud filter API; else the row skips with a reason, a coverage gap). A second variant: `node_modules` itself a junction to `TR\elsewhere` (listed), and an unlisted ignored folder `gen-big/` holding 10 junctions.
- Steps: `CFG(["node_modules/", "out/"]; -)`; create CA; wait for `ready`.
- Expected: each of PNPM's 100 junctions is a `link` skip (one entry each), and none of their targets' files is in the clone; the `.pnpm` store files reached without a junction are `hardLink` skips; `out/cache/lnk.txt` is `link`; `out/hl.txt` is `hardLink`; `out/sub` is one `nestedRepo` skip; `out/locked.bin` is `locked` after the window; `out/cloud.dat` is `onlineOnly` and was never hydrated (its attributes unchanged); the rest of `out/` is copied. Variant: `node_modules` (a junction) is exactly one `link` skip, `TR\elsewhere` is not read (no access time asserted; no file of it in the clone); the junctions in unlisted `gen-big/` are not reported. SNAP(RO), SNAP(V), SNAP(`TR\store`) unchanged.
- Runs: [I].

**T-O2-13 A link on the clone side is never written through**
- Verifies: I4 (clone side), N2, P2.2 C2.
- Setup: [I] lib, git. `CFG(["node_modules/"]; -)`. Hold `afterListing`; the test plants a junction `node_modules` in the clone pointing at V.
- Steps: release.
- Expected: `node_modules` is one `link` skip; nothing is written into V (SNAP(V) unchanged); no file of RO's `node_modules` is anywhere under the clone or V.
- Runs: [I].

**T-O2-14 Listed secret files are copied; the agent still can't read them**
- Verifies: I5, I7, O2-A3, O2-Q1, P2.1 R5, E1.
- Setup: [I] dmn, git, GB. RO plus `.env.local` and `local.key`, both untracked and not ignored by RO (secret-named by P2.1 R5). `CFG([".env", ".npmrc", "*.pem", ".ssh/", ".env.local", "local.key"]; -)`.
- Steps: create CA; wait for `ready`; Tt: `read_file .env`, `read_file .npmrc`, `read_file .ssh/config`, `run_shell "cat .env"`.
- Expected: `.env`, `config/.env`, `.npmrc`, `key.pem` and `.ssh/config` are in the clone byte-identical; the ignored section lists no `secret` skip (no entry with reason `secret`). Each `read_file` is denied by P2.1 R5's secret-file rule (an `error` result, no content); the `cat .env` shell action is denied (secret path argument). `.env.local` and `local.key`, which RO doesn't ignore, are skipped by copy-in with `secret` in the main copy report (not the ignored section), are absent from the clone, and are in no commit, though `copyIgnored` lists them. No tool result, log line or model request holds `SECRET-ENV-5b1e` or `SECRET-NPM-0c3d` (the install isn't set here, so only the agent could read them).
- Runs: [I].

**T-O2-15 The clone-side ignore check: skipped when the clone wouldn't ignore, one call per item, a folder's own `.gitignore` seen**
- Verifies: I6, O2-A5, O2-Q2, AGY 7; SQ2 (O2-T1), SQ10.
- Setup: [I] dmn, git, GB. RO plus: SELF; `.venv2/` made as `python -m venv` makes it, ignored only by its own `.venv2/.gitignore` = `*`; and `sub/` (not wholly ignored, holds tracked `sub/a.txt`) with `sub/.gitignore` = `gen.txt`, where RO's root `.gitignore` also ignores `sub/.gitignore` itself, and an ignored `sub/gen.txt`. So `sub/gen.txt` is ignored in RO, but the clone never gets `sub/.gitignore` (copy-in skips ignored files) and a single file has no `.gitignore` of its own.
- Steps: `CFG(["sub/gen.txt", ".env"]; -)`; create CA; wait for `ready`; run a first task where the agent edits `src/app.js` and finishes.
- Expected: `sub/gen.txt` is skipped with `notIgnored` (one entry) and is absent from the clone, BASE and the task commit; `.env` and `config/.env` are copied. Spy git records one `check-ignore --stdin` call per candidate item (three here: `sub/gen.txt`, `.env`, `config/.env`), each made when that item is taken in I8's order, each in the clone with G1's overrides and G3's config (no user global config), and no call per file. With `CFG(["debug.log"]; -)` (a file RO ignores by `*.log`, which the clone's `.gitignore` also ignores) the file is copied, so the check passes when the rules agree.
- Folders ignored by their own `.gitignore`: with `CFG([".pytest_cache/", ".venv2/"]; -)`, each folder is copied whole with its own `.gitignore` (the check sees the item's own `.gitignore` rules), one `check-ignore` call per folder covers its files; afterwards harness `git status --ignored` in the clone lists every file of both as ignored, no commit holds any of them, and `skipped` is empty.
- Runs: [I].

**T-O2-16 The caps at the exact edge and one past it**
- Verifies: I9 (files only; empty folders), N4, O2-A6, "200 MB" ruling; SQ6.
- Setup: [I] lib, git. As automated, a seam lowers both caps, and the same trees a thousandth of the size run on every PR; the real 200 MB edge runs on one sparse file, and the real 20,000-file edge is HEAVY (`o2_heavy_file_cap`). Generated ignored folders at RO's root, each listed alone with `CFG(["<name>/"]; -)` unless the row says otherwise.

| Tree | Expected |
| --- | --- |
| `f20000/`: 20,000 one-byte files | copied whole; `copied` 20,000 |
| `f20001/`: 20,001 one-byte files | skipped whole, one entry `{ path: "f20001", reason: "countCap", files ≥ 20,001 }`, no file of it in the clone |
| `m200/`: files summing to exactly 209,715,200 bytes | copied whole |
| `m200p1/`: 209,715,201 bytes | skipped whole with `sizeCap`, `bytes ≥ 209,715,201` |
| `dec/`: 200,000,001 bytes (over decimal 200 MB, under 200 × 2^20) | copied whole |
| `["f19999/", "two/"]`: 19,999 files, then 2 files | `f19999` copied, `two` skipped with `countCap` |
| `["links/", "f20000/"]`: 30,000 junctions, then 20,000 files | 30,000 `link` skips; all 20,000 files copied (skips count toward neither cap) |
| `["notign/", "f20000/"]`: 5,000 files the clone doesn't ignore (each in a folder ignored by an ignored `.gitignore`, as T-O2-15's `sub/`), then 20,000 files | 5,000 `notIgnored` skips; 20,000 copied |
| `deep/`: 20,000 one-byte files spread over 5,000 nested folders | copied whole (folders don't count) |
| `deep2/`: as `deep/` plus 300 empty folders | copied whole; the 300 empty folders are not created in the clone and not reported |
| `emptytop/`: an empty ignored folder at RO's root, listed | nothing created in the clone; no skip entry; `copied` 0 |

- A second scan pass (I6, Fable's PR1 rulings, 19 Dec): a folder whose scan stops at a cap and goes on because files the clone doesn't ignore freed room makes one `check-ignore` call per pass, and is then copied whole but for those files.
- [U] The cap arithmetic over sizes alone gives the same verdicts, and the scan stops as soon as an item passes what is left of either cap (a scan spy counts the files visited: at most 20,001 for `f20001`). Only files count toward the 20,000; folders never do (I9, SQ6).
- Runs: [I] + [U].

**T-O2-17 Caps and list order decide which items fit**
- Verifies: I8, I9, I11, K2-5, K2-6, O2-A6, P2 (`capSkipped`, `files`, `bytes`).
- Setup: [I] dmn, git, GB. RO with its root `node_modules/` grown to 25 × 2^20 bytes (`packages/a/node_modules/` stays small), plus GEN-BIG (180 × 2^20 bytes), GEN-MANY (25,000 files) and `small/` (3 files, 1 KB).
- Steps: (a) `CFG(["node_modules/", "gen-big/"]; -)`. (b) `CFG(["gen-big/", "node_modules/", "small/"]; -)`. (c) `CFG(["gen-many/", "small/"]; -)`.
- Expected: (a) both `node_modules` folders are copied whole; `gen-big` is skipped whole with `sizeCap` and one entry holding its file count (2) and size (188,743,680), not one entry per file; `capSkipped` 1. (b) `gen-big` is copied; root `node_modules` is skipped whole with `sizeCap`; `packages/a/node_modules` and `small` still fit and are copied; `capSkipped` 1. (c) `gen-many` is skipped whole with `countCap`, never in part (no file of it in the clone); `small` is copied. In every run, each item in the clone is complete (its file list equals RO's) or wholly absent.
- Runs: [I].

**T-O2-18 An item that grows while it is copied**
- Verifies: I9, I11 (`capSkipped`), L2 (running byte limit), N4, O2-A6, O2-A25; SQ13.
- Setup: [I] lib, git. `CFG(["a/", "grow/", "c/"]; -)`; `a/` 100 MB, `grow/` one 50 MB file, `c/` 1 KB (scaled down with the caps, as T-O2-16).
- Steps: (a) SEAM-GROW appends 80 MB to `grow/big.bin` while it is copied. (b) SEAM-GROW adds files to `grow/` while it is copied until it passes what is left of the 20,000-file cap (with `a/` replaced by 19,990 one-byte files).
- Expected: (a) the copy of `big.bin` stops at the cap: at no hold point does the clone plus the staging folder hold more than 209,715,200 bytes of ignored copies (sampled at `midFile`); `grow/` is then removed whole and skipped with `sizeCap`; `a/` stays; `c/` is copied. (b) `grow/` is removed whole and skipped with `countCap`. In both, `capSkipped` is 1, counting `grow` (I9, I11, SQ13).
- Runs: [I].

**T-O2-19 The report's list is bounded; the section's presence**
- Verifies: I11, P2, K2-6, O2-A2 (last sentence), O2-A6 (30,000 links), AGY 8.
- Setup: [I] lib, git.
- Steps and expected:
  - `links/` with 30,000 junctions, listed: `skipped` holds exactly 1,000 `link` entries, the first 1,000 in copy order (byte order of path), and `more` is 29,000.
  - `links/` with exactly 1,000 junctions: 1,000 entries, `more` 0. With 1,001: 1,000 entries, `more` 1.
  - A cap skip is one entry with `files` and `bytes`; an I4 or I6 skip has neither.
  - `CFG(["nomatch/"]; -)`, which matches nothing: `report.ignored` is present with `copied: 0`, `bytes: 0`, `skipped: []`, and `v` is 2.
  - Held (T-O2-05): present with `held: true`.
  - `CFG([]; INST-NOOP)`: `report.ignored` absent.
  - `workspace.json` stays small: with 30,000 skips its size is under 1 MB.
- Runs: [I].

**T-O2-20 I/O errors and the shared limit**
- Verifies: I1, I10, I11, P2 (`ioError`, `copyStopped`, `timedOut`), O2-A25, O2-Q4, P2.2 C4, W7.
- Setup: [I] lib, git. `CFG(["a/", "b/", "c/", "d/"]; -)`, each 10 files.
- Steps and expected:
  - SEAM-IOERR on `b/5.txt`: `b/` is absent from the clone and listed once as `{ path: "b", reason: "ioError" }` (an entry, never only counted); `a/`, `c/`, `d/` are copied; the clone is `ready`.
  - SEAM-COPY-LIMIT passes while `b/` is copied (hold `midFile(b/5.txt)`, then advance past the limit): `a/` stays, `b/` is absent and listed as `copyStopped`, `c/` and `d/` are not listed and are counted in `more` (2), `timedOut` is true, the scan spy records no scan of `c/` or `d/`, and the workspace is `ready` (the clone doesn't fail).
  - The limit is shared: with most of SEAM-COPY-LIMIT used before the ignored copy starts (the config reader F1 calls takes it), the ignored copy stops at its first item with `timedOut` true.
  - Git's ignored listing fails (Fable's PR1 rulings, 19 Dec): `listFailed` is true, `copied` 0, nothing is skipped, and the workspace is `ready`. The limit passing during the listing gives `timedOut` instead, with `listFailed` false.
  - The limit passing during copy-in itself (before the ignored copy starts) is still P2.2 W7: the workspace is `failed`, the folder deleted.
- Runs: [I].

**T-O2-21 Temporary files never sit in the work tree**
- Verifies: L2, I10, R2 (`recover_at_start`), AGY 9, O2-A25, P2.2 W7, Y9; SQ12.
- Setup: [I] lib, git. `CFG(["node_modules/"]; -)`.
- Steps and expected:
  - At `midFile` for three files of different sizes: no file in the clone's work tree is a partial copy (every file present is byte-identical to its source), and the partial bytes are in the staging folder, a sibling of the clone folder under SV (its parent is SV), on the same volume (same volume serial as the clone), and neither inside the clone's work tree nor inside its `.git`.
  - The baseline commit and every tree taken hold no staging file.
  - When preparation ends with `ready`, the staging folder is gone.
  - SEAM-IOERR fails a file mid-copy and SEAM-RMFAIL makes its partial file unremovable: preparation fails before the baseline commit (spy git records no `commit-tree`): `failed`, the attempt counted, the clone folder and the staging folder both deleted (W7); the next run start makes a new clone.
  - A kill at `inIgnoredCopy`, then a restart: P2.2 Y9 deletes the partial folder and the staging folder with it, and `recover_at_start` leaves no staging folder under SV. A staging folder seeded under SV for a chat with no `preparing` record is also removed by `recover_at_start`; a clone folder beside it is untouched.
- Runs: [I] + [P] (the kill row).

**T-O2-22 Where the copy sits among preparation's steps**
- Verifies: I1, L1, J1, P2.2 C6.
- Setup: [I] lib, git, GB. RO with one uncommitted change to `src/app.js` (so copy-in copies it). `CFG([".env"]; INST-PASS)`. Spy git and a step log at each SEAM-HOLD-O2 point.
- Expected: order is copy-in, the ignored listing, then per candidate item its `check-ignore` call and its copy (the call for item n+1 after item n's copy ends), `copiedItems` written, the baseline commit, `sync_indexes`, then the install's launch. BASE holds `src/app.js`'s change and no `.env`.
- Runs: [I].

---

## Copied files never committed (I12)

**T-O2-23 `copiedItems` is recorded before the baseline commit**
- Verifies: I12, D1 `copiedItems`, D2, O2-A7 (last sentence).
- Setup: [I] dmn, git, GB, and [P]. `CFG([".env", "node_modules/", "nomatch/"]; INST-WAIT)`.
- Steps: hold `beforeBaseline`, read `workspace.json`; release; at the kill point `inInstall`, kill the daemon; restart.
- Expected: at `beforeBaseline`, `copiedItems` = `[".env", "config/.env", "node_modules", "packages/a/node_modules"]` in copy order, as normalised repo-relative paths (forward slashes, no trailing slash, no leading `./`), and `v: 2`. A skipped item is not in it. After the restart, `copiedItems` is unchanged. With `CFG(["nomatch/"]; -)`, `copiedItems` is absent.
- Runs: [I] + [P].

**T-O2-24 An install that un-ignores a copied file**
- Verifies: I12, C1, C4, P4, O2-A7, AGY-O2-P1.
- Setup: [I] dmn, git, GB. `CFG([".env"]; INST-UNIGNORE)`.
- Expected: one `svapna install` commit holding the `.gitignore` change and neither `.env` nor `config/.env`; `install.flags` holds `copiedPathLeftOut`; `install.changed` lists `.gitignore` only; `.env` stays in the clone byte-identical.
- Runs: [I].

**T-O2-25 A task that un-ignores a copied file**
- Verifies: I12, P4, O6 floor row, O3 trees, P2.2 K1, P2.8 B4, O2-A7; SQ4, SQ11.
- Setup: [I] dmn, git, GB. `CFG([".env", "node_modules/"]; -)`, review minimum `auto`, gate with one check `true` (so O3 takes its trees).
- Steps: Tt: `edit_file .gitignore` (remove the `.env` and `node_modules/` lines); `run_shell "mv config/.env config/t && mv config/t config/.ENV"` (answered `allowOnce`); `write_file env.example`; `write_file node_modules/new.js`; then `finish_task`.
- Expected: O3's T0 and T1, the task commit, the review diff and the bring-back hold the `.gitignore` change and `env.example`, and no `.env`, `config/.ENV` (matched ignoring letter case) or `node_modules/**` path, `new.js` included (it lies inside a copied item); the task carries `copiedPathLeftOut`; the floor is at least `approve` with that reason though the level is `auto`, so nothing is brought back until the user's approval; after Bring back, RO's working tree gains `.gitignore`'s change and `env.example` only. The flag is raised only when the filter actually left out a path K1's staging would otherwise have taken (I12, SQ4): a task that leaves `.gitignore` alone and only edits `src/app.js`, with the copied items still present, carries no `copiedPathLeftOut` and is brought back at `auto`; so does a task that writes `node_modules/new.js` while `node_modules/` is still ignored. O3's T0 and T1 leave the paths out through K1's staging rule itself, with no O3-specific filter (SQ11: the same staging function serves the task commit and O3's trees, checked by giving both the same clone state).
- Runs: [I].

**T-O2-26 Discard and delete keep left-out files out of the count**
- Verifies: I12, P2.2 D1, X2, E4.
- Setup: [I] dmn, git, GB. `CFG([".env"]; -)`, review minimum `auto`.
- Steps: (a) Task 1: the agent removes `.env` from `.gitignore`; discard it. (b) Task 2: the same edit, then `finish_task`; the user presses Bring back on the held card. Task 3 opens (a message), and the agent changes nothing; then `chat.delete`.
- Expected: (a) `.gitignore` is restored; `.env` and `config/.env` are still present and byte-identical (discard keeps them, though they were not ignored when it ran). (b) Task 2's commit holds `.gitignore` only and is brought back. At the delete, `.env` and `config/.env` are not ignored in the clone and not in any commit, yet X2 doesn't count them as uncommitted work: the clone is deleted (`cloneDeleted: true`, no `uncommittedChanges`).
- Runs: [I].

---

## The install (J)

**T-O2-27 The install runs once, last, with stage `installing`**
- Verifies: J1, R4, P1, L1, O2-A9.
- Setup: [I] dmn, git, GB. `CFG(-; INST-WAIT)`.
- Steps: create CA; at `started-wait`, read `chat.workspace` and `workspace.json`; write `go`; after `ready`, send two messages in two tasks; restart the daemon cleanly; send a third.
- Expected: during the wait the workspace is `preparing` with `stage: "installing"`, and BASE is already committed; after it, `stage` is absent from `chat.workspace` and the record. The install marker has exactly one line after all three tasks and the restart.
- Runs: [I].

**T-O2-28 The install runs at the clone's root**
- Verifies: J2, O2-A18 (folder), O1-Q1.
- Setup: [I] dmn, git, GB. `CFG(-; INST-ENV)`. Chats CA and CS.
- Expected: `env.txt`'s `pwd` is the clone root (as Git Bash spells it) in both; CS's agent commands still start in `src` (P2.2 T3 unchanged).
- Runs: [I].

**T-O2-29 The runner: shell, job, input, output and exact text**
- Verifies: J3, J7, N5, P2.3 B, J1, J2, X3, X6, X7, X11, P2.4 C1, O2-A19.
- Setup: [I] dmn, git, GB, SPY-SHELL where named.
- Steps and expected:
  - An install text holding `printf '%s' "a \"b\" $((6*7)) é 'c'"` reaches the shell character for character (X3); standard input is the null device; standard output and error are one pipe, in order. (The launch's own command line is P2.3's, tested there.)
  - INST-ENV's recorded process: inside the agent job and inside its own command job (both job queries true).
  - INST-PIPE: PROBE's connection is refused with -32004 before any method runs; `projectConfig.view` afterwards shows the config unchanged and no `set` diagnostics line exists.
  - An install that starts `sleep 600 &` then exits 0: the sleeper is gone when the install's result arrives, and `leftoversStopped` is true in the log record (X11).
  - SEAM-SHELL `powershell`: the install runs in Windows PowerShell and the log record's `shell` is `powershell`.
  - SEAM-SHELL with no shell known at daemon start but Git Bash present when the install starts: the shell is found once more first (B3) and the install runs. Not automated: the daemon has no seam that forgets its shell; the install asks for it through the same function every agent command does.
- Runs: [I].

**T-O2-30 The install's environment**
- Verifies: J4, U1 (Ask side), P2.3 E1 to E4, O2-A18, P3 `keysUnreadable`, D4.
- Setup: [I] dmn, git, GB. `CFG(-; INST-ENV)`. The daemon's base environment (SEAM-GITENV) holds `SVAPNA_HOME`, `GIT_DIR=TR\elsewhere`, `GIT_CONFIG_COUNT=1`, `BASH_ENV=x`, `MY_VAR=keep`, and a variable `PROVIDER_URL` whose value contains a held key (SEAM-KEYS).
- Expected: in `env.txt`, `SVAPNA_HOME`, `GIT_DIR`, `GIT_CONFIG_COUNT`, `BASH_ENV` and `PROVIDER_URL` are absent; `MY_VAR=keep` is present; `GIT_TERMINAL_PROMPT=0`, `GCM_INTERACTIVE=never`, `GIT_ASKPASS=` and `SSH_ASKPASS_REQUIRE=never` are present; there is no `GIT_CONFIG_KEY_0` (Ask chat, no G1). With SEAM-KEYS "keychain unreadable": no process starts (no marker), `install = { outcome: "couldNotStart", reason: "keysUnreadable" }`, the workspace is `ready` after C3 (nothing to put back), and one `log.jsonl` record `{ type: "install", outcome: "couldNotStart", reason: "keysUnreadable", exitCode: null, timedOut: false, stopped: false, leftoversStopped: false, configHash }` with no `shell`, `durationMs` or `output` (D4).
- Runs: [I].

**T-O2-31 The fixed 10-minute limit**
- Verifies: J5, J8 `timedOut`, C3, O1-Q14, O2-A12.
- Setup: [I] dmn, git, GB.
- Steps and expected:
  - SEAM-INSTALL-LIMIT at 2 s, `CFG(-; INST-WAIT)` with no `go`: the install's job is killed; `install.outcome` is `timedOut` with no `exitCode`; the lockfile is put back; the workspace is `ready`.
  - With no seam override, config `shell.max_timeout_seconds = 2` and `shell.timeout_seconds = 1`, `CFG(-; INST-SLEEP5)`: `passed` (the install's limit is not cut to the shell settings). Best of 3 runs; the case fails only if all three end `timedOut`.
- Runs: [I].

**T-O2-32 No prompt, no rules, no judge**
- Verifies: J6, U2, N5, P2.4 (rules), NP.
- Setup: [I] dmn, git, GB. `CFG(-; INST-PASS)`. A user `deny` shell rule `bash tools/inst-pass.sh*` and an `ask` rule `bash*` in the project's rules file.
- Expected: the install runs and passes; no `permissionAsked` is sent; no `permission` record or `started` marker; SEAM-ENGINE-LOG records no call while the install runs; FJ-0; no `autoVerdict` record. The agent's own `run_shell "bash tools/inst-pass.sh"` afterwards is denied by the rule (the rule still applies to the agent).
- Runs: [I].

**T-O2-33 Every outcome, and `jobNotEmpty` over all of them**
- Verifies: J8, P3, AGY 1, AGY 10.
- [U] The outcome mapping: exit 0 → `passed`; exit 3 and exit 255 → `failed` with `exitCode`; timeout → `timedOut`, no exit code; P2.3 R1 stop → `stopped`; X4 refusal → `couldNotStart`/`commandTooLong`; R2 launch failure → `couldNotStart`/`launchFailed`; no shell → `couldNotStart`/`noShell`; E2 unreadable keys → `couldNotStart`/`keysUnreadable`; recovery → `cutOff`. Job not empty after X11 with exit 0, with a timeout and with a stop → `failed`/`jobNotEmpty` each time.
- [I] lib, git, GB: `commandTooLong` through a config view whose text is past X4's limit (an `ok` config can't reach it, coverage gaps); `launchFailed` and `noShell` through SEAM-SHELL. Each gives a `log.jsonl` record and leaves the workspace `ready`.
- Runs: [U] + [I].

**T-O2-34 The output goes only to the log**
- Verifies: J9, D3, D4, N9, P2.3 O3, O4, NM, CMD.
- Setup: [I] dmn, git, GB. `CFG(-; INST-OUT)`, daemon environment `MY_TOKEN=tok-abcdefgh-123`.
- Expected: exactly one `log.jsonl` record of type `install` with `outcome: "passed"`, `exitCode: 0`, `timedOut: false`, `stopped: false`, `shell: "bash"`, `durationMs`, `configHash`, and `output` that starts with `OUT-CANARY-91d2`, holds the first and last 512 KB with P2.3 O3's note, ends with the token's line as `[redacted:MY_TOKEN]`, and holds no `tok-abcdefgh-123`. No `messages.jsonl` or `tasks.jsonl` record mentions the install (D3). `chat.workspace` and `workspace.json` hold no output. The first agent request after `ready` holds no `OUT-CANARY-91d2`, no outcome and no exit code.
- Runs: [I].

**T-O2-35 After a failure the agent may run the install itself, under the rules**
- Verifies: J11, O2-Q11.
- Setup: [I] dmn, git, GB. `CFG(-; INST-FAIL3)`; Ask mode.
- Steps: after `ready`, Tt calls `run_shell "bash tools/inst-pass.sh"`; the test answers `allowOnce`; Tt finishes.
- Expected: the call raises a normal `permissionAsked` (judged like any agent command); after the answer it runs; the lockfile rewrite and `gen.txt` are the task's change, in the task commit and diff, against BASE (no install commit exists).
- Runs: [I].

**T-O2-36 A first message waits for the install**
- Verifies: J1, P1, O2-A9, P2.2 W1.
- Setup: [I] dmn, git, GB. `CFG(-; INST-WAIT)`; Tt: `say("ok")`, `end`.
- Steps: at `started-wait`, `chat.send "hi"`; a second client connects and subscribes; write `go`.
- Expected: `chat.send` answers at once; Tt receives no request before `chat.workspace` reports `ready` with `stage` absent, then exactly one. The second client's subscribe answer carries `state: "preparing"`, `stage: "installing"` (the load answer carries the fields, P1), and it then gets the end state on `chat.workspace`.
- Runs: [I].

---

## The install commit and the reset (C)

**T-O2-37 A passed install makes one `svapna install` commit**
- Verifies: C1, C2, C4, P3 `changed`, D2, P2.2 K1, K3, G3, O2-A8, O2-Q7, K2-1.
- Setup: [I] dmn, git, GB, through `ci-like.ps1` (no git identity), so K3's fallback applies. `CFG(-; INST-PASS)`; a marker `pre-commit` hook planted in UP's global hooks path.
- Expected: one commit IC on `svapna/<short>` with message `svapna install`, trailer `svapna-chat: <chat id>`, its only parent BASE, author and committer `svapna <svapna@localhost.invalid>`, no signature, and no hook marker; IC's tree holds LOCK2 and `gen.txt` and no `node_modules/x/index.js`; `install.changed` = `[{ path: "gen.txt", status: "added" }, { path: "package-lock.json", status: "modified" }]` in path order; `installCommit` = IC on the record and on `chat.workspace`; `workspace.json` at `v: 2`; `HEAD` is `refs/heads/svapna/<short>` at IC; the clone's `git status` shows nothing but ignored files; the first task's start commit is IC. With a user identity in UP's config instead, IC's author is that identity.
- Runs: [I].

**T-O2-38 No change, a detached head, the install's own commits and branches**
- Verifies: C2, C4, AGY 2, P2.2 K1, K2, K6, O2-A8.
- Setup: [I] dmn, git, GB.
- Steps and expected:
  - INST-NOOP: `passed`, no `installCommit`, `changed` empty, `HEAD` on `svapna/<short>` at BASE, `v: 2` (since `install` is present).
  - INST-DETACH: same, and `HEAD` is back on `refs/heads/svapna/<short>` at BASE; `branchSwitched` on `install.flags`.
  - INST-COMMIT: one IC whose only parent is BASE (the install's own commit folded), holding LOCK2; `agentCommitsFolded` on the flags; the install's commit is not an ancestor of the branch.
  - INST-BRANCH: IC on `svapna/<short>`, `HEAD` back on it, `branchSwitched` on the flags.
- Runs: [I].

**T-O2-39 Entries the install staged drop out of the clone's index**
- Verifies: C2, C3, K2-4, P2.2 G9, O2-A8.
- Setup: [I] dmn, git, GB. `CFG(-; INST-ADDF)`.
- Expected: no IC (only ignored files changed); the clone's own `git status` (HG, clone index) shows none of the 6,000 `.cache` files staged; svapna's own index (G9) was never the clone's. Failed variant (INST-ADDF then exit 3): after the reset the clone's index has no `.cache` entries either (C3).
- Runs: [I].

**T-O2-40 What the install made that K1 leaves out**
- Verifies: C1, C4, P2.2 G6, G7, Y3, K6.
- Setup: [I] dmn, git, GB, NTFS. `CFG(-; INST-NEST)`.
- Expected: IC (if anything else changed) holds no `vendor/sub` entry, no `lnk` and no `hl.txt`; `install.flags` hold `nestedRepoSkipped` and `linkSkipped`; nothing under V was read into the commit; no marker from the nested repo's config ran.
- Runs: [I].

**T-O2-41 A failed install is put back to the baseline**
- Verifies: C3, J10, P3 `reset`, K2-1, K2-2, O2-A10, O2-Q6.
- Setup: [I] dmn, git, GB. `CFG(-; INST-FAIL3)`.
- Expected: `install = { outcome: "failed", exitCode: 3, … }`; no IC; the workspace `ready`; `package-lock.json` byte-identical to BASE's; `install-notes.txt` removed; `install.reset` = `[{ path: "install-notes.txt", status: "removed" }, { path: "package-lock.json", status: "modified" }]` (statuses as P2.2 K4 spells them); the 30 partial `node_modules/pkgN` stay; `HEAD` on `svapna/<short>` at BASE; the first task starts at BASE; the `log.jsonl` record has `outcome: "failed"`, `exitCode: 3`, `output` and `configHash`, and CMD holds.
- Runs: [I].

**T-O2-42 `changed` and `reset` lists are bounded**
- Verifies: P3 (`changedMore`, `resetMore`), AGY 12.
- Setup: [I] lib, git, GB. RO with 1,001 tracked files `t/0000` to `t/1000`.
- Steps: an install that rewrites all 1,001 and exits 0; then one that rewrites them and exits 1; then one that rewrites exactly 1,000.
- Expected: `changed` holds 1,000 entries and `changedMore` 1; `reset` holds 1,000 and `resetMore` 1; with exactly 1,000, `changedMore` is 0. The commit and the reset still cover all 1,001.
- Runs: [I].

**T-O2-43 A job that won't empty fails closed**
- Verifies: C1, C5, J8, J10, N6, AGY 1, O2-A11, P2.2 W7.
- Setup: [I] dmn, git, GB. SEAM-JOBEMPTY; SEAM-X11 at 1 s.
- Steps: (a) `CFG(-; INST-PASS)`; (b) INST-WAIT with SEAM-INSTALL-LIMIT at 2 s; (c) INST-WAIT with `chat.cancel` at `started-wait`; after each, send a message.
- Expected: each gives `install = { outcome: "failed", reason: "jobNotEmpty" }` (not `passed`, `timedOut` or `stopped`); spy git records no staging, `commit-tree` or reset after the shell exited; no IC; the workspace becomes `failed` with `stage` cleared and the attempt counted, and the clone folder is deleted. The next run start makes a new clone, copies and installs again (a second marker line).
- Runs: [I].

**T-O2-44 A reset that can't finish fails closed**
- Verifies: C5, J10, N6, F5, O2-A15.
- Setup: [I] dmn, git, GB. `CFG([".env"]; INST-FAIL3)`; SEAM-RESETFAIL on the first attempt only.
- Expected: the workspace becomes `failed`, `stage` cleared, attempt counted, folder deleted; the next run start makes a new clone in which `.env` is copied and the install runs again (it fails again, the reset now finishes, the workspace is `ready`). With SEAM-RESETFAIL on both attempts, the chat stays `failed` after the second (P2.2 W7).
- Runs: [I].

**T-O2-45 Stale git lock files are removed**
- Verifies: C6, K2-3, O2-A13, D5's diagnostics; SQ5.
- Setup: [I] dmn, git, GB.
- Steps and expected:
  - INST-LOCKS, `chat.cancel` at `started-wait`: after the install ends, `.git/index.lock`, `HEAD.lock`, `config.lock`, `packed-refs.lock` and `refs/heads/svapna/zz.lock` are gone; one diagnostics line per removal; the reset succeeds; the agent's first `run_shell "git add -A && git commit -m t"` (answered `allowOnce`) succeeds, and svapna's first task commit succeeds. `.git/other.lock` is not in C6's list and is left.
  - INST-LOCKS changed to exit 0 after creating the locks: they are removed before C1's tree, and IC is made.
  - INST-WAIT stopped at SP-ADD (realistic, three tries): no `*.lock` from the list is left in `.git`, whatever point git was at.
  - A reparse point at or above a lock file fails P2.2 G4 first (C6, SQ5): (i) INST-LOCKS changed so `.git/index.lock` is a file symlink to `V\v.txt` (DM); (ii) INST-LOCKS changed so `.git/refs/heads/svapna` is a junction to `TR\victim\refs` holding `zz.lock`. In both, the workspace is `damaged`, no lock file is deleted (the plain `HEAD.lock` and `config.lock` are still there too), no reset runs, and SNAP(V) is unchanged.
- Runs: [I].

**T-O2-46 Tampering by the install is caught before every git call**
- Verifies: C1, C3, C4, J10, R2, AGY 11, O2-A21, P2.2 G3, G4, G5, S1.
- Setup: [I] dmn, git, GB, and [P] for the cut-off rows.
- Steps and expected:
  - INST-FSMON: G5 restores `.git/config`; `configRestored` on `install.flags`; no marker from the fsmonitor script during svapna's staging and commit.
  - INST-HOOK: no hook marker during IC's commit (G3's empty `core.hooksPath`).
  - INST-ALT: the workspace becomes `damaged` (P2.2 S1); no IC; no reset.
  - INST-FSMON-FAIL and INST-ALT-FAIL (exit 3): G4 and G5 run before the reset; results as above (`configRestored` then a finished reset, or `damaged` with no reset).
  - The same two tampers, then a kill at `inInstall` and a restart: recovery runs G4 and G5 before the reset, with the same results; a `damaged` recovery leaves `attempts` unchanged.
- Runs: [I] + [P].

**T-O2-47 A writer outside the install's job lands in the first task**
- Verifies: C1, K1-1, architecture section 8.
- Setup: [I] lib, git, GB. `CFG(-; INST-PASS)`. Hold `afterTree`; the test (a process outside every job) rewrites tracked `src/app.js`; release.
- Expected: IC holds LOCK2 and `gen.txt` and not the `src/app.js` change; the first task's diff (against IC) shows the `src/app.js` change.
- Runs: [I].

---

## Which commit is which (E)

**T-O2-48 Tasks start at the install commit when no task commit exists**
- Verifies: E1, E4, AGY 14, O2-A24, P2.2 T6, D1.
- Setup: [I] dmn, git, GB. `CFG(-; INST-PASS)`.
- Steps and expected:
  - First task changes nothing (Tt `say`, `finish_task`): the second task starts at IC.
  - First task edits `src/app.js` and is discarded: the clone's tree equals IC's (LOCK2 and `gen.txt` still there); the second task starts at IC.
  - The second task is discarded too: again IC's tree.
  - After a daemon restart with an open first task, the open-record path and `ensure_start_commit` give IC.
  - Without an install commit (INST-NOOP), all of the above give BASE.
- Runs: [I].

**T-O2-49 Bring-back never carries the install's changes**
- Verifies: E2, E5, N8, O2-A8 (last sentence), P2.8 B4.
- Setup: [I] dmn, git, GB. `CFG(-; INST-PASS)`; review minimum `auto`.
- Steps and expected:
  - Task 1 edits `src/app.js` and finishes: its diff and the bring-back hold only `src/app.js`; RO's `package-lock.json` and absence of `gen.txt` are unchanged.
  - Task 2 edits `src/app.js` again: brought back against task 1's commit (the last brought back).
  - In a fresh chat, task 1 edits `package-lock.json` (which IC rewrote): the diff is against LOCK2; bring-back into RO, whose lockfile is the original, takes P2.8's does-not-apply path, and RO is unchanged.
- Runs: [I].

**T-O2-50 The starting snapshot stays before the install**
- Verifies: E3, N7, S4, A3 S4, Z4, O2-A20.
- Setup: [I] dmn, git, GB, FJ-0. RO's tracked `scripts/build.sh` and `scripts/run.sh`; ignored `out/tool.sh` listed. `CFG(["out/"]; "bash tools/inst-script.sh")`, where the script rewrites `scripts/build.sh`, creates untracked, not-ignored `scripts/new.sh` (so IC holds it), and exits 0. The chat in Ask at install time, then `chat.setMode auto` (project notice acknowledged).
- Steps: Tt calls `run_shell "bash scripts/build.sh"`, `run_shell "bash scripts/run.sh"`, `run_shell "bash out/tool.sh"`, `run_shell "bash scripts/new.sh"`.
- Expected: `scripts/build.sh` (in IC) asks with `unpinnedRun`; `scripts/run.sh` (unchanged since BASE) is known and asks nothing for that reason; `out/tool.sh` (copied, not in BASE) asks with `unpinnedRun`; `scripts/new.sh` asks with `unpinnedRun`; FJ is called for `scripts/run.sh` only, since a known script goes on to the judge (A3 S4).
- Runs: [I].

**T-O2-51 Recorded commits, discard and the delete check use the install commit**
- Verifies: E4, O2-A22, P2.2 G4, X2.
- Setup: [I] dmn, git, GB. `CFG(-; INST-PASS)`.
- Steps and expected:
  - With IC and no task, `chat.delete`: the clone is deleted (`cloneDeleted: true`, no `uncommittedChanges`): the install's changes don't count as uncommitted work.
  - The agent (in a task) runs `git reset --hard <BASE> && git reflog expire --expire=now --all && git gc --prune=now`, removing IC's object: at the next harness call the workspace is `damaged` (IC is a recorded commit).
- Runs: [I].

---

## Stop, restart and delete (R)

**T-O2-52 Stop during the install with a run waiting**
- Verifies: R1, P5, C3, C6, O2-A13, O2-Q8, P2.3 K1.
- Setup: [I] dmn, git, GB. `CFG(-; INST-WAIT)`; Tt scripted but never reached.
- Steps: `chat.send "hi"`; at SP-LOCK, `chat.cancel`; repeat at SP-IGN, SP-ADD and SP-WAIT.
- Expected: `chat.cancel` answers `{}` before the kill and the reset finish; the install's processes are gone within one second of the cancel (best of three runs per stop point, measured by the process list); `install.outcome` is `stopped`; the half-written lockfile is put back; `install-notes.txt` is removed; `git status` shows nothing but ignored files; no listed lock is left (C6); the workspace becomes `ready`, sent on `chat.workspace`; the waiting run stops with P1.5's Stop records and Tt got no request.
- Runs: [I].

**T-O2-53 Stop with no run, a second Stop, a late Stop, and Stop outside the install**
- Verifies: R1, R3, L2, P5, AGY 13, P1.5 S1, P2.2 X1; SQ7.
- Setup: [I] dmn, git, GB. `CFG(["gen-many/"]; INST-WAIT)`.
- Steps and expected:
  - No message sent; `chat.cancel` at SP-WAIT: `{}` (not `notRunning`); same end state as T-O2-52. A second `chat.cancel` right after: `{}`.
  - A cancel once the shell has exited (taken while svapna writes the install commit): the outcome stays `passed` and the commit is made.
  - R1 as written (SQ7): `chat.cancel` during the ignored copy (hold `beforeItem(1)`) with no run waiting answers `notRunning` and the copy goes on to `ready`; after `ready`, with no run, `notRunning` as before. `chat.delete` at the same hold still cancels preparation: the partial folder and the staging folder are deleted, and the chat is gone (P2.2 X1).
- Runs: [I].

**T-O2-54 A daemon killed during the install recovers as `cutOff`**
- Verifies: R2, C3, C6, D1 `stage`, D4, AGY 10, AGY 11, O2-A14, O2-Q9, P2.2 Y9, P2.3 J3; SQ8, SQ9.
- Setup: [P] git, GB. `CFG([".env"]; INST-WAIT)` (with CMD-CANARY). As automated, the kill points run the library's preparation in a child process that is killed, then `recover_at_start` on the same home; `inInstall` also runs with a real daemon process, killed and started again twice.
- Steps: for each kill point `inInstall` (at SP-LOCK), `inInstallAdd`, `afterInstallCommit` (INST-PASS) and `inReset` (after a Stop): kill the daemon with `Child::kill`, restart it on the same home.
- Expected: no install process survives the kill (J3); at the restart `recover_at_start` gives `install.outcome` `cutOff`, removes listed stale locks (one diagnostics line each), runs G4 and G5, resets to BASE (lockfile as BASE's, `install-notes.txt` gone, clone index clean), clears `stage`, sets `ready`, and leaves `attempts` unchanged; `.env` and `copiedItems` are still there; the install marker has exactly one line (no second install); `log.jsonl` has exactly one `install` record for the chat, `{ outcome: "cutOff", exitCode: null, timedOut: false, stopped: false, leftoversStopped: false, configHash: <snapshot's hash> }` with no `shell`, `durationMs` or `output` (D4, SQ9). At `afterInstallCommit`, by R2 as written (SQ8), the result is `cutOff`, no `installCommit`, and `svapna/<short>` and `HEAD` at BASE (the commit object may remain unreachable; no record names it). At `inReset`, the earlier `stopped` becomes `cutOff` and the reset completes.
- SEAM-RESETFAIL during recovery: `failed`, the attempt counted, folder deleted.
- A seeded `preparing` record with no `stage` (a kill at `inIgnoredCopy` or `afterCopiedItems`): a failed attempt as P2.2 Y9 says (folder deleted, one retry at the next run start).
- Runs: [P].

**T-O2-55 `chat.delete` during the install**
- Verifies: R3, P2.2 X1, Y9.
- Setup: [I] dmn, git, GB, and [P] for the crash row. `CFG(-; INST-WAIT)`.
- Expected: at SP-WAIT, `chat.delete` kills the install (its processes gone) and deletes the partial folder; the chat is gone. A kill of the daemon mid-delete is finished by the start-up sweep from `pending-delete.json`.
- Runs: [I] + [P].

**T-O2-56 The install never runs twice in one clone**
- Verifies: R4, F5.
- Setup: [I] dmn, git, GB, and [P]. `CFG(-; INST-FAIL3)`.
- Steps: after `ready`, run three tasks; restart the daemon; run a repair path (a chat cut off mid-run, repaired at start); set `install` to INST-PASS through `projectConfig.set` and run another task.
- Expected: the marker holds exactly one line; the new config takes effect only in a new chat.
- Runs: [I] + [P].

---

## Auto chats (U)

**T-O2-57 Before PR3, an Auto install doesn't run; a held config wins**
- Verifies: U4, U1 (when the mode is read), F2, N10, AGY 4, P3, O2-A18.
- Setup: [I] dmn, git, GB, a PR2 build. `CFG(-; INST-PASS)`; project notice acknowledged.
- Steps and expected:
  - A chat set to `auto` before its clone is made (a pre-package chat seeded in `auto`, cloned at its run start, U3): `install = { outcome: "notRun", reason: "autoPending" }`, no marker, no reset needed, `ready`, `v: 2`, no `log.jsonl` record.
  - A chat in Ask, switched to `auto` at `afterListing` (during the copy): read as Auto at the launch, `autoPending`.
  - A chat in `auto`, switched to Ask during the copy: the install runs (mode read just before launch).
  - A chat in `auto` with the config `changedOutside`: `notRun` with `configHeld`, not `autoPending`.
- Runs: [I].
- As automated since PR3 (test agent, 21 Dec): U1 lifts `autoPending`, so in the first two rows the install now runs, with G1's variables; the third runs without them, and the held row is unchanged.

**T-O2-58 After PR3, an Auto install gets the credential reset and no judge**
- Verifies: U1, U2, N5, A3 G1, Z5, P3 (`autoPending` readable), O2-A18.
- Setup: [I] dmn, git, GB, a PR3 build, FJ-0. `CFG(-; INST-ENV)`. A credential helper spy (HSPY, appending to M) in UP's global git config, and an install variant that runs `git ls-remote http://127.0.0.1:<port>/r` against a loopback listener the case starts that answers 401 with Basic.
- Expected: in `auto` (and in degraded Auto: SEAM-ELEV true), `env.txt` holds `GIT_CONFIG_COUNT=1`, `GIT_CONFIG_KEY_0=credential.helper`, `GIT_CONFIG_VALUE_0=` (empty); the `ls-remote` variant fails (`failed`, then reset) and HSPY is never called; in Ask, none of the three and HSPY is called once. No engine call, no judge call, no `autoVerdict`. A switch to Ask during the install changes nothing in its environment. A `workspace.json` seeded with `install.reason: "autoPending"` loads and its value reads back unchanged.
- Runs: [I].

**T-O2-59 New chats start in Ask before O8**
- Verifies: U3, A3 M1.
- Setup: [I] dmn, git, GB. A project with config `defaultMode = "auto"`, a build without O8. `CFG(-; INST-ENV)`.
- Expected: a new chat's mode is `ask`; its install runs with no G1 variables.
- Runs: [I].
- As automated (test agent, 21 Dec): O8 is merged, so no build without it is left to test. With O8, `defaultMode = "auto"` starts the new chat in Auto, so its install has G1's variables (U1). Set to Ask before the install starts, it has none; set to Ask and back to Auto, it has them. Automated with T-O2-57's rows.

**T-O2-60 PR3's order**
- Verifies: U4, N10, PR3, plan "The notice before Auto paths".
- [R] PR3 is merged after O8's bump-and-copy PR or in one stack with it; its description says so.
- [S] In the PR3 build, `AUTO_NOTICE_VERSION` is 2 or later (O8's bump, which merged before PR2) and the notice text in `app/src/model/copy.ts` names the install (O8's line).
- Runs: [R] + [S].

---

## Records, logs and protocol (D, P)

**T-O2-61 The record's fields and `v` 2**
- Verifies: D1, D2, N12, AGY 3, O2-A23, P2.2 B1.
- Setup: [I] dmn, git, GB, and [U] for the reader.
- Steps and expected:
  - When the install starts (its first step copies the record): `workspace.json` holds `state: "preparing"`, `stage: "installing"`, `baselineCommit`, `report` and `configHash`, and `v: 2`.
  - After the install: `stage` absent; `install` present; `installCommit` when IC exists.
  - `v` is 2 for each of: a record with only `stage` (held at `beforeLaunch`); only `report.ignored` (copy set, no install); only `install` (INST-NOOP, no ignored setting); `installCommit`; `copiedItems`. `v` is 1, with P2.2's bytes, when none is present (T-O2-03).
  - [U] A reader that knows only `v` 1 fails on each `v` 2 record with P2.2 B1's typed error (the chat fails to load), never falls back to the baseline. A `v` 1 record without the new fields reads in the O2 build, and its chat's first task starts at BASE.
- Runs: [I] + [U].

**T-O2-62 The `install` log record per outcome**
- Verifies: D4, AGY 10, O2-A10, O2-A14, O2-A18.
- Setup: [I] dmn, git, GB.
- Expected: one record each for `passed`, `failed` (with `exitCode`), `timedOut` (`timedOut: true`, no exit code), `stopped` (`stopped: true`), `couldNotStart` and `cutOff` (written by recovery, T-O2-54), each of these two with no `shell`, `durationMs` or `output`, `exitCode` null and `timedOut`, `stopped` and `leftoversStopped` false (SQ9); every record with `configHash`; `reason` present for `jobNotEmpty` and the `couldNotStart` reasons. No record for `notRun` (`configHeld`, `autoPending`) or when `install` is empty. No record holds the command text (CMD).
- Runs: [I].

**T-O2-63 Diagnostics**
- Verifies: D5, N9.
- Setup: [I] dmn, git, GB. `CFG([".env", "gen-big/", "node_modules/"]; INST-PASS)`, with RO's root `node_modules/` grown to 25 × 2^20 bytes as in T-O2-17, so GEN-BIG leaves no room for it; second run with SEAM-COPY-LIMIT passing mid-copy.
- Expected: exactly one O2 diagnostics line per preparation, with the chat id, the outcome, the ignored files and bytes copied, the caps that left items out (`sizeCap`) and whether the shared limit stopped the copy (false, then true). No line holds `.env`, `config/.env`, any other secret-named path, or the command text. A preparation with both settings empty writes no O2 line.
- Runs: [I].

**T-O2-64 The wire: golden JSON and new names**
- Verifies: P1, P2, P3, P4, P5, I5, O2-A23.
- [U] Golden JSON for `chat.workspace` with `stage`, `installCommit`, `install` (every outcome and every reason value) and `report.ignored` (with one skip of each new reason, a cap skip with `files` and `bytes`, and a path holding U+202E and a non-BMP character, serialised as the scalars and round-tripping exactly). Serde round-trip of `CopySkipReason` `sizeCap`, `countCap`, `notIgnored`, `copyStopped`, `ioError`; `TaskFlag` `copiedPathLeftOut`; `InstallResult` with `changedMore` and `resetMore`.
- [U] An `IgnoredCopyReport` holding a `secret` skip is refused by the report builder (I5: never in the ignored section).
- [I] dmn: `chat.workspace` is sent when the stage starts and when preparation ends; with a slow client, only the latest per chat is queued (latest-only, unchanged keys); the subscribe answer carries the same fields (T-O2-36).
- Runs: [U] + [I].

**T-O2-65 Bookkeeping, matcher and plan line**
- Verifies: P6, L3, L6, L7, PR1, O2-A23, O2-Q12.
- [S] `PROTOCOL_VERSION` is one higher than at the stack's merge base; the generated TypeScript in `app/src/generated/` matches a fresh ts-rs export and holds `stage`, `installCommit`, `InstallResult`, `IgnoredCopyReport`, the five new `CopySkipReason` values and `copiedPathLeftOut`.
- [S] No new method or notification name in the protocol crate; the relay's allow-list and latest-only key set are unchanged from the merge base.
- [S] The glob helper is public in `svapna-policy` and is the type O4's constructor returns (one compiled-list type); A1's golden verdict files are byte-identical to the merge base.
- [S] No new crate in the workspace `Cargo.toml`; no `crates/agent/src/copy.rs` change in the O2 PRs.
- [R] `docs/plans/v2.3-packages.md`'s O2 Touches drops `copy.rs` and adds `crates/policy` and the app (L7); the O0-D line gains the E1, E2, E4, I12 amendments beside P2.2 C2 (E4). Each PR lists every new wire name and on-disk field (P6).
- Runs: [S] + [R].

---

## Must nots and cross-cutting

**T-O2-66 O2 adds no model-facing text**
- Verifies: "O2 makes no model call", "Not in O2" (the agent is not told), J9, O2-Q11.
- Setup: [I] dmn, git, GB. Two chats on two identical copies of RO: one `CFG(-; INST-NOOP)`, one `CFG(-; -)`.
- Expected: Tt's first request in each is byte-identical after the test replaces the chat id and the clone path; neither holds the word `install` beyond what RO's files hold. Over a whole run with INST-PASS, Tt never receives the outcome or the output.
- Runs: [I].

**T-O2-67 The checkout is only read**
- Verifies: N11, P2.2 M1, I2.
- Setup: [I] dmn, git, GB. Every [I] dmn case's OUT check, plus one case that runs the copy of T-O2-08 and INST-PASS with RO's `.git/index` mtime recorded.
- Expected: SNAP(RO including `.git`) is unchanged after the copy, the install, a task, a discard and a bring-back of an agent change only (the bring-back's own write to RO's working tree is P2.8's and is the only difference); RO's index is never rewritten (optional locks off).
- Runs: [I].

**T-O2-68 A partial item is never left**
- Verifies: N4, I8 to I10.
- [I] lib: after each of T-O2-16's skip rows, T-O2-18, T-O2-20's `ioError` and `copyStopped` rows and T-O2-21's failure row, every item in the clone has a file list equal to its source item minus its I4 and I6 skips, or is absent.
- Runs: [I].

**T-O2-69 Must nots summary checks**
- Verifies: N1, N2, N3, N5, N6, N7, N8, N9, N10, N12.
- [R] Each must not is covered by the cases in the coverage map; the PR's description lists the must nots and the case that proves each.
- Runs: [R].

**T-O2-70 Copy and scan times against K2's numbers**
- Verifies: O2-A6 (timing), I2, I9.
- Setup: [I] lib, git, HEAVY. K2's scenarios on E: (the Dev Drive) and, tagged NTFS, on C:: deps (pnpm + npm + venv + `.env`, 7,004 files, 46 MB), npm + `.env` (4,501 files, 38.7 MB), 20,000 tiny files, 180 MB in two files; the scan alone of each.
- Expected: best of five per scenario, each under three times K2's median (E: 5.9 s, 4.0 s, 12.6 s; C: 10.1 s, 5.9 s, 24.4 s) and every scan under 7 s; the numbers are printed for the PR. Run on demand on the dev PC before the PR, never in pull-request CI (O2-A6, SQ14).
- Runs: [I].

---

## Added by the rulings

**T-O2-71 The per-item ignore check: its limit and its failures**
- Verifies: I6 (one call per item, the shared limit, `ioError`), I1, I10, SQ10.
- Setup: [I] lib, git. `CFG(["a/", "b/", "c/"]; -)`, each 10 files. SEAM-COPY-LIMIT scaled down.
- Steps and expected:
  - A `check-ignore` call slower than P2.2 G1's 10-second read limit but inside the shared limit is not killed. Not automated: G1's limit has no seam, so the row would take more than 10 seconds of every CI run.
  - Spy git `fail=check-ignore#2` (the second call exits 128): `b/` is skipped whole, one entry `{ path: "b", reason: "ioError" }`; no file of `b/` is in the clone; `a/` and `c/` are copied; `ready`.
  - Spy git makes `b/`'s call hang: once the shared limit passes, I10 applies: `b/` is listed as `copyStopped`, `c/` is counted in `more`, `timedOut` is true, no call is made for `c/`, and the workspace is `ready`.
  - With 25,000 files in one listed folder, one call carries every path of that item on standard input (the batch is per item, never per file).
- Runs: [I].

---

## Where the cases are automated

PR1: the glob helper in `crates/policy/tests/o2.rs`; the wire types in `crates/protocol/tests/o2.rs`; the record in `crates/store/tests/p1_2/o2.rs`; the workspace library in `crates/agent/tests/o2/`; the daemon in `crates/daemon/tests/o2/`. Each test's name starts with its case number.

Not automated in PR1:

- T-O2-12's online-only row: the lab can't make a placeholder.
- T-O2-25's floor row, its held bring-back and O3's trees: the floor goes with whichever of O2's PR1 and O6's PR2 merges second, and O3's trees aren't on this branch.
- T-O2-71's slow `check-ignore` row (see the case).
- T-O2-69 is the review's. T-O2-70 is on demand on the dev PC: `o2_heavy_times` times the copy step alone, from the config read to D5's diagnostics line (scan and copy together, no separate scan bound; since PR2 that line comes once the clone is settled, so with no install it also holds the baseline commit), for its first three trees, on the lab's drive only.

PR2: the library's install in `crates/agent/tests/o2/` (`j_run.rs`, `k_commit.rs`, `l_recover.rs`); the daemon's in `crates/daemon/tests/o2/` (`c_install.rs`, `d_commits.rs`, `e_killed.rs`); the wire and the record beside PR1's.

PR3: `j_run.rs` (T-O2-57, 58), `c_install.rs` (T-O2-57 to 59) and `s_static.rs` (T-O2-60). A record that holds `autoPending` is read back in store `p1_2` (`t61_install_fields`).

Not automated in PR2 and PR3:

- T-O2-29's row with no shell known at daemon start (see the case).
- T-O2-55's kill in the middle of a delete: the start-up sweep of `pending-delete.json` is P2.2 Y9's, tested there; the install adds nothing to it.
- T-O2-60's review row.
- T-O2-65's and T-O2-69's review rows.

## Count

71 cases, T-O2-01 to T-O2-71. [U]: 01, 02, 09, 11, 16, 33, 61, 64 (parts). [I] lib: 10, 11, 13, 16, 18 to 22, 42, 47, 68, 70, 71. [I] dmn: 03 to 09, 12, 14, 15, 17, 23 to 41, 43 to 46, 48 to 53, 55 to 59, 61 to 64, 66, 67. [P]: 07, 21, 23, 46, 54 to 56. [S]: 01, 02, 60, 65. [R]: 60, 65, 69. HEAVY: 16's 20,000-file rows, 70. No case is pending Paril (his 18 Dec answers matched the tested defaults).

## Coverage map (spec clause to cases)

L1: 22, 27. L2: 18, 21, 53. L3: 09, 65. L4: 04, 57. L5: 61, 64. L6: 02, 65. L7: 65. F1: 04. F2: 05, 57. F3: 03, 38. F4: 06. F5: 07, 43, 44, 56. I1: 08, 20, 22, 71. I2: 08, 10, 67, 70. I3: 09. I4: 11, 12, 13. I5: 08, 14, 64. I6: 11, 15, 16, 22, 71 (its own-`.gitignore` sentence (O2-T1): 15). I7: 14. I8: 11, 17, 68. I9: 16, 17, 18, 70. I10: 20, 21, 68, 71. I11: 05, 06, 08, 17, 18, 19. I12: 23 to 26. J1: 22, 27, 36. J2: 28. J3: 29. J4: 30. J5: 02, 31. J6: 32, NP. J7: 29. J8: 31, 33, 43. J9: 34, 66, NM. J10: 41, 43, 44, 46. J11: 35. C1: 37, 40, 43, 46, 47, 24. C2: 37, 38, 39. C3: 39, 41, 46, 52, 54. C4: 38, 40, 46, 24. C5: 43, 44, 54. C6: 45, 52, 54. E1: 37, 48. E2: 49. E3: 50. E4: 26, 48, 51. E5: 49. R1: 52, 53. R2: 21, 23, 46, 54. R3: 53, 55. R4: 27, 56. U1: 57, 58. U2: 32, 58. U3: 57, 59. U4: 57, 60. D1: 06, 23, 61. D2: 05, 19, 37, 61. D3: 34. D4: 30, 34, 41, 54, 62, CMD (the `cutOff` and `couldNotStart` field values: 30, 54, 62). D5: 45, 63. P1: 27, 36, 64. P2: 08, 19, 20, 64. P3: 33, 37, 41, 42, 62, 64. P4: 24, 25, 64. P5: 52, 53. P6: 65. PR1: 03, 65. PR2: 61. PR3: 58, 60. PR4: no case (screens; coverage gaps). N1: 05. N2: 10, 12, 13. N3: 08, 15, 23 to 26. N4: 16, 17, 18, 68. N5: 29, 32, 58. N6: 41, 43, 44. N7: 50. N8: 49. N9: 34, 63, CMD. N10: 57, 60. N11: 67, OUT. N12: 61. O2-A1: 03. O2-A2: 08, 09, 10, 19. O2-A3: 14. O2-A4: 12. O2-A5: 15. O2-A6: 11, 16, 17, 18, 19, 70. O2-A7: 23, 24, 25. O2-A8: 37, 38, 39, 49. O2-A9: 27, 36. O2-A10: 41, 62. O2-A11: 43. O2-A12: 31. O2-A13: 45, 52, 53. O2-A14: 54. O2-A15: 44. O2-A16: 05. O2-A17: 06. O2-A18: 28, 30, 57, 58. O2-A19: 29. O2-A20: 50. O2-A21: 46. O2-A22: 51, 55. O2-A23: 61, 64, 65. O2-A24: 48. O2-A25: 18, 20, 21. Settled items: O2-Q1 14; O2-Q2 15; O2-Q3 19; O2-Q4 08, 20; O2-Q5 05; O2-Q6 41; O2-Q7 37; O2-Q8 52; O2-Q9 54; O2-Q10 34, 61; O2-Q11 35, 66; O2-Q12 09, 65; O2-Q13 65; K1-1 47; K2-1 37, 41; K2-2 41; K2-3 45; K2-4 39; K2-5 10, 11, 17; K2-6 17, 19; K2-7 12; AGY 1 43; AGY 2 38; AGY 3 61; AGY 4 04, 57; AGY 5 09; AGY 6 10; AGY 7 11, 15; AGY 8 19, 20; AGY 9 21; AGY 10 30, 54, 62; AGY 11 46, 54; AGY 12 42, 64; AGY 13 53; AGY 14 48; AGY-O2-P1 24, 25; O2-P2 28; O2-T1 15 (all three decided by Paril, 18 Dec). Fable's rulings on the test agent's questions: SQ1 10; SQ3 06; SQ4 25; SQ5 45; SQ6 16; SQ7 53; SQ8 54; SQ9 30, 54, 62; SQ10 15, 22, 71; SQ11 25; SQ12 21, 53; SQ13 18; SQ14 70. Earlier specs cited: P2.2 W7 07, 21, 43, 44; P2.2 Y9 54; P2.2 G4 46, 51; P2.2 G5 46; P2.2 K3 37; P2.2 X2 26, 51; P2.3 X3 29; P2.3 X11 29, 43; P2.3 E2 30; P2.3 T1 31; P2.4 C1 29; P2.8 B4 49; A3 G1 58; A3 S4 50; O7 G6 06; O6 floor row 25.

**Coverage gaps (not automatable here, or not covered by design):**

- Online-only placeholders need the cloud filter API in the lab; T-O2-12's row skips with a reason where it can't make one.
- `commandTooLong` can't come from an `ok` config (O1 caps `install` at 500 characters and forbids control characters, well under P2.3 X4's limit); T-O2-33 reaches it only through a seam.
- A "registry token in the user's profile or a copied `.npmrc` still works" (U1) needs a real registry; only the git credential reset is tested (T-O2-58).
- A writer outside the job through WMI, Task Scheduler, a service or a COM broker is stood in for by the test process itself (T-O2-47).
- The 20,000-file rows and K2's timing (T-O2-16, 70) are HEAVY, before the PR, not on pull request CI; hard-link and C: rows need NTFS.
- The screens (PR4): the installing line, pass or fail, the held line and the ignored section's rendering. Their strings await Paril; only the wire is tested.
- S28's stated limit (a secret the install or agent code prints from a copied `.env` is not redacted, D4) is a known limit, not a case.

## Spec questions (ruled by Fable, 18 Dec)

Fable's rulings are in `E:\svapna-scratch\v2-plans\fable-test-questions.md`, "O2 install and copy"; the planner applied the settled fixes at 016415a. The cases above follow them.

- **SQ1** (partial entries for a wholly ignored folder): settled. A folder is a candidate only when an entry matches the folder itself as a folder pattern (`X/`, `X/**`, `**/X/**`); a partial entry makes nothing a candidate and reports nothing (I2, O2-A2). T-O2-10.
- **SQ2** (a folder ignored only by its own `.gitignore`): Paril item O2-T1, decided (b) on 18 Dec: the check sees the item's own `.gitignore` and copies the folder whole (I6). T-O2-15.
- **SQ3** (the onboarding clone's record): settled. No O2 field, `v` 1 (F4, I11, D1). T-O2-06.
- **SQ4** (when `copiedPathLeftOut` fires): follows O2-P1, decided (b2 plus c) on 18 Dec: only when the filter actually left out a path K1 would have staged (I12). T-O2-25.
- **SQ5** (a link at a lock file): settled. A reparse point at or above a lock file fails G4 first: `damaged`, nothing deleted (C6, O2-A13). T-O2-45.
- **SQ6** (folders and the count cap): settled. Only files count; an empty ignored folder is not copied and not reported (I9). T-O2-16.
- **SQ7** (Stop during the ignored copy): test-only, R1 as written; `notRunning`, and `chat.delete` still cancels the copy. T-O2-53.
- **SQ8** (a kill after the install commit): test-only, R2 as written; recovers as `cutOff` and resets. T-O2-54.
- **SQ9** (`cutOff` and `couldNotStart` log fields): settled. `exitCode` null; `timedOut`, `stopped` and `leftoversStopped` false (D4). T-O2-30, 54, 62.
- **SQ10** (the ignore check's batching and limit): settled. One `check-ignore --stdin` call per candidate item, under the time left of the shared copy limit; a failed or timed-out call skips that item with `ioError`; the shared limit passing is I10 (I6). T-O2-15, 22, 71.
- **SQ11** (which PR carries I12's other amendments): follows O2-P1, decided (b2 plus c) on 18 Dec; the filter lives in K1's staging rule in O2's PR1, so O3's trees inherit it; the floor row goes with whichever of O2's PR1 and O6's PR2 merges second (I12). T-O2-25.
- **SQ12** (the staging folder): settled. A sibling of the clone folder under `svwt`, same volume, removed at the end pass or fail, with the partial folder by W7 and Y9, and by `recover_at_start` after a crash (L2). T-O2-21, 53.
- **SQ13** (a grown item and `capSkipped`): settled. It counts (I9, I11). T-O2-18.
- **SQ14** (timing): settled. On demand on the dev PC before the PR, on C: and E:, best of five, never in pull-request CI (O2-A6). T-O2-70.
