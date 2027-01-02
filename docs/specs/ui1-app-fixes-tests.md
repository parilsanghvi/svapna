# UI-1, app fixes: test cases (written from the spec, before any code)

Test agent, 23 Dec 2026. Source: [ui1-app-fixes.md](ui1-app-fixes.md) as approved on 23 Dec. Also read, for the rules it cites: O9, P2.6, P1.6, P2.8 and A4 specs, and the conventions at the top of [o9-app-tests.md](o9-app-tests.md). No file under `app/`, `crates/` or `scripts/tests/`, and no diff, was opened. Names of selectors and fields are placeholders; automation maps them without changing a case. "(Qn)" marks a reading listed under "Questions for the planner".

## Conventions

- **[V]** vitest in jsdom: the real app on the fake relay (FR), as O9's [A]. **[S]** vitest that reads repo files. **[B]** the browser, `ui-shots.mjs` on the preview page, on demand; the sidebar is shown and the height is 800 unless said. **[R]** looked at in the pull request's shots.
- Fixtures are O9's: projects `alpha` (p1: chats c1 empty, c2 with history, onboarding o1) and `beta` (p2: c3), DEF, CFG-A, PROP, G-MIX, RC-AP, RC-IN; **HS** is the string with a bidi control, a zero-width space, HTML and a link. SENT(m) is the requests FR saw for method m. "In view" is stubbed in [V] by the rects P2.6's cases use.
- **TONE** of an element is `muted`, `danger` or `strong`, read from its class in [V]; U1-17 ties each tone to its computed look.
- Exact strings come from a copy table in the test file, typed from the spec's "Proposed copy", never imported from `copy.ts`.
- **Every [V] case also ends with:** no `permission.answer`, `gate.answer` or `review.answer` was sent except by a card's own button or key in that case (N1); `localStorage` and `sessionStorage` are unchanged, and only known Tauri commands were called (N6); every string from the wire shows escaped (N3).

## PR1: LY1

**U1-01 Nothing pushes the pane past the window** (LY1, A1) [B]
- Setup: c2 running, so Stop shows. Rows: (a) a queued message of 200 `x`, no spaces; (b) a folder path of 200 characters; (c) both; (d) a short message and path. Widths 720, 1000, 1440.
- Expect, all 12: the page's `scrollWidth` is at most its `clientWidth`, and so is the main pane's; the rects of Stop, Edit and Remove lie wholly inside the window and have a size above 0. In (b) and (c) the header's path is cut with an ellipsis; in (d) at 1440 it isn't cut.

**U1-02 The header's path in full, escaped** (LY1, N3) [V]
- Setup: a folder path of 200 characters that holds U+202E and U+200B.
- Expect: the tooltip is the whole path with `<U+202E>` and `<U+200B>` in place of the two characters; neither raw character is in the tooltip or the text.

## PR2: colours, review card, rest of layout

### Layout

**U1-03 One column** (LY2, A1) [B]
- Setup, at 1000 and 1440: (a) c2 open; (b) the settings page with an unsaved edit; (c) the draft form.
- Expect: the left and right edges of the header's content (a), the save bar's content (b) and the form bar's content (c) are each within 1 px of their column's. So are the composer's box's (a), against the header's and the chat rows' (the planner, 23 Dec). The column is centred in the pane within 1 px and no wider than `--content-width`. The status line's left edge is the window's, not the column's.

**U1-04 Build id** (LY3, A11) [V]
- Expect: with version `2.3.0` and build `abc1234`, the status line's text has `daemon 2.3.0` and not `abc1234`; that text's tooltip has `abc1234`.

**U1-05 One level 1 heading per view** (LY4, A11) [V]
- Rows: a chat with history, a new chat, an onboarding chat, the settings page, the draft form, the start screen (from PR3), a chat deleted from another window.
- Expect: exactly one level 1 heading each, named, in order, by: the chat's title, the chat's title, `Setting up checks`, `Settings for alpha`, `Settings drafted for alpha`, NC-1, `This chat was deleted`. Where the chat's title isn't visible, its heading is still found by role. Gate, review, permission and setup cards and task dividers have level 2 titles (Q1).

**U1-06 The model's headings** (LY4, A11) [V]
- Setup: a model message with headings of level 1 to 6.
- Expect: they render at levels 3, 4, 5, 6, 6, 6. A user's message `# x` makes no level 1 or 2 heading.

**U1-07 Menu keys** (LY5, A11) [V]
- Setup: a chat's menu opened from its button; for the disabled row, disconnect first.

| Act | Expect |
|---|---|
| open | focus is on the first enabled item; with none enabled, on the menu itself |
| Down, Up, Home, End | focus moves to the next, previous, first, last enabled item; it never lands on a disabled one (Q2) |
| Enter, Space on an item | that item's action once, menu closed |
| Enter, Space with focus on the menu itself | nothing sent, menu open |

**U1-08 Closing a menu** (LY5, A11) [V]
- Setup: c2 running. The chat's menu opened (a) by its button, (b) by right-click on the row.

| Act | Expect |
|---|---|
| Esc | closed; focus on the button (a) or the row (b); SENT(`chat.cancel`) empty; a second Esc then stops the answer as today |
| Tab; Shift+Tab | closed; focus on what opened it; SENT(`chat.setMode`) empty |
| click on the composer | closed; focus in the composer |
| click on plain text that takes no focus | closed; focus on what opened it |

**U1-09 Card keys stand down while a menu is open** (LY5, N1, A9) [V]
- Setup: a live permission card in view that offers Allow and remember and has T's action. Open a chat's menu, press `y`, `a`, `n`, `t`. From PR3, repeat with the mode menu.
- Expect: nothing sent and the card unchanged. Close the menu, move focus out of every field, press `y`: one `permission.answer`.

**U1-10 Table headers** (LY6, A11) [B]
- Setup: a model message with a table whose columns are `---`, `:---`, `:---:`, `---:`.
- Expect: the header cells' computed `text-align` is left (or start), left, center, right.

**U1-11 Scrollbars** (LY7) [B]
- Setup: c2 with long history, a long sidebar, a long command in a card, a long settings page. Then with forced colours on.
- Expect: every element that scrolls has computed `scrollbar-width: thin` and `scrollbar-color` of `--border-field` on transparent. The chat has `scrollbar-gutter: stable`: the first row's text has the same width before and after enough rows arrive to need a bar. With forced colours, no element keeps the app's `scrollbar-color`. [R] Paril compares with #72's picture.

### Colour

**U1-12 Contrast from the tokens** (CO1, CO2, CO4, A2) [S]
- Setup: parse `tokens.css`, light and dark; compute the WCAG ratios in the test.

| Pair, in both themes | At least |
|---|---|
| `--border-field` on the page, panel and raised backgrounds, and any other a field sits on | 3 |
| `--muted` on each field background | 4.5 (Q3) |
| `--added` on the diff's background | 4.5 |

- Also: `--border-field` is `#85827b` / `#86837b`, and `--added` is `#2b6a3a` / `#7fc18b`.

**U1-13 Fields use them** (CO1, CO2) [B]
- Setup: both themes; one-line box, multi-line box, number box, choice box, the composer's box, the key card's input.
- Expect: each one's border at rest is `--border-field`; each placeholder is `--muted` at opacity 1. A card's edge and the sidebar's edge are still `--border`, not `--border-field`.

**U1-14 The accent** (CO3, A2) [S] [B]
- [S] `--accent-text` is in no file under `app/src`. `var(--accent)` is used only in rules whose selector is the live ask card's (Q4).
- [B] The "working" and "resuming" pills and a link in an answer have the text colour; the link is underlined.

**U1-15 Added lines** (CO4, A2) [V] [B]
- Setup: a review diff, an `edit_file` ask card, a script's diff, each with one added, one removed and one plain line.
- Expect: in all three the added line's visible text starts with `+` and its colour is `--added`; the removed line's starts with `-` and isn't `--added`; the plain line has the text's own colour.

**U1-80 The app's own boxes, radios and scrollbars** (A2; met by Paril, 23 Dec) [B]
- Setup: both themes; the draft form with its first suggested command ticked and the others not; the settings page with its choices. Read the pixels of the picture, not the stylesheet.
- Expect, dark: the inside of every unticked box and every unselected radio is within 3:1 of the page's background, so it doesn't look filled; a ticked or selected one's inside is at least 3:1 from an empty one's; no pixel of the page's scrollbar is lighter than `--border-field`.
- Expect, light: the boxes, radios and scrollbar have the same pixels as with the engine's default (`color-scheme: normal`), which is how they were before.

### Review card and divider

**U1-16 Strip results** (RV1, A3) [V]
- Setup: a `taskFinished` for each row. Words are G-9's.

| Layer | Words | TONE |
|---|---|---|
| tests passed; constraints passed; completion `done` | Tests passed; Constraints passed; Judge: done | muted |
| tests failed by exit code, by time-out, by couldn't start | Tests failed: `<name>` | danger |
| constraints failed | Constraints failed: `<name>` | danger |
| completion `notDone`, layer `failed`; layer `disputed` | Judge: not done; Judge: still not done | danger |
| tests, constraints `notRun`, `denied` | Tests not run: you declined a check; the same for Constraints | strong |
| completion `unsure`; `couldNotRun`; `stopped` with no verdict | Judge: not sure; Judge couldn't run; Judge stopped | strong |
| unknown layer; unknown state; unknown verdict | A check svapna can't describe ran | strong |
| `checks: "noneRan"` | No checks ran | muted |
| `failedRuns: 2`, all passed | after 2 failed runs | muted |

- Opened list, by the check's own result, inside a failed layer: `passed` muted; `failed (exit code 2)`, `timed out`, `couldn't start` danger; `stopped` and an unknown result strong.

**U1-17 What a tone looks like** (RV1) [B]
- Expect, in both themes: `muted` is `--muted`; `danger` is `--danger` with weight 600; `strong` is the text colour with weight 600.

**U1-18 git's header lines** (RV2, N2, A4) [V]
- Setup: `review.diff` answers with each text. H4 = `diff --git a/x b/x`, `index 1..2 100644`, `--- a/x`, `+++ b/x`.

| Text | Shown lines, in order |
|---|---|
| H4, `@@ -1,2 +1,2 @@`, ` a`, `-b`, `+c` | from `@@` on: all four |
| new file with one line: H4 with `new file mode 100644` | `new file mode 100644`, `@@…`, `+…` |
| empty new file: `diff --git`, `new file mode 100644`, `index` | `new file mode 100644` |
| mode only: `diff --git`, `old mode 100644`, `new mode 100755` | the two mode lines |
| rename only: `diff --git`, `similarity index 100%`, `rename from a`, `rename to b` | the last three |
| in a hunk: `--- x` (a removed `-- x`), `+++ y` (an added `++ y`), ` diff --git z`, ` index 1` | all; the first removed, the second added, the rest plain |
| two files, both with hunks | each file's lines from its `@@` on; neither H4 |
| two files, the second only `diff --git` and `index` | the first file's hunk; both of the second's lines |
| starts at `--- a/x`, `+++ b/x`, then `@@` | from `@@` on |
| only H4 | all four, plain: not added, not removed |

**U1-19 Nothing else hides lines** (RV2, N2) [V]
- Setup: an `edit_file` ask card whose old and new text hold `--- a/x`, `+++ b/x`, `index 1`, `diff --git a b`; a script's diff with the same rows.
- Expect: every line shows. In the review card, a text with 300 hunk lines shows 300.

**U1-20 The tick** (RV3, A3) [V]
- The task has changes and its strip passed unless said.

| Task | Tick |
|---|---|
| the user chose Keep | yes |
| brought back; finished with no changes, `noneRan`; marked done by the user, brought back | folded |
| `failedRuns: 2`, then passed, brought back | folded |
| closed as abandoned, with or without changes | no |
| brought back, but the strip has: failed, not done, still not done, declined, not sure, couldn't run, unknown | no, each |
| covered by a pending review card | no |
| after Bring back, before its event ("Not brought back yet") | no |
| "Not brought back"; held; `applyFailed` | no |
| discarded | no tick in its line, as today |

- "Yes" shows `✓` beside the title; "no" shows the same title words with no `✓` in the divider; "folded" is P2.6 T1a's closed line, with no `✓` (24 Dec; [T-FL-01](p2.6-finished-line-tests.md)).

**U1-21 The tick follows the live state** (RV3) [V]
- Do: push `taskFinished`, then `reviewCard`, then `reviewCardAnswered bringBack`, then `taskBringBackHeld`, then `taskBroughtBack`.
- Expect: after the card, no tick; after the answer, no tick; after held, no tick; after brought back, P2.6 T1a's line with no tick, open since the task waited on screen. A replay of the whole list gives the last state only, closed.

**U1-22 The card's parts** (RV4, RV6) [V]
- Setup: RC-IN with one task; with two tasks; a reason with 100 paths.
- Expect: DOM order header, reasons, sections, tasks, buttons. Two tasks: their parts start with `Task 1 of 2` and `Task 2 of 2`. One task: no `Task 1 of`. Every reason keeps its full line and all 100 paths. [R] The gaps are equal.

**U1-23 Whose words** (RV5, N3) [V] [B]
- Setup: HS as the agent's summary and reason and as the judge's reason, on the card and in an opened divider.
- [V] Each text follows its own label `The agent says:` or `The completion judge says:`, escaped, inside a quoted block that holds none of svapna's lines; on the card the strip, the judge's words, then the agent's; on the divider the judge's words come last. No label without text.
- [B] The label is `--muted`; the block has a left border of `--border` and its text starts to the right of the label's left edge.

## PR3: the chat

### Composer and mode

**U1-24 The composer grows and stops** (MO1, A9) [B]
- Setup: windows 1000x900 and 720x480. Limit L = the smaller of 10 line heights and 40% of the window's height, on the text box without its padding (Q5).
- Expect: empty, one row; 3 lines, three rows; one long wrapped line of 4 rows, four rows; 30 lines, L within 1 px, and the box scrolls while Send stays in view. Deleting back to 2 lines gives two rows.

**U1-25 Its height follows the text** (MO1) [B]
- Expect: after Send, one row. A chat with a 6-line draft, then one with none, then back: 6, 1, 6 rows. A paste of 40 lines shows as one chip: one row.

**U1-26 The chat holds still** (MO2, A9) [B]
- Setup: a long chat (a) at its end, (b) scrolled to its middle. Changes: type 8 lines; clear them; a queued message appears; the held line (from PR4) appears.
- Expect: (a) the last row's bottom stays at the scroll area's bottom within 1 px. (b) the row at the top of the view keeps its offset within 1 px.

**U1-27 Inside the box** (MO3, A9) [V] [B]
- [V] DOM order: text, mode, Send; while running, Stop is in Send's place. Shift+Tab in the text box: one `chat.setMode`. Shift+Tab on Send: focus goes to the mode button; on the mode button: to the text box; nothing sent for either.
- [B] The mode and Send lie inside the composer's border, below the text, at its left and right.

**U1-28 The mode menu** (MO4, LY5, A9) [V]
- Do: click the mode with `autoAvailability` as below, from Ask and from Accept edits.

| Availability | Items |
|---|---|
| `on`, `dev` | Plan, Ask, Accept edits, Auto |
| `off`, missing, an unknown value | Plan, Ask, Accept edits |

- Expect: the click sends nothing. Items hold what Plan mode (b7) says of itself, MO-1, MO-2, MO-3. Only the current mode is checked, and it has focus. U1-07's keys and U1-08's closing rows hold with the mode button as opener. [B] The menu lies above the button and inside the window at 720x480.

**U1-29 Choosing a mode** (MO4, A9) [V]

| Do | Expect |
|---|---|
| choose the other of Ask and Accept edits, by click, Enter, Space | one `chat.setMode` with it; the label is unchanged until `modeChanged`, then changes |
| choose the current one | nothing sent; menu closed |
| open while disconnected, or while a `chat.setMode` is in flight | every item disabled; focus on the menu; a click on an item and Enter send nothing |
| the connection drops while the menu is open | the items become disabled; nothing is sent, also not after reconnect |

**U1-30 The notice comes first** (MO5, N4, A4 M5, A9) [V]
- Do: choose Auto from Ask, and again from Accept edits.

| Project's accepted version | Then | Expect |
|---|---|---|
| current | | `chat.setMode auto` only; no notice |
| none; older | | the notice opens; nothing sent |
| none | Turn on Auto | `autoNotice.acknowledge`, then after its success `chat.setMode auto` |
| none | Turn on Auto, and the acknowledge fails | no `chat.setMode` |
| none | Not now; Esc | nothing sent; still in Ask, or in Accept edits |
| none | Not now, then choose Auto again | the notice opens again |

**U1-31 The menu and Shift+Tab's skip** (MO5, MO6, A4 M4) [V]
- Setup: not accepted; the chat in Accept edits.

| Do | Expect |
|---|---|
| menu, Auto, Not now, then Shift+Tab | the notice opens: the menu set no skip |
| Shift+Tab, Not now, then menu, Auto | the notice opens in spite of the skip |
| then Not now, then Shift+Tab | `chat.setMode ask`: the skip was not used up |

**U1-32 A changed notice** (MO5, MO6, A4 I2, A9) [V]
- Setup: a chat in Auto with `autoDegraded: ["noticeChanged"]`, availability `on`.
- Expect: the label is `Auto (asks: notice changed)`; the tooltip ends with MO-5 and has no "Click here to read". A click opens the menu, not the notice; Auto is checked and holds MO-4. Choosing it opens the notice; Turn on Auto sends `autoNotice.acknowledge` only. In Auto with no cause, or with only `elevated`, no MO-4 shows and choosing Auto sends nothing. A chat in Ask shows no MO-4 (Q6).

**U1-77 A chat in Auto while Auto isn't offered** (MO4, MO6) [V]
- Setup: a chat in Auto, availability `off`; then the same with `autoDegraded: ["noticeChanged"]`.
- Expect: the label still names Auto, as A4 has it. The menu has Ask and Accept edits only, neither checked, and opens on the first one. The tooltip has neither MO-5 nor "Click here to read". Choosing Ask sends `chat.setMode ask`.

**U1-33 Shift+Tab unchanged** (MO6) [V]
- Expect: with the notice accepted, three presses in the text box send accept edits, auto, ask, each after the last `modeChanged`. With `off`, two modes. A repeat, a press during composition, one in flight and one while disconnected send nothing.

### Copy

**U1-34 A code block, exactly** (CB1, A12) [V]
- Setup: a stubbed clipboard; fenced blocks: (a) `  x`, tab `y`, a last blank line; (b) a language tag and `a<b>&`; (c) HS inside.
- Expect: the clipboard gets the lines between the fences joined by LF: `"  x\n\ty\n"`, `"a<b>&"`, and (c)'s raw characters, not the shown escapes or `Copy` (Q7).

**U1-35 Where there is no block button** (CB1) [V]
- Expect: none on inline code, a permission card's command, a script, a diff on any card, or a gate card. The buttons those had before stay.

**U1-36 A whole answer** (CB2, A12) [V]
- Setup: a run of two model messages with a tool call between; markdown with a table, a link and a heading.
- Expect: while running, no answer Copy on either. After the run ends by finishing, by a stop, by a failure: one under each. Pressing the first gives that message's Markdown as sent, `##` and all, and nothing of the second. An earlier run's messages keep theirs while a new run goes. None under a user's message.

**U1-37 Reach, words and failure** (CB3, A12) [V] [B]
- [V] Tab reaches both kinds; each is named `Copy`. After success it reads `Copied`, and the polite region says so once. When the clipboard refuses: it reads `Couldn't copy` for as long as `Copied` would, the polite region says so, and `Copied` shows nowhere.
- [B] With no hover both are invisible; hover of the message or block, and focus, show them; the rects of every text line are the same before and after.

### A waiting card out of view

**U1-38 When the line shows** (PL1, A8) [V]

| Waiting in the open chat, out of view | Line |
|---|---|
| permission | PL-1 |
| gate card | PL-2 |
| review card, chat idle | PL-3 |
| init offer | PL-4 |
| review card, chat running | none |
| any of the four, partly in view | none |
| answered, cancelled or folded | none |
| a held-settings line or a setup card | none |
| a permission waiting in another chat | none |

- Scrolling the card into view removes the line; out again brings it back. In an onboarding chat with a permission it shows directly before B-2's line. For permission and init: whenever the line shows, `y` with focus outside every field sends nothing.

**U1-39 Which one** (PL4, A8) [V]
- Setup: permission, gate and review cards waiting in one idle chat, by pushed records.
- Expect: all out of view, PL-1. Permission in view, the others out, PL-2. Permission and gate in view, PL-3. All in view, none.

**U1-40 A click** (PL3, N1, A8) [V]
- Setup: text `ye` in the composer, focus there; a permission card out of view.
- Do: click the line (Q8), then type `a`.
- Expect: the card scrolls into view; focus never left the composer; its text is `yea`; nothing is sent; the open chat is the same. With focus in the sidebar before the click, it is still there after.

**U1-41 A key** (PL3, N1, A8) [V]
- Do: Tab to the line, press Enter, then Enter again, also as a repeat. The same with Space. For each card kind.
- Expect: the card itself has focus, none of its buttons; nothing is sent by either press.

**U1-42 It moves nothing** (PL2, A8) [B]
- Setup: a long chat with a waiting card; an open task with its buttons at the chat's end.
- Expect: as the line comes and goes, the scroll area's `clientHeight`, `scrollHeight` and `scrollTop` don't change. The line's bottom is at the composer's top within 1 px. Its left and right edges are the composer's within 1 px at 1000 and 1440. Scrolled to the end with the line showing, no task button or last text line overlaps it. With nothing waiting, the spare room at the end is the same.

### Start screen and setup card

**U1-43 No chat open** (NC1, A13) [V]
- Setup: (a) no chats at all; (b) chats exist, none open (Q9).
- Expect: NC-1 as the level 1 heading, NC-2 under it, a New chat button that shows Ctrl+N and starts a new chat. NC-3 is absent.

**U1-44 A new chat** (NC2, A13) [V]

| Chat, no `userMessage` | NC-3 | NC-4 |
|---|---|---|
| workspace ready; preparing; installing | yes | yes |
| read-only; failed; damaged | yes | no |
| with only a `modeChanged` record | yes | yes |
| history not loaded yet | no | no |
| onboarding | no | no |
| has a `userMessage`, also one whose run was stopped | no | no |

- The folder in NC-4 is escaped (HS). When the first `userMessage` arrives both go (Q10) and don't come back. [B] The text is centred in the empty pane.

**U1-45 The setup card** (NC3, A13) [V] [B]
- [V] Heading `Set up checks for this project?`, the line C-2, buttons Set up (primary) and Skip (ghost), in that order; with a waiting draft, Review the draft is primary. Each still sends what O9 C3 to C5 say; a second new chat follows O9 C1 as before.
- [B] It has a `--border` edge and the chat column's left and right edges, within 1 px.

**U1-46 The smallest window** (NC4, A13) [B]
- Setup: 720x480, sidebar shown, a new chat with the setup card.
- Expect: the whole card, the composer and Send are inside the window with no scrolling, and NC-3 and NC-4 overlap none of them; they may be cut or gone. At 1000x800 all are shown.

## PR4: settings

### Changed settings

**U1-47 One line in a chat** (HC1, HC2, A5) [V]
- Setup: p1 `changedOutside` with 3 changes, then `unreadable`; c2 open, then o1.
- Expect: above the composer HC-1, then HC-3, naming `alpha` escaped, with one button `Open settings`; in o1 it is directly above B-2's line. No change row, `Acknowledge`, problem or file path. The button opens p1's settings page with the card first after the header and SENT(`projectConfig.acknowledge`) empty. State `ok` removes the line. A chat of `beta` has none.

**U1-48 The draft form's line** (HC1, SP1, A5, A6) [V]
- Setup: PROP's form with a tick, an edited command, an added glob and criteria text; then p1 goes `changedOutside`.
- Expect: HC-1 with Open settings at the form's top, no card or `Acknowledge`; Accept disabled. Open settings, then Back: the form with the tick, edit, glob and text as they were. Nothing was sent.

**U1-49 Not named twice** (HC3, A5) [V]
- Setup: p1 and p2 both held.

| On screen | Status line has H-9 for |
|---|---|
| a chat of p1; p1's settings; p1's draft form | beta only |
| a chat of p2 | alpha only |
| a chat of a third project; the start screen | both |

**U1-50 Many changes** (HC4, A1) [B]
- Setup: 60 changes; windows 1000x700 and 720x480.
- Expect: the card's edges are the column's (1 px); its list scrolls inside, no taller than half the window; Acknowledge is wholly in view with the page at its top. With 2 changes the list doesn't scroll.

**U1-51 The count** (HC4, HC5, A5) [V]

| Changes | HC-6 (Q11) |
|---|---|
| 14 lines, 3 marked | 14 changes, 3 marked |
| 2, none marked | 2 changes |
| 1, marked or not; an empty list | no count |
| one check changed in command, folder and time limit, plus a criteria change | 2 changes, 2 marked |
| one added check (3 entries) and a new order | 2 changes, 1 marked |

- It stands before the list, and Acknowledge sends the shown hash.

**U1-52 The marks** (HC5, A5) [V]
- Setup: the pure function and one rendered list. L = `can loosen a guard`, R = `runs without asking`.

| Change | Marks |
|---|---|
| check added; removed | R; L |
| check's command; folder; time limit changed | L R; L R; none |
| checks' order | none |
| install empty to `x`; `x` to `y`; `x` to empty | R; R; none |
| test files, check config, critical paths: entry removed; added | L; none (each list) |
| criteria `x` to `y`; `x` to empty; empty to `x` | L; L; none |
| review minimum inspect to approve, inspect to auto, approve to auto; the three reversed | L; none |
| default mode ask to acceptEdits, ask to auto, acceptEdits to auto; the three reversed | L; none |
| ignored files: added; removed | L; none |
| gate retries up; down; escalation either way | none |
| unknown field; unknown `change`; unknown check attribute; review minimum or mode with an unknown value before or after | L |

- Each mark is text in its row. No row or line says that an unmarked change is safe. An unknown field shows no raw name.

**U1-53 Groups and order** (HC5, O1 H6, A5) [V]
- Setup, in this order: gate retries; tests `unit` time limit; constraint `unit` removed; a test file added; tests `unit` command; criteria changed; tests `e2e` added (3 entries).
- Expect: tests `unit` (both entries together, `can loosen a guard` and `runs without asking` once each), constraint `unit`, criteria, `e2e`, then gate retries, test file. The two `unit` checks aren't merged. The full name, command, folder and time limit of `e2e` show.

### Settings page

**U1-54 Where Back goes** (SP1, A6) [V]

| Before the page | Meanwhile | Back shows |
|---|---|---|
| c2 | | c2 |
| the draft form with edits | | the form, same edits |
| the start screen | | the start screen |
| a memory page | | that page |
| c2 | p2's settings from p1's | c2 |
| c2 | c2 is deleted elsewhere | the start screen |
| the draft form | its chat is deleted | the start screen |
| c2, back, then c3 | | c3 |
| the form, then Accept | the page opened by Accept | no form with old ticks (Q12) |

- Back is the page's first control, before the heading (until 25 Dec 2026 the header's first control; issue 295), named SP-1, and sends no write. Focus: the form's or start screen's level 1 heading; in a chat, the composer, or not the composer while a card waits.

**U1-55 Esc** (SP2, SP3, A6) [V]; the list row [B]

| Esc pressed | Expect |
|---|---|
| focus on the page, a button, a tick or a closed choice box | as Back |
| a repeat; with Ctrl, Alt or Shift | stays |
| in a one-line, multi-line or number field; ending a composition | stays; the text is kept |
| an open choice list; a rule's Remove confirmation; the Auto notice | only that closes; the next Esc, outside a field, goes back |

- With an unsaved edit: no question; reopened, the page shows the edit and `Unsaved changes`. Every row with c2 running: SENT(`chat.cancel`) empty, also when the key is held past leaving.

**U1-56 Ctrl+S** (SP4, A6) [V]

| State | Expect |
|---|---|
| a valid edit, focus in its field or elsewhere | one `projectConfig.set`, the same as Save's |
| an edit with an empty check name | nothing sent; the line at the field; focus on it |
| no change; held; disconnected; a save in flight; a repeat; the Auto notice open | nothing sent |
| the draft form with ticks; a chat; the start screen | nothing sent |

- In every row the key's default is prevented.

**U1-57 Section list** (SP5, A6) [V] [B]
- [V] Links `Checks`, `Review`, `New chats`, `Rules`, in that order, equal to the shown sections' headings; none for Run onboarding again. While `unreadable`, a section not on the page has no link. A press focuses that section's heading and sends nothing.
- [B] At 1000x700 and 720x480, after each press the heading's top is at or below the row's bottom, and the row is still in view at the page's end.

**U1-79 Back lines up** (LY2, SP1) [B]
- Setup: the settings page at 1440x900 and 720x480, Back focused by key.
- Expect: the left edge of Back's text and of the first link's text is within 1 px of the title's text. Back's focus ring shows and lies wholly inside the header, which hides its overflow. Since 25 Dec 2026 (issue 295) what hides it is Back's own strip above the header, and the ring is whole on all four sides.

### Draft form

**U1-58 Tick all** (DF1, DF2, N5, A7) [V]
- Setup: a proposal with 2 suggestions in every list, an own added test file, a criteria tick, a tick on one check.
- Expect: `Tick all` beside Test files, Check config and Critical paths only: none for Tests, Constraints, the install command or Ignored files. Nothing starts ticked. On Test files it ticks its two; the added file, the other lists, checks and install are unchanged; it reads `Untick all`, which unticks the two. Ticking both by hand also gives `Untick all`; unticking one gives `Tick all`. A list with one suggestion, or none, has no button. Nothing is sent.

**U1-59 When Skip and Close ask** (DF3, N5, A7) [V]
- Rows: a tick on a glob; a tick on a check; an edited suggestion; an added item; a removed saved item; criteria text; the criteria tick; each value under More settings; nothing touched; a tick put on and taken off (Q13). Each for Skip (no settings file) and Close (one exists).
- Expect: all but the last two ask with DF-3 and send nothing yet. The last two act at once: Skip sends one `projectConfig.set` with DEF and `baseHash: null`; Close sends nothing.

**U1-60 The confirmation** (DF3, P2.6 T4, N5, A7) [V]

| Do | Expect |
|---|---|
| it opens | DF-6 has focus; the other button is DF-5 on Skip, DF-4 on Close |
| Enter at once; Esc; DF-6 | closed; form and edits as they were; nothing sent |
| DF-5 | one `projectConfig.set` with DEF; then the chat that opened the form |
| DF-4 | nothing sent; that chat; edits gone |
| disconnected; a save in flight | DF-5 disabled, DF-4 and DF-6 enabled; nothing sent after reconnect |
| open another chat from the sidebar instead | no question; edits kept |

- If DF-5's save fails, the form stays with its edits and an error line (Q14).

**U1-61 A form left open** (DF4, N5, A7) [V]
- Do: tick and edit, leave by the sidebar, open the same draft from o1's row, and from a new chat's `Review the draft`.
- Expect: the same edits both times. After each of Accept, a confirmed Skip, a confirmed Close: opened again, nothing is ticked. A new app store shows none (N6).

**U1-62 Another draft** (DF4, N5, A7) [V]
- Setup: draft A with edits left open; draft B in project beta. Press B's `Review the draft`.
- Expect: DF-3 with DF-4 and DF-6. DF-6: B doesn't open, A's edits remain. DF-4: B opens untouched, and A opened again has no edits. With A untouched, or after `chat.deleted` for A's chat, B opens with no question.

**U1-78 The draft's chat is deleted** (DF4, P2.6 X4) [V]
- Setup: a draft form with a tick and an edit; `chat.deleted` arrives for its chat (a) with the form on screen, (b) with the form left by the sidebar and c1 on screen.
- Expect: (a) the form closes with no question, the start screen shows, and "This chat was deleted" shows once. (b) c1 stays on screen. In both the edits are gone: another draft opens with no question, and nothing is sent.

**U1-63 After Acknowledge** (DF5, HC1, A7) [V]
- Setup: a re-run form for CFG-A at hash HA with a tick, an edited suggestion, an added check, a removed saved check, criteria text and a retry count; the settings change outside (hash HB, one more saved test, saved criteria changed).
- Do: HC-2, Acknowledge, status `ok` at HB, Back, Accept.
- Expect: while held, Accept is disabled and the base unchanged. On Back all six edits are there, the new saved test shows as set, and there was no Reload press. Accept sends one `projectConfig.set` with `baseHash: HB`, the new saved test and every edit.

**U1-64 Changed while the form is open** (DF5, A7) [V]

| Pushed | Expect |
|---|---|
| status `ok`, hash HC | the base is re-read; edits kept; Accept sends HC |
| `unreadable`, then `ok` | HC-3 and Accept disabled; then enabled with edits kept |
| a new saved glob equal to a ticked suggestion | shown once, as already set |
| nothing touched, then `ok` with other values, then Close | no question (Q13) |
| Accept answers `hashMismatch` before the status | nothing lost; once the status arrives, Accept sends the new hash with no Reload press (Q15) |

## PR5: the sidebar, and checks over the whole package

**U1-65 Ctrl+B** (SB1, A10) [V]

| Press | Expect |
|---|---|
| Ctrl+B from a chat, the composer, settings (also in a field), the form, the start screen | hidden; again, shown; the key's default is prevented |
| Ctrl+Alt+B, Ctrl+Shift+B, a repeat, during a composition, plain `b` | no change |
| while the Auto notice, the key card or Delete's dialog is open | no change |

- The composer's text and its typed and pasted parts are the same throughout. Hiding while a chat's menu is open closes the menu.

**U1-66 The button and the width** (SB1) [V] [B]
- [V] The status line's first control is named SB-1 while shown and SB-2 while hidden; a press toggles and sends nothing.
- [B] Hidden, the main pane spans the window at 720, 1000 and 1440, with no sideways scroll, and U1-03's edges still hold.

**U1-67 Always starts shown** (SB2, N6, A10) [V]
- Expect: hide, then mount a new window: the sidebar shows. Local, session and indexed storage hold nothing new, and no command was called for it.

**U1-68 Focus** (SB3, A10) [V]

| Focus before hiding | After |
|---|---|
| a row or button in the sidebar, chat open | the composer |
| the same, on settings, the form, the start screen, an onboarding chat | the view's level 1 heading (Q16) |
| the composer; a field on the page | where it was |

- Showing it again moves focus in no row.

**U1-69 No "idle"** (SB4) [V]
- Expect: an idle chat's row has no pill, and neither its text nor its accessible name has `idle`. Stopped, working, resuming and waiting on you still show their pill and are in the name.

**U1-70 Who is counted** (SB5, A10) [V]
- Setup, sidebar hidden: A, open, waiting longest (permission); B (review, idle); C (an init offer or permission); D (review, but running); E idle. A gate card gives its chat no pill until batch 2, so it isn't counted.

| On screen | SB-3 |
|---|---|
| A | 2 chats waiting on you |
| settings, the form, the start screen | 3 chats waiting on you |
| A, after C is answered | 1 chat waiting on you |
| B, only B waiting | none |

- With the sidebar shown, never. It sits beside the button.

**U1-71 Its press** (SB5, N1, A10) [V]
- Expect: with A on screen, a press opens the longest-waiting of B and C, while Ctrl+J in the same state picks A. The sidebar stays hidden, nothing is answered, and A's composer text and an unsaved settings draft are kept.

**U1-72 No new press answers a card** (N1) [V]
- Setup: a chat with permission, gate and review cards waiting. Press each control this package adds, by click, Enter and Space, twice: the waiting line, SB-3, the sidebar button, Back, Open settings, section links, Tick all, both Copy kinds, the mode button and each of its items, New chat, DF-4 and DF-6.
- Expect: SENT is empty for `permission.answer`, `gate.answer`, `review.answer`, `projectConfig.acknowledge` and `rules.acknowledge`.

**U1-73 Nothing lost by the other presses** (N5, SP3) [V]
- Setup: composer text, a settings draft and a form with ticks. Press U1-72's list without DF-4.
- Expect: all three are still there when their view is opened again.

**U1-74 No new reach** (N6, "Where it lives") [S] [V]
- [S] The allow-list of daemon methods, the Tauri command list and `package.json`'s dependencies are what they were at `a678305`; no use of browser storage is added.
- [V] The timer count with the mode menu, the waiting line, the held line and the form open equals the count without them.

**U1-75 The words** (A14, P2.6 A14, A4 X8) [S] [V], in each pull request for its own strings
- Expect: every string shown equals its id's text, with `Settings for alpha`-style slots filled and escaped; counts use SB-3's singular only for 1. None has "sandbox", "guarantee", "proved", "Always allow", or "boundary" outside "not a security boundary". MO-5 replaces only that tooltip's last sentence. H-10's text is unchanged.

**U1-76 Escaping in the new places** (N3) [V]
- Setup: HS as the folder name, a check name, command and folder, a glob, criteria, an install command and a file path.
- Expect: HC-1, HC-3, NC-4, the marked change list, the form's rows after U1-58's press and the header's tooltip show it escaped, with no element made from it and no `open_url` on a click. In a model's answer, HTML in a heading or a code block makes no element.

## Coverage

| Rule | Cases | Rule | Cases |
|---|---|---|---|
| LY1 | 01, 02 | SP1 | 48, 54 |
| LY2 | 03, 50, 66 | SP2 | 55 |
| LY3 | 04 | SP3 | 55, 73 |
| LY4 | 05, 06 | SP4 | 56 |
| LY5 | 07, 08, 09, 28 | SP5 | 57 |
| LY6 | 10 | DF1, DF2 | 58 |
| LY7 | 11 | DF3 | 59, 60 |
| CO1 | 12, 13 | DF4 | 61, 62, 78 |
| CO2 | 12, 13 | DF5 | 63, 64 |
| CO3 | 14 | PL1 | 38 |
| CO4 | 12, 15, 18 | PL2 | 42 |
| RV1 | 16, 17 | PL3 | 40, 41 |
| RV2 | 18, 19 | PL4 | 39 |
| RV3 | 20, 21 | NC1 | 43 |
| RV4, RV6 | 22 | NC2 | 44 |
| RV5 | 23 | NC3 | 45 |
| HC1, HC2 | 47, 48 | NC4 | 46 |
| HC3 | 49 | MO1 | 24, 25 |
| HC4 | 50, 51 | MO2 | 26 |
| HC5 | 51, 52, 53 | MO3 | 27 |
| CB1 | 34, 35 | MO4 | 28, 29, 77 |
| CB2 | 36 | MO5 | 30, 31, 32 |
| CB3 | 37 | MO6 | 31, 32, 33, 77 |
| SB1 | 65, 66 | SB4 | 69 |
| SB2 | 67 | SB5 | 70, 71 |
| SB3 | 68 | | |

- **Must nots:** N1: 09, 40, 41, 71, 72 and every [V] case. N2: 18, 19. N3: 02, 23, 76. N4: 30, 31, 32. N5: 58 to 62, 73, 78. N6: 61, 67, 74 and every [V] case.
- **Acceptance:** A1: 01, 03, 50. A2: 12, 14, 15, 80. A3: 16, 20, 22. A4: 18. A5: 47, 49, 51 to 53. A6: 48, 54 to 57. A7: 58 to 64, 78. A8: 38 to 42. A9: 09, 24 to 33, 77. A10: 65 to 71. A11: 04 to 08, 10. A12: 34, 36, 37. A13: 43 to 46. A14: 75.
- **By shots only [R]:** RV4's equal gaps; LY7 against #72's picture.

## Questions for the planner

**Answered by the planner, 23 Dec.** The readings of Q1, Q3 to Q5, Q6 (b), Q7 to Q9, Q11, Q13 to Q15, Q16 (a), Q18 to Q20 stand. The others:
- **Q2** No wrap: Down on the last item and Up on the first stay there, as in the chat list.
- **Q10** When the `userMessage` arrives.
- **Q12** The chat the form came from: an accepted draft is done with.
- **Q16 (b)** Yes, it brings the card into view, as Ctrl+J does.
- **Q6 (a)** and **Q17** are settled in the spec (MO6, DF4): U1-77 and U1-78.

Each has the reading the cases use. None changes the spec.

- **Q1 LY4, headings the spec leaves open.** (a) NC-3 is "its heading", but a new chat's level 1 heading is the chat's title, so I read NC-3 as level 2. (b) "Each card's title is level 2": the held-settings card and HC-1's line have no title in the copy; I read no heading there. (c) LY4 ships in PR2 but NC-1 in PR3, so the start screen's row runs from PR3.
- **Q2 LY5, the ends.** Does Down on the last item wrap to the first? Not said; the cases only check that focus stays on an enabled item.
- **Q3 CO2** gives 5.5:1 and 6.2:1 without the background. I check 4.5 on every field background.
- **Q4 CO3, init offer and the accent.** "The live permission card and nowhere else": P2.6 P8 gives the init offer the same card shape. I read it as sharing the ask card's rules, accent included.
- **Q5 MO1, the limit's box.** With or without the text box's padding? I read without.
- **Q6 MO4 to MO6, Auto's edges.** (a) A chat already in Auto while availability is `off`: the menu has no Auto item, so nothing is checked, and if its notice changed, MO-5 says "choose Auto", which the menu doesn't offer. Settled 23 Dec (MO6): MO-5 is left out and nothing is checked; U1-77. (b) MO-4 on a chat in Ask whose project accepted an older notice: I read no, since the rule says "while Auto waits", though the notice still opens.
- **Q7 CB1, "exactly".** Does the copy end with the newline before the closing fence? I read no: the lines joined by LF, so `a` copies as `a`, and a last blank line leaves one LF.
- **Q8 PL, what is pressed.** I read the whole line as one button, "Show it" included.
- **Q9 NC1, "No chat yet".** SP1 also sends people to the start screen when chats exist. I read: whenever no chat, settings page or form is open.
- **Q10 NC2, "goes at the first message".** On the press of Send, or when the `userMessage` arrives? They differ while the copy is being made. I check only that both texts are gone once it arrives.
- **Q11 HC4, HC-6.** (a) "The card's first line" while H-1 opens the card today: I read before the list, with H-1's place not pinned. (b) An order change and each knob or list entry count one; a check counts one per kind of change. (c) HC-6 has no singular, so one change shows no count.
- **Q12 SP1 after Accept.** Accept opens the settings page (O9 F8), so "what was open before" is the form, whose edits just went. Should Back open the accepted draft again, or the chat the form came from? I'd expect the chat; the case only forbids the old ticks.
- **Q13 DF3, "differs from how it opened".** (a) A tick put on and taken off: I read nothing to lose, so no question. (b) After DF5 changes the base, the comparison is with the new base.
- **Q14 DF4, a confirmed Skip that fails.** "They go on a confirmed Skip": if its save fails, are the edits gone? I read no: only on success.
- **Q15 DF5 and O9 F-10.** If Accept answers `hashMismatch` before the new status arrives, does the Reload line still show? I read that it may show briefly, but no press is needed once the status is in.
- **Q16 SB3, SB5.** (a) An onboarding chat has no composer; I read focus goes to its level 1 heading. (b) Does SB-3's press also scroll to the card, as Ctrl+J does? Not said, not checked.
- **Q17 DF4, a form on screen when its chat is deleted** in another window: does it stay, or close to the start screen? Settled 23 Dec (DF4): it closes to the start screen, with "This chat was deleted" once; U1-78.
- **Q18 N5 against DF4.** N5 says no other added press drops a tick, but DF4's Leave, when opening another draft, does so after asking. I read a confirmed Leave as allowed.
- **Q19 RV3, "kept in the private copy by the user".** O9 V8 shows "Kept in the private copy" for any kept task no card covers. I read that line as the user's choice, so it gets the tick.
- **Q20 SP2 on the draft form.** Esc is defined for the settings page only. I read that the form's Esc doesn't change; no case covers it.
