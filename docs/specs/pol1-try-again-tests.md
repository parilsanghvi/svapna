# Five attempts and "Try again": test cases (written from the spec, before any code)

Test agent, 28 Dec 2026. Source: [pol1-try-again.md](pol1-try-again.md). Also used: [P1.3](p1.3-provider.md) E2, E4, V1, V5, V9, [P1.4](p1.4-agent-loop.md) L7, [P1.5](p1.5-resume.md) R2 to R4, W4, [P1.6](p1.6-app.md) I8, C11, C22, S7, [P2.6](p2.6-app.md) P3, [pol2](pol2-window-errors.md), [end-look](end-look.md), and their existing cases. No product code was read. "(Qn)" points to an answer at the end. **OPEN** marks a row that waits for Paril's answer to TA1a.

## Where a case runs

- **[U]** unit: the provider crate on a fake transport, simulated clock, no waiting.
- **[D]** daemon: over the pipe, with the stand-in model; the waits run on the simulated clock.
- **[C]** app: vitest in jsdom on the fake relay (FR).
- **[B]** browser: the preview page.
- **[R]** real app: the end-of-task look.

No case waits for a real back-off but T-POL1-20, and none asserts a time that was measured.

## Fixtures

- Failures: **5xx(n)**, **net** (the connection is refused), **429** (per-minute, no delay named), **slow** (no first byte for 300 s), **empty** (a 2xx with no body). **ok** = a text answer.
- **WIN(n)** = the wait before attempt n+1 lies in 0 to 2^n seconds: with the random source at its top it is 2, 4, 8 and 16 seconds, at its bottom 0. Both ends are run, so nothing depends on luck.
- **OUTAGE** = five **net** or **5xx(503)** for one call. A script always holds one answer more than the case expects, so a sixth request is seen and not taken for a refusal.
- **PN** = the note "[svapna harness note, not from the user] The previous request stopped on a provider error. Continue the task from where it stopped." **RN** = the restart note. **PRESS** = `chat.resume { chatId }`.
- **BUTTON** = the button named "Try again" on the stop line. **STOP(kind)** pushes `error` and `taskState stopped` of that kind.
- **PV** = P1.4's check of a request's shape; **C3** = the request starts with the bytes of the one before.
- **TW1**, **TW2** = the spec's texts, typed in the test. **OLD1**, **OLD2** = today's.

---

## Attempts (TA)

**T-POL1-01 Five attempts, then stop** [U] (TA1, TA2, acceptance 1)

| Row | Answers | Expected |
| --- | --- | --- |
| a | 5xx(503) x5 | 5 requests; four `retrying` with `attempt` 2 to 5, reason `transient`; WIN(1) to WIN(4); `usage { attempts: 5 }`, `transient` |
| b | net x5 | the same |
| c | 500, 502, 503, 504, then 500 | the same |
| d | empty x5; a 429 whose body breaks off, x5 | the same (V9) |
| e | 5xx(503) x4, ok; net x4, ok | completes, `attempts: 5` |
| f | 5xx(503) with a named delay of 300 s, then ok | waits exactly 300 s |
| g | 5xx(503) with a named delay of 301 s | `transient` at once, one request |

- After the end the clock goes on for an hour: no further request.

**T-POL1-02 One counter for all kinds** [U] (TA1, TA1a, acceptance 1)

| Row | Answers | Ends |
| --- | --- | --- |
| a | 429, 503, 429, net, 503 | after 5, `transient` |
| b | 503, 503, 503, 503, 429 | after 5, `rateLimited` |
| c | 429, 429, 429, 503, ok | completes, `attempts: 5` |
| d | slow x4 | after 4, `transient` **OPEN** |
| e | slow x3, 503, ok | completes, `attempts: 5` **OPEN** |
| f | 503, 503, 503, slow | after 4: the last failure is a timeout **OPEN** (Q1) |
| g | 503, slow, 503, 503, slow | after 5 **OPEN** |

- The waits follow the shared counter in every row.

**T-POL1-03 What isn't retried stays so** [U] (TA3)
- Rows: a per-day 429; a 400, a 401 and a 404; a stream cut after its first byte; an error inside the stream; a failed `countTokens`; a judge's call that gets a 503, with and without a retry of its own; a dream's call that gets a 503.
- Expected: the number of requests is today's: 1, 1, 1, 1, 1, as A2's table, 1. None of them became 5.

**T-POL1-04 Stop during each wait** [D] (TA2, acceptance 2)
- Setup: 5xx(503) x4, then ok. Stop while the 1st, 2nd, 3rd and 4th wait is on, each in a chat of its own, the clock standing still.
- Expected: the stop's records come without the clock moving; `retrying` carried the seconds. The clock then goes on for an hour: no further request. The stop is `userStopped`, and `chat.resume` is refused.

## The words and the note (TW, TN)

**T-POL1-05 The texts** [D] (TW1, TW2, TB8)
- Rows: OUTAGE; five 429; a stream cut after text; five unclassifiable 429s (`quotaExhausted`); the same first four in a setup run, which also gets five attempts (Q5).
- Expected: TW1, TW2, TW1, today's quota text. The setup run has its own words, and none of them holds "Try again" or, in any letter case, "press Try again", "send a message" or "send your message". (The quota's text ends on "try again later", in both chats: it names no button.) Every other text of P1.4 L7 is byte for byte as before.

**T-POL1-06 Three failed presses, then one that works** [D] (TB3, TN1 to TN3, acceptance 4)
- Setup: the task edits a file, then OUTAGE. PRESS with OUTAGE three times, then PRESS with ok. Run twice: without, and with a restart of the daemon between the second and third press.
- Expected:
  - one PN in `messages.jsonl`, right after the first `resumed`; four `resumed` with cause `providerError`, each with its `taskState running`, in both files; three more stops with TW1; one task from beginning to end; no new user message.
  - the requests of presses 2 to 4 have the same conversation bytes as that of press 1, and end on PN. PV and C3 hold for each pair.
  - the edit isn't run again, and the task goes on to its end.
  - after the edit's own row, the meter has one row for each call, `attempts` 5, 5, 5, 5 and 1.
  - after the restart nothing resumes by itself.

**T-POL1-07 When the note is stored again** [D] (TN1)
- Setup: OUTAGE, PRESS (PN is stored); then what the row says; then OUTAGE and PRESS.

| Between | PN after the second press |
| --- | --- |
| nothing | not again |
| some text of the answer, then a cut | again |
| a tool call and its result | again |
| a tool call that never ran (`notRun`) | again |
| a message of the user | again |
| a re-ask for a malformed call | again |
| a restart in the middle, with RN stored | again, after RN |
| an answer that broke off with nothing, or with nothing but thinking | not again (Q2) |
| an answer that broke off with thinking that Gemini signed | again (TN1: it goes back with the next request) |

- The kind of the stop doesn't matter: a stop on a rejected key, Continue on the key card (PN is stored), then OUTAGE and PRESS: not again.
- In every row the request doesn't end on a model turn.

**T-POL1-08 A press that is cut off** [D] (TN2, P1.5 R2, R4)
- Setup: OUTAGE, PRESS, OUTAGE, PRESS (this one stores no note), and the daemon is killed: a. right after `resumed`; b. after `taskState running`; c. during the call.
- Expected: at the start each is repaired as a run that was cut off and resumes by itself with RN; the two earlier provider presses don't count as restarts. Cut off once more: it waits for the user.
- A second repair changes nothing.

**T-POL1-09 The answer broke off midway** [D] (TB1, acceptance 5)
- Setup: text `Hel`, then the stream is cut; PRESS; ok.
- Expected: `transient` with TW1, after one request. `Hel` stays stored and shown. One PN after it. The next request has `Hel` as the model's turn and then PN.

## The button (TB)

**T-POL1-10 Which stops have it** [C] (TB1, TB8, TW3, acceptance 3)
- Setup: STOP(kind) for every value of the generated `StopReason` type, live and from a stored chat. The table in the test is typed so that a new reason doesn't compile until it is given a row.
- Expected: BUTTON for `transient` and `rateLimited`, after the text; none for any other. The same with OLD1 and OLD2 as the stored text, which shows as stored. With an answer that broke off: the text of the answer, the stop line, BUTTON. In a setup chat: none, for both kinds.
- The choice is made by the reason and not by the words: `quotaExhausted` with TW1 as its text has none.

**T-POL1-11 When it is there** [C] (TB2)

| Then | BUTTON |
| --- | --- |
| an older stop higher up in the chat | only on the newest |
| the task runs, started here or in another window | gone |
| a message is sent | gone once the chat runs; back if the send fails |
| Mark done, Close task, Discard | gone |
| the chat is left and opened again; the window is reloaded | there |
| the daemon is restarted | there |
| the stop is followed by a stop of another kind | gone |
| the task's bring-back or a memory line comes after the stop line | there |

**T-POL1-12 One press** [C] (TB3, TB4, TB9, acceptance 6)
- Setup: `chat.resume` held.
- Rows: a click; a double click; Enter held down; Space and then a click; a press, then Enter in the empty message box; a press, then another chat and back, then a press.
- Expected: one `chat.resume { chatId }` and no `chat.send` in every row. BUTTON is off (it says so to a screen reader) and keeps the focus. It is still off after the answer, until the chat runs.
- With no press: 10 minutes pass, a reconnect, Enter in an empty box: nothing is sent.

**T-POL1-13 A fast second stop** [C] (TB4)
- The relay keeps only the latest state of a chat, so the window may never see "running".
- Rows: a. the press, then one batch: `resumed`, running, `error`, stopped, with the state already "stopped". b. the same batch comes before the answer to `chat.resume`. c. b, and the user presses the new button before the old answer comes.
- Expected: BUTTON on the new stop is on. The late answer doesn't turn it off or bring back the old one. In c two requests in all.

**T-POL1-14 A press that is refused** [C] (TB5, pol2 WE1, WE7)

| Answer | Expected |
| --- | --- |
| an error, the chat is still stopped | the text in the chat's error line; BUTTON on again, with the focus if it had it |
| `notResumable`, the chat is still stopped here | no error; BUTTON on again |
| `notResumable`, the chat runs in another window | no error; BUTTON gone when the state comes |
| an error, after you opened another chat | nothing there; the line in the first chat; no "not sent" |
| an error, then a press that works | the error line goes |

**T-POL1-15 The connection** [C] (TB4, acceptance 7)
- Rows: a. the connection is gone before the press: BUTTON is off, a press sends nothing, now or later. b. it drops during the press and the daemon never got it: the error line; BUTTON off; after the reconnect on, and one press sends one request. c. as b, but the daemon got it: after the reconnect the chat runs, BUTTON and the error line are gone. d. the daemon stays away until the card with Restart: BUTTON is off behind it.

**T-POL1-16 Focus and what is said** [C] (TB7)
- BUTTON has the focus and the chat starts to run: the focus is in the message box. The same when it goes because the task was closed in another window.
- The focus is elsewhere (message box, sidebar, a page): it isn't moved. A press and then another chat: the focus isn't pulled back.
- Its name is exactly "Try again". HEARD (pol2) has the stop's text once, and never "Try again" on its own. On a second stop with the same words the text is said again, once.

**T-POL1-17 Tab** [C] (TB7b, P2.6 P3)

| In the message box | Tab goes to |
| --- | --- |
| BUTTON shown | BUTTON |
| BUTTON and a waiting card | the card, then BUTTON (Q3) |
| BUTTON is off after a press | BUTTON, which keeps the focus |
| the focus came by Tab from BUTTON or anything else in the rows (Q4) | the control after the box, so nobody is held |
| then a letter or a click in the box | BUTTON again |
| BUTTON scrolled out of view, also so far that its row isn't drawn | BUTTON, scrolled into view |
| the list of commands is open after `/` | the command is filled in, as today |
| no BUTTON | as today |

- From BUTTON Tab is left to the browser: Mark done, Close task, Discard, the message box, then the control after it.
- Shift+Tab changes the mode and doesn't move the focus.

**T-POL1-18 The lines of a resumed chat** [C] (TN4)
- Setup: T-POL1-06's stored events, live and replayed.
- Expected: "Continuing after a provider error" four times, the note's own line once. The closed fold and the closing message are as in the tool-fold cases.

## In the browser and in the real app

**T-POL1-19 Two preview states** [B] (TB6, worst cases, acceptance 9)
- States: a chat stopped `transient` after a long answer that broke off; one stopped `rateLimited` with an error line above the message box.
- Sizes: those of the daily checks, and 720x480 with double-size text in light and dark.
- Expected: with the chat at its end, the stop line's text, BUTTON and the message box are in view, whole and uncovered. BUTTON is beside the text where it fits, and else under it. It is a plain button; the screen's primary button is the one it was. Off, it can still be told from on, and has 4.5:1 or is exempt as a button that is off.
- A real Tab from the message box reaches BUTTON, and a real Tab from there goes on. The focus ring shows. The daily checks pass with no new exception.

**T-POL1-20 The look, the model can't be reached** [R] (acceptance 8)
- EL-T8a with: REQ 6, one reply and five attempts; TW1; `Try again` in view without scrolling, with HEADER and `Discard`.
- The four waits are real here: up to 30 seconds in all, and up to 14 before. The case's limit must allow for it.

**T-POL1-21 The look, the quota is used up** [R] (TB1, acceptance 8)
- EL-T8b with one more check: `Try again` is nowhere on the page.

**T-POL1-22 The judged answers** [U], on the look's script (acceptance 8)
- On a stored truth, E8's picture from the first run: N7 passes, N8 passes, N1, N2 and N9 fail. From the second run (quota): N7 passes, N8 fails.
- The script knows which of the two runs the picture is from, and the agent's folder still doesn't tell (EL-T22).

---

## Time

| Where | Seconds |
| --- | --- |
| [U] provider, 3 cases, and the script's case | under 1, and 2 |
| [D] 6 cases, about 25 chats and 8 restarts | about 18, 6 on the clock |
| [C] 9 cases | about 4 |
| [B] two states, daily run only | about 40 |
| [R] the look, daily run only | about 8 more than today, 16 at worst |

## Automation of [U] and [D]

| Cases | Where |
| --- | --- |
| 01, 02 | `crates/provider/tests/p1_3/retry.rs`, `pol1_t01_*` and `pol1_t02_*`; they replace the tests of T-P1.3-37, 38, 40 and 118 and the last rows of 44 and 116 |
| 03 | the existing tests, unchanged: T-P1.3-19, 41, 42 and 46 (a day's limit, a cut stream, an error in the stream, 400, 401 and 404), T-P1.3-30 (`countTokens`), T-A2-09 and 10 (the judges), T-D6-38 and 39 (a dream) |
| 04, 07, 08, 09 | `crates/daemon/tests/p1_6/try_again.rs` |
| 05 | T-P1.4-71 in `crates/daemon/tests/p1_4/errors.rs`; the setup run is T-O7-40 in `crates/agent/tests/o7/r_end.rs` |
| 06 | `crates/daemon/tests/p2_5/z_try_again.rs` |
| 22 | `scripts/tests/static.ps1`, which runs `end-look.ps1 -Judge` on its own table of right answers |

## Existing cases that change

| Case | Change |
| --- | --- |
| T-P1.3-37 | 5 attempts: four `retrying`, `attempts: 5`, no 6th request |
| T-P1.3-38 | 503 x4 then success, `attempts: 5` |
| T-P1.3-39 | none: one retry, then success |
| T-P1.3-40 | x5: `transient` after 5; x4 then success: 5 |
| T-P1.3-44 | five empty bodies, `attempts: 5` |
| T-P1.3-107 | 503 x5; attempts 1, 1, 5 |
| T-P1.3-116 | four first-byte timeouts stay at 4 **OPEN** |
| T-P1.3-118 | sequence 2 (429 x3, 503, 429) goes on after the 503 and ends at 5 with `rateLimited`. Sequence 1 ends at 5 as before, now at the cap. Sequence 3 is unchanged |
| T-P1.4-32 | 503 x5; `retrying` x4 |
| T-P1.4-66 | 503 x5, `attempts: 5` |
| T-P1.4-71 | 503 x5; TW1 and TW2 in its copy table |
| T-P1.6-07 | the two texts; the line of these two stops has a button |
| T-P1.6-45 d | gains a `transient` stop: Enter in the empty box sends nothing |
| T-P1.6-85 | `transient` by 503 x5 |
| T-P1.6-183 a | five log entries, attempts 1 to 5 |
| T-P1.5-52 | none: "one note" for each resume after a restart stays; T-POL1-07 has the provider errors |
| T-P2.6-99 to 101 | stay for the card; T-POL1-17 adds the button |
| T-D6-38 | "still retries a 503 up to 4 attempts" becomes 5 |
| T-O7-40 | the list of endings a setup run never shows gains "Try again", and "press Try again" and "send a message" in any letter case |
| T-UI-U6-12 | TW1 |
| EL-T8a, EL-T8b, the table of right answers, EL-T21 | T-POL1-20 to 22: E8a N7 or N8, E8b N7 |

- Tests that script exactly four 503s and then nothing may still pass, because the stand-in refuses the fifth request. They need the fifth 503, or they test the wrong thing.
- Tests on the real clock that end in an outage can now wait up to 30 seconds, where it was 14. I will list them when I read the tests.

## Answered (28 Dec 2026)

All readings stand, and the spec has them.

| | Question | Answer | Cases |
| --- | --- | --- | --- |
| Q1 | Mixed failures with a timeout last | The latest failure decides: 503 x3 and a timeout stop at 4. A connection that can't be made in time is a network failure (5); an answer whose body never starts is a first-byte timeout | 02 |
| Q2 | An answer that broke off with nothing but thinking | No new text, so no new note | 07 |
| Q3 | Tab with a card | A card that Tab reaches today, then Try again, then the next control | 17 |
| Q4 | Tab from Try again | On in the page's order, over the task's buttons, to the message box (changed 29 Dec: going straight back left those buttons out of reach) | 17 |
| Q5 | A setup run | Five attempts, like a chat | 05 |
| Q6 | The amended specs | P1.3 G7, P2.6 P3 and the look's E8 are named now | the table above |

TA1a is settled: first-byte timeouts stay at four attempts (Paril, 29 Dec).
