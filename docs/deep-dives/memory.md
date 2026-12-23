# Deep dive: project-level memory foundation

**Status:** planner draft, reviewed by Fable 18 Dec. Batch 1 (Q1 to Q7, Q20, Q24, Q26 and P-R1) is decided: Paril accepted the recommendations on 18 Dec, without yet reviewing this deep dive's content. Batch 2 (Q8 to Q16, Q19, Q21 and the Q9 add-on) is decided: Paril accepted the recommendations on 19 Dec, taking Fable's pick where planner and reviewer differed (Q11's immunity half, Q13). Answers to questions are not approval of this document or the specs. Batch 3 (Q22, Q23, Q25) is decided too: Paril accepted the recommendations on 19 Dec, with the exception to the plan's P2 for missing or old git. The reviewer's settled items (R1 to R22) and the Antigravity findings Fable accepted (A1 to A19) are on his veto list; where an A item amends an R item or the text above it, the A item wins. Base: main 9d36957. Issue #140 (V2.4). It builds on V2.3 ([onboarding-and-gates.md](onboarding-and-gates.md), [v2.3-packages.md](../plans/v2.3-packages.md)) and on the O1 spec in open PR #173. Nightly dreaming is V2.5 (#141).

**Scope:** the memory repo and its layout, the node format and links, the root profile, the wake agent's memory tools, declared and applied tracking, the zero-token integrity checker, the Memory View (inspect, edit, restore), project scoping, the interface V2.5 builds on, security, crash safety and cost. It lays out options for architecture open questions 1, 2, 4, 11, 13, 17, 18 and 20, and touches N6, N9 and N15 where V2.4 must record or detect something.

## Headline

- One local git repo, `memory.git`, inside svapna home: a folder per project plus a `user/` folder. Never pushed. Written only through git plumbing with a compare-and-swap ref update, under P2.2 G3 to G5's guards, so a reader never sees a half-written graph and the repo can't run code (Q2, Q3, R1).
- A node is one Markdown file with a TOML header: id, title, kind, scope, a one-line summary, a "when to open" hint, links, code references, evidence and stamps. Scores stay out of the file (Q4).
- The wake agent in a plain chat gets a small root profile (the user root plus the current project's root, never another project's). It opens deeper nodes with one tool and declares what it applied with another. No vector store and no search (Q8, Q12). Onboarding chats get neither (R18).
- The integrity checker is pure code over a tree: it runs before every memory write and on the live commit at daemon start. It never calls a model (Q19).
- In V2.4 only the user writes memory, in the Memory View: create, edit, delete, restore, pin. The dream pipeline, scoring, benches and the pending list are V2.5; V2.4 leaves them a stable interface (Q1, Q24, section 13).
- Cost: zero model calls of its own. Per agent call, the root slot (cached, at most 2,000 estimated tokens, empty while memory is empty) and two tool declarations, sent only when the task's commit holds a node the task can see (Q13 (c)); per opened node, at most about 2,000 estimated tokens in history.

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
refs/svapna/kept/<n>                 old tips kept on a non-fast-forward acknowledge (R13)
tree at live:
  user/root.md                       user-scope root
  user/nodes/<id>.md                 user-scope nodes
  projects/<projectId>/root.md       the project's root
  projects/<projectId>/nodes/<id>.md project nodes
  projects/<projectId>/bench/<id>.md invisible nodes (V2.5 writes; Q17)
  projects/<projectId>/tombstones/<id>.toml
```

- Nodes are flat under `nodes/`. A node's place in the graph is its links, never its folder, so a node becoming shared moves no file (Q7).
- Beside the repo, `<svapna home>\memory.state.json` (whole file, P1.2 R5) holds the last commit svapna wrote or the user acknowledged, and a pending commit with its base during a write (section 15).
- Temporary index files go in `<svapna home>\memory-tmp\`, emptied at daemon start.
- **Guards (R1).** Every git call on `memory.git` follows P2.2 G3: no system or global config, `core.hooksPath` at the empty `workspaces\no-hooks\` folder, the existing overrides, and `GIT_NO_REPLACE_OBJECTS=1` (already among them). Before every call svapna compares `memory.git\config` with its own copy and rewrites it whole only on a mismatch, under the memory lock (A8; P2.2 G5's content), checks the no-hooks folder is empty and not a link, and that `memory.git`, `memory-tmp` and the state file are not links (A2), and applies P2.2 G4's checks: no reparse point inside the repo, and no `objects\info\alternates`, `info\grafts`, `shallow` or `commondir`. A failed check puts memory in the unavailable state (section 15). Otherwise a hook or config planted by code a project check ran (V2.3 Q8) would run inside the daemon, outside the agent's job, where P2.4 C1 does not refuse its pipe calls.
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
- **`protected`** is set by any user edit and means a dream can't rewrite the text (§6). **`pinned`** is the user's "don't forget this". **`immune`** is exemption from time decay (§6); V2.4 reserves it and never sets it; the pin is the user's one control (Q11 (d)). All three are rare and must be in the commit a task reads, so they live in the header (Q4). Scores, clocks, strikes and bench state live in V2.5's ledger.
- **Format version (R12).** `v` above the version this build knows, anywhere in the tree, puts memory in the unavailable state (section 15), never a per-node failure.
- **Evidence never reaches the agent (R7).** No tool output, slot or prompt carries evidence snippets: a user-scope node's snippet can quote another project's chat.
- Root nodes (`root.md`) have the fixed id `root`, kind `index`, and links that are the root profile's entries.
- V2.5's per-project scope narrowing (§6) will need a header field or a ledger entry; unknown header keys are refused, so a field means a format bump. Noted, not blocking.

## 3. Links

- Two link types (Q7): `open` (navigation: the target appears as an entry when its source is opened) and `conflicts` (the two nodes may contradict; §6 conflict rule 4). A `conflicts` link is shown in both nodes' open output.
- The "when to open" hint lives on the target node (`open_when`), not on each link. Every parent shows the same hint, and repairing a bad hint is one edit (Q7, Q16).
- Entries are rendered by code from the target's header: `title`, `summary`, `open_when`, id. Parents never copy a child's text, so nothing goes out of step.
- Cycles are allowed. Every node in `nodes/` must be reachable from its scope's root by `open` links (no orphans; the rule covers `nodes/` only, R15). Nothing in `nodes/` may link into `bench/` or `tombstones/`.
- A project node may link to a user node. A user node never links to a project node, so user scope never pulls one project's memory into another (Q6).

## 4. Root profile

- **What the slot holds** (Q8): the user root's entries, then the current project's root entries, rendered as entry lines under two labels. Another project's memory never appears. Plain chats only: onboarding runs get no root slot (R18; O7 R1).
- **Budget:** the slot's budget (`root_profile`, default 2,000 estimated tokens, P1.3 V12: UTF-8 bytes divided by 3). The checker caps each root's rendered size (user root 600, project root 1,200), so a written graph always fits the default. If the user lowers the budget, the renderer drops whole entries from the end and adds a fixed cut marker, as O1 X3 does, so the slot never stops a run with `contextLimit`.
- **Leaving the root** (Q9): only by an explicit relink, from the user in the Memory View, or from a V2.5 dream. The checker refuses a tree whose root is over its cap, so a dream that adds an entry must demote one. Demotion moves the entry under an `index` node linked from the root, never deletes it. Pinned entries are never demoted by a dream.
- The root slot changes only at task boundaries (Q15), so the cached prefix holds within a task.

## 5. Navigation tools

Two tools, in plain chats only; onboarding runs keep exactly their four tools (R18; O7 R3). They are declared, and the memory paragraph is sent as part of the root slot, only when the task's pinned commit holds at least one node the task can see (Q13 (c)). That is fixed for the whole task, so the cached prefix holds within it. Three conditions:

- Once a chat's history holds a memory tool call, both tools stay declared for that chat, since some providers refuse history calls to undeclared tools.
- Only real nodes count, never an empty `root.md`.
- The sentence that memory is data stays in `system.md`, outside the slot's budget, so a small budget can't cut it.

- **`memory_open { id }`:** returns the node at the task's pinned commit: title, kind, scope, summary, body, code refs, and its `open` and `conflicts` targets as entry lines. Never evidence (R7). Ids come from the root slot or an earlier open. A node in `bench/`, a tombstoned id, another project's node or an unknown id returns "no such memory", one fixed text for all. Output is capped at 6,000 bytes (about 2,000 estimated tokens); the checker guarantees every node's rendered output fits, so nothing is cut at read time (R19).
- **`memory_applied { ids, note? }`:** records that the agent applied these memories in this task, with an optional note of at most 200 characters on how. The agent gets one answer per refused id, the same fixed text whatever the reason; the reason goes only in the record, so the tool can't be used to probe which ids exist (R6).
- **Rendering:** node text goes inside a fixed `<memory-node>` delimiter with `<`, `>` and `&` escaped, as A2 I5 renders judge input, so a node can't close its own block (proposed default).
- **Permission:** both tools are harness reads and a harness record write, not file actions. They run without a prompt in every mode and never go to the Auto judge (Q13). They never touch the user's files or the network.

## 6. Declared and applied tracking

- **The pinned commit** goes on the task's start record, as O3 W3 does for the config hash, so abandoned, discarded and cut-off tasks have it too (R14). The start record also lists the root entries shown, since a lowered budget drops entries and the commit alone no longer says which (A13).
- **Facts recorded per task** (Q14, Q16): each node listed as an entry (by which open); each node opened, with the first time; each declaration, with its note, its model id, and whether the node was seen in the root slot or opened (root entries are scored separately, §6; R16); each refused declaration and its reason (`notOpened`, `unknown`).
- **A declaration counts** only for a node opened in this task or shown in the root slot. Anything else is refused, never use. This is N6's "drop declarations for memories never opened", widened to root entries, which are never opened (R16).
- **No semantic check** of a declaration in V2.4 (Q14). The declaration rate per model is computable from the records (N6).
- **Where:** the tool calls are already in `messages.jsonl`. The `finished` task record (P2.5 C3) gains a `memory` section with the derived summary; repair rebuilds it from the tool-call records. Orchestrator children's opens and declarations roll up into the parent's record (§5.7).
- **The user sees** declared memories as a quiet line on the task divider, each opening its node in the Memory View (Q25; §7 "Transparency").

## 7. The integrity checker

A pure function: a tree snapshot (paths to bytes), the scope it covers, and a code-reference resolver in; a list of problems out. No model, no network, no clock beyond what is passed in. The same function serves user edits now and dreams in V2.5. It runs on bytes in memory; nothing is written to the object store until it passes (R3).

**Blocking rules** (Q19). A write with any of these is refused and nothing changes.

| Rule | What it checks |
|---|---|
| Parse | UTF-8, `+++` header, valid TOML, known field types; unknown header keys refused; a newer `v` makes memory unavailable instead (R12) |
| Header complete | Every required field for the node's author (section 2) |
| Ids | Valid form, matches the file name, unique in the repo, `root` only for roots |
| Links resolve | Every `to` names a live node in an allowed scope (section 3) |
| No orphans | Every node in `nodes/` reachable from its root by `open` links (R15) |
| Quarantine | No live link into `bench/` or `tombstones/` |
| Duplicate titles | Titles unique per scope, compared case-insensitively after trimming |
| Sizes | Per field and per node caps; root caps; each node's rendered open output within 6,000 bytes (R19) |
| Scope | A node sits in its scope's folder; whether evidence must come from its own project depends on Q6 (an evidence item has no project field today) |
| Text | No control or bidi characters in title, summary, hint, ids, body (line breaks allowed), evidence snippets and code-ref fields; the same rule for the `memory_applied` note. The spec decides whether U+200C and U+200D stay allowed for Persian and Indic text (R5) |
| Secrets | Q21's scan over every field |
| Code refs at write | `commit` a full hex id and `branch` a valid ref name (R4); `path` not a secret-file name by P2.1 R5 (R8; helper in `svapna-policy`, A17); for a ref added or changed in this write only, the path (and symbol, if given) exists at the recorded commit (Q10; A11) |

**Warnings** (never block): a code ref stale at its branch tip, or at the default branch once its branch is merged or deleted (Q11 (a)); a project checkout the resolver can't reach (refs "unchecked"). A node that nothing leads to any more after an outside change isn't a warning: accepting runs the checker, which refuses it (M2's spec).

**Caps** (settled by the reviewer, R19): title 80 characters; summary 200; `open_when` 160; body 3,000 bytes; at most 5 evidence items of 300-character snippets; at most 20 `open` links per node, within the open-output rule; at most 500 nodes per project and 200 user nodes; user root 600 and project root 1,200 estimated tokens rendered.

**When it runs:** on the candidate tree of every write, before any object is stored and before the ref moves; on the live commit at daemon start and after an acknowledged outside change (N15's "check at wake start", here as detection plus a hold, Q20). V2.5 runs it on each staging tree.

**Code-ref resolver:** harness git, read-only, against the project's last-known checkout: `git cat-file -e <commit>:<path>`, and for a symbol `git grep -F -w -q -e <symbol> <commit> -- <path>`; branches are passed as `refs/heads/<branch>` (R4). The default branch is `origin/HEAD`, else `main` or `master`, else the ref is "unchecked"; a ref made on a detached HEAD has no branch and is checked at its commit only (Q11). Fixed arguments, no shell, store/git.rs's timeouts. Paths are validated repo-relative first (no `..`, absolute, UNC or device paths).

## 8. The Memory View

A page per project in the app, reached from the project's sidebar group beside its settings page, plus a "Memory for all projects" page for user scope.

- **Inspect:** the graph as an expandable tree from the root (a node linked twice shows under both parents, marked shared), with kind, scope, pinned, protected and stale badges, and per node how often it was opened and declared over the last 50 finished tasks, with no flag (Q16). A filter box over titles. No graph drawing.
- **Node page:** every header field, the body, code refs with their stale or unchecked state, evidence snippets, and the node's history (each commit that touched it, with author and time).
- **Edit directly:** title, summary, hint, body, links, code refs (branch and commit filled from the checkout's HEAD), pin. "Group under a new heading" makes an `index` node and moves the chosen entries under it in one commit (Q9 add-on). Save runs the checker; a failure lists the problems inline and writes nothing. A saved node is `protected`.
- **Create** a node under a chosen parent, with kind and scope (Q1). **Delete** removes the node and its inbound links (listed before confirming) and writes a tombstone (section 10). A delete that would orphan nodes reachable only through it is refused by the checker; the M4 spec decides what the user is offered (relink them, or delete them too).
- **Restore** (Q23): a past version of a node, or a deleted node, back to live, one memory at a time.
- **When memory is held or unavailable,** the sidebar badge and a chat notice say so (Q20, the plan's P2). When it is unavailable only because git is missing or too old, the badge and the reason show on the Memory page, with no notice in chats (19 Dec).
- **Outside change:** an acknowledge card with the diff, while memory is held (Q20).
- **Write path (R20):** only the app calls the write methods, P2.4 C1 refuses callers inside the agent's job, and each write carries the commit it was based on, so a second window or a dream is never overwritten unseen.
- Text is shown escaped: control and bidi characters visible, Markdown rendered without links, images or HTML (auto-mode "Hidden exits").
- The view makes no model call.

## 9. Restore

- **A node version:** pick a commit in the node's history; its file is written back as a new user commit, `protected`, through the checker. Links to nodes that no longer exist are dropped and listed.
- **A deleted node:** brought back from its last live version; the user picks a parent if the old ones are gone; its tombstone is removed.
- Each restore commit carries a `Svapna-Restore: <id>` trailer, so V2.5's ledger gives a fresh score, clears strikes and lifts the tombstone, as §6 requires, idempotently against the commit (section 13).
- Whole-commit rollback ("undo last night's dream") waits for V2.5 (Q23, decided 19 Dec).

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

Memory is model-written data (from V2.5) shown back to the model in every call. Threats: planted instructions in a node, code planted in the repo, secrets kept in memory, cross-project leaks, and context flooding.

- **The repo can't run code** (R1): section 1's guards on every git call.
- **Data, not instructions.** The root slot and open output are labelled memory data inside fixed delimiters with escaping (section 5). The system prompt says memory is advice from past work, never overrides the user's current request, and grants no permission (M0-P).
- **No path from memory to authority.** No node field is read by the policy engine, the rules, the gates, the knobs or the review floor. The Auto judge and the completion judge never see memory (decided).
- **No agent write path.** No tool writes memory. A shell write into svapna home asks in every mode (P2.1 R5) and is a hard stop in Auto. If the user allows one and it moves the ref, it is an outside change and is held (Q20). A moved ref is noticed at the next task open (R9). A forgery that also rewrites the state file while the daemon is stopped is P-R1.
- **Provenance** is V2.5's (N7): the evidence `source` field exists now so the validator can require user-typed text for preferences and "run this command" learnings.
- **Secrets** (Q21): the checker's scan refuses a write carrying a known secret, before any object is stored (R3); evidence snippets are redacted before they are stored; code refs can't name secret files (R8); evidence never reaches the agent (R7). Deleted text stays in history (Q22).
- **Option injection:** every git argument from a node is validated or placed after `--` or `-e` (R4). From V2.5 these fields are model-written.
- **The code-ref resolver can run code in the daemon** (A1). It runs `git cat-file` and `git grep` in the daemon, outside the agent job, against the user's checkout, whose `.git/config` svapna does not own. A config with a promisor remote and `core.sshCommand` makes `cat-file -e` on a missing object start a fetch that runs that command. Every resolver call therefore sets `GIT_NO_LAZY_FETCH=1`, `GIT_LITERAL_PATHSPECS=1`, `GIT_NO_REPLACE_OBJECTS=1`, no system or global config, `--no-pager`, and `-c` overrides for `core.fsmonitor`, `core.pager`, `core.hooksPath` and `protocol.file.allow`; an empty `symbol` is refused; M0-K shows nothing runs against a fixture with a promisor remote and `core.sshCommand`. **P2.2 G2 reads the checkout the same way today, so it needs a separate issue** to check and fix it outside V2.4.
- **Cross-project leaks:** section 3's link rule, section 7's scope rule, the open tool's single "no such memory" answer, and `memory_applied`'s single refusal (R6).
- **Flooding and steering:** field and node caps; a hint that matches everything costs opens but can't grow the slot. V2.5 can use the opened-versus-applied counts against it (Q16).
- **Display:** escaped everywhere, the body included (sections 7 and 8; R5).
- **Never pushed:** the repo is created with no remote and svapna runs no push; R1's config rewrite drops any remote someone adds.

## 13. The interface V2.5 builds on

- **Read:** the graph at any commit; the live commit; a node's history.
- **Write transaction:** start from a base commit, apply node writes and moves (including to `bench/`), run the checker, then a compare-and-swap of `live` from the base. On a lost race, rebase on the new `live` and re-check (§6: "the user's text wins"). Staging refs under `refs/svapna/staging/`.
- **The checker** as a library over any tree.
- **Commit trailers** as the event log; tombstone files.
- **Per-task records:** pinned memory commit on the start record, listed, opened, declared (with root or opened), refused (section 6).
- **Header fields** for kind, scope, evidence, stamps, `protected`, `pinned`, `immune` (section 2). Scope narrowing will need a format bump (section 2).
- **Reserved:** `bench/` (never read by the wake), staging and kept refs, the trailer keys. The ledger, benches, scores and the pending list are V2.5's to place.

## 14. Wake reads at a pinned commit

- A task records the `live` commit when it opens (N9; R14) and reads the root and every open at that commit, by object id, through one long-lived `git cat-file --batch` process per daemon (proposed default). A write mid-task never changes what the task sees (Q15).
- At each task open svapna reads `live` (one ref read) and compares it with the recorded commit; a mismatch raises Q20's hold there, not only at the next write or start (R9).
- The next task in the chat reads the new `live`. So a user edit lands at once as a commit, and the agent sees it from its next task.

## 15. Crash safety and atomic writes

- **No working tree** (Q3). A write: build the candidate tree in memory and run the checker on its bytes (R3); only then hash the files into objects, build the tree with a temporary index in `memory-tmp\`, and `commit-tree`; record the new commit and its base as `pending` in `memory.state.json`; `update-ref refs/heads/live <new> <old>`; record it as `last`. A crash before the ref update leaves only unreachable objects of checked content.
- **Durability (R10):** harness git calls run with `core.fsync=committed,reference`, so the ref update is synced as well as the objects; the spike confirms it on Git for Windows.
- **Start-up repair** (A7, replacing R10's wording): a stale `refs/heads/live.lock` is removed first. With a `pending` entry: `live` equals it, finish the record; `live` equals its base, check the pending commit is whole and passes the checker, then redo the ref update; otherwise an outside change. Without one: `live == last` is fine, anything else is an outside change (Q20). A failed write clears `pending`.
- **State file failure (R11):** if `memory.state.json` can't be written, the record held in memory still moves and a diagnostics warning is written; after a restart the repo shows as changed outside, which fails safe (as O1 W2).
- **Unavailable memory (R12):** a missing, unreadable or guard-failing repo, or a node with a newer `v`, puts memory in a third state beside `ok` and held: the root slot is empty, both tools answer with one fixed text, the Memory View says why, and nothing crashes.
- **Acknowledging a rewritten history (R13):** when an acknowledged outside change is not a fast-forward of the old `live`, the old tip is kept under `refs/svapna/kept/<n>`, so commits named by task records (N9) and used by Restore are never pruned.
- **One writer at a time:** a daemon-wide memory write lock for user edits; V2.5 dreams use the compare-and-swap and rebase instead of holding it across a run.
- **Housekeeping:** `git gc` at most once a day while no task is open, pruning only unreachable objects older than two weeks, under R1's guards.

## 16. Cost

Token figures use P1.3 V12's estimate (bytes divided by 3).

| Item | Size | When |
|---|---|---|
| Root slot | 0 while memory is empty; at most 2,000; an entry line about 100 to 150 | Every plain-chat agent call; part of the cached prefix, changes only between tasks |
| Two tool declarations | about 250 | Plain-chat agent calls, cached, only when the task's commit holds a visible node or the chat's history holds a memory tool call (Q13 (c)) |
| `memory_open` result | at most about 2,000; a typical node 300 to 800 | Per open; then resent in history on later calls |
| `memory_applied` | about 50 to 100 | Per declaration |
| Checker, Memory View, records | 0 | Never a model call |

- A task that opens three typical nodes early and makes 15 more calls resends about 1,500 to 2,500 tokens of memory per call, mostly as cache reads.
- The throwaway dream spike (Nov) produced 61 observations from 17 chats, 74% project conventions, statements averaging 119 characters (about 40 tokens). It is evidence for the size caps, not a decision.

## Questions for Paril

Grouped by the reviewer's three batches. Each question keeps the planner's recommendation; where the reviewer differs or adds, a "Reviewer:" line follows.

### Batch 1: blocks the package split and M1 (decided by Paril, 18 Dec)

The reviewer agrees with the planner on Q1, Q2, Q3, Q4, Q6, Q7, Q20, Q24 and Q26. The real choices are Q5 and P-R1.

**Q1. What writes memory in V2.4.** With no dream, memory is empty unless someone writes it.
- (a) Only the user, in the Memory View: create, edit, delete, restore, pin. Gives a usable store now and exercises the write path V2.5 reuses. Reads §0's "editing" as including creating.
- (b) Edit and restore only; nothing can be created until V2.5. Strictest reading of §0, but V2.4 ships an always-empty store.
- (c) Also a dev-only seed import for tests and dogfooding.
- **Recommendation: (a),** with (c) only as test fixtures, never in shipped builds.
- **Decided: (a),** only the user writes memory, in the Memory View, with (c) only as test fixtures, never in shipped builds (Paril accepted recommendations 18 Dec).

**Q2. Repo layout and project scoping (open question 4).**
- (a) One repo, a folder per project plus `user/`. One commit per dream across projects (§6), one hash per task (N9), matches §8's "one memory repo serves all projects". Per-project rollback is a path-limited revert.
- (b) A repo per project plus a user repo. Clean isolation and per-project history, but a dream touching three projects is three commits, and §8 changes.
- (c) One repo, a branch per project. Isolation, but the wake must pin several refs and the user scope has no home.
- **Recommendation: (a).**
- **Decided: (a),** one repo, a folder per project plus `user/` (Paril accepted recommendations 18 Dec).

**Q3. Repo mechanics.**
- (a) Bare repo, written only through plumbing (temporary index, `commit-tree`, compare-and-swap `update-ref`), under R1's guards; the wake reads objects at a commit. Atomic by construction; a crash leaves only stray objects; nothing to edit by hand.
- (b) A working tree the daemon commits from. Users could edit files in an editor, but every write needs dirty-tree handling, and a crash can leave a half-written tree.
- **Recommendation: (a).** The Memory View is the edit surface.
- **Decided: (a),** a bare repo written only through plumbing, under R1's guards (Paril accepted recommendations 18 Dec).

**Q4. Node file format.**
- (a) Markdown with a TOML header. TOML is what svapna's config and rules already use (`toml_edit`); readable in git diffs.
- (b) Markdown with YAML front matter. Common elsewhere, but adds a YAML dependency with a weak Rust ecosystem.
- (c) JSON. Easy to parse, poor to read and diff.
- Also: `pinned`, `protected` and `immune` in the header (they must be in the commit a task reads, and change rarely), scores and clocks in V2.5's ledger.
- **Recommendation: (a),** with the flags in the header.
- **Decided: (a),** Markdown with a TOML header, with `pinned`, `protected` and `immune` in the header (Paril accepted recommendations 18 Dec).

**Q5. Node kinds and scopes (open question 1).** Taxonomy v0 is provisional and parked.
- (a) A closed, versioned enum now: v0's six kinds (`userPreference`, `behavior`, `projectConvention`, `projectPointer`, `aiFailure`, `selfAssessment`) plus a structural `index`; scopes `user` and `project`. V2.5 can add kinds with a format version bump; tiered decay can key on kind.
- (b) A free string. No migration later, but decay tiers and filters have nothing stable to key on.
- (c) No kind in V2.4. Avoids deciding a parked question, but every V2.4 node then needs a migration.
- (d) A closed enum with `index` and only the three kinds a user can sensibly pick (`userPreference`, `projectConvention`, `projectPointer`); V2.5 adds the rest with its format bump, once the taxonomy is decided.
- **Recommendation: (a).** What dreams extract stays V2.5's.
- **Reviewer: (d).** `aiFailure` and `selfAssessment` mean nothing for a node the user writes, and V2.4 has no other writer; (d) keeps the stable key and decides less of a parked question.
- **Decided: (d),** a closed enum with `index` plus `userPreference`, `projectConvention` and `projectPointer`; V2.5 adds the rest through a format bump. It decides less of the taxonomy Paril parked. (Paril accepted recommendations 18 Dec; where planner and reviewer differed, the reviewer's narrower option was taken — Paril may change)

**Q6. Scope rule (open question 20).**
- (a) Project scope by default. User scope only from a user edit in V2.4; in V2.5, from user-typed text the harness tagged, or distinct sources in at least two projects. The checker enforces that user nodes never link to project nodes, and that a project node's evidence all comes from its project, which needs a project field on each evidence item.
- (b) Project scope only until V2.5 decides; no user folder in V2.4. Simpler, but the user can't record "I always want short answers" once. It also confines a P-R1 forgery to one project.
- (c) The dream model chooses scope. Flexible, but a model call decides what crosses projects.
- **Recommendation: (a),** with a project field on evidence items so the rule is checkable.
- **Reviewer:** agrees with (a); notes the evidence-field gap: either evidence gains a project or chat field, or the rule moves to V2.5's validator.
- **Decided: (a),** project scope by default, user scope only from a user edit in V2.4, with a project field on each evidence item so the checker can enforce the rule (this closes the reviewer's evidence-field gap) (Paril accepted recommendations 18 Dec).

**Q7. Links and hints (open question 4).**
- (a) Links in the header only, types `open` and `conflicts`; the hint on the target node; parents' entries rendered by code; flat files, so a node becomes shared by gaining a second inbound link.
- (b) Hint per link, so each parent can say why to open it from there. More precise, but a bad hint has many copies to repair (open question 13).
- (c) Richer types (`supersedes`, `example`, `dependsOn`). More meaning, more checker rules, no consumer yet.
- **Recommendation: (a).**
- **Decided: (a),** links in the header only, types `open` and `conflicts`, the hint on the target node (Paril accepted recommendations 18 Dec).

**Q20. Changes to the memory repo made outside svapna (N15).**
- (a) Held, as rules (P2.4 R6) and the project config (O1 H5) are: the wake keeps using the last acknowledged commit; the Memory View shows the diff; acknowledging runs the checker, and a failing tree stays held. Checked at each task open (R9).
- (b) Accept the new `live` if it passes the checker. Less friction, but an allowed agent shell write or another local user changes memory silently.
- (c) Warn only (N15's original "detection only").
- **Recommendation: (a).** It adds a card, where N15 said detection only.
- **Reviewer (Antigravity):** offer two more things, both new user-visible behaviour, both recommended. A way out: an outside commit that fails the checker can never be acknowledged, and a bare repo leaves nothing to edit, so the hold card needs a second button that puts `live` back to the last acknowledged commit and keeps the rejected one under a kept ref. And a sign outside the Memory View that memory is held or unavailable, for a user who never opens that page.
- **Decided: (a),** an outside change is held and acknowledging runs the checker, plus the reviewer's two additions: the hold card gets a second button that puts `live` back to the last acknowledged commit and keeps the rejected commit under a kept ref, and a sign outside the Memory View shows when memory is held or unavailable (Paril accepted recommendations 18 Dec).

**Q24. The pending list and onboarding memory seeds.** V2.3 Q3 said the preferences box "arrives with the pending list (V2.4, V2.5)".
- (a) V2.5. A pending instruction exists to be confirmed or rejected by the pipeline; in V2.4 it would sit forever.
- (b) V2.4 builds the pending list and the onboarding box, and the slot shows items "stated by the user, not yet confirmed". Useful sooner, but V2.4 then owns harness tagging of user-typed instructions (N7), which is pipeline input.
- **Recommendation: (a).** The `pending_list` slot stays empty in V2.4.
- **Decided: (a),** the pending list and onboarding memory seeds are V2.5's; the `pending_list` slot stays empty in V2.4 (Paril accepted recommendations 18 Dec).

**Q26. Where the code lives.**
- (a) A new crate, `svapna-memory`: node format, repo transactions, the checker. It depends on `svapna-store` (layout, whole-file writes) and on the harness git runner, which moves from `svapna-agent`'s `workspace/git.rs` to a shared place, with P2.2 G3 to G5's guards. The tools and slot stay in `svapna-agent`.
- (b) Inside `svapna-store`. No new crate, but the store gains git plumbing and a checker, and grows past plain files.
- (c) The checker in `svapna-policy` (pure, like B1), the rest in `svapna-store`. Keeps pure rules together; splits one format across two crates.
- **Recommendation: (a).** Where the git runner moves is the M1 spec's to settle with the reviewer.
- **Reviewer (Antigravity):** (a) should name `svapna-policy` among the new crate's dependencies: `svapna-memory` depends on `svapna-store`, `svapna-policy` and the git runner, never on `svapna-agent` (A17).
- **Decided: (a),** a new crate, `svapna-memory`, depending on `svapna-store`, `svapna-policy` and the harness git runner, never on `svapna-agent` (A17); where the git runner moves is the M1 spec's to settle with the reviewer (Paril accepted recommendations 18 Dec).

**P-R1. Forged memory after a daemon restart (raised by the reviewer; accepts a risk).**
- *Part of svapna:* the memory repo and its state file, with the root slot every agent call carries.
- *Why:* Q20's hold compares `live` with the commit in `memory.state.json`. Both are files in svapna home. Since V2.3 Q8, a project's checks run code the agent wrote with no prompt, and that code can write a new memory commit and a matching state file. While the daemon runs nothing changes, because it holds the record in memory; after the next start, the forged memory is live with no card. User-scope nodes are in every project's root slot, so one project's code can plant text in every later agent call on the machine. It persists and crosses projects, so it is larger than §8's data-folder line suggests.
- (a) Accept it as §8's same-user risk, and say so there and in the memory spec.
- (b) Ship V2.4 with no user scope, so a forgery stays inside its project (Q6 (b)).
- (c) Hold memory after every daemon start until the user has looked, at a card per restart.
- **Recommendation (planner and reviewer): (a).** No file-based check stops code that runs as the user; the same limit holds for rules, project settings and the Auto notice (O8-P3). It is one more reason to treat the OS sandbox as the real fix.
- **Decided: (a),** accept it as §8's same-user risk, and say so there and in the memory spec (Paril accepted recommendations 18 Dec).

### Batch 2: blocks M2 and M3 (decided by Paril, 19 Dec)

The reviewer agrees with the planner on Q8, Q9, Q10, Q12, Q14, Q15, Q16, Q19 and Q21. The real choices are Q13 and Q11.

**Q8. What the root slot holds.** §7's example lists "the projects a user works on".
- (a) The user root plus the current project's root; other projects never shown. Fewer tokens, and no cross-project leak.
- (b) As §7's example: every project with a one-line summary, plus the current project's root. Lets the agent know other work exists, at a cost on every call and a leak of project names.
- **Recommendation: (a),** and amend §7's example.
- **Decided: (a),** the user root plus the current project's root, other projects never shown; §7's example is amended (Paril accepted recommendations 19 Dec).

**Q9. How an entry leaves the root profile (open question 18).**
- (a) Explicit relink only (user, or V2.5 dream); the checker caps each root's size, so adding means demoting; demotion goes under an `index` node, never deletion; pinned entries never demoted by a dream; V2.5 picks what to demote (lowest root score first).
- (b) Automatic: when over the cap, code demotes the lowest-scored entries. No model involvement, but needs V2.5's ledger and moves entries without a commit the user can read as a decision.
- (c) Root entries expire after N active days unused. Simple, but use of a root entry is only a declaration, which agents may skip.
- **Recommendation: (a).** The dream half waits for V2.5.
- **Reviewer (Fable, from Antigravity's plan review), for Paril as an addition to Q9:** with a root at its cap, Q9 (a)'s user relink can't be done in steps: a new `index` node linked from the root goes over the cap, and an entry unlinked first is an orphan. Options: (a) one Memory View action, "Group under a new heading", that makes the `index` node and moves the chosen entries in one commit (on top of the change-set write, P-S20); (b) no action in V2.4: at the cap the user deletes or shortens entries, and grouping waits for V2.5's dreams. **Recommendation: (a);** without it Q9 (a)'s user half does not work at the cap.
- **Decided: (a),** explicit relink only, with the root caps enforced by the checker; V2.5 picks what a dream demotes. **The add-on: yes,** "Group under a new heading" in the Memory View makes the `index` node and moves the chosen entries in one commit (Paril accepted recommendations 19 Dec).

**Q10. Code references (open question 2, first half).**
- (a) Repo-relative path, optional symbol, and the branch and commit where confirmed; checked by `cat-file -e` and a fixed-string `git grep -w`, with R4's argument checks and R8's secret-path rule. Deterministic and cheap; a symbol check is textual, so a renamed but same-named symbol elsewhere in the file still passes.
- (b) Paths only. Simplest; misses a deleted function in a surviving file.
- (c) Symbols resolved by a language parser. Precise, but a per-language table, which svapna avoids (V2.3 Q14).
- **Recommendation: (a).** No line numbers (§6).
- **Decided: (a),** a repo-relative path, an optional symbol, and the branch and commit where confirmed; no line numbers (Paril accepted recommendations 19 Dec).

**Q11. Staleness and immunity for facts (open question 2, second half).** Paril is unsure.
- Staleness: (a) refs must resolve at their recorded commit to be written; staleness at the branch tip (then the default branch once merged or deleted) is a warning shown in the Memory View; V2.5's dream moves stale nodes to the bench. (b) Also hide stale nodes from the wake in V2.4. Safer, but code that hides memory with no user-visible decision. (c) Show the agent a "may be stale" mark on a code ref in `memory_open`'s output.
- Immunity: (a) "code-verified" means every code ref of the fact resolves on the default branch, and immunity lapses when one goes stale; user-stated facts can be immune. (b) Only the user marks facts immune. (c) Keep §6's wording and leave the test to V2.5. (d) In V2.4 `immune` is reserved and never set; pin is the user's one control.
- **Recommendation: staleness (a); immunity (b) for V2.4,** since V2.4 has no AI writer, and (a) as V2.5's starting point.
- **Reviewer: staleness (a), not (c)** (the mark depends on the checkout at that moment, so one pinned commit could read two ways); **immunity (d):** (b) has no control behind it, since the Memory View edits pin but not `immune`, and §6 already says a memory the user tells svapna not to forget has no timer, which is the pin. The code-verified test is V2.5's.
- **Reviewer (Antigravity):** the question must say how the default branch is found and what a detached HEAD gives. Suggested: `origin/HEAD`, else `main` or `master`, else "unchecked"; a ref made on a detached HEAD has no branch and is checked at its commit only.
- **Decided: staleness (a),** a warning in the Memory View, never hidden from or marked to the agent in V2.4. **Immunity (d),** the reviewer's pick: `immune` is reserved and never set in V2.4, and the pin is the user's one control. The default branch is `origin/HEAD`, then `main` or `master`, else "unchecked". A ref made on a detached HEAD has no branch and is checked at its commit only (Paril accepted recommendations 19 Dec; where planner and reviewer differed, he took the reviewer's).

**Q12. Navigation tool set.**
- (a) `memory_open` and `memory_applied` only. Matches §7 and the wake-loop tool list; measures navigation before adding anything.
- (b) Also a keyword search over titles and hints. Fewer hops on a deep graph, but drifts toward retrieval-by-query, which §7 replaced with hints.
- (c) Full-text grep over memory. Most powerful; least aligned with §7.
- **Recommendation: (a).** Revisit with Q16's numbers.
- **Decided: (a),** `memory_open` and `memory_applied` only (Paril accepted recommendations 19 Dec).

**Q13. When the tools are offered and whether they ask.**
- (a) Declared in every plain-chat agent call, even with empty memory; no prompt in any mode; outside the Auto judge. The prefix never changes with memory; they read only svapna's own data and write only the task record.
- (b) Declared only when the project has memory. Saves about 250 cached tokens per call, but the prefix changes when the first node appears, and the prompt must explain absent tools.
- (c) The two tools are declared, and the memory paragraph is sent as part of the root slot, only when the task's pinned commit holds at least one node the task can see. Fixed for the whole task, so the prefix holds within a task, as O1 X6 does for an empty settings slot. P2.4 T1's "same set for every chat" gains an exception and its tests change.
- In every option: no prompt in any mode, outside the Auto judge.
- **Recommendation: (a).**
- **Reviewer: (c).** In V2.4 nearly every user's memory is empty, so (a) charges every call about 250 tokens for tools that return nothing; token efficiency comes first.
- **Reviewer (Antigravity):** (c) needs three conditions. Once a chat's history holds a memory tool call, both tools stay declared for that chat, since some providers refuse history calls to undeclared tools. Only real nodes count, never an empty `root.md`. The sentence that memory is data stays in `system.md`, outside the slot's budget, so a small budget can't cut it. Fable still recommends (c) with these.
- **Decided: (c),** the reviewer's pick, with its three conditions: the tools stay declared once a chat's history holds a memory tool call, only real nodes count, and the sentence that memory is data stays in `system.md`. No prompt in any mode, outside the Auto judge (Paril accepted recommendations 19 Dec; where planner and reviewer differed, he took the reviewer's).

**Q14. Declarations: what counts and whether they are checked (N6).**
- (a) Count only for nodes opened this task or shown in the root slot; refused ones recorded with a reason, with one fixed answer to the agent (R6); optional 200-character note; no semantic check.
- (b) Also a model check that the change reflects the memory. Catches false declarations, at a call per declaration.
- (c) Accept every declaration. Cheapest, but inflates use with ids the agent never read.
- **Recommendation: (a).**
- **Decided: (a),** only nodes opened this task or shown in the root slot count; no semantic check (Paril accepted recommendations 19 Dec).

**Q15. Which memory a task sees (N9).**
- (a) The `live` commit when the task opened, for the whole task. The cached prefix holds; a task's record names exactly what it saw; a user edit reaches the next task.
- (b) Always the latest `live`. Edits reach a running task, but the prefix breaks mid-task and records get muddier.
- **Recommendation: (a).** This reads §6's "lands right away" as landing in the repo at once.
- **Decided: (a),** the `live` commit when the task opened, for the whole task (Paril accepted recommendations 19 Dec).

**Q16. Retrieval misses (open question 13).**
- (a) V2.4 records exposure (listed, opened, declared, root or opened) per task and shows opened-versus-declared counts per node in the Memory View; the user repairs hints by editing; V2.5 attributes misses ("a node existed, wasn't opened, the user corrected the same point") and rewrites hints through the debate.
- (b) Also a code rule now: a node opened N times and never declared is flagged as "hint too broad". Cheap, but before V2.5 there is no repair besides the user.
- **Recommendation: (a),** with (b)'s count shown but no flag. The attribution half waits for V2.5.
- **Reviewer (Antigravity):** "recent tasks" needs a size. Suggested: the last 50 finished tasks of the project, or of all projects for a user-scope node, from the task records that still exist.
- **Decided: (a),** exposure recorded per task, and opened-versus-declared counts shown per node over the last 50 finished tasks, with no flag (Paril accepted recommendations 19 Dec).

**Q19. Checker: what blocks, what warns.**
- (a) Section 7's split: structure, safety, scope, sizes (including the open-output rule, R19) and refs at their recorded commit block; staleness at the tip and an unreachable checkout warn.
- (b) Staleness also blocks. Memory stays fresh, but any code change can make an unrelated edit fail.
- **Recommendation: (a).** The caps themselves are settled (R19).
- **Reviewer (Antigravity):** A11 narrows option (a)'s code-ref rule: it blocks only for refs a write adds or changes; an untouched ref whose commit is gone after a squash or rebase warns. Settled because the wide rule makes memory unusable after an ordinary rebase, but it changes what (a) lists.
- **Decided: (a),** section 7's split, as A11 narrows it: a code ref blocks only when the write adds or changes it (Paril accepted recommendations 19 Dec).

**Q21. Secrets in memory.**
- (a) The checker refuses a write containing any value on the redaction list (P2.3 E3: token-named environment values, held keys) or a PEM private-key block, before any object is stored (R3); evidence snippets are redacted before storing; code refs can't name secret files (R8).
- (b) Also a table of key shapes (cloud key prefixes, high-entropy strings). Catches more, but it is a static name table and false positives block user edits.
- (c) No scan; rely on provenance. Cheapest; accepts the risk that a secret pasted in chat ends up in every agent call.
- **Recommendation: (a).**
- **Decided: (a),** refuse known secret values and PEM private-key blocks before anything is stored; no table of key shapes (Paril accepted recommendations 19 Dec).

### Batch 3: decided 19 Dec

**Q22. Deleted text stays in git history.**
- (a) Delete removes the node from `live` only; history keeps it, which is what Restore uses. The confirm dialog says so. No purge in V2.4.
- (b) Also "Delete forever", rewriting history. Real forgetting, but it changes every later commit hash, which N9 uses as the record key.
- **Recommendation: (a),** with (b) as a later item if users ask.
- **Reviewer: (a), but this accepts a risk the draft undersells.** A user who deletes a node because it holds a secret has not removed it: it stays in the repo's objects in svapna home, where code a project check runs can read it. The confirm dialog must say so in plain words, and that wording is Paril's. "Delete forever" will be needed as soon as dreams write memory.
- **Decided: (a),** deleting keeps the text in history, and outside commits the user reverts are kept too. The confirm dialog says: "Delete this memory? svapna stops using it, but its text stays in the memory history on this PC, so you can restore it. If it holds a password or key, change that password or key too." "Delete forever" is looked at when dreams write memory (V2.5) (Paril accepted recommendations 19 Dec).

**Q23. What Restore covers.**
- (a) Node level only: a past version, or a deleted node. Whole-commit rollback waits for V2.5's morning note, where "undo a dream" means something.
- (b) Also "restore all memory to a commit". Powerful, but it would undo user edits and later dream work together.
- **Recommendation: (a).**
- **Decided: (a),** one memory at a time; rolling all memory back waits for V2.5 (Paril accepted recommendations 19 Dec).

**Q25. Showing applied memories in the chat (§7 "Transparency").**
- (a) A quiet line on the task divider listing declared nodes by title, each opening the Memory View; opens are not listed.
- (b) Also list opened nodes. More detail, more noise.
- (c) Only in the Memory View. Quietest, but the chat no longer shows it as §7 asks.
- **Recommendation: (a).** Blocks M5c only.
- **Decided: (a),** a quiet line on the task divider lists the memories the agent declared, by title, and each opens in the Memory View (Paril accepted recommendations 19 Dec).

### Can wait for the V2.5 deep dive

V2.4 needs only that the wake never reads `bench/`, which nothing disputes. Also waiting: the dream half of Q9, the attribution half of Q16 and the code-verified half of Q11.

**Q17. Deletion bench visibility (open question 11).**
- (a) A node benched for a falling score stays in `nodes/`: navigable, out of the root, with no marker to the agent, so use can rescue it. A node benched for stale code or regression moves to `bench/`, which the wake never reads; its inbound links are stashed in the move's commit. Only the user can rescue those.
- (b) All benched nodes invisible; "rescued by use" dropped. Simpler, and changes §6.
- (c) As (a), with a "fading" marker to the agent. Helps it weigh the node, but biases it against use, which is the rescue signal.
- **Recommendation: (a).** V2.4 builds the folder rule; V2.5 moves nodes.
- **Reviewer:** (a) is what §6 already says.

**Q18. Pinned memory with a low score (open question 17).**
- (a) The score keeps moving (the signal isn't lost) but never benches, hides, deletes or demotes a pinned node; below the drop threshold, the morning note and a Memory View badge tell the user, who decides.
- (b) The score freezes while pinned. Simpler, loses evidence that the pin is hurting.
- **Recommendation: (a).** V2.4 ships the pin and the badge's slot; V2.5 the score.

## Settled by the reviewer (Fable, 18 Dec; on Paril's veto list)

R1 to R22 are Fable's own findings; A1 to A19 are Antigravity's findings that Fable accepted. Each item only adds a stop, fixes an engineering gap inside the draft's design, or resolves a doc contradiction. Paril may veto any of them.

| Item | What | Where |
|---|---|---|
| R1 | Every git call on `memory.git` uses P2.2 G3's rules (no system or global config, `core.hooksPath` at an empty folder, `GIT_NO_REPLACE_OBJECTS=1`); `config` rewritten whole before each call (G5); G4's checks (no reparse point, alternates, grafts, `shallow`, `commondir`). A requirement on M1 | 1, 12, 15 |
| R2 | M0-K adds three checks: a planted `reference-transaction` hook doesn't run under R1; the ref update is synced (R10); a tampered loose object is reported through `cat-file --batch` | Package split |
| R3 | The checker runs on bytes in memory; objects are written only after it passes, so a refused secret never lands in the object store | 7, 15 |
| R4 | `commit` checked as a full hex id, `branch` by git's ref-name rules and passed as `refs/heads/<branch>`; `path` after `--`, symbol after `-e` | 7, 12 |
| R5 | The control and bidi rule covers the body (line breaks allowed), evidence snippets, code-ref fields and the `memory_applied` note; the spec decides U+200C and U+200D | 7 |
| R6 | `memory_applied` gives the agent one refusal answer; the reason goes only in the record | 5, 6 |
| R7 | Evidence never reaches the agent | 2, 5 |
| R8 | A code ref whose path matches P2.1 R5's secret-file names is refused (O5's helper) | 7 |
| R9 | `live` is compared with the recorded commit at every task open; a mismatch raises Q20's hold | 14 |
| R10 | `core.fsync=committed,reference`; repair redoes the ref update when `live` equals the base of `pending` | 15 |
| R11 | If the state file can't be written, the in-memory record still moves; after a restart the repo shows as changed outside (as O1 W2) | 15 |
| R12 | An unavailable state for a missing, unreadable, guard-failing or newer-format repo: empty slot, fixed tool answer, Memory View says why; a newer `v` anywhere enters it | 2, 7, 15 |
| R13 | A non-fast-forward acknowledge keeps the old tip under `refs/svapna/kept/<n>` | 1, 15 |
| R14 | The pinned memory commit goes on the task's start record (as O3 W3); root entries shown follow from it | 6, 14 |
| R15 | Contradiction 4: the orphan rule covers `nodes/` only; the bench is a quarantine by §6 | 3, 7 |
| R16 | Contradiction 3: a root entry counts as seen; each declaration records whether the node was seen in the root or opened | 6 |
| R17 | Contradictions 7, 9 and 10: §3 gains a note that seeds are V2.5's; no mover for stale nodes is not a contradiction while V2.4 has no AI writer; wake-loop's "v1 tools" gets a docs note | Contradictions |
| R18 | Onboarding chats get no memory tools and no root slot (O7 R1, R3) | 4, 5 |
| R19 | The caps as proposed, plus a blocking rule that each node's rendered open output fits the 6,000-byte cap; nothing is cut at read time | 5, 7 |
| R20 | Memory View writes come only from the app, P2.4 C1 refuses agent processes, and each carries its base commit (M4 spec) | 8 |
| R21 | Delete that would orphan children: the M4 spec decides what the user is offered | 8 |
| R22 | V2.5's scope narrowing will need a format bump; noted so V2.5 expects it | 2, 13 |
| A1 | The code-ref resolver can run code in the daemon through the user's checkout config (promisor remote plus `core.sshCommand`): every resolver call sets `GIT_NO_LAZY_FETCH=1`, `GIT_LITERAL_PATHSPECS=1`, `GIT_NO_REPLACE_OBJECTS=1`, no system or global config, `--no-pager`, `-c` overrides for `core.fsmonitor`, `core.pager`, `core.hooksPath`, `protocol.file.allow`; empty `symbol` refused; M0-K fixture shows nothing runs; separate issue for P2.2 G2 (Antigravity finding, Fable 18 Dec; Paril may veto) | 7, 12 |
| A2 | The no-hooks folder is checked empty and not a link before every call; `memory.git`, `memory-tmp` and the state file are not links; temporary index files are created new, never opened if present; M0-K checks whether the NUL device works as a hooks path and uses it if so (Antigravity finding, Fable 18 Dec; Paril may veto) | 1 |
| A3 | `conflicts` links can't leak across projects: `memory_open` shows a `conflicts` target only in user scope or the current project, never an inbound link from another project; per-node `conflicts` cap; a user node's output cap is checked against its worst single-project view (Antigravity finding, Fable 18 Dec; Paril may veto) | 3, 5 |
| A4 | Acknowledge carries the commit the user was shown and is refused if `live` has moved (Antigravity finding, Fable 18 Dec; Paril may veto) | 8, 15 |
| A5 | No Memory View writes (create, edit, delete, restore, pin) while memory is held or unavailable; while held the view shows the last acknowledged commit and the card the diff to `live` (Antigravity finding, Fable 18 Dec; Paril may veto) | 8 |
| A6 | Acknowledge writes svapna's own commit on top of the outside one, with a trailer naming it; V2.5 reads trailers only from commits svapna wrote and treats commits between as untrusted (forged `Svapna-` trailers) (Antigravity finding, Fable 18 Dec; Paril may veto) | 10, 13, 15 |
| A7 | Start-up repair in order: remove a stale `live.lock`; with `pending`, `live` equals it (finish), equals its base (check the pending commit is whole and passes the checker, then redo the ref update), else outside; a failed write clears `pending` (Antigravity finding, Fable 18 Dec; Paril may veto) | 15 |
| A8 | The config is compared first and rewritten only on a mismatch, under the memory lock; V2.5 dreams take that lock for the short pending, ref update and record step (Antigravity finding, Fable 18 Dec; Paril may veto) | 1, 15 |
| A9 | The long-lived `cat-file` process stops before `gc` and when memory becomes unavailable, restarts when it dies; a death on a corrupt object makes memory unavailable; M0-K tests it beside `gc` (Antigravity finding, Fable 18 Dec; Paril may veto) | 14, 15 |
| A10 | The repo is made at daemon start with an empty first commit on `live`; no repo and no state file is a first start; no repo but a state file is unavailable; `live == last` failing the start check is unavailable (Antigravity finding, Fable 18 Dec; Paril may veto) | 1, 15 |
| A11 | Code refs can't brick memory: "exists at its recorded commit" blocks only for refs added or changed in that write, otherwise warns; refs are checked when the Memory View opens, not at daemon start; at most 10 code refs per node; user-scope nodes have none; a `symbol` on a folder path is refused (Antigravity finding, Fable 18 Dec; Paril may veto) | 7 |
| A12 | The root slot is rendered inside a fixed `<memory-root>` block with the same escaping as `<memory-node>` (Antigravity finding, Fable 18 Dec; Paril may veto) | 4, 12 |
| A13 | Each memory tool result stores, as fields the model never sees, the ids listed, the refusal reason and the model id; the start record lists root entries shown (amends R14); a declaration records both in-root and opened; `memory_applied` takes at most 50 ids, a repeat in a task counts once; entries follow the root's `links` order, and a cut drops project entries from the end first, then user entries (Antigravity finding, Fable 18 Dec; Paril may veto) | 4, 5, 6 |
| A14 | `user/tombstones/` and `user/bench/` exist; any other path is refused, with checker rules for tombstone and bench files; each `root.md` is exempt from id uniqueness and can't be opened, declared, linked to, deleted or pinned; ids unique across `nodes/`, `bench/` and `tombstones/`; self-links and duplicate links refused (Antigravity finding, Fable 18 Dec; Paril may veto) | 1, 2, 7 |
| A15 | `protected` covers text only: set when the user creates, restores or edits title, summary, hint, body or code refs; never on `root.md`, nor on a parent whose links changed because a child was added or removed, nor by a pin (Antigravity finding, Fable 18 Dec; Paril may veto) | 2, 8 |
| A16 | A user-scope write is checked against every project that links to it; a delete updates those links in the same commit; an error tripped by a child's edit names the parent (Antigravity finding, Fable 18 Dec; Paril may veto) | 7, 8 |
| A17 | The secret-path helper lives in `svapna-policy` and doesn't wait for O5; `svapna-memory` depends on `svapna-store`, `svapna-policy` and the git runner, never `svapna-agent`; redaction values are a checker input over the whole file (header, body, evidence, tombstones); the daemon-start check skips the environment-based scan (Antigravity finding, Fable 18 Dec; Paril may veto) | 7, package split |
| A18 | Formats pinned: ids lowercase Crockford base32; `code_refs` has `path`, `symbol?`, `branch`, full hex `commit`; `evidence.source` a closed list; tombstones have `v`, keys and a `reason` list; flags default false; header strings on one line; caps count scalar values; the text rule names its characters, the tag block and U+2028 and U+2029 included; exact trailer keys, the project among them; commits use a fixed svapna identity (Antigravity finding, Fable 18 Dec; Paril may veto) | 2, 7, 10 |
| A19 | The Memory View lists deleted nodes from the tombstones; a restore drops links to anything not in `nodes/`, the bench included, and the user fixes an orphan or repeated title before saving; the tree stops, with a mark, at a node already above it on the same branch (Antigravity finding, Fable 18 Dec; Paril may veto) | 8, 9 |


### Settled during the package plan review (Fable 18 Dec; on Paril's veto list)

These come from Fable's and Antigravity's reviews of [v2.4-packages.md](../plans/v2.4-packages.md) and change the design above; the plan's "Settled by the reviewer" section has the full list.

- **Object re-hash on read:** the reader hashes every object it reads and compares it with the id it asked for; a mismatch makes memory unavailable (A9's rule). An object replaced in place moves no ref, so Q20's hold would never fire.
- **Git missing or below P2.2 G8's minimum (2.45.2)** puts memory in R12's unavailable state with that reason, and the resolver makes no call.
- **A1's list grows:** `git grep` runs with `--no-recurse-submodules` and `--no-textconv`; every call on the user's checkout (including the HEAD and branch read that fills a new code ref, and the staleness lookups) uses the same hardened mode, built in the shared runner in M1 PR1 and reused by issue #187's fix.
- **R1 takes P2.2 G4's whole list,** `config.worktree` and multiply-linked files included, not the shorter summary in section 1.
- **Refs and locks:** `refs/heads/live` is spelled in full everywhere; start-up repair also removes a stale `packed-refs.lock`, only when no svapna git process is alive and after G4's checks pass; a symbolic or packed `live` that differs from the recorded commit is an outside change or a guard failure, never a silent move.
- **Unchecked commits are read with caps:** sizes first, through `cat-file --batch-check`, for the acknowledge diff and the checker at acknowledge; the diff is built from plumbing with no external diff and no textconv.
- **The check hook** takes the candidate tree, the base tree (A11 needs the difference), the redaction values built at that write from current values, and an optional resolver; the daemon-start check passes no resolver and no values. No git call on the user's checkout runs while the memory write lock is held.
- **Change-set writes:** one write is a set of node changes in one commit, so create with its parent link, restore with its parent, delete with its inbound links and R21's choice, and a relink each land whole.
- **`gc`** runs under the memory write lock, only with no `pending` entry and with A9's reader stopped; the daemon schedules it when no task is open.
- **`code_refs`** keeps A18's shape, confirmed by Q10 (a) and Q11 on 19 Dec, with `branch` absent for a detached HEAD; `v = 1` is frozen only when a release build can first write a node.
- **Judges:** the `memory_applied` note, like all memory text, never reaches the Auto judge or the completion judge.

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

1. **§7's root profile example** ("the projects a user works on, each with a one-line summary") against project isolation. Decided by Q8 (a) (19 Dec); §7 is amended.
2. **§6 "An edit lands right away as its own commit"** against a task pinned to its start commit. Decided by Q15 (a) (19 Dec): it lands in the repo at once and reaches the next task. §6 says so.
3. **N6's "drop declarations for memories never opened"** would refuse every root entry. Settled (R16).
4. **§6's "no orphan nodes"** against benched nodes and tombstones. Settled (R15).
5. **§0 "editing or restoring"** may not cover creating a node. Decided by Q1.
6. **V2.3 Q3** ("arrives with the pending list (V2.4, V2.5)") against Q24 (a). Decided by Q24.
7. **Architecture §3** still lists memory seeds in the project config; O1 C7 leaves them out. Settled (R17): §3 gains a note that seeds are V2.5's.
8. **N15's "detection only"** against Q20 (a)'s hold. Decided by Q20.
9. **§6 "A stale learning goes to the deletion bench"** has no mover in V2.4. Settled (R17): not a contradiction while V2.4 has no AI writer.
10. **wake-loop "v1 tools"** lists the memory tools as v1; they arrive in V2.4. Settled (R17): a docs note.
11. **O7 R1 and R3** give onboarding runs no slots and exactly four tools, against "declared in every agent call". Settled (R18): plain chats only.
12. **P2.4 T1** ("same tool set for every chat") gains an exception under Q13 (c), decided 19 Dec; the amendment rides with M3.

## Risks

- **Empty until V2.5.** V2.4's value to a user is what they write by hand. While it is empty, Q13 (c) sends no slot and no tool declarations, so it costs no tokens.
- **Agents may not declare.** Use, scores and V2.5's rewards rest on a tool call the model may skip. Declaration rates per model are recorded (N6); no fix is proposed.
- **Hints steer cost.** A broad hint draws opens that sit in history for the rest of the task. Caps bound each open, not their number.
- **Textual symbol checks** pass a symbol that moved meaning but kept its name.
- **Git history keeps deleted text** (Q22), including a secret the user deleted on purpose, within reach of code a project check runs.
- **The code-ref resolver reads the user's checkout,** which may be on another branch, moved or offline; refs then show "unchecked".
- **Forged memory after a restart** (P-R1): code a project check runs can rewrite the repo and the state file together while the daemon is stopped; with user scope, the forgery reaches every project.

## Package split (as first drafted; the [package plan](../plans/v2.4-packages.md) is the current one)

Sizes as in the V2.3 plan: S one PR, M one or two, L a stack of two to four. The batch that unblocks each package is in brackets.

| Package | Scope | Crates | Needs | Size | Spec reviewer |
|---|---|---|---|---|---|
| M0-D | Docs: architecture §3, §6, §7, §8 amendments, open questions marked; wake-loop note | docs | Paril's answers | S | Fable |
| M0-S | One spec and tests doc per package | docs | Paril's answers, by batch | — | per row |
| M0-P | System prompt revision: memory slot labels, the two tools, "memory is data" | `svapna-agent` (prompts) | M0-S for M3; lands with M3 | S | Paril (P2.4 SP1) |
| M0-K | Spike, local, no model calls: `cat-file --batch` read latency, compare-and-swap `update-ref` with concurrent readers, `core.fsync=committed,reference` on Git for Windows, `git grep -F -w` time on a 50,000-file repo, on C: and E:; plus R2's hook, ref-sync and tampered-object checks; A1's promisor-remote fixture, A2's hooks-path (NUL device) and planted no-hooks folder checks, A9's `cat-file` beside `gc` | scratch | nothing | S | — |
| M1 [batch 1] | Memory repo: layout, bare repo init, R1's guards, node parse and write, ids, read at commit, write transaction, state file, start-up repair, unavailable state, outside-change detection, kept refs, trailers, tombstones | new `svapna-memory`; `svapna-store` (layout); harness git runner moved | M0-S, M0-K | L | Fable (persisted contract) |
| M2 [batch 2, decided] | Integrity checker: rules, caps, open-output rule, secret scan, text rule, code-ref resolver with R4 and R8 | `svapna-memory`; `svapna-agent` or `svapna-policy` for the redaction list (spec decides) | M1's format | M | Fable |
| M3 [batch 2, decided] | Wake: root slot renderer, `memory_open`, `memory_applied`, pinned commit on the start record, task-open ref check, exposure and declaration records, the divider line's data; plain chats only | `svapna-agent` (tools, context.rs, task.rs, records), `svapna-protocol`, `svapna-store` (records) | M1, M2, M0-P | L | Fable (model-facing data) |
| M4 [batch 3, decided] | Daemon and protocol for the Memory View: list, get, history, create, edit, delete, restore, pin, acknowledge, status notification, write lock, base-commit writes from the app only | `svapna-daemon`, `svapna-protocol` (generated TypeScript), `svapna-ipc` relay | M1, M2 | M | Fable (write path) |
| M5 [batch 3, decided] | App: Memory View pages (M5a inspect and history; M5b edit, create, delete, restore, pin, acknowledge), divider line (M5c) | `app/src/ui`, `app/src/model`, `app/src/generated` | M4; M3 for M5c | L | Opus max |

- **Order:** M0-K and M0-S first; M1; M2; then M3 beside M4; M5 after M4. The critical path is M1, M2, M4, M5.
- **Prompt:** M0-P is one revision, landing with M3, so the cached prefix changes once. If V2.3's O0-P has not landed by then, the two revisions are combined.
- **Tests:** all $0 in model calls: the fake provider for the agent loop, fixture memory repos and fixture project repos in temporary folders, golden bytes for the root slot and open output, crash cuts between each write step, a planted hook and config, and a lost ref update.
- **V2.3 dependencies:** M3 and M5 sit beside V2.3's context slot (O1 X) and settings page (O9a); no V2.3 package is needed to start M1 or M2.
