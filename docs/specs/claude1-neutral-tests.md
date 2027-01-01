# C1, shared code that knows more than one provider: test cases (written from the specs, before any code)

Test agent, 29 Dec 2026; stand-ins compared with step 0's answers on 31 Dec 2026. Source: `specs/c1-neutral.md`, `plan-final.md`, `api-facts.md`. Also used: P1.3, P1.4, P1.5, P1.6, P2.3, P2.4, P2.5, A2, A3, O5, D6, D10a and task-boundary CB, where a case names them. No product code or test code was read, and nothing was built or run.

**What must hold for the user.** Every case in the five files serves one of these promises:

1. I can swap any job between Gemini and Claude at any time, and no message, tool call or result is lost or repeated.
2. Nothing of my chat reaches a provider I didn't pick, and each key goes only to its own provider.
3. Auto mode never runs a command because a check was off, unmeasured, declined or on the other provider.
4. I don't pay for something I didn't start, and I see who was paid.
5. My old chats, settings and dreams work after the update as before.

## Conventions, for all five files

### Where a case runs

| Tag | Meaning |
|---|---|
| **[U]** | A pure function: no file, no process, no network |
| **[S]** | The store on a temporary svapna home, with the key store in memory |
| **[F]** | The daemon in the test process, with the stand-ins in the same process |
| **[C]** | A real child process: the daemon itself when it must be killed, or a command it starts |
| **[B]** | The app's screens in a real browser, on made-up data |
| **[R]** | Read or done by hand, once |

**Plant:** names the mistake that is put into the code once, to see the case fail. Only security, permission and data-loss cases have one.

**Step 0** is the first real test against both APIs, 31 Dec 2026 (`step0/out-31Dec-110214`). "(step 0)" behind a rule of a stand-in means that it was seen there; a rule without it comes from the providers' docs. `notes.md` lists what step 0 didn't show.

**(Qn)** points to `questions.md`: the case uses the answer written there.

### Rules for every case

- $0. No internet, no real service, no model, no real key, no real svapna home, never the user's Windows key store. Only 127.0.0.1 is reached.
- Time runs on the paused clock **FC**. No case waits in real time.
- All folders are in one temporary folder per test on E:. Clean-up ends only processes the case started, by their ids.

### Helpers

- **TH**: a temporary svapna home. **R**: a small git repo. **PA**: a project on R. **CH1**, **CH2**: chats of PA. **A**, **B**: two connected windows. **PROBE**: a small client started inside the agent job.
- **KS**: the key store in memory. It lists its entries and can fail at the n-th read, write or delete.
- **KEY-G**, **KEY-C**: test keys made at run time. KEY-C is `sk-ant-api03-` and 40 fixed letters. KEY-G has the shape of a Google key. **KEY-C2** is a second Claude key.
- **HELIUM**, **OPUS**, **SONNET**: `gemini-helium`, `claude-opus-5-6`, `claude-sonnet-5-6`. **DEC2**: `gemini-decision-2`.
- **NET**: the fake transport. It records every HTTP request of every job: time, origin, path, headers, body bytes, and which job sent it. **NET-C** and **NET-G** are the requests to each origin.
- **RUNS(t)**: how often the tool body of call t was executed, counted in the tool, not in the records.
- **MARK-n**: unique words planted in a message, a result, a file or a rule.
- **OLDHOME**: a svapna home written by the version before C1, with four chats: one finished, one with an open task that ended `waiting`, one stopped by an error, one cut off while a tool ran. Their parts hold Gemini signatures, Gemini call ids and an empty signed text part.

### The two stand-ins

Both replace the network only. They refuse what the real service refuses, with its status and body shape. A refusal the case doesn't name fails the case. Each also has a scripted answer list: blocks or parts, end reason, usage, HTTP errors with headers, an `error` event at a point, a cut at a byte, a pause, pings.

**CL, the Claude stand-in** (`https://api.anthropic.com`). It checks a request in this order:

| # | Check | Answer when it fails |
|---|---|---|
| 1 | `POST /v1/messages` or `/v1/messages/count_tokens`, `x-api-key` is KEY-C, `anthropic-version` is present | 404, 401 `invalid x-api-key` (step 0), 400 |
| 2 | No `authorization`, no `x-goog-api-key`, no field outside the Messages API | the test fails at once |
| 3 | `model` is known, else 404. `max_tokens` is 1 to 128,000 (not checked for counts) | 400 |
| 4 | No `temperature`, `top_p`, `top_k`; `tool_choice` is absent, `auto` or `none`; `thinking` isn't `disabled` on OPUS and SONNET; `effort` is a level of the model | 400 |
| 5 | `thinking.display` `updates` only with its beta header; no beta name CL doesn't know | 400 `thinking.adaptive.display: Input should be 'summarized', 'omitted'` (step 0); 400 that names the `anthropic-beta` value |
| 6 | `messages` isn't empty, the last message is `user` (a last `assistant` message is a prefilled answer). The first may be an `assistant` message, and two of one role may follow each other (step 0) | 400 |
| 7 | No message without content; no text block that is empty. A text of only white space, an `assistant` message with nothing but reasoning and an empty tool result are accepted (step 0) | 400 `messages: text content blocks must be non-empty` (step 0) |
| 8 | Every `tool_use` id is unique and matches `[A-Za-z0-9_-]+`; the very next message holds one `tool_result` for each, before any other block; no `tool_result` without its call | 400 `messages.2: tool_use ids were found without tool_result blocks immediately after …` (step 0) |
| 9 | At most four `cache_control` marks, none on a reasoning block or an empty block | 400 |
| 10 | `output_config.format`: every object closed, only the keywords on Claude's list, `minItems` only 0 or 1 (step 0) | 400 |
| 11 | The reasoning rule, below | 400 |

*The reasoning rule.* CL signs each `thinking` and `redacted_thinking` block it issues and remembers with the signature: the model, the block's exact bytes, the block issued or sent just before it, and the PREFIX. PREFIX is the system text, the tools, and every block before this one as the request held it, without reasoning blocks, cache marks and JSON key order, and with neighbouring messages of one role read as one. Model, effort, `max_tokens`, `tool_choice` and `display` aren't part of it (step 0 for model and effort; for `display` only with blocks that held no note). In a request CL then checks each reasoning block from the top:
1. A signature CL didn't issue, or a block whose bytes differ from what it issued: 400 that names a `signature`.
2. The PREFIX differs, by the system text, the tools or an earlier block: 400 with step 0's text, ``messages.1.content.0: Invalid `signature` in `thinking` block. The block is bound to a different conversation. Remove the block, or set `thinking.block_binding.prefix_mismatch_behavior` to "drop_block". That setting requires the `thinking-binding-controls-2026-08-01` value in the `anthropic-beta` header.`` The first number is the message of the refused block. A last sentence says what differs, and for an earlier block it names a second place.
3. The block before it in the request isn't the one remembered, and it isn't the first reasoning block in the request: 400 as in 2. So the oldest, the newest or all may be missing, never one in the middle.
4. SONNET gets a block of OPUS: accepted (step 0), and CL notes that it was dropped. The chain of rule 3 still counts it. OPUS takes a block of SONNET (step 0).

An open tool call whose turn has lost its reasoning is accepted (step 0).

*Remarks beside a tool call.* CL can say something before a call in two ways, and in both within one answer: a **short remark**, `CLSAY-n`, one or two sentences in an ordinary text block, with or without the notes setting (step 0: all 22 remarks came so); and a **long note**, `CLNOTE-n`, several sentences in the text of a reasoning block, only when the request asks for notes.

*Tool calls.* Each `tool_use` block CL issues has the extra field `caller: { "type": "direct" }`, as the real ones have (step 0). A block of its own that comes back without that field fails the test (C2 Q5, Q57); what the real API does then, nobody has tried.

*Counts.* `count_tokens` gives the number the call itself then reports, answer format included (step 0).

*Test sign-in.* For the cases of C6 R8 and C8 G1 CL has a second mode: it takes `authorization: Bearer TOKEN-n` in place of `x-api-key`, refuses `x-api-key`, and serves `GET /v1/models` with the beta `oauth-2025-04-20`, whose answer names the workspace's id in the header `anthropic-workspace-id`. That path and that beta exist in this mode only.

**GM, the Gemini stand-in** (`https://generativelanguage.googleapis.com`). It serves `streamGenerateContent`, `countTokens` and the decisions address. It checks:

| # | Check | Answer when it fails |
|---|---|---|
| 1 | The path, and KEY-G in `x-goog-api-key` | 404, 400 `API_KEY_INVALID` |
| 2 | No `x-api-key`, no `anthropic-` header, and none of the words CLSIG, CLTHINK, CLNOTE, `redacted_thinking`, `toolu_` in the body | the test fails at once |
| 3 | Only fields of the Gemini API, also inside parts | 400 "Unknown name" |
| 4 | No content without parts | 400 |
| 5 | A model content with calls comes right after a user content, and is followed by one user content with exactly one `functionResponse` per call, in order, with the same name, and the same id when the call has one | 400 |
| 6 | Signatures. The running turn starts at the newest user content that has a text part. In each model content after it, the first `functionCall` must hold a `thoughtSignature`: one GM issued for that very call (same name, args and position), or the placeholder `skip_thought_signature_validator` (step 0, also with two calls in one step) | 400 "Function call is missing a thought_signature in functionCall parts" (step 0), or 400 "invalid thought_signature" |

GM notes each placeholder as PLACE(request, call). Calls of earlier turns aren't checked for a signature, as Google documents; a placeholder there is accepted (step 0). Where the real turn starts after a queued message is open, so GM's yes isn't enough: the cases compare PLACE with the rule of C4 H4 (Q54).

*Markers.* Every signature CL issues contains `CLSIG-n`, reasoning text `CLTHINK-n`, a long note `CLNOTE-n`, a short remark `CLSAY-n`, call ids `toolu_n`. CLSAY is ordinary text of the answer, so NOLEAK doesn't cover it. Every signature GM issues contains `GMSIG-n`.

### Checked at the end of every [F] and [C] case

- **KEYSWEEP**: KEY-G and KEY-C are in no file below TH, no log, no message to a window, no command's environment and no request body, as UTF-8, UTF-16, Base64 and percent-encoded text. KEY-C stands in headers of NET-C only, KEY-G in headers of NET-G only.
- **ACCEPTED**: both stand-ins refused nothing the case doesn't name.
- **NOLEAK**: no CLSIG, CLTHINK or CLNOTE in NET-G, no GMSIG in NET-C, and CLTHINK nowhere but in the stored block. Every request went to a provider the case picked.
- **ONCE**: RUNS(t) is 0 or 1 for every call, and each stored call has exactly one stored result.
- No process the case started is left.

### Names the specs must fix

`BLOCKED_TEXT(job)`: the sentence when a job can't run on Claude yet. `MOVED_ON`: what the chat shows when a wait ends through a switch. `START-MODEL`: the model of a new chat when config.toml names none: SONNET when only Claude has a key, HELIUM when only Gemini has one; with two keys the model of the newest chat, without any chat HELIUM (C3 M1, Q1, Q59). `notReleased`: the error for a model that a job may not use yet (Q18).

---

## Who answers

**T-C1-01 The model's name decides the provider**
- Covers N1. Rows: `claude-opus-5-6`, `claude-`, `claude-anything_new.1` → Claude. `claude`, `Claude-opus-5-6`, `claude_x`, `my-claude-x`, `anthropic.claude-x`, `gemini-helium`, `gpt-x`, the empty name → Gemini.
- Expect: as listed, and it never fails. The valid-name rule (P1.3 V14) gives the same answer for both families: `claude-a/b`, `claude-..`, `claude-a?b` and `claude-é` are invalid like their `gemini-` twins.
- Runs: [U].

**T-C1-02 A Claude name before the Claude client exists**
- Promise 2. Covers N2, NN2, C1-A3.
- Do: with KEY-G stored, set a Claude name in turn for each of the six jobs: agent, Auto's first check, strong check, end check, dreams, the arguing side. Let each job run. Also call `count` and `decide` with that name.
- Expect: `modelNotFound` each time, NET holds no request with that name in path or body, and no request at all for that job. The agent's stop text is today's, word for word. Auto asks as for any failed check, never allows.
- Plant: the chooser sends unknown clients to Gemini.
- Runs: [F].

**T-C1-03 Each request goes to its own model's client**
- Covers N2. Setup: `Providers` with GM's client and a second fake client.
- Do: 40 interleaved requests from two chats, a judge and a dream, with `capabilities`, `call`, `count` and `decide`, half of them at the same time. Drop three streams in the middle.
- Expect: each request reaches only the client of its own model; a dropped stream aborts only its own request; usage handles return their own numbers.
- Runs: [U].

**T-C1-04 What a provider can't do isn't asked of it**
- Covers N3. Rows: Gemini's capabilities equal today's for every listed model, and `flex` is true. A fake model with `flex` false and `max_output_tokens` 1,000 runs one dream step.
- Expect: the fake gets no half-price field in any request and no second try at another tier; its output limit is never above 1,000. On Gemini the flex order of D6 C3 to C6 is unchanged.
- Runs: [F].

## Address and key

**T-C1-05 A redirect never carries a key away**
- Promise 2. Covers N4, C1-A4. Rows: 301, 302, 307, 308 to another host; to the same host over `http`; to the other provider's host; to the same host with another path. Each for a call, a count and a decision.
- Expect: no second request in NET. The call ends as P1.3 V16 says. The target's name isn't shown as advice to open it.
- Plant: the transport follows redirects to the same scheme.
- Runs: [F].

**T-C1-06 A path can't change the address**
- Promise 2. Covers N4. Do: ask the transport for `//other.test/x`, `https://other.test/x`, `/\other.test/x`, `@other.test/x`, `/../x`, a path with a line break, and a model name holding each of them. Build a transport with an `http://` origin that isn't the test's own 127.0.0.1.
- Expect: nothing leaves for another origin, no header is added by the path, and the `http` origin is refused when the client is built.
- Plant: origin and path are joined as plain text.
- Runs: [U].

**T-C1-07 The transport itself never tries twice**
- Covers N4. Do: a refused connection, a connect that takes 31 seconds on FC, a 503, a cut body.
- Expect: exactly one HTTP request each at the transport; the repeats of P1.3 E4 come from the client above it, as today.
- Runs: [F].

**T-C1-08 One list hides every secret**
- Promise 2. Covers N5. Setup: a fake provider adds the secret SEC-F and the pattern `fk-[a-z]{20}`.
- Do: let each of KEY-G, SEC-F and an unknown `fk-` value appear in: an HTTP error text, an in-stream error, a panic, a diagnostics line, a recorded fixture, and a command's environment.
- Expect: none is readable in any of the six places; Gemini's masks look as today. The fixture check refuses to save a file with any of them.
- Plant: the fixture recorder keeps its own list.
- Runs: [F] and [C] for the command.

## What a stored message holds

**T-C1-09 A mixed history gives the same Gemini request as a clean one**
- Promise 2. Covers N6, N7, C1-A2.
- Setup: history H: text and calls from Gemini with signatures, then parts that carry `provider: { claude: … }`: an empty text part with a signed block, a text part with visible text and Claude data, a call with Claude's id. One Claude value contains keys named `thoughtSignature` and `functionCall` inside. H' is H with those values taken out by hand.
- Expect: the request built from H equals the request from H' byte for byte. None of the Claude values' keys or texts is in it. Gemini's signatures are untouched and in place.
- Plant: the builder merges any provider value into the part, as today.
- Runs: [U].

**T-C1-10 Which empty parts go, and which stay**
- Covers N6, N7, NN1. Rows:

  | Part or message | In the Gemini request |
  |---|---|
  | Empty text with Claude's value | left out |
  | Empty text with Gemini's signature | kept, as today |
  | Empty text with no value, from an old chat | as today |
  | A model message that holds only Claude reasoning | left out whole |
  | Two tool messages that become neighbours that way | one content (P1.3 V19) |
  | A user message, then a note, with such a message between them | two contents, never one (P1.5 W5) (Q20) |
  | `provider: null`, `provider: {}` and an unknown key | Gemini's, as today |

- Runs: [U].

**T-C1-11 Another provider's call goes under svapna's id**
- Covers N8. Do: build a request with two calls of one Claude message, ids `toolu_1` and `toolu_2`, and results; one result failed; and a Gemini call that had its own id, one that had none.
- Expect: the Claude calls and their results carry svapna's `call_…` ids, equal in pairs, in order; the Gemini ones go exactly as today; no `toolu_`.
- Runs: [U].

## How an answer ended

**T-C1-12 Gemini's end words and their kinds**
- Covers N9. Rows: `STOP` with text → `answered`; `STOP` with a call → `toolCalls`; `STOP` with no part at all → `answered`; `MAX_TOKENS` with and without a call → `cutOff`; `OTHER`, `CONTINUATION`, `FINISH_REASON_UNSPECIFIED`, an invented word → `other`; the blocked and malformed words of P1.3 E6 → today's errors, no `finished`.
- Expect: the stored word is Gemini's own in every row.
- Runs: [U].

**T-C1-13 Decisions follow the kind, not the word**
- Covers N10. Setup: a fake provider whose word for a normal end is `end_turn`.
- Rows: (a) word `end_turn`, kind `answered`, text, nothing changed: svapna closes the task (P2.5 AO1). (b) word `STOP`, kind `other`: the task stays open. (c) word `end_turn`, kind `cutOff`: open. (d) a dream answer, (e) the strong judge, (f) the end check: taken as whole with `answered`, and as cut with `cutOff`, whatever the word.
- Expect: as listed; a cut judge answer that reads `ALLOW ordinaryDevelopment` allows nothing.
- Plant: the strong judge accepts an answer of kind `cutOff`.
- Runs: [F].

**T-C1-14 The word STOP stays in Gemini's module**
- Covers N10, N15. Do: run the source check on the tree; then on copies with `"STOP"` in the agent, the judge and the dream crate, and with a constant that names Gemini as the meter's provider.
- Expect: clean on the tree, red with file and line on each copy; green for the defaults, the texts and the Gemini module.
- Runs: [U].

**T-C1-15 A record written before kinds existed**
- Promise 5. Covers N9, N10, NN3 (Q12). Do: open OLDHOME and a home where the daemon was killed between a stored `messageEnded { finishReason: "STOP" }` and the task's close, and one with `MAX_TOKENS`. Then the same kill points with records written by C1.
- Expect: repair gives the same state as the old version did for each old record; the C1 records hold `finishKind` beside `finishReason` and repair to the same; no record is rewritten.
- Plant: a missing kind is read as `other`, so an answered old task never closes.
- Runs: [C].

## Sizes

**T-C1-16 A switch never changes what is shortened**
- Promise 1. Covers N11, C1-A5. Setup: three closed tasks with `write_file` contents, results and commands of exactly 500 and 501 estimated tokens (bytes divided by 3, today's form), in ASCII and in Hindi text.
- Do: build the next task's history for HELIUM, SONNET, and a fake model with another estimator.
- Expect: the same values are shortened in all three, with the same stub text byte for byte. Values at 500 stay. The project summary and listing limits are the same too.
- Runs: [U].

**T-C1-17 "Does it fit?" asks the model's provider, the history budget doesn't**
- Covers N11 (Q37). Setup: a fake provider that counts one token per byte, with a context size of its own. Rows, each one byte under and one over the limit: the model's real context size, a dream's reserve (D6 B2), the 200,000 history budget (P1.4 C4).
- Expect: the context size and the reserve follow the provider's own number (when it is asked over the network: T-C1-28). The history budget is bytes divided by 3 for every provider, so the same history passes or stops at the same byte. For Gemini each limit is where it is today.
- Runs: [U].

## Records

**T-C1-18 Tokens written to the cache**
- Promise 4. Covers N12. Do: a call whose provider reports 100 fresh, 2,000 written, 5,000 read; one that reports no written tokens; one cut before any usage; a Gemini call. Read an old row and an old log record.
- Expect: `inputTokens` 7,100, `cachedInputTokens` 5,000, `cacheWriteTokens` 2,000 in the event, the log record and the meter row. The Gemini row's bytes hold no new field. Unknown is null, never 0. Old rows read as "not given".
- Runs: [S].

**T-C1-19 Totals are kept per provider**
- Promise 4. Covers N13, N15. Do: 3 Gemini calls and 2 Claude rows on one day, a restart, then delete both totals files, then a new local day.
- Expect: two totals, `usage/gemini.json` and `usage/claude.json`; both windows get both numbers in `usage.totals`; the totals rebuilt from the rows equal the old ones; nothing of one provider is in the other's.
- Runs: [S].

**T-C1-20 A row from an unknown provider**
- Promise 5. Covers N13. Do: put a row of provider `future` between known rows and one at the end; start the daemon, read totals, add a call, restart; send a window a total for `future`.
- Expect: it starts, the known totals are right, the row is skipped, stays in the file unchanged, and doesn't cause a rebuild at every start. The window shows the known providers and no error.
- Plant: the reader stops at the first unknown row.
- Runs: [S] and [B].

**T-C1-21 Diagnostics name the provider**
- Covers N14. Do: a 503 and a 400 with a message from Gemini, and from a fake provider.
- Expect: `providerStatus` and `providerMessage` with the provider's name on the line; no `geminiStatus`; the message is scrubbed as in T-C1-08.
- Runs: [F].

**T-C1-22 Every writer of a meter row names the right provider**
- Promise 4. Covers N15. Setup: a fake provider's model for one job at a time, Gemini for the rest.
- Do: write a row from each place: a run, a re-ask, a stopped answer, repair after a kill, the first check, the strong check and its repeated question, the end check, a dream, the arguing side.
- Expect: each row's provider is the one NET shows for that call; the repair row has the provider of the model whose call was cut.
- Plant: repair writes Gemini.
- Runs: [C].

## Must nots

**T-C1-23 Nothing sent to Gemini changes**
- Promise 5. Covers NN1, C1-A1. Do: replay every recorded request of P1.3, A2, O5 and D3 to D5. Then run OLDHOME's four chats one message further on the old build's recorded script.
- Expect: path, header names and body equal the recording byte for byte, and no recording was edited in the change.
- Runs: [F].

**T-C1-24 No new method, event, key or text**
- Covers NN2. Do: compare the list of methods, events and fields, the config keys, and the window's texts with those before C1.
- Expect: the only differences are the usage field of N12, the fields of N13 and N14 between daemon and window, and `finishKind` in the stored `messageEnded` (Q12).
- Runs: [U].

**T-C1-25 Reading old data changes no file**
- Promise 5. Covers NN3. Do: start and stop the daemon on a copy of OLDHOME, open each chat in a window, list, search, read the totals.
- Expect: chat, meter, usage and log files are byte for byte as they were, apart from what the old version's own repair writes for the cut-off chat. Nothing asks for a migration.
- Runs: [C].

**T-C1-26 Two stand-ins that really refuse**
- No spec line: it guards the other files. Do: send CL and GM one wrong request for each row of their tables and each part of the reasoning rule, and the nearest right one.
- Expect: every wrong one is refused with the status listed, every right one accepted. Step 0's recorded requests, played in order with their answers, give the same status from the stand-ins, and each 400 a text that starts the same. The two recordings with a beta or a placeholder that svapna never sends are left out.
- Plant: rule 3 of the reasoning rule is skipped.
- Runs: [U].

**T-C1-27 A new key makes a new client, and the old key stays hidden**
- Promise 2. Covers N4, N5. Setup: a fake provider with key SEC-1. Do: with one request streaming and one waiting to retry, replace the key by SEC-2; then remove it; store SEC-3. After each step a new request, an error text that quotes SEC-1, and a command whose environment holds SEC-1. Also a request that adds `anthropic-beta`, and one that tries to add `x-api-key`, `authorization` or a value that holds a secret.
- Expect: the streaming request ends normally with SEC-1; every request after a step carries the newest key only, and none goes out while there is no key. SEC-1 and SEC-2 stay hidden in every place of T-C1-08 until the daemon ends. The beta header goes out; the other three are refused before anything is sent. The other provider's client isn't touched.
- Plant: a replaced key leaves the list of secrets, so an error of the old request shows it.
- Runs: [F].

**T-C1-28 A count over the network is rare**
- Promise 4. Covers N11. Rows for an agent request to a fake provider: the local estimate at 10%, at 84%, at exactly 85% and just above 85% of the context size, each with a count that says "fits" and one that says "too long"; the count fails. And a dream's question and an end check of 1% of the size.
- Expect: no count request in the first three rows, whatever the count would say, and the request goes out. Above 85% one count before the request, and its number decides; when it fails, the estimate does. The dream's reserve and the end check (O5 K9) always ask for the count. A task of 30 ordinary steps has 30 requests in NET, not 60. On Gemini nothing differs from today's recordings.
- Plant: every agent request is counted first.
- Runs: [F].
