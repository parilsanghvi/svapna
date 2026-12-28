# Two small faults in the window: test cases (written from the spec, before any code)

Test agent, 28 Dec 2026. Source: [pol2-window-errors.md](pol2-window-errors.md). Also used: [P1.6](p1.6-app.md) S2, S6, S9, Q9, [P2.6](p2.6-app.md) P7 and U6, [UI-1](ui1-app-fixes.md) SB1 to SB5, UI-3 FD1 to FD3, [M5](m5-memory-view.md) KB5, D10b CP2, and their existing cases. No product code was read. "(Qn)" points to an answer at the end.

## Where a case runs

- **[C]** app: vitest in jsdom, the real app on the fake relay (FR), as UI-1's [V].
- **[B]** browser: the preview page, opened by the browser checks.

There is no unit, daemon or real app case: the change is in the window only.

## Fixtures

- Chats **A**, **B**, **C** in project `alpha`, **D** in `beta`; A is open. `fr.hold(m)` keeps the answer to method m back; **FAIL(X, kind)** lets it fail for chat X, with a text that is unique to the case. The kinds: `send` (`chat.send`), `queue` (`chat.queue`, X is running), `resume` (`chat.resume`), `mode` (`chat.setMode`).
- **LINE** = the line above the message box; **ROW(X)** = X's sidebar row, its text and its accessible name; **BTN** = the button's words in the status line with the sidebar hidden.
- **ASSERT** and **POLITE** = the text of the two hidden regions now; **HEARD** = every text that was put into them, in order, an equal text put in again included. Emptying isn't in HEARD.
- Exact words are typed in the test from the spec, never imported from `copy.ts`.
- **Every case ends with:** no request was sent but the ones the case names; the text regions are still one polite and one assertive; nothing is in browser storage.

---

## Errors belong to their chat (WE)

**T-POL2-01 Two sends fail at the same time** [C] (WE1, WE3, WE4, acceptance 1)
- Setup: type `aa` in A and send, held; open B, type `bb`, send, held; open C. Both fail in the same batch, B first.
- Expected: no LINE in C. ROW(A) and ROW(B) read "not sent". Open A: LINE is A's text only, ROW(A)'s mark is gone, ROW(B)'s stays. The box holds `aa` with its spans. Open B: B's text and `bb`. Back to A: its line is still there, and no mark came back.

**T-POL2-02 A send that fails after you switched** [C] (WE1, WE4, acceptance 2)
- Setup: send in A, held; open B; fail it.
- Expected: LINE is absent in B, and B's own unsent text is untouched. The mark is on ROW(A) only.
- Control: the failure comes while A is open, then B is opened: LINE goes with A, and ROW(A) has no mark, since A was open when it failed (Q1).

**T-POL2-03 Which failure shows what** [C] (WE1, WE4, acceptance 4)

| Kind | X is open | X isn't open |
| --- | --- | --- |
| `send`, `queue` | LINE; no mark | LINE when X is opened; "not sent" |
| `resume`, `mode` | LINE; no mark | LINE when X is opened; no mark |
| any other error of the chat that uses this line today (Q6) | LINE; no mark | LINE when X is opened; no mark |

- For `mode` the shown mode is the old one, also from the dialog that turns on Auto. Failures are tried as an error answer and as a dropped connection.

**T-POL2-04 A page covers the chat** [C] (WE0, WE4)
- Setup: send in A, held; open Settings, and in further rows Memory, the Dreams page and the project form; fail it.
- Expected: ROW(A) reads "not sent", though A is the chat behind the page. No error line stands on the page. Back: LINE is there and the mark is gone.
- A dialog or menu over the chat doesn't cover the message box: the failure counts as open.

**T-POL2-05 How long it stays** [C] (WE2)
- Setup: A has an error, once while open and once with the mark, seen from B.

| Then | Error and mark |
| --- | --- |
| switch between chats and pages ten times | the error stays; the mark until A is opened |
| a request of the same kind succeeds in A; `send` and `queue` are one kind (Q2) | gone |
| a request of another kind succeeds in A: a changed mode after a failed `send`, a sent `queue` in a running A after a failed `mode` (Q2) | stays |
| A starts to run: by this window, by another window's message | gone |
| A's text is changed, not emptied | stays |
| A's box is emptied by hand | gone |
| A's box was empty already (a failed `mode`) and stays empty | stays |
| a request of B succeeds, B runs, B's box is emptied | stays |
| a new failure of A | the new text alone |
| `chat.list` is read again after a reconnect, with A in it | stays |
| the window is closed and opened again | no error, no mark |

**T-POL2-06 What never touches it** [C] (WE2)
- Rows, with A's error showing and then without one: you stop A's answer; `/remember x` works; `/remember` is refused; `/dream now`.
- Expected: the error is as before. "You stopped it" makes no error and no mark. What a refused `/remember` says stands in its own line beside the chat's error, and goes by its own rule (D10b CP2). When `/remember x` works, the box is emptied by the command, not by you: the error stays (Q3).

**T-POL2-07 The chat is gone** [C] (WE2, acceptance 3)
- Rows: a. A is deleted while its error shows. b. it is deleted while its send is under way, and the failure comes after. c. as b, but the send's success comes after. d. deleted by another window. e. A has the mark and is deleted from its row.
- Expected: no LINE, no mark, BTN doesn't count it, nothing about it is said after it is gone, ASSERT doesn't hold its text. No console error.

**T-POL2-08 Failures and successes that cross** [C] (WE1, WE2)
- Rows: a. A's send fails, the mark shows, then a change of A's mode sent earlier fails too: LINE is the mode's text, and the mark stays, since the message is still unsent (Q4). When the mode is then changed with success, that line goes and the mark still stays; opening A clears it. b. a message queued in a running A fails: "not sent" stands in place of "working"; when the run ends the mark is still there. c. the connection drops while A's send is under way: LINE after the reconnect has the error once; when the daemon did get the message and the chat runs, the error goes.

## The mark and the button

**T-POL2-09 One mark at a time** [C] (WE4, WE5, UI-1 SB4, FD1)

| Chat not open, with an unsent message and | ROW shows |
| --- | --- |
| nothing else | not sent |
| stopped | not sent |
| running (a failed `queue`) | not sent |
| a waiting permission, review or gate card | waiting on you |
| the same, once it is answered | not sent |
| a run that just finished | not sent, and the dot |

- The mark has the same style as "waiting on you" and is in the row's accessible name. Never both words.

**T-POL2-10 A closed group, and the hidden sidebar** [C] (WE6, UI-1 SB5)
- A closed group with a marked chat shows no mark on the group. Opened again: the row has it.
- Sidebar hidden, A open:

| Others | BTN |
| --- | --- |
| B waiting | 1 chat waiting on you |
| B, C waiting | 2 chats waiting on you |
| B unsent | 1 chat needs you |
| B waiting, C unsent | 2 chats need you |
| B waiting and unsent | 1 chat needs you |
| B, C waiting, D unsent | 3 chats need you |
| only A unsent, A open | no button text |
| only A unsent, Settings open | 1 chat needs you |
| a chat in a closed group unsent | counted |
| only a failed `mode` | no button text |

- When the last unsent one goes, the words are the old ones again.

**T-POL2-11 The button's press** [C] (WE6, UI-1 SB5)
- Setup: sidebar hidden; B unsent first, then C waiting, then D unsent.
- Expected: the presses open C, and once C is answered B, then D (the longest unsent first, Q5). Opening B clears it from the count. A press sends nothing, and A's text is kept. Ctrl+J still goes only to waiting chats (Q5).

## What a screen reader hears

**T-POL2-12 Each failure is said once** [C] (WE7)

| Failure | HEARD gains |
| --- | --- |
| any kind, X open | the error, as today |
| `send`, `queue`, X not open, or covered by a page | `<title>: not sent. <error>` |
| `resume`, `mode`, X not open | `<title>: <error>` |

- The same failure twice in a row, with equal words, open and not open: said twice.
- Two chats fail in one batch: both are said, neither is lost.
- Opening the chat, switching back and forth, a reconnect: HEARD gains nothing.
- A title of 200 characters, one with HTML and a bidi control: plain text, escaped as elsewhere. A chat without a title gets the words its row shows.

## The hidden alert text (LR)

**T-POL2-13 It empties when its problem is gone** [C] (LR1, LR4, acceptance 5)
- One problem of each source, then its end: an error of the Memory page (Try again works; the page is left), a problem in a settings form (fixed and saved; the page is left with Discard), a list of 3 problems in the memory form, LINE (each end of T-POL2-05), a failure in a chat that isn't open.
- Expected: ASSERT holds the text while the problem is there, also after an unrelated redraw, and is empty after its end. Emptying adds nothing to HEARD.

**T-POL2-14 Two problems at once** [C] (LR1, LR4, acceptance 5)
- Setup: P1 is said, then P2, from two sources: message box and Memory page; a settings form and a chat that isn't open; a stop and the message box.

| End | ASSERT |
| --- | --- |
| P1 ends first | P2 |
| then P2 ends | empty |
| P2 ends first, P1 is still true | empty; P1 isn't said again and doesn't come back |
| P1 changes its text while P2 is held | P1's new text, said once |

- With P1 and P2 of equal words from two chats: the end of P1 leaves P2's text.

**T-POL2-15 A stop, and one-time messages** [C] (LR2, LR3)
- A stop by you, a stop by a provider error, a stop at the daemon's restart. ASSERT holds the text. It is empty when the chat runs again, when another chat is opened, and when a page is opened, each from a fresh stop. Coming back says nothing and leaves it empty.
- A one-time message of the Memory page and one of a dream page: gone when the page is left; replaced by its next message. A refused `/remember`: gone with its line, by the next key press or an emptied box.

**T-POL2-16 The calm region is as before** [C] (LR5)
- Setup: a run that starts and ends, a Copy, a filter's count, while T-POL2-13's problems come and go.
- Expected: POLITE's texts and their order equal a list typed in the test. Emptying ASSERT never touches POLITE.

## In the browser

**T-POL2-17 The new preview state** [B] (WE4 to WE6, worst cases, acceptance 6)
- The state: one chat "waiting on you", one "not sent", one with both and the dot, the open chat with its LINE. A second look of the same state has a 200-character title without a space on a marked chat, among 300 chats.
- Sizes and looks: those of the daily checks, and 720x480 with double-size text in dark. Sidebar shown, and hidden with BTN "3 chats need you".
- Expected: "not sent" is whole and inside its row at every size, in the colour and shape of "waiting on you", with 4.5:1 contrast. The title wraps or is cut as in the state without the mark. BTN is whole and its words aren't covered. LINE wraps, and the message box and Send stay in view. The daily checks (colours, names, Tab walk, sizes) pass with no new exception.

---

## Time

About 6 seconds of [C] test time (16 cases), 2 to 3 seconds on the clock. [B]: one state with two looks, about 25 seconds in the daily run, nothing on a pull request that doesn't touch the browser checks.

## Existing cases that change

| Case | Change |
| --- | --- |
| T-UI-U6-15 | stays for the open chat; the text now goes with the error |
| T-UI-U6-11, 12 | 12 gains "and is empty once the chat runs again" |
| T-P1.6-155 | the two failures show under A only, also after a switch to B |
| T-P1.6-132 b, c | the error is A's own |
| T-P2.6-68, T-A4-08 | the one line about a failed change of mode is the chat's own |
| U1-69 | the marks a row can show gain "not sent" |
| U1-70, U1-71, U1-75 | the button counts unsent chats too; its words when it does |
| U2-09 | the pill's table gains the unsent message; counts as in T-POL2-10 |
| T-M5-99, T-D10b-07, T-D10b-12 | "is in ASSERT" holds while the line shows; add that it is empty afterwards |

Any test that reads ASSERT after its problem was solved, or after a page was left, has to read HEARD instead. I will find them when I read the test files.

## Answered (28 Dec 2026)

All readings stand but Q2, where (b) holds. The spec has them.

| | Question | Answer | Cases |
| --- | --- | --- | --- |
| Q1 | You leave a chat after its failure was on screen | No mark | 02 |
| Q2 | Which success clears an error | Only one of the same kind; sending and queueing are one kind. A run that starts clears any | 05, 08 |
| Q3 | A `/remember` that works empties the box | The chat's error stays | 06 |
| Q4 | A failed send, then a failed change of mode | The line changes, the mark stays | 08 |
| Q5 | The order among unsent chats; Ctrl+J | The longest unsent first; Ctrl+J stays with waiting chats | 11 |
| Q6 | Other errors that use the line today | They follow WE1 and WE2, with no mark. I list them when I read the code | 03 |
| Q7 | The amended specs | UI-1 SB5 and SB-3, P2.6 P7, M5 KB5 | the table above |
