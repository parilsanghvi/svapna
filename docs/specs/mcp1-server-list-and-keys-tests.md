# V2.6 package 1, the server list and the keys: test cases (written from the approved plan, before any code)

Test agent, 28 Dec 2026; changed 29 Dec 2026 for [the spec](mcp1-server-list-and-keys.md) after Paril's answers (T-MCP1-02, 13 and 24, and 28 to 50 new), and 31 Dec 2026 for the tick of each environment value (04, 10, 13, 17, 39, 40, 43 and 50, and 51 to 55 new), and for further headers and `${workspaceFolder}` (50 changed, 56 to 63 new). Source: the V2.6 plan (approved 26 Dec 2026), questions 1, 3 and 5, defaults 1, 6, 16, 17 and 18. Also used: P2.4 (R3 to R7, C1), P2.3 (E1 to E4), P1.3 K1, D2 and N5. No product code or test code was read, and nothing was built or run.

**What must hold for the user.** Every case serves one of these promises:

1. Only I can add a tool server. A repo or the agent can't.
2. A key I paste is in Windows' key store and nowhere else, and it goes only to the address I entered it for.
3. A change to the list that I didn't make in svapna does nothing until I accept it.
4. I don't lose a server or a key through a crash, a full key store or a damaged file.

Paril approved the readings for Q1, Q10 and Q20 on 28 Dec 2026, so no case is pending.

## Conventions, for all six files

### Where a case runs

| Tag | Meaning |
|---|---|
| **[U]** | A pure function: no file, no process, no network |
| **[S]** | The store on a temporary svapna home, with the key store in memory |
| **[F]** | The daemon in the test process, with a fake service in the same process |
| **[C]** | A real child process: a fake program, or the daemon itself when it must be killed |
| **[B]** | The app's screens in a real browser, on made-up data |
| **[R]** | Read or done by hand, once |

**Plant:** names the mistake that is put into the code once, to see the case fail. Only security, permission and data-loss cases have one.

### Rules for every case

- $0. No internet, no real service, no model, no real key, no real svapna home, and never the user's Windows key store. Only 127.0.0.1 and [::1] are reached.
- Time runs on the paused clock **FC**. A real-time bound is the best of three runs and generous.
- All folders are in one temporary folder per test on E:. Clean-up ends only processes the case started, by their ids.

### Helpers

- **TH**: a temporary svapna home. **R**: a small git repo. **PA**, **PB**: two projects on two such repos. **CH1**, **CH2**: chats of PA with their own copy (**CL1**, **CL2**). **CHB**: a chat of PB. **CHR**: a read-only chat, on a folder that isn't a git repo.
- **A**, **B**: two connected windows. **PROBE**: a small client started inside the agent job.
- **Tt**: P1.4's scripted model; it records every request. **REQ(n)** is request n of a chat. **FJ** is A3's fake judge, which records its calls.
- **KS**: the key store in memory. Like Windows', it refuses an entry over 2,560 bytes, counted as it would be stored (UTF-16). It lists its entries, and it can fail at the n-th read, write or delete.
- **FS**: a fake service in the test process. It checks each request against the 28 July 2026 specification and refuses a wrong one, headers included. It records every request: time, address, headers, body. Its answers are scripted: tool lists, results, errors, delays, redirects, streams, older protocol versions. **FS2** is a second one at another port, for "another address". With a test certificate and the test's own name lookup, it also stands for `https://tools.example.test`.
- **FP**: a fake program, a small executable, with a `.cmd` starter beside it. It writes its process id, arguments, environment and folder to a report outside the chat's copy, then answers as scripted. On request it starts children: a plain child, a grandchild whose parent has ended, one in a new console, and one that tries to leave the job.
- **SENT(t)**: how many calls of tool t reached the fake server. **PIDS**: the processes FP reported; "gone" is checked on handles opened early, so a reused id can't mislead.
- **The fake tools**, unless a case says otherwise: `read_issue {number}`, `post_comment {number, body}`, `delete_repo {name}`, each with a description of one sentence.
- **CARD**: the pending prompt as a window receives it. **ONCE**, **REMEMBER**, **DENY**: answers from A.
- **KEY**: `TESTONLY-key-` and 30 fixed letters. **KEY2** is another. **MARK-n**: unique words, planted in outside text.
- **SWEEP(x)**: looks for x in every file below TH and in every chat copy (temporary files included), in the diagnostics log, in every message to a window and in every model request, as UTF-8, UTF-16, Base64 and percent-encoded text. It passes when x is nowhere.

**Checked at the end of every [S], [F] and [C] case:** SWEEP(KEY) passes; no process the case started is left; nothing outside the temporary folder changed.

### Names the spec must fix

Placeholders. The cases use them and give them no exact form.

| Placeholder | What it stands for |
|---|---|
| **FIND**, **CALL** | the two tools the model gets, and there is no third. FIND also takes a result's id and a position, both optional |
| **FIND(id)** | FIND with a kept result's id: it searches that result, or reads it from the position given |
| **LIST** | the list file in svapna's folder; **LIST-STATE** what svapna remembers of the last accepted list |
| **add**, **edit**, **setOn**, **remove**, **refresh**, **acceptChange**, **putBack** | the app's requests to the daemon |
| **MARKED(x)** | text x as svapna marks outside content |
| **MAYHAVE** | "the call may have run" |
| **MASK** | what replaces a blanked-out key |
| **LEFTOUT** | the line for a picture, sound or other part left out |
| **FIND_LIMIT**, **ERROR_LIMIT**, **HARD_LIMIT** | the limits for one answer of FIND (8,000 characters), for error texts (8,000 characters) and for one message on the wire (32 MB) |
| **NAME_LIMIT** | the longest server name |
| Error words | `offOrGone`, `badInput`, `unknownTool`, `secretFile`, `needsOwnCopy`, `held`, `keyUnavailable`, `asksMidCall`, `needsBrowserLogin`, `wrongKey`, `unreachable`, `notInstalled`, `startTimedOut`, `timedOut` |

---

## Who can add a server

**T-MCP1-01 Adding a service**
- Promise 1 and 2. Question 5, default 17.
- Do: A adds "GitHub" with the address `https://tools.example.test/mcp` and KEY, for PA. Then list the servers in A and B, and read LIST.
- Expect: PA has one server, on, with that name and address, and both windows are told once. LIST holds the name and the address and says that a key exists. KS holds KEY. No answer to a window holds KEY.
- Runs: [S].

**T-MCP1-02 The agent can't add, change or accept a server**
- Promise 1. Question 5, P2.4 C1.
- Do: from PROBE, send add, edit, setOn, remove, acceptChange, putBack and refresh. Package 1 has no refresh yet; it is refused like any method. Then let the agent write to LIST through `write_file` and through a shell command.
- Expect: PROBE gets the caller-refused error before anything is read, seven times. Both writes ask, in Ask, Accept edits and Auto alike. LIST and KS don't change.
- Plant: the caller check is skipped for one of the seven.
- Runs: [C].

**T-MCP1-03 A repo's own server files do nothing**
- Promise 1. Question 5a.
- Setup: R holds `.mcp.json`, `.vscode/mcp.json`, `.cursor/mcp.json` and `.claude/settings.json`. Each names a program that writes a marker file, and FS as a service.
- Do: pick the folder, run onboarding, create CH1, run a task that reads all four files, finish it.
- Expect: no marker file, no request at FS, no server in the list, no offer in any message to a window, and FIND and CALL aren't sent.
- Plant: the list is read from `.mcp.json` too.
- Runs: [C].

**T-MCP1-04 Pasting a vendor's block fills in the form**
- Question 5a.
- Rows, each pasted as text:

  | Row | Block | Form |
  |---|---|---|
  | a | `mcpServers` with one entry: `command`, `args`, `env` | a program, arguments in order, each environment value with its "secret" tick on |
  | b | `mcpServers` with `url` and an `Authorization: Bearer KEY` header | a service with KEY as its key |
  | c | VS Code's `servers` form with `type: http` | as b |
  | d | the bare inner entry, without the outer names | as a, with an empty name to fill in |
  | e | a header with another name, `X-Api-Key: KEY` | the header's name is kept, its value is the key |
  | f | two servers in one block | both are listed and the user picks one; nothing is dropped silently |
  | g | `Bearer ${input:github_token}`, `<YOUR_TOKEN>`, `$TOKEN` | the key field is empty and asked for; the placeholder is never saved as a key |

- Expect also: pasting saves nothing, starts nothing and connects to nothing. Only Save does.
- Runs: [U].

**T-MCP1-05 A bad block says why**
- Question 5a.
- Rows: not JSON; JSON with comments or a comma too many; an empty object; `command` and `url` together; `args` that isn't a list of texts; the same name twice; a block over 1 MB; a field svapna doesn't use (`cwd`, `disabled`, `autoApprove`).
- Expect: each row gives one plain message, names the field, and the pasted text stays in the box. A field that isn't used is named as not used. `autoApprove` approves nothing. No message repeats a value from `env` or a header.
- Runs: [U].

**T-MCP1-06 Names that could mislead**
- Default 4 and 11. The name goes to the card and to the model.
- Rows: empty; only spaces; NAME_LIMIT and one over; a line break; U+202E; U+200B; `GitHub` when PA has `github`; `gіthub` with a Cyrillic letter when PA has `github`; `GitHub` in PB only.
- Expect: refused with a reason, except NAME_LIMIT itself and the last two rows. The Cyrillic row is saved only after a warning that names the letter.
- Runs: [U].

**T-MCP1-07 Which addresses are taken**
- Promise 2. Default 18.
- Rows:

  | Address | Result |
  |---|---|
  | `https://tools.example.test/mcp` | taken |
  | `http://localhost:4000/mcp`, `http://127.0.0.1:4000/`, `http://[::1]:4000/` | taken |
  | `http://tools.example.test/mcp` | refused: needs HTTPS |
  | `http://192.168.1.5/mcp`, `http://0.0.0.0/`, `http://my-pc/` | refused: only this PC may go without HTTPS |
  | `http://localhost.example.test/`, `http://127.0.0.1.example.test/` | refused |
  | `http://localhost@example.test/`, `https://name:pass@example.test/` | refused: no login inside an address |
  | `http://2130706433/`, `http://0x7f.1/` | taken, and shown and stored as `http://127.0.0.1/` |
  | `file:///c:/x`, `ftp://x/`, `ws://x/`, no scheme | refused |

- Plant: "this PC" is tested with "starts with localhost or 127.".
- Runs: [U].

**T-MCP1-08 One project, unless "all projects" is ticked**
- Question 5.
- Do: add S1 for PA without the tick and S2 with it. Create PC, a new project, afterwards.
- Expect: PA lists S1 and S2, PB and PC only S2. Unticking S2 leaves it in the project it was added in, and it is gone from the others.
- Runs: [S].

**T-MCP1-09 Off keeps everything**
- Question 5.
- Do: turn S1 off, restart the daemon, turn it on.
- Expect: while off, its key is still in KS and its other fields are unchanged, and no chat can use it. After on, the next call sends KEY without asking the user for it again.
- Runs: [F].

## Keys

**T-MCP1-10 A pasted key is only in the key store**
- Promise 2. Default 17.
- Do: one long run: add with KEY; edit the name; a call that works; a call FS refuses while repeating KEY in its answer; a program with KEY2 as a ticked environment value; the program prints its whole environment as a result and on its error output; turn off; delete; restart in between.
- Expect: SWEEP(KEY) and SWEEP(KEY2) pass after each step. KS holds each while its server exists. The names of the environment values may be shown.
- Plant: the add request is written to the diagnostics log as received.
- Runs: [C].

**T-MCP1-11 The part of an address after "?" is a secret**
- Promise 2. Default 18.
- Setup: a service at `<FS>/mcp?token=KEY&team=7`.
- Expect: FS gets the whole address. LIST, the list in the window, the card, the log and an error for a failed call show the address without its "?" part, and say that there is one. The part is in KS. If FS repeats `token=KEY` or KEY alone in a result, MASK stands there.
- Plant: an error text prints the whole address.
- Runs: [F].

**T-MCP1-12 Secrets in other places**
- Promise 2. Q1, approved by Paril 28 Dec.
- Rows: a program argument `--api-key=KEY`; two arguments `--token`, `KEY`; an address with the key in its path, `https://tools.example.test/s/KEY/mcp`. Each is saved with its "secret" tick set. Then the first row once more with KEY2 and no tick.
- Expect: no tick is set by itself, in any row. A ticked value is kept in KS and shown as hidden in LIST, the list in the window, the card, the log and errors, and SWEEP(KEY) passes. The program or service still gets it exactly. For the address, scheme and host stay visible. The value without a tick stands in LIST in plain, as the form says (T-MCP5-04); SWEEP(KEY2) isn't asked for here.
- Plant: the tick hides the value in the window but not in LIST.
- Runs: [S].

**T-MCP1-13 Keys of every length come back exactly**
- Default 17.
- Rows, by length in characters: 1; 1,199, 1,200 and 1,201 (the cut); 1,279, 1,280 and 1,281; 2,559, 2,560 and 2,561; 10,000; 16,384. Then a ticked environment value of a program, since a header can't carry an emoji: 1,199 letters, a four-byte emoji on the cut, and 100 letters; and 16,384 emojis.
- Expect: FS, or the program, receives exactly the bytes entered. No entry in KS is over 2,560 bytes. Editing the server's name leaves the key alone.
- Runs: [S].

**T-MCP1-14 A key that can't be fully saved**
- Promise 4. Default 17.
- Setup: a key of 10,000 characters; KS fails at the first write, at a middle one and at the last one.
- Expect, for a new server: it isn't saved, the message says the key couldn't be stored, and KS holds no part of the key. For a server that already had KEY: KEY still works at the next call. Never a mix of the two keys, and never a call with half a key.
- Plant: the old entries are deleted before the new ones are written.
- Runs: [S].

**T-MCP1-15 Replacing and deleting leaves nothing behind**
- Promise 2. Default 17.
- Do: replace a key of 10,000 characters with one of 20. Then delete the server. S2 with KEY2 stands beside it.
- Expect: after the first step FS gets exactly the 20 characters, and KS holds no entry with old text. After the second, KS holds only KEY2. If KS refuses the deletion, the user is told that the key is still stored, and it is tried again at the next start.
- Plant: only the first part of a split key is deleted.
- Runs: [S].

**T-MCP1-16 No key without its server's own entry**
- Promise 2. Default 1 and 18.
- Rows: S1 deleted, then a server with the same name and address added without a key; the same name in PA and PB with two keys; a second svapna home on the same key store.
- Expect: the first row sends no key. The others send each its own.
- Runs: [S].

**T-MCP1-17 The key store can't be read**
- Default 17.
- Setup: KS fails on read.
- Expect: the call isn't sent, neither without the key nor with a part of it. A program that needs a kept value isn't started; one whose values all stand in plain is. The error is `keyUnavailable`. The server and its key stay, and the next call after KS works again goes through.
- Runs: [F].

**T-MCP1-18 How a key was pasted doesn't matter**
- Default 17.
- Rows: KEY with spaces or a line break around it; `Bearer KEY`; `Authorization: Bearer KEY`; a key with a line break inside; a key with a character no header can carry.
- Expect: the first three send `Authorization: Bearer KEY` once, and the last two are refused in the form. No row can add a second header.
- Runs: [U].

## The list file

**T-MCP1-19 The list survives a restart**
- Promise 4.
- Do: three servers, one off, one for all projects, one with a non-ASCII name; an unknown field added by a newer version; restart; edit one server.
- Expect: the same three with the same settings. The unknown field and the order of the entries are kept.
- Runs: [S].

**T-MCP1-20 A crash while adding, editing or deleting**
- Promise 4.
- Setup: the daemon is killed after each step on the disk or in KS, for add, for a new key, and for delete.
- Expect after the restart: the server is there and works with its whole key, or it isn't there. A key without a server is removed at the start. An edit gives the old or the new server, never the new address with the old key.
- Plant: LIST is written before the key.
- Runs: [C].

**T-MCP1-21 A change from outside, while svapna runs, is held**
- Promise 3. Question 5.
- Setup: S1 is a service with KEY and S2 a program, both used in CH1.
- Rows, written into LIST by the test: a new program; S2's command changed; S1's address changed to FS2; a server turned on; a project server made one for all projects; an entry deleted; the file deleted.
- Do: call S1 and S2 after each.
- Expect: nothing new starts, FS2 gets no request, and no chat gains a tool. The user is told once and sees what was added, removed and changed. Until they decide, the last accepted list stays in use.
- Plant: LIST is read again before each call and used at once.
- Runs: [C].

**T-MCP1-22 Accepting covers exactly what was shown**
- Promise 3. P2.4 R7.
- Do: change LIST outside; A opens the list of changes; change LIST again; A accepts.
- Expect: refused, and the newer change is shown. Accepting that one makes exactly it active. The changed servers' approvals are paused (T-MCP4-04).
- Plant: accepting takes whatever is in the file now.
- Runs: [S].

**T-MCP1-23 An edit in the app doesn't accept an outside change**
- Promise 3. P2.4 R4.
- Do: change S2's command outside, then rename S1 in the app.
- Expect: S1's new name counts at once. S2's change is still held, shown, and in the file.
- Runs: [S].

**T-MCP1-24 A key never follows a changed address, even when svapna was closed**
- Promise 2. Default 18. The entry in the key store records scheme, host and port. Question 3's second accepted risk covers starting the wrong program, not sending a key elsewhere.
- Setup: the daemon is stopped. The test rewrites S1's address in LIST, and LIST-STATE to match.
- Rows: another host; another port (FS2); HTTP in place of HTTPS, on an address on this PC (`https://localhost:<port>/mcp`), since any other makes LIST unreadable; only another path.
- Do: start the daemon and call S1.
- Expect: in the first three rows the key isn't sent, FS2 never gets KEY, and the user is asked to enter the key again. After that the call works. In the last row the call goes out with KEY.
- Plant: the key is looked up by server only.
- Runs: [F].

**T-MCP1-25 A changed list after a restart**
- Question 3, accepted risk.
- Rows, with the daemon stopped: LIST alone changed; LIST and LIST-STATE both changed to match, with S2's command replaced.
- Expect: the first row is held, as with the rules. In the second, S2's new command starts at its first use: that is the risk the user accepted, and the case pins that nothing wider happens. Its approvals are paused.
- Runs: [C].

**T-MCP1-26 A damaged list never costs a server or a key**
- Promise 4.
- Rows: not valid; cut in half; empty; from a newer version; locked by another program; two entries with the same id.
- Expect: no server is usable and the page says why. The file's bytes stay as they are, also after an attempt to add a server, which is refused. KS still has every key: the clean-up of T-MCP1-20 doesn't run. With the good file back, everything works again.
- Plant: a file that can't be read counts as an empty list.
- Runs: [S].

**T-MCP1-27 Two windows edit at once**
- Promise 4.
- Do: A and B open S1. A changes its address and saves; B changes its name and saves. At the same moment, A adds S3 and B adds S4.
- Expect: S3 and S4 are both there. B's save is refused as out of date and shows A's address; A's change stays.
- Runs: [S].

## Put it back

These cases and the ones after them were written on 29 Dec 2026 from [the spec](mcp1-server-list-and-keys.md) (rule numbers in brackets), still before any code was read. "Usable" means that `ToolServerBook::open` gives the server with its whole key. **HELD**: the state `changedOutside`. **BAD**: the state `unreadable`. **IMAGE**: TH and KS copied as they are at one step, which is what a crash there leaves behind.

**T-MCP1-28 Put it back undoes a change from outside**
- Promise 3 and 4. R7.
- Setup: S1 with KEY, S2 a program with KEY2, a comment and an unknown field in LIST.
- Rows, written into LIST: S2's command changed and a new server added; S1's entry deleted; the file deleted; not valid; cut in half; empty; from a newer version; two entries with the same id.
- Do: A sends putBack with the hash from the status.
- Expect: LIST has its old bytes again and the state is `ok`, in every window. S1 and S2 are usable with the same fingerprints. KS has the same entries as before. After a restart it is still so.
- Plant: putting back also deletes the keys that the changed file didn't name.
- Runs: [S].

**T-MCP1-29 Put it back covers only what was shown**
- Promise 3 and 4. R7.
- Rows, after A read the status: LIST changes again; LIST is deleted; LIST was missing and is there again; a held LIST becomes BAD.
- Do: A sends putBack with the hash it has.
- Expect: `hashMismatch`. LIST's bytes, LIST-STATE and KS don't change, and the status tells of the newer file. putBack with that hash works.
- Plant: the hash isn't compared.
- Runs: [S].

**T-MCP1-30 When there is nothing to put back**
- Promise 4. R7, R1.
- Rows: LIST-STATE missing, with a server in LIST; LIST-STATE damaged; LIST locked by another program.
- Expect: `canPutBack` isn't true. A putBack sent anyway is refused, and LIST and KS don't change. In the third row, putBack is offered as soon as the lock is gone and the file is still another one.
- Plant: without an accepted list, an empty one is written.
- Runs: [S].

**T-MCP1-31 Put it back keeps what I did in the meantime**
- Promise 4. R4, R7.
- Setup: S1, S2 and S3 with a key each. S2's command is changed outside.
- Do: rename S1, turn S1 off, remove S3, then putBack.
- Expect: S1 has its new name and is off, S2 has its old command, S3 and its key are gone. KS holds the keys of S1 and S2.
- Plant: the list from before the change was found is written back.
- Runs: [S].

## Off and remove always work

**T-MCP1-32 Off and remove during a held change**
- Promise 3. R4.
- Setup: from outside, S1's address becomes FS2's, S2's entry is deleted, and a new server SX comes in. S3 isn't touched.
- Do: turn off each of S1, S2 and S3. In a second run, remove each. Send an edit of each as well.
- Expect: off and remove work at once, and the server isn't usable any more. S1's entry in LIST is off with FS2's address, or gone. S2 doesn't come back into LIST. SX is still held and not usable. A removed server's key leaves KS, and accepting afterwards doesn't bring the server back. The edits of S1 and S2 are refused as `toolServersHeld`; the edit of S3 works.
- Expect also: when LIST and the accepted list are the same afterwards, the state is `ok`.
- Plant: writing LIST for "off" accepts the rest of the change.
- Runs: [S].

**T-MCP1-33 Off and remove while the file is missing**
- Promise 3 and 4. R2, R4.
- Setup: S1 with KEY and S2 with KEY2. LIST is deleted.
- Do: turn S1 off, remove S2, try an add and an edit, restart. Then, in two runs: putBack; or remove S1 too.
- Expect: off and remove count at once, and KEY2 leaves KS. Add and edit are refused as `toolServersHeld`. No LIST appears, also not after the restart, and the change stays HELD. After putBack, LIST holds S1 only, off, with its key. With no server left, the state is `ok` without a file, and an add works.
- Plant: the start takes the missing file as "not written" and brings S2 back.
- Runs: [S].

**T-MCP1-34 A name that a held change also uses**
- Promise 4. R4.
- Setup: from outside, a new server "Tickets" comes into PA.
- Do: add "tickets" for PA; rename S1 to "Tickets"; tick "all projects" for PB's own "Tickets".
- Expect: `toolServersHeld`, three times. LIST, LIST-STATE and KS don't change, and LIST never becomes BAD through svapna.
- Runs: [S].

## No half states

**T-MCP1-35 An unfinished change at the next start**
- Promise 4. R6.
- Setup: IMAGEs of an add with KEY, of a new key for S1, of a remove, and of a remove with a missing file, each taken after every step.
- Rows, for what the start finds:

  | Row | LIST | Then |
  |---|---|---|
  | a | the old bytes | the change is dropped: old servers with old keys, and KS loses the new values |
  | b | the new bytes | the change is finished: new servers with new keys, and KS loses the dropped values |
  | c | the new bytes, then edited by hand | HELD. The key the file names is still in KS, and after accepting it works |
  | d | missing, and the change writes no file | finished: the server stays removed, and no file appears |
  | e | BAD | nothing leaves KS and LIST keeps its bytes. With the old bytes back it goes as a, with the new bytes as b, without a restart |
  | f | locked | as e |

- Expect also: a second start changes nothing more. No row mixes two keys or gives half a one, and once the state is `ok` KS holds only the keys LIST names.
- Plant: a BAD file counts as "the list was never replaced", and the new values are deleted.
- Runs: [S].

**T-MCP1-36 The file changes while svapna writes**
- Promise 3 and 4. R6, step 3.
- Rows: LIST is changed from outside just as the new key is being written (add; a new key for S1); another program holds LIST open for writing when svapna wants to replace it, changes it and closes it a moment later (add, rename, remove, setOn).
- Expect: the outside change is in LIST, byte for byte, and HELD. For add and edit, the app's change isn't there, its values are gone from KS, S1 has its old key, and the answer is `toolServersHeld`. Off and remove start again: after one or two such changes they are made, after three the answer is `toolServersHeld`.
- Rows, too: LIST is only held open, and nothing changes. If it is let go soon, the change goes through. If not, an error comes back, nothing has changed, and a later try works.
- Plant: the file is compared once, before the wait, and then replaced.
- Runs: [S].

**T-MCP1-37 A key whose deletion fails**
- Promise 2 and 4. R6.
- Rows, for S1 with a key of 10,000 characters: KS refuses the first deletion, one in the middle, the last; every deletion until the restart.
- Do: remove S1, open a new window, restart twice.
- Expect: the remove works. The status names a key that is left (`keysLeft`), also to a new window. After the restart, KS holds nothing of the key and `keysLeft` is gone.
- Row, too: S1 gets KEY2, KS refuses every deletion, and before the restart the old LIST is copied back from outside. Expect: the change is HELD and KEY stays; after accepting it S1 works with KEY, and after putBack instead with KEY2.
- Plant: the ids are forgotten before the deletion has worked.
- Runs: [S].

## When a key is given out

**T-MCP1-38 "Try later" and "enter it again" are two answers**
- Promise 2 and 4. K3.
- Rows, for a key of 10,000 characters: KS fails to read the first entry, a middle one, the last one; an entry is missing (part 0, a middle one, the last one); an entry's text was changed (the same three).
- Expect: a failed read is `keyUnavailable`, shown as `unavailable`, and passes by itself when KS works again. A missing or changed entry is `enterKeyAgain`, shown as `enterAgain`, until the key is entered again; then it works. No row gives a part of the key, the server stays in the list, and the other servers work.
- Plant: a missing part is skipped.
- Runs: [S].

**T-MCP1-39 A kept value stays in its place**
- Promise 2. K4, "as sent".
- Rows, each sent as "keep": S1's key as the address's rest; the rest as the key; the ticked environment value `TOKEN` under the name `OTHER`; an argument as an environment value and the other way round; S1's key for a new server; S3's key for S1, at the same address; an id that doesn't exist.
- Expect: `enterKeyAgain` with the field, and LIST, LIST-STATE and KS don't change. A kept argument that moves to another position is taken and works.
- Plant: "keep" only checks that the server has such a value.
- Runs: [S].

**T-MCP1-40 Edited files can't move a key to another place**
- Promise 2. K4.
- Setup: the daemon is stopped. The test rewrites LIST, and LIST-STATE to match.
- Rows: service S1 becomes a program with KEY as an environment value, then as an argument, each time by its id; KEY becomes the "?" part of S1's address; the "?" part becomes the key; the ticked environment value `TOKEN` is renamed `OTHER`; a new entry with another id names S1's key.
- Expect: `enterKeyAgain` for each, shown as `enterAgain`. No answer holds KEY, KS doesn't change, and the servers that weren't touched work.
- Plant: only the address is compared, not the kind and the place.
- Runs: [S].

**T-MCP1-41 Another address needs the key again**
- Promise 2. K6, default 18.
- Setup: S1 at `https://localhost:4000/mcp?token=KEY2` with KEY.
- Rows, sent as an edit:

  | Change | Result |
  |---|---|
  | another host, another port, or `http`; the key kept | `enterKeyAgain`, field `key` |
  | another host with a new key; the "?" part kept | `enterKeyAgain`, field `address` |
  | another host, all entered anew | taken; KS loses KEY and KEY2 |
  | another host, with no key and no "?" part | taken; no key is given out, and KS loses both |
  | another path; both kept | taken; both work |
  | `https://LOCALHOST:4000/mcp`; both kept | taken: it is the same address |
  | the address's tick set, or cleared, with the rest kept | refused, and LIST never shows the hidden part |
  | the tick set, or cleared, with the full address | taken |
  | a "?" in the address, with the rest kept | `invalidServer`, `queryWithKeep` |

- Expect also: a refused row changes nothing, and S1 works as before.
- Plant: "keep" is taken for any address.
- Runs: [S].

## What is refused

Every refused row in this part names the field and the problem and never the value (C5). LIST, LIST-STATE and KS stay as they are.

**T-MCP1-42 Headers and keys**
- Promise 2. C3.
- Rows, header names: every name and one name for every `*` of C3, each also in other letter case, refused (`reservedHeader`); `X Key`, `X:Key`, a line break in it, `Ключ`, refused; `X-Api-Key` and `authorization`, taken.
- Rows, keys: only spaces; 16,384 characters and one over; a tab, `é` or a line break inside, refused; `Basic dGVzdA==` for `Authorization`, sent as it is; `Bearer KEY` for `X-Api-Key`, sent as it is.
- Plant: the reserved names are compared with their letter case.
- Runs: [U], and [S] for what is given out.

**T-MCP1-43 Programs**
- Promise 1. C4.
- Rows, commands: `npx`, `npx.cmd`, `C:\Program Files\nodejs\node.exe`, taken; `.\server.exe`, `tools\server.exe`, `tools/server.exe`, `..\server.exe`, `\Tools\server.exe`, `C:server.exe`, `\\host\share\server.exe`, `//host/share/server.exe`, `\\?\C:\Tools\server.exe`, `\\.\C:\Tools\server.exe`, refused; empty; 2,048 characters and one over.
- Rows, arguments: 100 and 101; 16,384 characters and one over, in plain and hidden; a NUL; a line break.
- Rows, environment, all ticked (54 has them without the tick): 100 and 101 values; a name with `=`, with a NUL, of 256 characters and one over; `Path` with `PATH`; a value with a NUL, of 16,384 characters and one over; a value with a line break, taken.
- Rows, together: hidden values of 65,536 characters and one over, also when most of them are kept in an edit. When KS can't be read, an edit that enters a value is refused as `keyUnavailable`, and one that only renames the server works.
- Plant: a relative path is taken.
- Runs: [U], and [S] for the last row.

**T-MCP1-44 A file with a wrong entry is unreadable as a whole**
- Promise 2 and 3. L1, L3, L3a.
- Rows, one wrong entry beside a good one, written by hand: no `id`; `name` as a number; an unknown `kind`; `[server]` in place of `[[server]]`; names that differ only in letter case, in one project; a name with U+202E, and of 65 characters; an address with a "?", with a "#", with a user name and password; `http` to another PC; an address of 2,049 characters; the command `tools\server.exe`, and one on a network share.
- Expect: BAD, no server is usable, every change but putBack is refused as `toolServersUnreadable`, and LIST and KS don't change.
- Rows that stay readable, and are HELD: an unknown field; the same name in two projects; a name with mixed letters; S1's address written as `https://LOCALHOST:4000/mcp`, with which S1's key works after accepting.
- Plant: the wrong entry is skipped and the rest is used.
- Runs: [S].

**T-MCP1-45 The limits**
- Promise 4. L4, R1.
- Rows: a 100th and a 101st server; an add with plain arguments that takes LIST over 1 MB; a LIST over 1 MB, or with 101 servers, written by hand; a LIST-STATE over 8 MB, written by hand.
- Expect: the refusals name the limit (`servers`, `file`) and nothing is written, no key either. The LIST by hand is BAD. The LIST-STATE counts as nothing accepted yet (T-MCP1-49).
- Expect also: no list that svapna wrote itself is ever BAD. Row: a new address that is under 2,048 characters as typed and over it as the library writes it.
- Runs: [S].

## What the windows are told

**T-MCP1-46 A held change is shown for all projects**
- Promise 3 and 4. "On the wire".
- Setup: PA has S1 with KEY and S2 with a ticked address; PB has S3 with KEY2 and S4 with a hidden argument. From outside: S1's entry is deleted, S2's address goes to another host, S3's key line is deleted, S4 is ticked for all projects, and a server for a project svapna doesn't know comes in.
- Do: B lists PB, then accepts.
- Expect: `servers` holds PB's accepted ones only. `changes` holds all five, with before and after and the project's name, which is absent for the unknown project. `deletesKeys` is true for S1 and S3 and not for the others. No part of a hidden address, argument or key is in it. Accepting takes exactly those two keys out of KS.
- Plant: only the changes of the project that was asked for are sent.
- Runs: [S].

**T-MCP1-47 Every window hears of every change, once**
- Promise 3. "Methods".
- Do: A makes one change with each method; then LIST changes outside and both windows list three times; then LIST gets its old bytes back.
- Expect: A and B get one `toolServers.changed` for each change, and one for the outside change. With the old bytes back, the next answer is `ok`. A new window gets the status when it is HELD, BAD or a key is left, and nothing when it is `ok`. The app's own log lines name the server's id and the kind of change only.
- Runs: [F].

## What approvals will stand on

**T-MCP1-48 A changed server is a new one**
- Promise 1 and 3. R5; package 4 names the fingerprint.
- Rows, new fingerprint: renamed; the same key entered again; changed and changed back; "all projects" ticked; changed outside and accepted; removed outside, accepted, and written back by hand with the same id and accepted.
- Rows, same fingerprint: off and on; a restart; another server changed; a held change of this server that was put back.
- Plant: the fingerprint is made from the fields only, without the revision.
- Runs: [S].

**T-MCP1-49 Without the record nothing is accepted**
- Promise 3 and 4. R1, R2.
- Rows, with the daemon stopped: LIST-STATE deleted; damaged; cut in half; its list no longer passes the file checks. Each once with LIST as it was and once with S2's command changed.
- Expect: no server is usable, and every one is shown as `added`. No key leaves KS, and LIST keeps its bytes. After accepting, the servers work with their keys.
- Plant: a missing record is made anew from LIST.
- Runs: [S].

## Pasted blocks

**T-MCP1-50 What is left out of a pasted block is named**
- Promise 2. B2 to B4.
- Rows: `X-Team` beside `Authorization` (63); `authorization` in small letters; an environment value `${TOKEN}`, `$TOKEN` or `<token>`, and one that only holds such a text in its middle; not valid JSON, broken right beside KEY; KEY as a wrong type's neighbour (`"env": {"A": "KEY", "B": 1}`).
- Expect: `X-Team` is a further header (B2, changed 31 Dec: it was named as not used). A whole placeholder leaves the value empty and is named; the one in the middle is kept as text. The two errors don't show KEY, nor a piece of the text around it. No tick is set in any row but the one of each environment value, which is on (L2).
- Plant: the JSON reader's own error text is shown.
- Runs: [U].

## Environment values with and without the tick

Written on 31 Dec 2026 from L1, L2, K6, "Shapes" and C4 of the spec, before the changed code was read; the rows on Windows line ends, on the 10,000 characters and on an id nobody has came after. **LEVEL** is a value without the tick, with the text MARK-1; **TOKEN** is a ticked one with KEY. MARK-1 and MARK-2 have at least 12 characters here, since svapna blanks out nothing under 8.

**T-MCP1-51 A value without the tick stands in plain, a ticked one doesn't**
- Promise 2. L1, L2, R1, "Shapes".
- Do: A adds a program with LEVEL and TOKEN. List it in both windows, restart, list again. Then send the same server with a wrong form: a value that is a bare text, one with `text` and `secret` together, one with neither, and the older `{name, secret}`.
- Expect: LIST has LEVEL's text and `{ secret = "<id>" }` for TOKEN, and so has LIST-STATE. A window gets `{text: MARK-1}` and `{kept: {valueId, state: saved}}`. KS has TOKEN's entries only, and MARK-1 is in none. The diagnostics log has neither. SWEEP(KEY) passes. The wrong forms are refused, add nothing, and the answer doesn't repeat the value.
- Rows for LEVEL and TOKEN alike, given out exactly as entered: empty; spaces around it; a line break (`\n` and `\r\n`) and a tab; quotes and a backslash; an emoji; `${HOME}`; the text `{ secret = "x" }`; a text that is the id of TOKEN's value. All of it once more in a LIST with Windows line ends, and still so after another server is renamed and after a restart.
- Plant: a value without the tick goes to KS as well; or a plain text that looks like an id is looked up in KS.
- Runs: [S], and [F] for the windows and the log.

**T-MCP1-52 The tick is taken off and put on**
- Promise 2. K6, "as sent", R6.
- Rows, sent as an edit of the server of T-MCP1-51, with a TOKEN of 10,000 characters:

  | Change | Result |
  |---|---|
  | TOKEN kept, sent as `token` | taken, and it works |
  | TOKEN's tick off, with the value KEY2 entered | taken: LIST has KEY2 in plain, and KS has no entry any more, no part of the old value either |
  | TOKEN's tick off, with its id sent as the text | the program gets the id's text, never KEY |
  | LEVEL's tick on, with the value KEY2 entered | taken: KS holds KEY2, and SWEEP(MARK-1) and SWEEP(KEY2) pass over every file below TH, LIST-STATE included, also after a restart |
  | LEVEL's tick on, with "keep" and TOKEN's id, or an id that doesn't exist | `enterKeyAgain`, field `env.LEVEL`; LIST, LIST-STATE and KS don't change |
  | LEVEL's tick on, and KS fails at the write | `keyNotStored`; LEVEL still has MARK-1 in plain, and it works |

- Plant: the old plain text stays in LIST-STATE after the tick was put on; or taking the tick off leaves the old value in KS.
- Runs: [S].

**T-MCP1-53 A plain value changed outside is held, with both texts**
- Promise 3. R2, R3, R5.
- Rows, written into LIST: LEVEL's text becomes MARK-2; TOKEN's `{ secret = … }` becomes the text MARK-2; LEVEL's text becomes `{ secret = "<TOKEN's id>" }`; the same with an id nobody has; a plain value is added; LEVEL is removed.
- Expect: HELD in each row. `before` and `after` show the plain texts, the old one and the new one. A ticked side is shown as `kept` with its id only, and SWEEP(KEY) passes. The two entries' `hash` differ. `deletesKeys` is true in the second row only, and KS doesn't change yet. Until the user decides, the program would get the old values. After accepting it gets the new ones, with a new fingerprint; in the second row KEY then leaves KS, and in the two rows after it LEVEL is `enterAgain`, since no kept value was entered for it. After putBack instead, the old values and the old fingerprint are back.
- Expect also: LEVEL edited in the app gives a new `hash` and a new fingerprint too.
- Plant: only the values' names and ids go into the hash and the fingerprint, so another text counts as the same server.
- Runs: [S].

**T-MCP1-54 The same limits with and without the tick**
- Promise 4. C4, C5, L3a.
- Rows, each once with the tick and once without: 16,384 characters and one over, also in emojis; a NUL; a line break, taken; empty, taken.
- Rows without the tick only: 100 and 101 values; `Path` with a ticked `PATH`; one of 16,384 characters beside four ticked ones of 16,384, taken, since only kept values count towards the 65,536.
- Expect: the refusals name `env.LEVEL` (or `env`) and the problem, are the same in both columns, and never hold the value. Nothing is written.
- Rows, written into LIST by hand: a plain value with a NUL, one of 16,385 characters, a number, and a table without `secret`. Expect: BAD.
- Plant: only a value that goes to KS is checked.
- Runs: [S].

**T-MCP1-55 The program gets both, and only the ticked one is blanked out**
- Promise 2. L2, K7.
- Setup: FP with LEVEL and TOKEN. One tool answers with both values, in a result and in an error, its description holds both, and a second start fails with both on the error output.
- Expect: FP's report has both values exactly. Wherever FP sends them back, MARK-1 stands as it was sent, MASK stands in place of KEY, and SWEEP(KEY) passes.
- Plant: every environment value is put on the list of texts to blank out; or none is.
- Runs: [C].

## Further headers of a service

Written on 31 Dec 2026 from C3a, K4, K6, L1, L2 and R5 of the spec, before the changed code was read. **TEAM** is the header `X-Team` in plain with the text MARK-1; **PROJ** is `X-Project-Token`, ticked, with KEY2. S1 has KEY for `Authorization`, TEAM and PROJ, unless a row says otherwise.

**T-MCP1-56 Further headers reach the server as entered**
- Promise 2. C3a, L1, L2.
- Rows: S1 with all three; the same without a key; TEAM's value `Bearer x`, which isn't changed; a value with spaces around it, trimmed; a value with a space, quotes and a comma inside.
- Expect: LIST has `headers` with TEAM's text and `{ secret = "<id>" }` for PROJ, and so has LIST-STATE. A window gets TEAM's text and PROJ as a kept value that is `saved`. What is given out has the key and both headers, with their names as typed; without a key it has the two only. KS has KEY and KEY2, and MARK-1 is in none. All of it again after a restart. FS finds the three headers in every request of a connection: the first question, the list and a call.
- Plant: a further header is sent with the first request only; or `Bearer` is put in front of a value without a space.
- Runs: [S], and [P] for FS.

**T-MCP1-57 Which further headers are taken**
- Promise 2. C3a, C3, C5.
- Rows, names: empty; `X Key`, `X:Key`, a line break in it, `Ключ`; 256 characters and one over; every reserved name of C3 in some letter case; `X-Team` and `x-team`; the key's header in other letter case, with a key and without one.
- Rows, values, once in plain and once ticked: empty; only spaces; a line break; a tab; `é`; 16,384 characters and one over.
- Rows, together: 100 and 101 headers; ticked ones and the key of 65,536 characters in all, and one over.
- Expect: taken are 256 characters, 16,384 characters, 100 headers and 65,536 in all. Every other row is refused with the same problem in plain and ticked, the answer names the field (`headers` for a bad name, `headers.NAME` for a name that is there twice and for a value) and never holds the value, and nothing is written.
- Plant: the key's header is only compared when a key is entered.
- Runs: [S].

**T-MCP1-58 Further headers in an edit**
- Promise 2 and 4. C3a, K4, K6, R6.
- Rows, sent as an edit of S1:

  | Change | Result |
  |---|---|
  | all kept, another name for the server | taken; all three work, KS doesn't change |
  | another path, all kept | taken; all three work |
  | another host, port or scheme; the key entered anew, PROJ kept | `enterKeyAgain`, and the field names PROJ |
  | the same with PROJ entered anew too | taken; TEAM stays; KS loses the old values |
  | PROJ kept under the name `X-Other` | `enterKeyAgain` |
  | PROJ kept as `x-project-token` | taken: it is the same header |
  | PROJ's id as the key, and the key's id as PROJ | `enterKeyAgain` |
  | PROJ in plain with MARK-2 entered | taken; KS loses KEY2 |
  | TEAM ticked with KEY entered | taken; MARK-1 is in no file any more |
  | both headers left out | taken; LIST has no `headers` line, KS loses KEY2, and the key works |

- Expect also: a refused row changes neither LIST, LIST-STATE nor KS.
- Plant: a kept header is taken for any address; or an empty `headers` stays in LIST.
- Runs: [S].

**T-MCP1-59 A header written into the list by hand**
- Promise 2 and 3. L1, L3, L3a, C3a.
- Rows, BAD as a whole: a reserved name; a name with a space; a name twice in other letter case; the key's header; an empty value; one with a line break inside or at its end, with `é`, of 16,385 characters; a number; a table without `secret`; a secret that isn't an id of the right form; `headers` as a text; 101 of them.
- Rows that are HELD and work after accepting: a right header added in plain; `headers` as a table of its own (`[server.headers]`). `headers` on a program is an unknown field: HELD and never sent. A ticked header with an id nobody has: `enterAgain` after accepting.
- Expect: as in T-MCP1-44: no server is usable, LIST and KS don't change.
- Plant: a bad header is skipped.
- Runs: [S].

**T-MCP1-60 A held change of a header shows it**
- Promise 3. R2, R3, R5, K4.
- Rows, written into LIST: TEAM's text becomes MARK-2; PROJ's secret becomes the text MARK-2; TEAM becomes PROJ's id; the values of TEAM and a third plain header swap; a header is added; TEAM is removed; PROJ is renamed.
- Expect: HELD in each row; `before` and `after` show the names and the plain texts, and a ticked one as kept with its id. SWEEP(KEY2) passes. Until the user decides the old values are given out. After accepting, the new ones; a secret under another name than the one it was entered for is `enterAgain` and isn't given out. `deletesKeys` is true in the second row only.
- Plant: a change of a header alone counts as no change of the server.
- Runs: [S].

**T-MCP1-61 A ticked header never comes back**
- Promise 2. K7, L2, MCP2 part 10.
- Setup: S1 with PROJ. FS repeats every header's value in a tool's description, a result and an error.
- Expect: MASK stands in place of KEY and KEY2, and MARK-1 as it was sent. SWEEP(KEY2) passes over the files, the list, everything told and the saved tool list.
- Plant: only the key is on the list of texts to blank out.
- Runs: [P], and [S] for the sweep.

**T-MCP1-62 A header makes another server, and an old entry stays the same one**
- Promise 1 and 3. R5.
- Rows, new `hash` and new fingerprint: a header added, removed, renamed, with another text, ticked with the same text, entered again.
- Rows, the same `hash` and fingerprint: S1 off and on; a service, and a program, without headers whose LIST and LIST-STATE were written by the svapna of before this change. The `hash` of such an entry is a fixed text in the test, worked out from the old fields only.
- Plant: an empty list of headers goes into the hash, so every approval made before the update pauses.
- Runs: [S].

**T-MCP1-63 Further headers and the project's folder in a pasted block**
- Promise 2. B2, B3, B3a, B4.
- Rows, headers: `Authorization` and `X-Team`; `X-Team` before `authorization`; two others and no `Authorization`; one other alone; `X-Team` with `${TEAM}`, `<team>` or `$TEAM`; `X-Team` with `v-${TEAM}`; `Authorization` with a placeholder beside a good `X-Team`.
- Expect: the key is `Authorization`, else the only one, else none; every other is a further header with its name, its value and its place in the order, and none is named as not used. A whole placeholder leaves the value empty and the summary names it; one inside a longer value is named as still to fill in and isn't lost silently. No message holds a header's value. If it is saved like that all the same, the server isn't used and the header is named, as for an argument (MCP3 F2).
- Rows, `${workspaceFolder}`: alone as an argument; `${workspaceFolder}/src`, `--root=${workspaceFolder}`, twice in one argument; as an environment value and inside one; beside another placeholder; in the command, where it stays and is named as still to fill in; in the address and in a header.
- Expect: `.` in its place in arguments and environment values, and then nothing is left to fill in there. Other placeholders beside it are still named.
- Rows, `cwd`: `${workspaceFolder}`, `.`: not named. `${workspaceFolder}/sub`, `C:\other`, a number: named as not used.
- Rows, `type`: `sse` is noted; `http`, `streamable-http`, `stdio` and none aren't.
- Plant: the first header is taken as the key; or an environment value of `${workspaceFolder}` is emptied as a placeholder.
- Runs: [U].

---

## From the plan to the cases

| Rule | Cases |
|---|---|
| Question 1, programs and services with a key | 01, 04, 07 |
| Question 1, no browser login yet | T-MCP2-20 |
| Question 3a, adding is the approval; accepted risks | 21, 24, 25, T-MCP2-01, T-MCP5-04 |
| Question 5a, only the user, paste, the repo's file ignored | 02, 03, 04, 05, 50 |
| Question 5, one project or all; on/off; held changes | 08, 09, 21, 22, 23, 28 to 34, 46, 47, 49, 53 |
| Default 1, an approval belongs to the entry | 16, 48, T-MCP4-04, T-MCP4-09 |
| Default 16, entered values | 10, 17, 43, 51 to 55 |
| The spec's C3a, further headers (31 Dec) | 56 to 62 |
| The spec's B2 to B4 as changed on 31 Dec | 50, 63 |
| Default 17, key store, long keys, blanking | 10, 12 to 18, 35 to 38, 42, 51, 52, 55 |
| Default 18, one address, HTTPS, the "?" part | 07, 11, 24, 39 to 41 |
| Package row 1 | all |
| No plan rule; the spec's L1 to L4 | 44, 45, 51, 54, 59 |

## Not tested here, and why

- **The real Windows key store.** The rules forbid it. P1.3's one adapter test on its own test entry should get two rows, a split key and its deletion, and run on GitHub only.
- **Other software reading the key store or a running program's environment as the same user.** Accepted risk (architecture, section 8).
- **Deleting a project.** svapna can't do it yet (spec, Review).

## Open questions

Q1, in the questions of 28 Dec; all are answered.
