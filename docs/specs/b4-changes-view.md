# Spec B4: the changes view (255, then 268)

Read by: Neon 31 Dec 2026 v1 (10 findings, worked in), v2 (5 findings, worked in), Fable 31 Dec v3 (approved with changes, worked in), Neon v4 (4 findings, its fixes taken over); v5 was read whole. Paril 1 Jan 2027: A for CV6. This is v6: the code showed that a gate card lists no files and that no record names its tree, so "What is there today", CV3, CV6, CV7, DM1 and DM4 changed, and veto point 9 is new. Neon 1 Jan 2027 v6 (6 findings, its fixes taken over); this is v7, which also settles an unreadable rules file (CV9) and corrects CV11: a read-only chat never had a private copy. Fable 1 Jan v7 (approved with changes, worked in), and the test author's ten questions answered as recommended; Neon v8 (5 findings, its fixes taken over, but for the one on rules that cover the data folder: there the agent itself can read nothing either, so hiding is right); this is v9. Base: prelive with batches 1 and 2. Batch 4 of the v3 plan. Two pull requests: PR 1 the view, read only (daemon and window), PR 2 notes on lines and file names in answers. New screen: a picture and a job walk before code.

## What is there today
- A review card lists its files in sections; each opens its diff in place (`review.diff`, from the card's two commits, secret names hidden until asked for).
- A finished task's line lists up to 100 files with their status, and no diff. The card of a held task (its checks failed too often, so the user decides) says which check failed, and nothing about files.
- So after a task without a review card nobody can see in svapna what changed in a file.

## The view (PR 1)
- **CV1** A page, like Memory: Back, the title "Changes", the task's own summary line under it ("3 tasks" for a card that covers several), "5 files" beside the title. One scroll for the whole page.
- **CV2** It shows the change of one task, or of one waiting review card with all the tasks that card covers. It never mixes in anything else.
- **CV3** The files stand one under the other, in the order of the review card, else in the order `task.changes` gives, each a fold with path, status and "+12 -3". A review card's list knows only path and status, so there "+12 -3" and why a file is hidden come with its diff, a file of two sections stands once, and "and at least 7 more" stands beside the number. Opened from a file, that file is open and in view, also when it stands after the first 100. Opened from a gate card, no file is open, and the focus is on the title. The files are one Tab stop, with Up and Down between them, as every long list (b2 TB); an open file's own controls come after its row. Up to 100 files at first, then "Show 100 more"; when that fails, the files at hand stay and a line says so.
- **CV4** A diff is drawn in the review card's colours, without git's header lines; a change without lines, such as a new mode, shows the header. It has line numbers of the new file, or of the old one for a removed line. Long lines wrap. Added and removed lines keep their sign, so colour is never the only mark.
- **CV5** A diff is asked for when its fold opens, and kept while the page is open. "Open all" is left out: fifty diffs at once help nobody.
- **CV6** Ways in: a file in a finished task's list; on a waiting gate card a link "5 files changed", which opens the page without a file; and on a review card a link "Open in Changes" on every file's row (Paril, 1 Jan 2027: the diff stays on the card). The page is for a finished or held task or a waiting card, never for a running task.
- **CV7** Back goes to the chat, at the row it was opened from, with the focus on that link, or on the message box when the link is gone meanwhile. Esc does the same.
- **CV8** The review card's rules hold. For a card the view uses the card's own list and today's `review.diff`, and both get CV9's wider rule, so the card and the view hide the same files. `task.changes` says for each hidden file which kind it is, and gives no counts for it; for a card `review.diff` says it, asked without `reveal`. Which diffs were shown is kept in the window, in the one record the card has today, so a file shown here counts on the card too, once its section is unfolded there; the card itself still shows its hidden line. What counts as shown stays as O9 V5 decided it for files with a secret name: the line saying that it is hidden is enough. The files that CV9 adds to the hidden ones count only after "Show" has shown them, so the gate gets no weaker. A flagged section counts only when that holds for all its files. The daemon still checks it at the answer. The view itself can't bring back or keep.
- **CV9** A file counts as hidden when its path is on the permission engine's list of secret names, or when a deny rule of the user forbids to read it. svapna compares without finding renames, so a renamed file is a removed and an added one. Therefore every added file counts as hidden too when the same change removes a hidden file. While the rules file is there but can't be read, every file counts as hidden, because no deny rule is known then; no rules file means no deny rule. A deny rule is checked for the file's place in the private copy and in the user's own folder, by the permission engine itself, so it hides what the agent may not read, and what a rule names by the folder's full path. A secret name comes before the other reasons. The page says why a file is hidden and shows its text only after "Show", each time the page is opened. Nothing opens it by itself. Its text is dropped when the page closes.
- **CV10** A binary file and a diff that is cut say so in the words the card has today. A link shows git's own lines with its target.
- **CV11** When the private copy is damaged or gone, or one read fails, the page keeps the list and says at that file why its diff can't be shown. When the list itself can't be read, a line in its place says why. When the review or gate card is answered or the task discarded while the page is open, a line at the top says so, the folds stay, and nothing more is loaded.

## The daemon (PR 1)
- **DM1** `task.changes { chatId, taskId, from }` answers `{ files: [{ path, status, added, removed, hidden }], total }`, 100 files from number `from` on, in git's order of paths, so the next 100 follow on; a `from` past the end gives an empty list. For a finished task: between its commit's first parent and its commit. For a held task: between the task's start commit and the tree its checks last ran on, never the work tree as it is now. Each run of the checks stores that tree's id and its number of changed files in its own record, for svapna only. Only the last run's record counts, never an earlier run's tree. `added` and `removed` are left out for hidden files, for files over 10 MiB, which are not read for them, and for binary ones. `total` is the number the gate card shows.
- **DM2** `task.diff { chatId, taskId, path, reveal }` answers in the form of `review.diff`, with its limits and CV9's wider rule, between the same two ends as DM1. For a hidden file without `reveal: true` it answers without text and without reading the file. A path that the task's change doesn't list is `unknownPath`.
- **DM3** Both only read, for the window alone. Unlike `review.diff` they never claim the chat and never mend or mark a private copy: a failed check gives CV11's line. They work off the daemon's main threads, one after another per window, in the order asked. When the page closes, the window drops late answers and asks for nothing more; the one read that runs ends by itself. No path, diff or note is written to a log.
- **DM4** `noChange` is the answer for a task with neither a commit nor a waiting gate card whose tree is stored. So a running task gets it too, also when its checks have run before, and a held one once its card is answered. A stored tree or commit that can't be read is a failed read (CV11), not `noChange`; a private copy that is damaged or gone is `readOnly`, as in `review.diff`, and the page then draws the up to 100 files the chat has of a finished task, without counts; for a held task the line stands alone. The gate card's event carries the number of changed files when its tree is stored, and the window offers the link only then. So a card from before this version, or one without a change, has no link.

## Notes on lines (PR 2)
- **NT1** Notes can be written only while no task runs, on the chat's newest task, finished or held, or on the waiting review card. A click on a line, or Enter on it, opens a text field under that line. Enter makes a new line, Ctrl+Enter keeps the note, Esc closes an empty field and does nothing else; a field with words has "Cancel". A kept note shows under its line with "Edit" and "Delete". A message sent while a review or gate card waits does what a typed message does there today.
- **NT2** A bar that stays at the bottom of the window says "3 notes" and has "Send", "Copy" and "Delete all". Send keeps an open field's words as a note, makes one message of all notes and goes back to the chat. When a task starts, ends or is discarded meanwhile, or the review or gate card is answered, or svapna isn't connected, Send is off and a line says why, for example "The chat has moved on. You can copy your notes, but not send them for this task." Copy gives the text that Send would send.
- **NT3** The message has for each note the file, whether the line was added, removed or unchanged, its number in the new or old file, the line itself as a quote, and the note. The quote is one line, with characters that don't show written as codes. The whole message counts as pasted, the notes too: a short "do this" under a quoted command must not count as the user's own wish. So Auto may ask once more than it would for typed words.
- **NT4** Notes are held in the window only. An open field with words counts as an unsent note. Leaving the page with unsent notes asks "Send, keep writing or delete?", and without "Send" while Send is off. Closing the window asks "Keep writing" or "Close and delete the notes", never Send, so no paid task starts unseen.
- **NT5** At most 20 notes of 1,000 characters each, with the number left shown from the fifteenth on. A quoted line is cut at 120 characters. A line of a hidden file takes no note. svapna doesn't look for secrets in the quoted lines, also not in unchanged or removed ones, which the model may not have read before. So a line above Send says "The lines you noted, also unchanged ones, are sent to the model."
- **NT6** The lines of an open file are one Tab stop after its row, with Up and Down between them; the rows themselves are CV3's one stop.

## File names in answers (268, PR 2)
- **FN1** In an answer, code text that is exactly the whole path of a file the task changed becomes a link to that file in the view. A bare file name never does, because it could be another file.
- **FN2** Only in the last answer of the newest finished task; a held task's files aren't in the chat. It uses the up to 100 files the chat already has with that task, so nothing more is asked of the daemon. Nothing is added to the screen; the text gets the link look on hover and focus.
- **FN3** A name the model invented is no link, because it is not in the list the daemon gave.

## Not in this batch
Changes of the running task, side by side view, notes on several lines, editing in the view, open in an editor, diffs of the user's own folder, comments kept in the store.

## For Paril's veto
1. One task a time, not the whole chat (settled as plan point 8).
2. Two new methods that only read.
3. Notes live in the window and are lost with a crash. Keeping them would need a new store.
4. A message made of notes counts as pasted, so Auto may ask more often.
5. Notes only for the newest task, and only while nothing runs.
6. "Open all" is left out.
7. Files you forbade svapna to read are hidden here too until you press "Show", on the review card too.
8. svapna doesn't search quoted lines for secrets; it says above Send that they go to the model.
9. A held task's card gets one link, "5 files changed", not a list of files. A card from before this version has no link.
10. Each run of the checks records the id of the tree it ran on and its number of files, for svapna only. Nothing in git holds on to that tree, so a clean-up that the agent starts itself could remove it while the card waits. The page then says that the change can't be shown, and nothing else breaks. The other way would be a mark in the private copy that keeps it, with its own clean-up.
11. While your rules file is there but can't be read, every file is hidden until "Show", on the review card too.

## Tests, in short
Each number gets its cases from a separate test agent before it sees the code. Plants: the held task read from the work tree (DM1); the reveal left out (DM2, CV9); a flagged section counted after one of its files (CV8); a note sent as typed (NT3); a file renamed from a secret name, with one line changed (CV9); a file hidden by a deny rule counted before "Show" (CV8); an old record without a tree that still gets a link or an earlier run's tree (DM1, DM4); a file shown without "Show" while the rules can't be read (CV9); notes sent after the next task began (NT2); a link for a file that wasn't changed (FN3).

## Job walks
- **Look at a change.** In: a file in the task's list, "Open in Changes" on a review card, or "5 files changed" on a gate card, which shows the list first. Out: Back or Esc, to the row it came from. Main job: see what changed in one file, one click. Nothing unsent can be lost.
- **Send a line back.** In: a click on the line. Out: Send, or Back with a question when notes are unsent. Main job: file, line and words, Send: three actions. Worst: 720x480 at double text, a 200-character path, a line of 2,000 characters, 300 files, 20 notes.

The pictures: `pictures/changes*.png` (light, dark, small at double text), made by `pictures/draw4.mjs`.

## Points of the picture review (31 Dec: build it with these)
PR 1:
- **PP1** The open file's row stays at the top while its lines scroll, its path cut to one line there.
- **PP2** One column of numbers: the new file's, or the old one's for a removed line.
- **PP3** A line "…" stands where the diff leaves lines out, so "+12 -3" fits what is seen.
- **PP4** Each reason has its own line: "This file may hold secrets, so its text is hidden."; "You told svapna not to read this file."; "svapna can't read your rules file, so every file is hidden."; "This change removes a hidden file, and this may be the same text."

PR 2 (the note pictures are drawn again before its code):
- **PP5** While notes are allowed, a muted line under the summary says "Click a line to write a note", and lines have the usual hover ground.
- **PP6** "Delete all" stands apart from Copy and Send, asks "Delete 3 notes?" first, and isn't there with a single note.
- **PP7** A kept note is plain text on the panel's ground, not a box, with "Edit" and "Delete" in one row. "Edit" is back, against the second reviewer's cut: without it a typing mistake costs the whole note.
- **PP8** The bar says "1 note · Send gives the model your notes and the lines they are on." The number stays there when Send is off.
- **PP9** The noted line has one bar, at the row's left edge.
- To draw as well: the question on leaving, a 200-character path at double text, "Open in Changes" on the review card.
