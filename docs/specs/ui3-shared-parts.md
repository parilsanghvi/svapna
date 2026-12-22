# Spec UI-3: shared parts, icons, narrow layout and the finished dot

**Status:** planner draft, not yet approved by Paril. Base: `a678305`.

**Package:** batch 3 of 4 of the A+ plan's stages 1 and 2 ([plan](https://claude.ai/artifact/57YfnQH7fB4g2RKQGfC9QU)). **Issues:** #249, #235, #250, #253. **Decided design:** Paril's calls on the plan, 22 Dec 2026. **Builds on:** [UI-1](ui1-app-fixes.md), whose screens it turns into shared parts. **Built on it:** V2.4's Memory page ([M5](m5-memory-view.md)), so this merges first.

## What this package delivers

- One button, field, fold, list entry, notice and card, so every screen looks and behaves the same, the Memory page included.
- One icon set, and short, quiet transitions.
- A window that works from 720x480 to 2560x1440 and with text at 200%.
- A dot on a chat that finished while the user was in another.

## Where it lives

`app/src/ui/parts/` (new), `app/src/ui`, `styles.css`, `tokens.css`, `store.ts` (the dot). App only: no Rust, protocol, stored setting or dependency. V2.4's M2 to M4 touch none of it; M5 starts after it.

## Shared parts (SP): #249

- **SP1 The parts.** Each is one component with its styles in one place, taken from what the screens use today. A screen no longer styles its own.

  | Part | Kinds | Replaces |
  |---|---|---|
  | Button | primary, secondary, ghost, danger (P2.6 U2); accent for Allow once only | `button` and its classes |
  | Field | text, number, choice, tick; with label, help, count and error tied to it | `.field`, `.choice`, `.tick`, the key card's input |
  | Fold | a line that opens (tool line, check strip, file) | `.tool-line`, `.gate-strip` |
  | List entry | a line with its own actions | `.glob-row`, `.draft-item` |
  | Notice | one line, an optional button, an optional dismiss | `.notice`, `.banner`, UI-1's one-liners |
  | Card | quiet, needs you, problem | `.gate-card`, `.setup-card`, `.task-confirm`, the held and unreadable cards |

- **SP2 Card weights.** Quiet: a thin neutral edge (setup card, a proposal). Needs you: a stronger neutral edge (gate, review, held settings, a confirmation). Problem: a red edge, and a title that already says so in words (unreadable settings, a stopped daemon). The accent stays on the live permission card alone, which keeps its own look. Dialogs keep theirs.
- **SP3 Headings.** Three sizes everywhere: page title, section, group. Settings, the review card and the Memory page use the same three.
- **SP4 Same look, by design.** Moving a screen onto the parts changes no behaviour, string, key or focus rule. Differences the parts bring (an edge, a gap) are listed in the pull request with before and after shots.
- **SP5 One way in.** A test fails when a `.tsx` file outside `parts/` holds a `<button`, `<input`, `<textarea` or `<select` element, or when a rule in `styles.css` outside the parts' block selects one of those elements. Exceptions are listed in the test with a reason (`Markdown.tsx`).
- **SP6 Not a library.** Only kinds a screen uses today or M5's spec names. No theme switch, no story pages, no new package.

## Words for actions (WL)

One word per action, checked in review, not by a test. A new string uses this list. Shipped strings that differ are in the copy table; actions not listed here keep their words.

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

- **IC1 Lucide** (Paril), only the icons used, copied into one file as components, with Lucide's licence text shipped in the app. No package. The set: settings, plus, chevron right, chevron down, x, ellipsis, check, panel-left. They replace `⚙ + ▸ ▾ × ⋯ ✓` and nothing else.
- **IC2** 16 px, 1.5 px line, the text's own colour, growing with the text. An icon beside words is hidden from screen readers; an icon alone in a button keeps the button's label and tooltip.
- **IC3 Motion.** A card, notice or menu fades in over 120 ms, only when its event arrives live. A fold's content fades in and its height doesn't animate. The sidebar slides over 200 ms. Closing is instant. (Amends P2.6's "never on virtualised rows", for a live arrival only.)
- **IC4 Never in the way.** A press works from the first frame. No motion on streamed text, on rows drawn by scrolling, on replay or when a chat opens. None at all under reduced motion. The chat's scroll position holds while a fold opens.

## Narrow layout (NL): #250

- **NL1 When.** The layout is narrow when the chat beside the sidebar would be under 40 times the text size (560 px at normal size, so a window under 820 px). It is measured from the window and the text size, so zoom and larger text count too.
- **NL2 The sidebar slides over.** In a narrow window the sidebar starts hidden, and UI-1's button or Ctrl+B slides it over the chat, which keeps its full width under a dimmed layer. Choosing a chat, Esc, a click outside, or the button closes it. Focus moves to the open chat's row, or to New chat when none is open; Esc and the button give it back, and choosing a chat follows the chat-open rule. Any press in it that changes the main view closes it. That Esc never stops an answer.
- **NL2a What's under it is off.** While it is open, the chat under it is inert: Tab stays in the sidebar, and Y, A, N and T stand down as for an open dialog (P2.6 U3). A covered permission card can't be answered by a key.
- **NL3** Back in a wide window, the sidebar is as the user last left it there. Nothing is stored.
- **NL4 Pass mark** (Paril's plan). From 720x480 to 2560x1440, with text at 100% and 200%: the message box, Stop or Send, and each page's main button are wholly in view, and no page scrolls sideways. Text at 200% means the root text size doubled. Windows scaling of 125%, 150% and 200%, and whether Windows' own Text size setting reaches the window at all, are checked once by hand in the real window; what fails there comes to Paril.
- **NL5 What gives way first.** In height: the start text, the header's workspace line (its details stay behind its toggle), then the composer's extra rows. In width: the status line's usage figures, then the header's path. Cards scroll inside themselves.
- **NL5a The permission card in a low window** (NL-P1, for Paril). Recommended: it opens at its top, its content scrolls, and its buttons stay pinned at its bottom edge with the line that says what Always allow would write.
- **NL6** Code, diffs and tables scroll in their own box. Long words and paths wrap.

## Finished dot (FD): #253

- **FD1** When a run ends in a chat that isn't the one shown in the main pane, its sidebar row gets a small neutral dot, with "finished" in the row's name for screen readers. A row that waits, is working or shows "stopped" shows its pill instead.
- **FD2** Opening the chat clears it; so does a new run. It lives in this window's memory only: after a restart there is none.
- **FD3** Only a run this window saw end counts, so a reconnect or a first load marks nothing.
- **FD4** Not coloured with the accent, not counted, never a notification.

## Coding order

1. SP and WL, screens one at a time: settings and draft form, then cards, then notices. Two pull requests.
2. IC, one pull request.
3. NL and FD, one pull request.

## Not in UI-3

Resizing the sidebar, remembering any window state, themes, density settings, search (#267 to #270 are parked).

## Must nots

- **N1** No screen loses a label, a key, an escaping rule or a focus rule by moving to a part.
- **N2** The accent appears on nothing but the live permission card.
- **N3** No motion delays, hides or moves something the user is about to press.
- **N4** Nothing is stored.

## Acceptance checks

- **A1** Every existing app test passes unchanged, apart from ones that name a replaced class.
- **A2** SP5's test, with a planted offender.
- **A3** IC4: with reduced motion no transition runs; a card's button pressed in its first frame works; opening a 200-turn chat animates nothing; a card scrolled out and back animates nothing.
- **A4** NL4 for every page and card state at the listed sizes, in the browser.
- **A5** NL2 by mouse and keys, with an answer running; a resize across the limit with the sidebar open, hidden and never touched; `a` pressed with a permission card under it answers nothing.
- **A6** FD1 to FD3, with a stop, an error, a waiting card, a reconnect and two finishes.

## Proposed copy

| Id | Text |
|---|---|
| FD-1 | finished (read by screen readers only) |
| WL-1 | UI-1's HC-2 becomes "Show the changes" (and "Show the problem"), since "See" isn't in the list |

The first pull request lists every other shipped string that differs from the word list, for Paril, before it changes any.

## Calls for Paril

- **NL-P1 The permission card when the window is low.** (a) Its buttons stay in view and everything else on it scrolls: quick, but the reason or the rule can be out of sight as you press. (b) As today: you scroll to the buttons. (c) As (a), but it opens at its top, and the line saying what Always allow would write stays pinned beside the buttons. Recommended: (c).

## Choices Fable settled, for Paril's veto

SP2's weight for each card; the word list as a rule for new strings; IC1's eight icons and IC2's size; IC3's times; NL1's limit; NL2 starting hidden in a narrow window; NL5's order; FD1 to FD4.
