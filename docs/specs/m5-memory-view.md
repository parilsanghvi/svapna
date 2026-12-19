# Spec M5: the Memory page in the app

**Status:** planner draft, 19 Dec 2026. Not yet reviewed. Base: `289749c` (M4's planner draft). One question is with Paril (M5-P1, the copy). M4-P1 to M4-P3 are with him too; where they touch this page, M4's recommended option is written in and marked pending. The planner's engineering defaults (VD1 to VD12) are for the reviewer. Plain "Qn" means the deep dive's questions, and plain "Rn" and "An" its settled items. Ids from other specs carry their spec's name: "M4 RD3", "O9 S7", "P2.6 P2".

**Package:** M5 of V2.4 (issue #140), in the [package plan](../plans/v2.4-packages.md). **Decided design:** [memory.md](../deep-dives/memory.md) sections 8 to 10; Paril's Q1, Q5, Q6, Q20 (18 Dec), Q9 with its add-on, Q11, Q16, Q19, Q21, Q22, Q23, Q25, P2 with its exception, P3, M1-P4, M2-P1 (19 Dec). **Settled items built on:** R20, R21; A4, A5, A11, A15, A16, A19; P-S15, P-S18, P-S20, P-S21, P-S23 (on Paril's veto list). **Builds on:** [M4](m4-memory-daemon.md), M3 (`m3-memory-wake.md`, DV), M2 (`m2-memory-checker.md`, the problem codes), O9 (`o9-app.md`, the settings page, the sidebar group and the divider), P1.6 (the store, the live regions) and P2.6 (escaping, cards, copy).

## What this package delivers

**The user can see memory.** A "Memory" page for all projects and one page per project: the tree, each memory in full, its history, its code references and how often tasks used it.

**The user can change memory.** Create, edit, delete, restore, pin, move, link and group.

**The user knows when memory needs them.** A badge on the sidebar, a line in the chat, a card for a change made outside svapna, and a page that says why memory isn't working.

**The chat says what memory helped.** The task divider lists the memories the agent declared.

**PRs** (plan, M5):
- **M5a, inspect and status:** PG, LD, SN, TR, ND, DL, HC, UN, ES, KB. Needs M4 PR1 and PR2, and O9a.
- **M5b, edit:** FM, PB, LN, DR. Needs M5a.
- **M5c, the divider line:** TL. Needs M5a, M3 PR3 and O9c.

TR6's counts and SN5's task notices need M4 PR3. They land in the first M5 PR that merges after it, and no later than M5c (gap 1).

## Where it lives

- `app/src/ui`: a new `MemoryView.tsx` and its parts (tree, memory page, held card, forms). `Chrome.tsx`: the two ways in and the badge. `Tasks.tsx`: the divider line. `Rows.tsx`: the notice at a task. `App.tsx`: the main view.
- `app/src/model`: `store.ts`, `copy.ts`, `escape.ts` (ES2) and `chat.ts` (the task id of a starting row, SN5).
- `app/src/relay/types.ts`: each PR adds the methods it first sends to `ALLOWED_METHODS` (O9 L3). The Rust list is M4's.

No new Tauri command, file, local storage, timer or poll (O9 L2, L4). Existing pieces are reused: `Card` for dialogs, `Escaped`, `CopyButton`, the diff rows of `AskCard.tsx`, the live regions of `Live.tsx`, and the `actions`, `primary`, `ghost` and `danger` button styles. File names here are descriptive.

## The pages (PG), M5a

- **PG1 Two ways in** (P2 (a)).
  - **"Memory"** is one button at the foot of the sidebar, below the list of chats. It opens "Memory for all projects".
  - **Each project group's head** gains a Memory button beside O9 S1's settings button, styled the same and labelled PG-2 (VD1). It opens that project's page and never has a badge.
- **PG2 The main view.** O9's `mainView` gains `{ kind: "memory", scope, page }`. The page takes the place of the chat, as O9 S1's does. Opening a chat or starting one leaves it. One view shows at a time.
- **PG3 Pages.** Each scope has the list (TR), a memory (ND), an older version (ND7), the deleted list (DL), and in M5b the forms (FM, LN). Each has one heading and a Back button to the page it was opened from. With no such page, Back goes to the scope's list.
- **PG4 The user page** ("Memory for all projects") shows, in order: the held card (HC) or the reason memory isn't working (UN), the list, and PG6.
- **PG5 A project page** shows the project's path under its heading, as O9 S2 does. While memory is held or unavailable, its first line is SN3's. The card itself is only on the user page, since the hold covers all memory.
- **PG6 Projects with no chats** (pending Paril, M4-P3 (a)). The user page lists each project from `memory.scopes` (M4 RD2) that has memories or deleted memories and no group in the sidebar. Each shows its folder name and path and opens its page. One with no readable record shows PG-9 and its id. `more` shows PG-10. With none, the section is absent.
- **PG7 A project with no chats** has no sidebar group. Its page works as any other, and takes its name from PG6's entry.

## Loading and reading (LD), M5a

- **LD1 Order.** A page opens with `memory.getStatus` (M4 ST3). When memory is `ok` or `held` it then reads what it shows:

  | Page | Reads |
  |---|---|
  | list | `memory.graph`; on the user page also `memory.scopes` |
  | memory | `memory.graph` of its scope (for the titles of links), `memory.node`, `memory.history` |
  | older version | `memory.graph`, `memory.version` |
  | deleted list | `memory.deleted` |

- **LD2 After the first paint,** never before (M4 CC1, CN1; A11):
  - a project's list asks `memory.checkCodeRefs` with no `id`, only if some memory has a code reference;
  - a memory's page asks it with its `id`, only if that memory has one;
  - both ask `memory.counts` for the page's scope, and a project's list also for the user scope if it shows any memory from there.
- **LD3 One commit** (M4 RD1). If two of LD1's answers carry different commits, the page reads them again. After 3 tries it shows LD-4.
- **LD4 A change elsewhere.** On a `memory.status` with another commit, the open page reads again in place. Opened branches, the filter, scroll and focus stay. The old content stays on screen until the new answers are in. If the open memory was deleted, the page shows LD-6 with a link to its entry in the deleted list. Drafts follow FM7.
- **LD5 Leaving a page** sends `memory.cancelCheck` for its running checks (M4 CC5). Answers that arrive later are dropped.
- **LD6 Disconnected.** What is on screen stays, every button that sends is disabled, and the app's "Reconnecting" banner shows as today. On reconnect the page starts again at LD1.
- **LD7 What each screen shows.** "Try again" repeats the read that failed.

  | State | List | Memory, version | Deleted list |
  |---|---|---|---|
  | loading, first time | LD-1 | LD-1 | LD-1 |
  | `starting` | LD-2; goes on by itself at the next `memory.status` | the same | the same |
  | `ok`, empty | LD-7 or LD-8, with Add (M5b) | n/a | DL-2 |
  | `held` | the last accepted memory, with HC or SN3 above it | the same, with SN3 | the same, with SN3 |
  | `held`, nothing accepted yet | HC alone; on a project page SN3 alone | LD-6 | DL-2 |
  | `unavailable` | UN, or SN3 on a project page; no list | SN3 | SN3 |
  | `notReady` or `busy` | LD-3, Try again | the same | the same |
  | `unknownMemory`, `unknownVersion` | n/a | LD-6 | n/a |
  | `deletedMemory` | n/a | opens the deleted list at that entry (P-S23) | n/a |
  | `unknownProject` | LD-9 | LD-9 | LD-9 |
  | a list cut by `more` | PG-10 for projects | ND-12 for links, ND-19 for history | DL-3 |
  | anything else | PB5's line, Try again | the same | the same |

- **LD8 Writes are off** (A5). While memory isn't `ok`, while disconnected, and while a write from this window is running, every button that writes is disabled. The reason is a visible line at the top of the page (SN3, or LD-10 for a running write), and each disabled button refers to that line (`aria-describedby`). The exceptions are HC's and UN's own buttons.

## The badge and the chat notices (SN), M5a

- **SN1 The badge** (Q20, P2, M4 ST4) sits on the "Memory" button: SN-1 while `held`, SN-2 while `unavailable`, git missing or too old included. `ok` and `starting` have none. It is text, not colour alone, and part of the button's accessible name.
- **SN2 While held,** "Memory" opens with the card first (P2 (a)).
- **SN3 On every other memory page,** one line says memory was changed outside svapna, or isn't working, with a button that opens the user page. It also says that nothing can be saved until then.
- **SN4 In a chat with no task yet** (P2 (a)), a one-line notice above the composer follows M4 ST2: SN-5 while `held`, SN-6 while `unavailable`. It goes away when memory is `ok`.
- **SN5 At the task that met it.** The app asks `memory.chatNotices` when it opens a chat, and when a new task starts in the open chat (M4 CN4). Each notice shows as one quiet line under the message that started its task: SN-7 or SN-8. It is in the past tense and stays after the hold ends, since it says how that task ran. For this, `chat.ts` keeps the task id on the row it already marks as a task's start. A notice for a task with no row on screen is ignored. A failed read shows nothing.
- **SN6 Git missing or too old:** no chat notice of either kind and no announcement (P2's exception). `starting` has none either.
- **SN7 Both notices** have one button, "Open Memory". They can't be dismissed: SN4's ends with its cause, and SN5's is a record.

## The list (TR), M5a

- **TR1 A tree from the top** (deep dive 8). The app builds it from M4 RD3's answer. The top level is `root`'s links in order; under each memory are its `open` links in order. `conflicts` links show only on a memory's page. Everything starts closed. There is no "open all": a memory can show under many parents, so a fully opened tree has no bound.
- **TR2 Linked twice.** A memory with more than one `open` parent in the tree shows under each, marked TR-6. A branch stops at a memory that is already above it: that row is marked TR-7, can be opened as a page, and has nothing under it (A19).
- **TR3 A row** shows the title (a button that opens the page) and its marks: the kind, "All projects" on a project's page for a user memory, pinned, protected, shared, and out of date. It is out of date when any of its code references is `stale` (M4 CC2). While the check runs, or if it fails, TR8 says so once for the list, and no row is marked.
- **TR4 The filter** (deep dive 8). A box over titles, matching any part, ignoring case. While it holds text, the tree gives way to a flat list of the matching memories, each once, in title order, user memories included on a project page. The count is announced (KB5). No match shows TR-10. It searches titles only (Q12 (a)), and its label says so. Escape in the box clears it.
- **TR5 Every memory can be reached:** M2 refuses one that isn't linked from the top (M2 LK5), so the tree needs no "other" section.
- **TR6 Use** (Q16). With `memory.counts`, each row adds how many of the last finished tasks opened it and how many declared it, and one line above the list says how many tasks were counted (TR-11). A memory not in the answer shows zeros. For a user memory the numbers cover all projects, and its row says so. No flag, colour or advice. While loading or after a failure the numbers are absent, and nothing else changes.
- **TR7 Buttons above the list:** Deleted memories (DL), and from M5b Add a memory (FM), Arrange the top level (LN1) and Group under a new heading (LN4).
- **TR8 The code check's line,** on a project's list only: TR-12 while it runs, nothing when it is done, TR-13 if it didn't finish, with Check again.

## A memory's page (ND), M5a

- **ND1 Contents,** in order: title, marks as in TR3, summary, when to open it, text, links, code references, use, evidence, history, details. "Every header field" (deep dive 8) means each of M4's `MemoryNode` fields is on the page.
- **ND2 Text.** The body is drawn as ES5 says, with a switch between "Formatted" and "As written". An empty one shows ND-5.
- **ND3 Links.** "Leads to" lists `open` links, "May conflict with" lists `conflicts` links, both by title. "Linked from" lists `linkedFrom` with its relation, and each project's name when it is another scope (A16). A root shows as "Top level". Each opens that memory, in its own scope's page. `linkedFromMore` shows ND-12.
- **ND4 Code references.** Each shows its path, symbol, branch and the first 7 characters of its commit, with a copy button for the path (P2.6 W4; the window opens no file). Beneath is its state from the page's check, in ND-20 to ND-31's words:
  - out of date (`stale`): the file or the name is gone at the branch it was checked on, which is named;
  - the recorded commit isn't in this checkout (`commitGone`): its own line, with or without the first;
  - not checked, with the cause;
  - otherwise "Found", with the branch.

  While the check runs each says ND-20. Nothing here blocks or changes anything (A11, M4 CC3).
- **ND5 Use.** The four counts of M4 CN1 as one line (ND-13), under TR6's rules.
- **ND6 History** (Q23). One line per version, newest first: the time, what happened (ND7a) and who. `present` versions open; `removed` and `unreadable` ones don't, and say so.
- **ND7 An older version** shows ND1's fields from `memory.version`, under ND-17 with its time. It has no history, use, check or "Linked from". A link whose target is gone shows as ND-18 with no title. A version marked `outside` also says it was not written by svapna, and opens "As written". From M5b it has Restore (DR5).
- **ND7a What happened.** The words come from `actor`, `action`, `outside`, `state` and the next older version. They must never say the user did something to this memory when the commit was about another one: a heading's file also changes when a memory is added, restored or deleted under it.

  | Case | Words |
  |---|---|
  | `outside` | ND-40, or ND-41 when `removed` |
  | `create`, the oldest version and `more` is false | ND-42 |
  | `create`, otherwise | ND-43 |
  | `edit`, `pin`, `relink` | ND-44, ND-45, ND-46 |
  | `delete`, `removed` | ND-47 |
  | `delete`, `present` | ND-48 |
  | `restore`, and the next older version is `removed` | ND-49 |
  | `restore`, otherwise | ND-50, which names both possibilities (For M4, item 2) |
  | any other action, or an actor other than `user` | ND-51 |

- **ND8 Evidence** lists date, source and snippet. V2.4 writes none, so the section is absent unless there is some.
- **ND9 Details,** closed at first: id, scope, kind, author, model and dream logic when present, created, updated, protected. Protected has one line that says what it means (ND-16; A15).
- **ND10 Buttons,** from M5b: Edit, Pin or Unpin, Move, Change links, Add a memory under this, Group under a new heading (when it has `open` links), Delete.

## Deleted memories (DL), M5a

- **DL1 The list** (A19) is `memory.deleted`: title and date, newest first. Each opens an entry.
- **DL2 An entry** shows the title, the date and the memory's history (M4 RD5 works for a deleted memory). Its `present` versions open as ND7. From M5b it has Restore.
- **DL3 Opened by a link** (P-S23). The list opens at that entry, focused and expanded. If the list was cut and doesn't hold it, the app asks for that one with `id`. If there is none, LD-6 shows.
- **DL4 It says** that deleted text stays in the memory history on this PC (DL-4; Q22 (a)).

## A change made outside svapna (HC), M5a

- **HC1 The card** leads the user page while `held`. Its first lines say that memory was changed outside svapna, that the text below was not written by svapna (M4 DI6), that tasks use memory as it was before, and that nothing can be saved until the user decides. Buttons only, not accented (O9 H5).
- **HC2 The list** is `memory.outsideChange` (M4 OC1), grouped by scope: added, removed or changed, what it is (a memory, the top level, a deleted entry, a set-aside memory), and its title, or its path when it has none. Below it, under its own label, are the `unexpected` files: path only.
- **HC3 Nothing left out is hidden** (M4 DI6). `more` and `unexpectedMore` show how many are missing. `capped` shows HC-12: the change is too large to show in full and can only be undone. The daemon's cap name isn't shown.
- **HC4 One file's change** opens in place from `memory.outsideFile`, read when opened (M4 OC3). It uses the diff rows of the script view: `+` and `-` in text, not colour alone, plain text, scrolling in its own box. `cut`, `binary` and `lineEndingsOnly` each show their line. `staleChange` follows HC8, and any other failure shows LD-3 in that row.
- **HC5 The problems** (P-S18; M4 OC5). After the list is on screen, the card sends `memory.checkOutside` and says it is checking. Then:
  - none: HC-15;
  - problems: HC-16 and the list, in PB's words, each with the file it is about;
  - the check itself failed: HC-17, with Check this change again.
- **HC6 Accept** sends `memory.acknowledge` with the `live` the card was drawn from (A4). It is disabled while the list is loading, while HC5's check runs, when `canAcknowledge` is false, when the list couldn't be read, is `capped` or has `unexpected` files, and while HC5 shows problems. In each case a line says why (VD2). If the check itself failed, Accept is enabled: the daemon checks again anyway. `checkFailed` shows its problems as in HC5.
- **HC7 Undo** sends `memory.revert` with the same `live` whenever `canRevert` is true, whatever else failed to load. It needs no second press (VD3): the line above the button says what it does, and that the changed version is kept in the memory history (Q22 (a)).
- **HC8 It moved again.** On `staleChange`, or a `memory.status` with another `live`, the card reads itself again and says so (HC-21). It never sends the press again by itself. If the hold ended, the page shows the list, and HC-22 is announced.
- **HC9 Nothing to show.** With `live` `absent` or `foreign`, HC-13 or HC-14 takes the place of the list, and only Undo is offered. If the list couldn't be read in time, HC-11 shows with Try again, and Undo stays.
- **HC10 Nothing accepted yet** (no `last`): HC-5 replaces the line about how tasks run. There is no Undo. Accept is offered by HC6's rules, and Start memory fresh by UN4's.

## Memory isn't working (UN), M5a

- **UN1 What it says.** While `unavailable`, the user page leads with UN-1, one line for `reason.kind`, and UN-2: chats still work, without memory.

  | `reason.kind` | Words | Also |
  |---|---|---|
  | `gitMissing`, `gitTooOld` | UN-3, UN-4 | no Start fresh (M1 B1) |
  | `guardFailed` | UN-5 | the log button |
  | `repoMissing` | UN-6 | |
  | `newerFormat` | UN-7 | `path`, with a copy button |
  | `corruptObject` | UN-8 | the log button |
  | `readerFailed` | UN-9 | the log button |
  | `startCheckFailed` | UN-10 | `problems` in PB's words, by path, since they have no titles (M4 ST1), and `more` |
  | `ioFailed` | UN-11 | the log button |
  | anything else | UN-12 | the log button |

  The check's name in `guardFailed` isn't shown (O9 E5). The log button is today's `openDiagnosticsLog`.
- **UN2 Check again** (M1-P4 (a)) sends `memory.recheck`. It is always offered here. While it runs it reads UN-14. If memory still isn't `ok`, the page shows the new reason and UN-15.
- **UN3 When it works again** the page shows the list, and UN-16 is announced.
- **UN4 Start memory fresh** shows when `canStartFresh` is true. It opens a dialog (UN-18 to UN-20) that says all memory, for every project, is set aside; that svapna starts with an empty one; and where the old files go: a `memory.broken-` folder in svapna's data folder, whose path is shown. Cancel comes first and has focus. The other button sends `memory.startFresh`.
- **UN5 If it fails.** `notAllowed` closes the dialog and shows the page as it now is. A failure inside svapna shows UN-21 in the dialog, and the user can press again (M1 B5).

## Showing text from memory (ES), M5a

These build M4's DI rules (P-S15, P-S18). ES2, ES4 and ES5's third point go past their words; see For M4, items 4 and 5.

- **ES1 Everything from memory is escaped** (M4 DI1) with `Escaped`: titles, summaries, hints, text, snippets, paths, symbols, branches, history, diff lines, problem fields, project names and paths, models, the divider's titles. In a `title` attribute, an accessible name or an announcement, the same marks come as plain text, through one function moved from `AutoNotice.tsx` to `escape.ts`.
- **ES2 One-line values** also show a line break and a tab as marks. `escapePieces` leaves both alone, which is right for text and a diff, but in a title from an outside change it would join two lines unseen. A list row is one line.
- **ES3 Long values.** A title, path or name of more than 200 characters is cut by `capText` in a list, a dialog or a notice, and is whole on the memory's page or in its diff.
- **ES4 Plain text, except the body** (M4 DI3). No component outside ES5 takes text from memory and draws Markdown.
- **ES5 The body, formatted** (M4 DI2), is a component of its own beside `MarkdownText`:
  - **No way out:** links, autolinks and images draw as their text followed by their address, as plain text. There is no `a`, no `img`, no click handler and nothing fetched.
  - **Escaped twice:** the source before parsing, and every piece of text after it. Markdown turns `&#8238;` into a real control character after the first pass, so one pass isn't enough.
  - **Nothing hidden:** the agent reads the body as written, so the page must not drop any of it unsaid. Raw HTML, comments included, shows as text (no `skipHtml`). Addresses aren't filtered. If the body has anything a formatted view leaves out (a link or footnote definition, a link or image title, a code block's info line), it opens "As written", and the switch says why (ND-4).
- **ES6 As written** is the escaped body in a monospace block, line breaks kept.
- **ES7 Inputs** hold the raw text. When a value has a character ES1 marks, the escaped value shows under the box (M4 DI4; O9 E3), and ES2 applies to one-line boxes.
- **ES8 Text does nothing** (M4 DI5). No value from memory becomes a class name, an address, a key or a command. Links between memories use ids.

## Keyboard and screen readers (KB), M5a and M5b

- **KB1 The tree** follows the ARIA tree pattern: `tree`, `treeitem`, `group`, `aria-expanded`, `aria-level`. One row is in the Tab order. Up and Down move, Right opens a branch or goes in, Left closes it or goes to the parent, Home and End go to the ends, Enter opens the page. An opened branch shows every child, so `aria-setsize` isn't needed. A row's accessible name is its title, marks and counts, in the order shown.
- **KB2 Focus on a page.** Opening a page moves focus to its heading. Back returns it to the row or link that opened the page, or to the heading if that is gone. A re-read (LD4) never moves focus, unless the focused thing is gone; then it goes to the heading. `fallbackFocus` in `Cards.tsx` gains the open memory page's heading, for when there is no composer.
- **KB3 Dialogs** are `Card`s: focus goes in and comes back, Escape closes, and the safe button comes first with focus. Enter presses only a focused button (P2.6 T4).
- **KB4 Escape** on a page does nothing, except in the filter (TR4). It never throws away typed text. No chat shows here, so it stops no answer.
- **KB5 Announced politely:** a page's result once loaded ("<n> memories"), the filter's count, "Saved", the end of a check, and a change to `held`, `unavailable` (but SN6) or back to `ok`. **Announced at once:** every error line the page shows, through the `errors` map of `Live.tsx`. A list of problems is announced as its count, and focus goes to the first one.
- **KB6 Not by colour alone.** Every mark, badge and diff line has words or a sign. Each input has a visible label, its counter and error are tied to it (`aria-describedby`, `aria-invalid`), and choices are real radio buttons and checkboxes in a named group.
- **KB7 No new shortcut.** Ctrl+N, Ctrl+Shift+N and Ctrl+J work as today and leave the page. Drafts are kept (FM6).
- **KB8 Narrow windows.** At the smallest window the app allows, and at 200% text size, the page scrolls down only. Long words and paths wrap; a diff and an "as written" block scroll in their own box.

## Adding and editing (FM), M5b

- **FM1 One form** serves Add, Edit and Restore. Fields: title, summary, when to open it, text, code references (project memories only, M2 CR1), and pinned. Links aren't in it (LN): the form sends them back as read, as M4 OP2 asks for every value.
- **FM2 Adding** (Q1). The form also has:
  - **Where:** on a project's page, "This project" (chosen at first, Q6 (a)) or "All projects". On the user page it is always the latter, and says so.
  - **Under:** the parent, from a picker (LN6) over that scope, "Top level" at first, or the memory whose page the button was on. Changing Where resets it.
  - **Kind:** one of M1 F4's four by its label, with a line on what each is for. At first "Preference" for all projects and "Convention" for a project (VD4). All four are offered in both: nothing decided ties a kind to a scope.

  Save sends `memory.create` and opens the new memory's page.
- **FM3 Editing** shows kind and scope as text, since neither can change (M4 OP2). Save sends `memory.edit` and goes back to the memory's page, read again, so the user sees the stored text (M4 NT5).
- **FM4 Code references.** Each has path, name in the file (optional), branch (optional) and commit. "Add a reference" asks `memory.head` and fills in the branch and commit (Q10, Q11); the user types the path and the name. `noHead` and `noCommits` show their line, and the user can type the two. At most 10, then the button is off, with a line. Each has Remove.
- **FM5 While typing.** Each text box shows its count against M2 SZ1's limit, in characters, the text in bytes. Over a limit the count says so, but Save stays on: the daemon decides, after cleaning the text (M4 NT). Save is off while the title, summary or hint is blank, while nothing has changed, under LD8, and over 64 KiB in all, which M4 WT4 would refuse without a reason (FM-21). The limits come from generated constants (For M4, item 6).
- **FM6 Drafts** (as O9 S7). A draft lives in memory with the commit and the stored values it started from, one per memory, one per scope for Add, until it is saved, discarded or the app closes. Leaving the page keeps it, and the memory's page and row show "Unsaved changes". "Discard changes" drops it at once.
- **FM7 Memory moved while a draft is open** (R20, P-S20). On `staleBase`, or a `memory.status` with a new commit, the app reads the memory again and compares it with the values the draft started from:
  - **this memory didn't change:** the draft takes the new commit, quietly. After a `staleBase`, FM-14 says to press Save again;
  - **it changed:** FM-15, with the stored value shown under each field that differs. "Reload" replaces the draft with the stored text. "Keep my text" keeps it and takes the new commit. Save is off until one is pressed;
  - **it was deleted:** FM-16. The text stays to be copied, and Save is off;
  - **a new or restored memory whose parent is gone:** the parent goes back to "Top level", with FM-17.

  Nothing is ever saved again by itself, and the user's text is never replaced without a press.
- **FM8 While saving** the fields are locked and the button reads FM-12. A save can take over 30 seconds (M4 WR3). Leaving the page is fine: the answer goes to the draft, and FM-13 or the error is announced.
- **FM9 A lost answer.** If the connection drops during a save, the draft stays. After the reconnect an edit is compared as in FM7, and one that matches the stored text counts as saved. For any other write the app can't tell, so FM-18 asks the user to look before doing it again.

## When memory refuses (PB), M5b, and M5a for HC and UN

- **PB1 Where a problem shows** (Q19; deep dive 8). `checkFailed` writes nothing, and the draft stays.
  - A problem with a `field` of this memory shows at that field; one with an `index`, at that item.
  - Any other shows above Save. If it is about another memory or a root, it names it by title, else by path, with a link to open it.
  - `more` shows PB-60.
- **PB2 Words per code** are PB-1 to PB-42 in the appendix. A code the app doesn't know shows PB-59, without the raw name (O9 E5; For M4, item 3).
- **PB3 A way out, next to the problem:**
  - a refused code reference: "Remove this reference" (M2-P1 (a), M4 CC7);
  - a full top level or heading: "Group under a new heading" (LN4; Q9), which keeps the draft;
  - a repeated title: the other memory, as a link.
- **PB4 A secret** names the variable or "a private key", never a value (M2 SE1). It also says that an older saved version isn't changed by fixing this one (PB-30).
- **PB5 Words per refusal.** Each M4 ER2 reason has one line. A reason or code the app doesn't know, -32603 and a malformed request show PB-80. `requestErrorCopy` falls back to the daemon's `message`, so memory methods don't use it for these.

  | Reason | What the app does |
  |---|---|
  | `held`, `unavailable` | takes the status that came with it; LD8 |
  | `notReady`, `busy` | LD-3; for a write PB-81, nothing was saved |
  | `shuttingDown` | today's line |
  | `staleBase` | FM7 for a form; LN5 and DR6 for the rest |
  | `staleView` | reads the page again, then asks for the check again |
  | `staleChange`, `notHeld`, `noLast`, `notAllowed` | shows the page as it now is (HC8, UN5) |
  | `unknownMemory`, `deletedMemory`, `unknownVersion`, `unknownPath` | LD7; for a write FM-16 or HC8 |
  | `badParent` | PB-82, at the parent |
  | `badEntries` | PB-83, and the list is read again |
  | `badBody` | PB-84, at the text |
  | `wouldOrphan` | DR3's dialog, read again |
  | `tooManyChanges` | PB-85 |
  | `checkFailed` | PB1; HC5 on the card |
  | `outsideUnreadable`, `outsideNewer` | PB-86, PB-87 on the card, with the path |
  | `secretsUnavailable` | PB-88 |
  | `noHead`, `noCommits` | FM4 |
  | `cancelled` | nothing |

## Links, moving and grouping (LN), M5b

- **LN1 Change links** edits one memory's own list, or the top level's ("Arrange the top level"). Each entry has Move up, Move down and Remove; "Add a link" opens the picker (LN6). A memory's list also has a second part, "May conflict with". The top level has no conflicts (M2 LK4). Save sends one `memory.relink` item with the whole list (M4 OP4).
- **LN2 Move** changes where a memory is listed, in its own scope. The form lists its parents there, each with Remove, and "List it somewhere else" opens the picker. At least one must stay. Save sends one `memory.relink` with an item per parent that changed. A new parent lists it last (M4 WR9).
- **LN3 A memory left with no way to it** isn't worked out in the window. The checker refuses, and PB1 names the memories (M2 LK5).
- **LN4 Group under a new heading** (Q9 add-on). The form lists the `open` links of the top level or of one heading as checkboxes, 1 to 20 of them, with a title, a summary and a hint for the new heading. Save sends `memory.group`. On a project's list, a user memory linked there can be chosen too.
- **LN5 Drafts and a moved base** follow FM6 to FM9. A link list is compared as one value.
- **LN6 The picker** is TR4's filter and flat list, with "Top level" first when a parent is asked for. It leaves out what can't be chosen: the memory itself, and links already there. For a project's links it offers the project's and the user's memories (`memory.graph` of both), and for a parent only the memory's own scope (M4 OP).

## Pin, delete and restore (DR), M5b

- **DR1 Pin and Unpin** send `memory.pin` at once, with no form.
- **DR2 Delete** first reads `memory.deletePreview`, then opens a dialog. Its words are Paril's, from Q22 (DR-1 and DR-2), exactly. Below them:
  - the links that will go (M4 OP6's `linkedFrom`, project names included), with `linkedFromMore`;
  - the memories that only this one leads to, if any, and DR3.

  Cancel comes first and has focus. Delete sends the preview's commit as `base`.
- **DR3 Memories that hang from it** (pending Paril, M4-P2 (a)). Two choices: "Keep them" (chosen at first), moved up under `keepUnder`, which is named; or "Delete them too", with their number. They are listed by title, with how many more when the list was cut. With `delete`, Q22's two lines stay and DR-8 adds that each can be restored on its own.
- **DR4 After a delete** the page goes back to the list, focus goes to its heading, and DR-9 is announced.
- **DR5 Restore** (Q23 (a)), from an older version or a deleted entry, reads `memory.restorePreview` and opens FM1's form filled with its draft:
  - DR-11 says which version it is, and that Save brings back this one memory;
  - `droppedLinks` are listed by title, or as DR-13 with none;
  - for a deleted memory, "Under" offers `parents` first and then the picker. The first of `parents` is chosen. With none, the user must choose.

  Save reads "Restore" and sends `memory.restore`. Problems show as PB1 says, so a repeated title or a dead reference can be fixed here (A19).
- **DR6 A moved base.** On `staleBase`, Pin shows FM-14 after a re-read. The delete dialog reads its preview again and says DR-10, and the choice goes back to "Keep them". The user presses again.

## The divider line (TL), M5c

- **TL1 The line** (Q25 (a)). When `taskFinished.memories` is there (M3 DV1), the divider shows one quiet line under its check lines (O9 G10): the agent's label (O9 E2) and the titles, in order, each a link. `memoriesMore` shows TL-2. Older events have no field and no line.
- **TL2 A title** is the one the event holds, so a later edit doesn't change it (M3 DV2). With none, the link reads TL-3.
- **TL3 Opening.** The link opens that memory's page, in the user scope or the chat's project. Back returns to the chat, with focus on the link.
- **TL4 A deleted memory** opens the deleted list at its entry (P-S23; LD7). One that memory no longer knows, after a fresh start, shows LD-6.
- **TL5 While unavailable** the links are inert (P-S23): `aria-disabled`, still reachable by Tab, with the reason as their description and tooltip (TL-4). While `held` they work and show the last accepted memory.

## Methods each PR sends

| PR | Methods (M4) |
|---|---|
| M5a | `getStatus`, `scopes`, `graph`, `node`, `history`, `version`, `deleted`, `outsideChange`, `outsideFile`, `checkOutside`, `acknowledge`, `revert`, `startFresh`, `recheck`, `checkCodeRefs`, `cancelCheck` |
| M5b | `create`, `edit`, `pin`, `relink`, `group`, `deletePreview`, `delete`, `restorePreview`, `restore`, `head` |
| the PR after M4 PR3 | `counts`, `chatNotices` |

All are under `memory.`, and the app reads one notification, `memory.status`. A page never has more than 6 running at once, under M4 SV3's 8.

**State in the app** (a sketch, in memory only): `memory: { status, pages: { [scope]: { commit, graph, counts, refs } }, drafts: { [key]: { base, start, draft, error } }, write: { busy, error } }`, `chatNotices: { [chatId]: notices }`, and the `mainView` case of PG2.

## Not in M5

- Any safety rule beyond M4's DI (P-S15). ES asks M4 to widen three of them.
- A graph drawing, a search over memory text, a control for `immune` (Q11 (d)), changing a memory's kind or scope, removing a project's memory as a whole.
- "Delete forever", and taking all memory back to an earlier commit (Q22 (a), Q23 (a); P-S21).
- A list of memories the agent opened but didn't declare (Q25 (a)).
- The morning note and anything a dream writes (V2.5).

## Must nots

- **MX1** No memory method that changes anything is sent without a press in this window, and none is repeated by itself.
- **MX2** No text from memory is shown unescaped anywhere, in a name, a tooltip or an announcement included.
- **MX3** Nothing in memory text can be clicked, fetched or run.
- **MX4** No cut, dropped or unreadable part is hidden.
- **MX5** No accept is sent for a change whose list is still loading, couldn't be read or was `capped`.
- **MX6** No typed text is lost to a refusal, a moved base, a hold or a dropped connection.
- **MX7** No raw code, reason or check name is shown (O9 E5), and no string says "sandbox", "guarantee" or "proved" (P2.6 A14).
- **MX8** No page makes a model call.

## Acceptance checks

With vitest and the fake relay of `app/src/tests/harness.tsx`. No network, no model calls.

**M5a**
- **M5-A1 Ways in.** "Memory" opens the user page; a group's button opens its project. The badge follows ST2 through `ok`, `held`, `unavailable` and back, and no group has one. A project with memories and no chats is listed.
- **M5-A2 Every state** of LD7's table, for each page, the moved-commit retry and its end included. Checks and counts are asked only after the first paint, and leaving cancels them.
- **M5-A3 The tree.** A shared memory under both parents, a cycle's stop, a user memory in a project, the filter, and every key of KB1.
- **M5-A4 Escaping.** One fixture with bidi, zero-width, control, tag and line-break characters in a title, summary, hint, body, symbol, path, snippet, project path, diff line, problem title and divider title. Each shows its mark, in names and tooltips too. A body with a link, an autolink, an image, raw HTML, a comment, a `&#8238;`, an unused definition and a `javascript:` address draws no `a` or `img`, shows every one of them, and opens "As written".
- **M5-A5 A memory's page** shows every `MemoryNode` field; each ND4 state; each row of ND7a; an outside version.
- **M5-A6 The held card.** List, unexpected files, `capped`, `more`, each diff case, `absent`, `foreign` and no `last`. Accept is off in each HC6 case and sends the shown `live`. Undo works when every read failed. A moved change is read again and nothing is sent.
- **M5-A7 Not working.** Each reason's words, the two git reasons with a badge and no chat notice. Check again; Start fresh only after its dialog.
- **M5-A8 Chat notices** in a chat with no task, at the task that met the hold, after a reload, and after the hold ended.

**M5b**
- **M5-A9 Forms.** Create in both scopes, edit, restore of a version and of a deleted memory with and without parents. Each sends exactly M4's shape, links untouched. The delete dialog's first two lines equal Q22's text.
- **M5-A10 Problems.** Every code of M2 and M1 and every reason of M4 ER2 gives a plain line with no raw name, at the right field or item. Removing a refused reference lets the save through.
- **M5-A11 A moved base.** Each case of FM7, from `staleBase` and from `memory.status`. The typed text is there each time, and no second write is sent without a press.
- **M5-A12 Held or unavailable** turns every write button off, with its reason, and keeps an open draft.
- **M5-A13 Links.** Reorder, add, remove, move, group from the top level and from a heading; an orphan refused by name.

**M5c**
- **M5-A14 The line** with 1, 50 and more memories, a missing title, a deleted one, an unknown one, while held and while unavailable.

**Every PR:** the copy test of P2.6 A14 over the new strings, each string equal to the approved appendix, and before and after screenshots (`scripts/tests/ui-shots.ps1`).

## Contradictions and gaps in the sources

1. **The order of PRs.** The plan puts the chat notice in M5a and says M5a needs M4 PR1 and PR2. M4 puts `memory.chatNotices` in PR3, which waits for M3 PR2. So SN4 lands in M5a and SN5 later. P3 has no release before M5c, so no user sees the gap.
2. **Unknown codes.** M4 ER4 says one "shows with its name". O9 E5 says no raw code is ever shown. PB2 follows O9 E5.
3. **Escaping first** (M4 DI2) isn't enough for Markdown (ES5).
4. **"Reload"** (P-S20) and "keeps what the user typed" (M4 WR2) pull apart when the same memory changed. FM7 offers both.
5. **O9 E5's "no raw error"** and memory's log lines. UN1 gives the log button where the user could do nothing with the reason itself.
6. **"Links" under "Edit directly"** (deep dive 8). They have their own form, so a text edit never changes where a memory sits, and `protected` stays right (A15).
7. **Q22's dialog says "Delete this memory?"** also when others are deleted with it. DR3 adds a line and leaves the decided words alone.

### For M4

1. **ER4 drops details M5 has to word.** `MemoryProblem` has no field for M2's `tooMany { what }`, for the cause inside `codeRefNotFound`'s `Unchecked`, or for `duplicateId`'s paths. Until then PB uses general words.
2. **RD5 can't tell whose restore it was.** A `restore` commit also changes the parent's file, so the app can't say whether this memory was restored or one under it. A flag on each version, "this commit's action was about this memory", would settle it, for `create` too.
3. **ER4's last sentence but one** ("shows with its name") should go (gap 2).
4. **DI2 should say more:** escape after parsing as well as before, show raw HTML as text, and never leave a part of the body out unsaid (ES5). DI1 should say that a line break or tab in a one-line value is marked (ES2).
5. **OC1's titles have no limit.** An outside file can hold a title of up to 64 KiB, with line breaks. At 1,000 files that passes SV3's 4 MiB. Send a title only when it passes M2's one-line text rule and length limit, as M3 DV2 does; the path shows otherwise.
6. **M2's limits as generated constants,** as O1 P6 does for the settings page (FM5).
7. **`chatNotices` could move to PR2:** it needs only M3 PR1's start record (gap 1).
8. **`linkedFromMore`, `orphansMore`, `unexpectedMore` and ER5's `more`** should be stated as counts, and OP7's `count` as the whole number of orphans, cut or not (DR3).

## For Paril

The item stands alone. Until it is answered, the spec holds the proposed text.

**M5-P1. The words on the Memory page.**
- *Part of svapna:* everything the user reads about memory in the app: the Memory page, its forms and dialogs, the badge, the lines in a chat, and the list on a finished task.
- *Why it came up:* the app's copy is yours to approve. The appendix holds every string. Only the delete dialog's two sentences are decided (Q22). Three choices matter most, because they repeat everywhere:
  - what a memory, a heading and the four kinds are called ("Heading", "Preference", "Convention", "Pointer");
  - how an outside change is named ("Memory was changed outside svapna", with "Accept the change" and "Undo the change");
  - how the divider credits memories ("The agent says these memories helped:"), which is the agent's claim, not svapna's.
- *Options:*
  - (a) Approve the appendix as it is, with any edits you want, before M5a is built.
  - (b) Approve each PR's strings with its screenshots. You see them in place, and tests that pin the words change if you edit them.
- *Recommendation: (a),* with the screenshots of each PR as a second look. If you change an answer to M4-P1, M4-P2 or M4-P3, the strings marked "pending" change with it.

## For the reviewer

Engineering defaults. None contradicts a decided document.

| | Default | Why, and the alternative |
|---|---|---|
| VD1 | A third button in the group head (PG1) | P2 says "in its sidebar group". The alternative is a row above the chats, which takes a line in every group |
| VD2 | Accept is off while the check runs and while it shows problems (HC6) | The daemon would refuse anyway. The alternative lets the user press early and wait |
| VD3 | Undo and Accept take one press (HC7) | As `rules.acknowledge` does, and the undone version is kept. The alternative is a dialog on Undo |
| VD4 | The first kind by scope (FM2) | The alternative makes the user choose each time |
| VD5 | The app never retries a write (MX1, FM9) | A write whose answer was lost may have been made |
| VD6 | On a changed memory the user picks Reload or Keep my text (FM7) | Reload alone would lose typed text |
| VD7 | Save stays on over a limit (FM5) | M4 cleans the text first, so the window's count can be wrong at the edge |
| VD8 | Links in their own form (LN1, LN2) | Gap 6 |
| VD9 | 3 reads, then "Try again" (LD3) | Proposed number |
| VD10 | Titles cut at 200 characters in lists (ES3) | `capText`'s own number |
| VD11 | The body opens "As written" when formatting would hide something (ES5) | Always "As written" is simpler and harder to read |
| VD12 | Chat notices can't be dismissed (SN7) | Dismissing needs stored state |

## Settled by the reviewer

None yet: this is the first draft.

### Carried from earlier reviews (on Paril's veto list)

| Item | Where |
|---|---|
| R20 (a stale base is refused) | FM7, LN5, DR6 |
| R21 (what a delete offers) | DR3, M4-P2 |
| A4 (accept names the change shown) | HC6, HC8 |
| A5 (no writes while held or unavailable) | LD8, SN3 |
| A11 (references are checked when the view opens, and only warn) | LD2, ND4 |
| A15 (`protected` covers text only) | ND9, gap 6 |
| A16 (a user memory's links in every project) | ND3, DR2 |
| A19 (deleted list; dropped links; fixing before saving; the cycle stop) | TR2, DL, DR5 |
| P-S15 (M4 owns the safety of what M5 shows) | ES, For M4 |
| P-S18 (the escaping rule and its tests are M5a's; the card shows the problems) | ES, HC5, M5-A4 |
| P-S20 (a stale base offers a reload) | FM7 |
| P-S21 (Q22 (a) and Q23 (a) add no operation; Q19's problems are M5b's) | Not in M5, PB1 |
| P-S23 (a divider link to a deleted memory, or while unavailable) | TL4, TL5, DL3 |

## Appendix: proposed copy (M5-P1)

Every new string. `<...>` is filled in and escaped (ES1). " / " separates alternatives, " · " separate controls. A count of exactly 1 uses the singular. "Source" names a decided wording.

### Pages and loading

| Id | Where | Text | Source |
|---|---|---|---|
| PG-1 | Sidebar foot | Memory | P2 |
| PG-2 | Group head button | Memory for <name> | |
| PG-3 | Heading | Memory for all projects | deep dive 8 |
| PG-4 | Heading | Memory for <name> | |
| PG-5 | Under PG-3 | What svapna remembers in every project. A new task starts with the top level, and the agent can open the rest. | |
| PG-6 | Under PG-4 | What svapna remembers in this project. A new task starts with the top level, and the agent can open the rest. | |
| PG-7 | Button | Back | |
| PG-8 | Section, pending M4-P3 | Projects with no chats | |
| PG-9 | No record | A project svapna has no folder for | |
| PG-10 | Cut list | And <n> more projects. | |
| LD-1 | Loading | Loading memory… | |
| LD-2 | `starting` | svapna's memory is starting… | |
| LD-3 | `notReady`, `busy` | svapna couldn't read memory just now. | |
| LD-4 | Commit kept moving | Memory is changing too fast to show. | |
| LD-5 | Button | Try again | |
| LD-6 | Gone | This memory isn't there any more. · See it in deleted memories | |
| LD-7 | Empty, project | No memories in this project yet. | |
| LD-8 | Empty, all projects | No memories for all projects yet. | |
| LD-9 | `unknownProject` | svapna doesn't know this project any more. | |
| LD-10 | A write is running | Saving. Other changes wait until it's done. | |

### Badge and notices

| Id | Where | Text | Source |
|---|---|---|---|
| SN-1 | Badge, `held` | needs you | |
| SN-2 | Badge, `unavailable` | not working | |
| SN-3 | Other pages, `held` | Memory was changed outside svapna. svapna isn't using the change, and nothing can be saved until you decide. · See the change | Q20 |
| SN-4 | Other pages, `unavailable` | svapna's memory isn't working, so it can't be shown or changed. · See why | |
| SN-5 | New chat, `held` | Memory was changed outside svapna. Tasks don't use the change until you accept it. · Open Memory | Q20 |
| SN-6 | New chat, `unavailable` | svapna's memory isn't working. Tasks run without it. · Open Memory | |
| SN-7 | At a task, `held` | Memory had been changed outside svapna, so this task didn't use the change. · Open Memory | |
| SN-8 | At a task, `unavailable` | svapna's memory wasn't working, so this task ran without it. · Open Memory | |

### List

| Id | Where | Text | Source |
|---|---|---|---|
| TR-1 | Kinds | Heading · Preference · Convention · Pointer | Q5 |
| TR-2 | Mark, user memory | All projects | |
| TR-3 | Mark | Pinned | |
| TR-4 | Mark | Protected | |
| TR-5 | Mark | Out of date | |
| TR-6 | Mark | Shared | deep dive 8 |
| TR-7 | Cycle stop | Already shown above | |
| TR-8 | Filter label | Filter by title | |
| TR-9 | Filter count, announced | <n> memories | |
| TR-10 | No match | No title has "<text>". | |
| TR-11 | Counts | Use in the last <n> finished tasks. · opened <n>, declared <n> · in all projects | Q16 |
| TR-12 | Code check | Checking code references… | |
| TR-13 | Code check failed | Some code references couldn't be checked. · Check again | |
| TR-14 | Buttons | Add a memory · Arrange the top level · Group under a new heading · Deleted memories | Q9 |
| TR-15 | Mark, a draft | Unsaved changes | O9 S-35 |

### A memory

| Id | Where | Text | Source |
|---|---|---|---|
| ND-1 | Labels | Summary · When to open it · Text · Links · Code references · Use · Evidence · History · Details | |
| ND-2 | Switch | Formatted · As written | |
| ND-3 | On the switch, `outside` | Not written by svapna, so it's shown as written. | |
| ND-4 | On the switch | Formatting would hide part of this text, so it's shown as written. | |
| ND-5 | Empty body | No text. | |
| ND-6 | Link lists | Leads to · May conflict with · Linked from | Q7 |
| ND-7 | Root in a list | Top level | |
| ND-8 | No links | None. | |
| ND-9 | Code reference labels | File · Name in the file · Branch · Commit | |
| ND-12 | Cut list | And <n> more. | |
| ND-13 | Use | In the last <n> finished tasks: shown at the start in <n>, listed in <n>, opened in <n>, declared in <n>. | Q16 |
| ND-14 | Use, user memory | Counted in all projects. | |
| ND-15 | Details | Id · Where · Kind · Written by · Model · Dream version · Created · Changed · Protected | |
| ND-16 | Protected | You wrote or changed this memory's text, so dreams won't rewrite it. | A15 |
| ND-17 | Older version | This is how the memory was on <time>. | |
| ND-18 | Link target gone | A memory that isn't there any more | |
| ND-19 | Cut history | Older versions aren't listed. | |
| ND-20 | Reference state | Checking… | |
| ND-21 | Reference state | Found on <branch>. / Found at its commit. | |
| ND-22 | Stale, file | Out of date: this file isn't on <branch> any more. | Q11 |
| ND-23 | Stale, name | Out of date: <name> isn't in this file on <branch> any more. / Out of date: <name> isn't in this file. | Q11 |
| ND-24 | `commitGone` | The commit it was recorded at isn't in this checkout. | A11 |
| ND-25 | `noCheckout`, `mismatched` | Not checked: svapna doesn't know where this project's folder is now. | |
| ND-26 | `notGit` | Not checked: the project's folder isn't a git repository. | |
| ND-27 | `gitMissing`, `gitTooOld` | Not checked: git is missing or too old. | |
| ND-28 | `partialClone` | Not checked: the file isn't downloaded in this checkout. | |
| ND-29 | `noDefaultBranch` | Not checked: its branch is gone, and svapna found no main branch. | |
| ND-30 | `timedOut`, `cancelled`, `gitFailed`, `notCheckedYet`, unknown | Not checked this time. | |
| ND-31 | `invalid`, `commitMissing` | Can't be checked: the reference doesn't point to anything here. | |
| ND-40 | History | Changed outside svapna | |
| ND-41 | History | Removed outside svapna | |
| ND-42 | History | You added it | |
| ND-43 | History | You added or grouped memories under it | |
| ND-44 | History | You edited it | |
| ND-45 | History | You pinned or unpinned it | |
| ND-46 | History | You changed its links | |
| ND-47 | History | You deleted it | |
| ND-48 | History | Its links changed when you deleted another memory | |
| ND-49 | History | You restored it | |
| ND-50 | History | You restored it, or a memory under it | |
| ND-51 | History | Changed by svapna | |
| ND-52 | Can't be opened | This version can't be read. | |
| ND-53 | Buttons | Edit · Pin / Unpin · Move · Change links · Add a memory under this · Group under a new heading · Delete · Restore this version | |

### Deleted memories

| Id | Where | Text | Source |
|---|---|---|---|
| DL-1 | Heading | Deleted memories | |
| DL-2 | Empty | No deleted memories. | |
| DL-3 | Cut | Older ones aren't listed. | |
| DL-4 | Under the heading | svapna doesn't use these. Their text stays in the memory history on this PC, so you can restore them. | Q22 |
| DL-5 | Entry | Deleted <date> · Restore | |

### A change made outside svapna

| Id | Where | Text | Source |
|---|---|---|---|
| HC-1 | Heading | Memory was changed outside svapna | Q20 |
| HC-2 | First line | Something other than svapna changed the memory on this PC. svapna did not write the text below. | M4 DI6 |
| HC-3 | Second line | Until you decide, tasks use memory as it was before, and nothing can be saved. | A5 |
| HC-5 | Nothing accepted yet | svapna has no earlier memory to go back to. Until you decide, tasks run without memory. | M1 S4 |
| HC-6 | Change | Added · Removed · Changed | |
| HC-7 | What | memory · top level · deleted entry · set-aside memory | |
| HC-8 | Unexpected files | Files that don't belong in memory. svapna didn't read them. | |
| HC-9 | Cut lists | And <n> more changes. / And <n> more files. | |
| HC-10 | Loading | Reading the change… | |
| HC-11 | Not read in time | svapna couldn't read the change in time. You can try again, or undo it. | |
| HC-12 | `capped` | This change is too large to show in full, so it can only be undone. | |
| HC-13 | `absent` | svapna's memory no longer points to any version. You can undo this. | |
| HC-14 | `foreign` | svapna's memory points to something svapna can't read. You can undo this. | |
| HC-15 | Check passed | svapna checked this change and found no problems in its form. Read it before you accept it. | |
| HC-16 | Problems | svapna can't accept this change: | Q20 |
| HC-17 | Check failed | svapna couldn't finish checking this change. It checks again when you accept. · Check this change again | |
| HC-18 | Checking | Checking the change… | |
| HC-19 | Buttons | Accept the change · Undo the change | Q20 |
| HC-20 | Above Undo | Undo puts memory back as it was before. The changed version is kept in the memory history on this PC. | Q22 |
| HC-21 | Moved | Memory changed again. This is the change as it is now. | |
| HC-22 | Ended, announced | Change accepted. / Change undone. / The change is gone. | |
| HC-23 | Diff | Cut here: the change is longer than svapna shows. | |
| HC-24 | Diff | This isn't text, so svapna can't show it. | |
| HC-25 | Diff | Only the line endings changed. | |
| HC-26 | Accept is off, unexpected files | It has files that don't belong in memory, so it can only be undone. | |

### Memory isn't working

| Id | Where | Text | Source |
|---|---|---|---|
| UN-1 | Heading | svapna's memory isn't working | |
| UN-2 | Last line | Chats and tasks still work, without memory. | |
| UN-3 | `gitMissing` | svapna's memory needs git, and git isn't installed. Install it, then check again. | |
| UN-4 | `gitTooOld` | svapna's memory needs a newer git. Update it, then check again. | |
| UN-5 | `guardFailed` | svapna found something in its memory folder that it didn't put there, so it stopped using memory. | |
| UN-6 | `repoMissing` | The memory folder is missing from svapna's data folder. | |
| UN-7 | `newerFormat` | This memory was written by a newer version of svapna. Update svapna, then check again. | |
| UN-8 | `corruptObject` | Part of the memory is damaged, so svapna stopped using it. | |
| UN-9 | `readerFailed` | svapna couldn't read its memory. | |
| UN-10 | `startCheckFailed` | svapna checked its memory and found problems, so it isn't using it: | |
| UN-11 | `ioFailed` | svapna couldn't use its memory folder. Another program may have it open, or the disk may be full. | |
| UN-12 | Unknown | svapna can't use its memory right now. | |
| UN-13 | Buttons | Check again · Start memory fresh · Open the log | M1-P4 |
| UN-14 | Checking | Checking… | |
| UN-15 | Still not | It still isn't working. | |
| UN-16 | Works, announced | svapna's memory is working again. | |
| UN-18 | Dialog heading | Start memory fresh? | M1-P4 |
| UN-19 | Dialog | All memory, for every project, is set aside, and svapna starts with an empty one. The old files move to a new folder in <data folder>, with a name that starts with memory.broken-. svapna doesn't delete them, and can't load them again. | M1 B2, B7 |
| UN-20 | Dialog buttons | Cancel · Start fresh | |
| UN-21 | Failed | svapna couldn't move the old memory aside. Another program may have it open. Try again. | |

### Forms

| Id | Where | Text | Source |
|---|---|---|---|
| FM-1 | Headings | Add a memory · Edit <title> · Restore <title> | |
| FM-2 | Fields | Title · Summary · When to open it · Text · Code references · Pinned · Where · Under · Kind | |
| FM-3 | When to open it, help | Say when an agent should open this, for example "Before changing the database schema". | |
| FM-4 | Pinned, help | Dreams never move a pinned memory off the top level. | Q9 |
| FM-5 | Where | This project · All projects | Q6 |
| FM-6 | Kinds, help | Heading: groups other memories. · Preference: how you like things done. · Convention: how this project does things. · Pointer: where something is. | Q5 |
| FM-7 | Count | <n> of <limit> characters / <n> of <limit> bytes / <n> over the limit | |
| FM-8 | Reference buttons | Add a reference · Remove | |
| FM-9 | Reference help | The branch and commit come from the project's folder as it is now. | Q10 |
| FM-10 | `noHead`, `noCommits` | svapna couldn't read the project's branch and commit. / This project has no commits yet, so it can't be referenced. | |
| FM-11 | Buttons | Save · Discard changes · Restore · Cancel | O9 S-34 |
| FM-12 | In flight | Saving… | |
| FM-13 | Done, announced | Saved. | O9 S-36 |
| FM-14 | `staleBase`, not this memory | Memory changed somewhere else. Nothing here was affected. Press it again. | P-S20 |
| FM-15 | This memory changed | This memory was changed somewhere else since you opened it. The saved text is shown under yours. · Reload · Keep my text | P-S20 |
| FM-16 | Deleted meanwhile | This memory was deleted somewhere else, so this can't be saved. You can still copy your text. | |
| FM-17 | Parent gone | The memory you chose to put this under isn't there any more. It goes to the top level unless you pick another. | |
| FM-18 | Answer lost | The connection dropped while saving, so svapna can't tell if it worked. Look at the list before you do it again. | |
| FM-19 | Saved value | Saved now: <value> | |
| FM-20 | 10 references | A memory can have at most 10 code references. | |
| FM-21 | Over 64 KiB | This is far too long to save. | |

### Problems and refusals

`<where>` is "This memory", "The top level", or a title or path.

| Id | Code or reason | Text |
|---|---|---|
| PB-1 | `empty` | This can't be blank. |
| PB-2 | `tooLong` | Too long: <actual>, and the limit is <limit>. |
| PB-3 | `tooMany` | <where> has too many items: <actual>, and the limit is <limit>. |
| PB-4 | `badCharacter` | This has a hidden or control character memory doesn't store: <mark>. Remove it. |
| PB-5 | `duplicateTitle` | Another memory here already has this title: <title>. |
| PB-6 | `rootTooLarge` | The top level is full. Group some memories under a heading, move them lower, or shorten their titles and hints. |
| PB-7 | `openOutputTooLarge` | <where> is too long to open, counting the titles and hints of what it leads to. Shorten it or link fewer memories. |
| PB-8 | `orphan` | Nothing would lead to <title> any more. List it somewhere first. |
| PB-9 | `rootMissing`, `rootRemoved` | The top level is missing. |
| PB-10 | `linkTargetMissing`, `linkToTombstone`, `linkToBench` | <where> links to a memory that isn't there. |
| PB-11 | `linkToOtherProject` | <where> links to another project's memory. |
| PB-12 | `userLinksToProject` | A memory for all projects can't link to one project's memory. |
| PB-13 | `linkToRoot`, `selfLink`, `duplicateLink`, `rootLinkKind` | <where> has a link that isn't allowed or is there twice. |
| PB-20 | `codeRefNotFound`, commit | That commit isn't in this project's folder. |
| PB-21 | `codeRefNotFound`, path | That file isn't in the project at that commit. |
| PB-22 | `codeRefNotFound`, symbol | That name isn't in the file at that commit. |
| PB-23 | `codeRefNotFound`, symbol on a folder | A folder can't have a name in it. Leave the name out. |
| PB-24 | `codeRefNotFound`, unchecked | svapna couldn't check this reference, so it can't be saved. Remove it, or try again later. |
| PB-25 | `badRefPath` | Use a path inside the project, with "/" between folders. |
| PB-26 | `secretRefPath` | This file may hold secrets, so memory can't point to it. |
| PB-27 | `badRefCommit`, `badRefBranch` | That isn't a full commit id. / That isn't a branch name. |
| PB-28 | `duplicateRef`, `codeRefOnUserNode` | This reference is already here. / A memory for all projects can't point to code. |
| PB-29 | Button | Remove this reference |
| PB-30 | `secret` | This holds the value of <name>, or a private key. Memory never stores those. Take it out. An older saved version isn't changed by this. |
| PB-40 | `duplicateId`, `idVanished`, `idMoved`, `tombstoneMismatch`, `tombstoneChanged` | <where>: svapna's record of this memory was removed or changed by hand. |
| PB-41 | `wrongScope`, `foreignEvidence`, `evidenceMissing`, `userScopeNeedsUser`, `reservedField` | <where> has details svapna doesn't allow. |
| PB-42 | `notCanonical`, `invalidPath`, `tooLarge`, `unreadable`, `newerFormat` | <where> can't be read as a memory. |
| PB-59 | Unknown code | <where> has a problem this version of svapna can't describe. |
| PB-60 | `more`, `moreProblems` | And <n> more problems. |
| PB-61 | Heading of a list | Not saved. Fix this first: |
| PB-80 | Unknown, -32603 | Something went wrong in svapna's memory. Try again. |
| PB-81 | `notReady`, `busy` on a write | svapna's memory is busy, so nothing was saved. Try again in a moment. |
| PB-82 | `badParent` | Pick another place for this. |
| PB-83 | `badEntries` | The list changed. Pick the memories again. |
| PB-84 | `badBody` | The text can't start with a line "+++". |
| PB-85 | `tooManyChanges` | That is too many changes at once. Delete fewer memories at a time. |
| PB-86 | `outsideUnreadable` | svapna couldn't read this part of the change, so it can only be undone: <path> |
| PB-87 | `outsideNewer` | This part was written by a newer version of svapna: <path> |
| PB-88 | `secretsUnavailable` | svapna couldn't check the text for your keys, so nothing was saved. Try again. |

### Links, delete, restore and the divider

| Id | Where | Text | Source |
|---|---|---|---|
| LN-1 | Headings | Links of <title> · The top level · Move <title> · Group under a new heading | Q9 |
| LN-2 | Buttons | Add a link · Move up · Move down · Remove · List it somewhere else | O9 S-9 |
| LN-3 | Move, help | This memory is listed under: | |
| LN-4 | Last parent | It has to be listed somewhere. | |
| LN-5 | Group, help | Pick 1 to 20 memories. They move under the new heading together. | Q9 |
| LN-6 | Picker | Pick a memory | |
| DR-1 | Dialog heading | Delete this memory? | Q22, exact |
| DR-2 | Dialog | svapna stops using it, but its text stays in the memory history on this PC, so you can restore it. If it holds a password or key, change that password or key too. | Q22, exact |
| DR-3 | Links that go | These links to it go too: | deep dive 8 |
| DR-4 | Hanging memories, pending M4-P2 | Only this memory leads to these: | R21 |
| DR-5 | Choice, pending M4-P2 | Keep them, moved up under <title> | R21 |
| DR-6 | Choice, pending M4-P2 | Delete them too (<n>) | R21 |
| DR-7 | Buttons | Cancel · Delete | |
| DR-8 | With DR-6 | Each can be restored on its own. | Q23 |
| DR-9 | Done, announced | Deleted. | |
| DR-10 | Preview changed | Memory changed somewhere else. Check this again. | |
| DR-11 | Restore form | This is the version from <time>. Restoring brings back only this memory. | Q23 |
| DR-12 | Dropped links | These links are left out, because the memories aren't there any more: | A19 |
| DR-13 | Dropped, no title | A memory svapna has no title for | |
| TL-1 | Divider | The agent says these memories helped: | Q25 |
| TL-2 | Divider, cut | and <n> more | |
| TL-3 | No title | a memory | |
| TL-4 | Inert link | svapna's memory isn't working, so this can't be opened. | P-S23 |
