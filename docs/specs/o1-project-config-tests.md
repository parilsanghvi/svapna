# O1 the project config store and protocol: test cases (written from the spec, before any code)

Test agent, 18 Dec. Source: `docs/specs/o1-project-config.md` at d61dda3 (`E:\svapna-scratch\v2-o1t`, branch `claude/project-thread-axxeo8-o0s`), with Paril's decisions O1-Q1 to O1-Q14, the reviewer's settled items Z1 to Z13 and the open item AGY-O1-P1. **Aligned 18 Dec** with the spec at 04192dc, and then with 7d6a302 (Paril's answers), which adds Z14 to Z27 from Fable's rulings on this document's questions (`E:\svapna-scratch\v2-plans\fable-test-questions.md`, O1); the rulings are in the last section. Also used, from the same worktree: `docs/deep-dives/onboarding-and-gates.md` sections 1, 2, 5 and 6, `docs/plans/v2.3-packages.md` (O1 and the order), `docs/architecture.md` section 3, `docs/development-process.md` "Testing", and only the clauses O1 cites from P2.4 (R1 to R7, C1 to C3), P1.2 (D4, D6, R5, R6, S13, S35, N1), P1.4 (C1, C4, H10), P1.3 V12, P1.6 I2, P1.1 L5 and A3 (M4, M5). The house format is that of `a2-judge-tests.md`, `a3-auto-flow-tests.md` and `p2.4-tools-permissions-tests.md`. To name realistic test targets I listed the folder names under `crates/*/tests/` (for example `crates/daemon/tests/p2_4/`, `crates/policy/tests/a1/`, `crates/policy/tests/a1_golden/`); I opened no file there. No Rust or TypeScript file was read, no file under `crates/` or `app/src/` was opened, and nothing was built or run.

Paril decided AGY-O1-P1 on 18 Dec (spec at 7d6a302), taking option (a). The cases that depended on it now test the decided text:

- **P1-cap**: the state file is read with a 3 MiB bound (H2) (T-O1-37, 38).
- **P1-crit**: W6 compares `criteria` with CRLF read as LF, so echoing a CRLF `criteria` back with LF is no change (T-O1-48).
- **P1-read**: a `criteria` value read from a CRLF file holds LF (CRLF read as LF) (T-O1-07).

## Conventions used by every case

### Where a case runs

| Tag | Meaning |
| --- | --- |
| **[U]** | Unit test of a pure part: the parser and validator, `validate_repo_glob`, the change lister (H6), the file editor (W6), the new-file renderer, the summary builder (I5), the ipc queue |
| **[P]** | Property test with a fixed seed and case count in CI (2,000 cases per property), more locally |
| **[I]** | Integration: `ProjectConfigBook` on a temporary svapna home, or `TestDaemon` in the test process with a temporary `SVAPNA_HOME`, pipe clients, P1.4's scripted agent transport Tt and the paused clock. **[I-K]** is an [I] case that also runs P1.5's stand-in daemon as a child process killed at a named point, or that needs a process truly inside the agent job |
| **[S]** | Static check over repo files: a `ci.ps1` step, or a test that reads repo files, generated files or the merge base |
| **[R]** | Review item in the O1 PR |

A case's last line, **Runs:**, gives its tags. Daemon cases belong in `crates/daemon/tests/o1/`, book and parser cases in `crates/agent/tests/o1/`, policy cases in `crates/policy/tests/` (A1's golden files untouched), layout and `list_projects` cases in `crates/store/tests/`. Automation picks the files; the cases don't depend on it.

### The $0 rule and the clock

- **No network, no model, no key.** Tt is the only agent transport; no case makes a model call or reads a key or the user's store.
- **The real clock** (test agent, 19 Dec). Neither the 2-second lock retry (P1.2 R6) nor the state file's `at` runs on an injected clock, so FC is the system clock. A lock that must be waited out is let go after 500 ms, a quarter of the window. A lock that must win is held until the call returns, and the call takes between 1.9 and 20 seconds. `at` must lie between the test's clock before and after the call.
- **Labs.** **TR**, the per-test lab, is a new folder of the shared lab root (P1.0 C24.11): under `svapna-lab` in cargo's `CARGO_TARGET_TMPDIR`, or in the system temp folder when that is inside a git working tree, as it is in a normal checkout. T-P1.0-222 refuses a lab root of O1's own (test agent, 19 Dec). No case touches the real svapna home or `%USERPROFILE%`. Cleanup is link-safe and ends only processes the case started.

### The API the cases assume

Names are placeholders; automation maps them to the real ones without changing a case.

- Store (`svapna-store`): `ProjectId::parse(&str)`; `layout::project_config_path(home, &ProjectId)` and `layout::project_config_state_path(home, &ProjectId)` (I4); `list_projects(home) -> (Vec<Project>, Vec<Warning>)`.
- Policy (`svapna-policy`): `validate_repo_glob(&str) -> bool` (Y1).
- Agent (`svapna-agent`, `project_config.rs`): `parse_config(bytes) -> Result<Parsed { config, unknown_keys }, ConfigProblem>`; `list_changes(before: &ProjectConfig, after: &ProjectConfig) -> Vec<ConfigChange>` (H6); `edit_file(old_bytes, &ProjectConfig) -> Vec<u8>` and `render_new(&ProjectConfig) -> Vec<u8>` (W6); `summary(&ProjectConfig, budget_tokens) -> String` (I5); `has_criteria(&ProjectConfig) -> bool` (I2); `ProjectConfigBook::new(home, clock, listener)` with `view`, `get`, `set`, `acknowledge` (I1, P1 to P3); listener events `ConfigChanged { project_id, cause, state, hash }` (I3).
- Protocol (`svapna-protocol`): `ProjectConfig`, `ProjectCheck { name, command, folder, timeoutMinutes }`, `ReviewLevel`, `Escalation`, `ProjectConfigState`, `ProjectConfigStatusParams`, `ConfigChange { field, check?, attribute?, change, before?, after? }`, `ConfigProblem { kind, field? }`, `InvalidParamsReason::{ConfigHeld, ConfigUnreadable, InvalidConfig, HashMismatch, UnknownProject}`, `InvalidParamsData { reason, field? }`, and the cap constants (P6).
- Wire: `projectConfig.get`, `projectConfig.set`, `projectConfig.acknowledge`, `projectConfig.status`.

### Fixtures

- **SH** = `TR\home`, a non-default svapna home. **R** = `TR\repo`, a git repo with one commit; **P** is its project id (a lowercase UUID, with `SH\projects\<P>.json`). **P2**, **P3** are two more registered projects. **CFG** = `SH\projects\<P>.config.toml`, **ST** = `SH\projects\<P>.config.state.json`.
- **DEF**: the default values (C3): `defaultMode ask`, `gateRetries 2`, `escalation ask`, `reviewMinimum auto`, every list empty, `criteria` and `install` empty.
- **FULL**: C2's example file byte for byte (LF, no BOM). **FULL-CRLF**, **FULL-BOM**, **FULL-BOM-CRLF**: the same with CRLF line ends, a UTF-8 BOM, or both. **FULL-INLINE**: FULL with the checks written `test = [{ name = "unit tests", command = "pnpm test", folder = ".", timeoutMinutes = 10 }]` and `constraint = [{ name = "types", command = "pnpm tsc --noEmit" }]`.
- **FULL-NOTED**: FULL-BOM-CRLF plus comments on the `gateRetries` line, inside the `testFiles` array, above each check table and at the end of the file; top-level unknown keys `futureKnob = 3` and table `[extra]` with `a = 1`; and `retries = 1` inside the `unit tests` table.
- **SMALL**, used where an exact change list is asserted:

  ```toml
  v = 1
  gateRetries = 3
  criteria = "Tests pass."
  testFiles = ["tests/**", "spec/**"]
  criticalPaths = ["src/auth/**"]

  [[test]]
  name = "unit"
  command = "pnpm test"

  [[test]]
  name = "e2e"
  command = "pnpm e2e"
  folder = "web"
  timeoutMinutes = 20

  [[constraint]]
  name = "lint"
  command = "pnpm lint"
  ```

- **KFULL**: FULL with every string value replaced by a unique canary of at least 12 characters (`pnpm test-k7q2x9`, `CANARY-CRIT-91b2ff`, `canary-glob-5c1d/**`, `canary-name-e4a7`, and so on). Used by NL.
- **CAP**: one file with every value exactly at its cap: 20 tests and 20 constraints, names of 80 characters (half of them 80 emoji of 4 bytes each, so characters, not bytes, are counted), commands and `install` of 500 characters, `folder` of 260 characters, `timeoutMinutes = 60`, `gateRetries = 10`, `criteria` of 1,000 characters with LF breaks, and each of the four glob lists with 200 entries of 300 characters (about 240 KB in all, under 1 MiB).
- **OUT-EDIT(bytes, opts)**: the test writing CFG as an editor would, with options **keep size**, **restore mtime** (the last-write time set back to its value before the edit), **delete**, **dir** (a directory at the path), **deny-read** (an ACL denying the user read), and **lock(d)** (P1.2's lock helper: an exclusive open held by a child process until FC reads d).
- **A**, **B**, **C**: pipe clients that have completed `daemon.hello`. **WAIT(event)** waits for an event on a client, with a generous bound. **NOEVENT(client)** asserts no `projectConfig.status` reached the client by the time a later sentinel request returned.
- **PROBE**: P2.4's `pipe-probe` test binary, started from a chat's `run_shell`, so it runs inside the agent job.
- **FL**: the recording I3 listener. **DIAG**: the daemon's diagnostics log. **SNAP(path)**: P2.2's recursive snapshot (path, kind, size, SHA-256, last-write time), never following links.
- **Tt**: P1.4's scripted transport. **SYS(n)**: the system instruction of request n, as Tt recorded it. **SLOT(n)**: the project config section of SYS(n), heading included, as P1.4 C1 renders it.
- **H(bytes)**: SHA-256 of the bytes, lowercase hex, computed by the test.

### Seams

The product has no fault seams. Each fault comes from the file system instead (test agent, 19 Dec):

- **SEAM-STATE-FAULT**: the test holds ST open, sharing only reads, so it can't be replaced or removed. The store retries for 2 seconds, then gives up.
- **SEAM-WRITE-FAULT**: for the temporary write, an access entry that denies new files in `SH\projects`. For the rename, CFG held open as ST is above. For a rename and a removal that both fail, an access entry that denies deletes in the folder and in the files made there.
- **SEAM-HOLD-W**: ST held open as above while the call runs. CFG is already renamed and the call waits, still inside the project's lock, until the test lets ST go (in well under 2 seconds).
- **SEAM-HOLD-RR** and **SEAM-HOLD-RN**: CFG held open as above. The re-read works, the temporary file is written, and the rename waits until the test lets CFG go.
- A gate with no time limit under a project's lock: a status listener that waits (T-O1-41's other-project row).
- **SEAM-AVAIL**: not needed. No O1 code reads Auto's availability.
- **SEAM-READ-COUNT**: none. T-O1-22's [R] row covers the bounded read.
- **Kill point** `cfgAfterRename` for [I-K]: a child process running the book's `set`, ended once CFG holds the new bytes while the test holds ST.

### Shared assertions

Every [I] case also checks:

- **NL** (N7, R2): DIAG holds none of the case's names, commands, criteria, globs or unknown-key values. Cases that check it use KFULL or strings of at least 12 characters.
- **NR** (N6, C1): SNAP(R), and SNAP of every clone the case made, are unchanged by O1's operations. No file named like `*.config.toml` or `*.config.state.json` exists outside `SH\projects`.
- **NT** (W2, P1.2 R5): no temporary file is left next to CFG or ST when an operation returns.
- **NW** (N2, N5): every refused `set` or `acknowledge` leaves CFG and ST byte-identical, with the same last-write times.

---

## Paths and layout (C1, I4, P5)

**T-O1-01 Paths come only from a valid project id**
- Verifies: C1, I4, P1.2 D4, P5, O1-A1.
- [U] For P: `project_config_path` is `SH\projects\<P>.config.toml` and `project_config_state_path` is `SH\projects\<P>.config.state.json`, beside `<P>.json`.
- [U] `ProjectId::parse` refuses each of the following, and no path function can be called without a parsed id: an uppercase UUID, a UUID with a trailing space, `..\x`, `a/b`, `con`, the empty string, a UUID followed by `.config`, and a 37-character near-UUID.
- [I] Each refused id, sent to `projectConfig.get`, `set` and `acknowledge`, gets -32602 `unknownProject`. SNAP(SH) is unchanged.
- Runs: [U] + [I].

**T-O1-02 A valid id that names no project**
- Verifies: P5, A3 M5.
- [I] A lowercase UUID with no `projects/<id>.json`, sent to `get`, to `set` with DEF and `baseHash: null`, and to `acknowledge` with `hash: null`: each gets -32602 `unknownProject`. No `<id>.config.toml` or `<id>.config.state.json` is created, and SNAP(SH) is unchanged.
- [I] P2's identity file is deleted while the daemon runs. Then `projectConfig.set` for P2 gets `unknownProject` and writes nothing.
- Runs: [I].

**T-O1-03 `list_projects` skips both files without a warning**
- Verifies: C1, H2, O1-A1.
- [U] `SH\projects` holds `<P>.json`, `<P>.config.toml` (FULL), `<P>.config.state.json`, `<P2>.json`, a `<P2>.config.toml` of garbage bytes, a damaged `<P2>.config.state.json`, and an orphan `<P3>.config.toml` with no `<P3>.json`. `list_projects` returns exactly P and P2, with no warning.
- [U] The same folder without the config files gives the same projects and the same warnings, so the skip changes nothing else.
- Runs: [U].

**T-O1-04 Nothing goes into the repo or a clone, and nothing is read from them**
- Verifies: C1, N6, "Not in O1" (no config file inside the repo).
- [I] R holds `svapna.toml`, `.svapna/config.toml` and `.svapna/project.toml`, each with `gateRetries = 9`. A chat on R has its clone `ready`. Then `get` (defaults), a `set` of FULL, an outside edit, an `acknowledge`, a deletion and an `acknowledge` of it. Every `get` shows DEF or the values written, never 9. NR holds, and SNAP of the clone is unchanged.
- Runs: [I].

---

## Reading the file (C2 to C9)

**T-O1-05 A file with every field reads as written**
- Verifies: C2, C3, I2, O1-A2.
- [U] `parse_config(FULL)` gives `v` 1, `defaultMode ask`, `gateRetries 2`, `escalation ask`, `reviewMinimum auto`, `criteria` `The result does what I asked.` followed by one line break (as TOML defines the multi-line string), the three glob lists in file order, `install`, `copyIgnored [".env"]`, one test `{unit tests, pnpm test, ".", 10}` and one constraint `{types, pnpm tsc --noEmit, ".", 10}`. `unknown_keys` is empty.
- [U] FULL-INLINE gives values equal to FULL's. A file with an inline `test = [...]` and `[[constraint]]` tables also reads.
- [U] Three tests in the file order `c`, `a`, `b` keep that order.
- [I] `projectConfig.get` on CFG = FULL returns those values in `config`. The state is `changedOutside`, because nothing is recorded (T-O1-33).
- Runs: [U] + [I].

**T-O1-06 No file gives the defaults**
- Verifies: C9, H1, H4, P1, P4, I1, O1-A2.
- [I] With no CFG and no ST, `get` returns `config` = DEF and the status `{ state: ok, exists: false, hash: null, file: <absolute CFG path>, unknownKeys: [] }`, with no `changes` and no `problem`. `view` gives `current` = DEF and `acknowledged: null`. No file is created by the read.
- Runs: [I].

**T-O1-07 A BOM and CRLF are accepted**
- Verifies: C2, H1, O1-A2.
- [U] FULL-CRLF, FULL-BOM and FULL-BOM-CRLF each read with values equal to FULL's, `criteria` included: its line breaks read as LF, so the value is `The result does what I asked.\n` in every variant (P1-read; Paril, 18 Dec, AGY-O1-P1).
- [I] The status `hash` for each is H(bytes) of that variant, BOM included, so all four hashes differ.
- Runs: [U] + [I].

**T-O1-08 Missing fields take their defaults; `name` and `command` are required**
- Verifies: C3, P4.
- [U] `v = 1` alone reads as DEF.
- [U] `[[test]]` with only `name` and `command` gets `folder "."` and `timeoutMinutes 10`.
- [U] A check table without `name`, or without `command`, is `invalidValue` with `field` `test[0].name` or `test[0].command`. The same holds in `constraint`, and as `test[1].command` when the second table lacks it.
- Runs: [U].

**T-O1-09 The version field**
- Verifies: C3 (`v`), C8, P4 (non-integer `v` is `version`), O1-A2.
- [U] Each of the following is `unreadable` with `problem { kind: version }` and no `field`: no `v`; `v = 2`; `v = 0`; `v = -1`; `v = "1"`; `v = 1.0`; `v = true`; `v = [1]`.
- [U] A file holding only a comment, and a file holding only `\n`, are `version`, not `empty` (P4: `empty` means no bytes after a BOM).
- Runs: [U].

**T-O1-10 A field of the wrong type**
- Verifies: C3, C8, P4 (`wrongType` and its `field`).

| File content (with `v = 1`) | `field` |
| --- | --- |
| `gateRetries = "2"` | `gateRetries` |
| `gateRetries = 2.0` | `gateRetries` |
| `defaultMode = 1` | `defaultMode` |
| `escalation = false` | `escalation` |
| `reviewMinimum = []` | `reviewMinimum` |
| `criteria = ["x"]` | `criteria` |
| `install = 5` | `install` |
| `testFiles = "tests/**"` | `testFiles` |
| `copyIgnored = ["a", 1]` | `copyIgnored[1]` |
| `test = "pnpm test"` | `test` |
| `test = { name = "a", command = "b" }` (one table, not an array) | `test` |
| `constraint = [1]` | `constraint[0]` |
| `[[test]]` with `name = 5` | `test[0].name` |
| `[[test]]` with `timeoutMinutes = "10"` | `test[0].timeoutMinutes` |
| `[[test]]` with `folder = ["."]` | `test[0].folder` |

- Expected: each row is `unreadable`, `problem { kind: wrongType, field }` as given.
- Runs: [U].

**T-O1-11 Knob values and ranges, at each edge and one past**
- Verifies: C3 (knob rows, `timeoutMinutes`), C8, N2, O1-A2.

| Value | Result |
| --- | --- |
| `gateRetries` 0, 10 | reads |
| `gateRetries` -1, 11 | `invalidValue`, `gateRetries` |
| `timeoutMinutes` 1, 60 | reads |
| `timeoutMinutes` 0, 61, -5 | `invalidValue`, `test[0].timeoutMinutes` |
| `gateRetries = 9223372036854775807` | `invalidValue`, `gateRetries` |
| `gateRetries = 99999999999999999999` (outside TOML's 64-bit range) | `syntax` |
| `defaultMode` `ask`, `acceptEdits`, `auto` | reads (`auto` whatever Auto's availability, O1-Q10) |
| `defaultMode` `Ask`, `auto ` (trailing space), `acceptedits`, `plan`, `""` | `invalidValue`, `defaultMode` |
| `escalation` `ask`, `showPlan` | reads |
| `escalation` `showplan`, `plan` | `invalidValue`, `escalation` |
| `reviewMinimum` `auto`, `approve`, `inspect` | reads |
| `reviewMinimum` `none`, `Approve` | `invalidValue`, `reviewMinimum` |

- Expected: a refused value never reads as its default or its nearest bound (`gateRetries = 11` gives no 10 and no 2): `config` is `null` (N2).
- Runs: [U].

**T-O1-12 Check names**
- Verifies: C3 (check `name`), Z17, C5, P4 (second occurrence for a duplicate), O1-A2.

| `name` | Result |
| --- | --- |
| `a` (1 character); 80 ASCII characters; 80 emoji (320 bytes); `unit tests`; `a\tb` (inner tab) | reads |
| 81 ASCII characters; 81 emoji; `e` plus 80 combining acute accents (81 scalar values) | `invalidValue`, `test[0].name` |
| `""`; `"   "`; `" a"`; `"a "`; `"a\t"`; `"\ta"` | `invalidValue`, `test[0].name` |
| `"a\nb"`; `"a\rb"` | `invalidValue`, `test[0].name` |
| two tests named `unit` | `invalidValue`, `test[1].name` |
| test `unit` and constraint `unit` | `invalidValue`, `constraint[0].name` |
| test `Unit` and constraint `unit`; tests `é` (U+00E9) and `e\u0301` (e and a combining accent) | reads: names are compared exactly, by scalar values, case-sensitively, with no normalisation (Z17) |

- Runs: [U].

**T-O1-13 Check commands and the install command**
- Verifies: C3 (`command`, `install`), C5, O1-A2.

| Value | `command` result | `install` result |
| --- | --- | --- |
| absent | `invalidValue` (required) | reads, no install |
| `""` | `invalidValue` | reads, no install |
| `" "`, `"\t"` | `invalidValue` | `invalidValue`, `install` |
| 1 character; 500 characters; 500 emoji | reads | reads |
| 501 characters | `invalidValue` | `invalidValue`, `install` |
| `" pnpm test "` (outer spaces) | reads, kept as written | reads, kept as written |
| `"pnpm test\nrm -rf x"`; `"a\rb"` | `invalidValue` | `invalidValue`, `install` |
| `"pnpm test # x"`; `"a\tb"`; `"a \"q\" 'p' \\ $X %Y%"` | reads | reads |

- Runs: [U].

**T-O1-14 The check `folder`**
- Verifies: C3 (`folder`), Z1, Z16, O1-A2.

| `folder` | Result |
| --- | --- |
| absent (`.`); `.`; `a` (1 character); `src`; `packages/web`; `packages\\web`; `a b/c`; `.hidden`; `...x/y`; `é/ü`; 260 characters | reads |
| 261 characters | `invalidValue`, `test[0].folder` |
| `""`; `" "`; `" src"`; `"src "` | `invalidValue` |
| `C:\\x`; `C:x`; `a:b`; `src:stream` | `invalidValue` (`:`) |
| `/abs`; `\\abs`; `\\\\server\\share`; `//server/share` | `invalidValue` |
| `..`; `..\\x`; `a/../b`; `a\\..\\b` | `invalidValue` |
| `".. "`; `"a."`; `"a /b"`; `"a./b"`; `"a\\b."` | `invalidValue` (component ends in a dot or space) |
| `a//b`; `a\\\\b`; `a/`; `a\\` | `invalidValue` (empty component) |
| `./src`; `src/.`; `a/./b` | `invalidValue` (only a folder that is exactly `.` may be `.`, Z16) |
| `"a\nb"`; `"a\u0007b"` | `invalidValue` |

- Expected: whether the folder exists is never checked here (O3's job): `does-not-exist` reads.
- Runs: [U].

**T-O1-15 `criteria`**
- Verifies: C3 (`criteria`), C5, Z11, Z19, I2, Q12, O1-A2.

| `criteria` | Result |
| --- | --- |
| absent; `""` | reads; `has_criteria` false |
| `"  \n\t "` | reads; `has_criteria` false |
| 1,000 characters with LF breaks; 1,000 emoji; `"a\r\nb"` (escaped CRLF); a tab | reads; `has_criteria` true |
| 1,001 characters | `invalidValue`, `criteria` |
| `"a\rb"` (lone CR) | `invalidValue`, `criteria` |
| `"a\u0000b"`; `"a\u001bb"`; `"a\u007fb"`; `"a\u0085b"` | `invalidValue`, `criteria` |
| `"a\u202eb\u200b"` (bidi and zero-width) | reads, kept as written |

- [U] Each line break counts as one character toward the 1,000, whatever the file's line ends and whatever the TOML library returns (Z19). In an LF file and in a CRLF file, a multi-line `criteria` of 999 other characters plus one line break reads, and one of 1,000 other characters plus one line break is `invalidValue` `criteria`. The same holds for a basic string with an escaped `\r\n`: 999 plus `\r\n` reads.
- Runs: [U].

**T-O1-16 Check counts, at 20 and 21**
- Verifies: C3 (`test`, `constraint`), O1-Q2, O1-A2.
- [U] 20 tests and 20 constraints with 40 unique names read. 21 tests is `invalidValue` with `field` `test`. 21 constraints is `invalidValue` with `field` `constraint`. The same holds for inline arrays.
- Runs: [U].

**T-O1-17 Glob lists: entry length, list length, whitespace**
- Verifies: C4, O1-Q2, O1-A2.
- [U] For each of `testFiles`, `checkConfig`, `criticalPaths` and `copyIgnored`:
  - entries of 1 and 300 characters, and lists of 0 and 200 entries, read;
  - an entry of 301 characters at index 3 is `invalidValue` with `field` `<list>[3]`;
  - a list of 201 entries is `invalidValue` with `field` `<list>` (the bare name);
  - `""`, `" "`, `" tests/**"` and `"tests/** "` are `invalidValue`, each with its index.
- Runs: [U].

**T-O1-18 Glob forms in the file**
- Verifies: C4, S22, Z2, O1-A2.
- [U] Each entry below, alone in `criticalPaths` at index 0 (and once each in the other three lists), gives the result shown:

| Entry | Result |
| --- | --- |
| `tests/**`, `**/*_test.go`, `.github/workflows/**`, `src\auth\**`, `[ab].txt`, `é/**`, `a` | reads |
| `/jest.config.js` (root-anchored; the reviewer's rejected item) | reads |
| `~name/x`, `a~b` (ordinary names; the reviewer's rejected item) | reads |
| `!src/**` | `invalidValue` |
| `src/[a` (unclosed `[`) | `invalidValue` |
| `..`, `a/../b`, `a\..\b`, `../x` | `invalidValue` |
| `~`, `~/x`, `~\x` | `invalidValue` |
| `C:/x`, `C:\x`, `c:`, `C:foo`, `a:b` | `invalidValue` |
| `\\server\share`, `//server/share` | `invalidValue` |
| `/`, `\`, `/.` | `invalidValue` |
| `a//b`, `a\\b` (empty segment) | `invalidValue` |
| `a\u0007b` (control character) | `invalidValue` |

- Expected: `field` is `criticalPaths[0]` (or `<list>[0]`) for every refused row.
- Runs: [U].

**T-O1-19 `validate_repo_glob` by itself**
- Verifies: Y1, Y2 (its unit tests), C4, C5, Z2, O1-A7.
- [U] `validate_repo_glob` returns true for every "reads" row of T-O1-18 and false for every refused row. It is also false for `""`, `" "`, `" a"`, `"a "`, `"a\\..\\b"` and `"a\\\\b"`.
- [U] Control characters (C5; Fable, 19 Dec, O4 Q4): false for `a` and `b` around each of U+0000, U+0007, U+000A, U+001B, U+007F, U+0085 and U+009F. True for `a` and `b` around a tab, U+202E or U+200B.
- [P] For any generated string: if it contains `:` or a control character other than tab, or begins with `~/`, `~\`, `\\` or `//`, or is exactly `~`, or has a `..` component or an empty component when split on both `/` and `\`, the result is false.
- [S] `validate_repo_glob(&str) -> bool` is public in `svapna-policy`. It reuses `glob.rs`, and `crates/policy/Cargo.toml` gains no dependency.
- Automated in O4's target `o4` (`crates/policy/tests/o4/`), since O4 merged first: the control characters in T-O4-05 and T-O4-06, and the function by itself in T-O4-55.
- Runs: [U] + [P] + [S].

**T-O1-20 Control characters in every field**
- Verifies: C5, Z11, Z20, O1-A2.
- [U] Each of U+0000, U+0001, U+0007, U+001B, U+007F, U+0080, U+0085 and U+009F, written as a TOML `\u` escape, makes the file `invalidValue` in each of: a check `name`, `command` and `folder`, `install`, `criteria`, and an entry of each glob list, with that field.
- [U] A tab inside `command`, `install`, `criteria` and inside a `name` (not at its ends) reads. A raw tab in a glob reads or fails only by T-O1-18's rules.
- [U] U+202E, U+2066, U+200B and U+FEFF inside `name`, `command`, `criteria` and a glob read, and the values hold them unchanged (they are escaped where shown, P2.6, which is O9's job).
- [U] C5 covers C3's fields only (Z20). A control character in an unknown key's value (`futureKnob = "a\u0007b"`) and in an unknown key's name (`"a\u0007b" = 1`) both read, and the key is listed with its name as written (escaping it on screen is O9 E1).
- Runs: [U].

**T-O1-21 Which problem is named first**
- Verifies: P4 (problem order), Z10, Z18, O1-Q9.

| File | `problem` |
| --- | --- |
| a directory at CFG | `io` |
| a lock held past 2 s on a file that is also 2 MiB | `locked` |
| 1 MiB + 1 byte, not UTF-8 | `tooLarge` |
| not UTF-8, and bad TOML | `notUtf8` |
| a BOM only | `empty` |
| bad TOML, with `v = 2` before the error | `syntax` |
| `v = 2` and `gateRetries = 11` | `version` |
| `gateRetries = 11` and `reviewMinimum = 5` | `invalidValue`, `gateRetries` |
| `reviewMinimum = 5` and `test[0].command` missing | `invalidValue`, `test[0].command` |
| `testFiles = [""]` and `criteria` with a lone CR | `invalidValue`, `criteria` |
| 21 tests, the third with a 501-character command | `invalidValue`, `test` (the count first, Z18) |
| `test[0].timeoutMinutes = 0` and `test[1].name = ""` | `invalidValue`, `test[0].timeoutMinutes` (each test in turn, Z18) |
| `test[0].folder = ".."` and `test[0].command` of 501 characters | `invalidValue`, `test[0].command` (attributes as name, command, folder, timeoutMinutes, Z18) |
| tests `a`, `b`, `a`, with `test[2].timeoutMinutes = 0` | `invalidValue`, `test[2].name` (the duplicate, at the second occurrence's `name`, Z18) |
| `constraint[0].name = ""` and `test[3].folder = ".."` | `invalidValue`, `test[3].folder` |

- Runs: [U] + [I] (first three rows).

**T-O1-22 The 1 MiB cap and the bounded read**
- Verifies: C8 (size, bounded read), H1, Z10, O1-A2.
- [I] A valid file of exactly 1,048,576 bytes (FULL padded with comment lines) reads, and `hash` is H(bytes).
- [I] 1,048,577 bytes is `unreadable` with `tooLarge`, `hash: null`, `exists: true`, `unknownKeys: []`, and `get` returns `config: null`.
- [I] A 64 MiB file (and a sparse file of 4 GiB) is `tooLarge`. The sparse file answers `tooLarge` like the others, which an unbounded read of 4 GiB would not.
- [R] The reader uses `take(1 MiB + 1)` or an equal bound, never `read_to_end` on the file unbounded.
- Runs: [I] + [R].

**T-O1-23 Not UTF-8, empty, bad TOML**
- Verifies: C8, P4, H1, O1-A2.

| Bytes | `problem` | `hash` |
| --- | --- | --- |
| FULL with one `0xFF` byte in a comment | `notUtf8` | H(bytes) |
| FULL saved as UTF-16LE with a BOM | `notUtf8` | H(bytes) |
| overlong `C0 AF`; an encoded surrogate `ED A0 80` | `notUtf8` | H(bytes) |
| 0 bytes | `empty` | H of the empty input |
| `EF BB BF` only | `empty` | H(bytes) |
| `v = 1\ncriteria = "x` | `syntax` | H(bytes) |
| `v = 1\nv = 1` (duplicate key) | `syntax` | H(bytes) |
| a check table with `name` given twice | `syntax` | H(bytes) |
| `test = []` followed by `[[test]]` | `syntax` | H(bytes) |

- Expected: each is `unreadable` with `exists: true`, no `field`, and `unknownKeys: []`.
- Runs: [U] + [I].

**T-O1-24 A lock held past 2 seconds**
- Verifies: C8 (locked), P1.2 R6, H1, H3, Z10, O1-A2.
- [I] CFG = FULL is acknowledged (`ok`). Then OUT-EDIT lock(0.5 s): `get` waits and returns `ok` with the same hash.
- [I] OUT-EDIT lock held until `get` returns: after 2 s it gives `unreadable`, `locked`, `hash: null`, `exists: true`, and one status goes to A. Once the lock is gone, the next `view` re-reads (a cached `unreadable` is always re-read, H3) and gives `ok` with the acknowledged hash, sending one status.
- Runs: [I].

**T-O1-25 Other I/O errors**
- Verifies: C8 (`io`), P4, Z10, O1-A2.
- [I] OUT-EDIT dir gives `unreadable` with `io`, `exists: true`, `hash: null`, `config: null`.
- [I] OUT-EDIT deny-read gives the same.
- [I] Removing the directory makes the next `view` see "no file". With a recorded hash that is `changedOutside` (T-O1-39); with none, `ok`.
- Runs: [I].

**T-O1-26 Unknown keys are ignored and listed**
- Verifies: C6, C7, P4 (`unknownKeys`), O1-Q9, O1-A2.
- [U] FULL-NOTED reads with FULL's values, and `unknown_keys` is `["extra", "futureKnob", "test[0].retries"]`, sorted.
- [U] Unknown keys inside `[[constraint]]` (second table) are listed as `constraint[1].<key>`, and a sub-table inside a check (`[test.env]` under the first test) as `test[0].env`. A nested unknown table `[extra.sub]` is listed once, as `extra`.
- [U] C7's left-out names are plain unknown keys, listed and with no effect: `isolation`, `testWriter`, `planReview`, `completionJudge`, `judge`, `preferences`, `memorySeeds`, `shell`, `runWithoutAsking`, `installTimeoutMinutes`, `defaultCriterion`. Values of any type, including mixed arrays and invalid-looking strings, never make the file unreadable.
- [U] 100 unknown keys give 100 entries. 150 give the first 100 in sorted order.
- [I] The status carries the same list. While the file is `unreadable`, `unknownKeys` is `[]`.
- Runs: [U] + [I].

**T-O1-27 Every value at its cap, and every minimum, reads**
- Verifies: C3, C4, O1-A2 ("each value exactly at its cap reads").
- [U] CAP reads with every value as written.
- [U] A file with `gateRetries = 0`, `timeoutMinutes = 1`, 1-character names, commands, folder, globs and install reads.
- [I] `set` of CAP's values on a missing file succeeds, and `get` returns them unchanged.
- Runs: [U] + [I].

**T-O1-28 An invalid file never falls back**
- Verifies: C8, N2, H5 (the state given to readers), O1-Q3.
- [I] For each unreadable file in T-O1-09 to T-O1-25: `get` returns `config: null`, `view` returns `current: null`, and with a recorded acknowledgement `acknowledged` still holds the recorded values, never DEF.
- [P] Take a valid generated config, break exactly one field so it fails its C3 to C5 rule, and render it: the file is `unreadable` and `config` is `null`. It is never a config with that field at its default or clamped.
- Runs: [I] + [P].

---

## Hash and state (H)

**T-O1-29 The hash**
- Verifies: H1, Z10, P2.4 R6.
- [I] For FULL, FULL-BOM-CRLF, a `syntax` file and an `empty` 0-byte file, the status `hash` is H(bytes as on disk), lowercase hex of 64 characters.
- [I] `hash` is `null` with no file, and for `tooLarge`, `locked` and `io`.
- Runs: [I].

**T-O1-30 A first file with nothing recorded**
- Verifies: H4, H6 (compared with the defaults), Z3, O1-A3.
- [I] No ST. CFG = SMALL. `get` gives `changedOutside`, `exists: true`, `hash` H(SMALL), and `changes` exactly, in this order:
  1. `{test, unit, command, added, after "pnpm test"}`, `{test, unit, folder, added, after "."}`, `{test, unit, timeoutMinutes, added, after "10"}`
  2. `{test, e2e, command, added, after "pnpm e2e"}`, `{test, e2e, folder, added, after "web"}`, `{test, e2e, timeoutMinutes, added, after "20"}`
  3. `{constraint, lint, command, added, after "pnpm lint"}`, `{constraint, lint, folder, added, after "."}`, `{constraint, lint, timeoutMinutes, added, after "10"}`
  4. `{criteria, changed, before "", after "Tests pass."}`
  5. `{testFiles, added, after "spec/**"}`, `{testFiles, added, after "tests/**"}`
  6. `{criticalPaths, added, after "src/auth/**"}`
  7. `{gateRetries, changed, before "2", after "3"}`
- Expected: knob, `criteria` and glob entries have no `check` or `attribute`. Every `before` and `after` is a string.
- Runs: [I] + [U] (`list_changes(DEF, SMALL)` gives the same list).

**T-O1-31 Knob, `criteria` and `install` changes**
- Verifies: H6 (first bullet), O1-Q5, O1-A3.
- [U] `list_changes(SMALL, SMALL')` where SMALL' sets `defaultMode = "auto"`, `gateRetries = 0`, `escalation = "showPlan"`, `reviewMinimum = "inspect"`, `install = "pnpm i"` and `criteria = "Tests pass and docs build."` gives one `changed` per field, with both values, in C3's order: `criteria`, `install`, `defaultMode`, `gateRetries`, `escalation`, `reviewMinimum`.
- [U] `criteria` is compared after CRLF becomes LF and the ends are trimmed, and shown that way: `"  Tests pass.\r\n"` against `"Tests pass."` is no change. `"a\r\nb"` against `"a\nb  "` is no change. `"a\nb"` against `"a\n\nb"` is `changed`, before `"a\nb"`, after `"a\n\nb"`.
- [U] Writing a default out explicitly is no change: SMALL against SMALL plus `defaultMode = "ask"`, `escalation = "ask"` and `install = ""`.
- Runs: [U].

**T-O1-32 Glob and check changes**
- Verifies: H6 (glob and check bullets, added and removed checks), Z3, Z14, Z15, Z17, O1-A3.
- [U] Globs: reordering `testFiles` is no change. Adding `b/**` and `a/**` and removing `spec/**` gives `added a/**`, `added b/**`, `removed spec/**`, sorted within the field.
- [U] Checks, from SMALL:
  - `e2e`'s command changed: one `{test, e2e, command, changed, before "pnpm e2e", after "pnpm e2e --ci"}`.
  - `e2e`'s folder and timeout changed: two entries, `folder` then `timeoutMinutes`.
  - `unit` given an explicit `folder = "."` and `timeoutMinutes = 10`: no change.
  - `lint` removed: three `removed` entries with `before` `"pnpm lint"`, `"."`, `"10"`.
  - `unit` renamed `unit-fast`: `unit`'s three `removed` and `unit-fast`'s three `added`.
  - `lint` moved from `constraint` to `test`: three `removed` under `constraint` and three `added` under `test`.
  - `unit` renamed `Unit`: a removal and an addition, as names are compared case-sensitively (Z17).
  - `unit` and `e2e` swapped: exactly one `{field: test, attribute: order, change: changed, before: "unit\ne2e", after: "e2e\nunit"}` with no `check`: names joined by one LF, in run order (Z14).
  - `order` is judged over the checks in both lists only (Z15): tests `a`, `b` becoming `a`, `c`, `b` give `c`'s three `added` and no `order`. Tests `a`, `b`, `c` becoming `c`, `a` give `b`'s three `removed`, then `order` with before `"a\nc"` and after `"c\na"`.
- Runs: [U].

**T-O1-33 Edits that change no value**
- Verifies: H6 (last paragraph), H4, O1-A3.
- [I] CFG = FULL-NOTED, acknowledged. Each of these outside edits gives `changedOutside` with `changes: []` and the new hash: a comment changed; a blank line added; `futureKnob` changed to 4; `test[0].retries` removed; the whole file converted from CRLF to LF; the BOM removed; `criteria`'s line breaks changed from LF to CRLF; trailing spaces added at the end of `criteria`'s text; `testFiles` reordered; `folder = "."` added to `types`.
- Runs: [I].

**T-O1-34 The order of a mixed change list**
- Verifies: Z3, Z14, Z15, H6, P6.
- [U] From SMALL to NEW, where NEW has tests `e2e` (command `pnpm e2e --ci`), `unit` and a new `smoke` (`pnpm smoke`), in that order; constraint `types` (`pnpm tsc`) in place of `lint`; `criteria` `Tests and lint pass.`; `testFiles` `["B/**", "a/**", "tests/**"]`; `copyIgnored [".env"]`; and `reviewMinimum = "approve"`. `list_changes(SMALL, NEW)` is exactly, in this order (Z3, Z15):
  1. `{test, e2e, command, changed, "pnpm e2e", "pnpm e2e --ci"}`
  2. `{test, smoke, command, added, after "pnpm smoke"}`, then `folder` `"."`, then `timeoutMinutes` `"10"`
  3. `{test, order, changed, before "unit\ne2e", after "e2e\nunit"}`
  4. `{constraint, types, command, added, after "pnpm tsc"}`, `folder` `"."`, `timeoutMinutes` `"10"`
  5. `{constraint, lint, command, removed, before "pnpm lint"}`, `folder` `"."`, `timeoutMinutes` `"10"`
  6. `{criteria, changed, "Tests pass.", "Tests and lint pass."}`
  7. `{testFiles, added, after "B/**"}`, `{testFiles, added, after "a/**"}`, `{testFiles, removed, before "spec/**"}` (sorted by glob text in scalar-value order, so `B` comes before `a`)
  8. `{copyIgnored, added, after ".env"}`
  9. `{reviewMinimum, changed, "auto", "approve"}`
- Runs: [U].

**T-O1-35 A deleted file with a recorded hash**
- Verifies: H4, H6 (deleted file), H1, O1-A3.
- [I] SMALL is acknowledged, then OUT-EDIT delete. `get` gives `changedOutside`, `exists: false`, `hash: null`, and `config` = DEF. `changes` is, in this order: `unit`'s three `removed`, then `e2e`'s three (the recorded content's order, Z15), each with its `before` value; `lint`'s three under `constraint`; `criteria` changed to `""`; `removed` `spec/**` then `tests/**`; `removed` `src/auth/**`; and `gateRetries` changed from `"3"` to `"2"`.
- [I] `view` gives `current` = DEF and `acknowledged` = SMALL.
- Runs: [I].

**T-O1-36 `unreadable` wins, and a fixed file is `ok` only with the recorded hash**
- Verifies: H4, P2.4 R5, O1-A3.
- [I] SMALL is acknowledged, then OUT-EDIT `gateRetries = 11`: `unreadable`, `invalidValue` `gateRetries`, with no `changes`.
- [I] With no ST, a bad-TOML CFG is `unreadable`, not `changedOutside`.
- [I] SMALL's exact bytes restored: `ok`. SMALL with one comment added: `changedOutside` with `changes: []`.
- Runs: [I].

**T-O1-37 A state file that counts as nothing recorded**
- Verifies: H2, Z6, Z23, P2.4 R6, O1-A3.
- [I] CFG = FULL. ST is seeded before start with each row below. After start, `get` gives `changedOutside` with FULL's changes against DEF (as if no ST), and `view` gives `acknowledged: null`. With no CFG instead, each row gives `ok`, `exists: false`.

| ST |
| --- |
| missing |
| not JSON; empty; `null` |
| `v: 2`; `v: "1"`; `v` missing; `v: 1.0` |
| `hash: null` with a valid `text`; `text: null` with a valid `hash` |
| a `text` that does not hash to `hash` (one byte changed) |
| `hash` as the right digest in uppercase hex (Z23) |
| `at` missing; `at: 5`; `at: null` (Z23) |
| a `text` of 1 MiB + 1 character whose hash matches |
| a `text` with bad TOML whose hash matches |
| a `text` with `gateRetries = 11` whose hash matches (fails C3) |
| a `text` with no `v` whose hash matches |
| a file of 3 MiB + 1 byte, otherwise valid (P1-cap; Paril, 18 Dec, AGY-O1-P1) |

- [I] A valid ST of 2.5 MiB gives `ok`, as does one of exactly 3 MiB (P1-cap). Both are padded with spaces after the JSON: the escaping svapna writes at most doubles a 1 MiB `text`, so it can't reach 2.5 MiB (test agent, 19 Dec). An ST whose `text` is written all in `\u` escapes also gives `ok`.
- [I] The controls give `ok`: ST `{ v: 1, hash: H(FULL), text: FULL, at: "2026-12-18T09:00:00Z" }`; the same with `at: "not a time"` (its format is not checked); the same with an extra key `note: 1` (ignored) (Z23).
- A state file that is there but can't be opened is not nothing recorded: T-O1-94.
- Runs: [I].

**T-O1-38 A large config's state file across a restart**
- Verifies: H2 (the 3 MiB bound), AGY-O1-P1 (Paril, 18 Dec), W2.
- [I] CFG is a valid file of just under 1 MiB, almost all of it one comment line of `"` and `\` characters, so the JSON-escaped `text` in ST is over 2 MiB and under 3 MiB. `set` writes it (status `ok`), and ST is over 2 MiB. After a daemon restart the project is `ok`, with no status at first load, and `view` gives `acknowledged` equal to `current`.
- Runs: [I].

**T-O1-39 The state file is read once and kept in memory**
- Verifies: H2 ("keeps it in memory"), architecture section 8 (same-user risk), H4.
- [I] SMALL is acknowledged, then an outside edit gives `changedOutside`. While the daemon runs, the test rewrites ST to record the edited file's hash and text: `get` still gives `changedOutside`.
- [I] After a restart, the rewritten ST is read and the project is `ok`. That is the accepted same-user risk, pinned so a change to it is seen.
- Runs: [I].

**T-O1-40 When the daemon re-reads, without a watcher**
- Verifies: H3, P1, O1-A3.
- [I] FULL is acknowledged and `view` has loaded it. Then:
  - an outside edit that changes the size: the next `view` gives `changedOutside`, with one status and one FL `read`;
  - an outside edit with **keep size** and a different modification time: the next `view` notices it;
  - an outside edit with **keep size** and **restore mtime**: the next `view` still gives `ok` with the old hash (the stale cache is allowed, per the rejected item), but `projectConfig.get` gives `changedOutside` with the new hash and sends a status.
- [I] A cached `unreadable` file is fixed with **keep size** and **restore mtime**: the next `view` re-reads and gives the right state.
- [S] No file watcher is registered for `SH\projects` (no `notify` dependency or `ReadDirectoryChangesW` use added by O1).
- Runs: [I] + [S].

**T-O1-41 One lock per project**
- Verifies: H8, Z4, O1-A5.
- [I] SEAM-HOLD-W closed inside A's `set` (the config already renamed). Meanwhile B's `get`, B's `acknowledge`, a `view` from a book reader and C's `set` on P each wait. None returns, and no `projectConfig.status` with `changedOutside` for the new hash goes out. Opening the gate: `set` returns, the state is `ok` with the new hash, and the waiting calls return in turn and see `ok`.
- [I] The same with the gate inside `acknowledge` (between its re-read and the state update): a concurrent `view` sees either the old state or `ok`, never a mix.
- [I] With the gate closed for P, a `get` and a `set` on P2 return at once.
- Runs: [I].

**T-O1-42 The re-reads in `set` and `acknowledge` always hash the bytes**
- Verifies: H8, W2, P3, Z4.
- [I] FULL is acknowledged with hash H0, and `view` has cached it. OUT-EDIT changes one character with **keep size** and **restore mtime**. `set` with `baseHash` H0 and new values fails with `configHeld`, writes nothing, and sends one status `changedOutside` with the new hash.
- [I] The same edit, then `acknowledge` with H0: `hashMismatch`, nothing recorded, one status.
- Runs: [I].

---

## Writes (W)

**T-O1-43 Only the app's pipe writes the file**
- Verifies: W1, P2.4 C1, C2, N1.
- [I-K] PROBE runs from a chat's `run_shell` (inside the agent job), connects with the token read from disk and sends `daemon.hello` then `projectConfig.set`. The daemon answers -32004 with a null id and closes before reading the request. CFG is unchanged, and no status goes out.
- [S] The only call to the config writer outside tests is from the `projectConfig.set` handler. The only writes to ST are from `set` and `acknowledge`.
- Runs: [I-K] + [S].

**T-O1-44 A round trip keeps the user's bytes**
- Verifies: W2, W6 (first two bullets), C6, P1.2 S13, O1-A5.
- [I] CFG = FULL-NOTED, acknowledged. `set` changes only `gateRetries` to 4. The new file equals the old byte for byte, except that the `gateRetries` value is now `4`. Its comment stays on its line, CRLF line ends stay, the BOM stays, `futureKnob`, `[extra]` and `test[0].retries` stay, and every untouched line keeps its bytes.
- [I] The result's hash is returned, ST holds the new hash and text, and the state is `ok`.
- [I] SEAM-HOLD-RN closed (the temporary file flushed, not yet renamed): CFG read directly still has the old bytes. A `get` from B waits for the lock (H8) and then returns the new hash. NT holds after.
- Runs: [I].

**T-O1-45 How each kind of field is edited**
- Verifies: W6, P1.2 S35, Z17, Z26, O1-A5.
- [U] From FULL-NOTED, `edit_file` with:
  - the same values: the output equals the input byte for byte;
  - `install` changed: replaced in place, its line's comment kept;
  - `escalation` unchanged and absent from the file: still absent;
  - `copyIgnored` absent before and set to `[".env", ".env.local"]`: one new line after the last top-level key and before the first table, and the file still parses;
  - `testFiles` changed: written as one new array, the comment inside the old array gone, other comments kept;
  - `unit tests` kept, with its command changed: its table keeps its comments and `retries = 1`;
  - checks sent in a new order: tables follow the order sent, each with its comments;
  - `types` removed: its table and the comment above it are gone;
  - `unit tests` renamed `unit`: the old table (with `retries`) goes, and a new table without `retries` is added;
  - `unit tests` renamed `Unit Tests`: the same, since names match case-sensitively (Z17).
- [U] Where a key the file lacked goes (Z26):
  - FULL-NOTED with `defaultMode` and `escalation` removed, set to `acceptEdits` and `showPlan`: two new lines, `defaultMode` then `escalation` (C2's order), on their own lines after the last top-level key line (`copyIgnored`) and before the first table header;
  - a file `v = 1` then `[[test]]` tables, given `copyIgnored`, `install` and `defaultMode`: three lines after `v = 1`, in the order `defaultMode`, `install`, `copyIgnored`;
  - a file whose last top-level key is a multi-line `criteria`: the new line goes after its closing `"""`;
  - a BOM and a leading comment block, then `v = 1`: the new line goes after `v = 1`, and the BOM and the comments stay first;
  - `edit_file` called by itself on a document with no top-level key (a BOM, a comment block, then `[[test]]`; not a readable config, since it lacks `v`): the new line goes after the BOM and the comment block, before `[[test]]`.
  Each output parses.
- [U] From FULL-INLINE plus an unknown key `x = 1` in the inline test: the same values keep the inline bytes. A second test added rewrites the `test` list as `[[test]]` tables, keeping `x = 1` in the kept check's table, while the unchanged inline `constraint` list keeps its bytes.
- [U] Removing the last test and the last constraint leaves `test = []` and `constraint = []`.
- [U] A file `v = 1` with no line break, `gateRetries` set to 3: the new line uses LF.
- [P] For generated valid files (comments, unknown keys, CRLF or LF, BOM or none, inline or table checks) and generated valid target values, `parse_config(edit_file(file, values))` gives exactly `values`, its unknown keys are the input's (minus those in removed checks), and it has the input's line-end style.
- Runs: [U] + [P].

**T-O1-46 A new file, golden bytes**
- Verifies: W6 (new file), C2, Z12, Z27, O1-Q8, O1-A5.
- [U] `render_new(DEF)` has C2's key order and C2's blank line between groups (Z27), LF only, no BOM, no comment, ending in one LF:

  ```toml
  v = 1

  defaultMode = "ask"
  gateRetries = 2
  escalation = "ask"
  reviewMinimum = "auto"

  criteria = ""

  testFiles = []
  checkConfig = []
  criticalPaths = []

  install = ""
  copyIgnored = []

  test = []
  constraint = []
  ```

  It re-parses to DEF with no unknown keys. PR1's golden file pins the exact bytes (Z27). C2's example has no `test = []` line, so where the empty check lists sit is the golden file's, and a difference only there is not a failure of this case.
- [U] `criteria` with no line break is a one-line basic string (`criteria = "Tests pass."`). With a line break it is a multi-line basic string (`criteria = """` ...), and it re-parses to the same value (Z27).
- [U] `render_new` of FULL's values keeps the same order and groups, then FULL's `[[test]]` and `[[constraint]]` tables, every check attribute present (`folder`, `timeoutMinutes`). Re-parsing gives FULL's values, and the bytes are pinned by PR1's golden file.
- Runs: [U].

**T-O1-47 O7's Skip writes a file even when every value is a default**
- Verifies: W6 (no file), O1-Q8, O1-A5.
- [I] No CFG. `set { baseHash: null, config: DEF }` writes CFG with T-O1-46's bytes and returns `{ hash: H(those bytes) }`. A status `{ ok, exists: true, hash }` goes to A and B, FL gets one `set`, and ST holds the hash and text.
- [I] The same `set` again with `baseHash` the new hash writes nothing (T-O1-48).
- Runs: [I].

**T-O1-48 A `set` that changes nothing on an existing file**
- Verifies: W6 (no-op; `criteria` compared with CRLF read as LF), Z7, AGY-O1-P1, O1-A5, O1-A9.
- [I] FULL-NOTED is acknowledged with hash H. `set { baseHash: H, config: <current values> }` returns `{ hash: H }`. CFG's bytes and last-write time are unchanged, ST is unchanged, no status reaches A or B (NOEVENT), and FL records nothing.
- [I] The same with values that differ only by explicit defaults (`folder: "."`) also writes nothing.
- [I] (P1-crit; Paril, 18 Dec, AGY-O1-P1) CFG is a CRLF file with a multi-line `criteria`. The app echoes the values with `criteria` holding LF: the `set` writes nothing (bytes and last-write time unchanged), sends no status and fires no I3. A `set` that changes a word of `criteria` writes it, and the file's other lines keep their CRLF bytes.
- Runs: [I].

**T-O1-49 Values are checked before anything is written**
- Verifies: W5, P2 (values second), N2, O1-Q9, O1-A5.
- [I] With CFG = FULL acknowledged, one `set` per broken rule from T-O1-10 to T-O1-20, sent as `config` values: each fails with -32602 `invalidConfig` and `data.field` named as in those cases (`test[1].name` for a duplicate, `testFiles` for 201 entries, `criteria` for 1,001 characters). NW holds and no status goes out.
- [I] Two failing fields give the first in C3's order (rows of T-O1-21).
- [I] Over-cap values are refused, never cut or clamped: `gateRetries 11` is not stored as 10, an 81-character name is not stored as 80 characters, and 201 globs are not stored as 200.
- [I] `defaultMode: "auto"` is accepted with the project's Auto notice never acknowledged and with Auto unavailable (SEAM-AVAIL `release`, `AUTO_RELEASED` false): written and `ok`.
- Runs: [I].

**T-O1-50 The rendered file is capped at 1 MiB**
- Verifies: W5 (Z5), C8.
- [I] CFG, acknowledged, holds valid values and a comment block that brings it within 2,000 bytes of 1 MiB. A `set` adding glob entries so the rendered file is exactly 1,048,576 bytes succeeds, and the next `get` reads it (`ok`). A `set` one byte bigger fails with `invalidConfig` and no `field`. NW holds.
- Runs: [I].

**T-O1-51 No writes while held**
- Verifies: W3, P2 (order), O1-Q7, O1-A5.
- [I] `changedOutside` already known (status already sent): `set` with the current hash as `baseHash` gets `configHeld`. NW holds and no new status goes out.
- [I] `unreadable` (bad TOML; then locked past 2 s; then a directory at the path): `set` gets `configUnreadable`. NW holds.
- [I] The state in memory is `ok`, then an outside edit (keep size, restore mtime) that the next `set` finds: `configHeld` and exactly one status `changedOutside`.
- [I] Order: invalid values while held give `invalidConfig`. An unknown project with invalid values gives `unknownProject`. A held state with a stale `baseHash` gives `configHeld`, not `hashMismatch`.
- Runs: [I].

**T-O1-52 Stale `baseHash`**
- Verifies: W4, N5, O1-Q7, O1-A5.
- [I] A and B both `get` hash H0. A's `set` writes H1. B's `set` with `baseHash` H0 gets `hashMismatch`, and CFG keeps A's bytes.
- [I] `baseHash: null` with a file present, and `baseHash` some hash with no file, each get `hashMismatch`.
- [I] A stale `baseHash` with no change found by the re-read sends no status. NW holds in every row.
- Runs: [I].

**T-O1-53 Two sets at once are serialised**
- Verifies: W2 ("serialised per project"), H8, O1-A5.
- [I] SEAM-HOLD-RR closed after A's re-read. B's `set` (same `baseHash` H0, other values) is sent and waits. Opening it: A writes H1. B then re-reads, finds H1, and gets `hashMismatch`. CFG holds A's values.
- [P] 50 rounds of two concurrent `set`s with the same `baseHash`: exactly one succeeds each round, and the file always parses to the winner's values.
- Runs: [I] + [P].

**T-O1-54 The state file can't be written after a set**
- Verifies: W2 (failed state write), O1-A5.
- [I] SMALL is acknowledged. SEAM-STATE-FAULT is on. `set` of FULL's values returns `{ hash: H(new) }`. The status is `ok` with the new hash, and DIAG has one warning naming the project id (no content). ST still holds SMALL.
- [I] After a restart, the project is `changedOutside` with SMALL-to-FULL changes, failing safe. `acknowledge` with the new hash clears it.
- Runs: [I].

**T-O1-55 A crash between the rename and the state write**
- Verifies: W2, P1.2 R5, the restart path.
- [I-K] A child process is killed at `cfgAfterRename` during a `set` from SMALL to FULL. On restart (a new book), CFG holds FULL's bytes, ST still holds SMALL, and the first `get` gives `changedOutside` with SMALL-to-FULL changes. FL fires `read` and a status goes out on that first load (Z8). ST's own temporary file may remain, as the kill comes while it waits to be renamed. It is ignored (Z24), and the next `acknowledge` and `set` work.
- Runs: [I-K].

**T-O1-56 A failed write leaves the old file**
- Verifies: P5 (-32603), P1.2 R5, Z24.
- [I] SEAM-WRITE-FAULT on the temporary write, then on the rename: each `set` gets -32603. CFG and ST are byte-identical, the record in memory is unchanged (the state stays `ok` with the old hash), no status reaches A or B, FL records nothing, and the temporary file is removed (NT) (Z24).
- [I] The rename fails and removing the temporary file fails too: the leftover is ignored by `get`, `view` and the next `set` (which succeeds once the fault is cleared), and `list_projects` returns the same projects and warnings as without it (Z24).
- Runs: [I].

---

## Protocol (P)

**T-O1-57 `projectConfig.get`**
- Verifies: P1, P4.
- [I] `ok` returns `{ status, config }` with `config` the file's values. `changedOutside` returns the file's current values, not the acknowledged ones. `unreadable` returns `config: null` with `problem`.
- [I] `get` re-reads the bytes every time (T-O1-40), and sends a status when it finds a change.
- Runs: [I].

**T-O1-58 `projectConfig.set` and its status**
- Verifies: P2, P4 ("after a `set` included"), O1-Q9.
- [I] `set` on an `ok` file returns `{ hash }` equal to H(CFG bytes after). A and B each get one status `{ ok, exists: true, hash, file, unknownKeys }`, with no `changes` and no `problem`.
- [I] Checks happen in P2's order: project, values, state, `baseHash` (rows in T-O1-51 and T-O1-52).
- Runs: [I].

**T-O1-59 `projectConfig.acknowledge` with the shown hash**
- Verifies: P3, H2, O1-A4.
- [I] CFG = FULL-BOM-CRLF with nothing recorded (`changedOutside`, hash H1). `acknowledge { hash: H1 }` returns `{}`. ST is `{ v: 1, hash: H1, text: <FULL-BOM-CRLF exactly, the BOM as U+FEFF and the CRLFs kept>, at: <the time of the call> }`, and the UTF-8 of `text` hashes to H1. One status `ok` goes to A and B, and FL records one `acknowledged`. `view` gives `current` equal to `acknowledged`.
- [I] After a restart, the project is `ok` with no status at the first load (Z8).
- Runs: [I].

**T-O1-60 Acknowledging another hash**
- Verifies: P3, P2.4 R7, N5, O1-A4.
- [I] The status showed H1. A second outside edit makes the file H2. `acknowledge { hash: H1 }` gets `hashMismatch`. Nothing is recorded (NW), one status with H2 and its changes goes out, and FL records `read`.
- [I] `acknowledge` with a random hash, and with `null` while a file exists, gets `hashMismatch`, with no status when nothing changed.
- [I] An `ok` project acknowledged with a hash other than its own gets `hashMismatch`.
- Runs: [I].

**T-O1-61 Acknowledging again is a no-op**
- Verifies: P3 (idempotent), O1-A4.
- [I] After T-O1-59, the same `acknowledge { hash: H1 }` returns `{}`. ST's bytes and last-write time are unchanged, no status goes out, and FL records nothing.
- [I] No file and nothing recorded: `acknowledge { hash: null }` returns `{}` with no file created.
- Runs: [I].

**T-O1-62 Acknowledging while unreadable**
- Verifies: P3, O1-Q7, O1-A4.
- [I] For bad TOML (sending its non-null hash), `gateRetries = 11` (its hash), `tooLarge` (`null`), locked past 2 s (`null` and the last known hash), and a directory (`null`): `acknowledge` gets `configUnreadable`, never `hashMismatch`. Nothing is recorded, and a status goes out only when the re-read changed the state or hash.
- Runs: [I].

**T-O1-63 Acknowledging a deleted file**
- Verifies: H7, P3, I1, O1-Q6, O1-A4.
- [I] SMALL is acknowledged, then OUT-EDIT delete gives `changedOutside`, `exists: false`, `hash: null`. `acknowledge { hash: null }` returns `{}`. ST is gone, the status is `{ ok, exists: false, hash: null }`, `view` gives `current` DEF and `acknowledged: null`, and FL records `acknowledged`. After a restart, the project is still `ok` and `exists: false`.
- [I] The same, but the user had already deleted ST too: `{}`, `ok`.
- [I] ST can't be removed (SEAM-STATE-FAULT on remove): `{}`, the state in memory is `ok`, and DIAG has a warning. After a restart, ST (hash of SMALL) with no file gives `changedOutside`, failing safe (Z13).
- Runs: [I].

**T-O1-64 Acknowledging in any mode, and a failed state write**
- Verifies: P3 ("whatever mode"), Z13.
- [I] P has chats in `ask`, `acceptEdits` and `auto`, one of them mid-run with Tt holding a tool call. `acknowledge` succeeds in each case.
- [I] SEAM-STATE-FAULT on write: `acknowledge` returns `{}`, the status is `ok`, and DIAG has a warning. After a restart, the project is `changedOutside` again.
- Runs: [I].

**T-O1-65 Who gets `projectConfig.status`**
- Verifies: P4 (fan-out, new connections), P2.4 R7, O1-A6.
- [I] Every state or hash change (an outside edit noticed, a `set`, an `acknowledge`, a fix) reaches A, B and C once each.
- [I] P is `changedOutside` and P2 is `unreadable` (both loaded), and P3 is `ok`. A new connection D gets exactly two statuses after hello, for P and P2.
- [I] A project whose config no reader has loaded since start sends nothing to D (as written, H3 and P4; Fable's ruling on Q9).
- [U] The status JSON for each state has exactly the keys P4 lists: `changes` only for `changedOutside`, `problem` only for `unreadable`, `unknownKeys` always, and `file` the absolute CFG path under SH.
- Runs: [I] + [U].

**T-O1-66 The status is latest-only per project**
- Verifies: P4, P1.6 I2, P7, O1-A6.
- [U] The ipc client's bounded queue keeps only the newest `projectConfig.status` per `projectId`: three for P and two for P2 queued while the consumer is stalled give the third for P and the second for P2, and no chat's events are dropped for them.
- [I] A slow client that is not reading while five outside edits are noticed for P gets, once it reads, a last status for P carrying the fifth hash.
- [S] `crates/ipc/src/queue.rs`'s latest-only keys include `projectConfig.status`, keyed by `projectId`.
- Runs: [U] + [I] + [S].

**T-O1-67 Errors and their data**
- Verifies: P5, P6, O1-A6.
- [U] `InvalidParamsReason` has `configHeld`, `configUnreadable` and `invalidConfig`, and still has `hashMismatch` and `unknownProject`. `InvalidParamsData` serialises `field` only when it is set.
- [I] `invalidConfig` from W5 carries `field`. The 1 MiB render refusal carries none. `configHeld`, `configUnreadable`, `hashMismatch` and `unknownProject` carry none.
- Runs: [U] + [I].

**T-O1-68 Types and generated TypeScript**
- Verifies: P6, P1.1 P2, O1-A6.
- [S] `app/src/generated/` holds `ProjectConfig`, `ProjectCheck`, `ReviewLevel`, `Escalation`, `ProjectConfigState`, `ProjectConfigStatusParams`, `ConfigChange`, `ConfigProblem`, and the params and results of `get`, `set` and `acknowledge`. P1.0's freshness check passes.
- [U] `ProjectConfig` serialises with camelCase keys (`defaultMode`, `gateRetries`, `reviewMinimum`, `testFiles`, `checkConfig`, `criticalPaths`, `copyIgnored`, `timeoutMinutes`). `ReviewLevel` is `auto` / `approve` / `inspect`, `Escalation` is `ask` / `showPlan`, `ConfigChange.change` is `added` / `removed` / `changed`, and `ConfigProblem.kind` has exactly P4's nine values. `defaultMode` is A3's `ChatMode` type.
- [U] The cap constants in `svapna-protocol` equal C3 and C4: 20 checks, 80 for a name, 500 for a command and for install, 260 for a folder, 1 to 60 for the timeout, 1,000 for criteria, 300 for a glob, 200 globs and 0 to 10 for retries. The file's 1 MiB (C8) is a constant of the book, not of the wire (T-O1-22).
- Runs: [S] + [U].

**T-O1-69 Wire bookkeeping**
- Verifies: P7, P2.6 L1, O1-A6.
- [S] The relay's allow-list (`app/src-tauri/src/relay.rs`) holds `projectConfig.get`, `projectConfig.set` and `projectConfig.acknowledge`.
- [U] The relay passes those three and still refuses `daemon.shutdown` and `provider.setKey`.
- [S] `PROTOCOL_VERSION` is one more than on the merge base, and raised once for the stack.
- [R] The PR lists every new wire name (`projectConfig.get`, `.set`, `.acknowledge`, `.status`, `configHeld`, `configUnreadable`, `invalidConfig`, `InvalidParamsData.field`) and every on-disk field (the config's keys and ST's `v`, `hash`, `text`, `at`).
- Runs: [S] + [U] + [R].

**T-O1-70 Values written by `set` can't add keys or tables to the file**
- Verifies: W2, W5, C6 (TOML injection through values).
- [I] `set` with values carrying TOML syntax: a command `pnpm test" \n[[test]]\nname = "x`, written as a JSON string (refused, because it has a line break). Then one-line commands `a" = 1 # `, `'''`, `"""`, `\u0000x` written literally as backslash-u text, `] [x]`, and `# not a comment`. A `criteria` holding `"""`, `'''`, `\`, a line `[[test]]` and a line `v = 2`. Glob entries `a"]`, `#x` and `a\"b`. Each `set` either succeeds or is refused by a C3 to C5 rule. After every success, `get` returns exactly the values sent, the file has no unknown keys, and it has exactly the checks sent.
- [P] For generated valid configs whose strings draw on quotes, backslashes, `#`, `[`, `]`, `=`, `'''`, `"""`, tabs, bidi controls and non-ASCII, `set` on a missing file and then on an existing one: `get` returns the values sent, `unknownKeys` stays as it was, and the file parses.
- Runs: [I] + [P].

---

## The context slot (X), PR2

**T-O1-71 Golden bytes for a config with every field**
- Verifies: X2, I5, O1-A8.
- [U] `summary(FULL values, 2000)` is exactly the following, LF joined, with no trailing line break:

  ```
  Tests:
  - unit tests: pnpm test
  Constraints:
  - types: pnpm tsc --noEmit
  Completion criteria:
  The result does what I asked.
  Critical paths:
  - src/auth/**
  ```

- [U] None of `jest.config.*`, `tests/**`, `pnpm install`, `.env`, `ask`, `auto`, `10` or `.` (as a folder) appears in it.
- [I] SLOT(1) of a chat in P is the heading from `Slots::labelled` (O0-P's text at merge), followed by these bytes.
- Runs: [U] + [I].

**T-O1-72 Order, and empty sections left out**
- Verifies: X2, Z22, O1-Q12, O1-A8.
- [U] Constraints and critical paths only: `Constraints:\n- lint: pnpm lint\nCritical paths:\n- src/auth/**`.
- [U] Criteria only: `Completion criteria:\n<text>`. Whitespace-only criteria leave the section out.
- [U] `criteria` `"\r\n  Line one\r\n\r\nLine two  \r\n"` renders as `Line one\n\nLine two`. Its inner blank line is kept.
- [U] Three tests `c`, `a`, `b` and globs `z/**`, `a/**` keep file order.
- [U] Values enter the slot verbatim, with no escaping (Z22): commands with outer spaces, tabs, U+202E or U+200B appear as stored.
- [U] `criteria` holding the lines `Critical paths:` and `[cut: more settings than fit]` renders them verbatim inside the criteria section (Fable's ruling on Q13).
- Runs: [U].

**T-O1-73 An empty summary adds no slot**
- Verifies: X6, P1.4 C1, O1-A8.
- [U] DEF, and a config with only knobs, gate-surface globs, install and copied files, give `""`.
- [I] A run in P with such a config: SYS(1) is byte-identical to the system instruction of the same run with no config at all, and to the GOLD recorded from main before O1 for that fixture (the prompt v4 golden).
- Runs: [U] + [I].

**T-O1-74 Only acknowledged values reach the slot**
- Verifies: X1, N3, O1-Q11, O1-A8.
- [I] SMALL acknowledged: SLOT holds SMALL's summary. Then an outside edit adds a test whose command is `CANARY-UNSEEN-3f9q`, and a run starts: SLOT still holds SMALL's summary, and the canary appears in no request Tt recorded.
- [I] SMALL acknowledged, then the file is broken (`unreadable`): SLOT holds SMALL's summary.
- [I] A first file with nothing recorded (`changedOutside`): no slot, so SYS equals the empty-config bytes.
- [I] The held, the unreadable and a deleted but not acknowledged file give the same slot again after a daemon restart.
- [I] A deleted file whose deletion was acknowledged: no slot.
- [I] A state file whose text was changed while the daemon was stopped counts as nothing recorded (H2): no slot, and none of its text in any request.
- [I] After `acknowledge` of the edited file, the next run's SLOT holds the edited summary with the canary.
- Runs: [I].

**T-O1-75 The cut**
- Verifies: X3, Z9, P1.4 C4, H10, O1-A8.
- [U] 20 tests with 280-character commands, 1,000-character criteria and 10 critical paths (a body over 6,000 bytes), with budget 2,000 and heading length h. The output is the full rendering's first lines, dropped from the end, with `[cut: more settings than fit]` as the last line. ceil((h + bytes(output)) / 3) ≤ 2,000, and adding back the next dropped entry, with its label if that was dropped too, would break that. No section label is the last line before the marker.
- [U] A cut that ends just after `Critical paths:` (its first glob too long to fit) drops the label too.
- [U] A body whose slot is exactly at the budget is not cut and has no marker. One more byte cuts it.
- [I] A run with that config does not stop with `contextLimit`, and SLOT's estimate is at most `context.budget_tokens.project_config`.
- [I] With `context.budget_tokens.project_config = 5000`, the same config is not cut (the cut follows the configured budget).
- [I] A chat whose history is exactly at `context.budget_tokens.history` runs with this config's full slot as it does with none; one token less stops both with C5's `contextLimit`.
- [U] The same on the budget check with the model's context size unknown or large. Where that size is the limit, the history's room is the size minus the prompt, the slot's own size and the 8,000 reserve (C4), so the stop is C5's, for the history, and never H10's, for the slot.
- [P] For generated configs and budgets 0 to 3,000: the output is whole lines of the full rendering, in order, from its start, optionally followed by the marker. The marker appears only when lines were dropped, the estimate with the heading is within the budget, and no label line ends the kept lines.
- Runs: [U] + [I] + [P].

**T-O1-76 Tiny budgets**
- Verifies: X3, Z9, O1-A8.
- [U] A budget where only the heading and the marker fit gives exactly `[cut: more settings than fit]`.
- [U] A budget one token smaller gives `""`, and the slot is left out. Budget 0 gives `""`.
- [I] A run at each of those budgets does not stop with `contextLimit`.
- Runs: [U] + [I].

**T-O1-77 Same config, same bytes**
- Verifies: X4, N4, S17, O1-A8.
- [I] Two runs in P, then a daemon restart and a third run, with an unchanged acknowledged config: SLOT is byte-identical in all three, as is every request's prefix up to the conversation.
- [I] An acknowledged edit that touches only comments, unknown keys, line ends, the BOM, `folder`, `timeoutMinutes`, any knob, either gate-surface list, `install` or `copyIgnored` leaves SLOT byte-identical.
- [U] `summary` is the same before and after FC moves by a day and the project id changes. Criteria with CRLF give the same bytes as with LF.
- [S] `summary`'s signature takes only the values and the budget (no clock, id, hash or state).
- Runs: [I] + [U] + [S].

**T-O1-78 A change applies from the next run**
- Verifies: X5, P1.4 C1.
- [I] A run in P is held by Tt between call 1 and call 2. The app `set`s new criteria. Call 2's SYS equals call 1's. The next run's SYS carries the new criteria.
- [I] The same with an `acknowledge` during a run.
- Runs: [I].

**T-O1-79 The heading is O0-P's**
- Verifies: X7, O1-Q12.
- [S] O1 changes no heading text: the slot's label in `crates/agent/src/context.rs` is O0-P's agreed text at merge, and PR2's golden tests pin those bytes.
- [R] PR2 changes `system.md` only if O0-P's text has landed. Otherwise it fills only the body.
- Runs: [S] + [R].

---

## Policy (Y)

**T-O1-80 File tools on the config and its state file**
- Verifies: Y1, Y2, P2.1 R5, A1 O3, O1-A7.
- [U] Through A1's harness, `write_file` and `edit_file` to `<SH>\projects\<P>.config.toml` and to `<SH>\projects\<P>.config.state.json` give `ask`, reason `alwaysAsk`, with no Always allow offer, in Ask and in Accept edits. The same holds with a user `allow` rule for `write_file` covering those paths. In Auto they are hard stops with reason `alwaysAsk` and rule `builtin:svapna-home-ask`.
- Runs: [U].

**T-O1-81 Shell writes to the config**
- Verifies: Y2, P2.1 R5, F4, O1-A7.
- [U] In Ask, Accept edits and Auto (hard stop): `echo x > ~/.svapna/projects/<P>.config.toml`, `sed -i s/a/b/ ~/.svapna/projects/<P>.config.toml`, `cp f ~/.svapna/projects/<P>.config.toml`, the same three with the non-default home SH written out, and `echo x > $SVAPNA_HOME/projects/x`. Each gives `ask` with `alwaysAsk`, and in Auto a hard stop.
- Runs: [U].

**T-O1-82 Reads are denied**
- Verifies: Y1, Y2, O1-A7.
- [U] `read_file` of CFG and of ST is denied with `svapnaHome`, in every mode.
- Runs: [U].

**T-O1-83 The policy crate's goldens and code stay put**
- Verifies: Y1, Y2.
- [S] The files under `crates/policy/tests/a1_golden/` are byte-identical to the merge base, and O1 leaves `crates/policy/src/judge.rs` (`in_home`, `in_or_above_home`) unchanged.
- Runs: [S], once for the PR with `git diff` against its base: after the merge there is no merge base to compare with. A1's own golden cases keep the goldens from then on.

**T-O1-84 A write the user allowed is held**
- Verifies: Y3, S2, P2.4 C2, H4, I3, N1.
- [I] CFG = SMALL, acknowledged. In a chat on P, Tt calls `write_file` on CFG with SMALL plus `gateRetries = 9`, and the user answers `allowOnce`. The next `view` gives `changedOutside` with `{gateRetries, changed, "3", "9"}`. FL records `read` with the new hash, and a status goes out. The next run's SLOT is SMALL's (PR2). The app's `set` gets `configHeld` until `acknowledge`.
- [I] The same through `run_shell` with a command that writes CFG without naming it (`cp new.toml "$(cat p.txt)"`), answered `allowOnce`: the same holding.
- Runs: [I].

---

## Readers (I)

**T-O1-85 `view` in every state**
- Verifies: I1, H4, H7, O1-A9.

| Situation | `state` | `exists` | `hash` | `current` | `acknowledged` |
| --- | --- | --- | --- | --- | --- |
| no file, nothing recorded | ok | false | null | DEF | null |
| SMALL written by `set` | ok | true | H(SMALL file) | SMALL | SMALL |
| SMALL then an outside edit to FULL | changedOutside | true | H(FULL) | FULL | SMALL |
| first file FULL, nothing recorded | changedOutside | true | H(FULL) | FULL | null |
| SMALL acknowledged, file deleted | changedOutside | false | null | DEF | SMALL |
| SMALL acknowledged, file broken | unreadable | true | H(bytes) | null | SMALL |
| nothing recorded, file broken | unreadable | true | H(bytes) | null | null |
| deletion acknowledged | ok | false | null | DEF | null |

- Runs: [I].

**T-O1-86 "Has criteria"**
- Verifies: I2, C3, Q12.
- [U] "Has criteria" is false for `""`, `"   "` and `"\r\n\t"`, and true for `"x"` and `" x "`. PR1 has no function for it, so the case checks the trimmed value `get` returns; X2 and its readers test their own use.
- [U] The values `view` returns are the protocol's `ProjectConfig` type (one type, P6).
- Runs: [U].

**T-O1-87 The change listener**
- Verifies: I3, Z7, Z8, O1-A9.
- [I] FL records exactly one event `{ projectId, cause, state, hash, gateConfigChanged }` (the last in T-O1-95) for each of: a `set` that wrote (`set`); an `acknowledge` that recorded (`acknowledged`); a `view` that found an outside edit (`read`); a second outside edit while still `changedOutside` (`read` with the new hash); a `get` that found a change (`read`); the re-read in a refused `set` that found a change (`read`, then no `set` event); the re-read in a refused `acknowledge` that found a change (`read`); a file fixed back to `ok` (`read`).
- [I] FL records nothing for: a no-op `set`; an idempotent `acknowledge`; a `view` or `get` with no change; a refused `set` whose re-read found nothing.
- [I] Cold start: with CFG and ST matching, the first load sends no status and FL records nothing. With an outside edit made while stopped, the first load sends a status and FL records `read`. The same with a broken file.
- Runs: [I].

**T-O1-88 Paths and the summary builder for readers**
- Verifies: I4, I5.
- [U] I4's paths equal T-O1-01's. For a path `p`, a caller can tell `p == config path` or `p == state path` from any other path under SH (for example `rules/<P>.toml`, `projects/<P>.json`).
- [U] I5 is callable with values and a budget and no home, book or clock (PR2).
- Runs: [U].

---

## Records (R)

**T-O1-89 No chat or task record**
- Verifies: R1.
- [I] A full lifecycle (`set`, an outside edit, `acknowledge`, deletion) while a chat in P exists: the chat's `messages.jsonl` and `log.jsonl` are unchanged byte for byte.
- Runs: [I].

**T-O1-90 One diagnostics line per change, never the content**
- Verifies: R2, Z21, N7, P1.1 L5.
- [I] With KFULL: each `set` that wrote, each `acknowledge` that recorded, and each state change found by a read adds exactly one DIAG line, holding the project id, the cause, the state, the old hash and the new hash. NL holds over the whole log.
- [I] A no-op `set` and a refused `set` (each reason) whose re-read found nothing add no DIAG line. A refused `set` whose re-read found an outside edit adds exactly one line, for the found change (Z21). No refused `set` or `acknowledge` logs config content.
- Runs: [I].

**T-O1-91 The only new stored data**
- Verifies: R3.
- [I] After the lifecycle of T-O1-89 and a `set` on P2, SNAP(SH) compared with before differs only in `projects/<P>.config.toml`, `projects/<P>.config.state.json`, the same two for P2, log files, and the `configEdited` facts of O3 W3 in the `tasks.jsonl` of a chat with an open task.
- Runs: [I].

---

## Restarts

**T-O1-92 State across a restart**
- Verifies: H2, H3, I3 (Z8), C9.
- [I] Rows, each with a daemon stop and start between the steps:
  - `set` (ok), restart: `ok`, no status at first load;
  - `set`, then an outside edit while stopped: `changedOutside` with its changes, and a status at first load;
  - no config ever, restart: `ok`, `exists: false`;
  - an acknowledged deletion, restart: `ok`, `exists: false`;
  - `changedOutside` not acknowledged, restart: still `changedOutside` with the same changes (from ST);
  - `unreadable`, restart: still `unreadable`.
- Runs: [I].

**T-O1-93 The same glob twice in one list**
- Verifies: C4, H6, Z25.
- [U] `testFiles = ["a/**", "a/**"]` reads, and the value holds both entries.
- [U] The count is of entries as written: 200 entries with duplicates read, and 201 entries with duplicates are `invalidValue` `testFiles`.
- [I] `set` with `criticalPaths: ["x/**", "x/**"]` writes both entries, and `get` returns both.
- [U] Lists are compared as sets: `["a/**"]` against `["a/**", "a/**"]` is no change, and `["a/**", "a/**"]` against `[]` is one `removed` `a/**`.
- Runs: [U] + [I].

**T-O1-94 A state file that is there but can't be opened**
- Verifies: H2, H4, C8, P4, I1, W3, P3, R2, O1-A3 (Fable, 19 Dec).
- [I] SMALL is recorded and the daemon restarted. CFG is as recorded, changed to FULL, or deleted. ST can't be opened: an access entry denies reading it (`io`), or the test holds it with no sharing for longer than 2 seconds (`locked`). In all six rows:
  - `get` gives `unreadable` with that `problem` and no `field`, no `changes`, `config: null`, and `exists` and `hash` as CFG gives them. One status goes out and FL records one `read`;
  - `view` gives the same, with `current` and `acknowledged` `null`;
  - `set` and `acknowledge` with CFG's own hash fail with `configUnreadable`. NW and NT hold, and no second status goes out;
  - once ST opens, the next `view` gives `ok` (as recorded) or `changedOutside` (changed, deleted) with `acknowledged` SMALL, one status goes out, and `acknowledge` and `set` work again.
- [I] A directory at ST's path: `unreadable`, `io`, with and without CFG. With the directory gone, nothing is recorded: `changedOutside` with CFG, `ok` without.
- [I] A problem of CFG itself is named first: bad TOML is `syntax` whether or not ST opens. `set` with a broken value is still `invalidConfig` first (P2).
- [I] An ST already read that can't be opened later changes nothing. A lock let go after 500 ms is waited out: `ok`, and nothing is told.
- [I] Over the pipe, for the deleted config: the status above, also to a client that connects while ST can't be opened; `configUnreadable` from `set` and `acknowledge`; DIAG has one warning that names the state file, with no content (NL).
- Runs: [I].

**T-O1-95 `gateConfigChanged`**
- Verifies: I3 (Paril, 18 Dec, O3-P1 (a); O3 W3).
- [I] From FULL, each `set` that changes one of `test`, `constraint`, `criteria`, `testFiles` and `checkConfig` fires one event with `gateConfigChanged: true`: a check added, removed, moved or put in another order, each of a check's four attributes, and a field changed together with a knob.
- [I] It is false for a `set` that changes only `criticalPaths`, `copyIgnored`, `install`, `defaultMode`, `gateRetries`, `escalation` or `reviewMinimum`, or all four knobs, and for one whose `criteria` differs only in its line ends.
- [I] A first file is compared with the defaults: false for the defaults and for a knob, true for `criteria`.
- [I] It is false for `read` (a `view`, a `get`, a refused `set`, a broken file, a deletion) and for `acknowledged`, though the outside edit changed all five fields.
- Runs: [I].

---

## Count

95 cases, T-O1-01 to T-O1-95. [U]: 01, 03, 05, 07 to 21, 23, 26, 27, 30 to 32, 34, 45, 46, 65 to 69, 71, 72, 75 to 77, 80 to 82, 86, 88, 93 (some with other parts). [P]: 19, 28, 45, 53, 70, 75. [I]: 01, 02, 04 to 07, 21 to 30, 33, 35 to 42, 44, 47 to 54, 56 to 67, 70, 71, 73 to 78, 84, 85, 87, 89 to 95. [I-K]: 43, 55. [S]: 19, 40, 43, 66, 68, 69, 77, 79, 83. [R]: 22, 69, 79. No case is pending. AGY-O1-P1's decision is tested by 07, 37, 38 and 48.

## Coverage map (spec clause to cases)

C1: 01, 03, 04. C2: 05, 07, 46. C3: 05, 08 to 17, 21, 27, 86. C4: 17, 18, 19, 27, 93. C5: 12, 13, 15, 19, 20. C6: 26, 44, 45, 70. C7: 26. C8: 09 to 11, 21 to 25, 28, 94. C9: 06, 92. H1: 07, 22 to 25, 29, 35. H2: 37, 38, 39, 59, 92, 94. H3: 24, 40, 92. H4: 30, 33, 35, 36, 85, 94. H5: 28 (state to readers), 74 (slot keeps acknowledged); the rest is O2, O3, O6 and O8. H6: 30 to 35, 93. H7: 63, 85. H8: 41, 42, 53. W1: 43. W2: 44, 53 to 56, 70. W3: 51. W4: 52. W5: 49, 50, 70. W6: 44 to 48. P1: 06, 40, 57. P2: 49, 51, 52, 58. P3: 42, 59 to 64. P4: 06, 21, 26, 58, 65, 66, 94. P5: 01, 02, 56, 67. P6: 67, 68. P7: 66, 69. X1: 74. X2: 71, 72. X3: 75, 76. X4: 77. X5: 78. X6: 73. X7: 71, 79. Y1: 19, 80 to 83. Y2: 19, 80 to 82. Y3: 84. I1: 06, 28, 85, 94. I2: 15, 86. I3: 40, 55, 84, 87, 95. I4: 01, 88. I5: 71, 77, 88. R1: 89. R2: 90, 94, NL. R3: 91. N1: 43, 84. N2: 11, 28, 49. N3: 74. N4: 77. N5: 52, 60, NW. N6: 04, NR. N7: 90, NL. O1-A1: 01, 02, 03. O1-A2: 05 to 28. O1-A3: 30 to 37, 40, 94. O1-A4: 59 to 63. O1-A5: 41, 44 to 53. O1-A6: 65 to 69. O1-A7: 19, 80 to 83. O1-A8: 71 to 77. O1-A9: 48, 85, 87. Z1: 14. Z2: 18, 19. Z3: 30, 32, 34. Z4: 41, 42. Z5: 50. Z6: 37. Z7: 48, 87. Z8: 55, 59, 87, 92. Z9: 75, 76. Z10: 21 to 25, 29. Z11: 15, 20. Z12: 45, 46. Z13: 63, 64. Z14: 32, 34. Z15: 32, 34, 35. Z16: 14. Z17: 12, 32, 45. Z18: 21. Z19: 15. Z20: 20. Z21: 90. Z22: 72. Z23: 37. Z24: 56. Z25: 93. Z26: 45. Z27: 46, 47. AGY-O1-P1: 07, 37, 38, 48. O1-Q10: 11, 49. O1-Q14: 26 (`installTimeoutMinutes` is unknown). Security edges: path checks 01, 02, 14, 18, 19; escaping and injection 20, 70, 72; caps at the edge and one past 11 to 17, 22, 27, 50, 75, 76; caller check 43; crash and restart 38, 39, 54, 55, 63, 64, 92.

Not covered here, by design: what the readers do with a held config (O2, O3, O6, O8); the app's acknowledge card, settings page and escaping on screen (O9a, O9b); O7's proposal schema, which only reuses P6's constants (T-O1-68).

## Spec questions (ruled by Fable, 18 Dec)

Fable's rulings (`E:\svapna-scratch\v2-plans\fable-test-questions.md`, O1), with the spec fixes in 04192dc. Every case above follows them.

- **Q1** (`order` values): SETTLED, Z14. The check names joined by one LF, in run order (T-O1-32, 34).
- **Q2** (what `order` compares, and entry order): SETTLED, Z15. Only checks in both lists count. Within each check list: file checks in file order, then removed checks in the recorded order, then `order` last. Globs are sorted by scalar value (T-O1-32, 34, 35).
- **Q3** (`./src`): SETTLED, Z16. Only a folder that is exactly `.`; `./src` and `src/.` are refused (T-O1-14).
- **Q4** (name case): SETTLED, Z17. Exact, case-sensitive, no normalisation, for uniqueness and matching (T-O1-12, 32, 45).
- **Q5** (problem order in the check lists): SETTLED, Z18. The count, then each check in turn (name, command, folder, timeoutMinutes); a duplicate is reported at the second `name` (T-O1-21).
- **Q6** (CRLF in `criteria`): SETTLED, Z19. A line break counts as one character. Whether the value holds CRLF or LF went to AGY-O1-P1, which Paril decided on 18 Dec: CRLF is read as LF (T-O1-07, 15).
- **Q7** (controls in unknown keys): SETTLED, Z20. C5 covers C3's fields only; unknown keys are never checked (T-O1-20).
- **Q8** (diagnostics for a no-op `set`): SETTLED, Z21. No line for a no-op or refused `set`, unless its re-read found a change (T-O1-90).
- **Q9** (status for unloaded projects): TEST-ONLY. As written: only projects the daemon has read get a status at connect (T-O1-65).
- **Q10** (bidi in the slot): SETTLED, Z22. Verbatim (T-O1-72).
- **Q11** (state file `hash` and `at`): SETTLED, Z23. Uppercase hex, or a missing or non-string `at`, counts as nothing recorded. `at`'s format is not checked, and extra keys are ignored (T-O1-37).
- **Q12** (after a failed write): SETTLED, Z24. Nothing changes, no status, no I3. The temporary file is removed, and a leftover is ignored (T-O1-56).
- **Q13** (criteria lines that look like labels): TEST-ONLY. Verbatim; it is the user's acknowledged text (T-O1-72).
- **Q14** (duplicate globs): SETTLED, Z25. They read and are written as sent, and H6 compares as sets (T-O1-93).
- **Q15** (where a new key goes): SETTLED, Z26. After the last top-level key line, before the first table header; with no top-level key, after the BOM and leading comments; several in C2's order (T-O1-45).
- **Q16** (lock retry clock): TEST-ONLY. P1.2 R6 owns it: the injected clock if it drives R6, else the noisy-runners rule (Conventions, T-O1-24).
- **Q17** (new file layout): SETTLED, Z27. C2's order and blank lines; `criteria` one-line unless it holds a break; PR1's golden file pins the bytes (T-O1-46).
