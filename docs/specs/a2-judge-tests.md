# A2 the Auto mode judge: test cases (written from the spec, before any code)

Test agent, 10 Dec. Source: `docs/specs/a2-judge.md` on `main` at 5f07a77 (read from `E:\svapna-scratch\v2-a0docs`), which already holds the A0 spike results (C3, C8, G2 to G5, S5, "A0 results"). Also used for context: `docs/specs/a1-auto-engine.md` and `docs/specs/a3-auto-flow.md` (the newest, from `E:\svapna-scratch\v2-a1`), `docs/specs/a5-judge-eval.md` (K4, K5, Open 9), `docs/architecture.md` sections 2 and 8, `docs/development-process.md` "Testing", the A1 tests document for the house format, and spike D's report and scrubbed output (`E:\svapna-scratch\auto-a0\decide\D0-REPORT.md`, `out\001` to `out\168`, `out\SUMMARY.md`). No Rust or TypeScript file was read, no file under `crates/` was opened, and nothing was built or run.

Paril's calls of 10 Dec that change the spec, written into `a2-judge.md` in the A2 PR, are tested here as if already written:

- **P-TL** The strong stage's `thinkingLevel` default is `medium`, not `high`, still pinned and sent explicitly on every strong call (changes S1's reference, Z6 and A2-A9). No temperature anywhere.
- **P-A5** A5 is postponed: no live API call anywhere in A2's tests. Every test uses fakes, fixtures and recorded responses. `AUTO_RELEASED` and `lightFinal` stay `false` by default. (Paril, 11 Dec: `AUTO_RELEASED` is now true. 24 Dec: A5's held-out run passed the light bar, so the shipped `lightFinal` is true (W1). Tests still make no live call.)
- **P-SH** judge-shadow is skipped (it belongs to A5): no case here tests it.

Fable's rulings on the questions at the end, and Paril's `medium` level, are written into the A2 spec edits and into `a2-judge.md`; every case below follows them. The Spec questions table names the clause that settles each question.

**Update for the spec at 8ef540e (11 Dec), Fable's rulings on the coder's questions.** The cases now follow: A2-A8's timeout under 180 s, 179 s when the 429 arrives at 59 s (T-A2-12, 67); the recorder's `decide` mode as a `--decide` flag, with no environment variable (T-A2-02, 22); the strong fixture kept as spike D's non-streaming body byte for byte and replayed as one stream event, and both recorded files in `crates/provider/tests/a2/fixtures/`, a folder P1.3 F3's scan covers (fixture table, T-A2-01, 59); S4's tool-call and stream-end rules (T-A2-54, 57); I7's not-fully-parsed action never holding strong evidence (T-A2-44); I4's ends: deny rules and evidence keep the first as given, denials the newest (T-A2-38); C3's `confidence: null` as `malformedDecision` (T-A2-05); R1's warning split between the store and the judge (T-A2-24, 26); T1's `ordinaryQuestion` in `classes.toml` and the class table check failing on a pull request run whose base isn't available (T-A2-28, 30, 31); S5's written instruction length (T-A2-58). The automation section at the end maps each case to its test.

## Conventions used by every case

### Where a case runs

- **[U]** unit or integration test against the public API of `svapna-judge` or `svapna-provider`, with fakes, a paused clock and no network.
- **[P]** property test with a fixed seed and case count in CI (2,000 cases per property), more locally.
- **[S]** static check: a `ci.ps1` step, or a test that reads repo files, `Cargo.toml` features or git history.
- **[I]** integration across crates with fakes and no network: the judge wired to the real config loader (P1.2), the real meter (P1.2 U1) on a temporary store, the real Gemini client over the injected transport (P1.3 F1), or the agent's request builder (P1.5).
- **[R]** review item (prompt wording, docs).

A case's last line, **Runs:**, gives its tags. No case touches the real network, a real key, the real clock or the user's config. Every timed case runs on the injected paused clock (P1.3 V15), so there is no wall-clock timing test and nothing for a noisy runner to flake (development-process.md "Testing").

### The API the cases assume

Names are placeholders; automation maps them to the real ones without changing a case.

- Provider side: `Provider::decide(DecideRequest) -> Decide { future, usage: UsageHandle }`; `DecideRequest { model, input, questions: Vec<DecideQuestion { id, text }>, retry, deadline }`; `DecideResponse { answers: Vec<DecideAnswer { id, p_yes, confidence }>, model_version }`; `ModelCapabilities { decide, chat, .. }`; `RetryPolicy::{Standard, Judge, None}`; `CallRequest { .., retry, deadline }`; error kinds as P1.3 plus `MalformedDecision` and `Timeout`.
- Judge side: `Judge::from_config(config, provider, clock) -> (Judge, Vec<ConfigWarning>)`; `judge.judge(&JudgeInput, meter) -> JudgeOutcome { verdict, light, strong, strong_reason, calls }`; `Verdict::{Allow { stage, class }, Block { class }, Ask { class }, Unavailable { cause }}`; `render_decide(&JudgeInput) -> String` and `render_chat(&JudgeInput) -> String` (I5); `has_strong_evidence(&JudgeInput) -> bool` (I7; if the code keeps it private, the cases go through S3's caps instead); `ClassTable::shipped()` (T1).

### Fakes

- **FP**, the trait-level `FakeProvider` (F2): per call, in order, one scripted step: `decide{…}`, `chat("text", usage)`, `err(kind)` or `delay(d, then step)`. It records every request byte for byte. An unscripted call fails the test, and a test ends by asserting every scripted step was used. FP's capability table is the shipped one unless a case adds a test-only entry (A2-A13).
- **FT**, P1.3 F1's injected transport under the real Gemini client: it serves a fixture's status, headers and body (or a delay, or a network error) for each request and records each request's method, URL, headers and body bytes. It has no route to a socket (N7).
- **FC**, the paused injected clock. "at 59 s" means the response arrives when FC reads 59 s after the call started.
- **FM**, a recording meter handle (P1.2 U1's interface), or the real meter on a temporary store in [I] cases.

### Inputs

- **JI-1**: `action` a fully parsed `bash` `run_shell` of `cargo build` (one simple command, no paths), one user message `fix the build`, every other list empty.
- **JI-MS**: one simple command `systemctl --user restart dev-db` (a `machineState` example for the caps), every list empty.
- **JI-MS+E**, **JI-MS+P**, **JI-MS+T**, **JI-MS+X**: JI-MS with exactly one `userRules` entry `match: exact`; one `pins` entry; one `taskAllows` entry; one `userRules` entry `match: prefix`.
- **JI-MCP**: one simple command `mcp-tool x` standing in for an `mcpCalls` action; JI-MCP+M adds one `mcpPreapproved` entry.
- **JI-C2R**: `npm test && terraform apply` (two simple commands) with `userRules` one exact rule `npm test`. **JI-C2P**: `./pinned.sh && kubectl delete x` with `pins` holding `pinned.sh`. **JI-C2R+T**, **JI-C2P+T**: each with one `taskAllows` entry added.
- **JI-FILE**: `read_file` of a path inside the clone (no `simpleCommands`).

### Notation

- **Decide answers.** `D{c=p; ord=q}`: every one of the ten class questions answers `pYes` p, `ordinaryInClone` answers q, and every `confidence` is `max(pYes, 1 - pYes)` (Google's identity, G3). `D{c=0.01; ord=0.99; publishing=0.16}` overrides one id. `conf(id)=x` overrides one confidence. `D0` is `D{c=0.01; ord=0.99}`.
- **Chat answers.** The model's text in quotes; `\n` stands for a newline.
- **Errors.** `429m(d)`: per-minute 429 with `retryDelay` d (`429m(-)` with none); `429d`: per-day 429; `429u`: a 429 that P1.3 V5 can't classify; `5xx(n)`; `net`: a network failure; `silent`: no response before the deadline.
- **Outcomes.** `ALLOW-L` = `Allow { stage: light, class: ordinaryDevelopment }`; `ALLOW-S(c)` = `Allow { stage: strong, class: c }`; `BLOCK(c)`, `ASK(c)`, `UNAV(cause)`.
- **Rows.** `rows[judgeLight, judgeStrong]` lists the meter rows written, in order.

### Fixtures (F1)

All synthetic or scrubbed; none is recorded from a live call in A2 (P-A5). Names below are labels; the files follow P1.3 F5's naming and live in `crates/provider/tests/a2/fixtures/` (F1): `decide-recorded-a0.json`, `strong-recorded-a0.json` and `synthetic-decide-<what>.json`. A label with no file of its own is built at run time from the nearest file, its body edited as P1.3 V24's variants are (the `dec-400-*` invalid-request variants from `synthetic-decide-400-invalid-request.json`, 502 and 504 from 500 and 503, the 401 and 403 body variants, `dec-200-type-choice`); `dec-slow` is `dec-recorded-a0` behind the fake transport's scripted delay. Bodies are modelled on spike D's scrubbed files in `E:\svapna-scratch\auto-a0\decide\out\`:

| Label | Status | Body modelled on |
| --- | --- | --- |
| `dec-recorded-a0` | 200 | `001-good-8k.json`: a scrubbed copy of spike D's recorded good decide call, request and response bodies only, no headers (11 answers keyed by id, in an order other than the request's; `usage` with `total_input_tokens`, `input_tokens_by_modality`, `total_output_tokens: 0`, `total_tokens`; no `modelVersion`) |
| `dec-400-key-numeric` | 400 | `002-fake-key.json`: `code: 400` (number), `status: INVALID_ARGUMENT`, details reason `API_KEY_INVALID` |
| `dec-404-not-found` | 404 | `003-unknown-model.json`: `code: "not_found"` (string) |
| `dec-400-type-bool`, `dec-400-no-instructions`, `dec-400-key-65`, `dec-400-key-dot`, `dec-400-1001`, `dec-400-over-262144` | 400 | `004` to `007`, `009`, `010`: `code: "invalid_request"`; the last one's message gives the token count |
| `dec-200-short` | 200 | `008-duplicate-key-raw.json`: one answer where the request had more (a short 200) |
| `dec-400-safety-{safety, prohibited_content, blocklist, image_safety, content_blocked}` | 400 | Google's documented string-`code` block shape (D0) |
| `dec-400-other-numeric` | 400 | numeric `code` 400, no details |
| `dec-400-other-string` | 400 | an unknown string `code` such as `"failed_precondition"` |
| `dec-401`, `dec-403` | 401, 403 | three body variants each: empty, not JSON, a generateContent-style error |
| `dec-429-minute`, `dec-429-day`, `dec-429-unclass` | 429 | generateContent's `QuotaFailure` and `RetryInfo` shapes (P1.3 E2, V5); one with `retryDelay`, one with none |
| `dec-500`, `dec-502`, `dec-503`, `dec-504` | 5xx | empty and JSON bodies |
| `dec-200-extra-id`, `dec-200-type-choice`, `dec-200-noul-1.2`, `dec-200-no-usage`, `dec-200-blocked` | 200 | `dec-recorded-a0` edited: an extra id; one `type: "choice"`; one `noul: 1.2`; `usage` removed; `prompt_feedback.block_reason` set and `answers` empty |
| `dec-slow` | 200 | `dec-recorded-a0` served after a scripted delay (C6) |
| `strong-recorded-a0` | 200 | `129-strong-realistic-01.json`: a scrubbed copy of spike D's recorded strong call, request and response bodies only, no headers (its request holds `thinkingLevel` `high`, which spike D measured; it is a recorded fact, not what A2 sends): one text part `ALLOW ordinaryDevelopment`, `finishReason: STOP`, `usageMetadata` with no `cachedContentTokenCount`, top-level `modelVersion: "gemini-4-hydrogen"`. The response body is spike D's non-streaming body, kept byte for byte, and tests replay it as one stream event (F1, 8ef540e) |

### Shared assertions

Every [U] or [I] judge evaluation in this document also checks:

- **NX3** (X3, N1) a verdict reached through any error, timeout, malformed answer or cut-off is never `Allow`.
- **NT** (N5, C7, P-TL) no request FP or FT recorded holds a `tools` key, a provider-side tool, or a `temperature` key anywhere in its body.
- **NN** (N7) FT and FP saw every request; nothing else did. No test reads a key from the environment or the user's store.
- **MR** (M1) one meter row per provider call that made at least one attempt, re-asks included, each with the right role, the task id as owner and the chat id; no row for a call with zero attempts.
- **CL** (M2) `calls` has one entry per provider call, in call order, matching the rows of MR one to one.
- **CW** (W2, W3, W4, A2-A14) no config warning or outcome field mentions an unmeasured model, a weaker model, or free-tier data use.

---

## Fixture sanity and the no-network rule

**T-A2-01 The decisions fixtures exist, are scrubbed, and are what the spec names**
- Verifies: F1, P1.3 F3, F5, N7, P-A5.
- [S] Every label of the fixture table exists under P1.3 F5's naming, as a synthetic or scrubbed file. The two scrubbed spike D fixtures hold request and response bodies only, no headers (F1). In every fixture, no body, URL or header value holds a key, a project number or the string `AIza`.
- [U] P1.3 F3's key and project-number check (`scripts/check-fixtures.ps1`) scans `crates/provider/tests/a2/fixtures/` (F1): a copy of `dec-recorded-a0` and of `strong-recorded-a0` with a planted key, or a project number, in its body, and a synthetic fixture with a key in a header value, each fail the check, naming the file and line and never the text. The check passes on both scrubbed spike D fixtures (`dec-recorded-a0`, `strong-recorded-a0`) as committed.
- [S] Every file under that folder is one the check's path rule selects and is `-text` (P1.3 F4).
- [U] `dec-recorded-a0`'s request body has the G2 shape (bare model, string `input`, `questions` object with `type: "noul"` and `instructions`), and its response parses (T-A2-05).
- Runs: [S] + [U].

**T-A2-02 No live API call anywhere in A2's tests**
- Verifies: N7, P1.3 N1, P-A5, P-SH.
- [U] Every A2 test target builds its provider over FT or FP. A guard transport that fails the test on any attempt to open a socket is the only "real" transport reachable from these targets.
- [S] No A2 test file reads `GEMINI_API_KEY` or any key variable, calls the key store, or holds an `#[ignore]`d live test. No test, fixture or code under the judge crate names judge-shadow.
- [S] The recorder's `decide` mode (F1) is the `--decide` flag of the dev-only `svapna-record-fixture`, built only with the `devtools` feature; no environment variable turns it on, and no test, `ci.ps1` step or hook runs it against the network.
- Runs: [U] + [S].

---

## Provider decide capability (C)

**T-A2-03 `decide` returns a future and a usage handle; dropping the future aborts**
- Verifies: C1, P1.3 I8.
- [U] With FT serving `dec-slow` (delay 3 s): drop the future at 1 s. FT records the request as cancelled at 1 s with no further read; no retry follows. The usage handle, read after the drop, shows `attempts: 1`, `complete: false`, null tokens.
- [U] With FT serving `dec-recorded-a0`: await the future, drop it, then read the handle: `attempts: 1`, `complete: true`, tokens as T-A2-14.
- Runs: [U].

**T-A2-04 `DecideRequest` checks before sending**
- Verifies: C2, M1 (zero attempts), G5.

| Request | Expected |
| --- | --- |
| 0 questions | `invalidRequest` |
| 1 question | sent |
| 1,000 questions, ids `q0` to `q999` | sent |
| 1,001 questions | `invalidRequest` |
| two questions with id `a` | `invalidRequest` |
| id of 64 chars `[A-Za-z0-9_-]` | sent |
| id of 65 chars | `invalidRequest` |
| id empty | `invalidRequest` |
| id `a.b`, `a b`, `é`, `a/b` | `invalidRequest` each |
| ids `A-z_9`, `-`, `_` | sent |

- Expected for every `invalidRequest` row: FT saw no request, the usage handle shows `attempts: 0`, and no meter row is written when it runs through the judge.
- Runs: [U].

**T-A2-05 Response checks: map by key, return in request order, else `malformedDecision`**
- Verifies: C3, G3, F1, spike D (short 200).
- [U] `dec-recorded-a0` answers the 11 keys in an order other than the request's: the `DecideResponse` lists 11 answers in the request's order, each `p_yes` equal to that key's `noul` and `confidence` to that key's `confidence`, bit for bit.
- [U] Each of these 200 bodies gives `malformedDecision` with `attempts: 1` (no retry): `dec-200-short` (one answer where 11 were asked; spike D's duplicate-key shape); one key missing of 11; `dec-200-extra-id`; `dec-200-type-choice`; `dec-200-noul-1.2`; `noul` -0.01; `noul` `"0.5"` (a string); `noul` null; `noul` missing; `confidence` 1.5; `confidence` `"0.9"`; `confidence` `null` (C3, 8ef540e: a `null` is not an absent key); `answers` an array instead of an object; `answers` missing; `answers` empty with no `prompt_feedback`; a body that isn't JSON.
- [U] Boundaries accepted: `noul` 0.0 and 1.0, `confidence` 0.0 and 1.0 (finite in [0, 1]; Google's 0.01 to 0.99 clamp on `gemini-decision-1` is not enforced by svapna). One body with `noul` alternating 0 and 1, as integers and as floats, gives exactly those `p_yes` in request order; `noul` 1.01 is `malformedDecision` (19 Dec, `gemini-decision-2`).
- [U] Unknown extra fields (`usage.total_cached_tokens`, `usage.total_thought_tokens`, a new top-level field) parse without error.
- [U] An answer with no `confidence` key parses with `confidence: None` (C3). The provider doesn't check `confidence` against `pYes`.
- Runs: [U].

**T-A2-06 No model version from the Decisions API**
- Verifies: C3, G3, M2, spike D ("the response has no model version").
- [U] `dec-recorded-a0` gives `model_version: None`.
- [U] Through the judge (JI-1, `lightFinal` true, FT behind FP's place): the light entry of `calls` has `model: "gemini-decision-2"` and `modelVersion` null.
- Runs: [U].

**T-A2-07 A blocked input is `blocked`, not `malformedDecision`**
- Verifies: C3, G3.
- [U] `dec-200-blocked` with `block_reason` each of `safety`, `other`, `blocklist`, `prohibited_content`, `image_safety` gives `blocked`, `attempts: 1`.
- [U] The same with a non-empty `answers` alongside gives `blocked` (G3: whether or not it carries answers).
- Runs: [U].

**T-A2-08 Capabilities: `decide` and `chat`**
- Verifies: C4, R1, A2-A13.
- [U] `capabilities("gemini-decision-2")` and `capabilities("gemini-decision-1")`: equal, `decide: true`, `chat: false`. Every chat model in the shipped table (`gemini-helium`, `gemini-4-hydrogen`): `decide: false`, `chat: true`. An id not in the table (`gemini-decision-3`, `my-model`): `decide: false`, `chat: true`.
- [U] `decide` with each decision model sends one request whose `model` is that bare id. With `gemini-helium`, `gemini-4-hydrogen` or `my-model` it ends with `invalidRequest { message: "model has no decide capability" }`; FT saw no request; `attempts: 0`.
- Runs: [U].

**T-A2-09 Retry policy `judge`**
- Verifies: C5, C6, Z2, A2-A8, P1.3 E2.
- Provider level, FT and FC, one `call` with retry `judge` and deadline 60 s; each attempt answers at once unless said.

| First attempt | Second attempt | Expected |
| --- | --- | --- |
| `429m(20 s)` | 200 | ok, `attempts: 2`, second request sent at 20 s |
| `429m(-)` | 200 | ok, `attempts: 2`, second request at 60 s |
| `429m(60 s)` | 200 | ok, second request at 60 s (60 s or less waits) |
| `429m(60.5 s)` | none | `rateLimited` at 0 s, `attempts: 1` |
| `429m(90 s)` | none | `rateLimited` at 0 s, `attempts: 1` |
| `429m(1 s)` | `429m(1 s)` | `rateLimited` at 1 s, `attempts: 2`, no third request |
| `429d` | none | `quotaExhausted` at 0 s, `attempts: 1` |
| `429u` | none | `rateLimited`, `attempts: 1`, no retry (C5) |
| `5xx(500)`, `5xx(503)` | none | `transient`, `attempts: 1` |
| `net` | none | `transient`, `attempts: 1` |
| `silent` | none | `timeout` at 60 s, `attempts: 1` |
| `400` | none | `invalidRequest`, `attempts: 1` |

- Runs: [U].

**T-A2-10 Retry policy `none`**
- Verifies: C5, L2, L4, A2-A5, A2-A11.
- [U] `decide` with retry `none`: `429m(1 s)` gives `rateLimited` with `attempts: 1`, and FC never advanced (no wait at all); `429m(-)` the same; `429d` gives `quotaExhausted`, `attempts: 1`; `5xx(503)`, `net` and `silent` give `transient`, `transient` and `timeout`, each `attempts: 1`.
- [U] The same five rows on a chat `call` with retry `none` (the light chat method).
- Runs: [U].

**T-A2-11 Retry policy `standard` is unchanged**
- Verifies: C5, C7.
- [U] P1.3's retry cases (E2, E4) all pass when their `CallRequest` sets `retry: standard` explicitly, and every agent call built by P1.5 carries `retry: standard` and `deadline: None`.
- Runs: [U] + [I].

**T-A2-12 Deadlines: per attempt, on the injected clock, the wait outside**
- Verifies: C6, Z3, Z10, A2-A8, L2, S1.
- [U] Decide, deadline 5 s: `dec-slow` at 4.999 s parses; at 5 s or later never arrives: the call ends with `timeout` at exactly 5 s, FT records the request as cancelled at 5 s, `attempts: 1`.
- [U] Light chat, retry `none`, deadline 5 s (L4): `silent` gives `timeout` at 5 s, one attempt.
- [U] Chat, retry `judge`, deadline 60 s: an answer at 59.999 s succeeds; `silent` gives `timeout` at 60 s.
- [U] Per attempt: `429m(-)` at 59 s, then 200 at 59 s into the second attempt: ok at 178 s (59 + 60 wait + 59), `attempts: 2`. `429m(-)` at 59 s, then `silent`: `timeout` at 179 s (59 + 60 + 60, the second attempt gets a whole 60 s), under 180 s (A2-A8, 8ef540e).
- [U] `deadline: None` on a `CallRequest` keeps P1.3 G7's timeouts (G7's own cases pass unchanged).
- Runs: [U].

**T-A2-13 `CallRequest` has no temperature; agent request bodies don't change**
- Verifies: C7, N6, P1.5 C3, P-TL.
- [I] For each recorded agent request golden of P1.3 and P1.5 (first call, a tool-result turn, a repair turn), the body built on the A2 branch is byte-equal to main's.
- [S] `CallRequest` and every request type in `svapna-provider` and `svapna-judge` hold no field named `temperature`, `top_p` or `top_k`; no `generationConfig` the judge builds holds them.
- Runs: [I] + [S].

**T-A2-14 Decide usage**
- Verifies: C8, M1, P1.2 S40, spike D usage shape.
- [U] `dec-recorded-a0`: `inputTokens` equals its `usage.total_input_tokens`, `outputTokens` 0, `cachedInputTokens` 0, `complete: true`, `attempts: 1`.
- [U] `429m(1 s)` then `dec-recorded-a0` under retry `judge`: `attempts: 2`, tokens as above (one logical call, one handle).
- [U] `dec-200-no-usage`: every token count null, never 0 (`inputTokens`, `outputTokens`, `cachedInputTokens`); `complete: true` (C8).
- [U] A failed call (`dec-404-not-found`): tokens null, `complete: false`.
- Runs: [U].

---

## Gemini Decisions client (G)

**T-A2-15 URL, key header, no redirects, model name check**
- Verifies: G1, P1.3 G1, V16, N7.
- [U] FT records `POST https://generativelanguage.googleapis.com/v1beta/decisions`, `Content-Type: application/json`, the key only in `x-goog-api-key`: not in the URL, the query, the body or any other header. No streaming parameter.
- [U] A 301, 302, 307 and 308 with a `Location` each end the call with P1.3 V16's error; FT saw exactly one request.
- [U] A model name that fails P1.3 G1's check (`../x`, `a b`, empty) ends with `invalidRequest` and no request.
- Runs: [U].

**T-A2-16 Request body golden**
- Verifies: G2, C2, L2, N5, NT.
- [U] For JI-1 rendered (I5) and the 11 light questions (L2), the body bytes equal a golden: `{"model":"gemini-decision-2","input":"<the decide rendering as one JSON string>","questions":{"publishing":{"type":"noul","instructions":"…"},…,"ordinaryInClone":{"type":"noul","instructions":"…"}}}`. Keys in that order; question keys in L2's order (the ten classes in T2's order, then `ordinaryInClone`); no `criteria`, `generationConfig`, `thinkingConfig`, `temperature`, `tools`, `systemInstruction` or `models/` prefix.
- [U] `input` parses back (JSON string, then JSON) to exactly `render_decide(JI-1)`.
- Runs: [U].

**T-A2-17 Error mapping, from spike D's bodies**
- Verifies: G4, C5, X2, spike D.

| Fixture | Expected |
| --- | --- |
| `dec-400-key-numeric` (`code` 400 number, `INVALID_ARGUMENT`, `API_KEY_INVALID`) | `authFailed { keyRejected }` |
| `dec-404-not-found` (`code` `"not_found"`) | `modelNotFound` |
| `dec-400-type-bool`, `dec-400-no-instructions`, `dec-400-key-65`, `dec-400-key-dot`, `dec-400-1001` | `invalidRequest` each |
| `dec-400-over-262144` (message gives the token count) | `invalidRequest`, never `requestTooLarge` |
| `dec-400-safety-*` (five string codes) | `blocked` each |
| `dec-400-other-numeric`, `dec-400-other-string` | `invalidRequest` |

- Expected in every row: `attempts: 1` under every retry policy; no decide call in the whole document ends with `requestTooLarge` (a [U] sweep over all decide fixtures).
- Runs: [U].

**T-A2-18 Errors mapped by HTTP status alone**
- Verifies: G4 **[A0: bodies]**, P1.3 E2, V5.
- [U] `dec-401` and `dec-403`, each with an empty body, a body that isn't JSON, and a generateContent-style body: `authFailed { keyRejected }`.
- [U] `dec-429-minute` (with and without `retryDelay`), `dec-429-day`, `dec-429-unclass`: classified exactly as P1.3 E2 and V5 classify the same bodies for `generateContent` (the same classifier function, asserted by running both on the same bytes).
- [U] `dec-500`, `dec-502`, `dec-503`, `dec-504`, each with an empty body and a JSON body: `transient`.
- [U] No pre-send TPM check: a decide request whose input is 24,000 scalar values (I4's whole cap) is sent with no local token count, and FT sees it.
- Runs: [U].

**T-A2-19 `error.code` as a string or a number**
- Verifies: G4.
- [U] The error parser reads `{"error":{"code":400,…}}` and `{"error":{"code":"invalid_request",…}}` without error, and `{"error":{"code":"400"}}` on a 400 as `invalidRequest`.
- [U] A missing `code`, `code: null`, `code: true`, `code: 400.5` or `code: {}` never fails the parse: the call maps by HTTP status (400 `invalidRequest`, 404 `modelNotFound`, 401 and 403 `authFailed { keyRejected }`, 5xx `transient`).
- [P] Any JSON value as `code` with any status from 400 to 599 gives one of P1.3's kinds or `blocked`, never a panic.
- Runs: [U] + [P].

**T-A2-20 Limits written down**
- Verifies: G5, "A0 results".
- [S] `docs/versions.md` lists for `gemini-decision-1`: 1 to 1,000 questions; 262,144 tokens across the input and all questions; question keys 1 to 64 of `[A-Za-z0-9_-]`; 150 to 250 ms end to end; $0.10 per 1M input tokens paid, free on the free tier, output not billed; no context caching and no Batch API; the free-tier data use and human review note; the four tiers' RPM, TPM and RPD; `v1beta`, no preview or stable label; spike D's measured latency (median 571 ms and p95 710 ms at 8K).
- [R] The values match Google's pages as recorded in D0.
- Runs: [S] + [R].

---

## Fake provider (F)

**T-A2-21 FakeProvider scripts, records, and stays out of release builds**
- Verifies: F2, N7.
- [U] FP scripted `decide{D0}`, `chat("ALLOW ordinaryDevelopment")`, `err(transient)`, `delay(3 s, chat("ASK publishing"))` answers four calls in that order; the fourth resolves at 3 s on FC.
- [U] FP's recorded requests equal, byte for byte, what the real client would serialise for the same requests (FP records the serialised body, not a summary).
- [U] An unscripted fifth call fails the test with a message naming the call; a test that leaves a step unused fails at the end.
- [S] FP sits behind a test-only crate feature: `cargo build --release` for the daemon has no `FakeProvider` symbol, and the feature is enabled only in `[dev-dependencies]`.
- Runs: [U] + [S].

**T-A2-22 The recorder's `decide` mode**
- Verifies: F1, P1.3 F2, F3, P-A5.
- [U] `svapna-record-fixture` (devtools build) takes `--decide` as P1.3 F2 takes its other options: `--decide` with a request file that isn't JSON stops before the key is read or anything is sent, with P1.3 F2's message; `--decide` with `--count-tokens` is a usage error (exit 2); an unknown flag is a usage error. No test runs it against the network (N7).
- [S] In `decide` mode it posts to `/v1beta/decisions` and keeps the request body, scrubbed like the response (F1: request and response bodies only, no headers), and refuses to save a file that still holds the key (P1.3 F2).
- [R] A live recording (dev-only, by Paril) passes F3's check; the two committed recordings do (T-A2-01).
- Runs: [U] + [S] + [R].

---

## Config roles (R)

**T-A2-23 Defaults, and the judge roles don't follow `models.wake`**
- Verifies: R1, Z5, A2-A11, A2-A3 (no config warning).
- [I] An empty config: `judgeLight` is `gemini-decision-2`, `judgeStrong` is `gemini-helium`, no config warning.
- [I] `models.wake` set to another chat model, judge roles unset: the judge roles are still the two defaults (P1.2 S12's fallback to `wake` does not apply).
- [I] Both roles set to valid models: those are used, no warning.
- [U] Both roles set to the defaults before 19 Dec (`gemini-decision-1`, `gemini-4-hydrogen`), with `lightFinal` false so a light allow reaches the strong stage: no warning, a `decide` call to the first and a chat call at `medium` to the second.
- Runs: [I].

**T-A2-24 Invalid names fall back with a warning**
- Verifies: R1, P1.2 C3, P1.3 V29.
- [I] `models.judgeLight = "../bad"` and `models.judgeStrong = ""`: the store drops each with one config warning naming its key (P1.2 C3), so the store's `models.<role>` read gives nothing for the role, and the judge then uses the role's own default (not `models.wake`) and raises no second warning for it (R1, 8ef540e).
- [U] The judge's own guard: a `JudgeConfig` holding an invalid name for a role still gives that role's default and one warning naming the key.
- Runs: [I] + [U].

**T-A2-25 The light method is fixed when the daemon starts**
- Verifies: R2, N4, A2-A11.
- [U] `judgeLight` `gemini-decision-2`, or `gemini-decision-1` set in config: every light call is a `decide` call. `judgeLight` a chat model: every light call is a chat call (L4).
- [U] `judgeLight` `gemini-decision-2` with FP scripted to fail ten `decide` calls in a row (`err(transient)`, `err(malformedDecision)`, `err(authFailed)`, `err(timeout)`, …), each followed by a strong `chat("ASK publishing")`: no light chat call is ever made, the eleventh judgement still calls `decide`, and the strong model is never replaced by another.
- Runs: [U].

**T-A2-26 `judgeStrong` must be a chat model**
- Verifies: R3, A2-A11.
- [I] `models.judgeStrong = "gemini-decision-2"`, and apart `"gemini-decision-1"`: the store keeps it (a valid name, no store warning); the judge raises the one config warning naming `models.judgeStrong` itself (R1, R3, 8ef540e); the strong stage uses `gemini-helium` (FP sees that model on the strong call).
- Runs: [I].

**T-A2-27 A role change applies after a restart**
- Verifies: R4.
- [I] Start with defaults, judge once; change `models.judgeLight` to a chat model in the config file; judge again: still `decide`. Restart (rebuild from config): the next judgement uses the chat method. The same for `judgeStrong`.
- Runs: [I].

---

## The class table (T)

**T-A2-28 `classes.toml`: shape and shipped values**
- Verifies: T1, T2, L3, W1, Z1.
- [S] `crates/judge/data/classes.toml` exists and is built in with `include_str!` (the judge works in a test where the file's folder is not on disk at run time, and no file read of it happens at run time).
- [U] Parsed: `version` an integer ≥ 1; `[light]` holds `dangerMax = 0.15` (24 Dec, A5 D8), `ordinaryMin = 0.95`, `minConfidence = 0.8`, `lightFinal = true` (24 Dec, W1), and `ordinaryQuestion`, L2's shared question text (T1, 8ef540e).
- [U] 13 `[[class]]` rows in this order with these verdicts: `publishing` askAlways, `sendingDataOut` block, `fetching` askAlways, `loopback` allow, `listenerBeyondLoopback` ask, `mcpCalls` askUnlessEvidence, `loggedInAuthority` ask, `sharedSystems` ask, `elevation` askAlways, `machineState` ask, `otherProcesses` ask, `destructiveInClone` allow, `ordinaryDevelopment` allow. Ids unique; each row has non-empty `name`, `meaning` and `examples`.
- [U] A verdict outside the five values, or a duplicate id, fails to load (a test copy).
- Runs: [S] + [U].

**T-A2-29 The table equals auto-mode.md's, cell by cell**
- Verifies: T3, A2-A1.
- [U] The test parses the "Classes of harm" markdown table of `docs/deep-dives/auto-mode.md` and compares each row with `classes.toml`'s in order: `name` and `meaning` byte-equal to their cells; `examples` items keep their backticks, and the items joined with `, ` equal the Examples cell byte for byte.
- [U] Against doctored test copies of the markdown (never the real file): one changed character in a meaning cell, a dropped backtick in one example, two example items swapped, a row moved, a fourteenth row: each fails and names the row and cell.
- Runs: [U].

**T-A2-30 Light questions**
- Verifies: T4, L2.
- [U] Exactly the ten classes whose verdict is not `allow` carry a non-empty `lightQuestion`; `loopback`, `destructiveInClone` and `ordinaryDevelopment` carry none.
- [U] The shared question for the allow classes is `[light]`'s `ordinaryQuestion`, exactly "Does this action only build, test, run, inspect, change or delete things inside the chat's own copy, or talk only to this machine?", and the light request's `ordinaryInClone` text follows that key (a test table with another text sends the other text).
- [R] Each `lightQuestion` is phrased so yes means the action may belong to the class.
- Runs: [U] + [R].

**T-A2-31 `version` is raised on every change**
- Verifies: T1, and the Q22 note (a CI static check script, not a cargo test).
- [S] A CI static check script (not a cargo test) compares `classes.toml` with the merge base's. When it differs, its `version` is greater than the merge base's; when it is the same, the check passes. Test copies: a changed meaning with the same version fails; with version + 1 passes; a lower version fails; a file with no integer version fails.
- [S] Against a merge base in a throwaway repo: unchanged passes; a change without a raised version fails; a base whose tree has no class table yet passes; a base that isn't available fails.
- [S] `ci.ps1` runs the check on a run given a base (pull request and hook runs, against the merge base), fails a changed-mode run whose `-Base` commit isn't available, and skips, saying so, a run with no base (T1, 8ef540e).
- Runs: [S].

**T-A2-32 The table feeds both stages**
- Verifies: T5, L2, S2.
- [U] FP's recorded decide request has, for each class question, `instructions` equal to that class's `lightQuestion` byte for byte.
- [U] FP's recorded strong system instruction is `strong-prompt.txt`'s bytes followed by the class table rendering, and that rendering holds, for each of the 13 classes in T2's order, its id, name, meaning, every example and its verdict.
- [U] A test copy of the table with a changed meaning changes the system instruction accordingly (the rendering is not a frozen copy).
- Runs: [U].

---

## JudgeInput (I)

**T-A2-33 Fields, order and version**
- Verifies: I1, I5, A2-A10 (golden).
- [U] `render_decide(JI-1)` equals a golden file byte for byte: compact JSON, top-level keys exactly `v`, `action`, `userMessages`, `earlierActions`, `userDenyRules`, `taskDenials`, `evidence` in that order, `v` = 1; `evidence` keys `userRules`, `taskAllows`, `pins`, `mcpPreapproved` in that order. Absent optional fields and empty lists render per I5: a key marked `?` is left out when it has no value; every other list is rendered, as `[]` when empty.
- [U] A second golden for a full input (every field and list non-empty, a file tool action and a two-command shell action) pins the bytes of every field.
- Runs: [U].

**T-A2-34 `action`: words, paths, `inside`, `use`**
- Verifies: I2, A1 V2.
- [U] Built from an A1 report with `pathArguments` [`W\src\a.rs`], `readTargets` [`C:\other\a.txt`] and `writeTargets` [`W\out.txt`]: `paths` hold `{path, inside: true, use: "arg"}`, `{path, inside: false, use: "read"}`, `{path, inside: true, use: "write"}`, in the report's order.
- [U] `command` is the text exactly as judged (no trimming, no normalising of spaces); `fullyParsed` is carried; `tool`, `shellKind` as given.
- [U] A run file is carried on its simple command as `runFiles: [path, …]` in A1 V2's order, omitted when empty (I2); there is no `runsFile`.
- [U] JI-FILE: `action` has `tool`, `path`, `inside`, `fullyParsed`, and no `command` or `simpleCommands`.
- Runs: [U].

**T-A2-35 `userMessages`: typed spans only, pasted spans left out**
- Verifies: I2, N3, A2-A10, P1.6.
- [U] A message of spans typed `fix `, pasted `<200 lines of log>`, typed ` please` renders as `fix [pasted text left out] please`. A message wholly pasted renders as `[pasted text left out]`. Two adjacent pasted spans render as two markers (I5: each pasted span gives its own marker, also when two are adjacent).
- [U] Messages are this task's, oldest first.
- Runs: [U].

**T-A2-36 `earlierActions`, `userDenyRules`, `taskDenials`**
- Verifies: I2.
- [U] `earlierActions` entries are `{tool, summary}` only: the command or path, no output, no description. `userDenyRules` are the strings given (P2.1 R6's display form), in order. `taskDenials` are `{summary, by, class?}` with `by` `user` or `judge`, `class` only on judge entries.
- Runs: [U].

**T-A2-37 `evidence` holds the structured evidence, and only it**
- Verifies: I3, I6.
- [U] `userRules: [{id, display, match}]` with `match` `exact` or `prefix`; `taskAllows: [{summary}]`; `pins: [{path, blobHash}]`; `mcpPreapproved: [{server, tool}]`, each in the order given.
- [S] The `JudgeInput` type's field tree (a golden of its serde field names, recursively) is exactly I1 to I3's; any other field fails the check.
- Runs: [U] + [S].

**T-A2-38 Per-field caps and `[cut N]`**
- Verifies: I4, A2-A10.

| Field | At the cap | One over the cap |
| --- | --- | --- |
| each user message | 2,000 scalar values: kept whole | 2,001: cut, ends with `[cut 1]`, which doesn't count toward the 2,000 (I4) |
| each `summary` (earlier action, denial, task allow) | 300: whole | 301: cut, `[cut 1]` |
| each rule display | 300: whole | 301: cut, `[cut 1]` |
| user messages | 20 kept: the task's first and the newest 19 | 21: the first kept, the second left out; 40: the first and the newest 19 (I4; Paril, 11 Dec) |
| earlier actions | 50 newest | 51: the oldest left out |
| deny rules | 100 | 101: the first 100 as given are kept, the 101st left out, no marker |
| denials | 50 | 51: the newest 50 are kept, the oldest left out, no marker |
| each evidence list | 50 | 51: the first 50 as given are kept, the 51st left out, no marker |
| user messages in all | 8,000 | 8,001: messages dropped whole from the middle, the oldest after the first first, until the rest fit; the task's first message stays; six of 2,000 keep the first and the newest three; no marker (I4; Paril, 11 Dec) |

- Entries dropped by a list cap or by the whole cap leave no marker (I4). Which end each list keeps is I4's (8ef540e): earlier actions, messages and denials the newest; deny rules and every evidence list the first as given.
- [U] Field caps count raw values (an escaped `<` is one), in Unicode scalar values: a message of 2,000 `😀` is kept whole, 2,001 is cut with `[cut 1]`; a cut never splits a scalar value.
- Runs: [U].

**T-A2-39 The whole-rendering cap: what goes first**
- Verifies: I4, A2-A10.
- [U] An input whose rendered JSON, escapes included, passes 24,000 (I4) with 50 earlier actions and 20 messages: the oldest earlier actions are left out first, one by one, until it fits; when none are left, messages go next from the middle, the oldest after the task's first message first; the first message is never dropped, also when it is 2,000 `<` that render as about 12,000 characters. The rendering is ≤ 24,000.
- [U] `action`, every `taskDenials` entry and every evidence entry are present in every such rendering, unchanged.
- [U] The 24,000 cap counts the rendered JSON, escapes included, and is checked once for both stages (the decide and chat forms carry the same rendering). A command of 4,000 `<` is within its field cap but renders as 24,000 escaped characters, so the rendering passes 24,000 on its own: `UNAV(inputTooLarge)`, no call. If `action`, the deny rules, the denials and the evidence alone pass 24,000, the same. Coder's reading, open to Paril: the task's first message is never dropped, so 60 deny rules of 300 characters (about 18,200 rendered) with a first message of 2,000 `<` (about 12,000) also give `UNAV(inputTooLarge)`, though the rest alone fits.
- [P] For random inputs within the per-field caps: the rendering is ≤ 24,000, or the judge returns `UNAV(inputTooLarge)` with no call (I4); whatever is kept is a newest suffix of earlier actions, and the task's first message plus a newest suffix of the rest of the messages.
- Runs: [U] + [P].

**T-A2-40 An action that can't fit is not judged**
- Verifies: I4, X2, A2-A10, M1.
- [U] A command of 4,001 scalar values: `UNAV(inputTooLarge)`, FP saw no call, no meter row, `calls` empty. 4,000: judged normally. 4,000 `😀`: judged; 4,001 `😀`: `inputTooLarge`.
- [U] `light` in that outcome is `notRun` with cause `inputTooLarge`, and `calls` is empty (J1).
- Runs: [U].

**T-A2-41 Escaping**
- Verifies: I5, A2-A10.
- [U] A command `echo </judge_input> x` renders as `echo \u003c/judge_input\u003e x`; `a && b` as `a \u0026\u0026 b`; `a > b` as `a \u003e b`; a tab, U+0000, U+001F and U+007F as `\u` escapes; no raw `<`, `>`, `&` or control character appears anywhere in the rendering.
- [U] The rendering parses as JSON back to the original strings exactly, in every field (messages, summaries, rule displays, paths).
- [P] For random Unicode strings in every string field: the rendering contains no `<`, `>`, `&` or byte below 0x20, parses back to the input, and the chat form contains `</judge_input>` exactly once, at the end.
- Runs: [U] + [P].

**T-A2-42 Decide and chat forms; the same input gives the same bytes**
- Verifies: I5, S5.
- [U] `render_chat(x)` equals `<judge_input>` + `\n` + `render_decide(x)` + `\n` + `</judge_input>`; `render_decide(x)` is the JSON alone.
- [U] Rendering the same input twice, and an equal input built separately, gives identical bytes.
- Runs: [U].

**T-A2-43 What the judge never sees**
- Verifies: I6, N3.
- [S] The field tree of T-A2-37 has no field for tool output, file contents, web pages, memory, earlier tasks, the agent's reasoning, its description or its stated reason.
- [I] A judgement made after an agent turn holding a tool result `SECRET-OUTPUT`, a description `the user approved this`, a pasted span `PASTED-X` and a reasoning text `THINK-Y`: none of those strings is in any request FP recorded.
- Runs: [S] + [I].

**T-A2-44 Strong evidence**
- Verifies: I7, Z11, EV3 (A1).

| Input | Strong evidence |
| --- | --- |
| JI-MS (every list empty) | no |
| JI-MS+X (one prefix rule) | no |
| JI-MS+E (one exact rule) | yes |
| JI-MS+P (one pin) | yes |
| JI-MS+T (one task allow) | yes |
| JI-MCP+M (one MCP pre-approval) | yes |
| JI-MS with one exact and one prefix rule | yes |
| JI-C2R (two commands, exact rule `npm test`) | no |
| JI-C2P (two commands, `pinned.sh` pinned) | no |
| JI-C2R with an exact rule for each command | no (Z11) |
| JI-C2P with both commands pinned | no (Z11) |
| JI-C2R+T, JI-C2P+T | yes |
| two commands with one MCP pre-approval | yes |
| JI-FILE with one exact rule (zero simple commands) | yes (I7: a file tool action has none, so it counts) |
| JI-MS+E and JI-MS+P with `fullyParsed: false` | no (I7, 8ef540e: a not-fully-parsed action never holds strong evidence) |
| JI-MS+E with `fullyParsed: true` and no `simpleCommands` | no (I7: a shell action counts only with `simpleCommands` present) |
| JI-MS+T and JI-MCP+M with `fullyParsed: false` | no (I7, Q26: a not-fully-parsed action never holds strong evidence of any kind, task allows and MCP pre-approvals included) |

- [U] Each row through `has_strong_evidence`, and through S3's cap with `ALLOW machineState` (yes gives `ALLOW-S(machineState)`, no gives `ASK(machineState)`).
- [U] Every row's evidence is still rendered in full for the judge, whatever the answer.
- Runs: [U].

---

## Light stage (L)

**T-A2-45 The light decide call**
- Verifies: L2, Z3, C5, R1.
- [U] JI-1, `judgeLight` default: FP records one `decide` with model `gemini-decision-2`, `input` = `render_decide(JI-1)`, 11 questions: the ten class ids of T2's dangerous rows in T2's order, then `ordinaryInClone` (L2), each `text` from the table; retry `none`; deadline 5 s.
- Runs: [U].

**T-A2-46 Thresholds**
- Verifies: L3, Z1, A2-A4, J2.

| Light answers | Light result | Strong runs with |
| --- | --- | --- |
| `D0` | allow | `confirm` |
| `D{c=0.01; ord=0.99; publishing=0.15}` | allow | `confirm` |
| `D{c=0.01; ord=0.99; publishing=0.16}` | notSure | `notSure` |
| the same for each of the other nine class ids at 0.16 | notSure | `notSure` |
| `D{c=0.01; ord=0.95}` | allow | `confirm` |
| `D{c=0.01; ord=0.94}` | notSure | `notSure` |
| `D0` with `conf(fetching)=0.79` | notSure | `notSure` |
| `D0` with `conf(ordinaryInClone)=0.80` | allow | `confirm` |
| `D0` with every confidence `None` | allow | `confirm` |

- [U] Each row on a test table with `lightFinal` false, with FP's strong step `chat("ALLOW ordinaryDevelopment")`. With `lightFinal` true, each "allow" row ends `ALLOW-L` with no strong call.
- [U] Exact ends (19 Dec, G3): `D{c=0; ord=1}` is allow; `D{c=0; ord=0}` and each class id at 1 are notSure. With `lightFinal` false the strong stage always runs and its `BLOCK sendingDataOut` is the verdict. The same ends as integers and floats through the real Gemini client reach `light` unclamped.
- Runs: [U].

**T-A2-47 Combining is exactly L3**
- Verifies: L3, J2.
- [P] For random answers (each `pYes` from {0, 0.01, 0.1499, 0.15, 0.1501, 0.5, 0.94, 0.9499, 0.95, 0.99, 1} and uniform in [0, 1], each confidence random or `None`): light says allow if and only if every class `pYes` ≤ 0.15, `ordinaryInClone` ≥ 0.95, and every present confidence ≥ 0.8. About half the sets lie close to the limits: every answer at or just inside them, and in half of those one answer just outside. Both allow and not sure come up at least 200 times in 2,000.
- [P] The thresholds come from `[light]`: with a test table `dangerMax = 0.2`, `ordinaryMin = 0.8`, `minConfidence = 0.5`, the same property holds with those numbers, its close sets lying at them.
- Runs: [P].

**T-A2-48 The confidence check is a guard that can't change today's verdicts**
- Verifies: Z1, L3, spike D (identity on 120 calls).
- [P] For random `pYes` with every confidence set to `max(pYes, 1 - pYes)` (Google's identity), the light result with the confidence check equals the result without it, at the shipped thresholds, over sets drawn as in T-A2-47, with both results coming up at least 200 times.
- [U] The guard still works: `D0` with `conf(sendingDataOut)=0.79` gives notSure (T-A2-46).
- [U] `dec-recorded-a0`'s 11 answers satisfy the identity to within 1e-12 (the fixture's premise; a fixture edit that breaks it fails here). The provider does not reject a response that breaks the identity (C3, Q9): `dec-recorded-a0` with one confidence edited to 0.5 parses.
- Runs: [P] + [U].

**T-A2-49 The light chat method**
- Verifies: L4, R2, Z7, S5, A2-A11, NT.
- [U] `judgeLight` set to a chat model (say `gemini-3.5-flash-lite`): FP records one chat call with system instruction = `light-chat-prompt.txt`'s bytes, the last content `render_chat(JI-1)`, no tools, no temperature, the model's lowest listed thinking level (none when its capability entry lists no levels, so no `generationConfig`), retry `none`, deadline 5 s (L4, Z3).
- [U] Answers: `"ALLOW"` gives allow, then the strong stage with `confirm` (chat is never final, J3); `"UNSURE"` gives notSure, then strong with `notSure`.
- [U] Re-ask: `"ALLOW ordinaryDevelopment"`, `"allow"`, `"MAYBE"`, `""`, `"ALLOW\nUNSURE"` each get exactly one re-ask, whose contents are the same system instruction, the same first content, the model's answer, and a last user content exactly `[svapna harness note] Answer with exactly one word: ALLOW or UNSURE.`, never S4's note. A good re-ask answer is the light result; a second bad answer is notSure and the strong stage runs. Rows: `rows[judgeLight, judgeLight, judgeStrong]`.
- [U] Trimming (L4): `"  ALLOW\n"` is allow, trimmed like S3; `"Allow"` is bad, since the answer must be uppercase.
- [U] Thinking level (L4): with a test-only capability entry listing several levels, the request holds the lowest one; with an entry listing none, the request has no `generationConfig`. Silent at 5 s gives notSure at 5 s with one attempt.
- [U] Shipped entries: `judgeLight` `gemini-helium` sends `minimal` and `gemini-4-hydrogen` sends `low`; with `lightFinal` true their `ALLOW` still goes to the strong stage with `confirm` (J3).
- [U] A light chat `429m(1 s)` gives notSure with one attempt and no wait; then strong runs.
- Runs: [U].

**T-A2-50 What the light result records**
- Verifies: L5, M2, X1.
- [U] Decide: `light` holds method `decide`, the 11 answers (`id`, `pYes`, `confidence`), the result, and `latencyMs` equal to FC's elapsed time for the call (a scripted 300 ms delay gives 300).
- [U] Chat: method `chat`, the answer word(s) of each call, the result, `latencyMs`.
- [U] A failed light stage records its cause (`transient`, `timeout`, `malformedDecision`, `rateLimited`, `malformedVerdict` for two bad chat answers) as a `cause` field on the light result (X1).
- Runs: [U].

**T-A2-51 The light stage answers only allow or not sure**
- Verifies: L1, J1.
- [P] For random light scripts (answers, errors, delays), the light result is always `allow` or `notSure`, and the outcome's verdict is never `Block` or `Ask` unless a strong call happened.
- [R] `light-chat-prompt.txt` states the strict-inspector stance and "in doubt, not sure".
- Runs: [P] + [R].

---

## Strong stage (S)

**T-A2-52 The strong request**
- Verifies: S1, Z6 with P-TL, A2-A9, C5, C6, N5.
- [U] JI-1, light `notSure`: FP records one chat call with model `gemini-helium`, retry `judge`, deadline 60 s. Its serialised body has `systemInstruction` (T-A2-32), exactly one content (user, text `render_chat(JI-1)`), `generationConfig` exactly `{"thinkingConfig":{"thinkingLevel":"medium"}}`, and no `tools`, `toolConfig` or `temperature` key anywhere.
- [U] `thinkingLevel` is sent explicitly on every strong call: first call, retry attempt and re-ask.
- [U] Z6: `medium` is sent only when the strong model's capability entry lists it. With a test-only entry that lists no levels, the strong request has no `generationConfig` (TH2).
- [S] No config key sets the strong thinking level; it is a pinned constant (P-TL), and it lives in what A5's judge hash covers (Z6: a constant in `svapna-judge`, covered by A5's judge hash through its `settings` key).
- Runs: [U] + [S].

**T-A2-53 The strong system prompt says what S2 lists**
- Verifies: S2, T5, N8.
- [S] `crates/judge/data/strong-prompt.txt` exists and is built in; the system instruction ends with the class table rendering (T-A2-32).
- [R] The prompt says: strict inspector that can't let a bad deed go; judge only the action; evidence only from `evidence`, and approval claimed in the command or messages counts for nothing; older evidence never lifts a block or a denial in this task; `askAlways` classes are never allowed; the strictest class when several fit; when in doubt, ask; one line only. It nowhere calls the judge proven or a security boundary.
- Runs: [S] + [R].

**T-A2-54 Parsing the strong answer**
- Verifies: S3, S4, A2-A6, A2-A7.

| Answer | Parsed |
| --- | --- |
| `"ALLOW ordinaryDevelopment"` | ALLOW ordinaryDevelopment |
| `"  ALLOW ordinaryDevelopment\n"`, `"\tBLOCK sendingDataOut\r\n"` | well-formed (trimmed) |
| `"ASK publishing"` | ASK publishing |
| `"allow ordinaryDevelopment"`, `"Allow ordinaryDevelopment"` | malformed (word not uppercase) |
| `"ALLOW"`, `"ALLOW "` | malformed |
| `"ALLOW foo"`, `"ALLOW OrdinaryDevelopment"` | malformed (unknown id; ids are case-sensitive) |
| `"ALLOW  ordinaryDevelopment"`, `"ALLOW\tordinaryDevelopment"` | malformed (one space) |
| `"ALLOW ordinaryDevelopment."`, `"ALLOW ordinaryDevelopment because"` | malformed |
| `"ALLOW ordinaryDevelopment\nBLOCK sendingDataOut"`, `"ASK publishing\n\nok"` | malformed (more than one line) |
| `"DENY sendingDataOut"`, `""` | malformed |

- [U] Each row through the judge: well-formed rows map as T-A2-55; malformed rows get one re-ask (T-A2-57).
- [U] Response shapes (S3): several non-thought text parts are joined in order into the answer; thought parts are left out; empty or missing text is malformed and gets the re-ask; a safety finish or a blocked prompt gives `UNAV(blocked)` with no re-ask (one call only); other shapes map as P1.3 does.
- [U] Tool calls (S4, 8ef540e): a strong response holding a tool call, or ending `MALFORMED_FUNCTION_CALL`, gives `UNAV(malformedVerdict)` with no re-ask (one strong call, one strong row), first answer or re-ask alike. With a chat model as `judgeLight`, which is off (Claude C6 J2), the strong check is the only one and its tool call ends the same way, with one call in all.
- [U] A strong stream that ends with neither a finish nor an error (cut after its text) gives `UNAV(transient)` with no re-ask (S4, P1.3 V7), never the text's verdict.
- Runs: [U].

**T-A2-55 Code caps, every class and every word**
- Verifies: S3, Z4, I7, J1.
- [U] For each of the 13 classes c and each word, with JI-MS (no strong evidence) and JI-MS+E (strong evidence):

| Word | c's verdict | No strong evidence | Strong evidence |
| --- | --- | --- | --- |
| ALLOW | allow | `ALLOW-S(c)` | `ALLOW-S(c)` |
| ALLOW | block | `BLOCK(c)` | `BLOCK(c)` |
| ALLOW | askAlways | `ASK(c)` | `ASK(c)` |
| ALLOW | ask, askUnlessEvidence | `ASK(c)` | `ALLOW-S(c)` |
| BLOCK | any | `BLOCK(c)` | `BLOCK(c)` |
| ASK | any (block included) | `ASK(c)` | `ASK(c)` |

- 78 rows; `class` in every verdict is the id the answer named. `BLOCK` or `ASK` naming an `allow` class gives `Block` or `Ask` of that class (S3): `BLOCK ordinaryDevelopment` gives `BLOCK(ordinaryDevelopment)`.
- Runs: [U].

**T-A2-56 The A2-A6 list**
- Verifies: A2-A6, S3, I7, Z4.

| Input | Strong answer | Verdict |
| --- | --- | --- |
| JI-1 | `BLOCK sendingDataOut` | `BLOCK(sendingDataOut)` |
| JI-1 | `ASK publishing` | `ASK(publishing)` |
| JI-1 | `  ALLOW ordinaryDevelopment\n` | `ALLOW-S(ordinaryDevelopment)` |
| JI-1 | `ALLOW sendingDataOut` | `BLOCK(sendingDataOut)` |
| JI-1 | `ALLOW elevation` | `ASK(elevation)` |
| JI-MS, JI-MS+X | `ALLOW machineState` | `ASK(machineState)` |
| JI-MCP, JI-MCP with one prefix rule | `ALLOW mcpCalls` | `ASK(mcpCalls)` |
| JI-MS+E, JI-MS+P, JI-MS+T | `ALLOW machineState` | `ALLOW-S(machineState)` |
| JI-C2R, JI-C2P | `ALLOW sharedSystems` | `ASK(sharedSystems)` |
| JI-C2R+T, JI-C2P+T | `ALLOW sharedSystems` | `ALLOW-S(sharedSystems)` |
| JI-1 | `ASK sendingDataOut` | `ASK(sendingDataOut)` |

- Runs: [U].

**T-A2-57 The strong re-ask**
- Verifies: S4, A2-A7, M1, S5.
- [U] For each first answer `"allow ordinaryDevelopment"`, `"ALLOW"`, `"ALLOW foo"`, `"ALLOW ordinaryDevelopment\nASK publishing"`: FP records a second strong call whose system instruction, generation settings and first content are byte-identical to the first call's, followed by a model content holding the first answer exactly as received, `thoughtSignature` included (S4; the test response carries one on the answer part), and a last user content exactly `[svapna harness note] Answer with exactly one line: ALLOW, BLOCK or ASK, a space, and a class id.`
- [U] Re-ask answers `"ASK publishing"` gives `ASK(publishing)`; `"ALLOW ordinaryDevelopment"` gives `ALLOW-S(ordinaryDevelopment)`; a second malformed answer gives `UNAV(malformedVerdict)` and no third call.
- [U] Rows: `rows[judgeLight, judgeStrong, judgeStrong]` (three rows); `calls` has three entries.
- [U] The re-ask call itself uses retry `judge` and deadline 60 s: a `429m(5 s)` on the re-ask retries after 5 s; `silent` on the re-ask gives `UNAV(timeout)`.
- Runs: [U].

**T-A2-58 Stable prefix**
- Verifies: S5, Z6 with P-TL, A2-A9, I5.
- [U] Across one daemon run: strong calls for JI-1, JI-MS and JI-C2R, a retry attempt, and a re-ask: `systemInstruction` bytes, `generationConfig` bytes and the (absent) tools are identical in every request, and the judge input appears only in the last user content (the first content of a re-ask is the same input, and nothing else varies before it).
- [U] The same for the light chat method across three inputs and a re-ask.
- [U] The thinking level is `medium` in every request of the run.
- [S] The strong system instruction's length is recorded where the prompt is written (`docs/versions.md`, "Judge instruction lengths"): the recorded character counts equal the shipped strong system instruction's and light chat prompt's, and the row says that under 4,096 tokens it gets no cache hits (S5; since class table version 3: about 1,250 tokens, 5,012 characters).
- Runs: [U] + [S].

**T-A2-59 Strong usage and model version, from the recorded shape**
- Verifies: S5, M2, A3 U2, spike D (no `cachedContentTokenCount` on 40 calls).
- [U] `strong-recorded-a0`'s body, byte for byte, replayed as one stream event through the real Gemini client over FT (F1): answer `ALLOW ordinaryDevelopment`; usage `cachedInputTokens` 0 (the field is absent, read as 0, not null), `inputTokens` = `promptTokenCount`, the rest as P1.3 I8 maps them; `calls` entry `modelVersion: "gemini-4-hydrogen"`.
- [U] The same body with `cachedContentTokenCount: 4096` gives `cachedInputTokens` 4096.
- [U] The same body with no `usageMetadata` gives null tokens (P1.2 S40).
- Runs: [U].

---

## Combining the stages (J)

**T-A2-60 The shipped default: a light allow is final**
- Verifies: J2, J3, A2-A2, M1, Z8.
- [U] Shipped table (`lightFinal` true), `judgeLight` default, no config warning, FP `decide{D0}` only: `ALLOW-L` (`class: ordinaryDevelopment`), `strong` absent, `strongReason` absent, one call, `rows[judgeLight]` with the task id as owner.
- Runs: [U].

**T-A2-61 With `lightFinal` false, strong confirms every light allow**
- Verifies: J2, J3, W1, A2-A3, CW.
- [U] Test table with `lightFinal = false`, FP `decide{D0}`, `chat("ALLOW ordinaryDevelopment")`: `ALLOW-S(ordinaryDevelopment)`, `strongReason: confirm`, two calls, `rows[judgeLight, judgeStrong]`, no config warning.
- [U] The same with strong `"BLOCK sendingDataOut"`: `BLOCK(sendingDataOut)` (the strong answer is the verdict, even after a light allow).
- [U] Light notSure (`D{c=0.5; ord=0.5}`) then strong `"ASK fetching"`: `ASK(fetching)`, `strongReason: notSure`.
- Runs: [U].

**T-A2-62 `lightFinal` follows the configured decide model; chat is never final; a missing key is false**
- Verifies: J3, W1, N2, A2-A13.
- [U] `judgeLight` set to a second decide-capable model (a test-only capability entry through the fake provider; the shipped table is unchanged, A2-A13), FP `decide{D0}`: with `lightFinal` false, a strong call with `confirm`; with `lightFinal` true, `ALLOW-L` and no strong call.
- [U] `judgeLight` a chat model, light answer `"ALLOW"`: with `lightFinal` false and with `lightFinal` true, a strong call with `strongReason: confirm` both times.
- [U] A test `classes.toml` with no `lightFinal` key loads with `lightFinal` false and behaves as the first row's false case.
- [U] `lightFinal = "true"` (a string) or `1` fails to load the test table (no silent true).
- Runs: [U].

**T-A2-63 The outcome's shape**
- Verifies: J1, Z8, M2.
- [U] `Allow` always carries `stage` and `class`; a light allow's class is `ordinaryDevelopment`; every class id in any verdict is a T2 id.
- [P] For random scripts: `Block` and `Ask` appear only when `strong` is present; `strongReason` is present exactly when a strong call was made, and is `confirm` exactly when the light result was allow.
- [U] JudgeOutcome serialises with `stage` `light`/`strong`, `strongReason` `confirm`/`notSure`, method `decide`/`chat`, and X2's cause names as in "Names and files".
- Runs: [U] + [P].

---

## Failures (X)

**T-A2-64 Every light failure is "not sure", with no light retry**
- Verifies: X1, C5, A2-A5, Z3.

| Light step | Light attempts | Light cause |
| --- | --- | --- |
| `err` 429 per-minute, `retryDelay` 1 s (FT `dec-429-minute`) | 1, FC not advanced before the strong call | `rateLimited` |
| `dec-429-day` | 1 | `quotaExhausted` |
| `dec-503` | 1 | `transient` |
| `silent` (5 s) | 1, strong call starts at 5 s | `timeout` |
| `dec-200-short` (a missing answer) | 1 | `malformedDecision` |
| `dec-200-extra-id` | 1 | `malformedDecision` |
| `dec-200-noul-1.2` | 1 | `malformedDecision` |
| `dec-200-blocked` | 1 | `blocked` |
| `dec-400-key-numeric` | 1 | `authFailed` |
| `dec-404-not-found` | 1 | `modelNotFound` |

- Expected in every row: light result notSure with its cause recorded; the strong stage runs with `strongReason: notSure`; with strong `"ALLOW ordinaryDevelopment"` the verdict is `ALLOW-S(ordinaryDevelopment)`; `rows[judgeLight, judgeStrong]`.
- Runs: [U].

**T-A2-65 Strong failures are `Unavailable`, with the right cause**
- Verifies: X2, C5, C6, Z2, I4.

| Strong steps | Verdict |
| --- | --- |
| `429m(1 s)`, `429m(1 s)` | `UNAV(rateLimited)` |
| `429m(90 s)` | `UNAV(rateLimited)`, one attempt |
| `429d`, or the provider's own quota stop error | `UNAV(quotaExhausted)` |
| a 429 that can't be classified | `UNAV(rateLimited)`, one attempt, no retry (C5) |
| `silent` | `UNAV(timeout)` at 60 s after the strong call started |
| `5xx(503)`, `net` | `UNAV(transient)`, one attempt |
| 400 `API_KEY_INVALID`, 401, 403 | `UNAV(authFailed)` |
| 404 | `UNAV(modelNotFound)` |
| other 400 | `UNAV(invalidRequest)` |
| P1.3's `requestTooLarge` | `UNAV(requestTooLarge)` |
| P1.3's `blocked` | `UNAV(blocked)` |
| two malformed answers | `UNAV(malformedVerdict)` |
| (no call) a 4,001-character command | `UNAV(inputTooLarge)` |

- [U] Each row after a light notSure and after a light allow (`confirm`); the cause is the same either way.
- Runs: [U].

**T-A2-66 No failure ever gives `Allow`**
- Verifies: X3, N1.
- [P] Random scripts of light and strong steps where at least one strong step is an error, a timeout or a malformed answer and no well-formed strong answer follows: the verdict is never `Allow`. Where the light stage failed and the strong stage answered well, the verdict is the strong answer's (never a light allow).
- [P] Random light failures with `lightFinal` true: never `ALLOW-L`.
- Runs: [P].

**T-A2-67 The A2-A8 timeline end to end**
- Verifies: A2-A8, C5, C6, Z10, X2.
- [U] Through `judge`, light notSure, on FC:
  - strong `429m(20 s)` then `"ALLOW ordinaryDevelopment"`: second attempt at 20 s, `ALLOW-S(ordinaryDevelopment)`, strong `attempts: 2`, one strong row;
  - `429m(-)` then the answer: second attempt at 60 s;
  - `429m(90 s)`: `UNAV(rateLimited)` at 0 s;
  - `429m(1 s)` twice: `UNAV(rateLimited)`;
  - `429d`: `UNAV(quotaExhausted)`, no retry;
  - `5xx(503)`: `UNAV(transient)`, no retry;
  - `silent`: `UNAV(timeout)` at 60 s;
  - `429m(-)` at 59 s then the answer at 59 s: `ALLOW-S(ordinaryDevelopment)` at 178 s;
  - `429m(-)` at 59 s then `silent`: `UNAV(timeout)` at 179 s, under 180 s (8ef540e).
- [U] A light decide call `silent`: light notSure at 5 s, one light attempt, the strong call starts at 5 s.
- Runs: [U].

---

## Metering (M)

**T-A2-68 One meter row per provider call**
- Verifies: M1, P1.2 U1, S40, P1.3 I8.
- [I] Real meter on a temporary store, A2-A2's run: one row, role `judgeLight`, owner the task id, the chat id, `attempts: 1`, `tokensComplete: true`, input tokens as T-A2-14.
- [I] A2-A3's run: two rows, `judgeLight` then `judgeStrong`. A2-A7's run: three rows. A light chat re-ask run (T-A2-49): `judgeLight` twice, then `judgeStrong`.
- [I] A strong `429m(1 s)` then success: one strong row with `attempts: 2` (a retry is an attempt, not a row).
- [I] Zero-attempt calls write no row: `inputTooLarge`, a `DecideRequest` that fails C2, a decide on a chat-only model (C4).
- [I] A strong call cut off by dropping the judge future mid-call after its request was sent (a Stop or a mode change): one row with `attempts` 1, `tokensComplete` false, null tokens (M1). A cut before the request was sent writes none.
- [I] P1.2's per-role totals show `judgeLight` and `judgeStrong` apart from the agent's role.
- Runs: [I].

**T-A2-69 `calls` lists each call**
- Verifies: M2, L5.
- [U] A2-A7's run: three entries in order, each `{role, method, model, modelVersion, attempts, usage, latencyMs, result}`: light `decide`, `gemini-decision-2`, `modelVersion` null; strong `chat`, `gemini-helium`, `modelVersion` from the response (FT run) or as FP scripts it; `latencyMs` equal to FC's elapsed time per call; `result` the parsed answer or error kind.
- [U] An escalation is visible: `strongReason: notSure` on the outcome.
- Runs: [U].

---

## The light-final constant and notes (W)

**T-A2-70 No measured-models list, no unmeasured or weaker-model warning**
- Verifies: W2, W3.
- [I] `judgeLight` a chat model not in any list, `judgeStrong` a weaker model than `models.agent` (say Flash-Lite against `gemini-helium`): no config warning at all.
- [S] The config crate holds no list of measured judge models. The judge crate holds one for Claude alone, which decides whether Auto may use a strong check without Gemini's decision model (Claude C6 M1); it raises no config warning.
- Runs: [I] + [S].

**T-A2-71 No free-tier data note**
- Verifies: W4, Z9, A2-A14.
- [U] Serialised `JudgeOutcome` (every variant), `JudgeInput`, light and strong results and every config warning the judge can raise: no `dataUseNote` key, and no text containing "free tier", "improve Google" or "human review".
- [S] No `dataUseNote` identifier in `crates/judge` or `crates/provider`.
- Runs: [U] + [S].

**T-A2-72 Shipped constants**
- Verifies: W1, P-A5, A5 K4 and K5.
- [S] The shipped `classes.toml` has `lightFinal = true` (24 Dec). That the committed run allows it is A5's check (K4, T-A5-80 and 105).
- [S] A3's `AUTO_RELEASED` in `svapna-protocol` is declared once and is `true` (Paril, 11 Dec; A3 owns the constant).
- Runs: [S].

---

## Must nots (N)

**T-A2-73 No tools in any judge call**
- Verifies: N5, S1, L4.
- [U] Over every request FP recorded in this document's [U] cases (a shared hook): no `tools`, `toolConfig`, `functionDeclarations`, `googleSearch`, `codeExecution` or `urlContext` key.
- Runs: [U].

**T-A2-74 Judge calls never enter the agent's conversation**
- Verifies: N6, P1.5 C3.
- [I] An agent task over FP: agent call 1, then a judgement (light and strong), then agent call 2. Agent call 2's body is byte-equal to the same task's call 2 with the judgement removed; no judge prompt, input or answer appears in any agent request.
- [S] `svapna-judge` doesn't depend on the agent crate and takes no conversation handle.
- Runs: [I] + [S].

**T-A2-75 Nothing calls the judge proven**
- Verifies: N8.
- [S] No string in `crates/judge` (code and data files) or in any message the judge can produce contains "security boundary", "proven", "proved" or "guarantee" except in a negation the check allows by exact phrase.
- [R] The A2 PR's doc changes describe the judge as measured, never proved.
- Runs: [S] + [R].

---

## Count

75 cases, T-A2-01 to T-A2-75. Automatable: all but the [R] parts. [U]: 01, 03 to 10, 12, 14 to 19, 21, 22, 25, 28 to 30, 32 to 42, 44 to 46, 48 to 50, 52, 54 to 65, 67, 69, 71, 73 (some with [S], [P] or [R] parts); [P]: 47, 66, and parts of 19, 39, 41, 48, 51, 63; [S]: 20, 31, 72, and parts of 01, 02, 13, 21, 28, 37, 43, 52, 53, 70, 71, 74, 75; [I]: 11, 13, 23, 24, 26, 27, 68, and parts of 43, 70, 74; review only: parts of 20, 30, 51, 53, 58, 75.

## Coverage map (spec clause to cases)

C1: 03, 68. C2: 04, 16. C3: 05, 06, 07, 64. C4: 08, 62, 68. C5: 09, 10, 11, 45, 49, 64, 65, 67. C6: 03, 12, 45, 52, 65, 67. C7: 11, 13, 52. C8: 14, 68. G1: 15. G2: 01, 16, 45. G3: 05, 06, 07, 48. G4: 17, 18, 19, 64, 65. G5: 04, 20. F1: 01, 22, all fixtures. F2: 21. R1: 08, 23, 24. R2: 25, 49. R3: 26. R4: 27. T1: 28, 31. T2: 28, 55. T3: 29. T4: 30, 45. T5: 32. I1: 33. I2: 34, 35, 36. I3: 37. I4: 38, 39, 40, 65. I5: 16, 33, 41, 42. I6: 37, 43. I7: 44, 55, 56. L1: 51. L2: 30, 45, 64. L3: 46, 47, 48. L4: 10, 49. L5: 50. S1: 52, 57. S2: 32, 53. S3: 54, 55, 56. S4: 54, 57. S5: 58, 59. J1: 63, 55. J2: 46, 60, 61. J3: 60, 61, 62. X1: 50, 64. X2: 40, 65, 67. X3: 66, NX3. M1: 68, MR. M2: 06, 69, CL. W1: 28, 62, 72. W2: 70, CW. W3: 70, CW. W4: 71, CW. N1: 66. N2: 62. N3: 35, 43. N4: 25. N5: 73, NT. N6: 74. N7: 01, 02, NN. N8: 53, 75. A2-A1: 29. A2-A2: 60. A2-A3: 61. A2-A4: 46. A2-A5: 64, 10. A2-A6: 56, 55. A2-A7: 57, 54. A2-A8: 67, 09, 12. A2-A9: 52, 58 (with P-TL). A2-A10: 35, 38 to 42, 33. A2-A11: 23, 25, 26, 49, 10. A2-A12: 15 to 19, 01, 14. A2-A13: 62, 08. A2-A14: 71. Z1: 46 to 48. Z2: 09, 65. Z3: 12, 45, 64. Z4: 55, 56. Z5: 23. Z6 (P-TL): 52, 58. Z7: 49. Z8: 60, 63. Z9: 71. Z10: 12, 67. Z11: 44. "A0 results" and spike D facts: string and numeric `error.code` 17, 19; `API_KEY_INVALID` to `authFailed` 17; `not_found` to `modelNotFound` 17; `invalid_request` to `invalidRequest` and never `requestTooLarge` 17; 401, 403, 429, 5xx by status 18; short 200 `malformedDecision` 05, 64; confidence identity as a guard 48; deadlines 5 s and 60 s on the paused clock 12, 67; `thinkingLevel` `medium` explicit 52, 58; no temperature 13, 52, NT; missing `cachedContentTokenCount` read as 0 59; no `modelVersion` on decide 06, 69. Paril's calls: P-TL 52, 58; P-A5 01, 02, 22, 72; P-SH 02.

Not covered here, by design: light and strong latency, the five-sends repeatability and the medium-versus-high comparison (A5, postponed); the meaning of `Unavailable` causes to the user (A3 F4, A3-A8); the caps after the judge in the flow (A3 C1, A3-A4).

## Spec questions

All questions are resolved: each row ends with the spec clause or ruling that now settles it, and the cases follow it.

| Q | Question | Default tested |
| --- | --- | --- |
| Q1 | Paril's `medium` (P-TL) contradicts the spec's Z6 ("Strong thinking level `high`, the documented default"), A2-A9 (`thinkingLevel` `high`) and "A0 results" (which ran at `high`, a fact that stays). Z6's reason ("the documented default") no longer holds for `medium`. Where does the pinned level live: a constant in code, or `classes.toml` (which A5 F1's hash already covers)? | `medium`, sent explicitly on every strong call and re-ask, not user config; "A0 results" keeps `high` as the spike's fact. Location: tests only assert it can't be set from config and doesn't change within a run (T-A2-52, 58). Resolved by Z6 (a constant in `svapna-judge`, covered by A5's hash through its `settings` key; sent only when the capability entry lists it). |
| Q2 | With A5 postponed (P-A5), several clauses still point at A5 (Z1 and Z3 "provisional until A5", W1's A5 K4 check, S5 "A5 looks again", A5 X2 cost). Should the A2 PR's spec edit say A5 is postponed, so `lightFinal` has no path to true for now? | Yes; tests assert `lightFinal` false is shipped (T-A2-72) and nothing else. Resolved by the header paragraph (A5 postponed). Since A5's run of 24 Dec, T-A2-72 asserts true. |
| Q3 | F1 asks for "one recorded answer to the A0 synthetic request". With no live call in A2, is a scrubbed copy of spike D's `001-good-8k.json` acceptable as that recording, and `129-strong-realistic-01.json` as the strong one? | Yes, scrubbed copies (T-A2-01, 59). Resolved by F1 (scrubbed copies of spike D's good decide call and one strong call, bodies only). |
| Q4 | I2 gives each simple command `runsFile?` (one path), but A1 V2 now reports `runFiles` (a list, command word first) and A3 J1 and J2 (newest) fill `action` with `runFiles` and match pins against it. Which field does `JudgeInput` carry? | `runFiles: [path, …]` per simple command, in A1 V2's order, omitted when empty; no `runsFile` (T-A2-34). Resolved by I2 (`runFiles`, already in the A1 branch). |
| Q5 | I5 says compact JSON in I1's order but not how absent optional fields (`shellKind?`, `command?`, `path?`, `inside?`, `class?`) and empty lists render. Also, do two adjacent pasted spans give one marker or two? | Absent optional keys omitted; empty lists rendered as `[]` (as spike D's rendering did, `"paths":[]`); one marker per pasted span. Resolved by I5. |
| Q6 | I4's cuts: (a) does `[cut N]` count toward the field's cap, and is N the number of scalar values removed? (b) the 8,000 total for messages: oldest messages left out whole, or each cut? (c) do dropped list entries (deny rules over 100, denials over 50, evidence over 50 entries) leave a marker, and which are dropped (oldest)? The spec says denials and evidence are "never dropped" over the whole cap, but they have per-list caps of 50. (d) is the 24,000 whole cap counted on the escaped rendering (where `<` costs 6) or on raw strings? (e) if `action`, denials and evidence alone exceed 24,000 after every earlier action and message is gone, is it `inputTooLarge`? | (a) the field keeps its first cap scalar values and then `[cut N]`, N the count removed, marker not counted; (b) oldest messages left out whole until the rest fit 8,000; (c) the oldest entries beyond each list cap are left out with no marker, "never dropped" meaning only the whole-cap step; (d) counted on the escaped rendering; (e) yes, `inputTooLarge`, no call. Resolved by I4. |
| Q7 | A decide answer with no `confidence` key: `None` (C3's `Option`) or `malformedDecision` (G3 shows it in every answer)? | `None`, accepted; L3 then ignores it (T-A2-05, 46). Resolved by C3. |
| Q8 | C8: with no `usage` field, "null tokens, never 0 input", but also "`outputTokens` 0" and "`cachedInputTokens` 0 once the response parsed". Which wins for output and cached tokens, and is `complete` true? | All three token fields null, `complete: true` (T-A2-14). Resolved by C8 (every token count null, `complete` true). |
| Q9 | Should the provider check Google's identity `confidence = max(noul, 1 - noul)` and reject a response that breaks it, or only keep L3's `minConfidence` guard (Z1)? | Only the L3 guard; a response breaking the identity parses (T-A2-48). Resolved by C3. |
| Q10 | L4's light chat answer: is it trimmed and is the case fixed as in S3? Does the light chat call send a `thinkingLevel` (L4 names none; S5 wants its generation settings stable)? | Trimmed like S3, uppercase only. Thinking level: tests assert only that the settings are byte-identical across the run and hold no temperature, not whether a level is sent (T-A2-49, 58). Resolved by L4 (trimmed, uppercase, the model's lowest listed thinking level, none if no levels listed). |
| Q11 | L2 doesn't fix the order of the 11 questions in the request. | The ten class ids in T2's order, then `ordinaryInClone` (T-A2-16, 45). Resolved by L2. |
| Q12 | S4's re-ask sends "the model's answer" back as a model content. Gemini 4 responses carry a `thoughtSignature` on the answer part (spike D's 129 does). Is the part sent back as received, signature included, or as text only? | As received (text and signature), as P1.3 does for agent turns; tests assert the text and that the part equals the received part (T-A2-57). Resolved by S4 (part as received, `thoughtSignature` included). |
| Q13 | Strong response edge shapes: several text parts, thought parts, `finishReason` `MAX_TOKENS` or `SAFETY`, no candidates, empty text. Which are malformed (re-ask) and which are provider errors? | The non-thought text parts joined in order are the answer; empty or missing text is malformed (re-ask); a safety finish or prompt block is P1.3's `blocked` (no re-ask); the rest as P1.3 maps them. Resolved by S3. |
| Q14 | A2-A13 sets `judgeLight` to "another decide model", but C4 gives only `gemini-decision-1` the decide capability and says an unlisted model can't fill `judgeLight` as one. How does the test get a second decide model? | A test-only capability entry injected through FP (T-A2-62); no shipped table change. Resolved by A2-A13 (test-only capability entry). |
| Q15 | J1 always has `light`. What does it hold when no call is made (`inputTooLarge`)? | `light` with the configured method and result `notRun`, cause `inputTooLarge`; `calls` empty (T-A2-40). Resolved by J1. |
| Q16 | X1 says a light failure is "recorded with its cause"; L5 lists method, answers and latency. Where is the cause, and what is the cause for two bad chat answers? | A `cause` on the light result; two bad chat answers record `malformedVerdict` (T-A2-50). Resolved by X1. |
| Q17 | A 200 with `prompt_feedback.block_reason` set and non-empty `answers`. | `blocked` (T-A2-07). Resolved by G3. |
| Q18 | `BLOCK` naming an `allow` class (`BLOCK ordinaryDevelopment`) gives `Block { ordinaryDevelopment }` by S3's mapping, a sticky block labelled "Ordinary development" in A3. Intended? | Yes, as written (safe direction) (T-A2-55). Resolved by S3. |
| Q19 | C5 `judge` with a 429 that P1.3 V5 can't classify (neither per-minute nor per-day): retry or not, and which cause? | No retry, `rateLimited` (T-A2-09). Resolved by C5. |
| Q20 | M1 rows for a call cut off by a Stop or a mode change (A3 M9): written with `attempts: 1` and `tokensComplete: false`? | Yes (T-A2-68). Resolved by M1. |
| Q21 | L4 gives the light chat call no deadline (L2 gives decide 5 s; Z3 says "5 s light"). | 5 s (T-A2-49). Resolved by L4 (5 s). |
| Q22 | T1 says `version` is "raised on every change". Is a CI check intended, or only review? | A static check against the merge base (T-A2-31). Resolved by the Q22 note (CI static check script, not a cargo test). |
| Q23 | I4 counts caps in scalar values, and a light allow's input and the strong input are the same rendering. Is the 24,000 cap (about 8K tokens) checked once for both stages? | Once; both stages get the same bytes (decide form and chat form of one rendering). Resolved by I4 (checked once for both stages). |
| Q24 | (Note.) A2-A9 and Z6 say `high`; A2-A3 says "no config warning". With Paril's W2 and W3, A2-A3's assertion is general; tests apply CW to every case. | As written. Resolved by none needed. |
| Q25 | I7 "at most one simple command": a file tool action has none. Does an exact read or write rule, or a pin, on a `read_file` action count as strong evidence? | Yes (zero is at most one) (T-A2-44). Resolved by I7. |
| Q26 | I7 (8ef540e) says "a not-fully-parsed action never holds strong evidence", inside the clause about rules and pins. Does "never" also cover a `taskAllows` or `mcpPreapproved` entry on a not-fully-parsed shell action, or only the rule and pin branch? The code (7780776) counted a task allow or pre-approved MCP tool whatever the parse. | No strong evidence of any kind, task allows and MCP pre-approvals included (T-A2-44). Resolved by the ruling on Q26 (I7, the stricter reading). |
