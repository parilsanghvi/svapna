# Spec D2: task labels, git evidence and corrections

**Status:** reviewed by Fable, 22 Dec 2026; every settled fix is applied and listed under "Settled by the reviewer". Paril approved it on 23 Dec 2026, with the merge of PR 282.

**Package:** D2 of V2.5 (issue #141). **Decided design:** [dreams.md](../deep-dives/dreams.md) sections 4 (steps 1 and 3), 5 and 8, Q3 (b), Q4 (b), items S8, S13, S17, S18, S31, S34 and S37; architecture 5 item 4 and 6. **Builds on:** [D1](d1-dream-state.md) (ledger, `Run::commit`), P2.5 (C3, X3, X4, X6), P2.8 (W3, G6), O3 (D5, B5, U4, E7), O4 (G2, G3), O6 (D2, D3), M1 (G2, G3, G8), P1.2 (S10, S41).

## What this package delivers

Code that decides how each finished task turned out, with no model call.

- Every task that ends gets one **outcome label**, once its window has passed. D7 turns labels into points, and D8 watches them for regressions.
- Each night, svapna looks in git for work that was undone, reading only.
- It finds the tasks where a later change touched an earlier task's lines. It doesn't judge them. It hands the question to Stage A (D4), and only the user's own words answer it.

D2 is a module of `svapna-dream`. It has no caller in shipped code: D6 calls it during a run, D4 feeds it the corrections found in the user's words.

**PRs:** PR1 is LA, W, CO and the ledger events. PR2 is GE, OV and the additions (MB).

## What it reads (R)

- **R1** For every chat of every project, and every deleted chat whose task records still exist (P1.2 S41): `tasks.jsonl`, through the store. For chats that still exist also the user messages' times and `seq`, the `seq` of `finish_task` calls and gate starts, and the stored exit codes of `run_shell`. It never reads what a message says. For D2 a chat is deleted as soon as its delete has begun: when `deleted.json` is there, also beside a `meta.json`, or when both are missing and `messages.jsonl` is too. With messages and no `meta.json` it is a chat whose project can't be read (R3). P1.2 S41 finishes such a delete later.
- **R2 Left out:** onboarding chats (S19), also after their delete (`kind` in `deleted.json`, P1.2 S41), and tasks whose records are Phase 1's (`ended` with `legacy`).
- **R3** A chat file that can't be read leaves that chat's tasks for the next night, with one diagnostics line. The other chats go on. A line that isn't as svapna writes it counts as a file that can't be read; it is never skipped. A chat whose project can't be read holds the labels of every project, for as long as W4 allows. The tasks of a deleted chat whose record names no project get no event, only a diagnostics line.
- **R4 First seen.** The day a task ended is worked out once, when a run first sees the task, and is kept with it (E, `seen`).

## The window (W)

- **W1 Active day** (§3): a local calendar day on which at least one task of the project was closed or discarded. An onboarding task and one ended by deleting its chat don't count. Nor does one that svapna closed itself after a plain answer (`by: harness`), or a way to end that svapna doesn't know yet (Paril, 24 Dec 2026). The local day is worked out with the time zone the PC has when the dream first sees the task, and is then kept (R4, W3).
- **W2 A task's window** opens when the task ends. It closes at the end of the third active day of its project after the day it ended, or at the end of the 14th calendar day after it, whichever comes first. The PC's time zone during the run turns that day into a moment.
- **W3** The run records each active day once the day has ended, as a `day` event (E). D7 uses the same events for decay. A day already recorded is never removed, also when its chats are deleted.
- **W4 A label is final** when all of this holds:
  1. the window has closed;
  2. the task's own chat, if it still exists, is read up to its last user message sent before the window closed, this same run's reading included. If its file can't be read, W5 applies after 14 more days;
  3. every other chat of the project is read that far too (S8), or 14 more calendar days have ended since the window closed. Onboarding chats don't count;
  4. this run made the git look (GE) for this task after the window closed, whether or not it could see anything. For a task outside GE1 this holds at once.
- **W5 Unread words.** An unread "that's wrong" must not turn into a reward. So `passedFirst`, `passedAfterRetry` and `reviewedClean` become `noSignal` when the task's chat was deleted before the label was final, or when a message inside the task or its window lies in a part that D4 skipped (D4 RD6, its event `partSkipped`). A chat given up on as a whole counts as unread for its own tasks, and no longer holds the labels of other chats' tasks (Paril, 25 Dec 2026, three nights and then skipped). The other labels stay.
- **W6** A final label never changes. Anything found later is ignored. Until then the label is worked out from the records each time it is asked for, and is called provisional.

## Labels (LA)

- **LA1** The first line that fits is the task's label. Only review and bring-back records dated before the window closed count.

  | # | When | Label |
  |---|---|---|
  | 1 | the task was discarded | `discarded` |
  | 2 | it was closed as abandoned, or ended because its chat was deleted | `abandoned` |
  | 3 | a correction is recorded for it (CO) | `corrected` |
  | 4 | its last review answer is still `kept` when the window closes | `noSignal` |
  | 5 | it was closed by a passed gate run that checked something (LA2), with no failed run before it | `passedFirst` |
  | 6 | the same, with one or more failed runs before it | `passedAfterRetry` |
  | 7 | it had a failed run, and the user closed it without a later pass, committed or not | `failed` |
  | 8 | no gate was configured (LA3), the user pressed Bring back on its card at `approve` or `inspect`, and its files were brought back | `reviewedClean` |
  | 9 | anything else, a task that changed nothing and one svapna closed itself after a plain answer included | `noSignal` |

- **LA2 Checked something.** The closing run has at least one layer 3 or layer 4 check that ran and passed. A run whose checks were all denied (O3 U4) checked nothing. The completion judge alone is a model's opinion, not a check.
- **LA3 No gate was configured** when `finish_task` closed the task and its records name no layer 3 or 4 check at all (O3 B5). Any `tests` or `constraints` layer entry counts as named, so a check that was denied, skipped or not run means a gate was configured. So does a run that was cut off or stopped with no layers, since nobody can tell. The task is then `noSignal` (S34). A task the user closed with Mark done, with no gate run, is `noSignal`: its record doesn't say whether a gate was skipped (S34).
- **LA4 Failed runs** are O3's `failedRuns`: a first "not done" from the judge counts, a stopped, cancelled or cut-off run doesn't. A discarded or ended task has none on record, so 0, and `weakened` is false.
- **LA5 Bring back** in line 8 means both records: `reviewAnswered` with `broughtBack` as the last answer that names the task, and P2.8's `broughtBack`. A task brought back at `auto` was not reviewed, so it is `noSignal`.
- **LA6 Weakened.** Beside the label, `weakened` is true when O4's flag is `weakening`, or when the task made a commit and the flag is missing. D7 gives no reward then, whatever the label (Q4). Adding tests doesn't set it.
- **LA7 Failed commands.** `failedCommands` is the number of `run_shell` calls in the task whose record holds an exit code other than 0. The text of the output is never used, and a timeout or a stop isn't counted. It changes no label. It is there to judge "passed first time" after the trial nights (Q4), and is left out when the chat is gone.

- **LA8 Nothing written.** When the user answered every clash with "Keep mine" and nothing was written to their folder (`broughtBack` with `nothingWritten`, i304 K9), `passedFirst`, `passedAfterRetry` and `reviewedClean` become `noSignal`. The other labels stay. When only some files were kept, nothing changes: a clash means that both sides changed a file, not that svapna's work was wrong.

## Corrections (CO)

A correction is recorded for a task only while its label is not final. There are three kinds.

- **CO1 `undone`** and **CO2 `oldLines`** come from git (GE).
- **CO3 `words`** comes from Stage A: the user's own words say that this task's work was wrong. D4 has already checked that the quote exists and that the user typed it. D2 accepts it when all of this holds, and drops it otherwise:
  - the message belongs to a chat of the same project;
  - it was sent after the task ended, or inside it as CO4 allows;
  - it was sent before the window closed;
  - the task has a label other than `discarded` or `abandoned`. A task that svapna closed itself after a plain answer can be corrected too (Paril, 24 Dec 2026).
- **CO4 Inside an open task,** the user's words count only after the agent has said it was done, that is after a `finish_task` call or a gate run in that task. Before that they are steering, and nearly every task that is a conversation would otherwise be `corrected`.
- **CO5 Not a correction:** a bare "no" (S37, checked by D4), a Discard, a later task in the same file, any other later edit, Keep in the private copy, "Keep mine" for a clashing file (i304), and silence.
- **CO6 Sent back at review.** The review card has Bring back and Keep, and no "send back" button. Keep followed by typed words is the same thing with the records that exist: Keep asks Stage A a question (OV3), and the user's words answer it. Keep alone gives no reward either (LA1 line 4).

## Git evidence (GE), PR2

- **GE1 Which tasks.** Tasks with a commit that were brought back, and whose label isn't final. Each is looked at in every run until then. The `broughtBack` record must name a `headCommit` (MB1) and a branch. The branch name comes from the checkout, so svapna's own code checks it against git's rules for branch names before it is used, and after G2 only the commit id is used.
- **GE2 Two repos, read only.** The task's own change comes from the chat's clone, and what happened after comes from the user's checkout. Both are read in M1's Checkout mode with `global_config: Off`, with `--git-dir` given and 10 seconds a call. Nothing is fetched. The checkout's work tree, index and stash are never read.
- **GE3 The calls.** These are the only forms. `<c>` is a full hex id from svapna's records or from git's own answer, checked for its form first.

  | # | Repo | Arguments after the mode's own |
  |---|---|---|
  | G1 | clone | `diff-tree -r` + PATCH + `<startCommit> <commit>` |
  | G2 | checkout | `rev-parse --verify -q --end-of-options refs/heads/<branch>^{commit}` |
  | G3 | checkout | `merge-base --is-ancestor <headCommit> <tip>` |
  | G4 | checkout | `log --first-parent --diff-merges=first-parent --no-show-signature --max-count=501 --format=%x00%H%x20%ct` + PATCH + `<headCommit>..<tip> -- <paths>` |
  | G5 | checkout | G4 with `--max-count=1 <c>` in place of the range, and no paths |

  PATCH is `-p -U0 --inter-hunk-context=0 --full-index --no-renames --no-ext-diff --no-textconv --no-color --diff-algorithm=myers --no-indent-heuristic --ignore-submodules=all --text -ONUL --src-prefix=a/ --dst-prefix=b/`. G4 and G5 also get `--no-follow --encoding=UTF-8`, and every call `GIT_GRAFT_FILE=NUL` (with `-c advice.graftFileDeprecated=false`, since git would otherwise print a hint about it on every error stream, and an error stream with text in it is never a "no"). So the user's settings change nothing. With `--text`, a file with a NUL byte in any of its hunks counts as binary. A task that started from an empty clone is compared with the empty tree. M1's mode already refuses fetches, replace refs and special path patterns (G3, G8).

  **Reading the answer.** File content can look like anything. A commit's first line counts only at the start of a line and outside a hunk, and the length of a hunk is taken from its `@@` line. Anything that doesn't fit is a failed call.
- **GE4 No signal.** The task gets no git evidence, and that is not an error, when: the clone or the checkout is gone or refused by M1's guard; the branch is gone; `headCommit` is not behind the branch's tip any more (a rebase or a reset); G4 lists more than 500 commits; the task changed more than 100 paths, or more than 8 KiB of path names in UTF-8; an object is missing; or a call fails, times out or passes its output cap. A correction that was already complete stands when a later call for the same task fails. When git is missing or too old, the task isn't looked at and its label waits, for W4's 14 more days at most.
- **GE5 The commits looked at** are those on the branch's own line since the bring-back, with a commit time between the `broughtBack` record and the end of the window. A merge is one change, compared with its first parent.
- **GE6 A hunk of the task** is the lines it removed (R) and the lines it put there (A). Lines are compared without a trailing CR and without spaces and tabs at the end. A hunk where R and A are the same once all spaces, tabs and line ends are taken out is skipped, and so is one of a binary file. So are the hunks in files of which the user kept their own version (`kept` in the task's own `broughtBack`, i304 K1), because they never reached the folder; those files don't count for GE4's 100 paths either. A file that was already the same (i304 S1) counts as any other.
- **GE7 A commit undoes a hunk** when, in one hunk of the commit on the same path, the removed lines hold all of A in a row and the added lines hold all of R in a row. If more than one place in the commit's changes to that path fits, none counts. An empty R or A is no place. For a hunk with no R (new lines or a new file), the commit's hunk may add no line with three or more letters or digits, else the user rewrote the lines. Unless the task made the whole file, that hunk may also remove at most as many other such lines as A has, else the user dropped more than svapna's work.
- **GE8 `oldLines`:** a commit undoes a hunk that has both R and A, and each holds at least 12 letters or digits. So `return null;` put back somewhere in the file isn't evidence.
- **GE9 `undone`:** one commit undoes every hunk of the task. Over all its hunks, each side of the task that has lines must hold 12 letters or digits. A task with no hunk left after GE6 gets no evidence. For a hunk with no R (new lines or a new file), G5 also looks at everything the commit adds. If at least half of A's lines with three or more letters or digits are among it, they were moved, renamed or split up, and the hunk isn't undone. Lines are compared here without spaces and tabs at either end, and lines that put back R of another hunk of the same task don't count as moved.
- **GE10 svapna's own later task.** If a later task of the same project itself undid the hunk, by GE7 on that task's change, the whole commit is not evidence for the earlier one. The user may have asked for it, or may have changed their mind. It becomes a question (OV2). Only later tasks whose files were brought back before the commit count. If the later task's change can't be read and it wrote the same file, the commit is no evidence either.
- **GE11 What can't be seen:** the same change made in two places of a file and reverted, a second task on the same lines before the commit, changes thrown away before they were ever committed (svapna writes files and never commits for the user, so this is a real gap), a squash that already holds the undoing, a revert on another branch, and a fix by hand in new code (Q3's accepted cost).
- **GE12 Time.** All git looks of one run share 5 minutes. Tasks whose window has closed go first, then the oldest. A task that isn't reached waits for the next night (W4), and so does one whose call was cut by the end of these 5 minutes. The time of a look is taken before its first call.

## Questions for Stage A (OV), PR2

- **OV1 Overlap.** A later task overlaps an earlier one when both belong to the same project, the earlier task's window was open when the later one ended, and a hunk of the later task removes at least one line that the earlier task put there, on the same path. The line must have three or more letters or digits. Both changes are read with G1.
- **OV2** It is marked `overlap`, and belongs to the part of the chat that holds the later task.
- **OV3 Kept.** When the last review answer that names a task is `kept`, the question is asked for every user message of that chat from the Keep on, until the task is brought back or its window closes. It is marked `kept`, and asked once for each part.
- **OV4** `questions(chat, fromSeq, toSeq)` lists `{ earlier, later?, why }` for that part of a chat, at most 20, newest first by the end of the earlier task or the time of the Keep. One whose answer CO3 would drop isn't listed. D4 puts them in the facts line and asks. The answer comes back through CO3. No answer changes nothing.

## Ledger events (E)

These join D1 L3. Keys follow D1 L2. All values are ids, dates, numbers and fixed words (D1 F7).

| `kind` | Key | Fields |
|---|---|---|
| `seen` | `seen:<task>` | `project`, `task`, `started` (time, for D8), `ended` (local day) |
| `day` | `day:<project>:<YYYY-MM-DD>` | `project`, `day` |
| `correction` | `correction:<task>:<by>` | `project`, `chat`, `task`, `by` (`undone`, `oldLines`, `words`), `message` or null. For `words`, `chat` is the message's chat, and one is enough for a task |
| `label` | `label:<task>` | `project`, `chat`, `task`, `label`, `ended` (local day), `failedRuns`, `weakened`, `failedCommands` or null |
| `gone` | `gone:<task>` | `task` |

- **E1** They are written only as part of a run's commit (D1 C4). In `build`, a `label` whose conditions (W4) no longer hold against the current state is left out. The time that counts is the moment the facts were read, also in `build`, which looks again only whether each chat still exists. The order is `seen`, `day`, `gone`, `correction`, `label`.
- **E2** D1's state gains, per task, its ended day and its corrections until its label is final or its records are gone (P1.2 S41), and its label; and per project its active days. `gone` is written for a task without a label when every chat could be listed, the task records of every chat of its project could be read, and the task's records are no longer there. A chat whose project nobody can tell counts for every project (changed with D10a: one damaged chat no longer holds up the others). After a label, corrections of that task are dropped from the state.

## Additions elsewhere (MB), PR2

- **MB1 P2.8 W3.** `broughtBack` gains `headCommit`: the commit the checkout's `HEAD` pointed to right before the files were written, read together with the branch by one git call, or null when there is none. W5's repair writes the value read when `bringBackStarted` was stored, so that record gains it too. An older record without it gives no git evidence.
- **MB2 M1 G8.** This widens a hardened list. The allowed calls gain `diff-tree`, `merge-base` and `log`, only in GE3's exact forms. The store builds them itself (`GuardedGit::history`), so no caller passes an argument of its own. They are run against M0-K K2's fixture before anything uses them, and none may leave a marker.

## Interfaces (I)

- Pure: `label(records, corrections) -> { label, weakened, failedRuns }`, `window(ended, activeDays) -> closesAt or open`, `undoes(taskHunks, commit) -> none | oldLines | undone`, `overlap(earlier, later)`.
- `look(store, state, facts, git, clock, cancel) -> Looked`: GE and OV for one run, the evidence for `finalize` and the questions for D4.
- `Facts::read(store, state, clock)` and `look_again(store)`: what the records say (R), and which chats are gone since.
- `finalize(state, facts, evidence, heard, clock) -> events`: E's events for `build`. `heard` holds the watermarks this run sets, the corrections in words and the skipped parts. `evidence` says when each task was looked at, and a look from before the window closed doesn't count (W4).
- `provisional(state, facts, clock, task)` and `Questions::of(chat, fromSeq, toSeq)` for D4.
- Numbers are constants in one file for each crate: 3 active days, 14 calendar days, 3 and 12 letters or digits, 500 commits, 100 paths, 8 KiB, 20 questions, 10 seconds, 5 minutes.
- **Diagnostics.** One line per run: tasks looked at, evidence by kind, labels by kind, looks without signal by reason. Never a path, a branch name or a line of code.

## Acceptance checks

- **D2-A1 Label table.** Each line of LA1 from stored records, and each pair where two lines fit. All checks denied; the judge alone passing; a gate pass with a failed run before it; Mark done with no run, after a failed run, and after a pass that didn't close the task; a task with no change; Keep and nothing after; Keep then Bring back; a denied check in a project with no other gate; Bring back pressed but then held by P2.8.
- **D2-A2 Weakened.** `weakening`, `adding`, `none`, and a commit with no flag.
- **D2-A3 Window.** Three active days with idle days between, 14 calendar days with none, a task closed at 23:59 and at 00:01, a clock change, a time zone change between two nights, and other projects' days not counting. An active day survives the deletion of its chat.
- **D2-A4 Final.** No label while the task's own chat is unread, or while the git look wasn't made. Another chat that stays open or can't be read holds the label for 14 more days and no longer. A chat deleted with unread messages gives `noSignal`. A correction after the label changes nothing. Running twice changes nothing.
- **D2-A5 Undone, or not seen (GE11).** In real repos: `git revert`; the old lines typed back by hand; a file put back with `git checkout <old> -- file`; the user's own edits in the same commit; CRLF against LF; a new file deleted; a new file moved; a merge that brings in a revert; a second task on the same lines before the commit.
- **D2-A6 Not evidence.** A reformatted file, a rename with a small edit, a file split in two, a fix in new lines, a hunk of braces only, one `return null;` among several changed the other way, a one-line switch with a short name flipped later (a long one is `undone`, since the old line is back word for word), a whole feature deleted around svapna's lines, new lines rewritten or indented, a commit dated before the bring-back, a commit after the window, a rebase, a squash, a deleted branch, a detached `HEAD`, a shallow clone, a checkout that moved.
- **D2-A7 svapna's own undoing.** A later task that puts the old lines back gives an `overlap` question and no correction, and the user's commit of it doesn't either.
- **D2-A8 Words.** CO3's four conditions, each failing alone. Words inside an open task before any `finish_task` change nothing; after a failed one they make it `corrected`.
- **D2-A9 Nothing runs, nothing changes.** With every plant of M0-K K2 in both repos, a planted `refs/replace` and a `.gitattributes` diff driver, no form leaves a marker and no result changes. A file whose lines look like a commit header or a diff header fakes nothing. A branch name that breaks git's rules starts no process. The checkout's files, index, refs and objects are byte-identical afterwards. User settings (`diff.external`, `diff.noprefix`, `diff.algorithm`, `diff.orderFile`, `core.bigFileThreshold`, `log.showSignature`, `log.follow`, `i18n.logOutputEncoding`, a `textconv`, `-diff`, a graft) change no result.
- **D2-A10 Limits.** 501 commits, an output over the cap, a call that hangs, and a run out of time. The last one waits, the others give no signal.
- **D2-A11 Ledger.** The three events hold no path, branch or text, and pass D1's checks.

## Not in D2

- Points, blame, decay and benches (D7). Regression numbers (D8).
- Reading the words, the facts line and its wording (D4).
- When a run happens (D6).

## Must nots

- Never write to a clone or a checkout, and never read the checkout's work tree.
- Never let a commit message, a branch name or an author decide anything.
- Never record a correction because of an overlap alone.
- Never treat missing evidence as good evidence in the ledger: a label says only what was seen.

## Settled by the reviewer

Fable, 22 Dec 2026, open to Paril's veto.

### Choices

- **D2-G1** Keep followed by typed words is what "sent back at review with typed words" means today, since the card has no such button. Kept work earns nothing (CO6, OV3, LA1 line 4).
- **D2-G2** The user's words inside an open task are a correction only after the agent said it was done (CO4).
- **D2-G3** One hunk of old lines put back is enough to mark the task `corrected`, if it is long enough to be sure (GE8).
- **D2-G4** M1's hardened git mode gains three read-only commands (MB2).
- **D2-G5** The completion judge alone is not a gate. A project with only criteria can earn `reviewedClean` (+2), never `passedFirst` (+5) (LA2).
- **D2-G6** Mark done with no gate run is `noSignal`, also in a project with no gate (LA3).
- **D2-G7** svapna's own later task undoing the lines is a question, not evidence (GE10).
- **D2-G8** A discarded task makes its day an active day (W1).
- **D2-G9** Changes the user throws away before the first commit aren't seen (GE11). S17 says git evidence is on the branch.

- **D2-G10** (24 Dec 2026, with PR1's plan) A deleted chat's record keeps what kind of chat it was, so that an onboarding chat stays left out (R2).
- **D2-G11** (24 Dec 2026) The event `gone` takes a purged task out of the state (E2).
- **D2-G12** (24 Dec 2026) A task that ended in a way svapna doesn't know is `noSignal` and makes no active day (W1, LA1). The user's words can still correct it.
- **D2-G14** (25 Dec 2026, i304) Hunks in kept files are left out of the git look and of the earlier task's side of a question (GE6, OV1), and "Keep mine" isn't a correction (CO5).
- **D2-G13** (24 Dec 2026, with PR2's plan) What the later lines of GE4, GE10 and GE12 add: a complete correction stands, a missing git makes labels wait, svapna's own later task that can't be read is no evidence, and a call cut by the run waits.
### Findings

- **D2-R1** One stuck chat no longer holds every label of the project for ever (W4).
- **D2-R2** An unread message in a deleted chat never becomes a reward (W5).
- **D2-R3** The ended day is fixed when first seen (R4), and purged tasks leave the state (E2).
- **D2-R4** Matches need 12 letters or digits and must be the only one (GE7, GE8).
- **D2-R5** Moved, renamed and split files aren't undone work (GE9), and older commits don't count (GE5).
- **D2-R6** File content can't pose as a commit (GE3), and branch names are checked (GE1).
- **D2-R7** Limits on paths (GE4).
- **D2-R8** The comparison by whole-file id was dropped: GE7 covers it.

The test author's 27 questions were settled by the planner the same day. They tried the rules in real git and found that ordinary edits (a formatter, a renamed variable, a deleted feature) read as "undone"; GE6, GE7 and GE9 now leave them out. Missed evidence is the cheaper mistake.
