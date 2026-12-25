# Spec catch-up: the private copy takes in what changed in the folder

25 Dec 2026, [issue 338](https://github.com/parilsanghvi/svapna/issues/338). The design named in [i304](i304-bring-back-choices.md) as next. Paril decided on 25 December: (1) svapna takes the changes in by itself, with one quiet line; (2) it never moves a chat to another branch by itself: while the folder is on another branch nothing goes in either direction, and one button moves the chat; (3) while finished work waits, nothing is taken in, and one line says so. Point 2 replaces [P2.8](p2.8-bring-back.md) G6 (Paril 4a).

Amends P2.2 T6, G2, G4, S2 and X2; P2.5 O1 and O2; P2.8 B4, G2, G6, W3, H1, H3, A1, Q3 and R1.1; i304 K2 and K5; O2 E1 and E2; O6 U2, U4 and U5 (their "last brought-back commit" is the latest base, as below).

## Why

A chat's private copy is made once (P2.2 W1, C1). A later edit in the folder, another chat's work or a pull never reaches it. svapna then answers about old code, builds on it, and its finished work clashes. The only way out today is a new chat.

## Words

- **The folder**: the user's checkout. **The copy**: the chat's private clone.
- **The latest base**: the last one stored in `tasks.jsonl`, by order and not by time, among the task commits brought back, i304 K5's kept commits and K1's here; when there is none, the install commit, else the baseline commit (O2 E2). It is what svapna last saw in the folder.
- **Finished work that waits**: a finished task with a commit whose changes aren't in the folder and that wasn't discarded, whatever the reason (held, on a review card, closed with Close task).

## When (W)

- **W1** At a message that opens a task (P2.5 O1), after a pending repair (R3 here, i304 R3), where the task's memory is read (M3 PN1), so before the message is stored and before the first model call. Never while a task is open, and never for a message that continues one. A chat that is read-only, damaged, failed or still preparing has no catch-up.
- **W2** The look (L) and the take (T, K, R) hold the chat's run claim: the chat counts as busy, and Stop ends it. They have 30 seconds together, up to R1's step 4; after that they run to their end. Out of time counts as a reason (F).
- **W3** In this order: P2.8 G1; the branch (B); work held for the branch (B6); finished work that waits; the look; the take.
- **W4** When finished work waits, G1 and the branch are still reported as always, and the look still runs, but only to know whether there is something to take. If so, the reason `waiting` is given (F) and nothing is taken. If not, or when that look can't finish, nothing is stored or shown.

## The chat's branch (B)

- **B1** A chat belongs to the branch its folder was on when its copy was made: `sourceBranch` (P2.2 B1), read together with `baseCommit`. A chat from before this spec uses its stored `sourceBranch`; nothing is migrated. A move (M) changes the chat's branch by a record, never `sourceBranch` itself. The chat's branch is the one in the last `chatMoved` record, else `sourceBranch`.
- **B2** Branches are the same when their full ref names are, letter case included. A commit, a pull, a rebase, a reset or an amend on the chat's branch is a change like any other. A folder on no branch counts as a branch of its own, named by its commit; a chat whose own branch is such a commit matches only while HEAD is that commit. A renamed or deleted branch is another branch. A branch with no commit yet is compared by name.
- **B3** On another branch nothing is taken in, not even an edit of a file that is the same on both. The task goes on with the copy as it was. svapna stores `folderBranch { branch, headCommit, at }` and sends the event once per move: not when the chat's last record among `folderBranch`, `bringBackHeld` with `otherBranch`, `caughtUp`, `broughtBack` and `chatMoved` is one of the first two and names the same branch.
- **B4** The first task that starts on another branch gets one harness note of kind `folderBranch`, unless the last such note names the same branch and no `caughtUp`, `broughtBack` or `chatMoved` came after it: "[svapna harness note, not from the user] The user's folder is on <branch> now. Your copy still holds <the branch stored with the latest base, else the chat's first one; after a move that changed nothing, the chat's branch> as it was at <time>. If the task seems meant for <branch>, tell the user they can press 'Move this chat to <branch>'. You can't move it."
- **B5 Bring-back.** After the review (O6 U5) and P2.8 G1, and again right before the write, the folder's branch is compared as in B2, under the folder's lock. On another branch the change is held with the new reason `otherBranch`, whoever asked: the close, "Bring back now" or a review card's answer. The held record names both branches.
- **B6** When the folder is on the chat's branch and the chat's last `bringBackHeld` other than `earlierNotBroughtBack` has `otherBranch` and no `broughtBack` came after it, the next message that opens a task first runs the automatic bring-back once, over all waiting tasks and by its own rules, review included: a task closed with Close task and a risky path still need their press. Then come the waiting work and the look (W3).
- **B7** HEAD and its branch are read in one call, before and after the look and right before the write. A switch in between takes and writes nothing: the look starts once more (L10), a bring-back is held. A new commit on the same branch starts the look once more, but doesn't hold a bring-back.

## Moving the chat (M)

- **M1** `chat.moveBranch { chatId, branch, headCommit }` with what the button named; `branch` is null for a folder on no branch. Only a person's press sends it, never a tool, and never svapna itself.
- **M2** Refused with `-32602` and `data.reason`: `chatBusy`, `readOnly`, `checkoutNotReady` (P2.8 G1, with its detail), `taskOpen` ("Finish or close the open task first."), and `branchChanged` when the folder is by now on a third branch, with the branch it is on, so the button can name that one. `headCommit` counts only when `branch` is null. A press while the folder is back on the chat's branch stores no `chatMoved` and only brings the finished work in.
- **M3** A bring-back that a crash cut off is repaired first (P2.8 W5); when it can't be yet, the press is refused with `checkoutNotReady`. Then svapna stores `chatMoved { branch, headCommit, at }` under the folder's lock, then brings the finished work in by the automatic bring-back's rules. So a clash, a risky path or a task closed with Close task still ask as they do today; the press is no answer to them. When the bring-back after a stored move fails, the press still answers `moved: true` with `bringBack: null`: the work stays held, with its own button.
- **M4** The press doesn't look at the folder's files itself: the next task's start does, as always, now on the new branch. The first note of kind `caughtUp` after a move adds "This chat moved from <old> to <new>." When nothing had changed, that sentence is a note of its own, and no line is shown.

## The look (L)

- **L1 Read only.** Everything in the folder is read as P2.2 G2 reads it: neutral git, no optional locks, nothing written. The folder's lock (P2.8 Q3) is held only while reading.
- **L2 First** the walk of P2.2 N2, and P2.8 Q4's check on every `.gitattributes` in the folder that differs from the latest base. Any submodule entry or a changed `.gitmodules` counts as `unsupportedChange`. A link, on disk or as a tree entry of mode 120000, is only left out (L6).
- **L3 Line endings.** When the folder's `core.autocrlf` or `core.eol` isn't what the copy's config holds (P2.2 W4), nothing can be compared: reason `lineEndings`.
- **L4 Candidates** are the paths whose entry in the folder's HEAD tree differs from the latest base's tree, and the paths git's status names (P2.2 C1's call). For a branch with no commit the HEAD tree is empty.
- **L5 Changed** is a candidate whose file, hashed as P2.8 G2 does, differs from the latest base's blob, or that is gone on one side. **What the install did is not the user's change:** a path whose blob in the latest base is still the one the install commit gave it (O2 C1) counts as unchanged when the folder's file is the one in the baseline commit, or is missing in both, and likewise when the install deleted it and the folder still has the baseline's. This rule comes before "gone on one side" and before L7. A known limit: when the install deleted a file, the user edited it, a task deleted it and the user then restored the original, that restore isn't seen. A new or changed file's mode comes from the folder's HEAD tree when it is a regular file there, else 100644; a mode alone is no change.
- **L6 Left out.** What L7 takes out and L8 leaves out is sorted out before any file is hashed. Then, among the files present in the folder, each with its reason: secret files, links and nested repositories, as at a chat's start (P2.2 C2, G6, G7), and files that are online-only or have more than one hard link (i304 C3). A secret file git tracks stays as it is in the copy. Ignored files are never candidates and never named, except as L7 says.
- **L7 Gone.** A path in the latest base that is missing in the folder, or untracked and ignored there now, is taken out of the copy, secret ones included. Its content is never read.
- **L8** An item O2 copied into the copy (I12 `copiedItems`), or anything inside one, letter case ignored, is never taken in, taken out or read, also when git tracks it by now; then it is left out with the reason `copiedItem`.
- **L9** Letter case: a path that differs from the copy's only in case is one delete and one new file, the delete first.
- **L10** After the read, HEAD, its branch, the index file's size and time, and each read file's size and time are compared with what they were before. When one moved, W3 starts once more from the top, then the reason is `changing`. A file that can't be opened for 2 seconds (P2.2 C3) gives `locked` with its path.
- **L11** Above 20,000 candidates or 200 MB of them, counted before any is read: reason `tooMuch`.
- **L12** Nothing changed, or only files that are left out: nothing is stored, sent or shown.

## The take (T)

- **T1** The folder's version always wins. svapna has nothing of its own open, so there is no merge and no clash. An uncommitted leftover in the copy at one of these paths is overwritten, as i304 K2 does.
- **T2** Files are read through held folders, never through a link (P2.8 T-17, i304 K3). One that has more than one hard link by then starts the look once more (L10).
- **T3 One commit** on the copy's own branch `svapna/<short>`, on top of the start the next task would have had, made as i304 K2 and K3 say: svapna's own index, the guards on the copy's `.git` (P2.2 G4, G5, G9), a link or a nested repository the agent left at one of these paths removed and never followed. Title "svapna caught up", trailers `svapna-caught-up: true` and `svapna-chat: <id>`. No task, no gate, no review. A blob that isn't the one L5 computed gives the reason `changing`.
- **T4** The tree holds the latest base with the changed paths set, which equals the next start's tree with them set, because nothing waits (W4).
- **T5** The copy's `info/exclude` is compared with the folder's exclude text (P2.2 W4) at every look that reaches its end, and written afresh when it differs. The copy's `workspace.json` keeps the text too (P2.2 G5); nothing goes into `tasks.jsonl`, and it is not part of R1.
- **T6 In the way.** Where a file must go and the copy has an ignored folder or the other way round, the reason is `inTheWay` with the path. Ignored files in the copy stay.
- **T7** The chat's start folder stays in the copy as an empty folder when the folder no longer has it.
- **T8** The install isn't run again (O2 R4). Files taken in never count as known scripts in Auto (O2 E3).

## Order and repair (R)

- **R1** (1) Look, read and check T6; (2) make the commit and hold it by a ref of svapna's own, `refs/svapna/caught-up`; (3) store and flush to disk `catchUpStarted { base, commit, branch, headCommit, leftOut, moved? }`; (4) move the copy's branch, both indexes and the working tree to the commit; (5) store the note, which carries the commit as its `base`; (6) store `caughtUp` (K1), send the event, drop the ref.
- **R2** A failure or a Stop in 1 to 3 changes nothing but a stray ref, which is dropped. A failure in 4 puts the copy back to where it was (the files the move had changed; one that another program holds open couldn't be removed, so it is as it was) and stores `catchUpSkipped` with `failed`; when that fails too, the copy counts as damaged. A Stop in 4 waits for 6; the task then isn't opened. A Stop before that opens no task either, unlike M3 PN4, because the next message would continue it without a look; the text goes back into the message box and queued messages stay queued. A failure in 5 or 6 refuses the message with an error, and the next one repairs. A repair that fails refuses each message with what is wrong; it never marks the copy damaged by itself.
- **R3 Repair** runs at the daemon's start and before any message, delete or move: a `catchUpStarted` with no `caughtUp` or `catchUpSkipped` after it does 4 again in full, then 5 only when no note has that `base`, then 6. The changed and deleted paths come from the two trees in the copy. It puts the copy back only when 4 fails again and no note has that `base`; when one has, the message is refused with an error, the record stays open and the next repair tries again. It never reads the folder. When the commit is missing, `catchUpSkipped` with `interrupted` is stored, or the copy counts as damaged when a note has that `base`. A ref no open record names is dropped.

## The base (K)

- **K1** `caughtUp { base, branch, headCommit, at, added, changed, deleted, totals, leftOut, moved? }`. The three lists hold at most 500 paths each, in path order; the totals count all. `leftOut` holds paths with their reason, at most 50, and a count. `moved { from, to }` is set when a `chatMoved` came after the last `caughtUp`.
- **K2** This commit is the latest base: the next bring-back's change and its review start at it (B4). The next task starts at the last commit that wasn't discarded, by order, waiting tasks included, which is this one when nothing waits (T6); a Discard goes back to the task's own start. So the user's edits never show up as svapna's work and never raise `agentCommitsFolded`.
- **K3** G4 requires the latest base to exist, as for i304 K5.

## The agent's note (N)

- **N1** One harness note of kind `caughtUp`, stored before the user's message: "[svapna harness note, not from the user] The user's folder changed since your last task. Your copy now has these files as they are there: <paths>. These are gone: <paths>. Read them before you rely on what you remember." Paths are written as in CH1's handoff note.
- **N2** Above 50 paths it gives the number, and the folders they are in, at most 20 of them. A sentence is left out when it has no paths.
- **N3** When HEAD's commit moved, it adds: "git log in your copy still ends where this chat began." Left-out files get: "These changed too, but you can't see them: <paths>."
- **N4** When every path of a task's change is back at what it was before that task, at least one of them by this catch-up, for a task brought back since the last `caughtUp` or `chatMoved`, it adds: "<branch> doesn't have the changes from the task '<title>'."
- **N5** No file content is in a note, a record, a log or an event.

## When it can't (F)

- **F1** svapna stores `catchUpSkipped { reason, detail?, paths?, since }` and sends the event. The task goes on with the copy as it was. The next task tries again. `since` is the `at` of the record that stored the latest base, else the copy's `createdAt`.
- **F2** One line per cause: not stored or sent when the last `catchUpSkipped` has the same reason, detail and paths, and no `caughtUp`, `broughtBack` or `chatMoved` came after it. After a `catchUpStarted` it is always stored.
- **F3** Reasons: `waiting`, `checkoutNotReady` (G1's, named in `detail`), `unsupportedChange`, `lineEndings`, `tooMuch`, `changing`, `locked`, `inTheWay`, `tooSlow`, `failed`, `interrupted`. In the middle of a merge or a rebase only that is said, not that the branch differs.

## The app (A)

A picture comes before the code, and Paril can veto it.

- **Words** "Picked up" is folder to copy, "brought back" is copy to folder; no line uses one for the other. <folder> is its path, as in today's lines.
- **A1 The quiet line,** above the user's message: "Picked up 3 files that changed in <folder>". Deleted files count. After a move it reads "Picked up 214 files from <branch>". A click opens the list: up to 10 rows, then "Show 14 more", each with "changed", "new" or "deleted", then "and 212 more changed files", then "Not copied in:" with each left-out file and its reason, then "and 5 more not copied in".
- **A2** While the look takes longer than 1 second: "Checking <folder> for changes…" in the place of the thinking line, with Stop in the composer. The message stays in the message box until svapna has taken it; Enter does nothing in the meantime. When it is refused (R2): "Your message wasn't sent, because svapna couldn't bring this chat's private copy up to date: <what is wrong>. Send it again."
- **A3 Another branch:** "<folder> is on <branch> now. This chat still works with the files from <chat branch>." with the button "Move this chat to <branch>". When the chat's branch is gone: "<chat branch> is gone, and <folder> is on <branch> now. This chat still works with the files from <chat branch>." On no branch: "<folder> is on commit 1a2b3c4 now, not on a branch." and the button "Move this chat to commit 1a2b3c4". The newest of these lines and of A4's cards has the only button, which goes away after a move or a catch-up, and while svapna last read the folder on the chat's branch. While a task is open or the agent runs it is disabled, with "You can move the chat once this task is finished or closed." beside it and tied to it.
- **A4 Held as `otherBranch`:** "Not brought back yet: <folder> is on <branch>, and this work was made for <chat branch>. It's safe in the private copy. Move the chat, or switch the folder back to <chat branch> and send a message." with the same button in place of "Bring back now". Once svapna has read the folder on the chat's branch, or the chat has moved, the card says "Not brought back yet" with "Bring back now" again. For a task closed with Close task the end is "…switch the folder back to <chat branch>, send a message, and then press Bring back now." When the chat's branch is gone: "Not brought back yet: this work was made for <chat branch>, which is gone. It's safe in the private copy. Move the chat to bring it back."
- **A4b The press:** the button is locked while it runs. Then a line, which gets the focus: "This chat moved to <branch>. Your next task starts with its files." Waiting work shows its usual line, card or clash (M3). Refusals show under the button as a status, until the next task: `branchChanged`: "<folder> is on <third branch> now.", and the button names that one; back on the chat's branch: "<folder> is back on <chat branch>, so this chat stays on <chat branch>."; `chatBusy` with today's words, `readOnly`: "This chat can only read, so it can't be moved.", `taskOpen`: "Finish or close the open task first.", `checkoutNotReady`: "Couldn't move this chat: " and the reason as in A5.
- **A5 Can't,** by reason, each but the first ending in "svapna works with the files from <time>." The time is "10:42" today, "yesterday, 10:42", else "4 Dec, 10:42", with the year when it is another one.
  - `waiting`: "<folder> changed, but a finished task isn't brought back yet. Press Bring back now on that task, and your next task gets the changes." While a review card or a clash is what waits: "Answer the review above first" or "Choose the versions above first" in place of the press. These words are a link to that card.
  - `checkoutNotReady`: "Couldn't pick up the latest changes: finish or abort the merge in <folder>." (or G1's other reasons)
  - `unsupportedChange`: "Couldn't pick up the latest changes: <folder> now uses <what>, which svapna can't copy."
  - `lineEndings`: "The line-ending settings of <folder> changed. Start a new chat to work on its files."
  - `tooMuch`: "Too much changed in <folder> to pick it up here. Start a new chat to work on it."
  - `changing`, `tooSlow`, `failed`, `interrupted`: "Couldn't pick up the latest changes. svapna tries again with your next task."
  - `locked`: "Couldn't pick up the latest changes: another program has <path> open."
  - `inTheWay`: "Couldn't pick up the latest changes: <path> is in the way in the private copy. Start a new chat to work on it."
- **A6** The header names the chat's branch. The branch W3, B5 or a press (M2) read last goes out as `chat.workspace`'s `folderBranch`; while it is another one the header says so in place of the commit and the copied files: "Working on a private copy from main (your folder is on feature-x)". After a move and until the next task: "This chat is on feature-x"; then "Working on a private copy from feature-x". Once something was picked up the header names neither the first commit nor the copied files. Details always shows the first commit and the copied files. The folder's branch is only as new as svapna's last read of it.
- **A7** Lines are announced politely, each once, and "Working…" isn't announced right after one, the list works by keyboard, paths are escaped and long ones wrap.

## Wire and records

Events `caughtUp`, `catchUpSkipped`, `folderBranch` and `chatMoved`, each with its record's fields but not `base`; a branch is always named together with its commit, `{ branch, headCommit }`, in every record, event and field here, where `branch` is null on no branch and `headCommit` is null on a branch with no commit yet; method `chat.moveBranch`; `BringBackHeldReason` gains `otherBranch`, and the held record and event gain `folderBranch`, `chatBranch` and `chatBranchGone`, which P2.8 R1.1 compares too; `chat.workspace` gains `chatBranch`, `folderBranch` and `catchingUp`, which is true from the look's first second to its end; `chat.moveBranch` answers `{ moved, bringBack? }`; new `data.reason`s: `taskOpen`, `checkoutNotReady` and `branchChanged` (with `folderBranch`) for it, `stopped` and `catchUpFailed` (with `message`) for `chat.send` and `chat.queue` (R2); the protocol version goes up by one, to 16. Records in `tasks.jsonl`: `catchUpStarted`, `caughtUp`, `catchUpSkipped`, `folderBranch`, `chatMoved`. A chat without them reads as today.

## Clarified with the test author

The readings in the "Questions" table of [the cases](catch-up-tests.md) (Q1 to Q23) are part of this spec. Q23 as changed after the second review: the repair of a bring-back that a crash cut off still ends what it began on whatever branch the folder is. When that isn't the branch the chat belonged to when the write began, it puts back only the files that hold exactly what svapna wrote; a file with any other content is left alone, and the held line names the backups' folder. `broughtBack` then names the chat's branch of that time.

## Must nots

- The folder is only read. Its `.git` is never written (P2.8 N2).
- Nothing half taken: either every changed path but the left-out ones, or none.
- No content of an ignored or secret file ever enters the copy, a record or a message.
- No conflict markers, no merge, no model decides anything here.
- svapna never moves a chat without a press.

## Acceptance checks

1. Between two tasks the user edits, adds and deletes a file, with LF and with CRLF: the next task sees all three, one line and one note say so, and `git status` in the folder is the same before and after.
2. Another chat brings work into the same folder: the next task of the first chat has it, and its own change to that file doesn't clash.
3. A pull with 200 changed files: taken in, the note names folders and not files, and the next bring-back holds only the task's own change.
4. Nothing changed: no record, no event, no note, no line.
5. Finished work waits: nothing is taken in, one line, and after it is brought back the next task catches up.
6. The user makes `feature-x` and commits svapna's work there: nothing is taken in, one line with the button, once. The press moves the chat. The next task has the files of `feature-x`.
7. The folder is on `feature-x` when a task ends: the work is held, nothing is written. Back on `main` and with the next message it is brought in, then the look runs. A task closed with Close task still needs its own press there. With the press on `feature-x` it is brought in there.
8. A crash after each step of R1 ends in the old or the new state, never between, with exactly one note in the new state, none in the old, and the user's folder untouched.
9. A file taken in, then a Discard, a review, a check and deleting the chat: the user's version is never shown as svapna's change.
10. A new `.env`, a new link, an ignored file and a file O2 copied are never taken in. A file git no longer tracks and ignores now goes out of the copy, and its content isn't read.
11. A branch switch in the middle of the look, and one between the check and the write of a bring-back: nothing is taken, nothing is written.
12. An install changed `package-lock.json` in the copy and the user didn't touch it: it isn't taken as the user's change. When the user changes it, it is. A file the install added stays in the copy.
13. Old chats: one whose folder is still on its first branch catches up; one whose folder is elsewhere gets the line and the button.

## Build order

1. The measurement of L on 2,000, 20,000 and 100,000 files. The plan's limit was half a second on 20,000. Measured on 25 December on a quiet PC, twelve runs each: with nothing changed about 0.3 s at 200 and 2,000 files and 0.50 to 0.58 s at 20,000; with ten changed files 0.9 to 1.7 s. Paril accepted these times on 25 December, with A2's line after one second; starting to look while the user types is left for later, if it feels slow. 100,000 files are not measured yet. 2. The library part (L, T, R, K, B5) with planted mistakes, because it could lose user data. 3. The daemon, the note and the method. 4. The app, with its picture first. 5. Two more endings in the end-of-task look: a line after a catch-up, and the button.

## Settled by Fable, open to Paril's veto

The limits in L11; one line per cause (F2); no install again and no new history in the copy; older chats stay on their stored branch; exact branch names (B2); one line and one note per move (B3, B4); no move while a task is open (M2); held work first, then the look (B6); the line about waiting work only when there is something to take (W4); the look after a move at the next task's start, not at the press (M4); a Stop during the move of the copy waits for its end (R2); a move is a record in `tasks.jsonl` (B1); a Stop during the look opens no task (R2); the repair of a cut-off bring-back leaves other content alone on another branch, and runs before a move (Q23, M3); `catchUpStarted` is flushed (R1); the known limit in L5.
