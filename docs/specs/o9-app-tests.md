# O9 the app (settings and rules, onboarding, gate and review): test cases (written from the spec, before any code)

Test agent, 18 Dec. Source: `docs/specs/o9-app.md` at 43b72dd, read from the working tree of `E:\svapna-scratch\v2-o9` (branch `claude/project-thread-axxeo8-o9spec`, HEAD e9671d3), in full, with its "Settled by the reviewer" (O9-Q1 to O9-Q17, the contradictions, Fable's fixes 1 to 8 and Antigravity's findings 1 to 14 as Fable triaged them) and "For Paril" (O9-P1 to O9-P3). Also used, for the interfaces O9 draws: `docs/specs/o1-project-config.md` (decided, same worktree: C2 to C9, H1 to H8, W1 to W6, P1 to P7, Z1 to Z13), `docs/specs/o3-gate-runner.md` and `docs/specs/o4-gate-surface.md` (same worktree), and from `E:\svapna-scratch\v2-push`: `o2-install-copy.md` (branch `o2spec` at 98d23e8: F2, J8, J9, R1, P1 to P5, PR4), `o5-completion-judge.md` (`o5spec` at c82f1b1: D1, P1, U3, V3, V6, H2), `o6-review-floor.md` (`o6spec` at 265c25a: F8, U1, U5, K1 to K5, A1, A2, W1, W2, P1 to P8), `o7-onboarding-run.md` (`o7spec` at 23dbc71: C1 to C3, G1 to G5, H3 to H9, R9, X3, P2 to P4, W1 to W4) and `o8-auto-default.md` (`o8spec` at 999d414: F5, F6, F10, F12, V1 to V8). For the use case: `docs/deep-dives/onboarding-and-gates.md` sections 1 to 4, 7 and 11, `docs/plans/v2.3-packages.md` (O9), `docs/architecture.md`, `docs/development-process.md` "Testing". For clauses O9 cites from earlier slices: `docs/specs/p2.6-app.md` (L1, P2, P5 to P7, R1, T1, T3, T4, W1, W4, C2, N1 to N3, A14) and `docs/specs/a4-auto-app.md` (M2, N1 to N4, B4, U1, U2, W1 to W4, X1 to X8). House format: `a2-judge-tests.md`, `a3-auto-flow-tests.md` and `a4-auto-app-tests.md`.

**Aligned 18 Dec with the settled spec at d13eda0** (`docs/specs/o9-app.md`), after Fable's rulings on this document's spec questions (`E:\svapna-scratch\v2-plans\fable-test-questions.md`, "O9 app": 13 settled, 3 test-only, 2 follows; plus O6's fix 1, O7's fix 11 and O4-T1, which touch O9). Changed cases: T-O9-13 (tag only), 22, 34, 35, 42, 44, 46, 47, 58, 69, 71, 76, 92, 102, 104, 109, 111, 115, 118, 121, 123; added: T-O9-129. Rulings are labelled "(test-question ruling)" in the cases they move.

**Aligned 21 Dec with the spec at 41f5210, for O9a.** Changed cases: T-O9-02, 10, 11, 18, 22, 32, 34, 40, 41, 42, 47, 49, 50, 121, 122, 123, 124, 129. The rules wire's cases (T-O9-54 to 63) are aligned on its own branch. O9a's cases are automated in `app/src/tests/o9-settings.test.tsx` (01 to 31, 125), `o9-held.test.tsx` (33 to 41), `o9-rules.test.tsx` (42 to 53), `o9-install.test.tsx` (120 to 123, 129) and `o9-copy.test.tsx` (124, 126, 127), with their copy table, builders and shared assertions in `o9-fixtures.tsx`.

**Aligned 21 Dec with the spec after 00ce439, O7 P2's `shell` and the coder's two questions (B3, F3), for O9b.** Changed cases: T-O9-02, 40, 64, 65, 68, 69, 71, 73, 75, 80, 83, 89, 90, 121, 123. O9b's cases are automated in `app/src/tests/o9-onboarding.test.tsx` (32, 34's onboarding chat, 64 to 76, and the setup card's rows of 41, 124 and 129) and `o9-form.test.tsx` (77 to 93, and the form's rows of 04 and 124 to 127); T-O9-02, 03, 07, 10 and 11 stay in `o9-settings.test.tsx`.

**Aligned 21 Dec with G8, G11, G-9a, E1 and E2 as ruled that day, for O9c PR1 (G without G3).** Changed cases: T-O9-98, 100, 102, 104, 105. The cases are automated in `app/src/tests/o9-gate.test.tsx` (94 to 96, 98 to 107, and the gate's rows of 03, 04, 41, 124, 126, 127 and 129). T-O9-97 (G3) and T-O9-108 to 119 (V) came with O9c PR2.

**Aligned 21 Dec with V2, V4, V6, V8 and V-14a as ruled that day (items 31, 34, 36 to 38 and 43 to 48), for O9c PR2 (V and G3).** Changed cases: T-O9-02, 109 to 115, 117 to 119, 127, 129, and the SCROLL fixture. The cases are automated in `app/src/tests/o9-review.test.tsx` (97, 108 to 119, and the review's rows of 03, 04, 41, 124, 126, 127 and 129); T-O9-02 stays in `o9-settings.test.tsx`, with the relay's side in `app/src-tauri/tests/relay.rs`. **Held back:** what turns Bring back on at `inspect`, and what `omitted` above 0 does to it, wait for Paril (items 39 and 40). The cases open every section and every file before they expect it on, which holds under every option, and pin neither what expanding a list alone does nor what folding a read section again does.

**Aligned 22 Dec with V4, V5, N7, O9-A15, O9-Q16 and V-7b as Paril decided that day (spec at 055d519), for O9e.** Items 39 and 40 are settled, so nothing in T-O9-113 is held back any more. Changed cases: T-O9-111, 113, 114, 129; added: T-O9-131 to 134, after T-O9-114. Written from the spec text before O9e's code was read, and automated in `app/src/tests/o9-review.test.tsx`.

When the cases were written, no O9 code existed. The only code file read is the existing vitest harness `app/src/tests/harness.tsx` (its `FakeRelay`, builders and helpers), read only to name realistic fixtures; no file under `app/src/ui`, `app/src/model`, `app/src/relay` or `crates/` was opened, and nothing was built or run.

Rules marked "(Fable, 18 Dec; Paril may veto)" or "(Antigravity finding, Fable 18 Dec; Paril may veto)" are tested as written; the coverage table maps each to its cases, so a veto names the cases to change.

Paril answered every open item on 18 Dec by accepting the reviewer's recommendation (spec at 69c1316: "(pending Paril, X)" became "(Paril, 18 Dec, X)"). Each matches what the cases already tested, so the earlier PENDING tags are dropped:

- **O9-P1** (the copy appendix, approved as written with Fable's corrections and the later additions, A-1, I-6's `ioError`, I-9 and V-3's two `testChange` lines): every exact-text assertion cites an Appendix id, and the test files hold the text in one copy table (see "Copy used in assertions"). Paril has not yet read the strings, so an edit by id later changes that table only, not a case.
- **O9-P2** (a): no "Let the agent run these checks without asking" tick on the form or the settings page (S12, F10; T-O9-24, 93).
- **O9-P3** (a): S6's quiet line and its "Read the notice" button (T-O9-30).
- **O7-P1** (a) with Fable's addition: C5's "Review the draft" card in place of Set up (T-O9-71).
- **O6-P1** (c): V4's hidden secret-named file with "Show this file" (T-O9-112).
- **O4-T1** withdrawn (Paril, 19 Dec): no hint under the glob fields. T-O9-130 is withdrawn with it.

## Conventions used by every case

### Where a case runs

| Tag | What it is |
| --- | --- |
| **[A]** | vitest app test in jsdom: Testing Library, the real `App` and `AppStore` against **FR**, the fake relay in `app/src/tests/harness.tsx`, through `setup`, `openChat`, `push`, `ev`, `note`, `conn` and `settle`. A pure model part (the criteria join, the change-line labeller, the strip wording, the plural picker) may be tested directly instead when the code has one; the rows stay the same |
| **[P]** | property-style vitest test: a seeded generator loop (fixed seed, 500 cases in CI), no new dependency |
| **[I]** | daemon integration test in RW's PR: `TestDaemon` with a temp `SVAPNA_HOME`, pipe clients, a seeded rules file, as P2.4's tests run |
| **[U]** | Rust unit test in RW's PR (`crates/agent/src/rules.rs`, `crates/protocol`) |
| **[S]** | static check: a vitest test that reads repo files (`readFileSync` or `import.meta.glob`, as `rest.test.tsx` and `ui-fix.test.tsx` do), or a `ci.ps1` step |
| **[R]** | review item in the PR: copy, visual style, screenshots |

A case's last line, **Runs:**, gives its tags.

### The $0 rule

- FR is the only relay; no case starts a daemon, a Tauri window, a WebView or a network connection, except RW's [I] cases, which use `TestDaemon` and never the network.
- No test reads a key, the real home, the Credential Manager or `process.env` keys. No model call anywhere.
- No wall-clock timing. Where a case needs the working line's elapsed seconds or counts timers (`appTimerCount`), it uses `vi.useFakeTimers()`. No case asserts a duration.
- A test never imports its oracle from the code under test: every exact string is written out in the test file's copy table (from the Appendix), never read from `copy.ts`.

### The API the cases assume

Names are placeholders; automation maps them to the real ones without changing a case.

- **Methods sent:** `projectConfig.get { projectId }` → `{ status, config }`; `projectConfig.set { projectId, baseHash, config }` → `{ hash }`; `projectConfig.acknowledge { projectId, hash }` → `{}`; `rules.list { projectId }` → `{ state, hash, file, rules }`; `rules.add { projectId, baseHash, rule: { verdict, class, command?, glob? } }` → `{ ruleId, hash }`; `rules.remove { projectId, ruleId }` → `{ hash }`; `autoNotice.acknowledge { projectId, version }`; `onboarding.start { folder }` → `{ chatId, projectId }`; `gate.answer { chatId, cardId, answer }`; `review.answer { chatId, cardId, answer, opened? }`; `review.diff { chatId, cardId, path, reveal? }` → `{ path, status, text?, binary, secret, cut }`; `task.markDone { chatId }`; `chat.cancel { chatId }`.
- **Notifications read:** `projectConfig.status { projectId, state, exists, hash, file, changes?, problem?, unknownKeys }`; `rules.status` (P2.4 R7, P2.6 R1); `autoNotice.status`; `chat.stateChanged` with `pendingReviewId?`, `pendingReviewMode?`; `chat.workspace` with `stage?`, `install?`, `installCommit?`, `report.ignored?`.
- **Chat events read:** `gateStarted { taskId, run, callId }`, `gateProgress { taskId, run, layer, name?, index?, count? }`, `gateFinished { taskId, run, result, layers, failed? }`, `gateCard { taskId, cardId, failedRuns, allowance, plan? }`, `gateCardAnswered { cardId, answer }`, `taskFinished { …, checks, gate?, review?, usage? }`, `permissionAsked { …, gateCheck? }`, `onboardingProposal { taskId, callId, proposal }`, harness notes of kind `onboardingListing`, `onboardingLastCall`, `gateRetry`, `planRequest`, a run stop with reason `onboardingLimit`, `reviewCard { cardId, taskIds, baseCommit, headCommit, mode, level, reasons, tasks, sections }`, `reviewCardAnswered { cardId, answer }`.
- **`chat.list` result:** `{ chats, autoAvailability?, shell? }`; `ChatInfo` gains `kind`, `projectPath?`, `pendingReviewId?`, `pendingReviewMode?`.
- **App view state** (D, placeholders): `mainView` (`chat`, `settings`, `onboardingForm`), `configDrafts`, `reviewOpened`, `reviewDiffs`.

### Harness additions ([A])

- **FR answers** for the new methods with `fr.on(...)`; `fr.hold(...)` for in-flight states; `rpcError(-32602, "<reason>", { field })` for daemon errors; `disconnected()` for a dropped relay.
- **FR shell:** `fr.shell: "gitBash" | "powershell" | "<other>" | undefined`, added to `chat.list`'s default answer like `fr.availability` (key left out when `undefined`).
- **Builders:** `cfgStatus(projectId, state, { exists, hash, file, changes?, problem?, unknownKeys? })` as `note("projectConfig.status", …)`; `cfgGet(status, config)`; `rulesListAns(state, hash, file, rules)`; `ruleView({ ruleId, verdict, class, display, exact?, createdAt?, interpreter })`; `gStarted`, `gProgress`, `gFinished`, `gCard`, `gAnswered`; `finishedG(taskId, { checks, gate?, review?, usage? })`; `proposalEv(taskId, callId, proposal)`; `noteEv(kind, text)`; `stopEv(reason)`; `askedG(askId, gateCheck)` (A4's `askedA` with `gateCheck`); `rcEv(card)`, `rcAnswered(cardId, answer)`; `stateChangedR(chatId, state, lastSeq, { pendingReviewId?, pendingReviewMode? })`; `wsNote(chatId, { state, stage?, install?, report? })`.
- **SENT(m)** = `fr.requests(m)`. **WRITES** = the methods N1 names: `projectConfig.set`, `projectConfig.acknowledge`, `rules.add`, `rules.remove`, `onboarding.start`, `autoNotice.acknowledge`, `gate.answer`, `review.answer`, `task.markDone`, `task.close`, `task.discard`, `chat.setMode`, and `review.diff` with `reveal: true`. **NOTHING-SENT** means `SENT(m)` is empty for every m in WRITES.
- **GEAR(name)** = `getByRole("button", { name: "Settings for " + name })` (S-1). **PAGE** = the settings page region. **FORM** = the onboarding form region. **HELD** = the held-config card (scoped by where it shows). **NOTICE**, **TURNON**, **NOTNOW** = A4's notice dialog and its two buttons.
- **W2X**: a second window, a second `AppStore` on its own FR in its own container, getting the same pushes (as A4's cases).
- **HS** = `"a\u202Eb\u200Bc <b>x</b> [a](http://x)"` (O9-A9's four hazards). **ESC(s)** = s with P2.6 P2's escaping: each escapable code point as `<U+XXXX>` in its marked element. "Shown escaped" means: the visible text is ESC(HS); no `b`, `a`, `strong`, `em` or `img` element is made from it; no `open_url` call follows a click on it. **HSL** = `"line1\r\nline2\u202E\nline3"` (multi-line: LF kept, CR and U+202E escaped).
- **SCROLL**: a spy on `Element.prototype.scrollTo`, recording each offset asked of the chat's rows, which are drawn by a virtual list; a card's own offset is its row's `translateY`.

### Fixtures

- **Hashes:** `HA` = 64 × `a`, `HB` = 64 × `b`, `HC` = 64 × `c`.
- **Files:** `F1` = `C:\tmp\home\projects\p1.config.toml`; `RF1` = `C:\tmp\home\projects\p1.rules.toml`.
- **DEF** (every default, O1 C3): `{ test: [], constraint: [], criteria: "", testFiles: [], checkConfig: [], criticalPaths: [], copyIgnored: [], install: "", defaultMode: "ask", gateRetries: 2, escalation: "ask", reviewMinimum: "auto" }`.
- **CFG-A**: tests `unit` (`pnpm test`, `.`, 10) and `e2e` (`pnpm e2e`, `web`, 20); constraint `types` (`pnpm tsc --noEmit`, `.`, 10); criteria `Keep the public API stable.`; testFiles `["tests/**"]`; checkConfig `["jest.config.*"]`; criticalPaths `["src/auth/**"]`; install `pnpm install --frozen-lockfile`; copyIgnored `[".env"]`; knobs at DEF's values. Status **ST-A** = `ok`, `exists: true`, hash `HA`, file `F1`, `unknownKeys: []`.
- **ST-NONE** = `ok`, `exists: false`, hash `null`, file `F1`.
- **Projects and chats** (from `chatInfo`, overrides as listed):
  - **p1** `alpha`, path `C:\work\alpha`. **c1**: kind `chat`, folder `C:\work\alpha`, `projectPath` `C:\work\alpha`, no records (`lastSeq: 0`), workspace `ready`, mode `ask`. **c2**: as c1 with P1.5's RA history (holds a `userMessage`). **o1**: kind `onboarding`, same folder.
  - **p2** `beta`, path `C:\work\beta`, config CFG-A with ST-A (rebased to p2). **c3**: kind `chat`, with RA history.
- **Availability** is `on` unless a case says otherwise; the project's acknowledged notice version is the current one `V` (A4 D-NV) unless a case says "stale".
- **Shell** `fr.shell = "gitBash"` unless a case says otherwise.
- **PROP** (`ProjectConfigProposal`): test `[{ unit, pnpm test }, { lint, pnpm lint }]`; constraint `[{ types, pnpm tsc --noEmit }]`; testFiles `["tests/**", "**/*.spec.ts"]`; checkConfig `["jest.config.*"]`; criticalPaths `["src/auth/**"]`; install `pnpm install`; copyIgnored `[".env"]`. **PROP0** = every list empty, install `null`.
- **Rules:** **RA1** `ruleView({ ruleId: "r1", verdict: "allow", class: "shell", display: "allow npm test", exact: true, createdAt: "2026-12-01T10:00:00Z", interpreter: null })`; **RA2** allow, shell, `allow python *`, prefix, `interpreter: "python"`; **RD1** deny, write, `deny write secrets/**`; **RK1** ask, read, `ask read docs/**`. List answer **RL** = `{ state: "ok", hash: HC, file: RF1, rules: [RA1, RA2, RD1, RK1] }`.
- **Gate layers:** **LT-P** tests passed, checks `unit` passed 1,200 ms and `e2e` passed 65,000 ms; **LC-F** constraints failed, check `types` failed exit code 2, 3,000 ms; **LT-N** tests `notRun` with reason `denied`; **LJ(state, verdict?)** a completion layer, `checks: []`. **G-MIX** = `TaskGate { runs: 3, failedRuns: 2, last: "failed", layers: [LT-P, LC-F], changedByChecks: ["src/snap.ts"], surface: null }`.
- **Review cards** (O6 K1): **RC-AP** level `approve`, one task `t1` with summary `Fixed the login bug.` and `agentReview { level: "approve", reason: "Touches auth." }`, reasons `[{ row: "criticalPath", level: "inspect", paths: ["src/auth/a.ts"], omitted: 0 }]`, sections `rest` with `src/a.ts` (modified), mode `auto`. **RC-IN** level `inspect`, sections `criticalPaths` (flagged, `src/auth/a.ts`), `weakenedTests` (flagged, `tests/a.test.ts`), `rest` (`src/b.ts`). **RC-IN0** level `inspect`, sections `testsAndCheckConfig` (not flagged, `jest.config.js`), `rest` (`src/c.ts`), none flagged. **RC-BIG** level `inspect`, sections `criticalPaths` (flagged, 100 paths) and `weakenedTests` (flagged, 100 paths, 10 of them also in `criticalPaths`).
- **USG3** = A4's USG plus `completionJudge: { calls: 2, inputTokens: 9000, cachedInputTokens: null, outputTokens: 40 }`.

### Copy used in assertions (O9-P1, Paril 18 Dec)

The test files hold one copy table with each Appendix string verbatim, by id: S-1 to S-50, H-1 to H-10, R-1 to R-16, C-1 to C-6, B-1 to B-6, F-1 to F-10, G-1 to G-13, V-1 to V-15, I-1 to I-11, and A-1's singular forms. Where an id holds several strings separated by ` · `, a case names the one it uses ("G-1#2" = the second string of G-1; ids such as V-13a or G-9a are the Appendix's own). `<…>` slots are filled as the case says and escaped (E1). A4's strings (the notice, mode labels, `Agent:`/`Judge:` usage lines) come from A4's copy table, and P2.6's (R1's rules line, request errors, T4's key rules) from P2.6's. Where the spec reuses another method's line (G8's `workspaceBusy`, `commitFailed` and `shuttingDown` reuse `task.markDone`'s lines; V6's `shuttingDown` reuses P2.6's line) a case asserts a non-empty plain line with no raw reason, code or JSON, not a distinct one (test-question ruling, SQ3).

### Shared assertions

Every [A] case also checks, at its end:

- **KC** `expectOnlyKnownCommands(fr)` with `KNOWN_COMMANDS` unchanged from today (no new Tauri command, L2, N9), and every `daemon_request` method is in `ALLOWED_METHODS` (P1, N10).
- **NW** no method in WRITES was sent except in the step right after the case's own click or key press (N1).
- **NX** every string the case took from the wire, from a proposal or from a config value is shown escaped as plain text (E1, N2).
- **NO** the window's text (`shownText()`, every fold and expandable part opened) never contains `Always allow`, `sandbox`, `guarantee` or `proved`, nor `boundary` other than in `not a security boundary` (E5, N11), nor a raw reason, enum name or error code from the case's wire data.

---

## Fixture sanity and wire hygiene

**T-O9-01 The harness runs at $0 and the oracle is independent**
- Verifies: the $0 rule; L2, N9; O9-A19 (known commands).
- [S] No O9 test file imports `copy.ts` for an Appendix string, reads `process.env` keys, or imports `@tauri-apps/api` other than through the harness's types.
- [S] `KNOWN_COMMANDS` in the harness and the Tauri command list are the same set as before O9 (`notify_waiting` included, nothing added).
- [A] With every O9 fixture loaded and idle, FR saw only `daemon_request`, `daemon_status`, `attach_events`, `ack_events` and, where a case says, `notify_waiting`.
- Runs: [S] + [A].

**T-O9-02 The allow-list grows only with what the app sends**
- Verifies: L3, P1, N10, RW4, O9-A19.
- [S] After O9a, `ALLOWED_METHODS` in `app/src/relay/types.ts` holds `projectConfig.get`, `projectConfig.set`, `projectConfig.acknowledge`, `rules.list`, `rules.add`, `rules.remove` and `autoNotice.acknowledge`; O9b adds `onboarding.start`; O9c PR2 adds `review.answer` and `review.diff`. `gate.answer` came with O3's PR. `task.markDone`, `task.bringBack` and `chat.cancel` were already there. `daemon.shutdown` and `provider.setKey` stay off.
- [S] Every entry of `ALLOWED_METHODS` is in the Rust list in `app/src-tauri/src/relay.rs` (subset, at every O9 PR); after O9c's last PR the two sets are equal.
- [S] Each O9 PR adds to `ALLOWED_METHODS` only methods that the same PR's code sends (a grep of the PR's `daemonRequest` call sites against its additions).
- [A] Every method sent across all O9 cases is in `ALLOWED_METHODS` (KC).
- Runs: [S] + [A].

**T-O9-03 Nothing stored, no timers, no polling**
- Verifies: L4, N9, D.
- [A] With fake timers, run the settings page open with a draft, the form open, a pending gate card, a pending review card and a running gate: `appTimerCount()` equals the same fixtures' count with none of these open.
- [A] After those flows, `localStorage` and `sessionStorage` hold no key that wasn't there before, and FR saw no repeated `projectConfig.get`, `rules.list` or `review.diff` without a triggering push, reconnect or click (no poll).
- [A] A fresh `AppStore` on the same FR (an app restart) shows no draft, no opened sections and no revealed diff from before.
- Runs: [A].

**T-O9-04 Replay, reconnect and another window send no write**
- Verifies: N1, P2.6 N1, O9-A19.
- [A] Open p1's settings page, the form for PROP, a chat with a pending gate card and one with a pending review card. Push `conn("disconnected")`, then `conn("connected")` and replay every chat's history: NOTHING-SENT; the only methods sent are `chat.list`, `chat.subscribe`, `projectConfig.get`, `rules.list`, `provider.hasKey`, and `review.diff` without `reveal`.
- [A] W2X answers the gate card, the review card and the held-config card (pushes of `gateCardAnswered`, `reviewCardAnswered`, `cfgStatus(ok)`): the first window folds or clears each and sends nothing.
- [A] Opening the settings page, the form, a review section and a chat sends only reads.
- Runs: [A].

## O9a: the settings page (S)

**T-O9-05 The gear opens the page in the main pane**
- Verifies: S1, S2, O9-Q4, O9-A1.
- [A] Each sidebar project group head shows GEAR(name) beside `+` (S-1 for `alpha` and `beta`). Clicking GEAR("alpha") replaces the chat view in the main pane with PAGE; the sidebar stays.
- [A] PAGE's header reads S-2 with `alpha` and the path `C:\work\alpha` under it. There is no text input, button or menu item for the name (no rename).
- [A] Amended 25 Dec 2026 (UI-3 NL5, issue 295): Back stands before PAGE's header, no longer in it. It is the first stop of Tab on PAGE, and a press leaves PAGE.
- [A] A project display name holding HS (folder `C:\work\` + HS) shows escaped in GEAR's label and in the header.
- [R] GEAR is styled as `+` is: a muted ghost button.
- Runs: [A] + [R].

**T-O9-06 One main view at a time**
- Verifies: S1, F1, D (`mainView`).
- [A] With PAGE for p1 open: clicking chat c3 in the sidebar shows c3 and no PAGE; "New chat" shows the new-chat view and no PAGE.
- [A] With PAGE for p1 open, GEAR("beta") shows p2's page only; there is never more than one PAGE or FORM in the document.
- Runs: [A].

**T-O9-07 When the page loads the config**
- Verifies: S3, N1, O9-A1.
- [A] Opening PAGE sends one `projectConfig.get { projectId: "p1" }`. Push `conn("disconnected")`, `conn("connected")`: one more. Push `cfgStatus("p1", "ok", { hash: HB })`: one more. Push `cfgStatus("p2", …)`: none for p1.
- [A] With PAGE closed, a `cfgStatus("p1", …)` sends no `projectConfig.get` for the page (C1's card fetch, T-O9-64, is separate).
- Runs: [A].

**T-O9-08 A new get never replaces a draft**
- Verifies: S3, S7, S9, O9-A1.
- [A] p2's PAGE from CFG-A at `HA`; change Gate retries to 3. Push `cfgStatus("p2", "ok", { hash: HB })` and answer the `get` with gate retries 5 at `HB`: the control still shows 3; S-37 and S-38 show. Save sends `baseHash: HA` (the draft's hash), not `HB`.
- [A] Click Reload (S-38): the draft becomes the `HB` values (gate retries 5), the line goes, Save is disabled (no change), and a later Save sends `baseHash: HB`.
- [A] A status with the same hash `HA` while the draft exists shows no Reload line.
- Runs: [A].

**T-O9-09 A get while held keeps the draft and disables Save**
- Verifies: S3, S7, H2, O9-A4.
- [A] p2's PAGE with a draft (gate retries 3). Push `cfgStatus("p2", "changedOutside", { hash: HB, changes: [] })`: HELD shows at the top of PAGE; the draft is still shown; Save is disabled.
- [A] Push `cfgStatus("p2", "ok", { hash: HA })` (back to the draft's base): HELD goes; Save is enabled again with the draft intact.
- Runs: [A].

**T-O9-10 An unreadable config shows nothing editable**
- Verifies: S3, H4.
- [A] `projectConfig.get` answers `config: null` and status `unreadable`, `problem: { kind: "syntax" }`: PAGE shows HELD first, and no check, glob, criteria, install or knob input; Save is absent or disabled; the Rules section still shows. From O9b on, "Run onboarding again" shows too.
- Runs: [A].

**T-O9-11 Sections in deep dive 1's order**
- Verifies: S4.
- [A] PAGE's section headings read, in order: S-3, S-4, S-5, S-6. O9a has no S-43 button, not even a disabled one (S13); from O9b on it follows S-6. Under S-3, in order: S-7's two lists (Tests, Constraints), S-23, S-25, S-10 with S-11, S-13's two lists with S-14. Under S-4: S-16 with S-17, S-18 with S-20. Under S-5: S-21, S-27 with S-28, S-29 with S-30.
- Runs: [A].

**T-O9-12 Check lists: add, remove, reorder**
- Verifies: S4, S8 (new-check defaults), O1 C3 (run order), O9-A2.
- [A] Each check row shows S-8's four fields. Tests > Add (S-9#1) adds a row with folder `.` and time limit 10. Constraints > Add likewise.
- [A] Move down on `unit` puts `e2e` first; Save sends `test: [e2e, unit]`. Move up on the first row and Move down on the last are disabled or do nothing. Remove on `e2e` drops it; Save sends `test: [unit]`.
- Runs: [A].

**T-O9-13 Glob lists and the empty-surface line**
- Verifies: S4, S-15.
- [A] Test files, Check config, Critical paths and Ignored files to copy each show one entry per row with Add and Remove; Add then typing `src/**` and Save sends it as one array entry.
- [A] S-15 shows when Test files and Check config are both empty (DEF), and not when either has one entry. Removing the last entry of both makes it appear before any Save.
- Runs: [A].

**T-O9-14 Save sends the whole config with the status hash**
- Verifies: S7, O1 P2, O9-A2.
- [A] p2's PAGE (CFG-A, `HA`). Change every field once: a check's name, command, folder and time limit; add a constraint; criteria; each of the four glob lists; install; each of the four knobs (Default mode to Accept edits). Save sends exactly one `projectConfig.set { projectId: "p2", baseHash: HA, config }` whose `config` has all 12 fields at the values shown, unchanged fields included.
- [A] Save is pressed by the user's click only (NW).
- Runs: [A].

**T-O9-15 When Save is disabled**
- Verifies: S7, O1 W3, O9-A2.
- [A] No change: Save disabled. Change gate retries 2 → 3: enabled; back to 2: disabled (no change from the base).
- [A] With a change: push `conn("disconnected")`: disabled; reconnected: enabled. `fr.hold("projectConfig.set")` then Save: disabled while in flight, and a second click sends nothing.
- [A] With a change and a `changedOutside` or `unreadable` status: disabled (T-O9-09).
- Runs: [A].

**T-O9-16 Discard changes**
- Verifies: S7.
- [A] Change three fields; click S-34#2: every field shows its base value, S-35 goes, Save is disabled, nothing is sent.
- Runs: [A].

**T-O9-17 A draft is kept in memory per project**
- Verifies: S7, D, O9-Q4, O9-A2.
- [A] p2's PAGE, change gate retries to 4; open c3; reopen GEAR("beta"): the control shows 4 with S-35. GEAR("alpha") shows p1's own values with no S-35.
- [A] A fresh `AppStore` on the same FR shows p2's saved values, no S-35 (in memory only, L4).
- Runs: [A].

**T-O9-18 Window checks at and past each cap**
- Verifies: S8, O1 C3, C4, O9-Q17, O9-A2.
- [A] Each row edits one field of CFG-A on p2's PAGE and presses Save. "OK" means `projectConfig.set` is sent; "blocks" means no `set`, Save stays usable once fixed, and the S-39 line shown sits at that field:

  | Field | OK | Blocks (S-39 line) |
  | --- | --- | --- |
  | check name | 80 characters; 80 astral characters (`"😀".repeat(80)`) | empty ("Name this check."); 81 characters and 81 astral ("Use at most 80 characters.") |
  | check command | 500 characters | empty ("Give this check a command."); 501 ("Use at most 500 characters."); with LF; with CR alone ("Keep it on one line.") |
  | check folder | 260 characters | 261; a two-line value |
  | time limit | 1; 60 | 0; 61; `1.5` ("Use 1 to 60 minutes.") |
  | gate retries | 0; 10 | -1; 11 ("Use 0 to 10.") |
  | tests list | 20 checks | 21 checks ("At most 20 checks in a list.") |
  | constraints list | 20 checks | 21 checks |
  | names across lists | `unit` in tests, `types` in constraints; `unit` and `Unit` (O1 C3: compared case-sensitively) | `unit` in tests and `unit` in constraints; two `unit` in tests ("Another check already has this name.") |
  | a glob list | 200 entries; an entry of 300 characters | 201 entries ("At most 200 entries in a list."); an entry of 301 |
  | install | empty; 500 characters | 501; with LF |
  | criteria | 1,000 characters, line breaks included | 1,001 characters ("Use at most 1,000 characters.") |

- [A] The counter (S-12) shows `1,000 of 1,000 characters` at the edge and `1,001 of 1,000 characters` one past it; an astral character counts as one.
- Runs: [A].

**T-O9-19 The daemon stays the authority**
- Verifies: S8, O1 W5, O9-A2.
- [A] Save answers `rpcError(-32602, "invalidConfig", { field: "testFiles" })`: the line shows at the Test files list. `field: "test[0].command"`: at `unit`'s command. `field: "copyIgnored[0]"`: at that entry.
- [A] `invalidConfig` with no `field`: S-40 shows above Save. With `field: "v"` (a field the page doesn't show): S-40 above Save.
- [A] A check name ` unit` (leading space), which S8's list doesn't name, is sent; the daemon's `invalidConfig` with `field: "test[0].name"` shows at that name.
- Runs: [A].

**T-O9-20 Glob syntax is checked only by the daemon**
- Verifies: S8, O9-Q17.
- [A] Test files entry `a/../b`, `!x`, `C:foo`: Save sends each (no window check); `invalidConfig { field: "testFiles[1]" }` shows S-40's field line at that entry, never a window-made glob message.
- Runs: [A].

**T-O9-21 The caps come from the generated constants**
- Verifies: S8 (settled contradiction: generated constants file).
- [S] The window checks import their caps (80, 500, 260, 300, 20, 200, 1 to 60, 0 to 10, 1,000) from the generated constants file under `app/src/generated/` made from O1 P6; that file is covered by P1.0's freshness check.
- [R] No cap is written as a literal in the settings or form code.
- Runs: [S] + [R].

**T-O9-22 Answers to Save**
- Verifies: S9, E5, O9-A2.
- [A] Success `{ hash: HB }`: the page sends one `projectConfig.get`; after its answer the draft is the saved values at `HB`, S-36 shows, S-35 goes, Save is disabled.
- [A] `hashMismatch`: S-37 with S-38; the draft stays until Reload (T-O9-08).
- [A] `configHeld` and `configUnreadable`: HELD shows on the page (H3, H4 from the status the page then gets).
- [A] `rpcError(-32603)` and `disconnected()`: P2.6's request error line, a non-empty plain line; no `-32603`, `internal` or JSON in the text (NO) (test-question ruling, SQ3).
- [A] `rpcError(-32602, "unknownProject")`, from Save or from the page's `get`: S-50.
- Runs: [A].

**T-O9-23 Unknown keys and the file path**
- Verifies: S10, S11, L2, E1.
- [A] Status `unknownKeys: ["judge", "test[0].owner", HS]`: S-41 lists the three, the third escaped.
- [A] S-42 shows `F1` escaped with a copy button; the copy button writes `F1` to the clipboard (the webview's own); no `open_url` and no new command is called. A file path holding HS shows escaped.
- Runs: [A].

**T-O9-24 What the page leaves out**
- Verifies: S12, F10, O1 C7, O9-P2 (Paril, 18 Dec).
- [A] PAGE and FORM have no control labelled or describing: a completion judge on/off, isolation, a test writer, plan review, preferences, a shell choice, an install time limit, or "run these checks without asking" (any tick whose label contains "without asking").
- Runs: [A].

**T-O9-25 The knob controls**
- Verifies: S5, O9-A3.
- [A] Default mode offers S-22's three; Gate retries is a number input bounded 0 to 10; When checks keep failing offers S-26's two, sending `ask` and `showPlan`; Review minimum offers S-19's three, sending `auto`, `approve`, `inspect`, with S-20 under it. Each choice changed and saved sends its wire value.
- Runs: [A].

**T-O9-26 Auto is offered only when available**
- Verifies: S5, N6, A4 M2, X2, O9-A3.
- [A] `fr.availability = "off"`: Default mode offers Ask and Accept edits only; no keyboard or click reaches Auto. With the key absent: the same. `"dev"` and `"on"`: Auto is offered. An unknown value (`"maybe"`): treated as `off`.
- Runs: [A].

**T-O9-27 Picking Auto opens A4's notice, acknowledge only**
- Verifies: S5, N1, N6, O9-Q8, O9-A3.
- [A] p2's PAGE, stale acknowledgement. Pick Auto: NOTICE opens with A4's text for `beta`, its pinned hash unchanged. TURNON sends exactly one `autoNotice.acknowledge { projectId: "p2", version: V }`, no `chat.setMode` and no `projectConfig.set`. On success the control shows Auto, S-35 shows, Save is enabled; Save then sends `defaultMode: "auto"`.
- [A] Pick Auto again, NOTNOW: the control shows the previous value; nothing sent. Esc: the same. TURNON answered with an error: the previous value, the dialog's error line, no `set`.
- [A] The dialog follows A4 N1 (Not now first and focused; Y/A/N/T stand down while open).
- Runs: [A].

**T-O9-28 The acknowledgement stays after Discard**
- Verifies: S5 (Fable fix 7).
- [A] After T-O9-27's TURNON success and the daemon's `autoNotice.status` for p2 at `V`, click Discard changes: the control shows Ask. Pick Auto again: no NOTICE; the control shows Auto unsaved.
- Runs: [A].

**T-O9-29 Picking Auto with the current notice acknowledged**
- Verifies: S5.
- [A] p2 acknowledged at `V`: picking Auto opens no dialog, sends nothing, and shows Auto unsaved.
- Runs: [A].

**T-O9-30 The line for an Auto default not taken (O9-P3, Paril 18 Dec)**
- Verifies: S6, N6, O9-A3.
- [A] CFG-A with `defaultMode: "auto"`, availability `on`, stale acknowledgement: S-32 and S-33 show under the control. S-33 opens NOTICE; TURNON sends `autoNotice.acknowledge`; after the `autoNotice.status` the line goes, the control still shows Auto, and Save stays disabled (the draft is unchanged).
- [A] The same with availability `off`: S-31 shows, no S-33 and no S-32; the control still shows Auto though it can't be picked.
- [A] Availability `on`, current acknowledgement: no line.
- Runs: [A].

**T-O9-31 An unchanged Auto may be saved back**
- Verifies: S7, N6, O9-A3.
- [A] CFG-A with `defaultMode: "auto"`, availability `off`. Change gate retries to 3 and Save: `config.defaultMode` is `"auto"`.
- [A] CFG-A with `defaultMode: "ask"`, availability `off`: no Save ever sends `"auto"`. Availability `on`, stale: no `set` with `"auto"` is sent unless TURNON succeeded first.
- Runs: [A].

**T-O9-32 Run onboarding again**
- Verifies: S13, O7 G1, G2. In O9b's PR: O9a has no such button (S13).
- [A] p1's group with `projectPath` `C:\work\alpha`: S-43 (with S-44) sends `onboarding.start { folder: "C:\\work\\alpha" }`; on `{ chatId: "o2", projectId: "p1" }` the main pane shows chat o2.
- [A] A group whose chats have no `projectPath`: the folder is the newest chat's folder (`groupsOf`).
- [A] Errors: `readOnly` S-45; `configHeld` C-4; `configUnreadable` C-6; `onboardingRunning` S-46; `projectAskPending` S-47.
- [A] Disabled while disconnected and while the call is in flight.
- [A] With an unsaved draft for p1: after the run opens, GEAR("alpha") still shows the draft with S-35.
- Runs: [A].

## O9a: the held-config card (H)

**T-O9-33 Where the card comes from and when it clears**
- Verifies: H1, O9-A4.
- [A] `cfgStatus("p2", "changedOutside", …)` shows HELD; so does a `projectConfig.get` answer whose status is `changedOutside` with no push. `cfgStatus("p2", "ok", …)` clears it in every place it showed.
- Runs: [A].

**T-O9-34 The card shows in two places, with one line under the status line**
- Verifies: H2, O9-Q5, O3 B4, O9-A4.
- [A] p2 `changedOutside`, p1 `ok`: HELD at the top of p2's PAGE and above c3's composer. c1's view (p1) shows no HELD.
- [A] Under the status line, after P2.6 R1's rules line when that shows, p2 has one line, H-9#1 with its H-10 button, and no change list or Acknowledge. It shows with c3, c1 or p2's PAGE open. With p1 `unreadable` too there are two lines, p1's H-9#2. H-10 opens p2's PAGE, with HELD at the top, and sends no write.
- [A] A gate that stopped on the card (a `finish_task` error result, then `taskState waiting`) leaves HELD above the composer of that chat.
- [A] In O9b's PR: p1 `changedOutside` with o1 open (no composer): HELD sits above B-2's line, in document order (test-question ruling, SQ15).
- Runs: [A].

**T-O9-35 The change list**
- Verifies: H3, E1, O1 H6, O9-A4.
- [A] `changedOutside` with `changes`: `defaultMode` ask → auto; `criteria` "a" → "b"; `install` "" → `npm ci`; `testFiles` added `tests/**`; `criticalPaths` removed `src/auth/**`; check `unit` attribute `command` `pnpm test` → `pnpm test --watch=false`; `order` (no `check`) `unit,e2e` → `e2e,unit`; an added check `lint` (three entries: `command` `pnpm lint`, `folder` `.`, `timeoutMinutes` `10`); a removed check `e2e` (three entries in `before`). HELD shows H-1 for `beta`, then one line per change in H-2's forms, labelled as H3 now says (test-question ruling, SQ5): field names by H-3; knob values by S-19, S-22 and S-26 (`Ask → Auto`, never `ask → auto`; `showPlan` as S-26#2's label); a check's attributes by S-8's labels (`Command`, `Folder`, `Time limit (minutes)`, never `command` or `timeoutMinutes`); the order change by H-2's last line, H-2#5; `lint`'s name, command, folder and time limit in full; `e2e`'s the same.
- [A] A change value holding HS (an added command) shows escaped.
- Runs: [A].

**T-O9-36 Only comments changed**
- Verifies: H3, O9-A4.
- [A] `changedOutside` with `changes: []`: H-1 and H-4, with Acknowledge (H-5).
- Runs: [A].

**T-O9-37 Acknowledge sends the hash shown**
- Verifies: H3, O1 P3, N1, O9-A4.
- [A] HELD for p2 at `HB`. Acknowledge sends one `projectConfig.acknowledge { projectId: "p2", hash: HB }`; after `cfgStatus(ok)` the card goes. Nothing is sent before the click.
- Runs: [A].

**T-O9-38 A stale acknowledgement**
- Verifies: H3, O9-A4.
- [A] HELD at `HB`; Acknowledge answers `hashMismatch`: Acknowledge is disabled with H-6. Push `cfgStatus("p2", "changedOutside", { hash: HC })`: the newer list shows and Acknowledge is enabled; a click sends `hash: HC`.
- [A] Race: `fr.hold("projectConfig.acknowledge")`, click at `HB`, push the `HC` status, then reject with `hashMismatch`: Acknowledge is enabled at once (the shown hash is no longer the failed one), with no H-6.
- Runs: [A].

**T-O9-39 Acknowledge answered `configUnreadable`**
- Verifies: H3, H4, O9-A4.
- [A] HELD at `HB`; Acknowledge answers `configUnreadable`: one `projectConfig.get { projectId: "p2" }` follows; its status `unreadable`, `problem: { kind: "locked" }` turns the card into H4's form.
- Runs: [A].

**T-O9-40 The unreadable card**
- Verifies: H4, E1, O1 P4, O9-A4.
- [A] For each `problem.kind` in `syntax`, `notUtf8`, `empty`, `version`, `tooLarge`, `locked`, `io`: H-7 with the matching H-8 phrase and `F1`, a copy button, and no Acknowledge.
- [A] `wrongType` with `field: "gateRetries"` and `invalidValue` with `field: "test[1].command"`: the H-8 phrase names the field; a `field` of HS shows escaped.
- [A] An unknown `kind` (`"weird"`): H-8a, never `weird` (E5).
- Runs: [A].

**T-O9-41 Cards are buttons only and not accented**
- Verifies: H5, O9-Q12 (also C2, G5 and V for their cards).
- [A] Each PR checks its own card (O9a: HELD). With HELD, the onboarding card, a gate card and a review card each shown and focus outside the composer: `Y`, `A`, `N`, `T`, Enter (nothing focused) send nothing. Only a click (or Enter on a focused button) acts.
- [A] None of the four cards carries the live ask card's accent class.
- [R] Visual check: only the live ask card is accented.
- Runs: [A] + [R].

## O9a: the rules list (R)

**T-O9-42 The list's rows**
- Verifies: R1, E1, O9-A5.
- [A] Opening PAGE sends `rules.list { projectId: "p1" }`; with RL, the Rules section shows R-1's three columns and four rows: `display` (escaped), Exact or Prefix (Exact for RA1, Prefix for RA2, empty for RD1 and RK1, which carry no `exact`), and the date of `createdAt`. No row repeats the verdict or class beside `display` (R1).
- [A] A rule with no `createdAt`, or one that isn't a date, shows an empty Added cell: no date text, never `undefined` or `Invalid Date` (test-question ruling, SQ17). A `display` holding HS shows escaped.
- [A] `rules: []`: R-15.
- Runs: [A].

**T-O9-43 When the list is fetched again**
- Verifies: R1, O9-A5.
- [A] With PAGE open: `conn("disconnected")`, `conn("connected")` sends `rules.list` again; a successful Add and a successful Remove each send it again; `note("rules.status", { projectId: "p1", … })` sends it; a `rules.status` for p2 doesn't.
- Runs: [A].

**T-O9-44 "(evidence in Auto)"**
- Verifies: R2, A4 B2, B4, O9-A5.
- [A] Availability `on` and `dev`: RA1's and RA2's rows end with R-3; RD1's and RK1's don't. Availability `off`: no row shows R-3.
- [A] The mark follows `RuleView.verdict` (test-question ruling, SQ2): a rule with `verdict: "allow"` and a `display` not starting `allow ` shows R-3; a rule with `verdict: "deny"` and a `display` starting `allow ` doesn't.
- Runs: [A].

**T-O9-45 The interpreter warning**
- Verifies: R3, A4 X5, O9-Q3, O9-A5.
- [A] RA2 (`interpreter: "python"`) shows R-4 with `python`. A rule with `interpreter` HS shows R-4 with ESC(HS). Rows with `interpreter: null` show no R-4, also an allow prefix rule on `python` that the daemon sent with `null`.
- [S] No app source file under `app/src` holds an interpreter or command-name list (`python`, `node`, `pwsh`, `powershell`, `bash`, `ruby`, `perl` appear in no O9 source string or array).
- Runs: [A] + [S].

**T-O9-46 Remove confirms once**
- Verifies: R4, P2.6 T4, N1, O9-A5.
- [A] Remove (R-5) on RA1 shows R-6 with R-8's buttons; on RD1 and RK1 shows R-7. Cancel sends nothing; Esc closes the confirmation and sends nothing; Enter with no confirmation button focused does nothing; Enter on the focused Remove sends.
- [A] Confirming sends exactly `rules.remove { projectId: "p1", ruleId: "rd1" }`, with no `chatId`, no `askId` and no `baseHash` (test-question ruling, SQ1).
- Runs: [A].

**T-O9-47 Remove's errors**
- Verifies: R4, O9-A5.
- [A] `unknownRule`: R-9, then `rules.list` is sent. `rulesHeld` and `rulesUnreadable`: R-13. `unknownProject`: S-50. R-16 never shows for a Remove (a list-side remove never answers `hashMismatch`; R-16 is `rules.add`'s, T-O9-50) (test-question ruling, SQ1).
- Runs: [A].

**T-O9-48 Remove and Add disabled while disconnected or in flight**
- Verifies: R4, R5, O9-A5.
- [A] `conn("disconnected")`: every Remove and the Add button are disabled. Reconnected: enabled.
- [A] `fr.hold("rules.remove")`, confirm a Remove: every other Remove and Add are disabled until it settles; the same for `fr.hold("rules.add")`.
- Runs: [A].

**T-O9-49 Add: deny and ask only, text as typed**
- Verifies: R5, RW2, N5, Q5, O9-A5.
- [A] The Add form (R-10, R-11) offers verdict Deny or Ask, and no Allow in any control, option or hidden input. It has no "exact" tick (R5).
- [A] Deny, Shell, command `python  "my dir/x.py" --flag` (two spaces, quotes): sends `rules.add { projectId: "p1", baseHash: HC, rule: { verdict: "deny", class: "shell", command: "python  \"my dir/x.py\" --flag" } }`, the command byte for byte.
- [A] Ask, Read, glob `docs/**`: `rule: { verdict: "ask", class: "read", glob: "docs/**" }`, no `command` or `exact`. Write likewise.
- [A] With `rules.list`'s `hash: null` (no rules file): `baseHash: null`.
- [A] The Shell command field is one line (a pasted line break shows at the field as an escape (E3); the window never splits the text, and either its own one-line check or the daemon's `invalidRule` refuses it at the field).
- Runs: [A].

**T-O9-50 Add's errors**
- Verifies: R5, O9-A5.
- [A] `invalidRule`: R-12 at the pattern field; the form keeps its input. `hashMismatch`: R-16 and a refetch. `rulesHeld` and `rulesUnreadable`: R-13. `unknownProject`: S-50.
- Runs: [A].

**T-O9-51 While the rules are held**
- Verifies: R6, P2.6 R1, O9-A5.
- [A] `rules.list` with `state: "changedOutside"` (and the matching `rules.status`): P2.6 R1's line with its Acknowledge leads the Rules section, the file's current rules are listed, and every Remove and Add is disabled. Acknowledge sends `rules.acknowledge` as P2.6 does. After `state: "ok"`, they are enabled.
- [A] `state: "unreadable"`, `rules: []`: R1's unreadable line, no Acknowledge, Add disabled.
- Runs: [A].

**T-O9-52 The built-in part**
- Verifies: R7, A4 X5, O9-A5.
- [A] The Rules section shows R-14's heading and three lines, read-only (no button or input in that part).
- [S] R-14's text, as rendered, holds no command name (no word from T-O9-45's list, nor `git`, `rm`, `curl`, `npm`) and no class table.
- Runs: [A] + [S].

**T-O9-53 A prompt's Undo for a rule removed from the list**
- Verifies: R4, RW3, P2.6 P6, O9-A5.
- [A] c2 holds a folded prompt "Always allowed: `npm test`" with Undo, from `permissionAnswered { ruleId: "r1" }`. Remove RA1 from p1's list. Then Undo in c2 sends `rules.remove { projectId, ruleId: "r1", chatId: "c2", askId }`; it answers `unknownRule`: the line reads P2.6 P6's "That rule was already removed." and the Undo button is gone.
- Runs: [A].

## O9a: the rules wire (RW), daemon tests in RW's PR (O9-A5a)

**T-O9-54 `rules.list`'s shape in each state**
- Verifies: RW1, O9-A5a.
- [I] Seeded rules file with an allow exact `npm test`, an allow prefix `python`, a deny write glob, an ask read glob and a deny `git push`: `rules.list` returns `state: "ok"`, `hash` (the file's SHA-256), `file`, and five `RuleView`s with `ruleId`, `verdict`, `class`, `display` (P2.1 R6's full form, such as `deny shell git push`), `exact` set only on the shell `allow` rules, `createdAt` when stored, `interpreter`.
- [I] No rules file: `hash: null`, `rules: []`, `state: "ok"`. An unknown project: `unknownProject`.
- [I] An `allow` rule that fails P2.1 R6 beside a valid one: only the valid one is listed, `rules.status` names the other in `ignoredRuleIds`, and `rules.remove` takes it out by id (Fable 21 Dec; Paril may veto).
- [I] An outside edit adding a deny rule: `state: "changedOutside"`, and `rules` are the file's current rules, the new one included. A file that doesn't parse: `state: "unreadable"`, `rules: []`.
- Runs: [I].

**T-O9-55 The `interpreter` word**
- Verifies: RW1, O9-Q3, O9-A5a.
- [U] For every word on P2.1 P4's interpreter list, a prefix `allow` shell rule on that word gives `interpreter` equal to the word; `python` gives `"python"`.
- [U] `pwsh` (not on P4's list) gives `null`; an exact allow on `python` gives `null`; a prefix deny or ask on `python` gives `null`; a read or write rule gives `null`.
- [S] The code reads P4's list and holds no second name list.
- Runs: [U] + [S].

**T-O9-56 `rules.add` refuses allow**
- Verifies: RW2, N5, O9-A5a.
- [I] `rules.add` with `verdict: "allow"` answers -32602 `invalidRule`; the rules file's bytes and the recorded hash are unchanged; no `rules.status` is sent; no diagnostics line is written.
- Runs: [I].

**T-O9-57 `rules.add`'s rule shapes**
- Verifies: RW2, O9-A5a.
- [I] `shell` with `command: "python \"my dir/x.py\""` is parsed by P2.1's parser into the words `python`, `my dir/x.py`, stored with `exact` false; the rule matches that command, also with more words after it (P2.1 R4), and not `python other.py`.
- [I] Each is `invalidRule` and writes nothing: `shell` with `glob`; `read` with `command`; any rule with `exact`, `null` included (Fable 21 Dec; Paril may veto), or another unknown field; `shell` with `a && b`, `a | b` or `$(x)` (not one simple command); an empty command; a glob that fails P2.1 R6.
- [I] A valid add stores a new UUIDv7 `ruleId` and a `createdAt`, and the next permission check in a chat of the project uses it (P2.4 AU2): a deny rule on `rm -rf build` denies that command at once.
- Runs: [I].

**T-O9-58 Error order: unreadable, held, then stale; a remove never stale**
- Verifies: RW2, RW3, O9-A5a.
- [I] `rules.add`: an unreadable file with a stale `baseHash` answers `rulesUnreadable`; a `changedOutside` file with a stale `baseHash` answers `rulesHeld`; an `ok` file with a stale `baseHash` answers `hashMismatch`; an unknown project id answers `unknownProject`. Nothing is written in any.
- [I] List-side `rules.remove`: unreadable answers `rulesUnreadable` and `changedOutside` answers `rulesHeld`; a well-formed unknown project id answers `unknownRule` and makes no file, and a malformed one a plain -32602 (Fable 21 Dec; Paril may veto). It carries no `baseHash` and never answers `hashMismatch`: after another connection's `rules.add` changed the file (and its recorded hash), a remove of an existing rule id succeeds and returns the new `{ hash }` (test-question ruling, SQ1).
- Runs: [I].

**T-O9-59 Writes keep the file and report**
- Verifies: RW2, RW3, O9-A5a.
- [I] A file with comments and an unknown key: after an add and a list-side remove, both survive byte for byte where untouched; the recorded hash equals the new file's hash, so the state stays `ok`; each write sends one `rules.status`; `rules.add` returns `{ ruleId, hash }` and `rules.remove` returns `{ hash }`, each the new file's hash.
- [S] A1's golden verdict files are byte-identical before and after RW's PR.
- Runs: [I] + [S].

**T-O9-60 The amended `rules.remove`**
- Verifies: RW3, O9-A5a.
- [I] Without `chatId` and `askId`: a deny rule and an ask rule are each removed; while held, `rulesHeld` or `rulesUnreadable`. With only `chatId`, or only `askId`: -32602 and nothing removed.
- [I] With both (the prompt's Undo): removing an allow rule works as P2.4 AU3 does; removing a deny rule that way is refused as today. On a file that became unreadable, Undo answers `unknownRule` and Always allow answers `ruleSaved: false`, as before RW (Fable 21 Dec; Paril may veto).
- [I] A list-side removal stores no `permissionRuleUndone` record in any chat.
- Runs: [I].

**T-O9-61 No agent can reach the rules methods**
- Verifies: RW4, O9-A5a.
- [I] A caller inside an agent job (P2.4 C1's check) gets -32004 on `rules.list`, `rules.add` and `rules.remove`; the file is unchanged.
- Runs: [I].

**T-O9-62 The record of changes holds no pattern**
- Verifies: RW5, O9-A5a.
- [I] Add a deny rule whose command holds a canary `ZqPattern-91c`, then remove it from the list: the diagnostics log gains exactly two lines, each with the project id, the rule id, `deny`, and `add` or `remove`; `ZqPattern-91c` appears in no log line.
- Runs: [I].

**T-O9-63 RW's bookkeeping**
- Verifies: RW4, RW5.
- [S] `rules.list` and `rules.add` are in `relay.rs`'s allow-list; `InvalidParamsReason` gains `invalidRule`, `rulesHeld`, `rulesUnreadable`; the generated TypeScript is fresh; `PROTOCOL_VERSION` rises once for the stack.
- Runs: [S].

## O9b: the onboarding card (C)

**T-O9-64 The card shows when every condition holds**
- Verifies: C1, O7 C1, C2, O9-A6.
- [A] Open c1 (kind `chat`, no records, workspace `ready`); `projectConfig.get` for p1 answers ST-NONE with DEF; no onboarding chat in the sidebar: the card shows above the composer. Opening c1 sent one `projectConfig.get`; a reconnect while c1 is open sends one more.
- [A] Workspace `preparing` (not one of the three excluded states): the card shows. The card sends no write by itself.
- Runs: [A].

**T-O9-65 Each condition alone hides it**
- Verifies: C1, O9-A6.
- [A] From T-O9-64, each row changes one fact; no card shows:

  | Changed fact |
  | --- |
  | the chat is o1 (kind `onboarding`) |
  | the chat holds a `userMessage` (c2) |
  | workspace `readOnly`; `failed`; `damaged` |
  | config `exists: true`, `ok` |
  | config `exists: false`, state `changedOutside` (a deleted file with a recorded hash) |
  | config `unreadable` |
  | o1 in the sidebar with state `running` |
  | o1 with its workspace `preparing` and no records |

- [A] o1 finished, stopped or abandoned with no proposal: the card shows again (offering Set up). The same for a run that never started, whose only record is an error (C5's look reads it once).
- Runs: [A].

**T-O9-66 A first `modeChanged` record doesn't hide it**
- Verifies: C1, O8 F5, O9-A6.
- [A] c1 in Accept edits whose only record is `modeChanged acceptEdits` at seq 1 (`lastSeq: 1`): the card shows.
- Runs: [A].

**T-O9-67 The card's text and buttons**
- Verifies: C2, H5.
- [A] C-1, C-2, and C-3's Set up and Skip; nothing else is clickable on it. Keys: T-O9-41.
- Runs: [A].

**T-O9-68 Set up**
- Verifies: C3, O7 G1, G2, N1, O9-A6.
- [A] Set up sends `onboarding.start { folder: "C:\\work\\alpha" }` (c1's folder); on `{ chatId: "o2", projectId: "p1" }` chat o2 opens.
- [A] Errors show their lines as T-O9-32's (`readOnly`, `configHeld`, `configUnreadable`, `onboardingRunning`, `projectAskPending`).
- [A] `configHeld` with a re-get that answers `changedOutside`: HELD takes the card's place (C1, H2).
- [A] Disabled while disconnected; while `onboarding.start` is held; and while Skip's `projectConfig.set` is held (either call in flight disables both).
- Runs: [A].

**T-O9-69 Skip**
- Verifies: C4, O7 W2, O1 W6, O9-A6.
- [A] Skip sends `projectConfig.set { projectId: "p1", baseHash: null, config: DEF }`, every field present.
- [A] On the `{ hash: HA }` answer, before any status, the card goes (test-question ruling, SQ11). Separately, with `fr.hold("projectConfig.set")`, a `cfgStatus("p1", "ok", { exists: true, hash: HA })` pushed before the answer makes the card go at once (whichever comes first). A new chat of p1 shows no card.
- [A] Skip answered `hashMismatch` (a file appeared meanwhile): the config is fetched again, and the card stays until a status or that re-get shows `exists: true`. C4 names no line for it. Any other error shows a line on the card.
- Runs: [A].

**T-O9-70 A message ends the card in that chat only**
- Verifies: C5, O7 C3.
- [A] Type and send a message in c1: the card goes from c1. Create a new chat c4 of p1 (still `exists: false`): c4 shows the card.
- Runs: [A].

**T-O9-71 An unreviewed draft is offered in place of Set up (O7-P1, Paril 18 Dec)**
- Verifies: C5, C-5.
- [A] o1 holds an `onboardingProposal` (PROP), p1 still `exists: false`, o1 finished: c1's card shows C-5's line and its "Review the draft" button, and no Set up. The button opens FORM for o1's proposal (`proposalChatId` o1, `returnChatId` c1, D); no `onboarding.start` is sent.
- [A] After the form's Skip or Accept writes the config (`exists: true`), no card shows.
- [A] The look (C5 after 00ce439): one `chat.subscribe { chatId: "o1", afterSeq: 0 }` and one `chat.unsubscribe` for o1; a second new chat of p1 reads nothing again; a reconnect looks once more.
- [A] No look at an onboarding chat that is `stopped`, `running`, has `openTask` true or `lastSeq` 0, or is another project's; and none when C1 wouldn't show the card (c2 open, or `exists: true`).
- [A] Three finished onboarding chats, the newest without a proposal: read newest first, stopping at the first with one; the oldest is never read, and the form shows that chat's draft.
- [A] Until the replay reaches the `lastSeq` the subscribe answered, the card offers neither Set up nor "Review the draft". A failed subscribe: neither, until the next `chat.list` or reconnect looks again.
- [A] A run that ends with a draft while c1 is open: the card shows, offering the draft.
- Runs: [A].

## O9b: the onboarding chat (B)

**T-O9-72 Its name**
- Verifies: B1, O7 H9, O9-A7.
- [A] o1 is named B-1 in the sidebar row and in the chat header, with no title from records.
- Runs: [A].

**T-O9-73 No composer, no mode indicator, Stop works**
- Verifies: B2, O7 H3, H4, H7, O9-Q15, O9-A7.
- [A] Opening o1 shows B-2 for `alpha` in place of the composer; there is no textbox labelled "Message" and no mode indicator; Shift+Tab sends no `chat.setMode`.
- [A] While o1 is `running`, or its private copy is still being made, Esc and the Stop control send `chat.cancel { chatId: "o1" }`. Once it has stopped, neither does.
- Runs: [A].

**T-O9-74 No task actions**
- Verifies: B2, O7 H5, O9-A7.
- [A] o1 with an open task (`taskState running`, then `waiting`): no Mark done, Close task or Discard button, and no Bring back now.
- Runs: [A].

**T-O9-75 Notes and the limit stop**
- Verifies: B3, O7 P3, R9, O9-A7.
- [A] An `onboardingListing` note whose text holds canary `ZqListing-4d` and an `onboardingLastCall` note show as B-3's two quiet lines; `ZqListing-4d` is nowhere in `shownText()`.
- [A] An `error` of kind `onboardingLimit` shows its own `message` as sent: B-6 in one row, B-6a in the other, and no raw `onboardingLimit`. The window's copy module holds neither string (B3).
- Runs: [A].

**T-O9-76 The proposal row**
- Verifies: B4, O7 W1, O9-A7.
- [A] `proposalEv` with PROP shows B-4 filled with exactly `2 tests, 1 constraint, 2 test-file patterns, 1 check-config pattern, 1 critical path, an install command, 1 ignored-file pattern` (B-4a's order, joined by a comma and a space, singular forms from A-1 at 1) and B-5 (test-question ruling, SQ14; singulars from A-1). PROP0 shows B-4b and B-5.
- [A] A proposal with only `test: [{ unit, pnpm test }]` and `install: null`: B-4 filled with exactly `1 test`; no zero count and no install item.
- [A] B-5 opens FORM; Close; B-5 again opens FORM again with the same items, unticked. Opening sends no method with the proposal or its ids.
- Runs: [A].

## O9b: the form (F)

**T-O9-77 The form is a main-pane page**
- Verifies: F1, O9-Q4.
- [A] FORM replaces the chat view in the main pane, titled F-1 for `alpha`; the sidebar stays; only one main view shows.
- Runs: [A].

**T-O9-78 First run: nothing accepted by default**
- Verifies: F2, F3, N3, O7 W4, O9-A8.
- [A] p1 at ST-NONE, PROP: every proposed item (two tests, one constraint, each glob, the install, the copy entry) is a row with F-2 and an unticked tick; values verbatim; the criteria box is empty.
- [A] Accept with nothing ticked sends `projectConfig.set { projectId: "p1", baseHash: null, config: DEF }`.
- [A] A proposed command and a glob holding HS show escaped; ticking and accepting sends the raw values byte for byte.
- Runs: [A].

**T-O9-79 Exactly what was ticked**
- Verifies: F3, F4, F5, F8, N3, N4, O9-A8.
- [A] Tick `unit`, `types` and `tests/**`; type `Keep the API stable.`; tick F-4. Accept sends `config.test = [{ name: "unit", command: "pnpm test", folder: ".", timeoutMinutes: 10 }]`, `constraint = [{ types, pnpm tsc --noEmit, ".", 10 }]`, `testFiles = ["tests/**"]`, `criteria = "The result does what I asked\nKeep the API stable."`, everything else DEF.
- [A] No sent params (searched recursively) hold the proposal's `taskId`, `callId` or event `seq`.
- Runs: [A].

**T-O9-80 Edit, remove and add your own**
- Verifies: F3, F4, E3.
- [A] Edit (F-3#1) on `lint` opens its fields; change the command to `pnpm lint --max-warnings 0`, folder `web`, limit 5; tick it; Accept sends the edited values.
- [A] Add your own (F-3#3) adds a test `smoke` (`pnpm smoke`), already set by the user; Accept sends it. The same for each glob list; Remove on an added item drops it. A proposed item is left out by not ticking it.
- [A] The install command's "Add your own" shows only with no install row, saved or drafted (F3); used, it sends that one value and goes.
- Runs: [A].

**T-O9-81 A re-run starts from the saved config**
- Verifies: F2, F3, F5, F6, F9, O7 W2, W4, O9-A8.
- [A] p2 (CFG-A at `HA`), PROP: the form sends one `projectConfig.get`; CFG-A's items show as already set; PROP's `unit`/`pnpm test`, `types`, `tests/**`, `jest.config.*`, `src/auth/**` and `.env` are not repeated; `lint`, `**/*.spec.ts` and the install `pnpm install` show as suggestions. The criteria box shows `Keep the public API stable.`; More settings shows CFG-A's knobs.
- [A] Accept with nothing changed sends `baseHash: HA` and CFG-A's values.
- [A] PROP with `unit` named the same but command `pnpm test:ci`: it shows as a suggestion (not the same item).
- [A] The button is Close (F-9#3), not Skip; Close sends nothing and returns to the chat that opened the form.
- Runs: [A].

**T-O9-82 A ticked proposed install replaces the saved one**
- Verifies: F2, F7.
- [A] T-O9-81's form: tick the install `pnpm install`: Accept sends `install: "pnpm install"`. Unticked: `pnpm install --frozen-lockfile`.
- Runs: [A].

**T-O9-83 A held config at the form**
- Verifies: F2, O9-A8.
- [A] Opening the form while p2 is `changedOutside`: HELD at the top, no base items, Accept disabled. `unreadable`: the same with H4's card. After `cfgStatus(ok)` and the re-get, the base appears and Accept is enabled, sending the new hash.
- [A] Acknowledge on the form's HELD sends `projectConfig.acknowledge`, and the acknowledged config becomes the base.
- [A] A config that becomes held while the form is open: HELD shows, Accept is disabled, and ticks and criteria are still there once it is `ok`.
- Runs: [A].

**T-O9-84 The criteria join**
- Verifies: F5, O9-Q7, O9-A8.
- [A] Tick on, box empty: `criteria = "The result does what I asked"`. Tick on, box `a\nb`: `"The result does what I asked\na\nb"`. Tick off, box `a`: `"a"`. Tick off, box empty: `""`, and F-5 shows.
- Runs: [A].

**T-O9-85 A re-run reads the tick back exactly**
- Verifies: F5 (Fable fix 5, made exact), O9-A8.
- [A] Saved criteria `The result does what I asked`: tick on, box empty; Accept unchanged sends the sentence once.
- [A] `The result does what I asked\nAlso keep docs.`: tick on, box `Also keep docs.`; Accept sends the same text, the sentence once.
- [A] `The result does what I asked in #42`: tick off, whole text in the box. `The result does what I asked.` (a period): tick off, whole text in the box. `the result does what I asked\nx` (lower case): tick off.
- Runs: [A].

**T-O9-86 The counter and the limit count the joined text**
- Verifies: F5, S8, O9-A8.
- [A] Tick on, 971 characters typed: the counter reads S-12 with `1,000`; Accept sends. 972 typed: S-12 with `1,001`, Accept blocked with S-39's length line at the box, nothing sent.
- [A] Tick off, 1,000 typed: Accept sends; 1,001: blocked.
- Runs: [A].

**T-O9-87 More settings**
- Verifies: F6, S5, O9-A8.
- [A] F-6 is collapsed at first; opened, it holds the four knobs at DEF's values (first run) with S5's controls. Picking Auto opens NOTICE first (as T-O9-27).
- [A] A proposal event with an extra field `defaultMode: "auto"` (not in the schema) changes no knob.
- Runs: [A].

**T-O9-88 The form's lines**
- Verifies: F7, S28, Q8, O9-A8.
- [A] `fr.shell = "gitBash"`: F-7 with `Git Bash`. `"powershell"`: F-7 with `PowerShell`. `"zsh"` and absent: F-7a. A proposal carrying a stale shell field `powershell` with `fr.shell = "gitBash"`: F-7 with `Git Bash`.
- [A] S-30 shows under the ignored-files list; F-8 shows.
- [A] S-28 shows while the form would save a non-empty install (the proposed install ticked, or a saved install on a re-run) and not while it would save `""`.
- [A] S-15 shows when both gate-surface lists would end up empty (first run, nothing ticked), and goes when `tests/**` is ticked.
- Runs: [A].

**T-O9-89 Accept runs the window checks; errors at their place**
- Verifies: F8, S8, O9-A8.
- [A] An item edited to an 81-character name blocks Accept with S-39's line at that item; nothing sent.
- [A] `invalidConfig { field: "testFiles[0]" }`: at that row. No `field`: S-40 above Accept. `configHeld`, `configUnreadable`: HELD at the top, and the ticks stay. An unticked item is never checked, since it isn't sent.
- [A] Accept is disabled while disconnected and while its call is in flight.
- Runs: [A].

**T-O9-90 Reload after `hashMismatch` keeps what the user did**
- Verifies: F8, O9-A8.
- [A] Re-run form on p2 at `HA`. Tick `lint`; edit `**/*.spec.ts` to `**/*.test.ts` and tick it; add `smoke`; remove the base check `e2e`; type criteria `x`; set Gate retries 4. Accept answers `hashMismatch`: F-10 with S-38.
- [A] Reload sends `projectConfig.get`, answered with CFG-A plus a new base glob `docs/**` at `HB`: the new base shows `docs/**`; `lint`, the edited glob and `smoke` stay ticked; `e2e` stays removed; criteria `x` and retries 4 stay. Accept sends `baseHash: HB` with all of these.
- [A] If the new base no longer has `e2e`, nothing about it is sent.
- [A] A first run whose Accept answers `hashMismatch`: Reload takes the new file as the base, and the button is then Close, not Skip.
- [A] A knob or criteria the user didn't touch takes the new base's value.
- Runs: [A].

**T-O9-91 Accept's success**
- Verifies: F8, S9, O9-A8.
- [A] With an unsaved draft for p1 on the settings page, Accept on p1's form succeeds: GEAR("alpha")'s page opens in the main pane, showing the saved values with no S-35 (the draft is cleared).
- Runs: [A].

**T-O9-92 Skip and Close**
- Verifies: F9, O7 W2, O9-A8.
- [A] First run: Skip sends `projectConfig.set` with `baseHash: null` and DEF, and the main pane returns to `returnChatId`, the chat that opened the form: c1 when opened from C5's card in c1, though the proposal was read from o1 (`proposalChatId`); o1 when opened from o1's proposal row (test-question ruling, SQ12).
- [A] Re-run: Close sends nothing and returns to that chat.
- [A] Ticks and edits made before Skip or Close are gone when the form is opened again.
- Runs: [A].

**T-O9-93 What the form leaves out (O9-P2, Paril 18 Dec)**
- Verifies: F10, Q3.
- [A] FORM has one preferences box, V2.5 D10b's, and no text area beside it but the criteria box and item fields, and no tick whose label contains "without asking".
- Runs: [A].

## O9c: the gate (G)

**T-O9-94 The working line names the check**
- Verifies: G1, O3 C8, P3, R1, O9-A10.
- [A] c3 running: `gStarted("t1", 1, "f1")` with no progress: the working line reads G-1#1 with the elapsed seconds and "Esc to stop". `gProgress(layer "tests", name "unit", index 2, count 3)`: G-1#2 with `unit`, `2`, `3`. Constraints: G-1#3. Layer `completion`: G-1#4. A check name holding HS shows escaped.
- [A] With fake timers, advancing 3 s raises the elapsed seconds (the line keeps `WorkingLine`'s timer; no new timer, T-O9-03).
- [A] Esc and the Stop control each send `chat.cancel { chatId: "c3" }`.
- Runs: [A].

**T-O9-95 The gate state belongs to the live run**
- Verifies: G1, D, O9-A10.
- [A] After `gFinished(passed)` the line is the plain working line. The same after each run end in place of `gateFinished`: a stop (`taskState stopped`), an error stop, `taskFinished`, a user message.
- [A] A cut-off `gStarted` with no `gFinished`, then a user message and a normal coding run (`taskState running`, a model message): the plain working line, and Mark done, Close task and Discard all show when the run waits.
- [A] The same history, replayed after a reconnect or on opening the chat: the same result.
- Runs: [A].

**T-O9-96 Mark done alone during a gate**
- Verifies: G2, O3 M2, M3, O9-Q14, O9-A10.
- [A] While a gate runs (after `gStarted`, before `gFinished`): the task actions show Mark done only; it sends `task.markDone { chatId: "c3" }`.
- [A] While a gate prompt is pending (`askedG` after `gStarted`): Mark done alone.
- [A] After `gFinished` and the run's end: P2.6 T3's three actions as before.
- Runs: [A].

**T-O9-97 A gate prompt names the check**
- Verifies: G3, O3 P5, O9-A14.
- [A] `permissionAsked` with `gateCheck: { layer: "tests", name: "unit" }`: A4's card with G-2 (`unit`, `tests`) as the line after the reason lines. `layer: "constraints"`: G-2 with `constraints`. A name holding HS: escaped.
- [A] The card's buttons, offers, keys and folded lines equal the same `permissionAsked` without `gateCheck`, apart from that line.
- Runs: [A].

**T-O9-98 `finish_task`'s line and result, and every tool row's arguments, are escaped**
- Verifies: G4, E1, E3a, O9-Q13.
- [A] A `toolResult` for `finish_task` with `display` HS: the tool line shows ESC(HS). Expanded, its result HSL keeps its line breaks and shows CR and U+202E as escapes; no element is made from `<b>`. Its arguments, with a summary of HS, show ESC(HS).
- [A] A `read_file` row whose `path` argument is HS: the arguments show ESC(HS). No case pins another tool's line or result (E1, O9-Q13).
- [A] A run the completion judge failed: the tool line reads G-13, the result shows the judge's reasons (HS) escaped, and the gate card that follows holds none of them (G5).
- Runs: [A].

**T-O9-99 The gate card**
- Verifies: G5, O3 E4, P4, N1, O9-A11.
- [A] `gCard({ taskId: "t1", cardId: "k1", failedRuns: 2, allowance: 2 })`: G-3#1 with `2` and G-4's three buttons. `failedRuns: 1`: G-3#2.
- [A] Each button sends `gate.answer { chatId: "c3", cardId: "k1", answer }` with `tryAgain`, `markDone`, `keepWorking`. After Keep working's answer and `gAnswered`, focus is in the composer.
- [A] Disabled while disconnected and while `gate.answer` is held.
- Runs: [A].

**T-O9-100 Pending and folded**
- Verifies: G6, O3 E9, O9-A11.
- [A] `gAnswered("k1", a)` folds the card to G-6#1, b or c by `a`.
- [A] With no answer: a `taskFinished` or `taskDiscarded` for t1, a new `gStarted` of t1, or a user message after the card each fold it to G-6#4. Another task's run or end, and `taskState waiting`, don't.
- [A] Replaying the chat gives the same folded lines; a replayed pending card with no later fold event shows pending.
- Runs: [A].

**T-O9-101 Under `showPlan`**
- Verifies: G7, E4, O3 E5.
- [A] A model message `Plan: fix the import.` right before `gCard(… plan: "shown")` shows as any model message, above the card. `plan: "unavailable"` adds G-5 to the card.
- Runs: [A].

**T-O9-102 The card's errors**
- Verifies: G8, O3 P4, O9-A11.
- [A] `unknownCard`: G-7#1. `chatBusy`: G-7#2. `workspaceBusy`, `commitFailed` and `shuttingDown`: each shows the same line the same reason shows for `task.markDone` (P2.6 T3), a non-empty plain line; no new string (test-question ruling, SQ3; G8, confirmed 21 Dec: G-7 has no string for `commitFailed`). No raw reason shows.
- Runs: [A].

**T-O9-103 Gate notes**
- Verifies: G9, O3 P6.
- [A] `gateRetry` and `planRequest` notes whose text holds a canary show as G-8#1 and G-8#2 quiet lines; the canary is not shown.
- Runs: [A].

**T-O9-104 The strip's golden values**
- Verifies: G10 (test-question ruling, SQ13), O5 D1, P1, P2.6 T1, O9-A12.
- [A] `finishedG` with `checks: "ran"` and each `gate`; the divider shows, in `gate.layers` order, in place of "No checks ran":

  | `gate.layers` (and `failedRuns`) | Strip |
  | --- | --- |
  | LT-P, LC-F (2) | `Tests passed` · `Constraints failed: types` · `after 2 failed runs` |
  | LT-N (0) | `Tests not run: you declined a check`, no "after" item |
  | tests failed with checks `unit` passed, `e2e` timedOut (1) | `Tests failed: e2e` (the first check whose `result` isn't `passed`) · `after 1 failed run` (A-1) |
  | LT-P, LJ(passed, `{ result: "done" }`) | … `Judge: done` |
  | LJ(failed, `{ result: "notDone", reasons }`) | `Judge: not done` |
  | LJ(disputed, `{ result: "notDone", reasons }`) | `Judge: still not done` |
  | LJ(disputed, `{ result: "unsure" }`) | `Judge: not sure` |
  | LJ(couldNotRun, `{ result: "couldNotRun", cause }`) | `Judge couldn't run` |
  | LJ(stopped), no verdict | `Judge stopped` |
  | a layer `"lint"`, a state `"weird"` or a verdict result `"maybe"` | G-9b for that item |
  | LC-F with its check named HS | `Constraints failed: ` and ESC(HS) |

- [A] `checks: "noneRan"`: "No checks ran" (P2.6 T1). A `taskFinished` with neither (an old record): "No checks ran".
- Runs: [A].

**T-O9-105 The strip expanded**
- Verifies: G11, E2, E3a, O9-A12.
- [A] Expanding G-MIX's strip shows each check with its name, result and duration in G-9a's words: `unit` passed `1 s`; `e2e` passed `1 min 5 s`; `types` failed (exit code 2) `3 s`. `timedOut`, `couldNotStart` and `stopped` checks show G-9a's words, an unknown result G-9b.
- [A] A layer `notRun` with `denied` and one passed check: that one row, and the strip's "Tests not run: you declined a check". The declined check has no row (G11, G-9a).
- [A] A completion layer's reasons HSL show under G-10#2, escaped, line breaks kept; the label is above the reasons. A verdict without reasons shows no label.
- [A] The reason `Brought back to your folder`, with G-10#1's list, G-11, a flag, a bring-back line and usage (opened) all present: with the strip open, the label and the reason are the divider's last lines and each of those comes before them; with it folded, neither shows (E2, N8, G11).
- [A] G-10#1 with `src/snap.ts` and a path holding HS, escaped.
- Runs: [A].

**T-O9-106 A user edit while the task was open**
- Verifies: G12, S18, O4 G7, O9-A12.
- [A] `gate.surface.causes` holding `{ edit: "inApp" }`: G-11 as a quiet line on the divider. Causes `{ edit: "agentWrite" }`, `{ edit: "outside" }` or a path cause alone: no G-11 and no other cause line.
- Runs: [A].

**T-O9-107 The completion judge's usage line**
- Verifies: G13, O5 U3, A4 U1, U2, O9-A13.
- [A] In an Auto chat with USG3: opening Usage shows A4's Agent line, A4's Judge line, then G-12 with `2` calls, `9,000` (compact as A4) in, `?` cached, `40` out.
- [A] In an Ask chat, `usage` with no `judge` calls and `completionJudge.calls: 2`: G-12 right after the Agent line.
- [A] `completionJudge.calls: 0` or no `completionJudge`: no G-12.
- [A] The status line and the divider's main line are unchanged by USG3.
- Runs: [A].

## O9c: the review card (V)

**T-O9-108 One pending card per chat**
- Verifies: V1, O6 U1, O9-A15.
- [A] `rcEv(RC-AP as "rv1")` shows the card. A second `rcEv("rv2")` with no answer to rv1: rv1 folds to V-12#3, rv2 is pending.
- Runs: [A].

**T-O9-109 The header and reasons**
- Verifies: V2, O6 F8, O9-A15.
- [A] RC-AP with one task: V-1#1 with the folder `C:\work\beta` escaped; with two tasks: V-1#2. RC-IN: V-2. RC-IN0: V-2a.
- [A] One line per reason by `row` in V-3's words: each of `criticalPath`, `testChange`, `riskyPath`, `judge` `disputed`, `judge` `couldNotRun`, `layerNotRun` `tests`, `configHeld`, `layerNotRun` `constraints`, `struggle` × four details, `agent`, `minimum`, `copiedPathLeftOut` (item 31), `testChange` with `detail: "agentWrite"` and with `detail: "outside"` (V-3's two new lines, O6 fix 1), and an unknown row (`"zzz"`) reading the general V-3 line. A reason with 100 paths and `omitted: 7` shows the 100 paths escaped and V-7a with `7`: a lower bound, so "at least" (item 34).
- [A] `struggle` `failedRuns` counts the sum of `gate.failedRuns` over the card's tasks: 3 and 2 read 5, 2 and 1 read 3; a sum under 2, or no gate, reads the general line (item 45).
- Runs: [A].

**T-O9-110 Each task: strip, judge, then the agent**
- Verifies: V3, E2, N8, O6 K1, O9-A15.
- [A] RC-AP's task t1, whose `taskFinished.gate` has LT-P and LJ(failed, reasons `Missing test.`): in document order, the strip items, then G-10#2 and `Missing test.`, then V-4 with `Fixed the login bug.` and `Touches auth.`, escaped, line breaks kept (a summary of HSL).
- [A] A task with no summary and no `agentReview`: no V-4. A task with no completion verdict: no G-10#2. A task with `checks: "noneRan"`: "No checks ran" as its strip.
- [A] The whole card in document order (item 43): the header, the reasons, the sections, then each task's strip, judge words and agent words, then the left-to-open line, the buttons and V-11. No model text appears above the header, a reason or a section.
- Runs: [A].

**T-O9-111 Sections and diffs**
- Verifies: V4, V5, O6 K2, K4, P4, O9-A15.
- [A] RC-IN shows its sections in O6's order, each folded with V-7#1's count; flagged ones show V-6. An unflagged section with `omitted` above 0, and any section at `approve`, shows V-7a, folded and expanded; a flagged one at `inspect` shows V-7b instead (T-O9-133). Paths show escaped with their status in V-16's words, an unknown status as `changed` (item 44).
- [A] Clicking `src/b.ts` in the unflagged `rest` sends `review.diff { chatId: "c3", cardId, path: "src/b.ts" }` with no `reveal`; unfolding `rest` alone sends nothing. Git's patch shows line by line, escaped: every line before the first `@@` is plain, `+++ b/<path>` included, then `+` and `-` lines are added and removed (item 38). Inside a hunk `+++ x` is an added line; a second `diff --git` line starts a header again; a mode-only change is header lines only. A line holding HS is escaped.
- [A] `binary: true`: V-8#1. `cut: true`: the text, then V-8#4. `unknownPath`: V-8#5. `unknownCard`: V-13#2. `readOnly`: V-8#6. Another error: V-8#6 (test-question ruling, SQ3). None draws an empty diff.
- [A] A failed diff is not asked for again by a reconnect, a push or folding the section. It is asked for again when the user opens the file again (item 47), or unfolds its flagged section again at `inspect` (Paril, 22 Dec). Unfolding an unflagged section again asks for nothing.
- [A] At `approve`, unfolding any section, a flagged one included, sends no `review.diff`; a click on a file sends one, for that file.
- Runs: [A].

**T-O9-112 A secret-named file needs one click (O6-P1, Paril 18 Dec)**
- Verifies: V4, N1, D, O9-A15.
- [A] `review.diff` answers `{ secret: true, text: undefined }` for `.env.local`: the name, V-8#2 and V-8#3, and nothing else, the same when the answer also says `binary: true`, `cut: true` or an empty `text` (item 36). V-8#3 sends one `review.diff` with `reveal: true`; the text shows escaped. A second click, a reconnect and a replay send no further `reveal: true`. Revealed and binary: V-8#1; revealed with no text, or a failed reveal: V-8#6, never an empty diff.
- [A] After `rcAnswered` folds the card, or after leaving the chat and coming back, the revealed text is not in the document or in `store.getSnapshot()` (searched for its canary), and the file shows V-8#2 again. The same for an answer that arrives after either.
- Runs: [A].

**T-O9-113 `inspect`: Bring back waits for the flagged sections**
- Verifies: V5, N7, O6 K3, A2, O9-Q16, O9-A15.
- [A] RC-IN: Bring back is disabled with V-9 naming `Critical paths` and `Weakened tests`, and nothing is asked for. Unfolding `criticalPaths` unfolds its file and asks for its diff with no click on the file and no `reveal`. Once it has arrived and `weakenedTests` is still folded: still disabled, V-9 names only the folded one.
- [A] With a diff of a flagged section loading, or failed (`readOnly`, `unknownPath`, another error): disabled, V-9 names that section and V-6 stays, whether the section or the file is folded again or not. One failed file among several that arrived is enough. Unfolding the section again, or opening the file again, asks for the failed one only; when it arrives, the section counts.
- [A] With every flagged section unfolded and each diff arrived: enabled, no V-9, with `rest` never opened. Folding a file or a section that counts keeps it counted. A newer card with the same sections starts disabled.
- [A] Each of these answers counts as arrived: text; `binary: true`; `cut: true` with text; `secret: true` with no `text`, which shows V-8#2 and V-8#3 unrevealed. No `reveal: true` is sent without a click on V-8#3. A failed reveal of a file that already counted keeps Bring back on, since the hidden line needed no reveal.
- [A] Bring back sends `review.answer { chatId: "c3", cardId, answer: "bringBack", opened: ["criticalPaths", "weakenedTests"] }` (any order): section ids, never paths.
- [A] Opening `rest` alone never enables it. Keep is enabled throughout and sends no `opened`.
- Runs: [A].

**T-O9-114 `inspect` with nothing flagged**
- Verifies: V5, V2, O9-A15.
- [A] RC-IN0: after the sections, a V-5#7 part; Bring back disabled with V-9a, and nothing is asked for. Opening V-5#7 lists every changed path of the card (`jest.config.js`, `src/c.ts`), once each, unfolded, and asks for each one's diff once with no further click; with every diff arrived Bring back is enabled and sends `opened: ["diff"]`. One that loads or failed leaves it disabled with V-9a; opening V-5#7 again asks for the failed one only.
- [A] Opening the other sections alone sends nothing and leaves it disabled, also when every file in them was opened by a click. Opening V-5#7 after that asks only for the files that have not arrived.
- [A] `sectionsNotOpened` at this card: V-13a. No line on this card says "flagged".
- Runs: [A].

**T-O9-131 The flagged diffs load a few at a time, each once**
- Verifies: V5, O9-A15 (Paril, 22 Dec).
- [A] RC-BIG with every `review.diff` held: unfolding both sections leaves a few requests in flight, at least 1 and at most 10 (the spec gives no number; 10 is this test's bound), over the whole card and not per section. Each answer lets the next go, and the bound holds until the last. In the end each of the 190 paths was asked for exactly once.
- [A] A file two flagged sections list is asked for once, shows its diff in both, and counts in both: each section stays in V-9 until it arrives, and both leave V-9 when it does. The same when the second section is unfolded while the request is in flight, and after it arrived. A click on a file already in flight or arrived sends nothing.
- [A] A failed file doesn't stop the rest: the others still load.
- Runs: [A].

**T-O9-132 Interrupted while the diffs load**
- Verifies: V5, V1, N7, D (Paril, 22 Dec).
- [A] Folding: with requests held, folding the section and answering them sends no new one. Unfolding it sends the rest, none of them twice, and Bring back turns on when all have arrived. With two sections loading, folding one still lets the other's files go on.
- [A] Leaving the chat: with requests held, opening another chat and answering them sends no new one. Coming back to the chat goes on with the rest without a click on the section; Bring back turns on when all have arrived. An answer that arrives while the user is away draws nothing in the other chat.
- [A] A disconnect: no `review.diff` goes out while disconnected and Bring back is disabled. Connected again, the files not asked for yet go on with no click. A file the daemon had failed, or whose request the disconnect cut off (V-8#6, V4's "any other failure"), is asked for again only as V4 says. The same whether the cut-off answers or the disconnect arrive first. A section unfolded while disconnected loads once connected.
- [A] A newer card while the older one's requests are held: the older one sends no more; its answers, arriving late, neither show on the newer card nor count there, also for the same path. The newer one starts folded and disabled, and unfolding its section asks with its own `cardId`. The same when the card is answered while requests are held.
- Runs: [A].

**T-O9-133 Files left out of the list (V-7b)**
- Verifies: V4, V5, V-7a, V-7b (Paril, 22 Dec).
- [A] At `inspect`, a flagged section with `omitted: 3` shows V-7b#1 with 3 on its own line above its list, folded and unfolded, and no V-7a; with `omitted: 1`, V-7b#2. The same line shows beside Bring back. With `omitted: 0` neither shows.
- [A] Two flagged sections with `omitted` 2 and 7: each shows its own count, and the line beside Bring back says 7, not 9. An unflagged section's `omitted: 20` on that card shows V-7a at the section and doesn't change the line beside Bring back.
- [A] None flagged, sections of one path each with `omitted` 4 and 6: V-7b with 5 above the whole change's list and beside Bring back, since the larger section holds at least 7 files and the list shows 2 (corrected 22 Dec: a file one section leaves out can be listed by the other, so 6 could be too many); the sections themselves show V-7a.
- [A] V-7b doesn't hold Bring back: with every listed diff arrived it is enabled, and the line still shows.
- [A] At `approve`, a flagged section with `omitted: 3` shows V-7a, and V-7b shows nowhere.
- Runs: [A].

**T-O9-134 A long diff can be read to its end**
- Verifies: V4, V5.
- [A] A flagged file whose diff has 5,000 lines, with the browser's on-screen observer stubbed: after unfolding the section and scrolling to the end, its last line is in the document, and at each place scrolled to, the lines in view are there, none missing or doubled. A diff that is off the screen counts as arrived, and is drawn when it comes near. Until then its box holds only empty lines, at most 30.
- Runs: [A].

**T-O9-135 A diff off the screen takes the space it has when drawn** (added 25 Dec)
- Verifies: V5. Someone goes through a review by wheel or by Tab: the text doesn't jump, and the button with the focus stays in view.
- Rows: a diff with git's header lines; one with no hunk; one over 30 lines; one with a line wide enough for a horizontal scrollbar; one with a line that needs the scrollbar at 720 px and none at 1440; one with a wide line and over 30 lines; one-line diffs, each a character longer than the last, so that the scrollbar starts among them, with and without escaped characters.
- [A] Before its first drawing and after it, the empty box has as many lines as the drawn diff shows, at most 30.
- In the browser (`ui-shots.mjs`, 178, at 720x480): the empty box is as tall as the drawn diff, to 1 px, before its first drawing and after it.
- The accepted limit: a diff with a horizontal scrollbar is off by at most that scrollbar's height, once, if it was never drawn or if the width changed while it wasn't drawn (1440 wide and back). Drawn once and at the same width, it is exact.
- Neither the card's height nor which diffs are drawn changes in 300 ms, at its first drawing and later: 5 px to both sides of where a diff starts to be drawn (its top 1,200 px above the view, or one view's height below it), and with its end 5 px past one view's height above. The lines on both sides of where the scrollbar starts count too.
- After jumps through a card of over 100 diffs, also in a window whose chat is under 200 px high, no diff in view stays an empty box (3 seconds at most), and at most a quarter are drawn.
- Runs: [A], and the feature checks in the browser.

**T-O9-115 Answers and folding**
- Verifies: V6, O6 A1, A2, P3, O9-A15.
- [A] RC-AP: Bring back (primary) sends `answer: "bringBack"` with no `opened`; Keep in the private copy (ghost) sends `answer: "keep"`.
- [A] Folding follows the event: `rcAnswered(id, "bringBack")` folds to V-12#1, `"keep"` to V-12#2; a successful method answer with no event leaves the card pending.
- [A] Disabled while disconnected, while `review.answer` is held, and while the chat is `running`, with V-15 in that last case.
- [A] Errors: `sectionsNotOpened` V-13#1, `unknownCard` V-13#2, `chatBusy` V-13#3, `shuttingDown` P2.6's shutting-down line (test-question ruling, SQ3).
- Runs: [A].

**T-O9-116 Asking for changes**
- Verifies: V7.
- [A] V-11 shows under the card's buttons.
- Runs: [A].

**T-O9-117 Divider lines and Bring back now**
- Verifies: V8, P2.8 A1, O6 U5, P5, O9-A16.
- [A] t1 covered by pending rv1: its divider shows V-14#1 and no Bring back now. t2 kept and not covered: V-14#2 with Bring back now. t3 kept and covered by a newer pending card: V-14#1 only. A held task covered by the pending card: V-14#1 only.
- [A] After `rcAnswered(id, "bringBack")` and before an outcome (items 46 and 48), each of the card's tasks shows V-14a, a task held before included, never "Not brought back": Bring back now is disabled while this window's `review.answer` is in flight, and enabled in another window or on replay. `taskBroughtBack` replaces it with the folder line and no button; `taskBringBackHeld` with the held line. A `review.answer` that fails leaves V-14a, an enabled button and the card's error. An abandoned task with no card shows "Not brought back".
- [A] Bring back now on t2 answers `{ taskIds: ["t2"], broughtBack: false, reviewCardId: "rv3" }` before `rcEv("rv3")` arrives: no scroll yet; when `rcEv("rv3")` is drawn, SCROLL records one call on rv3's card. The same for a `review.answer` that answers with a new card's id (O6 A3a).
- Runs: [A].

**T-O9-118 Waiting on you**
- Verifies: V9, P2.6 P7, O9-Q10, O9-A17.
- [A] `ChatInfo` of c3 with `pendingReviewId: "rv1"`, state `idle`: the sidebar shows P2.6's "waiting on you" pill; Ctrl+J opens c3 and SCROLL records rv1's card, whether the subscribe answer or the chat's events arrive first (P1.6 S5).
- [A] `stateChangedR("c3", "running", …, { pendingReviewId: "rv1" })`: no pill, and Ctrl+J doesn't count c3. `stopped` and `idle`: the pill shows and Ctrl+J counts it (test-question ruling, SQ18; `ChatState` has no `waiting`).
- [A] A pill set from `chat.stateChanged` with a higher `lastSeq` wins over the `ChatInfo` value (P1.6 S2).
- Runs: [A].

**T-O9-119 The notification for a held review**
- Verifies: V10, O6 W2, A4 W2, W3, O9-A17.
- [A] After `chat.list`'s answer, a live `stateChangedR("c3", "idle", …, { pendingReviewId: "rv1", pendingReviewMode: "auto" })`: `fr.commands("notify_waiting")` is `[{ params: { pendingAskId: "rv1" } }]`. The same push again: no second call.
- [A] No call for: an id present in `ChatInfo` at connect; a `chat.stateChanged` applied before `chat.list`'s answer; a replayed id; `pendingReviewMode: "ask"`. The focus rule is the relay's, by id for a prompt and a review alike (A4 W2), and A4's relay tests hold it.
- [A] A `{ kind: "waitingClicked", pendingAskId: "rv1" }` item opens c3 and scrolls to rv1's card once it is drawn.
- Runs: [A].

## The install line (I)

**T-O9-120 Installing, with Stop**
- Verifies: I1, O2 P1, R1, O9-A18.
- [A] `wsNote("c1", { state: "preparing", stage: "installing" })`: the header reads I-1 with I-2. I-2 sends `chat.cancel { chatId: "c1" }`; Esc (focus in the chat, no run) sends the same.
- [A] I-2 is disabled while disconnected and while its `chat.cancel` is held.
- Runs: [A].

**T-O9-121 Each outcome's line**
- Verifies: I2, O2 J8, J9, F2, P3, O9-A18.
- [A] After `state: "ready"` with each `install`, the header's quiet line reads:

  | `install` | Line |
  | --- | --- |
  | `passed`, `changed` 3 paths | I-3#1 with `3` |
  | `passed`, `changed` empty, no `installCommit` | I-3#2 (test-question ruling, SQ7) |
  | `passed`, `changed` 1 path | A-1's I-3 form |
  | `failed`, `exitCode` 1 | I-3#3 with `1`, then I-4 |
  | `timedOut` | I-3#4, I-4 |
  | `couldNotStart` (each of `keysUnreadable`, `commandTooLong`, `noShell`, `launchFailed`) | I-3#5, I-4 |
  | `stopped` | I-3#6, I-4 |
  | `cutOff` | I-3#7, I-4 |
  | `failed`, `reason: "jobNotEmpty"`, `exitCode` 0 | I-3#8, I-4 |
  | `notRun`, `configHeld` | I-3#9, I-4 |
  | `notRun`, `autoPending` | I-3#10, I-4 |
  | an unknown outcome | I-3a, I-4 |

- [A] With the workspace `failed`, as after `jobNotEmpty` or a passed install whose commit couldn't be made, the outcome's line shows without I-4 and the workspace's own line and message stay (I2).
- [A] No install output text is shown anywhere (an `install` carrying an unexpected `output` field with a canary: canary absent).
- Runs: [A].

**T-O9-122 The details view**
- Verifies: I3, P2.6 W1, Q6.
- [A] Expanded after `passed`: I-7#1 with each `changed` path, escaped, and `changedMore: 12` as a count line. After `failed`: I-7#2 with `reset` and `resetMore`. `flags` show in P2.6 Q6's words, `copiedPathLeftOut` as I-11.
- Runs: [A].

**T-O9-123 The ignored files report**
- Verifies: I4, O2 P2, I10, F2, O9-A18.
- [A] `report.ignored { copied: 2, bytes: 3_400_000, held: false, skipped: [{ path: "big.bin", reason: "sizeCap" }, { path: "many/", reason: "countCap", files: 25000 }, { path: "x", reason: "notIgnored" }, { path: "y", reason: "copyStopped" }, { path: "z", reason: "link" }], capSkipped: 4, more: 6 }`: I-5#1 with `2` and the size; each skip with its reason (I-6's four, P2.6's copy for `link`), paths escaped; I-8 with `4`; I-5#3 with `6`.
- [A] A skip `{ path: "locked.db", reason: "ioError" }` and `timedOut: true` (test-question ruling, SQ6; strings approved with O9-P1): the skip shows with I-6#5, and I-9 shows; no raw `ioError` or `timedOut`.
- [A] A skip with an unknown reason shows I-6a, never its raw name (E5).
- [A] `held: true`: I-5#2 and no skip list. `listFailed: true`: I-10 in place of the copied count (I4).
- Runs: [A].

## Escaping and copy (E)

**T-O9-124 Every model, repo or file string is shown escaped**
- Verifies: E1, N2, P2.6 P2, O9-A9.
- [A] HS is placed, one case row each, in every E1 surface and the row checks ESC(HS) shows with no element or link made from it:

  | Surface | Where it is pushed |
  | --- | --- |
  | check name, command, folder | CFG-A on PAGE; a change list; the working line; a gate prompt; the strip; a gate card's chat |
  | glob | PAGE list entry; change list; proposal item |
  | criteria | PAGE box's E3 line; change list |
  | install | PAGE; change list; proposal |
  | `ConfigChange` before and after | HELD |
  | `unknownKeys` | S-41 |
  | settings file and rules file paths | S-42; H-7; P2.6 R1's unreadable line |
  | rule `display`, `interpreter` | Rules section |
  | `problem.field` | H-7 |
  | every proposal value | FORM |
  | "changed by checks" path | strip expanded; review section |
  | review path, summary, `agentReview` reason, judge reason | review card |
  | `review.diff` text | diff view |
  | `finish_task` line and result | tool row |
  | install and copy report paths | header details |
  | project display name | GEAR, S-2, H-1, H-9, B-2, F-1, the notice |

- [P] For 500 seeded strings drawn from ASCII, `<`, `>`, `[`, `]`, `(`, `)`, `*`, `_`, `` ` ``, CR, LF, TAB, U+200B, U+202E, U+2066, U+00A0, U+FEFF and an astral letter, placed as an install command in HELD's change list, as globs on PAGE (the line under each input, E3) and, from O9c on, as a review summary: the visible text equals the escaper's output for that string (a line under a one-line input marks LF and TAB too, M5 ES2), and no element other than the escape marks is created.
- Runs: [A] + [P].

**T-O9-125 Editable values with hidden characters**
- Verifies: E3, O9-Q6, O9-A9.
- [A] A check command loaded as `pnpm test\u202E` shows its raw text in the input and, under it, S-48 with the escaped value. A loaded check name with U+200B: the same. The value can be saved unchanged (no refusal by the window).
- [A] A line break typed into the criteria box shows no S-48 line; a CR or U+202E in the criteria box does.
- Runs: [A].

**T-O9-126 Multi-line text keeps LF and escapes the rest**
- Verifies: E3a.
- [A] HSL as: a judge reason (strip expanded and review card), a task summary and `agentReview` reason, `finish_task`'s result, and a `review.diff` text: each shows three lines, with CR and U+202E as escapes and no extra break from CR.
- Runs: [A].

**T-O9-127 The copy sweep**
- Verifies: E5, N11, P2.6 A14, A4 X8, O9-A19.
- [S] Every Appendix string in the app's copy module contains none of `sandbox`, `guarantee`, `proved`, `Always allow`, and `boundary` only inside `not a security boundary`.
- [A] Across all O9 fixtures (every card, page, line and fold opened), NO holds; no raw value from this list ever shows: `changedOutside`, `unreadable`, `configHeld`, `configUnreadable`, `hashMismatch`, `invalidConfig`, `notDone`, `couldNotRun`, `tryAgain`, `keepWorking`, `bringBack`, `sectionsNotOpened`, `jobNotEmpty`, `autoPending`, `onboardingLimit`, `-32602`, `-32603`.
- [A] Unknown values get a general line: an unknown `problem.kind` (T-O9-40), layer or state (T-O9-104), review row (T-O9-109), install outcome (T-O9-121), shell (T-O9-88).
- Runs: [S] + [A].

**T-O9-128 Copy review**
- Verifies: E5, P2.6 C2, O9-P1.
- [R] Each O9 PR lists its new strings by Appendix id; each matches the Appendix as approved (or as edited by Paril, by id); "Source" wordings are kept.
- [R] Each PR carries before and after screenshots from `scripts/tests/ui-shots.ps1` (U0) for its views.
- Runs: [R].

**T-O9-129 Singular forms at exactly 1 (A-1, O9-P1)**
- Verifies: E5, A-1 (test-question ruling, SQ4: every counted string has a singular form, used at exactly 1).
- [A] Each counted string at 1 shows A-1's form, and at 2 its plural: B-4a (T-O9-76); V-7 `1 file` (a section with one path) and V-7a `and at least 1 more` (a reason with `omitted: 1`); G-12 `1 call` (`completionJudge.calls: 1`); G-9 `after 1 failed run`; I-3's passed line with one changed path; I-5 `1 ignored file copied, <size>` and `and 1 more not listed`; I-8 `1 item left out by the copy limits`; V-7b `At least 1 more file isn't listed here. Bring back writes it too.` (a flagged section with `omitted: 1` at `inspect`).
- [A] G-3#2 at `failedRuns: 1` (T-O9-99) and A4 U1's `1 call` on the Agent and Judge lines are unchanged.
- Runs: [A].

**T-O9-130** Withdrawn with O4-T1 (Paril, 19 Dec).

---

## Count

134 cases (T-O9-130 is withdrawn): 4 fixture and hygiene, 28 settings page, 9 held card, 12 rules list, 10 rules wire, 8 onboarding card, 5 onboarding chat, 17 form, 14 gate, 17 review card, 4 install line, 6 escaping and copy.

## Coverage map (spec clause to cases)

| Clause | Cases |
| --- | --- |
| L1 | 05, 72, 94, 108, 120 (files: [R] in PR) |
| L2 | 01, 23, 40, 119 |
| L3 | 02 |
| L4 | 03, 17 |
| E1 | 05, 23, 35, 40, 42, 45, 78, 94, 97, 98, 105, 109, 110, 111, 122, 123, 124 |
| E2 | 105, 110 |
| E3 | 80, 125 |
| E3a | 98, 105, 110, 126 |
| E4 | 101 |
| E5 | 22, 40, 104, 121, 127, 128, 129 |
| S1 | 05, 06 |
| S2 | 05 |
| S3 | 07, 08, 09, 10 |
| S4 | 11, 12, 13, 130 |
| S5 | 25, 26, 27, 28, 29, 87 |
| S6 | 30 |
| S7 | 08, 09, 14, 15, 16, 17, 31 |
| S8 | 12, 18, 19, 20, 21, 86, 89 |
| S9 | 08, 22 (`unknownProject`), 91 |
| S10 | 23 |
| S11 | 23 |
| S12 | 24 |
| S13 | 11, 32 |
| H1 | 33 |
| H2 | 09, 34 (onboarding chat: above B-2) |
| H3 | 35, 36, 37, 38, 39 |
| H4 | 10, 39, 40 |
| H5 | 41 |
| R1 | 42, 43 |
| R2 | 44 |
| R3 | 45 |
| R4 | 46, 47, 48, 53 |
| R5 | 48, 49, 50 |
| R6 | 51 |
| R7 | 52 |
| RW1 | 54, 55 |
| RW2 | 49, 56, 57, 58, 59 |
| RW3 | 53, 58, 59, 60 |
| RW4 | 02, 61, 63 |
| RW5 | 62, 63 |
| C1 | 64, 65, 66 |
| C2 | 41, 67 |
| C3 | 68 |
| C4 | 69 |
| C5 | 70, 71 |
| B1 | 72 |
| B2 | 73, 74 |
| B3 | 75 |
| B4 | 76 |
| F1 | 77 |
| F2 | 78, 81, 82, 83 |
| F3 | 78, 79, 80, 81, 130 |
| F4 | 79, 80 |
| F5 | 79, 84, 85, 86 |
| F6 | 81, 87 |
| F7 | 82, 88 |
| F8 | 79, 89, 90, 91 |
| F9 | 81, 92 |
| F10 | 24, 93 |
| G1 | 94, 95 |
| G2 | 96 |
| G3 | 97 |
| G4 | 98 |
| G5 | 41, 99 |
| G6 | 100 |
| G7 | 101 |
| G8 | 102 (`task.markDone`'s lines) |
| G9 | 103 |
| G10 | 104 (first non-passed check), 110 |
| G11 | 105 |
| G12 | 106 |
| G13 | 107 |
| V1 | 108 |
| V2 | 109, 114 |
| V3 | 110 |
| V4 | 111, 112, 133, 134 |
| V5 | 111, 113, 114, 131 to 134 |
| V6 | 115 |
| V7 | 116 |
| V8 | 117 |
| V9 | 118 |
| V10 | 119 |
| I1 | 120 |
| I2 | 121 |
| I3 | 122 |
| I4 | 123 (`ioError`, `timedOut`) |
| P (table), P1 | 02, KC on every case |
| P2 | 88 |
| D | 03, 06, 17, 95, 112 |
| PR (split, screenshots, $0) | 01, 128 |
| N1 | 04, 14, 27, 37, 46, 68, 99, 112, NW on every case |
| N2 | 124, NX on every case |
| N3 | 78, 79 |
| N4 | 79 |
| N5 | 49, 56 |
| N6 | 26, 27, 30, 31 |
| N7 | 113, 132 |
| N8 | 110 |
| N9 | 01, 03 |
| N10 | 02, KC |
| N11 | 127, NO on every case |
| O9-A1 | 05, 07, 08 |
| O9-A2 | 12, 14, 15, 17, 18, 19, 22 |
| O9-A3 | 25, 26, 27, 30, 31 |
| O9-A4 | 09, 33 to 40 |
| O9-A5 | 42 to 53 |
| O9-A5a | 54 to 62 |
| O9-A6 | 64 to 69 |
| O9-A7 | 72 to 76 |
| O9-A8 | 78, 79, 81, 83 to 92 |
| O9-A9 | 124, 125 |
| O9-A10 | 94, 95, 96 |
| O9-A11 | 99, 100, 101, 102 |
| O9-A12 | 104, 105, 106 |
| O9-A13 | 107 |
| O9-A14 | 97 |
| O9-A15 | 108 to 115, 131 |
| O9-A16 | 117 |
| O9-A17 | 118, 119 |
| O9-A18 | 120, 121, 123 |
| O9-A19 | 01, 02, 04, 127 |
| O9-P1 (Paril, 18 Dec) | every exact-text assertion; 128; A-1 singulars 76, 104, 121, 129; I-6#5 and I-9 123; V-3's `testChange` details 109 |
| O9-P2 (Paril, 18 Dec, (a)) | 24, 93 |
| O9-P3 (Paril, 18 Dec, (a)) | 30 |
| O7-P1 (Paril, 18 Dec, (a)) | 65 (last row), 71 |
| O6-P1 (Paril, 18 Dec, (c)) | 112 |
| O4-T1 (withdrawn, Paril, 19 Dec) | none |
| Test-question rulings (Fable, 18 Dec): SQ1 to SQ18 | SQ1: 46, 47, 58; SQ2: 44; SQ3: 22, 102, 111, 115; SQ4: 76, 104, 121, 129; SQ5: 35; SQ6: 123; SQ7: 121; SQ8: 18; SQ9: 19; SQ10: 32; SQ11: 69; SQ12: 71, 92; SQ13: 104; SQ14: 76; SQ15: 34; SQ16: 04; SQ17: 42; SQ18: 118 |
| Other packages' rulings touching O9 | O6 fix 1: 109; O7 fix 11: 32 |
| O9-Q1 (RW) | 54 to 63 |
| O9-Q3 | 45, 55, 88 |
| O9-Q4 | 05, 17, 77 |
| O9-Q5 | 34 |
| O9-Q6 | 125 |
| O9-Q7 | 84 |
| O9-Q8 | 27 |
| O9-Q10 | 118 |
| O9-Q11 | 120, 121 |
| O9-Q12 | 41 |
| O9-Q13 | 98 |
| O9-Q14 | 96 |
| O9-Q15 | 73, 74 |
| O9-Q16 | 113 |
| O9-Q17 | 18, 20 |
| Fable fixes 1 to 8 | 56 and 55 (1), 62 (2), 53 and 60 (3), 104 (4), 85 (5), 88 (6), 28 (7), header only (8) |
| Antigravity findings 1 to 14 | 1: 42 to 63; 2: 95, 96; 3: 35, 40; 4: 30, 31; 5: 02; 6: 04, 07, 43, 64; 7: 110, 115; 8: 08, 09, 17, 83, 91, 92; 9: 117, 118; 10: 114; 11: 12, 18, 85, 86, 89, 90; 12: 75, 76, 88, 121, 122, 123; 13: 112, 125, 126; 14: 68, 107, 120 |

Crash and restart paths: the app has no stored state of its own (03), so a restart is a fresh `AppStore` (03, 17); a reconnect re-gets and re-lists (07, 43, 64) and sends no write (04); replayed histories rebuild the gate run (95), gate card (100), review card and opened state (03, 108) and never re-reveal a secret (112). The daemon-side restart and repair paths are O1's, O3's, O6's and O7's tests.

Not covered here, by design: the daemon behaviour behind each method (O1 to O8's tests), the Rust notification gate (A4's [RR] cases, reused by V10), the notice text and its hash (O8 V; A4 T-A4-16), and the visual layout beyond the [R] items.

## Spec questions (ruled by Fable, 18 Dec)

- **SQ1** (list-side `rules.remove` and `hashMismatch`): SETTLED, fix 1. A list-side remove carries no `baseHash` and never answers `hashMismatch`; R-16 is `rules.add`'s only (T-O9-46, 47, 58).
- **SQ2** (allow rule by `verdict` or display prefix): SETTLED, fix 2. Decided by `RuleView.verdict` being `allow` (T-O9-44).
- **SQ3** (missing error lines): SETTLED, fix 3. No new string: `gate.answer`'s `workspaceBusy`, `commitFailed`, `shuttingDown` reuse `task.markDone`'s lines; `review.answer`'s `shuttingDown` P2.6's; `review.diff`'s `unknownCard` V-13#2 and `readOnly` V-8#6; `unknownProject` P2.6's request error copy. Tests assert a non-empty plain line, not a distinct one (T-O9-22, 102, 111, 115).
- **SQ4** (plurals): FOLLOWS O9-P1. Every counted string has a singular form at exactly 1, proposed as A-1 (T-O9-76, 104, 121, 129); A-1 approved with O9-P1 (Paril, 18 Dec).
- **SQ5** (labels on the held card): SETTLED, fix 4. Field names by H-3, attributes by S-8, order by H-2's last line, knob values by S-19, S-22, S-26 (T-O9-35).
- **SQ6** (`ioError`, `timedOut` in I4): SETTLED, fix 13, with strings following O9-P1 (I-6#5, I-9); E5's general line until approved (T-O9-123).
- **SQ7** ("The install ran."): SETTLED, fix 5. `passed` with an empty `changed`, no install commit (T-O9-121).
- **SQ8** (name uniqueness): TEST-ONLY. Exact, case-sensitive, across both lists, as tested (T-O9-18).
- **SQ9** (whitespace and folder rules in the window): TEST-ONLY. Daemon-only, through `invalidConfig` with `field`, as tested (T-O9-19).
- **SQ10** (Run onboarding again's folder): TEST-ONLY. S13's rule stands; O7 G1 follows it (O7 fix 11) (T-O9-32).
- **SQ11** (card after Skip's answer): SETTLED, fix 6. The card goes on Skip's success answer or on a status or re-get showing `exists: true`, whichever comes first (T-O9-69).
- **SQ12** (which chat the form returns to): SETTLED, fix 7. `returnChatId` (the chat whose card or row opened it); the proposal comes from `proposalChatId` (T-O9-71, 92).
- **SQ13** (which failed check the strip names): SETTLED, fix 8. The first check whose `result` isn't `passed`; there is only one (T-O9-104).
- **SQ14** (B-4's count format): SETTLED, fix 9. Zero counts left out; joined by a comma and a space in B-4a's order (T-O9-76).
- **SQ15** (held card in an onboarding chat): SETTLED, fix 10. Above B-2's line (T-O9-34).
- **SQ16** (re-fetching an opened diff on reconnect): TEST-ONLY. Allowed, not required, as tested (T-O9-04).
- **SQ17** (no `createdAt`): SETTLED, fix 11. An empty Added cell (T-O9-42).
- **SQ18** (pill while `waiting`): SETTLED, fix 12. Hidden only while `running`; `idle` and `waiting` show it (T-O9-118).
