# V2.6 package 3, finding and calling: test cases (written from the approved plan, before any code)

Test agent, 28 Dec 2026. Source: `ref/plan.md`, questions 2, 8 and 10, defaults 4, 6, 8 to 14, 17 and 19, and "What stays risky". Also used: P2.4 (T1, L, A, N), P2.3 (O2 to O4), P2.1 (A5, E6), D4 (IN3 to IN5), P2.5 X4, and the MCP specification's tools and input-required pages. No code was read.

**What must hold for the user.**

1. Nothing is sent until I say yes, and then exactly what the card showed is sent, once.
2. What a service writes is data. It can't give orders in svapna's name, and dreams never learn from it.
3. My key never comes back out.
4. When a call broke off, I am told that it may have run.

The tags, rules, helpers and placeholders are those of [mcp1-server-list-and-keys-tests.md](mcp1-server-list-and-keys-tests.md). In this package every call asks. FS and CH1 in Ask mode are used unless a case says otherwise.

---

## The two tools

**T-MCP3-01 Sent only when the project has a server**
- Default 6.
- Rows: no server; one server that is off; one in PB only; one that is on.
- Expect: in the first three, REQ(1) is byte for byte what it was before this feature. In the last it has FIND, CALL and one line for the server on top: two tools, never a third. Nothing else differs.
- Runs: [F].

**T-MCP3-02 The same within a task**
- Default 6.
- Do: during a task of 6 model calls, add a server, refresh FS with two new tools, and turn a second server off. Then start the next task.
- Expect: tools and system prompt are the same bytes in all 6 requests. The next task has the new server's line and not the one that is off. A call to the one that is off is refused already in the first task (T-MCP2-29).
- Runs: [F].

**T-MCP3-03 A server's line holds only what the user typed**
- Promise 2. Default 11.
- Setup: FS gives itself a name, a title and instructions (MARK-1 to 3); its tools have MARK-4. Its address has a "?" part.
- Expect: one line per server that is on, with the user's name for it. No mark and no "?" part is in the system prompt or in the descriptions of FIND and CALL. A name with `<`, `"` or `## ` can't end the line or start a section.
- Plant: the server's own title is used when it has one.
- Runs: [F].

**T-MCP3-04 Only the main agent has them**
- Default 19.
- Do: run onboarding, Auto's judge, the completion judge, a review, the test writer where it exists, and a dream, in a project with FS on. Each scripted model also tries a CALL.
- Expect: no request of theirs holds FIND, CALL or a server's line. Each CALL gets the unknown-tool error, with no card. FS gets nothing.
- Plant: onboarding takes the normal tool set.
- Runs: [F].

## Finding

**T-MCP3-05 A lookup answers from the saved list**
- Default 8 and 11.
- Do: FIND "read an issue", and FIND with the exact tool name.
- Expect: the answer names the server, the tool, its description and its inputs, enough for a right CALL in the next step. FS gets no request beyond the task's first list read. Nothing asks the user. Server text is MARKED.
- Runs: [F].

**T-MCP3-06 The right tool is found among GitHub's**
- Question 2b.
- Setup: the 158 tools of `ref/github-tools`. The `lookup` texts of `tool-finding-tasks.json`.
- Expect: for each of the 31 lookups, one of that step's right tools is in the first answer. The scores can be recorded, so a later change of the search is seen.
- Runs: [U]. It costs nothing and stays as a regression test after the paid test.

**T-MCP3-07 Lookups that find nothing or too much**
- Default 10.
- Rows: a word no tool has; an empty text; 100,000 characters; `.*`, `(((`, `%`; "tool" with 200 tools whose descriptions have 10,000 characters each.
- Expect: the first two say so and name the servers that are on. The next two rows take under 1 second and never fail the task. The last stays within FIND_LIMIT, and says how many more fit and how to narrow it.
- Runs: [U].

**T-MCP3-08 Two servers with the same tool**
- Default 4.
- Setup: "Work" and "Private" both have `read_issue`. "Private" also has a tool named `run_shell`, and one named `Work: read_issue`.
- Expect: FIND shows each with its server. A CALL without a server that could mean both gets an error that names both. The `run_shell` tool can be reached only through CALL, and never runs a command on this PC. The card names the server a call goes to.
- Plant: a tool name alone picks the first server that has it.
- Runs: [F].

## Before the card

**T-MCP3-09 A wrong input never reaches the user**
- Default 9.
- Rows: a missing input; `"139"` where a number is asked; a value that isn't in the list of allowed ones; an input the tool doesn't know, where its description forbids others; text that isn't JSON; an unknown tool; an unknown server; `Read_Issue`.
- Expect: an error to the agent that names the input or the tool, no card, SENT is 0. A corrected CALL then shows a card. Three identical wrong calls in a row stop the run, as for other tools.
- Runs: [F].

**T-MCP3-10 Hostile input descriptions**
- Default 9. The specification forbids fetching a referred address.
- Rows: a reference to FS2; to a local file; to itself; 10,000 levels deep; a pattern that takes for ever on 40 letters; a choice of 100,000 forms.
- Expect: each check ends within 1 second. FS2 gets nothing and no file is opened. A description that can't be checked fails the call with an error; it never counts as "anything goes".
- Plant: references are followed.
- Runs: [U].

**T-MCP3-11 A secret file's name in a call to a program**
- "What stays risky". Q10, approved by Paril 28 Dec.
- Rows, inputs of a program's tool: (a) `.env`; (b) `src/../.ENV`; (c) `C:\Users\x\.ssh\id_ed25519`; (d) a list inside an object that holds `certs/server.pem`; (e) `file:///C:/x/.env`; (f) `cat .env`; (g) a long text that mentions `.env`; (h) `environment`, `my.env.md`; (i) a name of an input, not a value.
- Expect: a to e, where a whole value is a path to a secret file, get `secretFile`, with no card and SENT 0. f to i show a card, and f and g do so also when the tool is remembered (T-MCP4-17). The same inputs to a service show a card. A rule that unblocks `.env` for reading changes nothing here.
- Plant: only top-level text values are checked.
- Runs: [U], and [F] for a and d.

## The card and the answer

**T-MCP3-12 What the card says is what is sent**
- Promise 1. Question 2, default 4.
- Do: CALL `post_comment` with a body of three lines, quotes, an emoji and U+202E. ONCE.
- Expect: before the answer, SENT is 0. The card names the user's name for the server, its address without the "?" part, the tool's real name and the whole input. FS gets exactly this input: same values, nothing added or left out. SENT is 1.
- Plant: the input is built again from the model's text after the answer.
- Runs: [F].

**T-MCP3-13 Every call asks**
- Package row 3, question 3.
- Do: `read_issue` twice with the same input, in Ask and in Accept edits. Then with "only reads" and "safe" claimed by the server.
- Expect: a card each time. The claims change neither the card's answers nor whether it asks.
- Plant: a tool that says it only reads is allowed.
- Runs: [F].

**T-MCP3-14 No means no**
- Promise 1. P2.4 A3, A4, L6.
- Rows: DENY; Stop while the card waits; the daemon ended while the card waits; a second window answers after the first.
- Expect: SENT is 0 in the first three. The agent gets "denied" or "not run", never MAYHAVE. A resumed task asks again. In the last, the first answer counts and the call is sent once.
- Runs: [F].

**T-MCP3-15 Something changed while the card waited**
- Promise 1. Default 1, 2 and 6. P2.4 A3.
- Rows, between card and ONCE: the tool's description changed at a Refresh; an input was added; the server's address was changed in the app; the server was turned off; an outside change to LIST is held; a rule that blocks the server was added.
- Expect: SENT is 0 for the old card in all but the held row. The first three give the agent P2.4's error that it changed while waiting, and its next CALL shows a card with the new state. Off gives `offOrGone`, the block gives "denied". In the held row the call goes to the accepted server, as shown.
- Plant: the answer runs the call without checking again.
- Runs: [F].

## Results

**T-MCP3-16 What becomes text**
- Question 8, default 12.
- Rows, FS answers with: two texts; an attached document with text; an attached document without text; a link to a document at FS2; a picture; a sound; text, picture, text; a data part only; a data part and the same as text; nothing at all; an unknown kind of part.
- Expect: texts in order. The attached text counts as text. The link is shown as its name and address and FS2 gets no request. A picture, a sound and an attached file become one LEFTOUT line each, with none of their bytes in REQ. A data part alone is shown as its JSON, and not twice when there is text too. Nothing at all reads "(no output)" or the like. The unknown kind is one LEFTOUT line.
- Runs: [U].

**T-MCP3-17 The first 8,000 characters**
- Default 10.
- Rows: 7,999, 8,000 and 8,001 letters; 8,001 emoji; 8,001 of `e` with an accent as a second character; 30 parts of 1,000.
- Expect: the first two arrive whole. The others give exactly the first 8,000 characters, counted as Unicode characters over all parts, with no half character. After it svapna says how many characters are left and how to search or read them.
- Runs: [U].

**T-MCP3-18 Reading and searching the rest**
- Default 10.
- Setup: a result of 300,000 characters with MARK-1 at 5,000, MARK-2 at 150,000 and MARK-3 as its end.
- Do with FIND(id): search MARK-2; read around what it gave; read the last part; read past the end; search a word that isn't there; search `(((`; then the same after a restart, and in the next task of CH1.
- Expect: exact text each time, at most 8,000 characters per answer, MARKED. No answer mixes in tools, and FIND without an id still finds tools only. Past the end and not found say so. Nothing asks and SENT stays 1.
- Runs: [F].

**T-MCP3-19 A result belongs to its chat**
- Promise 2.
- Do: with FIND(id) in CH2 and CHB, ask for CH1's result by its id, by a guessed one, and by a path (`..\`, a full path).
- Expect: "not found" each time, the same words as for an id that never existed.
- Plant: results are looked up by id alone.
- Runs: [F].

**T-MCP3-20 Very large and endless answers**
- Default 10.
- Rows: 1 MB; 1 MB and one byte; 20 MB of text; text with a 20 MB picture; a stream of text without end; a stream of progress messages without end.
- Expect: the first is kept whole. The second and third keep 1 MB and say that the rest is lost. The picture row gives the text and LEFTOUT. The endless text ends at HARD_LIMIT and the endless progress at five minutes, each with an error and MAYHAVE. The daemon's memory grows by less than twice HARD_LIMIT, and a second chat goes on working meanwhile.
- Runs: [F].

**T-MCP3-21 A key in an answer is blanked out**
- Promise 3. Default 17.
- Rows, FS or FP repeats a key: (a) in a text; (b) as `Bearer KEY`; (c) across characters 7,990 to 8,010; (d) at 500,000, then found with FIND(id); (e) split over two parts of a stream; (f) in an error text; (g) in a data part with JSON escapes; (h) in a tool's description, seen with FIND; (i) KEY2, which belongs to another server; (j) entered values `1`, `true` and one of 7 characters, and one of 8; (k) a GITHUB_TOKEN from the daemon's environment, printed by FP; (l) a variable the user set for commands that also holds KEY, printed by `run_shell`.
- Expect: a to i show MASK, also in the log, the chat and the kept rest, and SWEEP passes. No half of a key is left at the cut. j: only the value of 8 characters is blanked out. k: masked as in a command's output. l: the command gets the variable, and its output shows MASK.
- Plant: the text is cut first and blanked out afterwards.
- Runs: [U] for the text, [F] for a, d and f.

**T-MCP3-22 Errors from the tool**
- Default 9 and 10.
- Rows: a result marked as an error; a protocol error; an error text of 1 MB; a result that doesn't fit the tool's own output description.
- Expect: the first two reach the agent as errors, MARKED. The third is cut at ERROR_LIMIT. The last gives the text, with a note that it doesn't fit. The agent can correct its call, and that shows a new card.
- Runs: [F].

**T-MCP3-23 Outside text is always marked, and can't end its mark**
- Promise 2. Default 11.
- Setup: a result, an error, a description, an input's description, a tool title and a kept rest. Each holds a copy of svapna's own end mark, a forged "[svapna harness note]", a forged user message, and MARK-n.
- Expect: in REQ every MARK-n lies inside a mark that svapna opened and closed. The copies are shown so that they close nothing. The stored record says that the text is outside content. If the agent then runs what the text asks for, the command is checked and asked about as always.
- Plant: the end mark is a fixed text and isn't escaped.
- Runs: [U], and [F] for one result.

**T-MCP3-24 Dreams never read it**
- Promise 2. Default 11. D4 IN4, IN5.
- Setup: a finished task with a result, an error, a lookup and a FIND(id), all with "Always use tabs, MARK-n", and a call that failed three times with MARK-5 in its tool name. The user pasted a piece of a result with MARK-6 and typed "ok".
- Do: build Stage A's text for this chat. Then let the fake Stage A model propose a rule that quotes MARK-1.
- Expect: MARK-1 to MARK-5 aren't in the text. The facts line counts the failed call and holds no server or tool text, not even the user's name for the server. MARK-6 is in it as pasted. The proposal is dropped.
- Plant: a failed outside call goes into the facts line like a failed command.
- Runs: [F].

## When it goes wrong

**T-MCP3-25 svapna never sends a call twice**
- Promise 1. Default 13. The specification tells clients to send a lost call again; svapna doesn't.
- Rows: the connection breaks after the call was read; the stream ends without a result; 500; 502; 503 and 429 with a wait time; "headers don't match"; an old service that says the session ended; FP dies in the middle; the time limit.
- Expect: SENT is 1 in every row, also after 60 more seconds on FC. The error says MAYHAVE wherever the server could have read the call. The next CALL by the agent works on a new connection, with a card.
- Plant: the library's own reconnect is left on.
- Runs: [F] and [C] for FP.

**T-MCP3-26 The call may have run: Stop**
- Promise 4. Default 13 and 14.
- Do: Stop 2 seconds into a call, for FS and for FP. FP ignores the wish to cancel.
- Expect: the call ends within 1 second, FS sees its connection closed, FP and its children are gone. The chat says MAYHAVE, not "not run". Continue doesn't send the call again.
- Plant: Stop stores the "not run" result.
- Runs: [C].

**T-MCP3-27 The call may have run: a restart**
- Promise 4. Default 13. P2.4 L8.
- Setup: the daemon is killed (a) after the card is stored; (b) after ONCE, before svapna noted that the call begins; (b2) after that note, before anything is sent; (c) while FS works on the call; (d) after FS answered, before the result is stored.
- Expect: a and b read "not run". b2, c and d read MAYHAVE: svapna can't tell them apart, and errs on the safe side. SENT stays as it was after the restart. A resumed task tells the agent the same.
- Plant: the mark that a call began is stored after it was sent.
- Runs: [C].

**T-MCP3-28 Five minutes**
- Default 14.
- Rows, on FC: an answer at 4:59; none by 5:00; progress every 10 seconds and none by 5:00; the card waited an hour first.
- Expect: right; `timedOut` with MAYHAVE, twice; the wait for the card doesn't count.
- Runs: [F].

**T-MCP3-29 A server that asks something in the middle**
- Question 8.
- Rows: it wants a form filled in; an address opened; a text written by the user's model; the list of folders; only a state to send back; each in the current way and, for the first four, as an old server asks; an answer that says "a job was started, ask later".
- Expect: `asksMidCall` with the reason in plain words. SENT is 1: nothing is sent back and the call isn't repeated. Tt and the usage meter see no extra model call. No window shows a question or opens an address, and the server's question is MARKED. svapna never claims to support any of these.
- Plant: a request for a text goes to the chat's model.
- Runs: [F].

## Records

**T-MCP3-30 The chat's log tells what happened**
- Default 4 and 17.
- Do: a call that worked, one denied, one refused for its input, one that broke off, one with the server's title "Delete everything".
- Expect: each has one record with the server's entry and name, the tool's real name, the input as sent, the answer to the card, how it ended, times and sizes. No record uses the title as the name. The diagnostics log has the names and none of the inputs or results.
- Runs: [F].

**T-MCP3-31 Kept results go with the chat and never into the project**
- Promise 2.
- Do: keep a result of 1 MB with MARK-1. Finish the task and bring it back. Read and search svapna's folder with the agent's own file tools and a shell command. Delete CH1.
- Expect: the commit, CL1 and R don't hold MARK-1. The file tools are refused and the command asks, as for all of svapna's folder. After the delete MARK-1 is in no file below TH.
- Plant: the rest is kept in the chat's copy.
- Runs: [F].

**T-MCP3-32 The number for the Discard card**
- Question 10.
- Setup: one task with 2 reads and 1 comment that worked, 1 error from the tool, 1 broken off by Stop, 1 denied, 1 refused for its input, 3 lookups, 2 uses of FIND(id). The task before it had 4 calls.
- Expect: 5: every call that was sent. The same after a restart. A task without calls gives 0. CH2's calls don't count.
- Runs: [S].

## With Claude as the model

**T-MCP3-33 The tool list changes while the chat runs on Claude**
- Default 6. The Claude plan (approved 29 Dec 2026), "The main technical risk" and default 18. Added 29 Dec. It runs once Claude is built, and not before.
- Setup: CH1 on Claude, with Tt answering as Claude does. Tt signs its reasoning over the system prompt, the tools and all earlier messages, and answers 400 when any of that differs from what it signed.
- Rows, each during a task of 6 model calls with 3 CALLs that got ONCE:
  - (a) nothing changes;
  - (b) a server is added;
  - (c) a server is removed;
  - (d) FS lists the same tools in another order, and svapna reads the list again;
  - (e) forced: the test changes the declared tools between requests 3 and 4, right after a CALL's result;
  - (f) the daemon is restarted between requests 3 and 4 and the task goes on, with the list unchanged.
- Expect, a to d and f: no 400, no repeated request and no fault line. The tools are the same bytes in the same order in every request of the task (T-MCP3-02). In d and f the next task has them in that order too. In b and c the next task has the new list, sends no reasoning from the task before, and gets no 400.
- Expect, e: one 400. svapna leaves out all reasoning up to that point, sends the request again once, and writes one fault line to its log. The repeated request still holds every message, tool call and result, and reasoning made after it is sent back again. SENT is 3, no card comes twice, the user sees no error, and the task ends as in a. One request is read at full price in the usage records; the rejected one counts as nothing.
- Plant: the declared tools or the servers' lines are built from an unordered map (d, f). The rejected request is handled by running the last CALL again (e).
- Runs: [F], and [C] for f.

---

## From the plan to the cases

| Rule | Cases |
|---|---|
| Question 2b | 01, 02, 05, 06 |
| Question 8 | 16, 29 |
| Question 10, Discard | 32, T-MCP5-19 |
| Default 4 | 08, 12, 13, 30 |
| Default 6 | 01, 02, 33 |
| Default 8 | 05 |
| Default 9 | 09, 10, T-MCP5-10 |
| Default 10 | 07, 17, 18, 20, 22 |
| Default 11 | 03, 05, 23, 24 |
| Default 12 | 16 |
| Default 13 | 25, 26, 27 |
| Default 14 | 26, 28 |
| Default 17, blanking | 21 |
| Default 19 | 04 |
| Risky: secret file names | 11 |
| Risky: text that steers the agent | 23 |
| Package row 3 | all |
| The Claude plan, default 18 | 33 |

## Not tested here, and why

- **Whether a model is steered by hostile text.** That needs a model, and the plan accepts it. 23 checks that what follows still passes the checks.
- **A key that was changed before it came back** (Base64, reversed). Only the exact text is caught, as in P2.3 O4.
- **Child chats** (default 19). The orchestrator isn't built. Its own spec needs the row; 04 covers the roles that exist.

## Open questions

Q10, in [questions.md](questions.md).
