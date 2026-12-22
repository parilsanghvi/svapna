# Spec D7: scores, fading and stale memories

**Status:** draft, 22 Dec 2026, for an Opus review at maximum effort. No code starts before V2.4 is merged and Paril approves this spec.

**Package:** D7 of V2.5 (issue #141). **Decided design:** [dreams.md](../deep-dives/dreams.md) sections 7 and 8, Q4, Q5, Q6 (c), Q7 (c), Q9 (a), Q10, items S9 to S11, S25, S27, S29, S31, S34, S38; memory.md Q11, Q17, Q18. **Builds on:** [D1](d1-dream-state.md) (ledger), [D2](d2-task-labels.md) (labels, active days), [D3](d3-memory-changes.md) (moves and deletions), [D4](d4-reading-chats.md) (causes), [D5](d5-debate.md) (contradictions), M2 ST (stale code references), M3 RC (what a task was shown).

## What this package delivers

What happens to a memory after it went live. Each has a score from 0 to 100. Being used in work that went well raises it, time and harm lower it. Below a line it leaves the root, and a month later it is deleted, unless it is used again.

- It is all code. No model call, so it runs every night, also with no budget (S13).
- Every change is one ledger event with a key, so nothing counts twice.
- A dream never acts on a pinned memory, and never deletes one the user wrote or edited. The note asks instead.

**PRs:** PR1 is NU, PT and DY (numbers, points, decay). PR2 is FA, ST and RP (fading, staleness, what is reported).

## The numbers (NU)

- **NU1** All of them sit in one file as constants, not settings (Q5). Points are stored as thousandths (D1 L4).

  | Name | Value |
  |---|---|
  | score at promotion or restore | 50 |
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
- **NU3 `index` memories have no score.** An index a dream made and that holds nothing any more is deleted (reason `faded`).
- **NU4 A memory with no score** in the ledger (the user wrote it, or the ledger was lost) starts at 50 on the day a dream first sees it.

## Points (PT)

- **PT1 When.** Points come from a task only when its label is final, in the same commit as the `label` event. PT5 is the one exception.
- **PT2 Reward.** Each memory the task declared (M3 RC2) gets the points of its label. Nothing when D2 says `weakened`, or for any other label. A memory that stood in the root slot at that task's start gets the root's points.
- **PT3 Blame** (S10). D4 gave `memory` as the cause of a task whose final label is `passedAfterRetry`, `corrected` or `failed`, and named one that was in the root slot, opened or declared. That writes a `strike`. The first strike of a memory takes no points. The second takes -10 for each of the two, and every later one -10.
- **PT4** A task gives a memory a reward or a blame, never both: when the blamed memory was also declared, only the blame counts.
- **PT5 Contradiction** (S27). When D5's validator confirms that the user's typed words contradict a live memory, it loses 25 at once, whatever the task's label. Once per task. A strike of the same task on the same memory then takes no points.
- **PT6 Replies** earn and cost nothing (S38).
- **PT7 Keys:** `score:<node>:reward:<task>`, `score:<node>:blame:<task>`, `score:<node>:contradicted:<task>`, `score:<node>:decay:<day>`, `strike:<node>:<task>`.

## Decay (DY)

- **DY1** For each active day that has ended, each live memory loses its decay, unless a task that ended that day declared it.
- **DY2** It is charged by the first dream after the day ends. A dream that ran before midnight charges that day the next night. Days without a dream are charged later, each once.
- **DY3** No decay on the day of promotion, on the bench of D5, or while stale.
- **DY4** Whether it was in the root is read from the memory commit the day's last task started on.
- **DY5 Order of events** in one commit: contradictions, blame, rewards, decay, by day. Then FA looks at the result once.

## Fading (FA)

- **FA1 Below the line.** A memory whose score is under 20 goes on the deletion bench: ledger state `deletion`, from that day. It stays in `nodes/` and can be found and opened (S9). If it is a root entry, D3 `demote` moves it under its index. The agent sees no mark.
- **FA2 Rescue.** When a task with a final `passedFirst` or `reviewedClean` label declared it, and that task ended after the day it went on the bench, its score becomes 35 and it leaves the bench. It doesn't go back to the root by itself (D3-G7).
- **FA3 Deletion** after 30 active days on that bench, with D3 `delete`, reason `faded`. Not while a task that declared it has no final label yet.
- **FA4 Pinned** (Q9). The score moves as for any other, and nothing in FA1 to FA3 or ST2 happens. Under the line, the note says so once, and the Memory View shows a badge.
- **FA5 Written or edited by the user** (`author = "user"` or `protected`). FA1 applies, but it is never deleted and never moved out of the root. One the user only placed (D3 OPS5) isn't moved either. After 30 days the note asks once whether to delete it. It asks again only after a rescue.

## Stale code (ST)

- **ST1 What is checked.** Each night, for each live or stale memory with code references in a project that had an active day since the last look: M2 `check_project`, outside any memory lock, with one 30-second limit a project. No checkout, or no answer: no signal.
- **ST2 Stale** means that every code reference of the memory is stale (M2 ST6) in two looks on different active days. A symbol counts only when M2 knows it without a search. Then D3 `benchStale` hides it, since a pointer to a file that is gone sends the agent the wrong way.
- **ST3 Some references stale:** the memory stays, and the note says which one is gone. A dream doesn't edit it.
- **ST4 Back again.** When any of its references is found again, D3 `unbench` puts it back with the score it had.
- **ST5 Deletion** after 30 active days as stale, reason `stale`. FA5 holds for the user's own.

## What a dream reports (RP)

- **RP1 Not working** (Q6). D5's `notWorking` from two different tasks: the note shows the memory and the user's latest words, and asks them to reword it. Once for each new pair of tasks.
- **RP2 Missed** (open question 13). D4's `missed` from two different tasks: the note says its hint may be too narrow.
- **RP3 Confidence** (Q16 of the first list) is worked out when shown, never stored:

  | Level | When |
  |---|---|
  | high | 3 or more sources from different tasks, the newest within 60 active days, and no contradiction since the last typed source |
  | low | contradicted since the last typed source, or one source that isn't `stated` |
  | medium | everything else, and what the user wrote |

  Promotion never uses it. The debate gets it on a conflict.
- **RP4 Why a score is what it is.** `score_history(node)` gives the events with task and day, for the Memory View.

## Restores and rejections (RS)

- **RS1** A restore (a commit of the user's with `Svapna-Restore`, or a tombstone gone) sets the score to 50, clears the strikes and ends any bench. The next dream reads this from the commits since its last one.
- **RS2** A memory that is deleted leaves the state. Its events stay in the ledger until "Delete forever" (D12).

## Interfaces (I)

- Pure: `points(label, record, cause, state) -> [Event]`, `decay(days, tree, state) -> [Event]`, `fade(state, tree, today) -> [Op]`, `stale(looks, state) -> [Op]`, `confidence(sources, contradictions, today) -> Level`.
- D7 gives D3 its operations and D1 its events, in the run's one commit.
- New ledger events: `placedByUser` (`placedByUser:<node>:<commit>`, from the user's relink commits, D3 OPS5), `look` (`look:<project>:<day>`, the stale references seen), `notWorking`, `missed` (each `<kind>:<node>:<task>`).
- **Diagnostics:** counts only.

## Acceptance checks

- **D7-A1 Points.** Each row of NU1 with each label, root and not root, `weakened`, and declared with blame. Never above 100,000 or below 0 thousandths.
- **D7-A2 Strikes.** One, two and three; twice in one task; blame on a memory that wasn't in front of the agent; with a contradiction in the same task.
- **D7-A3 Once.** The same night run twice, a run cut at each point of D1's list, and three missed nights give the same scores as three nights on time.
- **D7-A4 Days.** From 50 to the line with no use: 121 active days for a preference, 61 for a convention, and twice that in the root. A week with no active day changes nothing.
- **D7-A5 Fading.** 20.000 and 19.999; a rescue on day 29 and 30; a declaring task whose label isn't final on day 30; a task that ended before the bench day.
- **D7-A6 Pinned and the user's own** at 0 points for 100 days: still there and in their place, one line in the note.
- **D7-A7 Stale.** One look, two looks on one day, two on two days; one of two references; no checkout; found again; a branch deleted.
- **D7-A8 Restore** after each reason of deletion: 50 points, no strikes.
- **D7-A9 Confidence.** Each row, at its limits.
- **D7-A10 Properties.** For random histories: the order in which nights are run doesn't change the end, no event counts twice, and no operation names a pinned memory.
- **D7-A11 No model call** is made, and with no budget all of it runs.

## Not in D7

- Whether dreams help on the whole (D8). Undo and reject (D10a). The note's words and screens (D10b).

## Must nots

- Never let a model give a score or a number.
- Never act on a pinned memory.
- Never punish on one task alone, except on the user's own typed words.

## Choices for the reviewer

Each is written into the rules above with the default given here.

1. **FA5.** Memories the user wrote or edited fade in number only. The note asks; a dream doesn't delete them or move them out of the root.
2. **ST2.** Stale needs all references gone, on two different days, so a branch switch or a rename under way hides nothing.
3. **PT4 and PT5.** One task moves a memory's score in one direction, once.
4. **PT3.** Strikes don't lapse. A second one a year later costs 20 points, once.
5. **NU3.** An empty index made by a dream is removed.
6. **DY4.** Root or not is taken from the day's last task, not from tonight's memory.
