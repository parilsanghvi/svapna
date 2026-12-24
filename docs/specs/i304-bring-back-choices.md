# Spec i304: choose in place when a bring-back clashes

24 Dec 2026, [issue 304](https://github.com/parilsanghvi/svapna/issues/304). Paril decided two changes: for a file that clashes, choose "Keep mine" or "Use svapna's" in the chat; a file that is already the same counts as done. The same day Paril approved this spec, with K6 as below. Amends [P2.8](p2.8-bring-back.md) B4, G2, G3, W1, W2, W5, Q2, N1, H1 to H3, Q6, Q15, R1.1, R2.2, R2.3 and A-3; P2.2 T6, G4, K6 and X2; O6 U2 and U4 (their "last brought-back commit" reads `base` below). Syncing the folder into the private copy at a task's start is the next design, not this one.

## Why

On 10 December a task was held because the folder and svapna each had their own `package-lock.json`. Bring back now could only repeat the refusal. The user had to sort the file out by hand.

## Already the same (S)

- **S1** At G2 and G3, a path whose file in the checkout already hashes to the change's postimage (or is already gone, for a delete) is **done**: it isn't a clash, isn't written, isn't backed up, and is skipped by W2's restore and W5's repair. This holds for the automatic bring-back too. The hash is G2's own, so line endings never make a file look different.
- **S2** G1, G4, G5, G7, Q4 and C3 run first and on every path, done ones included.
- **S3** `broughtBack` lists done paths with the others, with their hashes. When every path is done, nothing is written and `broughtBack` is stored straight away.

## Clashes (C)

- **C1** A clash is a path that fails G2 or G3 and isn't done. All of a change's clashes are found in one pass and held under one new reason, `clash`. New holds no longer use `changedSince` and `addedExists`; stored ones stay readable and are drawn as today until the next press.
- **C2** The held record and event carry `clashes: [{ path, kind, mine, theirs }]` in path order, and `total` and `others`: the number of files in the change, and how many of them would be written apart from the clashes. `kind` is `changed` (edited since svapna last saw it), `exists` (svapna added it, and one was already there) or `deleted` (the user deleted it). `mine` and `theirs` are the blob hashes of the user's version and svapna's, null when there is none. No file content is in the record.
- **C3 No choice.** A name on disk that differs only in letter case, and a file where the change needs a folder or the other way round, are held under a new reason, `pathConflict`: "Rename or move <path> in your folder, then try again." When the change itself turns a file into a folder (or back), that is fine unless one of those paths clashes; then it is `pathConflict` too. A link, `unsupportedChange` and `checkoutNotReady` hold as today. A clashing file with more than one hard link or one that is online-only is held as `pathConflict` as well, with "Make <path> an ordinary file on this PC, then try again."; one that doesn't clash goes on as today. A file svapna can't read, for example because another program has it open, is held as `checkoutNotReady`, with the path in its detail. Letter case counts for the file's own name, not for its folders. When any of these holds, no choice is shown.
- **C4** R1.1 compares `clashes`, `total` and `others` too, so a file that changed again is a new hold, and the same one isn't stored twice.

## The press (P)

- **P1** `task.bringBack` gains `choices?: [{ path, keep: "mine" | "svapna", mine, theirs }]`, the hashes the user was shown. Every clash needs a choice; without one the call holds again with the list.
- **P2 Fresh check.** Under the checkout lock everything is checked again. A choice counts only if both versions still hash to its `mine` and `theirs`, so a later task's change to the same file is never accepted unseen. If a chosen file has changed in any way but one, nothing is written and the task is held with the new list. The one exception: the file is now done (S1), and its choice is ignored. A chosen file that the user has put back as svapna last saw it is in the new list too. A choice that fits a file with no clash is followed.
- **P3** A path that isn't in the change, or is named twice, is refused as `badChoice`. `badChoice` and `keepNeedsAll` (K4) are `-32602` with `data.reason`, `badChoice` first, and are checked after `chatBusy`, `readOnly` and `noTaskToBringBack`, before anything is stored.
- **P4 Review first.** O6 U5 runs before anything is written, as for any press. Choices are never stored on a review card. If a press with choices opens a card, nothing is written; when the user approves the card, the change is held on `clash` if it still clashes, the card stays answered, and the next press needs choices but no second card. The app still has the choices made before, so they are selected again where both hashes match.
- **P5** The automatic bring-back never chooses. Only the user's press carries choices, never a tool.

## Use svapna's (V)

- **V1** The user's file is backed up first and kept 30 days (W4). It is then written by the same staging and placement as every other path (T-P2.8-17), so W2's check, the restore on failure and the crash repair cover it.
- **V2 What W1 stages.** The patch holds only the paths to write, without done and kept ones. The staging copy starts from the change's own preimages out of the private copy, written with the checkout's own line endings, not from the user's file. Before placing, each path must still be what P2 saw: the backed-up bytes, or nothing there.
- **V3 Putting back.** For a file the user had deleted, putting back means removing the one svapna just placed. Q2 compares with what P2 saw on that path, so an untouched user's file is never copied a second time.
- **V4** N1 becomes: never replace bytes svapna has not backed up, and never replace a file that differs from the preimage without the user's choice for exactly those bytes.
- **V5** The line then says where the replaced versions are: "Your versions of 1 file are kept until 23 January in <folder>." It counts only files that had a version to keep.

## Keep mine (K)

- **K1** The path is left out of what is written to the folder. The user's file isn't touched.
- **K2 The private copy takes the user's version.** svapna makes one **kept commit** on the chat's branch, on top of the newest task commit brought back, that sets each kept path to the user's bytes (or removes it, when the user deleted it). Its blob must hash to `mine`, cleaned with the checkout's own line-ending settings as G2 does. It isn't a task: no task record, no gate, no review. Title "svapna kept", trailers `svapna-kept: true` and `svapna-chat: <id>`. When the tree would be the same as the task commit's, no commit is made.
- **K3 Reading and writing safely.** The user's file is read through T-P2.8-17's held folders and never through a link, because these bytes reach the model. In the private copy, P2.2 G1, G3, G4, G5 and G9 apply as for any commit, and a link or nested repository the agent left at a kept path is removed, never followed.
- **K4 When.** "Keep mine" is accepted only when no task is open. A press always covers every finished task that waits, so it covers the chat's newest task commit. Otherwise a later task's commit would still hold svapna's version, and the next bring-back would replace the user's file with no press. Refused as `keepNeedsAll`: "Finish or close the open task first."
- **K5 The new base.** `broughtBack` stores the kept commit as `base`, only when one was made. The start of the next change (B4) and of the next task (P2.2 T6) is the last one stored in `tasks.jsonl`, by order and not by time, among the task commits and these bases. X2's uncommitted check compares with that start, and G4 requires the latest base to exist. So the user's version never shows up as the agent's change, never raises `agentCommitsFolded` or a review card, and survives a Discard.
- **K6 Never copied:** a secret file (P2.1's definition), and any file the checkout's own rules ignore, also one O2 was told to copy. The kept commit sets such a file back to its version at the start of this bring-back's change (B4): gone if svapna added it, the earlier version if git tracks it. So svapna's change to it is dropped. P2 still checks the user's file against `mine`, and svapna keeps no backup of it.
- **K7 The agent is told.** One harness note of kind `kept`: "[svapna harness note, not from the user] When the last task's changes went into the user's folder, the user kept their own version of these files: <paths>. Your copy now has their version. Read them before you rely on what you wrote there." Paths are written as in CH1's handoff note. K6's files get their own sentence: "The user kept their own version of these files, and you can't see it: <paths>. Don't create or change them again unless the user asks." Either sentence stands alone when the other has no files, and the mark at the start comes once. The app doesn't draw this note; the task's line already says it.
- **K8** The checks never ran on this mix. The line says so: "You kept your own version of 1 file. svapna's checks didn't run with it."
- **K9 All kept.** When every changed path is kept or done, nothing is written to the folder, K2 still runs, and the task counts as brought back. Without a kept path the line is the usual one, because the changes are in the folder. With one it reads "Nothing was written to <folder>. You kept your own version of 2 files."

## Order and repair (R)

- **R1** Under the checkout lock: (1) check everything, back up each file to be replaced and each kept file but K6's, and make the kept commit without moving the branch, held by a ref of svapna's own; (2) store `bringBackStarted` with the paths to write, the done paths, the choices, the backup folder and the kept commit; (3) write and check the folder (W1, W2); (4) move the branch, both indexes and the working tree of the private copy to the kept commit; (5) store `broughtBack`; (6) store K7's note, send the event and drop the ref.
- **R2** A failure in 1 leaves nothing stored and nothing changed, and the press answers with an error. A file that changes between 1 and 3 is a new `clash` hold with a fresh list, always stored. A failure in 3 restores the folder, as today. A failure in 4 puts the folder back, and the private copy's branch, indexes and working tree back to the task commit, and holds the task as `applyFailed`; if that fails too, the copy counts as damaged (P2.2). Every failure drops the ref, so the user's version doesn't stay behind for a press that never happened.
- **R3 Repair** runs before any message can open a task. When the private copy is already at the kept commit, even partly, or every path to write holds svapna's version (also when there are none), it does step 4 again in full, then 5 and 6, whatever the folder holds now; when a task ran since, the private copy is left as it is and the tasks are held as `interrupted`; the note is added only if that base has none. Otherwise it restores the written paths, leaves done and kept ones alone, and holds the task as `interrupted`. It never reads the user's file for the kept commit: that commit already exists. A ref that no `bringBackStarted` names is dropped.

## The app (A)

- **A1** The held line becomes "2 of 7 files clash with files in <folder>. Which version do you want?", then one row per file: its path, one plain line ("Already in your folder, with different content", "You changed it since svapna last saw it", "You deleted it", or "You changed it, but svapna deleted it"), and **Keep mine** and **Use svapna's** as a two-way choice. Nothing is chosen in advance.
- **A2** With three or more clashes, one row above the list sets them all.
- **A3** The button reads "Bring back 6 files" and counts what will be written. It is disabled until every row has a choice, and says "Choose a version for each file first." When nothing would be written it reads "Keep mine for all".
- **A4** "Your version of a replaced file is kept for 30 days." stands above the button while any "Use svapna's" is chosen.
- **A5** Long lists show 10 rows, then "Show 14 more". Paths are escaped as elsewhere, and long ones wrap.
- **A6** Choices live in the app until the press and survive switching chats, not an app restart. The rows work by keyboard, are grouped and named for a screen reader by file, and a new list after P2 is announced: "README.md changed again. Choose once more.", or for several "3 files changed again. Choose once more." R2.2's "Still can't" line isn't shown for `clash`.
- **A7** When several tasks are held together, the last one asks for the versions, and the earlier ones point to it: "Not brought back yet. Choose a version of the clashing files under the last finished task." The same goes for a task that was held on a clash alone once a later finished task waits too: its list and count would no longer be the whole of what a press brings back. The later task's "Bring back now" checks again and shows the list there, with the choices already made.
- **A8** The manual route stays for the other reasons and leaves this block.

## Wire and records

`BringBackHeldReason` gains `clash` and `pathConflict`; the held record and event gain `clashes`, `total` and `others`; `task.bringBack` gains `choices`; `broughtBack` and `taskBroughtBack` gain `kept`, `replaced`, `backupDir`, `backupUntil` and `nothingWritten` (K9), and the record also `base`, `keptHidden` (K6) and `keptDeleted` (K7); errors `badChoice` and `keepNeedsAll`; the protocol version goes up by one. An older record without these fields reads as today.

## Must nots

- No conflict markers, no merge, nothing half written, `.git` of the checkout never touched (N1 to N3 as amended).
- No model decides or suggests a choice.
- The user's file content never goes into a record, a log or a message to the model, except as a file the agent reads in its private copy (K2, K6).

## Acceptance checks

1. The 10 December case: two different `package-lock.json`. Each choice ends with the right file in the folder, the task brought back, and the next task on that file not clashing. Also with CRLF files.
2. The same file on both sides, also with other line endings: no stop.
3. The file is edited between the look and the press, or a second task changes it: nothing is written, and the choice is asked again.
4. A crash after each step of R1 ends with the folder and the private copy agreeing, the user's bytes safe and one note at most.
5. A kept `.env` is never in the private copy's objects or the backups; a tracked `.npmrc` is back at its earlier version there.
6. A failed write after "Use svapna's" puts the user's bytes back exactly, and a file they had deleted is gone again.
7. After "Keep mine", a second task that doesn't touch the file: its change, its review, a Discard and deleting the chat all leave the user's version alone.
8. "Keep mine" with a later task open is refused, and nothing is replaced later without a press.
9. A link put in place of a kept file between the check and the read: nothing from outside the folder reaches the private copy.
