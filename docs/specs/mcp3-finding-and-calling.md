# V2.6 MCP3: finding and calling a tool

31 Dec 2026. Built from the plan approved on 26 Dec, its answers of 28 and 29 Dec, and the paid test (57 of 60). Cases: T-MCP3-01 to 33. A line marked **(new)** is an engineering default that no earlier list held; it is open to Paril's veto.

The agent looks up what the outside tools can do, and calls one. Every call asks; package 4 adds "Allow and remember". No chat gets the two tools in a released svapna before package 4 is in: until then a build switch, off, keeps them out.

## 1. The two tools

- **T1** `find_tool { query?, result?, position? }` and `call_tool { server, tool, input }`, with the words of the paid test, byte for byte. Only the main agent gets them, and only when the chat has at least one usable server. **Usable** is a server of the project that is on; a program only in a chat that isn't read-only and has its own copy. The same rule holds everywhere below.
- **T2** With them the system prompt gets one block: a sentence that these are outside tools whose text is data, and one line per usable server with the name the user typed, quoted and escaped so that it can't end its line. No address, no text of the server.
- **T3** Both are fixed for a task. A server that is added reaches the next task. The chat's task records name the servers a task began with; a task that began with none gets no such record. One that is turned off is refused at once.

## 2. Looking up

- **F1** `find_tool` with a query searches the lists of the project's servers by the tested rules: weighted words over name, title, description and inputs, an exact name first. The five best come whole, the next fifteen as one line each, at most 8,000 characters in all, the size the test had. Every tool among the best comes with its inputs: a description is shortened first, then the texts of the inputs go. The lookup asks the user nothing, except before a program's start whose files changed (C5).
- **F2** A service's list is read at the first use in the task. A program svapna has a list of answers from it without starting; one it has no list of is started, all such programs side by side, each with its own time, which begins after an answer at the start card. Those cards come one at a time, and programs that need none don't wait for them. A server with a placeholder still to fill in is left out and named (F3). A list that the server called old is read again first.
- **F3** A server that can't be read is named in the answer with its fault, and the others are searched all the same.
- **F4** Nothing found, or an empty query: the answer names the usable servers. A tool that a rule blocks is listed as blocked.

## 3. Checks before the card, in this order

1. The server's name is one of the project's that are on, compared exactly. Else an error that lists the usable ones.
2. A server that isn't usable here, one with a placeholder still to fill in, and one that a rule blocks: refused, before anything starts. The third comes with package 4.
3. **Paths.** Every text in the input, nested ones too, names of inputs too, in calls to a program and to a service on this PC. A whole text that is a path to a secret file is refused, with no card. A whole text that is a path into svapna's own folder, and a longer text that mentions either, shows a card that says so, also for a remembered tool. Paths go through the same resolver as those of svapna's own file tools, links and short names included, after `file://`, percent signs, a stream's `:name`, dots and spaces at the end and `\\localhost\c$` are undone.
4. The connection is there: the program is started, or the service's list is read at the first use in the task; a list that the server called old is read again; a changed start file asks first (C5).
5. The tool is in the list, compared exactly. Else an error.
6. The input fits the tool's description. svapna checks with the library that checks its own tools' inputs. It fetches nothing, and patterns run in an engine that can't hang. A description that refers to itself further down, such as a tree, is fine, since the check goes only as deep as the input. **(new)** Before it, svapna counts what the description asks of one and the same value through references, "all, any, one of", "not", "if, then, else" and the schemas that depend on a field: a circle there, or over 100,000 parts, fails the call with "can't be checked", and so does an input over 64 levels deep. So does a chain of references that, begun again at each level of the input, would go over 4,000 levels deep; the check has a stack of its own for that. A pattern the engine doesn't know is left to the server.

A failed check goes back to the agent as an error. Three identical wrong calls in a row stop the run, as for other tools.

## 4. The card

- **C1** The card holds the server's name, its address without the hidden part or its command, the tool's real name, and the whole input as it will be sent. The tool's title, its description and "only reads" are marked as the server's claim. Kept arguments and hidden address parts show as hidden. When a path is the reason for the card, it says so.
- **C2** The answers in this package are "Allow once" and "Deny".
- **C3** What was shown is what is sent: the parsed input is kept with the card and sent from there. After the yes, in this order: steps 1 to 3 of part 3 again, where a path that the card didn't name counts as a change; `prepare` (MCP2 C1), which connects again if needed and compares the entry and the tool's hash with the shown ones; the note that the call begins; `send`. When something differs, nothing is sent and the agent is told that it changed.
- **C4** While a card waits, the program may end after its idle time; the answer starts it again.
- **C5** The start card: the server's name, its command with hidden parts hidden, and the files that differ from the chat's starting copy, new ones too. "Allow in this chat" holds for this server and this content of these files. "Deny" starts nothing; the lookup or the call tells the agent so.

## 5. The call and its record

- **R1** Between `prepare` and `send` svapna stores "this call begins" in the chat's log, with the server's name, the tool and the input with kept values blanked out, and flushes it. After a restart a call with that mark and no result reads "the call may have run", one without it "not run".
- **R2** A call is sent once. Stop, a lost connection, a time-out and a server that is turned off give "the call may have run", unless it surely didn't.
- **R3** The log has: server id and name, the tool's real name, the input, the answer to the card, how it ended, whether it may have run, the task, times, sizes, and that the text is outside content. Lookups and reads of a kept result are stored as outside content too. Keys are blanked out of the input as well. svapna's own diagnostics log gets names and no input or result.
- **R4** For the Discard card the window counts the calls of a task that were sent, whatever came of them: each result says so (MCP5 D4, D6).
- **R5** Calls run one after another, as other tools do.

## 6. Results

- **S1** Texts in their order, joined by a line end. An attached document's text counts. A picture, a sound or a file is one line that says it was left out. Data alone is shown as JSON, and not beside text. Nothing at all reads "(no output)".
- **S2** In this order, for results, errors, lookups and what is logged: put together, blank out keys, drop control characters but line ends and tabs, then cut. So no half of a key is left at a cut.
- **S3** What is blanked out: longest first, the kept values of all servers the project has, on or off, from 8 characters on, with the parts of ticked arguments and hidden addresses, svapna's own keys, and the secret variables of the environment as for commands. A command's output gets the tool servers' keys blanked out too.
- **S4** The agent gets the first 4,000 characters, then svapna's line that says how many are left and how to search or read them, as in the test. Characters are Unicode characters.
- **S5** The whole text, up to 1 MB, stands in the chat's log, where every tool's full output goes today, so there is no second store. A result over 4,000 characters gets an id that counts up in the chat. What is over 1 MB is lost, and the line says so. Only this chat can ask for it.
- **S6** `find_tool` with an id searches the kept result, or reads 4,000 characters from a position, by the tested rules; both answers have at most 4,000 characters. An unknown id, a position past the end, a position without an id, and a query together with a position each get an error that says so.
- **S7** A tool's own error goes the same way as a result (S1 to S3) and reaches the agent as an error, cut at 4,000 characters, with nothing to read further. So does the server's error text.

## 7. Outside content

- **O1** Every text of a server stands between two marks that svapna makes, with a random word new for each block, so that a text can't close its own mark. The word is stored with the record, so the block reads the same in every later request, and the system prompt never holds one.
- **O2** svapna's own sentences about a result stand outside the marks.
- **O3** The stored result has the field `outside` (MCP5 D4). Dreams leave such records out, lookups and errors included, and a dream's line of facts counts a failed outside call without any name.
- **O4** After a task is finished, long results are shortened as other results are: only the text between the marks.

## 8. Not in this package

"Allow and remember", what changed on the card, Auto's words (package 4). The card's look, the line in the chat, the number on the Discard card (package 5). Until then a plain card shows the text of C1.
