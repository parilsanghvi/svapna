# i304 choosing in place when a bring-back clashes: test cases (written from the spec, before any code)

Test agent, 24 Dec 2026. Source: [i304-bring-back-choices.md](i304-bring-back-choices.md) as approved on 24 Dec. Also used: the parts it amends in [P2.8](p2.8-bring-back.md), [P2.2](p2.2-workspace.md) and [O6](o6-review-floor.md), the existing cases in [p2.8-bring-back-tests.md](p2.8-bring-back-tests.md), and the existing test files. No product code was read.

Revision 2, the same day: the answers to the sixteen questions (U1 to U16) are worked in; they are listed near the end under "Questions and answers". The last section lists the existing cases and tests that change.

## Where a case runs

- **[A]** agent crate integration test: real git, a checkout, a chat's private copy, the library called directly.
- **[D]** daemon test over the pipe, with the stand-in model.
- **[P]** protocol crate test of the wire shapes.
- **[C]** app component test on the mocked daemon.
- **[T]** app store or copy test, no screen.
- **[B]** browser state in the preview page, opened by the browser checks.

A row that needs a symbolic link or an 8.3 name tries first, and prints `SKIPPED` with the reason when the PC can't make one. Junctions, hard links and file locks need no privilege. No timing is asserted anywhere.

## Fixtures

- **R**, **CO**, **OUT**, **T1 to T3**, **SNAPGIT**, **SNAPWT(\*)**, **FORM**, **NOWRITE**, **BROUGHT**, the spy git and its hooks: as in P2.8's cases. **R-CRLF** is R with `core.autocrlf=true` and CRLF files.
- **PC** = the private copy. **SH** = svapna home.
- **MINE(p)** = the user's bytes at `p`; **mine(p)** = `git hash-object --path=p` of them in CO, never written. **THEIRS(p)** and **theirs(p)** = the task's bytes and blob. Both hashes are worked out by the test, not taken from svapna.
- **MIX**, the change most cases use. T1 closes done after the user's side is in place (made while T1 is open, or the catch-up takes it in):

| Path | svapna | The user | Result |
| --- | --- | --- | --- |
| `src/a.txt` | edits | nothing | written |
| `src/b.txt` | edits | edited it differently | clash, `changed` |
| `src/c.txt` | deletes | edited it | clash, `changed`, `theirs` null |
| `src/new.txt` | adds | has another file there | clash, `exists` |
| `sub/d.txt` | edits | deleted it | clash, `deleted`, `mine` null |
| `README.md` | edits | made the same edit | done |
| `img/logo.png` | deletes | deleted it too | done |

  So `total` is 7 and `others` is 1.
- **PRESS(choices)** = Bring back now with `choices`; **ALL(keep)** = a choice for every clash of the last held record, with its hashes; **PRESS()** = with none.
- **CLASH(ids, list, total, others)**: the last `bringBackHeld` record and `taskBringBackHeld` event have reason `clash`, exactly these clashes in path order, `total` and `others`; the call answers `{ taskIds, broughtBack: false, reason: "clash" }`; NOWRITE; PC is untouched (branch, both indexes, working tree, refs); no backup folder is left.
- **KEPT(base, on, paths)**: `base` is a commit whose only parent is `on`, titled `svapna kept`, with the trailers `svapna-kept: true` and `svapna-chat: <id>` and no `svapna-task`. Its tree equals `on`'s but for `paths`, each holding blob `mine`, or absent when `mine` is null. `svapna/<short>` and `HEAD` are at it, `git status` in PC is clean by PC's own index and by svapna's, PC's files match its tree, and no ref but the branch exists.
- **AGREE**: every path of the change has the same blob in CO (cleaned with CO's settings) and in PC's tree, but for K6's files.
- **MARK** = a line unique to the test, built at run time. **NOLEAK(MARK, where)** = MARK is in no object of PC (every object listed and unpacked, unreachable ones too), nor in PC's files, and in none of the named parts of SH: `records` (`tasks.jsonl`, `messages.jsonl`), `logs`, `backups`, `staging`, `all`.
- **SAFE(p)** = MINE(p) byte for byte is in CO, in the backup folder, or in its `current\`.

---

## Already the same (S)

**T-i304-01 A file that is already the same is done** [A] (S1, S3, C1, acceptance 2)
- Setup: T1 edits `src/a.txt` and `src/b.txt`, adds `src/new.txt`, deletes `src/c.txt`, edits `img/logo.png` (binary).
- Rows: the user has made, before the close, exactly the same: a. edit of `src/b.txt`. b. `src/new.txt`. c. deletion of `src/c.txt`. d. `img/logo.png`. e. a to d together. f. an empty `src/new.txt`, which T1 also adds empty.
- Action: the automatic bring-back.
- Expected: brought back with no stop. `paths` and `hashes` hold every path, done ones too (a deleted one with a null hash). The done files keep bytes and last-write time, have no backup, and are in no patch given to `git apply` (spy). `src/a.txt` is written as usual.

**T-i304-02 Line endings never make a file look different** [A] (S1, acceptance 2)
- Rows: a. R-CRLF, the user's same edit in CRLF. b. R-CRLF, the user's same edit saved with LF. c. `.gitattributes` with `*.txt eol=crlf` and `autocrlf=false`. d. an added file, CRLF in CO. e. control: `autocrlf=false`, no attributes, the user's file CRLF and the task's LF.
- Expected: a to d: done, and the file's bytes and line endings aren't touched. e: a clash, since git itself sees a difference.

**T-i304-03 Everything already the same** [A] (S3)
- Setup: T1's three paths are all done; one row by the automatic bring-back, one by a press after an earlier hold.
- Expected: no `git apply`, no backup folder, `broughtBack` with all paths and hashes and neither `bringBackStarted` nor `nothingWritten`. A second press finds nothing to bring back, and deleting the chat removes PC.

**T-i304-04 The guards still run on a done path** [A] (S2, C3)
- Setup: the user's side already equals T1's change, so without the guard the path would be done.
- Rows: a. the path is under a junction to OUT: `link`. b. `.husky/pre-commit`: `riskyPath` until the click. c. CO's file is `README.MD` for the change's `README.md`: `pathConflict`. d. CO is mid-merge: `checkoutNotReady`. e. the change also adds a symlink: `unsupportedChange`.
- Expected: held with that reason, NOWRITE, no `clashes`. OUT is not read into a backup. Control: a done file with a second hard link is still done, and neither link is touched.

**T-i304-05 A done file is left alone by the restore and the repair** [A] (S1, W2, W5)
- Setup: T1 edits `src/a.txt` and `src/b.txt`; `src/b.txt` is done.
- Rows: a. `git apply` is made to fail, and the user edits `src/b.txt` during it. b. crash image: started, `src/a.txt` not written, then the user edits `src/b.txt`. c. crash image: `src/a.txt` written, then the user edits `src/b.txt`.
- Expected: `src/b.txt` keeps the user's newest bytes in every row, and no saved copy of it is made. a: held `applyFailed`. b: `src/a.txt` as before, held `interrupted`. c: finished as brought back.

## Clashes (C)

**T-i304-06 Every clash is found in one pass** [A] (C1, C2)
- Setup: MIX. Rows: the automatic bring-back; a press on an abandoned task's change.
- Expected: CLASH([T1], the four clashes with their kinds and hashes, 7, 1). `paths` lists the four. The words `changedSince` and `addedExists` are nowhere in the new record. No record or event holds a line of either version's content.

**T-i304-07 Old holds stay readable** [D] (C1, Wire)
- Setup: a home written before this change: `bringBackHeld` with `changedSince`, and another chat's with `addedExists`, each with its event and none of the new fields; the cause is still there.
- Action: start the daemon, open the chats, then press with no choices.
- Expected: the events are replayed exactly as stored, and the start adds and changes nothing. The press answers `clash`, and that hold is stored (another reason). A second press stores nothing.

**T-i304-08 Names that differ only in case, and files against folders** [A] (C3)
- Rows (CO against the change): a. `src/NEW.TXT` against `src/new.txt`. b. `Readme.md`, which T1 edits as `README.md`. c. the file `tools` where the change adds `tools/x.txt`. d. the folder `src/new.txt/` with a file in it. e. the same folder, empty. f. 8.3: a file whose short name is the added name.
- Expected: `pathConflict` naming the path (the sentence is the app's, 55), no `clashes`, NOWRITE, nothing in the folder or file changed. <path> is the change's own path, in every row. After the user renames it, a press brings the change back. In each row a second, ordinary clash is in the change too and isn't offered.
- Control: CO has the folder `Docs/` and the change adds `docs/x.md`. Only a file's own name counts, so it is brought back, and the folder keeps its name.

**T-i304-09 Hard links and online-only files** [A] (C3)
- Rows: a. a clashing file is also linked from OUT. b. a clashing file has the online-only mark. c. `src/a.txt`, as svapna last saw it, is also linked from OUT. d. `src/a.txt`, as svapna last saw it, has the online-only mark.
- Expected: a, b: `pathConflict` naming the path, with why in the detail (the sentence is the app's, 55), NOWRITE; a press with a choice for the path changes nothing. c, d: brought back as today; in c the link in OUT keeps its bytes.

**T-i304-10 The change swaps a file and a folder** [A] (C3)
- Rows: a. svapna replaces the file `src/b.txt` with `src/b.txt/one.txt` and `src/b.txt/two.txt`, nothing touched by the user. b. the reverse, a folder of two files into one file. c. a, with the user's edit of `src/b.txt`. d. b, with one of the two files edited. e. b, with an extra untracked file of the user's in the folder. f. a, and the user made the same swap. g. a with a forced write failure at the last path. h. a beside an unrelated clash, chosen "Use svapna's".
- Expected: a, b, f, h: brought back; every file is right. c, d, e: `pathConflict`, nothing changed, the extra file still there. g: the file `src/b.txt` is back with its bytes, no folder left.

**T-i304-11 No choice while another reason holds** [A] (C3, S2, P1)
- Setup: MIX plus one of: a junction on a touched folder, a symlink in the change, a merge going on, a case conflict, a clashing file locked by another program, an ordinary file of the change locked the same way.
- Action: the automatic bring-back, then a press with right choices for all four clashes.
- Expected: both held with that other reason, no `clashes`, NOWRITE, nothing backed up. The locked rows are `checkoutNotReady` with the path in `paths` and the detail "svapna can't read <path>, maybe because another program has it open". After the user fixes the cause, a press with none gives CLASH, and the same choices then work.

**T-i304-12 The same clash is stored once, a changed one again** [A] (C4, R1.1)
- Setup: MIX held.
- Rows, each then pressed twice with no choices: a. nothing changed. b. the user edits `src/b.txt` again, so only `mine` differs. c. the user makes `src/a.txt` the same as svapna's, so only `others` differs (0). d. only the last-write time of `src/b.txt` moves. e. b, then `src/b.txt` back to its earlier bytes.
- Expected: a, d: no new record and no event. b, c: one new record and event with the new values, the second press adds nothing. e: stored again. Every press answers `clash`.

## The press (P)

**T-i304-13 The 10 December case** [D] (acceptance 1, C2, P1, V1, K1, K2, K5)
- Setup: R with a `package-lock.json` the user has and one the task adds, different. T1 closes done and is held `clash`, `exists`.
- Rows: "Keep mine" and "Use svapna's", each with LF files and with CRLF in R-CRLF.
- Action: press with the choice. Then T2 edits `package-lock.json` in the chat and closes done.
- Expected: keep: CO's file is MINE, T2 starts from the user's version. svapna's: CO's file is FORM of the task's, and MINE is in the backup folder. T1 counts as brought back, the answer is `broughtBack: true`, and one `taskBroughtBack` is sent. T2 is brought back by itself with no clash, and its diff holds only T2's edit.
- Row install: the chat's install step wrote its own `package-lock.json`, T1 edits that, and the user's is the old one. The clash is `changed`; keep ends with the user's file in PC, svapna's with T1's in CO; the install's other changes never reach CO.

**T-i304-14 Every clash needs a choice** [A] (P1, P5)
- Setup: MIX held. Rows: PRESS(); three of four choices; an empty list; a choice for `src/a.txt` only, which has no clash.
- Expected: CLASH with all four again. Nothing is written for the choices that were given, no backup is left, and the hold is stored once.

**T-i304-15 A stale choice is never used** [A] (P2, acceptance 3)
- Setup: MIX held; then the row's change; then the press with the choices made before.

| Row | Between the look and the press | Expected |
| --- | --- | --- |
| a | the user edits `src/b.txt` again | CLASH with the new `mine` |
| b | the user deletes `src/b.txt` | CLASH, now `deleted`, `mine` null |
| c | T2 edits `src/b.txt` too and closes done | CLASH([T1, T2]) with the new `theirs` |
| d | the user edits `src/a.txt`, which had no clash | CLASH with five |
| e | the user creates `sub/d.txt`, which was deleted | CLASH, now `changed` |
| f | the user makes `src/b.txt` the same as svapna's | brought back; that choice is ignored: the file is neither in `kept` nor in `replaced`, and has no backup |
| g | only the last-write time moves | brought back as chosen |
| h | the user puts `src/b.txt` back as svapna last saw it | CLASH; it is still a row, `changed`, with the new `mine` |
| h2 | the user removes their `src/new.txt`, so nothing is there, as svapna last saw it | CLASH; still a row, `deleted`, `mine` null |
| i | the choice's own `mine` or `theirs` is wrong, or null for a file that exists | CLASH |

- a to e, h and i: one stale choice stops all of them; no other file is written, kept or backed up, and no commit is made. a runs for "Keep mine" and "Use svapna's". After choosing from the new list, the press works; in h, "Keep mine" then leaves the file as it is and "Use svapna's" writes svapna's.
- In h and h2 the row is there also when it was the only clash, so a stale press never gives an empty list.
- Row j: besides the four, a choice for `src/a.txt`, which has no clash, with the right hashes. "Keep mine": it isn't written, and is in `kept` and in the kept commit. "Use svapna's": written as usual. Row k: the same with a wrong hash: CLASH with five, `src/a.txt` as `changed`.

**T-i304-16 The errors of the press** [D] (P3, K4, Wire)
- Setup: a chat held on a clash. Rows: a. a choice for a path that isn't in the change. b. `..\outside.txt`, an absolute path, `src\b.txt` with a backslash, `SRC/B.TXT`. c. the same path twice, with the same choice and with different ones. d. a word other than `mine` or `svapna`, or no `path`. e. c while a run is going; c in a read-only chat; c with nothing to bring back.
- Expected: a to c: -32602 with `data.reason` `badChoice`. d: refused as malformed. e: `chatBusy`, `readOnly`, `noTaskToBringBack`. In every row nothing is stored or sent, NOWRITE, PC unchanged, and no path from the request is opened.

**T-i304-17 The review card comes first** [D] (P4, O6 U5, A4)
- Setup: T1 edits `src/app.rs` at floor `auto` and is held on a clash. The user then makes `src/app.rs` a critical path.
- Action: press with "Use svapna's"; answer the card with Bring back; press again with choices.
- Expected: the first press answers the card's id, NOWRITE, no backup, no commit; the card, its event and `tasks.jsonl` hold no choice. The answer is followed by a stored hold on `clash`, also when it repeats the last one, and the card stays answered. The next press shows no second card and brings the task back as chosen.
- Rows: b. the user's file is put back before the answer: brought back by the answer, no choice needed. c. a crash after the answer is stored: the start holds it on `clash` and chooses nothing. d. a bad choice with a card due: `badChoice`, no card stored. e. the press after the answer when another path has become risky: a new card, nothing written.

**T-i304-18 Nothing but the press chooses** [D] (P5, N3)
- Setup: MIX held. Rows: a. T2 closes done by `finish_task`. b. by Mark done. c. two restarts. d. T1 is held, pressed with choices, held as stale; then T2 closes.
- Expected: NOWRITE throughout. T2 is held `earlierNotBroughtBack`. No tool the model is offered takes a choice. Then a press with choices brings T1 and T2 together in one change.

## Use svapna's (V)

**T-i304-19 The user's version is backed up, then replaced** [A] (V1, V5, W4)
- Setup: MIX, ALL(svapna).
- Expected: CO holds FORM of every postimage; `src/c.txt` is gone; `sub/d.txt` is there again. The backup folder holds MINE of `src/b.txt`, `src/c.txt` and `src/new.txt` byte for byte. `broughtBack` has `replaced` with those three and not `sub/d.txt`, `backupDir` with their folder, `backupUntil` 30 days on, no `kept`, no `base`. SNAPGIT unchanged.
- Rows: b. the user's file is empty: it counts and is backed up. c. a binary file. d. the clean-up at 29 days keeps the folder, at 31 days deletes it, kept files' backups with it.

**T-i304-20 What is written is svapna's version, whole** [A] (V2, N1)
- Setup: 40 lines; svapna changed line 3, the user line 30; also a file where the user's version shares no line with it; also R-CRLF. "Use svapna's".
- Expected: the file equals FORM of svapna's version exactly: the user's line isn't merged in, no conflict marker, no `.rej` or `.orig` anywhere. The staging copy's starting file is the change's preimage with CO's line endings, never MINE (spy, looked at when `apply` starts). The patch names only the paths to write, no done or kept one. In R-CRLF the written file is CRLF.

**T-i304-21 Awkward names** [A] (V1, K2, N1)
- Setup: clashes on `a b/c d.txt`, `ünï cødé.md`, `日本.txt`, `-rf.txt`, `--path=x.txt`, `it's.txt`, `'q'.txt`, `[ab].txt` beside an untouched `a.txt`, `%TEMP%.txt`, `!x.txt`, `#y.txt`, and a path whose full name is 300 characters. Half are `changed`, half `exists`.
- Rows: ALL(svapna); ALL(mine).
- Expected: right for each file, as T-i304-19 and KEPT say; the untouched `a.txt` isn't read or written; the paths in records are the plain names.

**T-i304-22 The user edits during the write** [A] (V2, Q2, K1, N1)
- Setup: MIX. The spy's hook makes the edit after the checks and before the files are placed.
- Rows: a. `src/b.txt`, chosen "Use svapna's", is edited. b. `sub/d.txt`, chosen "Use svapna's", is created. c. `src/new.txt`, chosen "Use svapna's", is deleted. d. `src/b.txt`, chosen "Keep mine", is edited.
- Expected: a, b: not replaced; every other path is put back. Held on `clash` with a fresh list when nothing had been placed yet, else `applyFailed`; stored either way, after `bringBackStarted`. The user's newest bytes are in place or in `current\`. c: held, and MINE is in the backup. d: the newest bytes stay in place; the kept commit holds the version that was chosen.
- Row g, during the check: held on version 1 of `src/b.txt`; the user writes version 2, and the press names version 2; right after svapna looked, version 1 is back. The new hold equals the one before it and is stored all the same, with no `bringBackStarted`. A press after that, with nothing changed, repeats the hold and stores nothing. With "Keep mine" and with "Use svapna's".

**T-i304-23 A failed write puts everything back** [A] (V3, R2, Q2, acceptance 6)
- Setup: MIX with one more ordinary path, last in order, that can't be written. Choices: `src/b.txt`, `src/c.txt` and `sub/d.txt` "Use svapna's", `src/new.txt` "Keep mine". `sub` had been deleted with its file.
- Rows: a. the last file is locked by another process. b. `git apply` fails. c. `src/b.txt` is read-only (if svapna can replace such a file, the row expects a right bring-back instead). d. a junction appears at `src` before placing.
- Expected: held `applyFailed`; SNAPWT(\*) as before, read-only marks too; `sub/d.txt` and the folder `sub` are gone again; no temporary file is left. No `current\` copy, since every file held what the check saw. PC is at the task commit, no ref is left, no `broughtBack`. OUT unchanged. After the cause is gone, a press with none gives CLASH and one with the same choices works.

## Keep mine (K)

**T-i304-24 The private copy takes the user's version** [A] (K1, K2, acceptance 1)
- Setup: MIX, ALL(mine).
- Expected: the four files in CO keep bytes and last-write time; `src/a.txt` is written. KEPT(base, T1's commit, the four), where `src/c.txt` is there again and `sub/d.txt` is absent. `broughtBack` has `kept` with the four, `base`, and hashes for written and done paths. The backup folder holds the three kept versions. AGREE.
- Rows: b. an empty file. c. a binary file. d. R-CRLF: the blob is LF and hashes to `mine`, the file in PC is as PC writes it. e. CO's `core.autocrlf` was changed after PC was made: the blob still hashes to `mine`. f. two mine, two svapna's: each as in its own case, in one press.
- Rows g to j, where the user's own repo already has the blob of one kept file and not of the other: g. staged only. h. committed. i. committed and packed. j. h with CRLF, so that the file's bytes differ from the blob. The press works, PC holds both blobs and both files as the user has them, and nothing under the user's `.git` changes, the times of its object files included.
- Row k: h, but the project folder is a linked worktree. P2.8 G1 holds it as `checkoutNotReady` before any choice, with or without choices in the press; nothing is written, and the repo's `.git` is unchanged.

**T-i304-25 The kept commit runs nothing and follows nothing** [A] (K3, P2.2 G1 to G9)
- Setup: before the press, PC holds what an agent could leave. Rows: a. a hook, an `fsmonitor` command and a filter driver in its config, with `.gitattributes` naming the driver. b. a junction to OUT where the kept file's folder was. c. a folder with its own `.git` at the kept path. d. files staged in PC's own index. e. CO's config defines a filter driver that no file uses.
- Expected: KEPT in every row; no planted program ran; OUT unchanged; the junction and the nested repository are gone as themselves; nothing staged by the agent is in the commit; PC's config is svapna's again.
- Row f: `.git` in PC is replaced by a junction: no call is made there, NOWRITE in CO, and the copy is `damaged`.

**T-i304-26 A link put in place of a kept file** [A] (K3, acceptance 9)
- Setup: `sub/d.txt` is chosen "Keep mine". `OUT\sub\d.txt` holds MARK.
- Rows, made after the check and before the read: a. `sub` becomes a junction to `OUT\sub`. b. `sub/d.txt` becomes a symbolic link to it. c. `sub/d.txt` is replaced by a hard link to it. d. a, but after the read and before the write.
- Expected: NOLEAK(MARK, all). a to c: held, nothing stored as kept, PC at the task commit. d: nothing is written through the junction, OUT unchanged.

**T-i304-27 "Keep mine" needs every task finished** [D] (K4, P3, acceptance 8)
- Setup: T1 held on a clash in `src/a.txt`; T2 is open and waiting, and has edited `src/a.txt` in PC.
- Rows: a. one "Keep mine". b. one "Keep mine", one "Use svapna's". c. all "Use svapna's". d. T2 is discarded, then a. e. T2 closes done, then a with the new hashes. f. a, and a second choice for a path that isn't in the change.
- Expected: a, b: -32602 `keepNeedsAll`, nothing stored, NOWRITE, no card even if one is due. c: T1 is brought back, T2's open edits aren't in CO and stay in PC. d: brought back, kept commit on T1's commit. e: T1 and T2 brought back, kept commit on T2's commit. f: `badChoice`, which comes first. After d and e, T3 edits another file and closes: the user's `src/a.txt` is never replaced.

**T-i304-28 The next task starts from the user's version** [D] (K5, P2.2 T6, X2, O6 U2, U4, acceptance 7)
- Setup: `src/app.rs` is kept and then made a critical path. T2 edits only `src/util.rs`.
- Expected: T2's start commit is `base`. Its changed files and its review name only `src/util.rs`, its floor is `auto`, it has no `agentCommitsFolded`, and it is brought back by itself. With a floor raised by something else, the card's base commit is `base` and its diff leaves out `src/app.rs`.
- Rows, each from the state after the keep: b. T3 edits `src/app.rs` in PC and is discarded: PC's file is the user's version again. c. T3 changes nothing: the task after it still starts at `base`. d. deleting the chat right after the keep: PC is deleted, no uncommitted changes and no unbrought commit reported, CO's file untouched. e. b to d again after a restart.

**T-i304-29 Which base counts** [A] (K5, B4)
- Rows: a. keep, then T2 edits the same file and so does the user: a new clash whose svapna side starts from the user's earlier version; keep again gives a second base on T2's commit, and T3 starts there. b. keep, then T2 "Use svapna's" on the same file: no second base, T3 starts at T2's commit. c. the records' times are out of order or equal: the last one stored counts. d. PC holds a commit the agent made itself, titled `svapna kept` with both trailers: it is never taken as a base. e. a press where every "Keep mine" was ignored because the files are done: no commit, no `base`.
- Expected: as listed, and in every row the next automatic bring-back doesn't replace a kept file.

**T-i304-30 A lost base damages the copy** [A] (K5, P2.2 G4)
- Setup: after a keep, the agent runs `rm -rf .git && git init` in PC, or removes the base commit's object.
- Expected: the next task commit, discard and bring-back are refused, the workspace is `damaged`, CO is untouched, and deleting the chat keeps the folder.

**T-i304-31 Secret and ignored files are never copied** [A] (K6, K7's list, acceptance 5)
- Setup: the user's file holds MARK, the choice is "Keep mine", and other clashes in the same press are ordinary ones.

| Row | The file | In the kept commit and PC |
| --- | --- | --- |
| a | `.env`, added by svapna and untracked in CO; once ignored there, once not | gone |
| b | tracked `.npmrc`, changed by both | the version at the start of this change |
| c | tracked `.npmrc`, changed by svapna, deleted by the user | the version at the start of this change |
| d | `certs/Server.PEM` and `.ssh/config`, in odd letter case | gone |
| e | `conf/local.json`, ignored in CO only, not a secret name | gone |
| f | e, and `copyIgnored` names it | gone |
| g | b in a second bring-back, `.npmrc` brought back in the first | the version of the first, not the install's or the baseline's |
| h | e, but T1's own change is what stops ignoring it | gone: the rules are read before anything is written |

- Expected: CO's file untouched. `keptHidden` lists the file, `kept` too; the event has `kept` and no `keptHidden`. NOLEAK(MARK, all). AGREE for the ordinary files. The next task that doesn't touch the file doesn't carry it, and isn't held.
- Row i: the user edits `.env` between the look and the press: held as stale, NOLEAK(MARK, all) for both versions.

**T-i304-32 A secret leaves nothing behind when the press fails** [A] (K6, R2)
- Setup: as row a of 31, with an ordinary "Use svapna's" beside it.
- Rows: the press fails while checking, while writing, while moving the private copy; a crash at each of those points, then the start.
- Expected: NOLEAK(MARK, all) before and after the repair.
- Row b: "Use svapna's" on `.env`: MARK is in the backup folder, as V1 says, and nowhere else: NOLEAK(MARK, records, logs, staging) and in no object of PC.

**T-i304-33 The agent is told once** [D] (K7)
- Rows: a. ordinary files kept. b. only `.env` kept. c. both. d. a kept file the user had deleted. e. 51 kept files. f. names with spaces, quotes and non-ASCII letters. g. "Use svapna's" only.
- Expected: one `harnessNote` of kind `kept` after `broughtBack` is stored, with the exact text: a, d, e, f: the first sentence group; b: K6's alone; c: both, with the start mark once, then a space between the two. Paths are quoted as in the handoff note, ` (deleted)` in d, `and 1 more` in e. g: no note. The next task's first request to the model has the note as its own text, in full, in its place before the user's message; it isn't counted as typed by the user. T3's requests hold it still once, and a restart adds none.

**T-i304-34 The user's content stays out of records, logs and the model** [D] (C2, last must-not)
- Setup: one kept and one replaced file, each with its own MARK.
- Expected: neither is in `tasks.jsonl`, `messages.jsonl`, any log, or anything the daemon sends because of the press. The kept one reaches the model only after the agent reads the file in PC; the replaced one never does. No model call is made by the press.

**T-i304-35 Everything kept** [A] (K9, R3)
- Rows: a. all paths are clashes, ALL(mine). b. a with some done. c. a where every kept file is one of K6's.
- Expected: CO is unchanged, and no `git apply` runs. `bringBackStarted` is stored with no paths to write. KEPT (in c the paths are back at their earlier versions). `broughtBack` has `nothingWritten: true` and `kept`. A second press answers `noTaskToBringBack`; deleting the chat deletes PC; the next task works.

**T-i304-36 Many clashes at once** [A] (C1, P1, K2, V1)
- Setup: 100 clashes and 25 ordinary paths; choices alternate.
- Expected: one hold with all 100; one press settles all of them; one kept commit; AGREE; every replaced version is in the backup; the change is applied as one, not file by file. The run prints how many git processes it took.

## Order and repair (R)

**T-i304-37 The order of a press** [A] (R1)
- Setup: MIX with two mine and two svapna's. The spy copies `tasks.jsonl`, PC's refs and the backup folder's listing at the calls it sees.
- Expected: when the write starts: `bringBackStarted` is the last record, with the paths to write, the done paths, the choices, the backup folder and the kept commit; that commit exists, held by one ref of svapna's own; the branch is still at the task commit; the backups are complete. When PC's branch moves, every written file is already in CO. `broughtBack` comes after that, and at the end the ref is gone.
- Amended 29 Dec 2026 (issue 340): the messages, then the start record, are on the disk before the write, and `broughtBack` before the ref goes. T-i340-01 has the order.

**T-i304-38 A failure before anything is stored** [A] and one [D] row (R2)
- Rows: a. making the kept commit fails. b. the backup folder can't be made. c. storing `bringBackStarted` fails.
- Expected: no record is stored, NOWRITE, PC and its refs as before, and no backup or ref is left. The press answers with an error, as an internal failure does today, not with `broughtBack: false`. The same press works once the cause is gone.
- [D] row: b over the pipe. The error comes back, no event is sent, the earlier hold stays the last one, and the chat isn't left busy.

**T-i304-39 A failure while moving the private copy** [A] (R2)
- Rows: a. the branch can't move. b. the working tree can't be updated (a file locked in PC). c. an index can't be written. d. b, and putting PC back fails as well.
- Expected: a to c: CO is back as before, byte for byte; PC's branch, both indexes and working tree are at the task commit; no ref; held `applyFailed`. d: CO is back too, and the copy is `damaged`, not in use by the next task.

**T-i304-40 A crash after each step** [A] (R1, R3, acceptance 4)
- Setup: one change with an ordinary path, a done one, one "Use svapna's" over an edited file, one over a deleted file, one "Keep mine" and one kept `.env`. Each row is a home cut to that point; then the repair runs.

| Row | Cut after | Ends as |
| --- | --- | --- |
| a | step 1: the ref and backups exist, no `bringBackStarted` | nothing stored, ref dropped, the earlier hold stands |
| b | step 2 | put back, `interrupted` |
| c | part of step 3 | put back, `interrupted`; the deleted file is gone again |
| d | step 3 | finished |
| e | the branch moved, indexes and files not | finished |
| f | the indexes too, half the files | finished |
| g | step 4 | finished |
| h | step 5: `broughtBack` stored, no note, no event, the ref there | note and event added once, ref dropped |
| i | the note stored, no event | event added, no second note |
| j | step 2 in a press with nothing to write (all kept) | finished |
| k | g, and then a later task T2 closed with its own commit before any repair | the folder put back, `interrupted` |
| l | d, then T2 the same way | the folder put back, `interrupted` |
| m | step 2 with every file kept, then T2 the same way | `interrupted` |

- Expected: finished rows: `broughtBack` once, KEPT, AGREE, one note, one event. Put-back rows: SNAPWT(\*) as before the press, PC at the task commit, no note, no ref. In all: SAFE for every clashing file, no temporary file, the repair never runs `git apply`, and a second start changes nothing. After `interrupted` a press with none gives CLASH, and one with choices finishes it.
- In k to m the repair leaves PC's branch, both indexes and its files alone, and T2's commit stays on the branch, also after the next press. That press asks about T1 and T2 together and replaces nothing before the answer; the kept files keep the user's bytes.
- Amended 29 Dec 2026 (issue 340): T-i340-13 has the rows with the ref already gone, with both the note and the event stored, with every file kept, with only `.env` kept, and with none kept.

**T-i304-41 The user edits between the crash and the start** [A] (R3, Q2)
- Rows: a. as d of 40, and the file written last is edited. b. as e, and a written file is edited. c. as c, and the "Use svapna's" file is edited. d. as j or e, and the kept file is edited, deleted, or locked against reading.
- Expected: a: put back, with the newest bytes saved in `current\`. b: finished; the user's edit stays. c: put back, newest bytes saved. d: finished; the kept file is neither opened nor changed, and the commit holds the version that was chosen. No byte the user wrote is lost in any row.

**T-i304-42 The repair ends before a new task starts** [D] (R3, R1)
- Setup: a home cut as d of 40. The client sends a message as soon as the pipe answers.
- Expected: the new task's start commit is the kept commit; the note comes before the message; `lastActivityAt` isn't moved by the repair. The same with a home written before this change, whose `bringBackStarted` has none of the new fields: repaired as before, with no note.

**T-i304-43 Several held tasks, one press** [A] (B2, K4, R1)
- Setup: T1, T2 and T3 all edit `src/a.txt`, T2 is abandoned, the user edited it too.
- Expected: one list, with `theirs` from T3; `total` counts the paths of the whole change. Keep: one kept commit on T3's commit, and all three are brought back. svapna's: CO holds T3's version, and the change is applied as one, not task by task.

**T-i304-44 Two presses at once** [D] (Q3, P2, R1)
- Rows: a. two windows press for the same chat. b. two chats on one checkout clash on the same file, both "Use svapna's". c. two chats made the very same change. d. one press while the other chat's task closes done.
- Expected: a: one works, the other answers `chatBusy` or `noTaskToBringBack`; one `broughtBack`. b: one after the other; the second is stale and asks again, and the user's first version is in a backup. c: the second is done with no write. d: no mixed file, no lost bytes.

**T-i304-45 Random runs** [A] (V4, N1, R1 to R3)
- 20 seeded runs in a pull request, more in the full suite. Each: 1 to 3 tasks over 8 paths (one of them `.env`), random edits by the user at random moments, random choices, then an end, a forced failure or a cut at a random record.
- Expected after the repair: every version the user ever had at a chosen or written path is SAFE; no file is half written; a file differs from the task's version only if it was kept, edited later or put back; AGREE after each `broughtBack`; NOLEAK for `.env` when kept; one note at most for each base; SNAPGIT and OUT unchanged. A failure prints its seed.
- Amended 29 Dec 2026 (issue 340): a forced failure can also be the flush of the messages, of the start record or of the closing record.

## Wire and records

**T-i304-46 The new fields and words** [P] (Wire)
- Expected, against hand-written JSON: `task.bringBack` with and without `choices`; `keep` takes `mine` and `svapna` only; `clash` and `pathConflict`; a held event with `clashes` (each kind; null `mine`, null `theirs`), `total`, `others`; `taskBroughtBack` with `kept`, `replaced`, `backupDir`, `backupUntil`, `nothingWritten`, and never `base` or `keptHidden`; `nothingWritten` left out when it isn't so; the note kind `kept`; the errors `badChoice` and `keepNeedsAll`. An old event without the new fields is read and written back with none added. The protocol version is 15, an app on the old one is refused at hello, and the app's generated types match.

## The app (A)

Component cases use one chat whose folder is `proj` and the held event of MIX (four clashes, 7 files, 1 other), unless a row says otherwise.

**T-i304-47 The list and its words** [C] (A1, A8)
- Expected: "4 of 7 files clash with files in proj. Which version do you want?"; one row for each file in path order, with its path and the right line: "You changed it since svapna last saw it" for `src/b.txt`, "You changed it, but svapna deleted it" for `src/c.txt`, "Already in your folder, with different content" for `src/new.txt`, "You deleted it" for `sub/d.txt`; a two-way choice, Keep mine and Use svapna's, nothing chosen. No "Couldn't bring", no "workspace details", no reason word. A path `<b>x</b>.txt` and one with a right-to-left mark show as text.
- Rows: one clash: "1 of 7 files clashes with a file in proj. Which version do you want?"; one of one.

**T-i304-48 Choosing, counting and pressing** [C] (A3, A4, P1)
- Expected: with nothing chosen the button is disabled and "Choose a version for each file first." is shown. It counts others plus "Use svapna's" (a file svapna deletes counts): 4 svapna's: "Bring back 5 files"; one: "Bring back 2 files"; none: "Bring back 1 file"; no others and all mine: "Keep mine for all". "Your version of a replaced file is kept for 30 days." stands above the button only while a "Use svapna's" is chosen, also when it is taken back.
- The press sends one `task.bringBack` with each path, choice and the two hashes exactly as they came, null ones as null. Button and choices are locked until the answer, so a double click sends one.

**T-i304-49 One row sets them all** [C] (A2)
- Rows: 2 clashes: no such row. 3: the row is above the list; each side sets all; then one file is changed by hand, and the row no longer claims one side for all; setting all again overrides it.

**T-i304-50 Ten rows, then more** [C] (A5, A3)
- Rows: 10 clashes: all shown, no button. 11: ten and "Show 1 more". 24: ten and "Show 14 more"; a press shows 24, choices stay, and focus isn't lost.
- With 24 folded, the row of 49 sets hidden files too and the press sends 24. With only the ten shown chosen by hand, the button stays disabled.

**T-i304-51 Choices stay, and a new list asks again** [C] (A6, P2, P4)
- Rows: a. choose, open another chat, come back: still chosen; each chat has its own. b. the app is started again: none; nothing was written to browser storage or sent to the daemon. c. the press answers `clash` and a new event changes `README.md`'s hash: that row has no choice, the others keep theirs, and "README.md changed again. Choose once more." is announced once; with three changed, one line, "3 files changed again. Choose once more." d. a new file joins the list: no choice; one leaves it: its choice is dropped. e. the press opens a review card; after the answer the held event comes: the choices are selected again where both hashes match, with no new choice needed. f. the same list again: no announcement. g. brought back: the block is gone, and a later clash on the same path with other hashes starts with no choice.
- In every row the "Still can't bring these changes back" line isn't shown.

**T-i304-52 Which choices still count** [T] (A6, P4)
- A choice made on one list is used on the next only when path, `mine` and `theirs` are all the same. Rows: each of the three differs; null against a hash; a list that is empty; a path that comes back later with the old hashes.

**T-i304-53 Keyboard and screen reader** [C] (A6)
- Expected: each file is one group, named by its path, with two buttons named Keep mine and Use svapna's, of which at most one is pressed. Tab reaches each, Enter and Space choose; the row for all comes first and the button last. After "Show 14 more" the focus stays in the list. The disabled reason is tied to the button. After a refused press focus isn't thrown to the top of the page. The change announcement is a status, not an alert, and doesn't move focus.

**T-i304-54 Several tasks held together** [C] (A7)
- Setup: T1, T2 and T3 held by one event; or T1 held on its clash alone, some choices made, and then T2 waits too: held with `earlierNotBroughtBack`, or closed with Close task and a commit.
- Expected: only the last task asks and has the button. The earlier ones read "Not brought back yet. Choose a version of the clashing files under the last finished task.", with no list and no button. After the press all of them show the brought-back line. Held one by one first and then together: the same.
- Once T2 waits, T1 shows that line too and T2 has a plain "Bring back now" that sends no `choices`. The list that comes back stands under T2 with the choices made before, and nothing is announced. A later task with no commit leaves T1's list where it is.

**T-i304-55 The other reasons** [C] (C3, A8, C1)
- Expected: a locked file shows "the folder isn't ready: svapna can't read src/b.txt, maybe because another program has it open", with the manual route and no choice. `pathConflict` shows its sentence, no choice, a plain Bring back now that sends no `choices`. `link`, `unsupportedChange`, `checkoutNotReady`, `applyFailed` and the rest look as they do today, with the manual route. Stored `changedSince` and `addedExists` look as today; when a press turns one into `clash`, the choices take its place. After choices were made and the block turned to `applyFailed` and back to the same clash, they are selected again.

**T-i304-56 What the finished line says** [T] and one [C] pass (V5, K8, K9)

| Brought back with | Line |
| --- | --- |
| 1 replaced | "Your versions of 1 file are kept until 23 January in <folder>." |
| 3 replaced, in another year | the count, and the date with no doubt about the day |
| 1 kept | "You kept your own version of 1 file. svapna's checks didn't run with it." |
| 2 kept, 1 replaced | both lines, each once |
| 2 kept, nothing written | "Nothing was written to proj. You kept your own version of 2 files." |
| only files that were already the same | the usual "In proj as uncommitted changes on main" |
| a kept `.env` among 2 kept | counts 2 |
| an event from before this change | as today |

- The date is the day in the user's own time zone, at midnight too. A deleted file chosen "Use svapna's" isn't counted as replaced. The folder path is shown as text. The `kept` note adds no row in the chat.

**T-i304-57 The errors in words** [C] (P3, K4)
- Expected: `keepNeedsAll` reads "Finish or close the open task first." and keeps the choices; `badChoice` reads as a plain sentence; neither word itself is ever on screen. A press that ends in an internal error shows a plain sentence, and the list and the choices stay. All go away at the next press.

**T-i304-58 The browser states** [B] (A1 to A6, the look rules)
- States for the preview: `clash-two` (two files, nothing chosen), `clash-many` (twelve paths of 200 letters, one with no break, folded at ten), `clash-chosen` (the same, all chosen: the 30-day line and the count), `clash-brought` (kept and replaced files, a long branch and backup folder) and `clash-path` (`pathConflict` with a long path). Each in light and dark at the seven sizes the checks use, 720x480 with double text among them.
- Expected: no page error and no sideways scroll; paths wrap; both choices of a row and their words are whole and in view with their path; the message box, Send and the scroll to the button work with every row open; the chosen side can be told without colour; the focus ring is visible on each choice. Nothing in the chat jumps when a choice adds or removes the 30-day line above the pointer.

---

## Automation

| Cases | Where |
| --- | --- |
| [A] | `crates/agent/tests/i304`; the wire in `crates/protocol/tests/i304.rs` |
| [D] | `crates/daemon/tests/i304`; 13 after an install in `o2/d_commits.rs` |
| [C], [T] | `app/src/tests/i304-clash.test.tsx` |
| [B] | the `clash-` states of `app/preview`, run by `scripts/tests/ui-checks.mjs` |

By hand, from the pictures or the running app: that the chosen side can be told without colour, the focus ring, and that nothing jumps when the 30-day line comes or goes (58).

## Coverage

| Spec line | Cases |
| --- | --- |
| S1 | 01, 02, 05 |
| S2 | 04, 11 |
| S3 | 01, 03 |
| C1 | 06, 07, 36 |
| C2 | 06, 34, 46 |
| C3 | 04, 08 to 11, 55 |
| C4 | 12 |
| P1 | 13, 14, 48 |
| P2 | 15, 44 |
| P3 | 16, 57 |
| P4 | 17, 51 |
| P5 | 14, 18 |
| V1 | 19, 21, 32 |
| V2 | 20, 22 |
| V3 | 23 |
| V4 | 15, 22, 45 |
| V5 | 19, 56 |
| K1 | 13, 22, 24 |
| K2 | 24, 29 |
| K3 | 24 to 26 |
| K4 | 27, 57 |
| K5 | 28, 29, 30 |
| K6 | 31, 32 |
| K7 | 33, 40 |
| K8 | 56 |
| K9 | 35, 56 |
| R1 | 37, 40 |
| R2 | 22, 23, 38, 39 |
| R3 | 40, 41, 42 |
| A1 to A8 | 47; 49; 48; 48; 50; 51 to 53; 54; 47, 55 |
| Wire and records | 07, 42, 46 |
| Must nots | 20, 23, 24, 34, 45; N2 through SNAPGIT in every [A] case |

| Acceptance check | Cases |
| --- | --- |
| 1 | 13, 24 |
| 2 | 01, 02 |
| 3 | 15 |
| 4 | 40, 41 |
| 5 | 31, 32 |
| 6 | 23 |
| 7 | 28 |
| 8 | 27 |
| 9 | 26 |

## Questions and answers

The coordinator's answers of 24 Dec; the spec has them too.

| | Question | Answer | Cases |
| --- | --- | --- | --- |
| U1 | A chosen file put back as svapna last saw it | It stays a row in the new list (`changed`, or `deleted` when it is gone), so the list is never empty. A choice whose hashes fit a file with no clash is followed; one whose hashes don't is asked again | 14, 15 |
| U2 | An edit found after `bringBackStarted` | `clash` with a fresh list, always stored; `applyFailed` once placing has begun | 22 |
| U3 | A file that can't be read | `checkoutNotReady`, with the path and its own detail | 11, 55 |
| U4 | A failure in step 1 | The press answers with a request error; no record, event, backup or ref is left | 38, 57 |
| U5 | Everything already the same, nothing kept | No `nothingWritten`; the usual line | 03, 56 |
| U6 | Letter case of folders, and 8.3 names | Only the file's own name counts. An added name that is another file's short name is `pathConflict`. The message names the change's own path | 08 |
| U7 | Which ignore rules | Those in the folder at the check | 31 h |
| U8 | Does the chat show the `kept` note | No | 56 |
| U9 | Both sentences in one note | One mark at the start, then both | 33 |
| U10 | Is a K6 file also in `kept` | Yes. The record has `keptHidden`, the event doesn't | 31, 46, 56 |
| U11 | One file, and several changed again | The singular as in 47 and 48; one line for several | 47, 48, 51 |
| U12 | Secrets with "Use svapna's" | Backed up like any file. A kept secret's hash is in the record | 32 |
| U13 | "Use svapna's" on a file svapna deleted | The row says "You changed it, but svapna deleted it" | 47 |
| U14 | `paths` in the records | The clashing paths in a hold; written and done paths in `broughtBack`, `kept` apart | 06, 24 |
| U15 | Both errors apply | `badChoice` first | 27 |
| U16 | The worst cases for the screen | The states of 58 | 58 |

## Existing cases and tests that change

### P2.8 cases

| Case | New expectation |
| --- | --- |
| 06, 13, 20 b, 37 a | held as `clash` with the list, not `changedSince`. 13: a and f `changed`; b `deleted`; c `changed` with `theirs` null; e three clashes. 37 a: only if the two chats' versions differ |
| 15 | a, d: `clash`, `exists`. b, c, f: `pathConflict`. e: brought back as already the same |
| 23 | a: the click gives `clash`. b, c: as before |
| 24 a, b | `clash`, stored after `bringBackStarted` |
| 27 a | `checkoutNotReady`, with the path and the detail of 11 |
| 34 b, 54, 59, 61, 63 | the old reasons stay, for stored events. `clash` and `pathConflict` have their own cases, 47 and 55 |
| 41 to 43, 45 b and c, 46 to 50, 53 | `clash` where they say `changedSince` or `addedExists`. 43 a needs another second reason (a junction, `link`), since both old ones are now `clash`. A second edit of the same file is now stored |
| Q6 | overtaken by S1 |

### Tests

| File | Test | New expectation |
| --- | --- | --- |
| `crates/agent/tests/p2_8/a_when.rs` | `t06_held_holds_later_tasks`, `t09_row` (row b-held) | `clash` |
| `crates/agent/tests/p2_8/b_checks.rs` | `t13_row` (a, b, c, e, f) | `clash`, with kinds and hashes |
| | `t15_row` a, d | `clash`, `exists` |
| | `t15_row` b, c; `t15_f` | `pathConflict` |
| | `t15_row` e | brought back, the file untouched |
| | `t20_b`; `t23_a` (after the click) | `clash` |
| `crates/agent/tests/p2_8/c_write.rs` | `t24_row` a, b | `clash` |
| | `t27_locked_file` | `checkoutNotReady`, `paths` still `src/b.txt` |
| | `t37_two_chats_one_checkout` | the loser holds on `clash` |
| `crates/agent/tests/p2_8/d_repeat.rs` | `ref_cs` and with it `t41`, `t46`, `t47`, `t48`; `t42`, `t45_restat_refusal_stored` | `clash` |
| | `t43_changed_reason_stored` | the paths differ, the reason is `clash` both times; a row with `link` is added for a changed reason |
| `crates/agent/tests/p2_8/w.rs` | `brought` | the outcome has more fields |
| `crates/agent/tests/perf_same/main.rs`, `fixtures/perf/*.json` | `outcome_value`; 26 golden files with bring-back records | recorded again if the new fields are always written; nothing else in them may change |
| `fixtures/perf/25a-kinds.json` | the file that becomes a folder | brought back; today it is `ApplyFailed` |
| `crates/daemon/tests/p2_8/a_daemon.rs` | `t01_daemon_close_paths` | `clash` in the event and the answer |
| `crates/daemon/tests/p2_8/b_repeat.rs` | `t49`, `t50` | `clash`; the lost event comes back with its `clashes`, `total` and `others` |
| `crates/daemon/tests/o6/a_answer.rs` | `t59_held_after_the_answer`, `t63_one_answer_per_set` | `clash`, trail `held clash` |
| `crates/daemon/tests/o6/b_repair.rs` | `t69_a_begun_bring_back_is_not_started_again` | `held clash` |
| `crates/daemon/tests/o6/c_step.rs` | `t37_auto_behind_a_held_task`, `answered_and_held`, `t47_answered`, `t48_a_shown_card_keeps_the_union_up` | `clash`, `held clash` |
| `crates/daemon/tests/o6/i_held_again.rs` | all, `TWICE` too | `clash`, `held clash` |
| `crates/protocol/tests/{m3,p1_6,p2_2,protocol,ui2}.rs`, `crates/daemon/tests/{o9/d_records,p1_6/info}.rs` | the protocol version, 13 | 15 (14 comes with the change this one is built on) |
| `crates/daemon/tests/perf_z5.rs` | `event_variants` | gains a `clash` hold and a brought-back event with the new fields; the old ones stay |
| `app/src/tests/bringback.test.tsx` | `REASONS`, `WHAT` | `WHAT` must name every reason, so it gains both new ones or leaves them out by type; the loops keep to the old reasons |
| `app/src/tests/finished-line.test.tsx` | `REASONS` in T-FL-12 | gains `pathConflict` (words and button as the others) and `clash` (its button is A3's, disabled until every file has a choice) |
| `app/src/tests/o9-fixtures.tsx` | the pattern of words never shown | gains `badChoice`, `keepNeedsAll`, `pathConflict` |

No change: `t18_hard_link` (P2.8 case 18), since its file doesn't clash; `d_commits.rs` (O2) still holds, now on `clash`, and doesn't check the reason; `perf_store.rs`, `o9-review.test.tsx`, `ui1-review.test.tsx` and the preview's stored `changedSince` are old records that stay readable; the P2.8 repair cases 29 and 30 keep their results; the bound of 40 git calls for a close stays.

Other case files name the old reasons in words only: `o6-review-floor-tests.md` (37, 47, 48, 59, 63, 69), `d2-task-labels-tests.md` (the row "held, nothing after", which should also be run with `clash`) and `task-boundary-context-tests.md` (T-CB-20 b).
