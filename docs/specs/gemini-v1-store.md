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
