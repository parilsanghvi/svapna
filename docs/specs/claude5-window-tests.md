# C5, keys, the model menu and the usage line: test cases (written from the specs, before any code)

Test agent, 29 Dec 2026, changed 31 Dec 2026 after step 0. Source: `specs/c5-window.md`, `plan-final.md` calls 2, 3 and 8. Promises, tags, helpers and the stand-ins are in `c1-tests.md`. In [B] cases the window runs on a made-up daemon (**DAE**) that records every message it gets and answers as scripted, also late or not at all.

**What must hold here.** The menu always shows the model that the next request will use, a pick is never lost in silence, a key goes into the right place and is never shown, and the text in the message box survives everything.

**BOX** is the message box with a half-written text of two lines and a pasted block. Checked at the end of every [B] case: BOX holds the same text, the same pasted block and the same cursor place, unless the case sends it.

## The menu

**T-C5-01 The model's name in the message box**
- Covers W1, V2. Rows: HELIUM, OPUS, SONNET; `gemini-4-hydrogen`; `claude-fable-5-2`; a name of 200 characters; a chat that was just created; a chat from before the update, whose record names no model; a chat made without any key (`model: null`).
- Expect: "Helium", "Opus 5.6", "Sonnet 5.6"; "Choose a model" for the last row (Q61); the others as they are; the long one cut in the middle with its start and end visible and whole in its tooltip. No row is empty, and none changes the box's height.
- Runs: [B].

**T-C5-02 What the menu offers**
- Covers W1, W2, W3, W4. Rows: a chat on SONNET; a chat without a model and no key; a chat on `gemini-4-hydrogen` from config.toml; checks set to "same provider as the chat"; one check on a model typed by hand; the build with no job released on Claude, with checks only, with all.
- Expect: "This chat" with Helium, Opus 5.6 and Sonnet 5.6 by provider, one ticked; the odd model as a further, ticked line, which stays in this chat's menu after another pick, without the tick (Q17). It is there after a reload too, from `startModel`. Without a model nothing is ticked and every line says "needs a key". Under "All of svapna": the three jobs, each with the model it uses now. Claude stands in a job's list only when it is released for it; otherwise the line says that Claude can't do this job yet. Dreams have no "same provider" line; beside theirs stands the sentence of T-C5-32. No thinking level, no Fable.
- Runs: [B].

**T-C5-03 Two clicks change the model**
- Covers W6 and the spec's five lines. Do: open, pick SONNET, with DAE's `modelChanged` 3 seconds late on FC.
- Expect: exactly one `chat.setModel`; the pick shows as pending at once and as set with the event. The menu closes and focus is in BOX. Picking the current model sends nothing.
- Runs: [B].

**T-C5-04 A pick that fails**
- Promise 1. Covers W6, S8 of C4. Rows: DAE answers `unknownModel`; an internal error; "new chats keep the old model"; never answers, then the connection drops.
- Expect: the old name stands again with one line that says so; for the third the new model stands and the line speaks of new chats only; for the fourth nothing stays "pending" after the connection is back, and the name is what DAE says.
- Plant: the window keeps its own idea of the model after an error.
- Runs: [B].

**T-C5-05 A pick made elsewhere**
- Covers W6, J5 of C4. Do: with the menu open in A, B changes the chat's model and the end check; at the same moment A picks.
- Expect: the ticks move while the menu is open, without closing it or moving the line under the mouse; at the end A and B show the same.
- Runs: [B].

**T-C5-06 Changing another job doesn't touch this chat**
- Covers W3, W4. Setup: a yes for dreams on both providers. Do: move Auto's checks to Gemini, the end check to Claude, dreams to Claude, from one chat.
- Expect: one `models.set` each, no `chat.setModel`; the chat's name in the box is unchanged; the menu of another chat shows the same three values. The heading "All of svapna" is seen by a screen reader before these lines.
- Runs: [B].

**T-C5-07 "Same provider as the chat" tells the truth**
- Covers W3, W4. Do: with this choice, open the menu in a chat on HELIUM and in one on OPUS; switch the chat.
- Expect: the line shows the choice and the model it means now: Gemini's in the first, Sonnet 5.6, not Opus, in the second, and "asks you" while Claude isn't released.
- Runs: [B].

**T-C5-08 A model whose key is missing**
- Promise 1. Covers W5. Rows: pick OPUS without a Claude key, then: store a key; press Escape; click outside; store a wrong key first, then the right one; close the window; store the key in window B instead; pick HELIUM while the card is open; the same for the end check's line.
- Expect: the line says "needs a key". The change is sent once, after the key is stored, and never otherwise. After a cancel the old model stands. A key stored in B lets the pick go through or ends the card, and never sends the change twice. The later pick wins.
- Plant: the change is sent when the card opens.
- Runs: [B].

**T-C5-09 While a run is going**
- Covers W7. Do: open the menu during an answer, during a command, during a retry wait and with a permission card open; pick.
- Expect: "The next step uses the new model." and no other question; the pick doesn't answer or hide the permission card; the answer goes on.
- Runs: [B].

**T-C5-10 Dreams to a provider without a yes**
- Promise 2. Covers W8, J1 of C4, P1 of C8. Do: pick Claude for dreams (released), and DAE answers `needsYes`; then: yes; "Stay with Gemini"; Escape; a click outside; close the window; the connection drops with the card open. The same from Claude to Gemini.
- Expect: the dreams card opens and names Claude, the model, its price and the most a night can cost, and says that dreams read all chats of all projects, whichever model held them (Q50). Until the yes the menu's line shows Gemini, not "pending" and not "waiting", and dreams go on there. The window never sends a yes by itself. The second button says "Stay with Gemini", or "Stay with Claude" the other way round, not "Keep dreams off"; Escape and closing do the same as this button. After the yes the line shows Claude in both windows.
- Plant: the pick itself is sent as the yes.
- Runs: [B] and [F].

**T-C5-11 By keyboard and by screen reader**
- Covers W9. Do: from BOX, reach the menu, go through all lines with the arrows, into a job's list and back, pick with Enter; Escape from the list, then from the menu; during the entry of Japanese text; with a held key.
- Expect: every line is reached and read with its group and its tick; Escape closes one level at a time and doesn't stop the answer; focus goes back to BOX. The mode's own keys still work.
- Runs: [B].

**T-C5-12 Opening and closing sends nothing**
- Promise 1. Covers UN2. Do: open and close the menu and each list 20 times, by each way; open an old chat with ten model changes; reconnect; reload the window; open two chats in turn quickly.
- Expect: no `chat.setModel`, `models.set` or `dream.consent` in DAE's record.
- Runs: [B].

## The key card

**T-C5-13 The first start**
- Covers K1, C5-A1, M1 and K6 of C3. Rows: no key; only Gemini's; only Claude's; both; no key and an old chat on Gemini; no key, the card is closed, a message is sent, the card is closed again, and then only Claude's key is given; the same with only Gemini's.
- Expect: with no key, the user chooses a provider; one key is enough and the card closes; in the last two rows the card comes back with both providers to choose from, the sent message stays in the chat, the box says "Choose a model" until then, and after the key "Continue" runs it on Sonnet 5.6 and on Helium. The old chat's card is for Gemini; with any key, no card at the start. The card's title and link name its provider; the link opens in the browser and holds nothing of the user's.
- Runs: [B].

**T-C5-14 From empty to a finished task with only a Claude key**
- Promise 1. Covers C5-A1 (Q1). Setup: the real daemon with CL and GM, an empty home.
- Do: start, choose Claude, paste KEY-C, pick a folder, send a task with an edit, allow it, let it finish.
- Expect: the task closes; no file was edited by hand; the box shows "Sonnet 5.6" from the first moment; NET-G is empty; the usage line shows Claude only.
- Runs: [F] with the window.

**T-C5-15 A key in the wrong card**
- Promise 2. Covers K3 (Q9). Rows: KEY-C in Gemini's card, with no Claude key stored and with one; KEY-G, `sk-proj-…` and `hello` in Claude's card; `sk-ant-admin01-…` and `sk-ant-oat01-…` in each card.
- Expect: row 1: "That looks like a Claude key. Save it as your Claude key?" with one button that stores it as Claude's and leaves Gemini's entry alone; when a Claude key is stored, the button says that it replaces it. KEY-G, `sk-proj-…` and `hello`: "That isn't a Claude API key. It starts with sk-ant-." and no button. The last two: K3's sentence about an admin key or login token, no button. Nothing is stored before a press. The refused key isn't in any text.
- Plant: the button overwrites the stored Claude key without a word.
- Runs: [B] and [S].

**T-C5-16 The key is never shown and doesn't stay**
- Promise 2. Covers K4. Do: paste a key, then: store it; press Escape; let the store fail; let the connection drop; reload; undo in the field; copy from the field; look at the page's elements, the relay's log and the window's storage.
- Expect: dots only; after each way the field is empty and the key is in none of these places. After a failed store the user is told to paste it again.
- Plant: the text is kept in the window's state for a retry.
- Runs: [B].

**T-C5-17 Replacing and removing**
- Covers K2, K5 of C3. Do: "API keys" in the palette, with both, one and no key. Replace each; remove Claude's with a run on Claude going; cancel the question; remove when none is left.
- Expect: both providers are listed with whether a key is stored, never a part of it. Removing asks once with "Chats on Claude will stop until you add a key." and with what stops for Gemini. Afterwards the menu says "needs a key", in both windows. The run going ends as T-C3-07.
- Runs: [B].

**T-C5-18 A run stops for a missing key**
- Promise 1. Covers K6 of C3, W5. Do: chat CH1 on SONNET stops with `keyMissing` while the user types in CH2; go to CH1, store the key, continue.
- Expect: the card is for Claude, opens for CH1 and doesn't take the focus from CH2's box. After storing, "Continue" sends one `chat.resume`; nothing goes on by itself (Q22). `keyRejected` says "rejected", not "missing".
- Runs: [B].

## In the chat

**T-C5-19 One small line for a change**
- Covers C1 (Q23). Rows of events: a change; three in a row; there and back; a change, a tool line, a change; a change as the chat's first event; a change after the last message.
- Expect: "Now on Claude Opus 5.6."; one line with the last model; no line for there and back; two lines; one; one. The same after reload and in a second window. The line isn't copied with the answer and isn't found as somebody's words.
- Runs: [B].

**T-C5-20 Notes and short remarks among the tool lines**
- Covers C2, V4, T1 of C3. Rows: 1, 3 and 30 long notes (CLNOTE); 1, 3 and 30 short remarks (CLSAY), each an ordinary text beside a tool call; both kinds in one task and in one answer; a text with no call after it; a remark that is on screen before its call has come; one with 2,000 characters; one with Markdown, HTML and a link; one during a running command; a finished task.
- Expect for long notes, under either pick: small status lines in the order they came, cut at three lines with the rest on a click; HTML and links are plain text. They fold with the tool lines, and with 30 notes the answer is in view when the task ends. They are never drawn as the answer.
- Expect for short remarks, by Paril's pick with the picture (Q58):
  - **Pick A, one look:** every remark beside a tool call is a status line like a long note, in the same order, cut and folded the same way, and nothing tells the two kinds apart.
  - **Pick B, as text:** a short remark is normal text in its place between the tool lines, as with Gemini today; it doesn't fold with them.
  - The remark whose call hasn't come yet looks as the approved picture shows it, and has its final look once the call is there.
- Under either pick: every remark is shown exactly once, none is lost after a reload or in a second window, the text with no call after it is the answer and never a status line, and a chat on Gemini looks as today.
- Plant: a note is drawn with the answer's Markdown, so its link and picture load.
- Runs: [B].

**T-C5-21 A declined request**
- Covers C3, D1 and D5 of C3. Rows: with an explanation; without; with one of 5,000 characters and HTML; with half an answer on screen; reopened later; when a new message has followed. Each for what the table lists.
- Expect: a stop that names Claude, the explanation as plain text, and no "Try again". The buttons:

  | What the decline marked | Gemini key | Buttons |
  |---|---|---|
  | Only tool results | yes or no | "Write a new message", "Switch model" |
  | The user's message, alone or with tool results | yes | "Write a new message", "Switch to Gemini" |
  | Nothing new (a second decline, or a resume) | yes | "Write a new message", "Switch to Gemini" |
  | Either of the last two | no | "Write a new message" alone |

  "Write a new message" puts the focus in BOX, "Switch model" opens the menu, "Switch to Gemini" moves the chat (T-C5-22). Continue is off while the chat's model may not go on. The half answer is marked. When the chat has gone on, the buttons are gone.
- Runs: [B].

**T-C5-22 After a switch the way on is there**
- Promise 1. Covers C3, S5 of C4, D5 of C3 (Q2). Do: decline on SONNET; press "Switch to Gemini"; switch to HELIUM by the menu; to OPUS by the menu; close the menu without a pick. Then the same with a spend limit and with an outage.
- Expect: "Switch to Gemini" sends one `chat.setModel` to HELIUM and nothing else (Q62). After HELIUM, either way, one "Continue" that sends `chat.resume` once; before it Continue is off; after OPUS, for a declined message, the window offers only the new message, and Gemini if it has a key, and says why; after no pick, nothing changes. For the spend limit and the outage, "Continue" works on every other model.
- Runs: [B] with [F].

**T-C5-23 Retry lines and stops name the provider**
- Covers C4, W1 of C3. Do: 529 on SONNET with a wait, SWITCH, a 429 on HELIUM; reload.
- Expect: "Claude" in the first, "Gemini" in the second, also after the reload. MOVED_ON replaces the countdown, which doesn't run on.
- Runs: [B].

## The usage line

**T-C5-24 One provider, two providers**
- Promise 4. Covers U1, U2. Rows: only Gemini used today; only Claude; both, with a chat on each; no use yet, two keys; a new day; written tokens 0, and not given; a line too narrow for both.
- Expect: Gemini alone is byte for byte today's line; both: the open chat's provider first, each with its own numbers, never a sum; Claude's with "(… cached, … written)"; the second in the tooltip when narrow. Numbers equal `usage.totals`. After a switch the order follows the chat.
- Runs: [B].

**T-C5-25 Old daemon numbers in a new window**
- Promise 5. Covers N12 and N13 of C1, U2. Do: totals without the new field; a provider the window doesn't know; a finished task from before with its usage.
- Expect: no "NaN", "undefined" or "0 written" for Gemini; the unknown one is left out; no error.
- Runs: [B].

## Worst cases

**T-C5-26 The smallest window**
- Covers V1, V2. Setup: 720x480 at double text size, sidebar open, both keys missing, a run going, a 200-character model name, a queued message, a config warning.
- Do: open the menu, each job's list, the key card, the removal question.
- Expect: BOX, Send and the model's name are visible; the menu scrolls inside the window and its last line can be reached by mouse and keys; nothing is cut off without a way to reach it; the page itself doesn't scroll sideways.
- Runs: [B].

**T-C5-27 The daemon goes away with the menu open**
- Promise 1. Covers V3. Do: cut the connection with the menu open, with a pick pending, with the key card open and a key pasted, and with a job's list open; bring it back after 10 s and after a new daemon version.
- Expect: the menu closes or turns grey; a pick that wasn't confirmed is named as not done; nothing is sent by itself on the reconnect; then the menu shows the daemon's truth.
- Plant: the pending pick is sent again on reconnect, over a newer pick from B.
- Runs: [B].

**T-C5-28 Light, dark, contrast, motion**
- Covers V1 and the look of all new parts. Do: each new screen in light, dark and high-contrast mode, with less motion set, at 100% and 200%.
- Expect: text and ticks have enough contrast; "pending" and "needs a key" aren't told by colour alone; the ticked line is seen without colour.
- Runs: [B].

## Must nots and checks by hand

**T-C5-29 Nothing more than agreed**
- Covers UN1, CN1 of C2. Do: search the window for a settings page, a way to sign in other than with a key, a thinking level, a price outside the dreams card, and a web address for a key other than the two providers' own.
- Expect: none.
- Runs: [B].

**T-C5-30 Each line of the menu does what it says**
- Promises 1 and 3. Covers C5-A2. Setup: the real daemon, CL and GM, all jobs released, a yes for dreams on both. Do: for each of the six settings and each choice, pick it and let that job run once.
- Expect: NET shows that job's next request at the chosen provider with the model on the menu's line, and no other job moved.
- Plant: the lines of the end check and of Auto's checks are swapped.
- Runs: [F] with the window.

**T-C5-31 Seen by somebody who didn't write it**
- Covers C5-A3. Do: an agent that didn't write the code goes through each screen and state beside the approved picture, and looks at the ends of tasks done on each provider and across a switch.
- Expect: a written list of differences, each fixed or accepted by Paril.
- Runs: [R].

**T-C5-32 Everybody reads what dreams read**
- Promise 2. Covers W8, AN1 of C3. Rows: the first dreams card for Gemini, with only a Gemini key; the first card for Claude; the card of a pick, both ways; the card that config.toml caused; the menu of a user who agreed to dreams on Gemini long ago; dreams turned off; the build that has no dreams on Claude yet; 720x480 at double text size.
- Expect: the sentence that dreams read all chats of all projects, whichever model held them, stands on every card and in the menu beside the dreams line, in every row, readable without a click or a tooltip. It opens no card by itself, and nobody is asked for a new yes because of it.
- Plant: the sentence is part of the card for Claude only.
- Runs: [B].

## Joined with the palette, find and Resume (1 Jan 2027)

**T-C5-33 API keys in the palette**
- Covers K2; PA2, PA3, PA7 of B2. Do: choose "API keys" with BOX filled, and close the card; replace a key on the way; the same while not connected, then connect again.
- Expect: it stands after Dreams and before "Show or hide the sidebar". The card opens and nothing is sent; once it is closed, BOX has the focus. Not connected, the row is grey, Enter and a click do nothing, and nothing is made up for later.
- Runs: [B].

**T-C5-34 Find in a chat on Claude**
- Covers C2, C3; FC2, FC4 of B2. Rows: a note and a short remark in closed tool lines; a command below a remark in the same lines; the reason of a decline; a stop that svapna words anew; the line of ways below a change of model.
- Expect: each is counted once, and find opens what holds it and marks it. Words that aren't on screen don't count.
- Runs: [B].

**T-C5-35 Resume after a restart**
- Covers CE4 of pol3, S5 of C4. Do: a chat on Claude stopped by a restart; change its model; press Resume.
- Expect: one Resume all the time, no Continue and no Try again; one `chat.resume`; gone once the chat runs.
- Runs: [B].
