# C2, the Claude client: test cases (written from the specs, before any code)

Test agent, 29 Dec 2026, changed 31 Dec 2026 after step 0. Source: `specs/c2-claude-client.md`, `api-facts.md`. Promises, tags, helpers and the stand-ins CL and GM are in `c1-tests.md`. F1 to F17 are the facts in `api-facts.md`. All cases drive the client through the `Provider` interface against CL.

**What must hold here.** svapna never sends Claude something it refuses, never runs half a tool call, never retries after an answer has begun, and never shows or logs reasoning.

## The endpoint

**T-C2-01 One address, one key header**
- Promise 2. Covers E1, E2. Do: a call with tools, one without, a count.
- Expect: `POST /v1/messages` with `stream: true`, and `/v1/messages/count_tokens` without `stream` and `max_tokens`. Headers: `x-api-key` marked sensitive, `anthropic-version: 2026-10-21`, `content-type`. No `authorization`, no `x-goog-api-key`, no key in the address or body.
- Plant: the key also goes out as `authorization: Bearer`.
- Runs: [F].

**T-C2-02 Betas only when used**
- Covers E3, M1, Q9. Rows: an agent request that asks for notes; one that doesn't; a judge, end-check and dream request; a count of a request with notes; an agent request that asks for notes, to `claude-haiku-5-5` and to `claude-unknown-9`.
- Expect: only the requests with notes, to a model that has them (M1), carry `anthropic-beta: thinking-display-updates-2026-08-18`; the others have no `anthropic-beta` header. No other beta name is in a normal build, and the repeat of C3 R3 has no beta header either.
- Runs: [F].

**T-C2-03 Waiting for Claude**
- Covers E4, CN4. Rows on FC: no connection for 30 s; connected, no first event for 299 s and 301 s; a stream silent for 119 s and 121 s, once after some text and once before anything of the answer has gone out; a stream with only a ping every 100 s for 20 minutes, then text.
- Expect: before the first byte of an answer a timeout is tried again (P1.3 E4). A stream that falls silent later is never tried again, also when nothing of the answer has gone out (CN4, Q63); it ends with `transient` and no new request. The pings keep the stream alive, and the text arrives (Q26).
- Runs: [F].

## Models

**T-C2-04 The model table**
- Covers M1, Q9, Q11 (Q25). Rows: OPUS, SONNET, `claude-haiku-5-5`: context 1,000,000, output 128,000, tools, five levels, default `medium`. `claude-fable-5-2`: the same sizes, default `high`. `claude-unknown-9`: tools, unknown sizes, no levels.
- Expect: none has `decide`, `flex` or a tokens-per-minute limit. Notes: yes for OPUS, SONNET and Fable, no for Haiku and the unknown one. The request for the unknown one has no `thinking`, no effort and `max_tokens` 64,000. A request with its own limit sends that one; without one the listed models get `max_tokens` 128,000. A Haiku request of 150,000 tokens goes out like any other: only its price rises.
- Runs: [U].

**T-C2-05 No decision model on Claude**
- Covers M2. Do: `decide` with SONNET and with an unknown Claude name.
- Expect: `invalidRequest`, NET is empty, no meter row.
- Runs: [F].

## The request

**T-C2-06 A task's requests only grow**
- Promise 4. Covers Q1, C2-A2. Setup: one task of 12 requests: single and parallel calls, a failed tool, a queued message after results, a re-ask note, a stop and a new message, svapna's reminder, notes in the reasoning.
- Expect: with cache marks taken out, each request's messages start with the previous one's, byte for byte up to the end of its last message. Where text joins the previous last `user` message, the earlier blocks stand first and unchanged. System, tools and settings are the same bytes. Building one request twice gives the same bytes. ACCEPTED (Q24 for what may change earlier parts).
- Runs: [F].

**T-C2-07 System and tools**
- Covers Q2, Q3. Rows: both given; system empty; no tools; both missing; a tool with an empty description; tools declared in an unusual order.
- Expect: one system text block or no `system`; `tools` with name, description and `input_schema` as declared and in that order, or no `tools`. CL accepts all rows.
- Runs: [U].

**T-C2-08 "Text only" keeps the tools**
- Covers Q3, Q9. Do: in the middle of a tool loop with reasoning, send one request with `no_tool_calls`, then a normal one.
- Expect: the first has `tool_choice: { "type": "none" }` and the same tools; the reasoning goes with both and CL accepts both.
- Runs: [F].

**T-C2-09 Messages in the order Claude demands**
- Promise 1. Covers Q4, F6. Rows of stored entries:

  | Stored | In the request |
  |---|---|
  | Two calls, their results, a queued message, a note | one `user` message: result 1, result 2, message, note |
  | A message, a stop before any answer, a message | one `user` message with two texts |
  | A note stored before the last result of a turn | results first, then the note |
  | A model message left out as empty, between two user messages | one `user` message |
  | Two model messages in a row (a cut answer, then a new one with nothing between) | one `assistant` message, blocks in stored order |

- Plant: texts and results go out in stored order.
- Runs: [U].

**T-C2-10 Call ids go back as they came**
- Promise 1. Covers Q5. Do: calls made by Claude (`toolu_…`), by Gemini with an own id, by Gemini without one, and from an old chat; two of them in one message; results stored in another order.
- Expect: Claude's under their own id and with every field they came with, the others under svapna's `call_…` id, which Claude takes (step 0); every result names its call's id; no id twice; no Gemini id in the body.
- Runs: [U].

**T-C2-11 Tool results as text**
- Covers Q6. Rows: a text; an object; a number; `null`; `false`; an array; Hindi text and emoji; a failed tool; a call that wasn't run ("not run: …"); an empty text; an empty error message.
- Expect: text as it is; other values as compact JSON; the failed and the not-run one with `is_error: true` and their message; the empty text as `(no output)`; the empty error with a non-empty content too.
- Runs: [U].

**T-C2-12 Nothing empty goes out, and nothing else is left out**
- Promise 1. Covers Q7, F6 (Q14). Rows:

  | Stored | In the request |
  |---|---|
  | An empty text part from Gemini that held only a signature; a text part `""` | left out |
  | A user message whose only span is empty | left out whole |
  | A model message that held only reasoning of an earlier task | left out whole |
  | A part of only spaces and line breaks, as left by a stop | sent as stored |
  | A pasted span of white space beside typed text | sent as stored |
  | A model message with nothing but reasoning of the current task | sent as stored |
  | A history that starts with a model's message | sent as stored, nothing put before it |

- Expect: as listed. CL accepts every request; no text block is empty, no message is without content, no text is trimmed.
- Plant: texts are trimmed first, so a part of white space goes out as an empty block.
- Runs: [F].

**T-C2-13 An open call is never sent**
- Promise 1. Covers Q8. Rows: a call with no result; one of two results missing; a result that comes only after a user message; a result with no call.
- Expect: nothing in NET, `invalidRequest`, one fault line with the call's id and without its arguments, no meter row. The third row isn't silently reordered unless result and call stand in the same turn.
- Runs: [F].

**T-C2-14 Settings that Claude refuses are never sent**
- Covers Q9, F1. Do: requests from every job, with each level, with no level, with a level the model doesn't list.
- Expect: `thinking: { "type": "adaptive" }` for every listed model, no `thinking` for an unlisted one (Q25); `display: "updates"` only on agent requests that ask for notes, and never to Haiku or an unlisted model; `output_config.effort` is the request's level or the model's default, and an unlisted level never goes out. No `temperature`, no forced `tool_choice`, and the last message is never `assistant`.
- Runs: [U].

**T-C2-15 From which message on reasoning goes**
- Promise 1. Covers Q10. Setup: tasks 1 to 3 with `thinking` (empty and with a note's text) and `redacted_thinking`. Rows: start at the first message of task 3; at the second message of task 3; at no message (nothing sent); at the start of the chat.
- Expect: before the point none, from it on every one, in place, none in the middle missing. CL accepts the first three rows. A message left with nothing is left out.
- Runs: [F].

**T-C2-16 Reasoning goes back exactly as received**
- Promise 1. Covers Q5, Q10, S1, C2-A3. Do: a loop of five tool turns. CL's blocks have empty text, a signature sent in 40 pieces, a field svapna doesn't know, non-ASCII text, and two reasoning blocks around a text in one message. CL's tool calls hold the field `caller`. The daemon is restarted after turn three.
- Expect: blocks in each request equal the blocks received, unknown fields included, in the same places, the tool calls too (Q57); CL accepts all.
- Plant: a block with empty text is dropped as "empty".
- Runs: [C].

**T-C2-17 Where the cache marks go in a conversation**
- Promise 4. Covers Q12, F11. Rows: first message of a chat; second request of the first task; first request of task 2, 3 and 4; no system text but tools; no system and no tools.
- Expect: marks at the end of the system prompt, the end of the tasks before the previous one, the end of all earlier tasks, the end of the newest message, as far as they exist; at most four, each with the 5-minute lifetime. Without a system prompt its mark stands on the last tool; without tools either there is one mark fewer. The first request of task 4 finds a mark at the same place as task 3's requests had, so CL reports a cache read there although task 3 was shortened.
- Runs: [F].

**T-C2-18 A mark never lands on reasoning**
- Covers Q12. Rows: the marked message ends with a reasoning block; it holds only reasoning, and the message before it ends with text, or holds only reasoning too; the chat starts with such a message; two marks fall on one block; the newest message is one tool result; the marked place is a declined message whose short text stands there (C3 D4).
- Expect: the mark moves to the nearest earlier block that isn't reasoning, in an earlier message if need be; two on one block are one; never on an empty or reasoning block; CL accepts. When there is no such block, there is one mark fewer.
- Runs: [U].

**T-C2-19 Marks for one-off calls**
- Promise 4. Covers Q12. Do: a strong check with its fixed instructions, its repeated question, an end check, a dream call.
- Expect: the strong check marks only the system prompt; `once` calls hold no mark; CL reports no cache write for those.
- Runs: [U].

**T-C2-20 Every answer format svapna has is accepted**
- Covers Q13, C2-A4, F15. Do: translate each schema that svapna's code holds, found by a list the code exports, not by the test's own copy.
- Expect: every object closed, also inside lists, choices and shared definitions; no `maxItems`, `minimum`, `maximum`, no `minItems` above 1; `minItems` 0 and 1 stay; order of fields kept; CL's keyword check passes. A schema with a new keyword (`pattern`, `$ref` to outside, an invented one) fails this test and names the keyword.
- Runs: [U].

**T-C2-21 The rules taken out are still checked**
- Promise 1. Covers Q13. Do: for each format, an answer that breaks each rule that was taken out: one entry too many, a number under and over its limit, too few entries.
- Expect: the caller's own parser refuses each as it refuses it from Gemini. No answer is stored in part.
- Plant: the parser trusts the provider's schema.
- Runs: [U].

## The answer

**T-C2-22 A full answer becomes events in order**
- Covers S1, S6. Do: reasoning, text in five pieces, reasoning, two tool calls with input in pieces, end `tool_use`.
- Expect: `partEnd` for an empty text part with the whole first block; the text's deltas and one `partEnd`; the second block; two `toolCall`s, each once, complete, in order; one `usage`; `finished` with kind `toolCalls` and the word `tool_use`. Part numbers rise without gaps. svapna's ids are new and unique, Claude's are in the parts' values (Q13 for when the calls are given out).
- Runs: [F].

**T-C2-23 The stream cut into any pieces**
- Covers S1. Do: replay one recording with network chunks of 1 byte, cut at every byte once, all in one chunk, with CRLF, with pings between all events, with a comment line, with an emoji split over two chunks.
- Expect: the same events every time.
- Runs: [U].

**T-C2-24 Things svapna doesn't know yet**
- Covers S1, S4. Do: an unknown block type with three deltas, an unknown event type twice, an unknown delta in a text block, an unknown end reason `pause_turn`, a new field in usage.
- Expect: skipped, one log line per kind and call without their content; the known blocks arrive whole; the end is `other` and stored as `pause_turn`; no crash. Part numbers of later requests still match the stored blocks.
- Runs: [F].

**T-C2-25 Odd tool inputs**
- Promise 1. Covers S1, S5. Rows: no input pieces at all, for a tool without arguments; `{}`; pieces that join to a valid object; to `[1]`; to `"x"`; to cut JSON; two objects in a row; the same key twice; an empty tool name; 5 MB of input.
- Expect: rows 1 and 2 give a call with `{}`, row 3 a call; the rest end `malformedToolCall`, and no call of that answer is given out. No partial input appears in an event or a log.
- Plant: a call whose JSON is cut is closed with a brace and run.
- Runs: [U].

**T-C2-26 Notes come out as notes**
- Covers S2, F5. Setup: the request asks for notes; a reasoning block arrives with CLNOTE-1 in pieces, another empty, a third with CLNOTE-2 of 3,000 characters; a text block with the short remark CLSAY-1, then a call. Then blocks whose text is `This part of the response was interrupted before it finished.`, whole and in pieces; the same with a space at the end; the same inside a longer note; the same sentence in an ordinary text block.
- Expect: one `note` event each for 1 and 3, with the whole text and the right part number, at the moment the block is finished; none for 2, and none for a note that is cut in the middle; CLSAY-1 is a `textDelta`, not a `note`; no `textDelta` holds CLNOTE. The exact sentence gives no `note` event and no piece of one, however it was cut; the two that differ from it are notes; in a text block it is text. Every stored block is as received, and goes back so.
- Plant: a `note` event goes out with the first piece, before the whole text is known.
- Runs: [F].

**T-C2-27 Reasoning nobody asked for stays hidden**
- Promise 2. Covers S2, CN3. Do: a request without the notes setting; CL answers with CLTHINK-1 in a `thinking` block, and in an error inside the stream.
- Expect: CLTHINK-1 is in the stored block and nowhere else: no event, note, log, diagnostics line, usage record, panic text or window message. It goes back to Claude inside its block.
- Plant: the debug line for a `partEnd` prints the part's value.
- Runs: [F].

**T-C2-28 A stream that ends early, cut at every event**
- Promise 1. Covers S3, S6, CN4, Q7. Do: take the answer of T-C2-22 and cut it after each event, once by a lost connection and once by the caller dropping the stream.
- Expect: at each cut an unfinished reasoning block or tool call is left out, and no partial signature is stored. Unfinished text stays, with exactly what had arrived; a text block that was opened and got no text leaves nothing. No tool call is given out, a finished one neither; `complete` is false; a lost connection is `transient`, and no second request goes out at any cut, also before the first block (CN4, Q63). A next request built from what was kept is accepted by CL, also for the cut that leaves only reasoning (Q14, step 0).
- Plant: a reasoning block is stored when its signature began to arrive; or the unfinished text is thrown away with it.
- Runs: [F].

**T-C2-29 How an answer ended**
- Covers S4, N9 of C1. Rows: `end_turn`, `stop_sequence` → `answered`. `tool_use` → `toolCalls`. `max_tokens` → `cutOff`. `refusal` with both details, with only a category, with none → error `declined` with what was given. `model_context_window_exceeded` → `chatTooLong`. `schema_enforcement_failed` → `malformedAnswer`. `other_new` → `other`.
- Expect: as listed. `declined` is never tried again by the client, also with text already streamed.
- Runs: [U].

**T-C2-30 A complete call in an answer that didn't end well**
- Promise 1. Covers S5. Do: an answer with one complete and valid `run_shell` call, ending with `max_tokens`, `end_turn`, `refusal`, `model_context_window_exceeded`, `schema_enforcement_failed`, `other_new`. The same with a call whose input is cut.
- Expect: the call is never given out. `refusal` is `declined`, `model_context_window_exceeded` is `chatTooLong`, `schema_enforcement_failed` is `malformedAnswer`, whether the call was whole or cut: S4's errors come first. The others are `malformedToolCall`.
- Plant: a held call is looked at before the end reason, so a refusal becomes `malformedToolCall` and is asked again.
- Runs: [F].

**T-C2-31 The last events are missing**
- Promise 1. Covers S5, S6 (Q13). Do: a text, a complete call, `message_delta` with `tool_use`, then the connection ends before `message_stop`. The same with a text answer and `end_turn`.
- Expect: `transient` without a second request, `complete` false, no call given out, tokens as last seen.
- Runs: [F].

**T-C2-32 Counting what was used**
- Promise 4. Covers S6, F10. Rows: `message_start` with fresh 10, written 2,000, read 5,000 and a last `message_delta` with output 300; numbers repeated and higher in `message_delta`; cache fields missing; `null` fields; no usage before a cut; the answer names `claude-opus-5-6-20261001` as its model.
- Expect: input 7,010, cached 5,000, written 2,000, output 300; the last number of each field wins; missing cache fields count 0; no usage gives null; `modelVersion` is the answer's name.
- Runs: [U].

## Errors

**T-C2-33 Every error answer**
- Covers X1. Rows: each status of X1's table, each 400 of T-C2-34, plus 405, 422 and 301 (as P1.3 E5 for "any other"). For each: the kind, the number of HTTP requests, and whether `retrying` events came.
- Expect: as the table. 401 and 403 are `keyRejected`, never "missing". A 404 is `modelNotFound` with the name.
- Runs: [F].

**T-C2-34 Which 400 is which**
- Promise 4. Covers X1, X1a (Q53). Rows, "recorded" where the text is step 0's own:

  | Claude's message | svapna's error |
  |---|---|
  | Recorded: a reasoning block bound to a different conversation, by a changed system text, changed tools, a changed earlier message. The text also names an `anthropic-beta` value | `reasoningRejected`, with the first message number |
  | A changed `signature`, without "bound to"; `thinking` blocks that "cannot be modified" | `reasoningRejected` |
  | Recorded: `thinking.adaptive.display: Input should be 'summarized', 'omitted'` | `settingRefused` |
  | The beta value svapna sent, nothing about a block | `settingRefused` |
  | Another beta value, nothing about a block; `display` in a message that doesn't start with `thinking.` | `invalidRequest` |
  | Starts with `You have reached your specified API usage limits`; with `You have reached your specified workspace API usage limits` | `quotaExhausted { spendLimit }` |
  | Starts with `Your credit balance is too low`, as 400 and as 402; a 402 with another text; a 402 with no body | `quotaExhausted { balance }` |
  | One of these three sentences in the middle of a message | `invalidRequest` |
  | The prompt over the context size | `chatTooLong` |
  | Recorded: an empty text; `temperature`; `thinking.type.disabled`; a forced tool; an open tool call; an object of a format that isn't closed; `minItems` of 2 | `invalidRequest` |
  | An effort that isn't allowed; a body that isn't JSON | `invalidRequest` |
  | A user's text quoted in the message, with the words "signature", "display" and "credit balance" | `invalidRequest` |

- Expect: as listed, with the rows of X1 tried from the top and "other 400" last. The texts are matched at the place Claude puts them, not anywhere.
- Plant: the row for settings is looked at first, so a rejected reasoning block counts as a refused setting and the repeat keeps the reasoning.
- Runs: [U].

**T-C2-35 Retries and their number**
- Promise 4. Covers X1, CN4. Rows on FC: 429 five times; 529 five times; 429, 529, 429, then an answer; five failures of mixed kinds; 429 with `enforced_spend_limit_reached`; a refused connection, then an answer.
- Expect: 5 attempts, 5 attempts, one counter for the third, 5 attempts, 1 attempt, 2 attempts ([pol1](pol1-try-again.md) TA1; 4 only when no answer began, TA1a, T-C2-03). Waits as P1.3 E2. Each call is one meter row with its `attempts`. `retrying` names the attempt and the reason.
- Runs: [F].

**T-C2-36 Claude's own word on retrying**
- Covers X2, X4. Rows: `x-should-retry: false` on 529 and on 429; `true` on 400, and on a fifth 429; `retry-after` 0, 7, 300, 301, 2.5, a date, `-1`, `abc`; both headers against each other; `retry-after` 900 on a 529 and on a 500 (Q21).
- Expect: `false` ends at once with the status's own kind; `true` adds nothing; 7 and 300 are waited exactly; 301 on a 429 ends the call with `rateLimited` and the seconds; 900 on a 529 or 500 ends it with `transient`, as for Gemini, with no wait; a value that can't be read counts as not given. No other header changes anything.
- Runs: [F].

**T-C2-37 An error inside the stream**
- Promise 4. Covers X1, S2, S3, CN4 (Q63). Do: `error` events of type `overloaded_error`, `api_error`, `rate_limit_error`, `invalid_request_error`, `authentication_error` and an invented one, at each of these points: (a) right after `message_start`; (b) after a ping; (c) in a reasoning block with no text yet; (d) in the middle of a note's text; (e) after a finished reasoning block; (f) after a note's event; (g) after the first piece of text; (h) after a complete tool call with nothing before it. And in (a) and (b) the connection breaks instead.
- Expect: the first two are `transient`, the third is `rateLimited`, the fourth `invalidRequest`, the fifth `authFailed`; the invented one is `transient`. In (a) and (b), before the first block, these four are tried again on a new request, with the numbers and waits of a 529 and a 429; the answer that then comes is stored alone, with part numbers from its own start, and nothing of the broken one is left. From (c) on there is one HTTP request, what was finished before is kept, and the run stops with Continue. `invalidRequest` and `authFailed` are never tried again, and neither is a broken connection. No tool call is given out in any row.
- Plant: an overload after the first piece of text is tried again, so the user reads the beginning twice; or a broken connection counts as an overload.
- Runs: [F].

**T-C2-38 Nothing private in an error**
- Promise 2. Covers X3, X4, C2-A5. Do: errors, 4xx and in-stream, whose text holds KEY-C, another `sk-ant-…` value, one cut by a line break, a request id, an organisation and a workspace id, and MARK-1 from the request. The answer's headers hold an organisation id and rate-limit numbers. Then a panic inside the client while it holds the key, and a recorded fixture.
- Expect: none of the ids or keys in the error, log, diagnostics, stored record, fixture or panic text; the rest of Claude's sentence stays readable; no log or error holds the request's body.
- Plant: the scrubber knows KEY-C but not the pattern.
- Runs: [F].

## Counting

**T-C2-39 Counting before sending**
- Covers K1. Rows: a count that works; 529, 429 and a timeout; 401; 404.
- Expect: the count's number as it is, nothing added for an answer format; the estimate for the three; `authFailed` and `modelNotFound` for the last two. A count writes no meter row, and holds the same system, tools and messages as the call would.
- Runs: [F].

**T-C2-40 The estimate**
- Covers K2, N11 of C1. Rows: bodies without a format of 1, 5, 2,500 and 2,501 bytes; a body of 2,500 bytes beside a format of 1,974 bytes; the same with a format of 1,975; Hindi text; every recorded request of step 0 that Claude answered.
- Expect: 1, 3, 1,250 and 1,251; 3,224 and 3,225; bytes count, not characters. The format is counted once, in full, never halved. For the recorded requests without tools the estimate is never below the input Claude reported; with tools it is at most 200 below (Q56). It is taken on the body exactly as it would be sent. It is held only against the model's real context size and a dream's reserve, not against the history budget (Q37).
- Runs: [U].

## Must nots

**T-C2-41 No other login is picked up**
- Promise 2. Covers CN1, R8 of C6. Setup: `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN` and `ANTHROPIC_BASE_URL` in the daemon's environment, made-up credential files of Claude Code and `ant` in a test user folder, a made-up program `ant` first on the PATH that would print a token, no key in KS. The build is a normal one; the test build has T-C6-31.
- Expect: the call ends with `keyMissing`, NET is empty, none of the files was opened and `ant` wasn't started. A login token can't be stored as a key (T-C3-04). With KEY-C in KS, only KEY-C goes out, and only to `api.anthropic.com`.
- Plant: the client falls back to `ANTHROPIC_API_KEY`.
- Runs: [C].

**T-C2-42 No other model steps in**
- Promise 4. Covers CN2. Do: OPUS answers `refusal`, then 529 five times, then 404, then an overload inside a 200.
- Expect: every request names OPUS; no field or header asks Claude for a fallback; the error reaches the caller.
- Runs: [F].

**T-C2-43 Stop ends the request**
- Promise 4. Covers S3 and P1.3 I1. Do: drop the stream before the first event, during reasoning, in a text, and while a retry waits.
- Expect: the connection closes within a second on FC, no further attempt starts, the usage handle stays readable with `complete` false.
- Runs: [F].

**T-C2-44 The recordings of step 0**
- Covers C2-A1. Do: replay each recorded answer of step 0: reasoning with a short remark and a call, two calls in one answer, an answer cut by `max_tokens` in its reasoning, a connection closed in the first block, fixed formats, tokens written to and read from the cache, counts, Haiku, and each error seen (401, 404 and the 400s of T-C2-34).
- Expect: the events, usage and errors listed beside each recording; no `note` event in any. The fixture check finds no key, token, request id, organisation or workspace id in them. Step 0 saw no declined request, no long note, no 403, 429 or 5xx; those answers are written by hand from Claude's docs, and marked so beside the recordings.
- Runs: [F].

**T-C2-45 The other two retry policies**
- Promise 4. Covers X1a, X1, X2. Do: each answer of X1's table under the policies `Standard`, `Judge` and `None`, on FC; the same status and `retry-after` from GM under the same policy.
- Expect: the kind of the error is the same under all three. Under `Standard` the attempts are those of the table. Under `Judge` and `None` the number of requests, the waits and the end are those of the Gemini client for the same status. An answer the table doesn't try again is tried once under each.
- Plant: Claude's client always uses the numbers of `Standard`, so a check waits longer than a check may.
- Runs: [F].
