# Spec D10b: the dream screens

**Status:** draft, 22 Dec 2026, for an Opus review at maximum effort. No code starts before V2.4 is merged and Paril approves this spec. Paril reviews the words and sees screenshots before the merge.

**Package:** D10b of V2.5 (issue #141). **Decided design:** [dreams.md](../deep-dives/dreams.md) Q13, Q16 to Q18, section 17. **Builds on:** [D10a](d10a-note-and-undo.md) (methods), [D9](d9-waiting-list.md) (waiting list), [D8](d8-is-it-helping.md), [D7](d7-scores.md), M5 (the Memory pages and its rules ES, KB, LD), the UI plan's components (issues 249 to 270).

## What this package delivers

- The morning note.
- A Dreams page: each night, what it learned and why, and what it cost.
- The waiting list, `/remember` and `/dream now` in the composer, and the preferences box.
- The consent card and the settings.
- What a chat's delete dialog asks about memories.

No new visual language: M5's page, `Card`, tree rows and buttons are used as they are.

**PRs:** PR1 is CP, WL and PB (composer, waiting list, box). PR2 is CS and NT (consent, settings, note). PR3 is DP and DD (Dreams page, delete dialog).

## The composer (CP)

- **CP1** A message that starts with `/remember ` or is `/dream now` is a command. Typing `/` at the start shows the two with one line each. Nothing else starting with `/` is a command, and it is sent as text.
- **CP2 `/remember`** sends the typed spans (D9 M1). It shows as a line in the chat: "Noted for the next task: <text>", with "See the list". A refusal shows above the composer and keeps the text.
- **CP3 During a run** it works at once and isn't queued behind the message.
- **CP4 `/dream now`** opens the Dreams page with the run on top. When dreams aren't answered, the consent card comes first.

## The waiting list (WL)

- **WL1** It sits on the project's memory page, above the tree: "Waiting to be confirmed", closed when empty.
- **WL2 Each row:** the text, its state in words ("Waiting for tonight", "Seen, needs one more mention", "Being checked", "Needs you"), a mark when the agent doesn't see it (with the reason), and Remove.

## The preferences box (PB)

- **PB1** In project setup and in the project's settings: "How do you like to work?", with "One per line. svapna shows these to the agent from the next task on." It is typed; a pasted line is marked and not sent on until typed (D9 W3).
- **PB2** Lines that are refused keep their place, with the reason beside them.

## Consent and settings (CS)

- **CS1 The card** (D10a CO1) shows in the empty new-chat view, never over a chat. It has "Turn on dreams", "Not now" and "Never". "Never" is the answer no; "Not now" is no answer.
- **CS2 Settings** gain a "Dreams" group: on or off, the nightly limit with its cost in words, the two models, start with Windows, and a link to the Dreams page.

## The morning note (NT)

- **NT1** A card above the composer on the first open of the day, when there is an unseen note. It never takes focus and never blocks typing. It can be closed; closing marks it seen.
- **NT2 Contents,** at most 6 lines, then "See all": first what needs the user, then learned, being checked, gone, not done. A line has its own action where there is one: Accept, This is wrong, Reword, See it.
- **NT3 Accept** for an action habit shows the memory's whole text and the user's words it rests on, before the button.
- **NT4 "Undo last night"** is on the card's foot and opens D10a's preview with its three lists.
- **NT5** Tokens are the last line, in small text, with "ran at the standard price" when that was so.
- **NT6** No Windows notification (Q16). The sidebar's Dreams entry has a dot while something needs the user.

## The Dreams page (DP)

- **DP1** One entry in the sidebar, under Memory. Left: the nights, newest first, with a one-line result. Right: the chosen night.
- **DP2 A night** shows the note in full, then each learning as a row: outcome, title, kind, scope, sources.
- **DP3 Opening a learning** shows why: each source with its day, its words and where they came from ("You typed", "You answered", "Pasted", "From the repository"), what spoke for it, what spoke against it, and the reason of the outcome. The two arguments are marked as written by the model.
- **DP4 What is on now** when a dream runs or waits: the step in words, tokens used of the limit, "Stop". When none runs, why not ("Waits until you've been away for 10 minutes").
- **DP5 "Is it helping?"** D8's table, with its counts, closed by default.
- **DP6 Empty:** before the first night, what a dream does in three lines, and "Dream now".

## On the Memory pages (MP)

- **MP1** A memory a dream wrote shows its score as a bar with a number, its confidence in a word, when it was last used, and "Why this score", which lists D7 RP4.
- **MP2** "This is wrong" beside Delete, for these only. It says what it means: "svapna forgets this and needs three new mentions before it brings it up again."
- **MP3** Marks for stale, fading and not working, in words (M5 KB6).

## The delete dialog (DD)

- **DD1** When memories or waiting items rest on the chat, the dialog lists them with unticked boxes, and says what goes anyway and what stays (D10a CD6). With none, the dialog is today's.

## Rules for all of it (RU)

- **RU1** Every text from a chat, a model or memory is escaped as M5 ES says, and shown as plain text.
- **RU2** Keyboard, focus and screen readers as M5 KB. Nothing is told by colour alone.
- **RU3** Each view has its loading, empty, error, disconnected and too-many state.
- **RU4** Light and dark, 125% to 200% scale, and a window 640 pixels wide.
- **RU5** No emoji, no praise and no "I learned". svapna says what it did.

## Acceptance checks

- **D10b-A1** Each view in each state of RU3, in light and dark, by component test and by screenshot for Paril.
- **D10b-A2** `/remember` typed, pasted, during a run, refused; `/rememberx` and `/remember` alone.
- **D10b-A3** The note with one line of each kind, with 6 and 7 lines, with five nights, closed, and with dreams off.
- **D10b-A4** Accept can't be pressed before the text and its sources are on screen.
- **D10b-A5** Undo with each list empty and full.
- **D10b-A6** A learning whose sources hold markup, bidi characters, a fake button and 10,000 characters.
- **D10b-A7** The delete dialog with none, one and 60 memories.
- **D10b-A8** A run through every view by keyboard only, and by the project's accessibility checks.
- **D10b-A9** A live update while a page is open moves neither focus nor scroll.

## Must nots

- Never put a model's words in the note, and never show them on the Dreams page without saying whose they are.
- Never cover a chat.
- Never tick a box for the user.

## For Paril

- **D10b-P1 The words** of every view, in a table with the first PR, with screenshots. The drafts above are only that.

## Choices for the reviewer

1. **DP1.** Dreams get their own sidebar entry under Memory, since a tab inside a project's memory would hide a night that touched several projects.
2. **NT1.** The note is a card above the composer, not a page of its own.
3. **CS1.** Three buttons, so that "Never" is a real answer and the card doesn't come back.
4. **WL1.** The waiting list sits with the project's memory, not on the Dreams page.
5. **CP1.** Only two commands. A palette of more waits.
