# Spec D7: scores, fading and stale memories

**Status:** reviewed by Opus at maximum effort, 22 Dec 2026, with simulations; every settled fix is applied and listed under "Settled by the reviewer". No code starts before V2.4 is merged and Paril approves this spec.

**Package:** D7 of V2.5 (issue #141). **Decided design:** [dreams.md](../deep-dives/dreams.md) sections 7 and 8, Q4, Q5, Q6 (c), Q7 (c), Q9 (a), Q10, items S9 to S11, S25, S27, S29, S31, S34, S38; memory.md Q11, Q17, Q18. **Builds on:** [D1](d1-dream-state.md) (ledger), [D2](d2-task-labels.md) (labels, active days), [D3](d3-memory-changes.md) (moves and deletions), [D4](d4-reading-chats.md) (causes), [D5](d5-debate.md) (contradictions, sources), M2 ST (stale code references), M3 PN6 and RC (what a task was shown and used).

## What this package delivers

What happens to a memory after it went live. Each has a score from 0 to 100. Being used in work that went well raises it, time and harm lower it. Below a line it leaves the root, and a month later it is deleted, unless it is used again.

- It is all code. No model call, so it runs every night, also with no budget (S13).
- Every change is a ledger event with a key, so nothing counts twice.
- A dream never acts on a pinned memory, and never hides, moves or deletes one the user wrote, edited or placed. The note asks instead.

**PRs:** PR1 is NU, US, PT, DY and OD (numbers, what the user did, points, decay, the order of days). PR2 is FA, ST and RP (fading, staleness, what is reported).

## The numbers (NU)

- **NU1** All of them sit in one file as constants, not settings (Q5). Points are stored as thousandths (D1 L4).

  | Name | Value |
  |---|---|
  | score at promotion, restore or first sight | 50 |
  | declared in a `passedFirst` task | +5 |
  | declared in a `reviewedClean` task | +2 |
  | the same for a root entry | +1 |
  | decay a day, `userPreference` and `behavior` | 0.25 |
  | decay a day, other kinds | 0.5 |
  | decay a day in the root | half of these |
  | blamed | -10 |
  | contradicted | -25 |
  | the line | 20 |
  | rescued to | 35 |
  | days below the line, or stale, before deletion | 30 |

- **NU2** A day is an active day of the memory's project (D2 `day` events). For a user memory it is an active day of any project.
- **NU3 An `index` has no score,** and no event of this package ever names one, also when a task declared it. An index a dream made and that holds nothing any more is deleted (reason `faded`), unless it is pinned, `protected` or placed by the user.
- **NU4 First sight.** Before anything else, each live memory without a score (the user wrote it, or the ledger was lost) gets 50. An id without a score gets no other event, since one such event would refuse the whole night (D1 L5).

## What the user did (US)

- **US1 Read from the trees.** A commit's trailers name the parent that changed, not the memory that moved. So the dream compares the trees before and after each of the user's commits, and each accepted outside change, since the last dream's commit (found by its trailer, D1 MA3). A dream's own commits, a chat's cleaning and an `undo` are skipped: D10a writes what an undo means.
- **US2 What follows,** each once per memory and commit, counted from the day of that commit:

  | The user | The ledger |
  |---|---|
  | moved it or linked it elsewhere | `placedByUser` (D3 OPS5) |
  | restored it, from a tombstone or an older version | the score becomes 50 if it was lower or gone; strikes and marks are cleared; any bench ends |
  | reworded it (title, summary, hint or body) | strikes and the marks of RP1 and RP2 are cleared: the text they were about is gone |
  | pinned it | the deletion bench ends |
  | unpinned it | days before this one are never charged |

- **US3** A task that started before a restore or a rewording writes no strike and no mark for that memory.

## Points (PT)

- **PT1 When.** Points come from a task only when its label is final, in the same commit as the `label` event. PT4 is the one exception.
- **PT2 Reward.** Each memory the task declared (M3 RC2) gets the points of its label. Nothing when D2 says `weakened`, or for any other label. A memory that stood in the root slot at that task's start gets the root's points.
- **PT3 Blame** (S10). D4 names the cause when it reads the chat, days before the label is final. So it is kept as a `cause` event, and used on the first night that has both. When the final label is `passedAfterRetry`, `corrected` or `failed`, and the cause is a memory that was in the root slot, opened or declared, that writes a `strike`. The first strike of a memory takes no points. The second takes 10 for each of the two, and every later one 10. A strike whose task also contradicted the memory takes nothing, since PT4 has already charged it.
- **PT4 Contradiction** (S27). When D5's validator confirms that the user's typed words contradict a live memory, that task's total for the memory becomes exactly -25 at once, whatever its label: what it gave before is taken back, and it gives nothing later. Once per memory and task. Words that belong to no task (a `/remember` in a new chat) count under the waiting item's id.
- **PT5 Replies** earn and cost nothing (S38).

## Decay (DY)

- **DY1** For each active day that has ended, each live memory loses its decay, unless a task that ended that day declared it.
- **DY2** None for a day on or before the one its score was first set or restored on, while pinned (Q7: the pin stops the clock), on the bench of D5, or while stale.
- **DY3 In the root** means that it stood in the root slot of a task that ended that day (M3 PN6). When those records are gone, tonight's root decides.
- **DY4 One event** for each scope and day, with the ids grouped by amount. Never one line per memory (D1-G6).

## The order of days (OD)

- **OD1** Days are worked through one by one, oldest first, so that a week of missed nights ends as a week of nights would. For each ended day: what the user did that day; the points of tasks whose window closed that day; decay; FA1; FA2.
- **OD2** A label that became final late counts on the last day, and so do tonight's contradictions, before that day's other points.
- **OD3** FA3 and ST5 come once, at the end. Their 30 days start with the night that wrote the bench, never earlier, so nobody loses a memory without having had 30 days to notice.

## Fading (FA)

- **FA1 Below the line.** A memory whose score is under 20 goes on the deletion bench: ledger state `deletion`. It stays in `nodes/` and can be found and opened (S9). If it is a root entry, D3 `demote` moves it under its index. The agent sees no mark.
- **FA2 Rescue.** It leaves the bench, with a score of at least 35, when one of these comes after the day it fell:
  - a task that declared it and whose final label isn't `discarded` or `abandoned`, unless that task blamed or contradicted it. `noSignal` counts too, but not when D2 W5 made it so. **[Paril, D7-P1]**
  - a new `typed` source (D5 GR8): the user said it again.

  Points that bring it back to 20 end the bench as well, and leave the score as it is. It doesn't go back to the root by itself (D3-G7).
- **FA3 Deletion** after 30 active days on that bench, with D3 `delete`, reason `faded`. Not while a task that declared it has no final label yet.
- **FA4 Pinned** (Q9). Points move its score, days don't, and nothing in FA1 to FA3 or ST happens. Under the line, the note says so once, and the Memory View shows a badge.
- **FA5 The user's own.** One the user wrote or edited (`author = "user"` or `protected`, which a restore sets too) gets the ledger state of FA1, but is never deleted and never moved out of the root. One the user placed isn't moved either. After 30 days the note asks once whether to delete it, and again only after a rescue.

## Stale code (ST)

- **ST1 What is checked.** Each night, for each live or stale memory with code references in a project that had an active day since the last look: M2 `check_project`, outside any memory lock, within its own 20 seconds. No checkout, or no answer: no signal.
- **ST2 Stale** means that every code reference of the memory is stale (M2 ST6), in the last two looks that gave an answer for it, on different active days. A symbol counts only when M2 knows it without a search. Then D3 `benchStale` hides it, since a pointer to a file that is gone sends the agent the wrong way. One that is pinned, or that the user wrote, edited or placed, stays, and the note names it once.
- **ST3 Some references stale:** the memory stays. The Memory View marks the reference (M2 ST1).
- **ST4 Back again.** When any of its references is found again, D3 `unbench` puts it back with the score it had. **[Paril, D7-P2]**
- **ST5 Deletion** after 30 active days as stale, reason `stale`, and only if the newest look still says so.
- **ST6 Said again.** A new `typed` source on a stale memory starts the 30 days again, and the note says that its code is gone.

## What a dream reports (RP)

- **RP1 Not working** (Q6). D5's `notWorking` from two different tasks: the note shows the memory, and asks the user to reword it. Once for each new pair of tasks.
- **RP2 Missed** (open question 13). D4's `missed` from two different tasks: the note says its hint may be too narrow.
- **RP3 Confidence** (Q16 of the first list) is worked out when shown, never stored:

  | Level | When |
  |---|---|
  | high | 3 or more sources from different tasks, the newest within 60 active days, and no contradiction since the last typed source |
  | low | contradicted since the last typed source, or one source that isn't `stated` |
  | medium | everything else, and what the user wrote |

  Promotion never uses it. The debate gets it on a conflict.
- **RP4 Why a score is what it is.** `score_history(node)` gives the events with task and day, for the Memory View.
- **RP5** A memory that is deleted leaves the state. Its events stay in the ledger until "Delete forever" (D12).

## Ledger events (E)

Ids, days, numbers and fixed words only (D1 F7). `<who>` is a task id, or a waiting item's id for words outside any task.

| `kind` | Key | Fields |
|---|---|---|
| `scoreSet` (D1) | `scoreSet:<node>:first`, `:restore:<commit>`, `:rescue:<task>`, `:rescue:<chat>:<message>` | `node`, `value`, `day` |
| `score` (D1) | `score:<node>:reward:<task>`, `:blame:<task>`, `:contradicted:<who>` | `node`, `delta`, `day` |
| `decay` | `decay:<scope>:<day>` | `scope`, `day`, `amounts`: thousandths to ids |
| `cause` | `cause:<task>` | `task`, `cause`, `node` or null |
| `strike` (D1) | `strike:<node>:<task>` | `node`, `task` |
| `cleared` | `cleared:<node>:<commit>` | `node`, `day` |
| `bench` (D1) | `bench:<node>:<state>:<day>` | `node`, `state`, `since`, `from`, `until` |
| `placedByUser` | `placedByUser:<node>:<commit>` | `node`, `day` |
| `look` | `look:<project>:<day>` | `project`, `day`, `stale` and `found`: ids |
| `notWorking`, `missed` | `<kind>:<node>:<task>` | `node`, `task` |

- **E1** `since` is the day the memory fell or went on the bench, and `from` the day from which its days are counted. They differ only after missed nights (OD3).
- **E2** The events of this package never leave the night with an operation. When D3 leaves out an operation (D3 WR6, WR7), only that operation's own `bench` event goes. Points, strikes, causes and decay stay, since nothing would bring them back.

## Interfaces (I)

- Pure: `points(label, record, cause, state) -> [Event]`, `decay(day, roots, state) -> Event`, `days(from, to, state, facts) -> ([Event], [Op])` for OD1, `stale(looks, state) -> [Op]`, `confidence(sources, contradictions, today) -> Level`, `user_changes(before, after) -> [Change]` for US1.
- D7 gives D3 its operations and D1 its events, in the run's one commit.
- **Additions elsewhere.** D1's `bench` gains `since` and `from`, and its `source` gains `day` and `origin` (D3 WR10 writes them). M2 ST1 and ST7 say that only a person sees staleness and that no timer asks for it: both gain the dream as a second caller.
- **Diagnostics:** counts only.

## Acceptance checks

- **D7-A1 Points.** Each row of NU1 with each label, root and not root, `weakened`, and a declared index. Never above 100,000 or below 0 thousandths.
- **D7-A2 Strikes.** One, two and three; blame on a memory that wasn't in front of the agent; a cause read five nights before its label; a contradiction before, between and after the strikes, and after a reward of the same task.
- **D7-A3 Once.** The same night run twice, a run cut at each point of D1's list, and three missed nights give the same scores and benches as three nights on time, and never an earlier deletion.
- **D7-A4 Days.** From 50 to the line with no use: 121 active days for a preference, 61 for a convention; in the root 241 and 121. A week with no active day changes nothing. A first night with 90 old active days charges none of them.
- **D7-A5 Fading.** 20.000 and 19.999; a rescue on day 29 and 30, by each label and by typed words; a declaring task whose label isn't final on day 30; a task that ended before the day it fell; points that lift it to 20.
- **D7-A6 Pinned and the user's own** at 0 points for 100 days: still there and in their place, one line in the note. Pinned on day 29 of the bench and unpinned on day 60.
- **D7-A7 Stale.** One look, two on one day, two on two days; an unanswered look between them; a good look between them; one of two references; no checkout; found again; a branch deleted; pinned, edited and placed.
- **D7-A8 What the user did:** a restore after each reason of deletion, a restore of an older version of a memory at 80 points, an undo, a move, a rewording between two strikes, an accepted outside change.
- **D7-A9 Confidence.** Each row, at its limits.
- **D7-A10 Properties.** For random histories: the way nights are missed doesn't change scores or benches, no event counts twice, no operation names what the user pinned, wrote, edited or placed, and no event names an index or an id without a score.
- **D7-A11 No model call** is made, and with no budget all of it runs.
- **D7-A12 Size.** 250 memories over 250 active days: at most 5 lines a day from this package, but for tasks.

## Not in D7

- Whether dreams help on the whole (D8). Undo and reject (D10a). The note's words and screens (D10b).

## Must nots

- Never let a model give a score or a number.
- Never act on a pinned memory.
- Never punish on one task alone, except on the user's own typed words.

## For Paril

- **D7-P1 Does being used in a task without a verdict save a fading memory?** Where: a memory under 20 points waits 30 days before it is deleted, and use saves it. Why it came up: a project with no tests and review on `auto`, the defaults, gives almost every task the label `noSignal`. In a simulation, a convention the agent used every fifth day was always deleted there, typically after 109 active days.
  - (a) Yes. It earns no points, but it isn't deleted while the agent keeps using it. In the simulation it was almost never lost.
  - (b) No. Only tasks with a verdict save it.
  - **Recommended: (a),** by the reviewer and the planner.
- **D7-P2 May a hidden memory come back by itself?** Where: when all the files a memory points to are gone, it is hidden, and deleted after 30 days. The architecture says that only you can bring back such a memory.
  - (a) It comes back by itself when a file is found again, for example after a branch was merged.
  - (b) Only you bring it back, from the Memory page.
  - **Recommended: (a),** by the reviewer and the planner. The reason to hide it is gone, and most people wouldn't look.
- **Two things that follow from the numbers you chose,** for you to know. A rule in the root that works silently, so that the agent never says it used it, leaves the root after 241 active days and is deleted 30 later. And a rule you contradicted, which the agent declares four times a day in work that passes, has its 25 points back in two days.

## Settled by the reviewer

Opus at maximum effort, 22 Dec 2026, open to Paril's veto.

- **D7-G1** What the user wrote or edited fades in number only (FA5).
- **D7-G2** Stale needs all references gone, on two different days (ST2).
- **D7-G3** Strikes don't lapse with time, only with a rewording or a restore (PT3, US2).
- **D7-G4** An empty index made by a dream is removed (NU3).
- **D7-R1** A cause is kept until its label is final (PT3).
- **D7-R2** The pin stops the clock, as Q7 says (DY2).
- **D7-R3** What you wrote, edited or placed is never hidden for stale code (ST2).
- **D7-R4** Your repeating a rule saves it like a use does (FA2, ST6).
- **D7-R5** Missed nights change no score, and never delete anything earlier (OD).
- **D7-R6** What the user moved is read by comparing the trees (US1).
- **D7-R7** A contradiction costs its task exactly 25, and nothing is charged twice (PT4).
