# Spec D10b: the dream screens

**Status:** reviewed by an independent reviewer, 22 Dec 2026; every settled fix is applied and listed under "Settled by the reviewer". Paril approved it on 23 Dec 2026, with the merge of PR 282. He saw every screen's picture and words before the code and settled five points on 27 Dec 2026, listed under "Settled before the code".

**Package:** D10b of V2.5 (issue #141). **Decided design:** [dreams.md](../deep-dives/dreams.md) Q13, Q14, Q16 to Q18, section 17. **Builds on:** [D10a](d10a-note-and-undo.md) (methods), [D9](d9-waiting-list.md) (waiting list), [D7](d7-scores.md), [D6](d6-dream-schedule.md) (status, `/dream now`), M5 (the Memory pages and its rules ES, KB, LD, DR), the UI plan (issues #249 to #270; where they and this spec differ, they win).

## What this package delivers

- The morning note.
- A Dreams page: what needs you, each night, what it learned and why, what it cost, whether it helps, and the three settings.
- The waiting list, `/remember` and `/dream now` in the message box, and the preferences box.
- The consent card.
- What a chat's delete dialog asks about memories.

No new visual language: M5's page, `Card`, tree rows and buttons are used as they are.

**PR:** one, with three areas as commits of their own: CP1 to CP3, WL and PB (message box, waiting list, preferences); CS1, CS2, NT and DP3 (consent, note, the page of one learning); the rest of DP, CS3, CP4, MP and DD (Dreams page, settings, `/dream now`, Memory pages, delete dialog). **Words:** `app/src/model/dreamCopy.ts` holds them all; the ones quoted below are examples of it.

## The message box (CP)

- **CP1** A message that starts with `/remember ` or is `/dream now` is a command. Typing `/` at the start shows the two with one line each. Nothing else starting with `/` is a command, and it is sent as text. `/remember` with nothing after it shows a hint and sends nothing. Commands are in small letters at the very start. In the list, Enter or Tab fills one in and Esc closes only the list. No row is marked at first. A picked `/remember` keeps the user's own "/" as typed, and the letters the app adds count as pasted; D9 W3 lets exactly those pass. Without a chat, `/remember` makes one first; in the onboarding chat it is refused.
- **CP2 `/remember`** sends the typed spans (D9 M1). It shows as a line in the chat: "Noted: <text>", with "See the list". With dreams off or unanswered the line adds "It becomes a memory only when dreams are on" (D9 M6), by the settings of the moment. A refusal shows above the box and keeps the text.
- **CP3 During a run** it works at once and isn't queued behind the message.
- **CP4 `/dream now`** opens the Dreams page with the run on top, or with RU3's words when it can't start.

## The waiting list (WL)

- **WL1** It sits on the project's memory page, above the tree: "Noted, not a memory yet", closed when empty.
- **WL2 Each row:** the text, its state in words, a mark when the agent doesn't see it (with the reason), and one action:

  | State | Words | Action |
  |---|---|---|
  | waits for a dream | Waiting for the next dream, or with dreams off: Waiting until dreams are on | Remove |
  | seen, short of a source | Heard once, waits for another time | Remove |
  | on the bench | Being checked | This is wrong (NT5), since Remove alone wouldn't stop it from going live (D9 M4) |
  | an action habit | Needs you | See it (NT3) |

- **WL3** The list shows also while memory is on hold or can't be read.

## The preferences box (PB)

- **PB1** In project setup and in the project's settings: "How do you like to work?", with "One per line. svapna shows these to the agent from the next task on." It is typed; a pasted line is marked and not sent on until typed (D9 W3).
- **PB2** When a save is refused, every line keeps its place, and the reason stands beside the line that D9 M5 names.

## Consent and settings (CS)

- **CS1 The card** (D10a CO1) is a step of setup: once the key is saved, it stands in the empty new-chat view, never over a chat, until it is answered. In a new project's first chat "Set up checks" comes first, and the card and the morning note wait behind it. It has "Turn on dreams" and "Keep dreams off", and a tick, off at first and later as it is stored, "Keep this PC awake for a dream when it is plugged in". The card also leads the Dreams page for as long as dreams are off, unanswered, or need a yes for another provider (D10a CO5); there "Keep dreams off" shows only while unanswered. Every "on" in the app opens it, and none switches dreams on by itself. Nobody has to answer before the first chat. A press within half a second after the card, or its list of providers, was last drawn sends nothing. The app sends the providers' names that stood on the card.
- **CS2 What it says,** in plain words (D10a CO2): parts of your chats go to your model provider, the ones you already have too (said only when the app's list has any); it happens at night, or in quiet moments and while svapna is open by day; it uses your key, about how much a usual day costs, and the nightly limit; svapna starts with Windows (D6 L1); "Rules come only from words you typed."
- **CS3 The settings** are three, at the foot of the Dreams page (D10b-P2): off, the nightly limit (Q14), and keeping the PC awake (D6 O1). There is no app settings page (issue #262). The models stay in `config.toml`. svapna holds no prices, so the cost is a fixed sentence with its date, for the default model only; for another it gives the usual tokens and "price not known". A raised limit counts from the next night, and the words say so.

## The morning note (NT)

- **NT1 Where and when.** A card on the start screen, or above the message box when a chat is open. It appears when the window opens or comes to the front and there is an unseen note that may be shown (D10a NO7: from 05:00 on the next day), or at that 05:00, so a window left open overnight gets it too. While a permission card or the consent card is there, it waits. It never takes focus and never blocks typing. It is announced once to a screen reader. Tab from the message box reaches it (Shift+Tab changes the mode there), and after an action the focus goes to its next line. Closing it, or "See all", marks it seen.
- **NT2 Contents,** at most 6 lines, then "See all": first what needs you, then learned, being checked, gone, not done. The card holds unseen notes only and leaves out what is no longer true; the foot and the tokens don't count toward the six lines. Titles stand in quotation marks, since a model wrote them. What needs you:

  | Kind (D10a) | Words | Button | Gone when |
  |---|---|---|---|
  | `accept` | "<title>" would let the agent push, merge or publish. It waits for you. | See it | accepted, rejected, or after 30 days |
  | `rootFull` | No room left for "<title>". Group some memories. | Open memory | there is room |
  | `titleTaken` | "<title>" has the name of another memory. | Open memory | one is renamed |
  | `notWorking` | "<title>" was there, and you still had to correct the agent. | Reword | reworded or deleted |
  | `missed` | "<title>" would have helped, but the agent didn't open it. | Reword | the same |
  | `belowLine` | "<title>" is hardly used, and svapna doesn't delete it by itself. | Open memory | used, unpinned or deleted |
  | `codeGone` | The code that "<title>" is about is gone. | Open memory | found again, reworded or deleted |
  | `conflict` | "<title>" and "<title>" don't agree. | Compare | one is changed or deleted |
  | `merge` | "<title>" now holds in all projects. Two copies are left. | See it | the night's note is seen |
  | `secret` | A memory holds something that is now a stored secret. | Open memory | the text is gone |
  | `unchecked` | "<title>" is on hold, and no dream will check it. | Open memory | restored, reworded or deleted |

- **NT3 See it, for an action habit,** opens the learning (DP3). "Accept" stands after the whole text and the words it rests on, so it can't be pressed before they were on screen: it stays off, and says why, until the end of every part was in view while the window was visible. A part that changes since must be seen again. Beside it stands why it waits, when it starts, when it expires (D5 BE7), and that an earlier "Always allow" lets the agent do it without asking.
- **NT4 "Undo this night"** is on the card's foot with the night's date, since it may be days old (D10a UD1), and on that night's page. It opens the preview with its three lists, which says: "What svapna learned that night counts as wrong." When the card shows several nights, the button carries the date of the night that can be undone.
- **NT5 "This is wrong"** opens the text first, never from a title alone. Then comes a dialog built as M5 DR2's, with MP2's words, which also asks what happens to the memories under it (`orphans`). After a user memory made from two project ones, it lists those, with nothing chosen.
- **NT6** Tokens are the last line, in small text, with "ran at the standard price" when that was so.
- **NT7** No Windows notification (Q16). The sidebar's Dreams entry says "needs you" with a number, which waits for the next day like the note. A dot there would mean a finished chat (issue #253).

## The Dreams page (DP)

- **DP1** One entry in the sidebar, under Memory. From top to bottom: the consent card when CS1 says so; what needs you, whole; what is on now; the nights, newest first, each with a one-line result, those without a note too (`dream.runs`); "Is it helping?"; the settings. A night opens as a page of its own, with Back. Esc goes back, unless you are typing.
- **DP2 A night** shows the note in full, then each learning as a row: outcome, title, kind, scope, sources.
- **DP3 Opening a learning** shows why: each source with its day, its words and where they came from ("You typed", "You answered", "Pasted", "From the repository", "svapna saw it"), what spoke for it, what spoke against it, and the reason of the outcome. The two arguments are marked as written by the model; when they are gone or there was no debate, one line says so. One that the user rejected has "Take back" (`dream.dropRejection`, or M4's restore).
- **DP4 What is on now** when a dream runs or waits: the step in words, tokens used of the limit, and "Stop for tonight" (`dream.stop`). Else why none runs (RU3).
- **DP5 Empty:** before the first night, what a dream does in three lines, and "Dream now".
- **DP6 "Is it helping?"** (D8 SH3) is closed at first, and asked for only when opened. One sentence says how many dreams could be compared and that such numbers also move by chance. Then a table: a row for each of the 10 newest full windows, with the day, the project, and both rates before and after, each with its counts ("24 of 30, then 11 of 20"). Below it one line for the windows cut short and those still filling, and one with drops after dreams beside drops on days without one. Where there is too little it says "Too few to tell", and for a project with no tests "No tests to compare". No advice, no button, and nothing told by colour alone.

## On the Memory pages (MP)

- **MP1** A memory a dream wrote shows its score as a number, its confidence in a word, when it was last used, and "Why this score" (`dream.memory`), which lists D7 RP4.
- **MP2** "This is wrong" is a button of its own, for these only; Delete stays in the "More" menu. It says what it means: "svapna stops using this. The text stays in memory's history. It comes back only if you use /remember, or keep saying it."
- **MP3** Marks for stale, fading and not working, in words (M5 KB6), from `dream.marks`. Stale ones stand under a heading of their own, since they aren't in the tree.

## The delete dialog (DD)

- **DD1** When anything rests on the chat, the dialog says so. Memories and waiting items are listed with unticked boxes. What goes anyway is named too: "2 things being checked and 3 noted for later go with it" (D10a CD1). Then what stays (CD6). Trace lines, and what stays in any case, don't count: with nothing else, the dialog is today's.

## Rules for all of it (RU)

- **RU1** Every text from a chat, a model or memory is escaped as M5 ES says, and shown as plain text.
- **RU2** Keyboard, focus and screen readers as M5 KB. Nothing is told by colour alone.
- **RU3** Each view has its loading, empty, error, disconnected and too-many state. When a dream can't start or waits, the page says why and gives a way out:

  | Answer (D6 N3, N5) | Words | Way out |
  |---|---|---|
  | `input` | Waits until you've been away for 10 minutes. With keeping awake off, also: or for tomorrow, while svapna is open. | Dream now |
  | `task` | Waits until the running task ends. | Open the chat |
  | `battery` | Waits for mains power. | Dream now |
  | `memory`, `memoryHeld` | Memory changed outside svapna. Dreams wait until you've looked. | Open memory |
  | `memoryUnavailable` | Memory can't be read. | Open memory (M5's own way out) |
  | `retry` | Something went wrong with the provider. Next try at <time>. | Dream now |
  | `notAnswered`, `off` | Dreams are off. | the consent card |
  | `provider`, `providerNotAgreed` | Your dream model now belongs to <provider>. svapna needs your yes for it. | the consent card |
  | `purge`, `purgeWaiting` | svapna is still removing a deleted chat. | none; it goes on by itself |
  | `capUsed` | This night's limit is used up. A new limit counts from the next night. | change the limit |
  | `idle` | The next dream runs the next night, once you've been away for 10 minutes. With keeping awake off, also: or the next day, while svapna is open. | Dream now |
  | `alreadyRunning` | A dream is running. | shows it |
  | `dreamStateUnavailable` | Dream files can't be read. | "Start dreams fresh" (RU6), and the log button. For a link in the way (D1 `guardFailed`): the folder's path and the log button |

- **RU4** Light, dark and high contrast, from 720x480 to 2560x1440, at 200% text and 125% to 200% Windows scaling (issue #250). At the smallest size each view's main button stays on screen or one Tab away.
- **RU5** No emoji, no praise and no "I learned". svapna says what it did.
- **RU6 "Start dreams fresh"** (D1 SF) opens a dialog built as M5's "Start memory fresh". It says what goes: what was being checked or noted, the scores, the nights, and what you rejected before it was a memory, which may come up once more. It says what stays: every memory and your settings. And it says that the old files are set aside, hold words from your chats, and go with the next chat you delete or after 30 days (D1-P2). The safe button comes first. Tonight's limit then counts as used up.

## Acceptance checks

- **D10b-A1** Each view in each state of RU3, in light, dark and high contrast, by component test and by screenshot for Paril.
- **D10b-A2** `/remember` typed, pasted, during a run, refused, with dreams off; `/rememberx` and `/remember` alone.
- **D10b-A3** The note with one line of each kind of NT2, with 6 and 7 lines, with five nights, closed, and with dreams off; on the start screen, over a chat with a permission card, and in a window that was open all night.
- **D10b-A4** For an action habit with the longest text and 20 sources at 720x480: Accept isn't reachable before the text and the words have been on screen, by mouse, keyboard and screen reader.
- **D10b-A5** Undo with each list empty and full, and of a night a week old.
- **D10b-A6** A learning whose sources hold markup, bidi characters, a fake button and 10,000 characters.
- **D10b-A7** The delete dialog with none, one and 60 memories, and with only things that go anyway.
- **D10b-A8** A run through every view by keyboard only, and by the project's accessibility checks.
- **D10b-A9** A live update while a page is open moves neither focus nor scroll.
- **D10b-A11** "Is it helping?" with no dream, too few, 10 and 11 rows, no tests, a drop, and dream state unavailable.
- **D10b-A12** "Start dreams fresh": the dialog, both buttons, a refusal, and the page after it.
- **D10b-A10** No control of any view switches dreams on without the card.

## Must nots

- Never put a model's words other than a title in the note, and never show them on the Dreams page without saying whose they are.
- Never cover a chat.
- Never tick a box for the user.
- Never let "This is wrong" or Accept act on a title alone.

## For Paril

- **D10b-P1 The words** of every view, in a table with the first PR, with screenshots. The drafts above are only that.
- **D10b-P2 Where the two dream settings live.** You decided on an off switch and a nightly limit "in settings", and later that there is no app settings page.
  - (a) At the foot of the Dreams page. The models stay in the config file.
  - (b) A small settings page after all.
  - **Recommended: (a),** by the planner and the reviewer.
  - **Paril, 23 Dec 2026: (a).** Keeping the PC awake joined them the same day (D6-P1).

## Settled by the reviewer

An independent reviewer, 22 Dec 2026, open to Paril's veto.

- **D10b-G1** Dreams get their own sidebar entry under Memory (DP1).
- **D10b-G2** The note is a card, not a page (NT1).
- **D10b-G3** The card has a real "no" (CS1). Since 23 Dec it is the only one: "Not now" is gone (D10a-S1).
- **D10b-G4** The waiting list sits with the project's memory (WL1).
- **D10b-G5** Only two commands (CP1).
- **D10b-R1** Nothing but the card switches dreams on (CS1), and it says all that a yes means (CS2).
- **D10b-R2** Each thing that needs you has its words, its button and its end (NT2).
- **D10b-R3** Nothing is rejected or accepted from a title alone (NT3, NT5).
- **D10b-R4** Each reason why no dream runs has words and a way out (RU3).

The test author's 32 questions were settled by the planner the same day, inside these rules. Esc goes back on these pages by Paril's decision in issue #254; M5 KB4 still has to follow it.

## Settled before the code

Paril, 27 Dec 2026, on the pictures and the words:

- **D10b-S1** Until dreams are switched on, the app hides the Dreams entry, the card, the note and `/dream now` behind a switch of its own. A static check keeps it equal to the daemon's. `/remember`, its list and the preferences box are there from the start, and then nothing in them speaks of dreams.
- **D10b-S2** "Set up checks" comes before the consent card and the note (CS1).
- **D10b-S3** One pull request (above).
- **D10b-S4** The words, the consent card's among them.
- **D10b-S5** `/remember` picked from the list works (CP1).

Found while building, open to Paril's veto:

- **D10b-B1** The screens needed more from D10a's methods: see "What the screens need" in [D10a](d10a-note-and-undo.md).
- **D10b-B2** A chat that holds only a `/remember` line no longer counts as unused, so svapna doesn't clean it up when the user leaves it. Without this the noted line's source would be lost.
- **D10b-B3** After a memory is deleted or rejected on its own page, the way back leads to the memory list, also when the user hadn't come from there.
- **D10b-B4** "Is it helping?" stands on the Dreams page also before the first night.
