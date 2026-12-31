# Spec D3: what a dream may write to memory

**Status:** reviewed by Fable, 22 Dec 2026; every settled fix is applied and listed under "Settled by the reviewer". Paril approved it on 23 Dec 2026, with the merge of PR 282. The words the agent reads (WK) are Paril's to review.

**Package:** D3 of V2.5 (issue #141). **Decided design:** [dreams.md](../deep-dives/dreams.md) sections 6, 7 and 9, Q6 (c), Q7 (c), Q8 (a), Q9 (a), items S2 to S4, S7, S9, S11, S21, S25, S28 to S30; [memory.md](../deep-dives/memory.md) Q9, Q11, Q17, Q18. **Builds on:** [D1](d1-dream-state.md) (runs, ledger, MA1 to MA5), M1 (formats, writes), M2 (the checker), M3 (the wake), M4 (secret list, checkout).

## What this package delivers

The only code through which a dream changes memory, and the file format it needs.

- Two new kinds of memory, and evidence that says where it came from.
- One function that turns a night's decisions into one commit, or into nothing.
- A user's edit always wins over a dream, also when it lands while the dream runs.
- The small changes the agent sees.

D3 decides nothing about what is true or useful. D5 and D7 decide; D3 writes.

**PRs:** PR1 is FM and CK (format and checker). PR2 is PL, OPS and WR (the writer). PR3 is WK (the wake).

## Memory format 2 (FM)

- **FM1 The lowest version that fits.** `v = 2` is required by a new kind, source, key or tombstone reason (FM2 to FM6), and allowed when the file has evidence. Every other file is `v = 1`. A dream writes 2 whenever the file has evidence it made, and every later writer keeps the file's `v`. A tombstone's evidence hashes don't count. So no file is migrated, a memory the user writes stays as V2.4 wrote it, and there is one canonical form for each content. An older svapna meets a `v = 2` file as `newerFormat` and stops using memory without changing it. M4 writes by the same rule.
- **FM2 Kinds** gain `behavior` (how the user works) and `aiFailure` (something the agent got wrong).
- **FM3 Evidence** gains two sources, one key and a fixed meaning for `hash`:
  - `userReply`: a short answer, with the key `question` after `snippet`: the agent's question, at most 300 characters. `question` is refused on any other source.
  - `harnessFact`: something svapna recorded.
  - `hash` is the SHA-256 of `<chat id>:<seq>:<span index>`, or of `<chat id>:<task id>:fact` for a harness fact. It holds nothing of the text, since a short answer could be guessed from it after the chat is deleted. The same words in another message are a new source. For an item of the preferences box it is `<project id>:preferences:<item id>`.
- **FM4 Header keys,** after `immune`:
  - `stated = true`: the user said this outright as a standing rule. Left out when it isn't so.
  - `holds = "<kind>"`: only on an `index` a dream made. It says which kind of memory it collects.
- **FM5 An index made by a dream** has `author = "dream"`, `dreamLogic` and no `model`, because its text is fixed (PL2) and no model wrote it. It has no evidence; a file with `holds` and evidence is `notCanonical`.
- **FM6 Tombstones** of `v = 2`:
  - `reason` gains `userRejected`, `faded` (it stayed below the line for 30 days), `stale`, `dropped` (it left the bench without becoming a memory) and `undone`;
  - with `userRejected` or `undone` they also have `summary` and `kind`, after `title`, so the skeptic can be told what the user rejected (Q10). M2's text and secret rules cover that summary too.

## Checks (CK)

M2's rules stay. CK1 to CK3 are new, and apply to `v = 2` files with `author = "dream"`. A `v = 1` file keeps exactly V2.4's rules, SC3 included: one that says `author = "dream"` may already be there through an outside change the user accepted, and a stricter rule would make all memory unavailable at the next start (M2 CK10). Every file a dream writes is `v = 2`: a memory through its evidence hash (FM3), an index through `holds`.

- **CK1 User scope** (replaces M2 SC3; S2). A dream's memory in the user scope is a `userPreference`, a `behavior` or an `index`. The first two have at least one `userTyped` evidence. Otherwise `userScopeNeedsUser`.
- **CK2 Evidence for each kind** (extends SC4; S3). `evidenceKind` when it is missing; no evidence at all is `evidenceMissing` only. CK1 and CK2 both report:

  | Kind | At least one evidence item from |
  |---|---|
  | `userPreference`, `behavior`, `projectConvention` | `userTyped` |
  | `aiFailure` | `harnessFact` or `userTyped` |
  | `projectPointer` | `repo`, and at least one code reference |
  | `index` with `holds` | none |

  A `protected` pointer needs no code reference: a user may always take the last one out (M2 CR7).

- **CK3 `stated = true`** needs a `userTyped` evidence, else `statedNeedsUser`. `holds` is allowed only on an `index` by `dream`, else `holdsNotAllowed`, also in a file by the user. In the user scope it is `userPreference` or `behavior`.
- **CK4 `immune`** stays refused (M2 SC5). S21 says that check changes; Q7 then decided that a dream sets no immunity, so there is nothing to allow.
- **CK5 A dream never changes a live text.** `dreamChangedText { id }` when a commit with the action `dream` holds a file that is in the base's `nodes/` and in the candidate's `nodes/` with another title, summary, hint, body, kind, code reference, `pinned`, `protected`, `stated`, `holds`, `author`, `model`, `dreamLogic` or `created`. The same goes for a file that moves between `nodes/` and `bench/`, and for one that stays in `bench/`. `open` links, evidence and `updated` may differ, and `v` may only rise. A file that stays in `nodes/` gains no `conflicts` link, and loses one only when its target left `nodes/`. The writer knows this rule too; the checker makes sure. For this the hook is told the action. At an acknowledge, the start check and M1's probe there is none, and CK5, CK7, CK8 and CK9 are skipped.
- **CK6 The bench** (M2 LK10) also gets CK1 to CK3.
- **CK7 A dream never touches what is kept.** `dreamTouchedKept { id }` when, with the action `dream`, a memory that is pinned, `protected` or has `author = "user"` left `nodes/` or its scope's root, or one of the last two is gone. The same for a `protected` or user's file that stays in `nodes/` and loses an `open` link to a memory that is still there, and for one with `author = "user"` that goes from `bench/` to `nodes/`. A tombstone of the base may not go either, also when its memory is back in `nodes/`: `tombstoneChanged`.
- **CK8 A dream's code references are checked.** With the action `dream`, every reference of a file that moves from `bench/` to `nodes/` counts as new (M2 CR5, CR6). Without this it would count as untouched, since the same id had it in `bench/`.
- **CK9 What a dream writes says so.** `dreamWroteOther { id }` when, with the action `dream`, a memory whose id isn't in the base isn't by `dream` with `v = 2`, is `pinned` or `protected`, or is in `nodes/` without being an `index` with `holds`, or a new tombstone has a reason other than `faded`, `stale` and `dropped`. A new root is left out.
- **CK10 A `v = 2` rule can only be loosened** once a release has dreams on, as M2 CK10 says for `v = 1`.

## Where a new memory goes (PL)

- **PL1** By code, never by a model (Q8 (a)).
- **PL2 One index per kind,** in the scope of the memory, made when first needed, linked at the end of that scope's root. Fixed text:

  | `holds` | Title | Summary | Open when |
  |---|---|---|---|
  | `userPreference` | Preferences | How the user wants things done. | choosing how to do something the user may have a view on |
  | `behavior` | How the user works | Habits seen over time, each with its situation. | planning a longer task |
  | `projectConvention` | Project conventions | Rules and habits of this project. | adding or changing code here |
  | `projectPointer` | Where things are | Places in this project and when to look there. | looking for something in this project |
  | `aiFailure` | Lessons learned | Things that went wrong here before. | starting work like something done before |

- **PL3 Finding it.** The kind's index is the first `index` with that `holds`, walking level by level from the scope's root by `open` links in file order (so the one nearest to the root is found), each memory visited once. A user may rename it, move it or add to it. If the user deleted it, a new one is made when next needed.
- **PL4 Full.** An index is full when one more link, plus the entry line of PL5, would break M2's 20 links or 6,000 bytes. The "More" index keeps no such reserve.
- **PL5 The next one.** A full index gets one last link, to a new index of the same `holds` with "More" in front of its title ("More preferences", "More how the user works": PL2's title with a small first letter, whatever the user renamed the first one to; summary and hint as in PL2). When the user has moved them apart, or there are more, the new memory goes under the first in PL3's order that has room, and no further index is made. New memories go there while the first has no room; a new link in the first goes before its last one. So the root doesn't change when an index fills up. If a title is taken, a number follows it, from 2 ("Preferences 2"). There is at most one such index for each kind and scope, so nothing sits more than three opens deep.
- **PL6 The root** (always in the agent's context) takes a new memory directly only when it is a `userPreference` or `stated`, and only while there is room. Room means M2's 20 links and SZ6's bytes.
- **PL7 When the root is full,** a dream swaps the new memory in, else it goes under its index. It is swapped only for an entry that a dream wrote, that isn't pinned or `protected`, that the user didn't place (OPS5), and whose score is lower. It is the one with the lowest score, ties by id, and the new link takes its place. An `index`, or an entry with no score, is never swapped. The swapped entry moves under its own index; when that has no room, there is no swap.
- **PL8 No room at all.** When the index doesn't fit in the root, or the kind's "More" index is full too, or the scope has as many memories as M2 SZ4 allows, a new index counted, the promotion waits on the bench, and the note asks the user to group some entries (S30). It waits too when it, or a memory it conflicts with, would be over M2 SZ5, and when a live memory has its title or its title holds a secret value. None of these spends a round of WR7 or counts as a refusal; D5 BE7's 30 days end the wait.

## What a dream can do (OPS)

Each is one operation the caller hands to D3. Nothing else exists.

| Operation | What changes in memory |
|---|---|
| `bench(new memory)` | its file goes to `bench/`, with no links in and no `open` links out |
| `promote(id)` | the file moves from `bench/` to `nodes/` with the same approved text; PL gives it a parent; `conflicts` links are added to the new memory's file only |
| `addEvidence(id, items)` | evidence only, on a live or benched memory |
| `benchStale(id)` | a live memory moves to `bench/`; its children move up (OPS3) |
| `unbench(id)` | a stale one goes back to `nodes/` when its code is found again |
| `demote(id)` | a root entry moves under its index (it fell below the line, S9, or a user memory now says the same, D5 US4) |
| `delete(id, reason)` | the file, every link to it, and a tombstone; its children move up |

- **OPS1 Never by a dream:** a change to a text, to `pinned` or to `protected`; the removal of a tombstone; `delete`, `benchStale` or `demote` of a pinned memory (Q9); `delete`, `benchStale` or `demote` of a memory the user wrote or edited (`author` is `user`, or `protected`) or placed (OPS5). The note tells the user instead.
- **OPS2 Evidence** (S25). At most 5 items stay in the file. When a sixth comes, the oldest goes (by date, then by place), except that the last `userTyped` one, and the last one CK2 needs, are always kept. A memory has at most one `userReply` (S35): a new one replaces it. An item whose hash is there is left out.
- **OPS3 Children** (S11). When a memory leaves `nodes/`, each child the root no longer reaches is linked, in its place, from every one of the memory's own parents that isn't the root and has room. When there is none, the child goes under its kind's index (PL). A child that is itself an `index` goes to those parents, else to the root. When no place fits, the operation waits and the note asks.
- **OPS4 Layer 7** (S15). `promote` compares title, summary, hint, body, kind, scope, `stated` and code references with the hash D5 stored when it benched the memory. If the file is now `protected`, the user's text is promoted as it is. Any other difference drops it: the file is deleted with the reason `dropped`, with a line in the note. Links aren't in the hash, and `promote` writes no `open` link, so a planted one can't go live.
- **OPS5 What the user placed stays.** A dream never moves a memory whose last link change was the user's: a relink doesn't set `protected`. D7 finds this by comparing the trees around each of the user's commits (D7 US1), since a trailer names the parent and not the memory, and records `placedByUser` in the ledger. OPS3 is the only exception.
- **OPS6 The stale bench.** `benchStale` takes away the memory's `open` links and every link to it. `unbench` puts it under its kind's index, never in the root, keeps its `conflicts` links to live memories, and moves no child back.
- **OPS7 Reasons.** A dream gives `faded`, `stale` or `dropped`. `dropped` is for a bench file that expired, was contradicted, fails OPS4, was refused on three nights (WR7), or is cleared after a fresh start (D1 SF5).

## The writer (WR)

- **WR1 One commit a run,** through D1's `Run::commit` and MA1. Its action is `dream`, and its trailers name the run, the projects and the memories.
- **WR2 `build(state, tree, decisions) -> { changes, events, waiting }`** is a pure function: no model, no clock but the one passed in, no git. The same input gives the same bytes. Ids of new memories, and ten for new indexes in each scope, are made before it, once, and stored in the run. `updated` is the time passed in, on every memory and root it rewrites or moves (M4 WR6).
- **WR3 Before the lock.** The caller builds once on the current base, collects the new code references as M4 WR3 does, and gets their results. Then it calls `commit`, whose `build` runs again on the state it finds. A reference with no result, or one first needed by the build inside the lock, keeps its memory out for tonight.
- **WR4 Order inside a commit:** deletions, moves to the bench, moves out of the root, evidence, returns from the stale bench, promotions (highest score first, then id), each with its swap, new bench files. So room freed tonight can be used tonight.
- **WR5 At most 50 memories** change in one commit: those the operations name, `addEvidence` aside (indexes, parents and children don't count), and at most 1,000 files (M1 W1). The rest wait for the next night (WR12).
- **WR6 The user edited meanwhile** (`staleBase`). `build` runs again on the new base with the stored decisions, at most 5 times after the first. Before each, the user's commits since the old base are read as D7 does, so a place the user gave a minute ago counts (OPS5). The same is done for the commits since the decisions were made. Every operation on a memory whose file differs from the one the decision was made on is left out, with its own events. Points, strikes, causes and decay stay (D7 E2). Links and `updated` don't count as a difference; a pin does. Each decision also lists the memories it was matched against (D5 GR). If one of those changed or got a tombstone, the decision is left out too: the user may just have rejected the very thing. If memory still moves after that, the run waits an hour.
- **WR7 The checker refuses** (`checkFailed`). Each problem names a file. The operations that touched it are taken out with their own events (D7 E2) and wait (WR12) with the problem's name, and `build` runs again. After 5 rounds more, or when a problem names no operation, the run commits its other results without any memory change, and the note says so. Every night without a refusal leaves the count as it is. The same operation refused on three nights is dropped, and a promotion's bench file goes with it (`dropped`).
- **WR8 On hold or unavailable:** the run stops, keeps its folder and goes on after the user has answered (S7).
- **WR9 Secrets.** The list is M4 SL's. If it can't be built, nothing is written tonight.
- **WR10 Events.** Every operation carries its ledger events: `scoreSet` 50 at promotion, `bench` with its day, `source` lines. They are in the same `result.json`, so memory and ledger never disagree for longer than a restart.
- **WR11 The bench without its ledger line.** A file in `bench/` whose approval hash (D5) is in the ledger but whose bench state isn't starts its probation again that day. A bench file with no approval hash and no bench state came from outside. It is named in the note and never promoted. After a fresh start (D1 SF5) one from before it that was live once comes back, and any other is deleted, unless the user wrote or edited it.
- **WR12 Nothing paid for is lost.** An operation that isn't applied tonight goes back to its candidate with its decision, inside the same `result.json`. The next night applies it with no model call. Three exceptions: a decision left out because a matched memory changed goes back without its verdict, so what the user rejected can't come back unasked, and evidence for a memory whose text the user changed goes back to be grouped again; D7's operations aren't kept, since D7 finds them again; and evidence for a live memory is kept in the scope's candidates under the memory's id. Two more rules (issue 347, 29 Dec 2026): what the user said tonight of a memory that the same night drops from the bench, or decides to drop when that has to wait for another night, or whose file is gone without a tombstone, becomes a claim of its own, with its waiting item behind it; and a stored decision that this svapna can't read stays as it is until one can, while a claim whose accepted text waited in it is debated again.
- **WR13 Already there.** When this run has written memory already, it never does so again: the operations its commit applied get their events, and the rest waits. When it has not, a result that is already there is the user's doing, and the operation is left out with its events. When nobody can tell, a result that is there counts as this run's, but a promotion of a memory that has a score doesn't. An operation on a memory that has a tombstone now is left out for good. Events about a memory that isn't there are ignored. D1's recovery rests on this.

## What the user does (UE)

- **UE1** M4's actions work as they are on what a dream wrote. An edit sets `protected`, and from then on OPS changes only its evidence, and its place only as OPS3 does. `delete` of a `protected` memory is refused; the note asks.
- **UE2** M4's `delete` on a live or benched memory writes `userDeleted`, or `userRejected` when the user picked "This is wrong" (D10a).
- **UE3** A `restore` of a rejected or faded memory gives it a fresh score of 50 and clears its strikes. D7 does this when it next runs (D7 US2).

## What the agent sees (WK), for Paril's review

- **WK1 Kinds.** `memory_open` shows the new kinds as stored: `behavior` and `aiFailure`. Nothing else is shown: no score, evidence, `stated`, `holds` or bench state (S9).
- **WK2 Behaviour.** For a `behavior` memory, one fixed line comes before `Body:`, or in its place when there is no body: `This is a habit svapna noticed. Suggest it when it fits; don't act on it by yourself.`
- **WK3 Conflicts.** When a memory of the user and one of a project conflict, and at least one of the two files is `v = 2`, the heading over the whole list reads `May conflict with (for this project, the project memory is the more specific one):`. In other cases it stays `May conflict with:`.
- **WK4 Same bytes otherwise.** With no new kind and no such conflict, every byte the agent gets is V2.4's.
- **WK5 Sizes.** Both texts count toward M2 SZ5. The longer heading never stands in a memory V2.4 wrote alone, so none of those can grow past its limit and make memory unavailable.

## Interfaces (I)

- In `svapna-memory`: format 2, CK1 to CK9, `CheckHook::check` with one more input (the action).
- In `svapna-dream`: `Op`, `Decisions`, `build`, `commit_night(run, decisions, lent)`, the only public call that changes memory. `lent` is what the daemon gives a night: the values no memory may hold, the lookup of code references, and the note's text.
- **Diagnostics:** counts per operation, rounds, and the names of refusals. Never a title or a text.

## Acceptance checks

- **D3-A1 Format.** Golden bytes for each new kind, source, key and tombstone. A `v = 2` file with nothing new in it, and a `v = 1` file with something new, are refused. Every V2.4 golden file is byte-identical.
- **D3-A2 An older svapna** on a repo with one `v = 2` file: memory is unavailable with `newerFormat`, and nothing is written.
- **D3-A3 Each check** of CK, with one input that passes and one that fails for each row.
- **D3-A4 Text is safe.** For random trees and random operations, no text of a live memory differs after the commit, no pinned memory leaves the root or `nodes/`, and no user memory is deleted. The same holds when the writer is replaced by one that tries.
- **D3-A5 Places.** The first memory of each kind; index 19, 20 and 21; a full "More" index; an index full by bytes; a renamed, moved and deleted index; a taken title; a root with room for one; a full root with a lower, equal and higher score; a root the user filled.
- **D3-A6 Children** with one parent, two parents, a full parent, the root as parent.
- **D3-A7 The user edits meanwhile:** the same memory, its parent, another memory, another project, five times in a row, and a delete.
- **D3-A8 Refusals.** One bad operation among ten; two that fail only together; a problem that names none; the same one on three nights.
- **D3-A9 One commit.** Cuts at every point of D1's list leave memory and ledger together after a restart.
- **D3-A10 Layer 7.** A bench file changed in each approved field, and in none; changed by the user; put there from outside.
- **D3-A11 The wake.** Golden outputs for WK1 to WK3. The V2.4 goldens don't change.
- **D3-A13 The user's place.** An entry the user put in the root by a relink, never edited, with the lowest score: no dream moves it.
- **D3-A14 V2.4's memory.** A repo with an accepted `v = 1` file by `dream` with weak evidence opens as before.
- **D3-A15 Recovery.** A run built again after its commit was already made changes nothing in memory and applies its events once.
- **D3-A12 Size.** A night with 200 decisions on a 500-memory project builds in under 2 seconds (best of three).

## Not in D3

- What is promoted, when, and with which text (D5). Scores, decay and staleness checks (D7). Undo, reject and chat delete (D10a). Screens (D10b).

## Must nots

- Never write to memory outside `Run::commit`.
- Never let a model choose an id, a place, a scope or a file.
- Never overwrite a user's edit, whenever it came.

## For Paril

- **D3-P1 The words in WK,** as the agent will read them. Fable settled the line for behaviours only as a default.
  - **Paril, 23 Dec 2026: yes, as written.**

For information: an older svapna that opens a memory with a dream's files says memory is unavailable and offers "Start memory fresh". The release note must warn before a downgrade.

## Settled by the reviewer

Fable, 22 Dec 2026, open to Paril's veto.

- **D3-G1** Each file carries the lowest version that fits, and nothing is migrated (FM1).
- **D3-G2** A full index gets one second index, never a longer chain (PL5).
- **D3-G3** A new preference may replace a lower-scored entry in the root that a dream wrote (PL7).
- **D3-G4** The checker, not only the writer, refuses a dream that changes a text (CK5).
- **D3-G5** A memory the user edited is never deleted by a dream (UE1).
- **D3-G6** When the checker refuses one thing, the rest of the night is kept (WR7).
- **D3-G7** A rescued memory doesn't go back to the root by itself. It stays readable, and the root's bytes stay cached.
- **D3-R1** Stricter checks can't break memory that V2.4 accepted (CK).
- **D3-R2** What the user placed stays where it is (OPS5).
- **D3-R3** Only what a debate approved can be promoted from the bench (WR11), and a rejection during the run counts (WR6).
- **D3-R4** Decisions that can't be written tonight are kept (WR12).
- **D3-R5** Evidence hashes hold nothing of the text (FM3).

Fable, 25 Dec 2026, with the plan of PR1, open to Paril's veto: a user may take the last code reference out of a pointer (CK2); `holds` in a user's file is refused (CK3); a bench file's text can't change (CK5); a dream can't bring back what was deleted (CK7); CK9 and CK10 are new. After a second review: `v` never goes down and `conflicts` links stay (CK5), the user's memories keep their place in the root and their own entries (CK7), and a new memory of a dream starts on the bench (CK9). An old svapna is tried on a `v = 2` home once by hand, and a copy of its rule for `v` stays in the tests (D3-A2).

Fable, 25 Dec 2026, with the plan of the writer, open to Paril's veto: a dream never moves a memory the user wrote or edited out of the root (OPS1, UE1); a swap happens with its promotion (WR4, PL7); a promotion that waits for any reason ends after 30 days on the bench (PL8, D5 BE7); a run writes memory once, whatever happens (WR13).

The test author's 26 questions were settled by the planner the same day, each on the stricter side. The ones that matter most: a dream's code references are really checked now (CK8), the checker also stops a faulty writer from touching what the user pinned or wrote (CK7), and a rejection or a move by the user during the run counts at once (WR6, WR12).
