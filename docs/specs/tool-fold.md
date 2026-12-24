# Spec: fold a run of tool calls into one line

**Decided by Paril, 7 Dec 2026** (thread "V1 feedback", [options doc](https://claude.ai/artifact/VezNh46KFyALvMan6tkEoE), asks 1 to 3: option 1A, failed calls counted and folded, the finish summary shown as the closing message). Amends P1.6's "each tool call and its result as one collapsed line" and P1.6-A1 (the lines stay, inside a fold), P2.6 P5, P6 and P8 (answered ask lines and their Undo move inside the fold), P2.6 W3 (a refused write's line is inside the fold), P2.6 P7 (Ctrl+J targets the card's display position) and P2.6 U6's pending label (it is also the fold's live line). Window only: no daemon, protocol or record change. Revision 2 after an Opus review. Base: origin/main c9b01d4. Tests come from the separate test agent. In code the fold is called a tool group (`ToolGroup`, `.tool-group`), since P2.6 P5 already uses "folded" for answered cards.

## Why

In Paril's 7 Dec chat the model wrote no text at all: the window showed 26 tool lines and 17 answered cards for task 1 alone and nothing else. Paril: "I want a collapsible menu, I don't want to look at 100 commands it ran." The baseline is Claude Code's collapsed tool groups.

## The fold (TF)

- **TF1 What folds.** A fold is a maximal run of consecutive `tool` rows (app/src/model/chat.ts `Row`) together with the `ask` rows between them. Any other row kind ends the run: `user`, `text`, `note`, `stop`, `retry`, `taskEnd`, `taskDiscarded`. A run of one tool row is still a fold.
- **TF2 Collapsed by default.** A fold shows one line, closed. Opening it shows today's tool lines and answered ask lines in order, each still expanding as now (P1.6 I5; P2.6 P5, P6 and Undo work as today inside it). Open or closed is kept in the AppStore per chat, keyed by the fold's first row id, survives switching chats, and resets to closed when the app starts. Opening a fold keeps the clicked fold line where it is on screen; stick-to-bottom (P1.6) resumes only when the reader scrolls back to the bottom.
- **TF3 The fold line.** A caret, then counts by kind in this order, joined with ", ", each only when non-zero: "Read N files", "Listed N folders", "Searched N times", "Wrote N files", "Edited N files", "Ran N commands", "N other". Then, joined with " · ", "N failed" when N > 0 and "N rules added" when N > 0. Singular forms: "Read 1 file", "Listed 1 folder", "Searched once", "Wrote 1 file", "Edited 1 file", "Ran 1 command", "1 other", "1 failed", "1 rule added". All copy is listed in the PR.
  - Kinds: `read_file` read, `list` listed, `search` searched, `write_file` wrote, `edit_file` edited, `run_shell` ran, any other name except `finish_task` other. `finish_task` is never counted.
  - What counts: calls whose outcome is `ok` or `error`; `notRun` and calls with no result yet count nowhere. Read, listed, wrote and edited count distinct `path` arguments (a missing `path` counts as "."); searched, ran and other count calls.
  - "N failed" counts calls with outcome `error` (finish_task included). A write refused because the chat is read-only (P2.6 W3) is one of them; its copy stays on its line inside the fold.
  - "N rules added" counts the fold's answered `alwaysAllow` asks that have a rule id and no `permissionRuleUndone`, so the user knows an Undo is inside.
- **TF4 No counts.** A fold whose counts and failed count are all zero (only `finish_task`, only `notRun`, or before any result) is not collapsed: its tool lines show as today.
- **TF5 While running.** When the chat is running and the fold holds a call with no result yet, the first such call's pending line (U6's label, "Editing a file…") shows just below the fold line, outside it, and is not repeated inside an open fold.
- **TF6 Waiting card.** An `ask` row whose `status.state` is `waiting` never sits inside a fold, open or closed: it shows below the fold line (after TF5's line), with its tool line above it, exactly as today, and stays the only accented element (P2.6 P1). The check uses the row's own status, not `liveAsk`, so it holds while a replay is in progress. Once answered, the card's folded line joins the fold.

## Closing message (TC)

- **TC1** When a task ends by `finish_task` (a `taskEnd` row with `by: "agent"`), the summary from the last `finish_task` tool row before that divider whose outcome is `ok` shows as a model message (the `text` row style and the same Markdown component) right above the divider, after the fold. Its `finish_task` line stays inside the fold.
- **TC2** Nothing shows when the task ended by the user (Mark done, Close task, Discard), when that call's `summary` is not a string, or when the model answered in text, so the summary would repeat it: a `text` row follows the task's last tool row other than `finish_task`, or the task has no tool row other than `finish_task` and has a `text` row. An opening "I'll start by…" line before tool work does not count. Nor does text that a stop cut off (a restart, a provider error, the user's Stop) or that came before the user's last message: only text after both is the answer (24 Dec 2026, found by the end-of-task look: after a restart the summary stayed hidden).

## Rendering (TR)

- **TR1** Folds, their lines and closing messages are display rows built from `view.rows` in a separate step; `view.rows` itself is unchanged, so `isWorking`, `liveAsk` and the model's tests keep working. The virtualiser (TanStack Virtual) counts a closed fold as one display row and an open fold as its line plus its rows. Finished folds are memoised like finished rows.
- **TR2** Ctrl+J (P2.6 P7) scrolls to the waiting card's display index, which TF6 keeps outside any fold.
- **TR3** The fold line is a button with `aria-expanded`, like a tool line. The live regions (U6) announce what they announce today; opening or closing a fold announces nothing.

## Must nots

- **TN1** No daemon, protocol, record or `PROTOCOL_VERSION` change. No model text changes.
- **TN2** A waiting permission card or init offer is never hidden (P2.6 P1, P8).
- **TN3** No auto-open of a fold on error.

## Tests to update

The test agent amends the cases that assert one visible line per tool call or a visible answered card: chat-view T-P1.6-02, 03, 04, 143, 144; cards T-P2.6-01, 02, 04, 05, 17, 28 to 30, 32 to 39, 44 (with a long closed fold above the card), 46, 51; ui-fix T-UI-U6-08, 09; rest T-P2.6-80. Each opens the fold first or asserts the fold line, whichever the case is about.

## Acceptance

- **TF-A1** A fixture built from Paril's 7 Dec chat (event types, seqs, call ids, names, outcomes, displays and ask answers kept; file contents and commands replaced by short placeholders; paths kept), replayed through the mock relay, shows task 1 as one closed fold line "Read 1 file, Listed 1 folder, Wrote 13 files, Edited 1 file, Ran 4 commands · 1 failed · N rules added" (N from the fixture's answers), then the finish summary, then the task-end divider. Opening it shows its 26 tool lines (finish_task included) and its answered ask lines (16 permission cards and the git init offer) in order.
- **TF-A2** Any non-tool row splits folds; a run of one tool is a fold; a fold of only `finish_task` or only `notRun` shows unfolded.
- **TF-A3** A live run: the fold line's counts grow as results arrive, and the first pending call's line shows below it, once.
- **TF-A4** A waiting permission card shows outside a closed or open fold, during a replay too; Y/A/N and Ctrl+J work; after the answer its folded line is inside the fold, and Undo works there.
- **TF-A5** A task ended by Mark done shows no closing message; one ended by `finish_task` shows its summary once, also after reconnect; a task with a text answer shows no closing message.
- **TF-A6** P1.6-A10 holds with folds open: a 5,000-event chat mounts at most 60 rows and the idle app runs no timers.

## Settled by Fable (on Paril's veto list)

Counts by distinct path for read, listed, wrote and edited, by call for ran and searched, `notRun` nowhere (TF3); an all-zero fold shows unfolded (TF4); TC2's skip rule; fold state in the AppStore per chat, reset at app start, clicked line held in place (TF2); notes, retries and stops split folds (TF1).

**Decided by Paril, 9 Dec:** "N rules added" stays in the fold line (TF3), so the Undo for an Always-allow rule sits inside the closed fold (amends P2.6 P5 and P6 visibility). The count drops when a rule is undone.

## Clarifications for the test agent, 7 Dec (override earlier wording)

- **H1** Answered ask rows after a run's last tool row are inside its fold. TF1's list is every row kind besides `tool` and `ask`.
- **H2** "N rules added" counts the fold's always-allowed lines that still offer Undo; a line reading "Rule removed" or "That rule was already removed" does not count.
- **H3** Distinct paths are compared exactly as given, not normalised.
- **H4** With a fold open, the first pending call shows only below the fold (TF5); later pending calls show inside as their usual pending lines.
- **H5** A run that showed unfolded (TF4) becomes a closed fold when its first counted result arrives.
- **H6** Closing a fold keeps the clicked line in place, as opening does.
- **H7** The task-end divider may show a moment before the closing summary; that is fine.
- **H8** The fixture replaces command text in `run_shell` displays and in always-allow rule strings with placeholders too.
- **H9** A tool line's expanded state need not survive closing and reopening its fold.
- **H10** Since this ships with task-boundary-context's protocol bump, no fold or prompt test asserts that `PROTOCOL_VERSION` is unchanged.
