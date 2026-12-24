# Spec UI-3: shared parts, icons, narrow layout and the finished dot

**Status:** approved by Paril on 23 Dec 2026. Base: `a678305`.

**Package:** batch 3 of 4 of the A+ plan's stages 1 and 2 ([plan](https://claude.ai/artifact/57YfnQH7fB4g2RKQGfC9QU)). **Issues:** #249, #235, #250, #253. **Decided design:** Paril's calls on the plan, 22 Dec 2026. **Builds on:** [UI-1](ui1-app-fixes.md), whose screens it turns into shared parts. **Built on it:** V2.4's Memory page ([M5](m5-memory-view.md)), so this merges first.

## What this package delivers

- One button, field, fold, list entry, notice and card, so every screen looks and behaves the same, the Memory page included.
- One icon set, and short, quiet transitions.
- A window that works from 720x480 to 2560x1440 and with text at 200%.
- A dot on a chat that finished while the user was in another.

## Where it lives

`app/src/ui/parts/` (new), `app/src/ui`, `styles.css`, `tokens.css`, `store.ts` (the dot). App only: no Rust, protocol, stored setting or dependency. V2.4's M2 to M4 touch none of it; M5 starts after it.

## Shared parts (SP): #249

- **SP1 The parts.** (The dialogs in `Cards.tsx`, which M5 reuses, stay as they are.) Each is one component with its styles in one place, taken from what the screens use today. A screen no longer styles its own.

  | Part | Kinds | Replaces |
  |---|---|---|
  | Button | primary, secondary, ghost, danger (P2.6 U2); accent for Allow once only | `button` and its classes |
  | Field | one line, many lines, number, choice (a list, or radio buttons in a named group), tick; with label, help, count, error and room for a line below it | `.field`, `.choice`, `.tick` |
  | Fold | a line that opens (tool line, check strip, file) | `.tool-line`, `.gate-strip` |
  | List entry | a line with its own actions | `.glob-row`, `.draft-item` |
  | Notice | text, up to two buttons, an optional dismiss; quiet, needs you or problem, with the matching screen-reader role | `.notice`, `.banner`, UI-1's one-liners |
  | Menu | UI-1 LY5's, as it is | the chat menu, the mode menu |
  | Panel, a card in the page | quiet, needs you, problem | `.gate-card`, `.setup-card`, `.task-confirm`, the held and unreadable cards |

- **SP2 Card weights.** Quiet: a thin neutral edge (setup card). Needs you: a stronger neutral edge (gate, review, held settings, a confirmation inside the page). Problem: a red edge, and a title that already says so in words (unreadable settings). The accent stays on the live permission card alone, which keeps its own look. Dialogs keep theirs.
- **SP3 Headings.** Three sizes everywhere: page title, section, group. Settings, the review card and the Memory page use the same three. They are looks only: heading levels stay as UI-1 LY4 sets them.
- **SP4 Same look, by design.** Moving a screen onto the parts changes no behaviour, string, key or focus rule. Differences the parts bring (an edge, a gap) are listed in the pull request with before and after shots.
- **SP5 One way in.** A test fails when a `.tsx` file outside `parts/` holds a `<button`, `<input`, `<textarea` or `<select` element, or when a rule in `styles.css` outside the parts' block selects one of those elements. Exceptions are listed in the test with a reason: `Markdown.tsx`; the composer's text box, which draws pasted chips; and the key card's input, which must never pass through the window's state (P1.6 S8, N3).
- **SP6 Not a library.** Only kinds a screen uses today or M5's spec names. No theme switch, no story pages, no new package.

## Words for actions (WL)

One word per action, checked in review, not by a test. A new string uses this list. Actions not listed here keep their words, and so do the Memory page's, which Paril approved with M5.

| Word | Means |
|---|---|
| Save, Discard changes | keep or drop unsaved edits on a page |
| Remove | take an entry out of a list |
| Delete | erase a chat or a memory |
| Discard | put a task's files back as they were |
| Stop | end what is running |
| Mark done, Close task | end a task, with or without its work |
| Bring back, Keep in the private copy | what happens to a task's changes |
| Cancel | back out of a question; nothing happens |
| Close | leave a form or a dialog |
| Dismiss | hide a notice |
| Open | go to a page |
| Show | unfold or bring into view, in place |
| Review | open a draft to decide on it |
| Skip, Not now | say no for now |

## Icons and motion (IC): #235

- **IC1 Lucide** (Paril), only the icons used, copied into one file as components, with Lucide's licence text kept in the built app, where a test finds it. No package. The set: settings, plus, chevron right, chevron down, x, ellipsis, check, panel-left, and from M5 (PG1) book-open. They replace `⚙ + ▸ ▾ × ⋯ ✓` and nothing else.
- **IC2** 16 px at normal text size and growing with the text, a 1.5 px line, the text's own colour. An icon beside words is hidden from screen readers; an icon alone in a button keeps the button's label and tooltip.
- **IC3 Motion.** Closing is instant. As in P2.6, only opacity and position animate, and nothing does while the window is hidden.
  - A menu fades in over 120 ms when it opens. A fold's content fades in; its height doesn't animate.
  - A card or notice in the chat fades in over 120 ms, once, when its event arrives live. Scrolling back, reconnecting and changing chats never repeat it (amends P2.6's "never on virtualised rows", for that one time).
  - The sidebar slides over 200 ms in a narrow window only. In a wide one it appears at once.
- **IC4 Never in the way.** A press works from the first frame. No motion on streamed text, on rows drawn by scrolling, on replay or when a chat opens. None at all under reduced motion. A fold's own line stays where it is while the fold opens.

## Narrow layout (NL): #250

- **NL1 When.** The layout is narrow when the chat beside the sidebar would be under 40 times the text size (560 px at normal size, so a window under 820 px). It is computed from the window's width, the sidebar's width and the text size as drawn, so larger text counts too. The sidebar's width grows with the text, and in a narrow window it always leaves at least 48 px of the chat to click.
- **NL2 The sidebar slides over** (amends UI-1 SB2 for narrow windows). In a narrow window the sidebar starts hidden, and UI-1's button or Ctrl+B slides it over the chat, which keeps its full width under a dimmed layer.
  - It has its own Close button. That, Ctrl+B, Esc, a click outside, or any press in it that changes the main view closes it.
  - Focus moves to the open chat's row, to its group's head when the group is folded, or to New chat when no chat is open. Closing gives focus back, or to P2.6 U3's fallback when that place is gone; choosing a chat follows the chat-open rule.
  - Esc closes the topmost thing only: a dialog, then a menu, then the sidebar. It never stops an answer or leaves the page under it.
- **NL2a What's under it is off.** While it is open, the page and the status line under it are inert: Tab stays in the sidebar, Y, A, N and T stand down as for an open dialog (P2.6 U3), and Ctrl+S does nothing. A covered permission card can't be answered by a key. Announcements still speak. When a press opens or closes it, the rest of that double click presses nothing (24 Dec 2026).
- **NL3** Growing back to a wide window removes the dimmed layer, and the sidebar is as the user last left it there, shown if they never touched it. Shrinking to a narrow one hides it, with UI-1 SB3's focus rule. Nothing is stored.
- **NL4 Pass mark** (Paril's plan). From 720x480 to 2560x1440, with text at 100% and 200%: the message box, Stop or Send, and each page's main button are wholly in view, and no page scrolls sideways. Text at 200% means the root text size doubled. Windows scaling of 125%, 150% and 200%, and whether Windows' own Text size setting reaches the window at all, are checked once by hand in the real window; what fails there comes to Paril.
- **NL5 What gives way.** In a low window, in this order: the start text, the header's workspace line (its details stay behind its toggle), the composer's extra rows. Then waiting messages and notices above the composer share one area that scrolls, with Stop outside it. On settings and the draft form the heading and the section links scroll away and the save bar stays; settings keeps Back above what scrolls, with a line from edge to edge, as the Memory page does (M5a, issue 295). In a narrow window the status line drops its usage figures, then the version, then shortens the data folder's name; each stays in a tooltip. Cards in the page and dialogs are never taller or wider than the space they have, and scroll inside.
- **NL5a The permission card in a low window** (NL-P1 (c), Paril, 23 Dec). When a permission card is taller than the chat's visible area and the chat was at its end, the chat scrolls to the card's top, not its end; a chat scrolled elsewhere keeps its place (UI-1 MO2, PL1). Its content scrolls, and its buttons stay pinned at its bottom edge with the line that says what Always allow would write, whole, in a box of its own that scrolls after two lines. When that would leave fewer than four lines for the reason and the command, nothing is pinned and the whole card scrolls (amends NL4 for that case).
- **NL6** Code, diffs and tables scroll in their own box. Long words and paths wrap.

## Finished dot (FD): #253

- **FD1** When a run ends in a chat that isn't the one shown in the main pane, its sidebar row gets a small neutral dot, with "finished" in the row's name for screen readers, before the title and apart from it. With settings, the form or Memory showing, no chat is shown, so every one counts.
- **FD2** Only a live change this window saw counts: from running, in this same connection, to plain idle. `chat.list` never sets a dot. A chat that stops, waits for the user or starts again has its pill and no dot, and none comes back later.
- **FD3** Opening the chat clears it, and so do a new run and the chat's deletion. It survives a short reconnect. It lives in this window's memory only: after a restart there is none.
- **FD4** Not coloured with the accent, not counted, never announced or a notification.

## Coding order

1. SP and WL, screens one at a time: settings and draft form, then cards, then notices. Two pull requests.
2. IC, one pull request.
3. NL and FD, one pull request.

## Not in UI-3

Resizing the sidebar, remembering any window state, themes, density settings, search (#267 to #270 are parked).

## Must nots

- **N1** No screen loses a label, a heading level, a key, an escaping rule or a focus rule by moving to a part. The provider key never enters the window's state.
- **N2** The accent appears on nothing but the live permission card.
- **N3** No motion delays, hides or moves something the user is about to press.
- **N4** Nothing is stored.

## Acceptance checks

- **A1** Every existing app test passes unchanged, apart from ones that name a replaced class or a replaced sign.
- **A2** SP5's test, with a planted offender.
- **A3** IC4: with reduced motion no transition runs; a card's button pressed in its first frame works; opening a 200-turn chat animates nothing; a card scrolled out and back, a reconnect and a change of chat animate nothing; the licence text is in the built app.
- **A4** NL4 for every page and card state at the listed sizes, in the browser, with two waiting messages, a notice, a dialog and the open sidebar among them; NL5a's two cases.
- **A5** NL2 by mouse and keys, with an answer running; a resize across the limit with the sidebar open, hidden and never touched; `a` pressed with a permission card under it answers nothing; Esc over a menu and a dialog in the sidebar; a folded group; Ctrl+B and Ctrl+S.
- **A6** FD1 to FD3, with a stop, an error, a waiting card answered in another window, a run that ends while disconnected, a finish while settings show, and a chat titled "finished".

## Proposed copy

| Id | Text |
|---|---|
| FD-1 | finished (read by screen readers only) |

No shipped string changes to fit the word list. If the coder finds one that should, it comes to Paril first.

## Calls for Paril (answered 23 Dec 2026 with the recommended option)

- **NL-P1 The permission card in a low window**, one where the card is taller than the chat's visible area. (a) Its buttons stay in view and everything else on it scrolls: quick, but the reason or the rule can be out of sight as you press. (b) As today: you scroll to the buttons. (c) As (a), but the card opens at its top, and the line saying what Always allow would write stays beside the buttons. When too little of the command would show, it goes back to (b). Recommended: (c).
- **WL-P1 The words.** The word list for new strings, and FD-1. Recommended: approve both.

## Choices Fable settled, for Paril's veto

SP2's weight for each card; the word list as a rule for new strings; IC1's eight icons and IC2's size; IC3's times; NL1's limit; NL2 starting hidden in a narrow window; NL5's order; FD1 to FD4.
