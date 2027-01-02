# The Usage page and daily limits: test cases (written from the spec, before any code)

Test agent, 1 Jan 2027, brought in line with v11 and with both outside reviews. Source: [b6-usage-and-limits.md](b6-usage-and-limits.md), v11, and the pictures it links. Also used, from `docs/`: [P1.2](p1.2-storage.md) C, U, S10, S13, S40, [P1.5](p1.5-resume.md) R, [P1.6](p1.6-app.md) I4, I8, Q5, S12, C8, C13, C28, [A3](a3-auto-flow.md) F, [A4](a4-auto-app.md) C3, [O5](o5-completion-judge.md) K, V, H4, [O7](o7-onboarding-run.md) H, [O3](o3-gate-runner.md) E5, [P2.1](p2.1-policy.md) E, [D5](d5-debate.md) DB5, [D6](d6-dream-schedule.md), [D10a](d10a-note-and-undo.md), [D10b](d10b-dream-screens.md) RU3, [C3](claude3-agent.md), [C4](claude4-switching.md), [C5](claude5-window.md), [pol1](pol1-try-again.md), [wake-loop.md](../deep-dives/wake-loop.md) "Usage and quota" and [dreams.md](../deep-dives/dreams.md). No product code was read. "(Qn)" points to an answer or an open question at the end. Case numbers stayed from v1, so the five new cases (68 to 72) stand in their group and not in order. **OPEN (Pn)** marks a row that waits for Paril's answer; it is written for the recommended one.

**What must hold for Paril.** Every case serves one of these promises:

1. A limit he set is never passed by surprise, from any place and with either provider.
2. Reaching it never costs him finished work.
3. Dreams take at most a fifth, and never the last tenth.
4. Without a limit nothing changes.
5. The numbers he sees are the numbers that were used.

## Where a case runs

- **[U]** unit: one crate, simulated clock, no waiting. The source check of L6 is also here.
- **[D]** daemon: over the pipe, on a temporary home, with the stand-in provider and the simulated clock.
- **[C]** app: vitest in jsdom on the fake relay.
- **[B]** browser: the preview page.
- **[R]** real app: the end-of-task look.

Where a case has two sizes, the smaller one runs on a pull request and the larger one in the daily full run (`SVAPNA_TESTS_FULL`, [ci.md](../ci.md)). The rows of a [D] table share one daemon for each provider: each row is a new simulated day with its limits set anew. A row that starts the daemon, damages a file or looks at what it holds in memory has one of its own.

Until the third pull request a switch in the code keeps the package off (Order of work). Every case runs with it on, but for T-USE-72.

No case waits for real time, asserts a measured time, or makes a live or paid call. No case reads or writes the real svapna home.

## Fixtures

- **BOTH**: the case runs twice, once with Gemini and once with Claude, from one script. The results are compared with each other after the provider's and the model's names are replaced. They must be equal. A case without BOTH says why one provider is enough.
- **T0** is Tue 5 Jan 2027, 10:00, in a zone fixed at +05:30. Local midnight is 18:30 UTC. Other zones are scripted offsets with the moments they change, so no case depends on the machine's zone data.
- **LIM(c, t)** sets the calls and the tokens of the provider under test in `[daily_limits]`: `gemini_calls` and `gemini_tokens`, or `claude_calls` and `claude_tokens`. A dash means not set.
- **USED(c, t)** puts `c` finished calls with `t` tokens in all into the meter, role `wake`, that ended today before T0. **DREAMT(c, t)** does the same with the role `dream`.
- **STAND** is the stand-in provider. It logs every HTTP request, `countTokens` apart. A script always holds one answer more than the case expects, so a request too many is seen and not taken for a refusal. An answer costs 1,000 in and 100 out unless the case says otherwise.
- **HOLD**: STAND keeps an answer back until the test releases it.
- **NOTHING SENT**: STAND logged no request and no `countTokens` after the named moment, and the meter and the totals files are byte for byte as they were.
- **STOPPED(unit)**: exactly one `error { kind: dailyLimit, limit: { provider, unit, amount } }` and then `taskState { stopped, dailyLimit }`; no `messageStarted` for the refused call; no outcome label; the task is open.
- **UNREADABLE**: as STOPPED, with the kind and the reason `limitUnreadable`, and `limit` naming the provider.
- **KEPT**: the earlier records of the chat and every file of the private copy are byte for byte as before the stop.
- **SPY**: the file seam. It counts reads and writes by path and can make one fail (locked, no access, disk full, cut before the rename).
- **Texts**, typed in the test and not taken from the code. `<P>` is Gemini or Claude.
  - **TC(n)** "You've reached your limit of n <P> calls for today. Finished steps are kept. The count starts over at midnight."
  - **TT(n)** the same with "tokens". With n = 1 both use the singular: "1 <P> call", "1 <P> token".
  - **TD** "svapna can't read your daily limit for <P> in config.toml, so it makes no <P> calls. Set the limit again or clear it."
  - **TN** "svapna can't read your daily limits in config.toml, so it makes no Gemini or Claude calls. Correct them in the file and start svapna again."
  - **TF** "svapna can't read config.toml, so it can't tell whether you set a daily limit, and makes no Gemini or Claude calls. Correct the file and start svapna again."
  - **TM** "svapna can't read what it used today, so it can't keep your daily limit for <P>. Finished steps are kept."
- **DQ(r, c)** is one dream request that reserves `r` tokens and costs `c`. The standard one is DQ(34,000, 27,000). It is a check that needs one call only and isn't reading (D5 BE4) unless said, so that neither reading's two thirds nor a debate's three calls get in the way. Dreams are on, with a yes for both providers, memory is `ok`, the PC is on mains, and the last input was at 21:55.
- **LINE** is a stop line of the kind `dailyLimit` or `limitUnreadable` in the app. **CHANGE** is its button "Change daily limit", **GO ON** its button "Continue".

---

## What counts (W)

**T-USE-01 What is one call** [D] BOTH (W1, W2, W5, W7)

| Row | What happens | Calls today | Meter rows |
| --- | --- | --- | --- |
| a | one agent call, answered at once | 1 | 1 |
| b | one agent call: 429, 503, then an answer | 1 | 1, `attempts` 3 |
| c | one agent call, five refused connections | 1 | 1, `attempts` 5, null tokens |
| d | a malformed tool call and its re-ask | 2 | 2 |
| e | one command in Auto: first check (Gemini only) and strong check | 2 on Gemini, 1 on Claude | the same |
| f | the check at a task's end, malformed, with its re-ask | 2 | 2 |
| g | a setup run of four turns | 4 | 4, role `wake` |
| h | one answer for a dream and one for its skeptic | 2 | 2 |
| h2 | the plan on a check's card (`showPlan`, O3 E5) | 1 | 1, role `wake` |
| i | an agent call that ends before any request, since the key is missing | 0 | 0 |
| j | three `countTokens` requests | 0 | 0 |
| k | a stored row with the role `futureRole`, and one with `summary` | 2 | 2 |
| l | Claude refuses its own reasoning, and the request is repeated without it (C3 R3; Claude only) | 2 | 2 |
| m | a dream's request refused twice for load, then answered (D6 C6) | 3 | 3 |
| n | a dream's request for which no connection is made | 0 | 0 |

- The providers may differ in rows e and l only: Auto's first check is off on Claude (C3 J3), and only Claude refuses reasoning.
- Rows c and n differ on purpose: a chat's call that couldn't connect has one row today, and a dream's has none (W2).
- After each row, LIM(n, -) with n = the row's calls stops the next agent call, and LIM(n + 1, -) lets it through. So the page and the limit count the same.
- The day's files in `usage/` are the ones that exist today, and `v` stays 1 in both.

**T-USE-02 What is a token** [D] BOTH (W3) **OPEN (P2)**
- Gemini answers with input 10,000, of which 9,500 come from the cache, and output 500, of which 200 are thinking. Claude answers with `input_tokens` 300, `cache_creation_input_tokens` 200, `cache_read_input_tokens` 9,500 and output 500. By hand: 300 + 200 + 9,500 = 10,000 in.
- Expected for both: 10,500 tokens. LIM(-, 10,500) stops the next call. LIM(-, 10,501) lets it through.
- Under (b): 500 that weren't read from the cache, plus 500 out, is 1,000 for both. The two limits become 1,000 and 1,001.

**T-USE-03 Calls without counts** [D] BOTH (W6)
- Setup: one call cut off before any count, one cut off with input 7 known and output unknown.
- Expected: 2 calls, 7 tokens, 2 calls without counts. LIM(2, -) stops the next call; LIM(-, 7) stops it; LIM(-, 8) doesn't. The same two calls with the role `dream` are 2 calls and 7 tokens of the dreams' share, while the night's cap counts both reservations in full (D6 B4). No unknown count is written or sent as 0.

**T-USE-04 The border of the day** [U] BOTH (W4, W8, L13) **OPEN (P1)**

| A call ends at (UTC) | Local | Counts for |
| --- | --- | --- |
| 2026-12-31 18:29:59.999 | 31 Dec 23:59:59.999 | 31 Dec 2026 |
| 2026-12-31 18:30:00.000 | 1 Jan 00:00 | 1 Jan 2027, though its row is in the meter file `2026-12` |
| 2027-01-01 00:00:00.000 | 1 Jan 05:30 | 1 Jan; the UTC midnight changes nothing |

- LIM(1, -), one call at 23:50 and a second try at 23:59:59.999: stopped. A try at 00:00:00.000: sent.
- Under (b): for Gemini the border is 08:00 UTC in winter and 07:00 UTC in summer, which is 13:30 and 12:30 here. Claude's rows stay.

**T-USE-05 Days of 23 and 25 hours** [U] BOTH (W4, L13, G2, D5, A11)

| Zone | The day | Begins (UTC) | Ends (UTC) |
| --- | --- | --- | --- |
| +01:00, +02:00 from 2027-03-28 01:00 UTC | 28 Mar, 23 hours | 27 Mar 23:00 | 28 Mar 22:00 |
| +02:00, +01:00 from 2027-10-31 01:00 UTC | 31 Oct, 25 hours | 30 Oct 22:00 | 31 Oct 23:00 |
| -04:00, -03:00 from 2027-09-05 04:00 UTC: 00:00 doesn't exist | 5 Sep, 23 hours, begins at 01:00 | 5 Sep 04:00 | 6 Sep 03:00 |
| -03:00, -04:00 from 2027-04-04 03:00 UTC: 23:00 to 24:00 comes twice | 3 Apr, 25 hours | 3 Apr 03:00 | 4 Apr 04:00 |

- For each: a call one millisecond before the beginning counts for the day before, one at the beginning for the day, one a millisecond before the end for the day, one at the end for the next.
- The limit's reset, the page's Today, the push of `usage.totals`, with no call and no change of a limit, and a dream that waits for midnight all come at the "Ends" moment, once. In the last row nothing resets at 03:00 UTC, when the clock goes back to 23:00.

**T-USE-06 The clock or the zone changes** [D] BOTH (W1, L13)
- Setup: LIM(5, -). At +05:30, four calls end on 5 Jan before 18:30 UTC and two after it, so 6 Jan has two.

Each row starts again from this setup.

| Then | "Today" | Expected |
| --- | --- | --- |
| at 20:00 UTC the zone becomes +00:00 | 5 Jan | 4 used: one more call is sent, the next is stopped |
| at 20:00 UTC the zone becomes +00:00, and +05:30 again with no call between | 6 Jan | 2 used |
| the clock is set back from 6 Jan 01:30 to 5 Jan 23:00 | 5 Jan | 4 used |
| the clock is set forward to 7 Jan | 7 Jan | 0 used |
| at 20:00 UTC the zone becomes +00:00, the daemon ends, `usage/<provider>.json` is deleted, the daemon starts | 5 Jan | 6 used: the rebuild files the rows by the new zone, and the next call is stopped. "This week" has 6 before and after |

- No row is rewritten in any of these. A day is never counted twice in "This week". The 5 Jan of the first row has 4 calls, not the 6 that the UTC times alone would give: a call stays under the day it was filed under. Only the last row, with its rebuild, gives 6.
- The check follows the new day at once. `usage.totals` with the new day reaches the windows within an hour, without a call: PR3's timer never waits longer. The same after a sleep over midnight.

**T-USE-07 A call under way at midnight** [D] BOTH (W8, L3, A5)
- Setup: LIM(3, -), two calls finished on 5 Jan. A third is sent at 23:59:50 and held until 00:00:10.
- Expected: at 00:00:05 the new day already has one call under way, so two more are sent and a third is stopped. After 00:00:10, 5 Jan has 2 calls and 6 Jan has 3.
- LIM(3, -) with three calls under way over midnight: the new day has no room until the next midnight.

## The limit (L)

**T-USE-08 The border of a call limit** [U] BOTH (L1, L2)

| Limit | Used | Next call |
| --- | --- | --- |
| not set | 5,000,000 | sent |
| 1 | 0 | sent |
| 1 | 1 | stopped |
| 3 | 2 | sent |
| 3 | 3 | stopped |
| 3 | 7 | stopped |
| 1,000,000 | 999,999 | sent |
| 1,000,000 | 1,000,000 | stopped |

**T-USE-09 The border of a token limit** [U] BOTH (L1, L2)

| Limit | Used | Next call |
| --- | --- | --- |
| 1 | 0 | sent |
| 1 | 1 | stopped |
| 100,000 | 99,999 | sent |
| 100,000 | 100,000 | stopped |
| 10,000,000,000 | 9,999,999,999 | sent |
| 10,000,000,000 | 10,000,000,000 | stopped |

- The last two rows don't fit in 32 bits. A count that wraps fails them.

**T-USE-10 Two fields, two providers** [D] BOTH (L2, A4, must not 1)

| Limits | Used | Next call |
| --- | --- | --- |
| LIM(3, 1,000,000) | USED(3, 30) | stopped, unit calls |
| LIM(100, 1,000) | USED(2, 1,000) | stopped, unit tokens |
| LIM(3, 1,000) | USED(3, 1,000) | stopped, unit calls (S8) |
| LIM(3, 1,000) | USED(2, 999) | sent |
| LIM(1, 1) on the other provider, used up there | nothing here | sent |

- In the last row a chat on the other provider is stopped at the same time, and this chat goes on to its end.
- [U] A made-up provider that can have no limit has room in every state: with the others used up, with `daily_limits` that isn't a table, with an unreadable `config.toml` and with an unreadable meter (L2).

**T-USE-11 Many chats at once** [D] BOTH (L3, A3)

| Limit | Used | Chats that start together | Requests | Stopped |
| --- | --- | --- | --- | --- |
| LIM(5, -) | 0 | 10 | 5 | 5 |
| LIM(5, -) | 3 | 10 | 2 | 8 |
| LIM(5, -) | 5 | 10 | 0 | 10 |
| LIM(6, -) | 0 | one chat whose first answer asks for a command, then 4 chats on HOLD, then the strong check of that command (the first check is off) | 1 + 4 + 1 = 6 | the next, whoever asks |

- Each chat needs one call, but for the last row. In the first three rows all answers are on HOLD until every chat has asked, so the order of the answers can't help. The case runs with 5 fixed orders of arrival on a pull request, among them first to last and last to first, and with 20 in the daily run.
- The meter has as many rows as there were requests.

**T-USE-12 Tokens may go over, by what is under way** [D] BOTH (L4, A2, must not 3) (Q24) **OPEN (P11)**
- Setup: LIM(-, 100,000), USED(1, 99,999). Three chats ask at once; each answer costs 40,000.
- Expected: three requests, three whole answers, stored to the last character. The day stands at 99,999 + 120,000 = 219,999. The next call of each chat is stopped, unit tokens.
- With one chat: the call that crosses finishes, and its tool call is run and stored. The next request isn't sent.
- The same with the three calls being an agent's, a strong check's and a check's at a task's end, each in a chat of its own, and a dream's beside them: one for each chat and one for the dream.
- Under (b): each call is counted first, and one that might not fit isn't sent. No day ends above its limit.

**T-USE-13 How a place ends** [D] BOTH (L3, L12, W2, G5, A15) (Q23)
- Setup: LIM(1, -). The first call of the row ends as the row says. Then a second chat asks.

| | The first call | Meter row | Second chat |
| --- | --- | --- | --- |
| a | no key | none | sent |
| b | the request is too long for the model; the end check's K9 | none | sent |
| c | the user stops the task between the check and the request | none | sent |
| d | a dream's request for which no connection is made; LIM(5, -) with 3 others used, and then two chats ask | none | both are sent: 5 |
| e | the user stops it during the answer | one | stopped |
| f | the user stops it during a retry wait | one | stopped |
| f2 | a judge's call, dropped since the user stops the task during the answer | one, with the judge's role | stopped |
| f3 | the chat changes to the other provider during a retry wait; the second chat asks at the old provider | one | stopped |
| g | five attempts fail to connect | one | stopped |
| h | its part of the program panics **before** the sender has marked it as sent | none | sent |
| i | its part of the program panics **after** the first attempt began, before the first byte of the answer; also as a judge's call | none | stopped: it counts as one call, with unknown tokens |
| i2 | the same as a dream's call, set up as d | none | one is sent, the other is stopped |
| j | the answer ends, and the row can't be written (SPY) | none | stopped: it counts as one call, with its tokens |

- In i and j the page's use is "1 of 1 used today", the table has no row for it, and the line under it says "1 call not recorded".
- **A cancelled call counts once** (e, f, f2 and f3, each also with LIM(2, -)). From the cancelling to the written row, `used.calls` is 1 at every moment, and it is 1 after it. `notRecorded` stays 0, and the page has no line "not recorded". With LIM(2, -) the second chat is sent and a third is stopped. When the row of a cancelled call can't be written, it still counts once, and `notRecorded` is 1.
- A call that is cancelled before its first attempt began is c: no row, and the place is free.
- i and j after midnight: 0 used, and the next call is sent. Dropped at 00:00:10, a call that was sent at 23:59:50 counts for the new day. After a new start of the daemon the call of i and j is gone from the count.
- While the first call is under way, no moment shows 0 or 2 calls: `usage.get` is asked before, at and after the writing of its row, and `used.calls` is 1 each time. `notRecorded` is 1 in i and j once the call has ended, and 0 before.

**T-USE-14 Repeats** [D] BOTH (L5, L8) (Q23)

| Repeat | Limit | Expected |
| --- | --- | --- |
| attempts 2 to 5 of one call, the limit lowered to 1 during the first wait | LIM(9, -), then LIM(1, -) | the attempts go on and the answer is used; the next call is stopped |
| a layer 1 re-ask | LIM(1, -) | the first call is sent, the re-ask isn't |
| Claude refuses its own reasoning and svapna would repeat the request without it (C3 R3; Claude only) | LIM(1, -) | the repeat isn't sent; one row; STOPPED. With LIM(2, -) it is sent |
| the chat changes to the other provider during a retry wait (C4 S3), the other one being used up | LIM(1, -) there | the old call ends with its row; nothing is sent to the other one; the stop names the other one. At the old provider `used.calls` is 1 and `notRecorded` 0; at the new one nothing is added |

**T-USE-15 Every place, with the limit reached just before it** [D] BOTH (L5, L6, W7, A6, must not 1) (Q60)

| Place | NOTHING SENT, and |
| --- | --- |
| the first call of a task | STOPPED |
| the plan on a check's card (`showPlan`, O3 E5) | no note of the kind `planRequest` is stored; the card comes with `plan: "unavailable"`, and the run ends `waiting`, as after any failed plan call. There is no LINE and no stop reason; the user can answer the card; KEPT (Q60) |
| the summary of a long chat (R7a), once batch 5 has added it | T-USE-71 |
| the call after a tool's result | STOPPED, KEPT |
| a layer 1 re-ask | STOPPED, KEPT |
| the first call after a resume, after a restart too | STOPPED, KEPT |
| a setup run's first and third call | STOPPED |
| Auto's first check (Gemini) and its re-ask, strong check and its re-ask | T-USE-33 |
| the check at a task's end, and its re-ask | T-USE-34 |
| a dream's call and its skeptic's | T-USE-36 to 46, 68 |

- Each request is made long enough that svapna would ask `countTokens` first (over 85% of the context size). None is asked, for a dream neither (D4's first step).
- In no row is anything stored about the refused call: no note for it, no record of a judge, no `summaryStarted`. The place is asked for first (L6).

**T-USE-16 No call without a place** [U] (L6)
- Small samples that must not compile, each checked for the reason it fails: a model call without a pass; `countTokens` without the answer of a look; a second call with a pass that was used, also after the first call was cancelled; a copy of a pass, and of a place; the place itself given to a call in place of its pass; the answer of a look used for a call; a place or a pass made by hand in another crate; two rows written with one place. Beside each stands its correct twin, which compiles.
- A place and its pass come together as two values, from the one function and never apart. A cancelled call takes the pass with it, and the place is still there for its row.
- The source check passes on the repository. It fails on a planted file outside tests that names the helper which makes places for tests, and passes on the same file inside a test.
- It needs no provider: it looks at the code and not at a call.

**T-USE-71 The summary of a long chat** [D] BOTH (R7a, L6, SU8, S14, A16)
- It can be run only once batch 5 has the summary. "Needed" is a chat that no longer fits without it, "ahead" one whose next step still fits.

| Row | Limit and use | The summary is | Expected |
| --- | --- | --- | --- |
| a | LIM(50, -), 48 used | ahead | it is made, call 49; the agent's call is the 50th |
| b | LIM(50, -), 49 used | ahead | it is skipped, with no `summaryStarted`; the agent's call is the 50th |
| c | LIM(50, -), 48 used and one call of another chat under way | ahead | as b: fewer than two are left |
| c2 | LIM(50, -), 48 used. Chat A wants a summary and chat B its next call, at the same moment; A's request for a place is answered first | ahead | the summary is call 49, B's is the 50th; A's own call is stopped |
| c3 | the same, B is answered first | ahead | B's is call 49; the summary is skipped, with no `summaryStarted`; A's own call is the 50th |
| c4 | LIM(50, -), 48 used, and two chats each want a summary at the same moment | ahead, both | one is made, call 49, and the other is skipped; the 50th is an agent's call |
| d | LIM(50, -), 49 used | needed | it is made, call 50, and kept; the task then stops: STOPPED, KEPT |
| e | d, then "Continue" with room | | no second summary; the agent's request begins from the one that was kept |
| f | LIM(50, -), 50 used; "Continue" three times without room | needed | NOTHING SENT, STOPPED each time, and no `summaryStarted` at all |
| g | f, then midnight and "Continue"; the first summary fails | needed | a second one is tried: none of the tries was used up in f |
| h | LIM(-, 100,000), 99,999 used | ahead | it is made: a token limit keeps nothing back. The task then stops |
| i | a damaged limit; an unreadable meter with a limit | either | no `summaryStarted`; UNREADABLE |

- In c2 to c4 the two requests for a place are released together, 20 times on a pull request and 200 in the daily run, besides the two fixed orders. In none is the 50th call a summary made ahead of need, and in none are there 51.

**T-USE-17 The check is cheap, and absent without a limit** [D] BOTH (L2, L7)
- With no limit: between the moment a call is wanted and its request, SPY sees no read of `config.toml` or of anything in `usage/`, and no simulated time passes.
- With a limit: the same. The check adds no read, no write and no copy of the history, with a chat of 1 message and with one of 5,000. Only a meter that couldn't be read is read again (T-USE-22).

**T-USE-18 Saved during a run** [D] BOTH (L8, L9, A8)

| Step | Expected |
| --- | --- |
| two chats run, each with a call on HOLD; 7 calls are finished today; `usage.setLimits` with calls 5 | `{}`; both answers finish; both chats stop at their next call, TC(5); the daemon wasn't restarted |
| calls 5 becomes 9 (9 finished now) | the next call is still stopped |
| calls 9 becomes 10 | nothing goes on by itself; after Continue one call is sent, the next is stopped |
| the limit is taken out | after Continue the task goes on to its end |

- Two saves of the same field at the same moment from two windows: one of the two numbers holds, and the running state is the same as the file. Two fields: T-USE-70.

**T-USE-19 The save can't be written** [D] BOTH (L8, A8)
- Rows: `config.toml` locked for over 2 seconds; no access; disk full; cut before the rename. Old limit 5, new limit 50, 5 used.
- Expected in each: an error, and not `{}`; the file is byte for byte as before; the old limit holds for the next call and after a restart. Locked for 1 second: `{}`, and the new limit holds.
- With no old limit and a new limit of 5: none holds.

**T-USE-20 Damaged values** [D] BOTH (L1, L10, A9, must not 2)

| In `[daily_limits]` | Expected |
| --- | --- |
| `gemini_calls = 0`, `-1`, `1000001` | damaged |
| `"500"`, `5.0`, `true`, `[500]`, `{ n = 5 }`, a date | damaged |
| `gemini_tokens = 0`, `10000000001`, `"2M"` | damaged |
| `9223372036854775807`, the largest whole number of TOML | damaged |
| `9223372036854775808`, one more | the file is no valid TOML 1.0, so the whole file can't be read: `config` is `unreadable`, and T-USE-21 holds |
| `1`, `1_000_000`, `10_000_000_000` (tokens) | valid |
| calls damaged, `gemini_tokens = 1000000` and 10 used | no call: one damaged field is enough |
| `daily_limits = 5`, or `daily_limits = []`, in place of the table | no call to either provider, and the stop has TN; `usage.setLimits` is refused for every field, a clear too, and the file stays byte for byte; `usage.get` has `config: "limitsNotATable"`; corrected in the file and started again, `config` is `ok` and the limits hold (Q48, Q51) |
| an empty table | no limit, no warning |
| `gemini_call = 50`, `openai_calls = 5` | no limit; one config warning for each, which names exactly the key, at each start and to each window that connects; the line stays in the file, after a save too; the page shows "No limit" |

- For Claude the same with its own keys.
- In every row but the one without a table and the one that is no valid TOML, `config` is `ok`, also with all four fields damaged at once, where `damaged` names both fields of both providers.
- An unknown key elsewhere in the file stays silent, as today (S15).
- Damaged means: NOTHING SENT, UNREADABLE with TD, one config warning that names exactly the key, and no call from any place of T-USE-15. But for the row without a table, which has TN in place of TD, a chat on the other provider runs to its end.
- But for the row without a table: after `usage.setLimits` with a good number or with `null` for that field, the next call follows it at once, and the warning isn't sent to a window that connects later.

**T-USE-21 The whole file can't be read at the start** [D] and [C] BOTH (L11, R1 to R3, PR1, PR3, A9) **OPEN (P6)**
- Rows: a missing bracket far from any limit; the same key twice; a number of T-USE-20 that is no valid TOML; the file locked for over 2 seconds. Each once with a limit of 100 calls in the file and once with no limit in it.
- Expected in each: no call to Gemini or Claude from any place of T-USE-15: NOTHING SENT, UNREADABLE with TF, KEPT. A setup run has TF too. No dream starts, and none is due. The line under the status line ends with TF. Every other setting has its default, and everything that needs no model works. `usage.get` has `config: "unreadable"`, and `room` is `unreadable` for both.
- [C] The page shows its tables, and TF in place of the fields. "No limit" and "Clear it" are nowhere on it, and Save isn't on. CHANGE puts the focus on TF.
- `usage.setLimits` is refused, and the file stays byte for byte, also when it was repaired meanwhile. After the repair and without a new start: still no call, and CHANGE still stands there, after a day too. After the start: the file's limit holds, GO ON stands there, and nothing goes on by itself.
- A missing file isn't an unreadable one: no notice, `config: "ok"`, and calls go out.
- The file is broken while svapna runs: nothing stops until the next start. A save is refused (T-USE-70).
- Under (a): calls go on with no limit, and the notice says so. Under (c): as here when the text of the file holds `daily_limits`, as under (a) when it doesn't.

**T-USE-22 The meter can't be read** [D] and [C] BOTH (L12, W1, G13, PR1, PR3)

| The meter | With a limit | With none |
| --- | --- | --- |
| a broken line in the middle, no totals file | NOTHING SENT, UNREADABLE with TM | as today |
| a totals file with a higher `v` | the same | as today |
| locked for over 2 seconds | the same; once it is free, calls go out again without a new start, as below | as today |
| a torn last line | it is skipped, and the limit holds with the rest | as today |
| no totals file, a good meter | rebuilt; the limit holds with the meter's sum | as today |
| no meter at all | 0 used | as today |

- In the first three rows `usage.get` leaves `periods`, `used` and `notRecorded` out for that provider, `usage.totals` leaves `used` out, and `room` is `unreadable` with a limit and `open` without one. [C] "svapna can't read its usage records." stands in place of the table, with no zero anywhere, and no line of use under the fields (Q62). The fields work: clearing the limit there lets the next call go.
- **It is tried again.** SPY counts the reads. Ten chats, the page and `/dream now` ask within 5 simulated seconds: one read. The file is free after 3 seconds: a call at 4 seconds is still refused, one at 5 seconds after the last read is sent, and the limit holds with the meter's sum. With no window connected and nobody asking for an hour there is no read.
- **Without a press.** Nobody touches anything for an hour, and the file stays locked. SPY counts the reads:

| Window connected | The provider has a limit | The Usage page is open | Reads |
| --- | --- | --- | --- |
| no | yes | no | none |
| yes | yes | no | one every 5 simulated seconds, and no more when others ask too |
| yes | no | no | none |
| yes | no | yes | one every 5 simulated seconds, each for a `usage.get` of the page; the daemon makes none by itself |

- In the second and fourth row the file is then free. Within 5 seconds `usage.totals` has `room: "open"` and `used`. In the second row GO ON stands in the chat that stopped for it. In the fourth the page's tables and its line of use are back. No chat goes on by itself. Once the meter is read, it isn't read again, and the page stops asking. When the window goes, or the page is left without a limit, the reads end.
- The other provider, with a good totals file and a limit of its own, isn't affected where only `usage/<provider>.json` is bad. A broken line in the shared meter file counts for both.

**T-USE-23 A row that can't be written, and a daemon that dies** [D] BOTH (L12, L3, S4)

| Row | Setup | Expected |
| --- | --- | --- |
| a | LIM(3, -), four chats one after another; SPY makes each append to the meter fail | three requests, the fourth is stopped. By tokens the same: LIM(-, 3,300) with 1,100 for each call |
| a2 | a, then the totals file is deleted and rebuilt while the daemon runs | still 3 used: the three stand beside the totals |
| a3 | a, then midnight | 0 used on the new day, and "Yesterday" shows none of the three |
| b | a, then the daemon is started again | 0 used: the three are gone |
| c | the row is written, the totals file isn't, then a kill | after the start the totals are rebuilt: nothing is lost, nothing counts twice |
| d | LIM(5, -), 2 used; killed in the middle of an agent's answer | the repair's row counts: 3 used; the resume's first call makes it 4 |
| e | as d, killed at 23:50 and started at 09:00 | the repair's row counts for the new day |
| f | as d, killed before the first byte of the answer, or during a check's or a dream's call | 2 used: that call is missing in the count, one at most for each chat and one for a dream |

**T-USE-24 Any order of everything** [U] BOTH (L2, L3, L4, must not 1)
- Random sequences from fixed seeds, 100 on a pull request and 1,000 in the daily run, the 100 being the first of the 1,000: calls of every role that start, end, fail, are cut, panic before and after sending, can't be recorded or never go out; limits set, lowered, raised and taken out; midnights; restarts between calls. The test keeps its own count from STAND's log and never asks svapna for it.
- Expected at each request: with a call limit n, the calls of that day, this one included, are at most n. With a token limit, the tokens of that day were under it when the call was let through. No call is refused while there is room. A call that the daemon forgot at a restart is left out of the test's count, and no other.

## When the limit is reached (R)

**T-USE-25 The plain stop** [D] BOTH (R1, R2, PR4, PR6, A1)
- Setup: LIM(3, -). The task reads a file, edits it, edits it again, and would then go on.
- Expected: three requests; the fourth isn't sent; STOPPED(calls) with the amount 3; the text is TC(3); three meter rows; KEPT. The chat's state is `stopped`. The sidebar and the task's actions are those of a stop after a provider error.
- One diagnostics line for the stop: provider, unit `calls`, limit 3, used 3, role `wake`. It holds no text of the user's, the agent's or a file's.
- With the providers swapped the result is the same but for the name.

**T-USE-26 The words** [D] BOTH (R2, L11, S8)

| Why | Text |
| --- | --- |
| LIM(500, -), 500 used | TC(500) |
| LIM(1000000, -), all used | TC with "1,000,000" |
| LIM(-, 2000000), all used | TT with "2,000,000" |
| both reached | TC |
| calls damaged, tokens reached | TD |
| `daily_limits` isn't a table | TN, the same with both providers |
| `config.toml` can't be read | TF, the same with both providers |
| a limit, and a meter that can't be read | TM |
| LIM(1, -) | TC(1): "your limit of 1 Gemini call for today" |
| LIM(-, 1) | TT(1): "your limit of 1 Gemini token for today" |

- None of them says "quota", "Google", "Pacific" or "Console", or names a price. A stop the provider itself makes keeps its own text and kind.

**T-USE-27 Nothing finished is lost** [D] BOTH (R1, A7, must not 3)

| The limit is reached | After "Continue" with room |
| --- | --- |
| between a tool's result and the next call | the request holds the result once; no tool runs again |
| at a layer 1 re-ask | the re-ask is sent, with what it needs |
| at the strong check, and the user then allows the command; the agent's next call is stopped | the command has run once, and its result is in the next request |
| in the third task of a chat | the first two tasks and their outcomes are untouched |

- In each row KEPT holds at the stop, and the task ends as the same script without a limit does: the same files, the same outcome. Only the stop, the `resumed` record and its note are added.

**T-USE-28 A queued message** [D] and [C] BOTH (R1, R3, P1.6 C13)
- Setup: messages B and C are queued while a tool runs. The limit is reached at the next call.
- Expected: neither is stored in the history and neither is lost. Both move to `returned`, in order, and the window puts them back into the message box. The tool's result stays in the history.
- "Continue" with room: the request holds the tool's result and not B or C. The daemon started again before that: B and C are still in `returned`.
- B sent by hand from the box while there is no room: T-USE-32.

**T-USE-29 Which button, and when** [C] BOTH (R3, PR3, L10 to L12, A5, S8) (Q49, Q51)

| The newest stop is LINE, and | Button |
| --- | --- |
| `room` of the chat's provider is `reached` | CHANGE |
| the day changes, and `room` becomes `open` | GO ON |
| the limit is raised over today's use, or taken out, here or in another window | GO ON |
| the limit is raised to exactly today's use | CHANGE |
| the chat's model changes to the other provider, whose `room` is `open` | GO ON |
| the chat's model changes to the other provider, whose `room` isn't `open` | CHANGE, which opens the page at that other provider: it is the one without room for this chat now |
| the limit is lowered again | CHANGE |
| the stop is `limitUnreadable`, and `room` is `unreadable` | CHANGE |
| the same, and the limit was set or cleared | GO ON |
| the stop is `limitUnreadable` because `daily_limits` isn't a table, and the chat's model changes to the other provider | CHANGE, since neither has room |
| the same, and the file was corrected, but svapna wasn't started again | CHANGE |
| the same, and svapna was started again | GO ON |
| the stop is TF's, and the chat's model changes to another Gemini or Claude model, or the file is corrected | CHANGE |
| the same, and svapna was started again | GO ON |
| the last place is taken by a call of another chat, which then ends without having sent anything | CHANGE, then GO ON |
| any of these stops, TN's and TF's too, and the chat moves to a model that can have no limit, such as one on this PC. It can be run in the real app only once batch 8 is in; here with a made-up provider | GO ON |
| the task runs, is finished, closed or discarded | none |
| an older LINE higher up | none |
| the window is opened again, the daemon is started again | as the first rows say |

- There is never more than one of the two. No other kind of stop has CHANGE. LINE never has "Try again". The table is typed on `StopReason`, so that a new reason doesn't compile without a row.
- CHANGE opens the Usage page, sends nothing and puts the focus as follows, at the provider that has no room for this chat now:

| Why | Focus |
| --- | --- |
| calls ran out | its "Calls a day" |
| tokens ran out | its "Tokens a day" |
| both ran out; both are damaged | its "Calls a day" |
| one is damaged, the other is fine | the damaged one |
| `daily_limits` isn't a table; `config.toml` can't be read | the words in place of its fields |
| the meter can't be read | "svapna can't read its usage records." at that provider, though its fields are there |

- With GO ON the line is muted and reads, in place of TC(500): "Stopped at your limit of 500 Gemini calls. Finished steps are kept. You can go on now." For tokens it names them, and a limit of 1 has the singular. For `limitUnreadable`, from a damaged limit, from `daily_limits` without a table, from an unreadable file and from an unreadable meter alike, it reads: "Stopped because svapna couldn't read your daily limit for Gemini. Finished steps are kept. You can go on now." After a change to a model of the other provider the line still names the provider whose limit stopped it. With CHANGE it isn't muted and has the stop's own text. The stored text doesn't change, and when the room goes the first look is back.

**T-USE-30 Continue** [D] and [C] BOTH (R3, PR4, C4 S5, pol1 TN1 and TB4 to TB7)
- [D] `chat.resume` after each of the two stops, with room: one `resumed` record, the task goes on from its finished steps, no new user message. The note for the model is "The previous run stopped. Continue the task from where it stopped." with svapna's usual beginning. It doesn't speak of a provider error.
- [D] `chat.resume` without room, as when two windows race: it is accepted, NOTHING SENT, and a second STOPPED with the same words follows. Three of these and then one with room: the request holds the note once.
- [C] A double click, a held Enter, a press while offline, a refusal, the focus afterwards, Tab from the message box: as T-POL1-12 and 14 to 17 have them for "Try again", for both buttons. One press sends one `chat.resume`, and Enter in an empty message box sends none.

**T-USE-31 Nothing goes on by itself** [D] BOTH (R4, S13, A5, must nots 4 and 6)
- Setup: three chats stopped by the limit. `tasks.resume_after_restart` is on.
- Rows: midnight, and then 24 hours; the limit raised; the limit taken out; the daemon ended and started again, before and after midnight; a window that closes and opens; 5 minutes offline.
- Expected in each: NOTHING SENT. The three chats are `stopped`. No chat's model has changed, and nothing asked the user for a limit.
- A chat that was cut off by the restart, and not stopped by the limit, resumes as today, and the check stands before its first call.
- The same with three chats stopped by `limitUnreadable`, once the meter can be read again or svapna was started with a corrected file.

**T-USE-32 A new message** [D] BOTH (R5)
- Without room: the message is stored, NOTHING SENT, a second STOPPED, the same task. Three such messages are kept in order.
- After midnight, a fourth message: the same task goes on, and its request holds all four in order.

**T-USE-33 Auto's checks** [D] and [C] (R6, A3 F4, A4 C3, A6, A7)
- The chat is on the provider without a limit, and the checks are on the one with it. Gemini's checks are the first and the strong one; Claude's is the strong one alone.

| Row | Checks on | Limit | Expected |
| --- | --- | --- | --- |
| a | Gemini | LIM(1, -), 1 used | no check is sent; a command that Ask would ask about gets a card with `judgeUnavailable`, cause `dailyLimit`, and Ask's answers |
| b | Gemini | LIM(1, -), 0 used | the first check is sent and isn't sure; the strong one isn't sent; the card as in a; one row, `judgeLight` |
| c | Gemini | LIM(2, -), 0 used | the strong answer is malformed; its re-ask isn't sent; the card as in a |
| c2 | Gemini | LIM(1, -), 0 used | the first check's answer is malformed; its re-ask isn't sent, nor the strong one; the card as in a |
| d | Gemini | LIM(1, -), 0 used | the first check says harmless: the command runs, no card |
| e | Claude | LIM(1, -), 1 used | as a |
| f | either | a damaged limit, or a limit and an unreadable meter | as a, with the cause `limitUnreadable` |
| g (S17) | either | as a, e or f | a command that one of the user's allow rules covers in Ask runs without a card |
| h | either | as a, e or f | a command that the rules deny is denied; one already blocked or denied in this task still asks |

- The commands that were in the last answer of the agent are all handled so, each by its own row.
- [C] The card's first line, whole: "The judge couldn't run (your limit for Claude is used up for today), so svapna asks, as it would in Ask mode." For f: "The judge couldn't run (svapna can't read your daily limit for Claude), so svapna asks, as it would in Ask mode." The same with Gemini. With `quotaExhausted` the old words stay.
- The chat stays in Auto. After midnight, or once the limit can be read, the next command is checked again.

**T-USE-34 The check at a task's end** [D] BOTH (R7, O5 K10, H4, A6, A7)

| Row | At the check's provider | Expected |
| --- | --- | --- |
| a | the limit is reached | nothing sent, no row, no log record; `couldNotRun { dailyLimit }` |
| b | LIM(1, -), 0 used, the first answer malformed | one request; the re-ask isn't sent; the first row and record stay; `couldNotRun { dailyLimit }` |
| c | the limit is damaged; a limit and an unreadable meter | as a, with `limitUnreadable`, and not `transient` |
| d | no limit, and an unreadable meter | the check runs, as today |
| e | room, but the provider's own quota is used up | `couldNotRun { quotaExhausted }`, as today |

- In a to c the chat, which is on the other provider, isn't stopped. The task commits, and its changes wait for the user's yes, with the reason that the judge couldn't run. Nothing is brought back before it. The result is never `done`.

**T-USE-35 A setup run** [D] and [C] BOTH (R8, O7 H4, H6)
- LIM(2, -): the run stops before its third call. The task stays open and stopped, no proposal is stored, and the project can start another setup run. Started again at once: it stops before its first call. Started after midnight, or after the limit was raised: it runs to its end.
- The text: "You've reached your limit of 2 Gemini calls for today. Run the setup again once the count has started over, or change the limit." For LIM(-, 2,000,000) it says "2,000,000 Gemini tokens". A damaged limit gives TD, `daily_limits` without a table TN, and an unreadable `config.toml` TF. An unreadable meter gives "svapna can't read what it used today, so it can't keep your daily limit for Gemini." None of them says that finished steps are kept.
- CHANGE stands there, and GO ON never, also with room. `chat.resume` answers `notResumable`.

## Dreams (D)

**T-USE-36 A fifth and nine tenths** [U] BOTH (D1, D2, D8)

| Limit | A fifth | Rounded down | Nine tenths | Rounded down |
| --- | --- | --- | --- | --- |
| 1 | 0.2 | 0 | 0.9 | 0 |
| 4 | 0.8 | 0 | 3.6 | 3 |
| 5 | 1 | 1 | 4.5 | 4 |
| 9 | 1.8 | 1 | 8.1 | 8 |
| 10 | 2 | 2 | 9 | 9 |
| 503 | 100.6 | 100 | 452.7 | 452 |
| 999,999 | 199,999.8 | 199,999 | 899,999.1 | 899,999 |
| 1,000,000 | 200,000 | 200,000 | 900,000 | 900,000 |
| 10,000,000,000 | 2,000,000,000 | 2,000,000,000 | 9,000,000,000 | 9,000,000,000 |

- For each limit a request that ends exactly on the rounded number fits, and one that ends one above it doesn't.
- For every limit from 1 to 10,000 the two numbers equal whole-number division of `limit` by 5 and of `limit * 9` by 10. So no rounding of a fraction gets in.

**T-USE-37 Each rule binds alone** [U] BOTH (D1, D2, D3, A10)
- Each request is DQ(34,000, 27,000), as many as go out on one day before the first refusal. What the run does then is T-USE-38 and 41. "Cap" is the night's.

| Row | Limit | Others used | Cap | Requests | By hand |
| --- | --- | --- | --- | --- | --- |
| a, the share | LIM(-, 500,000) | 0 | 1,000,000 | 3 | a fifth is 100,000: 34, 61 and 88 thousand fit, 81 + 34 = 115 doesn't |
| b, nine tenths | LIM(-, 500,000) | 400,000 | 1,000,000 | 1 | 450,000: 434 fits, 427 + 34 = 461 doesn't |
| c, the cap | LIM(-, 10,000,000) | 0 | 60,000 | 1 | 34 fits, 27 + 34 = 61 doesn't |
| d, the share in calls | LIM(12, -) | 0 | 1,000,000 | 2 | 12 / 5 = 2.4 |
| e, nine tenths in calls | LIM(12, -) | 9 calls | 1,000,000 | 1 | 10.8, so 10: 9 + 1 fits |
| f, both fields | LIM(12, 500,000) | 0 | 1,000,000 | 2 | calls end it before tokens |
| g, exactly | LIM(-, 170,000) | 0 | 1,000,000 | 1 | a fifth is 34,000 |
| h, one short | LIM(-, 169,999) | 0 | 1,000,000 | 0 | 33,999.8, so 33,999 |
| i, no limit | none | any | 150,000 | 5 | 108 + 34 = 142 fits, 135 + 34 = 169 doesn't |
| j, dreamt before | LIM(12, -), DREAMT(1, 0) | 0 | 1,000,000 | 1 | a `/dream now` at noon counts for today's share |

- The run stops before the request that doesn't fit, and never in the middle of one.

**T-USE-68 A third is left for debates** [U] BOTH (D3, D5a, D6 B6, D5 DB5 to DB7, S10, S16) (Q46, Q50, Q54)
- A reading request is DQ(12,000, 10,000). A debate is three calls of DQ(8,000, 5,000) each, so it needs 24,000 and costs 15,000. There is work for twenty of each. The cap is 150,000.

| Row | Limit | Used before the run | Reading may use | Readings | Debates | By hand |
| --- | --- | --- | --- | --- | --- | --- |
| a | none | 0 | 100,000 | 9 | 3 | 80 + 12 = 92 fits, 90 + 12 doesn't; 90, 105 and 120 + 24 fit in 150, 135 + 24 doesn't |
| b | LIM(-, 10,000,000) | 0 | 100,000 | 9 | 3 | the share of 2,000,000 is more than the cap |
| c | LIM(-, 300,000) | 0 | 40,000 | 3 | 1 | the share is 60,000: 20 + 12 = 32 fits, 30 + 12 = 42 doesn't; 30 + 24 = 54 fits, 45 + 24 = 69 doesn't |
| d | LIM(-, 300,000) | dreams 15,000 | 30,000 | 2 | 1 | 45,000 are left: 10 + 12 = 22 fits, 20 + 12 = 32 doesn't; 35 + 24 = 59 fits, 50 + 24 = 74 doesn't |
| e | LIM(45, -) | 0 | 6 calls | 6 | 1 | the share is 9, two thirds are 6, and 3 are left |
| f | LIM(35, -) | 0 | 4 calls | 4 | 1 | the share is 7, two thirds are 4.67, rounded down to 4, and 3 are left |
| f2 | LIM(34, -) | 0 | 4 calls | 4 | 0 | the share is 6, two thirds are 4, and 2 are left, so no debate begins |
| g | LIM(20, -) | 0 | 2 calls | 2 | 0 | the share is 4, two thirds are 2.67; 2 are left, and a debate needs 3, so none of its calls is sent |
| g2 | the dream model's provider LIM(34, -), the skeptic at the other one without a limit | 0 | 4 calls | 4 | 0 | 2 are left at the dream model's provider. The debate would need only 2 there, but all three are looked for there (S16) |
| g3 | the same with LIM(35, -) | 0 | 4 calls | 4 | 1 | 3 are left; the debate takes 2 of them, and 1 at the other provider |
| g4 | LIM(45, -) for both, the skeptic at the other one, which is used up | 0 | 6 calls | 6 | 1 | the skeptic's call goes to the dream model (D5a), so the debate takes 3 there |
| h | LIM(45, 300,000) | 0 | 6 calls, 40,000 | 3 | 1 | tokens end reading first, as in c |
| i | LIM(-, 300,010), and only three reading requests: two of DQ(10,000, 10,000), then DQ(20,002, 10,000) | 0 | 40,001 | 2 | 2 | the share is 60,002 and two thirds are 40,001.33, rounded down: 20,000 + 20,002 = 40,002 doesn't fit; 20 + 24 = 44 and 35 + 24 = 59 fit, 50 + 24 = 74 doesn't |
| j | LIM(25, -), and only one reading request | 0 | 3 calls | 1 | 1 | the share is 5; reading leaves 4, a debate takes 3, and 1 is left |

- **Again after the wait.** LIM(-, 300,000), others used 255,000. Reading may use 40,000. One reading fits (267 of 270 thousand), the second doesn't (265 + 12 = 277), and the run waits. After midnight the two thirds are worked out anew from the whole new share: three readings and one debate, as in c. With the old sum it would be two.
- **Again when a limit changes.** LIM(-, 300,000), and three readings are done, as in c. The limit then becomes 600,000. The share is 120,000, of which 90,000 are left, and two thirds of these are 60,000. Five more readings fit (40 + 12 = 52 does, 50 + 12 = 62 doesn't), which makes 80,000; the 30,000 read before don't count against the 60,000. Then two debates: 80 + 24 = 104 and 95 + 24 = 119 fit in 120, 110 + 24 doesn't (Q56).
- **A debate that loses its room.** LIM(50, -), 35 used by others, so nine tenths leave 10 calls. The advocate's answer is on HOLD while chats use up what is left up to 45. Expected: the skeptic's call isn't sent, there is no verdict, the candidate isn't refused and doesn't count a failed night (D5 DB7). D2 refused, so the run waits for midnight; then the skeptic's and the validator's calls are sent, and the advocate's isn't sent again: three calls in all, and one verdict. The look before the debate held no places: the chats got all they asked for (Q57).
- The same, but D1 refuses: the limit becomes 5, whose fifth is 1, while the advocate's answer is on HOLD. The model steps end for the night. The limit is 50 again on the next night: the debate goes on with two calls, and no answer is paid for twice.

**T-USE-38 The run sent a request today, and the share is used up** [D] BOTH (D1, D5, D5d, D5e, D6 B7)
- Setup: LIM(12, -), so the share is 2. The run starts at 22:05 on 5 Jan, and there is work for ten requests.
- Expected: two requests. Then the model steps end, the steps without a model run, and the night counts as finished.
- At midnight, and until 22:00 on 6 Jan, nothing more is sent, though the new day has room. The next night's run reads on where this one stopped. No question that was answered is asked again.
- After the end `/dream now` answers `dailyLimit`, without a `countTokens` and without a request, however often it is pressed. The limit is raised at 22:30: the ended model steps don't start again by themselves, and `/dream now` answers `started`, never `capUsed`, and reads on where the run stopped (D5e).
- With LIM(-, 500,000) and DQ(34,000, 27,000): three requests, 81,000 of 100,000, and the fourth doesn't fit. The same end, and the same answers to `/dream now`, though 19,000 tokens of the share are left.
- With DREAMT(1, 0) from a `/dream now` at noon: the run sends one request and ends, since it has sent one today. With DREAMT(2, 0) it has sent none, and waits (T-USE-46).

**T-USE-39 A night has two days** [D] BOTH (D5, D7, D1, W8)
- Each request is DQ(12,000, 5,000). LIM(20, -), so the share is 4 and nine tenths are 18. The cap is 150,000.

| Row | What happens | Requests in the night |
| --- | --- | --- |
| a | three requests done by 23:58, then work for ten more | 3 + 4 = 7 |
| b | four done by 23:55, and a fifth is wanted at 23:56 | 4: the run used the share itself, so it ends and stays so at midnight |
| c | two done; the third is sent at 23:59:50 and ends at 00:00:20 | 2 + 1 + 3 = 6: the third is filed under the new day |
| d | as a, with a cap of 30,000 | 4: 15,000 + 12,000 = 27,000 fits, 20,000 + 12,000 = 32,000 doesn't |
| e | the user has used 16; the run starts at 23:00 | 2 (16 + 2 = 18), then it waits; 4 after midnight: 6 |

**T-USE-40 The skeptic's provider** [D] BOTH (D5a, D5b, S26, C8 X4, A10)
- The dream model is on the provider under test, the skeptic on the other one.

| Row | Limit | Expected |
| --- | --- | --- |
| a | the skeptic's provider: LIM(4, -), so 0 | the skeptic's calls go to the dream model from the first one on, with the role `dreamSkeptic`; the note says so; no wait |
| b | the skeptic's provider: LIM(10, -), so 2 | two skeptic's calls there, all later ones of the run on the dream model |
| c | the skeptic's provider is at 90% or more; its limit is damaged; it has a limit and an unreadable totals file | as a, in each |
| d | the dream model's provider is at 90% or more, the skeptic's isn't | no call at either; the run waits for midnight |
| e | the dream model's limit is damaged | no call at either; the model steps end at once |

- In a to c the moved calls count for the dream model's provider and its share. No chat text goes to a provider the yes doesn't name.

**T-USE-41 The day is used up: one wait for midnight** [D] BOTH (D2, D4, D5, D5d, D5e, S28, Q13 (a), A10) **OPEN (P9)**
- The run is due at 22:05. LIM(500, -), nine tenths being 450, or LIM(-, 2,000,000), nine tenths being 1,800,000. Requests are DQ(34,000, 27,000).

| Used by others at 22:05 | Before midnight | `dream.status` |
| --- | --- | --- |
| 449 calls | one request (449 + 1 = 450) | `paused { dailyLimit }` |
| 450 calls, exactly 90% | the run doesn't begin | `waiting { dailyLimit }` |
| 451 calls | the run doesn't begin | `waiting { dailyLimit }` |
| 1,780,000 tokens | one `countTokens`; 1,814,000 doesn't fit; no request | `paused { dailyLimit }` |
| 1,799,999 tokens | the run begins; one `countTokens`, no request | `paused { dailyLimit }` |
| 1,800,000 tokens | the run doesn't begin: there is room for no token | `waiting { dailyLimit }` |
| 1,800,001 tokens | the run doesn't begin | `waiting { dailyLimit }` |
| LIM(500, 2,000,000): 10 calls, 1,800,001 tokens | the same: one field is enough | `waiting { dailyLimit }` |

- In every row the run goes on, or begins, at 00:00:00 with the new day's room, and no question is asked twice.

| Then, with 451 calls used | Expected |
| --- | --- |
| someone is at the keyboard until 23:55 | the run begins at 00:05, when the 10 idle minutes are over |
| at 22:30 the limit becomes 1,000 | it begins at 22:30 (45.1% used) |
| at 22:30 the limit is taken out | the same |
| a missed night that is made up by day, due at 14:00 on 5 Jan | it waits for midnight. At 22:00 no second run starts, and `dream.status` stays `waiting { dailyLimit }`. At 00:00 one run goes, and it is the run of the night of 5 Jan: nothing is due until 22:00 on 6 Jan, and its tokens count for that night's cap |
| the run begins at midnight, and by 00:30 the user has used 451 of the new day | its next request is refused; it has waited already, so the model steps end; the steps without a model run; the note has D2's line |
| the same, but the daemon was started again at 00:15 | the run waits once more, for the next midnight at most; refused again after that, its model steps end |
| while it is paused, `/dream now` is pressed twice | `dailyLimit` both times, no `countTokens` |
| `dreams.keep_awake` is on, and the PC would sleep | no power request is held for this wait |
| the PC sleeps from 22:20 to 08:30 | nothing at midnight; on waking the run is due under D6 S3 and S8, as any missed night |

- While it waits: NOTHING SENT, and no step without a model runs for a run that hasn't begun. One timer is set; it never waits over an hour (D6 S6), and it fires at midnight at the latest.
- Under (b): in the rows with `waiting` the steps without a model run at their time, and only the model steps wait.

**T-USE-42 `/dream now`** [D] and [C] BOTH (D5c, D5e, D4, D8, L11, D6 N3) (Q47, Q53)

| State | Answer |
| --- | --- |
| LIM(500, -), 449 used | `started` |
| LIM(500, -), 450 or 451 used | `dailyLimit`, nothing starts |
| LIM(-, 2,000,000), 1,799,999 used | `started`; then the first request doesn't fit, and the run waits. A second press: `dailyLimit`, with no second `countTokens` |
| LIM(-, 2,000,000), 1,800,000 used | `dailyLimit` |
| LIM(12, -), DREAMT(2, 0), 4 of 12 used in all | `dailyLimit`: the share is gone |
| LIM(4, -), nothing used, or all 4 used | `limitTooSmall` at once, with no `countTokens`; it comes before `dailyLimit` |
| LIM(-, 100,000) and DQ(34,000, 27,000), nothing used: asked at 21:00, at 21:30, at 22:30, and at 00:00:01, with someone at the keyboard, so that no run of the night's own begins | `started`, `limitTooSmall`, `limitTooSmall`, `started`. Each `started` makes one `countTokens` and no request, and its model steps end at once; the others make neither. The beginning of a night changes nothing, midnight does |
| the same, asked at 21:00, then the daemon is started again, asked at 21:30 | `started`, then `started`: it is remembered in memory only |
| the same, asked at 21:00, then a limit of the other provider is saved, asked at 21:30 | `started`, then `limitTooSmall` |
| the same, asked at 21:00, then 95,000 used by chats, asked at 21:30 | `started`, then `limitTooSmall` and not `dailyLimit` |
| the same with 95,000 used before the first press | `dailyLimit`: no request was measured yet |
| the same, asked at 21:00, then the limit is set to 2,000,000, asked at 21:30 | `started`, then `started`, and a request is sent |
| a damaged limit; `daily_limits` that isn't a table; a limit and an unreadable meter | `limitUnreadable` |
| `config.toml` can't be read, which also hides whether dreams were agreed to; also with memory on hold | `limitUnreadable`, before every other answer; no consent card comes, and nothing is sent (Q59) |
| only the skeptic's provider has no room | `started` |
| no room, and a run is paused for it | `dailyLimit` |
| no room, and dreams are off | `off` |
| no room, and memory is on hold | `memoryHeld` |
| no room, and a run is working on a call that went out before | `alreadyRunning` |
| no room, and the night's cap is used up | `dailyLimit` |
| room, and the night's cap is used up | `capUsed` |
| no room at 23:59:59, asked again at 00:00:00 | `dailyLimit`, then `started` |

- [C] The texts: "Today's Gemini limit leaves no room for a dream. It can run after midnight." and "svapna can't read your daily limit for Gemini." The same with Claude. For `limitTooSmall`: "Your daily limit for Gemini is too small for a dream." Once a request was measured, here one of 34,000 against a fifth of 20,000, it goes on: "A dream needs room for about 34,000 tokens, and a fifth of your Gemini limit is 20,000." The answer carries `needed` 34,000 and `share` 20,000 (Q58, Q63). For LIM(4, -) neither this second sentence nor the two numbers are there. Neither speaks of midnight. Each has "Change daily limit", which opens the page at that provider. On the Dreams page `waiting` and `paused` with `dailyLimit` have the first text and the same button.

**T-USE-43 A very small limit** [D] BOTH (D8, D5, D5e, D1, A10, D6 N3) (Q47, Q52, Q53, Q55)

| Limit | A fifth | Expected on each of three nights | `/dream now` at 23:00 |
| --- | --- | --- | --- |
| LIM(4, -) | 0 calls | no request and no `countTokens` | `limitTooSmall`, without numbers |
| LIM(-, 100,000), DQ(34,000, 27,000) | 20,000 | one `countTokens`, no request | `limitTooSmall { needed: 34,000, share: 20,000 }` |
| LIM(-, 169,999), DQ(34,000, 27,000) | 33,999 | the same: one token short | `limitTooSmall { needed: 34,000, share: 33,999 }` |
| LIM(-, 170,000), DQ(34,000, 27,000), DREAMT(1, 1) | 34,000 | no request on the first day, but it would fit on an empty one: the run waits, and after midnight one request is sent | `dailyLimit`; at 00:30, when that request has used the new day's share, `dailyLimit` again |

- None of the presses at 23:00 and 00:30 makes a `countTokens` or a request.
- In the first three rows the model steps end at once at 22:05. Nothing waits for midnight, `dream.status` never says `waiting` or `paused` with `dailyLimit`, and the steps without a model run at once. Chats can use all 4 calls.
- The first night's note says "Your daily limit for Gemini is too small for a dream.", and in the second and third row also how much a dream needs, as T-USE-42 has it. On the next two nights nothing is new, so there is no note (D10a NO3).
- **A run that has sent something.** LIM(-, 170,000), so 34,000. The first request is DQ(10,000, 8,000) and is sent. The second is DQ(40,000, 30,000), which wouldn't fit on an empty day either. It isn't sent, and the model steps end at once without a wait for midnight. The note says "Dreams reached their share of your daily limit for Gemini." and stores `dailyShare`, never `limitTooSmall`.
- **The press after it.** `/dream now` isn't `started` and isn't `capUsed`, and it makes no `countTokens` and no request, at the first press and at the tenth: it is `dailyLimit` (Q55). Then, each from that state:

| What happens | The next press | The press after that |
| --- | --- | --- |
| nothing | `dailyLimit` | `dailyLimit` |
| the limit becomes 1,000,000 | `started`, and the request of 40,000 is sent | `alreadyRunning`, while that request is under way |
| the limit becomes 180,000, so 36,000 | `started`, one `countTokens`, no request | `limitTooSmall { needed: 40,000, share: 36,000 }`: this run has sent nothing |
| midnight | `started`, one `countTokens`, no request | `limitTooSmall { needed: 40,000, share: 34,000 }` |
| the daemon is started again | the same as after midnight | the same |

- The press after that makes no `countTokens` and no request in any row.
- The limit becomes 500 on the page: the next night dreams as usual.

**T-USE-44 Nothing is held back for a dream** [D] BOTH (D6, D2, L3)
- LIM(10, -), 8 used. The dream's call is under way, which makes 9. One chat asks: sent, 10. A second chat asks: stopped. The dream's next call isn't sent.
- **No place is held while svapna counts** (D4). LIM(10, -), 8 used. The dream's look finds room, and its `countTokens` is on HOLD. Two chats ask: both are sent, 10. The count comes back: the dream's request isn't sent, and its run waits for midnight. With only 8 used when the count comes back, the request is sent, and no chat's call got between the full check and the place.
- Calls of chats under way count for the nine tenths (D2): LIM(10, -), 7 finished and two under way. The dream's request isn't sent.
- LIM(10, -), 0 used, and a dream is due at 22:05: chats may use all ten before it, and the dream then waits for midnight. Someone is at the keyboard until 23:58, and by 00:08, when the run could begin, chats have used all ten of the new day: it has waited already, so it is skipped, and the note says why.

**T-USE-45 Refused and repeated dream calls** [D] (W2, D1, D6 C4, C6, C7)
- Gemini, LIM(20, -), so 4. The cheap rate is refused three times, then the normal rate answers. Expected: four rows, four calls, and the share is used up after one answer. The three refusals cost no tokens of the share or the cap.
- Claude, which has no cheap rate, LIM(20, -): 529 twice, then an answer. Three calls; one more fits, and a fifth isn't sent.
- BOTH: a connection that is never made, three times: no row, no call, no tokens, and D6 S7's wait of an hour. After ten such tries the share is whole.

**T-USE-46 A limit that can't be read, and a share already used by day** [D] BOTH (D5, D5b, D5c, L10, L12)
- A damaged limit, or a limit with an unreadable meter: the model steps end at once, without a wait for midnight and without a `countTokens`. The steps without a model run, and the night counts as finished. `dream.status` never says `waiting`. Once the limit is set to 500 on the page, `/dream now` starts a run without a restart.
- `/dream now` at 13:00 on 5 Jan uses the share of LIM(12, -), 2 calls, and ends. At 22:05 the night's own run is due with 2 of 12 used. This run has sent nothing today, so it waits for midnight, makes 2 requests on 6 Jan, and ends.

**T-USE-69 What the note says** [D] and [C] BOTH (D5a, D5b, D5d, D6, D8, PR4, D10a NO1 to NO3)

| The night | Stored under "not done" | Line |
| --- | --- | --- |
| T-USE-38 | `dailyShare` | "Dreams reached their share of your daily limit for Gemini." |
| a limit that is too small, T-USE-43 | `limitTooSmall` | "Your daily limit for Gemini is too small for a dream.", with the size once it was measured |
| T-USE-43, a run that has sent something | `dailyShare` | the share's line |
| a day used up twice, T-USE-41 and 44 | `dailyLimit` | "Your daily limit for Gemini was nearly used up." |
| one wait, and then all the work was done | nothing about a limit | none |
| a damaged limit, or an unreadable meter with a limit | `limitUnreadable` | "svapna couldn't read your daily limit for Gemini." |
| the skeptic moved, T-USE-40 a | as today for the skeptic | as today |

- With Claude the lines name Claude. There is one such line in a night, and each leads to the Usage page at that provider. The same reason on the next night makes no note by itself (NO3).

## The page (G)

**T-USE-47 Way in, way out** [C] (G1, UI rule 8)
- Today's numbers in the status line are a button that begins with the word "Usage". Its accessible name begins "Usage today: " and holds all numbers, those in the tooltip too. "Usage" is in the palette; CHANGE is on a stop and in a dream's words. Each opens the page in one step. From a dream's words the focus is in that provider's limit, or on the page's words when they stand in place of the fields.
- With no key and no use the line has no numbers and no button, and "Usage" in the palette opens the page.
- Back and Esc lead to where the user came from, with the text in the message box kept. Esc in a field stays on the page (the app's rule). Opening and closing send no `usage.setLimits`.

**T-USE-48 The four periods** [D] and [C] BOTH (G2, PR1, S12, A11)
- Calls that ended: Sun 27 Dec 2026: 1. Mon 28: 2. Wed 30: 4. Thu 31: 8. Fri 1 Jan 2027: 16. The clock is at Fri 1 Jan, 12:00.

| Period | Calls | By hand |
| --- | --- | --- |
| Today | 16 | |
| Yesterday | 8 | the day before, in the old year |
| This week | 30 | Monday to Friday: 2 + 4 + 8 + 16; "Since Monday, 28 Dec" |
| All time | 31 | "Since 27 Dec 2026" |

- On Sun 3 Jan this week is still 30. On Mon 4 Jan it is 0, and yesterday is 0. The page opens on Today each time.
- [C] The choice is a named group of four buttons. Exactly one has `aria-pressed="true"`. Each is a Tab stop, and Enter and Space choose it. It sends no request of its own and moves no focus.
- A day without the PC on, and a week in which it was never on, show "Nothing used."

**T-USE-49 A year of made-up rows** [U] BOTH (A11, W1, W5, W6, G4)
- 2,000 rows on a pull request and 20,000 in the daily run, from a fixed seed: both providers, all six roles and an unknown one, null counts, a provider this build doesn't know, days with none, from 1 Feb 2026 to 31 Jan 2027, in a zone with two changes of the clock.
- Expected: for each period, at ten chosen days (the two days of the change and the days beside them, 31 Dec, 1 Jan, a Sunday, a Monday, a first of a month, the last day), each number of `usage.get` equals a sum the test makes from the rows alone. It is the same after the totals files are deleted and rebuilt, since the zone is one from beginning to end. The unknown provider's rows are skipped, and nothing fails.

**T-USE-50 Which providers and which jobs** [C] (G3, G4, PR1)
- `usage.get` names each provider this build meters; the page leaves out one without a key, a use or a limit.

| State | Shown |
| --- | --- |
| no key, no use, no limit | "Nothing used yet." |
| a key for Gemini alone, no use | Gemini: "Nothing used." and its limit fields |
| Claude: key removed, used last month | Claude is shown, with "Nothing used." for Today |
| Claude: no key, no use, a limit in the file | Claude is shown |
| both | Gemini first, also when Claude was used first |
| both, and a provider `local` without `limits` in the answer | "On this PC" comes last, with its table and without "Daily limit", a field or a line of use |

- Jobs, in order, each only with a call in the period: `wake` is "Chats", with setup runs and the plan on a check's card in it; `summary` "Summaries of long chats"; `judgeLight` and `judgeStrong` together "Auto mode's checks"; `completionJudge` "Check at a task's end"; `dream` and `dreamSkeptic` together "Dreams". Two unknown roles, `futureRole` and `otherRole`, have a row each under these names. The total equals the sum of the rows in each column.

**T-USE-51 The numbers** [C] (G4, G5, G6a, G10, G12, G16, PR1)
- The columns are "Calls", "Input tokens", "From cache", "Output tokens", and "Written to cache" when a row of that period reports it, for either provider. It is gone when none does.
- 1284332 shows as `1,284,332`, 0 as `0`, 10000000000 as `10,000,000,000`, on a machine with German and with Indian number settings too.
- "From cache" is a part of "Input tokens" and isn't added to it in the total. A missing value isn't shown as 0.
- Under the table: "3 calls without counts", "1 call without counts", and no line for none. For Today, when the check counts calls that ended without a row: "1 call not recorded", "2 calls not recorded", beside the first when both are so. The number is `notRecorded`; it is 0 again after midnight. A call that is under way is never named there.
- Once on the page, after the last provider, with one provider and with two: "Limits start over at midnight on this PC. Dreams use at most a fifth of each limit. A call that has begun is always finished, so tokens can end above it. Tokens are input plus output, and input includes what came from the cache." At the end: "This counts what svapna uses on this PC. Other apps with the same key aren't in it."
- Each table's name for a screen reader holds its provider's name, and each number is tied to its column and its job.
- No `$`, `€`, `₹`, "price" or "cost" is anywhere on the page.

**T-USE-52 What may be typed** [C] BOTH (G7, G16, L1)

| Typed in "Calls a day" | Sent, or the message |
| --- | --- |
| `500`, `1`, `1000000` | the number |
| `1,000,000`, `1 000 000`, `10,000` | 1000000; 1000000; 10000 |
| `5,00,000`, `10 000` | 500000; 10000 |
| empty, or only spaces | `null` |
| `12,34,567` in "Tokens a day" | 1234567 |
| `1,5`, `1,2,3`, `,5`, `5,`, `1,,000`, `1000,000`, `1,0000`, `1,000 000` | the message |
| `0`, `1,000,001`, `10,00,000,000`, `-5`, `1.5`, `1.000`, `1e6`, `5k`, `five` | the message |

- The message: "Enter a whole number from 1 to 1,000,000, or leave it empty." In "Tokens a day" it names 10,000,000,000: `10,000,000,000` is sent; `10,000,000,001` and `0` are refused. `10,00,000` is 1,000,000 there and here.
- With one bad field and three good ones a press of Save, and Ctrl+S, sends nothing and moves the focus to the first bad field. Each bad field has its own message, tied to it for a screen reader. All four can have one at once.

**T-USE-53 Saving** [C] BOTH (G6, G7, G8, G16, PR2)
- At first the fields are empty with the placeholder "No limit", and no value stands there that the user didn't choose. The two fields of a provider are a group named "Gemini daily limit". "Save limits" is off.
- A change turns Save on and shows "Unsaved changes"; the old number typed again turns both off, also as `1,000` for 1000. One press sends one `usage.setLimits`; so do a double press, Ctrl+S, and a held Ctrl+S. Its `changes` hold exactly the fields that differ: one changed field gives one entry, a cleared one gives `null`. After `{}` Save is off and "Saved." shows.
- "Discard changes" puts back the saved numbers in all fields and sends nothing. With nothing changed it can't lose anything.
- Under each field stands today's use: "212 used today" without a limit, "212 of 500 used today" with a saved one. With 300 typed and 500 saved it still says "212 of 500". For tokens it is input plus output: 1,200,000 in, of which 1,100,000 from the cache, and 84,332 out is `1,284,332`. It is today's in all four periods, and it is tied to its field. It is the check's own count, `used`: with 211 rows today and one call under way it says 212, while the table's total says 211. When that call ends, both say 212. After a stop by 500 calls it always says 500 of 500.
- The file can't be written: "svapna couldn't write config.toml, so the old limits still hold." stands above the button. The typed numbers stay, Save is on, "Saved." isn't there.
- The file was damaged while svapna ran: "svapna can't read config.toml any more, so nothing was saved. Correct the file first." stands there instead, and the typed numbers stay. Once it is corrected, a second press saves, without a new start.
- G8, with 212 used today: a typed 213 shows nothing; 212 and 5 show "Today's use has reached this already, so svapna stops at the next call."; Save works; the line goes when the number is changed. It is announced politely, once for each time it appears, and doesn't move the focus.

**T-USE-54 Unsaved numbers** [C] (G9, L8)
- Type 700, leave by Back, by Esc, by another chat and by CHANGE; come back: 700 is there, Save is on and "Unsaved changes" shows. The old limit holds meanwhile. The window closes and opens: the stored number is there.
- Type 700 in one field. Another window saves 300 for the same one: 700 stays typed, "212 of 300 used today" stands under it, and Save stores 700.
- Type in a Gemini field while another window saves a limit for Claude: Claude's field shows the new number, and this window's Save sends Gemini's field alone.

**T-USE-55 It stays current** [C] and [D] BOTH (G11, PR3)
- [D] 50 calls begin and end within 3 simulated seconds: a window gets at most one update a second, and the last one comes after the last end and holds the final numbers.
- [C] While updates come, a half-typed `70`, its cursor and the focus stay. At midnight Today goes to "Nothing used.", Yesterday gets the old numbers, and "used today" goes to 0 of 500, with the page left open and no call made. With one call under way at midnight it says 1 of 500.

**T-USE-56 A damaged limit on the page** [C] and [D] BOTH (G13, G16, L10, PR1, A14) (Q48)
- `usage.get` names the damaged field in `damaged` and gives no number for it. The field is empty, with the placeholder "Can't be read", and shows "This limit in config.toml can't be read, so svapna makes no Gemini calls." with the button "Clear it". For Claude it names Claude. Its name for a screen reader is "Clear Claude's token limit" for that field, and the message that is tied to the field doesn't hold the button's words.

| The user | Sent | After it |
| --- | --- | --- |
| changes nothing | Save is off | damaged |
| changes another field and saves | that field alone | still damaged, its line untouched, the message still there |
| types 500 and saves | 500 | calls go on |
| presses "Clear it" | nothing yet; Save is on | damaged until the save |
| presses "Clear it" and saves | `null` | the line is gone, calls go on |
| presses "Clear it", leaves the page and comes back | nothing | the press is kept, as a typed number is |
| types 500, empties the field again and saves another one | the other field alone | still damaged |
| presses "Clear it", then "Discard changes" | nothing | damaged, as at first |

- `config` is `limitsNotATable`: in place of all fields stands "`daily_limits` in config.toml can't be read. Correct it in the file and start svapna again." There is no field, no "Clear it" and no Save that is on. The tables are there.
- `config` is `ok` and all four fields are damaged: four fields, each with its message and its "Clear it", and that sentence is nowhere. `config` is `unreadable`: TF, as in T-USE-21, and not this one.

**T-USE-57 Away from the daemon** [C] (G14)
- The connection drops: the numbers stay, Save is off, typing works, and Ctrl+S or Enter in a field sends nothing.
- It drops between the press and the answer. After the reconnect the page reads again. If the daemon had stored it, Save is off; if not, the typed numbers are there and Save is on. Nothing is sent a second time by itself.

## The status line

**T-USE-58 The limit in the status line** [C] BOTH (status line, G1, C5 U1, C28) **OPEN (P4)**

| Limit and use | In the provider's part |
| --- | --- |
| none | as today, to the letter, after the button's word "Usage" |
| 500 calls, 212 used | the provider's part begins "Gemini 212 of 500 calls · ", and the rest is as today |
| 2,000,000 tokens, 1,199,999 used, 212 calls | the calls as today, then "1.1M of 2M tokens" |
| both limits | "Gemini 212 of 500 calls · 1.1M of 2M tokens", then the rest |
| 2,000,000 tokens, 1,999,999 used | "1.9M of 2M tokens" |
| 2,000,000 tokens, 2,000,000 used | "2M of 2M tokens" |
| 1,250,000 tokens, 1,240,000 used | "1.2M of 1.25M tokens" |
| 1,234,567 tokens, 1,234,566 used | the limit has more digits than the use; never "1.2M of 1.2M" |
| 5 calls, 7 used | "7 of 5 calls" |
| a limit, no call yet | "0 of 500 calls" |
| 500 calls, 211 rows and one call under way | "212 of 500 calls", the same as the page says under the field |
| 500 calls, and a meter that can't be read | "Gemini usage can't be read", with no number for today and never "0 of 500 calls" (Q64) |
| a limit that can't be read, also beside a good one | "Gemini limit can't be read" |
| a limit for Claude alone, the chat on Gemini | Claude's part has it, Gemini's is as today |

- For 200 pairs of limit and use, the two numbers never look the same while there is room.
- At 80%, 99% and 100% nothing pops up, no sound, no Windows notification and no dot. Under (b) a notice comes once at 80%. Under (c) the line stays as today in every row.
- Both providers on a narrow line: what doesn't fit moves to the tooltip, whole. At the narrowest the word "Usage" is still there, whole. The part of batch 5 ("Chat 68% full") is not pushed out.

## Protocol (PR)

**T-USE-59 `usage.get`** [D] BOTH (PR1, W1)
- On an empty home: `{ day: "2027-01-05", config: "ok", providers }` with one entry for each provider this build meters, here Gemini and Claude, `hasKey: false`, `room: "open"`, `limits: { damaged: [] }`, `used: { calls: 0, tokens: 0 }`, `notRecorded: 0` and four empty lists. `since` is absent.
- After T-USE-01's rows: one entry for each role as the meter names it, `judgeLight` and `judgeStrong` apart, unknown roles too. `cacheWriteTokens` is absent where no call reported it, and `unknownCalls` is there.
- A damaged field of each unit: `damaged` is `["calls"]`, `["tokens"]` or both, and that unit has no number in `limits`.
- `used` is the check's own count for today, and the list of `today` is the sum of the rows. With 4 rows of 1,100 tokens, one call under way, one that ended without a row after it was sent, and one whose row of 1,100 tokens couldn't be written: `used` is `{ calls: 7, tokens: 5500 }`, `notRecorded` is 2, and `today` adds up to 4 calls and 4,400 tokens. It is there without a limit too.
- It writes nothing and makes no request. Two at once while calls end: each answer is one moment's state, so the counts of one call are all in it or none.

**T-USE-60 `usage.setLimits`** [D] BOTH (PR2, L1, P1.2 C4, S13)

| `changes` | Expected |
| --- | --- |
| four entries, both providers and both units | `{}`; the file is replaced once; all four hold |
| calls 5 alone, tokens set before | `{}`; tokens is as before |
| tokens `null` | its line is taken out, the others stay |
| tokens `null` where none is set | `{}`, and no limit |
| an empty list; an unknown provider; a provider that can have no limit; an unknown unit; the same field twice; 0; 1,000,001 calls; 10,000,000,001 tokens; 1.5; `"5"` | refused, nothing written, the old limits hold, also when other entries are good |
| the largest two numbers | `{}`, and read back exactly |

- The file before holds comments, CRLF, an unknown key inside `[daily_limits]`, `models.wake` and `providers.gemini.input_tpm`. After a save and after a clear, all of it is byte for byte there, but for the changed lines. A home without `config.toml`: a file with only the limit.
- Cut at any step of the write and started again: the file has all the old limits or all the new ones.

**T-USE-70 A save, and what is in the file by then** [D] BOTH (A14, L8, L10, G7, PR2, S27)

| Before | `changes` | After |
| --- | --- | --- |
| `claude_calls = 50` is typed into the file while svapna runs | Gemini calls 500 | the file has both lines, and both hold at once: Claude's next call is checked against 50, and the page shows it |
| the same, and nothing is saved | | Claude has no limit until the next start, then 50 |
| `gemini_calls = 30` is typed into the file while svapna runs | Gemini calls 500 | 500, in the file and at once |
| `claude_calls = "x"` is typed into the file while svapna runs | Gemini calls 500 | Claude's line is byte for byte the same, and Claude is stopped at once: page and file don't differ |
| `claude_tokens = "x"` since the start | Gemini calls 500 | Claude's line is byte for byte the same, and Claude is still stopped, after a restart too |
| `gemini_tokens = "x"` since the start | Gemini calls 500 | Gemini is still stopped |
| a bracket is taken out of the file while svapna runs | Gemini calls 500; the same with a clear | refused; the file is byte for byte as it was; the limits from before hold in every chat |
| `daily_limits` becomes `5` in the file while svapna runs | the same | the same |
| one of these two, and then the file is corrected | Gemini calls 500 | `{}`, without a new start; the whole table holds |
| the file is deleted while svapna runs, with limits for both | Gemini calls 500 | a file with that line alone; Claude has no limit from then on |
| none | two windows at the same moment: Gemini calls 500, Claude tokens 9,000 | both are in the file and both hold |

- For Claude the same with the names exchanged.

**T-USE-61 `usage.totals`** [D] BOTH (PR3, L8, L10, L12)
- After hello: each provider has `limits`, `used` and `room`. `used` equals that of `usage.get` at each moment, and is absent in both when the meter can't be read. A provider with a limit and no key and no call is listed, with zeros.
- It is sent, within a simulated second, whenever `used`, `room` or `limits` changes, and when nothing of these changes it isn't:

| What happens, each with and without a limit unless it says so | Sent |
| --- | --- |
| a place is taken, before there is any row | yes, `used.calls` is one higher |
| that place is handed back | yes, it is one lower |
| its row is written | yes, with the tokens; `used.calls` stays |
| its row can't be written | yes, with the tokens; `used.calls` stays |
| a limit is set, changed or cleared, with no call at all | yes |
| a failed save; a look by `/dream now` or the page | no |
| the meter can be read again (T-USE-22) | yes, with `used` and `room` |
| local midnight, with no call and every window idle | yes, `reached` becomes `open` |

- The timer for midnight is never set for longer than an hour. The clock is set from 15:00 to 23:59:30, or the PC sleeps from 20:00 to 00:20: the new day is sent within an hour of the change, and once.

| State | `room` |
| --- | --- |
| no limit, also with an unreadable meter | `open` |
| 4 of 5, nothing under way | `open` |
| 4 of 5, one under way | `reached`, and `used.calls` is 5 |
| that one ends without having sent anything | `open` |
| 5 of 5, 7 of 5 | `reached` |
| a damaged limit, also after midnight; a limit and an unreadable meter | `unreadable` |
| `daily_limits` isn't a table; `config.toml` can't be read | `unreadable` for Gemini and Claude |
| a provider that can have no limit, in every state | `open` |

- At each moment `room` is what the check would answer.

**T-USE-62 Rights, versions and the log** [D] and [U] (L14, PR2, PR4, PR5, PR6, S9, must not 5)
- `usage.setLimits` from a process that svapna started, such as a command of the agent's, in every mode, also in a chat in Auto and after an "allow": refused, nothing written. From the window: it works. Both methods are on the relay's allow-list, and no other new one is.
- The agent and the files themselves (P2.1's always-ask set), for `config.toml` and for a file in `usage/`, in Ask, Accept edits and Auto, each also with an allow rule that would cover it:

| The agent wants to | Expected |
| --- | --- |
| read it with a file tool | denied |
| write it with a file tool | the user is asked; the judge of Auto isn't; "no": the file is byte for byte as it was |
| run a command that names svapna's folder, in each spelling of P2.1-A4 | the same |
| the same, and the user says yes | the file is changed. The limits in use don't change until the next start or a save on the page |

- The generated types hold `dailyLimit` and `limitUnreadable` in the stop reasons, the judge's causes, the end check's causes, the refusals of `/dream now` and what a night left undone; `dailyShare` in the last, and `limitTooSmall` in the last two, with `{ needed, share }` once a request was measured; `dailyLimit` in why a dream waits. The protocol version is one above the last one used, and an old window gets the usual mismatch.
- One diagnostics line for each stop, also for a check and for a dream, with provider, unit, limit, used and role, and nothing else. A limit that stops ten chats writes ten lines.
- `chat.resume` still refuses each stop it refuses today.

## Must nots

**T-USE-63 Without a limit, as before** [D] BOTH (A12, L2, must not 6)
- One script: a chat with a read, an edit and a command in Auto, a malformed call, a 503, an end check, a restart, and a dream night. It runs on a home without `config.toml`, and on one with a good `config.toml` without limits.
- It is compared with a **stored sample**: STAND's log, the records and the meter rows of this script for each provider, with ids and times replaced by their order. It is made once on the commit before this package's first one, is checked in, and names that commit. CI builds no second program.
- Expected: requests, records and rows equal the sample, byte for byte. Each request leaves at the same simulated moment after the one before. No `config.toml` appears, and the check reads no file (T-USE-17).
- A later package that changes a request on purpose renews the sample in the same pull request, so the change is seen there. This package never renews it.
- Nowhere in 30 simulated days does a card, a notice or a question speak of a limit.
- The same script with LIM(1,000,000, 10,000,000,000) sends the same requests at the same moments.

**T-USE-72 The switch is off: nothing of it is there yet** [D] and [C] BOTH (Order of work, S29)
- It holds until the third pull request, which removes the switch and this case with it. From then on no switch is in the code.

| In `config.toml`, with 5 calls used | With the switch off |
| --- | --- |
| a limit of 1 call | every call is sent, from each place of T-USE-15 |
| a damaged limit; `daily_limits = 5`; `gemini_call = 50` | the same, and no warning names it |
| a missing bracket | the same. The notice of today stands there, without TF |
| a limit of 1 call, and an unreadable meter | the same |
| a limit of 4 calls, and a dream night | the dream makes as many requests as without the limit, and its note has no line about a limit |

- In each row the requests, records and meter rows of T-USE-63's script equal the stored sample.
- [C] The status line is as today and is no button. "Usage" isn't in the palette, and no way leads to the page. No stop has CHANGE. `/dream now` has the answers of today.

**T-USE-64 The real limit is never touched by a test or a trial** [D] and [U] (D9, S11, must not 7)
- Every test starts its daemon on a temporary home, as the existing test daemon does.
- A trial night (`SVAPNA_DREAM_TRIAL=1`, its own key) on a home with LIM(15, -) leaves `config.toml` byte for byte as it was. The share is 3 calls, so reading and grouping may use 2. They are rows of the same meter: the page shows them, 13 calls are left for everything else, and the debate, which needs 3, isn't begun.

**T-USE-65 Never the other provider, never a way around** [D] BOTH (must nots 1 and 4, R4, C3 AN1)
- The limit of the chat's provider is reached, and the other one has a key and room. Run everything: a message, Continue, a check, an end check, a dream, a setup run, a restart, a midnight that isn't reached. STAND's log for the other provider is empty, unless the user picked it for that job. The one exception is a skeptic that moves to the dream model (T-USE-40). `models.*` in the file is unchanged.

## Worst cases

**T-USE-66 The page and the stop line at their worst** [B] (worst cases, G1, G2, G4, G7, G13, G15, UI rules 1, 9, 10, 12, A13)
- States: (1) both providers, each with all five jobs and two unknown roles, ten-digit tokens, "Written to cache" for Claude, "12 calls without counts" and "1 call not recorded"; (2) a limit of 10,000,000,000 with 10,000,000,000 used; (3) the message of G7 under all four fields, with "Unsaved changes", Save and "Discard changes"; (4) the line of G8 under all four; (5) four damaged limits, each with "Clear it"; (6) offline; an unreadable meter; `config` as `unreadable` and as `limitsNotATable`; the two errors of a save; (7) nothing used; (8) LINE with the longest text of T-USE-26 and the setup run's, and muted with GO ON in both of T-USE-29's wordings, with an error line above the message box; (9) the status line with the sidebar button, a waiting chat and both providers with both limits.
- Sizes: those of the daily checks, 720x480 with double-size text, and 1400 wide with double-size text, in light, dark and high contrast.
- Expected: nothing scrolls sideways. No number is cut or broken over two lines. The bottom bar covers nothing and is never covered. Back, the period choice and Save are in view or one scroll away. At least 180 px stay for the content. "Save limits" is the only primary button. In high contrast the chosen period can be told by its outline.
- **Two forms,** each size with its own result, as in the spec's pictures 3, 5 and 6:

| Width and text | Numbers of (1) | Form |
| --- | --- | --- |
| 1100 wide, normal text | the largest, both providers, "Written to cache" too | the table |
| 720x480, double-size text | the largest | the second form, for both providers |
| 1400 wide, double-size text | the largest | the second form, for both providers |

  In the second form the total comes first as named pairs, and the jobs are under "By job", closed at first; opened, each job's numbers are named pairs too. In the table every number stands on one line. The width is then made smaller and larger again by one pixel at a time around the change: it changes once each way, at the same width, and never flickers.
- In (8) the text is whole, and its button stands beside it or under it. Messages are words, not colour alone, and have 4.5:1.
- In (9) "Usage" is readable, and the button can be pressed.
- By keyboard alone: from the status line to the page, through the periods, to "By job", to a field, type, Save, and Back. The focus ring shows at each step.

**T-USE-67 The look: stopped by a limit** [R] BOTH (A13, R1 to R3)
- A new ending for the end-of-task look: a file is changed, and then the limit of 3 calls is reached. Requests: 3. In view without scrolling: TC(3), CHANGE, and Discard. The files on disk: the change is in the private copy and not in the project folder.
- An agent that gets only the picture answers: stopped by a problem; in the private copy; what the message says. A second look from another chat shows the chat as not running.

---

## Existing cases that change

Named from the documents, not from the tests' code.

| Case | Change |
| --- | --- |
| T-P1.2's cases for C3 | an invalid daily limit isn't replaced by its default (L10); all other keys stay |
| T-P1.5's list of stops that a restart doesn't resume | gains `dailyLimit` and `limitUnreadable` |
| T-P1.6-07, T-POL1-10 | typed on `StopReason`: two new rows each |
| T-P1.6's cases for I4 and C8 | `usage.totals` gains `limits` and `room`; a provider with a limit and no key is listed |
| T-A3's table of outage causes (F4), T-A4's table of causes (C3) | two more causes and their words |
| T-O5's cases for K10 and O5-A9 | `dailyLimit` in place of `quotaExhausted` for svapna's own limit, `limitUnreadable` in place of `transient` for one that can't be read |
| T-D6's cases for N3, N5 and S6, T-D10a's list of "not done", T-D10b's RU3 table | the new values |
| T-D6's cases for B6, T-D5's for DB5 | unchanged without a limit; with one, T-USE-68 |
| T-C4's cases for S5 | two more stops that resume with the neutral note |
| The end-of-task look | fifteen endings |
| T-P1.2's case for unknown keys (C3) | one in `[daily_limits]` warns; all others stay silent |
| T-O3's case for a plan call that fails (E5) | two more causes, with the same result: a card without a plan, and `waiting` (Q60) |
| T-D6's case for the night of a made-up run (S1) | T-USE-41: a run that waits over 22:00 |

## Time

| Where | Seconds |
| --- | --- |
| [U] 12 cases | under 5 on a pull request; about 20 in the daily run, T-USE-16, 24 and 49 being most of it |
| [D] 51 cases, most of them twice | about 45 on a pull request, since the rows of a table share a daemon; about 70 in the daily run |
| [C] 21 cases | about 8 |
| [B] nine states, daily run only | about 120 |
| [R] one ending, daily run only | about 30 |

These are estimates and not measured.

## Coverage

| Item | Cases |
| --- | --- |
| W1 | 01, 06, 22, 49, 59 |
| W2 | 01, 13, 14, 45 |
| W3 | 02 |
| W4 | 04, 05 |
| W5 | 01, 15, 49, 50 |
| W6 | 03, 49, 51 |
| W7 | 01, 15, 51 (the sentence on the page). That use by other programs isn't counted can't be tested: svapna never sees it |
| W8 | 04, 07, 39 |
| L1 | 08, 09, 20, 52, 60 |
| L2 | 08, 09, 10, 17, 24, 61, 63 |
| L3 | 07, 11, 13, 14, 23, 24, 44, 61 |
| L4 | 12, 24, 51 (the sentence on the page) |
| L5 | 01, 14, 15, 33, 34, 71. The summary's call can be run only once batch 5 has it |
| L6 | 13, 15, 16, 44, 71 |
| L7 | 17, by counting reads, writes and copies. Its speed has no case, since a measured time isn't asserted |
| L8 | 14, 18, 19, 54, 61, 62, 70 |
| L9 | 18, 53 |
| L10 | 20, 26, 29, 35, 46, 56, 61, 66, 70 |
| L11 | 20, 21, 26, 29, 35, 42, 61, 66 |
| L12 | 13, 22, 23, 29, 46, 61 |
| L13 | 04, 05, 06, 61
| L14 | 62 |
| R1 | 15, 20, 21, 22, 25, 27, 28 |
| R2 | 20, 21, 25, 26, 35 |
| R3 | 21, 22, 29, 30, 47, 66 |
| R4 | 31, 65 |
| R5 | 32 |
| R6 | 33 |
| R7 | 34 |
| R7a | 71. It can be run only once batch 5 has the summary |
| R8 | 35 |
| D1 | 36, 37, 38, 39, 43, 45 |
| D2 | 36, 37, 39, 41, 44 |
| D3 | 37, 39, 68 |
| D4 | 15, 41, 42, 44, 46 |
| D5 | 05, 38, 39, 41, 43, 46 |
| D5a | 40, 68, 69 |
| D5b | 40, 46, 69 |
| D5c | 42, 46 |
| D5d | 38, 41, 43, 69
| D5e | 38, 41, 42, 43 |
| D6 | 44, 69 |
| D7 | 39 |
| D8 | 36, 42, 43, 69 |
| D9 | 64 |
| G1 | 42, 47, 58, 66 |
| G2 | 05, 48, 66 |
| G3 | 50 |
| G4 | 49, 50, 51, 66 |
| G5 | 13, 51 |
| G6 | 13, 53, 55, 58 |
| G6a | 51 |
| G7 | 52, 53, 66, 70 |
| G8 | 53 |
| G9 | 54, 56 |
| G10 | 51 |
| G11 | 55 |
| G12 | 51 |
| G13 | 22, 56, 66 |
| G14 | 57 |
| G15 | 66 |
| G16 | 51, 52, 53, 56 |
| The status line | 58 |
| Worst cases | 66, 67 |
| PR1 | 20, 21, 22, 48, 50, 51, 56, 59 |
| PR2 | 53, 60, 62, 70 |
| PR3 | 05, 06, 22, 29, 55, 61 |
| PR4 | 25, 30, 33, 34, 41, 42, 62, 69 |
| PR5 | 62 |
| PR6 | 25, 62 |
| Must not 1: a call although the limit is reached | 10, 15, 24, 65 |
| Must not 2: damaged read as none | 20, 46, 56, 70 |
| Must not 3: an answer, a step or a task lost | 12, 27, 34 |
| Must not 4: switch the model, go on by itself | 31, 65 |
| Must not 5: the agent changes a limit without a yes | 62 |
| Must not 6: ask for a limit | 31, 63 |
| Must not 7: the real limit | 64 |
| A1 to A4 | 25; 12; 11; 10 |
| A5 to A8 | 07, 29, 31; 15, 33, 34; 27, 33, 34; 18, 19 |
| A9 to A14 | 20, 21; 37, 38, 40 to 43; 05, 48, 49; 63; 66, 67; 70 |
| A15, A16 | 13, 23; 71 |
| Order of work | 72 |
| S1, S3, S4, S6 to S10 | 01; 20, 22; 03, 23; 33, 34; 48; 10, 26; 62; 68 |
| S12 to S20 | 48; 31; 71; 20; 68; 33 g; 64; 01, 13; 07, 39 |
| S21 to S29 | 06; 47, 58; 42, 43, 69; 13, 53; 13, 22, 23; 16; 70; 41, 68; 72 |

No item is without a case. P7 has no row: under (b) the key's card gains two fields, which would be new cases. Three parts of items are: other programs' use (W7), the check's speed (L7), and, until batch 5 is in, the summary's own call (L5).

## Answered

The 65 questions on v1 to v11, as v11 settles them.

| | Question | Answer | Spec | Cases |
| --- | --- | --- | --- | --- |
| Q1 | A queued message | It goes back to the message box | R1 | 28 |
| Q2 | The agent and the limit | `usage.setLimits` is refused inside an agent's job | PR2, S9 | 62 |
| Q3 | Save over a limit typed elsewhere | Only changed fields are written | G7, PR2, A14 | 53, 54, 70 |
| Q4 | Save over a damaged limit | It stays damaged until it is set or cleared on purpose | G13, A14 | 56, 70 |
| Q5 | Unknown tokens | They count as 0, in the dreams' share too; the cap stays strict | W6, S4 | 03 |
| Q6 | A crash | Calls under way can be lost from the count | L12, S4 | 23 |
| Q7 | `countTokens` and the dream's check | Two steps | D4 | 15, 41 |
| Q8 | A dream's repeats | Each row is a call | W2 | 01, 45 |
| Q9 | A dream's call over midnight | Room by the day of sending, filed under the day of ending | D7 | 39 |
| Q10 | Between 90% and "must fit" | Any refusal by D2 waits for midnight, once | D5 | 41 |
| Q11 | A share used earlier the same day | The run waits for midnight; `/dream now` is refused | D5, D5c | 42, 46 |
| Q12 | Awake, and the timer | Not kept awake; a missed night is made up; a changed limit sets the timer anew | D5 | 41 |
| Q13 | The dreams' words | Four lines in the note, three refusals, and their place in the order | D5c, D5d, D8 | 42, 69 |
| Q14 | The share and the order of work | Two thirds of the smaller of cap and share, in tokens and in calls; a debate looks at D1 and D2 | D3, S10 | 68 |
| Q15 | Trial nights | They count, and the limit holds | D9, S11 | 64 |
| Q16 | Continue | The neutral note; accepted without room; where the page opens is Q36 | R3 | 29, 30 |
| Q17 | The setup run | Words of its own, "Change daily limit", never "Continue" | R8 | 35 |
| Q18 | Checks with an unreadable limit | The cause `limitUnreadable`, with its own words | R6, R7 | 33, 34 |
| Q19 | An unreadable `config.toml` | No Gemini or Claude call until it is corrected and svapna is started again; the page says it in place of the fields | L11, P6 | 21, OPEN |
| Q20 | The page with an unreadable meter | One sentence in place of the tables; the fields work | G13, PR1 | 22 |
| Q21 | `isReached` | It is now `room`, the check's own answer | PR3 | 29, 61 |
| Q22 | Two truths after a change of zone | A call stays under its day. A rebuild is Q32 | W1, A11 | 06, 49 |
| Q23 | What ends and repeats a call | Given back at once; C3 R3 and C4 S3 are calls of their own | W2, L3 | 13, 14 |
| Q24 | How far tokens can go over | One call for each running chat and one for a dream; the page says it | L4, G6a | 12, 51 |
| Q25 | The status line | The order, rounding down, and the words for a limit that can't be read | status line, G1 | 47, 58 |
| Q26 | Typing numbers | Groups only; "1,5" is refused | G7 | 52 |
| Q27 | Shapes | Given | PR1, PR2, PR4 | 59, 60, 62 |
| Q28 | Small words | Singular, G8's new sentence, the token message, the column | R2, G4, G7, G8 | 26, 51 to 53 |
| Q29 | A misspelled key | It warns, and the page shows "No limit". A wrong table stops both providers, and is corrected in the file | L10 | 20 |
| Q30 | The "Amends" list | Extended | Amends | the table of changed cases |
| Q31 | Auto without its judge | As in Ask | R6, S17 | 33 g |
| Q32 | A rebuild after a change of zone | It files the rows anew, by the zone of that moment | W1 | 06 |
| Q33 | "Used up the share itself" | D1 refuses, and this run has sent a request today | D5 | 38, 39, 46 |
| Q34 | A limit too small for any request | The model steps end at once, with words of their own | D5, D8 | 42, 43, 69 |
| Q35 | A third for debates | In calls too, and worked out again after the wait | D3 | 68 |
| Q36 | Where "Change daily limit" opens | At the provider that has no room for this chat now, in the field that ran out | R3 | 29 |
| Q37 | Which groups are numbers | The rule is given | G7 | 52 |
| Q38 | The limit's digits in the status line | As many as it takes to tell it from the use | status line | 58 |
| Q39 | A refused connection | A chat's call counts once, a dream's not at all, as their rows are today | W2 | 01, 13, 45 |
| Q40 | The setup run's other words | Given for tokens and for a limit that can't be read | R8 | 35 |
| Q41 | The plan and the summary | The plan on a check's card is in "Chats"; a summary without room stops the task | G4, R7a | 01, 50, 71 |
| Q42 | One note, or one for each press | One | R3 | 30 |
| Q43 | Saving with an unreadable file | Refused until the next start | L11 | 21 |
| Q44 | The skeptic's unreadable limit, and the words while waiting | It moves to the dream model; the words of the refusal | D5a, D5c | 40, 42 |
| Q45 | `daily_limits` isn't a table | Nothing can be saved; it is corrected in the file | L10 | 20, 56 |
| Q46 | How two thirds are rounded | Down, in tokens and in calls; a debate needs a limit of 35 calls | D3 | 68 |
| Q47 | When `limitTooSmall` is said | At once when a fifth is 0, otherwise once a first request was measured. Before `dailyLimit`. It is remembered until the limit changes, midnight comes or the daemon ends | D5e, D8 | 42, 43 |
| Q48 | A wrong `daily_limits` and four damaged fields | `config` is `ok`, `unreadable` or `limitsNotATable` | PR1 | 20, 21, 56, 59, 66 |
| Q49 | The muted line | "You can go on now.", with words of its own for `limitUnreadable` | R3 | 29, 66 |
| Q50 | Debates below a limit of 35 calls | There is room only when reading leaves calls over | D3 | 68 |
| Q51 | The stop when `daily_limits` isn't a table | Words of its own, and the focus goes to the page's words | R2, R3 | 20, 26, 29, 35, 47 |
| Q52 | `/dream now` after a run that sent something | It answers from what svapna remembers and sends nothing | D5e | 38, 43 |
| Q53 | An end for the limit and `capUsed` | Never `capUsed`; a higher limit lets `/dream now` go on the same night | D5e | 38, 42, 43 |
| Q54 | A debate whose skeptic is at the other provider | All three calls are looked for at the dream model's provider | D3, S16 | 68 |
| Q55 | `/dream now` after a run that sent something and met a request that is too large | `dailyLimit`, as its note | D8 | 43 |
| Q56 | Two thirds, worked out again | Of what is left at that moment; what was read before doesn't count against them | D3 | 68 |
| Q57 | A debate that loses its room half way | It stops there, its answers are kept, and it goes on after midnight or on a later night | D3 | 68 |
| Q58 | Numbers that no message carried | `used`, `notRecorded`, and `{ needed, share }` with `limitTooSmall` | PR1, PR3, PR4 | 13, 42, 51, 53, 58, 59, 61 |
| Q59 | `/dream now` with an unreadable `config.toml` | `limitUnreadable`, first of all | D5c | 42 |
| Q60 | The plan on a check's card without room | The card comes without a plan, and the run ends `waiting` | R1 | 15 |
| Q61 | Dreams before the page is there | The three parts are released together; a switch keeps everything off until the third | Order of work, S29 | 72 |
| Q62 | `used` with an unreadable meter | Absent, as `notRecorded` and `periods` are | PR1, PR3 | 22, 61 |
| Q63 | The size in the words for `limitTooSmall` | A second sentence, after the first | D8 | 42, 43, 69 |
| Q64 | The status line with a limit and a meter that can't be read | "Gemini usage can't be read" | status line | 58 |
| Q65 | How the open page gets an unreadable meter read again | Without a limit the page asks `usage.get` every 5 seconds; with one the daemon tries by itself | PR3 | 22 |

## Questions still open

None.
