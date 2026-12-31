# Spec C1: shared code that knows more than one provider (step 1 of the Claude plan)

**Approved by Paril, 29 Dec 2026** (plan: https://claude.ai/artifact/B5dSK3pFYCqrS62Mkds8Pv, issue 307). Amends P1.3 I1 to I8 and F1, P1.4 C5, L6 and L7, task-boundary CB2 and CB3, A2 R, O5 K9. Written against prelive 0f193784; built after V2.6 (outside tools). Test cases: [claude1-neutral-tests.md](claude1-neutral-tests.md).

## What this package delivers

Nothing a user can see. The code that isn't about Gemini stops using Gemini's format, words and address, so that C2 can add a second provider beside it. **Every request svapna sends to Gemini stays the same byte for byte.**

## Who answers

- **N1** `ProviderId` has two values, `gemini` and `claude`. `provider_of(model)` is the only place that decides: a name that starts with `claude-` is Claude, every other name is Gemini. It ignores nothing else and never fails. The rule for a valid model name (P1.3 V14) stays one rule for both.
- **N2** `Providers` holds one client per provider and is itself a `Provider`: `capabilities`, `call`, `decide` and `count` go to the client of the request's model. The daemon, the judges and dreams hold `Providers` where they hold the Gemini client today. In C1 only Gemini's client exists; a Claude name answers `modelNotFound` with no HTTP request.
- **N3** Capabilities gain `flex` (does the provider sell the half-price tier) and `max_output_tokens`. Gemini's values keep today's behaviour.

## Address and key

- **N4** A transport is made for one endpoint: its origin, the header that carries the key, and fixed extra headers. A request names only a path, and may add headers that hold no secret (C2 E2's `anthropic-beta`). No code can send a key to another origin: the key and the origin are given together, once, when the client is built. Storing or removing a key (C3 K2) replaces that provider's client for the requests after it; one under way ends with the old one. HTTPS only, no redirects, no retries, 30 seconds to connect, as today.
- **N5** Every place that hides Gemini's key (errors, logs, diagnostics, fixtures, the environment of commands) goes through one list of secrets and patterns that a provider can add to. Within one run of the daemon the list only grows: a key that was replaced or removed, or a renewed token, is still hidden, because a request under way may hold it.

## What a stored message holds

- **N6** A part's `provider` value belongs to the provider that made it. A value with the key `claude` is Claude's; any other value is Gemini's. Nothing already on disk changes.
- **N7** The Gemini request builder leaves out another provider's value, and leaves out a text part that is empty once that value is gone. A message with no part left is left out, and only neighbouring tool messages merge, as P1.3 V19 does today.
- **N8** A tool call made by another provider goes to Gemini with svapna's own call id, and its result with the same id. (C4 adds what Gemini needs to accept it.)

## How an answer ended

- **N9** `finished` carries the provider's own word, stored as today, and a neutral kind: `answered`, `toolCalls`, `cutOff` (the output limit), `other`. Gemini: `STOP` is `answered`, or `toolCalls` when the message holds a call; `MAX_TOKENS` is `cutOff`; the rest keep today's handling. The kind is stored as `finishKind` beside `finishReason`; a record without it is Gemini's and is read by Gemini's table.
- **N10** Code that decides something asks for the kind, never for the word: closing an answered task (P2.5), a dream's check that an answer is whole, both judges. A test reads the source of these crates and fails when `"STOP"` appears outside the Gemini module.

## Sizes

- **N11** Two different questions get two functions. *Is this text long?* (shortening earlier tasks, project summary, listing) stays bytes divided by 3 for every provider, measured on the form used today, so the same history is shortened the same way whichever model reads it. The history budget (P1.4 C5) is measured the same way for every provider, so a switch never makes a chat too long for it. *Does this request fit the model?* (the model's real context size, a dream's reserve, O5 K9) asks the provider. For the agent that is the local estimate; the provider's own count is asked over the network only when the estimate passes 85% of the context size, so an ordinary step costs no extra request. A dream's reserve and O5 K9 always ask for the count. Gemini's answer is today's number.

## Records

- **N12** `Usage` and the `modelCall` log record gain `cacheWriteTokens`, and a meter row gains the same optional field. Absent for Gemini, so Gemini's rows don't change. `inputTokens` always means the whole input: fresh, written and read from the cache.
- **N13** `store::Provider` gains `claude`. Usage totals are kept and pushed per provider. A daemon or window that reads a row with an unknown provider skips the row and doesn't fail.
- **N14** The diagnostics fields `geminiStatus` and `geminiMessage` become `providerStatus` and `providerMessage`, and the log line names the provider.
- **N15** The meter's provider comes from `provider_of(model)` at every place that writes a row: runs, repair, both judges, dreams. No constant names Gemini outside the Gemini module, the defaults and the texts.

## Must nots

- **NN1** No request body, path or header to Gemini changes. The recorded requests of P1.3, A2, O5 and D3 to D5 pass unchanged.
- **NN2** No new method, event or config key; `finishKind` is the only new field on disk besides N12's. (The fields of N13 and N14 between daemon and window change as those lines say.) No text a user sees changes.
- **NN3** No migration: old chats, meters and logs are read as they are.

## Acceptance checks

- **C1-A1** All existing recorded-request tests pass without editing a recording.
- **C1-A2** A history with parts of both providers builds a Gemini request with no trace of the Claude data, and the same request as the history without those parts.
- **C1-A3** A Claude model name reaches no Gemini request, from any of the six jobs.
- **C1-A4** A key given for one origin never leaves for another, also when a server answers with a redirect.
- **C1-A5** The same long history is shortened to the same text for a Gemini and for a Claude model.
