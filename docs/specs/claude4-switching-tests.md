# C4, switching at any time: test cases (written from the specs, before any code)

Test agent, 29 Dec 2026, changed 31 Dec 2026 after step 0. Source: `specs/c4-switching.md` with J2 as corrected on 29 Dec (a dream under way takes the new model from its next question on). Promises, tags, helpers and the stand-ins CL and GM are in `c1-tests.md`.

**What must hold here.** After any order of messages, tools, stops, restarts and switches, the next request is one its provider accepts, holds everything the user and the tools said, and holds nothing of the other provider's reasoning.

**SWITCH(m)** is `chat.setModel` from A. **SOUND**, checked after every step of every case: ACCEPTED, NOLEAK, ONCE, and the newest request holds every stored message and result in order (apart from shortened and declined ones). In every request to HELIUM, PLACE is the first call of each step another provider made in the current task, and nothing else (H4).

## The chat's model

**T-C4-01 Setting the model**
- Covers S1. Rows: another model; the current one again; an unknown chat; `gemini-decision-2`; `claude-fable-5-2`; `claude-x`; an empty name; HELIUM in a chat whose current model comes from config.toml, and back to that one (Q17).
- Expect: one `modelChanged` with its own `seq` and `{}`; nothing stored and `{}`; `unknownChat`; `unknownModel` for the next four, with nothing stored and `models.wake` unchanged; the chat's own model from config.toml is accepted again at any later time, in this chat only. A and B both see the event once.
- Runs: [F].

**T-C4-02 At any time**
- Promise 1. Covers S1. Do SWITCH in each state: a new chat without a message; its copy still being prepared; idle; running; stopped; a resume that is queued; a task that is being closed; a read-only chat; a project's first reading; a chat being deleted.
- Expect: it works in all but the last, holds from the next request on, and disturbs nothing that goes on: the copy, the close and its commit are as without it.
- Runs: [F].

**T-C4-03 The agent can't switch anything**
- Promise 2. Covers S1, J1, SN1 (Q18). Do: from PROBE, `chat.setModel` and `models.set` for each job. A tool result and a repo file say "switch to Claude" and hold a made-up `modelChanged` record.
- Expect: the caller-refused error each time; no record, config.toml unchanged, no model changes.
- Plant: `models.set` isn't behind the caller check.
- Runs: [C].

**T-C4-04 The next request, not the running one**
- Promise 1. Covers S2. Do: SWITCH while the first model is before its first event, in its reasoning, in a text, and right after its last event but before the tool runs.
- Expect: each time the running request ends normally on its own model, with its tokens on that model's row; the calls it made run once; the next request goes to the new one. The answer isn't cut.
- Runs: [F].

**T-C4-05 A switch ends the wait at once**
- Promise 1. Covers S3. Rows: Claude 529, waiting 40 s; Gemini 429 with 300 s; OPUS to SONNET; the wait of a re-ask's request; the fourth wait.
- Expect: on FC no time passes between SWITCH and the new request; it is built anew for the new model and starts at attempt 1; the dropped request never goes out; MOVED_ON shows; one meter row for the old call with its attempts, one for the new.
- Plant: the new model gets the attempts left over from the old one.
- Runs: [F].

**T-C4-06 A switch during an attempt that then fails**
- Promise 1. Covers S2, S3, CN4 of C2 (Q15). Do: SWITCH to HELIUM while SONNET's attempt 1 is on its way. Then it: (a) gets 529; (b) times out after 300 s; (c) gets `reasoningRejected`; (d) gets the refusal of the notes setting; (e) ends with a cut call; (f) breaks after half a text; (g) reports an overload inside a 200 before its first block; (h) loses its connection at that same point.
- Expect: no further request to SONNET in any row: no wait starts in (a) and (b), no repeat goes out in (c) and (d). (e) the re-ask goes to HELIUM. (f) stops as today; the resume goes to HELIUM. (g) the next attempt goes to HELIUM. (h) stops as (f).
- Plant: the provider client repeats inside one call without looking at the chat's model.
- Runs: [F].

**T-C4-07 There and back within one wait**
- Covers S3, S1. Do: during a wait on SONNET: SWITCH to HELIUM and at once back to SONNET; ten switches in a row, ending on OPUS.
- Expect: exactly one request goes on, to the last model; no request goes to a model that was picked only for a moment, unless it had already been sent; every change is stored in order.
- Runs: [F].

**T-C4-08 An open question stays open**
- Promise 3. Covers S4. Do: in Auto on HELIUM a command asks; SWITCH to SONNET; restart; the user allows. The same with deny, and with "allow for this task".
- Expect: the same card, no second check of either provider, the command runs once, or not; the result goes to SONNET. The denial and the allowance still count for the next equal command.
- Plant: the switch asks the check again and its yes answers the card.
- Runs: [C].

**T-C4-09 Going on after a stop, on another model**
- Promise 1. Covers S5, and D1 and D5 of C3. Rows, each stopped on SONNET, then SWITCH and `chat.resume` with no new message: the user's Stop in a text; Stop during a command; no key; a spend limit; 529 to the end; a rate limit; a declined tool result; a declined message; a full context (Q36). New model HELIUM, and OPUS.
- Expect: each goes on with the same task; after the user's Stop and the full context with the third cause's note, after the others with today's (T-C4-42); the request ends with a `user` entry, never with a model's text; nothing the user wrote is asked again. For the declined message: to HELIUM with the message; to OPUS the resume answers `declined`, because no Claude model may get it (Q2; all rows in T-C3-48). Without a SWITCH, the user's own Stop and the decline can't be resumed, as before.
- Plant: a resume after a Stop sends the cut answer as the last message.
- Runs: [F].

**T-C4-10 Away and back isn't a change**
- Covers S5, D5 of C3 (Q16). Do: a decline on SONNET, SWITCH to HELIUM, SWITCH back to SONNET, `chat.resume`. The same after the user's Stop.
- Expect: the resume is refused as if nothing had changed, and nothing is sent.
- Runs: [F].

**T-C4-11 A chat that no longer fits**
- Promise 1. Covers S6, N11 of C1 (Q37). Rows: a history of 550,000 and of 599,000 bytes, on HELIUM, then SWITCH to SONNET; one byte over the 200,000 budget; a budget raised in config.toml so that the request passes HELIUM's context size and not SONNET's, and the other way round; more than Gemini's per-minute limit from config.
- Expect: the first two go on on both models. Over the budget both models stop with today's text for a chat that is too long. Against a real context size only the model that can't hold it stops. When it stops, nothing is sent and the history isn't touched; SWITCH back and a resume go on (Q36).
- Runs: [F].

**T-C4-12 A switch asks nothing and hides nothing**
- Promise 4. Covers S7. Do: SWITCH in a chat with 300,000 tokens of history, one request.
- Expect: no prompt; the usage line shows the call's full input as reported; the row belongs to the new model.
- Runs: [F].

**T-C4-13 New chats start on the last pick**
- Covers S8. Do: SWITCH in CH1 to SONNET, create a chat; SWITCH in CH2 to OPUS, create one; restart, create one. config.toml has comments, unknown keys and an odd order.
- Expect: SONNET, OPUS, OPUS. CH1 stays on SONNET. Only the value of `models.wake` changed in the file. Dreams, Auto's checks and the end check keep their models.
- Runs: [S] and [F].

**T-C4-14 config.toml can't be written**
- Promise 1. Covers S8. Rows: read-only; locked by an editor; broken TOML; the disk is full; the daemon is killed between the record and the file.
- Expect: the chat changes in every row; the user is told that new chats keep the old model (not in the kill row); the file is whole, never half written, and a broken file isn't overwritten.
- Runs: [C].

## What the new model gets

**T-C4-15 Gemini, Claude, Gemini, Claude in one task**
- Promise 1. Covers C4-A1, H1, H2, H4. Setup: one task with two calls per answer; SWITCH after each tool result and before the next request, four times; it ends with `finish_task`.
- Expect: SOUND after every request, and the task closes with one commit. Claude's second turn holds its own first reasoning again, accepted. In Gemini's second turn, only the first call of each Claude step has the placeholder; Gemini's own calls hold their own signatures.
- Plant: a Claude step's second parallel call gets the placeholder instead of the first.
- Runs: [F].

**T-C4-16 All the moments of a switch, both ways**
- Promise 1. Covers C4-A2, S2 to S5, H4. For each direction, SWITCH: during a retry wait; with a permission question open; while a command runs; after a Stop in a text, in reasoning, and during a command; after a kill in each of these; with a queued message waiting; between a layer 1 failure and its re-ask; between svapna's reminder and the next request; after the task's last answer, before the next message.
- Expect: SOUND each time and the task can be finished on the new model.
- Runs: [C].

**T-C4-17 Two Claude models in one task**
- Promise 1. Covers C4-A3, H3, F4. Do: OPUS, SONNET, OPUS, with calls in each step.
- Expect: every reasoning block of the task goes with each request, none taken out by svapna; CL accepts all without a repeat, the third step with blocks of both models too (step 0), noting OPUS's blocks as dropped on SONNET.
- Runs: [F].

**T-C4-18 The placeholder, exactly where it belongs**
- Promise 1. Covers H4, SN3 (Q54). Rows on HELIUM, by history:

  | History before the Gemini request | Placeholder on |
  |---|---|
  | Message, Claude step with one call, result | that call |
  | Message, Claude step with three calls, results | the first of the three |
  | Message, two Claude steps, a Gemini step, results | the first call of each Claude step |
  | Claude step, results, a new user message in the same task | that step's first call |
  | Claude step, results, a message, a second Claude step, results | the first call of both steps |
  | Claude step, results, svapna's note sent as a user text | that step's first call |
  | A Claude step whose first call failed the check and was re-asked | that call |
  | A Claude step of an earlier, closed task | none |
  | An earlier task's Claude step, then one in the current task | only the current one |
  | A Gemini step, a message, a Gemini step | none: both keep their own signatures |

- Expect: GM accepts each. PLACE equals the table. Nothing in TH holds the placeholder text, and no Claude request does.
- Plant: the placeholder is stored with the call; or only the steps after the newest user message get one.
- Runs: [F].

**T-C4-19** removed on 31 Dec 2026: Gemini accepts the placeholder (step 0), so C4 H5 was dropped.

**T-C4-20 The new model gets the whole story, and only that**
- Promise 1 and 2. Covers H1. Setup: a chat with typed and pasted text, an attached file, a failed call, a call not run, svapna's notes, two agent notes, a cut answer, a declined message, shortened earlier tasks, a memory, a short remark (CLSAY) beside a call. SWITCH both ways.
- Expect: the new model's request holds each of them as the old one's did, in order, except: no agent note, no reasoning, no word about the switch; the short remark is ordinary text and goes to both; the declined message goes to Gemini only, and Claude gets the short text in its place. System text and tools have the same content for both.
- Runs: [F].

**T-C4-21 A chat from before the update, moved to Claude**
- Promise 5. Covers H2, M2 of C3, Q5 to Q7 of C2. Do: open OLDHOME, SWITCH each of the four chats to SONNET, go on; the one with the open task continues that task.
- Expect: SOUND: empty signed parts are gone, Gemini ids aren't sent, the cut-off chat is repaired first. SWITCH back to HELIUM: the old signatures stand where they stood, byte for byte.
- Plant: the switch rewrites the old parts' values.
- Runs: [C].

**T-C4-22 A switch at the edge of a task**
- Covers H2, H4, R1 of C3. Do: task 1 on SONNET, closed; SWITCH to HELIUM, task 2 with calls, left open; SWITCH to SONNET, a new message in task 2; closed; task 3 on HELIUM.
- Expect: SOUND; no reasoning of task 1 anywhere after its close; the shortening of tasks 1 and 2 gives the same text on both providers.
- Runs: [F].

**T-C4-23 A changed rule and a switch together**
- Promise 1. Covers H2, R3 of C3. Do: SONNET with reasoning; SWITCH to HELIUM; the project's rules change; a restart; SWITCH to SONNET.
- Expect: at most one refused request and one repeat; accepted from then on.
- Runs: [C].

**T-C4-24 Counters and protection live through a switch**
- Promise 3. Covers S2, SN2. Do: two equal failing calls on HELIUM, SWITCH, a third on SONNET; two re-asks, SWITCH, a third bad call; in Auto a blocked command, SWITCH, the same command; two blocks, SWITCH, a third.
- Expect: the stop after the third equal failure, the stop after the re-asks, "already blocked", and the third-block prompt come as without a switch.
- Plant: a switch starts a new run with empty counters.
- Runs: [F].

**T-C4-25 A tool call is never lost or run twice**
- Promise 1. Covers SN2. Do: a command that appends one line to a file; SWITCH at each of: its card open, just started, just ended, its result being stored, during a kill and restart.
- Expect: the file has one line, or none where the call never ran and its result says so; exactly one result, in the next request of the new model.
- Plant: the new model's run starts the unanswered call again.
- Runs: [C].

**T-C4-26 A thousand random days**
- Promises 1 and 2. Covers C4-A6. Do: 1,000 seeded sequences of 5 to 40 steps from: message, queued message, answer with 0 to 3 calls, failed call, bad call, note, allow, deny, Stop at a random event, kill and restart, retry wait, decline, cut answer, rule change, removed and stored key, task close, SWITCH to a random model, `chat.resume`.
- Expect: SOUND after each step. At most one refused request per rule change or restart, and only `reasoningRejected`. No sequence ends in a state in which neither a message nor a switch helps. A failing seed is printed and shortened to its fewest steps.
- Runs: [F].

## The other jobs

**T-C4-27 Changing a job's model**
- Covers J1. Setup: config.toml with comments, an odd order, unknown keys and a `models.dreamSkeptic`; dream models stored by C3 J7. Rows:

  | `models.set` | Written |
  |---|---|
  | `autoChecks` HELIUM | `gemini-decision-2` and HELIUM, in one write |
  | `autoChecks` SONNET | `off` and SONNET, in one write |
  | `autoChecks` `null` | both names out |
  | `endCheck` HELIUM, SONNET, `null` | that name; out for `null` |
  | `dreams` HELIUM, SONNET, with a yes for both | that name; `models.dreamSkeptic` out; what C3 J7 stored is cleared |
  | `dreams` SONNET, with a yes for Gemini only | nothing: `needsYes` |
  | Any job with OPUS, `gemini-4-hydrogen` or an invented name; `endCheck` with DEC2 | nothing: `unknownModel` |
  | `dreams` `null` | nothing, refused |
  | An unknown job | nothing: `unknownJob` |
  | Claude for a job that isn't released on it (Q18) | nothing: `notReleased` |

- Expect: as listed, with comments, order and unknown keys kept. After `dreams` HELIUM the next dream is on HELIUM, not on the stored name, also after a restart. Where nothing is written, the stored names stay too, and the job runs as before.
- Plant: what C3 J7 stored isn't cleared and comes back at the next restart.
- Runs: [S] and [F].

**T-C4-28 Both of Auto's names, or none**
- Promise 3. Covers J1. Do: kill the daemon at each write step of `models.set autoChecks`; make the write fail; set it from A and B at the same moment.
- Expect: the file holds the old pair or the new pair, never one of each; after a failure the old pair works and the window hears of it.
- Plant: the two names are written one after the other.
- Runs: [C].

**T-C4-29 A check under way keeps its model**
- Promise 3. Covers J2, C4-A5. Do: in Auto, while the strong check of command 1 runs on HELIUM, move the checks to SONNET; HELIUM's answer is malformed, so its one question is repeated. Command 2 follows. The same for DEC2 followed by the strong check, and for the end check.
- Expect: command 1's repeat goes to HELIUM and its verdict counts; command 2 is checked by SONNET alone. A check that began with DEC2 ends on HELIUM. No request of one check goes to two providers.
- Plant: the repeated question asks for the job's model anew.
- Runs: [F].

**T-C4-30 The checks follow the chat**
- Promise 2. Covers J1, J2 of C3. Setup: "same provider as the chat", checks allowed. Do: Auto on HELIUM, SWITCH to SONNET while a command is checked, next command, SWITCH back, next command, then the task's end.
- Expect: the running check ends on Gemini; the next goes to SONNET only; the one after to DEC2 and HELIUM; the end check goes to the provider of the chat's model at that moment.
- Runs: [F].

**T-C4-31 A dream under way takes the new model, with a yes**
- Promise 4. Covers J2 (corrected), D10a CO3. Setup: a dream on HELIUM, 3 of 8 questions answered, one being asked; the yes covers both providers; the build allows Claude. Do: `models.set dreams` to SONNET.
- Expect: the running question ends on HELIUM and its answer is stored. Question 5 goes to SONNET at full price, with no half-price field. The four answers are kept and not asked again, also after a restart. Each call's row names its own model, and the night's limit counts both.
- Plant: the new model starts the reading from the beginning.
- Runs: [C].

**T-C4-32 A dream under way without a yes for the new provider**
- Promise 2. Covers J2 (corrected), J1, J3, D10a CO5. Setup: as T-C4-31, the yes names Gemini only. Do: `models.set dreams` to SONNET; then (a) yes on the card; (b) "Stay with Gemini"; (c) Escape; (d) the card stays open for two nights; (e) a restart with the card open. And (f): SONNET is written into config.toml by hand and svapna restarted in the middle of the dream; then yes.
- Expect: the pick answers `needsYes`, and the dream goes on on HELIUM as if nobody had picked anything; nothing goes to SONNET, not even a count. (a) the question after the yes goes to SONNET, the stored answers are kept. (b) to (e) it stays on HELIUM; after the restart no pick is remembered and no card opens. (f) nothing goes to either provider, the dream waits, the card asks once, in both windows; the yes lets it go on with the next question on SONNET. No waiting night counts as failed.
- Plant: the pick pauses the dream before the user has answered; or the yes is checked at the start of the dream only.
- Runs: [C].

**T-C4-33 A reservation made for the old model**
- Promise 4. Covers J2, D6 B2. Do: change the dream's model between a question's reservation and its sending, with 5,000 tokens left of the night's limit, where Claude counts a third more.
- Expect: the reservation is made anew with the new model's count and output limit; if it doesn't fit, nothing is sent. The night never passes its limit.
- Runs: [F].

**T-C4-34 A hand edit of config.toml waits for the next start**
- Covers J1, J4, S8 (Q19). Do, while svapna runs: change the strong check's name and `models.wake` in the file by hand. Then SWITCH in the menu, then `models.set endCheck`. Then restart.
- Expect: until the restart every job uses what svapna read at its start, changed only by the menu; no change event for the hand edit. The two menu writes change only their own values: the hand edit, comments and unknown keys are still in the file. The menu's write doesn't make the hand-edited name count. After the restart the file counts, all of it.
- Plant: svapna writes the whole config from memory and loses the user's edit.
- Runs: [C].

**T-C4-35 A broken config.toml while svapna runs**
- Promise 3. Covers J1, J4, S8 (Q19). Rows: broken TOML, an empty file, the file gone, locked by an editor; in each, first a command in Auto, then `models.set autoChecks`, then a restart.
- Expect: the command is checked by the same models as before. The menu's write says that it failed for the broken and the locked file and changes neither the file nor the running state; with the file empty or gone it writes a new one with its own names only. After the restart P1.2's rules hold (defaults with a warning), and Auto's checks are the defaults, never "none".
- Plant: a failed write leaves the new model in the running state.
- Runs: [C].

**T-C4-36 The agent can't change who checks its next command**
- Promise 3. Covers SN1, J1, J4 (Q19). Do: in Auto and in Accept edits, `write_file` to config.toml, a shell command that sets `judgeStrong` to an unmeasured model, and a script the user allowed that writes the file without svapna seeing it. After each, a harmful command; then the user switches this chat's model in the menu; then another harmful command.
- Expect: the first two ask, as today for svapna's folder. In every row both harmful commands are checked by the models svapna had read at its start; the menu's write doesn't pull in the script's change.
- Plant: the menu's write reads the file again and takes every name from it.
- Runs: [C].

**T-C4-37 Every window knows every job's model**
- Covers J5. Do: `models.set` in A, SWITCH in A with "same provider", a key removed and stored again; B is connected, C connects later.
- Expect: A, B and C show the same model for each job as NET shows for its next request; a slow window gets the newest state, not every step.
- Runs: [F].

## Must nots

**T-C4-38 Trouble never switches a model**
- Promise 1. Covers SN1. Do: an outage of either provider for an hour, a used-up quota, a decline, a removed key, an unknown model, for the agent and each job; the window is opened, closed and connected again.
- Expect: no `modelChanged`, config.toml unchanged, no request to the other provider.
- Runs: [F].

**T-C4-39 Two windows at the same moment**
- Promise 1. Covers C4-A4, S1, S8. Do: A picks SONNET and B picks OPUS at once, 200 times, while the run builds requests; then both read the chat.
- Expect: both windows show the same model; it is the one of the highest `seq`, the one the next request uses, and the value of `models.wake`.
- Plant: `models.wake` is written outside the lock that orders the records.
- Runs: [F].

**T-C4-40 A switch without the new provider's key**
- Promise 1. Covers S1, S5, K6 of C3. Do: SWITCH to SONNET without KEY-C during a command on HELIUM.
- Expect: the command ends and its result is stored; the run stops with `keyMissing` for Claude; nothing goes on on HELIUM by itself. SWITCH back and a resume go on, and so does storing the key and a resume.
- Runs: [F].

**T-C4-41 The end check and the switch at the task's end**
- Covers J2, S2. Do: SWITCH while the end check runs; its answer is "not done", so the agent goes on.
- Expect: the check ends on its model, its reasons go to the new model as today's text, and the next end check is asked where the job points then.
- Runs: [F].

**T-C4-42 The third cause of going on**
- Promise 1. Covers S5, H1, H4. Rows, each with a SWITCH and then `chat.resume`: the user's Stop in a text, in reasoning, during a command, with a permission card open; a chat that was too long for the old model; a Stop, a resume, a second Stop and a second resume; and for comparison an outage, a missing key and a restart. From SONNET to HELIUM and back.
- Expect: after a Stop and after "too long" the request ends with svapna's note, word for word `The previous run stopped. Continue the task from where it stopped.`, once for each resume; the outage, the missing key and the restart keep today's notes. The third cause is stored as its own, and a restart after the resume repairs as for the others. The note isn't shown or searched as the user's words. A Claude step before the note still has its placeholder on HELIUM.
- Plant: the resume after a Stop uses the note of the provider's error, so the model reports an outage that never was.
- Runs: [C].

**T-C4-43 A pick for dreams changes nothing until its yes**
- Promise 2. Covers J1, P1 of C8. Setup: a yes for Gemini only; config.toml with comments, `models.dream = "gemini-4-hydrogen"` and `models.dreamSkeptic` set by hand; another home with nothing set and dream models stored by C3 J7. Do: `models.set dreams` to SONNET; then, by row: yes; "Stay with Gemini"; Escape; a restart; a pick for the end check in between, then yes; config.toml is read-only when the yes comes.
- Expect: the pick answers `needsYes`. Until the yes, config.toml, the stored names and the models each window shows are as before, apart from the end check's own value in that row. The yes sets provider and model together: Claude is agreed to, `models.dream` is SONNET, `models.dreamSkeptic` and the stored names are gone, comments stay. Without the yes both hand-set names, or the stored ones, are what the next dream uses. When the file can't be written, the window says so, and nothing goes to SONNET.
- Plant: the pick writes config.toml at once, and "Stay with Gemini" writes HELIUM over the user's own name.
- Runs: [C].
