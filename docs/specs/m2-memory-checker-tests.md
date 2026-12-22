# M2 the memory checker and the code-reference resolver: test cases (written from the spec, before any code)

Test agent, 19 Dec. Source: `docs/specs/m2-memory-checker.md` at a36b5fa on branch `claude/project-thread-axxeo8-m2spec-pr`, with its "Settled by the reviewer", "Contradictions and gaps" and "For Paril" (M2-P1). Use case: `docs/deep-dives/memory.md` (the decided design, R and A items) and `docs/plans/v2.4-packages.md` (M2's scope and tests lines, P-S and P-K items), at the same commit. Contracts it builds on: the M1 spec and its tests doc (`m1-memory-repo.md`, `m1-memory-repo-tests.md`, 88f939e) and the M3 spec (`m3-memory-wake.md`, branch `claude/project-thread-axxeo8-m3spec`) for the rendered bytes (RS5, MO3, MO4, DS2). Cited rules read: P1.2 S31, P1.3 V12, P1.4 R4 and H19 to H21, P2.1 R5, P2.3 E3 and O4. Git's real behaviour on Windows comes from the M0-K report (`E:\svapna-scratch\v24-k\REPORT.md`, git 2.45.2.windows.1: K2.4, K2.6, T4, T5). The house format is `docs/specs/a2-judge-tests.md` and `docs/specs/a3-auto-flow-tests.md`.

**Update, 19 Dec.** Fable ruled on this document's first 19 questions (`E:\svapna-scratch\v2-plans\fable-m2m3-testq.md`), and three later ones are settled too. The spec has them as TQ1 to TQ22. The cases below follow them, and the rulings are at the end. No question is open. "TQn" always means these; a plain "Qn" is the deep dive's.

No Rust or TypeScript code was read. Fixture and harness names come from the M1 tests doc. Nothing was built or run. The byte counts below were worked out from M3's line forms.

**M2-P1 is decided** (Paril, 19 Dec): (a). A new reference svapna couldn't check is refused, the problem says why, and removing the reference lets the save through. Cases 62, 65 and 90 test it, and nothing is pending. The numbers the spec calls "proposed" are tested as written.

## Conventions used by every case

The conventions of `m1-memory-repo-tests.md` hold here: the run tags, the $0 rule, the paused clock FC (`T0` = `2026-12-18T10:00:00Z`), the lab folder TR on the Dev Drive, and the helpers HG, SG, SEAM-GATE, SEAM-GUARDLOG, SEAM-TIMEOUTS, SEAM-FS, SNAP, OC and MK. Only what differs or is new is written here.

### Where a case runs

| Tag | Meaning |
| --- | --- |
| **[U]** | Unit or library test against the public API of `svapna-memory` (or `svapna-policy` where named), over an in-memory tree, the fake runner, or real git where marked |
| **[P]** | Property test with a fixed, printed seed and a fixed case count in CI (1,000 unless the case says otherwise) |
| **[S]** | Static check: a `ci.ps1` step, or a test that reads repo files, `Cargo.toml` or golden files |
| **[I]** | Integration with real processes: real git or the spy git on fixture checkouts, or M1's `MemoryRepo` with M2's hook. **heavy** cases run in the on-demand set before the PR |
| **[R]** | Review item in the M2 PR |

**Needs git** = Git for Windows 2.45.2 or later. A case's last line, **Runs:**, gives its tags. **PR1** or **PR2** after a section title says which M2 PR the cases ship with.

- TR is `<CARGO_TARGET_TMPDIR>\svapna-lab\m2\<test name>-<n>`. No case touches the real svapna home, the real `%USERPROFILE%` or the user's git config.
- The resolver's time limits are tested in real time with FR, with room for a slow machine (T-M2-82, 98). Only T-M2-11 and T-M2-99 measure speed, with the spec's generous bounds, best of three (the 9 Dec rule). Targets are reported, never asserted.

### The API the cases assume

Names are placeholders; automation maps them to the real ones without changing a case.

- Checker: `MemoryChecker::new() -> MemoryChecker`, an M1 `CheckHook`: `check(candidate: &dyn TreeView, base: Option<&dyn TreeView>, values: &RedactionValues, refs: Option<&RefResults>) -> Vec<Problem>`. A test-only `check_whole(..)` runs every rule over the whole candidate with the same inputs. `MemoryChecker::header(blob_id) -> Option<Header>` (CK8).
- `Problem { code, path, id?, title?, field?, detail }`. A code's own values (`limit`, `actual`, `index`, `ids`, `codePoint`, `offset`, `count` and so on) are read as the spec names them. `index` counts from 0. A problem has a `title` only when `values` isn't empty (Errors), so each case that expects one passes `[RV1]`.
- Text: `check_text(text, TextKind::{Line, Body}) -> Result<(), BadCharacter { codePoint, offset }>`, `escape_line(text) -> String`, `estimate_tokens(bytes) -> usize`.
- Rendering: `MemoryView::build(tree, project?)`, `render_entry(node)`, `render_entries(view, ids)`, `render_open(view, node)`.
- Code refs: `new_refs(changes, base, values) -> Vec<(ProjectId, CodeRef)>`; `Resolver::new(runner)` with `check_at_commit(project, checkout, refs, deadline, cancel) -> RefResults`, `head(checkout) -> Result<Head { branch?, commit }, ..>`, `check_project(project, checkout, commit, refs, cancel) -> Vec<RefState>`, `check_node(project, checkout, commit, node, cancel)`; `Checkout::{At(folder), None, Mismatched}`; `RefState { atCommit, atTip, tip?, symbol }`.
- Policy: `svapna_policy::is_secret_path(path: &str) -> bool`.

### Fakes and helpers new here

- **TV, the spy tree.** An in-memory `TreeView` built from a map of path to bytes, parsed with M1's real parser. It logs every content read by path, can fail the read of a named path, and can mark a path as "failed to parse": it is then listed with no record (CK4).
- **FR, the fake runner.** It stands in for M1's runner, at the resolver's own seam: each read's `.git`, arguments, stdin and time limit. It logs each call and fails the case if one isn't exactly a form of GR4. It answers from a small repo in memory or from a script, can hang until released or until its limit, and can call back into the test while a call is open. The resolver reads the real clock, so its time cases run in real time and allow for a slow machine. **RG** is the same log around the real runner. Neither sees `grep`'s two `--no-` arguments, which the runner adds after them (T-M1-24 holds the whole command line).
- **RR(...)**, a hand-built `RefResults`.
- **ORC, the test's own renderer.** Written by the test from M3 RS5, MO3, MO4 and DS2, sharing no code with `render.rs`. Byte counts in SZ cases are worked out with ORC, never with the code under test.
- **PV, the plain walk.** A naive whole-tree link walk written by the test, used as the oracle in property cases.

### Fixtures

- **Projects:** M1's `PA` and `PB`, and `PC = c7d8e9f0-1a2b-4c3d-8e4f-5a6b7c8d9e0f`.
- **Ids:** `k3m9q2xa` (N1), `p8d2r7wc` (N2), `t5v6w7y8` (N3), `b4c5d6e7` (N4), `f8g9h0j1` (N5), `m2n3p4q5` (N6), `00000000`, `zzzzzzzz`.
- **S-MIN,** the smallest valid scope: a `root.md` from `new_root` with one `open` link, and that node, with one-letter text fields and an empty body.
- **VT, the valid tree that uses every feature:** the user scope with a root, three nodes (one an `index` with children, one with `conflicts` to another user node) and a tombstone; PA with a root that links a PA node and a user node, a cycle of two nodes, a node at 10 code refs with and without symbol and branch, a PA node with `conflicts` to a user node, a dream node with evidence, a bench file that links to an id that has gone, and a tombstone; PB with a title that also exists in PA and in the user scope; PC with a root only. Its text uses every allowed special case of T-M2-41 and T-M2-43.
- **NODE-TEXT markers.** Each fixture text field holds a unique `NODE-TEXT-<n>` string, and each code ref a unique `REF-TEXT-<n>` in its path or symbol, so a leak into a problem or a log line is found by search. Cases at exact sizes use plain filler instead.
- **Redaction values,** synthetic and made by the test at run time: `RV1` (24 ASCII letters and digits, named `GITHUB_TOKEN`), `RV2` = `ab"cd\ef-` plus 12 letters (named `DB_PASSWORD`), `RV3` = two lines joined by CRLF (named `svapna key`), `RV4`, 12 non-ASCII characters (named `API_KEY`), `RV5`, 64 lowercase hex characters (named `DEPLOY_TOKEN`), `RV6`, a lowercase UUID that is no fixture project's id (named `TENANT_TOKEN`), `RV7`, 40 lowercase hex characters (named `CI_TOKEN`). Private-key markers are also joined at run time, so no source file holds one whole.
- **CO, the fixture checkouts** (M1's tests call this kind of repo CK; here CK is a rule group). HG builds them with `fast-import`, so names a Windows folder can't hold are still in the tree.
  - **CO-MAIN** (SHA-1): commit `c1` on `main` with `src/a.ts` (holding `runSnapshots`), the folder `src`, `Readme.md`, `app/[id]/route.ts`, `app/i/route.ts`, `(group)/page.ts`, a file named `*`, `-x.ts`, a symbolic-link entry `link.ts` to `src/a.ts`, a submodule entry `sub`, and a UTF-16 file `u16.txt` holding `runSnapshots`. Later commits change, move and delete files as a case says. Branches: `merged` (merge commit), `squashed` (squash merge), `open`; `refs/remotes/origin/main` and `origin/HEAD` written by HG.
  - **CO-256**, the same in a SHA-256 repo. **CO-TAG**, with an annotated tag of `c1`. **CO-PART** (`--filter=blob:none`) and **CO-TREE0** (`--filter=tree:0`), cloned from a local folder with no checkout. **CO-SHAL**, depth 1. **CO-WT**, a linked worktree, where `.git` is a file. **CO-EMPTY**, no commits yet. **CO-DET**, a detached HEAD. **CO-REB**, where `c1` was rebased away and `gc --prune=now` ran. **CO-NOGIT**, a plain folder.
  - **CO-PLANT**, M1's `PLANTS4`, each plant in its own small checkout. The three plants whose remote is an `ssh:` address name this computer, so no case holds a repo that points off it.

### Shared assertions

- **PU** (CK2, NV2, NV7), every checker case: no process starts, no socket opens, SEAM-FS sees no file opened by the checker, and the injected clock is never read. Running the same check twice gives equal lists.
- **NT** (Errors, D, NV5), every case: no `Problem` field, `Debug` text, `RefState`, error or diagnostics line holds a redaction value. `detail` and diagnostics hold no `NODE-TEXT` and no `REF-TEXT`. Diagnostics also hold no redaction value's name.
- **GK**, M1's assertion for every Checkout-mode call, and **GV**: each resolver call's arguments after the mode's own are exactly one of GR4's forms V1 to V7, `global_config` is `Off`, `--git-dir` is `<folder>\.git`, no argument holds `--follow-symlinks`, and `--no-recurse-submodules` and `--no-textconv` are on every `grep` (T-M1-24). GK is T-M1-24's too: every real call here goes through that one runner.
- **RO** (GR1, NV7), every resolver case on a real checkout: SNAP of the whole checkout, `.git` included, is unchanged, no marker exists, and the resolver itself looks only at `<folder>\.git` and the names in `<folder>\.git\objects\pack` ([S]: those are its only file calls).
- **NL** (GR10), every case with M1's repo: no Checkout-mode call starts between a repo-lock acquire and its release, shared or exclusive. [S] The resolver names no lock and no repo, and M1's operations name no resolver; T-M2-67 shows it running.

---

## Fixtures and controls

**T-M2-01 The fixtures are valid, synthetic and able to fail**
- Verifies: M2-A1 ("One valid tree that uses every feature"), the $0 rule.
- Steps: `check(VT, none, [], none)`; `check(VT, VT, [RV1..RV7], RR(all Present))`; S-MIN alone; M1's empty first commit. Then, for every table row in this document, the same tree without the row's one change.
- Expect: no problem anywhere, so each row's problem comes from its one change. The test process opens no socket, and no fixture names a real home, key or host.
- Runs: [U].

---

## The checker (CK), PR1

**T-M2-02 The order of the list**
- Verifies: CK2, M2-A1 (five rules, five problems).
- Setup: one tree with `user/nodes/N1` holding a self-link (LK3), an 81-character title (SZ1), a tab in its summary (TX1) and `immune = true` (SC5); and `projects/PA/nodes/N2` with a commit of 39 characters in a code ref (CR3).
- Expect: exactly five problems, in this order: `badRefCommit` on the PA path, then on the user path `selfLink`, `tooLong`, `badCharacter`, `reservedField`. Paths sort by bytes; rules follow the document's order (LK, SZ, TX, SC, SE, CR).
- Rows for the order within one file and one rule (TQ7), each expecting exactly the list shown:
  - `openWhen`, `summary` and `title` all too long: `tooLong` for `title`, `summary`, `openWhen`, the header's key order.
  - a PA node with three evidence items, the first and third naming PB: `foreignEvidence` with `index` 0, then 2.
  - RV1 in the title and in the summary: two `secret`, title first. RV1 twice in one summary: one. RV1 and RV4 in one summary: two, one for each name. RV1 in the snippets of evidence items 0 and 2, twice in item 2: two, with `index` 0 and 2.
- [P] For random broken trees, building TV's map in a different insertion order gives the same list.
- Runs: [U] + [P].

**T-M2-03 100 problems, and one more**
- Verifies: CK2, M2-A1 (101 problems).
- Rows: trees with 99, 100, 101 and 350 nodes that each hold `immune = true`.
- Expect: 99 and 100 problems with no `moreProblems`; 100 plus `moreProblems { count: 1 }`; 100 plus `moreProblems { count: 250 }`. `moreProblems` is always last and has an empty path, and the 100 kept are the first in CK2's order.
- Runs: [U].

**T-M2-04 A problem over several files carries the first path**
- Verifies: CK2 (several files), LK1, LK6.
- Rows: one id in `projects/PA/nodes/`, `projects/PB/bench/` and `user/tombstones/`; one title on three user nodes.
- Expect: one `duplicateId` with all three paths and `path` = the PA one; one `duplicateTitle` with all three ids and `path` = the smallest path in byte order.
- Runs: [U].

**T-M2-05 Every problem blocks, and no warning comes from the hook**
- Verifies: CK1, NV1, R3, ST1.
- Steps: through M1's `write` with the real hook, one refused write per problem code that a write can reach. Then a write to a tree where a stored code ref is stale at its tip and its commit has gone.
- Expect: each refused write gives `checkFailed { problems }`, OC is unchanged and no process that stores anything starts. The last write succeeds with no problem.
- `unreadable` is T-M2-12's.
- Runs: [I] needs git.

**T-M2-06 What M1 already refused isn't reported again**
- Verifies: CK3.
- Steps: a `Put` with CRLF, an unknown header key and a title of 81 characters.
- Expect: M1's `notCanonical` alone; the hook isn't called.
- Runs: [I] needs git.

**T-M2-07 Files that didn't parse, at an acknowledge**
- Verifies: CK4, LK5, LK9, SZ5, SZ6, M2-A2 (last bullet), M1 Z26.
- Setup: TV marks `projects/PA/nodes/N1.md` as failed to parse. N2 links to N1. In the same scope N3 is an orphan, N4's open output is 6,001 bytes and the PA root's entries are 3,601 bytes. N5 has a tab in its title.
- Rows: (a) as above; (b) the same with PA's `root.md` as the failed file, present in the base; (c) a failed user node that PA's root links to, with a PA orphan; (d) a failed tombstone present in the base, checked with the base and with none; (e) a failed file whose id also exists in `bench/`.
- Expect: (a) `badCharacter` for N5 only: no `linkTargetMissing` for N1, and no `orphan`, `openOutputTooLarge` or `rootTooLarge` in PA. (b) no `rootMissing` and no `rootRemoved`. (c) PA's `orphan` is reported, since PA's own files parsed, and nothing for the link to the failed node. (d) with the base, `tombstoneChanged` alone, since LK9 compares bytes; with none, nothing. (e) `duplicateId`. No panic in any row.
- The hook learns the failed names from the candidate `TreeView`, which lists each path with no record (TQ3).
- Runs: [U].

**T-M2-08 The callers, told apart by their inputs**
- Verifies: CK5, CK6, SE2, SE6, A11.
- Setup: compared with a given base, the candidate has a bench file deleted with no tombstone, an empty project whose root was removed, a tombstone with another date, and a changed node with two new refs: one to `.env`, and one to `src/a.ts` at a commit that has gone. An unchanged node holds RV1 and a ref whose commit has gone. Without a base, nothing but RV1 is wrong.
- Rows: (a) a write: base, `[RV1]`, refs; (b) an acknowledge with `last`: the same; (c) an acknowledge with no `last`: no base, `[RV1]`, no refs; (d) the start check and K7's probe: no base, no values, no refs.
- Expect: (a) and (b) give equal lists: `idVanished`, `rootRemoved`, `tombstoneChanged`, `secretRefPath` and `codeRefNotFound { result: CommitMissing }`, and nothing for the unchanged node. (c) only `secret`, on the unchanged node. (d) no problem. With a private-key marker added to a node, (d) gives `secret` (SE6).
- Runs: [U].

**T-M2-09 Only what a change can affect, rule by rule**
- Verifies: CK7, A16.
- Setup: a base with the user scope, PA, PB and PC; TV's read log.
- Rows: (a) a PA node's title changes. (b) A user node's title grows by one character, and that pushes to one over its cap, in turn: a PA node's open output through an `open` link; the same through a `conflicts` link; PA's root entries; another user node's output. (c) A PA node gains a `conflicts` link to a user node already at 6,000 bytes in PA's view. (d) A user node that PA and PB link to is deleted with its tombstone. (e) A new PA node takes an id used in PB's `bench/`.
- Expect: (a) no problem, and no content of PB or PC is read. (b) one problem each, on the parent, the root or the other user node. (c) `openOutputTooLarge` on the user node with `project: PA`. (d) `linkToTombstone` for each linking file in PA and PB. (e) `duplicateId`, with no content read in PB.
- Runs: [U].

**T-M2-10 The shortcut equals a whole-tree check**
- Verifies: CK7 ("can't newly fail"), DF7, M2-9, M2-A1 (200 change sets).
- [P] 200 random change sets, fixed and printed seed, over a base with a user scope and three projects that passes every rule and sits near its caps (nodes at 5,900 to 6,000 bytes, roots within 40 bytes of their caps, shared user nodes). Moves drawn: edit any field, add and drop links across scopes, delete with and without tombstones, restore, move to and from `bench/`, rename to a used title, add and drop code refs, put RV1 in a changed file, change several scopes at once. In some runs an unchanged file holds RV1.
- Expect: `check` equals `check_whole` with the same base, values and refs, element by element. At least 60 of the 200 have a problem and at least 60 have none, and every LK, SZ, SC and CR code that such a set can cause appears at least once, or the generator fails the case.
- Runs: [P].

**T-M2-11 Cost, and what the cache may hold**
- Verifies: CK8, I2, AG-M2-3, M2-A9 (CK8's bound).
- [U] A start check over a 500-node project reads each file. A write that changes one node then reads only changed files (TV's log).
- [U] Right after that, a node whose own file didn't change but whose child's title did is measured with the new title (6,001 bytes is refused). A refused candidate doesn't change later answers: the next check of the old tree passes. After 20 writes, entries for blobs in neither the last accepted tree nor the candidate are gone, and entries for the rest are kept.
- [U] The header lookup, `header(blob_id)`, with TV's read log watched around each call:
  - a hit: after a start check, each node's blob gives the header M1's parser gives for those bytes, also once the test has dropped TV;
  - a miss: none, before any check; for an id that is in no tree; for a node's blob that no check has seen, though TV could serve it; for a file that failed to parse; and for a blob whose entry was dropped in the 20 writes above;
  - no fill after a miss: the same call again gives none, and the next check with that blob in its candidate still reads its content, once. After that check the call is a hit.
  - Expect also: no call reads anything (the log doesn't grow), and a hit or a miss changes no later check's answer.
- [I] The same hit and two misses (an id in no tree, and a blob HG wrote to `memory.git` that no check has seen) with the checker as the hook of M1's repo: no git process starts, no request goes to M1's reader, and SEAM-FS sees nothing under `memory.git` opened.
- [I] The second check on a 500-node project takes at most 2 seconds, best of three. The 50 ms target is reported.
- Runs: [U] + [I] needs git.

**T-M2-12 A read failure ends the check**
- Verifies: CK9, S-5, Errors (`unreadable` carries a path).
- Steps: TV fails the read of an unchanged PA node while two other problems exist. Then, through M1, the same with a trusted blob deleted from the repo.
- Expect: the list is exactly `[unreadable { path }]`. Through M1 the write is refused and the state is what M1 E2 says (`unavailable { corruptObject }`).
- Runs: [U] + [I] needs git.

**T-M2-13 Later builds accept what earlier ones accepted**
- Verifies: CK10, DF6, M2-5, NV6.
- [S] A folder of accepted trees in the memory crate's tests starts with VT and one tree at every cap. From the first release that can write a node, files there are only added: a CI step compares with the merge base and fails on a change or a removal. The step is added with that release.
- [U] Every tree there passes the start check, and each node's `render_entry` and `render_open` length is at most its recorded length.
- [U] The root caps in the code are the byte figures 1,800 and 3,600, not worked out from `estimate_tokens`.
- [R] A PR that updates the Unicode tables behind LK6 says the update only adds characters. TX1's CJK ranges are literals.
- Runs: [S] + [U] + [R].

---

## Links, ids and structure (LK), PR1

**T-M2-14 Ids are unique across the repo**
- Verifies: LK1, M1 F3, A14.
- Rows, each a pair of places for `k3m9q2xa`: two projects' `nodes/`; user `nodes/` and PA `nodes/`; `nodes/` and `bench/` of one scope; `nodes/` and `tombstones/` of one scope (a restore that forgot to remove the tombstone); `bench/` of PA and `tombstones/` of PB; two `tombstones/`.
- Expect: one `duplicateId { id, paths }` each, with both paths. Four `root.md` files in one tree give none.
- Runs: [U].

**T-M2-15 Where a link may point**
- Verifies: LK2, Q6, A14, M2-A2 (second bullet).
- Accepted: user to user; PA to PA; PA to user; PA's root to PA and to user.
- Rows, each from a node (with `open` and with `conflicts`) and from a `root.md` (with `open`): an id nowhere; an id in this scope's `bench/`; in another scope's `bench/`; in `tombstones/`; PA to a PB node; user to a PA node; `to = "root"` from a node.
- Expect: `linkTargetMissing`; `linkToBench` twice; `linkToTombstone`; `linkToOtherProject`; `userLinksToProject`; `linkToRoot`. Each carries the source's path and the target id, and one link gives one LK2 problem.
- Row: the target id is in PB's `bench/` and `tombstones/` at once, linked from the user scope: `linkToBench` (the first that fits), beside LK1's `duplicateId`.
- Runs: [U].

**T-M2-16 Self links and repeated links**
- Verifies: LK3, LK2, A14, AG-M2-15 (a).
- Rows, in a node, a bench file and a `root.md` (whose self link is `to = "root"`): a link to itself; two `open` links to N2; two `conflicts` links to N2; one `open` and one `conflicts` to N2; three equal links.
- Expect: `selfLink`; `duplicateLink`; `duplicateLink`; none; `duplicateLink`. In a `root.md`, the first row is one problem, `linkToRoot` (LK2), and no `selfLink` (TQ4); each `conflicts` row also gives `rootLinkKind`.
- Runs: [U].

**T-M2-17 A root has only `open` links**
- Verifies: LK4, M1 F10.
- Rows: a user root and a project root, each with one `conflicts` link to a valid node that is also reachable by `open`.
- Expect: `rootLinkKind` on that root, and nothing else.
- Runs: [U].

**T-M2-18 No orphans**
- Verifies: LK5, R15, M2-A2 (first bullet).
- Accepted: a chain of 50; a cycle of two reachable from the root; a node with two parents; a bench file and a tombstone nothing links to.
- Rows: a node no one links to; a node reached only by `conflicts`; a cycle of two that the root doesn't reach; a user node only PA's root links to; a user node only a PA node links to; a PA node whose only parent was deleted in the same set.
- Expect: `orphan { id }` for each unreachable node (two for the cycle), with no other problem. The walk ends on every cycle (hang guard).
- [P] For random link graphs, the reported set equals PV's.
- Runs: [U] + [P].

**T-M2-19 A scope with nodes and no root**
- Verifies: LK5 (`rootMissing`).
- Rows, with no base: PA with three nodes and no `root.md`; PA with only a bench file and a tombstone; PA with a root and no nodes.
- Expect: one `rootMissing { scope: PA }`, whose path is where PA's `root.md` should be, and no `orphan`; none; none.
- Runs: [U].

**T-M2-20 Titles are unique per scope**
- Verifies: LK6.
- Duplicate rows: `Use pnpm` and `use PNPM`; `Use pnpm` with U+3000 in front and U+00A0 after; `ÉCOLE` and `école`; three nodes with one title (one problem, three ids).
- Passing rows: the same title in PA and the user scope; in PA and PB; on a node and a bench file; on a node and a tombstone; a node titled `Project memory` like its root; `Use pnpm` and `Use  pnpm` (two spaces inside); `é` as one character and as `e` plus U+0301.
- Expect: `duplicateTitle { ids }` once per group in the first list; nothing in the second.
- Runs: [U].

**T-M2-21 A root is never removed**
- Verifies: LK7, A14.
- Rows, with a base: PA's root removed with all its nodes deleted properly; PA's root removed with nodes left; PA's root kept with no nodes.
- Expect: `rootRemoved`; `rootRemoved` and `rootMissing`; none. Both carry the path PA's `root.md` had. With no base, the first row gives none.
- Runs: [U].

**T-M2-22 No id vanishes**
- Verifies: LK8, M2-A2 (fourth bullet), AG-M2-7.
- Rows: a node deleted with no tombstone; a bench file deleted with none; a tombstone removed and its node not restored; a whole project folder removed.
- Expect: `idVanished { id }`, with the path the file had, and nothing else for that id in the first three. For the folder, one `idVanished` per id plus `rootRemoved`.
- Runs: [U].

**T-M2-23 No id changes scope**
- Verifies: LK8 (`idMoved`), AG-M2-7.
- Rows: a user node moved to `projects/PA/nodes/`; a PA node to PB's; a PA node to the user scope's `bench/`; a tombstone moved from the user scope to PA; a node deleted with its tombstone written in another scope.
- Expect: `idMoved { id }` in each, and nothing else for that id: LK9 doesn't run for it, so there is no `tombstoneMismatch` or `tombstoneChanged` in the last two (TQ5).
- Runs: [U].

**T-M2-24 A delete's tombstone matches its node**
- Verifies: LK9 (first bullet), M1 Z32, DF5, M2-A2 (fourth bullet).
- Setup: a base node whose summary holds `"`, `\` and multi-byte text, with two evidence items, and a second node.
- Accepted: the tombstone `Tombstone::for_node(node, T0)`; the same with `deleted` a year earlier (its own date is used); a bench file deleted the same way.
- Rows, each with one field off: `title`; `digest` by one character; another node's digest; a digest over the header's escaped summary instead of the decoded one; evidence hashes in another order; one hash missing; a digest of an edited version of the node instead of the base's.
- Expect: the accepted rows pass; each other row is `tombstoneMismatch { id }` alone.
- Runs: [U].

**T-M2-25 Old tombstones don't change**
- Verifies: LK9 (second and third bullets), M1 T2, M2-A2 (third and fourth bullets).
- Rows: a base tombstone with another `deleted`; the same beside a correct delete of another node; removed while its id goes to `nodes/` of the same scope; removed while its id goes to `bench/`; untouched.
- Expect: `tombstoneChanged { id }`; the same; none (a restore); `tombstoneChanged { id }`; none.
- Runs: [U].

**T-M2-26 No tombstone for an id that wasn't there**
- Verifies: LK9 (last bullet).
- Rows: a new PA tombstone for an id the base doesn't hold; for an id that is in PB's `nodes/`, before and after.
- Expect: `tombstoneMismatch { id }` in both; the second also has `duplicateId`. With no base, the first passes.
- Runs: [U].

**T-M2-27 Deletes and restores across scopes**
- Verifies: LK2, LK5, LK8, LK9, A16, M2-A2 (third and fourth bullets).
- Steps: a user node that PA's root and a PB node link to is (a) deleted with its tombstone only; (b) deleted with every link to it removed in the same set; (c) restored with a user parent and its tombstone removed; (d) restored with no parent; (e) restored with a title another node took meanwhile.
- Expect: (a) `linkToTombstone` on each linking file, PA's root and the PB node both named. (b) passes. (c) passes. (d) `orphan`. (e) `duplicateTitle`.
- Runs: [U].

**T-M2-28 Bench files**
- Verifies: LK10, R15.
- Rows that pass, each on a bench file: a link to an id that has gone; a link to a PB node; no parent; a title equal to a node's; 501 bench files; a 9,000-byte open output.
- Rows that fail: a self link; a duplicate link; a title of 81; 21 `open` links; an empty summary; a tab in the summary; a `scope` that doesn't match; a private-key marker; a code ref path `../x`; an id also in `nodes/`.
- Expect for the second list: `selfLink`, `duplicateLink`, `tooLong`, `tooMany`, `empty`, `badCharacter`, `wrongScope`, `secret`, `badRefPath` and `duplicateId`.
- Runs: [U].

---

## Sizes (SZ), PR1

**T-M2-29 Every field at its limit and one over**
- Verifies: SZ1, SZ's count rule (A18), M2-A3 (first bullet).
- Rows: `title` 80, `summary` 200, `openWhen` 160, `snippet` 300, code ref `path` 300, `symbol` 100, `branch` 250, `model` and `dreamLogic` 80, a tombstone's `title` 80. Each at the limit and one over, in ASCII, in three-byte text (`語`) and in four-byte emoji. The other fields are kept small enough for SZ5 and SZ6.
- Expect: the limit passes in all three; one over is `tooLong { path, field, limit, actual }` with `actual` = limit + 1. A title of 80 family emoji (seven scalar values each) has `actual: 560`: scalar values count, not what looks like one character. A header `"` counts as one, though its file form is two bytes.
- Runs: [U].

**T-M2-30 The body counts bytes**
- Verifies: SZ1 (body), M1 F8.
- Rows: a body of exactly 3,000 bytes in ASCII, its final LF included; 999 three-byte characters, two ASCII letters and LF (3,000); the same with three letters (3,001); an empty body.
- Expect: pass; pass; `tooLong { field: body, limit: 3000, actual: 3001 }`; pass.
- Runs: [U].

**T-M2-31 Counts per node**
- Verifies: SZ2, A3, A11, R19.
- Rows, at the limit and one over: `open` links 20; `conflicts` links 10; evidence 5; code refs 10; a `root.md`'s links 20; a tombstone's evidence hashes 5. And a node with 20 `open` and 10 `conflicts` together.
- Expect: the limits pass, the combined node too. One over is `tooMany { path, what, limit, actual }`, with `what` naming the thing counted.
- Runs: [U].

**T-M2-32 Not empty**
- Verifies: SZ3, A1 (empty symbol refused).
- Rows: each of `title`, `summary`, `openWhen`, a present `symbol`, `snippet`, `model`, `dreamLogic`, as `""`, as one space, and as U+3000 twice. An absent `symbol`. An empty body.
- Expect: `empty { path, field }` for the first three forms of each; the last two pass.
- Runs: [U].

**T-M2-33 Counts per scope**
- Verifies: SZ4, R19.
- Rows: a project with 500 and 501 `nodes/` files, all reachable through a tree of `index` nodes; the user scope with 200 and 201; 500 nodes in each of three projects at once; 500 nodes plus 100 bench files and 100 tombstones.
- Expect: 501 and 201 are `tooMany`, with the scope's folder as the path; the rest pass. The failing project doesn't affect the others.
- Runs: [U].

**T-M2-34 Open output at 6,000 bytes**
- Verifies: SZ5, OUT3, R19, M2-A3 (fifth bullet).
- Setup: a PA node of kind `projectConvention` with title `T`, summary `S`, no refs or links. Its output without the body's text is 110 bytes.
- Rows: a body of 981 `<`, 4 `a` and LF (986 bytes in the file): 6,000 bytes of output. The same with 5 `a`: 6,001. A body of 2,999 `<` and LF.
- Expect: passes; `openOutputTooLarge { path, title: T, limit: 6000, actual: 6001 }`; `openOutputTooLarge` with `actual: 18104` and no `tooLong`.
- [P] For random nodes, the length of `render_open`, ORC's length and, when over, the problem's `actual` are equal.
- Runs: [U] + [P].

**T-M2-35 The problem names the parent**
- Verifies: SZ5 (last bullet), A16, M2-A3 (second bullet).
- Setup: N1 links to N2 by `open` and N3 by `conflicts`, and N4 names N1 by `conflicts`. N1's output is 6,000 bytes.
- Rows: N2's title one character longer; N3's hint one longer; N4's summary one longer; N1 named by a new `conflicts` from N5.
- Expect: each is `openOutputTooLarge` with N1's path and title, though N1's file didn't change. The edited node has no problem.
- Runs: [U].

**T-M2-36 A user node's views**
- Verifies: SZ5 (views), OUT4, A3, M2-A3 (fourth bullet).
- Setup: a user node named by `conflicts` from PA and from PB.
- Rows: 5,900 bytes in each view, where both lists together would pass 6,000; 6,000 in PA's view and 6,001 in PB's; 6,001 with no project; a PA node at 6,001 in its own view.
- Expect: passes; one problem with `project: PB`; `openOutputTooLarge` on the user node, also without any project; one with the PA node's path.
- Runs: [U].

**T-M2-37 Root sizes**
- Verifies: SZ6, OUT2, Q9 (a), I3c, M2-A3 (third bullet).
- Setup: an entry line is 30 bytes plus its three fields, so a full ASCII entry is 470.
- Rows: a user root with three full entries and one of 390 (1,800 bytes), and with one of 391 (1,801); a project root with seven full entries and one of 310 (3,600), and with one of 311 (3,601); a project root at 3,600 that links a user node, whose title then grows by one in a user-scope write; a user root of Japanese text at 1,800 bytes; a field holding `<` (counted as six bytes).
- Expect: the limits pass; over them is `rootTooLarge { path, limit, actual }` in bytes on that root's path. The user edit names the project's root. The slot's heading, paragraph, tags and labels are not counted.
- Runs: [U].

**T-M2-38 The largest node M2 allows still parses**
- Verifies: SZ7, M1 F1, M2-A3 (last bullet).
- Steps: a dream node at every SZ1 and SZ2 limit in four-byte text, with a 3,000-byte body and 64-character commits.
- Expect: the file is about 41,000 bytes and M1's parser accepts it. M2's answer comes from M2's rules (`openOutputTooLarge`), never M1's `tooLarge`.
- Runs: [U].

---

## Text (TX), PR1

**T-M2-39 Every refused range, at both ends and just outside**
- Verifies: TX1, R5, A18, M2-6, TQ1, M2-A4 (first sentence).
- Setup: `check_text` with the character between two `語`, for `Line` and `Body`.

  | Refused | Next to them, allowed |
  | --- | --- |
  | U+0000, U+0009, U+000A (in a `Line`), U+000D, U+001F | U+0020 |
  | U+007F, U+0085, U+009F | U+007E, U+00A0 |
  | U+061C | U+061B, U+061D |
  | U+180B, U+180D, U+180E, U+180F | U+180A, U+1810 |
  | U+00AD | U+00AC, U+00AE |
  | U+034F | U+034E, U+0350 |
  | U+115F, U+1160 | U+115E, U+1161 |
  | U+17B4, U+17B5 | U+17B3, U+17B6 |
  | U+3164 | U+3163, U+3165 |
  | U+FFA0 | U+FF9F, U+FFA1 |
  | U+1BCA0, U+1BCA1, U+1BCA2, U+1BCA3 | U+1BC9F, U+1BCA4 |
  | U+200B, U+200E, U+200F | U+200A, U+2010 |
  | U+2028, U+2029 | U+2027 |
  | U+202A, U+202E | U+202F |
  | U+2060, U+2065, U+2066, U+2069, U+206A, U+206F | U+205F, U+2070 |
  | U+FDD0, U+FDEF | U+FDCF, U+FDF0 |
  | U+FEFF | U+FEFE, U+FF01 |
  | U+FFF0, U+FFF8, U+FFF9, U+FFFB, U+FFFC, U+FFFE, U+FFFF | U+FFEF, U+FFFD |
  | U+13430, U+1343F | U+1342F, U+13440 |
  | U+1D173, U+1D17A | U+1D172, U+1D17B |
  | U+1FFFE and U+1FFFF, and the same pair of every plane to U+10FFFE and U+10FFFF (17 pairs with U+FFFE) | U+1FFFD, U+20000, U+10FFFD |
  | U+E0000, U+E0001, U+E0020, U+E007F | U+DFFFD |
  | U+E0080, U+E00FF, U+E01F0, U+E0FFF | U+E1000 |

- Expect: `BadCharacter` with that code point and offset 3 for the first column; `Ok` for the second. LF passes in `Body` only.
- [P] For every code point except surrogates, between two `語`, the answer equals the test's own table, built from the spec's rows.
- Runs: [U] + [P].

**T-M2-40 In every field, with the first one reported**
- Verifies: TX5, TX1 (offset), CK2.
- Steps: for each of `title`, `summary`, `openWhen`, `model`, `dreamLogic`, `snippet`, a code ref's `path`, `symbol` and `branch`, a tombstone's `title` and the body: insert U+202E, U+E0041, U+200B and a tab (written `\u0009` in headers). Then a title of `é"`, U+202E, `x`, U+200B; a node with a bad title and a bad summary; and a title of U+3164 alone.
- Expect: one `badCharacter { path, field, codePoint, offset }` per bad field, naming that field. For `é"` the offset is 3 and the code point U+202E: bytes in the decoded field, not in the file, and only the first bad character. Two bad fields give two problems. The last title is `badCharacter` at offset 0 and not `empty`. A branch holding a tab also gives `badRefBranch` (CR3).
- Runs: [U].

**T-M2-41 Real writing and emoji pass**
- Verifies: TX2, TX3, TX1 (private use), M2-A4 (second sentence).
- Rows, in a title and in a body: a Persian word with U+200C between letters; a Devanagari word with U+200D after a virama; a family emoji (four people joined by U+200D); a heart on fire (U+2764 U+FE0F U+200D U+1F525); a rainbow flag (U+1F3F3 U+FE0F U+200D U+1F308); a keycap (`1` U+FE0F U+20E3); `☎` U+FE0E; a Japanese name with `葛` U+E0100; a Mongolian word with U+180B after a letter; the private-use characters U+E0B0 and U+F8FF.
- Expect: all pass, and each is stored and rendered unchanged. The flag of England (built from tag characters) is refused, as the spec notes.
- Runs: [U].

**T-M2-42 Joiners can't carry hidden data**
- Verifies: TX2, AG-M2-2, M2-A4 (third and fifth sentences).
- Rows, each refused at the last character shown: U+200C and U+200D at the start of a field; after `a`; after a space; after a digit; after an LF in a body; `é` U+200D U+200D; `é` U+200C U+200D; `é` U+200D U+200C; `é` U+FE00 U+200D; `é` U+FE0F U+200C; `a` U+FE0F U+200D; `1` U+FE0F U+200D; `葛` U+E0100 U+200D; U+2764 U+FE0E U+200D; U+2764 U+FE0F U+200D U+FE0F; U+1820 U+180B U+200C; U+1820 U+180F U+200D. And two refused earlier: `a` U+FE00 U+200C U+FE01 U+200D at its U+200C, and U+1820 U+180B U+FE0F U+200D at its U+FE0F (TQ20).
- Expect: `badCharacter` with that code point and offset. `a` U+200D `b` is refused and `é` U+200D `b` passes.
- [P] 10,000 random strings of `a`, `é`, space, U+200C, U+200D, U+FE00, U+FE0F, U+E0100, `語`, U+1820 and U+180B: the answer equals the test's own reading of TX1 to TX3, and no accepted string has two special characters in a row except U+FE0F U+200D after a non-ASCII character.
- Runs: [U] + [P].

**T-M2-43 Variation selectors**
- Verifies: TX3, TX1 (last row and the CJK ranges), AG-M2-2.
- Rows for U+FE00 and U+FE0F: at the start of a field; after a space, after U+3000, and after an LF in a body; after U+FE00; after `葛` U+E0100; after `é` U+200D; after U+1820 U+180B, and after U+1820 U+180F (TQ20); after `a` (passes).
- Rows for U+E0100 and U+E01EF directly after each end of the six CJK ranges (U+3400, U+4DBF, U+4E00, U+9FFF, U+F900, U+FAFF, U+20000, U+2EE5F, U+2F800, U+2FA1F, U+30000, U+323AF) and directly after their neighbours (U+33FF, U+4DC0, U+4DFF, U+A000, U+F8FF, U+FB00, U+1FFFD, U+2EE60, U+2F7FF, U+2FA20, U+2FFFD, U+323B0); after `a`, `あ` and an emoji; after `葛` U+E0100; after `葛` U+FE00; at the start.
- Rows for each of U+180B, U+180C, U+180D and U+180F (TQ1): directly after U+1800, U+1820 and U+18AF; after U+17FF, U+18B0, `a`, `語` and a space; at the start; two in a row after U+1820.
- Expect: refused, except `a` with U+FE00 or U+FE0F, U+E0100 or U+E01EF directly after a character inside the six ranges, and one Mongolian selector directly after U+1800, U+1820 or U+18AF. Two in a row are refused at the second.
- Runs: [U].

**T-M2-44 A tab is refused**
- Verifies: TX4, M2-6, M2-A4.
- Rows: a tab in a title (written `\u0009`), at a body line's start (a pasted code block) and inside a body line.
- Expect: `badCharacter { codePoint: U+0009 }` each, with `field: body` for the last two.
- Runs: [U].

**T-M2-45 One text function**
- Verifies: TX6, I3e, S-4, NV8.
- [U] For every string in T-M2-39 to T-M2-44 that M1 can carry, `check` on a node whose title holds it reports exactly what `check_text(.., Line)` returns, and for a body what `Body` returns. An empty text is `Ok` (SZ3 is separate).
- [S] TX1's table and the six CJK ranges appear once in `svapna-memory`'s sources.
- Runs: [U] + [S].

---

## Scope (SC), PR1

**T-M2-46 Scope rules**
- Verifies: SC1, SC2, SC3, SC4, SC5, Q6, Q11 (d), Q1, DF11, LK10.

  | Row | Expect |
  | --- | --- |
  | `scope = "user"` in PA's `nodes/`, and in PA's `bench/`; `scope = "project"` in `user/nodes/` | `wrongScope { path }` each |
  | a PA node whose second evidence item of two names PB | `foreignEvidence { path, index: 1 }` for that item only |
  | a PA `bench/` file with PB evidence | `foreignEvidence` |
  | a user node whose evidence names PA and PB | none |
  | a dream node in the user scope, with evidence | `userScopeNeedsUser` |
  | the same with none | `userScopeNeedsUser` and `evidenceMissing` |
  | a dream node in PA with none; with one | `evidenceMissing`; none |
  | `immune = true` on a user's node, a dream's node and a bench file | `reservedField` each |

- Runs: [U].

---

## Secrets (SE), PR1

**T-M2-47 A redaction value in any searched string is refused**
- Verifies: SE1, SE3 (what is searched), A17, TQ10, NV5, Q21 (a), M2-A5 (first bullet).
- Steps: RV1 placed in turn in `title`, `summary`, `openWhen`, `model`, `dreamLogic`, a `snippet`, a code ref's `path`, `symbol` and `branch`, the body's start, middle and end, a bench file's summary, and a tombstone's `title`.
- Expect: `secret { path, field, name: "GITHUB_TOKEN" }` for each, with the field named. NT holds: no value, no text around it, and no position (no offset or length in the problem). A held key gives the name `svapna key`.
- Rows for the hex fields, each a valid file: RV5 as an evidence `hash`, as a tombstone's `digest` and as one of its evidence hashes; RV7 as a code ref's `commit`, with RR `Present` for that ref. Expect: one `secret` each, under the value's name, with the field named.
- Rows for an evidence item's `project`, which is a UUID: (a) RV6 there in a user node; (b) RV6 there in the second item of a PA node; (c) the same user node with RV6 not in the list. Expect: (a) is exactly one `secret { path, field, name: "TENANT_TOKEN" }`, with the evidence `project` named as the field; (b) is `foreignEvidence { index: 1 }` and that `secret`; (c) passes. In (a) and (b), RV6 is in no part of any problem, nor in its `Debug` text, the error M1's `write` returns or the diagnostics line.
- Rows for a value equal to a project folder's id (TQ22), with PA's id as the value: a PA node and a PA bench file whose evidence names PA, and a user node whose evidence names PA. Then PC's id as the value, in a user node whose evidence names PC, whose folder holds only a root. Expect: all pass. PA's id in that user node's title is still `secret`, and RV6 in an evidence `project` beside PA's is still `secret` for RV6's item.
- Runs: [U] + [I] needs git.

**T-M2-48 How a value is matched**
- Verifies: SE3 (the match, and what isn't searched), M1 F7, P2.3 E3, M2-A5 (first bullet).
- Refused rows: RV2 (`"` and `\`) in a title, where the file holds `\"` and `\\`; RV2 in a body; RV3 (CRLF) in a body, its two lines joined by LF; RV4 in a summary; RV1 inside a longer word; `protected` as a value, in a title; a two-character value (M2 matches what it is given; the 8-character floor is the list builder's).
- Passing rows: RV3's first line alone; RV1 in upper case; RV1 split by a space; RV1 in base64; an empty value in the list; a value that only the file's bytes hold, not a decoded field: one that spans a field's closing quote and the next key, and one equal to the escaped form `ab\"cd` of a title holding `ab"cd`.
- Passing rows for what isn't searched (TQ10), each value standing only where it is named: the key names `protected`, `evidence`, `openWhen` and `codeRefs`; the closed values `projectConvention`, `conflicts` and `userTyped`; a `created` date; N1, as the node's own `id` and as another node's `to`.
- [P] For random values and random placements in random nodes, a `secret` problem appears exactly when the value, as given or with CRLF turned into LF, is in one of the strings SE3 lists, decoded.
- Runs: [U] + [P].

**T-M2-49 Which files are scanned**
- Verifies: SE2, SE6, DF3, P-S24, NV6, M2-A5 (fourth and fifth bullets).
- Setup: a stored node N1 holds, in its body, the value of a variable set only now.

  | Row | Expect |
  | --- | --- |
  | edit N2 | passes |
  | edit N1's title and keep the value | `secret` on N1 |
  | edit N1 to remove the value | passes |
  | delete N1 with its tombstone | passes |
  | delete N1 when its title holds the value | `secret` on the tombstone |
  | move N1's unchanged bytes to `bench/` | `secret` on the new path, an added file |
  | an acknowledge with `last`, where the outside commit changed N2 only | passes |
  | an acknowledge with no `last` | `secret` on N1 |
  | the start check | passes |

- Runs: [U].

**T-M2-50 Refused before anything is stored**
- Verifies: NV1, R3, M2-A5 (second bullet), M1 N2.
- Steps: through M1's `write`, `[Put N1 with RV1 in the body, Put its parent]`. Then search every object in `memory.git`, the state file, `memory-tmp` and the diagnostics for RV1.
- Expect: `checkFailed` with one `secret`; OC equal before and after; `live` and `last` unchanged; RV1 found nowhere. `memory-tmp` never held a file of this write (SEAM-FS).
- Runs: [I] needs git.

**T-M2-51 Private keys**
- Verifies: SE4, AG-M2-14, DF3, M2-A5 (third bullet).
- Setup: `B(x)` is five hyphens, `BEGIN `, `x`, five hyphens.
- Refused rows: `B("PRIVATE KEY")`; `RSA`, `EC`, `DSA`, `OPENSSH` and `ENCRYPTED` before `PRIVATE KEY`; `B("PGP PRIVATE KEY BLOCK")`; the opening line with no closing one; the marker in the middle of a body line; in a 300-character snippet cut off after it; in a title; in a code ref's symbol; in a tombstone's title; with six hyphens on each side; checked with no values and no base.
- Passing rows: `B("PUBLIC KEY")`; `B("RSA PUBLIC KEY")`; `B("CERTIFICATE")`; `B("PGP PUBLIC KEY BLOCK")`; only the `END` line; the marker split over two lines; with U+00A0 for a space; `B("PRIVATE KEYS")`; in lower case; with four hyphens; the words "private key" in prose.
- Expect: `secret { name: "private key" }` for the first list, nothing for the second.
- Runs: [U].

**T-M2-52 A secret never rides in another problem**
- Verifies: Errors (`title`), TQ11, NV5, AG-M2-1, M2-A5 (last bullet).
- Rows: (a) a changed node with RV1 in its title that also fails SZ5; (b) an unchanged parent whose title holds RV1, pushed over 6,000 bytes by its child's edit; (c) a node whose title holds a private-key marker and is an orphan; (d) a node whose title holds U+202E and is an orphan; (e) two changed nodes whose shared title holds RV1; (f) a clean title on an orphan; (g) the tree of (f), and one with two nodes of one title, with no base, no values and no refs, as the start check runs; (h) the tree of (f) through M1's start.
- Expect: in (a) to (e), `title` is absent from every problem and NT holds over the whole list; the problems themselves are still there. (f) has its title. In (g) and (h) no problem has a `title`, and `path` and `id` still name the node (TQ11). `detail` holds no node text in any.
- Runs: [U] + [I] needs git.

**T-M2-53 `RedactionValues` doesn't leak**
- Verifies: SE7, NV5, D.
- [U] `{:?}` and `{:#?}` of a list, and of the `WriteInputs` that holds it, show names and no value.
- [S] A compile-fail test shows the type can't be serialised.
- [U] The diagnostics line for a `secret` refusal holds the code, the count and the node id, not the value and not the name.
- Runs: [U] + [S].

**T-M2-54 No key shapes, and nothing is redacted**
- Verifies: SE5, SE8, Q21 (a).
- Rows: synthetic text shaped like a cloud access key, a forge token and a JWT, none in the list; evidence whose snippet holds a listed value.
- Expect: the first three pass. The last is refused, and the checker changes no bytes: M2 never rewrites text.
- Runs: [U].

---

## Code references, the pure part (CR1 to CR4), PR1

**T-M2-55 Where code refs may be**
- Verifies: CR1, A11, M1 F10.
- Rows: a user node with one code ref; a user bench file with one; a PA node with one; a `root.md` with one.
- Expect: `codeRefOnUserNode` on that path, twice; none; M1 refuses the last before the hook runs.
- Runs: [U].

**T-M2-56 Paths**
- Verifies: CR2 (form), R4, M2-A6 (first bullet), NV7.
- Refused rows: empty; `/a`; `a/`; `a//b`; `.`; `..`; `./a`; `a/./b`; `a/../b`; `../a`; `a/..`; `.git`; `.git/config`; `.GIT/config`; `a/.Git/hooks/x`; `a\b`; `\\server\share\x`; `//server/share`; `C:/x`; `C:x`; `a:b`; `\\?\C:\x`; `:(top)a`; `:!a`; `a.ts::$DATA`.
- Accepted rows: `a`; `.github/x.yml`; `..a/b`; `a..b`; `.gitignore`; `a/.gitmodules`; `-x.ts`; `--output=x`; `*`; `app/[id]/route.ts`; `(group)/page.ts`; `a b.ts`; `日本/語.ts`; `NUL`.
- Expect: `badRefPath` for the first list, with no disk access and no process; nothing for the second.
- [P] For random strings, the answer equals the test's own reading of CR2.
- Runs: [U] + [P].

**T-M2-57 Commits and branches**
- Verifies: CR3, R4, M2-A6 (first bullet).
- Commit rows refused: 12, 39, 41, 63 and 65 hex characters; upper case; a `g`; `HEAD`; `main`; `--all`; 40 characters starting with `-`; 40 hex followed by `^`. Accepted: 40 and 64.
- Branch rows refused: empty; `a//b`; `/a`; `a/`; `.a`; `a/.b`; `a.lock`; `a.lock/b`; `a..b`; `a@{1}`; `@{u}`; `a b`; `a`, U+00A0, `b`; `a`, U+3000, `b` (TQ17: Unicode white space); one with U+0001; one with U+007F; one with each of `~ ^ : ? * [ \`; `a.`; `@`; `-x`; `--exec=x`.
- Branch rows accepted: `main`; `feat/x`; `a.b`; `a@b`; `x-`; `feat/-x`; `a.locked`; `機能/一`; an absent branch.
- Expect: `badRefCommit` and `badRefBranch`. A branch that also breaks TX (a control character) gives both codes.
- Runs: [U].

**T-M2-58 No duplicate refs**
- Verifies: CR4.
- Rows: two refs equal in all four fields; equal but for `symbol` present and absent; but for `branch`; but for `commit`; but for the path's case; the same ref on two nodes.
- Expect: `duplicateRef` for the first only.
- Runs: [U].

**T-M2-59 Refs to secret files, for new refs only**
- Verifies: CR2 (`secretRefPath`), CK6, R8, M2-4, NV6, M2-A6 (the `is_secret_path` line).
- Rows, with a base: a new ref to `.env`; to `config/.ENV.local`; to `deploy/id_rsa.bak`; to `.aws/config`; an untouched ref to `.env`; the same path with another commit (new); a restored node with such a ref; a new ref to `src/environment.ts`.
- Expect: `secretRefPath` on the node's path for each new secret name, with no ref path in the problem; none for the untouched ref and the last. With no base, none at all, so a start check still passes after the policy learns a new name.
- Runs: [U].

**T-M2-60 `is_secret_path` in `svapna-policy`**
- Verifies: I4, CR2, A17, P2.1 R5, P1.4 R4, H19, H20, M2-A6.
- [U] True: every name in R5's list, at the top and under `a/b/`, in lower, upper and mixed case; `keys.pem/readme.md` (H19); `.env` with a trailing dot or space (H20); `x/.ssh/known_hosts`; `.gnupg/a/b`; `credentials-prod.json`. False: `env`; `my.env.ts`; `pem`; `a.pem.txt`; `ssh/config`; `credentials.ts`; `src/credentials/a.json`; `id_rs`.
- [U] For each name, the answer equals the P2.1 engine's secret-name rule for a read of the same path inside a workspace. It touches no disk.
- [S] A1's golden verdict files are byte-identical to the merge base. If V2.3's O5 shipped the function, there is one definition, not two.
- Runs: [U] + [S].

---

## Code references at write time (CR5 to CR7), PR2

**T-M2-61 Which refs are new**
- Verifies: CR5 (which refs), CR6 (`new_refs`), A11.
- Setup: a base node with refs R1 and R2.

  | Change | `new_refs` names |
  | --- | --- |
  | the refs reordered; the title edited | none |
  | R1 with another commit; R1 gaining a symbol; R1 losing its branch | that ref |
  | R3 added | R3 |
  | R1 copied to another node | R1, for that node |
  | the node moved from `bench/` to `nodes/` with the same refs | none |
  | the node moved to `bench/` with a new ref | none |
  | the node restored from a tombstone | both refs |
  | one new ref on two nodes of a project | it, once |
  | the same new ref in PA and in PB | it, once for each |

- Expect: as the table, with `[RV1]` as the values, each with its project's id. The checker, given no results, reports `codeRefNotFound` for the same refs and no others, on each node that has one.
- Runs: [U].

**T-M2-62 What passes and what blocks**
- Verifies: CR5, M2-P1 (a), Q11 (a), Q19 (a).
- Steps: a new ref with each GR6 result through RR: `Present`, `CommitMissing`, `PathMissing`, `SymbolOnFolder`, `SymbolMissing`, and `Unchecked` with each of its eleven causes (`notLocal` among them). Then no entry for the ref; an entry under another project; an entry that differs in `branch` only; `refs` absent altogether.
- Expect: `Present` passes. Every other row is `codeRefNotFound { path, index, result }`, with `path` the node's file; a missing entry counts as not checked. The same results for an untouched ref give no problem in any row (NV6).
- Runs: [U].

**T-M2-63 A ref refused for its form or a secret has only that problem, and never reaches git**
- Verifies: CR5 (what blocks), CR6, GR11, TQ6, TQ19, M2-A5 (no process for a secret).
- Rows: a new ref with path `../x`; with a commit of 39; with branch `-x`; with a tab in its symbol; with a 301-character path; with an empty symbol; on a user node; to `.env`; the second of two equal new refs; each of 11 new refs on one node.
- Expect: `new_refs` leaves out all of them (of the two equal refs it names one). The checker gives `badRefPath`, `badRefCommit`, `badRefBranch`, `badCharacter`, `tooLong`, `empty`, `codeRefOnUserNode`, `secretRefPath`, `duplicateRef` and one `tooMany`, and no `codeRefNotFound` beside them (TQ6).
- Rows for secrets, with `[RV1]` as the values (TQ19): a new ref with RV1 as its whole `symbol`, inside a longer `symbol`, in its `path`, and in its `branch`; one with RV7 as its `commit`, with `[RV7]` as the values; a private-key marker in its `symbol` and in its `path`; each alone, and beside a good new ref. Each again through an acknowledge with a `last`.
- Expect: `new_refs` leaves out each such ref and names the good one. With what it named passed to `check_at_commit` over FR, the ref alone starts no process, and beside the good one no argument and no stdin byte holds RV1 or the marker. The checker gives `secret` for it and no `codeRefNotFound`.
- Runs: [U].

**T-M2-64 After a rebase**
- Verifies: CR5, CR7, A11, NV6, M2-A6 (third bullet).
- Setup: CO-REB; a stored PA node with a ref at the gone commit.
- Steps: edit its title; add a second ref at the gone commit; add one at the new commit instead; delete the node and restore it as it was; restore it without the ref.
- Expect: passes; `codeRefNotFound { result: CommitMissing }` for the added one only; passes; the restore is refused the same way; passes.
- Runs: [I] needs git.

**T-M2-65 A checkout svapna can't reach**
- Verifies: CR5, CR7, M2-P1 (a), GR2, GR3, M2-A6 (fourth bullet).
- Steps: a write adding one ref with the checkout `None`, `Mismatched`, CO-NOGIT, a folder that has gone, one whose git data isn't on this computer's disks, and one where git hangs past the bound. Then each again with the ref removed. Then a title edit in each, with a stored ref untouched.
- Expect: refused with `codeRefNotFound`, whose `result` says why: `Unchecked { noCheckout }`, `{ mismatched }`, `{ notGit }`, `{ notGit }`, `{ notLocal }`, `{ timedOut }`; no process in the first five. Every later write passes.
- Runs: [I] needs git.

**T-M2-66 Acknowledging outside changes with code refs**
- Verifies: CK5, CK6, CR5, CR6, A11, M2-A6 (fifth bullet).
- Rows: (a) with a `last`, an outside commit that adds a node whose ref resolves; (b) the same with a ref at a missing commit; (c) held with no `last`, the outside tree holding a ref at a missing commit, with gathered results and with none.
- Expect: (a) accepted. (b) refused and still held, with revert working. (c) accepted both times.
- Runs: [I] needs git.

**T-M2-67 Results are gathered first, and can't reach the wrong tree**
- Verifies: CR6, GR10, P-S16, NL, NV2.
- Steps: gather for a write with base B; while V2 is held open (SG), another thread reads and then writes; then the first write goes in with base B. The same for an acknowledge while `live` moves again.
- Expect: the other thread's read and write finish while the resolver call is open, so no lock is held. The first write is refused with `staleBase`, the acknowledge with `staleAcknowledge`, and nothing is stored. NL holds over every [I] case in this document.
- Runs: [I] needs git.

---

## The resolver (GR), PR2

**T-M2-68 The exact call forms**
- Verifies: GR1, GR4, R4, P-S2, NV2, M2-A7 (forms).
- Steps: with RG, `check_at_commit`, `head`, `check_project` and `check_node` over CO-MAIN with refs that use every field.
- Expect: GK and GV for every call. Golden arguments of the whole command: V1 `cat-file -Z --batch-check=%(objectname) %(objecttype)` (one argument after `-Z`); V2 `grep --no-recurse-submodules --no-textconv -F -w -q -e runSnapshots <c1> -- src/a.ts`; V3 `symbolic-ref -q refs/remotes/origin/HEAD`; V4 `for-each-ref --merged=<id> --format=%(refname) --stdin`; V5 `symbolic-ref -q HEAD`; V6 `rev-parse --verify -q --end-of-options HEAD^{commit}`; V7 `for-each-ref --format=%(refname) --stdin`, for a deleted branch named `x-1-g<start of c1>`. V1's names end in NUL and V4's and V7's lines in LF; the other calls have stdin closed. Each `<id>` is a full hex id. Every call's timeout is at most 10 seconds.
- Runs: [I] needs git.

**T-M2-69 Values that look like options or patterns do nothing**
- Verifies: GR4, GR9, R4, AG-M2-4, M2-A6 (first bullet and the pattern-path bullet).
- Path rows, against CO-MAIN: `-x.ts`; `--output=x`; `app/[id]/route.ts` (beside `app/i/route.ts`); `(group)/page.ts`; `*`.
- Symbol rows: `-e`; `--open-files-in-pager=<marker>`; `-O<marker>`; `--no-index`; `.*`; `run.napshots`; `$(x)`; `"; x`.
- Expect: each path resolves to exactly that file, for the path and for a symbol. A symbol only `app/i/route.ts` holds is `SymbolMissing` under `app/[id]/route.ts`, and `*` doesn't find `src/a.ts`'s symbol. `--output=x` is `PathMissing`. Each symbol is searched as plain text after `-e` and is `SymbolMissing`. No marker and no new file.
- Runs: [I] needs git.

**T-M2-70 Checked before any process**
- Verifies: GR11, M2-3, TQ15, M2-A6 (last bullet).
- Setup: refs given straight to `check_at_commit`, `check_project` and `check_node`, with no checker before them.
- Rows: path `../x`, `/x`, `.git/config`, `a\b`, empty, 301 characters, one with LF, one with NUL, one with U+202E; commit of 39, upper case, `--all`, `HEAD`; branch `-x`, `a..b`, `a*`, 251 characters, one with LF; symbol empty, one space, 101 characters, holding U+0000, holding LF (which `grep` would read as two patterns).
- Expect: alone, each gives `Unchecked { invalid }` and FR logs no call. Mixed with two good refs, the good ones are answered and no bad value is in any argument or stdin. Refs at each limit (300, 100 and 250 characters, in four-byte text) go through. So do refs to `.env` and `deploy/id_rsa.bak`: they are asked about and answered like any other, never `invalid`, since `secretRefPath` is for new refs only (TQ15).
- Runs: [U].

**T-M2-71 Nothing planted runs**
- Verifies: M2-A7, GR4 (`-Z`, V4 and V7, which were not among the spike's forms), A1, P-S2.
- Steps: for each plant in CO-PLANT: `check_at_commit`, `head`, `check_project` and `check_node`, with refs to a present file, a missing file, a missing commit, a branch at a missing commit, a deleted branch named `x-1-g<start of the head's id>` (so that V7 runs), a path under the submodule and a symbol. Then the plant's unguarded control: T-I187-03 and 04 run it for every plant, and it is run again here for those that a read of an object or a `grep` sets off.
- Expect: no marker in any guarded run; RO (the checkout and its `.git` byte-identical); GK and GV. Every control run fires; the alternates-only plant runs no code (K2.4).
- Runs: [I] needs git.

**T-M2-72 No call at all**
- Verifies: GR2, GR3, P-S8.
- Rows: `None`; `Mismatched`; CO-NOGIT; a folder that has gone; git missing; git 2.45.1 (FR); a `.git` file that names a drive letter this computer doesn't have. Each through `check_at_commit`, `head`, `check_project` and `check_node`, with three refs.
- Expect: `Unchecked` with `noCheckout`, `mismatched`, `notGit`, `notGit`, `gitMissing`, `gitTooOld`, `notLocal` on every ref, and the same causes as `head`'s error. No process starts, apart from M1 G9's one `--version`; the project check's line says 0.
- Runs: [U] + [I] needs git.

**T-M2-73 Every result from a real checkout**
- Verifies: GR6, GR5, GR9, A11, M2-A6 (second bullet).

  | Ref at `c1` in CO-MAIN, and the same in CO-256 | Result |
  | --- | --- |
  | `src/a.ts`; the folder `src`; `src/a.ts` with `runSnapshots`; `link.ts` | `Present` |
  | a commit that isn't there, with `src/a.ts` | `CommitMissing` |
  | `src/b.ts`; `SRC/a.ts` and `readme.md` (letter case); `sub` (a submodule's entry); `sub/x` | `PathMissing` |
  | `src` with a symbol | `SymbolOnFolder`, with no V2 call |
  | `src/a.ts` with `noSuchName`; `link.ts` with `runSnapshots`; `u16.txt` with `runSnapshots` | `SymbolMissing` |

- Expect: as the table, with one V1 call for all of them.
- Runs: [I] needs git.

**T-M2-74 Ids that aren't the commit**
- Verifies: GR5, AG-M2-11, M2-A6 (sixth bullet).
- Rows, each with a path that exists at `c1`: the annotated tag's id in CO-TAG; a tree's id; a blob's id; the first 40 characters of a real commit in CO-256; a 64-character id in CO-MAIN; a commit of an unrelated repo.
- Expect: `CommitMissing` in all, even where V1 answered the `<id>:<path>` line with a blob.
- Runs: [I] needs git.

**T-M2-75 Odd answers from V1**
- Verifies: GR4 (checked before use), GR5, M2-2.
- Setup: FR answers V1 for four names.

  | FR's answer | Expect |
  | --- | --- |
  | three answers; five; none with exit 0; answers ended by LF instead of NUL | every ref `Unchecked { gitFailed }` |
  | for a commit, an id that isn't the one asked: another full id, or one of 64 characters when 40 were asked (TQ18) | `CommitMissing` |
  | an id of 39 characters, of 41, in upper case, or with a `g`, on a commit's line | `Unchecked { gitFailed }` for every ref at that commit; refs at another commit keep their answers (TQ21) |
  | the same on a path's line | `Unchecked { gitFailed }` for the refs on that path at that commit, and no V2 call for them; the rest keep their answers (TQ21) |
  | a path answered as `commit`, `tag` or `submodule` | `PathMissing` |
  | `<name> ambiguous` | never `Present` |
  | a missing file named `a blob`: `<c1>:a blob missing` | `PathMissing` |
  | a missing file whose name holds 40 hex characters, a space and `commit` | `PathMissing` |
  | exit 128 | every ref `Unchecked { gitFailed }` |

- The two crafted names show the rule: an answer is used only when the whole of it is an id, one space and a type.
- [P] 1,000 random byte answers: no panic, and `Present` only for well-formed ones.
- Runs: [U] + [P].

**T-M2-76 "No match" against "couldn't read"**
- Verifies: GR6 (`SymbolMissing`), GR7, GR9, M2-10.
- Rows through FR for V2: exit 0; exit 1 with no stderr; exit 1 with one byte of stderr; exit 2; exit 128; `outputTooLarge`.
- Expect: `Present`; `SymbolMissing`; the rest `Unchecked { gitFailed }`.
- Runs: [U].

**T-M2-77 Partial, shallow and linked checkouts**
- Verifies: GR7, DF10, M2-7, AG-M2-11, M2-A6 (seventh bullet).

  | Checkout and ref | Result |
  | --- | --- |
  | CO-PART, a path and a symbol whose blob was never downloaded | `Unchecked { partialClone }` for both |
  | CO-PART, a path that never existed | `Unchecked { partialClone }` |
  | CO-PART, a blob HG fetched beforehand | `Present` |
  | CO-TREE0, a path | `Unchecked { partialClone }` |
  | CO-SHAL, the parent commit; the tip | `CommitMissing`; `Present` |
  | CO-WT, a present path; a missing one | `Present`; `PathMissing` |
  | a linked worktree of CO-PART, a missing path | `PathMissing` |
  | CO-MAIN with an empty `x.promisor` in `objects\pack`, a missing path | `Unchecked { partialClone }` |
  | the same file in `objects\` only | `PathMissing` |

- Expect: as the table. Nothing is downloaded (RO). The resolver opens no file there and never reads a `.git` file itself (RO's [S]).
- Runs: [I] needs git.

**T-M2-78 The current branch and commit**
- Verifies: GR8, Q11, P-S6, AG-M2-13.
- Rows: on `main`; on `feat/x`; CO-DET; CO-EMPTY; CO-WT. Through FR: V5 exit 1 with stderr text; V5 exit 128, as for a HEAD on a name git refuses; V6 exit 1 with stderr text; V6 exit 128; V6 printing 39 characters, upper case, and two lines.
- Expect: the branch and full commit; the same; a commit and no branch; `noCommits`; the worktree's own branch. Every FR row is `gitFailed`. V6 printing 40 or 64 lowercase hex characters is accepted, whatever the repo (TQ18).
- Runs: [I] + [U] needs git.

**T-M2-79 Names git prints are checked before they are used again**
- Verifies: GR4 ("What git prints is checked before use"), GR8, M2-2, TQ14, M2-A6 (the `origin/HEAD` line).
- V3 rows, by HG where git can hold the name and by FR for the rest: `refs/heads/-x`; `refs/remotes/origin/-y`; `refs/remotes/origin/x@{u}`; `refs/remotes/origin/a b`; `refs/remotes/upstream/main`; `refs/remotes/origin/`; `refs/remotes/origin/a`, LF, `refs/heads/b`; a name holding NUL; `refs/remotes/origin/x`, U+202E, `y`; the same with U+00AD; exit 128, as for a name git refuses.
- V5 rows: `refs/heads/-x`; `refs/heads/x@{u}`; `refs/heads/a`, LF, `b`; `refs/tags/v1`; `refs/heads/x`, U+202E, `y`; `refs/heads/a`, U+3000, `b`; a 250-character and a 251-character branch name.
- By HG: V3 on `refs/remotes/origin/x@{u}`, and V5 on `refs/heads/x@{u}` and on a name with U+202E, whatever git answers.
- Expect: for V3, every row counts as no `origin/HEAD` and the search goes on to `main`. The printed text appears in no later argument or stdin (FR's log), so neither an LF nor a NUL can add a name to V1's list. For V5, no branch in every row except the 250-character name; V6 still runs and gives the commit, as on a detached HEAD. That holds for an answer git did print; when git refuses the name instead, `head` is `gitFailed` (GR8). No `Head` and no `RefState.tip` holds any of these names (TQ14).
- Runs: [U] + [I] needs git.

**T-M2-80 V4's and V7's extra lines**
- Verifies: GR4 (V4, V7), M2-A6 (last sentence of the `origin/HEAD` line).
- Setup: FR answers V4 for refs on branches `a`, `main` and `open`.

  | V4 prints | Merged |
  | --- | --- |
  | `refs/heads/a/b` and `refs/heads/main` | `main` |
  | `refs/heads/A`; `refs/remotes/origin/a`; `refs/heads/a` with a trailing space | none |
  | `refs/heads/open` twice | `open` |
  | nothing | none |

- Expect: as the table. A name that wasn't asked is never used.
- V7, for a ref on `x-g<c1>`: the name itself, alone or after `x-g<c1>/b`, means the branch exists. `x-g<c1>/b` alone, the name with a trailing space, the name in upper case and nothing at all mean it is deleted.
- [I] The real case (TQ13; git can't hold `a` and `a/b` at once): in a copy of CO-MAIN, branch `a` was deleted and a merged branch `a/b` made. V4, run through the runner with `refs/heads/a` on stdin, prints `refs/heads/a/b`, and reading that answer gives no merged branch. `check_project` for a ref on `a` uses the default tip because `a` is deleted, and `refs/heads/a/b` is in no `tip`.
- Runs: [U] + [I] needs git.

**T-M2-81 What a symbol match is**
- Verifies: GR9, Q10 (a).
- Setup: a file holding the lines `foo(1)`, `xrunSnapshotsy`, `run_all`, `new Parser`, and a comment `// oldName`.
- Rows: found: `foo`; `run_all`; `new Parser`; `oldName`. Not found: `foo(`; `runSnapshots` (only inside a longer word); `run`; `FOO`.
- Expect: as listed. No parser runs.
- Runs: [I] needs git.

**T-M2-82 The time limits at a write**
- Verifies: GR6 (30 seconds for the whole write, 10 a call), M2-A9 (hung git).
- Steps, with FR, in real time and with the times in (b) and (c) cut to a tenth: (a) V1 hangs; (b) V1 takes 9 s and each of 10 symbol calls would take 4 s; (c) two projects in one write, given the same deadline, the first using 25 s; and again with the first using all 30 s; (d) one V2 hangs and the next answers; (e) V1 hangs and ignores its limit.
- Expect: (a) every ref `Unchecked { timedOut }` at 10 s. (b) five symbols are answered by 29 s, the sixth call is given 1 s, it and the rest are `Unchecked { timedOut }`, and no call starts after 30 s. (c) the second project's calls get at most 5 s in all; with nothing left, no process starts and its refs are `timedOut` (TQ12). (d) the hung ref is `timedOut` and the next has its answer. (e) the request still returns, at most 1 second after its deadline, with every ref `timedOut`. That a killed call leaves no process is M1 G10's (T-M1-28).
- Runs: [U].

**T-M2-83 Cancelling**
- Verifies: GR6 (`cancelled`), M1 G10.
- Steps: cancel before the first call; during V1; after three of ten V2 calls.
- Expect: no process, and all `Unchecked { cancelled }`; the call is cancelled and all are `cancelled`; the fourth call is cancelled, no fifth starts, and all ten are `cancelled`. The three finished answers are in ST9's cache, and the cancelled call put nothing there.
- Runs: [U].

**T-M2-84 A failure touches only its own refs**
- Verifies: Errors (resolver calls never fail as a whole), M2-10, D.
- Steps: FR gives `outputTooLarge`, `exit 128` with a stderr that quotes `REF-TEXT` paths and symbols, and `io`, for V1 and then for one V2.
- Expect: V1's failure marks every ref `Unchecked { gitFailed }`; V2's marks one. No call returns an error or panics. The diagnostics line holds counts by cause and no stderr, path or symbol (NT).
- Runs: [U].

---

## Staleness (ST), PR2

**T-M2-85 The default branch**
- Verifies: ST2, Q11, DF12, M2-A8 (first bullet).

  | The repo has | Default |
  | --- | --- |
  | `origin/HEAD` to `origin/main`, and a local `main` elsewhere | `origin/main` |
  | `origin/HEAD` to `origin/trunk`, and no `main` | `origin/trunk` |
  | `origin/HEAD` to a branch that doesn't exist, and `main` | `main` |
  | `origin/HEAD` to `origin/x-1-g<start of an id that is there>`, that branch gone, and `main` | `main` |
  | the same, and that branch exists | `origin/x-1-g<start of the id>` |
  | no `origin/HEAD`, with `main` and `master` | `main` |
  | `main` at a commit that isn't there, and `master` | `master` |
  | only `master` | `master` |
  | only `refs/remotes/origin/main`, with no `origin/HEAD`; nothing at all | none |

- Expect: as the table. One V3 and one V1 call find it and every branch tip together, with one V7 for the two `x-1-g` rows only.
- Runs: [I] needs git.

**T-M2-86 Which tip a ref is checked at**
- Verifies: ST3, ST6 (`tip`), Q11, DF12, M2-A8 (first and second bullets).

  | The ref's branch | Checked at |
  | --- | --- |
  | none | its recorded commit: `atTip: none`, no `tip` |
  | `open`, not merged, with a default branch and without one | `refs/heads/open` |
  | `merged`, by a merge commit | the default tip |
  | `squashed`, still there | `refs/heads/squashed` |
  | `squashed`, deleted | the default tip |
  | deleted, and no default branch | `atTip: unchecked { noDefaultBranch }`, no `tip` |
  | local `main`, behind `origin/main` | `origin/main`'s tip |
  | local `main`, ahead of it | `refs/heads/main` |
  | one at a commit that isn't there | the default tip: it counts as deleted (TQ16) |
  | deleted, with a name of `git describe`'s form for a commit that is there (`x-1-g<start of its id>`; `x-g<start of its id>`, which only older versions of git read so) | the default tip |
  | the same with the id in upper case; the same with only `<name>/b` there | the default tip |
  | either name, but the branch exists | `refs/heads/<name>` |

- Expect: as the table. Each `tip` carries the ref name and the commit id.
- Runs: [I] needs git.

**T-M2-87 One project check is at most four processes**
- Verifies: ST2, ST4, P-K3, NV3, M2-A9 (first bullet).
- Steps: FR logs `check_project` for 5,000 refs over 40 branches, 2,500 of them with symbols; for refs that all have no branch; for one ref. SG repeats the last on CO-MAIN.
- Then through FR, a run with one branch of `git describe`'s form whose commit is there; one with two of them and such an `origin/HEAD`; and one where each such name has no commit, too few digits, or a ref at another commit.
- Expect: at most four processes, and in the first run V3, V1, V4, V1. With such a branch, V3, V1, V7, V4, V1; the second run has one V7, which asks for all three names; the last has no V7. Never a `grep`. The last V1's names hold each recorded commit, each path at its commit and each path at its tip, and a tip appears there only as a full id, never as a branch name. Answers come back in the order of the refs given.
- Runs: [U] + [I] needs git.

**T-M2-88 Present, gone and moved files**
- Verifies: ST6, A11, M2-A8 (third bullet).

  | The ref | `atCommit` / `atTip` | Shown |
  | --- | --- | --- |
  | the path at both; a folder at both | `present` / `present` | nothing |
  | deleted at the tip; renamed at the tip | `present` / `pathMissing` | stale |
  | the commit gone (CO-REB), the path at the tip | `commitMissing` / `present` | the separate warning, not stale |
  | the commit gone, and the path gone | `commitMissing` / `pathMissing` | stale, with the warning |
  | never at the commit (acknowledged with no base), but at the tip | `pathMissing` / `present` | not stale |

- Expect: as the table.
- Runs: [I] needs git.

**T-M2-89 The symbol's state, every case**
- Verifies: ST6, ST5, AG-M2-12, Fable's ruling of 19 Dec, M2-A8 (fourth bullet).

  | The ref, with a symbol unless it says otherwise | `check_project` | `check_node` | Stale then |
  | --- | --- | --- | --- |
  | no symbol | `none` | `none` | no |
  | a folder at the tip | `missing` | `missing`, no V2 | yes |
  | the path gone at the tip | `missing` | `missing`, no V2 | yes |
  | the tip `unchecked { noDefaultBranch }` | `unchecked { noDefaultBranch }` | the same, no V2 | no |
  | the path at the tip `unchecked { partialClone }`, or the tip itself `unchecked` because V4 failed | `unchecked` with that cause | the same, no V2 | no |
  | the file changed, the symbol still there | `notCheckedYet` | `present` | no |
  | the file changed, the symbol gone | `notCheckedYet` | `missing` | yes |
  | the file changed, and V2 fails | `notCheckedYet` | `unchecked { gitFailed }` | no |
  | the commit gone, the file and symbol at the tip | `notCheckedYet` | `present` | no |
  | no branch, the commit and file there | `notCheckedYet` (TQ8) | V2 at the recorded commit | by its answer |
  | the same ref, after that node check (ST9 holds the answer) | V2's answer, with no V2 | the same, no V2 | by its answer |
  | no branch, the path gone at the commit | `missing` | `missing`, no V2 | yes |
  | no branch, the commit gone | `unchecked { commitMissing }` | the same, no V2 | no |

- Expect: as the table. The last row has `atCommit: commitMissing`, `atTip: none`, no `tip`, and only A11's "recorded commit not in this checkout" warning.
- Runs: [I] + [U] needs git.

**T-M2-90 An unchanged file needs no search**
- Verifies: ST5 (second bullet), M2-P1 (a), DF9, M2-A8 (third bullet).
- Rows: the tip moved and the file kept its blob id; the file changed and changed back; a ref stored by an acknowledge with no `last`, whose symbol was never in the file, with the file unchanged at the tip (TQ9, accepted as a display only); the commit gone, so there is no blob to compare.
- Expect: for the first three, `symbol: present` from `check_project` and `check_node` alike, with no V2 call. For the last, `notCheckedYet` and one V2 in the node check.
- Runs: [U].

**T-M2-91 When one of the calls fails**
- Verifies: ST6 ("If V4 fails"), GR4, M2-A8 (fourth bullet).
- Rows through FR: V4 exits 128; V4 times out; V7 exits 128; V7 times out; V3 exits 128; the last V1 fails.
- Expect: with V4 failing, refs whose branch exists have `atTip: unchecked` with V4's cause, and the same cause on their symbol; refs whose branch is gone use the default tip; refs with no branch are unaffected; `atCommit` is right for all. With V7 failing, refs on branches it was asked about have `atTip: unchecked { gitFailed }`, such an `origin/HEAD` counts as not found, and the others are answered. With V3 failing, the default is `main`. With the last V1 failing, every ref is `unchecked { gitFailed }`. The result always has one `RefState` per ref.
- Runs: [U].

**T-M2-92 Staleness is only ever a warning**
- Verifies: ST1, NV4, OUT3, Q11 (a), M2-A8 (last bullet).
- Steps: make a stored ref stale, its commit gone and its symbol missing, in turn; render the node's open output and the root entries before and after; write an edit to the node; run the start check.
- Expect: the rendered bytes are identical; the edit passes; the start check passes. No `Problem` holds a `RefState`, and no function that renders takes one.
- Runs: [U].

**T-M2-93 A node check searches, at most ten times**
- Verifies: ST5 (first bullet), P-K3, NV3, M2-A9.
- Steps: `check_node` on a node with 10 refs whose files all changed; then `check_project` on the same project.
- Expect: 10 `grep` calls, each for one ref of that node at its tip's id; none for other nodes; none in the project check.
- Runs: [U].

**T-M2-94 The symbol cache**
- Verifies: ST9, AG-M2-8, GR6, M2-A9 (second bullet).

  | After T-M2-93 | New `grep` calls |
  | --- | --- |
  | the same node check again | 0 |
  | the tip moved, the files unchanged | 0 |
  | one file changed | 1 |
  | the same blob and symbol in PB | 1 |
  | another symbol in the same blob | 1 |
  | a write that adds a ref to a blob and symbol already searched | 0 |

- Expect: as the table, for symbols that were found and for symbols that weren't. Every check still asks V1 again: with the recorded commit pruned meanwhile, the answer is `commitMissing` at once.
- Rows for what is never kept: a timeout, a cancel, exit 1 with stderr, exit 128. Each is searched again next time.
- Runs: [U].

**T-M2-95 The cache's size**
- Verifies: ST9 (50,000 entries).
- Steps: with FR, fill 50,000 distinct entries and ask for the first again; add one more and ask for the first again.
- Expect: a hit; then, after the 50,001st, a fresh search: the cache was emptied, and it never holds more than 50,000.
- Runs: [U].

**T-M2-96 One check at a time for a project**
- Verifies: ST7, AG-M2-10, M2-A9 (third bullet).
- Steps, with FR held open: two requests for PA at memory commit M1; a third for PA at M2; one for PB at M1; a `check_node` for PA at M1.
- Expect: the first two share one run and get equal answers. The third starts only after that run ends, and gets its own. PB's runs at once. The node check waits its turn and never takes the project check's answer.
- Runs: [U].

**T-M2-97 Cancelling a shared check**
- Verifies: ST7 (last two sentences).
- Steps: two waiters on one run: cancel the first; then, on a new run, cancel both; then cancel a request that is still waiting its turn.
- Expect: the second waiter gets its full answer. With both gone, FR sees the call cancelled, and a later request starts a fresh run. The one still waiting ends without starting a process.
- Runs: [U].

**T-M2-98 The time limits of a check**
- Verifies: ST8, M2-A9 (last bullet).
- Steps, with FR in real time: the project check with the first V1 hanging; with V3, V1 and V4 at 6 s each and the last V1 hanging; the node check with every V2 at 3 s and the other calls instant; a project check whose git ignores its limit; and a node check that waits behind it.
- Expect: the second run's last call is given 2 s, and no project check passes 20 s. The node check answers three symbols, gives the fourth call 1 s and ends at 10 s. Refs without an answer are `unchecked { timedOut }`; answers already in hand are kept. The last two return at most 1 second past their own bounds, which count from the request, waiting included. The next request tries again.
- Runs: [U].

**T-M2-99 5,000 references** **heavy**
- Verifies: ST8 (target and bound), M2-A9, T5.
- Steps: a real repo with 5,000 files and 5,000 refs on one branch; `check_project` three times.
- Expect: the best is within 10 seconds. The time is reported against the 3-second target, since the fixture's newest commit isn't packed.
- Runs: [I] needs git.

**T-M2-100 When checks run**
- Verifies: ST7 (first list), A11, NV4.
- [S] Expect nothing in `svapna-memory` to call `check_project` or `check_node`, no timer to start one, and M1's own operations, the start path (K) among them, to name neither the resolver nor Checkout mode.
- [R] The M4 spec serves them only on the app's request, after the first paint.
- Runs: [S] + [R].

---

## The rendered text (OUT), PR1

**T-M2-101 Shared golden files**
- Verifies: OUT1, OUT2, OUT3, S-1, S-9, M2-A10 (first sentence), M3 RS5, MO3.
- [U] The golden files of M3-A1 and M3-A10: entry lines; a full node (refs with and without symbol and branch, `open` and `conflicts` targets, a body of several lines); a bare node with no refs, links or body. `render_entries` and `render_open` equal them byte for byte, and ORC agrees.
- Expect in them: the opening `<memory-node id=".." kind=".." scope="..">` with `scope` as `user` or `project`; sections in M3's order, with an empty one left out; a ref as `- <path> | symbol: .. | branch: .. | commit: <12 hex>`, absent parts left out; the body without its last LF; no LF after `</memory-node>`.
- [S] M2's and M3's tests read the same files, not copies.
- Runs: [U] + [S].

**T-M2-102 `render_entry` and `render_entries` are one text**
- Verifies: OUT2, I3a, M3-Q7, M2-A10 (the `render_entry` sentence), NV8.
- [U] `render_entry` of a node is `- <id>: <title> | <summary> | open when: <openWhen>` and LF. With empty fields, given straight to it, the line is 30 bytes. It takes only the node and no view.
- [P] For random trees and id lists, `render_entries(view, ids)` equals `render_entry` of each target in the view, joined, in the order of `ids`. An id that isn't in the view adds nothing. An empty list gives an empty text. The length of a root's entries equals what SZ6 measures.
- Expect: both hold, with every escape of T-M2-103 in the fields too.
- Runs: [U] + [P].

**T-M2-103 Stored text can't close the block**
- Verifies: OUT1, M3 DS2, A12, M2-A10 (third sentence).
- Rows, in a title, summary, hint, body, ref path, symbol and branch, and in a linked node's fields: `</memory-node>`; `</memory-root>`; `<memory-node id="x">`; `&lt;`; `\u003c`.
- Expect: `<`, `>` and `&` come out as `\u003c`, `\u003e` and `\u0026`; a backslash stays. The output holds exactly one `<memory-node ` and one `</memory-node>`, both svapna's. A body line `Open next:` stays as written, after `Body:`.
- [P] For random nodes, the only `<` and `>` in the output are svapna's own two tags.
- Runs: [U] + [P].

**T-M2-104 Characters a checked file can't hold are escaped anyway**
- Verifies: OUT1, M3 DS2, DS3, S-4.
- Setup: nodes given straight to the renderer, never through the checker.

  | In the text | Rendered |
  | --- | --- |
  | U+202E; U+0007; U+0085; U+200B; a tab in a body | `\u202e`; `\u0007`; `\u0085`; `\u200b`; `\u0009` |
  | LF in a title; LF in a body | `\u000a`; kept |
  | U+00AD; `a` U+180D; U+1820 U+180D | `\u00ad`; `a\u180d`; kept |
  | U+E0041; U+10FFFF | `\udb40\udc41`; `\udbff\udfff` |
  | `a` U+200D; `é` U+200D | `a\u200d`; kept |
  | `é` U+200D U+200D | the first kept, the second `\u200d` |
  | `葛` U+E0100; `a` U+E0100 | kept; `a\udb40\udd00` |

- Expect: as the table. Every bad character is escaped, not only the first. A title is always one line.
- [U] `escape_line` gives the same text as a title rendered from the same string.
- [P] For any string, `escape_line`'s result has no control, bidi or tag character and no `<`, `>` or `&`.
- Runs: [U] + [P].

**T-M2-105 What never appears**
- Verifies: OUT3, R7, Q11 (a), M3 MO3, M2-A10 (fourth sentence).
- Steps: render a dream node with five evidence items, `pinned` and `protected` set, dates and a stale ref, each text field marked.
- Expect: no snippet, hash, source, evidence date, project id, author, `model`, `dreamLogic`, created or updated date, or flag, and no staleness mark. The commit shows 12 characters only.
- Runs: [U].

**T-M2-106 The conflicts list**
- Verifies: OUT4, A3, AG-M2-6, M3 MO4, M2-A10 (last sentence).
- Setup: a user node U1 with `conflicts` to U3 and U2, in that order. It is named by `conflicts` from U2, U4, PA's N2 and N1, PB's N3 and a PA bench file.
- Expect: in PA's view, U3, then U2, then N1, N2 and U4 in id order, each once. In PB's view, U3, U2, then N3 and U4, with nothing from PA. With no project, U3, U2 and U4. The bench file is in none. Nothing hints at what was left out: PA's output is byte-identical with PB's link present and absent.
- Runs: [U].

**T-M2-107 The view**
- Verifies: OUT5, S-3, I3b, I3f, M3 MN4.
- [U] `build(tree, PA)` reads no content under PB, `bench/` or `tombstones/` (TV's log). A PB node, a bench id and a tombstoned id can't be rendered through it. `build(tree, none)` sees the user scope alone.
- [U] A read that fails while building gives an error and no view. The next build starts afresh.
- Expect also: in every tree the checker accepted, each link target of a visible node is in the view.
- Runs: [U].

**T-M2-108 The token estimate**
- Verifies: I3d, P1.3 V12.
- Rows: 0, 1, 3, 4, 1800, 3600, 6000, 6001 bytes.
- Expect: 0, 1, 1, 2, 600, 1200, 2000, 2001.
- Runs: [U].

---

## Interfaces, records and must nots

**T-M2-109 Crate shape and purity**
- Verifies: I1, I2, Q26, A17, NV2, NV7.
- [S] Expect from `cargo metadata` that `svapna-memory` doesn't depend on `svapna-agent`, directly or through another crate. The checker, text and render modules use no process, file, network or clock API. Only the resolver uses the runner's Checkout mode, and only with `global_config: Off`.
- [S] No source in `svapna-memory` joins a code ref's path to a folder.
- [U] The types of I1 and I2 are public, and `MemoryChecker` goes into M1's `MemoryRepo::open` as its hook.
- Runs: [S] + [U].

**T-M2-110 Diagnostics**
- Verifies: D, NV5, M2-A5 (the sentence on diagnostics).
- Steps: a failed check with eight different problems, secrets among them; a check that passes; a project check with five `unchecked` refs of two causes; SNAP of the home around each.
- Expect: one line for the failed check, with codes, counts and ids. None for the pass. One line for the project check: refs, processes, time, and unchecked by cause. NT holds. M2 writes nothing else to disk, and no chat, task or state record.
- Runs: [U].

**T-M2-111 Through M1, end to end** **heavy**
- Verifies: M2-A11, CK1, CK4, CK5, NV1, NV6, TQ2, TQ3.
- [I] M1's write, acknowledge, probe and start cases run with M2's hook in place of the stub, over fixtures M2 accepts. Those that test what M1 alone allows keep the stub (TQ2): every case on `N-FULL` (a tab in its title), T-M1-53 (nodes M2 refuses), T-M1-30 (a tombstone with no node) and T-M1-56 (a tombstone removed with no node). `MR-5000` is 10 projects of 480 nodes and 200 user nodes, each node reachable from its root.
  - **How it runs.** `m1_write` and `m1_outside` have M2's checker behind M1's own spy hook (`m1_write/own.rs`), and so does the stand-in `m1_cut`; the cases run once. `Hook::stub()` leaves the checker out. Their fixture is MR-3M, which is MR-3 as M2 accepts it: the roots open every node, `N-FULL` has no tab, no link to a tombstone and no other project's evidence, and `TS-1` has no tab. Nodes a case only needs to add go on the bench, where no root has to open them.
  - **What else keeps the stub:** T-M1-176 (nodes of 65,000 bytes), T-M1-178's empty tree (every root gone), T-M1-110 (its relink leaves an orphan, and its golden ids stay as they are) and T-M1-100's write of one Remove alone (the id vanishes).
- [I] A spy around the hook sees one call per start check and per pending probe, over the whole tree, with no base, no values and no refs (CK1, T-M1-123). At an acknowledge with a file that fails to parse, it sees one call whose `TreeView` lists that path with no record (CK4, T-M1-131).
- [I] The whole life of one node with the real hook: create with the first root; edit; relink under a new `index` node; delete with inbound links in two scopes; restore; a cut write finished at the next start; an outside commit with an orphan, held, refused and reverted; an edit that adds a code ref, refused without results and stored with them; a restart after a variable's value now matches a stored body.
- Expect: each ends as M1 and this spec say, and the last start is `ok`.
- Runs: [I] needs git.

---

## Count

111 cases, T-M2-01 to T-M2-111. With PR1: 01 to 60 and 101 to 111. With PR2: 61 to 100, and the parts of 05, 08, 110 and 111 that need code-ref results. [P]: 10, and parts of 02, 18, 34, 39, 42, 48, 56, 75, 102, 103, 104. [S]: parts of 13, 45, 53, 60, 100, 101, 109. [R]: parts of 13, 100. Heavy: 99, 111. Pending: none.

## Coverage map (spec rule to cases)

| Rule | Cases |
| --- | --- |
| CK1 | 05, 111 |
| CK2 | 02, 03, 04, 19, 21, 22, 33, 40, PU |
| CK3 | 06 |
| CK4 | 07, 111 |
| CK5 | 08, 66, 111 |
| CK6 | 08, 21, 26, 59, 66 |
| CK7 | 09, 10 |
| CK8 | 11 |
| CK9 | 12 |
| CK10 | 13 |
| LK1 | 14, 04, 09 |
| LK2 | 15, 16, 27 |
| LK3 | 16 |
| LK4 | 17 |
| LK5 | 18, 19, 27 |
| LK6 | 20, 04, 27 |
| LK7 | 21 |
| LK8 | 22, 23, 27 |
| LK9 | 07, 24, 25, 26, 27 |
| LK10 | 28, 46 |
| SZ1 | 29, 30 |
| SZ2 | 31 |
| SZ3 | 32 |
| SZ4 | 33 |
| SZ5 | 34, 35, 36, 09 |
| SZ6 | 37, 09, 102 |
| SZ7 | 38 |
| TX1 | 39, 40, 41, 43 |
| TX2 | 41, 42 |
| TX3 | 41, 43 |
| TX4 (tab refused) | 44 |
| TX5 | 40 |
| TX6 | 45 |
| SC1, SC2, SC3, SC4, SC5 | 46 |
| SE1 | 47, 52 |
| SE2 | 49, 08 |
| SE3 | 47, 48, 49 (building the list is M4's) |
| SE4 | 51 |
| SE5 | 54 |
| SE6 | 49, 08, 51 |
| SE7 | 53 |
| SE8 | 54 |
| CR1 | 55, 63 |
| CR2 | 56, 59, 60 |
| CR3 | 57 |
| CR4 | 58 |
| CR5 | 61, 62, 63, 64, 65, 66 |
| CR6 | 61, 63, 67 |
| CR7 | 64, 65 |
| GR1 | 68, 71, GK, RO |
| GR2 | 72, 65 |
| GR3 | 72, 77 |
| GR4 | 68, 69, 75, 79, 80, GV |
| GR5 | 73, 74, 75 |
| GR6 | 73, 76, 82, 83, 94 |
| GR7 | 76, 77 |
| GR8 | 78, 79 |
| GR9 | 81, 69, 73 |
| GR10 | 67, NL |
| GR11 | 70, 63 |
| ST1 | 92, 05 |
| ST2 | 85, 87 |
| ST3 | 86 |
| ST4 | 87 |
| ST5 | 89, 90, 93 |
| ST6 | 88, 89, 86, 91 |
| ST7 | 96, 97, 100 |
| ST8 | 98, 99 |
| ST9 | 94, 95, 83 |
| OUT1 | 101, 103, 104 |
| OUT2 | 101, 102, 37 |
| OUT3 | 101, 105, 34 |
| OUT4 | 106, 36 |
| OUT5 | 107 |
| I1, I2 | 109, 11 (`header`), and every case through the API |
| I3 | I3a 101, 102; I3b 107; I3c 37; I3d 108; I3e 45, 104; I3f 107 |
| I4 | 60 |
| Errors | 02, 12, 52, 62, 84 |
| D | 110, 53, 84, NT |
| NV1 | 05, 50 |
| NV2 | 109, 67, 68, PU, GV, NL |
| NV3 | 87, 93 |
| NV4 | 92, 100 |
| NV5 | 52, 53, 47, 110, NT |
| NV6 | 08, 49, 59, 62, 64, 13 |
| NV7 | 56, 109, RO |
| NV8 | 34, 45, 102 |
| M2-A1 | 01, 02, 03, 10, and the table cases 14 to 60 |
| M2-A2 | 15, 18, 22 to 27, 07 |
| M2-A3 | 29 to 38 |
| M2-A4 | 39 to 44 |
| M2-A5 | 47 to 53, 63, 110 |
| M2-A6 | 56, 57, 59, 60, 62, 64 to 66, 69, 70, 73, 74, 77, 79, 80 |
| M2-A7 | 71, 68 |
| M2-A8 | 85, 86, 88 to 92 |
| M2-A9 | 87, 93, 94, 96 to 99, 82, 11 |
| M2-A10 | 101, 102, 103, 105, 106 |
| M2-A11 | 111 |
| Reviewer items | M2-2 79, 75; M2-3 70; M2-4 59; M2-5 13; M2-6 39, 44; M2-7 77; M2-9 10; M2-10 84, 76; S-1 101; S-2 37; S-3 107; S-4 45, 104; S-5 12; M3-Q7 102; AG-M2-1 52; AG-M2-2 42, 43; AG-M2-3 11; AG-M2-4 69; AG-M2-6 106; AG-M2-7 22 to 26; AG-M2-8 94; AG-M2-10 82, 96, 97; AG-M2-11 74, 77; AG-M2-12 89; AG-M2-13 78; AG-M2-14 51; AG-M2-15 16, 19, 07, 61, 60, 04, 43, 15, 37 |
| Test-agent rulings | TQ1 39, 40, 41, 43, 104; TQ2 111; TQ3 07, 111; TQ4 16; TQ5 23; TQ6 63; TQ7 02, 03, 19, 21, 22, 33, 46; TQ8 89; TQ9 90; TQ10 47, 48; TQ11 52; TQ12 82; TQ13 80; TQ14 79; TQ15 70; TQ16 86; TQ17 57, 79; TQ18 75, 78; TQ19 63; TQ20 42, 43; TQ21 75; TQ22 47 |
| Paril's answer | M2-P1 (a) 62, 65, 90 |
| M0-K facts | K2.4 71; T5 87, 99 |

Not covered here, by design: parsing, storage and the lock (M1); the slot, the tools and their fixed answers (M3); building change sets, the redaction list and GR2's value, the protocol, wording and badges (M4, M5); redacting evidence and the rules V2.5 replaces.

## Rulings on this document's questions

Fable, 19 Dec 2026, with TQ20 to TQ22 settled after that file was written; Paril may veto any of them. "Changed" means the default these cases first tested was replaced.

| TQ | Ruling | Cases |
| --- | --- | --- |
| TQ1 | **Changed.** The remaining invisible characters are refused. A Mongolian selector passes only singly, directly after a character in U+1800 to U+18AF (TX1). | 39, 40, 41, 43, 104 |
| TQ2 | M1's cases run with M2's hook on fixtures M2 accepts. The four kinds that test what M1 alone allows keep the stub (M2-A11). | 111 |
| TQ3 | The candidate `TreeView` lists a failed file's path with no record (CK4), and one call checks one whole tree (CK1). | 07, 111 |
| TQ4 | **Changed.** M1 parses `to = "root"`, and a root's link to itself is `linkToRoot` only (LK3). | 16 |
| TQ5 | **Changed.** `idMoved` is the only problem for its id (LK8). | 23 |
| TQ6 | A new ref that fails CR1 to CR4, TX or SZ gets only that problem (CR5). | 63 |
| TQ7 | Header key order, then the index from 0; one `secret` per field and name; a missing file's own path, the scope's folder for a scope count, an empty path for `moreProblems` (CK2). | 02, 03, 19, 21, 22, 33, 46 |
| TQ8 | With no branch, the symbol is `notCheckedYet` in the project check unless ST9 holds an answer; the node check searches at the recorded commit (ST5). | 89 |
| TQ9 | Accepted: after an acknowledge with no `last`, the shortcut can show a symbol that was never checked as present. | 90 |
| TQ10 | **Changed.** Values are searched in the decoded free strings, the hex fields, evidence `project` ids and the body. Key names, closed values, dates and node ids aren't searched (SE3, SE4). TQ22 narrows the `project` part. | 47, 48 |
| TQ11 | **Changed.** With no values, every problem leaves out `title` (Errors). | 52 |
| TQ12 | One deadline, 30 seconds from the first call, is passed to every project's call of a write (GR6). | 82 |
| TQ13 | The scripted runner stays, and a real case is added: `a` deleted, with a merged `a/b`. | 80 |
| TQ14 | **Changed.** Names git prints also pass `check_text(name, Line)` (GR4). | 79 |
| TQ15 | GR11 runs CR2's form rules, not `secretRefPath`. | 70 |
| TQ16 | A branch whose tip isn't a commit in this checkout counts as deleted (ST3). | 86 |
| TQ17 | White space in a branch name is Unicode's (CR3). | 57, 79 |
| TQ18 | V6's answer is 40 or 64 lowercase hex characters; a commit's id in V1's answers equals the one asked for (GR4, GR5). | 75, 78 |
| TQ19 | **Changed.** `new_refs` leaves out a ref whose `path`, `symbol` or `branch` holds a redaction value or a private-key marker, so it never reaches git (CR6). | 63 |
| TQ20 | The Mongolian selectors count as variation selectors in TX2 and TX3, so no joiner and no other selector may follow one. | 42, 43 |
| TQ21 | A malformed id on a V1 answer line makes the refs that line answers `Unchecked { gitFailed }` (GR4). | 75 |
| TQ22 | An evidence `project` isn't searched when it is the id of a project folder in the tree (SE3). | 47 |
