# Spec D1: dream state, the redo log and recovery

**Status:** reviewed by Fable, 22 Dec 2026; every settled fix is applied and listed under "Settled by the reviewer". Paril approved it on 23 Dec 2026, with the merge of PR 282.

**Package:** D1 of V2.5 (issue #141). **Decided design:** [dreams.md](../deep-dives/dreams.md) sections 4, 9, 11 and 14, items S6, S7, S13, S25 and Q21. **Builds on:** M1 (`MemoryRepo`, W2 to W5, X6, K, S3), P1.1 (one daemon per home), P1.2 (ids D4, whole files R5 and R3-2, JSONL R1 to R4, lock retries R6, the injected clock S10), P2.1 R5 (svapna home).

## What this package delivers

A new crate, `svapna-dream`, that keeps everything a dream needs between nights, and makes one dream either happen completely or not at all.

- Plain files in `dreams\` hold runs, candidates, waiting instructions and the ledger.
- A run writes its whole outcome to `result.json` before anything moves. Then memory gets its commit, then the other files are updated, then the run is marked applied.
- After a crash at any point, the next start finds out whether the dream happened. If it did, the remaining files are updated. If it didn't, nothing was changed, and the model answers already paid for are kept for the next attempt.
- Everything else that changes these files goes through the same door, so a paused dream never overwrites what the user did meanwhile.

D1 makes no model call, reads no chat and decides nothing about what is learned. It has no caller in shipped code: D6 wires start-up and runs, D9 and D10a the user's changes.

**PRs:** PR1 is MA (the additions to M1 and the store). PR2 is the rest.

## Files (F)

- **F1 Layout.** `svapna-store`'s layout functions build these paths, from validated ids only:

  ```
  <svapna home>\dreams\
    runs\<runId>\meta.json
                 observations.jsonl, debates.jsonl
                 note.json, result.json, applied
    candidates\<projectId>.json, candidates\user.json
    pending\<projectId>.json, pending\user.json
    ledger.jsonl, ledger.jsonl.torn
    ledger.snapshot.json
  ```

  - `<runId>` is a lowercase UUIDv7 (P1.2 D4), from the injected clock, so run folders sort by time.
  - `user.json` holds what is meant for user memory, which belongs to no project.
- **F2 Whole files.** `meta.json`, `note.json`, `result.json`, `applied`, the candidate and pending files and the snapshot are written whole: a flushed temporary file renamed over the old one (P1.2 R5). Each starts with `"v":1`. `recover()` deletes D1's own temporary files left by a cut, known by their name pattern and only for names D1 writes in that folder. Any other name D1 doesn't know is ignored and left.
- **F3 Version.** A `v` above 1 in any file D1 reads, the snapshot included, makes dream state `unavailable { newerFormat { path } }`. Nothing is written over it. No dream state exists on a user's machine before dreams are switched on, so until then a package may change these formats without raising `v`. After that, a new event kind raises the line's `v`, so an older svapna reports `newerFormat` and not `damaged`.
- **F4 Read caps.** Every read is bounded: `meta.json` and `applied` 64 KiB, `note.json` 1 MiB, `result.json` and each candidate and pending file 8 MiB, one JSONL line 256 KiB without its line end, the snapshot 64 MiB. The ledger is read line by line and has no total cap. A file over its cap is `unavailable { damaged { path } }`; a snapshot over its cap isn't used (L6). A write that would pass a cap is refused with `tooLarge { path }` before anything is written. A blank line in a JSONL file isn't svapna's, so it is damage.
- **F5 Links.** Before D1 opens a file or lists a folder, it checks through an open handle that `dreams\`, each folder below it on the way and the file itself are not reparse points, and that the file has one link. svapna home itself may be a link (M1 Z14). A failure is `unavailable { guardFailed { path } }`, and nothing is read or written. Deleting never follows a link (M1 K2's `remove_entry`).
- **F6 Missing files.** `dreams\` and its folders are made when first needed. A missing candidate or pending file is an empty one, and so is a missing ledger without a snapshot. A ledger that is missing beside its snapshot, or shorter than the snapshot's `len`, has lost lines: `unavailable { damaged { path } }` with the ledger's path. The same goes for a ledger that got shorter while svapna runs, seen before the next line is added. Nothing is written, so a ledger that comes back works again, and "Start dreams fresh" is the way out (Paril, 29 Dec 2026, issue 347). A missing or unusable snapshot beside its ledger is rebuilt (L6).
- **F7 No text in the ledger.** Ledger lines hold ids, dates, numbers and fixed words, never anything a user, an agent or a model wrote.

## The run folder (R)

- **R1 One open run.** A run is open from `begin` until it is applied or dropped. There is never more than one open run in a home. While one is open, `begin` returns that run, marked `resumed`.
- **R2 `meta.json`:** `{"v":1,"run":"<runId>","trigger":"schedule|now","startedAt":"<RFC 3339 UTC>","ended":null}`. When the run ends without happening, `ended` becomes `{"at":"<time>","why":"<word>"}`, where the word is `cancelled` or `empty`.
- **R3 What a folder means.** The first line that fits counts:

  | The folder has | The run is |
  |---|---|
  | `applied` | done |
  | `meta.json` with `ended` set | dropped |
  | `result.json` | in doubt until X2 decides |
  | a usable `meta.json` | open, nothing changed yet |
  | nothing, or only a temporary file of `meta.json` | leftovers of a cut `begin`: the folder is removed |
  | anything else | `unavailable { damaged { path } }`, and it is left: it may hold paid answers |

- **R4 Traces.** `observations.jsonl` and `debates.jsonl` are append-only JSONL (P1.2 R1 to R4). They hold each model answer once it is whole, so a resumed run doesn't pay for it again. Each line has a `key` chosen by the caller, and `chats`, the ids of the chats it rests on (D10a CD3). `stored(key)` returns the first line with that key. Their other fields belong to D4 and D5.
- **R5 Trimming.** `trim(now)` works on runs that ended 90 or more calendar days ago. It deletes `observations.jsonl` and `debates.jsonl` with their `.torn` files, and keeps `meta.json`, `note.json` and `applied`. The time is `at` in `applied` or in `ended`. An open run is never trimmed. D6 calls it.

## The ledger (L)

- **L1 A line:** `{"v":1,"key":"<key>","at":"<RFC 3339 UTC>","by":"<runId>|user|svapna","event":{...}}`.
- **L2 Keys.** A key says what the event is about: its kind, then the ids and dates that make it unique, joined by `:`. It is 1 to 200 bytes of `a-z`, `A-Z`, `0-9`, `-`, `_`, `.` and `:`. Applying an event whose key is already in the ledger does nothing, whatever its other fields say. In one list, the first of two equal keys wins. A key starts with its event's `kind` and `:`, else the change is refused.
- **L3 Events.** Later packages add kinds; each is listed in its PR. An unknown kind in the file is `damaged`, never skipped. `chat` and `task` are lowercase UUIDs, and `message` is the message's `seq`.

  | `kind` | Fields | Meaning |
  |---|---|---|
  | `watermark` | `chat`, `seq` | the chat is read up to this message |
  | `scoreSet` | `node`, `value`, `day` | the score becomes this |
  | `score` | `node`, `delta`, `day` | the score changes by this |
  | `bench` | `node`, `state`, `since`, `from`, `until` or null | the node's bench state: `none`, `probation`, `deletion`, `stale` or `regression`. All three are days: when it went on, from when its days count (D7 E1), and its end |
  | `strike` | `node`, `task`, `day` | a task blamed the node |
  | `fresh` | `day`, `base` | the state was started fresh (SF3) |
  | `placesRead` | `base` | the user's places from before that fresh start, or from before the newest dream when a deleted ledger began anew, are in the ledger (SF3) |
  | `source` | `node`, `chat`, `task`, `message`, `day`, `origin` | one source of the node (S25), a memory or a candidate; `day` and `origin` are for D7 RP3. `task` is null for a `/remember` sent before the chat's first task. A line of the preferences box is in no chat, so it has no such event |
  | `partFailed` | `chat`, `from`, `to` or null, `day` | a part of the chat couldn't be read in that night (D4 RD6); `to` is null when the chat's file can't be read |
  | `partSkipped` | `chat`, `from`, `to` or null | the part is given up on; null stands for all that follows |
  | `cause` | `task`, `cause`, `node` or null | why the task went wrong (D4 R4); a node only with the cause `memory` |
  | `notWorking` | `node`, `task` | the memory was in front of a corrected task that needed it (D5 GR9) |

- **L4 Numbers.** Scores and deltas are whole thousandths of a point, so 0.125 points is `125`. There is no floating point. A score is kept between 0 and 100,000 after every event.
- **L5 The state** is the events applied in file order. A watermark only moves forward: a lower `seq` changes nothing. `score` on a node with no score yet is refused before it is written, with `invalidChange`; found in the file, it is ignored.
- **L6 Snapshot.** `ledger.snapshot.json` holds the state after the first `len` bytes of the ledger, with `len` and the key of the line that ends there. It is used only if the ledger's line ending at `len` has that key; the lines after it are then applied. With another key there, the state is rebuilt from the whole ledger; a ledger shorter than `len` is damage (F6). The same key on two lines can only come from outside svapna, and a snapshot reader can't notice it; that is accepted under Q21. It is written after each apply, and a failure to write it is only logged.
- **L7 Appending.** A run's lines carry `result.json`'s `at`, so applying again days later writes the same bytes. All lines of one apply are written in one call and flushed to disk before D1 goes on. A torn last line is skipped on read, and cut to `ledger.jsonl.torn` before the next append (P1.2 S4). Any other bad line makes dream state `unavailable { damaged { path, line } }`.
- **L8 Knowing the keys.** The first change after a daemon start reads the whole ledger once and keeps a 16-byte hash of each key. Reading the state alone uses the snapshot.

## Candidates and waiting instructions (N)

- **N1 File:** `{"v":1,"items":{"<id>":{...}}}`, ids in byte order. An id has the form of a memory id (M1 F3).
- **N2 Item.** D1 knows two fields: `id`, equal to its key, and `chats`, the ids of the chats its evidence comes from (empty for the onboarding form). Everything else is kept as it is and belongs to D5 and D9. An item without these two fields is damaged.
- **N3 Changes** are `put { store, scope, id, item }` and `remove { store, scope, id }`, where `store` is `candidates` or `pending`. A put replaces the whole item. Removing one that isn't there does nothing. So applying a change twice gives the same file.
- **N4** A file whose last item is removed is deleted.

## The one commit point (C)

- **C1 Locks.** Two locks live in `DreamState`. The **run lock** lets one caller work on the open run. The **state lock** covers every change of the files in F1 except the traces. `read()` takes neither: it gives a copy of the state held in memory, published after each apply, so a task start never waits for a commit.
- **C2 Lock order.** State lock first, then M1's repo lock inside M1's calls. No code that runs under M1's lock (its hook, its listener) may call D1, and no caller may hold M1's lock when it calls D1. The one exception is the step `commit` passes to `at_live` (MA2): it only writes `result.json`, and it takes no lock, since its caller holds the state lock already. The state lock is never held during a model call.
- **C3 `result.json`:** `{"v":1,"run":"<runId>","base":"<commit>","memory":true|false,"at":"<time>","changes":[...]}`.
  - `changes` holds ledger events with their keys, and N3's changes. It never holds the bytes of a memory file.
  - `memory` says whether the run also commits to memory.
- **C4 Commit.** `Run::commit(base, build)`, all under the state lock:
  1. Refuse with `unapplied { run }` if an earlier result still waits (X4). Refuse with `memory(...)` unless memory is `ok`.
  2. Call `build` with the current state. It returns the state changes, the memory change set if any, and the note. It sees what the user did during a pause, and leaves out what no longer stands. It makes no model call.
  3. Check the changes against L2 to L5, N1 to N3 and F4. A bad one refuses with `invalidChange { detail }`. With no change and no note, the run ends as `empty`. A note alone is applied as a run with `memory` false and no changes.
  4. Write `note.json`.
  5. **With memory changes:** write `result.json`, then call `write_run` (MA1). **Without:** write `result.json` inside `at_live(base)` (MA2), so memory is still at `base` when the file appears.
  6. Apply (C5).

  It returns `applied` or `empty`. When the commit was made and the apply failed, it returns `unapplied { run }`, so the caller never builds again (C7).
- **C5 Apply,** in this order: the ledger lines whose keys are new (L7), each candidate file, each pending file, then `applied` (`{"v":1,"at":"<time>"}`). Then `result.json` is deleted, since it can hold quotes from chats and is no longer needed, and the snapshot is written. A failure of either of these two is only logged, and the next `recover()` or `trim` deletes a leftover `result.json`.
- **C6 When memory refuses.** If step 5 fails, memory didn't move (MA1's `moved: no`) and M1 has no `pending` entry left (MA5), `result.json` and then `note.json` are removed, the run stays open, and the caller gets M1's error:
  - `staleBase`: the user edited memory. D3 builds again on the new base, from the stored answers.
  - `checkFailed`: D3 puts the failing items back among the candidates and builds the rest again.
  - `held` or `unavailable`: the run waits, and is resumed after the user has answered (S7).

  If writing `result.json` inside `at_live` reports an error, D1 looks at the folder: a whole `result.json` means the commit point was passed, and C5 goes on.

  If M1 can't say whether `live` moved (`moved: unknown`), or still has a `pending` entry, the run is in doubt: X2 decides at once, or X4 holds. With a `pending` entry left, M1's own repair would finish the commit at the next start (M1 K7), so removing `result.json` would leave memory with the dream and the other files without it.
- **C7 An apply that fails** part-way (a full disk, a locked file) leaves the run in doubt with its commit made. C5 starts again from its first step at the next call (X4). Every step is safe to repeat.
- **C8 A handle can be out of date.** Another call may finish or reopen a run in doubt (X4) while the dream still holds its `Run`. So every method of `Run` first looks at the folder again (R3) under the state lock, and returns `unapplied` or `ended` when that is what it finds.
- **C9 Shown only when done.** Nothing outside D1 sees a run's note before `applied` exists.
- **C10 Everyone else.** `change(by, f)` is the only other way to change F1's files. Under the state lock it gives `f` the current state, checks the changes `f` returns as C4 step 3 does, and applies them as C5 does, without a run folder. A cut can leave the ledger ahead of the other files. The caller orders its changes so that asking again finishes the job. D9's list is part of this crate and has two more ways in, never exported: one like `change` whose `f` also sees which ledger keys are known, may refuse, and may write D9's own record or file first; and one that only looks. A `pending\` file changed from outside while svapna runs isn't read again: the next change writes svapna's own copy over it (D9 C4). Candidate files are.

## Recovery (X)

- **X1 When.** `recover()` runs at daemon start, after memory's own repair (M1 K) and before any dream, memory write or cleaning after a chat delete. The pipe, the chats and the tasks don't wait for it. D6 ST wires this. When memory later leaves `unavailable` or `held`, D1's next change tries again (X4), so D1 needs no listener. Memory writes don't wait for it: `find_run` still finds the commit after later writes.
- **X2 Did it happen?** For the run in doubt:
  - `memory` is false: yes, also while memory is `unavailable`, since no fact about memory is needed. The rename of `result.json` was its commit point.
  - `memory` is true: yes, if `find_run` (MA3) finds a commit of this run between memory's trusted commit and `base`. A "no" counts only while memory is `ok` and M1 has no `pending` entry (MA5), both before the walk and after it. The walk may take 30 seconds in `recover()` and 5 in any other call. While memory is `held`, the outside change may sit on top of the dream's commit, so only a "yes" counts.
- **X3 Then.**

  | The answer | What recovery does |
  |---|---|
  | It happened | C5, from its first step |
  | It didn't | remove `result.json`, then `note.json`. The run is open again with its answers, also when memory was started fresh: the answers are about chats, and `commit` takes a new `base` |
  | It can't be told yet, for a run with memory changes: memory is `unavailable`; or `held` with no "yes"; or a `pending` entry is left; or `find_run` is `unclear` for lack of a trusted commit | nothing yet. `recover()` returns `waiting` |

  `unclear` because of a read that may work later (a deadline, a locked file, a dead reader) waits. `unclear` for any other reason, with memory `ok` and no `pending` entry, counts as "it didn't": the run is reopened, with one diagnostics line. Building again is safe, because it reads live memory, a candidate already in memory counts as promoted (D3), and every event is keyed.

  Recovery never writes to memory and never calls a model.
- **X4 While a run is in doubt,** `begin`, `commit` and `change` first try X2 and X3 once. If that doesn't settle it, they refuse with `unapplied { run }`. Reads give the last whole state; after a restart, the state on disk. Memory itself keeps working.
- **X5 An applied run is never applied again,** even if its `result.json` is still there. So a deleted chat's candidates can't come back.
- **X6 Several runs** without `applied` or `ended` can only come from outside svapna. Those that happened are applied, oldest first. The newest of the rest stays open, and the older ones are left as they are until it ends.

- **X7 What is checked at load.** Besides the ledger, the items and each run's folder, loading reads the traces of an open run and checks the changes of a run in doubt as C4 step 3 does. Damage there makes dream state `unavailable`, so there is a way out (SF1). A damaged trace of a run that is over only makes `spent` fail, so no model call is made for the nights it counts for.

## Starting fresh (SF)

The way out when dream files are damaged or were written by a newer svapna (D1-P1). It is the only thing in D1 that gives up what is stored, and only the user can ask for it (D10a SM). It comes with PR2.

- **SF1 `start_fresh(seen)`** works only while dream state is `unavailable` with `damaged` or `newerFormat`, `seen` is that same reason, and memory is `ok`. Otherwise it is refused with `notAllowed`, or with `memory(...)`; while a run holds the run lock, with `busy`. The state is judged anew under the locks, so files repaired by hand in the meantime are kept. For `guardFailed`, a link in the way, there is no fresh start: the page names the folder.
- **SF2 What it does,** under both locks: `dreams\` is renamed to `dreams.broken-<time>\` in svapna home, with M1 B3's form of the time and its `-2` when the name is taken, then a new `ledger.jsonl` is written with one line, `fresh`. If the rename fails, nothing has changed. After a cut between the two, `recover()` finds that the newest set-aside folder has no `fresh` line of its time, and writes it before anything else, with the folder's time and day. When memory isn't `ok` at that moment, `recover()` returns `waiting`, `status()` says `inDoubt`, and nothing is written until it is. Then the state is `ready` and empty.
- **SF3 The line:** key `fresh:<time>`, fields `day` and `base`, memory's commit at that moment. `read()` gives all three to the packages that need them. What lies before it is over:
  - commits up to `base` are not worked through again: no reject, undo or cleaning is applied from them (D10a SM5), no act of the user is read from them (D7 US1), and D8 begins its windows anew. One thing is read back, once, on the first night after it: which memories stand where the user put them. A place is the user's when the last commit that changed what links to the memory was theirs, over memory's whole history, a dream's commits included. It is known before anything moves that night (SF5), and the line `placesRead` says that it was done (Paril, 29 Dec 2026, issue 347). The same is done on the first night of a new ledger when memory has a dream's commit already, since someone deleted the whole `dreams\` folder: then up to the newest of those commits, and what lies before that one is over as before a fresh start;
  - words typed before it cost no memory any points or strikes. They can still teach something new, or be evidence for what is there;
  - a `/remember` record from before it makes no item (D9 C1), since an item the user removed would come back. It adds no source to another item either. The lines of the preferences box do make items, at once, with a new id and the time of the fresh start, also a line whose item the user had dropped.
- **SF4 The night's budget.** What was spent tonight stood in the files that were set aside, so this night (D6 S1) counts as used up: `spent` says the night is full when a `fresh` line lies in it. The next model call comes after the next 22:00, and the cap holds.
- **SF5 Scores** begin at 50 (D7 NU4). In `bench/`, a file from before `base` that was live once, by memory's history, was hidden for its stale code: the next dream brings it back (D3 `unbench`) with 50, also when the user edited it. Any other file from before `base` was only being checked: the next dream deletes it with the reason `dropped`, which is no rejection. One that the user edited, or that is `protected`, is left and named in the note.
- **SF6 The old folder holds words from chats,** and nothing can clean it by parts. So it is deleted whole with the first chat the user deletes after it (D10a CD3), at once when a cleaning already waits, and by "Delete forever" (D12 HO6). Without any of these it goes 30 calendar days after it was set aside, at a daemon start or a `trim`.
- **SF7 What the user loses,** and the dialog says so (D10b RU6): what was being checked or waiting, the scores, the nights and their notes, and what they rejected before it was a memory: svapna may bring that up once more. What stays: every memory, what was rejected as a memory (its tombstone), the consent and the settings.

## Additions to M1 and the store (MA), PR1

These change M1's spec, so its tests and golden messages change with them (M1 C3). They come after V2.4 is merged.

- **MA1 `write_run(changes, base, inputs, run) -> CommitId`.** As `write` (W2 to W4), with actor `dream` and the new action word `dream`. The message has one more trailer, right after `Svapna-Action`: `Svapna-Dream-Run: <runId>`. `write` refuses the action `dream` with `invalidChange`. A message with that trailer and another actor or action doesn't parse, and neither does one with the action `dream` and no trailer. Messages inside an outside range are still not parsed at all (M1 E6). Its errors carry `moved: no | unknown`. It is `no` whenever M1 read `live` again and found `base`, also at or after W4 step 12, and `unknown` when that read failed or found anything else. Until D10a raises the protocol version, `memory.history` gives such a commit no `action`.
- **MA2 `at_live(base, f)`.** Runs `f` while holding the repo lock exclusively, only if memory is `ok` and `live` is `base` (W4 steps 1 to 4), and returns the same errors otherwise. `f` gets no access to the repo and must not call it (C2).
- **MA3 `find_run(run, base, deadline) -> found { commit } | notFound | unclear`.** Walks svapna's own line, starting at the trusted commit (`live` when `ok`, `last` when `held`), and stops at `base` or at the first commit.
  - It goes from a commit to its only parent. At an acknowledge commit it goes to `Svapna-Outside-From` instead, so trailers written outside svapna are never believed (M1 X6). An acknowledge without that trailer ends the walk.
  - `found`: a commit on the way has this run's trailer, and its only parent is `base`.
  - `unclear`, with the reason: there is no trusted commit, or a commit on the line has two parents or a message that doesn't parse or can't be read. The reason also tells a damaged commit from a read that may work later (X3).
  - `notFound`: anything else.
  - It reads through M1's reader, so every commit is re-hashed (E2). It takes the lock shared.
- **MA4 The store** gives `svapna-dream` what is private today: a JSONL append of several lines with a flush, the bounded JSONL read, and the local day of a time. The append and the read work on files the caller has opened and checked (F5), the `.torn` file included. The append looks only at the last line. P1.2's behaviour doesn't change.
- **MA5 `has_pending() -> bool`.** Whether a `pending` entry is still in M1's state file or its in-memory flag is set (M1 S1).

## Policy (Y)

- **Y1** Everything in F1 is under svapna home, so agent reads are denied, and writes always ask and are a hard stop in Auto (P2.1 R5, A1 O3). No policy code changes. Tests in `crates/policy` cover `read_file`, `write_file`, `edit_file` and one shell command on `dreams\ledger.jsonl` and `dreams\pending\user.json`.
- **Y2** Code that a project check runs could still forge these files. Paril accepted that risk (Q21). F5 stops links, not forged content.
- **Y3** `svapna-dream` depends on `svapna-memory`, `svapna-store`, `svapna-winsys`, from D6 on `svapna-provider` and from D9 on `svapna-protocol` for the spans of a message, never on `svapna-agent` or `svapna-judge`. A static test checks it.

## Interfaces (I)

- `DreamState::open(home, clock, memory) -> DreamState`. It reads nothing and never fails. The first call of any kind loads the state.
- `status() -> ready | inDoubt { run } | unavailable { reason }`. The reasons are `damaged { path, line }`, `newerFormat { path }`, `guardFailed { path }` and `io { path }`. The last is a file that can't be read right now, as when another program holds it: every call tries again, and `start_fresh` doesn't answer it. (D1-P3).
- `recover() -> Recovery`: `nothing`, `applied { run }`, `reopened { run }` or `waiting { run, why }`. After a cut fresh start (SF2) `run` is null, here and in `inDoubt`. With several runs (X6), `waiting` if any waits, else `reopened` if one was, else the newest applied. An open run with no `result.json` gives `nothing`. It checks afresh each time, so it can end `unavailable` without a restart.
- `start_fresh(seen)` (SF).
- `begin(trigger) -> Run`. Refused with `busy` while another caller has the run lock, and with `memory(...)` unless memory is `ok` (S7).
- `Run`: `id()`, `resumed()`, `append(trace, key, line)`, `stored(trace, key)`, `commit(base, build)`, `drop_run(why)`.
- `change(by, f)`, `read() -> State`: watermarks, scores, bench states, strikes, sources, candidates, waiting instructions.
- `runs() -> Vec<RunSummary>` and `note(run)`, for applied runs; `runs()` lists the ones that ended `empty` too. `spent(night)` adds up the `spend` lines of every run's trace, dropped runs included (D6 B5), or says the night is full (SF4). `trim(now)`.
- **Errors:** `unavailable { reason }`, `unapplied { run }`, `ended`, `busy`, `invalidChange { detail }`, `tooLarge { path }`, `memory(MemoryError)`, `notAllowed`, `io { path }`.
- **Time** comes only from the injected clock. The test clock can be set forward and back. A clock that went back never moves a watermark back, and never makes a run id already in use.
- **Diagnostics.** One line each for a run's begin, commit, apply, drop and recovery, a snapshot rebuild, a trim and every refusal. A line holds ids, counts and reasons, never the content of a file.

## Acceptance checks

All run in temporary svapna homes with real git and no model calls.

- **D1-A1 Cuts.** A child process is ended after each step: `begin`, each append, `note.json`, `result.json`, each of M1's write steps, the ledger append, each candidate and pending file, `applied`, the snapshot. This is done for a run with memory changes and for one without. After the restart and `recover()`, memory and every file equal either the state before the run or the state after it, never a mix. The stored answers survive in the first case. One cut leaves M1's `pending` entry behind with `live` still at `base`, and M1's repair then finishes the commit.
- **D1-A2 Twice is once.** Repeating C5 from any point, and calling `recover()` again, changes no byte of the ledger, candidates or waiting instructions.
- **D1-A3 The user in between.** A memory edit between reading `base` and `commit` gives `staleBase`, leaves the run open, and a second build succeeds. A waiting instruction dropped or a candidate removed through `change` during a pause is seen by `build`. A run without memory changes also gives `staleBase` after a user edit.
- **D1-A4 Outside changes.** With a dream commit made and not applied: memory on hold, an acknowledge that keeps the dream's commit, one that drops it, and a revert all lead to the run being applied once. A dream commit cut off before M1 recorded it, with an outside commit on top, gives `waiting` while held, and the run is reopened after the acknowledge. A forged run trailer inside an outside range isn't believed. After "Start memory fresh" the run is open again with its answers.
- **D1-A5 Ledger.** Scores clamp after each event, a repeated key does nothing, a lower watermark does nothing, and a torn last line is cut and kept. A bad line in the middle gives `damaged`. State from the snapshot equals state from the whole ledger, as a property test over random events. A snapshot that doesn't fit its ledger is rebuilt, and a ledger that is missing beside its snapshot or shorter than it is `damaged`, with nothing written.
- **D1-A6 Links and caps.** Each folder and file of F1 as a junction, symbolic link or hard link is refused before it is read or written, and the target is unchanged. Each cap is tested at its limit and one byte over.
- **D1-A7 Failures.** A locked file and a refused write at each step of C5 leave the run in doubt, block other writers with `unapplied`, and finish at the next call once the fault is gone. A `Run` held meanwhile gets `ended` or `unapplied`, and changes nothing. `read()` answers while a commit is held up.
- **D1-A8 Trace reuse.** A resumed run finds each whole answer and ignores a torn one.
- **D1-A9 Trim.** At 89 days nothing goes, at 90 the texts go, and an open run is never touched. No applied run keeps a `result.json`.
- **D1-A10 M1's additions.** Golden messages for a dream commit. `write` refuses the action `dream`. `find_run` on a straight line, across acknowledges with and without `Svapna-Outside-From`, with a missing base, with no trusted commit, and with a message that doesn't parse.
- **D1-A12 Starting fresh.** From `damaged` and `newerFormat`; refused from `ready`, `guardFailed`, with an old reason and with memory on hold; a rename that fails; a cut between the rename and the line; twice in a row. Afterwards: no act, words or commit from before counts, bench files go or come back by SF5, no model call before 22:00, and the old folder is gone after a chat delete and after 30 days.
- **D1-A11 Size.** With 100,000 ledger lines, the first change after a start takes under 5 seconds and a read from the snapshot under 1 second, best of five.

## Not in D1

- What is learned, prompts, models and money (D4, D5, D6).
- Which memory files change, bench moves and rebuilding after an edit (D3). D3's spec must say that a candidate whose id is already a live memory counts as promoted, and that events about a node that isn't there are ignored (D7's too).
- The numbers behind scores and days (D2, D7).
- The content of candidates and of waiting instructions (D5, D9), and taking a deleted chat's text out of candidates and traces (D10a).
- The morning note's wording and any screen (D10a, D10b). "Delete forever" (D12).

## Must nots

- Never change memory except through `write_run`.
- Never write any other file before `result.json` when a run commits, `note.json` excepted.
- Never write `applied` before every change is flushed.
- Never apply an applied run.
- Never delete a file D1 can't read. It is reported and left. The one exception is a folder that a fresh start set aside (SF6).

## For Paril

- **D1-P1 A way out when dream files are damaged,** or were written by a newer svapna. Dreams then stop, and nothing else does. Memory itself isn't touched.
  - (a) A button "Start dreams fresh" on the Dreams page. The damaged files are set aside, not deleted. Memories stay, and so does what you rejected from memory. What was only being checked or waiting is gone, scores start at 50, and the chats are read again within the nightly limit.
  - (b) The page only says so and opens the folder.
  - **Recommended: (a),** by the planner. "Start memory fresh" works the same way. The rules are SF, D10a SM and D10b RU6.
  - **Paril, 23 Dec 2026: (a).**
- **D1-P2 How long the set-aside files stay.** They hold words from your chats, and only a deleted chat or "Delete forever" would remove them.
  - (a) They go by themselves after 30 days, and the dialog says so.
  - (b) They stay until you delete a chat, or the folder by hand.
  - **Recommended: (a),** by Fable and the planner. Nobody needs damaged files for longer, and nobody would think of them.
  - **Paril, 23 Dec 2026: (a).**
- **D1-P3 A dream file that is only busy.** Another program, such as a virus scanner or a backup, may hold a dream file when svapna wants to read it.
  - (a) The Dreams page says that the file is busy, svapna tries again by itself at each call, and there is no "Start dreams fresh" button, since nothing is damaged.
  - (b) It counts as damaged, so the page offers to start fresh over a lock that may pass.
  - **Recommended: (a),** by the planner. D10b gets one more line of text.
  - **Paril, 24 Dec 2026: (a).**

## Settled by the reviewer

Fable, 22 Dec 2026, open to Paril's veto.

### Gaps in the design

- **D1-G1** §9 gives no place for the watermarks. They are ledger events (L3), so there is no new file.
- **D1-G2** §9 names candidate and waiting files by project only. `user.json` holds user-scope items (F1).
- **D1-G3** §9 says an interrupted run is "finished or dropped" at start. An unfinished run is reopened with its paid answers instead, and the next dream resumes it (X3).
- **D1-G4** A dream commit that the user later dropped outside still counts as having happened. Its other changes are applied, and its memories stay gone (MA3).
- **D1-G5** The commit point of a run without memory changes needs a new M1 call (MA2).
- **D1-G6** No nightly event per memory. D7 works out decay from one event per active day and each memory's last change.

### Findings

- **D1-R1** A run isn't reopened while M1 still has a `pending` entry (C6, X2, MA5).
- **D1-R2** While memory is held, "not found" isn't final (X2).
- **D1-R3** With no trusted commit, recovery waits (MA3).
- **D1-R4** "Start memory fresh" doesn't throw away a paid night (X3).
- **D1-R5** A found commit must also have `base` as its only parent, and a message that doesn't parse is never a "no" (MA3).
- **D1-R6** The lock order has one stated exception (C2).
- **D1-R7** Memory writes don't wait for recovery (X1).
- **D1-R8** An out-of-date `Run` changes nothing (C8).
- **D1-R9** `result.json` is deleted once the run is applied, so a deleted chat's words don't stay in it (C5).
- **D1-R10** Reads never wait for a commit (C1).
- **D1-R11** Extra open runs are left alone, not dropped (X6).

### From the answers of 23 Dec 2026

Fable checked SF the same day.

- **D1-S1** Starting fresh needs memory `ok`, and its line marks where memory's history begins again (SF3).
- **D1-S2** The night counts as used up (SF4).
- **D1-S3** Only bench files from before the fresh start are cleared, and never what the user edited (SF5).
- **D1-S4** Deleting any chat removes the set-aside files whole (SF6).
- **D1-S5** The dialog names what is lost, rejections of candidates too (SF7).

### From the test cases

Fable answered the test author's 17 questions the same day. Beyond wording:

- **D1-T1** A run without memory changes is applied even while memory is unavailable (X2). dreams.md §9 says recovery waits then; waiting would block chat delete and reject for no reason.
- **D1-T2** A folder that may hold paid answers is never removed (R3).
- **D1-T3** A commit message that doesn't parse can't block dream state for ever (X3).
- **D1-T4** A night whose only outcome is a note keeps the note (C4).
- **D1-T5** Temporary files left by a cut are deleted at start, since they can hold quotes from chats (F2).
