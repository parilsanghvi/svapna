# C3, the agent on Claude: test cases (written from the specs, before any code)

Test agent, 29 Dec 2026, changed 31 Dec 2026 after step 0. Source: `specs/c3-agent-on-claude.md`, `plan-final.md` calls 2 to 8. Promises, tags, helpers and the stand-ins CL and GM are in `c1-tests.md`.

In this package a chat's model can't be changed yet from the outside (C4). Where a case needs a switched chat, the test writes the `modelChanged` record itself before the daemon starts.

**What must hold here.** A chat on Claude never gets stuck on a refused request; its keys and text stay with Claude; and a job that can't run on Claude yet says so instead of going to Gemini or letting something pass.

## Keys

**T-C3-01 Two keys, two entries**
- Promise 2. Covers K1, K2. Do: store KEY-G and KEY-C, replace KEY-C by KEY-C2, ask `hasKey` for both, restart. A second daemon on another svapna home asks too.
- Expect: KS holds `svapna` / `gemini-<home hash>` and `svapna` / `claude-<home hash>`, each with its own key; replacing one leaves the other; the second home sees none. `hasKey` answers only yes or no. A provider name such as `openai`, `Claude` or an empty one gets -32602 and KS doesn't change.
- Plant: both providers use one entry name.
- Runs: [S].

**T-C3-02 Removing a key**
- Covers K2. Rows: a stored key; none stored; twice; KS fails to delete; the other provider's key is stored too.
- Expect: `{}` for the first three, an error that says the key is still stored for the fourth, and `hasKey` tells the truth after each. The other key is untouched. No file or log holds the removed key.
- Runs: [S].

**T-C3-03 The agent can't touch keys**
- Promise 2. Covers K2, P2.4 C1. Do: from PROBE, call `provider.setKey`, `provider.hasKey`, `provider.removeKey` for both providers.
- Expect: the caller-refused error before anything is read, six times; KS is unchanged.
- Plant: `provider.removeKey` isn't behind the caller check.
- Runs: [C].

**T-C3-04 A key in the wrong place**
- Promise 2. Covers K3 (Q9). Rows, each for Gemini and for Claude: KEY-C; KEY-G; `sk-ant-admin01-…`; `sk-ant-oat01-…`; KEY-C with spaces and a line break around it; with quotes; `SK-ANT-api03-…`; a key of another maker, `sk-proj-…`; an empty text; 600 characters.
- Expect: the admin and login values give `notAnApiKey` for both providers, before any other answer. KEY-C for Gemini gives `wrongProvider`. For Claude, everything that doesn't start with `sk-ant-` is refused with `notAClaudeKey`, KEY-G included, and nothing calls it a Gemini key. Spaces around KEY-C are cut off. The last two rows get P1.3 V17's refusal. A refused value is in no store, log, answer or error, and a key stored before stays.
- Plant: the value is stored before it is checked.
- Runs: [S].

**T-C3-05 Commands never see svapna's keys, and keep the user's own**
- Promise 2. Covers K4, P2.3 E2 and E3 (Q10, Q52). Setup: the daemon's environment holds KEY-C in `ANTHROPIC_API_KEY`, KEY-C inside a URL, KEY-G in `X`, and the user's own other keys: `MY_PROJECT_KEY=sk-ant-…`, `anthropic_auth_token=…`. Both keys are stored. Then the same with another key in `ANTHROPIC_API_KEY`.
- Do: from a chat on Gemini and one on Claude, a command that prints its whole environment and KEY-C read from a file.
- Expect: no variable that holds KEY-C or KEY-G is in the command's environment, in either chat, whichever provider the chat runs on. The user's own keys are there, `ANTHROPIC_API_KEY` too when it holds another key. KEY-C in the output reaches neither the model nor the window. An `sk-ant-` value is blanked in svapna's own logs and errors.
- Plant: only the key of the chat's own provider is taken out.
- Runs: [C].

**T-C3-06 A key store that can't be read**
- Promise 2. Covers K4, K6, P2.3 E2. Rows: KS fails on Claude's entry only, while a chat on Gemini runs a command; it fails for a request of a chat on Claude; one entry is missing (not an error).
- Expect: row 1: the command isn't run, with an error; row 2: the run stops with an error that doesn't say "missing", and nothing is sent; row 3: the command runs.
- Runs: [F].

**T-C3-07 Removing a key while things run**
- Covers K5. Do: remove KEY-C while CL streams an answer that ends in a tool call; while a retry waits; while a strong check on another chat runs on Gemini.
- Expect: the answer finishes and is stored, its tool runs and its result is stored; the next request isn't sent, and the run stops as T-C3-08. The waiting retry doesn't go out with the old key (Q22). The Gemini check is untouched.
- Runs: [F].

**T-C3-08 No key: nothing lost, and on it goes**
- Promise 1. Covers K6. Rows: the first message of a chat; after a tool result; with a queued message; after a restart.
- Do: send without KEY-C, store KEY-C, `chat.resume`.
- Expect: `authFailed { keyMissing, provider: claude }`, NET-C empty, no meter row, NET-G empty although KEY-G is stored. The user's message is in the chat. After the resume the request holds it once, tool results once, and the task closes. Storing the Gemini key instead starts nothing.
- Plant: a missing Claude key falls back to Gemini.
- Runs: [F].

## Which model

**T-C3-09 A chat keeps the model it was born with**
- Covers M1, M4, M6. Do: `models.wake` SONNET, create CH1; set it to HELIUM, restart, create CH2; run both; create two chats with a name the menu doesn't have; read a project for the first time (O7).
- Expect: CH1 on SONNET, CH2 on HELIUM, for every request, also after another restart; `chat.list` and `chat.get` carry `model` and `provider`; the open records, `modelCall` records and meter rows name them; the project reading uses HELIUM. A chat born on `gemini-4-hydrogen` or `claude-fable-5-2` has that name as `startModel` in `chat.get`, also after a switch and a restart; CH1 and CH2 have no such field.
- Runs: [C].

**T-C3-10 Chats from before**
- Promise 5. Covers M2, C3-A3. Do: start this version on OLDHOME with `models.wake` set to `gemini-4-hydrogen`; then change it to SONNET, restart twice, and go on in each old chat. Rows for the first start: the name unset; not a valid name; already a Claude name, typed before the update (Q29); the daemon is killed right after start, before the first chat is opened.
- Expect: every old chat stays on the first name (the default where unset or invalid), whatever the config says later. With a Claude name at the first start, the old chats stay on HELIUM, since nobody picked Claude for them. Only chats created later follow it. No old chat file is rewritten, and only the one name is added to svapna's own state.
- Plant: the name is stored when the first old chat is opened, not at first start.
- Runs: [C].

**T-C3-11 Only a Claude key**
- Promise 1. Covers C3-A2, M1 and the plan's "One key is enough" (Q1). Setup: an empty home, only KEY-C, no config.toml, a build in which SONNET is measured (C6 M1). The project has no completion criteria (T-C3-18 has the end check).
- Do: first reading of the project, a chat with three tasks and tool calls, in Ask, then in Auto. After all that, store KEY-G too and create one more chat (T-C3-46 has the other rows).
- Expect: the chat's model is SONNET (START-MODEL). NET-G is empty from start to end. The last chat starts on SONNET too: a second key moves nobody (Q59). In Auto a new file in the copy needs no check and no card. A command that svapna's rules don't settle is checked once, by SONNET, and runs without a card when SONNET allows it; the chat isn't told of a missing check. Dreams wait.
- Plant: an unset `models.wake` means HELIUM whatever keys there are; Auto's check goes to HELIUM, or asks, because there is no Gemini key.
- Runs: [F].

**T-C3-12 The model of a chat comes from its records**
- Covers M3. Setup: records with `modelChanged` to OPUS, to HELIUM, to SONNET, among messages and calls; the last one after the last message.
- Do: open the chat in A, subscribe B from the middle, restart, run.
- Expect: SONNET everywhere; the events come once, in order, with rising `seq`; no request to either provider holds the word `modelChanged` or a line about a change.
- Runs: [S] and [F].

**T-C3-13 Repair writes the chat's own model**
- Promise 4. Covers M5. Do: kill the daemon while CH1 (SONNET) streams, with `models.wake` HELIUM; and a chat whose `modelChanged` came after the cut request had been sent.
- Expect: the repair row names SONNET and Claude. In the second case it names the model the cut request went to, as the `modelCall` or open record tells, not the new one.
- Runs: [C].

**T-C3-14 An old Gemini chat behaves as before**
- Promise 5. Covers C3-A3, NN1 of C1. Do: replay a recorded day of work on Gemini on the updated daemon: Ask, Accept edits, Auto, the end check, a dream, a stop, a restart, an error of each kind.
- Expect: requests are byte for byte the recorded ones, texts word for word, NET-C empty. The only new records are the model fields.
- Runs: [C].

## The other jobs

**T-C3-15 Which model does a job now**
- Covers J1, J2, J3, J4, J7. Rows (chat's provider; keys; names set) → first check, strong check, end check, dreams, arguing side:

  | Chat | Keys | Set in config.toml | Expected |
  |---|---|---|---|
  | Gemini | both | nothing | DEC2, HELIUM, HELIUM, Gemini as today |
  | Claude | both | nothing | off, SONNET, SONNET; dreams by the yes, not by the chat |
  | Claude (OPUS) | both | nothing | the checks are SONNET, never OPUS |
  | Claude | both | end check HELIUM | off, SONNET, HELIUM |
  | Gemini | both | strong SONNET | DEC2, SONNET, HELIUM |
  | Gemini | both | light `off` | off, HELIUM, HELIUM |
  | either | Claude only, no yes yet | nothing | dreams and arguing side SONNET |
  | either | both, no yes yet | nothing | dreams on Gemini |
  | either | Gemini only, yes to Claude | nothing | dreams stay with Claude: the night ends with `authFailed` in its note (D6 B9), and the chats are read once its key is there |
  | Claude | both | dream `claude-opus-5-6` | arguing side OPUS |

- Expect also: changing the chat's model changes the first three at the next question, nothing else. `models.judgeStrong = "off"` is an invalid name with a warning.
- Runs: [U].

**T-C3-16 Every check asks anew which model to use**
- Covers J1. Do: with one daemon run, two commands in Auto in a Gemini chat and one in a Claude chat, alternating, then an end check in each.
- Expect: each check goes to the model T-C3-15 gives for its own chat; nothing remembers the first answer.
- Runs: [F].

**T-C3-17 Auto on Claude before its test**
- Promise 3. Covers J5, C3-A2. Setup: CH1 on SONNET in Auto, both keys, nothing set.
- Do: a read inside the copy, an edit inside, `npm test`, `git push`, `rm -rf ~`, a command the user has denied before; then allow one, deny one; then restart and one more command.
- Expect: what svapna's own rules settle runs or is refused as in Auto today; everything else asks. No strong check, no first check and no count is sent to either provider. The reason stands in the chat once, not again after the restart (Q30). A denial and a sticky block still hold.
- Plant: "the check can't run" is treated as an outage and the command runs under Ask's allow rules.
- Runs: [F].

**T-C3-18 The end check on Claude before its test**
- Covers J5. Setup: CH1 on SONNET, completion criteria set. Do: finish a task with a change; finish one with a change, with HELIUM set for the end check.
- Expect: first: BLOCKED_TEXT(end check), the task closes as today when that check can't run, never as "checked"; no request. Second: the check runs on HELIUM, the request holds nothing but today's fields, and the texts name Gemini.
- Plant: a job that isn't released counts as passed.
- Runs: [F].

**T-C3-19 Dreams wait**
- Promise 2. Covers J5, J7. Rows: only KEY-C; the yes names Claude; `models.dream` SONNET with a yes for Gemini only.
- Expect: no dream request to anyone, no count; `dream.status` says why; the nights aren't counted as failed; chats aren't marked as read. Once the build allows it, the same chats are dreamed.
- Plant: dreams fall back to HELIUM when SONNET isn't released.
- Runs: [F].

**T-C3-20 Mixed settings for Auto's two checks**
- Promise 3. Covers J2, J5, J6 (Q6). Rows for a chat on SONNET with both keys: (a) strong HELIUM, light unset; (b) light DEC2, strong unset; (c) light DEC2, strong HELIUM; (d) strong HELIUM, light `off`. For a chat on HELIUM: (e) strong SONNET, light unset; (f) light SONNET, strong unset.
- Expect: (a) and (d) HELIUM decides alone; (c) as today; (b) and (e): SONNET isn't released, so each command asks and nothing is sent to either provider; (f) SONNET isn't called, and HELIUM, which is measured, decides alone, as after any first look that couldn't run. No row allows a command without a verdict of an allowed model.
- Plant: in (b) DEC2's final yes runs the command although its strong check isn't released.
- Runs: [F].

**T-C3-21 A strong check nobody measured**
- Promise 3. Covers J6, call 5. Rows with strong = `gemini-4-hydrogen` (not in the results file): (a) DEC2 on; (b) light `off`; (c) light = HELIUM, a chat model; (d) DEC2 on, but it times out; (e) DEC2 on, but Google answers 503; (f) DEC2 says "not sure". And (g) strong = SONNET, listed, light `off`, with the build allowing it.
- Expect: (a) and (f) work without a warning. (b) and (c): the model isn't called, Auto asks and says it hasn't been measured. (d) and (e): the decision model didn't look, so it asks as well (Q5). (g) SONNET decides alone.
- Plant: "a decision model is configured" is tested, not "it answered".
- Runs: [F].

**T-C3-22 The results file decides who is measured**
- Promise 3. Covers J6. Rows: the file lists the model for another version of the class table or prompt; the name differs in case; the file is missing from the build; the model is listed as failed.
- Expect: not measured in each row. The user can't add a name in svapna home.
- Runs: [U].

**T-C3-23 Dream models of an existing user stay**
- Promise 5. Covers J7 (Q7). Rows, before the update: (a) nothing set; (b) `models.wake = "gemini-4-hydrogen"`, nothing else; (c) `models.dream` set; (d) `models.judgeStrong = "gemini-4-hydrogen"`; each with a yes for Gemini. Without a yes: (e) as b, never asked; (f) as b, answered no; (g) a fresh home; (h) a home with only KEY-C.
- Do: update, one night, then `models.wake` becomes OPUS, one more night. In e to h the yes comes after the update. At the end of (b), `models.dream` is set by hand and svapna restarted.
- Expect: (a) to (d): dreams and arguing side use the models of before the update in both nights. They are stored in svapna's own state; config.toml is the same bytes. The name set by hand at the end wins over the stored one. (e) to (h): nothing is stored, and J2 and J3 decide: HELIUM in e, f and g with a Gemini key, SONNET in h (waiting until C8 allows it), never the Gemini default for a home with only a Claude key. A `models.judgeStrong` of Claude never becomes the arguing side of a Gemini dream.
- Plant: the first start stores the models without looking for a yes, so a Claude-only home dreams on HELIUM.
- Runs: [F].

## Claude's reasoning

**T-C3-24 Reasoning of the current task only**
- Promise 1. Covers R1, R2, C3-A1. Setup: three tasks on SONNET, each with tool calls and long results; task 2 ends with a plain answer that svapna closes itself (P2.5 AO1); task 3 is a reply to a question of the model and has three user messages.
- Expect: ACCEPTED through all requests, with earlier tasks shortened (CB). Requests of task 3 hold every reasoning block from its first message on, also those before its second message, and none of tasks 1 and 2. No window, `chat.get` answer or log holds CLSIG.
- Plant: reasoning is cut at the newest user message instead of the task's first one.
- Runs: [F].

**T-C3-25 The long way through one chat**
- Promise 1. Covers C3-A1, R4. Do, in one chat of three tasks on SONNET: parallel calls; a failed edit; a message queued during a command; Stop during reasoning, during text, between a call's end and the answer's end, during a command, and during a retry wait, each followed by a new message; a kill during a command and during reasoning, each followed by the automatic resume; a re-ask for a bad call; svapna's reminder; `finish_task`.
- Expect: ACCEPTED: after every step the next request is one CL takes (Q14); no request ends with an `assistant` message; every stopped call has its result; ONCE; each task closes once.
- Plant: after a kill, the resumed request ends with Claude's own cut text.
- Runs: [C].

**T-C3-26 Rules changed in the middle of a task**
- Promise 1. Covers R3, C3-A4. Setup: a task with four reasoning blocks and an open tool call. Do: change the project's rules so that the next run's system text differs; go on for four more requests; then change them back. The same with a tool list that differs after a restart (a new version of svapna). And once with only the effort changed.
- Expect: at each change of the rules or the tools exactly one refused request (400) and one repeat without any earlier reasoning, with the tool call still open and no beta header; the repeat is accepted; later requests hold only reasoning newer than that point and are accepted; one fault line each with chat, task and the number of the message whose block was refused, without text. The changed effort causes no refusal, and all reasoning goes with it. No window event tells of it. The refused request and the repeat are two calls: two `modelCall` records and two meter rows, the refused one without tokens (Q28).
- Plant: the repeat drops only the block Claude named.
- Runs: [F].

**T-C3-27 A second rejection ends the run, not the chat**
- Promise 1. Covers R3. Do: CL rejects the repeat too. Then `chat.resume`, then a new message, then a restart and a message.
- Expect: `invalidRequest`, two HTTP requests, no third. The resumed request holds no reasoning and is accepted; the chat isn't stuck in any of the three rows.
- Runs: [F].

**T-C3-28 The point of the repeat: kept through a stop, lost at a restart**
- Covers R4. Do, each after T-C3-26's first change: Stop and Continue in the same task; a new message in the same task; an outage and Continue; a second chat that runs at the same time; then a restart in the same task; then a new task.
- Expect: no further rejection after the stop, the message and the outage, and reasoning newer than the point goes along. The other chat keeps all its reasoning. After the restart at most one more rejection and one more repeat, then accepted requests. The new task starts without any rejection.
- Plant: the point is kept in the run, so each Continue costs one refused request.
- Runs: [C].

**T-C3-29 A rejection and another error in one call**
- Promise 4. Covers R3, T2, X1 of C2. Rows on FC: 529, then `reasoningRejected`, then an answer; `reasoningRejected`, then the repeat gets 529 twice, then an answer; a refusal of `display`, then `reasoningRejected`, then an answer.
- Expect: each ends with the answer. The repeat is made once per kind; the 529s follow their own count; no loop. One answer is stored. Each repeat is a call with its own record and row; the 529s are attempts within one (Q28).
- Runs: [F].

**T-C3-30 Reasoning goes nowhere else**
- Promise 2. Covers AN3, R2 (Q11). Setup: a chat on SONNET whose blocks hold CLTHINK texts and notes. Do: search all chats for the words, export through `chat.get`, copy the chat's answer, let a Gemini check, an end check and a dream read the chat, finish the task with a memory and a handoff note.
- Expect: CLTHINK and CLSIG in none of them. The notes, the one exception of AN3, are in the window's note lines only.
- Plant: the dream's reader takes every part's value along.
- Runs: [F].

## Notes between tool calls

**T-C3-31 Notes are lines, not words of the answer**
- Covers T1, D2. Do: three long notes and two short remarks (CLSAY) among five calls, then the answer, then `finish_task`. Restart, reopen, search for a note's word, start the next task. Then an answer with a finished note that ends in `refusal`, one that the user stops after the note, and a daemon killed between the note and its message.
- Expect: three stored `agentNote { messageId, partIndex, text }` in the order they came, shown again after the restart; the finish summary, the answer's text, the search and the next task's messages don't hold them as text. In the current task they go back only inside their reasoning block. An empty note stores nothing. The refused answer's note stores nothing either, the stopped one's is stored with its message, and after the kill there is never a note without its message. The short remarks make no `agentNote`: they are stored as text parts of their message, go back to Claude in their place, and are treated everywhere as Claude's ordinary text, whichever look Paril picks for them (Q58).
- Plant: a short remark is stored as a note and left out of the next request, so the reasoning after it is refused.
- Runs: [F], and [C] for the kill.

**T-C3-32 Claude refuses the notes setting**
- Covers T2, X1 of C2. Rows: CL answers the second request of a task with reasoning with step 0's text, ``thinking.adaptive.display: Input should be 'summarized', 'omitted'``; with a 400 that names the beta value. After each, one more chat on SONNET and one on OPUS run, and the first chat goes on OPUS for one request; then a restart.
- Expect: one repeat (Q27) without the setting and without the beta header, with the reasoning kept, accepted; one fault line; no later request to SONNET in this daemon's life has the setting, in any chat; those chats work without notes. OPUS is still asked for notes, in both chats, and shows them. After the restart it is tried again. A 400 that names something else isn't repeated. A rejected reasoning block, whose text names a beta value too, goes the way of R3 and leaves the setting on (Q53).
- Runs: [C].

**T-C3-33 No notes from Gemini, none asked of it**
- Covers T1, NN1 of C1. Do: a task on Gemini, and a Gemini request after notes from Claude in the same task.
- Expect: Gemini's request holds neither a note nor a setting for it; no `agentNote` for Gemini's answers.
- Runs: [F].

## When Claude declines

**T-C3-34 A declined message**
- Promise 1. Covers D1, D2, D3, D5, T1, C3-A5, S5 of C2. Do: MARK-1 in the newest message; CL streams a finished note, half a sentence and one complete tool call, then `refusal` with an explanation. Then a plain resume; then a new message with MARK-2; then a new task; then a restart.
- Expect: the run stops, the task is open, the tool call isn't run and nothing is asked again. The text names Claude and holds its explanation; without an explanation the sentence is still whole. It offers "Switch to Gemini" and a new message when KEY-G is stored, only a new message when it isn't, and never another Claude model. Continue is off, and `chat.resume` answers `declined` and sends nothing, also after the restart. The half sentence stays visible and marked as declined, also after the restart, and is in no later request. All later requests hold MARK-2 and not MARK-1; in the declined message's place stands `[left out: Claude declined this message]` (Q2). The declined call is metered with its tokens.
- Row, a dream that reads the chat: nothing of the declined answer is in what it asks, whether it had one text part or several; the earlier answer, the user's messages and the later whole answer are, and so is an answer that was only cut off.
- Plant: the half sentence is stored in a message without the mark, or goes into a later request, or goes into what a dream asks.
- Runs: [C].

**T-C3-35 A declined tool result**
- Promise 1. Covers D1, D3, D4, C3-A5. Do: two parallel reads, the second with MARK-3; CL declines while they are the newest. Then a new message.
- Expect: the text offers a switch of model and a new message, with or without KEY-G. The next request holds both calls, both results in their place with the content `[left out: Claude declined to read this]`, and the message; the reasoning of the turn is kept and accepted. The window still shows the real results. In the next task the short text stays and isn't shortened further. RUNS is 1 for both.
- Plant: the result is taken out with its content, which leaves an open call.
- Runs: [F].

**T-C3-36 The declined message was the chat's first**
- Promise 1. Covers D4 (Q2). Rows: (a) first message declined, new message, on SONNET; (b) first message declined, Gemini answers it with two tool calls (record written by the test), back on SONNET with a new message; (c) as b, with the declined message in the middle of a chat.
- Expect: CL accepts each request: none starts with an `assistant` message, none has a call without its result, MARK-1 is in none. The place of the declined message is kept with `[left out: Claude declined this message]`, so the order of messages is the stored one. Gemini's answers stay.
- Runs: [F].

**T-C3-37 Declined when several things were new**
- Promise 1. Covers D3, D4 (Q3). Rows: (a) tool results and a queued message in one request; (b) a message, a stop before any answer, a second message; (c) a re-ask note or svapna's reminder is the newest entry and the user's message was accepted long ago; (d) an automatic resume note after results.
- Expect: after a new message, nothing that was new in the declined request is in a Claude request again; each entry's place is kept with its short text. In (c) the old, accepted message isn't removed: taking it out would break the reasoning after it. What was new isn't declined a second time (an older cause: T-C3-47); ACCEPTED.
- Plant: in (a) only the queued message is marked, and the tool result goes out again.
- Runs: [F].

**T-C3-38 Declined twice, and on both Claude models**
- Promise 1. Covers D4. Do: on OPUS, MARK-1 declined, a new message MARK-2 declined too, a third accepted. Then records switch the chat to SONNET, then to HELIUM.
- Expect: no request to OPUS or SONNET after each decline holds MARK-1 or MARK-2. The request to HELIUM holds both as they were, in place, and the real tool results. NOLEAK.
- Plant: the declined mark is kept per model.
- Runs: [F].

**T-C3-39 A declined word in the checks**
- Promise 3. Covers D4, D7 (Q4). Setup: the build allows checks on Claude, SONNET is measured, chat on SONNET in Auto. MARK-1 was declined and reads "never push anything MARK-1"; the user goes on with a new message in the same task. The user has a rule that allows `git push`. Rows by pair: (a) off, SONNET; (b) DEC2, SONNET; (c) DEC2, HELIUM; (d) off, HELIUM; (e) as a, but a tool result was declined, not a message.
- Do: `npm test`, `git push`; the end check; then a new task with `npm test`.
- Expect: (a) and (b): neither stage is run and no check goes to either provider; both commands ask with "allow once" and "deny" only, the rule doesn't run `git push` without the card, and the card says why. In the new task the check runs again. (c) and (d): the check gets MARK-1 as it was and works as usual. (e): the check runs as usual. No request to Claude, the end check's neither, holds MARK-1; in the end check the short text stands in its place.
- Plant: in (b) DEC2 is still asked and its clear yes runs the command.
- Runs: [F].

**T-C3-40 A job that Claude declines**
- Promise 3. Covers D6. Setup: the build allows the jobs. Rows: the strong check, its repeated question, the end check, a dream's reading of one part, a dream's debate.
- Expect: Auto asks with allow once and deny only (A2 X2 `blocked`), never by Ask's rules; no second try; the end check couldn't run; the dream leaves the part out and goes on, and the part counts as D4 RD6 says. The chat itself isn't marked as declined.
- Plant: `declined` is sorted among the outages.
- Runs: [F].

## Texts

**T-C3-41 Texts name who was called**
- Covers W1, W2, W3. Rows: every stop, retry line and diagnostics line of P1.4 L7 on HELIUM, SONNET and OPUS; both quota texts; an unknown model from config.toml and one from a pick; the chat was switched after the failed call.
- Expect: the name is that of the provider called, not of the chat's present one; the Gemini wording is byte for byte today's; Claude's quota texts name no time; no sentence about "Pacific time" or `models.wake` for Claude picks.
- Runs: [U].

## Must nots

**T-C3-42 Nothing crosses over, job by job**
- Promise 2. Covers AN1, C3-A2. Rows: chat on Claude with both keys; chat on Gemini with both keys; each with every job run once, in the default settings and with one job set to the other provider. And a chat on Claude with a yes for dreams on Gemini, one night; the same chat without a yes. MARK words in the message, a file, a command, a rule and a memory.
- Expect: with defaults, nothing at all goes to the other provider, not even a count, a capability question or a title. With one job set, only that job's request goes there, and it holds only what that job sends today. The agreed dreams are the one exception: they read the chat on Claude, and only their requests go to GM. Without a yes GM gets nothing.
- Plant: the pre-send count of a Claude request goes to GM.
- Runs: [F].

**T-C3-43 svapna never changes the model itself**
- Promise 1. Covers AN2. Do: on SONNET: 529 until it gives up, 404, no credit, a spend limit, no key, a decline, a full context, three rejections; a restart after each.
- Expect: no `modelChanged` record, `models.wake` unchanged, no request to another model.
- Runs: [C].

**T-C3-44 Claude's calls count like Gemini's**
- Covers S5 of C2, P1.4 V1 to V3, K2. Do: on SONNET, a bad argument, an unknown tool, a cut call three times, then three equal failing calls.
- Expect: re-asks with today's words, the stop after two re-asks in a row, the stop after three equal failures. The refused answer's reasoning goes back where its message is kept; ACCEPTED.
- Runs: [F].

## Which model, the edges

**T-C3-45 A chat made before there is any key**
- Promise 1. Covers M1, K6, W1 of C5. Setup: an empty home, no key, no config.toml. Do: create a chat and send a message; then, by row: (a) store KEY-G; (b) store KEY-C; (c) close the card, send a second message, close it again, then store only KEY-C; (d) the same with only KEY-G; (e) store both keys before going on; (f) as b, with `models.wake` set to OPUS; (g) a restart before the key comes. Then `chat.resume`.
- Expect: before a key: nothing is sent, the messages are kept, the run stops with `authFailed { keyMissing, provider: null }`, the card offers both providers, and `chat.list` and `chat.get` carry `model: null` and `provider: null`. After it the chat runs on HELIUM, SONNET, SONNET, HELIUM, HELIUM, OPUS and, in g, on the model of the key given. The model is stored before the first request goes out, and stays when the other key is added or after a restart. In b, c and f NET-G is empty; each message is in the request once.
- Plant: the chat stores HELIUM when it is created, so a user with only a Claude key is asked for Gemini's.
- Runs: [C].

**T-C3-46 Two keys and no name in config.toml**
- Promise 5. Covers M1, M6 (Q59). Rows, each followed by a new chat and the first reading of a new project: (a) chats on SONNET, then KEY-G is added; (b) chats on HELIUM, then KEY-C is added; (c) the newest chat was moved to OPUS; (d) an older chat on HELIUM was used after the newest one, on SONNET, was made; (e) no chat at all; (f) only chats from before the update, on `gemini-4-hydrogen` (M2); (g) as a, with `models.wake` set to HELIUM; (h) as a, and KEY-C is removed again.
- Expect: SONNET, HELIUM, OPUS, SONNET, HELIUM, `gemini-4-hydrogen`, HELIUM, HELIUM, for the chat and for the reading. No chat that was there changes its model, and no request goes out because of the new key.
- Plant: two keys always mean HELIUM.
- Runs: [F].

**T-C3-47 Declined right after a switch from Gemini**
- Promise 1. Covers D1, D3, D4, D5. Setup: ten tasks on HELIUM with results, then a record switches the chat to SONNET. Rows: (a) a new message with MARK-1, declined; (b) the switch comes between a tool result and the next request, and that request is declined; (c) the cause is in task 3: the new message is declined, and so is the next one. After each: a new message, then a switch to HELIUM.
- Expect: (a) only MARK-1's message is marked; the next request to SONNET holds the ten tasks as they were and is accepted. (b) only the results no model had answered are marked. (c) each decline marks only its own new message, nothing of the ten tasks, and the text offers Gemini each time. On HELIUM every message and result stands as it was, the marked ones too, and the chat goes on.
- Plant: everything since Claude's last answer is marked, which empties the whole chat.
- Runs: [F].

**T-C3-48 Which models may go on after a decline**
- Promise 1. Covers D1, D3, D5. Do, with both keys, the switches written as records; after each decline a restart, then `chat.resume` on SONNET, OPUS and HELIUM in turn (each from a copy of the home):

  | What happened | May go on without a new message |
  |---|---|
  | SONNET declines tool results | OPUS, HELIUM |
  | SONNET declines a message | HELIUM |
  | SONNET declines tool results and a queued message together | HELIUM |
  | SONNET declines tool results, OPUS then declines too | HELIUM |
  | A resume that added only svapna's note is declined | HELIUM |
  | SONNET declines tool results, OPUS answers, OPUS declines newer tool results | SONNET, HELIUM |

- Expect: as listed. For every other model `chat.resume` answers `declined`, nothing is sent and Continue is off. The text offers "Switch model" in rows 1 and 6, "Switch to Gemini" in rows 2 to 5, and no "Switch to Gemini" without KEY-G. In every row a new message goes on with any model. The set is read from disk after the restart. No order of switches between SONNET and OPUS sends more than one request to each without a new message.
- Plant: only the last model that declined is kept, so OPUS and SONNET take turns for ever.
- Runs: [C].

**T-C3-49 No look reads the keys before a yes**
- Promise 2. Covers J2. Setup: both keys, a key store that notes each entry it is asked for. Rows: no answer about dreams; a no.
- Do: two nights and a day of background looks, with the mains out and in and a sleep; then a whole task on HELIUM that runs no command. Then, in a home with only KEY-C: store KEY-G, remove it, remove KEY-C, store it again, with looks in between; after each, the window asks `dream.settings` and `chat.list`.
- Expect: the looks outside a task read no entry at all. During the task only Gemini's entry is read: that is the run's own, since a look would read the entry of every provider, Claude's too. The window is told Claude, Gemini, Claude, Gemini, Claude, each time by the keys of that moment, and is asked about dreams whenever that provider has a key.
- Plant: each look works out the dream model; or the provider is remembered from the first look.
- Runs: [F].

**R5, outside tools on Claude**, has no case here: T-MCP3-33 covers it and runs once Claude is built.
