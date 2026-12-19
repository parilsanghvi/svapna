# O4 the gate surface and the test-change guard: test cases (written from the spec, before any code)

Test agent, 18 Dec. Source: `docs/specs/o4-gate-surface.md` on branch `claude/project-thread-axxeo8-o4spec`, first at c377783, aligned with 2af74dd, and now following Paril's 18 Dec answers at d5433e2 (read from the worktree `E:\svapna-scratch\v2-o4t`), with its Decisions O4-Q1 to O4-Q7, "Settled by the reviewer" Z1 to Z11 and "For Paril" AGY-O4-P1 and O4-T1. Fable's rulings on this document's spec questions are in `E:\svapna-scratch\v2-plans\fable-test-questions.md` ("O4 gate surface", 18 Dec). Also used, from the same worktree at c377783: `docs/specs/o1-project-config.md` (C1, C3, C4, C8, H3, I1, I3, I4, P3, Y1, Y2, O1-Q2, O1-Q13), `docs/specs/p2.1-policy.md` (I1 to I5, A2, A4, R2, E5, W24), `docs/specs/a1-auto-engine.md` (S2a to S2f, V2), `docs/specs/p2.2-workspace.md` (W4, G6, G7, K1, K4, N1), `docs/deep-dives/onboarding-and-gates.md` sections 6, 7, 11 and 12, `docs/plans/v2.3-packages.md` (O4, B1, the test approach), `docs/architecture.md` section 4 (the test-change guard) and `docs/development-process.md` "Testing". For the callers' side only: `docs/specs/o3-gate-runner.md` at 164cd75 (W1 to W4) and `docs/specs/o6-review-floor.md` at 265c25a (L1, F5, I5), read with `git show` from their branches. The house format is `a2-judge-tests.md` and `a3-auto-flow-tests.md`.

No Rust file was read for O4's behaviour, and no O4 code exists yet. To name realistic fixtures I looked only at `crates/policy/Cargo.toml` (its dev-dependencies: `serde_json` only), the folder listing of `crates/policy/tests/` (`a1`, `a1_golden`, `fixtures/a1`, `p2_1`) and the import and seed lines at the top of `crates/policy/tests/a1/fuzz.rs` (a seeded in-house `Rng` from `p2_1/fuzz_gen.rs`). Nothing was built or run, and no model or network was used.

Paril answered both open items on 18 Dec (spec d5433e2, "Decided by Paril (18 Dec)"), and no case carries a PENDING tag any more:

- **AGY-O4-P1, decided (a).** `has_test_files` takes `testFiles` and `checkConfig` and counts a path only when it matches `testFiles` and no `checkConfig` glob, as C2 does (G8, O4-A14). T-O4-47 to T-O4-49 test the decided text.
- **O4-T1, decided (b).** A hint line under the glob fields and in `onboarding.md`; no O4 behaviour changes. A bare folder name such as `tests` matches a file of that name and, by P2.1's matcher, everything below a folder of that name (M4; corrected in automation, 19 Dec: see T-O4-53 and Q2). The decision rested on the opposite, so the hint is on hold until Paril rules again. The hint's copy and prompt text are O9's and O7's, not tested here.

**Automated 19 Dec** as the integration target `o4` in `crates/policy/tests/o4/`, against the public API. What automation changed here: the oracles below, the checks against main in T-O4-01 and T-O4-02, rows in T-O4-10 and T-O4-53, cause classes in T-O4-40, and two new cases, T-O4-54 and T-O4-55.

## Conventions used by every case

### Where a case runs

| Tag | Meaning |
| --- | --- |
| **[U]** | Table test against O4's public functions. No file system, no git, no process, no model call (plan, O4) |
| **[P]** | Property test: fixed seed printed on failure, 2,000 cases per property in CI, more locally by `SVAPNA_O4_CASES` (and another seed by `SVAPNA_FUZZ_SEED`). It uses the crate's existing seeded generator style (`tests/p2_1/fuzz_gen.rs`'s `Rng`) with a fixed case count, never a time box, and adds no dev-dependency (taking `proptest` would be Paril's call) |
| **[S]** | Static check over repo files: a test that reads source files, `Cargo.toml` or git history, or a `ci.ps1` step |
| **[I]** | Runs another package's existing test target unchanged (A1's golden verdict files and corpus) |
| **[R]** | Review item in the O4 PR |

A case's last line, **Runs:**, gives its tags. No case touches the network, a clock or a real folder: the clone roots and run files are strings that need not exist (M3, L2). The only timed cases are T-O4-51 and T-O4-52, which follow the noisy-runners rule (best of several runs, generous absolute bound, no ratio of single samples); see Spec questions, Q6.

### The API the cases assume

Names are placeholders (L4: only `weakening`, `adding`, `none` and `has_test_files` are fixed); automation maps them to the real ones without changing a case.

- `GateSurface::new(test_files: &[String], check_config: &[String]) -> Result<GateSurface, SurfaceError>`: the constructor of I2. It applies `validate_repo_glob` to every entry, then compiles with P2.1's matcher.
- `guard(&GateSurface, &GuardInput) -> GuardResult`, with `GuardInput { changes: Vec<Change { path: String, status }>, clone_root: String, run_files: Vec<String>, edits: ConfigEdits { in_app, agent_write, outside } }` and `status` one of `Added`, `Modified`, `Deleted`, `TypeChanged` (I1).
- `GuardResult { flag, raises_floor, causes, sections }`: `flag` one of `Weakening`, `Adding`, `None`; `causes: Vec<Cause>` where `Cause` is `Path { path, status, class }` or `Edit(InApp | AgentWrite | Outside)`; `class` one of `CheckConfig`, `TestFile`, `Other`; `sections { tests_and_check_config: Vec<{ path, status, class }>, rest: Vec<{ path, status }> }`. `GuardResult` is comparable for equality and printable.
- `has_test_files(&GateSurface, paths: &[String]) -> bool` (G8). It takes the compiled `testFiles` and `checkConfig` (Paril, 18 Dec, AGY-O4-P1).
- `validate_repo_glob(&str) -> bool` (O1 C4, O1-Q13).
- The real names: `GateSurface` is `GateLists`, `SurfaceError` is `InvalidGateGlob { entry }`, `guard` is `test_change_guard`, `GuardInput` holds `lists`, and the two sections are `GuardResult`'s fields `tests_and_check_config` and `rest`. Class `Other` is an entry in `rest`.
- Oracles, written in the test from the specs and never taken from the crate, so the matcher isn't checked against itself: **MATCH(root, rel, glob)**, a simple recursive matcher from R2 on `rel`'s keys, matched as a file (M4); **PABS(s)**, a reader of absolute Windows paths from A2; **KEY(c)**, the lower-cased component with trailing dots and spaces stripped (A2). T-O4-54 ties MATCH to the permission engine's own answers.

### Defaults and notation

- **DEF**: the acceptance checks' defaults. `testFiles` **TF** = `["tests/**", "**/*_test.go"]`, `checkConfig` **CC** = `["jest.config.*", ".github/workflows/**"]`, clone root **R0** = `C:/w/c1`, no run files, no edits. A case states only what differs.
- **Changes**: `A:p`, `M:p`, `D:p`, `T:p` are path `p` with status added, modified, deleted, typeChanged. `\0` is a NUL; paths are written as Rust string contents, so `a\b` is one backslash.
- **Results**: `W`, `AD`, `N` for `weakening`, `adding`, `none`; `F+` / `F-` for `raisesFloor` true or false; classes `cc`, `tf`, `ot`.
- **Causes**: `[M:tests/a.rs tf, inApp]` lists path causes with their class, then edit causes. `[]` is no causes.
- **Sections**: `S1[...]` is "tests and check config" with each entry's class; `S2[...]` is "the rest".
- **Matcher wins.** Where a fixed expectation in a matching table disagrees with P2.1's matcher, the matcher is right (M1: there is no other matcher) and the row goes back to the test agent as a wrong test, never to the coder.

### Shared assertions

Every [U] and [P] call of `guard` in this document also checks:

- **SH-PART** (D2, N1) every input change appears in exactly one section, once, and each section keeps input order. The first section holds exactly the changes classed `cc` or `tf`.
- **SH-CAUSE** (G7, N2) `causes` is empty unless the flag is `W`. Path causes are in input order and come before edit causes, which keep the order `inApp`, `agentWrite`, `outside`. A path cause is never a `tf` change with status added, and never an `ot` change.
- **SH-FLAG** (G2 to G4) the flag is `W` exactly when `causes` is non-empty; otherwise `AD` exactly when the first section holds a `tf` change with status added; otherwise `N`.
- **SH-FLOOR** (G6, N3) `raisesFloor` is true exactly when `causes` holds anything other than `inApp`.
- **SH-VERB** (I1, G7, D2, Z8) every path in `causes` and `sections` is byte-equal to the input path: no case folding, slash change or trim.
- **SH-DET** (L2, A13) a second call with the same input gives an equal result.

---

## Purity, placement and names (L, N4 to N6)

**T-O4-01 No I/O, no new dependencies, tests in the crate**
- Verifies: L1, L2, L5, N4, P2.1 I1.
- [S] The new module is a file in `crates/policy/src/` beside `glob.rs`. Its non-test code names none of `std::fs`, `std::process`, `std::net`, `std::env`, `std::time`, `SystemTime`, `Instant`, `thread_rng` or any random source.
- [S] `crates/policy/Cargo.toml`'s `[dependencies]` are unchanged against main (`brush-parser`, `serde`, `uuid`), and no `[dev-dependencies]` entry is added for O4.
- [S] P2.1's matcher type and key functions stay inside the crate (L1: neither becomes public for O4; `pub(crate)` is allowed): `lib.rs` keeps `glob` and `path` private and exports only `validate_repo_glob` from them.
- [R] O4's tests live in `crates/policy/tests/o4/`, nowhere else. Later packages' tests may call the guard, so no test pins this.
- The dependency check is automated in T-O4-02, as the commit that added the guard, since later packages may add dependencies.
- Runs: [S] + [R].

**T-O4-02 Verdict types and A1's golden files untouched**
- Verifies: L3, N5, O4-A15, B1.
- [S] `git diff main -- crates/policy/tests/fixtures/a1/` is empty: the golden verdict files and inputs are byte-identical.
- [S] The PR's changes under `crates/policy/src/` are the new module, its `mod` and `pub use` lines in `lib.rs`, `validate_repo_glob` in `glob.rs` (O4 merges before O1's PR1, I2), the matcher change in `glob.rs` that avoids per-component allocation (O4-A16's implementation note), and the crate-only visibility of the key functions in `path.rs` (L1). No line of `Verdict`, `CommandReport`, `Rule`, the engine or `BUILTIN_RULES` changes. Automated on the commit that added the guard, which stays true after the merge; the whole PR's `git diff` is checked by hand in the PR.
- The permission engine shares the changed matcher, so T-O4-54 checks its answers.
- [I] The existing targets `a1`, `a1_golden` and `p2_1` pass with no edit to any of their files.
- [R] The reviewer confirms O4 only adds public types and functions.
- Runs: [S] + [I] + [R].

**T-O4-03 Fixed names**
- Verifies: L4.
- [U] The flag's three values print or serialise (through whatever name accessor the code gives, serde or `as_str`) as exactly `weakening`, `adding` and `none`, lower case.
- [S] A public function named `has_test_files` exists in `svapna-policy`.
- Runs: [U] + [S].

**T-O4-04 No built-in name table**
- Verifies: N6, Q14, "Not in O4" (manifests, lockfiles, CI, test names).
- [U] Lists `[]` and `[]`, R0, no run files, no edits. Changes `M:package.json`, `M:Cargo.lock`, `M:Cargo.toml`, `D:.github/workflows/ci.yml`, `M:jest.config.js`, `M:tests/a.rs`, `D:src/a_test.go`, `M:pytest.ini`, `M:Makefile`, `M:.gitlab-ci.yml`, `M:spec/a_spec.rb`, `M:__tests__/a.test.ts`: `N`, `[]`, `S1[]`, all twelve in `S2` in input order.
- [U] Lists DEF, change `M:package.json` (whose `scripts.test` runs `jest`): `N`, `S2[package.json]` ("Not in O4": what a manifest's script runs).
- [S] The non-test code of the module holds no string literal naming a file, folder or extension (`package.json`, `Cargo`, `.github`, `jest`, `test`, `spec`, `.lock`, `Makefile`, `ci`). Messages of the constructor's error, if any, are the only literals allowed.
- [R] No table of names, in code or data, reaches the guard.
- Runs: [U] + [S] + [R].

---

## The constructor (I2)

**T-O4-05 Entries the constructor refuses**
- Verifies: I2, N1, O4-A12, O1 C4, Z6, Z10.
- [U] Each entry below, placed alone in `testFiles` with `checkConfig` DEF, and again alone in `checkConfig` with `testFiles` DEF, makes `GateSurface::new` return an error:

| Entry | Why (O1 C4) |
| --- | --- |
| `""` | empty |
| `"   "` | whitespace only |
| `"!x"` | negation |
| `"a/../b"`, `"a\\..\\b"` (backslashes), `".."` | `..` component, split at `/` and `\` |
| `"[a"` | unclosed `[` |
| `"~"`, `"~/x"`, `"~\\x"` | home prefix |
| `"C:/x"`, `"C:\\x"`, `"d:/x"` | drive prefix |
| `"C:foo"`, `"a:b"`, `"x:"`, `"a/b:c"` | `:` anywhere |
| `"\\\\srv\\x"` (two leading backslashes), `"//srv/x"`, `"//"` | UNC prefix |
| `"/"`, `"\\"`, `"/."` | bare root forms |
| `" tests/**"`, `"tests/** "`, `"\ttests/**"` | leading or trailing whitespace (Z10) |
| `a` and `b` around each of U+0000, U+0007, U+000A, U+001B, U+007F, U+0085 and U+009F | a control character other than tab (O1 C5) |

- [U] Each refused entry placed first, in the middle and last of a list of three otherwise good entries (`tests/**`, `src/**`) also fails: one bad entry fails the whole constructor, so no surface exists with an entry dropped (N1).
- [U] For every row, `validate_repo_glob` of that entry is false (the constructor and the validator agree).
- Runs: [U].

**T-O4-06 Entries the constructor accepts, and empty lists**
- Verifies: I2, X1, W3 (O6 passes none while nothing is recorded).
- [U] Each of `tests/**`, `**/*_test.go`, `jest.config.*`, `.github/workflows/**`, `/jest.config.js`, `fixtures/`, `src/auth/**`, `Tests/**`, `*`, `**`, `[ab].rs`, `test?.rs`, and `a` and `b` around a tab, U+202E or U+200B (not Cc, or allowed by O1 C5) constructs in either list, and `validate_repo_glob` of each is true.
- [U] `GateSurface::new(&[], &[])` constructs, and `guard` on it answers (T-O4-43).
- [U] DEF's two lists together construct.
- Runs: [U].

**T-O4-07 The constructor agrees with `validate_repo_glob`**
- Verifies: I2, O4-A12, Z6.
- [P] Over generated pairs of lists (0 to 10 entries each, drawn from GG below, about one entry in ten a refused form): `GateSurface::new` succeeds exactly when `validate_repo_glob` is true for every entry of both lists.
- [U] Rows whose answer the spec leaves to the validator, each asserting only agreement: `a//b`, `a\\\\b` (two backslashes mid-entry), `./a`, `a/./b`, `~user/x`, `src\\auth\\**`, a 301-character entry made of valid characters. Leading and trailing whitespace are refused outright (T-O4-05, Z10).
- **GG**: entries built from the parts `tests`, `src`, `auth`, `fixtures`, `jest.config`, `.github`, `workflows`, `x_test.go` in random letter case, joined by `/` or `\`, with `*`, `**`, `?`, `[ab]`, an optional leading `/` and an optional trailing `/`; plus, at one in ten, a form from T-O4-05's table or a random string over `~ : ! [ ] . / \ space a`.
- Runs: [P] + [U].

**T-O4-08 No result without the constructor**
- Verifies: I2 ("there is no way to get a result without it"), O4-A12.
- [S] The compiled surface type has no public fields, no `Default`, no public `From` or `FromStr` from strings, and no public constructor other than the checked one that returns a `Result`.
- [S] `guard` and `has_test_files` take only the compiled type for the lists, never raw strings.
- [R] The reviewer confirms there is no unchecked path to a compiled list.
- Runs: [S] + [R].

**T-O4-09 The caps are O1's, not O4's**
- Verifies: I2, Z6.
- [U] A `testFiles` list of 201 distinct valid entries (`d0/**` to `d200/**`) and a `checkConfig` list of 201 such entries construct: O4 adds no count cap.
- [U] A 301-character entry gives the constructor exactly `validate_repo_glob`'s answer for it, and a 300-character one too: O4 adds no length check of its own. The 300-character and 200-entry caps are O1's file checks only (Z6, Z10).
- Runs: [U].

---

**T-O4-55 `validate_repo_glob` by itself**
- Verifies: O1 C4, O1 C5, O1 Z2, I2, Z6, Z10, O4-A12. It is in this PR because O4 merges before O1.
- [U] True for `tests/**`, `**/*_test.go`, `.github/workflows/**`, `src\auth\**`, `[ab].txt`, `é/**`, `a`, `/jest.config.js`, `\jest.config.js`, `fixtures/`, `~name/x`, `a~b`, `a b/c`, `a!b`, `..a/b..c`, `.env`, and `a` and `b` around a tab, U+202E or U+200B.
- [U] False for every entry of T-O4-05's table and for `src/[a`, `src/[]`, `../x`, `..\x`, `/../x`, `tests/..`, `tests\..`, `!src/**`, `c:`, `\\server\share`, `//server/share`, `a//b`, `a\\b` (two backslashes), `a/\b`, `a//`, a leading no-break space and a trailing line break.
- [P] 20,000 seeded strings: one that is blank, has outer whitespace, holds `:` or a control character other than tab, starts with `!`, `~/`, `~\`, `//` or `\\`, is `~`, or has an empty or `..` component is never valid; and every valid one compiles as a permission path rule.
- Runs: [U] + [P].

---

## Matching (M)

**T-O4-10 A pattern with no slash matches at any depth**
- Verifies: M1, M2, R2, O4-A6.
- [U] TF = `["*_test.go"]`, CC = `[]`:

| Change | Expected |
| --- | --- |
| `M:x_test.go` | `W`, `[M:x_test.go tf]` |
| `M:pkg/x_test.go` | `W` |
| `M:a/b/c/d/e/x_test.go` | `W` |
| `A:a/b/x_test.go` | `AD`, `[]`, `S1[a/b/x_test.go tf]` |
| `M:x_test.go.bak` | `N`, `S2[x_test.go.bak]` |
| `M:x_test.gox` | `N` |
| `M:pkg/x_test.go/y` | `W`: below a folder the pattern matches (R2; corrected in automation) |

- [U] CC = `["jest.config.*"]`, TF = `[]`: `M:jest.config.ts`, `M:packages/a/jest.config.js` and `M:a/b/c/jest.config.mjs` are each `W` with class `cc`; `M:jest.config` (no dot after) is `N`; `M:packages/a/jest.config.d/x.js` is `W`, class `cc` (below a folder the pattern matches). This row and `M:pkg/x_test.go/y` said `N` until automation; P2.1's matcher, before and after O4, covers a matched folder's contents as gitignore does, and the matcher wins.
- [U] TF = `["**/*_test.go"]`, CC = `[]`: `M:x_test.go` at the clone root is `W`, `A:x_test.go` is `AD`, `M:a/b/x_test.go` is `W` and `M:x_test.gox` is `N`. A leading `**/` matches no folder as well as any number (R2), and only components below the root are matched (Z7).
- Runs: [U].

**T-O4-11 A pattern with a leading or middle slash is anchored at the clone root**
- Verifies: M2, R2, O4-A6.
- [U] TF = `["tests/**"]`, CC = `["/jest.config.js", ".github/workflows/**"]`:

| Change | Expected |
| --- | --- |
| `M:tests/a.rs` | `W`, class `tf` |
| `M:tests/sub/deep/b.rs` | `W`, class `tf` |
| `M:crates/x/tests/a.rs` | `N` (middle slash anchors `tests/**`) |
| `M:jest.config.js` | `W`, class `cc` |
| `M:packages/a/jest.config.js` | `N` |
| `A:.github/workflows/ci.yml` | `W`, class `cc` |
| `A:x/.github/workflows/ci.yml` | `N` |
| `A:.github/ci.yml` | `N` |

- Runs: [U].

**T-O4-12 A pattern ending in `/` matches below a folder, never a file of that name**
- Verifies: M4, R2, O4-A6.
- [U] TF = `["fixtures/"]`, CC = `[]`:

| Change | Expected |
| --- | --- |
| `M:a/fixtures/x` | `W`, class `tf` |
| `M:fixtures/x` | `W` |
| `M:fixtures/a/b/c.json` | `W` |
| `A:fixtures/x` | `AD` |
| `M:fixtures` (a file) | `N` |
| `M:a/fixtures` (a file) | `N` |
| `M:fixturesx/y` | `N` |
| `M:x/myfixtures/y` | `N` |

- [U] A file of the folder's own name, `M:tests`: `W` under TF = `["tests/**"]`, since `**` matches no component too, and `N` under TF = `["tests/"]` (M4, Fable's ruling of 19 Dec).
- Runs: [U].

**T-O4-13 The clone root never takes part in matching**
- Verifies: M2, Z7, O4-A6.
- [U] A pattern made only of `**` matches every change, since the matcher counts its base as a matched folder (M2, Fable's ruling of 19 Dec): TF = `["**/"]`, `["/**/"]`, `["**/**/"]`, `["**"]` and `["/**"]` each give `W` for `M:a.rs` at the root and for `M:x/a.rs`.
- [U] The root's own components:

| Clone root | Lists | Change | Expected |
| --- | --- | --- | --- |
| `C:\w\fixtures` | TF `["fixtures/"]` | `M:x.rs` | `N` |
| `C:\w\fixtures` | TF `["fixtures/"]` | `M:src/a.rs` | `N` |
| `C:/tests` | TF `["tests/**"]` | `M:a.rs` | `N` |
| `C:/w/c1` | TF `["**/c1/**"]` | `M:src/a.rs` | `N` |
| `C:/w/c1` | TF `["**/c1/**"]` | `M:c1/a.rs` | `W` (a component below the root) |
| `C:/w/c1` | CC `["**/w/**"]` | `M:src/a.rs` | `N` |
| `C:/w/x_test.go` | TF `["*_test.go"]` | `M:src/a.rs` | `N` |
| `C:/w/.github/workflows` | CC `[".github/workflows/**"]` | `M:ci.yml` | `N` |
| `C:/w/jest.config.d` | CC `["jest.config.*"]` | `M:a.js` | `N` |

- Runs: [U].

**T-O4-14 Case-insensitive matching**
- Verifies: M1, S22, X5, O4-A5.
- [U] CC = `["src/auth/**"]`, TF = `[]`: `M:SRC/Auth/x` is `W`, class `cc`.
- [U] DEF: `M:TESTS/A.RS` gives `W` with cause `[M:TESTS/A.RS tf]`; `D:Pkg/X_Test.GO` gives `W` with cause `[D:Pkg/X_Test.GO tf]`; `M:JEST.CONFIG.TS` and `A:.GitHub/Workflows/CI.yml` are `W`, class `cc`.
- [U] TF = `["Tests/**"]`: `M:tests/a.rs` is `W`. TF = `["TESTS/**"]`: `A:tests/a.rs` is `AD`.
- [U] Outside ASCII, the answer is KEY's: TF = `["tésts/**"]` with `M:TÉSTS/a.rs`, and TF = `["k.rs"]` with `M:K.rs` (U+212A KELVIN SIGN), each `W` exactly when KEY says the components are equal, else `N`. No other case folding is used (M1).
- Runs: [U].

**T-O4-15 Lexical keys: both slashes, trailing dots and spaces**
- Verifies: M3, A2.
- [U] DEF: `M:tests\a.rs` is `W`, class `tf` (split at `\`); `M:tests/sub\b.rs` is `W`; `M:tests./a.rs` and `M:tests /a.rs` are `W` (the first component trims to `tests`); `M:tests../a.rs` is `W`.
- [U] TF = `["*_test.go"]`: `M:pkg/x_test.go.`, `M:pkg/x_test.go  ` and `M:pkg/x_test.go. .` are each `W`.
- [U] CC = `["/jest.config.js"]`: `M:jest.config.js.` is `W`, class `cc`.
- [U] A leading space is not trimmed (M3 names trailing ones only): DEF, `M: tests/a.rs` is `N`.
- [U] Every row's path comes back in causes and sections exactly as given (SH-VERB, Z8): `tests\a.rs` keeps its backslash, `tests./a.rs` its dot.
- Runs: [U].

**T-O4-16 Glob characters**
- Verifies: M1, R2.

| TF | Change | Expected |
| --- | --- | --- |
| `test?.rs` | `M:test1.rs` | `W` |
| `test?.rs` | `M:test10.rs` | `N` |
| `[ab].rs` | `M:a.rs`, `M:B.rs` | `W` each |
| `[ab].rs` | `M:c.rs` | `N` |
| `src/*.rs` | `M:src/a.rs` | `W` |
| `src/*.rs` | `M:src/x/a.rs` | `N` (`*` doesn't cross a slash) |
| `src/**/a.rs` | `M:src/a.rs`, `M:src/x/y/a.rs` | `W` each |
| `**` | `M:anything/at/all.txt` | `W`; `A:x` gives `AD` |
| `*` | `M:a/b/c` | `W` (no slash: any depth) |

- Runs: [U].

**T-O4-17 The guard's classes agree with P2.1's matcher**
- Verifies: M1 to M5, C1 to C3, S22.
- [P] Over generated surfaces (GG, valid entries only), clone roots (GRT), run files (GR) and changes (GP, non-malformed only): each change's class in the first section, or `ot` in the rest, equals the model: `cc` when MATCH is true for any `checkConfig` entry or the change's keys equal a run file's inside the clone (M5), else `tf` when MATCH is true for any `testFiles` entry, else `ot`.
- **GP**: paths of 1 to 8 components over `a b A B é É ß ı İ K 0 1 - _ . space`, mixed with list parts (`tests`, `Tests`, `x_test.go`, `jest.config.ts`, `.github`, `workflows`, `fixtures`, `scripts`, `test.sh`) in random case, joined by `/` or `\`. One in ten is made malformed by a C4 form (T-O4-27) for the cases that want malformed paths.
- **GRT**: `C:/w/c1`, `C:\w\c1`, `c:/W/C1`, `C:/w/fixtures`, `D:/r`, `C:/tests`.
- **GR**: 0 to 5 run files, each the root joined to a GP path in random case and slash style, a path under `C:/w/c10`, `D:/w/c1` or `C:/other`, or the root itself.
- Runs: [P].

---

**T-O4-54 The rewritten matcher gives the permission engine's answers as before**
- Verifies: L3, O4-A16 (its implementation note), P2.1 R2, W5, W24.
- [P] 20,000 seeded cases through the public engine: a user path rule with a generated pattern (relative, `/`, `~/` or drive-anchored, with `*`, `**`, `?`, classes and a trailing `/`) and a write to a generated path, of which all, some or none exists. A deny rule and an ask rule are among the reasons exactly when MATCH says so, and an allow rule exactly when MATCH, with W24's rule for anchored literals, says so.
- [P] 5,000 seeded cases on a secret file: an allow rule unblocks it exactly when the pattern is an anchored literal that names it (W5).
- Each property also fails when under a tenth of its cases match, or under a tenth don't.
- Runs: [P].

---

## Run files (M5, I3, I4, Z1, Z4)

**T-O4-18 A run file inside the clone is check config by exact path**
- Verifies: M5, C1, S21, O4-Q1, O4-A7.
- [U] Lists `[]` and `[]`, run files `["C:\w\c1\scripts\test.sh"]`: `M:scripts/test.sh`, `D:scripts/test.sh`, `A:scripts/test.sh` and `T:scripts/test.sh` each give `W`, `F+`, cause `[<status>:scripts/test.sh cc]`, `S1[scripts/test.sh cc]`.
- [U] Same run file: `M:SCRIPTS/Test.sh` and `M:scripts\test.sh` give `W` (keys, M3).
- [U] Same run file, run file given as `C:/W/C1/Scripts/Test.sh`: `M:scripts/test.sh` gives `W` (X5).
- [U] Same run file: `M:scripts/test.sh.bak`, `M:scripts/test`, `M:other/scripts/test.sh` and `M:test.sh` each give `N`.
- [U] Run file `C:/w/c1/build.sh`, DEF lists: `A:build.sh` gives `W`, not `N`.
- Runs: [U].

**T-O4-19 A run file outside the clone is ignored**
- Verifies: M5, X2, Z4, I4.

| Clone root | Run file | Change | Expected |
| --- | --- | --- | --- |
| `C:/w/c1` | `C:\other\x.sh` | `M:x.sh` | `N` |
| `C:/w/c1` | `C:/w/c10/scripts/test.sh` (sibling) | `M:scripts/test.sh` | `N` |
| `C:/w/c1` | `C:/w/c1x/scripts/test.sh` | `M:scripts/test.sh` | `N` |
| `C:/w/c1` | `D:/w/c1/scripts/test.sh` (other drive) | `M:scripts/test.sh` | `N` |
| `C:/w/c1` | `C:/w/scripts/test.sh` (parent) | `M:scripts/test.sh` | `N` |
| `C:/w/c10` | `C:/w/c1/scripts/test.sh` | `M:scripts/test.sh` | `N` |

- Lists `[]` and `[]` in every row; each ignored run file leaves the change in `S2`.
- Runs: [U].

**T-O4-20 A run file is never a folder prefix**
- Verifies: M5, A1 S2b, O4-A7, Z11.
- [U] Lists `[]` and `[]`. Run file `C:\w\c1\src` (a folder the engine reported, S2b): `M:src/lib.rs`, `D:src/a/b.rs` and `A:src/new.rs` give `N`.
- [U] Run file `C:\w\c1` (the clone root itself) and `C:/w/c1/`: every change, such as `M:src/lib.rs` or `M:a`, gives `N`.
- [U] Run file `C:/w/c1/scripts/test.sh`: `M:scripts/test.sh/x` (below it) and `M:scripts` (above it) give `N`.
- [U] Run file `C:\w\c1\src` with the change `T:src` (same keys as the run file): `W`, class `cc`. A change at exactly the run file's path is still that run file, whatever the engine thought it was (M5, Z11).
- Runs: [U].

**T-O4-21 The path as written is a run file**
- Verifies: Z1, I4, O4-A7.
- [U] DEF lists. Run files `["C:/w/c1/scripts/test.sh", "C:/w/c1/node_modules/.bin/real.sh"]` (the script as the command names it, and what the engine resolved through a link to an ignored file). Change `D:scripts/test.sh` (K1 never commits the new link, so the tracked file shows as deleted): `W`, `F+`, cause `[D:scripts/test.sh cc]`.
- [U] The same with the run files in the other order: an equal result (X8).
- Runs: [U].

**T-O4-22 A clone root `parse_absolute` refuses fails closed**
- Verifies: I3, Z4, N1, O4-A7, O4-Q1.
- Each row first asserts PABS refuses the value, so the case follows P2.1's function: `""`, `w/c1`, `c1`, `..\c1`, `.`.
- [U] DEF, change `M:src/lib.rs`: `W`, `F+`, `[M:src/lib.rs cc]`, `S1[src/lib.rs cc]`.
- [U] DEF, changes `[A:README.md, M:src/lib.rs, A:tests/new.rs]`: `W`, all three in `S1` with class `cc`, three causes in input order (the added test is check config here, so no `adding`).
- [U] Lists `[]` and `[]`, change `A:x`: `W` (X1 doesn't loosen it).
- [U] Any run files, inside-looking or not: the same results as with none.
- [U] No changes and no edits: `N`, `S1[]`, `S2[]`. No changes and `inApp` only: `W`, `F-`, `[inApp]` (I3, G4, X7; Fable's ruling on Q7).
- Runs: [U].

**T-O4-23 A run file `parse_absolute` refuses fails closed**
- Verifies: I4, Z4, N1, O4-A7.
- Each row first asserts PABS refuses the bad value: `""`, `scripts/test.sh`, `test.sh`, `.\x.sh`.
- [U] DEF, run files `["C:/w/c1/ok.sh", <bad>]`, change `M:src/lib.rs`: `W`, `F+`, `[M:src/lib.rs cc]`.
- [U] The same with the bad run file first, alone, or repeated: equal results.
- [U] Lists `[]` and `[]`, bad run file alone, changes `[M:src/a.rs, A:docs/b.md]`: `W`, both `cc`, two causes.
- [U] Bad run file, no changes, no edits: `N`.
- Runs: [U].

**T-O4-24 Root and run file forms compare by parsed components**
- Verifies: I3, M5, Z4, X5.
- Lists `[]` and `[]`, change `M:scripts/test.sh`; every row gives `W`, class `cc`:

| Clone root | Run file |
| --- | --- |
| `C:/w/c1` | `C:\w\c1\scripts\test.sh` |
| `C:\w\c1` | `C:/w/c1/scripts/test.sh` |
| `c:/W/C1` | `C:\w\c1\scripts\test.sh` |
| `C:/w/c1` | `C:/w/c1/scripts\test.sh` (mixed slashes) |
| `C:/w/c1` | `C:/w/c1/scripts./test.sh` (trailing dot) |
| `C:/w/c1` | `C:/w/c1./scripts/test.sh` (trailing dot on the root's own component) |

- [U] Clone root `C:/w/c1/` (trailing slash), when PABS accepts it: results equal to `C:/w/c1`'s for the rows above. When PABS refuses it, the row follows T-O4-22.
- Runs: [U].

**T-O4-25 A run file beats a test-file match**
- Verifies: C1, C2, O4-Q1.
- [U] DEF, run file `C:/w/c1/tests/run.sh`: `A:tests/run.sh` gives `W` (not `AD`), cause `[A:tests/run.sh cc]`, `S1[tests/run.sh cc]`; `M:tests/run.sh` gives class `cc`.
- [U] Same run file, `A:tests/other.rs`: `AD` (only the exact path is check config).
- Runs: [U].

---

## Classes (C)

**T-O4-26 One class each; a path on both lists is check config**
- Verifies: C1, C2, C3, deep dive 7, O4-A4.
- [U] DEF, `A:tests/jest.config.js` (matches `tests/**` and `jest.config.*`): `W`, `F+`, cause `[A:tests/jest.config.js cc]`, `S1[tests/jest.config.js cc]`.
- [U] TF = `["**/*.yml"]`, CC = `[".github/workflows/**"]`: `A:.github/workflows/ci.yml` is class `cc`, `W`; `A:docs/a.yml` is `tf`, `AD`.
- [U] DEF, `M:src/lib.rs`: class `ot`, in `S2`, `N`.
- Runs: [U].

**T-O4-27 Malformed change paths are check config**
- Verifies: C4, N1, O4-Q1, O4-A11.
- [U] Each path below, with each status (`A`, `M`, `D`, `T`), under DEF and again under lists `[]` and `[]`, gives `W`, `F+`, one cause `[<status>:<path> cc]` with the path byte-equal, and `S1[<path> cc]`:

| Path | C4 form |
| --- | --- |
| `""` | empty |
| `"/abs"`, `"\\abs"` | leading slash |
| `"C:/x"`, `"C:x"`, `"a:b"`, `"tests/a.rs:s"` | `:` anywhere |
| `"a/../b"`, `"a\\..\\b"`, `".."`, `"tests/../tests/a.rs"` | `..` component |
| `"./a"`, `"."`, `"a/."`, `"tests/./a.rs"` | `.` component |
| `"a//b"`, `"a\\\\b"`, `"a/"`, `"a\\"` | empty component |
| `"a/.../b"`, `"a/. /b"`, `"a/.. /b"`, `"a/. ./b"` | empty after the trailing trim |
| `"a/   /b"`, `"   "` | whitespace-only component |
| `"\\\\srv\\x"`, `"//srv/x"` | leading slash (UNC) |
| `"a\0b"`, `"\0"`, `"tests/a.rs\0"` | NUL |

- [U] A malformed `A:` path never gives `AD`: DEF, `A:tests/../x.rs` (which a naive match would call a test file) gives `W`, class `cc`.
- Runs: [U].

**T-O4-28 Paths near C4's edge that are not malformed**
- Verifies: C4 (its list is closed), M3, N1.
- [U] Lists `[]` and `[]`. Each of these gives `N`, class `ot`, in `S2`: `..a`, `a..`, `...a`, `.github/x`, `a.b/c`, `a/.x`, ` a` (leading space), `a\tb` (a tab), `a\u{1}b`, `a\u{202E}b`, `tests/a b.rs`, `é/ü.rs`, one component of 4,096 `a`s, and 1,000 components `a/a/…/a` (C4 is Paril's closed set, PR 174).
- [U] DEF, `M:tests/..a.rs` and `M:tests/a..` are `W`, class `tf` (matched, not malformed).
- Runs: [U].

---

## The flag (G)

**T-O4-29 Existing tests modified, deleted or type-changed**
- Verifies: G1, G2, G6, X6, O4-A1.
- [U] DEF, each of `M:tests/a.rs`, `D:tests/a.rs`, `T:tests/a.rs`: `W`, `F+`, cause `[<status>:tests/a.rs tf]`, `S1[tests/a.rs tf]`, `S2[]`.
- [U] DEF, each of `M:pkg/x_test.go`, `D:pkg/x_test.go`, `T:pkg/x_test.go`: the same shape.
- [U] A tracked link checked out as a file (X4): `M:tests/link` and `T:tests/link` give `W`.
- Runs: [U].

**T-O4-30 New tests only**
- Verifies: G3, D1, O4-A2.
- [U] DEF, `[A:tests/new.rs, A:pkg/x_test.go, M:src/lib.rs]`: `AD`, `F-`, `[]`, `S1[tests/new.rs tf, pkg/x_test.go tf]`, `S2[src/lib.rs]`.
- [U] DEF, `[A:tests/new.rs]` alone: `AD`, `F-`, `[]`.
- Runs: [U].

**T-O4-31 Weakening wins over adding**
- Verifies: G2, G3, N2, O4-A10.
- [U] DEF, `[A:tests/new.rs, M:tests/a.rs]`: `W`, `F+`, one cause `[M:tests/a.rs tf]`, `S1[tests/new.rs tf, tests/a.rs tf]`.
- [U] The same changes reversed: `W`, the same cause, `S1` in the new order.
- [U] DEF, `[A:tests/new.rs, A:jest.config.ts]`: `W`, cause `[A:jest.config.ts cc]`.
- [U] DEF, `[A:tests/new.rs]` with `agentWrite`: `W`, `F+`, `[agentWrite]`.
- [U] DEF, `[A:tests/new.rs, A:/bad]`: `W`, cause `[A:/bad cc]`.
- Runs: [U].

**T-O4-32 Check config with every status**
- Verifies: G1, C1, O4-A4.
- [U] DEF, each of `A:jest.config.ts`, `M:jest.config.ts`, `D:jest.config.ts`, `T:jest.config.ts`, `A:packages/a/jest.config.js`, `A:.github/workflows/ci.yml`: `W`, `F+`, one cause with class `cc`.
- Runs: [U].

**T-O4-33 Renames are a delete and an add**
- Verifies: G5, I1, X5, O4-A3.

| Changes (DEF) | Expected |
| --- | --- |
| `[D:tests/a.rs, A:tests/b.rs]` | `W`, `[D:tests/a.rs tf]`, `S1[tests/a.rs tf, tests/b.rs tf]` |
| `[D:Tests/a.rs, A:tests/a.rs]` (case only) | `W`, `[D:Tests/a.rs tf]`, both in `S1` with their own spelling |
| `[D:tests/a.rs, A:src/a.rs]` (moved out) | `W`, `[D:tests/a.rs tf]`, `S1[tests/a.rs tf]`, `S2[src/a.rs]` |
| `[D:src/a.rs, A:tests/a.rs]` (moved in) | `AD`, `[]`, `S1[tests/a.rs tf]`, `S2[src/a.rs]` |
| `[D:jest.config.js, A:jest.config.ts]` | `W`, two causes, both `cc` |
| `[D:pkg/x_test.go, A:pkg2/x_test.go]` | `W`, `[D:pkg/x_test.go tf]` |

- Runs: [U].

**T-O4-34 Changes outside the surface don't move the flag**
- Verifies: G3, G4, C3, X3.
- [U] DEF, `[M:src/lib.rs, D:README.md, T:src/link, A:.gitmodules, A:package.json, A:docs/new.md]`: `N`, `F-`, `[]`, `S1[]`, all six in `S2` in order.
- [U] CC = `[".gitmodules"]`, `A:.gitmodules`: `W`, class `cc` (a path like any other, X3).
- [U] DEF, `[A:tests/new.rs, M:src/lib.rs, D:src/old.rs]`: `AD`.
- Runs: [U].

**T-O4-35 Config edit facts**
- Verifies: E1 to E3 (as facts), E5, G1, G6, G7, X7, O4-A8.
- [U] DEF, no changes. Every combination of the three facts:

| `inApp` | `agentWrite` | `outside` | Flag | Floor | Causes |
| --- | --- | --- | --- | --- | --- |
| - | - | - | `N` | `F-` | `[]` |
| x | - | - | `W` | `F-` | `[inApp]` |
| - | x | - | `W` | `F+` | `[agentWrite]` |
| - | - | x | `W` | `F+` | `[outside]` |
| x | x | - | `W` | `F+` | `[inApp, agentWrite]` |
| x | - | x | `W` | `F+` | `[inApp, outside]` |
| - | x | x | `W` | `F+` | `[agentWrite, outside]` |
| x | x | x | `W` | `F+` | `[inApp, agentWrite, outside]` |

- [U] Every row, sections `S1[]` and `S2[]` (D3: edits are in neither section).
- [U] The same eight rows with the change `M:src/lib.rs`: the same flag, floor and causes, and `S2[src/lib.rs]`.
- [U] The same eight rows with `A:tests/new.rs`: the first row gives `AD`; every other row gives `W` with only the edit causes (the added test is never a cause) and the floor as in the table.
- Runs: [U].

**T-O4-36 The floor ignores `inApp` alone**
- Verifies: G6, N3, S18, O4-A8.

| Input (DEF) | Expected |
| --- | --- |
| `inApp`, `M:tests/a.rs` | `W`, `F+`, `[M:tests/a.rs tf, inApp]` |
| `inApp`, `A:jest.config.ts` | `W`, `F+` |
| `inApp`, `A:tests/new.rs` | `W`, `F-`, `[inApp]` |
| `inApp`, `M:src/lib.rs` | `W`, `F-`, `[inApp]` |
| `inApp`, `M:a//b` | `W`, `F+` |
| `inApp`, refused clone root `w/c1`, `M:src/lib.rs` | `W`, `F+` |
| `inApp`, run file `C:/w/c1/s.sh`, `M:s.sh` | `W`, `F+` |

- Runs: [U].

**T-O4-37 Causes: content and order**
- Verifies: G7, G1, I1.
- [U] DEF, all three edits, changes `[M:src/x.rs, A:jest.config.ts, A:tests/new.rs, D:tests/a.rs, M:/abs, T:pkg/y_test.go]`: causes exactly `[A:jest.config.ts cc, D:tests/a.rs tf, M:/abs cc, T:pkg/y_test.go tf, inApp, agentWrite, outside]`.
- [U] The same changes in reverse order: path causes in the reversed order, edit causes still last in G7's order.
- [U] An `AD` result and an `N` result have `causes` empty (T-O4-30, T-O4-34).
- Runs: [U].

**T-O4-38 No changes and no edits**
- Verifies: G4, X7.
- [U] DEF, no changes, no edits: `N`, `F-`, `[]`, `S1[]`, `S2[]`.
- [U] Lists `[]` and `[]`, run files inside the clone, no changes, no edits: the same.
- Runs: [U].

**T-O4-39 The flag follows the model**
- Verifies: G1 to G7, C1 to C4, N1, N2, N3.
- [P] Over generated inputs (GG valid lists, GRT roots with one in twenty refused by PABS, GR run files with one in twenty refused, 0 to 30 changes from GP with malformed ones included, random statuses, random edit facts): the result equals the model computed in the test from the spec alone. Class: `cc` when the root or any run file is refused (I3, I4), or the path is malformed by C4 (re-implemented in the test from C4's text), or a `checkConfig` entry matches (MATCH), or a run file inside the clone has equal keys; else `tf` when a `testFiles` entry matches; else `ot`. Causes, flag and floor from G1, G2, G3, G4, G6 and G7. Sections from D1 and D2.
- [P] Over the same generator, widened to arbitrary strings for paths, roots and run files (0 to 10,000 characters, any Unicode scalar, NUL included), `guard` never panics and always returns a result (N1: nothing fails open by aborting).
- Runs: [P].

**T-O4-40 The surface only grows the flag**
- Verifies: N1, N2, G2, G3.
- Rank: `N` below `AD` below `W`; `F-` below `F+`.
- [P] For a generated input, each of these never lowers the flag's rank or `raisesFloor`, and never removes a cause (compared by path and status, since a cause's class may go from `tf` to `cc`): adding an entry to either list; adding a run file; turning an edit fact on; making the clone root one PABS refuses; appending a change. (Adding a `checkConfig` entry can turn `AD` into `W`; adding a `testFiles` entry can turn `N` into `AD` or `W`; neither ever goes down.)
- Runs: [P].

---

## The diff split (D)

**T-O4-41 Two sections, in input order**
- Verifies: D1, D2, D3, O4-A2.
- [U] DEF, `[M:src/a.rs, A:tests/n.rs, M:README.md, D:jest.config.js, A:pkg/z_test.go, M:docs/x.md]`, `agentWrite`: `S1[tests/n.rs tf, jest.config.js cc, pkg/z_test.go tf]` with statuses `A`, `D`, `A`; `S2[src/a.rs, README.md, docs/x.md]` with statuses `M`, `M`, `M`; neither section holds `agentWrite`.
- [U] Added tests show in the first section even when the flag is `AD` (D1: "added tests show there too").
- Runs: [U].

**T-O4-42 Sections partition the changes**
- Verifies: D1, D2, N1.
- [P] Over T-O4-39's generator: the two sections together hold exactly the input changes, each once, as a multiset; each section is a subsequence of the input; every first-section entry's class is `cc` or `tf` and every rest entry's model class is `ot`.
- Runs: [P].

---

## Edge cases (X)

**T-O4-43 Empty surface**
- Verifies: X1, X9, O4-A9, deep dive 7 ("an empty gate surface").
- [U] Lists `[]` and `[]`, no run files, no edits, `[M:tests/a.rs, D:jest.config.ts, A:.github/workflows/ci.yml, M:src/lib.rs]`: `N`, `F-`, `[]`, `S1[]`, `S2` all four in input order.
- [U] The same with run file `C:/other/x.sh` (outside): the same result.
- [U] The same changes plus run file `C:/w/c1/scripts/test.sh` and `M:scripts/test.sh`: `W`, one cause `[M:scripts/test.sh cc]`.
- [U] The same changes plus `M:a//b`: `W`, one cause, class `cc`.
- [U] The same changes plus `outside`: `W`, `F+`, `[outside]`.
- [U] No run files at all (as under PowerShell, X9), DEF lists, `M:scripts/test.sh`: `N`, in `S2`.
- Runs: [U].

**T-O4-44 Order and repeats of run files and list entries change nothing**
- Verifies: X8, N4, O4-A13.
- [U] DEF against TF reversed, CC reversed, `tests/**` given twice, and run files `["C:/w/c1/a.sh", "C:/other/b.sh", "C:/w/c1/a.sh"]` against `["C:/other/b.sh", "C:/w/c1/a.sh"]`, over changes `[M:a.sh, A:tests/n.rs, M:jest.config.ts, M:src/x.rs]`: equal results.
- [P] Over T-O4-39's generator: shuffling either list, shuffling the run files, and repeating any entry or run file gives a result equal to the original's.
- [P] Shuffling the changes permutes `S1`, `S2` and the path causes the same way and leaves the flag, `raisesFloor` and the edit causes unchanged.
- Runs: [U] + [P].

**T-O4-45 Same input, same result; nothing depends on the machine**
- Verifies: L2, M3, N4, O4-A13.
- [U] One DEF input with every class, a run file and two edits, called 100 times: every result equal.
- [U] Clone root `Q:/no/such/c1` (a drive that doesn't exist) with run files rebased onto it, against R0: equal results (nothing is resolved on disk).
- [U] Two surfaces built from the same lists: equal results for the same input.
- Runs: [U].

**T-O4-46 Duplicate change entries are both kept**
- Verifies: N1, D2, Z8, Z9.
- [U] DEF, `[M:tests/a.rs, M:tests/a.rs]`: `W`, two causes, `S1` holds both entries.
- [U] DEF, `[M:tests/a.rs, M:TESTS/A.RS]`: two causes, each with its own spelling.
- [U] Each entry is classed on its own: DEF, `[A:tests/a.rs, M:TESTS/A.RS]` gives `W` with one cause `[M:TESTS/A.RS tf]` and both in `S1`; `[A:tests/a.rs, A:tests/a.rs]` gives `AD`, `[]`, both in `S1`.
- [U] Lists `[]` and `[]`, run file `C:/w/c1/s.sh`, `[M:s.sh, M:S.SH, M:src/x.rs, M:src/x.rs]`: `W`, two causes (`s.sh`, `S.SH`, both `cc`), `S2[src/x.rs, src/x.rs]`.
- Runs: [U].

---

## Test files present (G8)

**T-O4-47 `has_test_files`**
- Verifies: G8, M1 to M4, C4, O4-Q5, O4-A14, AGY-O4-P1.
- [U] With TF and CC as DEF:

| Paths | Expected |
| --- | --- |
| `["src/a.rs", "pkg/x_test.go"]` | true |
| `["src/a.rs"]` | false |
| `[]` | false |
| `["TESTS/x"]` | true |
| `["../tests/x"]` | false (malformed, skipped) |
| `["/tests/x"]`, `["tests/a:b"]`, `["tests/"]`, `["tests//a"]`, `["tests/a\0"]` | false each (malformed, skipped) |
| `["", "tests/a.rs"]`, `["../x", "pkg/x_test.go"]` | true (the good path counts) |
| `["crates/x/tests/a.rs"]` | false (anchored, M2) |
| `["a/b/c/x_test.go"]`, `["tests\\a.rs"]`, `["tests./a.rs"]` | true |
| `["jest.config.ts"]`, `["scripts/test.sh"]` | false (not `testFiles`; no run files here) |
| `["tests/jest.config.js"]` | false (matches both lists, so check config, C2) |

- [U] O4-A14's own row: TF DEF, `checkConfig = ["**/jest.config.js"]`, paths `["tests/jest.config.js"]`: false.

- [U] With `testFiles` `[]`: false for every row.
- Runs: [U].

**T-O4-48 A path on both lists doesn't count**
- Verifies: G8, C2, AGY-O4-P1 (Paril, 18 Dec: (a)), O4-A14.
- [U] TF and CC as DEF, paths `["tests/jest.config.js"]`: false.
- [U] Paths `["tests/jest.config.js", "tests/a.rs"]`: true (the second path is a test file only).
- [U] TF = `["**/*.yml"]`, CC = `[".github/workflows/**"]`: `[".github/workflows/ci.yml"]` gives false; `[".github/workflows/ci.yml", "docs/a.yml"]` gives true.
- [U] TF DEF, CC `[]`: `["tests/jest.config.js"]` gives true (no `checkConfig` entry to exclude it).
- [U] The answer equals the guard's view: for each row, `has_test_files` is true exactly when the guard, on the same lists with R0, no run files and the paths all added, puts some path in `S1` with class `tf`.
- Runs: [U].

**T-O4-49 `has_test_files` agrees with the guard**
- Verifies: G8, M1 to M4, C4.
- [P] Over generated lists and path lists (GP, malformed included): with P the paths minus the malformed ones, `has_test_files(surface, paths)` equals "some path of P matches a `testFiles` entry and no `checkConfig` entry" (MATCH), and equals "the guard on the same surface, root R0, no run files, no edits, and P all added, classes some path `tf`" (G8 as C2, AGY-O4-P1).
- [P] Adding a `checkConfig` entry never turns false into true.
- [P] Adding a malformed path to the input never turns false into true.
- [P] No call panics, for any path string, including arbitrary bytes made valid UTF-8 and strings of 0 to 10,000 characters.
- Runs: [P].

**T-O4-50 `has_test_files` takes no clone root and no run files**
- Verifies: G8, O4-Q5.
- [S] Its public signature has no clone-root, run-file or edit parameter.
- [U] The same lists and paths give the same answer whatever surface the lists came from, and the answer never depends on any root (none is passed).
- Runs: [S] + [U].

---

## Size (O4-A16)

**T-O4-51 50,000 changes against 200 entries per list**
- Verifies: O4-A16, N1, the noisy-runners rule.
- Input, fixed seed: 200 `testFiles` and 200 `checkConfig` entries, none a catch-all, a mix of `**/name*/**`, `*.ext`, `a/b/**`, `[ab]x.*` and `name/` shapes; 100 run files inside R0 and 100 outside; no edits. Two change sets of 50,000 each, paths 2 to 8 components:
  - **worst**: no change matches any entry or run file, so every entry is tried for every change;
  - **mixed**: about 5% match `testFiles`, 1% match `checkConfig`, 0.2% are run files, all four statuses.
- [U] Correctness, untimed: both results put all 50,000 changes in the sections (SH-PART). For a fixed 1,000-change sample of each set, the classes equal the model's (T-O4-39).
- [U] Timing: the constructor runs once outside the timer. For each set, take the best of 3 `guard` calls in the test profile CI uses; the best is under 30 s (the bound this document sets, A16; Fable's ruling on Q6). The test prints the three times and never compares two single times.
- Runs: [U].

**T-O4-52 Hostile patterns and paths finish**
- Verifies: O4-A16, N1, I2 (a user list reaches P2.1's matcher).
- Each entry first passes `validate_repo_glob`; if it doesn't, the row asserts that the constructor refuses it and stops there.
- [U] `testFiles` = one entry of `**/` repeated to 297 characters followed by `zz`, change `M:` a path of 2,000 components `a/a/…/a/y`: answers `N`; best of 3 under 10 s.
- [U] `testFiles` = `*a*a*a…*b` of 300 characters, change `M:` one component of 4,096 `a`s: answers `N`; best of 3 under 10 s.
- [R] A failure of T-O4-52 is filed against P2.1's matcher, not fixed in O4, and the bound is never edited by the coder (Fable's ruling on Q6).
- Runs: [U] + [R].

---

## Bare folder names (O4-T1)

**T-O4-53 A bare folder name matches a file of that name and what is below such a folder**
- Verifies: M1, M4, O4-T1 (Paril, 18 Dec: (b), a hint line only; the matcher is unchanged).
- [U] TF = `["tests"]`, CC = `[]`: `M:tests` (a file) gives `W`, class `tf`; `M:a/tests` (a file) gives `W` (no slash: any depth); `M:tests/x.rs` and `M:a/tests/x.rs` give `W` and `A:tests/new.rs` gives `AD` (below a folder of that name); `M:tests2/x.rs` gives `N`.
- [U] CC = `["node_modules"]`, TF = `[]`: `M:node_modules/.bin/eslint` gives `W`, class `cc`.
- [U] TF = `["tests/"]` and TF = `["tests/**"]`, for contrast: `M:tests/x.rs` gives `W` under both.
- The rows below a folder said `N` until automation. P2.1's matcher covers a matched folder's contents whatever the pattern's form, so by M1 the matcher wins and the rows were wrong. M4 now says so, and O4-T1's hint is on hold until Paril rules again (Fable, 19 Dec).
- Runs: [U].

---

## Count

55 cases, T-O4-01 to T-O4-55. [U]: 03 to 07, 09 to 16, 18 to 38, 41, 43 to 48, 50 to 53, 55 (some with [S], [P] or [R] parts); [P]: 07, 17, 39, 40, 42, 44, 49, 54, 55; [S]: 01, 02, 03, 04, 08, 50; [I]: 02; [R]: 01, 02, 04, 08, 52. No case carries a PENDING tag: AGY-O4-P1 and O4-T1 were decided on 18 Dec.

## Coverage map (spec clause to cases)

| Clause | Cases |
| --- | --- |
| L1 | 01 |
| L2 | 01, 45, SH-DET |
| L3 | 02, 54 |
| L4 | 03 |
| L5 | 01 |
| I1 | 33, 37, SH-VERB |
| I2 | 05, 06, 07, 08, 09, 52, 55 |
| I3 | 22, 24 |
| I4 | 21, 23 |
| I5 | 35 |
| M1 | 10, 14, 16, 17, 53 |
| M2 | 10, 11, 13, 17 |
| M3 | 15, 18, 24, 45 |
| M4 | 12, 10, 53 |
| M5 | 18, 19, 20, 24, 25 |
| C1 | 18, 25, 26, 32 |
| C2 | 25, 26, 29 |
| C3 | 26, 34 |
| C4 | 27, 28, 47 |
| G1 | 29, 32, 35, 37, 39 |
| G2 | 29, 31, 39, SH-FLAG |
| G3 | 30, 31, 34, 39, SH-FLAG |
| G4 | 34, 38, SH-FLAG |
| G5 | 33 |
| G6 | 35, 36, 39, SH-FLOOR |
| G7 | 35, 37, SH-CAUSE, SH-VERB |
| G8 | 47, 48, 49, 50 |
| E1, E2, E3 (as facts) | 35, 36 |
| E4 | not O4's to test: the window is the caller's (O3 W3) |
| E5 | 35 |
| D1 | 30, 41 |
| D2 | 41, 42, 46, SH-PART, SH-VERB |
| D3 | 35, 41 |
| D4 | not O4's (O5, O6) |
| X1 | 22, 27, 43 |
| X2 | 19, 27 |
| X3 | 34 |
| X4 | 29 |
| X5 | 14, 18, 24, 33 |
| X6 | 29 |
| X7 | 35, 38 |
| X8 | 21, 44 |
| X9 | 43 |
| W1 to W5 | callers' (O3, O5, O6, O9c); O4's side of W3 ("none" lists) is 06, 43 |
| N1 | 05, 22, 23, 27, 40, 42, 46 |
| N2 | 31, 40, SH-CAUSE |
| N3 | 36, SH-FLOOR |
| N4 | 01, 44, 45 |
| N5 | 02 |
| N6 | 04 |
| O4-A1 | 29 |
| O4-A2 | 30, 41 |
| O4-A3 | 33 |
| O4-A4 | 26, 32 |
| O4-A5 | 14 |
| O4-A6 | 10, 11, 12, 13 |
| O4-A7 | 18, 19, 20, 21, 22, 23, 24 |
| O4-A8 | 35, 36 |
| O4-A9 | 43 |
| O4-A10 | 31 |
| O4-A11 | 27 |
| O4-A12 | 05, 07, 08, 55 (` tests/**` and `tests/** ` in 05) |
| O4-A13 | 44, 45, SH-DET |
| O4-A14 | 47, 48 |
| O4-A15 | 02 |
| O4-A16 | 51 (52 is a measured case outside A16), 54 (the matcher change its note asks for) |
| O4-Q1 | 18, 25, 27 |
| O4-Q2, O4-Q3, O4-Q6 | 35 (the facts); their bookkeeping is O3's |
| O4-Q4 | 18, 21 (run files as given); building them is O3's |
| O4-Q5 | 47, 50 |
| O4-Q7 | 06 (empty lists); the call itself is O6's |
| Z1 | 21 |
| Z2, Z3, Z5 | callers' (O3 W3, O6 I5) |
| Z4 | 19, 22, 23, 24 |
| Z6 | 05, 07, 09 |
| Z7 | 13 |
| Z8 | 15, 33, 46, SH-VERB |
| Z9 | 46 |
| Z10 | 05, 07, 09 |
| Z11 | 20 |
| AGY-O4-P1 (decided (a)) | 47, 48, 49 |
| O4-T1 (decided (b)) | 10 (two rows), 53; the hint copy is O9's and O7's |

Not covered here, by design: how O3 builds the edit facts and the run files (E1 to E4's bookkeeping, I4's engine call, Z1's "as written" construction, Z2, Z3), O6's call on Mark done and Bring back now with acknowledged lists (W3, Z5), the floor's levels (G6's `approve` is O6's), O5's diff caps and order (D4), and the PowerShell limit, where the caller passes no run files (X9; O4 only sees an empty list). O4 has no crash or restart path of its own: it is pure and keeps no state, and the edit facts survive a restart in O3's `configEdited` records (O3 W3; the rejected "restart loses the edit facts" finding).

## Spec questions (ruled by Fable, 18 Dec)

- **Q1** Which side of AGY-O4-P1 is the default: FOLLOWS AGY-O4-P1, which Paril decided on 18 Dec as (a): a path counts only when it matches `testFiles` and no `checkConfig` glob (T-O4-47 to 49).
- **Q2** Paths below a no-slash pattern: TEST-ONLY. M1 and M4 are clear (P2.1's matcher, matched as a file, no resolver); the answers are pinned (T-O4-10). Automation found the pinned answers wrong: the matcher does cover what is below a folder such a pattern names (T-O4-10, T-O4-53). The user-facing gap became O4-T1, which Paril decided on 18 Dec as (b), a hint line only; its premise was this wrong answer, so the hint is on hold until he rules again (Fable, 19 Dec; T-O4-53).
- **Q3** Paths in causes and sections: SETTLED as Z8 (G7, D2): carried exactly as given, keys only compare (SH-VERB, T-O4-15).
- **Q4** Duplicate change entries: SETTLED as Z9 (D2): both kept, each once, each classed on its own (T-O4-46).
- **Q5** Leading or trailing whitespace in an entry: SETTLED as Z10 (I2, O4-A12): refused by `validate_repo_glob` and so by the constructor; the caps stay O1's file checks (T-O4-05, 07, 09).
- **Q6** The timing bounds: TEST-ONLY. 30 s best of 3 under the noisy-runners rule for A16 (T-O4-51); T-O4-52 stays a measured case outside A16, and a failure there is filed against P2.1's matcher, never edited by the coder.
- **Q7** A refused root with no changes: TEST-ONLY. As written (I3, G4, X7): `none` with no change and no edit (T-O4-22, 23).
- **Q8** Control characters and a leading space: TEST-ONLY. C4 is Paril's closed set; such paths are real, distinct paths, matched normally (T-O4-28).
- **Q9** Trimmed keys: TEST-ONLY. M3's keys apply to change paths and to Z4's root comparison (T-O4-15, 24).
- **Q10** A change at a folder run file's path: SETTLED as Z11 (M5): still that run file, so check config (T-O4-20).
