# Spec D12: delete forever

**Status:** reviewed by Fable, 22 Dec 2026, and Paril chose (b) for D12-P2 on 23 Dec 2026. The test cases ([d12-delete-forever-tests.md](d12-delete-forever-tests.md)) raised 24 questions, settled the same day. The last package of V2.5: it is built after dreams are switched on.

**Package:** D12 of V2.5 (issue #141). **Decided design:** [dreams.md](../deep-dives/dreams.md) Q19 (a), Q18; memory.md Q22. **Builds on:** M1 (K, S, H, B), [D1](d1-dream-state.md), [D3](d3-memory-changes.md), [D10a](d10a-note-and-undo.md).

## What this package delivers

A memory the user deletes today stays in memory's history. This removes it for real: from the history, the kept copies and everything a dream stored about it. It is for a memory that holds something that should never have been written down.

One PR for the daemon. The button and dialog are D10b's pattern (M5 DR), in the same PR.

## What goes (WH)

- **WH1 For one memory id:** every version of its file in `nodes/`, `bench/` and `tombstones/`, in every commit of `live`. Kept and rejected refs that reach one of them are deleted whole, and the dialog says how many. One that can't be read goes too, since svapna can't show that it is clean. A ref that svapna didn't make is named and never deleted.
- **WH2 In dream state:** its candidate and rejections, trace lines of its candidate and sources, found by their ids, its ledger events, notes' lines, and a waiting item it came from, which leaves with the reason `dropped`; its `pendingLeft` line stays, or D9 M1 would bring it back. A candidate that was `rejectedBefore` against this memory goes with it. A trace line, or a line of a note, that names several memories goes whole; the night's cost stays, and a note with nothing else left shows no card. Dream files that were set aside (D1 SF) can't be searched, so those folders go whole.
- **WH3 Copies in links.** Other memories never hold its title, only its id. A link to it is removed in every version.
- **WH4 What can't go,** and the dialog says so: the chat it came from (deleted on its own), chats in which the agent opened this memory or declared it, whose records hold its text or title (found from `taskFinished.memories` and the stored `memory.applied`), or opened one that links to it, whose answer listed its title and summary (`listed`), start records that showed its waiting item, and the preferences box it came from, which still hold its text, records of tasks that show its id, what the provider was sent, backups the user made, and what other memories say in their own words. Folders of a memory that was set aside (M1 B), and a trial's copy (D6 T2), are named with their path. svapna doesn't change them (M1 B7).

## How (HO)

- **HO1 When.** Memory is `ok`, no task runs, waits at a prompt or is queued (a stopped one doesn't count), no run is open or in doubt, dream state can be read, no purge waits (D10a CD4), no write waits. Otherwise it is refused with the reason. With dreams off, an open run is dropped (`cancelled`) once nothing else refuses, since nothing else would end it. For damaged dream files the refusal points to "Start dreams fresh" (D1 SF). While it runs, a new task starts without waiting only after 5 seconds, as during a tidy (M4 HK4), and then without memory.
- **HO2 A new line of commits** is built by svapna's own code from its own line, from the first commit that holds the memory, oldest first (an acknowledge whose outside commits held it counts), without WH1's files, with the same messages, times and trailers. Commit ids inside trailers are rewritten through the map. At an acknowledge, the new commit's parent is the rewritten `Svapna-Outside-From`: the outside commits themselves are dropped, and what they brought stays in the acknowledge's tree. A commit that would then change nothing is kept, so the count and the trailers stay. `Svapna-Node` and `Svapna-Restore` lines of that id are left out. `Svapna-Acknowledged` then names the same commit as `Svapna-Outside-From`. An acknowledge that has no such line becomes the first commit of the new line, without its `Svapna-Acknowledged`.
- **HO3 The map** from old to new commit ids goes in `memory.rewrites.jsonl`. Task records keep the old ids. A reader that meets one looks it up: M3's pin of a stopped task, M4's history. A ledger key that holds a commit id (D7 `scoreSet`, `cleared`, `placedByUser`; D8 `userChanged`) is always made with the id the commit had first, looked up backwards, so nothing the user did counts twice. The `base` of a fresh start (D1 SF3) and of a run (D1 MA3) is looked up forwards. D8 and D10a find a dream's commit by its trailer. An id that leads nowhere any more, of a dropped outside commit or a deleted ref, gives `unknownVersion` on the page and no memory for a task (M3 UH8). A stopped task whose slot held the memory gets the slot without that line. The PR lists each reader. The file holds commit ids only.
- **HO4 The switch.** The new line is written beside the old one, read back whole, and checked by M2 at its tip. Then `pending` and `live` move as in M1 W4, and M1 K7 settles a cut there: `live` at the new tip is finished, anything else falls back. Kept and rejected refs that go are deleted in a step of their own after it.
- **HO5 Then the old objects go:** all git logs of refs are absent already (M1 G); `gc --prune=now`; then svapna looks for each removed blob id and says so if one is still there. A ref that svapna didn't make, or a pack marked to be kept, is then the reason; it is named, and the deletion counts as finished.
- **HO6 Dream state** is cleaned as D10a CD3 does, by id, under D1's state lock. The ledger is written whole without the lines, then renamed. From a line that lists several memories (D7 `decay` and `look`, D8 `dreamed` and `taskMemory`) only this id is taken out, so a night or a task doesn't vanish with it. A `dreamed` line notes in `forgotten` which of its lists lost one, and D8 WO2 and D10a UD1 read that as "something was there". Its snapshot and the known keys are rebuilt. Last of all, every folder with a name in D1 SF2's form, `dreams.broken-<time>\`, is deleted, without following a link.
- **HO7 The journal.** `memory.forget.json` holds the scope, the id, the step reached (build, switch, refs, `gc`, dream state), the old and the new tip, the removed blob ids and the keys of the trace lines: all that each step needs to be repeated, and no text. One that can't be read is left, and blocks only the next deletion.
  - **Before HO4's switch,** a step that fails gives up, which leaves everything as it was. After a cut the next start goes on, before anything reads memory. It gives up only if HO1 no longer holds, and the user is told.
  - **After it** there is only forward. A step that can't be done (memory on hold, a full disk, a locked file) waits in the journal. Memory and tasks work meanwhile, no dream starts, and it is tried again at each start, before each run and when a hold ends. The answer says that it isn't finished. If the user accepts an outside change that brings the old line back, it starts anew.
- **HO8 It leaves no name.** After the end, no file of memory or of dream state holds the memory's title or text, and the journal is deleted. The one exception is a snippet of the same message under another memory or candidate (D12-P3). svapna could learn the same thing again (Q19); the dialog says so.

- **HO9 Shapes.** The methods `memory.forgetPreview` and `memory.forget`, the refusals, the progress, the journal and the map stand in the test cases under "Shapes used", and are part of this spec. The commit of the preview is sent back as `base`, so nobody deletes after something has changed.

## The dialog (DG)

- **DG1** It is offered on a deleted memory only, so the user deletes first and sees what else changes. Its words are Paril's. **[Paril, D12-P1]** Draft: "Remove this memory for good? Its text and every older version are erased from svapna's memory on this PC. This can't be undone. The chat it came from isn't deleted, and svapna could learn it again. If it held a password or key, change that too."
- **DG2** The safe button comes first. No typing of a name is asked.
- **DG3** When the history has an accepted outside change that the rewriting folds together (HO2), the dialog says that older versions of other memories from outside svapna go with it.

## Acceptance checks

- **D12-A1** A memory with 5 versions, benched once, deleted, restored, deleted: afterwards a search through every object, pack, ref and file of memory and dream state finds none of its texts.
- **D12-A2** Every other memory has the same versions, times and history as before, but for versions made outside svapna (D12-P2), and M4's history and version reads work through old commit ids.
- **D12-A3** A cut after each step of HO: forward or back, never between.
- **D12-A4** With an open task, a running dream, memory on hold, a kept ref, a rejected ref, a set-aside folder.
- **D12-A5** A task record that names an old commit still opens its memory of that time, without the removed one.
- **D12-A6** 5,000 commits in under 60 seconds (best of three), with progress shown.
- **D12-A7** A full disk before the switch leaves everything as it was.
- **D12-A8** `find_run` (D1 MA3) and every dream's record work after it.
- **D12-A9** A history with an acknowledged outside change that has merges, before and after the memory was written; the ids in its trailers name commits that exist.

## Must nots

- Never run by itself, or from a dream.
- Never leave the journal, or a log line, with the memory's text.

## For Paril

- **D12-P1** The words of the dialog (DG1).
- **D12-P2 How much history to rewrite. Answered by Paril, 23 Dec 2026: (b).** Memory's history can hold changes made outside svapna, with merges, and set-aside restore points.
  - (a) Rewrite all of it. Every version of everything else stays. It is much more code, on the most delicate file svapna has.
  - (b) Rewrite only svapna's own line. What outside changes brought stays, but not their own versions, and restore points that hold the memory are deleted.
- **D12-P3 The same sentence under another memory.** If the message that held a password also supports a second memory, or a learning that is still being checked, its words stay there as evidence.
  - (a) The dialog names those others, so you can delete them too.
  - (b) Nothing is said.
  - **Recommended: (a),** by the test author and the planner. The spec is written for (a) once you agree.

## Settled by the reviewer

Fable, 22 Dec 2026, open to Paril's veto.

- **D12-G1** svapna's own code rebuilds the commits (HO2).
- **D12-G2** Old commit ids are looked up in a map; task records aren't rewritten (HO3).
- **D12-G3** It is a second step after a normal delete (DG1).
- **D12-R1** Folders of a set-aside memory are named, not changed (WH4).
- **D12-R2** The dialog says which chats still hold the text or the title (WH4). Chats in which the agent declared the memory were added on 23 Dec 2026, after a ruling on V2.4.
- **D12-R3** Every step can be repeated after a cut (HO7).

From the test cases, settled by the planner on 23 Dec 2026, also open to veto. The ones that matter most: an old stopped task doesn't block a deletion (HO1); an interrupted run is dropped when dreams are off (HO1); after the switch svapna keeps trying until it is done, and no dream starts before that (HO7); chats that only saw the memory in a list are named too (WH4); versions made outside svapna can be lost, and the dialog says so (DG3).
