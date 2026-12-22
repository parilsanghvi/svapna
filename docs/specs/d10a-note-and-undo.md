# Spec D10a: the morning note, reject, undo and chat delete (daemon side)

**Status:** reviewed by Fable, 22 Dec 2026; every settled fix is applied and listed under "Settled by the reviewer". No code starts before V2.4 is merged and Paril approves this spec.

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
  - **needs you:** action habits to accept; root full (D3 PL8); reworded files (D3 OPS4); not working and missed (D7 RP1, RP2); pinned or own memories below the line; a conflict; the merge of a user memory (D5 US4); a memory that holds a value now known as a secret;
  - **gone:** deleted, hidden as stale, or left the waiting list, with the reason;
  - **not done:** budget used up, chat parts skipped (D4 RD6), memory on hold, provider refused, skeptic on the same model (S26);
  - **cost:** tokens in and out, by model, and how many ran at the standard price.
- **NO3 No note** when a night has nothing in "learned", "being checked", "needs you" or "gone", and nothing in "not done" that the last note didn't already say. Tokens alone make no note. `build` then returns none, and D1 C4 decides whether the run is `empty`.
- **NO4 Titles are read when shown,** from memory, so a note never keeps the text of something deleted. An id that is gone reads "a deleted memory".
- **NO5 Seen.** `dream.noteSeen { run }` marks it, in the ledger. The app shows the newest unseen note on the first open of the day (Q16). Several unseen nights are shown as one card, newest first.
- **NO6 Things that need the user** stay listed until they are done or no longer true. The daemon works that out each time from the state, not from old notes.

## Consent and settings (CO)

- **CO1 The question** (Q13) is asked once, when both hold: `dreams.enabled` isn't set, and the user has 3 finished tasks. `dream.consent { enabled }` answers it. Closing the card isn't an answer; it comes back the next day, at most three times. Unanswered after that means off. **[Paril, D10a-P2]**
- **CO2 What the card must say:** that svapna sends parts of your chats to your model provider at night, uses your key, what it costs on a usual day, the nightly limit, and that nothing is learned without your own typed words. Its words are Paril's. **[Paril, D10a-P1]**
- **CO3 Settings:** on or off, the nightly token limit, the dream model and the skeptic's model, starting with Windows (D6 L). `dream.settings` reads them, `dream.setSettings` writes them to `config.toml` as P1.2 C does.
- **CO4 Nothing is sent without the card's yes.** Only `dream.consent` sets `enabled` to true; `dream.setSettings` can switch dreams off, never on. No call with the role `dream` or `dreamSkeptic` is made unless `enabled` is true at that moment.
- **CO5 The yes names the providers.** It is stored with them. A dream or skeptic model of another provider is refused until `dream.consent` is given again for it, since it sends chats to someone the user never agreed to.

## Methods (SM)

- **SM1** All are refused for a caller inside an agent's job (P2.4 C1), and follow M4 SV1 to SV6.

  | Method | Does |
  |---|---|
  | `dream.notes { before?, limit }` | notes, newest first |
  | `dream.run { run }` | one run: its trace lines and what became of each |
  | `dream.items { projectId? }` | candidates and benched memories with their evidence |
  | `dream.reject { id }` | RJ |
  | `dream.accept { id }` | releases an action habit (AC) |
  | `dream.undoPreview`, `dream.undo { run }` | UD |
  | `chat.deletePreview { chatId }` | CD |
  | `dream.consent`, `dream.settings`, `dream.setSettings`, `dream.noteSeen` | above |

- **SM2** Reads show the text of evidence with its origin. They return at most 200 items and say how many are left.
- **SM3** Everything that changes memory goes through M4's writer as the user's commit, or through D3 in a dream's. D10a adds no third way.
- **SM4 Busy.** While a run is in doubt (D1 X4), a change is refused with `dreamStateBusy`. While a dream runs, changes go through: the run takes them in at its commit (D3 WR6).
- **SM5 One commit point.** For reject, undo and ticked memories of a deleted chat, the memory commit is the commit point. Everything else (the events, the candidate's state, the waiting item, scores) is worked out from that commit's trailers and tombstones. It is applied at once, and again at each start and before each run until it is done.

## Accept (AC)

- **AC1** `dream.accept` works on a benched memory that is `held`. It writes `accepted` (key `accepted:<node>`) and clears `held`. The next dream promotes it when D5 BE3 holds. So the tap never skips a check.
- **AC2** Not answered: it stays on the bench for at most 30 calendar days (D5 BE7).

## Reject (RJ)

- **RJ1 "This is wrong"** works on a live or benched memory a dream wrote, and on a candidate.
- **RJ2 Memory:** a user commit that deletes it as M4 OP7 does, with a tombstone of the reason `userRejected` and its summary (D3 FM6). Its children follow M4 OP7's rules.
- **RJ3 Candidate:** its item gets the state `rejectedByUser` and keeps claim, kind and day. The rest is removed.
- **RJ4 What follows** (Q10): the rejection is matched against in grouping, and the claim needs D5 SO6 to come back.
- **RJ5** The waiting item it came from leaves too (S32).
- **RJ6 Undoing a rejection** is M4's restore. A candidate's rejection can be dropped from the list of rejections.

## Undo last night (UD)

- **UD1 Which.** Only the newest applied run that promoted, benched or deleted something, and only within 7 calendar days. A later night that only added evidence or changed scores doesn't block it.
- **UD2 It works from the run's `dreamed` record** (D8 RE2) and its commit, not from the text of the note:

  | The dream | Undo |
  |---|---|
  | promoted a memory | deleted, reason `undone`; counts as rejected (Q17) |
  | put a new one on the bench | the same |
  | deleted one | comes back as it was, with a score of 50 |
  | moved one, or hid one as stale | stays, and is listed |
  | added evidence, changed scores | stays |

- **UD3 Touched since.** A memory the user changed after that commit, pinned or moved included, is left as it is, and listed.
- **UD4 One commit of the user's,** with the new action word `undo` and the trailer `Svapna-Undo-Run: <run>`. A second undo of the same run answers `alreadyUndone`. Both are a format change in M1 (C3). What comes back has the bytes of the version before the run, `protected` as it was: M4 WR7 doesn't apply to this action, else the dream's text would count as the user's and never fade.
- **UD5 First a preview** with the three lists: goes, comes back, stays.
- **UD6** It doesn't touch what the run read: the chats stay read, so the same evidence isn't learned again the next night.

## Deleting a chat (CD)

- **CD1 The dialog** (Q18) lists the memories and waiting items that rest on this chat, unticked. What isn't a memory yet always goes. That includes a benched memory whose typed evidence comes only from this chat: it is deleted in the same user commit, and doesn't count as rejected. A benched one with other evidence loses only these items.
- **CD2 Order.** The chat's own delete (P1.2 S41) records the choice first. Then dream state is cleaned. Then ticked memories are deleted, as one user commit. Each step can be repeated, and is finished at the next start after a cut.
- **CD3 What goes from dream state:** the chat's sources in every candidate and rejection; a candidate left with none; its lines in the traces of every run, an open one included; ticked waiting items. A trace line that rests on more than one chat goes too.
- **CD4 If dream state is busy** (a run in doubt, or damaged), the chat is deleted at once, and the cleaning is kept in the queue `purge` and tried again at each start, before each run, and right after any `recover()` that settles a run. It is never dropped. No run starts while a purge waits.
- **CD5 A run in progress** learns of it at its next step and leaves out everything from that chat (D4 R6).
- **CD6 What stays,** and the dialog says so: memories not ticked keep their snippets; ticked ones stay in memory's history until "Delete forever" (D12); a waiting item's words stay in the start records of tasks in other chats that were shown it; a rejection keeps its one-line claim, and the tombstone of a rejected or undone memory its summary; a benched text stays in memory's history; the chat's task records, with the agent's summaries, stay for 30 days (P1.2 S41).
- **CD7 Automatic retention** (S16) removes only the chat. Nothing in this section runs.

## Secrets known later (SK)

- **SK1** At each run, the live and benched memories a dream wrote are checked against today's secret list. A hit is in "needs you", with the memory's id only. Nothing is changed by itself.

## Interfaces (I)

- `PROTOCOL_VERSION` goes up by one for each PR. New ledger events: `noteSeen`, `accepted`, `undone`.
- **Diagnostics:** ids and counts only.

## Acceptance checks

- **D10a-A1 Notes.** One for each part of NO2 alone; a night with nothing; five unseen nights; a memory deleted after the note.
- **D10a-A2 Consent.** No answer, closed three times, yes, no, a broken setting, `enabled` through the settings method, a model of another provider, switched off during a call.
- **D10a-A3 Accept.** Before the bench day, after it, never, twice; on something that isn't held.
- **D10a-A4 Reject** a live memory with children, a benched one, a candidate, one with a waiting item; then the same claim with 2 and 3 new sources, and with `/remember`.
- **D10a-A5 Undo** of a night with every row of UD2; with one memory edited since; twice; on day 7 and 8; after a night that only added evidence; a cut between the memory commit and the rest; the night after it learns nothing from the same words.
- **D10a-A6 Chat delete** with each kind of thing resting on it; a cut between any two steps; during a run, before and after its commit; with dream state damaged, then repaired. Afterwards a search of every file of dream state finds no sentence of that chat.
- **D10a-A7 Retention** removes the chat and changes no memory, candidate or trace.
- **D10a-A8** Every method called from inside an agent's job is refused.
- **D10a-A9** No note holds text a model wrote.

## Must nots

- Never put a model's sentence in the note.
- Never delete a memory with a chat unless the user ticked it.
- Never let a purge be forgotten.

## For Paril

- **D10a-P1 The words of the consent card** (CO2) and of the note. D10b shows them in place.

- **D10a-P2 When svapna asks** (CO1). Q13 decided when a dream runs, not when the user is asked.
  - (a) After 3 finished tasks, at most three times, then off until the user turns it on in the settings.
  - (b) At the first start, as part of setup.
  - **Recommended: (a),** by the planner and Fable. After three tasks the user knows what svapna is and there is something to learn from.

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
