# Spec: the Usage page and daily limits (issues 62 and 135)

Read by: Neon 2 Jan v6, v9 and v10 (approved, with two small points), Fable 2 Jan v7 (ready for Paril once its 11 points are fixed, which they are). v11, 2 Jan 2027, is v10 with Neon's two small points, in L6 and PR3. This is v12, the same day, after the code: the status line and S29 to S34.

**Status:** a proposal, built as a draft while Paril is away; nothing of it is merged before Paril has answered questions 1, 5 and 6 (P1, P7, P9). Batch 6 of v3.

**Decided design (Paril):** [architecture.md](../architecture.md) "Model-agnostic" and N14; [wake-loop.md](../deep-dives/wake-loop.md) "Usage and quota"; [dreams.md](../deep-dives/dreams.md) Q13 (a), S12, S26. A limit is optional and set by the user per provider, as calls a day, tokens a day or both, whichever is hit first. svapna counts by itself. Dreams stay under 20% of it, with no reserved share. Everything works the same with Gemini and Claude (29 Dec).

**Amends:** P1.2 C2, C3 (also: an unknown key in `[daily_limits]` warns), U1 and U4; P1.4 L7; P1.5's list of stops a restart doesn't resume; P1.6 I4, I8 and S12; A2 X2; A3 F4; A4 C3; O5 K10 and V6; D5 DB5; D6 B6, B8, S4, S6, N3 and N5; D10a NO2; D10b RU3; C4 S5; C5 U1; EL5 (one more ending). With Paril's yes to P1, P7 and P9 it also changes lines of wake-loop.md and architecture.md ("resets when the provider's day resets", "when adding the provider") and of dreams.md (Q13's "provider's reset", and in section 4 that the steps without a model run on time); the first pull request updates them. **Builds on:** P1.2 U, P1.6 C13, D6 B, D10a, D10b, pol1 TB, C4 S5.

Items marked **[P1]** to **[P11]** depend on a question for Paril at the end and are written for the recommended answer.

## What this package delivers

- One page shows what svapna used: today, yesterday, this week and all time, for each provider and each job.
- On the same page the user can set a daily limit for each provider. It starts empty, and svapna never asks for one.
- svapna looks at the limit before every model call. When it is reached, the task stops, says why, and keeps its work.
- A dream uses at most a fifth of the limit.

"Limit" is the word a user sees. "Quota" stays the word for what the provider itself allows.

## What counts (W)

- **W1 The source** is the meter that exists: one row per model call, and the totals per local day and role. No new file, and no change to either format. A call is filed under the day of the time zone the PC had then. Only a rebuild of the totals (P1.2 U3) after a change of zone files it anew.
- **W2 A call** is one row of the meter, whatever its number of retries (`attempts`). A request that is made anew with its own row is a call of its own: a re-ask, a repeat without what Claude refused (C3 R3), a request after a change of model (C4 S3), and each request of a dream, which doesn't retry inside a call (D6 C7). What has no row doesn't count, such as a dream's request that never left the PC. A chat's call whose five attempts all failed to connect has one row today, and stays one call.
- **W3 Tokens** are input plus output, thinking included. Input includes what came from or went to the provider's cache, for both providers (Claude C2 S6). **[P2]**
- **W4 The day** is the calendar day of this PC, for both providers, as the totals have it today. It starts over at local midnight. **[P1]**
- **W5 Every role counts:** the agent (setup runs and plans included), Auto's two checks, the check at a task's end, both dream roles, and the summaries of long chats that batch 5 adds (`summary`). A role added later counts without a change here.
- **W6 Calls without counts.** A call that was cut off may have no token counts. It counts as one call, with the tokens that are known, and the rest as 0. That holds for the dreams' share too; the night's own cap keeps its stricter rule (D6 B4). The page says how many such calls there were.
- **W7 What doesn't count.** Counting tokens (`countTokens`) isn't a model call. Nor is use by other programs or PCs with the same key; the page says so.
- **W8 A call counts for the day on which it ends,** as its meter row does.

## The limit (L)

- **L1 Keys.** A table of its own in `config.toml`, `[daily_limits]`, all keys optional:

  | Key | Values | Unset |
  |---|---|---|
  | `gemini_calls`, `claude_calls` | 1 to 1,000,000 | no limit |
  | `gemini_tokens`, `claude_tokens` | 1 to 10,000,000,000 | no limit |

- **L2 The check.** Before each model call, svapna asks whether the provider of that call has room. There is none when today's calls, with those under way, have reached its limit of calls, or when today's tokens have reached its limit of tokens. With no limit set for that provider, nothing is read and the call goes ahead. A provider that can have no limit, such as batch 8's models on this PC, always has room, and L10 to L12 don't touch it.
- **L3 Calls under way count.** From the check until its meter row is written, a call holds a place and counts as one call. So any number of chats at the same time never make more calls than the limit. A place belongs to one provider: a change of model ends the call, and the next one asks for its own. The caller keeps it until the call is over, also when the call is cancelled: after a Stop, a dropped check of a judge or a change of model, the place waits for the row that is still written. A place ends in one of three ways:
  1. The call's meter row is written. It replaces the place in one step, so a call never counts twice or not at all.
  2. The caller hands it back. That is allowed only where the rules write no row: no key, too long, stopped before sending, or a dream's request that D6 C9 gives no row.
  3. The caller itself is gone without either, as in a panic. Before the sender has marked it as sent, it is given back. After that it counts as one call of the day on which it was dropped, with unknown tokens, in memory until the daemon ends.
- **L4 Tokens can go over.** What a call costs is known when it ends. A call that was let through finishes, so a token limit can be passed by the calls under way at that moment: at most one for each running chat, whether it is the agent's, a judge's, a check's or a summary's, and one for a dream. An answer is never cut off for a limit, and the page says so (G6a). **[P11]**
- **L5 Where.** The check stands before every call, also each repeat that W2 counts:
  1. the agent's: a task's calls, re-asks, the plan on a check's card (`showPlan`, O3 E5), and a setup run's calls;
  2. Auto's first check and its strong check, and the re-ask of each;
  3. the check at a task's end, and its re-ask (O5 K10);
  4. a dream's, both roles (D);
  5. the summary of a long chat, once batch 5 has added it.

  It comes before anything about the call leaves the PC, `countTokens` included. Retries inside one call aren't checked again.
- **L6 One function.** `Store` answers the check: it is given the provider and answers with a place for one call, or with why there is none. Every caller in L5 takes its place before it writes anything about the call. It can also be asked for a place only if one more call would still be free after it (R7a), or to look without taking a place (D4, PR3). Each is answered in one step, so two chats can't both get the last one. A place comes together with its pass, as two separate values, and neither can be copied. The provider's call takes the pass and uses it up, and marks the place as sent, and `countTokens` takes the answer of a look, so a call without a pass, or a second call with the same one, doesn't compile. When the provider's call is cancelled, only the pass goes; the place stays with the caller, and writing the row uses it up. Only this function makes a place, and a helper for tests; a source check fails when the helper is named outside tests. The judges get the function as a handle, as they get the meter.
- **L7 Cheap.** The check reads the totals kept in memory, copies no history and writes nothing.
- **L8 At once.** A limit saved on the page holds from the next check on, in every chat, with no restart. The whole table as it was read and written then holds, also a field the user typed into the file meanwhile, so the page and the file never differ. If the file can't be written, the old limits stay and the page says so. Without a save, a limit typed into the file by hand holds from the next start, as every setting there.
- **L9 Lower than today's use** is allowed. The next call then stops.
- **L10 Damaged value.** A limit in the file that isn't valid (wrong type, out of range) stops every call to that provider until it is set or cleared on the page. It never counts as "no limit". When `daily_limits` itself isn't a table, both providers are stopped, nothing can be saved, and the page says in place of its fields: "`daily_limits` in config.toml can't be read. Correct it in the file and start svapna again." The usual warning names the key. A key in this table that svapna doesn't know, such as `gemini_call`, sets no limit and is kept in the file, but the usual warning names it, so a typing mistake isn't silent.
- **L11 Unreadable file.** When the whole `config.toml` can't be read at the start, svapna can't know whether a limit was set. So it makes no Gemini or Claude calls until the file is corrected and svapna is started again, as for a damaged table (L10). The notice under the status line adds: "svapna can't read config.toml, so it can't tell whether you set a daily limit, and makes no Gemini or Claude calls. Correct the file and start svapna again." The page says the same in place of its fields, and `usage.setLimits` is refused until that start. A file that doesn't exist isn't unreadable: it means no limit. Every other setting falls back to its default, as today. **[P6]**
- **L12 Unreadable meter.** With a limit set for a provider and a meter that can't be read, there is no call to that provider. It is read again at most once in 5 seconds, whoever asks, so calls are possible again without a new start once it can. A row that couldn't be written counts in memory for its day, with its tokens, until the daemon ends. Such calls are kept beside the totals, and a rebuild of the totals doesn't touch them. A crash can lose the calls under way from the count (P1.5 repairs the agent's own once its answer had begun).
- **L13 The clock.** When the PC's clock or time zone changes, "today" is the day it shows now, with what the totals hold for that day. So a clock that is set forward a day starts a new count.
- **L14 The agent can't lift it.** `config.toml` and the meter lie in svapna's own folder. File tools can't read there, and every write there, and every command that names it, asks the user, in Auto too, whatever rules there are (P2.1's always-ask set).

## When the limit is reached (R)

- **R1 The agent's call.** No request is sent, no message starts, and no meter row is written. The task stops with one of two new reasons: `dailyLimit` when the limit is reached, `limitUnreadable` for L10, L11 and L12. It stays open with no outcome label, and its finished steps and its private copy stay as they are. A queued message goes back to the message box, as at any stop before a call (P1.6 C13). Calls of tools already answered keep their answers. The plan on a check's card is the exception: no plan is asked for, the card comes without one, and the run ends `waiting` as after any failed plan call (O3 E5).
- **R2 The words.**
  - Calls: "You've reached your limit of 500 Gemini calls for today. Finished steps are kept. The count starts over at midnight." (With a limit of 1: "1 Gemini call".)
  - Tokens: "You've reached your limit of 2,000,000 Gemini tokens for today. Finished steps are kept. The count starts over at midnight." When both are reached, calls are named.
  - L10: "svapna can't read your daily limit for Gemini in config.toml, so it makes no Gemini calls. Set the limit again or clear it." When `daily_limits` isn't a table: "svapna can't read your daily limits in config.toml, so it makes no Gemini or Claude calls. Correct them in the file and start svapna again." L11 has its own words, those of the notice.
  - L12: "svapna can't read what it used today, so it can't keep your daily limit for Gemini. Finished steps are kept."
- **R3 The button.** On the chat's newest stop of this kind stands "Change daily limit", which opens the Usage page with the focus in the field that ran out, at the provider that has no room for this chat now. When both of its fields ran out or are damaged, that is the calls field. Where the page shows words in place of the fields (L10, L11) or of the numbers (L12), the focus goes to the words. Once there is room again (a new day, a higher limit, none), or the chat is on a model whose provider has room, "Continue" stands there instead, and the line turns muted as other solved stops do: "Stopped at your limit of 500 Gemini calls. Finished steps are kept. You can go on now." For `limitUnreadable`: "Stopped because svapna couldn't read your daily limit for Gemini. Finished steps are kept. You can go on now." The button sends `chat.resume`, and the task goes on from its finished steps with C4 S5's neutral note ("The previous run stopped. …"), once however often it is pressed (pol1 TN1). pol1 TB2 and TB4 to TB7 hold for both. A resume without room is accepted and stops again with the same words. After L11, or L10's damaged table, "Continue" comes only once the file is corrected and svapna was started again, or when the chat is on a model that can have no limit (L2).
- **R4 Nothing goes on by itself.** Not at midnight, not after a higher limit, not after a restart of the daemon. svapna never changes the model for it (C4 SN1).
- **R5 A new message** in a stopped chat is stored, the same task goes on, and the check stands before its first call as always.
- **R6 Auto's checks.** Both reasons are outage causes, treated as `quotaExhausted` is (A3 F4): the action is judged as in Ask, where the user's own allow rules run. The card says: "The judge couldn't run (your limit for Claude is used up for today), so svapna asks, as it would in Ask mode." For `limitUnreadable`: "(svapna can't read your daily limit for Claude)".
- **R7 The check at a task's end.** `couldNotRun` with the cause `dailyLimit` or `limitUnreadable`, in place of K10's `quotaExhausted` and `transient`; the rest of K10 stands. The task commits, and its changes wait for the user's yes (O6).
- **R7a The summary of a long chat** (batch 5) takes its place before its `summaryStarted` is written, so a refusal uses up none of its tries (SU8). When the chat no longer fits without it, it may use the day's last call: the summary is kept, and the task goes on from it after "Continue". Without room the task then stops as at the agent's own call. When the next step still fits, the summary gets a place only if one more call is still free after it, and is skipped otherwise. So it never takes the day's last call itself, whatever other chats do at that moment. They may still take that last call for their own work. A token limit keeps nothing back, since no one knows beforehand what a call costs.
- **R8 A setup run** can't be continued (O7 H4). Its stop says "You've reached your limit of 500 Gemini calls for today. Run the setup again once the count has started over, or change the limit." For tokens it names them instead, and for `limitUnreadable` it has R2's text without the kept steps. It has "Change daily limit" and never "Continue".

## Dreams (D)

- **D1 The share.** For each field that is set for the provider of a request, what dreams used today at that provider plus this request must fit in a fifth of the limit, rounded down. A request counts as one call, and as the tokens D6 B2 reserves for it.
- **D2 The last tenth is the user's** (S12). For each field that is set, what everything used today at that provider, calls under way included, plus this request must also fit in nine tenths of the limit, rounded down.
- **D3 The night's cap** (D6 O1) holds as well. The smallest of the three counts. D6 B6's two thirds for reading are taken of the smaller of the cap and the tokens left in the share, and of the calls left in it, both rounded down, so a small limit still leaves a third for debates. A debate needs three calls, so with a limit of calls below 35 it has room only when reading leaves calls over. They are worked out when the run begins, again after a wait for midnight, and when a limit changes. Each time they are taken of what is left at that moment; what was read before doesn't count against them. D5 DB5's "room for all three calls" looks at D1 and D2 too, calls and tokens. All three are looked for at the dream model's provider, also when the skeptic is at the other one, since the skeptic can fall back on it (D5a). When the skeptic's own provider has no room for its one call, D5a applies. This is a look and holds no places. When the second or third call is refused after all, because you used more meanwhile or midnight fell between, the debate stops there. Answers already given are kept and never paid for twice (D5 DB6), and it goes on when there is room, after midnight or on a later night.
- **D4 Two steps.** Before `countTokens`, svapna only looks, against D1 and D2: is there room for one more call and for any token at all. It takes no place, so none is held while the count is under way. After it, D1 and D2 are checked in full with the reserved tokens, and the place is taken in the same step.
- **D5 No room** (Q13 (a)). When D1 or D2 refuses a request, or already before a run begins when D4's first step finds no room (with a limit of 500 calls, from 450 on):
  - The run **waits for local midnight**, once. `dream.status` says `waiting` or `paused` with the new reason `dailyLimit`, and D6 S6's timer is set for midnight. It is worked out again when a limit changes.
  - The model steps **end** as in D6 B7 instead, but for the daily limit and not for the budget (D5e), when D1 refuses and this run has sent a request today, or when the run has waited for a midnight already. That is kept in memory, so a restart costs at most one more wait. They also end at once when the request wouldn't fit on an empty day either (D8).
  - So a dream that did its share stops for the night, and one that found the day used up gets one more try. The PC isn't kept awake for this wait. A run that misses midnight for that is made up as any missed night.
  - A missed night that is made up by day and waits for midnight is still one run. At 22:00 no second one starts: the waiting run becomes the run of the new night, as D6 S1 counts it. **[P9]**
- **D5a The skeptic.** When only the skeptic's provider has no room or a limit that can't be read, the skeptic runs on the dream model (S26), and the note says so.
- **D5b `limitUnreadable`** at the dream model's provider ends the model steps at once; midnight wouldn't help.
- **D5c `/dream now`** answers `dailyLimit` when the dream model's provider has no room for one call or any token under D1 or D2, and `limitUnreadable` for L10, L11 and L12. Both come right before `capUsed` in D6 N3's order, but after L11 `limitUnreadable` comes first of all, since the yes to dreams can't be read either and a consent card couldn't be saved. The words: "Today's Gemini limit leaves no room for a dream. It can run after midnight." and "svapna can't read your daily limit for Gemini." Both have "Change daily limit". A dream that waits is shown with the first.
- **D5d The note** has one line for what was left undone: "Dreams reached their share of your daily limit for Gemini." (the share), "Your daily limit for Gemini was nearly used up." (D2), "svapna couldn't read your daily limit for Gemini." Each leads to the Usage page.
- **D5e What `/dream now` remembers.** An end for the daily limit never counts as `capUsed`, so a higher limit lets `/dream now` go on the same night. svapna remembers in memory that this provider had no room for the next request, and whether the limit is too small or its share is used up. Until the limit changes, midnight comes or the daemon ends, `/dream now` answers `limitTooSmall` or `dailyLimit` from it, and sends nothing, not even a count.
- **D6 Nothing is reserved.** A dream that got no room is skipped, and the note says why. Nobody's call is held back for a dream.
- **D7 The day and the night.** Room is looked up for the day on which a request is sent, the cap for the night. What the request used is filed under the day on which it ends (W8). So a night can use its share of two days, and never more than its cap.
- **D8 A very small limit** can leave no room for one request, even on an empty day. Then no dream calls a model at that provider, and the steps without a model still run. The note and `/dream now` say: "Your daily limit for Gemini is too small for a dream." (`limitTooSmall`), before `dailyLimit` when both hold. When a fifth of a field is 0, that is known at once; otherwise once a first request has been measured (D5e), and then a second sentence names the size: "A dream needs room for about 41,000 tokens, and a fifth of your Gemini limit is 20,000." Once a run has sent a request, its note and the next `/dream now` say that the share was reached (`dailyLimit`).
- **D9 Trial nights** (D6 T) use a key of their own, and their rows are in the same meter. They count, and the limit holds for them.

## The page (G)

- **G1 Ways in.** Today's numbers in the status line become a button that begins with the word "Usage" and never shrinks below it. Its accessible name is "Usage today: …" with all numbers. "Usage" joins the actions of the palette, and is the way in when the line has no numbers yet. "Change daily limit" on a stop (R3) and in a dream's words (D5). **Way out:** Back at the top left, and Esc.
- **G2 The period** is a choice of four: Today, Yesterday, This week, All time. It opens on Today. This week is Monday to today: "Since Monday, 28 Dec". All time names its first day: "Since 6 Dec 2026". The choice looks and works as Memory's Formatted / As written switch: a named group of buttons with `aria-pressed`, each a Tab stop, with its outline in high contrast.
- **G3 Providers.** A section for each provider that has a key, has ever been used, or has a limit. Gemini comes first. Batch 8's "On this PC" comes last, as a section without "Daily limit". With none of them: "Nothing used yet."
- **G4 The table** of a provider: a row for each job with at least one call in that period, and a total. Columns: Calls, Input tokens, From cache, Output tokens, and "Written to cache" when a row of that period reports it. Jobs: "Chats", "Summaries of long chats", "Auto mode's checks", "Check at a task's end", "Dreams". The plan on a check's card and setup runs are in "Chats". A role this build doesn't know stands under its own name. No row at all in the period: "Nothing used."
- **G5 Numbers** are written out with separators (1,284,332). Calls without counts are named under the table: "3 calls without counts". The table is the sum of the meter's rows. When Today's count is higher for a call that ended without a row, the line says so too: "1 call not recorded".
- **G6 The limit** stands under the provider's table, whatever the period: "Daily limit", with the fields "Calls a day" and "Tokens a day", both empty at first with the placeholder "No limit". Under each field stands today's use: "212 used today", and with a saved limit "212 of 500 used today". It is measured against the saved limit, never a typed one. For tokens it is the sum W3 counts. This use is the check's own count, here and in the status line, so it always agrees with a stop: calls under way and calls that only memory knows are in it.
- **G6a Said once,** after the last provider: "Limits start over at midnight on this PC. Dreams use at most a fifth of each limit. A call that has begun is always finished, so tokens can end above it. Tokens are input plus output, and input includes what came from the cache."
- **G7 Saving.** The bottom bar is the one of the Settings page: "Save limits" (also Ctrl+S), "Unsaved changes", "Saved.", and "Discard changes" at the far end. Saving writes the fields the user changed, all in one write, and leaves the others as they are in the file. It is off while nothing was changed. An empty field means no limit. Digits are accepted, also in groups with commas or spaces (1,000,000 or 10,00,000: three digits in the last group, two or three in the middle ones, one to three in the first, one kind of separator). Anything else, or a number out of range, shows its message at the field: "Enter a whole number from 1 to 1,000,000, or leave it empty." For tokens it names 10,000,000,000. "1,5" is refused. A press of Save with such a field sends nothing and moves the focus to the first one. When the file can't be written, an error stands above the button: "svapna couldn't write config.toml, so the old limits still hold." When the file was damaged while svapna ran: "svapna can't read config.toml any more, so nothing was saved. Correct the file first."
- **G8 Already over.** When a typed limit is at or below today's use, the page says under the field, before saving: "Today's use has reached this already, so svapna stops at the next call." Saving is allowed.
- **G9 Unsaved numbers** stay when the page is left and are there again on return, until the window closes. "Unsaved changes" then says that they don't hold.
- **G10 A note at the end:** "This counts what svapna uses on this PC. Other apps with the same key aren't in it."
- **G11 It stays current.** While the page is open, its numbers follow the meter, at most once a second, and a typed number is never touched. At midnight, Today starts over.
- **G12 No money.** The page shows no price, since prices change.
- **G13 What can't be read.** A damaged limit shows its field empty, with the placeholder "Can't be read", and "This limit in config.toml can't be read, so svapna makes no Gemini calls." and a button "Clear it". It stays damaged until a number is saved there or "Clear it" is pressed and saved, whatever else is saved. With an unreadable meter the tables give way to "svapna can't read its usage records."; the fields still work.
- **G14 Offline.** While the daemon is away, the last numbers stay, and Save is off.
- **G15 Narrow.** When the table doesn't fit the column with every number on one line, it changes its form: the total first, as named pairs, and the jobs under a fold "By job", closed at first. The width of the column decides, in the unit of the text. A number never breaks.
- **G16 For a screen reader.** Each table is named after its provider, and the two fields are a group ("Gemini daily limit"). Today's use and the messages are tied to their field. G8's line is announced politely. "Clear it" is called "Clear Claude's token limit" and isn't part of the error's text.

**The status line.** With a limit set, its provider's part begins with it: "Gemini 212 of 500 calls", and after the calls "1.1M of 2M tokens". The rest stays as it is today. What is used is rounded down, and the limit has as many digits as it takes to tell them apart, so it never looks full before it is. A limit that can't be read shows as "Gemini limit can't be read", and an unreadable meter as "Gemini usage can't be read". **[P4]** Nothing pops up before a limit is reached. On a narrow line C5 U1's rule holds: what doesn't fit moves to the tooltip, piece by piece and whole, so no number is ever cut; the word "Usage" always stays. Batch 5's "Chat 68% full" stands beside it.

**The page in five lines.** Way in: one click on the status line. Way out: Back or Esc. Main job: read today's numbers, no click after opening; set a limit: type, Save. Unsaved input: kept (G9). Worst case: below.

**Worst cases.** 720x480 with text at 200%; both providers with all five jobs, ten-digit tokens and Claude's extra column; a limit of 10,000,000,000; the message of G7 and G8 on all four fields at once; a stop line with its button. Also 1400 px wide with text at 200%, and the status line with the sidebar button, a waiting chat and both providers. Nothing scrolls sideways. Back, the period choice and Save stay in view or one scroll away, and the bottom bar is never covered.

## Protocol (PR)

- **PR1** `usage.get {}` answers `{ day, since?, config, providers: [{ provider, hasKey, room, limits, periods? }] }`, with one entry for each provider this build meters. `limits` is absent for one that can have no limit. `periods` is `{ today, yesterday, week, allTime }`, each a list of `{ role, calls, inputTokens, cachedInputTokens, cacheWriteTokens?, outputTokens, unknownCalls }`, one for each role as the meter names it; the page puts roles together into jobs. It is absent when the meter can't be read. Each provider also has `used: { calls, tokens }`, the check's own count for today, and `notRecorded`, the calls that ended without a row; both are absent when the meter can't be read. `limits` is `{ calls?, tokens?, damaged: ("calls" | "tokens")[] }`. `since` is absent when nothing was ever used. `config` is `ok`, `unreadable` (L11) or `limitsNotATable` (L10), so the page knows which words to show in place of the fields.
- **PR2** `usage.setLimits { changes: [{ provider, unit: "calls" | "tokens", value: number | null }] }` sets or clears just these, with one write of the file, and answers `{}`. It reads the file anew before it writes. When that fails, or `daily_limits` is no table by then, it refuses and writes nothing. It also refuses an empty list, an unknown provider or one without limits, the same field twice and a number out of range, and then writes nothing. It is refused for a caller inside an agent's job, as `dream.setSettings` is (D10a SM1), so the agent can't lift a limit.
- **PR3** `usage.totals` gains, per provider, `limits`, `used` and `room`: `open`, `reached` or `unreadable`. That is the check's own answer, calls under way included. `used` is absent when the meter can't be read, as in PR1. It is sent whenever `used`, `room` or `limits` changes, so also when a place is taken or ends, at most once a second and with a last one at the end of a burst, and, as today, at local midnight, so "Continue" and an empty Today come without a call. The timer for that waits an hour at most, so a changed clock or a sleep doesn't delay it longer. While a meter can't be read, the daemon tries it again every 5 seconds by itself, so "Continue" comes without a press. It does so only while a window is connected and that provider has a limit. Without a limit, the open Usage page asks `usage.get` every 5 seconds until the meter can be read. It lists a provider that has a limit but no call yet.
- **PR4** Two new values, `dailyLimit` and `limitUnreadable`, join: the stop reasons (the stored error also has `limit: { provider, unit?, amount? }`), the judge's causes, the causes of the check at a task's end, why `/dream now` is refused, and what a night left undone, where `dailyShare` and `limitTooSmall` join too; the latter also refuses `/dream now`, and carries `{ needed, share }` once a request was measured. Why a dream waits gains `dailyLimit`. `chat.resume` accepts both stops.
- **PR5** Both methods join the app relay's allow-list. The protocol version is the next free number.
- **PR6** One diagnostics line for each stop by a limit: provider, unit, limit, used, role. Never any text.

## Must nots

- Never make a call to a provider whose limit is reached, from any place.
- Never treat a damaged limit as no limit.
- Never cut off an answer, lose a finished step or close a task because of a limit.
- Never switch the model or go on by itself.
- Never let an agent's file write, or a command that names svapna's folder, change a limit without the user's yes.
- Never ask the user to set a limit.
- Never write the real limit from a test or a trial night.

## Acceptance checks

- **A1** With each provider: a limit of 3 calls lets three through and stops the fourth, with R2's words, no request and no meter row. The same script with the providers swapped gives the same result but for the name.
- **A2** A token limit: the call that crosses it finishes, the next one isn't sent.
- **A3** Ten chats at once against a limit of 5 calls: five requests, whatever the order.
- **A4** Both fields set: whichever comes first stops.
- **A5** Midnight: a stopped chat shows "Continue" and doesn't go on by itself. A call under way at midnight counts for the new day.
- **A6** Each of L5's places, with the limit reached just before it, sends nothing.
- **A7** A limit at the strong check, at the re-ask, and between a tool turn and the next call: the finished steps and the private copy are unchanged, and the task goes on after "Continue".
- **A8** Saving a limit during a run stops it at its next call, with no restart. A failed write changes nothing.
- **A9** Damaged values of every kind stop that provider only. An unreadable file stops both and shows L11's notice. An unknown key in the table warns.
- **A10** Dreams: the share, the nine tenths and the cap each bind alone; a day used up waits for midnight once; a share used up ends the night; the skeptic's provider without room; a limit of 4 calls gives a dream none; after an end for the limit, `/dream now` sends nothing until the limit changes.
- **A11** The table's numbers equal the sum of the meter's rows for each period, job and provider, over a year of made-up rows in one time zone, with a change to daylight saving and a week that spans the new year.
- **A12** Without a limit and with a readable `config.toml`, requests and records are as in a stored sample from before this package, no file is read for the check, and nothing is waited for.
- **A13** The worst cases in a real browser. The end-of-task look gains one ending: stopped by a limit.
- **A14** Saving one field leaves a limit typed into the file meanwhile, and a damaged one, as they are.
- **A15** With a limit of 1 call: a call that panics after its first attempt began blocks the second one; one that panics before frees it. A failed write of a row still counts that day and not the next.
- **A16** A summary that finds no room leaves no `summaryStarted`. With one call left, a summary made ahead of need is skipped, and one that is needed is made.

## Order of work

1. The limit: config, the check, the agent's stop, the judges, the protocol. 2. Dreams. 3. The page, the status line and the stop's button.
One pull request with all three, so nobody meets a limit before the page is there, and no dream ever runs by a limit without its fifth (S29). Batch 5 adds its summary step at the top of the same loop and a table of its own in `config.toml`; whichever comes second takes L6's function for the summary's call.

## Pictures

Kept with the plan, outside this repository, drawn with the app's own styles and made-up numbers: 1 a normal day, 2 the same in dark, 3 the smallest window with text at 200%, 4 that page in full with every message, 5 the largest numbers, 6 wide with text at 200%, 7 and 8 the stop in a chat, 9 empty and unreadable states.

## Questions for Paril

- **P1 When does "today" start over?** You decided in November that the limit resets when the provider's day resets. Gemini's day ends at midnight Pacific time, which is 1:30 PM in India in winter and 12:30 PM in summer. Claude has no day: its limits are per minute, and its spending cap is per month.
  - (a) Midnight on this PC, for both.
  - (b) Midnight Pacific for Gemini, midnight on this PC for Claude.
  - **Rec: (a).** One "today" for both providers, the one the status line shows already. The catch: a limit set to match Google's own daily quota won't line up with it. Google may refuse in the morning though svapna shows room, and svapna may stop you in the evening though Google's count has started over. This changes your line. Neon and Fable say (a).
- **P2 Do tokens from the cache count towards a token limit?** In a long chat about 95% of the input comes from the provider's cache. On Gemini Helium, Opus 5.6 and Sonnet 5.6 such a token costs a twentieth of a fresh one. So on average a long chat's input costs about a tenth of what the same number of fresh tokens would.
  - (a) Yes, all tokens count the same. A chat of 300,000 tokens that takes 20 steps counts as 6,000,000 tokens, so it reaches the limit long before it costs much.
  - (b) Only input that wasn't cached, and output. That is closer to the cost, but isn't the number the page shows first.
  - **Rec: (a).** It is the number you see on the page and the one dreams count already. Set the limit higher for it, or use a limit of calls. Neon and Fable say (a).
- **P4 Should svapna show that a limit is getting close?**
  - (a) The status line shows "212 of 500 calls" once a limit is set. No pop-up.
  - (b) Also a notice at 80%.
  - (c) Nothing until it stops.
  - **Rec: (a).** Always there and never in the way. Neon and Fable say (a).
- **P6 What if config.toml is broken and svapna can't read it?** One typing mistake made by hand anywhere in the file is enough. svapna notices it at its next start, and then can't know whether you had set a limit. (No file at all simply means no limit.)
  - (a) Go on without any limit, and say so in the notice. Auto, Accept edits and several chats at once then run with no limit at all until somebody reads the notice. Only dreams are off.
  - (b) Make no Gemini or Claude calls until the file is corrected and svapna is started again, and say so. That also stops people who never set a limit.
  - (c) Stop only if the text of the broken file mentions a daily limit. That spares people without one, but is a guess and a second path to maintain.
  - **Rec: (b).** The mistake is noticed right after it was made, so the stop is cheap. A limit that quietly stops holding is worse. Neon and Fable say (b); my first draft said (a).
- **P7 Where is the limit set?** You decided that the user sets it when adding the provider.
  - (a) Only on the Usage page.
  - (b) Also as two optional fields on the card where the key is added.
  - **Rec: (a).** The card stays one field. You can't judge a good number before you have used the provider, and the page shows your use beside it. This changes your line. Neon and Fable say (a).
- **P9 What does a dream do when the day's limit is used up already?** You decided that it waits for the next day's count. dreams.md says in another place that the steps without a model (scores, ageing, the morning note) run on time and only the rest waits.
  - (a) The whole dream waits for midnight, once. At the start of a night that is two hours at most. On a PC that sleeps before midnight, the whole dream and its note move to the next morning.
  - (b) The steps without a model run on time, and the model steps follow after midnight.
  - **Rec: (a).** One run in one piece is simpler, and nothing is lost. Fable says (a).
- **P11 May a token limit be passed by the calls already under way?** svapna knows what a call costs only when it ends. With ten chats at once and a limit of 2,000,000, the day can end near 5,000,000.
  - (a) Yes. A limit of calls is exact for those who need that.
  - (b) No. Before each call svapna counts it and stops if it might not fit, as dreams do. That adds a short wait before every call and stops you earlier.
  - **Rec: (a).** With one or two chats the excess is small, and the wait would come with every call. Fable says (a).

P3, P5, P8, P10 and P12 of the earlier drafts are now S12, S13, S17, S18 and S29 below.

## Settled while writing, open to Paril's veto

Fable confirmed or added each of these.

- **S1** A call counts once, whatever its retries (W2).
- **S3** A limit that can't be read stops that provider instead of lifting the limit (L10), as D6 O2 does for dreams. So does a meter that can't be read (L12).
- **S4** Tokens that no provider reported count as 0 (W6). After a crash, the calls that were under way, at most one for each chat and one for a dream, are missing from today's count (L12). The page names the calls without counts.
- **S6** The judges say `dailyLimit`, not `quotaExhausted` (R6, R7), so nobody looks at the provider's console for a limit they set themselves.
- **S7** This week starts on Monday (G2).
- **S8** When both limits are reached, the stop names calls (R2).
- **S9** The agent can't change a limit without your yes (L14, PR2).
- **S10** Reading gets two thirds of the smaller of the cap and the share (D3).
- **S12** The page shows all four periods: today, yesterday, this week and all time (G2). Your issue names yesterday, the batch plan today. The fourth costs nothing.
- **S13** A task that stopped at the limit waits for "Continue" and doesn't go on by itself at midnight (R4). Nothing spends money while you sleep that you didn't start.
- **S14** A summary made ahead of need doesn't take the day's last call; one the chat can't go on without may (R7a).
- **S15** An unknown key in `[daily_limits]` warns (L10). Elsewhere in the file it stays silent, as today.
- **S16** The three calls of a debate are looked for at the dream model's provider, also when the skeptic is at the other one (D3).
- **S17** Whenever a limit is reached in Auto, the commands of the last answer are handled as in Ask: those your own allow rules cover run, everything else asks you (R6). The risk: with a low limit Auto is without its judge more often, and an agent could use the limit up on purpose.
- **S18** Trial nights of dreams count towards the limit (D9). They are our own tests, so svapna gets no special rule for them. A low limit can end one early.
- **S19** A chat's call that never connected counts as a call, as in the meter today; a dream's doesn't (W2). With no network, fifty tries use up a limit of 50.
- **S20** A call under way at midnight counts for the new day (W8), and a night of dreams can use its share of two days, never more than its cap (D7).
- **S21** Setting the PC's clock forward a day starts a new count (L13).
- **S22** Today's numbers in the status line become the button that opens the page (G1).
- **S23** "Too small for a dream" is a new reason of its own, and its words name the size that is needed (D8).
- **S24** The use shown beside a limit is the check's own count, so it always agrees with a stop. A call that ended without a record is named under the table (G5, G6).
- **S25** When a call is cut off without a record after it was sent, it counts as one call (L3). Such calls are kept in memory and are forgotten when svapna ends (L12). An unreadable meter is tried again every 5 seconds at most.
- **S26** A call can't be written in the code without having asked the check first (L6).
- **S27** Saving on the page takes over the whole table from the file (L8).
- **S28** A dream's one wait for midnight is remembered in memory only (D5). A debate that loses its room half way keeps the answers it has and goes on when there is room (D3).
- **S29** One pull request instead of three, so no switch in the code is needed.
- **S30** The provider, the judge and the judge's measuring tool use the store's check, so they depend on that crate.
- **S31** `dream.status` and `dream.now` also name the provider, so the page can say which limit a dream waits for.
- **S32** A debate or a grouping that fails only until midnight makes the dream wait as a fresh start would. A debate that is refused for the day ends the dream's model steps, and the morning note says so.
- **S33** The status line gives a limit two digits after the point at least when one doesn't write it out: "1.2M of 1.25M".
- **S34** After a damaged limit is cleared on the page, a window that connects later still gets the start's warning about it until svapna starts again.

S2, S5 and S11 of the earlier drafts are now P11, P9 and S18.
