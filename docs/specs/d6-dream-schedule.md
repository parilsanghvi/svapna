# Spec D6: when a dream runs, and what it may spend

**Status:** draft, 22 Dec 2026, for the max-effort review. No code starts before V2.4 is merged and Paril approves this spec.

**Package:** D6 of V2.5 (issue #141). **Decided design:** [dreams.md](../deep-dives/dreams.md) sections 4 and 10, Q13 (a), Q14 (b) with the cap, Q15 (a) and (a), Q22 (a), items S7, S12, S13 and S26. **Builds on:** [D1](d1-dream-state.md) (`recover`, `begin`, `trim`), P1.1 (one daemon, shutdown), P1.2 (config C, usage U), P1.3 (provider, errors E, timeouts G7), the launcher spec (L5, L6).

## What this package delivers

- A dream starts by itself, once a night, when nobody is using the PC, and steps aside when someone comes back.
- It never spends more than the night's cap, and never spends anything before the user has said yes.
- After a restart, dream state is repaired before anything else touches it.
- `/dream now` starts one by hand.
- A developer switch runs whole nights on a copy, so Paril can judge five of them before anything is switched on.

D6 builds the frame. The steps inside it (reading, debating, scoring, building) come from the other packages. Until they exist, a run has nothing to do.

**PRs:** PR1 is B, C and PV (budget, calls, provider). PR2 is ST, S, P, N and L. PR3 is T.

## Start-up (ST)

- **ST1** At daemon start, in this order: memory's own repair (M1 K), then D1's `recover()`, then the rest of today's start-up. The pipe accepts no connection before that. A failure stops dreams and nothing else.
- **ST2** When `recover()` answers `waiting`, it is tried again when memory's state changes, and before each run.
- **ST3** `trim(now)` is called once after each finished run.

## When a run starts (S)

- **S1 The night.** A night starts at 22:00 local time and lasts until the next 22:00. It has one automatic run. A run belongs to the night it began in.
- **S2 Due.** A run is due when all of this holds: dreams are on (O1); the night has no finished automatic run; and the user's "yes" came before the night started. So a night missed because the PC was off is made up at the first idle time of the next day.
- **S3 Start.** A due run starts once all of this has held for 10 minutes: no keyboard or mouse input in the user's Windows session; no task running or queued; and mains power. A PC with no battery counts as mains.
- **S4 Memory first** (S7). With memory on hold or unavailable the run doesn't start. The reason is kept for the note.
- **S5 A run already open** (D1 R1) is resumed instead of a new one, under the same rules.
- **S6 No polling.** The daemon keeps one timer for dreams. While no run is due it is set for the next 22:00. While one is due, it is set for the earliest time S3 could hold, worked out from the last input. So it fires at most once in 10 minutes. It is worked out again when the PC wakes, when power or the clock changes, when a task ends, and when dreams are switched on or off.
- **S7 Failed nights.** A run that stops because of an error (not a pause) is tried again after 1 hour, then after 3 hours, then the next night.

## While it runs (P)

- **P1 Pause.** Before each model call and between steps the run looks at three things: input in the last minute, a task running or queued, and battery power. If any is true it pauses. A call already sent is allowed to finish, and its answer is stored (D1 R4).
- **P2 Carry on.** A paused run goes on once S3 holds again.
- **P3 The commit isn't interrupted.** Steps 7 to 9 (build, commit, note) don't pause. They make no model call.
- **P4 Awake.** While the run is working on mains power, the daemon holds a Windows power request that stops the PC from going to sleep by itself. It is dropped on a pause and at the end. It never turns the screen on, never wakes a sleeping PC, and doesn't stop the user from putting it to sleep.
- **P5 Quit, update, crash.** A dream isn't a running task, so it never blocks Quit or an update (P1.1 L3). The daemon drops the call it is waiting for, and the run is resumed later. The dropped call counts against the cap in full (B4).
- **P6 Light.** Zero-token work runs on one thread at below-normal priority.

## Consent and settings (O)

- **O1** Three keys join `config.toml` (P1.2 C):

  | Key | Values | Unset |
  |---|---|---|
  | `dreams.enabled` | `true`, `false` | not answered yet: no run starts |
  | `dreams.nightly_tokens` | 0 to 5,000,000 | 150,000 |
  | `models.dream`, `models.dreamSkeptic` | a model name | C1 |

- **O2** A value that isn't valid counts as unset, with the usual warning. So a broken file can switch dreams off, never on.
- **O3** `nightly_tokens = 0` keeps the zero-token steps and makes no model call.
- **O4** Turning dreams off during a run stops it at the next point where it could pause. The run is kept, and is dropped after 7 days if dreams stay off.
- **O5** The card, its words and the settings page belong to D10a and D10b. D6 only reads the keys.

## Budget (B)

- **B1 What counts.** All tokens of all dream calls that night: input, cached input included, and output, thinking included. A `/dream now` run shares the night's cap.
- **B2 Before a call.** The run reserves the call's input, counted as P1.4 counts context, plus its output limit. A call whose reservation doesn't fit isn't made. So the cap is never passed.
- **B3 Every call has an output limit,** sent to the provider and covering thinking. The packages that own the prompts set it.
- **B4 After a call** the reservation is replaced by what the provider reported. If that isn't known (a dropped stream, a crash), the whole reservation counts.
- **B5 Kept across restarts.** The reservation is written as a line in the run's traces before the call goes out. What was spent is read back from there and from the meter, never only from memory. If either can't be written, the model steps end for that night.
- **B6 Shares** (S13). Reading and grouping may use up to two thirds of the cap. The rest, and whatever reading left over, goes to debates and promotion checks, in the order of dreams.md section 4.
- **B7 Out of budget** ends the model steps. The zero-token steps still run, the night counts as finished, and what wasn't read is read the next night.
- **B8 The user's quota** (S12). The budget also takes an optional limit per provider: the smaller of 20% of the quota and what is left below 90%. svapna has no quota setting yet, so nothing passes one in V2.5. The second pass after the provider's reset comes with that setting.
- **B9 The provider says no.** On `quotaExhausted`, `authFailed` or `modelNotFound` the model steps end for the night as in B7, and the note gives the reason.

## Calls (C)

- **C1 Models.** `models.dream` defaults to the main model. `models.dreamSkeptic` defaults to the strong judge's model when that is a different model, else to the dream model.
- **C2 One call at a time.**
- **C3 Flex.** Every dream call asks for the flex tier, at half price. Flex may take up to 15 minutes, so a flex call waits 15 minutes for its first byte.
- **C4 Refused under load.** Flex answers 503 or 429 when it is full. The run waits 30 seconds, then 2 minutes. After three refusals in a row the rest of the run uses the standard tier. The next run starts with flex again.
- **C5 Not offered.** When the provider says the key or the model has no flex tier, the call is made at the standard tier at once. This is remembered until the key or model changes or the daemon restarts.
- **C6 What was really used** is read from the provider's answer. When the answer doesn't say, it counts as standard.
- **C7 Other errors** follow P1.3 E, with its waits.
- **C8 The skeptic's model unavailable** (S26): the skeptic runs on the dream model, and the note says so.
- **C9 The meter.** Each call is a meter row with the role `dream` or `dreamSkeptic`, the run id as its owner, no chat, and the new field `tier`.

## `/dream now` (N)

- **N1** `dream.now {}` starts a run at once. It skips the hour, the idle time and the battery rule. It keeps consent, memory's state and the cap.
- **N2** It doesn't pause for keyboard or mouse input, since the user is there. It still pauses while a task runs.
- **N3** It answers `{ started: true }`, or one of: `notAnswered` (the app then shows the consent card), `off`, `alreadyRunning`, `memoryHeld`, `memoryUnavailable`, `capUsed`, `dreamStateUnavailable`.
- **N4** It doesn't use up the night's automatic run.
- **N5** `dream.status {}` answers `idle`, `waiting { why }`, `running { step }` or `paused { why }`, with the tokens used tonight and the cap. Changes are sent to every window. The screens are D10b's.

## Start at login (L)

- **L1** While dreams are on, svapna's daemon starts when the user logs in to Windows, through a value named `svapna` in the user's own Run key. No admin rights, no service, no scheduled task.
- **L2** The value is written when dreams are switched on, and checked at each daemon start. It is removed when they are switched off. If the user has disabled it in Windows' own startup settings, svapna leaves it that way.
- **L3** Only an installed svapna does this, never a dev build.
- **L4** The daemon starts with no window. After Quit daemon it stays stopped until the next login or until the app is opened.
- **L5** Uninstalling removes the value (launcher L6), but an update doesn't.

## Trial nights (T)

- **T1 The switch** is the environment variable `SVAPNA_DREAM_TRIAL=1`, read at daemon start. It is in no setting and no screen.
- **T2 A copy, not a dry run.** With the switch on, a run works on `<svapna home>\dream-trial\`, which holds its own `memory.git`, copied from the real one on the first trial night, and its own `dreams\`. Everything runs for real there: watermarks move, candidates gather a second source, memories get promoted. Real memory, real dream state and the agent never see any of it.
- **T3 Why.** A run that writes nothing at all would forget each night. Nothing that needs two sources or three days on the bench could then ever show up in five nights.
- **T4** Chats and task records are read from the real home, and nothing is written there but meter rows.
- **T5** Each night leaves `report.md` in its run folder, holding the note, each debate and what it cost. The candidates are also listed in `mark-first.md`, without their outcomes, so Paril can mark them before looking.
- **T6** Consent, the cap and the schedule hold as on a normal night.
- **T7** Switching the trial off leaves the folder. A developer deletes it by hand.

## Changes elsewhere (PV)

- **PV1 P1.3.** `CallRequest` gains `tier` (`standard` by default, or `flex`) and `max_output_tokens`. An error says when flex was refused for load and when it isn't offered. `Usage` gains the tier that served the call.
- **PV2 P1.2 U1.** Meter rows gain `tier`, null when unknown. Older rows read as null.
- **PV3 winsys** gains: time since the last input in this session, mains or battery, the power request, wake and power notifications, and the Run value.
- **PV4** The two new methods join the protocol and the relay's allow-list.

**To check with one live call before PR1:** the exact name of the flex field on `generateContent`, where the answer names the tier it used, and what a key without flex gets back. Google's page (read 22 Dec 2026) shows them for the newer Interactions API only. It costs a few cents, so it needs Paril's yes.

## Interfaces (I)

- Pure, in `svapna-dream`: `due(facts) -> start | wait { until, why } | no { why }`, `Budget` (`reserve`, `settle`, `left(phase)`), `night_of(time)`.
- `Steps`: one trait with a method for each step of dreams.md section 4, filled by D2, D4, D5, D7 and D10a. The runner in `svapna-dream` calls them in order, and gives each the budget and the pause check.
- `Caller`: makes one budgeted call. Tests give scripted answers.
- The timer, the facts and the wiring live in `svapna-daemon`.
- **Diagnostics.** One line for each start, pause, resume and end of a run with the reason, and one per call with role, tier, tokens and time. Never any text from a prompt or an answer.

## Acceptance checks

Everything runs on the injected clock and with scripted facts and answers. No live call.

- **D6-A1 Due.** 21:59 and 22:00; the PC off for a night and for a week; two idle times in one night; a yes at 21:00 and at 23:00; a daylight-saving change in both directions; the clock set back.
- **D6-A2 Start rules.** Each condition of S3 failing alone, and turning true at 9 minutes 59 seconds and at 10 minutes. The timer fires no more often than S6 says over a simulated week.
- **D6-A3 Pause.** Input, a task or battery power at each step boundary. The call in flight is stored. Nothing pauses between steps 7 and 9.
- **D6-A4 Restart.** The daemon is ended during a call, between calls and in a pause. The run is resumed, no stored answer is paid for again, and the cut call counts in full.
- **D6-A5 Cap.** Property test: for any order of calls, sizes, unknown token counts and restarts, the night's total never passes the cap. Cap 0 makes no call. A `/dream now` after a full night answers `capUsed`.
- **D6-A6 Shares.** Reading stops at two thirds, and its leftover goes to the debates.
- **D6-A7 Tier.** Two refusals then success, three refusals, refusals that aren't in a row, flex not offered, an answer from the standard tier although flex was asked for.
- **D6-A8 No.** With `dreams.enabled` unset, `false` or damaged, no code path makes a call, `/dream now` included.
- **D6-A9 Start order.** `recover()` ends before the first connection and after memory's repair.
- **D6-A10 Windows.** On a real PC: the power request shows in `powercfg /requests` while a run works and is gone in a pause. The Run value comes and goes with the setting, a disabled one stays disabled, and a login shows no window.
- **D6-A11 Trial.** After three trial nights the real `memory.git` and `dreams\` are byte-identical, and a candidate from night one has gained a second source by night three.
- **D6-A12 Quit.** Quit during a run ends the daemon within 5 seconds.

## Not in D6

- What the steps do (D2, D4, D5, D7) and the prompts.
- The note, the card, the pages and their words (D10a, D10b).
- A quota setting.

## Must nots

- Never call a model before the user has said yes.
- Never pass the cap, whatever fails.
- Never wake a sleeping PC or keep one awake on battery.
- Never run two dreams at once.

## Choices for the reviewer

Each is written into the rules above with the default given here.

1. **T2.** "Write nothing" becomes "write to a copy", for the reason in T3.
2. **N1.** `/dream now` also skips the battery rule. Q13 names only the hour and the idle time.
3. **N4.** `/dream now` doesn't replace the night's own run, but shares its cap.
4. **B1.** Cached input counts in full, so the cap is simple and never too low.
5. **B8.** The 20% rule is built as a limit nobody passes yet, because svapna has no quota setting.
6. **L1.** Login start follows the dream setting instead of being on for everyone.
7. **S7 and O4.** The retry times and the 7 days are new numbers.
