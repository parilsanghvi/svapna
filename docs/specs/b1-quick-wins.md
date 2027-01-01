# Spec B1: quick wins in the window (46, 267, 99, 67)

Read by: Neon 31 Dec 2026 v2 (10 findings, worked in), Fable 31 Dec v3 (approved with changes, worked in), Neon 31 Dec v4 (approved). Base: prelive 76a69d8f. Batch 1 of the v3 plan. One pull request. No change to the daemon, its protocol or its records.

## Colours for code in answers (46)

- **HL1** A finished fenced code block in an answer whose language svapna knows is coloured. A block without a language, or with an unknown one, looks as today. svapna never guesses a language. The name is the first word after the fence, in any letter case, cut at a comma, with the library's short names (`ts`, `rust,ignore`).
- **HL2** A block is finished when its closing fence has arrived, or when the answer has ended, stopped and failed answers included. Until then it is shown plain. The markdown tree doesn't say whether the fence was closed, so svapna looks at the answer's own text. Colouring a block changes no line's height and no scroll position.
- **HL3** The library is `lowlight` 3.3.0 (MIT) with highlight.js's `common` set of languages, plus PowerShell and Dockerfile from highlight.js 11.11 (BSD-3-Clause), which `lowlight` brings anyway. It runs as a step of our own on react-markdown's tree, so it makes React elements and never an HTML string; the content policy stays as it is.
- **HL4** Blocks over 50,000 characters, as JavaScript counts them and without the last line break, stay plain, and so do a block with a line over 2,000 characters and the blocks after the first 200 blocks or 200,000 characters of code in one answer. A finished block is coloured once, not again with each piece of the answer that arrives.
- **HL5** Colours are new tokens in `tokens.css`, light and dark, at most six: keyword, string, number, comment, name, and one for the rest. Each has 4.5:1 against `--panel` and is listed in `ui-colours.json`. Meaning never depends on colour alone, since the text is unchanged. In Windows high contrast the colours give way to the system's.
- **HL6** Copy gives the same text as before, byte for byte.
- **HL7** Only answers are coloured. Tool output, diffs, permission cards and memories stay as they are.
- **HL8** The 200-turn chat of UI-4's speed check still opens within its limit.

## Up arrow in an empty message box (267)

- **UP1** Up, without Shift, Ctrl, Alt or the Windows key, in an empty message box puts the last message the user sent in this chat into the box, caret at the end. Nothing is sent.
- **UP2** The text comes back as it was sent. A long pasted part comes back as a pasted part, folded as when it was pasted. The stored message says which parts were typed and which were pasted (the window already gets this with every user message), and each part keeps that, also while the user edits around it: pasted text never comes back as typed, because typed text counts as the user's own words elsewhere. A part without that mark counts as pasted.
- **UP3** "Last message" is the newest user message in the chat's records, whether or not its run finished. A command from the list counts only if it is stored as a user message.
- **UP4** Nothing happens when the box holds anything (a space or a folded pasted part too), while messages are queued (each has its own Edit button), when the chat has no user message, while text is composed with an input method, while the list of commands is open, or when the key repeats.
- **UP5** The list of commands stays closed when a message that starts with "/" comes back. Pressing Up again moves the caret as usual, since the box is no longer empty. There is no walk through older messages.
- **UP6** Ctrl+Z right after it empties the box again, folded parts included. svapna keeps that step itself, since the browser's own undo doesn't know it.

## Drop a folder on the window (99)

- **DR1** Dropping one folder anywhere on the window does what picking that folder in the dialog does (`newChatIn`): the same checks, the same card for a new project, and a stay on the open chat where picking it would stay. A drop by accident costs what New chat costs: a private copy is made, and it goes with the unused chat when the user leaves it.
- **DR2** One file, a shortcut, several things, or a path that is no folder starts nothing. A folder on a network share counts as in the dialog; a device path (`\\.\`, `\\?\`, with either slash) is refused without touching it. A folder that doesn't answer within 3 seconds starts nothing: "That folder didn't answer. Check that you can open it, then drop it again." A line says: "Drop one folder to start a chat in it." It goes away as other short notices do.
- **DR3** While something with a path is dragged over the window, a dimmed layer says "Drop a folder to start a chat". It goes when the drag leaves, is cancelled or drops. It is hidden from the keyboard and screen readers, since New chat does the same.
- **DR3a** A drag without a path (text from another program, "This PC") shows no layer and no line, and the page treats it as today.
- **DR4** Whenever New chat is unavailable (today: not connected), or while a dialog is open, a drop does nothing and the layer isn't seen. This is asked again when the drop's check has ended, since a dialog can open meanwhile.
- **DR5** The way: the Rust side listens to the window's own drag events, sends `folderDrag { over }` as it is, and reads no path while something is only held over the window. On a drop it checks, away from the window's own thread and for 3 seconds at most, that there is exactly one path and that it is a folder, and sends `folderDropped { path, slow }`, `path` null when DR2 applies, through the existing event channel. Only the latest drop counts: an earlier check that ends later sends nothing. Links are followed as in the dialog, and `chat.create` checks the folder as it does today. The window's permission list and `COMMANDS` don't change.
- **DR6** Dragging selected text inside the message box works as before. svapna's window has had Tauri's drag handler since the start and only begins to listen to it.

## The installer's look (67)

- **IN1** The setup file, its windows and the uninstaller show svapna's icon.
- **IN2** The first and last page show a side picture, the pages between a small header picture, made from `brand/` by its rules: flat colours, night navy and amber, `(>) svapna` as the name. The pictures are saved in `app/src-tauri/icons/` as uncompressed 24-bit BMP with the plain 40-byte header, 150x57 and 164x314 as Tauri's docs name, with the script that made them named in `brand/BRAND.md`.
- **IN3** The uninstaller gets the header picture too, as Tauri does by itself. The texts, the checks before installing, the silent way of installing and the shortcuts don't change.

## Must nots

- **N1** Nothing here sends a message, answers a card or changes a rule or a mode.
- **N2** A dropped path is never shown or used before the Rust side has checked it, and is shown escaped wherever it appears.
- **N3** No other new dependency than `lowlight` and `highlight.js`.
- **N4** Worst cases: 720x480 at double text size, a 50,000-character block with one endless line, a message of many pasted parts, a folder path of 260 characters. Send, the block's copy button, the layer's text and DR2's line stay visible and readable.

## Checks

- App tests for HL1 to HL7, UP1 to UP6, DR1 to DR4; Rust tests in the app's relay tests for DR5; browser states for a coloured block (light, dark, high contrast), the drag layer and the DR2 line, compared before and after.
- By hand in the real app, by an agent with a separate data folder: one real folder drop, one file drop, text dragged from another program and inside the message box (compared with the app as it is today), and the installer's pages up to the last one before "Install", then Cancel, so the user's own svapna isn't touched. The last page's picture and the uninstaller's icon are checked in the script the build makes. A real install, update, silent install and removal run on GitHub's machine: the full run does them by itself when the installer's files changed.
- The gate before a user gets it: the full run's log shows that the install tests ran and passed, not only that the run is green.
- The licence texts of `lowlight` and highlight.js go into the app, as Lucide's does.
- In the browser: HL2's still lines when a fence closes, N4's worst cases, and UI-4's speed check for HL8.
