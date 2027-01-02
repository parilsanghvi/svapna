# V2.6 MCP2: connecting to tool servers

31 Dec 2026. Built from the plan approved on 26 Dec, its answers of 28 and 29 Dec, and package 0's checks. Cases: T-MCP2-01 to 30. A line marked **(new)** is an engineering default that no earlier list held; it is open to Paril's veto.

Package 2 starts and ends programs, talks to services, reads tool lists and carries one call. It decides nothing about permission and shows no card: packages 3 and 4 do. No chat can reach it until package 3.

## 1. Parts

All in `crates/mcp`, beside the list of package 1:

| Module | What it does |
|---|---|
| `fault` | what can go wrong, as one type, and its sentence for the chat |
| `tools` | a tool as svapna keeps it; reads a server's list with its limits |
| `lists` | the saved tool list of each server, a file each |
| `program` | finds, starts and ends a program |
| `service` | svapna's own HTTP client for the library |
| `link` | one open connection: its list, its calls |
| `live` | `ToolConnections`: which connection belongs to which chat and task, and when it ends |

The MCP library is `rmcp` 3.17.0, features `client`, `transport-async-rw`, `transport-streamable-http-client-reqwest`. The crate doesn't depend on `svapna-agent`: the environment, the start folder and the agent job come from the caller in a `ProgramPlace`.

## 2. Programs

- **P1 Finding.** A bare name is looked up in the PATH of the program's own environment, never in the start folder; relative and empty PATH entries are skipped. For each folder the name is tried as typed if it ends in `.exe`, `.com`, `.cmd` or `.bat`, else with these endings in this order. A command with a slash is a path: a full one as it is, a relative one from the start folder. Not found: `NotInstalled`.
- **P2 Starting.** By full path, windowless, with its three handles as pipes, inside the agent job and a job of its own from its first instruction. A `.cmd` or `.bat` goes through `System32\cmd.exe` of the real Windows folder. svapna builds that line itself, as Rust's own library does since its fix for batch files: `/e:ON /v:OFF /d /c`, and its quoting. Package 0 passed 13 odd arguments exactly, and they stay a permanent test, `"`, `%PATH%` and `&` among them. An argument with a line break, or a script path with `"` or `%`, stops the start: `UnsafeArgument`.
- **P3 Environment.** Exactly the environment of an agent command in that chat, then the server's own values, which win; names compare without case. PATH entries that aren't full paths are dropped. **(new)** `NoDefaultCurrentDirectoryInExePath=1` is set last, so that a `.cmd` such as `npx.cmd` can't pick up a `node.exe` that lies in the repo.
- **P4 The place.** The caller says where: the start folder in the chat's own copy, the environment, the agent job. Without an own copy it gives none, and the use fails with `NeedsOwnCopy`. A copy that is still being made is the caller's to wait for.
- **P5 A changed start file.** Before a start, the caller's gate is asked with the files that the command and the arguments name: a whole argument, or the part after its first `=`, that is a file inside the start folder's copy, and the command itself if it is one. Each comes with its path and SHA-256. The gate answers yes, with whether a file differs from the chat's starting copy, or a fault. The start's time begins after the answer. A file that changes while the gate waits stops the start: `ChangedWhileWaiting`. Package 3 builds the gate: only a file that differs from the chat's starting copy asks, the same content once per chat.
- **P6 Error output** is always read, so nothing blocks on it. Its last 96 KB are held. For a failed start they are blanked out (part 10), lose their control characters but line ends and tabs, are blanked out again, since an escape inside a key can hide it, and are then cut to the last 4,000 characters.
- **P7 Ending.** svapna closes the program's input and waits up to 3 s for its job to be empty, so that a `docker run -i --rm` cleans up. Then it ends the job and waits up to 5 s for it to be empty. A program that is still starting, and one that broke a limit, gets no 3 s. The call itself comes back at once; `end_chat` waits, and so does a new start of the same server in the same chat, so that two never work in one folder. Several programs are ended side by side.
- **P8 Idle.** 10 minutes after its start or the end of its last use, whichever is later; never during a use, which for a call lasts from `prepare` until `send` ends or is given up.
- **P9** svapna never starts a program again by itself. The next use does.

## 3. Services

- **S1** svapna's own HTTP client: no redirects by itself, no proxy for an address on this PC (`localhost`, 127.x, `::1`; one rule for the whole crate, which package 1 uses to allow plain HTTP only there), else the proxy that the environment names, which gets only a request to open a tunnel, no pooled idle connections: a request on a pooled connection that has just closed may be sent again by the HTTP library. TLS checks can't be turned off.
- **S2 Redirects.** A call is never sent again. Any other message follows a 301, 302, 307 or 308 to the same scheme, host and port, with its method and body, at most 3 times in a connection; the new path is kept for that connection. A 303 is a fault. A redirect elsewhere fails with `MovedTo`; the other address, without its "?" part, stands with the server's own words (part 10). Nothing is sent there.
- **S3 The key** stands in the header the user chose, and only in requests to the entered scheme, host and port.
- **S4 No repeats.** `reinit_on_expired_session(false)`, no reconnect after a broken answer, `call_tool_once`.
- **S5** No other address in an answer is contacted: no login pages, icons, linked documents, schema references, nor the message address of the 2024 form.

- **S6 A forgotten session.** A service that answers 404 to the session it gave out doesn't know the connection any more, whatever stands in that answer. That use ends with `ConnectionBroke`; for a call "may have run" stays (C2), and it isn't sent again. The connection counts as ended, so the next use opens a new one; a call that still runs on the old one ends with it. A list that is read again before a lookup or a call goes over to the new connection at once, and only once, since nothing was called yet. Only the answer to a message svapna sent counts, not a missing stream to listen to. Many services, among them older official examples, refuse a lost session with 400 or with an error that names no request. Such a use ends with the fault it has today or by S7, and its connection isn't used again either, unless the error says that the service failed inside (-32603). (issue 428)
- **S7 An error that names no request.** A request has an HTTP answer of its own. So an error in it that names no request, or none svapna could have made, is that request's failure at once, as `ServerSaid`. The official servers send `null` or `server-error` there. For a call "may have run" stays, other than in C2, since such an error often comes from around the tool and not from it. In a stream, an error that names another number is left out, since each request gets its answer in its own; in a plain answer it ends the request it answers. (issue 429)
- **S8 Refresh** runs beside the window's other requests, so a service that doesn't answer holds up nothing but its own row. If its entry is changed meanwhile, the service is asked again by the new entry; if it is turned off or deleted, the refresh is refused. A reading goes on when its window is closed. (issue 427)

## 4. Versions

svapna asks with 2026-07-28 and falls back to 2025-11-25. When a server refuses the new one and lists only older ones, svapna connects once more the old way. No version in common, or the 2024 two-address form: `TooOld`, with both sides' versions when known. svapna knows that form by its first event, for which it asks the same address once, for at most 5 seconds; the second address is never asked.

## 5. Tool lists

- **L1 When.** On every new connection, before anything else is sent. A service gets a new connection when it is added, at Refresh, and at the first use in each task. A program gets one per start.
- **L2 Limits.** 1,000 tools, 4 MB, 100 pages, and the same page mark twice ends the reading: `ListTooLong`.
- **L3 A bad tool** is left out and counted: no name, a name over 256 characters or with a control character, no input description or one that isn't an object, an `x-mcp-header` note the specification forbids. Two tools with one name: both are left out. A description is kept up to 16,000 characters, a title up to 256. **(new)** these three numbers. Each tool also carries a hash of all the server said of it, uncut: name, title, description, inputs and the five notes MCP knows. That hash is what a later approval compares, so nothing can hide behind a cut.
- **L4 Saved** in `tool-lists\` in svapna's folder, a file per service, and per program and project, since a program of the repo may differ in each: version, the entry's fingerprint, when it was read, the tools, how many were left out, and the last failure. A list whose fingerprint isn't the entry's counts as none. A failed reading of the same entry keeps its older list and adds the failure; after a change of the entry only the failure stands there. Nothing is saved for an entry that was changed or removed meanwhile, nor from a program whose start files the chat changed. The file holds server text, so nothing takes it as svapna's words; it holds no key, since kept values are blanked out before anything is cut or written (part 10). Removing a server deletes all its files. A damaged file counts as none. For a program that isn't running, a lookup answers from its saved list and starts nothing. A file with only a failure is **no saved list**, here, in part 6 and for a lookup.
- **L5 "My list changed"** makes svapna read the list again before the next lookup or call on that connection, never at once. A program of the version of July 2026 that can say so does it only on request, so svapna asks for it once, right after the start. A list that is the same isn't saved anew.

## 6. Times

| | |
|---|---|
| first start of a program, no saved list | 3 minutes, list included |
| later starts, and every service | 30 seconds, list included |
| a call | 5 minutes |
| one message from a server | 8 MB; what is longer is dropped while it arrives, never kept |

A program that writes on without a line end fills no memory, and ends with the call's time. After `ResponseTooLarge` the program ends.

## 7. Calls

- **C1** Two steps. `prepare` takes the chat, the task, the server, the entry's fingerprint and the tool as the card showed them. In this order: the entry is there, on and in the project, else `OffOrGone`; its fingerprint is the shown one; the connection is open, or is opened, start gate included; a list that the server called old is read again; the tool is there, else `UnknownTool`; its hash is the shown one. A difference is `ChangedWhileWaiting`. Then `send` sends the input once, on that connection, and opens nothing. Between the two the caller stores that the call begins.
- **C2 "The call may have run"** goes with every failure after the call was handed over, except when no connection came about (nothing answers, the name isn't known, the certificate is wrong), 401, 403, 429, and an error that the server answered with. A redirect counts as "may have run".
- **C3 Questions in the middle.** svapna offers no such ability, and answers each question with "not supported"; a ping gets its answer, a message is ignored. A call that ends in a question, or starts a long-running job, fails with `AsksInTheMiddle`.
- **C4 The result** is a list of parts (text, or what was left out and of which kind), the same as data if the server sent that, and whether the tool itself says that it failed. Text inside an attached document counts as text. A linked document gives its address as text and isn't fetched.

## 8. Ending

- `end_chat`: all of the chat's programs and calls, at once. For Stop, Discard and deleting a chat; it returns when the processes are gone.
- `end_task`: the services' connections of the task. Programs stay until they are idle.
- `recheck`: after every change of the list. Every connection, one that is just being opened or read for the page included, whose entry is gone, off, another one or no longer in the chat's project ends at once; a running call gets `OffOrGone` with "may have run".
- Quitting ends all of them side by side, within the time quitting has anyway. Whatever is left ends with the daemon's jobs, also when the daemon is killed.

## 9. For the app

- `toolServers.refresh { projectId, serverId }` reads a service's list now and answers with its state. For a program it is refused: only a chat starts one.
- After `toolServers.add` or `toolServers.edit` of a service that is on, svapna reads its list by itself. The add never waits for it.
- `ToolServerView.connection`: when it was read, the number of tools, how many were left out, and the last failure as kind and sentence. For a program it is that of the list's project. Absent while nothing was tried.
- `toolServers.listRead { serverId }` tells every window to ask for the list again. An entry stays saved when its first connection fails.

## 10. Faults

One type with a fixed kind for the app and one plain sentence that names the server by the user's own name: `notInstalled`, `startFailed`, `unsafeArgument`, `startTimedOut`, `callTimedOut`, `endedByItself`, `notAllowed` (the user said no at the start card), `needsOwnCopy`, `offOrGone`, `changedWhileWaiting`, `listUnreadable`, `keyUnavailable`, `enterKeyAgain`, `wrongKey`, `needsBrowserLogin`, `movedTo`, `notReached`, `notProved`, `connectionBroke`, `busy`, `serverError`, `notAToolServer`, `tooOld`, `tooLarge`, `listTooLong`, `unknownTool`, `asksInTheMiddle`, `serverSaid`, `stopped`.

Text of the server stands apart from svapna's sentence, at most 4,000 characters, so that package 3 can mark it as outside content. That goes for the address of a redirect too; a version or a waiting time stands in svapna's sentence only when it is a date or a number.

The library's own log lines hold addresses and a server's words, so they stay out of svapna's diagnostics log.

**Blanking out** comes before every cut and before anything is saved. It covers, longest first, the kept values of this entry from 8 characters on, the parts of ticked arguments after `=` and the pieces of a hidden address, and the values the caller adds: svapna's own keys, the keys of the project's other servers, and the secret variables of the chat's environment.
