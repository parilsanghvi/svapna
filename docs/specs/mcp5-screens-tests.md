# V2.6 package 5, the screens: test cases

Test agent, 31 Dec 2026, written from [mcp5-screens.md](mcp5-screens.md) before the code was read. The cases of the screens themselves, T-MCP5-01 to 24, were written on 28 Dec from the plan and stay outside the repo until parts 5b to 5d; part 4 of the spec lists where they differ. This file starts with number 25.

**What must hold for the user.**

1. The line in the chat says what really happened: whether something was sent, whether it may have run, and who decided.
2. svapna's words are svapna's and the server's words are the server's. Neither can pass for the other.
3. My keys never reach the window.
4. After a crash, a restart or an update, the chat says the same as before, or that svapna doesn't know.

The tags, rules, helpers and placeholders are those of [mcp3-finding-and-calling-tests.md](mcp3-finding-and-calling-tests.md) and [mcp4-remembering-tests.md](mcp4-remembering-tests.md). **LINE** is the field `outside` of a call's `toolResult`, in the event the window gets and in the log. **DETAIL** is the field `outside` of `chat.toolResult`. D1 to D9 and B6 are the spec's.

---

## Part 5a: what the daemon tells the window

### The line of a call

**T-MCP5-25 Every ending has its own line**
- Promise 1. D4.
- Rows, each as a task with one CALL:

  | Row | `how` | `sent` |
  |---|---|---|
  | the tool answers, after ONCE | `done` | yes |
  | the tool says that it failed; the server answers with an error | `failed` | yes |
  | the connection ends in the middle | `brokeOff` | yes |
  | Stop in the middle; the server is turned off in the middle | `stopped`; `brokeOff` | yes |
  | DENY | `denied` | no |
  | Stop while the card waits: the table of D4 has no row for it | anything but `done` | no |
  | a rule blocks the tool; the whole server | `blocked` | no |
  | while the card waits the server's address, or the tool's description, changes | `notSent` | no |
  | the program ends at once; nothing listens at the service's address, before the card or by the time of the yes | `notStarted` | no |
  | a secret file in the input; a placeholder in the server's address; no such server; no such tool; an input that doesn't fit; a CALL without a `server` | `failed` | no |
  | an unreadable list of servers, or keys that can't be read; a read-only chat's program | `failed` | no |

- Expect: LINE has the two values of the table, and the server's name and the tool's name where the call names a server of the project. FS's count of calls agrees with `sent` in every row. The event and the log hold the same LINE to the byte, also after a restart and in a second window.
- Plant: a call that broke off is `failed`; or a blocked one is `denied`.
- Runs: [F].

**T-MCP5-26 Who decided**
- Promise 1. D4 (`byRule`, `blocked`).
- Rows: ONCE; REMEMBER; the next call of the remembered tool; the same one when it fails, and when it breaks off; a remembered tool that asks all the same (Auto, a path into svapna's folder) and is allowed; a blocked one; one that svapna refuses for a secret file although an "always ask" rule covers it.
- Expect: `byRule` is true for the third, fourth and fifth row only. `blocked` stands only on a call that a rule of the user stopped, whose record names the rule's id; svapna's own refusals never say it.
- Plant: REMEMBER's own call counts as one by the rule.
- Runs: [F].

**T-MCP5-27 What is missing from a result**
- Promise 1. D4.
- Rows: 4,000 characters and 4,001; over 1 MB; a picture; two pictures, a sound and a file beside a text; nothing at all; only an empty text; only a picture; an error of 5,000 characters.
- Expect: `cut` is absent, `shortened`, `lost`; `leftOut` counts each kind and is absent when nothing is missing; `isEmpty` only for a result with neither text nor a part that was left out. The error isn't `shortened`, since nothing of it is kept to read further (MCP3 S7).
- Plant: a result over 1 MB says `shortened`, as if the rest could still be read.
- Runs: [F].

**T-MCP5-28 Lookups, searches and reads**
- D4.
- Rows: FIND with a query; with an empty one; with no hit; while a server can't be read; FIND in a kept result with a query, and with a position; an unknown result's id; a query and a position together.
- Expect: `lookup`, `search` and `read`, never sent and never by rule. The query stands in `query`. A wrong question keeps its kind, its result is an error, and DETAIL has svapna's sentence in `fault`. None raises the number of T-MCP5-29.
- Runs: [F].

**T-MCP5-29 The number for Discard comes from the lines**
- Promise 1. D6.
- Do: the task of T-MCP3-32: calls that worked, failed, broke off, were denied, blocked and refused, and lookups.
- Expect: the lines with `sent` are as many as the calls FS got. There is no second count in any answer of the daemon.
- Runs: [F].

### A crash in the middle

**T-MCP5-30 The repair fills the line**
- Promise 1 and 4. D4, MCP3 R1, R2.
- Rows, as a log that ends there, then a start: after the note that the call began; the same after a Stop was asked for; before the note (the card waited, or was answered); in the middle of a FIND.
- Expect: the first is `cutByRestart`, sent; the second `stopped`, sent; both with the server's name and the tool's from the note, and DETAIL has the blanked input from the note. The third isn't sent. The fourth is no call at all. A second start changes nothing. A call by a remembered rule isn't shown as one the user was asked about: `byRule` is as it would have been, or absent if the log can't tell.
- Plant: a call with a note and no result is "not run".
- Runs: [F], and [S] for the repair alone.

**T-MCP5-31 Old chats**
- Promise 4. D4, last point; D5.
- Setup: a chat whose results have no LINE. The form `outside: true` exists only in chats of development builds, since the build switch was off in every release, so it has no row.
- Expect: the chat opens, replays every record in order and goes on, and the agent hears of the old results what it heard before. `chat.toolResult` gives the text as before and nothing more.
- Plant: a result without LINE is left out of the replay.
- Runs: [F].

### What a call sent and got

**T-MCP5-32 svapna's words and the server's stand apart**
- Promise 2. D5.
- Rows: the tool's own error; the server's error; an input that doesn't fit, where the tool's description of its inputs holds MARK-1 in a name, in an allowed value and in a pattern; a program's error output at a failed start; a redirect to another address; a broken connection; DENY; a tool's name and a server's name that the agent made up, with a sentence of svapna in it, quotes, a line end and U+202E.
- Expect: `fault` is a sentence of svapna and holds no MARK. `serverText` holds the server's words and no sentence of svapna. The agent's made-up name stands in quotes, with codes in place of the characters that can't be seen, and can't end its quotes. LINE holds neither, but the tool's name.
- Plant: the library's sentence about the input goes into `fault` whole.
- Runs: [F].

**T-MCP5-33 The kept result comes only when asked for**
- D5, S5.
- Rows: without `withKept`; with it, for a result of 10 characters, of 5,000, of over 1 MB; for an error; for a FIND; for a denied call.
- Expect: without it there is no `kept` and the answer stays small. An error, a FIND and a denied call have none either way. With it: the whole blanked text, at most 1 MB, without the marks around it (MCP3 O1).
- Plant: `kept` is always there, so every opened line loads 1 MB.
- Runs: [F].

**T-MCP5-34 Keys are nowhere**
- Promise 3. D4, D5, MCP3 S2, S3.
- Do: the agent writes KEY, the token after `Bearer `, and the key of another server that is off, into: an input's value, an input's name, a FIND's query, a search in a kept result, the tool's name, the server's name. FS repeats KEY in a result, an error, a tool's name and the description of an input that a call doesn't fit. Then the log is cut after the note of T-MCP5-30.
- More rows: a path into svapna's folder that holds KEY; the same texts so long that they are cut inside KEY; keys that can't be read, for a CALL and a FIND in one answer of the model.
- Expect: SWEEP over every event, every answer of `chat.toolResult` with and without `withKept`, the cards, `toolServers.tools`, `rules.list` and the log finds none, and no half of one at a cut. The model's own message, which holds the call as the agent wrote it, is left out: the window never draws it (D4).
- Plant: the query is stored as the agent wrote it.
- Runs: [F].

### While a call goes on

**T-MCP5-35 The stages of a start**
- D4a.
- Rows: a program's first start ever; its start in a later chat, when its list is known; a call to a program that runs already; a service; a start that fails; a denied start card; a FIND that starts two programs; a program that ended while the call's card waited.
- Expect: `startingFirst`, then `calling`; `starting`, then `calling`; none; none; the first stage and no `calling`; none before the yes; no stage for a program that wasn't started; `starting`, then `calling`, after the yes. Each has the call's id and the server's name. They stand before the call's result, are in the log and come again in a replay.
- Plant: `calling` is sent for every call.
- Runs: [F].

### The cards

**T-MCP5-36 The start card shows the files**
- Promise 1 and 3. D3.
- Rows: a script that the chat changed; a new one; a binary file; one over the card's length; one that is a secret file by name (`.env`); one that holds KEY in the changed line; two at once.
- Expect: views as on a command's card: path and difference; path and whole text; path, said to be no text; cut openly; the path only; KEY blanked out in text and difference, also where the view is cut; both files, in the command's order. A changed file whose name the command writes in other letters is still shown by its difference.
- Plant: the secret file's text stands in the view.
- Runs: [F].

**T-MCP5-37 Why a card asks**
- D2.
- Rows: a tool with no rule; a read-only chat; Auto; a rules file that is unreadable; one changed outside; an "always ask" rule; Auto in a read-only chat with an "always ask" rule; an allow rule and Auto; an allow rule and `mayHaveRun`; an allow rule whose tool changed.
- Expect: `why` is empty in the first and the last two rows, else what holds, in the spec's order. `isAllowed` is true in the eighth and the ninth row only. A path into svapna's folder stands in its own field and not in `why`. `alwaysAllow` is empty on every outside card, also when "Allow and remember" is offered.
- Plant: only the first reason is given.
- Runs: [F].

**T-MCP5-38 What changed, before and now**
- D2a, MCP4 A2.
- Rows: the description changed; an input was added; only the title; a change behind the cut of a long description; the server changed and the tool didn't; the record is gone; both changed.
- Expect: `before` and `now` both stand there when the tool changed, and neither does when it didn't. Without a record there is no `before`. In the fourth row they are equal in all they show, and `tool` is still true. KEY in either is blanked out.
- Plant: `now` is there without `before`.
- Runs: [F].

### The lists

**T-MCP5-39 The rules list**
- D7.
- Rows: a rule that counts; the server changed; the record gone; both; the server off; the server deleted, with a rule that blocks; a rule for a server of another project; the same for one ticked for all projects; a tool that isn't in the last list; a tool of a server that was never read, or whose last reading failed; a rule for a whole server; a server that was changed and then turned off.
- Expect: `rests` is absent, `changed`, `noRecord`, `noRecord`, and `changed` for the last row. `serverState` is absent, `off`, `gone`, `gone` without the other project's name for it, absent, and `off` for the last row. `isUnknown` is true for the ninth row only. What was `off` keeps its name.
- Plant: the name of another project's server is shown; or an unread server makes all its rules unknown.
- Runs: [F].

**T-MCP5-40 A server's tools**
- D1, D8.
- Rows: a service that was read; one that wasn't; one whose last reading failed after a good one; a program known only from another chat; a description longer than the card shows; names and descriptions with U+202E, a line end and an ESC; a server of another project; an id nobody has; one that is off.
- Expect: the names in the server's order with their descriptions, cut and marked with `isCut`; no `tools` when nothing was read, which isn't the same as an empty list; the old list in the third row. An unknown server and another project's give no tools and no word of theirs. The one that is off keeps its list. FS gets no request and FP doesn't start. The method answers on both allow-lists, `refresh` too.
- Plant: nothing read looks like a server without tools.
- Runs: [F].

**T-MCP5-41 The project of a server**
- D9.
- Rows: a server of PA in PA's list; the same ticked for all projects, in PB's list; a held change with a server of PB, before and after; a server whose project svapna doesn't know.
- Expect: `projectFolder` is the folder of the project the server was added in, on each view, and absent for the unknown one.
- Runs: [F].

**T-MCP5-42 The server goes while the card waits**
- B6.
- Rows: turned off, changed, deleted; each with ONCE and with REMEMBER.
- Expect: the answer is taken, nothing is sent, LINE is `notSent` and DETAIL has a sentence of svapna. REMEMBER for a server that went saves no rule. The rules file is as before.
- Plant: a rule is saved for an entry that is no longer there.
- Runs: [F].

**T-MCP5-43 The wire**
- D8.
- Expect: the protocol's version is 22. The build switch is off, so without it no task gets the two tools. Every new field that is absent is left out and not sent as null.
- Runs: [C], [F].

---

## From the spec to the cases

| Rule | Cases |
|---|---|
| D1 | 34, 40 |
| D2 | 37 |
| D2a | 38 |
| D3 | 36 |
| D4 | 25 to 31, 34 |
| D4a | 35 |
| D5 | 32, 33, 34 |
| D6 | 29 |
| D7 | 39 |
| D8 | 40, 43 |
| D9 | 41 |
| B6 | 42 |
