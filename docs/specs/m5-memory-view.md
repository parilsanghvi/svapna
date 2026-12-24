# Spec M5: the Memory page in the app

**Status:** planner draft, reviewed by Fable on 19 Dec 2026, with Antigravity's findings triaged by Fable. Fable also ruled on the test agent's questions (SQ1 to SQ51). Every settled item is applied and is on Paril's veto list. Base: `289749c` (M4's planner draft); M4's reviewed text is applied in its own branch, and this spec uses its names. Paril decided M5-P1 (the copy) and M4-P1 to M4-P3 on 19 Dec, each as recommended (a). The page's picture and job walk were reviewed on 23 Dec by an agent that drew neither, and Fable ruled on what they change ("The picture", below); that is on his veto list too. No question is open. His answers are not a review of this spec's content. Plain "Qn" means the deep dive's questions, and plain "Rn" and "An" its settled items. Ids from other specs carry their spec's name: "M4 RD3", "O9 S7", "P2.6 P2". "M5-n", "AG-M5-n", "M4-n" and "S-n" are review findings ("Settled by the reviewer").

**Package:** M5 of V2.4 (issue #140), in the [package plan](../plans/v2.4-packages.md). **Decided design:** [memory.md](../deep-dives/memory.md) sections 8 to 10; Paril's Q1, Q5, Q6, Q20 (18 Dec), Q9 with its add-on, Q11, Q16, Q19, Q21, Q22, Q23, Q25, P2 with its exception, P3, M1-P4, M2-P1 (19 Dec). **Settled items built on:** R20, R21; A4, A5, A11, A15, A16, A19; P-S15, P-S18, P-S20, P-S21, P-S23 (on Paril's veto list). **Builds on:** [M4](m4-memory-daemon.md), M3 (`m3-memory-wake.md`, DV), M2 (`m2-memory-checker.md`, the problem codes), O9 (`o9-app.md`, the settings page, the sidebar group and the divider), P1.6 (the store, the live regions) and P2.6 (escaping, cards, copy).

## What this package delivers

**The user can see memory.** A "Memory" page for all projects and one page per project: the tree, each memory in full, its history, its code references and how often tasks used it.

**The user can change memory.** Create, edit, delete, restore, pin, move, link and group.

**The user knows when memory needs them.** A badge on the sidebar, a line in the chat, a card for a change made outside svapna, and a page that says why memory isn't working.

**The chat says what memory helped.** The task divider lists the memories the agent declared.

**PRs** (plan, M5):
- **M5a, inspect and status:** PG, LD, SN, TR, ND, DL, HC, UN, ES, KB, without the use counts and the notice at a task. Needs M4 PR1 and PR2, and O9a.
- **M5b, edit:** FM, PB, LN, DR. Needs M5a.
- **M5c, the divider line, use counts and task notices:** TL, TR6, ND5, SN5. Needs M5a, M3 PR3, M4 PR3 and O9c.

P3 allows no release before M5c, so nothing ships without the counts and notices (AG-M5-11; gap 1).

## The picture and the job walk

Drawn before any code, on 23 Dec 2026, for every state at 1000x700 and at the worst case: 720x480 with 200% text, the longest titles, a tree eight levels deep, 200 links to one memory, 1,000 changed files. Before each PR opens, an agent that didn't write the code compares the real screens with the picture.

**The job:** see what svapna remembers, fix or remove what is wrong, and decide about a change svapna didn't make.

1. **Way in.** PG1's two buttons, "Open Memory" in a chat (SN7) and a title on a finished task (TL3). In a narrow window the sidebar is one press away.
2. **Way out.** Back, at the top left, returns to the page this one was opened from, as it was left (PG3). Esc does the same, with KB4's exceptions.
3. **Presses.** Read a memory: 2, plus one for each closed branch above it. Correct one: 4. Add one: 3. Delete one: 5. Undo an outside change: 3. Accept one: 2, plus one press for each 1,000 changed files after the first, but the button comes after the last change, so a long change is scrolled first, on purpose; HC-33 does that in one press.
4. **Typing not saved.** Leaving a form any way keeps its draft, marked and listed as FM6 says.
5. **Worst case.** Nothing scrolls sideways, but a code block or a table inside formatted text, in its own box; every button wraps instead of leaving its row, and Save, Undo and Check again stay in view. At least 180 px of the window's height stays for the content between the fixed parts.

**How the pages are laid out:**
- **LO1 One column.** The header (Back and the heading), the content and the bottom bar share their left and right edges. Only the content scrolls. One primary button per screen. It keeps that style while it is off, or while memory is held or not working: off is shown by the app's ordinary look for a disabled button, and the reason by LD8's line. Accept and Undo are plain on the page (O9 H5). In the undo dialog, "Undo the change" is the dialog's primary button; Cancel still comes first and has focus. Red is only on the button that deletes, or starts fresh, inside its dialog.
- **LO2 The bottom bar** holds the form's Save with Discard changes at the far end, Undo with HC-20 above it, or UN's buttons. With nothing accepted yet, Start memory fresh takes Undo's place. Its group has a name for screen readers: the card's or the form's heading.
- **LO3 A row in the list** (TR3) has the title at the left. Only "Out of date" and "Unsaved changes" have an edge. The other marks and the counts are quiet text at the right, or under a long title.
- **LO4 The tree's indent** takes small steps after the sixth level, so each level still looks lower than the one above.
- **LO5 Long lists** on a memory's page (Leads to, Linked from, History) show 10, then Show more (HC-9b). The two lists in the delete dialog show 3 each, so the choice under them stays in view, with ND-12's count of the rest beside Show more. That count is only what the press reveals; if the daemon left some out too, ND-12 shows after the opened list. The same holds wherever a list is cut with Show more on this page: a memory's lists (ND-12), the problems in HC5 and UN1 (PB-60) and the unexpected files (HC-9). The count beside Show more is only what the press reveals, and the daemon's `more` shows with the same string after the opened list. The one exception is the list of changes: its Show more reads the next part, so HC-9 beside it is the daemon's `more` (HC3).
- **LO6 Forms** start with what the user writes, then where it goes: title, summary, when to open it, text, Where, Under, Kind, code references, Pinned. Summary and When to open it grow with their text. The scope's name is under the heading: the project's name, or TR-2 for the user scope.
- **LO7 A low window,** under 600 px: a page's title and marks scroll with it and only Back stays (with ND-17 on an older version), HC-20 is left out of the bar, since HC-28 says the same, and a dialog's heading scrolls with the rest. The dialog keeps its accessible name.
- **LO8 Dialogs** are 31.43rem wide, at most the window less its margins, so they grow with the text size.

## Where it lives

- `app/src/ui`: a new `MemoryView.tsx` and its parts (tree, memory page, held card, forms). `Chrome.tsx`: the two ways in and the badge. `Tasks.tsx`: the divider line. `Rows.tsx`: the notice at a task. `App.tsx`: the main view.
- `app/src/model`: `store.ts`, `copy.ts`, `escape.ts` (ES2) and `chat.ts` (the task id of a starting row, SN5).
- `app/src/relay/types.ts`: each PR adds the methods it first sends to `ALLOWED_METHODS` (O9 L3). The Rust list is M4's.

No new Tauri command, file, local storage, timer or poll (O9 L2, L4). Existing pieces are reused: `Card` for dialogs, `Escaped`, `CopyButton`, the diff rows of `AskCard.tsx`, the live regions of `Live.tsx`, and the `actions`, `primary`, `ghost` and `danger` button styles. File names here are descriptive.

## The pages (PG), M5a

- **PG1 Two ways in** (P2 (a)).
  - **"Memory"** is one button at the foot of the sidebar, below the list of chats. It opens "Memory for all projects".
  - **Each project group's head** gains a Memory button beside O9 S1's settings button, styled the same and labelled PG-2 (VD1). It is a book, and the settings button is a gear. It opens that project's page and never has a badge.
- **PG2 The main view.** O9's `mainView` gains `{ kind: "memory", scope, page }`. The page takes the place of the chat, as O9 S1's does. Opening a chat or starting one leaves it. One view shows at a time.
- **PG3 Pages.** Each scope has the list (TR), a memory (ND), an older version (ND7), the deleted list (DL), and in M5b the forms (FM, LN). Each has one heading and a Back button to the page it was opened from. Back to a list returns it as it was left: opened branches, the filter, scroll. A page opened by a save (FM2, DR5) takes the form's place: Back from it goes to the page the form was opened from. If that page is an older version (ND7), Back goes to the page the version was opened from, or, when that is the page now open, to where that one was opened from. From a list opened in the sidebar, Back goes to whatever was open before Memory: a chat, settings, the draft form or the start screen, or the start screen if that is gone. PG1's buttons always start afresh: pressed on a memory page, they open the list, and Back from it still goes to what was open before Memory. Settings opened while a memory page is open goes Back to that page, as it was left (UI1 SP1), and that page's own Back doesn't change. Going back never sets a return place: the page that Back shows keeps the one it had. On a memory page whose Back leads to a settings page, a settings button opens Settings with the return place that settings page had, so no step is added (for another project's settings too, as SP1 keeps the first return place). So Back, pressed again and again, always ends at a chat, the draft form or the start screen.
- **PG4 The user page** ("Memory for all projects") shows, in order: the held card (HC) or the reason memory isn't working (UN), the list, and PG6. PG-5 stands directly above the list's buttons, or above LD-8 when the list is empty (TR7) and belongs to the list: it shows wherever the list is drawn, the empty list included, and is left out where no list is drawn (unavailable, or held with nothing accepted).
- **PG5 A project page** shows the project's path under its heading, as O9 S2 does. While memory is held or unavailable, its first line is SN3's, and the path comes after it. The path scrolls with the page, so a long one never takes a small window. The card itself is only on the user page, since the hold covers all memory. PG-6 follows PG-5's rule.
- **PG6 Projects with no chats** (Paril, 19 Dec, M4-P3 (a)). The user page lists each project from `memory.scopes` (M4 RD2) that has memories or deleted memories and no group in the sidebar. Each shows its folder name and path and opens its page. One with no readable record shows PG-9 and its id, which is the link (ES9). `more` shows PG-10. With none, the section is absent.
- **PG7 A project with no chats** has no sidebar group. Its page works as any other, reads and writes both (M4 WT1), and takes its name from PG6's entry. With no readable record its heading is PG-11, with the id.

## Loading and reading (LD), M5a

- **LD1 Order.** A page opens with `memory.getStatus` (M4 ST3). When memory is `ok` or `held` it then reads what it shows:

  | Page | Reads |
  |---|---|
  | list | `memory.graph`; on the user page also `memory.scopes` |
  | memory | `memory.graph` of its scope (for the titles of links), `memory.node`, `memory.history` |
  | older version | `memory.graph`, `memory.version` |
  | deleted list | `memory.deleted` |

  An older version of a project's memory, and LN6's picker, read the project's and the user's graphs, under LD3.

- **LD2 After the first paint,** never before (M4 CC1, CN1; A11):
  - a project's list asks `memory.checkCodeRefs` with no `id`, only if some memory has a code reference;
  - a memory's page asks it with its `id`, only if that memory has one;
  - from M5c, both ask `memory.counts` for the page's scope, and a project's list also for the user scope if it shows any memory from there.
- **LD3 One commit** (M4 RD1). If two of LD1's answers carry different commits, the page reads them again. After 3 tries it shows LD-4.
- **LD4 A change elsewhere.** On a `memory.status` with another commit, the open page reads again in place. Opened branches, the filter, scroll and focus stay. The old content stays on screen until the new answers are in. If the open memory was deleted, the page shows LD-6 and LD-6b. Drafts follow FM7.
- **LD5 Leaving a page.** `memory.cancelCheck` is sent for a running `checkCodeRefs` and `checkOutside` (M4 CC5). A late `counts` answer is dropped, and so is any other.
- **LD6 Disconnected.** What is on screen stays, every button that sends is disabled, and the app's "Reconnecting" banner shows as today. On reconnect the page starts again at LD1. Back, the sidebar's Memory buttons, and rows and links that open another memory page stay on: the page opens with LD-1 under the banner, sends nothing, and reads at reconnect.
- **LD7 What each screen shows.** "Try again" repeats what failed. For a page that is the page's whole read, from `memory.getStatus` (LD1), since its answers must share one commit (LD3). For something read on its own (a change's diff, a part of a list, a deleted entry's history, the delete dialog's preview) it is that read alone.

  | State | List | Memory, version | Deleted list |
  |---|---|---|---|
  | loading, first time | LD-1 | LD-1 | LD-1 |
  | `starting` | LD-2; goes on by itself at the next `memory.status` | the same | the same |
  | `ok`, empty | LD-7 or LD-8, with Add (M5b) | n/a | DL-2 |
  | `held` | the last accepted memory, with HC or SN3 above it | the same, with SN3 | the same, with SN3 |
  | `held`, nothing accepted yet | HC alone; on a project page SN3 alone | SN3 | SN3 |
  | `unavailable` | UN, or SN3 on a project page; no list | SN3 | SN3 |
  | `notReady` or `busy` | LD-3, Try again | the same | the same |
  | `unknownMemory`, `unknownVersion` | n/a | LD-6 | n/a |
  | `deletedMemory` | n/a | opens the deleted list at that entry (P-S23) | n/a |
  | `unknownProject` | LD-9 | LD-9 | LD-9 |
  | a list cut by `more` | PG-10 for projects | ND-12 for links, ND-19 for history | DL-3 |
  | anything else | PB5's line, Try again | the same | the same |
  | a form (M5b), while `held`, `unavailable` or disconnected | the form stays, with SN3 or the banner above it, Save off (LD8), and every typed value kept | the same | the same |

  LD-6b, the link, shows only when the memory has an entry in the deleted list. Opening a deleted memory replaces that page in Back's history with the deleted list, so Back returns to where the user came from.

- **LD8 Writes are off** (A5). While memory isn't `ok`, while disconnected, and while a write from this window is running, every button that writes is disabled. The reason is a visible line (SN3, or LD-10 for a running write, at the top of the page; while disconnected, the app's Reconnecting banner, LD6), and each disabled button refers to that line (`aria-describedby`). HC's and UN's own buttons are exempt only from "while memory isn't `ok`". While disconnected, and while any write, accept, undo, fresh start or recheck from this window is in flight, they are off too. On a held user page a disabled button refers to HC-3. A dropped connection ends "in flight"; for these buttons the page is read again and FM-18 shows. Accept, Undo and Start fresh read HC-31 and UN-22 while in flight. A button that opens a form with no draft counts as a writing button and is off. Where a draft exists, the form opens in every state, with Save off, so the text can be read and copied.

## The badge and the chat notices (SN), M5a

- **SN1 The badge** (Q20, P2, M4 ST4) sits on the "Memory" button: SN-1 while `held`, SN-2 while `unavailable`, git missing or too old included. `ok` and `starting` have none. It is text, not colour alone, and part of the button's accessible name.
- **SN2 While held,** "Memory" opens with the card first (P2 (a)).
- **SN3 On every other memory page,** one line says memory was changed outside svapna, or isn't working, with a button that opens the user page. It also says that nothing can be saved until then.
- **SN4 In a chat with no task yet** (P2 (a)), a one-line notice above the composer follows M4 ST2: SN-5 while `held`, SN-6 while `unavailable`. It is drawn quietly: muted text under a thin rule, not the app's edged notice (the picture; look rule 7). It goes away when memory is `ok`. It shows in the new-chat view before a chat exists, and in a plain chat with no task yet. An onboarding chat never shows it or SN5: it uses no memory (M3 PN7).
- **SN5 At the task that met it,** M5c. The app asks `memory.chatNotices` when it opens a chat, and when a new task starts in the open chat (M4 CN4). The app asks when a task's start row first has its task id from the daemon, never on the press of Send, and again for the open chat after a reconnect. Each notice shows as one quiet line under the message that started its task: SN-7 or SN-8. It is in the past tense and stays after the hold ends, since it says how that task ran. For this, `chat.ts` keeps the task id on the row it already marks as a task's start. A notice for a task with no row on screen is ignored. A failed read shows nothing. `more` shows nothing.
- **SN6 Git missing or too old:** no chat notice of either kind and no announcement (P2's exception). `starting` has none either.
- **SN7 Both notices** have one button, "Open Memory". They can't be dismissed: SN4's ends with its cause, and SN5's is a record.

## The list (TR), M5a

- **TR1 A tree from the top** (deep dive 8). The app builds it from M4 RD3's answer. The top level is `root`'s links in order; under each memory are its `open` links in order. `conflicts` links show only on a memory's page. Everything starts closed. There is no "open all": a memory can show under many parents, so a fully opened tree has no bound.
- **TR2 Linked twice.** A memory with more than one `open` parent in the tree shows under each, marked TR-6. A branch stops at a memory that is already above it: that row is marked TR-7, can be opened as a page, and has nothing under it (A19).
- **TR3 A row** shows the title and its marks, and opens the memory's page. A user memory's row opens it in the user scope. The marks are: the kind, "All projects" on a project's page for a user memory, pinned, protected, shared, and out of date. It is out of date when any of its code references is `stale` (M4 CC2). While the check runs, or if it fails, TR8 says so once for the list, and no row is marked.
- **TR4 The filter** (deep dive 8). A box over titles, matching any part, ignoring case. While it holds text, the tree gives way to a flat list of the matching memories, each once, in title order, user memories included on a project page. The count is announced (KB5). No match shows TR-10. The filter covers the memories in the page's answer. It searches titles only (Q12 (a)), and its label says so. Escape in the box clears it (KB4).
- **TR5 Every memory can be reached:** M2 refuses one that isn't linked from the top (M2 LK5), so the tree needs no "other" section.
- **TR6 Use** (Q16), M5c. With `memory.counts`, each row adds how many of the last finished tasks opened it and how many declared it, and one line above the list says how many tasks were counted (TR-11). A memory not in the answer shows zeros. For a user memory the numbers cover all projects. A user memory's numbers come only from the user-scope answer, and a project memory's only from its own project's answer. An id found in the other answer is ignored. On a project's list, a user memory's row names its own count of tasks. No flag, colour or advice. While loading or after a failure the numbers are absent, and nothing else changes. The same when an answer counts no tasks (`tasks: 0`): that scope's line above the list and its rows' numbers are left out, with nothing in their place. Each scope goes by its own answer: on a project's list, a user memory's row still shows its numbers and its own count of tasks when the user scope has some, also while the project has none. From 1 task on, a memory not in the answer shows zeros, as above.
- **TR7 Buttons above the list:** Deleted memories (DL), and from M5b Add a memory (FM), Arrange the top level (LN1) and Group under a new heading (LN4). With no memories on the page at all, Arrange, Group and the filter are absent. Group and Arrange are off with an empty top level. With no memories on the page at all, LD-7 or LD-8 comes first, directly under PG-5 or PG-6, and the buttons follow it: Add a memory (M5b), then Deleted memories. A filter that matches nothing changes no order: the buttons and the filter stay above TR-10.
- **TR8 The code check's line,** on a project's list only: TR-12 while it runs, nothing when it is done (announced after a press, KB5), or TR-13 with Check again. TR-13 shows when the check didn't finish, or answered with any reference `unchecked` for a cause other than `notCheckedYet` or `commitMissing`. A reference left unchecked only because its commit is gone was checked as far as it can be: the memory's page says so (ND-24, ND4), and the list has no mark for it (TR3).

## A memory's page (ND), M5a

- **ND1 Contents,** in order: title, marks as in TR3 (a project memory's start with the project's name, escaped), summary, when to open it, text, links, code references, use, evidence, history, details. "Every header field" (deep dive 8) means each of M4's `MemoryNode` fields is on the page.
- **ND2 Text.** The body is drawn as ES5 says, with a switch between "Formatted" and "As written". An empty one shows ND-5.
- **ND3 Links.** "Leads to" lists `open` links, "May conflict with" lists `conflicts` links, both by title. "Linked from" lists `linkedFrom` with its relation, and each project's name when it is another scope (A16). A root shows as "Top level", which is no link (ES9). Each other entry opens that memory, in its own scope's page. A memory is marked "Shared" here when `linkedFrom` has more than one `open` entry. `linkedFromMore` shows ND-12.
- **ND4 Code references.** Each shows its path, symbol, branch and the first 7 characters of its commit, with a copy button for the path (P2.6 W4; the window opens no file). Beneath is its state from the page's check, in ND-20 to ND-31's words. Each reference shows one line for where it is now, and ND-24 as a second line whenever `commitGone` is true.
  - `stale`: ND-22 or ND-23.
  - Otherwise, `atTip` is `present`: ND-21 with the branch. So a file found at the tip whose commit is gone shows ND-21 and ND-24.
  - No tip (no branch): `atCommit` `present` shows ND-21's second form; `pathMissing` shows ND-22's second form; `commitMissing` shows ND-24 alone.
  - `unchecked`, at the tip or for the symbol: the line for its cause. For `commitMissing` that is ND-24, once, with no Check again. "Found" shows only when the file and, if the reference has one, the symbol were both found. ND-31 is for `invalid` only.
  - "Found" never shows for a reference whose only checked place is gone.

  `<branch>` is `tips.ref` without `refs/heads/`; a ref under `refs/remotes/` shows as `origin/<name>`. No `refs/` is ever shown.

  While the check runs each says ND-20. Nothing here blocks or changes anything (A11, M4 CC3).
- **ND5 Use,** M5c. The four counts of M4 CN1 as one line (ND-13), under TR6's rules, its scope rule included. With `tasks: 0` for the memory's scope, the Use section isn't on the page, its heading included. The same after a failed read: the room kept while loading closes once, so no gap stays between two sections.
- **ND6 History** (Q23). One line per version, newest first: the time and what happened (ND7a). `present` versions open; `removed` and `unreadable` ones don't, and say so. A version with no time shows ND-52 alone. Times show in local time, as the chat's dividers show them.
- **ND7 An older version** shows ND1's fields from `memory.version`, under ND-17 with its time. It has no history, use, check or "Linked from". A link whose target is gone shows as ND-18 with no title. A version marked `outside` also says it was not written by svapna, and opens "As written". When ES5 refuses its body too, ND-3's short form stands first and ND-4 second, so "shown as written" is said once. The user can switch to Formatted when ES5 allows it. From M5b it has Restore (DR5).
- **ND7a What happened.** The words come from `actor`, `action`, `outside`, `state` and `own` (M4 RD5). They must never say the user did something to this memory when the commit was about another one: a heading's file also changes when a memory is added, restored or deleted under it, and `own` tells the two apart.

  | Case, first match | Words |
  |---|---|
  | `unreadable` | ND-52 |
  | `outside` | ND-40, or ND-41 when `removed` |
  | an actor other than `user` | ND-51 |
  | `create`, `own` | ND-42 |
  | `create`, not `own` | ND-43 |
  | `edit`, `pin`, `relink` | ND-44, ND-45, ND-46 |
  | `delete`, `own` | ND-47 |
  | `delete`, not `own` | ND-48 |
  | `restore`, `own` | ND-49 |
  | `restore`, not `own` | ND-50 |
  | any other action by the user | ND-58 |

- **ND8 Evidence** lists every `MemoryEvidence` field: date, source, project, hash and snippet, with ND-54's labels and ND-55's words for the source. V2.4 writes none, so the section is absent unless there is some.
- **ND9 Details,** closed at first: id, scope, kind, author, model and dream logic when present, created, updated, protected. Protected has one line that says what it means (ND-16; A15); otherwise it reads ND-56.
- **ND10 Buttons,** from M5b. At the top: Edit, Pin or Unpin, and a menu with Add a memory under this, Group under a new heading (when it has `open` links) and Delete. Change links sits beside the Links label, and Move beside "Linked from", next to what they change. The menu's button takes the chat menu's name, "More", with the memory's title.

## Deleted memories (DL), M5a

- **DL1 The list** (A19) is `memory.deleted`: title and date, newest first. Each opens an entry.
- **DL2 An entry** shows the title, the date and the memory's history (M4 RD5 works for a deleted memory). Its `present` versions open as ND7. From M5b it has Restore.
- **DL3 Opened by a link** (P-S23). The list opens at that entry, focused and expanded. If the list was cut and doesn't hold it, the app asks for that one with `id`. If there is none, LD-6 shows.
- **DL4 It says** that deleted text stays in the memory history on this PC (DL-4; Q22 (a)).

## A change made outside svapna (HC), M5a

- **HC1 The card** leads the user page while `held`. Its first lines say that memory was changed outside svapna, that the text below was not written by svapna (M4 DI6), that tasks use memory as it was before, and that nothing can be saved until the user decides. While `live` is `absent` or `foreign`, HC-13 or HC-14 takes HC-2's place (HC9), since no text follows. Buttons only, not accented (O9 H5).
- **HC2 The list** is `memory.outsideChange` (M4 OC1), grouped by scope: added, removed or changed, what it is (a memory, the top level, a deleted entry, or a set-aside memory, with HC-7b), and its title, or its path when it has none. A `root` is named by ND-7 in the stand-in style (ES9), never by its path. Groups and rows stand in the order the daemon sent them, the user scope first. The app never reorders them, and a later part's rows are added at the end. Above the list, under their own label (HC-8), are the `unexpected` files: path only. They show five, then Show more, as the problems do (LO5). HC-8 and HC-16 use the danger colour, and a thin line closes each of their blocks.
- **HC3 Nothing left out is hidden** (M4 DI6). `more` and `unexpectedMore` show how many are missing. With `more` above 0 the list ends with Show more, which reads the next part (M4 OC1 `after`). A cut diff ends with Show more of this change (M4 OC3 `skip`). A path that was cut (`cut` or `pathCut`) says so, with HC-32. `capped` shows HC-12: the change is too large to show in full, and svapna can't accept it. The daemon's cap name isn't shown.
- **HC4 One file's change** opens in place from `memory.outsideFile`, with the `live` and `last` the card was drawn from (M4 OC3). The first 20 changes of the list open by themselves, one after another; each later one is read when the user opens it. They are the first 20 rows of the first answer. Rows of a later part open only when the user opens them. Diffs load one at a time. None is read while the page is left, while disconnected, or while the card is being read again. On HC8 every opened diff is closed and dropped, and the first 20 of the new list open. It uses the diff rows of the script view: `+` and `-` in text, not colour alone, plain text. Here lines wrap and the diff has no height limit, so no part of a change is out of sight beside or below. The `+` or `-` column is svapna's own: a wrapped part starts further in than any line's text, never in that column. `cut`, `binary` and `lineEndingsOnly` each show their line. `staleChange` follows HC8, and `outsideUnreadable` shows PB-86 with the path in that row, with no Try again, and the next one is read. Any other failure, -32603 included, shows LD-3 and Try again in that row, and the next one is read.
- **HC5 The problems** (P-S18; M4 OC5). After the list is on screen, the card sends `memory.checkOutside` with the same `live` and `last`, at once, without waiting for any change to be read, and says it is checking. It isn't sent when `canAcknowledge` is false, or when the list couldn't be read, is `capped` or has `unexpected` files. Then:
  - none: HC-15;
  - problems: HC-16 and the list, in PB's words, each with the file it is about, with Check this change again. They show above the changes, five and then Show more, and what the user is reading doesn't move when they arrive;
  - the check couldn't run: HC-17 at the top of the card, in bold, and beside Accept, with Check this change again. `outsideUnreadable` and `outsideNewer` show PB-86 (or PB-86b) and PB-87 instead.
- **HC6 Accept** is the last thing in the card, after the last change, with the check's result (HC5) above it. It sends `memory.acknowledge` with the `live` and `last` the card was drawn from (A4). It is one press. It is disabled while the list is loading, while any of the first 20 changes is still being read (HC-10) or failed to load (LD-3, with Try again in that change's row, and beside Accept, where it retries every failed one; only a retry that works or HC8 lifts it), while HC5's check runs, when `canAcknowledge` is false, when the list couldn't be read, is `capped` or has `unexpected` files, and while HC5 shows problems. In each case a line beside it says why (VD2); for problems it is HC-16 with the first problem and PB-60, counting every problem after the first: those received less one, plus `more`. When more than one cause holds, one line shows, the first of: HC-11; HC-12; HC-26; PB-87, PB-86 or PB-86b; HC-16 with the first problem; HC-30; LD-3 with Try again; HC-34; HC-10; HC-18. HC-21 is not in this order: it stands above whichever line shows (HC8). HC-15, and HC-17 beside Accept, show only when Accept is on, and stay while its own press is in flight, so the button doesn't move; if the press is refused, the refusal's line takes that place; HC-17 at the top of the card stays either way. HC-30 is the line for `canAcknowledge: false` with no other cause. Accept is also off when `memory.checkOutside` answered `outsideUnreadable` or `outsideNewer`. It is also off when `memory.outsideFile` answered `outsideUnreadable` for any change, with PB-86 beside it. Try again beside Accept doesn't retry that one, and only HC8 lifts it. A change counts as read when its first answer is on screen, with its `cut`, `binary` or `lineEndingsOnly` line. A later part asked for with Show more of this change turns Accept off only when it answers `outsideUnreadable`. A check that ended in an error or no answer, whatever the cause, a failure inside svapna included, doesn't turn Accept off. A check that answered with problems did run: references left unchecked by a git that hangs (M4 OC5) are problems, and Accept is off. Of the check's answers, only these do: problems, `outsideUnreadable` and `outsideNewer`. Accept also stays off until every part of the list is on the page (Paril, 23 Dec): while the newest part answered `more` above 0, HC-34 stands beside Accept, and Show more reads the next part. Changes after the first 20 needn't be opened. While a part is being read, Show more is off and HC-34 stays. A part that failed to load shows LD-3 beside Show more, which stays and reads that part again; HC-34 stays beside Accept, and there is no second Try again for it. Nothing is asked for again without a press. The check isn't sent again for a new part. `checkFailed` shows its problems as in HC5.
- **HC7 Undo** stays in view in the bottom bar (LO2). Beside it, only while an Accept button, on or off, is on the card and below what is on screen (past the card's end, in the list below, it isn't offered), HC-33 scrolls to the end of the changes and does nothing else: a pointer press moves no focus, and a key press puts it on the end of the changes, never on Accept. With no Accept (HC9) there is no HC-33. With no Undo (HC10) it stands beside Start memory fresh. It is offered whenever `canRevert` is true, whatever else failed to load. It opens a dialog (HC-27 to HC-29): Cancel comes first and has focus. The other button sends `memory.revert` with the `live` and `last` the card was drawn from. Accept stays one press: an accepted change can be edited, deleted or restored memory by memory. When the list couldn't be read, Undo sends `live` and `commit` from `memory.status`. HC-20, above the button (LO7), says what Undo does and that the page can't bring the undone version back.
- **HC8 It moved again.** On `staleChange`, or a `memory.status` whose `live` or `commit` differs from what the card was drawn from, the card reads itself again and says so (HC-21), at the top of the card and beside Accept, which waits for the new check. A later part of the list whose `live` or `last` differs from the card's is treated the same way. Parts of two changes are never shown together. The card then starts from the first part: the parts read before are dropped, an answer that arrives for the old list is dropped too, and HC-34 follows the new list's `more`. It never sends the press again by itself. If the hold ended, the page shows the list, and HC-22 is announced.
- **HC9 Nothing to show.** With `live` `absent` or `foreign`, HC-13 or HC-14 stands where HC-2 would, directly under the heading and before HC-3 (or HC-5), no list is drawn, and only Undo is offered. With no `last` neither button is offered, and Start memory fresh (HC10) stands in the bottom bar, in Undo's place (LO2), with no HC-20. If the list couldn't be read in time, HC-11 shows with Try again, and Undo stays when `canRevert` is true. A list that failed for another reason shows PB5's line instead (LD-3; PB-86 or PB-86b for `outsideUnreadable`; PB-80 for a failure inside svapna), with the same Try again and the same Undo. Beside Accept that line stands where HC-11 does in HC6's order.
- **HC10 Nothing accepted yet** (no `last`): HC-5 replaces the line about how tasks run. There is no Undo. Accept is offered by HC6's rules, and Start memory fresh by UN4's.

## Memory isn't working (UN), M5a

- **UN1 What it says.** While `unavailable`, the user page leads with UN-1, then UN-2 (chats still work, without memory), then one line for `reason.kind`, then that reason's problems, if any.

  | `reason.kind` | Words | Also |
  |---|---|---|
  | `gitMissing`, `gitTooOld` | UN-3, UN-4 | no Start fresh (M1 B1) |
  | `guardFailed` | UN-5, or with `reason.found` the words below | the log button |
  | `repoMissing` | UN-6 | |
  | `newerFormat` | UN-7 | `path`, with a copy button |
  | `corruptObject` | UN-8 | the log button |
  | `readerFailed` | UN-9 | the log button |
  | `startCheckFailed` | UN-10 | `problems` in PB's words, by path, since they have no titles (M4 ST1), and `more` |
  | `ioFailed` | UN-11 | the log button |
  | anything else | UN-12 | the log button |

  **A file svapna can name** (Paril, 24 Dec; M4 ST1). With `reason.found`, the page shows a first line, then `reason.path` in a monospace block of its own with a copy button, then a second line that says what to do. `extra` is UN-5, the path, UN-5a. `link` is UN-5, the path, UN-5b. `shared` is UN-5c, the path, UN-5d. Any other word is UN-5 and the path, with no second line. The path is escaped as ES1 says and never stands inside a sentence. Copy gives it as sent; with `pathCut` there is no copy button, and a path cut for its length has HC-32 under it (HC3). Several spaces in a row show as they are. The word itself is never shown. UN-15 comes after the whole block. The announcement is UN-1 alone, as for any reason with no problems; none of these lines is announced.
  The problems show five and then Show more. The check's name in `guardFailed` isn't shown (O9 E5). The log button is today's `openDiagnosticsLog`.
  When the reason has problems, their count (PB-60b) is announced after UN-1, in the same announcement: those received plus `more`. It is said once for each status that brings a list, not again when Show more opens the rest. Focus doesn't move to a problem: nothing here can be fixed on the page.
- **UN2 Check again** (M1-P4 (a)) sends `memory.recheck`. It is always offered here. While it runs it reads UN-14. After a recheck: `ok` shows the list (UN3); `held` shows the card and announces it (KB5); still `unavailable` shows the new reason and UN-15 (scrolled into view), and, with problems, their count after UN-15. A refused recheck shows PB5's line (LD-3 for `notReady` and `busy`, PB-80 for a failure inside svapna) under the reason, with no Try again: Check again is on again. The line goes at the next press.
- **UN3 When it works again** the page shows the list, and UN-16 is announced.
- **UN4 Start memory fresh** shows when `canStartFresh` is true. It opens a dialog (UN-18 to UN-20) that says all memory, for every project, is set aside; that svapna starts with an empty one; and where the old files go: a `memory.broken-` folder in svapna's data folder. Its path comes from the status's `dataFolder`; without it the sentence says "svapna's data folder" and shows no path. Cancel comes first and has focus. The other button sends `memory.startFresh`. The dialog closes on any `memory.status` whose state or reason kind differs from the one it opened on. Another `found` or `path` alone redraws the page behind it and leaves it open. The button sends that state and reason as `seen` (M4 OP12).
- **UN5 If it fails.** `notAllowed` closes the dialog and shows the page as it now is. A failure inside svapna shows UN-21 in the dialog, and the user can press again (M1 B5).

## Showing text from memory (ES), M5a

These build M4's DI rules (P-S15, P-S18).

- **ES1 Everything from memory is escaped** (M4 DI1) with `Escaped`: titles, summaries, hints, text, snippets, paths, symbols, branches, history, diff lines, problem fields, project names and paths, models, the divider's titles. In a `title` attribute, an accessible name or an announcement, the same marks come as plain text, through one function moved from `AutoNotice.tsx` to `escape.ts`.
- **ES2 One-line values** (M4 DI1) also show a line break and a tab as marks. `escapePieces` leaves both alone, which is right for text and a diff, but in a title from an outside change it would join two lines unseen. A list row is one line.
- **ES3 Long values.** A title, path or name of more than 200 characters is cut by `capText` in a list, a dialog or a notice, and is whole on the memory's page or in its diff.
- **ES4 Plain text, except the body** (M4 DI3). No component outside ES5 takes text from memory and draws Markdown.
- **ES5 The body, formatted** (M4 DI2), is a component of its own beside `MarkdownText`:
  - **No way out:** links, autolinks and images draw as their text followed by their address, as plain text. There is no `a`, no `img`, no click handler and nothing fetched.
  - **Escaped after parsing.** The raw body is parsed. Every text leaf of the result (text, code, raw HTML, a link's text and address, an image's text and address) is drawn through `Escaped`. Nothing is replaced in the source first.
  - **Nothing hidden.** The formatted view is offered only when the parsed body holds nothing but: paragraphs, text, emphasis, strong, inline code, code blocks with no info line, headings, lists, block quotes, line breaks, rules and tables. Anything else (a link, an image, HTML, a definition, a footnote, an info line, a character reference) opens the body "As written", and the switch says why (ND-4). A table counts only when every row has the header's number of cells. A body with a backslash escape, a U+0000, a leading U+FEFF or a CR opens As written. Strikethrough and task lists aren't on the list. When the body opens As written for this reason, Formatted is off, and ND-4 says why.
  - **Framed.** The formatted body sits in one bordered block under its label. Its headings are drawn smaller than the page's section labels and are not in the page's heading outline.
- **ES6 As written** is the escaped body in a monospace block, line breaks and spaces kept. A long line wraps, and one with no space breaks wherever the box ends; the block never scrolls sideways (KB8). The block holds the body's text and nothing of svapna's own (no line numbers, no marks), so a wrapped part needs no indent; if it ever gains a column of svapna's, HC4's rule for wrapped parts applies.
- **ES7 Inputs** hold the raw text. When a value has a character ES1 marks, the escaped value shows under the box (M4 DI4; O9 E3), and ES2 applies to one-line boxes.
- **ES8 Text does nothing** (M4 DI5). No value from memory becomes a class name, an address, a key or a command. Links between memories use ids. Maps keyed by scope or id are `Map`s. Ids and scopes are closed forms; no free text from memory is ever a key.
- **ES9 Whose words** (M4 DI7).
  - A title inside one of svapna's sentences is set off in its own styled element, with quotation marks in the text and in the accessible name.
  - Quotation marks also set off a title in a problem list and beside Accept.
  - svapna's stand-in words (ND-7 wherever it stands for the root, ND-18, TL-3, DR-13, PG-9) are drawn in a muted style that no title uses, and are never links by themselves. The id is a link only when it has its closed form (M1 F3, or P1.2 D4 for a project); otherwise there is no link. It is drawn in monospace.
  - A row's marks (TR3) are each in an element of their own, apart from the title, in a style no title uses and in a fixed place the title never reaches (LO3), never part of its text. In a row's accessible name they come before the title, so a title can't add a mark after itself.

## Keyboard and screen readers (KB), M5a and M5b

- **KB1 The tree** follows the ARIA tree pattern: `tree`, `treeitem`, `group`, `aria-expanded`, `aria-level`. One row is in the Tab order. Up and Down move, Right opens a branch or goes in, Left closes it or goes to the parent, Home and End go to the ends, Enter opens the page. An opened branch shows every child, so `aria-setsize` isn't needed. The row is the one focusable thing: its title isn't a button of its own, and Enter on the row opens the page. A row's accessible name is its marks, its title and its counts, in that order (ES9).
- **KB2 Focus on a page.** Opening a page moves focus to its heading. Back returns it to the row or link that opened the page, or to the heading if that is gone. A re-read (LD4) never moves focus, unless the focused thing is gone; then it goes to the heading. `fallbackFocus` in `Cards.tsx` gains the open memory page's heading, for when there is no composer.
- **KB3 Dialogs** are `Card`s: focus goes in and comes back, Escape closes, and the safe button comes first with focus. Enter presses only a focused button (P2.6 T4). The picker (LN6) is the exception. It has no unsafe button, so its filter comes first and has focus, and Cancel comes last. Enter in the filter picks nothing.
- **KB4 Escape** goes back, as the Back button does (Paril, 22 Dec, issue #254), except:
  - in a filter with text, on the list or in the picker, it clears the text (TR4);
  - otherwise an open menu or dialog closes first;
  - in an empty filter on the list, and in any other box that takes typed text, it does nothing. A radio button, a checkbox and a button are not boxes: there it goes back, and the form keeps its draft (FM6).

  It never throws away typed text: a form left this way keeps its draft (FM6). The press that goes back never also stops an answer in the chat it goes back to, and a held key counts as one press.
- **KB5 Announced politely:** a page's result once loaded ("<n> memories"), the filter's count, "Saved", the end of a check, and a change to `held`, `unavailable` (but SN6) or back to `ok`. On a list, `<n>` is the scope's own memories; user memories shown on a project's page aren't counted. Any other page announces its heading. **Announced at once:** every error line the page shows, through the `errors` map of `Live.tsx`, except FM-13b and FM-22, which are never announced by themselves: FM-13b's reason was announced when the answer came, and FM-22 is read through Save. A list of problems is announced as its count. That covers UN1's list, where the count follows UN-1 (UN1). Focus moves to the first problem only after the user's own press. A check that finishes by itself only announces its count. The code-reference check (TR8, ND4) that runs by itself announces nothing when it is done. After the user's press of Check again it announces its end once, politely: TR-13b, or TR-13's sentence when TR-13 or any of ND-25 to ND-30 shows. Focus stays on Check again, or goes to the heading when the button is gone (KB2).
- **KB6 Not by colour alone.** Every mark, badge and diff line has words or a sign. Each input has a visible label, its counter and error are tied to it (`aria-describedby`, `aria-invalid`), and choices are real radio buttons and checkboxes in a named group.
- **KB7 No new shortcut.** Ctrl+N, Ctrl+Shift+N and Ctrl+J work as today and leave the page. Drafts are kept (FM6).
- **KB8 Narrow windows.** At the smallest window the app allows, and at 200% text size, the page scrolls down only. Long words, paths, an "as written" block and a diff on the outside-change card (HC4) all wrap. The one exception is inside formatted text (ES5): a code block or a table wider than the page scrolls sideways in its own box, as in a chat answer (look rule 9). The box shows that it is cut, and takes keyboard focus so it can be scrolled without a pointer.

## Adding and editing (FM), M5b

- **FM1 One form** serves Add, Edit and Restore. Fields: title, summary, when to open it, text, code references (project memories only, M2 CR1), and pinned. Links aren't in it (LN): the form sends them back as read, as M4 OP2 asks for every value.
- **FM2 Adding** (Q1). The form also has:
  - **Where:** on a project's page, "This project" (chosen at first, Q6 (a)) or "All projects". On the user page it is always the latter, and says so.
  - **Under:** the parent, from a picker (LN6) over that scope, "Top level" at first, or the memory whose page the button was on. Changing Where resets it. Switching Where to All projects hides the code references, keeps them in the draft, doesn't send them, and says so (FM-23).
  - **Kind:** one of M1 F4's four by its label, with a line on what each is for. At first "Preference" for all projects and "Convention" for a project (VD4). All four are offered in both: nothing decided ties a kind to a scope. Until the user picks a kind, it follows VD4's default for the chosen Where.

  Save sends `memory.create` and opens the new memory's page. If the user has left the form, the new page doesn't open; FM-13 is announced.
- **FM3 Editing** shows kind and scope as text, since neither can change (M4 OP2). Save sends `memory.edit` and goes back to the memory's page, read again, so the user sees the stored text (M4 NT5).
- **FM4 Code references.** Each has path, name in the file (optional), branch (optional) and commit. "Add a reference" asks `memory.head` and fills in the branch and commit (Q10, Q11); the user types the path and the name. `noHead` and `noCommits` show their line. FM-9 isn't shown with either: it is true only of a branch and commit that `memory.head` filled in. On `noCommits` no reference can be added. Only `noHead` lets the user type the branch and commit. At most 10, then the button is off, with a line. Each has Remove.
- **FM5 While typing.** Each text box shows its count against M2 SZ1's limit, in characters, the text in bytes. Over a limit the count says so, but Save stays on: the daemon decides, after cleaning the text (M4 NT; soft hyphens and tabs as M4-P1 (a), Paril, 19 Dec). Save is off while the title, summary or hint is blank, while nothing has changed, under LD8, and over 64 KiB in all, which M4 WT4 would refuse without a reason (FM-21). "While nothing has changed" applies to Edit only.
  **Why Save is off while a box is blank** (Paril, 24 Dec). From the first change the user makes to any field of a form, and for as long as that draft lives (also after the form is left and opened again, and after the field is cleared again), FM-22 stands beside Save while the title, summary or hint is blank, by the same test that turns Save off. A form with no draft shows no such line, and a draft with nothing left changed ends when its form is left. It names only the blank ones, in the form's order. Each is a link that puts focus in its box and scrolls it into view. The line starts with the button's name, Save or Restore. Save refers to it, after LD8's line when both apply. It stands under any other line beside Save (FM-15's, FM-18's, FM-18b, a refusal). It is left out while saving, over 64 KiB (FM-21), and after FM-16, when Save can never come on. It holds for add, edit, restore and "Group under a new heading".
  Restore is off while a deleted memory has no parent chosen. Characters are Unicode scalar values and bytes are UTF-8. FM-21's 64 KiB is counted over the draft as it would be sent, as M4 WT4 counts it: the UTF-8 bytes of the title, summary, hint, text, every code-reference string that is sent, and every link id the form sends back as read. References hidden by FM-23 aren't counted. The limits come from M4's generated constants.
- **FM6 Drafts** (as O9 S7). A draft lives in memory with the commit and the stored values it started from, until it is saved, discarded or the app closes. Leaving the page keeps it, and the memory's page and row show "Unsaved changes". "Discard changes" drops it at once and goes to the page the form was opened from. A draft's key is the form, the scope and the memory. An Add draft's scope is the page it was opened on, whatever Where says. Its mark shows beside "Add a memory" on that page; a restore's mark shows on its entry in the deleted list; both are in the "Unsaved drafts" list. Above the list, "Unsaved drafts" (TR-16) lists every draft of the scope, each opening its form: those with no memory in the list (a new memory, a deleted one, a restore, the top level's order, a new heading) and those whose memory has a row, since that row may be in a closed branch or hidden by the filter. A row in view keeps its mark as well. Arrange and Group drafts are named by their form's heading (LN-1); a Change links or Move draft marks the memory's row, as an Edit does, where the page has that row. It is absent with none. Deleting a memory drops its drafts. Add a memory under this, with an Add draft already open, opens that draft and leaves its Under alone. "Unsaved drafts" shows on a scope's list page in every state, also where no list is drawn (unavailable, or held with nothing accepted), below UN, HC or SN3. There it lists the same drafts. An Add draft with a blank title is named by TR-17. In "Unsaved drafts", an Edit, Restore, Change links or Move draft is always named by its form's heading (FM-1, LN-1) with the stored title it started from, whatever its title box holds now. That title is drawn as a title, in quotation marks (ES9), not in the stand-in style.
- **FM7 Memory moved while a draft is open** (R20, P-S20). On `staleBase`, or a `memory.status` with a new commit, the app reads the memory again and compares it with the values the draft started from:
  - **this memory didn't change:** the draft takes the new commit, quietly. After a `staleBase`, FM-14 says to press Save again;
  - **it changed:** FM-15 shows the stored value under each field that was changed elsewhere: stored differs from what the draft started from. "Keep my text" comes first, keeps the draft and takes the new commit. "Reload" replaces the draft with the stored text. Save is off until one is pressed, with FM-15's first sentence beside it. A change found by the user's own press of Save scrolls the page to FM-15 and focuses it. A change found by itself is announced, and never moves the page or the focus;
  - **it was deleted:** FM-16. The text stays to be copied, and Save is off;
  - **a new or restored memory whose parent is gone:** the parent goes back to "Top level", with FM-17.

  **What the form doesn't show is never the user's.** Whenever a draft takes a new commit, quietly or by either button, its links are replaced by the stored ones. Only the fields on the form are compared, shown and kept.

  Nothing is ever saved again by itself, and the user's text is never replaced without a press.
- **FM8 While saving** the fields are locked and the button reads FM-12. A save can take over 30 seconds (M4 WR3). Leaving the page is fine: the answer goes to the draft, and FM-13 or the error is announced.
  **A save that fails while its form isn't open** also shows FM-13b (Paril, 24 Dec). "Fails" is any answer but success, or FM9 finding that it wasn't saved (FM-18b's case). FM9's "can't tell" case (FM-18) shows none, since "Not saved" could be false (Paril, 24 Dec).
  - FM-13b stands at the top of every memory page (a list, a memory's page, another form, the held and not-working pages), on its own line under Back and above the heading, at the left edge, and under LD-10 when both show, in the page's ordinary text colour. In a low window it scrolls with the heading (LO7). It never stands on that draft's own form.
  - One line for each such draft, in the order the failures arrived, oldest first. The form's heading (FM-1 or LN-1, its title the one the draft started from, quoted as the heading quotes it) is a link to the form. The link's accessible name starts with "Not saved:".
  - A line goes when its form is opened, when the draft is saved or discarded, and when the user goes from a memory page to a page that isn't Memory while the line is on screen.
  - A failure that arrives while no memory page is open shows on the next memory page opened. A failure that arrives while the form is open shows none, also after the user then leaves.
  - Focus never moves to it.
  While a write from this window is in flight, a `memory.status` is held until that write's answer is in. FM7 never runs against the window's own save. This covers every write, accept, undo, fresh start and recheck, so HC-22 never says "The change is gone" for the user's own press.

  After this window's own write, every other open draft goes through FM7 against the new commit. One whose memory the write didn't change takes the commit with no line; FM-14 is never shown for the window's own write. One whose memory it did change (a delete, a relink) gets FM7's line as usual.
- **FM9 A lost answer.** If the connection drops during a save, the draft stays. After the reconnect an edit is read again. If the stored values equal the ones the draft started from, it wasn't saved, and the draft stays, with FM-18b beside Save, announced once. It goes at the next press of Save, or when the draft is discarded. If they equal the draft, it counts as saved. So does a later reading while FM-18b is on the form, or after a `staleBase` that follows it: svapna may still have been writing when it was first read. Otherwise FM-18 shows, with Reload and Keep my text as in FM7. FM-18 shows the stored value under each field where stored differs from the draft, by this comparison. For this comparison only, line ends are read as LF and line breaks at the end of the text are ignored. Nothing else is allowed for: a save in which the daemon changed a tab or a soft hyphen shows FM-18, which is true. For any other write the app can't tell, so FM-18 asks the user to look before doing it again. FM-18 also stands beside Save: its first sentence while Save is off (an edit, until Keep my text or Reload), and the whole line while Save is on (Add, Group, Restore, Change links, Move, Arrange), where a second press could save the same thing twice. It stays there until the draft is saved or discarded, or the form is opened afresh. If a press of Save is then answered `staleBase`, FM-14 shows with FM-18 still beside Save.

## When memory refuses (PB), M5b, and M5a for HC and UN

- **PB1 Where a problem shows** (Q19; deep dive 8). `checkFailed` writes nothing, and the draft stays.
  - A problem with a `field` of this memory shows at that field; one with an `index`, at that item.
  - Any other shows in a box at the top of the form, under PB-61. After the user's press, the page scrolls to the first problem and focuses it (KB5). If it is about another memory or a root, it names it by title, else by path, with a link to open it.
  - `more` shows PB-60.
  - **On the card and on the "not working" page** there is no form. Each problem starts with what it is about (the title when M4 sent one, ND-7 for a root, else the path) and the field's label when it has one. No link to open a memory and none of PB3's buttons are shown there.
- **PB2 Words per code** are PB-1 to PB-42 in the appendix, with PB-24b for PB-24 on the card. A code the app doesn't know shows PB-59, without the raw name (O9 E5).
- **PB3 A way out, next to the problem:**
  - a refused code reference: "Remove this reference" (M2-P1 (a), M4 CC7);
  - a full top level or heading: "Group under a new heading" (LN4; Q9). Group opens for the parent the problem names. Save or Back returns to the draft, which takes the new commit as FM7 says;
  - a repeated title: the other memory, as a link.
- **PB4 A secret** names the variable or "a private key", never a value (M2 SE1). It also says that a version saved earlier still holds it (PB-30).
- **PB5 Words per refusal.** Each M4 ER2 reason has one line. A reason or code the app doesn't know, -32603 and a malformed request show PB-80. `requestErrorCopy` falls back to the daemon's `message`, so memory methods don't use it for these.

  | Reason | What the app does |
  |---|---|
  | `held`, `unavailable` | takes the status that came with it; LD8 |
  | `notReady`, `busy` | LD-3; for a write PB-81, nothing was saved |
  | `shuttingDown` | today's line |
  | `staleBase` | FM7 for a form; LN5 and DR6 for the rest |
  | `staleView` | reads the page again, then asks for the check again, at most 3 times, then TR-13 or ND-30 |
  | `staleChange`, `notHeld`, `noLast`, `notAllowed` | shows the page as it now is (HC8, UN5) |
  | `unknownMemory`, `deletedMemory`, `unknownVersion`, `unknownPath` | LD7; for a write FM-16 or HC8 |
  | `badParent` | PB-82, at the parent |
  | `badEntries` | PB-83, and the list is read again |
  | `badBody` | PB-84, at the text |
  | `wouldOrphan` | DR3's dialog, read again |
  | `tooManyChanges` | PB-85 |
  | `tooLarge` | FM-21 |
  | `unknownProject` | LD-9 |
  | `checkFailed` | PB1; HC5 on the card |
  | `outsideUnreadable`, `outsideNewer` | PB-86, PB-87 on the card, with the path; PB-86b when `outsideUnreadable` has no path |
  | `secretsUnavailable` | PB-88; on the card PB-88b |
  | `noHead`, `noCommits` | FM4 |
  | `cancelled` | nothing |

## Links, moving and grouping (LN), M5b

- **LN1 Change links** edits one memory's own list, or the top level's ("Arrange the top level"). Each entry has Move up, Move down and Remove; "Add a link" opens the picker (LN6). A memory's list also has a second part, "May conflict with". The top level has no conflicts (M2 LK4). Save sends one `memory.relink` item with the whole list (M4 OP4). "Add a link" is off at 20 entries in "Leads to" and at 10 in "May conflict with", with LN-7. In Move, Save is off while more than 50 parents would change, with PB-85.
- **LN2 Move** changes where a memory is listed, in its own scope. The form lists its parents there, each with Remove, and "List it somewhere else" opens the picker. At least one must stay. Save sends one `memory.relink` with an item per parent that changed. A new parent lists it last (M4 WR9).
- **LN3 A memory left with no way to it** isn't worked out in the window. The checker refuses, and PB1 names the memories (M2 LK5).
- **LN4 Group under a new heading** (Q9 add-on). The form lists the `open` links of the top level or of one memory as checkboxes, 1 to 20 of them, with a title, a summary and a hint for the new heading. Save sends `memory.group`. On a project's list, a user memory linked there can be chosen too. A muted line says where the heading goes: "Under: " and ND-7 or the title, in quotation marks. Its draft in "Unsaved drafts" carries the line too.
  The chosen memories are sent in the order they have now, not the order they were ticked.
- **LN5 Drafts and a moved base** follow FM6 to FM9. A link list is compared as one value. For Group, entries that are gone are unticked, with PB-83.
- **LN6 The picker** is TR4's filter and flat list, with "Top level" first when a parent is asked for. It leaves out what can't be chosen: the memory itself, and links already there. For a project's links it offers the project's and the user's memories (`memory.graph` of both), and for a parent only the memory's own scope (M4 OP).
- **LN8 A user memory** in a project's Arrange, Change links, Group or picker is marked TR-2, in a quiet column at the right, or under the title when the row wraps (ES9).
- **LN7 Save** is off with nothing changed and under LD8. In Group it is also off with a blank title, summary or hint, and with no entry or more than 20 ticked.

## Pin, delete and restore (DR), M5b

- **DR1 Pin and Unpin** send `memory.pin` at once, with no form. When it worked, FM-13 is announced (KB5) and focus stays on the button, whose name is now the other one. A refusal shows its line beside the button (PB5; FM-14's second form for `staleBase`) and is announced at once.
- **DR2 Delete** first reads `memory.deletePreview`, then opens a dialog. Its words are Paril's, from Q22 (DR-1 and DR-2), exactly. The memory's title, quoted, escaped and wrapped, stands between them (Paril, 23 Dec). Below them:
  - the memories that only this one leads to, if any, and DR3;
  - the links that will go (M4 OP6's `linkedFrom`, project names included), with `linkedFromMore`.

  Cancel comes first and has focus. Delete sends the preview's commit as `base`. A new commit while the dialog is open reads the preview again (LD4): DR-10 shows directly above the buttons, in the part that doesn't scroll, and the choice is back at "Keep them". Cancel stays on while a delete runs. While the preview loads the dialog shows LD-1; a failed read shows LD-3 and Try again. A refusal of the delete shows inside the dialog. A root `keepUnder` reads "the top level".

  **A secret in the title.** A `secret` problem whose path is a deleted entry shows DR-14 in the dialog, naming the variable, or the kind of key as PB-30 does, with a button that opens that memory's edit form. The refused title isn't shown between DR-1 and DR-2. With "Delete them too", the memory is named by its row in the dialog's own list. Delete is off while the choice on screen includes a memory refused this way, until it is read again or its title changes.
- **DR3 Memories that hang from it** (Paril, 19 Dec, M4-P2 (a)). Two choices: "Keep them" (chosen at first), moved up under `keepUnder`, which is named; or "Delete them too", with their whole number, cut list or not, which is sent as `count`. They are listed by title, with how many more when the list was cut. With `delete`, Q22's two lines stay and DR-8 adds that each can be restored on its own.
- **DR4 After a delete** the page goes back to the list, focus goes to its heading, and DR-9 is announced.
- **DR5 Restore** (Q23 (a)), from an older version or a deleted entry, reads `memory.restorePreview` and opens FM1's form filled with its draft:
  - DR-11 says which version it is, and that Save brings back this one memory;
  - `droppedLinks` are listed by title, or as DR-13 with none;
  - for a deleted memory, "Under" offers `parents` first and then the picker. The first of `parents` is chosen. With none, the user must choose. Until then Under reads LN-6, in the stand-in style (ES9), and Save refers to it (`aria-describedby`).

  For a memory that still exists, DR-11b says that its links go back to how they were in that version. Restore from an older version of a deleted memory sends that version's commit and asks for Under. On `staleBase` a restore reads `memory.restorePreview` again and takes its links and `droppedLinks`; the typed fields stay.

  **The memory changed sides.** A Restore form follows the newest `memory.restorePreview`, never FM-16. If the memory now exists, "Under" goes, no `parent` is sent, and DR-15 shows. If it is now deleted, "Under" appears with nothing chosen, and DR-16 shows. The typed fields stay, and Save is off until the user has seen the line and, for DR-16, picked a place. DR-15 also stands beside Restore, whole, until it is pressed or the user leaves the form; the one at the top stays.

  A restore shows kind and scope as text, as FM3 does, since neither can change (M4 OP9: another kind is refused, and `scope` names the memory). For a deleted memory, Under is a choice over that memory's own scope, Top level included. For a memory that still exists there is no Under, and its place doesn't change.

  Save reads "Restore", sends `memory.restore` and opens the restored memory's page, as FM2 does for a new one. If the user has left the form, the page doesn't open and FM-13 is announced. Problems show as PB1 says, so a repeated title or a dead reference can be fixed here (A19).
- **DR6 A moved base.** On `staleBase`, Pin shows FM-14 after a re-read. The delete dialog reads its preview again and says DR-10, and the choice goes back to "Keep them". The user presses again.

## The divider line (TL), M5c

- **TL1 The line** (Q25 (a)). When `taskFinished.memories` is there (M3 DV1), the divider shows one quiet line after its last line of svapna's own (O9 E2), so after the check lines (O9 G10) and after Usage: the agent's label (O9 E2) and the titles, in order, each a link, in quotation marks (ES9), which are part of the link's name. `memoriesMore` shows TL-2. Older events have no field and no line.
- **TL2 A title** is the one the event holds, so a later edit doesn't change it (M3 DV2). With none, TL-3 shows, and the memory's id beside it is the link (ES9).
- **TL3 Opening.** The link opens that memory's page, in the user scope or the chat's project. Back returns to the chat, with focus on the link.
- **TL4 A deleted memory** opens the deleted list at its entry (P-S23; LD7). One that memory no longer knows, after a fresh start, shows LD-6.
- **TL5 While unavailable** the links are inert (P-S23): `aria-disabled`, still reachable by Tab, with the reason as their description and tooltip (TL-4). While `held` they work and show the last accepted memory. While held with nothing accepted, a link opens the page with SN3. While `starting` the link works and the page shows LD-2. While disconnected it works and the page follows LD6.

## Methods each PR sends

| PR | Methods (M4) |
|---|---|
| M5a | `getStatus`, `scopes`, `graph`, `node`, `history`, `version`, `deleted`, `outsideChange`, `outsideFile`, `checkOutside`, `acknowledge`, `revert`, `startFresh`, `recheck`, `checkCodeRefs`, `cancelCheck` |
| M5b | `create`, `edit`, `pin`, `relink`, `group`, `deletePreview`, `delete`, `restorePreview`, `restore`, `head` |
| M5c | `counts`, `chatNotices` |

All are under `memory.`, and the app reads one notification, `memory.status`. A page never has more than 6 running at once, under M4 SV3's 8; diffs wait their turn.

**State in the app** (a sketch, in memory only): `memory: { status, pages: Map<scope, { commit, graph, counts, refs }>, drafts: Map<key, { base, start, draft, error }>, write: { busy, error } }`, `chatNotices: Map<chatId, notices>`, and the `mainView` case of PG2.

## Not in M5

- Any safety rule beyond M4's DI (P-S15).
- A graph drawing, a search over memory text, a control for `immune` (Q11 (d)), changing a memory's kind or scope, removing a project's memory as a whole.
- "Delete forever", and taking all memory back to an earlier commit (Q22 (a), Q23 (a); P-S21).
- A list of memories the agent opened but didn't declare (Q25 (a)).
- The morning note and anything a dream writes (V2.5).

## Must nots

- **MX1** No memory method that changes anything is sent without a press in this window, and none is repeated by itself.
- **MX2** No text from memory is shown unescaped anywhere, in a name, a tooltip or an announcement included.
- **MX3** Nothing in memory text can be clicked, fetched or run.
- **MX4** No cut, dropped or unreadable part is hidden. Every file and every line of a change that can be accepted can be reached (HC3).
- **MX5** No accept is sent for a change whose list is still loading, couldn't be read or was `capped`.
- **MX6** No typed text is lost to a refusal, a moved base, a hold or a dropped connection.
- **MX7** No raw code, reason or check name is shown (O9 E5), and no string says "sandbox", "guarantee" or "proved" (P2.6 A14).
- **MX8** No page makes a model call.

## Acceptance checks

With vitest and the fake relay of `app/src/tests/harness.tsx`. No network, no model calls.

**M5a**
- **M5-A1 Ways in.** "Memory" opens the user page; a group's button opens its project. The badge follows ST2 through `ok`, `held`, `unavailable` and back, and no group has one. A project with memories and no chats is listed.
- **M5-A2 Every state** of LD7's table, for each page, the moved-commit retry and its end included. Checks are asked only after the first paint, and leaving cancels them.
- **M5-A2b Way out.** Back and Escape from every page and form, to a chat, settings, the draft form and the start screen, and with the page before gone. A sidebar button pressed on a memory page starts afresh. Each of KB4's exceptions. One press, and a held key, back to a chat with a running answer: the answer goes on.
- **M5-A3 The tree.** A shared memory under both parents, a cycle's stop, a user memory in a project, the filter, and every key of KB1.
- **M5-A4 Escaping.** One fixture with bidi, zero-width, control, tag and line-break characters in a title, summary, hint, body, symbol, path, snippet, project path, diff line, problem title and divider title. Each shows its mark, in names and tooltips too.
  - Each construct that ES5 leaves out (a link, an autolink, an image, raw HTML, a comment, a character reference, an unused definition, a footnote, an info line) opens "As written", with Formatted off.
  - The formatted view, driven directly with a link, an autolink, an image, a `javascript:` address and `&#8238;`, draws no `a` or `img` and shows every part.
  - A body holding the literal characters `<U+202E>` beside a real one: they look different. A body with a heading "History" doesn't join the page's outline.
  - A memory titled "Top level", one titled "Pinned Protected", and one that ends a sentence are each told apart from svapna's own words (ES9). A memory whose title is a mark's own words doesn't look like, or read as, that mark.
- **M5-A5 A memory's page** shows every `MemoryNode` field; each ND4 state; each row of ND7a; an outside version.
- **M5-A6 The held card.** List, unexpected files, `capped`, `more`, each diff case, `absent`, `foreign` and no `last`. Accept is off in each HC6 case and sends the shown `live`. The first 20 diffs open one after another, and none is read after leaving, while disconnected or during a re-read. Accept comes after the last change, and is off with its reason until those 20 are in; one that fails keeps it off, with Undo on, until a retry works or the card is read again. A wrapped line never starts in the sign's column. HC-21 shows in both places, and so does HC-17. HC-33 shows only while Accept is out of view, sends nothing and never focuses Accept. Show more reaches the last file and the last diff line. Undo asks once, and works when every read failed. A moved `live` or `last` is read again and nothing is sent. Accept is off after `outsideUnreadable` and on after `busy`.
- **M5-A7 Not working.** Each reason's words, the two git reasons with a badge and no chat notice. Check again, ending in each state; Start fresh only after its dialog, which closes when the status changes and sends `seen`.
- **M5-A8 The notice in a chat with no task,** while held, while unavailable, and after each ended.

**M5b**
- **M5-A9 Forms.** Create in both scopes, edit, restore of a version and of a deleted memory with and without parents. Each sends exactly M4's shape, links untouched. Restore can be pressed with nothing typed. The delete dialog's heading and text equal Q22's words, with the memory's quoted title between the two and nothing else. A title that holds a secret shows DR-14.
- **M5-A10 Problems.** Every code of M2 and M1 and every reason of M4 ER2 gives a plain line with no raw name, at the right field or item. Removing a refused reference lets the save through.
- **M5-A11 A moved base.** Each case of FM7, from `staleBase` and from `memory.status`. Another window's link change survives "Keep my text". A status that arrives before the window's own answer says nothing. A lost answer ends in each of FM9's three cases. The typed text is there each time, and no second write is sent without a press.
- **M5-A12 Held or unavailable** turns every write button off, with its reason, and keeps an open draft.
- **M5-A13 Links.** Reorder, add, remove, move, group from the top level and from a heading; an orphan refused by name.

**M5c**
- **M5-A14 The line** with 1, 50 and more memories, a missing title, a deleted one, an unknown one, while held, while held with nothing accepted, and while unavailable.
- **M5-A15 Use counts** on both lists and on a memory's page, asked only after the first paint, with a user memory's own number of tasks on a project's list.
- **M5-A16 The notice at a task** that met the hold, after a reload, after a reconnect, and after the hold ended.

**Every PR:** the copy test of P2.6 A14 over the new strings, each string equal to the approved appendix, and before and after screenshots (`scripts/tests/ui-shots.ps1`).

## Contradictions and gaps in the sources

1. **The order of PRs.** The plan puts the chat notice in M5a and says M5a needs M4 PR1 and PR2. M4 puts `memory.chatNotices` in PR3, which waits for M3 PR2. So SN4 lands in M5a and SN5 in M5c, with the use counts. P3 has no release before M5c, so no user sees the gap.
2. **Unknown codes.** M4's draft said one "shows with its name". O9 E5 says no raw code is ever shown. PB2 follows O9 E5, and M4 drops the sentence.
3. **Escaping first** (M4's draft of DI2) isn't enough for Markdown, and it makes a mark look like typed text. ES5 escapes after parsing, and M4 DI2 now says the same.
4. **"Reload"** (P-S20) and "keeps what the user typed" (M4 WR2) pull apart when the same memory changed. FM7 offers both.
5. **O9 E5's "no raw error"** and memory's log lines. UN1 gives the log button where the user could do nothing with the reason itself.
6. **"Links" under "Edit directly"** (deep dive 8). They have their own form, so a text edit never changes where a memory sits, and `protected` stays right (A15).
7. **Q22's dialog says "Delete this memory?"** also when others are deleted with it. DR3 adds a line and leaves the decided words alone.

### For M4: answered by the reviewer

| | Asked | Ruling |
|---|---|---|
| 1 | `MemoryProblem` carries the details M5 has to word | Accepted: `what?`, `cause?`, `paths?` |
| 2 | Whose restore it was | Accepted as `own` on each version, for every action (ND7a) |
| 3 | Drop "shows with its name" | Accepted |
| 4 | DI1 and DI2 say more | Accepted, except escaping before parsing (ES5) |
| 5 | A limit on an outside file's title | Accepted, and widened to paths and to titles that hold a secret |
| 6 | M2's limits as generated constants | Accepted (FM5) |
| 7 | `chatNotices` moves to PR2 | Declined. It stays in M4 PR3, and SN5 is M5c's |
| 8 | The `...More` fields as counts | Accepted; `count` is the whole number of orphans (DR3) |

## Decided by Paril (19 Dec)

**M5-P1. The words on the Memory page. Decided: (a),** the appendix is approved before the page is built, and each PR's screenshots are a second look (Paril accepted recommendations 19 Dec). TR-17, and any string added after he was asked, gets its look with those screenshots. The item as it was put to him:
- *The ones to really read.* The appendix is long. These ten groups warn about lost data or security, so please read at least them:
  1. **Deleting a memory** (your own words from Q22, unchanged).
     - DR-1: "Delete this memory?"
     - DR-2: "svapna stops using it, but its text stays in the memory history on this PC, so you can restore it. If it holds a password or key, change that password or key too."
  2. **Deleting the memories under it too.** One press can delete many; each comes back one at a time.
     - DR-6: "Delete them too (<n>)"
     - DR-8: "Each can be restored on its own."
  3. **Start memory fresh.** All memory, for every project, is set aside, and svapna can't load it again.
     - UN-18: "Start memory fresh?"
     - UN-19: "All memory, for every project, is set aside, and svapna starts with an empty one. The old files move to a new folder in <data folder>, with a name that starts with memory.broken-. svapna doesn't delete them, and can't load them again. If they hold a password or key, it stays in that folder."
     - UN-20: "Cancel", "Start fresh"
  4. **Accepting a change made outside svapna.** It puts text svapna didn't write in front of every later agent call.
     - HC-2: "Something other than svapna changed the memory on this PC. svapna did not write the text below."
     - HC-15: "svapna's checks found no problem in how this change is written. They don't judge what it says. Read it before you accept it."
     - HC-19: "Accept the change", "Undo the change"
  5. **Undoing it.** The undone change can't be brought back from the app.
     - HC-20: "Undo puts memory back as it was before. svapna keeps the undone version on this PC, but this page can't bring it back."
     - HC-27: "Undo this change?"
     - HC-28: "Memory goes back to how it was before the change. svapna keeps the undone version on this PC, but this page can't bring it back."
     - HC-29: "Cancel", "Undo the change"
  6. **Secrets.** These name a variable and never a value.
     - PB-30, one of: "This holds the value of <name>.", "This holds a private key." or "This holds a key saved in svapna." Then: "Memory never stores those. Take it out. A version saved earlier still holds it."
     - DR-14: "This memory's title holds the value of <name>, and a deleted memory keeps its title. Edit the title first, then delete it.", with the button "Edit the title"
     - PB-88: "svapna couldn't check the text for your keys, so nothing was saved. Try again." On the card: "svapna couldn't check the text for your keys, so the change wasn't accepted. Try again."
  7. **Deleted or set-aside text stays on this PC.**
     - DL-4: "svapna doesn't use these. Their text stays in the memory history on this PC, so you can restore them."
     - UN-19's last line: "If they hold a password or key, it stays in that folder."
  8. **A save that may not have happened, or text you must copy out.**
     - FM-16: "This memory was deleted somewhere else, so this can't be saved. You can still copy your text."
     - FM-18: "The connection dropped while saving, so svapna can't tell if it worked. Look at the list before you do it again."
  9. **What a later version will do.**
     - ND-16: "You wrote or changed this memory's text. svapna marks it so that its own later rewriting leaves it alone."
     - FM-4: "A pinned memory keeps its place when svapna later tidies memory by itself. Nothing does that yet."
  10. **The divider line.** It is the agent's claim, not svapna's.
      - TL-1: "The agent says these memories helped:"
- *Part of svapna:* everything the user reads about memory in the app: the Memory page, its forms and dialogs, the badge, the lines in a chat, and the list on a finished task.
- *Why it came up:* the app's copy is yours to approve. The appendix holds every string, with Fable's 17 corrections and the nine strings added by the rulings on the test questions (LN-7, DR-15, DR-16, ND-54, ND-55, HC-32, PB-86b, TR-16, TR-17). Only the delete dialog's words are decided (Q22). Three choices matter most, because they repeat everywhere:
  - what a memory, a heading and the four kinds are called ("Heading", "Preference", "Convention", "Pointer");
  - how an outside change is named ("Memory was changed outside svapna", with "Accept the change" and "Undo the change");
  - how the divider credits memories ("The agent says these memories helped:"), which is the agent's claim, not svapna's.
- *Options:*
  - (a) Approve the appendix as it is, with any edits you want, before M5a is built.
  - (b) Approve each PR's strings with its screenshots. You see them in place, and tests that pin the words change if you edit them.
- *Recommendation: (a),* with the screenshots of each PR as a second look. Fable agrees. One thing you could cut: a memory's page (ND-13) shows four use numbers, and Q16 decided two, opened and declared. "Shown at the start" and "listed" help you repair a hint.

## Settled by the reviewer

Fable, 19 Dec 2026. On Paril's veto list.

### Planner defaults

| | Default | Ruling |
|---|---|---|
| VD1 | A third button in the group head (PG1) | Accepted |
| VD2 | Accept is off while the check runs and while it shows problems (HC6) | Accepted, with "Check this change again" beside the problems |
| VD3 | Accept takes one press (HC6) | Changed: Accept is one press, Undo asks once (HC7) |
| VD4 | The first kind by scope (FM2) | Accepted |
| VD5 | The app never retries a write (MX1, FM9) | Accepted |
| VD6 | On a changed memory the user picks Reload or Keep my text (FM7) | Accepted, with M5-1's rule for links |
| VD7 | Save stays on over a limit (FM5) | Accepted |
| VD8 | Links in their own form (LN1, LN2) | Accepted |
| VD9 | 3 reads, then "Try again" (LD3) | Accepted |
| VD10 | Titles cut at 200 characters in lists (ES3) | Accepted |
| VD11 | The body opens "As written" when formatting would hide something (ES5) | Accepted, with a list of what is allowed |
| VD12 | Chat notices can't be dismissed (SN7) | Accepted |

### Findings applied

| Finding | Where |
|---|---|
| M5-1 "Keep my text" never undoes another window's link change | FM7, M5-A11 |
| M5-2, AG-M5-1 The formatted body | ES5, M5-A4 |
| M5-3 Everything accepted can be reached (with M4-4) | HC3, MX4 |
| M5-4 Titles and svapna's own words (with M4 DI7) | ES9, KB1 |
| M5-5 Undo asks once | HC7 |
| M5-6, AG-M5-4 The window's own write and its status | FM8, LD8 |
| M5-7 The "Start memory fresh" dialog (with S-6) | UN4 |
| M5-8 A secret in a deleted title | DR2 |
| M5-9, AG-M5-2, AG-M5-5 The card's states; `last` beside `live` (M4-5) | HC5 to HC9, LD7, TL5 |
| M5-10, AG-M5-3 Restore and links | DR5 |
| M5-11 A lost answer | FM9 |
| M5-12 Smaller fixes | PB5, ND7a, ND8 |
| AG-M5-6 When task notices are asked for | SN5 |
| AG-M5-7 Restore can be pressed | FM5 |
| AG-M5-8 Problem words outside a form | PB1 |
| AG-M5-9 Retries and diffs | PB5, HC4 |
| AG-M5-10 An open form when memory stops working | LD7 |
| AG-M5-11 Counts and task notices are M5c's | PRs, LD5 |
| AG-M5-12 A user memory's own number of tasks | TR6 |
| AG-M5-14 The link from a missing memory, and Back | LD7 |
| AG-M5-15 Check again that ends in a hold | UN2 |
| AG-M5-16 Forms and drafts | FM2, FM4, FM6, LN5, DR5 |
| AG-M5-17 Group, the delete dialog, `unknownProject` | LN4, TR7, PB3, PB5, DR2 |
| AG-M5-18 Two scopes on one page | LD1, TR3, TR4, ND3 |
| AG-M5-19 Missing strings | ND6, ND7a, the appendix |
| AG-M5-20 Keyboard and keys | KB1, KB5, ES8 |

AG-M5-13 was rejected. AG-M5-21 repeats the correction to FM-4.

### Test questions (Fable, 19 Dec)

From `m5-memory-view-tests.md`, SQ1 to SQ51, and `m1-memory-repo-tests.md`, Q42.

| Question | Where |
|---|---|
| SQ1 Comparing after a lost answer | FM9 |
| SQ2 Later parts of the outside list | HC8 |
| SQ3 Limits in the link forms | LN1, LN-7 |
| SQ4 A restore whose memory changed sides | DR5, DR-15, DR-16 |
| SQ5 Other drafts after the window's own write | FM8 |
| SQ6 What opens "As written" | ES5 |
| SQ7 Missing strings | ND8, HC3, PB5, ND-54, ND-55, HC-32, PB-86b |
| SQ8 Code-reference states | ND4, ND-31 |
| SQ9 A check with unchecked references | TR8 |
| SQ10 Every draft can be reached | LD8, FM6, TR-16 |
| SQ11 Accept when the check couldn't run | HC6 |
| SQ12 Which stored values show | FM7, FM9 |
| SQ13 What "<n> memories" counts | KB5 |
| SQ14 What must be reachable | MX4 |
| SQ15 Which chats show SN4 | SN4 |
| SQ16 `more` in task notices | SN5 |
| SQ17 Back to a list | PG3 |
| SQ18 Save on the link and Group forms | LN7 |
| SQ19 Draft keys | FM6 |
| SQ20, SQ21 The kind's default; leaving while adding | FM2 |
| SQ22 Formatted on an older outside version | ND7 |
| SQ23 Accept with `more` | HC6 |
| SQ24 Divider links while starting or disconnected | TL5 |
| SQ25 Local times | ND6 |
| SQ26 Unsaved drafts where there is no list | FM6, TR-17 |
| SQ27 File found, symbol unchecked | ND4 |
| SQ28 Naming an Edit or Restore draft | FM6 |
| SQ29 Order of UN-2 and the reason | UN1 |
| SQ30 Start memory fresh in the bottom bar | HC9 |
| SQ31 A changed root's name | HC2 |
| SQ32 Order of the changes, and the first 20 | HC2, HC4; M4 OC1 |
| SQ33 A file that can't be read | HC4, HC6 |
| SQ34 When the check is sent, and what counts as read | HC5, HC6 |
| SQ35 What 64 KiB counts | FM5 |
| SQ36 Kind, scope and Under on a restore | DR5 |
| SQ37 The undo dialog's button | LO1 |
| SQ38, SQ49 Names in "Unsaved drafts" | FM6 |
| SQ39 Escape in a filter with text | KB4 |
| SQ40 Focus in the picker | KB3 |
| SQ41, SQ50 Back after a save that opens a page | PG3, DR5 |
| SQ42 The counts beside Show more and Accept | LO5, HC6 |
| SQ43 How many unexpected files show | HC2 |
| SQ44 Which boxes hold Escape | KB4 |
| SQ45 The user scope's name on a form | LO6 |
| SQ46 When "Go to the end of the change" shows | HC7 |
| SQ47 Accept waits for the whole list (Paril, 23 Dec) | HC6 |
| SQ48 Words for an unchecked reference on the card (Paril, 23 Dec) | PB2 |
| SQ51 A later part that can't be read | HC6 |
| Six points from M5a's code (Fable, 23 Dec) | PG3, LD6, TR8, HC9, UN2, KB5, TR-13b, PB-60b |
| Two more: Try again on a page, and the start check's count (Fable, 23 Dec) | LD7, UN1, UN2, KB5 |
| A reference whose commit is gone, on the list (Fable, 23 Dec) | TR8, ND4, ND-24 |
| Five points from the real screens beside the picture (Fable, 23 Dec) | HC1, HC6, HC7, HC9, TR7, PG4, ND7, ND-3, SN4 |
| An "as written" block wraps; a code block or table in formatted text scrolls in its own box (Fable, 23 Dec) | ES6, KB8, job walk 5 |
| Words on adding and editing, and a lost save beside Save (Fable, 23 Dec) | FM9, FM-19, DR1, DR2, DR5, DR-14, LO1 |
| Drafts whose row isn't in view, a lost edit that wasn't saved, and the reason while disconnected (Fable, 23 Dec) | FM4, FM6, FM9, FM-18b, LD8 |
| The divider's line after Usage, its titles in quotation marks, and no numbers before a first finished task (Fable, 23 Dec) | TL1, TR6, ND5 |
| The warning beside Restore, a save that lands late, and DR-10 above the buttons (23 Dec) | DR5, FM9, DR2 |
| M1 Q42 A version with no time | ND6 |

### The picture (Fable, 23 Dec)

Three independent reviews of the picture, then Fable's rulings.

| Item | Where |
|---|---|
| Undo in the bar, Accept after the last change | LO2, HC6, HC7 |
| Accept is off while one of the first 20 changes is being read or failed to load | HC4, HC6 |
| The first 20 changes open by themselves | HC4 |
| Changes wrap, with no height limit | HC4, KB8 |
| Problems above the changes; the reason beside Accept | HC5, HC6 |
| HC-21 also beside Accept (second review) | HC8 |
| HC-2 left out when nothing outside can be read | HC1 |
| Back from a list opened in the sidebar | PG3 |
| Escape goes back (Paril, issue #254) and its exceptions; it never also stops an answer | KB4 |
| Where Discard changes lands; Arrange and Group drafts are listed | FM6 |
| Change links, Move and the menu | ND10 |
| Lists of 10; 3 in the delete dialog (second review) | LO5 |
| No Arrange, Group or filter with no memories | TR7 |
| Marks as quiet text | LO3, ES9 |
| "Go to the end of the change" (new words) | HC7, HC-33 |
| Unexpected files first; HC-17 also at the top; one Try again for every failed change | HC2, HC5, HC6 |
| Low windows; dialog width | LO7, LO8 |
| "Keep my text" first; the reason beside Save; when the page may scroll by itself | FM7 |
| A refusal at the top of the form | PB1 |
| Group says where the heading goes (new words); the project's name; "All projects" in the lists of links | LN4, LN-8, ND1, LN8 |
| The delete dialog: the title, the order, and when Delete is off | DR2 |
| What "And <n> more." counts | LO5 |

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
| P-S15 (M4 owns the safety of what M5 shows) | ES |
| P-S18 (the escaping rule and its tests are M5a's; the card shows the problems) | ES, HC5, M5-A4 |
| P-S20 (a stale base offers a reload) | FM7 |
| P-S21 (Q22 (a) and Q23 (a) add no operation; Q19's problems are M5b's) | Not in M5, PB1 |
| P-S23 (a divider link to a deleted memory, or while unavailable) | TL4, TL5, DL3 |

## Appendix: copy (approved by Paril, 19 Dec, M5-P1)

Every new string, with Fable's corrections. `<...>` is filled in and escaped (ES1). " / " separates alternatives, " · " separate controls. A count of exactly 1 uses the singular. "Source" names a decided wording.

### Pages and loading

| Id | Where | Text | Source |
|---|---|---|---|
| PG-1 | Sidebar foot | Memory | P2 |
| PG-2 | Group head button | Memory for <name> | |
| PG-3 | Heading | Memory for all projects | deep dive 8 |
| PG-4 | Heading | Memory for <name> | |
| PG-5 | Above the list | What svapna remembers in every project. A new task starts with the top level, and the agent can open the rest. | |
| PG-6 | Above the list | What svapna remembers in this project. A new task starts with the top level, and the agent can open the rest. | |
| PG-7 | Button | Back | |
| PG-8 | Section | Projects with no chats | M4-P3 |
| PG-9 | No record | A project svapna has no folder for | |
| PG-10 | Cut list | And <n> more projects. | |
| PG-11 | Heading, no record | Memory for a project with no folder | |
| LD-1 | Loading | Loading memory… | |
| LD-2 | `starting` | svapna's memory is starting… | |
| LD-3 | `notReady`, `busy` | svapna couldn't read memory just now. | |
| LD-4 | Commit kept moving | Memory is changing too fast to show. | |
| LD-5 | Button | Try again | |
| LD-6 | Gone | This memory isn't there any more. | |
| LD-6b | Link, when it has an entry | See it in deleted memories | |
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
| TR-11 | Counts | Use in the last <n> finished tasks. · opened <n>, declared <n> · in the last <n> tasks in all projects | Q16 |
| TR-12 | Code check | Checking code references… | |
| TR-13 | Code check failed | Some code references couldn't be checked. · Check again | |
| TR-13b | Code check done, announced (`<n>`: memories marked TR-5 on a list, references with ND-22 or ND-23 on a memory's page) | Code references checked. / Code references checked. <n> out of date. | |
| TR-14 | Buttons | Add a memory · Arrange the top level · Group under a new heading · Deleted memories | Q9 |
| TR-15 | Mark, a draft | Unsaved changes | O9 S-35 |
| TR-16 | Above the list | Unsaved drafts | |
| TR-17 | An Add draft with a blank title, muted (ES9) | A new memory with no title yet | |

### A memory

| Id | Where | Text | Source |
|---|---|---|---|
| ND-1 | Labels | Summary · When to open it · Text · Links · Code references · Use · Evidence · History · Details | |
| ND-2 | Switch | Formatted · As written | |
| ND-3 | On the switch, `outside` | Not written by svapna, so it's shown as written. / Not written by svapna. (when ND-4 shows too) | |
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
| ND-16 | Protected | You wrote or changed this memory's text. svapna marks it so that its own later rewriting leaves it alone. | A15 |
| ND-17 | Older version | This is how the memory was on <time>. | |
| ND-18 | Link target gone | A memory that isn't there any more | |
| ND-19 | Cut history | Older versions aren't listed. | |
| ND-20 | Reference state | Checking… | |
| ND-21 | Reference state | Found on <branch>. / Found at its commit. | |
| ND-22 | Stale, file | Out of date: this file isn't on <branch> any more. / Out of date: this file isn't there any more. | Q11 |
| ND-23 | Stale, name | Out of date: <name> isn't in this file on <branch> any more. / Out of date: <name> isn't in this file. | Q11 |
| ND-24 | `commitGone`; cause `commitMissing` | The commit it was recorded at isn't in this checkout. | A11 |
| ND-25 | `noCheckout`, `mismatched` | Not checked: svapna doesn't know where this project's folder is now. | |
| ND-26 | `notGit` | Not checked: the project's folder isn't a git repository. | |
| ND-27 | `gitMissing`, `gitTooOld` | Not checked: git is missing or too old. | |
| ND-28 | `partialClone` | Not checked: the file isn't downloaded in this checkout. | |
| ND-29 | `noDefaultBranch` | Not checked: its branch is gone, and svapna found no main branch. | |
| ND-30 | `timedOut`, `cancelled`, `gitFailed`, `notCheckedYet`, unknown | Not checked this time. · Check again | |
| ND-31 | `invalid` | Can't be checked: the reference doesn't point to anything here. | |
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
| ND-50 | History | You restored a memory under it | |
| ND-51 | History | Changed by svapna | |
| ND-52 | Can't be opened | This version can't be read. | |
| ND-53 | Buttons | Edit · Pin / Unpin · Move · Change links · Add a memory under this · Group under a new heading · Delete · Restore this version | |
| ND-54 | Evidence labels | Date · Source · Project · Snippet · Fingerprint | |
| ND-55 | `userTyped`, `userPasted`, `repo`, `toolOutput`, unknown | You typed it · You pasted it · From the project's files · From a tool's output · Other | |
| ND-56 | Protected | Not protected | |
| ND-57 | Relation in Linked from | leads here · may conflict | Q7 |
| ND-58 | History, any other action by the user | You changed it | |
| ND-59 | Written by | You · svapna | |
| ND-60 | Where | All projects · This project | Q6 |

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
| HC-7b | A set-aside memory | set-aside memory: svapna won't use it or show it. | |
| HC-8 | Unexpected files | Files that don't belong in memory. svapna didn't read them. | |
| HC-9 | Cut lists | And <n> more changes. / And <n> more files. | |
| HC-9b | Buttons | Show more · Show more of this change | |
| HC-10 | Loading | Reading the change… | |
| HC-11 | Not read in time | svapna couldn't read the change in time. You can try again. / svapna couldn't read the change in time. You can try again, or undo it. (only when `canRevert`) | |
| HC-12 | `capped` | This change is too large to show in full, so svapna can't accept it. | |
| HC-13 | `absent` | svapna's memory no longer points to any version. | |
| HC-14 | `foreign` | svapna's memory points to something svapna can't read. | |
| HC-15 | Check passed | svapna's checks found no problem in how this change is written. They don't judge what it says. Read it before you accept it. | |
| HC-16 | Problems | svapna can't accept this change: | Q20 |
| HC-17 | Check failed | svapna couldn't finish checking this change. It checks again when you accept. · Check this change again | |
| HC-18 | Checking | Checking the change… | |
| HC-19 | Buttons | Accept the change · Undo the change | Q20 |
| HC-20 | Above Undo | Undo puts memory back as it was before. svapna keeps the undone version on this PC, but this page can't bring it back. | M1 X4 |
| HC-21 | Moved | Memory changed again. This is the change as it is now. | |
| HC-22 | Ended, announced | Change accepted. / Change undone. / The change is gone. | |
| HC-23 | Diff | Cut here: the change is longer than svapna shows. | |
| HC-24 | Diff | This isn't text, so svapna can't show it. | |
| HC-25 | Diff | Only the line endings changed. | |
| HC-26 | Accept is off, unexpected files | It has files that don't belong in memory, so svapna can't accept it. | |
| HC-27 | Undo dialog heading | Undo this change? | |
| HC-28 | Undo dialog | Memory goes back to how it was before the change. svapna keeps the undone version on this PC, but this page can't bring it back. | M1 X4 |
| HC-29 | Undo dialog buttons | Cancel · Undo the change | |
| HC-30 | Accept is off, no other cause | svapna can't accept this change. | |
| HC-31 | In flight | Accepting… · Undoing… | |
| HC-32 | A path with `cut` or `pathCut` | This path is longer than svapna shows. | |
| HC-33 | Button beside Undo (added 23 Dec) | Go to the end of the change | |
| HC-34 | Accept is off, `more` above 0 (23 Dec) | svapna can't accept this change until all of it is listed. Show more, above, lists the rest. | |

### Memory isn't working

| Id | Where | Text | Source |
|---|---|---|---|
| UN-1 | Heading | svapna's memory isn't working | |
| UN-2 | Second line | Chats and tasks still work, without memory. | |
| UN-3 | `gitMissing` | svapna's memory needs git, and git isn't installed. Install it, then check again. | |
| UN-4 | `gitTooOld` | svapna's memory needs a newer git. Update it, then check again. | |
| UN-5 | `guardFailed` | svapna found something in its memory folder that it didn't put there, so it stopped using memory. | |
| UN-5a | Under the path, `extra` | svapna didn't put this here. Don't open it. Move it out of the memory folder, then check again. | Paril, 24 Dec |
| UN-5b | Under the path, `link` | This is a link, not a real file or folder, and svapna doesn't follow links in its memory folder. If you put it there, put the real file or folder back in its place. Otherwise delete the link, which leaves what it points to alone. Then check again. | Paril, 24 Dec |
| UN-5c | `guardFailed`, `shared` | A file in svapna's memory folder is shared with another place on the same disk, so svapna stopped using memory. | Paril, 24 Dec |
| UN-5d | Under the path, `shared` | Don't delete this file: it is most likely part of svapna's memory. A second copy of the memory folder on this disk shares it. Copying the folder with `git clone` or some backup tools does that. Delete that copy, or move it to another disk, then check again. | Paril, 24 Dec |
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
| UN-19 | Dialog | All memory, for every project, is set aside, and svapna starts with an empty one. The old files move to a new folder in <data folder>, with a name that starts with memory.broken-. svapna doesn't delete them, and can't load them again. If they hold a password or key, it stays in that folder. | M1 B2, B7 |
| UN-20 | Dialog buttons | Cancel · Start fresh | |
| UN-21 | Failed | svapna couldn't move the old memory aside. Another program may have it open. Try again. | |
| UN-22 | In flight | Starting fresh… | |

### Forms

| Id | Where | Text | Source |
|---|---|---|---|
| FM-1 | Headings | Add a memory · Edit "<title>" · Restore "<title>" | |
| FM-2 | Fields | Title · Summary · When to open it · Text · Code references · Pinned · Where · Under · Kind | |
| FM-3 | When to open it, help | Say when an agent should open this, for example "Before changing the database schema". | |
| FM-4 | Pinned, help | A pinned memory keeps its place when svapna later tidies memory by itself. Nothing does that yet. | Q9 |
| FM-5 | Where | This project · All projects | Q6 |
| FM-6 | Kinds, help | Heading: groups other memories. · Preference: how you like things done. · Convention: how a project does things. · Pointer: where something is. | Q5 |
| FM-7 | Count | <n> of <limit> characters / <n> of <limit> bytes / <n> over the limit | |
| FM-8 | Reference buttons | Add a reference · Remove | |
| FM-9 | Reference help | The branch and commit come from the project's folder as it is now. | Q10 |
| FM-10 | `noHead`, `noCommits` | svapna couldn't read the project's branch and commit. / This project has no commits yet, so it can't be referenced. | |
| FM-11 | Buttons | Save · Discard changes · Restore · Cancel | O9 S-34 |
| FM-12 | In flight | Saving… | |
| FM-13 | Done, announced | Saved. | O9 S-36 |
| FM-13b | A save that failed after the form was left | Not saved: <the form's heading> | Paril, 24 Dec |
| FM-14 | `staleBase`, not this memory | Memory changed somewhere else. Nothing here was affected. Press Save again. / Memory changed somewhere else. Nothing here was affected. Press it again. (for Pin) | P-S20 |
| FM-15 | This memory changed | This memory was changed somewhere else since you opened it. The saved text is shown under yours. · Keep my text · Reload | P-S20 |
| FM-16 | Deleted meanwhile | This memory was deleted somewhere else, so this can't be saved. You can still copy your text. | |
| FM-17 | Parent gone | The memory you chose to put this under isn't there any more. It goes to the top level unless you pick another. | |
| FM-18 | Answer lost | The connection dropped while saving, so svapna can't tell if it worked. Look at the list before you do it again. | |
| FM-18b | Answer lost, not saved | The connection dropped before this was saved. Press Save again. | |
| FM-19 | Saved value | Saved now: <value> (for Pinned: Pinned / Not pinned) | |
| FM-20 | 10 references | A memory can have at most 10 code references. | |
| FM-21 | Over 64 KiB, `tooLarge` | This is far too long to save. | |
| FM-22 | Save is off, a needed box is blank | Save needs a title. / Save needs a summary. / Save needs when to open it. / Save needs a title and a summary. / Save needs a title and when to open it. / Save needs a summary and when to open it. / Save needs a title, a summary and when to open it. (on a Restore form "Restore needs"; "a title", "a summary" and "when to open it" are the links) | Paril, 24 Dec |
| FM-23 | References hidden by Where | A memory for all projects can't point to code. Your code references are kept in case you switch back to This project. Otherwise they aren't saved. | |

### Problems and refusals

`<where>` is "This memory", "The top level", a title in quotation marks (ES9), or a path.

| Id | Code or reason | Text |
|---|---|---|
| PB-1 | `empty` | This can't be blank. |
| PB-2 | `tooLong` | Too long: <actual>, and the limit is <limit>. |
| PB-3 | `tooMany` | <where> has too many items: <actual>, and the limit is <limit>. |
| PB-4 | `badCharacter` | This has a hidden or control character memory doesn't store: <mark>. Remove it. |
| PB-5 | `duplicateTitle` | Another memory here already has this title: "<title>". / More than one memory here has this title: <path> |
| PB-6 | `rootTooLarge` | The top level is full. Group some memories under a heading, move them lower, or shorten their titles and hints. |
| PB-7 | `openOutputTooLarge` | <where> is too long to open, counting the titles and hints of what it leads to. Shorten it or link fewer memories. |
| PB-8 | `orphan` | Nothing would lead to "<title>" any more. List it somewhere first. / Nothing would lead to this memory any more: <path> |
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
| PB-24b | the same, on the card (Paril, 23 Dec) | svapna couldn't check this reference, so the change can't be accepted. Check this change again later. |
| PB-25 | `badRefPath` | Use a path inside the project, with "/" between folders. |
| PB-26 | `secretRefPath` | This file may hold secrets, so memory can't point to it. |
| PB-27 | `badRefCommit`, `badRefBranch` | That isn't a full commit id. / That isn't a branch name. |
| PB-28 | `duplicateRef`, `codeRefOnUserNode` | This reference is already here. / A memory for all projects can't point to code. |
| PB-29 | Button | Remove this reference |
| PB-30 | `secret` | This holds the value of <name>. Memory never stores those. Take it out. A version saved earlier still holds it. / This holds a private key. Memory never stores those. Take it out. A version saved earlier still holds it. / This holds a key saved in svapna. Memory never stores those. Take it out. A version saved earlier still holds it. |
| PB-40 | `duplicateId`, `idVanished`, `idMoved`, `tombstoneMismatch`, `tombstoneChanged` | <where>: svapna's record of this memory was removed or changed by hand. |
| PB-41 | `wrongScope`, `foreignEvidence`, `evidenceMissing`, `userScopeNeedsUser`, `reservedField` | <where> has details svapna doesn't allow. |
| PB-42 | `notCanonical`, `invalidPath`, `tooLarge`, `unreadable`, `newerFormat` | <where> can't be read as a memory. |
| PB-59 | Unknown code | <where> has a problem this version of svapna can't describe. |
| PB-60 | `more`, `moreProblems` | And <n> more problems. |
| PB-60b | A list of problems, announced | <n> problems / 1 problem |
| PB-61 | Heading of a list | Not saved. Fix this first: |
| PB-80 | Unknown, -32603 | Something went wrong in svapna's memory. Try again. |
| PB-81 | `notReady`, `busy` on a write | svapna's memory is busy, so nothing was saved. Try again in a moment. |
| PB-82 | `badParent` | Pick another place for this. |
| PB-83 | `badEntries` | The list changed. Pick the memories again. |
| PB-84 | `badBody` | The text can't start with a line "+++". |
| PB-85 | `tooManyChanges` | That is too many changes at once. Make fewer at a time. |
| PB-86 | `outsideUnreadable` | svapna couldn't read this part of the change, so svapna can't accept it: <path> |
| PB-86b | `outsideUnreadable`, no path | svapna couldn't read this change, so svapna can't accept it. |
| PB-87 | `outsideNewer` | This part was written by a newer version of svapna: <path> |
| PB-88 | `secretsUnavailable` | svapna couldn't check the text for your keys, so nothing was saved. Try again. |
| PB-88b | `secretsUnavailable` on the card | svapna couldn't check the text for your keys, so the change wasn't accepted. Try again. |

### Links, delete, restore and the divider

| Id | Where | Text | Source |
|---|---|---|---|
| LN-1 | Headings | Links of "<title>" · The top level · Move "<title>" · Group under a new heading | Q9 |
| LN-2 | Buttons | Add a link · Move up · Move down · Remove · List it somewhere else | O9 S-9 |
| LN-3 | Move, help | This memory is listed under: | |
| LN-4 | Last parent | It has to be listed somewhere. | |
| LN-5 | Group, help | Pick 1 to 20 memories. They move under the new heading together. | Q9 |
| LN-6 | Picker | Pick a memory | |
| LN-8 | Group, where it goes (added 23 Dec) | Under: Top level / Under: "<title>" | |
| LN-7 | "Add a link" is off | A memory can lead to at most 20 others, and can conflict with at most 10. | |
| DR-1 | Dialog heading | Delete this memory? | Q22, exact |
| DR-2 | Dialog | svapna stops using it, but its text stays in the memory history on this PC, so you can restore it. If it holds a password or key, change that password or key too. | Q22, exact |
| DR-3 | Links that go | These links to it go too: | deep dive 8 |
| DR-4 | Hanging memories | Only this memory leads to these: | R21, M4-P2 |
| DR-5 | Choice | Keep them, moved up under "<title>" / Keep them, moved up under the top level | R21, M4-P2 |
| DR-6 | Choice | Delete them too (<n>) | R21, M4-P2 |
| DR-7 | Buttons | Cancel · Delete | |
| DR-8 | With DR-6 | Each can be restored on its own. | Q23 |
| DR-9 | Done, announced | Deleted. | |
| DR-10 | Preview changed | Memory changed somewhere else. Check this again. | |
| DR-11 | Restore form | This is the version from <time>. Restoring brings back only this memory. | Q23 |
| DR-11b | Restore form, a memory that still exists | Its links go back to how they were in that version. | deep dive 9 |
| DR-12 | Dropped links | These links are left out, because the memories aren't there any more: | A19 |
| DR-13 | Dropped, no title | A memory svapna has no title for | |
| DR-14 | A secret in the title | This memory's title holds the value of <name>, and a deleted memory keeps its title. Edit the title first, then delete it. / This memory's title holds a private key, and a deleted memory keeps its title. Edit the title first, then delete it. / This memory's title holds a key saved in svapna, and a deleted memory keeps its title. Edit the title first, then delete it. · Edit the title | Q21; forms 2 and 3 after PB-30 |
| DR-15 | Restore form, the memory now exists | This memory was restored somewhere else. Restoring now puts this version's text in its place. | |
| DR-16 | Restore form, the memory is now deleted | This memory was deleted somewhere else. Pick where to put it. | |
| TL-1 | Divider | The agent says these memories helped: | Q25 |
| TL-2 | Divider, cut | and <n> more | |
| TL-3 | No title, with the id as the link | a memory | |
| TL-4 | Inert link | svapna's memory isn't working, so this can't be opened. | P-S23 |
