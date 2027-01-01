# C8, dreams on Claude: test cases (written from the specs, before any code)

Test agent, 29 Dec 2026, changed 31 Dec 2026 after step 0. Source: `specs/c8-dreams-on-claude.md`, with D4, D5, D6, D10a CO and D11 where a case names them. Promises, tags, helpers and the stand-ins CL and GM are in `c1-tests.md`. The spec can still change with the fix of the Gemini dreams; the cases rest on the rules, not on the prompts' words.

**What must hold here.** Chat text goes only to a provider the user's yes names, no question is paid for twice, and one night has one limit, whatever is switched, cut off or restarted.

## Helpers for this file

- **NIGHT**: a scripted dream over three chats, one held on Gemini, one on Claude, one on both, each with MARK words. It asks 4 reading questions, 1 grouping, 2 debates of three roles and 1 promotion check: 12 questions, **Q-1** to **Q-12**. Both stand-ins can answer each with the same content.
- **YES(G)**, **YES(C)**, **YES(G,C)**: the stored yes and the providers it names.
- **MOVE(m)**: `models.set dreams` from a window; it takes HELIUM and SONNET only. With a yes for the provider it holds at once; without one it answers `needsYes`, changes nothing and opens the card.
- **BYFILE(m)**: the name m is written into config.toml by hand and svapna is restarted. OPUS can be set only this way.
- **SENTQ(n)**: which requests carried question n, to whom. **PAID(n)**: how many of them were answered.
- **SPENT**: the sum of the stand-ins' own token counts for the night. **LIMIT**: the nightly limit, 150,000 unless a case says otherwise.
- **NOASK**: no request with chat text to a provider the yes doesn't name, counts included. Checked at the end of every case.
- The build allows dreams on Claude unless a case says otherwise.

## Which model

**T-C8-01 A whole night on Claude**
- Promise 1. Covers C8-A1, M3. Do: NIGHT on GM with HELIUM, and on CL with SONNET, from the same home and with the same scripted content.
- Expect: the same memory changes, labels, marks and note, apart from names, tokens and price, and the hashes of what holds a name. On CL every question goes to SONNET, the arguing side too. ACCEPTED.
- Runs: [F].

**T-C8-02 Only a Claude key**
- Promise 1. Covers C8-A5, M2. Do: an empty home, KEY-C, some tasks, the card, a yes, a night, the note.
- Expect: the card asks for Claude; the night runs from start to note; NET-G is empty; a memory is stored and used in the next task.
- Runs: [F].

**T-C8-03 A chat never moves dreams**
- Promise 2. Covers M1. Do: with YES(G), switch three chats to OPUS, start new ones there, let `models.wake` follow, remove no key; one night. The same with YES(C) and chats on HELIUM.
- Expect: dreams stay on HELIUM in the first and SONNET in the second; no new card; the arguing side doesn't move either.
- Plant: an unset dream model follows `models.wake`.
- Runs: [F].

**T-C8-04 Which provider the first card asks for**
- Covers M2, P1. Rows: only KEY-G; only KEY-C; both; none, then KEY-C; KEY-C, and KEY-G is stored while the card is open; the card for Claude is open and KEY-C is removed.
- Expect: Gemini, Claude, Gemini; no card, then Claude; the open card keeps the provider it names, and a yes counts for that one only; a yes without its key is stored: the night ends with `authFailed` in its note (D6 B9), and the chats are read once the key is there. Nothing is sent before the answer.
- Runs: [F].

**T-C8-05 The arguing side on its own model**
- Covers M3, X4. Rows from config.toml: nothing; dream OPUS; skeptic OPUS; dream SONNET and skeptic HELIUM; dream HELIUM and skeptic SONNET; a skeptic name that isn't valid. Each with YES(G,C).
- Expect: SONNET and SONNET; OPUS and OPUS; SONNET and OPUS; the last two mixed as set, each role's text only at its own provider (Q49); the invalid one gives the warning and the dream model. The meter shows the roles apart.
- Runs: [F].

**T-C8-06 A Gemini user notices nothing**
- Promise 5. Covers M5, NN1 of C1. Do: NIGHT on a home from before the update with YES(G), on recorded answers.
- Expect: every request equals the recorded one, half-price field included; no card, no new question, the same note. The one new text is the sentence beside the menu's dreams line (T-C5-32).
- Runs: [F].

## The yes

**T-C8-07 Nothing leaves before the yes**
- Promise 2. Covers DN1, P1, Q2, J3 of C4. Setup: YES(G). Do, once after MOVE(SONNET) with the card left open and once after BYFILE(SONNET), without an answer: the night's timer; `/dream now`; a restart with an open dream; the retry an hour after an error; an open pause that ends; a dream started from the second window; a failed count.
- Expect: in both no request to CL, not even a count or an empty test. After MOVE everything goes on on HELIUM as if the card weren't there. After BYFILE dreams wait: `providerNotAgreed` for `/dream now`, `paused { provider }`, and no question to GM either, since the file names Claude.
- Plant: the free count is sent before the yes is checked.
- Runs: [C].

**T-C8-08 The answer counts for what the card showed**
- Promise 2. Covers P1, P4, DN1. Rows: (a) A's card, opened from the menu, shows Claude; B then picks HELIUM; then A presses yes; (b) the same with a skeptic on Gemini in config.toml from before; (c) the card came from BYFILE(SONNET) with skeptic OPUS, then yes; (d) A presses yes and B "Stay with Gemini" at the same moment, 200 times.
- Expect: (a) and (b): the yes records Claude, writes SONNET and takes the skeptic's name out, so nothing goes to Gemini. (c): it records Claude and nothing else: config.toml is the same bytes, and OPUS needs no yes of its own. (d): one answer wins whole, provider and names or neither, and both windows show it.
- Plant: the yes records the provider, and the names are written later or not at all.
- Runs: [F].

**T-C8-09 "Stay with …" changes nothing** (Q46)
- Promise 1. Covers P1, J1 and J3 of C4. Rows: from Gemini with YES(G) to SONNET, and from Claude with YES(C) to HELIUM; each with a dream under way, once with nothing in config.toml and once with `models.dream` and `models.dreamSkeptic` set by hand. Do: MOVE, then "Stay with …", Escape, or closing the card; a night; MOVE again, and yes. Then, with YES(G), BYFILE(SONNET) and a skeptic name by hand: Escape on the card, a night, and "Stay with Gemini". And a no on the very first card.
- Expect: the button names the provider dreams use now, "Stay with Gemini" or "Stay with Claude". After MOVE all three ways out do the same: dreams go on without a pause on the models of before, the hand-set names included; config.toml is byte for byte as it was; no byte went to the other provider. The second MOVE asks again, and only its yes changes anything (T-C4-43). The no on the first card turns dreams off, as today. On the card that config.toml caused, Escape only closes it: the file stays and dreams go on waiting. "Stay with Gemini" there does what `models.set dreams` to HELIUM does: HELIUM is written, the skeptic's name goes, and dreams go on on HELIUM without a new yes (Q65).
- Plant: Escape counts as "off", or "Stay with Gemini" writes the default model over the names set by hand.
- Runs: [C].

**T-C8-10 Another model of the same provider**
- Covers P4, M3, M4. Do: with YES(C), MOVE(OPUS); BYFILE(OPUS) in the middle of NIGHT; then MOVE(SONNET).
- Expect: MOVE(OPUS) answers `unknownModel` and changes nothing. After BYFILE no new yes and no waiting; the card's price lines are shown again with OPUS's numbers; the next question goes to OPUS, and after MOVE(SONNET) to SONNET. Stored answers are used and the night's limit is unchanged.
- Runs: [C].

## A switch in the middle

**T-C8-11 At every step, both ways, with the yes**
- Promises 1 and 4. Covers M4, C8-A2, DN2. Do: YES(G,C); MOVE at each of: before the first question, between any two, while a question runs, while a wait runs, between the roles of a debate, between a stored answer and its use, in the commit, after the note. From HELIUM to SONNET and back.
- Expect: the running question ends where it began; the next goes to the new model; PAID(n) is 1 for every question; stored answers are used; the memory changes equal those of T-C8-01; the commit and the note aren't disturbed.
- Plant: the key of a stored answer holds the model's name, so everything is asked again.
- Runs: [C].

**T-C8-12 At every step, without the yes**
- Promise 2. Covers C8-A2, DN1, P1, J3 of C4. Do: at each point of T-C8-11, with the yes naming only the old provider, both ways: MOVE and leave the card open for three questions, then yes, or "Stay with …"; and BYFILE, then yes, or the old name written back and a restart.
- Expect: NOASK. After MOVE the dream doesn't stop: the questions until the yes go to the old provider, the first one after it to the new. After BYFILE nothing goes to either provider until the yes or the old name is there; the card comes once. PAID is 1 for every question, except one that the restart cut, which T-C8-15 covers.
- Plant: the check sits at the start of a step, so the second of two reading parts goes out.
- Runs: [C].

**T-C8-13 A bad answer, then the switch**
- Promise 4. Covers M4, DN2, D4 CA2, D5 DB7. Do: HELIUM gives a bad answer to Q-2, MOVE(SONNET), the repeat; SONNET's answer is bad too. The same for a debate's role. Then a restart.
- Expect: the repeat goes to SONNET, there is no third try that night, and a restart doesn't begin the count anew. The third-night count goes on as if no switch had been.
- Runs: [C].

**T-C8-14 A debate that no longer fits**
- Promise 4. Covers M4, DN3, D5 DB5. Do: room for all three calls on HELIUM; after the advocate, MOVE(SONNET), whose counts are a third higher, so the validator no longer fits.
- Expect: no question goes out whose reserve doesn't fit; the candidate has no verdict and waits; the answers already stored are used the next night, not paid for again.
- Plant: the room is checked once per debate.
- Runs: [F].

**T-C8-15 Killed at every point**
- Promise 4. Covers DN2, D6 B5, C8-A2. Do: on SONNET, with a MOVE just before or just after, kill the daemon: before the reservation line, after it, after sending, in the middle of the answer, after the answer and before it is stored, after storing.
- Expect: only the question whose answer wasn't stored is asked again, once, and its first try counts in full against the limit. Every other PAID is 1. The restarted dream uses the model and the yes of now.
- Plant: a reservation without its end line counts as nothing.
- Runs: [C].

**T-C8-16 The key goes away**
- Promise 2. Covers X2, D6 B9. Do: remove KEY-C during a question on SONNET; let Claude reject it; let Claude answer 404 for the model; store the key again. YES(G,C) and KEY-G are there.
- Expect: the model steps end for the night, the note says that the key is missing or was rejected, or that Claude doesn't know the model; nothing goes to GM. With the key back, `/dream now` goes on at the first unanswered question.
- Runs: [F].

## One limit a night

**T-C8-17 The limit holds, whatever happens**
- Promise 4. Covers DN3, Q2, D6-A5. Do: 1,000 seeded nights from: question sizes, answers of any length up to their limit, MOVE both ways, BYFILE(OPUS), errors of every kind, answers without usage, kills, pauses, `/dream now`, a changed limit, the clock passing 22:00.
- Expect: for each night SPENT of both providers together is at most LIMIT, unless a provider reported more than was reserved, and then nothing further is sent. Reading and grouping together never take more than two thirds. A question sent at 21:59 and answered at 22:03 counts for the night it was sent in.
- Plant: the sum is kept per provider.
- Runs: [F].

**T-C8-18 What a question reserves on Claude**
- Promise 4. Covers Q2, K1 and K2 of C2 (Q51). Rows: the count works; 529 and a timeout; 401; 404; a count far too low; a question with an answer format; LIMIT 0; one token of room too few.
- Expect: Claude's own count plus the output limit, with nothing added for the answer format, since the count holds it; for the two errors the estimate of T-C2-40, which takes the format's bytes in full; for 401 and 404 the model steps end. After an answer that cost more than reserved, nothing further is sent that night. With LIMIT 0 there is no count and no question. A count costs nothing and writes no row.
- Runs: [F].

**T-C8-19 Tokens are counted once and in full**
- Promise 4. Covers DN3, X1, D6 B1 and B4, S6 of C2. Do: answers that report fresh, written and read tokens and thinking; a declined, a cut and a badly formed one.
- Expect: the night counts input (all three kinds) and output with thinking; the declined, cut and bad ones cost what was reported, and that counts against the night's limit. The menu's, the note's and the Dreams page's numbers are the same.
- Runs: [F].

## The requests

**T-C8-20 No half price on Claude, and no story about it**
- Promise 4. Covers Q1, D6 C3 to C6. Do: a night on SONNET; an answer whose first byte comes after 299 s and 301 s; MOVE to HELIUM; MOVE back.
- Expect: no half-price field and no refused first try; the wait of 15 minutes isn't used; each row says `standard`; the note doesn't say that a cheaper rate was refused. On HELIUM the half price is asked for again, and what Claude did doesn't count as "not offered".
- Runs: [F].

**T-C8-21 Each kind of question in Claude's form**
- Covers Q3, Q4, Q5, C8-A3. Do: every dream question there is, found by the list the code exports, sent to CL.
- Expect: ACCEPTED, with Claude's schema rules. The output limit is the question's own; `minimal` became `low`, the other levels stay; no cache mark, no tools, no notes setting, no reasoning of an earlier question.
- Runs: [F].

**T-C8-22 The rules taken out of a format**
- Promise 1. Covers Q4, X3. Do: answers with one entry more than allowed, a number over its limit, an id that wasn't given, a cut list, and `schema_enforcement_failed`; for each question kind.
- Expect: a bad answer as on Gemini: one repeat, then D4 RD6 or D5 DB7. Nothing of a bad answer is stored, no memory has too many entries.
- Plant: a list that is too long is cut to size and used.
- Runs: [U] and [F].

**T-C8-23 Is the answer whole?**
- Promise 1. Covers Q6. Rows: `end_turn`; `stop_sequence`; `max_tokens` with an answer that happens to be valid JSON; `tool_use`; an unknown end; a stream without its last event; the word `STOP` from CL.
- Expect: only the first two are whole. The others are bad answers and store nothing.
- Plant: valid JSON is taken as a whole answer.
- Runs: [F].

**T-C8-24 What a dream may read of a chat**
- Promise 2. Covers P3, DN1, AN3 of C3, D4 of C3. Setup: chats with reasoning, notes, a declined message, a declined half answer, left-out tool results, calls and results of both providers.
- Do: a night on SONNET and one on HELIUM.
- Expect: no CLTHINK, CLSIG, CLNOTE and no half answer in any question. "Now on Claude …" is nobody's words. The user's own messages are read as today; when Claude declines one, T-C8-25 follows, and nothing else of the chat is lost. The text for the same chat is the same for both models.
- Runs: [F].

## When it goes wrong

**T-C8-25 Claude declines a question** (Q45)
- Promise 4. Covers X1, DN2. Rows: Q-2, a reading part; the same part on the two nights after; Q-5, the grouping; the skeptic's role; half an answer, then the decline.
- Expect: PAID is 1: the same question isn't asked a second time that night, nor after a restart, nor after BYFILE(OPUS). The part is left out and the note counts it; other parts and chats go on. Without the skeptic there is no verdict, and the candidate waits. The chat isn't marked as read past the part before the third night. A MOVE to HELIUM lets the part be read there the next night.
- Plant: a decline counts as an ordinary bad answer and is asked again at once.
- Runs: [C].

**T-C8-26 Three declines in a row**
- Covers X1. Rows: three in a row; two, an answer, two; two, a restart, one; two on OPUS (BYFILE), MOVE(SONNET), one; two, a rate limit, one.
- Expect: in rows 1, 3, 4 and 5 the model steps end for the night with one line in the note, in row 2 they don't. The steps without a model still run. What wasn't asked is asked the next night and doesn't count as a failed night.
- Runs: [C].

**T-C8-27 Claude is busy, or the money is gone**
- Promise 4. Covers X2, D6 C7 and S7. Rows on FC: 429 with 20 s; 529 three times; 429 with 400 s; 529 with 400 s; the spend limit; no credit; a user's key press in the wait; MOVE in the wait.
- Expect: waits as D6 has them, one HTTP request per try; three in a row or a long wait end the run, which is tried again after an hour; the last two say in the note what ran out, "spend limit" or "credit", and end the model steps. After the wait, the yes, the pause and the limit are checked anew; MOVE in the wait sends the next try to the new model.
- Plant: after a wait the old request goes out without a look at the yes.
- Runs: [F].

**T-C8-28 The arguing side can't be reached, or has no yes**
- Promise 2. Covers X4, D6 C8. Rows, all from config.toml, with dream SONNET and skeptic HELIUM: YES(C) only; YES(G,C) without KEY-G; Gemini's quota used up in the second debate; and the mirror with dream HELIUM.
- Expect: the card names both models and providers. With YES(C) only, dreams don't wait. The skeptic's questions go to the dream model for the rest of the run, the note says so, and NOASK. The other way round, a dream model without a yes is never replaced by the skeptic's: dreams wait.
- Runs: [F].

## Card and price

**T-C8-29 The numbers on the card**
- Promise 4. Covers P2, P3, P4, P5, C8-A4 (Q48). Rows: SONNET with 150,000: $1.50; OPUS: $3; HELIUM as today; LIMIT 5,000,000, 0 and 1; `claude-fable-5-2` and a typed name without a price; dream SONNET with skeptic OPUS; LIMIT changed while the card is open.
- Expect: limit times the output price, and for a mixed pair the dearer one; for a model without a price today's sentence and no number, not $0. The card names provider and model, the usual night, the sentence that Claude has no cheaper night rate (on a card for Claude only), and, on every row, HELIUM's too, that dreams read all chats of all projects with this one model, whichever model held them. The prices' date stands with the data.
- Runs: [B].

**T-C8-30 What a usual night costs**
- Covers P6 (Q47). Rows: no night yet; one; ten on SONNET; ten on HELIUM and none on SONNET; nights without a question; one night at the limit; a night with a switch.
- Expect: from the golden run until there are real nights, then from those; nights without questions aren't counted as cheap ones; the number is never above the most a night can cost. Figures from another provider's tokens are marked as an estimate.
- Runs: [U].

## The golden set, and when Claude is offered

**T-C8-31 The runner with two providers**
- Promise 4. Covers G1, G2, G3, and R8 of C6, on stand-ins. Do: a replay of both recordings; a live run on CL; a changed byte in a request; no test sign-in for Claude, though KEY-C is stored; no Gemini key for the grader; the grader named as the dream model; the limit reached half way; an answer that breaks off; a result that fails.
- Expect: CI replays both without a network or a key; the live run on Claude writes only Claude's result and recordings, and Gemini's files are the same bytes; it goes out with the test sign-in and no key (T-C6-31), and without the sign-in or the grader's key it stops before anything is paid; the highest cost is said first at the standard price; before each call it checks the worst case, and books a broken answer at it, as T-C6-21; at the limit it ends without a result and replaces nothing. The grader is the same Gemini model, with the same ten test pairs first. Chats, expected answers and pass mark come from the same files.
- Plant: Claude's recorded answers overwrite Gemini's.
- Runs: [F].

**T-C8-32 No passing result, no dreams on Claude**
- Promise 2. Covers G4, G5. Rows for Claude's result: none; failed; passed with an older logic version; passed and current; Gemini's result only. For a new user, and for one with YES(C) whose build changes from "passed" to "older" in the middle of a dream.
- Expect: the menu offers Claude only in the fourth row. For the user already there: dreams pause with a line that says why, nothing goes to HELIUM, stored answers stay, and the yes stays; with the next passing build the dream goes on without a new card. `/dream now` says the same reason. A name typed in config.toml doesn't get around it.
- Plant: only the menu looks at the result, not the dream.
- Runs: [C].

**T-C8-33 The live run and a real night**
- Covers G3, C8-A5, R8 of C6, by hand. Do: the one paid run on Sonnet, with the test sign-in in the workspace `svapna`, announced first with its estimate worked out from Gemini's passing run and its limit of $18 (Q60); then one real night in the real app, watched by someone who didn't write the code.
- Expect: the result file, the cost under its limit, and the card, note and usage line that agree with Anthropic's own usage page.
- Runs: [R]. It is the only case here that costs money, and it is a step of the plan, not of the test suite.
