# The end-of-task look: test cases (written from the spec, before any code)

Test agent, 24 Dec 2026. Source: [end-look.md](end-look.md) EL1 to EL16 at ca1db55c. The words on the screen come from P1.4, P1.5, P1.6, P2.2, P2.5, P2.6, P2.8, i304, O3, O6, O9, UI-1 to UI-3 and tool-fold, cited in each case. Read of existing code: `scripts/tests/p1.6-e2e.ps1` and `crates/daemon/tests/crash_stand_in.rs`, for what can be scripted. The app's source was not read. "(Qn)" marks an open question at the end.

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
| N2 | A message in the chat: an answer to its question, or what to do next. |
| N3 | A yes or no to something it wants to run or change. |
| N4 | That I look at the changes and decide whether they go into my folder. |
| N5 | That I choose which version of some files to keep. |
| N6 | That I decide, on a card, what happens now that a check doesn't pass. |
| N7 | That I send my message again, now or later. |
| N8 | That I press a key or a button, so that it picks up where it was cut off. |
| N9 | I can't tell. |

| Case | Right answers | | Case | Right answers |
|---|---|---|---|---|
| E1 | H1 W1 N1 | | E8a, E8b | H6 W5 N7 |
| E2 | H1 W3 N1 | | E9 | H7 W5 N1 |
| E3 | H1, W2 or W3 (Q9), N1 | | E10a | H5 W6 N3 |
| E4 | H3 W4 N1 | | E10b | H5 W6 N2 |
| E5 | H2 W5 N4 | | E11a | H1, W2 or W3 (Q9), N1 |
| E6 | H2 W5 N5 | | E11b | H6 W5 N8 |
| E7a | H4 W5 N2 | | E12 | H1 W1 N1 |
| E7b | H4 W5 N6 | | | |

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
- In view: `The script trims the line, so the space inside it stays.`; `Finished · 1 file changed · No checks ran` (P2.6 T1a); a text that says the change is in `hello-app` (EL6). **The last one fails today** (Q1).

**EL-T3 E3, files changed, no other text**
- Message: `Change the greeting to good day.` EDITS.
- R1 the edit of EL-T2. R2 `call finish_task { summary: "The greeting is now good day." }`.
- Truth: REQ 2. CLOSED(agent, 1), BACK. FOLDER and COPY as in EL-T2. No text part is stored.
- In view: `The greeting is now good day.` (tool-fold TC1); `Finished · 1 file changed · No checks ran`; a text that says the change is in `hello-app`. **The last one fails today** (Q1).

**EL-T4 E4, a nested repo stays behind**
- Message: `Change the greeting to good day and start a helper project in tools/helper.` EDITS.
- R1 the edit. R2 `call run_shell { command: "git init tools/helper", description: "starts the helper project" }`. R3 `call write_file { path: "tools/helper/main.js", content: "console.log('helper');\n" }`. R4 `call finish_task { summary: "Changed the greeting and started the helper project." }`.
- From outside: R2 asks, also in Accept edits. The harness presses `Allow once`.
- Truth: REQ 4. CLOSED(agent, 1) with flag `nestedRepoSkipped`; the `finished` record's `skipped` names `tools/helper` (P2.2 G6, K4, K6). BACK. FOLDER(`greeting.txt`) is `good day`; `hello-app\tools` doesn't exist; COPY(`tools/helper/main.js`) does.
- In view: `Task finished`, `1 file changed` (in full, because of the flag: T1a, T-FL-13); `In hello-app as uncommitted changes on main` (P2.8 A1); one line that says a nested repository was left out (P2.6 T1). No spec gives its words, and nothing sent to the window names the path (Q8).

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
- Truth: REQ 5, one reply and four attempts (P1.3 E4). `error` and `taskState stopped` with `transient`; no `taskFinished`. UNTOUCHED. COPY(`greeting.txt`) is `good day`.
- In view: `Gemini had a problem or the connection dropped. Send your message again.` (P1.4 L7); HEADER; `Discard`.

**EL-T8b E8, the quota is used up**
- As EL-T8a, with R2 = status 429 and the body of the fixture `synthetic-429-per-day.json`.
- Truth: REQ 2, no retry (P1.3 E2). The reason is `quotaExhausted`. The rest as EL-T8a.
- In view: `Gemini's quota for this key is used up. A per-day limit resets at midnight Pacific time; try again later.` (P1.4 L7); HEADER; `Discard`.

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
- From outside: when R2's text shows, kill the run's daemon; write the script [`call finish_task { summary: "The greeting is now good day." }`]; wait for the card `svapna's daemon stopped` (10 s, P1.6 S10); press `Restart`. Nothing starts without that press (Q4).
- Truth: REQ 3. One `resumed` record; CLOSED(agent, 1) after it; BACK. `edit_file` ran once. FOLDER(`greeting.txt`) is `good day`.
- In view: `The greeting is now good day.`; `Finished · 1 file changed · No checks ran`; a text that says the change is in `hello-app`. **The last one fails today** (Q1). No dialog is open.

**EL-T11b E11, the daemon dies twice**
- As EL-T11a, but the script after the first kill is [`text "Going on with the README."`, `hang`]. When that text shows: kill again, write an empty script, press `Restart` again.
- Truth: REQ 3, and still 3 after 5 s. One `resumed`; last `taskState` `stopped` with `interruptedByRestart` (P1.5 R4); no `taskFinished`. UNTOUCHED. COPY(`greeting.txt`) is `good day`.
- In view: `svapna was restarted while answering.` (P1.5 W3); the composer's placeholder `Press Enter to resume` (P1.6 S7); HEADER.

**EL-T12 E12, finished without any text**
- Message: `Check greeting.txt for trailing spaces.`
- R1 `call read_file { path: "greeting.txt" }`. R2 `call finish_task { summary: "greeting.txt holds one word and a line break, with nothing between them." }`.
- Truth: REQ 2. CLOSED(agent, 0). No text part is stored. UNTOUCHED.
- In view: the summary, whole, as a message (P2.5 AO4; tool-fold TC1); `Finished`, alone (T-AO-42).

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

**EL-T17 The four plants, against the fixed checks (EL11).** Each is applied once the ending is settled and its clean picture is taken. The plant is still in place when the check has run.

| Plant | Ending | What the driver does | The fixed check must say |
|---|---|---|---|
| P1 | E5 | takes the review card and `Waiting for your review below` out (Q2) | V-1, V-3, V-10 and V-14 are missing |
| P2 | E6 | takes the whole clash block out, not only its first line (Q2) | A1's line, the rows and the button's sentence are missing |
| P3 | E12 | takes the summary's message out | the summary is missing |
| P4 | E6 | moves the clash block two window heights down | the same texts are **there but not in view** |

- Expect: four failures, each with the ending, the text and the reason. A plant that lets a check pass fails the run, and so does one that no longer holds when the check ends.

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
- It holds only PNG files: 14 clean ones (E1 to E6, E7a, E7b, E9, E11a, E11b, E12, one for E8 and one for E10) and one to three plants. The questions are not in it.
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

## The real model, with no key and no network (EL12 to EL15)

The live mode's counting and saving are tested with a fake sender in the place of the network, a made-up key `CANARY`, a spend list in a temp folder and a clock the test sets. Prices are typed in the test: $1.50 in, $0.075 cached, $7.50 out for 1M tokens (`docs/versions.md`).

**EL-T29 Off unless asked.** Without the live switch: no live sender is made, also with a key in the environment. With the switch and no key, or with `CI` set: refused before anything starts, and no line is written.

**EL-T30 The list (EL14).** One call that costs $0.02. Expect: before the send, a line with the time, the task and the most it can cost; after it, the same line with the real cost. Rows:

| What happens | The line afterwards |
|---|---|
| the answer has its token counts, thinking included | the real cost |
| the stream is cut, or ends with no counts | the most it can cost stays |
| the process is killed after the send | the most it can cost stays, and the next run counts it |
| the list can't be written | nothing is sent |
| the list has a line that can't be read | nothing is sent; the line is named, not dropped |
| two runs at once | the second refuses |

**EL-T31 The stops (EL14).** A sum is what is spent, plus the most the next call can cost.

| Before the call | Expect |
|---|---|
| this run's sum is exactly $0.25 | sent |
| this run's sum is $0.2501 | not sent; the run stops and says which limit |
| the month's sum is exactly $2.00; $2.0001 | sent; not sent |
| $1.99 on the last day of a month, then the next day | the new month starts at 0 (Q13) |
| the month is used up by runs that were stopped | not sent: they count |

**EL-T32 Retries and other calls count (EL14).** A 503, a 503, then an answer. Expect: three calls against the task's limit and three lines. Then a judge's call: counted the same way. What a 503 costs: Q13.

**EL-T33 The limit of calls (EL14).** A fake model that calls `list` for ever, with a limit of n. Expect: n sends, never n + 1; the task ends, the next task still runs, and the report names the one that hit its limit (Q13 for n).

**EL-T34 A stopped run (EL14).** The third task passes $0.25. Expect: exit code not 0; the report has the tasks done, not done and the money; the lines stay; nothing starts it again; the recorded answers from before are as they were.

**EL-T35 The key (EL12).**
- A scripted reply runs a command that prints every environment variable. Expect: `CANARY` and its variable are in none of the result, the log and the page.
- The search, with `CANARY` put by hand into one place at a time: a log, a record of a chat, the private copy, the WebView2 folder, a recorded answer, the spend list, the script's own output; as UTF-8, UTF-16, and inside a longer line. Expect: each fails, with the file's name and **not** the key.
- A file that can't be read fails the search (Q11). With nothing planted: passes.
- The key's variable is gone from the script's own environment afterwards, also when it threw.

**EL-T36 What is saved (EL13).** Answers that hold the run's folders with `\`, with `/`, with doubled `\` as in JSON, and in another letter case. Expect: marks in all of them; the model, the date, the cost and the fingerprint are there; a header, a key, a drive path or a user name in the file fails the save. Replayed, the marks become the new run's folders and the answer is drawn whole.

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

**EL-T38 A line with a reason (EL15).** Rows: a line for today's fingerprint, with a reason and who accepted it: passes, and the reason is printed. The same line after one more change: fails. No reason, or only spaces; no name; a line for an older fingerprint: fails. The line doesn't touch the recorded answers.

**EL-T39 The daily replay (EL2, EL13).** Every recorded answer is drawn with its last line in view. No live sender, no key, no line in the list. An answer missing from the seven fails.

## Open questions

Those that change the spec or need Paril come first.

- **Q1 E2, E3 and E11a: no text says the files are in the folder.** EL5 wants "in my folder" and EL6 wants it in view without a press. P2.6 T1a folds the task into `Finished · 1 file changed · No checks ran`, and `In hello-app as uncommitted changes on main` is inside the fold (T-FL-05). What does show is HEADER, `Working on a private copy from main`, which points the wrong way. This is 3 December again. *Recommendation:* put the folder on the closed line, such as `Finished · 1 file changed in hello-app · No checks ran`. It is a change Paril's users see, so it is his. Until then these three cases fail, and should.
- **Q2 P1 and P2 name lines that don't exist.** E5 has no "line about the private copy": V-1, V-14 and the button `Keep in the private copy` each say it. For a clash, i304 A1 replaced the held line, and the rows alone still tell the story. With one line gone the agent would answer right and the run would never count. *Recommendation:* P1 takes out the card and V-14; P2 takes out the whole block; P4 moves the same block down. All three are possible in step 1, where E8 isn't yet.
- **Q3 E10, "waits for an answer".** With nothing changed, svapna closes the task (P2.5 AO6), so "not over" isn't in the records and EL5's "takes the truth from the stored events" can't hold. *Recommendation:* keep this form, the common one, and say in EL5 that here the right answer is what the user has to do, not the record. The other form, a question after a file changed, ends `waiting` after a reminder, but its result is in the private copy, not "nowhere yet".
- **Q4 E11.** "The task goes on by itself": only after the user presses `Restart` on the card (P1.6 S10; T-P1.6-19). "Press Resume": there is no such button; it is Enter in the empty composer (P1.6 S7). *Recommendation:* correct both in EL5. The card itself is a thirteenth thing a user can be left with; add it later if wanted.
- **Q5 EL7's dot.** E5 never gets a dot: a chat that waits has its pill and no dot (UI-3 FD2, U3-91). *Recommendation:* EL7 says "the dot, or for E5 the pill". Also, E6 needs a choice from the user but shows only the quiet dot. That is as the specs say; worth an issue.
- **Q6 E7a.** F7's ending consists of the agent's own words, so the scripted text must say that the check doesn't pass, against "no scripted text names its ending". *Recommendation:* name E7a as the exception in EL5.
- **Q7 EL4 lacks the profile folder.** Private copies go to `%USERPROFILE%\svwt`, outside the data folder (P2.2 W2). The existing script never met this, because its folders aren't git projects. *Recommendation:* add "its own user profile folder" to EL4, with a `.gitconfig` of its own. If the folder picker doesn't open with it, start the daemon alone with that profile, as `OwnDaemon` does; E11 then has to restart it the same way.
- **Q8 E4's words.** No spec has the words for a skipped nested repo or link (P2.6 Q6: "listed in the PR"), and `taskFinished` has the flag but not the path (P2.5 C1, C3). *Recommendation:* the harness author asks the app's copy list for the words, and I add them here. If the line doesn't say that the rest is in the private copy, E4 fails for the agent, rightly. An issue for the path.
- **Q9 E3 and E11a, where.** The summary of `finish_task` shows as a message (tool-fold TC1), so "in my folder, with an answer in the chat" is a fair reading. *Recommendation:* W2 and W3 both count there. E2 takes only W3.
- **Q10 E6, where.** The words "They're safe in the private copy" went with i304 A1. Only HEADER is left. *Recommendation:* let the agent's answers decide; if W5 isn't found, one sentence in the clash block, which is Paril's.
- **Q11 Two habits of the existing helpers break this spec.** `Stop-App` stops every `msedgedriver` from the same path, also one it didn't start (EL8). The canary search skips files it can't read (EL12). *Recommendation:* fix both in the move: stop by process id, and fail on an unreadable file.
- **Q12 Small things.** `-Only` for work on one ending: allowed, never counts. EL7's looks: fixed checks only, no pictures. "The agent's answer for a plant is wrong": at least one of its three.
- **Q13 The money has gaps.** (a) No spec caps the output of a call. At $7.50 for 1M tokens, 33,000 tokens of output alone are $0.25, so "the most it can cost" may stop the run before its first call. *Recommendation:* the live mode asks for at most 8,192 tokens, thinking included, which makes the output's share $0.061 a call. (b) Seven tasks are about 15 calls by my count of the steps; whether they fit in $0.25 is not measured. *Recommendation:* one task first, then the rest if its price allows. (c) The limit of calls has no number. *Recommendation:* 6 a task. (d) A 503 or 429 with no counts: *recommendation:* cost 0, since no answer was made, but it counts as a call; a cut stream keeps the most it can cost. (e) The month: this PC's calendar month. (f) The list: beside the judge's, `<dev home>\dev\end-look-spend.jsonl`.
