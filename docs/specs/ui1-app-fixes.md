# Spec UI-1: stage 1 fixes that touch only the app

**Status:** approved by Paril on 23 Dec 2026, with every recommendation under "Calls for Paril" (HC-P1 (a), SB-P1 (a), SB-P2 yes, UI-P1 as written, ORD-P1 (a)). Reviewed by Fable (twice) and by an independent model. Base: `a678305`.

**Package:** batch 1 of 4 of the A+ plan's stages 1 and 2 ([plan](https://claude.ai/artifact/57YfnQH7fB4g2RKQGfC9QU)). **Issues:** #221, #223 to #234, #72. **Decided design:** Paril's answers of 22 Dec 2026, quoted in each issue. **Builds on:** [O9](o9-app.md), [P2.6](p2.6-app.md), [P1.6](p1.6-app.md), [A4](a4-auto-app.md).

## What this package delivers

- Stop stays on screen whatever is queued.
- What needs the user is easy to find: failed checks, added lines, changes that loosen a guard, a card that scrolled away.
- The chat is easier to work in: a composer that grows, a mode menu, Copy buttons, a sidebar that hides, a start screen.
- Settings have a way back, Ctrl+S and a section list.

## Where it lives

- `app/src/ui`, `app/src/model`, `app/src/styles.css`, `app/src/tokens.css`, `app/preview`, `app/src/tests`, `scripts/tests/ui-shots.mjs`. Nothing else.
- No Rust, no protocol change, no new method, Tauri command, file, stored setting, poll or dependency (O9 L2, L4, N9). So it takes no cargo slot, and V2.4's M2 to M4 touch none of its files but the generated types, which it only reads.
- V2.4's M5 (the Memory page) edits `App.tsx`, `Chrome.tsx`, `Tasks.tsx`, `Rows.tsx`, `store.ts` and `copy.ts` too. It starts after both UI stages, so it builds on this.

## Layout (LY): #221, #234, #72

- **LY1 The pane never grows past the window.** `.main` gets `min-width: 0` and `.app`'s second column `minmax(0, 1fr)`. With a queued message of 200 characters with no spaces, and with a folder path of 200 characters, at 720, 1000 and 1440 px wide: the page has no sideways scroll, and Stop, Edit and Remove lie wholly inside the window. The header's path is cut with an ellipsis; its full text is in the tooltip, through the plain-text escape (`escape.ts`).
- **LY2 One column.** The left and right edges of the chat header's content are within 1 px of the chat column's (`--content-width`, centred), at 1000 and 1440 px wide. The same holds for the settings save bar and the draft form's bar against their page's column. The status line stays at the window's edge: it belongs to the window, not to the chat.
- **LY3 Build id.** The status line shows `daemon <version>`; the build id moves to that text's tooltip.
- **LY4 Headings.** Each main view has exactly one level 1 heading: the chat's title, the settings page's, the form's, NC-1 on the start screen, or the deleted chat's line. The chat's is for screen readers only where nothing shows it. Each card and each task divider's title is level 2. A heading in a model's answer renders two levels lower, and never below level 6, so the model's words never outrank svapna's.
- **LY5 Menus.** One small menu component serves a chat's menu and MO's mode menu: Up, Down, Home and End move, past disabled items; Enter and Space choose. It opens on the checked item, or the first enabled one, or on the menu itself when none is.
  - Esc closes it and gives focus back to what opened it: the button, or the chat's row. That Esc goes no further, so it never stops an answer. A click outside closes it; focus goes to what was clicked, or to what opened the menu if that takes none. Tab and Shift+Tab close it and give focus back to what opened it; Shift+Tab changes no mode.
  - An open menu counts as open for P2.6 P3, so Y, A, N and T answer nothing meanwhile.
- **LY6 Tables.** A Markdown table's header is left-aligned, unless the table sets that column's alignment.
- **LY7 Scrollbars.** Every scrolling area uses standard CSS: `scrollbar-width: thin` and `scrollbar-color` with CO1's field colour on a clear track. The chat keeps `scrollbar-gutter: stable`, so text doesn't shift when the bar appears. Under Windows high contrast the system's colours win. (#72 points to a screenshot in the project chat, which this spec was not checked against; the pull request's shots are for Paril to compare.)

## Colour (CO): #225, #226

- **CO1 Field edges.** A new token, `--border-field`: `#85827b` light, `#86837b` dark. Used for text boxes of one line or many, number boxes, choice boxes, the composer's box and the key card's input. It gives at least 3:1 on every background a field sits on (measured: 3.5 or more on white, panel, dark and raised). Other borders stay as they are.
- **CO2 Placeholders** use `--muted` at full opacity (5.5:1 light, 6.2:1 dark).
- **CO3 Accent.** The "working" and "resuming" pills and links in answers take the normal text colour. Links keep their underline. After this the accent appears on the live permission card and nowhere else, and `--accent-text` goes.
- **CO4 Added lines.** A new token, `--added`: `#2b6a3a` light, `#7fc18b` dark, at least 4.5:1 on the diff's background. Used for added lines in the review card, the ask card and a script's diff. The `+` and `-` signs stay, so colour is never the only sign.
- **CO5 The app's own controls follow the theme.** The page declares `color-scheme: light dark`, so tick boxes, radio buttons and scrollbars are drawn dark in dark mode. Without it an unticked box is solid white there and looks ticked, also in the form where commands are approved. Light mode doesn't change. (Added 23 Dec 2026, found in the review of the Memory page's picture.)

## Review card and task divider (RV): #223

- **RV1 Strip results.** Each item of a check strip (O9 G10) is drawn by its result:

  | Result | Drawn as |
  |---|---|
  | passed, done | muted, as today |
  | failed, timed out, couldn't start, not done, still not done | danger colour, semibold |
  | not run (declined), not sure, couldn't run, stopped, a result this window doesn't know | text colour, semibold |

  The words don't change. In the opened list (G11), a check's line follows the same table by its own result. "No checks ran" and "after 2 failed runs" aren't results: they stay muted and don't count for RV3.
- **RV2 git's header lines** (amends O9 V4). A file's header runs from a line that starts `diff --git ` at column 0, or from the text's start, to that file's first `@@` line. In a header, lines that start `diff --git `, `index `, `--- ` or `+++ ` are hidden. Every other header line stays, such as `old mode`, `new mode`, `new file mode` and `rename from`: they are changes. If hiding would leave a file with no line at all, all its lines show. Header lines keep O9 V4's plain look, never CO4's. No line of a hunk is ever hidden.
- **RV3 The tick** (since P2.6 T1a, a settled task is a folded line without a tick; amends P2.6's UI fix round U7). A divider shows "✓" only when all three hold; otherwise the title stands alone:
  - its title isn't "Closed as abandoned";
  - no result on its strip is in RV1's lower two rows;
  - its changes are where they belong: brought back, kept in the private copy by the user, or there were none. So no tick shows beside "Waiting for your review below", "Not brought back yet", "Not brought back", or a held or failed Bring back (P2.8).

  It follows the live state. A discarded task's line has none, as today.
- **RV4 Groups.** The card's parts are, in O9 V's order: header, reasons, sections, tasks, buttons, with one gap size between them (checked by the pull request's shots only). With two or more tasks, each task's part starts with RV-1.
- **RV5 Whose words.** Under "The agent says:" and "The completion judge says:", the label uses `--muted`, and the text is indented behind a `--border` line. On the divider too. Order and escaping don't change (O9 E1, E2).
- **RV6** The reasons keep their full lines (Paril).

## Changed settings (HC): #224

- **HC1 In a chat, one line** (amends O9 H2 and F2). Above the composer, the held card becomes HC-1 with the button HC-2; for `unreadable`, HC-3 with HC-2. The button opens the project's settings page, where the card leads. The draft form shows the same line at its top in place of the card; its ticks and edits are kept for when the user comes back to it (SP1). In an onboarding chat the line sits above O9 B-2's line.
- **HC2 The list of changes and Acknowledge** show on the settings page only.
- **HC3 Not twice** (amends O9 H2). While HC1's line or the settings page's card shows for a project, the status line leaves out H-9 and its button for it. Every other held project keeps its line.
- **HC4 Size.** The settings page's card has the column's edges (LY2). Its list scrolls inside the card once it passes half the window's height, so Acknowledge is always reachable. With more than one change, the card's first line says how many there are and how many are marked (HC-6), so none is acknowledged unseen (O9 H3). A check counts once.
- **HC5 Marks** (new). Each change that can loosen a guard carries HC-4, and each that adds something svapna runs by itself carries HC-5. Marked groups come first; inside each part the order is O1 H6's (amends O9 H3's order). A check's entries, those with the same layer, name and kind of change, stay together. They carry the marks of all of them, once, on the check.

  | Change | HC-4 "can loosen a guard" | HC-5 "runs without asking" |
  |---|---|---|
  | Check added | | yes |
  | Check removed | yes | |
  | Check's command or folder changed | yes | yes |
  | Install command added or changed | | yes |
  | Test files, Check config or Critical paths: an entry removed | yes | |
  | Completion criteria changed or removed | yes | |
  | Review minimum lowered (Wait until I open, Wait for my click, Bring back on its own) | yes | |
  | Default mode moved towards Auto (Ask, Accept edits, Auto) | yes | |
  | Ignored files to copy: an entry added | yes | |
  | Gate retries, When checks keep failing, a time limit, the checks' order, and any change the other way | | |
  | A field, value or change this window doesn't know | yes | |

  For the install command and the criteria, from empty is added, to empty is removed, and anything else is changed. A mark is words beside the change, never colour alone. Marks and order come from pure functions with no I/O. A mark warns; no mark isn't a promise, and nothing on the page says so.

## Settings page (SP): #227

- **SP1 Back.** A Back button leads the header. It returns to what was open before the page: the chat, the draft form as it was left, or the start screen; if that chat, or the draft's chat, is gone, the start screen. A memory page counts as what was open before (M5 PG3). Going from one project's settings to another's keeps the first return place. Focus goes to the view's heading; in a chat, focus goes where it goes when a chat opens.
- **SP2 Esc** does what Back does. A held key's repeats, and Esc with a modifier, do nothing. An Esc that closes an open list, menu, confirmation or dialog, or that ends a text composition, does only that. While focus is in a text field, of one line or many, or a number field, Esc does nothing, as on the Memory page (#254). The press that leaves the page never also stops a running answer.
- **SP3 Nothing is lost.** Leaving keeps unsaved edits, as O9 S7 already says, so neither asks.
- **SP4 Ctrl+S** does what Save does, its checks and its focus on the first problem included. When Save is disabled, a dialog is open or the key repeats, it does nothing. On the draft form Ctrl+S does nothing: it never accepts. The browser's own Ctrl+S never opens, anywhere in the window.
- **SP5 Section list.** Under the title, one row of links: Checks, Review, New chats, Rules (the sections' own names). It stays in place while the page scrolls. A press scrolls to the section and moves focus to its heading, which stays clear of the row. A section that isn't shown (O9 S3) has no link.

## Draft settings form (DF): #228

- **DF1 Tick all.** Test files, Check config and Critical paths each get one button beside their heading when they have two or more suggestions. It reads DF-1 and ticks that list's suggestions and nothing else; when all are ticked it reads DF-2 and unticks them. Nothing starts ticked (O9 F3).
- **DF2 One tick each** for checks and the install command (Paril), and for Ignored files to copy: a listed `.env` comes within reach of any code the agent writes.
- **DF3 Skip asks first** when anything on the form is ticked, edited or added, or otherwise differs from how it opened (an entry removed, the criteria, a value under More settings), with P2.6 T4's confirmation (DF-3 to DF-6; the safe button has focus). With nothing to lose it doesn't ask. Close asks the same way: it drops the same edits. Leaving by the sidebar keeps them, so it doesn't ask. DF-5 is disabled while disconnected or while a save is in flight; DF-4 never is.
- **DF4 A form left open** (HC1, DF3, SP1). The window keeps one form's edits in memory. They come back whenever the same draft is opened again, from any chat. They go on Accept, on a confirmed Skip or Close, and when the draft's chat is deleted: a form on screen then closes to the start screen, with P2.6 X4's "This chat was deleted" once. Opening another draft while this one has edits asks first, as DF3 does (DF-3, DF-4, DF-6).
- **DF5 Settings changed meanwhile** (amends O9 F8: no Reload press). When the project's settings become readable or change while the form is away or open, such as after Acknowledge, the form takes the new settings as its base and keeps the user's ticks and edits, by O9 F8's Reload rules. If they are held or unreadable, the base is kept and Accept is disabled (O9 F2). So Accept works after HC-2, Acknowledge and Back.

## A waiting card out of view (PL): #229

- **PL1 When.** While a card of the open chat waits for the user (permission, init offer, gate, or a review while nothing runs, O9 V9) and no part of it is in view, one line lies over the bottom edge of the chat, just above the composer. It names what waits (PL-1 to PL-4). In an onboarding chat, which has no composer, it sits above O9 B-2's line. In view is P2.6 P3's test, so the line shows exactly when the card is out of view for Y, A and N.
- **PL2 It moves nothing.** The chat's scroll area always ends with spare room as tall as the line, shown or not. So showing or hiding it changes neither height nor scroll position, and at the chat's end it covers nothing, the task's buttons included.
- **PL3 A press** scrolls the open chat to the card; it never changes chats. A pointer press moves no focus, not even to the line, so someone who types on can't answer by a letter key. A key press on the line moves focus to the card itself, never to one of its buttons.
- **PL4** With more than one waiting, the line is about the first of these that is out of view: permission or init, then gate, then review.

## Start screen and setup card (NC): #230

- **NC1 No chat yet.** The empty window shows NC-1 as its heading, NC-2 under it, and New chat with its shortcut.
- **NC2 A new chat**, once its history has loaded and it holds no `userMessage` (O9 C1's test), shows NC-3 as its heading and NC-4 under it, centred in the empty pane. NC-4 shows only when the chat's own copy is ready or being made; in a read-only or failed chat the workspace line already says why (P2.6 W). The folder's name is escaped (O9 E1). It goes at the first message. An onboarding chat never shows it.
- **NC3 The setup card** (O9 C) becomes a card: a `--border` edge, a heading, the line, and the buttons, as wide as the chat column. Set up, or Review the draft, is the primary button; Skip stays quiet. Its rules and words don't change.
- **NC4 Small windows.** At 720x480 the card, the composer and Send are all in view; NC2's text gives way first.

## Composer and mode (MO): #231

- **MO1 Grows with the text.** One row when empty, then as many as the text needs, up to ten rows or 40% of the window's height, whichever is less. After that it scrolls. The limit is on the text box alone. It shrinks as text goes, back to one row when sent, and fits the chat's own text on a switch. A pasted-text chip counts as the text it shows.
- **MO2 The chat holds still.** When the composer or anything above it changes height, a chat at its end stays at its end; any other keeps its place.
- **MO3 Inside the box.** The text is on top. Under it, inside the same box: the mode on the left, Send or Stop on the right. Shift+Tab changes the mode only from the text box; from the buttons it moves focus back, as anywhere.
- **MO4 Mode menu** (amends P2.6 M1, and A4 M1, I2, Z2 and A4-A5 for the click only). A click on the mode opens LY5's menu above it: Ask, Accept edits, and Auto when `autoAvailability` isn't `off`. The current one is checked. Each has one line of what it does (MO-1 to MO-3). Choosing one sends `chat.setMode`; choosing the current one sends nothing (MO5 has the one exception). The label still changes only when `modeChanged` arrives. P2.6 M1's guards stay: while disconnected, or while a `chat.setMode` is in flight, the items are disabled.
- **MO5 Auto's notice still comes first** (A4 N). Choosing Auto in a project that hasn't accepted the current notice always opens it, from Ask or from Accept edits. Turn on Auto then does what A4 M5 says. While Auto waits for a changed notice, its item carries MO-4, and choosing it opens the notice, where accepting only acknowledges. The menu neither sets nor reads Shift+Tab's one-press skip (A4 M4), and never turns Auto on by itself.
- **MO6** Shift+Tab stays as it is. A degraded Auto keeps its label and tooltip (A4 I2), but the changed-notice tooltip's last sentence becomes MO-5, since a click now opens the menu. While Auto isn't offered (`autoAvailability` is `off`), MO-5 is left out and nothing in the menu is checked.

## Copy buttons (CB): #232

- **CB1 Code blocks.** A Copy button in the top right corner of each code block in a message, never on a card's command, script or diff, shown on hover and on focus. It copies the block's text exactly.
- **CB2 Answers.** A Copy button under each model message whose run has ended, stopped and failed runs included, shown on hover of that message and on focus. It copies that message's Markdown as the model wrote it.
- **CB3** Both reuse today's `CopyButton` and its words, and are reachable by Tab. A failed copy reads "Couldn't copy" for as long as "Copied" would, announced politely (A12; today it says nothing). Shown or hidden, they move no text. "Copied" is announced politely.

## Sidebar (SB): #233

- **SB1 Ctrl+B** hides the sidebar and brings it back, everywhere except while a dialog is open. A small button at the left end of the status line does the same (SB-1, SB-2). Only plain Ctrl+B counts: not with Alt or Shift, not a repeat, not during a text composition. Hiding closes a menu open in it. Hidden, the chat takes the whole width.
- **SB2 Nothing is stored.** The window always starts with the sidebar shown.
- **SB3 Focus.** Hiding it while focus is inside moves focus to the composer, or to the page's heading. Bringing it back moves no focus.
- **SB4 No "idle" pill.** An idle chat shows no pill; "stopped", "working", "resuming" and "waiting on you" stay. The row's name for screen readers doesn't say idle either.
- **SB5 Waiting while hidden** (new). With the sidebar hidden, SB-3 beside the button counts the chats that wait on the user (P2.6 P7, O9 V9), leaving out the one on screen. With settings, the form or the start screen showing, none is on screen, so all count. A press opens the longest-waiting chat it counts, which can differ from Ctrl+J's.

## Coding order

Five pull requests. Each lists its strings and carries before and after shots (O9 PR). They share `styles.css`, `copy.ts` and `App.tsx`, so they go one after another, while #221 ships alone at once.

1. **LY1** alone: the bug.
2. **CO, RV, the rest of LY**: colours, review card, layout leftovers.
3. **MO, CB, PL, NC**: the chat.
4. **HC, SP, DF**: settings.
5. **SB**: the sidebar.

## Not in UI-1

- A gate card's pill, its check name and output, a task's file list, tool labels, times, unused chats and task usage: batch 2, they need the daemon.
- Shared parts, icons, the narrow layout and the finished dot: batch 3. UI-1 adds no icon set and no slide-over.
- One-line checks on the settings page (in #227's proposal, not in Paril's answer); dropping a folder on the window (#99); code colours (#46).

## Must nots

- **N1** No press this package adds answers a permission, gate or review card.
- **N2** No diff line is hidden except RV2's four kinds, and never all of them.
- **N3** No model, repo or hand-edited text loses its escaping or its label.
- **N4** Auto is never turned on without its notice (A4 X1).
- **N5** Skip and Close on the draft form drop nothing without DF3's confirmation. No other press this package adds drops a draft, tick or typed text.
- **N6** Nothing is written to disk or to the browser's storage.

## Acceptance checks

A separate agent writes the cases from this spec (development-process.md). Layout checks run in the browser through `ui-shots.mjs`, on demand until batch 4 puts them in CI; the rest run in vitest.

- **A1** In the browser: LY1 at 720, 1000 and 1440 px, no sideways scroll, with Stop, Edit and Remove inside the window; LY2 at 1000 and 1440; HC4's scrolling card with Acknowledge in view.
- **A2** Every CO pair meets its ratio, computed from `tokens.css` in both themes; `--added` in all three diffs, with the signs kept; the accent is used by the ask card's rules only.
- **A3** RV1's table for every layer state and verdict, unknown ones included, with timed out, couldn't start, no checks ran and after 2 failed runs; RV-1 with one task and two; RV3's tick for abandoned, failed, disputed, covered, held, brought back, kept, not brought back, not brought back yet, discarded and user-closed.
- **A4** RV2: a normal edit, a new file, an empty new file, a mode-only change, a rename without changes, a removed line that reads `-- x`, and two files in one diff.
- **A5** HC5's table row by row, both directions, with an unknown field and an unknown value; marked groups come first with a check's entries together; install and criteria from and to empty; HC-6 with one change, several and none marked; the chat and the form show one line and no Acknowledge; no project is named twice.
- **A6** SP2 with a list, the confirmation and the Auto notice open; Esc with an answer running leaves it running; Esc in a field stays on the page; edits survive Back; Back from the draft form's line returns to the form as it was; SP5 moves focus to the heading; Ctrl+S with a problem, with no change, while held, behind a dialog and on the form; from one project's settings to another's and Back.
- **A7** DF1 leaves the other lists, checks and install alone; DF3 for a tick, an edit, an added item, a removed one, the criteria, a value under More settings and none; DF4 by the sidebar and back, and by opening another draft; DF5 through HC-2, Acknowledge, Back and Accept.
- **A8** PL for each card kind, for PL4's order with one in view and one out, and for a review while a run goes; with text in the composer, a click on the line, then typing `a`, answers nothing; by key, focus lands on the card and Enter straight after sends nothing; scroll position unchanged.
- **A9** MO1's limits; MO2 at the chat's end and in its middle; the mode menu by keys and mouse; Auto with the notice accepted, not accepted, changed, and with Auto off, from Ask and from Accept edits, and after "Not now"; Y, A, N and T with the menu open; Shift+Tab from the buttons; Shift+Tab unchanged.
- **A10** SB1 to SB5, with the open chat waiting longest, with settings showing, with Ctrl+Alt+B, and with a reload showing the sidebar again; the composer keeps its text throughout.
- **A11** LY4: one level 1 heading per view, and a model's level 1 and level 5 headings at 3 and 6; LY3's tooltip; LY5's keys, and its Esc with an answer running; LY6 with and without an alignment.
- **A12** CB1 copies a block with leading spaces and a last blank line exactly; CB2 shows on no running message; a failed copy says so.
- **A13** NC2 in a ready, preparing, failed, read-only and onboarding chat, absent while history loads, and gone after the first message; NC1; NC3's buttons; NC4 at 720x480 with the sidebar shown.
- **A14** Every new string passes P2.6 A14 and A4 X8.

## Proposed copy

| Id | Text |
|---|---|
| RV-1 | Task 1 of 2 |
| HC-1 | The settings for `<project>` were changed outside svapna. Until you acknowledge, its checks don't run and every task waits for your review. |
| HC-2 | Open settings (O9 H-10, unchanged) |
| HC-3 | svapna can't read the settings for `<project>`. Until it's fixed, its checks don't run and every task waits for your review. |
| HC-4 | can loosen a guard |
| HC-5 | runs without asking |
| HC-6 | 14 changes, 3 marked / 14 changes |
| SP-1 | Back |
| DF-1 | Tick all |
| DF-2 | Untick all |
| DF-3 | Leave this draft? What you ticked and edited here will be lost. |
| DF-4 | Leave (on Close) |
| DF-5 | Skip and drop it (on Skip, which also saves the default settings) |
| DF-6 | Keep editing |
| PL-1 | svapna is waiting for your permission. Show it |
| PL-2 | The checks still fail and wait for your answer. Show them |
| PL-3 | A review is waiting for you. Show it |
| PL-4 | svapna is asking to initialise git here. Show it |
| NC-1 | Start with a folder |
| NC-2 | Pick a folder and tell svapna what to change. It works in its own copy, and your files change only when a finished task is brought back. |
| NC-3 | What should svapna work on? |
| NC-4 | It works in its own copy of `<folder>`. Your files change only when a finished task is brought back. |
| MO-1 | Ask: asks before it changes files or runs a command, unless a rule of yours allows it. |
| MO-2 | Accept edits: changes files in its own copy without asking. Still asks before commands. |
| MO-3 | Auto: a second model checks each action and asks you when it needs your answer. |
| MO-4 | The notice changed. Choose this to read it. |
| MO-5 | Click here and choose Auto to read and accept the new notice. |
| SB-1 | Hide sidebar (Ctrl+B) |
| SB-2 | Show sidebar (Ctrl+B) |
| SB-3 | 1 chat waiting on you / 2 chats waiting on you |

## Choices Fable settled, for Paril's veto

| Rule | Settled |
|---|---|
| LY2, LY3 | the status line stays at the window's edge; the build id moves to a tooltip |
| LY4 to LY7 | headings, menu keys, table headers and scrollbars, as written (#234 and #72 had no answer from Paril) |
| RV1 | which results look passed, failed or neither; an unknown result counts as not passed |
| RV2 | narrower than "hide git's header lines": mode and rename lines stay, and a diff never shows empty |
| RV3 | no tick for an abandoned task, or when a check was declined, unsure or couldn't run; a task the user kept in the private copy shows it |
| HC1, HC3, HC4 | one line on the draft form too; the status line doesn't repeat a project already named; the count line |
| SP2, SP3 | Back doesn't ask, since unsaved edits are kept; Esc does nothing while typing in a field |
| DF2, DF3 | ignored files keep one tick each; Close asks as Skip does |
| DF4, DF5 | a form left open is kept, asks before another draft replaces it, and takes changed settings without a Reload press |
| LY5, MO5, HC5, SP1 | focus around menus; the menu ignores Shift+Tab's skip; grouping a check's changes; where Back goes |
| PL1, PL3 | the line shows only while the card is out of view; a click on it moves no focus |
| NC2, NC4 | when the start text shows, and that it gives way first |
| MO6, DF4 | no "choose Auto" while Auto isn't offered; a form whose chat is deleted elsewhere closes and says so |
| MO1, MO3 | ten rows or 40% of the window; mode and Send inside the box |
| CB2 | Copy takes the Markdown, one message at a time |

## Calls for Paril (all answered 23 Dec 2026: the recommended option each time)

- **HC-P1 Which changes get a mark?** In the card for settings changed outside svapna, you asked to mark changes that loosen a guard. (a) Two marks, as in HC5's table: "can loosen a guard", and "runs without asking" for a new or changed command svapna runs by itself. Retries, time limits and order get none. (b) One mark for all of them: simpler, but a new check doesn't loosen anything. (c) As (a), and also mark a changed time limit or retry count. Recommended: (a). The risk you'd accept is that an unmarked row isn't a promise that it is harmless.
- **SB-P1 The way back when the sidebar is hidden.** You approved Ctrl+B with nothing remembered. Hidden, it has no visible way back and hides chats that wait for you. (a) A small button at the left of the status line, with "2 chats waiting on you" beside it. (b) The button in the chat's header. (c) Ctrl+B only. Recommended: (a); the narrow layout (#250) then uses the same button.
- **SB-P2 The "idle" pill**, the label on every quiet chat's row in the sidebar. #233 proposed dropping it, and your answer didn't mention it. Drop it? Recommended: yes, since almost every chat is idle.
- **UI-P1 The words.** The copy table above. Four carry more than wording: MO-3 says what Auto does, outside the notice you approved; MO-5 changes a tooltip you approved in A4; DF-5 confirms Skip, which also saves the default settings; HC-1 no longer says that new chats start in Ask. Recommended: approve them, with any edits.
- **ORD-P1 The order of the batches.** You approved the Memory page (V2.4's last part) waiting for both UI stages. It only needs batches 1 and 3. (a) It starts once those two are merged, and batch 3's first pull request, the shared parts with no visible change, goes in after this batch's second, so cards and notices aren't built twice. (b) It waits for all four batches; batch 2 needs the one slot for Rust builds, so it would queue behind V2.4's own Rust work first. Recommended: (a).
