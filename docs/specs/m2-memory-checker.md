# Spec M2: the memory checker and the code-reference resolver

**Status:** Fable-reviewed together with M3, and Antigravity's review triaged by Fable, 19 Dec 2026 (`fable-m2m3.md`). Fable also ruled on the test agent's 19 questions the same day (`fable-m2m3-testq.md`). Every SETTLED item is applied below and listed under "Settled by the reviewer". Paril decided M2-P1 (a) on 19 Dec. No question here is open. Paril's batch 2 answers are answers to questions, not approval of this spec. Plain "Qn" means the deep dive's questions. Ids from other specs carry their spec's name: "M1 F9", "P2.1 R5". Plain "Rn" and "An" are the deep dive's settled items. The rule groups defined here have two or three letters: CK, LK, SZ, TX, SC, SE, CR, GR, ST, OUT, NV. M3's rules are cited as "M3 RS5"; M3's spec is `m3-memory-wake.md`.

**Package:** M2 of V2.4 (issue #140), in the [package plan](../plans/v2.4-packages.md). **Decided design:** [memory.md](../deep-dives/memory.md) sections 2, 3, 4, 5, 7 and 12; Paril's Q4 to Q7, Q20 and Q26 (18 Dec), and Q9, Q10, Q11, Q19 and Q21 (19 Dec). **Settled items built on:** R3 to R5, R7, R8, R15, R19; A1, A3, A11, A14, A16 to A18; P-S2, P-S6, P-S8, P-S16, P-S20, P-S24, P-K2, P-K3 (on Paril's veto list). **Builds on:** [M1](m1-memory-repo.md) (the format F, tombstones T, the hook W5, Checkout mode G8, the version gate G9, interfaces I), P1.2 (S26, S31: a project's `lastKnownPath`), P1.3 V12 (the token estimate), P2.1 R5 (secret file names), P2.3 E3 (the redaction list), A2 I5 (escaping).

## What this package delivers

**The checker.** One pure function that says whether a memory tree may become the live one. It fills M1's check hook. It looks at structure, sizes, scope, text and secrets, and returns every problem it finds, not just the first. A write with any problem is refused before anything is stored.

**The resolver.** Read-only git calls on the user's checkout, in M1's hardened mode. It answers three questions:
- Does a new code reference exist at its recorded commit? Asked before a write, and it can block.
- Is an existing code reference stale? Asked when the Memory View opens, and it only warns.
- What branch and commit is the checkout on? Asked to fill in a new code reference.

**The renderer.** The exact text of an entry line and of a node's open output. The checker measures these sizes and M3 sends the same text to the model, so both use one implementation. M3's spec pins the bytes.

M2 has no caller in shipped code until M4 PR1 (the start check) and M4 PR2 (writes and the staleness read).

**PRs** (plan, M2):
- PR1 is CK, LK, SZ, TX, SC, SE, the pure part of CR (CR1 to CR4), and OUT: the checker and the renderer, wired into M1's hook. It needs M1 PR2 and PR3.
- PR2 is GR, ST and the rest of CR: the resolver, the write-time check and the staleness report. It needs M1 PR1.

## The checker (CK), PR1

- **CK1 The hook.** M2 implements M1 W5's `CheckHook::check(candidate, base, values, refs, action) -> Vec<Problem>`. `action` is what svapna's own write does, and absent at the start check, the probe and an acknowledge (V2.5 D3). One call checks one whole tree. An empty list means the tree is accepted. Every problem returned blocks. Warnings never come from the hook; they come from ST.
- **CK2 Pure.** No model, network, git call on a checkout, or clock. The same inputs give the same list in the same order: by path in byte order, then by rule in this document's order. At most 100 problems are returned, then one `moreProblems { count }` with the number left out. A problem over several files carries the first path in byte order.
  - Within one file and one rule, problems follow the header's key order (M1 F4), then the item's index, counted from 0. A `secret` is reported once per name for each item: a key's index 0 and index 1 each give one, and two hits of one name in the same item give one. A problem about a file that is missing carries the path it had or should have. A scope's count carries the scope's folder. `moreProblems` carries an empty path.
- **CK3 What M1 has already done.** Encoding, TOML, required and refused keys, closed values, canonical form, file size, the id against the file name, and root values (M1 F9, F10). M2 does not repeat them.
- **CK4 Files that didn't parse.** At an acknowledge, M1 runs the hook over the whole tree, files that failed to parse included (M1 X3, Z26). The candidate `TreeView` lists a file that failed to parse with its path and no record. That is how the hook knows the name. A file on an L2 path that failed to parse counts as present under its file name's id, so one bad file doesn't also cause a string of link errors. Rules that need its content skip it. LK9 compares a tombstone's bytes, not what they say, so one that was in the base and no longer parses is still `tombstoneChanged`. In a scope where a file failed to parse, LK5, SZ5 and SZ6 don't run. The acknowledge fails on the parse error anyway.
- **CK5 The callers,** told apart only by the inputs:

  | Caller | `base` | `values` | `refs` |
  |---|---|---|---|
  | A write (M1 W4) | the base commit | current values | gathered results |
  | An acknowledge (M1 X3) | `last` | current values | gathered results |
  | An acknowledge with no `last` | none | current values | gathered results or none |
  | The start check and the pending probe (M1 K8, K7) | none | empty | none |

- **CK6 Rules that need a base.** LK7 to LK9, CR5, CR2's `secretRefPath` and SE2's "changed files only" compare with the base. With no base:
  - LK7 to LK9, CR5 and `secretRefPath` don't run. Memory with no recorded commit can't be reverted (M1 `noLast`), so a code ref whose commit has gone must not block it (A11).
  - SE2 scans every file.
- **CK7 What is checked.** With no base, the whole tree. With a base, only what the change can affect:
  - **Each changed scope:** rules that one file decides alone (SZ1 to SZ3, TX, SC, SE, CR1 to CR4, LK3, LK4) run on added and changed files only; a file at a new path counts as added. Every rule about how files fit together runs over the whole scope.
  - **If the user scope changed,** also every project: its links into the user scope, the open output of each node that links to a changed user node, each user node's output in that project's view (SZ5), and the project root's size (A16).
  - **If a project changed,** also the user nodes its nodes link to with `conflicts`, in this project's view (SZ5).
  - **Id uniqueness** (LK1) always covers the whole repo. It needs only file names, so it reads no content.

  Everything skipped passed the same rules in the base and has the same inputs, so it can't newly fail. An unchanged file is not searched again for values added since it was written (SE2).
- **CK8 Cost.** The hook instance keeps, keyed by blob id, only what the blob alone decides: the parsed header, the body's length, the length of the node's own entry line, and the length of its open output without the two lists. SZ5 and SZ6 are always summed from those and the candidate's links. Entries are dropped only when their blob is in neither the last accepted tree nor the candidate. The start check fills it. Target once filled: 50 ms for a write to a 500-node project. Tests use a 2-second bound, best of three (timing rule, 9 Dec). `MemoryChecker::header(blob_id) -> Option<Header>` reads a parsed header from this cache and nothing else. A miss returns none and fills nothing. M4 asks only for blob ids it read from the trusted tree (M4 RD8).
- **CK9 A read failure** while the hook reads an unchanged file ends the check with the single problem `unreadable { path }`. What that does to memory's state is M1 E2's.
- **CK10 Rules only loosen within `v = 1`.** The start check runs these rules on memory an earlier build accepted, and a failure there makes all memory unavailable (M1 K8). So once a release can write a node, no later build may add a rule or lower a cap that an accepted tree could fail, unless the format version rises and existing files are migrated. This includes TX1's character list and SE4's marker. This also covers:
  - **The rendered text.** Once a release can write a node, no change to `render_entries` or `render_open` may make any output longer, labels included.
  - **The root caps.** SZ6's limits are the byte figures, 1,800 and 3,600. They don't move if P1.3 V12's estimate changes.
  - **Unicode tables.** LK6's lower-casing uses the build's tables. A PR that updates them states that the update only adds characters. TX1's CJK ranges are fixed.

  Until that first release the bytes can still change (P-S5).

## Links, ids and structure (LK), PR1

- **LK1 Ids are unique** across every `nodes/`, `bench/` and `tombstones/` folder of the repo (M1 F3; A14). `duplicateId { id, paths }`. Each scope's `root.md` is exempt.
- **LK2 Links resolve.**
  - For a node in `nodes/` and for a `root.md`, every link's `to` names a file in `nodes/` of an allowed scope: its own scope, or the user scope when the source is in a project (Q6).
  - Otherwise the problem is one of `linkTargetMissing`, `linkToBench`, `linkToTombstone`, `linkToOtherProject` or `userLinksToProject`, each with the source's path and the target id, and the first that fits in this order. The bench and tombstone cases are the quarantine rule.
  - A link to `root` is `linkToRoot` (A14).
- **LK3 Link form.** In any node file, `root.md` and the bench included:
  - a link to the node itself is `selfLink`. A `root.md` that links to `root` is `linkToRoot` (LK2), not `selfLink`;
  - two links with the same `to` and the same `rel` are `duplicateLink`. One `open` and one `conflicts` link to the same node are allowed.
- **LK4 Root links.** A `root.md` has only `open` links, since they are the root profile's entries (M1 F10). Anything else is `rootLinkKind`.
- **LK5 No orphans** (R15). Every node in `nodes/` is reachable from its own scope's root through `open` links. `orphan { id }`.
  - The rule covers `nodes/` only.
  - A user node that only a project links to is an orphan: the path must start at the user root.
  - The walk stays inside the scope being checked. Cycles are allowed, and it visits each node once.
  - A scope with nodes but no `root.md` gives one `rootMissing { scope }`, not one orphan per node.
- **LK6 Titles are unique per scope** among `nodes/`, after trimming Unicode white space at both ends and lower-casing. `duplicateTitle { ids }`. Roots, the bench and tombstones are exempt. A project and the user scope may share a title.
- **LK7 A root is never removed** (A14). A `root.md` in the base and not in the candidate is `rootRemoved`.
- **LK8 No id disappears or changes scope.** An id in the base's `nodes/`, `bench/` or `tombstones/` is in one of those folders in the candidate. Otherwise it is `idVanished { id }`. It is also in the same scope in the candidate. Otherwise it is `idMoved { id }`. When an id is in none of the three folders, the only problem for it is `idVanished`. When it changed scope, the only problem for it is `idMoved`; LK9 doesn't run for that id. Without this rule an id could be used again (M1 F3), and a later dream could re-learn what the user deleted (deep dive section 10).
- **LK9 Tombstones** (A14; M1 Z32).
  - When a node leaves `nodes/` or `bench/` and is in neither in the candidate, its tombstone is in the scope it left and equals `Tombstone::for_node(<base node>, <the tombstone's own "deleted">)`. Otherwise it is `tombstoneMismatch { id }`.
  - A tombstone in both base and candidate is byte-identical. Otherwise it is `tombstoneChanged { id }`.
  - A tombstone in the base and not in the candidate needs its id in the same scope's `nodes/` (a restore, M1 T2). Otherwise it is `tombstoneChanged { id }`; this covers a move to `bench/`.
  - A tombstone in the candidate and not in the base needs that id in the base's `nodes/` or `bench/` of the same scope. Otherwise it is `tombstoneMismatch { id }`.
- **LK10 Bench files.** LK1, LK3, SZ1 to SZ3, TX, SC, SE and CR1 to CR4 apply. LK2, LK5, LK6, SZ4 and SZ5 don't: the wake never reads the bench, and a benched node may name a node that has since gone. V2.4 moves nothing to the bench.

## Sizes (SZ), PR1

Counts are Unicode scalar values after decoding, unless the row says bytes (A18). The limit itself is allowed. Over it is `tooLong { path, field, limit, actual }` or `tooMany { path, what, limit, actual }`.

- **SZ1 Fields.**

  | Field | Limit | Source |
  |---|---|---|
  | `title` | 80 | R19 |
  | `summary` | 200 | R19 |
  | `openWhen` | 160 | R19 |
  | body | 3,000 bytes | R19 |
  | evidence `snippet` | 300 | R19 |
  | code ref `path` | 300 | proposed |
  | code ref `symbol` | 100 | proposed |
  | code ref `branch` | 250 | proposed |
  | `model`, `dreamLogic` | 80 | proposed |

  A tombstone's `title` has the title's limit.
- **SZ2 Counts per node.** At most 20 `open` links (R19), 10 `conflicts` links (A3; number proposed), 5 evidence items (R19) and 10 code refs (A11). The same 20 applies to a `root.md`. A tombstone lists at most 5 evidence hashes.
- **SZ3 Not empty.** `title`, `summary`, `openWhen`, a present `symbol`, a `snippet`, `model` and `dreamLogic` hold at least one character that isn't white space. `empty { path, field }`. A body may be empty.
- **SZ4 Counts per scope.** At most 500 files in a project's `nodes/` and 200 in `user/nodes/` (R19).
- **SZ5 Open output** (R19, A3). Each node's `render_open` result (OUT3) is at most 6,000 bytes in every view it can be opened in. `openOutputTooLarge { path, title, project?, limit, actual }`.
  - A project node has one view: its own project.
  - A user node has one view per project that links to it with `conflicts`, plus the view with no project. Only the viewing project's `conflicts` links are shown (OUT4), so its largest single-project view decides.
  - The problem names the node whose output is too large. When a child's new title or hint pushes a parent over, that is the parent (A16).
- **SZ6 Root size** (R19; Q9 (a)). The caps measure `render_entries` (OUT2) only: at most 1,800 bytes for the user root's entries and 3,600 for a project root's. These are R19's 600 and 1,200 estimated tokens (P1.3 V12). Everything else in the slot (the heading and its blank lines, the paragraph, the two tags, the two labels) is M3's fixed text and stays within 600 bytes. `rootTooLarge { path, limit, actual }`, in bytes. An edit to a user node that a project root links to can raise that project's root, and the problem names that root.
- **SZ7 The file cap holds.** A node at every SZ1 and SZ2 limit in four-byte text is about 40 KB, under M1 F1's 64 KiB. So M2's rules always decide, as M1 F1 expects.

## Text (TX), PR1

- **TX1 Refused characters** (R5, A18). `badCharacter { path, field, codePoint, offset }` for any of these. The first in each field is reported, with its byte offset in the decoded field.

  | Characters | Why |
  |---|---|
  | Unicode Cc (U+0000 to U+001F, U+007F to U+009F), except LF in a body | control |
  | U+061C, U+200E, U+200F, U+202A to U+202E, U+2066 to U+2069 | bidi |
  | U+2028, U+2029 | hidden line breaks |
  | U+200B, U+2060 to U+2065, U+206A to U+206F, U+FEFF, U+FFF9 to U+FFFB | invisible |
  | U+180E, U+FFFC, U+FFF0 to U+FFF8 | invisible |
  | U+00AD, U+034F, U+115F, U+1160, U+17B4, U+17B5, U+3164, U+FFA0, U+1BCA0 to U+1BCA3 | invisible |
  | U+180B to U+180D, U+180F, except one directly after a character in U+1800 to U+18AF that isn't itself one of them | Mongolian variation selectors |
  | U+1D173 to U+1D17A, U+13430 to U+1343F | format controls |
  | U+FDD0 to U+FDEF, and the last two code points of every plane (U+FFFE, U+FFFF to U+10FFFE, U+10FFFF) | noncharacters |
  | U+E0000 to U+E007F | the tag block |
  | U+E0080 to U+E00FF, U+E01F0 to U+E0FFF | the rest of the tag plane |
  | U+E0100 to U+E01EF, except one directly after a CJK ideograph | variation selectors that can carry hidden text |

  A CJK ideograph here is U+3400 to U+4DBF, U+4E00 to U+9FFF, U+F900 to U+FAFF, U+20000 to U+2EE5F, U+2F800 to U+2FA1F or U+30000 to U+323AF. Private-use characters stay allowed: pasted terminal text and some CJK fonts use them.
- **TX2 U+200C and U+200D are allowed,** singly (R5 leaves this to this spec). Persian, the Indic scripts and joined emoji need them. Each must directly follow a character that isn't ASCII, isn't U+200C or U+200D, and isn't a variation selector. One exception, for joined emoji: U+200D may follow U+FE0F when the character before that U+FE0F isn't ASCII. Anything else is `badCharacter`. A run of them, or one inside ASCII text, is how they hide data.
- **TX3 U+FE00 to U+FE0F** are allowed singly, directly after a character that isn't white space, isn't a variation selector of either range, and isn't U+200C or U+200D.
  In TX2 and TX3, "variation selector" means U+FE00 to U+FE0F, U+E0100 to U+E01EF, U+180B to U+180D and U+180F (TQ20).
- **TX4** Deleted by the reviewer: a tab in a body is refused, as R5 says. It can be allowed later, while a refusal can't be added (CK10). The number is kept so references stay stable.
- **TX5 Where.** Every decoded string: `title`, `summary`, `openWhen`, `model`, `dreamLogic`, evidence `snippet`, code ref `path`, `symbol` and `branch`, a tombstone's `title`, and the body. Ids, hashes, dates and closed values have their own strict forms in M1.
- **TX6 One function.** `check_text(text, TextKind::{Line, Body}) -> Result<(), BadCharacter>`. M3 uses `Line` for the `memory_applied` note (R5; M3 MA5) and the divider title. The note's 200-character limit, and what the agent is told, are M3's.

## Scope (SC), PR1

- **SC1 Folder.** A node's `scope` matches the folder it sits in. `wrongScope { path }`.
- **SC2 Evidence stays home** (Q6). Every evidence item of a project node has that project's id in `project`. `foreignEvidence { path, index }`. A user node's evidence may come from any project.
- **SC3 User scope is the user's in V2.4** (Q6). A node with `author = "dream"` in the user scope is `userScopeNeedsUser`. For `v = 2` files V2.5 replaces this rule with its own ([D3](d3-memory-changes.md) CK1).
- **SC4 Dream nodes.** A node with `author = "dream"` has at least one evidence item. `evidenceMissing`. V2.4 writes none (Q1). In a `v = 2` file an index with `holds` needs none, and other kinds need evidence of their own source (V2.5 D3 CK2, CK3).
- **SC5 `immune` is reserved** (Q11 (d)). `immune = true` is `reservedField`, in V2.5 too (D3 CK4).

## Secrets (SE), PR1

- **SE1 What is refused** (Q21 (a)). A file that holds a redaction value or a private-key marker. `secret { path, field?, name }`. The problem carries the value's name (for example `GITHUB_TOKEN`, or `svapna key` for a held key), never the value, the text around it or its position.
- **SE2 Which files.** Files added or changed against the base. An untouched file is already stored, so refusing the write would protect nothing, and a newly set variable would then block every later edit. With no base, every file.
- **SE3 Redaction values** (A17, P-S24).
  - **The list** is P2.3 E3's: the values of variables with token-like names, 8 characters or longer, and every key svapna holds. M4 builds it at each write from current values. Empty values are ignored. To it come the kept values of the tool servers of every project, on or off (issue 432), from 8 characters on, each under its variable's or header's name, else `svapna key`: the whole value, and the parts of it that are secret alone (MCP3 S3) without the name before a `=` and the first word of a header, with the password inside a `Basic` header. A plain word, which has small letters only, counts just when its name says that it is a secret, such as `DB_PASSWORD` or `--api-key`, or when it is a key or a login (Paril, 2 Jan). One that was changed or removed stays until svapna restarts.
  - **The match** is the value as written, case-sensitive, anywhere in a searched string. A value with CRLF is also searched with LF.
  - **What is searched:** the decoded value of every free string and every hex field, and the body. In a node: `title`, `summary`, `openWhen`, `model`, `dreamLogic`, each evidence `project`, unless it is the id of a project folder in the tree (such an id is already in paths and is not a pasted key, TQ22), each evidence `snippet` and `hash`, each code ref's `path`, `symbol`, `branch` and `commit`. In a tombstone: `title`, `digest` and the evidence hashes.
  - **What isn't:** key names and punctuation, closed values (`kind`, `scope`, `rel`, `author`, `source`, `reason`, the flags), dates, and node ids (`id`, `to`). A node id is made by svapna's code and is 8 characters, so it can't carry a pasted key.
  - A17's "the whole file" means every part of it: header, body, evidence and tombstones.
  - **If the list can't be built** (for example, the keychain can't be read, P2.3 E2), M4 refuses the write. It never passes a shorter list.
- **SE4 Private keys.** Any text matching `-----BEGIN [A-Z0-9 ]*PRIVATE KEY( BLOCK)?-----`, on one line, with the ASCII space only. The opening line alone is enough: a 300-character snippet would cut off the closing one. The name reported is `private key`. SE4 searches the same strings as SE3.
- **SE5 No table of key shapes** (Q21 (a)).
- **SE6 At start** the value list is empty (P-S24), so no value set later can make memory unavailable. SE4 depends only on the file, so it still runs.
- **SE7 Types.** `RedactionValues` is a list of name and value pairs. Its `Debug` form shows names only, and it can't be serialised.
- **SE8 Redacting evidence before storing** (Q21) is the writer's job, so it is V2.5's: in V2.4 nothing writes evidence. The checker refuses whatever a writer missed.

## Code references (CR)

CR1 to CR4 are pure and in PR1. CR5 to CR7 are in PR2.

- **CR1 Where.** At most 10 per node (SZ2), and none on a user node, which belongs to no repo (A11). `codeRefOnUserNode`. M1 F10 already refuses them on a root.
- **CR2 `path`** (R4, R8).
  - It is relative to the repo's top folder, with `/` between parts.
  - Refused as `badRefPath`: an empty part (so also a leading, trailing or double `/`), a `.` or `..` part, a `.git` part in any letter case, and any `\` or `:`. These cover absolute, drive, UNC, device and stream paths, and git's `./` form.
  - A **new** ref (CR5's meaning) whose path names a secret file by P2.1 R5 is `secretRefPath`. With no base the rule doesn't run, like CR5 (CK6). An untouched ref never fails it, so a later change to the policy table can't make memory unavailable (NV6). The test is `svapna_policy::is_secret_path(path)`, the pure public function V2.3's O5 added (A17). It applies P2.1 R5's rule as that rule reads a repo-relative path, names of more than one part included. A1's golden verdict files stay byte-identical.
- **CR3 `commit` and `branch`** (R4).
  - `commit` is exactly 40 or 64 lowercase hex characters. `badRefCommit`. GR5 checks that the length fits the repo.
  - `branch`, when present, is a name git accepts after `refs/heads/`: no part that is empty, starts with `.` or ends with `.lock`; no `..`, `@{`, white space (Unicode white space), control character or any of `~^:?*[\`; no trailing `.`; not `@`; no leading `-`. `badRefBranch`.
- **CR4 No duplicates.** Two code refs on one node with the same `path`, `symbol`, `branch` and `commit` are `duplicateRef`.
- **CR5 A new ref must exist** (Q11 (a); Q19 (a) as A11 narrows it).
  - **Which refs.** Only refs of files in `nodes/`. A ref is untouched when the base has a ref equal to it in all four fields, under the same id, in `nodes/` or `bench/`. Order doesn't count. Any other ref is new. A restored node has neither file in the base, so all its refs are new.
  - **What passes.** Only `Present` (GR6): the path, and the symbol when given, exist at the recorded commit.
  - **What blocks.** Any other result is `codeRefNotFound { path, index, result }`. `Unchecked` blocks too, and a new ref with no result at all counts as not checked (M2-P1 (a), Paril 19 Dec). A new ref that fails CR1 to CR4, TX or SZ gets only that problem, never `codeRefNotFound` as well.
  - **An untouched ref never blocks,** whatever its state (A11). ST reports it.
- **CR6 Gathering** (P-S16). `new_refs(changes, base, values) -> Vec<(ProjectId, CodeRef)>` names the refs a write must check. It leaves out a new ref whose `path`, `symbol` or `branch` holds a redaction value or SE4's marker. Such a ref gets no result, and the checker reports it as `secret` only (CR5's rule). It also returns only refs that pass GR11's rules, that name no secret file (CR2) and that sit in a node with at most SZ1's number of refs; the checker reports the others under their own codes. The caller passes them to GR6 before calling `write` or `acknowledge`, while holding no memory lock. If the base moved meanwhile, M1 refuses the write (`staleBase`, `staleAcknowledge`), so results never apply to the wrong tree.
- **CR7 When the user is stuck.** A restore or an edit can fail CR5 because the commit has gone or the folder is missing. Removing that ref always clears it. What the app offers is M4's and M5's.

## The resolver (GR), PR2

- **GR1 Mode.** Every call uses M1 G8's Checkout mode with `global_config: Off`: hardened environment, explicit `--git-dir`, a working folder svapna owns, 10 seconds a call. The resolver writes nothing. Besides git, it looks at the disk only for GR3's `.git` and GR7's marker file.
- **GR2 Which checkout.** The caller passes the project's checkout as one of `At(folder)`, `None` (no folder, or a project without git) or `Mismatched` (the folder now belongs to another project). M4 decides this from P1.2's project record, whose `lastKnownPath` is the repo's top folder (P1.2 S31). M2 doesn't identify projects.
- **GR3 Before any call.**
  - `--git-dir` is `<folder>\.git`. It may be a folder, or a file that points to one; git follows both.
  - If `.git` is absent, the result is `Unchecked { notGit }` and no process starts.
  - Git missing or too old (M1 G9) gives `Unchecked { gitMissing }` or `{ gitTooOld }`, and no process starts (P-S8).
  - `guard { check: "local" }` from M1 gives `Unchecked { notLocal }`, and no process starts.
- **GR4 The calls.** These are the only forms, as M1 G8 asks. `<id>` is a full hex id that passed CR3 or that git printed.

  | # | Arguments after the mode's own | stdin | Used by |
  |---|---|---|---|
  | V1 | `cat-file -Z --batch-check=%(objectname) %(objecttype)` | NUL-ended names: `<id>^{commit}`, `<id>:<path>`, `refs/heads/<branch>^{commit}`, `refs/remotes/<name>^{commit}` | GR6, ST2, ST4, ST5 |
  | V2 | `grep --no-recurse-submodules --no-textconv -F -w -q -e <symbol> <id> -- <path>` | none | GR6, ST5 |
  | V3 | `symbolic-ref -q refs/remotes/origin/HEAD` | none | ST2 |
  | V4 | `for-each-ref --merged=<id> --format=%(refname) --stdin` | `refs/heads/<branch>` lines | ST3 |
  | V5 | `symbolic-ref -q HEAD` | none | GR8 |
  | V6 | `rev-parse --verify -q --end-of-options HEAD^{commit}` | none | GR8 |
  | V7 | `for-each-ref --format=%(refname) --stdin` | `refs/heads/<branch>` and `refs/remotes/origin/<name>` lines | ST2, ST3 |

  **What git prints is checked before use.**
  - V3's answer is used only if it is one line of the form `refs/remotes/origin/<name>`, where `<name>` passes CR3's branch rule and passes `check_text(name, Line)`. Anything else, and a V3 that fails because git refuses the name, counts as no `origin/HEAD`, and ST2 goes on to `main`.
  - V5's answer gives a branch only if it is one line `refs/heads/<name>` and `<name>` passes CR3's branch rule and SZ1's limit, and passes `check_text(name, Line)`. Anything else is treated as a detached HEAD: no branch. `RefState.tip` therefore never carries a name that fails the text rule.
  - V6's answer must be 40 or 64 lowercase hex characters. An id in V1's answers must equal the id asked for (GR5). An answer line in V1 whose id isn't 40 or 64 lowercase hex characters makes the refs that line answers `Unchecked { gitFailed }` (TQ21).
  - V4's and V7's answer lines count only when they equal a name that was asked. `for-each-ref` also lists refs below a name (`refs/heads/a` matches `refs/heads/a/b`); those lines are ignored.
  - V1 is never run with `--follow-symlinks`.

  V1's `-Z`, V4 and V7 are not among M0-K K2's tested forms, so PR2 runs them against its case (4) fixture before anything uses them (M2-A7).
- **GR5 Reading V1's answers.**
  - Answers come back in the order asked, one per name. A different count is `Unchecked { gitFailed }`.
  - A commit counts only if the type is `commit` and the id printed equals the id asked for. This rejects a tag's id, and a 40-character id in a SHA-256 repo, which git would otherwise take as an abbreviation.
  - A path counts only as `blob` or `tree`. A submodule's own entry counts as missing.
  - A path's answer counts only when its commit's answer counted. Otherwise the ref is `CommitMissing`, whatever the path's answer.
- **GR6 A ref at its recorded commit.** `check_at_commit(project, checkout, refs, deadline, cancel) -> RefResults`, for CR5. It is called once per project of a write. The caller passes one deadline, 30 seconds from the first call, to every project's call of the same write. `RefResults` is keyed by project and the ref's four fields. One V1 call asks for every distinct commit and every `<commit>:<path>`. Then one V2 call runs for each ref that has a symbol and whose path is a blob. Each ref gets one result:
  - `Present`
  - `CommitMissing`: the commit isn't in this checkout
  - `PathMissing`
  - `SymbolOnFolder`: a symbol on a folder path (A11)
  - `SymbolMissing`: V2 exits 1 and prints nothing to stderr
  - `Unchecked { cause }`: `noCheckout`, `mismatched`, `notGit`, `gitMissing`, `gitTooOld`, `timedOut`, `cancelled`, `partialClone`, `notLocal`, `invalid` (GR11) or `gitFailed`. The View's text for `notLocal`: "This project's git data leads somewhere svapna doesn't follow."

  Gathering has 30 seconds in all for the whole write, and each call has the smaller of 10 seconds and what is left. Refs not reached by then are `Unchecked { timedOut }`. A save of one node has at most 10 refs, which takes about 0.7 seconds (M0-K: 58 ms per symbol).

  **Cancelled.** Once `cancel` is set, the call returns at once with every ref `Unchecked { cancelled }`, those already answered included, and starts no further process. The running git call is cancelled as M1 G10 says; the resolver doesn't wait for it to end. Symbol answers that finished before the cancel stay in ST9. The call that was cut adds nothing to it.
- **GR7 Missing, or just not downloaded.** In a partial clone, git answers `missing` for a file whose content was never downloaded, and the mode never fetches it.
  - When V1 gives a missing path, svapna looks for a `*.promisor` file in the repo's `objects\pack`. If there is one, that answer is `Unchecked { partialClone }`, not missing.
  - V2 exits 1 both for "no match" and for "couldn't read the file", but only the second prints to stderr. Exit 1 with stderr output, and any exit above 1, are `Unchecked { gitFailed }`.
  - In a shallow clone an old commit is `CommitMissing`. That is true of this checkout.
  - svapna lists only `<folder>\.git\objects\pack`, names only, and only when `.git` is a folder. It never opens a file there and never follows a `.git` file on disk.
  - When `.git` is a file (a linked worktree), a missing path is reported as missing.
  - In a partial clone a deleted file also reads as `Unchecked { partialClone }`, so path staleness isn't shown there. It is only a warning.
- **GR8 The current position.** `head(checkout) -> Head { branch?, commit }` fills in a new code ref (deep dive section 8; P-S6).
  - V5 gives the branch. Exit 1 means a detached HEAD, so there is no branch (Q11).
  - V6 gives the commit. Exit 1 means there are no commits yet, so no code ref can be made: `noCommits`.
  - For V5 and V6, exit 1 with nothing on stderr means what this rule says. Any other failure is `gitFailed`. That includes V5 when HEAD names a branch git itself refuses.
- **GR9 Symbols are text** (Q10 (a)). A match is the exact text as a whole word, as `git grep -F -w` defines it.
  - A symbol that ends in punctuation may not match: `foo(` isn't found in `foo(1)`, but `foo` is.
  - Nothing matches in a UTF-16 file or through a symbolic link.
  - No parser is used. The same name elsewhere in the file still passes.
- **GR10 No lock.** No resolver call runs while its caller holds the memory lock, shared or exclusive. The caller reads the nodes, lets the lock go, and then calls (M1 W3).
- **GR11 Checked before any process.** Before it starts a process, the resolver runs CR2's form rules (not `secretRefPath`, which is for new refs only), CR3, TX (`Line`), SZ1's limits and SZ3 on each ref it was given. A ref that fails gets `Unchecked { invalid }` and is left out of every call. Refs at an acknowledge come from an outside commit, so nothing else has checked them yet.

## Staleness (ST), PR2

- **ST1 Only a warning** (Q11 (a)). Staleness never blocks a write, never hides a node and never reaches the agent. It shows in the Memory View only.
- **ST2 The default branch** (Q11). The first of these that resolves to a commit:
  1. what `refs/remotes/origin/HEAD` points to;
  2. `refs/heads/main`;
  3. `refs/heads/master`.

  One V3 call, then one V1 call that also asks for the tip of every distinct `branch` in the project's refs. So each tip is turned into an id once (P-K3). An `origin/HEAD` target whose name has ST3's `git describe` form counts as found only if V7 lists it.
- **ST3 Which tip a ref is checked at.**

  | The ref | Checked at |
  |---|---|
  | has no `branch` (made on a detached HEAD) | its recorded commit only |
  | its branch exists, and isn't merged into the default branch or no default branch is found | its branch's tip |
  | its branch is merged or deleted | the default branch's tip |
  | its branch is deleted, and no default branch is found | `Unchecked { noDefaultBranch }` |

  - One V4 call, against the default tip's id, lists the merged branches. "Merged" means the branch's tip is an ancestor of the default tip.
  - A squash merge doesn't look merged to git. Such a ref is checked at its own branch until that branch is deleted.
  - A branch whose tip isn't a commit in this checkout counts as deleted.
  - **A name git can read as `git describe` output.** When a ref doesn't exist, git may read a name that ends in `-g<hex digits>` as the commit whose id starts with those digits. Older versions do so for any such name, newer ones only with a count before it, as in `x-1-g<hex digits>`. svapna treats both as such names. So when a name asked in V1 ends that way, and V1 answers with a commit whose id starts with those digits (letter case ignored), the answer doesn't show that the ref exists. One V7 call, with every such name of the project on stdin, says which exist. A name V7 lists exists, at the tip V1 gave. A name it doesn't list is a deleted branch, or for ST2 a target that isn't found. V7 runs only when there is such a name, after V1 and before V4, inside ST8's bound. If V7 fails, the refs on those branches get `atTip: unchecked { gitFailed }`, and such an `origin/HEAD` target counts as not found.
  - A local `main` that is behind `origin/main` counts as merged, so the newer tip is used.
- **ST4 The whole project's check** (P-K3). `check_project(project, checkout, commit, refs, cancel) -> Vec<RefState>`, where `commit` is the memory commit the refs came from. One V1 call asks for every recorded commit, every path at its recorded commit, and every path at its tip. With ST2 and ST3, a whole project takes at most 4 git processes, or 5 when ST3's V7 call is needed, and no symbol search.
- **ST5 Symbols** (P-K3).
  - A symbol is searched only for the node whose page is open (`check_node(project, checkout, commit, node, cancel)`, at most 10 refs) and at a write (GR6). It is never searched for the whole project.
  - If the file at the tip has the same blob id as the file at the recorded commit, its content is unchanged, so the symbol is as present as when it was recorded. No search runs, and the project check can show it at no cost. This rests on CR5: a stored ref was checked once (M2-P1).
  - Otherwise, until the page is opened, the state says the symbol is not checked yet.
  - A ref with no branch has no tip. In the project check its symbol is `notCheckedYet`, unless ST9 already holds an answer for that blob. The node check searches at the recorded commit.
- **ST6 What a ref's state says.** `RefState { atCommit, atTip, tip?, symbol }`:
  - `atCommit`: `present`, `commitMissing`, `pathMissing` or `unchecked { cause }`.
  - `atTip`: `present`, `pathMissing`, `unchecked { cause }`, or `none` for a ref with no branch.
  - `tip`: the ref name and the commit id it was checked at.
  - `symbol`: `none`, `present`, `missing`, `notCheckedYet` or `unchecked { cause }`.

  `symbol` is `none` for a ref with no symbol. Otherwise it is read where the path was checked last: the tip when there is one, else the recorded commit.
  - the path there is `commitMissing` (a ref with no branch whose recorded commit has gone): `unchecked { commitMissing }`, with no V2 call. The ref isn't stale; it gets A11's "recorded commit not in this checkout" warning only;
  - the path there is a folder: `missing`, with no V2 call;
  - the path there is `pathMissing`: `missing`;
  - the path there is `unchecked { cause }`: `unchecked` with the same cause;
  - else ST5's result.

  If V4 fails, only refs whose branch exists get `atTip: unchecked`.

  A ref is **stale** when `atTip` is `pathMissing` or `symbol` is `missing`. A ref whose commit has gone gets a separate warning, "recorded commit not in this checkout" (A11), and its tip is still checked. `unchecked` uses GR6's causes plus `noDefaultBranch` and `commitMissing`.
- **ST7 When it runs** (P-K3, A11). M4 serves it and M5 asks for it:
  - the project check after the Memory View's first paint;
  - the node check after that node's page paints;
  - never at daemon start, at a task open or on a timer.

  One check runs per project at a time. A running check is shared only between requests with the same project and memory commit; any other request waits its turn. A node check never shares a project check's answer. Closing the view cancels its request, and the git process is cancelled only when every waiter has cancelled.
- **ST8 Time bounds.**
  - The project check has 20 seconds in all, and the node check has 10. Each call has the smaller of 10 seconds and what is left.
  - Past a bound, the refs without an answer are `unchecked { timedOut }`. The next view open tries again.
  - Target for 5,000 refs on one branch, in a release build: 1.5 seconds when the commits read are packed, and 3 seconds when the newest aren't yet (git reads a loose commit's folders again for each name; M0-K's 0.5 seconds for 5,000 names was a packed repo; Paril, 22 Dec). Tests use a 10-second bound, best of three (timing rule, 9 Dec).
- **ST9 The cache** (P-K3). In memory, for the daemon's life.
  - **Key:** the project, the file's blob id and the symbol. **Value:** found or not found.
  - Nothing else is kept. Every check asks V1 afresh for commits, paths and tips.
  - GR6 and ST5 look here before V2, once V1 has given the blob id.
  - 50,000 entries, then it is emptied.

## The rendered text (OUT), PR1

M2 measures this text and M3 sends it, so it lives in `svapna-memory` as `render.rs`, with one implementation. The bytes are pinned in M3's spec (RS5, MO3, DS2). M2 PR1 ships them with goldens both packages share, and M3 changes them only by changing those goldens in the same PR.

- **OUT1 Escaping** is M3 DS2's, built here. DS2 itself is applied inside `render_entries` and `render_open`: `<`, `>` and `&`, then every character TX would report at its place, as `\u` and four lowercase hex digits. Only a body keeps its LF.
- **OUT2 Entry line** is M3 RS5's: `- <id>: <title> | <summary> | open when: <openWhen>`, then LF. `render_entries` gives one per target, in link order. `render_entry(node: &NodeFile) -> String` gives one entry line with its LF, RS5's bytes, DS2 applied. `render_entries(view, ids)` is exactly `render_entry` of each target, joined. SZ6 measures their sum: 1,800 and 3,600 bytes. With empty fields a line is 30 bytes. A user root holds about 10 entries the size of the deep dive's example node, and a project root about 21.
- **OUT3 Open output** is M3 MO3's, byte for byte, with MO4's list from OUT4. There is no LF after `</memory-node>`. The 6,000 bytes cover the whole result, and M3 sends it with nothing added. A link target that isn't in the view is left out. Evidence, dates and `author` never appear (R7), and a code ref carries no staleness mark (Q11 (a)).
- **OUT4 `conflicts` targets** (A3). The list holds the node's own `conflicts` targets in link order, then the nodes that name it with `conflicts`, in id order, each node once. A node is listed only if it is in the user scope or in the viewing project. Nothing says that others exist. Only files in `nodes/` are read for the view. A `conflicts` link from a benched node is never listed.
- **OUT5 The view.** `MemoryView::build(tree, project?)` in `svapna-memory` reads the headers of the nodes the view can see (the user scope, plus one project or none) and holds them with the inbound `conflicts` index. `render_entries(view, ids)` and `render_open(view, node)` take it. M3 builds one per run at the first successful open and keeps it for the run. The checker builds one per project view. Nothing outside the view can reach either function. If a read fails while the view is being built, nothing of it is kept and the call gets M3 UH3's answer.

## Interfaces (I)

All in `svapna-memory`, which never depends on `svapna-agent` (Q26, A17).

- **I1 For M1:** `MemoryChecker`, the `CheckHook` (CK1). M2 also gives shape to three types M1 names but leaves open: `Problem` (Errors), `RedactionValues` (SE7) and `RefResults` (GR6).
- **I2 For M4:**
  - `new_refs(changes, base, values)` (CR6).
  - `Resolver::new(runner)`, with `check_at_commit(project, checkout, refs, deadline, cancel)` (GR6), `head` (GR8), `check_project` (ST4) and `check_node` (ST5).
  - `Checkout::{At, None, Mismatched}` (GR2), `RefResults`, `RefState`.
  - `MemoryChecker::header(blob_id) -> Option<Header>` (CK8; M4 RD8).
  - M4's duties: decide GR2's value; build SE3's list at each write, and refuse the write if it can't; gather results before the lock, with one deadline for the whole write (GR6).
- **I3 For M3.** The reviewer compared both drafts and settled these (S-1 to S-5):

  | # | Interface | What M3 may rely on |
  |---|---|---|
  | I3a | `render_entry(node)`, `render_entries(view, ids)`, `render_open(view, node)` (OUT) | M3's own bytes (RS5, MO3, DS2), built here; an open never needs cutting at read time (R19) |
  | I3b | `MemoryView::build(tree, project?)` (OUT5): the user scope plus one project, or the user scope alone | It holds the inbound `conflicts` index (M3 MO4), so M3 can't leak another project's link |
  | I3c | Root caps: `render_entries` of the user root is at most 1,800 bytes, and of a project root at most 3,600 | Of the slot's 6,000 bytes (2,000 tokens, deep dive section 4), 600 are left for the block's tags, labels and any fixed text. If M3 needs more, one of these numbers changes, and that goes to Fable |
  | I3d | `estimate_tokens(bytes)`: bytes divided by 3, rounded up | The same estimate as P1.3 V12 |
  | I3e | `check_text(text, TextKind::{Line, Body}) -> Result<(), BadCharacter>` (TX6) and `escape_line(text) -> String`, DS2 for one line | M3 uses the first for the note (MA5) and the divider title, and the second for an echoed id (MA4) |
  | I3f | In a trusted commit every link target exists, in an allowed scope (LK2) | M3 needs no text for a missing target |

- **I4 From `svapna-policy`:** `is_secret_path(path: &str) -> bool` (CR2), which O5 added.

## Errors

- **`Problem { code, path, id?, title?, field?, detail }`.** `code` is one of the names in this document, or one of M1's parse errors (M1 Z26). `title` is the node's title, so the app can name the parent in an SZ5 problem. `title` is put in a problem only if that string passes SE3's and SE4's match against the current values and `check_text(title, Line)`, whether or not its file changed. Otherwise it is left out. When `values` is empty (the start check and the pending probe), `title` is left out of every problem. `path` and `id` name the node. `detail` never holds node text.
- `unreadable` as a problem carries a path; M1's error carries `what`.
- **Resolver calls never fail as a whole.** Every failure is an `Unchecked` cause on the refs it touches. Only `head` returns an error: one of the causes, or `noCommits`. M1's `outputTooLarge` on any call is `Unchecked { gitFailed }` for the refs it touches.
- The wording the user sees and the protocol mapping are M4's and M5's.

## Records (D)

- M2 writes no chat, task or state record, and nothing to disk.
- Diagnostics get one line per check that fails: the problem codes, counts and ids. They get one per project check: refs, processes, time, and how many were unchecked, by cause. No line holds node text, a code ref's path or symbol, or a redaction value or its name.

## Not in M2

- Parsing, canonical form, storage, the lock and repair (M1).
- The bytes of the rendered text, the slot around the entries, the tools and their fixed answers, and the note's limit (M3).
- Building change sets, the redaction list and the checkout's identity; offering a way past a failed code ref; the protocol (M4). All wording and badges (M5).
- Moving stale nodes, the code-verified test behind `immune`, redacting evidence, and user-scope rules for dreams (V2.5).
- Issue #187's calls. M2 adds no guard of its own: it uses M1 G8 as it is.

## Must nots

- **NV1** No object is stored while the list of problems isn't empty (R3; M1 N2).
- **NV2** No checkout git call from the checker. No resolver call outside GR4's table, outside Checkout mode, or under the memory lock.
- **NV3** No symbol search for a whole project (P-K3).
- **NV4** Staleness never blocks, hides or marks anything the agent sees (Q11).
- **NV5** No problem, log line or error holds a secret's value.
- **NV6** An untouched code ref, a later environment value or a rebase never makes memory unwritable or unavailable (A11, P-S24).
- **NV7** No path from a node is opened on disk.
- **NV8** The text M2 measures and the text M3 sends come from one function.

## Acceptance checks

Temporary svapna homes and fixture repos. No model calls and no network.

- **M2-A1 One table test per rule,** each with the smallest tree that breaks only that rule and the exact problem expected, for LK, SZ, TX, SC, SE and CR1 to CR4. One valid tree that uses every feature gives no problem. A tree that breaks five rules gives five problems in CK2's order. 101 problems give 100 and `moreProblems { count: 1 }`.
  - For 200 seeded random change sets over a fixture repo with a user scope and three projects, the problems from CK7's check equal the problems from a whole-tree check with the same base. The seed is fixed and printed.
- **M2-A2 Structure.**
  - A cycle reachable from the root passes. A node reachable only through a `conflicts` link is an orphan, and so is a user node that only a project root links to.
  - A user node linking to a project node, a project linking to another project, and links to a benched, deleted, root or unknown id each give their own problem.
  - Deleting a user node that two projects link to names both. With those links removed in the same set, it passes (A16).
  - A delete with no tombstone, with another node's digest, or beside a changed older tombstone is refused. A restore that removes its tombstone passes.
  - Each id move has its own case: an id that changes scope (`idMoved` and nothing else), an id in none of the three folders (`idVanished` and nothing else), a tombstone removed while its id goes to `bench/` (`tombstoneChanged`), and a new tombstone for an id the base's `nodes/` and `bench/` don't hold (`tombstoneMismatch`).
  - With one unparsable file in a scope, LK5, SZ5 and SZ6 report nothing there.
- **M2-A3 Sizes.**
  - Every SZ1, SZ2 and SZ4 limit passes at the limit and fails one over. Character limits are tried in ASCII, in three-byte text and in four-byte emoji.
  - A child's longer title that pushes its parent's output to 6,001 bytes names the parent.
  - A user node edit that pushes a project root to 3,601 bytes names that project's root.
  - A user node with `conflicts` links from two projects passes when each view is at 5,900 bytes, although both together would be over.
  - A body of 3,000 `<` characters fails SZ5, not SZ1.
  - A node at every limit in four-byte text parses (SZ7).
- **M2-A4 Text.** Each TX1 range at both ends, in each TX5 field. A Persian word with U+200C, a Devanagari word with U+200D, a family emoji, a keycap emoji and a Japanese name with an ideographic variation selector all pass. Two joiners in a row, a joiner between ASCII letters and a joiner at the start of a field are refused. A tab fails in a body and in a title. `a` U+FE00 U+200C U+FE01 U+200D, `a` U+FE0F U+200D, and U+2764 U+FE0F U+200D U+FE0F are refused; a heart-on-fire and a rainbow flag pass. A private-use character passes. U+180D after a Mongolian letter passes; after `a`, or two in a row, it is refused. A title of U+3164 alone is refused.
- **M2-A5 Secrets.**
  - A redaction value in a title, a body, a snippet, a symbol and a tombstone is refused. So is a value with `"` and `\` in a header, and a multi-line value with CRLF. A value equal to a key name (`protected`, `evidence`) refuses nothing by that name alone.
  - A redaction value in a new ref's `symbol` starts no process.
  - Through M1's write, the object count in the repo is unchanged (R3).
  - Each private-key kind in SE4 is refused, `-----BEGIN PRIVATE KEY-----` among them, also with the closing line missing. The marker split over two lines passes. A public key and a certificate pass.
  - An untouched node that holds a newly set value doesn't block an edit of another node. An edit of that node is refused.
  - The start check passes with such a node present (P-S24).
  - The value appears in no problem, `Debug` output or diagnostics line. A node with a redaction value in its title that also fails SZ5: the value is in no problem.
- **M2-A6 Code refs at write.**
  - Each refused `path`, `branch` and `commit` form in CR2 and CR3 starts no process. Values that look like options are refused, or have no effect as a `path` or `symbol`.
  - Each GR6 result from a real fixture: `Present` for a file, a folder and a symbol; the others one by one. A path that differs only in letter case is `PathMissing`.
  - After a rebase and `gc`, an edit of a node's title passes with its old ref untouched. Adding a ref to the gone commit is refused. A restored node with such a ref is refused, and passes with the ref removed (A11).
  - (M2-P1) A new ref is refused as not checked when the checkout is missing, not git, mismatched or timed out.
  - An acknowledge with no `last` accepts refs whose commit has gone (CK6).
  - A 40-character id in a SHA-256 repo, and a tag's id, are `CommitMissing`.
  - In a partial clone with the content missing, the result is `Unchecked`, not missing, for a path and for a symbol.
  - `is_secret_path` agrees with P2.1 R5's table, and A1's golden files are byte-identical. A new ref to a secret-named file is refused. An untouched one passes a write and the start check.
  - An `origin/HEAD` that points to `refs/remotes/origin/x@{u}`, to `refs/heads/-x`, to a name with a line break and to a name with a bidi character is ignored. A HEAD on such a branch gives no branch. A deleted branch `a` with a merged branch `a/b` beside it is not reported merged.
  - Paths `app/[id]/route.ts`, `(group)/page.ts` and a file named `*` each resolve to that file only, for the path and for a symbol.
  - A ref with a bad path, a U+0000 in its symbol or an over-long branch, given straight to each resolver function, is `Unchecked { invalid }` and starts no process (GR11).
- **M2-A7 Nothing runs.** Each GR4 form against M0-K K2's case (4) fixture, with every plant, leaves no marker. The unguarded controls do (A1, P-S2). The checkout's files and `.git` are byte-identical after every call.
- **M2-A8 Staleness.**
  - Each row of ST3's table; each default-branch source in turn; an `origin/HEAD` that points to a missing branch; no default at all.
  - A branch merged with a merge commit uses the default tip. One merged by squash uses its own tip until it is deleted, then the default's.
  - A file removed at the tip is stale. A changed file whose symbol has gone shows "not checked yet" until the node check, then stale. A file unchanged since the commit shows its symbol present with no V2 call.
  - Each ST6 `symbol` case. With V4 failing, only refs whose branch exists are unchecked at the tip.
  - A stale ref changes no byte of `render_open` (NV4).
- **M2-A9 Processes and time.** A fake runner records the calls.
  - A project check with 5,000 refs starts at most 4 processes and never `grep`. With a branch name of `git describe`'s form whose commit is there, it starts 5, the extra one V7. A node check starts at most 10 `grep`s.
  - A second node check starts no `grep`, and neither does one after the tip moves without changing the file. A changed file is searched again (ST9).
  - Two requests at once for the same project and memory commit run one check. With another commit, the second waits its turn. One waiter cancelling doesn't stop the other's check.
  - ST8's and CK8's bounds hold, and a hung git gives `unchecked { timedOut }` within the total bound.
- **M2-A10 Rendering.** The goldens are M3-A1's and M3-A10's files, shared. `render_entries` equals `render_entry` of each target, joined. A `</memory-node>` in a body can't close the block. Evidence never appears. A `conflicts` link from another project, or from a benched node, never appears.
- **M2-A11 With M1.** M1's write, acknowledge, probe and start cases pass with M2's hook in place of the stub, on fixtures M2 accepts. The M1 cases that test what M1 alone allows keep the stub: those that need a tab in a title (`N-FULL`), nodes M2 refuses (T-M1-53), a tombstone with no node (T-M1-30) a tombstone removed with no node (T-M1-56), nodes over M2's size limits (T-M1-176), a tree with no root (T-M1-178), a relink that leaves an orphan (T-M1-110) and a node removed with nothing in its place (T-M1-100). The tests doc lists them (T-M2-111).

## Contradictions and gaps in the sources

- **`cat-file -e` against one batch.** Q10 and R4 name `cat-file -e` for paths, and P-K3 asks for one `cat-file --batch-check`. GR4 uses the batch form everywhere: it gives the same answer plus the type, which the symbol-on-a-folder rule needs. Confirmed by the reviewer.
- **"One process"** (P-K3) covers the paths and commits. The default branch, the tips and the merged list need up to three more calls. P-K3's point is no process per reference, so four for a whole project, or five in ST3's `git describe` case, meets it. Confirmed by the reviewer.
- **The warning for an unreachable node.** Deep dive section 7 lists "a node no longer reachable after an outside change" as a warning. But an acknowledge runs the checker (Q20), where an orphan blocks, and while memory is held reads use the last accepted commit. So the warning can never appear, and M2 has none. The orphan shows as a problem on the acknowledge card. Confirmed by the reviewer; M0-D removes that warning from section 7.
- **Parse and "header complete"** are in section 7's blocking table, and M1 F9 does them. M2 keeps only the dream evidence rule (SC4).
- **Merged branches** need `for-each-ref --merged`, which no earlier text names. It is inside M1 G8's list of subcommands.
- **Text that isn't Latin costs more.** The root caps count bytes (P1.3 V12), so a root in Hindi or Japanese holds about a third as many characters as one in English. That follows from R19 and V12. Noted for a later look, since svapna is for regular users everywhere.
- **Token-named variables with ordinary values.** If `APP_SECRET` is set to an ordinary word of 8 letters or more, a memory that uses the word is refused, with the variable named. Q21 (a) decided refusal, and P2.3 O4 already hides such a word in command output.
- **V2.5:** a dream may record a commit that exists only in svapna's own clone of the repo. CR5 checks the user's checkout, so such a ref fails until the work is brought back. SC3 and SC5 are loosened there too.
- **ST6, settled by Fable 19 Dec.** A ref with a symbol, no branch and a recorded commit that has gone has no tip and no path to read. Its `symbol` is `unchecked { commitMissing }`.
- After an acknowledge with no `last`, ST5's shortcut can show a symbol as present that was never checked (CK6).
- **SE3, settled by Fable 19 Dec.** A project id is a 36-character UUID (M1 F5), so an evidence item's `project` is searched too.
- **A large outside change** with more than about 500 new symbol references can't be acknowledged: GR6's 30 seconds run out and the rest block. Revert stays.
- **Three flag emoji** (England, Scotland, Wales) are refused, since they are built from tag characters (A18).

### For other specs

- **M4:** pasted web text often holds U+00AD, which TX1 refuses. Fable proposes that M4 removes it when it normalises what the app sends, as it turns tabs into spaces (M2-6). Both change what the user pasted, so the package plan's M4 scope puts them to Paril.
- **M4:** it turns tabs in a pasted body into spaces when it normalises the body (M1 F8), or raises the question.
- **M4 and M5:** deleting a node whose title holds a secret is refused, because the tombstone carries the title. The way out is to edit the title first, and they word that.
- **M4:** a secret set after a memory was written stays in that memory and reaches the model (SE2). A Memory View badge for it would be new behaviour, which the M4 spec may raise.
- **Issue #187:** any further guard for calls in the user's checkout belongs in M1 G8's shared mode, so M2 adds none.

## For Paril

**M2-P1. A new code reference svapna couldn't check: decided, (a)** (Paril, 19 Dec). Kept here with its options:
- *Part of svapna:* saving a memory in the Memory View when it adds or changes a code reference. Also a restore, and acknowledging an outside change.
- *Why it came up:* two decided lines pull apart. Q11 (a) says a reference "must resolve at its recorded commit to be written". Q19 (a) lists "an unreachable checkout" among the things that only warn.
- *When it happens:* the project folder is missing or moved, the folder isn't a git repo, git fails or takes over 30 seconds, or the file's content was never downloaded (a partial clone). References already stored never block (A11).
- *Options:*
  - (a) Refuse the save. The problem says the reference couldn't be checked. Removing that reference always lets the save through (CR7). Every stored reference has then been seen to exist once, which V2.5's "code-verified" test can build on.
  - (b) Save it, and show the reference as "unchecked" in the Memory View. Less friction for a restore while the folder is away. A stored reference then proves nothing, and the free symbol shortcut (ST5) must go.
- *Fable recommends (a).* In V2.4 a user can only make a reference from the checkout's HEAD, so the folder is there anyway. The cases left are a restore and an acknowledge, and both have a way out.
- *Decided: (a).* The save is refused and says why, and removing the reference lets it through (CR5, CR7, ST5).

One effect of an answer already given: a secret refusal names the variable and has no "save anyway" (Q21 (a); SE1).

## Settled by the reviewer

### Rulings on the planner's defaults (Fable 19 Dec; Paril may veto)

| | Default | Ruling |
|---|---|---|
| DF1 | Joiners allowed singly; the wider character list; the tab | Changed: joiners confirmed, list widened, tab refused (TX) |
| DF2 | "Not checked" blocks a new ref, and never with no base | The first half was Paril's, decided (a) (M2-P1). The second is confirmed (CK6) |
| DF3 | Secret scan of changed files only; the private-key marker alone is enough | Confirmed, both halves (SE2, SE4) |
| DF4 | The new numbers | Confirmed: 10 `conflicts` links, the field limits, 100 problems, 30, 20 and 10 seconds, 50,000 cache entries |
| DF5 | No id disappears, and a delete's tombstone matches its node, at an acknowledge as well | Confirmed (LK8, LK9) |
| DF6 | Rules only loosen within `v = 1` | Confirmed and widened (CK10, CR2) |
| DF7 | Checking only what a change can affect | Confirmed, with a proof test (CK7, M2-A1) |
| DF8 | The renderer in M2 PR1, 600 bytes left for M3's fixed text | Confirmed. The bytes are M3's lines, not JSON (OUT) |
| DF9 | The same-content shortcut for symbols | Confirmed; Paril picked M2-P1 (a) (ST5) |
| DF10 | The partial-clone rule through `*.promisor` files | Confirmed with its limits (GR7) |
| DF11 | `immune = true`, and dream nodes in user scope, refused until V2.5 | Confirmed (SC3, SC5) |
| DF12 | `origin/HEAD`'s tip as the default; a squash-merged branch followed until deleted | Confirmed (ST2, ST3) |
| DF13 | A `secret` in two items of one field | One problem per item (CK2, 22 Dec) |
| DF14 | Which rules read unchanged files | Only rules about how files fit together (CK7, 22 Dec) |
| DF15 | A branch named like `git describe` output | One more read-only call says whether it exists (ST2, ST3, 22 Dec) |
| DF16 | A cancelled check's answers so far | None are returned (GR6, 22 Dec) |
| DF17 | The 5,000-ref test's bound | 10 seconds; the target is for a release build (ST8, 22 Dec) |

### Fable's findings (Fable 19 Dec; Paril may veto)

- **M2-2** Names git prints are checked before they are used again (GR4, M2-A6).
- **M2-3** The resolver checks every reference itself (GR11, CR6, GR6).
- **M2-4** The secret-file rule applies to new references only (CR2, CK6).
- **M2-5** CK10 also covers the renderer, the byte caps and Unicode tables (CK10).
- **M2-6** The text rule: no tab, more refused characters (TX1, TX4, M2-A4).
- **M2-7** The partial-clone rule's limits (GR7). Its cache line was replaced by AG-M2-8.
- **M2-8** Three source contradictions settled (Contradictions and gaps).
- **M2-9** The proof test for CK7 (M2-A1).
- **M2-10** A resolver output that is too large (Errors).

### Shared with M3 (Fable 19 Dec; Paril may veto)

- **S-1** The rendered bytes are M3's lines (OUT1 to OUT3, M2-A10).
- **S-2** The root caps measure `render_entries` only; 600 bytes for M3's fixed text (SZ6, I3c).
- **S-3** One view type, `MemoryView` (OUT5, I3b).
- **S-4** `check_text` and `escape_line` are public, and DS2 is applied inside the renderer (OUT1, I3e).
- **S-5** `unreadable` as a problem against M1's error; `invalid` joins the causes (Errors, GR6).
- **S-9** Build order: M3's spec pins the bytes, M2 PR1 ships them (OUT).
- **M3-Q7** `render_entry` is public, and `render_entries` is those lines joined (OUT2, I3a, M2-A10).

### The test agent's questions (Fable 19 Dec, `fable-m2m3-testq.md`; Paril may veto)

"TQ" numbers are the Q numbers of `m2-memory-checker-tests.md`.

- **TQ1** Changed: the remaining invisible characters are refused, and Mongolian selectors only in their own script (TX1, M2-A4).
- **TQ2** Which M1 cases run with M2's hook (M2-A11).
- **TQ3** The hook sees a failed file's path, and runs once per tree (CK1, CK4).
- **TQ4** Changed: a root's link to `root` is `linkToRoot` only (LK3).
- **TQ5** Changed: `idMoved` stands alone (LK8, M2-A2).
- **TQ6** A new ref that fails another rule gets only that problem (CR5).
- **TQ7** The order and the path of problems (CK2).
- **TQ8** The symbol of a ref with no branch (ST5).
- **TQ9** The shortcut after an acknowledge with no `last` is accepted (Contradictions and gaps).
- **TQ10** Changed: values are searched in the text fields, not in the file's syntax (SE3, SE4, M2-A5).
- **TQ11** Changed: no titles in problems when there are no values (Errors).
- **TQ12** One deadline for the whole write (GR6, I2).
- **TQ13** The real `a` and `a/b` case (M2-A6).
- **TQ14** Changed: names git prints also pass the text rule (GR4, M2-A6).
- **TQ15** The resolver doesn't run `secretRefPath` (GR11).
- **TQ16** A branch whose tip isn't a commit counts as deleted (ST3).
- **TQ17** White space in a branch name is Unicode's (CR3).
- **TQ18** What V6's and V1's ids must be (GR4).
- **TQ19** Changed: a secret never goes on git's command line (CR6, I2, M2-A5).
- **TQ20** The Mongolian selectors count as variation selectors (TX2, TX3).
- **TQ21** A malformed id on a V1 line makes that line's refs unchecked (GR4).
- **TQ22** An evidence `project` is not searched when it names a project folder in the tree, so a pasted key never shows in a `path` (SE3, NV5).

### Antigravity's findings (Antigravity finding, Fable 19 Dec; Paril may veto)

- **AG-M2-1** A secret in a title never rides in another problem (Errors, M2-A5).
- **AG-M2-2** Joiners and variation selectors can't alternate; fixed CJK ranges (TX1 to TX3, M2-A4).
- **AG-M2-3** The cache holds only what a blob alone decides (CK8).
- **AG-M2-4** Tests for paths with pattern characters; the proposed fix was rejected, since M1 G8 already covers it (M2-A6).
- **AG-M2-6** Benched nodes never appear as inbound conflicts (OUT4, M2-A10).
- **AG-M2-7** Every id move is named (LK8, LK9, M2-A2).
- **AG-M2-8** The symbol cache is by blob, and commits are never cached (ST9, GR6).
- **AG-M2-10** The resolver's interface: keys, budget, sharing, cancelling (GR6, ST4, ST5, ST7).
- **AG-M2-11** Deleted files in a partial clone; a path counts only with its commit (GR7, GR5).
- **AG-M2-12** The symbol's state in every case (ST6).
- **AG-M2-13** Exit codes of V5 and V6 (GR8).
- **AG-M2-14** SE4's exact match (SE4, M2-A5).
- **AG-M2-15** Six gaps that blocked table tests (LK3, LK5, CK4, CR5, CR2, CK2, TX1, LK2, SZ6, I1).
- **Duplicate or rejected:** AG-M2-5 (exempting tombstones from the secret scan would keep the secret in `live`) and AG-M2-9 (M1 G9's git 2.45.2 is above both features' first versions).

The planner checked the git behaviour behind GR5, GR7, GR9 and ST3 on a throwaway local repo (git 2.45.2.windows.1, 19 Dec): tag ids and short ids, partial and shallow clones, linked worktrees, symbolic links, submodule entries, `-Z`, and `for-each-ref --merged --stdin`.

### Carried from earlier reviews (on Paril's veto list)

| Item | Where |
|---|---|
| R3 (check before any object is stored) | CK1, NV1 |
| R4 (argument checks) | CR2, CR3, GR4 |
| R5 (the text rule; the joiners) | TX |
| R7 (evidence never reaches the agent) | OUT3 |
| R8 (no secret files in code refs) | CR2 |
| R15 (orphans in `nodes/` only) | LK5 |
| R19 (caps and the open-output rule) | SZ |
| A1 (hardened calls on the checkout; empty symbol refused) | GR1, SZ3 |
| A3 (`conflicts` cap, one-project view, no leak) | SZ2, SZ5, OUT4 |
| A11 (only new refs block; 10 per node; none on user nodes; no symbol on a folder) | CR1, CR5, GR6, ST7 |
| A14 (ids, self and duplicate links, root rules, tombstone and bench rules) | LK |
| A16 (every linking project; the parent named) | CK7, SZ5, SZ6 |
| A17 (policy helper; values over the whole file) | CR2, SE3 |
| A18 (scalar values; named characters) | SZ, TX1 |
| P-S2 (`git grep` flags) | GR4 |
| P-S6 (fill from HEAD; view-open read) | GR8, ST7 |
| P-S8 (git missing or too old: no call) | GR3 |
| P-S16 (the hook's inputs; results before the lock; "unchecked") | CK5, CR6, GR10 |
| P-S24 (values per write, none at start) | SE3, SE6 |
| P-K2 (no ownership refusal; timing rule) | GR6, ST8 |
| P-K3 (one batch, tips once, symbols per open node, cache) | ST2, ST4, ST5, ST9 |
