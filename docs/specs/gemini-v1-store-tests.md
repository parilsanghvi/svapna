# Gemini API v1 and `store: false`: test cases (written from the spec, before any code)

Test agent, 10 Dec. Source: `docs/specs/gemini-v1-store.md` (Paril, 9 Dec) on `claude/project-thread-7w48zk-v1` at a25b774. Also used: P1.3 (G1, G2, F5, V12, V22, V24, V27), P1.5 C3, task-boundary CB6 and CK1 (`task-boundary-context-tests.md`, T-CB-29), and the existing test docs and tests: `p1.3-provider-tests.md` (conventions, fixtures, T-P1.3-27, 97, 99, 109, 128), the provider tests in `crates/provider/tests/p1_3/` and the C3 helpers in the daemon tests. The cases below were written before reading the code for this change (a repo-wide search for `v1beta` showed three lines of the new `request.rs` in passing; nothing else of it was read).

Case ids are T-GV-01 to T-GV-25.

## Conventions

Layers are P1.3's: **[P]** provider test with the fake transport and a paused clock (`crates/provider/tests/p1_3/`); **[D]** daemon test with the in-process `TestDaemon` and the fake transport; **[S]** static check (a Rust test reading repo files); **[OD]** on demand; **[M]** manual, Paril's key; **[R]** review.

- **PFX** = the API path prefix the build sends. On this branch it is `/v1/models/` (GV1). If GK1 fails, the PR ships GS1 only and PFX stays `/v1beta/models/`; every case below then runs with that PFX unchanged, and only T-GV-01's literal changes. Tests hold PFX in one constant in the test support, written out as a literal (not read from the code), so the fallback is a one-line change.
- **STREAM(m)** = `PFX + m + ":streamGenerateContent?alt=sse"`; **COUNT(m)** = `PFX + m + ":countTokens"`.
- **BODY(r)** = a captured request's body parsed as JSON. **TOP(r)** = BODY(r)'s top-level key set.
- **STORE(r)**: BODY(r) is an object whose top-level `store` is the JSON boolean `false` (not `"false"`, not `0`, not `null`), and the raw body bytes contain the key `"store"` exactly once.
- **NOSTORE(r)**: no `store` key at any depth of BODY(r).
- **C3(a, b)**: P1.5's checker as amended by CB6 (`c3_plus` in `crates/daemon/tests/p1_4/support.rs`, `h::c3` in `p1_5/h.rs`, `prefix_rule` in `p2_4/a_tools.rs`): every field but `contents` equal, `contents` an element-wise prefix.

---

## Version (GV1, GV2, GV-A1)

**T-GV-01 The stream path uses the v1 prefix**
- Verifies: GV1, GV-A1, P1.3 G1.
- Pre: [P]. Fixture `synthetic-text-answer`; model `gemini-4-hydrogen`.
- Steps: one call; read the captured request.
- Expected: `POST`, path exactly `/v1/models/gemini-4-hydrogen:streamGenerateContent?alt=sse`; the path holds no `v1beta`, no `key=`; the origin and the key header are unchanged (`https://generativelanguage.googleapis.com`, `x-goog-api-key`).
- Auto: yes, [P] (amends T-P1.3-109).

**T-GV-02 The countTokens path uses the same prefix**
- Verifies: GV1, GV2, GV-A1.
- Pre: [P]. A TPM set for the model so the pre-send check runs; responses: `count(1500)` with TPM 1000 (pre-send ending), and in a second run `count(n)` under the TPM followed by `synthetic-text-answer`.
- Expected: run 1: one request, path exactly COUNT(`gemini-4-hydrogen`) = `/v1/models/gemini-4-hydrogen:countTokens`. Run 2: two requests, the count at COUNT(m) and the stream at STREAM(m); both start with the same PFX (one version within one call).
- Auto: yes, [P] (amends T-P1.3-27).

**T-GV-03 After-the-fact countTokens on an input-token 429 uses the same prefix**
- Verifies: GV2.
- Pre: [P]. No TPM known; `synthetic-429-input-tokens`, then a count, then as in T-P1.3-32.
- Expected: every request of the call (stream, count, any retry) starts with PFX; the count is at COUNT(m).
- Auto: yes, [P].

**T-GV-04 Safe model names reach the URL under the new prefix**
- Verifies: GV1, P1.3 G1.
- Pre: [P]. The T-P1.3-97 names: `gemini-4-hydrogen`, `gemini-2.5-flash`, `a_b`, `x.`, `-x`, `A9`.
- Expected: each request path is exactly STREAM(name).
- Auto: yes, [P] (amends T-P1.3-97).

**T-GV-05 No version mix across a run of every path**
- Verifies: GV2.
- Pre: [P]. Runs that between them reach every request kind the provider makes: plain stream, retries after 429 and 503, pre-send count, after-the-fact count, in-stream input-token count.
- Expected: across every captured request, the path starts with PFX; no path contains `v1beta` (or, in the fallback, `/v1/`).
- Auto: yes, [P].

**T-GV-06 The fixtures' recorded paths match what the build sends**
- Verifies: GV-A1, P1.3 F5 and T-P1.3-128.
- Pre: [S]. Every file in `crates/provider/tests/fixtures/`.
- Expected: each fixture's `request.path` starts with PFX and ends with `:streamGenerateContent?alt=sse` or `:countTokens`; a fixture used as a countTokens answer (`synthetic-count-tokens-*`) records COUNT(m), every other one STREAM(m). The expected path is also checked against a real captured request: the path the provider sends for `synthetic-text-answer` equals that fixture's recorded path, byte for byte. Synthetic fixtures carry no `v1beta` in their path. A synthetic body that quotes the API version (the 404's message) names the version of PFX.
- Auto: yes, [S].

**T-GV-07 No v1beta left in the product, and no version setting**
- Verifies: GV1, GV2.
- Pre: [S]. `crates/*/src`, `app/src`, `app/src-tauri/src`, `scripts/`.
- Expected: no `v1beta` in any of them (doc comments included); no config key, environment variable, CLI flag or UI field naming an API version (search for `api_version`, `apiVersion`, `API_VERSION`, `v1beta`, `"v1"` in config and settings code; [R] confirms).
- Auto: yes, [S] for `v1beta`; [R] for "no setting".

**T-GV-08 The recorder uses the same prefix**
- Verifies: GV2, GK1 ("on `v1`").
- Pre: [R] + [OD]. `svapna-record-fixture` with a request file and `--invalid-key` (spends no quota), and once with `--count-tokens`.
- Expected: the fixture it writes records STREAM(m) (or COUNT(m) with `--count-tokens`); the recorder builds its URL from the provider's one prefix, not a copy.
- Auto: [R]; [OD] by hand.

## Store (GS1 to GS3, GS-A1)

**T-GV-09 Every stream body carries top-level store false**
- Verifies: GS1, GS-A1.
- Pre: [P]. Three request shapes: (a) one user message, empty system, no tools; (b) system instruction, user, model (text and a tool call), tool result, two tool declarations; (c) a conversation with signed parts (`synthetic-tool-call-signed` echoed back as in T-P1.3-09).
- Expected: STORE(r) for each. `store` is a sibling of `contents`, never inside `contents`, `systemInstruction`, `tools` or a `generationConfig`.
- Auto: yes, [P].

**T-GV-10 No other request field changes**
- Verifies: GN1, P1.3 V27.
- Pre: [P]. Shapes (a) and (b) of T-GV-09.
- Expected: (a) TOP = {`contents`, `store`}; (b) TOP = {`contents`, `store`, `systemInstruction`, `tools`}. No `generationConfig`, `thinkingConfig`, `safetySettings`, `cachedContent` or `toolConfig`. With `store` removed, BODY equals what T-P1.3-99, 110 and 79 to 83 expect today (contents, system instruction and tool declarations unchanged).
- Auto: yes, [P] (extends T-P1.3-99).

**T-GV-11 Key order is serde_json's, and stable**
- Verifies: GS1 ("key order as serde_json writes it today").
- Pre: [P]. Shape (b), sent twice from two provider instances.
- Expected: the raw body bytes equal `serde_json::to_vec` of BODY(r) (the body is serde_json's own output: no hand-written key order); the two sends are byte-identical.
- Auto: yes, [P].

**T-GV-12 Every attempt of a call carries it, byte-identical**
- Verifies: GS1, GS-A1 ("every stream body").
- Pre: [P]. (a) 429 per-minute twice then success; (b) 503 then success; (c) TPM set: a pre-send count under the limit, then the stream; (d) an input-token 429, the count, then the call's ending.
- Expected: STORE(r) on every stream request; within a call every stream attempt's body is byte-identical to the first.
- Auto: yes, [P].

**T-GV-13 countTokens carries no store**
- Verifies: GS2, GS-A1.
- Pre: [P]. The count requests of T-GV-02 run 2 and T-GV-03.
- Expected: NOSTORE(count) (neither at the top nor inside `generateContentRequest`). The wrapper is otherwise unchanged: `generateContentRequest` holds every top-level field of the same call's stream body except `store`, with equal values (`contents`, and `systemInstruction` and `tools` when present).
- Auto: yes, [P].

**T-GV-14 Consecutive requests of one task stay prefix-identical**
- Verifies: GS1, GS-A1, P1.5 C3, CB6.
- Pre: [D]. A task of three model calls (a tool turn with two parallel calls, then a text answer), then a second task in the same chat (a `fin` close in between).
- Expected: STORE on every model request; C3 between each consecutive pair (the existing helpers compare every field but `contents`, so `store` must be equal on both sides); C3+ across the task boundary. A resumed chat (P1.5 restart) keeps STORE and C3 against the reference.
- Auto: yes, [D] (an added assertion in the existing C3 runs).

**T-GV-15 store is never persisted or shown**
- Verifies: GS1 (request-only), GS3.
- Pre: [D]. After T-GV-14's run.
- Expected: no `store` key in any record of `messages.jsonl`, in `chat.get` or in any event; `daemon.log` and the provider's diagnostics hold no request body (unchanged rule).
- Auto: yes, [D].

**T-GV-16 No setting, and the field recorded**
- Verifies: GS3, GK-A1.
- Pre: [S] + [R].
- Expected: `docs/versions.md` has a row naming the `store` field, its source (the API reference) and a date; a row for the API version (`v1` or, on fallback, `v1beta` with the failing GK1 item); and GK1's seven results (T-GV-25). [R] no config key, protocol field or UI control for `store`; the config loader's known keys are unchanged.
- Auto: [S] for presence; [R] for values and for "no setting".

## Live check (GK1), manual

All [M], on Paril's key, about 10 calls, through `svapna-record-fixture` (request file with top-level `"store": false`) or the PR build's daemon on the scratch home, on `v1`. Run T-GV-19 first: if `v1` refuses `store`, every later item would fail for that reason, and the order shows it. Each live fixture is scrubbed by the recorder and passes the F3 check before commit. Record each result in `docs/versions.md` (Models and provider build-time checks) and the PR. Any failure or difference: stop, keep `v1beta` (GV1), and send the evidence to Paril.

**T-GV-17 GK1.1 Streamed text reply**
- Steps: one text request (system instruction, one user message, no tools).
- Record: HTTP status and `content-type`; the SSE line endings; each chunk's shape (`candidates[0].content.parts[].text`, `role`); the final chunk's `finishReason`; which chunks carry `usageMetadata` and its field names (`promptTokenCount`, `candidatesTokenCount`, `thoughtsTokenCount`, `totalTokenCount`, `cachedContentTokenCount`, any new one); `modelVersion`; `responseId`.
- Pass: the same shape svapna's parser reads on `v1beta`; the recorded fixture replays through the provider's stream test (T-P1.3-01) with EG holding and `finished { STOP }`.

**T-GV-18 GK1.2 Two parallel function calls with thought signatures**
- Steps: a request with two tools that invites two calls in one turn; send the reply back with both `functionResponse`s, signatures echoed in place.
- Record: the parts of the first reply (two `functionCall`s, their `id`s if any, which part carries `thoughtSignature`); the second request's status; the second reply's first part kind.
- Pass: the first reply has two calls and at least one signature; the second request is accepted (no 400, no `MISSING_THOUGHT_SIGNATURE` finish) and the reply continues (text or further calls).

**T-GV-19 GK1.3 store false accepted**
- Steps: one `streamGenerateContent` request whose body has top-level `"store": false` (can be the T-GV-17 request).
- Record: status; the error body if any (for example an "Unknown name" 400).
- Pass: 2xx and a normal stream.

**T-GV-20 GK1.4 A real implicit cache hit**
- Steps: a request whose prefix (system instruction plus history) is at least 4,096 tokens, sent twice within a minute, identical but for nothing (or a new last user message).
- Record: both replies' `promptTokenCount` and `cachedContentTokenCount` (absent, 0 or a number), and the seconds between the calls.
- Pass: the second reply's `cachedContentTokenCount` is greater than 0. The field alone, or 0, is a fail (Fable: "a real cache hit, not only the field").

**T-GV-21 GK1.5 countTokens with the wrapper**
- Steps: `svapna-record-fixture --count-tokens` on a request file; the body is `{ "generateContentRequest": { "model": "models/<m>", "contents": ..., ... } }` with no `store`.
- Record: status; the response fields (`totalTokens`, and any others such as `cachedContentTokenCount` or `promptTokensDetails`).
- Pass: 2xx with `totalTokens` a number.

**T-GV-22 GK1.6 Error bodies**
- Steps: (a) one request with an invalid argument (for example a function declaration with an empty name); (b) `--invalid-key` (spends no quota).
- Record: each status and the body's `error.code`, `error.status`, `error.message` and `error.details[]` (`@type`, `reason`).
- Pass: (a) 400 `INVALID_ARGUMENT`, classified `invalidRequest`; (b) the 400 `API_KEY_INVALID` (or a 401/403) shape svapna's classifier maps to `authFailed { keyRejected }`. Replaying both recorded fixtures through T-P1.3-46 and T-P1.3-68 gives the same events as their synthetic counterparts.

**T-GV-23 GK1.7 CK1 again on v1**
- Steps: T-CB-29's setup on the PR build: a chat whose first task holds shortened history (stubbed `write_file.content`, a stubbed `edit_file`, a stubbed result, a turn of parallel calls with signatures kept), closed; a next task that makes at least two model requests.
- Record: each request's status; input tokens of the next task's first request; `cachedInputTokens` on its second request (observation).
- Pass: no 400 on any request.

**T-GV-24 GK1 budget**
- Record: the number of generating calls GK1 spent (countTokens and `--invalid-key` calls listed apart).
- Pass: about 10 (Paril's approval); anything well over goes to Paril before more calls.
- Auto: [M].

**T-GV-25 GK1 results recorded, and the version follows them**
- Verifies: GK-A1, GV1.
- Pre: [S] + [R].
- Expected: `docs/versions.md` holds the seven GK1 results with a date and source. If all pass, PFX is `/v1/models/`; if any fails, PFX is `/v1beta/models/`, the PR ships GS1 only, and the failure's evidence is in the PR for Paril. The live fixtures, if committed, are named without `synthetic-` and T-P1.3-128 / T-GV-06 accept them (their path is the PFX they were recorded on, and must equal the build's PFX).
- Auto: [S] for presence; [R] for the decision.

---

## Tests to update

| Existing test or fixture | Amended expectation |
| --- | --- |
| T-P1.3-109, `crates/provider/tests/p1_3/requests.rs` `t109_url_and_key` (line 233) | Path is STREAM(`gemini-4-hydrogen`) = `/v1/models/gemini-4-hydrogen:streamGenerateContent?alt=sse` (T-GV-01). |
| T-P1.3-27, `limits.rs` `t27_counted_over_tpm` (line 51) | Count path is `/v1/models/gemini-4-hydrogen:countTokens` (T-GV-02). |
| T-P1.3-97, `limits.rs` `t97_safe_model_names` (line 347) | Path is STREAM(name) (T-GV-04). |
| T-P1.3-128, `statics.rs` `t128_fixture_inventory` (line 211) | Each fixture's path starts with PFX and matches its endpoint (T-GV-06). |
| T-P1.3-99, `requests.rs` `t83_t99_request_contents` | Also asserts STORE and the exact TOP sets of T-GV-10; empty system and tools are still left out. |
| The 29 synthetic fixtures in `crates/provider/tests/fixtures/` | `request.path` moves from `/v1beta/models/...` to `/v1/models/...` (27 stream, 2 count). `synthetic-404.json`'s message text "API version v1beta" names v1. No other byte changes. No live fixture exists yet. |
| T-P1.3-28 and 30, `limits.rs` `body_len` and the estimate at line 218 | Unchanged: they measure the body the provider sends, so the added `store` bytes are in both sides. |
| P1.5 C3 checkers: `daemon/tests/p1_4/support.rs` `c3_plus`, `p1_5/h.rs` C3, `p2_4/a_tools.rs` `prefix_rule` | Unchanged: `store` is equal on both sides; T-GV-14 adds a STORE assertion to the runs that use them. |
| Agent and daemon estimate tests over `contents` only (`agent/tests/p1_4/context.rs`, `daemon/tests/p1_4/context.rs`, `p2_5/w_boundary.rs`, `task_boundary/calc7.rs`, `task_boundary/support.rs` `diff`) | Unchanged: they read `contents`, not the whole body. |
| Daemon tests that pick requests by path (`p1_4/support.rs` line 107, `perf_log/c_model.rs` line 136, `p1_5/crash.rs` line 179) | Unchanged: they match `:streamGenerateContent`, not the prefix. |
| `agent/tests/perf_same`, `protocol/tests/protocol.rs` golden fixtures | Unaffected: tool output bytes and IPC shapes, not model requests. |

## Ambiguities found while writing

1. **GS1 "key order as serde_json writes it today".** With serde_json's default map (no `preserve_order`), keys come out sorted, so `store` lands between `contents` and `systemInstruction`. T-GV-11 checks that the bytes are serde_json's own output, not a particular position.
2. **GK1.4 with a zero.** Implicit caching is best effort. The spec does not say whether one retry is allowed inside the ~10-call budget before a 0 counts as a fail, or whether a `v1beta` baseline is taken to compare. T-GV-20 treats one 0 as a fail, as written.
3. **GK1 through the recorder.** `svapna-record-fixture` sends the request file as given, so item 3 depends on the file carrying `store`; items run through the daemon get it from the build. T-GV-19 asks for it to be the first call so a refusal does not mask the other items.
4. **Live fixtures and T-P1.3-128.** The inventory test still asserts every fixture is synthetic ("no live fixtures yet"). If GK1's recordings are committed, that assertion changes; the spec does not say whether they are committed.

## Automation

Written after reading the code commit 4634156 (`request.rs`: `API_PREFIX` is `/v1/models/`; `request_body` inserts `store: false` last; `count_tokens_body` removes it before wrapping; `transport.rs` doc comment). The recorder builds its paths with `stream_path` and `count_tokens_path`. The workspace does not enable serde_json's `preserve_order`, so `store` is written between `contents` and `systemInstruction`.

PFX is `support::PFX` in `crates/provider/tests/p1_3/support.rs`. On a GK1 failure, change that line and T-GV-01's literal in `requests.rs` `t109_url_and_key`, and move the fixtures' paths back.

| Case | Where | Notes |
| --- | --- | --- |
| 01 | provider `requests.rs` `t109_url_and_key` | the literal `/v1/models/...` path |
| 02 | provider `limits.rs` `t27_counted_over_tpm` (run 1), `gv.rs` `gv02_count_and_stream_share_the_prefix` (run 2) | |
| 03 | `gv.rs` `gv03_after_the_fact_count` | |
| 04 | provider `limits.rs` `t97_safe_model_names` | |
| 05 | `gv.rs` `gv05_no_version_mix` | six runs: plain, 429 twice, 503, pre-send count, input-token 429, in-stream input-token |
| 06 | `statics.rs` `t128_fixture_inventory` and `gv06_synthetic_bodies_name_the_version`, `gv.rs` `gv06_fixture_paths_are_what_is_sent` | |
| 07 | `statics.rs` `gv07_no_other_version` | `git grep` over `crates/*/src`, the fixtures, `app/src`, `app/src-tauri/src`, `scripts`; tests are left out because they name the fallback version; "no setting" is [R] |
| 08 | `statics.rs` `gv08_recorder_uses_the_prefix` | the [OD] recorder run is not done |
| 09 to 13 | `gv.rs` `gv09` to `gv13` | 12 and 13 reuse 05's runs; 10 adds a STORE line to `t83_t99_request_contents` |
| 14 | daemon C3 helpers: `p1_4/support.rs` `c3_plus` (used by P2.5's `prefix_rule`), `p1_5/h.rs` `c3`, `p2_4/a_tools.rs` `prefix_rule` | each now asserts `store: false`; every existing C3 run (P1.5 resume, stop, cached, P1.6 queue and info, P2.4 tools, P2.5 finish, reminder and boundary) checks it |
| 15 | daemon `p1_5/cached.rs` `t68_c3_tool_turns_and_reasks` | no `store` key in `messages.jsonl` or in any event; the no-body-in-logs rule is P1.3's existing T-P1.3-60 |
| 16 | `statics.rs` `gv16_store_recorded` | presence of a `docs/versions.md` row with a date and a link |
| 17 to 24 | not automated | [M], Paril's key |
| 25 | `statics.rs` `gv25_gk1_recorded` | `#[ignore]` until GK1 is run; it expects rows labelled `GK1.1` to `GK1.7` (or `GK1 item n`) and the version in backticks |

Fixtures: the 29 synthetic fixtures' `request.path` moved to `/v1/models/` (27 stream, 2 count); `synthetic-404.json`'s message now says "API version v1". No other bytes changed. There are no live fixtures, so none kept its old path.

Findings (code against spec):

1. **GS3: `docs/versions.md` has no row for `store`.** `gv16_store_recorded` fails until a row naming `store`, with its source link and date, is added.
2. **GK-A1: GK1 is not yet run.** `gv25_gk1_recorded` is ignored until then; the prefix is `/v1/` before GK1 has passed, which GV1 allows only if GK1 passes.

## Cache writes (CW1 to CW7, CW-A1 to CW-A6)

Test agent, 2 Jan 2027, issue 436. Written from the section "Cache writes (CW)" of `docs/specs/gemini-v1-store.md`, with C2 Q12, A2 S5, D6 C3 to C6 and D5 DB2, before reading any code of the change. Case ids are T-CW-01 to T-CW-15. Layers are as above, and **[J]** is a judge test with the scripted provider.

- **OFF(r)**: BODY(r)'s top-level `cacheControl` equals `{"mode":"OFF"}` exactly (an object with this one key, the word in capitals), and the raw body bytes contain the key `"cacheControl"` exactly once.
- **ON(r)**: no `cacheControl` key at any depth of BODY(r). The field is left out, not sent with another mode.
- **USE**: the request's `CacheUse`: `Once` (the default), `FixedInstructions` or `Conversation`.

### The field (CW1, CW3)

**T-CW-01 The field follows the use**
- Verifies: CW1, CW-A1, GS1.
- Pre: [P]. The same request (system instruction, user, tool turn, two tools) three times, with USE a row each; `Conversation` once with empty places and once with places set.
- Expected: `Once` and `FixedInstructions`: OFF and STORE. `Conversation`: ON and STORE, with the same bytes whatever the places say. With `cacheControl` removed, all four bodies are equal. A request that says nothing counts as `Once`.
- Auto: yes, [P].

**T-CW-02 No model is left out by its name**
- Verifies: CW1, CW-A1.
- Pre: [P]. `gemini-helium`, `gemini-4-hydrogen`, `gemini-3-flash`, `gemini-2.5-flash` and a name svapna can't know, each with `Once` and with `Conversation`.
- Expected: `Once` OFF, `Conversation` ON, for every name. If the live check finds that an old model refuses the field, the rows of names that begin with neither `gemini-4` nor `gemini-helium` become ON for `Once` too, and nothing else changes.
- Auto: yes, [P].

**T-CW-03 Every attempt of a call is the same**
- Verifies: CW1, CW-A1 ("in a retry"), P1.5 C3.
- Pre: [P]. 429 twice then an answer, and 503 then an answer, each with `Once` and with `Conversation`.
- Expected: every attempt's body is byte-identical to the first; OFF on all of a `Once` call, ON on all of a `Conversation` call.
- Auto: yes, [P].

**T-CW-04 countTokens never carries it**
- Verifies: CW3, CW-A4, GS2.
- Pre: [P]. A count before the send (TPM set) and one after an input-token 429, each with the three uses.
- Expected: no `cacheControl` at any depth of the count's body, also inside `generateContentRequest`. The wrapper still holds every other top-level field of the stream body but `store`, with equal values. The count's bytes are the same for the three uses.
- Auto: yes, [P].

### Who sends what (CW-A1)

**T-CW-05 Every step of a chat on Gemini lacks the field**
- Verifies: CW2, CW-A1. The case that matters most: a chat that carries the field costs two to three times as much and shows no error.
- Pre: [D] or the agent loop's own tests. One chat with: a first step, a step after a tool call, one after two parallel calls, a second task, a step that is sent again after a 503, a resumed chat after a restart, and a chat that began on Claude and goes on with Gemini.
- Expected: ON for every request to `:streamGenerateContent` of the chat, and USE is `Conversation` in every request the loop builds, whatever the provider. C3 holds as before. The case fails if it saw fewer requests than the run has steps.
- Auto: yes.

**T-CW-06 A chat's bytes are what they were**
- Verifies: CW2, GN1.
- Pre: [P]. A chat request as the loop builds it, its expected body written out in the test.
- Expected: TOP holds exactly the fields from before the change, and the raw bytes equal the written ones.
- Auto: yes, [P].

**T-CW-07 The strong check and its second ask carry it**
- Verifies: CW1, CW-A1, A2 S5.
- Pre: [J]. A first answer that can't be read, then a good one; the body is the one the provider makes of the judge's request.
- Expected: two requests, neither with USE `Conversation`, both OFF. The system instruction and the settings of both are byte-identical (S5).
- Auto: yes.

**T-CW-08 The check at a task's end and its second ask carry it**
- Verifies: CW1, CW-A1.
- Pre: [J]. As T-CW-07, with the completion check.
- Expected: two requests, neither with USE `Conversation`, both OFF.
- Auto: yes.

**T-CW-09 Every question of a dream carries it**
- Verifies: CW1, CW-A1, D6 C3.
- Pre: [P] for the body, with and without the flex tier; the caller's own tests for the request. The questions: reading, grouping, advocate, skeptic, validator, compare and bench.
- Expected: OFF for each, on flex and on the standard tier, also in the request that C5 sends again without the tier. `serviceTier` and the answer's schema are as before. No question of a dream can say `Conversation`.
- Auto: yes.

### What must not change (CW4, CW5)

**T-CW-10 Claude's requests don't change**
- Verifies: CW4, CW-A2, C2 Q12.
- Pre: [P]. The Claude bodies for the three uses, with a system prompt, tools and a history.
- Expected: no `cacheControl` key in any; `cache_control` stands exactly where Q12 puts it: up to four marks for `conversation`, one for fixed instructions, none for once. The existing tests that compare whole bodies pass with their expectations unchanged. A chat that changes from Gemini to Claude has the same places as one that was on Claude all along.
- Auto: yes, [P] and the agent loop's tests.

**T-CW-11 The Decisions API gets no field**
- Verifies: CW4, H4.
- Pre: the light check's request.
- Expected: no `cacheControl` at any depth; the list of its fields is as before.
- Auto: yes.

**T-CW-12 The recorded golden run replays**
- Verifies: CW5, CW-A3, D11 RU1, D11-A1, D11-A2.
- Pre: the recording in the repo, unchanged; and the comparison itself on bodies written in the test.
- Expected: the replay passes, and no file of the recording changed on this branch. The comparison takes out the field and the flex tier and nothing else: a body with the field equals the same body without it; two bodies that differ by one byte elsewhere still differ; the same words quoted inside a message stay.
- Auto: yes. The replay test exists.

### Numbers (CW6, CW-A5, CW-A6)

**T-CW-13 The strong check's instruction stays too short to be cached**
- Verifies: CW-A5, A2 S5.
- Pre: the shipped instruction.
- Expected: below 4,096 tokens by the repo's estimate, and above 0. When this fails, `FixedInstructions` has to be looked at again.
- Auto: yes.

**T-CW-14 The end look prices fresh input as written**
- Verifies: CW6, CW-A6, EL14.
- Pre: the end look's cost of a call, and its estimate before a call.
- Expected: 1,000 fresh input tokens of a Gemini 4 chat cost 1,875,000 billionths of a dollar in both. Tokens read from the cache and output tokens cost what they did. 1,000 input tokens of which 400 were cached: 600 at the written price, 400 at the cached one. Claude's prices don't change.
- Auto: yes.

**T-CW-15 No setting, and the fact recorded**
- Verifies: CW6, GS3.
- Pre: [S] + [R].
- Expected: `docs/versions.md` has a row naming `cacheControl` with a source link and a date. [R] no config key, protocol field or UI control for it; the prices of the dreams question are unchanged.
- Auto: [S] for the row; [R] for the rest.

CW7 is a reason and has no case: nothing in svapna's requests changes for it. That a debate's calls carry the field is in T-CW-09.

### Automation of T-CW

Written after reading the code. Most cases are rows or lines in tests that were there.

| Case | Where |
| --- | --- |
| 01, 02 | provider `p1_3/gv.rs` `cw01_the_field_follows_the_use`, `cw02_for_every_model` |
| 03, 04 | `gv.rs` `gv12_every_attempt`, `gv13_count_has_no_store`, now for each use; `p1_3/dream.rs` `d6_t29_the_count`; dream `d6/calls.rs` `t38_the_request` |
| 05 | agent `claude4/steps.rs` `cw05_every_step_of_a_chat_may_write_to_the_cache`; `claude4/sound.rs` holds it for every Gemini request of that target; the daemon's C3 helpers (`p1_4/support.rs`, `p1_5/h.rs`, `p2_4/a_tools.rs`) for theirs; daemon `ui2_sent`, where of a whole script (chat, plan, restart, onboarding, count) only the completion check has the field |
| 06 | `p1_3/dream.rs` `d6_t38_other_callers_send_the_same_bytes`, `gv.rs` `gv10_no_other_field`; daemon `ui2_sent` against its recording |
| 07, 13 | judge `a2/strong.rs` `t58_stable_prefix` |
| 08 | judge `o5/call.rs` `t20_golden_request`, `t21_stable_prefix` |
| 09 | `p1_3/dream.rs` `d6_t38_a_dreams_body`; dream `d6/calls.rs`, and `Sent::of` in `d4/rig.rs` (reading, blame, probe) and `d5/rig.rs` (grouping, three speakers, check, compare, both) for every question those targets ask; daemon `golden/h_live.rs` `t28_a_run_at_full_price` for a whole run; "can't say `Conversation`": `d6/statics.rs` lets only a chat and the strong check name a use, and the dream's caller names none [R] |
| 10 | the existing tests of `claude2` and `claude4`, unchanged: their stand-in refuses a field that isn't Claude's |
| 11 | provider `a2/decide.rs` `t16_request_body_shape` |
| 12 | daemon `golden/e_replay.rs` `cw12_no_cache_writes_alone_is_nothing`; the replay is `golden/g_real.rs` `t18_the_recording_still_fits`, unchanged |
| 14 | daemon `look/b_list.rs` `t30_a_prices`, `t30_b_cost_of_counts`; the estimate is `MOST` in `look/h.rs`; `look/c_stops.rs` `t31_e` for the free count |
| 15 | provider `p1_3/statics.rs` `cw15_cache_writes_recorded` |

Expectations that the change made wrong: the bodies in `d6_t38_other_callers_send_the_same_bytes` and `t20_golden_request`, the field lists of `gv10` and `t58`, `gv13`'s comparison with the stream body, the raw bodies in `t28_a_run_at_full_price`, the completion check's request in `ui2_sent` (its recording is unchanged, the field is taken out first), and the input price in `look`.

The golden tool's own judge builds its request itself and has no field. CW1 is about svapna's calls, and its requests are far below 4,096 tokens, so no case asks for it.
