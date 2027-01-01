# Spec C3: the agent on Claude (step 3 of the Claude plan)

**Approved by Paril, 29 Dec 2026** (plan: https://claude.ai/artifact/B5dSK3pFYCqrS62Mkds8Pv, calls 2, 3, 5, 6, 7 and 8). Builds on [C1](claude1-neutral.md) and [C2](claude2-client.md). Test cases: [claude3-agent-tests.md](claude3-agent-tests.md). Amends P1.3 K1 and K2, P1.4 G1, L7 and T1, P1.5 R, P1.6 I6, D6 C1.

## What this package delivers

A chat can run on Claude from its first message to its last. Two keys can be stored. The other jobs stay off Claude until C6 and C8, and say so.

## Keys

- **K1** Claude's key has its own entry, `svapna` / `claude-<home hash>`, beside Gemini's.
- **K2** `provider.setKey` and `provider.hasKey` take `gemini` or `claude`. New: `provider.removeKey { provider }`, which answers `{}` also when none was stored. A process svapna started can call none of them (P2.4 C1).
- **K3 Wrong place.** `sk-ant-admin…` and `sk-ant-oat…` are refused for both providers with `notAnApiKey`. Any other key that starts with `sk-ant-` is refused for Gemini with `wrongProvider`. A text that doesn't start so is refused for Claude with `notAClaudeKey`. The refused key is stored nowhere and named in no message.
- **K4** Commands never see either key: P2.3's rule holds for both stored keys. A variable is removed when its value contains a stored key, so another key the user set for their own project survives.
- **K5** Removing a key stops nothing that is running; the next request without a key ends as K6.
- **K6 No key.** A run whose model's provider has no key stops with `authFailed { keyMissing, provider }`, and the window opens the key card for that provider. `provider` is `null` for a chat without a model; then the card lets the user choose which key to enter (C5 K1). The user's message is kept, and once a key is there the user can press Continue (`chat.resume`). Nothing continues by itself, and a waiting retry isn't sent once its key is gone.

## Which model

- **M1** Each chat has a model. A new chat stores it when it is created: the value of `models.wake`; when config.toml names none, the start model of the only provider with a key (Gemini Helium, or Claude Sonnet 5.6: Paril, 29 Dec 2026). With two keys and no name in config.toml, it is the model of the newest chat, so a second key moves nobody; without any chat, Gemini Helium. With no key at all, the chat stores no model: K6 opens the key card with both providers to choose from, and the chat gets its model by these rules at its first request with a key. `chat.list` and `chat.get` carry `model` and its `provider`, both `null` while there is none. `chat.get` also carries `startModel` when the chat started on a name the menu doesn't have (C5 W2).
- **M2** A chat from before this package has none stored. It uses the model `models.wake` named when this version first started; svapna keeps that one name in its own state, so a later change of `models.wake` doesn't move old chats. If that name is a Claude model, old chats stay on `gemini-helium`, since nobody picked Claude for them.
- **M3** `modelChanged { model }` is a stored chat event with its own `seq`, replayed like `modeChanged`; the latest one wins. It never enters a request. (C4 adds the method that writes it.)
- **M4** Each task's open record and each `modelCall` record name the model. Meter rows name provider and model.
- **M5** Repair at start (P1.5) uses the chat's model, not the config's.
- **M6** The first reading of a project (O7) uses the model a new chat would start on.

## The other jobs

- **J1** One function answers which model does a job now: `job_model(job, chat)`. Every check, dream and request asks it anew; nothing keeps an answer from daemon start.
- **J2** A name set in config.toml for the job wins. Unset, the job follows a provider: Auto's checks and the end check follow the provider of the chat's model, dreams follow the provider last agreed to, or, before any yes, the only provider with a key, or Gemini when both have one. Before any yes no look in the background reads the key store: it is read when the window asks or a key changes.
- **J3** On Gemini the names are today's defaults. On Claude: strong check, end check and dreams `claude-sonnet-5-6`; the arguing side of dreams is the dreams model; Auto's first check is off.
- **J4** `models.judgeLight` also takes `off`: no first check runs, and the strong one decides alone. On Claude that is the default.
- **J5 Not before its test.** A job runs on a Claude model only if the build says it may: checks from C6 on, dreams from C8 on. Until then: Auto mode asks the user for every command that svapna's own rules don't settle, and says once per chat why; the end check reports that it couldn't run and the task closes as it does today when that check can't run; dreams wait. None of them falls back to Gemini unless the user picked Gemini for the job.
- **J6 Unmeasured strong check (call 5).** A strong check that isn't in a committed results file counts only for a command that the decision model has answered. If that model is off, fails or times out, Auto asks. If the two checks are set to different providers, nothing is sent unless this build allows the job on the strong one's provider (J5); measured or not, the rule for the strong one is the one above. Alone, it isn't called: Auto asks the user and says that this model hasn't been measured.
- **J7** `models.dream` no longer falls back to `models.wake`, nor `models.dreamSkeptic` to `models.judgeStrong` across providers. If the user has said yes to dreams before (`dreams.agreed`), the first start with this version stores the models dreams use at that moment, fallbacks included, in svapna's own state, so nobody's dreams change by the update. Without a yes nothing is stored and J2 applies. A name in config.toml still wins over the stored one.

## Claude's reasoning

- **R1** Reasoning is sent from the first message of the current task on. Reasoning of earlier tasks is never sent.
- **R2** It is stored with its message, as received, and never shown.
- **R3 The repeat.** On `reasoningRejected`, the run leaves out all reasoning stored so far, repeats the request once, and writes a fault line with the chat, the task and the message number Claude named. From then on only reasoning newer than that point is sent, for the rest of the task. A second rejection of the same request ends the run as `invalidRequest`. The user sees neither the rejection nor the repeat.
- **R4** The point of R3 is kept in the daemon's memory, by chat and task, so a stop and Continue in the same task don't lose it. After a restart in the same task, Claude may reject once more, and R3 repeats.
- **R5** Outside-tools note: V2.6 keeps the declared tools the same for a whole task, so a server added, removed or reordered causes no rejection (T-MCP3-33).

## Notes between tool calls (call 8)

- **T1** Agent requests to Claude ask for notes. Each note is stored as `agentNote { messageId, partIndex, text }`, together with its message and only if that message is kept (not after a refusal, D2), and shown as a small status line. It is no part of the answer's text: it isn't in the finish summary, isn't searched as the agent's words, and isn't sent back as text. Claude's docs: only notes longer than a sentence or two come this way; shorter remarks come as ordinary text. In step 0 all 22 remarks beside a tool call were ordinary text, with and without the setting. How those look is settled with the picture of C5 (C5 C2).
- **T2** If Claude refuses the setting (a 400 that names `display` or the beta), svapna drops it for that model for the rest of the daemon's life, repeats the request once, and logs one fault line. Chats on that model then show no notes.

## When Claude declines

- **D1** `declined` ends the run with the task still open. The text names Claude, gives its explanation if there is one, and offers the ways on that D5 allows: always "Write a new message"; beside it "Switch model" when only tool results were marked, else "Switch to Gemini", left out when Gemini has no key.
- **D2** Nothing of the declined answer goes into the history; what was already on screen stays visible, marked as declined. A dream that reads the chat later reads nothing of it either.
- **D3** svapna stores what was declined: everything in the request that was new since the last request that any model answered (tool results, a queued message). So a decline right after a switch from Gemini marks only the newest message or results, not the chat's past; if the cause lies further back, Claude declines again and the chat needs Gemini. Older entries and svapna's own notes are never marked.
- **D4** No later request to any Claude model in that chat holds it. Both keep their place in the request: a declined user message becomes `[left out: Claude declined this message]`, a declined tool result `[left out: Claude declined to read this]`. A Gemini request holds both as they were.
- **D5** Going on without a new message depends on what the last decline marked (D3). *Only tool results:* any model that hasn't declined since the last request that was answered; svapna keeps the set of those that have with the chat, on disk like D3's marks, so a restart changes nothing here, and switching to and fro between two Claude models can't go round in circles. *A user message, alone or with tool results, or nothing new* (a second decline, or a resume that added only svapna's note): only a Gemini model. While the chat's model doesn't fit, Continue is off and `chat.resume` answers `declined`. A new message always goes on, with any model.
- **D6** A checking job that is declined counts as no answer: Auto asks the user, the end check couldn't run, a dream leaves that part out.
- **D7** Auto's check on Gemini gets a declined user message as it was, like any Gemini request (D4), and works as usual. A check with a stage on Claude would miss words of the user: from then on it isn't run in that task, neither stage, and Auto asks with "allow once" and "deny" only (C6 J7). Declined tool results change nothing here, since the check never sees them.

## Texts

- **W1** Every text that names Gemini today names the provider that was called: retry lines, stops, diagnostics, the key card, the usage line. The Gemini wording doesn't change.
- **W2** Claude's quota texts say what ran out: "Your spend limit on the Claude Console is reached." or "The Claude Console has no credit left." Neither promises a time.
- **W3** "Gemini doesn't know the model … Check models.wake" becomes, for a model picked in the menu, "… Pick another model."

## Must nots

- **AN1** A chat on Claude sends nothing to Gemini, and the other way round, except what the user picked, and except dreams the user agreed to, which read all chats whichever model held them (plan, call 6). The dreams card says so to everybody from C5 on (C5 W8). The tests check it at the network layer, for every job.
- **AN2** svapna never changes a chat's model by itself.
- **AN3** Except notes (C2 S2), no text of a reasoning block reaches a window, a log, a note, a dream or another provider.

## Acceptance checks

- **C3-A1** A chat of three tasks on Claude, with tools, edits, a stop, a restart and a queued message: no request is rejected, and each task closes.
- **C3-A2** With only a Claude key: a chat works from start to finish, and each other job does what J5 says.
- **C3-A3** An existing Gemini chat behaves and sends exactly as before the update.
- **C3-A4** A changed rules file in the middle of a Claude task: one rejection at most, one repeat, the task goes on.
- **C3-A5** A decline on a user message, and one on a tool result: the chat stays usable on Claude and on Gemini.

## As built

- A chat's first model stands in `meta.json` as `model`; it is absent in a chat from before and `null` while there is none. The one name for old chats and the agreed dream models stand in `models.state.json` in svapna home.
- `messageStarted` records carry the model that was called, stored only.
- The wire names of K6 and D5: the `error` event's `auth { cause, provider }`, with a third cause `keyUnreadable` for a store that can't be read, and `chat.resume`'s refusal `declined`.
- J5 and J6 "says once why": the stored event `autoCheckOff { cause, model }`, once until the chat's model changes. It isn't stored when the first check merely failed this time, since that says nothing about the next command. The prompt's own cause is `notReady`, `notMeasured` or, for D7, `messageDeclined`.
- J5 for the two other jobs: the end check's cause `notReady`, and `dream.status`' and `dream.now`'s `notReady`.
- J6's list is a constant with Gemini's strong model until C6 M1 builds it from the results files; CI already fails a build whose Gemini file is failed or old.
