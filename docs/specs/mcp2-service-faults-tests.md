# V2.6 package 2, connecting: cases for issues 427, 428 and 429

Test agent, 2 Jan 2027, written from S6, S7 and S8 of [mcp2-connecting.md](mcp2-connecting.md), with S4, C1, C2, L4, L5 and part 6. No product code, test code, history or draft of the fixes was read, and nothing was run. Changed the same night for the coordinator's answers, which stand at the end. Tags, helpers and words are those of [mcp2-connecting-tests.md](mcp2-connecting-tests.md).

More words for these cases:

- **OLD**: an FS that speaks 2025-11-25 and gives out an `Mcp-Session-Id`. **Forget**: OLD drops all its sessions, as after a restart, answers 404 to them from then on, and gives a new id to a new `initialize`.
- **SETUPS**: how many connections were set up at a service, so how many `initialize` it got. A request that only ends an old session isn't counted anywhere.
- **BARE(id)**: a JSON-RPC error with code -32000 and the text MARK-1, whose `id` names no request svapna could have made: null, missing, or a text such as `server-error` or `"999999"`.
- **CONTROL**: the same error with the request's right id. It is `serverSaid` without MAYHAVE, with status 500 too.
- **Held**: a service took the request, told the test so, and answers only when the test says.

**Time, for all cases.** The limits stay at their normal values (30 seconds, 5 minutes), and nothing waits for them. The test waits for signals: a request has arrived, an answer is there. Around each wait the test puts a guard of its own of 10 seconds, which only a fault ever reaches. So "at once" means: before the guard, while the service still holds its stream open or its answer back.

---

**T-MCP2-60 A lost session costs one call, and that call isn't sent again**
- Promise 3. S6, S4, C2, answers 1 to 3. Issue 428.
- Do, in one task: use `read_issue` on OLD. `prepare` `post_comment`; OLD forgets, and from then on refuses the old session as the row says; `send`. Then use `post_comment` again in the same task. In rows e and f OLD forgets nothing and only this one call fails.

| Row | OLD's answer to `send` | Fault | Next use |
|---|---|---|---|
| a | 404 with: nothing; a web page; BARE(null); BARE(`server-error`); an error with the call's right id | `connectionBroke`, MAYHAVE | new connection |
| b | 400 with `{"error":{"code":-32000,"message":"Bad Request: No valid session ID provided"},"id":null}`, as older official TypeScript examples | `serverSaid`, MAYHAVE | new connection |
| c | 400 with that sentence as plain text, as older Python ones; 400 with nothing | `notAToolServer`, MAYHAVE | new connection |
| d | plain JSON BARE(`server-error`) with status 200 and with 500 | `serverSaid`, MAYHAVE | new connection |
| e | 400 with CONTROL | `serverSaid`, no MAYHAVE | the same connection |
| f | plain JSON with code -32603 and a null id, with status 500 and with 400 | `serverSaid`, MAYHAVE | the same connection |

- Expect:
  - `send` ends at once with the row's fault. This `post_comment` reached OLD once, and `send` set up no connection.
  - The next use works in every row. a to d: SETUPS is 2, the new `initialize` carries no session id, the list is read, and the call goes out once, with the new id. The old id is in no call or list request after the refusal. e and f: SETUPS is 1, and the call goes out once with the old id, since the session may still hold something of the user's.
  - Between the two uses the saved reading is as it was: the same tools and the same time, and no failure, since a call isn't a reading.
- Also, in row a: CH2 has a session of its own on a second OLD that forgot nothing. It keeps it: SETUPS there is 1.
- Before the fix: in a to d the second use fails, like every later one of the task. The third and fourth answer of a fail also if S7 is applied before S6: the error would be `serverSaid`. e and f are guards against ending every connection that gives an error.
- Plant: the library's own new start after a lost session is turned on, which sends the call again.
- Runs: [P], in the crate.

**T-MCP2-61 A list that must be read again goes over to the new connection**
- S6, L5, C1, L4. Issue 428.
- Setup: OLD is used once in the task, says "my list changed", and forgets.
- Rows: (a) a lookup; (b) `prepare` and `send` of an unchanged tool; (c) two lookups at the same moment; (d) `prepare` of a tool that the new list no longer has; (e) `prepare` of a tool with another description in the new list; (f) a lookup, and OLD takes no new connection; (g) a lookup, and OLD forgets each new session as soon as it has given it out; (h) as a and b, but OLD refuses the old session with 400, once as in row b of 60 and once as plain text; (i) a lookup, OLD forgets nothing, and answers the second reading with code -32603 and a null id.
- Expect:
  - a, b and h work in the first try, and the caller sees no fault. The old session gets one `tools/list`; then there is one new connection with one reading. In b the call goes out once, with the new id.
  - c: both get the new list. SETUPS is 2 in all, not 3.
  - d: `unknownTool`. e: `changedWhileWaiting`. SENT is 0 in both.
  - f and g: one fault, `serverError` or `notReached` as OLD refuses in f, `connectionBroke` in g, without MAYHAVE. In g SETUPS is 2: svapna tries once and not again and again.
  - i: `serverSaid`. SETUPS stays 1.
- The saved reading: after a to e and h it has the tools of the new list and no failure; the refusal in between is never seen there. After f, g and i it has the older list and the failure.
- Before the fix: a to e and h fail with the refusal, and the reading shows it. i waits for the list's whole limit.
- Plant: the tool's hash is compared with the list from before the new connection (e).
- Runs: [P], in the crate.

**T-MCP2-62 A 404 or 400 that is no lost session changes nothing**
- S6, C2. A guard.
- Rows: (a) a 2025-11-25 service without a session id answers a call with an empty 404; (b) the same from a 2026-07-28 service; (c) such a service answers the second reading of its list with 404; (d) OLD knows its session, but answers 404 to the GET with which svapna listens for messages, since it has no such stream; (e) a service without a session id answers a call with 400 and plain text.
- Expect: a, b and e: the fault and MAYHAVE are the ones of today (T-MCP2-42), SENT is 1, and the next use goes out on the same connection, without a new setup. c: the lookup fails with that fault, and no second connection is tried. d: nothing fails. Two calls work on the one session, and SETUPS is 1.
- It fails when every 404 or 400 is taken for a lost session, d also when the 404 isn't tied to a message that svapna sent.
- Runs: [P], in the crate.

**T-MCP2-63 An error without the request's id ends that request at once**
- Promise 3. S7, C2, answer 3. Issue 429.
- Setup: FS gives out no session id, so an error never ends the connection (60 has those that do).
- Rows, for a call and for a `tools/list`, each:
  - BARE(null), BARE(missing) and BARE(`server-error`), each as plain JSON with status 200, 400 and 500, and as an event in a stream that FS then holds open;
  - BARE(null) in such a stream after two progress messages;
  - an error with the request's own number written as a text, as plain JSON with status 200 and in such a stream;
  - CONTROL, once per status and once in a stream.
- Expect: every row ends at once with CONTROL's kind and sentence, `serverSaid` for a call. MARK-1 stands in the server's own words and not in svapna's sentence. Each request went out once. The next use on the same connection works.
- MAYHAVE, for a call: every BARE row has it, with any status and in a stream, since nothing says that the tool didn't run. CONTROL and the own number as a text don't have it.
- For the list, the saved reading keeps the older list and has the failure, as with CONTROL.
- Two rows more: BARE(null) with KEY in its text, across the cut at 4,000 characters: no piece of KEY is in the fault. And 401, 403 and 429 with BARE(null) as their body: still `wrongKey`, `wrongKey` and `busy`, without MAYHAVE (C2). The last three are a guard.
- Before the fix: the BARE rows wait for the whole limit and end with `callTimedOut`, or with the list's time limit.
- Plant: a BARE error is treated as CONTROL, so MAYHAVE is lost.
- Runs: [P], in the crate.

**T-MCP2-64 The older version is still found when the refusal has no id**
- Section 4, S7. Issue 429.
- Rows, the answer to `server/discover`: 400 with BARE(null), as the official TypeScript server; 400 with BARE(`server-error`), as version 1 of the official Python server; 200 with BARE(null) as JSON; 200 with BARE(missing) in a stream that stays open; 500 with BARE(null); a 400 whose error has no id, says "version not supported" and lists 2025-11-25.
- Expect: in each row svapna asks `initialize` with 2025-11-25 at once, reads the list, and a call goes out once and gives its result. The refusal is in no fault and not in the saved reading.
- And: `initialize` itself is then answered with BARE(null). The reading ends at once with the fault that CONTROL gives there, and svapna doesn't ask a third time.
- Before the fix: the rows with status 200 wait. The rows with 400 are a guard: the new rule mustn't make the refusal the end of the connection.
- Runs: [P], in the crate.

**T-MCP2-65 An error ends only its own request, and a good answer stays good**
- S7. Issue 429.
- Setup for a to f: calls 1 and 2 run at the same time on one connection of OLD, each with a stream of its own, both held.
- Rows:
  - (a) BARE(null) in stream 1, then the result in stream 2.
  - (b) In stream 1 an error with the number of call 2; then the result of call 1 in stream 1 and that of call 2 in stream 2.
  - (c) In stream 1 an error with the number of a request that was answered long ago, and one with the number 999999, which svapna never used; then both results.
  - (d) Call 1 is answered with plain JSON and status 200: an error with the number of call 2. Then the result of call 2.
  - (e) BARE(null) in the stream with which svapna listens for messages, which belongs to no request; then both results.
  - (f) In stream 1 the result of call 1 and right behind it BARE(null). In stream 2 BARE(null) and right behind it the result of call 2. Then a third call.
  - (g) One call, as JSON and as a stream that arrives in small pieces, a result of 2 MB: its text holds `"error"` and a whole JSON-RPC error with `"id":null` at its start, middle and end; its data has a field `error` with `code` and `message`; and the answer's `id` stands behind the result. In the stream a log message comes first, which has no id and holds an `error` in its data.
- Expect:
  - a: call 1 fails with MAYHAVE, call 2 has its result.
  - b, c and e: both have their results. svapna ignores an error in a stream that names another number (changed on 2 Jan: the library ends a stream at any error, so the stream's own call would lose its result).
  - d: call 1 fails at once with MAYHAVE, call 2 has its result.
  - f: call 1 has its result, call 2 fails with MAYHAVE, and the third call gets its own result and not the late one of call 2.
  - g: the result arrives whole, compared by length and hash, and is no fault.
  - SENT is 1 per call in every row, and SETUPS stays 1.
- Before the fix: call 1 waits in a and d, and call 2 waits or has the result in f. b, c, e and g are guards against a rule that looks for "error" or for a missing id too broadly.
- Runs: [P], in the crate.

**T-MCP2-66 A refresh that hangs holds up nothing else**
- Promise 3. S8. Issue 427.
- Setup: a task runs in window A with Tt, which writes when the test says so. A second chat has a card that waits. FS is held.
- Rows: A saves FS and refreshes it, as the page does after Save; A refreshes FS, which has an older list.
- Do, after FS has got the request and while it is held, all from A: Tt writes a piece of text; A asks for the server list; A answers the card with ONCE; A sends a message in the running task; A presses Stop. Then FS answers.
- Expect: before FS answers, A has the new text, the list, the accepted message and the answer to Stop; the task is stopped, and the card's step has run once. The list A got shows the state from before the refresh. After FS answers, A gets one answer to its refresh, with 3 tools, and A and B get `listRead`.
- Before the fix: all of A's steps wait until FS answers or the 30 seconds are over.
- Runs: [F], in the daemon.

**T-MCP2-67 Two refreshes at once, and a window that closes meanwhile**
- S8, sections 8 and 9. Issue 427.
- Rows:
  - (a) A refreshes FS and then FS2, both held. FS2 answers first, FS is released last.
  - (b) A and B refresh FS, which is held. A closes. Then FS answers.
  - (c) Only A refreshes FS, which is held. A closes. Once B refreshes while FS is still held, and then FS answers; once FS answers and B asks for nothing.
  - (d) A refreshes FS, which is held. The daemon is told to quit.
- Expect:
  - a: both services have got their request before either one answers. A gets FS2's answer while FS is still held, and each answer belongs to its own request and server.
  - b: B gets the list by the one reading. c: the reading goes on without A, so FS gets one `tools/list` in all. The first time B's refresh gives the list; the second time B gets `listRead`, and the server list then has the 3 tools. In both the daemon goes on, and a new window connects and gets no answer that was meant for A.
  - d: the daemon ends without FS ever answering.
- Before the fix: FS2 gets nothing in a until FS is done. b, c and d are guards for work that now runs beside the window.
- Runs: [F], in the daemon.

**T-MCP2-68 The entry changes during its own refresh**
- S8, L4, section 8. Issue 427.
- Setup: FS was read before and has 3 tools. A refreshes it, and it is held. FS2 has 1 tool.
- Rows, each once from A and once from B: (a) the address is changed to FS2; (b) only the name is changed; (c) it is turned off; (d) it is deleted. At the end FS answers in every row.
- Expect:
  - The change itself is answered while FS is held.
  - a: the refresh is answered while FS is still held, with FS2's address, 1 tool and no failure. FS2 is read once or twice: svapna's own reading after the edit joins the refresh (T-MCP2-57) unless that is over by then. KEY of the old address never reaches FS2.
  - b: the refresh gives 3 tools under the new name.
  - c and d: the refresh is refused while FS is still held, as for a service that is off and for an unknown id (T-MCP2-39). Nothing more goes to FS.
  - After FS's late answer nothing changes: a still has FS2's tool, c is off without a failure, and in d the entry is gone and has no file in `tool-lists\`. The refresh is answered once.
- Before the fix: from A the change waits behind the refresh. From B the rows are a guard.
- Runs: [F], in the daemon.

---

## From the rules to the cases

| Rule | Cases |
|---|---|
| S6, and the refusals that count like it | 60, 61, 62 |
| S7 | 63, 64, 65, and the order with S6 in 60 |
| S8 | 66, 67, 68 |
| S4, nothing sent twice | 60, 61, 63, 65 |
| C1, C2 | 61; 60, 62, 63 |
| L4, L5 | 60, 61, 63, 68; 61 |

## Answers to the questions (main session, 2 Jan 2027)

1. A 404 to a session is S6, whatever its body says (60 a).
2. A request with a session that is refused with 400, or with a plain JSON error that names no request, also ends the connection for later uses, and isn't sent again; code -32603 keeps it (60 b to f, 61 h and i).
3. MAYHAVE stays for every call whose error names no request svapna could have made; an error with the right id, also as a text, goes without it, with status 500 too (60, 63, 65).
4. In a stream, an error with another number is ignored, whether another open call has it, one that was answered, or none (65 b, c).
5. As plain JSON, an error ends the request it answers, not the one it names (65 d).
6. An id-less error and then a good answer in one stream: the error wins, and the late answer is dropped (65 f).
7. Only a 404 to a message svapna sent with POST counts for S6 (62 d).
8. A list goes over to a new connection once per use (61 g).
9. A call still running on the old connection ends with it, with MAYHAVE, when the next use opens a new one. No case: svapna's chats send one call at a time to a server.
10. A 404 without a session keeps the fault of today (62).
11. A changed address is asked anew; a refresh of an entry that is off or deleted is refused (68).
12. A reading goes on when its window is closed (67 c).

**Three readings of mine that the answers don't spell out:** 401, 403 and 429 with an id-less error stay without MAYHAVE, as C2 says (63). A plain JSON error that names another open call leaves MAYHAVE on the call it answers, and the connection stays (65 d). An error with the right id and status 400 names the call, so the service still knows svapna and the connection stays (60 e, changed by the main session). A number as a text counts as a number, since some services give ids back that way (65 c).
