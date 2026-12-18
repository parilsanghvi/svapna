# Deep dive: project-level memory foundation

**Status:** planner draft, 18 Dec 2026. Not yet reviewed by the Fable reviewer, and nothing here is decided until Paril answers Q1 to Q26. Base: main 9d36957. Issue #140 (V2.4). It builds on V2.3 ([onboarding-and-gates.md](onboarding-and-gates.md), [v2.3-packages.md](../plans/v2.3-packages.md)) and on the O1 spec in open PR #173. Nightly dreaming is V2.5 (#141).

**Scope:** the memory repo and its layout, the node format and links, the root profile, the wake agent's memory tools, declared and applied tracking, the zero-token integrity checker, the Memory View (inspect, edit, restore), project scoping, the interface V2.5 builds on, security, crash safety and cost. It lays out options for architecture open questions 1, 2, 4, 11, 13, 17, 18 and 20, and touches N6, N9 and N15 where V2.4 must record or detect something.

## Headline

- One local git repo, `memory.git`, inside svapna home: a folder per project plus a `user/` folder. Never pushed. Written only through git plumbing with a compare-and-swap ref update, so a reader never sees a half-written graph (Q2, Q3).
- A node is one Markdown file with a TOML header: id, title, kind, scope, a one-line summary, a "when to open" hint, links, code references, evidence and stamps. Scores stay out of the file (Q4).
- The wake agent always gets a small root profile (the user root plus the current project's root, never another project's). It opens deeper nodes with one tool and declares what it applied with another. No vector store and no search (Q8, Q12).
- The integrity checker is pure code over a tree: it runs before every memory write and on the live commit at daemon start. It never calls a model (Q19).
- In V2.4 only the user writes memory, in the Memory View: create, edit, delete, restore, pin. The dream pipeline, scoring, benches and the pending list are V2.5; V2.4 leaves them a stable interface (Q1, Q24, section 13).
- Cost: zero model calls of its own. Per agent call, the root slot (cached, at most 2,000 estimated tokens, empty while memory is empty) and two tool declarations; per opened node, at most about 2,000 estimated tokens in history.

## What V2.4 is not

- No dream, no Stage A or B, no debate, no probation bench, no promotion, no layer 7 (V2.5).
- No score ledger, decay, rewards, strikes, regression response, deletion bench mover or morning note (V2.5). V2.4 records the facts those need.
- No pending list and no onboarding memory seeds (Q24).
- No agent write path into memory. The agent reads and declares; it never writes.
- No vector store, embeddings or full-text search tool (§7; Q12).
- No sync, export or second device (§8 "Single device").

## What the architecture already decided

Not reopened here.

- **Nothing enters memory directly,** except the user editing or restoring memory in the memory view (§0).
- **A root profile is always loaded; everything else is retrieved on demand.** Memory is a graph of files; every entry says when to open it; cross-cutting learnings become shared nodes, never copies; no vector store; memory holds learnings plus pointers into the code, never documentation of the code (§7).
- **Versioning:** memory is a local git repo inside svapna's data folder, never pushed; each dream is one commit (§6 "Memory lifecycle").
- **Atomic dream writes:** staging branch, then the deterministic zero-token integrity checker (links resolve, no orphans, headers complete, size limits, no duplicate titles, referenced code paths exist), then one atomic swap (§6).
- **User edits** land at once as their own commit, still pass the checker, and are protected from dream rewrites; a restore brings back a memory with a fresh score, no strikes and no tombstone; a dream mid-run rebases on the user's commit (§6 "Output").
- **Scores live in a separate ledger,** not in memory files (§6).
- **Only memories the agent declares it applied count as used;** opening is not use; the root profile is scored separately (§6). Declaring is an explicit tool call (wake-loop "v1 tools").
- **Context order:** system prompt, root profile, pending list, project config summary, task history; memory beyond the root is reached through tools (wake-loop "Agent loop"; P1.4 C1). The root profile slot's budget is `context.budget_tokens.root_profile`, default 2,000 (P1.4 C4).
- **Reads of anything in svapna home are denied to the agent, and writes there always ask** (P2.1 R5; a hard stop in Auto, A1 O3). So the agent reaches memory only through memory tools.
- **The Auto judge and the completion judge never see memory** (auto-mode "The judge"; onboarding-and-gates section 10).
- **Project identity:** a svapna id matched by root commit, last-known path as fallback (open question 21; first-slice).
- **Learnings keep a snippet, hash and date of their evidence** (§5 "Retention"), and are stamped with the model and dream-logic version (§6).

## 1. Storage layout

`<svapna home>\memory.git\`, a bare repo created by the daemon on first use (Q2, Q3).

```
refs/heads/live                      the one branch the wake reads
refs/svapna/staging/<run>            V2.5 dream staging refs
tree at live:
  user/root.md                       user-scope root
  user/nodes/<id>.md                 user-scope nodes
  projects/<projectId>/root.md       the project's root
  projects/<projectId>/nodes/<id>.md project nodes
  projects/<projectId>/bench/<id>.md invisible nodes (V2.5 writes; Q17)
  projects/<projectId>/tombstones/<id>.toml
```

- Nodes are flat under `nodes/`. A node's place in the graph is its links, never its folder, so a node becoming shared moves no file (Q7).
- Beside the repo, `<svapna home>\memory.state.json` (whole file, P1.2 R5) holds the last commit svapna wrote or the user acknowledged, and a pending commit during a write (section 15).
- Temporary index files go in `<svapna home>\memory-tmp\`, emptied at daemon start.
- The score ledger's location is V2.5's (N9). V2.4 reserves no file for it.

## 2. Node format

One UTF-8 file per node: a TOML header between `+++` lines, then a Markdown body (Q4).

```
+++
v = 1
id = "k3m9q2xa"
title = "Use pnpm, never npm"
kind = "projectConvention"
scope = "project"
summary = "Installs and scripts run through pnpm; npm breaks the lockfile."
open_when = "Before installing a package or running a package script."
links = [{ to = "p8d2r7wc", rel = "open" }]
code_refs = [{ path = "pnpm-lock.yaml", branch = "main", commit = "9d36957..." }]
pinned = false
protected = true
immune = false
author = "user"
created = "2026-12-18T10:00:00Z"
updated = "2026-12-18T10:00:00Z"
[[evidence]]
date = "2026-12-17"
hash = "b3ce1fb4a047"
source = "userTyped"
snippet = "always use pnpm in this repo"
+++
Body: the learning, in a few lines.
```

- **Id:** 8 lowercase base32 characters made by code, unique in the repo, never reused; the file name is `<id>.md`. Short ids keep listings cheap (proposed default; N9's stable ids).
- **Required for every node:** `v`, `id`, `title`, `kind`, `scope`, `summary`, `open_when`, `author`, `created`, `updated`.
- **Required when `author = "dream"`** (V2.5): `evidence` (at least one), `model`, `dream_logic`. A user-authored node needs no evidence.
- **`protected`** is set by any user edit and means a dream can't rewrite the text (§6). **`pinned`** is the user's "don't forget this". **`immune`** is exemption from time decay (§6). All three are rare, user- or dream-made, and must be in the commit a task reads, so they live in the header (Q4). Scores, clocks, strikes and bench state live in V2.5's ledger.
- Root nodes (`root.md`) have the fixed id `root`, kind `index`, and links that are the root profile's entries.

## 3. Links

- Two link types (Q7): `open` (navigation: the target appears as an entry when its source is opened) and `conflicts` (the two nodes may contradict; §6 conflict rule 4). A `conflicts` link is shown in both nodes' open output.
- The "when to open" hint lives on the target node (`open_when`), not on each link. Every parent shows the same hint, and repairing a bad hint is one edit (Q7, Q16).
- Entries are rendered by code from the target's header: `title`, `summary`, `open_when`, id. Parents never copy a child's text, so nothing goes out of step.
- Cycles are allowed. Every node in `nodes/` must be reachable from its scope's root by `open` links (no orphans). Nothing in `nodes/` may link into `bench/` or `tombstones/`.
- A project node may link to a user node. A user node never links to a project node, so user scope never pulls one project's memory into another (Q6).

## 4. Root profile

- **What the slot holds** (Q8): the user root's entries, then the current project's root entries, rendered as entry lines under two labels. Another project's memory never appears.
- **Budget:** the slot's budget (`root_profile`, default 2,000 estimated tokens, P1.3 V12: UTF-8 bytes divided by 3). The checker caps each root's rendered size (user root 600, project root 1,200, proposed defaults), so a written graph always fits the default. If the user lowers the budget, the renderer drops whole entries from the end and adds a fixed cut marker, as O1 X3 does, so the slot never stops a run with `contextLimit`.
- **Leaving the root** (Q9): only by an explicit relink, from the user in the Memory View, or from a V2.5 dream. The checker refuses a tree whose root is over its cap, so a dream that adds an entry must demote one. Demotion moves the entry under an `index` node linked from the root, never deletes it. Pinned entries are never demoted by a dream.
- The root slot changes only at task boundaries (Q15), so the cached prefix holds within a task.

## 5. Navigation tools

Two tools, declared in every agent call whatever memory holds, so the tool list and the cached prefix never change with memory (Q12, Q13).

- **`memory_open { id }`:** returns the node at the task's pinned commit: title, kind, scope, summary, body, code refs, and its `open` and `conflicts` targets as entry lines. Ids come from the root slot or an earlier open. A node in `bench/`, a tombstoned id, another project's node or an unknown id returns "no such memory", one fixed text for all. Output is capped (proposed: 6,000 bytes, about 2,000 estimated tokens; the body first, then entries, cut from the end with a marker).
- **`memory_applied { ids, note? }`:** records that the agent applied these memories in this task, with an optional note of at most 200 characters on how. Returns which ids were recorded and which were refused (Q14).
- **Rendering:** node text goes inside a fixed `<memory-node>` delimiter with `<`, `>` and `&` escaped, as A2 I5 renders judge input, so a node can't close its own block (proposed default).
- **Permission:** both tools are harness reads and a harness record write, not file actions. They run without a prompt in every mode and never go to the Auto judge (Q13). They never touch the user's files or the network.

## 6. Declared and applied tracking

- **Facts recorded per task** (Q14, Q16): the memory commit the task started on; the root entries shown; each node listed as an entry (by which open); each node opened, with the first time; each declaration, with its note and model id; each refused declaration and why.
- **A declaration counts** only for a node opened in this task or shown in the root slot. Anything else is recorded as refused (`notOpened`, `unknown`), never as use. This is N6's "drop declarations for memories never opened", widened to root entries, which are never opened.
- **No semantic check** of a declaration in V2.4 (Q14). The declaration rate per model is computable from the records (N6).
- **Where:** the tool calls are already in `messages.jsonl`. The `finished` task record (P2.5 C3) gains a `memory` section with the derived summary; repair rebuilds it from the tool-call records. Orchestrator children's opens and declarations roll up into the parent's record (§5.7).
- **The user sees** declared memories as a quiet line on the task divider, each opening its node in the Memory View (Q25; §7 "Transparency").

## 7. The integrity checker

A pure function: a tree snapshot (paths to bytes), the scope it covers, and a code-reference resolver in; a list of problems out. No model, no network, no clock beyond what is passed in. The same function serves user edits now and dreams in V2.5.

**Blocking rules** (Q19). A write with any of these is refused and nothing changes.

| Rule | What it checks |
|---|---|
| Parse | UTF-8, `+++` header, valid TOML, known `v`, known field types; unknown header keys refused |
| Header complete | Every required field for the node's author (section 2) |
| Ids | Valid form, matches the file name, unique in the repo, `root` only for roots |
| Links resolve | Every `to` names a live node in an allowed scope (section 3) |
| No orphans | Every node in `nodes/` reachable from its root by `open` links |
| Quarantine | No live link into `bench/` or `tombstones/` |
| Duplicate titles | Titles unique per scope, compared case-insensitively after trimming |
| Sizes | Per field and per node caps; root caps (below) |
| Scope | A node sits in its scope's folder; a project node's evidence all comes from that project (Q6) |
| Text | No control or bidi characters in title, summary, hint or ids |
| Secrets | Q21's scan over every field |
| Code refs at write | Each ref's path (and symbol, if given) exists at its recorded commit (Q10) |

**Warnings** (never block): a code ref stale at its branch tip or default branch (Q11); a project checkout the resolver can't reach (refs "unchecked"); a node no longer reachable after an outside change (section 15).

**Caps** (proposed defaults; the reviewer may settle): title 80 characters; summary 200; `open_when` 160; body 3,000 bytes; at most 5 evidence items of 300-character snippets; at most 20 `open` links per node; at most 500 nodes per project and 200 user nodes; user root 600 and project root 1,200 estimated tokens rendered.

**When it runs:** on the candidate tree of every write, before the ref moves; on the live commit at daemon start and after an acknowledged outside change (N15's "check at wake start", here as detection plus a hold, Q20). V2.5 runs it on each staging tree.

**Code-ref resolver:** harness git, read-only, against the project's last-known checkout: `git cat-file -e <commit>:<path>`, and for a symbol `git grep -F -w -q -e <symbol> <commit> -- <path>`. Fixed arguments, no shell, store/git.rs's timeouts. Paths are validated repo-relative first (no `..`, absolute, UNC or device paths).

## 8. The Memory View

A page per project in the app, reached from the project's sidebar group beside its settings page, plus a "Memory for all projects" page for user scope.

- **Inspect:** the graph as an expandable tree from the root (a node linked twice shows under both parents, marked shared), with kind, scope, pinned, protected and stale badges, and per node how often it was opened and declared over recent tasks (Q16). A filter box over titles. No graph drawing.
- **Node page:** every header field, the body, code refs with their stale or unchecked state, evidence snippets, and the node's history (each commit that touched it, with author and time).
- **Edit directly:** title, summary, hint, body, links, code refs (branch and commit filled from the checkout's HEAD), pin. Save runs the checker; a failure lists the problems inline and writes nothing. A saved node is `protected`.
- **Create** a node under a chosen parent, with kind and scope (Q1). **Delete** removes the node and its inbound links (listed before confirming) and writes a tombstone (section 10).
- **Restore** (Q23): a past version of a node, or a deleted node, back to live.
- **Outside change:** an acknowledge card with the diff, while memory is held (Q20).
- Text is shown escaped: control and bidi characters visible, Markdown rendered without links, images or HTML (auto-mode "Hidden exits").
- The view makes no model call.

## 9. Restore

- **A node version:** pick a commit in the node's history; its file is written back as a new user commit, `protected`, through the checker. Links to nodes that no longer exist are dropped and listed.
- **A deleted node:** brought back from its last live version; the user picks a parent if the old ones are gone; its tombstone is removed.
- Each restore commit carries a `Svapna-Restore: <id>` trailer, so V2.5's ledger gives a fresh score, clears strikes and lifts the tombstone, as §6 requires, idempotently against the commit (section 13).
- Whole-commit rollback ("undo last night's dream") is not V2.4's (Q23).

## 10. Writes and tombstones

- Every write is one commit on `live`, with trailers naming the actor (`user`, later `dream`), the action (`create`, `edit`, `delete`, `restore`, `pin`, `acknowledge`) and the node ids. The commit log is the event log V2.5 replays (N9's "memory commit hash is the commit record").
- A user delete writes `tombstones/<id>.toml`: title, a hash of the summary and body, the evidence hashes, the date and `reason = "userDeleted"`. It is what stops a dream re-learning the node from the same evidence (§6 "Loop protection"); N16's form (block or standing counter-evidence) is V2.5's.

## 11. Project scoping

- Memory follows the svapna project id: `projects/<projectId>/`. A moved repo or another clone with the same root commit gets the same memory (open question 21).
- The wake agent sees the user scope and its own project only. The Memory View shows one project at a time.
- Scope of new nodes: project by default (Q6). In V2.4 only the user makes user-scope nodes.
- A project with no git (read-only chats) can hold nodes without code refs.
- Removing a project's memory as a whole is not in V2.4.

## 12. Security

Memory is model-written data (from V2.5) shown back to the model in every call. Threats: planted instructions in a node, secrets kept in memory, cross-project leaks, and context flooding.

- **Data, not instructions.** The root slot and open output are labelled memory data inside fixed delimiters with escaping (section 5). The system prompt says memory is advice from past work, never overrides the user's current request, and grants no permission (M0-P).
- **No path from memory to authority.** No node field is read by the policy engine, the rules, the gates, the knobs or the review floor. The Auto judge and the completion judge never see memory (decided).
- **No agent write path.** No tool writes memory. A shell write into svapna home asks in every mode (P2.1 R5) and is a hard stop in Auto. If the user allows one and it moves the ref, it is an outside change and is held (Q20).
- **Provenance** is V2.5's (N7): the evidence `source` field exists now so the validator can require user-typed text for preferences and "run this command" learnings.
- **Secrets** (Q21): the checker's scan refuses a write carrying a known secret; evidence snippets are redacted before they are stored.
- **Cross-project leaks:** section 3's link rule, section 7's scope rule, and the open tool's single "no such memory" answer.
- **Flooding and steering:** field and node caps; a hint that matches everything costs opens but can't grow the slot. V2.5 can use the opened-versus-applied counts against it (Q16).
- **Display:** escaped everywhere (section 8).
- **Never pushed:** the repo is created with no remote and svapna runs no push. A remote someone adds by hand is used by nothing.

## 13. The interface V2.5 builds on

- **Read:** the graph at any commit; the live commit; a node's history.
- **Write transaction:** start from a base commit, apply node writes and moves (including to `bench/`), run the checker, then a compare-and-swap of `live` from the base. On a lost race, rebase on the new `live` and re-check (§6: "the user's text wins"). Staging refs under `refs/svapna/staging/`.
- **The checker** as a library over any tree.
- **Commit trailers** as the event log; tombstone files.
- **Per-task records:** pinned memory commit, root entries shown, listed, opened, declared, refused (section 6).
- **Header fields** for kind, scope, evidence, stamps, `protected`, `pinned`, `immune` (section 2).
- **Reserved:** `bench/` (never read by the wake), staging refs, the trailer keys. The ledger, benches, scores and the pending list are V2.5's to place.

## 14. Wake reads at a pinned commit

- A task records the `live` commit when it opens (N9) and reads the root and every open at that commit, by object id, through one long-lived `git cat-file --batch` process per daemon (proposed default). A write mid-task never changes what the task sees (Q15).
- The next task in the chat reads the new `live`. So a user edit lands at once as a commit, and the agent sees it from its next task.

## 15. Crash safety and atomic writes

- **No working tree** (Q3). A write: hash the changed files into objects; build the tree with a temporary index in `memory-tmp\`; run the checker on that tree; `commit-tree`; record the new commit as `pending` in `memory.state.json`; `update-ref refs/heads/live <new> <old>`; record it as `last`. A crash before the ref update leaves only unreachable objects.
- **Start-up repair:** `live == last`: fine. `live == pending`: finish the record. Anything else: an outside change (Q20).
- **One writer at a time:** a daemon-wide memory write lock for user edits; V2.5 dreams use the compare-and-swap and rebase instead of holding it across a run.
- **Durability:** harness git calls run with `core.fsync=committed` and the existing overrides (`gc.auto=0` and the rest); the spike confirms the setting on Git for Windows.
- **Housekeeping:** `git gc` at most once a day while no task is open, pruning only unreachable objects older than two weeks.

## 16. Cost

Token figures use P1.3 V12's estimate (bytes divided by 3).

| Item | Size | When |
|---|---|---|
| Root slot | 0 while memory is empty; at most 2,000; an entry line about 100 | Every agent call; part of the cached prefix, changes only between tasks |
| Two tool declarations | about 250 | Every agent call, cached |
| `memory_open` result | at most about 2,000; a typical node 300 to 800 | Per open; then resent in history on later calls |
| `memory_applied` | about 50 to 100 | Per declaration |
| Checker, Memory View, records | 0 | Never a model call |

- A task that opens three typical nodes early and makes 15 more calls resends about 1,500 to 2,500 tokens of memory per call, mostly as cache reads.
- The throwaway dream spike (Nov) produced 61 observations from 17 chats, 74% project conventions, statements averaging 119 characters (about 40 tokens). It is evidence for the size caps, not a decision.

## Questions for Paril

**Q1. What writes memory in V2.4.** With no dream, memory is empty unless someone writes it.
- (a) Only the user, in the Memory View: create, edit, delete, restore, pin. Gives a usable store now and exercises the write path V2.5 reuses. Reads §0's "editing" as including creating.
- (b) Edit and restore only; nothing can be created until V2.5. Strictest reading of §0, but V2.4 ships an always-empty store.
- (c) Also a dev-only seed import for tests and dogfooding.
- **Recommendation: (a),** with (c) only as test fixtures, never in shipped builds.

**Q2. Repo layout and project scoping (open question 4).**
- (a) One repo, a folder per project plus `user/`. One commit per dream across projects (§6), one hash per task (N9), matches §8's "one memory repo serves all projects". Per-project rollback is a path-limited revert.
- (b) A repo per project plus a user repo. Clean isolation and per-project history, but a dream touching three projects is three commits, and §8 changes.
- (c) One repo, a branch per project. Isolation, but the wake must pin several refs and the user scope has no home.
- **Recommendation: (a).**

**Q3. Repo mechanics.**
- (a) Bare repo, written only through plumbing (temporary index, `commit-tree`, compare-and-swap `update-ref`); the wake reads objects at a commit. Atomic by construction; a crash leaves only stray objects; nothing to edit by hand.
- (b) A working tree the daemon commits from. Users could edit files in an editor, but every write needs dirty-tree handling, and a crash can leave a half-written tree.
- **Recommendation: (a).** The Memory View is the edit surface.

**Q4. Node file format.**
- (a) Markdown with a TOML header. TOML is what svapna's config and rules already use (`toml_edit`); readable in git diffs.
- (b) Markdown with YAML front matter. Common elsewhere, but adds a YAML dependency with a weak Rust ecosystem.
- (c) JSON. Easy to parse, poor to read and diff.
- Also: `pinned`, `protected` and `immune` in the header (they must be in the commit a task reads, and change rarely), scores and clocks in V2.5's ledger.
- **Recommendation: (a),** with the flags in the header.

**Q5. Node kinds and scopes (open question 1).** Taxonomy v0 is provisional and parked.
- (a) A closed, versioned enum now: v0's six kinds (`userPreference`, `behavior`, `projectConvention`, `projectPointer`, `aiFailure`, `selfAssessment`) plus a structural `index`; scopes `user` and `project`. V2.5 can add kinds with a format version bump; tiered decay can key on kind.
- (b) A free string. No migration later, but decay tiers and filters have nothing stable to key on.
- (c) No kind in V2.4. Avoids deciding a parked question, but every V2.4 node then needs a migration.
- **Recommendation: (a).** What dreams extract stays V2.5's.

**Q6. Scope rule (open question 20).**
- (a) Project scope by default. User scope only from a user edit in V2.4; in V2.5, from user-typed text the harness tagged, or distinct sources in at least two projects. The checker enforces that a project node's evidence all comes from its project, and that user nodes never link to project nodes.
- (b) Project scope only until V2.5 decides; no user folder in V2.4. Simpler, but the user can't record "I always want short answers" once.
- (c) The dream model chooses scope. Flexible, but a model call decides what crosses projects.
- **Recommendation: (a).**

**Q7. Links and hints (open question 4).**
- (a) Links in the header only, types `open` and `conflicts`; the hint on the target node; parents' entries rendered by code; flat files, so a node becomes shared by gaining a second inbound link.
- (b) Hint per link, so each parent can say why to open it from there. More precise, but a bad hint has many copies to repair (open question 13).
- (c) Richer types (`supersedes`, `example`, `dependsOn`). More meaning, more checker rules, no consumer yet.
- **Recommendation: (a).**

**Q8. What the root slot holds.** §7's example lists "the projects a user works on".
- (a) The user root plus the current project's root; other projects never shown. Fewer tokens, and no cross-project leak.
- (b) As §7's example: every project with a one-line summary, plus the current project's root. Lets the agent know other work exists, at a cost on every call and a leak of project names.
- **Recommendation: (a),** and amend §7's example.

**Q9. How an entry leaves the root profile (open question 18).**
- (a) Explicit relink only (user, or V2.5 dream); the checker caps each root's size, so adding means demoting; demotion goes under an `index` node, never deletion; pinned entries never demoted by a dream; V2.5 picks what to demote (lowest root score first).
- (b) Automatic: when over the cap, code demotes the lowest-scored entries. No model involvement, but needs V2.5's ledger and moves entries without a commit the user can read as a decision.
- (c) Root entries expire after N active days unused. Simple, but use of a root entry is only a declaration, which agents may skip.
- **Recommendation: (a).**

**Q10. Code references (open question 2, first half).**
- (a) Repo-relative path, optional symbol, and the branch and commit where confirmed; checked by `cat-file -e` and a fixed-string `git grep -w`. Deterministic and cheap; a symbol check is textual, so a renamed but same-named symbol elsewhere in the file still passes.
- (b) Paths only. Simplest; misses a deleted function in a surviving file.
- (c) Symbols resolved by a language parser. Precise, but a per-language table, which svapna avoids (V2.3 Q14).
- **Recommendation: (a).** No line numbers (§6).

**Q11. Staleness and immunity for facts (open question 2, second half).** Paril is unsure.
- Staleness: (a) refs must resolve at their recorded commit to be written; staleness at the branch tip (then the default branch once merged or deleted) is a warning shown in the Memory View; V2.5's dream moves stale nodes to the bench. (b) Also hide stale nodes from the wake in V2.4. Safer, but code that hides memory with no user-visible decision.
- Immunity: (a) "code-verified" means every code ref of the fact resolves on the default branch, and immunity lapses when one goes stale; user-stated facts can be immune. (b) Only the user marks facts immune. (c) Keep §6's wording and leave the test to V2.5.
- **Recommendation: staleness (a); immunity (b) for V2.4,** since V2.4 has no AI writer, and (a) as V2.5's starting point.

**Q12. Navigation tool set.**
- (a) `memory_open` and `memory_applied` only. Matches §7 and the wake-loop tool list; measures navigation before adding anything.
- (b) Also a keyword search over titles and hints. Fewer hops on a deep graph, but drifts toward retrieval-by-query, which §7 replaced with hints.
- (c) Full-text grep over memory. Most powerful; least aligned with §7.
- **Recommendation: (a).** Revisit with Q16's numbers.

**Q13. When the tools are offered and whether they ask.**
- (a) Declared in every agent call, even with empty memory; no prompt in any mode; outside the Auto judge. The prefix never changes with memory; they read only svapna's own data and write only the task record.
- (b) Declared only when the project has memory. Saves about 250 cached tokens per call, but the prefix changes when the first node appears, and the prompt must explain absent tools.
- **Recommendation: (a).**

**Q14. Declarations: what counts and whether they are checked (N6).**
- (a) Count only for nodes opened this task or shown in the root slot; refused ones recorded with a reason; optional 200-character note; no semantic check.
- (b) Also a model check that the change reflects the memory. Catches false declarations, at a call per declaration.
- (c) Accept every declaration. Cheapest, but inflates use with ids the agent never read.
- **Recommendation: (a).**

**Q15. Which memory a task sees (N9).**
- (a) The `live` commit when the task opened, for the whole task. The cached prefix holds; a task's record names exactly what it saw; a user edit reaches the next task.
- (b) Always the latest `live`. Edits reach a running task, but the prefix breaks mid-task and records get muddier.
- **Recommendation: (a).** This reads §6's "lands right away" as landing in the repo at once.

**Q16. Retrieval misses (open question 13).**
- (a) V2.4 records exposure (shown, listed, opened, declared) per task and shows opened-versus-declared counts per node in the Memory View; the user repairs hints by editing; V2.5 attributes misses ("a node existed, wasn't opened, the user corrected the same point") and rewrites hints through the debate.
- (b) Also a code rule now: a node opened N times and never declared is flagged as "hint too broad". Cheap, but before V2.5 there is no repair besides the user.
- **Recommendation: (a),** with (b)'s count shown but no flag.

**Q17. Deletion bench visibility (open question 11).**
- (a) A node benched for a falling score stays in `nodes/`: navigable, out of the root, with no marker to the agent, so use can rescue it. A node benched for stale code or regression moves to `bench/`, which the wake never reads; its inbound links are stashed in the move's commit. Only the user can rescue those.
- (b) All benched nodes invisible; "rescued by use" dropped. Simpler, and changes §6.
- (c) As (a), with a "fading" marker to the agent. Helps it weigh the node, but biases it against use, which is the rescue signal.
- **Recommendation: (a).** V2.4 builds the folder rule; V2.5 moves nodes.

**Q18. Pinned memory with a low score (open question 17).**
- (a) The score keeps moving (the signal isn't lost) but never benches, hides, deletes or demotes a pinned node; below the drop threshold, the morning note and a Memory View badge tell the user, who decides.
- (b) The score freezes while pinned. Simpler, loses evidence that the pin is hurting.
- **Recommendation: (a).** V2.4 ships the pin and the badge's slot; V2.5 the score.

**Q19. Checker: what blocks, what warns.**
- (a) Section 7's split: structure, safety, scope, sizes and refs at their recorded commit block; staleness at the tip and an unreachable checkout warn.
- (b) Staleness also blocks. Memory stays fresh, but any code change can make an unrelated edit fail.
- **Recommendation: (a).**

**Q20. Changes to the memory repo made outside svapna (N15).**
- (a) Held, as rules (P2.4 R6) and the project config (O1 H5) are: the wake keeps using the last acknowledged commit; the Memory View shows the diff; acknowledging runs the checker, and a failing tree stays held.
- (b) Accept the new `live` if it passes the checker. Less friction, but an allowed agent shell write or another local user changes memory silently.
- (c) Warn only (N15's original "detection only").
- **Recommendation: (a).**

**Q21. Secrets in memory.**
- (a) The checker refuses a write containing any value on the redaction list (P2.3 E3: token-named environment values, held keys) or a PEM private-key block; evidence snippets are redacted before storing.
- (b) Also a table of key shapes (cloud key prefixes, high-entropy strings). Catches more, but it is a static name table and false positives block user edits.
- (c) No scan; rely on provenance. Cheapest; a secret pasted in chat can end up in every agent call.
- **Recommendation: (a).**

**Q22. Deleted text stays in git history.**
- (a) Delete removes the node from `live` only; history keeps it, which is what Restore uses. The confirm dialog says so. No purge in V2.4.
- (b) Also "Delete forever", rewriting history. Real forgetting, but it changes every later commit hash, which N9 uses as the record key.
- **Recommendation: (a),** with (b) as a later item if users ask.

**Q23. What Restore covers.**
- (a) Node level only: a past version, or a deleted node. Whole-commit rollback waits for V2.5's morning note, where "undo a dream" means something.
- (b) Also "restore all memory to a commit". Powerful, but it would undo user edits and later dream work together.
- **Recommendation: (a).**

**Q24. The pending list and onboarding memory seeds.** V2.3 Q3 said the preferences box "arrives with the pending list (V2.4, V2.5)".
- (a) V2.5. A pending instruction exists to be confirmed or rejected by the pipeline; in V2.4 it would sit forever.
- (b) V2.4 builds the pending list and the onboarding box, and the slot shows items "stated by the user, not yet confirmed". Useful sooner, but V2.4 then owns harness tagging of user-typed instructions (N7), which is pipeline input.
- **Recommendation: (a).** The `pending_list` slot stays empty in V2.4.

**Q25. Showing applied memories in the chat (§7 "Transparency").**
- (a) A quiet line on the task divider listing declared nodes by title, each opening the Memory View; opens are not listed.
- (b) Also list opened nodes. More detail, more noise.
- (c) Only in the Memory View. Quietest, but the chat no longer shows it as §7 asks.
- **Recommendation: (a).**

**Q26. Where the code lives.**
- (a) A new crate, `svapna-memory`: node format, repo transactions, the checker. It depends on `svapna-store` (layout, whole-file writes) and on the harness git runner, which moves from `svapna-agent`'s `workspace/git.rs` to a shared place. The tools and slot stay in `svapna-agent`.
- (b) Inside `svapna-store`. No new crate, but the store gains git plumbing and a checker, and grows past plain files.
- (c) The checker in `svapna-policy` (pure, like B1), the rest in `svapna-store`. Keeps pure rules together; splits one format across two crates.
- **Recommendation: (a).** Where the git runner moves is the M1 spec's to settle with the reviewer.

## How this resolves the architecture's open questions

| Open question | Where |
|---|---|
| 1. What dreams extract, and scope | Q5 (kinds and scopes as format); extraction stays V2.5 |
| 2. Code references, immunity for facts | Q10, Q11 |
| 4. Graph structure | Q2, Q4, Q7; section 2 and 3 |
| 11. Deletion bench visibility | Q17 |
| 13. Retrieval misses | Q16, Q14 |
| 17. Pinned memory with a low score | Q18 |
| 18. Root profile exit | Q8, Q9 |
| 20. Scope rule | Q6 |

## Contradictions and tensions with existing docs

1. **§7's root profile example** ("the projects a user works on, each with a one-line summary") against project isolation. Q8 (a) amends it.
2. **§6 "An edit lands right away as its own commit"** against a task pinned to its start commit. Q15 reads "lands" as in the repo; the agent sees it from its next task.
3. **N6's "drop declarations for memories never opened"** would refuse every root entry, which is never opened. Q14 counts root entries as seen.
4. **§6's "no orphan nodes"** against benched nodes and tombstones, which have no inbound links by design. The rule covers `nodes/` only (section 7).
5. **§0 "editing or restoring"** may not cover creating a node. Q1 asks.
6. **V2.3 Q3** ("arrives with the pending list (V2.4, V2.5)") against Q24 (a). If Paril takes (a), onboarding's preferences box is V2.5.
7. **Architecture §3** still lists memory seeds in the project config; O1 C7 leaves them out, and seeds go to the probation bench (V2.5). §3 needs a note either way.
8. **N15's "detection only"** against Q20 (a)'s hold. The hold follows the later rules and config pattern (P2.4 R6, O1 H5).
9. **§6 "A stale learning goes to the deletion bench"** has no mover in V2.4. Q11 (a) shows staleness and leaves the move to V2.5; not a contradiction if V2.4 ships before any AI writer.
10. **wake-loop "v1 tools"** lists the memory tools as v1; they arrive in V2.4. first-slice already recorded "no memory tools yet".

## Risks

- **Empty until V2.5.** V2.4's value to a user is what they write by hand. The wake still pays about 250 cached tokens per call for the tool declarations.
- **Agents may not declare.** Use, scores and V2.5's rewards rest on a tool call the model may skip. Declaration rates per model are recorded (N6); no fix is proposed.
- **Hints steer cost.** A broad hint draws opens that sit in history for the rest of the task. Caps bound each open, not their number.
- **Textual symbol checks** pass a symbol that moved meaning but kept its name.
- **Git history keeps deleted text** (Q22), including anything a scan missed.
- **The code-ref resolver reads the user's checkout,** which may be on another branch, moved or offline; refs then show "unchecked".
- **Same-user tampering** with `memory.state.json` while the daemon is stopped defeats Q20's hold (§8's accepted data-folder risk).

## Package split (provisional until Q1 to Q26 are answered)

Sizes as in the V2.3 plan: S one PR, M one or two, L a stack of two to four.

| Package | Scope | Crates | Needs | Size | Spec reviewer |
|---|---|---|---|---|---|
| M0-D | Docs: architecture §3, §6, §7 amendments, open questions marked; wake-loop note | docs | Paril's answers | S | Fable |
| M0-S | One spec and tests doc per package | docs | Paril's answers | — | per row |
| M0-P | System prompt revision: memory slot labels, the two tools, "memory is data" | `svapna-agent` (prompts) | M0-S for M3; lands with M3 | S | Paril (P2.4 SP1) |
| M0-K | Spike, local, no model calls: `cat-file --batch` read latency, compare-and-swap `update-ref` with concurrent readers, `core.fsync` on Git for Windows, `git grep -F -w` time on a 50,000-file repo, on C: and E: | scratch | nothing | S | — |
| M1 | Memory repo: layout, bare repo init, node parse and write, ids, read at commit, write transaction, state file, start-up repair, outside-change detection, trailers, tombstones | new `svapna-memory`; `svapna-store` (layout); harness git runner moved | M0-S, M0-K | L | Fable (persisted contract) |
| M2 | Integrity checker: rules, caps, secret scan, code-ref resolver | `svapna-memory`; `svapna-agent` or `svapna-policy` for the redaction list (spec decides) | M1's format | M | Fable |
| M3 | Wake: root slot renderer, `memory_open`, `memory_applied`, pinned commit per task, exposure and declaration records, the divider line's data | `svapna-agent` (tools, context.rs, task.rs, records), `svapna-protocol`, `svapna-store` (records) | M1, M2, M0-P | L | Fable (model-facing data) |
| M4 | Daemon and protocol for the Memory View: list, get, history, create, edit, delete, restore, pin, acknowledge, status notification, write lock | `svapna-daemon`, `svapna-protocol` (generated TypeScript), `svapna-ipc` relay | M1, M2 | M | Fable (write path) |
| M5 | App: Memory View pages (M5a inspect and history; M5b edit, create, delete, restore, pin, acknowledge), divider line (M5c) | `app/src/ui`, `app/src/model`, `app/src/generated` | M4; M3 for M5c | L | Opus max |

- **Order:** M0-K and M0-S first; M1; M2; then M3 beside M4; M5 after M4. The critical path is M1, M2, M4, M5.
- **Prompt:** M0-P is one revision, landing with M3, so the cached prefix changes once. If V2.3's O0-P has not landed by then, the two revisions are combined.
- **Tests:** all $0 in model calls: the fake provider for the agent loop, fixture memory repos and fixture project repos in temporary folders, golden bytes for the root slot and open output, and crash cuts between each write step.
- **V2.3 dependencies:** M3 and M5 sit beside V2.3's context slot (O1 X) and settings page (O9a); no V2.3 package is needed to start M1 or M2.
