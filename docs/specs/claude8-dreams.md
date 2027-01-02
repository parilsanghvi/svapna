# Spec C8: dreams on Claude (step 8 of the Claude plan)

**Approved by Paril, 29 Dec 2026** (plan: https://claude.ai/artifact/B5dSK3pFYCqrS62Mkds8Pv, calls 7(a) and 9). Builds on [C1](claude1-neutral.md) to [C6](claude6-checks.md). Test cases: [claude8-dreams-tests.md](claude8-dreams-tests.md). Amends D6 C1, C4 to C9 and B, D10a CS, CO and CO3, D11 RU. **Starts only after dreams have passed the golden set on Gemini.** They passed on 29 Dec (22 of 26, 2 extra, no trap). Checked against the merged fix on 31 Dec 2026: nothing in it changes this text.

## What this package delivers

Dreams read, argue and decide on Claude Sonnet 5.6 when the user wants that, under the same nightly limit, after a yes that names Claude.

## Which model

- **M1** Dreams stay with the provider the user last agreed to, until the user picks another in the menu's dreams line. A chat's model never moves them.
- **M2** Before any yes, the card asks for the only provider with a key, or for Gemini when both have one.
- **M3** On Claude the dreams model is `claude-sonnet-5-6` unless another is picked, and the arguing side runs on the same model. In config.toml both can be set, as today.
- **M4** A pick holds from the next question on, also in a dream under way (D10a CO3), once the yes covers the provider. Answers already stored are used and not asked again.
- **M5** A user on Gemini notices nothing: same models, same requests, no new question.

## Consent and price

- **P1** The yes is given to a provider (D10a CO5). Picking a provider without a yes opens the card. Until the yes nothing changes: dreams go on with the provider agreed to, and config.toml keeps its names. A yes on a card opened from the menu records the provider and makes the whole change of `models.set` (C4 J1, its clean-up included); on a card opened because of config.toml (C4 J3) it only records the provider. On such a card "Stay with …" does what picking that provider for dreams in the menu does (`models.set`), and Escape only closes the card: dreams go on waiting. On both kinds of card the second button names the provider last agreed to ("Stay with Gemini" or "Stay with Claude"). On a card opened from the menu, Escape or closing it means the same as that button. On the very first card a no means dreams off, as today.
- **P2** The card names provider and model, what a usual busy night costs on that model, and the most a night can cost: the nightly limit times the output price ($1.50 for 150,000 tokens on Sonnet, $3 on Opus; with two models, the dearer one's price). On a card for Claude it says: "Claude has no cheaper night rate, so a dream costs more there than on Gemini."
- **P3** It also says that dreams read all chats of all projects with this one model, whichever model held them.
- **P4** Changing the model within a provider asks for no new yes. The card's price lines are shown again with the new numbers.
- **P5** Prices are data with a date: Helium, Sonnet 5.6, Opus 5.6. A model without a price shows today's "doesn't know what that costs".
- **P6** The usual night is worked out from real nights on the same provider once there are some; before that, from that provider's golden run. Gemini's token counts are never shown at Claude's price.

## The requests

- **Q1** `flex` is asked only of a provider that sells it (C1 N3). On Claude every call is at the standard price from the start: no refused attempt, no waiting, and the note doesn't say that a cheaper rate was refused.
- **Q2** The reserve for a question (D6 B) is Claude's own free count plus the output limit. The count includes the answer format (step 0). If counting fails, C2 K2's estimate.
- **Q3** Output limits and thinking levels are the ones each question has today. `minimal` becomes `low`.
- **Q4** Answer formats go through C2 Q13. The limits taken out of a format (how many items, for one) are checked where the answer is read; an answer that breaks one is a bad answer, as today.
- **Q5** No cache marks: each question is asked once, and the provider's cache saved nothing in dreams (dreams design, costs).
- **Q6** Is the answer whole? The kind `answered` (C1 N9), not a word of Gemini's.

## When it goes wrong

- **X1** `declined`: the part counts as failed for the night, the note counts it, and nothing of it is asked again that night, not even in the shorter form (D4 RD6). What a declined or bad answer cost counts against the night's limit (D6 B4). Three declines in a row in one dream end the model steps for that night with one line in the note.
- **X2** `rateLimited`, `transient`: D6's waits. `quotaExhausted`: the model steps end for the night, and the note says whether the spend limit or the credit ran out. `authFailed` and `modelNotFound`: the same, as D6 B9.
- **X3** `malformedAnswer` is a bad answer.
- **X4** The arguing side on another provider than the dreams model (config.toml only): the card names both. Without a yes for the second one, the arguing side runs on the dreams model and the note says so, as D6 C8 today.

## The golden set

- **G1** The runner takes the model names, the Gemini key and, for Claude, our test sign-in (C6 R8). Claude's result is its own file, and its recorded answers are kept apart from Gemini's; CI replays both.
- **G2** The same chats, expected answers, traps and pass mark as for Gemini (D11 MT4). The grader stays the Gemini model it is, so that the two results compare.
- **G3** One live run on Sonnet: estimate $6 on Claude plus about $1.20 for the grader on Gemini (from Gemini's passing run of 29 Dec: 515,802 in and 333,132 out on Helium), limit $18, announced to Paril before it starts. The runner stops at its limit without a result.
- **G4** If Sonnet doesn't pass, dreams on Claude stay off in the menu, and Paril gets the result with options. Prompts are shared with Gemini, so none is changed for Claude alone without Paril's word.
- **G5** Dreams are offered on Claude only when the committed result passes with the current logic version. An old result turns the offer off again; for a user already on Claude, dreams pause with a line that says why.

## Must nots

- **DN1** No chat text goes to a provider the yes doesn't name, also after a switch in the middle of a dream.
- **DN2** No question is paid twice because of a switch, a restart or a decline.
- **DN3** The nightly limit holds across a switch: one limit a night, not one per provider.

## Acceptance checks

- **C8-A1** A full night on a stand-in for Claude gives the same memory changes as the same scripted answers on Gemini.
- **C8-A2** A switch at every step of a dream, both ways, with and without the yes.
- **C8-A3** Every dream format is accepted by a stand-in that knows Claude's schema rules.
- **C8-A4** The card's numbers for Sonnet and Opus, and for a model without a price.
- **C8-A5** With only a Claude key and a yes, a night runs from start to note.

## As built

- **P2, P5** The prices stand in `crates/dream/src/price.rs`; `dream.settings` carries them as `prices`, and the window works out its lines from them, for any nightly limit. With two models the card shows the dearer one's price, and none unless both are known. A line "Dreams use …" names the models the price line doesn't. The usual night is never shown dearer than the most a night can cost.
- **P6** "Some" real nights are three. The usual busy night is then the dearest of the last seven on that provider, at the price of the model the card is about. Nights are counted by dream, from the meter; one in which the provider answered nothing isn't counted.
- **Q1** For Claude's calls the note leaves out how many ran at the standard price, since all do.
- **Q2** Where a provider counts the format itself, it isn't set aside a second time.
- **X1** Three declines in a row end the night; an answer in between starts the count again. The count goes on across a restart of the steps but not of the daemon. The question that was declined counts as failed for tonight, as one with two bad answers does; that mark is on disk, so no restart asks it again.
- **X1, X2** The note has three new lines: "Your provider declined several questions in a row.", "Your account's spend limit was reached." and "Your account's credit is used up."
- **X4** The yes to the dreams model's provider is enough to dream. Without one to the arguing side's provider, the dreams model argues, the note says "One model argued both sides.", and the card still asks for the second provider. The Dreams page shows such a dream as any other.
- **G1** `golden -- --model claude-sonnet-5-6 --live --max-tokens <n>`, in a build with `test-support` and `test-seam`. The limit is in tokens, each counted at the dearest price of the run: 1,800,000 tokens are at most $18. Since 2 Jan 2027 `--max-dollars <n>` in its place counts every model at its own price, the grader on Gemini included. Claude's files are `golden/recording-claude` and `golden/results-claude`.
- **G5** `crates/daemon/build.rs` reads the model and the logic version from Claude's recording, and counts it only beside a committed result of the same run that passed. That opens dreams for the provider: `claude-opus-5-6` named in config.toml may dream too (M3). Without such a pair, or after a change of the logic, Claude isn't offered for dreams, and dreams that use it wait with the reason "not ready".
