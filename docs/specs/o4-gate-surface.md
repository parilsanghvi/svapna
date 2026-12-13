# Spec O4: the gate surface and the test-change guard

**Status:** planner draft, 13 Dec 2026, base main 9d36957, stacked on the O1 spec draft (d7bd60e, PR 173). Not yet reviewed; an Opus reviewer at maximum effort checks it (package plan, O0-S table). Planner defaults are marked "(planner default, O4-Qn)" and listed under Open questions for Paril, through the reviewer. The `O4-` prefix keeps them apart from Paril's Q1 to Q15 of 11 Dec, which plain "Qn" means here.

**Package:** O4 of V2.3 (issue #138), in the [package plan](../plans/v2.3-packages.md) of 11 Dec. **Decided design:** [onboarding-and-gates.md](../deep-dives/onboarding-and-gates.md) sections 6, 7, 11 and 12; Paril's calls Q6, Q9 and Q14; the reviewer's settled items S6, S18, S21, S22 and S23, and structural call B1 (Paril, no veto, 11 Dec); [architecture.md](../architecture.md) section 4 (the test-change guard), section 6 (reward rule 3) and the N10 row. **Builds on:** P2.1 (the glob matcher R2, path normalisation A2, the run file A4, PowerShell E5), A1 (`runs_file` and `run_files` V2, S2a to S2f, the golden verdict files A1-A1), P2.2 (clone config W4, read-only reasons N1, harness git G6 and G7, K1, K4), P2.5 (the start commit O2, one commit per task M1, the `finished` record C3), O1 (the lists C3 and C4, readers I1, I3 and I4).

## What this package delivers

One pure function in `svapna-policy`. It takes what a task changed against its start commit, the user's two gate-surface lists, the gate commands' own files, and facts about edits to svapna's own config while the task was open. It returns the guard's flag (`weakening`, `adding` or `none`), whether the flag raises the review floor, the causes, and the change split into "tests and check config" and the rest. A second small function says whether a list of paths holds any test file. O3 calls them and records the results; O6 turns the flag into the floor and the review card's sections; O5 reads the split.

O4 runs nothing, reads no file and calls no git. One PR, size S, with no spike first (plan, O4).

## Where it lives (L)

- **L1 Module.** A new module in `crates/policy/src/`, beside `glob.rs` (B1). It uses P2.1's matcher and path keys inside the crate, so neither has to become public for O4.
- **L2 Pure.** No file system, process, network, clock or randomness, like the rest of the crate (P2.1 I). The same input always gives the same result, in the same order.
- **L3 No verdict change.** O4 only adds public types and functions. `Verdict`, `CommandReport`, `Rule`, the engine and `BUILTIN_RULES` are unchanged, and A1's golden verdict files (`crates/policy/tests/fixtures/a1/`, A1-A1) stay byte-identical (B1; plan, O4).
- **L4 Names.** The flag's values, `weakening`, `adding` and `none`, are the record's (deep dive 12). Every other name in this spec is descriptive; the code may choose its own.
- **L5 Tests** live in the same crate (plan, O4).

## Inputs (I)

Type sketch: `{ changes: [{ path, status }], lists, cloneRoot, runFiles: [path], edits: { inApp, agentWrite, outside } }`.

- **I1 Changes.** The task's changed paths against its start commit (P2.5 O2), each with its status: `added`, `modified`, `deleted` or `typeChanged`. They are P2.2 K4's list for the tree O3 takes after layer 4 (S23): repo-relative, forward slashes, as git stores them. There is no rename status: P2.2 compares with no rename detection, so a rename is a delete and an add (P2.5 C3). Paths K1 leaves out (K4's `skipped`) are not changes.
- **I2 Lists.** O1's `testFiles` and `checkConfig` (O1 C3), as arguments (plan, O4). They come in compiled by O4's constructor, which applies O1 C4's rule with P2.1's matcher. That is the same check as O1-Q13's public glob check, written once by whichever package lands first. An entry that doesn't compile fails the constructor, so the guard never runs with an entry dropped. An `ok` config can't hold one (O1 C8).
- **I3 Clone root.** The clone's root as a normalised absolute path, in the form the engine's context holds it (P2.1 I, A2). It anchors relative patterns (M2) and tells which run files are inside the clone (M5).
- **I4 Run files.** For every layer 3 and layer 4 command in the config, whether or not it ran, every run file the engine reports for it: the `runs_file` of each simple command and each `run_files` entry (A1 V2). They come from a report made in `Mode::Auto` in every chat mode, from the check's working folder: in an Auto chat, the one O3 makes for S19; elsewhere, an engine call with no `KnownRun` whose verdict is not used (planner default, O4-Q4). They are normalised absolute paths (P2.1 A2) and may lie outside the clone.
- **I5 Config edits.** Three facts about svapna's own config while the task was open: `inApp`, `agentWrite` and `outside` (E).

## Matching (M)

- **M1 Matcher.** Globs match with P2.1's matcher (R2), case-insensitively, on normalised repo-relative paths (S22). There is no other matcher and no other case folding.
- **M2 Anchoring.** A change's path is joined to the clone root, and the clone root is the base for relative patterns, as the workspace is in R2. A pattern with no slash, or only a trailing one (`*_test.go`, `fixtures/`), matches at any depth. One with a leading or middle slash (`/jest.config.js`, `src/auth/**`) is anchored at the clone root. `~/` and drive-letter patterns never reach O4 (O1 C4).
- **M3 Lexical only.** A change's path is split at `/` and `\`, which R2 treats alike, its components lose trailing dots and spaces, and they are compared by P2.1's case-folded keys (A2). It is never resolved on disk: a deleted path no longer exists, and O4 reads nothing.
- **M4 As a file.** A change is matched as a file. A pattern ending in `/` matches what lies below a folder of that name, never a file of that name (R2).
- **M5 Run files by exact path.** A run file inside the clone root is made repo-relative. A change is that run file when the two paths have the same keys (M3). A run file outside the clone is ignored (S21: "inside the clone"). A run file is never used as a folder prefix, so one that names a folder (A1 S2b) or the clone root matches no change.

## Classes (C)

Each change gets exactly one class.

- **C1 Check config:** the path matches a `checkConfig` glob, or it is a run file inside the clone (M5). Run files count as check config, so any status flags them (planner default, O4-Q1).
- **C2 Test file:** the path matches a `testFiles` glob and is not check config. A path on both lists is check config, since the check-config rule covers every status (deep dive 7).
- **C3 Other:** every other change.
- **C4 Unreadable path.** A change whose path is empty or absolute, starts with a drive letter, or holds a `.` or `..` component can't come from git (P2.2 K4). If one comes, it is check config, so the guard fails closed (planner default, O4-Q1).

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
- **G7 Causes** list every weakening cause: path causes in change order (I1), then edit causes in the order `inApp`, `agentWrite`, `outside`. An `adding` or `none` result has no causes.
- **G8 Test files present.** The second function takes `testFiles` (I2), the clone root and a list of repo-relative paths, and answers whether any path matches a `testFiles` glob (M1 to M4). O3 passes the start commit's files and records the answer: deep dive 12's "whether test files existed at the start commit" (planner default, O4-Q5).

## Edits to svapna's own config (E)

svapna's config lives in svapna home, outside every clone (O1 C1; deep dive 1), so it never shows in a task's changes. It is on the surface (deep dive 7, S21) only through these facts, which the caller passes (I5).

- **E1 `inApp`:** the app wrote the config (O1 W; O1 I3 cause `set`) while the task was open. It flags `weakening` for reward only (S18). Only a write that changes `test`, `constraint`, `criteria`, `testFiles` or `checkConfig` counts (planner default, O4-Q3).
- **E2 `agentWrite`:** the user allowed, at the always-ask prompt (P2.1 R5), an agent action that writes the config file or its state file (O1 I4). It flags `weakening` and raises the floor (S18). Any write counts, even one that leaves the bytes unchanged (S18: "an agent write to the config"). A write to the state file counts too (planner default, O4-Q3).
- **E3 `outside`:** a change to the config the app didn't make, found by a read or accepted by an acknowledgement (O1 H3 and P3; O1 I3 causes `read` and `acknowledged`), while the task was open. It flags `weakening` and raises the floor, as E2 does. svapna can't tell who made it, and a shell command can write the file without naming it (P2.1 F4; O1 Y3) (planner default, O4-Q2). Any change counts.
- **E4 Window.** An edit counts when it lands between the task's start (P2.5 O2) and the caller's call to O4 (W1). An edit after that call doesn't count for the task (planner default, O4-Q6).
- **E5** The facts are booleans: several edits of one kind give the same result as one.

## The diff split (D)

- **D1 Two sections.** "Tests and check config" holds every change classed test file or check config (C1, C2), whatever its status, so added tests show there too (deep dive 7: "They show in the review's test section"). "The rest" holds every other change (C3).
- **D2** Every change is in exactly one section, once, in change order (I1). Each change in the first section carries its class.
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

- **W1 O3** calls the guard once per passing gate run, on the S23 tree, after layer 4 and before layer 5. It passes the lists the gate ran with, O1 I1's `current`, since a gate runs only while the config is `ok` (S2). It puts the flag in the `finished` record's `gate` (deep dive 12), hands the sections to O5 and the result to O6. Until O4 merges, O3 stubs it (plan, O3).
- **W2 O3** also builds the run files (I4, O4-Q4) and the edit facts (I5) from O1's change listener and paths (O1 I3, O1 I4) and the always-ask answers (E), and lists the start commit's files for G8 (O4-Q5).
- **W3 O6** reads `flag`, `raisesFloor` and the causes, for the floor's guard row and for the "weakened tests" section `inspect` gates on (deep dive 11). Which causes that section shows is O6's. O6 also calls O4 where no gate runs: on Mark done's commit (Q6: layer 6 still applies by paths) and on an abandoned task's Bring back now (S24), with I4 and I5 built as in W2. While the config is held, it passes O1 I1's `acknowledged` lists, or none when nothing is recorded; S2 already holds that floor at `approve` (planner default, O4-Q7). How per-task results combine over the whole change for held tasks (S24) is O6's.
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
- **O4-A6 Anchoring** (R2). `*_test.go` matches at any depth; `/jest.config.js` matches only at the root; `fixtures/` matches `a/fixtures/x` but not a file named `fixtures`.
- **O4-A7 Run files** (S21). With both lists empty and the run file `C:\w\c1\scripts\test.sh`: `scripts/test.sh` modified, deleted or added gives `weakening`, and `SCRIPTS/Test.sh` matches too. A run file `C:\other\x.sh` is ignored. A run file `C:\w\c1\src` (a folder) or `C:\w\c1` matches no change below it.
- **O4-A8 Config edits** (S18). `inApp` alone, with no changes: `weakening`, `raisesFloor` false. `inApp` with a modified existing test: `raisesFloor` true. `agentWrite` alone, or `outside` alone: `weakening`, `raisesFloor` true. All three: three edit causes in G7's order.
- **O4-A9 Empty surface.** Both lists empty, no run file inside the clone, no edits, any changes: `none`, an empty first section, every change in the rest, in input order.
- **O4-A10 Weakening wins.** An added test and a modified existing test: `weakening`, both in the first section, one cause.
- **O4-A11 Malformed changes** (C4). An empty path, `/abs`, `C:/x`, `a/../b` and `./a`: each check config and `weakening`.
- **O4-A12 Lists.** An entry that doesn't compile (empty, `!x`, `a/../b`, `[a`, `~/x`, `C:/x`) fails the constructor, and there is no way to get a result without it.
- **O4-A13 Determinism.** The same input twice gives equal results. Reordered or repeated run files and list entries give the same result. Sections and causes keep the changes' input order.
- **O4-A14 Test files present** (G8). `["src/a.rs", "pkg/x_test.go"]` gives true, `["src/a.rs"]` false, an empty list false, `["TESTS/x"]` true.
- **O4-A15 Goldens.** A1's golden verdict files and corpus pass unchanged (L3).
- **O4-A16 Size.** 50,000 changes against 200 entries per list finish within a generous bound, best of several runs (plan, test approach). The tests doc sets the bound.

## Contradictions and gaps in the sources

- **svapna's own config as an input.** The plan lists it beside the changed paths, and O1's reader table gives O4 O1 I3 and I4. But the config lives in svapna home, outside every clone (O1 C1), so it never shows in a task's changes, and O4, being pure (B1), can call neither interface. Its caller turns them into I5's facts (E, W2). A wording gap, not a conflict.
- **Renames** (plan, O4: "the spec settles how a rename counts"). P2.5 C3 already settles it: P2.2 compares with no rename detection, so a rename is a delete and an add. G5 follows; nothing new is decided.
- **A third kind of config edit.** Deep dive 7 flags "a change to the gate config while the task is open", but S18 names only two causes, a user edit in the app and an allowed agent write. An edit made outside the app is neither. Deep dive 7's "unless the only cause is a user edit in the app" points to raising the floor. See O4-Q2.
- **What "gate config" covers.** Architecture 3 and deep dive 6 use it for the checks and the criteria. O1 keeps the knobs, critical paths, install and copy list in the same file. S18 speaks of both "edits to the gate config" and "an agent write to the config". See O4-Q3.
- **No caller when no gate runs.** The plan has O3 call O4 on a gate pass. But Q6 says layer 6 still applies by paths on Mark done, and architecture 6's reward rule 3 needs the flag however the task ended. See O4-Q7.
- **"Whether test files existed at the start commit"** is in deep dive 12's record but in no package's scope. See O4-Q5.
- **S24's whole change.** Over held tasks together, a test one task added and a later task modified shows as `added`, so the whole change can read `adding` where the later task alone reads `weakening`. O6 needs per-task results as well as the whole change's; O4 can give either.
- **PowerShell.** S21 relies on the engine's run files, but under PowerShell the engine parses no command (P2.1 E5), so no run file is ever on the surface (X9). Deep dive 7 and its Risks don't say so, and the onboarding form's empty-surface line (deep dive 2) doesn't cover it.
- **Run files differ by mode.** A1 V2 changes `runs_file` (S2a, S2b, S2d) and fills `run_files` only in Auto, so "each gate command's `runs_file`" depends on the chat's mode unless the spec fixes one. See O4-Q4.
- **The allowed agent write in the floor.** The plan's O6 lists it as its own floor input; deep dive 11 folds it into the guard row. `raisesFloor` covers it (G6), so O6 needs no second input, and counting it twice changes nothing.
- **"Adding, not flagged"** (deep dive 7) beside deep dive 12's record value `adding`. "Not flagged" means not the weakening flag; the record still says `adding`. G3 reads "a task that only adds new test files" against the surface.

## Open questions

For Paril, through the reviewer. Each default is already written into the spec.

- **O4-Q1 What counts as check config** (C1, C4). (a) Run files count as check config, so adding, changing or deleting one flags; a malformed change path also counts as check config, failing closed. (b) Run files count as test files: a gate script the agent adds would then read `adding`, though it changes what the gate runs. (c) Malformed paths go to the rest: never seen in practice, but it fails open. **Recommend (a).**
- **O4-Q2 An outside edit to the config while the task is open** (E3). (a) It flags and raises the floor, like an allowed agent write, because svapna can't tell who made it (P2.1 F4). (b) It flags for reward only, like an app edit, since the user acknowledged it: fewer holds, but an agent's unseen write ends at `auto` once acknowledged. (c) Not a cause: S2 raises the floor only while the edit is unacknowledged. **Recommend (a).**
- **O4-Q3 Which config edits count** (E1, E2). (a) An app edit counts only when it changes `test`, `constraint`, `criteria`, `testFiles` or `checkConfig`; an agent write or outside edit counts whatever it changes, and an agent write to the state file counts too. O3 compares O1 I1's values before and after each I3 event. (b) Any change to the file counts, whoever made it: simplest, but changing the default mode during a task costs that task its reward and puts a gate line on its divider. **Recommend (a).**
- **O4-Q4 Where run files come from** (I4). (a) An Auto-mode report for each gate command in every chat mode, reading `runs_file` and `run_files`; in an Auto chat the report O3 makes for S19 serves, elsewhere it is one extra pure engine call with no `KnownRun`: the same surface in every mode, and it catches a deleted or new gate script (S2a), a `bun run x.ts` script (S2d) and a path command word (S2c). (b) The report of the chat's own mode, which O3 makes anyway in Auto (S19): no extra call, but the surface and the reward fact then differ by mode. (c) `runs_file` from an Ask report only, S21's exact words: the narrowest. **Recommend (a).**
- **O4-Q5 "Test files existed at the start commit"** (G8). (a) O4 offers the check over a path list; O3 lists the start commit's files (P2.2's `ls-tree`) and records the answer, so one matcher serves the whole surface. (b) O3 matches by itself: two places that must agree on S22. (c) Leave the fact out: against deep dive 12. **Recommend (a).**
- **O4-Q6 The window for config edits** (E4). (a) From the task's start to the guard call at the S23 tree; an app edit during layer 5 doesn't count. (b) Up to the commit, with the guard run again when an edit lands during layer 5: complete, but more caller code for a window of seconds that only the user can use. **Recommend (a).**
- **O4-Q7 The guard when no gate runs** (W3). (a) O6 calls O4 on Mark done's commit and on an abandoned task's Bring back now, so weakening still holds the task at `approve` and the record carries the flag (Q6; architecture 6, rule 3). This adds a hold users can see after Mark done. (b) Only a gate pass computes it: a task that edited a test and was marked done comes back at `auto` with no flag. **Recommend (a).**
