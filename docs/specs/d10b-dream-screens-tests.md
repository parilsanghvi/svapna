# D10b the dream screens: test cases (written from the spec, before any code)

Test agent, 22 Dec 2026. Source: `docs/specs/d10b-dream-screens.md` as it stands after the 28 answers (commit 63de26e) and after Paril's answers of 23 Dec 2026 (commit 98ba02f), with [d10a-note-and-undo.md](d10a-note-and-undo.md) and its ["Shapes used"](d10a-note-and-undo-tests.md), [d9-waiting-list.md](d9-waiting-list.md), [d6-dream-schedule.md](d6-dream-schedule.md) (S8, O, N), [d7-scores.md](d7-scores.md) (RP), [d8-is-it-helping.md](d8-is-it-helping.md) (SH3), [d1-dream-state.md](d1-dream-state.md) (SF), and from `origin/main` M5 (`m5-memory-view.md`) with its test cases. The UI plan's issues #249 to #251, #253, #254, #259, #262 and #264 were read for what they change. No Rust or TypeScript code was read, and nothing was built or run.

**What must hold for the user.** Every case serves one of these:

1. Dreams never go on without the card, and the card says all that a yes means.
2. Nothing is accepted or rejected before its text was in front of the user.
3. The user sees what was learned, from which words, and whose words those are.
4. No screen gets in the way: not of typing, not of a chat, not of a permission question.
5. When nothing happens, the screen says why and gives a way out.

(Q1) to (Q39) mark a place that a question settled, listed under [Answered](#answered). **[P1]**, **[D6-P6]** and **[D1-P2]** mark what rests on Paril's open answers D10b-P1 (the words, judged with screenshots), D6-P6 (working by day while svapna is open) and D1-P2 (30 days), written for the recommended answer.

## Conventions used by every case

The conventions of `m5-memory-view-tests.md` hold: the tags **[A]**, **[P]**, **[S]** and **[R]**, the $0 rule, the fake relay **FR** with `fr.on`, `fr.hold` and `refuse(reason, extra)`, the second window **W2X**, **SENT**, **STAT**, **INERT**, **POLITE**, **ASSERT**, the hostile values **HS**, **HL** and **HB**, **ESC**, **ESC1**, "shown escaped", its memory fixtures and its shared checks **KC**, **NW**, **NX**, **NR** and **N6**. Only the differences are listed.

- The daemon is always FR. Answers have D10a's, D9's and D6's shapes, unchanged. What the views need beyond those is under "Shapes".
- FC is vitest's fake clock with a set date. The zone is `Asia/Kolkata`. Unless a case says otherwise it is 26 Dec 2026, 08:00, window A is in front, the chat c2 of project p1 (`alpha`) is open and idle, dreams are on with a yes for `gemini`, and memory is OK(C1).
- Each case's last line, **Runs:**, gives its tags and the PR that must pass it.
- **MN1** to **MN4** are the spec's "Must nots" in their order.

**Words by key.** Paril reviews the words (D10b-P1), so no case holds a sentence of a view. A case names a key, and the test looks it up in one table, **WORDS**, typed from what Paril approved and never read from the app's copy file. A key is the rule and a name: `NT2.accept`, `RU3.battery`, `CS1.on`. `<title>` in a key's text is filled and escaped as the case says. A changed word changes WORDS and no case. T-D10b-02 checks the table itself.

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
| **N3** | the note of NIGHT(3), with `from` 26 Dec 05:00: learned NEW; checking WAIT (`left: 3`) and HOLD (`left: 5`); needs you `accept` HOLD; gone FADE `faded` and PTR `hidden`; cost `gemini-helium`, 41,000 in, 9,000 out, `standard: 0` |
| **SET-ON** | `enabled: true`, `ask: false`, `nightlyTokens: 150000`, `usualTokens: 80000`, `keepAwake: false`, both models of `gemini`, `providers` and `agreed` `["gemini"]` |
| **SET-ASK** | SET-ON with `enabled: null`, `ask: true`, `agreed: []` |
| **SET-OFF** | SET-ON with `enabled: false`, `ask: false` |
| **SET-OTHER** | SET-ON with `providers: ["gemini","other"]`, `ask: true` |
| **REP** | `dream.report` with 3 full windows: NIGHT(-20) in p1, passed first time 24 of 30 (80) then 11 of 20 (55), not corrected 27 of 30 (90) then 18 of 20 (90); NIGHT(-40) in p1 with `tooFew` for the first rate; NIGHT(-60) in p2 with `noTests` for it. `compared: 3`, `cut: 4`, `filling: 1`, `drops` 1 of 6 and 1 of 5 |
| **HOLDL** | the longest action habit: a title of 80, a summary of 200, a hint of 160 characters, a body at M2 SZ1's limit, and 20 sources of the longest snippet |
| **HX** | hostile: HS, then `<button>Accept</button>`, a line that reads like the label of the Accept key, a forged origin label, U+2066, and `x` up to 10,000 characters |

**Shapes**

These are part of the spec (D10a SM1, SM2; D9 M3; D6 N5). They stand here and nowhere else.

- **`dream.run`**: each entry of `learnings` is `{ id, now, outcome, reason, title, kind, scope, day, held, body?, sources: [{ origin, day, chat, text, question? }], for?, against? }`. `for` and `against` are the advocate's and the skeptic's arguments. `day` is the day it went on the bench.
- **`dream.marks { projectId? }`** answers `{ stale: [{ id, scope, title }], fading: [id], notWorking: [id], left }`. A stale one's title is null when it can't be sent. One id can be in both of the other lists.
- **`dream.accept { id, base }`** and **`dream.reject { id, base, orphans? }`**: `base` is the commit the text was read at. When that memory has changed since: `staleBase`.
- **`dream.changed {}`** goes to every window after a run is applied, after each change by a method of D10a SM1, and at the 05:00 from which a note may be shown (D10a NO7).
- **`pending.list`** items have `learning`, the id of the candidate or memory, once there is one, and with `shown: false` also `hiddenWhy`: `noRoom`, `notLookedAt` or `needsYou`.
- **`dream.status`** has `next`, the time of the next try, with `retry`.
- `dream.run` and `dream.items` give `commit` (Q29), and `dream.items` has the fields of `learnings` (Q30). The words of `outcome` and `now` are in "Shapes used" of D10a's test cases.

**Checked at the end of every [A] case,** beside M5's

- **NOYES**: no `dream.consent` with `enabled: true` was sent, except after a press on `CS1.on` in CARD.
- **CALM**: focus moved only by the case's own press or key.
- **PLAINDREAM**: no raw reason, state, kind or origin name of the daemon is on screen or announced (M5 MX7).

---

## All views

**T-D10b-01 Each PR sends only its own methods**
- Verifies: D10b-A10, CS1
- [S] `ALLOWED_METHODS` gains exactly, and the relay's Rust list has each (Q6):

  | PR | Methods |
  |---|---|
  | PR1 | `pending.add`, `pending.list`, `pending.drop`, `project.preferences`, `project.setPreferences`, `dream.settings` |
  | PR2 | `dream.consent`, `dream.notes`, `dream.noteSeen`, `dream.accept`, `dream.reject`, `dream.dropRejection`, `dream.undoPreview`, `dream.undo`, `dream.items`, `dream.run` |
  | PR3 | `dream.setSettings`, `dream.status`, `dream.now`, `dream.stop`, `dream.runs`, `dream.memory`, `dream.marks`, `dream.report`, `dream.startFresh`, `chat.deletePreview` |

- [S] A button, link or row of the command list that leads to a later PR's view isn't drawn before that PR.
- [S] In the app's source `enabled: true` is sent in one place, and that place is used by the consent card alone. `dream.setSettings` is never built with `enabled: true`.
- [S] `dream.consentClosed` is nowhere in the app or the relay.
- [S] No new Tauri command, no notification plugin, no new local storage key.
- Runs: [S]. Every PR.

**T-D10b-02 The words [P1]**
- Verifies: D10b-P1, RU5
- [S] Every key used by a case is in WORDS, and every string the app gains has a key. The two are equal.
- [S] No string of WORDS holds an emoji, an exclamation mark, "I learned", "I ", "we", "great", "well done", "successfully", or M5 MX7's words.
- [A] Each key is drawn at least once by the cases of its PR.
- [A] Each key with a number reads right at 0, 1 and 2.
- [R] Paril gets the table with PR1, all keys of all three PRs, and the screenshots of each PR with it.
- Runs: [S] + [A] + [R]. Every PR.

**T-D10b-03 Every view in every state**
- Verifies: RU3, D10b-A1
- [A] One row per view. "Loading" holds the read, "error" refuses it with -32603 and with `dreamStateUnavailable`, "off line" is `conn("disconnected")` with the view open.

  | View | Loading | Empty | Error | Too many |
  |---|---|---|---|---|
  | WLIST | `RU3.loading` inside it | closed, `WL1.empty` | the error line and Try again; the tree below works | 50 items, all there (D9 W6) |
  | BOX | box off, `RU3.loading` | an empty box | not shown as empty: `PB.unreadable`, no Save | n/a |
  | CARD | not drawn before `dream.settings` answered | n/a | not drawn in a chat; on DP the error line | n/a |
  | NOTE | not drawn | not drawn | not drawn, no error in the chat | T-D10b-28 |
  | DP | per part: one slow part doesn't hold back the others | T-D10b-44 | per part, with Try again for that part | `left: 30`: "show more" asks with `before` |
  | NIGHTP | `RU3.loading` | a night with no learnings: its note or `DP2.nothing` | `unknownRun`: `DP2.gone` | `left` |
  | LRN | `RU3.loading` | n/a | `DP3.gone` | more than 20 sources can't come |
  | HELPS | inside it | `DP6.none` | inside it | 10 rows at most, by D8 SH3 |
  | FRESH | n/a: it opens on what the page has read | n/a | T-D10b-55 | n/a |
  | Undo's preview | the lists' place reads `RU3.loading`, Undo off | `none` | the line inside the dialog, Undo off | `left` or 200 rows, scrolling in the list |
  | "Why this score" | inside it | `MP1.noHistory` | inside it | `left: 30` |
  | CDEL | T-D10b-48 | today's dialog | T-D10b-48 | T-D10b-47 |

- Expect also: Try again repeats only the read that failed. An answer that comes after the view was left draws nothing.
- Expect while disconnected, in every view: what is on screen stays, the Reconnecting banner shows, and each button that sends is INERT with the banner as its reason. Typed text stays. After the reconnect each open view reads again, once.
- Runs: [A]. Each view with its PR.

**T-D10b-04 Hostile text on every surface**
- Verifies: RU1, D10b-A6, MN1
- [A] HX, or its one-line form, is shown escaped in each of these: a waiting item's text; the line in the chat after `/remember`; a box line and the message beside it; titles in every line of NOTE; a night's rows; LRN's title, summary, hint, text, each source's words, a reply's question, both arguments; the undo lists; the "This is wrong" dialog; the score's history; CDEL's memories and items; a provider's and a model's name; a project's name in HELPS; the folder's path of `guardFailed`.
- [A] In LRN with HX in a source, `getAllByRole("button", { name: <Accept's key> })` finds svapna's own button only. The forged origin label is inside the quoted text, and the real label stands outside it.
- [A] A click on any part of HX sends nothing and opens nothing. In a name, a tooltip and an announcement the marks are plain text.
- [A] HX's 10,000 characters: a list row and an announcement hold at most 200 characters of it (M5 ES3), LRN holds all of it, wrapped.
- [P] 300 strings from M5 T-M5-92's alphabet through a note title, a source and an argument: no `a`, `img` or `button` comes from any, and every letter is there, in order.
- [R] HX in LRN and in NOTE at 720x480: nothing leaves its block, and svapna's own lines keep their place.
- Runs: [A] + [P] + [R]. Each surface with its PR.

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
- Runs: [A]. Each view with its PR.

**T-D10b-06 Keyboard only, through everything**
- Verifies: RU2, D10b-A8
- [A] With `userEvent.keyboard` and no pointer, in one run: accept HOLD from NOTE; reject NEW with a choice for its orphans; undo the night; take back a rejection; answer CARD with each of its two buttons, once with the tick set by Space; change the limit; switch keeping the PC awake on and off; switch dreams off; add and remove a waiting item; save BOX; stop a run; open "Why this score" and "Is it helping?"; start dreams fresh; delete a chat with one memory ticked. Every step can be reached by Tab, Shift+Tab, arrows, Enter, Space and Esc, and the daemon gets the same requests as by mouse.
- [A] On opening a page the focus is on its heading. Back and Esc return it to the row or button that opened it.
- [A] Esc on DP, NIGHTP and LRN goes one page back, as Paril decided for the Memory page too (issue #254, which replaces M5 KB4). In a field it does nothing and keeps the text. In a dialog it closes the dialog only. With an answer running in c2, Esc on these pages sends no `chat.cancel`.
- [A] Every dialog follows M5 T-M5-96: focus on Cancel, Enter presses only the focused button.
- [A] A permission card waits in c2 while DP is open: `y`, `a` and `n` answer nothing.
- Runs: [A]. Each view with its PR.

**T-D10b-07 What a screen reader gets**
- Verifies: RU2, D10b-A8
- [A] Each view is a region or dialog named by its heading, and headings go down by one level at a time. Each list is a list, and each button's name says what it acts on: "This is wrong" and "Remove" carry the title or the item's text, so no two buttons of a view have the same name.
- [A] Each state, outcome, mark and origin is in words in the row's text, not in a colour, icon or `title` alone. A mark comes before the title (M5 ES9).
- [A] A disabled button is `aria-disabled`, can be reached, and `aria-describedby` names its reason.
- [A] POLITE once: a page's heading once loaded, the result of each press, a run's start and end while DP is open. Not each step, and not the tokens. ASSERT: each error line.
- [A] The project's accessibility checks (issue #251: contrast pairs, labels, focus order) pass for each shot of [the list](#screenshots-for-paril).
- [R] One pass with Windows Narrator over NOTE, LRN of HOLDL, CARD and CDEL.
- Runs: [A] + [R]. Each view with its PR.

**T-D10b-08 Small windows, large text, themes**
- Verifies: RU4, RU2, D10b-A1
- [R] Each view at 720x480, 1280x800 and 2560x1440, at 100% and 200% text, and at 125%, 150% and 200% Windows scaling, in light, dark and high contrast.
- Expect: the page scrolls down only. Long words, titles and paths wrap. At 720x480 with 200% text each view's main button is on screen, or one Tab from where the focus lands: `CS1.on`, NOTE's first button, `DP5.now`, Accept once it is on (T-D10b-32), Undo, CDEL's Delete, BOX's Save, both buttons of FRESH.
- Expect in NOTE's case at that size: the message box and Stop stay on screen, and NOTE scrolls inside itself.
- Expect in high contrast: every border, focus ring, tick and mark still shows, and no text sits on a colour the theme didn't choose.
- [R] Cards use issue #249's three weights: a needs-you edge only where something waits for the user, and the accent on none of these views.
- Runs: [R]. Every PR.

## The message box (CP)

**T-D10b-09 What is a command, and what is text**
- Verifies: CP1, D10b-G5, D10b-A2
- [A] Rows, typed and sent with Enter in c2 (Q7):

  | Row | Typed | Result |
  |---|---|---|
  | a | `/remember Use tabs.` | `pending.add` |
  | b | `/remember` and `/remember` with spaces after it | `CP1.empty` above the box, nothing sent, the text stays |
  | c | `/rememberx Use tabs.`, `/remember: x` | `chat.send`, as text |
  | d | `/dream now`, also with spaces after it | T-D10b-13 |
  | e | `/dream`, `/dream now please`, `/dream  now`, `/dreams` | `chat.send`, as text |
  | f | `/Remember x`, `/DREAM NOW` | `chat.send`, as text |
  | g | ` /remember x`, a line break before it, `Please /remember x` | `chat.send`, as text |
  | h | `/help`, `/`, `/mnt/c/work` | `chat.send`, as text |

- Expect: each row sends exactly one request, or none in b. A sent text arrives byte for byte, slash included.
- Runs: [A]. PR1, d with PR3.

**T-D10b-10 The list of commands while typing**
- Verifies: CP1, RU2
- [A] Typing `/` into the empty box shows two rows, `CP1.remember` and `CP1.dreamNow`, each with one line. `/r` leaves the first, `/d` the second, `/x` and `/remember ` with its space none. A `/` anywhere but at the start shows nothing, nor does pasted text that starts with one.
- [A] The box keeps the focus. Down and Up mark a row (`aria-activedescendant`), and the row's text is announced. Enter or Tab on a marked row writes the command into the box and sends nothing. With no row marked, Enter sends what is typed (Q7).
- [A] Esc closes the list and keeps the text. With an answer running, that Esc sends no `chat.cancel`; the next one does.
- [A] During IME composition nothing opens and no key is taken.
- Runs: [A]. PR1, the row for `/dream now` PR3.

**T-D10b-11 `/remember` that works**
- Verifies: CP2, CP3, D10b-A2
- [A] Rows for the state of c2: (a) idle; (b) an answer is streaming; (c) a permission card waits; (d) a queued message waits; (e) a new chat with no message yet (Q8).
- Steps: type `/remember Use pnpm, not npm.` and press Enter. FR answers `{ item: { id: "w0000001", text: "Use pnpm, not npm." }, added: true }` and pushes the `remembered` event to A and W2X.
- Expect: one `pending.add { chatId, spans: [{ text: "/remember Use pnpm, not npm.", origin: "typed" }] }`, at once in every row. No `chat.send`, no `chat.queue`, no `chat.cancel`. The box is empty after the answer, and the focus stays in it.
- Expect: both windows show one line, `CP2.noted` with the item's text, as svapna's own row and not as the user's message. The same line is there after a reconnect and in a fresh `AppStore`, once. In b the stream goes on, in c the card still waits, in d the queued message is still queued. In e the chat is made first, as for a first message, and the line is its first row.
- [A] "See the list" (`CP2.see`) opens p1's memory page with WLIST open and the focus on that item.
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
  | `listFull` | a button that opens WLIST |
  | `onboardingChat` | |
  | `secretsUnavailable`, `dreamStateBusy` | Enter again sends it again |
  | `dreamStateUnavailable` | |
  | `empty`, `unknownChat`, `unknownProject`, an unknown reason, -32603 | one plain line, no raw name |

- Expect: the reason stands above the box, tied to it and in ASSERT. The text is still there with its spans, so a pasted part stays pasted. No line in the chat. The next key press leaves the reason; a sent message or an emptied box takes it away.
- [A] Disconnected: Enter sends nothing and the text stays.
- [A] Dreams off (`dreamsOff: true` in the answer), with SET-OFF and SET-ASK: the line has `CP2.dreamsOff` too. The same after a reload and in W2X. Once DCH brings SET-ON it reads without it (Q9).
- Runs: [A]. PR1.

**T-D10b-13 `/dream now`**
- Verifies: CP4, CP3, RU3, D10b-R4
- [A] Rows, `dream.now`'s answer: `{ started: true }`, then each refusal of D6 N3: `notAnswered`, `off`, `alreadyRunning`, `providerNotAgreed`, `purgeWaiting`, `memoryHeld`, `memoryUnavailable`, `capUsed`, `dreamStateUnavailable`; and -32603.
- Expect: one `dream.now {}` and no `chat.send`. DP opens with the focus on its heading. With `started` and with `alreadyRunning` the run is on top (T-D10b-41). With any other answer its words of T-D10b-42 are on top and announced. For the three about consent CARD leads the page, and nothing is switched on.
- [A] While a task runs in c2: it is sent at once, `started` comes, and DP shows that the run waits for the task.
- [A] A lost connection before the answer: DP opens, shows the banner, and doesn't send it a second time.
- [A] Back returns to c2 with the box empty and focused.
- Runs: [A]. PR3.

## The waiting list (WL)

**T-D10b-14 Where it is, and when**
- Verifies: WL1, WL3, D10b-G4, RU3
- [A] p1's memory page with three items: WLIST stands after the page's path and M5's hold line, before "Unsaved drafts" and the tree, open, with its heading `WL1.title` and the count. With no item it is closed and reads `WL1.empty`.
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
  | `waiting` | true | `WL2.waiting` | none | Remove |
  | `waiting` | false, `notLookedAt`, 8 days old | `WL2.waiting` | `WL2.hidden.notLookedAt` | Remove |
  | `waiting` | false, `noRoom` | `WL2.waiting` | `WL2.hidden.noRoom` | Remove |
  | `lookedAt` | true | `WL2.lookedAt` | none | Remove |
  | `beingChecked` | true | `WL2.beingChecked` | none | This is wrong |
  | `needsYou` | false, `needsYou` | `WL2.needsYou` | `WL2.hidden.needsYou` | See it |
  | an unknown state | true | `WL2.other` | none | Remove |

- Expect: one button in each row and no other. The text is the item's, whole, and first. The state and the mark are words.
- [A] Dreams off: `WL2.waiting` doesn't promise tonight; it reads `WL2.waitingOff`.
- [A] "This is wrong" opens LRN of the item's `learning`, not a dialog (T-D10b-33). "See it" opens LRN with Accept (T-D10b-31). Neither sends `pending.drop` or `dream.reject` (Q2).
- Runs: [A]. PR1, the two links with PR2.

**T-D10b-16 Remove, and changes from elsewhere**
- Verifies: WL2, D10b-A9, RU2
- [A] Remove on the second of three: one `pending.drop { itemId }`, no dialog. The row goes at the answer, focus goes to the third row's button, POLITE says `WL2.removed`. Removing the last one closes WLIST and puts the focus on its heading.
- [A] `dreamStateBusy`: the row stays with the reason beside it. A second press sends a second request.
- [A] W2X removes an item: PCH, one `pending.list`, the row goes here too. An item turns from `lookedAt` to `beingChecked` in the moment before the press: the press on the old Remove sends `pending.drop`, since that is what the button said, and the row then shows what is true.
- [A] PCH for p2 while p1's page is open sends nothing.
- Runs: [A]. PR1.

## The preferences box (PB)

**T-D10b-17 The box, saved**
- Verifies: PB1, RU2
- [A] BOX is in the project setup and in the project's settings, with `PB1.title`, `PB1.help` and one Save. Both load `project.preferences { projectId }` and show the same text.
- [A] Type three lines, Save: one `project.setPreferences` with the spans as typed, line breaks included. FR answers `added` with three ids: `PB1.saved` in POLITE, focus stays, Save is off until the next change. Saving isn't part of the settings page's own Save, and starts no onboarding run.
- [A] Paste a fourth line and save. FR answers `skipped: [{ line: 4, why: "pasted" }]`: the line stays in the box and is marked `PB1.pasted`, before the save too. Reloaded, it is still marked. Typed out again and saved, the mark is gone.
- [A] A line that starts with `>` is marked the same way. An empty line isn't.
- [A] `dreamsOff: true`: `CP2.dreamsOff` shows under the box, in both.
- [A] Clearing the box and saving sends empty spans, without a dialog.
- Runs: [A]. PR1.

**T-D10b-18 The box, refused**
- Verifies: PB2, RU1
- [A] Five typed lines. FR refuses with `line: 3` and in turn `tooLong`, `badText`, `secret` with `name`, `listFull`; then without a line `dreamStateBusy`, `secretsUnavailable`, -32603.
- Expect: all five lines are as typed, in their places, with caret and spans. `PB2.<reason>` stands beside line 3, names the line in its text and is tied to the box (`aria-invalid`, `aria-describedby`). Without a line it stands at Save. ASSERT says it once. No value of a secret is shown outside the box.
- [A] Line 3 is changed: its reason goes. Save sends the whole box again. A line added above moves the reason with its line.
- Runs: [A]. PR1.

**T-D10b-19 The box, while things move**
- Verifies: PB1, RU3, D10b-A9
- [A] Unsaved text, then W2X saves its own box, PCH: the text stays, and `PB1.changedElsewhere` shows with a button that loads the stored one. With no unsaved text the new content shows by itself.
- [A] Unsaved text, leave the page, come back: the text is there, as an O9 draft. The app is closed and opened: it is gone.
- [A] `dreamStateUnavailable` on load: `PB.unreadable`, no field and no Save, so the file can't be written over (D9 M5).
- [A] Disconnected during a save: the text stays, and after the reconnect the box is read again. If it equals the text, it counts as saved. Nothing is sent twice.
- Runs: [A]. PR1.

## Consent and settings (CS)

**T-D10b-20 The card, its two buttons and its tick**
- Verifies: CS1, D10b-G3, D10b-R1, MN2, MN3, D10b-A10
- [A] Where, with SET-ASK:

  | Place | CARD |
  |---|---|
  | the new-chat view, empty | there |
  | the same, once the user has typed | stays, focus and text untouched |
  | c1, a chat with no task yet; c2; c2 with an answer running | not there |
  | an onboarding chat, project settings, Memory pages | not there |
  | DP | leads the page |

- [A] It is a step of setup: `enabled: null` with `ask: false`, since no key is saved: not in the new-chat view, and still first on DP. Once the key is saved and `ask` is true, it stands in the new-chat view, without a chat or a task before it.
- [A] Nobody has to answer first: with CARD there, a message is typed and sent, and c1 starts. CARD isn't over it. The next empty new-chat view has CARD again, and so it is after ten chats, after OPEN-APP and 60 days later.
- [A] `ask` turns true (DCH, since the key was saved here or in W2X, Q38) while c2 is open: nothing appears there. It turns true in the new-chat view: CARD appears and takes no focus.
- [A] CARD has `CS1.on`, `CS1.no` and one tick, `CS1.keepAwake`, which is off while `keepAwake` is false. No third button, no Close and no "Not now". A press on the tick or its words sets it and sends nothing.
- [A] Each button, on the card in the new-chat view:

  | Button | Tick | Request | Then |
  |---|---|---|---|
  | `CS1.on` | off | one `dream.consent { enabled: true, providers: ["gemini"], keepAwake: false }`, the names the card showed | CARD goes, `CS1.isOn` in POLITE, focus in the message box |
  | `CS1.on` | set | the same with `keepAwake: true` | the same |
  | `CS1.no` | off | one `dream.consent` with `enabled: false` and `keepAwake: false` | CARD goes, and doesn't come back by itself |
  | `CS1.no` | set | the same with `keepAwake: true` | the same |

- [A] Esc on CARD answers nothing: it stays. Closing the app with the card open sends nothing.
- [A] The config can't be written: CARD stays with `CS1.failed` in it, the tick as the user set it. Nothing on screen says that dreams are on. The next press sends it again.
- [A] A double click sends one request. The answer comes from W2X first: CARD goes here too.
- [A] On DP: with SET-ASK the card has `CS1.on` and `CS1.no`; with SET-OFF and SET-OTHER it has `CS1.on` only (Q10). The tick is there in all three.
- [A] The card comes back later, with SET-OFF and SET-OTHER and a stored `keepAwake: true`: the tick is set, since the user set it before (Q36). `CS1.on` sends true as it stands, and false once the user has taken the tick away. With a stored false it is off.
- Runs: [A]. PR2, DP's rows PR3.

**T-D10b-21 What the card says, and for whom [P1]**
- Verifies: CS2, CS1, D10b-R1, RU5
- [A] With SET-ASK these keys are all on the card, in view without a press or a link: `CS2.sends` with the provider's name, `CS2.when`, `CS2.key`, `CS2.cost`, `CS2.limit` with 150,000, `CS2.windows`, `CS2.typedOnly`. Then come the tick with `CS1.keepAwake`, and the buttons.
- [A] `CS2.oldChats` is there when the user has a chat already, and not on a fresh install without one (Q33).
- [R] `CS2.when` says both times: at night, or in quiet moments and while svapna is open by day **[D6-P6]**. No sentence says that svapna keeps the PC awake, but the tick's own.
- [A] Another limit in `dream.settings`: the card shows that one.
- [A] SET-OTHER: `CS2.otherProvider` leads, naming `other` as new and `gemini` as agreed, and `CS1.on` sends both names. The models change while the card is open (DCH, `providers: ["third"]`): the card is drawn anew and says `CS2.changed`. A press before that sends the names that were on screen, and the card is back at once for the new one.
- [A] A provider's name is hostile: shown escaped on the card, and sent as it came.
- [R] Paril reads the card against D10a CO2's points. At 720x480 with 200% text the card scrolls, and no point is cut off.
- Runs: [A] + [R]. PR2.

**T-D10b-22 No way round the card**
- Verifies: D10b-A10, CS1, D10b-R1, CS3
- [A] With each of SET-ASK, SET-OFF and SET-OTHER, press everything that can be pressed, in every view, `CS1.on` aside: every button, link, switch, tick and menu row, keeping the PC awake and FRESH included, `/dream now`, `/remember` and its "See the list", "Dream now", BOX's Save, the limit's field with 0 and 5,000,000. A crawler walks the pages and presses each control once, so a control added later is covered.
- Expect: no `dream.consent` with `enabled: true`, and no `dream.setSettings` that holds `enabled` with any value but false. Every control whose words offer to turn dreams on puts CARD on screen with the focus on its heading.
- Runs: [A]. PR2 and PR3.

**T-D10b-23 The three settings**
- Verifies: CS3, D10b-P2, RU3
- [A] At the foot of DP and nowhere else: whether dreams are on with `CS3.off`, the nightly limit, and keeping the PC awake. No other control is there, and the app has no settings page for them. The models show as text with `CS3.modelsInFile`.
- [A] `CS3.off` sends one `dream.setSettings { enabled: false }`, without a dialog. Then CARD leads the page, the foot has `CS3.on`, and `CS3.on` only shows CARD. A run that works at that moment stops by itself (T-D10b-41 shows it), and nothing is sent but the setting.
- [A] The limit: 150,000 shown with separators. Rows: 0 (saved, with `CS3.zero`: no model call), 5,000,000 (saved), 5,000,001, -1, 1.5, empty, letters (`CS3.badLimit` at the field, not sent). FR's `badSetting` shows the same line. It is saved with its own button and never while typing.
- [A] `CS3.keepAwake` shows `keepAwake` of `dream.settings`, off in SET-ON. On sends one `dream.setSettings { keepAwake: true }`, off the same with false, without a dialog. It works with SET-OFF and SET-ASK too, and dreams stay as they were. After it, the words for `input` and `idle` follow (T-D10b-42).
- [A] A higher limit is saved: `CS3.fromNextNight` says that it counts from the next night (Q5). It shows for a raised limit only.
- [A] The cost: with the default model `CS3.cost` shows, a fixed sentence with its date. With any other model there is no amount of money, only `usualTokens` and `CS3.priceUnknown` (Q27). The same on CARD.
- [A] The config can't be written: the old values are back, with the error beside them.
- Runs: [A]. PR3.

**T-D10b-54 A story: from the key to the first note**
- Verifies: CS1, CS2, CS3, NT1, DP5, D10b-G3, D10b-A10
- [A] One window, one stateful FR, no reload:
  1. 25 Dec, 18:00. A new home without a key. No CARD.
  2. The key is saved. The empty new-chat view has CARD, with the tick off and without `CS2.oldChats`.
  3. The user types a message and sends it. The chat starts, and CARD is not in it.
  4. 19:00. A new chat: CARD is there again, now with `CS2.oldChats` (Q33). The user sets the tick and presses `CS1.on`: one `dream.consent` with `enabled: true`, `["gemini"]` and `keepAwake: true`. CARD is gone from here and from DP.
  5. DP has `DP5.what`, and at its foot dreams on, 150,000 and keeping awake on.
  6. The first night's run ends at 22:40. DP lists it at once. No NOTE and no number.
  7. 26 Dec, 05:00, DCH: NOTE is there. CARD never came back.
- Expect: at each step no other write than the one it names. Focus moves only by the user's own press.
- Runs: [A]. PR3.

## The morning note (NT)

**T-D10b-24 When it appears**
- Verifies: NT1, D10b-G2, D10b-A3
- [A] An unseen N3 is there unless a row says otherwise:

  | Row | What happens | NOTE |
  |---|---|---|
  | a | OPEN-APP, on the start screen and with c2 open | there |
  | b | the window was BACK all night; FRONT at 08:00 | there |
  | c | the window was open and in front all night, the PC was locked; the run ends at 22:40 (DCH) | not there at 22:40 or at 04:59; there at 05:00 (DCH), without a click (Q12) |
  | d | the same window, with a half-typed message in the box | there from 05:00; text, caret and focus untouched |
  | d2 | the PC slept at 05:00, and DCH comes on waking at 07:30 | there at 07:30 |
  | d4 | the run's commit was at 02:00, and a restart finished it at 08:00 (DCH); `from` is 05:00 | there at 08:00 |
  | d3 | FRONT at 23:30 on 25 Dec, and at 04:59 on 26 Dec | not there: `from` is still to come |
  | e | FRONT with no unseen note, or none at all | not there |
  | f | N3 is closed in W2X, then FRONT here | not there |
  | g | N3 is still on screen on 27 Dec at 05:00, when NIGHT(4)'s note may be shown | one card, the new night first; until 05:00 only N3 |
  | h | FRONT three times in a row | there once, and announced once |
  | i | `dream.notes` fails | not there, no error in the chat; the next FRONT asks again |
  | j | dreams were switched off after that night | there, at 05:00 too (DCH) |
  | k | a memory page or DP is open | not over it; there on return to the chat |
  | l | an onboarding chat is open, which has no message box (O9) | not there |

- Expect: `dream.notes` is asked at OPEN-APP, at FRONT and at DCH, and by no timer. A note whose `from` is still to come is never drawn on NOTE nor announced. Dates on the card are the nights' own.
- Runs: [A]. PR2.

**T-D10b-25 It never gets in the way**
- Verifies: NT1, MN2, D10b-G2, RU2
- [A] NOTE stands on the start screen, and with a chat open it stands above the message box, in the page's flow and not over the chat's text. It isn't a dialog and has no backdrop.
- [A] When it appears the focus stays. Typing goes on in the box, Enter sends the message, Esc stops a running answer and leaves NOTE there, and Shift+Tab still changes the mode.
- [A] From the box, Tab alone reaches NOTE's first line, past the box's own controls. Tab goes on through its lines and foot and then to the rest of the page.
- [A] POLITE says `NT1.announce` once, a short line with the counts and not the whole note.
- [A] Close: one `dream.noteSeen { run }` with the newest night shown, never with one whose `from` is still to come, NOTE goes, and the focus is in the message box. On a failure it stays closed in this window and is back at the next OPEN-APP. "See all" sends the same one request and opens DP (Q14). Back from there: NOTE is gone. If the request fails, DP opens all the same. No other button of NOTE marks it seen.
- Runs: [A]. PR2, "See all" PR3.

**T-D10b-26 One card at a time, in order**
- Verifies: NT1, CS1, D10b-A3
- [A] Rows, with N3 unseen. NOTE waits while a card is there (Q11):

  | View | Also waiting | On screen |
  |---|---|---|
  | c2 | a permission card | the permission card only; `y` answers it; then NOTE |
  | c2 | a permission card comes while NOTE is there, focus in NOTE | the permission card; NOTE steps aside unseen, focus goes where P2.6 puts it, and NOTE is back after the answer |
  | new chat | SET-OTHER | CARD only; after either of its buttons NOTE |
  | c2 | SET-OTHER | NOTE; CARD is never in a chat |
  | c2 | M5's hold line SN-5 | both: SN-5 is one line, not a card |

- Expect: nothing is sent by stepping aside. `y`, `a` and `n` never act on NOTE.
- Runs: [A]. PR2.

**T-D10b-27 The eleven kinds: words, button, end**
- Verifies: NT2, D10b-R2, D10b-R3, D10b-A3
- [A] One night for each row, with one `needsYou` entry in its note, and the same in the list but for `merge` (Q15, Q16):

  | Kind | `ids` | Words | Button opens | It is off the list when FR's `needsYou` drops it after |
  |---|---|---|---|---|
  | `accept` | HOLD | `NT2.accept` | LRN of HOLD | accept; reject; 30 days |
  | `rootFull` | WAIT | `NT2.rootFull` | the memory list of WAIT's scope | the user groups entries |
  | `titleTaken` | WAIT, then the one with the title | `NT2.titleTaken` | the page of the second one, which is live | one is renamed |
  | `notWorking` | TESTS | `NT2.notWorking` | M5's edit form of TESTS | saved with another text; deleted |
  | `missed` | TESTS | `NT2.missed` | the same, focus on the hint's field | the same |
  | `belowLine` | OWN, and a pinned one | `NT2.belowLine` | that memory's page | used; unpinned; deleted |
  | `codeGone` | OWN | `NT2.codeGone` | the same | its file is found again; reworded; deleted |
  | `conflict` | NEW, TESTS | `NT2.conflict` with both titles | both texts whole, one after the other, each with a link to its page | one is changed or deleted |
  | `merge` | the user memory, then the two copies | `NT2.merge` | LRN of the user memory, with the two copies listed below, each with Delete (M5 DR2) | it is never on the list: T-D10b-52 |
  | `secret` | L1; and WAIT, on the bench | `NT2.secret`, without a title | L1's page; LRN of WAIT | the text is gone |
  | `unchecked` | a file on the bench that no dream may check | `NT2.unchecked` | that memory's page | restored; reworded; deleted (Q39) |

- Expect in each row: one line, one button, the title in quotation marks in its own element (M5 ES9, Q24). The button sends no write. After the end DCH comes and the line is gone from NOTE, from DP and from DREAMS' number, with no new night. For `merge` the line goes when the note is seen.
- [A] "Open memory" for `codeGone` with PTR, which is stale in `bench/`, and for `unchecked`: M5's page of that memory opens with its whole text and the ways to edit, restore and delete it, and not an error or the list (D10a SM6). Saving an edit, a restore or a delete there takes the line away after DCH. A memory that is still being checked never opens there, but as LRN.
- [A] A title that is null: the line reads `NT2.<kind>` with `NT2.untitled` in its place, never an empty pair of marks. An unknown kind reads `NT2.other` and opens DP.
- [A] After the button's page is left with Back, the focus is on the next line of NOTE, or on "See all" after the last.
- Runs: [A]. PR2, DP and DREAMS PR3.

**T-D10b-28 Order, six lines and the foot**
- Verifies: NT2, NT6, NT1, D10b-A3
- [A] N3 gives five lines, in this order: `accept` HOLD; learned NEW; being checked WAIT with 3 active days and no date; gone FADE; gone PTR. HOLD isn't a second time under "being checked" (Q13).
- [A] With one more gone: six lines and "See all" without a number. With two more: six lines, and `NT2.more` with 1. What needs the user is never what is cut, unless there are more than six of it.
- [A] The foot holds, in this order, `NT4.undo`, `NT2.seeAll` and Close, and as the last line in small text the tokens. None of them counts as one of the six.
- [A] The tokens: `NT6.tokens` with 41,000 in and 9,000 out. Two models: one line for each. `standard: 0`: no more words. `standard: 2`: `NT6.standard`. No amount of money. A night without a cost: no line.
- [A] The words of each `why`, each on its own line, from `NT2.gone.<why>` and `NT2.notDone.<why>`: `faded`, `stale`, `hidden`, `reworded`, `contradicted`, `expired`, `refused`, `rejectedBefore`, and D9's `pendingLeft` words; `budget`, `partSkipped`, `memoryHeld`, `memoryUnavailable`, `memoryRefused`, `failedCheck`, `skepticFallback`, `quotaExhausted`, `authFailed`, `modelNotFound`. An unknown one reads the group's `other`.
- Runs: [A]. PR2, "See all" PR3.

**T-D10b-29 Five nights at once, and what is already settled**
- Verifies: NT1, NT2, D10b-A3
- [A] Notes of NIGHT(-1) to NIGHT(3), none seen: one card, what needs the user first over all nights, then newest first, six lines in all, `NT2.more` with the rest. Each line of an older night has its day. Close sends `dream.noteSeen` once, with NIGHT(3).
- [A] A line `accept` of NIGHT(1) that the user settled since, so that `needsYou` lacks it: not on the card.
- [A] A note with only "learned", while an `accept` of a night seen long ago still waits: the card has no line for it. DREAMS' number and DP have it (Q13).
- [A] NEW was deleted since, so FR sends `gone: true` and no title: the card leaves its line out, since it is no longer true, and NIGHTP keeps it, without a button (Q32). The line for FADE under "gone" stays on both. A title of null reads `NT2.untitled`.
- Runs: [A]. PR2.

**T-D10b-30 No words of a model in the note**
- Verifies: MN1, NT2, NT6
- [P] 200 random `dream.notes` answers, in which every title holds a `TITLE-` marker, and FR's `dream.run` holds `MODEL-` markers in arguments, reasons and texts.
- Expect: no `MODEL-` marker is in NOTE, in its accessible names or in an announcement. A `TITLE-` marker stands only inside a title's own quoted element (Q24). All other text of NOTE is in WORDS, or a number or a date.
- [A] NOTE sends no `dream.run`, `dream.items` or `memory.node`, so it can't have such a text.
- Runs: [P] + [A]. PR2.

**T-D10b-31 See it, then Accept**
- Verifies: NT3, D10b-R3, RU2
- [A] LRN of HOLD, from NOTE, from WLIST and from DP. From top to bottom: title, kind, scope; the whole text, summary and hint; each source with its words; why it waits (`NT3.why`), when it starts (`NT3.starts`, with 5 active days and no date), when it expires (`NT3.expires`, 24 Jan 2027), and `NT3.allowRules`, that an earlier "Always allow" lets the agent do it without asking; then Accept, and beside it "This is wrong". No other view has Accept, NOTE and WLIST included.
- [A] Accept: one `dream.accept { id: "psh00001", base: C1 }`, the commit its text was read at (Q29). Then `NT3.accepted` says that it starts with a later night, and not that it is on now. Accept is gone, "This is wrong" stays, focus is on `NT3.accepted`, POLITE says it. NOTE's line is gone.
- [A] Accepted in W2X while this page is open: the same view after DCH, and no request from here.
- [A] Refusals: `notWaiting` and `unknownLearning` (it expired, or was rejected elsewhere): the page is read again and says what is true now. `dreamStateBusy`: the line at the button, and a new press sends it again. The window stood open for 31 days and Accept is pressed: `notWaiting`, the same way.
- [A] A learning that isn't `held` never has Accept.
- Runs: [A]. PR2.

**T-D10b-32 Accept waits until all of it was on screen**
- Verifies: NT3, D10b-A4, MN4, D10b-R3
- Setup: LRN of HOLDL. "All parts" are the title, the summary, the hint, the end of the text, the end of each of the 20 sources, and the lines beside Accept.
- [A] At first Accept is INERT with `NT3.readFirst` as its reason (Q17). Rows, each on a fresh page:

  | Row | What is tried | `dream.accept` |
  |---|---|---|
  | a | a click, Enter and Space on Accept, before any SEE | none |
  | b | Tab from the heading: focus reaches Accept; Enter | none; the reason is read out |
  | c | SEE of all parts but one, for each of them in turn; click and Enter | none |
  | d | SEE of the text's start only, the text being longer than the window | none |
  | e | SEE of all parts, in any order | Accept turns on, POLITE says so once, focus stays; one press sends one |
  | f | e, then DCH adds a source or changes the text, or the press is answered `staleBase` | off again until the new part was on screen |
  | g | e, then the page is left and opened again | off again |
  | h | a wide window in which all is on screen at once | on, without scrolling |

- [A] The parts are cut nowhere: no "show more" on this page, and nothing is folded.
- [R] By hand at 720x480 with 200% text, with the mouse, with Tab, Space and Page Down, and with Narrator reading line by line: Accept turns on only after the last source was read, and it can be reached in each of the three ways.
- Runs: [A] + [R]. PR2.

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

- Expect: the dialog has M5 DR2's build: the links that go, the memories under it with "Keep them" chosen at first, Cancel first and focused. Its heading is `NT5.title` and its first line `MP2.means`, not M5's DR-1 and DR-2, which are about deleting (Q18). It names the title. No tick or choice is made for the user but "Keep them".
- [A] After it: `NT5.done` in POLITE, LRN shows it as rejected, with "Take back", NOTE's line is gone, focus is on the page's heading.
- [A] `wouldOrphan { count: 3 }`: the preview is read again, the dialog says so, the choice is back at "Keep them", and nothing is sent until the next press. `held`, `dreamStateBusy`, `busy`, -32603: the line in the dialog, which stays. `unknownLearning`: the dialog closes, and the page says that it is gone. `staleBase`: T-D10b-53.
- [A] `madeFrom` names two project memories: the page lists both under `NT5.madeFrom`, each with its own way to its text. Neither is ticked or rejected (Q19).
- [A] An index a dream made and the user's own memory have no such button.
- Runs: [A]. PR2.

**T-D10b-34 Undo this night**
- Verifies: NT4, D10b-A5, RU2
- [A] NOTE's foot and NIGHTP(NIGHT(3)) have `NT4.undo` with 25 Dec. `dream.undoPreview` gives N3's run. With `{ none }` for `notNewest`, `tooOld`, `nothingToUndo` or `alreadyUndone` the button isn't there, and no other night's page ever has one.
- [A] Rows for the preview: (a) all three lists full; (b) to (d) one of them empty; (e) only "stays"; (f) 60 rows in each; (g) a `stays` row for each `why`: `touched`, `moved`, `hidden`, `gone`, `titleTaken`, `secret` with a null title, `codeRefGone`, `evidenceGone`.
- Expect: the dialog has `NT4.goes`, `NT4.back` and `NT4.stays` with every title, an empty list left out, and each `stays` row with `NT4.why.<why>`. `NT4.counts` says that what svapna learned that night counts as wrong; it is there whenever `goes` isn't empty. Cancel is first and focused. Before the press nothing but the preview was asked.
- [A] Undo: one `dream.undo { run, base }` with the preview's two values. Then `NT4.done` in POLITE, the button is gone in both places, the night's rows show what is true now, and the focus is on the heading or, on NOTE, on the next line.
- [A] In (e) Undo is off, with `NT4.nothing` as the reason.
- Runs: [A]. PR2, NIGHTP with PR3.

**T-D10b-35 Undo, when time or memory has moved on**
- Verifies: NT4, D10b-A5
- [A] Rows:

  | Row | What happens | Result |
  |---|---|---|
  | a | the note is of NIGHT(3) and first seen on 1 Jan, day 7 | the button is there with 25 Dec, so nobody takes it for last night |
  | b | the dialog stands open over midnight into day 8, then Undo | `tooOld`: the dialog closes, `NT4.tooOld`, the button goes |
  | c | a new night is committed while the dialog is open, then Undo | `notNewest`: `NT4.notNewest`; no other night is undone |
  | d | memory moved | `staleBase`: the preview is read again and drawn, `NT4.changed` shows, nothing is sent until a new press |
  | e | undone in W2X | `alreadyUndone`: closes, says so |
  | f | `held`, `dreamStateBusy`, -32603 | the line inside the dialog, which stays |
  | g | the connection drops after the press | after the reconnect the preview is read; the request isn't repeated |
  | h | NOTE shows NIGHT(3) and NIGHT(2), and the night that can be undone is NIGHT(2), since NIGHT(3) only added evidence | the button has 24 Dec (Q26) |

- Runs: [A]. PR2.

**T-D10b-36 The sidebar's number, and no Windows notification**
- Verifies: NT7, DP1, D10b-G1
- [A] DREAMS is one button right under "Memory", with `NT7.entry`. With three in `needsYou` it shows `NT7.needsYou` with 3, in words and in its accessible name. With none it has no number. There is never a dot.
- [A] The number follows DCH in A and W2X, stays after NOTE is closed, and doesn't count what was learned. An entry with `later: true` isn't counted: with three in `needsYou`, one of them `later`, it shows 2, and 3 after the DCH of 05:00. With only `later` ones there is no number. It isn't on "Memory", whose badge is M5's.
- [A] A night ends, the note comes, a run fails: no Windows notification, no sound, no flash of the taskbar. FR sees no such command.
- Runs: [A]. PR3; the last row PR2 too.

**T-D10b-56 A dream that worked by day asks the next day [D6-P6]**
- Verifies: NT1, NT7, DP1, D10b-A3
- [A] One window and W2X on one stateful FR. SET-ON, no unseen note:
  1. 26 Dec, 10:50. A dream works while the user types in c2. It ends at 11:00 (DCH), with a `needsYou` entry `accept` for HOLD and `from` 27 Dec 05:00.
  2. For the rest of the day, FRONT every hour, OPEN-APP at 15:00, a new chat at 16:00: no NOTE, nothing announced, no number on DREAMS, in both windows.
  3. 17:00. The user opens DP: the new night is on top, and "What needs you" has HOLD with its button, whole and at once. Back: still no NOTE and no number. Nothing was marked as seen.
  4. 27 Dec, 05:00 (DCH): NOTE is there, and DREAMS has 1.
- [A] The same, but the user accepts HOLD from DP at 17:00. On 27 Dec NOTE has no line for it, and DREAMS has no number.
- Expect: the app sends no write but the Accept.
- Runs: [A]. PR3; steps 1, 2 and 4 without DREAMS PR2.

## The Dreams page (DP)

**T-D10b-37 The page from top to bottom, and the nights**
- Verifies: DP1, D10b-G1, CS1, D10b-R2
- [A] From DREAMS, with SET-OTHER and a run paused. In order: CARD, what needs you, what is on now, the nights, "Is it helping?" (T-D10b-43), the settings. With SET-ON and nothing waiting the first two are absent, and no empty heading is left.
- [A] "What needs you" is whole: ten entries, one of each kind but `merge`, with T-D10b-27's words and buttons, and not cut at six. It has those of old, seen nights, and those with `later: true`: the page hides nothing.
- [A] The nights are those of `dream.runs`, newest first, each with its date and one line:

  | The run | Its line |
  |---|---|
  | `applied`, `counts` 1, 2, 1, 2 | `DP1.counts`, parts of 0 left out |
  | `applied`, `note: false` | `DP1.nothing` |
  | `empty` | `DP1.noChats` |
  | `cancelled` | `DP1.dropped` |
  | `stopped: true` | the above with `DP1.stopped` |

- [A] Two runs on one day, one by `/dream now`: two rows, told apart by their time.
- [A] A row opens NIGHTP as a page of its own. Back and Esc return to the row, scroll as it was. DP itself: Back and Esc return to c2.
- [A] `left: 30`: more nights are asked with `before`, and none is there twice.
- Runs: [A]. PR3.

**T-D10b-38 One night**
- Verifies: DP2, MN1
- [A] NIGHTP(NIGHT(3)): the date, the note in full with all lines and both cost numbers, `NT4.undo`, then a row for each learning: outcome in words, title, kind, scope, number of sources. FULLNIGHT gives NEW, WAIT, HOLD, FADE and PTR.
- [A] Each `outcome`: went live, on the bench, waits for the user, not yet, rejected by the debate, dropped, deleted, hidden. When `now` says something else, the row says both: "went live" that night, "rejected" since.
- [A] A claim, a title and a summary are the only words of a model in a row, in quotation marks and with `DP3.byModel` once above the list.
- [A] A night without a note shows `DP2.nothing` and its rows, if any. A night with `trimmed: true` shows its note and `DP2.trimmed`, and no rows that open into nothing.
- [A] A run that was open when the page was drawn ends: T-D10b-05 holds.
- Runs: [A]. PR3.

**T-D10b-39 One learning, and why**
- Verifies: DP3, RU1, D10b-A6, MN1
- [A] LRN of NEW has: its text; each source with its day, its words and its origin; what spoke for it; what spoke against it; the reason of the outcome. Origins:

  | `origin` | Label |
  |---|---|
  | `userTyped` | `DP3.typed` |
  | `userReply` | `DP3.answered`, with the agent's question above the answer, marked as the agent's |
  | `userPasted` | `DP3.pasted` |
  | `repo` | `DP3.repo` |
  | `harnessFact` | `DP3.svapnaSaw` (Q20) |
  | anything else | `DP3.otherSource`, never "You typed" |

- [A] Both arguments stand under `DP3.byModel`, each with it, not once for two. They come after svapna's own lines and never look like one. The question of a reply isn't in the user's block.
- [A] `reason` is one of D5's twelve codes, `failedCheck` or unknown: `DP3.reason.<code>`, and for an unknown one `DP3.reason.other`.
- [A] No arguments, since it was never debated, its trace was trimmed or its chat was deleted: one line, `DP3.noArguments`, and no empty heading (Q21). A source whose chat was deleted isn't there, and nothing says what it said.
- [A] LRN of HX: T-D10b-04 holds here with 20 such sources.
- [A] A source's day is local. Its chat, if it is still there, is a link by its title; the words themselves aren't.
- Runs: [A]. PR2.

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
- Runs: [A]. PR2.

**T-D10b-41 The run now, and Stop**
- Verifies: DP4, RU3, RU2
- [A] DST in turn: `running` with each of D6's steps, `paused` with each `why`, `waiting` with each `why`, `idle`.

  | Status | Shows | Stop |
  |---|---|---|
  | `running { step }` | `DP4.step.<step>`, tokens used of the limit | there |
  | `paused { why }` | `DP4.paused`, the words of `why` (T-D10b-42), the tokens | there |
  | `waiting { why }` | the words of `why` | there: it calls off tonight's run (D10a SM1) |
  | `idle` | why none runs (T-D10b-42) | not there |

- Expect: an unknown step reads `DP4.step.other`. The tokens are text beside any bar. A step's change is not announced.
- [A] Stop: one `dream.stop {}`, no dialog, `DP4.stopping` until the next DST, then `DP4.stopped`: what was found is kept, and "Dream now" starts again. Dreams stay on: the settings are unchanged and CARD doesn't show.
- [A] Stop in the moment the run ends: `{}`, and the page shows the end. Stop from W2X: the same here after DST.
- [A] Tokens over the limit, by one count that was off (D6 B4): shown as they are.
- Runs: [A]. PR3.

**T-D10b-42 Why no dream runs, and the way out**
- Verifies: RU3, DP4, D10b-R4, D10b-A1
- [A] Each row twice where it can: as `dream.status` with the page open, and as the answer to "Dream now".

  | Answer | Words | Way out, and what its press does |
  |---|---|---|
  | `input` | `RU3.input`; with `keepAwake: false` also `RU3.input.byDay` **[D6-P6]** | "Dream now": `dream.now` |
  | `task` | `RU3.task` | opens the chat whose task runs; with several, the newest |
  | `battery` | `RU3.battery` | "Dream now" |
  | `memoryHeld`, and `memory` while M5's status is `held` | `RU3.memoryHeld` | the Memory page with M5's card |
  | `memoryUnavailable`, and `memory` while it is `unavailable` (Q4) | `RU3.memoryUnavailable` | the Memory page with M5's reason |
  | `retry` | `RU3.retry` with the local time of `next`; without it, no time and no "at" | "Dream now" |
  | `notAnswered`, `off`, and `idle` with SET-ASK or SET-OFF | `RU3.off` | CARD, on the page, focus on its heading |
  | `provider`, `providerNotAgreed` | `RU3.provider`, with the names in `providers` that aren't in `agreed` | CARD |
  | `purge`, `purgeWaiting` | `RU3.purge` | none, and the words say that it goes on by itself |
  | `capUsed` | `RU3.capUsed` | the limit's field, focused, with `CS3.fromNextNight` (Q5) |
  | `alreadyRunning` | `RU3.alreadyRunning` | the run on top |
  | `dreamStateUnavailable`, `damaged` or `newerFormat` | `RU3.dreamStateUnavailable` | "Start dreams fresh", which opens FRESH (T-D10b-55), and the log button |
  | `dreamStateUnavailable`, `guardFailed` | `RU3.dreamStateUnavailable` with the folder's path | the log button only |
  | `idle` with SET-ON | `RU3.idle` (Q4, Q31): before 22:00, after the night's run, and after Stop; with `keepAwake: false` also `RU3.idle.byDay` **[D6-P6]** | "Dream now" |
  | an unknown one | `RU3.other` | "Dream now" |

- Expect: the words and the way out are there together, in text, and one at a time. "Dream now" that answers another row puts that row's words in place. When the cause ends (DST), the words go by themselves.
- [A] `keepAwake` changes while the page is open (DCH): the words of `input` and `idle` gain or lose their second part. No other row changes with it.
- [A] The page is left open from 21:00 to 09:00: it goes from `idle` through `waiting`, `running` and back to `idle`, and the new night is on top of the list. No timer asked for it.
- Runs: [A]. PR3.

**T-D10b-43 "Is it helping?"**
- Verifies: DP6, DP1, RU2, RU5, D10b-A11
- [A] HELPS stands after the nights and before the settings, closed. DP sends no `dream.report` until it is opened; then one `dream.report {}`. Closed and opened again it is asked again.
- [A] REP: `DP6.sentence` says that 3 dreams could be compared and that such numbers also move by chance. Then a table with three rows, newest first, each with the day, the project's name and both rates before and after. NIGHT(-20) reads 80% (24 of 30), then 55% (11 of 20). Below it `DP6.cutAndFilling` with 4 and 1, and `DP6.drops` with 1 of 6 beside 1 of 5.
- [A] Rows:

  | Row | `dream.report` | HELPS |
  |---|---|---|
  | a | no dream yet: all empty, `drops` null | `DP6.none`, no table and no empty heading |
  | b | dreams, but no window is full: `filling: 2` | the sentence with 0, no table, the line with 2, `DP6.tooFew` for the drops |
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
- Runs: [A] + [R]. PR3.

**T-D10b-44 Before the first night**
- Verifies: DP5, RU3, D10b-A1
- [A] `dream.runs` is empty, SET-ON: `DP5.what` in three lines and "Dream now" (`DP5.now`). A press sends `dream.now`, and T-D10b-42 holds for the answer. No heading for nights or for what needs you.
- [A] The same with SET-ASK and SET-OFF: CARD leads, the three lines are below it, and "Dream now" isn't there: the way to a first dream is the card.
- [A] The first run starts: the empty text goes and the run is on top. It ends `empty`: there is one night in the list, and the empty text doesn't come back.
- Runs: [A]. PR3.

**T-D10b-55 "Start dreams fresh"**
- Verifies: RU6, RU3, RU2, D10b-A12
- [A] With DSU(`damaged`) and DSU(`newerFormat`), DP has the button. With `guardFailed` it doesn't, and there is no other way to FRESH. While dream state can be read, it is nowhere.
- [A] FRESH is built as M5's "Start memory fresh" (T-M5-73). It has `RU6.goes`: what was being checked or noted, the scores, the nights, and what the user rejected before it was a memory, which may come up once more. `RU6.stays`: every memory and the settings. `RU6.files`: the old files are set aside, hold words from the user's chats, and go with the next chat they delete or after 30 days **[D1-P2]**. `RU6.tonight`: tonight's limit then counts as used up.
- [A] The safe button is first and has the focus. It, Esc and Enter on it send nothing, and the focus is back on the button that opened FRESH.
- [A] The other button: one `dream.startFresh { seen: "damaged" }`, the reason that DP showed (Q35). A double click sends one. While it runs, both buttons are off.
- [A] Results:

  | FR answers | Then |
  |---|---|
  | `{}`, DCH | FRESH closes, `RU6.done` in POLITE, the focus is on DP's heading |
  | `notAllowed`, and dream state can be read again | FRESH closes, DP is read again and shows what is true; no second request |
  | `notAllowed`, and it is `newerFormat` by now | the same; the button is there again, and its press sends `newerFormat` |
  | `held`, `notReady`, `busy`, -32603 | the line in FRESH, which stays; a new press sends it again |

- [A] The page after it: what needs you is absent, the nights are empty, `DP5.what` shows, HELPS opens with `DP6.none`, and the foot has the same three settings as before. CARD isn't there: the yes still holds. "Dream now" gives `capUsed`, and its words say that a new limit counts from the next night.
- [A] W2X has FRESH open too when A starts fresh: its press gives `notAllowed`, as above.
- [A] The connection drops after the press: nothing is sent again by itself, and after the reconnect DP shows what is true.
- [A] M5's Memory page is as before, with every memory.
- Runs: [A]. PR3.

## On the Memory pages (MP)

**T-D10b-45 The score and its marks**
- Verifies: MP1, MP3, RU2
- [A] A memory's page, with `dream.memory`'s answer:

  | Memory | Answer | Shows |
  |---|---|---|
  | TESTS | 40, `high`, `lastUsed` 24 Dec | `MP1.score` with 40, `MP1.high`, the day |
  | NEW | 50, `medium`, `lastUsed` null | 50, `MP1.medium`, `MP1.neverUsed` |
  | FADE | 12, `low`, `state: "deletion"` | 12, `MP1.low`, `MP3.fading` |
  | PTR | 40, `state: "stale"` | `MP3.stale` |
  | TESTS, in `notWorking` of `dream.marks` | | `MP3.notWorking` |
  | WAIT | `score` null, `state: "probation"` | no number, `MP1.notLive` |
  | OWN, by the user; IDX | `score` 50 `medium`; `score` null | nothing of this: the user wrote it, and an index has no score |

- [A] "Why this score" is closed at first. Opened, it lists the history newest first, each with its day, `MP1.why.<why>`, its signed points and a link to its task's chat if it is still there: `set`, `reward`, `blame` with 0 and with -10, `contradicted`, `decay` with -0.25. `left: 30`: `MP1.more`.
- [A] A score of 39.5 shows as one number, the same here and in the history's sum. Not a percent, not a star, no colour alone.
- [A] `dream.memory` and `dream.marks` are asked after the first paint. If they fail, these lines are absent, and the memory's page is as in M5.
- The list's marks are T-D10b-51.
- Runs: [A]. PR3.

**T-D10b-46 "This is wrong" on a memory's page**
- Verifies: MP2, NT5, MN4
- [A] TESTS' page has "This is wrong" beside Delete, and sends the commit of the page as `base`, with `MP2.means` in view and tied to both the button and the dialog. OWN's page, IDX's and an older version's have Delete only. No row of the list has it.
- [A] `dream.reject` is sent, and never `memory.delete`. Delete still sends `memory.delete` and has M5's words, unchanged.
- [A] Under HELD, UNAV and disconnected it is INERT with M5 LD8's reason, as Delete is.
- [A] Afterwards p1's list shows with the focus on its heading, as M5 DR4. In the deleted list the entry says that the user rejected it, and Restore works.
- Runs: [A]. PR3.

## The chat's delete dialog (DD)

**T-D10b-47 What the dialog says**
- Verifies: DD1, MN3, D10b-A7
- [A] Delete on c2's row asks `chat.deletePreview { chatId: "c2" }`. Rows:

  | Row | `memories` | `items` | `goes` | The dialog |
  |---|---|---|---|---|
  | a | none | none | all 0 | today's, byte for byte |
  | b | one | none | all 0 | `DD1.memories` with one box |
  | c | L1, L2, L3, stale L5 | `w1`, `w2` | 2 candidates, 1 benched | both lists, L5 marked `MP3.stale`, `DD1.goes` with 1 being checked and 2 noted |
  | d | none | none | 2 benched, 3 candidates | no list, `DD1.goes`, `DD1.stays` |
  | e | none | none | only `lines: 40` | today's (Q23) |
  | f | 60 | none | all 0 | 60 boxes in a list that scrolls in itself; the buttons stay on screen |
  | g | 200, `left: 30` | none | all 0 | 200 boxes and `DD1.notListed` with 30: they stay |

- Expect: every box is unticked, in every row, also after a tick, Cancel and a second opening. There is no "tick all". The order is: what rests on it, what goes anyway, what stays, the buttons, Cancel first and focused.
- [A] `DD1.stays.<word>` shows for each word in FR's `stays` and for no other: `notTicked`, `history`, `startRecords`, `otherChats`, `rejections`, `tombstones`, `taskRecords`.
- [A] L1 and `w1` ticked, Delete: one `chat.delete { chatId: "c2", memories: ["<L1>"], items: ["w0000001"] }`. Nothing ticked: both lists empty. In row a the request is today's with two empty lists. Cancel and Esc send nothing.
- [A] A box's name is its title or text, its scope with it, and Space ticks it. A press on the text of a row ticks it too.
- Runs: [A]. PR3.

**T-D10b-48 The dialog when reading fails or things move**
- Verifies: DD1, RU3, MN3
- [A] Rows:

  | Row | What happens | Result |
  |---|---|---|
  | a | the preview is held | `RU3.loading` in the dialog, Delete off, Cancel works |
  | b | `dreamStateUnavailable` | `DD1.listMissing`: the list is missing, and no memory will be deleted. Delete is on and sends empty lists |
  | c | -32603, or `busy` | the same, with Try again |
  | d | the preview comes after Cancel | nothing opens |
  | e | a night ends while the dialog is open (DCH) | the lists stay as drawn; what isn't on them isn't deleted |
  | f | a ticked memory was deleted elsewhere | the request goes out as ticked, and no error is shown for it |
  | g | `chat.delete` is refused | the dialog stays with the ticks |
  | h | a task runs in c2 | today's rule for a running chat, unchanged |
  | i | the connection drops with two boxes ticked | Delete is off with the banner's reason; the ticks are kept |

- Expect: in no row is a box ticked by the app, and no memory goes that wasn't on screen with its title.
- Runs: [A]. PR3.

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
- Runs: [A]. PR3.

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
- Runs: [A]. PR2, DP and DREAMS PR3.

**T-D10b-51 Marks in the memory list**
- Verifies: MP3, RU2, RU1
- [A] `dream.marks { projectId: "p1" }` answers TESTS and FADE as `fading`, TESTS as `notWorking`, PTR and one with a null title as `stale` (Q22).
- Expect: it is asked once, after the tree's first paint. TESTS' rows, under each parent and in the filter's list, have `MP3.fading` and `MP3.notWorking` beside M5's marks, FADE `MP3.fading`. In a row's accessible name they come before the title.
- Expect: the stale ones stand under a heading of their own, `MP3.staleTitle`, after the tree and not in it, with their titles, or `NT2.untitled`. Each opens its memory's page (D10a SM6). They aren't in M5's count of memories or in its filter. With none, the heading isn't there.
- [A] The user page asks without `projectId` and shows only marks of the user scope. `left: 30`: `MP3.more`.
- [A] It fails: the tree is as in M5, without marks, heading or error. DCH: it is asked again, and focus, opened branches and scroll stay.
- [A] Under HELD the marks show; where M5 draws no tree, nothing of this does.
- Runs: [A]. PR3.

**T-D10b-52 The offer to merge**
- Verifies: NT2, NT7, DP1, DP2, D10b-R2
- [A] A night's note has `merge` with three ids, and `needsYou` of `dream.notes` doesn't (Q16).
- Expect: the line is on NOTE, first with what needs the user. It isn't left out for being absent from the list, as T-D10b-29's `accept` is. DP's "What needs you" doesn't have it, and DREAMS doesn't count it. That night's page has it for good.
- [A] "See it": LRN of the user memory with both copies below, each with its text, Delete and a link to its page. Nothing is chosen, and keeping both needs no press. Back, then Close: the line is gone and doesn't come back the next day.
- [A] One copy is deleted: the page shows the one that is left. A copy that was gone before isn't listed.
- Runs: [A]. PR2, DP and DREAMS PR3.

**T-D10b-53 The text changed after it was read**
- Verifies: NT3, NT5, MP2, MN4, D10b-R3
- [A] LRN of HOLD, all parts on screen, and LRN of NEW and TESTS' page with the dialog open. The page was read at C1. The memory changes at C2, and the press comes before any push. FR answers `staleBase` (Q18).

  | Press | Then |
  |---|---|
  | Accept | nothing is accepted; the page is read again, `NT3.changed` in ASSERT, Accept is off until the new parts were on screen |
  | "This is wrong" in the dialog | the dialog closes, the page is read again with the new text at the top, `NT5.changed`, focus on the heading |

- Expect: one request for one press, with `base: C1`. The next press sends `base: C2`. Nothing is sent again by itself.
- [A] Memory moves to C2, but this memory didn't change: `base: C1` is sent as read, FR accepts it, and no line shows. The app never refuses by itself.
- [A] A push of C2 arrives before the press: the page is read again, and the press sends C2.
- Runs: [A]. PR2, the memory's page PR3.

---

## Screenshots for Paril

By `scripts/tests/ui-shots.ps1`, on stubbed data, each view and state once. All in dark at 1280x800. **L** adds light, **H** high contrast, **S** 720x480 with 200% text. Each PR also shows its "before".

| No. | View and state | Also | PR |
|---|---|---|---|
| 1 | Message box: `/` typed, the two commands | L | 1 |
| 2 | Chat: the line after `/remember` | | 1 |
| 3 | The same with dreams off | | 1 |
| 4 | Message box: refused, pasted | S | 1 |
| 5 | Waiting list: every state and mark | L H S | 1 |
| 6 | Waiting list: empty, closed | | 1 |
| 7 | Preferences box in the project's settings, with a pasted line | L | 1 |
| 8 | Preferences box in project setup, refused at line 3 | S | 1 |
| 9 | Preferences box: can't be read | | 1 |
| 10 | Consent card in the new-chat view: two buttons, the tick off | L H S | 2 |
| 11 | Consent card for another provider | | 2 |
| 12 | Consent card: the yes couldn't be saved | | 2 |
| 13 | The three settings, with the cost sentence | L S | 3 |
| 14 | Note above the message box: N3 | L H S | 2 |
| 15 | Note on the start screen | | 2 |
| 16 | Note: all eleven kinds, two shots since six fit | | 2 |
| 17 | Note: five nights | | 2 |
| 18 | A chat with a permission card while a note waits | | 2 |
| 19 | Action habit: Accept still off | L H S | 2 |
| 20 | Action habit: Accept on | S | 2 |
| 21 | Action habit: accepted | | 2 |
| 22 | "This is wrong": the dialog with memories under it | L S | 2 |
| 23 | Undo: all three lists | L H S | 2 |
| 24 | Undo: memory has changed | | 2 |
| 25 | Sidebar: Dreams with a number | L H | 3 |
| 26 | Dreams page: what needs you, a run, nights | L H S | 3 |
| 27 | Dreams page: dreams off, card on top | | 3 |
| 28 | Dreams page: before the first night | S | 3 |
| 29 | Dreams page: each row of RU3, one strip each; `input` and `idle` with keeping awake on and off, `dreamStateUnavailable` with and without "Start dreams fresh" | | 3 |
| 30 | Dreams page: loading | | 3 |
| 31 | Dreams page: one part failed | | 3 |
| 32 | Dreams page: disconnected | | 3 |
| 33 | One night, with a note | L | 3 |
| 34 | One night, without a note | | 3 |
| 35 | One learning, with both arguments | L H S | 2 |
| 36 | One learning, rejected, with "Take back" | | 2 |
| 37 | One learning with hostile text | S | 2 |
| 38 | "Compare": two memories | | 2 |
| 39 | "Is it helping?": REP, and too few | L H S | 3 |
| 40 | A memory's page with its score and "Why this score" open | L H | 3 |
| 41 | The memory list: two marks on rows, the stale ones under their own heading | | 3 |
| 42 | Delete dialog: memories, items, what goes, what stays | L H S | 3 |
| 43 | Delete dialog: only things that go anyway | | 3 |
| 44 | Delete dialog: 60 memories | S | 3 |
| 45 | Delete dialog: the list is missing | | 3 |
| 46 | One learning, never debated: no arguments | | 2 |
| 47 | One learning: the text changed before Accept | | 2 |
| 48 | Note: the merge offer, and its page with the two copies | | 2 |
| 49 | "Start dreams fresh": the dialog | L H S | 3 |
| 50 | Dreams page right after a fresh start | | 3 |
| 51 | Consent card: the tick set, on an install without a chat | | 2 |

**Not covered here, by design.** What the daemon does behind each method (D10a, D9, D6 and M4 test that), the words themselves (Paril), and real layout in an automatic test: jsdom has none, so "on screen" is a stand-in in [A] and checked by hand in [R].

## Coverage map (spec rule to cases)

56 cases. The numbers are T-D10b cases. A script made this table from the "Verifies" lines.

| Rule | Cases |
| --- | --- |
| CP1 | 09, 10, 12 |
| CP2 | 11, 12 |
| CP3 | 11, 13 |
| CP4 | 13 |
| WL1 | 14 |
| WL2 | 15, 16 |
| WL3 | 14 |
| PB1 | 17, 19 |
| PB2 | 18 |
| CS1 | 01, 20, 21, 22, 26, 37, 50, 54 |
| CS2 | 21, 54 |
| CS3 | 22, 23, 50, 54 |
| NT1 | 24, 25, 26, 28, 29, 49, 50, 54, 56 |
| NT2 | 27, 28, 29, 30, 49, 52 |
| NT3 | 31, 32, 49, 53 |
| NT4 | 34, 35, 49 |
| NT5 | 33, 40, 46, 49, 53 |
| NT6 | 28, 30 |
| NT7 | 36, 49, 50, 52, 56 |
| DP1 | 36, 37, 43, 49, 52, 56 |
| DP2 | 38, 52 |
| DP3 | 39, 40, 49 |
| DP4 | 41, 42 |
| DP5 | 44, 54 |
| DP6 | 43 |
| MP1 | 45 |
| MP2 | 46, 53 |
| MP3 | 45, 51 |
| DD1 | 47, 48, 49 |
| RU1 | 04, 12, 18, 39, 51 |
| RU2 | 05, 06, 07, 08, 10, 16, 17, 25, 31, 33, 34, 41, 43, 45, 51, 55 |
| RU3 | 03, 13, 14, 19, 23, 41, 42, 44, 48, 50, 55 |
| RU4 | 08 |
| RU5 | 02, 21, 43 |
| RU6 | 50, 55 |
| D10b-A1 | 03, 08, 42, 44 |
| D10b-A2 | 09, 11, 12 |
| D10b-A3 | 24, 26, 27, 28, 29, 56 |
| D10b-A4 | 32 |
| D10b-A5 | 34, 35 |
| D10b-A6 | 04, 39 |
| D10b-A7 | 47 |
| D10b-A8 | 06, 07 |
| D10b-A9 | 05, 16, 19, 50 |
| D10b-A10 | 01, 20, 22, 54 |
| D10b-A11 | 43 |
| D10b-A12 | 55 |
| D10b-P1 | 02 |
| D10b-P2 | 23 |
| D10b-G1 | 36, 37 |
| D10b-G2 | 24, 25 |
| D10b-G3 | 20, 54 |
| D10b-G4 | 14 |
| D10b-G5 | 09 |
| D10b-R1 | 20, 21, 22 |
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
- **Q6** The PR split is new: DP3 is in PR2, CS3 and CP4 in PR3, and a link comes with the PR of its target.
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
- **Q17** Accept is off, and says why, until the end of every part was in view (NT3).
- **Q18** Changed: MP2's words, and `dream.accept` and `dream.reject` carry `base` and answer `staleBase` (D10a SM2): 53.
- **Q19** The two project memories are listed after the reject, nothing chosen (NT5).
- **Q20** The fifth origin reads "svapna saw it" (DP3).
- **Q21** One line says that there are no arguments (DP3).
- **Q22** Marks come from `dream.marks`, stale ones under a heading of their own (MP3): 51.
- **Q23** Trace lines, and what stays in any case, don't count (DD1).
- **Q24** A title may stand in the note, in quotation marks (NT2, must not 1).
- **Q25** The waiting list shows also while memory is on hold or can't be read (WL3).
- **Q26** The button carries the date of the night that can be undone (NT4).
- **Q27** Another model gets the usual tokens and "price not known" (CS3).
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
