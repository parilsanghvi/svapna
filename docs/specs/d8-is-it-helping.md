# Spec D8: is dreaming helping? (recording only)

**Status:** draft, 22 Dec 2026, for an Opus review at maximum effort. No code starts before V2.4 is merged and Paril approves this spec.

**Package:** the first half of D8 of V2.5 (issue #141). **Decided design:** [dreams.md](../deep-dives/dreams.md) Q11 (b), S22. **Builds on:** [D1](d1-dream-state.md) (ledger), [D2](d2-task-labels.md) (labels), [D3](d3-memory-changes.md).

## What this package delivers

The numbers that will show whether tasks go better or worse after a dream. It records and reports. It never changes memory. The response (taking back a harmful dream) is built only if these records show that it would work.

One small PR. No model call.

## What is recorded (RE)

- **RE1** D2's `label` events already hold each task's project, day, label and whether a gate ran. Nothing is stored twice.
- **RE2** One new event a run that changed memory: `dreamed` (key `dreamed:<run>`): the time, and for each project the ids promoted, benched as stale and deleted. A user memory counts for every project.
- **RE3 A task belongs after a dream** when it started on that dream's memory commit or a later one (M3 PN6), not by the clock.

## What is worked out (WO)

Only when asked, never stored.

- **WO1 Two rates** for a set of tasks:
  - passed the first time: `passedFirst` among tasks whose label is `passedFirst`, `passedAfterRetry`, `corrected` after a gate ran, or `failed`;
  - not corrected: tasks without the label `corrected`, among all but `noSignal`, `abandoned` and `discarded`.

  So both fall when things get worse.
- **WO2 Windows** for each `dreamed` event and project: the 30 tasks before it and the 20 after it, counted for each rate among the tasks that count for it. A window that isn't full says how many it has and gives no rate.
- **WO3 Cut short.** For each window after: whether another dream promoted something in the same project before the 20 were full. This is the question Q11 left open.
- **WO4 Would it have fired?** A drop of 25 points in either rate, looked at once when the window is full (S22). It is a line in the report and nothing else.

## Where it shows (SH)

- **SH1 `dream.report { projectId? }`** gives, for each dream, WO2 to WO4, and in all: dreams, windows filled, windows cut short, and drops seen.
- **SH2** The dreams page shows it as a small table (D10b). Projects with no gate say "no tests to compare" for the first rate.
- **SH3** The report always carries the sizes. With under 20 tasks it says "too few to tell".

## The decision this feeds

After at least 20 dreams or 8 weeks, whichever is later, the numbers go to Paril: how often a window filled, how often a drop was seen, and whether the memories of that dream had been in front of the tasks that went wrong. Then the response is specified, changed or dropped.

## Acceptance checks

- **D8-A1** Rates over sets with each label, and with none that counts.
- **D8-A2** Windows of 19, 20 and 21 tasks after and 29, 30 and 31 before; two dreams in one window; a dream that changed only another project; a user memory.
- **D8-A3** A task that opened before the dream and ended after it counts as before.
- **D8-A4** Exactly 25 points and just under.
- **D8-A5** Two calls give the same report, and nothing is written.

## Not in D8

- The response: benching the suspects, watching the next 20 tasks, putting them back.

## Must nots

- Never act on a number in this package.
- Never show a rate without its count.

## Choices for the reviewer

1. **RE2** is the only new thing stored.
2. **WO2** uses Q11's 30, 20 and 25 so that the records answer the question asked there.
3. **The decision** waits for 20 dreams or 8 weeks.
