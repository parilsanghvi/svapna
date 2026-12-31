# D7 scores, fading and stale memories: test cases (written from the spec, before any code)

Test agent, 23 Dec 2026. Source: `docs/specs/d7-scores.md` at 9397f7b, as updated with the answers to this document's 28 questions, with [dreams.md](../deep-dives/dreams.md) sections 7 and 8, [d1-dream-state.md](d1-dream-state.md) (L, C), [d2-task-labels.md](d2-task-labels.md) (W, LA, E), [d3-memory-changes.md](d3-memory-changes.md) (OPS, WR), [d4-reading-chats.md](d4-reading-chats.md) (R), [d5-debate.md](d5-debate.md) (GR8, GR9, BE, CF), [d10a-note-and-undo.md](d10a-note-and-undo.md) (UD), M2 (ST), M3 (PN6, RC) and M4 (OP, WR7). No Rust or TypeScript code was read, and nothing was built or run. Every number here was worked out with a small model of the rules.

**What must hold for the user.** Every case serves one of these:

1. Nothing the user relies on is deleted in silence: a memory is deleted only after 30 active days on a bench, and never one the user pinned, wrote, edited or placed.
2. What does harm goes down, by the user's own words at once and by blame from the second task on.
3. A night that runs twice or is cut changes nothing. Missed nights change nothing but what OD4 names.

A mark (Q*n*) points to [Answered](#answered), as does (O*n*). Paril chose (a) for D7-P1 and for D7-P2 on 23 Dec 2026, and the cases test these answers. T-D7-58 came the same day, with US1's rule for a fresh start. T-D7-59 to T-D7-63 came on 26 Dec 2026, after the plan's reviews.

## Conventions used by every case

Tags ([U], [P], [S], [I], [R], **heavy**), the rules for all cases ($0, the watchdog, "names of calls are placeholders"), the clock **FC** and the helpers **HG**, **DSI**, **Restart**, **SEAM-FS**, **SEAM-GATE**, **SNAP**, **QUIET**, **WHOLE** and the cut points are those of [d1-dream-state-tests.md](d1-dream-state-tests.md). **USR**, the user who writes through M1 as M4's actions do, and **MC**, the real checker, come from [d3-memory-changes-tests.md](d3-memory-changes-tests.md). **REC**, which writes chats and task records, comes from [d2-task-labels-tests.md](d2-task-labels-tests.md). **SC**, the scripted caller, comes from [d4-reading-chats-tests.md](d4-reading-chats-tests.md).

- **TR** is `<CARGO_TARGET_TMPDIR>\svapna-lab\d7\<test name>-<n>` on the E: Dev Drive, with D1's guard.
- [U] cases call the pure functions, or run a night on a D1 home. Only cases that say "git" need git.
- **MN1** to **MN3** are the spec's "Must nots" in their order.

**Days.** Local zone `Asia/Kolkata`. **DAY(n)** is 22 Dec 2026 plus *n* days, so DAY(10) is 1 Jan 2027 and DAY(61) is 21 Feb 2027. In a key, `<DAY(10)>` stands for `2027-01-01`. **NIGHT(n)** runs at 22:40 on DAY(n). So the last day that has ended is DAY(n-1), and this is the "last ended day" of OD2 and the `from` of a bench written that night. Every day is an active day of PA unless a case says otherwise. A filler task that declares nothing makes it one.

**Tasks.** A task that ended on DAY(e) has a window that closes at the end of DAY(e+3), so its label is final in NIGHT(e+4) and counts on DAY(e+3). `TK1 d1 passedFirst, declares CONV` is a task that ended on DAY(1). It started the same day and is not `weakened`, unless said. A user action is a commit at 12:00. Words are typed at 10:00 and read in that day's night, so the night of DAY(n) takes both of DAY(n), dated DAY(n) (OD1). "After the run" means 23:00: the next night takes them, with the same date.

**Scores** are written in points with three decimals where that matters. In the ledger and in every comparison they are whole thousandths: 19.5 is `19500`.

**Helpers**

- **NIGHT(n)** in a [U] case: labels, causes, contradictions, sources and looks are scripted, D1 and D7 are real, and D3 gets the operations. In an [I] case D2, D3 and git are real too. SC has no answers, so any model call fails the test.
- **FLAT**: only `points` is called, on a state given by the case. So no decay mixes with the numbers.
- **REF**: the test's own model of the rules, a day by day loop that shares no code with svapna.
- **GEN7**: random histories with a fixed and printed seed: 4 memories, 140 days, 80% of them active, 1 or 2 tasks a day with any label, declared and root sets, causes, user commits (new memory, pin, unpin, reword, restore, place), and, where the case names them, contradictions, typed sources, commits and words after the run, late labels, words found late, and looks. A second list says which nights are missed.

**Fixtures.** All in PA and written by the dream unless said. IDX is in the root, CONV and PREF are under it, all with a score set long ago.

| Name | Id | What |
|---|---|---|
| IDX | `dxn00001` | `index` with `holds = projectConvention`, by a dream |
| CONV | `cnv00001` | `projectConvention`, under IDX |
| PREF | `prf00001` | `userPreference`, under IDX |
| RCONV, RPREF | `rcn00001`, `rpf00001` | the same two kinds, in the root and in the root slot of every task |
| UPREF | `vpf00001` | `userPreference` of the user scope, not in the root |
| PTR | `ptr00001` | `projectPointer`, under IDX, one code reference `src/seeds.ts` on `main` |
| PTR2 | `ptr00002` | `projectPointer` with two code references |
| PIN | `pnn00001` | `projectConvention` in the root, pinned |
| OWN | `wnn00001` | `projectConvention` in the root, `author = "user"` |
| EDIT | `edt00001` | as RCONV, but `protected` by the user's edit |
| PLACED | `pcd00001` | as RCONV, `protected` false, with a `placedByUser` event |

**Checked at the end of every case that runs a night**

- **ONCE**: each key is on one ledger line.
- **RANGE**: every score is between 0 and 100,000 after each event.
- **SCORED**: when a `score`, `strike` or `decay` event names an id, that id has a score by then. None names an index.
- **KEPT**: no `demote`, `benchStale` or `delete` names a memory that is pinned, by the user, `protected` or placed in tonight's tree. `unbench` and D5's `addEvidence` may name one: they take nothing away.
- **WARNED**: each `delete` of a memory comes when at least 30 active days have ended since the `from` of its bench.
- **NOCALL**: SC saw no request.
- **QUIET** of D1: no text in the ledger or in diagnostics.

---

## Shapes used

These are the exact fields of the ledger events of section E. D1 L1's envelope is around each. Fields stand in this order. A day is `YYYY-MM-DD`, local.

| `kind` | Key | `event` |
|---|---|---|
| `scoreSet` | `scoreSet:<node>:first`, `scoreSet:<node>:restore:<commit>`, `scoreSet:<node>:rescue:<task>`, `scoreSet:<node>:rescue:<chat>:<message>` | `{"kind":"scoreSet","node":"cnv00001","value":50000,"day":"2026-12-22"}` |
| `score` | `score:<node>:reward:<task>`, `score:<node>:blame:<task>`, `score:<node>:contradicted:<who>` | `{"kind":"score","node":"cnv00001","delta":-10000,"day":"2026-12-31"}` |
| `decay` | `decay:<scope>:<day>` | `{"kind":"decay","scope":"<PA>","day":"2026-12-31","amounts":{"125":["rpf00001"],"250":["prf00001","rcn00001"],"500":["cnv00001"]}}` |
| `cause` | `cause:<task>` | `{"kind":"cause","task":"<TK1>","cause":"memory","node":"cnv00001"}` |
| `strike` | `strike:<node>:<task>` | `{"kind":"strike","node":"cnv00001","task":"<TK1>","day":"2026-12-31"}` |
| `cleared` | `cleared:<node>:<commit>` | `{"kind":"cleared","node":"cnv00001","day":"2026-12-27","at":"2026-12-27T06:30:00Z"}` |
| `bench` | `bench:<node>:<state>:<day>` | `{"kind":"bench","node":"cnv00001","state":"deletion","since":"2027-01-01","from":"2027-01-01","until":null}` |
| `placedByUser` | `placedByUser:<node>:<commit>` | `{"kind":"placedByUser","node":"cnv00001","day":"2026-12-27"}` |
| `codeChanged` | `codeChanged:<node>:<commit>` | `{"kind":"codeChanged","node":"cnv00001","day":"2026-12-27"}` |
| `look` | `look:<project>:<day>` | `{"kind":"look","project":"<PA>","day":"2026-12-24","stale":["ptr00001"],"found":["ptr00002"]}` |
| `notWorking` | `notWorking:<node>:<task>` | `{"kind":"notWorking","node":"cnv00001","task":"<TK1>"}` |
| `missed` | `missed:<node>:<task>` | `{"kind":"missed","node":"cnv00001","task":"<TK1>"}` |

- `<scope>` is a project id or `user`. `<commit>` is the full hex id of the user's commit. `<who>` is a task id, or a waiting item's id.
- `amounts` has the thousandths as strings, smallest first, and ids in byte order. An amount with no id is left out. The event is written for each scope with a live memory on each of its active days, also as `"amounts":{}` (Q16).
- `cause` is one of D4's words: `model`, `harness`, `memory`, `human`, `unclear`. `node` is null unless it is `memory`.
- `state` is `deletion`, `stale` or `none` here. With `none`, `since` and `from` are both the day the bench ended. The day in a `bench` key is `since`, but for a `stale` bench that starts again (ST6) it is `from` (E1).
- `day` of a `scoreSet`: `first` has the day of the run, but for a memory the user made since the last dream it is the day of that commit (Q3). `restore` has the day of the commit, `rescue` the day it counts on. A `contradicted` has the day the words were typed, or the last ended day when a dream had already worked through that day (OD2). `at` of a `cleared` is the commit's time in UTC.
- `day` of a `look` is the newest active day of the project that has ended (Q15). Ids that got no answer are in neither list. A look with no answer at all writes nothing.
- Words in the note are D10a's: `needsYou` with `notWorking`, `missed`, `belowLine` or `codeGone`; `gone` with `faded`, `hidden` or `stale`.

---

## The numbers and first sight (NU)

**T-D7-01 The numbers stand in one place**
- Verifies: NU1, MN1, I.
- [S] Each value of NU1's table is defined once, in one file, as whole thousandths or whole days: 50000, 5000, 2000, 1000, 250, 500, 125, -10000, -25000, 20000, 35000, 30. No key of `config.toml` and no method changes one. No floating point type is in the module.
- [S] `points`, `decay`, `days`, `stale`, `confidence` and `user_changes` take no clock, no path, no runner and no caller. No schema of a model answer (D4 OUT1, D5 ANS) has a field for a score, a delta or a day, and the module doesn't depend on a provider.
- Runs: [S].

**T-D7-02 First sight**
- Verifies: NU4, DY2, D7-A4.
- Each row is one home. "Set" is the `scoreSet:<node>:first` event.

  | Row | Before the night | Nights | Set | Score after the last night |
  |---|---|---|---|---|
  | a | V2.4 memory with OWN and 90 old active days in `tasks.jsonl`, dreams just switched on | 0 | OWN 50, DAY(0) | 50.0: none of the 90 days is charged |
  | b | row a goes on, no use of OWN, not in the root | 0, 1, 2 | the same | 49.5: only DAY(1) has ended since |
  | c | the ledger, its snapshot and `.torn` are deleted, five live memories, last scores 12 to 80 | 7 | all five 50, DAY(7) | 50.0 each |
  | d | the user makes a memory on DAY(2) | 1, 2, 3 | 50, DAY(2) | 50.0 |
  | e | the user makes a convention on DAY(2), and nights 2 to 5 are missed | 1, 6 | 50, DAY(2) (Q3) | 48.5, as with every night on time |
  | f | IDX, a memory on probation in `bench/`, a tombstone | 0 | none | no score |

- Expect: the `scoreSet` lines come before every other line of the run. A second night writes no `first` again.
- Runs: [U], git.

**T-D7-03 An id without a score, and an index, get no event**
- Verifies: NU3, NU4, PT2, PT3, D7-A1, D7-A10.
- Setup: labels final tonight for tasks that did these things.

  | Row | The task | Expected |
  |---|---|---|
  | a | `passedFirst`, declares IDX and CONV | one reward, for CONV |
  | b | `failed`, cause `memory` = IDX | `cause` with `node` null, no strike |
  | c | `passedFirst`, declares a memory that the user deleted since | nothing for it |
  | d | `passedFirst`, declares a memory that is hidden as stale | +5: it has a score (Q13) |
  | e | the user's words contradict a memory still on probation | nothing here: that is D5 BE4's |
  | g | the user moves IDX | `placedByUser:dxn00001:<commit>`, the only event that may name it |
  | f | IDX is in the root slot on ten active days | in no `amounts` |

- Expect: the night commits. With SEAM-GATE the test shows why this matters: one `score` line for an id without a score, put into the list by hand, makes D1 refuse the whole night with `invalidChange`.
- Runs: [U].

**T-D7-04 An empty index goes**
- Verifies: NU3, D7-G4.

  | Row | The index | Tonight |
  |---|---|---|
  | a | IDX made by a dream, its last entry was deleted last night | `delete(dxn00001, faded)` |
  | b | the same, pinned | nothing |
  | c | the same, title changed by the user (`protected`) | nothing |
  | d | the same, moved by the user (`placedByUser` names it) | nothing |
  | e | an index the user made, empty | nothing |
  | f | still opens one entry; or only its "More" index | nothing |
  | g | its last entry is deleted tonight | nothing tonight; the next night as a |
  | h | empty, and a promotion of tonight goes under it | it stays, with the new entry (Q28) |

- Expect: the index has no score, no bench and no 30 days. The tombstone's reason is `faded`. The note doesn't name it.
- Runs: [U], git.

## Points (PT)

**T-D7-05 Rewards**
- Verifies: NU1, PT2, PT5, DY3, D7-A1.
- FLAT, score 50.0. The task declares the memory.

  | Label | not in the root slot | in the root slot at its start | `weakened`, either place |
  |---|---|---|---|
  | `passedFirst` | 55.0 | 51.0 | 50.0 |
  | `reviewedClean` | 52.0 | 51.0 | 50.0 |
  | `passedAfterRetry`, `corrected`, `failed`, `noSignal`, `discarded`, `abandoned` | 50.0 | 50.0 | 50.0 |

- More rows, `passedFirst`:
  - shown or opened, not declared: no event;
  - in the root tonight, but not in the task's `shown`: +5. In the task's `shown.user`, out of the root tonight: +1;
  - declared twice in one task: one event. Declared in three tasks: three events, 65.0;
  - at 97.0: 100.0, and the event still says `5000`. At 100.0: 100.0;
  - the user answered "yes, right" to a memory's rule: a reply, no event. A reply that says "no" to it: no event either.
- Expect: the event is `score:<node>:reward:<task>` with the day the window closed. A row without points has no `score` event at all.
- Runs: [U], no git.

**T-D7-06 Points come with the label, and only then**
- Verifies: PT1, E2, I.
- Setup: TK1 d1 `passedFirst`, declares CONV. A gate stands at each step of the commit.
- Rows: (a) NIGHT(5): the window has closed and the chats are read. (b) NIGHT(5), another chat of PA isn't read (D2 W4). (c) NIGHT(5), D2's `build` leaves the `label` out, because a correction came in during the pause. (d) The night is cut at `C.note`, then runs again.
- Expect: (a) `label:<TK1>` and `score:cnv00001:reward:<TK1>` are in the same `result.json`, and in one append. (b), (c) neither is written, and no provisional label ever gives points. (d) one of each.
- Runs: [I].

**T-D7-07 One, two and three strikes**
- Verifies: PT3, NU1, MN3, D7-A2, D7-G3.
- FLAT, score 60.0. TK1, TK2 and TK3 are `failed`, opened CONV, and their cause is CONV. Labels are final in this order.

  | After | Events | Score |
  |---|---|---|
  | TK1 | `strike:cnv00001:<TK1>` | 60.0 |
  | TK2 | `strike:cnv00001:<TK2>`; `score:cnv00001:blame:<TK1>` -10; `score:cnv00001:blame:<TK2>` -10 (Q10) | 40.0 |
  | TK3 | `strike:cnv00001:<TK3>`; `score:cnv00001:blame:<TK3>` -10 | 30.0 |

- More rows: TK1 and TK2 final in the same night: 40.0. 200 active days between TK1 and TK2: the same -20, since strikes don't lapse. TK2 blames PREF instead: each has one strike and no points. At 15.0 the second strike ends at 0.0.
- Runs: [U], no git.

**T-D7-08 Whom a cause can blame**
- Verifies: PT3, MN3, D7-A2.
- FLAT. CONV has one strike already, score 60.0. TK2's cause is `memory` = CONV unless the row says otherwise.

  | Row | TK2 | Strike | Score |
  |---|---|---|---|
  | a | `passedAfterRetry`, CONV in the root slot | yes | 40.0 |
  | b | `corrected`, CONV opened | yes | 40.0 |
  | c | `failed`, CONV declared, not opened | yes | 40.0 |
  | d | `failed`, CONV only listed by another memory, never opened | no | 60.0 |
  | e | `failed`, CONV in tonight's root, but not shown to TK2 | no | 60.0 |
  | f | `passedFirst`, `reviewedClean`, `noSignal`, `discarded`, `abandoned` | no | 60.0 |
  | g | `failed`, cause `model`, `harness`, `human` or `unclear` | no | 60.0 |
  | h | `corrected` and `weakened` | yes | 40.0 |
  | i | `passedAfterRetry` turned into `noSignal` by D2 W5 | no | 60.0 |

- Runs: [U], no git.

**T-D7-09 A cause waits for its label**
- Verifies: PT3, E, D7-A2, D7-R1.
- Setup: CONV has one strike, score 60.0. TK2 d1 `corrected`, opened CONV.

  | Row | The cause | The label | Expected |
  |---|---|---|---|
  | a | read in NIGHT(1) | final in NIGHT(6), since another chat was open | `cause:<TK2>` in NIGHT(1) and nothing else; strike and points in NIGHT(6), day DAY(5) |
  | b | as a, with a restart and D1's snapshot deleted in between | the same | the same |
  | c | read in NIGHT(5) | final in NIGHT(5) | all in NIGHT(5) |
  | d | read by the blame call in NIGHT(7), after a night with 10 other calls (D4 R5) | final in NIGHT(5) | strike and points in NIGHT(7), day DAY(6) (O5) |
  | e | `unclear` in NIGHT(1); the label becomes `corrected` later | final in NIGHT(5) | no blame call, since a cause is stored (D4 R5); no strike |
  | f | read in NIGHT(1), then the chat is deleted | final in NIGHT(5) | strike and points: the ledger kept the cause |

- Runs: [U].

**T-D7-10 A contradiction and strikes, in any order**
- Verifies: PT4, PT3, D7-A2, D7-R7.
- FLAT, score 60.0, the three tasks of T-D7-07. The user's typed words in one of them contradict CONV. The contradiction is found at the point named.

  | Row | Found | `contradicted` | `blame` of TK1, TK2, TK3 | End |
  |---|---|---|---|---|
  | a | in TK1, before any label | -25 | none, -10, -10 | 15.0 |
  | b | in TK1, between the first and the second strike | -25 | none, -10, -10 | 15.0 |
  | c | in TK2, between the first and the second strike | -25 | -10, none, -10 | 15.0 |
  | d | in TK2, after all three | -15 | -10, -10, -10 | 15.0 |
  | e | in TK9, which has no strike | -25 | -10, -10, -10 | 5.0 |

- Expect: all three `strike` events are there in every row, so a contradicted task still counts as one of the two. In a to d the end is the same: one task costs 25, the two others 10 each.
- Runs: [U], no git.

**T-D7-11 A contradiction takes back what the task gave**
- Verifies: PT4, D7-A2, D7-R7, D7-A1.
- FLAT. TK1 is `passedFirst` and declares CONV; its words contradict CONV.

  | Row | Before | Order | Events | End |
  |---|---|---|---|---|
  | a | 60.0 | reward, then contradiction | +5, -30 | 35.0 |
  | b | 60.0 | contradiction, then the label | -25, and no reward | 35.0 |
  | c | 60.0 | both tonight | -25, and no reward | 35.0 |
  | d | 10.0 | contradiction | -25 | 0.0 |
  | e | 98.0 | reward, then contradiction | +5, -30 | 70.0 (Q11) |
  | f | 40.0 | reward, the user's restore, then contradiction | +5, 50.0 set, -25 | 25.0 (Q11) |
  | g | 60.0, in the root slot | reward, then contradiction | +1, -26 | 35.0 |

- Runs: [U], no git.

**T-D7-12 When a contradiction counts, and how often**
- Verifies: PT4, PT5, MN3, E, D7-A11.
- CONV has 50.0.

  | Row | The words | Expected |
  |---|---|---|
  | a | typed in TK1 on DAY(10), confirmed in NIGHT(10), TK1's label is days away | -25 in NIGHT(10), dated DAY(10) |
  | b | the same task contradicts it again in a later part of the chat | nothing more |
  | c | typed in TK1 and in TK2 | -25 and -25: 0.0 |
  | d | typed in a task whose label is `noSignal`, `discarded` or `abandoned` | -25 |
  | e | `/remember` in a new chat, waiting item `w0000009` | key `score:cnv00001:contradicted:w0000009` |
  | f | a reply, a bare "no", pasted words, or D4's `contradicts` that the validator didn't confirm | nothing |
  | g | the same words, no budget for the validator before NIGHT(12) | -25 in NIGHT(12), dated DAY(11), the last ended day (OD2) |
  | h | CONV pinned, or OWN | -25: points move, nothing else does |
  | i | one message contradicts CONV and PREF | one event for each |
  | j | typed on DAY(10) after the run | -25 in NIGHT(11), dated DAY(10) |
  | k | typed on DAY(3), read in NIGHT(6); the user made CONV on DAY(5) | nothing: the words are older than the memory (O2) |

- Runs: [U], no git.

**T-D7-13 Old tasks give nothing**
- Verifies: NU4, PT1, PT2, PT3, D7-A4.
- Setup: V2.4 memory with OWN. 20 tasks of the last 60 days declared it, all `passedFirst`, none labelled. The first dream is NIGHT(0).

  | Row | A task | Expected |
  |---|---|---|
  | a | the 20 old ones, final in NIGHT(0) to NIGHT(3) | 20 `label` events, no `score` event: OWN stays at 50.0, and loses only the days after DAY(0) |
  | b | ended on DAY(0), `passedFirst`, declares OWN | nothing |
  | c | ended on DAY(1), the same | +5 on DAY(4) |
  | d | two old tasks, `failed`, cause OWN | two `cause` events, no strike and no points (O3) |
  | e | the user makes CONV on DAY(5); a task of DAY(5) declares it, then one of DAY(6) | only the second gives +5 |
  | f | the ledger was lost, and NIGHT(7) gives 50 again; tasks of DAY(5) to DAY(7) declared CONV | nothing; a task of DAY(8) gives +5 |

- Runs: [U].

## Decay (DY)

**T-D7-14 From 50 to the line**
- Verifies: NU1, NU2, DY1, DY3, FA1, D7-A4.
- Setup: score 50.0, set on DAY(0), never declared. Every day is active. In the root rows every task has it in its slot.

  | Memory | A day | Day 1 | 20.0 exactly | First below the line | Bench written | Deleted |
  |---|---|---|---|---|---|---|
  | PREF | 0.25 | 49.75 | DAY(120) | 19.75, DAY(121) | NIGHT(122) | NIGHT(152) |
  | CONV | 0.5 | 49.5 | DAY(60) | 19.5, DAY(61) | NIGHT(62) | NIGHT(92) |
  | RPREF | 0.125 | 49.875 | DAY(240) | 19.875, DAY(241) | NIGHT(242), with `demote` | NIGHT(272) |
  | RCONV | 0.25 | 49.75 | DAY(120) | 19.75, DAY(121) | NIGHT(122), with `demote` | NIGHT(152) |

- Expect also: `behavior` as PREF; `projectPointer` and `aiFailure` as CONV. At 20.0 nothing happens. The score stops at 0. With one week in the middle without an active day, every date moves by 7 days and no score changes in that week.
- Runs: [U], no git.

**T-D7-15 Which days cost something**
- Verifies: DY1, DY2, D7-R2.
- CONV has 50.0 at the end of DAY(9). The row says what is special on DAY(10). Score after DAY(10):

  | Row | DAY(10) | Score |
  |---|---|---|
  | a | nothing special | 49.5 |
  | b | a task that ended that day declared it, with any label, `discarded` too | 50.0 |
  | c | a task that is still open declared it | 49.5 |
  | d | a task that ended on DAY(9) or DAY(11) declared it | 49.5 |
  | e | it was only shown and opened | 49.5 |
  | f | not an active day of PA | 50.0 |
  | g | it had 40.0, and the user restored it that day | 50.0 |
  | h | pinned all day | 50.0 |
  | i | pinned that day at 12:00 | 50.0 |
  | j | unpinned that day at 12:00 | 49.5 |
  | k | hidden as stale since DAY(8) | 50.0 |
  | l | a contradicting task declared it | 25.0: the points, and no decay |
  | m | on the deletion bench at 15.0 | 14.5 |
  | n | the day hasn't ended when the night runs | not charged tonight |

- Runs: [U], no git.

**T-D7-16 In the root, by what tasks were shown**
- Verifies: DY3, D7-A4.
- RCONV, 50.0, one active day.

  | Row | The tasks that ended that day | Decay |
  |---|---|---|
  | a | one of three had it in `shown.project` | 0.25 |
  | b | none had it, and it is in the root tonight | 0.5 |
  | c | one had it, and it left the root tonight | 0.25 |
  | d | all had `cut: true` and it was cut | 0.5 |
  | e | their only task ran without memory (`unavailable`, empty lists) | 0.5 |
  | f | their records are gone; it is in the root tonight | 0.25 |
  | g | their records are gone; it isn't in the root tonight | 0.5 |
  | h | the only task was discarded, and had it in its start record | 0.25 |

- Runs: [U], no git.

**T-D7-17 Days of a project, and of the user**
- Verifies: NU2, DY1, DY3, DY4.
- Setup: DAY(1) active in PA and PB, DAY(2) in PB only, DAY(3) in none, DAY(4) in PA only. CONV in PA, a convention `bcn00001` in PB, UPREF in the user scope. All at 50.0. On DAY(2) a PB task has UPREF in its slot.
- Expect after NIGHT(5): CONV 49.0, `bcn00001` 49.0, UPREF 49.375 (0.25, 0.125, 0.25). The lines are `decay:<PA>:<DAY(1)>`, `decay:<PB>:<DAY(1)>`, `decay:user:<DAY(1)>`, then PB and user for DAY(2), PA and user for DAY(4), and nothing for DAY(3). When two projects are active on one day, UPREF is charged once.
- Runs: [U], no git.

**T-D7-18 One line for each scope and day**
- Verifies: DY4, E, D7-G1.
- Golden: PA with CONV, PREF, RCONV, RPREF, OWN and PIN, and one active day. The line is byte for byte the `decay` example of "Shapes used" with `wnn00001` added to the ids of 250, since OWN fades in number and is in the root. PIN is in no list.
- Rows: every memory was declared that day: `"amounts":{}`; the next night works from the day after it (Q16). A project with no live memory: no line. 250 memories: one line under D1's 256 KiB.
- Runs: [U], no git.

## The order of days (OD)

**T-D7-19 Inside one day**
- Verifies: OD1, OD2, FA1, FA2, D7-A3.
- CONV at the end of DAY(9) as given; no task declares it on DAY(10); NIGHT(11). "Reward" is a `passedFirst` task of DAY(7) whose window closed on DAY(10). "Contradiction" was typed on DAY(10) after the run.

  | Row | Before | On DAY(10) | Events in order | After DAY(10) |
  |---|---|---|---|---|
  | a | 30.0 | the user's restore; reward | `cleared`, 50.0, +5 | 55.0, no decay that day |
  | b | 100.0 | reward | +5, decay | 99.5 (decay first would give 100.0) |
  | c | 10.0 | contradiction; reward | -25, +5, decay | 4.5, on the bench since DAY(10) (reward first would give 0.0) |
  | d | 15.0, on the bench since DAY(5) | +5 from a task that ended on DAY(4), its label final late | +5, decay | 19.5, still on the bench |
  | e | 15.5, the same | the same | +5, decay, `none` | 20.0, off the bench, not raised to 35 |
  | f | 30.0 | the user's pin; contradiction | -25 | 5.0, no decay, no bench |
  | g | 30.0 | the user's restore; contradiction | 50.0, -25 | 25.0 |
  | h | 99.0 | a label that is final late (+5, its window closed on DAY(8)); a first strike of another task | +5, `strike`, decay | 99.5 |

- Two tasks whose windows closed on the same day are taken by the time they ended, then by id: from 99.0, a reward and then a second strike give 80.0 before decay.
- Runs: [U], no git.

**T-D7-20 Three missed nights end as three nights on time**
- Verifies: OD1, NU2, D7-A3, D7-R5, D7-A6.
- Setup: CONV 34.0, PREF 50.0 at the end of DAY(0). TK1 d1 `passedFirst`, declares CONV. TK2 d2 `failed` and TK3 d3 `corrected`, both blame CONV, which they opened. The user pins PREF on DAY(5) and unpins it on DAY(6). Home A has NIGHT(1) to NIGHT(8), home B only NIGHT(1) and NIGHT(8).

  | End of | CONV | PREF |
  |---|---|---|
  | DAY(1) | 34.0 | 49.75 |
  | DAY(3) | 33.0 | 49.25 |
  | DAY(4) | 37.5 | 49.0 |
  | DAY(5) | 37.0 | 49.0 |
  | DAY(6) | 16.5 | 48.75 |
  | DAY(7) | 16.0 | 48.5 |

- Expect: after NIGHT(8) A and B have the same scores, strikes and bench states, and the same ledger keys. `bench:cnv00001:deletion:<DAY(6)>` has `since` DAY(6) in both; `from` is DAY(6) in A and DAY(7) in B. The order of lines in B is day by day.
- Runs: [U].

**T-D7-21 The 30 days start with the night that wrote the bench**
- Verifies: OD3, E1, FA3, D7-A3, D7-R5.
- Setup: CONV 21.0 at the end of DAY(0), never used. It falls to 19.5 on DAY(3).

  | Row | Nights | `since` | `from` | Deleted in |
  |---|---|---|---|---|
  | a | 1 to 50 | DAY(3) | DAY(3) | NIGHT(34) |
  | b | 1, then 6 to 50 | DAY(3) | DAY(5) | NIGHT(36) |
  | c | 1, then 33 to 70 | DAY(3) | DAY(32) | NIGHT(63), never in NIGHT(33) |
  | d | as a, but nights 20 to 40 are missed | DAY(3) | DAY(3) | NIGHT(41) |

- Runs: [U], no git.

**T-D7-22 A fall and a rescue inside the gap**
- Verifies: OD1, FA1, FA2, OD3, D7-A3.
- Setup: RCONV 20.5 at the end of DAY(0). TK1 d4 `noSignal` declares it. Home A has every night to NIGHT(10), home B only NIGHT(1) and NIGHT(10). In both, every task had it in the root slot until DAY(3), and none after.
- Expect in both: 20.25, 20.0, 19.75 on DAY(1) to DAY(3); `deletion` since DAY(3); 19.75, 19.25, 18.75 on DAY(4) to DAY(6); on DAY(7) decay, then `scoreSet:rcn00001:rescue:<TK1>` 35.0 and `bench:rcn00001:none:<DAY(7)>`; 34.0 after DAY(9). B also hands D3 one `demote`, so the memory ends in the same place as in A.
- Two more rows, only NIGHT(1) and NIGHT(10): the user pins RCONV on DAY(6), or rewords it on DAY(6). It falls on DAY(3) in the ledger as before, but no `demote` is made, since tonight's tree says that it is the user's.
- Runs: [U].

**T-D7-23 What missed nights can change, and what not**
- Verifies: OD1, OD2, OD4, FA2, D7-A3, D7-A10, D7-R5.
- Rows a to d end the same in both homes. Rows e to g are the three things OD4 names, and end differently.

  | Row | The history | Every night on time | Nights missed |
  |---|---|---|---|
  | a | CONV 30.5 on DAY(7). TK1's words contradict it on DAY(10). TK2 d11 `passedFirst` declares it. Missed: 10 to 14 | -25 in NIGHT(10). 4.0 on DAY(10), `deletion` since that day. Saved on DAY(14): 35.0 | all of it in NIGHT(15), with the same days and scores; `deletion` has `from` DAY(14) |
  | b | CONV 20.5 on DAY(7), on the bench since DAY(9). The user says it again on DAY(11). Missed: 10 to 14 | 19.0 on DAY(10); `rescue` in NIGHT(12), dated DAY(11): 35.0. 33.5 on DAY(14) | the same, all in NIGHT(15) |
  | c | CONV 40.0 on DAY(8). Contradicted on DAY(10) at 10:00, restored by the user at 23:00. Missed: 10 | -25 in NIGHT(10), 50.0 set in NIGHT(11). 49.5 on DAY(11) | the same (O1) |
  | d | words typed on DAY(3) contradict CONV, which the user made on DAY(5). Missed: 3 to 5 | nothing in NIGHT(3): there is no CONV yet. 50.0 | nothing: 50.0 (O2) |
  | e | CONV 42.0 on DAY(0). TK1 d2 and TK2 d5 `failed` blame it; TK2's label waits one more night. TK3 d10 `noSignal` declares it. Missed: 10 to 13 | falls on DAY(9) to 17.5; TK3 saves it in NIGHT(14): 35.0 | falls on DAY(13) to 16.0; TK3 ended before that. Deleted in NIGHT(44) |
  | f | CONV 30.5 on DAY(7). Contradicted on DAY(10), but the chat is first read in NIGHT(12). TK2 d12 `passedFirst` declares it. Missed: 12 to 15 | -25 dated DAY(11), 3.5; TK2 saves it on DAY(15): 35.0 | -25 dated DAY(15), then +5: 7.0. TK2 ended before that. Deleted in NIGHT(46) |
  | g | PTR 40.0, its file is gone in the looks of NIGHT(5) and NIGHT(7), and there in NIGHT(6). Missed: 6 | never hidden, 35.5 after DAY(9) | hidden in NIGHT(7), back in NIGHT(8), so DAY(7) costs nothing: 36.0 after DAY(9) |

- Expect also in e to g: WARNED. In e the memory falls in NIGHT(14) and has its 30 active days; in f it falls in NIGHT(16).
- Runs: [U], no git.

**T-D7-24 The same night twice**
- Verifies: D7-A3, OD1, OD2, E.
- Setup: a night with a reward, a second strike, decay, a fall in the root, a rescue, a look and a deletion, applied.
- Rows: (a) the same functions on the state after the night, with the same facts: no event, no operation. (b) `/dream now` an hour later with nothing new: no line in the ledger, no memory commit. (c) `/dream now`, and in between the user contradicted CONV (30.0): -25 dated DAY(n), today. No fall and no decay tonight; the next night works through DAY(n) and writes `deletion` since DAY(n). (d) `/dream now` after the user pinned a memory that fell in the first run: `none` with today's day. (e) `/dream now` reads a chat that the first run had no budget for, and a label becomes final: the second strike of CONV (38.0) counts on DAY(n-1), the last ended day, and the fall to 18.0 is written with that day. No second decay for it.
- In a real home the night has no other operation in the scope of its `demote`: it isn't left waiting for the ids of a new index.
- Runs: [U].

**T-D7-25 A night that is cut**
- Verifies: D7-A3, E2, D7-A10.
- Steps: the night of T-D7-24 with a cut at each of D1's points `C.note`, `C.res`, `W4.8` to `W4.13`, `A.led-half`, `A.led`, `A.cand1`, `A.app`, `A.snap`; then **Restart**, and the run goes on or is recovered.
- Expect: memory and dream state equal the uncut night, byte for byte in the ledger but for `at` and the run id when the night was built again. No score is charged twice and no bench has another `since` or `from`.
- Runs: [I] **heavy**, git.

**T-D7-26 Random histories: missed nights**
- Verifies: OD1, OD2, OD4, D7-A3, D7-A10, D7-R5.
- [P] 2,000 histories of GEN7 with rewards, blame, decay, the user's commits (also right after a contradiction), new memories, contradictions and typed words. A quarter of the words and 40% of the commits come after the run, and some words are older than the memory they name. Each history runs with every night on time and with a random set of missed nights.
- Expect: on each last ended day that both have, every memory has the same score, strikes, bench state and `since`, until one of them deletes it. No deletion comes earlier in the home with missed nights, and none comes only there. Both equal REF. This holds with (O1) and (O2) as read here.
- [P] 2,000 more with what OD4 names: late labels, words found late, looks. Both homes equal REF, and WARNED holds. Equality between the two isn't asked for, and the number of differences is printed.
- [U] CONV 20.0 at the end of DAY(8) with a strike, a reward that counts on DAY(10), a blame on DAY(11), and declared on DAY(12) with `noSignal`. Every night: saved, 35.0, no bench. Only NIGHT(13): it falls twice within one run, and its bench has `since` DAY(11). The task of DAY(12) saves it there too, once its label is final.
- Runs: [P], 40 histories of each kind in every run and 700 in the daily run; 2,000 of each when the days change.

**T-D7-27 Random histories: what never happens**
- Verifies: NU3, NU4, FA4, FA5, E, D7-A1, D7-A10, MN2, D7-G1.
- [P] 2,000 histories of GEN7 with everything in them, indexes, probation files, own, pinned, edited and placed memories, random missed nights, and D3's real `build` on every fifth night.
- Expect: ONCE, RANGE, SCORED, KEPT and WARNED after each night. No event but `placedByUser` names an index. A pinned memory is never in a `decay` line of a day at whose end it was pinned, and never on the deletion bench. The state from the snapshot equals the state from the whole ledger.
- Runs: [P], git.

## What the user did (US)

**T-D7-28 One row for each act**
- Verifies: US1, US2, E, D7-A8, D7-R6.
- Setup: CONV 12.0 on the deletion bench since DAY(2), one strike, one `notWorking` and one `missed`. One user commit `<c>` at 12:00 of DAY(5); NIGHT(5).

  | Row | The user | Events | Bench after |
  |---|---|---|---|
  | a | moves it from IDX to the root | `placedByUser:cnv00001:<c>` | `deletion` |
  | b | links it from a second memory too | the same | `deletion` |
  | c | takes away one of its two links | the same | `deletion` |
  | d | only changes the order of the root's links | none | `deletion` |
  | e | changes the title; the summary; the hint; the body (four homes) | `cleared:cnv00001:<c>` | `deletion`, never deleted since it is now `protected` |
  | f | changes only its code references | `codeChanged:cnv00001:<c>` | `deletion`, `protected` |
  | g | pins it | `bench:cnv00001:none:<DAY(5)>` | none |
  | h | restores an older version | `cleared`, `scoreSet:cnv00001:restore:<c>` 50.0, `bench:cnv00001:none:<DAY(5)>` | none |
  | i | moves and rewords it in one commit | `placedByUser` and `cleared` | `deletion` |
  | j | deletes it | none | it leaves the state |
  | k | adds a new memory that opens CONV | `placedByUser` for CONV, `first` for the new one | `deletion` |
  | l | deletes its parent and keeps its children (M4 `keepUnder`) | none for CONV | `deletion` |

- Expect: every event has the day DAY(5). The next night reads the same commit again, when no dream commit came between, and adds no line. The trailers alone would name IDX or the root in a, b and k; the tree comparison names CONV.
- Runs: [U], git.

**T-D7-29 Which commits are read**
- Verifies: US1, OD1, D7-A8.

  | Row | Commits since the last dream's | Expected |
  |---|---|---|
  | a | a user's move at 12:00 today, before tonight's dream commits to memory | read tonight, though today hasn't ended (OD1) |
  | b | a user's move at 23:30, after tonight's dream | read the next night, with the day it was made |
  | c | the dream's own `demote` of a memory | never `placedByUser` |
  | d | an `undo` commit that brings back a deleted memory and moves nothing else | no event of this package; D10a's `scoreSet:<node>:undo:<run>` stands |
  | e | the cleaning after a chat delete, which deletes a parent | no `placedByUser` for its children |
  | f | three nights that changed no memory, and one pin before them | the pin is read in each, its event is there once |
  | g | no dream has ever committed; the user pinned and moved something after the first night | both are read |
  | h | two user commits on one day: a move away and a move back | two `placedByUser` events |
  | i | a pin and an unpin between two dreams, 3 days apart | the days between are never charged |

- Runs: [U], git.

**T-D7-30 Restores**
- Verifies: US2, DY2, RP5, FA5, D7-A8.
- Setup: a user's restore on DAY(5), then NIGHT(5) to NIGHT(7). Scores of live memories are those at the end of DAY(4).

  | Row | Before | Score after NIGHT(5) | After NIGHT(7) |
  |---|---|---|---|
  | a | tombstone `faded` | 50.0 | 49.5 |
  | b | tombstone `stale`, the reference taken out | 50.0 | 49.5 |
  | c | tombstone `userRejected` or `userDeleted`, 80.0 when it was deleted | 50.0: a deleted memory has no score | 49.5 |
  | d | tombstone `undone` or `dropped`, never live before | 50.0 | 49.5 |
  | e | live, 80.0, an older version is restored | 80.0, no `scoreSet`, `cleared` is written | 79.0: that day costs decay |
  | f | live, 30.0, the same | 50.0 | 49.5 |
  | g | on the deletion bench, day 29 | 50.0, `none` | 49.5 |
  | h | hidden as stale, 40.0 | 50.0, `none`, live, never hidden again | 49.5 |

- Expect: two strikes from before cost nothing later, in every row. `protected` is true, so no dream deletes or moves the memory again.
- A pinned memory that the user deleted comes back without its pin: 49.0 after two active days, with every night and with one night for all.
- Runs: [U], git.

**T-D7-31 Work that began before a rewording**
- Verifies: US3, US2, PT3, RP1, RP2, D7-A2, D7-A8, D7-G3.
- Setup: CONV 60.0, one strike of TK1. The user rewords it on DAY(5) at 12:00.

  | Row | A task | Label final | Expected |
  |---|---|---|---|
  | a | TK2 started and ended on DAY(4), blames CONV | NIGHT(8) | no strike, no points |
  | b | TK2 started on DAY(4) and ended on DAY(6), blames CONV | NIGHT(10) | the same |
  | c | TK3 started on DAY(6), blames CONV | NIGHT(10) | the first strike again, no points |
  | d | c, then TK4 of DAY(7), blames CONV | NIGHT(11) | -10 for TK3 and TK4: 40.0 before decay; nothing for TK1 |
  | e | TK5 on DAY(5) from 09:00 to 11:00 | NIGHT(9) | no strike |
  | f | TK5 on DAY(5) from 15:00 to 16:00 | NIGHT(9) | a strike: `cleared` has `at` 12:00, and `seen` has `started` 15:00 |
  | g | `notWorking` or `missed` for a task of DAY(4), found in NIGHT(6) | | no event |
  | h | TK2 as in a, `passedFirst`, declares CONV | NIGHT(8) | +5: only strikes and marks are held back |

- The same rows with a restore in place of the rewording: the same.
- Runs: [U].

**T-D7-32 An accepted outside change**
- Verifies: US1, US2, D7-A8.
- Setup: memory is on hold after an outside commit; the user accepts it on DAY(5).
- Rows: the outside change (a) moves CONV to the root; (b) rewords CONV, and doesn't move it; (c) pins PREF; (d) puts a file back from a tombstone; (e) adds a memory with `author = "user"`; (f) is dropped by the user with "Undo the change"; (g) changes the code references of PTR.
- Expect: the trees before the hold and after the acknowledge are compared, as one change with the day DAY(5). (a) `placedByUser`; (b) `cleared` and `placedByUser`; `protected` stays false, but CONV is never moved, hidden or deleted from now on; (c) the clock stops; (d) 50.0; (e) `first`; (f) nothing; (g) `codeChanged` and `placedByUser`, as for a rewording. A trailer written into the outside commit's message changes nothing.
- Runs: [U], git.

**T-D7-58 After a fresh start**
- Verifies: US1, NU4, PT4, D7-A8, D1 SF3, D1 SF5.
- Setup: a dream committed in NIGHT(3). CONV had 80.0 and one strike. Dream state is started fresh on DAY(5) at 12:00 (D1 SF). Each row is one home. Then NIGHT(5).

  | Row | What happened | Expected in NIGHT(5) |
  |---|---|---|
  | a | the user moves CONV on DAY(4), or on DAY(5) at 11:00 | `placedByUser`, once (Paril, 29 Dec 2026: T-D7-64) |
  | b | the user rewords CONV on DAY(5) at 11:00 | no `cleared`; the file is `protected`, and that still holds |
  | c | the user restores CONV from a tombstone on DAY(5) at 11:00 | no `restore` event; it gets its `first` as any live memory |
  | d | the user accepts an outside change that moves CONV, on DAY(5) at 11:00 | `placedByUser`, and no other event |
  | e | the user moves CONV on DAY(5) at 13:00 | `placedByUser`, DAY(5) |
  | f | an outside change of 12:30 moves CONV to the root, and the user accepts it at 13:00 | as T-D7-32 (a), DAY(5) |
  | g | words typed on DAY(5) at 10:00 contradict CONV | no points: 50.0 |
  | h | words typed on DAY(5) at 13:00 contradict CONV | -25, DAY(5): 25.0 |
  | i | TK1 d4 `failed` blames CONV, its label is final in NIGHT(8) | no strike then either |
  | j | the user made a new memory on DAY(4), after NIGHT(3) | its `first` has the day DAY(5), that of the run, not DAY(4) |

- Expect: every live memory gets `first` with 50.0 and the day DAY(5), whatever it had before. The dream's commit of NIGHT(3) is still in memory, but of the commits between it and the fresh start only the places are read (T-D7-64). The next night reads none of them.
- Runs: [U], git.

**T-D7-64 The user's places from before a fresh start**
- Verifies: D1 SF3 (`placesRead`), D3 OPS5, US1 (issue 347, fault 4).
- Setup: memory's history is made by real commits. Then dream state is started fresh on DAY(5) at 12:00 and NIGHT(5) runs. "Placed" means that the ledger has `placedByUser` after NIGHT(5).

  | Row | The history before the fresh start | Placed |
  |---|---|---|
  | a | the user moves CONV into the root | yes |
  | b | the user moves CONV, a dream moves another memory later | yes |
  | c | the user moves CONV, a dream moves CONV later | no |
  | d | a dream moves CONV, the user moves it later | yes |
  | e | the user makes CONV and never moves it | no |
  | f | the user deletes CONV's parent, so CONV gets a new one | no |
  | g | the user moves CONV and later deletes its new parent, so CONV gets another one | yes, as the ledger had it: a delete is no move (US1) |
  | h | the user moves CONV, and then undoes the dream before that; the undo doesn't touch CONV | yes |
  | i | a dream moves CONV, and the undo of that dream moves it back | no |
  | j | the user accepts an outside change that moves CONV | yes |
  | k | the user moves CONV and deletes it | no event, and no error |
  | l | the user moves CONV, and rewords or pins it later | yes |
  | m | the user moves CONV, a dream hides it for its stale code, and a later one brings it back | no |
  | n | the user moves CONV, deletes it and restores it, once or twice | yes |
  | o | as n, without the move | no |
  | p | the user moves CONV, a dream moves it later, then the user deletes and restores it | no |
  | q | the user moves CONV and restores its old text in one commit | yes |
  | r | as n, with a commit about another memory between the delete and the restore | yes |
  | s | the user moves CONV, rewords it, and restores its old text later | yes |

- Then, with row a: CONV's score falls to 0, and 30 active days pass. It is still in the root, and not deleted; another memory with the same score is.
- Expect: the line `placesRead` with the `base` of the fresh start is written once, with or without a place found, and no later night reads the history again: a commit of the user's before `base` stays unread otherwise. No `cleared`, `restore`, strike, reject or item comes from before `base`. A home that was never started fresh has no such line, but for T-D7-65. A second fresh start reads the places once more.
- The places hold in NIGHT(5) itself: a move of CONV out of the root that the night decided on is left out, while one of another memory is made.
- Cuts: NIGHT(5) is cut before its commit, or between memory's commit and the ledger, and done again: `placedByUser` and `placesRead` are there once each.
- Runs: [U], git.

**T-D7-65 The user's places after the whole `dreams\` folder was deleted**
- Verifies: D1 SF3 (`placesRead`), D3 OPS5, US1. Added on 29 Dec 2026.
- Setup: memory's history as in T-D7-64. Then `dreams\` is deleted by hand on DAY(5) at 12:00, with no fresh start, and NIGHT(5) runs on a new, empty ledger.

  | Row | Memory's history | `placedByUser` | `placesRead` |
  |---|---|---|---|
  | a | the user moves CONV, a dream moves another memory later | yes | with the dream's commit as `base` |
  | b | a dream's commit, then the user moves CONV | yes, one line | with that commit |
  | c | the user moves CONV, a dream moves CONV later: a night later, and in the night of the same day | no | with the dream's commit |
  | d | the user moves CONV, a dream's commit, the user moves CONV again | yes, one line for each of the two moves and no commit twice | with the dream's commit |
  | e | two dreams' commits, the user moves CONV between them | yes | with the newer one |
  | f | a dream's commit, and the user placed nothing | no | with that commit |
  | g | the user moves CONV, and no dream ever wrote to memory | as on any first night | none |
  | h | the only dream's commit is the run's own, cut before the ledger heard of it (T-D7-62) | as on any first night | none |

- Then, with rows a and b: CONV's score falls to 0 and 30 active days pass. It is still in the root, not hidden and not deleted; another memory with the same score is.
- Expect: the line is written once, and NIGHT(6) reads the history no second time: it has no second `placedByUser` and no second `placesRead`. No `cleared`, `restore`, strike, reject or item comes from before `base`. In NIGHT(5) itself a move of CONV out of the root is left out.
- `dreams\` deleted once more on DAY(8): NIGHT(8) reads the places once more.
- A FRESH after the deletion goes by the fresh start's own `base`, as in T-D7-64.
- With row c in the night of the same day: NIGHT(5) changes nothing in memory, so NIGHT(6) and NIGHT(7) look back to the same dream's commit. They read nothing from before `base` either, also after a restart.
- Cuts: NIGHT(5) is cut before its commit, or between memory's commit and the ledger, and done again: `placedByUser` and `placesRead` are there once each.
- Runs: [U], git.

**T-D7-59 A rescue on a quiet day after missed nights**
- Verifies: OD1, OD4, FA2, D7-A3, D7-R5.
- Setup: CONV 20.0 at the end of DAY(0), so it falls on DAY(1) to 19.5. TK1 d4 `noSignal` declares it, so nothing is lost on DAY(4). Home A has every night to NIGHT(10), home B only NIGHT(1) and NIGHT(10).

  | Row | DAY(7) | Score at the end of DAY(7) | After DAY(9) |
  |---|---|---|---|
  | a | not an active day | 17.5, then `rescue:<TK1>` 35.0 dated DAY(7), and no `decay` line for DAY(7) | 34.0 |
  | b | active, and a task that ended that day declared CONV too (`discarded`) | the same, and CONV is in no `amounts` of DAY(7) | 34.0 |
  | c | not an active day, no TK1; the user typed the rule again that day | 17.0, then `rescue:<chat>:<message>` 35.0 dated DAY(7) | 34.0 |

- Expect in every row: `none` with `since` DAY(7), the same scores and keys in A and B, and nothing deleted by NIGHT(45).
- Runs: [U], no git.

**T-D7-60 Words whose evidence waits**
- Verifies: FA2, FA3, ST6, OD2, D7-R4.
- Setup: the user types the rule again, but the source can't be written into the memory's file, so the `addEvidence` waits and is read again each night for ten nights.

  | Row | The memory | Expected |
  |---|---|---|
  | a | CONV on the bench since DAY(10), 14.5 after DAY(19); typed on DAY(20) | one rescue, in NIGHT(21), dated DAY(20). The nights after write no second one |
  | b | row a, and the user contradicts CONV on DAY(24): 33.0 after DAY(23) and its decay | `deletion` since DAY(24): the old words, still waiting, don't save it |
  | c | PTR hidden since DAY(3), typed on DAY(20) | one `stale` line with `from` DAY(20), in NIGHT(20), and one `codeGone`. Deleted in NIGHT(51) |
  | d | CONV due in NIGHT(41), typed on DAY(41) before the run | not deleted in NIGHT(41), 35.0 in NIGHT(42) |

- Runs: [U], no git.

**T-D7-61 Pin, unpin and contradiction on a quiet day**
- Verifies: OD1, FA1, FA4, DY2, US2, PT4, E1.
- Setup: DAY(10) and DAY(11) aren't active days. Home A has every night, home B misses NIGHT(9) to NIGHT(13).

  | Row | CONV at the end of DAY(9) | On DAY(10) at 12:00 | Expected |
  |---|---|---|---|
  | a | 15.0, on the bench since DAY(5) | the user pins it | `none` with DAY(10), 15.0 from then on, never `deletion` again |
  | b | 15.0, pinned long ago | the user unpins it | `deletion` since DAY(10), 14.5 after DAY(12) |
  | c | 30.0 | the user's words contradict it | 5.0, `deletion` since DAY(10), 4.5 after DAY(12) |
  | d | 30.0 | the words, and then a pin at 13:00 | 5.0, no bench |

- Expect: the same scores, `since` and keys in A and B, but for `from`: DAY(10) in A and DAY(13) in B. No `decay` line for the two quiet days. A second run on DAY(10) and on DAY(11) writes nothing, so no bench goes on and off.
- Nights missed after the quiet day's own night (NIGHT(9), NIGHT(10), NIGHT(14)): c and b have `since` DAY(10) and `from` DAY(13), also when NIGHT(10) changed memory and so doesn't read the unpin again.
- With a real home and git: a night on a quiet day that changes memory, then missed nights.
- Runs: [U], no git.

**T-D7-62 Cut after the commit, with a user's commit before it**
- Verifies: US1, E2, D7-A3, D7-A10, D1 MA3.
- Setup: at 12:00 the user moves CONV and rewords PREF. The night demotes RCONV, which fell. It is cut at `W4.11`, after the git commit and before the ledger. The user pins a third memory, then **Restart**, and the run goes on.
- Expect: `placedByUser:cnv00001:<c>`, `cleared:prf00001:<c>`, RCONV's `deletion` line and the pin's effect are in the ledger once each, as after an uncut night. RCONV is demoted once. The night after adds none of them again.
- Runs: [I], git.

**T-D7-63 An act after midnight**
- Verifies: OD1, OD2, FA3, US1, US2, D7-A3.
- Setup: the run of DAY(11) begins at 22:40 and commits at 00:30 of DAY(12). At 00:10 the user acts.

  | Row | The act | Expected |
  |---|---|---|
  | a | RCONV, 20.0, is placed in the root | `placedByUser` with DAY(12), written in this run; a `deletion` line, no `demote` in this run or the next |
  | b | CONV, 15.0, on the bench, is pinned | off the bench; DAY(10) and DAY(11) cost it decay, no day since the pin does |
  | c | CONV with a strike is reworded | `cleared` is written in this run, and no later run writes it again |

- Runs: [U], no git.

## Fading (FA)

**T-D7-33 The line, and what changes below it**
- Verifies: FA1, NU1, D7-A5.

  | Row | Score at the end of the day | Memory | Expected |
  |---|---|---|---|
  | a | 20.000 | CONV | nothing |
  | b | 19.999 | CONV | `deletion`; no operation, its file and links are byte-identical |
  | c | 19.999 | RCONV | `deletion` and `demote`: it leaves the root and stands under IDX |
  | d | 19.999 | RPREF, and its index doesn't exist | the same, D3 makes the index |
  | e | 0 | CONV | `deletion` |
  | f | 19.0, already on the bench since DAY(5) | CONV | no new event |

- Expect: in the next task `memory_open` gives the fading memory byte for byte as before, with no word about its bench. It is listed under its index, and `memory_applied` accepts it. The root slot doesn't show RCONV any more.
- Runs: [U], git; the wake [I].

**T-D7-34 Who saves a fading memory**
- Verifies: FA2, D7-A5, D7-P1.
- Setup: CONV on the bench since DAY(10), score 17.0 before the points. One task of DAY(12) declares it; its label is final in NIGHT(16). Score at the end of DAY(15):

  | Label | Never contradicted | Contradicted on DAY(10), not said again |
  |---|---|---|
  | `passedFirst`, `reviewedClean`, `weakened` or not | 35.0, `none` | 35.0, `none` |
  | `noSignal`, `passedAfterRetry`, `corrected`, `failed` | 35.0, `none` | not saved |
  | `discarded`, `abandoned` | not saved | not saved |
  | `noSignal` with D2's `unread` | not saved | not saved |
  | `failed`, and its cause is CONV | not saved | not saved |
  | any, and its words contradict CONV | not saved, -25 on DAY(12) | the same |

- "Contradicted" means since the last typed source. Once the user has typed the rule again after the contradiction, the middle column holds for later falls (T-D7-42). A contradiction on DAY(13), after the task ended and before its label is final, counts too.
- More rows: opened but not declared: not saved. Two tasks of that day, one blames it and one doesn't: saved by the second. At 33.0 after three rewards: raised to 35.0. At 36.0: stays, and only `none` is written. A rescued entry that stood in the root before is still under its index.
- Expect: `scoreSet:cnv00001:rescue:<task>` with 35000, then `bench:cnv00001:none:<DAY(15)>`, after that day's decay.
- Runs: [U].

**T-D7-35 Day 29, 30 and 31**
- Verifies: FA2, FA3, OD3, D7-A5.
- Setup: CONV on the bench, `since` and `from` DAY(10). Without use it goes in NIGHT(41), when 30 active days have ended.

  | Row | The declaring task ended on | Label | Expected |
  |---|---|---|---|
  | a | DAY(39), day 29 | `noSignal`, final in NIGHT(43) | not deleted in 41 and 42; 35.0 in NIGHT(43) |
  | b | DAY(40), day 30 | `noSignal`, final in NIGHT(44) | not deleted in 41 to 43; 35.0 in NIGHT(44) |
  | c | DAY(40) | `abandoned`, final in NIGHT(44) | deleted in NIGHT(44) |
  | d | DAY(41), before that night's run | `noSignal`, final in NIGHT(45) | 35.0 in NIGHT(45) |
  | e | still open in NIGHT(41), it has declared CONV | | not deleted while it is open |
  | f | DAY(10), the day it fell | `passedAfterRetry` | saves nothing |
  | g | DAY(9); its own chat stays unread for want of budget, so the label is final in NIGHT(45) | `failed` | not deleted in 41 to 44, deleted in NIGHT(45): it saves nothing, but FA3 waits for any declaring task |
  | h | none; the user types it again on DAY(41), before the run | | not deleted in NIGHT(41); 35.0 in NIGHT(42), dated DAY(41) |

- With 10 days without an active day in the middle, all nights move by 10.
- Runs: [U].

**T-D7-36 The user says it again**
- Verifies: FA2, FA3, OD1, OD2, PT5, D7-R4, D7-A5.
- Setup: CONV on the bench since DAY(10), 15.0 at the end of DAY(18). D5 adds a source to it in NIGHT(20).

  | Row | The source | Expected |
  |---|---|---|
  | a | `typed`, message 7 of CH1, DAY(20) | NIGHT(20): the `source` line, no rescue yet, and no deletion. NIGHT(21): 14.0 after DAY(20)'s decay, then `scoreSet:cnv00001:rescue:<CH1>:7` 35.0 and `none`, both dated DAY(20) |
  | b | `typed` on DAY(18), read late | NIGHT(20): 35.0 dated DAY(19), the last ended day |
  | c | `reply` | nothing (S38) |
  | d | `typed`, sent on DAY(10) or before, read late | nothing |
  | e | `typed`, a `/remember` that joined CONV | as a |
  | f | GR9 makes it `notWorking` and not a source | nothing |
  | g | the same source read again after a cut | one event |
  | h | as a, and the user pins CONV on DAY(20) too | `none` in NIGHT(20) by the pin, and no rescue |

- Runs: [U].

**T-D7-37 Points alone lift it back**
- Verifies: FA2, D7-A5.
- Setup: CONV 42.0 on DAY(9). A contradiction counts on DAY(10): 16.5 after decay, on the bench. TK1 ended on DAY(9), before the fall, and is `passedFirst`; it counts on DAY(12).
- Expect: DAY(11) 16.0; DAY(12) 21.0, then 20.5 after decay: `none`, and the score stays 20.5, not 35. DAY(13) 20.0; DAY(14) 19.5: `deletion` again since DAY(14), with 30 new days. The same with 39.0 at the start: 13.5, 13.0, then 17.5 on DAY(12): still on the bench.
- Runs: [U], no git.

**T-D7-38 The deletion**
- Verifies: FA3, RP5, D7-A5, D7-A8.
- Setup: CONV on its 30th day, with a child KID that only it opens, a link from PREF, and two strikes.
- Expect: one `delete(cnv00001, faded)`. The tombstone has the reason `faded`, every link to CONV is gone, KID stands under IDX. The note's `gone` has `faded`. The ledger keeps every line of CONV and gets none that says "deleted"; the state no longer gives it a score, a bench or strikes. A restore a week later: 50.0, no strike.
- With 60 memories due the same night: 50 go (D3 WR5), 10 the next night, all with the reason `faded`.
- RCONV falls on DAY(10), and the user places it in the root on DAY(11) before the run of that day: a `deletion` line, no `demote`, still in the root.
- Runs: [U], git.

**T-D7-39 Pinned, and the user's own, at 0 for 100 days**
- Verifies: FA4, FA5, MN2, D7-A6, D7-G1.
- Setup: PIN, OWN, EDIT and PLACED in the root, 20.0 each. The user contradicts each on DAY(1) after the run: 0.0. 100 more active days without use.

  | Memory | Ledger | Memory's files | The note |
  |---|---|---|---|
  | PIN | no event | byte-identical | `belowLine` once, in NIGHT(2) |
  | OWN, EDIT | `deletion` since DAY(1) | the same, still in the root | `belowLine` once, in NIGHT(32), after 30 active days |
  | PLACED | the same | the same | the same |

- Then: OWN is declared in a `noSignal` task: not saved, since the user contradicted it (FA2). Then in a `passedFirst` task: 35.0, `none`. It falls again and is asked about once more, 30 active days after that fall. PIN is declared in a `passedFirst` task and then contradicted: 1.0, then 0.0. PIN is unpinned: FA1 holds from that day on.
- A memory a dream wrote, that the user moved under another entry: not moved, and not deleted after 30 days either.
- Runs: [U], git.

**T-D7-40 Pinned on day 29, unpinned on day 60**
- Verifies: US2, FA4, DY2, FA3, D7-A6, D7-R2.
- Setup: CONV 20.0 at the end of DAY(9). It falls on DAY(10) to 19.5.
- Expect: 5.5 at the end of DAY(38). Pinned on DAY(39), the 29th day: `bench:cnv00001:none:<DAY(39)>` in NIGHT(39). 5.5 stays until DAY(59). Unpinned on DAY(60): 5.0 at the end of that day, `deletion` since DAY(60) in NIGHT(61), and deleted in NIGHT(91), not in NIGHT(61).
- With nights 40 to 70 missed: the same scores and `since`, `from` DAY(70), deleted in NIGHT(101).
- Runs: [U].

**T-D7-41 A convention used every fifth day**
- Verifies: D7-P1, FA2, FA3, D7-A5.
- Setup: a project without tests at `auto`. CONV 50.0 on DAY(0), declared by a `noSignal` task on DAY(5), DAY(10), and so on.
- Expect: 2.0 points lost in five days. It falls on DAY(76), and the task of DAY(80) saves it on DAY(83). It then falls again every 45 days (DAY(122), DAY(167), and so on) and is saved each time: after 400 days it is live.
- Runs: [U], no git.

**T-D7-42 Contradicted, then used**
- Verifies: FA2, PT4, RP3, D7-P1, MN3.
- Setup: CONV 30.5 at the end of DAY(0). The user contradicts it in TK1 on DAY(2): 30.0 on DAY(1), then 4.5 after DAY(2)'s decay, `deletion` since DAY(2) in NIGHT(3). TK2 d4 declares it.

  | TK2 | Expected |
  |---|---|
  | `noSignal`, `passedAfterRetry`, `corrected`, `failed` (another cause) | not saved. 2.5 on DAY(7), deleted in NIGHT(33) |
  | `passedFirst` | +5 to 8.0 on DAY(7), 7.5 after decay, then 35.0 |
  | `reviewedClean` | +2, then 35.0 |
  | `noSignal`, and the user says the rule again on DAY(5) | 35.0 on DAY(5), by the user's words |

- The last row goes on: it falls again on DAY(36), and a `noSignal` task of DAY(40) saves it on DAY(43), since the user's last word was for it.
- Runs: [U], no git.

## Stale code (ST)

In T-D7-43 to T-D7-49 PTR has 40.0 at the end of DAY(0) and isn't declared. "Gone" and "found" are the answers of a night's look.

**T-D7-43 What a look says about a memory**
- Verifies: ST2, ST3, E, D7-A7.
- `stale` with M2's `RefState` values scripted.

  | Row | The memory's references | The look |
  |---|---|---|
  | a | `atTip` present, no symbol | found |
  | b | `atTip` `pathMissing` | stale |
  | c | two: `pathMissing`, present | found; PTR2 stays, and the Memory View marks the first reference |
  | d | two: `pathMissing` and `pathMissing` | stale |
  | e | two: `pathMissing`, `unchecked { timedOut }` | no answer |
  | f | present, symbol `missing` (the path is a folder now, or M2's cache knows) | stale |
  | g | present, symbol `notCheckedYet` | found: the file is there |
  | h | `atCommit` `commitMissing`, `atTip` present | found |
  | i | no branch: `atTip` none, `atCommit` present | no answer |
  | j | `unchecked { noDefaultBranch }` | no answer |

- Expect: one `look` line a project and day, with ids only. A memory with no answer is in neither list.
- Runs: [U], no git.

**T-D7-44 Two looks on two days**
- Verifies: ST2, ST1, E, D7-A7, D7-G2.

  | Row | The looks | Expected |
  |---|---|---|
  | a | NIGHT(3) gone, then no answer for a week | stays |
  | b | NIGHT(3) gone, `/dream now` an hour later | no second look, no git process; stays |
  | c | gone in 3 and 4 | `benchStale` in NIGHT(4), `bench:ptr00001:stale:<DAY(3)>`, `since` and `from` DAY(3) |
  | d | gone in 3, no answer in 4, gone in 5 | hidden in NIGHT(5) |
  | e | gone in 3, found in 4, gone in 5 | stays; gone in 6 too: hidden in NIGHT(6) |
  | f | gone in 3, DAY(3) wasn't active, gone in 5 | no look in 4; hidden in NIGHT(5) |
  | g | PTR2: its first reference gone in 3 and 4 | stays |
  | h | PTR2: the first gone in 3 only, the second in 4 only | stays |
  | i | gone in 3, the user changes its code references on DAY(4) after the run, gone in 5 and 6 | its looks start again: stays in 5. It is `protected` by then, so in 6 only the note names it (`codeGone`) |

- Expect in c: PTR is in `bench/`, no link leads to it, its children moved up (D3 OPS3), and the note's `gone` has `hidden`. A task that starts the next morning can't open it.
- Runs: [U], git for c.

**T-D7-45 When and how it looks**
- Verifies: ST1, I, D7-A7, D7-A11.
- Rows: (a) PA had an active day since the last look, PB had none: only PA is looked at. (b) A project whose memories have no code references, or that has no memory: no process. (c) No checkout, a moved one, one that M1's guard refuses: no `look` line, no change, no error in the note. (d) Git hangs: the look ends after 20 seconds in all, the refs answered by then count, the rest have no answer. (e) A pause or a stop during the look: the process ends, and the night goes on without it.
- Expect: SEAM-GATE shows that no memory lock and no state lock is held during the look, so a user's save goes through meanwhile. If memory moves during it, the build runs again on the new tree and uses the answers it has, but not for a memory whose file changed. A stale memory's reference is still looked at.
- [R] M2 ST1 and ST7 name the dream as a second caller. The checkout is byte-identical afterwards.
- Runs: [I], git.

**T-D7-46 Found again**
- Verifies: ST4, DY2, D7-P2, D7-A7.
- Setup: gone from NIGHT(3) on, found in NIGHT(12).
- Expect: 38.5 at the end of DAY(3), and the same until DAY(11): hidden days cost nothing. `unbench` and `bench:ptr00001:none:<DAY(11)>` in NIGHT(12), with no `scoreSet`. DAY(12): 38.0. PTR stands under its kind's index, not in the root. One found look is enough.
- PTR2, hidden with both references gone, comes back when one of them is found.
- A real repo: the file is deleted on `main` on DAY(2) and lives on `feature`; PTR was recorded on `main`; `feature` is merged on DAY(11). It is hidden in NIGHT(4) and back in NIGHT(12).
- In a real home, on a night with no other operation in its scope: the `unbench` isn't left waiting for the ids of a new index.
- Runs: [U]; the last [I], git.

**T-D7-47 A branch is deleted, a file is moved**
- Verifies: ST2, ST3, D7-A7.
- Real repos. PTR was recorded on `feature`.

  | Row | What happens | Looks |
  |---|---|---|
  | a | `feature` is squash-merged and deleted, the file is on `main` | found |
  | b | `feature` is deleted without a merge, the file isn't on `main` | gone |
  | c | the file is renamed | gone |
  | d | the folder PTR names became a file of the same name | found |
  | e | the user stands on another branch, with changes not committed | the same answer as before: only commits count |

- Runs: [I], git.

**T-D7-48 Deleted after 30 days as stale**
- Verifies: ST5, ST6, OD3, D7-A7, D7-R4.

  | Row | The history | Expected |
  |---|---|---|
  | a | gone from NIGHT(3) on | `delete(ptr00001, stale)` in NIGHT(34), tombstone and note say `stale` |
  | b | as a, no answer from NIGHT(20) to NIGHT(36) | not deleted before NIGHT(37) |
  | c | as a, a `typed` source on DAY(20) | in NIGHT(20) a new line `bench:ptr00001:stale:<DAY(20)>`: `since` DAY(3), `from` DAY(20) (O4), and the note says `codeGone`; deleted in NIGHT(51) |
  | d | as c, with a `reply` | as a |
  | e | as a, found in NIGHT(34) | back, not deleted |
  | f | as a, 10 days without an active day | NIGHT(44) |
  | g | as a, a task that started on DAY(3) declares it and ends on DAY(5), `passedFirst` | +5, still hidden; nothing saves it but its file or the user |

- Runs: [U].

**T-D7-49 Stale and fading at once**
- Verifies: ST2, ST4, FA1, FA2, E1, D7-A7.
- A memory has one bench state, and `stale` takes the place of `deletion` (ST5).

  | Row | The history | Expected |
  |---|---|---|
  | a | PTR 30.0, hidden in NIGHT(4), contradicted in NIGHT(6) | 3.5, stays `stale`, no `deletion` line |
  | b | a, found in NIGHT(12) | back with 3.5; DAY(12) 3.0: `deletion` since DAY(12), deleted in NIGHT(43) |
  | c | PTR 21.0, on the bench since DAY(3), gone in the looks of NIGHT(20) and NIGHT(21) | `stale` since DAY(20) takes the place of `deletion`; deleted in NIGHT(51), reason `stale` |
  | d | `deletion` is due tonight, and the second gone look comes tonight | `stale`, not deleted |

- Found again under 20.0 after nights that were missed: the `deletion` has the same `since` as with every night, also when the day after is quiet, and a use after that day saves it. The days before it was found aren't looked at again: contradicted while hidden on a quiet DAY(6) and found in NIGHT(7), it falls on DAY(7), not on DAY(6).
- Runs: [U].

**T-D7-50 Gone code of a memory the user keeps**
- Verifies: ST2, FA4, FA5, MN2, D7-A7, D7-R3.
- Rows: as PTR with 40.0, gone from NIGHT(3) on for 60 nights: (a) pinned; (b) `author = "user"`; (c) `protected`; (d) placed by the user; (e) hidden in NIGHT(4), then restored by the user on DAY(6) with the reference still in it.
- Expect: (a) to (d) no operation, no `bench` line, the file and its links byte-identical. The note has `codeGone` with the id once, in NIGHT(4), not on the 56 nights after. The clock runs on: after DAY(41) b to d are at 19.5 and get `deletion` as in T-D7-39; a stays at 40.0. (e) it is live and stays live.
- When the user takes the pin off a on DAY(30): hidden in NIGHT(30), since the last two looks say so.
- Hidden in NIGHT(4), and an accepted outside change pins its file on DAY(5): never deleted, and the note never says that it is below the line.
- Runs: [U], git.

## What a dream reports (RP)

**T-D7-51 Not working, and missed**
- Verifies: RP1, RP2, E, D7-A11.
- D5 gives `notWorking` for CONV, D4 gives `missed`. One table for both kinds:

  | After tasks | Events | The night's note |
  |---|---|---|
  | TK1 | 1 | nothing |
  | TK1, and TK1 again from a later part of the chat | 1 | nothing |
  | TK1, TK2 | 2 | `notWorking` (or `missed`) with CONV |
  | TK3 | 3 | nothing |
  | TK4 | 4 | the line again |
  | TK5, the user rewords CONV, TK6 | 6 | nothing: it counts from the start again |
  | then TK7 | 7 | the line |

- Also: two marks in one night give one line. One `notWorking` and one `missed` give nothing. Marks don't move the score, the bench or the place, also for ten tasks. PIN and OWN are named in the note as others are.
- Runs: [U].

**T-D7-52 Confidence**
- Verifies: RP3, I, D7-A9.
- `confidence` with today = DAY(100), every day active. A source is `task, day, origin`.

  | Row | Sources | Contradicted on | `stated` | Level |
  |---|---|---|---|---|
  | a | TK1 d10, TK2 d20, TK3 d40, `typed` | | no | high: the newest is 60 active days old |
  | b | the same, the newest on d39 | | no | medium |
  | c | TK1 d90, TK1 d91, TK2 d92 | | no | medium: two tasks |
  | d | TK1 d90, TK2 d91 | | no | medium |
  | e | TK1 d90 | | no | low |
  | f | TK1 d90 | | yes | medium |
  | g | as a | d50 | no | low |
  | h | as a, and TK4 d60 `typed` | d50 | no | high |
  | i | as a, and TK4 d60 `reply` | d50 | no | low: a reply isn't a typed source |
  | j | TK4 d50 `typed` | d50 | yes | low: a contradiction on the day of the last typed source counts as after it (Q23) |
  | k | OWN, no source, contradicted | d50 | | medium |
  | l | one source of a waiting item without a task, and TK1, TK2, all after d50 | | yes | high: three occasions |
  | m | a dream's memory whose sources are lost with the ledger | | no | medium |

- With 30 idle days between DAY(40) and DAY(100), row b is high. No file and no event holds a level. A promotion with a low level goes through as any other (D5). That the debate's case on a conflict holds the word isn't built and not tested: it waits for the owner's answer.
- Runs: [U], no git.

**T-D7-53 Why a score is what it is**
- Verifies: RP4, D7-R7, E.
- Setup: CONV promoted in NIGHT(0). TK1 d1 `passedFirst`, declares it. TK2 d2 `failed` and TK3 d6 `corrected`, both opened it and blame it. TK4 d12: the user's words contradict it. TK5 d15 `reviewedClean`, declares it. After that it isn't used.
- Expect, the lines but for decay:

  | Night | Event | Score at the end of that day |
  |---|---|---|
  | 0 | `scoreSet:cnv00001:first`, DAY(0) | 50.0 |
  | 5 | `reward:<TK1>` +5, DAY(4) | 53.5 |
  | 6 | `strike:<TK2>` | 53.0 |
  | 10 | `strike:<TK3>`, `blame:<TK2>` -10, `blame:<TK3>` -10, DAY(9) | 31.0 |
  | 12 | `contradicted:<TK4>` -25, dated today, DAY(12) | |
  | 13 | `deletion` since DAY(12) | 4.5 |
  | 19 | `reward:<TK5>` +2, `rescue:<TK5>` 35.0, DAY(18); `none` | 35.0 |
  | 50 | `deletion` since DAY(49) | 19.5 |
  | 80 | no line; `delete(cnv00001, faded)` | gone |

- `score_history(cnv00001)` after NIGHT(50): each of these with its task and day, and one entry for each decay day. Added up from the oldest on, with the limits 0 and 100, they give 19.5. The first strike is there with its day and 0 points. With nights 20 to 40 missed the table is the same. After NIGHT(80) the lines are still in the ledger.
- Runs: [U]; once more as [I] with D2, D3 and git real.

## Events, limits and interfaces (E, I)

**T-D7-54 Golden events**
- Verifies: E, E1, I, D7-A10.
- [U] A home in which every kind and every key form of "Shapes used" occurs: `scoreSet` (`first`, `restore`, `rescue` by task and by message), `score` (`reward`, `blame`, `contradicted` by task and by waiting item), `decay` of a project and of `user`, `cause` with and without a node, `strike`, `cleared`, `bench` (`deletion`, `stale`, `none`), `placedByUser`, `codeChanged`, `look`, `notWorking`, `missed`. Expect: byte for byte the golden ledger, in the order of the days, then what holds for tonight.
- [U] D1 accepts each line: the key starts with its kind, has only allowed characters and at most 200 bytes. A `bench` line without `since` or `from`, a `source` line without `day` or `origin`, a day that isn't one, and a cause that isn't one of the five words are `damaged` in the file and `invalidChange` in a change.
- [P] 300 nights with markers in every text of memories, chats, paths, branches and project names: no marker in a ledger line or in diagnostics (D1 F7). The diagnostics line has counts only: events by kind, operations by kind, looks without an answer.
- [S] Each new kind is listed in the PR, and `v` stays 1 while dreams aren't switched on (D1 F3).
- Runs: [U] + [P] + [S].

**T-D7-55 An operation that D3 leaves out**
- Verifies: E2, OD1, FA1, D7-A10.
- Setup: a night with a reward, two strikes, a cause, decay, a look, and the operation of the row.

  | Row | The operation, and why it is left out | What goes with it | The next night |
  |---|---|---|---|
  | a | `demote(rcn00001)`, the checker refuses it (WR7) | only `bench:rcn00001:deletion` | falls again, `since` one day later |
  | b | `benchStale(ptr00001)`, no place for its child (OPS3) | only its `stale` line; the `look` line stays | hidden, if the look still says so |
  | c | `unbench(ptr00001)`, its title is taken | only its `none` line | tried again |
  | d | `delete(cnv00001)`, beyond WR5's 50 | nothing: it has no line | deleted |
  | e | `demote`, the user edited RCONV between the read and the commit (WR6) | the `deletion` line of the first build; the second build reads the edit and writes `cleared` and `deletion`, without an operation | nothing |
  | f | every memory change of the night is refused (WR7, after 5 rounds) | all `bench` lines of operations | as a to d |

- Expect: CONV's own fall, which needs no operation, keeps its line in every row. Rewards, strikes, causes, `decay` and `look` are in the ledger in every row, once, and none is repeated the next night.
- Runs: [U], git.

**T-D7-56 No model, no budget**
- Verifies: D7-A11, MN1, I.
- Rows: a night with everything in T-D7-24, with (a) `nightly_tokens = 0`; (b) no network and no key; (c) the budget used up by reading; (d) a provider that says `quotaExhausted`.
- Expect: SC and the meter have no request from D7, and all of its events and operations are committed in each row. In (a) and (b) a label still waits for its chats as D2 W4 says, so its points wait too. The only thing missing is the contradiction that nobody confirmed.
- Runs: [I].

**T-D7-57 How big the ledger gets**
- Verifies: DY4, D7-A12, D7-G1.
- Setup: 200 conventions in PA, 20 of them with code references, and 50 preferences of the user scope, first seen in NIGHT(0). 250 active days, one filler task a day, nothing declared.
- Expect: 250 `first` lines, at most 250 `decay` lines for PA, 250 for `user` and 250 looks, and 250 falls: at most 1,250 lines, 5 a day on average. A day with no first sight and no fall has at most 3. The conventions fall on DAY(61), all in one night, with 200 lines. They are deleted in NIGHT(92) to NIGHT(95), 50 a night.
- The ledger stays under 2 MB, and no line is over 256 KiB.
- Runs: [U], no git; **heavy** with git.

---

## Coverage map (spec rule to cases)

`MN1` to `MN3` are the spec's must nots in its order. `E` is the event table, `I` the interfaces section.

| Rule | Cases |
| --- | --- |
| NU1 | 01, 05, 07, 14, 33 |
| NU2 | 14, 17, 20 |
| NU3 | 03, 04, 27 |
| NU4 | 02, 03, 13, 27, 58 |
| US1 | 28, 29, 32, 58, 62, 63, 64, 65 |
| US2 | 28, 30, 31, 32, 40, 61, 63 |
| US3 | 31 |
| PT1 | 06, 13 |
| PT2 | 03, 05, 13 |
| PT3 | 03, 07, 08, 09, 10, 13, 31 |
| PT4 | 10, 11, 12, 42, 58, 61 |
| PT5 | 05, 12, 36 |
| DY1 | 14, 15, 17 |
| DY2 | 02, 15, 30, 40, 46, 61 |
| DY3 | 05, 14, 16, 17 |
| DY4 | 17, 18, 57 |
| OD1 | 19, 20, 22, 23, 24, 26, 29, 36, 55, 59, 61, 63 |
| OD2 | 19, 23, 24, 26, 36, 60, 63 |
| OD3 | 21, 22, 35, 48 |
| OD4 | 23, 26, 59 |
| FA1 | 14, 19, 22, 33, 49, 55, 61 |
| FA2 | 19, 22, 23, 34, 35, 36, 37, 41, 42, 49, 59, 60 |
| FA3 | 21, 35, 36, 38, 40, 41, 60, 63 |
| FA4 | 27, 39, 40, 50, 61 |
| FA5 | 27, 30, 39, 50 |
| ST1 | 44, 45 |
| ST2 | 43, 44, 47, 49, 50 |
| ST3 | 43, 47 |
| ST4 | 46, 49 |
| ST5 | 48 |
| ST6 | 48, 60 |
| RP1 | 31, 51 |
| RP2 | 31, 51 |
| RP3 | 42, 52 |
| RP4 | 53 |
| RP5 | 30, 38 |
| E | 09, 12, 18, 24, 27, 28, 43, 44, 51, 53, 54 |
| E1 | 21, 49, 54, 61 |
| E2 | 06, 25, 55, 62 |
| I | 01, 06, 45, 52, 54, 56 |
| MN1 | 01, 56 |
| MN2 | 27, 39, 50 |
| MN3 | 07, 08, 12, 42 |
| D7-A1 | 03, 05, 11, 27 |
| D7-A2 | 07, 08, 09, 10, 11, 31 |
| D7-A3 | 19, 20, 21, 22, 23, 24, 25, 26, 59, 62, 63 |
| D7-A4 | 02, 13, 14, 16 |
| D7-A5 | 33, 34, 35, 36, 37, 38, 41 |
| D7-A6 | 20, 39, 40 |
| D7-A7 | 43, 44, 45, 46, 47, 48, 49, 50 |
| D7-A8 | 28, 29, 30, 31, 32, 38, 58 |
| D7-A9 | 52 |
| D7-A10 | 03, 23, 25, 26, 27, 54, 55, 62 |
| D7-A11 | 12, 45, 51, 56 |
| D7-A12 | 57 |
| D7-G1 | 18, 27, 39, 57 |
| D7-G2 | 44 |
| D7-G3 | 07, 31 |
| D7-G4 | 04 |
| D7-R1 | 09 |
| D7-R2 | 15, 40 |
| D7-R3 | 50 |
| D7-R4 | 36, 48, 60 |
| D7-R5 | 20, 21, 23, 26, 59 |
| D7-R6 | 28 |
| D7-R7 | 10, 11, 53 |
| D7-P1 | 34, 41, 42 |
| D7-P2 | 46 |

## Answered

The planner settled all 28 questions on 22 Dec 2026. The rules are in the spec; one line each here.

- **Q1** Contradictions and typed words count on the day they were typed; those of today are taken tonight, dated today (OD1, OD2).
- **Q2** Labels that became final late may differ after missed nights, never with less than 30 active days to notice (OD4).
- **Q3** The first score has the day of the user's commit when that came after the last dream, else the day of the run (NU4).
- **Q4** Looks at code may differ after missed nights (OD4).
- **Q5** What the user did today is taken tonight, after the last ended day; before the first dream commit, all of the user's commits are read (OD1, US1).
- **Q6** Operations are checked against tonight's tree (OD1).
- **Q7** `placedByUser` is the one event that may name an index (NU3, A10).
- **Q8** What the user placed is never moved, hidden or deleted; the note asks (FA5, D3 OPS1).
- **Q9** `cleared` has `at`, is always written, and is compared with the task's `started` (US3).
- **Q10** The second strike gives two events, one under each task's key (PT3).
- **Q11** Only what the task gave since the last `scoreSet` is taken back, as the events say (PT4).
- **Q12** After a contradiction only `passedFirst`, `reviewedClean` or the user saves a memory; part of D7-P1 (a) (FA2).
- **Q13** `stale` takes the place of `deletion`, with 30 days of its own; points still count (ST5).
- **Q14** A look answers when one reference is found or all are gone, and ST5 needs tonight's look (ST2, ST5).
- **Q15** The day of a look is the project's newest active day that has ended (ST2).
- **Q16** `decay` is written also when empty, and its newest line says which day was worked through last (DY4).
- **Q17** A task that ended on or before the day of the first score gives nothing (PT1).
- **Q18** `scoreSet`, `score` and `strike` have `day` (D1 L3), and D2 hands over `unread`.
- **Q19** The blame call is only for a task without a stored cause (D4 R5).
- **Q20** `codeGone` is a `needsYou` word, and the user's own memory is named after 30 days (D10a, FA5).
- **Q21** Children that got a new parent by a delete weren't placed (US1).
- **Q22** The note comes after 2, 4 and 6 tasks, for `missed` too (RP1, RP2).
- **Q23** `author = "user"` is medium, a source without a task counts as its own, no source is medium (RP3). A contradiction on the day of the last typed source counts as after it, as this document read it.
- **Q24** At most 1,250 lines in 250 days, with one project (A12).
- **Q25** Tasks of one day go by the time they ended, then by id (OD1).
- **Q26** An accepted outside rewording also writes `placedByUser` (US2).
- **Q27** After a restore at 50 or more the day costs decay as usual (US2).
- **Q28** An empty index that tonight's operations use stays (NU3).
- **Q29** Accepted, 23 Dec 2026: a memory the user made before a fresh start has the day of the run as its first day (NU4): T-D7-58.
- **O1** What the user did and typed on one day is taken in the order of time (OD1).
- **O2** Words typed before the memory was made count nothing (PT4).
- **O3** Tasks from before the memory's first day write no strike (PT1).
- **O4** After ST6 `from` is the day the words were typed, never before the last ended day (ST6).
- **O5** OD4 names causes found late too.
