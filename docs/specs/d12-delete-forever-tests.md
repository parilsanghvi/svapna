# D12 delete forever: test cases (written from the spec, before any code)

Test agent, 23 Dec 2026. Source: `docs/specs/d12-delete-forever.md` as of 23 Dec 2026, with the 24 questions of these cases settled and D12-P2 answered as (b), svapna's own line only. Read with it: [d1-dream-state.md](d1-dream-state.md) (F, L, MA3, SF), [d3-memory-changes.md](d3-memory-changes.md) (FM6, WR), [d7-scores.md](d7-scores.md) (US, E), [d8-is-it-helping.md](d8-is-it-helping.md) (RE, WO), [d9-waiting-list.md](d9-waiting-list.md) (M, C, E), [d10a-note-and-undo.md](d10a-note-and-undo.md) (CD, UD), M1 (S, W, K, X, B, C, H), M2 (LK, CK), M3 (PN, MO, MA, RC, DV), M4 (HK, SV, RD, WR, OP, ER) and M5 (DL, DR). No Rust or TypeScript code was read, and nothing was built or run.

**What must hold for the user.** Every case serves one of these:

1. What they delete for good is gone from svapna's memory and dream files, in every version. What can't go is named before they press.
2. Nothing else changes. Every other memory keeps its text, versions and dates, and old tasks still open.
3. It happens whole or not at all, and a power cut never leaves something between.
4. It never happens without their press.

(Q1) to (Q24) mark a place that a question settled, listed under [Answered](#answered). **[P1]** and **[P3]** mark what rests on Paril's open answers D12-P1 (the words) and D12-P3 (the same sentence under another memory).

## Conventions used by every case

The conventions of [d10a-note-and-undo-tests.md](d10a-note-and-undo-tests.md) hold here, and through it those of [d1-dream-state-tests.md](d1-dream-state-tests.md): the tags [U], [P], [S], [I], [R], **heavy**, the rules for all cases, the clock **FC**, the watchdog, the helpers **HG**, **SH**, **DSI**, **Restart**, **SEAM-FS**, **SEAM-GATE**, **SEAM-RNG**, **SNAP**, **TREE**, **SC**, **PROBE**, **START(t)**, **FIND**, **WORDS(x)**, **NIGHT(n)**, **DREAM**, and the memory **BASE**. **[A]** and the fake relay **FR** are those of `m5-memory-view-tests.md`. Only the differences are listed.

- **TR** is `<CARGO_TARGET_TMPDIR>\svapna-lab\d12\<test name>-<n>` on the E: Dev Drive, with D1's guard. The local zone is `Asia/Kolkata`.
- **R(n)** is the run of NIGHT(n). It commits at 17:10 UTC on 22 Dec plus *n* days.
- **MN1** and **MN2** are the spec's "Must nots" in their order.
- `X'` is the new commit that stands for the old commit `X`. **Own line** is svapna's own line of commits: from a commit to its only parent, and at an acknowledge to `Svapna-Outside-From` (D1 MA3).

**Helpers**

- **FORGET(id)** is `memory.forgetPreview`, then `memory.forget` with the preview's commit.
- **FIND** is D10a's search: every file below svapna home, as raw bytes and as decoded JSON and TOML strings, and every git object of `memory.git`, loose or packed, unpacked, whether a ref reaches it or not. Here it also unpacks leftover temporary object files. **Control:** each case that ends with FIND runs it before the deletion too, and it must then find every word in every place the setup put it. So an empty result can't come from a blind search.
- **LINE-OF(tip)** gives the own line as a list: id, tree, time, message, parent.
- **LESS(tree)** is a tree without BYE's files, and without the links to BYE in the other files. It is worked out by the test from the parsed files, not by svapna's code.

**The history LINE.** All in PA. BYE has the id `bye00001`, is a `projectConvention` under IDX, and is written by a dream. Its texts are T1, T2 and T3: each has a title, summary, hint and body. Its evidence snippets are S1 (CH1), S2 (CH2) and S3 (CH1).

| Commit | UTC | By, action | What it does | BYE's file |
|---|---|---|---|---|
| C0 | 21 Dec 04:00 | svapna, `init` | the empty tree | |
| C1 | 21 Dec 04:30 | user, `create` | all of BASE | |
| C2 | 22 Dec 04:30 | user, `edit` | TESTS reworded | |
| C3 | 22 Dec 17:10 | R(0) | benches BYE with T1 | version 1, `bench/` |
| C4 | 25 Dec 17:10 | R(3) | promotes BYE under IDX; adds evidence to TESTS | version 2, `nodes/` |
| C5 | 26 Dec 04:30 | user, `edit` | BYE gets T2 | version 3 |
| C6 | 26 Dec 05:00 | user, `edit` | OWN reworded | |
| C7 | 26 Dec 17:10 | R(4) | adds S3 to BYE, and nothing else | version 4 |
| C8 | 27 Dec 04:30 | user, `delete` | BYE | tombstone with T2's title |
| C9 | 27 Dec 04:40 | user, `restore` | BYE with T3, under IDX | version 5 |
| C10 | 27 Dec 04:50 | user, `relink` | TESTS gets a `conflicts` link to BYE | |
| C11 | 27 Dec 05:00 | user, `delete` | BYE | tombstone with T3's title |

FORGET(BYE) is pressed at 05:10. Before it, ten blobs name BYE: its 5 versions, its 2 tombstones, and 3 neighbours with a link to it (IDX of C4, IDX of C9, TESTS of C10).

**The dream state DS.** R(0), R(3) and R(4) are applied, with their notes and traces. The ledger LEDG has one line of each kind that names a memory for BYE and one for TESTS, and at least one line of every other kind. PA's candidates hold evidence for BYE that waits under its id. BYE came from the waiting item `w0000009`, which left as `promoted`. FIND's control finds T1, S1, S2, S3 and the model's texts about BYE there.

**The set-aside folder OLDD.** The user started dreams fresh on 22 Dec at 05:00 UTC, after an earlier night had read CH1. So `dreams.broken-<time>\` holds S1 in a trace, and its ledger is damaged. The new ledger's first line is `fresh` with `base` C2.

**Shapes used (Q1)**

These are part of the spec (HO9).

- **`memory.forgetPreview { scope, id }`** answers `{ commit, title, refs, chats: [{ chatId, why }], startRecords, taskRecords, box, folders, otherRefs, folds, left }`. `refs` is the number of kept and rejected refs that go. `why` holds the words that apply, in this order: `source`, `opened`, `declared`, `listed`. `startRecords`, `taskRecords` and `box` are true or false. `folders` are full paths. `otherRefs` are names of refs that svapna didn't make. `folds` is true when versions made outside svapna are lost (DG3). At most 200 chats, then `left`. **[P3]** If P3 is (a), it also has `others: [{ scope, id, title }]`, the other memories that rest on the same message. If it is (b), there is no such field.
- **`memory.forget { base, scope, id }`** answers when it has ended: `{ commit, finished: true, leftover: [] }`. `finished: false` comes with `step`, when a step after the switch has to be tried again. `leftover` has the names of refs that still hold a removed blob.
- **Progress:** `memory.status` gains `forgetting: { step, done, of }` while it runs.
- **Giving up at a start:** `memory.status` has `forgetGaveUp: { scope, id, reason }`, with one of the reasons below or `failed`, until the daemon ends or the next `memory.forget`. It holds no text.
- **A refusal** is M4's -32011 with `data.reason`. New reasons: `notDeleted`, `taskOpen`, `dreamOpen`, `purgeWaiting`, `forgetting`. The others are M4's and D10a's: `held`, `unavailable`, `notReady`, `busy`, `staleBase`, `unknownMemory`, `dreamStateBusy`, `dreamStateUnavailable`.
- **`memory.forget.json`:** `{"v":1,"scope":"<PA>","id":"bye00001","step":"build","from":"<old tip>","to":null,"blobs":[],"lines":[]}`. `step` is `build`, `switch`, `refs`, `gc` or `dreams`. `blobs` are the ids to look for after `gc`, and `lines` the keys of its sources' trace lines (Q12).
- **`memory.rewrites.jsonl`:** one line for each rewritten commit, oldest first: `{"v":1,"old":"<hex>","new":"<hex>"}`.
- **`dreamed`** (D8 RE2): a list that loses its last id is left out, and the scope gains `forgotten`, the names of the lists that lost one (Q11).

**Cut points**

| Step | Points |
|---|---|
| build | `Z.j` (journal written), `Z.obj1..n` (after the n-th new commit), `Z.map-half`, `Z.map` (map flushed), `Z.chk` (read back and checked) |
| switch | M1's `W4.11`, `W4.12`, `W4.13`, then `Z.sw` |
| refs | `Z.ref1..n`, `Z.refs` |
| `gc` | `Z.gc-mid` (the process is killed), `Z.gc`, `Z.look` |
| dream state | `Z.tr1..n-t`, `Z.tr1..n`, `Z.note1..n`, `Z.cand`, `Z.pend`, `Z.led-t`, `Z.led`, `Z.snap`, `Z.old-mid` (after the first file of a set-aside folder), `Z.old1..n` (after the n-th folder) |
| end | `Z.end` (journal deleted) |

**Checked at the end of every [U] and [I] case that forgets something**

- **OTHERS**: for each old own-line commit from the first one that holds BYE on, the new commit's tree is LESS(old tree), byte for byte. Earlier commits have their old ids.
- **IDS**: every commit id in a trailer of the own line, and every `new` in the map, is a commit that exists in the repo.
- **SOUND**: HG's `fsck --strict` is clean, and memory is `ok` after a Restart.
- **RECORDS**: SNAP(`H\chats`) is unchanged.
- **NOCALL** and **QUIET** of D10a. The journal and the map count as files with no text.

---

## What goes, and what doesn't (WH)

**T-D12-01 Five versions, benched, deleted, restored, deleted: nothing is left**
- Verifies: WH1, WH2, HO5, HO6, HO8, D12-A1
- Setup: LINE, DS and OLDD. HG packs half of the objects and leaves the rest loose. C5's version is also a loose copy of a packed one.
- Steps: FIND(WORDS(BYE)) as the control; FORGET(BYE); FIND again; Restart; FIND again.
- Expect: the control finds T1 in 2 blobs, T2 in 2, T3 in 1, T2's and T3's titles in the 2 tombstones, S1 and S2 in 5 versions, S3 in 2 (C7 and C9), all of them in dream state, and S1 in OLDD. Afterwards FIND finds nothing in `memory.git`, `memory.state.json`, `memory-tmp\`, `memory.rewrites.jsonl` and `dreams\`, and there is no OLDD. Of the ten blobs, HG's `cat-file -e` finds none. `memory.forget.json` is gone. The answer is `{ commit: "<C11'>", finished: true, leftover: [] }`.
- Runs: [I].

**T-D12-02 The new line, commit by commit**
- Verifies: HO2, D12-A2, D12-G1
- Setup: LINE. LINE-OF(C11) is taken before.
- Expect: the own line still has 12 commits. C0, C1 and C2 keep their ids. The others:

  | New commit | Against its parent |
  |---|---|
  | C3' | nothing changes: its tree is C2's |
  | C4' | IDX with a new `updated` and no link to BYE; TESTS with its evidence |
  | C5', C7' | nothing changes |
  | C6' | OWN, with the same blob as in C6 |
  | C8' | IDX, with the same blob as in C8 |
  | C9' | IDX with its new `updated` and no link |
  | C10' | TESTS with its new `updated` and no link |
  | C11' | IDX and TESTS, with the same blobs as in C11. TREE is C11's less one tombstone |

  Author, committer and both times of each new commit equal the old ones. Each has one parent. The same history forgotten in a second home gives the same nine new ids.
- [S] No `filter-branch`, `filter-repo`, `fast-import`, `rebase` or `replace` is called: svapna's code builds each commit.
- Runs: [U] + [S].

**T-D12-03 Messages keep everything but the memory's own lines**
- Verifies: HO2
- Expect, golden messages. C4' has lost one line, and C3' keeps its run though it names no memory any more:

  ```
  svapna memory: dream

  Svapna-Actor: dream
  Svapna-Action: dream
  Svapna-Dream-Run: <R(3)>
  Svapna-Project: <PA>
  Svapna-Node: cnvx0001
  Svapna-Node: tests001
  ```

  C5' and C7' have no `Svapna-Node` line. C9' has `Svapna-Action: restore`, the node `cnvx0001`, and no `Svapna-Restore` line (Q8). C10' is byte-identical to C10's message. In an undo's commit, `Svapna-Undo-Run` stays.
- Expect also: M1 parses every new message, for `find_run` and M4's history too. A `restore` or a `create` with no node line, written by `write`, is still refused as before.
- Runs: [U].

**T-D12-04 Links in every version and every scope**
- Verifies: WH3
- Setup: a user memory UBYE, `bye00002`, that at different times was linked: by PIDX and the user root with `open`; by IDX of PA and by PB's root with `open`; by OWN with `conflicts`; twice in one version of PIDX with both kinds; by a file in PB's `bench/`; as the only link of an index. It opened two memories of its own. Then it is deleted and forgotten.
- Expect: no version of any file has a link to `bye00002`. The other links of each file keep their order. `updated` stays as it was in each version. The index that led only to UBYE stays in its old versions with `links = []`. The two memories it opened keep all their versions; in the old commits where nothing led to them any more they can still be read. No body, title or snippet of another memory is touched, also when it holds the text `bye00002` (WH4).
- Runs: [U].

**T-D12-05 Where the new line begins**
- Verifies: HO2, WH1
- Rows, how BYE first came into memory, each then deleted and forgotten:

  | Row | The first commit that holds it | Rewritten |
  |---|---|---|
  | a | a dream benched it | from that one |
  | b | the user created it, as the first memory of PB | from that one; `root.md` of PB stays, with no link |
  | c | an outside change, accepted (T-D12-08) | from the acknowledge |
  | d | C1, together with BASE | from C1; only C0 keeps its id |
  | e | it was only ever in `bench/`, then dropped by a dream | from the bench commit |
  | f | it was deleted before the last tidy, 300 commits ago | the same rule |

- Expect: the map has one line for each rewritten commit and none for the others.
- Runs: [U].

**T-D12-06 An accepted outside change with merges, after the memory was written**
- Verifies: HO2, HO3, WH1, DG3, D12-A9
- Setup: LINE with an outside change between C5 and C6. HG makes O1 (rewords TESTS) and O2 (rewords PTR), both on C5, then their merge OM, then O3 (rewords TESTS again). The user accepts it as K1: parent O3, `Svapna-Acknowledged: O3`, `Svapna-Outside-From: C5`. C6 follows K1.
- Expect:
  - The preview has `folds: true`.
  - The own line has 13 commits. K1' has one parent, C5', and its tree is LESS(O3's tree): what the change brought is there.
  - `Svapna-Outside-From` of K1' names C5'. `Svapna-Acknowledged` names C5' too, since O3 is gone (Q4). Both exist.
  - The map has 10 lines: C3 to C11 and K1. O1, O2, OM and O3 aren't in it, and after `gc` they are no objects any more.
  - TESTS's history was C11, C10, O3, O1, C4, C2, C1. It is now C11', C10', K1', C4', C2, C1, and K1' isn't marked `outside` (Q7).
  - `find_run` for R(3) and R(4) goes through K1' and finds them.
- Runs: [U].

**T-D12-07 An accepted outside change with merges, before the memory was written**
- Verifies: HO2, DG3, D12-A9
- Setup: the same four outside commits and an acknowledge K0 between C1 and C2.
- Expect: the preview has `folds: false`. K0 and the four outside commits keep their ids, their two-parent merge included. K0's trailers are byte-identical. The map has 9 lines. PTR's and TESTS's histories still show the outside versions, marked `outside`. With both changes in one history (this one and T-D12-06's), each follows its own rule.
- Runs: [U].

**T-D12-08 A memory that came from outside, and odd acknowledges**
- Verifies: HO2, WH1, DG3, D12-A9
- Rows:

  | Row | History | Afterwards |
  |---|---|---|
  | a | O1 on C2 adds BYE with a text T0, O2 changes it to T1, accepted as K2 | K2' has the parent C2; T0 and T1 are gone |
  | b | O1 adds BYE and O2 removes it, accepted as K3. Later BYE comes back by another accepted change and is deleted | K3 is rewritten too, though its own tree never held BYE (Q6); T0 is gone |
  | c | a force move: `last` is C7, and `live` is O1, made on C2. Accepted as K4, with `kept/1` at C7 | K4' has the parent C7', and `kept/1` is gone |
  | d | the state file was lost, so K5 was accepted with no `Svapna-Outside-From`, after BYE was written | K5' has no parent, and no `Svapna-Acknowledged` line (Q5); its tree holds every other memory |
  | e | as d, but BYE was written after K5 | K5 and all before it keep their ids |

- Expect also: `folds` is true in a to d and false in e. In d, M1 takes K5' as the first commit, memory is `ok`, and new writes work.
- Runs: [U].

**T-D12-09 Kept and rejected refs**
- Verifies: WH1, HO4, D12-A4
- Setup: LINE and these refs, once loose and once in `packed-refs`:

  | Ref | Points at | It |
  |---|---|---|
  | `kept/1` | C7 | goes |
  | `kept/2` | C2 | stays |
  | `rejected/1` | an outside commit on C2 that rewords OWN | stays |
  | `rejected/2` | an outside commit on C8, whose tree holds only the tombstone | goes |
  | `rejected/3` | an outside commit on C2 that adds a file `bench/bye00001.md` | goes |
  | `rejected/4` | a merge of a commit on C2 with a commit on C5 | goes |

- Expect: the preview says `refs: 4`. After it exactly `kept/2` and `rejected/1` are left, under the same names and ids. SEAM-GATE shows that no ref goes before `live` is at the new tip, and each removal names the old id. The next revert gets a number that no ref has. A ref with a damaged commit can't be judged, so it goes and counts (Q15).
- Runs: [U].

**T-D12-10 A set-aside memory is named and left alone**
- Verifies: WH4, D12-A4, D12-R1
- Setup: `memory.broken-20261220T101500Z\` and `memory.broken-20261220T101500Z-2\` with old copies of BYE; `dream-trial\` with its own copy (Q18); OLDD. FIND's control finds BYE's words in all four.
- Expect: `folders` has the full paths of the first three, and not OLDD's. svapna never opens or lists what is in the two memory folders: SEAM-FS shows no such read. SNAP of the three is the same afterwards. FIND finds BYE's words there and nowhere else in memory or dream state. With no such folder, `folders` is empty.
- Runs: [I].

**T-D12-11 Which chats and memories the dialog names**
- Verifies: WH4, HO9, D12-P3, D12-R2
- Setup and expected answer:

  | Chat | Its part | `why` |
  |---|---|---|
  | CH1 | a source of BYE; TK1 opened it | `source`, `opened` |
  | CH2 | a source; TK2 declared it, so `taskFinished.memories` holds T2's title | `source`, `declared` |
  | CH4 | the task is stopped; one stored result of `memory_open` | `opened` |
  | CH5 | the task was discarded after `memory_applied`, so only the stored `memory.applied` has it | `declared` |
  | CH6 | declared 52 memories; BYE is the 51st, so the event has it only in `memoriesMore` | `declared` |
  | CH7 | declared it, and the title couldn't be read at the close | `declared` |
  | CH8 | opened IDX, whose answer lists BYE with title, summary and hint; it never opened BYE | `listed` (Q16) |
  | CH9 | `memory_open` of BYE was refused; `memory_applied` of BYE was refused | not there |
  | CH10 | BYE's id stands in its start record only | not there, but `taskRecords` is true |
  | CH11 | declared it, and was deleted 5 days ago; its task records are left | not there, but `taskRecords` is true |

- Expect also: chats in the order of their ids. With 230 chats: 200 and `left: 30`. A chat that can't be read is named with no `why`. The declared titles come from the time of the task, so the titles of T1, T2 and T3 can each still stand in a chat. The preview changes no byte.
- **[P3]** Expect, if P3 is (a): KID rests on S1's message too, so `others` has KID with its title. TESTS, which rests on another message of CH1, isn't there. With no such memory, `others` is empty.
- Runs: [I].

**T-D12-12 What stays is what the dialog named**
- Verifies: WH4, WH2, HO8, D12-P3, D12-R2
- Setup: LINE, DS, OLDD and T-D12-11's chats. A task of CH12 opened while `w0000009` was on the list. TESTS says T1's rule in its own words. KID and another candidate rest on S1's message too. A copy of svapna home lies outside it.
- Expect: FIND over all of svapna home finds BYE's words afterwards in exactly these places: the messages, tasks and logs of the chats named in the preview; START of CH12's task, with `startRecords: true`; S1 with KID and with the other candidate (Q21). With T-D12-10's folders, those too. TESTS is byte-identical but for the link. The copy outside is unchanged. The test matches each place with a field of the preview, and a place with no field fails it, but for S1. **[P3]** If P3 is (a), KID is matched with `others`. The other candidate has no field in either answer.
- [R] The dialog's words cover each field, what the provider was sent, and backups.
- Runs: [I] + [R].

## Old commit ids (HO3)

**T-D12-13 The map**
- Verifies: HO3, HO8
- Steps: FORGET(BYE) on LINE. Then make, delete and forget a second memory that came with C2.
- Expect:
  - After the first: 9 lines, C3 to C11 in order, byte for byte in the shape above. The file holds no node id, time, title or path.
  - After the second: the first 9 lines are unchanged, and a line for each commit from C2 on follows. An old id is followed through both: C5 leads to C5''. C2 leads to its one new commit. C1 has no line and stands for itself.
  - Rows for a bad map: a torn last line; a line whose `new` leads back to its `old`; `"v":2`; a file that is a junction. No read hangs, no link is followed, and memory stays `ok`. An old id that can't be looked up gives `unknownVersion` on the page and no memory for a task.
- Runs: [U].

**T-D12-14 The Memory pages with ids from before**
- Verifies: HO3, HO8, D12-A2
- Setup: LINE with T-D12-06's change. Window A has TESTS's history and BYE's version of C5 open. FORGET(BYE) comes from B. Then, with the old ids:

  | Call from A | Answer |
  |---|---|
  | `memory.version { tests001, commit: C4 }` | TESTS's text of 25 Dec, with no link to BYE |
  | `memory.version { bye00001, commit: C5 }`, `memory.history { bye00001 }` | `unknownMemory`, also with C5's tree still cached |
  | `memory.version { tests001, commit: O1 }` | `unknownVersion` (Q22) |
  | `memory.deleted { id: bye00001 }` | an empty list |
  | `memory.restorePreview { tests001, commit: C10 }` | the draft without the link; `droppedLinks` is empty |
  | `memory.restore { tests001, from: C4 }` with the new base | works |
  | `memory.edit` or `dream.reject` with `base: C11` | `staleBase` with C11', nothing written |

- Expect also: both windows get `memory.status` with C11' when it has ended. The same answers after a Restart.
- Runs: [I].

**T-D12-15 A task that names an old commit**
- Verifies: HO3, D12-A5, D12-G2
- Setup: a task that was stopped by the user, pinned to C5, with `shown.project` IDX and BYE (BYE stood in PA's root in this variant). Another stopped task is pinned to C2, a third to an outside commit's tip that is now gone with `kept/1`. FORGET(BYE). Then each task goes on.
- Expect:
  - The first task's memory is that of C5': the slot has IDX's line and none for BYE, with no error (Q23). `memory_open` of IDX lists no BYE. `memory_open` of BYE gives `No such memory.`, and `memory_applied` of BYE isn't recorded. TESTS opens with its text of 26 Dec.
  - The second is as before, byte for byte. The third has no memory (M3 UH8), and memory stays `ok` (Q22).
  - `tasks.jsonl` keeps its old lines byte for byte: C5 still stands in it. D8's `dream` for the first task is R(3), worked out from C5 through the map.
- Runs: [I].

**T-D12-16 Every other memory's history, before and after**
- Verifies: HO2, HO3, D12-A2
- Steps: on LINE, `memory.history` and `memory.version` for each memory of BASE before and after.
- Expect: the same number of versions: IDX 5 (C1, C4, C8, C9, C11), TESTS 5 (C1, C2, C4, C10, C11), OWN 2, the other five 1 each. `at`, `actor`, `action`, `own` and `state` are the same in each. So are title, summary, hint, body, kind, evidence, code references and flags. Links are the same less BYE. IDX's version of 27 Dec 04:30 still says `delete`, and nothing says whose.
- Runs: [I].

**T-D12-17 Commit ids in the ledger: a night after it counts nothing twice**
- Verifies: HO3, HO6
- Setup 1: LINE goes on. On 27 Dec the user restores an older version of TESTS (C12), moves KID (C13) and rewords PTR (C14). NIGHT(5) changes no memory, but writes `scoreSet:tests001:restore:<C12>` with 50, `placedByUser:kdgt0001:<C13>`, `cleared:ptrz0001:<C14>`, and `userChanged:` for C8 to C14, 7 lines. On 28 Dec the user contradicts TESTS, so NIGHT(6) takes it to 25 less its decay. On 29 Dec FORGET(BYE). NIGHT(7) changes no memory either, so it reads the user's commits since R(4) again.
- Expect 1: NIGHT(7) knows C12' to C14' as the commits of those keys (Q9). It writes none of the ten lines again. TESTS keeps its score of NIGHT(6) less one day's decay and doesn't jump to 50. The strikes that PTR got since C14 stay. The same after two deletions, when the ids have changed twice.
- Setup 2: dreams were started fresh on 26 Dec at 05:30, so the line `fresh` has `base` C6 (D1 SF3). Before it the user had rejected a memory and restored another. FORGET(BYE), then a Restart and a night.
- Expect 2: the line's `base` is looked up and means C6'. No reject or restore from before it is applied, and D8's windows still begin there. Without the lookup, C6 would be on no line any more, and every old act would count again (Q9).
- Runs: [I].

**T-D12-18 Each dream is still found**
- Verifies: HO2, HO3, D12-A8
- Setup: LINE and DS with FULLNIGHT as one more night on top, and T-D12-06's acknowledge.
- Expect: `find_run` gives `found` for each of the runs, with their old `base` ids looked up, R(0) and R(4) included, whose commits change nothing any more. `dream.runs` lists the same runs with the same `end` and tokens. `dream.run` of each names the new commit id, and gives every learning but BYE's. "Undo last night" of FULLNIGHT works and gives the lists of T-D10a-30. A run cut at `W4.12` in the next night is settled as D1 X2 says.
- Runs: [I].

**T-D12-19 A night that promoted only this memory still counts as a night**
- Verifies: HO6, D12-A8
- Setup: NIGHT(2) promoted NEW, NIGHT(3) promoted BYE and nothing else. 30 tasks before and 20 after NIGHT(3). The user deletes BYE.
- Steps: `dream.undoPreview` and D8's report before and after FORGET(BYE).
- Expect: `dreamed:<R(3)>` has `"scopes":{"<PA>":{"forgotten":["promoted"]}}` (Q11). The preview is about R(3) and gives `nothingToUndo`; `dream.undo` of R(2) gives `notNewest`, so the older night can't be undone by accident. In the report the windows, the rates, the reasons of cut windows and the days without a promotion are the same. Only the line "its memories" no longer counts BYE.
- Runs: [I].

**T-D12-20 Memories that moved up when it was deleted aren't "placed by the user"**
- Verifies: HO3, WH3
- Setup: BYE alone leads to KID. On 27 Dec the user deletes BYE and keeps KID under IDX, moves FADE by hand, and forgets BYE. NIGHT(5) runs only then.
- Expect: the ledger gets `placedByUser` for FADE and none for KID (Q10), as without the forgetting. No event names BYE. KID can still fade later.
- Runs: [I].

## The switch (HO4, HO5, HO7)

**T-D12-21 The order on disk**
- Verifies: HO4, HO5, HO6, HO7
- Steps: FORGET(BYE) on LINE, DS, OLDD and T-D12-09's refs, with SEAM-FS and the log of git calls. At each gate a second thread reads memory with a short deadline.
- Expect, in this order:
  1. the journal, flushed, with step `build`;
  2. the new objects, each commit read back whole; the map, flushed; M2 over the new tip as at a start, with no base;
  3. `pending` with C11' and C11; `update-ref` of `live` with the old value C11; `last`; the journal on `refs`;
  4. the four refs;
  5. the reader stops, then `gc --prune=now` with M1's guards and without a commit graph; each of the ten blob ids is asked for;
  6. traces, notes, candidates, waiting items, the ledger as a whole file and a rename, the snapshot, OLDD; the journal is deleted.

  D1's state lock is held for all of 6, and taken before M1's lock where both are needed (D1 C2). No reader ever gets an answer from C3' to C10' as memory's own commit, nor a mix: it gets C11, C11' or no answer in time.
- Runs: [U].

**T-D12-22 A cut at every point**
- Verifies: HO7, HO4, D12-A3, D12-R3
- Steps: a child process runs FORGET(BYE) on LINE, DS, OLDD and T-D12-09's refs, and ends at the point. A gate holds the next start after M1's K, then lets it go. Nothing else is pressed.

  | Cut at | `live` after M1's K | Then the start |
  |---|---|---|
  | `Z.j`, `Z.obj1`, `Z.obj5`, `Z.obj9`, `Z.map-half`, `Z.map`, `Z.chk` | C11 | builds again and goes on to the end (Q13) |
  | `W4.11` | C11: the commit recorded in `pending` hasn't C11 as its parent, so K7 clears it | the same |
  | `W4.12`, `W4.13`, `Z.sw` | C11' | goes on with the refs |
  | `Z.ref1`, `Z.ref3`, `Z.refs` | C11' | the refs that are left, then `gc` |
  | `Z.gc-mid`, `Z.gc`, `Z.look` | C11' | clears git's lock files, runs `gc` again, looks again for the blobs the journal names (Q12) |
  | `Z.tr1-t`, `Z.tr2`, `Z.note1`, `Z.cand`, `Z.pend`, `Z.led-t`, `Z.led`, `Z.snap`, `Z.old-mid`, `Z.old1` | C11' | cleans dream state from its first file, and removes what is left of the set-aside folders |
  | `Z.end` | C11' | nothing |

- Expect: at the gate memory is whole, either all of C11 or all of C11'. No task, page or dream reads memory before the journal is gone or the wait is over; a task opened meanwhile waits 5 seconds and runs without memory. At the end commits, refs, map and dream files are byte-identical to those of a run without a cut, FIND is empty, and the map has each line once. Rows with two cuts: `Z.obj5` then `Z.map`; `W4.12` then `Z.gc-mid`; `Z.tr2` then `Z.led-t`; `Z.old-mid` twice. Three more starts change no byte.
- Runs: [I], heavy for the full table, ten rows in CI.

**T-D12-23 Giving up before the switch leaves everything as it was**
- Verifies: HO7, HO4, D12-A7
- Rows, the first fault:

  | Row | Fault | Answer |
  |---|---|---|
  | a | the disk is full at: the journal, the first object, the fifth commit, half of the map, `pending` | -32603, one diagnostics line |
  | b | a new object reads back with other bytes | -32603 |
  | c | M2 reports a problem at the new tip | -32603, with no text of the problem in the message |
  | d | HG moves `live` to an outside commit during the build | `held` |
  | e | HG moves it between `pending` and the swap | `held`; the outside commit stays |
  | f | a cut at `Z.obj5`, and at the next start `live` was moved outside | the start gives up; memory is `held`, and `forgetGaveUp` has the reason `held` (Q13) |
  | g | a cut at `Z.obj5`, and at the next start the disk is full | the start gives up with the reason `failed` |

- Expect: refs, TREE, `memory.state.json`, the map, SNAP(`dreams`), SNAP(OLDD) and BYE's entry in "Deleted memories" equal those from before, and no journal is left. BYE can still be restored. New objects that no ref holds may be left; none holds a word of BYE, and a later tidy takes them. After the fault is gone, the same call works.
- Expect also, in f and g: every window that connects gets `forgetGaveUp`, and nothing is tried again until the user presses.
- Runs: [U] for a to c, [I] for d to g.

**T-D12-24 After the switch there is only forward**
- Verifies: HO7, HO6
- Rows, the fault starts right after `W4.12`: the disk is full; `packed-refs` is locked; `gc` ends with an error; `gc` runs into its time limit; a trace file, a candidate file, the ledger or a file in OLDD is locked for longer than the retry time; the journal can't be written.
- Expect: memory is `ok` on C11' at once, and BYE is on no page. The answer has `finished: false` and the step. The journal stays. Tasks and memory writes work. No dream starts, and FORGET of another memory gives `forgetting` (Q14). With the fault gone, the next daemon start finishes it, and so does the next due run, before its first step. Then the end is T-D12-22's. A step that was done already changes no byte when it is repeated. No call goes back to C11, whatever fails.
- Runs: [I].

**T-D12-25 Memory is changed outside, or breaks, in the middle**
- Verifies: HO7, HO4, WH1
- Rows, after a cut at `Z.sw`, before the next start (Q14):

  | Row | What happened | The start | Then |
  |---|---|---|---|
  | a | an outside commit on C11' | `held`; the journal waits, since M1 runs no `gc` while held | the user accepts or undoes it: the rest is done |
  | b | `live` was set back to C11 | `held` | undone: C11 becomes a rejected ref, which holds BYE, so it goes with the refs |
  | c | as b | `held` | accepted: the old line is reachable again, so it starts anew from `build` on that line |
  | d | an object below C11' is damaged | `unavailable`; the journal waits | "Start memory fresh": the old repo is in a named folder, dream state is cleaned, and the journal ends |

- Expect: in no row a crash, an endless loop or a second question to the user. While it waits, memory's page works as M5 says for that state, and no dream starts. FIND at the end is empty in a to c. In d only the set-aside memory has the words, and `memory.status` or the answer names its folder.
- Runs: [I].

**T-D12-26 `gc`, and a check that the text is really gone**
- Verifies: HO5, WH1
- Rows:

  | Row | Setup | Result |
  |---|---|---|
  | a | nothing special; the removed objects are seconds old | all ten blob ids are missing; `leftover: []` |
  | b | the user made a ref `refs/heads/backup` at C7 | the preview has it in `otherRefs`. svapna leaves it. Afterwards `leftover: ["refs/heads/backup"]`, and the page says so (Q15) |
  | c | an old pack with a `.keep` file holds T1 | the blob is still there, and svapna says so without a name |
  | d | a damaged object below a rejected ref that never held BYE | the first `gc` fails; M1 H3 drops that ref, `gc` runs again, and a holds |
  | e | a damaged object below `kept/2` | `gc` can't end: T-D12-24's `finished: false` |

- Expect also: b and c end with `finished: true` and no journal, since trying again can't help. SEAM-FS shows that there was no reflog to remove. The daily tidy still calls `gc` with M1's two weeks.
- Runs: [U].

## Dream state (HO6)

**T-D12-27 Candidates and rejections**
- Verifies: WH2, HO6, D12-P3
- Rows, items of PA's candidate file:

  | Row | Item | Afterwards |
  |---|---|---|
  | a | the record `bye00001`, `benched`, with sources, verdict and text (BYE was deleted from the bench) | gone |
  | b | evidence that waits under the id of the live BYE | gone |
  | c | `c0000021`, marked `rejectedBefore` because it matched the rejected BYE | gone with its claim (Q19) |
  | d | `c0000022`, whose stored decision lists BYE as matched | byte-identical; the next night takes a matched memory that is gone as changed (D3 WR6) |
  | e | `c0000023`, another claim that rests on S1's message | byte-identical in both answers to P3 (Q21) |
  | f | `c0000024`, `rejectedByUser`, about something else | byte-identical |
  | g | a user memory made from BYE and one of PB (D5 US3): its record in `user.json` | byte-identical: it has its own words |

- Expect also: an only item takes its file with it. The rejection of BYE is forgotten: T-D12-37 has what follows. A `.torn` or temporary file with BYE's words is gone.
- Runs: [U].

**T-D12-28 Traces and notes**
- Verifies: WH2, HO6, HO8
- Setup: traces of R(0), R(3), R(4), of a dropped run and of a run 89 days old. One more run is 91 days old, so its traces are trimmed.

  | Trace line | Afterwards |
  |---|---|
  | the reading of CH1's part that gave S1, with an observation for TESTS in it | gone as a whole, as D10a CD3 does |
  | the reading of CH2's part that gave S2 | gone |
  | a grouping line that lists BYE among others | gone |
  | the three debate lines with BYE as the candidate; a bench question about BYE | gone |
  | a debate about WAIT that was shown BYE | gone: it names the id |
  | a reading of CH3; a debate about TESTS alone | byte-identical and in order |
  | `spend:1`, `spend:1:done`, `spend:end:<night>` | byte-identical, so tokens and `spent(night)` stay |

  | Note line | Afterwards |
  |---|---|
  | `checking` with BYE and WAIT | WAIT |
  | `learned`, `gone` and `needsYou` entries for BYE | gone |
  | `needsYou` `conflict` with BYE and OWN; `merge` with three ids | the whole entry is gone (Q20) |
  | a note whose only line was BYE | the file stays with `cost`, and no card is shown for it (Q20) |

- Expect also: `meta.json` and `applied` are untouched. `dream.runs` shows the smaller `counts`. FIND of the model's texts about BYE is empty in `dreams\`.
- Runs: [U].

**T-D12-29 Ledger lines about this memory alone**
- Verifies: WH2, HO6
- Setup: LEDG has one line of each of these for BYE, and the same for TESTS and for `bye00002`: `source`, `scoreSet`, `score`, `bench`, `strike`, `approved`, `accepted`, `cause`, `cleared`, `placedByUser`, `notWorking`, `missed`.
- Expect: BYE's 12 lines are gone. Every other line is byte-identical and in its order: `fresh`, `watermark`, `seen`, `label`, `day`, `partFailed`, `noteSeen`, `undone`, `stopped`, `userChanged`, `pendingAdded`, `pendingLeft`, a `cause` with `node` null, and all of TESTS and `bye00002`. The chats stay read: no watermark moves. The new file is written beside the old one and renamed: at `Z.led-t` the old one is whole.
- Runs: [U].

**T-D12-30 Ledger lines that name several memories**
- Verifies: HO6
- Rows:

  | Kind | Before | After |
  |---|---|---|
  | `decay` | `"amounts":{"125":["rtpf0001"],"500":["bye00001","tests001"]}` | `{"125":["rtpf0001"],"500":["tests001"]}` |
  | `decay` | `"amounts":{"500":["bye00001"]}` | `{}`: the day stays worked through |
  | `look` | `"stale":["bye00001"],"found":["ptrz0001"]` | `"stale":[],"found":["ptrz0001"]` |
  | `taskMemory` | `"shown":["rtpf0001","bye00001"],"opened":["cnvx0001","bye00001"],"declared":["bye00001"]` | `["rtpf0001"]`, `["cnvx0001"]`, `[]`; every other field as it was |
  | `dreamed`, R(0) | PA `"benched":["bye00001","cmmt0001"]` | `"benched":["cmmt0001"]`, then `"forgotten":["benched"]` (Q11) |
  | `dreamed` | PA `"promoted":["bye00001"]`, PB `"moved":["kdgt0001"]` | PA `"forgotten":["promoted"]`, PB unchanged |
  | `dreamed` | BYE once in each of the seven lists, in seven runs | the id gone from each; no line gone |

- Expect also: key, `at`, `by` and the place of each line stay. Nothing is written for a line that doesn't name BYE. The next night charges no day twice.
- Runs: [U].

**T-D12-31 State, snapshot and keys afterwards**
- Verifies: HO6
- Steps: after T-D12-29 and T-D12-30: read the state from the snapshot and from the whole ledger. Then, in the same process and again after a Restart: apply an event with a key that stayed, one with a key that went, and a new one.
- Expect: both states are equal and have no score, bench state, strike or source of BYE. TESTS's score is the same to the thousandth. `len` is the new file's length. The kept key adds nothing, the other two add a line each. A cut at `Z.led`, with the old snapshot still there, gives the same state: the old one doesn't fit and is rebuilt (D1 L6). `ledger.jsonl.torn` with half a line of BYE is gone.
- Runs: [U].

**T-D12-32 The waiting item it came from**
- Verifies: WH2, WH4, HO8
- Rows:

  | Row | Item | Afterwards |
  |---|---|---|
  | a | `w0000009` left as `promoted` | its `pendingAdded` and `pendingLeft` lines stay, since they keep it from coming back (D9 M1) (Q17) |
  | b | BYE was deleted from the bench, and the item is still on the list | the item is gone, with one `pendingLeft` line, reason `dropped` (Q17) |
  | c | b, with a second source in CH2 | the same |
  | d | the item came from the preferences box | the box's file keeps its line, and the preview says `box: true` (Q17) |
  | e | another item with the same words in PB | stays |

- Expect: three restarts, a new task and NIGHT(5) later no item has come back and no START or slot holds it, though CH1 still has its `remembered` record. The same with a cut at `Z.cand`, `Z.pend` and `Z.led`.
- Runs: [I].

**T-D12-33 Set-aside dream folders go whole**
- Verifies: WH2, HO6, HO7, D12-A4
- Setup: OLDD, and a second set-aside folder of 24 Dec whose ledger has a newer format. Between them they hold T1 and S1, a read-only file, a folder three levels deep, a file cut in the middle of a line, and a file svapna doesn't know.
- Rows:

  | Row | Case | Expect |
  |---|---|---|
  | a | nothing in the way | both folders are gone, whatever is in them. No file in them was opened for reading. The preview doesn't name them |
  | b | BYE's words are in neither | they go all the same, since svapna can't search them |
  | c | one holds a junction to a folder outside svapna home, a symbolic link to a file there and a hard link to another | the folder is gone. SNAP of everything outside is the same, and no path outside was opened |
  | d | `dreams.broken-<time>` is itself a junction | the junction goes, and its target is untouched |
  | e | cuts at `Z.old-mid` and `Z.old1` | half a folder may be left at the cut. The next start removes the rest with no press, then deletes the journal |
  | f | a file is locked | `finished: false` with the step `dreams`, and the journal stays (Q14). The other folder is gone. The next start with the file free ends it |
  | g | giving up before the switch (T-D12-23) | both are untouched |
  | h | next to them `dreams.broken-notes\`, `dreams.broken.txt` and `memory.broken-<time>\` | all three are byte-identical (Q24) |

- Expect also: the `fresh` lines stay in the ledger, the state is `ready` at the next start, and `recover()` writes no second `fresh` line. The live `dreams\` loses only BYE's part.
- Runs: [I].

**T-D12-34 A home where nothing was ever dreamed**
- Verifies: HO6, HO1
- Rows: (a) no `dreams\`, and a memory the user wrote, deleted and forgets; (b) dreams were on for one night and are off since, with no open run; (c) dreams were never answered, and one waiting item is there.
- Expect: it works in each. In a no `dreams\` folder is made. In b and c the files are cleaned as above. `dreams.enabled` isn't touched.
- Runs: [I].

## When (HO1)

**T-D12-35 Refusals, one by one**
- Verifies: HO1, HO9, DG1, D12-A4, D12-G3
- Setup: LINE and DS. The dialog was opened while nothing was in the way. Then:

  | Row | At the press | Answer |
  |---|---|---|
  | a | memory is `held`; `unavailable`; still starting | `held`; `unavailable`; `notReady` |
  | b | a task runs; waits at a permission prompt; has a queued message; waits for its resume | `taskOpen` |
  | c | a task is open, but stopped or waiting for the user's next message | it goes ahead (Q2) |
  | d | a dream works; is paused; was interrupted yesterday and is still open | `dreamOpen` |
  | e | a run is open and dreams were switched off since | it goes ahead: the run is dropped first, with the end `cancelled` (Q3) |
  | f | a run is in doubt | `dreamStateBusy` |
  | g | a chat's cleaning waits | `purgeWaiting` |
  | h | a dream file is damaged, or from a newer svapna | `dreamStateUnavailable`. After "Start dreams fresh" it works, and the folder that made goes too (Q3) |
  | i | a memory write is held at M1's lock | `busy` |
  | j | another FORGET runs, or one isn't finished | `forgetting` |
  | k | BYE was restored in B; it is in `bench/` | `notDeleted` |
  | l | OWN was edited in B since the preview | `staleBase` with the new commit |
  | m | an id that isn't there; `root`; BYE's id with the scope PB | `unknownMemory` |
  | n | an id in the wrong form; no `base` | a plain -32602 |

- Expect also, in e: the run's tokens stay counted, its traces are cleaned like any other's, and no later start resumes it. When e holds together with b, g, i, k or l, the refusal comes first and the run stays open.
- Expect: every refused row leaves SNAP(H) unchanged, makes no journal and starts no git process that writes. Nothing is remembered: when the cause is gone, nothing happens until the user presses again, and then it works. When several causes hold, one is named.
- Runs: [I].

**T-D12-36 What else happens while it runs**
- Verifies: HO1, HO7
- Setup: SEAM-GATE holds it, once in `build` and once in `gc`, for 20 seconds. Meanwhile:

  | What | Expect |
  |---|---|
  | a chat gets a first message | the task opens after 5 seconds with `notReady`, no commit, no slot and no memory tools; the message isn't lost. A task that opens after the end has memory |
  | a message that arrives 2 seconds before the end | waits, and has memory of C11' |
  | a read of the Memory page | waits up to 10 seconds, then `notReady` |
  | `memory.edit` from B | waits for the lock, then `staleBase`; nothing lands on the old line |
  | the night's run is due; `/dream now` | no run starts and SC sees no request, until it has ended |
  | a chat is deleted | the chat goes at once, and its cleaning comes after |
  | A closes | it goes on to its end |
  | the app is quit | the exit takes no longer than M4 UP6 allows, and the next start goes on as in T-D12-22 |

- Expect also: `forgetting` shows in every window, `done` never falls, and it is gone from the status at the end.
- Runs: [I].

**T-D12-37 Afterwards**
- Verifies: HO8, WH4, DG1
- Steps: after FORGET(BYE), with BYE last deleted by "This is wrong": open its old links, and run 30 nights. Then the user types T3's rule again in a new chat, as a standing rule.
- Expect: the divider of TK2 still shows T2's title, and its link opens M5's "This memory isn't there any more." with no link to the deleted memories. `memory.counts` and `dream.memory` don't fail over the id: the second gives `unknownMemory`. In the 30 nights nothing is learned from CH1 and CH2, since they stay read. The new words make a new candidate with a new id, without `rejectedBefore`, and it is debated on this one source: svapna knows nothing of the old rejection. That is what the dialog said.
- Runs: [I].

## The dialog (DG)

**T-D12-38 The dialog**
- Verifies: DG1, DG2, DG3, WH4, HO7, D12-P3, D12-G3
- [A] "Delete forever" stands in an entry of the deleted memories, and nowhere on a live memory's page, in the list, or beside a benched one.
- [A] The dialog reads the preview first. While it loads, on a failed read and while disconnected it behaves as M5 DR2, and the button that deletes is off. Then it shows the title, set off and escaped, the number of restore points that go (none is said with 0), the chats by name with what each holds, the folders with their full paths, and each of `startRecords`, `taskRecords`, `box` and `otherRefs` only when it applies. With 230 chats it says that 30 more aren't listed. With `folds` it says that older versions of other memories from outside svapna go too, and with `folds: false` it doesn't.
- [A] **[P3]** If P3 is (a), it names each memory of `others`, escaped, with a link to its page, and nothing when there is none. If it is (b), it says nothing about them.
- [A] Cancel comes first in the page and in Tab order, and has the focus. Escape cancels. Enter right after opening sends nothing. There is no text field and no tick box.
- [A] One press sends one `memory.forget` with the preview's commit. Two quick presses send one. While it runs, the step and `done` of `of` are announced politely, and the dialog can be closed. A refusal shows inside the dialog in words, with its way out for `taskOpen`, `dreamOpen`, `purgeWaiting` and `dreamStateUnavailable`. `staleBase` reads the preview again and asks for a new press.
- [A] At the end the page goes back to the list with the focus on its heading, and says that it is done. With `finished: false` or a `leftover` it says so instead. With `forgetGaveUp` the page says that the memory wasn't deleted for good, and why; its entry is still in the list with "Delete forever". A hostile title, path, chat name and ref name are shown escaped, in the announcement too.
- Runs: [A], and [R] by screenshot at 720x480 in light, dark and high contrast.

**T-D12-39 The words [P1] [P3]**
- Verifies: DG1, DG3, HO8, D12-P1, D12-P3
- [R] Paril approves the words. Against the spec they must say: the text and every older version go; it can't be undone; the chat it came from isn't deleted; svapna could learn it again; a password or key must be changed too. The words claim nothing that T-D12-12 shows to be wrong, and say plainly what stays when chats, folders or a box are listed, and, if P3 is (a), other memories. They say what goes when `folds` is true. M5's DL-4 and DR-2, which say that a deleted text stays in the history, are still true for a plain delete.
- Runs: [R].

## Doors, logs, size

**T-D12-40 The agent can't use it**
- Verifies: MN1, HO1
- [I] PROBE, inside the agent's job, tries `memory.forgetPreview` and `memory.forget`: -32004 with a null id each time, and it is closed before its hello. SNAP(H) is unchanged. The same client outside the job is served.
- [U] In `crates/policy`: `read_file` of `memory.forget.json` and `memory.rewrites.jsonl` is denied. `write_file`, `edit_file` and a shell command on them ask with no Always allow, and are hard stops in Auto.
- [U] A `memory.forget.json` that is a junction or a hard link, is damaged, or has `"v":2`: the start follows nothing, forgets nothing and leaves the file. Memory starts, one diagnostics line says why, and FORGET gives `forgetting` until it is dealt with (Q12).
- Runs: [I] + [U].

**T-D12-41 It never runs by itself**
- Verifies: MN1
- [I] 60 days with a night each. In them: memories fade and are deleted by a dream, stale ones go after 30 days, the user deletes, rejects and undoes, chats are deleted with ticks and by retention, traces are trimmed, memory is tidied daily, `/dream now`, restarts.
- [S] `memory.forget` has one caller, the daemon's method. `svapna-dream` can't reach it, and no scheduler or retention code names it.
- Expect: no journal and no map is ever made, no own-line commit changes its id, and each deleted memory's versions can still be opened and restored. FIND finds a deleted memory's text in the history on day 60. **Control:** one FORGET on day 61 takes it.
- Runs: [I], heavy, + [S].

**T-D12-42 No text in the journal, the map and the logs**
- Verifies: MN2, HO3, HO7, HO8, HO9
- Steps: T-D12-01, the cuts of T-D12-22, every fault of T-D12-23, T-D12-24 and T-D12-33, and every refusal of T-D12-35, with a marker in each text, title, path and chat name. The journal is copied at every gate.
- Expect: no copy of the journal, no line of the map, no diagnostics line and no error message holds a marker. The journal has the fields of "Shapes used" and no more. Diagnostics give the step, counts, reasons and commit ids, one line for the start, each step and the end. After the end no file but the ledger's `forgotten` words and the map tells that something was forgotten.
- [S] `PROTOCOL_VERSION` is one higher, and the generated types hold the two methods, `forgetting`, `forgetGaveUp` and the new reasons. The PR lists: the two files, the readers that look up old ids (M3's pin, M4's `version`, `restorePreview` and `restore`, D1's `find_run` base and `fresh`, D7's and D8's keys, D8's `dream`), the change to M1 N7, and `gc` with `--prune=now`.
- Runs: [I] + [S].

**T-D12-43 Five thousand commits**
- Verifies: D12-A6, HO2
- Setup: built by HG and taken over with the state file: 5,000 own-line commits on 500 memories in 5 projects. BYE comes with commit 2, changes in 10 others and is deleted in the last. A ledger of 100,000 lines, 2,000 of which name BYE in a list. 30 runs with traces.
- Expect: from the press to the answer under 60 seconds, best of three, each on a fresh copy. `gc` and dream state count. The times are printed, and no ratio is asserted. 4,999 commits are rewritten, and the map has as many lines. At least ten different values of `done` come before the end, the last equal to `of`. A task opened meanwhile starts after 5 seconds, not after the end. OTHERS holds for 50 commits picked by a fixed seed.
- Runs: [I], heavy.

**T-D12-44 Random histories**
- Verifies: HO2, HO3, HO6, HO7, WH1, WH3, D12-A2, D12-A3
- [P] 60 cases in CI, 1,000 on demand (**heavy**). Each has 40 random acts on 8 memories in two projects and the user scope: create, edit, relink across scopes, pin, delete with children kept or deleted, restore, nights with random decisions, an outside change with or without merges that is accepted or undone, a force move, a tidy, damaged dream files with a fresh start, a forget of a random deleted memory with a cut at a random point and a restart. A model in the test holds each file's versions by commit.
- Expect, after the last start:
  - each own-line commit's tree is the model's, less every forgotten memory; the count of commits is the model's;
  - each id the model ever saw either leads to its commit or is one that Q5, Q6 or Q22 name;
  - ledger, candidates, waiting items and notes equal the model's, less the forgotten ones;
  - no `dreams.broken-<time>\` is older than the last forget;
  - FIND finds a forgotten memory's words only where T-D12-12 allows, and every other memory's words where they were;
  - no journal is left.
- Runs: [P] + [I].

---

## Coverage map (spec rule to cases)

| Rule | Cases |
| --- | --- |
| WH1 | 01, 05, 06, 08, 09, 25, 26, 44 |
| WH2 | 01, 12, 27, 28, 29, 32, 33 |
| WH3 | 04, 20, 44 |
| WH4 | 10, 11, 12, 32, 37, 38 |
| HO1 | 34, 35, 36, 40 |
| HO2 | 02, 03, 05, 06, 07, 08, 16, 18, 43, 44 |
| HO3 | 06, 13, 14, 15, 16, 17, 18, 20, 42, 44 |
| HO4 | 09, 21, 22, 23, 25 |
| HO5 | 01, 21, 26 |
| HO6 | 01, 17, 19, 21, 24, 27, 28, 29, 30, 31, 33, 34, 44 |
| HO7 | 21, 22, 23, 24, 25, 33, 36, 38, 42, 44 |
| HO8 | 01, 12, 13, 14, 28, 32, 37, 39, 42 |
| HO9 | 11, 35, 42 |
| DG1 | 35, 37, 38, 39 |
| DG2 | 38 |
| DG3 | 06, 07, 08, 38, 39 |
| MN1 | 40, 41 |
| MN2 | 42 |
| D12-A1 | 01 |
| D12-A2 | 02, 14, 16, 44 |
| D12-A3 | 22, 44 |
| D12-A4 | 09, 10, 33, 35 |
| D12-A5 | 15 |
| D12-A6 | 43 |
| D12-A7 | 23 |
| D12-A8 | 18, 19 |
| D12-A9 | 06, 07, 08 |
| D12-P1 | 39 |
| D12-P2 (b) | 06, 07, 08, 09 |
| D12-P3 | 11, 12, 27, 38, 39 |
| D12-G1 | 02 |
| D12-G2 | 15 |
| D12-G3 | 35, 38 |
| D12-R1 | 10 |
| D12-R2 | 11, 12 |
| D12-R3 | 22 |

## Answered

Settled by the planner, 23 Dec 2026, open to Paril's veto. All but Q21 are rules in the spec now.

- **Q1** The names and forms under "Shapes used" are part of the spec, and the preview's commit is sent back as `base` (HO9): all.
- **Q2** Only a task that runs, waits at a prompt or is queued refuses it. A stopped one doesn't (HO1): 35.
- **Q3** With dreams off, an open run is dropped first. Damaged dream files refuse it, and the refusal points to "Start dreams fresh" (HO1): 35.
- **Q4** `Svapna-Acknowledged` names the same commit as the rewritten `Svapna-Outside-From` (HO2): 06.
- **Q5** An acknowledge without `Svapna-Outside-From` becomes the first commit of the new line (HO2): 08, 44.
- **Q6** An acknowledge whose outside commits held the memory counts as holding it (HO2): 08, 44.
- **Q7** Versions made outside svapna can be lost, and the dialog says so (A2, DG3): 06.
- **Q8** `Svapna-Restore` lines of the id are left out too (HO2): 03.
- **Q9** A ledger key is made with the id its commit had first, and the `base` of a fresh start is looked up (HO3): 17.
- **Q10** A new parent in a commit with the action `delete` never counts as placed by the user (D7 US1): 20.
- **Q11** `forgotten` keeps the names of the lists that lost an id, and D8 WO2 and D10a UD1 read it (HO6): 19, 30.
- **Q12** The journal has all that each step needs, and no text. One that can't be read blocks only the next deletion (HO7): 22, 40.
- **Q13** After a cut before the switch, the start goes on. It gives up only when HO1 no longer holds or a step fails, and the user is told (HO7): 22, 23.
- **Q14** After the switch, a step that can't be done waits in the journal and is tried again. No dream starts before it is done (HO7): 24, 25, 33.
- **Q15** A ref that svapna didn't make is named and never deleted, and the deletion counts as finished. A kept or rejected ref that can't be read goes (WH1, HO5): 09, 26.
- **Q16** Chats that opened a memory which links to this one are named too (WH4): 11.
- **Q17** `pendingLeft` stays, an item that is taken off the list gets `dropped`, and the preferences box is named (WH2, WH4): 32.
- **Q18** A trial's copy is named with its path (WH4): 10.
- **Q19** A candidate that was `rejectedBefore` against this memory goes with it, by the stored id (WH2, D5 CA1): 27.
- **Q20** A trace line or a note line with several memories goes whole. The cost stays (WH2): 28.
- **Q21** The snippet stays under the other memory (HO8). Whether the dialog names that memory is open as D12-P3: 12, 27.
- **Q22** An id that leads nowhere gives `unknownVersion` on the page and no memory for a task (HO3): 14, 15, 44.
- **Q23** A stopped task's slot loses only the memory's line (HO3): 15.
- **Q24** Only folders with a name in D1 SF2's form go, last of all (HO6): 33.
