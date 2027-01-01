# The changes view (B4), pull request 1: test cases (written from the spec, before any code)

Test agent, 1 Jan 2027. Source: [b4-changes-view.md](b4-changes-view.md) v6, pull request 1 only: CV1 to CV11, DM1 to DM4, PP1 to PP4 and the first job walk. Notes (NT) and file names in answers (FN) come with pull request 2. Only docs and the pictures were read, no source. Names of files, seams and selectors are placeholders until the code is there. "(Qn)" points to a question at the end: the case is written with the recommended answer. "(Rn)" points to a reading listed before the questions.

## Where a case runs

- **[app]** vitest in jsdom, on the fake relay (FR).
- **[daemon]** `cargo test`. It says **unit** when no daemon is needed; else it names the shared test daemon.
- **[browser]** a state of the preview page, at every size the checks open, light and dark.
- **[diff]** read off the pull request's changes, once.
- **[hand]** an agent in the real app, with a separate data folder.

## Shared test daemons

Each is one test function with one daemon; its cases are rows run one after another. Chats, commits and records are written straight to the store and the private copies before the start. Only HELD needs real runs of the checks, with the scripted provider and no key. A step waits for a record, an answer or a seam, never for a fixed time.

| Daemon | Home | Cases |
| --- | --- | --- |
| **D-CHANGES** | FIN, BIG, HELD, COPIES | 40 to 51, 53; 52 is the last row, after the daemon has ended |
| **D-HIDE** | HIDE, in a project with its own rules | 23 to 29, 35; 52 as its last row |

## Fixtures

- **TODAY** = what the base commit renders or sends for the same input.
- **OUT** = everything the window sent through FR since the step began. **WRITES** = `review.answer`, `gate.answer`, every task action, `chat.setMode`, and each diff request with `reveal: true`.
- **FIN** = a chat with finished tasks: F1 (five files: changed, added, deleted, type changed, binary), F2 (touches one of F1's files again), F3 (the first commit of a copy that began empty), F4 (done without a commit), F5 (odd paths, T-B4-42).
- **BIG** = one finished task of 300 files, among them a path of 200 characters, a line of 2,000 characters without a space, a file of 3 MB with one line changed, and a new text file whose diff is over 262,144 bytes.
- **HELD** = a chat whose checks failed twice, each time on another tree; the second run's check also writes `made-by-check.txt`. Its gate card waits. After that the test changes one of the task's files in the work tree, deletes another and adds a third.
- **COPIES** = three finished tasks like F1, in a read-only copy, in one with svapna's own files in `.git` changed from outside, and in one whose folder is gone.
- **HIDE** = a finished task and a waiting `inspect` card over the same change, with the files of T-B4-23 and 24. Rules: deny read `private/**`; ask read `asked/**`; deny write `locked/**`; allow read `/.env.example`.
- **CARD** = in the window, an `inspect` card: section `criticalPaths` (flagged) with `a.rs`, `.env` and `private/b.txt`; `weakenedTests` (flagged) with `a.rs` and `t.rs`; `rest` with `c.rs`. FR answers `.env` as a secret name and `private/b.txt` as denied.
- **HS** = a string with U+202E, a zero-width space, `<b>&amp;</b>` and a link. **CANARY** = a word that stands nowhere else, one in each hidden file, one in a path and one in an ordinary diff.
- **PLANT** = the named mistake is put into the code by hand, the case must go red, and it is taken out again.

---

## In and out

**T-B4-01 The ways in** [app] (CV6, CV1, CV3)

| Row | From | Expected |
| --- | --- | --- |
| a | the third file in a finished task's list, by click, and by Enter | the page for that task, that file open and in view |
| b | "5 files changed" on a waiting gate card | the page for that task, no file open, no diff asked for, focus on the title |
| c | "Open in Changes" on a file's row of a review card, the section flagged and not, `approve` and `inspect` | the page for that card, that file open and in view |
| d | the same file, by a click on the row itself | its diff opens in the card as TODAY; no page |
| e | the same for a hidden file, from a task and from a card | its fold is open with the line why, and no text |

- Expected also: "Back", the title "Changes", the number of files beside it and the task's summary under it. OUT holds the list (a task only) and at most one diff, without `reveal: true`. No WRITES.

**T-B4-02 Where there is no way in** [app] (CV6, DM4)
- Rows: a running task; a task done without a commit; a discarded task; a gate card whose event has no number (an old one), and one whose number is 0; an answered gate card; an answered review card, and one replaced by a newer one.
- Expected: no link, the row reads as TODAY, and no Tab stop was added. A finished task keeps its links while a newer one runs.

**T-B4-03 The gate card's link** [app] (CV6, DM4)
- Rows: 5, 1 and 300 files.
- Expected: "5 files changed", "1 file changed", "300 files changed", and no list on the card. The card's own buttons and keys are as TODAY; Enter on the link doesn't answer the card.

**T-B4-04 Back and Esc** [app] (CV7)
- Setup: unsent words in the message box, the chat scrolled to its middle. Rows: each way in of T-B4-01; leaving by Back and by Esc; after other files were opened and the page was scrolled; with 20 new messages in the chat meanwhile.
- Expected: the chat, with the row it was opened from in view and the focus on that very link, not on its neighbour. On a review card the section is unfolded as it was. The unsent words are there. Esc sends nothing and stops no running task.
- Row, too: the row isn't there any more (the card was answered and folded). The focus is on the card's line, or on the message box if that is gone too (R1).

**T-B4-05 Esc with something on top, and other ways out** [app] (CV7, K2 of B2)
- Rows: the palette is open over the page; Ctrl+F on the page; leaving by the palette, by another chat in the sidebar, by Ctrl+N and by Memory.
- Expected: Esc closes the palette first and the page only with a second press. Ctrl+F does nothing (R2). In the other rows the page closes, and nothing asks or is sent for it.

**T-B4-06 One task, or one card** [app] (CV2)
- Rows: F1 and F2, which both changed `a.rs`: each page has its own task's diff. A card that covers both: `a.rs` once, with the card's diff. Two pages opened one after the other for the same path.
- Expected: requests carry the right task or card, and no diff kept from one page shows in the other. The line under the title is the task's summary; with several tasks it says how many (Q10); a task without a summary has no line.

## The list

**T-B4-07 Rows, order and numbers** [app] (CV3, CV8)
- Setup: FR answers files of every status, a file with 0 removed, one without counts, a hidden one of each kind, an unknown status.
- Expected: the order is the answer's. Each row has path, the card's words for the status, and "+12 -3"; an added file shows "+48" as in the picture. No counts where the answer has none, and never "+0 -0" in their place. A hidden file's row says which kind it is without being opened (for a card see T-B4-10). "5 files", "1 file".

**T-B4-08 300 files** [app] (CV3)
- Steps: open from a file among the first 100; "Show 100 more" twice. Then open the page with file 250 as its target.
- Expected: 100, 200, 300 rows, each path once, and the button is gone at the end. With exactly 100 files it never shows. Open folds stay open and keep their text. The focus goes to the first new row (R3). With file 250 as the target the page loads as far as needed, and that file is open and in view. A second press while the answer is out sends nothing.

**T-B4-09 "Show 100 more" fails** [app] (CV3)
- Rows: the request fails; the connection drops; the same again after a second press that works.
- Expected: the 100 files stay, a line says that the rest couldn't be loaded, and the button is still there. After the good answer the line is gone and no file stands twice.

**T-B4-10 A card's list** [app] (CV3, CV8, Q1)
- Setup: CARD, and a card with two sections that share files and leave out 3 and 7.
- Expected: no `task.changes` is sent. The files come in the order of the sections, a file of two sections once, at its first place. Counts and the hidden kind stand on a row once its diff was answered, and no counts after a cut one. The second card says "and at least 7 more" beside its number.

## A diff on the page

**T-B4-11 Asked for when opened, and kept** [app] (CV5)
- Steps: open the page from file 1; open file 2; fold it; open it again; click file 3 twice at once; leave and come back.
- Expected: one request for each opened file, none for the others, and none for the second opening. Nothing is called "Open all". A fold whose answer is out says that it loads. After coming back the files are asked for anew.

**T-B4-12 Lines and their numbers** [app] (CV4, PP2)

| Row | Patch | Expected |
| --- | --- | --- |
| a | `@@ -118,5 +118,6 @@` with one line removed and two added | 118, 119, 120 for the removed line, 120, 121, 122, 123: one column |
| b | two parts, the second moved by the first | the second part's own numbers |
| c | `@@ -1 +1 @@`, `@@ -0,0 +1,3 @@`, `@@ -1,3 +0,0 @@` | 1 and 1; 1 to 3; the old 1 to 3 |
| d | an added line `++ x`, a removed line `-- x` | an added and a removed line, not a header |
| e | "No newline at end of file" | said as a plain line, without a number, and the numbers after it are right |
| f | an empty added line, a line of spaces only | there, with sign and number |
| g | only the file's mode changed | the header lines as the card shows them, never an empty diff (Q6) |

- Expected also: every added line has "+" and every removed one "-" as text that a screen reader gets. Signs and words are those the card shows for the same answer.

**T-B4-13 Where lines are left out** [app] (PP3, Q6)
- Rows: one part that starts at line 1; one that starts at line 118; three parts; two parts with one line between them.
- Expected: one "…" between two parts and before a first part that doesn't start at line 1. It has no number and no sign. No `@@`. The added and removed lines on screen are as many as the row's counts.

**T-B4-14 No text to show** [app] (CV10)
- Rows: binary; a link, new and with a new target; a cut text; `unknownPath`; an answer without text that isn't hidden.
- Expected: the card's words for each: "Binary file"; the link's target as git's lines (Q6); the text and then "Cut here: the rest is too long to show."; "This file isn't in the change."; "svapna couldn't load this diff.". Never an empty diff.

**T-B4-15 One read fails** [app] (CV11, CV5)
- Steps: file 1's diff fails; open file 2; a push and a reconnect come; fold file 1 and open it again.
- Expected: file 1's row says so, file 2 shows, the list stays. File 1 is asked for again only by the last step.

**T-B4-16 Nothing in a diff comes alive** [app] (CV4, E1 of O9)
- Rows: HS as a path, as a line, as the summary; a lone CR in a line; a path of a file called `javascript:x`.
- Expected: visible codes and plain text on the row, in the row that stays at the top, in its full-path hint and in the lines. No element and no link is made from any of it. The request carries the path as it was given.

**T-B4-17 The open file's row stays** [browser] (PP1, CV1)
- States: a diff of 200 lines scrolled to its middle; two open files, scrolled from one into the next; the same with a path of 200 characters.
- Expected: the row stands at the top while its own lines scroll, on one line, with the file's name readable (R4), and gives way to the next row. It covers no line for good: a line reached by Tab or by opening isn't under it. One scroll bar on the whole page, and none inside it.

**T-B4-18 The worst sizes** [browser] (CV1, CV4, job walk)
- States: BIG with the 200-character path first and its 2,000-character line open; 300 rows; a hidden file open; a damaged copy's line; the gate card's link; "Open in Changes" on the review card with a 200-character path. At every size, and at 720x480 with double text.
- Expected: nothing scrolls sideways and nothing leaves its row. Long lines wrap under their own text, not under the numbers. At 720x480 with double text Back, the title and the first row are in view when the page opens from a gate card, and the opened file's row when it opens from a file; "Show" can be reached. The link on the card doesn't push the path off it. In greyscale added and removed lines can still be told apart. The accessibility check passes, light and dark. Two columns of numbers, as in the older pictures, are wrong (PP2).

**T-B4-19 By keyboard alone** [app], and once in [browser] (CV3, CV7)
- Steps: open from a file with Enter; Tab through the page; Enter and Space on a fold; "Show"; "Show 100 more"; Shift+Tab back; Esc. The same from the gate card.
- Expected: Tab goes through Back, then each row in order, with an open hidden file's "Show" after its row, then "Show 100 more". Lines are no Tab stops in this pull request. Opened from a file the focus is on that file's row (R3); from the gate card on the title, and the next Tab goes to the first row. Folds say whether they are open. After "Show" the focus is on the file's row (R3), never lost. The focused control is always in view and not under the row that stays.

## Hidden files in the window

**T-B4-20 Why it is hidden, and "Show"** [app] (CV9, PP4, CV8) **PLANT**

| Row | Kind | Line |
| --- | --- | --- |
| a | a secret name | "This file may hold secrets, so its text is hidden." |
| b | a deny rule | "You told svapna not to read this file" and nothing about secrets |
| c | added, while a hidden file was removed | its own line, which says neither (Q2) |

- Steps in each: open the fold; fold and open it; reconnect; replay the chat; press "Show"; press it twice at once in another run.
- Expected: no request with `reveal: true` before "Show", and one after it. The answer's `binary` and `cut` aren't read before it. Then the text shows. A reveal that fails, or has no text, shows the card's line and never an empty diff, and "Show" can be pressed again.
- PLANT: opening a fold asks with `reveal: true`. All rows go red.

**T-B4-21 The text goes when the page closes** [app] (CV9)
- Steps: "Show" on a file of each kind; leave by each way of T-B4-04 and 05; look for CANARY in the document, in the window's state and in its storage; open the page again.
- Expected: CANARY is nowhere. The file is hidden again and "Show" asks again. The same after a file was shown on the card and the page is opened for it, and after one was shown on the page and the user is back at the card (Q4).

**T-B4-22 Answers after the page closed** [app] (DM3, CV8)
- Rows: the list, a second hundred, a diff and a revealed diff are out when the page closes; the same when another task's page is opened meanwhile, with the same path in it.
- Expected: nothing of a late answer shows or stays in the state, and it asks for nothing more. A late diff or a late reveal counts for nothing on the card.

## Hidden files in the daemon

**T-B4-23 Which files are hidden** [daemon, D-HIDE] (CV9, CV8, DM1, DM2)

| Row | File | Expected |
| --- | --- | --- |
| a | `.env`, `sub/.ENV.local`, `key.pem`, `.npmrc`, `.ssh/config`; changed, added and deleted | hidden, secret name |
| b | `.env.example`, which the user allowed to read | hidden, secret name: the list decides, not the allow rule |
| c | `private/b.txt`, `private/deep/c.txt`, in another letter case too | hidden, denied |
| d | a deleted `private/gone/d.txt`, whose folder is gone too | hidden, denied |
| e | the same by a rule with the whole path of the user's folder, not of the copy | hidden, denied |
| f | `private/.env` | hidden, secret name (Q2) |
| g | `asked/e.txt`, `locked/f.txt`, `environment.md`, `keys.ts` | not hidden |
| h | a rule that denies a shell command which names `g.txt` | `g.txt` isn't hidden |

- Expected also: hidden files have no `added` and no `removed`, and are counted in `total`. The rule's text stands in no answer.

**T-B4-24 A renamed hidden file** [daemon, D-HIDE] (CV9) **PLANT**

| Row | Change | Expected |
| --- | --- | --- |
| a | `.env` renamed to `settings.txt` with one line changed | `.env` deleted and hidden, `settings.txt` added and hidden |
| b | `private/b.txt` renamed to `open.txt`, not a letter changed | both hidden |
| c | `.env` deleted, and two files added, one unlike it | both added files hidden |
| d | `.env` deleted, `a.rs` changed | `a.rs` isn't hidden |
| e | `.env` changed, a file added | the added file isn't hidden |
| f | BIG's size: the deleted `.env` is file 270, an added one is file 3 | file 3 is hidden in the first hundred already |
| g | a card that leaves the deleted `.env` out of its list | the added file is hidden in `review.diff` too |
| h | a card over two tasks: the first deletes `.env`, the second adds `n.txt` | hidden in the card's change; in the second task's own change it isn't |

- Expected also: without `reveal` neither the list nor a diff holds CANARY, and no answer shows a rename.
- PLANT: a file is judged by its own path alone. Rows a, b, c, f, g and h go red.

**T-B4-25 Nothing without `reveal: true`** [daemon, D-HIDE] (DM2, CV9) **PLANT**
- Rows: for a file of each kind, through `task.diff` and `review.diff`: `reveal` left out; `false`; `null`, `"true"` and 1; `true`; then left out again.
- Expected: the first two give path, status and kind, no text, and `binary` and `cut` false. The odd values are refused or count as false. `true` gives the text, and says binary or cut as for any file. The last asks as if nothing had been shown. CANARY is in the `true` answers only.
- PLANT: the daemon leaves out the check of `reveal`. Every row but `true` goes red.

**T-B4-26 A hidden file isn't read** [daemon, D-HIDE] (DM1, DM2, CV8)
- Setup: in the copy's object store the contents of every hidden file, old and new side, are replaced by garbage.
- Expected: `task.changes`, and both diffs without `reveal`, answer as in T-B4-23, without an error. With `reveal: true` it is an error that holds neither text nor path. The other files' diffs are right.

**T-B4-27 The card and the view hide the same** [daemon, D-HIDE] (CV8)
- Setup: a card that covers just one task. Expected: for every path of HIDE `review.diff` and `task.diff` give the same kind, and the same text where there is one, with and without `reveal`. `task.changes` has the same kinds. A secret name's `review.diff` answer still has `secret: true`.

**T-B4-28 A rule that changes while the page is open** [daemon, D-HIDE] (CV9)
- Steps: list; add a deny rule for `a.rs`; ask for its diff without `reveal`; take the rule away; ask again. The same with `review.diff` for the waiting card.
- Expected: the rule counts from the next request on: hidden, then text. In [app], the row then says what the diff's answer said, not what the list said.

**T-B4-29 Rules that can't be read** [daemon, D-HIDE] (CV9, Q9)
- Rows: the rules file is broken; it was changed outside svapna and not yet acknowledged.
- Expected: broken: no text of any file without `reveal: true`, in both diffs, and the list still answers. Changed outside: the rules in force are the ones the engine uses then.

## The review card's gate

**T-B4-30 Seen on the page, counted on the card** [app] (CV8)
- Setup: CARD. Steps: open `t.rs` by "Open in Changes", and `a.rs` on the page; Back; unfold `weakenedTests`.
- Expected: before the unfolding the section still isn't counted (Q3); after it, it counts at once, and Bring back's line names only `criticalPaths`. A request still out, or failed, on the page counts nothing. Shown on the card first, a file stays counted after a visit to the page.

**T-B4-31 One file isn't the section** [app] (CV8) **PLANT**
- Steps: unfold `criticalPaths`, with every answer held; open `a.rs` on the page and let only that one answer; Back. Then let `.env` answer; then `private/b.txt`; then "Show" on it.
- Expected: Bring back stays off, and its line names the section, until the last step is answered and `weakenedTests` counts too. Then `review.answer` carries both section ids, never paths.
- PLANT: a section counts after one of its files. The case goes red at the first look.

**T-B4-32 What counts as shown** [app] (CV8, O9 V5) **PLANT**

| Row | The file's state | Counts |
| --- | --- | --- |
| a | text; "Binary file"; a cut text | yes |
| b | a secret name with its hidden line, on the card or the page | yes, without "Show" |
| c | a denied file, or an added one beside a removed hidden one, with its hidden line | no |
| d | row c after "Show", with text, binary or cut | yes, pressed on the card or on the page |
| e | row c after a "Show" that failed, is still out, or was answered after the page closed | no |
| f | row d, then the page is closed and the text dropped | still yes |
| g | loading; failed; `unknownPath` | no |

- Expected also: in row c the section's unfolding doesn't press "Show", and the line beside Bring back says what is left.
- PLANT: a denied file counts with its hidden line. Row c goes red.

**T-B4-33 Nothing flagged** [app] (CV8, O9 V5)
- Setup: an `inspect` card without a flagged section, one denied file in it. Steps: open every file on the page, "Show" included; Back; then open "Show the whole change".
- Expected: Bring back is off until the last step (Q3), and then on without another "Show".

**T-B4-34 Another card, and the page's powers** [app] (CV8)
- Expected: a newer card with the same paths starts with nothing counted, also when the older one's page was open. The page has no Bring back, Keep, Discard, or any other control that sends WRITES, except "Show". The keys of the card do nothing on the page.

**T-B4-35 The daemon still checks** [daemon, D-HIDE] (CV8, O6 A2)
- Rows: every file was asked for, revealed too, and then `review.answer` `bringBack` with no `opened`, and with one of two flagged sections.
- Expected: `sectionsNotOpened` both times, and nothing is written to the user's folder.

## While the page is open

**T-B4-36 Answered or discarded meanwhile** [app] (CV11)
- Rows: the review card is answered in another window; a newer card replaces it; the gate card is answered with each of its three answers; the held task is discarded; each also with a diff out.
- Expected: one line at the top says what happened, once. The folds stay with their text, and can be folded and opened. An unopened file, "Show" and "Show 100 more" send nothing, and it can be seen that they do nothing. The title's number stays. Back works (T-B4-04, last row).

**T-B4-37 The copy is damaged or gone** [app] (CV11)
- Rows: it happens while the page is open; it was so before; a read-only copy, as a task and as a card.
- Expected: the first two: the list stays, or is the up to 100 files the chat has (Q7), and the opened file says that the private copy can't be read. Nothing is called an empty change. Read-only: a task's diffs show; on a card the line "svapna couldn't load this diff." as TODAY.

**T-B4-38 The connection drops** [app] (CV11, CV5)
- Steps: with one diff shown and one out, the connection goes; open a third file; it comes back.
- Expected: the shown text stays. The other two say that they couldn't be loaded, and load when they are opened again (R5). Nothing is sent by itself, above all no `reveal: true`.

**T-B4-39 The chat goes on** [app] (CV6, CV2)
- Steps: a finished task's page is open; a new task starts, asks for a permission and ends.
- Expected: the page stays as it is and can load more. No file of the new task appears. The waiting chat is marked in the sidebar as TODAY.

## The two methods

**T-B4-40 A finished task's files** [daemon, D-CHANGES] (DM1)

| Row | Task | Expected |
| --- | --- | --- |
| a | F1 | its five files in the order of the chat's line, right statuses and counts, `total` 5; the binary one without counts |
| b | F2 | its own files only, compared with F1's commit |
| c | F3 | everything as added (R6) |
| d | BIG's 3 MB file with one line changed | no counts (Q5); `task.diff` has the line |
| e | a line without an end-of-line, a file with CRLF, `+++ x` as an added line, a `-diff` attribute on a source file | counts as git's own numbers; they match the lines of `task.diff` |
| f | after later commits, and with the user's folder and the work tree changed | as before, byte for byte |

**T-B4-41 A hundred at a time** [daemon, D-CHANGES] (DM1)
- Rows over BIG: `from` 0, 100, 200, 250, 299, 300 and 1,000,000; -1, 1.5 and "1".
- Expected: 100, 100, 100, 50, 1, 0 and 0 files, `total` 300 each time. The parts joined are the whole list, each path once, and its first 100 are the chat line's. The last three are refused.

**T-B4-42 Which paths are taken** [daemon, D-CHANGES] (DM2)
- Rows, in F5: real files named `-p`, `[x].txt`, `a b.txt`, `é ü.txt`. Not in the change: `.`, the empty path, `:(glob)*`, `./a.rs`, `sub\a.rs`, `A.RS`, `../x`, a whole path, a file that the task didn't change, one that only another task changed, `.env`.
- Expected: the real ones give just their own diff. The others are `unknownPath`, `.env` too, and no other file's text is in any answer.

**T-B4-43 The held task comes from the held tree** [daemon, D-CHANGES] (DM1, DM2) **PLANT**
- Setup: HELD. Expected: list and diffs compare the task's start commit with the tree of the second run. The file changed since shows its old text, the deleted one is there, the new one and `made-by-check.txt` are not. What only the first run's tree had isn't there. Nothing of it changes after the work tree is emptied.
- Row, too: the stored tree is gone from the copy. That is an error, never the work tree's or the first run's change in its place.
- PLANT: the work tree is read. The case goes red.

**T-B4-44 The number on the gate card** [daemon, D-CHANGES] (DM1, DM4)
- Rows: HELD's card; a task held on a change of nothing; a card written as before this version; a tree that couldn't be stored.
- Expected: the first event has the number, equal to `total`. The others have none, and the rest of the event is as TODAY. The tree's id is in no message to any window and in no replay of the chat; the number is the same live and in the replay. Each run's record has its own tree and number.

**T-B4-45 `noChange` and the unknown** [daemon, D-CHANGES] (DM4, Q7, Q8)
- Rows, for both methods: F4; a running task; one whose gate card was answered with "Let it try again" and that runs now; a discarded one; a made-up task; a task of another chat; a made-up chat.
- Expected: `noChange` for the first six, `unknownChat` for the last. No answer holds a path. After HELD is marked done all the same, both methods give its commit's change.

**T-B4-46 The form and the limits of a diff** [daemon, D-CHANGES] (DM2, CV10)
- Rows: a changed, an added and a deleted file; a link; a binary file, by its bytes and not by its attributes; the diff over 262,144 bytes; a diff or textconv driver set in the copy.
- Expected: for the same two commits it equals `review.diff`'s answer, field by field. The long one is cut at 262,144 bytes on a whole character with `cut: true`. No driver is started. Paths and text go out raw.

**T-B4-47 A read-only copy** [daemon, D-CHANGES] (CV11) **PLANT**
- Expected: on the read-only copy `task.changes` and `task.diff` answer as for F1, and `review.diff` is still refused with `readOnly`.
- PLANT: `task.diff` keeps `review.diff`'s check. The case goes red.

**T-B4-48 A damaged copy is left alone** [daemon, D-CHANGES] (DM3, CV11, Q7)
- Setup: COPIES' second and third. Steps: both methods, several times; compare every file of the copy and of the chat's folder in the store, before and after.
- Expected: an error that the window can draw CV11's line from, and no text. Not a byte changed, nothing repaired, no state `damaged` stored or sent, and the gone folder isn't made again. Then one `review.diff` or the next task does what it does TODAY. An error in one file's contents fails that file alone.

**T-B4-49 Beside a running task** [daemon, D-CHANGES] (DM3)
- Steps: a task runs, held by the scripted provider; call both methods for the chat's older task; stop the run and bring back an older task while a seam holds a `task.diff` read.
- Expected: both answer while the task runs. Stop and Bring back aren't refused as busy and don't wait for the read. The chat's records have nothing new from it.

**T-B4-50 One after another, and off the main threads** [daemon, D-CHANGES] (DM3)
- Steps: with a seam holding window 1's first `task.diff`, send three more from window 1, one from window 2, and a `chat.list` from each. Then let go. In a second run window 1 disconnects while its read is held.
- Expected: only one read of window 1 has begun, and window 2's has been answered, as have both lists. The rest of window 1's answers come in the order asked. One that fails doesn't stop the next. After the disconnect the held read ends, nothing crashes, and window 2 still gets answers.

**T-B4-51 For the window alone** [daemon, D-CHANGES] (DM3)
- Steps: the existing client program, started inside the agent's job, calls both methods with right ids, with `reveal` too.
- Expected: refused with the code that `review.diff` gives it, before anything is read, and the answer is the same for a task that doesn't exist.

**T-B4-52 Nothing in a log** [daemon, D-CHANGES and D-HIDE] (DM3)
- Steps: after each daemon's last row, with the log at its fullest level, look through every file of its log folder, its output and its diagnostics.
- Expected: no CANARY: no path, no diff line, also not from the failed reads, the refused paths and the damaged copies. A control line written by the test shows that the search would find one. In [app], the window's own log holds none either.

**T-B4-53 After a restart, and older chats** [daemon, D-CHANGES] (DM1, DM4)
- Steps: restart the daemon; ask for F1, BIG and HELD again; a chat whose records are from before this version, with a finished task.
- Expected: the same answers as before. The old chat's finished task has its list and diffs.

**T-B4-54 Names on the wire** [daemon] unit, and [app] (DM1, DM2, DM4)
- Expected: both requests, both answers and the gate card with and without its number match their recorded JSON; the two methods are on the window's allow-list; an unknown kind of hidden file is hidden in the window, never shown.

**T-B4-55 Read off the changes** [diff] (DM3, CV8, veto 2)
- Expected: the protocol number is one higher and the generated types are fresh. The two methods have no path to the chat's claim, to the repair of `.git` or to the workspace record. There is one record of what was shown, not one each for card and page, and one function that decides what is hidden, used by the list and both diffs. Nothing for notes is in. No comment of several lines. The cases T-O9-111 to 114 and 131 to 134 stay and pass; where a denied file changes one, this document wins.

## In the real app

**T-B4-56 The job walk** [hand] (job walk, CV1 to CV9)
- Steps, with the scripted provider: finish a task; click a file in its list; Esc. Get a held task; its link; open a file; Back; answer the card. Get an `inspect` card with a denied file; "Open in Changes"; "Show"; Back; Bring back. Once by mouse, once by keyboard, at 720x480 with double text, with unsent words in the message box.
- Expected: one file's change is one click away from a task's list and from a review card's row, two from a gate card. Each way out leads to the row it came from. The unsent words are there at the end. The page looks like the pictures, with PP1 to PP4.

**T-B4-57 The end of a task still says what happened** [hand] (docs/development-process.md)
- Expected: `scripts/tests/end-look.ps1` is run once on the last commit and its look counts, since the finished task's line and the gate card change.

---

## The plants

| Mistake put in by hand | Must go red |
| --- | --- |
| the held task is read from the work tree (DM1) | 43 |
| the daemon leaves out the check of `reveal` (DM2, CV9) | 25 |
| the window reveals on opening (CV9; added here) | 20 |
| a flagged section counts after one of its files (CV8) | 31 |
| a file renamed from a secret name, with one line changed, is judged by its own path (CV9) | 24 |
| a file hidden by a deny rule counts before "Show" (CV8) | 32 |
| `task.diff` refuses a read-only copy (CV11) | 47 |

The spec's other plants (a note sent as typed, notes after the next task began, a link for a file that wasn't changed) belong to pull request 2.

## Which case covers which point

| Point | Cases | Point | Cases |
| --- | --- | --- | --- |
| CV1 | 01, 17, 18, 56 | CV11 | 15, 36, 37, 38, 47, 48 |
| CV2 | 06, 39 | DM1 | 23, 26, 40, 41, 43, 44, 53 |
| CV3 | 01, 07, 08, 09, 10, 19 | DM2 | 23, 25, 26, 42, 43, 46 |
| CV4 | 12, 16, 18 | DM3 | 22, 48, 49, 50, 51, 52, 55 |
| CV5 | 11, 15, 38 | DM4 | 02, 03, 44, 45, 53 |
| CV6 | 01, 02, 03, 39 | PP1 | 17 |
| CV7 | 04, 05, 19 | PP2 | 12, 18 |
| CV8 | 10, 22, 23, 27, 30 to 35 | PP3 | 13 |
| CV9 | 20, 21, 23 to 29 | PP4 | 20 |
| CV10 | 14, 46 | Job walk | 18, 56 |

57 cases.

## Readings used

Small points the spec doesn't say. The cases use these; a word from the coordinator changes them.

- **R1** When the row the page was opened from is gone, the focus goes to the folded card's line, else to the message box.
- **R2** Ctrl+F does nothing on this page, as on Memory.
- **R3** Opened from a file, the focus is on that file's row. After "Show" it is on the file's row, after "Show 100 more" on the first new row.
- **R4** The path in the row that stays is cut so that the file's name can still be read.
- **R5** After a lost connection a file that couldn't be loaded is asked for again only when the user opens it again, as on the card.
- **R6** A task whose commit has no parent is compared with an empty folder, as `review.diff` does for a card without a base.
- **R7** "Not on the wire" in DM1 is meant for the record of a run of the checks; the gate card's own event does carry the number (DM4).

## Questions

1. **What a review card's page can say in its list** (CV3, CV8; 10). The view is to use "the card's own list", but that list has only path and status, repeats files that stand in two sections, and leaves files out. So "+12 -3", the hidden kind and "5 files" have no source there. (a) A row shows path and status; counts and kind are added when its diff was answered; files of two sections stand once; beside the number "and at least 7 more", as on the card. (b) `task.changes` also takes a card, and gives the whole list with counts and kinds. (c) The card's event carries them, but rules can change after it. **Recommended: (a)**: nothing new on the wire, and nothing is shown wrongly; (b) if the folded rows must say it at once.
2. **How the window learns the kind, and its words** (CV8, CV9, PP4; 20, 23, 54). `review.diff` has only `secret: true`, yet the card must now treat a denied file differently from a secret name, and the added file beside a removed hidden one has no words. (a) The list and both diffs get `hidden` with one of three kinds: secret name, denied, added beside a removed hidden file; `secret` stays as it is. The third one's line: "A hidden file was removed in this change, and this may be the same file." A file with a secret name that is denied too is a secret name, and counts as today. (b) The same, but such a file is "denied" and needs "Show": stricter than today. **Recommended: (a).**
3. **Must a flagged section still be unfolded on the card when all its files were shown on the page?** (CV8; 30, 33). O9 V5 asks for both, the section opened and each diff arrived; CV8 speaks of the files only. (a) Yes, one click on the section, which then counts at once; the same for "Show the whole change". (b) No, the page is enough. **Recommended: (a)**: the gate stays exactly as strong, for one click.
4. **Does a hidden file shown on the page show its text on the card afterwards?** (CV8, CV9; 21). The record is shared, but the text is to be dropped. (a) Only "was shown" is shared; the card shows its hidden line and its own button, and the file counts. (b) The text too. **Recommended: (a)**, as CV9 says.
5. **"Too large" and "not read"** (DM1, CV10; 40). A file can't be known as binary without reading some of it, and `review.diff` has a limit for the diff, not for the file. (a) Hidden files aren't read at all; of the others at most the first 8,000 bytes are read to see whether they are binary; a file with more than 262,144 bytes on either side gets no counts, and its diff still shows, cut only when the diff itself is too long. (b) Counts for every text file, whatever its size. **Recommended: (a).**
6. **"Drawn as on the review card", and the card's words for links** (CV4, CV10, PP3; 12, 13, 14). The card shows git's header lines and `@@`; the pictures show neither. And the card has no words for a link. (a) The page leaves out the header and draws "…" for `@@`; when a change has no lines, as with a file's mode, it shows the header as the card does; a link shows git's own lines with its target; the card itself stays as it is. (b) The page shows all that the card shows, with numbers added. **Recommended: (a).**
7. **Errors, and a copy that was damaged before the page opened** (CV11, DM3, DM4; 37, 45, 48). The spec names only `noChange` and `unknownPath`, and with a damaged copy `task.changes` can't give the list that the page is to keep. (a) An unknown task is `noChange`; a damaged or gone copy is `readOnly`, as in `review.diff`; the page then draws the up to 100 files the chat has, without counts, and for a held task just the line. (b) New names for both. **Recommended: (a)**: no new words on the wire.
8. **A held task whose card was answered** (CV6, DM4; 45). The stored tree is still there when the task runs on, but the page is never for a running task. (a) `noChange` as soon as its gate card no longer waits, until the task has a commit. (b) The old tree for as long as the task is open. **Recommended: (a)**: it is what CV6 says, and the page that is open then loads nothing more anyway.
9. **When the user's rules can't be read** (CV9; 29). Then nobody can say which files are denied. (a) Every file is hidden until "Show", with a line that svapna can't read the rules; on the card each then needs "Show" to count. (b) Only secret names are hidden. (c) The last rules that could be read are used. **Recommended: (a)**: it only adds a stop, and it is rare.
10. **The line under the title for a card that covers several tasks** (CV1, CV2; 06). (a) "3 tasks"; with one task its summary. (b) Every summary, one under the other, which at 720x480 pushes the files off the screen. **Recommended: (a).**

## Where the spec doesn't agree with itself

- The job walk still says "a file … on a gate card" and "one click"; since v6 a gate card has one link, and a file is two clicks away.
- CV8's "the card's own list" can't give what CV3 and CV8 want on a row (Q1).
- DM1 says binary files aren't read for their counts, but only reading tells that they are binary (Q5).
- CV10 asks for words of the card that the card doesn't have for links (Q6).
- DM1's "not on the wire" and DM4's number on the card's event need R7 to fit together.
- DM2 speaks of "the two trees of DM1"; since v6 a held task has a commit and a tree.
- For pull request 2: FN2 uses "the up to 100 files the chat already has" for a held task too, but since v6 the chat has only their number.
- The pictures have two columns of numbers and don't show the gate card's link; PP2 and CV6 win.
