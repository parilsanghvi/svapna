# Spec D6: when a dream runs, and what it may spend

**Status:** reviewed by an independent reviewer, 22 Dec 2026; every settled fix is applied and listed under "Settled by the reviewer". Paril approved it on 23 Dec 2026, with the merge of PR 282.

**Package:** D6 of V2.5 (issue #141). **Decided design:** [dreams.md](../deep-dives/dreams.md) sections 4 and 10, Q13 (a), Q14 (b) with the cap, Q15 (a) and (a), Q22 (a), items S7, S12, S13 and S26. **Builds on:** [D1](d1-dream-state.md) (`recover`, `begin`, `trim`), P1.1 (one daemon, shutdown), P1.2 (config C, usage U), P1.3 (provider, errors E, timeouts G7), the launcher spec (L5, L6).

## What this package delivers

- A dream starts by itself, once a night, when nobody is using the PC, and steps aside when someone comes back. When svapna may not keep the PC awake, it can also work by day while svapna is open (S8).
- It never spends more than the night's cap, and never spends anything before the user has said yes.
- After a restart, dream state is repaired before anything else touches it.
- `/dream now` starts one by hand.
- A developer switch runs whole nights on a copy, so Paril can judge five of them before anything is switched on.

D6 builds the frame. The steps inside it (reading, debating, scoring, building) come from the other packages. Until they exist, a run has nothing to do.

**PRs:** PR1 is B, C and PV (budget, calls, provider). PR2 is ST, S, P, N and L. PR3 is T.

## Start-up (ST)

- **ST1** The pipe, the chats and the resumes don't wait (M4 UP1). Once memory's own start steps have ended (M1 K), a worker calls D1's `recover()`. No dream, memory write or cleaning after a chat delete comes before its first answer. The chat itself is deleted at once (D10a CD4). A failure stops dreams and nothing else.
- **ST2** The worker calls it again after each later change of memory's state, and before each run. M1's listener itself never calls D1 (D1 C2).
- **ST3** `trim(now)` is called once after each finished run.

## When a run starts (S)

- **S1 The night.** A night starts at 22:00 local time and lasts until the next 22:00. It has had its automatic run once one ended in it, applied or `empty`. A call counts for the night it is sent in, by the clock and zone of that moment. A run begun with `/dream now` is never the night's automatic one, whoever finishes it.
- **S2 Due.** A run is due when dreams are on (O1) and the night hasn't had its automatic run. So a night missed because the PC was off is made up at the first idle time of the next day. A yes makes the current night due, if it hasn't had its run.
- **S3 Start.** A due run starts once all of this has held for 10 minutes: no keyboard or mouse input in the user's Windows session; no task running or queued; and mains power. A PC with no battery counts as mains. A task that waits for the user's answer doesn't count as running.

  Time asleep doesn't count: on waking, the 10 minutes start again, and so they do when the daemon starts. When Windows can't tell mains from battery, a PC with a battery counts as on battery. With `dreams.keep_awake` on (O1), P4's power request is already held while a run is due and only the idle time is missing.
- **S4 Memory first** (S7). With memory on hold or unavailable the run doesn't start. Nor does it while a purge waits (D10a CD4) or a model's provider isn't in the user's yes (D10a CO5). The reason is kept for the note.
- **S5 A run already open** (D1 R1) is resumed instead of a new one, under the same rules. One that began more than 7 days ago is dropped (`cancelled`) and a new one begins, so a run that can't be built doesn't stop dreams for good.
- **S6 No polling.** The daemon keeps one timer for dreams. While no run is due it is set for the next 22:00, or for 05:00 when a note (D10a NO7) waits for it. While one is due, it is set for the earliest time S3 or S8 could hold, worked out from the last input. It never waits more than an hour, so a changed clock is noticed, and none is set while memory isn't `ok` or dreams are off or not answered, but for a note that waits for its 05:00. It is worked out again when the PC wakes, when the power changes, when a window of svapna connects or goes, when a task ends, when memory's state changes, and when dreams are switched on or off.
- **S7 Failed nights.** A run that stops because of an error (not a pause) is tried again after 1 hour, then after 3 hours, then the next night. The count is kept in memory only, so a restart begins it anew.
- **S8 When svapna may not keep the PC awake.** Windows 11 puts most plugged-in laptops to sleep after 5 minutes, so the 10 minutes of S3 never come there. So with `dreams.keep_awake` off, a run that is due may also work between 05:00 and 22:00 local time for as long as a window of svapna is connected (the app, which says so with `window.open` after its handshake; never a command or an agent's job), on mains power and with no task running or queued. It doesn't wait for idle time. It pauses for a task, battery power and memory, not for the user's input, and goes on as soon as that ends. When the last window goes, or 22:00 comes, S3 counts again: the run pauses with `input` until it holds. It never does so in the night (S1) of the user's yes, also of a later one: the first dream shouldn't start while svapna is being set up. With the setting on, S3 is enough and S8 doesn't apply.

## While it runs (P)

- **P1 Pause.** Before each request to the model and between steps the run looks at four things: input in the last minute, a task running or queued (S3's rule), battery power, and memory not `ok` (S7 of dreams.md). If any is true it pauses; under S8 the user's input doesn't count. A call already sent is allowed to finish, and its answer is stored (D1 R4).
- **P2 Carry on.** A paused run goes on once S3 or S8 holds again.
- **P3 The commit isn't interrupted.** Steps 7 to 9 (build, commit, note) don't pause. They make no model call.
- **P4 Awake.** Only with `dreams.keep_awake` on; with it off, svapna never asks Windows for this, for `/dream now` neither. While the run is working on mains power, the daemon holds a Windows power request that stops the PC from going to sleep by itself. It is dropped at once on battery, for a task, on hold and at the end. In a pause that waits only for the idle time it is held, as in S3; else a laptop would fall asleep after a short visit of the user and the run would never end. It never turns the screen on, never wakes a sleeping PC, and doesn't stop the user from putting it to sleep. When they do, the request ends; a working run takes it again on waking.
- **P5 Quit, update, crash.** A dream isn't a running task, so it never blocks Quit or an update (P1.1 L3). The daemon drops the call it is waiting for, and the run is resumed later. The dropped call counts against the cap in full (B4). The pipe is held until the dream's thread has ended (as in O6 S1), and the whole exit takes at most 5 seconds; then the process ends as in a crash. So two daemons never write memory at once.
- **P6 Light.** Zero-token work runs on a thread of its own at below-normal priority. The commit runs at normal priority, since tasks wait for memory's lock.

## Consent and settings (O)

- **O1** These keys join `config.toml` (P1.2 C):

  | Key | Values | Unset |
  |---|---|---|
  | `dreams.enabled` | `true`, `false` | not answered yet: no run starts |
  | `dreams.nightly_tokens` | 0 to 5,000,000 | 150,000 |
  | `dreams.keep_awake` | `true`, `false` | off |
  | `models.dream`, `models.dreamSkeptic` | a model name | C1 |

- **O2** Two more keys, `dreams.agreed` and `dreams.agreed_at`, hold the providers and the time of the user's last yes (S8). Only `dream.consent` writes them (D10a CO5). A value that isn't valid counts as unset, with the usual warning, a damaged `nightly_tokens` as 0, and a damaged `keep_awake` as off. When only the time of the yes is missing or damaged, the yes stands and counts as an old one. So a broken file can switch dreams off, never on, and never raise the cap. A model name that isn't valid counts as C1's default.
- **O3** `nightly_tokens = 0` keeps the zero-token steps and makes no model call.
- **O4** Turning dreams off during a run stops it at the next point where it could pause. The run is kept for S5's 7 days.
- **O5 At once.** The daemon reads `config.toml` only at start, so one D6 call writes `dreams.enabled` and switches the scheduler, an open run and the Run value in the same moment. `keep_awake` counts at once too, and S6's timer is worked out again. If the file can't be written, a no still holds until the next start and a yes doesn't count; both answer with the error. D10a's `dream.consent` and settings use it. The card, its words and the page belong to D10a and D10b.

## Budget (B)

- **B1 What counts.** All tokens of all dream calls that night: input, cached input included, and output, thinking included. A `/dream now` run shares the night's cap.
- **B2 Before a request.** The run reserves the input, counted by the provider (`countTokens`, P1.3 E3), plus the output limit. If counting fails, P1.3's estimate is used. Counting sends the text too, so consent, pause and a cap of 0 hold for it as for any request. A request whose reservation doesn't fit isn't sent.
- **B3 Every call has an output limit,** sent to the provider and covering thinking. The packages that own the prompts set it.
- **B4 After a request** the reservation is replaced by what the provider reported. An error status, or a connection that was never made, costs nothing. A timeout, a cut stream, a crash or an answer that names no usage counts in full. A blocked, cut or badly formed answer costs what was reported. Anything reported above the reservation counts too, and ends the model steps for the night: that is the only way the cap can be passed, by one count that was off.
- **B5 Kept across restarts.** Before each request a line `spend:<n>` with the night, the phase (`read` or `debate`) and the reservation goes into the run's trace, flushed to disk. `spend:<n>:done` holds the real cost. The night's spending is the sum over all runs, dropped ones too (D1 `spent(night)`). A night in which dreams were started fresh counts as full (D1 SF4). A line without its `done` counts in full. If a line can't be written, the model steps end for that night.
- **B6 Shares** (S13). Reading and grouping may use up to two thirds of the cap. The rest, and whatever reading left over, goes to debates and promotion checks, in the order of dreams.md section 4.
- **B7 Out of budget** ends the model steps, with a line `spend:end:<night>` in the trace. A run that goes on the next night reads on with that night's budget. The zero-token steps still run, the night counts as finished, and what wasn't read is read the next night.
- **B8 The user's quota** (S12). svapna has no quota setting, so nothing is built for it here. S12's limit comes with that setting.
- **B9 The provider says no.** On `quotaExhausted`, `authFailed` or `modelNotFound` from the dream model, the model steps of that run end as in B7, and the note gives the reason. `/dream now` may try again the same night, since the user may have fixed the key. From the skeptic's, C8 applies.

## Calls (C)

- **C1 Models.** `models.dream` defaults to the main model. `models.dreamSkeptic` defaults to the strong judge's model when that is a different model, else to the dream model.
- **C2 One call at a time.**
- **C3 Flex.** Every dream call asks for the flex tier, at half price, with `"serviceTier": "flex"` at the top level of the `generateContent` body. Flex may take up to 15 minutes, so a flex call waits 15 minutes for its first byte.
- **C4 Refused under load.** Flex answers 503 or 429 when it is full. The run waits 30 seconds, then 2 minutes. After three refused requests in a row the rest of the run uses the standard tier. The next run starts with flex again.
- **C5 Not offered.** Any 400 to a flex request, except `authFailed`, is sent once more at the standard tier. If that works, flex isn't offered for this key and model. This is remembered until the key or model changes or the daemon restarts.
- **C6 What was really used** is read from `usageMetadata.serviceTier` in the provider's answer, `flex` or `standard`. The header `X-Gemini-Service-Tier` says the same and isn't read. When the answer doesn't say, it counts as standard. The meter's `tier` is then `standard` too; it is null only for calls that aren't a dream's. A failed request has a row with null tokens.
- **C7 Other errors.** A dream call is one HTTP request, without P1.3's own retries. The run does the waiting, with P1.3 E's waits, and repeats P1 and B2 before each new request. After three other errors in a row, S7 applies. Only an answer ends this row and C4's, so refusals and errors that take turns can't go on for ever. A wait of more than 300 seconds asked by the provider is S7 at once. `invalidRequest` and `requestTooLarge` are about one call: the step takes it as a failed part (D4 RD6, D5 DB7), and S7 applies only when two different calls in a row fail so.
- **C8 The skeptic's model unavailable** (S26): the skeptic runs on the dream model for the rest of the run, and the note says so. That holds for B9's three errors and for a provider the yes doesn't name (D10a CO5).
- **C9 The meter.** Each call is a meter row with the role `dream` or `dreamSkeptic`, the run id as its owner, no chat, and the new field `tier`.

## `/dream now` (N)

- **N1** `dream.now {}` starts a run at once. It skips the hour, the idle time and the battery rule. It keeps consent, memory's state and the cap.
- **N2** A run working for `/dream now` pauses only for a task or for memory, and goes on as soon as that ends. The wish doesn't survive a restart: the open run then follows S2 and S3. Nor does it survive an error: the run that failed follows S7, or a new `/dream now`.
- **N3** It carries on a paused run if there is one. It answers `{ started: true }`, or one of: `notAnswered` (the app then shows the consent card), `off`, `alreadyRunning` (only when one is working; it then goes on as a `/dream now` run and doesn't pause for the user's input), `providerNotAgreed` (D10a CO5), `purgeWaiting` (D10a CD4), `memoryHeld`, `memoryUnavailable`, `capUsed`, `dreamStateUnavailable`. The first that fits counts. `capUsed` is given once tonight's model steps ended for the budget, when nothing is left, and always with a cap of 0. While a task runs it answers `started`, and waits.
- **N4** It doesn't use up the night's automatic run.
- **N5** `dream.status {}` answers `idle`, `waiting { why }`, `running { step }` or `paused { why }` (`input`, `task`, `battery`, `memory`, `retry`, `off`, `provider`, `purge`; with `retry` also `next`, the time of the next try), with the tokens used tonight and the cap. Changes are sent to every window. The screens are D10b's.

## Start at login (L)

- **L1** While dreams are on, svapna's daemon starts when the user logs in to Windows, through a value named `svapna` in the user's own Run key. No admin rights, no service, no scheduled task.
- **L2** The value is written when dreams are switched on, and at each daemon start it is written again only if it is missing or points elsewhere. It is removed when they are switched off. If the user has disabled it in Windows' own startup settings, svapna leaves it that way.
- **L3** Only an installed svapna does this, never a dev build: the running program lies in the uninstall key's `InstallLocation`, and `SVAPNA_HOME` isn't set.
- **L4** The daemon starts with no window. After Quit daemon it stays stopped until the next login or until the app is opened.
- **L5** Uninstalling removes the value (launcher L6), but an update doesn't.

## Trial nights (T)

- **T1 The switch** is the environment variable `SVAPNA_DREAM_TRIAL=1`, read at daemon start. It is in no setting and no screen. Until the PR that switches dreams on, a constant in the code stops a daemon without this variable from starting any run and from writing the Run value. Else a restart during the trial would dream on the real memory. Once dreams are switched on, the variable is ignored with a line in the log.
- **T2 A copy, not a dry run.** With the switch on, a run works on `<svapna home>\dream-trial\`, which holds its own memory and its own `dreams\`. On the first trial night `memory.git` and `memory.state.json` are copied together, under M1's lock while the real memory is `ok`, into a temporary folder that is then renamed. ST1 and S4 look at the copy; while there is none yet and the real memory isn't `ok`, no run starts. Everything runs for real there: watermarks move, candidates gather a second source, memories get promoted. Real memory, real dream state and the agent never see any of it. A chat deleted meanwhile isn't removed from the copy.
- **T3 Why.** A run that writes nothing at all would forget each night. Nothing that needs two sources or three days on the bench could then ever show up in five nights. Five nights still can't show behaviours, which take about ten days, or rewards and blame, since the agent never sees the copy.
- **T4** Chats and task records are read from the real home, and nothing is written there but meter rows.
- **T5** Each night leaves `report.md` in its run folder, holding the note, each debate and what it cost. The candidates are also listed in `mark-first.md`, without their outcomes, so Paril can mark them before looking. A candidate is listed on its first night only. The report has the outcome of every candidate so far, so that one stored on a later night is seen too.
- **T6** Consent and the schedule hold as on a normal night.
- **T7** Switching the trial off leaves the folder. A developer deletes it by hand.
- **T8 The yes and the settings** (Paril, 29 Dec 2026). A trial reads them once at daemon start from `<svapna home>\dream-trial.toml`, in the form of `config.toml`'s `[dreams]`. Without the file, or without a yes in it, nothing is sent. The real `config.toml` is never written for it, so nothing has to be taken back. The models are the real config's. What is changed in the app during a trial is stored as always, but only a no and the end of `keep_awake` reach the trial.
- **T9 The money** (Paril, 29 Dec 2026). A trial night uses at most 80,000 tokens, or fewer if the file says so. After ten nights in which a model was asked, runs called off included, no run starts any more. Ten nights of nothing but output at the full price are $6.
- **T10 The key** (Paril, 29 Dec 2026). A trial's dreams use the key in `GEMINI_API_KEY`, read once at daemon start, and never the app's own. Everything else uses the app's own and never that one. Without it there is no trial. While the trial runs, it counts as a key svapna holds: the agent's commands don't see it, and it is taken out of what dreams send and store.

## Changes elsewhere (PV)

- **PV1 P1.3.** `CallRequest` gains `tier` (`standard` by default, or `flex`) and `max_output_tokens`. A call can be made with no retries and with its own limit for the first byte, which is fixed at 300 seconds today. An error says when flex was refused for load. `Usage` gains the tier that served the call.
- **PV2 P1.2 U1.** Meter rows gain `tier`, null when unknown. Older rows read as null.
- **PV3 winsys** gains: time since the last input in this session, mains or battery, the power request, wake and power notifications, time asleep, and the Run value.
- **PV4** `dream.now` and `dream.status` join the protocol and the relay's allow-list. The notification of a change is `dream.status` too. `window.open {}` joins the protocol alone: the app's relay sends it by itself after each handshake, and the window counts until its connection ends (Paril, 25 Dec 2026).

**Checked live, 23 Dec 2026,** with `gemini-helium` and one paid key, under a cent. The field and both places above were seen in real answers; Google's page shows the request field for its newer Interactions API only. An unknown tier word gives 400 `INVALID_ARGUMENT`, and so does the field inside `generationConfig`. The flex answer took 55 seconds for 13 tokens, the standard one 2.4. Not seen: what a key without flex gets, and a refusal under load; C4 and C5 handle both by status code.

## Interfaces (I)

- Pure, in `svapna-dream`: `due(facts) -> start { way } | wait { until, why } | done { until } | off`, `timer(facts)`, `go_on(facts, way) -> way | pause`, `stay_awake(facts, working)`, the answer of `/dream now`, `Budget` (`reserve`, `settle`, `left(phase)`), `night_of(time)`.
- `Steps`: one trait with a method for each step of dreams.md section 4, filled by D2, D4, D5, D7 and D10a. Steps 7 to 9 are one method, since D1 makes them happen as one (C4). The runner in `svapna-dream` calls them in order, and gives each the budget and the pause check.
- `Caller`: makes one budgeted call. Tests give scripted answers.
- The timer, the facts and the wiring live in `svapna-daemon`.
- **Diagnostics.** One line for each start, pause, resume and end of a run with the reason, and one per call with role, tier, tokens and time. Never any text from a prompt or an answer.

## Acceptance checks

Everything runs on the injected clock and with scripted facts and answers. No live call.

- **D6-A1 Due.** 21:59 and 22:00; the PC off for a night and for a week; two idle times in one night; a yes at 21:00 and at 23:00; with `keep_awake` off, a window at 04:59, 05:00 and 21:59, in the night of the yes, and with the time of the yes missing; a daylight-saving change in both directions; the clock set back; a night with nothing to read isn't started twice; a run begun on Monday and resumed on Tuesday, with each call in its own night.
- **D6-A2 Start rules.** Each condition of S3 failing alone, and turning true at 9 minutes 59 seconds and at 10 minutes. Waking after 8 hours asleep. A task that has waited for an answer for two days. The timer fires no more often than S6 says over a simulated week.
- **D6-A3 Pause.** Input, a task or battery power at each step boundary. The call in flight is stored. Nothing pauses between steps 7 and 9.
- **D6-A4 Restart.** The daemon is ended during a call, between calls and in a pause. The run is resumed, no stored answer is paid for again, and the cut call counts in full.
- **D6-A5 Cap.** Property test: for any order of calls, sizes, unknown token counts and restarts, the night's total never passes the cap, unless the provider reports more than it counted, and then no further request is sent. Cap 0 makes no call. A `/dream now` after a full night answers `capUsed`.
- **D6-A6 Shares.** Reading stops at two thirds, and its leftover goes to the debates.
- **D6-A7 Tier.** Two refusals then success, three refusals, refusals that aren't in a row, flex not offered, an answer from the standard tier although flex was asked for.
- **D6-A8 No.** With `dreams.enabled` unset, `false` or damaged, no code path makes a call, `/dream now` included.
- **D6-A9 Start order.** The pipe answers while `recover()` still runs; a dream, a memory write and the cleaning after a chat delete wait for its first answer; the chat itself goes at once.
- **D6-A10 Windows.** On a real PC: with `keep_awake` on, the power request shows in `powercfg /requests` while a run works and is gone in a pause; with it off there never is one. The Run value comes and goes with the setting, a disabled one stays disabled, and a login shows no window.
- **D6-A11 Trial.** After three trial nights the real `memory.git` and `dreams\` are byte-identical, and a candidate from night one has gained a second source by night three.
- **D6-A12 Quit.** Quit during a run, and during its commit, ends the daemon within 5 seconds, and the next daemon never overlaps it.
- **D6-A13 Off means off.** A no during a call, a pause and a wait: nothing more is sent, with no restart in between.
- **D6-A14 Errors.** Ten offline tries cost nothing. Three other errors in a row lead to S7. A run whose build always fails is replaced after 7 days.
- **D6-A15 Before the switch-on,** a daemon without the variable starts no run and writes no Run value, whatever the config says.

## Not in D6

- What the steps do (D2, D4, D5, D7) and the prompts.
- The note, the card, the pages and their words (D10a, D10b).
- A quota setting.

## Must nots

- Never call a model before the user has said yes.
- Never pass the cap, whatever fails.
- Never wake a sleeping PC, or keep one awake on battery or without the user's yes to it.
- Never run two dreams at once.

## For Paril

- **D6-P1 Laptops that go to sleep.** Windows 11 now puts most laptops to sleep after 5 minutes on mains, before the 10 idle minutes are over. So a dream would hardly ever run at night.
  - (a) From 22:00, while a dream is due, svapna keeps a plugged-in PC awake for those 10 minutes and for the run, then lets it sleep.
  - (b) It never keeps the PC awake before a run. Dreams then mostly run in idle moments of the day.
  - **Paril, 23 Dec 2026,** in their own words: "If user wants else we run it at silent time or whenever next window opens. Review questions go on the next day only." So it is the user's choice, off unless they tick it (O1, D10a CO2). The second sentence is D10a NO7.
- **D6-P6 What "whenever next window opens" means** (S8). Without the tick, a laptop that sleeps after 5 minutes never has 10 idle minutes, by night or by day.
  - (a) svapna's own window: from 05:00 on, a due dream works in the background while svapna is open, on mains, and steps aside for every task.
  - (b) The next stretch of quiet time, and nothing more. Such a laptop then dreams only with `/dream now`.
  - **Recommended: (a),** by Fable and the planner. This spec is written for it.
  - **Paril, 23 Dec 2026: (a).**
- **D6-P2 The trial works on a copy.** You decided on a "write nothing" mode. A run that keeps nothing forgets each night, so nothing that needs two mentions could show up in five nights.
  - (a) Write everything to a separate copy that neither svapna nor the agent uses.
  - (b) Keep nothing, and judge each night alone.
  - **Recommended: (a).**
  - **Paril, 23 Dec 2026: (a).**
- **D6-P3 `/dream now` on battery.** You decided that it skips the hour and the idle time.
  - (a) It also skips the mains rule, since you asked for it.
  - (b) It waits for mains.
  - **Recommended: (a).**
  - **Paril, 23 Dec 2026: (a).**
- **D6-P4 Starting with Windows** (L1). When dreams are on, svapna's background program starts at login, without a window. Without it, a night after a restart is missed.
  - (a) On together with dreams, and off with them.
  - (b) A separate switch.
  - **Recommended: (a).** Updating by hand then means quitting it first.
  - **Paril, 23 Dec 2026: (a).**
- **D6-P5 One small paid check** before the code: which field asks for the half-price tier, and how the answer names the tier. A few cents.
  - **Paril, 23 Dec 2026: yes, and it is made (C3).**

For information: after a yes, the first dream can run the same day.

## Settled by the reviewer

An independent reviewer, 22 Dec 2026, open to Paril's veto.

- **D6-G1** `/dream now` doesn't replace the night's own run, but shares its cap (N4).
- **D6-G2** Cached input counts in full (B1).
- **D6-G3** The 20% rule waits for a quota setting (B8).
- **D6-G4** Failed nights are tried again after 1 and 3 hours (S7), and an open run lives at most 7 days (S5).
- **D6-R1** Off takes effect at once (O5).
- **D6-R2** One HTTP request, one reservation (C7, B2), and errors that cost nothing count as nothing (B4).
- **D6-R3** Spending is added up over all runs of a night (B5).
- **D6-R4** Start-up doesn't wait for dreams (ST1).
- **D6-R5** Two daemons never write memory at once (P5).
- **D6-R6** Until the switch-on, only the trial can dream (T1).

Fable checked the rules from Paril's answers on 23 Dec 2026:

- **D6-S1** Keeping the PC awake is off unless ticked, and `/dream now` follows it (P4).
- **D6-S2** S8 looks at a connected window, not at the moment one opens, and never in the night of the yes.

The test author's 29 questions were settled by the planner the same day, inside these rules. The ones that matter most: one bad piece of a chat no longer ends every night (C7), a short visit doesn't let the laptop fall asleep in the middle of a run (P4), and errors that take turns end (C7).
