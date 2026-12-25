# UI-3, shared parts, icons, narrow layout and the finished dot: test cases (written from the spec, before any code)

Test agent, 23 Dec 2026. Source: [ui3-shared-parts.md](ui3-shared-parts.md) as approved on 23 Dec. Also read, for the rules it cites: UI-1, P2.6, P1.6, M5, O9 and UI-4, the [look rules](ui-rules.md), and the test helpers (`app/src/tests`, `app/preview`, `ui-shots.mjs`). No file under `app/src/ui`, no store, no stylesheet and no diff was opened. Names of selectors and fields are placeholders; automation maps them without changing a case. "(Qn)" marks a reading listed under "Questions for the coder".

## Conventions

- **[V]** vitest in jsdom: the real app on the fake relay (FR). **[S]** vitest that reads repo files. **[B]** the browser, `ui-shots.mjs` on the preview page, on demand. **[D]** reads the built page (`dist`), on demand. **[R]** looked at in the pull request's shots. **[M]** by hand in the installed app; these stand apart, at the end.
- Fixtures are UI-1's: projects `alpha` (p1: chats c1 empty, c2 with history, onboarding o1) and `beta` (p2: c3), DEF, CFG-A, PROP. **HS** is the string with a bidi control, a zero-width space, HTML and a link. SENT(m) is the requests FR saw for method m.
- **100%** is a root text size of 14 px, **200%** is 28 px, set as `ui-shots.mjs` sets it today. **SMALL** is 720x480 at 200%.
- **SIZES**: at 100% 720x480, 1000x700, 1440x900, 2560x1440; at 200% 720x480, 1000x700, 2560x1440; and the corners 720x1440 and 2560x480 at both.
- **SEEN(x)**: x has a size, lies wholly inside the window, and the element at its centre and near each corner is x or inside x. A control that isn't on the page fails the case; nothing passes by matching nothing.
- **FITS**: neither the page, the body nor the main pane scrolls sideways, and no visible control's rect passes the window's left or right edge.
- **MOVES**: the running animations and transitions on the page, without the working line's dot, which P2.6 U6 already animates.
- **HEARD**: every text the polite and the assertive live regions got, in order.
- **narrow** in [V] stubs the window's width, the sidebar's width and the text size, then sends a resize.
- **Base** is the commit a pull request starts from; **tip** is its end.
- Exact strings come from a copy table in the test file, never imported from `copy.ts`.
- **Every [V] case also ends with:** no `permission.answer`, `gate.answer` or `review.answer` was sent except by a card's own button or key in that case; `localStorage` and `sessionStorage` are unchanged, and only known Tauri commands were called (N4); every string from the wire shows escaped (N1).
- **Every [B] case also ends with** no page error and no console error.

**The preview page needs** (test side, no app code): states `long-chat` (200 turns, 2,000 rows), `ask-tall` (a permission card with a long reason, a 60-line command and a long Always allow rule), `init`, `deleted`, `auto-notice`, `project-question` and `waiting-two` (an answer running, two waiting messages, the changed-settings line and a notice); a way to drop and restore the connection; and a list of the requests the mock relay got.

## Step 1: shared parts, settings and the draft form

**Automated for step 1's first pull request** (settings, the draft form and the rules list; cards, notices, the menu, the sidebar and the composer move in a second one): U3-04, 09, 10, 14, 16 and 17 in `ui3-parts.test.tsx`; U3-05 to 08, and the [S] line of U3-72, in `ui3-source.test.ts`; U3-11 to 15 as shots 100 to 104 of `ui-shots.mjs`, with 68 and 99 for U1-13 and U1-80; U3-01, 02, 18 and 19 in `ui-compare.mjs`, which runs base and tip side by side. Until the second one, the cases cover these three screens only.

**Automated for the second one** (cards, notices, menus, the composer and the sidebar): U3-09's other buttons, 16's other places, 21, 25, 28 to 30 and 32 to 34 in `ui3-cards.test.tsx`; U3-22's source half in `ui3-source.test.ts`, where the lists of what isn't moved are now empty; U3-20, 22, 24, 26, 27 and 31 as shots 105 to 111, with 102 for U3-13's other kinds; U3-23 and the permission card's look in U3-20 in `ui-compare.mjs`, which now walks every state of the preview page. U3-33's UI-1 cases run as they were.

**Automated for step 3** (icons and motion): U3-35 to 37 and 39 in `ui3-icons.test.tsx`; U3-41's chevrons there, and its other ticks in `ui1-review.test.tsx` and `ui-fix.test.tsx`; U3-42, 43, 44, 46, 47, 49 and 50 there too, with a counted `animate`; U3-38, 40 and 42 to 49 as shots 112 to 122, which look at `document.getAnimations()` in every frame; U3-36's built page in `ui-compare.mjs --dist`. That script sets two things aside: the scroll box around many notices, which leaves the chat more room and so draws more of its rows, and the late drawing of a review's diff, which differs from run to run at the edge of the screen. The working dot and UI-1's late waiting line are older than UI-3, so they count as moves only under reduced motion. The sliding sidebar's rows of U3-42, 46 and 49 wait for step 4, which builds it.

**Automated for step 4** (narrow layout, finished dot, permission card in a low window): the cases marked [V] in `ui3-narrow.test.tsx`, with U3-79's focus, and U3-105 to 108 with Q24's double click. The [B] ones as shots 123 to 146 of `ui-shots.mjs`: 123 for U3-51 to 54, 124 for 55, 125 for 56, 60, 61, 105, 107 and Q24, 126 for 57, 62, 63 and 65, 127 for 67 and 68, 128 for 72, 129 for 74, 130 for 75, 131 for 76, 132 for 77, 133 for 78, 134 for 79, 135 for 80, 136 for 81, 137 for 82, 138 for 83, 139 for 84, 140 for 85, 141 for 86 and 87, 142 for 88, 143 for 89, 144 for 90, 145 for 96, and 146 for the sliding sidebar in U3-42, 46 and 49. U3-75 runs in light at every size and in dark at SMALL only. Not automated: U3-91's row with batch 2's gate card, which needs that batch. The Memory rows of U3-57, 58, 59 and 92 are in `m5-narrow.test.tsx`.

**Automated for issue 295** (Back in a low window, 25 Dec 2026): U3-109's [V] part in T-O9-05 (`o9-settings.test.tsx`) and U1-54 (`ui1-settings.test.tsx`); its [B] parts as shots 178 (each state at 720x480, both text sizes) and 179 (window heights 540 to 680), with the links' press in 135, Back's ring in 98 and Back in 130's settings rows.

### The move changes nothing

**U3-01 The same page to a screen reader** (SP4, N1, A1) [B]
- Do: for every state of `ui-shots.mjs`, at 1440x900 and 720x480, take the accessibility tree at base and at tip. Do it in steps 1 to 3.
- Expect: roles, names, descriptions, heading levels, states and order are equal. Allowed: one of IC1's seven signs gone from a name that has other words (the folds' chevron from step 2 on, the rest in step 3); a help line that is no longer a paragraph of its own; and Discard changes, which now comes after the save bar's status text.

**U3-02 The same focus walk** (SP4, N1, A1) [B]
- Do, at base and at tip: Tab from the top to the wrap in every state; then by key, noting the focused element after each: open and close a menu; Remove on a rule, a glob and a waiting message; Edit on a draft item; dismiss a notice; open and cancel each confirmation; answer a permission, a gate and a review card with its button; save settings with an empty check name.
- Expect: the two lists are equal. After no step is the focus on the body at tip unless it was at base.

**U3-03 Existing tests** (SP4, A1) [V] and review
- Expect: every test in `app/src/tests` passes. The diff of existing test files holds only a replaced class name or a replaced sign, each listed in the pull request.

**U3-04 Typing survives the move** (SP4, N1) [V]
- Setup: each Field kind that takes text: the check name, the command, the time limit, the criteria, a glob on the form.
- Do: type 20 characters one at a time in the middle of the value; after the tenth, push a `projectConfig.status` with the same hash and a `chat.stateChanged` for another chat.
- Expect: the input element is the same one throughout, focus and caret stay, and no character is lost. The same with a text composition open.

### One way in

**U3-05 No control outside the parts** (SP5, A2) [S]
- Setup: every `.tsx` file under `app/src` outside `parts/` and the tests (Q9), and `styles.css`.
- Expect: no `<button`, `<input`, `<textarea` or `<select`, and no rule outside the parts' block that selects one. The exceptions are exactly the composer's text box and the key card's input, each with a reason. (`Markdown.tsx`, which the spec also names, holds no such element, so it needs none.) A second list, only until every screen has moved, holds the files and rules not moved yet, each with its exact count. An entry of either list that no longer matches fails. If the parts' block can't be found in `styles.css`, the test fails.

**U3-06 Planted offenders in a screen** (SP5, A2) [S]
- Do: give the check each text as a file `Planted.tsx`, one at a time.

| Text | Result |
|---|---|
| `<button>`, `<input />`, `<textarea>`, `<select>` | fails, naming the file and element |
| `<button` with its attributes on the next lines | fails |
| the same in a file two folders down | fails |
| a second `<input` in the key card's file; a second `<textarea` in the composer's | fails: the exception is one element, not the file |
| `<Button>`, `<ButtonRow>`, `<InputHelp>` | passes |
| the same `<button` in a file under `parts/` | passes |

**U3-07 Planted offenders in the styles** (SP5, A2) [S]

| Rule outside the parts' block | Result |
|---|---|
| `button {}`; `.save-bar button {}`; `.x > input:focus {}`; `a, select {}` | fails |
| `:is(button, a) {}`; `input[type="radio"] {}`; the same inside `@media` | fails |
| `.button-row {}`; `.input-help {}`; `button` in a comment | passes |
| `button {}` inside the parts' block | passes |

**U3-08 One place for the styles, and no spare kinds** (SP1, SP6) [S]
- Expect: the class names the parts replaced are in no file and no rule (Q10), and a part's own classes are styled only in the block. Every part and kind that `parts/` offers is used by a screen, or is on a short list in the test with its reason. There is no select list, since no screen and no M5 rule uses one.
- `package.json`'s dependencies equal the base's. No theme switch and no story file is added.

### Buttons and fields

**U3-09 Each button's kind** (SP1, N1, N2) [V]

| Button | Kind |
|---|---|
| Save; Accept; New chat on the start screen; Set up; Review the draft; Bring back | primary |
| Cancel, Edit, Remove, Undo, Skip on the setup card, Keep in the private copy | ghost |
| Delete in its dialog; Discard in its confirmation | danger |
| Allow once on the live permission card | accent |

- The accent kind comes with the permission card's move. "link" is a fifth kind: the section links' underlined text.
- No other button in any state has the accent kind. Every button is `type="button"` unless it submits: Enter in a one-line field presses none that it didn't at base.

**U3-10 A field's words** (SP1, SP4, N1) [V]
- Setup: one line, many lines, number, choice list, radio group, tick, on settings and the form, each with what it has of help, count, error and the escaped line below it (O9 E3).
- Expect: each input's name is its visible label. Its description is what it was at base: the error, only while it shows. Help, count and the escaped line are visible in the field but not tied to it (SP4). With an error `aria-invalid` is true; when the error goes, both go. A click on the label focuses the box or flips the tick once. Radio buttons sit in a group with the group's name.

**U3-11 Radios and ticks by key** (SP1, N1) [B]
- Do: Tab through settings; in a radio group press Down and Up; on a tick press Space twice.
- Expect: the group is one tab stop and entered at the chosen one; an arrow moves and chooses; the tick ends as it began. The focus ring is drawn whole in each case, in light, dark and forced colours.

**U3-12 The longest field** (SP1, NL6) [B]
- Setup: a label of 80 characters, a command of 4,000 with no spaces, a help text and an error of 200 each, the count at its limit, an escaped line of 200; at 720x480 and SMALL.
- Expect: FITS. No text overlaps another or the box. The label, the error and the box are inside the column's edges. A radio group or tick with a two-line label keeps its box beside the first line.

**U3-13 Fields and buttons in dark and high contrast** (SP1, SP4) [B]
- Setup: every Field kind, ticked and unticked, filled and empty, off and on, and the five button kinds; light, dark, forced colours.
- Expect: UI-1 U1-13 and U1-80 hold. Under forced colours each field, tick and button has an edge the system draws, a link button its underline, and a button that is off differs from one that is on.

### Lists, headings and what must stay

**U3-14 List entry** (SP1, N1) [V] [B]
- Setup: a saved rule, a glob and a draft item, each with HS or 200 characters without a space as its text; 200 entries in one list.
- [V] Each entry's text is escaped and whole. Its actions keep their names, and each acts on its own entry: Remove on the 137th removes that one.
- [B] At SMALL the text wraps, every action is inside the column, and the actions of two entries never touch.

**U3-15 Three heading sizes on the pages** (SP3) [B]
- Setup: settings with every section, held settings, the form with every list, at 100% and 200%.
- Expect: the headings svapna writes have at most three looks (size, weight, line height): page title, then section, then group, each smaller than the one before. The same level of heading has the same look on both pages. Levels are what UI-1 U1-05 says (Q11).

**U3-16 Escaping through a part** (N1) [V]
- Setup: HS as a project name, check name, command, folder, glob, criteria, rule, file path and error detail; in step 2 also as a tool's argument, a check's name in a strip, a reason and a notice's path.
- Expect: wherever a part shows it, as text, tooltip, name or description, it is escaped, with no element made from it.

**U3-17 The provider key** (N1, P1.6 S8, N3) [V]
- Do: type the canary key in the key card without saving; push a status and a chat change; then save, once with success and once with a failure.
- Expect: at every point the key is only in the input itself, never in the store, React state, another DOM node or attribute, or storage. After each save the input is empty. The input is still an uncontrolled password field with `autocomplete="off"`.

**U3-18 No new reach** (SP6, N4) [S]
- Expect: the daemon methods the app may call, the Tauri command list and the use of browser storage equal the base's, in all four steps.

**U3-19 The words don't change** (SP4, WL) [S]
- Expect: every string in `copy.ts` at base is there at tip, unchanged. New are FD-1, and the slide-over's Close if it has a string of its own (Q12). Whether a new string follows the word list is checked in review, not here.

## Step 2: cards and notices

**U3-20 Card weights** (SP2) [B]
- Setup: light and dark: the setup card; a gate card, a review card, the held settings card, the Discard confirmation, a rule's Remove confirmation, the form's Leave question; the unreadable settings card; the live permission card.
- Expect: the setup card's edge is `--border`. The next six share one edge, neutral, with more contrast to the page than `--border`. The unreadable card's edge is `--danger`. None has the accent. The permission card's computed look equals the base's. Under forced colours all have an edge.

**U3-21 A problem says so in words** (SP2) [V]
- Expect: the unreadable card's title alone, without colour or icon, says svapna can't read the settings.

**U3-22 The accent, everywhere** (SP2, N2) [B] [S]
- [B] In every state, light and dark, no computed colour, background, border, outline or `accent-color` equals `--accent` outside the live permission card. After the card is answered, cancelled or folded, none does. Hovered, focused and pressed buttons are checked too.
- [S] `var(--accent)` appears only in rules for the ask card and the accent button kind.

**U3-23 Dialogs stay as they are** (SP1, SP2) [B]
- Setup: Delete, key, daemon stopped, connection error, project question, Auto notice, at 1440x900, light and dark.
- Expect: position, size, edge, shadow and padding equal the base's within 1 px.

**U3-24 Card headings** (SP3) [B]
- Expect: the titles and group headings on the review, gate and setup cards have the size and weight of U3-15's section or group, and no fourth look appears. The held cards have a sentence and no heading. Headings in a model's answer aren't counted (Q11).

**U3-25 Fold** (SP1, N1) [V]
- Setup: a tool line, a check strip, a review file.
- Expect: each fold's line is one button with `aria-expanded`. Click, Enter and Space flip it once; a held key's repeats don't flip it back and forth (as at base). Focus stays on the line. Opened, scrolled out of the drawn rows and back, it is closed, as at base. A line open in an open group stays open as more calls arrive.

**U3-26 The longest fold line** (SP1, NL6) [B]
- Setup: a tool line with a 300-character path; a strip with six failed checks of 80 characters each; at SMALL.
- Expect: FITS. The chevron and the result are in view. A cut line has its whole text in the tooltip, escaped.

**U3-27 Panel with the most in it** (SP1, NL6) [B]
- Setup: a review card with 100 reasons' paths, 20 tasks and HS as summary; a gate card with a check name of 200 characters; a held card with 60 changes; at 720x480 and SMALL.
- Expect: FITS. Each card has the column's edges. Every button can be scrolled into view and is then SEEN. Three buttons that don't fit one row wrap; none is cut.

**U3-28 A notice's kind and role** (SP1, N1) [V]
- Setup: one notice of each place that shows one today: rules changed outside, rules unreadable, config warning, kept private copy, a finish-later delete, an older daemon, the held line, the failed send line, and the reconnect banner.
- Expect: each is a Notice of one kind: quiet, needs you or problem, with no live role of its own, since the window's two live regions speak (Q8). At most two buttons and one dismiss. The dismiss has a name. Only those that could be dismissed at base can be.

**U3-29 A notice is heard once** (SP1, N1, P2.6 U6) [V]
- Do: make each notice of U3-28 appear, then change chats, then reconnect with it still there.
- Expect: HEARD has its text once for each time it appeared at base, never twice, and nothing on a change of chat.

**U3-30 Focus when a notice goes** (N1) [V]
- Setup: focus on the button of (a) a notice the user dismisses; (b) the held line when its status becomes `ok`; (c) the rules line when Acknowledge succeeds.
- Expect: the focus is where U3-02 found it at base, never on something hidden. With text in the composer, the text stays.

**U3-31 Many notices together** (SP1) [B]
- Setup: rules changed with 40 rules, a config warning with 30 keys, a kept copy with a 200-character path and the reconnect banner at once; 1000x700 and 1440x900.
- Expect: FITS; none covers another, the composer or Stop; each button is SEEN after scrolling its own list. (720x480 is U3-79.)

**U3-32 Confirmations inside the page** (SP1, SP2, P2.6 T4, N1) [V]
- Setup: Discard, a rule's Remove, DF3 on Skip and on Close.
- Expect: the safe button has focus when it opens; Enter then loses nothing; Esc closes only it; disconnected, only the button that sends is off. After closing, the focus is where it was at base.

**U3-33 One Menu** (SP1, SP4) [V]
- Expect: UI-1's U1-07, U1-08, U1-09 and U1-28 pass unchanged for the chat menu and the mode menu, and both come from the one part.

**U3-34 Card keys after the move** (N1, P2.6 P3) [V]
- Setup: a live permission card with Always allow, focus outside every field.
- Expect: `y`, `a`, `n` and `t` do what they did at base, once each. Enter on the card with no button focused does nothing. In a field of any Field kind, `y` types a letter and sends nothing.

## Step 3: icons and motion

### Icons

**U3-35 Nine icons, one file, no package** (IC1, M5 PG1) [S]
- Expect: one file holds exactly settings, plus, chevron right, chevron down, x, ellipsis, check, panel-left and book-open. Each is used by a screen. `package.json` has no icon package.

**U3-36 The licence ships** (IC1, A3) [S] [D]
- [S] Lucide's licence text, with its copyright line, is in a file the build takes in (Q13).
- [D] After a build, the same text is in `dist`, whole.

**U3-37 The signs that go, and the ones that stay** (IC1) [V] [S]
- [S] None of `⚙ ▸ ▾ × ⋯ ✓`, nor `+` as a button's face, is drawn by a `.tsx` file or by `content` in the styles.
- [V] Unchanged: `+` and `-` at the start of diff lines in all three diffs; `+1 line` on a pasted chip; a user's message, a model's answer, a command, a path and a chat title that hold all seven signs. The composer's and pills' text have no icon they didn't have.

**U3-38 Size, line and colour** (IC2) [B]
- Expect: at 100% each icon is 16 px square with a 1.5 px line; at 200% it is 32 px square (Q14). It isn't squeezed beside a title of 200 characters. Its colour equals the text beside it, or its button's text colour when alone: in light, dark and forced colours, on hover, when off, and in a danger button.

**U3-39 Names and tooltips** (IC2, N1) [V]
- Expect: every icon beside words is hidden from screen readers, and the words' name has no "check" or "chevron" in it. Every button with only an icon keeps the name and tooltip it had: project settings, new chat in a folder, a chat's menu, dismiss, the sidebar button. No icon is a tab stop.

**U3-40 A press on the icon itself** (IC2, IC4) [B]
- Do: click the exact centre of the icon in each icon button, and of a fold's chevron; then the same with the chat's menu already open.
- Expect: each acts once. The menu closes and doesn't open again.

**U3-41 The chevron and the tick tell the truth** (IC1, N1) [V]
- Expect: a closed fold and a closed project group show chevron right, an open one chevron down, also after a change from another cause (reconnect, scroll). The divider's tick shows in exactly the rows of UI-1 U1-20.

### Motion

**U3-42 What moves, and how long** (IC3) [B]
- Do, with motion on, sampling MOVES on every frame:

| Act | Expect |
|---|---|
| open the chat's menu; the mode menu | a fade of 120 ms |
| open a tool line, a strip, a review file | the content fades; no height, margin or padding animates |
| a permission card, a gate card, a review card, a notice in the chat arrives live | one fade of 120 ms each |
| open the sidebar in a narrow window | a slide of 200 ms |
| show the sidebar in a wide window | none |
| close a menu, a fold, a card, a notice, the slid-over sidebar | none; it is gone in the next frame |

- Only `opacity`, `transform` or `translate` appear in MOVES. A `transition: all` anywhere fails.

**U3-43 Once, and only live** (IC3, IC4, A3) [B]
- Setup: a card and a notice arrived live and have faded in. Then each act alone.

| Act | MOVES |
|---|---|
| scroll them out of the drawn rows and back | none |
| go to another chat and back | none |
| drop the connection and restore it, with the card still waiting | none |
| drop it; the card arrives meanwhile; restore | none: it comes by replay |
| the window falls behind and the chat is subscribed again from its last `seq` | none for what the replay brings |
| resize across NL1's limit | none on the card or the notice |
| the card is answered and folds into its line | none |

**U3-44 A card that arrives out of sight** (IC3, IC4) [B]
- Setup: `long-chat` scrolled to its middle. (a) A gate card arrives live. (b) A gate card arrives in another chat.
- Do: after 2 seconds scroll to the end; open the other chat.
- Expect: no fade in either.

**U3-45 Two at once** (IC3) [B]
- Do: one batch brings `taskFinished`, a review card and the end of the run; a second batch 30 ms later brings another row.
- Expect: the review card fades once and ends at full opacity; the second batch neither restarts nor cuts it.

**U3-46 A press in the first frame** (IC4, N3, A3) [B] [V]
- [B] Do: push a permission card; in the first frame it is on the page, press Allow once with a pointer event at its centre. Again with `y`. The same for the first item of a menu, a button in a fold's content, and Close in the sliding sidebar by its key.
- Expect: each acts once, on what was pressed. The button's rect in the first frame equals its rect 300 ms later (the sliding sidebar aside).
- [V] The same `y`, straight after the push with no timer run: one `permission.answer`.

**U3-47 Nothing on text, scrolling or opening** (IC4, A3) [B]
- Setup: motion on.
- Do: stream 200 pieces of an answer with a code block and a table; open `long-chat`; scroll it from end to top in steps of half a screen; open a chat with a waiting permission card and a notice.
- Expect: MOVES is empty in every frame.

**U3-48 The fold's line stays** (IC4, N3, A3) [B]
- Setup: a tool line with 300 lines of output (a) in the middle of a long chat, (b) as the last row of a chat at its end, (c) as (b) while an answer streams, (d) at the top edge of the view.
- Do: open it with the mouse, and with Enter.
- Expect: the line's top is the same within 1 px in every frame up to 500 ms after the press (in (c), up to the next piece of the answer). The pointer is still on the line.

**U3-49 Reduced motion** (IC4, A3) [B]
- Setup: `prefers-reduced-motion: reduce`.
- Do: every act of U3-42, in a narrow and a wide window.
- Expect: no animation or transition runs in any frame, the working dot included. Each thing is at its end state in its first frame.

**U3-50 A hidden window** (IC3) [V]
- Setup: the page reports `hidden`. A card and a notice arrive live. Then the page is visible again.
- Expect: while hidden nothing gets the class or animation that fades; when shown, both are at full opacity with no fade (Q15).

## Step 4: the narrow layout and the finished dot

### When it is narrow

**U3-51 The exact limit** (NL1, A5) [V] [B]

| Text size | Sidebar | Wide from | Narrow at |
|---|---|---|---|
| 14 px (100%) | 260 px | 820 | 819, 720 |
| 21 px (150%) | 390 px | 1230 | 1229 |
| 28 px (200%) | 520 px | 1640 | 1639, 1440, 1000 |

- [V] the pure function with these numbers, and with a width half a pixel under the limit: narrow. [B] the page at each width, loaded there and resized there from both sides: wide shows the sidebar beside the chat, narrow doesn't.

**U3-52 The text grows, the window doesn't** (NL1) [B]
- Setup: 1000x700 at 100%, sidebar shown. Set the root text size to 200%, then back, with no resize.
- Expect: narrow, then wide with the sidebar shown again (Q2). At no point does the pane overflow.

**U3-53 A hidden sidebar still counts** (NL1) [B]
- Setup: 1000x700, the sidebar hidden with Ctrl+B; shrink to 800.
- Expect: the layout is narrow although the chat alone is 800 px wide: Ctrl+B slides the sidebar over, and the page's width doesn't change.

**U3-54 Its width** (NL1) [B]
- Expect: the open sidebar is 260 px wide at 720x480 and 520 px at SMALL. With a text size of 42 px at 720 wide it is 672 px: at least 48 px of the chat is left, and a click there closes it. A group name, a title and a pill of the greatest length stay inside it.

### Sliding over

**U3-55 It starts hidden** (NL2, IC4) [B]
- Setup: load each of a chat, settings and the start screen at 720x480, and watch every frame from the first.
- Expect: the sidebar is never drawn, and MOVES is empty. The button is named SB-2.

**U3-56 It lies over** (NL2) [B]
- Do: at 720x480 open it with the button; and with Ctrl+B.
- Expect: the chat pane, its rows and the composer have the same rects before, while and after. A dimmed layer covers the page and the status line. The Close button is SEEN and its name begins with "Close" (Q12). Scrolling the sidebar's list to its end doesn't scroll the chat.

**U3-57 What closes it** (NL2, A5) [V]

| Do | Closed | Main view |
|---|---|---|
| Close, by click, Enter, Space; Ctrl+B; Esc; a click on the dimmed layer | yes | the same |
| choose another chat, by click and by Enter | yes | that chat |
| choose the chat that is already open | yes (Q5) | the same |
| New chat, or `+` on a group, once the new chat opens | yes | the new chat |
| New chat, and the folder picker is cancelled | no; focus on New chat (Q5) | the same |
| a project's settings button | yes | settings |
| a group's Memory button; the foot's Memory button | yes | that Memory page |
| fold or unfold a group; open a chat's menu; Up and Down in the list | no | the same |
| Delete chat on a chat that isn't open: Cancel; then Delete | no | the same |

- Each closes at once, and the page and status line work again after it: `y` answers a card there, Tab reaches the composer.

**U3-58 Where focus goes when it opens** (NL2, A5) [V]

| Main view | Focus |
|---|---|
| c2 open, its group unfolded | c2's row |
| c2 open, its group folded | the group's head; the group stays folded |
| c2 open, 60 chats above it | c2's row, scrolled into view ([B]) |
| the start screen; a chat deleted elsewhere; no chats at all | New chat |
| settings or the draft form, opened from c2 | New chat (Q3) |
| a Memory page, opened from c2 | New chat (Q3) |
| onboarding chat o1 | o1's row |

**U3-59 Where focus goes when it closes** (NL2, P2.6 U3, A5) [V]

| Before opening | Then | Focus after Esc |
|---|---|---|
| the composer, caret in the middle of a text | | the composer, same caret and text |
| the status line's button (opened by click or Enter) | | that button |
| a button on a permission card | | that button; nothing answered |
| a button on a permission card | the card is answered in another window | the composer, or with another card waiting the fallback's next place, never a card's button (Q4) |
| a field on settings | the project's page re-reads | the same field |
| a row of the tree on a Memory page | the page re-reads | the same row |
| nothing | | the composer; with no composer the view's level 1 heading (Q4) |

- Choosing a chat: the composer has focus, or not the composer when a card waits there, as when a chat opens today.

**U3-60 A click on the dimmed layer presses nothing** (NL2, NL2a, N3) [B]
- Setup: a waiting permission card, laid out so that Allow once, then Stop, then Send, lies under the layer.
- Do: click the layer exactly over each.
- Expect: the sidebar closes; the mock relay got no request; the button isn't focused or pressed. A second, separate click then presses it.
- A double click on the layer over Allow once: the first click closes the sidebar, and the rest of the double click is swallowed (Q24). Nothing is sent, and no button is pressed or focused.

**U3-61 A click over the sidebar's own button** (NL2, NL2a) [B]
- Do: open it, then click the layer where the status line's button lies.
- Expect: it closes and stays closed: the same click doesn't open it again.

**U3-105 The rest of a double click that closed it** (NL2, NL2a) [V] [B]
- Setup: narrow, a waiting permission card, the sidebar open.
- Do: double click each of these, with a button of the page under the second press, Allow once where the chat has the card: the waiting chat's row, another chat's row, a project's settings button, the foot's Memory button, New chat (its chat opens between the two presses), Close, the layer. [B]: the waiting chat's row, with Allow once truly under it.
- Expect: the sidebar closes and stays closed. The second press, and a third, press and focus nothing on the page; no `permission.answer` is sent. A later, separate click on Allow once sends exactly one.

**U3-106 A second press that still counts** (NL2, NL2a) [V]

| Double click | Both presses count |
|---|---|
| narrow, open: a group's fold button | folded, then unfolded; the sidebar stays |
| narrow, open: a chat's More button | the menu opens, then closes; the sidebar stays |
| narrow, a press that closed it, then a separate double click on the page | on the page's button |
| wide: a chat's row, then the second press on a button of the page | on the page's button |
| wide: the status line's Hide sidebar button | hidden, then shown again |
| wide, hidden: the status line's Show sidebar button | shown, then hidden again |

**U3-107 The rest of a double click that opened it** (NL2a) [V] [B]
- Setup: narrow, the sidebar hidden, a waiting permission card.
- Do: double click the status line's Show sidebar button. The second press lies on the foot's Memory button, in [B] truly so; in [V] also on a chat's row, Close and the layer.
- Expect: the sidebar opens and stays open. The second press, and a third, press and focus nothing in it: the main view is the same, and Memory isn't opened. A later, separate click on that button works.

**U3-108 A double click on Delete in the dialog** (NL2a) [V]
- Setup: narrow, the sidebar open, the Delete dialog of the open chat, and of another chat.
- Do: double click Delete.
- Expect: one `chat.delete`. For the open chat the sidebar goes with it, and the second press, and a third, press nothing on the page; a separate click does. For another chat the sidebar stays, and the second press counts on what is there.

**U3-62 Esc, one thing at a time** (NL2, A5) [V] [B]
- Setup: narrow, c2 running, the sidebar open. Open a chat's menu, choose Delete, press Esc; open the menu again and press Esc twice; then once more.

| Esc | Closes | Focus |
|---|---|---|
| with the Delete dialog open | the dialog | in the sidebar |
| with the menu open | the menu | the row or button that opened it |
| with neither | the sidebar | as U3-59 |
| with the sidebar closed, a new press | nothing here: it stops the answer as today | |

- SENT(`chat.cancel`) is empty until the last row. Over settings, the same presses leave the page where it is; only the last goes Back. A key held down from the first press closes at most what its first keydown closed, and its repeats never stop the answer or leave the page.

**U3-63 Tab stays inside** (NL2a, A5) [B]
- Do: at 720x480 Tab 100 times, then Shift+Tab 100 times, with 5 chats and with 60.
- Expect: focus is always in the sidebar or on its Close button, and wraps. No element of the page or the status line gets focus, also not by a script's `focus()`. In the accessibility tree the page and the status line are absent. SENT(`chat.setMode`) is empty.

**U3-64 Card keys stand down** (NL2a, N1, A5) [V]
- Setup: narrow; a live permission card with Always allow and T's action, wholly in the visible area; the sidebar open. Focus on a row, on Close, on the body.
- Do: `y`, `a`, `n`, `t`, upper case too, and on a non-Latin layout by `event.code`. Again for an init offer. Again with the card arriving while the sidebar is open.
- Expect: nothing sent, the card unchanged. Close it with Esc, focus outside every field, press `y`: one `permission.answer`.

**U3-65 A held key doesn't reach through** (NL2, NL2a, P2.6 P3) [B]
- Setup: focus on Allow once, Ctrl+B, focus on Close.
- Do: press Enter and hold it for 2 seconds. Again on a chat's row whose chat has a waiting card.
- Expect: the sidebar closes and nothing is answered, by the press or by its repeats.

**U3-66 Other keys while it is open** (NL2a, A5) [V]

| Key | Expect |
|---|---|
| Ctrl+S over settings with an edit | nothing sent; the browser's own Save prevented |
| Ctrl+B held | one change only |
| Ctrl+Alt+B, Ctrl+Shift+B | no change |
| Ctrl+J with a chat waiting; Ctrl+N | works as today, and the sidebar closes once the view changes (Q6) |
| Ctrl+S or Ctrl+B with the Delete dialog open | no change; Ctrl+J and Ctrl+N have never stood down for a dialog |

**U3-67 Announcements still speak** (NL2a, P2.6 U6) [V] [B]
- Do: with it open, c2's run ends; a permission card arrives; a send fails.
- Expect: HEARD has each, once. [B] The live regions aren't inside anything inert or hidden (Q8).

**U3-68 A dialog arrives over it** (NL2, NL2a) [B]
- Do: with it open, the daemon stops for good; again with a failed key; again with a project question.
- Expect: the dialog is on top and its buttons work by mouse and by key. After it closes, the sidebar is still open and has the focus, or both are gone if the dialog's action changed the main view. Esc on a dialog that can't be dismissed closes nothing.

**U3-69 Something goes while it is open** (NL2, N1) [V]
- Rows: `chat.deleted` for (a) the open chat, whose row has focus; (b) another chat whose row has focus; (c) the last chat. (d) the connection drops and returns with c2's row gone from the list. (e) activity elsewhere moves the focused row up.
- Expect: focus stays in the sidebar on something in view, never on the body or the inert page (Q7); in (e) on the same chat. In (a) the page under it says "This chat was deleted" once. In all, Esc still closes it and gives focus to something in view.

**U3-70 Crossing the limit** (NL3, UI-1 SB3, N4, A5) [V]
- "Wide choice" is what the user last did there.

| Start | Steps | End |
|---|---|---|
| wide, never touched | shrink; grow | hidden; shown |
| wide, hidden by the user | shrink; grow | hidden; hidden |
| wide, hidden by the user | shrink; open; grow | the layer goes; hidden; focus in the composer |
| wide, never touched | shrink; open; close; grow | shown |
| narrow from the start | grow | shown |
| narrow, open, focus on a row | grow | the layer goes; shown; focus on the same row |
| narrow, open | grow by 50 px, still narrow | still open; same focus |
| narrow, open | 819 to 820 to 819 | hidden |
| wide, focus on a row | shrink | hidden; focus in the composer, or on the view's level 1 heading |
| wide, focus in the composer | shrink; grow | focus never moves |

- After each "grow" nothing is inert. A new window of the same width as the last starts as NL2 and SB2 say: nothing was stored (N4).

**U3-71 Crossing it with something open** (NL3, UI-1 SB1) [V]
- Setup, wide: (a) a chat's menu open; (b) its Delete dialog open; (c) the mode menu open; (d) an unsaved settings edit, focus in the field; (e) text and a pasted chip in the composer.
- Do: shrink across the limit, and back.
- Expect: (a) the menu is closed and focus isn't lost. (b) the dialog stays; Cancel then gives focus to something in view. (c) to (e) unchanged, typed text, caret and chip included.

**U3-72 Events during a resize and a reconnect** (NL3, N3, A5) [B] [S]
- Setup: an answer streams at 50 pieces a second; the width goes 900 to 760 and back, 20 times in 2 seconds. During it: a permission card arrives, a message is queued, a run in another chat ends, the connection drops and returns.
- Expect: at the end the text is whole, with no piece lost or doubled; one card, waiting, that answers to one `y`; one waiting message; the chat at its end is still at its end. The composer's text and caret are kept. The other chat's row follows U3-91. The sidebar is as U3-70 says. Again from two more starts: the chat scrolled to its middle, and 41 px from its end, outside the 32 px that count as the end. In both, the row at the top of the view is the same one and at most 1 px from where it was, each time read once the place has been still for two frames in a row.
- [S] The chat's list turns the browser's scroll anchoring off (`overflow-anchor: none`), so only the app corrects its place.

**U3-73 Waiting chats and the narrow window** (NL2, UI-1 SB5) [V]
- Expect: closed in a narrow window it counts as hidden: SB-3 shows and works as in U1-70 and U1-71. Slid open it counts as shown: no SB-3.

**U3-74 The layer in dark and high contrast** (NL2, N2) [B]
- Expect: in light and dark, the page under the layer is darker than without it, and the sidebar isn't. Under forced colours the sidebar is opaque and has an edge toward the page. [R] The page looks out of reach in all three.

### What must stay in view

**U3-75 The pass mark** (NL4, A4) [B]
- Do: each row at every one of SIZES, light and dark, with a long title and a 200-character folder path. The page is scrolled to its top, then to its end; both times:

| Page or state | SEEN (Q16) |
|---|---|
| a chat with history, 30 lines in the composer | the message box, Send |
| an answer running | the message box, Stop |
| a new chat, with and without the setup card | the message box, Send |
| a short permission card; an init offer; a gate card; a review card, folded and open, inspect and approve | the message box, Send or Stop |
| the task actions; the Discard confirmation | the message box, Send; the confirmation's safe button when it opens |
| a stopped chat; a read-only chat; an install running; an install that failed | the message box, Send or Stop |
| the onboarding chat, running and with a draft | Stop while it runs; O9 B-2's line |
| a chat deleted elsewhere; the start screen | New chat where the view has it |
| settings, with an unsaved edit and with each error | Save; in a low window also Back (25 Dec 2026) |
| settings held; settings unreadable | Save; at the page's top also Acknowledge when held; in a low window also Back (25 Dec 2026) |
| the draft form, first run and again | Accept |
| a Memory page: a list; a memory | Back |
| Memory with a change made outside svapna | Back, Undo |
| Memory that isn't working | Back, Check again |

- And in every row: FITS; the status line's button is SEEN; the focused control, Tabbed to, is SEEN and not under a fixed bar.

**U3-76 The worst pile** (NL4, NL5, A4) [B]
- Setup: `waiting-two` with waiting messages of 500 characters; then add in turn a waiting permission card, the Delete dialog, the open sidebar; at every one of SIZES.
- Expect: the message box and Stop are SEEN until a dialog or the sidebar covers them. With the dialog: Cancel is SEEN and focused. With the sidebar: Close and the focused row are SEEN. FITS throughout.

**U3-77 What gives way, in order** (NL5) [B]
- Setup: a new chat with a ready workspace and ten lines typed; at widths 720 and 1000, 100% and 200%, lower the height from 1000 to 480 in steps of 10, then raise it again.
- Expect: at each height, note what gave way: S, the start text is cut or gone; W, the header's workspace line is gone; C, the composer shows fewer rows than UI-1 MO1 allows it. C never happens without W, and W never without S. Going up gives the same picture at each height as going down. At 1000x800 at 100%, none has given way (Q17).

**U3-78 The workspace line's details** (NL5) [B]
- Setup: SMALL; a ready copy, a read-only chat, a failed install.
- Expect: the toggle is SEEN and named as before. Pressing it shows the whole line's content: the branch and commit, or why the chat can only read, or what the install did. It can be closed again.

**U3-79 One area above the composer** (NL5, A4) [B]
- Setup: `waiting-two` at 720x480 and SMALL, one waiting message 60 lines long.
- Expect: waiting messages, the changed-settings line and the notice lie in one area that scrolls; none of them has a scroll of its own. Stop is outside it and SEEN at each scroll position. By mouse and by Tab, every Edit, Remove and Open settings comes into view and acts on its own message. Removing the last waiting message by key leaves focus on something in view. At 1440x900 with one short message the area has no scrollbar.
- With a waiting card out of view as well, UI-1 PL1's line is SEEN and outside the area (Q18).
- A message goes while its Edit or Remove has focus, by Enter on Remove or because svapna takes it: the same button of the next message has the focus, after the last row the row before it, and with none left the message box. Focus anywhere else doesn't move. [V]

**U3-80 Settings and the form in a low window** (NL5, NL4) [B]
- Setup: 720x480 and SMALL, scrolled to the end; then 1000x800.
- Expect: low: the section links have scrolled away, the save bar is SEEN whole. At the top, a press on each link still brings its heading into view, not under a bar, with focus on it. At 1000x800 the links stay in place, as UI-1 SP5 says (Q17). Focus on a field near the end isn't covered by the save bar. At SMALL at least 180 px is left between the fixed parts (Q19).
- Amended 25 Dec 2026 (NL5 as amended, issue 295): on settings the fixed parts in a low window are two, Back's strip above and the save bar below, and both count for the 180 px, for "not under a bar" and for "isn't covered". The heading and the folder's path scroll away with the links. The form has no Back, so only its save bar is fixed. U3-109 has the strip itself.

**U3-109 Back stays on settings in a low window** (NL5, NL4; issue 295, 25 Dec 2026) [V] [B]
- Setup: settings as they are, held with 5 and with 60 changes, unreadable, and with the Auto notice; at 720x480 and SMALL. LINES is every horizontal line drawn between Back's lower edge and the first thing under it, whatever draws it.
- [V] Back stands before the page's heading and is first in Tab order on the page. It is there once, and a press leaves settings, as before.
- [B] At the page's top and scrolled to its end: Back is SEEN and in the same place, and so is Save. LINES is exactly one; its left and right edges are the pane's, within half a pixel. What scrolls is never seen above it.
- [B] At the end the heading, the folder's path and the section links are out of view.
- [B] Tab from Back to the last control and Shift+Tab back again: each focused control is in view and not under the strip or the save bar, its focus ring included at the strip's side. Back's own ring is whole.
- [B] A section link pressed at the top brings its heading into view under the strip, with focus on it.
- [B] The form at the same sizes: no Back and no line above the heading, at the top and at the end. Accept is SEEN.
- [B] The edge of "low": window heights 540 to 680 in steps of 5, at 100% and 200%, on settings, the form, a Memory list and a Memory page. Settings: at each height either the page scrolls whole, with Back's strip as above, or its heading and links stay with Back. In both LINES under the head is one, never none and never two, and it is the pane's width when the page scrolls whole. Going up gives the same picture at each height as going down. Memory: its line is there once at each height, its edge is where it was (1000x599 and 1000x600, T-M5-204), and its heading stands as far under the line as before.
- [B] A normal window, 1000x800 and 1440x900 at 100%: every part of settings, the form and the Memory pages has the place, size and look it had at base. The Memory pages also in a low window. Compared once, pixel by pixel, for the pull request.

**U3-81 The status line in a narrow window** (NL5) [B] [V]
- Setup: usage with seven-digit counts, a data folder of 120 characters with HS in it, three chats waiting; widths 819 down to 720, at 100% and 200%.
- Expect: what is gone is always the first part of this list: the usage figures, the version, the rest of the folder's name (Q20). Whatever is gone or cut is in a tooltip, whole and escaped, the build id included. The connection state, the sidebar button and SB-3 are always SEEN. The line is one row high and FITS. In a wide window nothing is dropped.

**U3-82 Dialogs in the space they have** (NL5, A4) [B]
- Setup: Delete, key with an error, daemon stopped, connection error, project question with 20 candidates of 200 characters, Auto notice; at 720x480 and SMALL.
- Expect: each lies wholly inside the window with its edge visible, and scrolls inside when it must. Every button comes into view by Tab and by wheel. The button with focus at opening is SEEN. The page behind doesn't scroll.

**U3-83 Cards in the space they have** (NL5, A4) [B]
- Setup: the setup card; the held card with 60 changes; the gate card with a 200-line judge's reason; the review card with 100 paths and an open diff of 300 lines; the Discard confirmation; at 720x480 and SMALL.
- Expect: none is wider than its column. The setup card and the held card are no taller than the space they stand in and scroll inside. The gate and review cards, which are rows of the chat, may be taller than the view; then the chat scrolls through all of them, and their diffs scroll in their own box (Q1). Every button can be brought into view and pressed.
- The held card with 5 and with 60 changes, at both sizes: with the page at its top Acknowledge is SEEN, and it stays SEEN while the card is on screen. At least two lines of the list are left, and the first and the last change can be read.

**U3-84 Menus at the smallest size** (NL4, NL5) [B]
- Setup: SMALL: the mode menu with its three items; a chat's menu on the first and the last visible row of the slid-over sidebar.
- Expect: each menu is inside the window. If it is higher than the room, it scrolls, and End brings its last item into view.

### The permission card in a low window

**U3-85 It opens at its top** (NL5a, A4) [B]
- Setup: `ask-tall` at 720x480 and at SMALL; a chat (a) at its end, (b) scrolled to its middle, (c) opened from the sidebar with the card already waiting, (d) reached by Ctrl+J and by PL1's line.
- Expect: (a), (c), (d): the card's top is at the top of the visible area within 1 px (Q21), its title and reason SEEN. (b) the row at the top of the view keeps its place, and PL1's line shows. A card that fits the area: the chat goes to its end, as today.

**U3-86 Its buttons stay** (NL5a, A4) [B]
- Setup: `ask-tall` at 720x480, tall enough to pin.
- Do: scroll through the card from its top to its end.
- Expect: at every position Allow once, Always allow and Deny are SEEN at the card's bottom edge, with the Always allow line beside them. They cover no text that can't be scrolled clear: the last line of the command can be read whole. The whole command can be reached, by wheel and by keys. `y` works at any of these positions.
- In light, dark and forced colours, at the top, the middle and the end: from the pinned part's top to the bottom edge of the chat's list, nothing of the rest of the card shows, not between the buttons and not below them.

**U3-87 The Always allow line** (NL5a) [B]

| Rule | Expect |
|---|---|
| one line; two lines | shown whole, no scroll |
| six lines | a box two lines high that scrolls, by wheel and by keys, to the rule's last character |
| 1,000 characters with no space, HS inside | wraps in the box, escaped, never cut with an ellipsis |
| Always allow not offered | no line; the buttons alone are pinned |

- The text is exactly the rule from the wire, in P2.6 P2's form.
- A long word in the agent's description wraps inside the card, with the buttons pinned and not.

**U3-88 The four-line edge** (NL5a, A4) [B]
- Setup: `ask-tall`; lower the window's height 1 px at a time.
- Expect: while at least four lines are left between the card's top and the pinned part for the reason and the command, the buttons are pinned. At the first height with less, nothing is pinned, the whole card scrolls with the chat, and every button can be scrolled to (Q22). Both sides of the edge are tried once with each length of rule in U3-87. At SMALL with the six-line rule nothing is pinned.

**U3-89 The card while things change** (NL5a, N3, UI-1 MO2) [B]
- Setup: `ask-tall` pinned, its first lines in view, focus on Deny.
- Do, each alone: type eight lines in the composer; a message is queued; the window grows until the card fits; it shrinks past U3-88's edge; the text size doubles.
- Expect: focus stays on Deny, the card isn't answered, and the command's line at the top of the view keeps its place while the card is still taller than the view. No motion runs. After the answer the card folds; if the chat had been at its end when the card came, it follows new text at its end again (Q21).

### Long content

**U3-90 Code, tables, words and paths** (NL6) [B]
- Setup: an answer with a code line of 400 characters, a table of 12 columns, a word of 300 characters, a path of 300 and a link of 300; a user's message, a chat title and a queued message with the same word; a diff line of 400 in each of the three diffs; at SMALL and 2560x1440.
- Expect: FITS. The code, the table and each diff scroll sideways in their own box, which a key can scroll, and nothing else does. The word, the path and the link wrap; none is cut without a way to read it.

### Finished dot

**U3-91 What sets the dot** (FD1, FD2, A6) [V]
- Setup: c1 is open; c3 is in the list. Changes for c3 come as live `chat.stateChanged`.

| c3 goes | Dot |
|---|---|
| running, idle | yes |
| listed as running by `chat.list` when the window opened, then live idle | yes (Q23) |
| running, a permission waits, answered here or in another window, running, idle | yes |
| running, idle, running, idle in one batch | yes |
| running, idle, running | no |
| running, stopped by the user; running, stopped by an error | no, the pill |
| running, idle with a review waiting | no, the pill |
| then the review is answered in another window: plain idle | no: none comes back later |
| the same two rows with batch 2's gate card waiting, once that is in | no; no |
| stopped, then plain idle | no |
| resuming, idle; resuming, running, idle | no; yes (Q23) |
| idle, idle again with a higher `lastSeq`; a mode change; a title change | no |
| idle in a notification older than the held one | no |
| idle for a chat the window doesn't know, then the list brings it | no |

**U3-92 Which chat is shown** (FD1, A6) [V]
- Setup: c2 is running and was open last. Its run ends while the main view is as below.

| Main view | c2's dot |
|---|---|
| c2 | no |
| c2, in a narrow window with the sidebar slid over it | no |
| c2, with the window hidden or behind another | no |
| c1 | yes |
| settings; the draft form; the start screen; a Memory page | yes |
| settings opened from c2; then Back to c2 | yes; then gone |

**U3-93 Reconnects** (FD2, FD3, A6) [V]

| c3 before the drop | Meanwhile | After, by `chat.list` | Dot |
|---|---|---|---|
| dot | | idle | yes |
| running | the run ends | idle | no |
| running | | running; then live idle | yes |
| running | the run ends | live idle arrives before the list's answer | no |
| dot | a new run started | running; then live idle | gone; then yes |
| dot | a run started and was stopped | stopped | no, the pill, and none after it is idle again |
| dot | the chat was deleted | absent | no row |

- `chat.list` alone, at start or after a reconnect, sets no dot in any row.

**U3-94 What clears it** (FD3) [V]
- Setup: c3 with a dot. Each alone: opened by click, Enter, Ctrl+J, or SB-3's button; a new run; `chat.deleted`; opened, then left again.
- Expect: gone, and not back by itself. Not cleared by: hovering or focusing the row, opening its menu, folding and unfolding its group, hiding and showing the sidebar, a resize across the limit, a rename by its first message, or opening c3 in another window.

**U3-95 The row's name, and a chat titled "finished"** (FD1, A6) [V]

| Chat | Name of the row |
|---|---|
| title `Fix the build`, dot | holds the word "finished" once, before the title and in an element of its own |
| title `finished`, no dot | the title once; no dot element |
| title `finished`, dot | the word and the title, both |
| title HS, dot | the word, then the escaped title |

- When the dot goes, the word goes. The word is nowhere in the row's visible text.

**U3-96 How it looks** (FD1, FD4, N2) [B]
- Setup: a chat with a 200-character title and a dot, one without, one with a pill; light, dark, forced colours; 100%, 200%, and the slid-over sidebar.
- Expect: the dot is left of the title, doesn't touch it and is SEEN beside a cut title. It is neutral, not the accent, with at least 3:1 against the row's background, also on the selected and the hovered row. It shows under forced colours. It doesn't change the row's height. No row shows both a dot and a pill.

**U3-97 Quiet** (FD4, UI-1 SB5) [V]
- Setup: ten chats finish, some while the sidebar is hidden.
- Expect: HEARD gains nothing for the dot, `notifyWaiting` isn't called, SB-3's number and Ctrl+J's choice are what they were, and the window's title is unchanged. The dots are there when the sidebar is shown again.

**U3-98 Only in this window's memory** (FD3, N4) [V]
- Expect: with dots set and the narrow sidebar opened, local, session and indexed storage hold nothing new. A new window on the same relay shows no dot.

## Manual checks, for a person

In the installed app on a real display. None blocks on a number; what looks or works wrong goes to Paril.

- **U3-99 Windows scaling** (NL4) [M] 125%, 150% and 200%: the window at its smallest size and maximised, in a chat with an answer running, settings and the draft form. Expect U3-75's controls in view and no sideways scroll. Drag the window between two displays with different scaling.
- **U3-100 Windows' Text size setting** (NL4) [M] Set it to 150% and 200%, first with the app closed, then with it open. Note whether the app's text grows at all; if so, U3-75 and U3-52 by eye.
- **U3-101 A real resize** (NL3, NL1) [M] While an answer streams, drag the edge slowly across the limit, snap the window to half the screen and back, maximise and restore. Expect no flicker of the sidebar, no lost text and focus where it was.
- **U3-102 A window out of sight** (IC3) [M] Minimise it, let a permission card arrive, restore it. Expect no fade on return, and no work by the page while minimised (Task Manager).
- **U3-103 A screen reader** (NL2a, FD1, SP1) [M] With Narrator: a finished chat's row reads "finished" and then its title; with the sidebar slid over, the page can't be read by the reading cursor, and a card that arrives is still announced; a notice is read once.
- **U3-104 Windows contrast themes** (SP2, IC2, NL2) [M] In a dark and a light contrast theme: card edges, icons, the dot, the slid-over sidebar's edge and the focus ring can all be seen.

## UI-1 checks this batch changes

The browser checks written for UI-1 meet the narrow layout. With step 4's code in, only these change, for the reason given:

| UI-1 case | Why |
|---|---|
| U1-01, U1-24, U1-28 and U1-79 at 720 | the sidebar is hidden there now; the expected results stay, and the checks needed no change for it |
| U1-46, "720x480, sidebar shown" | the sidebar starts hidden (NL2); the setup card must still be wholly in view, and the check needed no change |
| U1-57 at 720x480, "the row is still in view at the page's end" | the links scroll away in a low window (NL5); it stays true at 1000x700 only if that isn't low (Q17). Since 25 Dec 2026 Back stays there (U3-109) |
| U1-66 at 720 | hidden is the starting state there |
| U1-38 and U1-47 in an onboarding chat | an area for notices now stands above the setup bar (NL5); the line must still come directly before the bar, with no text or button between |
| U1-50 at 720x480 | the whole page scrolls there, not the body alone (NL5); the expected results stay |
| U1-79, the focus ring | measured against whatever box clips it, since the header no longer does in a low window |
| P1.6's T-P1.6-179 | the notice stands in the area above the composer (NL5) |
| U1-20 and U1-21, `✓` | a check icon (A1 allows it) |

## Coverage

| Rule | Cases | Rule | Cases |
|---|---|---|---|
| SP1 | 08 to 14, 23, 25 to 29, 31 to 33, 103 | NL3 | 70 to 72, 101 |
| SP2 | 20 to 23, 32, 104 | NL4 | 75, 76, 80, 84, 99, 100 |
| SP3 | 15, 24 | NL5 | 76 to 84, 109 |
| SP4 | 01 to 04, 13, 19, 33 | NL5a | 85 to 89 |
| SP5 | 05 to 07 | NL6 | 12, 26, 27, 90 |
| SP6 | 08, 18 | FD1 | 91, 92, 95, 96, 103 |
| IC1 | 35 to 37, 41 | FD2 | 91, 93 |
| IC2 | 38 to 40, 104 | FD3 | 93, 94, 98 |
| IC3 | 42 to 45, 50, 102 | FD4 | 96, 97 |
| IC4 | 40, 43, 44, 46 to 49, 55 | N1 | 01, 02, 04, 09 to 11, 14, 16, 17, 25, 28 to 30, 32, 34, 39, 41, 64, 69 |
| NL1 | 51 to 54, 101 | N2 | 09, 22, 74, 96 |
| NL2 | 55 to 62, 65, 68, 69, 73, 74, 104 | N3 | 46, 48, 60, 72, 89 |
| NL2a | 60, 61, 63 to 68, 103 | N4 | 18, 70, 98 and every [V] case |

- **Acceptance:** A1: 01 to 03. A2: 05 to 07. A3: 36, 43, 46 to 49. A4: 75, 76, 79, 82, 83, 85, 86, 88. A5: 51, 57 to 59, 62 to 64, 66, 70, 72. A6: 91 to 93, 95.

**Not tested, or only in part:**
- **WL**, because the spec has it checked in review. U3-19 only holds the old strings still.
- **SP4's list of edges and gaps**, because it is before and after shots a person compares [R]. U3-01 and U3-02 check that nothing but the look changed.
- **The Memory page's use of the parts** (SP1, SP3, SP6): the cases of `m5-memory-view-tests.md` check them.
- **NL4's Windows scaling and Text size**, only by hand (U3-99, U3-100), because the preview page can't set them.
- **"Nothing while the window is hidden"** (IC3), only with a stubbed page state (U3-50) and by hand (U3-102), because the browser run always has a visible page.

## Questions for the coder

Each has two readings and the one the cases use. None changes the spec.

- **Q1 NL5, "cards in the page are never taller than the space they have, and scroll inside".** (a) Every card, a gate or review card in the chat included, is at most as tall as the chat's visible area and has its own scroll. (b) A card that is a row of the chat has the chat's whole length, so only its width is bound; cards that stand outside the scrolling rows, and dialogs, are bound both ways. Assumed: (b), since NL5a speaks of cards taller than the visible area and the look rules allow one scroll per page.
- **Q2 NL1, "the text size as drawn".** (a) Worked out again whenever the text size changes, also with no resize. (b) Only on a resize. Assumed: (a); the browser checks double the text without a resize.
- **Q3 NL2, "New chat when no chat is open", over settings or the form.** (a) No chat is shown, so New chat. (b) The chat that Back would return to counts as open, so its row. Assumed: (a), which is how FD1 speaks of the same pages.
- **Q4 NL2, "P2.6 U3's fallback".** U3 names the open chat's row first, but closing hides that row. (a) Skip it: the composer, or the view's level 1 heading as in UI-1 SB3, and not the composer when a card waits. (b) Focus the row all the same. Assumed: (a); a hidden row can't hold focus. When a card waits: the level 1 heading.
- **Q5 NL2, "any press in it that changes the main view closes it".** (a) A press on the row of the chat already open changes nothing, so it stays open. (b) It closes, since choosing a chat is done with the sidebar. Assumed: (b). For New chat: (a) closes on the press, (b) closes when the new chat opens, so a cancelled picker leaves it open. Assumed: (b).
- **Q6 NL2a, Ctrl+J and Ctrl+N with the sidebar slid open.** (a) They work, and the sidebar closes when the view changes. (b) They stand down like Ctrl+S. Assumed: (a), since the spec names only Ctrl+S and the four card keys.
- **Q7 NL2, the focused row disappears while the sidebar is open.** (a) Focus goes where it would on opening now: the open chat's row, its group's head, or New chat. (b) To the nearest row left. Assumed: either passes; the cases only refuse the body and the inert page. I'd take (a).
- **Q8 SP1, a notice's "matching screen-reader role".** (a) Each notice is itself a live region: `status` for quiet and needs you, `alert` for problem. (b) It has a role that isn't live, and P2.6 U6's two regions do the speaking. UI fix round case U6-10 allows exactly one polite and one assertive region, (a) could say everything twice, and a live region inside the page falls silent while NL2a makes the page inert. Assumed: (a) for the roles, with each notice heard once. If both can't hold, "heard once" and U6-10 win, and U3-28's role column is changed. Settled: heard once wins; the two regions speak and a notice has no role of its own.
- **Q9 SP5, "a `.tsx` file outside `parts/`".** (a) The app's own files under `app/src`, without the tests. (b) Also `app/src/tests` and `app/preview`. Assumed: (a); neither of the others ships. Settled: (a).
- **Q10 SP1, "Replaces".** (a) The old class names go. (b) They may stay as the parts' own class names, inside the parts' block. Assumed: both pass; the case only refuses them outside the parts. Settled: (a), the old names are gone.
- **Q11 SP3, which headings count.** (a) Every heading svapna writes on a page or card: not a model's answer, not a dialog's title ("dialogs keep theirs"), not a chat title that only a screen reader gets. (b) All of them. Assumed: (a), with NC-1 and NC-3 as page titles. Settled: (a).
- **Q12 The slide-over's button and panel-left.** The Close button has no string in "Proposed copy", and "no shipped string changes". (a) It reuses a shipped "Close". (b) It reuses SB-1, "Hide sidebar (Ctrl+B)". Assumed: (a). IC1's set has panel-left, yet the icons "replace" seven signs "and nothing else", and panel-left matches none of them. (a) It is the face of UI-1 SB1's button. (b) It is an oversight. Assumed: (a), with the button's name and tooltip unchanged. Settled: (a) for both.
- **Q13 IC1, the licence "in the built app, where a test finds it".** (a) A repo test checks the source file and that the build takes it in, and a check on demand reads `dist`. (b) The app shows it somewhere. Assumed: (a); a place to read it would be a new screen. Settled: (a).
- **Q14 IC2, the line at 200%.** (a) It grows with the icon, to 3 px. (b) It stays 1.5 px. Assumed: neither is tested; only the 1.5 px at normal size is. Settled: (a).
- **Q15 IC3, a card that arrives while the window is hidden.** (a) No fade, then or later. (b) It fades when the window is shown. Assumed: (a): the fade belongs to the moment the event arrives. Settled: (a).
- **Q16 NL4, "each page's main button".** (a) Save on settings also while held, with Acknowledge in view at the page's top as UI-1 HC4 has it. (b) While held, Acknowledge is the main button and must stay in view at any scroll. Assumed: (a). On the form it is Accept, on the start screen New chat. A card's own buttons in the chat aren't the page's main button: they must be reachable, not always in view.
- **Q17 NL5, "in a low window".** The spec gives no height. (a) Things give way only when the room runs out. (b) Below one fixed height. Assumed: (a): 720x480 is low at both text sizes, 1000x800 at 100% isn't. Between them the cases check only the order. The spec also says "on settings and the draft form the section links scroll away", but UI-1 gives the form no section links: (a) only its save bar matters there, (b) the form gets links. Assumed: (a).
- **Q18 NL5 and UI-1 PL1.** Is the line "svapna is waiting for your permission. Show it" one of the "notices above the composer" that share the scrolling area? (a) No, it stays over the chat's bottom edge. (b) Yes. Assumed: (a); inside the area it could be scrolled out of sight.
- **Q19 Look rule 12** asks for 180 px of content between the fixed parts at 720x480 with 200% text. NL4 doesn't repeat it. (a) It binds UI-3's settings and form. (b) It is for new screens only. Assumed: (a) for settings and the form; for the chat it is noted in the pull request, not failed. Settled: (a).
- **Q20 NL5, the status line "drops its usage figures, then the version, then shortens".** (a) One after another, as the room runs out. (b) All three at once in any narrow window. Assumed: either passes, since the case checks only the order. "Each stays in a tooltip": (a) on whatever part of the line is left, (b) on the part's own place. Assumed: (a).
- **Q21 NL5a, opening and after.** (a) A chat opened with a tall card waiting also shows the card's top, and once the card is answered the chat follows its end again, since the app moved it and not the reader. (b) NL5a is for a live arrival only, and the chat stays where the scroll left it. Assumed: (a). An init offer, which has the same shape, is read the same way.
- **Q22 NL5a, "fewer than four lines for the reason and the command".** (a) Four of the command's line heights, counted over everything between the card's top edge and the pinned part. (b) Each text by its own line height, without the title and the agent's description. Assumed: (a). A case at the edge allows one line height either way until this is answered.
- **Q23 FD2, "from running, in this same connection".** (a) It's enough that this connection knows the chat was running, also from `chat.list`; only the change to idle must be live. (b) The change to running must have been seen live too. Assumed: (a). A chat that goes from resuming straight to idle was never running, so no dot.
- **Q24 NL2, a double click on the dimmed layer.** Closing is instant, so the second click of a double click lands on the page, perhaps on Allow once. (a) It is an ordinary click on what is there. (b) It is swallowed. The spec doesn't say; N3 speaks of motion only. Assumed: (a). Settled: (b), since an unread command could be allowed that way; U3-60 covers it.
