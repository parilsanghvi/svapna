# Catch-up, the private copy takes in what changed in the folder: test cases (written from the spec, before any code)

Test agent, 25 Dec 2026. Revision 2, the same day: the spec took in the readings of Q1 to Q23, and a second review changed K2, L5, L6, L8, T2, R3, B4, B6, B7 and N4; the new rows were written before any code was read. Revision 3, the same day: Q23 was settled the other way (70), and a move repairs first (17 i). 71 came with the function that decides about held work without a press; 59 to 66 follow the app's words after the picture's review, and 72 is new. Source: [catch-up.md](catch-up.md), first at 35dfc21e, now at 5bbdb8d8. Also used: the parts it amends in [P2.2](p2.2-workspace.md), [P2.5](p2.5-tasks.md), [P2.8](p2.8-bring-back.md), [i304](i304-bring-back-choices.md), [O2](o2-install-copy.md) and [O6](o6-review-floor.md), and [M3](m3-memory-wake.md) PN4. Existing test files were read for their fixtures, and the names of existing wire words were looked up; no product code was read for behaviour.

A case that rests on a reading says **(Q1)**; the readings are under "Questions" and are part of the spec now. The last sections list the planted mistakes, the existing cases and tests that change, and the coverage.

## Where a case runs

- **[A]** agent crate integration test: real git, a folder, a chat's private copy, the library called directly.
- **[D]** daemon test over the pipe, with the stand-in model.
- **[P]** protocol crate test of the wire shapes. **[S]** static check.
- **[C]** app component test on the mocked daemon. **[B]** browser state in the preview page.
- **[L]** an ending of the end-of-task look.
- **PM** after the tag: the case must be seen to fail with a planted mistake (list at the end). Library part only.

A row that needs a symbolic link tries first and prints `SKIPPED` with the reason when the PC can't make one. Junctions, hard links and file locks need no privilege. No speed is asserted; the measurement of L is a probe of its own.

## Fixtures

- **R**, **R-CRLF**, **CO**, **OUT**, **T1 to T3**, **SNAPGIT**, **SNAPWT(\*)**, **FORM**, **NOWRITE**, **BROUGHT**, the spy git and its hooks: as in P2.8's cases. **PC**, **SH**, **MARK**, **mine(p)**, **NOLEAK(MARK, where)**, **CLASH**, **KEPT**: as in i304's. CO is "the folder", PC "the copy".
- **DONE1**: T1 edited `sub/d.txt`, closed done and was brought back. Unless a case says otherwise it starts here, on `main`, with nothing waiting.
- **OPEN** = the message that opens the next task ([D]), or the library's look and take for it ([A]). **LOOK** = OPEN when nothing should follow from it.
- **USER**, the edits most cases use, all made in CO by the user:

| Path | The user | Result |
| --- | --- | --- |
| `src/a.txt` | edits it, unstaged | changed |
| `src/b.txt` | edits and stages it | changed |
| `img/logo.png` | replaces it and commits | changed |
| `src/new.txt` | makes it, untracked | added |
| `src/c.txt` | deletes it | deleted |
| `README.md` | saves it again with the same bytes | none |

- **TAKEN(on, added, changed, deleted, leftOut)**:
  - one new commit whose only parent is `on`, titled `svapna caught up`, with exactly the trailers `svapna-caught-up: true` and `svapna-chat: <id>`, and no `svapna-task`;
  - its tree is `on`'s with only these paths different, each blob `mine(p)`, a deleted one absent;
  - `svapna/<short>` and `HEAD` are at it, both indexes and the files match its tree, and no other ref is left;
  - `tasks.jsonl` gains `catchUpStarted`, then `caughtUp` with these three lists, totals and left-out paths, and `base` this commit. One event `caughtUp`, without `base`;
  - NOWRITE.
- **NOTHING**: `tasks.jsonl`, `messages.jsonl`, PC (branch, refs, both indexes, files) are as before, no event is sent, NOWRITE.
- **SKIP(reason, detail, paths)**: one `catchUpSkipped` with them and `since`, one event, PC as before, no ref, NOWRITE; the task opens and runs on the copy as it was.
- **ELSEWHERE(x)**: one `folderBranch` naming `x`, one event, PC as before, NOWRITE; the task opens and runs.
- **HELD-B(ids, x)**: `bringBackHeld` and its event have reason `otherBranch`, `folderBranch` x and `chatBranch` the chat's; the call answers `broughtBack: false` with that reason; NOWRITE; no backup folder is left.
- **X** = `feature-x`, made from `main`. "The user goes to X" = `git switch` in CO.

---

## When (W)

**T-CU-01 Three edits between two tasks** [D] (acceptance 1; W1, L5, T1, K1, N1)
- Setup: DONE1. The user edits `src/a.txt`, adds `src/new.txt`, deletes `src/c.txt`. Rows: R; R-CRLF.
- Action: OPEN; the agent reads all three paths.
- Expected: TAKEN(T1's commit, the three). The agent reads the user's text, and `src/c.txt` isn't found. `messages.jsonl` holds, in this order and before the user's message, one `harnessNote` of kind `caughtUp` and one `caughtUp` event. The first request to the model has the note in full before the user's message. `git status` in CO prints the same before and after, and SNAPGIT is unchanged.

**T-CU-02 Which messages look** [D] (W1)
- Setup: USER in CO before each row's action.

| Row | Action | Looks |
| --- | --- | --- |
| a | the first message of a chat whose copy is ready | yes, from the install or baseline commit |
| b | the message after a done task, an answer-only one, a Discard | yes |
| c | a queued message that becomes the turn that opens a task | yes, once |
| d | a message that continues a waiting or a stopped task | no |
| e | a run that resumes by itself after a restart; Mark done; Close task; Discard | no |
| f | a chat that is read-only, damaged, failed | no |
| g | the first message while the copy is being made | no |
| h | an onboarding run | no, it has no message |

- Expected: "yes" is TAKEN. "no" is NOTHING from the look, and in d the next message that opens a task takes everything in.

**T-CU-03 The chat is busy during the look, and Stop ends it** [D] (W2, R2)
- Setup: USER; the spy holds the look at a call.
- Rows: a. `chat.send`, Mark done and `chat.delete` during the look. b. Stop while git lists the changes. c. Stop between two files being read. d. Stop once the commit exists and nothing is stored. e. Stop while the copy's files are being moved. f. the daemon is quit at b and at e.
- Expected: a: `chatBusy`; the look goes on. b to d: the chat is idle within the usual second, NOTHING, no ref, no `catchUpSkipped`; the task isn't opened, nothing of it is stored, and the user's text isn't lost **(Q4)**. e: TAKEN completes with its note and event, then the task isn't opened. The next message finds nothing new to take: one note, one event. f: as b and e, before the daemon ends.

**T-CU-04 Thirty seconds** [A] (W2, F3)
- Setup: USER, the limit scaled down by a seam. Rows: a. git's list hangs. b. the reads are slow. c. another chat holds the folder's lock past the limit. d. the limit passes during step 4.
- Expected: a to c: SKIP(`tooSlow`), the git process is ended and no lock stays held. d: TAKEN; the move of the copy runs to its end.

**T-CU-05 Which answer comes first** [A] (W3, W4, F3)

| Row | At the same time | Expected |
| --- | --- | --- |
| a | a merge going on, X, waiting work, USER | SKIP(`checkoutNotReady`) naming the merge; no `folderBranch` |
| b | a rebase going on, so HEAD is on no branch | the same, naming the rebase |
| c | X, waiting work, USER | ELSEWHERE(X), no `waiting` |
| d | waiting work, USER | SKIP(`waiting`) |
| e | waiting work, and `core.autocrlf` changed, or a locked file, or too many files | NOTHING |
| f | CO is a linked worktree, nothing changed | SKIP(`checkoutNotReady`), once **(Q21)** |

**T-CU-06 Finished work that waits** [A], a and c also [D]; PM (W3, W4, acceptance 5)
- Setup: T1 edits `src/a.txt` and ends as the row says. The user then edits `src/b.txt`.

| Row | T1 | Waits |
| --- | --- | --- |
| a | held on a clash | yes |
| b | on a review card, pending; answered Keep | yes |
| c | closed with Close task | yes |
| d | held `interrupted`, `applyFailed`, `riskyPath` | yes |
| e | discarded; closed with no change; brought back; closed by Close task and then brought back | no |
| f | held, and the user applied its patch by hand | yes, until the press **(Q18)** |

- Expected: "yes": SKIP(`waiting`); T2 starts at T1's commit and `src/b.txt` in PC is the old one. After T1 is brought back the next OPEN is TAKEN with `src/b.txt` only. "no": TAKEN at once.
- Row g: a to d with nothing changed by the user: NOTHING.

## The chat's branch (B)

**T-CU-07 The same branch or another** [A] PM (B1, B2)
- Setup: chat made on `main` unless the row says otherwise; `src/a.txt` edited.

| Row | The folder | Same |
| --- | --- | --- |
| a | a new commit, a pull, a rebase, `reset --hard HEAD~1`, an amend, all on `main` | yes |
| b | X at the very same commit | no |
| c | HEAD names `refs/heads/Main` | no |
| d | on no branch, at `main`'s commit | no |
| e | `main` renamed to `trunk` while checked out | no |
| f | chat made on no branch at c1: HEAD at c1 / at c2 / on `main` at c1 | yes / no / no |
| g | chat made on the branch `v1`; HEAD at the tag `v1`, same commit | no |
| h | repo with no commit: still none, same name / first commit made on it / another unborn name | yes / yes / no |
| i | `feature/ünï` for both | yes |
| j | `main` deleted and made again from another commit | yes |

- Expected: "yes": TAKEN with everything that differs. "no": ELSEWHERE.

**T-CU-08 On another branch nothing is taken** [A] (B3)
- Setup: the user goes to X and edits `src/a.txt`, which is the same on both branches.
- Action: OPEN; T2 edits `src/b.txt` in PC.
- Expected: ELSEWHERE(X). T2 starts at T1's commit and PC's `src/a.txt` is the old one. Back on `main` with that edit still there, OPEN is TAKEN with it.

**T-CU-09 One line and one note for each move** [A] for the record; [D] for rows a, b, d, f (B3, B4)
- Each row is a chain; the last step is an OPEN. "Line" = a new `folderBranch` record and event, "note" = a new note of kind `folderBranch`.

| Row | Before the last OPEN | Line | Note |
| --- | --- | --- | --- |
| a | goes to X | yes | yes |
| b | a, OPEN, still on X; with a restart between; with commits made on X | no | no |
| c | a, OPEN, then goes to Y | yes | yes |
| d | a, OPEN, back on `main` with an edit taken in, X again | yes | yes |
| e | a, OPEN, back on `main` with nothing changed, an OPEN, X again | no **(Q7)** | no |
| f | goes to X during T2, whose work is held `otherBranch` | no | yes |
| g | f, then one more OPEN | no | no |
| h | f, back on `main`, brought in, X again | yes | yes |
| i | on no branch at c1, OPEN, on no branch at c2 | yes | yes |
| j | X, OPEN, Y, OPEN, X | yes | yes |
| k | moved to X by the button, then goes to `main` | yes | yes |
| l | a, OPEN, on X with a `catchUpSkipped` stored for a merge that is now over | no | no |

**T-CU-10 The branch note's words** [D] (B4)
- Expected, exact text: "[svapna harness note, not from the user] The user's folder is on feature-x now. Your copy still holds main as it was at <time>. If the task seems meant for feature-x, tell the user they can press 'Move this chat to feature-x'. You can't move it."
- Rows: a. nothing brought back or taken in yet: `main` and `createdAt`. b. a base stored by a bring-back, by a catch-up, by a kept commit: that record's branch and time. c. after a move to Y and a catch-up there: "holds Y". d. the folder on no branch: named "commit 1a2b3c4" **(Q12)**. e. a branch name with quotes, `<b>` and non-ASCII letters.
- Row f: moved to X, where nothing differed, so there is no `caughtUp`; then the folder goes to Y: "Your copy still holds feature-x". Row g: moved to X, the next look skipped, then Y: still the branch of the latest base, `main` **(Q24)**.
- The note comes before the user's message, isn't counted as typed by the user, and draws no row of its own.

**T-CU-11 Finished work on another branch is held** [D] and [A] (B5, acceptance 7)
- Setup: the user goes to X during T1; X differs in none of T1's files, so nothing but the branch stands in the way.
- Rows, who asks: a. `finish_task`. b. Mark done. c. Bring back now, for a done task and for one closed with Close task. d. a review card's Bring back.
- Expected: HELD-B([T1], X). In d the card stays answered.

| Row | Also true | Held on |
| --- | --- | --- |
| e | T1 needs a review | the card first, nothing held; its answer gives `otherBranch` |
| f | a merge going on | `checkoutNotReady` |
| g | a clash, a path conflict, a junction, a risky path | `otherBranch`, no list, no choice |
| h | an earlier task closed with Close task still waits | `earlierNotBroughtBack`, as today |

- Repeats (P2.8 R1.1): a second press on X stores and sends nothing; a press on Y, on no branch at another commit, or after the chat's branch was deleted (`chatBranchGone`) stores a new hold. Both answer `otherBranch`.

**T-CU-12 A branch switch between the check and the write** [A] PM (B5, B7, acceptance 11)
- Setup: T1 with an edit, a new file and a deletion. X has the same files as `main`, so only the branch check can stop it. The spy switches CO to X at the row's moment.
- Rows: a. after the review and the first check. b. while the backups are made. c. after `bringBackStarted` is stored, before the first file is placed. d. b and c for a press with choices, one "Keep mine", one "Use svapna's". e. a new commit on `main` at a, b and c, one that touches none of T1's paths. f. a commit on X, for a chat on no branch at c1: HEAD goes from c1 to c2.
- Expected: a to d: HELD-B([T1], X), CO holds X's files byte for byte, no temporary file, no kept commit or ref. In c the hold is stored after `bringBackStarted`. e: BROUGHT, nothing held. f: held, since that branch is its commit.

**T-CU-13 A branch switch in the middle of the look** [A] PM (B7, L10, acceptance 11)
- Setup: USER; X differs from `main` in twenty files. Rows, the switch happens: a. while git lists the changes. b. between two files being read. c. after the last read, before the commit. d. to X and back to `main` between two reads. e. to X in the first look, to Y in the second.
- Expected **(Q6)**: nothing from the mixed read is ever used. a to c: ELSEWHERE(X). d: the second look gives TAKEN with `main`'s files. e: SKIP(`changing`) or ELSEWHERE(Y), never TAKEN.

**T-CU-14 Back on the chat's branch** [D] (B6, W3, acceptance 7)
- Setup: T1's last hold is `otherBranch`; the user goes back to `main` and edits `src/b.txt`; then a message.

| Row | T1 | Expected at the next message |
| --- | --- | --- |
| a | done | BROUGHT([T1]) on `main`, then TAKEN with `src/b.txt` on T1's commit, then the message |
| b | done, held on a clash on `main` first, then pressed on X | tried once: `clash` stored; then `waiting`. A second message doesn't try again |
| c | closed with Close task and pressed on X | not brought in, no new hold; `waiting` **(Q2, Q3)** |
| d | its review card was answered on X | BROUGHT, no second card **(Q8)** |
| e | done; since then its file became a critical path | a card, NOWRITE **(Q8)** |
| f | the folder already has the same changes | BROUGHT, no file written |
| g | `main` is in the middle of a merge | `checkoutNotReady`, T1 not tried; the message after the merge does row a |
| h | the message continues an open T2 | nothing, not even the try |
| i | the last hold is `clash`, never `otherBranch` | not tried |
| j | held `otherBranch`, then brought in by its press on `main`; later T2 is closed with Close task | not tried: that hold is over |
| k | held `otherBranch` on X, brought in there after a move; T2 then waits on a clash | not tried again |

**T-CU-15 Several tasks finished away from the branch** [D] (B6, P2.8 B2)
- Setup: T1, T2 and T3 all close done while the folder is on X; T2 was discarded in one row.
- Action: back on `main`, a message.
- Expected **(Q1)**: all waiting tasks are brought in together, without a press, then the look. One `folderBranch` or held line for X, not one per task's next message.

## Moving the chat (M)

**T-CU-16 Work committed on a new branch, then the press** [D] (acceptance 6; M1, M3, M4)
- Setup: T1 brought back on `main`. The user makes X, commits T1's work there, edits `src/a.txt` and commits it too.
- Action: a message (T2); a second (T3); then `chat.moveBranch { branch: X }`; then a message (T4).
- Expected: T2: ELSEWHERE(X), T3: nothing new. The press stores one `chatMoved { X, its commit }` and sends its event; `chat.workspace` then has `chatBranch` X; `sourceBranch` in `workspace.json` keeps its value; no file in CO or PC is touched and no model call is made. T4: TAKEN with `src/a.txt` and `moved { main, X }`; its note ends with "This chat moved from main to feature-x."; T4's changes go into X.
- After a restart the chat still belongs to X. A folder back on `main` is then the other branch.

**T-CU-17 When the press is refused** [D] (M2)

| Row | State | Answer (`-32602`, `data.reason`) |
| --- | --- | --- |
| a | a run is going, or a look | `chatBusy` |
| b | a read-only or damaged chat | `readOnly` |
| c | a merge going on | `checkoutNotReady`, with its detail |
| d | a waiting or stopped task | `taskOpen`, "Finish or close the open task first." |
| e | the button named X, the folder is on Y | `branchChanged`, naming Y |
| f | `branch` null, `headCommit` c1, the folder on no branch at c2 | `branchChanged` with c2 |
| g | X was named, the folder is on no branch, and the reverse | `branchChanged` |
| i | a bring-back was cut off, and its repair can't be done yet | `checkoutNotReady`; no `chatMoved`. When it can, the repair ends first, then the move |
| h | c and d and e together | the first of them in this table's order **(Q10)** |

- Expected: nothing stored or sent, NOWRITE, PC unchanged. Control: X named with an old `headCommit`: accepted, and `chatMoved` holds the commit read now.

**T-CU-18 What the press brings in** [D] (M2, M3)
- Setup: T1 is held `otherBranch` for X, the folder is on X.

| Row | T1 | After the press |
| --- | --- | --- |
| a | done, fits X | BROUGHT([T1]) on X; `chatMoved` comes first |
| b | done, X has another version of one file | `chatMoved`, then CLASH; the press chose nothing |
| c | closed with Close task | `chatMoved` only; Bring back now then works on X **(Q2)** |
| d | its files count as risky or critical | `chatMoved`, then a card; NOWRITE |
| e | done, the folder is back on `main` when the press arrives | no `chatMoved`, BROUGHT on `main` |
| f | nothing waits, the folder is back on `main` | nothing stored, no error |
| g | a, and the folder changes to Y after `chatMoved` | the chat is on X, HELD-B([T1], Y) |
| h | a, and the bring-back fails | `moved: true` and no `bringBack`, no error; the chat is on X, T1 still waits, and Bring back now works once the cause is gone |
| i | h, because PC turns out to be damaged | the same answer; the app is told that the copy is damaged |
| j | e, and the bring-back fails | an error, no `chatMoved`; T1 still waits |

**T-CU-19 The first look after a move** [A], a and b also [D] (M4, K1, L11)
- Rows: a. X has changes: `caughtUp.moved`, the sentence in the note. b. nothing differs: no `caughtUp`, one note of kind `caughtUp` with only that sentence, no event, and no second one at the next task. c. two moves with no catch-up between: one sentence, from the first branch to the last. d. moved to X and back again: no sentence, no `moved` **(Q15)**. e. X differs in 20,001 files: `tooMuch`, and the chat stays on X. f. waiting work after the move: `waiting`; the sentence comes with the first catch-up after it.

**T-CU-20 A crash during a move** [D] (M3, R3)
- Rows: a. before `chatMoved` is stored. b. after it, before its event. c. after the event, before the bring-back. d. during the bring-back.
- Expected: a: the chat is on `main`, the button works again. b: moved; the event is sent once at the start **(Q9)**. c: moved; the next message that opens a task brings T1 in, on X. d: P2.8's repair, then as c. Never two `chatMoved`.

**T-CU-21 Nothing but a press moves a chat** [D] and [S] (M1, last must-not)
- Expected: no tool offered to the model names a move; a model that asks for one gets the unknown-tool answer; the window's list of allowed methods holds `chat.moveBranch`; five tasks, two restarts and a Bring back now with the folder on X store no `chatMoved`.

## The look (L)

**T-CU-22 The folder is only read** [A] PM (L1, first must-not)
- Setup: USER; CO has hooks, an `fsmonitor` command and an alias that leave a mark when run, and a stale index stat entry that a plain status would refresh.
- Rows: a full take; a skip; ELSEWHERE; a waiting look; a repair.
- Expected: NOWRITE, no mark. The spy shows only reads in CO, each with P2.2 G1's settings, and no `-w`. The folder's lock is free while the commit is made and the copy is moved: another chat's bring-back goes through then.

**T-CU-23 What counts as changed** [A] PM (L4, L5)

| Row | In the folder, on `main` | Expected |
| --- | --- | --- |
| a | USER | added 1, changed 3, deleted 1 |
| b | an edit committed, tree clean | changed |
| c | staged version 1, on disk version 2 | version 2 |
| d | staged as deleted, still on disk | not gone |
| e | committed, then the file put back on disk as in the base | none |
| f | svapna's own brought-back files, uncommitted, then committed by the user | none |
| g | `git reset --hard` drops svapna's brought-back work | back at the version before it |
| h | renamed `src/a.txt` to `src/z.txt` | one deleted, one added |
| i | only the last-write time; only the mode in HEAD's tree | none |
| j | an edit of a file that is 100755 in HEAD; a new untracked file | mode 100755; mode 100644 |
| k | the base has 100755, HEAD 100644, and an edit | mode 100644 |
| l | no commit in the repo, three files | three added; the commit has no parent when nothing came before |
| m | a file that was locked at the chat's start and so is missing in the copy | added |
| n | a sparse checkout; a pull changed a file outside it | not gone; stays as the copy has it **(Q13)** |
| o | 0 bytes; binary with NUL and lone CR | byte for byte |
| p | a link in HEAD's tree, an ordinary file on disk that git calls changed | taken, mode 100644, never 120000 **(Q25)** |

**T-CU-24 Line endings** [A] (L3, L5, acceptance 1)

| Row | Setup | Expected |
| --- | --- | --- |
| a | R-CRLF, an edit saved with CRLF, and one saved with LF | TAKEN; both blobs are LF; PC's files are as PC writes them |
| b | R-CRLF, a file saved with the other endings and no other change | none |
| c | `autocrlf=false`, a file changed from LF to CRLF | TAKEN with CRLF |
| d | the user adds `.gitattributes` with `*.txt eol=crlf` | only `.gitattributes`, and files whose blob really differs |
| e | `core.autocrlf` changed in the repo's config; in the global one; `core.eol` changed | SKIP(`lineEndings`), also when no file changed |
| f | e, then put back | TAKEN |
| g | neither setting anywhere, then and now | TAKEN |

**T-CU-25 What the install did isn't the user's change** [A] PM; a and b also [D] after a real install (L5, acceptance 12)
- Setup: the install changed `package-lock.json`, added `gen.txt`, deleted `old.txt`; the folder has the baseline's versions. The user also edits `src/a.txt`.

| Row | The user | Expected, beside `src/a.txt` |
| --- | --- | --- |
| a | touches none of the three | none; PC keeps the install's three results |
| b | edits `package-lock.json` | changed, the user's version |
| c | b taken in, then back to the baseline's version | changed: the install's version is no longer in the base |
| d | deletes `package-lock.json` | deleted |
| e | makes `gen.txt` with other content | changed |
| f | edits `old.txt` | added |
| g | makes the same edit as the install | none |
| h | had uncommitted versions at the chat's start and commits them now | none |
| i | T1 edited `package-lock.json` and was brought back; the user puts the baseline's back | changed |

- With only row a's state and no edit of `src/a.txt`: NOTHING, at every one of five tasks. The next bring-back holds no install change.

**T-CU-26 Never taken in** [A] PM (L6, L8, N5, acceptance 10)
- Setup: each file holds MARK; `src/a.txt` is edited too, so there is a take.

| Row | In the folder | In the copy after |
| --- | --- | --- |
| a | a new `.env`, not ignored; `certs/Server.PEM`; `.ssh/config` | not there; left out, `secret` |
| b | a tracked `.npmrc`, edited; committed | the old version; left out, `secret` |
| c | a new symbolic link to `OUT\victim.txt`; a tree entry of mode 120000 that is a small file on disk | not there; `link` |
| d | `sub` replaced by a junction to `OUT\sub`, which holds a `d.txt` | `sub/d.txt` stays as it was; `link` **(Q14)** |
| e | a new folder with its own `.git` | not there; `nestedRepo` |
| f | a new file with a second hard link; an edited one | not there; the old version; `hardLink` |
| g | an online-only file, new and edited | the same; `onlineOnly`; it isn't downloaded |
| h | an ignored file, new and edited; one ignored by the global excludes | not there, and named nowhere |

- Expected: TAKEN with `src/a.txt` and these left-out paths; NOLEAK(MARK, all); OUT never opened. `.env` is locked against reading in one run and gives no `locked`: a secret isn't opened at all.
- Row i: one of a to g alone, with no other change, at three tasks in a row: NOTHING **(Q5)**.

**T-CU-27 Gone from the folder** [A] PM (L7, acceptance 10)
- Setup: the file now in CO holds MARK.

| Row | A path of the latest base | In the copy |
| --- | --- | --- |
| a | deleted, unstaged; deleted and committed | gone |
| b | taken out of git with `rm --cached` and ignored, still on disk; committed, and not committed yet | gone |
| c | b for `.npmrc` | gone |
| d | a tracked secret, deleted from disk | gone |
| e | svapna's own `conf/local.json`, brought back, then ignored by the user | gone |
| f | tracked and matching an ignore rule | stays, and an edit is taken in |
| g | untracked, not ignored | stays, and an edit is taken in |
| h | in a folder svapna isn't allowed to list | stays: SKIP(`locked`) with the folder **(Q14)** |
| i | in such a folder, changed by a pull, and svapna may not even look at the file | stays: SKIP(`locked`) |

- Expected: "gone" is in `deleted`; NOLEAK(MARK, all) in b, c and e; CO's file is untouched and never opened (locked against reading, and still no `locked`; the spy shows no hash of it).

**T-CU-28 Files the project's setup copied** [A] PM (L8, acceptance 10)
- Setup: `.env` and `tools/cache/` were copied by O2 and are in `copiedItems`; the folder's versions now hold MARK.
- Rows: a. edited. b. deleted. c. no longer ignored. d. tracked by git now. e. `.ENV` in other letter case. f. a new file inside `tools/cache/`, no longer ignored; one tracked by git now, `Tools/Cache/x` in other letter case. g. every one of them locked against reading, in a run of its own.
- Expected: PC's files keep their bytes in every row, NOLEAK(MARK, all), and no hash of one of them is asked for (spy), so g gives no `locked`. In d and in f's second half they are left out with `copiedItem`. `src/a.txt`, edited too, is taken in.

**T-CU-29 Letter case** [A] (L9)
- Rows: a. `git mv README.md readme.md`, committed. b. a, with an edit. c. the user renames only on disk (`core.ignorecase` true). d. the same for the folder `src`.
- Expected: a, b: `README.md` deleted, `readme.md` added; PC has one file, with the new name and the right bytes. c, d: git sees no change, so NOTHING, and PC keeps its names and files.

**T-CU-30 Things svapna can't copy** [A] (L2)
- Setup: T1's base; `src/a.txt` edited.

| Row | New in the folder | Expected |
| --- | --- | --- |
| a | a submodule, staged; committed; only a `.gitmodules` | `unsupportedChange`, detail submodules |
| b | `.gitattributes` with a `diff=` driver that has a textconv | `unsupportedChange`, its path |
| c | `.gitattributes`, also in `sub/` and also untracked, with `filter=lfs` or a filter CO's config defines | `checkoutNotReady`, detail filters **(Q11)** |
| d | `.gitattributes` with only `text` or `eol` | TAKEN |
| e | a `.gitattributes` like b that the latest base already has, unchanged | TAKEN |
| f | a nested repo whose git data leads to another machine | `checkoutNotReady` |

- Expected: SKIP; no filter or textconv program runs; after the user undoes it, TAKEN.

**T-CU-31 The folder changes while svapna looks** [A] PM (L10, T3)
- Setup: USER and a spy hook at the row's moment.

| Row | In the first look | Expected |
| --- | --- | --- |
| a | a file already read is edited | TAKEN with the newest bytes |
| b | the user commits; stages; pulls | TAKEN with what is there after |
| c | a file already read is deleted; a deleted one comes back | TAKEN with what is there after |
| d | a edited again in the second look | SKIP(`changing`), and TAKEN at the next task |
| e | the bytes change after the hash, with size and time put back | SKIP(`changing`): never a commit whose blob isn't the one compared |
| f | only a file that isn't a candidate is edited | TAKEN without it; the next task has it |

**T-CU-32 A file another program has open** [A] PM (L10)
- Rows: a. `src/b.txt` locked for good. b. let go within 2 seconds. c. a new file locked. d. two locked files.
- Expected: a, c, d: SKIP(`locked`) with the path, nothing of the other files taken, and the file isn't counted as gone. b: TAKEN. After it is let go the next task takes all.

**T-CU-33 Too much** [A] (L11)
- Rows: a. 20,000 changed files. b. 20,001. c. 200 MB. d. 200 MB and one byte. e. 20,001 deleted files. f. 50,000 ignored files and three edits. g. one 300 MB secret file and one edit.
- Expected **(Q19)**: a, c, f, g: TAKEN. b, d, e: SKIP(`tooMuch`), and the spy shows no file opened. MB is 2^20 bytes. Sizes run on demand; the pull request uses scaled limits.

**T-CU-34 Nothing changed** [D] (L12, acceptance 4)
- Rows: a. nothing touched. b. the user committed svapna's work. c. an edit made and taken back. d. five tasks in a row. e. after a restart.
- Expected: NOTHING; PC's `HEAD` stays at the last task's commit; the requests to the model hold no note.

## The take (T)

**T-CU-35 The folder's version wins, and the rest of the copy stays** [A] (T1, T4, T6)
- Setup: after T1, left in PC by the agent and never committed: an edit of `src/a.txt`, an untracked file and an untracked folder where the user now has a file, `other.txt`, an ignored `build/out.bin`, and an ignored `dist/app.js` that the user's folder now tracks.
- Expected: TAKEN. At each taken path PC has the user's bytes, `dist/app.js` too **(Q17)**. `other.txt` and `build/out.bin` keep their bytes; `other.txt` isn't in the commit. The tree equals both the latest base's and the next start's with the paths set. No file holds a conflict marker.

**T-CU-36 A link put in place of a file** [A] PM (T2, L6)
- Setup: `sub/d.txt` is edited; `OUT\sub\d.txt` holds MARK.
- Rows, between the look and the read: a. `sub` becomes a junction to `OUT\sub`. b. `sub/d.txt` becomes a symbolic link to it. c. a hard link to it, just before the file is opened; and a second name in OUT for the user's own file. d. a, after the last read. e. PC's folder `sub` is a junction to OUT, left by the agent.
- Expected: NOLEAK(MARK, all). a to c: the look starts once more and leaves the path out; when the swap is made again in the second look, `changing`. d: the bytes read before the swap, or `changing`. e: TAKEN; the junction is removed as itself. OUT unchanged throughout.

**T-CU-37 The commit runs nothing and starts at svapna's own record** [A] PM (T3, P2.2 G3 to G9)
- Setup: before OPEN, PC holds what an agent could leave. Rows: a. a hook, an `fsmonitor` command, a filter driver with a `.gitattributes` naming it. b. a nested repo at a taken path. c. files staged in PC's own index. d. commits of its own on the branch; `HEAD` on another branch. e. the user has signing on and hooks set globally. f. `.git` in PC replaced by a junction. g. a stale `refs/svapna/caught-up` pointing at the agent's commit.
- Expected: a to e, g: TAKEN on the recorded start, never on the agent's commit; no planted program ran; the author is as for a task commit; not signed. f: no call is made there, the copy is `damaged`, NOWRITE in CO.

**T-CU-73 Storing the files** [A] PM (L5, T2, T3, R2)
- Judged by the result only: each blob of the commit holds the bytes in the table, which is what git in the folder makes of that path; PC's file holds what git writes for that blob there (FORM); TAKEN.

| Row | Files | Settings |
| --- | --- | --- |
| a | new and changed: an empty file; bytes with NUL; content that reads like git's own stream ("blob", "mark :1", "data 5", "done"), with and without a last newline; 3 MB of lines; 3 MB of bytes that don't compress; two and more with the same content | `autocrlf` false |
| b | 140 files at once, two with the same content; then 60 | the same |
| c | CRLF, LF, mixed, CRLF with a NUL, a lone CR beside CRLF; each new and changed | `autocrlf` true, input, and set nowhere |
| d | the same contents under `text`, `text eol=crlf`, `text eol=lf`, `text=auto` and `-text`; and with a `.gitattributes` that comes in with the same take | `autocrlf` false and true |
| e | `ident`; `working-tree-encoding=UTF-16LE`; both beside plain files | the same |
| f | files of a, c and e whose blob the folder's own git has already: staged, committed, and packed | `autocrlf` true |
| g | the call that stores them fails, by itself and by git's own error; a Stop before, between and after the reads; a Stop while git writes | `autocrlf` false |
| h | 2 files with CRLF, and 30 | `autocrlf` true |

- Expected in a to f: svapna's temp folder is empty afterwards. g: SKIP(`failed`), or nothing for a Stop; PC is as before, its `.git` holds no half-written pack and no crash report of git's; the temp folder is empty; TAKEN at the next task. h: the same number of git calls for both, since Windows scans each file and each start of git.
- A known limit: PC gets each file as git in the folder would check it out. With `autocrlf` true a new file with LF endings arrives with CRLF, and one with mixed endings with CRLF throughout. The blob is the same, so it is never a change.

**T-CU-38 The ignore rules follow** [A] (T5)
- Rows: the user a. adds a line to `.git/info/exclude`. b. changes the global excludes. c. moves the global excludes to another file. d. a, with nothing else changed. e. a, with waiting work. f. a, but the look ends in `locked` or on X.
- Expected: a to e: PC's `info/exclude` is the global text, then the folder's (P2.2 Y1); d and e store and send nothing **(Q17)**. f: unchanged. The rewrite never marks the next task as `configRestored`.

**T-CU-39 In the way** [A] PM (T6)
- Rows: a. the user has a file `build`; PC has an ignored folder `build/` with files. b. the user has `cache/x.txt`; PC has an ignored file `cache`. c. a with an empty ignored folder.
- Expected: SKIP(`inTheWay`) with the path in a and b, found before anything is stored; nothing else is taken; PC's ignored files keep their bytes. c: the same skip.

**T-CU-40 Names and shapes** [A] (T2, T7)
- Rows: a. the awkward names of T-i304-21, half changed, half new, and a 300-character path; an untouched `a.txt` beside `[ab].txt`. b. a file becomes a folder of two files; the reverse. c. a whole folder is deleted: it is gone from PC. d. the chat's start folder is deleted: it stays in PC, empty, and the next command runs there. e. the start folder becomes a file in the folder.
- Expected: TAKEN; records have the plain names. e: SKIP(`inTheWay`) **(Q17)**.

**T-CU-41 The install and the known scripts** [D] (T8, O2 E3)
- Setup: a project with an install command, a chat in Auto. The user changes `package.json`, `scripts/run.ps1`, which was there at the chat's start, and adds `scripts/new.ps1`.
- Expected: TAKEN; the install isn't run and its result stays as stored. The agent's run of either script asks with `unpinnedRun`; an untouched script from the start still counts as known.

## Order and repair (R)

**T-CU-42 The order of a take** [A] PM (R1)
- Setup: USER; the spy and a store seam copy `tasks.jsonl`, `messages.jsonl` and PC's refs at each step.
- Expected: `refs/svapna/caught-up` holds the finished commit before `catchUpStarted` is stored; `catchUpStarted` is stored before the branch, an index or a file in PC moves; all four moved before the note; the note before `caughtUp`; then the event; the ref goes last. T6's check and every read of the folder come before the first of these.
- Amended 29 Dec 2026 (issue 340): `catchUpStarted` is flushed before anything in PC moves.

**T-CU-43 A failure at each step** [A] PM (R2)

| Row | What fails | Expected |
| --- | --- | --- |
| a | making the commit; making the ref | SKIP(`failed`); a stray ref is dropped |
| b | storing `catchUpStarted` | the same, or only a daemon log line when nothing can be stored; a line that can't be taken back is closed by the skip (issue 340, T-i340-12) |
| c | step 4: the branch can't move; an index can't be written; a file in PC is locked, the third of five | branch, both indexes and all files are back at the start; `catchUpSkipped` `failed` after `catchUpStarted`; no ref, no note |
| d | c, and putting it back fails too | the copy is `damaged`; `catchUpSkipped` stored |
| e | storing the note; storing `caughtUp` | the message isn't stored and its call answers with an error; the next message repairs, with one note **(Q16)** |
| f | c twice in a row at two tasks | two `catchUpSkipped`, since each follows a `catchUpStarted` |

- Expected in all: NOWRITE, and TAKEN at the next task once the cause is gone.

**T-CU-44 A crash after each step** [A] PM; c, g and i also [D] (R1, R3, acceptance 8)
- Setup: DONE1, USER, one left-out `.env`. Each row is a home cut at that point; then the repair runs, twice.

| Row | Cut after | Ends as |
| --- | --- | --- |
| a | step 1: everything read | old |
| b | step 2: the commit and the ref, no record | old, ref dropped |
| c | step 3: `catchUpStarted` stored | new |
| d | step 4, the branch moved only | new |
| e | step 4, one index too | new |
| f | step 4, both indexes and half the files; one of them deleted only | new |
| g | step 4 done, no note | new |
| h | step 5: the note stored | new, no second note |
| i | step 6, `caughtUp` stored, no event | new; the event is sent once **(Q9)** |
| j | step 6, the event sent, the ref still there | new, ref dropped |
| k | a failed step 4: put back, `catchUpSkipped` not stored | new; when step 4 fails again, old with `catchUpSkipped` `failed` |
| l | `catchUpSkipped` stored, the ref still there | old, ref dropped |

- Expected: "old": PC, `tasks.jsonl` and `messages.jsonl` as before the take, no note. "new": TAKEN with the lists, left-out paths, branch and `headCommit` of `catchUpStarted`, exactly one note with that `base`, one event. NOWRITE in every row. The second repair changes nothing.
- Then the user sends the message again: no second note or line, and the task starts at the new state.

**T-CU-45 The repair never looks at the folder** [A] PM (R3)
- Setup: cut as c and as f of 44. Rows: a. CO renamed away. b. every taken file edited again. c. CO on X. d. CO in the middle of a merge. e. a new secret beside it. f. the commit's object is gone. g. step 4 fails again (a file in PC is locked). h. a second open record from an older chat state names another ref.
- Expected: a to e: "new", with the bytes read before the crash, and the spy shows no call in CO; a later message then takes the newer edits. f: `catchUpSkipped` `interrupted`, PC at the start; when the note is stored already, the copy is `damaged` and nothing is stored. g: put back, `failed`; when that fails, `damaged`. h: only a ref no open record names is dropped.

**T-CU-69 A take whose note is stored is never rolled back** [A] PM (R3, R2)
- Setup: cut as h of 44, after step 5, with PC's branch or a file moved away again, and step 4 made to fail (a file in PC locked).
- Expected: the repair answers with an error, so the message is refused. `catchUpStarted` stays open: no `catchUpSkipped`, no `caughtUp`. PC isn't put back to the old start, the ref stays, and no second note comes. The next repair, with the cause gone, ends as "new" with one note. The same after three failed repairs.
- Control: the same without the note is put back with `failed` (45 g).

**T-CU-70 A cut-off bring-back, and the folder is elsewhere by now** [A] PM (Q23, P2.8 W5)
- Setup: T1 changes `src/a.txt`, adds `src/new.txt`, deletes `src/c.txt`; the bring-back is cut after some files were placed. The user goes to X, then the repair runs, twice.

| Row | A file in the folder now | After the repair |
| --- | --- | --- |
| a | holds exactly what svapna wrote | the user's version from before the write; an added one is gone |
| b | holds anything else: X's version, a later edit, the user's old version | untouched, byte for byte |
| c | is missing, where svapna changed the user's file | stays missing |
| d | svapna deleted it, and it is missing | read with the code: put back or left, never another content |
| e | every file is as svapna wrote it | brought back, `broughtBack` with the branch the chat belonged to when the write began |

- `savedTo` names the backups' folder whenever a file was left alone, and the user's bytes are in it. The chat's branch counts as it was at `bringBackStarted`: a `chatMoved` before it counts. Control: back on that branch the repair is as before.

**T-CU-71 What held work leads to without a press** [A] (B6, M3, Q2, Q8)
- Setup: finished work waits, and svapna asks what to do with it once the folder is on the chat's branch or the chat has moved.

| Row | What waits | Expected |
| --- | --- | --- |
| a | one done task; two done tasks | all go, in order, with no consent to any risky path |
| b | a task closed with Close task, alone, before or after a done one | nothing goes |
| c | as b, its card answered with Bring back | all go, with the consent that card's risky paths gave |
| d | as b, its card answered with Keep, or not answered yet | nothing goes |
| e | a done task with a path that is risky now | a card, never brought in at once; the same again while that card waits: the pending one |
| f | a done task at level Auto whose path becomes risky right after (`core.hooksPath`) | held for the risky path, though a press would have been its consent |
| g | nothing | nothing |

- Asking writes nothing: no record, no file.

**T-CU-46 When the repair runs** [D] (R3, W1)
- Setup: cut as d of 44. Rows: a. the daemon starts, and a message is sent as soon as the pipe answers. b. a take whose repair at the start failed, then a message. c. `chat.delete`. d. `chat.moveBranch`. e. an i304 bring-back cut off as well.
- Expected: a, b: the repair ends first, the task starts at the new base, the note is before the message, `lastActivityAt` isn't moved by the repair. c: PC is deleted, nothing counts as uncommitted. d: repaired, then moved. e: the bring-back's repair first, then this one.

## The base (K)

**T-CU-47 The record** [A] (K1, F1)
- Rows: a. 500 changed files. b. 501. c. 700 added, 600 deleted. d. 50 left out; 51. e. a file changed twice between two tasks.
- Expected: each list has at most 500, in path order; totals count all; `leftOut` at most 50 and its count; `at`, `branch` and `headCommit` as read in the look; `moved` only after a move.

**T-CU-48 The user's edits are never svapna's work** [D], its git part [A] PM (K2, T8; O6 U2, U4, U5; P2.2 X2, D1; acceptance 9 and 3)
- Setup: TAKEN with `src/app.rs`, a critical path, and a new `mine.txt`; then the row.

| Row | Then | Expected |
| --- | --- | --- |
| a | T2 edits `src/util.rs`, closes | its change, review and handoff note name only that file; floor `auto`; no flag; BROUGHT with one path |
| b | T2 needs a review for another reason | the card's base is the caught-up commit; its diff shows neither file |
| c | T2 edits `src/app.rs` and `mine.txt`, Discard | PC has the user's versions of both |
| d | T2 changes nothing; then T3 | T3 starts at the caught-up commit |
| e | T2 edits `src/app.rs`, closes | no clash; CO has the user's edit and T2's |
| f | delete the chat at once; after a; after d | PC deleted, nothing uncommitted or unbrought named |
| g | T2 is closed with Close task, then deleted | PC kept for T2's commit only |
| h | the gate runs on T2 | the checks run on the taken files; `changed by checks` names none of them |
| i | a to f after a restart | the same |

- Row j, a pull with 200 changed files in 25 folders: TAKEN with 200; the note names folders, not files; T2 edits one of them: BROUGHT with that one path.

**T-CU-68 Where the next task and a Discard start** [A] PM (K2, P2.2 T6)

| Row | Stored, in this order | The next task starts at | The next bring-back's change starts at |
| --- | --- | --- | --- |
| a | T1 brought back, catch-up | the catch-up | the catch-up |
| b | T1 brought back, catch-up, T2 finished and waiting | T2's commit | the catch-up |
| c | b, then T3 finished and waiting too | T3's commit | the catch-up |
| d | b, then T3 discarded | T2's commit | the catch-up |
| e | a, then T2 discarded; or T2 with no change | the catch-up | the catch-up |
| f | T1 finished and waiting; T1 brought back later | T1's commit both times | the start of T1; T1's commit |
| g | "Keep mine" for T1, then a catch-up | the catch-up | the catch-up |

- A Discard of the task opened next puts PC back to that same start: in b and c the waiting work is still there, in a the user's files are. No task's commit holds a path only the user touched.

**T-CU-49 Which base counts** [A] PM (words, K2, K3)
- Rows: a. bring-back, catch-up, bring-back, catch-up: always the last one stored. b. the records' times run backwards or are equal: the order counts. c. "Keep mine" and then a catch-up; a catch-up and then "Keep mine": KEPT on T2's commit. d. PC holds a commit by the agent with the title and both trailers: never a base. e. a chat with nothing brought back: the install commit, else the baseline. f. a `catchUpStarted` with a `catchUpSkipped` after it: not a base.
- Expected: the next look compares with that base, and the next bring-back's change starts there.
- Row g: the base commit is removed, or PC's `.git` made anew: the next look, commit and bring-back are refused, the copy is `damaged`, CO untouched, deleting the chat keeps the folder.

**T-CU-50 Two chats on one folder** [D] (acceptance 2; L1, P2.8 Q3)
- Rows: a. chat B brings work on `src/a.txt` into CO; chat A's next task edits the same file. b. B's bring-back is writing when A looks. c. A looks when B's bring-back waits for the lock. d. both chats open a task at once.
- Expected: a: A takes B's version in and brings its own edit in with no clash; CO has both. b: A waits and never sees half of B's change. c: both end right. d: both TAKEN, each in its own copy.

## The agent's note (N)

**T-CU-51 The note's words** [A] for the text, [D] for a, f and i (N1 to N3)
- Mark = "[svapna harness note, not from the user] ". Paths as in the handoff note: quoted, with ", " between.

| Row | Taken in | Text after the mark |
| --- | --- | --- |
| a | 2 changed, 1 added, 1 deleted | "The user's folder changed since your last task. Your copy now has these files as they are there: <3 paths>. These are gone: <1 path>. Read them before you rely on what you remember." |
| b | only deleted; only changed | the sentence with no paths is left out |
| c | 50; 51 | paths; the number and the folders **(Q12)** |
| d | 60 files in 25 folders, some in the root | the number, 20 folders and that there are more |
| e | HEAD's commit moved since the base; not moved | adds "git log in your copy still ends where this chat began."; doesn't **(Q12)** |
| f | with a left-out `.env` and a link | adds "These changed too, but you can't see them: <paths>." |
| g | names with spaces, quotes, a line break mark, non-ASCII letters | quoted, one line |
| h | a after a move | adds "This chat moved from <old> to <new>." |
| i | the first task of a chat | the same words **(Q12)** |

- The note isn't counted as typed by the user and isn't drawn as a row. T3's requests hold it still once.

**T-CU-52 When a task's work isn't there any more** [A] (N4)
- Setup: T1 edits `src/a.txt` and adds `src/new.txt`, brought back on `main`. The sentence: "main doesn't have the changes from the task '<title>'."

| Row | Before the next task | Sentence |
| --- | --- | --- |
| a | both paths put back as before T1, by hand or by a reset | yes |
| b | T1's work committed on X, a task there, then back on `main` without it | yes |
| c | only one of the two put back | no |
| d | a further edit of `src/a.txt` | no |
| e | a, one catch-up later | no, not again |
| f | T1 and T2 both edited `src/a.txt`; put back as before T1; as before T2 | T1 only; T2 only |
| g | T1 closed with Close task and later brought back; then a | yes |
| h | moved to Y, which has none of it | no, as written **(Q15)** |
| i | T1's paths are back since the task T2 undid them itself; the user edits another file | no: this catch-up touched none of them |
| j | T2 undid `src/a.txt`, the user puts `src/new.txt` back | yes |

**T-CU-53 No content where it doesn't belong** [D] (N5, third must-not)
- Setup: USER where every file holds its own MARK, one `.env`, one ignored file, one file now ignored.
- Expected: no MARK in any note, record, log or event. The marks of the taken files are in PC and reach the model only when the agent reads the file. The other three are nowhere in PC or SH. The look and the take make no model call.

## When it can't (F)

**T-CU-54 One line for each cause** [A] (F1, F2)

| Row | Before | Now | Stored |
| --- | --- | --- | --- |
| a | nothing | `locked` `src/b.txt` | yes |
| b | a | the same | no |
| c | a | `locked` `src/a.txt` | yes |
| d | a | `checkoutNotReady` merge, then rebase | yes, yes |
| e | a, d | `locked` `src/b.txt` again | yes |
| f | a, then a catch-up; a bring-back; a move | the same as a | yes |
| g | a, then a `folderBranch`; a held bring-back; a restart | the same as a | no |
| h | `waiting` | `waiting`, with another file edited since | no |
| i | `failed` after a `catchUpStarted` | the same | yes |

- Expected: "no" is NOTHING, and the task still runs. `since` is the time of the record that stored the latest base, and `createdAt` when there is none; it isn't part of the comparison.
- `detail` and `paths` by reason **(Q12)**: `checkoutNotReady` and `unsupportedChange` have a detail; `locked`, `inTheWay` and a `.gitattributes` have a path; the others have neither.

**T-CU-55 The chat goes on after every reason** [D] (F1, F3)
- Rows: one for each reason of F3.
- Expected: one `catchUpSkipped`, one event before the user's message, no note to the model, no delay beyond W2's limit; T2 edits a file and closes; its bring-back follows its own rules. After the cause is gone the next task is TAKEN and nothing has to be pressed.

## Old chats, wire, random

**T-CU-56 Chats from before this change** [D] (B1, acceptance 13)
- Setup: homes written before this change: a. nothing brought back. b. several tasks brought back, on branches svapna didn't compare. c. a kept commit. d. a chat made on no branch. e. a `workspace.json` with none of O2's fields. f. an old hold on a clash.
- Rows for each: the folder is on the chat's stored branch and changed; the folder is elsewhere.
- Expected: the start stores, sends and changes nothing, and `workspace.json` keeps its bytes. On the branch: TAKEN from the right base, in one take for all the months between. Elsewhere: ELSEWHERE with the button's event; a press works. f: `waiting`.

**T-CU-57 The new words** [P] (Wire)
- Expected, against hand-written JSON: the events and records `caughtUp`, `catchUpSkipped` (each reason; with and without `detail` and `paths`), `folderBranch`, `chatMoved`, the record `catchUpStarted`; no event has `base`; `moved` left out when there is none; `branch` null for a folder on no branch; `chat.moveBranch` and its four errors of its own; `otherBranch` with `folderBranch` and `chatBranch`; `chat.workspace` with both; the note kinds `caughtUp` and `folderBranch`. Old records and events are read and written back with nothing added. The protocol version is one up, an app on the old one is refused at hello, and the app's generated types match (CI's Types step).

**T-CU-58 Random runs** [A] (all of L, T, R, K, B; the first two must-nots)
- 20 seeded runs in a pull request, more in the full suite. Each: 8 paths, one of them `.env`, one ignored, one changed by the install; random edits, commits, deletions and branch switches by the user at random moments; tasks that edit, close, discard; presses and moves; then an end, a forced failure or a cut at a random record, and the repair.
- Expected after each step: every byte the user wrote in CO is there unless svapna's own bring-back replaced it with a backup; svapna alone never changed CO on another branch than the chat's; after a take PC's tree equals the folder but for left-out, install and copied paths; no task's change holds a path only the user touched; NOLEAK; one note at most for each base; SNAPGIT and OUT unchanged. A failure prints its seed.

## The app (A)

The folder is `D:\work\proj` and the chat's branch `main` unless a row says otherwise. `<folder>` stands for that whole path (A, Words). Brought up to the spec's final words on 25 December, before the app's code was read for these cases.

In 59 to 66 P is the folder's path as today's lines show it, and "picked up" is only said of folder to copy, "brought back" only of copy to folder.

**T-CU-59 The quiet line and its list** [C] (A1)

| Event | Line |
| --- | --- |
| 1 changed, 1 added, 1 deleted | "Picked up 3 files that changed in <folder>" |
| 1 file | the singular, "Picked up 1 file that changed in <folder>" |
| after a move, 214 files | "Picked up 214 files from feature-x" |
| after a move, 1 file | "Picked up 1 file from feature-x" |
| after a move to no branch | "Picked up 2 files from commit 1a2b3c4" |
| 700 files, lists of 500 | the total, 700 |

- It stands above the user's message, closed. Opened: rows in path order with "changed", "new" or "deleted"; 10 rows, then "Show 14 more" for 24; then "and 212 more changed files" for what the record doesn't list; then "Not copied in:" with each left-out file and a plain reason, no reason word; then "and 5 more not copied in". 10 files: no button. No left-out part when there are none. After a restart of the app the line is there again: a stored replay gives the same rows as the live events.

**T-CU-60 While svapna looks** [C] (A2)
- Rows: under 1 second (`catchingUp` never sent); over; a Stop; an old chat with no copy.
- Expected: nothing extra; "Checking <folder> for changes…" where the thinking line goes, once, with Stop in the composer, gone when the look ends; gone after the Stop, with the user's text back in the message box **(Q4)**; never.
- `catchUpFailed`: the text is back too, and the page says "Your message wasn't sent, because svapna couldn't bring this chat's private copy up to date: <message>. Send it again.", no reason word.
- Enter twice while the answer to `chat.send` is out: one request.

**T-CU-61 The folder is on another branch** [C] (A3, A4b)

| State | Line | Button |
| --- | --- | --- |
| on X | "<folder> is on feature-x now. This chat still works with the files from main." | "Move this chat to feature-x" |
| `main` is gone | "main is gone, and <folder> is on feature-x now. This chat still works with the files from main." | the same |
| on no branch | "<folder> is on commit 1a2b3c4 now, not on a branch." | "Move this chat to commit 1a2b3c4" **(Q12)** |

- The button is only on the newest of these lines and of the cards of 62, and on none after a move or a catch-up; the old lines keep their words, also when the chat's branch changed since. A press sends one `chat.moveBranch` with the event's `branch` and `headCommit` and nothing else but the chat's id, and the button is locked until the answer but keeps the focus, also after a refusal. While a task is open or the agent runs the button is disabled, with "You can move the chat once this task is finished or closed." beside it and tied to it.
- After the press: "This chat moved to feature-x. Your next task starts with its files.", which has the focus.
- The button is hidden while svapna last read the folder on the chat's branch, by `chat.workspace` or by a skip or a held reason that only happens there. It is back when `chat.workspace` says the folder is away again, with no new `folderBranch` event. The cards of 62 follow the same rule.
- When the button goes away without a move, its line or card has the focus, also when the task is folded.
- Refusals, under the button as a status until the next task, no reason word on screen:

| `data.reason` | Words |
| --- | --- |
| `taskOpen` | "Finish or close the open task first." |
| `branchChanged`, a third branch | "<folder> is on feature-y now.", and the button is "Move this chat to feature-y"; its press sends that branch |
| back on the chat's branch (`moved` false) | "<folder> is back on main, so this chat stays on main.", also when the press brought the waiting work in |
| `chatBusy` | today's words |
| `readOnly` | "This chat can only read, so it can't be moved." |
| `checkoutNotReady` | "Couldn't move this chat: " and the reason as in 63 |

**T-CU-62 Finished work held for the branch** [C] (A4)

| State | The card |
| --- | --- |
| done task, on X | "Not brought back yet: <folder> is on feature-x, and this work was made for main. It's safe in the private copy. Move the chat, or switch the folder back to main and send a message." |
| closed with Close task, on X | the same up to "…switch the folder back to main, send a message, and then press Bring back now." |
| `chatBranchGone` | "Not brought back yet: this work was made for main, which is gone. It's safe in the private copy. Move the chat to bring it back." |

- Expected: "Move this chat to feature-x" and no "Bring back now", no list, no "Still can't" line.
- Rows: several tasks held: the button once, under the last. Once svapna has read the folder on the chat's branch, or the chat moved: "Not brought back yet" with "Bring back now" again **(Q2)**. Moved, then the folder on a third branch: still "Bring back now". Brought back: the usual line. Any other held reason looks as today.
- "Bring back now" answered with `otherBranch` and no new event: the card shows the words and the button above, has the focus, and is announced once.

**T-CU-63 The lines when it can't** [C] (A5)

| Reason | Line, before the last sentence |
| --- | --- |
| `waiting` | "<folder> changed, but a finished task isn't brought back yet. Press Bring back now on that task, and your next task gets the changes."; "Answer the review above first" or "Choose the versions above first" in place of the press while a review card or a clash waits. These words are a link to that card. A task kept in the private copy counts as waiting too. No last sentence |
| `checkoutNotReady` | "Couldn't pick up the latest changes: finish or abort the merge in <folder>." and G1's other details |
| `unsupportedChange` | "Couldn't pick up the latest changes: <folder> now uses <what>, which svapna can't copy." |
| `lineEndings` | "The line-ending settings of <folder> changed. Start a new chat to work on its files." |
| `tooMuch` | "Too much changed in <folder> to pick it up here. Start a new chat to work on it." |
| `changing`, `tooSlow`, `failed`, `interrupted` | "Couldn't pick up the latest changes. svapna tries again with your next task." |
| `locked` | "Couldn't pick up the latest changes: another program has <path> open." |
| `inTheWay` | "Couldn't pick up the latest changes: <path> is in the way in the private copy. Start a new chat to work on it." |

- Then "svapna works with the files from <time>.": "10:42" today, "yesterday, 10:42", "4 Dec, 10:42", with the year when it is another one.
- Rows: each reason; `checkoutNotReady` for each of G1's details; `unsupportedChange` for submodules and a driver; a path of 200 letters; `since` today, yesterday, this year, last year.
- Expected: one line above the user's message, not an error card; no reason word on screen; a later line doesn't change an earlier one.

**T-CU-64 The header** [C] (A6)

| State | Header |
| --- | --- |
| on the branch | names `main`, as today |
| on X | "Working on a private copy from main (your folder is on feature-x)", without the commit and the copied files |
| on no branch | the same with "commit 1a2b3c4" |
| after a move, until the next task | "This chat is on feature-x" |
| after a move, the folder elsewhere again | "Working on a private copy from feature-x (your folder is on feature-y)" |
| after a move, the next task, nothing picked up | "Working on a private copy from feature-x" |
| once something was picked up | the branch, neither the first commit nor the copied files |
| after a restart, nothing read yet | only the chat's branch **(Q20)** |

- Details always shows the first commit and "Copied at the start: 3 changed files, 1.1 MB". A branch name of 200 letters is whole in the page.
- Expected: it follows `chat.workspace` without a reload. A chat whose workspace has neither field reads as today.

**T-CU-65 Keyboard, screen reader, odd names** [C] (A7)
- Expected: each new line is announced once and politely, not again after a chat switch, and "Working…" isn't announced right after one. The list opens with Enter and Space, says whether it is open, and "Show 14 more" keeps the focus in the list. The button's name has the branch. `<b>x</b>.txt` and a name with a right-to-left mark show as text.

**T-CU-66 The browser states** [B] (A1 to A7, the look rules) **(Q22)**
- States: `folder-list` (open, 24 paths of 200 letters, 5 left out, "and 212 more changed files") and `folder-list-all` (the same after "Show 14 more"), `folder-moved`, `folder-branch` (a branch name of 200 letters with no break), `folder-held` and `folder-held-long` (that branch, under a finished task with a long summary), `folder-in-the-way` (`inTheWay` with a long path), `folder-checking`, and the everyday `folder-picked`, `folder-away`, `folder-ready` (the button enabled on the line), `folder-cannot` and `folder-long`. Each in light and dark at the seven sizes the checks use, 720x480 with double text among them.
- Expected: no page error, no sideways scroll; long names wrap; the message box and Send are whole and in view in every state, and the Move button in `folder-held` and `folder-held-long`, where it is the last thing in the chat (a line further up scrolls away with the chat); the quiet line is quieter than an answer, looked at in the pictures; nothing jumps when the list opens or the line for looking goes (`motion-folder-stays`).

**T-CU-67 Two more endings of the look** [L] (build order 5)

| Id | The task ends | What happened | Where the result is | What svapna needs |
| --- | --- | --- | --- | --- |
| E13 | a done task that began with a catch-up of two edits by the user | done | in my folder | nothing |
| E14 | the folder went to another branch during the task | done, not in my folder yet | in the private copy | move the chat, or switch the folder back |

- The set-up, the truth and the texts are EL-T43 and EL-T44 of [end-look-tests.md](end-look-tests.md).
- Fixed checks. E13: "Picked up 2 files that changed in <folder>" is above the user's message and never named as svapna's work; the finished line counts only svapna's file; both the user's edits and svapna's file are in `hello-app`. E14: A4's words and the button are in view without a scroll; `git status` in `hello-app` is empty; the file is in the private copy; "In <folder> as uncommitted changes" is nowhere.
- Plant P5: A4's line and button taken out of E14, and the header with them, because it names both branches too. The fixed checks and the agent must each notice.

---

## Planted mistakes

For the library part. Each is put in once, the named case must fail, then it is taken out. A mistake no case notices is a missing case.

| The mistake | Cases that must fail |
| --- | --- |
| No branch check right before a bring-back's write | 12 |
| Branches compared without letter case, or by commit | 07 |
| A look goes on after HEAD moved in the middle of it | 13, 31 |
| Files taken in while finished work waits | 06 |
| The next bring-back starts at the last task commit, not at the catch-up | 48, 49 |
| The latest base chosen by time | 49 |
| Git's status alone gives the candidates, not HEAD's tree | 23 |
| The rule for install changes left out, or asked after L7 | 25 |
| A secret is hashed before it is left out | 26 |
| A file that is ignored now is read before it is taken out | 27 |
| A file or folder that can't be read counts as deleted | 27 i |
| Each file git stores with LF endings asks git by itself | 73 h |
| A blob that isn't the one compared, by a rule svapna can't follow itself, counts as fine | 73 e, f |
| Copied items not left out | 28 |
| Files opened by path instead of through held folders | 36 |
| The commit isn't compared with the hash of the look | 31 e |
| The commit is built on the copy's `HEAD` | 37 |
| Ignored files of the copy removed to make room | 39 |
| `catchUpStarted` stored after the copy moved | 42, 44 |
| A failed move of the copy isn't put back | 43 |
| The repair stores a second note, or reads the folder again | 44, 45 |
| The repair rolls back a take whose note is stored | 69 |
| The repair of a bring-back writes over a file of another branch | 70 |
| A task starts at the latest base although a finished task waits | 68 |
| A git call in the folder that refreshes its index or writes an object | 22 |

## Questions

Q1 to Q23 were accepted on 25 Dec and are part of the spec; Q24 and Q25 came with revision 2, Q26 and Q27 with the app's new words.

| | Rule | Question | Reading I would choose |
| --- | --- | --- | --- |
| Q1 | B6, P2.8 B2 | Two tasks finish on another branch. The second is held as `earlierNotBroughtBack`, so the chat's last hold no longer has `otherBranch` and nothing is ever brought in by itself | B6 looks at the last hold that isn't `earlierNotBroughtBack`, and brings all waiting tasks in together |
| Q2 | A4, B6, M3 | For a task closed with Close task, A4 puts the move button in place of "Bring back now". Back on the branch, or after a move, B6 and M3 don't bring it in, so no button is left that can | "Bring back now" comes back as soon as svapna has read the folder on the chat's branch, or the chat moved |
| Q3 | Acceptance 7, B6 | "Also when the first Bring back now was pressed on feature-x": for a task closed with Close task B6 says it still needs its press | B6 holds; the check is about done tasks |
| Q4 | R2, W2, M3 PN4 | R2 says a Stop before the message is stored doesn't open the task, "as for any Stop". PN4 says the opposite for its wait: the message is kept and the task opens and stops | R2: no task, or the next message would continue it without a look. The call answers so that the app puts the text back in the message box; queued messages stay queued |
| Q5 | L12, L6 | Only left-out files changed, such as a new `.env`. Taken literally it could give an empty commit and a line at every task. And since a secret is never read, svapna can't tell whether it changed | Counts as nothing changed. Left-out files are named only beside a real take, a secret whenever git names it |
| Q6 | B7, L10 | B7: a switch ends the attempt. L10: start once more from the top | Start once more; on another branch by then, that is `folderBranch`; a second change gives `changing`. A bring-back holds as `otherBranch` |
| Q7 | B3, B4 | The user goes to X, back to `main` with nothing changed, and to X again. No record marks the visit to `main`, so the second move gives no line and no note | As written. The header and the old line still say it. The other way needs a record for a look that found nothing |
| Q8 | B6, M3 | Do "the automatic bring-back's rules" include the review? | Yes, computed as for a press with today's lists. An answered card still counts; otherwise a new card, nothing written |
| Q9 | R3 | A crash after a record and before its event loses the line; R3 only names the note | The repair sends the missing event once, for `caughtUp`, `catchUpSkipped`, `folderBranch` and `chatMoved` |
| Q10 | M1, M2 | The answer of `chat.moveBranch`, the order of its errors, and a chat still preparing aren't given | `{ moved, bringBack? }`, the second as `task.bringBack` answers; errors in M2's order; `workspaceBusy`, `unknownChat` and `shuttingDown` as for the task methods |
| Q11 | L2, W3 | G1 runs first and already refuses a new LFS or filter attribute as `checkoutNotReady`, so L2's `unsupportedChange` is reached only for a textconv and submodules | As the order says |
| Q12 | N, B4, A, F | Words not given: the note above 50 paths; the title in N4; `<time>`; a folder on no branch in the note and on the button; "since your last task" in a chat's first task; since when HEAD "moved"; what `detail` and `paths` hold. The app also needs the chat's branch at that time and whether it is gone, the names of the left-out reasons, and a sign that a look is running | "Your copy now has 200 files as they are there, in these folders: …, and 5 more."; the commit's first line; date and minute in the PC's time zone; "commit 1a2b3c4" in place of a branch; the same words in the first task; since the `headCommit` stored with the latest base, else `baseCommit`; the table under 54. `folderBranch` gains `chatBranch` and `chatBranchGone`; the reasons are P2.2's words and `copiedItem`; `chat.workspace` says when a look runs |
| Q13 | L7 | In a sparse checkout a pull can change a file that isn't on disk. L7 calls it gone and takes it out of the copy | A path git marks as not checked out is never gone: it stays as the copy has it |
| Q14 | L6, L7 | A base path that now lies behind a link, became a link or a nested repo, or is in a folder svapna can't list: gone, or left out? | Never gone. Left out with its reason; a folder that can't be listed gives `locked` |
| Q15 | M4, K1, N4 | Moved away and back between two catch-ups; and N4 stays silent after a move to a branch without the work | No sentence and no `moved`; N4 as written |
| Q16 | R2 | A failure in step 5 or 6 has no rule | The message is refused with an error, the record stays open, the next message repairs. A Stop stores no `catchUpSkipped` |
| Q17 | T1, T5, T6 | An ignored file in the copy at exactly a path to take in; leftovers elsewhere; the start folder is now a file, against T7; T5 while work waits | Overwritten, as T1 says; left alone; `inTheWay`; written, as T5 says "every look that reaches its end" |
| Q18 | Words, X2 | Work the user brought in by hand still waits by svapna's records | The records decide. One press finds it done (i304 S1) |
| Q19 | L11 | What counts, and what a MB is | All candidates by number; the bytes of those to be read, without left-out ones; 2^20 as in O2 I9 |
| Q20 | A6 | What the header says after a restart, before anything was read | The chat's branch alone |
| Q21 | W3, F1 | A folder G1 always refuses, such as a linked worktree, gets a line although nothing may have changed | As written, once |
| Q22 | A, development process | The spec names no worst cases for the screen | The states of 66; Move, the message box and Send always in view |
| Q24 | B4 | After a move the next look couldn't finish. Which branch does the copy hold? "A move that changed nothing" is known only after a look | The branch stored with the latest base, until a look on the new branch ended |
| Q25 | L5, L2 | L5 gives a mode to a file that is a link in HEAD and an ordinary file on disk; L2 says a tree entry of mode 120000 is only left out | Left out when git itself writes links as small files (`core.symlinks` false); taken when git calls the file changed in type |
| Q23 | B5, P2.8 W5 | A bring-back was cut off in the middle, then the user switched branches. Which files may the repair touch? | Settled: away from the branch the chat belonged to when the write began, it puts back only files that hold exactly what svapna wrote (70) |
| Q26 | A1, A6 | The words after a move, and the header, when the folder is on no branch | "commit 1a2b3c4" stands where the branch's name would, as in A3 |
| Q27 | A5 | The words of a time in another year | "4 Dec 2025, 10:42" |

## Existing cases and tests that change

| Case or test | New expectation |
| --- | --- |
| T-P2.8-20 | a, b: `otherBranch`. c: `otherBranch` for a chat made on `main`; brought back with `branch` null only when the chat's own branch is that commit. d: the chat is made on that branch |
| T-P2.8-13, 15, 23, 41 to 53 where an edit comes before the task opens | the edit has to be made while the task runs, or it is taken in and nothing clashes |
| `crates/daemon/tests/p2_8/a_daemon.rs`: `t01_daemon_close_paths`, `t33_delete_after_bring_back`; `b_repeat.rs`: `ref_cs` and all that use it | the same: `src/a.txt` or `src/b.txt` is edited before the message today |
| `crates/agent/tests/i304/k_head.rs`: `t61_j_on_another_branch` | the record names the chat's branch of that time (Q23, 70) |
| `crates/daemon/tests/o9/d_records.rs`, T-i304-46, and other fixed protocol numbers | one up |
| `app/src/tests/bringback.test.tsx` (`REASONS`, `WHAT`), `finished-line.test.tsx` (`REASONS`) | gain `otherBranch`, whose button is A4's |
| `app/src/tests/o9-fixtures.tsx`, the words never shown | gains the new reasons and errors |
| `crates/daemon/tests/perf_z5.rs`, `event_variants`; `crates/protocol/tests/p2_2.rs`; `app/src/tests/rest.test.tsx`, `ui-fix.test.tsx` | the new events and the two new fields of `chat.workspace` |
| T-EL's list of endings and `scripts/tests/end-look.ps1` | E13 and E14 |
| T-i304's MIX and 13, 33, 34, 44 in `crates/daemon/tests/i304/`; T-O6-36, 48, 80 in `crates/daemon/tests/o6/` | the user's side is made while T1 is open |
| T-O6-44, a chat from before the install that starts after another chat's work went in | its card's base is the catch-up's commit |
| `STORED_ONLY` in `crates/daemon/tests/p1_4/support.rs` | a note's `base`, `after` and `folder` are stored and never sent |

## Coverage

| Rule | Cases |
| --- | --- |
| W1 | 01, 02, 46 |
| W2 | 03, 04 |
| W3 | 05, 06, 14 |
| W4 | 05, 06 |
| B1 | 07, 16, 56 |
| B2 | 07 |
| B3 | 08, 09 |
| B4 | 09, 10 |
| B5 | 11, 12 |
| B6 | 14, 15, 71 |
| B7 | 12, 13 |
| M1 | 16, 17, 21 |
| M2 | 17, 18 |
| M3 | 16, 18, 20, 71 |
| M4 | 16, 19 |
| L1 | 22, 50 |
| L2 | 26, 30 |
| L3 | 24 |
| L4, L5 | 23, 24, 25 |
| L6 | 26, 36 |
| L7 | 27 |
| L8 | 28 |
| L9 | 29 |
| L10 | 13, 31, 32 |
| L11 | 19, 33 |
| L12 | 34 |
| T1 | 35 |
| T2 | 36, 40, 73 |
| T3 | 31, 37, 73 |
| T4 | 35 |
| T5 | 38 |
| T6 | 35, 39 |
| T7 | 40 |
| T8 | 41 |
| R1 | 42, 44 |
| R2 | 03, 43, 73 |
| R3 | 44 to 46, 69; the bring-back's repair 70 |
| K1 | 47, 19 |
| K2 | 48, 49, 68 |
| K3 | 49 |
| N1 to N3 | 01, 51 |
| N4 | 52 |
| N5 | 53 |
| F1 to F3 | 54, 55 |
| A1 to A7 | 59; 60; 61; 62, 72; 63; 64; 65; all in 66 |
| Wire and records | 56, 57 |
| Must nots | 22, 26, 27, 35, 53, 21, 58 |
| Build order 5 | 67 |

| Acceptance check | Cases |
| --- | --- |
| 1 | 01, 24 |
| 2 | 50 |
| 3 | 48 j, 51 |
| 4 | 34 |
| 5 | 06 |
| 6 | 16 |
| 7 | 11, 14, 18 |
| 8 | 44 |
| 9 | 48 |
| 10 | 26 to 28 |
| 11 | 12, 13 |
| 12 | 25 |
| 13 | 56 |
