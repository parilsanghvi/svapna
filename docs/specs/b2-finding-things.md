# Spec B2: finding things (96, 97, 257, 258, 317)

Read by: Neon 31 Dec 2026 v1 (8 findings, worked in), Fable 31 Dec v2 (approved with changes, worked in), picture review 31 Dec (15 points, worked in); the test author's questions answered (v5), Neon 31 Dec v5 (5 findings, worked in), Neon 31 Dec v7 (4 findings on the changed lines, worked in) and v8 (approved); v9, CB10 to CB13 added: Neon 1 Jan 2027 v9 (5 findings) and v10 (2 findings), both worked in, v11 approved; Fable 1 Jan v11 (approved with two changes of wording, worked in as v12). Base: prelive with batch 1. Batch 2 of the v3 plan. One pull request (CB1): the palette and one Tab stop (96, 317), finding text (257, 258), files with @ (97). New screens: the palette, the find bar and the file list get a picture and a job walk before code.

## Keys

- **K1** One table names every key of the window with its words (`app/src/model/keys.ts`); the window's key handler, the hints in buttons and the palette read it. The keyboard map (259, polish round) shows the same table. Whoever is second uses what is there.
- **K2** New keys: Ctrl+K opens the palette, Ctrl+F finds in the open chat, F3 and Shift+F3 go to the next and last find. All three work while typing. Ctrl+F and F3 do nothing on a page without a chat, and F3 nothing while the find bar is closed. WebView2's own find stays off, as today.
- **K3** None of the three does anything while another dialog is open, and none answers a permission card.

## Palette (PA): 96

- **PA1** Ctrl+K opens a dialog with one text box and one list. The box has the focus, the first row is marked. Up and Down move the mark, Ctrl+Home and Ctrl+End to the ends (Home and End stay with the text), Enter chooses, Esc closes and gives the focus back to where it was. Ctrl+K again closes it.
- **PA2** While the box is empty, the five chats last active come first, without the open one, so Ctrl+K and Enter goes to the chat before this one. Then the actions. **Actions**, only those that can be done now: New chat; New chat in this folder; Open the chat that waits longest; Mark this task done; Close this task; Discard this task; one row per mode this chat may take; Settings of this project; Memory; Dreams; Show or hide the sidebar; Open the log. Each shows its key where it has one.
- **PA3** An action does exactly what its button does, with the same question before it and the same refusals. The palette never skips a confirmation. Choosing Auto goes the way of the mode menu, notice included.
- **PA4 Chats** show title, folder and time, newest first. With text in the box, actions and chats are filtered together: every word must occur in the action's words, or in the chat's title or folder, in any order and letter case. Names that begin with the text come first, and the group with the best match stands first.
- **PA5** With two or more characters, the last row is "Search all chats for “…”" (SE), and Ctrl+Enter chooses it from anywhere in the list; the row shows that key.
- **PA6** With text at most 8 chats show; more words narrow them, and SE finds the rest. The list scrolls inside the dialog, which never reaches past the window. "Nothing matches" when it is empty.
- **PA7** While not connected, every row stays, those that need the daemon are greyed and Enter on them does nothing, and a line under the box says "Not connected". Ctrl+Enter does nothing then either.
- **PA8** Titles and folders are shown escaped, as in the sidebar. A long title or folder is cut, never the time; at the smallest size the folder and time go on a second line. The marked row, here and in every list of this spec, has a bar at its left as well as its ground.
- **PA9 Slash commands.** `/new`, `/done`, `/memory`, `/settings`, `/log`, `/ask`, `/accept-edits`, `/auto` and `/search` join `/remember` and `/dream now` in today's list, under PA2's conditions and with PA3's questions and notices. A command counts when the message is exactly that command and its letters were typed; `/search` takes words after it, typed or pasted. `/remember` stays as it is today, pasted parts keeping their mark. Discard is in the palette only, because it throws work away. A typed command that can't be carried out now (no open task, Auto not offered, `/search` without words) is not sent: a line says why, and the text stays in the box. A pasted command is never carried out; like any other text it is sent as written.
- **PA10** Not here: Replace API key (after Claude), Rename a chat (polish round adds its row).

## One Tab stop (TB): 317

- **TB1** The sidebar's chats and groups are one Tab stop, and so is each long list in Memory that isn't yet. Tab enters at the open chat, else at the row last used, else at the first. Tab again leaves the list.
- **TB2** Up and Down go through the visible rows, Home and End to the ends. Left on an open group closes it, Right on a closed one opens it. Right on a chat, or on an open group, goes to that row's first button, then to the next; Left goes back button by button to the row. Enter or Space presses.
- **TB3** Screen readers get today's roles (lists, buttons, the open chat marked as current), with one line on the list that says how the arrow keys move. A tree with cells would tell them more, but a wrong one is worse than none, so it waits until it can be heard with NVDA (batch 10).
- **TB4** The context-menu key and Shift+F10 open the row's menu.
- **TB5** When the row with the focus goes, the next one takes it, else the one before, else New chat. A row that moves because its chat became active keeps the focus.
- **TB6** The daily accessibility check walks every stop: the allowance for long lists (`CUT`) goes, and "How AC works" says so.

## Find in a chat (FC): 257

- **FC1** Ctrl+F opens a bar under the chat's header, over its whole width; the chat gets shorter, and nothing is covered: a text box, "3 of 17", and three small buttons, Previous, Next and Close, that stay in one line at the smallest size. With text marked in the chat, that text is filled in. Ctrl+F again marks the box's text. Esc closes it and gives the focus back.
- **FC1a** The count says "3 of 1,000+" when `cut` is true.
- **FC2** It searches what the chat holds: the user's messages, answers, notes and cards as shown, command lines, and the full results of tools, also in closed details and results the window hasn't loaded. No patterns. One written rule says what counts as a find, for the window and the daemon alike: letter case is folded character by character, finds don't overlap, and the text is the one shown. Both sides run the same list of examples in their tests.
- **FC3** Counting starts 150 ms after the last key. The window searches its own rows; for tools' results it asks the daemon (`chat.find`), also for those already open, so none is counted twice; once a detail's text is loaded, the window's own count takes the place of the daemon's for it. The number grows when the answer comes, without moving the mark the user is at.
- **FC4** Enter or F3 goes to the next find, Shift+Enter or Shift+F3 back, round the ends. The first find shown is the nearest one above the end of what is on screen. Going to a find opens the closed detail that holds it, loads its text if needed, and scrolls it into the middle. A detail that find opened closes again when find goes on to another, unless the user touched it. At most 200 finds are marked in one detail, always with the current one.
- **FC5** Finds are marked in yellow with dark text (two new tokens; the accent stays with the card that asks) by the browser's own highlight, so the text itself isn't changed; the current one also gets a thin box drawn over it, since that highlight can't draw an edge; in high contrast the box takes the system's highlight colour.
- **FC6** While an answer is written, new finds are counted and the view doesn't move.
- **FC7** `chat.find { chatId, query }` answers `{ hits: [{ seq, count }], cut }` for tool results only, at most 1,000 results; `query` is 1 to 200 characters, else `invalidQuery`. It reads the chat's records once, piece by piece, off the daemon's main threads, yields to running tasks, and never writes. A new `chat.find` from the same window ends the one before (`superseded`).

## Search all chats (SE): 258

- **SE1** "Search all chats" from the palette or `/search words` shows a page: the words in a box, and results grouped by chat, newest activity first; each has the chat's title, folder and time and up to 3 lines with the words in them, each a link with the usual hover and focus. The count stands beside the heading, and the top scrolls away with the page. "12 chats" is the count, "More than 50 chats" when it was cut, and "More in this chat" under a chat with further lines. A line says: "Results of tools aren't searched here. Open a chat and press Ctrl+F for those."
- **SE2** It searches titles, the user's messages, answers and finish summaries. Not tool results: they would drown the rest, and FC finds them once the chat is open. All words must occur in the same message, in any order; letter case doesn't matter.
- **SE3** The search starts on Enter, never while typing. A new search or leaving the page stops the one that runs. While one runs, the first Esc stops it and keeps what was found; the next Esc leaves the page.
- **SE4** `chat.search { query }` answers `{ chats: [{ chatId, hits: [{ seq, line, ranges }] , more }], cut, unread }`, at most 50 chats and 3 lines a chat, each line at most 200 characters round the first find, with `stopped: true` when it was stopped. `chat.stopSearch {}` ends it, and does nothing when none runs. `query` is 1 to 200 characters and at most 10 words, else `invalidQuery`. One search runs per window; a second ends the first (`superseded`). The daemon reads the stored chats one after another, record by record, off its main threads, skips tools' results without parsing them, holds one record in memory at a time, and yields to running tasks. No index, nothing stored.
- **SE5** A chat that can't be read is counted in `unread` and named by a line at the end; the search goes on. Chats being deleted and onboarding chats are left out.
- **SE6** Choosing a line opens the chat at that message with the find bar open. The bar holds the first of the words found in that line and finds as always. Back returns to the results as they were.
- **SE7** Measured with 200 chats of 200 turns: at most 1 second on Paril's PC while it is quiet. If it takes longer, this goes back to the plan (an index).

## Files with @ (AT): 97

- **AT1** Typing @ at the start of the message or after a space or line break opens a list of files above the box, in a place of its own: the chat moves up, so a card that asks isn't covered. When the window is small it shows three rows and scrolls: Up, Down, Enter or Tab choose, Esc closes and leaves the @. An @ inside a word (a mail address) opens nothing, and neither does a pasted one.
- **AT2** What follows the @ filters: names that begin with it, then names that hold it, then paths that hold it; shorter paths first. A long path is cut in its middle, so that the file's name stays. At most 8 show.
- **AT3** Choosing puts the file's path, relative to the chat's folder with forward slashes, in place of the @ and the letters after it, followed by a space; a path with a space goes in backticks. Only the path is put in, never the content. It counts as pasted, not as typed, because a file's name is not the user's own words.
- **AT4** The files are those of the chat's private copy, as the agent's own list tool sees them: ignored files, `.git` and links are left out. Files the permission engine counts as secret are left out too (its own list, not a second one), and so is what a deny rule of the user forbids to read, and so are names with characters that don't show.
- **AT5** `chat.files { chatId, query }` answers `{ files: [path], cut }`, at most 8. `query` is at most 200 characters. The daemon lists a chat's files once, off its main threads, for all questions that come meanwhile, keeps the list for 10 seconds after its last use, and reads at most 50,000 files; beyond that `cut` is true and the list ends with "More files than svapna lists here."
- **AT6** While the private copy is still being made, the files are those of the user's own folder, under the same filters; that is what gets copied. While not connected the list doesn't open.

## Rules for all

- **R1** The four new methods (`chat.find`, `chat.search`, `chat.stopSearch`, `chat.files`) are for windows only: a process svapna started can't call them, as with `chat.setMode`. The relay's allow-list gains them, and `PROTOCOL_VERSION` goes up by one per pull request that changes the wire.
- **R2** Queries and results stay out of every log.
- **R3** No new dependency.
- **N1** Nothing here sends a message or answers a card by itself.
- **N2** No model call anywhere: finding costs no tokens.

## Job walks

- **Palette.** In: Ctrl+K, anywhere but in a dialog. Out: Esc, back to where the focus was. Main job, another chat: Ctrl+K, two letters, Enter. Unsent words in the message box stay. Worst: 720x480 at double text, long titles.
- **Find.** In: Ctrl+F. Out: Esc. Main job, the next place: type, Enter. Nothing unsent can be lost. Worst: a long chat with closed details.
- **Search page.** In: the palette's last row or `/search`. Out: Back or Esc, to the page before. Main job, a message in an old chat: Ctrl+K, words, Ctrl+Enter, one click. Worst: 50 chats with long lines.
- **Files.** In: @. Out: Esc, or a space. Main job: @, two letters, Enter. What was typed stays. Worst: long paths, 60,000 files.

The pictures: `pictures/*.png` (light, dark, small).

## Worst cases

720x480 at double text size; 400 chats in 30 folders; titles of 200 characters; a chat of 200 turns with 5,000 finds; a tool result of 1 MB; a folder with 60,000 files; a search during a running task. In all of them the text box and the first two rows of a list stay in view.

## Settled with the reviewers

Tool results stay out of the search over all chats, without a tick, until real use asks for one. A pasted command is text. The sidebar's tree for screen readers waits for NVDA.

For Paril's veto: the keys Ctrl+K, Ctrl+F, F3; four new methods for the window that only read; the palette's rows that have no button today (Open the chat that waits longest, Open the log); a mistyped command, such as `/serach x`, is sent to the model like any text; @ lists the user's own folder until the private copy is there.

## Answers to the test author (31 Dec 2026)

- **Q1** A command the list fills in counts as typed for PA9. The marks that Auto and Memory see stay as today (pasted).
- **Q2** Spaces and line breaks after a command are ignored. Other letter case, spaces before it or more words make it text. `/remember` stays exactly as it is: pasted words are refused with the reason, as today, and never sent or noted. A pasted `/dream now` no longer starts a dream; it is text.
- **Q3** Each character is made small on its own; one that becomes several stays as it is; nothing is composed or decomposed. `ranges` counts UTF-16 units in `line` as sent, before escaping.
- **Q4** Find in a chat uses the drawn text; a find may run through bold or code, not from one paragraph, line or cell to the next. The search over all chats uses the stored text, Markdown signs included. When the bar then finds nothing in the chosen message, the chat still opens at it. Marked text of several lines gives its first line, at most 200 characters.
- **Q5** FC7's limit is 1,000 tool results, each with its full count, the newest kept. The bar shows the number it has with a "+" whenever something wasn't counted, a failed `chat.find` included.
- **Q6** Every chat's title is a link that opens the chat at its end, without the bar. A chat found by its title has no lines. Words aren't split between title and messages.
- **Q7** `chat.stopSearch` makes the running `chat.search` answer at once with what it has and `stopped: true`; the page says "Stopped. 3 chats so far".
- **Q8** The page's box takes at most 200 characters; with more than 10 words a line says "Use at most 10 words".
- **Q9** The file list needs a chat. Picking a folder already makes one, so nothing more is built.
- **Q10** (Neon's fix) When no file matches, the list stays open with "No matching files. Esc closes this.", and "Loading files…" until the first answer is there. Esc, a space or deleting the @ closes it. Until then Enter and Tab do nothing, so a mistyped path never goes to the model. While an answer is out, the rows at hand are filtered by the new letters, and Enter chooses only a row that still fits.
- **Q11** A path with a backtick goes in as it is, also when it has a space.
- **Q12** A file is left out when the permission engine would refuse to read it: secret names the user hasn't allowed, and deny rules. Ask rules leave it in. A file with a second hard link is left out too, because the engine refuses those; only the files that fit the letters are looked at, not all of them.

## Points of the picture review (31 Dec, second look: good to build with these)

- **PP1** A list that is cut by its own height must show that more follows; the scrollbar does that. That a list ends after eight chats or files is not said: typing more letters narrows it.
- **PP2** On a narrow row only the folder's name is cut, never the time.
- **PP3** The find bar starts at the chat column's edge and its Close button ends there.
- **PP4** Search page: the line about tool results stands after the results, and also under "No chat has all of these words in one message."; Stop has the normal text colour.
- **PP5** "Not connected" lines up with the rows.
- **PP6** With the file list open in a small window, no card button is left half cut above it.

## Changes while building (31 Dec)
- **CB1** `chat.find`, `chat.search`, `chat.stopSearch` and `chat.files` come in one pull request and one protocol version (23).
- **CB2** SE4: each found line also says `byUser`, so the page can show "You:" or "svapna:".
- **CB3** SE1: the results are one Tab stop (#317), as every long list. Up and Down move.
- **CB4** SE6: a chat opened from a result has "Back to the search" above its find bar until another chat or page opens. The find bar has the focus, not the message box. Esc closes the bar and gives the focus to the message box, since the search page is gone.
- **CB5** AT3: a space that already stands after the caret is taken in, so one space stays. Ctrl+Z takes the whole choice back.
- **CB6** AT4: a name with a character the window would show as a code (`<U+00A0>`) is left out. The daemon does this when it lists the files, before the eight are picked, with one list of characters that a test compares with the window's. The no-break space is on that list and stays there, because a path with it looks like one with a plain space. R11 of the test cases is changed to say so.
- **CB7** PA4: from two characters on, when nothing else matches, "Search all chats" is the one row under "Nothing matches" and Enter chooses it. With one character there is only "Nothing matches". While not connected the row is grey and Enter does nothing (PA7).
- **CB8** PA9: a typed command is judged also while not connected, and says why it can't run.
- **CB9** A fresh agent compared the real screens with the pictures (31 Dec): the marked file has the same bar as the palette, a chat in the palette takes two lines when the text is large for the window, a very long file name keeps its folder, and the search box stays in place when a search starts.

## Since MCP tools came in (1 Jan 2027)
- **CB10** FC2, FC3, FC7: a use of an MCP tool counts as a tool's result, and what counts is what its opened line shows of it: what went wrong, the server's own words, the input (kept values hidden) and the whole answer, each on its own. svapna's sentences between them ("What was sent") neither count nor get marks; the window counts in the loaded texts, not in the drawn line. Looking up tools and reading on in a kept answer count as what the agent got, from the messages like every other result. The search over all chats leaves MCP uses out, as SE2 does with every tool's result.
- **CB10a** The pass over the messages counts no use itself, it only notes its `seq` and call. A second pass over the chat's log then counts each noted use once: by the record of how the call ended, which repeats the whole input with kept values hidden, so nothing of the note that it began is needed; where there is no such record, by that note's input, in which the daemon has hidden the kept values by the same rule before it was written. One pass meets the note first: a later end record's count takes its place and is never added to it. A call that a restart cut off has its result record and so its `seq` since the repair; one that still runs has none and isn't counted, as with every other tool. Both passes' results are put in chat order before the newest 1,000 are kept.
- **CB10b** FC7 holds for the second pass too: off the main threads, yielding, and ended by a newer question. It reads without a lock, so a running task never waits; the file is opened shared, and a torn last line is skipped.
- **CB11** FC4: a long answer of an MCP tool stays cut at 20,000 characters while the bar is open; only the one find goes into is shown whole, as every other tool's result is. It is cut again when find goes on to another result, unless the user had pressed "Show all" in it before; a touch there, such as scrolling, keeps the line open (FC4) but not the length. Closing the bar leaves it as it is (R5). The count is always over the whole answer.
- **CB12** Ctrl+O closes the lines of MCP tools too, and an opened one stays open when it scrolls out of view, both as with every other tool.
- **CB13** SE1: a search opened from the MCP servers page leads back to that page, also after a visit to a found chat and "Back to the search". A server form with something entered asks first, as it does before every other page; until the user leaves the form nothing is searched, and Stay keeps the form.
