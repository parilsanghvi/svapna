# Quick wins in the window (B1): test cases (written from the spec, before any code)

Test agent, 31 Dec 2026. Source: [b1-quick-wins.md](b1-quick-wins.md) v1, base prelive 76a69d8f. Also read: the development process. No product code was read. "(Qn)" points to a question at the end; a row marked **OPEN** is written for the recommended answer and changes with it.

## Where a case runs

- **[app]** vitest in jsdom, on the fake relay (FR).
- **[rust]** the app's relay tests.
- **[browser]** a state of the preview page, in a real browser.
- **[hand]** an agent in the real app, with a separate data folder.

## Fixtures

- **TODAY** = what the base commit renders or sends for the same input. It is recorded from 76a69d8f, never from the new code.
- **PLAIN(block)** = the block's elements equal TODAY's. **COLOURED(block)** = the block has at least one element with a colour token's class, and its text equals the source.
- **OUT** = the list of everything the window sent through FR. "OUT is empty" means no command at all since the step began.
- **T(x)** = a typed part, **P(x)** = a pasted part, **U(x)** = a part without a mark. **LONG** = a text long enough to be folded when pasted, **SHORT** = one that isn't.
- **LINE** = "Drop one folder to start a chat in it." **LAYER** = the dimmed layer with "Drop a folder to start a chat".
- **PLANT** = a check that the test can fail: the named mistake is put into the code by hand, the case must go red, and the mistake is taken out again. The result is noted in the pull request.
- Worst cases, since the spec names none (Q12): the smallest window (720x480), double-size text, a code line of 5,000 characters, a folder path of 250 characters.

---

## Colours for code in answers (HL)

**T-B1-01 Known languages are coloured** [app] (HL1, HL3)
- Setup: a finished answer with one closed block each of `javascript`, `typescript`, `python`, `rust`, `json`, `css`, `html`, `bash`, `sql`, `yaml` and `diff`, with prose between them.
- Expected: every block is COLOURED. In the `javascript` block a keyword, a string, a number and a comment have four different classes. The prose is as TODAY.

**T-B1-02 How a language is named** [app] (HL1)

| Row | Opening line | Expected |
| --- | --- | --- |
| a | `js`, `ts`, `py`, `rs`, `sh`, `yml` | COLOURED |
| b | `Python`, `JSON` | COLOURED **OPEN** (Q1) |
| c | `js title="a.js"`, `rust,ignore` | COLOURED **OPEN** (Q1) |
| d | `powershell`, `ps1`, `dockerfile` | PLAIN **OPEN** (Q2) |

**T-B1-03 No guessing** [app] (HL1)
- Setup: closed blocks that hold plain JavaScript, with no language, with `foo`, with `constructor` and `__proto__` as the language, with `text`; the same code as an indented block and as inline code.
- Expected: PLAIN for all. No error in the console.

**T-B1-04 A block that is still arriving** [app] (HL2)
- Setup: an answer streams in pieces: prose, "```js", three lines of code, the closing fence as "`" and then "``", a line break, more prose. The answer is still running at the end.
- Expected: PLAIN after every piece before the closing fence is whole, COLOURED once its line is, with the answer still running. The later prose doesn't change it.
- Row b: two closed blocks, then a third one open. The first two are COLOURED, the third is PLAIN.

**T-B1-05 Which fence closes a block** [app] (HL2)

While the answer runs, and again after it has ended:

| Row | Text | Running | Ended |
| --- | --- | --- | --- |
| a | four backticks and `markdown`, inside it a whole "```js" block, no four backticks yet | one block, PLAIN | one block, COLOURED |
| b | row a with its closing four backticks | one block, COLOURED, the inner fences are text | same |
| c | `~~~python`, then "```" | PLAIN | COLOURED, "```" is part of the code |
| d | `~~~python`, closed with `~~~` | COLOURED | same |
| e | "```js", then a line "``` more" | PLAIN | COLOURED, that line is code |
| f | a closed block in a list item, and one in a quote | COLOURED | same |
| g | a quote whose block has no closing fence, then prose outside the quote | PLAIN | COLOURED |

**T-B1-06 An answer that ends inside a block** [app] (HL2)
- Setup: "```js" and two lines, no closing fence. The answer ends by: a normal end; the user's Stop; an error; and a reopened chat that holds such an answer.
- Expected: COLOURED in all four. **OPEN** for Stop and the error (Q3).

**T-B1-07 The size limit** [app] (HL4)
- Setup: closed `json` blocks of 49,999, 50,000 and 50,001 characters, and a block of 50,001 beside a small one.
- Expected: COLOURED, COLOURED, PLAIN; the small one is COLOURED. What counts as a character: Q4. The full text is there in every row.

**T-B1-08 Hostile and broken code** [app] (HL3, HL1)
- Setup: closed blocks with: `html` holding `<img src=x onerror=alert(1)>`, `</code></pre><script>`, `&lt;b&gt;` and `&amp;`; `js` that is cut in the middle of a string; an empty block; only blank lines; a single line of 40,000 characters.
- Expected: the text of each block equals its source. The page has no `img` or `script` element from it, and nothing throws. The new code uses no `dangerouslySetInnerHTML` or `innerHTML`. The content policy in the app's config equals TODAY's.

**T-B1-09 Copy** [app] (HL6)
- Setup: a `python` block with tabs, trailing spaces, two blank lines at its end, `é`, an emoji, `&lt;` and a line of 5,000 characters; the same block without a language; the same block over the limit.
- Steps: use every way of copying that TODAY has, for the block and for the whole answer.
- Expected: the clipboard gets TODAY's text, byte for byte, in every row, before and after the colouring.

**T-B1-10 Copy by selecting** [browser] (HL6)
- Steps: select a coloured block of several lines with the mouse, from the middle of one line to the middle of another, and press Ctrl+C.
- Expected: the same text as from the same block shown plain, with its line breaks and indents.

**T-B1-11 Only answers** [app] (HL7)
- Setup: the text "```js" + code + "```", and code that would be coloured, in: a tool's output, a file diff, a permission card, a memory, and the user's own message.
- Expected: all as TODAY, with no colour class. A `diff` block inside an answer is an answer and is coloured (T-B1-01).

**T-B1-12 The colour tokens** [app] (HL5)
- Expected: `tokens.css` has at most six new colour tokens against the base, each with a light and a dark value. Each value has a contrast of at least 4.5:1 against that theme's `--panel`, calculated in the test. Each is listed in `ui-colours.json`. Every class the colouring gives out maps to one of them, so no text is left without a colour.

**T-B1-13 No jump when a block is coloured** [browser] (HL2)
- Setup: a chat longer than the window. A block of 40 lines, with comments, an empty line and a line of 5,000 characters, gets its closing fence while the answer runs.
- Rows: the view is at the bottom; the view is scrolled up to an older answer; the view is in the middle of the block and the block is scrolled sideways.
- Expected: each line's height, the block's height and width, and both scroll positions are the same right before and right after the colouring.

**T-B1-14 How it looks** [browser] (HL5)
- States: a coloured block and a plain one side by side, in light, dark and high contrast, at the normal size and in the worst cases, compared with TODAY.
- Expected: only colours differ from TODAY. In high contrast all text of the block has the system's text colour on the system's background. At 720x480 with double-size text the block scrolls inside itself, and its copy control stays reachable.

**T-B1-15 The long chat still opens in time** [browser] (HL8)
- Setup: UI-4's speed check with its 200-turn chat, and the same chat with a coloured block of 60 lines in each answer.
- Expected: the best of several timed runs is within UI-4's limit, for both. It runs where UI-4's check runs.

## Up arrow in an empty message box (UP)

**T-B1-16 Up brings back the last message** [app] (UP1, UP3, N1)
- Setup: a chat with user messages T("first") and T("second"), each with an answer. The box is empty and has the focus.
- Steps: press Up.
- Expected: the box holds "second", the caret is at its end, the key's normal effect is prevented, OUT is empty and the chat's list of messages is unchanged. Enter then sends it once, as a new message.

**T-B1-17 Which message is the last** [app] (UP3)

| Row | The chat's records end with | Box after Up |
| --- | --- | --- |
| a | a message whose run was stopped, failed, or waits on a permission card | that message |
| b | a message whose run is still going | that message |
| c | the user's message, then svapna's own notes to the model (a restart note, a "Try again" note) | the user's message, never a note |
| d | the user's message, then so much tool output that the message isn't on screen or loaded | that message |
| e | a chat closed and opened again; a window reloaded | that message |
| f | a command chosen from the list, sent after a normal message | **OPEN** (Q5) |

**T-B1-18 Queued messages don't count** [app] (UP3)
- Setup: a running task whose message was "A"; "B" and "C" are queued. The box is empty.
- Steps: press Up.
- Expected: the box holds "A". The queue still holds "B" and "C", and OUT is empty. The queue's own way back works as TODAY.
- Row b: "B" has left the queue and is in the records. Up gives "B".

**T-B1-19 When Up does nothing new** [app] (UP1, UP4)
- Setup: a chat with a message to bring back. One row each:
  - the box holds one space; a line break; one letter; only a folded pasted part.
  - the box is empty, and Up comes with Shift, Ctrl, Alt, the Windows key, or Ctrl+Alt.
  - the box is empty, and Up is a repeat of a held key.
  - the box is empty while an input method composes (`isComposing`, and the key code 229).
- Expected: the box is unchanged, the key's normal effect isn't prevented, OUT is empty.
- Row: Up held down from an empty box. The first press brings the message, the repeats change no text.

**T-B1-20 The list of commands** [app] (UP4, UP5)
- Rows: "/" typed and the list open; the list opened while the box is empty, if there is such a way.
- Expected: Up moves in the list as TODAY, and the box doesn't change. After Escape and an emptied box, Up brings the message.
- Row: the last message is T("/tmp is full"). Up brings it back; the list isn't open afterwards, so the next Up moves the caret. **OPEN** (Q6)

**T-B1-21 No message to bring back** [app] (UP4)
- Rows: a new chat before its first message, right after leaving a chat that has messages; a chat with only svapna's own notes; a chat whose only message is still queued.
- Expected: the box stays empty, no error, and never a message of another chat.

**T-B1-22 Typed text comes back exactly** [app] (UP2)
- Rows: several lines; leading and trailing spaces and a tab; an emoji and `é`; `<b>&amp;`; a typed text of LONG's length.
- Expected: the box holds the stored text, character for character. It counts as typed, and the long one isn't folded.

**T-B1-23 Typed and pasted parts keep their origin** [app] (UP2) **PLANT**

| Row | Stored message | Box after Up |
| --- | --- | --- |
| a | P(LONG) | one folded pasted part, as right after pasting |
| b | P(SHORT) | shown as a short paste is shown TODAY, pasted |
| c | T("Fix this: "), P(LONG), T(" and explain") | three parts in this order, the middle one folded |
| d | P(LONG), P(LONG2) | two folded parts, not one |
| e | T("a"), P(SHORT), T("b") | "a", SHORT, "b", the middle pasted |

- Steps: press Up, then Enter without a change.
- Expected: the message sent has the same parts, marks and order as the stored one, in every row. With "x" typed at the end first, only "x" is added, as typed.
- Opening the folded part shows its whole text.
- PLANT 1: every part comes back as typed. Rows a to e go red. PLANT 2: parts are joined into one with the first part's mark. Rows c and e go red.

**T-B1-24 A part without a mark counts as pasted** [app] (UP2) **PLANT**
- Rows: U(SHORT); U(LONG); T("a"), U("b"); a mark with a value svapna doesn't know; an old record with only a text and no parts.
- Steps: press Up, then Enter.
- Expected: every such part is sent as pasted, and T("a") as typed.
- PLANT: a missing mark is read as typed. All rows go red.

**T-B1-25 Undo and redo** [app] and [browser] (UP6, UP2)
- Setup: the last message is T("see "), P(LONG).
- Steps and expected:
  - Up, Ctrl+Z: the box is empty, with no folded part left. Up works again.
  - Up, Ctrl+Z, type "hello", Enter: one typed part, nothing pasted.
  - Up, Ctrl+Z, Ctrl+Y: if the message returns, P(LONG) is still pasted.
  - Up, type "x", Ctrl+Z until the box is empty: no step in between shows a text with the wrong mark.
- [browser] runs the first one with real keys, since jsdom has no undo.

**T-B1-26 Up again** [app] and [browser] (UP5)
- Setup: messages "first" and a "second" of three lines.
- Steps: Up, then Up three times more.
- Expected: the text stays "second" and "first" never appears. In the browser the caret moves up line by line. After the box is emptied by hand, Up brings "second" again.

**T-B1-27 A very long message in a small window** [browser] (UP1, UP2)
- Setup: 720x480 with double-size text; the last message is a typed text of 300 lines, and in a second row T, P(LONG), T.
- Expected: after Up the box grows no further than it does TODAY for the same text, the caret at the end is in view, and Send stays visible.

## Drop a folder on the window (DR)

**T-B1-28 Dropping is the same as picking** [app] (DR1, N1)
- Steps: for each row, run it once by picking the folder in the dialog and once by `folderDropped { path }`, each from a fresh window.

| Row | Folder and place |
| --- | --- |
| a | a folder svapna doesn't know yet: the card for a new project |
| b | a folder of a known project |
| c | the folder of the open chat, where picking it stays on that chat |
| d | a folder that picking refuses, and one the daemon refuses |
| e | with a draft in the message box; with a running task; with a permission card waiting |
| f | from Settings and from the Memory page |
| g | the same folder twice, the second before the first is answered |

- Expected: OUT, the screen after it and the focus are the same both ways. Nothing is sent as a message, no card is answered, and no rule or mode changes.

**T-B1-29 Something that isn't one folder** [app] (DR2)
- Steps: `folderDropped { path: null }`, then a second one while LINE is still shown.
- Expected: LINE is shown once, OUT is empty, the open chat and its draft are unchanged. It goes away as TODAY's other short notices do (same time, same way of closing, same announcement to screen readers). A good drop right after it works.

**T-B1-30 The layer comes and goes** [app] (DR3)
- Rows: `folderDrag { over: true }`, then: `over: false`; a drop of a folder; a drop with `path: null`; `over: true` a second time and one `over: false`.
- Expected: LAYER is there after `over: true`, and gone after each ending. It is `aria-hidden`, holds nothing that can get the focus, and the focus and the caret stay where they were. Typing goes on into the message box while it is shown.

**T-B1-31 Not connected, or a dialog is open** [app] (DR4)

| Row | State | Expected |
| --- | --- | --- |
| a | not connected: drag, then drop a folder, then drop a file | no LAYER, no LINE, OUT is empty |
| b | row a, then the connection returns | the earlier drop isn't made up for |
| c | each of svapna's dialogs open: drag, drop a folder, drop a file | no LAYER, no LINE, OUT is empty, the dialog and its input are unchanged |
| d | the dialog closes, then a new drop | works |
| e | LAYER is shown and the connection drops, or a dialog opens | LAYER goes, the drop does nothing **OPEN** (Q7) |
| f | the setup screens before New chat is offered | as row c **OPEN** (Q7) |

**T-B1-32 One real folder passes the check** [rust] (DR5) **PLANT**
- Rows, all in a lab folder: a plain folder; an empty one; names with spaces, `é`, an emoji, `&`, `'`, `%41` and `#`; a path longer than 260 characters; a folder whose name ends in `.txt`; a hidden folder; a junction to a folder; the root of a drive.
- Expected: exactly one `folderDropped`, with the path as Windows gave it. The two events have exactly the fields `over` and `path`.
- PLANT: the check always answers "no folder". All rows go red.

**T-B1-33 Everything else gives no path** [rust] (DR5, DR2, N2) **PLANT**

| Row | Dropped |
| --- | --- |
| a | a file; a file without an ending; a zip file |
| b | a shortcut (`.lnk`) to a folder |
| c | two folders; a folder and a file, in both orders; the same folder twice; 1,000 files |
| d | no path at all |
| e | a folder deleted before the check; a junction whose target is gone |
| f | a path that isn't valid Unicode |
| g | a relative path, an empty path |
| h | `\\server\share\folder` and `\\.\C:\folder` **OPEN** (Q8) |

- Expected: exactly one `folderDropped { path: null }`. The path is in no event and no log line.
- PLANT 1: the check for a folder is left out. Rows a, b and e go red. PLANT 2: the first of several paths is taken. Row c goes red.

**T-B1-34 The drag's events** [rust] (DR5, DR3)
- Rows: enter, many moves, leave; enter, drop; enter, leave, enter, drop.
- Expected: `over: true` after entering, and `over: false` or the drop as the last word, so the layer can't stay. No event during the drag holds a path. They go through the existing event channel.
- Row: a path on a server that doesn't answer. The window goes on taking input during the check. **OPEN** (Q8)

**T-B1-35 No new rights, no other way in** [app] (DR5, N2)
- Expected: the window's permission list and `COMMANDS` equal the base's. Only `folderDropped` starts the way to `newChatIn`: a browser `drop` event on the window that carries a file, a `file:///C:/x` link or the text `C:\x` leaves OUT empty and shows no path.

**T-B1-36 Odd names are shown as text** [app] (N2)
- Setup: `folderDropped` with folders named `&lt;img src=x onerror=alert(1)&gt;`, `**bold** [a](http://x)`, one with a right-to-left mark (U+202E), and a path of 250 characters.
- Expected: wherever the path or name appears (the new project's card, the chat's header, the sidebar, a refusal), it is the literal name, shown as TODAY for the same folder picked in the dialog. No element or link comes from it.

**T-B1-37 Layer and line on screen** [browser] (DR3, DR2)
- States: LAYER over a chat, over Settings and over the start screen; LINE in a chat. In light, dark and high contrast, at the normal size and at 720x480 with double-size text.
- Expected: LAYER covers the whole window and its text is whole, readable and on top. LINE is whole and doesn't cover the message box or Send. Without them, the screens equal TODAY's.

**T-B1-38 Text dragged in the message box** [browser] and [hand] (DR6)
- Steps: type "one two three", select "two" and drag it to the end; drag it with Ctrl held; drag a selected text out of an answer into the box.
- Expected: the same result as TODAY, no LAYER, no LINE, no new chat. The [hand] run decides, since listening for drops on the Rust side can switch off the page's own dragging on Windows, and a browser doesn't show that. TODAY is seen in the real app of the base commit.
- Row: a text dragged in from another program. **OPEN** (Q9)

**T-B1-39 Real drops** [hand] (DR1 to DR5)
- Setup: a separate data folder, connected, a chat open. Everything is dragged from Explorer.
- Steps and expected:
  - a new folder: LAYER while over the window, then the card for a new project.
  - a file; two folders; a shortcut to a folder: LAYER, then LINE.
  - "This PC" or the Recycle Bin: nothing starts; LINE as far as Q9 allows.
  - drag in and out again; drag in and press Escape: LAYER goes, nothing else.
  - a folder dropped while a dialog of svapna is open, and while Windows' folder picker is open: nothing.

## The installer's look (IN)

**T-B1-40 The pictures and the config** [rust] (IN1, IN2, IN3)
- Expected:
  - the config names svapna's icon and the two pictures, and all the files exist in `app/src-tauri/icons/`.
  - both pictures are uncompressed BMP files in the sizes Tauri's docs name. I remember 164x314 for the side and 150x57 for the header; the sizes are looked up in the docs before the test is written.
  - their colours are the brand's night navy, amber and text colour, and mixes of these at the edges of shapes.
  - `brand/BRAND.md` names the script. Run again, it makes the same pictures.
  - against the base, the bundle's config differs only in the entries for the icon and the pictures. The installer's template and hooks, if there are any, are unchanged.

**T-B1-41 The installer's pages** [hand] (IN1, IN2)
- Setup: as Q10 settles. Paril's own svapna is never touched.
- Steps: look at the setup file in Explorer, in small and large icons; go through every page; open the uninstaller, and see svapna in Windows' list of apps. Once at 100% and once at 150% display scale.
- Expected: svapna's icon on the file, on every window, in the taskbar and on the uninstaller. The side picture is on the first and the last page, the header picture on those between. Both are whole, not stretched, and hide no text. The name reads `(>) svapna`. The uninstaller's pictures: Q11.

**T-B1-42 Installing works as before** [hand] (IN3)
- Setup: as T-B1-41, with the base's setup file beside the new one.
- Rows: a normal install; an install over an older version; an install while svapna runs; the silent way; uninstalling.
- Expected: the texts, the questions, the refusals, the shortcuts, the installed files and the exit codes are the same with both setup files. The silent way shows no window.

## Must nots (N)

**T-B1-43 Nothing is sent, answered or changed** [app] (N1)
- Setup: a chat with a permission card waiting, a queued message and a mode that isn't the default.
- Steps: Up, Ctrl+Z, Up; a drag that leaves; a file drop; a streamed block that gets coloured.
- Expected: OUT is empty over all of it. The card still waits, and the queue, the mode and the rules are as before. (What a folder drop may send is T-B1-28.)

**T-B1-44 One new dependency** [app] (N3, HL3)
- Expected: against the base, the app's `package.json` gains only `lowlight`, at 3.3.0. Every package new in the lock file is needed by `lowlight`. No Rust crate is added. The licence check passes.

---

## Which case covers which rule

| Rule | Cases | Rule | Cases |
| --- | --- | --- | --- |
| HL1 | 01, 02, 03, 08 | DR1 | 28, 39 |
| HL2 | 04, 05, 06, 13 | DR2 | 29, 33, 37, 39 |
| HL3 | 01, 08, 44 | DR3 | 30, 34, 37, 39 |
| HL4 | 07 | DR4 | 31, 39 |
| HL5 | 12, 14 | DR5 | 32 to 35, 39 |
| HL6 | 09, 10 | DR6 | 38 |
| HL7 | 11 | IN1 | 40, 41 |
| HL8 | 15 | IN2 | 40, 41 |
| UP1 | 16, 19, 27 | IN3 | 40, 42 |
| UP2 | 22 to 25, 27 | N1 | 16, 28, 43 |
| UP3 | 16 to 18 | N2 | 33, 35, 36 |
| UP4 | 19 to 21 | N3 | 44 |
| UP5 | 20, 26 | UP6 | 25 |

## Questions

**Q1 (T-B1-02 b, c). How exactly must the language be named?** (a) The first word after the fence, any letter case, cut at a comma or a space, with the library's short names. (b) Only the exact name. *Recommended: (a).* Models write `Python` and `rust,ignore`, and neither is a guess.

**Q2 (T-B1-02 d). PowerShell.** As far as I remember, the `common` set has neither PowerShell nor Dockerfile (to be checked in the package). svapna runs on Windows, so PowerShell will be frequent in its answers. (a) Leave it plain, as HL3 says. (b) Also register `powershell`, which comes with highlight.js, so there is no new dependency. *Recommended: (b), with `dockerfile` too if it costs little.* The rows follow HL3 until this is answered, and turn to COLOURED with (b).

**Q3 (T-B1-06). Is a stopped or failed answer "ended"?** (a) Yes: no more text can come. (b) No: it stays plain. *Recommended: (a).* Otherwise the same answer could look different after the chat is reopened.

**Q4 (T-B1-07). What are the 50,000 characters?** (a) The code between the fences as JavaScript counts its length, without the last line break; exactly 50,000 is still coloured. (b) The bytes, or the text with its fences. *Recommended: (a).*

**Q5 (T-B1-17 f). Is a command from the list a message?** (a) Only if it is stored in the records as a user message; it then comes back as the text the user saw. (b) Never. *Recommended: (a),* which is UP3 read literally. What a command expands to must not come back as typed text. The same question for a message that holds something other than text (a picture, a file), if the box can hold that: it should come back whole, or Up should do nothing, but it must not lose a part silently.

**Q6 (T-B1-20). A message that starts with "/".** Bringing it back could open the list of commands, and the next Up would then move in the list, against UP5. (a) The list stays closed until the user types. (b) It opens as if typed. *Recommended: (a).*

**Q7 (T-B1-31 e, f). What does DR4 cover?** (a) The state is read at every moment: a layer already shown goes when the connection drops or a dialog opens. "Dialog" is everything that blocks the window behind it, Windows' own folder picker included, but not the list of commands or a permission card in the chat. Where New chat isn't offered, a drop does nothing. (b) Only the state when the drag begins counts. *Recommended: (a).*

**Q8 (T-B1-33 h, T-B1-34). Network folders.** DR1 says a drop does what picking does; DR2 refuses what is "no folder on a drive", and `\\server\share\folder` isn't on a drive. (a) As picking it: the Rust side passes it on if it is a folder, and the checks behind `newChatIn` decide. (b) Refused with LINE, also when picking takes it. *Recommended: (a) for `\\server\share`, and a refusal for `\\.\` paths,* which Explorer never gives. A mapped drive (`Z:`) is a drive either way. With (a), row h's network path moves to T-B1-32. In both, the check must not freeze the window when the server doesn't answer.

**Q9 (T-B1-38, T-B1-39). A drag that carries no file path.** DR3 says "something is dragged", DR2 shows LINE for "something that is no folder on a drive", and DR6 wants dragged text left alone. A text from Notepad and the "This PC" icon may both arrive without a path. (a) Without a path there is no layer and no line, and the page handles the drag as today. (b) Layer and line for everything but text dragged inside the box. *Recommended: (a).* "This PC" then does nothing, silently. T-B1-33 d still holds if such a drop reaches the check. The coder should try DR6 in the real app early: if the Rust side's listening switches off the page's own dragging, DR5 and DR6 can't both hold as written.

**Q10 (T-B1-41, T-B1-42). Where is the installer run?** The last page and the uninstaller need a real install, and Paril's PC has his own svapna. Windows 11 Home has no Sandbox. (a) A test build with another product name and identifier, installed and removed again on his PC. (b) The real setup file on a GitHub Windows machine, with screenshots. (c) On his PC, cancelled before "Install", so the last page and the uninstaller are never seen. *Recommended: (b),* because it tests the real file and can't touch his install.

**Q11 (T-B1-41). The uninstaller's pages.** IN1 gives it the icon, IN2 doesn't say whether it gets the pictures. (a) Only the icon. (b) The pictures too. *Recommended: (a), or (b) if Tauri does it without a template of our own.*

**Q12 (T-B1-14, 27, 37). Worst cases.** The development process wants every UI spec to name its worst cases and the controls that stay visible in them; this one names none. (a) Take the list under Fixtures, with Send, the block's copy control and the texts of LAYER and LINE as what must stay visible. (b) Another list. *Recommended: (a), added to the spec.*
