# Spec O4: the gate surface and the test-change guard

**Status:** Fable- and Antigravity-reviewed; Paril answered every open item 18 Dec by accepting the recommendations (PR content not yet reviewed by him). Earlier: reviewed and decided by Paril, 13 Dec (PR 174 review); base main 9d36957, on the decided O1 spec (a9dbe86, cb7994c). O4-Q1 to O4-Q7 are settled under Decisions at the end, with Paril's review tightenings written in. The `O4-` prefix keeps them apart from Paril's Q1 to Q15 of 11 Dec, which plain "Qn" means here.

**Package:** O4 of V2.3 (issue #138), in the [package plan](../plans/v2.3-packages.md) of 11 Dec. **Decided design:** [onboarding-and-gates.md](../deep-dives/onboarding-and-gates.md) sections 6, 7, 11 and 12; Paril's calls Q6, Q9 and Q14; the reviewer's settled items S6, S18, S21, S22 and S23, and structural call B1 (Paril, no veto, 11 Dec); [architecture.md](../architecture.md) section 4 (the test-change guard), section 6 (reward rule 3) and the N10 row. **Builds on:** P2.1 (the glob matcher R2, path normalisation A2, the run file A4, PowerShell E5), A1 (`runs_file` and `run_files` V2, S2a to S2f, the golden verdict files A1-A1), P2.2 (clone config W4, read-only reasons N1, harness git G6 and G7, K1, K4), P2.5 (the start commit O2, one commit per task M1, the `finished` record C3), O1 (the lists C3 and C4, readers I1, I3 and I4).

## What this package delivers

One pure function in `svapna-policy`. It takes what a task changed against its start commit, the user's two gate-surface lists, the gate commands' own files, and facts about edits to svapna's own config while the task was open. It returns the guard's flag (`weakening`, `adding` or `none`), whether the flag raises the review floor, the causes, and the change split into "tests and check config" and the rest. A second small function, `has_test_files`, says whether a list of paths holds any test file. O3 calls them and records the results; O6 turns the flag into the floor and the review card's sections; O5 reads the split.

O4 runs nothing, reads no file and calls no git. One PR, size S, with no spike first (plan, O4).

## Where it lives (L)

- **L1 Module.** A new module in `crates/policy/src/`, beside `glob.rs` (B1). It uses P2.1's matcher and path keys inside the crate, so neither has to become public for O4.
- **L2 Pure.** No file system, process, network, clock or randomness, like the rest of the crate (P2.1 I). The same input always gives the same result, in the same order.
- **L3 No verdict change.** O4 only adds public types and functions. `Verdict`, `CommandReport`, `Rule`, the engine and `BUILTIN_RULES` are unchanged, and A1's golden verdict files (`crates/policy/tests/fixtures/a1/`, A1-A1) stay byte-identical (B1; plan, O4).
- **L4 Names.** The flag's values, `weakening`, `adding` and `none`, are the record's (deep dive 12), and `has_test_files` is Paril's (PR 174 review). Every other name in this spec is descriptive; the code may choose its own.
- **L5 Tests** live in the same crate (plan, O4).

## Inputs (I)

Type sketch: `{ changes: [{ path, status }], lists, cloneRoot, runFiles: [path], edits: { inApp, agentWrite, outside } }`.

- **I1 Changes.** The task's changed paths against its start commit (P2.5 O2), each with its status: `added`, `modified`, `deleted` or `typeChanged`. They are P2.2 K4's list for the tree O3 takes after layer 4 (S23): repo-relative, forward slashes, as git stores them. There is no rename status: P2.2 compares with no rename detection, so a rename is a delete and an add (P2.5 C3). Paths K1 leaves out (K4's `skipped`) are not changes.
- **I2 Lists.** O1's `testFiles` and `checkConfig` (O1 C3), as arguments (plan, O4). They come in compiled by O4's constructor, which first applies `svapna_policy::validate_repo_glob` (O1 C4, O1-Q13) and then compiles with P2.1's matcher. So it refuses everything O1 C4 refuses: an empty or whitespace-only entry; leading or trailing whitespace (Z10); one that doesn't compile (`!` negation, an unclosed `[`, a `..` component); `~`, `~/` or `~\`; a drive prefix; a `:` anywhere (`C:foo`); a UNC prefix `\\` or `//`; a control character other than tab (O1 C5); and a bare `/`, `\` or `/.`. An entry it refuses fails the constructor, so the guard never runs with an entry dropped. An `ok` config can't hold one (O1 C8). Whichever of O1's PR1 and O4 merges first carries `validate_repo_glob`; O4's constructor applies that function only, and the length and count caps are O1's (Z6).
- **I3 Clone root.** The clone's root as a normalised absolute path, in the form the engine's context holds it (P2.1 I, A2). It anchors relative patterns (M2) and tells which run files are inside the clone (M5). If it isn't a valid absolute path (P2.1's `parse_absolute` refuses it), the guard fails closed rather than ignore the run files: every change is check config, so any change gives `weakening` (Paril, PR 174 review). "Inside the clone root" compares the parsed root and its components, never a string prefix (Z4).
- **I4 Run files.** For every layer 3 and layer 4 command in the config, whether or not it ran, every run file the engine reports for it: the `runs_file` of each simple command and each `run_files` entry (A1 V2). They come from a report made in `Mode::Auto` in every chat mode, from the check's working folder: in an Auto chat, the one O3 makes for S19; elsewhere, an engine call with no `KnownRun` whose verdict is not used (O4-Q4). Run files are the union of the engine's resolved paths and each script path as the command names it, resolved lexically against the check's folder under the clone root, so a link put where a tracked script was can't hide the tracked path (Z1). They are normalised absolute paths (P2.1 A2) and may lie outside the clone. A run file `parse_absolute` refuses fails closed: every change is check config, as I3 does for a bad clone root (Z4).
- **I5 Config edits.** Three facts about svapna's own config while the task was open: `inApp`, `agentWrite` and `outside` (E).

## Matching (M)

- **M1 Matcher.** Globs match with P2.1's matcher (R2), case-insensitively, on normalised repo-relative paths (S22). There is no other matcher and no other case folding.
- **M2 Anchoring.** A change's path is joined to the clone root, and the clone root is the base for relative patterns, as the workspace is in R2. A pattern with no slash, or only a trailing one (`*_test.go`, `fixtures/`), matches at any depth. One with a leading or middle slash (`/jest.config.js`, `src/auth/**`) is anchored at the clone root. `~`, drive, `:` and UNC patterns never reach O4 (I2; O1 C4). The clone root's own components never take part in matching: only components below it are compared with a pattern (Z7). A pattern made only of `**` (`**`, `**/`, `/**`, `/**/`) matches every change, root-level files included, because P2.1's matcher counts its base as a matched folder for such a pattern, and M1 allows no second rule.
- **M3 Lexical only.** A change's path is split at `/` and `\`, which R2 treats alike, its components lose trailing dots and spaces, and they are compared by P2.1's case-folded keys (A2). It is never resolved on disk: a deleted path no longer exists, and O4 reads nothing.
- **M4 As a file.** A change is matched as a file. A pattern ending in `/` matches what lies below a folder of that name, never a file of that name (R2). A pattern that matches a folder above a change matches the change, whatever the pattern's form: `tests` covers `tests/a.rs` and `a/tests/b.rs` as well as a file named `tests` (R2, as in gitignore). A pattern ending in `/**` also matches a file of the folder's name: `tests/**` matches a file `tests`, since `**` matches no component as well as any number (R2). gitignore differs here; M1 allows no second rule. Only a trailing `/` leaves the file out.
- **M5 Run files by exact path.** A run file inside the clone root is made repo-relative. A change is that run file when the two paths have the same keys (M3). A run file outside the clone is ignored (S21: "inside the clone"). A run file is never used as a folder prefix: one that names a folder (A1 S2b) or the clone root matches no change below it. A change at exactly that path (equal keys) is still that run file, so check config (Z11).

## Classes (C)

Each change gets exactly one class.

- **C1 Check config:** the path matches a `checkConfig` glob, or it is a run file inside the clone (M5). Run files count as check config, so any status flags them (O4-Q1).
- **C2 Test file:** the path matches a `testFiles` glob and is not check config. A path on both lists is check config, since the check-config rule covers every status (deep dive 7).
- **C3 Other:** every other change.
- **C4 Malformed path.** A change's path is malformed when, split at `/` and `\`, any component is empty before or after M3's trailing dot and space trim (so the empty path, `a//b`, `a/`, `a/.../b` and `a/   /b` count); when it starts with `/` or `\`; when it holds a `:` anywhere; when it has a `.` or `..` component; or when it holds a NUL. git can't give one (P2.2 K4). A malformed change is check config, so the guard fails closed (Paril, PR 174 review; O4-Q1).

## The flag (G)

Type sketch: `{ flag: weakening | adding | none, raisesFloor, causes: [cause], sections }`. A cause is `{ path, status, class }` or `{ edit: inApp | agentWrite | outside }`.

- **G1 Weakening causes** (deep dive 7, Q9):
  - a test file (C2) with status `modified`, `deleted` or `typeChanged`. Each of these statuses means the file existed at the start commit;
  - a check-config path (C1) with any status, `typeChanged` included;
  - each config edit fact that is true (E).
- **G2 `weakening`** when there is at least one weakening cause.
- **G3 `adding`** when there is no weakening cause and at least one test file (C2) has status `added`. Deep dive 12 calls this the gate-surface flag, so changes outside the surface don't affect it.
- **G4 `none`** otherwise, including a task with no changes and no edits.
- **G5 Renames.** A rename is a delete of the old path and an add of the new one (I1). So renaming or moving an existing test file is `weakening`, because its old path is `deleted`, even when only the letter case changes. The plan's "likely delete plus add, so weakening" holds.
- **G6 Floor.** `raisesFloor` is true when any weakening cause other than `inApp` is present. A flag whose only cause is `inApp` is for reward only (S18; deep dive 7: "unless the only cause is a user edit in the app"). The level it raises to, `approve`, is O6's (deep dive 11).
- **G7 Causes** list every weakening cause: path causes in change order (I1), then edit causes in the order `inApp`, `agentWrite`, `outside`. An `adding` or `none` result has no causes. Every path in a cause or a section is carried exactly as given in I1: no case change, slash change or trim. Keys (M3) are used only to compare (Z8).
- **G8 Test files present.** `has_test_files` takes `testFiles` and `checkConfig` (I2) and a list of repo-relative paths, and answers whether any path matches a `testFiles` glob and no `checkConfig` glob (M1 to M4), as C2 does (Paril, 18 Dec, AGY-O4-P1). It takes no clone root, since it uses no run files. A malformed path (C4) in its input is skipped, which can only make the answer false: safe for reward. O3 passes the start commit's files (P2.2's `ls-tree`) and records the answer as deep dive 12's "whether test files existed at the start commit" (O4-Q5).

## Edits to svapna's own config (E)

svapna's config lives in svapna home, outside every clone (O1 C1; deep dive 1), so it never shows in a task's changes. It is on the surface (deep dive 7, S21) only through these facts, which the caller passes (I5).

- **E1 `inApp`:** the app wrote the config (O1 W; O1 I3 cause `set`) while the task was open. It flags `weakening` for reward only (S18). Only a write that changes `test`, `constraint`, `criteria`, `testFiles` or `checkConfig` counts (O4-Q3).
- **E2 `agentWrite`:** the user allowed, at the always-ask prompt (P2.1 R5), an agent action that writes the config file or its state file (O1 I4). It flags `weakening` and raises the floor (S18). Any write counts, even one that leaves the bytes unchanged (S18: "an agent write to the config"). A write to the state file counts too (O4-Q3).
- **E3 `outside`:** the caller keeps the config's expected hash and state, starting from the task's start (O1 I1) (Z2). An app write (E1) sets it. An acknowledgement (O1 P3, I3 cause `acknowledged`) sets `outside` when the hash differs from the expected one, then sets the expected value. A read in the window (E4; O1 H3, I3 cause `read`) sets `outside` when the hash differs from the expected one, or the state is `changedOutside` or `unreadable` while the expected state was `ok`. So accepting a hold that was already there when the task started flags nothing, and an outside edit that puts back the bytes the task started with, after an app write, still flags. It flags `weakening` and raises the floor, as E2 does: svapna can't tell who made the change, and a shell command can write the file without naming it (P2.1 F4; O1 Y3) (O4-Q2, with Paril's PR 174 fix). Any change counts. This bookkeeping is O3's, tested there.
- **E4 Window.** An edit counts when it lands between the task's start (P2.5 O2) and the caller's call to O4 (W1) (O4-Q6). The facts are those stored while the task was open, and the last call before the close is the one that counts: an edit during a `NOT_DONE` retry is counted, and an abandoned task collects no edits made after its close before its Bring back now (Z3).
- **E5** The facts are booleans: several edits of one kind give the same result as one.

## The diff split (D)

- **D1 Two sections.** "Tests and check config" holds every change classed test file or check config (C1, C2), whatever its status, so added tests show there too (deep dive 7: "They show in the review's test section"). "The rest" holds every other change (C3).
- **D2** Every change is in exactly one section, once, in change order (I1). Each change in the first section carries its class. Paths are carried as given (G7). Two entries with the same path, or with equal keys, are both kept, each once, each classed on its own (Z8, Z9).
- **D3** Config edits (E) are not paths and are in neither section; the causes carry them (G7).
- **D4 Readers.** O5 builds the judge's diff from the sections (Q10, S14), and the review card shows the first section on its own (deep dive 11, through O6). Caps, order inside O5's budget, "changed by checks" (S23), critical paths and P2.8 G7's risky paths are theirs, not O4's.

## Edge cases (X)

- **X1 Empty surface.** With both lists empty, only run files, malformed paths (C1, C4) and config edits (E) can flag (deep dive 7). With no run file inside the clone either, the flag is `none` unless an edit fact is true, and the first section is empty.
- **X2 Outside the clone.** Changes are repo-relative by construction (I1); a malformed one is check config (C4). A run file outside the clone is ignored (M5). Ignored files, such as a rewritten `node_modules/.bin/eslint`, are in no tree, so the guard can't see them: the limit deep dive Risks accepts.
- **X3 Submodules** can't reach O4. A repo with a `.gitmodules` file or a submodule entry at its base commit gets a read-only chat (P2.2 N1), and K1 never commits a submodule entry or a nested repository (P2.2 G6). A `.gitmodules` file a task adds is a path like any other.
- **X4 Links.** K1 never commits a new link entry (P2.2 G7, K1). A link already tracked at the start commit, checked out as a plain file (`core.symlinks = false`, P2.2 W4), is matched by its path like a file: editing it is `modified`, and a change between link and file is `typeChanged`.
- **X5 Case.** `SRC/Auth/x` matches `src/auth/**`, and the pattern `Tests/**` matches `tests/a.rs` (S22). The run file `C:\W\C1\Scripts\Test.sh` is the change `scripts/test.sh` (M5). A case-only rename is a delete and an add (G5).
- **X6 Deleted and type-changed tests** are `weakening` (G1). A test file added and then deleted within the task is not in the change at all.
- **X7 No changes.** The flag rests on the edit facts alone. O3 runs no gate then (deep dive 7, step 1), but O4 still answers.
- **X8 Order and repeats.** The result doesn't depend on the order of `runFiles` or of either list's entries; a repeated run file or entry changes nothing.
- **X9 Unparsed commands.** Where the machine's shell is PowerShell (P2.3 B2), the engine parses no gate command (P2.1 E5), so there are no run files and only the two lists and the edit facts can flag. A bash command the engine parses only in part has no `run_files` and only the `runs_file` values P2.1 reports (A1 V2), so a part it can't read, such as inline code (`python -c`) or a URL script (A1 S2e), adds nothing to the surface.

## What callers wire up (W)

Interfaces only; each caller's spec sets the behaviour.

- **W1 O3** calls the guard once per passing gate run (a run that closes with a layer not run after a deny, or with a disputed judge answer, included; Z3), on the S23 tree, after layer 4 and before layer 5. It passes the lists the gate ran with, O1 I1's `current`, since a gate runs only while the config is `ok` (S2). It puts the flag in the `finished` record's `gate` (deep dive 12), hands the sections to O5 and the result to O6. Until O4 merges, O3 stubs it (plan, O3).
- **W2 O3** also builds the run files (I4, O4-Q4) and the edit facts (I5) from O1's change listener and paths (O1 I3, O1 I4) and the always-ask answers (E), and lists the start commit's files for G8 (O4-Q5).
- **W3 O6** reads `flag`, `raisesFloor` and the causes, for the floor's guard row and for the "weakened tests" section `inspect` gates on (deep dive 11). Which causes that section shows is O6's. O6 also calls O4 where no gate runs: on Mark done's and Mark done anyway's commit (Z3) (Q6: layer 6 still applies by paths) and on an abandoned task's Bring back now (S24), with I4 and I5 built as in W2. I4's `Mode::Auto` engine call resolves run files through the `Resolver`, and by Bring back now the clone may have moved on; O6 must resolve against a view consistent with that task, a lexical view of its commit, not the live work tree. While the config is held, it passes O1 I1's `acknowledged` lists, or none when nothing is recorded, and builds the run files from the acknowledged config's check commands, or none, never from `current` (Z5); S2 already holds that floor at `approve` (O4-Q7). How per-task results combine over the whole change for held tasks (S24) is O6's.
- **W4 O5** reads the sections (D4).
- **W5 O9c** draws what O6 hands it and never calls O4.

## Not in O4

- Running a command, reading the config, listing a tree, calling git or the engine: all the callers' (W).
- The floor, its levels and the review card (O6, O9c); the judge's diff and its caps (O5, S14); "changed by checks" (O3, S23).
- Critical paths and P2.8 G7's risky paths (O6).
- The reward rule (V2.5; S6). O4 gives facts only.
- A built-in manifest, lockfile, CI or test-name table (Q14). Only the user's lists, the run files and svapna's config are on the surface.
- What a manifest's script runs, such as `scripts.test` in `package.json`, unless the user lists the manifest (deep dive Risks).
- Orchestrator merged diffs (not built).
- Any wire or protocol change, record type or stored data.

## Must nots

- **N1** Every change, list entry and true edit fact is taken into account. None is dropped, and nothing fails open (I2, C4).
- **N2** `adding` never hides a weakening cause (G2, G3).
- **N3** A flag whose only cause is `inApp` never raises the floor; every other weakening cause does (G6).
- **N4** No I/O, and no result that depends on the time, the machine or the order of run files and list entries (L2, X8).
- **N5** No change to the verdict types or A1's golden files (L3).
- **N6** No name table in code (Q14).

## Acceptance checks

Table tests in `crates/policy`: no file system, no git, no model calls (plan, O4). Unless a check says otherwise, `testFiles = ["tests/**", "**/*_test.go"]`, `checkConfig = ["jest.config.*", ".github/workflows/**"]`, the clone root is `C:/w/c1`, and there are no run files and no edits.

- **O4-A1 Existing tests.** `tests/a.rs` modified, deleted or type-changed: `weakening`, `raisesFloor`, one cause with that status, the path in the first section.
- **O4-A2 New tests only.** `tests/new.rs` and `pkg/x_test.go` added, `src/lib.rs` modified: `adding`, no causes, the two tests in the first section, `src/lib.rs` in the rest.
- **O4-A3 Renames.** `tests/a.rs` deleted and `tests/b.rs` added, as git reports a rename: `weakening`, one cause, the delete. The case-only `Tests/a.rs` deleted and `tests/a.rs` added: `weakening`.
- **O4-A4 Check config.** `jest.config.ts` added, modified, deleted or type-changed, `packages/a/jest.config.js` added and `.github/workflows/ci.yml` added: `weakening` each time. `tests/jest.config.js`, on both lists, added: `weakening`, class check config.
- **O4-A5 Case** (S22). `SRC/Auth/x` matches `src/auth/**`; `TESTS/A.RS` modified and `Pkg/X_Test.GO` deleted are weakening causes; the pattern `Tests/**` matches `tests/a.rs`.
- **O4-A6 Anchoring** (R2). `*_test.go` matches at any depth; `/jest.config.js` matches only at the root; `fixtures/` matches `a/fixtures/x` but not a file named `fixtures`. A clone root `C:\w\fixtures` with the pattern `fixtures/` matches no change by its root alone (Z7). `**/` alone matches `a.rs` at the root (M2).
- **O4-A7 Run files** (S21). With both lists empty and the run file `C:\w\c1\scripts\test.sh`: `scripts/test.sh` modified, deleted or added gives `weakening`, and `SCRIPTS/Test.sh` matches too. A run file `C:\other\x.sh` is ignored. A run file `C:\w\c1\src` (a folder) or `C:\w\c1` matches no change below it. A clone root `parse_absolute` refuses, with `src/lib.rs` modified: check config, `weakening` (I3). A tracked `scripts/test.sh` deleted and replaced by a link to an ignored script: the path as written is a run file, so `weakening` (Z1). An unparseable run file: every change is check config. A run file in a sibling folder `C:\w\c10` beside `C:\w\c1`, one on another drive, and a clone root in another letter case behave as the parsed comparison says (Z4).
- **O4-A8 Config edits** (S18). `inApp` alone, with no changes: `weakening`, `raisesFloor` false. `inApp` with a modified existing test: `raisesFloor` true. `agentWrite` alone, or `outside` alone: `weakening`, `raisesFloor` true. All three: three edit causes in G7's order.
- **O4-A9 Empty surface.** Both lists empty, no run file inside the clone, no edits, any changes: `none`, an empty first section, every change in the rest, in input order.
- **O4-A10 Weakening wins.** An added test and a modified existing test: `weakening`, both in the first section, one cause.
- **O4-A11 Malformed changes** (C4). The empty path, `/abs`, `\abs`, `C:/x`, `a:b`, `a/../b`, `./a`, `a//b`, `a/`, `a/.../b`, `a/   /b` and a path holding a NUL: each check config and `weakening`.
- **O4-A12 Lists** (I2, O1 C4). Each of these fails the constructor, and there is no way to get a result without it: an empty entry, `   `, `!x`, `a/../b`, `[a`, `~`, `~/x`, `~\x`, `C:/x`, `C:foo`, `a:b`, `\\srv\x`, `//srv/x`, `/`, `\`, `/.`, ` tests/**` and `tests/** ` (Z10); and `a\u{0}b`, `a\u{7}b`, `a\nb`, `a\u{7f}b` and `a\u{85}b`, while `a\tb` constructs. The constructor and `validate_repo_glob` agree on every entry; the constructor applies that function only, and the caps are O1's (Z6).
- **O4-A13 Determinism.** The same input twice gives equal results. Reordered or repeated run files and list entries give the same result. Sections and causes keep the changes' input order.
- **O4-A14 Test files present** (G8). `["src/a.rs", "pkg/x_test.go"]` gives true, `["src/a.rs"]` false, an empty list false, `["TESTS/x"]` true, and `["../tests/x"]` false, the malformed path skipped. With `checkConfig = ["**/jest.config.js"]`, `["tests/jest.config.js"]` gives false (AGY-O4-P1).
- **O4-A15 Goldens.** A1's golden verdict files and corpus pass unchanged (L3).
- **O4-A16 Size.** 50,000 changes against 200 entries per list finish within a generous bound, best of several runs (plan, test approach). The tests doc sets the bound. Implementation note (Paril, PR 174 review): `glob.rs` allocates a `Vec` per segment and a `Vec<char>` per component, so at this size the guard keeps run files in a `HashSet` by key, stops at the first `checkConfig` hit without trying `testFiles`, and avoids per-component allocation in the hot loop.

## Contradictions and gaps in the sources

- **Renames** (plan, O4: "the spec settles how a rename counts"). P2.5 C3 already settles it: P2.2 compares with no rename detection, so a rename is a delete and an add. G5 follows; nothing new is decided.
- **S24's whole change.** Over held tasks together, a test one task added and a later task modified shows as `added`, so the whole change can read `adding` where the later task alone reads `weakening`. O6 needs per-task results as well as the whole change's; O4 can give either.
- **PowerShell.** S21 relies on the engine's run files, but under PowerShell the engine parses no command (P2.1 E5), so no run file is ever on the surface (X9). Deep dive 7 and its Risks don't say so, and the onboarding form's empty-surface line (deep dive 2) doesn't cover it.
- **The allowed agent write in the floor.** The plan's O6 lists it as its own floor input; deep dive 11 folds it into the guard row. `raisesFloor` covers it (G6), so O6 needs no second input, and counting it twice changes nothing.
- **"Adding, not flagged"** (deep dive 7) beside deep dive 12's record value `adding`. "Not flagged" means not the weakening flag; the record still says `adding`. G3 reads "a task that only adds new test files" against the surface.

## Decisions (Paril, 13 Dec)

All seven open questions are resolved (PR 174 review) and written into the spec above:

- **O4-Q1 What counts as check config** (C1, C4): **(a)** run files, and malformed change paths with C4's tightened set, are check config; the guard fails closed.
- **O4-Q2 An outside edit while the task is open** (E3): **(a)**, with Paril's fix: it flags and raises the floor, but only for a new outside hash or state found in the window, compared with the task-start hash and state; an acknowledgement alone never counts.
- **O4-Q3 Which config edits count** (E1, E2, E3): **(a)** `inApp` counts only changes to `test`, `constraint`, `criteria`, `testFiles` and `checkConfig`; `agentWrite`, state file included, and `outside` count any change.
- **O4-Q4 Where run files come from** (I4): **(a)** an Auto-mode report in every chat mode, reading `runs_file` and `run_files`.
- **O4-Q5 Test files at the start commit** (G8): **(a)** `has_test_files` in O4, without `cloneRoot`; O3 records the answer.
- **O4-Q6 The window for config edits** (E4): **(a)** from the task's start to the guard call at the S23 tree.
- **O4-Q7 The guard when no gate runs** (W3): **(a)** O6 calls O4 on Mark done's commit and on an abandoned task's Bring back now, with the acknowledged lists while the config is held.

## Settled by the reviewer (Antigravity review, Fable 18 Dec; Paril may veto)

Antigravity's second review, triaged by Fable. Each fix stays inside Paril's decisions above.

- **Z1 Run files include the path as written** (I4, O4-A7). Only adds paths to the surface, inside S21. (Antigravity finding, Fable 18 Dec; Paril may veto)
- **Z2 `outside` against the expected hash and state** (E3), which O3 W3 keeps. (Antigravity finding, Fable 18 Dec; Paril may veto)
- **Z3 The window ends at the task's close**; W1 covers runs with a layer not run or a disputed judge answer; W3 names Mark done anyway (E4, W1, W3). (Antigravity finding, Fable 18 Dec; Paril may veto)
- **Z4 An unparseable run file fails closed; inside-the-root is a parsed comparison** (I3, I4, O4-A7). (Antigravity finding, Fable 18 Dec; Paril may veto)
- **Z5 Run files from the acknowledged config while held** (W3). (Antigravity finding, Fable 18 Dec; Paril may veto)
- **Z6 Where the validator comes from** (I2, O4-A12). (Antigravity finding, Fable 18 Dec; Paril may veto)
- **Z7 The clone root never takes part in matching** (M2, O4-A6). (Antigravity finding, Fable 18 Dec; Paril may veto) This is about the root's components. A pattern made only of `**`, with or without a trailing `/`, still matches every change (M2) (test agent's question, Fable 19 Dec; Paril may veto).
- **Rejected:** "a restart loses the edit facts": O3 W3 already stores each fact as a `configEdited` record when it happens.

Rulings on the test agent's spec questions (`o4-gate-surface-tests.md`), Fable 18 Dec:

- **Z8 Paths in causes and sections are carried exactly as given** (D2, G7). (test agent's question, Fable 18 Dec; Paril may veto)
- **Z9 Duplicate change entries are each kept once** (D2). (test agent's question, Fable 18 Dec; Paril may veto)
- **Z10 Leading or trailing whitespace refused** (I2, O4-A12); the caps stay O1's file checks (Z6). (test agent's question, Fable 18 Dec; Paril may veto)
- **Z11 A change at exactly a folder run file's path is still that run file** (M5). (test agent's question, Fable 18 Dec; Paril may veto)

## Decided by Paril (18 Dec)

- **AGY-O4-P1 `has_test_files` counts a file the guard calls check config** (G8). C2 makes a path matching both lists check config, but G8 asks only whether a path matches `testFiles`, so a repo whose only match is `tests/jest.config.js` records that test files existed. Options: (a) G8 counts a path only when it matches `testFiles` and not `checkConfig`, as C2 does; (b) leave G8 as decided. It changes a decided definition; the effect is small and only on a V2.5 fact. **Fable recommends (a).** Until Paril rules, G8's decided text, option (b), stands, and tests keep both answers (Fable's test-question ruling, O4 Q1).
  - Decided: (a), G8 counts a path only when it matches `testFiles` and not `checkConfig`, as C2 does, Paril, 18 Dec (accepted the reviewer's recommendation)
- **O4-T1 A bare folder name guards nothing below it** (M1, M4; also O6 `criticalPaths` and O2 `copyIgnored`, which share the matcher). P2.1's matcher treats a pattern with no slash as a file name unless a resolver says it is a folder, and these readers are pure. So `testFiles = ["tests"]` or `criticalPaths = ["auth"]` matches only a file with that name, silently, while gitignore users expect it to cover the folder, and the onboarding model may propose such entries. Options: (a) leave it; (b) one hint line under the glob fields on the settings page and the onboarding form, such as "To cover a folder, end it with / or /**", and the same point in `onboarding.md` (new copy and prompt text); (c) the readers also match below a pattern with no slash and no wildcard (a second matching rule, against M1; for `copyIgnored` it copies more). **Fable recommends (b)** (Paril, 18 Dec, O4-T1): one matcher stays; only copy is added.
  - Correction, 19 Dec: the premise is wrong. P2.1's matcher covers everything below a folder a pattern matches, so `tests` already covers `tests/a.rs` (M4; T-O4-10, T-O4-53). Paril withdrew the hint (below).
  - Decided: (b), one hint line under the glob fields on the settings page and the onboarding form, such as "To cover a folder, end it with / or /**", and the same point in `onboarding.md`, Paril, 18 Dec (accepted the reviewer's recommendation)
  - **Ruled again: (a).** Paril, 19 Dec: the hint is withdrawn, on the settings page, the onboarding form and in `onboarding.md`.
