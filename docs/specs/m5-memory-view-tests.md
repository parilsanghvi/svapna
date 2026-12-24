# M5 the Memory page in the app: test cases (written from the spec, before any code)

Source: `docs/specs/m5-memory-view.md`, read in full, with "The picture and the job walk", "Settled by the reviewer", "Decided by Paril (19 Dec)" and the appendix. The picture itself was read too: every state it draws is in "The picture's states" at the end, with its cases.

Also read:

- **The contract:** `docs/specs/m4-memory-daemon.md`, for every wire type and answer the fake relay serves.
- **The use case:** `docs/deep-dives/memory.md` (headline, sections 2 to 5, 8 to 12; Q22, Q23, Q25) and `docs/plans/v2.4-packages.md` (M5, the order, P2, P3, the Q9 add-on).
- **Clauses M5 and M4 cite:** M1 (`m1-memory-repo.md`: F3 to F5, F8, S3, B1, C2, X, Errors); M2 (`m2-memory-checker.md`: LK, SZ, TX, SC, SE, CR, GR6, ST2 to ST8, Errors); M3 (`m3-memory-wake.md`: PN, RC6, DV).
- `o9-app.md` (L, E, S1, S2, S7, H5, G10, the must nots), `o9-app-tests.md` (the format and shared assertions) and `p2.6-app.md` (P2, P3, T4, W4, A14).
- `docs/development-process.md`, "Testing" and "New screens", and `docs/ui-rules.md`.

No M5 code exists. The only code file opened is the existing vitest harness, `app/src/tests/harness.tsx`, and only for names. No other file under `app/src` and none under `crates/` was read. Nothing was built or run.

## Paril's answers

| | Decided | Cases |
| --- | --- | --- |
| **M4-P1 (a)** | The daemon removes soft hyphens and turns tabs into spaces, with no message | 121 |
| **M4-P2 (a)** | Keep the hanging memories (chosen at first) or delete them too | 143, 144, 146 |
| **M4-P3 (a)** | The user page lists projects with memories and no chats | 09, 10 |
| **M5-P1 (a)** | The strings of the appendix | Every assertion that cites an appendix id; 159 checks them all |
| **Issue #254** | Escape goes back, as the Back button does | 97, 168 |
| **DR2** | The memory's title stands between the delete dialog's two texts | 140, 147, 176 |
| **HC6** | Accept stays off until every part of the list is on the page | 60, 194 |
| **PB-24b** | A reference svapna couldn't check has words of its own on the card | 58 |
| **24 Dec, `reason.found`** | The page names the one file a guard found, and says what to do with it | 69, 74, 195 to 197, 204 |
| **24 Dec, FM-22** | A form says which box is blank, from the first change on | 110, 163, 198 to 200, 204 |
| **24 Dec, FM-13b** | A save that failed after its form was left is named on every memory page | 118, 120, 201 to 204 |

TR-17, HC-33, HC-34, LN-8, and any other string added after he was asked, get their look with each PR's screenshots (T-M5-161). He has not reviewed the spec's content or these cases. All strings sit in one copy table in the test files, so a later edit changes that table and no case. DR-1 and DR-2 are Q22's words.

**SQn** names a row in "Spec questions" at the end. SQ52 to SQ58, of 24 Dec, are settled.

## Conventions used by every case

### Where a case runs

| Tag | What it is |
| --- | --- |
| **[A]** | vitest app test in jsdom: Testing Library, the real `App` and `AppStore` against **FR**, the fake relay of `app/src/tests/harness.tsx`, through `setup`, `openChat`, `push`, `ev`, `note`, `conn` and `settle`. A pure part (the tree builder, the filter, the history words, the draft comparison, the escaper) may be tested directly when the code has one. The rows stay the same |
| **[P]** | property-style vitest test: a seeded generator with a fixed, printed seed, 500 cases in CI, no new dependency |
| **[S]** | static check: a vitest test that reads repo files, as `rest.test.tsx` does |
| **[B]** | the browser: `scripts/tests/ui-shots.mjs` on the preview page, which gains M5's states. The test agent runs it before the pull request opens, and a failure blocks it |
| **[R]** | review item in the PR: wording, look, screenshots |

A case's last line, **Runs:**, gives its tags and the PR that must pass it.

### The $0 rule

- FR is the only relay. No daemon, Tauri window, WebView, network, model call or key.
- No wall-clock timing. Where a case counts timers (`appTimerCount`) it uses `vi.useFakeTimers()`. No case asserts a duration.
- The oracle is never imported from the code under test. The copy table is typed from the appendix, never read from `copy.ts`. Limits (80, 200, 160, 3,000 and so on) are typed from M2 SZ1 and SZ2, never read from the generated constants.
- "After the first paint" is tested by order: the check or the counts request isn't in `fr.calls` while the page's own reads are held, nor before the page's content is in the document.
- Times show in local time, in the form the chat's dividers already use (SQ25). The test sets the time zone to one that isn't UTC, so a UTC time fails.

### The API the cases assume

Names are placeholders; automation maps them to the real ones without changing a case.

- **Methods and answers** are M4's, unchanged: WT2's shapes, ST1's `MemoryStatus`, RD2 to RD7, OC1, OC3, OC5, OP1 to OP13, CC1, CC5, CC6, CN1 and CN4. A refusal is error -32011 with `data.reason` and ER2's fields.
- **Notification:** `memory.status` with a `MemoryStatus`.
- **Chat event:** `taskFinished` with `memories?: [{ id, scope, title? }]` and `memoriesMore?` (M3 DV1).
- **App view state** (the spec's sketch): `mainView` gains `{ kind: "memory", scope, page }`; `memory.pages`, `memory.drafts`, `memory.write`; `chatNotices`.

### Harness additions

- **FR answers** for the new methods with `fr.on(...)`, and `fr.hold(...)` for in-flight states. `refuse(reason, extra)` = `rpcError(-32011, reason, extra)`.
- **STAT(status)** = `note("memory.status", status)`.
- **GRAPH(scope, commit)**, **NODE(id, patch)**, **HIST(versions)**, **OCH(files, patch)** (an OC1 answer), **OFILE(entries, patch)** (an OC3 answer), **REF(id, index, patch)** (one CC2 item), **PROB(code, patch)** (a `MemoryProblem`), **FIN-M(taskId, memories, more?)** (a `taskFinished`).
- **SENT(m)** = `fr.requests(m)`.
- **WRITES** = `memory.create`, `edit`, `pin`, `relink`, `group`, `delete`, `restore`, `acknowledge`, `revert`, `startFresh`, `recheck`. **NOTHING-SENT** means `SENT(m)` is empty for each.
- **MEM** = the sidebar's Memory button (PG-1). **MEMP(name)** = the group button (PG-2). **PAGE** = the Memory page's region. **ROW(title)** = a tree item or a filter row. **CARD** = the outside-change card. **DLG** = the open dialog.
- **OPEN-USER** clicks MEM. **OPEN-P1** clicks MEMP("alpha"). **OPEN(id)** goes on to that memory's page through its row.
- **POLITE** and **ASSERT** = the text of the polite and the assertive live region.
- **W2X** = a second `AppStore` on its own FR in its own container, getting the same pushes.
- **SMALL** = a window of 720x480 with the root text size doubled. **SIZES** = 720x480, 1000x700 and 1440x900 at normal text size, and SMALL.
- "In view" is stubbed in [A] by the rects P2.6's cases use. In [B] it is real.
- **INERT(el)** = the button is disabled (or `aria-disabled`), a click and Enter on it send nothing, and its `aria-describedby` names a visible element holding the expected reason.

### Hostile values

| Name | Value |
| --- | --- |
| **HS** | `a\u202Eb\u200Bc\u0007<b>x</b> [l](https://example.invalid) ![i](https://example.invalid/i.png)` |
| **HL** | HS + `\n` + `second\tpart` + `\u{E0041}`, for one-line values |
| **HB** | a body: `para\u202Eone\n\n- item\u200B\n\n` + a code block holding `\u2066x` |

- **ESC(s)** = `s` with each character P2.6 P2 lists shown as `<U+XXXX>` in its own marked element. **ESC1(s)** = the same, with LF as `<U+000A>` and TAB as `<U+0009>` too (ES2).
- **Shown escaped** means: the visible text equals ESC or ESC1 of the value; no `a`, `img`, `b`, `strong` or `em` element comes from it; a click on it sends no `open_url`; and every `title`, `aria-label`, accessible name and live-region text that carries the value holds the marks as plain text and none of the raw characters.

### Fixtures

**Commits** (40 hex): `C1` = `c1` x 20, `C2`, `C3` the same way; `CX` and `CY` are outside commits. **Ids** have M1 F3's form.

**User scope** at C1. `root` = open UH, U1.

| Name | Id | Title | Kind | Links | Notes |
| --- | --- | --- | --- | --- | --- |
| U1 | `7k2m9qxa` | `Plain words in docs` | `userPreference` | | pinned, protected |
| UH | `t5v6w7y8` | `Writing` | `index` | open U2 | |
| U2 | `p8d2r7wc` | `Commit message style` | `userPreference` | | |

**Project p1** (`alpha`, `C:\work\alpha`) at C1. `root` = open H1, A1, U1.

| Name | Id | Title | Kind | Links | Notes |
| --- | --- | --- | --- | --- | --- |
| H1 | `0d4vh8tr` | `Testing` | `index` | open A2, A3 | |
| A1 | `9c3t6fyz` | `Use pnpm, never npm` | `projectConvention` | open UH; conflicts A2 | 2 code references |
| A2 | `2b7n4kwe` | `Snapshot tests need a flag` | `projectConvention` | open A3, H1 | pinned; a cycle back to H1 |
| A3 | `5j8s1xhc` | `CI runs on Windows` | `projectPointer` | | |

So `items` is A1, A2, A3 and H1, `linked` is U1, U2 and UH, and the project page's filter covers 7 memories.

- **Other projects:** p2 (`beta`) has chats and an empty memory. p3 (`C:\work\gamma`) has 2 memories and no chats. p4 (a UUID) has 1 deleted memory, no chats and no `projectPath`.
- **Chats:** c1 in p1, no task yet. c2 in p1 with the harness's RA history. c3 in p2.
- **NODE(A1)** has every field set: summary `Installs run through pnpm.`, openWhen `Before installing a package.`, body `Use pnpm for every install.\n`, author `user`, created and updated on different days, and code references `package.json` (no symbol) and `scripts/ci.ps1` with symbol `Run-Tests`, both on `main` at `9d36957` + 33 hex.
- **NFULL** is A1 with author `dream`, `model`, `dreamLogic` and one evidence item: what an older version written outside svapna can hold.

**Statuses**

| Name | Value |
| --- | --- |
| **OK(c)** | `ok`, `commit: c`, every flag false |
| **HELD** | `held`, `commit: C1`, `live: { at, CX }`, `canRevert`, `canAcknowledge` true |
| **HELD0** | `held`, no `commit`, `live: { at, CX }`, `canRevert` false, `canAcknowledge` and `canStartFresh` true, `dataFolder: C:\tmp\home` |
| **HABS**, **HFOR** | HELD with `live` `absent` or `foreign`, `canAcknowledge` false |
| **UNAV(kind)** | `unavailable`, `reason: { kind }`, no `commit`, `canStartFresh` true with `dataFolder`, except for `gitMissing` and `gitTooOld` |
| **START** | `starting` |

**OCH-A**, the usual outside change, with `last: C1` and `live: CX`: A1 `changed`, U1 `removed`, a new memory `added` with a title, p1's `root` `changed`, a `deletedEntry` `added`, a `bench` file `added`, `more: 0`, no `capped`, no `unexpected`.

Unless a case says otherwise, memory is OK(C1), FR serves these fixtures, and the window is connected.

### Copy used in assertions

Strings are cited by appendix id. `SN-3#1` is the first part of an entry split by " · " or " / ". `<...>` is filled as the case says and escaped.

### Shared assertions

Every [A] case also checks, at its end:

- **KC** `expectOnlyKnownCommands(fr)` with `KNOWN_COMMANDS` as it is today, and every method sent is in `ALLOWED_METHODS`.
- **NW** no method in WRITES was sent except right after the case's own click or key press, and never twice for one press (MX1).
- **NX** every string the case took from the wire is shown escaped (MX2, MX3).
- **NR** the text shown and announced holds no raw reason, code, enum or check name from the wire, no `-32`, and none of `sandbox`, `guarantee`, `proved` (MX7).
- **N6** no more than 6 `memory.*` requests are ever pending at once.

---

## Wire hygiene

**T-M5-01 The harness runs at $0 and the oracle is independent**
- Verifies: MX8.
- [S] No M5 test file imports `copy.ts` or the generated limits for an expected value, reads a key from `process.env`, or imports `@tauri-apps/api`.
- [S] `KNOWN_COMMANDS` is the same set as before M5: no new Tauri command.
- [A] A walk through every page, card, form and dialog sends only `memory.*` methods and the ones the app sent before M5. None starts a run: no `chat.send`, `chat.resume` or `onboarding.start`.
- Runs: [S] + [A]. Every PR.

**T-M5-02 The allow-list grows only with what each PR sends**
- Verifies: MX1, M5-A1.
- [S] `ALLOWED_METHODS` holds memory's 28 methods from M4 on, each of them in the Rust list in `app/src-tauri/src/relay.rs`, and no M5 PR adds another.
- [S] The window's code sends exactly the spec's table for the PRs so far: 16 methods in M5a, 10 more in M5b, 2 more in M5c.
- Runs: [S]. Every PR.

**T-M5-03 Nothing is stored, polled or timed**
- Verifies: FM6.
- [A] With fake timers, `appTimerCount()` is the same with the user page, the card with a running check, a form with a draft and a save in flight as with none of them open.
- [A] After those flows `localStorage` and `sessionStorage` hold no new key. A fresh `AppStore` on the same FR shows no draft.
- [A] Left alone for an hour of fake time, the open page sends nothing.
- Runs: [A]. Every PR.

**T-M5-04 Nothing is written without a press**
- Verifies: MX1.
- [A] Open every page and both cards; push `conn("disconnected")` and `conn("connected")`; replay c2's history; push every status of the fixture table in turn; let W2X accept, undo, edit and delete. NOTHING-SENT throughout.
- [A] The reads those steps cause are only LD1's, LD2's and HC5's.
- [A] For each method in WRITES, refuse the first press with each of `busy`, `staleBase`, `staleChange`, `notReady` and -32603. After `settle()` and one new status, the method has been sent once.
- Runs: [A]. Every PR.

## The pages (PG)

**T-M5-05 Two ways in**
- Verifies: PG1, PG4, M5-A1.
- [A] MEM is one button after the list of chats, with text PG-1. It opens PAGE with the heading PG-3, and PG-5 directly above the list's buttons.
- [A] Each group head has MEMP(name) beside the settings button: `Memory for alpha`, `Memory for beta`. MEMP("alpha") opens the page headed PG-4 for `alpha`.
- [A] No group button ever shows a badge: under HELD and UNAV(`ioFailed`) its text and accessible name don't change.
- [R] MEMP is a book and the settings button beside it a gear, styled the same.
- Runs: [A] + [R]. M5a.

**T-M5-06 One view at a time**
- Verifies: PG2, PG3.
- [A] OPEN-USER from c2: the chat and the composer are gone, the sidebar stays. Clicking c2 shows the chat and no PAGE. "New chat" does the same.
- [A] Memory, then the settings page of p1, then MEMP("beta"): exactly one main view each time.
- [A] Each page of PG3 (the list, a memory, an older version, the deleted list, every form) has exactly one page heading and one Back button (PG-7).
- Runs: [A]. M5a; forms M5b.

**T-M5-07 Back**
- Verifies: PG3, KB2.
- [A] List, A1, then UH through A1's link, then U2. Back three times shows UH, A1 and p1's list. Where Back goes from a list is T-M5-167.
- [A] The list that Back shows is as it was left: opened branches, filter text and scroll (SQ17).
- [A] Back from a memory opened through a row, a "Leads to" entry, a "Linked from" entry and a history line puts focus on that row or link. If it has gone, focus is on the heading.
- Runs: [A]. M5a.

**T-M5-08 A project page shows its path and the hold's first line**
- Verifies: PG5, SN3.
- [A] OPEN-P1: `C:\work\alpha` shows under the heading, and PG-6 directly above the list's buttons.
- [A] HELD: SN-3 is the first line of p1's page, and the path comes after it. CARD isn't there. UNAV(`ioFailed`): SN-4 is first, then the path, with no reason line, no UN button and no PG-6.
- [A] The path is in the part that scrolls, never in the fixed header.
- Runs: [A]. M5a.

**T-M5-09 Projects with no chats**
- Verifies: PG4, PG6, M5-A1.
- [A] `memory.scopes` answers the user scope, p1, p2, p3 and p4. Under PG-8 the user page lists p3 (its folder name and path) and p4 (PG-9 with its id). p1 and p2 have groups, so they aren't listed.
- [A] A project with 0 memories and 0 deleted ones, and no chats, isn't listed. One with only deleted memories is.
- [A] p3's entry opens its page. p4's link is the id, in monospace; PG-9's words are muted and not a link.
- [A] `more: 5` shows PG-10 with 5, and `more: 1` its singular. With nothing to list, PG-8 isn't in the document.
- [A] Delete p2's last chat while the user page is open, after giving p2 one memory: p2 appears in the list.
- [A] The order on the user page is: the card or UN, PG-5, the list, PG-8.
- Runs: [A]. M5a.

**T-M5-10 The page of a project with no chats**
- Verifies: PG7, M5-A1.
- [A] p3's page is headed PG-4 for `gamma`, has no sidebar group, and its list, memories and deleted list work. In M5b its Add form saves with `scope: { kind: "project", projectId: "p3" }`.
- [A] p4's page is headed PG-11 with the id, and its deleted entry can be opened.
- Runs: [A]. M5a; the save M5b.

## Loading and reading (LD)

**T-M5-11 What each page reads**
- Verifies: LD1, M5-A2.
- [A] Hold `memory.getStatus`: opening each page sends that and nothing else. Then, per page, exactly these follow, with the page's scope and id. Only `version` takes a commit, the one of the version:

  | Page | Then |
  | --- | --- |
  | user list | `graph` (user), `scopes` |
  | p1's list | `graph` (p1) |
  | A1 | `graph` (p1), `node`, `history` |
  | A1's older version | `graph` (p1), `graph` (user), `version` |
  | U1's older version | `graph` (user), `version` |
  | deleted list | `deleted` |

- [A] What T-M5-12 asks for after the paint, the code check and the counts, isn't in the table.
- [A] When `getStatus` answers `unavailable` or `starting`, none of them is sent.
- Runs: [A]. M5a.

**T-M5-12 The checks wait for the first paint**
- Verifies: LD2, M5-A2, M5-A15.
- [A] p1's list: with `graph` held, no `memory.checkCodeRefs`. Once the rows show, one is sent with `projectId`, `commit: C1`, a `checkId` of 1 to 64 letters, digits or `-`, and no `id`.
- [A] No check on the user page, or on a project's list where every `codeRefCount` is 0.
- [A] A1's page sends one with `id`. A3's page sends none.
- [A] M5c: `memory.counts` is asked after the paint. p1's list asks for p1 and for the user scope. With `linked: []` it asks for p1 only. A1's page asks for p1, and U1's for the user scope.
- [A] Two running checks in one window never share a `checkId`.
- Runs: [A]. M5a; counts M5c.

**T-M5-13 One commit on a page**
- Verifies: LD3, M5-A2.
- [A] A1's `graph` answers C1 while `node` and `history` answer C2: the page reads them again. Once all carry C2, the page shows, with nothing of C1 on it.
- [A] The answers disagree on every try: after the third, LD-4 and LD-5 show, and no fourth read is sent. LD-5 starts again.
- [A] An older version's two graphs under different commits follow the same rule.
- Runs: [A]. M5a.

**T-M5-14 A change elsewhere is read in place**
- Verifies: LD4, MX4.
- [A] p1's list with H1 opened, focus on A2's row and a scroll position set. Push STAT(OK(C2)) and hold the new `graph`: the old tree stays with no LD-1. After the answer H1 is still open, and focus and scroll haven't moved.
- [A] The same with a filter typed: the text stays, the rows follow the new titles, and focus stays in the box.
- [A] A status with the same commit sends nothing. Two statuses in a row end with the second commit's content.
- [A] The row with focus is gone in C2: focus is on the heading.
- Runs: [A]. M5a.

**T-M5-15 The open memory is deleted elsewhere**
- Verifies: LD4, LD7, M5-A2.
- [A] A1's page; STAT(OK(C2)); `node` answers `deletedMemory` and `deleted` with A1's id answers one entry: LD-6 and the link LD-6b show. The link opens the deleted list at A1.
- [A] With no entry there, and when `node` answers `unknownMemory`, LD-6 shows alone.
- [A] Opening a deleted memory from a link goes straight to the deleted list at its entry. Back from there returns to where the user came from, not to an empty page.
- Runs: [A]. M5a.

**T-M5-16 Leaving a page**
- Verifies: LD5, M5-A2.
- [A] Leave p1's list with its check held: one `memory.cancelCheck` with that `checkId`. The same for `checkOutside` on the user page. With no check running, none is sent.
- [A] A check that then answers `cancelled` shows and announces nothing.
- [A] Open A1 with `node` held, go to A2, then let A1's answer come: the page shows A2 only. The same for a late `graph` of another scope, a late `version`, a late `counts` and a late `outsideFile`.
- Runs: [A]. M5a; counts M5c.

**T-M5-17 Disconnected**
- Verifies: LD6, LD8, MX6.
- [A] `conn("disconnected")` on each page: what was on screen stays, today's Reconnecting banner shows, and every button that sends is disabled: Try again, Check again, Show more, Accept, Undo, Start fresh, and Save, and each is INERT with the banner as its reason.
- [A] Disconnected while memory is held: a disabled button refers to the banner first.
- [A] `conn("connected")`: the page starts again with `getStatus`, then LD1's reads. The running check isn't taken up again; LD2 asks anew after the paint.
- [A] A draft is unchanged through both.
- [A] Back and a row's link still work while disconnected; the page opened shows LD-1, sends nothing, and loads after `conn("connected")`.
- Runs: [A]. M5a; Save M5b.

**T-M5-18 Loading, starting and empty**
- Verifies: LD7, PG4, PG5, M5-A2.
- [A] For the list, a memory, an older version and the deleted list: LD-1 while the first reads are held; LD-2 under START, which goes on by itself when STAT(OK(C1)) comes, with no press.
- [A] An empty user scope shows LD-8, an empty project LD-7, an empty deleted list DL-2. On the two empty lists the order is PG-5 or PG-6, LD-8 or LD-7, then the buttons. In M5b the two lists keep Add a memory.
- [B] At 720x480 with 200% text, LD-7 is on screen without scrolling.
- Runs: [A] + [B]. M5a.

**T-M5-19 Reads that fail**
- Verifies: LD7, PB5, M5-A2.
- [A] For each read of T-M5-11's table: `notReady` and `busy` show LD-3; -32603, an unknown reason and a plain -32602 show PB-80. Each has LD-5. On a page it sends `getStatus` and LD1's reads for that page again, once each, and nothing else before the paint; for a read made on its own (T-M5-170, T-M5-194, the deleted entry's history) it sends that read alone.
- [A] A re-read that fails (LD4) leaves the old content on screen beside the error.
- [A] `shuttingDown` shows today's line.
- Runs: [A]. M5a.

**T-M5-20 Things that aren't there**
- Verifies: LD7, M5-A2.
- [A] `unknownMemory` on a memory's page shows LD-6 alone. `unknownVersion` on an older version shows LD-6, with LD-6b only if `memory.deleted` with that id answers an entry.
- [A] `unknownProject` (-32602) on each page of a project shows LD-9 and no Try again loop.
- Runs: [A]. M5a.

**T-M5-21 Held and unavailable, page by page**
- Verifies: LD7, SN3, PG5, PG4, M5-A2, M5-A12.
- [A] For each row, with no drafts, the page shows exactly this, and no other card or list (T-M5-162 has the drafts):

  | Status | User list | p1's list | Memory, version, deleted list |
  | --- | --- | --- | --- |
  | HELD | CARD, PG-5, then the list at C1 | SN-3, the path, PG-6, then the list at C1 | SN-3, then the content at C1 |
  | HELD0 | CARD alone | SN-3 and the path | SN-3 alone |
  | UNAV(`ioFailed`) | UN alone | SN-4 and the path | SN-4 alone |
  | UNAV(`gitMissing`) | UN alone | SN-4 and the path | SN-4 alone |

- [A] PG-5 and PG-6 aren't on the page under HELD0 and UNAV, and come back with the list.
- [A] Each status arriving while the page is already open gives the same result as opening it.
- [A] SN-3's and SN-4's button opens the user page.
- [A] No text of CX shows anywhere but in CARD.
- Runs: [A]. M5a.

**T-M5-22 What is disabled, and why**
- Verifies: LD8, SN3, MX6, M5-A12, MX1.
- [A] With no draft open, INERT for every writing button on every page (Add, Arrange, Group, Edit, Pin, Move, Change links, Add under this, Delete, Restore, and Save in every form), with this reason in view:

  | Cause | Reason |
  | --- | --- |
  | HELD, user page | HC-3 |
  | HELD, any other page | SN-3 |
  | UNAV | SN-4 |
  | disconnected, whatever else holds | today's banner |
  | a write from this window is running | LD-10 |

- [A] With a draft of A1, Edit on A1's page opens its form in each of these states, with the typed text readable and selectable and Save off. The same for a draft of each other form. Nothing is sent by opening it (SQ10).
- [A] In the same states Back, the filter, opening branches and memories, Deleted memories, the body's switch, copy buttons, every Show more of a list already read, Discard changes, Details and Open the log still work.
- [A] Accept, Undo, Start memory fresh and the UN page's Check again work while held or unavailable, and are off while disconnected and while any of accept, undo, fresh start, recheck or a write is in flight.
- [A] Back to OK(C1): every one is on again.
- Runs: [A]. M5a for its buttons, M5b for the rest.

**T-M5-23 Every cut list says so**
- Verifies: LD7, MX4, ND3, ND6, DL1.
- [A] `scopes.more: 3` shows PG-10; `linkedFromMore: 12` ND-12 with 12, after the opened list; history `more: true` ND-19, the same; deleted `more: true` DL-3. At 0 or false none of them shows.
- Runs: [A]. M5a.

**T-M5-24 At most 6 requests**
- Verifies: LD1.
- [A] With every method held, open the user page under HELD with 28 changed files, open the last 8 while the first 20 are still being read, then go to p1's list, A1 and back, quickly. Pending `memory.*` requests never pass 6, and everything is served in the end.
- Runs: [A]. M5a.

## The badge and the notices (SN)

**T-M5-25 The badge**
- Verifies: SN1, KB6, M5-A1, M5-A7.
- [A] OK, START: MEM has no badge. HELD and HELD0: SN-1. UNAV of each of the nine reasons and of an unknown one: SN-2. It follows ok, held, unavailable, ok with no page open.
- [A] The badge's words are in MEM's accessible name, beside PG-1.
- Runs: [A]. M5a.

**T-M5-26 Held: the card comes first**
- Verifies: SN2, HC1.
- [A] Under HELD, MEM opens the user page with CARD as its first content after the heading, before any list row.
- Runs: [A]. M5a.

**T-M5-27 The notice in a chat with no task yet**
- Verifies: SN4, SN7, M5-A8.
- [A] c1 under HELD: SN-5, one line, above the composer. UNAV(`corruptObject`): SN-6. Back to ok: gone. It follows statuses with the chat open.
- [A] "Open Memory" opens the user page. There is no dismiss button, and Escape doesn't hide it.
- [A] It shows in the new-chat view, before a chat exists. An onboarding chat shows neither it nor SN-7 or SN-8, in any state (SQ15).
- [A] c2, which has a task, shows neither. c1's goes away when its first task starts.
- [A] It is the quiet notice: no edge and no box of its own.
- Runs: [A]. M5a.

**T-M5-28 No notice for git, or while starting**
- Verifies: SN6, SN4, KB5, M5-A7.
- [A] c1 under UNAV(`gitMissing`), UNAV(`gitTooOld`) and START: no SN-5 and no SN-6, and POLITE and ASSERT say nothing.
- [A] From HELD to UNAV(`gitMissing`): SN-5 goes away.
- Runs: [A]. M5a.

**T-M5-29 When task notices are asked for**
- Verifies: SN5, M5-A16.
- [A] Opening c2 sends one `memory.chatNotices { chatId: "c2" }`.
- [A] Type and press Send in c1: nothing is asked on the press, nor while the `chat.send` answer is held. It is asked once, when the start row has its task id from the daemon. A message that continues the task asks nothing.
- [A] A task that starts while an answer is on its way is asked for once that answer is in.
- [A] A reconnect asks again for the open chat only, also when the drop took the first answer.
- [A] A late answer for c2 after c3 was opened draws nothing in c3.
- Runs: [A]. M5c.

**T-M5-30 The notice at its task**
- Verifies: SN5, SN7, M5-A16.
- [A] Notices for t1 `held` and t2 `unavailable`: SN-7 under the message that started t1, SN-8 under t2's, one each.
- [A] They stay after STAT(OK(C2)), after a fresh `AppStore` with the history replayed, and after a reconnect, with no double.
- [A] `more: 12` draws nothing (SQ16). A notice for a task with no row on screen draws nothing. A failed read draws nothing and shows no error. "Open Memory" opens the user page.
- [A] An `unavailable` notice with `reasonKind: "readFailed"`, and one with an unknown one, show SN-8 and no raw name.
- [A] The line is svapna's own row, outside the user's message.
- [B] At SIZES it stands under the message, muted, with no edge and no box of its own.
- Runs: [A] + [B]. M5c.

## The list (TR)

**T-M5-31 The tree from the top**
- Verifies: TR1, M5-A3.
- [A] p1's list: H1, A1, U1 in `root`'s order, all closed. Opening H1 shows A2, then A3. Opening A1 shows UH, and UH shows U2.
- [A] A1's `conflicts` link to A2 makes no row under A1.
- [A] There is no button whose words offer to open everything.
- [A] After `relink` swaps `root`'s order at C2, the rows follow the new order.
- Runs: [A]. M5a.

**T-M5-32 Linked twice, and a cycle**
- Verifies: TR2, TR5, M5-A3.
- [A] A3 shows under H1 and under A2, marked TR-6 in both. A1, with one parent, isn't marked.
- [A] H1, A2, then H1 again: that row has TR-7, no expander and no children. Enter on it opens H1's page.
- [A] A3 under A2 under H1 has no TR-7: it isn't above itself.
- [A] Opening a branch in one place leaves the same memory's other row as it was.
- [A] Walking every branch reaches each of the 7 memories.
- [P] Random graphs of up to 60 memories with cycles and shared links: opening every row ends, every memory is reached, and no row sits under itself unmarked.
- Runs: [A] + [P]. M5a.

**T-M5-33 A row's marks**
- Verifies: TR3, KB6, M5-A3.
- [A] U1 on p1's page: its kind, TR-2, TR-3, TR-4. On the user page: no TR-2. A2: its kind, TR-3, TR-6. The four kinds read TR-1's words.
- [A] An unknown kind from the wire shows no raw name.
- [A] U1's row on p1's page opens its page in the user scope. Back returns to p1's list, with focus on that row.
- Runs: [A]. M5a.

**T-M5-34 Out of date, and the check's line**
- Verifies: TR3, TR8, M5-A2.
- [A] While the check is held: TR-12 once above the list, and no TR-5. The answer has A1's second reference `stale: true`: A1 alone has TR-5, and TR-12 goes. With no stale reference: no mark, no line.
- [A] `commitGone` without `stale` gives no TR-5.
- [A] The check answers `notReady`, `busy` or -32603: TR-13 with Check again, no mark, and Check again sends a new check with a new `checkId`.
- [A] An answer with one reference `unchecked` shows TR-13 beside the marks of the others, for each cause: `noCheckout`, `mismatched`, `notGit`, `gitMissing`, `gitTooOld`, `partialClone`, `noDefaultBranch`, `timedOut`, `cancelled`, `gitFailed`, `invalid`. With `notCheckedYet`, a state of the reference's symbol, as the only cause: no line (SQ9). With `commitMissing` as the only cause, also beside `notCheckedYet`: no line and no TR-5. With `commitMissing` on one reference and `timedOut` on another: TR-13.
- [A] The user page has neither line.
- [A] After a press of Check again, POLITE has TR-13b once: its first form with nothing stale, its second with the number of rows marked TR-5. A check that ran by itself adds nothing to POLITE. A pressed check that ends in TR-13 says TR-13's sentence once and no TR-13b. One whose only unchecked reference is `commitMissing` says TR-13b's first form.
- Runs: [A]. M5a.

**T-M5-35 A check that meets another commit**
- Verifies: PB5, TR8.
- [A] The list's check answers `staleView { commit: C2 }`: the page is read again, then the check is asked with C2. It is asked again at most three times: after the fourth `staleView` answer TR-13 shows, and there is no fifth check. On A1's page the end is ND-30.
- Runs: [A]. M5a.

**T-M5-36 The filter**
- Verifies: TR4, KB5, M5-A3.
- [A] Labelled TR-8. Typing `TEST` on p1's page gives a flat list: `Snapshot tests need a flag`, `Testing`, each once, in title order, with no tree on the page. `plain` finds U1.
- [A] A word that is only in a summary, a hint or a body finds nothing.
- [A] No match: TR-10 with the text typed, escaped. POLITE says TR-9 with the count, and its singular at 1.
- [A] Clearing the box brings the tree back with the same branches open. Escape in the box clears it.
- [A] Typing sends nothing.
- [A] Text that reads as a pattern (`.*`, `[`, `\`) matches only those characters.
- [A] With no match the buttons and the filter stay where they were, above TR-10.
- Runs: [A]. M5a.

**T-M5-37 The buttons above the list**
- Verifies: TR7, PG3.
- [A] M5a: Deleted memories alone, and it opens the deleted list. M5b: TR-14's four. Each opens its form for the page's scope.
- [A] A graph with memories and an empty `root`: Arrange and Group are there and off. With no memories at all they are absent (T-M5-177).
- Runs: [A]. M5a, M5b.

**T-M5-38 Use counts on the list**
- Verifies: TR6, M5-A15.
- [A] p1 answers `tasks: 37` and A1 `opened: 4, declared: 2`; the user scope answers `tasks: 50` and U1 `opened: 9, declared: 1`. The line above says TR-11#1 with 37. A1's row says opened 4, declared 2. H1, not in the answer, says 0 and 0. U1's row says 9 and 1, and names its own 50 tasks in all projects (TR-11#3).
- [A] The `shown` and `listed` numbers aren't on a row. No word or class marks a memory as unused, good or bad.
- [A] While held and after an error the numbers and TR-11 are absent, nothing else changes, and no error shows. One scope failing leaves the other's numbers.
- [A] `tasks: 0` for p1: no TR-11 line above the list and no numbers on p1's rows; the rows' accessible names end with the marks and the title. With `tasks: 4` for the user scope, U1's row on p1's list still reads its numbers with `in the last 4 tasks in all projects`. `tasks: 1`: the line and the numbers are back, in the singular, with zeros for a memory not in the answer.
- [A] On the user page every row uses the user scope's answer. An id found in the other scope's answer is T-M5-166.
- [B] At SIZES: no row moves when the two answers come, in either order, or when one or both fail.
- Runs: [A] + [B]. M5c.

## A memory's page (ND)

**T-M5-39 Every field is on the page**
- Verifies: ND1, ND9, M5-A5.
- [A] A1's page shows, in ND1's order under ND-1's labels: title, marks, summary, when to open it, text, links, code references, evidence, history, details. The marks start with `alpha`, the project's name; U1's start with `Shared` in place of a project's name. Every `MemoryNode` field with a value is on the page once Details is open.
- [A] Details is closed at first. Open, it shows ND-15's labels with the id, ND-60, the kind, ND-59 `You`, created and changed. `Model` and `Dream version` are absent for a user's memory and present for NFULL, with ND-59 `svapna`.
- [A] `protected` true shows ND-16; false shows ND-56.
- Runs: [A]. M5a.

**T-M5-40 The body and its switch**
- Verifies: ND2, ES5, ES6.
- [A] A1's body opens "Formatted" with ND-2's switch. "As written" shows the stored text in a monospace block with its line breaks.
- [A] An empty body shows ND-5 and no switch.
- [A] A memory whose body can't be formatted, opened right after one shown "Formatted", opens "As written".
- Runs: [A]. M5a.

**T-M5-41 Links both ways**
- Verifies: ND3, ES9, M5-A5.
- [A] ND-6's three lists. A1: "Leads to" has `Writing`; "May conflict with" has `Snapshot tests need a flag`. A2's "Linked from" has H1 (leads here) and A1 (may conflict) in ND-57's words. Empty lists show ND-8.
- [A] U1, with a `linkedFrom` of the user root, p1's root and p2's root: ND-7 for each, muted and not a link, with the project's name for the two from projects.
- [A] A link from another project's memory shows that project's name and opens the memory in that project's page. One whose `projectPath` is absent shows PG-9.
- [A] Two `open` entries give TR-6; one `open` and one `conflicts` don't.
- [A] Lists over 10 are T-M5-174.
- Runs: [A]. M5a.

**T-M5-42 A code reference's state, row by row**
- Verifies: ND4, M5-A5.
- [A] Each reference shows its path, symbol, branch and 7 characters of its commit under ND-9's labels, and a copy button that copies the stored path and opens nothing. Then, from the page's check:

  | Answer | Line |
  | --- | --- |
  | check held | ND-20 |
  | `atTip: present`; no tip and `atCommit: present`; each with no symbol, and with the symbol found | ND-21#1; ND-21#2 |
  | no tip and `atCommit: pathMissing`, not `stale` | ND-22#2, never ND-21 |
  | `stale`, `atTip: pathMissing` | ND-22#1, with the tip's branch |
  | `stale`, `symbol: missing`, with a tip; with none | ND-23#1; ND-23#2 |
  | `commitGone`, `atTip: pathMissing` | ND-22#1 and ND-24, two lines |
  | `commitGone`, `atTip: present` | ND-21#1 and ND-24, two lines |
  | `commitGone`, no tip (`atCommit: commitMissing`), with and without a symbol | ND-24 alone, never ND-21 or ND-31 |
  | the same with `symbol: unchecked`, cause `commitMissing` | the same: one ND-24, no ND-30 and no Check again |
  | `commitGone` and `unchecked` | the cause's line and ND-24 |
  | cause `noCheckout`, `mismatched` | ND-25 |
  | `notGit` | ND-26 |
  | `gitMissing`, `gitTooOld` | ND-27 |
  | `partialClone` | ND-28 |
  | `noDefaultBranch` | ND-29 |
  | `timedOut`, `cancelled`, `gitFailed`, `notCheckedYet`, an unknown one | ND-30 with Check again |
  | `invalid` | ND-31 |
  | `atTip: present`, `symbol` unchecked by `timedOut`; by `partialClone` | ND-30; ND-28; never ND-21 (SQ27) |

- [A] The branch named is the one it was checked on, `tips[tip].ref`, also when that differs from the reference's own. `refs/heads/feat/x` shows as `feat/x`, `refs/remotes/origin/main` as `origin/main`, and `refs/` is never shown (SQ8).
- [A] States are matched by `id` and `index`, so an answer in another order puts each state on its own reference.
- [A] Two references where one is stale: only that one says so.
- Runs: [A]. M5a.

**T-M5-43 The page's check never blocks anything**
- Verifies: ND4, PB5.
- [A] With the check held, failed, or every reference stale, the rest of the page works, and in M5b Edit, Pin and Save are on.
- [A] A check that fails as a whole (`notReady`, `busy`, -32603) gives each reference ND-30. Check again asks once, with the page's `id`.
- [A] After ND-30's Check again, POLITE has TR-13b once: its first form with nothing out of date, its second with the number of ND-22 and ND-23 lines. When any of ND-25 to ND-30 still shows, it is TR-13's sentence instead, once and not for each reference.
- Runs: [A]. M5a, M5b.

**T-M5-44 What happened, in words**
- Verifies: ND6, ND7a, M5-A5.
- [A] One history with a version per row of ND7a. Each line has its time and exactly:

  | Version | Words |
  | --- | --- |
  | `unreadable`, also when `outside` or by the user | ND-52 |
  | `outside`; `outside` and `removed` | ND-40; ND-41 |
  | actor `dream`; actor `svapna`; an unknown actor | ND-51 |
  | `create`, `own` true; false | ND-42; ND-43 |
  | `edit`; `pin`; `relink` | ND-44; ND-45; ND-46 |
  | `delete`, `own` true; false | ND-47; ND-48 |
  | `restore`, `own` true; false | ND-49; ND-50 |
  | `acknowledge` by the user; an unknown action by the user | ND-58 |

- [A] No line with `own: false` contains ND-42, ND-47 or ND-49.
- [A] A version with no `at`, as an unreadable one can be, shows ND-52 alone, with no empty, `Invalid Date` or 1970 time (Q42). It keeps its place in the order.
- [A] An `outside` version never gets a line that starts with "You".
- Runs: [A]. M5a.

**T-M5-45 Which versions open**
- Verifies: ND6, MX4.
- [A] Newest first, as answered. `present` lines are links. `removed` and `unreadable` ones aren't, and their words say why.
- [A] 200 versions and `more: true`: once the whole list is open (T-M5-174), ND-19 is at the end.
- Runs: [A]. M5a.

**T-M5-46 An older version**
- Verifies: ND7, M5-A5.
- [A] Opening one sends `memory.version` with that commit. ND-17 with its time is above the fields. History, use, code-reference states and "Linked from" aren't there, and no `checkCodeRefs` is sent.
- [A] A link to a memory in either graph shows its title. One in neither shows ND-18, muted, with no link.
- [A] A version marked `outside` opens "As written" with ND-3, and says it wasn't written by svapna, even when its body would format. The user can then switch to Formatted. With a body ES5 refuses, Formatted is off, with ND-3#2 and then ND-4: the words "shown as written" are on the page once (SQ22).
- [A] NFULL as an older version shows its model, dream version and evidence.
- [A] Nothing but Restore (M5b) can change anything from this page.
- Runs: [A]. M5a.

**T-M5-47 Evidence**
- Verifies: ND8, M5-A5.
- [A] No evidence: no Evidence label on the page. NFULL: date, source, project, snippet and hash all show under ND-54's labels, the snippet as plain text. `userTyped`, `userPasted`, `repo`, `toolOutput` and an unknown source read ND-55's words, never the raw name (SQ7).
- Runs: [A]. M5a.

**T-M5-48 Use on a memory's page**
- Verifies: ND5, TR6, M5-A15.
- [A] The section stands between code references and evidence. A1: ND-13 with 37, then shown, listed, opened and declared in that order. Not in the answer: four zeros. U1: ND-13 with 50 and ND-14. While loading or after a failure the section is absent, with no error. Its room is kept while loading, and gone after a failure.
- [A] `tasks: 0`: no Use heading and no ND-13 on A1's page. On U1's page it goes by the user scope's answer.
- [A] A1's numbers come from p1's answer and U1's from the user scope's, whichever list the page was opened from (T-M5-166).
- [B] At SIZES nothing on the page moves when the numbers come.
- Runs: [A] + [B]. M5c.

## Deleted memories (DL)

**T-M5-49 The list and an entry**
- Verifies: DL1, DL2, DL4.
- [A] Headed DL-1 with DL-4 under it. Entries in the answered order with title and DL-5's date. Two entries with one title stay two.
- [A] Opening an entry sends `memory.history` for its id and shows its versions. A `present` one opens as T-M5-46 says. There is no Restore in M5a; from M5b the entry and the version each have one.
- [A] `more: true`: DL-3.
- Runs: [A]. M5a, Restore M5b.

**T-M5-50 Opened by a link**
- Verifies: DL3, LD7, KB2.
- [A] From a link to a deleted memory that the list holds: its entry is expanded and has focus, and the others are closed.
- [A] The list was cut and doesn't hold it: one `memory.deleted` with its `id`, and the entry shows, focused.
- [A] No entry at all: LD-6 with no LD-6b.
- Runs: [A]. M5a.

## A change made outside svapna (HC)

**T-M5-51 The card's first lines**
- Verifies: HC1, HC10.
- [A] HELD: HC-1, HC-2, HC-3, in that order, before any title or path from the change.
- [A] HELD0: HC-5 in place of HC-3. HABS and HFOR: HC-1, no HC-2, and HC-13 or HC-14 second, before HC-3.
- [A] No button on the card is the accented one. The keys `y`, `a`, `n` and Enter with nothing focused send nothing.
- Runs: [A]. M5a.

**T-M5-52 What changed**
- Verifies: HC2, LO5, ES9, M5-A6.
- [A] OCH-A: grouped by scope, with every change of a scope under one label, and each with HC-6's word, HC-7's kind and its title. The `bench` file has HC-7b. A memory with no `title` shows its path. p1's `root` shows ND-7, muted, and its path isn't in the row.
- [A] The groups and the rows stand as the answer has them. An answer with the user scope, then p2, then p1, and with rows in neither title nor path order, is drawn in that order (SQ32).
- [A] While the list is held: HC-10.
- [A] `unexpected` files stand above the list under HC-8, path only, with no button to open one. Five show all, with no Show more. With 100 and `unexpectedMore: 4`: five, then HC-9b#1 with HC-9#2 beside it, saying 95. A press shows all 100 and sends nothing, and HC-9#2 with 4 stands after them (SQ42, SQ43).
- [R] HC-8 and HC-16 use the danger colour, and a thin line closes each of their blocks.
- [A] An `unexpected` path with `cut: true`, and a problem with `pathCut`, show HC-32 beside the path. Without the flag it isn't there (SQ7).
- Runs: [A]. M5a.

**T-M5-53 Show more reaches the last file**
- Verifies: HC3, HC8, MX4, HC2, M5-A6.
- [A] 1,000 files with `more: 1500`: HC-9#1 with 1,500 and HC-9b#1. Accept is off with HC-34 until the third part is in (T-M5-194). A press sends `outsideChange { after: <the last path of the answer> }`, and its rows are added after the last row. A scope that goes on in the next part keeps its one label, and no row that was there moves, goes or shows twice. A third part ends it: the 2,500th file shows, and HC-9#1 and Show more are gone.
- [A] `more: 1`: the singular.
- [A] Two `unexpected` files and `unexpectedMore: 4`: HC-9#2 with 4, and no Show more for them.
- [A] A part that fails leaves the rows and Show more, so it can be pressed again. The second press sends the same `after`.
- [A] A later part carrying another `live` or `last` is never added to the first: the card reads itself again with HC-21, as HC8 says, and no row of the first change stays beside one of the second (SQ2).
- Runs: [A]. M5a.

**T-M5-54 A change too large to show**
- Verifies: HC3, HC6, MX5, M5-A6.
- [A] `capped` set: HC-12, no name of the cap, Accept INERT with HC-12, no `memory.checkOutside`, and Undo on.
- Runs: [A]. M5a.

**T-M5-55 One file's change**
- Verifies: HC4, KB6, M5-A6.
- [A] A1's change opens in place and sends `{ live: { at, CX }, last: C1, path }`. Which ones open by themselves is T-M5-169.
- [A] Added and removed lines start with `+` and `-` in text. Nothing in a line is formatted.
- [A] `binary`: HC-24 and no rows. `lineEndingsOnly`: HC-25.
- [A] The `bench` and `deletedEntry` files open the same way.
- [A] `staleChange` follows T-M5-63. `unknownPath`, `notReady`, `busy` and -32603 show LD-3 and LD-5 in that row, with the rest of the card as it was, and the next change is read. `outsideUnreadable` is T-M5-191.
- Runs: [A]. M5a.

**T-M5-56 Show more of a change**
- Verifies: HC3, HC4, MX4, M5-A6.
- [A] 400 entries with `cut: true`: HC-23 and HC-9b#2. A press sends the same call with `skip: 400`. The new rows follow the old ones. At `cut: false` both go, and the last line of the change is on the card.
- Runs: [A]. M5a.

**T-M5-57 Diffs take turns**
- Verifies: HC4.
- [A] With 25 changed files and the first 20 read, open the last five at once with `outsideFile` held: one request. Each next one goes out when the last has answered, until all five show.
- [A] A row opened while the first 20 are being read waits its turn too: never two `outsideFile` requests at once, and every one is served.
- Runs: [A]. M5a.

**T-M5-58 The check of the change**
- Verifies: HC5, HC6, PB1, PB2, PB5, M5-A6.
- [A] `checkOutside` is sent once, after the list is on screen, with the card's `live` and `last`. Meanwhile: HC-18, Accept INERT, Undo on. In every row below the first changes have been read, and the list has `more: 0` unless the row says otherwise. That the check doesn't wait for them is T-M5-192.

  | Answer | Card | Accept |
  | --- | --- | --- |
  | no problems | HC-15 | on |
  | no problems, with the list's `more` above 0 | no HC-15 | INERT, HC-34 |
  | two problems, `more: 3` | above the changes: HC-16, each starting with its title in quotation marks, ND-7 or its path, PB-60 with 3, Check again | INERT, HC-16 with the first problem and PB-60 with 4 (SQ42) |
  | `codeRefNotFound`, unchecked by `timedOut`, as a git that hangs gives | the same, as a problem in PB-24b's words, never PB-24's, and no HC-17 | INERT, HC-16 with that problem in PB-24b's words |
  | `notReady`, `busy`, `secretsUnavailable` | HC-17 at the top of the card, in bold, and, once Accept is on, beside Accept, with Check again | on |
  | `outsideUnreadable { path }` | PB-86 with the path, no HC-17 | INERT, PB-86 |
  | `outsideUnreadable` with no `path` | PB-86b, with no `undefined` | INERT, PB-86b |
  | -32603, an unknown reason | HC-17 in both places in the same way, with Check again | on (SQ11) |
  | `outsideNewer { path }` | PB-87 with the path, no HC-17 | INERT, PB-87 |
  | `staleChange` | T-M5-63 | |
  | `notHeld` | the page as it now is | gone |

- [A] PB-24b shows for every cause of an unchecked reference, and also when `checkFailed` answers a press of Accept. The other `codeRefNotFound` problems keep PB-20 to PB-23. The form keeps PB-24 (T-M5-123).
- [A] "Check this change again" sends a new check with a new `checkId`, the same `live` and `last`, and HC-18 shows again.
- [A] A problem about p1's `root`, which has no title, starts with ND-7, muted and with no quotation marks, in the list and beside Accept. Its path isn't there. One about a memory with no title starts with its path.
- [A] Problems have no link to open a memory and none of PB3's buttons.
- [A] While another cause keeps Accept off, HC-17 stands at the top of the card and not beside Accept.
- Runs: [A]. M5a.

**T-M5-59 When no check is sent**
- Verifies: HC5, M5-A6.
- [A] With `unexpected` files, `capped`, `canAcknowledge: false`, `live` absent or foreign, or a list that couldn't be read: no `memory.checkOutside`, and no HC-15, HC-17 or HC-18.
- Runs: [A]. M5a.

**T-M5-60 Accept is off, and the card says why**
- Verifies: HC6, HC8, LD8, MX5, M5-A6.
- [A] INERT, with its line beside it: HC-10 while the list loads, and while one of the first 20 changes is read; LD-3 with LD-5 while one of them has failed (T-M5-170); PB-86 when any change was `outsideUnreadable` (T-M5-191); HC-18 while the check runs; HC-11 when the list couldn't be read; HC-12 when `capped`; HC-26 with one unexpected file; HC-16 with problems; HC-34 while the newest part of the list answered `more` above 0 (T-M5-194); HC-30 for `canAcknowledge: false` and nothing else.
- [A] For every pair of these causes that can hold together, Accept is off with one line beside it, the first of: HC-11, or the line that stands for it (HC9); HC-12; HC-26; PB-87, PB-86 or PB-86b; HC-16 with the first problem; HC-30; LD-3 with LD-5; HC-34; HC-10; HC-18. HC-34 is paired with HC-18, HC-10, LD-3 and HC-16 among them. When the first cause ends, the other's line takes its place.
- [A] HC-21 stands above whichever line shows. HC-15, and HC-17 beside Accept, are there only while Accept is on; HC-17 at the top of the card stays either way.
- [A] Its description is that line, not the one at the top of the page.
- [A] While no check has run yet for the change, Accept is INERT.
- Runs: [A]. M5a.

**T-M5-61 Accept**
- Verifies: HC6, HC8, LD8, FM8, KB5, PB5, M5-A6.
- [A] With the check passed and the changes read, the two buttons read HC-19. One press sends one `memory.acknowledge { live: { at, CX }, last: C1 }`, with no dialog. A double click, and a repeated Enter, send one.
- [A] In flight: HC-31#1, and Undo is off. HC-15 (or HC-17) is still beside Accept, and Accept's place on the page is the same before, during and after a refused press.
- [A] The answer OK(CX): the list shows, and HC-22#1 is announced once. A status OK(CX) that comes before the answer changes nothing until the answer is in, and HC-22#3 is never said.
- [A] `checkFailed` shows its problems as the check does. `secretsUnavailable` shows PB-88b, -32603 PB-80, `busy` PB-81. After each, memory is still held, Undo is on, and nothing is sent again.
- [A] In flight the button stays focusable and says it is unavailable, and a second press sends nothing. After Accept has worked, focus is on the page's heading; after a refusal it is still on the button. When the refusal turns Accept off, focus goes to the line beside it that says why, or with `checkFailed` to the first problem. The same for Undo and Start memory fresh.
- [B] Accept's place on the screen is the same before, during and after a refused press.
- Runs: [A] + [B]. M5a.

**T-M5-62 Undo asks once**
- Verifies: HC7, KB3, LD8, M5-A6.
- [A] Undo is in the bottom bar, with HC-20 above it. A press opens DLG with HC-27, HC-28 and HC-29, focus on Cancel. Cancel, Escape and Enter on Cancel send nothing, and focus goes back to the button.
- [A] "Undo the change" sends one `memory.revert { live: { at, CX }, last: C1 }`. A double click sends one. In flight: HC-31#2. The answer OK(C1): the list, and HC-22#2 announced.
- Runs: [A]. M5a.

**T-M5-63 The change moved again**
- Verifies: HC8, MX1, M5-A6.
- [A] With the diffs open, push HELD with `live: { at, CY }`: HC-21 shows at the top of the card and beside Accept, the card reads itself again, every diff is closed and dropped, the first 20 of the new list open, and a new check goes out with CY. Accept is off until that check is in. A late answer for CX (list, diff or check) changes nothing.
- [A] The same with the same `live` and another `commit`.
- [A] Accept answered `staleChange { status: HELD at CY }`: HC-21, the card as it is now, and no second `acknowledge` without a press. The next press sends CY. The same for Undo. `notHeld` and `noLast` show the page by the status that came with them.
- [A] The undo dialog is open when the change moves: no press in it can send `revert` with CX after the card shows CY, or with CY without HC-21 in view.
- [A] A status with the same `live` and `commit` reads nothing again and shows no HC-21.
- Runs: [A]. M5a.

**T-M5-64 The hold ends elsewhere**
- Verifies: HC8, KB2, KB5.
- [A] W2X accepts: OK(CX) arrives. The card goes, the list shows, HC-22#3 is announced. Focus that was in the card is on the heading.
- [A] The status UNAV(`ioFailed`) instead: UN takes the card's place, and HC-22 isn't said.
- [A] The undo dialog is open when either comes: it goes too, nothing is sent, and focus is on the heading.
- Runs: [A]. M5a.

**T-M5-65 Undo works when every read fails**
- Verifies: HC7, HC9, M5-A6.
- [A] `outsideChange`, `graph` and `scopes` all fail by the time limit: HC-11#2 with LD-5, and Undo is on. It sends `live` and `commit` as `memory.status` gave them.
- [A] The list loads and every `outsideFile` and the check fail: Undo is on and sends the card's `live` and `last`.
- [A] `canRevert: false`: HC-11#1, and no Undo.
- [A] `outsideChange` answers `outsideUnreadable`, as for a damaged tree: PB-86, or PB-86b with no path, in the list's place, Accept off, Undo on.
- [A] The list fails with `busy`: LD-3 with LD-5, Undo on; with -32603: PB-80 with LD-5, Undo on. HC-11, or the line that stands for it, comes after HC-3, where the list would be.
- Runs: [A]. M5a.

**T-M5-66 Nothing to show: absent and foreign**
- Verifies: HC9, LO2, HC7, M5-A6.
- [A] HABS: the order is HC-1, HC-13, HC-3, and no list; HFOR: HC-1, HC-14, HC-3. HC-2 isn't there. Undo is offered and sends `live: { kind: "absent" }` or `foreign`. Accept isn't offered.
- [A] Either with no `last`: the order is HC-1, HC-13 or HC-14, HC-5, no Accept and no Undo, and Start memory fresh is in the bottom bar, once and nowhere on the card, with no HC-20.
- [A] In all four, HC-33 isn't there (SQ46).
- Runs: [A]. M5a.

**T-M5-67 Nothing accepted yet**
- Verifies: HC10, UN4, LO2, HC7, M5-A6.
- [A] HELD0 with a list of added files: no Undo and no HC-20. Start memory fresh is in the bottom bar and nowhere on the card, with HC-33 beside it while Accept is below what is on screen. The changes open by themselves as T-M5-169 says. Accept follows T-M5-60 and sends `live` with no `last`. Start memory fresh opens the dialog of T-M5-73 and sends `seen: { state: "held" }`.
- Runs: [A]. M5a.

**T-M5-68 The connection drops during Accept or Undo**
- Verifies: LD8, FM9, MX1.
- [A] Drop it with `acknowledge` in flight: the buttons are off, with the banner. After the reconnect the page is read again, FM-18 shows, the buttons work by the page's new state, and nothing is sent again. The same for `revert`, `startFresh` and `recheck`.
- [A] `getStatus` then answers OK(CX): the list shows, and HC-22#1 isn't claimed.
- Runs: [A]. M5a.

## Memory isn't working (UN)

**T-M5-69 Why**
- Verifies: UN1, M5-A7.
- [A] In this order: UN-1, UN-2, one line for the reason. UN-13's buttons are in the bottom bar: Check again always, Start memory fresh by `canStartFresh`, the log by this table:

  | Kind | Line | Log button |
  | --- | --- | --- |
  | `gitMissing`, `gitTooOld` | UN-3, UN-4 | no |
  | `guardFailed { check }` | UN-5, and the check's name nowhere; no path, no copy button and no second line | yes |
  | `guardFailed { check, found, path }` | T-M5-195 | yes |
  | `repoMissing` | UN-6 | no |
  | `newerFormat { path }` | UN-7, the path, a copy button | no |
  | `corruptObject` | UN-8 | yes |
  | `readerFailed` | UN-9 | yes |
  | `startCheckFailed` | UN-10 and the problems | no |
  | `ioFailed` | UN-11 | yes |
  | `somethingNew` | UN-12 | yes |

- [A] The log button calls `open_diagnostics_log` once.
- [A] Git missing or too old offers no Start memory fresh.
- Runs: [A]. M5a.

**T-M5-70 The start check's problems**
- Verifies: UN1, PB1, LO5, M5-A7.
- [A] Three problems with no titles, one of them about a `root`, `more: 7`: that one starts with ND-7, muted, and the others with their paths, in PB's words, and PB-60 says 7. The order is UN-1, UN-2, UN-10, the problems. No link and no PB3 button. POLITE has UN-1 then `10 problems` in one announcement, once; ASSERT has no count.
- [A] Eight problems and `more: 7`: five, then HC-9b#1 with PB-60 beside it, saying 3. A press shows all eight and sends nothing, and PB-60 with 7 stands after them. The press of Show more announces nothing.
- [A] One problem and `more: 0`: the count said is `1 problem`.
- Runs: [A]. M5a.

**T-M5-71 Check again**
- Verifies: UN2, UN3, LD8, KB5, M5-A7.
- [A] One press, one `memory.recheck {}`. UN-14 while it runs, with Check again and Start memory fresh off.
- [A] OK: the list, and UN-16 announced. HELD: the card, and the hold announced. UNAV of the same or another reason: that reason's line and UN-15. UNAV(`startCheckFailed`) with 2 problems: UN-15, then `2 problems`; focus stays on Check again.
- [A] UN-15 is asked into view once each time it appears: with a file named, with problems, and with another reason. A status that comes by itself asks for nothing, and so does a check that was refused. Focus stays on Check again.
- [A] It is offered for every reason, git included.
- [A] `busy` and `notReady` show LD-3, -32603 shows PB-80, with no LD-5; Check again is on again, and the line goes at the next press.
- Runs: [A]. M5a.

**T-M5-72 It works again by itself**
- Verifies: UN3, KB5.
- [A] STAT(OK(C1)) with the page open: the list shows and UN-16 is announced, once. The first OK after START announces no UN-16.
- Runs: [A]. M5a.

**T-M5-73 Start memory fresh: the dialog**
- Verifies: UN4, KB3, LD8, M5-A7.
- [A] UN-18, UN-19 with `C:\tmp\home`, UN-20. Focus is on Cancel. Cancel, Escape and Enter on Cancel send nothing.
- [A] With no `dataFolder`, UN-19 says "svapna's data folder" and shows no path and no `undefined`.
- [A] "Start fresh" sends one `memory.startFresh { seen: { state: "unavailable", reasonKind: "corruptObject" } }`, as the dialog's status said. In flight: UN-22. A double click sends one.
- [A] The answer OK: the dialog closes, and the empty list shows LD-8.
- [A] `canStartFresh: false`: no button at all.
- Runs: [A]. M5a.

**T-M5-74 The dialog closes when the state moves**
- Verifies: UN4, MX1, M5-A7.
- [A] Open on UNAV(`ioFailed`): OK(C1), HELD0 and UNAV(`corruptObject`) each close it, and nothing is sent. The page shows the new state.
- [A] The same state and reason again leave it open, with focus where it was.
- [A] Open on `guardFailed` with `found: "extra"` and a path. A status with another path, then one with `found: "shared"`, then one with neither: the dialog stays open each time, with focus where it was, on Cancel and in another run on Start fresh; the page behind it shows the new lines and path; nothing is sent. A press of Start fresh then sends one `seen: { state: "unavailable", reasonKind: "guardFailed" }`, with no path and no word.
- [A] From there, `ioFailed` closes it.
- Runs: [A]. M5a.

**T-M5-75 When starting fresh fails**
- Verifies: UN5, PB5.
- [A] `notAllowed { status }`: the dialog closes, and the page shows that status. -32603: UN-21 in the dialog, which stays open. A new press sends a second request, and nothing is sent without one.
- [A] Its dialog is closed while the call runs, and then the call is refused: the page still shows the reason, on UN's page and on the held page.
- Runs: [A]. M5a.

**T-M5-195 A file svapna can name**
- Verifies: UN1 ("A file svapna can name"), UN-5 to UN-5d, MX7.
- [A] UNAV(`guardFailed`) with `check: 3` and `path: C:\tmp\home\memory.git\notes-old`. After UN-1 and UN-2, in the order of the document:

  | `found` | First line | Then | Second line |
  | --- | --- | --- | --- |
  | `extra` | UN-5 | the path, a copy button | UN-5a |
  | `link` | UN-5 | the path, a copy button | UN-5b |
  | `shared` | UN-5c, and UN-5 nowhere | the path, a copy button | UN-5d |
  | `somethingNew`, `toString` | UN-5 | the path, a copy button | none, and none of UN-5a to UN-5d |

- [A] The path stands in a block of its own, alone, in the monospace style `newerFormat`'s path has, and no sentence holds it. The words `somethingNew`, `toString` and the check's name are nowhere in the text, a name or a tooltip.
- [A] UN-5d shows `git clone` as those two words, with no backtick (SQ52).
- [A] The bottom bar is as for any `guardFailed`: Check again, Start memory fresh, Open the log.
- [A] Check again answered with the same reason: UN-15 comes after the second line, or after the path where there is none.
- [A] On p1's page only SN-4 shows: no path and none of these lines (T-M5-08).
- Runs: [A]. The PR for issue 302.

**T-M5-196 The path a guard found**
- Verifies: UN1, ES1, ES2, MX2, MX3, M4 ST1 (`pathCut`).
- [A] A path whose last name is HS without its `/`, and one with a line break and a tab: shown escaped, with a line break and a tab as marks too. No link, picture or bold text comes from it, and a click on it sends nothing.
- [A] Copy puts the path on the clipboard exactly as sent, the raw characters included, once per press, and sends nothing to the daemon. Its name is Copy, as for `newerFormat`, and holds no raw character.
- [A] `pathCut: true`: the path shows as sent, there is no copy button, and the lines above and below are the same. For a path cut for its length (1,021, 1,023 and 1,024 bytes, since a cut never splits a letter) HC-32 stands right under it, before the second line. For a short name with U+FFFD there is no HC-32. A path of 1,024 bytes that wasn't cut has Copy and no HC-32. HC-32 is never announced. Not covered, and accepted: a name that isn't text, in a path of 1,021 to 1,024 bytes that wasn't cut, gets HC-32 too, since the status doesn't say why `pathCut` is set.
- [A] Several spaces in a row are all in the text. [B] They are drawn as wide as they are many (T-M5-204).
- [A] Focus is on Copy when a status with `pathCut: true` comes: the button is gone and focus is on the heading (KB2).
- Runs: [A]. The PR for issue 302.

**T-M5-197 What is said about a file a guard found**
- Verifies: UN1, UN2, UN4, KB5.
- [A] OK, then this status, with the user page open, for each of the three words: POLITE has one announcement, UN-1 alone. Neither POLITE nor ASSERT ever holds the path, any part of it, or UN-5 to UN-5d.
- [A] The same status again: nothing is said, and nothing on the page changes.
- [A] Another `path`, then another `found`, by themselves: the page shows the new ones and nothing of the old, focus and scroll stay, no write is sent, and none of the block's lines is said. Whether UN-1 is said again isn't tested (SQ57).
- [A] `found` goes and the check stays: UN-5 alone, with no empty block left. `found` comes back: the whole block again.
- [A] Check again answered with another `found`: the new lines, UN-15 after them, and focus stays on Check again.
- Runs: [A]. The PR for issue 302.

## Showing text from memory (ES)

**T-M5-76 Every surface is escaped**
- Verifies: ES1, MX2, MX3, M5-A4.
- [A] One row per surface. HS, or HL where the value is one line, is shown escaped:

  | Value | Where |
  | --- | --- |
  | title | tree row, filter row, page heading, links both ways, deleted list, older version, card, the problem beside Accept, forms' headings, "Unsaved drafts", Group's LN-8, pickers, delete dialog (between DR-1 and DR-2 too), orphans, dropped links, problems, the divider |
  | the user's own filter text | TR-10 |
  | summary, openWhen | a memory's page, an older version, the saved value under a field |
  | body | formatted, as written, the saved value |
  | code reference path, symbol, branch | a memory's page, the forms, ND-23's sentence |
  | tip branch | ND-21 to ND-23 |
  | `memory.head` branch | the form |
  | model, dreamLogic, evidence snippet | NFULL |
  | project path and name | PG-2, PG-4, PG5's line, PG6, the marks of a memory's page, the line under a form's heading, "Linked from", the delete dialog |
  | outside path, `unexpected` path, outside title | the card |
  | diff line (`same`, `add`, `del`) | the card |
  | problem `title`, `path`, `name` | a form, the card, UN-10 |
  | `reason.path`, `dataFolder` | UN-7, UN-19 |
  | `outsideUnreadable`, `outsideNewer` path | PB-86, PB-87 |

- Runs: [A]. Each PR for its surfaces.

**T-M5-77 Names, tooltips and announcements are escaped too**
- Verifies: ES1, MX2, M5-A4.
- [A] For HL as a title: the row's accessible name, MEMP's name for a hostile folder, the name of the memory page's menu button, the name of a form's bottom bar, a cut value's tooltip, the dialogs' names, the filter's announcement and a problem's announcement each hold the marks as plain text and none of U+202E, U+200B, U+0007, U+E0041 or LF.
- [A] Sweep: no attribute in the document holds any character of P2.6 P2's list.
- Runs: [A]. Every PR.

**T-M5-78 One line stays one line**
- Verifies: ES2, M5-A4.
- [A] A title `a\nb\tc` shows as `a<U+000A>b<U+0009>c`, both marked, in every one-line surface of T-M5-76. In a diff line and in a body as written, a tab stays a tab, and in a body a line break stays a line break.
- [A] CRLF in a title shows both marks.
- Runs: [A]. M5a.

**T-M5-79 Long values**
- Verifies: ES3, MX4.
- [A] A path of 200 characters is whole in the card, and one of 201 is cut, visibly. Opened, that file's diff shows the path whole.
- [A] A code reference path of 300 characters is whole on the memory's page. A 1,000-character project path is cut in lists, dialogs and notices.
- [A] The cut counts the value's characters, not its marks, and never splits a mark or a surrogate pair.
- Runs: [A]. M5a.

**T-M5-80 Only the body is ever formatted**
- Verifies: ES4, M5-A4.
- [A] `**bold** # h [x](https://example.invalid) <b>y</b>` as a title, summary, hint, snippet, symbol, path, diff line, problem title and divider title: shown exactly as typed, with no element made from it.
- Runs: [A]. Every PR.

**T-M5-81 A body that formatting would hide opens as written**
- Verifies: ES5, M5-A4.
- [A] Each of these, in a body beside one plain paragraph, opens "As written", with "Formatted" off, ND-4 as its reason, and every character of the body on screen: `[t](https://example.invalid)`; `[t](https://example.invalid "hidden")`; `[t][r]` with `[r]: https://example.invalid`; `<https://example.invalid>`; `![alt](https://example.invalid/i.png)`; `<b>x</b>`; `<script>x</script>`; `<!-- hidden -->`; `&#8238;`; `&amp;`; an unused definition; `x[^1]` with its footnote; a fence with the info line `js title="hidden"`.
- [A] A bare `https://example.invalid`: whichever view shows, it is whole, and it isn't an `a`.
- [A] Each allowed construct, alone and all together, opens "Formatted": paragraphs, emphasis, strong, inline code, a fence with no info line, headings, lists, block quotes, line breaks, rules, tables.
- Runs: [A]. M5a.

**T-M5-82 Text a parser can drop by itself**
- Verifies: ES5, MX4.
- [A] As soon as the page opens, the word `HIDDEN` is in the visible text for a table row with more cells than its header, for `~~HIDDEN~~` with its tildes, and for `- [x] HIDDEN` with its box as text. For a body that starts with U+FEFF, one that holds U+0000 and one with a lone CR, the mark for that character is visible. For `\*HIDDEN\*` the backslashes are. Each opens "As written", with Formatted off and ND-4. So does a table with a row that has fewer cells than its header (SQ6).
- Runs: [A]. M5a.

**T-M5-83 The formatted view has no way out, even when driven directly**
- Verifies: ES5, MX3, M5-A4.
- [A] Render the component alone with a link, an autolink, an image, `[x](javascript:alert(1))`, `[x](data:text/html,y)`, a reference link, raw HTML with `onclick`, and `&#8238;`. There is no `a`, `img`, `iframe`, `script`, `style`, `svg` or `form`, no `href`, `src` or `on*` attribute, and every address, alt text and tag is there as text.
- [A] `&#8238;` gives the mark `<U+202E>`, never the raw character.
- [A] Clicking every element inside it sends no command.
- Runs: [A]. M5a.

**T-M5-84 A real mark and a typed one look different**
- Verifies: ES5, ES6, M5-A4.
- [A] A body and a title holding the typed characters `<U+202E>` beside a real U+202E: the real one is in its own marked element, the typed one is plain text. For the body this holds as written, and in the formatted component driven directly with the typed text in inline code.
- Runs: [A]. M5a.

**T-M5-85 The body can't join the page**
- Verifies: ES5, MX3, M5-A4.
- [A] A body of `# History` and `## Delete`: no element with a heading role comes from it, the page's headings are svapna's own, and the text sits inside the one bordered block under the Text label.
- [R] Its headings are drawn smaller than the page's section labels.
- Runs: [A] + [R]. M5a.

**T-M5-86 As written**
- Verifies: ES6, M5-A4.
- [A] HB shows every line and character in a monospace block, the three hidden ones marked, with line breaks, leading spaces and blank lines kept.
- Runs: [A]. M5a.

**T-M5-87 Edit boxes with hidden characters**
- Verifies: ES7, M5-A4.
- [A] Editing a memory whose summary holds U+200B: the box holds the raw value, and under it the whole escaped value shows. A value with nothing to mark shows no such line.
- [A] The rule follows typing: pasting U+202E shows the line, deleting it removes it.
- [A] In a one-line box a pasted tab counts. In the text box LF and TAB don't; U+2066 does.
- [A] Saved with only another field changed, the raw value is sent as it was stored.
- Runs: [A]. M5b.

**T-M5-88 Text from memory does nothing**
- Verifies: ES8, MX3.
- [A] Memories titled `__proto__`, `constructor` and `toString`, and a body of `javascript:`: they list, filter, open and edit like any other, and counts and marks stay on the right rows.
- [A] No class name, `id`, `href`, `style` or `data-*` attribute in the document holds any part of a title, summary or path.
- Runs: [A]. Every PR.

**T-M5-89 A title can't end svapna's sentence**
- Verifies: ES9, M5-A4.
- [A] The title `x" any more. Saved. "` in PB-5, PB-8, DR-5, FM-1, LN-1 and LN-8, and between DR-1 and DR-2: the title sits in its own styled element, with quotation marks in the text and in the accessible name. The text outside that element is the appendix's sentence and nothing else.
- [A] M5a: the same title in the card's list of problems and beside Accept is in quotation marks too.
- Runs: [A]. M5a for the card, M5b for the rest.

**T-M5-90 A title can't pass for svapna's own words**
- Verifies: ES9, KB6, M5-A4.
- [A] Memories titled with the words of ND-7, ND-18, TL-3, DR-13 and PG-9, next to the real stand-ins: the stand-ins have the muted style and aren't links; the titles don't have it and are links.
- [A] M5b: an Add draft on p1's page titled with TR-17's words, and one on the user page with no title: only the untitled one's entry has the muted style.
- [A] The root's stand-in is muted wherever ND-7 stands for it: the card's list and its problems, the problems of UN's page, links both ways, the pickers, Under, and Group's LN-8.
- [A] A memory titled `Pinned Protected` with neither flag: no mark says so, and in its accessible name the kind comes first and the title after. A title of `Out of date, opened 9` is the same.
- [A] A memory titled with the words of SN-3, HC-15 or UN-16 shows them only as a title in its row.
- Runs: [A]. Every PR.

**T-M5-91 An id is a link only in its closed form**
- Verifies: ES9.
- [A] Where an id stands beside a stand-in (the divider's TL-3, PG6's PG-9): `9c3t6fyz`, and a lowercase UUID for a project, are links, in monospace. For a memory, `root`, `9C3T6FYZ`, `9c3t6fy`, `9c3t6fyzz`, `9c3t6fyi` (a letter outside the alphabet), `../../x` and HS are not: the words show, the id is escaped, and a click sends nothing. The same for a project id that isn't a UUID.
- Runs: [A]. M5a, M5c.

**T-M5-92 Escaping, by generator**
- Verifies: ES1, ES2, ES5, MX2, MX3.
- [P] 500 strings from ASCII, Markdown and HTML punctuation, CR, LF, TAB, NUL, U+200B, U+202E, U+2066, U+00A0, U+00AD, U+FEFF, U+2028, the tag block, a lone surrogate and an astral letter. As a title: the row's text is ESC1. As a body, in whichever view opens: no `a`, no `img`, no raw character that P2.6 P2 marks, and every letter of the body is there, in order.
- Runs: [P]. M5a.

## Keyboard and screen readers (KB)

**T-M5-93 The tree by keyboard**
- Verifies: KB1, M5-A3.
- [A] One row is in the Tab order. With focus on H1, closed: Right opens it and keeps focus; Right again goes to A2; Down to A3; Left to H1; Left closes it; End goes to U1; Home to H1. Up on the first row and Down on the last move nothing. Down skips rows in closed branches.
- [A] Enter opens the row's page.
- [A] Right on a row with nothing under it, and on a TR-7 row, opens nothing.
- [A] Tab leaves the tree. Coming back lands on the same row.
- Runs: [A]. M5a.

**T-M5-94 What a screen reader gets**
- Verifies: KB1, ES9, M5-A3.
- [A] Roles `tree`, `treeitem`, `group`. `aria-expanded` is true or false as drawn, on rows that can open. `aria-level` is 1, 2 and 3 for H1, A2 and A3 under it. No other focusable element is inside a row.
- [A] U1's name on p1's page: its marks, then its title, then its counts (M5c).
- Runs: [A]. M5a, counts M5c.

**T-M5-95 Focus on a page**
- Verifies: KB2, LD4.
- [A] Opening each page puts focus on its heading. A re-read moves it only when the focused element is gone, and then to the heading.
- [A] The connection drops with focus on Accept, on Undo, or on Check again, pressed or not: the button is off, and focus is on the heading. Focus on a row or in the filter box stays, through the drop and the reconnect.
- [A] Closing a dialog whose opener is gone, with no composer on the page, puts focus on the memory page's heading, never on `body`.
- Runs: [A]. M5a.

**T-M5-96 Dialogs**
- Verifies: KB3, LN6.
- [A] For the undo, start fresh and delete dialogs: focus starts on Cancel, the first button; Escape closes and returns focus; Enter presses only the focused button; Enter with focus on the dialog itself does nothing.
- [A] The picker is the exception: focus starts in its filter, which comes first, and Cancel comes last. Enter in the filter, with one match and with many, picks nothing and closes nothing. Escape is T-M5-97.
- Runs: [A]. M5a, the delete dialog and the picker M5b.

**T-M5-97 Escape goes back**
- Verifies: KB4, KB2, PG3, TR4, FM6, MX6, LN6, M5-A2b.
- [A] From a list, A1's page, an older version, the deleted list and every form, with focus on the heading and again on a button: Escape does what a press of Back does there. The same page shows, and focus lands where Back puts it.
- [A] With one of these, Escape does only this, and the page stays:

  | Where | What it does |
  | --- | --- |
  | the undo, start fresh and delete dialogs; the picker with an empty filter; the menu on A1's page | closes it |
  | the picker's filter with text | clears the text; the picker stays, and the next press closes it |
  | the picker, with text in its filter and focus on Cancel | closes it |
  | a radio button of the delete dialog | closes the dialog |
  | the list's filter with text | clears the text |
  | the list's filter, empty | nothing |
  | every text box of every form, empty or not | nothing; the text and the focus stay |

- [A] On every radio button and checkbox of every form it goes back, and the form keeps its draft.
- [A] After a dialog or the menu has closed, the next press goes back.
- [A] A form left this way with something typed keeps its draft: TR-15 shows, and opening the form again shows every typed value.
- [A] No Escape on a Memory page sends a write or a `chat.cancel`.
- Runs: [A]. M5a, M5b.

**T-M5-98 Announced politely**
- Verifies: KB5, M5-A7.
- [A] POLITE, once each: TR-9 when a list has loaded, with 3 on the user page and 4 on p1's, whose 3 user memories aren't counted, while the filter's count includes them; on any other page, its heading (SQ13); FM-13; TR-13b or TR-13's sentence after a pressed check of code references; the end of a card check; a change to held, to unavailable, and back to ok. Nothing for the two git reasons, and nothing for a status that changes nothing.
- Runs: [A]. M5a, M5b.

**T-M5-99 Announced at once**
- Verifies: KB5, PB1.
- [A] Each error line the page shows is in ASSERT, escaped, but FM-13b and FM-22, which are in neither region (T-M5-200, 201). A refused Save with 4 problems says their count, not four texts, and focus goes to the first problem.
- [A] The card's own check ending with 2 problems leaves focus alone; POLITE is empty for it, ASSERT has `2 problems`, and `1 problem` for one. After a press of "Check this change again" focus goes to the first.
- Runs: [A]. M5a, M5b.

**T-M5-100 Words, labels and groups**
- Verifies: KB6, FM5.
- [A] Every badge, mark, state line and diff sign has text. Every input has a visible label. Its count and its error are in its `aria-describedby`, and `aria-invalid` is true only while it has an error. The delete choice and Where are radio buttons, and the group entries checkboxes, each set in a named group.
- Runs: [A]. Every PR.

**T-M5-101 The app's shortcuts**
- Verifies: KB7, FM6.
- [A] From a form with a draft: Ctrl+N, Ctrl+Shift+N and Ctrl+J each do what they do today and leave the page. Coming back shows the draft.
- [A] With a permission card waiting in c2, `y`, `a` and `n` on a Memory page answer nothing.
- Runs: [A]. M5b.

**T-M5-102 Narrow windows and large text**
- Verifies: KB8, HC4.
- [B] At 720x480 and at SMALL: every page scrolls down only. A 300-character path, an 80-letter word and a title of 80 characters wrap.
- [B] An as-written block with a line of 400 characters, with spaces and without, wraps: no box of its own scrolls sideways, every character is on screen by scrolling down only, and the block holds no element but the body's text. A diff on the card with the same line wraps and has no box that scrolls.
- [B] Formatted, a code block with a line of 400 characters and a table of 12 columns: each scrolls sideways in its own box and the page doesn't; the box can be reached by Tab and scrolled by the arrow keys. Switched to As written, the same body wraps and nothing scrolls sideways.
- [B] The sidebar, closed at this width, opens with one press, and MEM and MEMP are in it.
- Runs: [B]. Every PR.

## Adding and editing (FM)

**T-M5-103 Add a memory, in both scopes**
- Verifies: FM1, FM2, M5-A9.
- [A] From p1's list: FM-1#1, FM-2's fields, Where with "This project" chosen, Under at "Top level", Kind at Convention, Pinned off, with FM-3 and FM-4 as help, FM-5's two choices and FM-11's buttons. Filled in and saved, it sends exactly `memory.create { base: C1, scope: p1, parent: "root", draft: { title, kind: "projectConvention", summary, openWhen, links: [], codeRefs: [], pinned: false, body } }`.
- [A] From the user page: "All projects", shown as fixed, Kind at Preference, no code references field. It sends the user scope and `userPreference`.
- [A] All four kinds are offered in both, each with its FM-6 line, and each is sent by its wire name.
- [A] The links aren't on the form, and the form says nothing about them. The order of the fields is T-M5-179.
- Runs: [A]. M5b.

**T-M5-104 Changing Where**
- Verifies: FM2, M5-A9.
- [A] On p1's form add one reference and pick H1 under Under. Choose "All projects": Under is "Top level" again, the references are gone from the form, and FM-23 shows word for word.
- [A] Save now sends the user scope with `codeRefs: []`.
- [A] Back to "This project" instead: the reference is there as it was, FM-23 is gone, and Save sends it. The picker under Under follows the scope each time.
- [A] A kind the user hasn't picked follows Where: Convention, then Preference, then Convention again. One he picked stays, even if he picked the default (SQ20).
- Runs: [A]. M5b.

**T-M5-105 Add a memory under this**
- Verifies: FM2, FM6, ND10.
- [A] From H1's page: Under is H1, and Save sends `parent: "0d4vh8tr"`. From U1's page: the user scope.
- [A] With an Add draft already open for the scope, whose Under is A1: the button on H1's page opens that draft, Under still A1, every typed value kept.
- Runs: [A]. M5b.

**T-M5-106 After Add**
- Verifies: FM2, FM8, KB5.
- [A] The answer `{ commit: C2, id }`: the new memory's page opens, read from the daemon at C2, FM-13 is announced, and the Add draft is gone.
- [A] A title the daemon cleaned shows as stored, not as typed.
- [A] Where Back goes from the new page is T-M5-193.
- [A] The user left the page while it was saving: FM-13 is announced and the page in view doesn't change (SQ21).
- Runs: [A]. M5b.

**T-M5-107 Edit sends every value, with the links untouched**
- Verifies: FM1, FM3, ND10, M5-A9.
- [A] Change A1's summary only: one `memory.edit { base: C1, scope, id, draft }`, with the new summary and every other value exactly as `memory.node` gave it: `kind`, both links in order, both code references, `pinned`, `body` to the byte.
- [A] Kind and Where are text, with no control.
- [A] The buttons of A1's page are T-M5-178.
- [A] After the save A1's page is read again and shows the stored text.
- Runs: [A]. M5b.

**T-M5-108 Add a reference**
- Verifies: FM4, M5-A9.
- [A] FM-8#1 sends one `memory.head { projectId }`. `{ branch: "main", commit }` fills both in, as text with FM-9. The user types the path and the name. Save sends the four fields; an empty name leaves `symbol` out, and no `branch` in the answer leaves `branch` out.
- [A] `noHead` with any cause: FM-10#1, and branch and commit can be typed. With an answer they can't be. FM-9 isn't shown.
- [A] `noCommits`: FM-10#2, no reference can be added, and FM-9 isn't shown.
- [A] 9 references: one more can be added. At 10 the button is off, with FM-20. Removing one turns it on.
- [A] Remove takes out that one and no other, also between two with the same path.
- [A] A late `head` answer after the form was left changes no other form.
- [A] One reference filled in by svapna and one typed after `noHead`: FM-9 stands with the first only.
- Runs: [A]. M5b.

**T-M5-109 Counts and limits**
- Verifies: FM5, KB6, M5-A9.
- [A] At the limit and one past it, the count reads FM-7's form, and past it FM-7#3:

  | Field | At | Past | Counted in |
  | --- | --- | --- | --- |
  | title | 80 | 81 | characters |
  | summary | 200 | 201 | characters |
  | when to open it | 160 | 161 | characters |
  | text | 3,000 | 3,001 | bytes |
  | reference path, name, branch | 300, 100, 250 | one more | characters |

- [A] An astral letter counts as 1 character and 4 bytes; `é` as 1 and 2; `e` with a combining accent as 2 and 3.
- [A] Past a limit Save is still on. The daemon's `tooLong` then shows PB-2 at the field.
- Runs: [A]. M5b.

**T-M5-110 When Save is off**
- Verifies: FM5, LD8, M5-A9.
- [A] Title, summary or hint empty, or only white space (U+00A0 and U+3000 too): off. An empty text doesn't turn it off. The line that says why is T-M5-198 to 200.
- [A] Edit with nothing changed: off. One character typed: on. Typed back: off. A changed pin or reference alone: on.
- [A] Restore with nothing typed: on. Restore of a deleted memory with no parent chosen: off; once one is chosen: on.
- [A] Enter in a one-line field with Save off sends nothing.
- Runs: [A]. M5b.

**T-M5-111 64 KiB**
- Verifies: FM5, PB5, FM2, DR5.
- [A] An Add form, which has no links, with 65,536 bytes in its title, summary, hint, text and code references together: Save is on. At 65,537: off, with FM-21. A text of three-byte letters is counted in bytes.
- [A] An Edit of A1, whose two links and two code references are stored: the same limit, with both link ids and every string of the references counted. One more letter in the text turns Save off. A restore counts its preview's links the same way.
- [A] An Add form in p1 that is over the limit only with its code references: "All projects" hides them, and Save is on. "This project" again: off.
- [A] The daemon's `tooLarge`: FM-21, with the text kept.
- Runs: [A]. M5b.

**T-M5-112 Drafts stay**
- Verifies: FM6, MX6, M5-A12.
- [A] Type in A1's form, then open c2, p2's page and back: the draft is whole, and A1's page and its row show TR-15.
- [A] Drafts of A1's Edit, A1's links, A1's Move, A2's Edit, an Add in p1 and an Add in the user scope live side by side and never mix. U1 edited from p1's page and from the user page is one draft (SQ19).
- [A] An Add draft opened on p1's page with Where at "All projects" is p1's: TR-15 shows beside Add a memory there and not on the user page, whose Add opens an empty form.
- [A] "Discard changes" drops one at once, with no question, and TR-15 goes. Where it lands is T-M5-180.
- [A] Deleting A1 in this window drops its drafts and no other. Deleting H1 with "Delete them too" drops A2's draft as well; with "Keep them" that draft stays.
- Runs: [A]. M5b.

**T-M5-113 Another memory changed: the draft carries on**
- Verifies: FM7, M5-A11.
- [A] A1's draft open at C1; STAT(OK(C2)); `node` gives the same values: the typed text stays, no line shows, and Save sends `base: C2`.
- [A] Save answered `staleBase { commit: C2 }`, A1 unchanged: FM-14#1, nothing sent again. The next press sends `base: C2`.
- [A] Only `updated` differs in the new answer: A1 counts as unchanged.
- [A] The same after a change in another project.
- Runs: [A]. M5b.

**T-M5-114 This memory changed**
- Verifies: FM7, M5-A11.
- [A] The draft changed the summary; elsewhere the title and the summary were changed (C2). FM-15 shows, with FM-19 and the stored value under both fields, escaped, and Save is off. A hint that only the user changed has no FM-19 under it. A field both sides changed to the same value has one, since stored differs from the start (SQ12).
- [A] "Reload": every field is the stored one, the draft is at C2, the lines go, and Save is off (nothing changed). The place of the two buttons, the line beside Save and the focus are T-M5-181.
- [A] "Keep my text": every field as it was in the form, Save on. It sends `base: C2` and the form's title and summary.
- [A] A change to the pin or to a code reference elsewhere counts as a change. STAT(OK(C3)) while FM-15 shows: the saved values follow C3, and neither button was pressed for the user.
- [A] All of it from `staleBase` and from `memory.status`.
- [A] Pinned changed elsewhere: FM-19 under it reads `Saved now: Pinned` or `Saved now: Not pinned`.
- Runs: [A]. M5b.

**T-M5-115 Another window's links survive**
- Verifies: FM7, FM1, M5-A11.
- [A] A1's draft at C1. At C2 W2X has added an `open` link from A1 to A3 and removed the one to UH; the text is the same. The draft takes C2 quietly, and Save sends the links of C2.
- [A] At C2 the text changed too: the form says nothing about links. After "Keep my text", and in another run after "Reload", Save sends C2's links.
- Runs: [A]. M5b.

**T-M5-116 This memory was deleted elsewhere**
- Verifies: FM7, PB5, MX6, M5-A11.
- [A] `node` answers `deletedMemory` after a status, or `memory.edit` answers it: FM-16, Save off, and every typed value still in its box, selectable. After leaving, the draft is in TR-16's list and opens again with FM-16 and the text (SQ10).
- Runs: [A]. M5b.

**T-M5-117 The chosen parent is gone**
- Verifies: FM7, PB5, M5-A11.
- [A] Add with Under at H1; at C2 H1 is gone: Under is "Top level", FM-17 shows, the rest is kept, and Save sends `parent: "root"` with `base: C2`.
- [A] `badParent` from the daemon: PB-82 at Under.
- Runs: [A]. M5b.

**T-M5-118 While saving**
- Verifies: FM8, LD8, KB5, MX6.
- [A] With `memory.edit` held: the fields are locked, the button reads FM-12, a double click sent one request, and LD-10 shows on every Memory page, with its writing buttons off.
- [A] Leave for c2. The answer comes: FM-13 is announced, the draft is gone, and c2 stays open. With `checkFailed` instead: the error is announced, and the draft holds the text and the problems when the form is opened again. Until then FM-13b names it on every memory page (T-M5-201).
- [A] There is no limit in the window on how long a save takes: after 10 minutes of fake time it still waits.
- Runs: [A]. M5b.

**T-M5-119 The window's own save isn't a change elsewhere**
- Verifies: FM8, FM7, M5-A11.
- [A] With the save in flight, STAT(OK(C2)) arrives before the answer `{ commit: C2 }`: no FM-14, FM-15 or re-read until the answer, and none after it but the saved memory's own re-read.
- [A] STAT(OK(C3)) arrives in flight, the answer says C2: after the answer the page reads C3.
- [A] STAT(HELD) arrives in flight and the answer is `held { status }`: SN-3 shows after the answer, with the draft kept.
- [A] What other open drafts do is T-M5-165.
- Runs: [A]. M5b.

**T-M5-120 The answer to a save is lost**
- Verifies: FM9, MX1, MX6, M5-A11.
- [A] Drop the connection with `memory.edit` in flight. After the reconnect `node` is read, and:
  - it has the values the draft started from: the draft stays, Save is on, FM-18b is beside it and in ASSERT once, no FM-18, and nothing is claimed as saved. The next press of Save removes FM-18b and sends one `memory.edit`. Discard changes removes it too;
  - the save lands after that reading. While FM-18b is on the form, a later reading equals the draft: it counts as saved, FM-13 is said once, no FM-15 shows, and the draft is gone. The same when Save was pressed again and the answer is `staleBase`: the reading that follows it equals the draft, and that press sent the only second request. A later reading that equals neither shows what FM7 or FM9 says, with FM-19 under the field that differs, and Save is off. A change to another memory leaves FM-18b where it is;
  - it equals the draft: it counts as saved, and the draft is gone;
  - neither: FM-18, FM-19 under each field where stored differs from the draft and under no other, Reload and Keep my text. Each works as in T-M5-114. FM-18's first sentence is beside Save, which is off.
- [A] What "equals" allows, and no more (SQ1). A typed text `abc` stored as `abc\n`, `abc\n\n\n` as `abc\n`, and `a\r\nb` as `a\nb\n`: saved. A tab stored as 4 spaces, a soft hyphen that is gone, a trailing space that is gone, or a line break that is gone inside the text: FM-18. A title never gets the allowance.
- [A] The draft started from `abc\n` and the user only added line breaks at its end: whichever way it counts, no typed word is lost and nothing is sent.
- [A] No second `memory.edit` goes out without a press in any of them.
- [A] The same when the form was left before the connection dropped: after the reconnect a saved draft is gone and FM-13 is said, and one that wasn't saved stays, with FM-18b in ASSERT once and FM-13b on the memory pages (T-M5-203). A press answered `busy` shows PB-81 and doesn't bring FM-18b back.
- [A] Dropped during create, restore, relink, group, pin or delete: FM-18, the draft kept where there is one, a Restore sent with nothing changed included, and nothing sent again. For create, group and restore the whole of FM-18 is beside Save, which is on; it is still there after the form is scrolled, and after a press answered `staleBase`, beside FM-14. A second press sends one request and no more by itself. The same line stands beside Save for Change links, Move and Arrange.
- [A] FM-18 beside Save goes when the draft is saved or discarded, and when the form is opened afresh.
- Runs: [A]. M5b.

**T-M5-198 Which box is blank**
- Verifies: FM5 ("Why Save is off while a box is blank"), FM-22, KB6.
- [A] An Add form in p1 with a text typed, and an Edit of A1, each with these boxes blank and the others filled:

  | Blank | The whole line |
  | --- | --- |
  | title | Save needs a title. |
  | summary | Save needs a summary. |
  | when to open it | Save needs when to open it. |
  | title, summary | Save needs a title and a summary. |
  | title, when to open it | Save needs a title and when to open it. |
  | summary, when to open it | Save needs a summary and when to open it. |
  | all three | Save needs a title, a summary and when to open it. |

- [A] A Restore form, of a deleted memory and of an older version: the same seven with "Restore needs". Group under a new heading: the same seven with "Save needs".
- [A] The order is the form's, whichever box was emptied first. A box that is filled leaves the line in the same render, and the last one takes the line with it.
- [A] Blank is what turns Save off: spaces, a tab, U+00A0 and U+3000 alone are blank. An empty text, and a title over its limit, aren't named.
- [A] "a title", "a summary" and "when to open it" are each a link with exactly that name; "Save needs", "and", the comma and the full stop are not in one. By a click and by Enter each puts focus in its own box and asks for it to be scrolled into view. Nothing is sent, no value changes, and Back still goes where it did.
- [A] The line is in Save's `aria-describedby`, and it goes from there with the line.
- Runs: [A]. The PR for issue 302.

**T-M5-199 From the first change, and as long as the draft lives**
- Verifies: FM5, FM6.
- [A] A form just opened shows no FM-22, though Save is off: Add, Add a memory under this, and Group. After a Tab through every field without a change, still none.
- [A] The first change is to any field, one run each: a letter in Title, Summary, When to open it and Text; Where; Under; Kind; Pinned; Add a reference; in Group a tick. After it FM-22 names every blank box. A change to a box that is filled, on an Edit, brings no line.
- [A] The change is taken back: a letter typed in Text and removed, the only box touched; the pin turned on and off; the title typed and cleared. FM-22 stays, with all three.
- [A] The form is left by Back, by Escape, by opening c2 and by a shortcut, then opened again from the list, and from TR-16 where it is there: FM-22 is there at once, before any key.
- [A] The typed letter is removed and then the form is left, by each of the four ways: the draft ends (SQ58). The list names no draft, the form opens as a new one with no FM-22, and the next first change brings it.
- [A] A draft opened again through "Add a memory under this" (T-M5-105) shows it too.
- [A] Discard changes, then the form again: no line until a new first change. The same after a save: the next Add form has none.
- [A] An Edit of a memory whose stored hint is blank: no line on opening; after a letter in Title, the line names when to open it.
- [A] A Restore whose preview has a blank summary, opened and not touched: none, though Restore is off.
- [A] Drafts don't share it: with it on p1's Add form, a new Add form of the user scope has none.
- Runs: [A]. The PR for issue 302.

**T-M5-200 Where FM-22 stands, and when it doesn't**
- Verifies: FM5, FM7, FM8, FM9, LD8, KB5.
- [A] It stands beside Save, under any other line there. An Edit of A1 with its title cleared, and in turn FM-15's line, FM-18's first sentence and FM-18b; an Add with FM-18's whole line; a restore with DR-15; a refusal (PB-80, PB-81): the other line first, then FM-22, both whole.
- [A] Under HELD, UNAV(`ioFailed`), a dropped connection, and a write of another form in flight: Save's `aria-describedby` names LD8's line first and FM-22 second, and both elements are on the page. When memory is `ok` again only FM-22 is left there. The same under HELD with FM-15's line between the two.
- [A] It isn't there: while this form's own save is in flight (SQ53); over 64 KiB with a blank title, where FM-21 stands alone, and it comes back when the text is short enough; after FM-16, whichever boxes are blank.
- [A] After "Reload" (FM-15) no box is blank and it is gone. After "Keep my text" with a blank title it stays.
- [A] A restore of a deleted memory with no parent chosen and a blank title: it names the title only. The title filled in: no line, and Restore stays off. Group with a filled title, summary and hint and nothing ticked: no line.
- [A] Change links, Move and Arrange never show it.
- [A] Not once in any of these, or in T-M5-198 and 199, is a word of it in POLITE or ASSERT, and focus moves only by a press of one of its links.
- [A] Enter in a one-line field with the line showing sends nothing and moves nothing.
- Runs: [A]. The PR for issue 302.

**T-M5-201 A save that failed after its form was left**
- Verifies: FM8 (FM-13b), ES9, KB2, KB5, MX1.
- [A] Save A1's Edit with a changed title, go to p1's list, then the answer is `checkFailed`. FM-13b reads `Not saved: Edit "Use pnpm, never npm"`: the stored title, not the typed one, in quotation marks and drawn as a title.
- [A] Only the form's heading is the link, and its accessible name starts with "Not saved:" and holds the heading. A press opens the form with every value and its problems. Nothing is sent but reads.
- [A] It is on each of these: p1's list, p2's list, the user page, A2's page and A1's own page, an older version, the deleted list, A2's Edit form, A1's Change links form, the user page under HELD with the card, and both kinds of page under UNAV(`ioFailed`). It is once on each, after Back and before the heading, inside what scrolls, and so before the card, SN-3, SN-4, UN's text or the list (SQ54). It isn't on A1's Edit form, on c2, or on a settings page.
- [A] While another write runs, LD-10 comes first and FM-13b under it.
- [A] The heading of each form: `Add a memory`; `Restore "<title>"`; `Links of "<title>"`; `Move "<title>"`; `The top level`; `Group under a new heading`.
- [A] A stored title with U+202E, a line break and `<b>`: shown escaped, in the link's name as plain text too.
- [A] The reason was announced once, when the answer came. Opening each page after that says "Not saved" in neither region, and says the reason no second time. Focus is where the page puts it, never on this line.
- [A] W2X shows none. A fresh `AppStore` shows none.
- Runs: [A]. The PR for issue 302.

**T-M5-202 One line for each draft, and when it goes**
- Verifies: FM8 (FM-13b), FM6.
- [A] Drafts of A2, then of A1, are made in that order. A1's save fails, then A2's: two lines, A1's first. A1 opened by its line: only A2's is left. A1's save fails again: A2's, then A1's.
- [A] One draft never has two lines, however often its save fails.
- [A] It goes when the form is opened, one run each: by its link, by TR-16, by Edit on A1's page. After Back it isn't there.
- [A] It goes when the draft is saved without the form being opened: FM-18b stood after a lost answer, and a later reading equals the draft. It goes in the same render as TR-15, and FM-13 is said once.
- [A] It goes when the draft is dropped: A1's page, Delete, while A1's line and A2's show. A1's line goes and A2's stays (SQ55). Discard changes on the form, and then the list: none.
- [A] It goes when the user leaves Memory: from a list with two lines to c2, to a settings page, to the new-chat view and by Ctrl+N, one run each. Memory opened again shows none, and the drafts are still there, marked TR-15.
- [A] It stays from one memory page to another, through a Back, a press of MEM or MEMP, a scroll to the end of the page and then a move to another memory page, a new status, HELD and a dropped connection.
- [A] It fails while c2 is open, and the user goes from c2 to a settings page and back to c2: it wasn't on screen yet, so the next memory page still shows it. From that page to c2: gone.
- Runs: [A]. The PR for issue 302.

**T-M5-203 Which failures get the line**
- Verifies: FM8 (FM-13b), FM9.
- [A] Each of these answers to A1's Edit, once with p1's list open and once with c2 open and then p1's list: `checkFailed`, `held`, `unavailable`, `staleBase` with A1 unchanged and with A1 changed, `deletedMemory`, `tooLarge`, `secretsUnavailable`, `busy`, `notReady`, a reason the app doesn't know, -32602 and -32603. Each gives the line, and its form shows the reason as it does today.
- [A] The same for one refused save each of Add, Restore, Change links, Move, Arrange and Group.
- [A] Success gives none, nor does a refused Pin or Delete, which have no draft.
- [A] The answer comes while the form is open: none, and none after the user then leaves. The same for an Add refused with `rootTooLarge` whose Group form is then opened by its button.
- [A] The form is left while saving and is open again before the answer: none.
- [A] The connection drops with A1's Edit in flight, after its form was left. After the reconnect the reading:
  - equals the start: the line, and FM-18b on the form;
  - equals the draft: none, and the draft is gone;
  - neither: none, though FM-18 is on the form.
- [A] The same with the form opened again before that reading: none in all three.
- [A] A create, restore, relink or group lost the same way: none, since the app can't tell. TR-15 or TR-16 still names the draft.
- [A] While the connection is down and nothing has been read yet: none.
- [A] FM-18b's line is there, the form is opened, Save is pressed, the form is left and the answer is `busy`: the line again.
- Runs: [A]. The PR for issue 302.

**T-M5-204 The three on a real screen**
- Verifies: UN1, FM5, FM8, KB8, LO1, LO2, LO7. Browser rows 150 and 173 to 177 of `ui-shots.mjs`.
- [B] At SIZES, in light and in dark:
  - UN's page for each of the three words with a path of 1,024 bytes with no space in it, once with the copy button and once cut: the path wraps in its block, nothing scrolls sideways, the copy button is whole, and Check again is in view before scrolling.
  - A Restore form with all three boxes blank, under DR-15's line, the longer of the two it can have: FM-22 wraps, Save and Discard changes are whole, and T-M5-186's 180 px are left for the content at the sizes where they are today.
  - Two FM-13b lines with titles of 80 characters, one a single word, on p1's list, on the card under HELD and on another form, with LD-10 above them in one run: each on its own line, wrapped, none over another part.
- [B] A path with four spaces in a row shows four.
- [B] At 1000x599 and SMALL, scrolled to the end of p1's list and of a form: FM-13b goes with the heading and only Back stays. At 1000x600 all three stay.
- [B] FM-13b's left edge is Back's and the content's, within 1 px. Its colour is the page's ordinary text colour, not that of an error or of muted text.
- [B] At SMALL, scrolled to the end of a long form, each link in FM-22 puts its box in view, not behind the header or the bottom bar, with the cursor in it.
- [R] The new strings are listed by id in the PR, with screenshots of each state.
- Runs: [B] + [R]. The PR for issue 302.

**T-M5-121 Pasted tabs and soft hyphens**
- Verifies: FM5, FM3.
- [A] A text with a tab and a U+00AD is sent as typed: the window changes nothing. The page then shows the stored text, with no message about it.
- Runs: [A]. M5b.

**T-M5-122 Memory stops working under an open form**
- Verifies: LD7, LD8, SN3, MX6, M5-A12.
- [A] HELD, UNAV(`ioFailed`) and a dropped connection, each with an Add, an Edit, a Restore, a links, a Move and a Group form open: the form stays with every value, SN-3, SN-4 or the banner above it, and Save INERT. The user can go on typing. Back to OK(C1): Save is on, with the text as typed.
- Runs: [A]. M5b.

## When memory refuses (PB)

**T-M5-123 Words for every code**
- Verifies: PB2, PB1, M5-A10.
- [A] Each code of M2 and each parse error of M1 in a `checkFailed`, on an Edit form, gives its appendix line, with `<where>`, `<limit>` and `<actual>` filled in:

  | Code | Line |
  | --- | --- |
  | `empty`, `tooLong`, `tooMany` | PB-1, PB-2, PB-3 |
  | `badCharacter` with `codePoint` 8206 | PB-4, with the mark `<U+200E>` |
  | `duplicateTitle` with a title; with a path only | PB-5#1; PB-5#2 |
  | `rootTooLarge`, `openOutputTooLarge` | PB-6, PB-7 |
  | `orphan` with a title; with a path only | PB-8#1; PB-8#2 |
  | `rootMissing`, `rootRemoved` | PB-9 |
  | `linkTargetMissing`, `linkToTombstone`, `linkToBench` | PB-10 |
  | `linkToOtherProject`, `userLinksToProject` | PB-11, PB-12 |
  | `linkToRoot`, `selfLink`, `duplicateLink`, `rootLinkKind` | PB-13 |
  | `codeRefNotFound`: `CommitMissing`, `PathMissing`, `SymbolMissing`, `SymbolOnFolder`, unchecked with each cause | PB-20, PB-21, PB-22, PB-23, PB-24 |
  | `badRefPath`, `secretRefPath` | PB-25, PB-26 |
  | `badRefCommit`; `badRefBranch` | PB-27#1; PB-27#2 |
  | `duplicateRef`; `codeRefOnUserNode` | PB-28#1; PB-28#2 |
  | `secret` | PB-30 (T-M5-127) |
  | `duplicateId`, `idVanished`, `idMoved`, `tombstoneMismatch`, `tombstoneChanged` | PB-40 |
  | `wrongScope`, `foreignEvidence`, `evidenceMissing`, `userScopeNeedsUser`, `reservedField` | PB-41 |
  | `notCanonical`, `invalidPath`, `tooLarge`, `unreadable`, `newerFormat` | PB-42 |
  | `moreProblems` | PB-60 |
  | `brandNewCode` | PB-59 |

- [A] `<where>` is "This memory", "The top level", a title in quotation marks, or a path, as the problem says.
- [S] The list of codes in the test equals the generated union of problem codes, so a code added later fails here until it has words.
- Runs: [A] + [S]. M5b. The card and UN-10 use the same table in M5a.

**T-M5-124 Where a problem shows**
- Verifies: PB1, KB6, MX6, M5-A10.
- [A] A refused Edit of A1 with `tooLong` on `title`, `badRefPath` on reference 1, `openOutputTooLarge` about H1, `rootTooLarge` about p1's root and one about U1: the first is at Title, the second at the second reference (`index` counts from 0), the rest in one box at the top of the form, above every field, under PB-61. H1 and U1 are named by title with a link that opens them in their own scope. The root reads "The top level".
- [A] A problem about another memory with no title shows its path.
- [A] Where the page scrolls and focuses is T-M5-182.
- [A] `more: 4`: PB-60 with 4. The draft is whole, Save is on, and the next press sends again.
- [A] Opening H1 through the link and coming back shows the draft and its problems.
- [A] A new attempt clears the old problems. One that the new answer doesn't repeat is gone.
- Runs: [A]. M5b.

**T-M5-125 Remove this reference**
- Verifies: PB3, FM4, M5-A10.
- [A] `codeRefNotFound` at index 1: PB-29 beside it. A press takes out that reference and nothing else, sends nothing, and puts focus somewhere on the form. Save then sends the draft without it and succeeds.
- [A] It shows for each refused reference, also with `unchecked`. With two refused, removing the first leaves the second's problem on the right one.
- Runs: [A]. M5b.

**T-M5-126 A full top level, and a repeated title**
- Verifies: PB3, LN4, FM7, M5-A10.
- [A] Add in p1 refused with `rootTooLarge` for p1's root: "Group under a new heading", in the box at the top of the form, opens Group for that root. After it saves at C2, and after Back with nothing saved, the Add draft is back with every value, and its next Save sends the commit of then.
- [A] Leaving Group by Escape does the same as Back.
- [A] `openOutputTooLarge` about H1 opens Group for H1. One about the user root opens it in the user scope.
- [A] `duplicateTitle` with A1's id and the new memory's own: the link opens A1. The id the window doesn't know makes no link.
- [A] `tooLong` and `secret` offer none of these.
- Runs: [A]. M5b.

**T-M5-127 Secrets**
- Verifies: PB4, MX2.
- [A] `secret` with `name: "GITHUB_TOKEN"`, `"private key"` and `"svapna key"` gives PB-30's three forms, at the field. The name only is shown; the problem's other fields add nothing.
- [A] A hostile `name` shows escaped.
- [A] `secretsUnavailable` on a save: PB-88, with the text kept.
- Runs: [A]. M5b.

**T-M5-128 Words for every refusal**
- Verifies: PB5, M5-A10.
- [A] For each method that can give it, each reason of M4 ER2 does what PB5's table says:

  | Reason | On a write | Elsewhere |
  | --- | --- | --- |
  | `held`, `unavailable` | takes its `status`; SN-3 or SN-4, the draft kept | the same |
  | `notReady`, `busy` | PB-81 | LD-3 |
  | `shuttingDown` | today's line | the same |
  | `staleBase` | T-M5-113 to 117, 138, 146, 150 | |
  | `unknownMemory`, `deletedMemory`, `unknownVersion` | FM-16 | LD-6 (T-M5-20) |
  | `badEntries`; `badParent`; `badBody` | PB-83 and the list read again; PB-82 at Under; PB-84 at the text | |
  | `wouldOrphan` | T-M5-146 | |
  | `tooManyChanges`; `tooLarge` | PB-85; FM-21 | |
  | `unknownProject` | LD-9, the draft kept | LD-9 |
  | `noHead`, `noCommits` | | T-M5-108 |
  | `checkFailed`, `secretsUnavailable` | T-M5-123, 127 | T-M5-58, 61 |
  | `staleView`, `unknownPath` | | T-M5-35, 55 |
  | `staleChange`, `notHeld`, `noLast`, `notAllowed`, `outsideUnreadable`, `outsideNewer` | | T-M5-58, 63, 75 |
  | `cancelled` | | nothing shown or announced |
  | `neverHeardOf`, -32603, a plain -32602 | PB-80 | PB-80 |

- [A] The error's `message` field, set to `LEAK`, is never shown.
- [A] After every one of them the typed text is there and nothing is sent again.
- Runs: [A]. M5b; the reads M5a.

**T-M5-129 No raw name anywhere**
- Verifies: PB2, PB5, UN1, MX7, M5-A10.
- [A] Across T-M5-42, 44, 58, 69, 123 and 128, the window's text and live regions hold none of the wire's code, reason, cause, kind, action, actor or check names that aren't also plain words of the appendix.
- Runs: [A]. Every PR.

## Links, moving and grouping (LN)

**T-M5-130 Change links**
- Verifies: LN1, ND10, M5-A13.
- [A] With LN-2's buttons, H1's form is headed LN-1#1 and lists A2, A3 under "Leads to", and an empty "May conflict with". Move down on A2, add A1, Save: one `memory.relink { base: C1, changes: [{ scope: p1, id: H1, links: [A3, A2, A1 as open] }] }`.
- [A] A1's form: removing the conflict with A2 sends the `open` link only. Adding one sends it with `rel: "conflicts"`.
- [A] Move up on the first and Move down on the last do nothing. After a move, focus stays on the moved entry's button.
- [A] One memory may be in both parts: both links are sent.
- Runs: [A]. M5b.

**T-M5-131 Arrange the top level**
- Verifies: LN1, M5-A13.
- [A] Headed LN-1#2, p1's form lists H1, A1 and U1, with no conflicts part. Save sends `id: "root"` and the whole list in its new order. On the user page it is the user scope's root.
- Runs: [A]. M5b.

**T-M5-132 Too many links**
- Verifies: LN1, LN2, PB1.
- [A] "Leads to" with 19 entries: "Add a link" is on. With 20 it is off, with LN-7. "May conflict with": on at 9, off at 10, with LN-7. Each part has its own limit, and Remove turns it on again. The top level's limit is 20. So no list over 30 links is ever sent (SQ3).
- [A] Move with 50 parents that would change: Save is on and sends 50 items. With 51 it is off, with PB-85.
- [A] Move to a parent that has 20 links already: sent, and the daemon's `tooMany` shows PB-3 with that parent's title, with the form kept.
- Runs: [A]. M5b.

**T-M5-133 Move**
- Verifies: LN2, ND10, M5-A13.
- [A] A3's form, LN-3, lists H1 and A2, each with Remove. Remove A2 and add A1: one `memory.relink` with two items, A2's links without A3, and A1's with A3 last as `open` and its other links unchanged, the conflict included. H1 isn't in it.
- [A] A parent removed and added again at the same place is left out.
- [A] A2 leads to A3 and also may conflict with it. Remove A2 from A3's parents: the conflict stays in what is sent.
- [A] A1's only parent is the top level: Remove is off, with LN-4. Once another is added, it is on.
- [A] U1 moved from p1's page: the form shows its parents in the user scope only.
- Runs: [A]. M5b.

**T-M5-134 A refusal names what would be lost**
- Verifies: LN3, PB1, M5-A13.
- [A] Removing H1 from the top level is sent without a warning by the window. `checkFailed` with `orphan` for H1, A2 and A3 shows PB-8 for each by title, with the list kept.
- Runs: [A]. M5b.

**T-M5-135 Group under a new heading**
- Verifies: LN4, ND10, TR7, M5-A13.
- [A] From p1's list: LN-5, and checkboxes for H1, A1 and U1, none ticked. Tick U1, then H1, fill in title, summary and hint: one `memory.group { base: C1, scope: p1, from: "root", title, summary, openWhen, entries }` with exactly those two ids, H1 first: the order they have in the parent, not the order of the ticks. When that order changes somewhere else before Save, the new one is sent.
- [A] From H1's page: A2 and A3, `from: "0d4vh8tr"`. A memory with no `open` links has no such button. `conflicts` links aren't offered.
- [A] 20 ticked is sent. What turns Save off is T-M5-163, and the line that says where the heading goes is T-M5-183.
- Runs: [A]. M5b.

**T-M5-136 The picker**
- Verifies: LN6, TR4, KB3, M5-A13, DR5, ES9.
- [A] For A1's "Add a link": LN-6, with p1's and the user's memories (both graphs), the user's marked TR-2 (T-M5-183), without A1 itself and without UH, which is there already. For "May conflict with", A2 is left out and UH is offered.
- [A] For a user memory's links: user memories only.
- [A] For Under, "List it somewhere else" and a restored memory's parent: "Top level" first, then that scope's memories only. In Move, parents that list it already aren't offered.
- [A] A restore with no parent left: Under reads LN-6, muted, with no quotation marks, and Restore refers to it; after a pick it shows the title. A memory titled `Pick a memory` shows in the title's own style.
- [A] It filters as T-M5-36 does, by keyboard too. Escape with an empty filter closes it and leaves the form as it was. Focus and Enter are T-M5-96, and Escape with text in the filter is T-M5-97.
- [A] Two graphs with different commits are read again (LD3) before anything is offered.
- Runs: [A]. M5b.

**T-M5-137 Link drafts**
- Verifies: LN5, FM6, FM8, FM9.
- [A] Leaving H1's links form, or A3's Move form, and coming back keeps the order and the additions, and TR-15 shows on that memory's row and page. Discard drops them. Drafts of Arrange and Group are T-M5-180.
- [A] Saving locks the form and reads FM-12. A lost answer shows FM-18 and sends nothing again.
- Runs: [A]. M5b.

**T-M5-138 A link list and a moved base**
- Verifies: LN5, FM7, PB5, M5-A11.
- [A] H1's list draft at C1. At C2 only A1's text changed: quiet, or FM-14 after `staleBase`. At C2 H1's stored list changed in order only: FM-15. Reload takes the stored list; Keep my text keeps the user's whole list and sends it with `base: C2`.
- [A] Group with U1 and H1 ticked; at C2 H1 isn't in the top level any more: it is unticked and gone, PB-83 shows, U1 stays ticked, and the typed title stays. `badEntries` does the same after reading the list again.
- Runs: [A]. M5b.

## Pin, delete and restore (DR)

**T-M5-139 Pin and Unpin**
- Verifies: DR1, DR6, ND10, LD8, KB5, PB5.
- [A] On A1: one press, one `memory.pin { base: C1, scope, id, pinned: true }`, no dialog. The page then shows Pinned and the button reads Unpin, which sends `false`. A double click sends one.
- [A] After each, POLITE has FM-13 once and focus is on the button, now named Unpin (or Pin), also while the page is still being read again. A refused press adds nothing to POLITE: its line shows beside the button and is in ASSERT once.
- [A] `staleBase`: the page is read again, FM-14#2 shows, and nothing is sent until the next press, which sends the new commit and the same choice.
- Runs: [A]. M5b.

**T-M5-140 The delete dialog's words**
- Verifies: DR2, KB3, M5-A9.
- [A] Deleting A3: the heading is exactly "Delete this memory?". The text is exactly "svapna stops using it, but its text stays in the memory history on this PC, so you can restore it. If it holds a password or key, change that password or key too." Both are compared as literals, as decided in Q22.
- [A] Between the two stands exactly `"CI runs on Windows"`, the title in quotation marks, in an element of its own, and nothing else. A title of HL is shown escaped there. An 80-character title is whole.
- [A] All three are the same, in the same order, with hanging memories and after "Delete them too" is chosen. Everything else in the dialog comes after them.
- [A] The dialog's accessible name is its heading.
- [A] Focus is on Cancel. Cancel and Escape send nothing.
- Runs: [A]. M5b.

**T-M5-141 What goes with it**
- Verifies: DR2, ES9, M5-A9.
- [A] A press on Delete sends `memory.deletePreview` first and nothing else. With U1's `linkedFrom` of three roots, the dialog lists under DR-3 the user's, p1's and p2's top level, the last two with their projects' names. The buttons are DR-7. `linkedFromMore: 8`: ND-12 with 8. A longer list is T-M5-175.
- [A] With no hanging memories, DR-4 and the choice aren't there. Delete sends one `memory.delete { base: <the preview's commit>, scope, id }` with no `orphans`.
- Runs: [A]. M5b.

**T-M5-142 The preview is loading, or fails**
- Verifies: DR2, LD7.
- [A] While it is held the dialog shows LD-1, with Delete off. `notReady`, `busy` and -32603: LD-3 (PB-80 for the last) and LD-5, which asks for the preview again. Delete is never on without a preview.
- [A] Cancel, then a late preview: no dialog comes back.
- Runs: [A]. M5b.

**T-M5-143 Memories that hang from it**
- Verifies: DR3, DR2, M5-A9.
- [A] H1 at a graph where only H1 leads to A2 and A3, `keepUnder` p1's root: DR-4 lists both by title, with the choice under them and the links that go (DR-3) after the choice. "Keep them" is chosen, DR-5#2. DR-6 reads 2. Delete sends `orphans: { kind: "keep", under: "root" }`.
- [A] "Delete them too": DR-8 shows, Q22's lines stay, and Delete sends `{ kind: "delete", count: 2 }`.
- [A] `keepUnder` is a memory: DR-5#1 with its title, and its id as `under`.
- [A] Closing and opening the dialog again starts at "Keep them".
- Runs: [A]. M5b.

**T-M5-144 A cut list of hanging memories**
- Verifies: DR3, LO5, MX4.
- [A] 200 sent and `orphansMore: 35`: 3 show, with HC-9b#1 and ND-12 with 197 beside it. A press shows all 200, then ND-12 with 35 after them. DR-6 reads 235 before and after, and "Delete them too" sends `count: 235`.
- [A] 3 sent and `orphansMore: 0`: no Show more and no ND-12.
- Runs: [A]. M5b.

**T-M5-145 Delete, double clicks and a lost connection**
- Verifies: DR2, DR4, LD8, FM9, KB5, MX1, FM8.
- [A] A double click on Delete, and a repeated Enter, send one request. In flight, Delete and the choices are off, and Cancel is on.
- [A] Cancel or Escape in flight closes the dialog and doesn't stop the delete: no second request goes out, and DR-9 is announced when it worked, or the refusal when it didn't. The page in view stays.
- [A] Success: the scope's list shows, focus is on its heading, DR-9 is announced once, and Back doesn't lead to the deleted memory's page as if it were there.
- [A] The connection drops in flight: after the reconnect FM-18 shows, and no second `memory.delete` goes out.
- Runs: [A]. M5b.

**T-M5-146 Delete is refused**
- Verifies: DR2, DR6, PB5, MX1.
- [A] `staleBase`, and `wouldOrphan { count: 3 }`: the preview is read again, DR-10 shows, the new links and memories show, the choice is back at "Keep them", and nothing is deleted until a new press, which carries the new commit and count.
- [A] `checkFailed` with `rootTooLarge` (moving them up would fill the top level), `tooManyChanges` and `busy` show inside the dialog, which stays open.
- [A] The memory has been deleted elsewhere: the dialog can't delete, and LD-6 shows.
- [A] DR-10 stands once, after the part that scrolls and directly before the buttons.
- [B] At SMALL with the longest lists, scrolled to the top and to the end: DR-10, Cancel and Delete are in view, and DR-10 is directly above the buttons.
- Runs: [A] + [B]. M5b.

**T-M5-147 A secret in the title**
- Verifies: DR2, PB4, M5-A9.
- [A] `checkFailed` with `secret`, `name: "GITHUB_TOKEN"` and the path of A1's deleted entry: DR-14 in the dialog with the name, and the title no longer stands between DR-1 and DR-2. "Edit the title" closes the dialog and opens A1's edit form.
- [A] The same with `name: "private key"` and with `name: "svapna key"`: DR-14's second and third form, with the same button. Neither names a variable.
- [A] With "Delete them too" and the problem about A2's entry: A2 is named by its row in the dialog's list, and the button opens A2's form. A1's own title still stands between DR-1 and DR-2.
- [A] When Delete is off is T-M5-176.
- Runs: [A]. M5b.

**T-M5-148 Restore an older version**
- Verifies: DR5, FM1, ND7, M5-A9.
- [A] From A1's older version: one `memory.restorePreview` with its commit, then the form with the preview's draft, FM-1#3, DR-11 with the version's time, DR-11b, no Under, and kind and scope as text, with no control. Where Back goes afterwards is T-M5-193.
- [A] The button reads Restore and is on at once. It sends `memory.restore { base: <the preview's commit>, scope, id, from, draft }` with the draft as given, links included, and no `parent`.
- [A] A changed title goes with it. After it A1's page opens, read again, with the stored text.
- [A] Opening the preview sends no write. "Discard changes" sends nothing and goes back to the version.
- Runs: [A]. M5b.

**T-M5-149 Restore a deleted memory**
- Verifies: DR5, DL2, FM5, FM2, LN6, M5-A9.
- [A] From its entry: `restorePreview` with no `commit`. Under offers `parents` first, then the picker, and the first of `parents` is chosen. It sends that `parent`. No DR-11b.
- [A] `parents: []`: nothing is chosen, Restore is off, and it goes on once the user picks any place, "Top level" included.
- [A] From an older version of it: `restorePreview` with that commit, and Under is still asked for.
- [A] Kind and scope are text, with no control. Under's picker offers the memory's own scope only, "Top level" included.
- [A] After it the restored memory's page opens, read from the daemon, and the deleted list no longer has the entry. If the user left the form while it was saving, FM-13 is announced and the page in view doesn't change.
- Runs: [A]. M5b.

**T-M5-150 A restore meets a moved base**
- Verifies: DR5, FM7, PB5, MX6, M5-A11.
- [A] The user changed the title; Restore answers `staleBase`: the preview is read again, its links and `droppedLinks` are taken, the typed title stays, FM-14 shows, and the next press sends the new commit and the new links.
- [A] The chosen parent has gone: FM-17.
- [A] A memory that changed sides meanwhile is T-M5-164.
- Runs: [A]. M5b.

**T-M5-151 Links that can't come back**
- Verifies: DR5, ES9, M5-A9.
- [A] `droppedLinks` with one title and one without: DR-12, the title escaped, and DR-13, muted and not a link. The sent draft has neither link. With none, DR-12 isn't there.
- Runs: [A]. M5b.

**T-M5-152 Fixing a restore before it is saved**
- Verifies: DR5, PB1, PB3, M5-A9, M5-A10.
- [A] `duplicateTitle`: PB-5 at Title; a new title goes through. `codeRefNotFound`: PB-29 takes the reference out, and the restore goes through. An unfixable one (`userScopeNeedsUser`) shows in the box at the top of the form, and the text stays.
- Runs: [A]. M5b.

## The divider line (TL)

**T-M5-153 The line**
- Verifies: TL1, M5-A14, ES9.
- [A] FIN-M with A1, U1: after the divider's check lines, one line: the agent's label, TL-1, then both titles in order, each a link. With one memory, one title.
- [A] The line stands after every line of svapna's own; only a completion judge's reasons may follow it. The check lines and the Usage line, when shown, all come before it, with the strip open and folded.
- [A] Each title is in quotation marks, in the text and in the link's accessible name. A memory titled `and 12 more` is told apart from TL-2 by its marks. TL-3 has none.
- [A] No `memories` field, or an older event: no line and no label.
- [A] 50 memories and `memoriesMore: 7`: 50 links and TL-2 with 7.
- [A] The same id twice in two tasks gives a line on each task.
- [A] Replayed history shows the same.
- [B] At SIZES, with 50 of the longest titles, folded and open: nothing is cut or leaves the divider, the line is muted, and an id is in monospace.
- Runs: [A] + [B]. M5c.

**T-M5-154 The title the task saw**
- Verifies: TL2, ES9, M5-A14.
- [A] A1 is renamed at C2: the divider keeps the event's title. The page that opens has the new one.
- [A] With no title: TL-3, muted, and the id beside it as the link, in monospace.
- [A] HL as a title is escaped, in the link, its name and its tooltip, and can't push svapna's words off its line with a line break.
- Runs: [A]. M5c.

**T-M5-155 Opening and coming back**
- Verifies: TL3, KB2, M5-A14.
- [A] In c2: A1's link opens A1 in p1; U1's, with `scope: user`, opens it in the user scope. Back shows c2 with focus on that link.
- [B] At SIZES, in a chat with 12 tasks: after Back the link is wholly in view and stays where it is, for the first task and the last, the first and the last of 50 links, and a notice's Open Memory.
- Runs: [A] + [B]. M5c.

**T-M5-156 Deleted, or not known any more**
- Verifies: TL4, LD7, DL3, M5-A14.
- [A] `node` answers `deletedMemory`: the deleted list opens at that entry, focused. Back returns to c2 in one press.
- [A] `unknownMemory`, as after a fresh start: LD-6, with no LD-6b.
- [A] `unknownProject`: LD-9, with no Try again. Back returns to the link.
- Runs: [A]. M5c.

**T-M5-157 While memory isn't working**
- Verifies: TL5, M5-A14.
- [A] Each UNAV reason, git included: each title is `aria-disabled`, still reached by Tab, with TL-4 as its description and tooltip. A click and Enter send nothing and open nothing. Back to ok: they work.
- [A] The line and its titles stay readable.
- Runs: [A]. M5c.

**T-M5-158 While held, starting or disconnected**
- Verifies: TL5, LD6, LD7, M5-A14.
- [A] HELD: the link opens A1 as last accepted, under SN-3. HELD0: the page opens with SN-3 alone.
- [A] START: the link works, and the page shows LD-2, then A1 at the next OK. Disconnected: the link works, the page opens with the banner and sends nothing until the reconnect, then starts at `getStatus` (SQ24).
- Runs: [A]. M5c.

## Copy

**T-M5-159 Every string is the approved one**
- Verifies: M5-A9, M5-A10, MX7.
- [S] Each new string in the app's copy equals the appendix's string of that id, the copy table being typed from the appendix. No id is missing, and the app has no new string without an id.
- [S] None of them holds `sandbox`, `guarantee` or `proved` (P2.6 A14).
- [S] Every id of the PR is looked for on the screen by at least one case. A case that only checks an id isn't there doesn't count.
- Runs: [S]. Every PR.

**T-M5-160 Singular at exactly 1**
- Verifies: TR6, HC3, PB1.
- [A] At 0, 1 and 2, each counted string has the right form: PG-10, TR-9, TR-11, ND-12, ND-13, HC-9, PB-60, FM-7#3, TL-2.
- Runs: [A]. Every PR.

**T-M5-161 Review**
- Verifies: MX7.
- [R] Each PR lists its new strings by appendix id, and carries before and after screenshots from `scripts/tests/ui-shots.ps1`. TR-17, HC-33, HC-34, LN-8, PB-24b, and any other string added after 19 Dec, are pointed out there for Paril's look.
- [R] Before each PR opens, an agent that didn't write the code compares the real screens with the picture, for each state of "The picture's states" that the PR has, at 1000x700 and at the worst case.
- Runs: [R]. Every PR.

## Drafts, Save and restores

**T-M5-162 Unsaved drafts can always be reached**
- Verifies: FM6, LD7, LD8, SN3, ES9, MX6, M5-A12.
- [A] On p1's list, with an Add draft, an Edit draft of A1 that was deleted elsewhere, and a Restore draft of a deleted memory: TR-16 stands above the list with these three, and each opens its form with its text. An Edit draft of A2 is in it too, with A2's row marked TR-15. With A2 under a closed branch, and with a filter that hides A2, TR-16 still lists it and the list doesn't move when the branch opens. With no draft in the scope, TR-16 isn't there.
- [A] TR-15 shows beside Add a memory, and on the restored memory's entry in the deleted list.
- [A] A Change links or Move draft of a memory that has a row marks that row and is in the list too. Arrange and Group drafts are in it (T-M5-180).
- [A] Discarding or saving one takes it out. The user page lists only its own scope's drafts.
- [A] Under HELD and while disconnected, TR-16's entries open their forms, with Save off. Under HELD, TR-16 stands below the card or SN-3 and above the list, with the same drafts.
- [A] Under UNAV(`ioFailed`) and HELD0, where there is no list, TR-16 lists the same drafts, and each opens its form with its text and Save off. It stands below SN-4 and SN-3 on p1's page, and below UN and CARD on the user page, which lists the user scope's drafts. With no draft in the scope, TR-16 isn't there (SQ26).
- [A] An Add draft whose title is empty, and one whose title is white space only: the entry reads exactly "A new memory with no title yet" (TR-17), in the muted style, and opens the form with its other text. A title typed there replaces TR-17 with the title, unmuted. A typed title with U+202E is shown escaped.
- [A] On p1's list, an Edit draft of A1, deleted elsewhere, and a Restore draft. Each with its title box emptied, then white space only, then changed to other text: the entry always reads `Edit "<title>"` or `Restore "<title>"`, with the stored title the draft started from, drawn as a title and not muted. TR-17 and the box's text are never in it. Opening it shows the box as it was left. A stored title with U+202E is shown escaped (SQ28).
- [A] Under UNAV(`ioFailed`) and HELD0, A2 with an Edit, a Restore, a Change links and a Move draft: four entries, `Edit "<title>"`, `Restore "<title>"`, `Links of "<title>"` and `Move "<title>"`, each opening its own form. The title is the stored one, whatever the title box holds, in quotation marks and in the style of a title.
- [A] A Change links and a Move draft of A3, deleted elsewhere: both are in the list on p1's list page, as `Links of "<title>"` and `Move "<title>"`.
- Runs: [A]. M5b.

**T-M5-163 Save on the link and Group forms**
- Verifies: LN7, LD8, M5-A13.
- [A] Change links, Arrange and Move: off with nothing changed. On after one change, and off again when the change is taken back (moved down, then up).
- [A] Group: off with a blank title, summary or hint (white space only too), with 0 ticked, and with 21. On with 1 and with 20. After a first change FM-22 names the blank boxes; it says nothing about what is ticked (T-M5-198, 200).
- [A] All of them are off under HELD, UNAV(`ioFailed`), a dropped connection and a running write, with LD8's reasons.
- Runs: [A]. M5b.

**T-M5-164 A restore whose memory changed sides**
- Verifies: DR5, FM7, MX1, MX6, M5-A9, M5-A11.
- [A] Restoring a deleted memory with Under at H1 and a changed title; W2X restores it. From `memory.status`, and again from `staleBase`, the new preview has `deleted: false`: Under goes, DR-15 shows, the typed title stays, FM-16 doesn't show. Restore sends the new commit, the new links and no `parent`.
- [A] Restoring an older version of A1; W2X deletes A1. The new preview has `deleted: true`: Under appears with nothing chosen, even when `parents` holds some, DR-16 shows, DR-11b goes, and Restore is off until a place is picked. It then sends that `parent`.
- [A] A press while the new preview is being read sends the old `base` once; the answer is `staleBase`, nothing is restored, and the press isn't repeated. Once the new preview is in, DR-15 or DR-16 is on the page in the same render as the form that fits it, and only a new press sends, with the new commit. The same whichever comes first, the preview or the `staleBase`.
- [A] Changing sides twice ends with the form that fits the newest preview, and only its line.
- [A] DR-15 also stands beside Restore, whole, from the moment it shows, and it is still there after typing. Restore is on. A press takes it away from there, also when the answer is a refusal. It isn't there when the memory existed from the start. Leaving the form takes it away too: the same draft opened again has its text, Restore on, and no DR-15 beside it.
- Runs: [A]. M5b.

**T-M5-165 Other drafts after this window's own write**
- Verifies: FM8, FM7, LN5, M5-A11.
- [A] Edit drafts of A1 and A2 at C1. A1 is saved here at C2: A2's draft takes C2 with no line, and its Save sends `base: C2`. FM-14 is never shown.
- [A] A draft of H1's links at C1, then A3 is deleted here: H1's stored list changed, so FM-15 shows on that draft.
- [A] An Edit draft of A1, then Pin on A1's page: A1's pin changed, so FM-15 shows with the pin's stored value.
- [A] An Edit draft of H1, then H1's links are saved here: no field on the form changed, so no line shows, and its Save sends C2's links.
- [A] An Add draft with Under at H1, then H1 is deleted here: FM-17.
- Runs: [A]. M5b.

## The picture and the job walk

**T-M5-166 A user memory that a project's tasks opened**
- Verifies: TR6, ND5, M5-A15.
- [A] p1's list shows U1. The answer for p1 has `tasks: 37` with A1 `opened: 4, declared: 2` and U1 `opened: 3, declared: 2`. The answer for the user scope has `tasks: 50` with U1 `opened: 9, declared: 1`. U1's row says opened 9, declared 1, and TR-11#3 with 50. The 3 and the 37 aren't on it. A1's row says 4 and 2, and TR-11#1 says 37.
- [A] The same whichever answer comes first. With the user scope's answer held or failed, U1's row has no numbers and no TR-11#3, though p1's answer named it; A1's row has its own. With p1's answer failed, U1's row has 9 and 1, and A1's has none.
- [A] The user scope's answer leaves U1 out: U1's row says 0 and 0, with 50.
- [A] The user scope's answer names A1 with `opened: 8`: A1's row still says 4 and 2.
- [A] U1's page, opened from p1's list: ND-13 with the user scope's 50 and U1's four numbers from there, and ND-14. A1's page uses p1's answer only.
- Runs: [A]. M5c.

**T-M5-167 Back from a list opened in the sidebar**
- Verifies: PG1, PG3, M5-A2b.
- [A] With each of these open, press MEM, then Back; and again with MEMP("alpha"). The same thing is open again, and nothing was sent for it but what opening it sends today:

  | Open before | After Back |
  | --- | --- |
  | c2 | c2 |
  | p1's settings page | that page |
  | the draft form of O9 | that form |
  | the start screen | the start screen |

- [A] c2 is deleted while Memory is open: Back shows the start screen. The same when the form or the settings page before Memory is gone.
- [A] A sidebar button starts afresh. From c2, on p1's list, open H1, type in the filter, scroll and open A1. MEMP("alpha") shows p1's list with every branch closed, an empty filter and the top in view. Back from it shows c2, which was open before Memory, not A1. MEM from A1's page does the same with the user page.
- [A] "Open Memory" in c1: Back shows c1. SN-3's button on A1's page: Back shows A1's page. p3's entry on the user page: Back shows the user page.
- [A] Settings opened over Memory (UI1 SP1):
  - From c2: MEM, open A1, p1's settings button, Back: A1's page as it was left. Back: the list. Back: c2.
  - From c2: MEM, settings, MEM, Back: the settings page. Back: the first list. Back: c2.
  - From c2: MEM, settings, MEM, then the settings button again: the settings page, and Back from it shows the first list, then c2. Pressing the two sidebar buttons in turn ten times, then Back until a chat shows: at most three presses.
- Runs: [A]. M5a.

**T-M5-168 Going back never stops an answer**
- Verifies: KB4, M5-A2b.
- [A] c2 has a run going. MEMP("alpha"), then one Escape: c2 shows, no `chat.cancel` is sent, and the answer's next events are drawn. Escape pressed again, after the key was let go, does what it does in that chat today.
- [A] A held key, sent as one key down and 20 repeats, from U2's page, opened through A1 and UH: one page back, to UH. From p1's list: c2 shows and no `chat.cancel` is sent. With the undo dialog open: the dialog closes and the page stays.
- [A] The same with a permission card waiting in c2: no answer to it is sent.
- Runs: [A]. M5a.

**T-M5-169 The first 20 changes open by themselves**
- Verifies: HC4, M5-A6.
- [A] With 25 changed files: once the list is on screen, the card reads the first 20 as it lists them, with no press, one `outsideFile` at a time, each after the one before has answered, and each shows open. The last five stay closed, and one of them is read when the user opens it. With 3 files, all three open. They are the first 20 rows as received, with the user scope's three among them.
- [A] The fifth answers `busy`: its row shows LD-3 and LD-5, and the sixth is read. LD-5 there reads that one file again and no other.
- [A] Rows that Show more adds stay closed, also when the first answer had fewer than 20. Each is read when the user opens it.
- [A] With the fifth held, each of these stops the reading, and no later file is asked for: leaving the page; `conn("disconnected")`; a new HELD at CY, until its list is in. Back on the page, or connected again, the page is read again, and the card's first 20 open; parts already read of the same change may be kept.
- [A] `binary` and `lineEndingsOnly` files among the 20 show their line and count as read.
- Runs: [A]. M5a.

**T-M5-170 Accept waits for the first 20**
- Verifies: HC6, MX4, M5-A6.
- [A] The check has passed. While any of the first 20 is being read: Accept INERT, HC-10 beside it. When the last is in: HC-15 above Accept, and Accept is on. With 3 files it waits for the three.
- [A] Two of the 20 fail, with `notReady` and then with `busy`: Accept INERT, with LD-3 and LD-5 beside it, and Undo on. LD-5 beside Accept reads the two again, one after the other, and none of the 18. One works and one fails again: still off. Both work: on.
- [A] LD-5 in a row lifts it too, when that was the only one that failed. So does a new change (HC8), once its own first 20 are in.
- [A] A later change that fails with LD-3 doesn't turn Accept off. `outsideUnreadable` does (T-M5-191).
- [A] Nothing here is ever accepted without a new press.
- Runs: [A]. M5a.

**T-M5-171 Where things stand on the card**
- Verifies: LO2, HC2, HC5, HC6, HC7, HC8, LO5, M5-A6.
- [A] In the order of the document: HC-1, HC-21 when it shows, HC-2, HC-3, HC-17 when it shows, the problems or the `unexpected` files, the changes, then the check's result or the reason, then Accept. HC-15 and HC-17 aren't beside Accept while HC-34 is. After Accept the card has nothing but the Try again or Check again that goes with that line.
- [A] The bottom bar is a named group. On the card its name is HC-1, on UN's page UN-1, on a form the form's heading. It holds HC-20 and Undo; UN-13; or Save (Restore on a restore) and Discard changes, which stands apart at the far end.
- [A] Eight problems: five, then HC-9b#1. PB-60 beside it says 3. A press shows all eight and sends nothing. With `more: 7`, PB-60 with 7 then stands after them, and beside Accept it says 14 all the time.
- [B] At 1000x700, with the card scrolled to its fourth change: problems arrive, and that change doesn't move on the screen.
- Runs: [A] + [B]. M5a, the forms M5b.

**T-M5-172 To the end of the change**
- Verifies: HC7, HC9, HC10, M5-A6.
- [A] Accept below what is on screen: HC-33 stands beside Undo. Accept in view, or above what is on screen with the list below the card showing: it isn't there. It follows as the card scrolls, both ways.
- [A] A click scrolls to the end of the changes, sends nothing and leaves focus where it was. Enter on it scrolls and puts focus on the end of the changes, not on Accept. Enter again sends no `memory.acknowledge`.
- [A] Accept is off: HC-33 is there and works the same. With no Accept (HABS, HFOR) it isn't there. With no Undo (HELD0 and a list) it stands beside Start memory fresh.
- [B] With OCH-A and long changes at 1000x700 and SMALL, one press brings Accept into view. Undo is in view before and after.
- Runs: [A] + [B]. M5a.

**T-M5-173 A wrapped line can't pass for another line**
- Verifies: HC4, KB6, MX4, M5-A6.
- [A] An added line whose text is `- old` reads `+`, a space, then `- old`.
- [B] At SIZES, an added line of 400 characters, with spaces and without, and made so that `- ` or `+ ` starts a wrapped part: each wrapped part starts further in than the first letter of any line, and none is in the sign's column.
- [B] A change of 400 lines is drawn whole: no box of its own scrolls, down or sideways, and its last line can be scrolled to on the page.
- Runs: [A] + [B]. M5a.

**T-M5-174 Long lists on a memory's page**
- Verifies: LO5, ND3, ND6, MX4.
- [A] "Leads to" with 20: 10, then HC-9b#1 with ND-12 beside it, saying 10. A press shows the other 10 in place, sends nothing, and the button and the line go. With 10 there is no button. With 11 a press shows one more.
- [A] "Linked from" with 200 and `linkedFromMore: 12`: 10, then HC-9b#1 with ND-12 beside it, saying 190 and never 202. A press shows all 200, then ND-12 with 12 after them (SQ42).
- [A] History with 25: the 10 newest, then HC-9b#1 with ND-12 beside it, saying 15. A press shows all 25. With exactly 11, the button shows one more and says 1. With 200 and `more: true`, ND-19 comes after the opened list.
- Runs: [A]. M5a.

**T-M5-175 The delete dialog's lists**
- Verifies: LO5, DR2, DR3, MX4.
- [A] Two hanging memories and 183 links: DR-1, the title, DR-2, DR-4 with its list, the choice, DR-3 with its list, DR-7, in that order. DR-3 shows 3 links, HC-9b#1 and ND-12 with 180 beside it. A press shows all 183 and sends nothing.
- [A] 200 links and `linkedFromMore: 8`: ND-12 with 197, and after the press, ND-12 with 8 after the opened list.
- [A] Opening either list leaves the choice and the focus as they were.
- [B] With 3 hanging memories and the picture's titles, at 720x480: both choices, Cancel and Delete are in view when the dialog opens.
- Runs: [A] + [B]. M5b.

**T-M5-176 Delete is off while a title was refused**
- Verifies: DR2, PB4, M5-A9, DR6, LD4, FM8.
- [A] A1's own title was refused (T-M5-147): Delete INERT, with DR-14. H1's own: the same with either choice. The refused title isn't between DR-1 and DR-2.
- [A] H1 with A2 and A3 under it, "Delete them too", and A2's title refused: Delete INERT. "Keep them": Delete is on, and a press sends `kind: "keep"`. "Delete them too" again: INERT.
- [A] It is on again when the preview has been read again: after a `memory.status` with a new commit that changed A2's title, and after the dialog was closed and opened again. Then the title stands between DR-1 and DR-2 again.
- [A] Any `memory.status` with a new commit, with no write from this window in flight: the open dialog reads the preview once more, DR-10 shows, the choice is back at "Keep them", and titles refused earlier are forgotten. The next press sends the new commit. With the delete in flight, the preview isn't read again before its answer.
- [A] Nothing is sent by a press while it is off.
- Runs: [A]. M5b.

**T-M5-177 With no memories at all**
- Verifies: TR7, LD7.
- [A] p2's page and an empty user page: LD-7 or LD-8, Add a memory (M5b) and Deleted memories, in that order. Arrange, Group, the filter and the tree aren't in the document.
- [A] A project with no memory of its own whose `root` links to U1 has memories on its page: Arrange, Group and the filter are there.
- [A] The first memory is added: they appear. The last one is deleted: they go.
- Runs: [A]. M5a, M5b.

**T-M5-178 The buttons of a memory's page**
- Verifies: ND10, KB4, LD8.
- [A] A1's page: Edit, Pin and the menu's button at the top, in that order. The menu's name holds "More" and A1's title. Open, it has Add a memory under this, Group under a new heading, and Delete. A3, with no `open` links, has no Group there.
- [A] Change links stands beside the Links label and Move beside "Linked from". Each of the seven is on the page once.
- [A] U1's button reads Unpin.
- [A] The menu opens by keyboard, and Escape closes it with focus back on its button.
- [A] Under HELD all but the menu's own button are INERT.
- [A] In M5a none of them is on the page.
- Runs: [A]. M5b, the last M5a.

**T-M5-179 The order of a form**
- Verifies: LO6, FM1, FM2, DR5.
- [A] Add on p1's page, in the order of the document: Title, Summary, When to open it, Text, Where, Under, Kind, Code references, Pinned. Edit has the same order, with kind and scope as text. A restore has kind and scope as text too. For a deleted memory Under stands between Text and Code references; for one that still exists there is no Under.
- [A] `alpha` stands under the heading of every form of p1, and TR-2 under the heading of every form of the user scope.
- [B] At SMALL, a summary of 200 characters and a hint of 160: both boxes show their whole text with nothing to scroll inside them.
- Runs: [A] + [B]. M5b.

**T-M5-180 Where Discard lands, and drafts of Arrange and Group**
- Verifies: FM6, LN4, LN5, PG3, ES9.
- [A] Discard changes goes to the page the form was opened from: Edit from A1's page to A1's page; Add from p1's list to that list as it was left; Restore from an entry to the deleted list; Change links and Move to the memory's page; Arrange to the list; Group from H1's page to H1's page. Focus follows T-M5-07.
- [A] After it, Back doesn't open the form again, and the draft is gone from TR-16.
- [A] A form opened from TR-16: Discard goes to the list.
- [A] Drafts of p1's Arrange, of Group from the top level and of Group from H1: TR-16 lists all three. They read LN-1#2, and LN-1#4 twice, the first with LN-8#1 and the second with LN-8#2 for `Testing`, muted. Each opens its own form with its values.
- Runs: [A]. M5b.

**T-M5-181 A changed memory: the two buttons, the reason and the focus**
- Verifies: FM7, KB5, MX6, M5-A11, FM9.
- [A] FM-15 shows "Keep my text" first, then "Reload". Save INERT, with FM-15's first sentence, and no more of it, beside it. Discard changes is on.
- [A] Found by a press of Save (`staleBase`, then a changed `node`): the page scrolls to FM-15 and focuses it.
- [A] Found by itself (`memory.status`), with the user typing in Summary: FM-15 is announced once, focus and the cursor stay in Summary, nothing scrolls, and the next letters go into the box.
- [A] The same change found by itself while the form isn't on screen: nothing moves, and FM-15 is there when the form opens.
- [A] After either button the line beside Save goes.
- [A] A lost answer on Add: both sentences of FM-18 beside Save.
- Runs: [A]. M5b.

**T-M5-182 A refusal is seen**
- Verifies: PB1, KB5, M5-A10.
- [A] Save refused with `rootTooLarge` and `tooLong` on the summary: the box under PB-61 is above the first field, the page scrolls to the box, and focus goes to its problem. ASSERT says the count.
- [A] With a problem at Summary only: the page scrolls to Summary and focuses it.
- [A] The answer comes after the user left the form: nothing scrolls and no focus moves on the page in view. The form shows the problems when it is opened again.
- [B] At SMALL, with Save pressed at the end of a long form: the first problem is in view after the answer.
- Runs: [A] + [B]. M5b.

**T-M5-183 Where a new heading goes, and user memories in link lists**
- Verifies: LN4, LN8, ES9, M5-A13.
- [A] Group from p1's list says LN-8#1, with the muted stand-in and no quotation marks. From H1's page it says LN-8#2 with `Testing` in quotation marks. The line itself is muted.
- [A] In p1's Arrange, in A1's Change links, in p1's Group and in A1's picker, every user memory has TR-2 in an element of its own, and no project memory has it. On the user page's forms no entry has it.
- [A] A project memory titled `All projects` is told from the mark: its title isn't in the mark's element or style.
- [B] At 1000x700 the mark is in a column at the right. At SMALL, with 80-character titles, it is under the title and covers nothing.
- Runs: [A] + [B]. M5b.

**T-M5-184 The number of presses**
- Verifies: PG1, HC7, M5-A1, M5-A6, M5-A9.
- [A] From c2, counting every press of a button, a row, a branch or a menu item, and not the typing or the clicks into a box: read U1, 2; read U2, under the closed `Writing`, 3; correct U1's summary, 4; add a user memory with a title, summary and hint, 3; delete U1, 5; undo an outside change, 3; accept one, 2, or 3 with HC-33. A change of 2,500 files takes two presses more.
- Runs: [A]. M5a, M5b.

**T-M5-185 One column, one primary button, and red**
- Verifies: LO1, LO2, KB3.
- [A] On every page and form, with no dialog open, at most one button has the `primary` style. Accept and Undo never have it on the page. In the undo dialog "Undo the change" is the one `primary` button, and Cancel comes first with focus.
- [A] + [B] Add a memory, Edit and Restore this version have the `primary` style in every state of memory: `ok`, held, not working, and disconnected. While off they are dimmed as a disabled Save is.
- [A] The `danger` style is on two buttons only: Delete in the delete dialog and Start fresh in its dialog. The buttons that open those dialogs don't have it.
- [B] At SIZES, on a list, a memory's page, the card and a form: the left and right edges of the header's content, the content and the bottom bar's content are each within 1 px of each other.
- [B] Scrolling moves the content only. Back and the bottom bar stay where they are.
- Runs: [A] + [B]. Every PR.

**T-M5-186 The worst case**
- Verifies: LO1, LO2, KB8, MX4.
- [B] Every state of "The picture's states", at SIZES, with the longest values: titles of 80 characters, one of them a single word; a summary of 200 and a hint of 160; a 300-character path; a tree eight levels deep; 200 links to one memory; 1,000 changed files, once with 200 problems and once with 100 `unexpected` ones; nothing accepted yet; `startCheckFailed` with 200 problems. In each:
  - nothing scrolls sideways but a code block or a table inside formatted text, in its own box;
  - every button is whole, inside its row and the window, and covers no other;
  - Back, and Save with Discard changes, or Undo, or Start memory fresh, or Check again, whichever the page has, are in view before anything is scrolled, and after scrolling to the end;
  - at least 180 px of the window's height is left for the content between the fixed parts.
- [B] In light and in dark.
- Runs: [B]. Each PR for its states.

**T-M5-187 A low window**
- Verifies: LO7, HC7, KB3.
- [B] At 1000x599 and SMALL: on a memory's page, a list and a form, the heading and the marks scroll away with the content and Back stays. On an older version ND-17 stays too. At 1000x600 the heading stays.
- [B] On the card HC-20 isn't in the bar below 600 px and is there at 600. HC-28 is in the undo dialog at both.
- [B] In the delete, undo and start fresh dialogs the heading scrolls with the text, the buttons stay in view, and the dialog's accessible name is still its heading.
- Runs: [B]. M5a, M5b.

**T-M5-188 The width of a dialog**
- Verifies: LO8.
- [B] The delete, undo and start fresh dialogs at 1440x900 are 31.43 times the root text size wide, within 1 px, at normal and at double text size. At 720x480 and SMALL each lies inside the window with a margin on both sides.
- Runs: [B]. M5a, M5b.

**T-M5-189 A deep tree**
- Verifies: LO4, TR1.
- [B] A chain of 12 memories, all open, at SIZES: each row starts further in than the one above it. The steps after the sixth level are smaller than the ones before it. At SMALL the title of the last row can be read and nothing scrolls sideways.
- [A] `aria-level` goes on counting to 12.
- Runs: [A] + [B]. M5a.

**T-M5-190 A title can't pass for a mark**
- Verifies: LO3, ES9, TR3, KB1, M5-A4.
- [A] Memories titled with each mark's own words (each of TR-1, TR-2 to TR-7 and TR-15) and with `opened 9, declared 1`, none of them having that mark. On a row, in the filter's list and on the memory's page the words are only in the title's element. Each mark a row does have is in an element of its own, outside the title's. In the row's name every mark comes before the title and the counts after it.
- [B] Only TR-5 and TR-15 have an edge. The other marks and the counts are muted and at the right of the row; with an 80-character title they are under it, up to 1000x700. No title, at any of SIZES, reaches the place of a mark.
- [B] The computed style of a title differs from that of every mark, in light and in dark.
- Runs: [A] + [B]. M5a, TR-15 M5b, counts M5c.

**T-M5-191 A change that can't be read at all**
- Verifies: HC4, HC6, HC7, HC8, PB5, M5-A6.
- [A] The check has passed, and the fifth of the first 20 answers `outsideUnreadable` with its path: its row shows PB-86 with the path, with no LD-3 and no LD-5, and the sixth is read. When the rest are in: Accept INERT, with PB-86 and no LD-5 beside it. Undo is on.
- [A] The fifth so, and the seventh with `busy`: beside Accept stands PB-86 alone, with no LD-3 and no LD-5. LD-5 in the seventh's row reads that one again and not the fifth. When that works, Accept stays INERT with PB-86.
- [A] The 23rd change, opened by the user while Accept is on, answers the same: Accept is INERT with PB-86 beside it. So does one that Show more added.
- [A] Closing and opening that row doesn't turn Accept on, nor does Check this change again where HC-17 offers it. A new HELD at CY does, once its first 20 changes are read and its check has passed.
- Runs: [A]. M5a.

**T-M5-192 The check doesn't wait for the changes**
- Verifies: HC5, HC6, M5-A6.
- [A] With the first `outsideFile` held: `memory.checkOutside` has been sent, once, after the list was on screen. With the list held, neither is sent.
- [A] The check answers with no problems first: Accept stays INERT with HC-10 and no HC-15 until the 20 are in, and then HC-15 shows. A check that ends in HC-17 first stands at the top of the card at once, and beside Accept only when the 20 are in. The changes are in first: INERT with HC-18 until the check answers.
- [A] Problems that arrive while the changes are being read show at once, and the reading goes on.
- [A] A first answer with `cut: true` counts as read, with HC-23 in its row, as do `binary` and `lineEndingsOnly`. With all 20 cut, Accept is on.
- [A] Show more of this change, held, and then failed with `busy`: Accept stays on. When it answers `outsideUnreadable`: Accept INERT with PB-86 beside it, until the change moves.
- Runs: [A]. M5a.

**T-M5-193 Back after a save that opened a page**
- Verifies: PG3, FM2, DR5, KB2, KB4.
- [A] After the save, Back shows this, and never the form:

  | Form | Opened from | Back shows |
  | --- | --- | --- |
  | Add | p1's list | that list, as it was left |
  | Add a memory under this | H1's page | H1's page |
  | Add, from TR-16 | p1's list | that list |
  | Restore a deleted memory | its entry | the deleted list, with focus on its heading, since the entry is gone |
  | Restore an older version of a deleted memory | the version, opened from the entry | the deleted list, not the version |

- [A] A1, which still exists, opened from p1's list, then an older version from its page, then Restore: A1's page opens. One Back shows p1's list, not the form, the version or A1's page again. With A1 opened through a link on H1's page, one Back shows H1's page.
- [A] Escape does the same as Back in each row.
- Runs: [A]. M5b.

**T-M5-194 Accept waits for the whole list**
- Verifies: HC6, HC3, HC8, MX1, MX4, M5-A6.
- [A] 1,000 files with `more: 1500`, the first 20 read and the check passed: Accept INERT with HC-34 beside it, no HC-15, and Undo on. With a check that couldn't run, HC-17 is at the top of the card and not beside Accept. A press on Accept sends nothing.
- [A] Show more, held: Show more is off, a second press sends nothing, and Accept is still INERT with HC-34. The second part answers `more: 500`: still INERT, with HC-34. The third answers `more: 0`: HC-34 goes, HC-15 shows and Accept is on, with none of the rows after the first 20 opened. One press sends one `memory.acknowledge` with the card's `live` and `last`.
- [A] The third part fails, with `notReady`, `busy` and -32603 in turn: LD-3 shows beside Show more, and Accept stays INERT with HC-34 and no LD-5 beside it. Every row, Show more and Undo stay. Nothing is asked for again without a press. Show more pressed again reads that part, LD-3 goes, and Accept is on.
- [A] The connection drops while a part is being read: Accept is off. After the reconnect the page is read again, and HC-34 stands until the list's last part is in.
- [A] `more: 0` in the last part doesn't lift another cause: a failed change of the first 20, a running check or problems keep Accept off, with the line T-M5-60 gives.
- [A] The parts are one change: `memory.checkOutside` isn't sent again for a new part.
- [A] A later part with another `live` or `last`: the card starts again from the first part (T-M5-53), and HC-34 follows the new list's `more`: with `more: 0` it goes, and with 500 it stays.
- [A] A part is being read when HELD at CY comes. Its answer, arriving before or after the new list, adds no row and changes no line.
- Runs: [A]. M5a.

### The picture's states

Each state the picture draws, normal and worst, with the cases that fix what is in it. T-M5-186 runs all of them at SIZES, and T-M5-161 compares them with the picture.

| State | PR | Cases |
| --- | --- | --- |
| A project's list; the same with eight levels, drafts and a failed code check | M5a, b, c | 08, 31 to 34, 37, 38, 162, 189, 190 |
| The page for all projects, with projects that have no chats | M5a | 05, 09 |
| A list with a filter; one with no match | M5a | 36 |
| A list with no memories | M5a, b | 18, 177 |
| A project's list while memory is held | M5a | 08, 21, 22 |
| A project's page while memory isn't working | M5a | 08, 21 |
| A memory's page; with Details open; with long lists and an out-of-date reference | M5a, b, c | 39 to 42, 48, 174, 178 |
| The menu of a memory's page | M5b | 97, 178 |
| An older version | M5a, b | 46, 148, 187 |
| The deleted list, with an entry open | M5a, b | 49, 50, 162 |
| The card for an outside change: checked, with nothing found | M5a | 51, 52, 58, 169 to 173 |
| The card: being checked | M5a | 58, 60, 192 |
| The card: with problems | M5a | 58, 60, 171 |
| The card: the check couldn't run | M5a | 58, 171 |
| The card: the change moved | M5a | 63, 171 |
| The card: one change couldn't be read | M5a | 169, 170, 191 |
| The card: files that don't belong, and 1,000 changes | M5a | 52, 53, 60, 194 |
| The card: something svapna can't read, with nothing accepted yet | M5a | 66 |
| The card: a list of changes, with nothing accepted yet | M5a | 67, 172 |
| The undo dialog | M5a | 62, 96, 187, 188 |
| Memory isn't working; the same with problems | M5a | 69, 70 |
| The start fresh dialog | M5a | 73, 96, 187, 188 |
| Add a memory | M5b | 103, 109, 179 |
| Edit, when the memory changed somewhere else | M5b | 114, 181 |
| Add, refused | M5b | 124, 126, 182 |
| Restore a deleted memory, with links left out | M5b | 149, 151, 179 |
| Arrange the top level; the same with 20 links | M5b | 131, 132, 183 |
| Links of a memory | M5b | 130, 132, 183 |
| Move, with one parent and with three | M5b | 133 |
| The picker | M5b | 136, 183 |
| Group under a new heading | M5b | 135, 163, 183 |
| The delete dialog; with hanging memories; with long lists | M5b | 140, 141, 143, 175, 187, 188 |
| The delete dialog: a secret in the title | M5b | 147, 176 |
| A chat while memory is held | M5a | 27 |
| A finished task with its memories | M5c | 153 to 155 |
| A notice at its task | M5c | 30 |

---

## Coverage

204 cases. Every rule, must-not and acceptance check of the spec is here; the numbers are T-M5 cases.

| Rule | Cases |
| --- | --- |
| PG1 | 05, 167, 184 |
| PG2 | 06 |
| PG3 | 06, 07, 37, 97, 167, 180, 193 |
| PG4 | 05, 09, 18, 21 |
| PG5 | 08, 18, 21, 195 |
| PG6 | 09 |
| PG7 | 10 |
| LO1 | 185, 186 |
| LO2 | 66, 67, 171, 185, 186, 204 |
| LO3 | 190 |
| LO4 | 189 |
| LO5 | 52, 70, 144, 171, 174, 175 |
| LO6 | 179 |
| LO7 | 187 |
| LO8 | 188 |
| LD1 | 11, 24 |
| LD2 | 12 |
| LD3 | 13 |
| LD4 | 14, 15, 95 |
| LD5 | 16 |
| LD6 | 17, 158 |
| LD7 | 15, 18, 19, 20, 21, 23, 50, 122, 142, 156, 158, 162, 177 |
| LD8 | 17, 22, 60, 61, 62, 68, 71, 73, 110, 118, 122, 139, 145, 162, 163, 178, 200 |
| SN1 | 25 |
| SN2 | 26 |
| SN3 | 08, 21, 22, 122, 162, 201 |
| SN4 | 27, 28 |
| SN5 | 29, 30 |
| SN6 | 28 |
| SN7 | 27, 30 |
| TR1 | 31, 189 |
| TR2 | 32 |
| TR3 | 33, 34, 190 |
| TR4 | 36, 97, 136 |
| TR5 | 32 |
| TR6 | 38, 48, 160, 166 |
| TR7 | 37, 135, 177 |
| TR8 | 34, 35 |
| ND1 | 39 |
| ND2 | 40 |
| ND3 | 23, 41, 174 |
| ND4 | 42, 43 |
| ND5 | 48, 166 |
| ND6 | 23, 44, 45, 174 |
| ND7 | 46, 148 |
| ND7a | 44 |
| ND8 | 47 |
| ND9 | 39 |
| ND10 | 105, 107, 130, 133, 135, 139, 178 |
| DL1 | 23, 49 |
| DL2 | 49, 149 |
| DL3 | 50, 156 |
| DL4 | 49 |
| HC1 | 26, 51 |
| HC2 | 52, 53, 171 |
| HC3 | 53, 54, 56, 160, 194 |
| HC4 | 55, 56, 57, 102, 169, 173, 191 |
| HC5 | 58, 59, 171, 192 |
| HC6 | 54, 58, 60, 61, 170, 171, 191, 192, 194 |
| HC7 | 62, 65, 66, 67, 171, 172, 184, 187, 191 |
| HC8 | 53, 60, 61, 63, 64, 171, 191, 194 |
| HC9 | 65, 66, 172 |
| HC10 | 51, 67, 172 |
| UN1 | 69, 70, 129, 195, 196, 197, 204 |
| UN2 | 71, 195, 197 |
| UN3 | 71, 72 |
| UN4 | 67, 73, 74, 197 |
| UN5 | 75 |
| ES1 | 76, 77, 92, 196, 201 |
| ES2 | 78, 92, 196 |
| ES3 | 79 |
| ES4 | 80 |
| ES5 | 40, 81, 82, 83, 84, 85, 92 |
| ES6 | 40, 84, 86 |
| ES7 | 87 |
| ES8 | 88 |
| ES9 | 41, 52, 89, 90, 91, 94, 136, 141, 151, 153, 154, 162, 180, 183, 190, 201 |
| KB1 | 93, 94, 190 |
| KB2 | 07, 50, 64, 95, 97, 155, 193, 196, 201 |
| KB3 | 62, 73, 96, 136, 140, 185, 187 |
| KB4 | 97, 168, 178, 193 |
| KB5 | 28, 36, 61, 64, 71, 72, 98, 99, 106, 118, 139, 145, 181, 182, 197, 200, 201 |
| KB6 | 25, 33, 55, 90, 100, 109, 124, 173, 198 |
| KB7 | 101 |
| KB8 | 102, 186, 204 |
| FM1 | 103, 107, 115, 148, 179 |
| FM2 | 103, 104, 105, 106, 111, 149, 179, 193 |
| FM3 | 107, 121 |
| FM4 | 108, 125 |
| FM5 | 100, 109, 110, 111, 121, 149, 163, 198, 199, 200, 204 |
| FM6 | 03, 97, 101, 105, 112, 137, 162, 180, 199, 202 |
| FM7 | 113, 114, 115, 116, 117, 119, 126, 138, 150, 164, 165, 181, 200 |
| FM8 | 61, 106, 118, 119, 137, 165, 200, 201, 202, 203, 204 |
| FM9 | 68, 120, 137, 145, 181, 200, 203 |
| PB1 | 58, 70, 99, 123, 124, 132, 134, 152, 160, 182 |
| PB2 | 58, 123, 129 |
| PB3 | 125, 126, 152 |
| PB4 | 127, 147, 176 |
| PB5 | 19, 35, 43, 58, 61, 75, 111, 116, 117, 128, 129, 138, 139, 146, 150, 191 |
| LN1 | 130, 131, 132 |
| LN2 | 132, 133 |
| LN3 | 134 |
| LN4 | 126, 135, 180, 183, 198 |
| LN5 | 137, 138, 165, 180 |
| LN6 | 96, 97, 136, 149 |
| LN7 | 163, 198, 200 |
| LN8 | 183 |
| DR1 | 139 |
| DR2 | 140, 141, 142, 143, 145, 146, 147, 175, 176 |
| DR3 | 143, 144, 175 |
| DR4 | 145 |
| DR5 | 111, 136, 148, 149, 150, 151, 152, 164, 179, 193, 198, 200 |
| DR6 | 139, 146 |
| TL1 | 153 |
| TL2 | 154 |
| TL3 | 155 |
| TL4 | 156 |
| TL5 | 157, 158 |
| MX1 | 02, 04, 22, 63, 68, 74, 120, 145, 146, 164, 194, 201 |
| MX2 | 76, 77, 92, 127, 196, 201 |
| MX3 | 76, 83, 85, 88, 92, 196 |
| MX4 | 14, 23, 45, 53, 56, 79, 82, 144, 170, 173, 174, 175, 186, 194 |
| MX5 | 54, 60 |
| MX6 | 17, 22, 97, 112, 116, 118, 120, 122, 124, 150, 162, 164, 181 |
| MX7 | 129, 159, 161, 195 |
| MX8 | 01 |
| M5-A1 | 02, 05, 09, 10, 25, 184 |
| M5-A2 | 11, 12, 13, 15, 16, 18, 19, 20, 21, 34 |
| M5-A2b | 97, 167, 168 |
| M5-A3 | 31, 32, 33, 36, 93, 94 |
| M5-A4 | 76, 77, 78, 80, 81, 83, 84, 85, 86, 87, 89, 90, 190 |
| M5-A5 | 39, 41, 42, 44, 46, 47 |
| M5-A6 | 52, 53, 54, 55, 56, 58, 59, 60, 61, 62, 63, 65, 66, 67, 169, 170, 171, 172, 173, 184, 191, 192, 194 |
| M5-A7 | 25, 28, 69, 70, 71, 73, 74, 98, 195, 196, 197 |
| M5-A8 | 27 |
| M5-A9 | 103, 104, 107, 108, 109, 110, 140, 141, 143, 147, 148, 149, 151, 152, 159, 164, 176, 184, 198, 199, 200 |
| M5-A10 | 123, 124, 125, 126, 128, 129, 152, 159, 182 |
| M5-A11 | 113, 114, 115, 116, 117, 119, 120, 138, 150, 164, 165, 181, 203 |
| M5-A12 | 21, 22, 112, 122, 162, 201, 202 |
| M5-A13 | 130, 131, 133, 134, 135, 136, 163, 183 |
| M5-A14 | 153, 154, 155, 156, 157, 158 |
| M5-A15 | 12, 38, 48, 166 |
| M5-A16 | 29, 30 |

**Restart and crash paths.** The app stores nothing (T-M5-03), so a restart is a fresh `AppStore`: drafts are gone by design, and notices and divider lines come back from the daemon (T-M5-30, 153). A dropped connection is T-M5-17, 68, 120, 122, 137, 145 and 158. A daemon that restarts looks like a reconnect followed by START (T-M5-18, 28).

**Not covered here, by design.** What the daemon does behind each method (M4's, M2's and M1's tests), the relay's Rust allow-list itself, and the look of the page beyond the [B] and [R] items. jsdom has no layout, so what depends on it (KB8, LO3, LO4, LO7, LO8) is checked in the browser. Any rule not in the table is a heading or a reason in the spec, not a rule: "The job", "Where it lives" (T-M5-01 and 02 check its limits) and "Not in M5".

## Spec questions

### Settled for issue 302 (24 Dec)

The readings of SQ52 to SQ56 stand. For SQ57 the spec's UN1 now has the answer.

| | Question | Ruling | Cases |
| --- | --- | --- | --- |
| SQ52 | UN-5d has `git clone` in backticks. Are they shown? | No. They are the spec's way to mark a command; the words show without them, as code or plain | 195 |
| SQ53 | FM-22 "is left out while saving", yet it also stands after LD8's line, and a running write is one of LD8's reasons | "Saving" is this form's own save. While another form's write runs, both lines show | 200 |
| SQ54 | FM-13b is at the top of the page under Back, and SN-3 and SN-4 are the first line of a project's page | Back, LD-10, FM-13b, the heading, then SN-3 or SN-4 and the rest | 201 |
| SQ55 | Deleting a memory drops its drafts (FM6). Is such a draft "discarded" for FM-13b? | Yes: a line whose form is gone would lead nowhere | 202 |
| SQ56 | "While the line is on screen", when the page is scrolled and the line is out of view | On screen means on the page that is open, scrolled or not | 202 |
| SQ57 | A status that changes only `found` or `path` while the page is open: is it announced again? | It needs no new announcement, and that isn't tested. The announcement is UN-1 alone, and none of the block's lines is ever announced | 197 |
| SQ58 | Does a draft whose change was taken back still live after its form is left, so that FM-22 is there when it opens again? | No: a draft with nothing left changed ends when its form is left, as drafts did before (FM5). On Paril's veto list | 199 |

### Ruled

By the thread's reviewer, and applied in the spec: SQ1 to SQ28 on 19 Dec 2026, SQ29 to SQ46 and SQ49 to SQ51 on 23 Dec 2026. All of these are on Paril's veto list. SQ47 and SQ48 are his own answers of 23 Dec 2026.

| | Ruling | Cases |
| --- | --- | --- |
| SQ1 | After a lost answer, FM9 reads line ends as LF and ignores line breaks at the end of the text. Nothing else is allowed for | 120 |
| SQ2 | A later part of the list with another `live` or `last` is HC8's moved change | 53 |
| SQ3 | "Add a link" is off at 20 in "Leads to" and 10 in "May conflict with" (LN-7). Move's Save is off over 50 changed parents (PB-85) | 132 |
| SQ4 | A Restore form follows the newest preview, never FM-16, with DR-15 or DR-16 | 150, 164 |
| SQ5 | After the window's own write, every other draft goes through FM7. FM-14 is never shown for it | 119, 165 |
| SQ6 | A table with uneven rows, a backslash escape, U+0000, a leading U+FEFF, a CR, strikethrough and task lists open "As written" | 82 |
| SQ7 | New strings: ND-54, ND-55, HC-32, PB-86b | 47, 52, 58 |
| SQ8 | ND4 gives each reference one line for where it is now, and ND-24 as a second whenever `commitGone` | 42 |
| SQ9 | TR-13 also shows when any reference is `unchecked` for a cause other than `notCheckedYet` | 34 |
| SQ10 | A form with a draft opens in every state, with Save off, and "Unsaved drafts" lists every draft of the scope | 22, 116, 162 |
| SQ11 | Accept is on whenever the check couldn't run, whatever the cause | 58 |
| SQ12 | FM-15 marks the fields where stored differs from the draft's start; FM-18 those where it differs from the draft | 114, 120 |
| SQ13 | A list announces the scope's own memories; any other page announces its heading | 98 |
| SQ14 | Saying so is enough. MX4's reach is about a change that can be accepted | 23, 53, 56 |
| SQ15 | SN4 also shows in the new-chat view, and never in an onboarding chat, nor does SN5 | 27 |
| SQ16 | `chatNotices.more` shows nothing | 30 |
| SQ17 | Back returns a list as it was left | 07 |
| SQ18 | LN7 says when Save is off on the link and Group forms | 163 |
| SQ19 | A draft's key is the form, the scope and the memory. An Add draft's scope is the page it was opened on | 112, 162 |
| SQ20 | A kind the user hasn't picked follows Where | 104 |
| SQ21 | Once the user has left the form, the new page doesn't open | 106 |
| SQ22 | An outside version opens as written, and the user can switch when ES5 allows it | 46 |
| SQ23 | `more` above 0 turns Accept off (SQ47) | 60, 194 |
| SQ24 | Divider links work while `starting` (LD-2) and while disconnected (LD6) | 158 |
| SQ25 | Times are local, as the chat's dividers show them | 44 to 46, 49 |
| SQ26 | "Unsaved drafts" shows in every state, also where no list is drawn, and there it lists every draft of the scope. An Add draft with a blank title is named by TR-17 | 162 |
| SQ27 | "Found" needs the file and, if the reference has one, the symbol. An unchecked symbol gives the line for its cause | 42 |
| SQ28 | TR-17 names only an Add draft with a blank title. An Edit or Restore draft shows the stored title it started from, whatever its title box holds, drawn as a title. Its whole name is SQ49 | 162 |
| SQ29 | UN-1, UN-2, the reason's line, then its problems | 69, 70 |
| SQ30 | With no `last`, Start memory fresh is in the bottom bar, in Undo's place, with no HC-20 | 66, 67 |
| SQ31 | A `root` in the card's list is named by ND-7, never by its path. So is a root in a problem on the card and on UN's page | 52, 58, 70 |
| SQ32 | The daemon sends the user scope first. The app keeps the order it receives and adds a later part at the end. The first 20 are the first rows of the first answer | 52, 53, 169 |
| SQ33 | `outsideUnreadable` for one change shows PB-86 in its row, with no Try again, and turns Accept off until the change moves. Any other failure shows LD-3 and Try again | 55, 60, 170, 191 |
| SQ34 | The check goes out as soon as the list is on screen. A change counts as read with its first answer, cut or not | 58, 192 |
| SQ35 | The 64 KiB covers all that would be sent: text, code references and link ids, but not references that are hidden | 111 |
| SQ36 | A restore shows kind and scope as text. Under is there only for a deleted memory, over its own scope | 148, 149, 179 |
| SQ37 | "Undo the change" is the primary button of its dialog. On the page Accept and Undo are plain | 185 |
| SQ38 | Where no list is drawn, an Edit, Restore, Change links or Move draft is named by its form's heading with the stored title | 162 |
| SQ39 | Escape in a filter with text clears it first, in the picker too | 97, 136 |
| SQ40 | The picker starts in its filter and ends with Cancel, and Enter in the filter picks nothing | 96, 136 |
| SQ41 | A page opened by a save takes the form's place in Back. A restore opens the memory's page | 106, 148, 149, 193 |
| SQ42 | The count beside Show more is what the press reveals, and the daemon's `more` stands after the opened list. Beside Accept, PB-60 counts every problem but the first | 52, 58, 70, 171, 174 |
| SQ43 | Five `unexpected` files show, then Show more | 52 |
| SQ44 | Only boxes that take typed text hold Escape back. On a radio button, a checkbox or a button it goes back | 97 |
| SQ45 | TR-2 stands under the heading of a form of the user scope | 179 |
| SQ46 | HC-33 shows only while an Accept button, on or off, is on the card and below what is on screen | 66, 67, 172 |
| SQ47 | Accept stays off, with HC-34, until every part of the list is on the page. Changes after the first 20 needn't be opened. When several causes hold, one line shows, in HC6's order | 53, 58, 60, 171, 194 |
| SQ48 | On the card an unchecked reference has PB-24b's words. The form keeps PB-24 | 58 |
| SQ49 | In "Unsaved drafts" the name of SQ38 holds above a list too | 162 |
| SQ50 | After restoring an older version of a memory that still exists, Back goes to where that memory's page was opened from | 193 |
| SQ51 | A later part of one change turns Accept off only when it answers `outsideUnreadable` | 192 |

From M1's questions, **Q42:** a history entry whose commit is too large has no time, and shows ND-52 alone (T-M5-44).
