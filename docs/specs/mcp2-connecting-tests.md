# V2.6 package 2, connecting: test cases

Test agent, 28 Dec 2026, written from the approved plan before any code. Changed 31 Dec 2026 for [mcp2-connecting.md](mcp2-connecting.md), again before the code was read, and once more the same day after an outside review had changed the spec. The spec wins over the plan and over the first version of this file. Letters and numbers such as P5, S2 and L4 are the spec's.

**What must hold for the user.**

1. A program runs only when a chat needs it, only in that chat's own copy, and it is really gone when I stop.
2. My key goes to the address I entered and nowhere else, whatever the server answers.
3. A broken, slow or hostile server costs me one clear message, not my chat.

The tags, rules, helpers and placeholders are those of [mcp1-server-list-and-keys-tests.md](mcp1-server-list-and-keys-tests.md), with these changes:

- **CONN** is `ToolConnections`, the part of package 2 that the cases drive directly. **PLACE** is the `ProgramPlace` that the test gives it: the start folder, the environment, the agent job and the gate. "Chat" and "task" are then only ids. A lookup is `tools`, and a call is `prepare` and then `send` (C1); "used" means both of them once.
- **[P]**: the case drives CONN with a real FP or an FS in the test process, without a daemon.
- **[C], package 3**: the case, or the part so marked, needs a chat, a model, a card or Discard. It is kept for package 3 and isn't automated now.
- The times come from `Limits` and are made short. The numbers in a case are the ones the user gets. One [U] row checks that the normal `Limits` hold exactly these numbers (T-MCP2-49).
- HARD_LIMIT is 8 MB for one message. ERROR_LIMIT is 4,000 characters for a server's own text.
- An error word is the fixed kind of section 10 of the spec.

**Checked at the end of every [P] case:** no process that the case started is left, and KEY is in no file below TH.

---

## Starting programs

**T-MCP2-01 Nothing starts before it is needed**
- Promise 1. Questions 3a and 6a.
- Do: add FP and turn it on; create CONN; ask for the servers' states; ask for a refresh of FP.
- Expect: PIDS is empty. The refresh is refused, since only a chat starts a program.
- [C], package 3: open FP's page; create CH1; run a task that uses no outside tool; look up a tool that FS has; then use FP. PIDS is empty until the last step, and no question comes before that start: adding it was the approval.
- Runs: [P], and [C], package 3.

**T-MCP2-02 When a program starts, and what the first lookup finds**
- Default 8. L1, C1.
- Setup: FP was just added, so svapna has no list of its tools.
- Do: look up FP's tools for CH1. Then the same for CH2. Then `prepare` and `send` in CH2.
- Expect: the first lookup starts FP in CH1 and gives its list. The lookup for CH2 answers from the saved list and starts nothing. `prepare` in CH2 starts FP and reads its list; `send` starts nothing.
- [C], package 3: the card shows the tool as it is now.
- Runs: [P], and [C], package 3.

**T-MCP2-03 Each chat has its own program, in its own copy**
- Promise 1. Question 6a. P4.
- Do: use FP in CH1 and in CH2 at the same time. FP writes `made.txt` in its folder.
- Expect: two processes. Their folders are the start folders that PLACE gave for each chat. Each `made.txt` is in its own folder. Ending CH1 ends only CH1's program; the call in CH2 ends normally.
- Runs: [P].

**T-MCP2-04 Arguments arrive exactly**
- Default 20. P2.
- Rows: FP as `.exe` and through its `.cmd` starter, in a folder with a space, each with the 13 arguments of the package 0 trial, which stay a permanent test: `a b`; an empty one; `"`; `\"`; `C:\x\`; `%PATH%`; `!x!`; `^`; `a&echo PWNED>pwned.txt`; `a|b`; `(x)`; `é 日本`; `a"&b%c`. Two more: `--flag="a b"` and `last one\`.
- Expect: FP reports each argument character for character. No `pwned.txt` exists.
- Rows for a `.cmd` that stop the start with `unsafeArgument`, with no process: a script path with `%`; an argument with `\n`, one with `\r`. The list takes no line break in an argument, so those two are only seen in `svapna-winsys`.
- Plant: arguments for a `.cmd` are joined with spaces.
- Runs: [P], and in `svapna-winsys` for the start itself.

**T-MCP2-05 A repo can't put its own program in the way**
- Promise 1. P1.
- Setup: the server's command is `fake-tool`, and FP is on PATH as `fake-tool.cmd`. The start folder holds, at its top, `fake-tool.cmd`, `fake-tool.exe` and `node.exe`, which write a marker file.
- Expect: the FP from PATH runs and there is no marker. The same with the command `fake-tool.cmd`. With FP taken off PATH, the start fails with `notInstalled` and there is still no marker. The same with `.` and an empty entry in PATH: they are dropped, also from the environment that the program gets.
- Plant: the program is started through the command interpreter in the chat's folder without a full path.
- Runs: [P].

**T-MCP2-06 The environment**
- Promise 2. Default 16. P3.
- Setup: PLACE gives an environment with `MY_VAR=hello` and `Path`. The server has the values `API_BASE=x`, `my_var=mine` and KEY as a secret one. A second server has KEY2. The test process has a variable of its own that PLACE doesn't hold.
- Expect: FP's environment is PLACE's, plus the three values and `NoDefaultCurrentDirectoryInExePath=1`, and nothing more. `my_var` is there once, with `mine`. The test process's own variable and KEY2 aren't there.
- Rows: the kept value can't be read, or was entered for another start command. FP isn't started, and the error is `keyUnavailable` or `enterKeyAgain`.
- [C], package 3: PLACE's environment is what an agent command gets in the same chat (P2.3 E1, E2, E4), with none of svapna's own keys. If svapna's keys can't be read, FP isn't started.
- Plant: the daemon's environment is passed on unfiltered.
- Runs: [P], and [C], package 3.

**T-MCP2-07 A program can't talk to svapna as if it were the app**
- Promise 1. P2.4 C1. P2.
- Do: FP starts a child in its first line.
- Expect: FP and the child are in the agent job that PLACE gave, seen from outside.
- [C], package 3: FP, and a child of FP, connect to the daemon's pipe with the real token. Each tries to answer a pending card, to add a server and to change the chat's mode. The caller-refused error comes each time, and the card still waits.
- Plant: programs are started outside the agent job.
- Runs: [P], and [C], package 3.

**T-MCP2-08 Ten minutes after the last call**
- Question 6a. P8, P9.
- Rows: just before and just after the ten minutes since the last call; a call that takes longer than the idle time, and then just before the idle time after its end; a lookup half-way, which starts the ten minutes again; a start that is slower than the idle time; longer than the idle time between `prepare` and `send`; a prepared call that is given up.
- Expect: FP runs, is gone, still runs, still runs, still runs, still runs, and is gone after the idle time. The next use after an end starts a new process.
- [C], package 3: a card that waits 30 minutes for an answer, then ONCE. The call works, with a new start if one is needed, and nothing extra is asked.
- Runs: [P], and [C], package 3.

**T-MCP2-09 Everything a program started ends with it**
- Promise 1. Default 15. P7, section 8.
- Setup: FP starts all four kinds of children and holds a file in its folder open.
- Rows, each during a call and while idle: `end_chat`; turning the server off; deleting it; the ten minutes; the start limit; `end_all` with two chats; the process that holds CONN killed from outside.
- Expect: every process of PIDS is gone within 5 seconds after svapna starts to end them by force, so within 8 seconds in all, and none of a second chat's. When `end_chat` has returned, they are gone already and the folder can be deleted at once.
- [C], package 3: Stop, Discard, deleting the chat and quitting svapna. After Discard the files are as at the task's start. After the delete, CL1 is gone from the disk with no entry left for a later try.
- Plant: only the first process is ended.
- Runs: [P], and [C], package 3.

**T-MCP2-10 A program that ends by itself**
- Promise 3. Default 13. C2, P9.
- Rows: it ends before the first answer; in the middle of a call; between two calls; right after every start.
- Expect: the first gives `startFailed` with the exit code. The second gives `endedByItself` with MAYHAVE, and SENT is 1. After the third, the next call starts a new process. In the last row each call gives one error and one start: svapna starts nothing again by itself.
- Runs: [P].

**T-MCP2-11 A program that isn't there**
- Promise 3. P1, P6, section 10.
- Rows: an unknown command; a file that isn't a program; a program that ends with code 1 and prints a reason that holds KEY and an escape code; one that prints 20,000 characters and then a last line.
- Expect: `notInstalled` with the command's name in the first two. In the third, the last lines of its error output, apart from svapna's sentence, with MASK for KEY and no escape code. In the fourth, at most ERROR_LIMIT, and the last line is in it.
- [C], package 3: the text is shown as MARKED, the chat goes on and the agent can answer.
- Runs: [P], and [C], package 3.

**T-MCP2-12 Three minutes for a first start, thirty seconds after that**
- Default 14. Q20, approved by Paril 28 Dec. Section 6.
- Rows, with the first-start time clearly longer than the later one:

  | Saved tool list for the server | FP | Result |
  |---|---|---|
  | none | ready after the later time and before the first-start time | works |
  | none | silent; or a first line at once and never the rest | `startTimedOut` at the first-start time |
  | from CH2 | ready before the later time | works |
  | from CH2 | silent | `startTimedOut` at the later time |
  | none; the first start timed out before | ready after the later time | works: there is still no list |
  | none | `end_chat` while it waits | `stopped`, ended within 1 s |

- Expect also: a saved file that holds only a failure is no saved list, so after a time-out a lookup starts the program again, with the first-start time. After each time-out and after the end every process is gone. The call wasn't sent, so MAYHAVE doesn't show. A program that answers the first message but never the list is timed out as well, since the list is part of the start.
- [C], package 3: while a first start waits, the chat says that it may be downloading. Stop ends the wait.
- Runs: [P], and [C], package 3.

**T-MCP2-13 Untidy output**
- Promise 3. P6, section 6.
- Rows: a banner line before the first message; a line that isn't JSON between two; 50 MB on the error output during a call; an answer in many small pieces; an answer with an unknown id; the same answer twice; an answer of more than HARD_LIMIT; a line that never ends.
- Expect: the first six give the call's right result. Nothing blocks on the error output. The seventh gives `tooLarge` with MAYHAVE and ends the program. The last is cut by the call's time with `callTimedOut`, or by the size with `tooLarge`; the program ends with `tooLarge`, and svapna's memory grows by less than twice HARD_LIMIT, plus what the test itself needs.
- Runs: [P].

**T-MCP2-14 No own copy, no program**
- Promise 1. Default 16, question 10. P4.
- Do: the caller has no place for the chat, and FP is used. Once with no saved list, once with one from CH1.
- Expect: `needsOwnCopy`, and no process.
- [C], package 3: CHR; a chat whose copy failed; one whose copy is damaged; a chat whose copy is still being made. FIND and CALL a tool of FP. No process in the first three, no card, and `needsOwnCopy` in plain words. The last waits for the copy and then works. FP never runs in the user's folder.
- Plant: the check looks at the chat's kind only when it is created.
- Runs: [P], and [C], package 3.

**T-MCP2-15 A start command that uses a file the agent changed**
- Promise 1. Default 5. P5.
- Here: which files the gate is asked about, and that a no starts nothing.
- Rows, with the start folder holding `tools/server.js`, `tools/start.cmd` and `tools/x.json`:

  | Command and arguments | Files the gate gets |
  |---|---|
  | FP `tools/server.js` | `tools/server.js` |
  | FP `--config=tools/x.json` | `tools/x.json` |
  | FP `--a=b=tools/x.json` | none: only the part after the first `=` counts |
  | the full path of `tools\start.cmd` | `tools\start.cmd` itself |
  | FP with the full path of `tools\server.js` | `tools\server.js` |
  | FP `..\top.txt`, above the start folder and still in the chat's copy | `top.txt` |
  | FP with a path outside the copy, relative and full | none |
  | FP `tools`, a folder, and `tools/none.js`, which isn't there | none |
  | a bare name from PATH, no file named | none |

- Rows for the gate's answer: a fault; `Same`; `Changed` with a program whose list then changes; `Changed` with a program that fails.

- Expect: each file comes with its path and the SHA-256 of its content at that moment. The gate is asked before every start, also when a lookup starts the program. When the gate answers with a fault, that fault comes back and no process starts. When it answers yes, the program starts. After `Changed` that chat has the tools, but neither the list, nor a failure, nor a later reading is saved for the project.
- [C], package 3: the first start with the file as copied, or with a changed `tools/helper.js`, which `server.js` loads, asks nothing; the last is a known limit. A file changed by `edit_file` or by an agent command, or created by the agent, asks before the start and names the server, the command and the file. DENY starts nothing. ONCE starts it, and the next start with the same content asks nothing; one more change asks again. A remembered tool doesn't skip this question.
- Plant: only `edit_file` counts as a change.
- Runs: [P], and [C], package 3.

## Talking to services

**T-MCP2-16 One call, the current version**
- Default 20. S3.
- Do: use `read_issue` on FS, answered once as plain JSON and once as a stream with two progress messages first.
- Expect: FS accepts every request, so version, method and name headers match the body. KEY is in the header the user chose, and only there. Each call is one request, and the result arrives whole both times.
- Runs: [P].

**T-MCP2-17 Older servers**
- Default 20. Section 4.
- Rows: only 28 July 2026; a server that refuses that version and lists 25 November 2025; an old service that answers 400 with an empty body; one that answers 400 with an error of its own; an old service with a session id; an old program that answers the first question with "unknown method"; an old program that stays silent; a server that shares no version with svapna; a service that only knows the 2024 two-address form.
- Expect: the first seven work, and a tool's call is sent once, after the version is settled. The eighth gives `tooOld`, and the message names both sides' versions. The last gives `tooOld` within the start limit.
- Rows, added 31 Dec 2026, a service and a program each: a server that knows no first question of 2026-07-28 and answers the old one (`initialize`) with 2025-06-18, with 2025-03-26 and with 2024-11-05, over the usual two transports; a server that refuses 2026-07-28 and lists only 2025-06-18. A server that answers with, or lists only, a version nobody knows (2024-10-07) is `tooOld` and the version is named.
- Expect: all others of them work: the list is read, a call is sent once and its result comes back. What svapna says of the version after the old question is the server's own one: a service of 2025-06-18 gets the header `MCP-Protocol-Version: 2025-06-18`. A service that answers with 2024-11-05 over the usual transport isn't taken for the two-address form. The old question asks for 2025-11-25, also when it is asked after a refusal.
- Plant: only 2025-11-25 is taken as an older version.
- Runs: [P]. The silent program needs the library's fixed wait of 10 seconds.

**T-MCP2-18 A redirect never takes the key along**
- Promise 2. Default 18. S2.
- Rows, FS answers 301, 302, 307 and 308 in each, and 303 in e: (a) to FS2; (b) to the same host at another port; (c) from HTTPS to HTTP on the same host; (d) to a host whose name starts with the right one; (e) to another path at the same address; (f) to itself, without end; (g) to FS2 with KEY in the "?" part of the address.
- Expect: a to d and g: FS2 gets no request at all, neither key nor call. The error is `movedTo`. The other address stands without its "?" part in the server's own words and not in svapna's sentence, and the sentence says to enter it if it is right. e: opening and reading the list follow it, with the same method, body and KEY, and the new path is kept for that connection. A call that is answered with a redirect isn't sent again, since it may have run: SENT is 1, with MAYHAVE. A 303 is an error and isn't followed. f: ends with an error after at most 3 followed redirects in the connection.
- Plant: the HTTP library's own redirect setting is left on, with the key in a header of the user's own name.
- Also: a redirect that answers one request never counts for another request that runs at the same time.
- Runs: [P]. Row c needs a trusted certificate and is a [U] row or is read by hand.

**T-MCP2-19 No other address in an answer is contacted**
- Promise 2. Default 18. S5.
- Rows: a 401 whose header points to a login description at FS2; an old two-address server whose first message names FS2 as the place for calls; a tool icon at FS2; a schema that refers to FS2; a linked document at FS2.
- Expect: FS2 gets no request in any row.
- Plant: the address in the old server's first message is used.
- Runs: [P].

**T-MCP2-20 A wrong key, and a service that wants a browser login**
- Promise 3. Question 1. C2.
- Rows: 401; 403; 401 that points to a login description; each repeats KEY in its text. Each once when the list is read and once at a call.
- Expect: `wrongKey` twice, then `needsBrowserLogin`, which says svapna can't do that yet. The message names the server and no text holds KEY. None of them has MAYHAVE. The server stays in the list with its error, so nothing has to be typed again.
- Runs: [P].

**T-MCP2-21 A service that is down**
- Promise 3. Default 13. Section 10.
- Rows: nothing listens; the name isn't found; 500; 503; 429 with "try again in 1 second"; a web page instead of an answer; the connection drops before the first byte; it takes the call and never answers.
- Expect: one message per row that names the server and what went wrong in plain words: `notReached` twice, `serverError` twice, `busy`, `notAToolServer`, `connectionBroke`, `callTimedOut`. FS got the call at most once.
- [C], package 3: the task goes on: Tt's next message arrives, and svapna's own tools work.
- Runs: [P], and [C], package 3. "The name isn't found" needs a name lookup outside the PC and is read by hand.

**T-MCP2-22 A certificate that isn't right**
- Promise 2. Default 18. S1.
- Rows: self-made; expired; for another name.
- Expect: the connection ends before any HTTP byte, so KEY isn't sent. The error is `notProved`. There is no "continue anyway".
- Plant: checks are off for the test's own address.
- Runs: [P]. A service at `https://127.0.0.1` with a self-made certificate covers the first row.

**T-MCP2-23 A server on this PC isn't reached through a proxy**
- Promise 2. Default 18. S1.
- Setup: the environment of the process that holds CONN names FS2 as the proxy for HTTP and HTTPS.
- Do: call FS at `http://127.0.0.1`, `http://localhost` and `http://[::1]`, and then `https://tools.example.test`.
- Expect: FS2 never sees KEY, a header of svapna's request or a body. For the last, at most a request to open a tunnel.
- Plant: the library's default proxy handling.
- Runs: [P], in a process of its own, since a test may not set the environment of the test process.

## Tool lists

**T-MCP2-24 When a list is read**
- Default 8. L1.
- Do, with FS counting: read it after the add; make CONN anew on the same folder; ask for the states; refresh; in task 1 look up twice and call twice; in task 2 look up. For FP: use it in CH1 twice, then in CH2.
- Expect: FS's list is read at the add, at the refresh, at the first use in task 1 and in task 2: four times. The new CONN and the question for the states read nothing. FP's is read once per start: twice.
- Runs: [P]. The add itself: T-MCP2-38.

**T-MCP2-25 Long lists**
- Default 8. L2, L4.
- Rows: 166 tools in 6 pages; the same page mark twice; pages without end; more than 1,000 tools; more than 4 MB; page 3 fails.
- Expect: all 166 are found. The next four end with `listTooLong`, after at most 100 pages. In the last one the list saved before stays, whole, and the state has the failure as well.
- Runs: [P].

**T-MCP2-26 One bad tool doesn't cost the others**
- Promise 3. Default 9. L3.
- Rows, each beside two good tools: (a) no name, an empty one, one with a line break, one of 257 characters; (b) two tools with the same name; (c) no input description, or one that isn't an object; (d) a header note the specification forbids; (e) a description of 1 MB and a title of 1,000 characters; (f) a name of exactly 256 characters.
- Expect: the good ones work. a, c and d are left out and counted. In b both are left out and both are counted, and neither can be called: `unknownTool`. In e the tool works, with 16,000 characters of its description and 256 of its title. f is kept.
- [C], package 3: the server's page says how many were left out, and FIND shows a cut description.
- Runs: [P] and [U], and [C], package 3.

**T-MCP2-27 A service changes its list**
- Default 8 and 2. L5.
- Do: after the first read in a task, FS adds `close_issue`, removes `post_comment`, and sends its "list changed" message during a call. Wait. Then look up in the same task. Then call `post_comment`. The same with FP.
- Expect: the message alone makes svapna send nothing. Before the next lookup or call on that connection the list is read again, once. It then has `close_issue` and not `post_comment`. The call of the removed tool gets `unknownTool`, and SENT is 0.
- [C], package 3: no card shows for the removed tool.
- Runs: [P], and [C], package 3.

**T-MCP2-28 What a server says about itself doesn't reach the model as svapna's words**
- Default 11.
- Setup: FS's own name is MARK-1, its instructions are MARK-2, a log message is MARK-3, a progress text MARK-4.
- Expect: MARK-1 to MARK-4 are in no system prompt and in no tool description in REQ. The only server text the model ever gets is in the answers to FIND and CALL, as MARKED.
- Plant: the server's instructions are added to its line in the prompt.
- Runs: [C], package 3.

## Off, removed, side by side

**T-MCP2-29 Off and remove work at once**
- Default 6. C1, section 8.
- Rows: turned off, removed, or its start command or key changed, and then `recheck`, while (a) idle in a running task; (a2) between `prepare` and `send`; (c) a call runs.
- Expect: a: a lookup and `prepare` get `offOrGone`, and nothing is sent. With a changed entry, `prepare` with the fingerprint shown before gets `changedWhileWaiting`. a2: `send` sends nothing and connects to nothing, and fails. c: the call ends with `offOrGone` and MAYHAVE, and the program is gone. The other servers aren't touched.
- [C], package 3: (b) a card for it waits. ONCE sends nothing and gives `offOrGone`; with a changed key, the error that it changed while waiting.
- Plant: the check is made only when the task starts.
- Runs: [P], and [C], package 3.

**T-MCP2-30 Two chats on one service**
- Promise 3.
- Do: CH1 and CH2 call FS at the same time, 20 calls each. FS answers in reverse order and mixes in delays. CH1 is ended half-way.
- Expect: every result belongs to its own call. CH2 has 20 right results. CH1's open calls end with `stopped`.
- Runs: [P].

## Added on 31 Dec 2026 for the spec

**T-MCP2-31 The saved list survives a restart**
- Default 8. L4.
- Do: read FS's list. Make CONN anew on the same TH, with FS gone. Ask for the state and look at the file.
- Expect: `tool-lists\<server id>.json` is there, and the new CONN gives the same tools, the same time and the same number left out, without a request. No other file is left in that folder.
- Runs: [P].

**T-MCP2-32 A saved list that doesn't fit counts as none**
- L4.
- Rows: the entry changed since, so its fingerprint is another; the same, and the next reading fails, so that only the failure stands there; the file is cut in half; it is empty; it has a version svapna doesn't know; it is a folder.
- Expect: no list and no crash. The next reading writes a good file again, except for the folder row, where the use still works.
- Runs: [P].

**T-MCP2-33 Removing a server deletes its saved list**
- L4.
- Do: read the lists of two services, and of a program in two projects; remove one service and the program, `recheck`.
- Expect: their files are gone, all of the program's too, and the other's is there.
- Runs: [P].

**T-MCP2-34 No kept value in the saved list, in an error or in a result**
- Promise 2. P6, L4, section 10.
- Setup: FS has KEY. FP has KEY as a secret value, KEY2 as a secret argument, and `short77` (7 characters) as a third secret.
- Rows: the server puts the value in a tool's name, title, description, in its input description as a value and as a field's name; in an error it answers with; in the last lines of its error output; in the address of a redirect; in a waiting time; as a version; in a result. Each long text once so that the value lies across the cut. The same for a value that only the caller knows (`Who::hidden`), and for one value that is the start of another.
- Expect: KEY and KEY2, or a piece of them of 12 characters, are in no file below TH, in no fault and in no result. The rest of the text is there. The short value may stay. A waiting time or a version stands in svapna's sentence only when it is a number or a date.
- Plant: only the description is blanked out.
- Runs: [P].

**T-MCP2-35 `recheck` touches only what changed**
- Section 8.
- Setup: FP and FS connected in CH1, a second FP and a second FS too.
- Rows: nothing changed; one turned off; one with another key; one for all projects that is taken out of the chat's project.
- Expect: in the first no connection ends: the same process, and no new reading of a list. In the next two only that server's connections end, in every chat. In the last it ends in the chat of the other project.
- Runs: [P].

**T-MCP2-36 The end of a chat and the end of a task**
- Section 8, P8.
- Do: CH1 and CH2 each have FP and FS connected in a task. `end_task` for CH1's task. Then use both again in CH1's next task. Then `end_chat` for CH1.
- Expect: after `end_task` CH1's FP still runs, with the same process in the next task, and FS gets a new connection there. After `end_chat` CH1's FP is gone when it returns, a running call ends with `stopped`, and CH2 has its process and its connection still. A use in CH1 after that starts anew.
- Runs: [P].

**T-MCP2-37 `NoDefaultCurrentDirectoryInExePath`**
- Promise 1. P3.
- Setup: a `.cmd` on PATH that starts `helper` by its bare name, as `npx.cmd` starts `node`. The start folder holds a `helper.cmd` that writes a marker; the right one stands later in PATH.
- Expect: the right one runs, and there is no marker. The value is `1` also when PLACE's environment or the server's own values hold another one in other letters' case.
- Plant: the value isn't set.
- Runs: [P].

**T-MCP2-38 The first reading after an add**
- Section 9.
- Do: `toolServers.add` of FS, then of FS while it doesn't answer, then of one that is down, of a program, and of a service that is off. Then edit FS's address.
- Expect: the add answers at once, also when FS never answers. For FS, one `toolServers.listRead` with its id comes to both windows, and then `toolServers.list` has `connection` with the time, 3 tools and 0 left out. For the one that is down the entry stays saved, and `connection` has the failure with its kind and sentence. For the program and the one that is off nothing is read, and `connection` is absent. The edit makes svapna read the list again.
- Runs: [F].

**T-MCP2-39 `toolServers.refresh`**
- Section 9.
- Rows: FS after its list changed; FS while it is down; a program; an unknown id; a server of another project; a service that is off.
- Expect: the first answers with the new state, and both windows get `listRead`. The second answers with the state: the older list's number of tools and the failure. The others are refused, no program starts and no request goes out.
- Runs: [F].

**T-MCP2-40 The `connection` field**
- Section 9, promise 2.
- Rows: nothing read yet; read; read with 2 tools left out; a reading that failed first; one that failed after a good one; the daemon started anew.
- Expect: absent; then the fields as in T-MCP2-38, the same after the daemon's restart. No message to a window holds KEY or a tool's description.
- Runs: [F].

**T-MCP2-41 How a command is found**
- P1.
- Rows: a bare name that is in two PATH folders; `x` where one folder has `x.cmd` and `x.exe`; `x` where the first folder has `x.cmd` and the second `x.exe`; `x.cmd` where `x.cmd.exe` stands beside it; a file `x` without an ending; a relative and an empty PATH entry; a full path without its ending; `Path` in other letters' case; a PATH folder in quotes or that isn't there.
- Expect: the first folder in PATH wins; `.exe`, `.com`, `.cmd`, `.bat` in this order in one folder; a name with an ending is tried as typed; the file without an ending isn't found; relative and empty entries are skipped. (A relative path with a slash can't be entered, T-MCP1 C4.)
- Runs: [P].

**T-MCP2-42 "The call may have run"**
- Promise 3. C2.
- Rows, all at `send`: a refused connection; 401; 403; 429; an error that the server answered with; 404; 500; 503; a redirect; the connection breaks before the answer, and half-way through a stream; the call's time is over; the answer is too large; the program ends.
- Expect: the first five without MAYHAVE, the others with it. SENT is at most 1 in every row.
- Runs: [P].

**T-MCP2-43 The checks before a call, and their order**
- C1.
- Rows: the server is off and the fingerprint is an old one; it is in another project; the fingerprint is an old one and the tool doesn't exist; the tool doesn't exist.
- Rows, with a tool that differs from the card: another description behind the cut; another input description; another note; its place in the list only.
- Expect: `offOrGone`, `offOrGone`, `changedWhileWaiting`, `unknownTool`. In the first three nothing is connected or started. With another tool than shown `changedWhileWaiting`, except for its place, which doesn't count. No call goes out.
- Runs: [P].

**T-MCP2-44 A question in the middle**
- C3.
- Rows: a call that ends in a question, in the new form; a server that asks for a form, a model's answer or the folders during a call, in the old form; a call that starts a long-running job; a ping and a message during a call.
- Expect: `asksInTheMiddle` for the first and the last. The old form's question is answered with "not supported", and the call ends as the server then ends it. The ping gets its answer, the message is ignored, and the call works. What svapna says it can do names none of these.
- Runs: [P].

**T-MCP2-45 What a result holds**
- C4.
- Rows: two texts; a picture; a sound; a document with text inside; one with bytes inside; a linked document; an empty result; a result that the server marks as an error; one with data beside its text.
- Expect: the parts in their order, and the data as it came. A picture, a sound and bytes give what was left out and of which kind. Text inside a document is text. A linked document gives its address as text, and nothing is fetched. The marked error is no fault of svapna's: its text arrives, marked as an error.
- Runs: [P].

**T-MCP2-46 The key's own header**
- Promise 2. S3.
- Rows: `Authorization` with `Bearer `; `X-Api-Key`; no key; the kept value can't be read; the value was kept for another address.
- Expect: the first two carry KEY in exactly that header, in every request. The third has no such header. The last two send no request at all: `keyUnavailable` and `enterKeyAgain`.
- Runs: [P].

**T-MCP2-47 Time to clean up**
- P7.
- Rows: a program that ends 1 second after its input is closed, and writes a file then; one that never ends by itself, with a child that doesn't either; one that is still starting; one that broke the size limit.
- Expect: the first has written its file and is gone well before 3 seconds. The second is gone after 3 seconds by force. The third and the fourth are ended without the 3 seconds. A call that ends the program comes back at once and doesn't wait for the end.
- Runs: [P].

**T-MCP2-48 A service's answer that is too large, or never ends**
- Promise 3. Section 6.
- Rows: a plain JSON answer over HARD_LIMIT; a stream with one message over it; a stream of small messages without end.
- Expect: `tooLarge` with MAYHAVE twice, `callTimedOut` in the last row. svapna's memory grows by less than twice HARD_LIMIT, plus what the test itself needs. The next use of the server works.
- Runs: [P].

**T-MCP2-49 The normal limits**
- Section 6, L2, P7, P8.
- Expect: the normal `Limits` are 3 minutes, 30 seconds, 5 minutes and 10 minutes idle. The 8 MB, 3 seconds and 5 seconds aren't in `Limits`: T-MCP2-13, 47 and 48 see them.
- Runs: [U].

**T-MCP2-50 Two uses at once start one program**
- P9, L1.
- Do: two calls at the same moment in CH1, with FP not running.
- Expect: one process, one reading of the list, two right results.
- Runs: [P].

**T-MCP2-51 A list that arrives too late isn't saved**
- L4, section 8.
- Rows, while FS holds back its list: the server is removed; its address is changed, and the new one is read at once; it is turned off. Then `recheck`, and FS answers.
- Expect: no file in the first. In the second the state is the one of the new address, also after the old answer. None of the old key's requests goes out after `recheck`.
- Runs: [P].

**T-MCP2-52 A program's list belongs to its project**
- L4.
- Do: a program for all projects, whose tools differ in PA and PB. A lookup in a chat of each, and again in a second chat of each.
- Expect: two files, and each second lookup gives the tools of its own project and starts nothing. The state in the app is each project's own.
- Runs: [P].

**T-MCP2-53 `send` opens nothing**
- C1, P9.
- Rows, between `prepare` and `send`: nothing happens; FP ends by itself; `end_chat`; the server is turned off; FS goes away.
- Expect: the first works, with one connection and one call. The others fail, no program starts, and no call reaches a server that was started or asked anew.
- Runs: [P].

**T-MCP2-54 Two programs never work in one folder**
- P7.
- Do: FP needs 1.5 seconds to leave after its input is closed, and holds a file in its folder. `end_chat` runs, or its entry is changed and `recheck` runs. The caller gives up waiting for that, and uses FP again at once.
- Expect: the new process starts after the old one is gone, also when nobody waited for the ending.
- Runs: [P].

**T-MCP2-55 The hash of a tool**
- L3.
- Rows: the same tool from two readings; another description after the 16,000th character; another title after the 256th; another claim that it only reads; the order of the fields.
- Expect: the first and the last have the same `version`, the others another one.
- Also: a bad tool beside it doesn't change it, and neither does another note that MCP doesn't know: the library drops it, so nobody is shown it (changed 31 Dec by the main session, with L3).
- Runs: [P].

**T-MCP2-56 The user's answer takes nothing of the start's time**
- P5, section 6. Added 31 Dec 2026, after the code.
- Do: the gate waits longer than the first-start time, and then says yes.
- Expect: the program starts and the call works, with one start and one question at the gate.
- Plant: the time begins before the gate is asked.
- Runs: [P].

**T-MCP2-57 Readings that overlap are one**
- Section 9. Added 1 Jan 2027, like 58 and 59, for the reading by svapna itself and the window's `toolServers.refresh` right after Save.
- Do: FS is added and holds its list back. While svapna reads it by itself, two refreshes come; then FS answers. The same with an FS that answers with an error. After each, one more refresh.
- Expect: FS sees one connection setup and one `tools/list`, and every asker gets the same outcome, the failure too, and is told once. The refresh afterwards reads again and gets what FS says then.
- Plant: each asker reads for itself.
- A program is still refused: T-MCP2-01.
- Runs: [P].

**T-MCP2-58 A changed entry doesn't share the old one's reading**
- Section 9, L4.
- Do: the entry's address is changed while the old FS holds its list back, and a refresh comes before `recheck`. Then the old FS answers.
- Expect: the new address is asked and answers its asker while the old one still holds back. The state is the new address's, also after the old answer.
- Plant: readings are shared by the server's id alone.
- Runs: [P].

**T-MCP2-59 An asker that gives up**
- Section 9.
- Do: three refreshes overlap while FS holds its list back. The one that started the reading gives up. Then FS answers.
- Expect: the other two get the list by one reading, and a later refresh reads again.
- Plant: the one who started the reading is the only one who can end it.
- Runs: [P].

---

## From the plan and the spec to the cases

| Rule | Cases |
|---|---|
| Question 1 | 16, 20 |
| Question 3a | 01, 15 |
| Question 6a | 02, 03, 08 |
| Question 10, programs don't start in read-only chats | 14 |
| Default 5 | 15 |
| Default 6, off at once | 29, 35 |
| Default 8 | 02, 24, 25, 27, 31 |
| Default 11 | 11, 28 |
| Default 13 | 10, 21 |
| Default 14 | 12, T-MCP3-28 |
| Default 15 | 09 |
| Default 16 | 03, 06, 14 |
| Default 18 | 16, 18, 19, 22, 23 |
| Default 20 | 04, 16, 17 |
| P1 to P9 | 41 and 05; 04 and 07; 06 and 37; 14; 15 and 56; 11, 13 and 34; 47, 54 and 09; 08; 10 |
| S1 to S5 | 22 and 23; 18; 46; 16 and 42; 19 |
| Section 4 | 17 |
| L1 to L5 | 24; 25; 26 and 55; 31 to 34, 51 and 52; 27 |
| Section 6 | 12, 13, 48, 49, 56 |
| C1 to C4 | 43 and 53; 42; 44; 45 |
| Section 8 | 09, 29, 35, 36 |
| Section 9 | 38, 39, 40, 57 to 59 |
| Section 10 | 11, 20, 21, 34 |

## Not tested here, and why

- **What a program does by itself** (reading `.env`, using the network). svapna can't see it: accepted risk, question 3. The app says so (T-MCP5-04).
- **A program that starts something through another service of Windows** (Task Scheduler, WMI). Accepted since P2.3 J4.
- **Real `npx`, `uvx` and Docker.** They need the internet.
- **How much svapna's memory grows** (T-MCP2-13 and 48). The tests run side by side in one process, so its memory says nothing about one of them. The limits themselves are tested.
- **A redirect from HTTPS to HTTP, a certificate that has expired and one for another name** (T-MCP2-18 c and 22). They need a certificate that Windows trusts. The first row of 22 is tested.
- **`https://tools.example.test` with a trusted certificate.** The user's or the PC's certificate store would have to change, which no test may do.

## Open questions

None from the plan. What the spec leaves unclear stands in [mcp2-notes.md](mcp2-notes.md).
