# Spec A4: Auto mode in the app

**Package:** A4 of the Auto mode build (V2). **Decided design:** [auto-mode.md](../deep-dives/auto-mode.md) (the authority: "The mode", "Order of checks in Auto", "Classes of harm", "The judge" (Cost), "Scripts", "What the user sees"); [architecture.md](../architecture.md) sections 2 and 8; the build plan's interfaces and Fable's settled rulings (10 Dec). **Builds on** P2.6 (permission card, modes, rules line, task dividers, U3 dialogs, C1 copy rule), the tool fold spec (TF), P2.4 (prompts A, Always allow AU, modes M) and A3's protocol: every wire field this spec relies on is listed under "Needs from A3" with A3's names (A3 PR4). Window and app shell only: no daemon, engine or judge logic. Paril's calls of 10 Dec are marked (Paril, 10 Dec). The reviewer's rulings are listed under "Settled by the reviewer", open to Paril's veto.

## What this package delivers

Paril can reach Auto with Shift+Tab once he has read and acknowledged the project's risk notice, and only in builds where Auto is switched on. The mode indicator says when Auto is acting as Ask and why. An Auto prompt shows what would run, why it stopped, then the agent's own words, then the script it would run, with a button set that never offers more than the stop allows. Judge-allowed and blocked actions leave quiet lines, the task's usage details count the judge's calls, and a Windows notification says when an Auto task waits on him. "Always allow" becomes "Allow and remember" everywhere. There is no end-of-task summary. Everything is described as hardening, measured and never proved.

## Reaching Auto (M)

- **M1 Cycle.** Shift+Tab in the composer, or a click on the mode indicator (except with I2's `noticeChanged`), moves the chat to the next mode: Ask → Accept edits → Auto → Ask (auto-mode.md "The mode"). P2.6 M1's guards stay: not a repeat, not during IME composition, not while a `chat.setMode` is in flight, nothing while disconnected (P2.6 L4). The indicator still changes only when `modeChanged` arrives (P2.6 Q1). `store.toggleMode` becomes `cycleMode`.
- **M2 Auto in the cycle only when available.** The app reads `autoAvailability` (`off`, `dev` or `on`) from `chat.list`'s result (A3 M6); absent means `off`. The hello result is frozen (P1.1 H1) and doesn't carry it. With `off`, Auto is not in the cycle: Ask ↔ Accept edits as today, and no other control reaches Auto. A debug-profile build reports `dev`. A release build reports `on` only once the shipped constant `AUTO_RELEASED` is true; a PR flips it, and A5 K5's CI check holds it to a passing held-out run, as A5 K4 does for `lightFinal` (build plan "Order"). Paril released Auto on 11 Dec, ahead of A5; the constant is true. One source: the daemon decides; the app has no flag of its own. `dev` and `on` behave the same in the app. An `autoAvailability` value the app doesn't know is treated as `off` (Fable ruling, 11 Dec).
- **M3 The notice first.** With Auto available, a press from Accept edits goes to Auto only if the chat's project has acknowledged the current notice version (`AUTO_NOTICE_VERSION`). Otherwise that press opens the notice (N) and sends nothing. While the notice is open, Shift+Tab does nothing. Only a stored version equal to `AUTO_NOTICE_VERSION` counts as acknowledged (Fable ruling, 11 Dec).
- **M4 Not now.** Closing the notice without accepting (Not now, or Esc) changes nothing: the chat stays in Accept edits. The next press on that chat skips Auto for that one press (Accept edits → Ask), so the cycle never traps the user. On the next lap, the press that would reach Auto shows the notice again (auto-mode.md: "the first press that would reach Auto shows the notice"; Z1). The one-press skip lives in the AppStore only. The skip is used by the next press from Accept edits in that chat and cleared by any `modeChanged` for it (Fable ruling, 11 Dec).
- **M5 Turn on Auto** sends `autoNotice.acknowledge { projectId, version }`, then on success `chat.setMode { chatId, mode: "auto" }`; when the chat is already in Auto (I2's `noticeChanged`), it sends the acknowledge only. If the acknowledge fails, nothing else is sent and the dialog shows the error. If `chat.setMode` fails, the acknowledgement stands, the dialog closes and the composer shows the error (P2.6 style). Turn on Auto is disabled while disconnected or while either call is in flight; Not now always works. If Not now is pressed while the acknowledge is in flight, the acknowledgement stands and no `chat.setMode` is sent (Fable ruling, 11 Dec). The dialog follows P2.6 U3: `cancel` is prevented and Esc closes it, as Not now (Fable ruling, 11 Dec).
- **M6 Leaving Auto.** From Auto, the next press goes to Ask. A chat whose records say Auto keeps showing Auto even if availability is now `off` or the notice version changed; nothing switches it out by itself (auto-mode.md "The mode"); the cycle from it still goes to Ask.
- **M7 Other windows.** `autoNotice.status { projectId, acknowledgedVersion }` updates every window; it is latest-only per project in the relay's queue (P2.6 L2).

## The notice (N)

- **N1 Dialog.** A native `<dialog>` per P2.6 U3 (modal, focus in by ref, back on close, capture-phase Esc, Y/A/N/T stand down while open). Buttons: "Not now" (ghost, first, focused on open so Enter never accepts blindly) and "Turn on Auto" (primary). Text is plain, never markdown.
- **N2 Text** (approved by Paril, 18 Dec, O8 V5 and V6; auto-mode.md "The mode", all five items; architecture.md section 8). `<project>` is the project's display name (P2.6 Q17), escaped:

  > **Turn on Auto for `<project>`?**
  >
  > In Auto, the agent acts without asking you each time. Some stops are fixed in code and always hold: your deny and ask rules, svapna's own folder, changes outside this chat's private copy, commands svapna can't fully read, and new or changed scripts you haven't allowed. Reading and editing files in the private copy needs no check. A model, the judge, decides everything else.
  >
  > Before you turn it on, know that:
  > - A model's judgement, not a rule, is the only guard against publishing your work, sending data out, gaining administrator rights, changing your machine's settings, changing shared systems such as cloud services and databases, and using logins other than git's credential manager.
  > - The judge checks the command, not what it runs. A test or build can run code the agent wrote, with your rights and network access, and the judge never sees it.
  > - Allowing a script allows that file, not the other files it loads.
  > - If the judge can't be reached, Auto works as Ask mode does.
  > - If this project's settings have an install command or checks, svapna runs them without asking you and without the judge, in every mode: the install whenever it makes a chat's private copy, before Auto decides anything, and the checks each time the agent says a task is done. They run your repo's code and code the agent wrote, with your rights and network access, so nothing in Auto stops them from downloading or publishing.
  >
  > Auto's judge is an adviser, not a gate. It stops many risky actions, but it can't catch everything. Auto lowers risk; it is not a security boundary.

- **N3 No dev line.** The notice is the same in every build; no dev-build line is added, because the closing paragraph is true of every build. It gives no measured figures: it says in general terms that the judge is an adviser, not a gate (Paril, 24 Dec). The change isn't material, so the version stays 2 (Fable, 24 Dec).
- **N4 Versioning.** The text lives in `copy.ts` as `AUTO_NOTICE`; the version integer is the protocol crate's `AUTO_NOTICE_VERSION`, exported to TypeScript. A unit test pins the SHA-256 of the text to the version, so any edit fails until the PR records a new hash and says whether the change is material (bump the version, so every project sees it again) or not (Fable ruling: version integer, per project and version, only the app writes it).

## Mode indicator (I)

- **I1 Labels.** `MODE_LABEL` gains `auto: "Auto"`.
- **I2 Degraded.** In Auto with a lasting cause in `autoDegraded`, the indicator reads "Auto (asks: <cause>)" and its title says why (auto-mode.md "When Auto can't act"):

  | Cause | Label | Title |
  |---|---|---|
  | `noClone` | Auto (asks: no private copy) | This chat has no private copy of your repo, so Auto works as Ask mode does. |
  | `powershellOnly` | Auto (asks: no Git Bash) | svapna found only PowerShell on this PC and can't fully read its commands, so Auto works as Ask mode does. |
  | `elevated` | Auto (asks: svapna runs as administrator) | svapna is running as administrator, so every command would run elevated without a Windows prompt. Auto works as Ask mode does. |
  | `noticeChanged` | Auto (asks: notice changed) | The Auto notice changed since you accepted it, so Auto works as Ask mode does. Click here to read and accept the new notice. |
  | unknown | Auto (asks) | Auto is acting as Ask right now. |

  With several causes, the label names the first in this table's order; the title lists all. The title lists one cause per line, in the table's order (Fable ruling, 11 Dec). With `noticeChanged` among them, a click on the indicator opens the notice (N) directly instead of moving to the next mode, and Turn on Auto sends the acknowledge only (M5; Z2). Shift+Tab still moves to Ask.
- **I3 Passing causes** (a judge outage) never change the indicator; they are named on each prompt (C3).
- **I4 No judge-model warnings** (Paril, 10 Dec; A2 W2, W3): the app shows no line about an unmeasured judge model and none about the strong model being weaker than the agent's.

## The Auto prompt card (C)

- **C1 Order, top to bottom** (auto-mode.md "What the user sees"): (1) the action, as P2.6 P2 shows it (command verbatim and complete, or path, diff or write preview); (2) why it stopped (C2, C3, C3a); (3) the agent's why (C4); (4) for a script run, the script (S); (5) the rule line, when Allow and remember is offered; (6) the buttons (B). The same order is used for prompts in every mode, so P2.6 P2's description moves below the reason line (Open 1). The card stays the only accented element (P2.6 P1).
- **C2 Why it stopped.** One plain line, chosen from `stop`:
  - structural (`stop.kind: structural`): the highest-priority reason's line per P2.6 P2's order and copy, with A1's new kind `unpinnedRun` placed after `alwaysAsk` and `hardLink` after `gitFolder`. `unpinnedRun`, by its `scripts` entry: with `unheld: "missing"`, "This runs a file that doesn't exist yet, so svapna can't show it or hold it while it runs. svapna asks."; with any other `unheld`, "svapna can't hold this file still while it runs (<why>), so it could change after you allow it. svapna asks every time." with <why> "it's a link", "it has more than one hard link", "it's over 64 MB" or "it's a folder" ((Fable ruling, 11 Dec), `folder`; copy list, for Paril); with `diffAgainst: "pin"`, "This script changed since you allowed it, so svapna asks again."; with `diffAgainst: "baseline"`, "This script changed since the chat's starting copy and you haven't allowed it, so svapna asks."; else "This runs a file that wasn't in the chat's starting copy and that you haven't allowed, so svapna asks." One line per `scripts` entry, in `scripts` order; equal lines are shown once (Fable ruling, 11 Dec). `hardLink`: "This file has another hard link, so a change to it could reach a file outside this chat's private copy. svapna asks." Inline code is `notFullyParsed` and a read outside the clone is `outsideWorkspace`, with P2.6 P2's lines. A `structural` stop with no reasons shows: "svapna couldn't check this action, so it asks." ((Fable ruling, 11 Dec); copy list, for Paril).
  - MCP with no evidence (`stop.kind: mcpNoEvidence`): "This calls a tool server that no rule of yours allows, so svapna asks."
  - denied earlier (`stop.kind: deniedInTask`): "You denied this exact action earlier in this task, so svapna asks again."
  - blocked earlier (`stop.kind: blockedInTask`): "The judge blocked this exact action earlier in this task, so svapna asks before it runs."
  - judge failed on this action (`stop.kind: judgeFailed`): "The judge couldn't decide this (<cause>), so svapna asks." with A2 X2's causes `inputTooLarge` "it's too long for the judge to read", `requestTooLarge` "the request was too large", `malformedVerdict` "its answer couldn't be read", `blocked` "its provider refused the request", `invalidRequest` "its provider rejected the request"; any other cause drops the parentheses.
  - judge ask (`stop.kind: judge`): with `askAlways: true`, "<label>: svapna always asks for this in Auto."; otherwise "The judge wants your answer on this: <label>." `<label>` is `class.label` from the daemon, escaped; the app holds no copy of the class table. For class id `unknown` the app shows the daemon's `class.label` like any other label (X5); A3 owns that text (Fable ruling, 11 Dec).
  - third block (`stop.kind: thirdBlock`): "The judge has blocked <n> actions in this task, so svapna asks before going on:" then one line per entry of `blocks`, in order: "Blocked: <label>", then the action's summary in monospace, capped at 200 Unicode scalar values with "…" (Fable ruling: every block counts, any class).
- **C3 Passing and lasting causes.** When `stop.kind` is `judgeUnavailable`, a line comes first: "The judge couldn't run (<cause>), so svapna asks, as it would in Ask mode." with A2 X2's causes `transient` "its provider didn't answer", `timeout` "it took too long", `quotaExhausted` "your quota for the judge model is used up", `rateLimited` "its per-minute limit was reached", `authFailed` "its API key was refused", `modelNotFound` "its model wasn't found"; any other cause drops the parentheses. Then the Ask reason line from `reasons` (P2.6 P2). When `stop.kind` is `degraded`, the prompt names the lasting cause instead: "Auto is acting as Ask: <title from I2>" for the first of `stop.causes` by I2's order, then the Ask reason line.
- **C3a Git login line** (Fable ruling, 10 Dec). A prompt with `gitLoginOff: true` (A3 G3) ends its why-it-stopped lines with "Auto keeps your git login off, so a fetch or push you allow here can't sign in." (A3 G1), whatever its `stop.kind`. Without the flag there is no such line. The daemon sets it only on Auto prompts for an action with a `git` command (or a not-fully-parsed one whose text holds `git`), never on G2's `fetching` or `publishing` judge prompt, where allow once runs with the login on. The app decides nothing about it and holds no command or class list (X5).
- **C4 The agent's why.** `description`, when present, under the label "The agent says:", as plain text: P2.6 escaping, no markdown, no link detection, no images, line breaks shown as spaces, at most 200 Unicode scalar values (P2.4 T4's cap; longer text is cut with "…"). Cut to 199 scalar values plus "…", counted on the sent text before escaping; exactly 200 shows whole. Only LF becomes a space; CR shows as `<U+000D>` (Fable ruling, 11 Dec); the same cut applies to C2's third-block summaries. It never sits above the harness's lines. Shown for every tool that carries it (auto-mode.md: every action tool gets the field).
- **C5 Rule line.** "Allow and remember adds this rule:" with the rule from `alwaysAllow`, as P2.6 P2. In Auto it adds: "In Auto, the judge sees it as evidence; it doesn't skip the judge." A prompt was raised in Auto when the chat's mode at the event's `seq` is `auto`, from `ChatInfo.mode` and `modeChanged` events, so replay gives the same answer (Fable ruling, 11 Dec). The mode at an ask is the last `modeChanged` at or before its `seq`; before the first one it is Ask (Fable ruling, 11 Dec).

## Scripts on the card (S)

- **S1 Header.** For each entry of `scripts`, in order: "Script: `<path>`" and its `lines` count, escaped (auto-mode.md "Scripts"). An entry with `unheld` shows only the path and "svapna can't show or hold this file." (C2 gives why).
- **S2 Content.** With `content`, the first 40 lines (and at most 4,000 Unicode scalar values) in a monospace block with P2.6 escaping. When cut: "Showing the first <k> of <n> lines.", `k` being the lines actually shown (Fable ruling, 11 Dec), and a "Show all" button that expands the text in place, scrolling inside the card; "Show less" folds it back. Show all sends nothing unless `truncated` is true (S4). For a diff, `<n>` counts the diff's rows, `skip` rows included (Fable ruling, 11 Dec). A diff with no `add` or `del` row shows the line "Only line endings changed." in place of the rows ((Fable ruling, 11 Dec); copy list, for Paril).
- **S3 Diff.** With `diff`, the lines under "Changes since you last allowed it:" (`diffAgainst: "pin"`) or "Changes since the chat's starting copy:" (`diffAgainst: "baseline"`), deletions `- `, additions `+ `, context plain, a `skip` entry as "… <n> unchanged lines". The 40-line cap and Show all apply to the diff.
- **S4 Cut by the daemon.** With `truncated: true` (A3 S6 cut the content or diff at 400 lines or 32 KiB), Show all sends `permission.scriptText { chatId, askId, path }` (A3 S8) and shows the returned `content` in place, with P2.6 escaping. For a cut diff, that is the whole file, not the whole diff, under the heading "The whole file:". An error shows "svapna couldn't load the whole file." in the card. The offers don't change (A3 PR4). For a cut diff, "The whole file:" sits below the diff, which stays. The full text is fetched once per card and kept. While disconnected, Show all sends nothing and shows the load error (Fable ruling, 11 Dec). After a load error, Show all may ask again (Fable ruling, 11 Dec).
- **S5 Binary.** With `binary: true`: "Binary file", the path, the size (KB or MB, one decimal, P2.6 Q10) and `hash` verbatim in monospace. No content.

## Buttons and folded lines (B)

- **B1 Sets.** The card shows exactly the answers in `offers`, in this order: Allow once `Y`, Allow for this task `T` (wire `allowForTask`), Allow and remember `A`, Deny `N`. Hard stops, "Ask, always" classes, a judge ask on sending data out and `judgeFailed` are offered Allow once and Deny only (auto-mode.md "What the user sees"; brief: `hard_stop`; A3 P3); the daemon decides, and `notOffered` stays the backstop (P2.4 A3). A key whose answer isn't offered does nothing. P2.6 P3's key rules apply to `T` (`KeyT` on non-Latin layouts). When P2.6 P2 limits an ask to Deny (a missing `toolCall`), the buttons are the intersection with `offers`: Deny only (Fable ruling, 11 Dec).
- **B2 Rename.** "Always allow" becomes "Allow and remember" in every mode: the button, the rule line, the folded line and the rules line (auto-mode.md; label only, the wire answer stays `alwaysAllow`). No app string says "Always allow".
- **B3 Folded lines.** "Allowed once"; "Allowed for this task"; "Allowed and remembered: `<rule>`" with Undo (P2.6 P5, P6); "Allowed once (the rule couldn't be saved)"; "Denied"; "Not answered (stopped)". An Allow and remember given in Auto adds "(evidence in Auto)"; "given in Auto" means raised in Auto as C5 says (Fable ruling, 11 Dec).
- **B4 Rules line.** In P2.6 R1's lists, every allow rule is followed by "(evidence in Auto)" when `autoAvailability` is not `off`. Only added and changed allow rules are marked; removed rules are not evidence (Fable ruling, 11 Dec). There is no other rules list in V1 (Open 2). A rule is an allow rule when its display form (P2.1 R6) starts with `allow `; a test pins that form (Fable ruling, 11 Dec).

## Lines for judged actions (L)

- **L1 Auto allowed.** A tool line whose call has `autoVerdict.outcome: allowed` adds "Auto allowed · <label>". Expanding it (P1.6 I5) adds "Allowed by the judge's first check." for `stage: light` or "Allowed by the judge's second check." for `strong`. Reads and edits inside the clone (no `autoVerdict`) keep plain lines.
- **L2 Blocked.** A call with `outcome: blocked` shows "Blocked: <label>" as its line, collapsed; expanded, the action as P2.6 P2 shows it and "The judge blocked this. The agent was told why and can try another way." A repeat (`repeat: true`) adds "It was already blocked earlier in this task." The expanded line shows only L2's lines, not the result text the agent got (Fable ruling, 11 Dec).
- **L3 In folds.** Both lines sit inside TF's folds like any tool line. The fold line adds "N blocked" (singular "1 blocked") after "N failed", joined with " · ", and a blocked call is not counted as failed, so an attempt is visible on a closed fold (Open 3). A blocked call counts in its kind's count and as blocked, not as failed; a fold with any blocked call stays collapsible as TF4 says (Fable ruling, 11 Dec).
- **L4 No summary.** No end-of-task summary of Auto's decisions (Paril, 10 Dec).

## Usage details (U)

- **U1** A finished or discarded task's divider gains a collapsed "Usage" toggle. Open, it shows "Agent: <calls> calls · <in> in (<cached> cached) · <out> out" and, when the task made judge calls, "Judge: <calls> calls · <in> in (<cached> cached) · <out> out · <escalations> sent to the second check" (auto-mode.md "Cost"). Unknown tokens show "?" (P1.2 S40). Numbers use the status line's `compact` format. "1 call" in the singular. A `taskFinished` with no `usage` shows no Usage toggle (Fable ruling, 11 Dec).
- **U2** The divider's main line and the status line stay as they are: no judge figures there. The status line's day totals already include judge calls as meter rows.

## Waiting notification (W)

- **W1 Plugin.** `tauri-plugin-notification` 2.8.1 in `app/src-tauri` (crates.io, released 10 Nov 2026, checked live 10 Dec 2026; check again when building). It is called from Rust only, so no npm package is added. The webview gets no `notification:*` permission; it calls one new app command, `notify_waiting`, with the `pendingAskId` as its one argument (W2, (Fable ruling, 11 Dec)), added to `capabilities/main.json` as `allow-notify-waiting`.
- **W2 When it fires.** Once per `pendingAskId`, when a `chat.stateChanged` arrives live with a new `pendingAskId` and `pendingAskMode: auto` (A3 P10; degraded or not), for any chat, subscribed or not, and the main window is not focused (Rust checks `is_focused()`; minimised or hidden counts as not focused). `notify_waiting` takes the `pendingAskId`; the Rust side notifies once per id, however many windows ask (Fable ruling, 11 Dec). An id that arrived while the window was focused is marked seen and never notifies later (Fable ruling, 11 Dec).
- **W3 When not.** Never while the window is focused, for a `pendingAskId` already present at connect (`ChatInfo`) or in replay, for a `pendingAskMode` other than `auto`, for an init offer, or a second time for the same `pendingAskId`. A `chat.stateChanged` applied before `chat.list`'s answer after a connect or reconnect counts as "at connect" (Fable ruling, 11 Dec).
- **W4 Text.** Fixed, from Rust: title "svapna is waiting for you", body "An Auto task needs your answer." No command, path, chat name, class or agent text, since it can show on the lock screen. Clicking it brings svapna's window forward and opens the waiting chat, as Ctrl+J (P2.6 P7) does; if that prompt is already answered or gone, it only brings the window forward (Paril, 11 Dec; Open 4).

## Protocol (as the app uses it)

- **PR1 Relay allow-list** (P2.6 L1) gains `autoNotice.acknowledge` and `permission.scriptText` (A3 M5, S8). `chat.setMode` accepts `auto`. Nothing else is added.
- **PR2 App command** `notify_waiting { pendingAskId }` (W1, W2; (Fable ruling, 11 Dec)).
- **PR3** The relay's latest-only set gains `autoNotice.status` (per project) and `chat.autoDegraded` (per chat) (A3 PR3).

## Needs from A3

Every field A4 reads, with A3's names (A3 PR1, PR2, PR4). Each exists in A3.

1. `ChatMode` gains `auto`; `modeChanged` and `ChatInfo.mode` carry it (A3 M1).
2. `autoAvailability?: "off" | "dev" | "on"` in `chat.list`'s result, absent meaning `off`, from the build profile and the shipped constant `AUTO_RELEASED` (A3 M6). The hello result is unchanged.
3. `AUTO_NOTICE_VERSION: u32` in the protocol crate, exported to TypeScript (A3 M2). `autoNotice.acknowledge { projectId, version }` returns `{}` and fails with -32602 `staleNotice` or `unknownProject` (A3 M5). `chat.setMode auto` fails with -32602 `noticeNotAcknowledged` or `autoUnavailable` (A3 M7). `ChatInfo.autoNoticeVersion: u32 | null` and `autoNotice.status { projectId, acknowledgedVersion }` to every connection (A3 M5, M8).
4. `ChatInfo.autoDegraded: Array<"elevated" | "powershellOnly" | "noClone" | "noticeChanged">` and the latest-only `chat.autoDegraded { chatId, causes }` (A3 D3).
5. `PermissionAnswer` gains `allowForTask`; `permissionAnswered` carries it (A3 P4, P7).
6. `permissionAsked` gains `offers: Array<PermissionAnswer>` and `stop?: PromptStop` (A3 P1, P2): `kind` one of `structural`, `judge`, `thirdBlock`, `mcpNoEvidence`, `deniedInTask`, `blockedInTask`, `judgeFailed`, `judgeUnavailable`, `degraded`; for `judge`, `class: { id, label }` (label A2 T2's `name`, plain text), `stage` and `askAlways: bool`; for `thirdBlock`, `blocks: Array<{ callId, class: { id, label }, summary }>` in order; for `judgeUnavailable` and `judgeFailed`, `cause` (A2 X2's causes, split as A3 F4 says); for `degraded`, `causes`. `deniedInTask` and `blockedInTask` can come in any mode (A3 C6). `reasons` carries A1's new kinds `unpinnedRun` and `autoJudge`, both in `PermissionReason` (A3 PR1). `description` on every action tool, at most 200 Unicode scalar values (A3 T1). `gitLoginOff?: true` (A3 G3) for the git login line (C3a).
7. `permissionAsked.scripts?: Array<ScriptView>` (A3 S6): `{ path, unheld?, size?, hash?, binary?, lines?, content?, diff?, diffAgainst?, truncated? }`, `unheld` one of `"missing" | "folder" | "link" | "multiLink" | "tooLarge"` (then only `path` and `unheld` are sent; otherwise `size`, `hash`, `binary` and `truncated` always are), `diff` as `Array<{ op: "same" | "add" | "del", text } | { op: "skip", count }>` with 3 context lines, `diffAgainst` `"pin"` or `"baseline"`; the whole text from `permission.scriptText { chatId, askId, path }` returning `{ content }` (A3 S8).
8. A stored event per judged action, never carrying `Judge`: `autoVerdict { callId, outcome: "allowed" | "blocked", class: { id, label }, stage: "light" | "strong", repeat? }` (A3 C2, PR1).
9. `chat.stateChanged` and `ChatInfo` carry `pendingAskId?` and `pendingAskMode?` (A3 P10).
10. On `taskFinished` and `taskDiscarded`: `usage { agent: { calls, inputTokens, cachedInputTokens, outputTokens }, judge: { calls, inputTokens, cachedInputTokens, outputTokens, escalations } }`, tokens nullable (A3 U2).

## Copy list (for Paril)

Lines the clauses above leave open, as Fable ruled them (11 Dec); each is marked (copy list, for Paril). The app never shows a raw error code.

- C2, `unheld: "folder"`: <why> "it's a folder" (Q1) (copy list, for Paril).
- C2, a `structural` stop with no reasons: "svapna couldn't check this action, so it asks." (Q3) (copy list, for Paril).
- S2, a diff with no `add` or `del` row: "Only line endings changed." (Q11) (copy list, for Paril).
- Q25 (copy list, for Paril): `staleNotice` "This notice has changed. Read the new one to turn on Auto."; `unknownProject` "svapna can't find this chat's project. Try again."; `noticeNotAcknowledged` "Auto needs the risk notice accepted first."; `autoUnavailable` "Auto isn't available yet."; S1 "1 line" / "`<n>` lines"; S5 sizes follow P2.6 Q10. Never show a raw error code.
- Checked against A3 M5 and PR1 (coder, 11 Dec): `staleNotice` and `unknownProject` are `autoNotice.acknowledge`'s errors (A3 M5) and show in the dialog; `noticeNotAcknowledged` and `autoUnavailable` are `chat.setMode`'s (A3 M7, not M5) and show in the composer (M5). Two don't fit cleanly. `staleNotice`: the app sends the `AUTO_NOTICE_VERSION` it was built with, from the same protocol crate as the daemon, so it arises only with a daemon of another build; the dialog then still shows this app's text, so "Read the new one" can't be done in this window. `unknownProject` also covers a project id that fails P1.2 D4, where "Try again" won't help. A3 PR1's fifth error, `unknownScript` (S8), already has S4's line "svapna couldn't load the whole file."
- Replaces the two Q25 lines above (Fable, 11 Dec; copy list, for Paril): `staleNotice` "This window and svapna's background service are from different versions. Restart svapna, then try again."; `unknownProject` "svapna couldn't find this chat's project, so Auto can't be turned on here."

## Must nots

- **X1** No `chat.setMode auto` and no acknowledgement is sent without the user's press or click, and never without the current notice acknowledged for the project (P2.6 N1).
- **X2** With `autoAvailability: off`, no control in the window reaches Auto.
- **X3** The agent's why is never rendered as markdown, links or images, never above the harness's lines, and never longer than 200 scalar values.
- **X4** The card never shows an answer that isn't in `offers`, and never shows content other than what the daemon sent (P2.6 N5).
- **X5** The app holds no class list, class label or ask-always list; they come from the daemon.
- **X6** The notification never carries command text, paths, chat names, classes or agent text, and never fires while the window is focused.
- **X7** No end-of-task summary; no judge figures on the status line or a divider's main line.
- **X8** No new polling or timers (P2.6 N3). No app string says "Always allow", calls Auto or the judge proved, a sandbox or a guarantee, or uses "boundary" other than "not a security boundary" (P2.6 A14).

## Acceptance checks

- **A4-A1** With `autoAvailability: on` and no acknowledgement, Shift+Tab goes Ask → Accept edits, then opens the notice and sends nothing; Not now and Esc keep Accept edits and the next press goes to Ask; on the next lap the press from Accept edits opens the notice again; Turn on Auto sends acknowledge then `chat.setMode auto`, and the indicator shows Auto only after `modeChanged`. While disconnected, Turn on Auto is disabled and Not now works.
- **A4-A2** After acknowledgement, the cycle is Ask → Accept edits → Auto → Ask with no dialog, in a second window too; a bumped `AUTO_NOTICE_VERSION` shows the notice again at the next press that would reach Auto, and a chat already in Auto stays there.
- **A4-A3** With `off`, or a `chat.list` result without `autoAvailability`, the cycle is Ask ↔ Accept edits and no control reaches Auto; with `dev` the cycle and the notice are as with `on`, with no extra line.
- **A4-A4** Editing `AUTO_NOTICE` without recording its new hash fails the unit test; the notice has the install-and-checks item and contains "Auto lowers risk; it is not a security boundary", "Auto's judge is an adviser, not a gate" and "Auto works as Ask mode does".
- **A4-A5** Each `autoDegraded` cause shows its label and title; two causes show the first by I2's order; with `noticeChanged`, a click on the indicator opens the notice and Turn on Auto sends only `autoNotice.acknowledge`; a `degraded` prompt names the lasting cause; no line ever names an unmeasured judge model; a `judgeUnavailable` prompt names its cause (`transient`, `rateLimited` and an unknown cause each checked) and the indicator stays "Auto"; a `judgeUnavailable`, `degraded`, `structural`, `deniedInTask` and `judge` prompt each show the git login line with `gitLoginOff: true` and none without it, whatever the kind; a `judge` prompt of class `publishing` without the flag shows no such line.
- **A4-A6** An Auto prompt renders action, reason, the agent's why, script, rule line and buttons in that order; a description holding markdown, a URL, a right-to-left override and 300 characters shows as escaped plain text cut at 200.
- **A4-A7** `offers` of allow once and deny shows two buttons and `T` and `A` do nothing; the full set shows four in B1's order; each answer folds into B3's line, Undo works on Allow and remember.
- **A4-A8** A 300-line script shows 40 lines, the truncation line and Show all, which sends nothing; a diff shows `-`, `+`, context and skip lines under the heading its `diffAgainst` picks; `truncated: true` keeps the offers and Show all sends `permission.scriptText` once and shows its content, for a cut diff under "The whole file:"; a binary shows path, size and hash only; an `unheld` entry shows its path and C2's line for its cause; two `scripts` entries show in order.
- **A4-A9** A judge ask, an ask-always class, a third-block prompt and each of `mcpNoEvidence`, `deniedInTask`, `blockedInTask`, `judgeFailed` (each cause), `hardLink` and `unpinnedRun` (new, changed since a pin, changed since the starting copy, and each `unheld` cause) show their line; the third-block list shows every block in order with labels from the daemon.
- **A4-A10** Allowed and blocked calls show their lines, the stage on expand, and the fold line counts "N blocked" apart from "N failed".
- **A4-A11** A finished task's Usage toggle shows agent and judge figures, each with its cached tokens, and escalations; a null judge `cachedInputTokens` shows "?"; a task with no judge calls shows no Judge line; the main lines are unchanged.
- **A4-A12** A live `chat.stateChanged` with a new `pendingAskId` and `pendingAskMode: auto`, for a chat no window has subscribed to, with the window unfocused, fires one notification with W4's text; none fires when focused, on replay, at connect, for `pendingAskMode: ask`, or twice for one `pendingAskId`.
- **A4-A13** No app string contains "Always allow"; the rules line shows "(evidence in Auto)" after each allow rule when `autoAvailability` is `dev` or `on`, and not when it is `off`; A14's string test passes over the new copy.
- **A4-A14** No end-of-task summary appears after an Auto task.
- **Tests** (Fable ruling, 11 Dec): a Rust relay-core unit test with fake focus and notifier parts, no daemon, covers W2, W4 and PR3 ([RR]).

## Settled by the reviewer, open to Paril's veto

- **Z1** Not now (M4) skips Auto for that one press; the notice shows again on the next lap. Nothing is remembered in the AppStore beyond that press.
- **Z2** After a notice change, the degraded indicator opens the notice directly, and accepting it acknowledges without leaving Auto (I2, M5; A3 Z6).
- **Z3** (Fable ruling, 10 Dec) The git login line shows only on prompts the daemon flags `gitLoginOff` (C3a, A3 G3): an Auto prompt for a `git` command, or a not-fully-parsed one whose text holds `git`, never G2's prompt.

## Open

1. **One card order in every mode (C1).** (a) The agent's why below the reason line in every mode (written in: one layout, stricter); (b) only Auto prompts reorder. Recommendation: (a).
2. **Rules list (B4).** V1 has no rules list view, only P2.6 R1's change lists. (a) Note "evidence in Auto" there and on folded lines (written in); (b) build a rules list now. Recommendation: (a); a list waits for onboarding.
3. **Blocked count on the fold line (L3).** (a) "N blocked" on the fold line (written in); (b) blocked lines only inside the fold. Recommendation: (a), so a closed fold never hides an attempt.
4. **Notification click (W4).** Whether the plugin's Windows build reports a click is to be checked when building. Decided (Paril, 11 Dec): the Windows build reports clicks, and a click brings the window forward and opens the waiting chat as Ctrl+J does, or only brings the window forward when that prompt is gone. Windows shows notifications under the installed app's identity; a dev run may show another app's name.
5. **Usage while running (U1).** Usage shows on finished tasks only; a live figure needs a per-task notification. Recommendation: finished only.
6. **Costs to know:** Not now is not remembered, so the notice shows on every lap until accepted (Z1); the notification is silent under Windows' Do Not Disturb.
