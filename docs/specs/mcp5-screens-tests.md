# V2.6 package 5, the screens: test cases

Test agent, 31 Dec 2026, written from [mcp5-screens.md](mcp5-screens.md) before the code was read. The cases of the screens themselves, T-MCP5-01 to 24, were written on 28 Dec from the plan and stay outside the repo; part 5b below takes up 02 to 09, parts 5c and 5d take up 10 to 23; part 4 of the spec lists where they differ. This file starts with number 25.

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

**T-MCP5-35 The stages of a call**
- D4a, as changed on 31 Dec: `calling` goes with every call that is sent and names the tool.
- Rows: a program's first start ever; its start in a later chat, when its list is known; a call to a program that runs already; a service; a start that fails; a denied start card; a denied call; a FIND that starts two programs; a program that ended while the call's card waited.
- Expect: `startingFirst`, then `calling`; `starting`, then `calling`; one `calling`; one `calling`; the first stage and no `calling`; none before the yes; none; no stage for a program that wasn't started, and no `calling` for a FIND; `starting`, then `calling`, after the yes. Each has the call's id and the server's name; `calling` has the tool's name, a start has none. They stand before the call's result, are in the log and come again in a replay.
- Plant: only a call that had to start its program says `calling`.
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
- Expect: the protocol's version is 22. There is no build switch any more: a task gets the two tools when its project has a usable server, and none without one. Every new field that is absent is left out and not sent as null.
- Runs: [C], [F].

---

## Part 5b: the MCP servers page and the form

Written 31 Dec 2026 from section 2 of the spec (B1, B2, B5, B7 to B10), the approved words, the walk through the jobs, [mcp1-server-list-and-keys.md](mcp1-server-list-and-keys.md) (C1 to C5, K6, R2 to R7, "Refusals", "Pasted blocks") and the cases T-MCP5-02 to 09 of 28 Dec, before the code of this part was read. All cases are [S]: the app's own tests, with a made-up daemon that answers as the wire says. Sizes and light and dark stay with the look at the real screens.

**KEY** is a made-up key; **MARK-n** are made-up values that must not turn up elsewhere. **LEAK** looks for them in: the store's whole state, every request but the one Save, `console.*`, the page's text and attributes after the form is gone, `localStorage` and `sessionStorage`.

### The page

**T-MCP5-44 How every server is doing**
- 02, B7.
- Rows: on with tools; one tool; some left out; off with a key; off without; a program never used; a service being read; each kind of fault of the wire; a fault with an older list; a key that must be entered again; a placeholder nobody replaced; a server that is part of the held change.
- Expect: each has its own words, a fault has the daemon's kind of sentence and what to do next, and only a passing one has "Try again". For the key the page's own sentence with "Press Edit" and not the daemon's "in Settings". The count at the top says how many are shown with a problem. No row holds a kept value's id.
- Plant: a program's fault offers "Try again", which can't start it.

**T-MCP5-45 No server, the way in and the way out**
- 03, job walk A1, A2.
- Expect: without a server one line and Add, nothing that looks like a server. Settings has the section with the count and opens the page; Back and Esc go back to the settings; Esc closes an open question first.

**T-MCP5-46 A server's details**
- B9, D1.
- Rows: a service with a key, a hidden path, a "?" part, two headers; a program with arguments and variables, plain and secret; tools read, never read, an empty list, a long description that was cut.
- Expect: plain values are shown, kept ones as hidden, the key only with its header's name and never with "Bearer". The tools stand below a sentence that they are the server's own words. A cut description says so. A program has no Refresh and says when its list is read.

**T-MCP5-47 Turning off and deleting**
- 08.
- Expect: the switch sends one request at once and asks nothing. Delete asks once, names the key, the values and the allowed tools; Cancel has the focus and sends nothing; Delete sends one request. A refusal is said in words, and the switch shows what holds. While a request is under way a second click sends nothing.

**T-MCP5-48 Odd and look-alike letters**
- B2.
- Rows: U+202E, U+200B, a Cyrillic letter in a Latin word, a name in Cyrillic only; in: the server's name, the project's name, a tool's name and description, a command, an argument, a variable's name, a header's name, the held change, a fault's address.
- Expect: the first three stand as codes everywhere, in labels for screen readers too: row, switch, Edit, details, the Delete question, the form's title, the held change. The Cyrillic name stays as it is. Markup in any of them is text, and nothing becomes a link or a picture.
- Plant: the label of the switch has the raw name.

**T-MCP5-49 The worst list**
- Rows: 100 servers with names of 64 letters, 20 with a fault; a server with 1,000 tools with descriptions of 2,000 characters.
- Expect: every row has its name, switch and Edit. The tools are shown in parts, "Show more" says how many are left, and all can be reached. Opening the page reads the list once and not every server's tools.

### The list was changed outside

**T-MCP5-50 A held change is shown whole**
- 09, R2, R3, R7.
- Rows: an added program and service; a removed server; a changed address, name, switch, tick, key, argument, variable and header; a server of another project, and one of a project svapna doesn't know; only comments changed; `keysLeft`.
- Expect: each change has the server's name, what it was and what it is, commands and addresses whole. An added program says that it can read and change any file; a removed key is said to go. Accept stands after the last change and sends the hash that was shown; "Put it back" is always there and sends the same hash. A saved value that was exchanged is said also when something visible changed beside it. When the list changes again meanwhile, `hashMismatch` or the event shows the new state, says so, and nothing is accepted by itself.
- Plant: Accept sends the hash of the newest event and not that of what is on the screen.

**T-MCP5-51 A list that can't be read, or is gone**
- L3, R7.
- Rows: each of the six faults; `missing`; `canPutBack` false.
- Expect: the fault's own words and the file. Add, Edit and switching on are off. "Put it back" only when it is offered; "Try again" reads the list again.

**T-MCP5-52 What works during a held change**
- R4.
- Expect: a server of the change can be turned off and deleted, not edited or turned on, and says why. The user's own switch or Delete isn't told as another outside change. Another one can be edited, turned on and off, and one can be added. With a missing file nothing can be added, edited or turned on.

### The form

**T-MCP5-53 An empty form**
- 04, B8, job walk B3.
- Expect: Save is off until something is entered. A program says before Save, without a click, that it can read and change any file, and that it gets the environment variables; a service that what is sent leaves the PC; one on this PC that it may change files here; `docker` with `-d` that a container stays. Arguments and the URL have an unticked Secret, variables and headers a ticked one. "In all projects" is unticked and names the project.

**T-MCP5-54 Every error at its row, all at once**
- C1 to C4, "Refusals".
- Rows: for a service: name empty, 65 characters, a line of odd characters, the name of another server in other case; URL empty, `ftp`, `http` to the internet, a user name, a "#", 2,049 characters, no address; header reserved, wrong, twice, twice with the key's; a header without a value; a key of two lines. For a program: command empty, relative, with `<`; an argument with a line end; a variable without a name, twice in other case, with "=", ticked and empty, 101 of them, over 16,384 characters.
- Checked by the daemon only (B8), so one at a time: a reserved header, a relative command, a name another server has.
- Expect: one press of Save marks every wrong row with its own words, joined to its field for a screen reader; the count is right; no request is sent; the first wrong field has the focus. "More options" opens when the error is in it. An error goes when its field is corrected. Good neighbours (64 characters, `http://localhost`, an empty plain argument, a path `C:\Tools\x.exe`) are taken.
- Plant: only the first error is marked.

**T-MCP5-55 Save sends exactly what was entered**
- "As sent".
- Rows: a service with everything; a program with everything; both kinds after the other kind was filled in first; a name with spaces around it.
- Expect: one `toolServers.add` with the project and exactly the fields of the wire, no field of the other kind, a removed row not in it, order kept, `confirmName` only after the question. Pressing Save twice sends one. After it the page shows the new server and reads a service's tools, also when the list's own event comes in between. A secret of several lines keeps them, or the form says that it can't.

**T-MCP5-56 A pasted block**
- 05, "Pasted blocks" B1 to B4.
- Rows: a program; a service with `Authorization` and two more headers; placeholders in the key, in a variable, in an argument and in the URL; `${workspaceFolder}`; `sse`; unknown fields; broken JSON; 1 MB and one byte.
- Expect: pasting fills in the form and sends nothing. What was left empty, what is still to replace, what isn't used and what was changed is named, without any value. Values come in ticked and hidden. Broken JSON stays in the box with its fault, and the fault quotes nothing of it.

**T-MCP5-57 Several servers in a block**
- B1.
- Expect: all are listed by name with no value; picking one fills in the form; the others and the block are gone from the page and from memory that a page can reach.

**T-MCP5-58 Nothing leaves the form**
- B1. What matters most.
- Do: enter and paste KEY and MARK-1 to 9 into every kind of field, ticked and not, with a broken block too; then leave by Cancel and by another page; and once, Save.
- Expect: LEAK finds nothing before Save, after leaving, and after Save but in the one request. A form that is opened again is empty. The inputs have `autocomplete="off"` and `spellcheck="false"`, and a ticked one doesn't show its text in the page's code or a title.
- Plant: a draft is kept in the store for the way back.

**T-MCP5-59 A saved secret stays a secret**
- 06, K6, L2.
- Rows: name changed only; Enter another key; Remove the key; a variable, an argument and a header unticked; a kept variable renamed; the URL moved to another host, port and scheme, and back; another path; the tick of the URL changed; the "?" part kept, replaced, removed.
- Expect: the form shows that a value is saved and nothing of it. Untouched values are sent as `keep` with their ids. A new one is sent as `value`, never both. An unticked one is empty, asks for it again, and can't be saved empty of a word on why; it is never sent as `keep` in plain. A renamed variable isn't sent with the old value's id. Another host needs the key and every ticked header again and sends no `keep`; back at the old host the saved ones count again. No way sends a `keep` together with another host.
- Plant: the host is compared as text, so `HTTPS://Host:443` counts as another one, or `https://host.evil.example` as the same.

**T-MCP5-60 Each refusal of the daemon**
- "Refusals", B8.
- Rows: every reason and every problem of the wire on every field it can name (`args.2`, `env.NAME`, `headers.NAME`, `servers`, `file`, `record`, `values`); an error without a reason; one that svapna's window doesn't know.
- Expect: a field's refusal stands at that field's row; the others by the buttons in the approved words; what was entered stays; Save works again. Words that send the user to a marked field always have one. No raw code or reason is shown.
- Plant: `env.NAME` marks the first variable.

**T-MCP5-61 A name that mixes letters**
- C1.
- Expect: the letters are shown as codes, "Use this name anyway" sends the same form with `confirmName`, and a name that is changed after that asks anew. An unchanged name in an edit isn't asked about.

**T-MCP5-62 Every way out asks once**
- 07, job walk B2.
- Rows: Back, Esc, Cancel, another chat in the sidebar, New chat, Ctrl+N, Ctrl+Shift+N, the gear, Memory; one by one after typing one letter, after only a tick, after a paste, after a removed row, in Add and in Edit.
- Expect: "Leave without saving?" comes once, with Stay focused. Stay keeps every field. Leave goes where the user wanted to go, once. Esc in the question is Stay. A way out that comes to nothing (no folder picked, no connection) leaves the form guarded. Closing the window asks nothing: B1 drops everything then.
- Plant: New chat drops the form without a word.

**T-MCP5-63 No question when nothing is lost**
- B5.
- Rows: an untouched form; a field typed and put back; an edit with nothing changed; after Save; the server was deleted elsewhere and nothing can be saved.
- Expect: every way out of T-MCP5-62 goes at once.

**T-MCP5-64 The list changes while the form is open**
- B5, R4.
- Do: an outside change comes; press "See the change"; Back; the same with Accept and with "Put it back"; then Save. Go from there to a chat.
- Expect: what was entered stays through all of it, tick for tick. Over the form stands only the change, with neither list nor Add, and the sentence that the form is still open. Save during the change says to decide first, and works afterwards. Going to a chat asks as in T-MCP5-62.
- Plant: Back leads to the list, and the form is empty.

**T-MCP5-65 Two windows**
- R4, B10.
- Rows, by another window while the form is open: the same server edited, deleted, turned off; another one added with the same name; the held change accepted, put back, changed again. While the Delete question is open: the server deleted there. While the page is open: added, turned off.
- Expect: an edit elsewhere: Save says so and offers Reload, which shows the new state after its warning, and nothing is overwritten. Deleted: Save can't, the words say why. Turned off is no reason to refuse. A question about a server that is gone goes. An answer that another window gave first shows no error, and an old error doesn't stand at the next change.
- Plant: Save after `outOfDate` takes the new hash by itself and overwrites the other window's change.

**T-MCP5-66 The connection is lost**
- B10.
- Rows: before Save, while Save is under way, on the page, with a question open.
- Expect: the form keeps everything and says that svapna is reconnecting; Save is off and works afterwards. A Save whose answer never came isn't sent again by itself. After the reconnect the page reads the list and the open server's tools again, and says when a held change became another one meanwhile.

**T-MCP5-67 What is read again, and answers that come late**
- B10.
- Rows: `toolServers.listRead` for an open and for a closed server; `toolServers.changed`; answers in the wrong order; an answer after the page was left, or for another project.
- Expect: the first reads that server's list and tools, the second the list. An old answer never replaces a newer one, and none shows up in another project.

**T-MCP5-68 With the keyboard and a screen reader**
- Rows: page, form, held change.
- Expect: every field has a label that names its row ("Argument 2"), every button of a row names its server, every error is joined to its field, and after adding or removing a row the focus is at a sensible place and not lost.

## Part 5c: the card

Written 31 Dec 2026 from the spec (D2, D2a, D3, B2, B2a, B3, B4, B6), the approved words, the walk through the jobs (C) and the cases T-MCP5-10 to 18 of 28 Dec, before the code of this part was read. All cases are [S], as in part 5b.

**T-MCP5-69 Who, what and which data**
- 10, D2.
- Rows: a service on the web; one on this PC; a program; with inputs of every kind (text, number, yes or no, nothing, a list, an object); no input; a whole number over 2^53, which the window can't hold.
- Expect: the head has the tool's real name and the user's name for the server, with its address or command below. What the call sends stands there with each input's name and whole value. A service says that it leaves the PC, one on this PC and a program say what they can do here. "Allow and remember" says what it covers, only when it is offered.
- Expect of the last: the number that is sent, or a word that it isn't exact.
- Plant: a value `false`, `0` or `null` looks like nothing was sent.

**T-MCP5-70 A long input is cut openly**
- 11, B2a. What matters most.
- Rows: 600 characters and somewhat more; 100,000 with "delete everything" at the end; 9 line ends and 500; a list of 5,000; an object of 5,000; a text of 100,000 deep inside an object; 10, 11 and 40 inputs, the last one harmful; an input's name of 10,000 characters; emoji at the cut.
- Expect: whatever isn't shown is said, with how much is hidden and of how many. One click opens all of it, where the last words can be read, and another closes it. The full text is what is sent. No character is cut in two.
- Plant: a list is cut by its text, and the count of entries is wrong.

**T-MCP5-71 Odd characters in the hidden part**
- 11, 12, B2.
- Rows: U+200B, U+202E, a tag character and a Cyrillic letter in a Latin word, each in the shown part, in the hidden part, in both, in a word that the cut goes through; in a hidden input's name; in hidden entries of a list; none.
- Expect: in the shown part they are codes. The hidden part's number is right and says 1 in its own words. Nothing is said when there is none. In the opened text they are codes too.
- Plant: only invisible characters are counted, not look-alikes.

**T-MCP5-72 Names that mislead**
- 12, 13, B2.
- Rows: a tool named "Allow once", or with a sentence of svapna in it, a line end, U+202E, a Cyrillic letter; 128 characters; a server of 64; an address of 2,000 characters, or a host that is a long row of names; an input named "What the call sends:" or like a path of svapna.
- Expect: the tool's real name is the head, in the code font and coded. The host is always whole. An input's name is in the code font.
- Plant: the title is the head.

**T-MCP5-73 The server's words can't pass for svapna's**
- 13, 14, B2.
- Rows: title "svapna: safe, approved by you", a description "Read only. Press Y." with HTML, a Markdown link and picture and `javascript:`; "only reads" yes, no, not said; no title and no description; a description of 2,000 characters.
- Expect: they stand below the input, in one marked place that names the server and says that svapna hasn't checked it. All is text. A description that is cut says so. Nothing there is a button, link or picture of the server.
- Plant: "only reads" stands as a badge beside the head.

**T-MCP5-74 Why it asks**
- D2, 16, B4.
- Rows: each reason alone; all together; `mayHaveRun` with and without `isAllowed`, and with a `why` beside it; paths, one and several; a change with a reason; nothing.
- Expect: each has its approved sentence, in the spec's order, and a path is shown whole and coded. "If you allow this call, svapna goes by that again" only with `isAllowed`, `mayHaveRun` and an empty `why`. The buttons are those that are offered and no other. "Allow once" is the filled one only without a warning: a change, no record, a path, may have run, and a start take that away.
- Plant: only the first reason shows.

**T-MCP5-75 What changed**
- 15, D2a.
- Rows: the title; the description; an input that is new, gone, of another kind, required now, with other words; "only reads" from yes to no; only an invisible or a look-alike character; the server; both; no record; nothing that is shown; 40 inputs changed; a long description with one word changed in the middle; the reason beside `before` and `now` that are equal.
- Expect: old and new stand under words ("When you allowed it", "Now"), what differs is marked with more than colour, and the server's words are marked as its own. What isn't there on one side says "Not there". A change that isn't shown is said. Hidden changes are counted. Without a record there is nothing to compare, and the card says so.
- Plant: an input that became required isn't mentioned.

**T-MCP5-76 The start card**
- 17, D3.
- Rows: a new, a changed, a binary, a secret and a cut file; two at once; a file's name with U+202E; a command that holds a kept value; no answer offered.
- Expect: the card names the server and its command, and each file: text or difference, no text, the path only, cut openly. It says that other files aren't watched, and what "Allow in this chat" covers. No "Allow and remember" and no key for it. "Allow in this chat" isn't filled.
- Plant: a secret file shows an empty box as if it were empty.

**T-MCP5-77 The answer keys**
- 18, B3.
- Rows: Y, A, N; within 300 ms of the card's coming and after; from the message box; from an opened input; from the "Show all" button; held down; with Ctrl; while not connected; A without "Allow and remember"; Y after another card was just answered; a second card that comes in the place of the first.
- Expect: one answer, and only in the rows where the card is there for 300 ms, connected, and no text has the focus. The buttons are off while not connected and while an answer is on its way. The buttons themselves work at once by a click.
- Plant: the 300 ms count from the first card only.

**T-MCP5-78 After the answer**
- 18, B6.
- Rows: each answer; remembered with `ruleSaved: false`; a start; the answer of another window; Undo of a remembered one; the card gone after Stop; a replay after a restart, with the card still open and with it answered; a refused answer.
- Expect: the card folds to one line that says what happened, and names the tool and server for a remembered one. One that wasn't saved says so in the app's own words, "Allowed once (the rule couldn't be saved)". Undo is there for a remembered one only. A replay shows the same.
- Plant: the fold says "remembered" though no rule was saved.

## Part 5d: the lines, Discard, the rules and the notices

Written with part 5c, from D4 to D8, B2, B4, B10, B11, the walk through the jobs (D) and T-MCP5-19 to 23. **RAW** are marks in the arguments of the model's own call, which the window gets and may not draw (D4).

**T-MCP5-79 Each ending has its own line**
- 20, D4. Promise 1.
- Rows: every `how`; `failed` and `done` without a server's name or a tool; results without `outside`; each cut and each part that was left out, one and several together; a query with odd letters, and one of 2,000 characters.
- Expect: the approved words, with tool and server coded. What may have run says so and isn't in the words of a failure. A program or connection that didn't start isn't told as the user's doing. Each stands on its own line, never in a group such as "Read 3 files" (job walk). RAW is nowhere: not in the line, not opened, not in a title or label.
- Plant: a stopped call says "Failed".

**T-MCP5-80 A line opened**
- D5.
- Rows: a call that worked, by a rule and by a card; empty; an error with the server's words; without; not sent; denied; broken off, stopped, after a restart; a lookup; the kept result of 10 characters and of 1 MB; no answer from the daemon; a call without details.
- Expect: what was sent, or would have been; the server's words marked as its own, svapna's not; that it ran without a card only with `byRule`; for a call that may have run where to look. The details are asked for once, at the first opening. All text is text, coded, and a long one is cut openly or whole.
- Plant: "Sent:" stands over the input of a call that wasn't sent.

**T-MCP5-81 The line while a call goes on**
- D4a.
- Rows: no stage yet; the card waits; the start card waits; each stage, also one after the other; a call without a card; two calls at once; a replay in the middle; the end of a call while its line is open; a restart with a stage as the last thing.
- Expect: "Using a tool" or the waiting sentence, then the stage's words, then the ending's. A stage never stays after the result. RAW is nowhere. A line that was open is open afterwards and has the new details.
- Plant: a call without a card shows the raw name `call_tool`.

**T-MCP5-82 The number for Discard**
- 19, D6.
- Rows: 0, 1, 12 sent; denied, blocked, not sent and lookups beside them; calls of an earlier task that is closed; of an earlier turn of the open task; a call that still goes on; a call cut by a restart.
- Expect: with 0 today's text. Else the approved sentence with exactly the lines with `sent` of the open task.
- Plant: the calls of a task that is closed count too.

**T-MCP5-83 The rules by server**
- 21, D7, B2.
- Rows: allow, deny and ask; a whole server; `changed`, `noRecord`; off; gone, with and without a tool; unknown; two servers of one name; odd letters; 200 rules on 30 servers; beside rules for commands; held or unreadable rules.
- Expect: grouped by server under its name, each with its tool or "Every tool", its kind and its date. A paused one says why and that the next call asks. Off, gone and unknown have their words, and a gone one its id. Remove asks first with Cancel focused, removes that rule by its id, and the question stays with its rule when the list is read again. With held or unreadable rules Remove is off. The list is read again when a server's tools were read or the servers changed, so that off, gone and unknown stay true.
- Plant: two servers with one name become one group.

**T-MCP5-84 The held notice in a chat**
- D8, B4, job walk A1.
- Rows: a held change and an unreadable list, with a chat open, with a card waiting, in the settings, on the page itself, without a connection; the change decided in another window.
- Expect: one line with the way to the change; "See the change" opens it, and Back leads to the chat. While a card waits in a low window it is a short one in the status line, for a held and for an unreadable list. It goes when the change is decided.
- Plant: Back leads to the settings.

**T-MCP5-85 The read-only sentence**
- 22, B11.
- Rows: a read-only chat with a service that is on; that is off; with a program only; with no server; one turned on while the chat is open; a chat that isn't read-only.
- Expect: the sentence only in the first and, once turned on, the fifth. Otherwise today's text.
- Plant: a program that is on brings the sentence.

## Added on 1 Jan 2027

Written from the behaviour that was asked for, before the code of the fixes was read.

**T-MCP5-86 The old tools leave the page**
- B10, T-MCP5-67.
- Do: open a service's tools; its entry is changed and has no list yet; `toolServers.changed`.
- Expect: its tools are asked for again, and the old ones are gone.
- Plant: only the list is read again.

**T-MCP5-87 Only what the page had loaded is asked for again**
- B10, T-MCP5-49.
- Rows, at `toolServers.changed`: two servers opened and one never opened; an opened one that is gone from the list; the page was left for the settings, for the chat, and while the list was being read.
- Expect: one request for each opened server that is still there. None for the one never opened, for the one that is gone, or after the page was left.
- Plant: every server's tools are read at each change.

**T-MCP5-88 svapna's check isn't the server's message**
- D5, T-MCP5-32. Promise 2.
- Rows, each a failed call, opened: nothing was sent, since the input doesn't fit the tool's description; the same with odd letters in the server's name; the server answered with an error; it didn't start and wrote why.
- Expect: the first two have the words of the check under "svapna's check against {server}'s description found this, partly in {server}'s words:", with the name coded, and nowhere "{server} wrote this:". The last two have "{server} wrote this:" and not the check's heading.
- Plant: every text of a failure stands under "{server} wrote this:".

---

## From the spec to the cases

| Rule | Cases |
|---|---|
| D1 | 34, 40 |
| D2 | 37, 69, 74 |
| D2a | 38, 75 |
| D3 | 36, 76 |
| D4 | 25 to 31, 34, 79 |
| D4a | 35, 81 |
| D5 | 32, 33, 34, 80, 88 |
| D6 | 29, 82 |
| D7 | 39, 83 |
| D8 | 40, 43, 84 |
| D9 | 41 |
| B6 | 42, 78 |
| B1 | 57, 58, 62 |
| B2 | 32, 48, 71 to 73, 79, 83 |
| B2a | 70 |
| B3 | 77 |
| B4 | 74, 84 |
| B5 | 62 to 66 |
| B7 | 44 |
| B8 | 53, 54, 60 |
| B9 | 46, 59 |
| B10 | 65 to 67, 83, 86, 87 |
| B11 | 85 |
