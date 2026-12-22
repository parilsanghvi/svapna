# Spec: thinking level per task, changeable mid-chat (board #80)

**Decided by Paril, 6 Dec 2026** (thread "Speed up svapna tasks and prompt caching", [speed plan](https://claude.ai/artifact/U5GBHsZtjF28TRmpC8UP1U)): the user picks a thinking level per task and can change it while working, accepting that a change resets that chat's prompt cache. Plan reviewed by the Fable reviewer; Paril took every recommendation on 7 Dec ([review doc](https://claude.ai/artifact/87dUY5EAFmtzJiexqLaLUB)). Amends P1.3 I6 (capability table), P1.1 and P2.4 PR1 (method and event lists), P1.4 T1 and L6 (records), P1.5 C3 ("generation settings"), P2.4 C2, and P2.6 L1, N1 and M (the composer). Base: origin/main e0b0976. Coding starts after the CI work and the perf stack (#89) land. Tests come from the separate test agent.

## What this package delivers

The composer shows the chat's thinking level beside its mode. One click opens the model's levels (for Gemini 4 Hydrogen: low, medium, high, xhigh) and picking one changes how hard the model thinks from the next model call. svapna sends the level explicitly on every model call, records which level each call and each task used, and keeps every other part of the request byte-identical so the prompt cache only resets when the user changes the level.

## Gemini facts (live docs, read 7 Dec 2026)

- `generationConfig.thinkingConfig.thinkingLevel` is the field. The thinking page says it is "required for Gemini 4 and recommended for Gemini 3 models"; `thinkingBudget` is deprecated on Gemini 4, and "sending `thinkingBudget` and `thinkingLevel` together returns a `400` error". Source: https://aistudio.google.com/docs/thinking?generate-content=true
- `gemini-4-hydrogen`: levels `low`, `medium`, `high`, `xhigh`; default `high`. "You cannot disable thinking for ... Gemini 4 Hydrogen." `minimal` is not supported on Gemini 4 Hydrogen.
- `gemini-helium`, the default since 19 Dec 2026: levels `minimal`, `low`, `medium`, `high`, `xhigh`; default `high`. The composer's list comes from the capability table (TH2), so it shows five levels on Helium.
- Caching page: "Changing `thinking_level` invalidates 100% of the prefix because it serializes first." Gemini 4's implicit-cache floor is 4,096 input tokens; svapna's requests were 2.3k to 2.9k in Paril's run, so today a change costs nothing extra; the cost grows with chat length. Source: https://aistudio.google.com/docs/caching
- svapna sends no `generationConfig` today (crates/provider/src/gemini/request.rs), so Hydrogen runs at its default `high`.

## Provider (TH-P, P1.3 addendum)

- **TH1** `CallRequest` gains `thinking_level: Option<String>`. When `Some`, the body gains `generationConfig: { thinkingConfig: { thinkingLevel: <level> } }`; when `None`, no `generationConfig` (today's body, byte for byte). The `countTokens` body never carries `generationConfig`: the input count doesn't depend on it (E3's body is built without it).
- **TH2** The capability table (I6) gains, per model, its ordered thinking levels and its default level. Hydrogen: `low`, `medium`, `high`, `xhigh`, default `high`. A model not in the table has no levels and no default; svapna then sends no `generationConfig`, as today. Values checked at build time and recorded in docs/versions.md.
- **TH3** The provider never sends `thinkingBudget` or `includeThoughts` (G5: thought text is never requested).
- **TH3a** The level is a string on the wire and on disk, not an enum, so a model with new levels needs no protocol change. `ModelCapabilities` and `UNKNOWN_MODEL` in crates/provider/src/gemini/model.rs gain the two fields (I6 amended).

## The chat's level (TH-C)

- **TH4** Each chat has a thinking level. A new chat starts at the model's own default (Q1). Whenever the model has levels, the level is sent explicitly, the default included. The level comes from the records like the mode (P2.4 M2, P1.5 M3): the latest `thinkingLevelChanged { level }` event, else the default.
- **TH5 `chat.setThinkingLevel { chatId, level }`** changes it at any time, including while a run is going. It stores `thinkingLevelChanged { level }` with its own `seq` and answers `{}`. A level equal to the current one stores nothing and answers `{}` (no needless cache reset). The same-level check and the append happen under the chat's write lock, as `set_mode` does, so with two windows the last write wins and both follow the highest `lastSeq`. Errors, all -32602, matching `chat.setMode`: malformed `chatId`; `unknownChat`; `unsupportedLevel` (not in the chat's wake model's list, including any level when that list is empty). A process svapna started can't call it (P2.4 C1, C2 list gains it).
- **TH6 Which calls use it (Q3).** The level is read when each model call's request is built, so a change during a run applies from the run's next model call (as P2.4 M2 does for the mode). If the build-time check shows Gemini refuses a level change between a `functionCall` and its `functionResponse`, this goes back to Paril with the evidence; the fallback is the next message the user sends, with the level captured at the run's `requestSeq`.
- **TH6a** A change while a permission card waits is stored at once and applies at the next request build; the waiting card is not re-judged (P2.4 M4).
- **TH7 Model changed under the chat (Q5).** A run fixes its model at run start (crates/agent/src/run.rs `settings.model`); TH5 validates against the current config. At each request build, if the stored level is not in the run's model's list (the user changed `models.wake`), the call uses the highest listed level at or below it in the global order minimal < low < medium < high < xhigh, else the model's default, else none; this is Claude Code's rule. An unknown stored string counts as not listed. Nothing is stored for the fallback; `ChatInfo` shows the effective level, and nothing else says it differs from the pick.
- **TH8 Scope.** Only the wake role (the agent loop, its layer 1 re-asks, the reminder call and resumed runs) uses the chat's level. Other roles send none in this package.

## Wire (TH-W, P1.1 addendum)

- **TH9** New method `chat.setThinkingLevel`; new stored event `thinkingLevelChanged { level }` (string). `ChatInfo` in `chat.list` gains `thinkingLevel` (the effective level, or null when the model has none) and `thinkingLevels` (the wake model's levels in order, empty when none). `PROTOCOL_VERSION` goes up by one (8 if nothing else bumps it first). Every new wire name and on-disk field is listed in the PR.

## Records (TH-R, P1.2 and P1.4 addendum)

- **TH10** `thinkingLevelChanged` is a chat event in `messages.jsonl`, replayed to clients like `modeChanged`. It never enters the model's `contents`.
- **TH11** The `modelCall` log record (P1.4 L6) gains `thinkingLevel`: the level in the built request, or null when it has none (P1.4 H3's zero-attempt calls included). Meter rows are unchanged (thoughts tokens in meter rows stay deferred, Paril 6 Dec).
- **TH12** The `tasks.jsonl` open record (P1.4 T1) gains `thinkingLevel`, the level in effect when the task opened (null when the model has none), so later scoring and dreams can group tasks by level. Mid-task changes are in the `modelCall` records.

## Prefix stability (TH-S, P1.5 C3 amendment)

- **TH13** C3 becomes: between two consecutive model calls of one chat, every request field except `contents` and `generationConfig.thinkingConfig.thinkingLevel` is byte-identical; `generationConfig` differs only when the effective level changed between the two calls' builds: a stored `thinkingLevelChanged`, TH7's fallback after a model change, a change of the model's default in the capability table, or the first call of an existing chat after this package (which sent no `generationConfig` before, a one-time cache reset per chat); call n's `contents` stays an element-by-element prefix of call n+1's. The C3 test gains a level change mid-task and a level change between tasks.

## Window (TH-U, P2.6 addendum)

- **TH14** The composer shows "Thinking: high" (the name, Q6) beside the mode indicator, following `ChatInfo.thinkingLevel` and `thinkingLevelChanged` with P1.6 S2's highest-`lastSeq` rule. A click opens a menu of `ChatInfo.thinkingLevels`; picking one sends `chat.setThinkingLevel`, and a pending marker shows until the event arrives (as the mode, P2.6 Q1). Hidden when the list is empty. No keyboard shortcut in this package.
- **TH15** The relay's allow-list gains `chat.setThinkingLevel` (P2.6 L1, whose "Nothing else is added" is amended). While disconnected it sends nothing (L4). P2.6 N1's list gains a level change.
- **TH16 Cache note (Q4).** The menu carries one line, "Changing the level resets this chat's prompt cache, so the next answer costs more input tokens." No confirmation, no chat line (as `modeChanged`, P2.6 M3), and no extra warning for `xhigh`'s cost beyond the usage meter (Q7). All new copy is listed in the PR.

## Must nots

- **TN1** No level change is ever sent without a user's click in the window; replay, reconnect and switching chats send nothing (P2.6 N1).
- **TN2** svapna never changes the stored level on its own (TH7's fallback stores nothing).
- **TN3** No `thinkingBudget`, `includeThoughts` or thought text, ever.
- **TN4** No new config key and no stored per-user default in this package.

## Build-time checks (need Paril's key, about 6 calls)

- Hydrogen accepts each of `low`, `medium`, `high`, `xhigh` on `v1beta ... :streamGenerateContent`, and `thoughtsTokenCount` moves with the level on one fixed prompt. Recorded as fixtures.
- An unsupported level (`minimal`) gives a 400 (`invalidRequest`); recorded as a fixture.
- Time to first byte at `xhigh` on a long prompt, against G7's 300-second first-byte timeout (E4 retries a first-byte timeout up to 4 times, each billed). Any change to G7 goes to Paril.
- A level change between a `functionCall` and its `functionResponse`, with signatures echoed (G5): Gemini must accept it. If it answers 400, TH6's fallback goes to Paril.

## Acceptance checks

- **TH-A1** With no change, every request carries `thinkingLevel` = the default and C3 holds byte for byte.
- **TH-A2** `chat.setThinkingLevel` stores one event, survives a daemon restart, shows in `chat.list`; the same level twice stores one event; an unlisted level answers `unsupportedLevel`.
- **TH-A3** A change mid-run applies from the next model call; the `modelCall` records show the level each call sent; the task's open record shows the level at open.
- **TH-A4** After `models.wake` changes to a model without the stored level, calls use TH7's fallback and `ChatInfo` shows it; an unlisted model sends no `generationConfig`.
- **TH-A5** The composer shows the level, the menu lists the model's levels, a pick sends one request and the indicator follows the event; nothing is sent while disconnected, on replay or on reconnect.

## Paril's calls (7 Dec, "go with recommendations")

1. **Q1 Default level:** the model's own default, sent explicitly (Hydrogen: `high`). Not a fixed svapna default, not a config key.
2. **Q2 Sticks:** the pick sticks for the chat until changed; new chats start at the default. A chat holds one open task at a time and every message continues it (P2.5 O1), so this is per task in practice. Not saved as a default for new chats (can come later), not reset per task.
3. **Q3 Applies:** from the next model call, even mid-task (TH6), subject to the build-time signature check.
4. **Q4 Cache note:** one line in the menu, no confirmation (TH16).
5. **Q5 Fallback after a model change:** silent; the indicator shows the level in use (TH7).
6. **Q6 Name:** "Thinking", not "Effort".
7. **Q7 `xhigh` cost:** no warning beyond the usage meter.

Possible later call: if the build-time check shows `xhigh`'s first byte can pass G7's 300 seconds, Fable recommends raising G7 for `xhigh` calls only, decided on the measurement.

## Settled by Fable (on Paril's veto list)

Always send the level explicitly when the model has levels (Google calls it required on Gemini 4), accepting a one-time cache reset per existing chat at its first call after this package; the same level again stores nothing; `ChatInfo` carries `thinkingLevel` and `thinkingLevels`, no new method or store; TH7's fallback is Claude Code's (simpler alternative for veto: any unlisted level uses the model default); wake role only (TH8); only the task's open record gains the level (TH12); one `PROTOCOL_VERSION` bump, 7 to 8; no keyboard shortcut; `countTokens` never carries `generationConfig`; the level is a string on the wire and on disk.
