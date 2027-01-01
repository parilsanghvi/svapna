# Spec C4: switching at any time (step 4 of the Claude plan)

**Approved by Paril, 29 Dec 2026** (plan: https://claude.ai/artifact/B5dSK3pFYCqrS62Mkds8Pv): "I should be able to swap out anything anytime". Builds on [C3](claude3-agent.md). Test cases: [claude4-switching-tests.md](claude4-switching-tests.md).

## What this package delivers

A chat's model can change between any two requests, also in the middle of a task. The other jobs change without a restart.

## The chat's model

- **S1 `chat.setModel { chatId, model }`** works at any time. It stores `modelChanged` and answers `{}`; the current model again stores nothing. Errors: `unknownChat`, `unknownModel` (neither a name the menu offers nor the model this chat started on, C5 W2). A process svapna started can't call it. Two windows: the last write wins, as for the mode.
- **S2** The run reads the chat's model when it builds each request, not once at its start. A request already sent is finished by the model it went to.
- **S3 Waiting to retry.** While a request waits for its next attempt and no byte of an answer has arrived, a change of model ends the wait at once, drops the request and builds a new one for the new model, with a fresh count of attempts. The chat shows that it moved on. A change to the same provider's other model does the same. If the request was still on its way at the switch and then fails, no wait and no repeat starts for the old model: the next attempt goes to the new one, provided nothing of the answer had gone out (C2 CN4).
- **S4 A permission question** stays open and is judged no second time. The user's answer and the tool's result go to the new model.
- **S5 A stopped task** (a stop, a missing key, a spent quota, a decline, a provider that is down) or a chat that was too long for the model goes on with `chat.resume` after a change of model, without a new message. After a decline, C3 D5 decides. `chat.resume` gets a third cause beside the restart and the provider's error, for a user's stop and a chat that was too long, with its own note to the model: "The previous run stopped. Continue the task from where it stopped." (amends P1.5 R3 and P1.6 I8).
- **S6** svapna checks that the request fits the new model (C1 N11). If not, the run stops with today's text for a chat that is too long, and the user can switch back.
- **S7** The first request after a change is sent as any other; svapna shows the usage as it comes. No confirmation is asked.
- **S8 New chats.** `chat.setModel` also writes `models.wake`, so the next new chat starts on the model picked last. If config.toml can't be written, the chat still changes, and the window says that new chats keep the old model.

## What the new model gets

- **H1** The whole conversation as stored: messages, tool calls, results, svapna's notes. Not: the other provider's reasoning, and nothing about the change itself.
- **H2 To Claude.** No extra step. Reasoning Claude itself wrote earlier in this task is sent again (C3 R1), also after some answers from Gemini in between; if Claude rejects it, C3 R3 applies.
- **H3 Between Claude models.** All reasoning of the task is sent; Claude's API drops what a model can't read.
- **H4 To Gemini.** Gemini answers 400 when the first tool call of a step in the running turn has no signature of its own. For every step of the current task that another provider made, the first call gets the placeholder Google documents, `skip_thought_signature_validator`, also when a user message or a note of svapna's came after it. (Step 0: accepted by `gemini-helium` on every such step, before and after a new user text, also with two calls in one step; without it, 400. So svapna needn't know where Gemini thinks the turn starts.) Calls of earlier tasks get none. A call Gemini made keeps its own signature.
- **H5** Dropped: it was the way out if Gemini had refused the placeholder.
- **H6** Dropped with H4's rule: the start of Gemini's running turn is no longer needed.

## The other jobs

- **J1 `models.set { job, model }`** sets the model of `autoChecks`, `endCheck` or `dreams`, or `null` for "same provider as the chat" (`dreams` takes no `null`). Errors: `unknownJob`, `unknownModel`, `notReleased` (C3 J5), `needsYes`; then nothing is written. A process svapna started can't call it. It writes config.toml with the user's comments kept, and holds from the next check, or a dream's next question, on. `autoChecks` writes both of Auto's names in one write. `dreams` also takes `models.dreamSkeptic` out, so one line in the menu means one provider; it also clears what C3 J7 stored. A provider without the user's yes is refused with `needsYes` and nothing is written: the window then opens the dreams card, and only its yes sets provider and model together (C8 P1). For each job only the default model of each provider is taken (C3 J3), or `null` for the two checks; other names can be set in config.toml. `autoChecks` writes `gemini-decision-2` and the strong default for Gemini, `off` and the strong default for Claude, and takes both names out for `null`.
- **J2** A check that has begun ends on its model, its one repeated question included. A dream under way uses the newly set model from its next question on, as built today (D10a CO3), once the user's yes covers its provider; answers already stored are kept. Without that yes, J3 applies.
- **J3** If config.toml names a dreams model of a provider without the user's yes, dreams wait and the card asks, as today (D10a CO5).
- **J4** config.toml is read at svapna's start, as today. The daemon's own writes (S8, J1) change the file and the running state together. So a script that edits the file can't change who checks the next command.
- **J5** `chat.list`, or one push, tells every window the model each job uses now, so that the menu shows the truth after a change made elsewhere.

## Must nots

- **SN1** No change of model without a click or an edit of config.toml by the user. No outage, quota or decline switches a model.
- **SN2** A change never loses or repeats a tool call: each call runs once, and its result is in the next request.
- **SN3** The placeholder of H4 is never stored and never sent for a call that Gemini signed.

## Acceptance checks

- **C4-A1** One task: Gemini, Claude, Gemini, Claude, each change between a tool's result and the next request. Every request is accepted by a stand-in that checks the rules of both providers, and the task closes.
- **C4-A2** The same with a change during a retry wait, during an open permission question, while a command runs, after a stop, after a restart.
- **C4-A3** Opus, Sonnet, Opus in one task.
- **C4-A4** Two windows change the model at the same time: both show the same model, and it is the one the next request uses.
- **C4-A5** Auto's checks move to another provider between two commands; the first command's check isn't disturbed.
- **C4-A6** 1,000 random sequences of messages, tool calls, stops, restarts and changes: no request breaks a rule of its provider, no reasoning reaches the other one.

## As built

- S1, S8: `chat.setModel` answers `{}`, or `{ "newChatsKeepTheirs": true }` when config.toml couldn't be written.
- S3: the message of a dropped request ends with the finish reason `modelChanged`. "On its way and then fails" covers every error before a byte of an answer, except a decline and a block, which stop as today. An answer that broke off inside a 200 stops as today too.
- S5: the third cause is `stopped`. "After a change of model" compares the chat's model now with its model when the run stopped, so away and back is no change. The note has svapna's usual beginning for its notes.
- H4: the request's option `signed_from` says where the current task starts; the placeholder is put in only while the request is built.
- J1: a yes to a second provider keeps the first one, the newest standing first, as long as dreams are on. `dream.consent` takes the picked `model`, for the card opened from the menu.
- J1: a name is taken out of config.toml by its line; comments above it stay.
- J5: `chat.list` carries `models`, and `models.changed` tells every window. Each job has its set model, the model it uses for a chat on Gemini and on Claude, and the models this svapna offers for it; beside them stand the providers with a key.
