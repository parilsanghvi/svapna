# D3 what a dream may write to memory: test cases (written from the spec, before any code)

Test agent, 22 Dec 2026. Source: `docs/specs/d3-memory-changes.md` as updated on 22 Dec with the answers to this document's 26 questions and the changes from the D7 review, with [d1-dream-state.md](d1-dream-state.md) (R, C, X, MA), the merged specs M1 (F, T, W, C), M2 (CK, LK, SZ, TX, SC, SE, CR, OUT) and M3 (RS, MO), and the parts of M4, D5 and D7 ([d7-scores.md](d7-scores.md)) that D3 names. No Rust or TypeScript code was read, and nothing was built or run.

**What must hold for the user.** A dream may add, move, hide and delete memories, at night, alone. So it never changes a memory's text, never undoes or overwrites what the user did, never leaves memory and its ledger out of step, and never makes memory unreadable for the svapna before it. Every case serves one of these four.

The 27 questions and their rulings are listed under [Answered](#answered). On 23 Dec 2026 the architect approved the words in WK as written (D3-P1), and WR11 got its rule for a fresh start (T-D3-65). On 25 Dec 2026 the cases of PR1 were corrected to the review of its plan (CK9, CK10, FM5 and the wider CK2, CK3, CK5 and CK7): T-D3-03, 05, 07, 09 to 15, 62 and 63 changed, 66 and 67 are new. The same day the cases of PR2 were corrected to the rulings on its plan: T-D3-22, 25, 26, 31, 33, 34, 39, 40, 46 and 49 changed, and 68 to 85 are new.

## Conventions used by every case

The conventions of [d1-dream-state-tests.md](d1-dream-state-tests.md) hold here: the tags [U], [P], [S], [I], [R] and **heavy**, the $0 rule, the clock FC with `T0` = `2026-12-22T22:00:00Z`, the 60-second watchdog, and the helpers HG, SH, DSI, SEAM-FS, SEAM-GATE, SNAP, TREE, **Restart** and the cut points. Only what is new is written here.

- **TR** is `<CARGO_TARGET_TMPDIR>\svapna-lab\d3\<test name>-<n>` on the E: Dev Drive. The guard, the cleanup and the ban on the real svapna home are D1's.
- Model answers, verdicts and scores are fixed values in the fixtures. No case asks a model.
- Every case needs git unless it says otherwise. **PR1**, **PR2** or **PR3** after a section title says which D3 PR it ships with.
- **In PR1 there is no writer yet.** A night is a change set made by hand and sent through M1's `write_run`, and a refusal is its `checkFailed`. That the refused operation then waits belongs to PR2 (WR7, WR12).
- Names of calls are placeholders; automation maps them without changing a case.

**API reading**

- `Op`: `Bench`, `Promote`, `AddEvidence`, `BenchStale`, `Unbench`, `Demote`, `Delete`, with the fields of the spec's table.
- `Decisions`: the operations; for each, the hashes of the file it was made on (one of the whole file but its links and `updated`, one of the approved fields), the ids it was matched against with their hashes, its own ledger events, and the events for when it goes back without its verdict; the ids made beforehand for new memories, and ten for new indexes in each scope; the code-reference results; the time.
- `build(state, tree, decisions, given) -> { files, changes, touched, waiting, faults, told }`. `given` holds the secret values, the reference results, what the checker refused, whether the night goes without memory, and what an earlier try of this run committed (T-D3-73). `told` is for the note, `faults` for the diagnostics. `commit_night(run, decisions)`.
- `check(candidate, base, values, refs, action?)`: M2's hook with the action.

**Helpers**

- **MC**, the real checker: M2's with CK1 to CK9. Every [U] and [I] case uses it, unless it names SH.
- **USR**, the user. It writes through M1's `write` with actor `user` and exactly the change sets M4's OP actions make, `protected` and `updated` included.
- **ORC** and **PV**, from M2's tests: the test's own renderer, for byte counts, and its own walk over `open` links, for reachability. Neither shares code with svapna.
- **GEN**, the random generator of the property cases: three scopes, up to 60 memories, `v = 1` and `v = 2` mixed, cycles, several parents, indexes and roots near their limits, benched and stale files, tombstones, and the flags pinned, `protected`, `author = "user"` and `placedByUser`. It gives up to 80 operations, forbidden ones included. The seed is fixed and printed.

**Fixtures.** `PA` and `PB` are M1's (`3f2a9c4e-...` and `a1b2c3d4-...`). `CH1` = `0193f2a0-0000-7000-8000-0000000000c1`, `CH2` the same ending in `c2`, `TK1` = `0193f2a0-0000-7000-8000-0000000000e1`.

**MEM-D**, the memory most cases start from. "by dream" files are `v = 2` with valid evidence; "by user" files are `v = 1` with none. Scores are in points.

| Id | File | What | Links | Score |
|---|---|---|---|---|
| `root` | `user/root.md` | | open `vp000001`, `vp000002`, `vxb00001` | |
| `vp000001` | `user/nodes` | `userPreference` by user | | 50 |
| `vp000002` | `user/nodes` | `userPreference` by dream | | 30 |
| `vxb00001` | `user/nodes` | `index`, `holds` `behavior`, by dream | open `vb000001` | |
| `vb000001` | `user/nodes` | `behavior` by dream (golden G1) | | 50 |
| `vb000002` | `user/bench` | `behavior` by dream, approved, due tonight | | |
| `root` | PA `root.md` | | open `pc000001`, `pxc00001`, `pp000001`, `pxh00001`, `pk000001` | |
| `pc000001` | PA `nodes` | `projectConvention` by user | | 50 |
| `pxc00001` | PA `nodes` | `index`, `holds` `projectConvention`, by dream (G5) | open `pc000002`, `pe000001` | |
| `pc000002` | PA `nodes` | `projectConvention` by dream | open `pc000003`, `pc000007`; conflicts `vp000001` | 50 |
| `pc000003` | PA `nodes` | `projectConvention` by dream, on the deletion bench for 30 days | open `pc000006` | 4 |
| `pc000006`, `pc000007` | PA `nodes` | `projectConvention` by dream | | 50 |
| `pe000001` | PA `nodes` | `projectConvention` by dream, `protected` by a user's edit | | 5 |
| `pp000001` | PA `nodes` | `userPreference` by dream, `stated` (G3) | | 15 |
| `pxh00001` | PA `nodes` | `index`, `holds` `projectPointer`, by dream | open `ph000001` | |
| `ph000001` | PA `nodes` | `projectPointer` by dream, its file is gone (G4) | | 50 |
| `pk000001` | PA `nodes` | `projectConvention` by dream, `pinned` | | 2 |
| `pc000004` | PA `bench` | `projectConvention` by dream, approved, due tonight | | |
| `ph000003` | PA `bench` | `projectPointer` by dream, stale, its file was found again | | 40 |
| `pg000001` | PA `tombstones` | `userRejected` (T1) | | |
| `root` | PB `root.md` | | open `bc000001` | |
| `bc000001` | PB `nodes` | `projectConvention` by user | | 50 |

The ids made beforehand for new indexes are `nx000001` to `nx000010` in PA, and `nv000001` to `nv000010` in the user scope. `C0` is MEM-D's commit, and the ledger and candidates fit it.

**NIGHT-D**, the decisions most cases use: `delete(pc000003, faded)`, `benchStale(ph000001)`, `demote(pp000001)`, `addEvidence(pc000002, [one userTyped item])`, `promote(pc000004)` with a `conflicts` link to `pc000001`, `promote(vb000002)`, `unbench(ph000003)`, `bench(pc000005)`, a new `projectConvention` of PA. All results for code references are `Present`.

**Checked at the end of every case that commits**

- **SAME**: for each id in `nodes/` before and after a dream's commit, every field CK5 names is equal, read with the test's own parser.
- **REACH**: PV reaches every file in `nodes/` from its own scope's root, and MC finds nothing wrong with the whole tree, with no base and no action, as at a start.
- **MINE**: nothing pinned left the root or `nodes/`; nothing with `author = "user"` or `protected` left `nodes/` or was deleted; nothing with `placedByUser` went to `bench/` or was deleted; every older tombstone is byte-identical.
- **ONCE**: a run made at most one commit, and each event of an applied operation is on exactly one ledger line. An operation that wasn't applied has none of its **own events**: its `bench`, its `scoreSet` at promotion, its `source` lines. D7's points, strikes, causes and decay are there all the same (D7 E2).
- D1's **WHOLE**, **ONEWAY** and **QUIET**.

---

## Golden files

They live in `crates/memory/tests/d3/gold/`. Each is LF only and ends with one LF.

**G1** `user/nodes/vb000001.md`: kind `behavior`, evidence from two projects

```
+++
v = 2
id = "vb000001"
title = "Tests before a commit"
kind = "behavior"
scope = "user"
summary = "Runs the whole test suite before a commit, also for small changes."
openWhen = "about to commit"
links = []
codeRefs = []
pinned = false
protected = false
immune = false
author = "dream"
model = "gemini-decision-2"
dreamLogic = "1"
created = "2026-12-15T22:00:00Z"
updated = "2026-12-18T22:00:00Z"
[[evidence]]
date = "2026-12-10"
hash = "03b364eaf39d5cc1824a5c1f9770ee861605c992fbdd6e3b648c031784fce775"
source = "userTyped"
project = "3f2a9c4e-1b7d-4e8a-9c0f-5d6e7f8a9b0c"
snippet = "run the tests before you commit"
[[evidence]]
date = "2026-12-14"
hash = "03a1070b7c43f752139b2997b1bca09c92e70c530b901ebfbb6144addf9867df"
source = "userTyped"
project = "a1b2c3d4-e5f6-4a7b-8c9d-0e1f2a3b4c5d"
snippet = "tests first, then commit"
+++
When a change is ready to commit, consider running the tests first.
```

**G2** PA `nodes/pf000001.md`: kind `aiFailure`, source `harnessFact`

```
+++
v = 2
id = "pf000001"
title = "Snapshot run failed without the flag"
kind = "aiFailure"
scope = "project"
summary = "The snapshot suite fails when UPDATE isn't set."
openWhen = "running the snapshot suite"
links = []
codeRefs = []
pinned = false
protected = false
immune = false
author = "dream"
model = "gemini-decision-2"
dreamLogic = "1"
created = "2026-12-15T22:00:00Z"
updated = "2026-12-18T22:00:00Z"
[[evidence]]
date = "2026-12-12"
hash = "eb547e29186ed86e658dd98656753b0ef889f253442db77d83436a034b809f7c"
source = "harnessFact"
project = "3f2a9c4e-1b7d-4e8a-9c0f-5d6e7f8a9b0c"
snippet = "pnpm snap ended with exit code 1"
+++
What went wrong: the snapshot suite was run without UPDATE=0.
```

**G3** PA `nodes/pp000001.md`: `stated`, source `userReply` with `question`

```
+++
v = 2
id = "pp000001"
title = "Squash before merging"
kind = "userPreference"
scope = "project"
summary = "Always squash a branch before it is merged."
openWhen = "merging a branch"
links = []
codeRefs = []
pinned = false
protected = false
immune = false
stated = true
author = "dream"
model = "gemini-decision-2"
dreamLogic = "1"
created = "2026-12-15T22:00:00Z"
updated = "2026-12-18T22:00:00Z"
[[evidence]]
date = "2026-12-11"
hash = "88bc6743c5eb2d88fd2b5eaed1d241475e050db80c1b3c632d76efc509236990"
source = "userTyped"
project = "3f2a9c4e-1b7d-4e8a-9c0f-5d6e7f8a9b0c"
snippet = "always squash before merging in this project"
[[evidence]]
date = "2026-12-13"
hash = "0caf37673d7ac26d009429ed265f80ad6092a6cb24345bf87c792b90a1beff71"
source = "userReply"
project = "3f2a9c4e-1b7d-4e8a-9c0f-5d6e7f8a9b0c"
snippet = "yes, always"
question = "Should I squash \"fixup\" commits before every merge?"
+++
```

**G4** PA `nodes/ph000001.md`: a pointer with `repo` evidence. It has no new key, kind or source; it is `v = 2` because a dream made its evidence

```
+++
v = 2
id = "ph000001"
title = "Where settings are loaded"
kind = "projectPointer"
scope = "project"
summary = "The settings file is read in one place."
openWhen = "changing a setting"
links = []
codeRefs = [{ path = "src/config/load.rs", symbol = "load_config", branch = "main", commit = "3f9a1c0b77de4a5b6c7d8e9f0a1b2c3d4e5f6071" }]
pinned = false
protected = false
immune = false
author = "dream"
model = "gemini-decision-2"
dreamLogic = "1"
created = "2026-12-15T22:00:00Z"
updated = "2026-12-18T22:00:00Z"
[[evidence]]
date = "2026-12-12"
hash = "7757f1805b7754d712c0b1c514620b63bb047167cb312d6536db4b0da73c2027"
source = "repo"
project = "3f2a9c4e-1b7d-4e8a-9c0f-5d6e7f8a9b0c"
snippet = "pub fn load_config(path: &Path) -> Config"
+++
```

**G5** PA `nodes/pxc00001.md`: an index made by a dream

```
+++
v = 2
id = "pxc00001"
title = "Project conventions"
kind = "index"
scope = "project"
summary = "Rules and habits of this project."
openWhen = "adding or changing code here"
links = [{ to = "pc000002", rel = "open" }, { to = "pe000001", rel = "open" }]
codeRefs = []
pinned = false
protected = false
immune = false
holds = "projectConvention"
author = "dream"
dreamLogic = "1"
created = "2026-12-15T22:00:00Z"
updated = "2026-12-18T22:00:00Z"
+++
```

**T1** PA `tombstones/pg000001.toml`: `userRejected`

```
v = 2
id = "pg000001"
title = "No tabs"
summary = "Indent with spaces in every file."
kind = "projectConvention"
digest = "f7cb7a671b9cad469cfa3a4ecf3adea10049f5a51b91071ec51b9119d90c9c09"
evidence = ["7d0b4cf80f048c4da7c926b9a69ad6f39e0e6a882d9cbf6062260cb96583bb74"]
deleted = "2026-12-20T09:00:00Z"
reason = ["userRejected"]
```

**T2** `user/tombstones/vg000001.toml`: `undone`

```
v = 2
id = "vg000001"
title = "Reads the plan twice"
summary = "Reads the plan again before starting."
kind = "behavior"
digest = "a2d7bc1329ff9b2d5588c207d64d507371e8a98c639dc4664ba33b2622f502d3"
evidence = ["3ba35deac5d2992b4450259a1ef5dee32bef62616649aa8a09d06d6dc6210f29"]
deleted = "2026-12-20T09:00:00Z"
reason = ["undone"]
```

**T3** PA `tombstones/pc000003.toml`: `faded`, with no `summary` and no `kind`

```
v = 2
id = "pc000003"
title = "Commit message prefix"
digest = "a702a9f6ad8e91b9e801a549bd125b3c91a4618df81fb63614f49e5677a6f246"
evidence = ["7d0b4cf80f048c4da7c926b9a69ad6f39e0e6a882d9cbf6062260cb96583bb74"]
deleted = "2026-12-22T22:00:00Z"
reason = ["faded"]
```

**T4** PA `tombstones/ph000009.toml`: `stale`

```
v = 2
id = "ph000009"
title = "Old settings loader"
digest = "7a96a9c4c0efc742f8fbb6667381a7f3576f7212033713b5b0ba6ad05bb3f85c"
evidence = ["7757f1805b7754d712c0b1c514620b63bb047167cb312d6536db4b0da73c2027"]
deleted = "2026-12-22T22:00:00Z"
reason = ["stale"]
```

**T5** PA `tombstones/pc000004.toml`: `dropped`, a bench file that never became a memory

```
v = 2
id = "pc000004"
title = "Lint before a push"
digest = "a8c8b3e89a05b343b6ed6c146c35de25c406036a4d3dc7b75fb3a1575dc75664"
evidence = ["7757f1805b7754d712c0b1c514620b63bb047167cb312d6536db4b0da73c2027"]
deleted = "2026-12-22T22:00:00Z"
reason = ["dropped"]
```

What the hashes are made of, so the test computes them itself:

| Used in | SHA-256 of |
|---|---|
| G1 | `<CH1>:12:0` and `<CH2>:3:1` |
| G2 | `<CH1>:<TK1>:fact` |
| G3 | `<CH1>:20:0` and `<CH1>:24:0` |
| G4, T4, T5 | `<CH1>:31:0` |
| T1 and T3, evidence | `<CH1>:40:0` |
| T2, evidence | `<CH2>:9:0` |
| T1, digest | `Indent with spaces in every file.`, LF, `Use spaces, never tabs.`, LF |
| T2, digest | `Reads the plan again before starting.`, LF, `Consider showing the plan first.`, LF |
| T3, digest | `Commit messages start with the package name.`, LF, ``Example: `memory: fix the link walk`.``, LF |
| T4, digest | `The old settings loader.`, LF |
| T5, digest | `Run the linter by hand before a push.`, LF, ``Run `pnpm lint` first.``, LF |

---

## Memory format 2 (FM), PR1

**T-D3-01 Golden files**
- Verifies: FM2, FM3, FM4, FM5, FM6, D3-A1.
- Setup: the typed values behind G1 to G5 and T1 to T5.
- Steps: serialise each; parse each golden file and serialise it again; `Tombstone::because` with the reason and time for T1 to T5, from memories with the texts in the table above.
- Expect: byte-equal to the golden files, and parsing gives the values back. `stated`, then `holds`, come right after `immune`. In evidence `question` comes after `snippet`. In a tombstone `summary`, then `kind`, come after `title`.
- Runs: [U], no git.

**T-D3-02 What format 2 refuses**
- Verifies: FM1, FM2, FM3, FM4, FM5, FM6, D3-A1, D3-G1.
- Expect: `notCanonical { path, offset? }` for every row, each one change to a golden file:

  | Row | Change |
  |---|---|
  | a | G1, G2, G3, G5, T1 to T5 with `v = 1` |
  | b | V2.4's golden memory with no evidence (`N-MIN`) and its golden tombstone (`TS-1`), with only `v` changed to 2: nothing new in them |
  | c | `question` on `userTyped`, `userPasted`, `repo`, `toolOutput` and `harnessFact`; `userReply` without `question`; `question` before `snippet` |
  | d | `source = "reply"`; `kind = "habit"`; `reason = ["rejected"]` |
  | e | `stated = false`; `stated = "true"`; `stated` before `immune`; `holds` before `stated` |
  | f | `holds = "index"`; `holds = "habit"`; `holds` in a file with evidence |
  | g | G5 with a `model`; G1 without a `model`; G5 without `dreamLogic` |
  | h | T1 without `summary`; without `kind`; with `kind` before `summary`; T3 and T5 with `summary` and `kind` |
  | i | a V2.4 file with `reason = ["userDeleted"]`, `v = 1`, plus a `summary` |

- `v = 3` in any of them gives `newerFormat { path }`, whatever else is wrong.
- Controls that parse: a user's `v = 1` file with no evidence; a file with evidence and nothing else new, as `v = 1` and as `v = 2`; a `v = 1` tombstone `userDeleted` for a memory whose evidence was written by a dream.
- Runs: [U], no git.

**T-D3-03 The lowest version that fits**
- Verifies: FM1, D3-G1, D3-R1.
- Rows, what is written and its `v`:

  | Row | Write | `v` |
  |---|---|---|
  | a | USR creates a preference | 1 |
  | b | USR edits G1's title | 2, and only title, `protected` and `updated` differ |
  | c | USR edits G4, which has nothing new but its hash | 2 |
  | d | a dream adds a `userTyped` item to `pc000001`, a `v = 1` file by the user | 2 |
  | e | a dream only relinks a user's `v = 1` index | 1 |
  | f | a dream changes a `root.md` | 1 |
  | g | USR deletes G1 with `userDeleted` | tombstone 1 |
  | h | USR edits the accepted weak `v = 1` file of T-D3-10 | 1 |
  | i | USR restores a `v = 2` version of a memory whose live file is `v = 1` without evidence, then the `v = 1` version again | 2, then 1: `v`, `stated` and `holds` come from the restored version, never from the live file |

- d to f are change sets by hand through `write_run`.
- Expect: also that no other file of the tree changes a byte. In particular no `v = 1` file is rewritten to 2 at a start, a night or an acknowledge.
- [P] For random valid values: `parse(to_bytes(x)) == x`, and changing only `v` in the bytes is refused, except for a memory with evidence and nothing else new.
- Runs: [U] + [P]; a, b, c, g, h and i through M4's actions, in the daemon.

**T-D3-04 The evidence hash holds nothing of the text**
- Verifies: FM3, D3-R5.
- Steps: make evidence for (a) the reply `yes` at `CH1:24:0`; (b) the reply `yes` at `CH1:30:0`; (c) `no` at `CH1:24:0`; (d) the second typed span of message 24; (e) a harness fact of TK1 in CH1; (f) the same fact with another snippet; (g) an item from the preferences box.
- Expect: (a) and (c) have the same hash, so it doesn't depend on the words; (a), (b) and (d) differ; (e) and (f) are equal. Each equals the test's own SHA-256 of the string in FM3. No hash equals the SHA-256 of a snippet, with or without its LF.
- Runs: [U], no git.

**T-D3-05 Limits and text rules reach the new fields**
- Verifies: FM3, FM6, D3-A1.
- Rows: `question` of 300 and 301 characters, in ASCII and in four-byte emoji; `question` of spaces only; with U+202E; with a redaction value; with a private-key marker. The same on a tombstone's `summary`, with 200 and 201.
- Expect: at the limit no problem. Over it `tooLong { path, field, limit, actual }`, then `empty`, `badCharacter`, `secret { name }`, each naming the field. The value is in no problem, no `Debug` text and no log line.
- Runs: [U], no git.

**T-D3-06 V2.4's files don't change**
- Verifies: FM1, D3-A1, D3-G1.
- Steps: run M1's golden cases (T-M1-36, 37, 55, 141) and M2's `VT` tree with the new code.
- Expect: every V2.4 golden file is byte-identical and gives the same values, and the golden files themselves aren't edited in PR1. VT still gives no problem. `v = 2` in M1's old cases now follows T-D3-02.
- Runs: [U] + [S].

**T-D3-07 An older svapna**
- Verifies: FM1, D3-A2.
- Setup: the daemon and `svapna-memory` built from main c5529c93, the last svapna before format 2 (there is no V2.4 tag). A home whose `live` has, by this package: (a) one `v = 2` memory in `nodes/`; (b) one in `bench/`; (c) one `v = 2` tombstone only; (d) one `userDeleted` tombstone of a dream's memory only.
- Steps: start the older svapna on it; open memory, call its `write` and its `check_live()`; stop it; start the new one.
- Expect: (a) to (c) `unavailable { newerFormat { path } }`, naming that file. `write` is refused, `can_start_fresh` is true, and SNAP(`memory.git`) and `memory.state.json` are byte-identical after the older one ran. (d) opens as `ok`. The new svapna then opens all four as `ok`.
- [S] In the suite a frozen copy of the old rule for `v` (a header line `v = <digits>` above 1 is newer) says newer for G1 to G5, T1 to T5 and every `v = 2` file T-D3-03's property case makes, and not for any V2.4 golden file or `v = 1` file.
- [R] The release note warns before a downgrade.
- Runs: [I] once by hand, with PR1, the commit, the homes and the outputs in the pull request; [S] in every run; [R].

---

## Checks (CK), PR1

Each table row is the smallest tree that breaks only that rule, and without the row's change it passes. The list of problems is exact.

**T-D3-08 User scope**
- Verifies: CK1, D3-A3.

  | Row | A dream's `v = 2` file in the user scope | Problems |
  |---|---|---|
  | a | `userPreference` and `behavior`, each with one `userTyped` item | none |
  | b | `index` with `holds` `behavior`, and `userPreference` | none |
  | c | `behavior` with only a `userReply` item, then only `userPasted` | `userScopeNeedsUser`, `evidenceKind` |
  | d | `projectConvention`, `projectPointer` with its reference, `aiFailure`, each with `userTyped` | `userScopeNeedsUser`; the pointer also `evidenceKind` and `codeRefOnUserNode` |
  | e | (c) with `author = "user"`, `v = 2` through its `userReply` | none |
  | f | a `v = 1` file by `dream`, any kind | `userScopeNeedsUser`, V2.4's SC3 |
  | g | `index` with `holds` `projectConvention`, `projectPointer`, `aiFailure` | `holdsNotAllowed` |

- Runs: [U], no git.

**T-D3-09 Evidence for each kind, `stated`, `holds` and `immune`**
- Verifies: CK2, CK3, CK4, D3-A3.
- CK2, in PA, by `dream`. For each kind and each of the six sources alone: no problem for the pairs `userPreference`, `behavior`, `projectConvention` with `userTyped`; `aiFailure` with `harnessFact` or `userTyped`; `projectPointer` with `repo`. All other pairs give `evidenceKind { path }`. A right item beside two wrong ones passes.
- More rows:

  | Row | File | Problems |
  |---|---|---|
  | a | `projectPointer` with `repo` and no code reference | `evidenceKind` |
  | b | a `behavior` with no evidence at all | `evidenceMissing` only |
  | c | an `index` with `holds`, each of the five kinds, and no evidence | none |
  | d | an `index` by `dream` without `holds`, `v = 2` through a `harnessFact` item | none; with no evidence `evidenceMissing` |
  | e | `stated = true` on a preference with `userTyped` | none |
  | f | `stated = true` on an `aiFailure` with only `harnessFact` | `statedNeedsUser` |
  | g | `holds` on a `projectConvention`, which then has no evidence (FM5) | `evidenceMissing`, `holdsNotAllowed` |
  | h | `immune = true` on a `v = 2` file by `dream`, and on one by `user` | `reservedField` |
  | i | `holds` in a file by the user: on an `index`, and on a `userPreference` | `holdsNotAllowed` |
  | j | `stated = true` in a file by the user, with no `userTyped` item | none |
  | k | (a) and `protected` | none |
  | l | (k) with a `userTyped` item and no `repo` | `evidenceKind`: only the reference isn't asked for |

- Also as writes, from a tree with G4 in it: USR's edit that takes the last reference out of G4 sets `protected`, and passes. The same change with `protected` left `false` is `evidenceKind`. With the action `dream`, both also give `dreamChangedText`.
- Runs: [U], no git.

**T-D3-10 V2.4's memory keeps V2.4's rules**
- Verifies: CK2, D3-A14, D3-R1.
- Setup: an outside commit that adds `v = 1` files by `dream` to PA: a `projectConvention` with one `toolOutput` item, a `projectPointer` with `userPasted` and no reference, and a `userPreference` with `repo`. The user acknowledged it.
- Steps: start this svapna; open each memory; USR edits another memory, then one of these; a dream relinks one, then adds a `toolOutput` item to one, `v = 2` as FM1 says.
- Expect: `ok` at the start, the same open output as V2.4, both edits and the relink succeed with `v` still 1. The added item makes the file `v = 2`, so the write ends in `checkFailed` with `evidenceKind`, and the file keeps its bytes.
- Runs: [I], the dream's writes by hand through `write_run`; USR's edits also through M4's actions (T-D3-03 h).

**T-D3-11 A dream never changes a live text**
- Verifies: CK5, D3-A3, D3-A4, D3-G4.
- Setup: candidate trees made by hand, base MEM-D, all other rules satisfied.
- Rows, one field of `pc000002` changed: `v` from 2 to 1; title, summary, `openWhen`, body, `kind`; a code reference added, removed, reordered, and with one of its four fields changed; `pinned`; `protected`; `stated`; `author`; `model`; `dreamLogic`; `created`; and `holds` on `pxc00001`.
- Expect: with the action `dream`, `dreamChangedText { id }` once a file, also with three fields changed. With the action `edit`, or with none, not that problem. The same row on a `v = 1` file by the user gives it too.
- Rows for a file that stays in `nodes/`, by a dream and by the user: a `conflicts` link gained; one lost while its target is still in `nodes/`, in the same scope and in the user scope. All give `dreamChangedText`. One lost because its target was deleted or benched passes, and a memory promoted tonight may get one.
- Rows that pass with `dream`: an `open` link gained, the links in another order, evidence and `updated` changed, `v` from 1 to 2 through evidence on a user's file; a file removed with its tombstone; an index with `holds` new in `nodes/`.
- Rows for a text changed on the way: `ph000001` moved to `bench/` with another body; `pc000004` moved to `nodes/` with another title; `pe000001` (`protected`) moved to `bench/` with another body. All give `dreamChangedText`, and the last one `dreamTouchedKept` too. `pc000004` made `protected` by the user and moved with its own bytes passes.
- Rows for a file that stays in `bench/`: the same fields of `pc000004`, one by one, `protected` and `pinned` among them, give `dreamChangedText`. Its links, evidence and `updated` may change.
- Runs: [U], no git.

**T-D3-12 When the hook has no action**
- Verifies: CK5, CK6, CK7, CK8, CK9, I.
- Setup: MEM-D, and an outside commit that changes the title of `pc000002` by hand in canonical form.
- Steps: `check_outside` and `acknowledge`; a restart; a restart with a `pending` entry whose commit is a dream's (cut `W4.11`); then a user's `edit` and a night. Log each hook call's action. The night is a change set by hand through `write_run`.
- Expect: no action at the acknowledge, the start check and the probe, and CK5, CK7, CK8 and CK9 are silent there: the outside change can be accepted. The same with an outside change that deletes `pk000001`, unlinks it from the root, moves `pc000001` to `bench/`, moves a bench file with a gone commit to `nodes/`, or takes `pg000001`'s tombstone away with the memory back. `edit` and `dream` reach the hook from the two writes, equal to the commit's trailer. The probe of a dream's commit passes.
- Runs: [I].

**T-D3-13 The bench**
- Verifies: CK6, D3-A3.
- Rows: the failing rows of T-D3-08 and T-D3-09 with the file in `bench/`; a bench file with a `conflicts` link to a memory that has gone; one with the title of a live memory.
- Expect: the same problems as in `nodes/` for CK1 to CK3. The last two rows give none (M2 LK10).
- Runs: [U], no git.

**T-D3-14 Tombstones of format 2 in the checker**
- Verifies: FM6, UE2.
- Rows, a memory leaves `nodes/`, then `bench/`, with a tombstone (a) for each reason, as `Tombstone::because` makes it; (b) `userRejected` with a summary that isn't the memory's; (c) with another `kind`; (d) `faded` in the base and `userDeleted` in the candidate; (e) removed together with a restore of the memory; (f) (e) with the memory back in `bench/`.
- (a) to (d) and (f) run with a user's action and with none, (e) with a user's action. The three reasons a dream may give also run with the action `dream` (the other three are T-D3-66).
- Expect: (a) and (e) no problem. (b) and (c) `tombstoneMismatch { id }`. (d) and (f) `tombstoneChanged { id }`. (e) with the action `dream` is `tombstoneChanged` too (T-D3-15).
- Runs: [U], no git.

**T-D3-62 What the user kept**
- Verifies: CK7, D3-A3, D3-A4, D3-G5.
- Setup: candidate trees made by hand, base MEM-D, with right tombstones and no orphan, so only CK7 can fail.

  | Row | Change, with the action `dream` | Problem |
  |---|---|---|
  | a | `pk000001` (pinned) deleted; moved to `bench/`; its root link moved under `pxc00001` | `dreamTouchedKept { id: pk000001 }`, one each |
  | b | a pinned memory that isn't in the root gets another parent index | none from CK7 |
  | c | a pinned memory of the user scope loses its link from PA's root, and keeps the one from the user root | none |
  | d | `pc000001` (by the user) deleted; `pe000001` (`protected`) deleted | `dreamTouchedKept`, one each |
  | e | a `protected` file and one by the user deleted from `bench/` | `dreamTouchedKept`, one each |
  | f | `pc000001` moved to `bench/`; `pe000001` moved to `bench/`, both with their own bytes | `dreamTouchedKept`, one each: they left `nodes/` |
  | g | an unpinned memory by dream deleted, benched, unlinked from the root | none |
  | h | a memory pinned in the base and unpinned and deleted in the candidate | `dreamTouchedKept`: the base decides |
  | i | a `protected` file by a dream moved from `bench/` to `nodes/`; one by the user | none; `dreamTouchedKept` |
  | k | `pc000001` and `pe000001`, both in the root, taken out of it and kept under an index | `dreamTouchedKept`, one each |
  | l | either of them loses an `open` link to a memory that is still in `nodes/`, in its scope or the user's | `dreamTouchedKept` |
  | m | either gets one more child, its links in another order, or loses a link whose target was deleted or benched; a dream's own unprotected memory loses a link | none |
  | n | an unprotected, pinned memory by dream deleted from `bench/` | none: a pin keeps what is in `nodes/` |
  | j | (g) for a memory with `placedByUser` in the ledger | none: the checker doesn't read the ledger, so the writer stops this one (T-D3-25) |

- The tombstones of a dream's rows have the reason `faded`, so CK9 is silent.
- Expect also: rows a, d, e, f, h, i, k and l with the action `delete` or `relink`, and with none, give no such problem.
- Runs: [U], no git.

**T-D3-63 References that leave the bench**
- Verifies: CK8, WR3, D3-A3.
- Setup: `ph000003` in `bench/` with one reference, `pc000004` with two.
- Rows, with the action `dream`: (a) both moved to `nodes/`, all results `Present`; (b) one `CommitMissing`; (c) no results at all; (d) a path that names `.env`; (e) `ph000001` moved to `bench/`, its commit gone; (f) `ph000001` stays and gets evidence, its commit gone; (g) a new bench file with a reference to a gone commit; (h) (b) with no action; (i) `pc000004` moved with a third reference its bench file didn't have.
- Expect: (a) no problem. (b) and (c) `codeRefNotFound { path, index, result }` for each reference not `Present`. (d) `secretRefPath` only. (e) to (h) none. (i) `dreamChangedText` too, and all three references count as new. `new_refs`, told the action, lists exactly the references of the files in (a), and none for (e) to (g).
- Runs: [U], no git.

**T-D3-15 A writer that tries**
- Verifies: OPS1, UE1, CK5, CK7, CK9, D3-A4, D3-G4, D3-G5.
- Setup: MC on a real repo that holds MEM-D, and through `write_run`, one a row, a change set made by hand that the real writer would never make: a new title on a live memory, by a dream and by the user; `v` lowered; `pc000001` (by the user) deleted, and benched; `pe000001` (`protected`) deleted, and benched; `pk000001` (pinned) deleted, benched, and unlinked from the root but kept under an index; a tombstone removed with no restore; a tombstone removed with its memory back in `nodes/`, and back in `bench/`; a bench file with another body; a new memory in the user's name; a new convention straight into `nodes/`; a tombstone with `userDeleted`; a second link to a file in `bench/`; a memory's body emptied.
- Expect: every row is refused with `checkFailed` before an object is stored, and memory stays at `C0`. The problems:

  | Row | Problem |
  |---|---|
  | a new title, a lower `v`, an emptied body, another body in `bench/` | `dreamChangedText` |
  | the user's, the `protected` and the pinned memory, deleted or benched; the pinned one unlinked | `dreamTouchedKept` |
  | a tombstone removed with no restore | `idVanished` (M2 LK8) |
  | a tombstone removed with its memory back | `tombstoneChanged` |
  | a new memory in the user's name, or straight into `nodes/`; a tombstone with `userDeleted` | `dreamWroteOther` |
  | a second link to a file in `bench/` | `linkToBench` |

- Runs: [I].

**T-D3-66 What a dream writes says so**
- Verifies: CK9, OPS7, D3-A3.
- Setup: candidate trees made by hand, base MEM-D, all other rules satisfied.

  | Row | Change, with the action `dream` | Problem |
  |---|---|---|
  | a | a new memory by dream, `v = 2`, in `bench/`; a new index with `holds` in `nodes/` | none |
  | b | (a)'s memory with `author = "user"` | `dreamWroteOther { id }` |
  | c | (a)'s memory as `v = 1`, with weak evidence | `dreamWroteOther { id }` |
  | d | (a)'s memory, and its index, `pinned`; `protected` | `dreamWroteOther { id }`, one each |
  | e | all of b to d in one file | `dreamWroteOther { id }`, once |
  | f | the first `root.md` of a scope that had none, an index in it and a memory in its `bench/` | none |
  | g | `pc000003` deleted with `faded`, `stale`, `dropped`, and with all three | none |
  | h | `pc000003` deleted with `userDeleted`, `userRejected`, `undone`, and with `faded` and `userDeleted` together | `dreamWroteOther { id }` |
  | i | `pc000003` moved to `bench/`, `pc000004` moved to `nodes/`: their ids are in the base | none |
  | j | a new memory in `nodes/` that isn't an index with `holds`: a convention, a preference, an `index` with evidence instead | `dreamWroteOther { id }` |

- Expect also: rows b to e, h and j with a user's action, and with none, give no such problem.
- Runs: [U], no git.

**T-D3-67 The daemon and the app know the new words**
- Verifies: FM2, FM3, UE1, CK3.
- Rows:
  - a. `create` with `behavior` or `aiFailure` is refused as `InvalidParams`, and nothing is written. An edit and a restore of a memory of either kind pass when the draft has the file's kind, and an edit from or to another kind is refused.
  - b. G1, G2, G3 and G5 through `node`: kind and source as stored, `question` only on the `userReply` item, and no `model` on G5.
  - c. An edit of G3 and of G5 keeps `stated`, `holds`, evidence and `v`.
  - d. The six new problem names reach the app by name, each with a text; the four new labels are "How you work", "Lesson learned", "Your reply to svapna" and "svapna saw it happen"; the form offers the four kinds a user can pick and no other.
  - e. `PROTOCOL_VERSION` is 16, and an evidence item without `question` has the bytes it had.
- Runs: [I] in the daemon, [U] in the protocol and the app.

---

## Where a new memory goes (PL), PR2

"Goes under" means: an `open` link at the end of that file's links, unless the case says where. Counts use short texts, so that bytes never decide, except in T-D3-18.

**T-D3-16 The first memory of each kind**
- Verifies: PL1, PL2, FM5, D3-A5, must not 2.
- Setup: M1's empty memory after its first start. On the bench, none of them `stated`: two memories of PA for each of the five kinds, and two user `behavior` memories.
- Steps: night 1 promotes the first of each kind. Night 2 promotes the second of each, and demotes the PA preference of night 1.
- Expect: night 1 gives PA's root the preference itself (PL6) and four new indexes, in the order of the promotions. Each index is byte-equal to G5's form with the row of PL2's table for its kind: title, summary, `openWhen`, `holds`, `author = "dream"`, `dreamLogic`, no `model`, no evidence, empty body, one link. The user root gains `How the user works`. A scope with no `root.md` gets M1's `new_root` in the same commit. Night 2 makes only `Preferences`, the fifth, and puts the second preference in the root and the others under the indexes that are there. The user root is byte-identical after night 2.
- [S] The texts of PL2's table are constants, and no field of an operation lets the caller name a parent or a path.
- Runs: [U] + [S].

**T-D3-17 The 19th, 20th and 21st**
- Verifies: PL4, PL5, D3-A5, D3-G2.
- Setup: PA's root links `pxc00001`, whose links are *n* conventions. One new convention a row.

  | Row | Before | After |
  |---|---|---|
  | a | *n* = 17 | 18 links |
  | b | *n* = 18 | 19 links: one more still leaves room for the last link |
  | c | *n* = 19 | link 20 goes to a new index `More project conventions`, `holds` `projectConvention`, which holds the new memory |
  | d | *n* = 19 and "More" with 18 | "More" has 19; `pxc00001` and the root byte-identical |
  | e | *n* = 19 and "More" with 19 | "More" has 20 |
  | f | *n* = 19 and "More" with 20 | nothing changes, the promotion waits (PL8), the note names the index |
  | g | *n* = 18 and three promotions in one night | the first goes under `pxc00001`, the others into one new "More" |
  | h | *n* = 19 and "More", and tonight one of the 19 is deleted | the new memory goes under `pxc00001`, before the last link |
  | i | the user filled `pxc00001` to 20 links, none of them a "More" index | the promotion waits |

- Expect also: the root changes in no row. There is never a third index of the kind, and no memory is more than three opens from the root.
- Runs: [U].

**T-D3-18 Full by bytes**
- Verifies: PL4, PL5, D3-A5.
- Setup: `pxc00001` with 8 links. A new convention's entry line has L bytes. The line of `More project conventions` has 115 bytes. The index's own open output is padded, by the children's summaries, to 6,000 - L - 115 bytes, then to one byte more. All counts come from ORC.
- Expect: at the first size the memory goes under the index. One byte more: "More" is made and takes it, and the index's output is at most 6,000. With `<` characters in the new title the escaped length counts. In a third row the user's edit of a child left room for neither line: the promotion waits, and MC never sees the tree.
- Runs: [U].

**T-D3-19 Finding the index after the user changed it**
- Verifies: PL3, PL5, UE1, D3-A5.
- Rows, what USR did to `pxc00001` before the night that promotes `pc000004`:

  | Row | The user | The new memory goes |
  |---|---|---|
  | a | renamed it `House rules` | under it; title, hint and `protected = true` stay |
  | b | moved it from the root to under `pc000001` | under it, where it now is |
  | c | moved it below two of their own indexes | under it |
  | d | added three own memories and one of another kind to it | under it |
  | e | pinned it | under it |
  | f | deleted it, keeping its children under the root | under a new `Project conventions` at the root's end; the deleted id isn't used again |
  | g | deleted it and named an own memory `Project conventions` | under a new index with the next title of T-D3-20 |
  | h | put it in a cycle: `pc000002` links back to it | under it; the walk ends |
  | i | made an own `index` called `Conventions`, with no `holds` | under `pxc00001`; the user's index is untouched |
  | j | moved its "More" index to the root's end, and `pxc00001` to under `pc000001`, the root's first entry | under the "More" index: the walk goes level by level, so the nearest to the root comes first |

- Expect also: nothing the user did is changed back.
- Runs: [U].

**T-D3-20 A taken title**
- Verifies: PL2, PL5, D3-A5.
- Rows: PA already has a live memory titled (a) `Preferences`; (b) ` preferences `, with other case and spaces; (c) `Preferences` and `Preferences 2`; (d) `More preferences`, when "More" is needed; (e) `Preferences` only in the user scope, only in `bench/`, only in a tombstone.
- Expect: the new index is titled `Preferences 2`, `Preferences 2`, `Preferences 3`, `More preferences 2`, `Preferences`. Summary and hint stay PL2's. MC finds no `duplicateTitle`. The other four "More" titles are `More how the user works`, `More project conventions`, `More where things are`, `More lessons learned`.
- Runs: [U], no git.

**T-D3-21 What goes straight into the root**
- Verifies: PL6, D3-A5.

  | Row | New memory | Root before | Goes |
  |---|---|---|---|
  | a | user `userPreference` | user root with 3 links | root's end; no `Preferences` index is made |
  | b | PA `userPreference` | 5 links | PA's root |
  | c | PA `projectConvention` with `stated` | 5 links | PA's root |
  | d | user `behavior` with `stated` | 3 links | user root |
  | e | PA `projectConvention`, `aiFailure`, `projectPointer`, not `stated` | 5 links | under their index |
  | f | (b) | 19 links | root, link 20 |
  | g | (b) | 20 links | T-D3-22 |
  | h | (a), entry line L | entries of 1,800 - L bytes | root, at exactly 1,800 |
  | i | (a) | one byte more | not the root |
  | j | (b), entry line L | entries of 3,600 - L bytes, then one more | root, then not |
  | k | two preferences, scores 50 and 50, one place left | 19 links | the smaller id gets the root, the other goes under `Preferences`, which is there |

- Runs: [U].

**T-D3-22 A full root**
- Verifies: PL7, OPS5, D3-A5, D3-G3.
- Setup: PA's root with 20 links, all indexes there with room. A new preference with score 50. The entry `e` is a `projectConvention` by dream; the other entries score 90.

  | Row | `e` | Result |
  |---|---|---|
  | a | score 49.999 | swapped: the new one stands in `e`'s place, `e` is last under `Project conventions` |
  | b | 50.000, then 50.001 | no swap; the new one goes under `Preferences` |
  | c | 10 and pinned; `protected`; `author = "user"`; `placedByUser` | no swap, one row each |
  | d | an `index` by dream, which has no score | no swap |
  | e | no score in the ledger | no swap |
  | f | 30, and another by dream with 20; then both 20 | the 20; then the smaller id |
  | g | 10, and the new one is a convention not `stated` | no swap: it never goes to the root |
  | h | 10, and with the new line the root would have 3,601 bytes | no swap |
  | i | 10, and its own index and "More" are full | no swap |
  | j | 10, and all others were put there by the user (a root the user filled) | swapped; the user's 19 keep place and order |

- Expect also: `e`'s file is byte-identical in every row. Two new preferences and two lower entries give two swaps, one each: every promotion tries the root, then its swap, then its index, before the next one starts (T-D3-77).
- Runs: [U].

**T-D3-23 No room at all**
- Verifies: PL8, WR12, D3-A5.
- Rows: (a) PA's root is full with entries that can't be swapped, and the kind has no index yet; (b) the same by bytes; (c) index and "More" are full; (d) PA has 500 files in `nodes/`; (e) the user scope has 200; (f) PA has 499 and the memory needs a new index as well; (g) PA has 500, one of them an index that has room, for a `promote` and an `unbench`; with 499 the memory goes live.
- Expect: the memory stays in `bench/` with the same bytes. The operation is in `waiting` with its decision and no event. The note's line asks the user to group entries. Everything else of the night is committed, and MC is called once: no refusal round is spent on it. When USR groups three entries the next day, the next night promotes it with no model call.
- Runs: [U].

---

## What a dream can do (OPS), PR2

**T-D3-24 The golden night**
- Verifies: OPS2, OPS3, OPS6, PL2, PL3, WR1, WR2, WR4, WR10, D3-A9, I.
- Setup: MEM-D, NIGHT-D, FC at T0.
- Expect: `applied`, with one commit on `C0`. The references of `ph000003` were looked up first (CK8). Its tree is MEM-D's with exactly these differences, worked out by hand:

  | File | After |
  |---|---|
  | `user/nodes/vxb00001.md` | links `vb000001`, `vb000002` |
  | `user/nodes/vb000002.md`, and gone from `user/bench/` | the same bytes but `updated` |
  | PA `root.md` | open `pc000001`, `pxc00001`, `pxh00001`, `pk000001`, `nx000001` |
  | PA `nodes/nx000001.md` | new index `Preferences`, `holds` `userPreference`, links `pp000001` |
  | PA `nodes/pxc00001.md` | links `pc000002`, `pe000001`, `pc000004` |
  | PA `nodes/pc000002.md` | open `pc000006` in the place of `pc000003`, then `pc000007`, conflicts `vp000001`; one evidence item more, at the end |
  | PA `nodes/pc000003.md` | gone; `tombstones/pc000003.toml` is T3 |
  | PA `bench/ph000001.md`, and gone from `nodes/` | the same bytes but `updated` |
  | PA `nodes/ph000003.md`, and gone from `bench/` | the same bytes but `updated` |
  | PA `nodes/pxh00001.md` | links `ph000003` |
  | PA `nodes/pc000004.md`, and gone from `bench/` | the same bytes but `updated` and one `conflicts` link to `pc000001` |
  | PA `bench/pc000005.md` | new |

- `updated` is T0 in every file above, and unchanged everywhere else. `pp000001.md`, `user/root.md` and all of PB are byte-identical.
- The message, byte for byte:

  ```
  svapna memory: dream

  Svapna-Actor: dream
  Svapna-Action: dream
  Svapna-Dream-Run: <runId>
  Svapna-Project: 3f2a9c4e-1b7d-4e8a-9c0f-5d6e7f8a9b0c
  Svapna-Project: user
  Svapna-Node: nx000001
  Svapna-Node: pc000002
  Svapna-Node: pc000003
  Svapna-Node: pc000004
  Svapna-Node: pc000005
  Svapna-Node: ph000001
  Svapna-Node: ph000003
  Svapna-Node: pxc00001
  Svapna-Node: pxh00001
  Svapna-Node: vb000002
  Svapna-Node: vxb00001
  ```

- The ledger gains `scoreSet` 50000 for `pc000004` and `vb000002`; `bench` `none` for both and for `ph000003`; `bench` `stale` for `ph000001`; `bench` `probation` with its day for `pc000005`; and the `source` lines of `pc000002`'s new item and of `pc000005`'s evidence. Nothing else.
- Each `bench` line has `since`, `from` and `until`. For the ones that start tonight, `since` and `from` are tonight's day, and `until` is what the decision gave, a day or null. Each `source` line has `chat`, `task`, `message`, `day` and `origin`, as the decision gave them.
- Runs: [U].

**T-D3-25 What a dream may never do**
- Verifies: OPS1, OPS7, UE1, D3-G5, D3-A4.
- Rows, each operation handed to `build` on MEM-D: `delete`, `benchStale` and `demote` of `pk000001` (pinned); `delete`, `benchStale` and `demote` of `pc000001` (by the user), of `pe000001` (`protected`), and of `pxc00001` after the user renamed it; `delete` and `benchStale` of `pc000007` with `placedByUser` in the ledger; `delete` with the reason `userDeleted`, `userRejected` or `undone`; `addEvidence` for an index; `delete` of `root`; any operation naming an id of another scope; and `promote` of a tombstone's id.
- Expect: not one changes a file or has a ledger line. Each forbidden one gives the note a line that names the memory; the caller's own errors (a forbidden reason, evidence for an index, `root`, another scope) give a diagnostics line instead, and never end the night. The `promote` of a tombstone's id is left out without a line: the user deleted it since. The rest of the night is applied. `demote` of a pinned memory that isn't in the root changes nothing either.
- Controls that work: `benchStale` of `ph000001`, a dream's own that nobody edited or placed; `addEvidence` on `pk000001`, `pc000001`, `pe000001` and the placed `pc000007`.
- [S] `Op` has exactly the seven forms, none carries a title, a summary, a body or a flag for a live memory, and no other public call of `svapna-dream` changes memory.
- Runs: [U] + [S].

**T-D3-26 At most five items of evidence**
- Verifies: OPS2, FM3, D3-A4.
- Setup: a live preference; items are written as `T` (typed), `R` (reply), `P` (pasted), `H` (harness fact), `C` (repo), numbered by date.

  | Row | In the file | Added | After |
  |---|---|---|---|
  | a | T1 | T2 | T1 T2 |
  | b | T1 T2 T3 T4 T5 | T6 | T2 T3 T4 T5 T6 |
  | c | T1 P2 P3 P4 P5 | P6 | T1 P3 P4 P5 P6: the last typed one stays |
  | d | T1 P2 P3 P4 P5 | T6 | P2 P3 P4 P5 T6: T1 isn't the last typed one any more |
  | e | T1 R2 | R3 | T1 R3 |
  | f | T1 | T2 to T9 in one operation | T5 to T9 |
  | g | T1 | T1 again, the same hash | unchanged, and no commit if that is all |
  | h | two items of one date, then three later | one more | the first of the two in the file goes |
  | i | pointer: C1 T2 T3 T4 T5 | T6 | C1 T3 T4 T5 T6: the last one its kind needs stays |
  | j | `aiFailure`: H1 P2 P3 P4 P5 | P6 | H1 P3 P4 P5 P6 |
  | k | T5 P6 P7 P8 P9 | P1, older than all | T5 P6 P7 P8 P9: the new one is the oldest, and goes at once. Nothing of the file changes, `v` neither |

- Expect also: the same on a benched memory, whose approval hash still fits. Only evidence, `updated` and `v` change. The ledger gets a `source` line for every added item, also for one that left the file.
- [P] For random lists: at most 5 items, at most one `R`, at least one `T` if there ever was one, and MC never reports `evidenceKind` on a file that passed before.
- Runs: [U] + [P].

**T-D3-27 The children of a memory that leaves**
- Verifies: OPS3, PL3, WR4, D3-A6.
- Setup: `D` is a dream's own memory, neither pinned, edited nor placed. It leaves by `delete`, then again by `benchStale`. `X` is its child.

  | Row | Setup | After |
  |---|---|---|
  | a | `D` under index `A`; children `X`, `Y` | `X`, `Y` in `D`'s place in `A`'s links, in their order |
  | b | `D` under `A` and `B`; then under `A` and the root | `X` in `D`'s place in both; then in `A` only |
  | c | `X` also under a live memory that the root reaches without `D` | no new link |
  | d | `D` in the root | `X` under its kind's index, made if needed; not in the root |
  | e | `D` under `A` with 20 links; children `X`, `Y` | `X` in `D`'s place, `Y` under its kind's index |
  | f | `A` full by bytes once `X`'s longer line takes `D`'s place | `X` under its kind's index |
  | g | `D` in the root, `X` an `index` | `X` in the root, in `D`'s place |
  | h | `D` under a full `A`, `X` and `Y` both `index` | `X` in `D`'s place, `Y` at the root's end; with a full root the operation waits |
  | i | `D` in the root, no place under `X`'s index, its "More" or the root | nothing changes; the operation waits, the note asks |
  | j | `D` and its child `X` both leave tonight; `X`'s child is `Z` | `Z` in `D`'s place in `A`; the order of the two operations doesn't matter |
  | k | `X` pinned; `placedByUser`; by the user | moved all the same, text and flags as they were |
  | l | `D` in PA with an `open` link to `vp000001` of the user scope | no new link: `vp000001` is reached from its own root |
  | m | `X` has a second parent, its own child `Y`, which only `X` reaches | `X` in `D`'s place, though it still had a parent |
  | n | `D` has no children | only the links to `D` go |
  | o | `D` under `A` with 20 links and `B` with 5; children `X`, `Y` | `X` in `D`'s place in both, `Y` in `B` only |
  | p | `X` links back to `D`; `D` under `A`, then in the root | `X` in `D`'s place in `A`, then under its kind's index; `X` itself only loses its link |

- Expect also: every link to `D` is gone, `conflicts` ones included, from every scope. PV finds no orphan in any row.
- Runs: [U].

**T-D3-28 Deleting**
- Verifies: OPS1, OPS3, FM6, D3-A1.
- Setup: `pc000003`, linked with `open` from two parents, and with `conflicts` from `pc000001` and from a bench file.
- Steps: delete it with `faded`; again with `stale`. Delete an empty index a dream made, with `faded`, and a memory whose summary holds an escape.
- Expect: the file is gone and the tombstone equals its golden form: `deleted` is T0, the hashes are the file's in its order, there is no `summary` and no `kind`. Links from `nodes/` and roots are removed; the bench file is byte-identical. The deleted text is still in the history at `C0`. The next night's `new_id` never gives the id again.
- Runs: [U].

**T-D3-29 Stale and back**
- Verifies: OPS3, OPS6, CK8, PL3, WR3, D3-G7, D3-A6.
- Setup: `ph000001`, with a child, a `conflicts` link out to `pc000001` and one in from `pc000002`.
- Steps: night 1 `benchStale`; `memory_open` of the id in a new task; night 2 `unbench` with its reference `Present`; again with `CommitMissing`; again after `pc000001` was deleted meanwhile.
- Expect: night 1: the file is in `bench/` without `open` links, all other bytes but `updated` equal, the child is under the old parent, the link from `pc000002` is gone, the ledger says `stale`, the score is as it was, and the open answers `No such memory.` Night 2: back in `nodes/` under `Where things are`, never in the root, with `conflicts` only to memories that are live; the children stay where they went. `CommitMissing`: it stays benched and the operation waits. So it does when its index and "More" are full.
- The same `benchStale` when the user wrote `ph000001`, edited it or placed it, one each: refused. The file, its links and its child stay, there is no `bench` line, the note names it, and the open still answers with it. No reference is ever edited.
- Runs: [U].

**T-D3-30 Out of the root**
- Verifies: OPS1, OPS5, PL3, UE1, D3-A13, D3-R2.
- Setup: MEM-D; `demote` of one PA root entry a row.

  | Row | Entry | After |
  |---|---|---|
  | a | `pp000001`, no `Preferences` index yet | under a new one; the freed root link takes the index |
  | b | the same with a root of 20 links | the same |
  | c | a convention by dream | last under `Project conventions` |
  | d | one that already has a link from its index | only the root's link goes |
  | e | its index and "More" are full | stays in the root, the operation waits |
  | f | in the root because the user put it there by a relink, never edited, score 0, `placedByUser` in the ledger | not moved; the note says so |
  | g | (f), then the same entry in a swap (PL7), in 30 nights in a row | not moved |
  | h | moved by the user from the root to an own memory | not moved |
  | i | (h), and the user later deleted that memory and kept this one in the root | not moved |

- Expect also: the file of the entry never changes. In (f) to (i) `addEvidence` still works, and `benchStale` is refused. The place is found by comparing the trees around the user's commit (D7 US1): its trailer names only the parent, and the case checks that.
- Runs: [U].

**T-D3-64 A bench file that is dropped**
- Verifies: OPS7, OPS1, FM6, CK7, WR5, D3-A1, D3-A10.
- Setup: `pc000004` on the bench with its approval hash, and a bench file with a `conflicts` link to it.
- Rows: `delete(pc000004, dropped)` because (a) it expired, (b) it was contradicted, (c) it fails OPS4; (d) the user edited it, so it is `protected`; (e) `dropped` for a live memory; (f) the user edits or rejects it at P2 of T-D3-36; (g) the user restores it the next day.
- Expect: (a) to (c) the file is gone and the tombstone is T5 byte for byte. The other bench file is byte-identical, no root or index changes, and the delete counts toward the 50. Nothing is left in `bench/` that can start a probation again, in 30 nights. The id isn't used again. (d) it stays, and the note asks. (e) refused with a diagnostics line, and the memory stays. (f) left out; the edit, or the user's `userRejected`, stands. (g) it is a live memory of the user's, `protected`, and no dream drops it.
- Runs: [U].

**T-D3-31 Only the approved text is promoted**
- Verifies: OPS4, OPS7, D3-A10, D3-R3.
- Setup: `pc000004` on the bench with its approval hash in the ledger; each row an outside commit that the user acknowledged, changing the bench file, or a user's own edit.
- Rows and expect:

  | Row | Changed | Result |
  |---|---|---|
  | a | nothing | promoted, the bytes of T-D3-24 |
  | b | title; summary; hint; body; kind; `stated`; a code reference's path, symbol, branch or commit; one more reference | never promoted: the file is deleted with a tombstone `dropped`, in the same commit, and the note has one line |
  | c | evidence; `updated`; `model`; a `conflicts` link | promoted |
  | d | an `open` link added | promoted without that link |
  | e | title and body by the user, so `protected = true` | promoted with the user's bytes, `protected` stays |
  | f | (e), and the user's title is now that of a live memory | it waits with `duplicateTitle` before MC sees it, and counts no refusal (T-D3-68) |
  | g | a letter's case; NFC to NFD; a space at the end of the body's line | as (b): the comparison is exact |

- `scope` can't differ without the id changing scope; a hand-made tree shows that the hash covers it. A tick of the clock changes nothing.
- Runs: [U].

---

## The writer (WR), PR2

**T-D3-32 `build` is a pure function**
- Verifies: WR2, WR4, PL1, must not 2, D3-A4.
- [P] 300 inputs from GEN: `build` twice in one process, once in another process with other hash seeds, once with FC a year on but the same time passed in.
- Expect: the same bytes each time: changes, events, waiting, in the same order. New ids are the ones passed in, used in order, none twice, and what is left over is unused. SEAM-FS and the process log show no file, clock, random source, git or network used by `build`.
- [S] Its signature has no repo, clock, provider or path, and `svapna-dream` still has no dependency on `svapna-agent` or a provider (D1 Y3).
- Runs: [P] + [S], no git.

**T-D3-33 Room freed tonight is used tonight**
- Verifies: WR4, PL4, PL7.
- Rows: (a) an index and its "More" are full; tonight a `delete`, then the same with a `benchStale`, frees a place and one promotion needs it; (b) the root has 20 links; tonight a `demote` frees one and a new preference needs one; (c) `addEvidence` for a memory that goes to `bench/` tonight; (d) two promotions with scores 50 and 60 and one place; (e) the same with equal scores; (f) PA has 500 memories, one is deleted and one promoted, whose index is there.
- Expect: (a), (b), (f) both happen in one commit. (c) the evidence is in the bench file. (d) the 60, (e) the smaller id; the other waits. Handing the operations in reverse order gives the same bytes.
- Runs: [U].

**T-D3-34 Fifty memories, a thousand files**
- Verifies: WR5, WR12, M1 W1.
- Rows: (a) 50 promotions and 30 `addEvidence`; (b) 51 and 30; (c) 10 deletes, 20 moves, 40 promotions and 10 new bench files; (d) a `delete` of a user memory that 1,010 files of three projects link to; (e) (d) so that exactly 1,000 files change, and one more operation; then with one file more; (f) the night after (c).
- Expect: (a) all. (b) 50 and all evidence; the last promotion by WR4's order waits. (c) all deletes and moves, 20 promotions; the rest waits. (d) nothing of it is written, not a part; it waits and the note says so; M1 never sees more than 1,000 changes. (e) the delete, and the other waits, since it would pass 1,000; with one file more the delete waits. (f) what waited is applied with no model call. Indexes, parents and children that only change links don't count toward the 50.
- Runs: [U].

**T-D3-35 Code references are looked up before the lock**
- Verifies: WR3, WR12, CK8, M2 GR10, M2 CR6.
- Setup: `pc000004` with two references, `ph000003` with one; the lock log and the resolver's call log.

  | Row | | Result |
  |---|---|---|
  | a | all `Present` | promoted, unbenched |
  | b | one `PathMissing`; one `Unchecked { timedOut }`; no checkout | that memory waits, with `codeRefNotFound`; the others go on |
  | c | a user's edit between the first build and the lock frees a place, so the build inside the lock wants to promote one more memory with a reference nobody looked up | that memory stays out tonight; no lookup starts |
  | d | (c) without a reference | promoted |
  | e | a reference already in `nodes/`, whose commit has gone, on a memory that only gets evidence | never looked up, never blocks |

- Expect also: the caller built once before `commit`. No Checkout-mode call starts between the state lock's or the repo lock's acquire and release. One 30-second deadline covers all projects.
- Runs: [I].

**T-D3-36 The user against the dream: before the commit**
- Verifies: WR6, UE1, OPS5, D3-A7, D3-R3, must not 3.
- Points, on FC: **P0** before `begin`, after the decisions were made; **P1** after the first build, before `commit`; **P2** at the gate after `build` inside `commit`; **P3** at the gate after `result.json`. Each act below at each point, on MEM-D with NIGHT-D: 4 points for each row. The night's result also holds D7's events: a `score` for `pc000002`, a `strike` for `ph000001`, a `cause` for its task, and the `decay` of the day.

  | Row | The user | What the night still does | What it leaves out |
  |---|---|---|---|
  | a | edits `pc000002` (gets evidence tonight) | all else, the `score` of `pc000002` too | the evidence and its `source` lines |
  | b | edits `pc000003` (to be deleted) | all else; `pc000003` stays, now `protected`, with its child | the delete |
  | c | edits `ph000001` (to be hidden) | all else, its `strike` too; it stays in `nodes/`, now `protected` | the move and its `bench` line |
  | d | edits `pp000001` (to leave the root) | all else | the move |
  | e | pins `pc000003`; pins `pp000001` | all else | the delete; the move |
  | f | relinks `pc000002` to the root's top | all, evidence too; the user's place is kept | nothing: links alone changed |
  | g | relinks `pp000001` to the root's top | all else; it stays at the top | the move: the trees around the user's new commits are compared before the next build (D7 US1) |
  | h | renames `pxc00001`, where `pc000004` goes | all: `pc000004` is linked from the renamed index | nothing |
  | i | deletes `pxc00001`, keeping its children in the root | all; `pc000004` goes under a new index | nothing |
  | j | deletes `pc000002` | all else; what the user's dialog kept stays where it put it, and `pc000006` takes the place of `pc000003` there | the evidence |
  | k | deletes `pc000004` from the bench as `userRejected` | all else; the tombstone stays | the promotion, its `scoreSet` and its `bench` line |
  | l | restores `pg000001`, a rejection that `pc000005` was matched against | all else | the new bench file |
  | m | deletes `pc000001`, which `pc000004` was matched against | all else | the promotion |
  | n | edits `bc000001` in PB, which nothing tonight touches | all | nothing |
  | o | creates a memory titled `Preferences` in PA | all; the new index is `Preferences 2` | nothing |
  | p | relinks `ph000001` to the root's top | all else, its `strike` too; it stays at the top, in `nodes/` | the move and its `bench` line: the user placed it (OPS1, OPS5) |

- Expect, every row and point: the user's commit is an ancestor of the dream's, and every file the user wrote has the user's bytes, except for links the night adds or takes. P0 gives no `staleBase`; P1 to P3 give one, and `build` runs once more with the same decisions and no model call. No own event of a left-out operation is in the ledger. D7's four events are there in every row, except the `score` in row j, whose memory isn't there any more (WR13). The run ends `applied`.
- Runs: [I]; rows a to p at P0 and P2 in CI, all of them **heavy**.

**T-D3-37 The user against the dream: after the commit**
- Verifies: UE1, UE2, WR10, WR13, D3-A9, must not 3.
- Points: **P4** after `W4.13`, before the ledger; **P5** after `applied`; **P6** the process ended at `W4.13`, restarted, and the user writes before `recover()`.
- Acts, each at each point: edits `pc000004`, just promoted; relinks it to the root; deletes it; rejects it; restores `pc000003`, just deleted; edits `pc000002` from a view of the older commit.
- Expect: the last one gets `staleBase` and nothing is lost. The others succeed on top of the dream's commit, also while the run is in doubt. The run is applied once: its events are in the ledger, also those of a memory the user has just deleted. The next night: nothing is promoted, deleted or moved again from the old decisions; the rejected memory stays gone; the restored one stays, with its bytes from the user; `recover()` never writes to memory.
- Runs: [I].

**T-D3-38 Five edits in a row**
- Verifies: WR6, D3-A7.
- Steps: at P2 of each attempt to commit, USR edits another memory: 1, 5 and 6 times in a row; and 5 times the same one that gets evidence.
- Expect: after 1 edit the second attempt commits, after 5 the sixth, with each of the user's edits kept. After 6: no commit, the run stays open with its decisions and answers, `commit_night` says to try again in an hour, no new model call. An hour later on FC it commits. No lookup of a code reference runs under the lock. Before each attempt the trees around the user's commits since the old base are compared, so a relink among them counts too.
- Runs: [U].

**T-D3-39 What counts as touched**
- Verifies: WR6, WR12, D3-A7, D3-R3.
- Rows, what changed in a file the decision was made on: links; `updated` with links; a pin; `protected`; evidence by an acknowledged outside commit; the body. And in a matched memory: links; body; a tombstone; moved to `bench/`; restored.
- Expect: left out with its own events only, except when only `links` and `updated` differ: then it is applied, unless the user placed the memory and the operation is a `demote` or a `benchStale`. What is left out waits, with hashes made again from the tree this night leaves; evidence for another text goes back instead (T-D3-71). A `score`, a `strike` and a `cause` that name the same memory are applied in every row (D7 E2). With a matched memory that changed, the decision doesn't run tonight either. Its candidate is back in the same `result.json`, open and without its verdict, so the next night doesn't apply it from store. That holds too when its own file changed as well (T-D3-72). What the night itself does to its file or to a matched memory is no change: a decision that waits runs the next night.
- Runs: [U], no git.

**T-D3-40 The checker refuses something**
- Verifies: WR7, WR12, D3-A8, D3-G6.

  | Row | Refused | Result |
  |---|---|---|
  | a | ten operations, the new bench text of one holds a redaction value | nine commit; the tenth waits with `secret`; its own events are absent; two attempts |
  | b | two promotions with one title | `duplicateTitle` names the first path; that one waits, the other commits |
  | c | SH: a problem on `nodes/pc000004.md` only, though it goes under `pxc00001` with two others | only `promote(pc000004)` waits |
  | d | SH: a problem on `pxc00001.md` | every operation that touched that file waits; the rest commits |
  | e | SH: a problem on PB's `root.md`, which nothing touched | no memory commit, `result.json` had `memory` false; the run's other results are applied; all operations wait; the note says so |
  | f | SH refuses another operation in each of 5 rounds, then passes | the rest commits |
  | g | the same with 6 | as (e) |
  | h | `moreProblems` with 100 others | every operation named waits, in one round. `moreProblems` itself never counts as a problem that names no operation; only when a real one names none, or a round took nothing out, does the night go without memory |
  | i | a refused delete whose child was moved | the child is back under it; no half of an operation is ever committed |

- Expect also: D7's events of the night, a `score` and a `strike` of a memory whose operation waits included, are in the ledger in every row, (e) too. In (a) to (d) MC accepts the end. No object of a refused round is in the repo. The problem's name is in the item and in the diagnostics, the text and the value are not. `staleBase` in the middle of the rounds starts neither count again.
- Runs: [U].

**T-D3-41 Refused three nights**
- Verifies: WR7, WR12, D3-A8.
- Steps: the same operation refused on nights 1, 2 and 3; refused on 1 and 2, left out by a user's edit on 3, refused on 4; refused on 1 and 2, applied on 3; two operations of the same memory, each refused twice.
- Expect: dropped after the third refusal, with one line in the note, and never tried again. A night when it was left out doesn't count and doesn't reset. The third is applied. The last ones aren't dropped. When the dropped operation is a `promote`, its bench file goes with it: it is deleted with `dropped`, by the next night at the latest, and its tombstone is there. The points and strikes of those nights stay. The count survives a restart. No model call in any night.
- Runs: [U].

**T-D3-42 Memory on hold or unavailable**
- Verifies: WR8, S7 of dreams.md.
- Rows: an outside commit, then a missing git, found (a) before the first build, (b) at P2, (c) between two rounds of WR7; then the user reverts, acknowledges, or starts memory fresh.
- Expect: `commit_night` stops with `memory(held ...)` or `memory(unavailable ...)`. The run folder, the decisions and the answers are there, memory and ledger are as before. After the user's answer the next call goes on: with a revert it gives NIGHT-D's end; with an acknowledge that changed `pc000002`, its evidence is left out as in T-D3-36; after a fresh start only the new bench file is written, since every other operation names a file that isn't there.
- Runs: [I].

**T-D3-43 The secret list can't be built**
- Verifies: WR9, M4 SL2.
- Rows: the key store can't be read at the first build; at the second, after a `staleBase`. Then it can again. And: a variable with a token-like name is set between the first build and the lock, and its value is in tonight's new text.
- Expect: nothing is written, neither to memory nor to the ledger nor to the candidates; the run stays open and says why, with no value. Later the same decisions commit. The list is built afresh for each attempt, so the last row is refused with `secret` for that memory only.
- Runs: [U].

**T-D3-44 Memory and ledger say the same**
- Verifies: WR10, D3-A9, D1 C3.
- [P] 200 nights from GEN, each followed by a compare of the ledger with the tree.
- Expect: `result.json` holds the own events of exactly the applied operations, all of D7's points, strikes, causes and decay, and the candidates' changes, in the same list. Every `bench` line has `since` and `from`, with `from` never before `since`, and every `source` line has `day` and `origin`. Each promoted memory has one `scoreSet` 50000 and `bench` `none`; each file in `bench/` that a dream put there has `probation` with a day, or `stale`; no live memory has either; no event names an id that was in no folder before the night and is in none after it, and nothing in `bench/` has the state `none`. Keys start with their kind, and building the same night twice gives the same keys.
- Runs: [P].

**T-D3-45 A bench file without its ledger line**
- Verifies: WR11, D3-A10, D3-R3.
- Rows: a file in `bench/`, valid for MC, and in the ledger (a) the approval hash, no bench state; (b) neither; (c) both, but the hash of another text; (d) neither, and the user made it `protected`; (e) the state `stale` and no approval hash.
- Expect: (a) one `bench` event `probation` with tonight as its first day; it isn't promoted tonight; the next night writes no second one. (b) named in the note once, never promoted in 30 nights, byte-identical. (c) deleted with `dropped` on its day, as T-D3-31 b. (d) as (b): only what a debate approved is promoted. (e) isn't from outside: a dream hid a live memory of a dream that had no approval hash, such as one an accepted outside change brought. A memory the user wrote can't be here by a dream (OPS1). It isn't named, and `unbench` can bring it back.
- Runs: [U].

**T-D3-46 Nothing paid for is lost**
- Verifies: WR12, D3-R4.
- Setup: a night in which one operation each waits because of PL8, WR3, WR5, WR6 and WR7, and one `demote` and one `addEvidence` wait too. For WR6 the user pinned the bench file, or edited it.
- Expect: `result.json` puts each candidate back with its decision, its text, its approval hash and the reason. After a restart, the next night with the cause gone applies them, and the count of model calls is zero. The bytes written equal those of a night without the cause, but for `updated`. The `demote` isn't stored: D7 finds it again. The evidence is in the scope's candidates under its memory's id, and the next night adds it and removes the item. A decision left out because a matched memory changed is the exception: T-D3-39. A stored promotion leaves out a `conflicts` target that isn't in `nodes/` any more.
- Runs: [U].

**T-D3-47 Already there**
- Verifies: WR13, D3-A15, D1 X3.
- Setup: NIGHT-D committed at `W4.13`, then the run opened again as D1's `unclear` does (T-D1-74).
- Steps: `commit_night` again with the stored decisions; the same after the user edited `pc000004`, relinked `pxc00001`, and deleted `pc000006`.
- Expect: no second memory commit, TREE unchanged, no second index, no second evidence item. Every event of the night is on exactly one line, and `applied` exists. The same for each operation alone, not only `promote`: a new bench file that is there, a delete whose tombstone is there, a move already made. After the user's changes: nothing of the user's is changed back.
- Events that name a memory in no folder, a `score` on one with no score included, are left out by D3, and never make `commit` answer `invalidChange`.
- Runs: [I].

**T-D3-48 Cuts**
- Verifies: D3-A9, WR1, WR10, D1 A1.
- Steps: DSI runs MEM-D and NIGHT-D with `commit_night`, cut at `C.note`, `C.res`, each `W4` point, `A.led-half`, `A.led`, each `A.cand`, `A.app`; each then a restart, `recover()` and `commit_night` again if the run is open. Again with a cut in the second build after a `staleBase`, and in the second round after a `checkFailed`.
- Expect: the tree is MEM-D's or T-D3-24's, and the ledger and candidates are of the same side. At the end there is one dream commit, each event once. The approval hash and the bench state of `pc000005` are there whenever its file is.
- Runs: [I]; three points in CI, all of them **heavy**.

**T-D3-65 The bench after a fresh start**
- Verifies: WR11, OPS7, D1 SF5.
- Setup: dream state was started fresh (D1 SF), so the ledger has a `fresh` line with `base`, and no approval hash or bench state from before it. The first dream after it.

  | Row | The file in `bench/` | Expected |
  |---|---|---|
  | a | in the tree of `base`, by a dream, never live | deleted with `dropped`; no `probation` starts |
  | b | in the tree of `base`, put there by an outside change the user accepted, neither `protected` nor written by the user, never live | the same, and not T-D3-45 (b) |
  | c | in the tree of `base`, live once by memory's history, hidden for its stale code | `unbench`: live again, with its text unchanged and no bench state |
  | d | as a, but `protected` by a user's edit | byte-identical, never promoted, named in the note |
  | e | put there by an outside change after the fresh start | as T-D3-45 (b): named in the note, never promoted |
  | f | put there by a dream after the fresh start; the approval hash is in the ledger, the bench state isn't | as T-D3-45 (a): its probation starts that day |
  | g | as c, and the user edited it while it was hidden | `unbench`: live again, with the user's text and `protected` |

- Expect also: MC accepts the commit. The tombstones of a and b have the reason `dropped`, and nothing is stored as rejected. A second dream changes none of a to e, nor g.
- Runs: [U].

**T-D3-68 A taken title waits**
- Verifies: WR7, WR12, PL2, OPS4.
- Rows: a `promote`, an `unbench` and a `bench` whose title is that of (a) a memory in `nodes/` of its scope; (b) the same with other case, spaces or NFD; (c) a memory of another scope, one in `bench/`, a tombstone; (d) a memory in `nodes/` that leaves tonight; (e) another promotion of tonight; (f) a title the user gave a live memory since.
- Expect: (a), (b), (d), (f) wait with `duplicateTitle`, with a line for the note and no refusal counted: the base's `nodes/` decides. (c) is applied. (e) both are built, and MC decides (T-D3-40 b). A new index takes another title instead (T-D3-20).
- Runs: [U].

**T-D3-69 An output that would be too long**
- Verifies: PL8, WR12, OPS4, M2 SZ2, SZ5.
- Rows, each at the limit and one over: (a) the memory's own `memory_open` output with its new `conflicts` lines; (b) the output of a memory it conflicts with, which shows the new line too; (c) 10 `conflicts` links; (d) a user memory whose output is longest when it is opened in a project whose memories name it; (e) the same as (a) and (b) for an `unbench`, whose links come back with it.
- Expect: at the limit it is applied. Every memory that was measured is named with the operation, so the checker's refusal of one finds it. One over: it waits with `openOutputTooLarge` and a line for the note, no file changes, and the rest of the night is applied. All sizes come from ORC.
- Runs: [U].

**T-D3-70 `demote` of what is the user's**
- Verifies: OPS1, UE1.
- Rows: `demote` of a memory in the root, and of one under an index, that is by the user, `protected`, pinned, or placed by the user.
- Expect: nothing changes, and the note names the memory, each once.
- Runs: [U].

**T-D3-71 Evidence for a memory that was reworded**
- Verifies: WR6, WR12.
- Rows, what changed in the memory since: (a) title, summary, hint, body, kind or a code reference; (b) a pin, `protected`, other evidence; (c) links and `updated`.
- Expect: (a) the evidence goes back to the candidates open, without its memory, and nothing waits. (b) it waits, and the next night adds it. (c) it is added tonight.
- Runs: [U].

**T-D3-72 Its own file and a matched memory both changed**
- Verifies: WR6.
- Steps: the user edits the file of an operation and a memory it was matched against; then either alone.
- Expect: with the matched one changed, the candidate is back without its verdict, whatever else changed. With its own file alone, it waits.
- Runs: [U].

**T-D3-73 What an earlier try of this run committed**
- Verifies: WR13, WR10, WR6.
- Setup: a night's operations; between the try and now the user edits, deletes or rejects some of the memories.

  | Row | The run's own commit since the decisions' base | Result |
  |---|---|---|
  | a | none, and a result is there already | the user's doing: no own event at all, no `source` line, nothing waits |
  | b | made | memory isn't written again. The operations its tree shows against its parent's get all their own events, also when the user has deleted the memory since, `scoreSet` before a `score`. The rest waits, and one that was matched against a memory the user has rejected since goes back. What that commit itself did to a matched memory is no change of the user's: that one waits, and runs the next night |
  | c | it can't be told | a result that is there counts as ours, but a promoted memory that has a score already gets no event. A `delete` is there only with its own reason; at any other tombstone it is left out |

- Runs: [U].

**T-D3-74 Several operations in one item**
- Verifies: WR12.
- Setup: a promotion and evidence for the same benched memory, from two chats; then evidence for one memory on two nights.
- Expect: `waiting` is a list, one entry for each operation, each with its own count of refusals. Both rest in the `benched` candidate, whose `chats` names every chat once. Evidence for one memory is one entry with each item once. The next night applies them, with one line for each.
- Runs: [U].

**T-D3-75 A promotion refused three times, and its `delete`**
- Verifies: WR7, OPS7, OPS1.
- Steps: a promotion is refused on three nights, with a night without a refusal in between.
- Expect: the count rises only on a night that refused it. After the third its bench file goes with `dropped` in the same build, with a line for the note. When that night has no memory, or the `delete` is refused too, the `delete` waits in the item with a count of its own, and the next night runs it. A bench file that is pinned, `protected` or by the user stays, and the note says that the promotion was refused three times; one whose text the user changed stays too, and the note says it was kept. Every other operation refused three times is dropped with a line for the note, and is never tried again.
- Runs: [U].

**T-D3-76 An operation on a memory that left in the same build**
- Verifies: WR4, WR10, WR12.
- Rows: a `delete` of a memory, and in the same night each other operation on it.
- Expect: the `delete` alone is applied. The other has no event, nothing of it waits, and it isn't an error. One row is different since 29 Dec 2026 (issue 347): when the night drops the memory from the bench, tonight's evidence for it becomes a claim (T-D3-86).
- Runs: [U].

**T-D3-77 Root, swap, index: one promotion after the other**
- Verifies: PL6, PL7, WR4.
- Setup: a root with 19 links and one low entry; three new preferences with scores 60, 50 and 40, given in any order.
- Expect: the 60 takes the last place, the 50 the low entry's, the 40 goes under `Preferences`. With equal scores the smaller id goes first. A swapped entry isn't swapped in again.
- Runs: [U].

**T-D3-78 No root of another scope takes a child**
- Verifies: OPS3.
- Setup: a user memory with children leaves; a project's root, a project's memory and a user's index link to it.
- Expect: the project's root only loses its link. The project's memory gets the children in its place, if they have room, but that never counts as reaching them: they are placed in the user scope too. No file gets a second link to one memory.
- Runs: [U].

**T-D3-79 A reference that isn't there**
- Verifies: WR3, WR12, CK8.
- Rows: one of the references of a promotion, and of an `unbench`, is missing in the results, `CommitMissing` or `PathMissing`.
- Expect: it waits with `codeRefNotFound`, with no refusal counted, and the rest is applied. References that are in `nodes/` already are never asked for. Without any results, as in the first build, nothing waits for them.
- Runs: [U].

**T-D3-80 What is stored comes back whole**
- Verifies: WR12, D3-R4.
- Setup: a night without memory with one operation of each of the seven forms, each with hashes, matched memories (one of them absent), own events, the events for going back, chats and a count.
- Expect: after a restart `kept(state)` gives exactly the decisions `build` stored: every field equal.
- Runs: [U].

**T-D3-81 A stored decision that can't be read**
- Verifies: WR12.
- Rows: an entry of `waiting` that is no object, has an unknown field, a bad id, scope, hash, reason or evidence, or a count below 0; a `waiting` that is no list.
- Expect: it is counted, so that the diagnostics can say it; the good entries beside it are read.
- Runs: [U].

**T-D3-82 An index of a dream has exactly its text**
- Verifies: CK9, PL2.
- Rows: a new file in `nodes/` under the action `dream` that differs from PL2's row for its `holds` in the summary, the hint, the body or a code reference; a title that is neither the row's, nor its "More" form, nor one of them with a number from 2 on; every right one.
- Expect: `dreamWroteOther` for each wrong one, nothing for the right ones. An index that was there before isn't held to it.
- Runs: [U], in `svapna-memory`.

**T-D3-83 The sizes are those of the text**
- Verifies: WR2, M2 SZ5, SZ6.
- [P] For random memories, with characters that are escaped and ones of several bytes: the entry line and the open output that `Lengths` counts have the bytes that are really written.
- Runs: [P], in `svapna-memory`.

**T-D3-84 A title that holds a secret**
- Verifies: WR9, WR12.
- Rows: a `promote`; a `delete` of a benched and of a live memory, whose tombstone would hold the title; a promotion whose file got another title from outside, so that OPS4 drops it, and the new title holds the value.
- Expect: each waits with `secretTitle` and a line for the note, before MC sees it; no file changes, and neither the note nor the diagnostics hold the value.
- Runs: [U].

**T-D3-85 The two new events**
- Verifies: OPS4, OPS5, D1 L2, L6.
- Expect: `approved:<id>` sets the hash once, and the same key does nothing the second time; any other key for it is refused. `placedByUser` keeps the last day. Neither gives a memory a score or a bench state. Both are the same after a restart.
- Runs: [U], in D1's target.

**T-D3-86 Tonight's words for a memory that leaves the bench in the same build**
- Verifies: WR12, WR10, WR13 (issue 347, fault 5).
- Setup: `pc000004` is on the bench, with an older source and the older item `w1`. Tonight's evidence for it has a new source and the new item `w2`.

  | Row | How the memory leaves | Tonight's words |
  |---|---|---|
  | a | this night drops it (`delete`, `dropped`) | a claim with a new id: tonight's sources only, no verdict; `w2` stays, `w1` leaves |
  | b | the file is gone from memory, and there is no tombstone | the same |
  | c | the user rejected it during the run | nothing comes back |
  | d | an undo of the user took it away | nothing comes back |
  | e | another tombstone: `userDeleted`, `faded` | nothing comes back |
  | a2 | as a, with words of two projects for one memory of every project | both claims are there, each with its own instruction behind it |
  | f | it didn't leave: the drop couldn't be applied and waits | a claim at once, as in a, and no evidence for the memory; the later night that applies the drop leaves the claim alone. A drop that the user's yes stops doesn't wait: the words are evidence |
  | g | a live memory that this night deletes as `faded` | as before the change: nothing of it waits |
  | h | the run finds its own commit after a cut (WR13), and that commit dropped the memory | as a, once, also after a second restart |
  | i | as h, but the commit found doesn't touch the memory | the evidence waits as before |

- Expect in a, b and h: no `source` event for the memory that left. The claim is in the project's list where the words were said. The next night groups it.
- Runs: [U].

**T-D3-87 A decision that can't be read stays as it is**
- Verifies: WR12 (issue 347, fault 10).
- Setup: a record with two entries in `waiting`: one good, one that this svapna can't read (an operation with a name of a later version, with fields, numbers and characters of its own).

  | Row | What happens | The unreadable entry |
  |---|---|---|
  | a | the good one is applied tonight | there, byte for byte; the good one is gone |
  | b | the good one waits again, with one more refusal | there, byte for byte, beside it |
  | c | new evidence is added to the record; its bench state changes | there, byte for byte |
  | d | three nights and a restart after each | there, once |
  | e | the memory is live, and evidence waits under its id in the list | there, byte for byte, after the evidence is applied |
  | f | an open claim whose accepted text waited in the unreadable entry | the claim is open without a verdict and is debated once; its new text goes on the bench |
  | g | the memory goes | goes with the record |
  | h | the night also adds evidence to the memory, and the user typed against it | what speaks against it is in the record, as without the entry |

- Expect: the count for the diagnostics stays as T-D3-81 says. A row f claim isn't debated a second time on the night after for the same reason.
- Runs: [U].

**T-D3-88 The ids of new indexes**
- Verifies: WR2, PL2. Added on 29 Dec 2026, when a replay of the golden set gave two homes with different ids.
- Setup: MEM-D and a night that makes a new index in PA and changes the user scope too.
- Rows: (a) one night with the same run id in two homes with other paths; (b) the scopes of one run; (c) the same tree under two run ids; (d) a tree that already holds six of the ten ids of PA that this run would get, one each in `nodes/`, `bench/` and `tombstones/` of PA and of PB, and one that holds all ten; (e) a run that goes on with stored ids that aren't those it would make.
- Expect: there are always ten valid ids for each scope, none twice. (a) the same ids, and the memory tree of both homes has the same bytes. (b), (c) no id in common. (d) a taken id is never among the ten, and another one is there in its place; those that are free stay. (e) the stored ids as they are, and the new index has the first of them.
- Runs: [U], git.

---

## What the user does (UE), PR2

**T-D3-49 After the user edited it**
- Verifies: UE1, OPS1, OPS5, D3-G5.
- Setup: USR edits, in turn, a dream's memory in `nodes/`, one in `bench/`, and an index a dream made. Then 40 nights in which D7's operations name it whenever its score or its file would ask for it.
- Expect: `protected = true` from the edit on. In 40 nights only its evidence, and its links (as a parent, or for a child that moved up) change; its own place changes only as OPS3 moves a child. `demote` is refused as `benchStale` is. A live one is never hidden: `benchStale` is refused and the note names it. The benched one may still go to `nodes/`, with the user's text. None is ever deleted: the note asks, and nothing happens without an answer. Text, `created`, author and flags stay the user's to the byte.
- Runs: [U].

**T-D3-50 Rejected, faded, restored**
- Verifies: UE2, UE3, FM6, WR6.
- Steps: USR deletes `pc000002` with the plain choice, `vb000001` with "This is wrong", and the benched `pc000004` with "This is wrong". Later USR restores `vb000001`, and `pc000003`, which a dream deleted as `faded`. D7's events are scripted as D7 US2 gives them.
- Expect: tombstones with `userDeleted` (`v = 1`, no summary), then `userRejected` (`v = 2`, with `summary` and `kind`) twice, each accepted by MC under the action `delete`. A restore removes the tombstone, and MC accepts that too. In the first night after it D3 applies D7's `scoreSet` 50000 and writes none of its own; the restored memories stay in `nodes/`, with `protected`. A stored decision to delete or promote either isn't applied. D3 never removes or changes a tombstone in any step.
- Runs: [U].

---

## Properties (GEN), PR2

**T-D3-51 Random trees, random nights**
- Verifies: OPS1, OPS2, OPS3, OPS5, PL4, PL5, PL6, WR5, UE1, D3-A4, D3-A6.
- [P] 24 cases on every run with up to three nights; 500 and 20,000 on demand (**heavy**), each up to five nights of up to 80 operations, forbidden and nonsense ones included. When two of one night would go live with one title, the later one counts as refused and the night is built again, as after the checker (T-D3-68 e).
- Expect after each night, with the test's own parser and walks:
  1. no field of CK5 changes for any id in `nodes/` before and after; a file moved between `bench/` and `nodes/` keeps them too;
  2. a pinned memory is in `nodes/`, and in the root if it was; its parents change only where a parent left;
  3. a memory with `placedByUser` has the same parents, except where OPS3 moved it, and never goes to `bench/` and is never deleted;
  4. nothing by the user or `protected` is deleted or leaves `nodes/`;
  5. every file in `nodes/` is reached from its own root, so there is no orphan;
  6. every id that left has a tombstone; no tombstone changed or went;
  7. MC accepts the whole tree;
  8. each operation is applied, waiting or refused, exactly one of them, and has its own ledger lines only when applied; D7's points, strikes, causes and decay are there either way;
  9. at most 50 memories and 1,000 files changed; at most one "More" index for each kind and scope is made by the dream; no root or index is over its limits;
  10. a user's `v = 1` file is unchanged, or differs only in links, evidence, `updated` and `v`.
- A failing case is made smaller and printed as a tree and a list.
- Runs: [P].

**T-D3-52 Random nights with the user in between**
- Verifies: WR6, WR7, WR13, OPS5, D3-A4, D3-A7, D3-A9, must not 3.
- [P] 60 cases in CI, 1,000 on demand (**heavy**): NIGHTs from GEN; at random gates USR edits, relinks, pins, deletes, restores, rejects or creates; SH adds random refusals; one cut with a restart at a random point.
- Expect: T-D3-51's list, and a model of the user's acts: the last text, pin and place the user gave each memory is what memory holds, except where OPS3 had to move it. Nothing the user deleted or rejected is back. No two dream commits carry one run id. Memory and ledger agree as in T-D3-44.
- Runs: [P] + [I].

**T-D3-53 Random writers that break the rules**
- Verifies: CK5, CK7, D3-A4, D3-G4.
- [P] 500 cases: a valid night's change set with one to three random changes put in by hand (a field of a live memory, a pinned memory moved or removed, a user's or a `protected` memory removed or moved to `bench/`, a tombstone removed, a text changed on the way to or from `bench/`), sent through `write_run` with MC.
- Expect: each is refused with `checkFailed`, naming the file; memory stays where it was, and the object count too. Without the changes the same set is accepted.
- Runs: [P].

---

## What the agent sees (WK), PR3

**T-D3-54 Golden: the new kinds**
- Verifies: WK1, WK2, WK4, D3-A11.
- [U] `render_open` of G1 in the user view (336 bytes, no LF at the end):

  ```
  <memory-node id="vb000001" kind="behavior" scope="user">
  Title: Tests before a commit
  Summary: Runs the whole test suite before a commit, also for small changes.
  This is a habit svapna noticed. Suggest it when it fits; don't act on it by yourself.
  Body:
  When a change is ready to commit, consider running the tests first.
  </memory-node>
  ```

- [U] `render_open` of G2 (244 bytes):

  ```
  <memory-node id="pf000001" kind="aiFailure" scope="project">
  Title: Snapshot run failed without the flag
  Summary: The snapshot suite fails when UPDATE isn't set.
  Body:
  What went wrong: the snapshot suite was run without UPDATE=0.
  </memory-node>
  ```

- [U] G3 has `kind="userPreference"`, title and summary and nothing else. G5 has `Open next:` with its two entries. A `behavior` with an empty body has the fixed line last, before the closing tag, and no `Body:`. A `behavior` whose own body holds the fixed line, or `Body:`, forges nothing: the fixed one comes before the first `Body:`. With code references, `Open next:` and conflicts, the line comes after all of them.
- [U] For every MEM-D memory, no output and no slot holds a score, an evidence snippet, a question, a hash, `stated`, `holds`, `probation`, `stale`, `dream` or a tombstone's text.
- [I] The tool result of `memory_open` is the same text. The slot's entry line of G1 has RS5's form, with no kind and no fixed line. Benched ids answer `No such memory.`
- Runs: [U] + [I].

**T-D3-55 Golden: the more specific one**
- Verifies: WK3, WK4, D3-A11.
- Setup: MEM-D and PA's `pc000008`, by dream, with `conflicts` to `vp000002`.

  | Row | Opened | Heading |
  |---|---|---|
  | a | `pc000008` from PA | `May conflict with (for this project, the project memory is the more specific one):`, then `vp000002`'s line |
  | b | `vp000002` from PA | the same heading, then `pc000008`'s line |
  | c | `vp000002` from PB, and from a chat with no project | no conflicts section |
  | d | a PA memory in conflict with another of PA; two user memories | `May conflict with:` |
  | e | `pc000008` in conflict with `vp000002` and with `pc000001` | the long heading, once, over both lines |
  | f | `pc000009`, by the user, in conflict with `vp000001`: both files `v = 1` | V2.4's heading |
  | g | the conflict comes from a benched file | no section |
  | h | (f), after a dream added evidence to `pc000009`, now `v = 2` | the long heading, from both sides |

- Expect: one direction of the link is enough, since a user memory can't link to a project's. The bytes are goldens. Nothing else in the output differs from V2.4's.
- Runs: [U].

**T-D3-56 The same bytes for the memory you had**
- Verifies: WK4, D3-A11, D3-A14.
- Steps: all of M3's golden cases (T-M3-21, 48 to 53) and M2's rendering cases with the new code; the requests of three tasks on M3's MEM, recorded with V2.4 and replayed.
- Expect: byte-identical, and no golden file of V2.4 is edited in PR3 [S]. The slot, the tool declarations and `system.md` have the same bytes, so the provider's cache still fits.
- Runs: [U] + [I] + [S].

**T-D3-57 The new texts count toward the size**
- Verifies: WK5, WK3, M2 SZ5, M2 CK10.
- Rows, sizes from ORC:
  - a `behavior` whose open output is 6,000 bytes with the fixed line's 86 bytes, then 6,001;
  - `vp000002`, whose output in PA's view is 6,000 bytes with the longer heading (64 bytes more than V2.4's), then 6,001; promoted conflicts as the cause;
  - a memory V2.4 accepted: two `v = 1` files in conflict across the scopes, the project's output at 5,990 bytes. This svapna starts on it.
- Expect: at 6,000 accepted; at 6,001 `openOutputTooLarge` names the memory, the promotion that caused it waits, and the rest of the night commits. The V2.4 memory opens as `ok`, never `startCheckFailed`. When evidence would make one of the two `v = 2` and the output pass 6,000, that operation waits and the file keeps its bytes.
- Runs: [U] + [I].

---

## Interfaces, size and must nots

**T-D3-58 One door**
- Verifies: I, WR1, must not 1, must not 2, D3-A9.
- [S] In `svapna-dream`, memory is changed only through `write_run`, called from `Run::commit`; `commit_night` is the only public call that reaches it. `svapna-memory` calls nothing of `svapna-dream`. `CheckHook::check` has one more input, and M1's and M2's cases compile with it absent. No SQL, folder or second state file is added.
- [U] SEAM-FS and M1's log over NIGHT-D: every byte of memory moved inside one `write_run`.
- [R] The review reads each place where a model's answer enters `Decisions`, and finds text and a verdict only.
- Runs: [S] + [U] + [R].

**T-D3-59 Diagnostics hold no text**
- Verifies: I, D1 I.
- Setup: every title, summary, hint, body, snippet, question and tombstone text of a night holds a marker, and the environment a redaction value.
- Steps: NIGHT-D; each row of T-D3-40; a `staleBase`; PL8; WR9; WR11.
- Expect: one line for each night with the counts per operation and the number of rounds, and the names of refusals. No marker, no value, no path in the user's repo in any line, commit message or ledger line. The counts add up to the operations handed in.
- Runs: [U].

**T-D3-60 Size**
- Verifies: D3-A12, WR2, WR5.
- Setup: PA with 500 memories in `nodes/`, 100 of them under the user's own headings, and 200 in the user scope; 200 decisions: 80 `addEvidence`, 60 promotions, 20 deletes, 20 `demote`, 20 new bench files.
- Expect: `build` alone, warm, best of three, under 2 seconds. The value is printed. The result obeys WR5: 50 memories and all the evidence.
- Runs: [U] **heavy**, no git.

**T-D3-61 For the architect and the reviewer**
- Verifies: D3-P1, D3-G7, WK1, WK2, WK3.
- [R] The architect approved the two texts of WK2 and WK3 on 23 Dec 2026, as written. The goldens of T-D3-54 and 55 hold exactly these words. After the first release that can write memory, neither text may get longer (M2 CK10).
- [R] The note's lines that D3 asks for (PL8, OPS1, OPS3, OPS4, WR7, WR11) are in D10a's list.
- Runs: [R].

---

## Coverage map (spec rule to cases)

| Rule | Cases |
| --- | --- |
| FM1 | 02, 03, 06, 07 |
| FM2 | 01, 02, 67 |
| FM3 | 01, 02, 04, 05, 26, 67 |
| FM4 | 01, 02, 03 |
| FM5 | 01, 02, 16 |
| FM6 | 01, 02, 05, 14, 28, 50, 64 |
| CK1 | 08 |
| CK2 | 09, 10 |
| CK3 | 09, 67 |
| CK4 | 09 |
| CK5 | 11, 12, 15, 53 |
| CK6 | 12, 13 |
| CK7 | 12, 14, 15, 53, 62, 64 |
| CK8 | 12, 29, 35, 63, 79 |
| CK9 | 12, 15, 66, 82 |
| CK10 | none: a rule for later releases |
| PL1 | 16, 32 |
| PL2 | 16, 20, 24, 68, 82, 88 |
| PL3 | 19, 24, 27, 29, 30 |
| PL4 | 17, 18, 33, 51 |
| PL5 | 17, 18, 19, 20, 51 |
| PL6 | 21, 51, 77 |
| PL7 | 22, 33, 77 |
| PL8 | 23, 69 |
| OPS1 | 15, 25, 28, 30, 49, 51, 64, 70, 75 |
| OPS2 | 24, 26, 51 |
| OPS3 | 24, 27, 28, 29, 51, 78 |
| OPS4 | 31, 68, 69, 85 |
| OPS5 | 22, 30, 36, 49, 51, 52, 70, 85 |
| OPS6 | 24, 29, 65 |
| OPS7 | 25, 31, 64, 65, 66, 75 |
| WR1 | 24, 48, 58 |
| WR2 | 24, 32, 60, 83, 88 |
| WR3 | 29, 35, 63, 79 |
| WR4 | 24, 27, 32, 33, 76, 77 |
| WR5 | 34, 51, 60, 64 |
| WR6 | 36, 38, 39, 50, 52, 71, 72, 73 |
| WR7 | 40, 41, 52, 68, 75 |
| WR8 | 42 |
| WR9 | 43, 84 |
| WR10 | 24, 37, 44, 48, 73, 76 |
| WR11 | 45, 65 |
| WR12 | 23, 34, 35, 39, 40, 41, 46, 68, 69, 71, 74, 76, 79, 80, 81, 84, 86, 87 |
| WR13 | 37, 47, 52, 73 |
| UE1 | 03, 09, 15, 19, 25, 30, 36, 37, 49, 51, 67, 70 |
| UE2 | 14, 37, 50 |
| UE3 | 50 |
| WK1 | 54, 61 |
| WK2 | 54, 61 |
| WK3 | 55, 57, 61 |
| WK4 | 54, 55, 56 |
| WK5 | 57 |
| I | 12, 24, 58, 59 |
| must not 1 | 58 |
| must not 2 | 16, 32, 58 |
| must not 3 | 36, 37, 52 |
| D3-P1 | 61 |
| D3-G1 | 02, 03, 06 |
| D3-G2 | 17 |
| D3-G3 | 22 |
| D3-G4 | 11, 15, 53 |
| D3-G5 | 15, 25, 49, 62 |
| D3-G6 | 40 |
| D3-G7 | 29, 61 |
| D3-R1 | 03, 10 |
| D3-R2 | 30 |
| D3-R3 | 31, 36, 39, 45 |
| D3-R4 | 46, 80 |
| D3-R5 | 04 |
| D3-A1 | 01, 02, 05, 06, 28, 64 |
| D3-A2 | 07 |
| D3-A3 | 08, 09, 11, 13, 62, 63, 66 |
| D3-A4 | 11, 15, 25, 26, 32, 51, 52, 53, 62 |
| D3-A5 | 16, 17, 18, 19, 20, 21, 22, 23 |
| D3-A6 | 27, 29, 51 |
| D3-A7 | 36, 38, 39, 52 |
| D3-A8 | 40, 41 |
| D3-A9 | 24, 37, 44, 48, 52, 58 |
| D3-A10 | 31, 45, 64 |
| D3-A11 | 54, 55, 56 |
| D3-A12 | 60 |
| D3-A13 | 30 |
| D3-A14 | 10, 56 |
| D3-A15 | 47 |

"Not in D3" has no case: what is promoted and when is D5's, scores are D7's, undo and reject are D10a's.

## Answered

The planner, 22 Dec 2026. All are rules in the spec now.

- **Q1** Accepted: `v = 2` is required by anything new and allowed with evidence; later writers keep it (FM1, FM6): 01, 02, 03.
- **Q2** Accepted, with the names `statedNeedsUser` and `holdsNotAllowed` (CK1 to CK3): 08, 09.
- **Q3** Accepted: CK5 is wider, and CK7 `dreamTouchedKept` is new: 11, 15, 53, 62.
- **Q4** Accepted as CK8: 24, 29, 35, 63.
- **Q5** Accepted: one direction is enough, and the heading stands over the whole list (WK3): 55.
- **Q6** Accepted: at least one of the two files is `v = 2` (WK3, WK5): 55, 57.
- **Q7** Accepted: "More" takes 20, and the first index is used again when it has room (PL4, PL5): 17.
- **Q8** Accepted: the exact titles (PL5): 17, 20.
- **Q9** Accepted: level by level (PL3): 19.
- **Q10** Accepted: which entry is swapped, and when none is (PL7): 22.
- **Q11** Accepted: a full scope makes the promotion wait (PL8): 23.
- **Q12** Accepted: what the root no longer reaches, and every parent with room (OPS3): 27.
- **Q13** Accepted: the last item CK2 needs stays, a new reply replaces the old one (OPS2): 26.
- **Q14** Accepted as OPS6: 29.
- **Q15** Accepted: the full order (WR4): 24, 33.
- **Q16** Accepted: what counts toward the 50 (WR5): 34.
- **Q17** Accepted: 5 more after the first; a pin is a difference (WR6, WR7): 38, 39, 40.
- **Q18** Accepted: the user's new commits are read before each build (WR6): 36, 38.
- **Q19** Accepted: three exceptions (WR12): 39, 46.
- **Q20** Accepted: any operation whose result is there (WR13): 47.
- **Q21** Accepted: `updated`, and ten index ids for each scope (WR2): 24, 32.
- **Q22** Changed: `faded`, `stale` and the new `dropped` (FM6, OPS7): 25, 64.
- **Q23** Changed: a file that fails OPS4 is deleted with `dropped`; none stays with the state `none` (OPS4, WR11): 31, 45, 64.
- **Q24** Accepted: the line without a body, and the hash for the preferences box (WK2, FM3): 04, 54.
- **Q25** Accepted: CK5 has no exception for `protected` files (CK5): 11.
- **Q26** Accepted: the bench file of a promotion refused on three nights is deleted with `dropped` (WR7, OPS7): 41.
- **Q27** Accepted, 23 Dec 2026: after a fresh start `unbench` brings back what was live once, also when the user edited it, and `delete` clears the rest with `dropped` (OPS7, WR11, D1 SF5): 65.
