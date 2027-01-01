# Spec MCP1: the server list and its keys (V2.6, package 1)

Plan approved by Paril, 26 Dec 2026 (questions 1, 3, 5; defaults 1, 6, 16, 17, 18; Q1 of 28 Dec; questions 3 to 6 of 29 Dec, "Yes to all"). Written against prelive c8975c79. Test cases: [mcp1-server-list-and-keys-tests.md](mcp1-server-list-and-keys-tests.md), T-MCP1-01 to 27, written before this spec.

## What this package delivers

The daemon keeps a list of outside tool servers and their keys, and the app can ask it to add, change, turn off and remove them, and to accept a change made outside svapna or put the last list back. Nothing connects, nothing starts, no chat gets a tool and no screen shows yet. Those are packages 2, 3 and 5. A project without a server behaves exactly as today.

## Where it lives

- **W1** A new crate, `svapna-mcp`, holds the list, the checks and the split keys. Package 2 adds the connections there, so the MCP library and what it pulls in stay out of the other crates. It uses the key store of `svapna-provider` and the whole-file writing of `svapna-store`.
- **W2** Two files in svapna's folder: `tool-servers.toml` (the **list**) and `tool-servers.state.json` (the **record**). One list for all projects. Already so today: the agent's file tools can't read there, their writes ask in every mode, and a shell command that names the folder asks.
- **W3** The methods are in the daemon's `tool_servers.rs`. Reading a pasted block is a pure function in the app (`model/toolServerBlock.ts`), so a key in it doesn't leave the window before Save.

## The list

- **L1** TOML, `v = 1`, one `[[server]]` per server. Order, comments and unknown fields survive an edit, as in the rules file (P2.4 R4).

  | Field | Holds |
  |---|---|
  | `id` | made by svapna, never used again. Every id in the list is a UUID in small letters, else the file is unreadable |
  | `name` | what the user typed |
  | `project`, `allProjects` | the project it was added in, and the tick. Unticking leaves it in `project` |
  | `on` | the switch |
  | `kind` | `service` or `program` |
  | service: `address`, `addressSecret` | the address without its "?" part, and the tick. If ticked: scheme, host and port only |
  | service: `addressRest` | the id of the kept rest: the "?" part, or path and "?" part |
  | service: `header`, `key` | the header's name (default `Authorization`) and the id of the kept key |
  | service: `headers` | a table of the further headers' names, each with its text or with `{ secret = "<id>" }` (C3a) |
  | program: `command`, `args` | the command, and each argument as text or as `{ secret = "<id>" }` |
  | program: `env` | a table of the values' names, each with its text or with `{ secret = "<id>" }` |
  | anything else | kept as it is. `server` is an array of tables (`[[server]]`); another form is unreadable |
  | `createdAt` | |

- **L2** No kept value is ever in the list, only its id. An environment value has a "secret" tick, on at first, as a pasted one has. Without it the value stands in plain in the list, the record and the window, as an argument does, and isn't blanked out of what the server sends (Paril, 31 Dec 2026). svapna's diagnostics log has neither.
- **L3** A file that is there but can't be opened, is empty, isn't valid TOML, has another `v`, or fails a **file check** is **unreadable** as a whole. Then no server can be used, even with a good record (the list still shows the accepted servers), every change but "Put it back" (R7) is refused, no key is deleted, and the file stays as it is. It is read again at each use. A file that is **missing** is not unreadable: it is a held change that removes every server (R2).
- **L3a** File checks: the fields and their types, an id or a visible name twice, a name's forbidden characters, C2's rules (a visible address with a "?", a "#", a user name or a password included), C3's rules for the header's name, all of C4's for the command, arguments and value names, and the limits. The question about mixed letters is asked on entry only, so a confirmed name stays readable. Addresses are compared after they are parsed, never as text.
- **L4** Limits: 100 servers, 1 MB for the file, 8 MB for the record. The record's size is worked out before step 1 of R6; a change that would pass a limit is refused with the limit's name, and nothing is written.

## The record, and changes from outside

- **R1** The record holds the whole text of the last accepted list, a **revision** for each server, the change being written (R6), and the ids of kept values still to be deleted. A record that is missing, damaged, over its limit, or whose text fails the file checks counts as "nothing accepted yet". One that is there and can't be opened now makes the list unreadable (`cannotOpen`) until it can. It is flushed to the disk before the next step of R6.
- **R2** The accepted list is the only one in use. The file is compared with it before each use and each answer to the app (size and time first, then content; a file written less than 2 seconds ago, and at a start, always the content). When it differs, the change is **held**: the accepted list stays in use, and every window is told once what was added, removed and changed. That holds also when only a comment or the order differs; the change is then empty. This is also so for a change found at a start, and for a deleted file, unless the accepted list has no server.
- **R3** The user accepts with the hash of what was shown. Another hash is refused and the newer change is told. Accepting makes exactly that text the accepted list. Accepting goes through the steps of R6: every value the old list named and the new one doesn't is dropped and deleted.
- **R4** A change made in the app while another is held goes into both the accepted list and the file, by server id. An add or edit is refused as `held` when the same server is part of the held change, when the file is missing, or when the file's new text would fail a file check (such as a name that the held change also uses). Both new texts are checked before step 1. **Turning a server off and removing it are never refused as `held`:** they work at once on the accepted list, and on that server's entry in the file if it has one. With a missing file the record notes that no file is written, and a start keeps to that. If the file changes under them, they start again, three times at most. **Turning a server on** is refused as `held` like an edit. When the servers of both texts are the same after a change in the app, the file's text becomes the accepted one, and nothing is held any more.
- **R5** A server's revision is new after every change to anything but `on`, made in the app or accepted. An entry's `hash`, which an edit starts from, leaves `on` out too. Fields svapna doesn't know don't count. A **fingerprint** (SHA-256 over the revision and every field but `on`, ids of kept values included) is what package 4's approvals will name. So a server that is changed and changed back, or gets the same key again, has a new one.
- **R6** One write at a time, and no half states. For each change in the app:
  1. the record says what is about to be written (both new texts, the ids of new and of dropped values);
  2. the new kept values are written;
  3. the list is replaced, but only if the file still has the bytes the new text was made from. If not, the change is given up, its values are deleted, and the answer is `held`. A file that another program is writing is waited for, up to 2 seconds, then the answer is svapna-store's error. It is compared only after the wait, and kept from being written until it is replaced;
  4. the record says it is done;
  5. dropped values are deleted, and the record forgets them.

  At a start, and at the next use when either couldn't be read then, a record with an unfinished change is compared with the file: if step 3 happened, or the change writes no file, it is finished, else it is dropped and the ids of its new values go on the delete list. If a crash and an edit by hand came together, so that the file is neither text, the change counts as dropped, and what the file then has is held. Then the values on the delete list go, except any that the file or the accepted list still names for the same server. If either can't be read, or the file is unreadable (L3), nothing is deleted. A deletion that fails is tried again at the next start, and the user is told that the key is still stored (`keysLeft`).
- **R7 Put it back** (Paril, 29 Dec): `putBack` takes the hash of what was shown, `missing` for no file. If the file still has it, the accepted list is written over it; an unreadable file is replaced too. Edits made in the file by hand are lost, and the button says so. It isn't offered when nothing was ever accepted or the file can't even be opened. An accepted list without a server counts as one.

## Keys

- **K1** A kept value goes to the key store under the svapna service, as `mcp-<home hash>-<server id>-<value id>-<part>`. A new value always gets a new id, so old and new never mix. Another svapna folder has other names.
- **K2** Values are cut into parts of at most 1,200 UTF-16 units (Windows allows 2,560 bytes), never inside a character. Part 0 holds no part of the value and is written last. It says how many parts follow, the SHA-256 and the length of the whole, and, as a hash, **what the value is for**: a service with its scheme, host and port, or a program; and its place, which is the header, the address's rest, an argument, or the environment value of that name. Moving svapna's folder gives it other names, so every key has to be entered again, as today for Gemini.
- **K2a** A value has at most 28 parts, so a deletion takes away parts 1 to 28 and then part 0, there or not. No number of parts has to be remembered.
- **K3** Reading gives the whole value or an error, never a part. A failed read is `keyUnavailable`: it may work later. A missing part, a part that isn't text or a wrong hash is `enterKeyAgain`, since nothing else helps.
- **K4** A value is given out only when kind, address and place all match the entry now. Else the error is `enterKeyAgain`. So a service's key can't be handed to a program, or sent as part of an address, by editing the files. This holds also when the list and the record were both changed while svapna was closed. Another path at the same address is fine. A program's values aren't tied to its command: Paril accepted that risk on 29 Dec, and architecture section 8 says so.
- **K5** If a new value can't be fully written, its parts are deleted again, the list stays as it was, and the old value keeps working. The answer is `keyNotStored`.
- **K6** A changed address with another scheme, host or port needs the key, every ticked header and the "?" part entered again; "keep" is refused. When the address's tick changes, the full address is entered again; keeping the rest is then `enterKeyAgain` for `address`. A "?" in a sent address, or a path in a ticked one, is refused while its rest says "keep".
- **K7** A value leaves the crate only through one call for one server that is on, as svapna's redacting type. Package 2 is its only user. No answer, event, log line or error holds a kept value, its length or its hash. Diagnostics name the server id and the kind of change only.

## What is checked on entry

- **C1 Name.** Trimmed, 1 to 64 characters (code points). Refused: control, format, private-use and unassigned characters, the empty Braille sign, every character Unicode calls ignorable (joiners and emoji selectors too), any space but the plain one, line breaks; a name that another server already has in a project where both would show, ignoring case. The letters' kinds come from `icu_properties`, which the URL library brings along already. A name that mixes Latin letters with Greek, Cyrillic, Armenian, Cherokee, full-width or mathematical ones is refused with those letters named, until it is sent again as confirmed. A name that stays as it is in an edit isn't asked about again. An `é` written as one character or as two counts as two names.
- **C2 Address.** Read by the URL library the HTTP client uses, and stored as it writes it. `https` anywhere; `http` only for the host `localhost`, 127.0.0.0/8 and `[::1]`. Refused: any other scheme, a user name or password, a "#" part, over 2,048 characters, as typed or as stored. A "?" with nothing after it is dropped.
- **C3 Key.** Trimmed. For `Authorization`, a pasted `Authorization:` and `Bearer` in front are taken off in any letter case and aren't kept; `Bearer` alone is empty, and a token with a space after it is refused. What is left is kept, and a value without a space is sent as `Bearer <key>`; one with a space, such as `Basic …`, is sent as entered. Other headers send the value as entered. Printable ASCII, no line break, 1 to 16,384 characters. The header's name must be a valid one of at most 256 characters, and not one HTTP or MCP uses itself (ignoring case: `Host`, `Content-*`, `Accept*`, `Connection`, `Cookie`, `Mcp-*`, `Transfer-Encoding`, `TE`, `Upgrade`, `Proxy-*`, `Origin`, `Last-Event-ID`, `Keep-Alive`, `Trailer`, `Expect`, `Sec-*`).
- **C3a Further headers.** (31 Dec, so that svapna takes what other MCP clients take.) Up to 100, each a name by C3's rules and a value, in plain or ticked, sent as entered with every request. Trimmed, printable ASCII, not empty. A name that is there twice, or is the key's header, is refused, ignoring case. A ticked one is a kept value like the key: it belongs to scheme, host and port, and has to be entered again when they change (K6). What stands after a space in a ticked one, as the token after "Bearer", is blanked out alone too. In the list: `headers = { "X-Team" = { secret = "<id>" } }`.
- **C4 Program.** The command is a bare name or a full path; a relative path is refused, so nothing in a chat's copy can stand in for it. It is trimmed and holds no control character and none of `"<>|?*`. A full path starts with a drive letter (a mapped network drive can't be told from a local one); network and device paths are refused. Arguments hold no NUL and no line break. Up to 100 arguments and 100 values. A value's name isn't empty, has no `=` and no control character, is at most 256 characters long, and isn't there twice, ignoring case. Values: no NUL, up to 16,384 characters. An argument and an environment value may be empty in plain, but not with the tick, since an empty secret is a field nobody filled in. The command: 2,048 characters. An argument: 16,384. All kept values of one server: 65,536 characters, counted when a value is entered; one that has to be entered again counts as 0.
- **C4a For package 2:** a bare name is looked up by svapna on PATH only, never in the start folder, and a PATH folder that is empty, relative or inside a chat's copy is skipped. A call under way keeps the values it holds until it ends, so they can still be blanked out of its result.
- **C5** A refused entry names the field and the reason, never the value.

## Methods

A caller inside the agent job is refused before anything it sends is read, as today (P2.4 C1). This covers every method, also those of later packages.

| Method | Does |
|---|---|
| `toolServers.list {projectId}` | `{status, servers}`: the accepted servers of that project, in the list's order |
| `toolServers.add {projectId, server}` | adds one, on. Answers `{serverId}` |
| `toolServers.edit {serverId, base, server}` | replaces its settings; `base` is the entry's `hash` from the list. If the entry is another one now: `outOfDate`. The kind can't change |
| `toolServers.setOn {serverId, on}` | the switch only |
| `toolServers.remove {serverId}` | the server and its kept values |
| `toolServers.acceptChange {hash}` | R3 |
| `toolServers.putBack {hash}` | R7 |
| event `toolServers.changed` | the `status`, to every window after each change, latest only; and to a new window when the state isn't `ok` or a key is left |

All but `list` and `add` answer `{}`. Refreshing a tool list is package 2's.

The window may send all seven. The protocol version stays: nothing a window of today uses changes, and the screens of package 5 raise it.

### On the wire (camelCase, absent when not given)

- **status**: `state` (`ok`, `changedOutside`, `unreadable`); `fault` (why it is unreadable: `cannotOpen`, `empty`, `notToml`, `otherVersion`, `badEntry`, `tooLarge`); `hash` (of the file, `"missing"` for no file, absent when it can't be opened); `file` (its path); `changes` (when `changedOutside`: of ALL projects); `canPutBack`; `keysLeft` (how many kept values are still stored because their deletion failed).
- **change**: `change` (`added`, `removed`, `changed`), `serverId`, `before` and `after` (a server as below, without `state`s), `projectFolder` (where svapna last saw the project, from which the app takes its name as elsewhere; absent if svapna doesn't know the project), `deletesKeys` (Accept would delete a key of this server).
- **server**: `serverId`, `hash`, `name`, `projectId`, `allProjects`, `on`, `createdAt`, and `setup`, which is one of:
  - `{kind: "service", address, addressSecret, addressRest?, header, key?}`; `addressRest` and `key` are a **kept value**: `{valueId, state?}`
  - `{kind: "program", command, args, env}`; an argument is `{text}` or `{kept}`; `env` is a list of `{name, value}`, the value in the same form
  - `state` is `saved`, `enterAgain` or `unavailable`. A key that was never entered is absent.
- **server, as sent** in add and edit: `name`, `confirmName` (true after the question about mixed letters), `allProjects`, `setup`:
  - `{kind: "service", address, addressSecret, keepAddressRest?, header, key?}`. A new address is sent whole, with its "?" part, and `addressSecret` says whether the path is hidden too. `keepAddressRest` is the `valueId` to keep; `address` is then the shown one, with another path if it isn't ticked
  - `{kind: "program", command, args, env}` with `{text}` or `{secret}`; `env` is a list of `{name, value}`, the value in the same form
  - `key` and `secret` are `{keep: valueId}` or `{value: "…"}`. A kept value stays with its place: an argument's among the arguments, an environment value with its name. Anywhere else it is `enterKeyAgain`. A value whose tick is taken off is entered again: svapna never turns a kept value into plain text by itself.

### Refusals

`-32602` with `data.reason`, and where it applies `data.field` and `data.problem`:

| Reason | When |
|---|---|
| `unknownProject`, `unknownServer` | no such project or accepted server |
| `invalidServer` | C1 to C4 or a limit, with `field` (`name`, `kind`, `address`, `header`, `key`, `command`, `args`, `args.2` counted from 0, `env`, `env.NAME`, `headers`, `headers.NAME`, `servers`, `file`, `record`, `values`) and `problem` (`empty`, `tooLong`, `tooMany`, `badCharacter`, `nameTaken`, `mixedLetters`, `notAnAddress`, `badScheme`, `needsHttps`, `loginInAddress`, `fragmentInAddress`, `queryWithKeep`, `reservedHeader`, `notABareNameOrFullPath`, `twice`, `kindChanged`). For `mixedLetters`, `data.message` holds the letters |
| `enterKeyAgain` | K6, or a kept value sent for another place; with `field` |
| `toolServersHeld`, `toolServersUnreadable` | R4, L3 |
| `outOfDate` | `base` isn't the entry's hash |
| `hashMismatch` | accept or put back with another hash |
| `notOffered` | put back when `canPutBack` is false |
| `keyNotStored` | K5 |
| `keyUnavailable` | the key store can't be read and the change needs it (the total of C4) |

Checked in this order: the project, unreadable, the server, `outOfDate`, held, then the fields. A file that can't be read or written, the record included, is the store's error (-32010 or -32603), and nothing changed. Accept and put back do nothing when the state is `ok` and the hash fits.

### For package 2

`ToolServerBook::open(project, serverId)` gives a server that is on and shows in that project, with its whole address or its arguments, its header or its environment values, and its fingerprint; or `offOrGone`, `unreadable`, `keyUnavailable` or `enterKeyAgain`. It is the only way a value leaves the crate (K7). `servers(project)` gives the names of those that are on.

## Pasted blocks (app)

- **B1** Takes `mcpServers`, `servers` and a bare entry. `command` makes a program; `url` a service. Several servers: all are listed, the user picks one.
- **B2** One header is the key: `Authorization` if there is one, else the only one. With two others none is. The others are filled in as further headers (C3a). A `type` of `sse` is noted: svapna doesn't speak that form.
- **B3** A placeholder (`${…}`, `$NAME`, `<…>`, also after `Bearer`) leaves the key empty, and an environment value too when the whole value is a placeholder. The summary names what was left empty. A placeholder inside a longer key, such as `Basic <…>`, empties the key as well. Placeholders in arguments, in the address or inside a longer value stay as pasted, and the summary names them as still to fill in.
- **B3a** `${workspaceFolder}` in an argument or an environment value becomes `.`, since a program starts in the project's folder.
- **B4** Not used and said so by name: `cwd` unless it is that folder, `disabled`, `autoApprove` and any other unknown field. Refused with one message naming the field: not JSON, empty, `command` and `url` together, wrong types, a name twice, over 1 MB. No message holds a value from `env` or a header. No tick is set but the "secret" one of each environment value and each further header (L2).

## Must nots

- **N1** No connection, no program start, no change to any model request, prompt or tool list.
- **N2** No repo file is read for servers.
- **N3** The old key entry for Gemini and its methods don't change.

## Changes to other documents (same pull request)

Architecture: section 8 gains the two risks accepted with question 3 (a program runs with your full rights; the list changed while svapna is closed can start the wrong program, but never sends a saved key to another address). Section 5's line "everything but model calls stays local" already names MCP servers.

## Review (Fable, 29 Dec 2026)

Eleven findings, all worked in. Settled by Fable, open to Paril's veto:

1. The record keeps the whole accepted text (R1). Values without a tick then stand in plain in two files.
2. One header per service (B2). A second one can wait.
3. A key is entered again when the address moves to another scheme, host or port, also when the user moves it (K6).
4. A relative command path is refused (C4).
5. One invalid entry makes the whole file unreadable (L3), as for rules.
6. Off and remove always work, also during a held change (R4).
7. The numbers: 64, 100, 256, 2,048, 16,384, 65,536, 1 MB, 8 MB.

## Review (Neon, then Fable on Neon's points, 29 Dec 2026)

Neon read the first reviewed text. Worked in, settled by Fable, open to Paril's veto: visible addresses (L3a), checks before writing and the missing file (R4), the record's size (L4), part 0 last and the parts counted in the record (R6, K2), names of environment values, local paths, refused headers and arguments (C3, C4), all projects in a held change (Methods), placeholders (B3), the address entered again (K6).

Not taken:

- Refusing every add and edit during a held change: T-MCP1-23 and the rules file do the opposite.
- Tying a key to the path or the header: default 18 means scheme, host and port.
- A sweep of the key store at each start. **Known leftover:** if the record is lost and the list no longer names a value, its parts stay in the key store.
- Dropping the question about mixed letters. The letters' scripts come from a library, not from our own table.
- "Bearer": the form of package 5 shows how the key is sent. "All projects" unticked elsewhere: package 5 shows "only in <project>".

**Answered by Paril, 29 Dec 2026 ("Yes to all"):** the new crate `svapna-mcp` and package 1 now (3); "Put it back", also for an unreadable file (4, R7; the button comes with package 5); a program started by a changed list gets the server's saved keys, accepted (5, K4); deleting a project deletes its servers and keys, and the confirmation says so (6).

**6 can't be built yet.** svapna has no way to delete a project today: there is no method and no button. The rule is written down for the package that adds one.

**Answered by Paril, 31 Dec 2026:** each environment value gets the "secret" tick (L2, K6). The older form in the list, a bare id, was never in a release and isn't converted.

Changed while writing the code, for Fable's next look: a missing part or a wrong hash asks for the key again (K3); no number of parts is remembered (K2a); `addressSecret` stands in the list (L1); lengths for the command and an argument (C4).

Test cases to change (by the test agent): T-MCP1-13, the emoji row uses an environment value; T-MCP1-24, the HTTP row uses an address on this PC; T-MCP1-02, `refresh` is refused like any method.
