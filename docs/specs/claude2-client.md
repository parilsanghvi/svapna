# Spec C2: the Claude client (step 2 of the Claude plan)

**Approved by Paril, 29 Dec 2026** (plan: https://claude.ai/artifact/B5dSK3pFYCqrS62Mkds8Pv). Builds on [C1](claude1-neutral.md). Test cases: [claude2-client-tests.md](claude2-client-tests.md). Step 0 ran on 31 Dec 2026 against the real API (70 Claude calls, 5 Gemini calls); its results are written in below, marked "step 0".

## What this package delivers

A second client behind the `Provider` interface. It turns svapna's request into a Messages API request, reads the streamed answer into svapna's events, and maps errors. Nothing calls it yet.

## The endpoint

- **E1** Origin `https://api.anthropic.com`. `POST /v1/messages` with `stream: true`; `POST /v1/messages/count_tokens` for counts.
- **E2** Headers: the key in `x-api-key`, marked sensitive; `anthropic-version: 2026-10-21`; `content-type`; `anthropic-beta` only when the request uses a beta (E3).
- **E3** Betas svapna may send: `thinking-display-updates-2026-08-18` (call 8 of the plan) and nothing else. The repair of C3 R3 needs no beta: the repeat without reasoning was accepted, also with a tool call open (step 0).
- **E4** Timeouts as for Gemini: 30 seconds to connect, 300 to the first event, 120 without a byte. A `ping` counts as a byte.

## Models

- **M1** Table: `claude-opus-5-6` and `claude-sonnet-5-6` (context 1,000,000, output 128,000, tools, levels `low`, `medium`, `high`, `xhigh`, `max`, default `medium`), `claude-haiku-5-5` (the same sizes and levels, default `medium`; above 100,000 tokens only its price rises), `claude-fable-5-2` (the same sizes and levels, default `high`). Notes: Opus, Sonnet and Fable yes, Haiku no (Anthropic's list). None has `decide`, `flex` or a tokens-per-minute limit. An unlisted `claude-` name counts as a chat model with tools, unknown sizes, no levels: neither `thinking` nor an effort is sent, and the output limit is 64,000.
- **M2** `decide` answers `invalidRequest` with no HTTP request.

## The request

- **Q1 Order and sameness.** The same svapna request gives the same bytes. Within a task, a request's messages are the previous request's messages plus new ones at the end.
- **Q2 System.** One text block; left out when empty.
- **Q3 Tools.** Name, description and `input_schema` as declared, in the declared order; left out when empty. "Text only" (P1.3 `no_tool_calls`) sends `tool_choice: { "type": "none" }` and keeps the tools.
- **Q4 Messages.** User and tool messages become `user`, model messages become `assistant`. Neighbours of the same role become one message. In a `user` message, all `tool_result` blocks come first, then the texts, each group in its stored order.
- **Q5 Tool calls.** A call Claude made goes back with every field it came with (its id, and fields svapna doesn't know, such as `caller`), kept in the part's `provider` value. Any other call goes under svapna's call id, which Claude accepts (step 0, `call_0000`). A result uses its call's id.
- **Q6 Results.** A text output goes as it is; any other JSON value as compact JSON text. A failed tool sends its message with `is_error: true`. An empty output sends the content `(no output)`.
- **Q7 Nothing empty.** No empty text block and no empty message is sent: an empty text gives a 400 (step 0). A text of only white space, a request that starts with a model's message, and a model's message with nothing but reasoning are accepted and sent as stored.
- **Q8 No open call.** If a tool call has no result right after it, the client sends nothing and answers `invalidRequest`, with a fault line in the log. (svapna always stores a result, P1.5 S3; this only guards.)
- **Q9 Thinking.** `thinking: { "type": "adaptive" }` for every listed model; `display: "updates"` only on an agent request that asks for notes, to a model whose row in M1 says "notes". `output_config.effort` is the request's level, else the model's default from M1. Neither `temperature` nor a forced tool choice nor a prefilled answer is ever sent.
- **Q10 Reasoning.** A request says from which message on reasoning may be sent (C3 R1, R3). Before that point every `thinking` and `redacted_thinking` block is left out; from it on, every one is sent exactly as received, also when its text is empty.
- **Q11 Output limit.** The request's own limit, else the model's output size from M1.
- **Q12 Cache marks.** The request says how it is used: `conversation`, `fixedInstructions` or `once`. *Conversation:* up to four marks (5-minute lifetime): the end of the system prompt (tools included, since they come first), the end of the tasks before the previous one, the end of all earlier tasks, the end of the newest message. A mark that would fall on a reasoning block moves to the nearest earlier block that isn't one, in an earlier message if need be, and is left out if there is none; two marks on one block are one. Without a system prompt, its mark goes on the last tool. *Fixed instructions:* only the system prompt. *Once:* none.
- **Q13 Fixed answer formats.** svapna's schemas go into `output_config.format` after a translation: every object gets `additionalProperties: false`; `maxItems`, `minItems` above 1, `minimum` and `maximum` are taken out. The rules taken out are checked on the answer by the caller's own parser. A schema with a keyword the translation doesn't know fails a test, not a user's request.

## The answer

- **S1** Events map in order: a text block gives `textDelta`s and a `partEnd`; a tool call is held back until `message_stop` (S5), then given in order; a reasoning block gives a `partEnd` for an empty text part whose `provider` value holds the whole block. `redacted_thinking` is kept the same way. Unknown block and event types are skipped, with one log line per kind and call.
- **S2** A reasoning block whose text isn't empty is a note (Q9). Its text goes out as one `note` event with its part number when the block is finished, never in pieces. A note whose text is exactly `This part of the response was interrupted before it finished.` stands for a cut answer (Claude's docs) and gives no `note` event. Without Q9's display setting, a reasoning text that arrives anyway is stored in the block and shown to nobody.
- **S3** When a stream ends early (a stop, a cut connection), an unfinished reasoning block or tool call is left out: a signature that isn't whole is never stored. Unfinished text stays, as in P1.4 H4 and P1.5 S3.
- **S4** How it ended: `end_turn` and `stop_sequence` are `answered`; `tool_use` is `toolCalls`; `max_tokens` is `cutOff`; `refusal` is the error `declined` with `category` and `explanation` when Claude gives them; `model_context_window_exceeded` is the error `chatTooLong`; `schema_enforcement_failed` is `malformedAnswer`. Any other reason is `other`, stored as it is.
- **S5** Tool calls are given out only when the answer ended with `tool_use`. S4's errors come first: a held call of an answer that was refused, too long or malformed is dropped, and the error stands. With any other end, or input that isn't a JSON object, the answer ends `malformedToolCall` (P1.4 V1 then asks again). A call without any input text has the input `{}`.
- **S6** Usage: `inputTokens` is `input_tokens` + `cache_creation_input_tokens` + `cache_read_input_tokens`; `cachedInputTokens` is the read part, `cacheWriteTokens` the written part; `outputTokens` as given, reasoning included. The last numbers in the stream win. `complete` is true only after `message_stop`. `modelVersion` is the answer's `model`.

## Errors

In the code, `quotaExhausted { spendLimit }` and `{ balance }` are the error `creditExhausted` with that cause, beside Gemini's `quotaExhausted`.

- **X1**

| Answer | svapna's error | Tried again |
|---|---|---|
| 400 whose message says a reasoning block is "bound to a different conversation", or names a `signature` (step 0: ``messages.1.content.0: Invalid `signature` in `thinking` block. The block is bound to a different conversation. …``, type `invalid_request_error`), or says that `thinking` blocks "cannot be modified" (Anthropic's errors page) | `reasoningRejected` | by the run, once (C3 R3) |
| 400 whose message starts with `You have reached your specified API usage limits` or `You have reached your specified workspace API usage limits` | `quotaExhausted { spendLimit }` | no |
| 400 or 402 whose message starts with `Your credit balance is too low`, any other 402 | `quotaExhausted { balance }` | no |
| 401, 403 | `authFailed { keyRejected }` | no |
| 404 | `modelNotFound` | no |
| 413, or a 400 for a prompt over the context size | `chatTooLong` | no |
| 429 with the code `enforced_spend_limit_reached` | `quotaExhausted { spendLimit }` | no |
| other 429 | `rateLimited` | as P1.3 E2: at most 5 attempts |
| 408, 409, 500, 502, 503, 504, 529, no connection | `transient` | as P1.3 E4 and [pol1](pol1-try-again.md) TA1: at most 5 attempts; 4 when the connection stood and Claude then sent nothing at all (TA1a). Never one once anything of the answer has gone out (CN4) |
| 400, not of the first row, whose message starts with `thinking.` and names `display` (step 0: `thinking.adaptive.display: Input should be 'summarized', 'omitted'`), or names the beta value svapna sent | `settingRefused` | by the run, once (C3 T2) |
| other 400 | `invalidRequest` with Claude's message | no |
| `error` event inside the stream | by its `type`: `overloaded_error` and `api_error` are `transient`, `rate_limit_error` is `rateLimited`, any other known type as the row of its HTTP status, an unknown type `transient` | as above, but only while nothing of the answer has gone out (CN4) |

- **X2** `x-should-retry: false` ends the attempts at once; `true` never adds an attempt beyond the table. `retry-after` is honoured up to 300 seconds, as for Gemini; a longer one ends the call: a 429 with `rateLimited` and the seconds, any other with `transient`.
- **X3** Claude's error text is scrubbed as Gemini's: the key, anything that looks like `sk-ant-…`, request ids, organisation and workspace ids. No error, log or fixture holds a request body.
- **X1a** The rows are tried from the top. Claude's text for a rejected reasoning block names an `anthropic-beta` value too, so the first row is always looked at first; "other 400" is tried after every other 400 row. The numbers of attempts are those of the `Standard` policy; for the policies `Judge` and `None` the rules hold as for Gemini (P1.3, D6 C7).
- **X4** Response headers are read for `retry-after` and `x-should-retry` only.

## Counting

- **K1** `count` asks `count_tokens` with the request without `stream` and `max_tokens`. If that fails for a reason other than the key or the model, it answers the estimate.
- **K2** The estimate is the request body's bytes without the answer format, divided by 2 and rounded up, plus the format's bytes in full. (Step 0: 2.3 to 3.5 bytes a token for code and instructions, and up to 120 tokens more for a short request with tools, which the estimate may miss; but a format of 1,974 bytes cost 1,602 tokens. The free count equals the real input exactly, format included.)

## Must nots

- **CN1** Approved methods only (Paril, 29 Dec 2026): svapna's users give a Claude Console API key. No other login; no token of a Claude subscription, of Claude Code or of `ant` is read or accepted. The one exception is the build for our own tests (C6 R8), and none of it is in a build a user gets.
- **CN2** No fallback to another model, neither by Claude's API nor by the client.
- **CN3** No reasoning text is asked for, logged or shown. (Notes that were asked for are not reasoning: S2.) A test sends an answer with reasoning text and finds it nowhere but in the stored block.
- **CN4** No retry once anything of the answer has gone out: a piece of text, a note or a finished block. Claude reports an overload also inside a 200 answer, before its first block; that is retried like a 529. A connection that breaks or goes silent inside a 200 is not, even before the first block: Claude may already have been paid for its reasoning, and P1.3 E4 has the same rule. In those cases, and after that point, the run stops as today when an answer breaks off, and the user can press Continue. (For Gemini P1.3 E4 stays as it is.)

## Acceptance checks

- **C2-A1** The recorded answers of step 0 replay to the expected events, usage and errors.
- **C2-A2** Two requests of one task: the second starts with the first, byte for byte, up to the end of the first one's messages (cache marks aside).
- **C2-A3** A tool loop with reasoning goes back unchanged: the blocks in request two equal the blocks received.
- **C2-A4** Every one of svapna's answer formats translates to a schema with only the keywords Claude's page lists.
- **C2-A5** The key is in no error, log line, panic text, stored record or test recording.
