# Spec: Gemini API v1 and `store: false`

**Decided by Paril, 9 Dec 2026** (thread "V1 feedback"): bring the Gemini API version up to date, as its own PR after PR 119's measurements; send `store: false` on every request, with no setting. Fable settled the plan's conditions (on Paril's veto list). Amends P1.3 G1 (the request path) and G2 (the request body). Base: PR 119's branch. Tests come from the separate test agent.

## Why

svapna calls `https://generativelanguage.googleapis.com/v1beta/...`. Google's api-versions page (read 9 Dec) calls `v1` the "Stable version of the API". The Gen AI SDKs default to `v1` since their November 2026 releases. Function calling, system instructions, thinking and structured output are listed on both versions. `v1beta` keeps early features, among them explicit context caching. Since 26 Oct 2026, new paid-tier projects store every `generateContent` and `streamGenerateContent` request by default: the full prompt, the response and earlier turns, for 55 days. A request-level `store` field (top level of the body, boolean) "takes precedence over the project-level logging config" (API reference, read 9 Dec). svapna keeps its own records locally and needs none of that.

## Version (GV)

- **GV1** The API path prefix (`API_PREFIX` in crates/provider/src/gemini/request.rs) becomes `/v1/models/` for `streamGenerateContent` and `countTokens`. This applies only if GK1 passes. If any GK1 item fails or differs, the prefix stays `/v1beta/models/`, the PR ships GS1 only, and the evidence goes to Paril.
- **GV2** One version for every call. There is no per-endpoint mix and no version setting.

## Store (GS)

- **GS1** Every `streamGenerateContent` body carries `"store": false` at the top level of the body (key order as serde_json writes it today). The value never changes within a chat, so P1.5 C3 and TH13 hold between consecutive calls. The first request of an existing chat after the upgrade differs once, a one-time cache reset, as with a prompt version change.
- **GS2** The `countTokens` body's wrapped `generateContentRequest` carries no `store` field: countTokens generates nothing.
- **GS3** No setting, config key or UI. docs/versions.md records the field, its source and the date.

## Live check (GK1, Paril approved about 10 calls)

Each item is recorded with `svapna-record-fixture` or the PR build's daemon on the scratch home, on `v1`. Results go in docs/versions.md and the PR.

1. A streamed text reply over SSE: chunk shape, the final chunk's `finishReason`, and where `usageMetadata` arrives with its field names.
2. A turn of two parallel function calls with thought signatures, sent back with their results: accepted, and the reply continues.
3. A request with `"store": false`: accepted on `streamGenerateContent`.
4. A repeated prefix of at least 4,096 tokens, sent twice: the second reply shows a non-zero `cachedContentTokenCount`, not only the field.
5. `countTokens` with the `generateContentRequest` wrapper: accepted, with the same count field.
6. The 400 body for an invalid argument, and the 401/403 body for an invalid key (`--invalid-key`, which spends no quota): the same shapes svapna's classifier reads.
7. CK1 again on `v1`: a chat whose earlier task holds shortened history, and whose next task gets at least two requests: no 400.

## Must nots

- **GN1** No other request field changes. No thinking level is sent (thinking-level is its own package).
- **GN2** No change to the model, its pin or the 429 classifier unless GK1 shows a different body shape. A different shape goes to Paril first.

## Acceptance

- **GV-A1** The stream and countTokens paths both use the same prefix (GV1, GV2), and the recorded fixtures' paths match it.
- **GS-A1** Every stream body has top-level `"store": false`. Two consecutive requests of one task are still prefix-identical (C3). countTokens bodies carry no `store`.
- **GK-A1** GK1's seven results recorded; any failure keeps `v1beta` (GV1).

## Settled by Fable (on Paril's veto list)

Stay on `v1beta` on any GK1 difference, no mixing; CK1 re-run on `v1`; a real cache hit, not only the field; `store` held until PR 119's measurements were done. Engineering default (this spec): countTokens carries no `store` (GS2).

FYI for Paril: `v1` has no explicit context caching, so switching closes that route unless svapna returns to `v1beta`. The API reference index lists only `v1beta` paths; GK1 is what shows `v1` works.

## Clarifications for the test agent, 10 Dec

- **H1** GK1.4 may send the repeated prefix a third time if the second reply shows zero cached tokens (implicit caching is best effort); zero on both repeats is a fail.
- **H2** GK1's live recordings are not committed as fixtures; their results are rows in docs/versions.md, labelled GK1.1 to GK1.7.
- **H3** `store` sits where serde_json's sorted keys put it; only "top level" matters.

## Live check, 29 Dec 2026

All seven GK1 items passed on `v1` with `gemini-helium`, so GV1 stands; the results are in docs/versions.md. Two things changed since this spec was written:

- **H4** The Decisions API (A2 G1) exists on `v1beta` only and has no `store` field, so `/v1beta/decisions` stays as it is. GV1, GV2 and GS1 are about `streamGenerateContent` and `countTokens`.
- **H5** GK1 also covers the fields added since: the thinking level, the output limit, an answer's schema, `toolConfig` and the flex tier.

## Cache writes (CW, issue 436)

From 12 January 2027 Google charges 1.25 times the input price for input it writes into its cache, on all Gemini 4 models, `gemini-helium` included. Reading stays at 0.05 times. Nothing is cached below 4,096 input tokens. A request can switch new writes off; reading goes on.

- **CW1** A `streamGenerateContent` body carries `"cacheControl": {"mode": "OFF"}` at the top level unless its `CacheUse` is `Conversation`. So dreams, Auto's strong check and the check at a task's end pay for no write. The field goes to every Gemini model (live check below). The golden test's own judge isn't covered: it builds its requests itself, and they stay far below 4,096 tokens.
- **CW2** The agent loop says `Conversation` for Gemini too, as it does for Claude. Gemini reads only the word, not the places. A chat's requests are byte for byte what they were.
- **CW3** The `countTokens` body carries no `cacheControl`.
- **CW4** No Claude request changes. The Decisions API has no caching and gets no field.
- **CW5** The golden test's recording is compared without the field, as without the flex tier (D11): it changes the price and no answer.
- **CW6** No setting. The costs the window shows and the nightly limit stay as they are: a dream writes nothing, and the most a night can cost prices every token as output, which is dearer than a cache write. The end look runs real chats within a limit in dollars, so it prices input that wasn't read from the cache as written ($1.875 a million).
- **CW7** Debates get no cache hit on Gemini, long cases included, so they lose nothing (D5 DB2 hoped for one). Google puts an answer's schema before the latest user turn, each of the three speakers has its own schema, and what stands before it is far below 4,096 tokens.

Why `FixedInstructions` counts as no conversation here: the strong check's instruction is about 1,250 tokens, and a cached beginning needs 4,096, so no later check could read it (A2 S5).

- **CW-A1** Each kind of call: every question a dream asks (reading, grouping, the three debate speakers, the compare and bench questions), the strong check and its second ask, the task-end check and its second ask carry the field; every step of a chat on Gemini lacks it, also after a tool call, in a second task, in a retry, in a resumed chat and after a change of provider.
- **CW-A2** Claude's requests are byte-identical to before.
- **CW-A3** The recorded golden run replays without a new recording.
- **CW-A4** `countTokens` bodies carry no `cacheControl`.
- **CW-A5** The strong check's instruction is below 4,096 tokens by the repo's estimate.
- **CW-A6** The end look's cost and its estimate in advance count 1,000 fresh input tokens of a Gemini 4 chat as 1,875,000 billionths of a dollar.

**Live check before the merge, 2 Jan 2027:** passed. Calls with the same body a dream sends (instruction, schema, output limit, `store: false`, `cacheControl`) on the v1 stream path were answered by `gemini-helium` on flex, `gemini-4-hydrogen`, `gemini-3.5-flash`, `gemini-3.1-flash-lite` (the oldest Gemini model this key may call) and `gemma-4-31b-it`. So the field goes to every model. `gemini-2.5-flash` and `gemini-2.5-pro` are listed but closed to new users (404), so an older account's use of them is unchecked.

After 12 January a few calls above 4,096 tokens, each with a text of its own, show on the bill that it works.
