# Spec D8: is dreaming helping? (recording only)

**Status:** reviewed by Opus at maximum effort, 22 Dec 2026, with simulations; every settled fix is applied and listed under "Settled by the reviewer". No code starts before V2.4 is merged and Paril approves this spec.

**Package:** the first half of D8 of V2.5 (issue #141). **Decided design:** [dreams.md](../deep-dives/dreams.md) Q11 (b), S22; architecture section 6. **Builds on:** [D1](d1-dream-state.md) (ledger), [D2](d2-task-labels.md) (labels), [D3](d3-memory-changes.md), [D7](d7-scores.md) US (what the user did), M3 PN6 and RC, the usage meter (V2.0).

## What this package delivers

The numbers that will show whether tasks go better or worse after a dream. It records, and a small program for us reads the records. It never changes memory. The response (taking back a harmful dream) is built only if these records show that it would work.

One small PR. No model call.

## What is recorded (RE)

All of it is ids, dates, numbers and fixed words (D1 F7).

- **RE1 `taskMemory`** (key `taskMemory:<task>`), in the same commit as each `label`. The task's own records go 30 days after its chat is deleted, and the decision below needs them for 8 weeks and more. Fields: `project`, `task`, `started` (time), `gate` (a check ran, D2 LA2 and LA4), `unread` (D2 W5 made the label `noSignal`), `dream` (the newest dream run in the memory the task started on, or null), `shown`, `opened` and `declared` (memory ids), `modelCalls` or null, and `model` (8 hex characters of the hash of its id).
- **RE2 `dreamed`** (key `dreamed:<run>`), one for each run that changed memory: `at`, `model` (as above, of the validator), `logic` (the version number of the dream rules and prompts), and for each scope the ids `promoted`, `benched`, `hidden` (stale), `returned`, `moved`, `indexed` (new indexes) and `deleted`. D10a's undo works from it. It holds no commit id: the commit is found by its trailer (D1 MA3).
- **RE3 A task belongs after a dream** when it started on that dream's memory commit or a later one (`dream` above), not by the clock. A user memory counts for every project.

## What is worked out (WO)

Only when asked, never stored.

- **WO1 Two rates** for a set of tasks:
  - passed the first time: `passedFirst` among tasks where `gate` is true and the label is `passedFirst`, `passedAfterRetry`, `corrected` or `failed`;
  - not corrected: tasks without the label `corrected`, among all but `abandoned`, `discarded` and those with `unread`. `noSignal` counts as not corrected. Without that, a project with no tests would always read 0%, since only its corrected tasks would count.

  So both fall when things get worse.
- **WO2 Windows** for each `dreamed` event that promoted something, and each project it touched: the last 30 tasks before it and the first 20 after it, in the order they started, among the tasks that count for the rate. A window is full only when every task that started up to the 20th has its final label. One that isn't full says how many it has and gives no rate.
- **WO3 Cut short.** For each window after: whether it was cut before it was full, and by what: another dream that promoted something in the same project, another model, a new `logic`, or a user's change to one of the project's memories (D7 US). This is the question Q11 left open.
- **WO4 Would it have fired?** A drop of 25 points in either rate, looked at once when the window is full (S22). Chance alone gives about one such drop in 8 weeks. So the same check is made at each active day without a promotion, and both shares are shown side by side: only a clear difference means something.
- **WO5 Model calls per task,** the third number the architecture names: the median before and after, for the same windows. It is shown and never fires.

## Who sees it (SH)

- **SH1** A program for us: `cargo run -p svapna-dream --example report -- <svapna home>` reads the ledger and prints WO1 to WO5, for each dream and in all. It writes nothing. svapna's users don't see these numbers. **[Paril, D8-P1]**
- **SH2** Each rate carries its count. With under 20 tasks it says "too few to tell", and for a project with no gate "no tests to compare".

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
- **D8-A7** No text, path or model name is in either event.

## Not in D8

- The response: benching the suspects, watching the next 20 tasks, putting them back.

## Must nots

- Never act on a number in this package.
- Never show a rate without its count.

## For Paril

- **D8-P1 Do users see these numbers?** Where: the draft of the Dreams page had a small table, "Is it helping?".
  - (a) No. The numbers are for our decision after 8 weeks, and we read them with a small program. A user would see "too few to tell" for weeks, and then a number that chance moves as much as dreams do.
  - (b) Yes, as a table on the Dreams page.
  - **Recommended: (a),** by the reviewer and the planner. The specs of the screens (D10b) are written for (a).

## Settled by the reviewer

Opus at maximum effort, 22 Dec 2026, open to Paril's veto.

- **D8-G1** The windows and the drop are Q11's own numbers (WO2, WO4).
- **D8-G2** The decision comes after 8 weeks, whatever the number of dreams.
- **D8-R1** Each task keeps, as ids, what memory it saw (RE1).
- **D8-R2** Tasks without a verdict count as not corrected (WO1).
- **D8-R3** The drop is compared with days on which nothing was promoted (WO4).
