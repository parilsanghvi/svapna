# Clearer endings, newest message, keys, rename: test cases (written from the spec, before any code was read)

Test agent, 31 Dec 2026. Source: [pol3-6-endings-keys-rename.md](pol3-6-endings-keys-rename.md) v3; the B cases were brought in line with v4 before B's code was read. Also used: [pol1](pol1-try-again.md) TB1 to TB9, [end-look](end-look.md) and its cases. "(Qn)" points to a reading at the end.

**A** is the first pull request (window only), **B** the second (daemon and window). Where a case runs: **[C]** app, vitest in jsdom on the fake relay; **[B]** browser, the preview page; **[D]** daemon over the pipe with the stand-in model; **[U]** a unit test; **[R]** real app, the end-of-task look.

Texts are typed in the tests, never imported. **NEWLINE** = "Mark done puts the private copy's edits in your folder." **OLDLINE** = "Edits are in the private copy, not yet in your folder." **LINE** = either of the two. **JUMP** = the button "Jump to newest". **CARDLINE** = the line for a waiting card out of view. **BOX** = the message box.

## CE1 Where the edited files are (A)

- **T-POL3-01** [C] NEWLINE, and not OLDLINE, shows above the three buttons after: a stop by the user, a transient stop, a used-up quota, a second restart, a run that ended waiting on an open task; each with one successful `edit_file` and a private copy.
- **T-POL3-02** [C] The same with `write_file` alone.
- **T-POL3-03** [C] No LINE: only a shell command; an edit that failed; an edit that was denied; a read alone; no private copy.
- **T-POL3-04** [C] No LINE while the chat runs, after the task finished, was closed or was discarded.
- **T-POL3-05** [C] An edit of an earlier, ended task doesn't count for the open one.
- **T-POL3-06** [C] NEWLINE stands before Mark done in the page, OLDLINE before Close task; each is in no live region and shows once.
- **T-POL3-07** [C] After the page is loaded again (records replayed) the same LINE is there as before, also while a failed check's card waits.
- **T-POL3-08** [B] 720x480, double text, light and dark: NEWLINE, the three buttons and Resume are in view and not cut, and NEWLINE is one line high.
- **T-POL3-09** [R] The look finds NEWLINE on E7a, E8a, E8b, E9 and E11b, OLDLINE on E7b, and neither on any other ending.
- **T-POL3-87** [C] While a failed check's card waits: OLDLINE and not NEWLINE, the card has "Mark done anyway", and below are Close task and Discard without Mark done. Without a successful edit: the same buttons, no LINE.
- **T-POL3-88** [C] The card answered: no LINE while the chat runs; when that run stops with the task open, NEWLINE and Mark done, and OLDLINE is gone.
- **T-POL3-89** [C] Tooltips, to the letter: Mark done, Close task and Discard, with an edit, without one, and (the two that show) while a failed check's card waits.
- **T-POL3-90** [C] The buttons' accessible names are still exactly "Mark done", "Close task" and "Discard".
- **T-POL3-91** [C] NEWLINE as drawn is at most 56 characters.

## CE2 The header (A)

- **T-POL3-10** [C] No changed files: "no changed files of yours to copy in"; "nothing to copy in" is nowhere.
- **T-POL3-11** [C] Three files: "3 changed files of yours copied in, 1.2 KB"; one file: "1 changed file of yours copied in".
- **T-POL3-12** [C] The details' "Copied at start" line has its old words.

## CE3 A left-out nested repository is named (B)

- **T-POL3-13** [C] One path: the spec's sentence for one, to the letter. Two: the sentence for several. Five: all five. Eight: five and "and 3 more".
- **T-POL3-14** [C] No field (older record): the words of today. A discarded task: the words of today. Another flag beside it keeps its words.
- **T-POL3-15** [C] A path with a direction character, a line break or markup is drawn escaped.
- **T-POL3-16** [D] A commit that leaves out one, five and eight nested repositories: `nestedLeftOut` has at most 5, `nestedLeftOutMore` is absent, absent, 3; the same after a restart.

## CE4 Resume (A)

- **T-POL3-17** [C] `interruptedByRestart`: a button "Resume" on the stop line and no "Try again". `transient` and `rateLimited`: "Try again" and no "Resume". Every other stop: neither; `declined` has its own words and "Write a new message" (T-C5-21).
- **T-POL3-18** [C] One press, a double click and a held Enter each send one `chat.resume` with the chat's id; the button is off until the chat runs, and keeps the focus.
- **T-POL3-19** [C] A refusal shows in the chat's error line and the button is on again; `notResumable` shows nothing; a dropped connection turns it off and it is on after the next one.
- **T-POL3-20** [C] Only on the newest stop; gone when the task runs, is closed, finished or discarded; there again after a reload.
- **T-POL3-21** [C] Enter in the empty BOX still resumes and the faint text stays.
- **T-POL3-22** [C] Tab in BOX goes to Resume; from there over the three buttons to BOX. When it goes with the focus, BOX gets it.
- **T-POL3-23** [C] A setup chat has no Resume.
- **T-POL3-24** [B] 720x480, double text, dark: Resume is whole, beside or under the text, and neither is cut.

## CE5 "waiting on you" (B)

- **T-POL3-25** [D] `bringBack` for a clash, for another held reason, and not for `earlierNotBroughtBack`; gone after the changes are brought back; stays through a new message.
- **T-POL3-26** [D] `failedCheck` after a run that ended waiting with a failed last gate; ended by a new run, Mark done, Close task and Discard; a second run without a gate run doesn't bring it back.
- **T-POL3-27** [D] Each row of 25 and 26 is the same after a restart, and `chat.stateChanged` goes out on each change.
- **T-POL3-28** [D] Both true: `bringBack`. A gate card waiting: no `failedCheck`.
- **T-POL3-29** [C] Either value: the pill, the count with the sidebar hidden, a place in Ctrl+J's round and no finished dot; none of it while the chat runs or resumes. No Windows notification.
- **T-POL3-30** [C] Ctrl+J brings into view the waiting card, else the last held finished task, else the chat's end; from a waiting chat it goes to the next one, round and round.
- **T-POL3-31** [C] Without the field all is as today.

## CE6 The project's path (A)

- **T-POL3-32** [C] A path is drawn as drive, middle and folder name; the whole path is in the tooltip and is what a screen reader reads, once.
- **T-POL3-33** [C] `C:\site`, `C:\`, a UNC path and a path with forward slashes: nothing lost, nothing doubled.
- **T-POL3-34** [B] A 200-character path at 720x480 with double text: the drive, "…" and the whole folder name are in view; as much of the end as fits.
- **T-POL3-35** [B] A 200-character folder name: it is cut at its own end, and the page doesn't scroll sideways.
- **T-POL3-36** [B] A path that fits has no "…".

## CE7 The review card (A)

- **T-POL3-37** [C] `approve`: "This project's settings ask you to approve every change". `inspect`: "This project's settings ask you to look at every change". "review minimum" is nowhere.
- **T-POL3-38** [C] Beside another section: "Other changed files". As the only section but for the whole change: "Changed files". "Everything else" is nowhere.

## JN Jump to the newest message (A)

- **T-POL3-39** [C] Scrolled up, then: new text in the open answer, a new row, a user's message: JUMP shows each time.
- **T-POL3-40** [C] Scrolling up, opening a fold or a resize alone: no JUMP. At the end while text streams: no JUMP.
- **T-POL3-41** [C] A fold opened at the end, then new text: JUMP.
- **T-POL3-42** [C] JUMP goes when the reader scrolls back to the end, presses it, or opens another chat; coming back to the first chat doesn't show it by itself.
- **T-POL3-43** [C] With CARDLINE on screen there is no JUMP; when CARDLINE goes and the reader is still away with something new, JUMP shows.
- **T-POL3-44** [C] A press goes to the end, and text after that is followed.
- **T-POL3-45** [C] Pressed by Enter or Space: BOX has the focus. A click: the focus stays where it was.
- **T-POL3-46** [C] JUMP isn't in a live region, and the scroll position is the same before and after it shows.
- **T-POL3-47** [B] It stands where CARDLINE stands, at the same height, also at 720x480 with double text, dark; no row moves when it comes, and Tab through the rows leaves no control under it.

## KY Keys (A, but for F2)

- **T-POL3-48** [C] KY1: Ctrl+Tab goes down the sidebar's order, Ctrl+Shift+Tab up, round at both ends, setup chats included.
- **T-POL3-49** [C] KY1: chats in a closed group are passed over; an open chat inside a closed group is the starting point.
- **T-POL3-50** [C] KY1: the same with the sidebar hidden; the row is brought into view otherwise.
- **T-POL3-51** [C] KY1: from Settings it goes on from the chat behind; the only chat: back to it. No chat behind: the first, and with Shift the last. No chats at all: nothing.
- **T-POL3-52** [C] KY1: BOX has the focus after it, also with a permission card waiting; then "a" answers nothing; Tab reaches the card.
- **T-POL3-53** [C] KY2: Ctrl+L focuses BOX from a row, with a card waiting, and from a page (the chat is back first). No open chat: nothing.
- **T-POL3-54** [C] KY3: Ctrl+comma opens the settings of the open chat's project. No open chat, a setup chat, or that page already: nothing.
- **T-POL3-55** [C] KY4: a group open: all close, a call open inside too. A call open outside a group: it closes. All closed: the groups open and each call stays one line, and no result is asked for.
- **T-POL3-56** [C] KY4: a call left open inside a closed group doesn't count: the press opens the groups; the call isn't open after a close and an open.
- **T-POL3-57** [C] KY4: no group and nothing open: nothing. A review section and a permission card keep their state. From a page: nothing.
- **T-POL3-58** [B] KY4: the line at the top of the view stays where it is; at the end it stays at the end; 2,000 rows with 300 groups within half a second (best of several).
- **T-POL3-59** [C] KY5: Ctrl+/ and F1 open the dialog "Keys"; Esc, Close, Ctrl+/ and F1 close it, and the focus goes back.
- **T-POL3-60** [C] KY5: it has the groups and every older key the spec names, and no F2 in A. The list is compared with the keys the code takes, both ways.
- **T-POL3-61** [B] KY5: at 720x480 with double text it scrolls, by the arrow keys too, and Close stays in view under it.
- **T-POL3-62** [C] KY6: with a dialog, the API key card, a menu, a confirmation or the slid-over sidebar open, no key of the table does anything and each one's default is prevented. (B) The same while a chat's name field has the focus; with the field open and the focus elsewhere they work.
- **T-POL3-63** [C] KY6: a held Ctrl+L, Ctrl+O, Ctrl+comma, Ctrl+/ and F1 does nothing more, default prevented; a held Ctrl+Tab goes on.
- **T-POL3-64** [C] KY6: IME input is left alone, default not prevented; also Alt or the Windows key with each; Ctrl+Shift+L, O and comma; F1 with Ctrl or Shift. Ctrl+Shift+/ opens the list.
- **T-POL3-65** [C] KY7: unsaved text on a page is there again after Ctrl+Tab, Ctrl+L and back.
- **T-POL3-66** [C] KY8: the start screen says "Ctrl+/ lists every key." after New chat.
- **T-POL3-67** [C] F2 is in the list, and does a rename on a row. (B)

## RN Rename (B)

- **T-POL3-68** [C] RN1: "Rename" is the menu's first item; F2 on the row and on its More button; not for a setup chat, while disconnected, or with an older daemon. On a chat whose field is open it puts the focus there and changes nothing in it; while it saves, nothing.
- **T-POL3-69** [C] RN2: the name is selected; empty for no title; Enter, Tab and a click elsewhere save; Esc cancels and does nothing else; the same text, and leaving a field with nothing to see in it (empty, spaces, hidden characters only), send nothing and close it; Enter there takes the name away; a click on another chat saves and opens it, also in the slid-over sidebar.
- **T-POL3-70** [C] RN2: the window losing the focus and the list sorted while typing: the text and the focus stay.
- **T-POL3-71** [C] RN2a: no input and no second request while it saves; the focus goes to the row, unless it left before.
- **T-POL3-72** [C] RN2b: two chats, two fields; news about the chat leaves the text; the field goes with the chat. A window made narrow while one types: the field is there, unsent, when the sidebar is.
- **T-POL3-73** [C] RN2c, KY6: Ctrl+N, Ctrl+Shift+N, Ctrl+J, Ctrl+B, the arrow keys and the table's keys do nothing of their own in the field.
- **T-POL3-74** [U] RN3: control and direction characters, white space, zero-width characters, joiners kept but not at the end, only joiners is empty, 80 characters counted as the automatic title does, 80 wide characters.
- **T-POL3-75** [D] RN4, RN5: a name wins over the automatic title, an empty one brings that back; `meta.json` has `name` beside `title`; an older `meta.json` reads as before; it is there after a restart.
- **T-POL3-76** [D] RN6: the answer's `title`, or none; works while the chat runs; no record, no activity, no move; `chat.stateChanged` to two windows; a setup, an unknown and a deleting chat are refused; two quick renames: the second one stays.
- **T-POL3-77** [D] RN7: a named chat without a message isn't removed by the sweep or on leaving; a rename after the delete holds the chat is refused.
- **T-POL3-78** [C] RN7: a new chat renamed and left at once, with a slow and a failing daemon, isn't removed; New chat in this folder doesn't reuse it.
- **T-POL3-79** [C] RN8: the error's words; leaving sends and drops nothing; Enter tries again, Esc gives up; a chat that is gone closes the field; a dropped connection is such a failure, and the field stays with its text; out of sight, the problem line names the chat.
- **T-POL3-80** [D] RN9: no log line and no model request has the name.
- **T-POL3-81** [B] The field at 720x480 with double text, light and dark; a name of 80 wide characters, right-to-left text, one unbroken word.

## CE8 The heading of a task ended with Close task (p2.6-app T1, 1 Jan 2027)

**KEPT** = the heading "Closed, edits kept in the private copy". **ABANDONED** = the heading "Closed as abandoned". Each case also expects the other one to be nowhere.

- **T-POL3-92** [C] Closed with changes, nothing said yet about the folder: KEPT, with "Not brought back" and Bring back now. Closed with no changes: ABANDONED.
- **T-POL3-93** [C] Closed with changes and held, for each reason there is, also `clash` and `otherBranch`: KEPT.
- **T-POL3-94** [C] A review card waits for it, its answer was Keep in the private copy, or its answer was Bring back and the files aren't there yet: KEPT.
- **T-POL3-95** [C] Brought back straight away, after a hold, and after Keep in the private copy: KEPT before, ABANDONED after, live. Brought back with the user's own version of a file kept, or of every file (it counts as brought back, K9): ABANDONED.
- **T-POL3-96** [C] Two closed tasks, one brought back: each has its own heading.
- **T-POL3-97** [C] "Task finished", "Marked done", the folded "Finished" line and "Changes discarded" read as before with the changes not brought back, held, kept and brought back; KEPT is nowhere.
- **T-POL3-98** [C] No tick beside KEPT or ABANDONED, also with passed checks.
- **T-POL3-99** [C] The chat loaded again from its records shows the heading it had live: not brought back, held, kept, brought back.
- **T-POL3-100** [B] KEPT at 720x480 with double text: whole and uncut.

## Preview states [B] (acceptance 9)

- **T-POL3-82** A: `stopped-restart` (NEWLINE, Resume), `newest` (JUMP), `keys` (the list), a cut path; each at the normal size and at 720x480 with double text, dark.
- **T-POL3-83** B: the rename field, a named nested repository, the pill for `waitsFor`.

## Added while the Rust tests of B were written

- **T-POL3-84** [U] CE3, CE5, RN6 on the wire: each new field may be absent and is never null, the daemon refuses a `chat.rename` without a name, and the window's types have the fields as optional.
- **T-POL3-85** [D] CE3: the records of a discarded task have no `nestedLeftOut`.
- **T-POL3-86** [D] CE5: the last gate run counts, not the last `finish_task`: a later call with arguments that never reach the checks leaves `failedCheck`, also after a restart; a run the user stopped after its check failed has none.

## Readings

- **Q1** "Succeeded" (CE1) is a call whose result isn't an error, whether or not the file's bytes changed.
- **Q2** The start screen's sentence (KY8) comes after the button in reading order; its exact place is for the picture.
- **Q3** "Nothing" for a key (KY2 to KY4) still prevents the browser's action, as KY6 says it never happens.
