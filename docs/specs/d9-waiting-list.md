# Spec D9: the waiting list, `/remember` and the preferences box

**Status:** draft, 22 Dec 2026, for Fable's review. No code starts before V2.4 is merged and Paril approves this spec. The words the agent reads (TX) are Paril's to review.

**Package:** D9 of V2.5 (issue #141). **Decided design:** [dreams.md](../deep-dives/dreams.md) section 7 (pending list), Q10 (b), Q18 (a), Q20 (a), Q24 (c), items S2, S19, S20 and S32; architecture 6. **Builds on:** [D1](d1-dream-state.md) (`pending\`, `change`), M3 (the memory slot RS, the start record PN6), P1.2 (messages, spans R7), P1.4 C (context slots), M2 (text rules TX, secrets SE), O7 and O9 (project setup).

## What this package delivers

The user can tell svapna something once and have it hold from the next task on, before any dream has looked at it.

- `/remember <text>` in a chat, and a "How do you like to work?" box in project setup.
- The agent sees these on a short list marked as not yet confirmed.
- The next dream takes each one through the normal pipeline. It becomes a memory, or it leaves the list, and the user hears which.

An item on this list is not a memory (architecture, "nothing enters memory directly"). It is the user's own words, shown as such.

**PRs:** PR1 is W and M (the store and the methods). PR2 is SL and TX (the slot). The box, the list on screen and the composer's commands are D10b's.

## An item (W)

- **W1 Fields:** `{ id, chats, text, source, project, at, candidate? }`. `text` is one line of 1 to 300 characters. `at` is when it was said. `candidate` is the id of its pipeline record once Stage B has made one.
- **W2 Source** is one of:
  - `{ chat, seq, span }`: the stored record of a `/remember`, and the span in it;
  - `{ form: "preferences", line }`: a line of the project's preferences box.
- **W3 Only typed words** (Q20). The text must equal a span the daemon stored as `typed`, without the command word and with outer spaces trimmed. A paste is refused, with the hint to type it.
- **W4 One project.** An item belongs to the project of its chat. It never starts as a user memory. Whether "in every project" was meant is the debate's judgement (S2). `pending\user.json` stays unused in V2.5.
- **W5 Same text again,** compared without case and extra spaces, adds nothing and answers with the item that is there. If the user had rejected that learning before, saying it again is new evidence at once (Q10), and the item keeps the new source.
- **W6 At most 50 items a project.** After that, adding one is refused until some are gone.
- **W7 Checks** before anything is stored: M2's text rules (one line, no control or bidi characters) and M2's secret check. A refusal says which, and never repeats a secret.

## Where items come from (M)

- **M1 `/remember`.** The app sends `pending.add { chatId, spans }`. The daemon stores a new event `remembered { itemId, spans }` in the chat, then adds the item. It isn't a user message: it opens no task, starts no run, and the agent of a running task doesn't see it. The chat shows it as a line: "Noted for the next task." A crash between the two steps is repaired at start: a `remembered` record without its item, and without a sign that it left the list, adds it.
- **M2 The preferences box.** `project.setPreferences { projectId, spans }` stores the box's text in `<svapna home>\projects\<projectId>.preferences.json` and makes one item of each typed line that isn't empty. Saving again adds new lines, leaves unchanged ones, and drops the items of lines that are gone. It is free text about how the user likes to work, not part of the onboarding run, and the run never sees it (S19).
- **M3 `pending.list { projectId }`** gives the items with their state: `waiting`, `looked at` (a dream has read it and wants more proof), or `on the bench until <day>`.
- **M4 `pending.drop { itemId }`** takes the item off the list, with its pipeline record when nothing else supports it. It isn't a rejection: the user can say it again, and a dream can still learn it from other chats.
- **M5 Refusals:** `unknownChat`, `unknownProject`, `onboardingChat`, `empty`, `tooLong`, `pasted`, `secret`, `badText`, `listFull`, `dreamStateBusy` (D1 `unapplied`), `dreamStateUnavailable`.
- **M6 With dreams off or not answered,** `/remember` still works and the agent still sees the item. The answer carries `dreamsOff: true`, so the app can say that it won't become a memory until dreams are on.

## What the agent sees (SL)

- **SL1** The list fills P1.4 C1's second slot, right after `Memory`.
- **SL2 Which.** The newest items that fit 10 items and 1,500 bytes, shown oldest first. The rest wait for the dream, and the list on screen marks them "not shown to the agent".
- **SL3 Fixed at task start.** The items are chosen when a task opens, stored in its start record as `pending: [{ id, text }]`, and every run of the task shows the same bytes. So the cached prefix holds, and dropping an item changes the next task only.
- **SL4 Empty list, no slot.** Then no byte of the prompt changes from V2.4.
- **SL5 Escaping.** Each item is one line, through M3's `escape_line`, so an item can't pass for a heading or an instruction from svapna.
- **SL6 Onboarding chats** never show the slot.
- **SL7 The Auto judge** never sees it, as with memory. An item grants no permission: the permission rules decide every action.

## The words (TX), for Paril's review

```
## Not yet confirmed

The user asked svapna to remember these for this project. Follow them where they fit the task. What the user says in this chat comes first. They don't allow anything that needs the user's permission.

- Use pnpm, not npm.
- Keep commit messages under 60 characters.
```

## Checked against the source (C)

- **C1** At every daemon start, after D1's `recover()`, each item is compared with its source (S20): the `remembered` record or the preferences file must exist and hold the same typed text.
- **C2** When the source is there and doesn't match, or the chat is there without the record, the item is removed, with a diagnostics line and a note in the next morning note.
- **C3** When the chat was deleted, the item stays, unless the user ticked it in the delete dialog (Q18, D10a).
- **C4** While the daemon runs, its own copy is the truth.

## Leaving the list (E)

- **E1** After the night's chats are read, every item without a candidate goes to Stage B as an observation: origin `typed`, `standing_rule: true` as a hint, its text as the claim and the snippet.
- **E2** An item leaves in the same commit as its final outcome: promoted, merged into a live memory, rejected by the debate, rejected or undone by the user, dropped at promotion, or expired. "Not yet" and the bench aren't final, and the agent keeps seeing the item meanwhile.
- **E3** Each departure is in the morning note with its reason. D5, D7 and D10a make the changes, through D1.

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
- **D9-A5** At start: a forged item with no source, a changed text, a source in a deleted chat, a `remembered` record without its item, and one whose item was dropped.
- **D9-A6** The box: save, save unchanged, add a line, change a line, clear it, a pasted line.
- **D9-A7** Drop while waiting, while looked at and on the bench, with and without other support.
- **D9-A8** Each outcome of E2 removes the item in the same commit, and a cut at any point leaves both or neither.
- **D9-A9** The Auto judge's input holds no item. An item that says "you may push without asking" changes no verdict.
- **D9-A10** Dreams off, and dream state unavailable.

## Not in D9

- The agent flagging a rule by itself (Q24 (c)).
- What the debate decides (D5), screens and dialogs (D10b), taking a deleted chat's items out (D10a).

## Must nots

- Never write to memory.
- Never put pasted text, the agent's words or a file's text on the list.
- Never change a running task's prompt.

## For Paril

- **D9-P1 The text in TX,** as planned (package table, D9).
- **D9-P2 `/remember` works from the next task on, not in the running one.** The list is fixed at task start so the provider's cache holds. A user who wants it now says it in the chat as well. Recommended: keep it that way, and say "Noted for the next task" in the chat.

## Choices for the reviewer

Each is written into the rules above with the default given here.

1. **M1.** `/remember` is stored as its own event, not as a user message, so it opens no task and Stage A doesn't read it a second time.
2. **M2.** The box needs a place to keep its text, so it can be checked later. This is one new small file per project.
3. **M4.** Dropping an item isn't a rejection.
4. **SL2.** Newest items first when they don't all fit.
5. **W4.** `/remember` never makes a user-wide item by itself.
6. **M3.** A slot shows words that no debate has judged, also ones a dream would never learn, such as "push without asking". The label and the permission rules are the guard.
