# V2.6 MCP5: the screens for MCP servers

31 Dec 2026, third draft, after Neon's review and Fable's. The pictures approved on 31 Dec are the spec of the look; their words and the ways through stand in `words.md` and `job-walk.md` beside them, outside the repo. The owner approved them on 31 Dec with "keep it close to standard MCP servers". This file holds what they need from the daemon, and what differs from the cases of 28 Dec (`mcp5-screens-tests.md`). Lines marked **(new)** are engineering defaults open to the owner's veto.

## 1. What the window gets

- **D1 A server's tools.** `toolServers.tools { projectId, serverId }` gives the saved list, `{ tools?: [{ name, description?, isCut? }] }`, without `tools` when nothing was read. A description is cut at the length the card uses. It starts nothing and asks no server. How many were left out and when it was read stand in `connection` already. **(new)**
- **D2 Why a card asks.** `OutsideAsk::Call` gains `why: []` with what holds, in this order: `readOnly`, `auto`, `rulesUnreadable`, `rulesHeld`, `alwaysAsk`. Paths have their own field. It also gains `isAllowed: bool`, true when a rule covers the tool as it is. The sentence "if you allow this call, svapna goes by that rule again" shows only with `isAllowed` and `mayHaveRun` and an empty `why`. `alwaysAllow` stays empty on an outside card.
- **D2a What changed.** `OutsideChange` gains `now?`, the tool's inputs as they are now. `before` and `now` are there only when the tool itself changed. The window compares the two descriptions; when nothing it shows differs, the card says that a part it doesn't show changed.
- **D3 A program's changed files.** `OutsideAsk::Start.files` are `ScriptView`s, as on the card of a command that runs scripts: path, whole text of a new file, the difference of a changed one, cut as there. A file that svapna's rule for secret files matches shows its path only, and kept values are blanked out of the others (MCP3 S3).
- **D4 Lines in the chat.** `ToolResult` gains `outside?`:
  - `how`: `done`, `failed`, `denied`, `blocked`, `notSent`, `notStarted`, `stopped`, `brokeOff`, `cutByRestart`, `lookup`, `search` or `read`;
  - `server?`, `tool?`, `query?` (blanked out);
  - `sent: bool`, `byRule: bool` (it ran without a card);
  - `leftOut?: { pictures, sounds, files }`, `cut?`: `shortened` (the agent got the first 4,000 characters, the rest is kept) or `lost` (over 1 MB, the rest is gone), `isEmpty`.

  | the call's ending | `how` | `sent` |
  | --- | --- | --- |
  | the tool answered | `done` | yes |
  | the tool or the server says that it failed | `failed` | yes |
  | no answer came, and the call may have run | `brokeOff`, or `stopped` after the user's Stop | yes |
  | a crash or a restart in the middle | `cutByRestart`, or `stopped` after a Stop | yes |
  | the user said no | `denied` | no |
  | a rule of the user blocks it; only with the rule's id | `blocked` | no |
  | the server or the tool changed while a card waited | `notSent` | no |
  | the program or the connection didn't start | `notStarted` | no |
  | a secret file, a placeholder, no such server or tool, a bad input, unreadable rules or keys, no one to answer | `failed` | no |

  One function builds `outside` from what the log keeps of a call, so the event and the record can't disagree. The repair after a crash fills it too, from the note that the call began, which holds the server's name, the tool and the blanked input. The window never draws the raw arguments of the two tools; only this field and D5.

  It holds no text of the server but the tool's name. The words come from the window. A line without `outside` (an older chat, a call that names no server) falls back to the tool's own name and "failed" or "done".
- **D4a While a call goes on.** `ChatEvent::ToolProgress { callId, stage, server, tool? }` with `startingFirst`, `starting` or `calling`, stored like every event. The first two are sent only when a program has to start; `calling` goes with every call that is sent and names the tool, since the window has no other name to show for a call without a card. Before that the line says "Waiting for your answer" while the call's card waits, else the app's own "Using a tool". After a yes that is so again until the call goes out. When the user said no to a start, the line says "You didn't let {server} start"; `notStarted` is told as a failure, since nobody refused it. **(new)**
- **D5 What a call sent and got.** `chat.toolResult` gains `outside?: { input?, fault?, serverText?, kept? }`: the logged input, blanked out (from the note that the call began, when a crash left no other); svapna's own sentence; the server's words of an error or of an input's description that the call doesn't fit; and, only when asked for with `withKept`, the kept result, up to 1 MB. A name the agent wrote stands in quotes in svapna's sentence and gets B2's codes. svapna's sentence and the server's words never share a field, so neither can pass for the other. What svapna's check says of an input that doesn't fit quotes the description, so it stands in the server's field, but the window doesn't say that the server wrote it. A whole number beyond 2^53 goes to the window as its digits, here and on the card, since a window would show another number; the server gets the number.
- **D6 The Discard question.** No new method: the window counts the lines with `sent` in the open task. The chat's events are all there before Discard can be pressed. `sent_calls` of MCP3 R4 goes, so that there is one count.
- **D7 The rules list.** `OutsideRuleView.rests` becomes `changed` or `noRecord`; when both hold, `noRecord`. `serverState?` is `off` or `gone`; a server that belongs to another project counts as gone here, and then its name isn't given. `isUnknown: bool`: the rule names a tool that isn't in the last list read, and a list was read; the daemon's handler works it out, so the rules know nothing of lists.
- **D8** `toolServers.tools` and `toolServers.refresh` go on both allow-lists. The protocol's version goes up by one. The build switch of MCP3 goes last, with 5d: from then on a task gets the two tools when its project has a usable server.
- **D9 The project of a server** (`projectFolder?` in `ToolServerView`, also in a held change's before and after): "Without the tick, only {project} has it" can name another project than the open one.

## 2. How the screens behave where the pictures can't show it

- **B1** Everything typed or pasted in the form lives only in the open form: the URL, the key, headers, arguments, variables, the pasted JSON and the servers of it that weren't picked, which go at once when one is picked. None of it is in a store that survives a page, in a log or in an error report; what `JSON.parse` says is never logged, since it quotes the text. All fields are without autofill and spell check. Leaving the page or closing the window drops everything.
- **B2** Outside text is drawn as text everywhere: no Markdown, no links, no pictures. Characters that can't be seen, that turn the reading direction or that pass for Latin letters in a Latin word are shown as codes, on the card, in the chat's lines, in the rules list and in a server's tools. Names of inputs are in the code font, never in the font of svapna's headings.
- **B2a** An input on the card is cut openly at about 600 characters or 10 lines, whichever comes first.
- **B3** The answer keys do nothing while the message box, the full text of an input or a question has the focus, for 300 ms after the card appears, and while the window isn't connected.
- **B4** The card's fixed part is its head and its buttons, with a "More below" link while the card goes on under them. In a low window the head scrolls too, and the notice about a held list shrinks to the status bar while a card waits, so that 180 px stay for the content. On a card that warns (a change, no record, a path of svapna or a secret file, may have run, a start) "Allow once" isn't the filled button.
- **B5** A change of the server list while a form is open keeps what was entered; Save then says what happened (MCP1 R4, `outOfDate`). "See the change" opens over the form with only the change on it, no list and no Add; Back returns to the form. Going to a chat from there asks as leaving the form does. When the server is gone and nothing can be saved, leaving doesn't ask. While the servers of a pasted block wait to be picked, the form below isn't shown. **(new)**
- **B6** A server that is turned off, changed or deleted while a card waits: the answer is taken, nothing is sent, no rule is saved, and the line says "Not sent" with svapna's sentence from D5. The card isn't told earlier. An "Allow and remember" whose rule couldn't be saved folds to "Allowed once (the rule couldn't be saved)". **(new)**
- **B7** For a key that must be entered again the page has its own sentence ("Press Edit").
- **B8** An untouched form can't be saved. A ticked value left empty is refused as `empty` (MCP1 C4, changed 31 Dec). The form checks names and lengths itself and marks the row; the daemon's refusal is the second net.
- **B9** A saved key isn't shown with "Bearer": the page only says in which header it is sent, since a value such as `Basic ...` is sent as entered. With the whole path hidden, the words speak of "everything after the host", not of the part from "?" on.
- **B10** The page reads a server's tools and the rules again on `toolServers.listRead` and `toolServers.changed`, the list on the second as well, and everything after a reconnect. An answer that another window gave first is no error. An open question about removing a rule stays with its rule when the list is read again.
- **B10a** The lines of the two tools and their cards never go into a group such as "Read 3 files". **(new)**
- **B11** The read-only sentence on services shows when the project has at least one service that is on.

## 3. Parts, in this order

5a the wire (D1 to D9) without the switch; 5b the MCP servers page and the form; 5c the card; 5d the lines, Discard, rules list, notices, and the switch; then the real screens beside the pictures (step 2 of "New screens") and the end-of-task look, once for all of it.

## 4. Cases that differ

- T-MCP5-04, 05: the "secret" tick of a variable and of a further header is on at first, pasted ones included.
- T-MCP5-08: blocks stay when a server is deleted, and the sentence on chats that use it is general.
- T-MCP5-15: for a changed server the card says that its settings changed, not what they were.
- T-MCP5-17: the start card's button is "Allow in this chat".
- T-MCP5-18: the card isn't told that it is out of date (B6).
- T-MCP5-21: Remove asks first, for every rule, as today; "deny" and "ask" rules can be removed there too, as for commands.
- All: MCP server, URL, Environment variables, Headers instead of the words used there.
