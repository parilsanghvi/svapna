# Spec M1: the memory repo and the shared git runner

**Status:** planner draft, 18 Dec 2026. Not yet reviewed. Base: main 9d36957 plus the V2.4 docs on branch `claude/project-thread-axxeo8-v24dd`. Every rule here comes from a decision already made: batch 1 of the deep dive, the settled R, A and P-S items, and the package plan. Where a batch 2 answer shapes M1, the deep dive's recommendation is written as the provisional default and marked "(pending Paril, Qn)". New design choices are under "For Paril" (`M1-P1` to `M1-P4`) with options and a recommendation. Their provisional defaults are written in the rules and marked "(pending Paril, M1-Pn)". Plain "Qn" means the deep dive's questions.

**Package:** M1 of V2.4 (issue #140), in the [package plan](../plans/v2.4-packages.md). **Decided design:** [memory.md](../deep-dives/memory.md) sections 1, 2, 3, 10, 14 and 15; Paril's batch 1 (Q1 to Q7, Q20, Q24, Q26, P-R1, 18 Dec). **Settled items built on:** R1, R3, R10 to R14, R22; A2, A4, A6 to A10, A14, A15, A18; P-S1, P-S3 to P-S5, P-S8, P-S12, P-S14, P-S16, P-S19 to P-S21, P-S24, P-S25 (on Paril's veto list). **Builds on:** P1.2 (layout D, ids D4, whole files R5 and R3-2, lock retries R6, the clock), P2.2 (git rules G1, G3 to G5, G8), P2.1 R5 (svapna home), P2.4 C1 (the pipe caller check), A1 O3 (a hard stop in Auto).

## What this package delivers

A local git repo, `memory.git`, in svapna home, that only svapna writes. It holds the memory graph as one Markdown file per node with a TOML header, one folder per project plus a `user/` folder. Every write is one commit, built in memory, checked, then stored, and swapped in with a compare-and-swap of one ref, so a reader never sees half a write and a crash leaves nothing to repair but stray objects. svapna records the commit it last wrote in a state file. When the ref has moved without svapna, memory is held: readers keep the last commit svapna trusted, and the user acknowledges or reverts. Git can't run code through the repo, and a repo svapna can't use puts memory in a plain "unavailable" state instead of crashing. The harness git runner moves to a shared place first and gains the two guarded modes M1 and M2 need.

M1 has no caller in shipped code. M2 supplies the check, M3 reads for the wake, and M4 calls the writes and wires start-up.

**PRs** (plan, M1): PR1 is G (the runner move and its modes). PR2 is L, F, T and E (layout, format, tombstones, reads). PR3 is W, S, K and C (writes, state, repair, commits). PR4 is O and H (outside changes, housekeeping). PR2 to PR4 stack on PR1. PR1 needs M0-K K2's report; PR2 and PR3 need M0-K K1's.

## The git runner (G), PR1

- **G1 Move.** The harness git runner in `crates/agent/src/workspace/git.rs` moves to `crates/store/src/git/run.rs`. That home is the reviewer's starting position (P-S4); the final place is settled with Fable, and a new crate would go to Paril. The old module keeps `pub(crate) use` re-exports of every item it had, so no call site, V2.3 spec or open branch changes; that includes O6's call sites in `workspace/bring.rs` and `apply.rs`. The runner's `CancelToken` dependency becomes a small `Cancel` trait in `svapna-store`, which the agent's `CancelToken` implements. Behaviour of every existing call is unchanged: its existing tests pass unmodified.
- **G2 Modes.** The runner takes a mode. `Clone` is today's behaviour (P2.2 G1, G3 to G5), unchanged. `Memory` (G4, G5) is for `memory.git`. `Checkout` (G6) is for reads of a user's checkout. The project-identity probe in `crates/store/src/git.rs` is not touched; moving it to `Checkout` is issue #187's work (P-S12).
- **G3 Common rules,** in every mode: P2.2 G1's process rules (git's absolute path, fixed arguments, no shell, stdin closed, inherited `GIT_*` cleared, the whole tree killed at its timeout), plus `GIT_TERMINAL_PROMPT=0`, `GIT_OPTIONAL_LOCKS=0` and `GIT_NO_REPLACE_OBJECTS=1`.
- **G4 Memory mode.** No system or global config (`GIT_CONFIG_NOSYSTEM=1`, `GIT_CONFIG_GLOBAL` set to the NUL device). `GIT_NO_LAZY_FETCH=1`. `--git-dir` is `memory.git`'s absolute path and there is no work tree. The working folder is `memory-tmp\`. Every call carries `-c core.hooksPath=<H>`, where `<H>` is the NUL device if M0-K K2 shows git accepts it, else `workspaces\no-hooks\` (A2). It also carries `-c core.fsmonitor=false -c gc.auto=0 -c maintenance.auto=false -c core.symlinks=false -c core.commitGraph=false -c core.alternateRefsCommand= -c protocol.allow=never -c core.fsync=committed,reference` (R10). Author and committer come from `GIT_AUTHOR_NAME=svapna`, `GIT_AUTHOR_EMAIL=svapna@localhost.invalid` and the same for the committer (A18), and their dates come from the injected clock, so tests are deterministic. Timeouts: reads 10 seconds, writes 120 seconds, `gc` 10 minutes.
- **G5 Memory guards.** Before every Memory-mode call, svapna checks these, in this order. A failure makes no call and puts memory in `unavailable` with reason `guardFailed` and the failing check named (S3):
  1. `memory.git`, `memory-tmp\` and `memory.state.json` are not reparse points (A2).
  2. `<H>`, when it is the folder, exists, is empty and is not a reparse point (A2).
  3. Inside `memory.git` (P2.2 G4's whole list, P-S1): nothing is a reparse point; no file has a link count above 1; none of `commondir`, `objects/info/alternates`, `objects/info/http-alternates`, `info/grafts`, `shallow` or `config.worktree` exists; `hooks/` is absent or empty; `refs/replace/` is absent or empty.
  4. `HEAD` is exactly `ref: refs/heads/live` followed by LF.
  5. `config` equals L4's bytes. If it differs, svapna deletes it as a file, never through a link, and writes L4's bytes, under the memory lock (W3). This is compare first, then rewrite (A8, replacing R1's "rewrite before every call"). The rewrite is recorded in diagnostics (D2).
- **G6 Checkout mode** (A1, P-S2, P-S12). No system or global config (as G4), `GIT_NO_LAZY_FETCH=1`, `GIT_LITERAL_PATHSPECS=1`, `--no-pager`, `--git-dir` given explicitly. Every call carries `-c core.fsmonitor=false -c core.pager=cat -c core.hooksPath=<H> -c protocol.allow=never -c protocol.file.allow=never -c submodule.recurse=false -c core.alternateRefsCommand=`. `git grep` also takes `--no-recurse-submodules` and `--no-textconv`. Only reads are made in this mode: `cat-file`, `grep`, `rev-parse`, `symbolic-ref`, `for-each-ref`. Each one is listed in the M2 spec with its exact arguments. A repo whose ownership git refuses, because the user's `safe.directory` lives in global config, which is not read, gives a typed `refused` result. M2 shows that as "unchecked" (P-S1).
- **G7 Version** (P-S8; P2.2 G8). Memory and Checkout modes need git 2.45.2 or later, read from `git --version` as P2.2 G8 reads it, once at daemon start. Git missing gives memory `unavailable` with reason `gitMissing`; an older git gives `gitTooOld`. In either case no Memory-mode or Checkout-mode call is made.
- **G8 Errors.** Each call returns a typed `GitError`: `notFound` (git missing), `tooOld`, `timedOut`, `cancelled`, `exit { code, stderrHead }` (stderr cut to its first 2,000 bytes, never logged with object contents), `guard { check }`, `refused` (G6's ownership case) and `io`.

## Layout (L), PR2

- **L1 Paths in svapna home.** `memory.git\` (a bare repo), `memory.state.json` (S1) and `memory-tmp\` (temporary index files). They are built by `svapna-store`'s layout functions (`memory_repo_dir`, `memory_state_path`, `memory_tmp_dir`), with no input from a node.
- **L2 Paths in the tree.** Only these paths may exist in a commit on `live` (A14). `<pid>` is a lowercase-UUID project id (P1.2 D4) and `<id>` is an F3 id.
  - `user/root.md`, `user/nodes/<id>.md`, `user/bench/<id>.md`, `user/tombstones/<id>.toml`
  - `projects/<pid>/root.md`, `projects/<pid>/nodes/<id>.md`, `projects/<pid>/bench/<id>.md`, `projects/<pid>/tombstones/<id>.toml`

  Every entry is a regular blob with mode `100644`. Symlinks, executables, submodules and empty trees are refused (`invalidPath`). Path components are compared byte for byte, so `Nodes/` is not `nodes/`.
- **L3 Refs.** `refs/heads/live` is the only branch the wake reads. `refs/svapna/kept/<n>` holds old tips that must stay reachable (O4, O5); `<n>` is a decimal integer from 1 with no leading zeros. `refs/svapna/staging/<run>` is reserved for V2.5 and never written by M1. Every git argument names a ref in full; `live` alone is never passed (P-S19).
- **L4 Repo config.** svapna owns `memory.git\config`. Its exact bytes, LF line endings, are:

  ```
  [core]
  	repositoryformatversion = 1
  	bare = true
  	filemode = false
  	symlinks = false
  	ignorecase = true
  	logallrefupdates = false
  	fsmonitor = false
  	hooksPath = <H>
  [extensions]
  	objectformat = sha256
  [gc]
  	auto = 0
  [maintenance]
  	auto = false
  ```

  `<H>` is G4's path, written with forward slashes. The `repositoryformatversion` and `[extensions]` lines follow M1-P2's provisional default, SHA-256 (pending Paril, M1-P2). Under SHA-1 the version is `0` and there is no `[extensions]` section.
- **L5 Creation.** svapna runs `git init --bare --template=<empty folder> --object-format=sha256 memory.git` (pending Paril, M1-P2), so no sample hooks are written. It then writes L4's config and G5's `HEAD`.
- **L6 Not in the user's repo.** Nothing is written into any checkout or clone (P1.2 N1).

## Node format (F), PR2

- **F1 File.** UTF-8 with no BOM and LF only, with no CR anywhere. The bytes are `+++` LF, then the header lines (F4), then `+++` LF, then the body (F7). A file of more than 16 KiB is refused (`tooLarge`).
- **F2 Canonical form.** A node file is accepted only if serialising its parsed values with F4 to F7 gives back exactly its bytes. Anything else is refused as `notCanonical`, with the first differing byte offset. svapna writes only canonical files, so a hand-edited or foreign file fails at acknowledge (O3) and the user can revert (proposed default, A18's pinned formats; the reviewer may settle).
- **F3 Ids** (A18; N9's stable ids). Eight characters of lowercase Crockford base32: the alphabet `0123456789abcdefghjkmnpqrstvwxyz`, with no `i`, `l`, `o` or `u`. They are made from `getrandom`, 40 bits per id. An id is unique across every `nodes/`, `bench/` and `tombstones/` folder of the repo; on a clash svapna draws again. An id is never reused, even after deletion, because its tombstone keeps it. The file name is `<id>.md`, or `<id>.toml` for a tombstone. `root` is the fixed id of each scope's `root.md` and is exempt from uniqueness (A14).
- **F4 Header lines.** One `key = value` per line, keys in this order, an absent optional key left out, no blank lines, no comments. Key names are camelCase, matching svapna's other TOML files (proposed default; the deep dive's example uses snake_case; the reviewer may settle):

  | Key | Type | Required | Values |
  |---|---|---|---|
  | `v` | integer | yes | `1` (R12: a larger value is `newerFormat`, S3) |
  | `id` | string | yes | F3 |
  | `title` | string | yes | — |
  | `kind` | string | yes | `index`, `userPreference`, `projectConvention`, `projectPointer` (Q5 (d)) |
  | `scope` | string | yes | `user`, `project` |
  | `summary` | string | yes | — |
  | `openWhen` | string | yes | — |
  | `links` | array of inline tables | yes, may be `[]` | `{ to = "<id>", rel = "open" }` or `rel = "conflicts"` (Q7) |
  | `codeRefs` | array of inline tables | yes, may be `[]` | F6 |
  | `pinned` | boolean | yes | default `false` (A18) |
  | `protected` | boolean | yes | default `false`; set as A15 says (W7) |
  | `immune` | boolean | yes | default `false`; V2.4 never sets it (pending Paril, Q11: the reviewer's (d)) |
  | `author` | string | yes | `user`, `dream` |
  | `model` | string | when `author = "dream"` | — |
  | `dreamLogic` | string | when `author = "dream"` | — |
  | `created` | string | yes | RFC 3339 UTC, whole seconds, `Z` |
  | `updated` | string | yes | as `created` |

  After the keys come the `[[evidence]]` tables (F5), zero or more. A dream node needs at least one; that rule is M2's, and V2.4 writes no dream node (Q1).
- **F5 Evidence** (Q6, A18). Each table is the line `[[evidence]]` followed by these keys in order: `date` (`YYYY-MM-DD`), `hash` (64 lowercase hex: the SHA-256 of the evidence text, proposed default), `source`, `project` (a project id, Q6) and `snippet`. `source` is a closed list (pending Paril, M1-P1): `userTyped`, `userPasted`, `repo`, `toolOutput`. A user node's evidence is optional.
- **F6 Code refs** (pending Paril, Q10 and Q11; provisional per P-S5). Each is an inline table, with keys in this order: `path` (repo-relative, `/` separated), `symbol` (optional), `branch` (optional: absent for a ref made on a detached HEAD, pending Paril, Q11) and `commit` (a full lowercase hex object id of the project repo's format). M1 checks only the type and the order. The path rules, the count cap and "none on user nodes" (A11), the hex length, the ref-name rules (R4) and existence belong to M2.
- **F7 Values.**
  - Strings are TOML basic strings on one line (A18). `"` is written `\"`, `\` is written `\\`, and every other Unicode Cc character is written `\uXXXX` with uppercase hex. Everything else is literal UTF-8.
  - Booleans are `true` or `false`; integers are decimal.
  - Arrays are written `[a, b]` with `, ` between items, and `[]` when empty.
  - Inline tables are written `{ k = v, k = v }` with their keys in the order given.
  - Timestamps are strings, not TOML datetimes.
- **F8 Body.** The Markdown after the second `+++` line. It may be empty. Otherwise it ends with exactly one LF, has no CR, and does not start with a line `+++`. The writer refuses a body that breaks these rules (`notCanonical`); M4 normalises what the app sends.
- **F9 Parse boundary.** M1 parses: F1 to F8, types, closed values, required keys and the canonical form. M2 checks the rest: caps, the text rule, links, scope, ids against the tree, code refs and secrets. Caps are counted in scalar values (A18).
- **F10 Roots.** `root.md` has `id = "root"` and `kind = "index"`. `protected` is always `false` on it (A15). Its `links` are the root profile's entries in order. Its body is empty.

## Tombstones (T), PR2

- **T1 File.** `<scope>/tombstones/<id>.toml`, canonical as F2. The keys, in order:
  - `v = 1`
  - `id`
  - `title`
  - `digest`: the SHA-256, lowercase hex, of the node's `summary`, then LF, then its body.
  - `evidence`: an array of the node's evidence `hash` values, possibly `[]`.
  - `deleted`: RFC 3339 UTC.
  - `reason`: an array from a closed list. V2.4 has only `userDeleted` (A18). V2.5 extends it with a format bump.
- **T2 Written** in the same change set as the node's deletion (W2). **Removed** in the same change set as its restore (deep dive section 9).
- **T3** A tombstone is never read by the wake (M3) and never linked to (A14).

## Reads (E), PR2

- **E1 Reader.** One long-lived `git cat-file --batch` in Memory mode per daemon, for reads at a commit by object id (deep dive section 14). If M0-K K1 shows it resolves `refs/heads/live` by name and sees a moved ref, ref reads also go through it, so a task open starts no git process (P-S3). If not, a ref read is one `git rev-parse --verify --end-of-options refs/heads/live^{commit}` call.
- **E2 Re-hash** (P-S3). Each object read is hashed by svapna (`<type> <size>` NUL then the content, with the repo's hash function) and compared with the id asked for. A mismatch puts memory in `unavailable` with reason `corruptObject`. `sha2` is already in the workspace, so this adds no crate under SHA-256 (M1-P2). SHA-1 would need a new crate, which is Paril's call.
- **E3 Lifecycle** (A9). The reader stops before `gc` (H1) and when memory becomes `unavailable`. It is restarted when it dies. A third death within 60 seconds, or a death while reading a corrupt object, puts memory in `unavailable` with reason `readerFailed` (proposed default).
- **E4 Trees.** Reading a commit's tree walks it through the reader. A path outside L2 is reported, not followed. Results are typed: `Tree { files: path → blob id, size }`. Blobs are fetched on demand.
- **E5 Caps on an unchecked commit** (P-S1). Before reading any blob of a commit svapna did not write (O1), sizes are read first through `cat-file --batch-check`. Reading stops at whichever comes first:
  - 100,000 tree entries;
  - a tree depth over 4;
  - a blob over 64 KiB on a node or tombstone path;
  - 64 MiB read in all.

  A stop is typed `tooLarge { what }`. That commit can then be shown only in outline and can never be acknowledged (O3), so the user can revert it (proposed defaults).
- **E6 History** (deep dive section 8). `history(path, max)` lists the commits on `live` that touched a path, newest first, at most `max` (capped at 200), each with its id, time and trailers (C). It is one `git rev-list --max-count=<max> refs/heads/live -- <path>` call plus reads through E1.
- **E7 No working tree.** Nothing is checked out. Every read is at a commit.

## State and repo states (S), PR3

- **S1 State file.** `memory.state.json`, a whole file (P1.2 R5, R3-2). svapna writes these exact bytes, with keys in this order, no spaces and a final LF:

  `{"v":1,"last":"<hex>","pending":null,"at":"<RFC 3339 UTC>"}`

  While a write is in flight, `pending` is `{"commit":"<hex>","base":"<hex>"}` (deep dive section 15). `last` is the commit svapna last wrote or the user acknowledged.
- **S2 Usable state file.** It is read with a 64 KiB bounded read. It counts as nothing recorded if it is missing, oversized, not JSON, has `v` other than exactly 1, has `last` that is not a full lowercase hex id of the repo's format, or has a `pending` that is neither `null` nor two such ids. Unknown keys are ignored. Tampering with it while the daemon is stopped is P-R1's accepted risk.
- **S3 Repo states.**
  - `ok`: `live` equals `last`.
  - `held { live, last }`: `live` differs from `last`, or the state file counts as nothing recorded while the repo exists (Q20).
  - `unavailable { reason }`: `reason` is one of `gitMissing`, `gitTooOld` (G7), `guardFailed { check }` (G5), `repoMissing` (no repo but a usable state file, A10), `newerFormat { path }` (R12), `corruptObject` (E2), `readerFailed` (E3), `startCheckFailed { problems }` (K8) or `ioFailed`.

  `unavailable` wins over `held`. The state is held in memory and exposed with a change listener (I2).
- **S4 While held.** Every read for the wake and the Memory View uses `last` (A5; P-S18). Writes are refused (W4). Acknowledge and revert are the only changes allowed (O3, O4).
- **S5 While unavailable.** No Memory-mode call is made except K's start-up retry. Every read returns `unavailable`, and so does every write.
- **S6 State file failure** (R11). If the state file can't be written, the state held in memory still moves, and one diagnostics line says so. After a restart the repo shows as `held`, which fails safe.
- **S7 Leaving unavailable.** Only a daemon restart re-runs K. The Memory View action is M1-P4.

## Writes (W), PR3

- **W1 Change set** (P-S20). One write is a list of changes, applied together as one commit. Each change is either `Put { path, bytes }` or `Remove { path }`, with a path from L2. A set holds 1 to 1,000 changes and touches each path at most once. An empty set is refused (`emptyChange`), and so is one with a repeated path (`invalidChange`).
  - A create is the node's `Put` plus its parent's `Put`, and the first `root.md` of a scope on top of the empty first commit (K4).
  - A delete is the node's `Remove`, the `Put` of each parent with the link removed (A16), and the tombstone's `Put`.
  - A restore is the node's `Put`, a parent's `Put` and the tombstone's `Remove`.
  - A relink, and Q9's grouping action if Paril takes it (pending Paril, Q9 add-on), is a set of `Put`s.

  Building a set is M4's job; M1 checks only paths, the parse (F9) and the hook (W5).
- **W2 Entry.** `write(changes, base, inputs, actor, action) -> Commit`. `base` is the commit the caller's view came from (R20). `inputs` is W5's. `actor` and `action` go into the commit's trailers (C2).
- **W3 Lock** (P-S14). One memory write lock per daemon, owned by `svapna-memory`. Writes, acknowledge, revert, `gc` and G5's config rewrite run under it. No Checkout-mode call runs while it is held (P-S16). Callers gather code-ref results before calling (W5).
- **W4 Order.** Under the lock:
  1. G5's guards.
  2. Refuse with `held` or `unavailable` if the state is not `ok` (A5).
  3. Read `live`. If it differs from `last`, move to `held` and refuse with `held` (R9's rule, met at write).
  4. If `base` differs from `live`, refuse with `staleBase { live }` (R20).
  5. Build the candidate tree in memory: `base`'s tree with the changes applied.
  6. Parse every changed file (F9). A failure refuses the write with `notCanonical`, `invalidPath` or `tooLarge` and the path.
  7. Run the check hook (W5) on the candidate and base trees. Problems refuse the write with `checkFailed { problems }`, and nothing has been stored yet (R3).
  8. Store the blobs (`git hash-object -w --stdin`, one call per blob or one batch call), build the tree with a new temporary index in `memory-tmp\` (created with create-new, never opened if present, A2; `read-tree`, `update-index --cacheinfo`, `write-tree`), and run `commit-tree` with C's message and `base` as the only parent.
  9. Write `pending = { commit, base }` to the state file (S1).
  10. `git update-ref --no-deref refs/heads/live <commit> <base>`.
  11. Write `last = commit, pending = null`, delete the temporary index, and release the lock.

  A failure in steps 8 to 10 clears `pending` (A7) and returns a typed `GitError`. The objects already stored are unreachable and are removed by `gc` (H1).
- **W5 Check hook** (P-S16). `CheckHook::check(candidate: &Tree, base: &Tree, values: &RedactionValues, refs: Option<&RefResults>) -> Vec<Problem>`. `values` is built by the caller at each write from current values, never once at start (P-S24). `refs` holds results the caller gathered before taking the lock, never a live resolver; M1 makes no Checkout-mode call. M2 supplies the real hook; M1's tests use a stub. Before M2 merges, no shipped code calls `write`.
- **W6 Process count.** A write starts at most 6 git processes (proposed target, measured in M0-K K1). Reads start none beyond E1's reader.
- **W7 `protected`** (A15). M1 does not set it. M4 sets `protected = true` in the bytes it sends for a node whose title, summary, hint, body or code refs the user created, restored or edited. It never sets it on `root.md`, on a parent whose links changed because a child was added or removed, or for a pin. M2 refuses `protected = true` on `root.md`.
- **W8 Commit identity and time** (A18): G4's fixed identity and the injected clock. The commit date is also the `updated` the caller is expected to use. M1 doesn't rewrite node bytes.

## Start-up and repair (K), PR3

Run once at daemon start, in this order, before any other memory call. M4 PR1 wires it (P-S7).

- **K1 Git.** G7. A failure gives `unavailable` and stops K.
- **K2 Outside paths.** G5 checks 1 and 2. Then `memory-tmp\` is emptied, its files deleted as files, never through links.
- **K3 Which start.** No repo and no state file: a first start (K4). No repo but a usable state file: `unavailable { repoMissing }` (A10). A repo exists: go on to K5.
- **K4 First start** (A10). L5, then a commit of the empty tree with C's message, actor `svapna` and action `init`, then `update-ref --no-deref refs/heads/live <commit> <zero id>`, then the state file with `last` set to that commit.
- **K5 Inside the repo.** G5 checks 3 to 5.
- **K6 Stale locks** (A7, P-S3, P-S19). Once K5 has passed, `refs/heads/live.lock`, `packed-refs.lock` and `gc.pid` are deleted if present. The daemon has just started, so no svapna git process can be holding them.
- **K7 Pending repair** (A7). With a usable state file that has a `pending` entry:
  - `live` equals `pending.commit`: write `last = pending.commit, pending = null`.
  - `live` equals `pending.base`: check that `pending.commit` exists, is whole (its tree reads through E with E2's re-hash) and passes the check hook (no refs, no values). If it does, redo W4 steps 10 and 11. If not, clear `pending`.
  - Otherwise: clear `pending`, and the state is `held`.
- **K8 State and start check.** Without a `pending` entry, `live == last` is `ok` and anything else is `held`. Every node and tombstone in the trusted commit is then parsed (F9; a newer `v` gives `newerFormat`, R12) and run through the check hook with no refs and no values (A17, P-S24). The trusted commit is `live` when `ok` and `last` when `held`. A failure gives `unavailable { startCheckFailed }` (A10). While held, the outside commit is not checked at start; O3 checks it.
- **K9 Reader.** E1 starts once the state is `ok` or `held`.

## Outside changes (O), PR4

- **O1 Detection** (Q20, R9). `check_live()` reads `live` (E1) and compares it with `last`. A mismatch moves the state to `held` and fires the listener. It runs at start (K8), at every write (W4 step 3), and when called by M3 at task open (R9) or by M4. Commits svapna did not write are "unchecked" for E5.
- **O2 Diff for the card.** The acknowledge card's diff is M4's (P-S6), built from M1's reads: `read_tree` of `last` and of `live` (E4) under E5's caps, which give the added, removed and changed paths and their blobs, or an outline when capped. M1 adds no diff call.
- **O3 Acknowledge** (A4, A6, Q20). `acknowledge(shown, inputs)`, under the lock.
  1. Refused with `notHeld` when the state is not `held`.
  2. Refused with `staleAcknowledge { live }` unless `shown` equals `live`.
  3. The `live` tree is read under E5's caps. Any cap gives `tooLarge`, and memory stays held.
  4. Every file is parsed and the check hook runs with the caller's `values` and no refs, base tree `last`. Problems give `checkFailed { problems }`, and memory stays held (Q20).
  5. If `live` is not a descendant of `last`, `last` is kept as `refs/svapna/kept/<n>` (R13).
  6. A commit is written whose tree is `live`'s tree and whose only parent is `live`, with C's message: actor `user`, action `acknowledge`, plus `Svapna-Acknowledged: <live>` and `Svapna-Outside-From: <last>`. Then `update-ref` from `live` to that commit, and the state file `last` set to it.
- **O4 Revert** (Q20). `revert(shown)`, under the lock.
  1. Refused with `notHeld` unless the state is `held`.
  2. Refused with `staleAcknowledge` unless `shown` equals `live`.
  3. `live` is kept as `refs/svapna/kept/<n>`.
  4. `update-ref --no-deref refs/heads/live <last> <live>`. No commit is written and the state file doesn't change.

  The state returns to `ok`.
- **O5 Kept refs.** `<n>` is one more than the largest in use. Kept refs are never deleted by M1 (pending Paril, M1-P3), so every commit a task record names (N9) stays reachable for Restore and V2.5.
- **O6 Trust for V2.5** (A6). The commits in the range `Svapna-Outside-From..Svapna-Acknowledged` of an acknowledge commit were not written by svapna. V2.5 ignores the trailers inside that range, which may be forged. M1 only writes the two trailers that mark it.

## Commit messages (C), PR3

- **C1 Message.** The exact bytes are the subject `svapna memory: <action>`, LF, a blank line, then the trailer lines, each ending in LF. No node text ever goes in a message, because a title or body could hold what the checker refuses.
- **C2 Trailers** (A18), in this order:
  - `Svapna-Actor: <user|dream|svapna>`
  - `Svapna-Action: <init|create|edit|delete|restore|pin|relink|acknowledge>`
  - `Svapna-Project: <pid|user>`: one line per scope the change touches, sorted.
  - `Svapna-Node: <id>`: one line per node whose file the change puts or removes, sorted.
  - `Svapna-Restore: <id>`: per restored node (deep dive section 9).
  - `Svapna-Acknowledged: <commit>` and `Svapna-Outside-From: <commit>`: on an acknowledge (O3).

  `<action>` in the subject is the same word as in `Svapna-Action`.
- **C3 Format bump.** A new trailer key or action word is a format change: it is listed in the PR and in the M1 tests' golden messages.

## Housekeeping (H), PR4

- **H1 `gc`** (P-S19). `gc()` runs under the lock, only when there is no `pending` entry, with E1's reader stopped. It runs `git gc --prune=2.weeks.ago` in Memory mode, and then the reader restarts. M4 PR1 schedules it at most once a day while no task is open (P-S14). Kept refs (O5) and `live` keep every svapna and acknowledged commit reachable.
- **H2** `gc` never runs while memory is `held` or `unavailable`.

## Policy (Y), PR3

- **Y1 Already covered.** All three L1 paths are under svapna home. P2.1 R5 denies agent reads of them and makes agent writes always ask, and A1 O3 makes those writes a hard stop in Auto. No verdict-engine code changes, and A1's golden verdict files stay byte-identical.
- **Y2 Tests** (P-S25), in `crates/policy`:
  - `read_file` of `memory.git\HEAD`, of a node path under `memory.git`, of `memory.state.json` and of a file in `memory-tmp\` is denied.
  - `write_file` and `edit_file` to those paths ask with no Always allow offer, in Ask and Accept edits, and are hard stops in Auto.
  - Shell `git -C ~/.svapna/memory.git commit ...`, `echo x > ~/.svapna/memory.state.json` and `rm -rf ~/.svapna/memory-tmp` ask in every mode and are hard stops in Auto.

## Interfaces (I)

For M2, M3 and M4. `svapna-memory` depends on `svapna-store`, `svapna-policy` and the runner, never on `svapna-agent` (Q26, A17).

- **I1 Open.** `MemoryRepo::open(home, git, clock, hook) -> MemoryRepo` runs K. It never fails: problems become `unavailable`.
- **I2 Status.** `status() -> MemoryStatus { state, reason, live, last }`, and `on_change(listener)`, which fires once per state change with the new status.
- **I3 Reads.** `trusted_commit()` (`live` when `ok`, `last` when `held`); `read_tree(commit)`; `read_node(commit, scope, id) -> NodeFile`; `read_tombstones(commit, scope)`; `check_live()` (O1); `history(path, max)` (E6).
- **I4 Writes.** `write` (W2), `acknowledge` (O3), `revert` (O4), `gc` (H1).
- **I5 Types.** `NodeFile`, `Tombstone`, `Kind`, `Scope`, `Author`, `Link`, `CodeRef`, `Evidence`, `Source` and `MemoryPath`, each parsing and serialising per F and T. `Change`, `ChangeSet`, `RedactionValues`, `RefResults`, `Problem`. Wire types are M4's.
- **I6 Hook.** The `CheckHook` trait (W5) and a `StubHook` for tests.
- **I7 Runner.** `GitMode::{Clone, Memory, Checkout}` (G2), used by M2's resolver and by #187's fix.

## Errors

`MemoryError`, returned by I3 and I4:

- `held { live, last }`, `unavailable { reason }`, `notHeld`
- `staleBase { live }`, `staleAcknowledge { live }`
- `emptyChange`, `invalidChange { detail }`, `invalidPath { path }`
- `notCanonical { path, offset }`, `newerFormat { path }`, `tooLarge { what }`
- `checkFailed { problems }`, `notFound { path }`
- `git(GitError)`, `io { path }`

The mapping to protocol error codes is M4's.

## Records (D)

- **D1** M1 writes no chat or task record. The pinned commit and exposure records are M3's.
- **D2** Diagnostics (P1.1 L5) get one line for each write, acknowledge, revert, state change, config rewrite (G5), `gc` and repair outcome. Each line gives the action, the commit ids, the state and the reason. A line never holds node, tombstone, diff or stderr content beyond G8's head of git's own messages.

## Not in M1

- The checks themselves: caps, the text rule, links, scope, secrets, code refs (M2).
- The code-ref resolver and staleness (M2). Only the Checkout mode is here.
- The root slot, the memory tools, task pinning, exposure records (M3).
- The protocol, start-up wiring, `gc` scheduling, building change sets from app actions, setting `protected`, the acknowledge card and its diff (M4, M5; P-S6).
- Purging history (Q22 (b), pending), whole-commit restore (Q23 (b), pending). Either would add an operation to M1. Neither changes what M1 builds now (P-S21).
- Dream staging, the ledger, benches' movers, scope narrowing (V2.5; R22 expects a format bump).
- Moving the project-identity probe to Checkout mode (#187).

## Must nots

- **N1** No git call on `memory.git` runs without G5's guards, and no call on a checkout runs outside G6.
- **N2** No object is stored before the check hook passes (R3).
- **N3** `live` never moves except by `update-ref` with the expected old value, under the lock.
- **N4** No reader sees a commit svapna did not write or the user did not acknowledge, except through E5's capped reads.
- **N5** Nothing is ever checked out, and nothing is written into a user's repo or clone.
- **N6** No commit message or diagnostics line holds node text.
- **N7** No kept ref is deleted (pending Paril, M1-P3).
- **N8** A broken repo never crashes the daemon: every failure is a typed error or `unavailable`.

## Acceptance checks

All in temporary svapna homes and fixture repos; no model calls.

- **M1-A1 Runner move.** Every existing test of the agent's git calls passes unmodified through the re-export. `Clone` mode's arguments and environment are byte-identical to today's.
- **M1-A2 Guards.** Each G5 case is planted in turn and detected before any call, giving `unavailable { guardFailed }` with the check named. The cases are: `memory.git`, `memory-tmp\` and `memory.state.json` each as a junction; the no-hooks folder filled and as a junction; every P2.2 G4 item; a non-empty `hooks/` and `refs/replace/`; a symbolic `HEAD` to another ref; a changed `config`, which is rewritten, not refused. A planted `reference-transaction` hook never runs during a write. The M0-K K2 fixtures are reused, with the guard-off control showing the marker.
- **M1-A3 Checkout mode.** Against M0-K K2's case (4) checkout, every Checkout-mode call form runs nothing planted. A checkout git refuses for ownership gives `refused`.
- **M1-A4 Version.** Git missing gives `gitMissing`; a fake `git --version` of 2.45.1 gives `gitTooOld`; neither makes another call.
- **M1-A5 Format.** Golden bytes for a node with every key, for one with only required keys, for a tombstone and for a root. Round trip is identity. Each of these is refused with the right error: a BOM, a CR, a missing required key, an unknown key, keys out of order, a blank line, a TOML datetime, a multi-line string, a literal Cc character, a `kind` outside Q5 (d), `v = 2` (`newerFormat`), an id with `i`, `l`, `o` or `u`, a body starting `+++`, a body without its final LF, and a file of 16 KiB plus one byte.
- **M1-A6 Paths.** Each L2 form is accepted. These are refused: `user/nodes/x.txt`, `projects/<non-uuid>/root.md`, `Projects/...`, `user/nodes/<id>.md/` as a tree, a symlink entry, an executable entry and a submodule entry.
- **M1-A7 Writes.** A create with its parent, a delete with its inbound links and tombstone, a restore with its parent and tombstone removal, and a relink are each one commit with C's exact message. Each of these refuses and stores nothing: an empty set, a repeated path, a stale base (`staleBase`), a held or unavailable state, and a hook problem. A hook refusal leaves no new object in the repo (counted before and after). Two writes at once are serialised.
- **M1-A8 Crash cuts.** The process is killed after each W4 step from 8 to 11. On restart, K7 gives `last` unchanged with stray objects, or `pending` finished, or the ref update redone. A simulated lost ref update (`live` at the base, `pending` recorded) is redone, not held (R10). A `pending` commit that fails the hook is cleared and not applied.
- **M1-A9 Start-up.** First start makes the repo, the empty first commit and the state file. No repo plus a state file gives `repoMissing`. A damaged state file with a repo gives `held`. Stale `live.lock`, `packed-refs.lock` and `gc.pid` are removed, and a write then succeeds. A `live` equal to `last` that fails the start check gives `startCheckFailed`. A newer `v` in the trusted commit gives `newerFormat`.
- **M1-A10 Outside changes.** An outside commit on `live` is `held` at start, at write and at `check_live`. Reads use `last`. Writes are refused. `acknowledge` with another commit gives `staleAcknowledge`; an outside commit that fails the hook stays held after acknowledge, and `revert` then restores `last` and keeps the rejected commit under `refs/svapna/kept/1`. A passing acknowledge writes the acknowledge commit with both trailers. A non-fast-forward acknowledge keeps the old `last` under a kept ref. M0-K K2's hostile outside commit (a huge blob, 50,000 files, `..` paths, files outside L2) gives `tooLarge` or the outline within E5's caps, and nothing is written outside the repo.
- **M1-A11 Reads.** A replaced loose object (well-formed, other bytes) is caught by E2 and gives `corruptObject`. The reader killed once is restarted; killed three times in 60 seconds it gives `readerFailed`. `history` returns at most 200 entries.
- **M1-A12 Housekeeping.** `gc` beside 200 reads loses no read (the reader stopped and restarted). `gc` after a cut write leaves `fsck --strict` clean and every kept ref reachable. `gc` is refused while `pending`, held or unavailable.
- **M1-A13 Policy.** Y2's cases.

## Contradictions and gaps in the sources

- **R1 against A8.** R1 says the config is rewritten before every call; A8 says compare first and rewrite only on a mismatch. G5 follows A8, as the deep dive's status line says (an A item wins).
- **P-S16's "optional resolver".** P-S16 also says that no checkout git runs under the write lock and that write-time results are gathered first. W5 reads "resolver" as results gathered before the lock. M1 never calls a resolver.
- **Key case.** The deep dive's node example uses snake_case (`open_when`, `code_refs`, `dream_logic`). svapna's config and rules files use camelCase (O1 C2, P2.4 R2), and so does F4 (proposed default; the reviewer may settle).
- **Evidence hash length.** The deep dive's example has 12 hex characters, from the dream spike. F5 uses a full SHA-256 (proposed default).
- **Repo format version.** L4 depends on M1-P2. The deep dive is silent on the object format.
- **P2.2 G4** is written for a clone's `.git` with a work tree. G5 applies its list to a bare repo and adds `objects/info/http-alternates`, `hooks/`, `refs/replace/` and `HEAD`. Each addition only adds a stop.
- **"Empty first commit"** (A10) and "the first `root.md` on top of it" (P-S20): K4 makes the empty commit; a scope's `root.md` appears with the first create in that scope (W1). A scope with no `root.md` has no entries.
- **Deep dive section 15 durability** wrote `core.fsync=committed`; R10 corrected it to `committed,reference`, and G4 follows R10.
- **Revert writes no commit.** Q20 says revert "puts `live` back". O4 moves the ref only, so no new commit has to be trusted. The deep dive's section 10 action list doesn't include `revert`.

## For Paril

**M1-P1. The evidence `source` list.** A18 asks for a closed list. Q6 adds a project field to each evidence item. V2.4 writes no evidence (Q1), and V2.5 (N7) designs provenance.
- (a) Define the list now: `userTyped`, `userPasted`, `repo`, `toolOutput`. These are the harness tags §6 and N7 already name. V2.5 adds a value with a format bump. The checker can enforce Q6's rule from day one.
- (b) Reserve evidence: V2.4's format refuses any `[[evidence]]` table, and V2.5 brings evidence in its own format version. This decides less of V2.5's provenance, but Q6's checker rule has nothing to check in V2.4.
- **Recommendation: (a).** It matches Q6 as decided and the tags the architecture already fixed.

**M1-P2. The repo's object format.** E2's re-hash needs the repo's hash function, and the plan adds no third-party crate (P-S17).
- (a) SHA-256 (`--object-format=sha256`). `sha2` is already a workspace dependency, and collision-resistant ids suit a check whose whole point is catching replaced objects. Object ids in records are 64 hex characters. Supported in git 2.45; M0-K K1 confirms it on Git for Windows.
- (b) SHA-1, git's default, with git's collision detection. Every tool reads it and ids are 40 hex characters, but E2 needs a new SHA-1 crate, a new dependency for Paril.
- **Recommendation: (a).**

**M1-P3. How long kept refs live.** O4 and O5 keep every rejected outside commit and every old tip after a non-fast-forward acknowledge, forever. A rejected commit may be large or hostile, and it may hold text the user wants gone (compare Q22).
- (a) Keep them forever in V2.4. They are rare, task records (N9) and Restore stay sound, and V2.5 can add pruning.
- (b) Keep old tips forever, but delete a revert's rejected commit after 30 days. Less disk and junk kept; the rejected content was never trusted, so nothing names it.
- (c) Keep at most the last 10 kept refs. Bounded, but it can drop a commit a task record names.
- **Recommendation: (b).** Rejected outside commits were never in a task's view.

**M1-P4. Leaving the unavailable state.** S7: only a restart re-runs K. A missing repo, a corrupt object or a newer format then stays unavailable for good, and the decided design only says why.
- (a) A Memory View action, "Start memory fresh", with a confirmation. It moves the repo, state file and temporary folder aside to `memory.broken-<time>\` (never deleted) and runs K4. M1 gives the operation; M4 and M5 wire it.
- (b) No action in V2.4. The user deletes or repairs the folder by hand and restarts. Nothing new, but a user without git knowledge is stuck.
- (c) Start fresh automatically. No user step, but a downgrade (`newerFormat`) would silently set newer memory aside.
- **Recommendation: (a),** not offered for `gitMissing` and `gitTooOld`, which installing git fixes.

## Settled by the reviewer

No spec-level review yet. This spec carries these settled items, on Paril's veto list, by id:

| Item | Where |
|---|---|
| R1 (guards on every call; G4's whole list per P-S1) | G4, G5 |
| R3 (check before any object is stored) | W4, N2 |
| R10 (`core.fsync=committed,reference`; redo a lost ref update) | G4, K7 |
| R11 (state file failure fails safe) | S6 |
| R12 (newer format gives unavailable) | F4, S3, K8 |
| R13 (kept ref on a non-fast-forward acknowledge) | O3 |
| R14 (pinned commit; M3's) | I3 |
| R22 (scope narrowing needs a format bump) | Not in M1 |
| A2 (links, the no-hooks folder, create-new index files, NUL device) | G4, G5, W4 |
| A4 (acknowledge names the commit) | O3 |
| A6 (acknowledge writes svapna's commit; trust range) | O3, O6 |
| A7 (repair order) | K7, W4 |
| A8 (compare before rewrite, under the lock) | G5 |
| A9 (reader lifecycle) | E3, H1 |
| A10 (first start, repo missing, start check) | K3, K4, K8 |
| A14 (layout, ids, root rules) | L2, F3, F10 |
| A15 (`protected` means the text) | W7, F10 |
| A18 (pinned formats, identity, trailers) | F, T, C, G4 |
| P-S1 (K2 cases, capped unchecked reads, G4's whole list) | G5, E5, M1-A2, M1-A10 |
| P-S3 (re-hash on read; batch-process ref reads; stale lock removal) | E1, E2, K6 |
| P-S4 (runner moves first with a re-export) | G1 |
| P-S5 (`codeRefs` provisional; `v = 1` frozen at the first release that can write a node) | F6 |
| P-S8 (git missing or too old) | G7 |
| P-S12 (hardened checkout mode in M1 PR1) | G6 |
| P-S14 (the lock in `svapna-memory`; M4 schedules `gc`) | W3, H1 |
| P-S16 (the hook's inputs; no checkout git under the lock) | W3, W5 |
| P-S19 (`gc` rules; refs spelled in full) | H1, L3 |
| P-S20 (change-set writes) | W1 |
| P-S21 (Q22 and Q23 wording) | Not in M1 |
| P-S24 (redaction values per write; none at start) | W5, K8 |
| P-S25 (policy tests for the three paths) | Y2 |
