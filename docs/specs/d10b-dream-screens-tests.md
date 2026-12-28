# D10b the dream screens: test cases (written from the spec, before any code)

Test agent, 22 Dec 2026. Source: `docs/specs/d10b-dream-screens.md` as it stands after the 28 answers (commit 63de26e) and after Paril's answers of 23 Dec 2026 (commit 98ba02f), with [d10a-note-and-undo.md](d10a-note-and-undo.md) and its ["Shapes used"](d10a-note-and-undo-tests.md), [d9-waiting-list.md](d9-waiting-list.md), [d6-dream-schedule.md](d6-dream-schedule.md) (S8, O, N), [d7-scores.md](d7-scores.md) (RP), [d8-is-it-helping.md](d8-is-it-helping.md) (SH3), [d1-dream-state.md](d1-dream-state.md) (SF), and from `origin/main` M5 (`m5-memory-view.md`) with its test cases. The UI plan's issues #249 to #251, #253, #254, #259, #262 and #264 were read for what they change. No Rust or TypeScript code was read, and nothing was built or run.

Brought in line on 27 Dec 2026, still before any code was read, with what was settled since: Paril's five answers, the words and pictures he approved, and two reviews. [Settled before the build](#settled-before-the-build) lists it.

**What must hold for the user.** Every case serves one of these:

1. Dreams never go on without the card, and the card says all that a yes means.
2. Nothing is accepted or rejected before its text was in front of the user.
3. The user sees what was learned, from which words, and whose words those are.
4. No screen gets in the way: not of typing, not of a chat, not of a permission question.
5. When nothing happens, the screen says why and gives a way out.

(Q1) to (Q39) mark a place that a question settled, listed under [Answered](#answered). **[P1]** marks what rests on D10b-P1, the words, which Paril approved on 27 Dec 2026.

## Conventions used by every case

The conventions of `m5-memory-view-tests.md` hold: the tags **[A]**, **[P]**, **[S]**, **[B]** and **[R]**, the $0 rule, the fake relay **FR** with `fr.on`, `fr.hold` and `refuse(reason, extra)`, the second window **W2X**, **SENT**, **STAT**, **INERT**, **POLITE**, **ASSERT**, the hostile values **HS**, **HL** and **HB**, **ESC**, **ESC1**, "shown escaped", its memory fixtures and its shared checks **KC**, **NW**, **NX**, **NR** and **N6**. Only the differences are listed.

- The daemon is always FR. Answers have D10a's, D9's and D6's shapes, unchanged. What the views need beyond those is under "Shapes".
- FC is vitest's fake clock with a set date. The zone is `Asia/Kolkata`. Unless a case says otherwise it is 26 Dec 2026, 08:00, window A is in front, the chat c2 of project p1 (`alpha`) is open and idle, dreams are on with a yes for `gemini`, and memory is OK(C1).
- Each case's last line, **Runs:**, gives its tags and the PR that must pass it. There is one pull request, **PR1**, with a commit for each of its three areas: the message box, the waiting list and the preferences box; consent, the note and the page of one learning; the Dreams page, the Memory pages and the delete dialog.
- The app has its own switch for dreams, off until svapna's switch-on. It is on in every case but T-D10b-57. How a test sets it is left to the test.
- "Set up checks for this project?" has been answered, unless a case says otherwise.
- A press on CARD comes at least half a second after CARD was last drawn. T-D10b-61 is about earlier ones.
- **MN1** to **MN4** are the spec's "Must nots" in their order.

**Words by key.** Paril reviews the words (D10b-P1), so no case holds a sentence of a view. A case names a key, and the test looks it up in one table, **WORDS**, typed from what Paril approved and never read from the app's copy file. A key is the rule and a name: `NT2.accept`, `RU3.battery`, `CS1.on`. Where a number changes the sentence, the key has forms of its own: `.one`, `.zero`, `.none`, `.more`. A case that names the key means the form for its number. `<title>` in a key's text is filled and escaped as the case says. A changed word changes WORDS and no case. T-D10b-02 checks the table itself.

**Helpers**

- **DST(answer)** pushes `dream.status`. **DCH** pushes `dream.changed` (Q3). **PCH(p)** pushes `pending.changed { projectId }`.
- **FRONT** and **BACK** put the window in front or behind: the window's `focus` and `blur` events with `visibilityState`. **OPEN-APP** mounts a fresh `App` and `AppStore` on the same FR.
- **DSU(why)** makes FR refuse each dream read with `dreamStateUnavailable` and that `why`: `damaged`, `newerFormat`, or `guardFailed` with a `path`.
- **SEE(el)** tells the page's `IntersectionObserver`, a stand-in, that the end of `el` is on screen. jsdom has no layout, so nothing is on screen until a case says so.
- **NOTE** = the note card. **CARD** = the consent card. **DP** = the Dreams page. **NIGHTP(run)** = a night's page. **LRN(id)** = the page of one learning. **WLIST** = the waiting list. **BOX** = the preferences box. **CDEL** = the chat's delete dialog. **HELPS** = the part "Is it helping?" of DP. **FRESH** = the dialog "Start dreams fresh". **DREAMS** = the sidebar's Dreams entry.
- **DREAM-WRITES** = `dream.consent`, `dream.setSettings`, `dream.startFresh`, `dream.now`, `dream.stop`, `dream.accept`, `dream.reject`, `dream.dropRejection`, `dream.undo`, `dream.noteSeen`, `pending.add`, `pending.drop`, `project.setPreferences`, `chat.delete`. M5's NW covers these too: none is sent without a press, and none twice for one press.

**Fixtures**

Nights, runs and memories are D10a's, with PA as p1 and PB as p2: **NIGHT(n)**, **FULLNIGHT**, NEW, WAIT, HOLD, FADE, KID, TESTS, PTR, ROOTP, OWN, IDX. Last night is NIGHT(3), 25 Dec, a FULLNIGHT. HOLD went on the bench then.

| Name | Value |
|---|---|
| **N3** | the note of NIGHT(3), with `from` 26 Dec 05:00: learned NEW; checking WAIT (`left: 3`) and HOLD (`left: 5`); needs you `accept` HOLD; gone FADE `faded`, with its tombstone's title, and PTR `hidden`; cost `gemini-helium`, 41,000 in, 9,000 out, `standard: 0` |
| **SET-ON** | `enabled: true`, `ask: false`, `nightlyTokens: 150000`, `usualTokens: 80000`, `keepAwake: false`, both models of `gemini`, `providers` and `agreed` `["gemini"]` |
| **SET-ASK** | SET-ON with `enabled: null`, `ask: true`, `agreed: []` |
| **SET-OFF** | SET-ON with `enabled: false`, `ask: false` |
| **SET-OTHER** | SET-ON with `providers: ["gemini","other"]`, `ask: true` |
| **REP** | `dream.report` with 3 full windows: NIGHT(-20) in p1, passed first time 24 of 30 (80) then 11 of 20 (55), not corrected 27 of 30 (90) then 18 of 20 (90); NIGHT(-40) in p1 with `tooFew` for the first rate; NIGHT(-60) in p2 with `noTests` for it. `compared: 3`, `cut: 4`, `filling: 1`, `drops` 1 of 6 and 1 of 5 |
| **HOLDL** | the longest action habit: a title of 80, a summary of 200, a hint of 160 characters, a body at M2 SZ1's limit, and 20 sources of the longest snippet |
| **HX** | hostile: HS, then `<button>Accept</button>`, a line that reads like the label of the Accept key, a forged origin label, U+2066, and `x` up to 10,000 characters |

**Shapes**

These are part of the spec (D10a SM1, SM2; D9 M3; D6 N5). They stand here and nowhere else.

- **`dream.run`**: each entry of `learnings` is `{ id, now, outcome, reason, title, kind, scope, day, held, daysLeft?, summary?, openWhen?, body?, sources: [{ origin, day, chat, text, question? }], for?, against? }`. `daysLeft` is the number of active days a memory on the bench still waits, the same as `left` in the note, and is left out for whatever isn't on its way to go live: 5 for HOLD, 3 for WAIT. `for` and `against` are the advocate's and the skeptic's arguments. `day` is the day it went on the bench. `summary` and `openWhen` are there only for a memory, live or on the bench, and are left out when they hold a secret.
- **`dream.memory`**: an entry of `history` has `chat`, the chat of its task, once the task has its label. The app links it only when that chat is in its own list.
- **`needsYou`**, in `dream.notes` and in each note: an entry has `scopes`, in the order of `ids`: `user`, the project's id, or null for what isn't there any more.
- **`dream.reject`** answers `madeFrom` as `[{ id, scope, title }]`, the title null when it can't be sent.
- **`dream.undoPreview`** gives its lists whole. The app draws 200 rows of each.
- **`dream.marks { projectId? }`** answers `{ stale: [{ id, scope, title }], fading: [{ id, scope }], notWorking: [{ id, scope }], left }`. A stale one's title is null when it can't be sent. One id can be in both of the other lists.
- **`dream.accept { id, base }`** and **`dream.reject { id, base, orphans? }`**: `base` is the commit the text was read at. When that memory has changed since: `staleBase`.
- **`dream.changed {}`** goes to every window after a run is applied, after each change by a method of D10a SM1, and at the 05:00 from which a note may be shown (D10a NO7).
- **`pending.list`** items have `learning`, the id of the candidate or memory, once there is one, and with `shown: false` also `hiddenWhy`: `noRoom`, `notLookedAt` or `needsYou`.
- **`dream.status`** has `next`, the time of the next try, with `retry`.
- `dream.run` and `dream.items` give `commit` (Q29), and `dream.items` has the fields of `learnings` (Q30). The words of `outcome` and `now` are in "Shapes used" of D10a's test cases.

**Checked at the end of every [A] case,** beside M5's

- **NOYES**: no `dream.consent` with `enabled: true` was sent, except after a press on `CS1.on` in CARD.
- **CALM**: focus moved only by the case's own press or key, or by the answer to it, unless the user went elsewhere meanwhile. The one other way is a rescue: what had the focus is gone, off or closed, and the focus goes where the case says.
- **PLAINDREAM**: no raw reason, state, kind or origin name of the daemon is on screen or announced (M5 MX7).

---

## All views

**T-D10b-01 The app sends only its own methods**
- Verifies: D10b-A10, CS1
- [S] `ALLOWED_METHODS` gains exactly these 26, and the relay's Rust list has each (Q6):

  | Area | Methods |
  |---|---|
  | message box, waiting list, preferences | `pending.add`, `pending.list`, `pending.drop`, `project.preferences`, `project.setPreferences`, `dream.settings` |
  | consent, note, one learning | `dream.consent`, `dream.notes`, `dream.noteSeen`, `dream.accept`, `dream.reject`, `dream.dropRejection`, `dream.undoPreview`, `dream.undo`, `dream.items`, `dream.run` |
  | Dreams page, Memory pages, delete dialog | `dream.setSettings`, `dream.status`, `dream.now`, `dream.stop`, `dream.runs`, `dream.memory`, `dream.marks`, `dream.report`, `dream.startFresh`, `chat.deletePreview` |

- [S] The relay lets the pushes `dream.status`, `dream.changed` and `pending.changed` and the chat's `remembered` event through.
- [S] The app's switch for dreams has the value of `SWITCHED_ON` in `crates/daemon/src/dreams.rs`.
- [S] In the app's source `enabled: true` is sent in one place, and that place is used by the consent card alone. `dream.setSettings` is never built with `enabled: true`.
- [S] `dream.consentClosed` is nowhere in the app or the relay.
- [S] No new Tauri command, no notification plugin, no new local storage key.
- Runs: [S]. PR1.

**T-D10b-02 The words [P1]**
- Verifies: D10b-P1, RU5
- [S] Every key used by a case is in WORDS, and every string the app gains has a key. The two are equal.
- [S] No string of WORDS holds an emoji, an exclamation mark, "I learned", "I ", "we", "great", "well done", "successfully", or M5 MX7's words.
- [A] Each key is drawn at least once by some case.
- [A] Each key with a number reads right at 1 and 2, and at 0 where 0 can be shown. A part of a line that counts 0 is left out.
- [R] Paril approved the table on 27 Dec 2026. A string that is new or changed since then goes back to him, with the screenshots.
- Runs: [S] + [A] + [R]. PR1.

**T-D10b-03 Every view in every state**
- Verifies: RU3, D10b-A1
- [A] One row per view. "Loading" holds the read, "error" refuses it with -32603 and with `dreamStateUnavailable`, "off line" is `conn("disconnected")` with the view open.

  | View | Loading | Empty | Error | Too many |
  |---|---|---|---|---|
  | WLIST | `RU3.loading` inside it | the heading and `WL1.empty`, no button | the error line and Try again; the tree below works | 50 items, all there (D9 W6) |
  | BOX | box off, `RU3.loading` | an empty box | not shown as empty: `PB.unreadable`, no Save | n/a |
  | CARD | not drawn before `dream.settings` and the list of all chats have answered | n/a | not drawn in the new-chat view; on DP the error line | n/a |
  | NOTE | not drawn | not drawn | not drawn, no error in the chat | T-D10b-28 |
  | DP | nothing to press but Back until `dream.settings` has answered or failed; then per part: one slow part doesn't hold back the others | T-D10b-44 | per part, with Try again for that part | `left: 30`: `RU3.more` asks with `before` |
  | NIGHTP | `RU3.loading` | a night with no learnings: its note or `DP2.nothing` | `unknownRun`: `DP2.gone` | `left` |
  | LRN | `RU3.loading` | n/a | `DP3.gone` | more than 20 sources can't come |
  | HELPS | inside it | `DP6.none` | inside it | 10 rows at most, by D8 SH3 |
  | FRESH | n/a: it opens on what the page has read | n/a | T-D10b-55 | n/a |
  | Undo's preview | the lists' place reads `RU3.loading`, Undo off | `none` | the line inside the dialog, Undo off | 200 rows in a list, scrolling in it, then `NT4.more` with the rest |
  | "Why this score" | inside it | `MP1.noHistory` | inside it | `left: 30` |
  | CDEL | T-D10b-48 | today's dialog | T-D10b-48 | T-D10b-47 |

- Expect also: an error line is `RU3.failed` with `RU3.tryAgain`, unless the table names another. Try again repeats only the read that failed. An answer that comes after the view was left draws nothing.
- Expect while disconnected, in every view: what is on screen stays, the Reconnecting banner shows, and each button that sends is INERT with the banner as its reason. Typed text stays. After the reconnect each open view reads again, once.
- Runs: [A]. PR1.

**T-D10b-04 Hostile text on every surface**
- Verifies: RU1, D10b-A6, MN1
- [A] HX, or its one-line form, is shown escaped in each of these: a waiting item's text; the line in the chat after `/remember`; a box line and the message beside it; titles in every line of NOTE; a night's rows; LRN's title, summary, hint, text, each source's words, a reply's question, both arguments; the two texts of "Compare"; the undo lists; the "This is wrong" dialog; the score's history; CDEL's memories and items; a provider's and a model's name; a project's name in HELPS; the folder's path of `guardFailed`.
- [A] In LRN with HX in a source, `getAllByRole("button", { name: <Accept's key> })` finds svapna's own button only. The forged origin label is inside the quoted text, and the real label stands outside it.
- [A] A click on any part of HX sends nothing and opens nothing. In a name, a tooltip and an announcement the marks are plain text.
- [A] HX's 10,000 characters: a list row and an announcement hold at most 200 characters of it (M5 ES3), LRN holds all of it, wrapped.
- [P] 300 strings from M5 T-M5-92's alphabet through a note title, a source and an argument: no `a`, `img` or `button` comes from any, and every letter is there, in order.
- [R] HX in LRN and in NOTE at 720x480: nothing leaves its block, and svapna's own lines keep their place.
- Runs: [A] + [P] + [R]. PR1.

**T-D10b-05 A live update moves nothing**
- Verifies: D10b-A9, RU2
- [A] For each row: set focus and a scroll position, push, hold the new answers, then let them come.

  | Open view, focus on | Push |
  |---|---|
  | WLIST, Remove of the third item | PCH(p1), with an item added and the first gone |
  | BOX, caret in the middle of typed text | PCH(p1) after W2X saved another box |
  | DP, a night's row | DCH with a new night on top; DST through all steps |
  | DP, the limit's field, half typed | DCH with another limit from W2X |
  | HELPS open, on its heading | DCH with a new full window on top |
  | NIGHTP, the fourth learning | STAT(OK(C2)) after another learning was rejected |
  | LRN of HOLD, scrolled half way down | DCH that adds a source; STAT(OK(C2)) |
  | NOTE, its third line | DCH after the first line was settled in W2X |
  | A memory's page, "Why this score" open | DCH after a dream |
  | the undo dialog and CDEL, on Cancel | DCH, STAT(OK(C2)) |
  | FRESH, on its safe button | DCH, STAT(OK(C2)) |

- Expect: the element with focus is the same, the caret and the scroll position too, and an opened part stays open. The old content stays until the new is there. Typed text is never replaced. An open dialog keeps the content it was opened with until its button is pressed.
- [A] The focused thing itself is gone: focus goes to the next row, else to the one before, else to the view's heading. Never to `body`.
- Runs: [A]. PR1.

**T-D10b-06 Keyboard only, through everything**
- Verifies: RU2, D10b-A8
- [A] With `userEvent.keyboard` and no pointer, in one run: accept HOLD from NOTE; reject NEW with a choice for its orphans; undo the night; take back a rejection; answer CARD with each of its two buttons, once with the tick set by Space; change the limit; switch keeping the PC awake on and off; switch dreams off; add and remove a waiting item; save BOX; stop a run; open "Why this score" and "Is it helping?"; start dreams fresh; delete a chat with one memory ticked. Every step can be reached by Tab, Shift+Tab, arrows, Enter, Space and Esc, and the daemon gets the same requests as by mouse.
- [A] On opening a page the focus is on its heading. Back and Esc return it to the row or button that opened it, or, when that is gone, to the next one, else to the heading.
- [A] Esc on DP, NIGHTP, LRN and "Compare" goes one page back, one page for one press, as Paril decided for the Memory page too (issue #254, which replaces M5 KB4). In a field it does nothing and keeps the text. In a dialog it closes the dialog only. With an answer running in c2, Esc on these pages sends no `chat.cancel`.
- [A] Every dialog follows M5 T-M5-96: focus on Cancel, Enter presses only the focused button.
- [A] A permission card waits in c2 while DP is open: `y`, `a` and `n` answer nothing.
- Runs: [A]. PR1.

**T-D10b-07 What a screen reader gets**
- Verifies: RU2, D10b-A8
- [A] Each view is a region or dialog named by its heading, and headings go down by one level at a time. Each list is a list, and each button's name says what it acts on: "This is wrong" and "Remove" carry the title or the item's text, so no two buttons of a view have the same name.
- [A] Each state, outcome, mark and origin is in words in the row's text, not in a colour, icon or `title` alone. A mark comes before the title (M5 ES9).
- [A] A disabled button is `aria-disabled`, can be reached, and `aria-describedby` names its reason.
- [A] POLITE once: a page's heading once loaded, the result of each press, a run's start and end while DP is open. Not each step, and not the tokens. ASSERT: each error line.
- [A] The project's accessibility checks (issue #251: contrast pairs, labels, focus order) pass for each shot of [the list](#screenshots-for-paril).
- [R] One pass with Windows Narrator over NOTE, LRN of HOLDL, CARD and CDEL.
- Runs: [A] + [R]. PR1.

**T-D10b-08 Small windows, large text, themes**
- Verifies: RU4, RU2, D10b-A1
- [R] Each view at 720x480, 1280x800 and 2560x1440, at 100% and 200% text, and at 125%, 150% and 200% Windows scaling, in light, dark and high contrast.
- Expect: the page scrolls down only. Long words, titles and paths wrap. At 720x480 with 200% text each view's main button is on screen, or one Tab from where the focus lands: `CS1.on`, NOTE's first button, `DP5.now`, Accept once it is on (T-D10b-32), Undo, CDEL's Delete, BOX's Save, both buttons of FRESH.
- Expect in NOTE's case at that size: the message box and Stop stay on screen, and NOTE scrolls inside itself.
- Expect in high contrast: every border, focus ring, tick and mark still shows, and no text sits on a colour the theme didn't choose.
- [R] Cards use issue #249's three weights: a needs-you edge only where something waits for the user, and the accent on none of these views.
- Runs: [R]. PR1.

**T-D10b-57 Before the switch-on**
- Verifies: CP1, CP2, WL2, PB1, D10b-A10
- [A] The app's switch is off. FR would still give all the rest: SET-ASK, an unseen N3, three in `needsYou`, `dreamsOff: true`.

  | Where | What the user gets |
  |---|---|
  | the sidebar | no DREAMS, no number |
  | the new-chat view, the start screen, c2; OPEN-APP, FRONT, DCH | no CARD, no NOTE, nothing announced |
  | `/` in the box; `/d` | one row, `CP1.remember`; no list |
  | `/dream now` and Enter | one `chat.send`, as text, byte for byte; queued like any text while an answer runs |
  | `/remember Use tabs.` | T-D10b-11, with `CP2.noted` and `CP2.see`, and without `CP2.dreamsOff` |
  | WLIST, an item that is `waiting` | `WL2.other` and Remove, which works |
  | WLIST, one with `notLookedAt` | the same, with the mark `WL2.hidden.notLookedAt.off` |
  | BOX | T-D10b-17, without `CP2.dreamsOff` |

- Expect: no button, link, key or way back opens DP, NIGHTP or LRN. The word "dream" is nowhere on screen, in an accessible name or announced, but in the user's own text. The one exception are the error lines for dream files that are in use or can't be read (`CP2.dreamStateBusy`, `CP2.dreamStateUnavailable`, `RU3.dreamStateUnavailable`, `DD1.listMissing`), which keep their words.
- [A] The delete dialog, the marks, the score and "This is wrong" have no rule of their own: they follow the daemon's answers. With nothing learned the dialog is today's (T-D10b-47 a), and the Memory pages are M5's.
- Runs: [A]. PR1.

**T-D10b-58 The way back between the pages**
- Verifies: DP1, DP3, NT2, WL1, RU2
- [A] c2, DREAMS, "Open memory" of a line, "See it" in WLIST on an item that needs the user. Then Back three times: the Memory page, DP, c2. The same with Esc. Each page is as it was left: scroll, opened parts, and the focus by T-D10b-06.
- [A] The same through longer ways: DP, NIGHTP, LRN; DP, "Compare", a memory's page; NOTE, LRN. One Back for each page, and no page is met twice.
- [A] A press on DREAMS or on Memory in the sidebar starts a new way: Back never leads into the pages before it.
- [A] A link to a chat, from LRN or from "Why this score", leaves the pages as M5's links to a chat do.
- [A] c2 is deleted in W2X while DP is open: the last Back ends where M5's does when its chat is gone.
- [A] A memory is deleted, or rejected on its own page: what comes after takes the place of that page, and Back doesn't open the deleted one.
- [A] The limit's field is half typed and the page is left: on return it shows the stored limit.
- Runs: [A]. PR1.

**T-D10b-59 An old answer never covers a newer one**
- Verifies: RU3, NT1, DP4, D10b-A9
- [A] Rows. The read was begun before what happens and is answered after it, with the old state:

  | Row | Read | What happens meanwhile | Then |
  |---|---|---|---|
  | a | `dream.notes`, NOTE open | Accept of HOLD is answered `{}` | the old answer isn't drawn; one more read, and HOLD's line is gone |
  | b | `pending.list` | `pending.drop` is answered | the row stays gone; one more read |
  | c | `dream.settings` | `CS3.off` is answered | dreams stay off on screen; one more read |
  | d | any of them | five pushes | one read after it, not five |
  | e | `dream.status` | DST `running` | the run stays on screen |
  | f | `dream.status` | `dream.now` is refused with `capUsed` | `RU3.capUsed` stays until a later DST or DCH |
  | g | the read of LRN of WAIT | the user went on to LRN of HOLD | HOLD's page shows nothing of WAIT, and WAIT's answer doesn't make HOLD's count as old |

- Expect: never two reads of one kind and one id at the same time.
- Runs: [A]. PR1.

## The message box (CP)

**T-D10b-09 What is a command, and what is text**
- Verifies: CP1, D10b-G5, D10b-A2
- [A] Rows, typed and sent with Enter in c2 (Q7):

  | Row | Typed | Result |
  |---|---|---|
  | a | `/remember Use tabs.` | `pending.add` |
  | b | `/remember`, and `/remember` with only spaces or line breaks after it | `CP1.empty` above the box, nothing sent, the text stays |
  | c | `/rememberx Use tabs.`, `/remember: x`, `/remember` with a tab or a line break and then text | `chat.send`, as text |
  | d | `/dream now`, also with spaces after it | T-D10b-13 |
  | e | `/dream`, `/dream now please`, `/dream  now`, `/dreams`, `/dream now` with a line break after it | `chat.send`, as text |
  | f | `/Remember x`, `/DREAM NOW` | `chat.send`, as text |
  | g | ` /remember x`, a line break before it, `Please /remember x` | `chat.send`, as text |
  | h | `/help`, `/`, `/mnt/c/work` | `chat.send`, as text |

- [A] What counts is the whole text, not who typed which part: `/remember ` pasted, or typed in two goes with a paste between, is still row a, and `pending.add` has the spans as they are. The daemon decides what a paste is worth (T-D10b-12).
- [A] Row a and row d while an answer streams, and while the message is still being sent: a command never becomes a `chat.queue` or a `chat.send`, also not after the daemon said that the chat is busy.
- Expect: each row sends exactly one request, or none in b. A sent text arrives byte for byte, slash included.
- Runs: [A]. PR1.

**T-D10b-10 The list of commands while typing**
- Verifies: CP1, RU2
- [A] Typing `/` into the empty box shows two rows, `CP1.remember` and `CP1.dreamNow`, each with its line (`CP1.remember.line`, `CP1.dreamNow.line`). No row is marked at first. `/r` leaves the first, `/d` the second, `/x` and `/remember ` with its space none. A `/` anywhere but at the start shows nothing, nor does pasted text that starts with one.
- [A] The box keeps the focus. Down and Up mark a row. The box's `aria-activedescendant` names it, which is what a screen reader reads out, and POLITE says nothing. Enter or Tab on a marked row writes the command into the box and sends nothing; whose letters those are is T-D10b-60. With no row marked, Enter sends what is typed (Q7).
- [A] Esc closes the list and keeps the text. With an answer running, that Esc sends no `chat.cancel`; the next one does.
- [A] During IME composition nothing opens and no key is taken.
- Runs: [A]. PR1.

**T-D10b-11 `/remember` that works**
- Verifies: CP2, CP3, D10b-A2
- [A] Rows for the state of c2: (a) idle; (b) an answer is streaming; (c) a permission card waits; (d) a queued message waits; (e) a new chat with no message yet (Q8).
- Steps: type `/remember Use pnpm, not npm.` and press Enter. FR answers `{ item: { id: "w0000001", text: "Use pnpm, not npm." }, added: true }` and pushes the `remembered` event to A and W2X.
- Expect: one `pending.add { chatId, spans: [{ text: "/remember Use pnpm, not npm.", origin: "typed" }] }`, at once in every row. No `chat.send`, no `chat.queue`, no `chat.cancel`. The box is empty after the answer, and the focus stays in it.
- Expect: both windows show one line, `CP2.noted` with the item's text in quotation marks, as svapna's own row and not as the user's message. The same line is there after a reconnect and in a fresh `AppStore`, once. In b the stream goes on, in c the card still waits, in d the queued message is still queued. In e the chat is made first, as for a first message, and the box belongs to it before `pending.add` goes out. The line is its first row, and a second Enter makes no second chat.
- [A] "See the list" (`CP2.see`) opens p1's memory page with WLIST open and the focus on that item.
- [A] The user goes to c1 before the answer comes. A good answer empties c2's box, and a refusal stands above c2's box. What is typed in c1 stays, and nothing shows there.
- [A] `added: false` (said before): the same line. Two quick presses of Enter send one request.
- Runs: [A]. PR1.

**T-D10b-12 `/remember` that is refused, and with dreams off**
- Verifies: CP2, CP1, D10b-A2, RU1
- [A] FR refuses with each reason of D9 M5. The words are `CP2.<reason>`:

  | Reason | Also |
  |---|---|
  | `pasted` | rows: all pasted; the command typed and the text pasted; one pasted letter in the middle. The daemon decides, the app sends the spans as they are. The words say to type it |
  | `tooLong` | 301 characters |
  | `badText` with `codePoint` | the character shows as its mark |
  | `secret` with `name` | the name shows, the value is nowhere but in the box |
  | `listFull` | `CP2.see`, which opens WLIST |
  | `onboardingChat` | |
  | `secretsUnavailable`, `dreamStateBusy` | Enter again sends it again |
  | `dreamStateUnavailable` | |
  | `empty`, `unknownChat`, `unknownProject`, an unknown reason, -32603 | `CP2.other`, no raw name |

- Expect: the reason stands above the box, tied to it and in ASSERT. The text is still there with its spans, so a pasted part stays pasted. No line in the chat. The next key press leaves the reason; a sent message or an emptied box takes it away.
- [A] Disconnected: Enter sends nothing and the text stays. The connection drops after Enter and before the answer: the text stays in the box, also after the reconnect, and nothing is sent again by itself. There is no line about it but the banner.
- [A] Dreams off (`dreamsOff: true` in the answer), with SET-OFF and SET-ASK: the line has `CP2.dreamsOff` too. The same after a reload and in W2X. Once DCH brings SET-ON it reads without it (Q9).
- Runs: [A]. PR1.

**T-D10b-13 `/dream now`**
- Verifies: CP4, CP3, RU3, D10b-R4
- [A] Rows, `dream.now`'s answer: `{ started: true }`, then each refusal of D6 N3: `notAnswered`, `off`, `alreadyRunning`, `providerNotAgreed`, `purgeWaiting`, `memoryHeld`, `memoryUnavailable`, `capUsed`, `dreamStateUnavailable`; and -32603.
- Expect: one `dream.now {}` and no `chat.send`. DP opens with the focus on its heading. With `started` and with `alreadyRunning` the run is on top (T-D10b-41). With any other answer its words of T-D10b-42 are on top and announced. For the three about consent CARD leads the page, and nothing is switched on.
- [A] While a task runs in c2: it is sent at once, `started` comes, and DP shows that the run waits for the task.
- [A] A lost connection before the answer: DP opens, shows the banner, and doesn't send it a second time.
- [A] Back returns to c2 with the box empty and focused.
- Runs: [A]. PR1.

**T-D10b-60 `/remember` picked from the list**
- Verifies: CP1, CP2, D10b-A2
- [A] Type `/`, mark the first row, press Enter (and the same with Tab): the box reads `/remember ` with the caret at its end, and nothing is sent. Type `Use tabs.` and press Enter: one `pending.add` with the spans `/` typed, `remember ` pasted, `Use tabs.` typed. The letters svapna put in never count as typed.
- [A] Type `/rem` first and pick the row: the same three spans. The app's letters take the place of the user's `rem`.
- [A] Picked, then nothing more typed: Enter gives `CP1.empty` and sends nothing. Picked, then text pasted: the spans go as they are, and FR's `pasted` shows as in T-D10b-12.
- [A] `/dream now` picked and Enter pressed again: T-D10b-13.
- [A] Typed by hand from the first letter to the last, with the list open and no row marked: one typed span.
- What the daemon accepts is T-D9-50.
- Runs: [A]. PR1.

**T-D10b-63 A chat with only a noted line is not unused**
- Verifies: CP2
- UI-2 lets go of a chat in which nothing was said. A `/remember` that worked counts as something said, though the chat has no message: its line would go with the chat, and the item would lose the words it came from.
- [A] c1 has no message and one `remembered` event. The user goes to another chat; the same after a reconnect, and after `/remember` was sent just before: no `chat.delete`. c1 is still listed, and its line is there on return.
- [A] At the app's start the list doesn't say what a chat holds, so the app may ask with `ifUnused: true`. FR answers `deleted: false`: c1 stays listed, and nothing is said about it.
- [A] In c1 `/remember` was refused and the box emptied: it is unused, and leaving it sends one `chat.delete { chatId: "c1", ifUnused: true }`.
- [I] On the real daemon: `chat.delete { chatId, ifUnused: true }` for a chat with only a `remembered` record answers `{ deleted: false, cloneDeleted: false }`, at once and after a start. The record and the item are still there. A chat whose only `/remember` was refused goes.
- Runs: [A] + [I]. PR1.

## The waiting list (WL)

**T-D10b-14 Where it is, and when**
- Verifies: WL1, WL3, D10b-G4, RU3
- [A] p1's memory page with three items: WLIST stands after the page's path and M5's hold line, before "Unsaved drafts" and the tree, open, with its heading `WL1.title` and the count. With no item it is a plain heading over `WL1.empty`, without a button to open it, since there is nothing to open.
- [A] It isn't on the page for all projects, on a memory's page or on the deleted list. p2's page shows p2's items only.
- [A] It asks `pending.list { projectId }` when the page opens, and doesn't hold back the tree.
- [A] Under HELD, and under UNAV(`ioFailed`) where M5 draws no tree, and under HELD0, WLIST still shows, below M5's line, and Remove works (Q25).
- [A] `dreamStateUnavailable`: WLIST shows `RU3.dreamStateUnavailable`, and the tree is as always.
- Runs: [A]. PR1.

**T-D10b-15 Each state, its mark and its one action**
- Verifies: WL2, D10b-R3
- [A] Rows, one item each:

  | State | `shown` | Words | Mark | Action |
  |---|---|---|---|---|
  | `waiting` | true | `WL2.waiting` | none | Remove (`WL2.remove`) |
  | `waiting` | false, `notLookedAt`, 8 days old | `WL2.waiting` | `WL2.hidden.notLookedAt` | Remove |
  | `waiting` | false, `noRoom` | `WL2.waiting` | `WL2.hidden.noRoom` | Remove |
  | `lookedAt` | true | `WL2.lookedAt` | none | Remove |
  | `beingChecked` | true | `WL2.beingChecked` | none | This is wrong (`NT5.button`) |
  | `needsYou` | false, `needsYou` | `WL2.needsYou` | `WL2.hidden.needsYou` | See it (`NT3.see`) |
  | an unknown state | true | `WL2.other` | none | Remove |

- Expect: one button in each row and no other. The text is the item's, whole, and first. The state and the mark are words.
- [A] SET-OFF and SET-ASK: `WL2.waitingOff` in place of `WL2.waiting`. Before the switch-on `notLookedAt` reads `WL2.hidden.notLookedAt.off`: T-D10b-57.
- [A] "This is wrong" opens LRN of the item's `learning`, not a dialog (T-D10b-33). "See it" opens LRN with Accept (T-D10b-31). Neither sends `pending.drop` or `dream.reject` (Q2).
- Runs: [A]. PR1.

**T-D10b-16 Remove, and changes from elsewhere**
- Verifies: WL2, D10b-A9, RU2
- [A] Remove on the second of three: one `pending.drop { itemId }`, no dialog. The row goes at the answer, focus goes to the third row's button, POLITE says `WL2.removed`. Removing the last one leaves the heading over `WL1.empty`, with the focus on the heading.
- [A] `dreamStateBusy`: the row stays with `RU3.busy` beside it. A second press sends a second request.
- [A] W2X removes an item: PCH, one `pending.list`, the row goes here too. An item turns from `lookedAt` to `beingChecked` in the moment before the press: the press on the old Remove sends `pending.drop`, since that is what the button said, and the row then shows what is true.
- [A] PCH for p2 while p1's page is open sends nothing.
- Runs: [A]. PR1.

## The preferences box (PB)

**T-D10b-17 The box, saved**
- Verifies: PB1, RU2
- [A] BOX is in the project setup and in the project's settings, with `PB1.title`, `PB1.help` and a Save of its own (`RU3.save`). In the settings `PB1.link` among the links at the top leads to it. Each line has its number, an element of the role `img` named `PB1.line`, and the text of the lines isn't in the document a second time. Both load `project.preferences { projectId }` and show the same text.
- [A] Type three lines: `PB1.unsaved` shows beside Save. Save: one `project.setPreferences` with the spans as typed, line breaks included. FR answers `added` with three ids: `PB1.saved` in POLITE, `PB1.unsaved` goes, focus stays, Save is off until the next change. Saving isn't part of the settings page's own Save, and starts no onboarding run.
- [A] Paste a fourth line and save. FR answers `skipped: [{ line: 4, why: "pasted" }]`: the line stays in the box, its number is marked, and `PB1.pasted` names it, before the save too. The box is not `aria-invalid` for it, since it can be saved. Reloaded, it is still marked. Typed out again and saved, the mark is gone.
- [A] A line that starts with `>` is marked the same way. An empty line isn't.
- [A] `dreamsOff: true`: `CP2.dreamsOff` shows under the box, in both.
- [A] Clearing the box and saving sends empty spans, without a dialog.
- Runs: [A]. PR1.

**T-D10b-18 The box, refused**
- Verifies: PB2, RU1
- [A] Five typed lines. FR refuses with `line: 3` and in turn `tooLong`, `badText`, `secret` with `name`, `listFull`; then without a line `dreamStateBusy`, `secretsUnavailable`, -32603.
- Expect: all five lines are as typed, in their places, with caret and spans. Line 3's number is marked, and the reason stands under the box, names the line in its text (`PB2.tooLong`, `PB2.badText`, `PB2.secret`) and is tied to the box (`aria-invalid`, `aria-describedby`). `listFull` reads `CP2.listFull`. Without a line it stands at Save: `RU3.busy` for `dreamStateBusy`, else `PB2.other`. ASSERT says it once. No value of a secret is shown outside the box.
- [A] Line 3 is changed: its reason goes. Save sends the whole box again. A line added above moves the reason with its line.
- Runs: [A]. PR1.

**T-D10b-19 The box, while things move**
- Verifies: PB1, RU3, D10b-A9
- [A] Unsaved text, then W2X saves its own box, PCH: the text stays, and `PB1.changedElsewhere` shows with `PB1.load`, which loads the stored one. With no unsaved text the new content shows by itself. The PCH of the window's own save is no change from elsewhere, also when it comes before the answer: spans are compared, not only the text.
- [A] Unsaved text, leave the page, come back: the text is there, as an O9 draft. The app is closed and opened: it is gone.
- [A] `dreamStateUnavailable` on load: `PB.unreadable`, no field and no Save, so the file can't be written over (D9 M5).
- [A] Disconnected during a save: the text stays, and after the reconnect the box is read again. If it equals the text, it counts as saved. Nothing is sent twice.
- Runs: [A]. PR1.

**T-D10b-62 Whose words the box holds**
- Verifies: PB1
- [A] The box keeps spans with their origin, as the message box does. For each row, the same act in the message box and in BOX gives the same spans: typing; a paste; a drop; undo and redo of each; a paste in the middle of a typed line; typing inside a pasted line; IME composition; an insertion of an origin the app can't tell, which counts as pasted.
- [A] The box is filled from the spans of `project.preferences`. A line stored as pasted is still pasted after a load, an edit of another line and a save. No act but the user's own typing turns a pasted part into a typed one.
- [A] A line break counts by neither: a typed line after a pasted one isn't marked.
- [P] 300 random runs of these acts: what is sent as typed was typed, letter for letter.
- Runs: [A] + [P]. PR1.

## Consent and settings (CS)

**T-D10b-20 The card, its two buttons and its tick**
- Verifies: CS1, D10b-G3, D10b-R1, MN2, MN3, D10b-A10
- [A] Where, with SET-ASK:

  | Place | CARD |
  |---|---|
  | the new-chat view, empty | there |
  | the same, once the user has typed | stays, focus and text untouched |
  | the same, while "Set up checks for this project?" stands there | not there; it comes once that card is answered or skipped (T-D10b-26) |
  | the start screen | not there |
  | c1, a chat with no task yet; c2; c2 with an answer running | not there |
  | an onboarding chat, project settings, Memory pages | not there |
  | DP | leads the page |

- [A] CARD has the heading `CS1.title`. In the new-chat view it stands above the message box.
- [A] It is a step of setup: `enabled: null` with `ask: false`, since no key is saved: not in the new-chat view, and still first on DP. Once the key is saved and `ask` is true, it stands in the new-chat view, without a chat or a task before it.
- [A] Nobody has to answer first: with CARD there, a message is typed and sent, and c1 starts. CARD isn't over it. The next empty new-chat view has CARD again, and so it is after ten chats, after OPEN-APP and 60 days later.
- [A] `ask` turns true (DCH, since the key was saved here or in W2X, Q38) while c2 is open: nothing appears there. It turns true in the new-chat view: CARD appears and takes no focus.
- [A] CARD has `CS1.on`, `CS1.no` and one tick, `CS1.keepAwake`, which is off while `keepAwake` is false. No third button, no Close and no "Not now". A press on the tick or its words sets it and sends nothing, and so does Enter on it.
- [A] Each button, on the card in the new-chat view:

  | Button | Tick | Request | Then |
  |---|---|---|---|
  | `CS1.on` | off | one `dream.consent { enabled: true, providers: ["gemini"], keepAwake: false }`, the names the card showed | CARD goes, `CS1.isOn` in POLITE, focus in the message box |
  | `CS1.on` | set | the same with `keepAwake: true` | the same |
  | `CS1.no` | off | one `dream.consent` with `enabled: false` and `keepAwake: false` | CARD goes, and doesn't come back by itself |
  | `CS1.no` | set | the same with `keepAwake: true` | the same |

- [A] Esc on CARD answers nothing: it stays. Closing the app with the card open sends nothing.
- [A] The config can't be written: CARD stays with `CS1.failed` in it, the tick as the user set it. Nothing on screen says that dreams are on. The next press sends it again. The same line, and no other, for every failure of either button: a refusal, -32603, and a connection that drops before the answer. Nothing is sent again by itself; the reconnect reads `dream.settings`, and when the answer had got through, CARD goes.
- [A] A double click sends one request. The answer comes from W2X first: CARD goes here too.
- [A] On DP: with SET-ASK the card has `CS1.on` and `CS1.no`; with SET-OFF and SET-OTHER it has `CS1.on` only (Q10). The tick is there in all three.
- [A] The card comes back later, with SET-OFF and SET-OTHER and a stored `keepAwake: true`: the tick is set, since the user set it before (Q36). `CS1.on` sends true as it stands, and false once the user has taken the tick away. With a stored false it is off.
- Runs: [A]. PR1.

**T-D10b-21 What the card says, and for whom [P1]**
- Verifies: CS2, CS1, D10b-R1, RU5
- [A] With SET-ASK these keys are all on the card, in view without a press or a link: `CS2.lead`, `CS2.sends` with the provider's name, `CS2.when`, `CS2.key`, `CS3.cost`, `CS2.limit.standard`, `CS2.typedOnly`, `CS2.windows`. Then come the tick with `CS1.keepAwake`, and the buttons.
- [A] `CS2.oldChats` is there when the user has a chat already, and not on a fresh install without one (Q33).
- [R] `CS2.when` says both times: at night once the user is away, and without the tick also by day while svapna is open. No sentence says that svapna keeps the PC awake, but the tick's own.
- [A] Another limit in `dream.settings`: `CS2.limit` with that one, and no amount of money for a night. Limit 0: `CS3.zero`, and no cost at all.
- [A] SET-OTHER: `CS2.otherProvider` leads in place of `CS2.lead`, naming `other` as new and `gemini` as agreed. `CS2.sends.more` names both, `CS3.priceUnknown` with 80,000 stands in place of `CS3.cost`, `CS2.limit` in place of `CS2.limit.standard`, and `CS1.on` sends both names. With `providers: ["other"]` and a yes for `gemini` it is `CS2.otherProvider.instead`, and `CS1.on` sends `other` alone. The models change while the card is open (DCH, `providers: ["third"]`): the card is drawn anew and says `CS2.changed`. A press before the new settings are read sends the names that were on screen, and the card is back at once for the new one. A press when they are read and not yet drawn sends nothing: the names on screen must be the newest the app knows.
- [A] A provider's name is hostile: shown escaped on the card, and sent as it came.
- [R] The card is read against D10a CO2's points, all of them. At 720x480 with 200% text the card scrolls, and no point is cut off.
- Runs: [A] + [R]. PR1.

**T-D10b-22 No way round the card**
- Verifies: D10b-A10, CS1, D10b-R1, CS3
- [A] With each of SET-ASK, SET-OFF and SET-OTHER, press everything that can be pressed, in every view, `CS1.on` aside: every button, link, switch, tick and menu row, keeping the PC awake and FRESH included, `/dream now`, `/remember` and its "See the list", "Dream now", BOX's Save, the limit's field with 0 and 5,000,000. A crawler walks the pages and presses each control once, so a control added later is covered.
- Expect: no `dream.consent` with `enabled: true`, and no `dream.setSettings` that holds `enabled` with any value but false. Every control whose words offer to turn dreams on puts CARD on screen with the focus on its heading.
- Runs: [A]. PR1.

**T-D10b-61 No yes by accident**
- Verifies: CS1, CS2, D10b-R1, D10b-A10
- [A] Rows, in the new-chat view and on DP, by click, Enter and Space, for `CS1.on` and `CS1.no`:

  | Row | The press comes | Requests |
  |---|---|---|
  | a | 0.4 seconds after CARD was first drawn | none |
  | b | 0.6 seconds after it | one |
  | c | 0.4 seconds after the list of providers was drawn anew (DCH), CARD having stood there for an hour | none |
  | d | 0.6 seconds after that | one, with the new names |
  | e | 0.4 seconds after CARD came back: from DP, or from behind "Set up checks for this project?" | none |

- Expect: a press that comes too early changes nothing and shows nothing, and the next one works. CARD drawn again with the same providers, by typing or by a push, doesn't start the time anew.
- [A] `dream.settings` is held: DP has no button that CARD could push away or take the place of (T-D10b-03). The list of all chats is held: no CARD, so `CS2.oldChats` never comes late.
- Runs: [A]. PR1.

**T-D10b-23 The three settings**
- Verifies: CS3, D10b-P2, RU3
- [A] At the foot of DP and nowhere else, under `CS3.title`: `CS1.isOn` with `CS3.off`, keeping the PC awake, and the nightly limit (`CS3.limit`). No other control is there, and the app has no settings page for them. The models show as text with `CS3.modelsInFile`, or `CS3.modelsInFile.two` when they differ.
- [A] `CS3.off` sends one `dream.setSettings { enabled: false }`, without a dialog. Then CARD leads the page, the foot has `CS3.on`, and `CS3.on` only shows CARD. A run that works at that moment stops by itself (T-D10b-41 shows it), and nothing is sent but the setting.
- [A] The limit: 150,000 shown with separators. Rows: 0 (saved, with `CS3.zero`: no model call, and no cost), 5,000,000 (saved), 5,000,001, -1, 1.5, empty, letters (`CS3.badLimit` at the field, not sent). FR's `badSetting` shows the same line. It is saved with its own button, `RU3.save`, and never while typing.
- [A] `CS3.keepAwake` shows `keepAwake` of `dream.settings`, off in SET-ON. On sends one `dream.setSettings { keepAwake: true }`, off the same with false, without a dialog. It works with SET-OFF and SET-ASK too, and dreams stay as they were. After it, the words for `input` and `idle` follow (T-D10b-42).
- [A] A higher limit is saved: `CS3.fromNextNight` says that it counts from the next night (Q5). It shows for a raised limit only.
- [A] The cost: with the default model `CS3.cost` shows, a fixed sentence with its date, and at a limit of 150,000 `CS2.limit.standard` after it. With any other model there is no amount of money, only `CS3.priceUnknown` with `usualTokens` (Q27). The same on CARD.
- [A] The config can't be written: the old values are back, with `CS1.failed` beside them.
- Runs: [A]. PR1.

**T-D10b-54 A story: from the key to the first note**
- Verifies: CS1, CS2, CS3, NT1, DP5, D10b-G3, D10b-A10
- [A] One window, one stateful FR, no reload:
  1. 25 Dec, 18:00. A new home without a key. No CARD.
  2. The key is saved. The first chat of the new project has "Set up checks for this project?" and no CARD. The user presses Skip: the empty new-chat view has CARD, with the tick off and without `CS2.oldChats`.
  3. The user types a message and sends it. The chat starts, and CARD is not in it.
  4. 19:00. A new chat: CARD is there again, now with `CS2.oldChats` (Q33). The user sets the tick and presses `CS1.on`: one `dream.consent` with `enabled: true`, `["gemini"]` and `keepAwake: true`. CARD is gone from here and from DP.
  5. DP has the three lines of `DP5.what`, and at its foot dreams on, 150,000 and keeping awake on.
  6. The first night's run ends at 22:40, and what needs the user has `later: true`. DP lists the night at once. No NOTE and no number.
  7. 26 Dec, 05:00, DCH: NOTE is there. CARD never came back.
- Expect: at each step no other write than the one it names, step 2's Skip being today's. Focus moves only by the user's own press.
- Runs: [A]. PR1.

## The morning note (NT)

**T-D10b-24 When it appears**
- Verifies: NT1, D10b-G2, D10b-A3
- [A] An unseen N3 is there unless a row says otherwise:

  | Row | What happens | NOTE |
  |---|---|---|
  | a | OPEN-APP, on the start screen and with c2 open | there |
  | b | the window was BACK all night; FRONT at 08:00 | there |
  | c | the window was open and in front all night, the PC was locked; the run ends at 22:40 (DCH) | not there at 22:40 or at 04:58; there at 05:00 (DCH), without a click (Q12) |
  | d | the same window, with a half-typed message in the box | there from 05:00; text, caret and focus untouched |
  | d2 | the PC slept at 05:00, and DCH comes on waking at 07:30 | there at 07:30 |
  | d4 | the run's commit was at 02:00, and a restart finished it at 08:00 (DCH); `from` is 05:00 | there at 08:00 |
  | d3 | FRONT at 23:30 on 25 Dec, and at 04:58 on 26 Dec | not there: `from` is still to come |
  | d5 | DCH comes while this PC's clock still says 04:59:10 | there: a note counts as due from one minute before its `from` |
  | e | FRONT with no unseen note, or none at all | not there |
  | f | N3 is closed in W2X, then FRONT here | not there |
  | f2 | N3 is closed here, `dream.noteSeen` fails, then FRONT and DCH | not there: this window leaves out that night and all before it |
  | g | N3 is still on screen on 27 Dec at 05:00, when NIGHT(4)'s note may be shown | one card, the new night first; until 05:00 only N3 |
  | h | FRONT three times in a row | there once, and announced once |
  | i | `dream.notes` fails | not there, no error in the chat; the next FRONT asks again |
  | j | dreams were switched off after that night | there, at 05:00 too (DCH) |
  | k | a memory page or DP is open | not over it; there on return to the chat |
  | l | an onboarding chat is open, which has no message box (O9) | not there |

- Expect: `dream.notes` is asked at OPEN-APP, at FRONT and at DCH, and by no timer. `from` is compared with the clock when the answer is read. A note that isn't due is never drawn on NOTE nor announced. Dates on the card are the nights' own.
- Runs: [A]. PR1.

**T-D10b-25 It never gets in the way**
- Verifies: NT1, MN2, D10b-G2, RU2
- [A] NOTE stands on the start screen, and with a chat open it stands above the message box, in the page's flow and not over the chat's text. In the document's order it comes after the message box. It isn't a dialog and has no backdrop.
- [A] When it appears the focus stays. Typing goes on in the box, Enter sends the message, Esc stops a running answer and leaves NOTE there, and Shift+Tab still changes the mode.
- [A] From the box, Tab alone reaches NOTE's first line, past the box's own controls. Tab goes on through its lines and foot and then to the rest of the page.
- [A] POLITE says `NT1.announce` once, a short line with the counts and not the whole note: `.one` when one needs the user, `.none` when none does, and `.other` when nothing was learned and nothing needs the user.
- [A] Close: NOTE goes at the press and not at the answer, one `dream.noteSeen { run }` with the newest night shown, never with one that isn't due, and the focus is in the message box. An answer to `dream.notes` that was on its way doesn't bring it back. On a failure it stays closed in this window and is back at the next OPEN-APP. "See all" sends the same one request and opens DP (Q14). Back from there: NOTE is gone. If the request fails, DP opens all the same. No other button of NOTE marks it seen.
- Runs: [A]. PR1.

**T-D10b-26 One card at a time, in order**
- Verifies: NT1, CS1, D10b-A3
- [A] Rows, with N3 unseen. NOTE waits while a card is there (Q11), and "Set up checks for this project?" comes before both:

  | View | Also waiting | On screen |
  |---|---|---|
  | c2 | a permission card | the permission card only; `y` answers it; then NOTE |
  | c2 | a permission card comes while NOTE is there, focus in NOTE | the permission card; NOTE steps aside unseen, focus goes where P2.6 puts it, and NOTE is back after the answer |
  | the first chat of a new project | "Set up checks for this project?", SET-ASK | that card only; answered or skipped, CARD only; after either of its buttons NOTE |
  | the same | "Set up checks for this project?", SET-ON | that card only; answered or skipped, NOTE |
  | new chat | SET-OTHER | CARD only; after either of its buttons NOTE |
  | c2 | SET-OTHER | NOTE; CARD is never in a chat |
  | c1, with no task yet | M5's hold line SN-5, whose long form stands only there | both: SN-5 is one line, not a card |

- Expect: nothing is sent by stepping aside. `y`, `a` and `n` never act on NOTE.
- Runs: [A]. PR1.

**T-D10b-27 The eleven kinds: words, button, end**
- Verifies: NT2, D10b-R2, D10b-R3, D10b-A3
- [A] One night for each row, with one `needsYou` entry in its note, and the same in the list but for `merge` (Q15, Q16):

  | Kind | `ids` | Words | Button (`NT3.see`, `NT2.openMemory`, `NT2.reword`, `NT2.compare`) opens | It is off the list when FR's `needsYou` drops it after |
  |---|---|---|---|---|
  | `accept` | HOLD | `NT2.accept` | LRN of HOLD | accept; reject; 30 days |
  | `rootFull` | WAIT | `NT2.rootFull` | the memory list of the first of its `scopes`; with null there, DP | the user groups entries |
  | `titleTaken` | WAIT, then the one with the title | `NT2.titleTaken` | the page of the second one, which is live | one is renamed |
  | `notWorking` | TESTS | `NT2.notWorking` | M5's edit form of TESTS | saved with another text; deleted |
  | `missed` | TESTS | `NT2.missed` | the same, focus on the hint's field | the same |
  | `belowLine` | OWN, and a pinned one | `NT2.belowLine` | that memory's page | used; unpinned; deleted |
  | `codeGone` | OWN | `NT2.codeGone` | the same | its file is found again; reworded; deleted |
  | `conflict` | NEW, TESTS | `NT2.conflict` with both titles | `NT2.needs.conflict.do`, then both texts whole, one after the other, each with a link to its page; `DP3.byModel` under a title only when a dream wrote that memory | one is changed or deleted |
  | `merge` | the user memory, then the two copies | `NT2.merge` | LRN of the user memory, with the two copies below under `NT2.copies`, each with Delete (M5 DR2) | it is never on the list: T-D10b-52 |
  | `secret` | L1; and WAIT, on the bench | `NT2.secret`, without a title | L1's page; LRN of WAIT | the text is gone |
  | `unchecked` | a file on the bench that no dream may check | `NT2.unchecked` | that memory's page | restored; reworded; deleted (Q39) |

- Expect in each row: one line, one button, the title in quotation marks in its own element (M5 ES9, Q24). The button sends no write. After the end DCH comes and the line is gone from NOTE, from DP and from DREAMS' number, with no new night. For `merge` the line goes when the note is seen.
- [A] "Open memory" for `codeGone` with PTR, which is stale in `bench/`, and for `unchecked`: M5's page of that memory opens with its whole text and the ways to edit, restore and delete it, and not an error or the list (D10a SM6). Saving an edit, a restore or a delete there takes the line away after DCH. A memory that is still being checked never opens there, but as LRN.
- [A] A title that is null: the line reads `NT2.<kind>` with `NT2.untitled` in its place, never an empty pair of marks. An unknown kind reads `NT2.other` and opens DP.
- [A] After the button's page is left with Back, the focus is on that line's button. When the line is gone meanwhile, it is on the button of the next line of NOTE that has one, "Learned" included, else on its heading.
- Runs: [A]. PR1.

**T-D10b-28 Order, six lines and the foot**
- Verifies: NT2, NT6, NT1, D10b-A3
- [A] The heading is `NT.title.one` with 25 Dec. N3 gives five lines, in this order: `accept` HOLD; learned NEW (`NT2.learned`); being checked WAIT with 3 active days and no date (`NT2.checking`; with 1 and with 0 left its other forms); gone FADE; gone PTR. HOLD isn't a second time under "being checked" (Q13).
- [A] With one more gone: six lines and "See all" without a number. With two more: six lines, and `NT2.more` with 1. What needs the user is never what is cut, unless there are more than six of it.
- [A] Close (`NT2.close`) is at the top right, beside the heading, and last in the document's order, so that Tab reaches the first line first (T-D10b-25). The foot holds, in this order, `NT2.seeAll` and `NT4.undo`, and as the last line in small text the tokens. None of them counts as one of the six.
- [A] The tokens: `NT6.tokens` with 41,000 in and 9,000 out. Two models: one line for each. `standard: 0`: no more words. `standard: 2`: `NT6.standard.some` with 2; `standard: 1`: `NT6.standard.one`. There is no other form. No amount of money. A night without a cost: no line.
- [A] The words of each `why`, each on its own line, from `NT2.gone.<why>` and `NT2.notDone.<why>`: `faded`, `stale`, `hidden`, `reworded`, `contradicted`, `expired`, `refused`, `rejectedBefore`, and D9's `pendingLeft` words; `budget`, `partSkipped`, `memoryHeld`, `memoryUnavailable`, `memoryRefused`, `failedCheck`, `skepticFallback`, `quotaExhausted`, `authFailed`, `modelNotFound`. An unknown one reads the group's `other`: `NT2.gone.other`, `NT2.notDone.other`. A waiting item that left has `NT2.untitledItem` in the title's place.
- Runs: [A]. PR1.

**T-D10b-29 Five nights at once, and what is already settled**
- Verifies: NT1, NT2, D10b-A3
- [A] Notes of NIGHT(-1) to NIGHT(3), none seen: one card, what needs the user first over all nights, then newest first, six lines in all, `NT2.more` with the rest. The heading is `NT.title.range` with the first and the last day, the month said once when both days are in the same month ("21 to 25 Dec", or "Dec 21 to 25" where the month stands first) and both days in full over two months or two years. Each line but those that need the user has its night's day. The tokens are the sum of the nights, one line for each model. Close sends `dream.noteSeen` once, with NIGHT(3).
- [A] A line `accept` of NIGHT(1) that the user settled since, so that `needsYou` lacks it: not on the card.
- [A] A note with only "learned", while an `accept` of a night seen long ago still waits: the card has no line for it. DREAMS' number and DP have it (Q13).
- [A] NEW was deleted since, so FR sends `gone: true` and no title: the card leaves its line out, since it is no longer true, and NIGHTP keeps it, with `NT2.deleted` in the title's place and without a button (Q32). The line for FADE under "gone" stays on both. A title of null without `gone` reads `NT2.untitled`. A note that has no line left, only its tokens, shows no card.
- Runs: [A]. PR1.

**T-D10b-30 No words of a model in the note**
- Verifies: MN1, NT2, NT6
- [P] 200 random `dream.notes` answers, in which every title holds a `TITLE-` marker, and FR's `dream.run` holds `MODEL-` markers in arguments, reasons and texts.
- Expect: no `MODEL-` marker is in NOTE, in its accessible names or in an announcement. A `TITLE-` marker stands only inside a title's own quoted element (Q24). All other text of NOTE is in WORDS, or a number or a date.
- [A] NOTE sends no `dream.run`, `dream.items` or `memory.node`, so it can't have such a text.
- Runs: [P] + [A]. PR1.

**T-D10b-31 See it, then Accept**
- Verifies: NT3, D10b-R3, RU2
- [A] LRN of HOLD, from NOTE, from WLIST and from DP. From top to bottom: title, kind, scope; the summary, the hint and the whole text, each a part of its own; each source with its words; why it waits (`NT3.why`), and both arguments; when it starts (`NT3.starts` with `daysLeft`, 5 here, and no date; `.one` for 1, `.zero` for 0, and no such line without `daysLeft`), when it expires (`NT3.expires`, 24 Jan 2027), and `NT3.allowRules`, that an earlier "Always allow" lets the agent do it without asking; then `NT3.accept`, and beside it "This is wrong". No other view has Accept, NOTE and WLIST included.
- [A] Accept: one `dream.accept { id: "psh00001", base: C1 }`, the commit its text was read at (Q29). Then `NT3.accepted` says that it starts with a later night, and not that it is on now. Accept is gone, the state reads `DP3.now.accepted`, "This is wrong" stays, focus is on `NT3.accepted`, POLITE says it. NOTE's line is gone.
- [A] Accepted in W2X while this page is open: the same view after DCH, and no request from here.
- [A] Refusals: `notWaiting` and `unknownLearning` (it expired, or was rejected elsewhere): the page is read again and says what is true now. Opened by its id alone, as from NOTE, one that is deleted reads `DP3.gone`, since `dream.items` holds no deleted memory. `dreamStateBusy`: `RU3.busy` at the button, and a new press sends it again. The window stood open for 31 days and Accept is pressed: `notWaiting`, the same way.
- [A] A learning that isn't `held` never has Accept.
- [A] HOLD's answer lacks one of `title` (null), `summary`, `openWhen` or `body`, one row for each: that part isn't drawn, and Accept is INERT, also after SEE of all that is there. Nothing is sent.
- Runs: [A]. PR1.

**T-D10b-32 Accept waits until all of it was on screen**
- Verifies: NT3, D10b-A4, MN4, D10b-R3
- Setup: LRN of HOLDL. "All parts" are the title, the summary, the hint, the end of the text, the end of each of the 20 sources, and the lines beside Accept.
- [A] At first Accept is INERT with `NT3.missing` and the number of parts still to come as its reason (Q17). The number goes down with each part. Rows, each on a fresh page:

  | Row | What is tried | `dream.accept` |
  |---|---|---|
  | a | a click, Enter and Space on Accept, before any SEE | none |
  | b | Tab from the heading: focus reaches Accept; Enter | none; the reason is read out |
  | c | SEE of all parts but one, for each of them in turn; click and Enter | none |
  | d | SEE of the text's start only, the text being longer than the window | none |
  | e | SEE of all parts, in any order | Accept turns on, POLITE says so once, focus stays; one press sends one |
  | f | e, then DCH adds a source or changes the text, or the press is answered `staleBase` | off again until the new part was on screen |
  | f2 | e, then DCH changes only the day, the origin, the question or the scope of one source | off again until that source was on screen: a part is all that it shows |
  | f3 | e, then DCH with the same parts at a newer commit | stays on, and the press sends the newer commit |
  | g | e, then the page is left and opened again | off again |
  | h | a wide window in which all is on screen at once | on, without scrolling |
  | i | SEE of all parts while the window is hidden or minimised (`visibilityState`) | none; once it is visible, the parts on screen count |
  | j | there is no `IntersectionObserver`, it throws, or it never calls | none, however long the page is open |
  | k | what Accept's press does is called with one part missing, past the INERT button | none: the check stands in the sending too |

- [B] The preview page at 720x480 with 200% text, with real layout and a real observer: scrolled to the end in steps, Accept turns on at the last part and not before. Jumped straight to the end with End, it stays off and says how many parts weren't on screen.
- [A] The parts are cut nowhere: no "show more" on this page, and nothing is folded.
- [R] By hand at 720x480 with 200% text, with the mouse, with Tab, Space and Page Down, and with Narrator reading line by line: Accept turns on only after the last source was read, and it can be reached in each of the three ways.
- Runs: [A] + [B] + [R]. PR1.

**T-D10b-33 "This is wrong"**
- Verifies: NT5, MN4, D10b-R3, RU2
- [A] From NOTE's line of NEW, from a night's row, from WLIST and from a memory's page. On the first three it opens LRN with the text first, and sends nothing but reads. Only the button after the text on LRN, or on the memory's page, opens the dialog.
- [A] By what it is:

  | It is | Before the dialog | Request after the press |
  |---|---|---|
  | live, nothing under it (NEW) | `memory.deletePreview` | `dream.reject { id: "pnpm0001", base: C1 }` |
  | live, and only it leads to two others | the same | the same shape, with `orphans: { kind: "keep", under }`, or `{ kind: "delete", count: 2 }` |
  | on the bench (WAIT, HOLD) | none | `dream.reject { id, base }` |
  | a candidate | none | `dream.reject { id, base }` |

- Expect: the dialog has M5 DR2's build: the links that go, the memories under it with "Keep them" chosen at first, Cancel first and focused. Its heading is `NT5.title`; then come the title in quotation marks and `MP2.means`, or `MP2.means.notInUse` for something that isn't in use yet. M5's DR-1 and DR-2 aren't there, since they are about deleting (Q18). The memories under it stand after `NT5.leads`, the choices are `NT5.keep` or `NT5.keepUnder`, and `NT5.deleteToo` with 2; `NT5.each` shows only while the second is chosen. The other button is `NT5.press`. No tick or choice is made for the user but "Keep them".
- [A] The dialog stays as it was opened: a push that changes the text or the memories under it draws nothing new in it, and the press sends the commit of the text that was read.
- [A] After it: `NT5.done` in POLITE, LRN shows it as rejected (`DP3.now.rejected`, with `DP3.rejected.means`, for a candidate `DP3.rejected.candidate`), with `DP3.takeBack`, NOTE's line is gone, focus is on the page's heading.
- [A] `wouldOrphan { count: 3 }`: the preview is read again, the dialog says so with `NT4.changed`, the choice is back at "Keep them", and nothing is sent until the next press. `dreamStateBusy`, `busy`: `RU3.busy` in the dialog, which stays; `held`, -32603: the error line there. `unknownLearning`: the dialog closes, and the page says that it is gone. `staleBase`: T-D10b-53.
- [A] `madeFrom` names two project memories: the page lists both by title under `NT5.madeFrom`, each with its own way to its text. A title of null reads `NT2.untitled`. Neither is ticked or rejected (Q19).
- [A] An index a dream made and the user's own memory have no such button.
- Runs: [A]. PR1.

**T-D10b-34 Undo this night**
- Verifies: NT4, D10b-A5, RU2
- [A] NOTE's foot and NIGHTP(NIGHT(3)) have `NT4.undo` with 25 Dec. `dream.undoPreview` gives N3's run. With `{ none }` for `notNewest`, `tooOld`, `nothingToUndo` or `alreadyUndone` the button isn't there, and no other night's page ever has one.
- [A] Rows for the preview: (a) all three lists full; (b) to (d) one of them empty; (e) only "stays"; (f) 60 rows in each; (f2) more than 200 in one; (g) a `stays` row for each `why`: `touched`, `moved`, `hidden`, `returned`, `gone`, `titleTaken`, `secret` with a null title, `codeRefGone`, `evidenceGone`.
- Expect: the dialog has `NT4.title` with the date, `NT4.goes`, `NT4.back` and `NT4.stays` with every title, an empty list left out, and each `stays` row with `NT4.why.<why>`, `NT4.why.other` for an unknown one. In f2 the list has 200 rows and `NT4.more` with the rest. `NT4.counts` says that what svapna learned that night counts as wrong; it is there whenever `goes` isn't empty. Cancel is first and focused, and the other button is `NT4.press`. Before the press nothing but the preview was asked.
- [A] Undo: one `dream.undo { run, base }` with the preview's two values. Then `NT4.done` in POLITE, the button is gone in both places, the night's rows show what is true now, and the focus is on the heading of the page or of NOTE.
- [A] In (e) Undo is off, with `NT4.nothing` as the reason.
- Runs: [A]. PR1.

**T-D10b-35 Undo, when time or memory has moved on**
- Verifies: NT4, D10b-A5
- [A] Rows:

  | Row | What happens | Result |
  |---|---|---|
  | a | the note is of NIGHT(3) and first seen on 1 Jan, day 7 | the button is there with 25 Dec, so nobody takes it for last night |
  | b | the dialog stands open over midnight into day 8, then Undo | `tooOld`: the dialog closes, `NT4.tooOld`, the button goes |
  | c | a new night is committed while the dialog is open, then Undo | `notNewest`: `NT4.notNewest`; no other night is undone |
  | d | memory moved | `staleBase`: the preview is read again and drawn, `NT4.changed` shows, the focus is on Cancel, and nothing is sent until a new press |
  | d2 | memory moves while the dialog is open, before any press | the dialog stays as drawn; the press sends the preview's `base`, and row d follows |
  | e | undone in W2X | `alreadyUndone`: closes, `NT4.alreadyUndone` |
  | f | `held`, `dreamStateBusy` (`RU3.busy`), -32603 | the line inside the dialog, which stays |
  | g | the connection drops after the press | after the reconnect the preview is read; the request isn't repeated |
  | h | NOTE shows NIGHT(3) and NIGHT(2), and the night that can be undone is NIGHT(2), since NIGHT(3) only added evidence | the button has 24 Dec (Q26) |

- Runs: [A]. PR1.

**T-D10b-36 The sidebar's number, and no Windows notification**
- Verifies: NT7, DP1, D10b-G1
- [A] DREAMS is one button right under "Memory", with `NT7.entry`. With three in `needsYou` it shows `NT7.needsYou` with 3, in words and in its accessible name. With none it has no number. There is never a dot.
- [A] The number follows DCH in A and W2X, stays after NOTE is closed, and doesn't count what was learned. An entry with `later: true` isn't counted: with three in `needsYou`, one of them `later`, it shows 2, and 3 after the DCH of 05:00. With only `later` ones there is no number. It isn't on "Memory", whose badge is M5's.
- [A] DREAMS is there while its reads are held and when they fail, without a number.
- [A] A night ends, the note comes, a run fails: no Windows notification, no sound, no flash of the taskbar. FR sees no such command.
- Runs: [A]. PR1.

**T-D10b-56 A dream that worked by day asks the next day**
- Verifies: NT1, NT7, DP1, D10b-A3
- [A] One window and W2X on one stateful FR. SET-ON, no unseen note:
  1. 26 Dec, 10:50. A dream works while the user types in c2. It ends at 11:00 (DCH), with a `needsYou` entry `accept` for HOLD and `from` 27 Dec 05:00.
  2. For the rest of the day, FRONT every hour, OPEN-APP at 15:00, a new chat at 16:00: no NOTE, nothing announced, no number on DREAMS, in both windows.
  3. 17:00. The user opens DP: the new night is on top, and "What needs you" has HOLD with its button, whole and at once. Back: still no NOTE and no number. Nothing was marked as seen.
  4. 27 Dec, 05:00 (DCH): NOTE is there, and DREAMS has 1.
- [A] The same, but the user accepts HOLD from DP at 17:00. On 27 Dec NOTE has no line for it, and DREAMS has no number.
- Expect: the app sends no write but the Accept.
- Runs: [A]. PR1.

## The Dreams page (DP)

**T-D10b-37 The page from top to bottom, and the nights**
- Verifies: DP1, D10b-G1, CS1, D10b-R2
- [A] From DREAMS, with SET-OTHER and a run paused. In order: CARD, what needs you (`DP1.needs`), what is on now (`DP4.title`), the nights (`DP1.nights`), "Is it helping?" (`DP6.title`, T-D10b-43), the settings. With SET-ON and nothing waiting the first two are absent, and no empty heading is left.
- [A] "What needs you" is whole: ten entries, one of each kind but `merge`, with T-D10b-27's words and buttons, and not cut at six. It has those of old, seen nights, and those with `later: true`: the page hides nothing.
- [A] The nights are those of `dream.runs`, newest first, each with its date and one line:

  | The run | Its line |
  |---|---|
  | `applied`, `counts` 1, 2, 1, 2 | `DP1.learned`, `DP1.checking`, `DP1.needsYou` and `DP1.gone` in one line, parts of 0 left out |
  | `applied`, `note: false` | `DP1.nothing` |
  | `empty` | `DP1.noChats` |
  | `cancelled` | `DP1.dropped` |
  | `stopped: true` | the above with `DP1.stopped` |

- [A] Under CARD, with SET-ASK, SET-OFF and SET-OTHER: what needs you is there whole. In the place of what is on now stands `RU3.off`, or `RU3.provider` for SET-OTHER, without "Dream now".
- [A] Two runs on one day, one by `/dream now`: two rows, told apart by their time.
- [A] A row opens NIGHTP as a page of its own. Back and Esc return to the row, scroll as it was. DP itself: Back and Esc return to c2.
- [A] `left: 30`: more nights are asked with `before`, and none is there twice.
- Runs: [A]. PR1.

**T-D10b-38 One night**
- Verifies: DP2, MN1
- [A] NIGHTP(NIGHT(3)): `DP2.title` with the date, the note in full with all lines and both cost numbers, `NT4.undo`, then under `DP2.learnings` a row for each learning: outcome in words, title, kind, scope, number of sources (`DP2.sources`). FULLNIGHT gives NEW, WAIT, HOLD, FADE and PTR.
- [A] Each `outcome` reads `DP2.out.<outcome>`: `live`, `benched`, `needsYou`, `notYet`, `refused`, `dropped`, `deleted`, `hidden`. When `now` says something else, the row says both with `DP2.since`: the outcome of that night, then `DP3.now.<now>` with a small first letter, since it stands inside a sentence. `benched` reads `DP3.now.needsYou` while it waits for the user, and `DP3.now.accepted` once they accepted it. A `needsYou` that no longer waits reads `DP2.out.needsYou.past`.
- [A] A claim, a title and a summary are the only words of a model in a row, in quotation marks and with `DP3.byModel` once above the list.
- [A] A night without a note shows `DP2.nothing` and its rows, if any. A night with `trimmed: true` shows its note and `DP2.trimmed`, and no rows that open into nothing.
- [A] A run that was open when the page was drawn ends: T-D10b-05 holds.
- Runs: [A]. PR1.

**T-D10b-39 One learning, and why**
- Verifies: DP3, RU1, D10b-A6, MN1
- [A] LRN of NEW has, from top to bottom: its title and its state (`DP3.now.<now>`) with kind, scope and night; `DP3.byModel` once, then summary, hint and text, those that the answer has; under `DP3.sources` each source with its day, its words and its origin; under `DP3.why` the reason of the outcome, then `DP3.for` and `DP3.against` with their arguments. Origins:

  | `origin` | Label |
  |---|---|
  | `userTyped` | `DP3.typed` |
  | `userReply` | `DP3.answered`, with the agent's question above the answer, marked `DP3.asked` |
  | `userPasted` | `DP3.pasted` |
  | `repo` | `DP3.repo` |
  | `harnessFact` | `DP3.svapnaSaw` (Q20) |
  | anything else | `DP3.otherSource`, never "You typed" |

- [A] Both arguments stand under `DP3.byModel` of their own, each with it, not once for two. They come after svapna's own lines and never look like one. The question of a reply isn't in the user's block.
- [A] `reason` is one of D5's twelve codes or `failedCheck`: `DP3.reason.<code>`. It is one of the note's `gone` words: `NT2.gone.<why>` with the title. It is unknown or null: `DP3.reason.other`.
- [A] No arguments, since it was never debated, its trace was trimmed or its chat was deleted: one line, `DP3.noArguments`, and no empty heading (Q21). A source whose chat was deleted isn't there, and nothing says what it said.
- [A] LRN of HX: T-D10b-04 holds here with 20 such sources.
- [A] A source's day is local. Its chat, if it is still there, is a link by its title; the words themselves aren't.
- Runs: [A]. PR1.

**T-D10b-40 Take back**
- Verifies: DP3, NT5
- [A] Rows:

  | The learning | "Take back" | Sends |
  |---|---|---|
  | a candidate the user rejected | there | one `dream.dropRejection { id }`; then `DP3.takenBack`: svapna may learn it again |
  | a live or benched memory the user rejected, or undid with its night | there | M5's restore form from `memory.restorePreview`; its Restore sends `memory.restore`; it says that the memory comes back live |
  | rejected by the debate, dropped, faded | not there: only the user's own rejection can be taken back (Q1) | |

- Expect: the first has no dialog, and the focus is on its result. The second follows M5 T-M5-148 to T-M5-152, a taken title included.
- [A] `unknownLearning`: the page is read again. A double click sends one.
- Runs: [A]. PR1.

**T-D10b-41 The run now, and Stop**
- Verifies: DP4, RU3, RU2
- [A] DST in turn: `running` with each of D6's steps, `paused` with each `why`, `waiting` with each `why`, `idle`.

  | Status | Shows | Stop |
  |---|---|---|
  | `running { step }` | `DP4.step.<step>`, `DP4.tokens` | there (`DP4.stop`) |
  | `paused { why }` | `DP4.paused`, the words of `why` (T-D10b-42), the tokens | there |
  | `waiting { why }` | the words of `why` | there: it calls off tonight's run (D10a SM1) |
  | `idle` | why none runs (T-D10b-42) | not there |

- Expect: the steps are `lateFacts`, `read`, `labels`, `group`, `debate`, `promotions` and `build`; `read` has the words `DP4.step.reading`, and an unknown one reads `DP4.step.other`. The tokens are text beside any bar. A step's change is not announced.
- [A] Stop: one `dream.stop {}`, no dialog, `DP4.stopping` until DST `idle`, also when a DST with a step comes first. Then `DP4.stopped`: what was found is kept, and "Dream now" starts again. A run that was only waiting gives `DP4.stopped.nothing`. Dreams stay on: the settings are unchanged and CARD doesn't show.
- [A] Stop in the moment the run ends: `{}`, and the page shows the end. Stop from W2X: the same here after DST.
- [A] Tokens over the limit, by one count that was off (D6 B4): shown as they are.
- Runs: [A]. PR1.

**T-D10b-42 Why no dream runs, and the way out**
- Verifies: RU3, DP4, D10b-R4, D10b-A1
- [A] Each row twice where it can: as `dream.status` with the page open, and as the answer to "Dream now".

  | Answer | Words | Way out, and what its press does |
  |---|---|---|
  | `input` | `RU3.input`; with `keepAwake: false` also `RU3.input.byDay` | "Dream now" (`DP5.now`): `dream.now` |
  | `task` | `RU3.task` | `RU3.openChat` opens the chat whose task runs; with several, the newest |
  | `battery` | `RU3.battery` | "Dream now" |
  | `memoryHeld`, and `memory` while M5's status is `held` | `RU3.memoryHeld` | `NT2.openMemory`: the Memory page with M5's card |
  | `memoryUnavailable`, and `memory` while it is `unavailable` (Q4) | `RU3.memoryUnavailable` | `NT2.openMemory`: the Memory page with M5's reason |
  | `retry` | `RU3.retry` with the local time of `next`; without it `RU3.retry.soon` | "Dream now" |
  | `notAnswered`, `off`, and `idle` with SET-ASK or SET-OFF | `RU3.off` | CARD, on the page above it, and no "Dream now"; as the answer to `/dream now` the focus is on CARD's heading |
  | `provider`, `providerNotAgreed` | `RU3.provider`, with the names in `providers` that aren't in `agreed` | the same |
  | `purge`, `purgeWaiting` | `RU3.purge` | none, and the words say that it goes on by itself |
  | `capUsed` | `RU3.capUsed` | `RU3.changeLimit`: the limit's field, focused, with `CS3.fromNextNight` (Q5) |
  | `alreadyRunning` | `RU3.alreadyRunning` | the run on top |
  | `dreamStateUnavailable`, `damaged` or `newerFormat` | `RU3.dreamStateUnavailable` | `RU3.fresh`, which opens FRESH (T-D10b-55), and `RU3.openLog` |
  | `dreamStateUnavailable`, `guardFailed` | `RU3.guardFailed` with the folder's path | `RU3.openLog` only |
  | `idle` with SET-ON | `RU3.idle` (Q4, Q31): before 22:00, after the night's run, and after Stop; with `keepAwake: false` also `RU3.idle.byDay` | "Dream now" |
  | an unknown one | `RU3.other` | "Dream now" |

- Expect: the words and the way out are there together, in text, and one at a time. "Dream now" that answers another row puts that row's words in place. A refusal stays until a later DST or DCH (T-D10b-59 f). When the cause ends (DST), the words go by themselves.
- [A] `keepAwake` changes while the page is open (DCH): the words of `input` and `idle` gain or lose their second part. No other row changes with it.
- [A] The page is left open from 21:00 to 09:00: it goes from `idle` through `waiting`, `running` and back to `idle`, and the new night is on top of the list. No timer asked for it.
- Runs: [A]. PR1.

**T-D10b-43 "Is it helping?"**
- Verifies: DP6, DP1, RU2, RU5, D10b-A11
- [A] HELPS stands after the nights and before the settings, closed. DP sends no `dream.report` until it is opened; then one `dream.report {}`. Closed and opened again it is asked again.
- [A] REP: `DP6.sentence` says that 3 dreams could be compared and that such numbers also move by chance. Then a table with three rows, newest first, each with the day, the project's name and both rates before and after, under `DP6.beforeAfter` and the headers `DP6.night`, `DP6.project`, `DP6.passed` and `DP6.notCorrected`. NIGHT(-20) reads 80% (24 of 30), then 55% (11 of 20). Below it `DP6.cut` with 4 and `DP6.filling` with 1, and `DP6.drops` with 1 of 6 beside 1 of 5. `cut` or `filling` of 0: its sentence isn't there.
- [A] Rows:

  | Row | `dream.report` | HELPS |
  |---|---|---|
  | a | no dream yet: all empty, `drops` null | `DP6.none`, no table and no empty heading |
  | b | dreams, but no window is full: `filling: 2` | `DP6.none`, no table, `DP6.filling` with 2, `DP6.tooFew` for the drops |
  | c | 10 windows, `compared: 10` | 10 rows |
  | d | 10 windows, `compared: 11` | 10 rows, and the sentence says 11 (Q34) |
  | d2 | two windows of one dream, in p1 and p2 | two rows, in the order of the answer; the sentence counts one dream |
  | e | a rate with `tooFew` | `DP6.tooFew` in place of that rate; the other one is there |
  | f | a rate with `noTests` | `DP6.noTests` in its place |
  | g | `drops` null | `DP6.tooFew` in the line of the drops |
  | h | a drop of 25 points, and a rise | both are plain rows, told by their numbers only |
  | i | DSU(`damaged`) | `RU3.dreamStateUnavailable` with its way out |
  | j | -32603 | the error line and Try again, inside HELPS; the rest of DP works |

- Expect in each row: no percentage without its counts. No advice, no button in the table, and no word that a drop led to anything or that a number proves something. Nothing is told by colour, arrow or icon alone.
- [A] The table is a table for a screen reader: each column has a header, and each row is named by its day and project.
- [R] At 720x480 with 200% text all of a row can be read, and the page doesn't scroll sideways.
- Runs: [A] + [R]. PR1.

**T-D10b-44 Before the first night**
- Verifies: DP5, RU3, D10b-A1
- [A] `dream.runs` is empty, SET-ON: `DP5.what.1` to `DP5.what.3`, three lines, and "Dream now" (`DP5.now`). A press sends `dream.now`, and T-D10b-42 holds for the answer. No heading for nights or for what needs you.
- [A] The same with SET-ASK and SET-OFF: CARD leads, `RU3.off` and the three lines are below it, and "Dream now" isn't there: the way to a first dream is the card.
- [A] The first run starts: the empty text goes and the run is on top. It ends `empty`: there is one night in the list, and the empty text doesn't come back.
- Runs: [A]. PR1.

**T-D10b-55 "Start dreams fresh"**
- Verifies: RU6, RU3, RU2, D10b-A12
- [A] With DSU(`damaged`) and DSU(`newerFormat`), DP has the button. With `guardFailed` it doesn't, and there is no other way to FRESH. While dream state can be read, it is nowhere.
- [A] FRESH is built as M5's "Start memory fresh" (T-M5-73), with `RU6.title` and the button `RU6.press`. It has `RU6.goes`: what was being checked or noted, the scores, the nights, and what the user rejected before it was a memory, which may come up once more. `RU6.stays`: every memory, the settings, what the user wrote in BOX, and something being checked that the user edited, which stays on hold. `RU6.files`: the old files are set aside, hold words from the user's chats, and go with the next chat they delete or after 30 days. `RU6.tonight`: tonight's limit then counts as used up.
- [A] The safe button is first and has the focus. It, Esc and Enter on it send nothing, and the focus is back on the button that opened FRESH.
- [A] The other button: one `dream.startFresh { seen: "damaged" }`, the reason that DP showed (Q35). A double click sends one. While it runs, both buttons are off.
- [A] Results:

  | FR answers | Then |
  |---|---|
  | `{}`, DCH | FRESH closes, `RU6.done` in POLITE, the focus is on DP's heading |
  | `notAllowed`, and dream state can be read again | FRESH closes, DP is read again and shows what is true; no second request |
  | `notAllowed`, and it is `newerFormat` by now | the same; the button is there again, and its press sends `newerFormat` |
  | `busy` (`RU3.busy`), `held`, `notReady`, -32603 | the line in FRESH, which stays; a new press sends it again |

- [A] The page after it: what needs you is absent, the nights are empty, `DP5.what` shows, HELPS opens with `DP6.none`, and the foot has the same three settings as before. BOX has its lines. CARD isn't there: the yes still holds. "Dream now" gives `capUsed`, and its words say that a new limit counts from the next night.
- [A] W2X has FRESH open too when A starts fresh: its press gives `notAllowed`, as above.
- [A] The connection drops after the press: nothing is sent again by itself, and after the reconnect DP shows what is true.
- [A] M5's Memory page is as before, with every memory.
- Runs: [A]. PR1.

## On the Memory pages (MP)

**T-D10b-45 The score and its marks**
- Verifies: MP1, MP3, RU2
- [A] A memory's page, with `dream.memory`'s answer:

  | Memory | Answer | Shows |
  |---|---|---|
  | TESTS | 40, `high`, `lastUsed` 24 Dec | `MP1.score` with 40, `MP1.high`, `MP1.lastUsed` with the day |
  | NEW | 50, `medium`, `lastUsed` null | 50, `MP1.medium`, `MP1.neverUsed` |
  | FADE | 12, `low`, `state: "deletion"` | 12, `MP1.low`, `MP3.fading` |
  | PTR | 40, `state: "stale"` | `MP3.stale` |
  | TESTS, in `notWorking` of `dream.marks` | | `MP3.notWorking`, and `MP3.notWorking.why` |
  | WAIT | `score` null, `state: "probation"` | no number, `MP1.notLive` |
  | OWN, by the user; IDX | `score` 50 `medium`; `score` null | nothing of this: the user wrote it, and an index has no score |

- [A] These lines stand after the memory's text. "Why this score" (`MP1.whyButton`) is closed at first. Opened, it lists the history newest first, each with its day, `MP1.why.<why>`, its signed points and, when the entry has a `chat` that is in the app's list, a link to it: `set`, `reward`, `blame` with 0 and with -10, `contradicted`, `decay` with -0.25. `left: 30`: `MP1.more`.
- [A] A score of 39.5 shows as one number, the same here and in the history's sum. Not a percent, not a star, no colour alone.
- [A] `dream.memory` and `dream.marks` are asked after the first paint. If they fail, these lines are absent, and the memory's page is as in M5.
- The list's marks are T-D10b-51.
- Runs: [A]. PR1.

**T-D10b-46 "This is wrong" on a memory's page**
- Verifies: MP2, NT5, MN4
- [A] TESTS' page has "This is wrong" as a button of its own, before the "More" menu that holds Delete (M5 ND10), and sends the commit of the page as `base`. `MP2.onPage` is in view and tied to the button, and the dialog has `MP2.means`. OWN's page, IDX's and an older version's have Delete only. No row of the list has it.
- [A] `dream.reject` is sent, and never `memory.delete`. Delete still sends `memory.delete` and has M5's words, unchanged.
- [A] Under HELD, UNAV and disconnected it is INERT with M5 LD8's reason, as Delete is.
- [A] Afterwards p1's list shows with the focus on its heading, as M5 DR4. It is in the deleted list, and Restore works.
- Runs: [A]. PR1.

## The chat's delete dialog (DD)

**T-D10b-47 What the dialog says**
- Verifies: DD1, MN3, D10b-A7
- [A] Delete on c2's row asks `chat.deletePreview { chatId: "c2" }`. Rows:

  | Row | `memories` | `items` | `goes` | The dialog |
  |---|---|---|---|---|
  | a | none | none | all 0 | today's, byte for byte |
  | b | one | none | all 0 | `DD1.lead`, `DD1.memories` with one box |
  | c | L1, L2, L3, stale L5 | `w1`, `w2` | 2 candidates, 1 benched | `DD1.lead`, `DD1.memories` and `DD1.items` with both lists, L5 marked `MP3.stale`, `DD1.goes.checked` with 1 and `DD1.goes.collected` with 2 |
  | d | none | none | 2 benched, 3 candidates | no list and no `DD1.lead`; both `DD1.goes` lines, and what stays |
  | e | none | none | only `lines: 40` | today's (Q23) |
  | f | 60 | none | all 0 | 60 boxes in a list that scrolls in itself; the buttons stay on screen |
  | g | 200, `left: 30` | none | all 0 | 200 boxes and `DD1.notListed` with 30: they stay |

- Expect: every box is unticked, in every row, also after a tick, Cancel and a second opening. There is no "tick all". The order is: today's text, what rests on it, what goes anyway, what stays, the buttons, Cancel first and focused.
- [A] `DD1.stays.<word>` shows for each word in FR's `stays` and for no other: `notTicked`, `history`, `startRecords`, `otherChats`, `rejections`, `tombstones`, `taskRecords`. `notTicked` shows only with a list to tick. It and `history` are in view; the others are in a fold, `DD1.stays.title`, closed at first, which a click, Enter and Space open. With none of the others there is no fold. In rows a and e nothing of this shows.
- [A] L1 and `w1` ticked, Delete: one `chat.delete { chatId: "c2", memories: ["<L1>"], items: ["w0000001"] }`. Nothing ticked: both lists empty. In row a the request is today's with two empty lists. Cancel and Esc send nothing.
- [A] A box's name is its title or text, its scope with it, and Space ticks it. A press on the text of a row ticks it too.
- Runs: [A]. PR1.

**T-D10b-48 The dialog when reading fails or things move**
- Verifies: DD1, RU3, MN3
- [A] Rows:

  | Row | What happens | Result |
  |---|---|---|
  | a | the preview is held | `RU3.loading` in the dialog, Delete off, Cancel works |
  | b | `dreamStateUnavailable` | `DD1.listMissing`: the list is missing, and no memory in use will be deleted. Delete is on and sends empty lists |
  | c | -32603, or `busy` | `DD1.listFailed`, with `RU3.tryAgain`; Delete as in b |
  | d | the preview comes after Cancel | nothing opens |
  | e | a night ends while the dialog is open (DCH) | the lists stay as drawn; what isn't on them isn't deleted |
  | f | a ticked memory was deleted elsewhere | the request goes out as ticked, and no error is shown for it |
  | g | `chat.delete` is refused | the dialog stays with the ticks |
  | h | a task runs in c2 | today's rule for a running chat, unchanged: at `chatBusy` the dialog closes and the banner says to stop the chat first |
  | i | the connection drops with two boxes ticked | Delete is off with the banner's reason; the ticks are kept |

- Expect: in no row is a box ticked by the app, and no memory goes that wasn't on screen with its title.
- Runs: [A]. PR1.

**T-D10b-49 The story of one morning**
- Verifies: NT1, NT2, NT3, NT4, NT5, NT7, DP1, DP3, DD1, MN2
- [A] One window, one stateful FR, no reload:
  1. 25 Dec 21:30. c2 is open with half a sentence in the box. The window is left like that. The night runs, and N3's note is stored at 22:40 (DCH). Nothing shows, and DREAMS has no number.
  2. 26 Dec 05:00 (DCH). NOTE is above the box, and DREAMS has 1. At 08:00 the user is back: the half sentence is there, and it is finished and sent without touching NOTE.
  3. HOLD: "See it", all parts on screen, Accept. NOTE has the next line focused.
  4. NEW: "This is wrong", the text, the dialog, the press. NOTE's line is gone.
  5. "Undo this night" is offered with 25 Dec. The preview lists WAIT and HOLD under goes and FADE under comes back; NEW, already rejected, is under stays as `gone`. Undo.
  6. DREAMS has no number any more. NIGHT(3)'s page shows each learning with what became of it, and the undo is no longer offered.
  7. c2 is deleted. The dialog names what still rests on it, unticked.
- Expect: at each step the request is the one the step names, and no other write. At no step is the chat covered, and after each the focus is where T-D10b-27, 31, 33 and 34 say.
- Runs: [A]. PR1.

## Added with the answers

**T-D10b-50 A change in one window reaches the other**
- Verifies: NT1, NT7, CS1, CS3, RU3, RU6, D10b-A9
- [A] A and W2X on one stateful FR, which pushes `dream.changed {}` to both after each change (Q3). Each row is done in A, with W2X showing the view named:

  | In A | W2X shows | W2X afterwards |
  |---|---|---|
  | the key is saved | the new-chat view, empty | CARD |
  | yes, no | CARD | CARD is gone |
  | dreams off in the settings, a new limit, keeping the PC awake | DP's foot | the new values, CARD on top after off |
  | Close or "See all" on NOTE | NOTE | NOTE is gone, focus untouched |
  | Accept of HOLD | LRN of HOLD; DREAMS | `NT3.accepted`; one less |
  | reject of WAIT; of a candidate | NOTE; LRN | the line is gone; "Take back" |
  | "Take back" | LRN | as before the rejection |
  | Undo | the open Undo dialog; NIGHTP | the dialog stays as drawn, its press gives `alreadyUndone`; the rows as they are now |
  | a run is applied | DP; the start screen | a new night on top; no NOTE yet |
  | nothing: it is 05:00 | the start screen; DREAMS | NOTE; the number |
  | "Start dreams fresh" | DP | T-D10b-55's page after it |

- Expect: W2X reads again only what it shows, once for each push, and sends no write. Ten pushes in a row lead to no more than two reads of each kind. A push while disconnected isn't missed: the reconnect reads again.
- [A] Without any push nothing is asked: an hour of fake time sends nothing.
- Runs: [A]. PR1.

**T-D10b-51 Marks in the memory list**
- Verifies: MP3, RU2, RU1
- [A] `dream.marks { projectId: "p1" }` answers TESTS and FADE as `fading`, TESTS as `notWorking`, PTR and one with a null title as `stale` (Q22).
- Expect: it is asked once, after the tree's first paint. TESTS' rows, under each parent and in the filter's list, have `MP3.fading` and `MP3.notWorking` beside M5's marks, FADE `MP3.fading`. In a row's accessible name they come before the title.
- Expect: the stale ones stand under a heading of their own, `MP3.staleTitle`, after the tree and not in it, with their titles, or `NT2.untitled`. Each opens its memory's page (D10a SM6). They aren't in M5's count of memories or in its filter. With none, the heading isn't there.
- [A] The user page asks without `projectId` and shows only marks of the user scope. `left: 30`: `MP3.more`.
- [A] It fails: the tree is as in M5, without marks, heading or error. DCH: it is asked again, and focus, opened branches and scroll stay.
- [A] Under HELD the marks show; where M5 draws no tree, nothing of this does.
- Runs: [A]. PR1.

**T-D10b-52 The offer to merge**
- Verifies: NT2, NT7, DP1, DP2, D10b-R2
- [A] A night's note has `merge` with three ids, and `needsYou` of `dream.notes` doesn't (Q16).
- Expect: the line is on NOTE, first with what needs the user, and counts the copies that are left (`NT2.merge`, with one left its `.one`). It isn't left out for being absent from the list, as T-D10b-29's `accept` is. DP's "What needs you" doesn't have it, and DREAMS doesn't count it. That night's page has it for good.
- [A] "See it": LRN of the user memory with both copies under `NT2.copies`, each with its text, Delete and a link to its page. Nothing is chosen, and keeping both needs no press. Back, then Close: the line is gone and doesn't come back the next day.
- [A] One copy is deleted: the page shows the one that is left. A copy that was gone before isn't listed.
- Runs: [A]. PR1.

**T-D10b-53 The text changed after it was read**
- Verifies: NT3, NT5, MP2, MN4, D10b-R3, DP3
- [A] LRN of HOLD, all parts on screen, and LRN of NEW and TESTS' page with the dialog open. The page was read at C1. The memory changes at C2, and the press comes before any push. FR answers `staleBase` (Q18).

  | Press | Then |
  |---|---|
  | Accept | nothing is accepted; the page is read again, `NT3.changed` in ASSERT, Accept is off until the new parts were on screen |
  | "This is wrong" in the dialog | the dialog closes, the page is read again with the new text at the top, `NT5.changed`, focus on the heading |

- Expect: one request for one press, with `base: C1`. The next press sends `base: C2`. Nothing is sent again by itself.
- [A] Memory moves to C2, but this memory didn't change: `base: C1` is sent as read, FR accepts it, and no line shows. The app never refuses by itself.
- [A] One page is of one commit. When the text and the sources of LRN come in two answers with different commits, both are read again until they agree, and nothing with two commits is drawn or can be pressed. The `base` is the commit of the text on screen, also when the app has heard of a newer one since.
- [A] A push of C2 arrives before the press: the page is read again, and the press sends C2.
- Runs: [A]. PR1.

---

## Screenshots for Paril

By `scripts/tests/ui-shots.ps1`, on stubbed data, each view and state once. All in dark at 1280x800. **L** adds light, **H** high contrast, **S** 720x480 with 200% text. The PR also shows its "before". Paril approved pictures of most of these on 27 Dec 2026; what he gets now is the real app beside them, with every difference named.

| No. | View and state | Also |
|---|---|---|
| 1 | Message box: `/` typed, the two commands | L |
| 2 | Chat: the line after `/remember` | |
| 3 | The same with dreams off | |
| 4 | Message box: refused, pasted | S |
| 5 | Waiting list: every state and mark | L H S |
| 6 | Waiting list: empty, closed | |
| 7 | Preferences box in the project's settings, with a pasted line | L |
| 8 | Preferences box in project setup, refused at line 3 | S |
| 9 | Preferences box: can't be read | |
| 10 | Consent card in the new-chat view: two buttons, the tick off | L H S |
| 11 | Consent card for another provider | |
| 12 | Consent card: the yes couldn't be saved | |
| 13 | The three settings, with the cost sentence | L S |
| 14 | Note above the message box: N3 | L H S |
| 15 | Note on the start screen | |
| 16 | Note: all eleven kinds, two shots since six fit | |
| 17 | Note: five nights | |
| 18 | A chat with a permission card while a note waits | |
| 19 | Action habit: Accept still off | L H S |
| 20 | Action habit: Accept on | S |
| 21 | Action habit: accepted | |
| 22 | "This is wrong": the dialog with memories under it | L S |
| 23 | Undo: all three lists | L H S |
| 24 | Undo: memory has changed | |
| 25 | Sidebar: Dreams with a number | L H |
| 26 | Dreams page: what needs you, a run, nights | L H S |
| 27 | Dreams page: dreams off, card on top | |
| 28 | Dreams page: before the first night | S |
| 29 | Dreams page: each row of RU3, one strip each; `input` and `idle` with keeping awake on and off, `dreamStateUnavailable` with and without "Start dreams fresh" | |
| 30 | Dreams page: loading | |
| 31 | Dreams page: one part failed | |
| 32 | Dreams page: disconnected | |
| 33 | One night, with a note | L |
| 34 | One night, without a note | |
| 35 | One learning, with both arguments | L H S |
| 36 | One learning, rejected, with "Take back" | |
| 37 | One learning with hostile text | S |
| 38 | "Compare": two memories | |
| 39 | "Is it helping?": REP, and too few | L H S |
| 40 | A memory's page with its score and "Why this score" open | L H |
| 41 | The memory list: two marks on rows, the stale ones under their own heading | |
| 42 | Delete dialog: memories, items, what goes, what stays, the fold closed | L H S |
| 43 | Delete dialog: only things that go anyway | |
| 44 | Delete dialog: 60 memories | S |
| 45 | Delete dialog: the list is missing | |
| 46 | One learning, never debated: no arguments | |
| 47 | One learning: the text changed before Accept | |
| 48 | Note: the merge offer, and its page with the two copies | |
| 49 | "Start dreams fresh": the dialog | L H S |
| 50 | Dreams page right after a fresh start | |
| 51 | Consent card: the tick set, on an install without a chat | |
| 52 | The first chat of a new project: "Set up checks for this project?" alone, with dreams unanswered and a note waiting | |
| 53 | Delete dialog: the fold open | S |
| 54 | Before the switch-on: the sidebar with a chat, `/` typed, the line after `/remember`, the waiting list | |

## Planted mistakes

Each is put into the finished code once, one at a time, and the named case has to fail.

| The mistake | Case |
|---|---|
| "Turn on dreams" is sent by something other than CARD, or with names that weren't on screen | 21, 22 |
| the half second is left out | 61 |
| Accept is on before the last part, or counts a part while the window is hidden | 32 |
| the check is only in Accept's button | 32 k |
| a benched memory with a missing part can be accepted | 31 |
| `base` is the newest commit the app knows, not that of the text on screen | 33, 53 |
| Undo sends another `base` than the preview's, or is sent again by itself | 35 |
| "Start dreams fresh" is sent twice, or with a reason that wasn't on screen | 55 |
| a box of the delete dialog is ticked at first, or a memory goes that wasn't ticked | 47, 48 |
| a command goes to `chat.send` or `chat.queue` | 09, 11, 13 |
| plain text is taken for a command | 09, 57 |
| an answer from before a write is drawn after it | 59 |
| a pasted span is sent as typed, by the message box, the list or BOX | 12, 60, 62 |
| the app's switch differs from the daemon's | 01 |
| the app takes a chat with only a noted line for unused when it is left | 63 |
| the daemon takes a chat with only a `remembered` record for unused | 63 [I] |

**Not covered here, by design.** What the daemon does behind each method (D10a, D9, D6 and M4 test that), the words themselves (Paril), and real layout in an automatic test: jsdom has none, so "on screen" is a stand-in in [A], and checked in a browser in [B] and by hand in [R].

## Coverage map (spec rule to cases)

63 cases. The numbers are T-D10b cases. A script made this table from the "Verifies" lines.

| Rule | Cases |
| --- | --- |
| CP1 | 09, 10, 12, 57, 60 |
| CP2 | 11, 12, 57, 60, 63 |
| CP3 | 11, 13 |
| CP4 | 13 |
| WL1 | 14, 58 |
| WL2 | 15, 16, 57 |
| WL3 | 14 |
| PB1 | 17, 19, 57, 62 |
| PB2 | 18 |
| CS1 | 01, 20, 21, 22, 26, 37, 50, 54, 61 |
| CS2 | 21, 54, 61 |
| CS3 | 22, 23, 50, 54 |
| NT1 | 24, 25, 26, 28, 29, 49, 50, 54, 56, 59 |
| NT2 | 27, 28, 29, 30, 49, 52, 58 |
| NT3 | 31, 32, 49, 53 |
| NT4 | 34, 35, 49 |
| NT5 | 33, 40, 46, 49, 53 |
| NT6 | 28, 30 |
| NT7 | 36, 49, 50, 52, 56 |
| DP1 | 36, 37, 43, 49, 52, 56, 58 |
| DP2 | 38, 52 |
| DP3 | 39, 40, 49, 53, 58 |
| DP4 | 41, 42, 59 |
| DP5 | 44, 54 |
| DP6 | 43 |
| MP1 | 45 |
| MP2 | 46, 53 |
| MP3 | 45, 51 |
| DD1 | 47, 48, 49 |
| RU1 | 04, 12, 18, 39, 51 |
| RU2 | 05, 06, 07, 08, 10, 16, 17, 25, 31, 33, 34, 41, 43, 45, 51, 55, 58 |
| RU3 | 03, 13, 14, 19, 23, 41, 42, 44, 48, 50, 55, 59 |
| RU4 | 08 |
| RU5 | 02, 21, 43 |
| RU6 | 50, 55 |
| D10b-A1 | 03, 08, 42, 44 |
| D10b-A2 | 09, 11, 12, 60 |
| D10b-A3 | 24, 26, 27, 28, 29, 56 |
| D10b-A4 | 32 |
| D10b-A5 | 34, 35 |
| D10b-A6 | 04, 39 |
| D10b-A7 | 47 |
| D10b-A8 | 06, 07 |
| D10b-A9 | 05, 16, 19, 50, 59 |
| D10b-A10 | 01, 20, 22, 54, 57, 61 |
| D10b-A11 | 43 |
| D10b-A12 | 55 |
| D10b-P1 | 02 |
| D10b-P2 | 23 |
| D10b-G1 | 36, 37 |
| D10b-G2 | 24, 25 |
| D10b-G3 | 20, 54 |
| D10b-G4 | 14 |
| D10b-G5 | 09 |
| D10b-R1 | 20, 21, 22, 61 |
| D10b-R2 | 27, 37, 52 |
| D10b-R3 | 15, 27, 31, 32, 33, 53 |
| D10b-R4 | 13, 42 |
| MN1 | 04, 30, 38, 39 |
| MN2 | 20, 25, 49 |
| MN3 | 20, 47, 48 |
| MN4 | 32, 33, 46, 53 |

## Answered

The planner settled these on 22 Dec 2026. The cases follow the answers.

- **Q1** `dream.run` gives each learning's outcome, reason, evidence and arguments, and only the user's own rejection has "Take back" (D10a SM1, DP3).
- **Q2** `pending.list` gives `learning` and `hiddenWhy` (D9 M3).
- **Q3** `dream.changed {}` goes to every window (D10a SM2): 50.
- **Q4** `retry` has `next` (D6 N5), M5's status tells a hold from memory that can't be read, and RU3 has a row for `idle`.
- **Q5** A raised limit counts from the next night, and the words say so (CS3, RU3).
- **Q6** Changed on 27 Dec 2026: one pull request, so no split and no link that waits for a later one: 01.
- **Q7** Small letters at the very start; Enter or Tab fills in, Esc closes only the list (CP1).
- **Q8** Without a chat `/remember` makes one first; the onboarding chat refuses it (CP1).
- **Q9** The line about dreams being off follows the settings of the moment (CP2).
- **Q10** On the Dreams page "Keep dreams off" shows only while unanswered. Since Paril's answer to D10a-P2, 23 Dec, "Not now" is nowhere (CS1).
- **Q11** The note waits while a permission card or the consent card is there (NT1).
- **Q12** The note also appears in a window left open. Since 23 Dec it does so at the 05:00 from which it may be shown, not when it arrives (NT1, D10a NO7).
- **Q13** Unseen notes only, without what is no longer true; foot and tokens don't count toward the six (NT2).
- **Q14** Changed: "See all" marks the note seen too (NT1): 25.
- **Q15** As used: both texts whole for "Compare", the live memory for `titleTaken`, the scope's list for `rootFull`: 27.
- **Q16** Changed: no method to keep the copies; the offer is only in the night's note (D10a NO6, NT2): 52.
- **Q17** Accept is off, and says how many parts are missing, until the end of every part was in view (NT3): 32.
- **Q18** Changed: MP2's words, and `dream.accept` and `dream.reject` carry `base` and answer `staleBase` (D10a SM2): 53.
- **Q19** The two project memories are listed after the reject, nothing chosen (NT5).
- **Q20** The fifth origin reads "svapna saw it" (DP3).
- **Q21** One line says that there are no arguments (DP3).
- **Q22** Marks come from `dream.marks`, stale ones under a heading of their own (MP3): 51.
- **Q23** Trace lines, and what stays in any case, don't count (DD1).
- **Q24** A title may stand in the note, in quotation marks (NT2, must not 1).
- **Q25** The waiting list shows also while memory is on hold or can't be read (WL3).
- **Q26** The button carries the date of the night that can be undone (NT4).
- **Q27** Another model gets the usual tokens and `CS3.priceUnknown` (CS3).
- **Q28** The log button, and since Paril's answer to D1-P1, 23 Dec, "Start dreams fresh" (RU3, RU6): 42, 55.
- **Q29** As used: both answers carry `commit` (D10a SM2).
- **Q30** As used: `dream.items` has the fields of `learnings` (D10a SM1).
- **Q31** Accepted: "the next night" in both (RU3).
- **Q32** Accepted: `gone: true` and no title (D10a NO4).
- **Q33** As used, like Q34 to Q39 settled on 23 Dec 2026: whether there are old chats comes from the app's own list (CS2): 21, 54.
- **Q34** The sentence of "Is it helping?" counts every dream with a full window, not only those in the table (D8 SH3, DP6): 43.
- **Q35** `dreamStateUnavailable` has `why`, and for `guardFailed` the `path` (D10a SM1): 42, 55.
- **Q36** The tick shows the stored setting, off at first, and either answer stores it (CS1): 20.
- **Q37** What needs the user and stands in no note counts in the sidebar; only `later` ones don't (D10a NO7): 36.
- **Q38** `dream.changed` tells every window that the question is there (D10a CO1): 20, 50.
- **Q39** The eleventh kind is `unchecked` (NT2): 27.

Paril chose (b) for D8-P1 on 23 Dec 2026, so T-D10b-43 and screenshot 39 are back, rewritten for DP6.

## Settled before the build

By Paril on 27 Dec 2026:

- **S1** Until the switch-on the app hides the Dreams entry, the card, the note and `/dream now` behind a switch of its own, which a static check keeps equal to the daemon's. `/remember`, its list and the preferences box stay: 01, 57.
- **S2** In a new project's first chat "Set up checks for this project?" comes first, and the consent card and the note wait behind it: 20, 26, 54.
- **S3** One pull request, its three areas as commits of their own: 01.
- **S4** The words: 02 and every key.
- **S5** `/remember` picked from the list: the user's own `/` stays typed, and the app's letters are pasted: 60, and T-D9-50 for the daemon.

By the reviews of the plan, the same day:

- **S6** A press within half a second after the consent card or its providers were drawn sends nothing, every failure has one sentence, and nothing is sent again by itself: 20, 21, 61.
- **S7** A part counts for Accept by all that it shows, and only while the window is visible. The check stands in the sending too: 32.
- **S8** A dialog keeps what it was opened with, and its commit: 05, 33, 35.
- **S9** A write or a push makes every older read of the same thing worthless: 59.
- **S10** The way back is one page for one press, to where the way began: 58.
- **S11** The note's foot has "See all", then Undo; Close is at the top right. A closed note stays closed in this window, with all older ones: 24, 25, 28.
- **S12** Under the consent card the reason why no dream runs stands without "Dream now", and what needs the user stays: 37, 42, 44.
- **S13** The preferences box keeps origins as the message box does: 62.
- **S14** The delete dialog keeps the less urgent part of what stays in a fold: 47.

By the coder's questions and answers before the tests, the same day:

- **S15** Before the switch-on the mark of day 8 has words of its own. The lines for dream files keep theirs: 15, 57.
- **S16** After `staleBase` "This is wrong" closes its dialog, and Undo reads its preview again with the focus on Cancel: 35, 53.
- **S17** A `reason` that is a word of the note's `gone` reads as in the note: 39.
- **S18** The undo lists come whole, and the app draws 200 rows of each: 03, 34.
- **S19** Summary and hint are parts of their own, and a benched memory that lacks a part can't be accepted: 31, 32.

By the coder's notes while the tests were written, the same day:

- **S20** A chat with only a noted line counts as used, in the app and in the daemon: 63.
- **S21** The marked row is told by `aria-activedescendant` alone, the empty waiting list has no button, and a pasted line doesn't make the box invalid: 10, 14, 17.
- **S22** `NT3.starts` takes its number from `daysLeft`: 31.
