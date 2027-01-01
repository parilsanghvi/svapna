# Spec M4: the daemon and protocol for the Memory View

**Status:** Fable-reviewed together with M5, and Antigravity's review triaged by Fable, 19 Dec 2026 (`fable-m4m5.md`). Every SETTLED item and accepted Antigravity part, and Fable's rulings on the test agent's questions (`fable-m4m5-testq.md`, TQ1 to TQ20), are applied below and listed under "Settled by the reviewer", on Paril's veto list. MD1 to MD10 are accepted, some with conditions. Base: `ca92652` (the V2.4 docs after Paril's last answers of 19 Dec). **Paril decided M4-P1 to M4-P3 on 19 Dec, each as (a), and they are written in.** Those are answers to questions; he has not reviewed this spec. Plain "Qn" means the deep dive's questions, and plain "Rn" and "An" its settled items. Ids from other specs carry their spec's name: "M1 X3", "M2 GR6", "P2.6 P2".

**Package:** M4 of V2.4 (issue #140), in the [package plan](../plans/v2.4-packages.md). **Decided design:** [memory.md](../deep-dives/memory.md) sections 7 to 10 and 12; Paril's Q1, Q20 (18 Dec), Q9 with its add-on, Q10, Q11, Q16, Q19, Q21, P2 with its exception, P3, M1-P4, M2-P1, Q22 and Q23 (19 Dec). **Settled items built on:** R9, R20, R21; A4, A5, A11, A15 to A17, A19; P-S1, P-S6 to P-S8, P-S13 to P-S18, P-S20, P-S23, P-S24; P-K3 (on Paril's veto list). **Builds on:** [M1](m1-memory-repo.md), M2 (`m2-memory-checker.md`), M3 (`m3-memory-wake.md`), P1.1 (the wire, W1 to W4), P1.2 (project records), P1.6 I2 and A3 (latest-only notifications), P2.3 E3 (the redaction list), P2.4 C1 (the caller check), P2.6 L1 and P2 (the allow-list; escaping), and V2.3's O1 (the wire bookkeeping this follows).

## What this package delivers

**The daemon opens memory.** At start it makes, repairs and checks the memory repo off the start path. It tidies the repo now and then. It tells every window whether memory is fine, held or unavailable.

**The app can read memory.** It can list a scope's graph, open a memory, see its history and past versions, and list deleted memories. When something outside svapna changed memory, it can read what changed.

**The app can change memory.** The user can create, edit, delete, restore, pin and relink memories, and group entries under a new heading. The user can also accept or undo an outside change, start memory fresh, and check again. Each action is one commit, checked before anything is stored.

**The app can ask about code references and use.** It can check whether references are stale, fill a new one from the checkout, and read how often each memory was used.

No agent can call any of it. M4 makes no model call.

**PRs** (plan, M4):
- **PR1** is UP, HK, SV, WT, ST, RD, OC1 to OC4, OC6, SL, DI, ER and LG: start-up, tidying, status and reads. SL is here because OC1 checks titles against its list. Needs M1, M2 PR1 and V2.3's O1.
- **PR2** is OC5, WR, OP, NT, CO and CC: writes and code references. Needs M4 PR1, M2 PR2 and issue #187's fix (CO2).
- **PR3** is CN: use counts and the chat notice's data. Needs M3 PR2.

## Where it lives

- `crates/daemon/src/memory.rs` and a `memory/` folder: one `MemoryHub` on `conn::Shared`. The functions that build change sets (OP) are pure: a graph, an action and a time in, changes out.
- `crates/daemon/src/conn.rs`: dispatch. `lib.rs`: start-up and the tidy timer.
- `crates/protocol/src/memory.rs`: every wire type here, exported with ts-rs to `app/src/generated/` (P1.1 P2).
- `app/src-tauri/src/relay.rs`: the allow-list. `crates/ipc/src/queue.rs`: the latest-only key.
- The redaction list gets a public form (SL1), and P2.2's `locate_git` a "look afresh" form (UP5).

No new crate, store or knob. Nothing M4 keeps outlives the daemon.

## Start-up (UP), PR1

- **UP1 Open** (A10, P-S7). Once the store is open and the agent job exists, the daemon calls `MemoryRepo::open` (M1 I1) with M2's `MemoryChecker` as the hook. The call returns at once, and M1's start steps run on a worker. The pipe, the chats and the resumes never wait for memory.
- **UP2 One per daemon.** One `MemoryRepo` serves M4's methods and M3's runs (P-S14). M3 never gets it. The hub gives M3 a `MemoryReader`: `check_live()` and M1 I3's reads, and nothing else (M1 I8). No type that `svapna-agent` can name has a method that changes memory, runs `gc`, or rechecks.
- **UP3 The start check** runs with no values and no resolver (P-S24). That is M1 K8's own rule; M4 passes nothing.
- **UP4 Listener.** M4 passes its listener to `open` (M1 I1). ST1's `starting` ends at the listener's first call.
- **UP5 Git.** Memory uses the git that `locate_git` found at start. `memory.recheck` looks for git again first, so a newly installed git is found without a daemon restart (M1 S7, I1).
  - The git found by `memory.recheck` is used by memory and by M2's resolver only. The rest of the daemon keeps what it found at start. svapna looks again only when the reason is `gitMissing` or `gitTooOld`.
  - The second look must find a git installed after the daemon started. It reads the search path as a newly started process would get it, not only the daemon's own. M4-A17 proves it with a path changed after start, not with a fake runner alone.
- **UP6 Stopping.** Once the daemon is stopping, a new memory method is refused with `shuttingDown`, checks are cancelled (CC5) and no tidy starts. A write under way isn't waited for beyond the daemon's normal close time. If it is cut, M1 K6 and K7 finish or undo it at the next start.

## Tidying (HK), PR1

- **HK1 What.** The daemon calls M1's `gc()` (H1), which packs the repo and takes about a second. Nothing the user can restore is ever removed (M1 H1, N7).
- **HK2 When** (P-S14). All of these hold:
  - no chat's loop is running or queued (MD1);
  - no chat's loop has run in the last 10 minutes;
  - no `memory.*` method that writes or checks is running on any connection;
  - memory is `ok`; otherwise the look is skipped with no 24-hour wait;
  - svapna has made at least one write, acknowledge or revert since its last tidy, or since the daemon started;
  - the last of those was at least 10 minutes ago;
  - the last tidy in this daemon's life was at least 24 hours ago, or there was none (MD2).

  What needs a tidy is a count of writes, read before `gc` starts, so a write made during it still counts. `memory.startFresh` sets it to zero. The daemon looks every 10 minutes, on the injected clock.
- **HK3 Outcome.** `notNow` is tried again at the next look. Any other failure waits 24 hours. A failed tidy doesn't clear the count of writes. Both give one diagnostics line. Neither is shown to the user.
- **HK4 In the way.** A task that opens during a tidy waits at most 5 seconds (M3 PN4). A Memory View read waits up to SV4's deadline. A memory tool's read in a running task waits the same 5 seconds (M3 UH3).

## Serving (SV), PR1

- **SV1 Who may call** (R20, P-S18). Every `memory.*` method, reads included, arrives on the daemon's pipe, where P2.4 C1 refuses a process inside the agent's job before anything is read. M4 adds no other way in. C1 is a check on the connection, not on each method: a caller inside the agent's job gets -32004 and is closed before its hello.
- **SV2 Off the connection's loop.** A connection handles its messages one at a time today, so a 20-second check would hold up a Stop. Each memory method therefore runs as its own task, and its answer is queued on the connection when ready. Answers can arrive out of order, and clients match them by id (P1.1 W3). Every other method keeps its order (MD3).
  - For a method that changes memory, the answer is queued on the calling connection before `memory.status` is queued on any connection.
  - A `checkId` is registered on the connection's own loop before the method's task starts, so a `memory.cancelCheck` that follows it always finds it.
- **SV3 At most 8** memory methods run at once per connection. The next one is refused with `busy`. Answers are never dropped, and each is at most 4 MiB. An answer that would pass 4 MiB is a bug: -32603 and one diagnostics line.
- **SV4 Deadlines.** Each read has 10 seconds in all, unless its rule says otherwise. Past it the answer is `notReady`, and the app may ask again. A write isn't cut off: M1 bounds each git call. M4 gives a write no deadline; it waits for M1's lock, which a tidy holds for at most 60 seconds. The reads a write makes for itself wait for a tidy too; SV4's 10 seconds are for read methods only.
- **SV5 A closed connection** cancels its checks and any gathering for a write that hasn't reached M1's `write`. It also gives up the connection's running reads, each before its next read of M1. Once `write`, `acknowledge`, `revert` or `start_fresh` has been called, it runs to its end.
- **SV6 No partial answers.** A method answers in full, or with one error. Lists that can be cut say so (`more`). Every `more` and `...More` field is a number, 0 when nothing was left out, except in RD5 and RD7, where `more` is true or false.

## Wire types (WT), PR1

Names are camelCase. Commits are full lowercase hex. Times are RFC 3339 in UTC. Counts are numbers.

- **WT1 Scope.** `MemoryScope` is `{ kind: "user" }` or `{ kind: "project", projectId }`. A project id svapna doesn't know is -32602 `unknownProject`, as in O1 P5. The exception is a project whose folder is in the trusted commit's tree and that has no readable record. Reads and writes both work, `projectPath` is absent, and CO1 gives `None`, so a new code reference is refused as M2-P1 says. `unknownProject` is for an id that fails P1.2 D4, or that has neither a record nor a folder in the tree. `memory.counts` is the exception: it never reads memory (CN5), so it refuses only an id that fails P1.2 D4.
- **WT2 Shared shapes.**

  | Type | Fields |
  |---|---|
  | `MemoryLink` | `to`, `rel` (`open`, `conflicts`) |
  | `MemoryCodeRef` | `path`, `symbol?`, `branch?`, `commit` |
  | `MemoryEvidence` | `date`, `hash`, `source`, `projectId`, `snippet`, `question?` (V2.5 D3 FM3) |
  | `MemoryItem` (one line of the graph) | `id`, `scope`, `title`, `kind`, `links`, `pinned`, `protected`, `codeRefCount` |
  | `MemoryNode` (one memory in full) | `id`, `scope`, `title`, `kind`, `summary`, `openWhen`, `links`, `codeRefs`, `pinned`, `protected`, `author`, `model?`, `dreamLogic?`, `created`, `updated`, `evidence`, `body` |
  | `MemoryDraft` (what the user types) | `title`, `kind`, `summary`, `openWhen`, `links`, `codeRefs`, `pinned`, `body` |
  | `MemoryRef` | `scope`, `id`, `title?`, `projectPath?` |
  | `MemoryLive` | `{ kind: "at", commit }`, `{ kind: "absent" }` or `{ kind: "foreign" }` (M1 `LiveRef`) |
  | `MemoryProblem` | ER4 |

  `kind` is one of M1 F4's four, or one of the two only a dream makes (V2.5 D3 FM2); a new memory from the user with one of those is refused. `immune` isn't sent: V2.4 never sets it (Q11 (d)). In a `MemoryRef` for a root, `id` is `root`.
  - `to` is the target's id alone. Ids are unique across the repo (M2 LK1), and RD3's two lists give each target's scope.
  - A `MemoryRef` for a root has no `title`; the app shows its own words. `projectPath` is the record's `lastKnownPath`, absent with no readable record.
  - Closed values go out as M1's names, each a generated string union.
- **WT3 Raw text.** Every string from memory goes out as stored. M4 never escapes or cuts a title, body or snippet. How the app must show them is DI.
- **WT4 Request size.** A draft is at most 64 KiB of text in all. A longer one is a plain -32602. The 64 KiB is the UTF-8 bytes, as sent, of the title, summary, hint, body, every link id and every code-reference string. OP5's three text fields count the same way. In OP4 a list holds at most 30 links; more, no items, over 50 items or a memory named twice is a plain -32602. The exact limits, and which field broke one, are M2's.
- **WT5 Bookkeeping** (as O1 P7). The methods join the relay's allow-list. `memory.status` joins the latest-only set in the daemon's outbox and the client's queue (P1.6 I2), and the relay gives a newly attached window the latest one, as it does for `usage.totals`. `PROTOCOL_VERSION` went to 11 with PR1. No release comes before M5c, so V2.4's other PRs share 11. It went to 12 with UI batch 2, and to 13 with `reason.found`. It went to 16 with V2.5 D3: the kinds, sources, `question` and problem names of a dream's files. Each PR lists its new wire names.
- **WT6 Limits for the app.** M2's SZ1 and SZ2 limits are exported as generated constants, as O1 P6 does, with a test that they equal `svapna-memory`'s.
- **WT7 Form first.** A memory id, a commit or a closed value that hasn't its form is a plain -32602, before anything is read. No badly formed value reaches M1.

**The methods:**

| Method | PR | Rule |
|---|---|---|
| `memory.getStatus` | 1 | ST3 |
| `memory.scopes` | 1 | RD2 |
| `memory.graph` | 1 | RD3 |
| `memory.node` | 1 | RD4 |
| `memory.history` | 1 | RD5 |
| `memory.version` | 1 | RD6 |
| `memory.deleted` | 1 | RD7 |
| `memory.outsideChange` | 1 | OC1 |
| `memory.outsideFile` | 1 | OC3 |
| `memory.checkOutside` | 2 | OC5 |
| `memory.create` | 2 | OP1 |
| `memory.edit` | 2 | OP2 |
| `memory.pin` | 2 | OP3 |
| `memory.relink` | 2 | OP4 |
| `memory.group` | 2 | OP5 |
| `memory.deletePreview` | 2 | OP6 |
| `memory.delete` | 2 | OP7 |
| `memory.restorePreview` | 2 | OP8 |
| `memory.restore` | 2 | OP9 |
| `memory.acknowledge` | 2 | OP10 |
| `memory.revert` | 2 | OP11 |
| `memory.startFresh` | 2 | OP12 |
| `memory.recheck` | 2 | OP13 |
| `memory.checkCodeRefs` | 2 | CC1 |
| `memory.cancelCheck` | 2 | CC5 |
| `memory.head` | 2 | CC6 |
| `memory.counts` | 3 | CN1 |
| `memory.chatNotices` | 3 | CN4 |

One notification: `memory.status` (ST2).

## Status (ST), PR1

- **ST1 The status.** `MemoryStatus`:

  | Field | Value |
  |---|---|
  | `state` | `starting`, `ok`, `held` or `unavailable` |
  | `reason?` | for `unavailable`: `{ kind, check?, path?, found?, pathCut?, problems?, more? }`. `kind` is M1 S3's reason name. `problems` is `startCheckFailed`'s list, capped by ER5, with no titles (M2, Errors) |
  | `reason.path?`, `reason.found?` | for `guardFailed` with something found (M1 G5; Paril, 24 Dec): the whole path, and `extra`, `link` or `shared`. The path is text from outside svapna (DI1). It is cut at 1,024 bytes on a character boundary, and a name that isn't valid Unicode is sent with U+FFFD; either sets `reason.pathCut: true`. For `newerFormat`, `path` is the file |
  | `commit?` | the commit reads use: `live` when `ok`, `last` when `held` (A5). Absent while `starting` or `unavailable`, and when held with nothing accepted yet |
  | `live?` | for `held`: a `MemoryLive` |
  | `canRevert` | `held` with a `last` (M1 X4) |
  | `canAcknowledge` | `held` with `live.kind` `at`. It may still fail the check |
  | `canStartFresh` | M1 B1's flag |
  | `dataFolder?` | svapna's data folder, sent only while `canStartFresh` is true. M5's dialog shows it |

  `starting` is the time before M1's start steps end. It has no reason and needs no sign.
- **ST2 `memory.status`** carries a `MemoryStatus`. It is sent:
  - to every connection on every change of state (Q20), and after every commit that svapna writes, so another open view knows to read again;
  - to each new connection after its handshake, whatever the state.

  One publisher sends every `memory.status`, one at a time. It never sends a status it was handed: it reads M1's status at the moment it queues. A new connection's first status goes through the same publisher. M1's listener and M4's own writes only ask it to publish.
- **ST3 `memory.getStatus {}`** runs M1's `check_live()` and returns the status. The app calls it when the Memory View opens, so an outside change is noticed there too (M1 X1). While M1 is starting it returns `starting` at once.
- **ST4 What the sign follows** (P2, Paril 19 Dec). `held` and `unavailable` both raise the sidebar badge. When `reason.kind` is `gitMissing` or `gitTooOld`, the badge and the reason show on the Memory page and no chat shows a notice. CN4 applies the same rule to chats. Drawing both is M5's.

## Reads (RD), PR1

- **RD1 Which commit** (A5, P-S18). Every read here uses ST1's `commit` as it is when the read starts, and returns it as `commit`. The app sends that value back as `base` when it writes. When two answers on one page carry different commits, the app reads the page again.
  - While `unavailable`, every read is refused with `unavailable`.
  - While held with nothing accepted yet, reads give an empty graph and `commit` is absent (M1 S4). RD4 to RD6, OP6 and OP8 answer `unknownMemory`, and CC1 answers empty lists.
  - Nothing outside the trusted commit and its history is read, except by OC.
- **RD2 `memory.scopes {}`** returns `{ commit?, scopes: [{ scope, projectPath?, memories, deleted }] }`: the user scope first, then every project folder in the tree, by id. `projectPath` is the record's `lastKnownPath`. At most 1,000, then `more`. The app lists the projects here that have memories but no chats on its "Memory" page (M4-P3 (a)). The user scope is always the first entry, with zeros when it holds nothing or nothing is accepted yet.
- **RD3 `memory.graph { scope }`** returns `{ commit?, scope, root: [MemoryLink], items: [MemoryItem], linked: [MemoryItem] }`.
  - `root` is the scope root's links in file order. It is empty when there is no `root.md`.
  - `items` is every memory in the scope's `nodes/`, by id.
  - `linked`, for a project, is every user memory that the project can reach by links: those it links to, and what they link to in turn. Together the two lists resolve every link in the answer. It is empty for the user scope.
  - No summary, hint or body is sent. The filter box searches titles only (deep dive 8).
  - Roots never appear as items. The bench isn't listed: V2.4 puts nothing there.
  - The app builds the tree. A memory linked twice shows under both parents, and a branch stops, with a mark, at a memory already above it (A19).
- **RD4 `memory.node { scope, id }`** returns `{ commit, node: MemoryNode, linkedFrom: [{ from: MemoryRef, rel }], linkedFromMore }`.
  - `linkedFrom` is every memory and root, in any scope, that links to this one, at most 200. For a user memory that covers every project (A16). Ordered by scope (user first, then project id), then id. The user is the only reader, so nothing here is hidden between projects.
  - `root` is `unknownMemory`. A deleted memory is `deletedMemory`, so M5c's link can open the deleted list instead (P-S23).
- **RD5 `memory.history { scope, id }`** returns `{ commit, versions: [{ commit, at?, actor?, action?, own?, outside, state }], more }`, newest first, at most 200 (M1 E6). It works for a deleted memory too. `id: root` is `unknownMemory`.
  - Each version also carries `own?`: true when the commit's action was about this memory, worked out by the daemon. `create`: the file isn't in the commit's parent. `restore`: `Svapna-Restore` names this id. `delete`: `state` is `removed`. `edit`, `pin`, `relink`: always true. Absent when `outside`.
  - `state` is `present`, `removed` or `unreadable`. Only `present` can be opened or restored.
  - A version whose commit, tree or file can't be read within M1 E5's limits has `state: unreadable`; the call doesn't fail for it. If the 10 seconds end first, the answer holds the versions read so far and `more` is true. With none read, it is `notReady` (M1 E6).
  - `at` is absent on an entry whose commit couldn't be read (M1 E6, MR20). Such an entry has no `actor`, `action` or `own` either.
  - `actor` and `action` come from svapna's own trailers, and are absent when `outside` is true (M1 X6).
  - `more` is true when there are more than 200.
- **RD6 `memory.version { scope, id, commit }`** returns `{ commit, node: MemoryNode }` at that commit. `commit` must be one of RD5's `present` versions, worked out again by the daemon. Anything else is `unknownVersion`, or `notReady` when the 10 seconds ended before the whole list was worked out. So no request can read a commit the user hasn't accepted. `id: root` is `unknownMemory`.
- **RD7 `memory.deleted { scope, id? }`** returns `{ commit?, items: [{ id, title, deleted }], more }` from the tombstones, by `deleted`, newest first, then id, at most 1,000 (A19). With `id` it returns that one entry or none.
- **RD8 Headers are read once.** RD2 to RD4 need only headers, and reading 5,000 of them cold takes 0.5 to 1.9 seconds. M4 reads them through the checker's cache by blob id (M2 CK8), which the start check has filled. M2 gives a read-only `header(blob_id)`. M4 asks only for blob ids it read from the trusted tree, and a miss falls back to M1's read without filling the cache. It keeps no cache of its own. Target once filled: 100 ms for `memory.graph` on a 500-memory project. Tests use a 2-second bound, best of three.

## An outside change (OC), PR1, with OC5 in PR2

All of these need `held`; otherwise `notHeld`. While `starting`, accept, undo, start fresh and check again answer `notReady`; the OC reads wait as other reads do (SV4). While `unavailable`, the OC reads, accept and undo answer `notHeld` with the status. They are the only reads of a commit the user hasn't accepted. OC6 says how each is tied to what the user was shown.

- **OC1 `memory.outsideChange { after? }`** returns `{ last?, live: MemoryLive, files, more, capped?, unexpected, unexpectedMore }` (Q20, P-S6).
  - svapna compares the trees of `last` and `live` itself, by path and blob id, under M1 E5's caps. There is no git diff, external diff or textconv (P-S18).
  - `files` is every path that differs: `{ path, change, what, scope?, id?, title? }`. `change` is `added`, `removed` or `changed`. `what` is `memory`, `root`, `deletedEntry` or `bench`. `title` is the one in `live` if that file parses, else the one in `last`, else absent. Sorted with the user scope's paths first, then by path, at most 1,000, then `more`.
  - `title` is sent only when it passes M2's `check_text(title, Line)`, is within M2 SZ1's title limit, and matches nothing on SL's list. If the list can't be built, no title is sent. Otherwise the card shows the path. This is M2's own rule for a problem's title, and M3 DV2's for the divider.
  - With `after` (a path), the answer holds the next 1,000 files after it in the same order, and `more` is the number still left.
  - A file under `bench/` keeps `what: bench`. V2.4 lists nothing from `bench/` (RD3), so M5 says on the card that svapna won't use it or show it.
  - `unexpected` lists entries outside the repo's layout, at most 100. It is `[{ path, cut }]`. Every path on the wire is cut at 1,024 bytes (ER5), and `cut` says so. Their content is never read (M1 E5).
  - A file that can't be read is still listed, with no title from it. A tree that is missing or damaged is `outsideUnreadable`. A tree over a cap is `capped`, never an error.
  - `capped` names the cap that was hit. `capped` is a generated string union with one name for each of M1 E5's caps, the names M1's `tooLarge { what }` uses. The app shows none of them (M5 HC3). The list then covers only what was read, and the change can't be accepted, only undone.
  - With no `last`, every file is `added`. With `live` `absent` or `foreign`, the lists are empty and only undo is offered.
- **OC2 Deadline.** 20 seconds. A commit that can't be read in that time answers `notReady`. The card then shows no list, and undo still works.
- **OC3 `memory.outsideFile { live, last?, path, skip? }`** returns `{ entries, cut, binary, lineEndingsOnly }` for one path in OC1's list.
  - `path` must be one of OC1's `files`, worked out again by the daemon. A path in `unexpected` is `unknownPath`; nothing outside the layout is ever read. A file that is missing or damaged is `outsideUnreadable { path, what }`.
  - With `skip` (entries), the answer starts there, and `cut` is true while entries remain. A call never ends inside a line. It stops before the first entry that would pass 400 entries or 32 KiB. An entry that alone passes 32 KiB is sent alone and whole (a file is at most 64 KiB, M1 E5). `skip` counts whole entries, so the joined calls give every line once.
  - `entries` is the line diff between the two versions, in the shape that A3 S6's script diff already uses, with 3 context lines. Its diff function is reused. Its cut isn't, since that one can end inside a line.
  - `binary` is true when either version isn't UTF-8 or holds a NUL. `entries` is then empty.
  - That function ignores CR. When two versions differ only in line endings, `lineEndingsOnly` is true, so the card never shows a changed file as unchanged. `lineEndingsOnly` is only for a `changed` file.
- **OC4 Nothing is trusted.** Every path, title and line from OC is text from outside svapna. DI applies, paths included. A path that isn't UTF-8 is sent with U+FFFD in place of the bad bytes, for display only.
- **OC5 `memory.checkOutside { live, last?, checkId }`,** PR2, returns `{ problems, more }`: what acknowledging this commit would be refused for right now (P-S18).
  - It calls M1's `check_outside` (X3a), which runs X3's steps 2 to 5 and stores nothing. It takes no exclusive lock and changes no state. Its reads are bounded by its deadline, and a task open never waits for it.
  - Its order, and OP10's:
    1. the `live` and `last` shown (OC6);
    2. the `live` tree, under M1 E5's caps and the layout rule, which ends the call with `outsideUnreadable` or `outsideNewer` before anything else is built;
    3. M2's `new_refs` over that bounded tree;
    4. SL;
    5. CO and the gathering;
    6. M1.

    With no `last`, no reference is gathered (M2 CK6).
  - That is why it comes in PR2: without the resolver, every new code reference in the change would show as a problem (M2 CR5).
  - It has 40 seconds in all and can be cancelled (CC5). Gathering has 30 of them, as in OP10, so a git that hangs shows as the unchecked references an accept would be refused for. The card shows the list of files first and adds the problems when they come.
- **OC6 What the user was shown.** OC3, OC5, OP10 and OP11 each carry `{ live, last? }`, as OC1 returned them. `live` is a `MemoryLive`.
  - Each first runs `check_live()`. Not held is `notHeld`, with the status. Held with another `live` or `last` is `staleChange` with the new status, and nothing is read, checked or written.
  - OC3, OC5 and OP10 with `absent` or `foreign` answer `outsideUnreadable`.

## Writes (WR), PR2

- **WR1 One action, one commit** (P-S20). The app sends what the user did, never file bytes or a list of changes. The daemon builds the change set, and M1 writes it as one commit with actor `user` and the action's own word (M1 C2).
- **WR2 Base** (R20). Every method in OP1 to OP5, OP7 and OP9 carries `base`, the commit its view came from. If memory has moved, the answer is `staleBase` with the new commit, and nothing is written. The app reads again and keeps what the user typed. `base` covers all of memory, so a change in another project counts as well. OP6 and OP8 are reads under RD1 and SV4.
- **WR3 Order.**
  1. The params' shape, and the project id (WT1).
  2. The state: refused with `held` or `unavailable` unless it is `ok` (A5). While `starting`, the answer is `notReady`.
  3. `base` against the current commit.
  4. Clean the typed text (NT), then build the change set (OP). A refusal here is the action's own.
  5. Build the secret list (SL).
  6. Find the code references to check with M2's `new_refs`. Group them by project, find each checkout (CO), and gather the results with one 30-second deadline for the whole write (M2 GR6).
  7. Call M1's `write` with the change set, `base`, the list and the results. M1 checks the state and base again under its lock, then runs the checker.
  8. Answer, then send ST2.

  No lock of M1's is held during steps 1 to 6 (P-S16). If two windows write at once, one gets its commit and the other `staleBase`.
- **WR4 Answer.** `{ commit, id }` for OP1, OP5 and OP9; `{ commit, ids }` for OP7; `{ commit }` for the rest. `commit` is the new commit, and the ids are what was created, restored or deleted.
- **WR5 Nothing changed.** An action that would change nothing writes nothing and answers with the current commit, as O1 W6 does. M1's `noChange` is answered the same way. A change set that is empty after step 4 is answered at once with the current commit: no list, no gathering, no M1 call, no status. The comparison is of every file the action would write, with `updated` left out. A flag the action would turn on, `protected` included, is a change. In OP4 an item equal to the stored list is left out, so its `updated` doesn't move.
- **WR6 What svapna sets.** The user never sends these:

  | Field | Value |
  |---|---|
  | `id` | `new_id(base)` for a new memory (M1 F3) |
  | `scope`, the folder | from the request's scope |
  | `author` | `user` for a new memory; otherwise kept |
  | `model`, `dreamLogic`, evidence | none for a new memory; otherwise kept |
  | `created` | now for a new memory; otherwise kept |
  | `updated` | now, on every memory and root the action rewrites |
  | `protected` | WR7 |
  | `immune` | `false` |

  "Now" is one reading of the injected clock per action, in whole seconds. A field the user may not send (`id`, `protected`, `author` and the rest of this table) never takes effect, whatever the params hold.
- **WR7 `protected`** (A15, M1 W7). It becomes `true` on a memory whose title, summary, hint, body or code references this action creates, restores or changes. A change of links or of the pin alone leaves it as it was. A `root.md` never has it. Nothing turns it off.
- **WR8 First memory in a scope.** The same commit adds that scope's `root.md` from M1's `new_root`.
- **WR9 Order of links.** Links the action doesn't touch keep their place. New ones go last, unless the action says where.

## The actions (OP), PR2

A `parent` is `root` or the id of a memory in the same scope. A parent in another scope is refused with `badParent`, since it wouldn't reach the memory from its own root (M2 LK5). In OP2, OP3 and OP6 to OP9, `id: root` is `unknownMemory`. A `parent`, `under` or `from` that is unknown, deleted or in `bench/` is `badParent` too.

- **OP1 `memory.create { base, scope, parent, draft }`** (Q1). Writes the new memory and an `open` link to it at the end of the parent's links.
- **OP2 `memory.edit { base, scope, id, draft }`.** `draft` holds every value as the user sees it, changed or not. `kind` must be the stored one, otherwise a plain -32602; the app never sends it. Changing a memory's kind isn't offered, since the deep dive doesn't list it. The scope can't be changed either. The daemon compares with the stored memory and sets WR6 and WR7 from what differs. When the pin is the only difference, the action word is `pin`. When only links differ, it is `relink`. Otherwise it is `edit`.
- **OP3 `memory.pin { base, scope, id, pinned }`.** Sets the flag and nothing else. Its action word is `pin` both ways.
- **OP4 `memory.relink { base, changes: [{ scope, id, links }] }`** (Q9 (a)). Each item gives one memory's or root's whole new link list, in order. 1 to 50 items, each memory once (WT4). It covers moving, reordering and adding or removing a link, `conflicts` links included, across the user scope and any project. `id: root` in a scope with no `root.md` is `unknownMemory`. WR8 makes a root only with a scope's first memory.
- **OP5 `memory.group { base, scope, from, title, summary, openWhen, entries }`** (Q9 add-on). Makes one `index` memory and moves the chosen entries under it, in one commit. The action word is `create`.
  - `from` is the parent whose entries they are, usually `root`. `entries` is 1 to 20 distinct ids that `from` links to with `open`. Anything else is `badEntries`.
  - The new memory has an empty body, and its `open` links are the entries in the order they had in `from`.
  - In `from`, the new memory takes the place of the first entry moved, and the others are removed. Other parents keep their links. Only the `open` links from `from` to the entries are removed.
  - An entry may be a user memory that a project's parent links to.
- **OP6 `memory.deletePreview { scope, id }`** returns `{ commit, linkedFrom, linkedFromMore, orphans: [MemoryRef], orphansMore, keepUnder? }`, for the dialog.
  - `linkedFrom` is as in RD4: the links the delete will remove (deep dive 8). `linkedFrom` covers the deleted memory only.
  - `orphans` is every memory in the scope that only this one leads to, by id, at most 200 (R21). A memory is an orphan when, without the deleted one, no path of `open` links inside its scope leads to it from the root.
  - `keepUnder` is the parent svapna suggests for them: the memory's own `open` parent nearest to the root, ties by id. Absent with no orphans.
- **OP7 `memory.delete { base, scope, id, orphans? }`** (R21, Q22 (a)). Removes the memory and every link to it, in every scope (A16), and writes its tombstone with M1's `Tombstone::for_node`.
  - `orphans` is what to do with the memories only this one leads to (M4-P2 (a), Paril 19 Dec). The dialog offers both, with keep chosen at first:
    - `{ kind: "keep", under }`: the orphans that the deleted memory linked to with `open` get an `open` link from `under`, in that order. If `under` itself had an `open` link to the deleted memory, they take that link's place; otherwise they go last (WR9). No `conflicts` link becomes `open`. What they lead to stays reachable through them. `under` can't be the deleted memory or an orphan (`badParent`).
    - `{ kind: "delete", count }`: they are all deleted too, each with its own tombstone and with every link to it removed.
  - If there are orphans and no choice, the answer is `wouldOrphan` and nothing is written. An `orphans` choice sent when there are none is ignored. `count` is the whole number of orphans the user was shown, cut or not. If it isn't the number now, the answer is `wouldOrphan` again, so nobody deletes more than they saw.
  - `root` can't be deleted (A14).
  - The text stays in the history (Q22 (a)). The words of the dialog are the deep dive's, under Q22.
  - A delete that needs more than 1,000 changes (M1 W1) is `tooManyChanges`.
- **OP8 `memory.restorePreview { scope, id, commit? }`** returns `{ commit, from, draft: MemoryDraft, droppedLinks: [{ to, rel, title? }], deleted, parents: [MemoryRef] }` (Q23 (a), A19).
  - `from` is the version used: `commit`, checked as in RD6, or the last `present` version when absent.
  - `draft` is that version, without links to anything that isn't in `nodes/` now. `droppedLinks` lists those, with the tombstone's title when there is one. A link is dropped when its target isn't in `nodes/` of the target's own scope.
  - For a deleted memory, `deleted` is true and `parents` is every memory or root that linked to it with `open` in that version's commit and still exists. `parents` holds only memories and the root of the same scope, ordered by their distance from the root in the current commit, ties by id. It may be empty; the user then picks any parent.
  - The kind comes from the version. For a memory that still exists, the pin is the current one.
- **OP9 `memory.restore { base, scope, id, from, draft, parent? }`.** Writes the draft as the memory's new text. `deleted` means the id has a tombstone. An id in neither `nodes/` nor `tombstones/` is `unknownMemory`. WR8 applies when the scope has no `root.md`. `draft.kind` must be the version's; otherwise a plain -32602. The user may have changed it first, to fix a repeated title or remove a code reference (A19, M2 CR7).
  - For a deleted memory, `parent` is required (`badParent` otherwise), an `open` link is added at its end, and the tombstone is removed in the same commit. For one that still exists, a `parent` is `badParent`, and its place doesn't change.
  - `from` must be a `present` version. `author`, `model`, `dreamLogic`, evidence and `created` come from it.
  - It is always `protected` (WR7). The action word is `restore`.
  - Only this one memory comes back. Memories deleted with it are restored one at a time.
- **OP10 `memory.acknowledge { live, last? }`** (A4, Q20). Accepts the outside change the user was shown (OC6). It follows OC5's order, gathering code-reference results as in WR3 for the references that are new against `last`, and calls M1's `acknowledge`. If the checker finds problems, it is `checkFailed` and memory stays held.
- **OP11 `memory.revert { live, last? }`** (Q20). Undoes the outside change the user was shown (OC6). Calls M1's `revert`: memory goes back to the last accepted commit, and the rejected one is kept. It needs no check, no secret list and no resolver, so it works however broken the change is. `noLast` when there is nothing to go back to.
- **OP12 `memory.startFresh { seen: { state, reasonKind? } }`** (M1-P4 (a)). Calls M1's `start_fresh`. The app asks first, saying that all memory will be set aside (M1 B2). `notAllowed` when M1 B1 doesn't offer it. If `seen` isn't the current state and reason, the answer is `notAllowed` with the status, before M1 is called. M1 still judges B1 under its lock. State and reason mean `state` and `reasonKind`: another `found` or `path` alone is no difference.
- **OP13 `memory.recheck {}`** ("Check again"; M1 S7). Looks for git again (UP5), then calls M1's `recheck`. Allowed in any state but `starting`, which is `notReady`.
- **OP15 svapna's own recheck** (Paril, 29 Dec 2026, issue 349). When memory is unavailable only because Windows refused to open a file (codes 5 and 32, after M1 Z37's short tries), the daemon runs M1's `recheck` by itself, at most three times: 1 minute after it saw the failure, 5 minutes after that try and 15 minutes after the next. It checks everything, as "Check again" does, without looking for another git. A check that read something wrong, a missing or old git and any other reason never start it. After the third try memory waits for "Check again". The count begins anew once memory was usable. Tasks started after a good recheck have memory again.
- **OP14 Their answers.** OP10 to OP13 answer with the new `MemoryStatus`. While `starting`, accept, undo, start fresh and check again answer `notReady`; the OC reads wait as other reads do (SV4). While `unavailable`, the OC reads, accept and undo answer `notHeld` with the status.

## The text the user types (NT), PR2

- **NT1 Line breaks.** In a body, CRLF and a lone CR become LF. Line breaks at the end are reduced to exactly one LF. A body that isn't empty and has no line break at its end gets one LF. A body of nothing but line breaks becomes empty (M1 F8).
- **NT2 A `+++` first line** would read as the end of the header. M1 refuses such a body, so M4 refuses the save first with `badBody`, and the app says why.
- **NT3 Pasted characters** (M4-P1 (a), Paril 19 Dec). Before anything is checked, U+00AD (the soft hyphen) is removed from every text field and the body. A tab becomes 4 spaces in a body and one space in a one-line field. The app shows no message about it.
- **NT4 Nothing else is changed.** No trimming, no Unicode normalisation, no shortening. Any other character M2 refuses comes back as `badCharacter`, with its field and place (M2 TX1). In a code reference nothing is changed except a soft hyphen in `symbol`. A tab in any of its fields is refused as typed.
- **NT5 One place.** The daemon does this, not the app, so every window stores the same text. The app shows what was stored by reading the memory again after the save.
- **NT6 Order.** NT3, then NT1, then NT2, then OP. So a body that only starts with `+++` after cleaning is still `badBody`.

## The secret list (SL), PR1

- **SL1 The list** (Q21 (a), A17, P-S24; M2 SE3). Built for each write, each acknowledge and each `memory.checkOutside`, and for the titles in `memory.outsideChange` (OC1), from the daemon's environment and the key store as they are then; a key stored before in this run stays on the list until svapna restarts (Claude C1 N5). It is P2.3 E3's list, from the same function that builds a command's: `svapna-agent` gives it a public form, so the two can't drift apart.
- **SL2 If it can't be built** (the key store can't be read), the action is refused with `secretsUnavailable`. OC1 isn't refused; it sends no titles. A shorter list is never used. Revert, start fresh and check again don't need it.
- **SL3 Held only for the call.** It isn't kept, logged, sent or put in an error. A refusal names the variable, never the value (M2 SE1).

## The checkout (CO), PR2

- **CO1 Which folder** (M2 GR2). For a project's code references the daemon gives M2 one of:
  - `None`: the user scope, a project with no record, a record with no root commits (not a git project), or a `lastKnownPath` that isn't there;
  - `Mismatched`: the folder is there but now belongs to another project;
  - `At(folder)`: the folder is there and is this project's.
- **CO2 Whose folder it is** is decided by P1.2's own matching. It calls the function issue #187's fix ships for this read, asking it to write nothing: no project record, no `lastKnownPath`, no ask. M4 adds no call form of its own and doesn't change M1 G8's list. If that can't tell (git fails or times out), every reference of the project is `unchecked { gitFailed }`, and M2 isn't called.
- **CO3 Once per request.** The answer is worked out once per project for each request, inside that request's deadline, and never under a memory lock (M2 GR10).

## Code references (CC), PR2

- **CC1 `memory.checkCodeRefs { projectId, commit?, id?, checkId }`** returns `{ commit?, refs, tips }` (P-K3, M2 ST4 to M2 ST7).
  - Without `id` it is the whole project's check: paths and commits, no symbol search, 20 seconds in all. The app asks after the view's first paint.
  - With `id` it is one memory's check, symbols included, 10 seconds in all. The app asks after that page paints.
  - `commit` is the one the view shows. Another one is `staleView`, with the current commit. With nothing accepted yet, `commit` is left out of the request and of the answer. A request with no `commit` is answered with empty lists only while nothing is accepted. Once there is a commit, it is `staleView` with that commit.
- **CC2 One reference.** `refs` is `{ id, index, atCommit, atTip, symbol, tip?, cause?, stale, commitGone }`: M2 ST6's states, with `stale` and `commitGone` worked out by the daemon as M2 ST6 defines them. `index` is the reference's place in the memory's list. `tip` is an index into `tips`, a list of `{ ref, commit }`, so a branch name is sent once. `refs` is ordered by id, then `index`.
- **CC3 Only a warning** (Q11 (a)). The result reaches the Memory View and nothing else. It is never stored, never shown to the agent and never blocks a save.
- **CC4 Never on its own.** The daemon never starts a check at start, at a task open or on a timer (A11).
- **CC5 `memory.cancelCheck { checkId }`** gives up a CC1 or OC5 request of the same connection. That request then answers `cancelled`. The git process stops only when nobody else waits for the same check (M2 ST7). `memory.cancelCheck` runs on the connection's own loop, doesn't count toward SV3's 8, and answers `{}`. A `checkId` is 1 to 64 ASCII letters, digits or `-`; anything else is a plain -32602. The app chooses it, unique among its running checks (`busy` if it isn't). An unknown one is ignored.
- **CC6 `memory.head { projectId }`** returns `{ branch?, commit }` for a new code reference: the checkout's current branch and commit (Q10, Q11; M2 GR8). A detached HEAD has no branch. If it can't be read, the answer is `noHead` with M2's cause, or `noCommits`. It finds the folder as CO does. `Mismatched` or no folder is `noHead`. A record with no root commits whose folder is there is still asked: an empty repo answers `noCommits`, a folder with no `.git` `noHead`.
- **CC7 When a save is refused for a reference** (M2-P1 (a), M2 CR7). The problem names the memory, the reference's index and the result, so the app can offer to remove that one. Removing it lets the save through.
- **CC8 Shared checks.** Sharing is M2 ST7's: only requests in flight for the same project and memory commit, never a kept answer. Each waiter keeps its own deadline and cancel. In a whole-project check `symbol` is M2's `notCheckedYet` unless M2 ST5 knows it. An `id` that is `root`, unknown or deleted is `unknownMemory`. With no references the answer is empty and no checkout is touched.

## Use counts and chat notices (CN), PR3

- **CN1 `memory.counts { scope }`** returns `{ tasks, items: [{ id, shown, listed, opened, declared }] }` (Q16 (a)). `tasks` is how many finished tasks were counted, at most 50. Each number is tasks, not calls. Memories with no use are left out. Ordered by id. A project's answer can hold ids of user memories its tasks used, since RC2's `opened` and `listed` carry no scope. The reader uses only the ids of the scope it asked for. No flag or judgement is sent.
- **CN2 The window** is M3 RC6's, through the function M3 ships (IF3). For a user memory it covers every project, so a project page asks for the user scope separately. A deleted chat's tasks count for the project that `deleted.json`'s `projectId` names too (M3 RC6, P1.2 S41). Use counts are the field's only reader. Any other reader, V2.5's dreams and purge included, needs its own spec line.
- **CN3 Read when asked.** The counts are worked out from `tasks.jsonl` on each call. There is no index or cache (P-S17). The app asks after first paint. A record that can't be read is skipped, with one diagnostics line per call, giving the number of records skipped.
- **CN4 `memory.chatNotices { chatId }`** returns `{ notices: [{ taskId, state, reasonKind? }], more }`: the chat's tasks that opened while memory was `held` or `unavailable`, from their start records (M3 PN6), newest task first, at most 200. Records that can't be read are skipped as in CN3. `reasonKind` is one of M1's reason names or M3's `readFailed`, and the generated union holds both.
  - Tasks whose reason is `gitMissing` or `gitTooOld` are left out (P2's exception). So are `notReady` tasks: they ran without memory for one task, and nothing needs the user.
  - The app asks when it opens a chat and when a new task starts in it, and draws the one-line notice at that task (P2 (a)). For a chat with no task yet it uses ST2.
  - No chat event carries this (M3 PN6), so a notice survives a window reload.
- **CN5 In every state.** CN1 and CN4 read task records, not memory, so they answer in every memory state. A chat with no tasks gives an empty list. An unknown chat is refused as `chat.get` refuses it. For `memory.counts`, a well-formed project id that no chat belongs to gives `{ tasks: 0, items: [] }`, never `unknownProject` and never a wait on memory.

## How the app must show it (DI), for M5

M4 sends raw text (WT3). These are the safety rules M5 builds to, and M5 adds none of its own (P-S15).

- **DI1 Escaped everywhere.** Every string M4 sends that isn't a closed value is shown with P2.6 P2's escaping: memory text, outside changes, code references, branch names read from a checkout, models, project paths and every problem field. Invisible, bidi and control characters show as visible marks. In a one-line value a line break and a tab also show as marks. That includes tooltips, accessible names, the divider line and the confirm dialogs.
- **DI2 Markdown bodies.** A body, and only a body, may be drawn as Markdown. The raw text is parsed, and every piece of text the formatted view draws is then escaped as DI1 says, text the parser made from a character reference included. There are no links, images or autolinks: each shows as its text and address, plain. Raw HTML, comments included, shows as text. Nothing is fetched and nothing can be clicked. The formatted view is used only when it leaves no part of the body out; otherwise the body shows as written.
- **DI3 Everything else is plain text:** titles, summaries, hints, snippets, history, diff lines and paths.
- **DI4 Edit boxes** show the raw text. When a value holds a character DI1 escapes, the escaped form shows under the box (as O9 E3).
- **DI5 Data, not instructions to svapna.** No text from memory starts an action, fills a command or opens an address.
- **DI6 The outside-change card** says that the text was not written by svapna. It shows the list, the diff and the problems under DI1, marks `cut`, `binary`, `lineEndingsOnly`, `capped` and `more`, and never hides that something was left out.
- **DI7 Whose words.** Text from memory never sits where svapna's own words sit without a visible difference. A title inside one of svapna's sentences is set off, and svapna's stand-in words for a missing title never look like a title.

## Errors (ER), PR1

- **ER1 One code.** A refused memory method answers -32011, "Memory refused", with `data: { reason, ... }`. It is a new error code beside -32010 (MD4). Three cases keep their old codes: malformed params (plain -32602), `unknownProject` (-32602) and a failure inside svapna (-32603).
- **ER2 Reasons.**

  | `reason` | With | From |
  |---|---|---|
  | `held` | `status` | M1 `held` |
  | `unavailable` | `status` | M1 `unavailable` |
  | `notReady` | | M1 `notNow { deadline }`; a deadline here; a write, accept, undo, start fresh or check again while `starting` |
  | `busy` | | SV3, CC5 |
  | `shuttingDown` | | UP6 |
  | `staleBase` | `commit` | M1 `staleBase` |
  | `staleView` | `commit` | CC1 |
  | `staleChange` | `status` | M1 `staleAcknowledge`; OC3, OC5, OP10, OP11 |
  | `notHeld`, `noLast` | `status` | M1 |
  | `notAllowed` | `status` | M1 `start_fresh` refused; OP12's `seen` |
  | `unknownMemory`, `deletedMemory` | | RD4, OP, CC8; M1 `notFound` |
  | `unknownVersion`, `unknownPath` | | RD6, OP8, OP9; OC3 |
  | `badParent`, `badEntries`, `badBody` | | OP, NT2 |
  | `wouldOrphan` | `count` | OP7 |
  | `tooManyChanges` | | OP7 |
  | `tooLarge` | | M1 `tooLarge` on a write |
  | `checkFailed` | `problems`, `more` | M1 `checkFailed` |
  | `outsideUnreadable` | `path?`, `what?`: `live`, `commit`, `path`, `tooLarge` or `invalidPath` | M1 `unreadable`, `tooLarge`, `invalidPath` at OC5 or an acknowledge; OC1, OC3, OC6 |
  | `outsideNewer` | `path` | M1 `newerFormat` at OC5 or an acknowledge |
  | `secretsUnavailable` | | SL2 |
  | `noHead`, `noCommits` | `cause?` | CC6 |
  | `cancelled` | | CC5 |

- **ER3 Failures inside svapna.** M1's `git` and `io` answer -32603, with one diagnostics line. So do `emptyChange`, `invalidChange`, `invalidPath` and `notCanonical` from a write, since M4 built that write: they are bugs. The diagnostics line follows LG2: no stderr, path, title or value. If the failure changed memory's state, ST2 carries it.
- **ER4 `MemoryProblem`** is M2's `Problem` with its detail spread into named fields: `{ code, path, scope?, id?, title?, field?, index?, limit?, actual?, codePoint?, offset?, name?, result?, cause?, what?, ids?, paths?, pathCut?, projectPath?, count? }`. `code` is M2's or M1's name. `scope` and `id` are read from `path` when it is a path of the repo's layout.
  - `what` is M2 `tooMany`'s, `cause` is the one inside `codeRefNotFound`'s unchecked result, and `paths` is M2 `duplicateId`'s (at most 20, each cut as ER5 says).
  - `offset` is in UTF-8 bytes of the field as cleaned. The app shows the character, not a position.
  - A root's problem has `id: root`.

  The words for each code are M5's.
- **ER5 Caps.** At most 200 problems on the wire, M1's parse errors first, then `more`. M2's `moreProblems` is never sent as a problem. Its count is added to `more`. `ids` holds at most 20; when it is cut, the problem's `count` is the whole number. A `path` is cut at 1,024 bytes. A cut falls on a character boundary, after `scope` and `id` are read from the path, and the problem says `pathCut`.
- **ER6 No text in a message.** The fixed `message` never holds params or memory text (P1.1 W4). `title` follows M2's rule, so a secret never rides in one.

## Records (LG)

- **LG1** M4 writes no chat or task record and no file of its own.
- **LG2 Diagnostics** (P1.1 L5). One line per memory method: its name, the outcome (`ok` or the reason's name) and the time taken. For a refused check, the codes and their counts. One line per tidy. No line holds an id from the params, a title, a path, a name from the secret list or any memory text. M1's own lines name the commits (M1 D2).

## Not in M4

- Any drawing, wording or badge (M5). The delete dialog's words are decided, under Q22.
- The format, storage and repair (M1), the rules and the resolver (M2), the slot, the tools and their records (M3).
- A write by anything but the user's click (Q1).
- "Delete forever" and taking all memory back to an earlier commit (Q22 (a), Q23 (a)).
- Removing a project's memory as a whole, moving a memory between scopes, and changing its kind.
- A search over memory text (Q12 (a)); only the title filter, in the app.
- A mark on a memory that holds a secret set after it was written. M2 left this to M4 to raise. In V2.4 the user types every memory, so it should be rare, and M4 doesn't propose it. V2.5 should look at it when dreams write.

## Must nots

- **XN1** No `memory.*` method is reachable from an agent's process, and no agent tool calls one. Nothing in `svapna-agent` holds a handle that can change memory.
- **XN2** No write without a `base`, and no accept, undo or check without the `live` and `last` the user was shown.
- **XN3** No write while memory is held or unavailable, except OP10 to OP13.
- **XN4** No resolver call, identity read or key-store read while M1's lock is held, shared or exclusive.
- **XN5** svapna puts no value from SL's list into an error, a problem, a status, a notification or a log line, and no title that holds one (M2, Errors). Memory text itself (a title, a body, an outside diff) is sent to the user's app as stored, through RD and OC only.
- **XN6** No content of an outside commit is sent except through OC, after a fresh check that it is the one held.
- **XN7** No memory method holds up another method of its connection, the pipe's start or a task's open beyond M3 PN4's bound.
- **XN8** svapna never acknowledges, reverts, starts fresh or deletes on its own.
- **XN9** No answer hides a cut: every capped list says how many are missing, or that some are.

## Acceptance checks

Through the daemon's test harness over the real pipe, with temporary svapna homes and fixture repos. No model calls and no network. Timing checks use generous bounds, best of three.

**PR1**
- **M4-A1 Start.** The first start makes the repo and sends `starting`, then `ok`. With a 5,000-memory fixture, the handshake and `chat.list` answer before memory is ready. A daemon with no git sends `unavailable { gitMissing }` and serves chats as before.
- **M4-A2 Callers.** A read from inside the agent job is refused with -32004 before anything is read. The methods this PR adds are on the relay's allow-list, and nothing else is added. PR2 asserts the same for a write, an acknowledge and its own methods, and PR3 for its own. A compile-fail test shows that `svapna-agent` can't call `write`, `acknowledge`, `revert`, `start_fresh`, `gc` or `recheck`.
- **M4-A3 Status.** An outside commit is seen at `getStatus`, and every connection gets one `held`. (At a write is PR2's, in M4-A11; at a task open is M3's test.) A new connection and a newly attached window get the latest status. A flood of changes leaves one queued notification. With a status held back in a fake publisher while the state moves on, the last one sent is always the current one. `dataFolder` is there only while `canStartFresh` is true.
- **M4-A4 Reads.**
  - The graph of a project with links into the user scope resolves every link in its own answer. A cycle and a shared memory appear once in the lists.
  - `linkedFrom` of a user memory names links from two projects and a root.
  - A memory's history shows create, edit, pin and delete, marks versions from an accepted outside range, and opens each `present` version. A commit outside that history is `unknownVersion`, the held outside commit included. A history with one oversized outside version shows it as `unreadable` and the rest as usual. `own` is right on a parent whose child was restored.
  - A project with a folder in the tree and no record can be read, with no `projectPath`. (Writing to it is in M4-A8.)
  - While held, every read serves the last accepted commit. While unavailable, every read is refused.
- **M4-A5 Outside change.** Added, removed and changed files are listed, with one entry outside the layout. A commit of 100,001 entries, one of 65 MiB and one with a 1 GiB file outside the layout each answer within the deadline and the caps, and can be reverted. A file that differs only in CR shows `lineEndingsOnly`. A `live` or a `last` that moved between the two calls is `staleChange`. With 1,001 files, `after` reaches the last one, and with 1,500 changed lines `skip` reaches the end. A path in `unexpected` is `unknownPath`. A title with a line break, one over the limit and one holding a key are left out, and so is every title when the key store can't be read. A path over 1,024 bytes is cut and says so.
- **M4-A6 Serving.** With a read blocked in a fake runner, `chat.cancel` on the same connection answers at once, over the pipe and through the relay. The ninth memory method is `busy`. Closing the connection gives up its reads. PR2 repeats this with a blocked check, which `memory.cancelCheck` then ends even when sent straight after it.
- **M4-A7 Tidy.** With the injected clock, and writes made through M1 in the test: no tidy while a loop runs or within 10 minutes of one, within 10 minutes of a write, while a writing or checking method runs, with no write since the last one, within 24 hours, or while memory isn't `ok`. A write made during a tidy counts toward the next. One runs otherwise, and a read during it waits and succeeds.

**PR2**
- **M4-A8 Each action** writes one commit with the expected files, trailers and `protected` flags, as golden change sets: create in an empty scope and under a parent; edit of text, of links only and of the pin only; relink across scopes; group from a root at its byte cap, with a user memory among the entries; delete; restore of a version and of a deleted memory. A delete in a project with no record. `id: root` is `unknownMemory` where OP says so. An action that changes nothing starts no gathering and sends no status.
- **M4-A9 Delete.** A user memory that two projects link to loses both links in the one commit. With orphans: no choice is `wouldOrphan`; `keep` leaves everything reachable, through a cycle too; `delete` removes exactly the set in the preview, with one tombstone each; a changed `count` is refused. A `conflicts` link to an orphan never becomes `open`.
- **M4-A10 Restore.** Links to a deleted and to a benched memory are dropped and listed. A deleted memory with no parent left needs one. A repeated title is refused, and passes once the draft's title is changed. A dead code reference is refused, and passes once removed.
- **M4-A11 Races.** Two windows saving at once get one commit and one `staleBase`. An outside commit is seen at a write: every connection gets one `held`, and the write is refused. A write while `starting` is `notReady`. The answer to a save reaches its connection before the status does. A repeated request after a lost answer is `staleBase`, never a second commit.
- **M4-A12 Accept and undo.** Accepting or undoing another commit than the one shown is `staleChange`, and so is either with another `last` (the case of two windows and a commit put back). Undo works from `absent` and from `foreign`; accepting them is `outsideUnreadable`. An outside commit that fails the checker stays held, with the same problems `checkOutside` listed, and can be undone. Undo works with the key store unreadable and with the project folder gone. A task opened while `checkOutside` runs isn't held up.
- **M4-A13 Text.** CRLF, a lone CR, trailing line breaks and an empty body store as NT1 says. A `+++` first line is `badBody`. Each NT3 case. A soft hyphen in front of a `+++` first line is removed, and the body is still `badBody`. A tab in a code reference is refused. A zero-width space is refused with its field and offset. A file over M1's 64 KiB is `tooLarge`. What `memory.node` returns after a save equals what was stored.
- **M4-A14 Secrets.** A held key and a token-named variable in a title, a body and a symbol are each refused by name. The value is in no error, problem, status, notification or log line (XN5). With the key store unreadable, a write is `secretsUnavailable` and stores nothing.
- **M4-A15 Checkouts.** Each CO1 case, and an identity read that fails. No project record changes. No checkout call runs while M1's lock is held, shown by a runner that records both.
- **M4-A16 Code references.** Whole-project and one-memory checks return M2's states. Two windows asking for the same check start one, and cancelling one leaves the other's answer. `head` on a branch, a detached HEAD, an empty repo and a missing folder.
- **M4-A17 Start fresh and check again** from each reason in M1 B1. After git is installed, with the search path changed after the daemon's start, check again gives `ok` with no restart. A `seen` that no longer holds is `notAllowed`, and nothing is moved.

**PR3**
- **M4-A18 Counts** match a hand count over fixtures with 51 tasks, several projects, a task with no `memory` section and a deleted chat's kept records, which count for its project too.
- **M4-A19 Notices.** Tasks opened while held and while unavailable are listed. Those with git missing or too old, and `notReady` ones, are not. Both PR3 methods answer while memory is held, unavailable and starting.

**Every PR:** golden JSON for each new type, fresh generated TypeScript, the `PROTOCOL_VERSION` WT5 names, and A1's golden verdict files unchanged.

## Contradictions and gaps in the sources

1. **"While no task is open"** (P-S14, M1 H1). A task stays open until it is finished, marked done, closed or discarded (P2.5 O1), and a user can leave one open for weeks. Read that way, the repo might never be tidied. HK2 reads it as "no loop is running or queued" (MD1). M3 PN4 says the tidy "runs only while no task is open", so a message sent during a tidy can meet it; PN4's 5 seconds bound that. Fable accepted MD1 with two more conditions (M4-8).
2. **"At most once a day"** (P-S14). Nothing on disk records the last tidy, and the daemon can stop with the app. HK2 counts within one daemon's life and needs a write first, so a day with several restarts can see more than one, each about a second (MD2, accepted).
3. **The card's problems.** The plan puts them in PR1. A correct list needs the resolver, so OC5 is in PR2 with the card's buttons.
4. **No way to ask without accepting.** M1's `acknowledge` runs the checker, but only as part of accepting. The card has to show problems before the user presses the button. Closed by M1 X3a (S-1).
5. **`Svapna-Restore`.** Deep dive section 9 puts it on every restore commit, and M1 C2 added it only when a tombstone was removed. Closed: M1 C2 now follows the deep dive (S-3).
6. **The secret list and "current values"** (P-S24). The daemon sees its own environment, which Windows fixes when a process starts. A variable the user sets later counts only after the daemon restarts. Commands have the same limit today (P2.3 E1, E3).
7. **Pasted characters.** M1 F8 only asks for one final LF, and M2 refuses tabs and soft hyphens outright (TX1, TX4). Nothing decided said who changes a paste that holds them. Closed by M4-P1 (a): M4 does (NT3).
8. **One base for all memory** (R20). Saving in one project makes an open draft in another stale. The app's reload keeps the draft, so the user presses Save again. A base per scope would avoid that, but M1's compare-and-swap is per commit.
9. **The spec's name.** The plan called this file `m4-memory-protocol.md`. It is `m4-memory-daemon.md`, and the plan now says so.

### For other specs

Items 1 to 3 are in the M1 spec as MR12 to MR18, with S-1 to S-5's other additions.

1. **M1:** `check_outside` (X3a; OC5). Done.
2. **M1:** `recheck` takes the git path to use from now on (UP5, OP13). Done, within UP5's limit.
3. **M1:** a `HistoryEntry` says whether the file is `present`, `removed` or `unreadable` at that commit, and `history` returns what it has read when its deadline passes (RD5). Done.
4. **M2:** a read-only `header(blob_id)` (RD8). Accepted (MD6); M2's spec gains it.
5. **M2:** its two lines for M4, on soft hyphens and tabs, are answered by M4-P1 (a): M4 changes both before the check (NT3). The checker still refuses both.
6. **M3:** it gets M1's `MemoryReader`, which is all its IF1 and IF4 ask for (UP2).
7. **M5:** DI; the reading order after first paint (CC1, CN1); keeping a draft over `staleBase` (WR2); the words for every reason and code. M5c also needs PR3: it draws the counts and the chat notices.
8. **P1.2:** nothing from M4. The project identity read is issue #187's function (CO2).
9. **P2.2:** `locate_git` gains a "look afresh" form (UP5).
10. **P2.3:** the public redaction list, one function for commands and memory (SL1). Its behaviour doesn't change.

## For Paril

**All three are decided:** Paril took the recommendation, (a), on each on 19 Dec. They are kept here with their options. Fable recommended (a) on all three.

**M4-P1. Characters in pasted text that svapna can't store.**
- *Part of svapna:* saving a memory in the Memory View, when text was pasted into it.
- *Why it came up:* memory refuses characters that can hide text (R5). Two of them are common in honest pastes. Web pages often hold soft hyphens: invisible marks that only show as a hyphen where a line breaks. Pasted code often holds tabs. Without a rule, the save fails over something the user can't see.
- *Options:*
  - (a) svapna fixes both while saving: soft hyphens are removed, a tab becomes 4 spaces (one space in a one-line field). No message. The saved text can differ slightly from the paste, for example in a Makefile, where tabs matter.
  - (b) The same, with a quiet line after the save: "svapna replaced tabs and removed hidden hyphens." The user knows why the text changed. The line shows only on a save where something was changed.
  - (c) Refuse the save and name the character. Nothing changes unseen, but the user has to find and remove something invisible.
- *Recommendation: (a).* A memory is a note, not a file to run, and the saved text is on screen right after. Fable agrees, and notes that (b) is cheap if Paril would rather be told. Antigravity preferred (b).
- **Decided: (a)** (Paril, 19 Dec). Used in NT3.

**M4-P2. Deleting a memory that others hang from.**
- *Part of svapna:* Delete in the Memory View.
- *Why it came up:* every memory must be reachable from the top of the tree. Deleting a heading would cut off the memories listed only under it, and the checker refuses that. R21 left it to this spec to say what the user is offered.
- *Options:*
  - (a) The dialog lists them and offers two choices: keep them, moved up to where the deleted memory was (chosen at first), or delete them too.
  - (b) Only keep them, always moved up. One less choice. Clearing out a whole heading then takes one delete per memory.
  - (c) Refuse, and ask the user to move them first. Simplest to build, and the most steps for the user.
- *Recommendation: (a).* Nothing is lost by default, and a whole branch can still go in one step. If moving them up would break the top level's size cap, the save is refused, and the user can delete them or group them first.
- **Decided: (a)** (Paril, 19 Dec). Used in OP6 and OP7.

**M4-P3. Memory of a project that has no chats left.**
- *Part of svapna:* the sidebar and the "Memory" page.
- *Why it came up:* a project's Memory View opens from its sidebar group, and a group exists only while the project has chats. When the last chat is deleted, the memory is still kept, but there is no way to open it.
- *Options:*
  - (a) The "Memory" page at the foot of the sidebar also lists projects that have memories but no chats, by folder, each opening its Memory View.
  - (b) Nothing in V2.4. Starting a new chat in that folder brings the group and its memory back.
  - (c) The "Memory" page lists every project. One place for everything, and a second way to reach the same pages.
- *Recommendation: (a).* A small list, shown only when it is needed, and no memory svapna holds is out of the user's sight. `memory.scopes` (RD2) serves (a) and (c). Under (b) it is dropped.
- **Decided: (a)** (Paril, 19 Dec). Used in RD2.

## Settled by the reviewer

Fable, 19 Dec 2026 (`fable-m4m5.md`). All of it is on Paril's veto list.

### The planner's defaults

| | Default | Ruling |
|---|---|---|
| MD1 | The tidy waits for no running or queued loop, not for no open task (HK2) | Accepted, with M4-8's two conditions. Read literally, P-S14's "no task open" may never tidy |
| MD2 | The time of the last tidy is kept in memory only (HK2) | Accepted. A second tidy in a day costs about a second; a `lastGc` on disk would change a persisted format |
| MD3 | Memory methods run beside the connection's loop, 8 at most (SV2, SV3) | Accepted, with M4-7's ordering. A second pipe connection would need its own C1 check, handshake and relay state |
| MD4 | A new error code, -32011, with its own data type (ER1) | Accepted |
| MD5 | One method per action (WT) | Accepted. Exact types per method, and each can be refused alone |
| MD6 | Headers come through M2's cache by blob id (RD8) | Accepted. M2 gives a read-only `header(blob_id)`; a miss falls back to M1's read without filling the cache |
| MD7 | The diff reuses A3 S6's function and cut (OC3) | Accepted, with M4-4's `skip`. TQ7 replaced the cut |
| MD8 | `updated` moves on every rewritten memory and root, parents included (WR6) | Accepted. `updated` is when the file last changed |
| MD9 | Chat notices are read on request from the start records (CN4) | Accepted. M3 PN6 says chat events never carry it |
| MD10 | Numbers: 10, 20 and 40 seconds; 10 minutes and 24 hours; 200, 1,000, 50 and 20 items; 4 MiB | Accepted |

### Fable's findings

| Item | Where |
|---|---|
| M4-1 (M3 gets a handle that can only read) | UP2, XN1, M4-A2 |
| M4-2 (the check takes no exclusive lock) | OC5, M4-A12 |
| M4-3 (titles and paths of an outside change are checked and bounded) | OC1, M4-A5 |
| M4-4 (everything in an outside change can be reached) | OC1, OC3 |
| M4-5 (`last` goes with `live`) | OC6, OP10, OP11, XN2 |
| M4-6 (what XN5 promises) | XN5 |
| M4-7 (the answer before the status) | SV2, OP14 |
| M4-8 (two more conditions on a tidy) | HK2 |
| M4-9 (four refusals with no answer) | ER2, WR3, OP, OP2 |
| M4-10 (group's action word; `own`) | OP5, RD5 |
| M4-11 (one unreadable version) | RD5, M4-A4 |
| M4-12 (a project with no record) | WT1 |
| M4-13 (the listener; the limit on a newly found git) | UP4, UP5 |
| M4-14 (the identity read is issue #187's function) | CO2 |
| M4-15 (small fixes) | XN4, ER4, SV6, OP7, ST1, WT6, OC1, M4-A6 |
| M4-16 (display words) | DI1, DI2, DI7 |
| M4-17 (notes) | below |
| S-1 to S-5 (M1) | M1 MR12 to MR18 |
| S-6 (`seen`) | OP12 |

M5's eight "For M4" items: 1, 3, 6 and 8 are in M4-15, 2 in M4-10, 4 in M4-16 (without escaping before parsing) and 5 in M4-3. Item 7 was declined: `memory.chatNotices` stays in PR3.

**Notes,** which change no rule:
- `updated` can be up to 30 seconds earlier than the commit's own time. Nothing compares the two.
- With many chats, a user memory's counts may pass 10 seconds and show nothing.
- M1's acknowledge reads up to 64 MiB under the exclusive lock, so a task opened meanwhile can run without memory.
- Restoring an outside version that carries evidence or a dream author can be refused with nothing the form can fix. It is safe.
- A refused save leaves loose objects that count toward no tidy. The next successful write brings one.
- While memory stays held, every new task gets its own notice (P2 (a), read literally).
- An outside change that holds one of the user's keys shows that key in the card's diff, on the user's own screen. The check then refuses to accept it and names the variable.

### Antigravity's findings, triaged by Fable

| Item | Outcome | Where |
|---|---|---|
| AG-M4-1 | Rejected: C1 closes such a connection before its hello. SV1 now says so | SV1 |
| AG-M4-2 | (a), (c) accepted; (b) rejected, M1 E5 already bounds the read | OC3, OC5, OP10 |
| AG-M4-3 | Accepted | CC5, SV2 |
| AG-M4-4 | Accepted: one publisher | ST2, M4-A3 |
| AG-M4-5 | Accepted | OC6, ER2, M4-A12 |
| AG-M4-6 | Accepted | OP5 to OP9 |
| AG-M4-7 | Accepted | WT2 |
| AG-M4-8 | Accepted | CN4, ER5 |
| AG-M4-9 | (d), (e) accepted; (a), (b) rejected, M2 SZ4 keeps answers far under 4 MiB | SV3, WT4 |
| AG-M4-10 | Accepted | WR2, OP13, RD1, CN5 |
| AG-M4-11 | Accepted | WT1, CC6 |
| AG-M4-12 | Accepted: the second look finds a newly installed git | UP5, M4-A17 |
| AG-M4-13 | (a) to (c) accepted; (d) is M4-P1, decided as (a) | NT4, NT6, ER4 |
| AG-M4-14 | Accepted | DI1, DI6 |
| AG-M4-15 | Accepted | SL1, WR5, ER3 |
| AG-M4-16 | Accepted | HK2, HK4 |
| AG-M4-17 | Accepted | CC8, SV4 |
| AG-M4-18 | Accepted | M4-A2, M4-A3, M4-A6, M4-A7, SV5, WT5 |
| AG-M4-19 | Accepted | RD4, OP6, RD7, CN1, CN4, CC2, ER4, ER5, OC3, WR4, RD6, CN3 |

### The test agent's questions, ruled by Fable

19 Dec 2026 (`fable-m4m5-testq.md`). TQ5, TQ7 and TQ8 changed the tested default; the others confirmed it.

| Item | Where |
|---|---|
| TQ1 (an unknown, deleted or benched parent) | OP |
| TQ2 (the user scope is always listed) | RD2 |
| TQ3 (badly formed values) | WT7 |
| TQ4 (`moreProblems`) | ER5 |
| TQ5 (what OC1 and OC3 can't read) | OC1, OC3, ER2 |
| TQ6 (`capped`'s names) | OC1 |
| TQ7 (a cut never ends inside a line) | OC3 |
| TQ8 (answers while `starting` and `unavailable`) | OC, OP14, ER2 |
| TQ9 (a `parent` for a memory that still exists) | OP9 |
| TQ10 (what the 64 KiB counts) | WT4 |
| TQ11 (a body with no final line break) | NT1 |
| TQ12, TQ13 (`id: root`) | OP4, RD5, RD6 |
| TQ14 (code references with nothing accepted) | CC1 |
| TQ15 (a write's own reads) | SV4 |
| TQ16 (what counts as no change) | WR5 |
| TQ17 (a failed tidy) | HK3 |
| TQ18 (fields the user may not send) | WR6 |
| TQ19 (`reasonKind`) | CN4 |
| TQ20 (`checkCodeRefs` with no `commit`) | CC1 |
| M1 tests Q42 (`at` is optional) | RD5 |

### Carried from earlier reviews (on Paril's veto list)

| Item | Where |
|---|---|
| R9 (a moved `live` is noticed) | ST3, M4-A3 |
| R20 (writes from the app only, each with its base) | SV1, WR2 |
| R21 (what a delete offers) | OP6, OP7, M4-P2 |
| A4 (acknowledge names the commit shown) | OP10 |
| A5 (no writes while held or unavailable; reads serve the accepted commit) | RD1, WR3, XN3 |
| A10 (the repo is made at daemon start) | UP1 |
| A11 (references are checked when the view opens, and only warn) | CC1 to CC4 |
| A15 (`protected` covers text only) | WR7 |
| A16 (a user memory's links in every project) | RD4, OP7 |
| A17 (redaction values) | SL |
| A19 (deleted list; dropped links; fixing before saving; the cycle stop) | RD3, RD7, OP8, OP9 |
| P-S1 (bounded reads of an outside commit) | OC1, OC2, M4-A5 |
| P-S6 (the card's diff; the staleness read; the fill from HEAD) | OC, CC1, CC6 |
| P-S7 (start-up in PR1) | UP |
| P-S8 (git missing or too old is a reason) | ST1, ST4 |
| P-S13 (P2.6 L1's allow-list) | WT5 |
| P-S14 (`gc` scheduling; the lock is M1's) | HK, UP2 |
| P-S15 (M4 holds every safety property of what M5 shows) | DI |
| P-S16 (no checkout call under the lock) | WR3, XN4 |
| P-S17 (counts last, with no index) | CN1 to CN3 |
| P-S18 (every method behind C1; the card shows the problems) | SV1, OC5 |
| P-S20 (one change set per action; a stale base offers a reload) | WR1, WR2 |
| P-S23 (a link to a deleted memory) | RD4, RD7 |
| P-S24 (values per write, none at start) | UP3, SL1 |
| P-K3 (symbols only for an open memory, after paint) | CC1 |
