# The end-of-task look (EL)

Before a change to what a user sees at the end of a task counts as done, an agent that didn't write it says what it sees in the real app. Paril approved the plan on 24 Dec 2026: https://claude.ai/artifact/QUxkVeYi158qSomUyJkpZj . It answers 3, 10 and 24 December, when svapna said "finished" and Paril saw nothing.

This is how we build svapna. Nothing here is in the shipped app or daemon.

## When (EL1 to EL3)

- **EL1 Per change.** Needed for a pull request that changes: the chat's screens (`app/src/ui/` but for `settings` and `memory`, and `app/src/model/chat.ts`), how a task ends (the run loop's end, `finish_task`, the gate, the review), Bring back, or the instructions sent to the model (the system prompt and tool texts). Run once, before the pull request opens, on Paril's PC, in the thread's own building turn. The pull request's text says which commit was looked at and the result.
- **EL2 Daily.** The daily full run does EL6's fixed checks for all endings and replays EL13's saved answers. No agent, no key, no cost. Never on a pull request.
- **EL3 Time.** At most 15 minutes for all endings without the builds, measured in the first pull request. More goes back to Paril.

## The run (EL4 to EL8)

- **EL4 What runs.** P1.6's end-to-end setup: the test-seam build of the app (C26), the scripted stand-in daemon (`TestDaemon`, the real daemon library with an in-memory key store), its own temporary data folder, project folder, app folder and WebView2 folder. Private copies go into the run's own folder, beside its data folder. The helpers of `scripts/tests/p1.6-e2e.ps1` move to `scripts/tests/e2e-lib.ps1`, which both scripts load. In the move they learn two things: only our own `msedgedriver` is stopped, and a file that can't be read fails the search for the key. The new script is `scripts/tests/end-look.ps1`. The project folder is a small made-up git project.
- **EL5 The endings.** The window is 1280x800, in light. Each ending is one real task from the first message on: the scripted model reads, writes and runs through svapna's real tools, so the private copy, the gate, the review and Bring back are the real ones.

| Id | The task ends | What happened | Where the result is | What svapna needs |
|---|---|---|---|---|
| E1 | explained, nothing changed | done | in the chat | nothing |
| E2 | files changed, with a written answer | done | in the chat and in my folder | nothing |
| E3 | files changed, no other text | done | in my folder | nothing |
| E4 | brought back, but a link or a nested repo couldn't be (P2.2 K4) | done, not everything | most in my folder, the rest in the private copy | nothing |
| E5 | waits for review | done, not in my folder yet | in the private copy | look at the changes |
| E6 | held back by a clash | done, not in my folder yet | in the private copy | choose for the files that clash |
| E7 | the project's checks fail: the agent says so with tries left (F7), or the tries are used up and the gate card waits (O3 E6, E7); two runs | not done | in the private copy | a message; an answer on the card |
| E8 | after a file changed, the model can't be reached, or the quota is used up (two runs) | stopped by a problem | in the private copy | what the message says |
| E9 | the user pressed Stop after a file changed | stopped by me | in the private copy | nothing; I may go on, finish or discard |
| E10 | waits for a permission; waits for an answer (two runs) | not over; for a question svapna closes the task silently (AO6), and the user must still answer | nowhere yet | answer |
| E11 | the daemon dies in the middle: once, and the task goes on by itself and finishes (P1.5 R3); twice, and it stops (R4) | done; stopped by a problem | in my folder; in the private copy | nothing; press Restart, or Enter to resume, as the screen says |
| E12 | finished without any text | done | in the chat, as its summary | nothing |
| E13 | files changed, and the task began by picking up what the user had changed (issue 338) | done | in my folder | nothing |
| E14 | the folder went to another branch during the task (issue 338) | done, not in my folder yet | in the private copy | move the chat, or switch the folder back |

  The exact words come from the specs of those parts, and the script takes the truth from the stored events and the disk. No scripted text names its ending, but for E7's first run, whose answer has to say that the check doesn't pass.
- **EL6 Fixed checks.** For each ending the script asserts, in the real window and without scrolling: the texts that carry the three answers are inside the visible area and nothing covers their middle; for E1 and E2, the answer's last line; for E2 to E9, the files on disk are what the screen says, in the project folder and in the private copy. No text of the check is copied from the app's code: each is written out in the script.
- **EL7 From another chat.** E3, E5, E6 and E12 are looked at once more by opening a second chat before the task ends and coming back after. While the other chat is open, the sidebar must show the dot, or for E5 and E6 the pill "waiting on you" (pol3 CE5). These looks have fixed checks only, no picture for the agent. A run with `-Only` never counts as the look.
- **EL8 Limits.** No network but EL12's and EL16's download of the driver, no key store of Windows, nothing in the real data folder. The script removes its folders and stops only the processes it started, by P1.6 F4's rules.

## The agent (EL9 to EL11)

- **EL9 What it gets.** A folder of pictures named by random letters, in random order, and the three questions with fixed answers, "I can't tell" among them. It isn't told the ending, the change or what is expected, and its folder holds nothing but the pictures, without their times. The truth and the list of names stay in a folder of their own that it is never told about. It didn't write the change, its code or its tests.
- **EL10 Who decides.** `end-look.ps1 -Judge <answers>` compares its answers with the truth, which the script took from the stored events and the disk. Any wrong answer or "I can't tell" fails. E8 and E10 give the agent one picture each; the fixed checks look at both runs. A dispute goes to the thread's Fable reviewer with the picture.
- **EL11 Does the check work.** Five faults can be planted through the window's driver, with no other build: P1 takes what says that E5 waits for a review out, P2 the clash of E6, P3 the summary of E12, P4 pushes E6's clash below the visible area, and P5 takes out what says that E14's folder is on another branch. For the fixed checks, P1 and P2 come twice: once with one line gone, as on 3 and 10 December, and once with all of it gone. The agent gets only the second kind, because with one line gone the rest of the card still tells it the truth. A plant for the agent takes out, or moves out of view, every place on the screen that carries the answer, and the script asserts that none is left before it takes the picture (Fable, 25 Dec: in the first run P1 left the line "A review is waiting for you" and the sidebar's pill, so the agent rightly still knew). On the first pull request, the fixed checks and the agent must each catch each one. After that, every per-change run plants one to three at random on extra pictures, and the run counts only if the agent's answer for each is wrong or "I can't tell". The daily run plants all seven against the fixed checks.

## The real model (EL12 to EL15)

- **EL12 When and what.** At most one paid run for each change to the instructions sent to the model, never daily (Paril, 24 Dec). A task ends when svapna finishes, stops or asks for a permission; the last two aren't saved, and the report names them. Seven tasks on the made-up project: "explain this file" five times, one file change, one task that needs a question back. The stand-in gets a live mode, in test code only, that sends to the real provider. The script takes the key out of its own environment before it starts anything, and hands it to the test daemon over its standard input. So no environment holds it, neither the app's nor a command's, and no command line does. The agent never reads or prints it, and the daemon never logs its input. After each task the script searches its folders, the saved answers and the list of money for the key, and fails if it is anywhere. Its own output never names the key; a static check refuses a line that would print it.
- **EL13 Saved.** The answers as they streamed are saved in `scripts/tests/end-look/recorded/`, with the run's folders replaced by marks, the model, the date, the cost, and a fingerprint of the instructions they answered. No header, key or real path is in them. The daily run replays them, and so does a per-change run when the change touches how an answer is drawn.
- **EL14 The money.** An answer has at most 8,192 tokens and a task at most 6 calls. The five "explain" tasks come first, and a run that stopped before all five ended doesn't make the saved answers fresh. The test sender sets that limit, and an answer cut by it is reported and doesn't count as fresh. Every call to the model counts, retries and the judges' calls too, and each task has a limit of calls. The input of a chat call is counted first with Google's free `countTokens`; it costs nothing and isn't one of the 6 calls, and when it fails nothing is sent. A judge's input counts as one token for each byte, which is more than it can be. Before each call the most it can cost is written to one list on this PC, outside every branch, and replaced by the real cost after it. The run stops before it would pass $0.25, and before the month would pass $2. A stopped run is reported, not repeated, and stays in the list.
- **EL15 Stale answers.** A test compares the fingerprint with today's: the default model, the system prompt and the tools' declarations as they are sent. What changes with each turn, like the folder and the date, is left out. The function is in test code only and is shared with the live mode. It runs on every pull request that can change one of the three or the saved answers. When they differ, the pull request's check fails and says that EL12's run is due. A line with a reason, in `recorded/stands-in.json` with today's `fingerprint`, the `reason` and `acceptedBy`, may stand in for the run when the change can't change behaviour (a spelling fix), and Fable, not the author, accepts it. The same line stands in when the month's $2 are used up; the run is then due next month. A change of the model makes the saved answers stale too (Paril, 24 Dec: yes to both).

## Daily on GitHub (EL16)

- A job of its own, `look`, beside the four test machines, only in the daily and the manual full run (Paril, 24 Dec). The `ci` job needs it, so a failing look makes the run red and keeps `main` where it is (C24.31). It has no secrets and only the workflow's read access.
- `tauri-driver` at the version in `docs/versions.md`, built with `--locked`. Edge's driver from the machine itself if its version matches the WebView2 there; else the driver of that exact version from msedgedriver.microsoft.com, used only if its signature is valid and Microsoft's; else the step fails and says so.
- On GitHub's machine the debugging port comes from the WebView2 policy value for `svapna-app.exe`, set in the workflow file only and only on a machine GitHub hosts: everything runs elevated there, and an elevated WebView2 ignores its environment variables. No script under `scripts/` writes under HKLM.
- Chats start through the folder picker, which UI Automation drives on GitHub's machine too. The replay of EL13's answers joins this job with the live mode (step 4).
- Settled by Fable on 25 Dec 2026 after four trials there, open to Paril's veto.
- **EL17 The older real-app tests.** After the look, also when it failed, the job runs P1.6's end-to-end tests (`scripts/tests/p1.6-e2e.ps1`) with the same app, stand-in and driver. A failure makes the daily run red (Paril, 25 Dec 2026). They make no paid calls.

## Must nots

- **N1** The check never opens Paril's chats, data folder or stored key.
- **N2** An ending that didn't run fails the run; nothing is skipped quietly.
- **N3** It says whether the end can be seen, never whether the answer is good.

## Order

1. The library split and E1, E3, E5, E6, E12 with P1 to P4, on demand.
2. The other endings, EL7, the agent's part, and the rule in `docs/development-process.md`.
3. The daily step.
4. The live mode, its first paid run, and EL15.
