# Clearer endings, newest message, keys, rename (polish packages 3 to 6)

Read by: Neon 31 Dec v1, v3 and v4, Fable 31 Dec v2. This is v4: v3 has what Fable settled, v4 Neon's five corrections to the words of RN1, RN2, RN8 and KY6. One point waits for Paril: CE5, how long and for what a chat says "waiting on you".

Paril approved the packages with the [V2 polish plan](https://claude.ai/artifact/C1UbzVjnSLMuHxktEKZkrC), call 1 (b), and on 31 Dec 2026 to build them beside outside tools (MCP). Issues 328, 256, 259, 260 and 261. Two pull requests:

- **A, window only:** JN, KY, and CE1, CE2, CE4, CE6, CE7.
- **B, daemon and window:** RN, CE3, CE5.

A window with an older daemon, or a daemon with an older window, works as today: every new field is optional.

## Clearer endings (issue 328)

- **CE1 Where the edited files are.** One line above Mark done, Close task and Discard: "Mark done puts the private copy's edits in your folder." While a failed check's card waits there is no Mark done below, and the line says "Edits are in the private copy, not yet in your folder." It shows when those buttons show for an open task that isn't running, the chat has a private copy, and at least one `edit_file` or `write_file` call of this task succeeded. It isn't said for a shell command alone, since the window can't tell what that changed: a line that is missing misleads less than one that is wrong. Nothing is said about it on its own to a screen reader; it is read with the buttons. Pointing at a button says what it does, with edits or without: Mark done "Ends the task and brings any edits into your folder.", Close task "Ends the task; any edits stay in the private copy.", Discard "Deletes any edits from this task, after you confirm." The line is at most 56 characters: a longer one takes two lines in the smallest window with double text and pushes Resume out of view.
- **CE2 The header.** "nothing to copy in" becomes "no changed files of yours to copy in". "3 changed files copied in, 1.2 KB" becomes "3 changed files of yours copied in, 1.2 KB". The details' "Copied at start" line keeps its words.
- **CE3 A left-out nested repository is named.** `taskFinished` gets an optional `nestedLeftOut`: the paths of the nested repositories the commit left out (`skipped` in `tasks.jsonl` has them today), at most 5, and `nestedLeftOutMore` for how many more. The finished line says "svapna didn't bring back `vendor/lib`, because it is a git repository of its own. It's still in the private copy." or, for several, "svapna didn't bring back `a` and `b`, because they are git repositories of their own. They're still in the private copy.", with "and 3 more" after the fifth. It replaces the general words for `nestedRepoSkipped` in that line; the other flags keep theirs. Without the field (an older record), and for a discarded task, the words stay as today. Paths are drawn escaped.
  - The plan said "still in your folder". That is wrong for this line: a nested repository in the user's folder never enters the copy, and the workspace details already name it. The one left out of a commit was made inside the copy.
- **CE4 Resume.** The stop after a second restart (`interruptedByRestart`) has a Resume button, under pol1's TB1 to TB9 with "Resume" for "Try again". Enter in the empty message box still resumes, and its faint text stays.
- **CE5 "waiting on you" for changes that couldn't be brought back and a failed check.** `ChatInfo` and `chat.stateChanged` get an optional `waitsFor`:
  - `bringBack`: the chat's last `taskBroughtBack` or `taskBringBackHeld`, those held for `earlierNotBroughtBack` left out, is a held one, whatever its reason. The plan said "a clash"; ten other reasons hold the changes with the same "Bring back now", so a chat with that button always says it waits. It lasts until the changes are in the folder or the chat is deleted.
  - `failedCheck`: the chat's last run ended `waiting` on an open task, the last gate run within that run failed, and no gate card waits. A new run, Mark done, Close task and Discard end it, and a new run that ends `waiting` without a gate run doesn't bring it back, also after a restart.
  - `bringBack` comes first when both are true, and a waiting card (permission, checks, review) before either. It is decided from stored records, never by reading the answer, so it is the same after a restart. It changes with the record, and `chat.stateChanged` goes out then.
  - The window treats either as waiting while the chat isn't running or resuming: the pill, the count with the sidebar hidden, the order of Ctrl+J, and no finished dot. Ctrl+J brings the waiting card into view if there is one, else the last finished task whose changes are held, else the chat's end. From a chat that waits, Ctrl+J goes on to the next one that does, round and round, so an old one never keeps it. No Windows notification is added.
- **CE6 The project's path.** When the path at the top is too long, its middle is cut. The drive stays, then "…", then as much of the end as fits, the folder's name always: `C:…\clientA\site`. Only a folder name that doesn't fit by itself is cut at its end. The full path stays in the tooltip and is what a screen reader reads.
- **CE7 The review card.** "This project's review minimum" becomes "This project's settings ask you to approve every change" (`approve`) or "This project's settings ask you to look at every change" (`inspect`). "Everything else" becomes "Other changed files", or "Changed files" when it is the card's only section but for the whole change.
- **CE8 A task ended with Close task** (Paril, 1 Jan 2027). Its heading is "Closed, edits kept in the private copy" while its changes are there: not brought back, held for any reason, or kept there on a review card. It stays "Closed as abandoned" when the task had no changes, and after Bring back has settled them.

## Jump to the newest message (issue 256)

- **JN1 When.** A "Jump to newest" button shows at the bottom of the chat's rows when the reader has scrolled away from the end and something new was added or written there since. It goes when the reader is back at the end, however they got there, and when another chat opens. Scrolling up, opening a fold or a resize alone shows nothing. Opening a fold stops following the end, as today, so text that comes after that shows the button.
- **JN2 One line at a time.** It takes the place of the line for a waiting card out of view ("waiting on you… Show"). While that line shows, this button doesn't.
- **JN3 What.** It goes to the chat's end, which then follows new text again. With a waiting card taller than the view, the end is the card's top, as today.
- **JN4 Focus.** Pressed by keyboard, the focus goes to the message box. A click leaves the focus where it was.
- **JN5** The text being read stays still, as today. The button stands where the line for a waiting card stands, at the same height, so it hides no more than that line. It moves nothing when it comes or goes, and isn't announced.

## Keys (issues 259 and 260)

| Key | What it does |
|---|---|
| Ctrl+Tab, Ctrl+Shift+Tab | Next and previous chat |
| Ctrl+L | Go to the message box |
| Ctrl+comma | Settings of the open chat's project |
| Ctrl+O | Close all groups of tool calls and calls if any is open, else open the groups |
| Ctrl+/ or F1 | List of every key |

- **KY1 Next chat.** The order is the sidebar's, top to bottom, setup chats included, and goes round at both ends. Chats in a closed group are passed over, but for the open one. It works the same with the sidebar hidden, and otherwise the chat's row comes into view there. From a page such as Settings it goes on from the chat behind the page; when that is the only chat, back to it. With no chat behind the page, Ctrl+Tab opens the first and Ctrl+Shift+Tab the last. The new chat's message box gets the focus, also while a permission card waits there, so a letter typed on never answers it; Tab reaches the card.
- **KY2 Message box.** From a page it goes back to the open chat first. It also takes the focus while a card waits. With no open chat it does nothing.
- **KY3 Settings.** With no open chat, for a setup chat and on that project's settings page it does nothing.
- **KY4 Tool details.** "Tool details" are the groups of tool calls and, inside or outside a group, each call's own details. If any that shows in this chat is open, all close; a call left open inside a closed group doesn't count, and closes with them. Else the groups open, each call as one line; the calls' own details stay closed, since opening hundreds would load every result. A chat with no group and nothing open stays as it is. Review sections, permission cards and everything else that folds stay as they are. The line at the top of the view stays where it is; a chat at its end stays at its end (JN3). It works only while a chat is on screen.
- **KY5 The list.** A dialog, "Keys", with every key of the app in groups: chats, the message box, in a chat, the window. It has the older keys too (Ctrl+N, Ctrl+Shift+N, Ctrl+J, Ctrl+B, Ctrl+S, Enter, Shift+Enter, Shift+Tab, Tab, Esc, Y/T/A/N, arrow keys and F2 in the sidebar). Esc, Close, Ctrl+/ or F1 closes it, and the focus goes back. When it doesn't fit, it scrolls, by the arrow keys too, and Close stays in view under it. F2 joins the list with pull request B.
- **KY6 When they stand down.** None of this table's keys does anything while a dialog (but Ctrl+/ and F1 close KY5's list itself), the API key card, a menu, a confirmation or the slid-over sidebar is open, while a chat's name field has the focus, or while the key is held down (Ctrl+Tab and Ctrl+Shift+Tab repeat). The browser's own action for them never happens, also then. A press that is part of IME input is left alone. With Alt or the Windows key they aren't ours, nor are Ctrl+Shift+L, O or comma, or F1 with Ctrl or Shift. Ctrl+/ counts with Shift too, since some keyboards need it for "/".
- **KY7** Leaving a page with unsaved text keeps the text, as today.
- **KY8 Finding it.** The start screen says "Ctrl+/ lists every key." under its New chat button.

## Rename a chat (issue 261)

- **RN1 Where.** "Rename" is the first item of the chat's menu in the sidebar, and F2 does it on a chat's row (its More button included). Not for a setup chat, not while disconnected, and not while an older daemon is still in use. On a chat whose field is open already it puts the focus in that field and changes nothing in it; while the name is being saved it does nothing.
- **RN2 How.** The title becomes a text field with the name selected; a chat without a title gets an empty field. Enter saves, and so does leaving the field: a click elsewhere or Tab. Switching to another program, or the list being drawn or sorted again, isn't leaving: the field keeps its text and gets its focus back. Esc cancels, and does nothing else. Text that is the same as the name it opened with saves nothing and closes the field, and so does leaving a field with nothing to see in it (RN3): only Enter there takes the name away. Clicking another chat saves and opens it.
- **RN2a Saving.** While the answer is on its way the field shows the text and takes no input, and nothing is sent twice. When it is saved the field closes, and the focus goes to the row if it was still in the field.
- **RN2b Each chat has its own field**, kept by the chat's id for as long as the window is open. News about the chat never changes the text in it. It goes when the chat is gone.
- **RN2c Keys.** While the field has the focus, Ctrl+N, Ctrl+Shift+N, Ctrl+J, Ctrl+B and the sidebar's arrow keys don't do their own thing.
- **RN3 The name.** The daemon cleans it as it cleans an automatic title: control and direction characters out, runs of white space made one space, then cut at 80 characters, counted as the automatic title counts them. Zero-width characters go too, but for the two joiners, and a joiner never ends the name. What is left empty, or only joiners, counts as empty. The field has no limit of its own. The cut isn't announced; the row's tooltip shows the saved name.
- **RN4 Automatic title.** An empty name takes the user's name away, and the automatic title is back. A user's name is never replaced by the automatic title. Titles still cost no model call.
- **RN5 Where it is kept.** `meta.json` gets an optional `name` beside `title`, which goes on as today. `title` on the wire is the name if there is one, else the automatic title, so every place that shows a title shows the name. An older svapna that writes the file drops the name; nothing else is lost.
- **RN6 The request.** `chat.rename { chatId, name }` gives `{ title }`, the title now, absent when there is none. It works in every state of the chat, also while it runs. It stores no record in the transcript, doesn't count as activity and doesn't move the chat in the list. `chat.stateChanged` goes to every window; an empty `title` in it says that the chat has none now, since an absent one says nothing. A setup chat, an unknown chat and one being deleted are refused.
- **RN7 A renamed chat is used.** svapna doesn't remove a chat with a name as an unused one. The window counts a chat as used while its field is open, saving or failed, and a title on a chat with no message is a name. That holds in all three places: leaving the chat, the sweep after connecting, and New chat in this folder, which otherwise goes to the open unused chat. The daemon looks for a name once more in the moment the unused chat goes: a name that came before keeps the chat, and a rename after that is refused.
- **RN8 When it fails.** The field stays with the typed text and takes input again, with "Couldn't save the name. Press Enter to try again." under it. Leaving it then sends nothing and drops nothing; Enter tries again and Esc gives up. A dropped connection is such a failure too: the field stays open with its text. Only when the chat is gone or being deleted does the field just close. When the field is out of sight by then (its group closed, the sidebar hidden or closed over the page), the window's problem line says "Couldn't save the new name of <title>.", and the field is there with its text when the sidebar is.
- **RN9 The name is never sent to a model** by this change, and no log line has it.

## Before the code

Pictures of the new words, the buttons, the key list and the rename go to Paril as a report with a veto.

## Worst cases

A 720x480 window with double-size text, light and dark; a 200-character path and a 200-character folder name; 300 chats; a chat of 2,000 rows with 300 tool groups (Ctrl+O within half a second); a name of 80 wide characters, right-to-left text and one unbroken word.

## Acceptance

1. CE1 for every ending of the end-of-task look: on E7a, E7b, E8a, E8b, E9 and E11b, on no other, and not when only a shell command ran.
2. CE5 for a clash, for another held reason and for a failed check: live, after a restart of the daemon, after a new message, after bringing back, after Mark done, Close task and Discard, with a waiting card beside an old clash, and a second run without a gate run, also after a restart; the pill, the count, Ctrl+J and the finished dot.
3. CE3 with one, five and eight nested repositories, an old record, and a discard.
4. JN while an answer streams, with a waiting card, by mouse, by keyboard, and after a fold is opened at the end.
5. Each key on each page and in each of KY6's cases; Ctrl+Tab into a chat with a waiting permission card, then "a", types an "a" and answers nothing; Ctrl+Tab over closed groups and with one chat; Ctrl+O with a review card on screen.
6. The key list has exactly the keys the app takes: a test compares it with the code.
7. RN2 to RN8 with a running chat, a new chat with no message, a restart, two quick renames, a new chat renamed and left at once with a slow and a failing daemon, the list sorted while typing, a click on another chat in the slid-over sidebar, a name of hidden characters, and an older `meta.json`.
8. The end-of-task look runs once for each pull request that needs it, and issue 328's five wrong answers ("where is the result") are right.
9. The daily browser checks have a preview state for the footer line, Resume, Jump to newest, the key list, the rename field and a cut path.
