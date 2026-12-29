# Five attempts and "Try again" (issue 145, polish package 1)

28 Dec 2026. Paril approved it with the [V2 polish plan](https://claude.ai/artifact/C1UbzVjnSLMuHxktEKZkrC), calls 1 (b) and 2 (a). It amends P1.3 E4, A6 and V1, P1.4 L7's two texts, P1.3 G7 (a first-byte timeout), P1.5 W4 for a resume after a provider error, P1.6 I8 and C11, P2.6 P3 (Tab), and E8 of the end-of-task look. It builds on [pol2](pol2-window-errors.md).

## Attempts

- **TA1 Five.** HTTP 500, 502, 503 and 504 and network failures get 5 attempts in total, as 429 does (E4 said 4). The counter stays shared between both kinds (V1).
- **TA1a First-byte timeouts.** They stay at 4 attempts, at most 20 minutes of silence (Paril, 29 Dec); a fifth would make it 25. As in V1 the latest failure decides, so three 503s and a timeout stop at 4. A connection that can't be made in time is a network failure (5); an answer whose body never starts is a first-byte timeout.
- **TA2 The waits stay.** E2's back-off: a random wait up to 2, 4, 8 and 16 seconds, or the delay Google names, up to 300 seconds. The chat goes on showing the seconds left, and Stop ends the wait at once.
- **TA3 The others stay.** The judges' calls, the dreams' calls and `countTokens` keep their own rules. A setup run gets five, like a chat. A per-day limit still stops at once, and nothing is retried after the first byte of an answer.

## The button

- **TB1 Where.** On the line that says why the task stopped, after its text, when the stop is `transient` or `rateLimited`, also when the answer broke off midway. No other stop has it: a missing or rejected key has its card, and for a used-up daily quota, a blocked answer, a request Google rejects, one that is too big or an unknown model, trying again can't help.
- **TB2 When.** Only on the chat's newest stop, while the chat is stopped. It is gone once the task runs, a message is sent, or the task is closed, finished or discarded. After a restart of the window or the daemon it is there again.
- **TB3 What.** One press sends `chat.resume`. The task goes on from its finished steps; nothing the user wrote is sent again.
- **TB4 Once.** From the press the button is off until the chat runs, the press fails or the connection drops. A second press, a double click or a held Enter does nothing. It is also off while the window isn't connected. While it is off it keeps the focus.
- **TB5 A refusal** shows in the chat's own error line (pol2 WE1), and the button is on again if the chat is still stopped. `notResumable` shows no error, since the chat already runs or was closed.
- **TB6 Look.** A plain button, never the primary one. Where it doesn't fit beside the text it goes under it, and neither is cut.
- **TB7 Keyboard and screen reader.** Its name is "Try again". When it goes away while it has the focus, the focus goes to the message box. The stop is said once, as today, and the button isn't said on its own.
- **TB7b Tab.** Tab in the message box goes to Try again when it is shown, as it does to a waiting permission card. A card that Tab reaches today comes first, then Try again, then the next control. From Try again Tab goes on in the page's order, over Mark done, Close task and Discard, to the message box, and from there to the next control. Try again is reached also when it is scrolled out of view. Shift+Tab still changes the mode.
- **TB8 Not in a setup run.** A setup chat has no such button; it has its own words.
- **TB9 Nothing by itself.** svapna never presses it, and Enter in an empty message box doesn't either.

## The words

- **TW1 `transient`:** "Gemini had a problem or the connection dropped. Finished steps are kept. Press Try again, or send a message."
- **TW2 `rateLimited`:** "Gemini is rate-limiting this key. Finished steps are kept. Wait a minute, then press Try again or send a message."
- **TW3** A chat stored before this keeps its old text. If that is its newest stop, it has the button too.

## One note for the agent

Each resume after a provider error adds a harness note for the agent (I8). Pressing Try again five times in one outage would leave five.

- **TN1 One.** When the last thing in the chat's history for the model is already that note, a resume after a provider error adds no other. A resume after a restart adds its own, as today. After any new text, tool call, tool result, note or message the next one adds it again. What counts is what the next request holds: an answer that broke off with nothing but thinking is no new text, unless Gemini signed that thinking: it goes back with the next request, so the note follows it (TN3).
- **TN2 The records stay.** Each press still stores its `resumed` record and its `taskState`, so the repair at start, the meter and the count of restarts (R4) work as today.
- **TN3 The request** still never ends on a model turn (W4), and its opening stays the same as the one before, so the cached part is reused.
- **TN4 In the chat** each press shows "Continuing after a provider error" once, as today. The note's own line shows only when a note is stored.

## Before the code

Paril got a picture of the stop line with the button and the new words on 28 Dec and asked for no change.

## Worst cases

A 720x480 window with double-size text, in light and dark: with the chat at its end, the button and the message box are in view, and nothing is cut.

## Acceptance

1. TA1: five 503s, five refused connections, and a mix whose last failure is a 503: 5 requests, then `transient`; success on the fifth finishes normally. The windows are 2, 4, 8 and 16 seconds.
2. Stop during each wait ends at once and sends nothing more.
3. TB1 for every stop reason: the button for two of them and for no other.
4. Three failed presses in a row, then a working one: one note, three more stops, one task, and the work goes on. The same with a restart of the daemon between two presses.
5. An answer that broke off midway, then Try again: the partial text stays, one new note follows it.
6. TB4 with a double click and with a slow daemon: one `chat.resume`.
7. A press while the daemon goes away, when the daemon never got it: the error line, then the button once it is back.
8. The end-of-task look: E8's first run expects one more request and TW1, "Try again" is in view, and for what svapna needs both N7 (what the message says) and N8 (press a button) are right. E8's second run (quota) shows no button.
9. The daily browser checks have a preview state for each of the two stops.
