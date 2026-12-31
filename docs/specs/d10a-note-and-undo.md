# Spec D10a: the morning note, reject, undo and chat delete (daemon side)

**Status:** reviewed by Fable, 22 Dec 2026; every settled fix is applied and listed under "Settled by the reviewer". Paril approved it on 23 Dec 2026, with the merge of PR 282.

**Package:** D10a of V2.5 (issue #141). **Decided design:** [dreams.md](../deep-dives/dreams.md) sections 7, 9 and 17, Q10 (b), Q13, Q16 (a), Q17 (a), Q18 (a), items S16, S26, S32. **Builds on:** [D1](d1-dream-state.md) (`change`, notes, recovery), [D3](d3-memory-changes.md) (operations), [D5](d5-debate.md) (`held`, candidates), [D7](d7-scores.md), [D9](d9-waiting-list.md), P1.2 S41 (chat delete), M4 (methods and their rules SV, WR). The screens are D10b's.

## What this package delivers

Everything the user can see of a dream and do about it, as daemon methods.

- A note for each night, made from templates by code.
- "This is wrong" for one learning, and "Undo last night" for all of them.
- The tap that releases an action habit.
- Deleting a chat takes what was quoted from it along.
- Consent and settings.

**PRs:** PR1 is NO, CO and SM (note, consent, methods). PR2 is RJ, UD and CD (reject, undo, chat delete).

## The note (NO)

- **NO1 One a run,** written by the run as `note.json` before its commit (D1 C4) and shown only once the run is applied. It holds ids, numbers, fixed words and names, never sentences from a model.
- **NO2 What it holds,** each part left out when empty:
  - **learned:** memories that went live, with kind and scope;
  - **being checked:** what is on the bench, and how many active days it still has to wait;
  - **needs you:** action habits to accept; root full (D3 PL8); a title that is taken (D5 BE3); not working and missed (D7 RP1, RP2); pinned or own memories below the line; those whose code is gone (D7 ST2, ST6); a conflict; the merge of a user memory (D5 US4); a memory that holds a value now known as a secret; a file on the bench that no dream may check (D3 WR11, D1 SF5: `unchecked`);
  - **gone:** deleted, hidden as stale, dropped because its file was changed (D3 OPS4), or left the waiting list, with the reason; and what came up again after the user rejected it (Q10);
  - **not done:** budget used up, chat parts skipped (D4 RD6), memory on hold, provider refused, skeptic on the same model (S26);
  - **cost:** tokens in and out, by model, and how many ran at the standard price.
- **NO3 No note** when a night has nothing in "learned", "being checked", "needs you" or "gone", and nothing in "not done" that the last note didn't already say. "Needs you" and "being checked" count only for what is new since the last note, or in the last week of D5 BE7, so nobody gets the same note every morning. So that this can be told, `note.json` also keeps the needs that were open at its end (`openNeeds`); no window shows them. Tokens alone make no note. `build` then returns none, and D1 C4 decides whether the run is `empty`.
- **NO4 Titles are read when shown,** from memory, so a note never keeps the text of something deleted. An id that is gone comes with `gone: true` and no title, and reads "a deleted memory" (but a line that says what a night took away, or that something came up again after you rejected it, shows the tombstone's title), and a waiting item that left "a waiting note". A title that holds a value of today's secret list isn't sent.
- **NO5 Seen.** `dream.noteSeen { run }` marks that night and every older one, in the ledger. Older means earlier in the ledger, so a night with a wrong clock hides no later note (issue 347). The app shows the newest unseen note that NO7 lets it show, on the first open of the day (Q16). Several unseen nights are shown as one card, newest first.
- **NO6 Things that need the user** stay listed until they are done or no longer true. The daemon works that out each time from the state, not from old notes. The night's own note says each once; the list is in `dream.notes`. The offer to merge is only in the night's note, since keeping both copies is fine.
- **NO7 The next day only** (D6-P1). A day starts at 05:00 local time. A run's note may be shown from the first 05:00 after the run's commit, also when that was finished only after a restart: after a run at 02:00 that same morning, after one at 11:00 the next. So svapna never puts its questions to the user on the day it worked while they did. This holds for the card and for the number in the sidebar, which counts what needs the user, but for what stands only in notes that may not be shown yet. The Dreams page hides nothing: who opens it sees everything at once. `dream.notes` says `from`, the time a note may be shown, and `later: true` on what needs the user and stands only in later notes. At that 05:00, or on waking, the daemon sends `dream.changed`. A question stays on the page until it is done (NO6).

## Consent and settings (CO)

- **CO1 The question** (Q13) belongs to setup (D10a-P2). It is asked from the first start on, as soon as the provider's key is saved, and stands in the empty new-chat view until it is answered. Someone who had svapna before gets it at the first start of the version that switches dreams on. `dream.consent { enabled, providers, keepAwake }` answers it, with yes or no, and then svapna doesn't ask again. Closing the app is no answer. `dream.changed` tells every window when the question appears or is answered. Until dreams are switched on in the product (D6 T1's constant) nothing asks.
- **CO2 What the card must say:** that svapna sends parts of your chats to your model provider, the ones you already have too when there are any; when: at night, or in quiet moments and while svapna is open by day (D6 S8); that it uses your key, what it costs on a usual day, and the nightly limit; that svapna then starts with Windows (D6 L1); and that rules come only from words you typed. Beside it stands one tick, off at first: svapna may keep a plugged-in PC awake for a dream (D6 P4). When the card comes back later it shows the stored setting, and either answer stores the tick as it stands. Its words are Paril's. **[Paril, D10a-P1]**
- **CO3 Settings:** on or off, the nightly token limit, keeping the PC awake, the dream model and the skeptic's model. Starting with Windows follows dreams (D6 L1). `dream.settings` reads them, `dream.setSettings` writes them to `config.toml` as P1.2 C does.
- **CO4 Nothing is sent without the card's yes.** Only `dream.consent` sets `enabled` to true; `dream.setSettings` can switch dreams off, never on. Keeping the PC awake sends nothing, so it can be switched both ways there. No call with the role `dream` or `dreamSkeptic` is made unless `enabled` is true at that moment and CO5 holds. `enabled = true` typed into the file without a stored yes counts as not answered.
- **CO5 The yes names the providers** the card showed. It is stored with them, and they are checked at each request. A dream or skeptic model of another provider is refused until `dream.consent` is given again for it, since it sends chats to someone the user never agreed to.

## Methods (SM)

- **SM1** All are refused for a caller inside an agent's job (P2.4 C1), and follow M4 SV1 to SV6.

  | Method | Does |
  |---|---|
  | `dream.notes { before?, limit }` | notes, newest first |
  | `dream.runs { before?, limit }` | all runs, those without a note too, each with its end and tokens |
  | `dream.run { run }` | one run: its trace lines, and for each learning its outcome, reason, title, kind, scope, evidence and the two arguments |
  | `dream.marks { projectId? }` | the ids that are stale, fading or not working, with the title of the stale ones, which aren't in the tree |
  | `dream.memory { id }` | a memory's score, last use (the newest task that declared it used) and D7 RP4's history |
  | `dream.stop` | ends the model steps of tonight's run as D6 B7 does; the night counts as finished, also when the run was only waiting. `/dream now` starts again after it, with what is left of the cap |
  | `dream.items { projectId? }` | candidates, rejections and benched memories, each with the fields a learning has in `dream.run` |
  | `dream.reject { id, base, orphans? }`, `dream.dropRejection { id }` | RJ |
  | `dream.accept { id, base }` | releases an action habit (AC) |
  | `dream.undoPreview`, `dream.undo { run, base }` | UD |
  | `chat.deletePreview { chatId }` | CD |
  | `dream.report {}` | whether dreams help, as D8 SH3 says |
  | `dream.startFresh { seen }` | D1 SF; `seen` is the reason the user read |
  | `dream.consent`, `dream.settings`, `dream.setSettings`, `dream.noteSeen` | above |

  A refusal with `dreamStateUnavailable` has `why`, D1's reason, and for `guardFailed` the `path`.

- **SM2** Reads show the text of evidence with its origin. They return at most 200 items and say how many are left. `dream.changed {}` goes to every window after a run is applied and after each change by one of these methods, and after the cleaning of a deleted chat. `base` is the commit the user read the text at; `dream.run` and `dream.items` give it as `commit`. When the memory's text has changed since (the fields that D3 OPS4 compares; new evidence, a link or a move don't count), the answer is `staleBase`. A reject that deletes the children too is also `staleBase` when they aren't the same ones as at `base`: the user agreed to those they saw.
- **SM3** Everything that changes memory goes through M4's writer as the user's commit, or through D3 in a dream's. D10a adds no third way.
- **SM4 Busy.** While a run is in doubt (D1 X4), a change is refused with `dreamStateBusy`. While a dream runs, changes go through: the run takes them in at its commit (D3 WR6). So a yes that comes before the commit stops a drop that was only for want of it, also one that has waited since an earlier night: the memory stays on the bench and goes live as BE3 says. A drop because of the user's words against it stays (issue 347, fault 1).
- **SM5 One commit point.** For reject, undo and ticked memories of a deleted chat, the memory commit is the commit point. Everything else (the events, the candidate's state, the waiting item, scores) is worked out from that commit's trailers and tombstones. It is applied at once, and again at each start, before a task opens and before each run until it is done, but never from commits before a fresh start (D1 SF3). What the commit removed is hidden from new tasks at once, so a rejected instruction is never shown again.
- **SM6 A file on the bench on the Memory page.** M4's node read, edit, restore and delete also take an id whose file lies in `bench/`, when it is stale or `unchecked`. An edit or a restore makes it live under its kind's index, as the user's own act; a delete is like that of a live one. For one that is still being checked they answer `notAllowed`: its page is D10b's DP3.

## Accept (AC)

- **AC1** `dream.accept` works on a benched memory that is `held`. It writes `accepted` (key `accepted:<node>`) and clears `held`. The `accepted` line is its commit point: after a cut, `held` and the waiting item follow from it at the next start or with a second tap. The next dream promotes it when D5 BE3 holds. So the tap never skips a check.
- **AC2** Not answered: it stays on the bench for at most 30 calendar days (D5 BE7).

## Reject (RJ)

- **RJ1 "This is wrong"** works on a live or benched memory a dream wrote, and on a candidate. An index a dream made isn't a learning and can't be rejected.
- **RJ2 Memory:** a user commit that deletes it as M4 OP7 does, with a tombstone of the reason `userRejected` and its summary (D3 FM6). Its children follow M4 OP7's rules, with the user's choice in `orphans`; those deleted with it are `userDeleted`. For a user memory made from two project ones (D5 US3), the answer names those, so the app can offer them too.
- **RJ3 Candidate:** its item gets the state `rejectedByUser` and keeps claim, kind and day. Its sources are removed. It never expires (D5 SO7).
- **RJ4 What follows** (Q10): the rejection is matched against in grouping, and the claim needs D5 SO6 to come back.
- **RJ5** The waiting item it came from leaves too (S32).
- **RJ6 Undoing a rejection** is M4's restore. A benched memory comes back live, since the user asked for it; for this M4 OP8 and OP9 also read versions in `bench/`. A candidate's rejection is dropped with `dream.dropRejection`.

## Undo last night (UD)

- **UD1 Which.** Only the newest applied run that promoted, benched or deleted something (also when that was forgotten since, D12 HO6), and only until the 7th calendar day after its commit. A later night that only added evidence, changed scores, or moved or hid something doesn't block it.
- **UD2 It works from the run's `dreamed` record** (D8 RE2) and its commit, not from the text of the note:

  | The dream | Undo |
  |---|---|
  | promoted a memory | deleted, reason `undone`; counts as rejected (Q17) |
  | put a new one on the bench | the same |
  | made an index that is now empty | deleted with the reason `faded` (D7 NU3), and isn't a rejection |
  | deleted a live one | comes back as it was, with a score of 50 (an index has none) |
  | deleted one from the bench | goes back to the bench, and its days start again. Its record is made again from the file, without sources; the file can't say whether it needed the user's yes, so it waits for one unless the ledger has it (Paril, 29 Dec 2026, issue 347) |
  | moved one, hid one as stale, or brought one back | stays, and is listed |
  | added evidence, changed scores | stays |

- **UD3 Touched since.** A memory the user changed after that commit, pinned or moved included, is left as it is, and listed. "Changed" means a user's commit, or an accepted outside change, to its file or to an `open` link to it. A chat's cleaning (CD) doesn't count.
- **UD4 One commit of the user's,** with the new action word `undo` and the trailer `Svapna-Undo-Run: <run>`. A second undo of the same run answers `alreadyUndone`. Both are a format change in M1 (C3), the wire's list of memory actions gets `undo` and `dream` (D1's `write_run` made the word, and the wire leaves it out until now), and M2 LK9 lets a tombstone return to `bench/` for this action. It carries the preview's commit and answers `staleBase` when memory has moved since. What comes back has the bytes of the version before the run, `protected` as it was: M4 WR7 doesn't apply to this action, else the dream's text would count as the user's and never fade. Links to what is gone are left out. It goes under its old parents, else under its kind's index. Evidence from a deleted chat isn't brought back. It stays deleted, and is listed, when its title is taken, it holds a secret, its code commit is gone, or what is left fails D3 CK2.
- **UD5 First a preview** with the three lists: goes, comes back, stays.
- **UD6** It doesn't touch what the run read: the chats stay read, so the same evidence isn't learned again the next night.

## Deleting a chat (CD)

- **CD1 The dialog** (Q18) lists the memories, stale ones too, and waiting items that rest on this chat, by the ledger's sources and by the hashes in the memories' own evidence (D3 FM3), so that a fresh start (D1 SF) loses none but those whose evidence from this chat was already pushed out of the file (D3 OPS2), unticked. When dream state can't be read, the delete is still offered; the dialog says that the list is missing and that no memory will be deleted. What isn't a memory yet always goes. That includes a memory on probation that no longer passes D3 CK2 without this chat: it is deleted in the same user commit with the reason `dropped`, and doesn't count as rejected. One with enough other evidence loses only these items.
- **CD2 Order.** The chat's own delete (P1.2 S41) records the choice first. Then dream state is cleaned. Then ticked memories are deleted, as one user commit; their children stay (M4's `keepUnder`). What the choice takes away is hidden from new tasks at once. Each step can be repeated, and is finished at the next start after a cut. A delete that fails, because another program holds a file, was told to the user as "the chat stays" (UI-2 UC4). So its choice is taken back, and nothing of it goes on by itself; when no file was removed, the chat is as before (27 Dec 2026, open to Paril's veto). A chat that never held a message or a task leaves nothing behind, unless a `dreams.broken-<time>\` folder has to go with it.
- **CD3 What goes from dream state:** the chat's sources and contradictions in every candidate and rejection, and evidence that waits under a memory's id; the verdict and text kept with a candidate that rested on it; a candidate left with no source; `.torn` files; every `dreams.broken-<time>\` folder, whole, since damaged files can't be cleaned by parts (D1 SF6); its lines in the traces of every run, an open one included; ticked waiting items. Every trace line carries `chats`, the ids it rests on, and one that rests on more than one chat goes too. The trial's copy (D6 T2) isn't cleaned.
- **CD4 If dream state is busy** (a run in doubt, or damaged), the chat is deleted at once, and the cleaning waits. The choice is kept in the chat's `deleted.json` (P1.2 S41) until all of it is done, and the 30-day job leaves that file until then. Ticked memories wait with it. It is tried again at each start, before each run, and right after any `recover()` that settles a run. It is never dropped, by a fresh start neither. No run starts while a purge waits.
- **CD5 A run in progress** learns of it at its next step and leaves out everything from that chat (D4 R6). An answer to a request that held its text isn't stored. The cleaning and the run never write a trace at the same time.
- **CD6 What stays,** and the dialog says so: memories and waiting items not ticked stay, with their snippets; ticked ones stay in memory's history until "Delete forever" (D12); a waiting item's words stay in the start records of tasks in other chats that were shown it; tasks that had a ticked memory in their root slot, and chats in which the agent opened it, still hold its text; a rejection keeps its one-line claim, and the tombstone of a deleted memory its title, and of a rejected or undone one its summary; a benched text stays in memory's history; the chat's task records, with the agent's summaries, stay for 30 days (P1.2 S41).
- **CD7 Automatic retention** (S16) removes only the chat. Nothing in this section runs. Set-aside dream files go by their own 30 days (D1 SF6).

## Secrets known later (SK)

- **SK1** At each run, the live and benched memories a dream wrote are checked against today's secret list. A hit is in "needs you", with the memory's id only. Nothing is changed by itself.

## Interfaces (I)

- `PROTOCOL_VERSION` goes up by one for each PR. New ledger events: `noteSeen`, `accepted`, `undone`, and `stopped` (key `stopped:<night>`). The fields of notes, answers, events and refusals under "Shapes used" in the test cases (T-D10a) are part of this spec.
- **Diagnostics:** ids and counts only.

## Acceptance checks

- **D10a-A1 Notes.** One for each part of NO2 alone; a night with nothing; five unseen nights; a memory deleted after the note.
- **D10a-A2 Consent.** No key yet, no answer, the app closed with the card open, yes, no, each with and without the tick, a broken setting, `enabled` through the settings method, a model of another provider, switched off during a call.
- **D10a-A10 The next day only.** A run that ends at 04:59, 05:00, 11:00 and 23:00; five nights; a window that stays open; a PC asleep at 05:00; `/dream now`.
- **D10a-A11 Fresh.** `dream.startFresh` with the right and an old reason; with a chat's cleaning waiting; then a chat delete whose memories are found by their hashes.
- **D10a-A3 Accept.** Before the bench day, after it, never, twice; on something that isn't held.
- **D10a-A4 Reject** a live memory with children, a benched one, a candidate, one with a waiting item; then the same claim with 2 and 3 new sources, and with `/remember`.
- **D10a-A5 Undo** of a night with every row of UD2; with one memory edited since; twice; on day 7 and 8; after a night that only added evidence; a cut between the memory commit and the rest; the night after it learns nothing from the same words.
- **D10a-A6 Chat delete** with each kind of thing resting on it; a cut between any two steps; during a run, before and after its commit; with dream state damaged, then repaired. Afterwards a search of every file of dream state finds no sentence of that chat, except what CD6 names.
- **D10a-A7 Retention** removes the chat and changes no memory, candidate or trace.
- **D10a-A8** Every method called from inside an agent's job is refused.
- **D10a-A9** No note holds text a model wrote.

## Must nots

- Never put a model's sentence in the note.
- Never delete a memory with a chat unless the user ticked it.
- Never let a purge be forgotten.

## What the screens need

Added with D10b, 27 Dec 2026, open to Paril's veto. Protocol version 21.

- `DreamLearning` and `DreamItem` carry `summary` and `openWhen` of a memory (not when it holds a stored secret), and `daysLeft` until one that waits expires. A benched memory whose title, summary, hint or text is missing can't be accepted, since the user couldn't read all of it.
- A line of `dream.memory`'s history names its `chat`. The app links it only when that chat is in its list.
- What needs the user names the `scopes` beside the `ids`, so that a press opens the right memory.
- `dream.reject` answers with `madeFrom`: the memories that a user memory was made from, each with its id, scope and title.
- `chat.delete { ifUnused }` keeps a chat with a stored `/remember` line.

## For Paril

- **D10a-P1 The words of the consent card** (CO2) and of the note. D10b shows them in place.

- **D10a-P2 When svapna asks** (CO1). Q13 decided when a dream runs, not when the user is asked.
  - (a) After 3 finished tasks, at most three times, then off until the user turns it on in the settings.
  - (b) At the first start, as part of setup.
  - **Paril, 23 Dec 2026: (b).** The rule is CO1.

## Settled by the reviewer

Fable, 22 Dec 2026, open to Paril's veto.

- **D10a-G1** Only the newest night can be undone, for 7 days; one learning can be rejected at any time (UD1).
- **D10a-G2** A night with nothing to say shows no note, tokens included (NO3).
- **D10a-G3** A trace line that rests on several chats goes as a whole (CD3), and no dream starts while a purge waits (CD4).
- **D10a-R1** Reject and undo have one commit point, so a cut can't leave a rejected instruction in front of the agent (SM5).
- **D10a-R2** What undo brings back isn't marked as the user's text (UD4).
- **D10a-R3** Undo doesn't move things back (UD2).
- **D10a-R4** A benched memory that rests only on a deleted chat goes with it (CD1), and the dialog names all that stays (CD6).
- **D10a-R5** No setting can switch dreams on without the card, and a new provider needs a new yes (CO4, CO5).

Fable checked the rules from Paril's answers on 23 Dec 2026:

- **D10a-S1** The card has one way to say no, and it is kept as a no. "Not now" and the three showings are gone, since setup asks until it is answered (CO1).
- **D10a-S2** Notes and the sidebar's number wait for the next 05:00; the page doesn't (NO7).
- **D10a-S3** Deleting any chat removes set-aside dream files whole (CD3).

The test author's 35 questions were settled by the planner the same day, inside these rules. The ones that matter most: a rejected thing is hidden at once (SM5), undo doesn't bring back words of a deleted chat (UD4), and the yes covers only the providers the card showed (CO5).
