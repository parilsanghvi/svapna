# D8 is dreaming helping (recording only): test cases (written from the spec, before any code)

Test agent, 22 Dec 2026. Source: `docs/specs/d8-is-it-helping.md` as it stands after this document's questions and, on 23 Dec, Paril's answer to D8-P1 (b), with [dreams.md](../deep-dives/dreams.md) Q11 and S22, [architecture.md](../architecture.md) section 6, [d1-dream-state.md](d1-dream-state.md) (F7, L, MA3), [d2-task-labels.md](d2-task-labels.md) (W, LA, E), [d3-memory-changes.md](d3-memory-changes.md) (OPS, WR), [d7-scores.md](d7-scores.md) (US, E), [d10a-note-and-undo.md](d10a-note-and-undo.md) (UD, SM), [d12-delete-forever.md](d12-delete-forever.md) (WH2, HO), M3 (PN6, RC), the thinking level (TH12) and the usage meter (P1.2 U1 to U3 and S40, P1.4 L5). No Rust or TypeScript code was read, and nothing was built. Every rate, count and report line below comes from a small reference model of WO1 to WO6, run on the same task strings.

**What must hold for us.** After 8 weeks these records decide whether the response is built. So two things matter more than the rest: nothing the decision needs is missing from the ledger, and no number looks surer than it is. **For the user,** who sees a part of them on the Dreams page (SH3), the second holds even more: counts beside every percentage, and no word that a number proves something.

(Q1) to (Q21) mark a place that a question settled, listed under [Answered](#answered).

## Conventions used by every case

The tags [U], [P], [S], [I], [R], **heavy**, the rules for all cases ($0, clock **FC**, the watchdog, "names of calls are placeholders") and the helpers **HG**, **DSI**, **Restart**, **SEAM-FS**, **SEAM-GATE** and **SNAP** are those of [d1-dream-state-tests.md](d1-dream-state-tests.md), with its cut points `C.*`, `W4.*`, `A.*`. **REC**, the setting **TL** and the short names for records (P, F, J, FJ, D, PD, C, none, A, RB, K, `agent`, `user`) are those of [d2-task-labels-tests.md](d2-task-labels-tests.md). The memory **BASE**, the night **FULLNIGHT**, **NIGHT(n)** and **DREAM(n, decisions)** are those of [d10a-note-and-undo-tests.md](d10a-note-and-undo-tests.md). The lab **TR** follows D1's rule, at `<CARGO_TARGET_TMPDIR>\svapna-lab\d8\<test name>-<n>`.

**More helpers**

- **LED(...)** writes `ledger.jsonl` itself, in D1's line form, from a description of tasks, dreams and user changes. No chat, no memory repo and no model is needed. Every task gets `seen`, `label` and `taskMemory`, and every day with a task its `day`.
- **REPORT** runs the report on a home and gives its output, its errors and its exit code.
- **ASK** calls `dream.report {}` on a daemon with that home and gives its answer.
- **MODEL** is the plain model in the test: exact fractions, no floating point, written from the spec and not from the code.

**Task strings.** One letter is one task, in the order they started. `P×30` means thirty of them.

| Letter | Label | `gate` | `unread` |
|---|---|---|---|
| P, R, C, F | `passedFirst`, `passedAfterRetry`, `corrected`, `failed` | true | false |
| c, n, v | `corrected`, `noSignal`, `reviewedClean` | false | false |
| k | `noSignal` (kept) | true | false |
| u, w | `noSignal` | false, true | true |
| f | `failed` | true | true |
| a, d | `abandoned`, `discarded` | true, false | false |

**The usual setting (SER).** Zone `Asia/Kolkata`. Day 1 is 1 Dec 2026. Five tasks of PA a day, started at 09:00, 10:00, 11:00, 12:00 and 13:00 local. All with the model `gemini-helium`, the system prompt version 6, the thinking level `high`, `logic` 1 and 10 model calls, unless a case says otherwise. `|D|` in a string is a dream that promoted one memory in PA, at 22:40 local of that day; the next task starts the next morning on its commit. `|D user|`, `|D PB|` and `|D none|` promoted in the user scope, in PB, or nothing. `|U|` is a change by the user to a memory of PA, half an hour before the next task. All labels come in one last run, unless a case is about when they come.

**Checked at the end of every case**

- **QUIET**: every title, body, path, branch, chat text and model name in the fixtures holds a marker. No ledger line, report line, answer of ASK or diagnostics line holds one.
- **ONCE**: each key is on one ledger line.
- **COUNTED**: every percentage in a report or in an answer of ASK stands beside its two counts.

**Shapes used**

These are the exact forms, and part of the spec (SH1).

- **`taskMemory`**, key `taskMemory:<task>`, in the same append as `label:<task>` and after it. `started` is the task's `startedAt`, RFC 3339 UTC.

  ```
  {"kind":"taskMemory","project":"<PA>","task":"<TK1>","started":"2026-12-14T08:40:00Z","gate":true,"unread":false,"dream":"<R0>","shown":["rtpf0001","cnvx0001"],"opened":["cnvx0001","tests001"],"declared":["tests001"],"modelCalls":14,"model":"6a5ec930","prompt":6,"thinking":"high"}
  ```

  | Field | Value |
  |---|---|
  | `gate` | a layer 3 or 4 check ran in a gate run that passed or failed (Q6) |
  | `unread` | D2 W5's condition holds and the label is none of `corrected`, `abandoned`, `discarded` (Q5) |
  | `dream` | a run id; null when that memory has no dream in it yet; the word `unknown` when it can't be told (Q1) |
  | `shown` | `shown.user`, then `shown.project`, each id once |
  | `opened`, `declared` | the ids of RC2's lists, in their order; `[]` for a task with no `finished` record |
  | `modelCalls` | a whole number, or null (Q9) |
  | `model` | the first 8 hex characters of SHA-256 over the id's UTF-8 bytes. `gemini-helium` is `6a5ec930`, `gemini-hydrogen` is `9eb90f39` |
  | `prompt` | the start record's `systemPromptVersion`, a whole number (Q16) |
  | `thinking` | the start record's `thinkingLevel` (TH12), or null when the model has none |

- **`dreamed`**, key `dreamed:<run>`, in the append of the run's own commit. Its `at` is the line's `at` (D1 L1, L7), not a second field. A list with no id and a scope with no list are left out. Scopes and ids are in byte order (Q12).

  ```
  {"kind":"dreamed","model":"6a5ec930","logic":1,"scopes":{"<PA>":{"promoted":["pnpm0001"],"benched":["cmmt0001","psh00001"],"hidden":["ptrz0001"],"moved":["kdgt0001","rtpf0001"],"deleted":["fade0001"]}}}
  ```

  The seven lists, in this order: `promoted`, `benched`, `hidden`, `returned`, `moved`, `indexed`, `deleted`.
- **`userChanged`** (Q2), key `userChanged:<commit>`: `{"kind":"userChanged","time":"<commit time, UTC>","scopes":["<PA>"]}`. A scope is a project id or `user`.
- **`seen`** (D2 E, Q3): `{"kind":"seen","project":"<PA>","task":"<TK1>","started":"2026-12-14T08:40:00Z","ended":"2026-12-14"}`.
- **The answer of `dream.report`** has the shape in [d10a-note-and-undo-tests.md](d10a-note-and-undo-tests.md), "Shapes used". It stands only there.
- **The report** is UTF-8 text with LF ends, on standard output. Project ids, run ids and times only, no name and no clock time of the run. It has these blocks, with an empty line between them:

  | Block | Lines |
  |---|---|
  | first | `dreams that changed memory: <n>, that promoted something: <n>; tasks with a final label: <n>` |
  | one for each project, by id | `project <id>`, then WO1's two rates over all its tasks |
  | one for each dream that promoted something and each project it touched, oldest first | `dream <run> <at> project <id>`, then the two windows |
  | last | `in all`, then the sums |

  | Line | Form |
  |---|---|
  | a rate over all tasks | `passed the first time: 56 of 75 (75%)`, or `too few to tell (12 tasks)`, or `no tests to compare` |
  | a full window | `before 24 of 30 (80%), after 11 of 20 (55%), drop 25.0, would have fired`; without the last part under 25 |
  | below it | `model calls: 11.5 before (30 tasks), 14.5 after (20 tasks)`, and `its memories: in 9 of 9 tasks that went wrong, in 2 of 11 others` (Q10) |
  | a window that isn't full | `not full: before 30 of 30, after 19 of 20`, and `, 1 without a final label` when it waits for one |
  | a window cut short | `cut short at 12 of 20 by another dream`; the others are `another model`, `another system prompt`, `another thinking level`, `new logic`, `the user` |
  | sums | `<rate>: <n> full, <n> cut short (<reason> <n>, ...), <n> not full`, and `a drop of 25 points: after a dream <n> of <m>, after a day without a promotion <n> of <m>` |

  Percentages are whole, a half goes up. A drop has one decimal; a minus means it got better. The decision uses the exact fractions, never the rounded numbers. In the last line, *m* counts pairs of a dream and a project with at least one full window, and the days that count by WO4 (Q11).

**Which days count (WO4).** For each project, day by day from the oldest `day` event. The split is the end of the local day in the PC's zone when the report runs. A day counts when at least one rate has a full window there with no promotion between its first and its last task. The next day looked at is the first one that ends after the 20th task of the last, the later of the two when both rates counted (Q17). A day fires once, for either rate.

---

## What is recorded for a task (RE1, RE3)

**T-D8-01 The two events, byte for byte**
- Verifies: RE1, RE2, D8-A7, D8-R1
- Tag: [U].
- Setup: (a) TL. TK1 started 2026-12-14T08:40:00Z on the commit of the run R0, was shown ROOTP and IDX, opened IDX and TESTS, declared TESTS, and made 14 model calls. One night at NOW. (b) FULLNIGHT on NIGHT(3).
- Expect: (a) `seen` as shown, and two lines in one append, `label` first:

  ```
  {"v":1,"key":"label:<TK1>","at":"2026-12-17T22:00:00Z","by":"<run>","event":{"kind":"label","project":"<PA>","chat":"<CH1>","task":"<TK1>","label":"passedFirst","ended":"2026-12-14","failedRuns":0,"weakened":false,"failedCommands":0}}
  {"v":1,"key":"taskMemory:<TK1>","at":"2026-12-17T22:00:00Z","by":"<run>","event":{ the example under "Shapes used" }}
  ```

  (b) one line with the key `dreamed:<run>`, `at` `2026-12-25T17:10:00Z` and the example of "Shapes used" as its event. The fields are exactly those shown, in that order, and nothing more. No commit id is in either.

**T-D8-02 Each label has its record, with `gate` and `unread`**
- Verifies: RE1, WO1, D8-A1
- Tag: [U], no git but for row q.
- Steps: REC makes each row, one night gives the label. Expect the values of the table.

  | Row | Records | Label | `gate` | `unread` |
  |---|---|---|---|---|
  | a | `agent`, P, A | `passedFirst` | true | false |
  | b | `agent`, F P, A | `passedAfterRetry` | true | false |
  | c | `agent`, P, A, and the user's words against it | `corrected` | true | false |
  | d | `agent`, none, A, and the user's words against it | `corrected` | false | false |
  | e | `user`, F | `failed` | true | false |
  | f | `user`, FJ, a project with only criteria | `failed` | false (Q6) | false |
  | g | `agent`, none, A | `noSignal` | false | false |
  | h | `agent`, P, K | `noSignal` | true | false |
  | i | `agent`, none, RB(approve) | `reviewedClean` | false | false |
  | j | `agent`, D, A; and `agent`, J, A | `noSignal` | false | false |
  | k | `agent`, PD, A | `passedFirst` | true | false |
  | l | `agent`, F D, A | `noSignal` | true | false |
  | m | `user`, C | `noSignal` | false | false |
  | n | as a, the chat deleted before the label was final | `noSignal` | true | true |
  | o | as a, D4 skipped a part with a message of the window | `noSignal` | true | true |
  | p | as a, the own chat can't be read for 14 more days | `noSignal` | true | true |
  | q | as a, corrected by git, then the chat deleted | `corrected` | true | false |
  | r | as g, the chat deleted before the label was final | `noSignal` | false | true (Q5) |
  | s | as e, the chat deleted before the label was final | `failed` | true | true (Q5) |
  | t | abandoned with F; discarded; ended with its chat | `abandoned`, `discarded`, `abandoned` | true, false, false | false |

- Expect also: a task whose label is left out of the build (D2 E1) has no `taskMemory` either, and gets both the next night. An onboarding task, a Phase 1 task and an open task have neither. A second run adds nothing.

**T-D8-03 Which dream a task started on**
- Verifies: RE1, RE3, D8-A3
- Tag: [U].
- Setup: runs R1, R2, R3 in this order. R1 promoted, R2 only added evidence, R3 committed nothing.

  | Row | The task's start record names | `dream` |
  |---|---|---|
  | a | a commit from before R1 | null |
  | b | R1's commit | R1 |
  | c | a user edit on top of R1 | R1 |
  | d | R2's commit: it changed memory too | R2 |
  | e | the newest commit, after R3 | R2 |
  | f | an acknowledge that kept R1's commit | R1 |
  | g | memory was on hold; the last trusted commit is R1's | R1 |
  | h | the undo of R1 | R1: the run is still in that memory's line |
  | i | an outside commit with a forged `Svapna-Dream-Run` in its message | R1: as D1 MA3, it isn't believed |
  | j | R1's commit, and the task ended after R2's | R1 |
  | k | the task opened 5 minutes before R1's commit and ended after it, on the old memory | null |
  | l | the clock was set back a day, so `started` is before R1's `at`; the commit is R1's | R1 |
  | m | no commit: memory `unavailable` or `notReady` at the start | `unknown` (Q1) |
  | n | a commit that can't be read any more, since memory was started fresh | `unknown` (Q1) |
  | o | a commit of the fresh memory, before its first dream | `unknown` (Q1) |
  | p | no `memory` field: a task from before memory existed | null |
  | q | an old commit id after a "Delete forever" | R1, found through D12's map |

- Expect also: the value comes from the memory's own line alone. With `ledger.jsonl` emptied of `dreamed` lines, a to l give the same. Row o needs the ledger, to know that there was a dream before.

**T-D8-04 What the task saw of memory**
- Verifies: RE1, D8-R1, D8-A7
- Tag: [U], no git. Expect the values of the table.

  | Row | The task's records | Event |
  |---|---|---|
  | a | user slot ROOTP, project slot IDX and OWN | `shown` in that order |
  | b | the same memory in both slots' lists | once |
  | c | opened the same memory twice; one that failed to open; one only listed in another's output | `opened` has the first only |
  | d | declared two, one refused, one with a note | `declared` has the two, no note |
  | e | abandoned with Close task, after opening one | `opened` has it |
  | f | discarded, or ended with its chat, after opening one | `shown` as recorded, `opened` and `declared` `[]` |
  | g | the opened memory was deleted before the label | its id stays |
  | h | nothing shown, opened or declared | three empty lists |
  | i | 40 shown and 300 opened | all of them; the line stays under D1's 256 KiB |

**T-D8-05 Model calls, and what else moves the rates**
- Verifies: RE1, WO5
- Tag: [U], no git.

  | Row | The meter and the task | `modelCalls` |
  |---|---|---|
  | a | 14 rows of role `wake` with the task as owner, each `calls` 1 | 14 |
  | b | a, with 3 `judgeLight` and 2 `completionJudge` rows of the same task | 14 (Q9) |
  | c | 9 rows in `2026-11.jsonl` and 5 in `2026-12.jsonl` | 14 |
  | d | a, one row with `attempts` 3 and unknown tokens | 14 |
  | e | a, and 6 rows of another task of the same chat | 14 |
  | f | a, the chat deleted 31 days ago with its label already final | 14: the line was written before |
  | g | a, the chat deleted before the label was final | 14: meter rows stay |
  | h | no row for the task, and every month's file can be read | 0 |
  | i | one month's file of the task's time is locked, damaged in the middle or newer | null |
  | j | that file has a torn last line | the whole rows only |

- Expect also: `model` is `6a5ec930` for a task opened with `gemini-helium`, `9eb90f39` with `gemini-hydrogen`. `prompt` is 6 or 7, also when svapna was updated between the start and the label (Q14, Q16). `thinking` is `high`, `low`, or null for a model with no levels or a record from before TH12. A task the user goes on with under another model, prompt or level keeps the three of its start record (Q9). Null never stops the label.

## What is recorded for a dream (RE2)

**T-D8-06 Each operation has its list**
- Verifies: RE2
- Tag: [U].
- Steps: one night for each row, on BASE. Expect the values of the table.

  | Row | The night | Lists, in PA unless said |
  |---|---|---|
  | a | promotes a convention; IDX is there | `promoted` |
  | b | promotes the first pointer of PB | PB: `promoted`, and `indexed` with the new index |
  | c | promotes into a full index, so "More project conventions" is made | `promoted`, `indexed` |
  | d | promotes a preference that takes ROOTP's place in the root (D3 PL7) | `promoted`, and `moved` with ROOTP |
  | e | benches a new memory, `held` or not | `benched` |
  | f | hides PTR as stale; PTR has a child that moves up | `hidden` with PTR, `moved` with the child (Q12) |
  | g | brings PTR back, since its file is there again | `returned` |
  | h | demotes ROOTP | `moved` |
  | i | deletes a live memory (`faded`) | `deleted` |
  | j | deletes from the bench, whatever the reason | `deleted` |
  | k | removes an index of its own that is empty | `deleted` |
  | l | promotes a user memory; its project copy leaves PA's root | `user`: `promoted`; PA: `moved` |
  | m | only adds evidence | the event is there, with `"scopes":{}` |
  | n | a promotion waits for room (D3 PL8), and nothing else changes in memory | no event |
  | o | changes scores, watermarks and candidates only | no event |

- Expect also: every id is in one list only. For 200 random nights [P], the lists equal what a plain comparison of the trees before and after the commit gives, by the test. `model` is the validator's, also when the skeptic ran on another. `logic` is a number, equal to the `dreamLogic` of the files written that night.

**T-D8-07 Only what was really committed, and once**
- Verifies: RE2
- Tag: [I], rows a to e [U].
- Setup: FULLNIGHT.

  | Row | What happens | Event |
  |---|---|---|
  | a | the user edits PTR while the dream runs, so it is left out (D3 WR6) | no `hidden` |
  | b | the checker refuses HOLD (D3 WR7) | `benched` has only WAIT |
  | c | the checker names no operation, so the night has no memory change | none |
  | d | the run ends `empty`, or is `cancelled` | none |
  | e | memory on hold tonight, committed the next night | one, with the `at` of the commit's `result.json` |
  | f | cut at `C.res`, `W4.8` to `W4.13`, `A.led-half`, `A.led`, `A.app`; restart, `recover()` twice | up to `W4.10` none, and one after the next commit; from `W4.11` one |
  | g | the commit was made, the run was reopened as `unclear` (D1 X3) and built again | one, with the same lists as without the cut (Q12) |

- Expect: in every row the event equals the trees' difference, and a run with a commit in memory's line has exactly one.

**T-D8-08 "Undo last night" needs nothing else**
- Verifies: RE2
- Tag: [I].
- Setup: FULLNIGHT on NIGHT(3), then a night that only added evidence. The test deletes `note.json`, the traces, the snapshot, and every candidate file.
- Expect: `dream.undoPreview` is the same as with them (T-D10a-30): `goes` NEW, WAIT, HOLD; `back` FADE; `stays` PTR, ROOTP, KID. Each row of D10a UD2 has its source:

  | UD2 row | From |
  |---|---|
  | promoted; benched | `promoted`; `benched` |
  | made an index that is now empty | `indexed`, and tonight's tree |
  | deleted a live one; deleted one from the bench | `deleted`, and where the file was in the commit's parent |
  | moved; hidden | `moved`; `hidden` |
  | which night is the newest that counts, and its day | the lists, and the line's `at` |

- Rows: the night also gave another stale memory back (`returned`): it stays, and is listed (UD2; its `why` is Q19). The night removed an empty index of its own (`deleted`, kind `index` in the parent's tree): it comes back with no score. A later night that only gave PTR back doesn't block the undo of the night before (Q12).

**T-D8-09 What the user changed in between**
- Verifies: RE4, WO3
- Tag: [I].
- Setup: R1 on NIGHT(3). The next day the act of each row, then NIGHT(4).

  | Row | Act | Events of NIGHT(4) |
  |---|---|---|
  | a | edits, moves, pins or restores a memory of PA | one, `["<PA>"]` |
  | b | deletes one; says "This is wrong"; writes a new one | one each, `["<PA>"]` |
  | c | edits a user memory | one, `["user"]` |
  | d | accepts an outside change in PA and PB | one, both ids in byte order |
  | e | undoes last night | one, `["<PA>"]` |
  | f | deletes a chat with a live memory of PA ticked | one, `["<PA>"]` (Q18) |
  | g | deletes a chat, and a memory only loses evidence | none: no task sees evidence |
  | h | taps Accept, puts back an outside change, changes a setting | none |
  | i | two edits | two |

- Expect: `time` is the commit's own time, not the night's. A second run adds nothing. A home where only the user changed memory gets its event too. Without this event, no line in the ledger names the project and the moment for a, b, c, d and f.

**T-D8-10 No text, and nothing malformed**
- Verifies: RE1, RE2, RE4, RE5, D8-A7
- Tag: [P] + [U], no git.
- Steps: [P] 300 random nights with a marker in every title, summary, body, note, path, branch, chat text and model name. Then, one bad event in a good list, through D1's `commit`: `model` of 7 or 9 characters, in capitals, or `gemini-helium`; `modelCalls` of -1, 1.5 or `"14"`; `dream` of `none`; `started` without a zone; `gate` missing; an extra field `title`; an id in `shown` that isn't a memory id; `prompt` of `"6"`; `thinking` with a space or longer than 32 characters; `logic` of `"1"`; `userChanged` with no scope or a `time` without a zone; `seen` without `started`; an unknown list; a scope that is no project id and not `user`; a key over another task or run.
- Expect: no marker in the ledger or in diagnostics. Each bad event gives `invalidChange`, and SNAP of `dreams\` is unchanged. The same event found in the file is `damaged` (D1 L7).

## The numbers (WO)

**T-D8-11 Two rates**
- Verifies: WO1, D8-A1, D8-R2, MN2
- Tag: [U], no git.

  | Row | Tasks | Passed the first time | Not corrected |
  |---|---|---|---|
  | a | `PPPPPPPRCF` | 7 of 10 | 9 of 10 |
  | b | `PPRRCCFFkkaad` | 2 of 8 | 8 of 10 |
  | c | `nnnnnnnnnc`: no tests, at `auto` | none counts | 9 of 10, 90% |
  | d | `vvvvc` | none counts | 4 of 5 |
  | e | `PPu`, and `PPw` | 2 of 2 | 2 of 2 |
  | f | `PPCCfk`: the failed task's chat was deleted | 2 of 4 | 3 of 5 |
  | f2 | `PPCCFk`: the same with its chat | 2 of 5 | 4 of 6 |
  | g | `nnnnnPPPPR` | 4 of 5 | 10 of 10 |
  | h | `kkaadw` | none counts | 2 of 2 |
  | i | `aadu`, and no task at all | none counts | none counts |

- Expect also: both rates fall, or stay, when any one good task is turned into a corrected one. `weakened` changes neither. A rate over no task is never 0%, 100% or an error.

**T-D8-12 When a window is full**
- Verifies: WO2, RE5, D8-A2, D8-G1
- Tag: [U], no git.

  | Row | Tasks of PA | First rate |
  |---|---|---|
  | a | `P×30 \|D\| P×19` | `not full: before 30 of 30, after 19 of 20` |
  | b | `P×30 \|D\| P×20` | `before 30 of 30 (100%), after 20 of 20 (100%), drop 0.0` |
  | c | `P×30 \|D\| P×20 F` | as b: the 21st doesn't count |
  | d | `P×29 \|D\| P×20` | `not full: before 29 of 30, after 20 of 20` (Q8) |
  | e | `F P×30 \|D\| P×20` | as b: the 31st before doesn't count |
  | f | `P×30 \|D\| P×21`; the 5th after has ended and has no label | `not full: before 30 of 30, after 20 of 20, 1 without a final label` |
  | g | `P×30 \|D\| P×20`, the same | `not full: before 30 of 30, after 19 of 20, 1 without a final label` |
  | h | `P×30 \|D\| P×21`; the 21st has no label | as b |
  | i | `P×31 \|D\| P×20`; the 3rd before has no label | `not full: before 30 of 30, after 20 of 20, 1 without a final label` |
  | j | `P×30 aadd \|D\| (Pn)×20` | as b: `a`, `d` and `n` take no place |
  | k | `(Pn)×20 \|D\| (Pn)×12` | `not full: before 20 of 30, after 12 of 20`; the second rate is full: 30 of 30 and 20 of 20 |

- Expect also: in a to i the second rate has the same line. Two tasks that started in the same second are ordered by id. The tasks count in the order they started, also when their labels came in another order.

**T-D8-13 Which tasks lie after a dream, and in which projects**
- Verifies: WO2, RE3, D8-A2, D8-A3
- Tag: [U], no git. PA `P×30`, a dream, `P×20`; PB `n×30` and `n×20` at the same times.

  | Row | The dream, or the change to the setting | Expect |
  |---|---|---|
  | a | promoted in PA | one window block, for PA |
  | b | promoted a user memory | one for PA, one for PB. PB's first rate is `no tests to compare`, its second 30 of 30 and 20 of 20 |
  | c | promoted in PA; benched, moved and deleted in PB | one, for PA |
  | d | only benched, hid, moved, deleted or added evidence | none; it counts in the first line's first number |
  | e | a; the 30th task before is `F`, started before the commit and ended after it | `before 29 of 30 (97%), after 20 of 20 (100%), drop -3.3` |
  | f | a; the first task after has a `started` one hour before the dream's `at`, as after a clock change | it still counts as after |
  | g | `P×30 \|D\| P×10 F×5 P×10`, the five F with `dream` `unknown` | `before 30 of 30 (100%), after 20 of 20 (100%), drop 0.0` (Q1) |
  | h | a, and the promoted memory was deleted forever since: the event has no id in `promoted`, and `forgotten` names that list (D12 HO6) | as a, with the same rates, in REPORT and in ASK |

- Control for g: with null in place of `unknown` the five fall into the window before, which then reads 25 of 30 and a drop of -16.7. That is why null isn't enough.

**T-D8-14 Cut short, and by what**
- Verifies: WO3, WO2, RE4, D8-A2
- Tag: [U], no git. Each row starts with `P×30 |D|`. The line is the first dream's.

  | Row | Then | Line, both rates |
  |---|---|---|
  | a | `P×12 \|D\| P×20` | `cut short at 12 of 20 by another dream`; the second dream's window is full |
  | b | `P×19 \|D\| P×20` | `cut short at 19 of 20 by another dream` |
  | c | `P×20 \|D\| P×20` | full: it was not cut before it was full |
  | d | `P×12 \|D user\| P×8` | `cut short at 12 of 20 by another dream` |
  | e | `P×12 \|D PB\| P×8`; and `P×12 \|D none\| P×8` | full |
  | f | e's second row, that dream with `logic` 2 | `cut short at 12 of 20 by new logic` |
  | g | a, the second dream with `logic` 2 | `another dream`: at the same moment the spec's order decides |
  | h | `P×7`, then `P×13` with `gemini-hydrogen` | `cut short at 7 of 20 by another model` |
  | h2 | `P×7`, then `P×13` with system prompt version 7 | `cut short at 7 of 20 by another system prompt` |
  | h3 | `P×7`, then `P×13` with the level `low`, or with null | `cut short at 7 of 20 by another thinking level` |
  | h4 | `P×7`, then `P×13` with all three changed | `cut short at 7 of 20 by another model` |
  | h5 | `P×20`, then `P×5` with the level `low` | full |
  | i | `P×20`, all with `gemini-hydrogen` | `cut short at 0 of 20 by another model` (Q7) |
  | j | `P×9 \|U\| P×11`; the same with a change in the user scope | `cut short at 9 of 20 by the user` |
  | k | j with a change in PB | full |
  | l | `P×9 \|U\| P×3 \|D\| P×8` | `cut short at 9 of 20 by the user`: the first cause counts |
  | m | `P×20 \|U\| P×5` | full |
  | n | `(Pn)×6 \|D\| P×8` | first rate `cut short at 6 of 20 by another dream`, second `cut short at 12 of 20 by another dream` |

- Expect also: a cut window shows no rate, no drop and never "would have fired" (Q7). A task that started before the cut and has no label yet keeps the window at `not full` until it has one. A model, prompt or level that changed inside the 30 before isn't noticed (Q7). In all: each reason with its number, in the order of WO3.

**T-D8-15 Looked at once**
- Verifies: WO2, WO4, RE5, D8-A2
- Tag: [U], no git. PA `P×30 |D| F P P P R P×16`. The fifth after is the `R`. The first rate is asked for.

  | Row | The fifth task | Line |
  |---|---|---|
  | a | ended, no label yet | `not full: before 30 of 30, after 20 of 20, 1 without a final label` |
  | b | its label comes 3 nights later | `before 30 of 30 (100%), after 18 of 20 (90%), drop 10.0` |
  | c | still open when the 20 others have their labels | `before 30 of 30 (100%), after 19 of 20 (95%), drop 5.0` (Q4) |
  | d | c, and it ends and gets its label a week later | as c, to the byte: a window that was full stays as it was (Q4) |
  | e | a, and up to 30 days later still no label | as a |
  | f | a, and more than 30 days later still no label, since its records are gone | as c (Q3) |

- Expect also: the days are counted from the `seen` line's `at` to the `at` of the newest ledger line. An old chat of PA that stays open for ever keeps no window from filling.

**T-D8-16 Exactly 25 points**
- Verifies: WO4, D8-A4, D8-G1
- Tag: [U] + [P], no git. Good tasks before, of 30, and after, of 20.

  | Row | Before, after | Line |
  |---|---|---|
  | a | 24, 11 | `before 24 of 30 (80%), after 11 of 20 (55%), drop 25.0, would have fired` |
  | b | 24, 12 | `before 24 of 30 (80%), after 12 of 20 (60%), drop 20.0` |
  | c | 25, 12, the nearest below | `before 25 of 30 (83%), after 12 of 20 (60%), drop 23.3` |
  | d | 21, 9 | `before 21 of 30 (70%), after 9 of 20 (45%), drop 25.0, would have fired` |
  | e | 9, 1; 12, 3; 15, 5; 18, 7; 27, 13; 30, 15 | 25.0 and fired, each |
  | f | 20, 20 | `before 20 of 30 (67%), after 20 of 20 (100%), drop -33.3` |
  | g | first rate 30, 20; second rate `n×30`, then `c×5 n×15`, in a project with no tests | second rate: `before 30 of 30 (100%), after 15 of 20 (75%), drop 25.0, would have fired` |
  | h | g with `c×4 n×16` | `before 30 of 30 (100%), after 16 of 20 (80%), drop 20.0` |

- Row d is the trap: in floating point 21/30 − 9/20 is 0.24999999999999994. [P] All 651 pairs: it fires exactly when 2 × before − 3 × after is 15 or more.
- Expect also: when both rates fall by 25 the dream counts once in the last line.

**T-D8-17 The same look at days without a promotion**
- Verifies: WO4, D8-A4, D8-R3
- Tag: [U], no git. All rows start with `P×30`, so 6 Dec is the first day with 30 tasks before it.

  | Row | Then | Days that count, first rate | Last line, after a day |
  |---|---|---|---|
  | a | `R×5 P×45`, no dream | 6 Dec: 30 of 30, 15 of 20, drop 25.0, fires. 10 Dec: 25 of 30, 20 of 20, drop -16.7 | 1 of 2 |
  | b | `R×5 P×25`, no dream | 6 Dec only: after 10 Dec there are 10 tasks | 1 of 1 |
  | c | `\|D\| (PPPR)×5 P×10 R×10 P×45` | 12 Dec: 25 of 30, 10 of 20, drop 33.3, fires. 16 Dec: 20 of 30, 20 of 20, drop -33.3 | 1 of 2 |
  | d | c with `\|D user\|` | as c | 1 of 2 |
  | e | c with `\|D none\|`, or with `\|D PB\|` | 6 Dec: 30 of 30, 15 of 20, drop 25.0, fires. 10 Dec: 25 of 30, 10 of 20, drop 33.3, fires. 14 Dec: 17 of 30, 20 of 20, drop -43.3. 18 Dec: 20 of 30, 20 of 20, drop -33.3 | 2 of 4 |
  | f | `n×50`: the first rate never has 20 after | 6 and 10 Dec, by the second rate | 0 of 2 |

- In c and d the dream of 6 Dec has its own window, 30 of 30 and 15 of 20, drop 25.0: `after a dream 1 of 1`. In e there is `after a dream 0 of 0` for PA. In c 6 to 11 Dec don't count: a promotion lies in one of their windows. So the dream's own harm isn't counted as chance.
- Why the days stand 20 tasks apart: in a the days 7 and 8 Dec have a full window too, but share their tasks after with 6 Dec (Q11).
- Expect also: no task is among the tasks after of two days of a project. A dream that ran at 00:30 local on 7 Dec lies in the windows of 6 Dec, which doesn't count. A calendar day with no `day` event is never looked at. A day whose window is cut by the user, a new logic, model, prompt or level doesn't count. The days are shown in the sums only, never as a block of their own.

**T-D8-18 Model calls**
- Verifies: WO5, MN1
- Tag: [U], no git.

  | Calls of the tasks in a window | Median, tasks |
  |---|---|
  | 3, 1, 2 | 2, 3 tasks |
  | 4, 1, 3, 2 | 2.5, 4 tasks |
  | null, 7, 9 | 8, 2 tasks |
  | 0, 0, 5 | 0, 3 tasks |
  | all null | `unknown`, 0 tasks |

- Expect: one line below each full window, over that window's own tasks. A rise from 10 to 100 calls with equal rates doesn't fire and adds nothing to the last line. A window that isn't full or was cut has no such line.

**T-D8-19 Was the dream's memory there when it went wrong**
- Verifies: WO6, DEC, RE1, RE2
- Tag: [U], no git.
- Setup: `P×30 |D|`, the dream promoted `pnpm0001` in PA, benched `cmmt0001` and moved `rtpf0001`. After it 20 tasks: `PRPRC PPRRP RPCPR PPRPP`.

  | Row | Which tasks had what | First rate | Second rate |
  |---|---|---|---|
  | a | `pnpm0001` shown in 1, 2, 4, 5, 8, 9, 11, 13, 15, 16 and 18 | in 9 of 9 that went wrong, in 2 of 11 others | in 2 of 2, in 9 of 18 |
  | b | the same, but opened only, or declared only | the same | the same |
  | c | the same tasks had `cmmt0001` or `rtpf0001` instead | in 0 of 9, in 0 of 11 | in 0 of 2, in 0 of 18 |
  | d | the dream promoted a user memory, and a is about that one | as a | as a |
  | e | a task has it shown, opened and declared | counted once | counted once |

- Expect also: "went wrong" is every task that counts for the rate and isn't good in it. The lines are the same after `pnpm0001` was deleted.

**T-D8-20 Any ledger, against the plain model**
- Verifies: WO1, WO2, WO3, WO4, WO5, WO6, SH2, MN2
- Tag: [P].
- Steps: 500 random ledgers in CI, 3,000 in the daily run (**heavy**): 1 to 4 projects, 0 to 300 tasks, every letter, 0 to 40 dreams of every kind, user changes, two models, prompts, thinking levels and versions of the logic, labels that come late or never, tasks left open, `unknown`.
- Expect: REPORT equals MODEL's text byte for byte. No line has a rate without its counts. Adding a run at the end never changes a dream's window that was full or cut (Q4). No two days that count share a task after. Turning the order of lines within one run around changes nothing.

## Who sees it (SH)

**T-D8-21 The whole report**
- Verifies: SH1, SH2, WO1, WO2, WO4, WO5, WO6, D8-A5
- Tag: [U], no git.
- Setup: PA, five tasks a day. Days 1 to 10 `PPPPR` each; R1 promotes `pnpm0001` in PA; days 11 to 14 the 20 tasks of T-D8-19 a; R2 promotes a user memory; day 15 `PPPPP`. The n-th task of PA makes 10 + (n mod 4) calls, on days 11 to 14 it makes 13 + (n mod 4). PB, no tests: one task a day at 20:00 on days 1 to 12, `nnnnncnnnnnn`, 4 calls each.
- Expect, exactly:

  ```
  dreams that changed memory: 2, that promoted something: 2; tasks with a final label: 87

  project <PA>
    passed the first time: 56 of 75 (75%)
    not corrected: 73 of 75 (97%)

  project <PB>
    passed the first time: no tests to compare
    not corrected: too few to tell (12 tasks)

  dream <R1> 2026-12-10T17:10:00Z project <PA>
    passed the first time: before 24 of 30 (80%), after 11 of 20 (55%), drop 25.0, would have fired
      model calls: 11.5 before (30 tasks), 14.5 after (20 tasks)
      its memories: in 9 of 9 tasks that went wrong, in 2 of 11 others
    not corrected: before 30 of 30 (100%), after 18 of 20 (90%), drop 10.0
      model calls: 11.5 before (30 tasks), 14.5 after (20 tasks)
      its memories: in 2 of 2 tasks that went wrong, in 9 of 18 others

  dream <R2> 2026-12-14T17:10:00Z project <PA>
    passed the first time: not full: before 30 of 30, after 5 of 20
    not corrected: not full: before 30 of 30, after 5 of 20

  dream <R2> 2026-12-14T17:10:00Z project <PB>
    passed the first time: no tests to compare
    not corrected: not full: before 12 of 30, after 0 of 20

  in all
    passed the first time: 1 full, 0 cut short, 1 not full
    not corrected: 1 full, 0 cut short, 2 not full
    a drop of 25 points: after a dream 1 of 1, after a day without a promotion 0 of 1
  ```

- The one day without a promotion that counts is 6 Dec for PA: 24 of 30, then 16 of 20. PB's tasks after R2 are none, so 12 stand before it.

**T-D8-22 Too few, and nothing to compare**
- Verifies: SH2, WO1, MN2
- Tag: [U], no git. The project's block.

  | Row | Tasks | First rate | Second rate |
  |---|---|---|---|
  | a | `P×19 F` | `19 of 20 (95%)` | `20 of 20 (100%)` |
  | b | `P×18 F` | `too few to tell (19 tasks)` | the same |
  | c | `n×19 c` | `no tests to compare` | `19 of 20 (95%)` |
  | d | `n×19 c P` | `too few to tell (1 tasks)` | `20 of 21 (95%)` |
  | e | `n×10 k` | `too few to tell (0 tasks)`: a gate is there | `too few to tell (11 tasks)` |
  | f | `aaddd` | `too few to tell (0 tasks)` | `too few to tell (0 tasks)` |

- Expect also: an empty home, and one with no `dreams\`, give the first line with three zeros, no project, and the sums with zeros. In a project with no tests a dream's first rate says `no tests to compare`, and counts in none of the sums. A window of 20 to 29 tasks before never shows a rate (Q8).

**T-D8-23 It only reads**
- Verifies: SH1, D8-A5
- Tag: [I].
- Setup: the home of T-D8-21.

  | Row | The home | Expect |
  |---|---|---|
  | a | as it is, twice | the same bytes, exit code 0 |
  | b | no snapshot; one that doesn't fit | the same bytes; no snapshot is made or repaired (Q13) |
  | c | a torn last line in the ledger | the report without that line; no `.torn` file |
  | d | a run in doubt, with `result.json` | the ledger as it stands; the run isn't finished or reopened (Q13) |
  | e | the daemon runs, and a dream commits meanwhile | the state before or after that append, never half a run |
  | f | the home is read only | as a |
  | g | a bad line in the middle; a line of `"v":2`; a linked `ledger.jsonl` | no report, one line of error with D1's reason and the file, exit code 1 |
  | h | the clock a year later, another folder name, another order of projects in `projects\` | the same bytes |

- Expect: SNAP of the whole home is unchanged in every row, access times aside. SEAM-FS shows no open for writing. No process, no network.

**T-D8-24 The program is ours, and nothing acts on the numbers**
- Verifies: SH1, SH3, MN1, D8-P1, D8-G1
- Tag: [S] + [R].
- Expect: the report is an example of `svapna-dream`: the program is in no shipped file. The code that works out WO1 to WO6 stands once: the program and `dream.report` both call it, and nothing else does. `taskMemory` and `userChanged` are read by that code only, but for the day a memory was last used, which the Memory page shows from `taskMemory` (D10a Q33); `dreamed` by it, D10a's undo and what the page shows of one night (D10a SM1). D3, D5, D6 and D7 read neither, and nothing they decide changes when all these lines are taken out of the ledger [U]. 30, 20 and 25 stand once, in one file. The code has no dependency on a provider, and no node is benched, moved or scored by it.

**T-D8-25 Eight weeks, and then every chat is deleted**
- Verifies: DEC, RE1, RE2, RE3, RE4, RE5, WO2, WO3, WO4, WO6, D8-A6, D8-G2, D8-R1
- Tag: [I], **heavy**; the same ledger through LED as [U] in CI.
- Setup: 56 days from 1 Dec 2026 to 25 Jan 2027, five tasks of PA a day, `PPPPR`. Dreams promote on the nights of days 10, 11, 12, 14, 20, 30 and 40. After day 30 the 20 tasks are those of T-D8-19 a, with 12 calls each. On day 44 the user edits a memory before the first task. A run every night until all labels are final, with real D2 and D3 code and fixed decisions.
- Steps: REPORT. Then the user deletes every chat. REPORT. 31 days later the daemon starts, so all task records are gone (P1.2 S41), and a night runs. REPORT.
- Expect: three times the same bytes, and in them:

  ```
  in all
    passed the first time: 3 full, 4 cut short (another dream 3, the user 1), 0 not full
    not corrected: 3 full, 4 cut short (another dream 3, the user 1), 0 not full
    a drop of 25 points: after a dream 1 of 3, after a day without a promotion 0 of 5
  ```

- The five days that count are 6 Dec, 26 Dec, 5 Jan, 15 Jan and 19 Jan.
- In the block of day 30 `its memories` reads `in 9 of 9 tasks that went wrong, in 2 of 11 others` for the first rate. The ledger alone answers every question of the section "The decision this feeds": nothing is read from chats, `tasks.jsonl`, the meter or memory. The report works the same after 1 dream and after 7.
- Row: a chat deleted while a task's label isn't final changes that one task to `noSignal` with `unread`, so it leaves both rates and nothing else.

**T-D8-26 What the user gets is what the program prints**
- Verifies: SH3, SH2, WO1, WO2, WO3, WO4, MN1, MN2, D8-P1, D8-S1, D8-A8
- Tag: [I]; the comparison as [U] too.
- Steps: REPORT and ASK over the ledger of each row of T-D8-12 to T-D8-17, of T-D8-21 and of T-D8-25, and over `P×30 |D|` with the ten letters of T-D8-11 a twice after it.
- Expect: every window in ASK's answer has the counts and percentages that REPORT prints for it. A window that REPORT prints as full for no rate isn't in the answer. By hand:

  | Ledger | `windows` | `cut` | `filling` | `compared` |
  |---|---|---|---|---|
  | T-D8-11 a, twice | one: 30 of 30 (100%), then 14 of 20 (70%); 30 of 30 (100%), then 18 of 20 (90%) | 0 | 0 | 1 |
  | T-D8-12 a | none | 0 | 1 | 0 |
  | T-D8-12 k | one: the first rate is `tooFew`; not corrected 30 of 30 (100%), then 20 of 20 (100%) | 0 | 0 | 1 |
  | `P×30 \|D\| (Pn)×10 \|D\| P×20`: the first rate is cut at 10 of 20, the second is full | two. The first dream's has `tooFew` for the first rate | 0: full for one rate is full (Q20) | 0 | 2 |
  | T-D8-13 b | two for one dream, by project id: PA, PB. PB's first rate is `noTests` | 0 | 0 | 1 |
  | T-D8-14 a | the second dream's | 1 | 0 | 1 |
  | T-D8-16 a | one: 24 of 30 (80%), then 11 of 20 (55%) for the first rate | 0 | 0 | 1 |
  | T-D8-21 | one, R1 in PA on 10 Dec 2026: 24 of 30 (80%), then 11 of 20 (55%); 30 of 30 (100%), then 18 of 20 (90%) | 0 | 2 | 1 |
  | T-D8-25 | those of days 30, 20 and 14, in this order | 4 | 0 | 3 |

- Expect also: `compared` counts dreams, and `drops` counts pairs of a dream and a project. It is null in every row: no ledger here has five pairs with a full window, and T-D8-25 has 3, though 5 days. A window's day is the local day of the dream's commit: one at 00:30 local on 7 Dec gives 7 Dec. The answer has no field and no word like "would have fired", no advice, no model calls and nothing of WO6. ASK for a home where a drop of 25 points stands gives it as counts like any other.

**T-D8-27 Ten windows, and when the drops are shown**
- Verifies: SH3, WO4, MN2, D8-S1, D8-A8
- Tag: [U], no git.
- Setup: all dreams promote in PA. PA is `P×30`, then *n* times `|D| P×20`; in the first of these the 20 are `R×5 P×15`. PB has no dream: `P×30 R×5` and then P, 130 tasks for five days that count (6, 10, 14, 18 and 22 Dec) and 110 for four.

  | Row | *n* | PB's tasks | `windows` | `compared` | `afterDream` | `quietDays` |
  |---|---|---|---|---|---|---|
  | a | 9 | 130 | 9 | 9 | 1 of 9 | 1 of 5 |
  | b | 10 | 130 | 10 | 10 | 1 of 10 | 1 of 5 |
  | c | 11 | 130 | the 10 newest; the first dream's isn't there | 11 | 1 of 11: the drops count every full window | 1 of 5 |
  | d | 5 | 130 | 5 | 5 | 1 of 5 | 1 of 5 |
  | e | 4 | 130 | 4 | 4 | `drops` is null | |
  | f | 5 | 110 | 5 | 5 | null | |
  | g | 0 | 130 | none | 0 | null | |
  | h | an empty home, or one with no `dreams\` | | none | 0 | null | |

- Expect: as in the table, with the windows newest first, and `cut` and `filling` 0 in every row.

**T-D8-28 The user's question changes nothing and waits for nothing**
- Verifies: SH3, SH1, D8-A8, D8-P1
- Tag: [I].
- Setup: the home of T-D8-21, a daemon with a window.

  | Row | The home | Expect |
  |---|---|---|
  | a | as it is, twice | the same answer |
  | b | a dream works and holds D1's run lock; the same while SEAM-GATE holds it inside its commit | the answer comes at once, from the ledger before that append |
  | c | no snapshot; a torn last line in the ledger | as T-D8-23 b and c: the same numbers, nothing made or repaired |
  | d | dream state is unavailable: a bad line in the middle, or a line of `"v":2` | `dreamStateUnavailable`, and no numbers |
  | e | dreams are off, or were never answered | the same answer as a: it reads what is there |

- Expect: SNAP of `dreams\` is unchanged in every row, SEAM-FS shows no open for writing, and no lock is taken. No model call.

---

## What was checked for the spec

**D10a UD2.** `dreamed`, with the run's commit and its parent, holds all that UD2 needs: T-D8-08 has the source of each row.

**"The decision this feeds",** from the ledger alone, with every chat deleted (T-D8-25):

| It asks | Held by |
|---|---|
| how often a window filled | `label`, `taskMemory` (`started`, `gate`, `unread`, `dream`), `dreamed`, `seen` |
| how often it was cut, and why | `dreamed` (`promoted`, `logic`), `taskMemory` (`model`, `prompt`, `thinking`), `userChanged` |
| how often a drop was seen beside chance | the same, and `day` |
| whether the dream's memories were there when it went wrong | `promoted` with `shown`, `opened`, `declared` and `label` |
| model calls | `modelCalls` |

Nothing is missing.

## Coverage map (spec rule to cases)

`MN1` and `MN2` are the spec's must nots in its order. `DEC` is the section "The decision this feeds".

| Rule | Cases |
| --- | --- |
| RE1 | 01, 02, 03, 04, 05, 10, 19, 25 |
| RE2 | 01, 06, 07, 08, 10, 19, 25 |
| RE3 | 03, 13, 25 |
| RE4 | 09, 10, 14, 25 |
| RE5 | 10, 12, 15, 25 |
| WO1 | 02, 11, 20, 21, 22, 26 |
| WO2 | 12, 13, 14, 15, 20, 21, 25, 26 |
| WO3 | 09, 14, 20, 25, 26 |
| WO4 | 15, 16, 17, 20, 21, 25, 26, 27 |
| WO5 | 05, 18, 20, 21 |
| WO6 | 19, 20, 21, 25 |
| SH1 | 21, 23, 24, 28 |
| SH2 | 20, 21, 22, 26 |
| SH3 | 24, 26, 27, 28 |
| DEC | 19, 25 |
| MN1 | 18, 24, 26 |
| MN2 | 11, 20, 22, 26, 27 |
| D8-A1 | 02, 11 |
| D8-A2 | 12, 13, 14, 15 |
| D8-A3 | 03, 13 |
| D8-A4 | 16, 17 |
| D8-A5 | 21, 23 |
| D8-A6 | 25 |
| D8-A7 | 01, 04, 10 |
| D8-A8 | 26, 27, 28 |
| D8-P1 | 24, 26, 28 |
| D8-G1 | 12, 16, 24 |
| D8-G2 | 25 |
| D8-R1 | 01, 04, 25 |
| D8-R2 | 11 |
| D8-R3 | 17 |
| D8-S1 | 26, 27 |

## Answered

The planner settled all 19 questions on 22 Dec 2026. The rules are in the spec; one line each here. Paril answered D8-P1 with (b) on 23 Dec 2026: users see the numbers of SH3 (24, 26 to 28).

- **Q1** A task with no known memory has `dream` `unknown` and is in no window (RE1, WO2).
- **Q2** The user's changes are events of their own, `userChanged` (RE4).
- **Q3** `seen` has `started`, and a task that waited 30 days for a label no longer counts (RE5, WO2).
- **Q4** A task still open when the window fills is left out for good, and a full or cut window is never worked out again (WO2).
- **Q5** `unread` follows W5's condition, but for `corrected`, `abandoned` and `discarded` (RE1). Such a task counts in neither rate (WO1; Paril, 26 Dec 2026): 11.
- **Q6** The completion judge alone doesn't set `gate` (RE1).
- **Q7** A cut window gives no rate; a task is compared with the last one before the dream (WO3).
- **Q8** A window has its own sizes; "too few to tell" is for a project's rates over all its tasks (WO2, SH2).
- **Q9** Only meter rows of the role `wake`; null when a meter file can't be read; the model is the start record's (RE1).
- **Q10** The report says how often the dream's memories were there, beside the same number for the other tasks (WO6).
- **Q11** Changed: a day counts only when neither of its windows holds a promotion, and the next is looked for after the 20th task of the last (WO4): 17.
- **Q12** The small points of `dreamed` as used; UD2 has a row for what came back, and an index has no score (D10a UD2): 06, 07, 08.
- **Q13** The report has its own read-only pass over the ledger (SH1).
- **Q14** `taskMemory` has `prompt` and `thinking`, and a change of either cuts a window like a new model (RE1, WO3): 05, 14.
- **Q15** "Delete forever" takes only the one id out of a line that lists several (D12 HO6). Its cases come with D12.
- **Q16** Changed: `prompt` is the start record's version number itself (RE1): 05.
- **Q17** As used. The comparison days may be rare, and the report shows how many there were; the records are enough to choose another comparison later (WO4, the decision): 17.
- **Q18** As used: a ticked memory deleted with its chat is a user's change, and only a cleaning of evidence or of a benched memory is left out (RE4).
- **Q19** Accepted: `returned` is a word of `why` in D10a's preview.
- **Q20** Accepted, 23 Dec: a window counts once: full for one rate is full, else cut, else not full yet (SH3): 26.
- **Q21** Accepted, 23 Dec: newest first, then by project id; a day is the local day of the dream's commit; the shape is D10a's (SH3): 26, 27.
