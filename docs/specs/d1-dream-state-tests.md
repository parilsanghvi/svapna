# D1 dream state, the redo log and recovery: test cases (written from the spec, before any code)

Test agent, 22 Dec 2026. Source: `docs/specs/d1-dream-state.md` as updated on 22 Dec with the answers to this document's 17 questions, with [dreams.md](../deep-dives/dreams.md) sections 4, 9 and 11, [m1-memory-repo.md](m1-memory-repo.md) (S, W, K, X, B, C, I) and `p1.2-storage.md` R1 to R6. No Rust or TypeScript code was read, and nothing was built or run.

**What must hold for the user.** A dream runs at night with nobody watching. So it happens completely or not at all, it never undoes what the user did meanwhile, and it never loses a model answer the user paid for. Every case below serves one of these three.

The questions and their rulings are listed under [Answered](#answered). On 23 Dec 2026 "Starting fresh" (SF) was added, after Paril chose D1-P1 (a). So is D1-P2 (a), 30 days for the set-aside files.

## Conventions used by every case

| Tag | Meaning |
| --- | --- |
| **[U]** | Library test against the public API of `svapna-dream`, or of `svapna-memory` and `svapna-store` for MA, in a temp svapna home with real git, the paused clock and the seams below |
| **[P]** | Property test with a fixed seed and a fixed case count in CI, more locally |
| **[S]** | Static check over repo files, `Cargo.toml` or `cargo metadata` |
| **[I]** | Integration with a child process that is ended at a named cut point, then a restart. **heavy** = in the daily and on-demand set only |
| **[R]** | Review item in the PR |

Needs **DM** after a tag: a file symbolic link needs Developer Mode or elevation; such a row skips with a printed reason. Junctions and hard links need neither. Every case needs git unless it says otherwise.

**Rules for all cases**

- $0: no model call, no network, no key. Model answers are fixed strings.
- **Clock FC** (paused, can go forward and back). `T0` is `2026-12-22T22:00:00Z`. Local zone comes from a seam, `Asia/Kolkata` unless named.
- **TR**, the lab, is `<CARGO_TARGET_TMPDIR>\svapna-lab\d1\<test name>-<n>` on the E: Dev Drive. A guard fails the test if TR is on C:. Cleanup never follows links. The real svapna home and git config are never touched. A 60-second watchdog fails a deadlocked test and is no timing assertion.
- Names of calls are placeholders; automation maps them without changing a case.

**API reading.** `note(run)` of a run that isn't applied gives nothing. `memory(E)` wraps M1's error E.

**Helpers**

- **HG**, the test's own git, builds fixtures and plays the outside writer. It never takes svapna's lock.
- **SH**, M1's stub check hook, with scripted answers.
- **DSI**, the D1 stand-in: a child process that opens `MemoryRepo` and `DreamState` on H, runs a scripted list of calls, and with `cut-at=<point>` ends itself there with no unwinding. **Restart** means a fresh `MemoryRepo::open`, its K steps finished, a fresh `DreamState::open`, then `recover()` unless the case says otherwise.
- **SEAM-FS**, faults on svapna's own file calls: a sharing violation for longer than P1.2 R6's 2 seconds (on FC), a refused create, write, rename or delete, a write that stores only its first *k* bytes and then fails. It also logs every open, list, read range, write, flush, rename and delete, in order.
- **SEAM-GATE**, pause points before and after each step of C4, C5, X3 and M1's W4, so a second thread can act there.
- **SEAM-RNG**, the random source behind run ids.
- **SNAP(path)**: every entry below a path without following links, as (relative path, kind, link tag, size, SHA-256, link count). **TREE** is the path-to-blob list of memory's trusted commit.

**Cut points** ("after this step" unless it says half)

| Group | Points |
| --- | --- |
| begin | `B.dreams`, `B.runs`, `B.folder` made; `B.meta-t` temp file written; `B.meta` renamed |
| traces | `T.n` after the n-th append; `T.n-half` with half of that line on disk |
| commit | `C.note-t`, `C.note`; `C.res-t`, `C.res`; M1's `W4.8` to `W4.13` |
| apply | `A.led-half` (the write stops inside its third line), `A.led`; `A.cand1..n`; `A.pend1..n`; `A.app-t`, `A.app`; `A.del` (`result.json` deleted); `A.snap-t`, `A.snap` |
| put back | `X.res` (`result.json` removed), `X.note` |
| fresh start | `F.ren` (`dreams\` renamed), `F.led-half` (half of the `fresh` line on disk), `F.led` |

**Fixtures**

- **H** = `TR\home`, `D` = `H\dreams`. **V** = `TR\victim`, a folder with one file per kind D1 reads, each a valid file that would be believed if followed. SNAP(V) never changes.
- `PA`, `PB`: lowercase UUID project ids. Chats `CH1` to `CH3`, tasks `TK1`, `TK2`: lowercase UUIDs. Nodes `k3m9q2xa`, `p8d2r7wc`, and the night's new one `b4c5d6f7` (`t5v6w7y8` has a tombstone in MR-3).
- **MEM**: M1's MR-3 with SH passing. `B0` is its trusted commit.
- **SEED**: made through `change`. Ledger: `scoreSet k3m9q2xa 50000`, `watermark CH1 10`. Candidates: PA has `c0000001` and `c0000002`, PB has only `c0000003`, `user` has `c0000004`. Pending: PA has `w0000001`, `user` has `w0000002`.
- **NIGHT**, the change list used by most cases, with a memory set (**NIGHT-M**: put node `b4c5d6f7` and its parent in PA) or without (**NIGHT-0**): `watermark CH1 25`; `scoreSet b4c5d6f7 25000`; `score k3m9q2xa -125`; `bench b4c5d6f7 probation until 2026-12-29`; `strike p8d2r7wc TK1`; `source b4c5d6f7 CH1 TK1`; candidates: remove PA `c0000001`, put PA `c0000005`, remove PB `c0000003`, put user `c0000006`; pending: remove PA `w0000001`, put user `w0000003`; a note. Two traces are appended first: `observations` key `o1`, `debates` key `d1`.
- Every `bench` line also carries `since` and `from`, both the day of the night unless a case says otherwise, and every `source` line `day` and `origin` (`typed`). A line without one of them is `damaged`.
- **BEFORE** is the state after SEED: TREE of `B0` and SNAP(D) without the run folder. **AFTER** is NIGHT applied by hand by the test: the new TREE (NIGHT-M only), the exact ledger lines, candidate and pending files. PB's candidate file and PA's pending file are gone in AFTER. The snapshot is compared by the state it gives, never by bytes.

**Checked at the end of every [U] and [I] case**

- **WHOLE**: once no run is in doubt, memory and D equal BEFORE or AFTER (plus the case's own user changes), never a mix; each ledger key is on exactly one line.
- **PAID**: every trace line whose `append` returned is still returned by `stored`, unless the case trims it.
- **ONEWAY**: SEAM-FS and M1's log show that memory moved only inside `write_run` or by the test's own user and outside acts; no file of D but `note.json` was written by a commit before `result.json`; `applied` was written after every other change of that run was flushed.
- **QUIET**: every text the fixtures put in items, notes, traces and memory files holds a marker; no diagnostics line and no ledger line holds one.

---

## Files (F)

**T-D1-01 Open does nothing, folders come when needed, missing files are empty**
- Verifies: F1, F6, I (`open`).
- Steps: `DreamState::open` on a home with no `dreams`; `read()`; `change` with one ledger event; `change` with a put for PA and one for `user`; `begin`. Then the same on a home that is itself a junction to another folder on E:.
- Expect: `open` makes and reads no file. `read()` gives an empty state and makes nothing. After each call only the folders and files that call needs exist, at exactly F1's paths. `<runId>` is a lowercase UUIDv7 whose time part is FC's. A linked home works the same.
- Runs: [U].

**T-D1-02 Golden files**
- Verifies: F2, R2, L1, N1, C3, C5, L6.
- Steps: run SEED and NIGHT-M with fixed ids, stopping at `C.res`, `A.led` and the end; drop another run as `cancelled`.
- Expect: byte for byte equal to golden files: `meta.json` open and dropped, `result.json` (`memory` true and false), ledger lines, a candidate and a pending file (ids in byte order), `applied`. Each whole file starts with `{"v":1`. `result.json` holds no byte of a memory file (its marker is absent). The snapshot has `v`, `len` and the key of the line that ends at `len`.
- Runs: [U].

**T-D1-03 Whole files are never half written**
- Verifies: F2.
- Steps: with SEAM-FS, fail the temp write after *k* bytes, the flush, and the rename, for each of `meta.json`, `note.json`, `result.json`, a candidate file, a pending file, `applied` and the snapshot.
- Expect: the file under its own name is the old one (or absent) byte for byte in every row. The log shows temp file, flush, rename in the same folder. A temp file left by an earlier cut is never read as an item, a run or a scope (T-D1-71 has its removal).
- Runs: [U].

**T-D1-04 A newer version stops everything and is left alone**
- Verifies: F3, must not 5.
- Rows, each `"v":2` in one file, the rest valid: (a) candidate PA, (b) pending `user`, (c) the ledger's middle line, with a `kind` this version doesn't know, (d) the ledger's last line, (e) the snapshot, which isn't rebuilt, (f) `meta.json` of an open run, (g) `result.json`, (h) `applied`.
- Steps: restart; `recover()`, `status()`, `read()`, `begin`, `change`.
- Expect: `unavailable { newerFormat { path } }` naming that file, from every call. SNAP(D) is unchanged. In (g) the run isn't reopened or applied. In (f) the run folder isn't taken for leftovers.
- Runs: [U].

**T-D1-05 Caps on writes, at the limit and one byte over**
- Verifies: F4, D1-A6.

  | Row | Written through | Limit |
  |---|---|---|
  | a | note from `build` | 1 MiB |
  | b | `result.json`, from many small puts over several scopes | 8 MiB |
  | c | candidate PA after the put (the list itself is small) | 8 MiB |
  | d | pending `user` after the put | 8 MiB |
  | e | a trace line through `append` | 256 KiB without its LF |
  | f | c and d again, through `change` | 8 MiB |

- Expect: at the limit it works and reads back after a restart. One byte over gives `tooLarge { path }` with the right path, and SNAP(H) equals the one before the call: no `note.json`, no `result.json`, memory still at `B0`. After a refused `commit` the run is open and a smaller build succeeds.
- Runs: [U].

**T-D1-06 An oversized file on disk**
- Verifies: F4 ("every read is bounded"), must not 5.
- Rows: each file of F4 but the snapshot (T-D1-72) made one byte over its cap by the test (valid JSON, padded); one ledger line of 300 KiB in the middle; a 200 MiB `meta.json`.
- Expect: `unavailable { damaged { path } }` (with `line` for JSONL). SNAP(D) unchanged. Allocations aren't counted: `unsafe` is denied in every crate, so a test can't have an allocator of its own; the 200 MiB file is refused by its size.
- Runs: [U].

**T-D1-07 Links are refused before anything is read or written**
- Verifies: F5, Y2 (links, not forged content), D1-A6.
- Rows: each entry below replaced by a link to its valid twin in V.

  | Entry | Kinds | Reached by |
  |---|---|---|
  | `dreams\`, `runs\`, `runs\<open run>\`, `candidates\`, `pending\` | junction, folder symlink (DM) | `recover()`, `read()`, `begin`, `change` |
  | `meta.json`, `result.json`, `applied` | hard link, symlink (DM) | the same |
  | candidate PA, pending `user`, `ledger.jsonl`, `ledger.snapshot.json` | hard link, symlink (DM) | the same |
  | `ledger.jsonl.torn` | hard link, symlink (DM) | `change` with a torn ledger |
  | `observations.jsonl`, `debates.jsonl` | hard link, symlink (DM) | `stored`, `append` |
  | `note.json` of an applied run | hard link, symlink (DM) | `note(run)` |

- Expect: `unavailable { guardFailed { path } }` naming the linked entry. SEAM-FS shows no content read and no write through it, SNAP(V) and SNAP(D) are unchanged, and V's content appears in no result. A linked snapshot is refused, not rebuilt.
- Runs: [U], symlink rows need DM.

**T-D1-08 A link planted while svapna runs**
- Verifies: F5, C7, must not 5.
- Steps: with a loaded `DreamState` and NIGHT-M, use SEAM-GATE to plant just before: (a) `result.json` is written: `runs\<run>` becomes a junction; (b) the ledger append: `ledger.jsonl` gets a second hard link; (c) the first candidate write: `candidates\` becomes a junction; (d) `applied`: a hard link named `applied` to a file in V. Then remove the plant and call `recover()`.
- Expect: (a) and (c) can't be planted: D1 holds the folder open, so moving it away to make room for the junction is refused, and the commit ends as AFTER. The same for `dreams\` and `runs\`. (b) and (d) the commit was made, so the run is in doubt; after the plant is gone they end as AFTER, applied once. SNAP(V) never changes.
- The hold itself, `hold_folder_here` and `hold_folder`, is checked in `crates/winsys/tests/hold_folder.rs`: a rename, a delete or a swap of the held folder is refused, work inside it goes on, a second hold works, and after the last one the rename works.
- Runs: [U].

**T-D1-09 No text in the ledger or in diagnostics**
- Verifies: F7, I (diagnostics).
- Steps: [P] 300 random change lists with a marker in every free-text field D1 lets through (items, notes, trace lines, memory bytes); plus one run each of begin, commit, apply, drop, recovery, rebuild, trim and each error of the Errors list.
- Expect: no marker in `ledger.jsonl`, `.torn`, the snapshot, any commit message or any diagnostics line. Each named action writes exactly one line, and a refusal's line names its reason.
- Runs: [P] + [U].

**T-D1-71 Temp files left by a cut are deleted at the next start**
- Verifies: F2, F5 (deleting), D1-T5.
- Setup: temp files left by real cuts at `B.meta-t`, `C.note-t`, `C.res-t`, `A.app-t`, `A.snap-t` and inside a candidate and a pending write, each holding a chat quote marker, in the folders of an open, an applied and a dropped run and in `candidates\` and `pending\`. Beside them, files svapna didn't make: `runs\<run>\notes.tmp`, `candidates\backup.json`, `dreams\todo.txt`. One temp name is a hard link to a file in V.
- Steps: restart, `recover()`; again with one temp file locked.
- Expect: every temp file of D1's is gone and its marker is in no file below D. The foreign files are byte-identical, and the linked one loses only its name: V's content is unchanged. All other files are untouched and the open run keeps its answers. A locked temp file doesn't stop the recovery, and goes at the next one. No temp file of a write in progress is ever deleted: `recover()` called while a commit is held at a gate waits.
- Runs: [I].

## The run folder (R)

**T-D1-10 One open run, and one caller at a time**
- Verifies: R1, F1 (ids sort by time), C1 (run lock), I (`begin`), S7 of dreams.md.
- Steps and expect, in order:
  1. `begin(schedule)`: a new run, `resumed()` false, `trigger` recorded.
  2. A second `begin(now)` on another thread while the `Run` is held: `busy` at once, no folder made.
  3. Release the `Run`; `begin(now)`: the same id, `resumed()` true, `meta.json` byte-identical (the trigger stays `schedule`).
  4. Restart, `begin`: the same run.
  5. With memory `held`, then `unavailable`: `memory(held ...)` and `memory(unavailable ...)`; no folder made, the open run and its answers kept.
  6. Commit it; `begin`: a new id that sorts after the old one.
- Runs: [U].

**T-D1-11 What a folder means**
- Verifies: R3, C9.

  | Row | The folder has | Expected |
  |---|---|---|
  | a | `meta`, `applied` | done: `begin` makes a new run |
  | b | `meta`, `applied`, `result.json` | done; never applied again (T-D1-54) |
  | c | `meta` with `ended`, traces | dropped: `begin` makes a new run |
  | d | `meta` with `ended`, `result.json` | dropped; its changes are never applied |
  | e | `meta`, `result.json` | in doubt: `status()` gives `inDoubt { run }` before `recover()` |
  | f | `meta`, traces, `note.json` | open: `resumed()` true, the note isn't shown |
  | g | nothing, or only a temp file of `meta.json` | leftovers: removed |
  | h | `result.json` with `memory` false, no `meta.json` | in doubt: applied (the first fitting line wins) |

- Expect also: before recovery `runs()` lists only a and b.
- Runs: [U].

**T-D1-12 Cuts inside `begin`**
- Verifies: R1, R3, F5 (deleting), D1-A1.
- Rows: `B.dreams`, `B.runs`, `B.folder`, `B.meta-t`, `B.meta`.
- Expect after a restart: `recover()` gives `nothing`. For the first four, `begin` gives a new run and no leftover folder remains. For `B.meta`, `begin` resumes that run. There is never more than one open run. If the leftover temp file is a hard link to a file in V, only that name goes: V's content is unchanged.
- Runs: [I].

**T-D1-13 A run folder D1 can't read is never deleted**
- Verifies: R3 (last row), F2 (unknown names), F6, must not 5, D1-T2.
- Rows: a run with ten stored answers whose `meta.json` is (a) cut to half, (b) empty, (c) JSON without `run`, (d) names another run id, (e) missing. And (f) a folder `runs\notes` and a file `runs\x.txt` that aren't run ids.
- Expect: (a) to (d) `unavailable { damaged { path } }`; (e) the same, since a cut `begin` never leaves traces. SNAP(D) unchanged. With the right `meta.json` put back and a restart, all ten answers are found. (f) is ignored and left.
- Runs: [U].

**T-D1-14 Traces: whole answers are reused, torn ones aren't**
- Verifies: R4, I (`append`, `stored`), D1-A8.
- Steps: append `o1`, `o2` to `observations`, `o1` to `debates`, `o1` again with other content to `observations`. End the process at `T.5-half`. Restart, `begin`.
- Expect: `stored(observations, o1)` is the first content; the same key in `debates` is its own; `o2` found; the half line and an unknown key give nothing. Appending the torn key again cuts the half line to `observations.jsonl.torn` first, then `stored` finds the new one and all others. A bad line in the middle gives `unavailable { damaged { path, line } }`, and the file is unchanged.
- Runs: [I].

**T-D1-15 A night that is cut five times pays once**
- Verifies: R4, X3, PAID, D1-A8.
- Steps: a script of 20 calls, each: `stored(key)`, and only when that gives nothing count one paid call and `append`. End the process after answers 3, 7, 7 (again, before the 8th is asked), 12 (half line) and at `C.res`. Restart and `begin` each time, then finish with NIGHT-M.
- Expect: 21 paid calls: 20 and one repeat for the half line. The run id is the same throughout. The end is AFTER.
- Runs: [I].

**T-D1-16 Dropping a run**
- Verifies: R2, R3, C8, I (`drop_run`).
- Rows: (a) `drop_run(cancelled)` on an open run; (b) after a restart; (c) on a run in doubt that can't be settled; (d) on a run another call has applied; (e) twice; (f) with `meta.json` locked.
- Expect: (a) and (b) `ended` holds FC's time and the word, the other fields and the traces are unchanged, `begin` gives a new run. (c) `unapplied`, `meta.json` unchanged. (d) and (e) `ended`. (f) `io`, and the run is still open.
- Runs: [U].

**T-D1-17 Trim at 89 and 90 days**
- Verifies: R5, D1-A9, MA4 (local day).
- Setup, zone +05:30: an applied run and a dropped run, both ended `2026-12-18T20:00:00Z` (19 Dec local), each with both traces, their `.torn` files, and `note.json`; an open run started the same day.
- Rows for `trim(now)`: (a) `2027-03-18T18:29:59Z` (day 89); (b) `2027-03-18T18:30:00Z` (day 90); (c) (b) again; (d) `now` before the run ended; (e) (b) with one trace locked.
- Expect: (a) and (d) nothing changes. (b) the four trace files of both ended runs are gone; `meta.json`, `applied` and `note.json` stay byte-identical, `runs()` and `note(run)` still answer, and the ledger, candidates and the open run are untouched. (c) changes nothing. (e) `io`; the next `trim` finishes.
- Runs: [U], no git.

**T-D1-18 Trim, links and a leftover `result.json`**
- Verifies: R5, C5 (leftover), F5, D1-A9.
- Steps: (a) an applied run 1 day old with a leftover `result.json`; `trim`. (b) A 90-day-old run whose `observations.jsonl` is a hard link into V; `trim`. (c) A 90-day-old run folder that is a junction; `trim`. (d) A run in doubt whose `result.json` is 100 days old; `trim`.
- Expect: (a) `result.json` is deleted, nothing applied. (b), (c) `guardFailed`, SNAP(V) unchanged. (d) the in-doubt run is untouched.
- Runs: [U].

**T-D1-19 A clock that goes back**
- Verifies: I (time), F1, L5.
- Steps: a finished run at T0 with `watermark CH1 25`; set FC back 3 days, `begin`, commit NIGHT-0 with `watermark CH1 20`. Separately, freeze FC and make SEAM-RNG repeat the bytes of an existing run id once.
- Expect: the watermark stays 25. Every run id is new, the old folders are untouched, and `applied` holds FC's time.
- Runs: [U].

## The ledger (L)

**T-D1-20 Each event's effect**
- Verifies: L3, L4, L5, D1-A5.
- Steps: apply in one ledger, one `change` per row, and compare `read()`, then restart and compare again. `A` is `k3m9q2xa`; each row goes on from the row above.

  | Event | State after |
  |---|---|
  | `watermark CH1 10`, then `25`, then `7`, then `25` | 25 from the second on |
  | `scoreSet A 50000`; `score A -125` | 49,875 |
  | `score A 60000`; `score A -125` | 100,000, then 99,875 (clamped after each event, not at the end) |
  | `score A -100000`; `score A 125` | 0, then 125 |
  | `scoreSet A 0`, `scoreSet A 100000` | as given |
  | `bench A probation 2026-12-29`; `bench A stale null`; `bench A none null` | the last one |
  | `strike A TK1`; `strike A TK2` | two strikes |
  | `source A CH1 TK1 12`; `source A CH2 TK2 3` | two sources, in order |

- Runs: [U], no git.

**T-D1-21 A repeated key does nothing**
- Verifies: L2, D1-A5.
- Rows: the same key again (a) with the same event; (b) with another value; (c) with another kind and node; (d) through `change` when a run wrote the first; (e) after a restart; (f) twice in one list with different values.
- Expect: the first event stands. No line is added in (a) to (e), and `ledger.jsonl` is byte-identical. In (f) one line, the first. A list that mixes known and new keys adds only the new ones, in list order.
- Runs: [U], no git.

**T-D1-22 Changes that are refused, whole**
- Verifies: L2, L3, L4, L5, N1, N2, F7, C4 step 3, C10.
- Rows, each one bad entry in the middle of NIGHT: key empty, 201 bytes, with a space, with `é`, with a newline; key that doesn't start with the event's kind; `score` on a node with no score (also when its `scoreSet` comes later in the list); `task` holding a sentence; item whose `id` differs from its key; item without `chats`; `chats` holding something other than chat ids; item that isn't an object.
- Expect: through both `commit` and `change`, `invalidChange { detail }`, where `detail` names the entry and holds no marker. SNAP(H) unchanged, the run open. Controls that pass: a 200-byte key with every allowed character, `score` right after its own `scoreSet` in the same list, `chats: []`.
- Node ids, chats, days, scopes and `seq` are types that hold no bad value, so no call can pass one. A node id in the wrong form, a day that is none, a scope `PA` in capitals, `..\x` or `root`, and a negative `seq` are refused by those types, and make a file that holds one `damaged`.
- Runs: [U].

**T-D1-23 A torn last line**
- Verifies: L7, D1-A5, P1.2 S4.
- Rows, the ledger's end is: (a) half a line; (b) a whole line without its LF; (c) bytes that aren't UTF-8, no LF; (d) broken JSON with an LF; (e) only a torn line in the file.
- Expect: `read()` ignores the torn part and writes nothing. The next `change` first moves exactly those bytes to `ledger.jsonl.torn` after a header line with the time, then appends. In (b) the line is whole and counts: `read()` has its event, the next append adds the LF, and nothing goes to `.torn` (P1.2's rule). An existing `.torn` is added to, not replaced. A torn event's own key counts as new.
- Runs: [U], no git.

**T-D1-24 A bad line anywhere else**
- Verifies: L7, L4 (no floating point), L5, D1-A5, must not 5.
- Rows, on line 2 of 5: broken JSON; an empty line; no `key`; a bad key; an unknown `kind` with `"v":1`; an unknown field in a known event; `value` of `125.5`; `by` of `someone`. And, as the last line with its LF, a valid object with no `key`.
- Expect: `unavailable { damaged { path, line } }` with the right line number from `recover()`, `begin` and `change`; SNAP(D) unchanged; nothing cut to `.torn`. Control: `score` on a node with no score, found in the file, is ignored and the rest loads.
- Runs: [U], no git.

**T-D1-25 Snapshot state equals whole-ledger state**
- Verifies: L5, L6, D1-A5.
- [P] 1,000 random event lists over 5 nodes and 3 chats (deltas far past both ends, lower watermarks, repeated keys passed to `change`), split into random batches with restarts between. After each batch, compare: the state in memory, the state after a restart with the snapshot, the state after a restart with it deleted, and a simple model in the test.
- Expect: all four equal.
- Runs: [P], no git.

**T-D1-26 A snapshot that doesn't fit is rebuilt**
- Verifies: L6, F6, D1-A5.
- Rows, each beside a whole ledger that is at least `len` long: missing; empty; not JSON; `len` in the middle of a line; the right `len` with another key; `len` 0 with a key; a snapshot from another home whose ledger was shorter. A ledger that is missing or shorter than `len` is T-D1-87's.
- Expect: the state is the whole ledger's, one diagnostics line for the rebuild, no error. After the next change the snapshot fits again. An older snapshot that fits is used and only the later lines are applied.
- Runs: [U], no git.

**T-D1-87 A ledger that lost lines is damage**
- Verifies: F6, L6, SF1, D1-A5, must not 5 (Paril, 29 Dec 2026, issue 347).
- Setup: SEED written by a `change`, so the ledger has a snapshot that fits, and an open run with two stored answers (row g is in every row). The app is closed, and the test changes files:

  | Row | On the disk |
  |---|---|
  | a | the ledger is gone, its snapshot is there |
  | b | the ledger is an empty file |
  | c | the ledger ends one whole line earlier, as an older copy that was put back does |
  | d | the ledger is one byte shorter than `len` |
  | e | the snapshot's `len` is one byte past the ledger's end; as large as a number can be |
  | f | a, and the snapshot is empty; isn't JSON; is one byte over its cap |

- Steps: `status()`, `read()`, `recover()`, `begin`, `change`; then a restart and the same again. Then the test puts back the file it changed, while svapna runs; in another home FRESH with the reason that `status()` gives.
- Expect:
  - `unavailable { damaged { path } }` with the path of `ledger.jsonl`, never the snapshot's, from every call after a start. SNAP(D) is unchanged: no new ledger, no new snapshot, no `.torn`.
  - With the file back, the next `status()` is `ready` without another call, the state is the one from before, and the run is open with its answers (g).
  - FRESH works from each row as in T-D1-75: the whole old folder is set aside, the snapshot in it, and `status()` is `ready`.
- Runs: [U]; the refusals need no git.
- A ledger that loses lines while svapna runs is T-D1-89.

**T-D1-88 What isn't a lost line**
- Verifies: F6, L6, L7, D1-A5.
- Rows:

  | Row | On the disk | `status()` and state |
  |---|---|---|
  | a | no ledger and no snapshot, but candidates and waiting instructions | `ready`, an empty ledger state, the items there |
  | b | no `dreams\` | `ready`, empty |
  | c | a fitting snapshot, and half a line after it | `ready`; the half line is skipped, and cut at the next `change` |
  | d | c, once the next `change` has cut the half line and added its own | `ready` after each restart |
  | e | the ledger is as long as `len` or longer, and the key there is another one | the state of the whole ledger, one diagnostics line (T-D1-26) |
  | f | the snapshot is gone, its ledger is there | the same |
  | g | a home where every `change` so far only put or removed items, so no ledger line was ever written | `ready` after a restart, the items there, and the next `change` works |
  | h | a cut at `A.led-half`, at `A.led` and at `A.snap-t` of a night | as T-D1-46: applied once, never `damaged` |

- Runs: [U], no git; h [I].

**T-D1-89 A ledger that loses lines while svapna runs**
- Verifies: F6, L7, C4, C7, SF1, D1-A2, D1-A5, must not 5 (Q28, 29 Dec 2026, issue 347).
- Setup: the home of T-D1-87 with svapna running on it. Each row twice: as a start leaves it, with only the snapshot read; and after a `change` that has read every line.
- What another program does to the ledger, in every row: deletes it; cuts its last line; cuts its last byte.

  | Row | Then | Expect |
  |---|---|---|
  | a | a `change` with an event, twice | both refused |
  | b | FRESH with the reason of a | works as in T-D1-75, and so does the next `change` |
  | c | the open run's `commit`, NIGHT-0 and NIGHT-M | refused; `live` hasn't moved and there is no `result.json`, so the run is open with its answers |
  | d | the ledger loses the lines during `commit`: right after memory's commit (NIGHT-M), or once `result.json` is in its place (NIGHT-0); with and without a restart | `unapplied { run }`; then `recover`, `change` and `begin` are refused |

- Expect also:
  - Refused is `unavailable { damaged { path } }` with the path of `ledger.jsonl`. After it SNAP(D) is what it was: no new ledger, the old snapshot, no temporary file.
  - With the old ledger back, `status()` is `ready` without another call (d: `inDoubt`). In a the same `change` works and follows the old lines. In c the same `commit` gives `applied`. In d `recover()` gives `applied`, each file is AFTER, memory has one commit of the run, and the next `recover()` finds nothing.
- Runs: [U].

**T-D1-27 The snapshot is a help, never a condition**
- Verifies: L6 (failure only logged), L8, C5.
- Steps: (a) refuse the snapshot write during NIGHT-M. (b) After a restart, `read()` with a 10,000-line ledger and a fitting snapshot. (c) Then two `change` calls.
- Expect: (a) `commit` gives `applied`, one diagnostics line, and the state is right after a restart. (b) SEAM-FS shows no read of the ledger that starts before its last 256 KiB and 3 bytes. (c) the first call reads the whole ledger once, the second reads none of it; a key that is only in the oldest line is still known.
- Runs: [U].

**T-D1-72 The snapshot's cap**
- Verifies: F4 (snapshot), L6, F6.
- Rows: a right snapshot padded with spaces to (a) exactly 64 MiB, (b) one byte more; (c) **heavy**: a state whose snapshot would pass 64 MiB, then one more `change`.
- Expect: (a) is used: the ledger isn't read in whole. (b) isn't used and isn't an error: the state is rebuilt from the ledger with one diagnostics line, `status()` is `ready`, and the next apply writes a fitting one. (c) `change` succeeds, the snapshot isn't written, one diagnostics line; a restart gives the right state from the ledger. A ledger over 64 MiB is itself no error.
- Runs: [U], no git.

**T-D1-28 An append that stores only part of the batch**
- Verifies: L7 (one write, one flush), L2, C7, D1-A7.
- Steps: during C5, SEAM-FS stores only the first *k* bytes of NIGHT's ledger write and fails, for *k* at 0, inside line 1, at the end of line 1 with and without its LF, inside line 4, and all but the last byte; also a full write whose flush fails. In the same process, without a restart, clear the fault and call `change` with one more event. Repeat with a restart instead.
- Expect: while the fault lasts, `unapplied`. After it, each key of NIGHT is on exactly one line, in list order, then the new event. Torn bytes are in `.torn`. The score is 49,875, not lowered twice. Without the fault, SEAM-FS shows one write call and one flush for the batch, before the first candidate file is touched.
- Runs: [U].

## Candidates and waiting instructions (N)

**T-D1-29 Put, remove and the last item**
- Verifies: N1, N3, N4, F6.
- Steps: puts in an order that isn't byte order; a put over an existing id with fewer fields; remove one; remove an id that isn't there, in an existing and in a missing file; put and remove the same id in one list; remove the last item; put again. Then repeat every list.
- Expect: ids in byte order; the second put leaves none of the old fields; removing nothing changes no byte and makes no file; the list's order counts; the file is deleted with its last item and made again. Repeating a list right after itself changes no byte. PA, PB and `user`, candidates and pending, never affect each other.
- Runs: [U], no git.

**T-D1-30 D1 keeps what it doesn't know**
- Verifies: N2, N3.
- Steps: put an item with unknown fields: nested objects, `null`, an empty string, text in several scripts, `\u0000` escapes, an integer above 2^53, a 6-level array. Put and remove other items in the same file, restart, commit NIGHT.
- Expect: the item read back equals the one put, value by value, the large integer included.
- Runs: [U].

**T-D1-31 A damaged candidate or pending file**
- Verifies: N2, must not 5, D1-P1.
- Rows: not JSON; `items` missing; an item without `id`; `id` not equal to its key; no `chats`; an empty file. Each in candidates PA and pending `user`.
- Expect: `unavailable { damaged { path } }` from `status()`, `read()`, `begin` and `change`, also for a change to another scope. SNAP(D) unchanged. M1's `write` and reads go on working. A run in doubt stays in doubt, and is applied once the file is repaired.
- Runs: [U].

## The commit (C)

**T-D1-32 A night with memory changes, step by step**
- Verifies: C3, C4, C5, C9, MA1, must nots 1 to 3.
- Steps: NIGHT-M with SEAM-FS and M1's log on; at every SEAM-GATE point call `runs()` and `note(run)` from another thread.
- Expect: `applied`. The order is: `build` once, `note.json`, `result.json`, M1's W4 steps with `base` = `B0`, one ledger append with a flush, candidates, pending, `applied`, delete `result.json`, snapshot. The end is AFTER. The commit's only parent is `B0` and its message has the run's trailer. `result.json` is gone. The note and the run are shown from `applied` on and never before.
- Runs: [U].

**T-D1-33 A night without memory changes**
- Verifies: C4 step 5, C3 (`memory` false), MA2, D1-G5.
- Steps: NIGHT-0 as T-D1-32.
- Expect: `applied`. `result.json` has `memory` false and was renamed while M1's repo lock was held exclusive and `live` was `B0`. `live`, `memory.state.json` and the object count are unchanged, and no git process that writes was started. The files equal AFTER, with TREE as before.
- Runs: [U].

**T-D1-34 What `commit` refuses before it builds**
- Verifies: C4 step 1, X4, I (errors).
- Rows: memory `held`; memory `unavailable`; an earlier run in doubt that can't be settled.
- Expect: `memory(held ...)`, `memory(unavailable ...)`, `unapplied { run }` naming the earlier run. `build` is never called, SNAP(D) is unchanged, and the run stays open with its answers. Once memory is `ok`, the same `Run` commits.
- Runs: [U].

**T-D1-35 The user in between: `build` sees it**
- Verifies: C1, C4 step 2, C10, D1-A3.
- Steps: `begin`, append answers. Meanwhile, through `change(user, ...)`: drop the waiting instruction `w0000002`, remove candidate `c0000002`, set a score, add `w0000009`. Then `commit` with a `build` that copies what it sees and keeps only changes whose items still stand.
- Expect: `build`'s state holds all four user changes, also after a restart between them and `commit`. After the commit the dropped items are still gone, `w0000009` is still there, and both the user's and the dream's events are in the ledger once.
- Runs: [U].

**T-D1-36 The user edits memory before the commit**
- Verifies: C6 (`staleBase`), MA2, D1-A3.
- Rows, a user `write` through M1 (a) after `begin`, before `commit`; (b) at the gate after `build`; (c) at the gate after `result.json` (NIGHT-M) or just before `at_live` (NIGHT-0). Each for NIGHT-M and NIGHT-0.
- Expect: `memory(staleBase { live })`. The user's commit is `live`. No `result.json` and no `note.json` is left, files equal BEFORE, the run is open, its answers are there. A second `commit` with the new `live` as `base` gives `applied`, and memory holds both the user's edit and the dream's node.
- Runs: [U].

**T-D1-37 Every other way memory can refuse**
- Verifies: C6.

  | Row | Step 5 meets | Error |
  |---|---|---|
  | a | SH reports a problem | `memory(checkFailed { problems })`, problems passed on whole |
  | b | an outside commit planted after C4 step 1 | `memory(held ...)` |
  | c | a planted guard failure at W4 step 1 | `memory(unavailable ...)` |
  | d | `noChange`, `notFound`, `notCanonical` | that error |
  | e | `hash-object` or `commit-tree` fails or is killed | `memory(git ...)` |
  | f | `pending` can't be written (W4 step 11) | `memory(io ...)` |
  | g | `update-ref` fails or is killed at W4 step 12, `live` read again is `B0`, `pending` cleared | `memory(git ...)`, `moved: no` |
  | h | NIGHT-0: `result.json` can't be written, and none is there | `io { path }` |

- Expect: `result.json` is removed first, then `note.json` (SEAM-FS). Files and TREE equal BEFORE, the run is open with its answers, `status()` is `ready`, and `change` works at once. When the cause is gone, the same `Run` commits: AFTER. For (a), a second build without the failing node commits.
- Runs: [U].

**T-D1-73 `result.json` is there, but its write reported an error**
- Verifies: C6 (error inside `at_live`), X2, C4 step 5.
- Setup: NIGHT-0; SEAM-FS lets the rename of `result.json` take place and then reports a failure.
- Rows: (a) nothing else fails; (b) the ledger append fails too; (c) the process ends right after the error; (d) the failure comes before the rename, so only the temp file is there.
- Expect: (a) `applied`, AFTER; the file wasn't removed before `applied` existed. (b) `unapplied`, finished by the next call once the fault is gone. (c) applied at the restart. (d) `io { path }`, BEFORE, the run open. A night whose commit point was passed is never reported as refused.
- Runs: [I].

**T-D1-38 M1 can't say, or keeps its `pending` entry**
- Verifies: C6 (last paragraph), X2, X4, MA1 (`moved`), MA5, D1-R1.
- Setup: NIGHT-M; at W4 step 12 `update-ref` fails with `live` at `B0`, and clearing `pending` in the state file is refused. Memory is `ok` and `has_pending()` is true.
- Steps: read what `commit` returns; `change`; then one of: (a) restart; (b) `recheck()`, then `change`; (c) a user memory `write` that succeeds, then `change`; (d) instead of the set-up's fault, `update-ref` is killed and the read of `live` after it fails (`moved: unknown`), once with `live` moved and once not, then restart; (e) an outside commit wins the swap at step 12, so memory is `held`, then a revert and `change`.
- Expect: `unapplied { run }` from both calls, `result.json` and `note.json` still there, files as BEFORE. (a) and (b) M1's repair finishes the commit, then the run is applied: AFTER. (c) the user's commit cleared `pending`, so the dream didn't happen: reopened, its commit never comes back after a further restart. (d) applied, both times: M1's repair records or finishes the commit. (e) `waiting` while held, since the run's own commit could lie under the outside one, then reopened. Never memory with the dream and files without it.
- Runs: [I].

**T-D1-39 Nothing to do**
- Verifies: C4 step 3, C9, R2, D1-T4.
- Rows: `build` returns (a) nothing at all; (b) only a note; (c) only one watermark; (d) only changes whose keys are already known; (e) only a memory set.
- Expect: (a) `empty`; `ended.why` is `empty`; no `result.json`, no `note.json`, no `applied`, not in `runs()`; the next `begin` is a new run. (b) to (e) `applied`, with the note shown when there is one. In (b) `result.json` had `memory` false and an empty `changes`, and ledger, candidates, pending and memory are byte-identical; with a stale `base` it gives `memory(staleBase ...)` like any other run. (d) adds no ledger line.
- Runs: [U].

**T-D1-40 Reads never wait, changes do**
- Verifies: C1, X4 (reads), D1-R10, D1-A7.
- Steps: hold NIGHT-M at each gate from C4 step 2 to the end of C5. At each gate, on other threads: `read()`, and `change(user, ...)` that removes candidate `c0000005`.
- Expect: `read()` returns at once with the whole state from before the run, until the apply is done; then the whole state after it, never a mix. `change` waits, then sees the state after the run and removes `c0000005`, which the run had just added. A copy taken earlier doesn't change under its holder.
- Runs: [U].

**T-D1-41 Locks never cross**
- Verifies: C2, X1 (no listener), D1-R6, D1-R7.
- Steps: (a) Three threads at once, 12 commits long (each starts git): commits (NIGHT-M and NIGHT-0 in turn), `change`, and M1 `write`s and reads. (b) An outside commit planted at the gate before W4 step 3, so memory goes on hold inside `write_run`. (c) `recover()` held at its gate before C5 while the user writes memory. (d) A check hook that records whether D1 was called.
- Expect: no deadlock (watchdog). Every M1 write in (c) finishes while `recover()` is held. Under M1's lock no D1 call is made, except the write of `result.json` inside `at_live`. [R] No code path holds the state lock across a model call: `commit`'s doc and types give `build` no provider.
- Runs: [U] + [R].

**T-D1-42 An out-of-date `Run`**
- Verifies: C8, D1-R8, D1-A7.
- Setup: a `Run` is held; its commit was left in doubt by a fault in C5 or a kept `pending` entry (T-D1-38).

  | Row | What another call did | `append`, `stored`, `commit`, `drop_run` give |
  |---|---|---|
  | a | nothing, still can't be settled | `unapplied { run }` |
  | b | `change` finished it | `ended` |
  | c | `change` found that it didn't happen and reopened it | work again; `commit` succeeds |
  | d | finished it, then `begin` was called | `ended`; that `begin` gives `busy`, and a new run once the handle is dropped |

- Expect also: in (a), (b) and (d) SNAP(D) is unchanged by the refused call and `build` isn't called.
- Runs: [U].

**T-D1-43 `change`, the other door**
- Verifies: C10, L1 (`by`), D1-A3.
- Steps: `change(user, f)` and `change(svapna, f)` with events, puts and removes; `f` returning an empty list; `f` returning known keys only; two threads each adding 50 different items at once.
- Expect: `f` gets the current state. Lines carry `by` `user` and `svapna`; lines of a run carry its id. No run folder, no memory commit. Empty and known-only lists change no byte. All 100 items are there. It works while a run is open, while memory is `held`, and while memory is `unavailable`, when no run is in doubt.
- Runs: [U].

**T-D1-44 `change` cut or refused part-way**
- Verifies: C10, D1-A1, D1-A7.
- Rows: a user change (one score event, remove candidate PA `c0000002`, put pending PA) cut at `A.led-half`, `A.led`, `A.cand1`, `A.pend1`; and the same steps refused with SEAM-FS.
- Expect: a refusal gives `io { path }`. After it or the restart, dream state is `ready`, no run is in doubt, and each file is whole. Asking again with the same list finishes it: the end equals the uncut change, the score event counted once.
- Runs: [I].

**T-D1-45 A fault at each step of the apply**
- Verifies: C5, C7, X4, D1-A7.
- Rows: NIGHT-M and NIGHT-0, with a lock held past the retry time and a refused write, at: ledger append; candidate PA; delete of candidate PB; candidate `user`; delete of pending PA; pending `user`; `applied`. Then the two that don't count: delete of `result.json`; the snapshot.
- Expect, first group: `commit` gives `unapplied { run }` and `status()` `inDoubt { run }`. While the fault lasts, `change` gives `unapplied`, its `f` isn't called, and no other file changes and `read()` gives the whole state from before the run; `begin` gives `busy` while the `Run` is held and `unapplied` once it is released. When the fault is gone, the next call alone (each of `change`, `begin`, `recover()`) finishes the run first and then does its own work: AFTER plus that work. `note(run)` appears only then. A lock shorter than the retry time isn't noticed.
- Expect, second group: `applied`, one diagnostics line. The leftover `result.json` goes at the next `recover()`.
- Runs: [U].

## Cuts and restarts

**T-D1-46 Cuts through a night with memory changes**
- Verifies: D1-A1, C4, C5, C9, X2, X3, R3.
- Steps: DSI runs SEED, then NIGHT-M with one cut. Restart.

  | Cut | `recover()` | End |
  |---|---|---|
  | `T.1`, `T.2` | `nothing` | BEFORE, open |
  | `C.note-t`, `C.note`, `C.res-t` | `nothing` | BEFORE, open, note not shown |
  | `C.res` | `reopened` | BEFORE, open, no `result.json`, no `note.json` |
  | `W4.8`, `W4.9`, `W4.10` | `reopened` | the same |
  | `W4.11` (`pending` written, `live` at `B0`) | `applied` | AFTER: M1's repair made the commit |
  | `W4.11`, and SH fails the repair's probe | `reopened` | BEFORE, open |
  | `W4.12`, `W4.13` | `applied` | AFTER |
  | `A.led-half`, `A.led` | `applied` | AFTER |
  | each `A.cand`, each `A.pend` | `applied` | AFTER |
  | `A.app-t` | `applied` | AFTER |
  | `A.app` | `nothing` | AFTER, `result.json` deleted |
  | `A.del`, `A.snap-t`, `A.snap` | `nothing` | AFTER |

- Expect also: both answers are found in every BEFORE row, and running NIGHT-M again there gives AFTER with one dream commit on `live`'s line. In every row, `begin` afterwards gives the open run or a new one, as the End says.
- Runs: [I].

**T-D1-47 Cuts through a night without memory changes**
- Verifies: D1-A1, X2 (`memory` false), D1-G5, D1-T1.
- Rows: `C.note`, `C.res-t` (the last point before the rename), `C.res`, then every `A.*` point. Each also with a user memory edit made after the restart and before `recover()`.
- Expect: up to `C.res-t` BEFORE and open. From `C.res` on, AFTER, whatever memory's `live` is by then: the edit stays and doesn't undo the night. `C.res` also with memory `held` and with memory `unavailable` at the restart: applied.
- Runs: [I].

**T-D1-48 Cuts while a refused commit is put back**
- Verifies: C6, X3, D1-A1.
- Setup: NIGHT-M and NIGHT-0, refused with `staleBase`; NIGHT-M with `checkFailed`; and `recover()` reopening after `C.res`.
- Rows: a cut just after M1's refusal, at `X.res`, at `X.note`; and a refused delete of `result.json`, then of `note.json`.
- Expect: after the restart (or the next call, for a refused delete) the run is open with its answers, files equal BEFORE, memory is what the user left, `result.json` is gone and the note isn't shown. The order is always `result.json` first, so `note.json` never goes missing from a run that is still in doubt.
- Runs: [I].

**T-D1-49 Cuts inside the recovery itself**
- Verifies: X3, C5, C7, L7 (`at`), D1-A2.
- Steps: cut NIGHT-M at `W4.12`. Restart with `recover()` cut at each `A.*` point in turn, one after the other in the same home, up to `A.app` (9 restarts), then once whole. FC moves one day forward at each restart.
- Expect: AFTER, each key on one line, `applied` once. Ledger lines carry the `at` of `result.json`, not of the restart. `live` never moves after M1's repair.
- Runs: [I].

**T-D1-50 Twice is once**
- Verifies: D1-A2, N3, L2, X5.
- Steps: for each step *s* of C5: run NIGHT-M, take the files, then put `result.json` and the snapshot from before the night back and remove `applied`, so that C5 runs again over files already changed up to *s*. The snapshot is C5's last file, so no cut leaves the new one beside an older ledger; that is damage (T-D1-87). Then call `recover()` three times. [P] the same with 200 random change lists.
- Expect: ledger, candidates and pending are byte-identical to the first apply after each repeat. The second and third `recover()` give `nothing` and write no file.
- Runs: [U] + [P].

**T-D1-51 Random nights**
- Verifies: D1-A1, D1-A2, D1-A3, D1-A4 together, WHOLE, PAID, ONEWAY.
- [P] 12 cases in CI, 40 in the daily set (**heavy**), and as many as `SVAPNA_D1_NIGHTS` says on demand: one takes about 2 seconds. Each is 30 random acts: `begin`, `append`, `commit` with or without memory, `change` by the user, a user memory write, an outside commit, acknowledge, revert, a file fault on or off, `drop_run`, and a cut at a random point with a restart. A model in the test holds, per run, whether its commit point was passed, and every user act in order.
- Expect: at the end, with faults off, memory released by an acknowledge or a revert and `recover()` called, memory and files equal the model. No user removal has come back, no answer was lost, no run was applied twice.
- Runs: [P] + [I].

## Recovery (X)

**T-D1-52 The decision table**
- Verifies: X2, X3, X4, D1-R2, D1-R3, I (`recover`, `status`).
- Setup: a run in doubt with `memory` true, made by DSI. "Commit" says whether the dream's commit is on svapna's line.

  | Row | Memory | Commit | `pending` | `recover()` |
  |---|---|---|---|---|
  | a | `ok` | yes | no | `applied` |
  | b | `ok` | no | no | `reopened` |
  | c | `ok` | no | yes | `waiting` |
  | d | `held` | yes, at or below `last` | no | `applied` |
  | e | `held` | not found | no | `waiting` |
  | f | `held`, no `last` | any | no | `waiting` |
  | g | `unavailable` (git missing) | yes | no | `waiting` |
  | h | `ok`, a message on the line doesn't parse | not reached | no | `reopened` (T-D1-74) |
  | i | as h | not reached | yes | `waiting` |

- Expect also: `waiting` names the run and a `why` that tells the rows apart, `status()` is `inDoubt { run }`, and SNAP(H) is unchanged in the `waiting` rows. `recover()` never starts a git process that writes, in any row. [R] Memory's status and `has_pending` are looked at before the walk and again after it, and the walk may take 30 s in `recover()` and 5 s elsewhere: nothing can stop inside a walk, so a change in the middle of one isn't staged.
- Runs: [I].

**T-D1-53 While a run is in doubt**
- Verifies: X4, C1, C9.
- Setup: rows c, e and g of T-D1-52.
- Steps: `change` (drop a waiting instruction), `begin`, `read()`, `note(run)`, an M1 `write` (row c) and M1 reads. Then remove the cause (restart for c, revert for e, git back and `recheck()` for g) and call only `change`.
- Expect: `change` and `begin` give `unapplied { run }`, `f` isn't called, SNAP(D) unchanged. `read()` gives the state on disk; the note isn't shown; M1 works as its own state allows. Afterwards `change` alone settles the run, and its `f` sees the settled state.
- Runs: [U].

**T-D1-54 An applied run is never applied again**
- Verifies: X5, R3, C5, D1-A9, must not 4.
- Steps: apply NIGHT-M but refuse the delete of `result.json`. Then the user removes candidate `c0000005` and the waiting instruction `w0000003` (a deleted chat). Restart, `recover()`, `begin`, `change`. Again with the ledger's lines of that run removed by the test.
- Expect: neither item comes back, no ledger line is added, `recover()` gives `nothing` and deletes `result.json`. No applied run in the home has a `result.json` left.
- Runs: [U].

**T-D1-55 Outside changes on top of a recorded dream commit**
- Verifies: X2, X3, MA3, D1-G4, D1-A4.
- Setup: NIGHT-M cut at `W4.13`, so M1 has recorded the dream's commit `C`. While svapna is stopped, HG acts. Restart.

  | Row | Outside | User | Expected |
  |---|---|---|---|
  | a | a commit on `C` | nothing yet | `applied` while `held` |
  | b | a commit on `C` | acknowledges before `recover()` | `applied` |
  | c | `live` forced to a commit on `B0`, without `C`, with a tombstone for its node: without one M1 refuses the acknowledge of d (`idVanished`) | nothing yet | `applied` while `held` |
  | d | as c | acknowledges, then `recover()` | `applied`; the dream's node stays gone from memory |
  | e | as c | reverts, then `recover()` | `applied`; memory is at `C` |
  | f | `live` deleted | reverts | `applied` |
  | g | the state file deleted | nothing, then acknowledges | `waiting`, then `reopened` (no trusted commit, then an acknowledge without `Svapna-Outside-From`) |

- Expect: in a to f files equal AFTER, and later `recover()` calls, acknowledges and restarts change nothing more. In a and c, `begin` then gives `memory(held ...)`. In g files equal BEFORE and the answers are there.
- Runs: [I].

**T-D1-56 A dream commit cut off before M1 recorded it**
- Verifies: X2, X3, D1-R2, D1-A4.
- Setup: NIGHT-M cut at `W4.12` (`live` at `C`, `last` still `B0`, `pending` set), then an outside commit on `C`. Restart.
- Steps: `recover()`; then (a) acknowledge, (b) revert; `recover()`; then build again on the new `live`.
- Expect: `waiting` while held, and nothing is removed. After (a) and (b): `reopened`, files equal BEFORE, answers there. The second commit succeeds in (b): AFTER. In (a) the node is already in the acknowledged tree, so a memory set that changes nothing gives `memory(noChange)` with the run still open, and a build without it gives `applied`. Each event counts once.
- Runs: [I].

**T-D1-57 A forged trailer isn't believed**
- Verifies: MA3, X2, D1-R5, D1-A4.
- Setup: a run in doubt at `C.res` (its commit was never made).
- Rows, outside commits by HG: (a) a byte-exact copy of the message `write_run` would make, only parent `B0`; (b) the same, acknowledged; (c) a forged acknowledge message on top of it, naming the forged commit as `Svapna-Outside-From`, all inside the outside range, then acknowledged; (d) as (a), then reverted.
- Expect: (a) `waiting`. (b), (c), (d) `reopened`: no event of the run is applied.
- Runs: [I].

**T-D1-58 After "Start memory fresh"**
- Verifies: X3, D1-R4, D1-A4.
- Rows: (a) NIGHT-M cut at `W4.13`, then an object of `C` damaged, so memory is `unavailable { corruptObject }`; (b) cut at `C.res`, then `held` with no `last`; (c) NIGHT-0 cut at `C.res`, then `unavailable`.
- Steps: `recover()`, `start_fresh()`, `recover()`, `begin`, `commit` on the new trusted commit.
- Expect: (a), (b) `waiting`, then `reopened`; the stored answers are all found; the second commit puts the dream's node, with its root, in the new memory and the files equal AFTER, once. (c) applied at the first `recover()`. No file of `dreams\` is moved or removed by the fresh start.
- Runs: [I].

**T-D1-74 A commit on svapna's own line that can't be judged**
- Verifies: X3 (`unclear`), X4, MA3, D1-T3.
- Setup: a run in doubt with memory `ok` and no `pending` entry; by HG, with the state file set to match, the line above `B0` holds (a) a commit whose message doesn't parse, (b) a commit with two parents, (c) a commit whose object holds another commit's bytes, so its re-hash fails. (One that kills git's reader each time gives `waiting`: T-D1-64 o2.) Each once with the dream's commit `C` below it, and once without `C`.
- Steps: `recover()`; `change` that drops a waiting instruction; `begin`; `commit` with a `build` that reads live memory and leaves out a node that is already there. Then the same with memory `held`, and with no trusted commit.
- Expect: `reopened`, with one diagnostics line naming the reason. `change` works, the answers are all found, and the second commit gives `applied`: each event is in the ledger once and the node is in memory once, also when `C` was there. While `held`, or with no trusted commit: `waiting`, and nothing is removed. When `C` lies above the odd commit the walk finds it first: `applied`.
- Runs: [I].

**T-D1-59 Memory comes back by itself, or moves on**
- Verifies: X1, X4, D1-R7.
- Steps: (a) row e of T-D1-52, then revert, with no call to `recover()`; then `change`. (b) Row d's commit, then three user memory writes before the first `recover()`. (c) `DreamState` and `recover()` called while M1's K still runs.
- Expect: (a) D1 registers no listener with memory: SNAP(D) is unchanged until `change`, which settles the run first. (b) `find_run` finds the commit below the later ones: `applied`, and the user's writes stay. (c) `recover()` waits for K, never decides on a half-started memory.
- Runs: [U].

**T-D1-60 More than one unfinished run**
- Verifies: X6, R1, I (`recover`).
- Setup, by copying folders: run 1 older than run 2.

  | Row | Run 1 | Run 2 | Expected |
  |---|---|---|---|
  | a | open | open | `begin` resumes 2; 1 is byte-identical until 2 ends; then `begin` resumes 1 |
  | b | in doubt, happened | open | 1 applied, 2 stays open |
  | c | in doubt, happened (NIGHT-0 putting `c0000007` as X) | in doubt, happened (putting it as Y) | both applied, oldest first: Y |
  | d | in doubt, can't be told | open | `waiting { run 1 }`; `begin` gives `unapplied { run 1 }` |
  | e | in doubt, didn't happen | in doubt, didn't happen | neither applied, 2 is the open run |

- Expect also: `recover()` returns `nothing` in a, `applied { run 1 }` in b, `applied { run 2 }` in c, `reopened { run 2 }` in e. No run is dropped, no answer lost.
- Runs: [U].

## Starting fresh (SF)

PR2 brings `start_fresh`. T-D1-80 to T-D1-83 also need D3, D6, D7, D9, D10a or D12, as each case says. They stand here because D1-A12 names them, and each row runs from the PR that brings its other half.

- **OLD** is SEED with one applied run, one open run with two stored answers, and line 2 of the ledger broken by the test. So dream state is `unavailable { damaged }`, and memory is `ok` at `B0`.
- **FRESH** is `start_fresh(seen)` with the reason that `status()` gives at that moment. **ASIDE** is the folder `dreams.broken-<time>\` that it leaves in H.
- **WHOLE** and **PAID** don't hold across a fresh start: giving up what is stored is its purpose. They hold again from then on.

**T-D1-75 From damaged files and from a newer format**
- Verifies: SF1, SF2, SF3 (the line), SF7, L3, D1-P1, D1-S1, D1-A12.
- Rows: (a) OLD; (b) candidate PA isn't JSON; (c) candidate PA has `"v":2`; (d) the snapshot has `"v":2`; (e) `meta.json` of the open run is cut to half; (f) NIGHT-M is cut at `W4.13`, and pending `user` isn't JSON.
- Steps: FRESH at T0; `status()`, `read()`, `runs()`, `begin`. Then a restart.
- Expect:
  - ASIDE holds the whole old `dreams\`: its SNAP equals SNAP(D) from before, byte for byte.
  - The new `ledger.jsonl` has one line. ASIDE is `dreams.broken-20261222T220000Z`, the key is `fresh:20261222T220000Z`, the kind is `fresh`, `day` is `2026-12-23`, and `base` is memory's trusted commit. SEAM-FS shows the rename first, then the line.
  - `status()` is `ready`. `read()` has no score, bench state, strike, source, watermark, candidate or waiting instruction, and gives the time, `day` and `base` of the fresh start. `runs()` is empty, and `begin` gives a new run that isn't `resumed`.
  - Everything else in H is byte-identical: memory with its tombstones, the chats, the projects, the settings and the stored yes.
  - After the restart `recover()` gives `nothing`, and the ledger still has one `fresh` line. In (f) the night in doubt is never applied: its commit stays in memory and none of its events is in the ledger.
- Runs: [U]; (f) [I].

**T-D1-76 When it is refused**
- Verifies: SF1, D1-S1, D1-A12, I (errors).

  | Row | Dream state | Memory | `seen` | Answer |
  |---|---|---|---|---|
  | a | `ready` | `ok` | `damaged` as it was before a repair by hand and `recover()` | `notAllowed` |
  | b | `inDoubt` | `ok` | any | `notAllowed` |
  | c | `guardFailed`: `candidates\` is a junction into V | `ok` | that reason | `notAllowed` |
  | d | `damaged` | `ok` | `newerFormat` for the same file | `notAllowed` |
  | e | `newerFormat` | `ok` | `damaged` for the same file | `notAllowed` |
  | f | `damaged` | `held` | that reason | `memory(held ...)` |
  | g | `damaged` | `unavailable` | that reason | `memory(unavailable ...)` |
  | h | `damaged`, found while a `Run` is still held | `ok` | that reason | `busy` |
  | i | `damaged`, then the test repairs the file by hand, with no other call | `ok` | that reason | `notAllowed`: the state is judged anew |

- Expect: SNAP(H) and SNAP(V) are unchanged, no `dreams.broken-*` folder exists, and `status()` is what it was, except in i, where it is `ready` with everything that was stored. With the reason of the moment, d and e then work. h works once the `Run` is released. After an acknowledge or a revert, f works, and `base` is the commit that is trusted then.
- Runs: [U].

**T-D1-77 The rename fails**
- Verifies: SF2, I (errors), D1-A12.
- Rows: (a) SEAM-FS refuses the rename; (b) another process holds `ledger.jsonl` open without delete sharing, for longer than the retry time.
- Expect: `io { path }`. SNAP(H) is unchanged: no ASIDE, no new ledger, and `status()` gives the same reason. When the cause is gone, FRESH works as in T-D1-75, with one ASIDE.
- Runs: [U].

**T-D1-78 A cut between the rename and the line**
- Verifies: SF2, SF3 (the line), L7, D1-A12.
- Rows: OLD, FRESH with a cut at (a) `F.ren`; (b) `F.led-half`; (c) `F.led`; (d) no cut, but SEAM-FS refuses the write of the line, and the fault is then taken away; (e) as a, and an outside commit has put memory on hold before the restart; (f) as a, and memory is `unavailable` at the restart. The restart comes one day later on FC.
- Steps: `recover()`, twice; then a `change` with one event.
- Expect, (a) to (d): after the first `recover()` there is one whole `fresh` line in every row. Its key and `day` are those of ASIDE's name, not of the restart, and its `base` is `B0`. SEAM-FS shows no other write in D before that line, the torn bytes of (b) aside. `status()` is `ready` and the state is empty. The second `recover()` writes nothing. The new event stands after the `fresh` line. ASIDE is byte-identical to the old `dreams\`.
- Expect, (e) and (f): `recover()` gives `waiting`, again and again, and SNAP(H) is unchanged. Once memory is `ok` (an acknowledge or a revert in e, the cause gone in f), the next `recover()` writes the line as in a, with the commit that is trusted then as `base`.
- Runs: [I]; (d) [U].

**T-D1-79 Twice in a row**
- Verifies: SF1, SF2, SF3 (the line), D1-A12.
- Steps:
  1. FRESH at T0.
  2. At once, the same call with the same `seen`.
  3. A user memory write, so memory is at `B1`. The test breaks the new ledger. FRESH at T0 plus one hour.
  4. On a copy of the home before step 3's call: the same call, cut at `F.ren`, then a restart.
  5. On another copy: the same call with FC still at T0, so the folder's name is taken.
- Expect: 2 gives `notAllowed`, and there is still one ASIDE and one `fresh` line. 3 leaves two folders: the first is unchanged, and the second holds the ledger of step 1. The new ledger has one line, with the second time and `base` `B1`. 4 ends the same: the line is written for the newest folder, though the older one had its line. 5 ends as 3, and the second folder is `dreams.broken-20261222T220000Z-2`. One more restart after 3, 4 or 5 adds nothing.
- Runs: [I].

**T-D1-80 What came before no longer counts**
- Verifies: SF3, D1-S1, D1-A12.
- Needs D5, D7, D8, D9 and D10a. Setup: every act of the table is done once, then the ledger is broken as in OLD, then FRESH, then every act once more, on memories and chats of its own. Then a restart, and a dream each night until the labels are final.

  | The act | From before | From after |
  |---|---|---|
  | the user moves a memory | `placedByUser`, and nothing else (Paril, 29 Dec 2026: T-D7-64) | D7 US2's event |
  | the user rewords a memory | no event | D7 US2's event |
  | the user rejects a memory, or undoes a night | not worked through again: no event, no change of a candidate or an item | worked through (D10a SM5) |
  | typed words contradict a live memory | no points | -25 |
  | a task is blamed on a memory | no strike | a strike |
  | typed words state a new preference | an observation: they can still teach | the same |
  | typed words support a live memory | they can be its evidence | the same |
  | `/remember` | no item | one item |
  | `/remember` with the text of a line in the box | adds no source to the box's item | adds its source |
  | a typed line in the preferences box | one item at once, with a new id and the time of FRESH | one item |
  | the same, and the user drops its item | one item again, as in the row above | no item |

- Expect: the commit `base` itself belongs to "before". What the user rejected from memory keeps its tombstone in both columns. One more restart and one more night add nothing for the first column. D8 has no window from before.
- Runs: [I].

**T-D1-90 The line `placesRead`**
- Verifies: SF3, L2, L6 (issue 347, fault 4).
- Expect: its key and its field `base` are L2's. It is written once for one `base`; the same key a second time does nothing; a line with another key, a missing field or a `base` that is no commit id is refused. It is in the state after a restart, from the snapshot and from the whole ledger alike. A snapshot of before the change is read, and says that nothing was read back. Without a fresh start the state keeps the `base` as the place where the ledger began anew; with one it keeps none. That is the same from the snapshot and from the whole ledger, and a snapshot without that field is read, with none.
- Runs: [U].

**T-D1-81 The night counts as used up**
- Verifies: SF4, D1-S2, D1-A12.
- Needs D6. Zone +05:30. The model is D4's scripted caller SC, and the old files hold `spend` lines of the same night.

  | Row | FRESH, local time | `/dream now`, local time | Model calls |
  |---|---|---|---|
  | a | 23 Dec, 03:30 | 23 Dec, 03:40 | none |
  | b | 23 Dec, 03:30 | 23 Dec, 21:59:59 | none |
  | c | 23 Dec, 03:30 | 23 Dec, 22:00:00 | allowed, up to the cap |
  | d | 23 Dec, 21:59 | 23 Dec, 22:01 | allowed, up to the cap |
  | e | 23 Dec, 22:01 | 24 Dec, 21:59:59 | none |
  | f | 23 Dec, 22:01 | 24 Dec, 22:00:00 | allowed, up to the cap |

- Expect: in a, b and e `spent(night)` says that the night is full. "None" includes the counting of tokens, since that sends the text too (D6 B2). The steps without a model still run there (D6 B7). A restart between the two times changes nothing. In c, d and f the night has its one normal cap, and nothing is carried over.
- Runs: [I].

**T-D1-82 Scores and the bench afterwards**
- Verifies: SF5, SF7, D1-S3, D1-A12.
- Needs D3 and D7. Setup: OLD, with these files in memory at `base`. Then FRESH and the next dream, without a model call.

  | Row | The file | After the next dream |
  |---|---|---|
  | a | live, score 80 | live, 50 |
  | b | live, on the deletion bench with score 12 | live, 50, on no bench |
  | c | in `bench/`, was live once and was hidden for its stale code | live again, 50 |
  | d | in `bench/`, on probation, never live | deleted, reason `dropped` |
  | e | in `bench/`, `held` as an action habit, never live | deleted, reason `dropped` |
  | f | in `bench/`, never live, edited by the user, so `protected` | byte-identical, named in the note |
  | g | as c, and the user edited it while it was hidden | live again with the user's text, 50 |

- Expect: whether a file was live once comes from memory's history, since the ledger is empty. d and e aren't rejections: their tombstones have `dropped`, and nothing is stored as rejected. Between FRESH and that dream, no file of memory changes. The dream after that changes none of these files. A memory that a later dream puts on the bench has its normal probation.
- Runs: [I], git.

**T-D1-83 The old folder goes with the first deleted chat**
- Verifies: SF6, F5 (deleting), D1-S4, D1-A12.
- Needs D10a; row d needs D12.
- Rows:
  - (a) FRESH, then the user deletes a chat that nothing in ASIDE came from;
  - (b) the chat was deleted while dream state was damaged, so its cleaning waits, then FRESH;
  - (c) as a, with two set-aside folders;
  - (d) FRESH, then "Delete forever" of a memory;
  - (e) as a, and in ASIDE there are a junction to a folder in V, a hard link to a file in V, and a file symlink (DM);
  - (f) as a, with a cut in the middle of the deletion, then a restart;
  - (g) FRESH, and automatic retention removes a chat (D10a CD7); the user deletes none.
- Expect: in (a) to (f) no `dreams.broken-*` folder is left, whole or in part; in (b) this comes right after FRESH, without another delete. In (e) only the links' own names go: SNAP(V) keeps its files and bytes, link counts aside. The new `dreams\` keeps its `fresh` line and `status()` stays `ready`. In (a) a `memory.broken-<time>\` folder beside it is untouched. In (g) ASIDE is byte-identical the next day.
- Runs: [I], the symlink needs DM.

**T-D1-84 The old folder goes after 30 days**
- Verifies: SF6, F5 (deleting), D1-P2, D1-A12.
- Written for the recommended answer (a). Zone +05:30. FRESH at T0, which is 23 Dec local. The user deletes no chat. ASIDE holds a junction to a folder in V.
- Rows: (a) `trim` at `2027-01-21T18:29:59Z` (day 29); (b) a restart at that time; (c) `trim` at `2027-01-21T18:30:00Z` (day 30); (d) a restart at that time, with dreams off; (e) as c, with a second set-aside folder from 24 Dec; (f) `trim` with FC set back to before T0.
- Expect: (a), (b) and (f) ASIDE is byte-identical. (c) and (d) it is gone, and SNAP(V) is unchanged. (e) only the older folder goes. In every row the new `dreams\` is unchanged, and the next `recover()` writes no second `fresh` line.
- Runs: [I].

## Additions to M1 and the store (MA)

**T-D1-61 The dream commit's message**
- Verifies: MA1, D1-A10, M1 C1 to C3.
- Golden messages for `write_run` with one node in PA, and with nodes in `user`, PA and PB plus a bench file:

  ```
  svapna memory: dream

  Svapna-Actor: dream
  Svapna-Action: dream
  Svapna-Dream-Run: <runId>
  Svapna-Project: <PA>
  Svapna-Node: k3m9q2xa
  Svapna-Node: t5v6w7y8
  ```

- Rows that must not parse: the trailer with actor `user`; with action `edit`; action `dream` without the trailer; two run trailers; a run id that isn't a lowercase UUIDv7; the trailer after `Svapna-Project`.
- Expect: byte-equal golden messages. `write` with action `dream` gives `invalidChange`, before any process, whatever the actor; `write` with actor `dream` and action `edit` works as before with no run trailer. M1's eight golden messages are unchanged, and M1's list of keys and words gains exactly these two. Until D10a raises the protocol version, `memory.history` gives the commit no `action`, with actor `dream` and own true. PR1 raises no protocol number (review).
- Runs: [U] + [I].

**T-D1-62 `write_run` is `write`**
- Verifies: MA1 (as `write`, and `moved`).
- Steps: M1's cases for W4's order, refusals (`staleBase`, `held`, `unavailable`, `emptyChange`, `noChange`, `invalidChange`, `checkFailed`), cuts and lost ref updates (T-M1-121, T-M1-122) also run through `write_run`.
- Expect: the same results as through `write`, except the message. Every error carries `moved`: `no` for each refusal before W4 step 12, and at step 12 when `live` read again is `base`; `unknown` when that read fails or finds anything else.
- Runs: [I].

**T-D1-63 `at_live`**
- Verifies: MA2, C2.
- Rows: (a) `ok`, `base` is `live`; (b) `base` is an older commit; (c) `held`; (d) `unavailable`; (e) an outside commit M1 hasn't seen yet; (f) a guard plant; (g) `f` fails; (h) a user `write` waiting at the lock while `f` runs; (i) reads during `f`.
- Expect: (a) `f` runs once, under the exclusive lock, and its value is returned. (b) `staleBase { live }`, (c) `held`, (d) `unavailable`, (e) `held` with the state moved to held, (f) `unavailable { guardFailed }`: `f` not called. (g) its error comes back, memory unchanged, the lock released. (h) the write starts after `f` ends. (i) reads wait up to their deadline. `live`, the state file and the object count never change. [R] `f`'s type gives no way to reach the repo.
- Runs: [U] + [R].

**T-D1-64 `find_run`**
- Verifies: MA3, D1-A10, D1-R3, D1-R5.
- Setup: line `F` (first commit), `B0`, `C` (run R, parent `B0`), `U1`, `U2`; variants by HG with the state file set to match.

  | Row | Line and call | Result |
  |---|---|---|
  | a | trusted `U2` or `C`; (R, `B0`) | `found` |
  | b | trusted `B0`; (R, `B0`) | `notFound` |
  | c | another run id | `notFound` |
  | d | `base` = `U1`: the walk stops before `C` | `notFound` |
  | e | `base` = `F`: `C` is on the way, its parent isn't `F` | `notFound` |
  | f | `base` an id that isn't in the repo | `notFound` |
  | g | acknowledge with `Svapna-Outside-From: C` | `found` |
  | h | acknowledge with `Svapna-Outside-From: B0`, `C` inside its outside range | `notFound` |
  | i | acknowledge without `Svapna-Outside-From`, `C` below it | `notFound` |
  | j | two acknowledges, the older one from `C` | `found` |
  | k | `held`, `last` = `U1` or `C` | `found` |
  | l | `held` with no `last`; `unavailable` | `unclear`: no trusted commit; not now |
  | m | `U1`'s message doesn't parse | `unclear` |
  | n | the message of `F`, below `base`, doesn't parse | `found` |
  | o | `U1` is missing, over its cap, or fails its re-hash | `unclear`: broken |
  | o2 | the reader dies on `U1` twice; `U1`'s file is locked; the deadline passes, before the lock or during a read | `unclear`: not now |
  | p | `U1` has two parents, one of them `C` | `unclear` |
  | q | an outside commit with an unparseable message inside an acknowledged range | as without it |

- Expect also: `found` gives the commit's id. `unclear` carries its reason, and l, m, o, o2 and p can be told apart. The lock is held once for the whole walk. The lock is taken shared, no process but M1's reader runs, and nothing is written.
- Runs: [U].

**T-D1-65 `has_pending`**
- Verifies: MA5, M1 S1.
- Rows: a fresh `ok` memory; at W4's gate after step 11; after a write; after a write whose step 13 couldn't clear the file (in the same process, and after a restart that repairs it); after a successful later write; after `start_fresh()`.
- Expect: false, true, false, true then false, false, false. It starts no process.
- Runs: [U].

**T-D1-66 What the store opens up**
- Verifies: MA4.
- Steps: the append of several lines, the bounded JSONL read and the local day, called from outside the crate: a batch of 3 lines; a tail that is torn, has no line end, or is whole with a bad line further up; a file at and over the line cap; days around midnight in +05:30, -08:00 and across a clock change in `Europe/Berlin`.
- Expect: one write and one flush per batch. Only the end of the file is checked, also when a torn tail is cut; the caller's `.torn` file is asked for only then, and nothing is cut before it is kept. A line over the cap is a typed error with bounded memory, and nothing of its batch is written; the day is the local calendar day. All P1.2 test targets pass unchanged, and no file of `crates/store/tests` is edited in PR1 [S].
- Runs: [U] + [S], no git.

## Policy, dependencies, status and size

**T-D1-67 The agent can't touch dream state**
- Verifies: Y1, Y2.
- [U] In `crates/policy`, for `dreams\ledger.jsonl` and `dreams\pending\user.json`: `read_file` is denied in every mode; `write_file` and `edit_file` ask with no Always allow in Ask and Accept edits and are hard stops in Auto; `echo x >> ~/.svapna/dreams/ledger.jsonl` and the same on `pending/user.json` ask in every mode and are hard stops in Auto.
- [S] No verdict-engine source changed, and A1's golden verdict files are byte-identical.
- [U] Y2 as accepted: a forged but well-formed candidate file, not linked, is read as it is (this pins the limit of F5, not a wish).
- Runs: [U] + [S], no git.

**T-D1-68 Dependencies and callers**
- Verifies: Y3, C10, "What this package delivers", must not 1.
- [S] `cargo metadata`: `svapna-dream` depends on `svapna-memory`, `svapna-store`, `svapna-winsys` and, from D6 on, `svapna-provider` (it asks the paid questions itself), and never, directly or through another crate, on `svapna-agent` or `svapna-judge`. No shipped crate depends on it yet. Outside `svapna-dream` and tests, no source builds a path under `dreams` or calls `write_run`, `at_live` or `find_run`; inside it, memory is changed through `write_run` only. `deny.toml` covers the crate.
- Runs: [S].

**T-D1-69 `status()` and `read()` through a day**
- Verifies: I (`open`, `status`, `read`, `recover`), D1-P1.
- Steps: `status()` and `read()` as the very first calls after `open`, with a healthy home, a run in doubt, a damaged ledger and a linked `candidates\`. Then repair the damage while svapna runs, and call `recover()`.
- Expect: `ready`; `inDoubt { run }`; `unavailable { damaged }`; `unavailable { guardFailed }`, each without `recover()` first. `read()` gives the state, or `unavailable` with the same reason, never a silently empty state. After the repair `recover()` works and `status()` is `ready`, with no restart. In all rows memory, chats and tasks are unaffected: M1's `write` succeeds.
- Runs: [U].

**T-D1-70 Size**
- Verifies: D1-A11, L8, L6.
- Setup: a ledger of 100,000 lines over 2,000 nodes with a fitting snapshot.
- Expect: best of five fresh starts: the first `change` under 30 seconds, `read()` from the snapshot under 5 seconds. D1-A11's 5 seconds and 1 second hold for an optimised build; the test build isn't optimised and a CI runner is busy, so the case asserts only what a quadratic fault would break. The measured values are printed. No ratio is asserted.
- Runs: [U] **heavy**, no git.

**T-D1-85 Damage that only an unfinished run would meet**
- Verifies: X7, SF1.
- Rows: line 1 of an open run's `observations.jsonl` isn't JSON; line 2 of its `debates.jsonl` is no answer; line 1 of a trace of a run in doubt isn't JSON; the `result.json` of a run in doubt changes the score of a node that has none; a trace of an applied run is damaged.
- Expect: in the first four, every call gives `unavailable { damaged }` with that file and line from the first load on, SNAP(D) is unchanged, and `start_fresh` with that reason works. In the last, `status()` is `ready`, `change` works, and only `spent` fails, for the nights the run counts for.
- Runs: [U].

**T-D1-86 A file that another program holds**
- Verifies: I (`status`, errors), SF1, D1-P3 (a) (Paril, 24 Dec 2026).
- Rows: another handle holds candidate PA, or the ledger, without any sharing, for longer than the retry time.
- Expect: `status()` is `unavailable { io { path } }`; `read()`, `recover()` and `change` give `io { path }`; `start_fresh` with that reason gives `notAllowed`. SNAP(D) is unchanged. Once the file is free, the next `status()` is `ready` with no other call, and the open run and its answers are there.
- Runs: [U].

---

## Automation

PR1, 24 Dec, on MA1 to MA5 as built. `crates/memory/tests/d1` borrows the helpers of `m1`, `m1_write` and `m1_outside`; build `m1_read_spy` and `m1_cut` first when running it alone.

| Cases | File |
| --- | --- |
| 61 | `d1/messages.rs`, `m1_write/messages.rs` (M1's list), `m4/f_reads.rs` (history) |
| 62 | `d1/writes.rs`, `d1/cuts.rs` (T-M1-121 and 122 through `m1_cut`) |
| 63, 65 | `d1/at_live.rs`, `d1/pending.rs` |
| 64 | `d1/find_run.rs`, `m1/statics.rs` (the list of T-M1-182) |
| 66 | `crates/store/tests/d1.rs`; the write is counted by Windows, the flush is read from the source |

By review, not by a test: 63's [R], and that no older file of `crates/store/tests` changed.

PR2, 24 Dec: one target, `crates/dream/tests/d1`, which borrows the same helpers. `lab.rs` holds the fixtures with their exact bytes and one log of every file call and step; `cut.rs` is DSI, the test binary started again, so there is no new helper binary.

| Cases | File |
| --- | --- |
| 01 to 04, 71 | `files.rs` |
| 05, 06, 72 (a, b) | `capped.rs` |
| 07, 08 | `links.rs`, and `crates/winsys/tests/hold_folder.rs` for the hold |
| 09 | `quiet.rs` |
| 10, 11, 13, 14 (one process), 16, 19 | `runs.rs` |
| 17, 18, 84 | `trim.rs` |
| 20 to 24, 28, 90 | `ledger.rs`; 90's snapshot without the order of the runs is in `snapshot.rs` |
| 25 to 27, 87, 88 (a to g), 89 | `snapshot.rs`; 88 (h) is T-D1-46's |
| 29 to 31 | `items.rs` |
| 32 to 37, 39 to 41, 43, 73 (a, b, d) | `commit.rs` |
| 12, 14, 15, 44, 46 to 49, 73 (c) | `cuts.rs` |
| 38, 42, 52, 53 | `doubt.rs` |
| 45, 50 | `applying.rs` |
| 51 | `nights.rs`, and `heavy.rs` for the many |
| 54 to 60, 74 | `recovery.rs` |
| 69, 85, 86 | `status.rs` |
| 75 to 79 | `fresh.rs` |
| 70, 72 (c) | `heavy.rs` (**heavy**: in `ci.ps1`'s daily list, C24.22) |
| 67 | `crates/policy/tests/a1/d1.rs` |
| 68 | `statics.rs` |

The target takes about 2 minutes on 4 CPUs without the heavy tests. 24 Dec: 41 faults were put into the code one at a time (the order of writes, each decision of recovery, the refusals, caps, links, locks, trimming, the fresh start). Each was caught but one that changes nothing: `read` checks its cap twice, and the fault took out one check. The fault in what reads give while a run is in doubt was missed at first; T-D1-45 has a check for it now.

## Coverage map (spec rule to cases)

| Rule | Cases |
| --- | --- |
| F1 | 01, 10, 19 |
| F2 | 02, 03, 13, 71 |
| F3 | 04 |
| F4 | 05, 06, 72 |
| F5 | 07, 08, 12, 18, 71, 83, 84 |
| F6 | 01, 13, 26, 29, 72, 87, 88, 89 |
| F7 | 09, 22, QUIET |
| R1 | 10, 12, 60 |
| R2 | 02, 16, 39 |
| R3 | 11, 12, 13, 16, 46, 54 |
| R4 | 14, 15, PAID |
| R5 | 17, 18 |
| L1 | 02, 43 |
| L2 | 21, 22, 28, 50 |
| L3 | 20, 22, 75 |
| L4 | 20, 22, 24 |
| L5 | 19, 20, 22, 24, 25 |
| L6 | 02, 25, 26, 27, 70, 72, 87, 88 |
| L7 | 23, 24, 28, 49, 78, 88, 89 |
| L8 | 27, 70 |
| N1 | 02, 22, 29 |
| N2 | 22, 30, 31 |
| N3 | 29, 30, 50 |
| N4 | 29 |
| C1 | 10, 35, 40, 53 |
| C2 | 41, 63 |
| C3 | 02, 32, 33 |
| C4 | 22, 32, 33, 34, 35, 39, 46, 73, 89 |
| C5 | 02, 18, 27, 32, 45, 46, 49, 54 |
| C6 | 36, 37, 38, 48, 73 |
| C7 | 08, 28, 45, 49, 89 |
| C8 | 16, 42 |
| C9 | 11, 32, 39, 46, 53 |
| C10 | 22, 35, 43, 44, 68 |
| X1 | 41, 59 |
| X2 | 38, 46, 47, 52, 55, 56, 57, 73 |
| X3 | 15, 46, 48, 49, 52, 55, 56, 58, 74 |
| X4 | 34, 38, 40, 45, 52, 53, 59, 74 |
| X5 | 50, 54 |
| X6 | 60 |
| X7 | 85 |
| SF1 | 75, 76, 79, 85, 86, 87, 89 |
| SF2 | 75, 77, 78, 79 |
| SF3 | 75, 78, 79, 80, 90 |
| SF4 | 81 |
| SF5 | 82 |
| SF6 | 83, 84 |
| SF7 | 75, 82; the dialog's words are D10b RU6's |
| MA1 | 32, 38, 61, 62 |
| MA2 | 33, 36, 63 |
| MA3 | 55, 57, 64, 74 |
| MA4 | 17, 66 |
| MA5 | 38, 65 |
| Y1 | 67 |
| Y2 | 07, 67 |
| Y3 | 68 |
| I (calls, errors, time, diagnostics) | 01, 09, 10, 14, 16, 19, 34, 52, 60, 69, 76, 77, 86 |
| D1-P1 | 31, 69, 75 |
| D1-P2 | 84 |
| D1-P3 | 86 |
| Must nots 1, 2, 3, 4, 5 (in the spec's order) | 1: 32, 68, ONEWAY; 2: 32, ONEWAY; 3: 32, ONEWAY; 4: 54; 5: 04, 06, 08, 13, 24, 31, 87, 89, its exception 83, 84 |
| D1-A1 | 12, 44, 46, 47, 48, 51 |
| D1-A2 | 49, 50, 51, 89 |
| D1-A3 | 35, 36, 43, 51 |
| D1-A4 | 51, 55, 56, 57, 58 |
| D1-A5 | 20, 21, 23, 24, 25, 26, 87, 88, 89 |
| D1-A6 | 05, 07 |
| D1-A7 | 28, 40, 42, 44, 45 |
| D1-A8 | 14, 15 |
| D1-A9 | 17, 18, 54 |
| D1-A10 | 61, 64 |
| D1-A11 | 70 |
| D1-A12 | 75, 76, 77, 78, 79, 80, 81, 82, 83, 84 |
| D1-G1 to G6 | G1: 20; G2: 29; G3: 15, 46; G4: 55; G5: 33, 47; G6: nothing to test here (D7) |
| D1-R1 to R11 | R1: 38; R2: 52, 56; R3: 52, 64; R4: 58; R5: 57, 64; R6: 41; R7: 41, 59; R8: 42; R9: 32, 54; R10: 40; R11: 60 |
| D1-T1 to T5 | T1: 47, 58; T2: 13; T3: 74; T4: 39; T5: 71 |
| D1-S1 to S5 | S1: 75, 76, 80; S2: 81; S3: 82; S4: 83; S5: nothing to test here (D10b) |

## Answered

Fable, 22 Dec 2026. All are rules in the spec now.

- **Q1** Changes name their `store` (N3).
- **Q2** Only an empty folder, or one with just a temp file of `meta.json`, is leftovers (R3): 12, 13.
- **Q3** A newer snapshot is `newerFormat` (F3): 04.
- **Q4** Over a cap is `damaged`; the snapshot has 64 MiB and isn't used above it (F4): 05, 06, 72.
- **Q5** A failed apply after the commit returns `unapplied` (C4): 45.
- **Q6** Reads give the last whole state (X4): 40, 53.
- **Q7** The first call loads the state; `recover()` can end `unavailable` (I): 69.
- **Q8** A run's ledger lines carry `result.json`'s `at` (L7): 49.
- **Q9** Changed: a note alone is applied, not `empty` (C4): 39.
- **Q10** `memory` false is applied even while memory is `unavailable` (X2): 47, 58.
- **Q11** The first of two equal keys in a list wins; two lines in the file are accepted (L2, L6): 21.
- **Q12** Strict keys, ids and kinds; added: later kinds raise `v` (L2, L3, F3): 04, 22, 24.
- **Q13** One result for several runs (I): 60.
- **Q14** A whole `result.json` counts, whatever error came with it (C6): 73.
- **Q15** Changed: `unclear` reopens, except with no trusted commit (X3): 52, 74.
- **Q16** Unknown names stay; D1's own temp files go (F2): 13, 71.
- **Q17** Changed: `moved` is `no` when `live` read again is `base` (MA1): 37, 38, 62.

On "Starting fresh", 23 Dec 2026. All accepted, and rules in the spec now.

- **Q20** A set-aside folder is the one exception to "never delete a file D1 can't read" (last must not, SF6): 83, 84.
- **Q21** The folder's time has M1 B3's form, with `-2` when the name is taken (SF2): 75, 79.
- **Q22** `busy` while a run holds the run lock (SF1): 76.
- **Q23** The state is judged anew under the locks (SF1): 76.
- **Q24** After a cut with memory not `ok`, dream state stays `waiting`; the line has the folder's time and day (SF2): 78.
- **Q25** `spent` says the night is full, and `read()` gives the time, `day` and `base` (SF3, SF4, D6 B5): 75, 81.
- **Q26** A file that was live once comes back also when the user edited it, with 50 (SF5): 82.
- **Q27** Only a chat the user deletes takes the folder with it, never automatic retention (SF6, D10a CD7): 83.

## Open

- **Q18** `moved` has no value for a swap lost at W4 step 12 to an outside commit: `live` was read, and is neither `base` nor the dream's commit. Used in T-D1-38 (e): `unknown`, so the run waits while memory is held. Settled: MA1 says so.
- **Q19** X3 reopens the run for `unclear` "for any other reason", which includes a commit that can't be read. T-D1-74 (c) uses that for a damaged object. Settled: a read that fails only for now (a deadline, a locked file, a reader that died) waits (X3).
- **Q28** (29 Dec) Who notices a ledger that is deleted or cut while svapna runs? Settled: it is damage as soon as the next line would be added, and nothing is written (F6): 89.
