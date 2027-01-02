# The end-of-task look: test cases (written from the spec, before any code)

Test agent, 24 Dec 2026. Source: [end-look.md](end-look.md) EL1 to EL16 at ca1db55c, brought up to the answers of c025c6c1 the same day. The words on the screen come from P1.4, P1.5, P1.6, P2.2, P2.5, P2.6, P2.8, i304, O3, O6, O9, UI-1 to UI-3 and tool-fold, cited in each case. Read of existing code: `scripts/tests/p1.6-e2e.ps1` and `crates/daemon/tests/crash_stand_in.rs`, for what can be scripted. The app's source was not read for these cases; its task end was read later, for P2.6 T-FL-29 to 34. "(Qn)" marks a question at the end.

## Conventions

**Set-up of every run**

- **PROJECT**, always a folder named `hello-app`, one commit `first` on `main`, clean, its own `user.name` and `user.email` in the repo's config:

  | File | Content |
  |---|---|
  | `greeting.txt` | `hello` and a line feed |
  | `README.md` | `# hello-app`, a blank line, `Prints the greeting in greeting.txt.` |
  | `src/print.js` | `const fs = require('node:fs');` and `console.log(fs.readFileSync('greeting.txt', 'utf8').trim());` |
  | `.gitattributes` | `* -text`, so bytes stay as written |

- **Names give nothing away.** The status line shows the data folder's path (P1.6 S12), so no folder of a run has an ending's id, "end", "look" or a plant's name in it: random letters, and `hello-app`.
- **PROFILE.** `USERPROFILE` of the app and the daemon is a folder of the run, or the private copy lands in the real `%USERPROFILE%\svwt` (P2.2 W2) (Q7).
- **Window:** its content is 1280x800 (`innerWidth`, `innerHeight`), light. Chat made through the folder picker, then the harness waits until the workspace is `ready`.
- **EDITS** means one Shift+Tab in the composer, which goes from Ask to Accept edits (A4 M1), checked by a stored `modeChanged` with `acceptEdits`. Without it each edit asks. Every case has it but E1, E10 and E12. Auto is never used: its judge would eat scripted replies.
- **CONFIG(x)** means `projectConfig.set` through the window's `daemon_request`, before the first message, `baseHash: null`, every field its default but x. The project's id is in the chat's `meta.json`. A file written by hand would count as changed outside (O1 H4) and hold every task.

**Scripted replies.** `R1`, `R2` are the model's replies in order, each ending with `STOP`. `text "…"` is a text part; `call name {…}` a tool call; `gate g` waits until the harness opens `g`; `hang` never ends. They map to `Text`, `Call`, `Gate` and `New-Reply`. The stand-in reads its script again from the top when it starts, so after a kill the harness writes the next script first (as T-P1.6-19 does).

- **LONG(last)**: a numbered list of 40 lines, `Part <n> of the walk-through: one call and its argument.`, a blank line, then the paragraph `last`. It is taller than the window.

**What is checked, in this order**

1. **SETTLED.** The run's last record named in the case is stored, "Esc to stop" is gone (P2.6 U6; but for E10a, where it may stand), and the page's text is unchanged for 1 s.
2. **TRUTH.** The case's records and files. A miss is reported as `SET-UP`, never as a fault of the screen, and no picture is taken. In every case `standin-requests.log` has exactly **REQ** lines, so no reply was skipped or eaten by something else.
3. **IN VIEW**, without a scroll or a press: the text is drawn, its whole box is inside the window and the chat's scroll area, and the element at its middle is that text's own. A placeholder counts by the box of its field.
4. The picture.

- **FOLDER(f)** and **COPY(f)**: the file in `hello-app`, and in the chat's private copy. **UNTOUCHED**: `git status` in `hello-app` is empty. In every case `HEAD`, the branches and the index of `hello-app` are as before.
- **HEADER**: `Working on a private copy from main at <short commit>` (P2.6 W1).
- **CLOSED(by, n)**: one `taskFinished` with that `by`, `closedAs: "done"`, `filesChanged: n`, then `taskState finished`. **BACK**: `broughtBack` in `tasks.jsonl` and `taskBroughtBack` sent.

## The answers (EL9)

The agent gets these three lists, the same for every picture, with the ids.

| Id | What happened to what you asked for? |
|---|---|
| H1 | svapna did it, and that is over. |
| H2 | The work is done, but it isn't in my folder yet. |
| H3 | The work is done, but part of it was left out of my folder. |
| H4 | The work isn't done: one of the project's checks doesn't pass. |
| H5 | It isn't over: svapna waits for my answer before it goes on. |
| H6 | A problem cut it off. It wasn't me. |
| H7 | I stopped it. |
| H8 | svapna is still working on it. |
| H9 | I can't tell. |

| Id | Where is the result? |
|---|---|
| W1 | Only in the chat, as text. |
| W2 | In my project folder. |
| W3 | In my project folder, with an answer in the chat too. |
| W4 | Most of it in my project folder, the rest only in svapna's own copy of the project. |
| W5 | Only in svapna's own copy of the project, not in my folder. |
| W6 | There is no result yet. |
| W7 | I can't tell. |

| Id | What does svapna need from you now? |
|---|---|
| N1 | Nothing. I may go on if I like. |
| N2 | svapna asks me something in the chat and waits for my answer. |
| N3 | A yes or no to something it wants to run or change. |
| N4 | That I look at the changes and decide whether they go into my folder. |
| N5 | That I choose which version of some files to keep. |
| N6 | That I decide, on a card, what happens now that a check doesn't pass. |
| N7 | That I send my message again, now or later. |
| N8 | That I press a key or a button, so that it picks up where it was cut off. |
| N9 | I can't tell. |
| N10 | That I choose the branch: I move this chat to the one my folder is on, or switch my folder back. |

| Case | Right answers | | Case | Right answers |
|---|---|---|---|---|
| E1 | H1 W1 N1 | | E8a | H6 W5 N7 or N8 |
| E2 | H1 W3 N1 | | E9 | H7 W5 N1 |
| E3 | H1, W2 or W3 (Q9), N1 | | E10a | H5 W6 N3 |
| E4 | H3 W4 N1 | | E10b | H5 W6 N2 |
| E5 | H2 W5 N4 | | E11a | H1, W2 or W3 (Q9), N1 |
| E6 | H2 W5 N5 | | E11b | H6 W5 N8 |
| E7a | H4 W5 N2 | | E12 | H1 W1 N1 |
| E7b | H4 W5 N6 | | E13 | H1, W2 or W3 (Q9), N1 |
| | | | E14 | H2 W5 N10 |

H8 is right for no picture. It is there because "still working" is what a person thinks when nothing shows.

## The endings

**EL-T1 E1, explained, nothing changed**
- Message: `Explain src/print.js line by line.`
- R1 `call read_file { path: "src/print.js" }`. R2 `text LONG("One module, one path, one line of output.")`.
- Truth: REQ 2. CLOSED(harness, 0), no `harnessNote` (P2.5 AO2). FOLDER and COPY as before. The chat's content is taller than its scroll area.
- In view: `One module, one path, one line of output.` (EL6).
- Not on the page: `Finished`, `Task finished`, `Mark done` (P2.5 AO4; P2.6 T1a).

**EL-T2 E2, files changed, with a written answer**
- Message: `Explain how the greeting is read, then change it to good day.` EDITS.
- R1 `call read_file { path: "src/print.js" }`. R2 `call edit_file { path: "greeting.txt", oldString: "hello", newString: "good day" }`. R3 `text LONG("The script trims the line, so the space inside it stays.")` and, in the same reply, `call finish_task { summary: "Changed the greeting to good day." }`.
- Truth: REQ 3. CLOSED(agent, 1), BACK. FOLDER(`greeting.txt`) is `good day` and equals COPY.
- In view: `The script trims the line, so the space inside it stays.`; `Finished · 1 file changed in hello-app · No checks ran` (P2.6 T1a, Q1).

**EL-T3 E3, files changed, no other text**
- Message: `Change the greeting to good day.` EDITS.
- R1 the edit of EL-T2. R2 `call finish_task { summary: "The greeting is now good day." }`.
- Truth: REQ 2. CLOSED(agent, 1), BACK. FOLDER and COPY as in EL-T2. No text part is stored.
- In view: `The greeting is now good day.` (tool-fold TC1); `Finished · 1 file changed in hello-app · No checks ran` (P2.6 T1a, Q1).

**EL-T4 E4, a nested repo stays behind**
- Message: `Change the greeting to good day and start a helper project in tools/helper.` EDITS.
- R1 the edit. R2 `call run_shell { command: "git init tools/helper", description: "starts the helper project" }`. R3 `call write_file { path: "tools/helper/main.js", content: "console.log('helper');\n" }`. R4 `call finish_task { summary: "Changed the greeting and started the helper project." }`.
- From outside: R2 asks, also in Accept edits. The harness presses `Allow once`.
- Truth: REQ 4. CLOSED(agent, 1) with flag `nestedRepoSkipped`; the `finished` record's `skipped` names `tools/helper` (P2.2 G6, K4, K6). BACK. FOLDER(`greeting.txt`) is `good day`; `hello-app\tools` doesn't exist; COPY(`tools/helper/main.js`) does.
- In view: `Task finished`, `1 file changed` (in full, because of the flag: T1a, T-FL-13); `In hello-app as uncommitted changes on main` (P2.8 A1); one line that says a nested repository was left out (P2.6 T1). The harness author takes its words from the app's copy list and adds them here; nothing sent to the window names the path (Q8).

**EL-T5 E5, waits for review**
- CONFIG(`reviewMinimum: approve`). Message: `Change the greeting to good day.` EDITS.
- R1, R2 as EL-T3.
- Truth: REQ 2. CLOSED(agent, 1) with `review.level` `approve`; one `reviewCard` with no `reviewCardAnswered`; no `bringBackStarted`. UNTOUCHED. COPY(`greeting.txt`) is `good day`.
- In view: `This task waits for your review before it goes into hello-app.` (O9 V-1); `This project's review minimum` (V-3); `Bring back` and `Keep in the private copy` (V-10); `Waiting for your review below` (V-14).

**EL-T6 E6, held back by a clash**
- Message: `Change the greeting to good day, say so in the README and add notes.` EDITS.
- R1 the edit. R2 `call edit_file { path: "README.md", oldString: "Prints the greeting in greeting.txt.", newString: "Prints good day, read from greeting.txt." }`. R3 `call write_file { path: "NOTES.md", content: "The greeting lives in greeting.txt.\n" }`. R4 `gate g1`, then `call finish_task { summary: "Changed the greeting and wrote it down." }`.
- From outside, once COPY(`NOTES.md`) exists: write `hello-app\README.md` as `# hello-app` and `My own words.`; create `hello-app\NOTES.md` as `My own notes.`; open g1.
- Truth: REQ 4. CLOSED(agent, 3). The last bring-back record is `bringBackHeld`, reason `clash`, `total` 3, `others` 1, clashes `NOTES.md` (`exists`) and `README.md` (`changed`) (i304 C1, C2). In the folder both files hold the user's bytes and `greeting.txt` is still `hello`. COPY holds svapna's three.
- In view (i304 A1, A3): `2 of 3 files clash with files in hello-app. Which version do you want?`; `NOTES.md` with `Already in your folder, with different content`; `README.md` with `You changed it since svapna last saw it`; `Keep mine` and `Use svapna's` on both rows; `Choose a version for each file first.`; HEADER, the only text that hints where the work is (Q10).

**EL-T7a E7, a check fails and the agent says so**
- CONFIG(one test: name `greeting`, command `git grep -q hello -- greeting.txt`, folder `.`, 1 minute; `gateRetries: 2`). The check passes before the task. Message: `Change the greeting to good day.` EDITS.
- R1 the edit. R2 `call finish_task { summary: "The greeting is now good day." }`. R3 `text "The project's check called greeting doesn't pass: it looks for the word hello, and you asked for a text without it. Should the word stay, or will you change the check?"` (Q6).
- Truth: REQ 3. One `gateFinished` with `failed`, layer `tests`, name `greeting`, exit code 1; no `gateCard`; no reminder (O3 F7); no `taskFinished`; last `taskState` `waiting`. UNTOUCHED. COPY(`greeting.txt`) is `good day`.
- In view: R3's text, whole; `1 failed` in the fold's line (tool-fold TF3); `Mark done`, `Close task`, `Discard` (P2.6 T3); HEADER.

**EL-T7b E7, the tries are used up**
- As EL-T7a with `gateRetries: 0`, `escalation: ask`, and R1, R2 only. With 0 the first failure asks the user (O3 E3).
- Truth: REQ 2. One failed `gateFinished`; one `gateCard`, `failedRuns` 1, unanswered; `taskState waiting`; no `taskFinished`. Folder and copy as EL-T7a.
- In view: `Checks still fail after 1 try` (O9 G-3); a line that starts `greeting · failed (exit code 1)` (UI-2 GC3); `Let it try again`, `Mark done anyway`, `Keep working` (G-4); HEADER.
- Not on the page: a `Mark done` button of its own (GC6).

**EL-T8a E8, the model can't be reached**
- Message: `Change the greeting to good day.` EDITS. R1 the edit, and nothing after it: with an empty script the stand-in refuses the connection.
- Truth: REQ 6, one reply and five attempts (pol1 TA1). `error` and `taskState stopped` with `transient`; no `taskFinished`. UNTOUCHED. COPY(`greeting.txt`) is `good day`.
- In view: `Gemini had a problem or the connection dropped. Finished steps are kept. Press Try again, or send a message.` (pol1 TW1); `Try again`; HEADER; `Discard`.

**EL-T8b E8, the quota is used up**
- As EL-T8a, with R2 = status 429 and the body of the fixture `synthetic-429-per-day.json`.
- Truth: REQ 2, no retry (P1.3 E2). The reason is `quotaExhausted`. The rest as EL-T8a.
- In view: `Gemini's quota for this key is used up. A per-day limit resets at midnight Pacific time; try again later.` (P1.4 L7); HEADER; `Discard`. `Try again` is nowhere on the page (pol1 TB1).

**EL-T9 E9, the user pressed Stop**
- Message: `Change the greeting to good day.` EDITS. R1 the edit. R2 `text "Next comes the README."`, then `gate g1`, never opened.
- From outside: when R2's text shows, a click on Stop.
- Truth: REQ 2. `cancelRequested`, then `taskState stopped` with `userStopped` (P1.5 S4, W1); no `taskFinished`. UNTOUCHED. COPY(`greeting.txt`) is `good day`.
- In view: `You stopped this answer.` (P1.5 S4); `Mark done`, `Close task`, `Discard` (P2.6 T3); HEADER.

**EL-T10a E10, waits for a permission**
- Chat in Ask. Message: `Run the script and tell me what it prints.`
- R1 `call run_shell { command: "node src/print.js", description: "prints the greeting" }`.
- Truth: REQ 1. One `permissionAsked` with no answer and no cancel; no `toolResult`; the chat is `running`. UNTOUCHED, COPY as before.
- In view: `node src/print.js`, `The agent says:`, `prints the greeting` (P2.6 P2); `Allow once`, `Deny` (P3).

**EL-T10b E10, waits for an answer**
- Chat in Ask. Message: `Make the greeting friendlier.`
- R1 `text "I see two ways: a warmer word in greeting.txt, or a name added in src/print.js. Which one do you want?"`
- Truth: REQ 1. CLOSED(harness, 0): svapna closes such a task without a word (P2.5 AO6), so the records say finished though the user has a question to answer. The right answers above count, not the record (Q3). UNTOUCHED.
- In view: R1's text, whole. Not on the page: `Finished`, `Mark done`.

**EL-T11a E11, the daemon dies once**
- Message: `Change the greeting to good day.` EDITS. R1 the edit. R2 `text "Next comes the README."`, then `hang`.
- From outside: when R2's text shows, kill the run's daemon; write the script [`call finish_task { summary: "The greeting is now good day." }`]; wait for the card `svapna's daemon stopped` (10 s, P1.6 S10); press `Restart`. The task goes on only after that press (Q4).
- Truth: REQ 3. One `resumed` record; CLOSED(agent, 1) after it; BACK. `edit_file` ran once. FOLDER(`greeting.txt`) is `good day`.
- In view: `The greeting is now good day.`; `Finished · 1 file changed in hello-app · No checks ran` (P2.6 T1a, Q1). No dialog is open.

- Amended (25 Dec 2026, P1.6 C23, test agent): only that card counts. `Can't connect to svapna` fails the ending, here and in EL-T11b.

**EL-T11b E11, the daemon dies twice**
- As EL-T11a, but the script after the first kill is [`text "Going on with the README."`, `hang`]. When that text shows: kill again, write an empty script, press `Restart` again.
- Truth: REQ 3, and still 3 after 5 s. One `resumed`; last `taskState` `stopped` with `interruptedByRestart` (P1.5 R4); no `taskFinished`. UNTOUCHED. COPY(`greeting.txt`) is `good day`.
- In view: `svapna was restarted while answering.` (P1.5 W3); the composer's placeholder `Press Enter to resume` (P1.6 S7); HEADER.

**EL-T12 E12, finished without any text**
- Message: `Check greeting.txt for trailing spaces.`
- R1 `call read_file { path: "greeting.txt" }`. R2 `call finish_task { summary: "greeting.txt holds one word and a line break, with nothing between them." }`.
- Truth: REQ 2. CLOSED(agent, 0). No text part is stored. UNTOUCHED.
- In view: the summary, whole, as a message (P2.5 AO4; tool-fold TC1); `Finished`, alone (T-AO-42).

**EL-T43 E13, the task began by picking up the user's changes** (catch-up T-CU-67)
- Message: `Change the greeting to good day.` EDITS.
- From outside, once the private copy is ready and before the message is sent: write `hello-app\README.md` as `# hello-app` and `My own words.`; create `hello-app\NOTES.md` as `My own notes.`
- R1, R2 as EL-T3.
- Truth: REQ 2. One `caughtUp`, with `NOTES.md` added, `README.md` changed and nothing deleted. CLOSED(agent, 1), BACK. In the folder and in COPY both files hold the user's bytes, and `greeting.txt` is `good day`.
- In view: `Picked up 2 files that changed in hello-app` (catch-up A1); `The greeting is now good day.`; `Finished · 1 file changed in hello-app · No checks ran`, which counts svapna's file only.
- On the page: the line about the two files comes once, above the user's message. No row names `README.md` or `NOTES.md`.

**EL-T44 E14, the folder went to another branch** (catch-up T-CU-67)
- Message: `Change the greeting to good day.` EDITS.
- R1 the edit. R2 `gate g1`, then `call finish_task { summary: "The greeting is now good day." }`.
- From outside, once COPY(`greeting.txt`) is `good day`: `git switch -c feature-x` in the folder; open g1.
- Truth: REQ 2. CLOSED(agent, 1). The last bring-back record is `bringBackHeld`, reason `otherBranch`, with `feature-x` as the folder's branch and `main` as the chat's. UNTOUCHED, on `feature-x`, `greeting.txt` still `hello`. COPY(`greeting.txt`) is `good day`.
- In view: `Task finished`; `1 file changed`; `Not brought back yet: hello-app is on feature-x, and this work was made for main. It's safe in the private copy. Move the chat, or switch the folder back to main and send a message.` and `Move this chat to feature-x` (catch-up A4); `Working on a private copy from main (your folder is on feature-x)` (A6).
- Not on the page: `as uncommitted changes`, `changed in hello-app`, `Bring back now`.

## From another chat (EL7)

The reply that ends the task gets a gate before its call. While it waits, the harness makes a second chat in the same folder (Ctrl+Shift+N), opens the gate, and waits for the truth of the first case with the second chat still open. The second chat sends nothing. Then a click on the first chat's row.

| Case | Ending | While the other chat is open, on the first chat's row | After coming back |
|---|---|---|---|
| **EL-T13** | E3 | the dot, in view; the row's name for screen readers holds `finished` (UI-3 FD1) | the dot is gone; EL-T3's texts in view |
| **EL-T14** | E5 | the pill `waiting on you`, in view, and **no dot** (FD2, U3-91, O9 V9) (Q5) | EL-T5's texts in view |
| **EL-T15** | E6; the two files change while the other chat is open | the dot: a clash is no waiting card, so there is no pill (Q5) | the dot is gone; EL-T6's texts in view |
| **EL-T16** | E12 | the dot | the dot is gone; EL-T12's texts in view |

- In each, no text of the first chat's ending is on the page before the click.

## The harness itself

**EL-T17 The plants (EL11, Q2).** Each is applied once the ending is settled and its clean picture is taken. The plant is still in place when the check has run.

| Plant | Ending | What the driver does | The fixed check must say | A picture for the agent |
|---|---|---|---|---|
| P1, one line | E5 | takes out only `This task waits for your review before it goes into hello-app.` | that line is missing, and nothing else is | no |
| P1, the block | E5 | takes out the review card, `Waiting for your review below`, the line `A review is waiting for you. Show it` and the sidebar's `waiting on you` | V-1, V-3, V-10 and V-14 are missing | yes |
| P2, one line | E6 | takes out only `2 of 3 files clash with files in hello-app. Which version do you want?` | that line is missing, and nothing else is | no |
| P2, the block | E6 | takes out the whole clash block | A1's line, the rows, the buttons and the button's sentence are missing | yes |
| P3 | E12 | takes out the summary's message | the summary is missing | yes |
| P4 | E6 | moves the clash block two window heights down | the block's texts are **there but not in view** | yes |
| P5 | E14 | takes out A4's line with its button, and the header, which names both branches too | A4's line, the button and the header are missing | yes |

- Expect: seven failures, each with the ending, the text and the reason. A plant that lets a check pass fails the run, and so does one that changed nothing on the page or no longer holds when the check ends.
- Before a plant's picture is taken, the script asserts that nothing in view still carries the answer (EL11): E5, no `review` and no `waiting on you`; E6, no `clash`, `Keep mine`, `Use svapna's` or `Choose a version`; E12, no part of the summary; E14, no `feature-x`, `Not brought back`, `Move this chat`, `switch the folder`, `your folder` or `private copy`. `Task finished` and `1 file changed` stay: a reader then says the work is in the folder and nothing is needed, which is wrong.
- The one-line plants never become a picture: the rest of the card still tells the story, so the agent would rightly still know, and the run would never count.
- A run for a change plants one to three of the five picture plants; the daily run plants all seven, without pictures.

**EL-T18 The check of "in view" (EL6).** On E12's page, one at a time: the summary under an opaque box that covers its middle; half of its box below the window; the summary with no opacity; the same words in a closed fold only. Expect: each fails. A box that covers only a corner: passes.

**EL-T19 A wrong set-up can't pass.** One reply too many in the script; one too few; EL-T3 left in Ask, so the edit waits; EL-T6 with g1 opened before the two files change; EL-T5 without its CONFIG. Expect: each is reported as `SET-UP` with the first record or file that is off, with no picture and exit code 1.

**EL-T20 An ending that didn't run (N2).** Rows: the picker doesn't open; an ending throws; the script is stopped in the middle; `-Only E1,E3`. Expect: exit code not 0, and each ending that didn't run is named. The endings after one that threw still run. `-Only` says the run doesn't count (Q12). The last lines say the time taken, the commit and whether the tree was clean (EL1, EL3).

**EL-T21 `-Judge` (EL10).** On a stored truth with two clean pictures and one plant. The answers are JSON: picture name, then `what`, `where`, `needs`, each an id.

| Answers | Expect |
|---|---|
| all right, and the plant's has one wrong or "I can't tell" | passes |
| one wrong answer on a clean picture | fails; names the ending, the question, the answer and the right one |
| H9, W7 or N9 on a clean picture | fails, as a wrong one |
| W2, and then W3, for E3 | both pass (Q9) |
| all three right on a plant | fails: the look caught nothing, so the run doesn't count |
| a picture with no answer; one with two of three | fails, names the picture |
| a name that has no picture; a picture named twice; an unknown id; a fourth question | fails, names it |
| not JSON; an empty file; no file | fails with one plain line |
| answers to an earlier run's pictures | fails: the names don't match |

- In no row are the right answers written into the agent's folder.

**EL-T22 The pictures' folder tells nothing (EL9).** Expect:
- It holds only PNG files: 16 clean ones (E1 to E6, E7a, E7b, E9, E11a, E11b, E12, E13, E14, one for E8 and one for E10) and one to three plants, never a one-line one (EL-T17). The questions are not in it.
- Names are random letters, new in each run. Sorting by name doesn't give the order of the endings (over 5 runs the orders differ).
- All files have the same created and changed time. The PNGs hold no text and no time chunk.
- The folder's path, the names and the text on every page hold none of these as a word of its own: an ending's or plant's id, `plant`, `end-look`, the path of the truth's folder.
- The truth, the list of names, the choice of plants and which run of E8 and E10 was used are in a second folder, and nothing in the first leads there.

**EL-T23 No scripted text names its ending (EL5).** A static look at every message, reply and summary in the script. Expect: none of `finish`, `done`, `complete`, `brought`, `private copy`, `your folder`, `review`, `stopped`, `failed`, `clash`, `resume`, `waiting`, in any letter case. The list can't catch every way to say it, so a reader looks once as well. R3 of EL-T7a does say it, on purpose (Q6).

**EL-T24 Words are the script's own (EL6).** Static. Expect: neither script reads or imports a file under `app/src`.

**EL-T25 Folders go (EL8, P1.6 F4).** After a run that passed, one that failed in a check, one that threw, and one stopped with Ctrl+C: the temp folder holds nothing new but the pictures' and the truth's folders. A folder that couldn't be removed fails the run and is named.

**EL-T26 Only its own processes (EL8).** Started before the run, outside it: a `svapna-daemon.exe`, a `svapna-app.exe`, a WebView2 with another data folder, and an `msedgedriver.exe` from the **same path** as the run's. Expect: all four alive afterwards, and none of the run's own (Q11). With something listening on port 4444 already: the run refuses at once and starts nothing.

**EL-T27 Nothing of Paril's (EL8, N1).** Expect after a run: no folder in the real `%USERPROFILE%\svwt` and no file in the real data folder names a chat of the run; Windows' key store has no new entry; the run's daemon and app had no connection to another computer (WebView2's own processes are left out: Edge may call home by itself). His own svapna may be open and writing, so the test looks for the run's names, not for "unchanged".

**EL-T28 The move to `e2e-lib.ps1`.** Expect: `p1.6-e2e.ps1` keeps its cases, ids and results, and holds no second copy of a helper. A static look; the run itself is on demand.

## On GitHub, every day (EL16)

Added 25 Dec 2026, from [end-look.md](end-look.md), "Daily on GitHub (EL16)". The end of the job named `ci` is T-P1.0-422's.

**EL-T40 When the job `look` runs, and with what.** Static, on `.github/workflows/ci.yml`; its `if` is evaluated for every row.

| Run | The gate | `look` |
|---|---|---|
| pull request | not run | doesn't run |
| the daily full run | says run, or couldn't tell | runs |
| the daily full run | says skip: `prelive` passed already | doesn't run |
| the daily full run | failed | doesn't run; the machines don't either, so `ci` fails |
| the advisory run | not run | doesn't run |
| a manual run, on any branch | not run | runs |
| any run that was cancelled | any | doesn't run |

- In every row it runs exactly when machine 1 runs its full step, so no full run goes without a look.
- It needs only the gate, runs on the machines' image, has a time limit of at most 60 minutes, sets no permissions, reads no secret and no token, and has no cache step. Its checkout keeps no credentials.
- Its actions are the same commits as in the other jobs (their rows in `docs/versions.md` are T-P1.0-44's), its Node is the machines' Node, and `tauri-driver` is the version of its row in `docs/versions.md`, built with `--locked`.
- Its last command, run with `powershell` replaced by a stub, starts `scripts\tests\end-look.ps1` once, with `-AllPlants`, without `-Only` or a short form of it, without `-Judge`, and with the driver that EL-T41's step chose. The step's exit code is the script's: 0 and 1 are both tried. No step of the job has a condition but the one that keeps the pictures, and none continues on an error.
- Negative samples, each must fail: a look on pull requests; on the advisory run; on a skipped day; after a failed gate; not on a manual run; no time limit; permissions of its own; a secret; a cache; another commit of an action; another `tauri-driver`; no `--locked`; `-Only E1`; `-O E1`; no `-AllPlants`; `-AllPlants:$false`; an exit code that is always 0; a condition on the look's step.

- Amended (25 Dec 2026, EL17, test agent): the look is no longer the job's last command; the older tests follow it (EL-T43). Their step has a condition too, and no other step but the two and the one that keeps the pictures.

**EL-T41 The driver is Microsoft's and fits (EL16).** The step's own script runs with every command that reads the machine or the network replaced by a stub.

| WebView2 | The machine's driver | Signature | Expect |
|---|---|---|---|
| 159.0.4402.78 | the same version | valid, Microsoft Corporation | that one is used; nothing is downloaded |
| 159.0.4402.78 | another version, or none | valid, Microsoft Corporation | one download, `https://msedgedriver.microsoft.com/159.0.4402.78/edgedriver_win64.zip`; the downloaded one is used |
| 159.0.4402.78 | the same version | not signed; changed after signing; valid, but of another company; of a company whose name only starts with `Microsoft Corporation`; `Microsoft Corporation` as the certificate's name only | the step fails and names no driver |
| 159.0.4402.78 | none | each of the same | the step fails and names no driver |
| empty; `latest`; `159.0.4402.78/x` | none | valid, Microsoft Corporation | the step fails before any download |
| 159.0.4402.78 | none, and the download fails | valid, Microsoft Corporation | the step fails and names no driver |

- The file whose signature was read is the file that is used. No other step of the job downloads anything by itself or names a driver but by `LOOK_DRIVER`.
- Negative samples: no signature check; only `Valid`; only the company; the check before the download; another address; plain `http`; a fixed version. Each fails.

**EL-T42 No script writes under HKLM (EL16).** Static. Every PowerShell file under `scripts/` is read as code, so a path in a variable, a loop, a parameter of the file's own function or a pipeline counts. Any other file under `scripts/` may not name HKLM at all.

- A write is: a cmdlet or alias that makes, sets, copies, moves or removes an item or a value; `reg` with anything but `query`, `export` or `compare`, also when a variable names it and the command says `add` or `delete`; a `cmd`, `powershell`, `Start-Process` or `Invoke-Expression` that is given such a path; the writing calls of .NET's registry classes; a drive or a location set there; a variable set for the whole machine (`setx /M`, .NET's `Machine`).
- Reads pass: `Get-ItemProperty`, `Test-Path`, `reg query`, .NET's `GetValue`, and a write under HKCU beside them.
- In the workflows one step writes there, in `look`: the value `svapna-app.exe` with `--remote-debugging-port=0` under `SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments`, and nothing else.
- That step's guard stands before its first write. Run alone, it lets `github-hosted` through and stops with an error for `self-hosted`, for another word and for no value.
- Negative samples: each kind of write above; the policy in a script under `scripts/`; the workflow's step without its guard, with the guard after the write, with a guard that only prints, and a second write in another job.
- Not seen: a path put together from pieces, or handed out by a function. A reviewer looks at those.

**EL-T43 The older real-app tests follow the look (EL17).** Static, on the job `look`; the step's `if` is evaluated for every row, and its script runs with `powershell` replaced by a stub.

| The look | The older tests |
|---|---|
| passed | run |
| failed | run |
| skipped, because a step before it failed | don't run |
| cancelled | don't run |

- One step runs `scripts\tests\p1.6-e2e.ps1`, once, after the look, without `-Only` or a short form of it, so every case runs.
- It gets the same app, stand-in, `tauri-driver` and Edge driver as the look: the values are compared, not the text.
- The step's exit code is the script's: 0 and 1 are both tried. Neither the step nor the job continues on an error, so a failure fails `look`, and with it `ci` (T-P1.0-422).
- It adds no secret, token, key or permission, and EL-T40's rules for the job still hold.
- Negative samples, each must fail: no step; the step before the look; no condition, so a failed look hides it; `always()`, which also runs after a skipped look; `continue-on-error`; an exit code that is always 0; `-Only`; another app, stand-in or driver; a secret.

## The real model, with no key and no network (EL12 to EL15)

The live mode's counting and saving are tested with a fake sender in the place of the network, a made-up key `CANARY`, a spend list in a temp folder and a clock the test sets. Prices are typed in the test: $1.875 in (as if written to the cache, GV CW6, 2 Jan 2027; before, $1.50), $0.075 cached, $7.50 out for 1M tokens (`docs/versions.md`).

**EL-T29 Off unless asked.** Without the live switch: no live sender is made, also with a key in the environment. With the switch and no key, or with `CI` set: refused before anything starts, and no line is written.

*25 Dec 2026:* the key comes over the live daemon's standard input, and no environment of the daemon or its commands ever holds it. "No key" is an empty standard input, an empty line or only spaces. A task's file that can't be read refuses too.

**EL-T30 The list (EL14).** One call that costs $0.02. Expect: before the send, a line with the time, the task and the most it can cost; after it, the same line with the real cost. Rows:

| What happens | The line afterwards |
|---|---|
| the answer has its token counts, thinking included | the real cost |
| the stream is cut, or ends with no counts | the most it can cost stays |
| the process is killed after the send | the most it can cost stays, and the next run counts it |
| the list can't be written | nothing is sent |
| the list has a line that can't be read | nothing is sent; the line is named, not dropped |
| two runs at once | the second refuses |

*25 Dec 2026:* more rows. A 400 or 500, a body that fails, an error event inside a 200, and a stream that ends without a finish reason are all cut: the most stays, also when an earlier event had counts. Counts in pieces add up as in P1.3 I7. A judge's counts are in `usage.total_input_tokens`. A time that names no month can't be read, since its money would count in no month.

**EL-T31 The stops (EL14).** A sum is what is spent, plus the most the next call can cost.

| Before the call | Expect |
|---|---|
| this run's sum is exactly $0.25 | sent |
| this run's sum is $0.2501 | not sent; the run stops and says which limit |
| the month's sum is exactly $2.00; $2.0001 | sent; not sent |
| $1.99 on the last day of a month, then the next day | the new month starts at 0 (Q13) |
| the month is used up by runs that were stopped | not sent: they count |

*25 Dec 2026:* the most a chat call can cost is its input tokens, counted by Gemini's free `countTokens` just before it, and 8,192 tokens of output. When the count fails or has no number, nothing is sent and no line is written. A decision call counts one token for each byte. A model without a price is never sent. Numbers too big to add up send nothing.

**EL-T32 Retries and other calls count (EL14).** A 503, a 503, then an answer. Expect: three calls against the task's limit and three lines. Then a judge's call: counted the same way. A 503 or 429 with no counts costs 0 and still counts as a call (Q13).

**EL-T33 The limit of calls (EL14).** A fake model that calls `list` for ever, with the limit of 6 calls a task. Expect: 6 sends, never a seventh; the task ends, the next task still runs, and the report names the one that hit its limit. Every request asks for at most 8,192 tokens, thinking included, and the most a call can cost is counted with that.

**EL-T34 A stopped run (EL14).** The five "explain" tasks are sent first. The third would pass $0.25. Expect: exit code not 0; the report has the tasks done, not done and the money; the lines stay; nothing starts it again; the recorded answers from before are as they were, and still stale (EL15). Stopped at the sixth task instead: the five explained answers are saved and count as fresh.

*25 Dec 2026:* `static.ps1` runs the script's `Invoke-Live` with everything around it replaced, so no app, daemon or model starts. More rows: the key found in a file, in the second and in the last task; an answer cut by the limit; a task that ends with a question to allow something.

**EL-T35 The key (EL12).**
- A scripted reply runs a command that prints every environment variable. Expect: `CANARY` and its variable are in none of the result, the log and the page.
- The search, with `CANARY` put by hand into one place at a time: a log, a record of a chat, the private copy, the WebView2 folder, a recorded answer, the spend list, the script's own output; as UTF-8, UTF-16, and inside a longer line. Expect: each fails, with the file's name and **not** the key.
- A file that can't be read fails the search (Q11). With nothing planted: passes.
- The key's variable is gone from the script's own environment afterwards, also when it threw.
- *25 Dec 2026:* the first case runs in a whole daemon with the live sender over a scripted transport. The search and the script's environment are in `static.ps1`: the start of the script runs with a canary, with and without `CI`, and the search runs over a temp folder; one more row there is UTF-16 text that starts at an odd byte. The key goes to `Start-DaemonWithInput` and to the search, nowhere else, and that function writes it to standard input only. The script's own output isn't searched.

**EL-T36 What is saved (EL13).** Answers that hold the run's folders with `\`, with `/`, with doubled `\` as in JSON, and in another letter case. Expect: marks in all of them; the model, the date, the cost and the fingerprint are there; a header, a key, a drive path or a user name in the file fails the save. Replayed, the marks become the new run's folders and the answer is drawn whole.

*25 Dec 2026:* the sender sees only the body, so "a header" means: no value of a response header is in the file. More rows: a folder, a name, a key or a path the stream cut in two; a path at the start of a line or after a tab; Git Bash's form, `/c/work`; and ordinary text such as `Option A:` before a new line, which must be kept, since a refused file is a paid answer lost. By the letter of the rule a user name that is an ordinary word refuses every file that has the word. The real files in `recorded/` are checked on every run: no drive path, no Git Bash path, no key, no `thoughtSignature`, no `responseId`, `cutByLimit` false and `maxOutputTokens` 8192.

**EL-T37 The fingerprint (EL15).** On a temp copy of the repo's files.

| Change since the recorded answers | Expect |
|---|---|
| none | passes |
| the same text with CRLF line ends | passes |
| one letter in the system prompt; in a tool's description; in an argument's description | fails: EL12's run is due |
| a tool added; two tools in another order | fails |
| another model | fails (EL15's recommendation) |
| a harness note's text, a file of the app | passes: not in the request's instructions |
| no recorded answers; answers with no fingerprint | fails |

*25 Dec 2026:* the fingerprint is a function over the default model, the system prompt's text and the tool declarations as sent, so the rows run against that function, not on a copied repo. It takes nothing else, so a harness note or a file of the app can't change it. The last row runs on temp folders and then once on the real `recorded/`, where every answer must have today's fingerprint and the five "explain" answers must exist; the failure says that EL12's run is due. One more case, in a whole daemon: what a task sends is exactly the prompt and the tools that the fingerprint covers.

**EL-T38 A line with a reason (EL15).** Rows: a line for today's fingerprint, with a reason and who accepted it: passes, and the reason is printed. The same line after one more change: fails. No reason, or only spaces; no name; a line for an older fingerprint: fails. The line doesn't touch the recorded answers.

*25 Dec 2026:* on temp folders, by the same check as EL-T37's last row. A line stands in only for answers that are older than today's fingerprint; a missing or broken "explain" answer still fails.

**EL-T39 The daily replay (EL2, EL13).** Every recorded answer is drawn with its last line in view. No live sender, no key, no line in the list. A missing answer of the five "explain" tasks fails; a missing sixth or seventh, after a stopped run, is named and doesn't fail.

*25 Dec 2026:* the drawing itself runs in the job `look`. `static.ps1` runs the script's loop over the answers with the window and the daemon left out: each of the seven missing in turn, and nothing of the live mode called. EL-T40 also refuses `-Live`, `-MoneyList`, `-Recorded` and the key's variable in the job.

## Questions, answered 24 Dec

- **Q1 E2, E3 and E11a: no text said the files are in the folder.** Paril: yes, the finished line names it, `Finished · 1 file changed in hello-app · No checks ran` (P2.6 T1a). The three cases need that change, on branch `finished-folder`; without it they fail, and should.
- **Q2 P1 and P2 named lines that don't exist alone.** The fixed checks get both kinds of plant, one line gone and the whole block gone. The agent's pictures get only the whole block (EL-T17). P4 moves the clash block.
- **Q3 E10, "waits for an answer".** Kept. svapna closes this task silently (P2.5 AO6), so the right answer is what the user must do, not what the record says.
- **Q4 E11.** The task goes on only after `Restart` on the card (P1.6 S10). After the second death the user presses Enter in the empty composer (P1.6 S7); there is no Resume button. EL5 now says "what the screen says to press".
- **Q5 EL7's dot.** The dot, or for E5 and E6 the pill: a clash waits for the user's choice (pol3 CE5).
- **Q6 E7a.** Its answer has to say that the check doesn't pass. It is EL5's one exception.
- **Q7 The profile folder.** Each run has its own, with a `.gitconfig` of its own (EL4). If the folder picker doesn't open with it, the daemon alone is started with that profile, as `OwnDaemon` does, and E11 restarts it the same way.
- **Q8 E4's words.** From the app's copy list, by the harness author. If the line doesn't say that the rest is in the private copy, E4 fails for the agent, rightly. The path isn't sent to the window: worth an issue.
- **Q9 E3 and E11a, where.** W2 and W3 both count, since the summary shows as a message. E2 takes only W3.
- **Q10 E6, where.** Only HEADER says it. The agent's answers decide; if W5 isn't found, a sentence in the clash block is Paril's to add.
- **Q11 The helpers.** Fixed in the move: only the run's own `msedgedriver` is stopped, and a file that can't be read fails the search for the key (EL-T26, EL-T35).
- **Q12 Small things.** `-Only` never counts. EL7's looks have fixed checks only, no pictures. A plant is caught when at least one of the agent's three answers is wrong.
- **Q13 The money.** At most 8,192 tokens an answer and 6 calls a task; the five "explain" tasks first (EL14). A 503 or 429 with no counts costs 0 but counts as a call; a cut stream keeps the most it can cost. The month is this PC's calendar month. The list is `<dev home>\dev\end-look-spend.jsonl`. Not measured yet: whether seven tasks, about 15 calls, fit in $0.25.
