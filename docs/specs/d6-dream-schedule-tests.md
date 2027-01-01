# D6 when a dream runs, and what it may spend: test cases (written from the spec, before any code)

Test agent, 22 Dec 2026. Source: `docs/specs/d6-dream-schedule.md` as updated on 22 Dec with the answers to this document's questions and on 23 Dec with Paril's to D6-P1 to D6-P5, with [dreams.md](../deep-dives/dreams.md) sections 4 and 10, [d1-dream-state.md](d1-dream-state.md) (R, C, X, I), [d5-debate.md](d5-debate.md) (DB), [d10a-note-and-undo.md](d10a-note-and-undo.md) (CO, CD4), P1.1 (L), P1.2 (C, U, S40), P1.3 (G7, E), M1 (K), M4 (UP) and the launcher spec (L). No Rust or TypeScript code was read, and nothing was built or run.

**What must hold for the user.** Four promises, and every case serves one of them:

1. No model is called before they said yes, and none after they said no.
2. A night never costs more than its cap.
3. A dream never gets in the way: not of a task, not of the user, not of a battery.
4. It really runs on a normal laptop: at night when the user lets svapna keep the PC awake, else by day while svapna is open.

The 35 questions and their rulings are listed under [Answered](#answered). `spend:end` in the cases stands for the line `spend:end:<night>`.

## Conventions used by every case

The conventions of [d1-dream-state-tests.md](d1-dream-state-tests.md) hold here: the tags [U], [P], [S], [I] and [R], **heavy**, the rules for all cases ($0, the paused clock FC, no real svapna home), the watchdog, and its helpers **HG**, **DSI**, **SEAM-FS**, **SEAM-GATE**, **SEAM-RNG** and **SNAP**. Only the differences are listed.

- **[U]** is a library test of `svapna-dream`, or of the daemon's dream scheduler with scripted facts. It needs git only where a run commits to memory.
- **[I]** also covers the whole daemon: **DD**, a `TestDaemon` child on a temporary home with pipe clients A and B, the fake transport and scripted facts. A few cases use real Windows and say so.
- **TR** is `<CARGO_TARGET_TMPDIR>\svapna-lab\d6\<test name>-<n>` on the E: Dev Drive, with D1's guard.
- Clock times are local, `Asia/Kolkata`, on FC. "Tue 22:05" is 22 Dec 2026, 22:05:00. **N21** is the night from Mon 21 Dec 22:00 to Tue 22 Dec 22:00, **N22** the next one, and so on. Mon is 21 Dec.
- Random waits (P1.3 E2) are fixed at 0 by SEAM-RNG, unless a case tests the wait.
- **MN1** to **MN4** are the spec's "Must nots" in their order.

**Rules for cases on real Windows.** They never sign out, sleep, restart or change a power plan. They use a temporary home, and in the registry only values named `svapna-lab-<random>`. T-D6-50 is the one exception, on a CI runner only. A guard removes these values at the end, also when the case fails, and the next run first removes leftovers of that name. Before and after, all other values of the touched keys are compared. What needs more is under [Checks by hand](#checks-by-hand).

**Helpers**

- **FACTS**: scripted facts with a time each: last input, tasks (running, queued, waiting for the user), mains or battery, asleep and awake, memory's state. Unless a case says otherwise: dreams on (`enabled = true` with a stored yes that names the provider, D10a CO5), memory `ok`, mains since Monday, no task, awake, `dreams.keep_awake` off as when unset, no window of svapna connected (the pipe clients A and B count as windows only where a case says so), last input at 21:55 each day, N21 has had its run on Mon 22:30, no open run.
- **SLEEPER**: a fake laptop. It falls asleep 5 minutes after the later of the last input and the end of the last power request. While asleep nothing runs and FC's monotonic part stands still.
- **TF**: the fake transport under the real provider client. It answers from a script and records every HTTP request with its time, kind, model, tier and output limit. A **request** is a `generateContent` request. A **count** is a `countTokens` request, listed apart.
- **PW**: the log of power requests, with the time each was taken and dropped, and its kind.
- **STEPS**: a stand-in for the `Steps` trait. Each step logs its start and end, and steps 2, 4 and 5 make the scripted calls. An answer takes 2 minutes and an error none, unless said.
- **SPENT(n)**: D1's `spent(night)`. **TRUE(n)**: the same sum worked out by the test from TF's log and B4's rules, never from svapna's files.

**Answers** TF can give: `ok i+o` (input and output reported), `full` (flex refused for load: 503, or 429 without a quota), `500`, `offline` (no connection is made), `timeout`, `cut` (the stream ends in the middle), `400`, `badKey` (400 with `API_KEY_INVALID`), `404`, `day` (429 for a per-day quota).

**The standard calls.** The cap is 150,000, so the reading share is 100,000.

| Call | Phase | Input counted | Output limit | Reserved | Reported | Cost |
|---|---|---|---|---|---|---|
| r1 | reading | 18,000 | 16,000 | 34,000 | 18,000 + 9,000 | 27,000 |
| r2 | reading | 20,000 | 16,000 | 36,000 | 20,000 + 10,000 | 30,000 |
| r3 | reading | 19,000 | 16,000 | 35,000 | 19,000 + 5,000 | 24,000 |
| r4 | reading | 5,000 | 16,000 | 21,000 | 5,000 + 2,000 | 7,000 |
| g1 | grouping | 4,000 | 8,000 | 12,000 | 4,000 + 1,000 | 5,000 |
| a | debate | 3,000 | 8,000 | 11,000 | 3,000 + 4,000 | 7,000 |
| s | debate | 4,500 | 8,000 | 12,500 | 4,500 + 3,500 | 8,000 |
| v | debate | 6,000 | 8,000 | 14,000 | 6,000 + 5,000 | 11,000 |

- One **debate** is a, s, v: 26,000. As D5 DB5 asks, STEPS begins one only when all three reservations fit: 37,500.
- **SHORT** is r1, g1 and one debate: 5 requests, 58,000 tokens, 10 minutes.
- **FULL** is r1 to r4, g1 and as many debates as the cap allows.

**Checked at the end of every [U] and [I] case**

- **YES**: TF saw no request and no count that was sent while `dreams.enabled` wasn't `true` or without a stored yes.
- **CAP**: for each night TRUE(n) is at most the cap, and SPENT(n) is never below TRUE(n). T-D6-32 and the overrun rows of T-D6-29 and T-D6-34 are the only exceptions.
- **ONE**: never two requests in flight, never two runs working, never two dream timers.
- **AWAKE**: with `dreams.keep_awake` off PW is empty from start to end. With it on, PW never holds a request on battery, while a task runs, while memory is on hold, or after the run's end. With dreams off it holds none once the call in flight is answered. It never asks for the screen.
- **PAID** and **WHOLE** as in D1, where a run stores or commits something.
- **QUIET**: every scripted prompt and answer holds a marker. No diagnostics line, status or meter row holds one.

---

## Which cases are automated where

PR1 (the budget and the calls paid from it) covers T-D6-29 to 43, 58 and 60 as far as `Budget`, `Caller`, the provider and the meter decide them. A test's name begins with its case number.

| Where | Cases |
|---|---|
| `crates/dream/tests/d6` | T-D6-29 to 43, 58 and 60, on the real provider client over TF |
| `crates/provider/tests/p1_3/dream.rs` | T-D6-29 n and o, 33, 36 (no key), 38 to 41, 58 b: the bodies, time limits and errors |
| `crates/store/tests/p1_2/usage.rs` | T-D6-41: the tier in the meter file |

Left for PR2, since they need the scheduler, the steps or the daemon: every answer of `/dream now` (T-D6-32, 35, 36, 60); S7's new tries and their clock times, and "the next night" by its timer (T-D6-36, 42, 43, 58); steps 6 to 9 and `applied`; the note input's reasons and counts (T-D6-32, 36, 37 h, 41, 43); the ten idle minutes after a pause (T-D6-39 a); the defaults of T-D6-37 a to g from the settings; the whole-daemon restart of T-D6-31; YES and AWAKE.

---

## Start-up (ST)

**T-D6-01 Start-up doesn't wait for dreams, and nothing overtakes the repair**
- Verifies: ST1, D6-A9, D6-R4
- Setup: DD on a home with a run in doubt whose memory commit was made. SEAM-GATE holds `recover()`. Tue 23:00, S3 has held for an hour, dreams are on.
- Steps: start DD; connect; `chat.get`; send a message that opens a task; then a `memory.*` write, a chat delete and `dream.now`. After 5 minutes on FC open the gate.
- Expect: the pipe, `chat.get` and the task answer while the gate is closed, and the chat itself is deleted at once. The write, the cleaning of dream state after the delete, and the dream wait: no new commit, no change in `dreams\`, no request. In the log `recover()` starts after M1's K has ended. After the gate opens, the run is applied first. The write and the cleaning follow, and the dream begins only after the cleaning (D10a CD4). Each happens once.
- Runs: [I].

**T-D6-02 A failed repair stops dreams and nothing else**
- Verifies: ST1, N3, S7
- Rows: a ledger with a bad middle line; a `meta.json` with `"v":2`; `candidates\` as a junction.
- Steps: start DD at Tue 21:00, let FC run to Wed 12:00 with S3 holding. Call `dream.now`. Send a message, write a memory, delete a chat. Then repair the file by hand and call `dream.now` again, with no restart.
- Expect: no request, no new run folder, PW empty. `dream.now` answers `dreamStateUnavailable`. Task and memory write work, and the chat is gone. After the repair the answer is `{ started: true }`.
- Runs: [I].

**T-D6-03 The repair runs again when it may help, and the trim runs once a run**
- Verifies: ST2, ST3, S6
- Steps, on one [U] scheduler with a logging D1:
  1. Memory goes `ok`, `held`, `ok`, `unavailable`, `ok`.
  2. A run starts at Tue 22:05 and ends `applied`. The next one ends `empty`. A third is paused, and a fourth attempt stops with an error.
- Expect: `recover()` is called after each of the four changes in step 1 and once right before each `begin`. It is called on the worker's thread, never inside M1's listener and never while M1's lock is held. `trim(now)` is called exactly twice in step 2: after `applied` and after `empty`, with FC's time. A `trim` that fails is one diagnostics line, and the run stays finished.
- Runs: [U].

## When a run starts (S)

**T-D6-04 Which night a time belongs to**
- Verifies: S1, I, D6-A1
- Rows for `night_of(time)`:

  | Zone | Time | Night begins |
  |---|---|---|
  | Asia/Kolkata | Tue 22 Dec 21:59:59 | Mon 21 Dec |
  | Asia/Kolkata | Tue 22 Dec 22:00:00 | Tue 22 Dec |
  | Asia/Kolkata | Wed 23 Dec 00:00 and 21:59:59 | Tue 22 Dec |
  | Europe/Berlin, clocks go back | Sun 25 Oct 2026 02:30, both times it happens | Sat 24 Oct |
  | Europe/Berlin | Sun 25 Oct 21:59:59 and 22:00 | Sat 24 Oct; Sun 25 Oct |
  | Europe/Berlin, clocks go forward | Sun 28 Mar 2027 03:00 | Sat 27 Mar |
  | Europe/Berlin | Sun 28 Mar 21:59:59 and 22:00 | Sat 27 Mar; Sun 28 Mar |

- Expect also: the night of 24 Oct lasts 25 hours and that of 27 Mar 23 hours. [P] 10,000 times over two years in both zones: later times never get an earlier night, and each night holds exactly one local 22:00.
- Runs: [U] + [P].

**T-D6-05 Due or not**
- Verifies: S1, S2, N4, I, D6-A1
- Setup: `due(facts)`, with S3 holding for hours in every row. "Ended" is the end of the last finished automatic run.

  | Row | Now | Ended before | Result |
  |---|---|---|---|
  | a | Tue 21:59:59 | Mon 22:30 | `wait` until Tue 22:00 |
  | b | Tue 22:00:00 | Mon 22:30 | `start` |
  | c | Wed 08:00, the PC was off since Tue 21:00 | Mon 22:30 | `start`, for N22 |
  | d | Wed 12:51 | Wed 12:50 | not due until Wed 22:00 |
  | e | Wed 03:00, the second idle time of the night | Tue 22:15 | not due |
  | f | Tue 22:07 | Tue 22:06, `empty` | not due |
  | g | Tue 21:00, dreams just switched on | never | `start`, for N21 |
  | h | Tue 22:00, after g's run ended at 21:20 | Tue 21:20 | `start`, for N22 |
  | i | Tue 23:00, dreams just switched on | never | `start`, for N22 |
  | j | Tue 22:40, a `/dream now` run ended at 22:35 | Mon 22:30 | `start` |
  | k | Tue 22:11, a run begun Tue 21:55 ended at 22:10 | Tue 22:10 | not due until Wed 22:00 |
  | l | Tue 22:40, a `now` run that the schedule carried on ended at 22:35 | Mon 22:30 | `start` |
  | m | Tue 22:40, tonight's run was dropped at 22:35 | Mon 22:30 | `start` |
  | n | Tue 23:00, dreams off, then on again | Tue 22:15 | not due |

- Expect: as in the table. Where a run isn't due the result says until when, never `start`.
- Runs: [U].

**T-D6-06 Each start condition alone, one second before and at 10 minutes**
- Verifies: S3, D6-P1, D6-A2
- Setup: a run is due since Tue 22:00. Everything has held since 20:00, but the row's fact turns good at 23:00:00.

  | Row | At 23:00:00 | 23:09:59 | 23:10:00 |
  |---|---|---|---|
  | a | the last key press | wait until 23:10 | start |
  | b | the last mouse move | wait | start |
  | c | the last task ends | wait | start |
  | d | mains is plugged in | wait | start |
  | e | the PC wakes after 8 hours asleep; the last input was at 14:55 | wait | start |
  | f | svapna's daemon starts | wait | start |

- More rows: input at 23:00 and mains at 23:04: start at 23:14:00. Mains lost for one second at 23:05:00 in row a: start at 23:15:01. A desktop with no battery: mains always holds. A laptop whose mains state Windows doesn't know: never starts. The wall clock is set 3 hours forward at 23:01 in row a: start 10 real minutes after the input, not at once.
- Expect: as in the table, with `dreams.keep_awake` on and off alike, and the `wait` names the condition that is missing. Without mains, or with a task running, it waits at most an hour (S6).
- Runs: [U].

**T-D6-07 What counts as a task**
- Verifies: S3, P1, D6-A2
- Rows, in any chat of any project, S3 otherwise holding: (a) a task streams; (b) a task runs a shell command; (c) a message is queued; (d) an interrupted task has its resume queued; (e) a task has waited two days for the answer to a permission prompt; (f) a task is stopped by the user and stays open; (g) a finished chat; (h) row e, and at 23:00 the user's answer comes from window B while no key was pressed on this PC.
- Expect: a to d block the start, and pause a run that works. e, f and g don't. In h the task runs again, so the run pauses before its next request and goes on 10 minutes after the task has ended or waits again.
- Runs: [U] for the rule, [I] for d, e and h.

**T-D6-08 Memory and a waiting cleaning come first**
- Verifies: S4, S6, P1, ST2, N3
- Steps: memory is `held` at Tue 21:50. FC goes to 23:30, with S3 holding since 22:05. At 23:30 the user acknowledges and memory is `ok`. Again with `unavailable`.
- Expect: until 23:30 no run folder, no request, no timer and no power request. `dream.status` is `waiting { memory }`. At 23:30 `recover()` runs first, then the run starts at once, since the 10 minutes have long held. The run's note input holds the reason "memory on hold" with its time.
- Row, a purge that waits (D10a CD4): a chat was deleted on Tue at 21:00 and `candidates\<PA>.json` is locked, so its cleaning can't be finished. No run starts at 22:05 or later, nothing is sent, and `dream.now` answers `purgeWaiting`. The lock goes at 23:20. At the timer's next firing, at most an hour later, the cleaning is done first and the run starts right after it. No request holds a word of that chat (Q29 for the status meanwhile).
- Runs: [U].

**T-D6-09 An open run is carried on, for 7 days**
- Verifies: S5, S7, D6-G4, D6-A14
- Setup: a run begins on Tue 22 Dec 22:05:00 and makes SHORT's five calls. Its build then always fails with `checkFailed`. Each night the last input is at 21:55.
- Steps: let FC run to Wed 30 Dec 12:00.
- Expect:
  - Attempts of this run: 22:05 (failing at 22:15), 23:15 and 02:15 in N22, then 22:05, 23:05 and 02:05 in each of N23 to N28, all with the same run id. That is 21.
  - On Tue 29 Dec at 22:05:00 the run is exactly 7 days old and is still carried on: attempt 22, which fails.
  - At 23:05:00 it is dropped with `cancelled`, and a new run begins in the same moment. Never are two runs open.
  - Requests: 5 in N22, none in N23 to N28, and 5 in N29 by the new run. SPENT is 58,000 for N22 and for N29, and 0 between.
- Runs: [U], needs git.

**T-D6-10 Where the timer is set**
- Verifies: S6, S7, S8, O5
- Rows, read right after the event in the first column:

  | Row | Event | The timer fires at |
  |---|---|---|
  | a | Tue 15:00, N21 done | 16:00 (never more than an hour) |
  | b | Tue 21:30, N21 done | 22:00 |
  | c | Tue 22:00 fires; the last input was 21:55:00 | 22:05:00 |
  | d | it fires at 22:05:00; the last input is now 22:03:20 | 22:13:20 |
  | e | due, on battery since 22:01, now 22:05 | 23:05 |
  | f | e, and mains comes at 22:30 | 22:40 |
  | g | due, a task runs, now 23:00 | 00:00 |
  | h | g, and the task ends at 23:12 | 23:22 |
  | i | a run failed at 22:20 | 23:20 |
  | j | it failed again at 23:30 | 00:30, 01:30, then 02:30, where the run starts |
  | k | memory becomes `held` | none |
  | l | the PC wakes at Wed 07:00, N22 not done | 07:10 |
  | m | dreams are switched off, or were never answered | none |
  | n | dreams are switched on at 23:00:00, the last input was 22:59:50 | 23:09:50 |
  | o | Tue 04:20, N21 done, and a note waits for 05:00 (D10a NO7) | 05:00 |
  | p | o, with no note that waits | 05:20 |
  | q | Wed 04:55, N22 not done, a window is connected, the last input was 04:54:50 | 05:00 (S8), not 05:04:50 |
  | r | q, with `keep_awake` on | 05:04:50 |
  | s | Wed 09:00, N22 not done, the user types, on mains: a window connects | at once |
  | t | s, but on battery; mains comes at 09:20 | 10:00, then at once at 09:20 |
  | u | s, but a task runs; it ends at 09:20 | 10:00, then at once at 09:20 |
  | v | Wed 04:30, a note waits for 05:00; dreams are switched off, or memory becomes `held` | 05:00, then none |
  | w | Wed 09:00, N22 not done, the user types, a window is connected; `keep_awake` is switched off | at once |
  | x | q, and `keep_awake` is switched on at 04:55 | 05:04:50 |

- Expect: as in the table, with one timer at any time.
- Runs: [U].

**T-D6-11 No polling, and a changed clock is noticed**
- Verifies: S6, S2, D6-A1, D6-A2
- Steps and expect:
  - **A quiet week**, Mon 21 Dec 22:00 to Mon 28 Dec 22:00: SHORT each night, the last input at 21:55. The timer fires at most 175 times: 25 a day (22:00, 22:05, each hour from 23:15 to 04:15, 05:00 for the note, and each hour from 06:00 to 21:00). There are 7 runs, each at 22:05.
  - **A busy evening**: input every 5 seconds from 22:00 to 02:00:00. It fires 26 times at most, and the run starts at 02:10:00.
  - **[P]** 1,000 random input patterns over one night: without another event it never fires more than twice in 10 minutes.
  - **The clock is set forward** at Tue 15:20 from 15:20 to 22:30, with the last input at 14:40 and no event from Windows. The run starts at the next firing, at most an hour of real time later.
  - **The clock is set back** at Wed 02:00 to Tue 21:00, after tonight's run ended at 22:15. No second run starts, not at 21:00, not at 22:00 and not at 22:15. The next one starts on Wed 22:05.
  - **The clock is set back** to Thu 17 Dec 12:00, a night with no run. A run starts once, and its calls count for N16.
  - **The zone changes** from `Asia/Kolkata` to `Europe/Berlin` on Tue at 23:00 local, after 57,000 tokens for N22. When Berlin reaches Tue 22:00, SPENT(N22) is still 57,000.
- Runs: [U] + [P].

**T-D6-12 Nights that fail**
- Verifies: S7, S5, B4, P4, D6-G4, D6-A14
- Setup: TF answers `500` to everything. The last input is at 21:55 each day. `keep_awake` is on.
- Steps: FC from Tue 22:00 to Wed 22:10.
- Expect: the run starts at 22:05, 23:05 and 02:05, then on Wed 22:05. It is the same run each time. N22 has 9 requests, three a try. SPENT(N22) is 0. Between the tries PW holds nothing.
- Rows, same steps:
  - a. the user types from 23:00 to 23:45: the second try is at 23:55;
  - b. `dream.now` at 22:30: it starts at once;
  - c. the build fails with `io`: the same three tries, and no answer is paid for again;
  - d. a run paused by input for 4 hours goes on under P2, and no failure is counted;
  - e. the daemon restarts at 22:20: the count starts again, so the next try is at 22:30.
- Runs: [U].

**T-D6-61 By day, while svapna is open**
- Verifies: S8, S1, S2, S3, S6, O2, D6-P6, D6-S2, D6-A1
- Setup: `keep_awake` off. A run is due since Tue 22:00. The user has typed without a break since Tue 21:00, so S3 never holds. Mains, no task. The yes is a week old. The days are Wed 23 and Thu 24 Dec.

  | Row | A window of svapna | What else | The run starts |
  |---|---|---|---|
  | a | connected since Tue 20:00 | | Wed 05:00:00, not at 04:59:59 |
  | b | connects on Wed at 04:59:00 | | 05:00:00 |
  | c | connects at 05:00:00 | | 05:00:00 |
  | d | connects at 09:00:00 | | 09:00:00 |
  | e | connects at 21:59:00 | | 21:59:00, for N22 |
  | f | connects at 22:00:00 | | not by S8 that night; Thu 05:00:00, for N23 |
  | g | as d | battery until 09:20:00 | 09:20:00, with no 10 minutes |
  | h | as d | a task runs until 09:20:00, or one is queued until then | 09:20:00 |
  | i | as d | a task waits for the user's answer | 09:00:00 |
  | j | as d | memory is `held` until 09:20:00 | 09:20:00, after `recover()` |
  | k | as d | a laptop whose mains state Windows doesn't know | never |
  | l | connected since Tue 20:00 | the PC wakes at 09:00:00 after a night asleep | 09:00:00 |
  | m | connects at 08:00 and goes at 08:30 | battery until 08:40 | never |
  | n | none all day | | never |
  | o | as d | `keep_awake` is on | never: S8 doesn't apply, and S3 never holds |
  | p | as d | tonight's run ended at 02:00 | not due until Wed 22:00 |
  | y | none, but a command of svapna's and an agent's job are connected to the daemon from 09:00 on | | never: only the app counts (Q34) |

- The night of the yes. A window is connected all the time, and the user types all the time:

  | Row | The yes | The first start by S8 |
  |---|---|---|
  | q | Tue 21:00, in N21 | Wed 05:00:00, for N22 |
  | r | Tue 23:00, in N22 | Thu 05:00:00, for N23 |
  | s | Wed 03:00, in N22 | Thu 05:00:00 |
  | t | Wed 14:00, in N22 | Thu 05:00:00 |
  | u | as t, and the daemon restarts on Wed at 16:00 | Thu 05:00:00, since `dreams.agreed_at` holds the time |
  | v | as t, and the user stops typing from 15:00 to 15:20 | S3 starts it on Wed at 15:10:00. The yes only holds back S8 |
  | w | a yes of last week; on Wed at 04:00 a no and at 04:10 a yes again | Thu 05:00:00: a later yes counts too (Q32) |
  | x | a yes of last week, and on Wed at 04:00 a new one for another provider | Thu 05:00:00 |

- Expect: as in the tables. PW is empty in every row but o.
- Runs: [U], u [I].

### Whole nights

**T-D6-13 A laptop that sleeps after 5 minutes, and svapna may keep it awake**
- Verifies: S3, P4, D6-P1, MN3
- Setup: SLEEPER, plugged in, `keep_awake` on. N21 is done. The user stops typing on Tue at 22:30:00. SHORT.
- Expect: PW holds one request from 22:00:00, when the run became due. The laptop is still awake at 22:40:00 and the run starts. It ends `applied` at 22:50, with 5 requests and 58,000 tokens. The request is dropped at 22:50, and the laptop is asleep at 22:55. It isn't woken again that night.
- Rows:
  - a. On battery all evening: PW stays empty, the laptop sleeps at 22:35, no run, no request.
  - b. The plug is pulled at 22:36: the power request ends at 22:36, the laptop sleeps at 22:41, no run.
  - c. The same laptop with dreams off: it sleeps at 22:35.
  - d. `keep_awake` off, or unset: PW stays empty, the laptop sleeps at 22:35, and there is no run that night (T-D6-63 has the next day).
- Runs: [U].

**T-D6-14 A laptop that was closed before ten**
- Verifies: S2, S3, S8, P4, MN3, D6-A1
- Setup: SLEEPER, plugged in, `keep_awake` on. The last input is on Tue at 21:40. A window of svapna is open whenever the PC is awake. SHORT.
- Expect: it sleeps at 21:45. Nothing wakes it at 22:00 or later: PW is empty and no wake timer is set. The user opens it on Wed at 08:00 and types until 12:30:00. From 08:00 PW holds a request, since the run is due and only the idle time is missing. The open window starts nothing, since S8 doesn't apply. The run starts at 12:40 and ends at 12:50, for N22. On Wed at 22:00 N23 is due as usual.
- Row: the user works on battery until 23:00 and plugs in at 23:02:00. PW is empty until 23:02:00. The run starts at 23:12:00.
- Row, `keep_awake` off: PW is empty all day. With the window the run starts at 08:00:00 and ends at 08:10, while the user types. Without a window it never starts on Wed: the laptop sleeps at 12:35, before the 10 minutes are over.
- Runs: [U].

**T-D6-15 A PC that was off for a week**
- Verifies: S1, S2, S5, S8, D6-A1
- Setup: `keep_awake` on. The last run ended on Mon 14 Dec at 22:15. The PC is off from Tue 15 Dec 21:00 to Tue 22 Dec 09:00. The user types from 09:00 until 12:30:00, and again from 13:00 to 21:50.
- Expect: exactly one run makes up for all missed nights, at 12:40, for N21. The next starts on Tue at 22:00:00, for N22. SPENT is 58,000 for each, and 0 for N15 to N20. No other run starts that day.
- Row: a run was left open that began on Tue 15 Dec at 08:00. At 12:40 it is 7 days and 4 hours old. It is dropped, and the run at 12:40 is a new one.
- Row, `keep_awake` off: a window connects on Tue at 09:05:00. The one run starts then and ends at 09:15, for N21, while the user types. The next starts at 22:00:00, for N22, as above.
- Runs: [U].

**T-D6-16 Begun on Monday, finished on Tuesday**
- Verifies: S1, S5, B5, D6-A1, D6-A4, D6-R3
- Setup: N21 has had no run. DD, with the calls r1, r2, r3, g1 and one debate.
- Steps:
  1. Mon 22:05 the run starts. r1 is answered at 22:07 and r2 is sent. The user is back at 22:08 and types on. r2 is answered at 22:09.
  2. Mon 22:40 the PC is shut down. Tue 22:30 it is started, and the user types until 22:41:00.
- Expect: the run pauses at 22:09 with both answers stored. On Tue it goes on at 22:51 with r3, the same run id, and ends at 23:01. TF saw 7 requests in all, r1 and r2 once each. SPENT(N21) is 57,000 and SPENT(N22) is 55,000. The reading share of N22 was a full 100,000. N22 has had its automatic run, N21 never gets one, and the next is due on Wed at 22:00.
- Row, a run at work at ten o'clock: a call is sent on Tue at 21:59:50 and answered at 22:00:40. It counts for N21, and its `done` line names N21. The next call, at 22:00:40, is reserved from N22's 150,000.
- Runs: [I].

**T-D6-17 The user comes back in the middle**
- Verifies: P1, P2, P4, S3, D6-A3, MN3
- Setup: SLEEPER, plugged in, `keep_awake` on, the last input on Tue at 22:50:00. The calls r1, r2, r3 and g1. r2 takes 4 minutes.
- Steps: the run starts at 23:00, and r2 is sent at 23:02. The user types from 23:03:00 to 23:30:00. At 23:40:30 the mouse is bumped once.
- Expect:
  - r2 isn't cut. Its answer comes at 23:06 and is stored and settled: 57,000. Then the run is `paused { input }`.
  - TF sees nothing from 23:02 to 23:40:00. There r3 is sent.
  - The bump is 90 seconds old when r3 is answered at 23:42, so the run doesn't pause. g1 follows, and the run ends at 23:44.
  - 4 requests, 86,000 tokens. The laptop didn't sleep between 23:30 and 23:40, because the power request was held while only the idle time was missing. It is asleep at 23:49.
- Runs: [U].

**T-D6-63 A laptop that sleeps after 5 minutes, and svapna may not keep it awake**
- Verifies: S8, S1, S2, P1, P2, P4, MN3, D6-P1, D6-P6, D6-S1
- Setup: SLEEPER, plugged in, `keep_awake` off. N21 is done. The user stops typing on Tue at 22:30:00. SHORT.
- Expect: the laptop is asleep at 22:35, and nothing wakes it. The user opens it on Wed at 08:00:00 and types until 12:30. A window of svapna connects at 08:05:00. The run starts at 08:05:00 and ends `applied` at 08:15, for N22, with 5 requests and 58,000 tokens, while the user types. It isn't paused once. No other run starts before Wed 22:00. PW is empty from start to end.
- Rows:
  - a. The user sends a message at 08:06, and its task runs until 08:30:00. r1 is answered at 08:07 and stored. g1 is sent at 08:30:00, and the run ends at 08:38.
  - b. The user leaves at 08:07:00. The laptop sleeps at 08:12, in the middle of the run. The user is back at 09:00 with the window still connected. The same run goes on at once, no answer that was stored is asked for again, and it ends `applied`.
  - c. No window of svapna is opened all day, and the user is never away for more than 4 minutes before the laptop is closed: no run and no request on Wed. `/dream now` on Thu works.
  - d. On battery all day, with the window open: no run.
- Runs: [U].

## While it runs (P)

**T-D6-18 It pauses at every point where it may**
- Verifies: P1, S4, C2, D6-A3
- Setup: a run with FULL. SEAM-GATE holds it at each of these points: before each of the 10 requests, and between steps 1 and 2, 2 and 3, 3 and 4, 4 and 5, 5 and 6, and 6 and 7.
- Rows, turned true at each point, and once more while the call before it is in flight: input 30 seconds ago; a task running; a task queued; battery power; memory `held`; memory `unavailable`.
- Expect:
  - No request and no count leaves after the fact is true. The next step doesn't begin.
  - A call in flight is allowed to finish. Its answer is stored, its `done` line is written, and only then is the run paused.
  - `dream.status` is `paused` with that reason. The run stays open, with the same id.
- More rows: input 59 seconds ago pauses, 61 seconds ago doesn't. The user typed for a minute while a 14-minute call was in flight, and stopped 5 minutes before its answer: no pause.
- Runs: [U].

**T-D6-19 It goes on by itself**
- Verifies: P2, S3, S4, S5, S8, ST2, O4
- Setup: a run paused on Tue at 23:00 after r1. The other facts have held since 20:00. No window is connected but in i to k.

  | Row | What ends the pause | It goes on |
  |---|---|---|
  | a | the last input is at 23:30 | 23:40 |
  | b | mains is back at 23:30 | 23:40 |
  | c | the task ends at 23:30 | 23:40 |
  | d | memory is `ok` at 23:30 | 23:30, after `recover()` |
  | e | the PC sleeps from 23:05 to 07:00 and nobody touches it after | 07:10 |
  | f | the last input is on Wed at 22:30 | Wed 22:40, with N23's budget |
  | g | dreams go off at 23:00, and on again on Mon 28 Dec at 12:00 | Mon 12:10, the same run |
  | h | as g, but on again on Wed 30 Dec at 12:00 | Wed 12:10, a new run; the old one is dropped |
  | i | as e, with a window connected | 07:00, on waking (S8) |
  | j | a window is connected, and the user types from 22:59 until Wed 09:00 | 05:00 (S8) |
  | k | as j, with `keep_awake` on | 09:10 (S3) |

- Expect: as in the table. In a to g and i to k r1 isn't sent again, and the next request is r2.
- Runs: [U].

**T-D6-20 Nothing interrupts the commit**
- Verifies: P1, P3, O4, D6-A3
- Setup: `keep_awake` on, a run with memory changes. SEAM-GATE holds it inside the build, after `note.json`, after `result.json` and after M1's W4.
- Rows at each gate: input, a task queued, battery power, dreams switched off.
- Expect: the run goes through to `applied` with no pause and no request. The queued task starts at once, and only its first need of memory's lock waits. On battery the power request is dropped at once and the commit goes on. After "off", nothing follows the note.
- Row: memory becomes `held` inside the build. D1 refuses the commit, the run is `paused { memory }` and stays open. After the acknowledge it builds again, and no answer is paid for again.
- Runs: [U], needs git.

**T-D6-21 The power request through one night**
- Verifies: P4, S3, O1, O5, D6-P1, D6-S1, MN3
- Setup: `keep_awake` on. The last input before 22:30 is at 22:05. Timeline, with PW read after each line:

  | Time | Event | PW holds one |
  |---|---|---|
  | Tue 21:59 | N21 is done, the user types | no |
  | 22:00 | the run is due, only the idle time is missing | yes |
  | 22:10 | a task starts | no |
  | 22:20 | it ends | yes |
  | 22:30 | the run starts | yes, still one |
  | 22:40 | the plug is pulled while a call is in flight | no, at once |
  | 22:42 | the call is answered, `paused { battery }` | no |
  | 22:50 | plugged in | yes |
  | 23:00 | the run goes on | yes |
  | 23:05 | the user puts the PC to sleep; Windows ends the request | no |
  | 23:50 | the user wakes it with a key; only the idle time is missing | yes |
  | Wed 00:00 | the run goes on | yes |
  | 00:10 | the run ends | no, until Wed 22:00 |

- Row: a task starts, or memory becomes `held`, while a call is in flight: PW drops the request in that moment, not when the answer comes.
- Expect: as in the table. Each request is of the kind that keeps the system from idle sleep, never of the kinds for the screen or away mode.
- Row: `keep_awake` is switched off at 22:32 and on again at 22:35, with a call in flight all the while: PW drops the request at 22:32 and takes one at 22:35, with no restart (O5).
- Rows with no request at any time: the whole timeline with `keep_awake` off, unset or damaged, though the run starts, pauses and goes on at the same times; a `/dream now` run on mains with it off; and, with it on, dreams off; dreams unanswered; memory `held`; the hour after a failed run (S7); a `/dream now` run on battery.
- Runs: [U].

**T-D6-22 Quit, update and crash at each point**
- Verifies: P5, B4, B5, D6-A4, D6-A12
- Setup: DD with the calls r1, r2, g1 and one debate.

  | Row | The daemon ends | SPENT(N22) then | r2 is sent in all |
  |---|---|---|---|
  | a | while r2 is in flight | 63,000 (27,000 + 36,000) | twice |
  | b | after r2's `spend` line, before the request leaves | 63,000 | once |
  | c | after r2's answer is stored, before its `done` line | 63,000 | once |
  | d | between r1 and r2 | 27,000 | once |
  | e | in a pause after r1 | 27,000 | once |
  | f | in the 30-second wait after r2 was refused | 27,000 | twice |

- Each row three times: `daemon.shutdown { userQuit }`, `daemon.shutdown { replace }` from a newer client, and a killed process.
- Expect: `replace` isn't refused with -32005, and `runningTasks` is 0. Both shutdowns drop the connection to the model at once and end the daemon within 5 seconds in all. After the restart and 10 minutes of S3 the same run goes on. No answer that was stored is asked for again. The run ends `applied`.
- Runs: [I].

**T-D6-23 Quit during the commit, and two daemons**
- Verifies: P5, D6-A12, D6-R5
- Rows, `userQuit` while the dream's thread is (a) in its build; (b) in M1's W4, which ends after 2 seconds; (c) held in W4 for ever by SEAM-GATE; (d) in a step of its own that doesn't end. A second daemon is started right after the call, and again every 200 ms.
- Expect: in a and b the thread ends first, then the pipe goes, then the process. In c and d the pipe is held for 5 seconds in all, then the process ends. No second daemon opens the pipe, memory or `dreams\` before the first one's thread or process has ended: the log times never overlap. After the next start the state is the one before the run or the one after it, as in D1's WHOLE.
- Runs: [I] **heavy**, needs git.

**T-D6-62 A run by day steps aside for a task, not for the user**
- Verifies: S8, S3, P1, P2, P4, O5, S7, B1, D6-P6, D6-S2, D6-A3
- Setup: `keep_awake` off, plugged in, N22 due. A window connects on Wed at 09:00:00, and the user types all day until a row says otherwise. The calls r1, r2, r3 and g1. So r2 is sent at 09:02 and answered at 09:04.

  | Row | What happens | Expected |
  |---|---|---|
  | a | nothing but typing | no pause; it ends at 09:08, 4 requests, 86,000 tokens |
  | b | a task runs from 09:03 to 09:20:00 | r2 is stored, `paused { task }`; r3 at 09:20:00, not ten minutes later |
  | c | the plug is out from 09:03 to 09:20:00 | the same with `paused { battery }` |
  | d | memory is `held` from 09:03 to 09:20:00 | the same with `paused { memory }`; `recover()` comes before r3 |
  | e | a second window was open, and the first one closes at 09:03 | as a |
  | f | the only window closes at 09:03, and one connects at 09:20:00 | r2 is stored, `paused { input }`, since the typing counts again; r3 at 09:20:00 |
  | g | as f, but no window connects, and the last input is at 12:00:00 | r3 at 12:10:00, by S3 |
  | h | the window connects at 21:57:00 instead, and the last input is at 22:30:00 | r2 is sent at 21:59 and answered at 22:01, for N22: 57,000. Then `paused { input }`, since S8 ends at 22:00. r3 at 22:40:00 with N23's budget |
  | i | the build has begun when a task is queued, or the window closes | no pause: P3 holds here too |
  | j | TF answers `500` to everything | tries at 09:00, 10:00 and 13:00 (S7), then on Thu at 05:00 |
  | k | the last input is at 09:01:30, the only window closes at 09:03, and none connects | r2 is stored, `paused { input }` though nobody types: S3 counts again, and r3 comes at 09:11:30 |
  | l | the window connects at 21:57:00 instead and stays; the last input is at 21:56:00 | r2 is answered at 22:01, then `paused { input }`; r3 at 22:06:00 with N23's budget |
  | m | `keep_awake` is switched on at 09:03, and the last input is at 12:00:00 | r2 is stored, `paused { input }`; r3 at 12:10:00, by S3. PW holds a request from 09:03 |

- Expect: as in the table, with one run id in every row but j, and PW empty in every row but m.
- Runs: [U], i needs git.

## Consent and settings (O)

**T-D6-24 No yes, no call**
- Verifies: O1, O2, N3, MN1, D6-A8
- Rows for `config.toml`: (a) no file; (b) a file without `dreams.enabled`; (c) `false`; (d) `"true"`, a string; (e) `1`; (f) broken TOML; (g) unreadable, a locked file; (h) b, with an open run on disk from an earlier yes; (i) `true` typed into the file, with no stored yes (D10a CO4); (j) `true` with a yes, but `models.dream` belongs to a provider that the yes doesn't name (D10a CO5). Each row that can hold it, once with `dreams.keep_awake = true` and once without. A window is connected all the time.
- Steps, in each row: three days with S3 holding; a wake; mains off and on; memory `held` and `ok`; a daemon restart; `dream.now` before and after it.
- Expect: TF saw nothing at all, counts included, since a count sends the chat's text too. No new run folder, PW empty, no Run value. `dream.now` answers `off` in c, `providerNotAgreed` in j and `notAnswered` in all others. In j the night's own run doesn't start either (Q29). Rows d to g give the usual config warning. In h the open run is left as it is.
- Runs: [I].

**T-D6-25 The values in the file**
- Verifies: O1, O2, C1

  | Key | In the file | Used | Warning |
  |---|---|---|---|
  | `dreams.nightly_tokens` | absent | 150,000 | no |
  | | 0; 1; 5000000 | as written | no |
  | | 5000001; -1; 1.5; `"150000"`; `true` | 0 | yes |
  | `dreams.keep_awake` | absent | off | no |
  | | `true`; `false` | as written | no |
  | | `"true"`; 1; `"yes"` | off | yes |
  | `models.dream` | absent | the main model | no |
  | | 5; an invalid name | the main model | yes |
  | `models.dreamSkeptic` | absent | C1's rule | no |
  | | 5; an invalid name | C1's rule | yes |

- Expect: as in the table, with `dreams.enabled = true`. A value edited by hand counts from the next daemon start (P1.2 C1). Writing through D6's call keeps the file's comments, order and unknown keys byte for byte.
- Runs: [U].

**T-D6-26 A cap of 0**
- Verifies: O3, B7, D6-A5
- Setup: `nightly_tokens = 0`, dreams on, FULL.
- Expect: at 22:05 a run starts. Steps 1, 3, 6, 7, 8 and 9 run once each, in this order. No request and no count is sent. The run ends, and N22 has had its automatic run. The next is on Wed. `/dream now` answers `capUsed`.
- Runs: [U].

**T-D6-27 A "no" in the middle of a call**
- Verifies: O4, O5, L2, D6-A13, D6-R1, MN1
- Story, `keep_awake` on: Tue 23:00 the run starts. r1 is answered at 23:02 and r2 is sent. At 23:03 the user says no in window A. The daemon isn't restarted.
- Expect: at 23:03 `config.toml` holds `enabled = false` and the Run value is gone (T-D6-48's fake). At 23:04 r2's answer comes and is stored and settled: SPENT is 57,000. Nothing is sent after 23:02, for the next three days. PW is empty from 23:04 at the latest. The run is open and unchanged on disk, and no note is shown.
- Rows, the no comes: (a) while a count is in flight: its request isn't sent; (b) in the 2-minute wait after a refusal: the call isn't repeated; (c) in S3's 10 minutes; (d) in the hour after a failed run; (e) in a pause; (f) during step 8: the commit ends `applied`; (g) while a `/dream now` run works; (h) the config file is locked, so the write fails: the answer is an error, and dreams are off all the same until the next start.
- Expect: no request after the no in any row, with no restart. Windows A and B both get the new status.
- Runs: [I].

**T-D6-28 A "yes" works at once**
- Verifies: O2, O5, S2, S5, S8, L2, N3, D6-A1
- Steps and expect, one daemon with no restart:
  1. Started with the key absent. On Tue at 21:00:00 the user says yes, which is also the last input. The config, with `dreams.agreed` and the time in `dreams.agreed_at`, and the Run value are written in the same call. N21 is due: SHORT runs from 21:10 to 21:20. At 22:00 N22 is due, and it runs at once.
  2. The user says no in the middle of the second run at 22:03, and yes at 23:00:00. The same run goes on at 23:10.
  3. A yes whose config write fails (a locked file): the answer is an error, dreams stay off, there is no Run value and no request.
  4. From a fresh home, with a window connected and `keep_awake` off: the yes comes on Tue at 23:00:00, and the user types on until Thu 06:00. Nothing is sent before Thu 05:00:00, where the run starts by S8.
- Runs: [I].

## Budget (B)

**T-D6-29 One call: reserve, send, settle**
- Verifies: B1, B2, B4, B6, B9, C7, I, D6-G2, D6-R2
- Setup: cap 150,000. "Before" is what the night has spent. A debate call is counted at 3,000 and limited to 8,000, so it reserves 11,000.

  | Row | Before | Call | Answer | Sent | After |
  |---|---|---|---|---|---|
  | a | 0 | r1 | 18,000 in, 12,000 of it cached; 9,000 out, 6,500 of it thinking | yes | 27,000 |
  | b | 139,000 | debate, exactly 150,000 | ok 3,000 + 2,000 | yes | 144,000 |
  | c | 139,001 | debate, one too many | | no | 139,001 |
  | d | 20,000 | debate | `500` | yes | 20,000 |
  | e | 20,000 | debate | `offline` | tried | 20,000 |
  | f | 20,000 | debate | `full` | yes | 20,000 |
  | g | 20,000 | debate | `timeout` | yes | 31,000 |
  | h | 20,000 | debate | `cut`, after a usage of 4,000 | yes | 31,000 |
  | i | 20,000 | debate | whole, but it names no usage | yes | 31,000 |
  | j | 20,000 | debate | blocked, 3,000 + 0 | yes | 23,000 |
  | k | 20,000 | debate | stopped at its limit, 3,000 + 8,000 | yes | 31,000 |
  | l | 20,000 | debate | ok 3,100 + 2,000: more input than counted, less than reserved | yes | 25,100, and the run goes on |
  | m | 20,000 | debate | ok 3,000 + 8,001: more than reserved | yes | 31,001, and the model steps end |
  | n | 20,000 | debate; the count fails; the body has 30,000 bytes, so 10,000 | ok 7,500 + 2,000 | yes | 29,500 |
  | o | 20,000 | debate; the count gives 401 | | no | 20,000, and B9 |

- The shares, with a cap of 100,000, so a reading share of 66,666:

  | Row | Before | Call | Sent |
  |---|---|---|---|
  | p | reading 40,000 | reading, 10,666 + 16,000 | yes, exactly at the share |
  | q | reading 40,000 | reading, 10,667 + 16,000 | no, though 60,000 are left |
  | r | reading 40,000 | grouping, 18,667 + 8,000 | no: grouping counts as reading |
  | s | debates 70,000 | r1, 34,000 | no: only 30,000 are left in all |
  | t | debates 70,000 | debate, 22,000 + 8,000 | yes, exactly at the cap |

- One more: with a cap of 5,000,000 an answer reports 9,000,000,000,000 tokens. Nothing overflows, the number is counted, and the model steps end.
- Runs: [U].

**T-D6-30 A full night, by hand**
- Verifies: B1, B2, B6, B7, C9, D6-A6
- Setup: Tue 22:05, FULL, cap 150,000.

  | Call | Reserved on top of | Spent after |
  |---|---|---|
  | r1 | 0 + 34,000 | 27,000 |
  | r2 | 27,000 + 36,000 | 57,000 |
  | r3 | 57,000 + 35,000 = 92,000 | 81,000 |
  | r4 | 81,000 + 21,000 = 102,000, over the share | not sent |
  | g1 | 81,000 + 12,000 = 93,000 | 86,000 |
  | debate 1 | 97,000; 105,500; 115,000 | 93,000; 101,000; 112,000 |
  | debate 2, since 112,000 + 37,500 = 149,500 | 123,000; 131,500; 141,000 | 119,000; 127,000; 138,000 |
  | debate 3 | 138,000 + 37,500 = 175,500, over the cap | not begun |

- Expect: 10 requests and 138,000 tokens. The trace gets one `spend:end` after debate 2, and none when reading stopped at its share. The debates used 52,000, more than their own third of 50,000, because reading left 14,000 over. Steps 6 to 9 still run and the run ends `applied`. N22 is finished, and no run starts before Wed 22:00. There r4's part is read first, with a fresh 150,000. The meter has 10 rows for the run, and their sum is 138,000.
- Runs: [U].

**T-D6-31 A restart in the middle doesn't give money back**
- Verifies: B4, B5, B6, P5, D6-A4, D6-A5, D6-R3
- Setup: T-D6-30, but the daemon is killed while r2 is in flight, and started again.
- Expect: after the start SPENT is 63,000. r1 isn't sent again. r2 is: 63,000 + 36,000 = 99,000 fits the share, and gives 93,000. r3 (93,000 + 35,000 = 128,000) and g1 (105,000) don't fit the share, so nothing more is read or grouped. The share is known after the restart, because each `spend` line names its phase. Debate 1 fits (93,000 + 37,500 = 130,500) and ends at 119,000. Debate 2 would need 156,500 and isn't begun. In all 6 requests. TRUE and SPENT are both 119,000.
- Runs: [I].

**T-D6-32 A count that was off**
- Verifies: B4, B7, MN2, D6-A5
- Setup: SPENT is 138,000. The next call reserves 11,000, so 149,000, and reports 3,000 + 10,500.
- Expect: SPENT is 151,500. This is the only way past the cap, and by one call only. No further request is sent in N22: not by this run, not after a restart, and not by `/dream now`, which answers `capUsed`. The zero-token steps still run, and the note input says that the budget is used up. On Wed at 22:05 N23 starts with 150,000.
- Row: the same at SPENT 20,000 (T-D6-29 row m). The model steps end for the night though 118,999 are left.
- Runs: [U].

**T-D6-33 The `spend` lines**
- Verifies: B5, B4, D6-A4
- Steps: SHORT, with SEAM-FS and TF in one log. Then SHORT again with a restart after g1.
- Expect: for each request the log shows this order: count, `spend:<n>` written and flushed, the request, the answer stored, `spend:<n>:done` written. The first line holds the night, the reservation and the phase, and the second the real cost. No `n` is used twice in a run, also after the restart.
- Rows:

  | Row | Fault | Expected |
  |---|---|---|
  | a | `spend:3` can't be written | request 3 isn't sent; the model steps end for N22; steps 6 to 9 run |
  | b | `spend:3` is written, its flush fails | as a |
  | c | `spend:3:done` can't be written | call 3 counts in full, and the model steps end |
  | d | the daemon ends with half of `spend:3` on disk | it counts nothing, since its request never left; the next start goes on with call 3 |
  | e | the daemon ends with half of `spend:3:done` on disk | call 3 counts in full |

- After a and c, `/dream now` in N22 answers `capUsed`, as long as the daemon runs.
- Runs: [U], d and e [I].

**T-D6-60 The night's budget has ended, and svapna remembers it**
- Verifies: B7, B4, B5, B9, N3, S1, D6-A5
- Rows, each with a daemon restart before `/dream now` is called:

  | Row | What happened in N22 | `spend:end` | `/dream now` in N22 |
  |---|---|---|---|
  | a | T-D6-30, 12,000 are left | one, naming N22 | `capUsed` |
  | b | T-D6-32, one count was off | one | `capUsed` |
  | c | SHORT ended within its budget, 92,000 are left | none | `{ started: true }` |
  | d | T-D6-36, a wrong key | none | `{ started: true }` |
  | e | SPENT is exactly 150,000 after the last call of the run | any | `capUsed` |
  | f | the cap is 0, and no run has begun | none | `capUsed` |
  | h | dreams were started fresh on Tue at 23:00 (D1 SF4), with 30,000 spent before | none | `capUsed`, and N22's own run makes no model call |

- Expect: as in the table, with no request where it says `capUsed`. On Wed at 22:00:00 every row but f answers `{ started: true }`.
- Row g, a run that ends its budget in one night and finishes in the next (Q28). T-D6-30 with exactly three debates. The model steps end with 138,000, and the user comes back before step 7. The PC is off until Wed 22:20, and the last input is at 22:30. At 22:40 the run goes on with N23's budget: r4 (7,000) and debate 3 (26,000) are made now, nothing else is asked again, and the run ends `applied`. SPENT(N23) is 33,000. When N23's budget ends in the same run, that is found after a restart as well.
- Runs: [U].

**T-D6-34 Never past the cap, whatever happens**
- Verifies: B1, B2, B4, B5, B6, C2, MN2, D6-A5
- **[P]** 2,000 histories in CI with a fixed seed. Each has a cap from {0, 1, 999, 100,000, 150,000, 5,000,000} and up to 60 calls. For each call: a random phase, input, output limit and answer, and a count that works, is unknown or is off. Mixed in: a kill at any of T-D6-33's points, a pause, a dropped run, a `/dream now`, and a step to the next night.
- The oracle is TRUE(n), added up by the test alone.
- Expect, for every night: TRUE is at most the cap, and the reading part at most two thirds of it, rounded down. The one exception is a night where an answer reported more than its reservation: then exactly one call goes over, and no request follows in that night. SPENT is never below TRUE, and no restart lowers it. With cap 0 there is no request.
- Runs: [P].

**T-D6-35 One night, several runs**
- Verifies: B1, B5, N1, D6-R3
- Setup, in N22: run A was applied with 40,000 of N22 and 12,000 of N21. Run B was dropped with one settled call of 20,000 and one `spend` line of 11,000 without its `done`.
- Expect: SPENT(N22) is 71,000 and SPENT(N21) is 12,000, before and after a restart. A `/dream now` run C has 79,000 left: a debate call that reserves 79,000 is sent, one of 79,001 isn't.
- Runs: [U].

**T-D6-36 The provider says no**
- Verifies: B9, B7, B8, S7, C7, D6-G3
- Setup: T-D6-30, and the answer to r2 is one of the rows.
- Rows: `day`; status 402; `badKey` (one request); 401; 403; `404`; the key was removed from svapna after r1.
- Expect: r2 is sent once, and not at all in the last row. SPENT stays 27,000. No model step of that run follows, and the trace has no `spend:end`. Steps 6 to 9 run, the run ends `applied`, and N22 is finished: no second try after an hour. The note input names the reason: `quotaExhausted`, `authFailed` or `modelNotFound`.
- Then the user puts the key right at 23:30 and calls `/dream now`. It starts and reads r2.
- Row: the account is at 95% of its daily quota. Nothing is held back, since svapna has no quota setting.
- Runs: [U].

## Calls (C)

**T-D6-37 Which model**
- Verifies: C1, O1
- Setup: `J` is the model of the strong judge, `M` the main model. A dash means unset.

  | Row | `M` | `J` | `models.dream` | `models.dreamSkeptic` | Dream | Skeptic |
  |---|---|---|---|---|---|---|
  | a | m1 | m1 | - | - | m1 | m1 |
  | b | m1 | j1 | - | - | m1 | j1 |
  | c | m1 | m1 | d1 | - | d1 | m1 |
  | d | m1 | j1 | j1 | - | j1 | j1 |
  | e | m1 | j1 | d1 | k1 | d1 | k1 |
  | f | m1 | j1 | d1 | d1 | d1 | d1 |
  | g | m2, changed by the user after a night with m1 | j1 | - | - | m2 | j1 |
  | h | m1 | j1, of a provider the yes doesn't name | - | - | m1 | nothing: the call waits for a new yes (D10a CO5) |

- Expect: TF sees exactly these names, the skeptic's only in the role `dreamSkeptic`. In h nothing is sent to the other provider.
- Runs: [U].

**T-D6-38 What a dream request looks like, and how long it may take**
- Verifies: C3, B3, C7, PV1, D6-P5
- Expect, for each of SHORT's requests: its body has `"serviceTier":"flex"` once, at the top level and not inside `generationConfig`, as the live check of 23 Dec 2026 showed (D6-P5). Its output limit is exactly the step's, 16,000 or 8,000, and the same number was reserved. There is one HTTP request per call: P1.3 doesn't retry.
- Rows, time to the first byte: flex, 14 min 59 s: a good answer. Flex, 15 min: `timeout`, counted in full. Standard tier, 4 min 59 s: good. Standard, 5 min: `timeout`. After the first byte, 120 seconds without a byte: `cut`.
- The other callers don't change: on Gemini, a chat request and a judge request are byte-identical to today's golden bodies, with neither field. No chat and no check, on any provider, asks for the flex tier or sends an input it counted itself. Only two source files set options of their own, and only these: `agent/src/run.rs` for a chat (where reasoning and signatures start, notes, what comes again: Claude C3 R1, R3, T1 and C4 H4), and `judge/src/judge.rs` for the strong check (what comes again, and on Claude only an output limit: Claude C2 Q12 and C6 J5). That Gemini's strong check has no output limit is checked in T-C6-09. A chat request still retries a 503 up to 5 attempts (pol1 TA1), and still waits 300 seconds for its first byte.
- Runs: [U].

**T-D6-39 Refused under load**
- Verifies: C4, B4, C7, D6-A7
- Rows, the answers to one run's requests in order. The next good answer is `ok`.

  | Row | Answers | Waits before the next request | Tiers asked |
  |---|---|---|---|
  | a | full, full, ok, ok | 30 s, 2 min, none | flex x4 |
  | b | full, full, full, ok, ok | 30 s, 2 min, none, none | flex x3, standard x2 |
  | c | full, ok, full, ok, full, ok | 30 s after each refusal | flex x6 |
  | d | full, full, ok, full, full, ok | 30 s, 2 min, none, 30 s, 2 min | flex x6 |
  | e | full (503), full (429), full (503), ok | as b | flex x3, standard |
  | f | full x3, then 503 at the standard tier, ok | none after the third; then P1.3 E4's wait | flex x3, standard x2 |

- Expect: refused requests cost nothing, and each new request is counted and reserved again. In f the 503 counts as another error (C7). The next night's run starts with flex again. In a, when the user comes back during the 2 minutes, nothing is sent until 10 idle minutes have passed.
- Runs: [U].

**T-D6-40 Flex isn't offered**
- Verifies: C5, B4, D6-A7
- The 400 of the fixtures is the one seen live, `INVALID_ARGUMENT`. What a key without flex gets wasn't seen, so rows a to c again with another body and another status word: only the 400 counts.
- Rows:

  | Row | Answers | Requests | Expected |
  |---|---|---|---|
  | a | 400 to flex, ok at standard | 2, at once | every later call of this run and of the next night asks for standard, one request each |
  | b | 400 to flex, 400 at standard | 2 | `invalidRequest`: the step takes the call as failed (T-D6-58). Flex isn't marked: the next request asks for flex |
  | c | 400 to flex, `500` at standard, ok | 3 | one other error (C7), then a good answer; flex isn't marked |
  | d | `badKey` to flex | 1 | B9 |

- After a, flex is asked for again after: a daemon restart; a new key; another `models.dream`. The skeptic's model has a mark of its own. Both 400s cost nothing, and each request had its own reservation.
- Runs: [U].

**T-D6-41 The tier that was used, and the meter**
- Verifies: C6, C9, PV2, D6-P5, D6-A7
- Rows, tier asked and tier named in `usageMetadata.serviceTier` of the answer: flex, flex; flex, standard; flex, none; standard, standard; standard, none. Each with the header `X-Gemini-Service-Tier` missing, and once more with it saying `flex`: it isn't read, so nothing changes.
- Expect: the meter rows hold `flex`, `standard`, `standard`, `standard`, `standard`. In the second row the next call asks for flex again. The note input counts four calls at the standard price.
- The fixtures of the first and fourth rows are made from the real answers of the live check, without the key.
- Golden row: role `dream` (or `dreamSkeptic` for s), the run id as owner, no chat id, `calls` 1, `attempts` 1, the tokens as reported, `tier`.
- More rows: a refused or failed request has a row with null tokens and `tokensComplete` false; `offline` has none. A meter file written before D6 reads with `tier` null, its totals don't change, and rebuilding `usage/<provider>.json` gives the same bytes. A chat call's row has `tier` null.
- Runs: [U].

**T-D6-42 Other errors**
- Verifies: C7, S7, B2, B4, P1, D6-R2, D6-A14
- Rows, the answers to one call, with SEAM-RNG at its highest:

  | Row | Answers | Expected |
  |---|---|---|
  | a | 500, ok | 2 requests, 2 s between them |
  | b | 500, 500, ok | 3 requests, after 2 s and 4 s |
  | c | 500, 500, 500 | 3 requests, then the run stops and S7 applies; cost 0 |
  | d | timeout x3 on a debate call | S7; cost 33,000 |
  | e | 429 per minute with a delay of 45 s, ok | the wait is 45 s |
  | f | the same with a delay of 301 s | S7 at once |
  | g | 500, ok, 500, ok, 500, ok | the run goes on |
  | h | full, 500, full, 500, full, 500 | only an answer ends a row of errors: the sixth request is at standard, and its 500 is the third error, so S7 |
  | i | offline, at each try of S7 and the next night's first request | 9 tries in N22 and the tenth in N23 at 22:05; SPENT 0 for both nights |

- Expect also: before each new request the pause check runs, then the count, then the reservation. In b, a task that starts during the 4 seconds stops the third request. With SPENT at 128,000, row d on a debate call sends two requests and not three: 139,000, then 150,000, and the model steps end.
- Runs: [U].

**T-D6-58 One call that can never work doesn't end every night**
- Verifies: C7, C5, S7, B4, D6-A14
- Setup: the calls r1, r2, r3, g1 and one debate. "Bad" is `invalidRequest`: a 400 to flex and again at the standard tier, so 2 requests.

  | Row | What happens | Requests | SPENT | Then |
  |---|---|---|---|---|
  | a | r2 is bad | 8 | 82,000 | the step gets r2 as failed, r3 is next and asks for flex, the run ends `applied` |
  | b | r2 is `requestTooLarge` by its count | 6 | 82,000 | as a; r2 is never sent |
  | c | r2 and r3 are bad | 5 | 27,000 | two different calls in a row: the run stops at 22:07 and S7 applies, next at 23:07 |
  | d | r2 is bad, the step asks it once more, it is bad again; r3 is good | 10 | 82,000 | the same call twice isn't two calls: `applied` |
  | e | r2 is bad, r3 is good, g1 is bad; the debate is a waiting item's | 9 | 77,000 | not in a row: `applied` |
  | f | every request is bad, all night | 12 | 0 | three tries of two calls each; no commit, so no chat part is skipped or counted as failed |

- Expect: as in the table. Bad calls cost nothing and don't count among C7's three errors. In c, r1 isn't paid for again at 23:07.
- Runs: [U].

**T-D6-43 The skeptic's model is out**
- Verifies: C8, B9, D6-A14
- Setup: dream model d1, skeptic model k1, two debates. The answer to the first s is `day`, `badKey` or `404`.
- Expect: the same question is sent to d1, with its own count and reservation, still in the role `dreamSkeptic`. The second debate's s goes straight to d1. No debate ends without a skeptic. The night isn't ended, and the note input says that the skeptic ran on the dream model. The next night tries k1 first.
- Rows: d1 answers `day` as well: B9 ends the model steps. k1 gives 500 three times: S7, as for any call.
- Runs: [U].

## `/dream now` (N)

**T-D6-44 What it skips, and what it answers**
- Verifies: N1, N3, N5, O1, S4, P4, C2, D6-P3, D6-S1, D6-A8, MN4
- Setup: `dream.now {}` on Tue at 15:00, one second after a key press, on battery, N21 done, `keep_awake` on.

  | Row | State | Answer |
  |---|---|---|
  | a | as above | `{ started: true }`; r1 is sent at once, PW is empty |
  | b | the question isn't answered | `notAnswered` |
  | c | dreams are off | `off` |
  | d | a run works | `alreadyRunning` (T-D6-59) |
  | e | a run is paused by input | `{ started: true }`, the same run goes on at once |
  | f | memory is `held` | `memoryHeld` |
  | g | memory is `unavailable` | `memoryUnavailable` |
  | h | the night is full | `capUsed` |
  | i | dream state is damaged | `dreamStateUnavailable` |
  | j | `models.dream` belongs to a provider that the yes doesn't name | `providerNotAgreed` |
  | k | the cleaning after a chat delete waits | `purgeWaiting` |
  | l | several at once: b, f and h; c and d; j, k and f; k and i; g and h | the first in N3's order: `notAnswered`; `off`; `providerNotAgreed`; `purgeWaiting`; `memoryUnavailable` |
  | m | A and B call in the same moment | one `{ started: true }`, one `alreadyRunning` |
  | n | a, on mains | `{ started: true }`; PW holds one request until the run ends |
  | o | a, on mains with `keep_awake` off | `{ started: true }`; PW is empty from start to end (P4) |

- Expect also: b to d and f to l start nothing: no request of their own, no run folder, no change on disk. In a `meta.json` has the trigger `now`.
- Runs: [I].

**T-D6-45 It pauses only for a task or for memory**
- Verifies: N2, N1, P1, S3, P5, D6-P3
- Setup: a `/dream now` run on Tue at 15:00, on battery, while the user types all the time.
- Rows: (a) typing, and the plug in and out: no pause. (b) A task from 15:05:00 to 15:09:00: no request in between, and the next at 15:09:00. (c) Memory `held` from 15:05 to 15:20: it goes on at 15:20, after `recover()`. (d) A task was already running at 15:00: `{ started: true }`, then `paused { task }`, and r1 is sent when the task ends. (e) A task that waits for the user's answer: no pause. (f) The daemon restarts at 15:05: the wish is gone. N21 is done, so the open run waits for Tue 22:00 and S3. (g) Dreams off: T-D6-27.
- Runs: [U].

**T-D6-59 `/dream now` while the night's run works**
- Verifies: N3, N2, N4, S1, P1, P4, P5, D6-P3
- Story: SHORT starts on Tue at 22:05, plugged in, `keep_awake` on. At 22:08, while g1 is in flight, the user sits down, types `/dream now` and keeps typing until 23:00:00.
- Expect: the answer is `alreadyRunning`. From then on the run works for the user: it doesn't pause for the typing. a, s and v follow at 22:09, 22:11 and 22:13, and it ends at 22:15 with 58,000. It began by the schedule, so N22 has had its automatic run, and none follows. PW holds one request until 22:15.
- Rows:
  - a. The same without the call: `paused { input }` at 22:09, and it goes on at 23:10.
  - b. The plug is pulled at 22:10: no pause, but the power request ends at once.
  - c. A task runs from 22:10 to 22:14: a's answer is stored at 22:11, then `paused { task }`, and s is sent at 22:14.
  - d. The daemon is killed at 22:10, with a in flight, and started again at once. The wish is gone, so the run goes on at 23:10. a counts in full once: 43,000 at the restart, 69,000 at the end.
- Runs: [U], d [I].

**T-D6-46 `/dream now` and the night's own run**
- Verifies: N4, N3, B1, B7, S1, S2, D6-G1, D6-A5
- Stories, each from a fresh home:
  1. **After a full night.** Tue 22:05 T-D6-30 runs to 138,000 and ends. At 23:30, and on Wed at 10:00 after a restart, `/dream now` answers `capUsed`, with no request and no run folder, though 12,000 are left. On Wed at 22:00:01 it answers `{ started: true }`.
  2. **In the afternoon.** N21 has spent 58,000. On Tue at 15:00 `/dream now` runs SHORT: N21 is at 116,000. At 22:05 N22's own run starts with a full 150,000.
  3. **Just before the night's run.** Tue 22:03 `/dream now` runs SHORT and ends at 22:13. N22 still owes its own run: the last input was at 22:03, so it starts at 22:13. It has 92,000 left, of which reading may use 68,000.
- Runs: [I].

**T-D6-47 Status**
- Verifies: N5, S4, S8, PV4, I
- Steps: windows A and B are open on Tue from 21:50. They go through: N21 done; due at 22:00, with input at 21:58; on battery; a task runs; the run starts and goes through its steps; a pause; the end; a failed run; memory `held`; dreams off.
- Expect: `idle`; `waiting { input }`, `{ battery }`, `{ task }`; `running { step }` once for each step; `paused { why }`; `idle`; `waiting { retry }`; `waiting { memory }`; `idle`. Each answer has the tokens of tonight, equal to SPENT, and the cap. At 22:00 the tokens go back to 0. Each change reaches A and B once.
- By day, with `keep_awake` off, N22 not done and the user typing from Wed 04:00 on. A and B count as windows. At 04:50 `waiting { input }`. At 05:00 `running { step }`, and no `paused { input }` while the typing goes on. A task: `paused { task }`, then `running` when it ends. Battery: `paused { battery }`, then `running` on mains. A leaves: still `running`, for B.
- The relay's allow-list gains exactly `dream.now` and `dream.status`. Both are refused for a caller inside the agent's job, before anything is read. An unknown field gives -32602.
- Runs: [I].

## Start at login (L)

**T-D6-48 When the Run value is written**
- Verifies: L1, L2, L3, O5, D6-P4
- Setup: a fake registry. Installed means: the running program is `C:\Users\A B\AppData\Local\svapna\svapna-daemon.exe`, and the uninstall key's `InstallLocation` names its folder, in quotes.

  | Row | State | Expected |
  |---|---|---|
  | a | installed, dreams switched on | the value `svapna` holds the program's full path in quotes, so the space does no harm |
  | b | a, then switched off | the value is gone |
  | c | daemon start, dreams on, the value is missing | written |
  | d | the same, the value names another folder | written again |
  | e | the same, the value is right | no write at all |
  | f | daemon start, dreams off or unanswered | nothing is written |
  | g | a dev build in `target\debug` | nothing |
  | h | the program lies in `...\Local\svapna2\` | nothing |
  | i | installed, but `SVAPNA_HOME` is set | nothing |
  | j | no uninstall key | nothing |
  | k | `InstallLocation` in other letter case, or with a last backslash | as a |
  | l | disabled by the user in Windows' startup settings; then a daemon start, and off and on again | Windows' own mark for it is never written or removed |

- Expect also: a registry that refuses the write is one diagnostics line, and dreams are on all the same.
- Runs: [U].

**T-D6-49 The Run value on real Windows**
- Verifies: L1, L2, PV3, D6-A10, D6-P4
- Steps, through svapna's own Windows calls, with the value name `svapna-lab-<random>` and the path of a small program in TR: write; read; write another path; remove; remove again. Then the test puts a "disabled" mark of that name where Windows keeps it (`StartupApproved\Run`), and writes, removes and writes the value again.
- Expect: the value is a plain string in the current user's Run key, readable without admin rights. Removing twice is no error. The mark's bytes never change. At the end neither key has a `svapna-lab-` value, and all other values are as before.
- Runs: [I], real Windows.

**T-D6-50 Uninstall removes it, an update doesn't**
- Verifies: L5
- [S] The installer hook deletes the value `svapna` from the user's Run key, only on a real uninstall and never under `/UPDATE`, and only when it names this install.
- [I] **heavy**, only in the launcher's LA2 job, on a CI runner with no svapna. It refuses to run elsewhere. Install, write the value, update with `/S /UPDATE`: the value is byte-identical. Uninstall: it is gone, and all other values are as before.
- Runs: [S] + [I].

**T-D6-51 No window, and it stays stopped**
- Verifies: L4, D6-A10
- Steps: run the exact command line that T-D6-48 row a makes, for the test's daemon, with a temporary home. Look at its windows for 5 seconds. Then `daemon.shutdown { userQuit }`, and watch for 10 seconds.
- Expect: no visible window and no console belongs to the process or to a child of it. The pipe answers. After the quit no svapna process with that path starts again.
- Runs: [I], real Windows.

**T-D6-52 The facts, the power request and the thread, on real Windows**
- Verifies: PV3, P4, P6, D6-A10
- Steps and expect:
  - **Facts:** the time since the last input is never negative, and two reads 2 seconds apart differ by about 2 seconds or show new input. [U]: Windows' tick counter wraps after 49.7 days; a last input at 0xFFFFFF00 and now at 0x00000100 gives 512 ms. The mains state is read without admin rights, and a machine with no battery reads as mains.
  - **Power request:** DD with scripted facts, `keep_awake` on and an answer that TF holds. While the run works, `powercfg /requests` lists the daemon once under SYSTEM, and not under DISPLAY or AWAYMODE. A queued task pauses the run, and it is gone. It is gone too after the end and after the process was killed. With `keep_awake` off the daemon is never listed, not while a scheduled run works and not while a `/dream now` run does. `powercfg` needs an elevated prompt: without one this part skips with a printed reason.
  - **Thread:** during a zero-token step the dream's thread has below-normal priority. During the commit it has normal priority, and after it below-normal again.
- Runs: [I] + [U], real Windows.

## Trial nights (T)

Updated on 29 Dec 2026 to T5, T8, T9 and T10 as Paril settled them, before the code was read.

**TRIAL** is the setup of every case here unless it says otherwise: `SVAPNA_DREAM_TRIAL=1`, the shipped constant, a trial key KT that isn't the app's key KA, `dream-trial.toml` with `enabled = true` and a yes that names the provider, `config.toml` with no `[dreams]` at all, and real memory with 5 nodes. The variable and the key reach the daemon through its seams, never through the environment of the test, so no case depends on what is set on the machine. In T-D6-53 and T-D6-68 b, c and g they are real variables of a child process, read through `DreamSeams::from_environment` as `main` does it. T-D6-75 starts the real program.

**Checked at the end of every case with TRIAL**

- **REAL**: the real `memory.git`, `memory.state.json`, `dreams\` and `config.toml` are byte-identical before and after (SNAP), or still absent, but for what the case itself did in the app.
- **KEYS**: every request and count of a dream carries KT, and every other request KA.
- **CAP** with 80,000.

**T-D6-53 Before the switch-on nothing dreams**
- Verifies: T1, D6-A15, D6-R6, MN1
- Setup: the shipped constant. DD with the home counted as installed. `dreams.enabled = true`, an open run on disk, S3 holding for three days. KT and a `dream-trial.toml` with a yes are there, so that only the variable is missing.
- Rows for `SVAPNA_DREAM_TRIAL`: absent; empty; `0`; `true`; ` 1`; `1` with something behind it; set to `1` only after the daemon has started.
- Steps: three nights, two restarts, `dream.now`, and `dream.consent` with yes.
- Expect: nothing is sent, no run starts, no `dream-trial\` appears, PW is empty and no Run value is written. `dream.now` answers `off`. The yes is stored in the config. Start-up's `recover()` still runs. With the constant switched on in the test build, the same steps give a run each night.
- Runs: [I], in a child process with real variables for each value. The last row holds by T-D6-57: the variables are read once, at the start.

**T-D6-54 The copy**
- Verifies: T1, T2, T7, S4, ST1, D6-P2
- Setup: TRIAL.

  | Row | What happens | Expected |
  |---|---|---|
  | a | the first night; a user's memory write waits at M1's lock during the copy | the copy is the state before that write, and the write goes through after it |
  | b | the daemon is killed with the temporary folder half full, and before its rename | no `dream-trial\` yet; the next start removes the leftover and copies afresh |
  | c | real memory is `held` on the first night | no copy, no run, `waiting { memory }`; both come once it is `ok` |
  | d | real memory is `held` on the second night | the run works on the copy as usual |
  | e | an outside commit in the copy | the copy is `held`, no run; real memory isn't touched |
  | f | the second night | no new copy: what the first night wrote is there |
  | g | the variable is taken away and the daemon restarted | the folder stays byte-identical, and nothing dreams |
  | h | g, then set again | the trial goes on in the same folder |
  | i | b's leftover holds a file that nobody can open yet, and the daemon is started twice | no night on a half copy and none on the real home; once the file is free, the leftover goes and a fresh copy is made |

- Expect: in a, `memory.git` and `memory.state.json` in the copy fit each other: M1 opens it as `ok`. `recover()` runs on the copy.
- Runs: [I], needs git.

**T-D6-55 Three trial nights**
- Verifies: T2, T3, T4, T5, T6, S1, B5, D6-P2, D6-A11
- Setup: TRIAL, N22 to N24. The scripted steps give: in N22 a new candidate `c0000001` from task TK1 in chat CH1, and a debate; in N24 the same claim from TK2 in CH2. CH1 is deleted on Wed at noon.
- Expect:
  - Real `memory.git`, `memory.state.json` and `dreams\` are byte-identical before and after (SNAP), or `dreams\` is still absent. Outside `dream-trial\` only the meter, the log and the user's own chat delete changed.
  - In the copy `c0000001` has one source after N22 and two after N24. Its watermarks have moved, so no part is read twice. The deleted chat's source is still there.
  - Each run folder has `report.md` with the note, each debate and its tokens, and `mark-first.md` with the candidates that are new that night. `mark-first.md` holds no verdict, reason code or score.
  - The real meter has a row for each request, and SPENT in the copy equals their sum each night.
  - No window sees anything of it but `dream.status`: no note, no undo, no item of the waiting list, no memory on the memory page.
  - A task opened on Fri has the same system text, byte for byte, as one opened before the trial.
- Runs: [I] **heavy**, needs git.

**T-D6-64 The trial's own yes and cap**
- Verifies: T8, T6, O2, O3, MN1
- Setup: TRIAL with these forms of `dream-trial.toml`. `config.toml` has a yes and a cap of 150,000 in every row, so a trial that looks there is caught.

  | Row | The file | Expected |
  |---|---|---|
  | a | none | nothing is sent, no count either; `dream.now` answers `notAnswered` |
  | b | empty | as a |
  | c | only `nightly_tokens = 40000` | as a |
  | d | `enabled = false` with a stored yes | nothing is sent; `dream.now` answers `off` |
  | e | `enabled = true` and no `agreed` | nothing is sent |
  | f | `enabled = true`, `agreed` names another provider | nothing is sent; `dream.now` answers `providerNotAgreed` |
  | g | cut in the middle, so that it is no TOML | nothing is sent |
  | h | bytes that are no UTF-8 | nothing is sent |
  | i | `enabled = "true"` | nothing is sent |
  | j | a folder of that name | nothing is sent |
  | k | the yes, and `nightly_tokens = "many"` | a run, but no model call (O2: a damaged cap is 0) |
  | l | the yes, and `nightly_tokens = 0` | a run, but no model call |
  | m | the yes and no cap | a run with calls |
  | n | a yes that is written only after the daemon has started | nothing is sent until a restart, then a run |
  | o | the yes, and `[models] dream = "another"` | the model is the real config's |

- Runs: [I].

**T-D6-65 What the user changes in the app during a trial**
- Verifies: T8, O4, O5, D6-R1, MN1
- Setup: TRIAL, daemon running.

  | Row | In the app | Stored in `config.toml` | Reaches the trial |
  |---|---|---|---|
  | a | a cap of 5,000,000, and one of 1,000 | yes | no: the cap stays as it was at the start |
  | b | another dream model | yes | no: requests go to the model of the start |
  | c | `keep_awake` on, with the file's off | yes | no: PW stays empty |
  | d | `keep_awake` off, with the file's on | yes | yes: the power request goes |
  | e | a no, during a call | yes | yes: nothing more is sent |
  | f | a no, then a yes | yes | the no only: nothing is sent until a restart |
  | g | a yes, with no yes in the trial's file | yes | no: nothing is sent, `dream.now` answers `notAnswered` |

- Expect: `dream-trial.toml` is byte-identical after each row.
- Runs: [I].

**T-D6-66 The trial's money**
- Verifies: T9, B1, B2, B5, MN2
- Setup: TRIAL with FULL.

  | Row | The file's cap | Expected |
  |---|---|---|
  | a | none | 80,000: `dream.status` says so, and TRUE(n) never passes it |
  | b | 58,000 | 58,000 |
  | c | 80,000, 80,001 and 5,000,000 | 80,000 |
  | d | a, and `dream.now` twice more in the same night | one night shares one cap; then `capUsed` |
  | e | a, and a restart in the middle of a call | the cut call counts in full, and the night's total stays below 80,000 |

- Runs: [I] + [U].

**T-D6-67 Ten nights and no more**
- Verifies: T9, B5, S1, MN2
- Setup: TRIAL. A night counts once a model was asked in it.

  | Row | Before | Expected |
  |---|---|---|
  | a | nine nights with calls | the tenth starts, asks and finishes |
  | b | ten nights with calls | no run starts, nothing is sent or counted; `dream.now` starts none either |
  | c | b, and a restart | as b |
  | d | nine nights with calls and one that asked nothing | a run starts |
  | e | ten nights with calls, two of them only in runs called off | as b |
  | f | the tenth night's run is paused, and goes on the same night after a restart | it finishes |
  | g | two runs in one night | that is one night |
  | h | the tenth night is over with its run still open | it isn't resumed in the eleventh |
  | i | ten nights whose one call never got an answer | as b |
  | j | the tenth night's run is at work when that night ends at 22:00 | it asks nothing in the eleventh |
  | k | a run's record can't be read at the start, after nine nights and after ten | nothing starts meanwhile; once it can be read, a run starts after nine and none after ten |

- Runs: [I] + [U].

**T-D6-68 Two keys that never meet**
- Verifies: T10, T8, MN1
- Setup: TRIAL. TF keeps the key each request carries.

  | Row | What happens | Expected |
  |---|---|---|
  | a | a night, a task of the user, a judge's call, and a title | dreams carry KT, all others KA |
  | b | no KT: absent, empty, only spaces | no trial: nothing is sent, no copy, and `dream.now` starts nothing |
  | c | b with KA stored and a yes in both files | as b: nothing falls back to KA |
  | d | KT and no KA | the dreams work; a task gets today's error for a missing key |
  | e | the provider refuses KT (`badKey`) | the run ends as in B9, and KA is never tried |
  | f | the user stores a new key in the app during the night | dreams go on with KT |
  | g | without the variable, KT set | no request carries KT |

- Runs: [I].

**T-D6-69 The trial's key stays hidden**
- Verifies: T10
- Setup: TRIAL. The key stands in a chat the night reads, in a tool's output, and in the environment of the daemon.
- Expect: a command of the agent sees neither the name with a value nor the value in another name. No request body, no file below the home, no log line and no answer on the pipe holds KT. Without the trial, KT isn't treated so by this rule (it may be by an older one).
- Runs: [I].

**T-D6-70 What isn't plain memory isn't copied**
- Verifies: T2, D6-P2
- Setup: M1's repository, on real NTFS.

  | Row | Inside `memory.git` | Expected |
  |---|---|---|
  | a | nothing odd | the copy has the same files with the same bytes, and opens as `ok` with the same nodes |
  | b | a junction to a folder outside with a secret file | refused; nothing of the outside is in the copy |
  | c | a file link to a file outside (skipped with a reason where Windows doesn't allow one) | refused |
  | d | `memory.git` itself is a junction | refused |
  | e | the target exists already | refused, and what is there stays |
  | f | memory is `held`, or an unfinished write waits | refused |
  | g | another writer holds the lock | the copy waits or is refused, and never holds a half write |

- Expect: in every row the source is byte-identical before and after.
- Runs: [U] in `svapna-memory`.

**T-D6-71 Without a copy there is no night**
- Verifies: T2, S4, D6-P2, D6-R6
- Setup: TRIAL, and the copy can't be made: `dream-trial.new\` can't be removed; a file named `dream-trial` is in the way; `dream-trial\` is a junction to the real home; the copy's `memory.git` was deleted by hand; the copy's `memory.state.json` is damaged.
- Steps: a night, `dream.now`, a restart, a night.
- Expect: no run folder, watermark, candidate or commit appears in the real home, whatever becomes of the copy. A night starts only on a copy that can be used. The user's own memory writes and tasks work.
- Runs: [I].

**T-D6-72 Once dreams are switched on, there is no trial**
- Verifies: T1
- Setup: TRIAL with the constant switched on in the test build, a yes in `config.toml` and none in `dream-trial.toml`.
- Expect: the night works on the real memory with KA and the real config's cap. No `dream-trial\` is made, and one that is there stays byte-identical. The log has one line that says that the variable is ignored.
- Runs: [I].

**T-D6-73 The pages of all nights together**
- Verifies: T5, T-D5-65's rules over more than one night
- Setup: a trial folder with runs of three nights: `c1` is new in N22 and waits, is stored in N23; `c2` is new in N23 and refused; `c3` is new in N24.

  | Row | What happens | Expected |
  |---|---|---|
  | a | each night in turn | `mark-first.md` lists c1, then c2, then c3, each once; the report of N24 has the outcome of all three |
  | b | `report.md` of N23 couldn't be written | the night still counts as finished; the pages of N23 are there after N24, and no candidate is listed twice or never |
  | c | `mark-first.md` of N23 couldn't be written | as b, and c2 can be marked |
  | d | Paril has marked N22's page before N23 | his marks stay, byte for byte |
  | e | a night with nothing new | a page that says so, and a report |
  | f | a run that was called off, with a candidate that it left | that candidate is listed by the next finished night |

- Runs: [U] + [I].

**T-D6-74 The waiting list's answers during a trial**
- Verifies: T2, T8, D9 M6
- Setup: a night at 22:00, with `pending.add` and `project.setPreferences` called before it and after it.

  | Row | The daemon | Expected in both answers, both times |
  |---|---|---|
  | a | TRIAL with a yes in `dream-trial.toml`, none in `config.toml` | `dreamsOff: true`: the yes is only about the copy |
  | b | a, with a yes in `config.toml` too | `dreamsOff: true`: the user's own memory still learns nothing |
  | c | no trial, dreams switched on, a yes in `config.toml` | no such field |

- Expect: the night runs in every row, on the copy in a and b and on the real memory in c.
- Runs: [I].

**T-D6-75 The real program hands its variables over**
- Verifies: T1, T10
- Setup: the real `svapna-daemon.exe` on a new home of its own, with no `dream-trial.toml`. `GEMINI_API_KEY` is taken out of its environment, so nothing can be sent.
- Rows for `SVAPNA_DREAM_TRIAL`: `1`; absent.
- Steps: start it, connect, and quit it.
- Expect: with `1`, its log has the line "the trial nights have no key, so there is no trial" once. Without the variable the line is absent. No `dream-trial\` appears in either.
- Runs: [I], real Windows.

## The frame (I)

**T-D6-56 The order of the steps, and what the log says**
- Verifies: I, B7, ST2, ST3, S7
- Steps: one run with SHORT, one pause in step 5 and one resume. Then a run whose budget ends in step 2, one with a step that fails, and one that is `empty`.
- Expect: the order is `recover`, `begin`, steps 1 to 9, `trim`. A resumed run gets every step again, and answers it has are reused. When the budget ends in step 2, steps 4 and 5 still get their turn with no budget, and all others run. A failing step ends the run for S7, and no later step runs.
- The log of the first run has exactly one line each for start, pause, resume and end, with the reason, and 5 call lines with role, tier, tokens and time.
- Runs: [U].

**T-D6-57 Static checks and review**
- Verifies: I, C2, B8, L1, P4, T1, T7, T8, T10, MN3, MN4, D6-G3
- [S] `svapna-dream` depends on no provider and not on `svapna-agent`. A request with the role `dream` or `dreamSkeptic` is built in one place, the `Caller` in `svapna-daemon`.
- [S] No source sets a wake timer, a scheduled task, a service, or a machine-wide registry key, or asks for the screen or away mode.
- [S] `SVAPNA_DREAM_TRIAL` and `dream-trial.toml` are in no file of `app/`, in no config key and in no text for users. The constant that keeps dreams off is `false` until the switch-on PR. Both variables and the folder's name stand in `dreams/trial.rs` alone, and `GEMINI_API_KEY` is read in one place there. `from_environment`, which reads both, is called once in the product's source: in the daemon's `main.rs`, at its start. (The test sign-in of Claude C6 R8 has a function of the same name, which reads neither and isn't counted.)
- [R] There is no code for a quota setting. Nothing deletes `dream-trial\`. The runner holds D1's run lock for the whole run.
- Runs: [S] + [R].

---

## Checks by hand

These need a sign-out, a sleeping PC, a paid call or admin rights. Paril, or Claude with their yes, does them once before the switch-on.

- **H1** Sign out and in with dreams on: the daemon runs, no window flashes, and the app opens as usual (L1, L4, D6-A10).
- **H2** Disable svapna in Task Manager's startup list, restart, and switch dreams off and on: it stays disabled (L2).
- **H3** A plugged-in laptop with a 5-minute sleep setting, left alone from 21:55, with `keep_awake` on: it stays awake, dreams, and sleeps after the run. The same on battery, or with `keep_awake` off: it sleeps after 5 minutes. With it off, the dream comes the next day while svapna is open and the user works (S3, S8, P4, D6-P1, D6-P6).
- **H4** Plugged in, with `keep_awake` on, close the lid while a run is working and open it in the morning. If nobody has used the PC in the last minute, the run goes on at once. If you use it, for instance to sign in, the run pauses and goes on after 10 idle minutes (P1, P2, P4, S3).
- **H5** `powercfg /requests` and `powercfg /waketimers` from an elevated prompt, during a run, in a pause for a task, and after the end, with `keep_awake` on; and during a run with it off, where svapna is never listed (P4, MN3, D6-A10).
- **H6** Done on 23 Dec 2026 (D6-P5). The result is in the spec under "Checked live": the field, the two places that name the tier, and the 400 for a wrong word. The fixtures of T-D6-38, 40 and 41 are made from it. Two things weren't seen, so the first real ones are compared with T-D6-39 and 40: what a key without flex gets, and a refusal under load.

---

## Coverage map (spec rule to cases)

Made by script from the "Verifies" lines. MN1 to MN4 are the must nots in the spec's order.

| Rule | Cases |
| --- | --- |
| ST1 | 01, 02, 54 |
| ST2 | 03, 08, 19, 56 |
| ST3 | 03, 56 |
| S1 | 04, 05, 15, 16, 46, 55, 59, 60, 61, 63, 67 |
| S2 | 05, 11, 14, 15, 28, 46, 61, 63 |
| S3 | 06, 07, 13, 14, 17, 19, 21, 45, 61, 62 |
| S4 | 08, 18, 19, 44, 47, 54, 71 |
| S5 | 09, 12, 15, 16, 19, 28 |
| S6 | 03, 08, 10, 11, 61 |
| S7 | 02, 09, 10, 12, 36, 42, 56, 58, 62 |
| S8 | 10, 14, 15, 19, 28, 47, 61, 62, 63 |
| P1 | 07, 08, 17, 18, 20, 42, 45, 59, 62, 63 |
| P2 | 17, 19, 62, 63 |
| P3 | 20 |
| P4 | 12, 13, 14, 17, 21, 44, 52, 57, 59, 62, 63 |
| P5 | 22, 23, 31, 45, 59 |
| P6 | 52 |
| O1 | 21, 24, 25, 37, 44 |
| O2 | 24, 25, 28, 61, 64 |
| O3 | 26, 64 |
| O4 | 19, 20, 27, 65 |
| O5 | 10, 21, 27, 28, 48, 62, 65 |
| B1 | 29, 30, 34, 35, 46, 62, 66 |
| B2 | 29, 30, 34, 42, 66 |
| B3 | 38 |
| B4 | 12, 22, 29, 31, 32, 33, 34, 39, 40, 42, 58, 60 |
| B5 | 16, 22, 31, 33, 34, 35, 55, 60, 66, 67 |
| B6 | 29, 30, 31, 34 |
| B7 | 26, 30, 32, 36, 46, 56, 60 |
| B8 | 36, 57 |
| B9 | 29, 36, 43, 60 |
| C1 | 25, 37 |
| C2 | 18, 34, 44, 57 |
| C3 | 38 |
| C4 | 39 |
| C5 | 40, 58 |
| C6 | 41 |
| C7 | 29, 36, 38, 39, 42, 58 |
| C8 | 43 |
| C9 | 30, 41 |
| N1 | 35, 44, 45 |
| N2 | 45, 59 |
| N3 | 02, 08, 24, 28, 44, 46, 59, 60 |
| N4 | 05, 46, 59 |
| N5 | 44, 47 |
| L1 | 48, 49, 57 |
| L2 | 27, 28, 48, 49 |
| L3 | 48 |
| L4 | 51 |
| L5 | 50 |
| T1 | 53, 54, 57, 72, 75 |
| T2 | 54, 55, 70, 71 |
| T3 | 55 |
| T4 | 55 |
| T5 | 55, 73 |
| T6 | 55, 64 |
| T7 | 54, 57 |
| T8 | 57, 64, 65, 68 |
| T9 | 66, 67 |
| T10 | 57, 68, 69, 75 |
| PV1 | 38 |
| PV2 | 41 |
| PV3 | 49, 52 |
| PV4 | 47 |
| I | 04, 05, 29, 47, 56, 57 |
| MN1 | 24, 27, 53, 64, 65, 68 |
| MN2 | 32, 34, 66, 67 |
| MN3 | 13, 14, 17, 21, 57, 63 |
| MN4 | 44, 57 |
| D6-A1 | 04, 05, 11, 14, 15, 16, 28, 61 |
| D6-A2 | 06, 07, 11 |
| D6-A3 | 17, 18, 20, 62 |
| D6-A4 | 16, 22, 31, 33 |
| D6-A5 | 26, 31, 32, 34, 46, 60 |
| D6-A6 | 30 |
| D6-A7 | 39, 40, 41 |
| D6-A8 | 24, 44 |
| D6-A9 | 01 |
| D6-A10 | 49, 51, 52 |
| D6-A11 | 55 |
| D6-A12 | 22, 23 |
| D6-A13 | 27 |
| D6-A14 | 09, 12, 42, 43, 58 |
| D6-A15 | 53 |
| D6-P1 | 06, 13, 21, 63 |
| D6-P2 | 54, 55, 70, 71 |
| D6-P3 | 44, 45, 59 |
| D6-P4 | 48, 49 |
| D6-P5 | 38, 41 |
| D6-P6 | 61, 62, 63 |
| D6-G1 | 46 |
| D6-G2 | 29 |
| D6-G3 | 36, 57 |
| D6-G4 | 09, 12 |
| D6-R1 | 27, 65 |
| D6-R2 | 29, 42 |
| D6-R3 | 16, 31, 35 |
| D6-R4 | 01 |
| D6-R5 | 23 |
| D6-R6 | 53, 71 |
| D6-S1 | 21, 44, 63 |
| D6-S2 | 61, 62 |

## Answered

Paril, 23 Dec 2026: D6-P1 the user's choice, off unless ticked (O1, P4); D6-P2 to D6-P4 (a); D6-P5 yes, and the check is made (C3, C6). D6-P6 (a), svapna's own window (S8).

The rest was settled by the planner, 22 Dec 2026. All are rules in the spec now.

- **Q1** A run begun with `/dream now` is never the night's automatic one, whoever finishes it (S1): 05, 59.
- **Q2** A night goes by the clock and zone of the moment; a `spend` line keeps the night it was written with (S1): 11.
- **Q3** The 10 minutes start again with the daemon, and so does the count of failed tries (S3, S7): 06, 12.
- **Q4** A run older than 7 days is dropped as `cancelled` (S5): 09.
- **Q5** No timer while dreams are off or not answered (S6): 10.
- **Q6** The power request is held in a pause that waits only for the idle time (P4): 17, 21.
- **Q7** It is dropped at once on battery, for a task and on hold (P4): 21.
- **Q8** The whole exit takes at most 5 seconds (P5): 22, 23.
- **Q9** The wish `/dream now` doesn't survive a restart (N2): 45, 59.
- **Q10** With a file that can't be written, a no holds until the next start and a yes doesn't count (O5). A yes makes the night due only if it hasn't had its run (S2): 05, 27, 28.
- **Q11** A model name that isn't valid counts as C1's default. The cap holds in any case (O2): 25.
- **Q12** If counting fails, P1.3's estimate is used. A count needs a yes like any request (B2): 18, 24, 26, 29.
- **Q13** No usage counts in full; a blocked, cut or badly formed answer costs what was reported (B4): 29.
- **Q14** A `spend` line names its phase, `read` or `debate` (B5): 31, 33.
- **Q15** `capUsed` once the budget ended tonight's model steps, when nothing is left, and always with a cap of 0. `spend:end` keeps it (B7, N3): 26, 30, 32, 33, 46, 60.
- **Q16** After B9, `/dream now` may try again the same night (B9): 36, 60.
- **Q17** Only an answer ends a row of refusals or errors, and a wait over 300 seconds is S7 at once (C7): 42.
- **Q18** `authFailed` isn't sent again at the standard tier (C5): 36, 40.
- **Q19** `invalidRequest` and `requestTooLarge` go back to the step as a failed part, and S7 applies only when two different calls in a row fail so (C7): 40, 58.
- **Q20** The meter's `tier` is `standard` when a dream's answer names none, and null only for other calls. A failed request has a row with null tokens (C6): 41.
- **Q21** The skeptic stays on the dream model for the rest of the run, also when the yes doesn't name its provider (C8): 37, 43.
- **Q22** The first answer in N3's list that fits counts; `providerNotAgreed` and `purgeWaiting` are new (N3): 08, 24, 44, 53.
- **Q23** `alreadyRunning`, and the run goes on as a `/dream now` run. While a task runs the answer is `started`, and the run waits (N3): 45, 59.
- **Q24** The words for `why` are in N5: 47.
- **Q25** When Windows can't tell, a PC with a battery counts as on battery (S3): 06.
- **Q26** While there is no copy yet and real memory isn't `ok`, no run starts (T2): 54.
- **Q27** `powercfg /requests` runs on CI, is skipped with a reason elsewhere, and is checked by hand in H5: 52.
- **Q28** Accepted: the line is `spend:end:<night>`, and a run that goes on the next night reads on with that night's budget (B7): 60.
- **Q29** Accepted: the night's own run doesn't start, and `dream.status` says `waiting` with `provider` or `purge` (S4, N5): 08, 24.

The planner, 23 Dec 2026, on the rules from Paril's answers:

- **Q30** While a run is due, the timer is set for the earliest time S3 or S8 could hold. A note that waits for its 05:00 sets it even while dreams are off or memory isn't `ok` (S6): 10, 61.
- **Q31** When the last window goes or 22:00 comes, the run pauses with `input` until S3 holds (S8): 62.
- **Q32** `dreams.agreed_at` keeps the time of the last yes, and a later yes counts like the first (O2, S8): 28, 61.
- **Q33** `keep_awake` counts at once, and the timer is worked out again (O5): 10, 21, 62.
- **Q34** A window is a connection of the app, never a command or an agent's job (S8): 61.
- **Q35** The header with the tier isn't read (C6): 41.
