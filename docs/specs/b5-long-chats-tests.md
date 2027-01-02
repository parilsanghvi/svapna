# Thinking level and long chats (B5): test cases, written before any code of it was read

Test agent, 2 Jan 2027. Source: [b5-long-chats.md](b5-long-chats.md) v3 and the specs it builds on; the base's existing tests. "(Qn)" and "(Rn)" point to the questions and readings at the end; rows use the recommended answer.

**Levels.** [pure]: one function. [agent]: the real loop and store with the stand-ins for both providers (the rigs of `claude3`, `claude4`), no daemon. [daemon]: only what needs one. [app]: vitest on the fake daemon. [browser]: preview scenes, full runs only.

**CI time.** Two new daemons in all, D-LEVEL and D-LONG, each one test function with its cases as rows. Random runs have fixed seeds and a time limit. No step waits for a fixed time.

**Words.** TODAY = what the base does. ONE = every call has exactly one result, right after it, and no result is without its call. KEPT = the chat's files begin with the same bytes as before. ONE and KEPT are checked at the end of each [agent] case of PR 2. B = the history budget in estimated tokens. WORD-n = a word that stands in one message only. Pn = a plant (see the table).

# PR 1

## Thinking level (TL)

**T-B5-01 One table for the rule** [pure] + [app] (TL1, TL7)
One file, `app/src/tests/fixtures/thinking-levels.json`, read by a Rust and a vitest test:

| Row | Model (levels; default) | Pick | In use |
| --- | --- | --- | --- |
| a | Helium (minimal to xhigh; high) | none; minimal; xhigh | high; minimal; xhigh |
| b | Helium | max | xhigh |
| c | Hydrogen (low to xhigh; high) | minimal; max | high, as nothing is below; xhigh |
| d | Opus, Sonnet, Haiku (low to max; medium) | none; minimal; max | medium; medium; max |
| e | Fable (low to max; high) | none; minimal | high; high |
| f | made up (low, high; low) | medium; xhigh; minimal | low; high; low |
| g | made up (high, max; max) | medium | max |
| h | made up, listed out of order (high, low; high) | medium | low |
| i | any listed model | "turbo"; ""; "HIGH" | its default |
| j | unlisted | none; high | null |

The Rust side also checks the file's real models against the capability table. P1, P2.

**T-B5-02 What each request carries** [agent] (TL1, TL3, TL7, TH3, TH11 to TH13)
- One chat on Helium, no pick. Steps, each with a request after it: a message; pick `low` between an answer and its tool's result; a broken call and svapna's second question; the reminder; model to Opus; pick `max`; back to Helium; a stop and a resume; a second task.
- The rule's level is in every request, explicit: Gemini `generationConfig`, Claude `output_config.effort`. Never `thinkingBudget` or `includeThoughts`. An unlisted model gets none.
- Between two requests in a row to one model, every field but messages and level is byte-identical, and within a task the messages begin with the earlier ones.
- Each `modelCall` record has its own request's level, each task's opening record the level at its start. `thinkingLevelChanged` is stored exactly twice, and nothing of it is in a request. P1, P3.

**T-B5-03 A change while a request is under way** [agent] (TL3)

| Row | Moment | Must hold |
| --- | --- | --- |
| a | in a 30 s wait (test clock) | the wait keeps its length; the next attempt is byte for byte the first; the next request has the new level |
| b | as a, then also a change of model | the wait ends at once; the new request has the new model and the rule's level for it |
| c | while an answer arrives | it is stored once, its record has the old level |
| d | while a permission question is open | it isn't judged again; the request with the result has the new level |

P4.

**T-B5-04 Only the chat's own requests** [agent] (TL8)
A chat with pick `xhigh` in Auto runs Auto's check, the plan before a gate card and the check at the end; an onboarding run; one dream question. The plan request has `xhigh`; the other bodies equal those of the same script without a pick.

**T-B5-05 `chat.setThinkingLevel`** [daemon, D-LEVEL] (TL2, TL7, TH5)

| Row | Chat: model, pick | Call | Expected |
| --- | --- | --- | --- |
| a | Helium, none | low, then low again | one event, to both windows; the second stores nothing |
| b | Helium, low | high, its default | `level: null` stored; `thinkingPick` absent |
| c | Helium, none | high | nothing stored |
| d | Helium; unlisted | max, "turbo", ""; high | `unsupportedLevel`, nothing stored |
| e | pick max on Opus, then Helium | none | `thinkingPick` stays max; back on Opus max is sent |
| f | as e | xhigh, in use already | the pick is now xhigh (R1) |
| g | unknown, malformed chat id | low | as `chat.setMode` |
| h | two windows at once, low and minimal, 20 times | | both show one pick, and the next request has it |
| i | a stopped chat | low | stored; nothing runs |

Then one restart: picks are as before, `chat.list` has the levels and default of each model a chat can use, and the next request has the pick. A caller svapna started is refused: one more frame in the existing `claude4/menu.rs` `t03`. P5.

**T-B5-06 The list in the menu** [app] (TL4)
- Rows: Helium with and without a pick; Opus with `max`; unlisted; model or level changed by another window while the list is open; disconnected.
- "Thinking" under "This chat" with the level at its right; the list takes the menu's place, in the table's order, one ticked, one "default", the spec's text under it. One click, one request; the tick follows the event. An unlisted model has no line, and an open list goes back to the menu when the model loses its levels. Disconnected, nothing is sent, also not later. Keys as in C5's lists; Escape goes back one level, focus returns to the line, and the text in the message box stays.

**T-B5-07 The button** [app] (TL5, TL7)
"Helium" at its default; "Helium, low"; pick max: "Helium, xhigh"; then `modelChanged` to Opus without a new `chat.list`: "Opus 5.6, max"; pick medium from Helium, now on Sonnet: the name alone; unlisted: the name alone. The tooltip has both each time there is a level. P6.

**T-B5-08 `/thinking`, the palette, and nothing by itself** [app] (TL6, TN1)
- Typed `/thinking` and the palette's "Thinking level" open the list, also while a task runs. Without levels the palette lacks it and `/thinking` shows the spec's sentence. No message is sent in any row. Pasted, it is text, as TODAY's commands.
- Replay of ten changes, a reconnect, another chat, a new chat, a change of model: no `chat.setThinkingLevel` is sent.

**T-B5-09 The screen** [browser] (TL4, TL5)
In the existing models preview: the line, the list on Opus, and "Opus 5.6, xhigh" beside mode and usage line, at the page's sizes with 720x480 and double text. Nothing is covered; the level is whole while the name is cut.

## Budgets (BM)

**T-B5-10 The table and config.toml** [pure] (BM1, BM2)

| Row | config.toml | Expected |
| --- | --- | --- |
| a | nothing | 200,000 for each listed and unlisted model; Haiku 200,000 in PR 1, 65,000 in PR 2 |
| b | `budget_tokens.history = 90000` | 90,000 for all |
| c | b and a line for Opus, 400000 | Opus 400,000, Sonnet 90,000 |
| d | 16000; 2000000; a line for an unlisted name | taken |
| e | 15999; 2000001; -1; 1.5; "x", with and without b | one warning naming the line; 90,000, or the table's |
| f | two bad lines and a good one; `history_tokens = 5` | one warning a bad line, the good one counts; one warning |
| g | `budget_tokens.history = 200000` in PR 2 | Haiku 200,000: the file sets it |

P7, P8.

**T-B5-11 Held to the model's size** [pure] (BM3)
Sizes none, 1,000,000 and 1,048,576, with a number that just fits, one more, and 2,000,000, from either line: the held budget, and a warning at start (line named, both numbers in the log) only when it is larger. The chat isn't stopped by it. One row in the existing `p1_4/context.rs` shows it in the daemon. The check at the end still stops at 100,000 on Helium.

**T-B5-12 The budget follows the model** [agent] (BM5)
Lines: Helium 40,000, Sonnet 16,000. A chat of 30,000 in the middle of a task moves from Helium to Sonnet between a call and its result: it stops as too long, no request goes out. Back on Helium it goes on. Started on Sonnet with little and then moved, it isn't stopped by Sonnet's number. A tool result's cap is TODAY's on both (BM4 comes with batch 8 and has no case here). P9.

# PR 1, part C: the listing (PL)

One commit with its code, so that both can be taken out (PL4).

**T-B5-13 The note's text** [pure, on a folder] (PL1)

| Row | Top folder | Must hold |
| --- | --- | --- |
| a | files, folders | each once, folders with a slash; says names are data |
| b | 60; 61; 74 names | no "more"; "and 1 more"; "and 14 more" |
| c | ignored ones, `.env`, `id_rsa`, one under a deny rule (also in other case), `.git` | absent and not counted |
| d | line break, tab, right-to-left mark, zero-width space, quotes | escaped, each name on its one line |
| e | a name of 100; of 101 characters | there; left out and counted in "more" (Q7) |
| f | nothing left; empty; unreadable | no note |
| g | a file only in the user's folder, not in the copy | absent |

The names equal what the list behind @ gives for the same folder. P10.

**T-B5-14 When** [agent] (PL2)

| Row | Chat | Notes |
| --- | --- | --- |
| a | new; then a second request, a second task, a resume, a new file | one, after the first message, in the first request; same place and bytes ever after |
| b | the first request failed, the user sends again; two messages were queued | one |
| c | an old chat with an answer; an old one without | none; one |
| d | onboarding | none |
| e | killed before the note; killed after it, before the request | one |

P11, P12.

**T-B5-15 Who doesn't see it** (PL3)
A file name as canary: one row each in the existing tests of the hidden notes (`fold.test.tsx`), find and search (`b2`), what dreams read, and the user's words for Auto's judge and the check at the end.

# PR 2

## Summaries (SU)

**T-B5-16 When and where to cut, and is it worth it** [pure] (SU1 to SU3, SU13)

| Row | B | History | Summary |
| --- | --- | --- | --- |
| a | 200,000 | small steps, 149,999; 150,000 | no; yes, keeping the newest steps up to 40,000 |
| b | 200,000 | last step 82,000, older 68,000; 82,001 and 67,999 | yes, just 50,000 freed; no |
| c | 200,000 | last step 112,000, older 70,000; 112,001 | yes, just 65% left; no |
| d | 200,000 | one message of 190,000 | no |
| e | 65,000; 32,000 | small steps at 75% | yes; yes |
| f | 16,000 | small steps, 75% to 100% | never |
| g | 200,000 | the 40,000 line falls inside a step with four calls | the whole step is older part |
| h | held to 120,000 (BM3) | 90,000 | yes |
| i | 200,000 | 155,000, but 70,000 once earlier tasks are shortened | no |

P13, P15.

**T-B5-17 The rebuild, in random sequences** [pure: records to request] (SU2, SU7, SU12)
- **Sequences:** 5 to 60 records: messages (typed, pasted, queued), answers with 0 to 4 calls and with reasoning or signatures, results (ok, failed, not run), broken calls, notes, each kind of task end, stops, resumes, declined messages, changes of model, level and mode, accepted plans, Claude refusing its own reasoning, and 0 to 3 summaries, each at **any** end of a step, not only where SU2 cuts.
- **After each record, for both providers:**
  1. ONE; the kept messages are in the records' order, unchanged against the same chat without a summary, and nothing older is there but what SU4 names.
  2. The request from the running history equals the one from a history read anew, byte for byte.
  3. Each signature, reasoning block, placeholder and cache mark stands on the same WORD-n as without the cut. Those from before it are gone; a cache mark or a task's start from there is on message 0. The reasoning left out after a refusal is the same as without the cut.
  4. The stand-in's rules for its provider take the request (`claude4/sound.rs`).
- Places are worked out in the test by WORD-n, never by the code's formula. A failure prints the seed and the shortest sequence. Limit 3 s, at least 2,000 sequences.
- P16 to P19.

**T-B5-18 The same with the real loop** [agent] (SU1, SU8, C4 SN2)
`claude4/days.rs` gets B 40,000, files of 2,000 tokens, and good, bad and declined summaries among its random steps, inside its present time limit. Added checks: ONE, KEPT, at most two failed tries between two user messages, and at least 9% of B added between two summaries.

**T-B5-19 The summary's own request** [agent] (SU5, SU6, TL8)
- Chats: Helium with pick low; Sonnet; Opus with xhigh; Plan mode with memory and outside tools; a history that ends on a result, and on a message.
- The request equals the next request of the same script run with a budget too large for a summary, plus one user note at the end: model, level, system text, tools, tool choice, messages and cache marks. Only the answer's limit, 32,000, may differ (Q8). The note is in no later request; its text names each point of SU6 and asks for no call. P20.

**T-B5-20 Its place in the loop** [agent] (SU1)

| Row | Situation | Must hold |
| --- | --- | --- |
| a | a step goes from 74% to 104% | summary, then the task goes on |
| b | one message, then 200 steps | at least two summaries; the task ends |
| c | a gate card is due | summary, plan request, card |
| d | two messages queued, or in hand instead of a plan's wait | not in the summary's request; then in, once, word for word |
| e | d, and the summary's call ends on a spent quota | both are queued again, in order |
| f | three calls, the second result passes 75% | after the third result |
| g | a broken call at 76% | svapna's second question first, the summary at the next boundary (R2) |
| h | an onboarding run; a chat at 80% that is opened, at svapna's start, or given another model | no summary, no request |

P14.

**T-B5-21 What the user typed** [pure] (SU4). B 200,000: 10,000 tokens for all, 2,000 for one.

| Row | Before the cut | In the summary's message |
| --- | --- | --- |
| a | short messages in three tasks | all, word for word, oldest first |
| b | a typed rule, then "see this" with a pasted log of 412 lines | rule and "see this" whole, "[pasted text, 412 lines]" |
| c | the open task's first message, pasted, 1,500 tokens; an earlier task's | whole; as in b |
| d | one message of 2,000; of 2,001 | whole; 1,000 from each end, with a mark |
| e | 30 messages of 1,000 | the newest that fit, oldest first |
| f | a cut inside an emoji or a Hindi syllable | valid text |
| g | an earlier summary in the older part | the words from before it too, once |
| h | typed text that looks like svapna's own sentence | word for word, and it can't end its part |
| i | a message after the cut | not repeated |

The message opens as svapna's notes do and says that what comes from files, commands and outside tools is data. P21, P22.

**T-B5-22 Plan, Plan mode, a declined message** [pure] (SU4, SU12)

| Row | State | Must hold |
| --- | --- | --- |
| a | two accepted plans in the open task; one of an earlier task; one never accepted | only the newest of the open task, before the user's words |
| b | a plan of 20,000 characters, B 200,000; 65,000 | whole; both ends with a mark (Q2) |
| c | Plan on, its note before the cut; after it; Plan off again | its words once; not twice; not there |
| d | mode, plan, task or budget change after the summary | the message keeps its bytes (Q1) |
| e | a message Claude declined | left out on Claude, there on Helium |

**T-B5-23 Answers that are no summary** [agent] (SU5, SU6, SU8)

| Row | Answer | Must hold |
| --- | --- | --- |
| a | empty, spaces, only reasoning; cut off at the limit; broken off; over 30,000 characters | no record; the normal request follows, and one more try at the next step |
| b | 30,000 characters (Q5) | stored |
| c | declined; blocked | no record, no second try |
| d | text and a call of `write_file` | stored without the call (R3); nothing is written, asked or stored for the call |
| e | only a call of `run_shell` | as a; it doesn't run |
| f | text with reasoning or a signature | neither is in a later request |

P23, P24.

**T-B5-24 How often** [agent] (SU8)

| Row | Course | Summary requests |
| --- | --- | --- |
| a | all tries fail, 20 more steps | 2; then on until full, then TODAY's stop |
| b | a, then the user's next message, sent or from the queue | 2 more |
| c | one failed, restart, resume | 1 more (Q6) |
| d | declined, then a message, then a restart | none |
| e | d, then another model, same or other provider | tries again |
| f | killed during the call, resumed | asks again; one record |

P25, P26.

**T-B5-25 Ends and Stop** [agent] (SU8, C4 S3)

| Row | During the summary's call | Must hold |
| --- | --- | --- |
| a | spent quota; wrong key; provider down | TODAY's reason and text; no record; resume works |
| b | busy once, then good | one summary |
| c | Stop before the first byte, in the middle, and after the last byte before the record (a seam) | no record, one end, no further request |
| d | a change of model in a wait | the wait ends; the new model's budget decides anew |
| e | a change of level in a wait | this call keeps its level |

P27.

**T-B5-26 Changes of model** [agent] (SU12, BM3, BM5)

| Row | Course | Must hold |
| --- | --- | --- |
| a | 140,000 on Opus, then Haiku, then Opus | one summary, by Haiku, keeping at most 13,000 or the last step; Opus uses it |
| b | a summary by Helium, then Sonnet, then Helium, in one task | each request is taken; Claude gets its own reasoning from the kept steps only |
| c | history and answer don't fit the new model's real size | TODAY's stop, no summary request; the first model goes on |
| d | Claude refused its reasoning before the cut; after it | T-B5-17's point 3 in a real run |
| e | Claude declines the summary's text | each request declined, with the way back to Gemini; Gemini goes on |

P19.

**T-B5-27 The next summary, and the next task** [agent] (SU3, SU7, SU13, CB6)
- B 65,000, a summary of the greatest length and the largest kept steps: none at the next step. Later a second one: its request holds the first, later requests hold one only, and the user's first rule is still word for word there.
- A summary in task 1, then tasks 2 and 3: the summary's message keeps its bytes, and the ended task's kept steps are shortened as TODAY. P22, P28.

**T-B5-28 Who still sees everything** (SU11, must nots)
- [agent] Two runs of one script, with and without a summary: the inputs of Auto's judge and of the check at the end are equal, and a canary in the summary is in neither.
- [pure] One row each in the existing tests: search finds a word from before the cut and not the canary; dreams read the same; the summary's words never count as the user's for a memory. P29.

**T-B5-29 The meter** [agent] + [app] (SU9)
Each paid try has a row with role `summary`, the chat's model and the task; the task's usage is the sum of all rows. The usage page has "Summaries of long chats" only when there were some.

**T-B5-30 In a real daemon** [daemon, D-LONG] (SU7, SU9, SU10, FL3)
B 40,000, two windows, one chat past 60%, past 75%, a summary, a task's end, a kill, a start with another budget in config.toml. Both windows get the same events in order, with the summarising state and each `chat.fullness`. The next request begins with the last one's messages, byte for byte (Q1). Replay has everything from before the cut. P18.

**T-B5-31 The line in the chat** [app] (SU9, SU10)
"Summarising older messages…" stands until the next event, a failure or Stop. One line at its place, live and replayed, also two; a failed try leaves none. "Show summary" opens and folds it by mouse and keyboard, with headings, code, links and images as in an answer, at 30,000 characters. Everything before the line is still there.

## The label (FL)

**T-B5-32 The number** [pure], row b [agent] (FL1 to FL3)

| Row | History | Expected |
| --- | --- | --- |
| a | 59.9%; 60% of B; 104% | none; 60; 100 (R4) |
| b | requests at 45, 60, 61, 61, then 40, 45 | pushes 60, 61, 61, 40 |
| c | B 65,000 at 60%, small steps | `canSummarise` true (Q4) |
| d | B 16,000; two failed tries; declined; one huge last step | false; after the next message the second is true again |
| e | a task ends at 70%, 55 of it long results; at 92%, nearly all messages | below 60, pushed once; stays |
| f | restart | `ChatInfo` has the same number |

P30.

**T-B5-33 The label** [app] (FL1, FL2)
No number, 59, 60, 75; 89 and 90 with `canSummarise` false; 95 with true; the number falls; another chat is opened; a chat known from `chat.list` only. The texts and tooltips are the spec's, for the open chat only; the tooltip works by keyboard. P31.

**T-B5-34 The screen** [browser] (job walks)
Label, "Opus 5.6, xhigh", mode and usage line together; the 90% text; the summarising state; the line folded and open with 30,000 characters and wide code. 720x480 with double text, light and dark: nothing covered, no sideways scrolling, Stop reachable.

# Plants

| | The small mistake | Red |
| --- | --- | --- |
| P1 | the pick is sent though the model lacks it | 01 b, 02 |
| P2 | nothing below the pick: the lowest level, not the default | 01 c, d |
| P3 | svapna stores the level it fell back to | 02, 05 e |
| P4 | a change of level ends the wait | 03 a |
| P5 | the default is stored by name | 05 b |
| P6 | the window keeps the level from the chat's opening | 07 |
| P7 | `budget_tokens.history` beats the model's line | 10 c |
| P8 | a bad line counts as the nearest valid number | 10 e |
| P9 | the budget is read once a run | 12 |
| P10 | names under a deny rule stay | 13 c |
| P11 | the listing is written at each task | 14 a |
| P12 | the listing goes into an old chat | 14 c |
| P13 | the 65% isn't checked | 16 c |
| P14 | the stop for a long chat comes before the summary | 20 a |
| P15 | the cut counts messages, not steps | 16 g |
| P16 | a cut between a call and its result | 17 (1) |
| P17 | a later place becomes p − cut | 17 (3) |
| P18 | the running history leaves the user's words out | 17 (2), 30 |
| P19 | the place of Claude's refusal is the request's length | 17 (3), 26 d |
| P20 | the summary asks at `low`; without tools; with "no tool calls" on (three plants) | 19 |
| P21 | pasted counts as typed | 21 b |
| P22 | the user's words start at the last summary | 21 g, 27 |
| P23 | a call in the summary's answer runs | 23 d, e |
| P24 | a cut-off text is stored | 23 a |
| P25 | tries are counted in memory only | 24 c |
| P26 | a decline counts as a failed try | 24 d |
| P27 | after Stop the text is still stored | 25 c |
| P28 | SU3 isn't asked | 16 b, 27 |
| P29 | the summary goes to Auto's judge as the user's words | 28 |
| P30 | the percent is rounded to the nearest | 32 a |
| P31 | the label shows from 59 | 33 |

# Existing tests that will change

PR 1 unless said otherwise. Found by search in `b7`, not by a run.

**Gemini requests name their level** (Claude's already carry `medium`, so they stay)
- `daemon/tests/m3_1/gold.json`, `daemon/tests/ui2_sent/gold.json`: whole requests. Record anew; only `generationConfig` may differ.
- `daemon/tests/p1_4/support.rs` `c3_plus`, `p2_4/a_tools.rs` `prefix_rule`: all but the messages must be equal. Right without a change of level; `c3_plus` must learn a cut in PR 2 if it is used on such a chat.
- `agent/tests/claude3/notes.rs`: says Gemini gets no `generationConfig`.
- `agent/tests/o7/r_run.rs` `t25_the_model`: onboarding has the same one as a plain chat.

**The capability table**
- `provider/tests/p1_3/limits.rs` `t102`: whole entries, Helium's size none. `judge/tests/a2/support.rs`, `judge/tests/o5/support.rs`: likely to stop compiling, if the entry gets a field.
- `daemon/tests/p1_4/context.rs`: 2,000,000 on Helium gives no warning today.

**Window methods**
- `app/src-tauri/tests/relay.rs` (count 108), `scripts/tests/static.ps1` (`$l1`), `app/src/tests/`: `a4-lines`, `cards`, `bringback` (count 82).

**Protocol number**, 26 to 27, then 28 in PR 2
- `protocol/tests/`: `protocol`, `p1_6`, `p2_2`, `m3`, `ui2`, `i304`, `catch_up`; `daemon/tests/`: `b2/d_guard`, `d9/wire`, `o9/d_records`, `p2_4/s_static`, `p2_5/s_static`; `agent/tests/task_boundary/handoff`. Better: keep one copy.

**Lists of events, notes, commands**
- `app/src/tests/generated.typecheck.ts` (all events; PR 2 too), `agent/tests/o7/scan.rs` and `n_meta.rs` (events only a user causes), `b2-commands`, `b2-palette`, `claude5-menu` and `claude5-fixtures`.
- `daemon/tests/p1_4/methods.rs` lists every field of a new chat: it stays, and proves that `thinkingPick` and the fullness are absent.

**Part C only:** every test that counts a first request's messages or a chat's first records, at least `p1_4/context.rs` and `basic.rs`, both gold files, and probably the rigs of `claude3`, `claude4` and `task_boundary`. So run LV3 before this work.

**PR 2:** `claude4/days.rs`, on purpose.

# Readings

- **R1** A click on the ticked level is stored when the pick is another one.
- **R2** svapna's second question after a broken call is no place for a summary.
- **R3** A usable text beside a call is a summary; the call is dropped.
- **R4** The label never says more than 100%.

# Questions

1. **From when is the summary's message fixed?** SU7 rebuilds it from the records, the same after a restart. But the 5% follows the budget (model, config.toml), and "open task", "newest plan" and "Plan mode is on" change too; each change would alter message 0 and cost the cache. *Recommended:* all is decided as of the summary's record, which also stores the token number. Only what Claude declined depends on the model asked.
2. **What if the plan or the task's first message doesn't fit?** A plan may have 20,000 characters, about 6,700 tokens; 5% on Haiku is 3,250. And the question to Paril promises the first message word for word, while SU4 shortens it and lets newer ones push it out. *Recommended:* plan first, up to seven tenths; then the first message, up to a fifth; then the newest. What is longer keeps both ends. Paril's text says "shortened if very long".
3. **Has an onboarding chat a level?** A pick would do nothing there (TL8). *Recommended:* no line, and `unsupportedLevel`.
4. **`canSummarise` under 75%.** With SU3 at the present size, Haiku says no at 60% (14,750 freed, 16,250 needed) and yes at 75%, so the label would first give a false warning. *Recommended:* under 75%, ask as if the chat were at 75% with the same last step.
5. **The summary's length in tokens.** SU3 counts 8,000; SU6 allows 30,000 characters, which is 30,000 tokens in Hindi, 46% of Haiku's budget. The next summary could then follow at once. *Recommended:* the limit is 30,000 bytes.
6. **What records a failed try?** SU8 counts from the records, SU7 names only the success. *Recommended:* a small record when the call has failed, with "declined" or not. A crash during the call doesn't count; a decline is looked up past the user's last message.
7. **A name over 100 characters:** cut or left out? *Recommended:* left out and counted in "more"; a cut name is a path that doesn't exist.
8. **The answer's limit of 32,000** differs from the chat's request, though SU5 says nothing else does. *Recommended:* allowed; LV4 shows that the cache is still used.

# After the answers (spec v5)

Where a row above says something else, this holds.
- 16, 32 c, d: under 75% `canSummarise` is false only for a budget under about 32,000 or with no try left; from 75% on it is SU3.
- 19: the answer may take 32,000, or 8,000 where that is all that fits; if 8,000 does not fit, no request.
- 20: the files of these chats are just under a tenth of the 40,000 budget (BM4), so eight of them pass 75%.
- 22 b: the plan takes up to six tenths, the first message a fifth, and the newest words always have a fifth.
- 23 b: 24,000 bytes are a summary, 24,001 are none. 23 d: a call makes it no summary, and only the next try forbids calls.
- 24 c, f: one more try, also after a crash in the middle of one. 24 g: a stop of the task gives new tries.
- 25 e, 32 b: a push only when the number changes, null under 60; a newer push may overtake an older one.
- 32 f: after a restart the number is unknown until the next request.
- New, BM4: a result takes a tenth of the budget of the model in use, 1,000 to 20,000, and the line under it names the number.
- Plants P32 to P34: a stop that does not reset the tries; a second try that allows calls; the cap of the run's first model after a switch.
