# Spec D8: is dreaming helping? (recording only)

**Status:** reviewed by an independent reviewer, 22 Dec 2026, with simulations; every settled fix is applied and listed under "Settled by the reviewer". Paril approved it on 23 Dec 2026, with the merge of PR 282.

**Package:** the first half of D8 of V2.5 (issue #141). **Decided design:** [dreams.md](../deep-dives/dreams.md) Q11 (b), S22; architecture section 6. **Builds on:** [D1](d1-dream-state.md) (ledger), [D2](d2-task-labels.md) (labels), [D3](d3-memory-changes.md), [D7](d7-scores.md) US (what the user did), M3 PN6 and RC, the usage meter (V2.0).

## What this package delivers

The numbers that will show whether tasks go better or worse after a dream. It records. The user sees the result on the Dreams page, and a small program shows us all of it. It never changes memory. The response (taking back a harmful dream) is built only if these records show that it would work.

One small PR. No model call.

## What is recorded (RE)

All of it is ids, dates, numbers and fixed words (D1 F7).

- **RE1 `taskMemory`** (key `taskMemory:<task>`), in the same commit as each `label`. The task's own records go 30 days after its chat is deleted, and the decision below needs them for 8 weeks and more. Fields: `project`, `task`, `started` (time), `gate` (a layer 3 or 4 check ran in a run that passed or failed; the completion judge alone isn't one), `unread` (D2 W5's condition holds, and the label is none of `corrected`, `abandoned` and `discarded`), `dream` (the newest dream run in the memory the task started on; null when there was none yet; `unknown` when the task had no memory, its commit can't be read, or memory was started fresh after a dream), `shown`, `opened` and `declared` (memory ids), `modelCalls` (meter rows of the role `wake`; null when a meter file can't be read), and what else moves the rates: `model` (8 hex characters of the hash of its id), `prompt` (the version number of the system prompt) and `thinking` (the level).
- **RE2 `dreamed`** (key `dreamed:<run>`), one for each run that changed memory: `at`, `model` (as above, of the validator), `logic` (the version number of the dream rules and prompts), and for each scope the ids `promoted`, `benched`, `hidden` (stale), `returned`, `moved`, `indexed` (new indexes) and `deleted`. D10a's undo works from it. It holds no commit id: the commit is found by its trailer (D1 MA3). A list that lost an id to "Delete forever" is named in `forgotten` (D12 HO6).
- **RE3 A task belongs after a dream** when it started on that dream's memory commit or a later one (`dream` above), not by the clock. A user memory counts for every project.
- **RE4 `userChanged`** (key `userChanged:<commit>`), written by the next run for each commit of the user since the last dream, an undo and an accepted outside change included, and a chat's cleaning left out when it took only evidence or benched memories. Fields: `time` and `scopes`. A change in the user scope counts for every project.
- **RE5 `seen`** (D2 E) gains `started`, so that a task which has ended and has no final label yet can be placed.

## What is worked out (WO)

Only when asked, never stored.

- **WO1 Two rates** for a set of tasks. A task with `unread` counts in neither, so that deleting a chat can't make dreaming look better or worse (Paril, 26 Dec 2026):
  - passed the first time: `passedFirst` among tasks where `gate` is true and the label is `passedFirst`, `passedAfterRetry`, `corrected` or `failed`;
  - not corrected: tasks without the label `corrected`, among all but `abandoned` and `discarded`. `noSignal` counts as not corrected. Without that, a project with no tests would always read 0%, since only its corrected tasks would count.

  So both fall when things get worse.
- **WO2 Windows** for each `dreamed` event that promoted something (also when that was forgotten since, D12 HO6), and each project it touched: the last 30 tasks before it and the first 20 after it, in the order they started, among the tasks that count for the rate. A window is full only when every ended task that started up to the 20th has its final label. One that is still open then is left out for good, and one that has waited 30 days for a label no longer counts. A task whose `dream` is `unknown` is in no window. A window that was full or cut once is never worked out again (S22). One that isn't full says how many it has and gives no rate.
- **WO3 Cut short.** For each window after: whether it was cut before it was full, and by what: another dream that promoted something in the same project, another model, system prompt or thinking level than the last task before the dream, a new `logic`, or a user's change (RE4). A cut window gives no rate. This is the question Q11 left open.
- **WO4 Would it have fired?** A drop of 25 points in either rate, looked at once when the window is full (S22). Chance alone gives about one such drop in 8 weeks. So the same check is made at days when nothing was promoted, and both shares are shown side by side: only a clear difference means something. Such a day counts only when neither of its windows holds a promotion, else a dream's own harm would look like chance. The next one is looked for after the 20th task of the last, so that one bad stretch isn't counted twice. Such days are rare: in a simulation with promotions on 7 of 10 nights, 0 to 1 in 8 weeks. The report shows how many there were, and the records are enough to choose another comparison then.
- **WO5 Model calls per task,** the third number the architecture names: the median before and after, for the same windows. It is shown and never fires.
- **WO6 Were they there?** For each full window: in how many of its tasks that went wrong, and in how many of the others, a memory that the dream promoted had been shown, opened or declared.

## Who sees it (SH)

- **SH1** A program for us: `cargo run -p svapna-dream --example report -- <svapna home>` reads the ledger and prints WO1 to WO6, for each dream and in all. It has its own read-only pass over the file, since opening dream state may repair things. It writes nothing. The exact form is in the test cases (T-D8), under "Shapes used", as are the fields of the events; both are part of this spec.
- **SH2** Each rate carries its count. For a project's rates over all its tasks it says "too few to tell" under 20 tasks, and for a project with no gate "no tests to compare".
- **SH3 For the user** (D8-P1): D10a's `dream.report {}` gives the same numbers as data, by the same pure code, over a read-only pass of its own that takes no lock. Its shape is the one in D10a's test cases; newest first, then by project id, and a day is the local day of the dream's commit. D10b DP6 shows them. It has:
  - the newest 10 windows that are full for at least one rate, each with its dream, its day, its project and both rates before and after, always as counts beside the percentage;
  - how many dreams have at least one full window, all of them and not only those shown;
  - how many windows were cut short, and how many aren't full yet, as two numbers. A window counts once: full for one rate is full, else cut, else not full yet;
  - WO4's two counts: drops after a dream, and drops on days without a promotion, each as "<n> of <m>". When either *m* is under 5 it says "too few to tell" instead.

  It never says that a drop would have led to anything, and gives no advice.

## The decision this feeds

After 8 weeks of dreams the numbers go to Paril, however many dreams there were, and again after 20 dreams if those take longer: how often a window filled, how often a drop was seen beside chance, and whether the memories of that dream had been shown, opened or declared in the tasks that went wrong. Then the response is specified, changed or dropped.

In the reviewer's simulation, with promotions on 7 of 10 nights, all of a light user's windows and 56% of a heavy user's are cut short. So expect the answer that the response has to wait for quiet weeks, or to look at several dreams at once.

## Acceptance checks

- **D8-A1** Rates over sets with each label, `gate` and `unread` on and off, and with none that counts; a project with no tests at `auto` with 1 corrected task of 10 gives 90%.
- **D8-A2** Windows of 19, 20 and 21 tasks after and 29, 30 and 31 before; a 5th task whose label is still open while the 20th has one; two dreams in one window; each reason of WO3; a dream that changed only another project; a user memory.
- **D8-A3** A task that opened before the dream and ended after it counts as before.
- **D8-A4** Exactly 25 points and just under. Days without a promotion get the same check.
- **D8-A5** Two runs of the report give the same bytes, and nothing is written.
- **D8-A6** A chat deleted 31 days ago changes no number of the report.
- **D8-A8 For the user.** `dream.report` over the ledgers of A1 to A4 gives the same numbers as the program; 9, 10 and 11 full windows; 4 and 5 days to compare; none yet; dream state unavailable.
- **D8-A7** No text, path or model name is in either event.

## Not in D8

- The response: benching the suspects, watching the next 20 tasks, putting them back.

## Must nots

- Never act on a number in this package, and never tell the user that a number proves something.
- Never show a rate without its count.

## For Paril

- **D8-P1 Do users see these numbers?** Where: the draft of the Dreams page had a small table, "Is it helping?".
  - (a) No. The numbers are for our decision after 8 weeks, and we read them with a small program. A user would see "too few to tell" for weeks, and then a number that chance moves as much as dreams do.
  - (b) Yes, as a table on the Dreams page.
  - **Recommended: (a),** by the reviewer and the planner.
  - **Paril, 23 Dec 2026: (b).** The rules are SH3 and D10b DP6.

## Settled by the reviewer

An independent reviewer, 22 Dec 2026, open to Paril's veto.

- **D8-G1** The windows and the drop are Q11's own numbers (WO2, WO4).
- **D8-G2** The decision comes after 8 weeks, whatever the number of dreams.
- **D8-R1** Each task keeps, as ids, what memory it saw (RE1).
- **D8-R2** Tasks without a verdict count as not corrected (WO1).
- **D8-S1** The user's table has the 10 newest full windows, the cut ones as one number, and counts, not shares (SH3; Fable, 23 Dec 2026).
- **D8-R3** The drop is compared with days on which nothing was promoted (WO4).

The test author's 19 questions were settled by the planner the same day. The ones that matter most: changes by the user are recorded with their time and project (RE4), a task with no known memory is in no window, and the system prompt and the thinking level are recorded too (RE1).
