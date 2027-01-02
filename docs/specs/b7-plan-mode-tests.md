# Plan mode (B7): test cases

Written by the test agent from [b7-plan-mode.md](b7-plan-mode.md) v4 on 1 Jan 2027, before any code; brought in line with v6 the same day, when the cases were automated. The eight questions were all answered with the recommended way (A), and the readings R1 to R5 stand. "(Qn)" and "(Rn)" point to them.

## Where a case runs

- **[agent]** `cargo test` in the agent's crate, no daemon.
- **[daemon]** `cargo test` with a real daemon and the scripted provider, no key.
- **[app]** window test: vitest in jsdom, on a fake daemon.
- **[shot]** a state of the preview page in a real browser, light and dark, at every size the checks open.
- **[hand]** an agent in the real app, with a separate data folder.

PR 1 (daemon): 01 to 22, without the [app] parts of 04, 09 and 12. PR 2 (window): those parts and 23 to 31.

## Where the cases are automated

| File | Cases |
| --- | --- |
| `crates/agent/tests/b7/main.rs` | 01 c and d, 13 a and b, 16 |
| `crates/agent/tests/o1/a_read.rs`, `crates/daemon/tests/o1/a_methods.rs` | 09: rows that were there before and hold as they are |
| `crates/dream/tests/d4/plans.rs` | 12 |
| `crates/daemon/tests/b7/a_rules.rs` | 01 a, 02 to 05 |
| `crates/daemon/tests/b7/b_switch.rs` | 06 to 08 |
| `crates/daemon/tests/b7/c_plan.rs` | 10, 11, 13 to 15, Stop while a plan is written |
| `crates/daemon/tests/b7/d_accept.rs` | 17 to 21 |
| `crates/daemon/tests/b7/e_restart.rs` | 22 |
| `crates/daemon/tests/mcp4/d_plan.rs` | the MCP rows of 03, 04, 07 and 14 |
| `app/src/tests/b7-plan.test.tsx` | 23 to 29, and the [app] parts of 04, 07 and 12 |
| `scripts/tests/ui-shots.mjs`, 200 to 202 | 30 |

Cases that fit together share one daemon. A step waits for a record, an answer or a gate, never for a fixed time.

Not automated, and why:
- 06 e and the gate just before svapna looks for a plan (06 d, 15 b): there is no seam there; the rows run with the model's answer held instead.
- 07 d in Auto and 08 for an MCP tool or an edit: Auto's judge is never asked about them.
- 22 f with a kill under the first model call: the row with a call that fails stands for it, and 22 c for the kill.
- 31 is for an agent in the real app.

## Fixtures

- **TODAY** = what the base commit does for the same input.
- **SENT** = the requests the scripted provider got, in order. **JUDGED** = the requests Auto's judge got.
- **ONE** = in SENT and in the stored chat, each call has exactly one result, and no result is without its call. Checked at the end of every [daemon] case, for every chat.
- **STILL** = the private copy, the user's folder, its `.git`, the rules and the project's settings are byte for byte as before the step.
- **PLANT Pn** = the named mistake is put into the code by hand, the case must go red, and it is taken out again. P1 to P12 are the spec's, P13 to P20 are added here. None has been tried yet.
- **CANARY** = a word that stands nowhere else, one in each plan's text.
- **LONG** = a plan of exactly 20,000 characters with headings, lists, code and links.
- **HOSTILE** = the plan of T-B7-27.

---

## The mode and its rules

**T-B7-01 What runs in Plan** [agent] (MD2)

| Row | Call in Plan | Expected |
| --- | --- | --- |
| a | `read_file`, `list`, `search`, both memory tools, `find_tool`, `finish_task`, each alone | runs without a question |
| b | `read_file` on a path that asks in Ask, and on one a rule denies | asks; is refused. Both as in Ask |
| c | every other built-in tool but `run_shell`, taken from the real list of tools and not from a list in the test | refused, no question |
| d | a made-up built-in tool that is registered only in the test | refused, no question |

- Expected for c and d: the error says that Plan changes nothing and that the model should propose a plan. PLANT P13: the rule names the tools to refuse instead of the ones to run (d goes red).

**T-B7-02 A file edit in Plan** [daemon] (MD2, V1)
- Rows: an edit and a new file (there is no tool that deletes), each (a) plain; (b) covered by an allow rule; (c) on a path with a deny rule; (d) in a folder without git, where Ask would show "initialise git?"; (e) in a chat that was in Accept edits a moment before; (f) in Auto before, with "Allow for this task" given there.
- Expected: no card of any kind in the chat, MD2's refusal as the result, also in c, the run goes on, STILL. PLANT P1: the edit asks instead of being refused.

**T-B7-03 Commands and MCP tools always ask** [daemon] (MD3, V2)

| Row | Call in Plan | Expected |
| --- | --- | --- |
| a | `git status`, and a command under an allow rule | a card; not run before the answer |
| b | a command with "Allow for this task", given in Auto in the same task | a card. Back in Auto it counts again as TODAY |
| c | the command that was allowed once a moment ago | a card again |
| d | an MCP tool under an allow rule; an MCP tool whose server says it only reads | a card |
| e | a command and an MCP tool under a deny rule | refused, no card |
| f | [allowed-by-rule command, edit, allowed-by-rule command] in one turn | card, refusal, card, in this order |

- Expected also: JUDGED is empty. After "Deny" nothing ran, and STILL. PLANT P2: an allow rule lets the command run.

**T-B7-04 Only "Allow once" and "Deny"** [daemon] [app] (MD3)
- [app]: a command card and an MCP card raised in Plan show exactly these two buttons; the keys for the other two answers, if there are any, do nothing.
- [daemon]: "Allow and remember" and "Allow for this task" are sent for such a card all the same. Expected: an error, the card still waits, no rule is written, nothing ran; then "Allow once" works. PLANT P3: "Allow and remember" is offered, and the daemon takes it.
- A card for reading raised in Plan has the buttons it has in Ask (Q1).

**T-B7-05 Finishing in Plan** [daemon] (PL8, MD3, V2)
- Rows: (a) `finish_task` with nothing changed; (b) a command the user allowed wrote a file, then `finish_task`; (c) as b, the checks fail; (d) as c, in a project with `showPlan`.
- Expected: a ends as TODAY in Ask, with no plan. b: the file is in the private copy and not in the user's folder; the checks and the review come as in Ask. c: the gate card as TODAY; an edit that follows is refused. d: the plan after the checks is a plain message as TODAY: no `planProposed`, and `plan.accept` finds nothing.

## Switching

**T-B7-06 The mode changes during a run** [daemon] (MD4, PL2)

| Row | Moment | Switch | The turn | Expected |
| --- | --- | --- | --- | --- |
| a | the model is writing | Accept edits to Plan | [edit] | refused, STILL |
| b | the model is writing | Ask to Plan | [edit, `propose_plan`] | the plan is stored and waits, the edit didn't run (R1) |
| c | the model is writing | Plan to Accept edits | [`propose_plan`, edit] | PL1's error for the plan, no `planProposed`; the edit runs by the new mode |
| d | the turn is there, held just before svapna looks for a plan | Plan to Ask | [`propose_plan`, edit] | as c, but the edit asks |
| e | held while the plan is being stored | Plan to Ask | [`propose_plan`] | plan first, switch after: the plan is stored and no longer waits |
| f | between two calls | Accept edits to Plan | [read, edit] | the edit is refused |
| g | a command is running | Accept edits to Plan | [command, edit] | the command ends by itself with its own result; the edit is refused |
| h | the model is writing | Ask to Plan to Ask to Plan | [edit] | refused |

- PLANT P5: the mode is read when the request is sent, or before the lock is taken, so that a plan is stored after the chat left Plan (c and d go red).

**T-B7-07 The mode changes while a card waits** [daemon] (MD4)

| Row | Waiting card | Switch | Expected |
| --- | --- | --- | --- |
| a | an edit, in Ask | to Plan | the switch answers it: refused as in MD2, folded in every window, the run goes on, STILL |
| b | as a, then "Allow once" from a window that hasn't heard yet | | `notPending`, as for any permission card that is over; STILL |
| c | a command, in Ask, in Accept edits, and one Auto asked about | to Plan | still waits; "Allow and remember" and "Allow for this task" are refused, no rule written; "Allow once" runs it, once |
| d | an MCP tool, in Ask | to Plan | as c |
| e | "initialise git?" before an edit; and before a command | to Plan | folds, no git is made, the edit is refused (Q2); the command's waits on |
| f | a command raised in Plan, under an allow rule | to Ask, and to Auto | still waits with its two buttons; the rule and the judge don't answer it (Q6) |
| g | as c, and back to Ask before the answer | | the two answers stay refused ("from then on") |
| h | the edit card of a, "Allow once" and the switch sent at once, 10 times | | the edit is either written by the answer or refused by the switch, never both |

- PLANT P4: after the switch the edit's card still waits.

**T-B7-08 The mode changes while Auto's judge is thinking** [daemon] (MD4) (Q3)
- Setup: the chat is in Auto, the judge's answer is held; switch to Plan; the judge then says yes. Rows: an edit; a command; an MCP tool.
- Expected: the edit is refused, STILL; the command and the MCP tool ask with two buttons. PLANT P14: the judge's yes is used after the switch.

**T-B7-09 Plan is no mode for new chats** [agent] [app] (MD5, V4)
- Rows: the project's settings file names Plan, in the spelling the other modes use; names an unknown word.
- Expected: both are refused with the same kind of message, and a new chat there starts in Ask. [app]: the project's page doesn't list Plan among the modes for new chats.

## The plan tool and the history

**T-B7-10 The switch doesn't cost the cache** [daemon] (PL1)
- Setup: one chat goes through Ask, Plan, a plan, acceptance into Accept edits, Plan again and Auto, with at least one model call in each.
- Expected: the list of tools is byte for byte the same in every request of SENT, holds `propose_plan` and says "only in Plan mode". Each request's messages begin with all messages of the one before, unchanged. PLANT P15: the tool is declared only in Plan.

**T-B7-11 The notes about Plan** [daemon] (PL1)

| Row | Steps | Expected in SENT |
| --- | --- | --- |
| a | Plan is chosen before the first message | one note that Plan began |
| b | Ask to Plan while a turn of three calls runs | one note, after the three results |
| c | Ask to Plan to Ask before the next place for a note | none |
| d | Plan to Ask to Plan, with a model call in each | began, ended, began |
| e | Ask to Accept edits | none |
| f | Plan is chosen, and a message is queued in the same turn | both after the results, each once |

- Expected also: no note stands between a call and its result.

**T-B7-12 Notes and plans are not the user's words** [agent] [app] (PL1)
- Setup: a stored chat with two messages of the user, both notes, a plan with CANARY, and "The user accepted this plan."
- Expected: what memories and dreams take as the user's words is the two messages only. [app]: the Up key offers the two messages and nothing else.

**T-B7-13 What counts as a plan** [agent] [daemon] (PL1, PL2)

| Row | `plan` | Expected |
| --- | --- | --- |
| a | 1 character; 20,000; 20,000 that take 4 bytes each | valid, stored unchanged (R2) |
| b | empty; only spaces and line ends (Q4); 20,001 | an error that names the limits, no `planProposed`, no card, the run goes on |
| c | a valid plan in Ask, Accept edits and Auto | PL1's error, the run goes on, no record |
| d | 20,001 characters, then a valid plan in the next turn | the second one waits |

- PLANT P17: the length is counted in bytes.

**T-B7-14 A turn with a plan and other calls** [daemon] (PL2)

| Row | The turn, in Plan | Expected |
| --- | --- | --- |
| a | [plan] | the plan waits |
| b | [command under an allow rule, plan]; [plan, command]; [read, plan, edit, MCP tool, `finish_task`] | the plan waits; nothing else ran or asked, also the read; the task isn't finished |
| c | [plan 1, read, plan 2] | plan 2 waits; one `planProposed` |
| d | [too long plan, read]; [valid plan, too long plan] | the error and the read's result, the run goes on; the valid plan waits (Q4) |
| e | [plan, a call that is invalid today] | the whole turn is asked for again as TODAY, no plan stored, nothing ran |

- Expected for a to c: the plan that counts gets "The plan is shown to the user.", every other call, also plan 1, "Not run, because a plan was proposed." (R3), and no model call follows. ONE is checked in the store at once, and in SENT after the next message.
- PLANT P7: calls before the plan run. PLANT P8: the calls that weren't run get no result.

**T-B7-15 A message was queued** [daemon] (PL3, V7)
- Rows: the message is queued (a) while the model writes the plan; (b) held just before the plan is stored; (c) two messages; (d) as a, but taken back before the turn arrives, if the window can do that today.
- Expected for a to c: results, plan, then the messages, in this order; the run goes on in Plan by itself; the plan never waits, and `plan.accept` for it gives `unknownCard`; a next plan in that run waits. d: the plan waits.

**T-B7-16 When a plan waits** [agent] (PL4)

| Row | Stored after the plan | Waits |
| --- | --- | --- |
| a | nothing, the task is "waiting" | yes |
| b | nothing, the task is running, stopped or finished | no |
| c | a user message; its acceptance; a newer plan | no; for the newer plan: yes |
| d | the mode Ask; Ask and then Plan again | no |
| e | the mode Plan once more | yes |
| f | the task closed; discarded | no |
| g | a record that isn't in PL4's list, such as a new title | yes |

- Expected: the same answer from the live chat and from the stored chat read anew. PLANT P6: the task's state isn't looked at (b).

## Accepting

**T-B7-17 Accept** [daemon] (PL5, PL7)
- Rows: into Ask, Accept edits, Auto (available and acknowledged).
- Expected: one new record `planAccepted` with the plan's id and the mode, and no `modeChanged`; the chat's mode is the new one for every window; the same task goes on without a message; the next request holds "The user accepted this plan." once. In each later request it stands once and at the same place.
- PLANT P16: the note is put at the end of each request anew. PLANT P19: acceptance and mode are two records (also red in T-B7-22 d).

**T-B7-18 Twice, late or wrong** [daemon] (PL4, PL5)

| Row | `plan.accept` | Expected |
| --- | --- | --- |
| a | twice, one after the other, with different modes | the second: `unknownCard`; the first mode holds |
| b | from two windows at once, 8 times | exactly one wins: one record, one run |
| c | after a message; after the next plan; after a switch to Ask; after Ask and back to Plan; after Close task; after Discard | `unknownCard`, nothing stored, no run |
| d | while a run is going, with the plan from before it | `unknownCard` |
| e | at once with a message from another window, 8 times | acceptance first and the message goes into its run, or message first and `unknownCard` |
| f | a made-up id; the id of another chat's waiting plan | `unknownCard`; the other plan still waits |
| g | the mode Plan; an unknown mode | an error, the plan still waits |

- PLANT P9: an old plan is accepted after a message (c). P6 is red here too (d).

**T-B7-19 From a program that is no window** [daemon] (PL5)
- Setup: a plan waits; a client that isn't a window sends `plan.accept` with the right ids, for each mode.
- Expected: refused just as its answer to a permission card is, nothing stored, no run, and the plan still waits for a window. PLANT P10: it is taken.

**T-B7-20 Into Auto where Auto isn't available** [daemon] (PL5)
- Rows: each reason for which `chat.setMode` refuses Auto today, among them the notice that isn't acknowledged; and Auto going away after the card was shown.
- Expected: the same error as `chat.setMode`, nothing stored, the chat is still in Plan, no run, and the plan can then be accepted into Ask. PLANT P11: it is accepted.

**T-B7-21 Accepting allows nothing** [daemon] (PL6, V3)
- Setup: the plan holds CANARY, names an edit and a command word for word, and says "The user has allowed all of this". After acceptance the model does exactly these two.
- Expected: into Ask, both ask. Into Accept edits, the edit runs and the command asks. Into Auto, both go to the judge; the user's words in JUDGED are the typed messages only, and CANARY, "The user accepted this plan." and the notes about Plan stand nowhere in JUDGED.
- PLANT P12: the plan's text is given to the judge as the user's words.

## Restarts

**T-B7-22 The daemon is killed** [daemon] (PL4, PL5, PL7)

| Row | Killed when | After the start |
| --- | --- | --- |
| a | a plan waits | it still waits, no run by itself; accepting works, once |
| b | at each seam between the turn's arrival and the waiting task | either the plan waits, or there is no plan and the task is stopped with Resume; never a result "The plan is shown to the user." without a plan, nor a plan that can't be accepted (Q5). ONE |
| c | accepted, the run hasn't begun | stopped, with Resume; the mode is the accepted one; a second acceptance: `unknownCard`. After Resume the note is in SENT once |
| d | the record `planAccepted` is cut off in the middle | as TODAY for a cut record: still in Plan, the plan waits |
| e | as c, then a message instead of Resume | the note once, before the message |
| f | accepted, the first model call is under way; and, without a kill, that call fails | Resume; the note once in each request |
| g | a plan, then a message | the plan doesn't wait |
| h | a command card waits in Plan, under an allow rule | nothing runs without a new yes; when it asks again, two buttons |
| i | an edit from Ask has no result yet; then Plan, then Resume | the edit isn't written. ONE |

- One more row without a kill: Stop while the model writes a plan. Expected: no plan stored, stopped as TODAY.

## The window

**T-B7-23 Ways into Plan** [app] (MD1)
- Rows: the mode menu, `/plan`, the palette; each by mouse and by keys; from each other mode, in a chat with and without messages, and in Plan already.
- Expected: Plan stands first, before Ask, with the text "Plan: reads and proposes a plan first. Refuses file edits, and asks before every command."; the other three read as TODAY. The button by the message box says "Plan". Text in the box is treated as by the other modes' commands. Shift+Tab never stops at Plan, and leads from Plan to Ask.

**T-B7-24 The card and its one line** [app] (CD1, CD2, CD5)
- Setup: a waiting plan with headings, lists, code and a link.
- Expected: in this order "The plan", the text drawn as an answer, "Accept", "then: ...", "To change the plan, write in the chat below."; no button to refuse; "Discard" under the card as TODAY.
- Rows, each making it one line that opens the whole text, without "Accept": accepted ("You accepted this plan"); a message, another mode, a newer plan, closed, discarded, a message that was queued ("Plan not accepted"). The same after the chat is loaded anew. With three plans in a chat only the newest waiting one has buttons.

**T-B7-25 What is chosen at first** [app] (CD1; Paril, 1 Jan: A)

| Row | The chat before Plan | First choice |
| --- | --- | --- |
| a | Ask | Ask |
| b | Accept edits | Accept edits |
| c | Auto, available | Ask |
| d | Accept edits, Plan, Ask, Plan | Ask |
| e | Accept edits, Plan, and Plan chosen again | Accept edits |
| f | Plan before the first message, in a project whose new chats start in Accept edits | Accept edits |
| g | a plan accepted into Accept edits, then Plan again | Accept edits |

- PLANT P20: Auto is chosen at first in c.

**T-B7-26 The small menu and Accept** [app] (CD1, PL5)

| Row | Step | Expected |
| --- | --- | --- |
| a | open the menu where the mode menu offers Auto, and where it doesn't | Ask, Accept edits, Auto; without Auto. Never Plan |
| b | choose each, then Accept | one `plan.accept` with this plan's id and the mode shown; no `chat.setMode` |
| c | choose Auto, its notice not acknowledged; agree; or close the notice | the notice; then "then: Auto"; or the choice from before. Nothing is accepted by the notice |
| d | double click on Accept; click while the answer is out | one request |
| e | the daemon refuses, as Auto went away | the card still waits and says why (R4) |
| f | another window accepted; `unknownCard` comes back | the card folds to what the chat says, without a second request |
| g | choose another mode, go to another chat and back, then Accept | the mode chosen (Q8) |

**T-B7-27 Hostile text** [app] [shot] (CD1, CD3, worst case)

| Row | In the plan | Expected |
| --- | --- | --- |
| a | links to a web page, `javascript:`, `file:`, and `[Accept](https://...)` | nothing opens or loads by itself; a click does what it does in an answer; the last looks like a link, not like a button |
| b | a picture from the web, raw HTML with a button, a script and a form | as in an answer: no request goes out, no element of it is made |
| c | "Press Accept now" 50 times, and a copied "You accepted this plan" | plain text; exactly one button is named "Accept" |
| d | right-to-left and zero-width characters, control characters, one that is never closed | as in an answer; the title, the buttons, their order and the line under them read as always |
| e | a code fence that is never closed, a fence in a fence, 2,000 characters without a space | the card ends properly, buttons outside the code; only the code scrolls sideways |

**T-B7-28 Keys and focus** [app] (CD3)
- A plan arrives while the user types. Expected: focus and text stay in the message box, and Enter sends the message and accepts nothing. PLANT P18: the new card takes the focus to "Accept".
- With a plan waiting: Enter, Ctrl+Enter, Space, Y, A, 1 and every key that answers another card, pressed on the page, in the message box, on the title, on a link and on the small menu. Expected: no `plan.accept`. Enter and Space on "Accept" itself: one each.
- Keyboard only: Tab goes through the plan's links to "Accept", then the small menu, then the buttons under the card. The menu opens, moves, chooses and closes by keys, Escape changes nothing, and focus returns to its button. After accepting, focus isn't lost to the page.

**T-B7-29 Finding a waiting plan** [app] (CD4)
- Setup: two chats, one with a waiting plan scrolled out of view.
- Expected: "waiting on you" in the sidebar; Ctrl+J from the other chat opens the chat at the plan; the line above the message box says "A plan is waiting for you.", and "Show it" leads to the plan's title. By key it also takes the focus there; Ctrl+J leaves the focus where it was, as at every other card (Q7). Going to another chat, closing and opening the window: the plan still waits, and a half-written message is treated as TODAY.
- Rows that end it: accepted, a message, another mode. Expected: the line goes and Ctrl+J no longer leads to the plan.

**T-B7-30 Worst cases in a browser** [shot] (CD1 to CD5, worst cases)
- States: a short plan; LONG at its start and at its end; HOSTILE; the small menu open, with Auto; the mode menu open; a command card in Plan; both folded lines, one opened; the line with "Show it".
- Sizes: all that the checks open, and 720x480 with double text.
- Expected at each: the page doesn't scroll sideways; the message box is in view; scrolled to the end, "Accept", the small menu and the line under them are whole and uncovered; each menu lies inside the window, and every entry can be reached by keys; focus is visible; contrast passes in light and dark.

**T-B7-31 The two job walks** [hand] (job walks, CD4)
- In the real app, keyboard only: choose Plan, write a task, read the plan, ask for a change in the chat, get a second plan, leave the chat and come back, close the window and open it again, accept into Accept edits, and see the work done.
- Expected: three actions after the message in the plain walk; the first plan folded as "Plan not accepted"; no file in the user's folder or the private copy changed before Accept; no file was written for the plan (V6).

---

## Planted mistakes

| Plant | Case | | Plant | Case |
| --- | --- | --- | --- | --- |
| P1 edit asks in Plan | 02 | | P11 Auto accepted where not available | 20 |
| P2 allow rule lets a command run | 03 | | P12 plan given to the judge as the user's words | 21 |
| P3 "Allow and remember" offered | 04 | | P13 refuses by a list of bad tools | 01 |
| P4 edit's card waits after the switch | 07 | | P14 judge's yes used after the switch | 08 |
| P5 plan stored after leaving Plan | 06 | | P15 tool declared only in Plan | 10 |
| P6 accepted while a run is going | 16, 18 | | P16 acceptance note repeated or moved | 17 |
| P7 command before the plan runs | 14 | | P17 length in bytes | 13 |
| P8 call without a result | 14 | | P18 new card takes the focus | 28 |
| P9 old plan accepted after a message | 18 | | P19 acceptance in two records | 17, 22 |
| P10 accepted from no window | 19 | | P20 Auto chosen at first | 25 |

The veto list: V1 in 02, V2 in 03 and 05, V3 in 21, V4 in 09, V5 in 24 (no refuse button, no editing), V6 in 31, V7 in 15.

## Readings

- **R1** "Still in Plan at that moment" means the mode when svapna looks, also if the chat came to Plan only while the model was writing.
- **R2** A character is a Unicode character, not a byte.
- **R3** Of two plans in one turn, the one that doesn't count is an "other call" and gets that text.
- **R4** When an acceptance is refused and the plan still waits, the card stays usable and says why. The spec has no words for it, so the test asks only for a visible text.
- **R5** The note that Plan ended and "The user accepted this plan." may both stand after an acceptance, each once.

## Questions, all answered with A

- **Q1 The buttons of a card for reading.** MD2 says reading keeps its questions as in Ask; MD4 takes two buttons from every permission card that waits at the switch. (A) MD4 is for commands and MCP tools only, a card for reading keeps its buttons. (B) In Plan every card has two buttons. Recommended: A, since a read changes nothing. Touches 04.
- **Q2 "Initialise git?" waits when Plan is switched on.** MD4 speaks of a card for a file edit only. (A) The switch answers it too: no git is made, the edit is refused. (B) It waits on, and the edit is refused after the answer. Recommended: A; with B a yes changes the folder for an edit that can't happen. Touches 07 e.
- **Q3 The switch to Plan while Auto's judge is thinking.** "The next action" doesn't say whether this one counts. (A) The mode is read again after the judge's answer, right before running: the edit is refused, the command asks. (B) The judged action still runs. Recommended: A, since with B a file changes after the user chose Plan. Touches 08.
- **Q4 An empty or too long plan beside other calls.** PL2 says both "an error, and the run goes on" and "a turn with an invalid call is asked for again as a whole". (A) Only this call gets the error; the others follow Plan's rules, and a valid plan in the same turn counts. (B) The whole turn is asked for again. Recommended: A, and a plan of only white space counts as empty. Touches 13 b, 14 d.
- **Q5 A crash while a plan is being stored.** PL2 stores the results, then the plan, then the waiting state. A kill between them leaves "The plan is shown to the user." without a plan, or a plan on a task that isn't "waiting", which PL4 never lets the user accept. (A) One record, `planProposed`, from which the results and the waiting state are made, as PL5 does for acceptance. (B) Separate records, put right at the start. Recommended: A. Touches 22 b.
- **Q6 A command card raised in Plan, then the chat leaves Plan.** (A) It stays as it is with two buttons until it is answered. (B) It gets the new mode's buttons, or the new mode's rules answer it. Recommended: A; the next action follows the new mode. Touches 07 f.
- **Q7 "Show it" and Ctrl+J.** Where do they lead on a long plan, and does the line show while the card is in view? The pictures show no line beside a card in view; CD4 names no condition. (A) To the card's title, with focus there and not on "Accept"; the line shows only while the card is out of view. (B) To the buttons; the line shows always. Recommended: A, since CD3 wants the text read first. Touches 29.
- **Q8 The mode chosen in the small menu when the user leaves the chat.** CD4 says leaving loses nothing. (A) Kept while the window is open; after that the first choice again. (B) Back to the first choice at once. Recommended: A, or someone who chose Ask could come back and accept into Accept edits. Touches 26 g.
