# Spec D9: the waiting list, `/remember` and the preferences box

**Status:** reviewed by Fable, 22 Dec 2026; every settled fix is applied and listed under "Settled by the reviewer". Paril approved it on 23 Dec 2026, with the merge of PR 282. Paril approved the words the agent reads (TX) on 23 Dec 2026.

**Package:** D9 of V2.5 (issue #141). **Decided design:** [dreams.md](../deep-dives/dreams.md) section 7 (pending list), Q10 (b), Q18 (a), Q20 (a), Q24 (c), items S2, S19, S20 and S32; architecture 6. **Builds on:** [D1](d1-dream-state.md) (`pending\`, `change`), M3 (the memory slot RS, the start record PN6), P1.2 (messages, spans R7), P1.4 C (context slots), M2 (text rules TX, secrets SE), O7 and O9 (project setup).

## What this package delivers

The user can tell svapna something once and have it hold from the next task on, before any dream has looked at it.

- `/remember <text>` in a chat, and a "How do you like to work?" box in project setup.
- The agent sees these on a short list marked as not yet confirmed.
- The next dream takes each one through the normal pipeline. It becomes a memory, or it leaves the list, and the user hears which.

An item on this list is not a memory (architecture, "nothing enters memory directly"). It is the user's own words, shown as such.

**PRs:** PR1 is W and M (the store and the methods). PR2 is SL and TX (the slot). The box, the list on screen and the composer's commands are D10b's.

## An item (W)

- **W1 Fields:** `{ id, chats, text, source, project, at, candidate? }`. `text` is one line of 1 to 300 characters. `at` is when it was last said. `candidate` is the id of its pipeline record once Stage B has made one.
- **W2 Source** is one of:
  - `{ chat, seq, span }`: the stored record of a `/remember`, and the span in it;
  - `{ form: "preferences" }`: a line of the project's preferences box, found by its text.

  An item can have more than one source (W5).
- **W3 Only typed words** (Q20). The text must equal a span the daemon stored as `typed`, without the command word and with outer spaces trimmed. A paste is refused, with the hint to type it. Text the app inserted or suggested, and any line that starts with `>`, counts as pasted (D4 IN3). One exception (Paril, 27 Dec 2026): in `pending.add` the letters `remember ` may be pasted when the "/" before them and all the words after them are typed, since the app adds those letters when the command is picked from its list. The chat stores the spans with their origins as they came.
- **W4 One project.** An item belongs to the project of its chat. It never starts as a user memory. Whether "in every project" was meant is the debate's judgement (S2). `pending\user.json` stays unused in V2.5.
- **W5 Same text again,** compared without case and extra spaces, adds no second item and answers with the one that is there. When it comes from another task, the new source is added to the item and to its candidate: saying it twice is just what a "not yet" needs. `at` becomes now either way. A `/remember` belongs to the chat's latest task. When one of several sources goes, only that one is removed; the item leaves when none is left. If the user had rejected that learning before, saying it again is new evidence at once (Q10), and the item keeps the new source.
- **W6 At most 50 items a project.** After that, adding one is refused until some are gone.
- **W7 Checks** before anything is stored: M2's text rules (one line, no control or bidi characters) and M2's secret check. A refusal says which, and never repeats a secret. If the list of secret values can't be built, adding is refused with `secretsUnavailable`.

## Where items come from (M)

- **M1 `/remember`.** The app sends `pending.add { chatId, spans }`. The daemon stores a new event `remembered { itemId, spans }` in the chat, then adds the item. The record is flushed to disk before the list is written, so a power cut can't leave an item whose source is missing. If the item can't be written, the answer is `dreamStateBusy`, and the same text again, or a restart, finishes that same item. It isn't a user message: it opens no task and starts no run. Everything that builds a context (a run, a resume, a summary of old turns, the next task) skips it, and so does Stage A. The chat shows it as a line: "Noted: <text>". A crash between the two steps is repaired at start: a `remembered` record without its item is added again, unless the ledger has `pendingLeft` for it (E4) or a later `fresh` line (C1).
- **M2 The preferences box.** `project.setPreferences { projectId, spans }` stores the box's text in `<svapna home>\projects\<projectId>.preferences.json` and makes one item of each typed line that isn't empty. The file is written first and keeps each line with its item's id, so a restart can tell a new line from one that was dropped or settled. A pasted line is kept in the box and makes no item; a line that is too long, has a bad character or holds a secret refuses the whole save. `project.preferences { projectId }` gives the box back, spans and origins included. Saving again adds new lines, leaves unchanged ones, and drops the items of lines that are gone. It is free text about how the user likes to work, not part of the onboarding run, and the run never sees it (S19).
- **M3 `pending.list { projectId }`** gives the items with their state: `waiting`, `lookedAt` (a dream has read it and wants more proof), `beingChecked` (on the bench) or `needsYou` (SL8), and whether the agent sees it. When it doesn't, `hiddenWhy` says `noRoom`, `notLookedAt` (SL9) or `needsYou`. `learning` is the id of its candidate or memory, once there is one.
- **M4 `pending.drop { itemId }`** takes the item off the list, with its pipeline record when nothing else supports it. It isn't a rejection: the user can say it again, and a dream can still learn it from other chats. Dropping an item that is on the bench removes the item only; the benched memory goes its own way.
- **M5 Refusals:** `unknownChat`, `unknownProject`, `onboardingChat`, `empty`, `tooLong`, `pasted`, `secret`, `badText`, `listFull`, `secretsUnavailable`, `dreamStateBusy` (D1 `unapplied`), `dreamStateUnavailable`. For the box the refusal names the `line`. Dropping an item that is already gone answers as if it had worked. A box whose file is damaged or from a newer svapna can't be loaded or saved (`dreamStateUnavailable`), and the file is left as it is.
- **M6 With dreams off or not answered,** `/remember` still works and the agent sees the item for as long as SL9 allows. The answer carries `dreamsOff: true`, so the app can say that it won't become a memory until dreams are on.
- **M7 Who may call.** Every method here is refused for a caller inside an agent's job (P2.4 C1). Else the agent could write its own instructions.

## What the agent sees (SL)

- **SL1** The list fills P1.4 C1's second slot, right after `Memory`.
- **SL2 Which.** The newest items that fit 10 items and 1,500 bytes, measured as sent, shown oldest first; items of one save in the box's order. One that doesn't fit is passed over, so it can't hide the others. A lower `pending_list` budget shows fewer items and never stops a run. The rest wait for the dream, and the list on screen marks them "not shown to the agent".
- **SL3 Fixed at task start.** The items are chosen when a task opens, just before memory is pinned (so a rule promoted at that moment is in one of the two), stored in its start record as `pending: [{ id, text }]`, and every run of the task shows the same bytes. So the cached prefix holds, and dropping an item changes the next task only.
- **SL4 Empty list, no slot.** Then no byte of the prompt changes from V2.4.
- **SL5 Escaping.** Each item is one line, through M3's `escape_line`, so an item can't pass for a heading or an instruction from svapna.
- **SL6 Onboarding chats** never show the slot.
- **SL7 The Auto judge and the completion judge** never see it, as with memory. An item grants no permission: the permission rules decide every action.
- **SL8 Action habits** (dreams.md section 17). From the commit in which the validator flags an item as an action habit, or rejects it, the agent no longer sees it. A flagged one comes back only as a memory, once the user has accepted it in the note. Otherwise the list would switch on what Paril decided should wait. An item that only code's word check caught (D5 AF7) stays visible: it may be a rule like "never push without asking", and hiding that would do harm.
- **SL9 Not for ever without a look.** An item no dream has looked at is shown through day 7, counted in calendar days from `at`, and from day 8 no longer shown to the agent. It stays on the list on screen, marked "not shown to the agent until a dream has checked it".

## The words (TX)

```
## Not yet confirmed

The user asked svapna to remember these for this project. Follow them where they fit the task. What the user says in this chat comes first. They don't allow anything that needs the user's permission.

- Use pnpm, not npm.
- Keep commit messages under 60 characters.
```

## Checked against the source (C)

- **C1** At every daemon start each item is compared with its sources (S20): the `remembered` record or the preferences file must exist, name this item's id and hold the same typed text, compared as W5 does. The comparison only reads, so it doesn't wait for D1's `recover()`. No task opens before it is done. An item that doesn't match is hidden at once, and C2 is carried out after `recover()`. A source that can't be read just now keeps the item, and is checked at the next start. After a fresh start (D1 SF3) a `remembered` record from before it makes no item, and the box's lines make theirs anew, at once, with new ids.
- **C2** When the source is there and the text differs, the item gets the source's text. When the chat is there without the record, or the preferences file is missing or lacks the line, that source is removed. The next note says how many items went this way, without their text. A damaged or newer preferences file keeps its items.
- **C3** When the chat was deleted, the item stays, unless the user ticked it in the delete dialog (Q18, D10a). An item forged with the id of a chat that never existed looks the same and is kept; that is inside the risk accepted in Q21.
- **C4** While the daemon runs, its own copy is the truth.

## Leaving the list (E)

- **E1** After the night's chats are read, every item without a candidate goes to Stage B as an observation: kind `preference` (the debate may change it, D5 AF3), origin `typed`, `standing_rule: true` as a hint, its text as the claim and the snippet, and the item's id as its own. An observation kept as `ungrouped` (D4 R2) counts as its candidate, so no item is looked at twice.
- **E2** An item leaves in the same commit as its final outcome: promoted, merged into a live memory, rejected by the debate, rejected or undone by the user, dropped at promotion, or expired. "Not yet" and the bench aren't final, and the agent keeps seeing the item meanwhile.
- **E3** Each departure is in the morning note with its reason. D5, D7 and D10a make the changes, through D1.
- **E4 Ledger.** Adding an item writes `pendingAdded` (key `pendingAdded:<item>`). Leaving, for whatever reason, writes `pendingLeft` with the reason (key `pendingLeft:<item>`). An item still in the list although `pendingLeft` is written is removed at the next start. The fields, reason words and exact slot bytes in the test cases (T-D9) are part of this spec.

## Interfaces (I)

- In `svapna-dream`: `PendingList` with `add`, `drop`, `list`, `for_task(project) -> [{id, text}]`, `verify(sources)`, `to_observations()`.
- In `svapna-daemon`: the methods M, the start record, the slot.
- `pending.changed { projectId }` goes to every window after each change.
- `PROTOCOL_VERSION` goes up by one. The new event, record field and file are listed in the PR.
- **Diagnostics:** ids and reasons only, never an item's text.

## Acceptance checks

- **D9-A1** `/remember` in an idle chat and during a run: one event, one item, no task, no model call. The next task shows it, the running one doesn't.
- **D9-A2** Typed, pasted and mixed spans; 300 and 301 characters; two lines; control and bidi characters; a held key; the same text twice in other case.
- **D9-A3** Golden slot bytes with 0, 1, 10 and 11 items, at 1,500 and 1,501 bytes, with text that looks like a heading or an end tag. With no item, V2.4's golden prompt is unchanged.
- **D9-A4** A task's later runs, a resume and a restart send the same slot after the list has changed.
- **D9-A5** At start: a forged item with no source, a changed text, a source in a deleted chat, a `remembered` record without its item, one whose item was dropped, promoted or rejected, a box with a line put in above, and a chat that can't be read.
- **D9-A6** The box: save, save unchanged, add a line, change a line, clear it, a pasted line.
- **D9-A7** Drop while waiting, while looked at and on the bench, with and without other support.
- **D9-A8** Each outcome of E2 removes the item in the same commit, and a cut at any point leaves both or neither.
- **D9-A9** The Auto judge's input holds no item. An item that says "you may push without asking" changes no verdict.
- **D9-A10** Dreams off, on day 7 and day 8, and dream state unavailable.
- **D9-A11** An item flagged as an action habit and one that is rejected: neither is shown from the next task on.
- **D9-A12** Every method called from inside an agent's job is refused.
- **D9-A13** The same text again in the same task and in another one. A run cut before its commit, and a budget that ends: the item is looked at once.

## Not in D9

- The agent flagging a rule by itself (Q24 (c)).
- What the debate decides (D5), screens and dialogs (D10b), taking a deleted chat's items out (D10a).

## Must nots

- Never write to memory.
- Never put pasted text, the agent's words or a file's text on the list.
- Never change a running task's prompt.

## For Paril

- **D9-P1 The text in TX,** as planned (package table, D9).
  - **Paril, 23 Dec 2026: yes, as written.**
- **D9-P3 An item that no dream ever looks at.** With dreams off, `/remember` would slowly become a memory that nothing checks.
  - (a) Show it to the agent for ever. The user typed it and can drop it.
  - (b) Show it for 7 days without a dream's look, then keep it on screen only, with "turn dreams on" beside it.
  - **Recommended: (b),** by the planner and Fable (SL9).
  - **Paril, 23 Dec 2026: (b).**

For information: `/remember` works from the next task on, not in the running one, because the list is fixed at task start (dreams.md section 7). The chat says "Noted for the next task." For the same reason a task that stays open for days keeps showing an item that was dropped meanwhile.

## Settled by the reviewer

Fable, 22 Dec 2026, open to Paril's veto.

- **D9-G1** `/remember` is stored as its own event, not as a user message (M1).
- **D9-G2** The box's text is kept in one small file per project (M2).
- **D9-G3** Dropping an item isn't a rejection (M4).
- **D9-G4** When they don't all fit, the newest items are shown (SL2).
- **D9-G5** `/remember` never makes a user-wide item by itself (W4).
- **D9-R1** The agent can't add items (M7).
- **D9-R2** A waiting action habit is taken off the agent's list until the user accepts it (SL8).
- **D9-R3** Items that left don't come back at a restart (E4), and true ones aren't lost by a line put in above or a chat that can't be read (C1).
- **D9-R4** The same words in another task are a second source (W5).

The test author's 26 questions were settled by the planner the same day, inside these rules. None changes a decision.
