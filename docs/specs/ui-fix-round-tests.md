# UI fix round: test cases

Test cases for the UI fix round in [p2.6-app.md](p2.6-app.md#ui-fix-round), written from the spec before reading the code. jsdom computes no CSS, so variants are checked by class name, order, focus and the disabled state; colours, hover and pressed looks are checked by screenshot (`scripts/tests/ui-shots.ps1`).

## U2 button variants

- **T-UI-U2-01** A live shell ask card with Always allow offered: Allow once carries the accent class; Always allow and Deny carry neither accent, primary, danger nor ghost (secondary).
- **T-UI-U2-02** A live init offer: Yes carries the accent class (it is the same choice as Allow once); No does not.
- **T-UI-U2-03** A chat with a live ask card, the composer and the sidebar: Allow once is the only button in the document with the accent class.
- **T-UI-U2-04** A replayed, already-answered ask (folded "Always allowed" line): no button in the document carries the accent class, and Undo carries the ghost class.
- **T-UI-U2-05** An open chat, connected: Send carries the primary class and not accent.
- **T-UI-U2-06** The empty state (no chat open): New chat carries the primary class and not accent.
- **T-UI-U2-07** The key card: Save key carries the primary class and not accent.
- **T-UI-U2-08** The key card after a key is saved while a task is stopped for the key: Continue carries the primary class.
- **T-UI-U2-09** The daemon-stopped card: Restart carries the primary class.
- **T-UI-U2-10** The connection error card: Try again carries the primary class.
- **T-UI-U2-11** The delete-chat card: its buttons in document order are Cancel then Delete; Cancel is secondary (since V2.5 D10b), Delete carries danger, neither carries accent or primary.
- **T-UI-U2-12** The delete-chat card just opened: `document.activeElement` is Cancel.
- **T-UI-U2-13** The delete-chat card just opened, Enter pressed without moving focus: the card closes and no `chat.delete` is sent.
- **T-UI-U2-14** The delete-chat card open, Esc pressed: the card closes and no `chat.delete` is sent (T4).
- **T-UI-U2-15** The delete-chat card open, Delete clicked: exactly one `chat.delete` is sent for that chat.
- **T-UI-U2-16** The delete-chat card open, connection drops: Delete is disabled and Cancel is not; after reconnect no `chat.delete` is sent without a new click (Q22).
- **T-UI-U2-17** The Discard confirmation: Discard carries danger and Cancel carries ghost; neither carries accent.
- **T-UI-U2-18** The Discard confirmation open, connection drops: Discard is disabled and keeps the danger class (Q22).
- **T-UI-U2-19** A queued message: its Edit and Remove buttons carry the ghost class and not accent.
- **T-UI-U2-20** An open task with nothing running: Mark done, Close task and Discard carry no accent class.
- **T-UI-U2-21** `styles.css` gives buttons a hit area of at least 28 px (a min-height or height of 28 px or more on the button rule).
- **T-UI-U2-22** `styles.css` has hover, pressed (`:active`) and disabled (`:disabled`) rules for buttons.
- **T-UI-U2-23** Primary fills with the text colour, accent with the accent colour, danger with the danger colour, and the hover and pressed looks in light, dark and forced colours: checked by screenshot.

## U3 native dialogs

jsdom has no `showModal()` or `close()`; the harness stubs them on `HTMLDialogElement` (set or remove `open`, `close()` dispatches `close`, `showModal()` on an open dialog does nothing). Top-layer stacking and the browser's own Esc handling are checked by screenshot and by hand in WebView2.

- **T-UI-U3-01** The key card at start: it is a `<dialog>` with `open`, opened through `showModal()`, with role `dialog` and the label "Gemini key".
- **T-UI-U3-02** The daemon-stopped card: a `<dialog>` with `open`, role `dialog`, `closedby="none"`, and an accessible name that is its title then the card's message (U6 carries the message in the label), with no `aria-describedby`.
- **T-UI-U3-03** The connection error card: a `<dialog>` with `open`, role `dialog`, `closedby="none"`, and an accessible name that is its title then the error copy (U6 carries the message in the label), with no `aria-describedby`.
- **T-UI-U3-04** The project question card: a `<dialog>` with `open`, role `dialog` and the label "Which project is this folder?".
- **T-UI-U3-05** The Delete card: a `<dialog>` with `open`, role `dialog` and the label "Delete chat".
- **T-UI-U3-06** A card's state goes away (Not now on the key card, Cancel on the Delete card): the dialog is unmounted and no `dialog[open]` is left in the page.
- **T-UI-U3-07** Each card takes focus when it opens: the key card its key field, the died card Restart, the connection error card Try again, the project card its first choice, the Delete card Cancel.
- **T-UI-U3-08** Focus was on a control that stays (the composer) when the key card opens on `authFailed`; Not now closes it: focus is back on that control.
- **T-UI-U3-09** The Delete card opened from c2's row menu while c1 is open, Delete clicked and c2 deleted (so the element that had focus is gone with its row), no permission card waits in c1: focus goes to the composer.
- **T-UI-U3-10** The same, with a live permission card waiting in c1: focus goes to c1's sidebar row, not the composer.
- **T-UI-U3-11** The key card open over a running chat, Esc: the card closes and no `chat.cancel` is sent.
- **T-UI-U3-12** The project card open, Esc: the card closes, no `project.answer` and no `chat.cancel` are sent.
- **T-UI-U3-13** The Delete card open over a running chat, Esc: the card closes, no `chat.delete` and no `chat.cancel` are sent.
- **T-UI-U3-14** The died card open over a running chat, Esc: the card stays open and nothing is sent (no restart, no `chat.cancel`).
- **T-UI-U3-15** The connection error card open over a running chat, Esc: the card stays open and nothing is sent (no `chat.cancel`).
- **T-UI-U3-16** A `cancel` event on any open card is prevented, so the browser never closes a card on its own Esc.
- **T-UI-U3-17** The died card gets a stray `close()`: it is open again afterwards.
- **T-UI-U3-18** The connection error card gets a stray `close()`: it is open again afterwards.
- **T-UI-U3-19** The Delete card open over a running chat, then a disconnect and the died card (Q22): both dialogs are open and the died card was shown modal after the Delete card, so it is on top; Esc closes neither and sends nothing (no `chat.delete`, no `chat.cancel`).
- **T-UI-U3-20** A live permission card and the Delete card open: Y, A and N answer nothing.
- **T-UI-U3-21** A live permission card and the key card open: Y, A and N answer nothing; after the key card closes, Y answers once.
- **T-UI-U3-22** The Discard confirmation opens from a focused Discard: focus moves to its Cancel.
- **T-UI-U3-23** The Discard confirmation closes by Cancel and by Esc: focus goes back to the footer's Discard.
- **T-UI-U3-24** The Discard confirmation just opened, Enter: it closes and no `task.discard` is sent (T4).
- **T-UI-U3-25** Opening a chat with no card waiting: the composer has focus.
- **T-UI-U3-26** Opening a chat listed with `pendingAsk`: the composer does not take focus.
- **T-UI-U3-27** A chat listed without `pendingAsk` whose live permission card is already shown, left for another chat and opened again: the composer does not take focus.
- **T-UI-U3-28** Opening a chat while the key card is open: focus stays in the key card.

## U7 task footer

- **T-UI-U7-01** An open task, nothing running: Mark done, Close task and Discard sit in one footer that comes after every chat row in the page and is not inside the virtualised rows.
- **T-UI-U7-02** The footer is laid out on the content column: its rule in `styles.css` uses `--content-width`.
- **T-UI-U7-03** Discard clicked: the confirmation shows inside the footer, outside the virtualised rows.
- **T-UI-U7-04** A chat with 200 rows, scrolled to the top so the last rows are not rendered: the footer and its three buttons still show.
- **T-UI-U7-05** The footer shows no buttons while an answer runs or the chat is interrupted, and has no Discard in a read-only chat (T3).
- **T-UI-U7-06** The footer's buttons still act: Mark done sends `task.markDone`, Close task `task.close`, and Discard then the confirmation's Discard `task.discard`.
- **T-UI-U7-07** A `taskFinished` event: the footer goes away, and the task end shows as one divider ("Task finished", "Marked done", "Closed, edits kept in the private copy", or "Closed as abandoned" when it changed nothing). Once its changes are back it is one folded line with no check mark (T1a), never when abandoned.
- **T-UI-U7-08** A finished task's end has exactly one divider line (no second rule around its card), and a task start keeps its one thin divider (T1).
- **T-UI-U7-09** A finished task whose changes were not brought back: Bring back now carries the primary class and not accent, and clicking it sends `task.bringBack`.
- **T-UI-U7-10** A discarded task: one divider with "Changes discarded (N files)", and no footer.

## U5 sidebar rows

Each line of a row (the folder name, then the date and state) stays on one line with an ellipsis; jsdom has no layout, so the ellipsis and the hover look are checked in `styles.css` and by screenshot.

- **T-UI-U5-01** Three chats, c2 open: only c2's row has `aria-current`; after opening c3, only c3's row has it.
- **T-UI-U5-02** Focus on the first row, ArrowDown: focus moves to the second row; ArrowUp: back to the first. The open chat does not change.
- **T-UI-U5-03** Focus on the last row, ArrowDown, and on the first row, ArrowUp: focus stays on a row in the list.
- **T-UI-U5-04** Focus in the composer, ArrowUp and ArrowDown: focus stays in the composer.
- **T-UI-U5-05** Each row has a ⋯ button with an accessible name; clicking it opens the same menu as right-click (role `menu` with Delete chat), and its Delete chat opens the Delete card for that row's chat.
- **T-UI-U5-06** The menu opened from ⋯ closes on Esc and sends nothing.
- **T-UI-U5-07** Right-click on a row still opens the menu (X1).
- **T-UI-U5-08** Every row has its "+" button in the page (so focus can reach it), and `styles.css` shows it on hover, on focus within the row and on the open row, hiding it otherwise without `display: none` or `visibility: hidden`.
- **T-UI-U5-09** `styles.css` keeps the row's name line and its date-and-state line on one line each (`white-space: nowrap`, `overflow: hidden`, `text-overflow: ellipsis`), and the state pill never wraps.
- **T-UI-U5-10** A running chat's row shows its state as a pill element with the state's text.
- **T-UI-U5-11** Chats listed with different creation times show newest created first (S2), and a state change does not reorder them.
- **T-UI-U5-12** The Delete card opened from a row's ⋯ menu, Cancel clicked: focus goes back to that row's ⋯ button, which had focus when the card opened (U3).

## U4 notices, key card, Copied, minimum window

- **T-UI-U4-01** A `changedOutside` rules status: the rules notice sits under the status line (after it in the status bar, not inside the status line's row) and shows C1's sentence once; its block layout is checked by screenshot.
- **T-UI-U4-02** Two projects with rules notices (`changedOutside` and `unreadable`): C1's sentence appears exactly once in the page.
- **T-UI-U4-03** No rules notice: C1's sentence is nowhere in the page (Q20).
- **T-UI-U4-04** The key card's field has a visible `<label>` with text, tied to the field.
- **T-UI-U4-05** Save with an empty field, and with only spaces: the card says "Paste your key first" and `set_key` is not called.
- **T-UI-U4-06** The key card at start (no stopped task): Save with a key calls `set_key` once and the card closes, with no Continue and no `chat.resume`.
- **T-UI-U4-07** An open chat stopped by `authFailed`: Save keeps the card open with Continue, and nothing resumes by itself; Continue sends one `chat.resume` and closes the card (S8, C22).
- **T-UI-U4-08** The key card has "Get a key": activating it calls `open_url` once with an https URL and nothing else navigates.
- **T-UI-U4-09** A Copy button (the workspace path): after a click it says "Copied", still at 1.49 s, back to "Copy" at 1.5 s, and the clipboard got the text.
- **T-UI-U4-10** After "Copied" goes back to "Copy", the app has no timer left (P1.6 N4).
- **T-UI-U4-11** The window's minimum size is 720×480: the main window is built with that minimum (`min_inner_size(720.0, 480.0)` in `src-tauri/src/lib.rs`, where the window is made in code), and checked by hand by resizing.

## U6 live regions, the working line, tool verbs

"Saw the run start" means the open chat went to running while the window was visible and that chat stayed open since; opening a chat that is already running shows no seconds.

- **T-UI-U6-01** The open chat goes to running while the window is visible: the working line shows a dot, the elapsed seconds (3 after 3 s) and "Esc to stop".
- **T-UI-U6-02** Opening a chat that is already running: the working line shows the dot and "Esc to stop" but no seconds, even after 3 s.
- **T-UI-U6-03** A run seen from its start, then another chat opened and the first opened again while it still runs: no seconds.
- **T-UI-U6-04** The run starts while the document is hidden; the document then becomes visible: no seconds.
- **T-UI-U6-05** A run seen from its start, then the document becomes hidden: no app timer runs while hidden.
- **T-UI-U6-06** The run ends (idle): the working line goes away and no app timer is left (P1.6 N4).
- **T-UI-U6-07** With the working line showing, Esc sends one `chat.cancel` (S6).
- **T-UI-U6-08** A pending `edit_file` call shows "Editing a file…" and not `edit_file`; pending `write_file`, `read_file` and `run_shell` calls each show a verb line ending in "…" without their raw names.
- **T-UI-U6-09** Once the tool result arrives, the line shows the result's display as before.
- **T-UI-U6-10** The page has exactly one polite live region and one assertive live region, and still one of each after switching chats and opening a card.
- **T-UI-U6-11** The open chat goes running and then idle: the polite region's text changes each time; the assertive region stays empty.
- **T-UI-U6-12** The open chat stops with an error (`transient`): the assertive region says so.
- **T-UI-U6-13** The died card's and the connection error card's accessible name includes their message.
- **T-UI-U6-14** The working line is not inside the virtualised rows, and every animation or transition in `styles.css` changes only `opacity` or `transform` and is turned off under `prefers-reduced-motion: reduce`. Pausing while the document is hidden is checked by hand.
- **T-UI-U6-15** A message whose send fails with an error the composer shows: the assertive region announces that error too.
