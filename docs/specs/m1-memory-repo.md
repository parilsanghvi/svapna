# Spec M1: the memory repo and the shared git runner

**Status:** Fable-reviewed, and Antigravity's review triaged by Fable, 18 Dec 2026 (`fable-m1.md`). Every SETTLED fix and accepted Antigravity part is applied below and listed under "Settled by the reviewer". M1-P1 to M1-P3 are settled by the reviewer. Paril decided M1-P4 (a) on 19 Dec, and it is written as rules B1 to B7 and S7. Fable confirmed those rules on 19 Dec, and the M1 items of his M2 and M3 review (`fable-m2m3.md`) are applied (MR1 to MR7), as are his rulings on the test agents' questions (`fable-m2m3-testq.md`; MR8 to MR11), and the M1 additions of his M4 and M5 review (`fable-m4m5.md`; MR12 to MR18) and his rulings on the test agent's questions about them (`fable-m4m5-testq.md`; MR19, MR20). Paril answered Q22 (a) and Q23 (a) on 19 Dec; neither adds anything here. The M0-K spike has reported (`E:\svapna-scratch\v24-k\REPORT.md`, git 2.45.2.windows.1), and Fable's "M0-K rulings" are applied below: the six placeholders are filled. The follow-up check on `gc.recentObjectsHook` has also reported (MK6), so nothing from the spike is open. Base: main 9d36957 plus the V2.4 docs on branch `claude/project-thread-axxeo8-v24dd`. Paril answered batch 2 on 19 Dec, accepting the recommendations (Fable's pick on Q11's immunity half), so the code-ref fields, `immune` and Q9's grouping action are decided. He has not reviewed this spec; those are answers to questions, not its approval. Plain "Qn" means the deep dive's questions.

**Package:** M1 of V2.4 (issue #140), in the [package plan](../plans/v2.4-packages.md). **Decided design:** [memory.md](../deep-dives/memory.md) sections 1, 2, 3, 10, 14 and 15; Paril's batch 1 (Q1 to Q7, Q20, Q24, Q26, P-R1, 18 Dec) and, from batch 2, Q9 with its add-on, Q10 and Q11 (19 Dec). **Settled items built on:** R1, R3, R4, R9, R10 to R14, R20, R22; A2, A4 to A11, A14 to A18; P-S1, P-S3 to P-S8, P-S12, P-S14, P-S16, P-S18 to P-S21, P-S24, P-S25 (on Paril's veto list). **Builds on:** P1.1 (one daemon per home), P1.2 (layout D, ids D4, whole files R5 and R3-2, lock retries R6, the clock), P2.2 (git rules G1, G3 to G5, G8), P2.1 R5 (svapna home), P2.3 (winsys kill-on-close jobs), P2.4 C1 (the pipe caller check), A1 O3 (a hard stop in Auto).

## What this package delivers

M1 adds `memory.git`, a local git repo in svapna home that only svapna writes. It holds the memory graph as one Markdown file per node, each with a TOML header, in one folder per project plus a `user/` folder.

Writes:
- Every write is one commit. svapna builds it in memory, checks it, stores it, reads it back, and swaps it in with a compare-and-swap of one ref.
- A reader never sees half a write.
- A crash leaves nothing to repair but stray objects and one recorded step to finish.

Outside changes:
- svapna records in a state file the commit it last wrote or the user acknowledged.
- When the ref moves without svapna, memory is held. Readers keep that commit, and the user acknowledges or reverts.
- A broken outside commit stays held, so the user can always revert it.

Safety:
- Git can't run code through the repo.
- A repo svapna can't trust puts memory in a plain "unavailable" state instead of crashing.
- From that state the user can check again, or start memory fresh. The damaged memory is moved to a folder and never deleted.

The runner:
- The harness git runner moves to a shared place first.
- It gains the two guarded modes M1 and M2 need, plus a long-lived session form for reads.

M1 has no caller in shipped code. M2 supplies the check, M3 reads for the wake, and M4 calls the writes and wires start-up.

**PRs** (plan, M1):
- PR1 is G: the runner move, its modes and the session form.
- PR2 is L, F, T and E: layout, format, tombstones, reads.
- PR3 is S, W, K and C: state, writes, repair, commit messages.
- PR4 is X, B and H: outside changes, starting fresh, housekeeping.

PR2 to PR4 stack on PR1. M0-K and its `gc.recentObjectsHook` follow-up have reported, so PR1 to PR4 are unblocked.

## The git runner (G), PR1

- **G1 Move.** The harness git runner moves from `crates/agent/src/workspace/git.rs` to `crates/store/src/git/run.rs` (P-S4; home confirmed by the reviewer, no new crate). The old module keeps `pub(crate) use` re-exports of every item it had, so no call site, V2.3 spec or open branch changes. That includes O6's call sites in `workspace/bring.rs` and `apply.rs`. The runner's `CancelToken` dependency becomes a small `Cancel` trait in `svapna-store`, which the agent's `CancelToken` implements. Every existing call behaves as before, and its tests pass unmodified.
- **G2 Modes and forms.** The runner takes a mode:
  - `Clone`: today's behaviour (P2.2 G1, G3 to G5), unchanged.
  - `Memory`: for `memory.git` (G4, G5).
  - `Checkout { global_config: Off | On }`: for reads of a user's checkout (G8).

  Calls come in two forms:
  - **One-shot.** stdin is either closed or given fixed bytes and then closed.
  - **Session.** Memory mode only (G7): one long-lived process with piped stdin and stdout, used for E1's reader. It reads objects by id only.

  The project-identity probe in `crates/store/src/git.rs` is not touched; moving it is issue #187's work (P-S12).
- **G3 Common rules,** in every mode:
  - P2.2 G1's process rules: git's absolute path, fixed arguments, no shell, inherited `GIT_*` cleared, the whole tree killed at its timeout.
  - The variables `GIT_TERMINAL_PROMPT=0`, `GIT_OPTIONAL_LOCKS=0` and `GIT_NO_REPLACE_OBJECTS=1`.
  - Each process runs in a winsys kill-on-close job, so nothing outlives the daemon, and one daemon owns a home (P1.1).
  - Memory and Checkout modes also cap every one-shot call's stdout at 16 MiB and its stderr at 64 KiB (proposed defaults). Past a cap the process is killed and the call returns `outputTooLarge`. Clone mode has no cap: its output is read whole, as today (MR21).
  - Memory and Checkout modes also set `LC_ALL=C` and clear `LANGUAGE`, so no result depends on a translated message. Clone mode is unchanged.
- **G4 Memory mode.**
  - **The binary.** Memory mode starts the inner binary beside the located `cmd\git.exe`: `<install>\ucrt64\bin\git.exe`, where Git for Windows has kept it since 2.56, else `<install>\mingw64\bin\git.exe`. With neither, it starts the located path. `cmd\git.exe` is a launcher, and starting the inner binary halves process start (M0-K: 21 against 43 ms). G9's version check runs on the binary used. Checkout mode is unchanged; Clone mode follows P2.2 G1. M1's whole Memory-mode test target, `gc` included, must pass on the inner binary, or the launcher stays.
  - **Config isolation.** No system or global config (`GIT_CONFIG_NOSYSTEM=1`, `GIT_CONFIG_GLOBAL` set to the NUL device). `GIT_ATTR_NOSYSTEM=1`, `GIT_NO_LAZY_FETCH=1`, `GIT_LITERAL_PATHSPECS=1`, `GIT_ALLOW_PROTOCOL=none`, `--no-pager`. `GIT_ALLOW_PROTOCOL`, when set, replaces every `protocol.*` setting with its own list, so it also covers a scheme nobody listed.
  - **Paths.** `--git-dir` is `memory.git`'s absolute path, and there is no work tree. The working folder is `memory-tmp\`.
  - **The hooks path** is `NUL` (A2; M0-K K2.3: git accepts it, no hook runs and no file is made). No no-hooks folder is used in Memory or Checkout mode; Clone mode is unchanged.
  - **Overrides on every call:** `-c core.hooksPath=NUL -c core.attributesFile=NUL -c core.fsmonitor=false -c gc.auto=0 -c maintenance.auto=false -c core.symlinks=false -c core.commitGraph=false -c core.alternateRefsCommand= -c protocol.allow=never -c protocol.ext.allow=never -c protocol.file.allow=never -c protocol.ssh.allow=never -c protocol.git.allow=never -c protocol.http.allow=never -c protocol.https.allow=never -c core.fsync=committed,reference` (R10). A planted `protocol.<name>.allow=always` beats `protocol.allow=never` (M0-K K2.7), hence the per-scheme lines. `core.fsmonitor` and `core.alternateRefsCommand` are inert for svapna's call forms; their overrides stay, at no cost.
  - **No `gc.recentObjectsHook`** (MK6). M1 sets no `gc.recentObjectsHook` and never passes an empty override. The key is multi-valued: a `-c` value adds to a planted hook instead of replacing it, and an empty value still runs the planted hook and then makes `gc` fail at its prune step. The only thing that stops a planted hook is G5 check 5's config rewrite, since L4 has no such key; check 5 runs before every Memory-mode process, `gc` included (H1).
  - **Identity.** Author and committer come from `GIT_AUTHOR_NAME=svapna`, `GIT_AUTHOR_EMAIL=svapna@localhost.invalid` and the same two for the committer (A18).
  - **Dates.** `GIT_AUTHOR_DATE` and `GIT_COMMITTER_DATE` are `@<unix seconds> +0000`, from the injected clock. A commit's id then doesn't depend on the machine's time zone, and golden ids hold in CI.
  - **Timeouts.** Reads 10 seconds, writes 120 seconds, `gc` 60 seconds.
  - **H3's two calls.** `pack-objects --revs --stdout -q` takes ids on stdin, one per line. Its output is thrown away as it arrives, so G3's stdout cap doesn't apply to it. `update-ref --no-deref -d <ref> <old id>` deletes the ref only if it still holds that id.
- **G5 Memory guards.** Checks 1, 4 and 5 run before every Memory-mode process. Check 3 runs once at the start of each operation that holds the repo lock exclusively (a write, an acknowledge, a revert, `gc`, start-up), and before each process started outside such an operation (`history`, a session start). The checks run in number order. A failure starts no process and puts memory in `unavailable { guardFailed { check } }` (S3), unless the check says otherwise.
  1. `memory.git` is a real folder: not a file (a `gitdir:` pointer would pass a reparse-point test) and not a reparse point. `memory-tmp\` and `memory.state.json` are not reparse points (A2).
  2. Deleted: the hooks path is `NUL` (G4), so there is no folder to check. The number is kept so references stay stable.
  3. Inside `memory.git` (P2.2 G4's whole list, P-S1):
     - nothing is a reparse point, and no file has a link count above 1;
     - none of these exist: `commondir`, `objects/info/alternates`, `objects/info/http-alternates`, `info/grafts`, `info/attributes`, `shallow`, `config.worktree`, `worktrees/`, `modules/`;
     - `hooks/` and `refs/replace/` are absent or empty.
     - **What it found** (Paril, 24 Dec). A failed check 3 also says one entry and which of three it is. The fixed names are looked at first, then the walk.
       - An entry at one of the listed names, or a `hooks/` or `refs/replace/` that isn't absent or empty: `link` if the entry itself is a reparse point (it is never listed through), else `extra`. When a folder above it is the reparse point, that folder is named instead, as `link`. For `hooks/` and `refs/replace/` the entry named is the folder, not something in it.
       - Otherwise the first entry the walk meets that is a reparse point (`link`) or a file with more than one link (`shared`). A reparse point is always `link`. Which entry the walk meets first isn't fixed.
       - When check 3 fails because something couldn't be read, nothing is named.
       - Checks 1, 4 and 5, G6 and L5 name nothing.
  4. `HEAD` is exactly `ref: refs/heads/live` followed by LF.
  5. `config` equals L4's bytes (A8: compare first, rewrite only on a mismatch).
     - The compare is made through a handle on `config` opened with read sharing only (no write, no delete sharing). svapna keeps that handle open until the process it guards has exited; for a session, until its first answer. Nothing can then change `config` between the compare and git's read. svapna closes the handle before its own rewrite (Z31; confirmed by M0-K follow-up 2). If the handle can't be opened for a sharing violation, svapna tries again up to 3 times, 50 ms apart. If it still fails: `unavailable { guardFailed { check: 5 } }`, and no process starts (Z37).
     - If it shows a `repositoryformatversion` above 1, any `[extensions]` key L4 doesn't have, or another `objectformat`, svapna does not rewrite it. Memory is `unavailable { newerFormat }`, so a downgrade never overwrites a newer svapna's repo settings. A lower or unreadable `repositoryformatversion` is an ordinary mismatch and is rewritten (Z13).
     - If `config` is missing, or is not a regular file with one link, nothing is written and memory is `unavailable { guardFailed { check: 5 } }` (Z12, MR22). svapna only ever replaces `config` by a rename, so a missing file is an outside change.
     - Otherwise svapna writes L4's bytes to a new temporary file, and renames it over `config`, under the exclusive lock (W3). A mismatch found under the shared lock is rewritten after taking the lock exclusive, then checked again.
     - The rewrite gets a diagnostics line (D2).

  Why check 3 runs once per operation (M0-K ruling 2): it costs 25 to 108 ms, growing with loose objects, and seven of them made a write miss its bound. With the hooks path at `NUL`, a planted hook can't run. A config change is still caught before and after every process (G6). The `-c` overrides hold regardless. What check 3 adds between two calls of one write is the integrity of object lookup, and E2's re-hash, W4's blob-id compare and the tree read-back cover that. The remaining risk is a file planted in a window under one second that can't run code and can't change what is committed.

  A guard that takes the lock is not taken again inside an operation that already holds it.
- **G6 After each Memory-mode call,** `config` is compared with L4's bytes again. A change during the call gets a diagnostics line and puts memory in `unavailable { guardFailed { check: "configChangedDuringCall" } }`. This can't undo what ran, but the change is never silent. The `-c` overrides are the real defence against a swap between the compare and git's read.
- **G7 Session form** (Memory mode only).
  - The same environment and overrides as G4, in a job.
  - Started only after G5 passes, under the shared lock.
  - A session's reads are covered by E2's re-hash and by reading objects by id. The session never resolves a ref name (E1, E8).
  - Each request has a 10-second limit. A request over it kills the session and restarts it, and E3 counts the death.
  - A session's stream has no total cap; E5 bounds each object. Its stderr is drained and only the last 64 KiB kept (Z9).
- **G8 Checkout mode** (A1, P-S2, P-S12).
  - **Global config.** `global_config: Off` reads no system or global config, as G4 does; that is for M2's resolver, built and tested in M1. `On` keeps the user's global config (`safe.directory`, global ignore rules), as P2.2 G2's reads do; that is for issue #187's reads, which #187 builds and tests. The untrusted part is the checkout's own config.
  - **Environment and arguments.** `GIT_NO_LAZY_FETCH=1`, `GIT_LITERAL_PATHSPECS=1`, `GIT_ALLOW_PROTOCOL=none`, `--no-pager`, `--git-dir` given explicitly.
  - **Working folder.** An empty folder svapna owns in svapna home, never the checkout.
  - **Overrides on every call:** the shared guard set of issue #187 (`crates/store/src/git/checkout_guard.rs`), which is `-c core.fsmonitor=false -c core.pager=cat -c core.hooksPath=NUL -c submodule.recurse=false -c diff.submodule=short -c core.alternateRefsCommand= -c protocol.allow=never -c protocol.ext.allow=never -c protocol.file.allow=never -c protocol.ssh.allow=never -c protocol.git.allow=never -c protocol.http.allow=never -c protocol.https.allow=never`. Checkout mode adds no setting of its own.
  - **`git grep`** also takes `--no-recurse-submodules` and `--no-textconv`.
  - **Allowed calls.** Reads only: `cat-file`, `grep`, `rev-parse`, `symbolic-ref`, `for-each-ref`. Each is listed in the M2 spec with its exact arguments. Any other subcommand is refused with `notAllowed` before a process starts (Z11). The nightly look into git (V2.5 D2 GE3) has its own entry, `history`, which takes one of five questions and never an argument list: it alone starts `diff-tree`, `merge-base` and `log`, reads no global config, adds `GIT_GRAFT_FILE=NUL`, and also checks `mailmap.file` under "Local only".
  - **Limits.** 10 seconds per call.
  - **Local only.** Before a Checkout-mode call, svapna checks that the checkout's git data leads nowhere except the checkout's own location and this computer's own disks. If it can't confirm that, no process starts and the call returns `guard { check: "local" }`. A name in it that isn't a plain file name stops the call.
  - **No owner check.** With `--git-dir`, git never refuses for ownership (M0-K K2.6), and svapna adds no owner check of its own. Git's check exists to stop a foreign repo's config from running code. G8 stops that for every repo, whoever owns it, and K2.4 showed it (11 plants, 15 forms, no marker). M2's "unchecked" keeps its other causes: no checkout, not a git folder, a timeout.
- **G9 Version** (P-S8; P2.2 G8). Memory and Checkout modes need git 2.45.2 or later, read from `git --version` as P2.2 G8 reads it.
  - The result is held on the runner instance, not process-wide, and gates both new modes.
  - The runner checks the version of each binary path it will start, once each. A mode is gated by the result for its own binary. If the inner binary is absent or its `--version` fails, Memory mode uses the located path. Memory's `gitMissing` and `gitTooOld` come from Memory mode's binary (Z10).
  - Git missing gives memory `unavailable { gitMissing }`; an older git gives `gitTooOld`. Either way, no Memory-mode or Checkout-mode call is made.
- **G10 Errors.** Each call returns a typed `GitError`:
  - `notFound` (git missing), `tooOld`
  - `timedOut`, `cancelled`, `outputTooLarge` (Memory and Checkout modes only)
  - `exit { code, stderrHead }`: stderr cut to its first 2,000 bytes, never logged with object contents
  - `guard { check }`, `notAllowed` (Z11), `io`

## Layout (L), PR2

- **L1 Paths in svapna home.** These are built by `svapna-store`'s layout functions, with no input from a node:
  - `memory.git\`, a bare repo;
  - `memory.state.json` (S1);
  - `memory-tmp\`, for temporary folders;
  - `memory.git.init-<random>\`, which exists only during a first start (K4);
  - `memory.broken-<time>\`, damaged memory the user set aside (B3).
- **L2 Paths in the tree.** Only these paths may exist in a commit on `live` (A14). `<pid>` is a lowercase-UUID project id (P1.2 D4), and `<id>` is an F3 id.
  - `user/root.md`, `user/nodes/<id>.md`, `user/bench/<id>.md`, `user/tombstones/<id>.toml`
  - `projects/<pid>/root.md`, `projects/<pid>/nodes/<id>.md`, `projects/<pid>/bench/<id>.md`, `projects/<pid>/tombstones/<id>.toml`

  Entry rules:
  - Every entry is a regular blob with mode `100644`.
  - Symlinks, executables, submodules and empty trees are refused (`invalidPath`). The one exception is the empty root tree of the first commit.
  - Path components are compared byte for byte, so `Nodes/` is not `nodes/`.
  - A path has at most four components. The root tree is depth 0, so the deepest subtree is at depth 3.
- **L3 Refs.**
  - `refs/heads/live` is the only branch the wake reads.
  - `refs/svapna/kept/<n>` holds old trusted tips (R13, X3).
  - `refs/svapna/rejected/<n>` holds reverted outside commits (X4).
  - `<n>` is a decimal integer from 1 with no leading zeros, counted separately in each namespace.
  - `refs/svapna/staging/<run>` is reserved for V2.5, and M1 never writes it.
  - Every git argument names a ref in full; `live` alone is never passed (P-S19).
  - The zero id is 64 zeros (SHA-256, M1-P2).
- **L4 Repo config.** svapna owns `memory.git\config`. Its exact bytes, with LF line endings, are:

  ```
  [core]
  	repositoryformatversion = 1
  	bare = true
  	filemode = false
  	symlinks = false
  	ignorecase = false
  	logallrefupdates = false
  	fsmonitor = false
  	hooksPath = NUL
  [extensions]
  	objectformat = sha256
  [gc]
  	auto = 0
  [maintenance]
  	auto = false
  ```

  - `ignorecase` is `false`: L2 compares paths byte for byte, there is no work tree, and `true` would let the index fold names.
  - The format lines follow M1-P2: SHA-256, final. It works end to end on Git for Windows 2.45.2 (M0-K).
- **L5 Creation.** Done only by K4, in a new `memory.git.init-<random>\`:
  - `git init --bare --template=<empty folder> --object-format=sha256`, so no sample hooks are written. The template folder is checked first: it exists, is empty and is not a reparse point.
  - `git init` runs with Memory mode's environment and is exempt from G5 checks 3 to 5.
  - svapna makes the template folder itself, new, in `memory-tmp\`. If the check fails, no `init` runs and memory is `unavailable { guardFailed { check: "template" } }` (Z16).
  - svapna then writes L4's config and G5's `HEAD`.
- **L6 Not in the user's repo.** Nothing is written into any checkout or clone (P1.2 N1).

## Node format (F), PR2

- **F1 File.**
  - **Encoding.** UTF-8 with no BOM, LF only, no CR anywhere.
  - **Shape.** `+++` LF, then the header lines (F4, F5), then `+++` LF, then the body (F8).
  - **Size.** A file over 64 KiB is refused (`tooLarge { path }`). That is the same as E5's blob cap, so the size rule that decides is M2's.
  - **Path.** The parser is given the file's path.
  - **`v` first.** The header is scanned first for a line `v = <digits>`. A value above 2 (above 1 in V2.4), however large, is `newerFormat { path }` (R12), whatever else is wrong. In any other file, `v` must be the first header line (F4) (Z18).
- **F2 Canonical form.** A node file is accepted only if serialising its parsed values with F4 to F8 gives back exactly its bytes.
  - Anything else is refused as `notCanonical { path, offset? }`, with the first differing byte offset.
  - `offset` is absent when parsing fails before the file can be serialised again.
  - svapna writes only canonical files, so a hand-edited or foreign file fails at acknowledge (X3), and the user can revert it.
- **F3 Ids** (A18; N9's stable ids).
  - **Form.** Eight characters of lowercase Crockford base32: the alphabet `0123456789abcdefghjkmnpqrstvwxyz`, with no `i`, `l`, `o` or `u`.
  - **Making one.** `new_id(commit)` draws 40 bits from `getrandom` and draws again while the id is in use in that commit's tree. M2 still checks uniqueness at write.
  - **Uniqueness.** An id is unique across every `nodes/`, `bench/` and `tombstones/` folder of the repo. It is never reused, even after deletion, because its tombstone keeps it.
  - **File name.** `<id>.md`, or `<id>.toml` for a tombstone. A node's or tombstone's `id` must equal its file name's stem; otherwise `notCanonical { path }` (Z17).
  - **Roots.** `root` is the fixed id of each scope's `root.md` and is exempt from uniqueness (A14). `id = "root"` is allowed only in a `root.md`, and a `root.md` must have it.
- **F4 Header lines.** One `key = value` per line, with keys in this order. An optional key that is absent is left out. There are no blank lines and no comments. Key names are camelCase, matching svapna's other TOML files (reviewer-confirmed):

  | Key | Type | Required | Values |
  |---|---|---|---|
  | `v` | integer | yes | `1` (R12), or `2` (V2.5 [D3](d3-memory-changes.md) FM1) |
  | `id` | string | yes | F3 |
  | `title` | string | yes | — |
  | `kind` | string | yes | `index`, `userPreference`, `projectConvention`, `projectPointer` (Q5 (d)); with `v = 2` also `behavior`, `aiFailure` (D3 FM2) |
  | `scope` | string | yes | `user`, `project` |
  | `summary` | string | yes | — |
  | `openWhen` | string | yes | — |
  | `links` | array of inline tables | yes, may be `[]` | `{ to = "<id>", rel = "open" }` or `rel = "conflicts"` (Q7) |
  | `codeRefs` | array of inline tables | yes, may be `[]` | F6 |
  | `pinned` | boolean | yes | default `false` (A18) |
  | `protected` | boolean | yes | default `false`; set as A15 says (W7) |
  | `immune` | boolean | yes | default `false`; reserved, V2.4 never sets it (Q11 (d)) |
  | `stated` | boolean | no; `v = 2` only | only `true` (D3 FM4) |
  | `holds` | string | no; `v = 2` only | a kind other than `index` (D3 FM4) |
  | `author` | string | yes | `user`, `dream` |
  | `model` | string | only when `author = "dream"`; refused when `user`, and on a file with `holds` (D3 FM5) | — |
  | `dreamLogic` | string | only when `author = "dream"`; refused when `user` | — |
  | `created` | string | yes | exactly `YYYY-MM-DDTHH:MM:SSZ`, a real UTC date and time: 30 February and second 60 are refused (Z19) |
  | `updated` | string | yes | as `created` |

  Evidence (F5) follows the keys. A dream node needs at least one evidence table. That rule is M2's, and V2.4 writes no dream node (Q1).
- **F5 Evidence** (Q6, A18; M1-P1 settled (a)). Each item is the line `[[evidence]]` followed by these keys in order:
  - `date`: `YYYY-MM-DD`, a real UTC date (Z19).
  - `hash`: 64 lowercase hex characters, opaque to M1. What text is hashed is V2.5's.
  - `source`: one of `userTyped`, `userPasted`, `repo`, `toolOutput`, the provenance kinds of architecture section 6 and N7. With `v = 2` also `userReply` and `harnessFact` (D3 FM3).
  - `project`: a lowercase-UUID project id (Q6; P1.2 D4) (Z20).
  - `snippet`.
  - `question`: on a `userReply` always, on any other source never (D3 FM3).

  There are no blank lines before or between `[[evidence]]` tables. A user node's evidence is optional.
- **F6 Code refs** (Q10 (a), Q11; A18). Each code ref is an inline table with these keys in order:
  - `path`: repo-relative, `/` separated.
  - `symbol`: optional.
  - `branch`: optional, absent for a ref made on a detached HEAD, which is checked at its commit only (Q11).
  - `commit`: a full lowercase hex object id in the project repo's format.

  M1 checks only the types and the order. These belong to M2: the path rules, the count cap, "none on user nodes" (A11), the hex length, the ref-name rules (R4), and whether the ref exists.
- **F7 Values.**
  - Strings are TOML basic strings on one line (A18). `"` is written `\"`, `\` is written `\\`, every other Unicode Cc character is written `\uXXXX` with uppercase hex, and everything else is literal UTF-8.
  - Booleans are `true` or `false`. Integers are decimal.
  - Arrays are written `[a, b]`, with `, ` between items, and `[]` when empty.
  - Inline tables are written `{ k = v, k = v }`, with keys in the order given.
  - Timestamps are strings, never TOML datetimes.
- **F8 Body.** The body is the Markdown after the second `+++` line. It may be empty. Otherwise it ends with exactly one LF, has no CR, and does not start with a line `+++`. The writer refuses a body that breaks these rules (`notCanonical`); M4 normalises what the app sends.
- **F9 Parse boundary.** M1 parses F1 to F8: encoding, types, closed values, required and refused keys, F3's root rule, the id against the file name (F3), F10, and the canonical form. M2 checks the rest: caps, the text rule, links, scope, id uniqueness across the tree, code refs and secrets. Caps are counted in scalar values (A18).
- **F10 Roots.** `new_root(scope)` gives a root's bytes. M1 enforces every value below; M2's spec pins the text values (proposed):

  | Key | Value |
  |---|---|
  | `id` | `root` |
  | `title` | `User memory` or `Project memory` |
  | `kind` | `index` |
  | `scope` | `user` or `project` |
  | `summary` | `What svapna remembers about you.` or `What svapna remembers about this project.` |
  | `openWhen` | `Always in context.` |
  | `links` | the root profile's entries, in order |
  | `codeRefs` | `[]` |
  | `pinned`, `protected`, `immune` | all `false` (A15) |
  | `author` | `user` |
  | `created` | when first written |
  | `updated` | the last change |
  | evidence | none |
  | body | empty |

## Tombstones (T), PR2

- **T1 File.** `<scope>/tombstones/<id>.toml`. It follows F1's encoding, size and `v`-first rules, and F2's canonical form. The keys, in order:

  | Key | Value |
  |---|---|
  | `v` | `1`, or `2` when `reason` holds more than `userDeleted` (V2.5 D3 FM6) |
  | `id` | the node's id |
  | `title` | the node's title |
  | `summary`, `kind` | the node's; always with `userRejected` or `undone`, never otherwise (D3 FM6) |
  | `digest` | SHA-256, lowercase hex, of the decoded `summary`, then LF, then the body's bytes |
  | `evidence` | the node's evidence `hash` values in the node's order, possibly `[]` |
  | `deleted` | `YYYY-MM-DDTHH:MM:SSZ` |
  | `reason` | a non-empty array with no repeats, from a closed list |

  V2.4's `reason` list has only `userDeleted` (A18). V2.5 adds `userRejected`, `faded`, `stale`, `dropped` and `undone` with `v = 2` (D3 FM6).
- **T2 Written and removed.** A tombstone is written in the same change set as the node's deletion (W1). It is removed in the same change set as the node's restore (deep dive section 9).
- **T3 Never read or linked.** The wake (M3) never reads a tombstone, and nothing links to one (A14).

## Reads (E), PR2

- **E1 Reader.** One long-lived `git cat-file --batch` session in Memory mode per daemon (G7; deep dive section 14).
  - **By id only.** It never resolves a ref name, and never a `<commit>:<path>` form: git resolves a path through trees it doesn't verify (M0-K K1.6). After a `packed-refs` rewrite it also served a stale tip by name (K1.10).
  - **Trees** are walked by id, with E2's re-hash, and cached per commit id.
  - **Starts** after K6, and at the end of K4, since K7 and K8 read through it. It stops if they end in `unavailable`.
  - **`live`** is read by E8, not through the session.
- **E2 Re-hash** (P-S3). Each object read is hashed by svapna, as `<type> <size>`, NUL, then the content, with the repo's hash function, and compared with the id asked for.
  - **Trusted commit.** A mismatch, a missing object or a wrong type while reading the trusted commit puts memory in `unavailable { corruptObject }`. "Trusted" is judged when the read starts, under the lock (W3): `live` when `ok`, `last` when `held`.
  - **Any other commit.** The same failure while reading any commit that is not the trusted one returns `unreadable { what }`, and the state doesn't change (MR23). That covers an outside commit at `live` (memory stays `held`, acknowledge is refused, revert stays, X1), a reverted commit, an older commit a task still pins, and a commit from before a fresh start (B7). A trusted object that is really broken is caught at the next read of the trusted commit, or at the next start (K8). One exception: `read_tree` lists a blob it can't size, with no size (E4). A missing or damaged commit or tree is still `unreadable`.
  - **Pending commit.** While probing a `pending` commit (K7), a failure only clears `pending`.
  - **`missing`.** When the session answers `missing` for an object that a trusted commit or tree names, the read is retried once on a restarted session, and then it is `corruptObject`.
  - **Partial objects.** Bytes after a header line are used only when the whole object and its LF have arrived and the re-hash passes. A session that dies mid-object (broken zlib, M0-K K1.5) is handled by E3.
  - **Dependencies.** `sha2` is already in the workspace, so SHA-256 adds no crate.
- **E3 Lifecycle** (A9).
  - The reader stops before `gc` (H1) and when memory becomes `unavailable`.
  - A reader that dies is restarted and the read is retried once. If the retry also dies on the same object, the read fails as E2 says for its kind: `corruptObject` for a read of the trusted commit, `unreadable` for a read of any other, a cleared `pending` for a probe.
  - **Which deaths count** (Z6, MR28). A death counts toward the three when it happens while reading the trusted commit, during a read-back (W4 step 10, X3), during K7's probe, during E8's check of an id that equals `last`, or with no read in flight. A death while reading any other commit doesn't count: it is logged (D2), and the read restarts the reader once at most. So a commit that isn't trusted can't make memory unavailable this way either (N8).
  - A third counted death less than 60 seconds after the first of the three, on the injected clock, gives `unavailable { readerFailed }`. At exactly 60.000 seconds it is outside the window (Z7).
  - A read that arrives while `gc` runs waits for it, up to its deadline (I3).
- **E4 Trees and files.** `read_tree(commit)` walks the tree through the reader. The result carries:
  - the files on L2 paths, as path to blob id and size. In a commit that isn't trusted, a file whose size can't be had is still listed, with no size. Reading it gives `unreadable` (MR36);
  - the entries outside L2 (a wrong path or a wrong mode), reported and not followed;
  - an outline when a cap was hit (E5).

  Other reads:
  - `read_node(commit, scope, id)` reads `root.md` and `nodes/` only. `read_bench(commit, scope, id)` reads `bench/`.
  - `read_tombstones(commit, scope)` reads tombstones.
  - `read_blob(commit, path)` gives a file's capped raw bytes, for the acknowledge card's diff, since `read_node` fails on a file that isn't canonical.
- **E5 Caps on every read** (P-S1). These apply to every commit, trusted or not. Trusted files always fit the per-object limits. The 64 MiB budget applies to reads of an outside commit: an acknowledge's, and the card's diff (X2). The start check reads trusted files one at a time under the per-object limits, with no budget.
  - **Sizes first.** Sizes are read through `cat-file --batch-check` for commits and trees as well as blobs, before any content.
  - **Per-object limits.** The reader never allocates past these: a commit object 64 KiB, a tree object 8 MiB, a blob on a node or tombstone path 64 KiB (proposed). Blobs on paths outside L2 are never read.
  - **Per-read limits.** 100,000 tree entries; at most four path components (L2); 64 MiB per `read_tree` of an outside commit or per acknowledge, counted as the content sizes of every object the operation fetches (commits, trees and blobs). The size is known first, so an object that would pass the budget is not fetched. Blobs that are listed but not read are not counted; the entry cap bounds those (Z8).
  - **On a cap.** The read stops, typed `tooLarge { path, what }`, and returns an outline. A capped outside commit can't be acknowledged (X3), but it can be reverted.
- **E6 History** (deep dive section 8). `history(commit, path, max)` lists the commits that touched a path, newest first, starting from `commit`. `max` is capped at 200.
  - **Path.** `path` is a `MemoryPath` (L2). Anything else is `invalidPath` before any process starts. The literal run after `--` stays as the second layer and is tested at the runner (Z35).
  - **Call.** One `git rev-list --max-count=<max> --end-of-options <commit> -- <path>`, plus reads through E1. The caller passes the trusted commit's id, so a held repo never walks outside commits.
  - **Entries.** Each has its id and `state`. Its time and trailers (C2) are present when its commit could be read; an entry whose commit is over E5's cap has neither (MR20).
  - **Outside range.** A commit inside an acknowledged outside range (X6) is marked `outside`. Its trailers are not parsed, and its message is read under E5's commit cap.
  - **Unparseable versions.** A version of the file that fails to parse is returned as `unreadable`, not as an error. So is one whose commit, tree or file can't be read within E5's limits (MR18).
  - **State.** Each entry has a `state`: `present`, `removed` (the file isn't at that commit) or `unreadable` (MR18).
  - **Deadline.** If the deadline passes first, the entries read so far are returned, marked as cut. With none, the answer is `notNow` (I3) (MR18).
- **E7 No working tree.** Nothing is checked out. Every read is at a commit.
- **E8 Reading `live`** (M0-K ruling 1). `read_live()` holds the repo lock shared (W3), so it never overlaps one of svapna's own ref updates, `pack-refs` or `gc`. It starts no git process and needs no G5 walk: it runs no code. If svapna's reading ever differed from git's, the write's compare-and-swap, which git does, fails safely.
  1. **Loose file.** It reads `memory.git\refs\heads\live`. If that is a regular file, not a reparse point, holding exactly 64 lowercase hex characters and LF, that is the value.
  2. **Packed.** If the loose file is absent, it reads `packed-refs` (at most 1 MiB) and takes the line `<64 hex> refs/heads/live`. A loose file always wins. A `packed-refs` over 1 MiB, or one that can't be parsed, gives `Foreign` (Z5).
  3. **Commit.** It asks the session for that id and requires a commit. For an id not yet verified this is two requests: the type and size (E5), then the content, which is re-hashed (E2). The last verified id is remembered until the start steps (K) run again; while it is, the check is one request, for the type. A commit over E5's cap is not fetched: the result is `At`, the id is not remembered, and reads of it give `tooLarge`. On `missing`, the session is restarted and asked once more. Still missing, not a commit, or failing the re-hash: if the id equals `last`, E2's trusted rule applies (`unavailable { corruptObject }`); otherwise the result is `Foreign` (Z3, MR24).

  Results:
  - `At(commit)`: the value.
  - `Absent`: in neither file.
  - `Foreign`: a symbolic ref, any other content, a non-commit, or an unreadable object.

  A sharing violation, or `Absent`, is read again up to 3 times, 50 ms apart, before it is believed. If the last read still hits a sharing violation, `read_live()` returns `io` and the state does not change. Inside a write, an acknowledge, a revert or `gc`, the operation is refused with `io` (Z4). `Absent` and `Foreign` are outside changes (`held`), never `unavailable`, except for Z3's case.

  W4 steps 3 and 12, X1, X3, X4, K3, K7 and K8 read `live` through E8. For M3's spec: the task-open check (R9) is `check_live()`, with zero git processes, at most two file reads, and two session requests the first time a commit is seen, one after that.

## State and repo states (S), PR3

- **S1 State file.** `memory.state.json`, written as a whole file (P1.2 R5, R3-2). svapna writes these exact bytes, with keys in this order, no spaces and a final LF:

  `{"v":1,"last":"<hex>","pending":null,"at":"<YYYY-MM-DDTHH:MM:SSZ>"}`

  - `last` is the commit svapna last wrote or the user acknowledged. It is `null` when nothing is trusted yet (S3).
  - While a write or acknowledge is in flight, `pending` is `{"commit":"<hex>","base":"<hex>"}` (deep dive section 15; X3).
  - The daemon also keeps an in-memory `pending` flag. It is set when a `pending` entry is written to the file and cleared only when a write that clears it succeeds. A stale `pending` left this way is treated after a restart like a cut write, and may be redone (K7) (Z29).
- **S2 Usable state file.** It is read with a 64 KiB bounded read. It counts as nothing recorded if any of these hold:
  - it is missing or oversized, or it is not JSON;
  - `v` is not exactly the integer `1` (`1.0` is not usable, Z36);
  - `last` is neither `null` nor a full lowercase hex id in the repo's format;
  - `pending` is neither `null` nor two such ids.

  A file whose `v` is an integer above 1 is not treated as nothing recorded: K3 gives `newerFormat`, and svapna never writes over it.

  Unknown keys are ignored. Tampering with the file while the daemon is stopped is P-R1's accepted risk.
- **S3 Repo states.**
  - **`ok`:** `live` equals `last`.
  - **`held { live, last }`** (Q20). Each of the two may be absent. `live` is absent when `refs/heads/live` was deleted outside (E8's `Absent`) or is not a readable commit (`Foreign`). `last` is absent when the repo exists but nothing was recorded (K3).
  - **`unavailable { reason }`**, where `reason` is one of:
    - `gitMissing`, `gitTooOld` (G9)
    - `guardFailed { check, found? { path, what } }` (G5, G6). `found` is check 3's; `what` is `extra`, `link` or `shared`
    - `repoMissing` (K3, A10)
    - `newerFormat { path }` (R12; F1, G5 check 5, K3)
    - `corruptObject` (E2), `readerFailed` (E3)
    - `startCheckFailed { problems }` (K8): path and parse errors as well as hook problems
    - `ioFailed`

  `unavailable` wins over `held`. The state is held in memory and exposed with a change listener (I2).
- **S4 While held.**
  - **Reads.** Every read for the wake and the Memory View uses `last` (A5; P-S18). With no `last`, reads give an empty graph.
  - **Writes** are refused (W4).
  - **Allowed changes.** Only acknowledge (X3) and revert (X4).
  - **No `last`.** Acknowledge works with no base, and revert is refused (`noLast`).
  - **No `live`.** Only revert is offered.
  - **Moves.** If `live` moves again, the state updates and the listener fires. If `live` returns to `last`, the state is `ok`.
- **S5 While unavailable.** No Memory-mode call is made except by `recheck()` (S7) and K, which `start_fresh()` also runs (B3). Every read and every write returns `unavailable`; `gc` returns `notNow` (H1) (Z28).
- **S6 State file failure** (R11). This rule covers a failure to write `last` at the end of a write (W4 step 13) or an acknowledge (X3). The state held in memory still moves, and one diagnostics line records the failure. After a restart the file still holds `pending`, `live` equals `pending.commit`, and K7 finishes it: the state is `ok`. If the file can't be read either, K3's "no usable state file" rule applies and the state is `held` (Z2). A failure to write `pending` is not covered here: it refuses the operation (W4 step 11).
- **S7 `recheck()`.** It re-runs K under the exclusive lock, so a passing fault doesn't need a daemon restart. Examples: a planted file that was removed, a transient I/O error, a newly installed git. M4 may call it when the Memory View opens. The Memory View shows a "Check again" button that calls it whenever memory is `unavailable`, missing or old git included (M1-P4 (a), Paril 19 Dec). It sits beside "Start memory fresh" where B1 offers that.

## Writes (W), PR3

- **W1 Change set** (P-S20). One write is a list of changes applied together as one commit.
  - **Changes.** Each is `Put { path, bytes }` or `Remove { path }`, with an L2 path.
  - **Size.** A set holds 1 to 1,000 changes and touches each path at most once. More than 1,000 changes is `invalidChange` (Z21).
  - **Refusals.**
    - An empty set is `emptyChange`.
    - A repeated path is `invalidChange`.
    - A `Remove` of a path not in `base` is `notFound { path }`.
    - A set whose candidate tree equals `base`'s is `noChange`, so the commit log that V2.5 replays has no empty events.
  - **Shapes.**
    - A create is the node's `Put` plus its parent's `Put`. The first create in a scope also puts that scope's `root.md` (`new_root`).
    - A delete is the node's `Remove`, a `Put` for each parent with the link removed (A16), and the tombstone's `Put`.
    - A restore is the node's `Put`, a parent's `Put`, and the tombstone's `Remove`.
    - A relink is a set of `Put`s. So is "Group under a new heading" (Q9 add-on): the new `index` node, plus each parent whose links change.

  Building a set is M4's job. M1 checks only paths, the parse (F9) and the hook (W5).
- **W2 Entry.** `write(changes, base: CommitId, inputs: WriteInputs, actor, action) -> CommitId`.
  - `base` is the commit the caller's view came from (R20).
  - `inputs` is W5's.
  - `actor` and `action` go into the trailers (C2). `write` refuses the actions `init` and `acknowledge` with `invalidChange` (Z21).
  - A `restore` that removes no tombstone must put exactly one file under `nodes/`; a `root.md` beside it doesn't count. Anything else is `invalidChange` (MR19).
- **W3 The repo-access lock** (P-S14). One reader-writer lock per daemon, owned by `svapna-memory`.
  - **Shared.** Processes svapna starts for reads, `read_live()` (E8) and `check_outside` (X3a) take it shared. A G5 walk then never overlaps a writer's git process: git links a temporary object before unlinking it, and G5's link-count check would catch that.
  - **Exclusive.** Writes, acknowledge, revert, `gc`, `recheck()`, `start_fresh()` and G5's config rewrite take it exclusive.
  - **Order.** Once a call is waiting for the lock exclusive, a new shared request waits behind it, up to its own deadline, and then returns `notNow { reason: deadline }` (I3). Calls already holding it shared finish first. So a run of reads can't hold a write off without end (MR27).
  - **Once per call.** A call takes the lock once and never asks for it again while holding it. An inner step that needs `live` or the reader uses the hold its call already has.
  - **No Checkout calls.** No Checkout-mode call runs while it is held exclusive (P-S16). Callers gather code-ref results before calling (W5).
- **W4 Order.** Under the exclusive lock:
  1. **Guards.** G5's check 3, once for the operation; checks 1, 4 and 5 then run before each process.
  2. **State.** Refuse with `held` or `unavailable` unless the state is `ok` (A5).
  3. **Read `live`** (E8). If it differs from `last`, move to `held` and refuse with `held` (R9's check, met at write).
  4. **Base.** If `base` differs from `live`, refuse with `staleBase { live }` (R20).
  5. **Candidate tree.** Build it in memory: `base`'s tree with the changes applied (W1's refusals apply here).
  6. **Parse.** Parse every changed file (F9). A failure refuses the write with `notCanonical`, `invalidPath`, `newerFormat` or `tooLarge`, naming the path.
  7. **Check.** Run the check hook (W5). Problems refuse the write with `checkFailed { problems }`. Nothing has been stored yet (R3).
  8. **Store the blobs.**
     - svapna creates a new random-named folder in `memory-tmp\`; the create fails if the folder exists.
     - It writes each `Put` blob there as a create-new file.
     - One call, `git hash-object -w --no-filters --stdin-paths`, stores them all.
     - svapna computes each blob's id itself (E2's function) and compares it with the id git printed. A mismatch fails the write.
  9. **Build the tree and commit.**
     - `GIT_INDEX_FILE` points to a new file inside that folder. Git creates the file; svapna can't make git open it create-new (A2).
     - `git read-tree <base>`.
     - One `git update-index --index-info` call carries every put (mode `100644`) and removal (mode `0`, zero id).
     - `git write-tree`.
     - `git commit-tree` with C1's message, `base` as the only parent, and G4's dates.
  10. **Read back.** The new commit's tree is read back through the reader and compared path by path with the candidate tree, and its parent is checked against `base`. A mismatch fails the write.
  11. **Record `pending`.** Write `pending = { commit, base }` to the state file (S1). A failure refuses the write with `io`, and nothing moves.
  12. **Move the ref.** `git update-ref --no-deref refs/heads/live <commit> <base>`. On any failure, including a timeout or a kill, svapna reads `live` again (E8):
      - equal to `commit`: go on to step 13;
      - equal to `base`: clear `pending` and return the error;
      - anything else: clear `pending`, and the state becomes `held`, because an outside change won the swap.
  13. **Record `last`.** Write `last = commit, pending = null` and release the lock. A failure here follows S6.

  The temporary folder is removed on every exit, failures included. A failure in steps 8 to 10 returns a typed error. Objects already stored are unreachable, and `gc` removes them (H1).
- **W5 Check hook** (P-S16). The signature is:

  `CheckHook::check(candidate: &dyn TreeView, base: Option<&dyn TreeView>, values: &RedactionValues, refs: Option<&RefResults>) -> Vec<Problem>`

  - **`TreeView`.** It yields paths, bytes and parsed records. Changed files come from in-memory bytes, which are not in the repo yet (R3). The rest are read through E1. At an acknowledge or the start check, a file that failed to parse is listed with its path and no record (M2 CK4). A hook that can't read a file never passes the tree (M2 CK9).
  - **`base`.** Absent at K8, at K7's probe, and at an acknowledge with no `last`.
  - **`values`.** Built by the caller at each write from current values, never once at start (P-S24).
  - **`refs`.** Results the caller gathered before taking the lock, never a live resolver. M1 makes no Checkout-mode call.
  - **Implementations.** M2 supplies the real hook, and M2's spec is written against this signature. M1's tests use a stub. Before M2 merges, no shipped code calls `write`.
- **W6 Process count and time.** A write starts at most 6 git processes: `hash-object`, `read-tree`, `update-index`, `write-tree`, `commit-tree`, `update-ref`. `hash-object` is skipped when the set has no `Put` (Z22). Reading `live` starts none (E8), and reads start none beyond E1's reader. Target for a 3-file write, best of five medians: 400 ms on a Dev Drive, 600 ms on NTFS (M0-K: 233 and 393 ms, with G5's walk once and the inner binary). Tests use a 2-second bound (timing rule, 9 Dec).
- **W7 `protected`** (A15). M1 does not set it. M4 sets `protected = true` in the bytes it sends for a node whose title, summary, hint, body or code refs the user created, restored or edited. It never sets it on `root.md`, on a parent whose links changed because a child was added or removed, or for a pin. F10 refuses `protected = true` on `root.md`.
- **W8 Commit identity and time** (A18). Commits use G4's fixed identity and dates from the injected clock. The commit time is the `updated` the caller is expected to use; M1 doesn't rewrite node bytes.

## Start-up and repair (K), PR3

These steps run once at daemon start, in this order, and again on `recheck()`. They run off the daemon's start path: checking 5,000 nodes takes 0.5 to 1.9 seconds (M0-K T3), so a memory call made before K ends waits for it, a read up to its deadline (I3). M4 PR1 wires them (P-S7).

- **K1 Git.** G9. A failure gives `unavailable` and stops K.
- **K2 Outside paths.**
  - Create `memory-tmp\` if absent. svapna home itself may be a link (Z14).
  - Run G5 check 1.
  - Empty `memory-tmp\`, deleting files as files and never through links.
  - Remove any leftover `memory.git.init-*\`, deleting files as files and a link as a link, never through it (Z15).
- **K3 Which start.**
  - **Any state file whose `v` is above 1, with or without a repo:** `unavailable { newerFormat { path } }`, naming the state file. K stops, and nothing is written (MR25). `v` is above 1 when the file passes S2's bounded read, is JSON, and holds an integer `v` greater than 1.
  - **No repo and no state file:** a first start (K4).
  - **No repo but any other state file, usable or not:** `unavailable { repoMissing }` (A10).
  - **Repo with a usable state file:** go on to K5.
  - **Repo with no usable state file:** after K5, check `live`.
    - If `live` is K4's first commit (the empty tree, no parent, K4's exact message), record `last` as that commit. That commit has no content, so adopting it trusts nothing.
    - Otherwise the state is `held { live, last: none }`.
- **K4 First start** (A10). Everything is built in a new `memory.git.init-<random>\`:
  1. L5.
  2. A commit of the empty tree, with C1's message, actor `svapna` and action `init`.
  3. `update-ref --no-deref refs/heads/live <commit> <zero id>`.
  4. Rename the folder to `memory.git\`.
  5. Write the state file with `last` set to that commit, then start the reader (E1).

  A cut before the rename leaves only a leftover folder, which K2 removes. A cut after the rename is handled by K3.
- **K5 Inside the repo.** G5 checks 3 to 5.
- **K6 Stale locks** (A7, P-S3, P-S19). Once K5 has passed, delete any `*.lock` under `refs/`, `packed-refs.lock`, `packed-refs.new`, `gc.pid` and `gc.pid.lock`, each as a file and never through a link.
  - **When.** At start, and under the exclusive lock after any Memory-mode call that was killed, once its job is gone.
  - **Why each matters** (M0-K K1.8, K1.9). `refs/heads/live.lock` blocks writes. `packed-refs.lock` blocks `pack-refs` and `gc`. A `gc.pid` naming a live process id, which may be a reused one, makes `gc` refuse. A `packed-refs.new` left by a killed `pack-refs` or `gc` makes the next `gc` fail; `packed-refs` itself is whole, since git only replaces it by a rename (MR30). A `gc.pid.lock` left by a `gc` killed as it starts makes every later `gc` fail (MR37).
  - **Why removal is safe.** Memory-mode processes run in kill-on-close jobs, and one daemon owns a home (G3), so no svapna git process can still be holding them.
  - **Reader.** E1 starts after this step.
- **K7 Pending repair** (A7). This runs when a usable state file has a `pending` entry.
  - **`live` equals `pending.commit`:** write `last = pending.commit, pending = null`.
  - **`live` equals `pending.base`, and `pending.base` equals `last`** (an interrupted write): probe `pending.commit`.
    - The probe checks that the commit exists, that its only parent is `pending.base`, that its tree reads whole under E2 and E5, and that it passes the check hook (no base, no refs, no values).
    - If it passes, redo W4 steps 12 and 13.
    - If it fails, clear `pending`. A failed probe never makes memory unavailable.
  - **`live` equals `pending.base`, but `pending.base` differs from `last`** (an interrupted acknowledge): clear `pending`. Memory stays held, and the user acknowledges again.
  - **Anything else:** clear `pending`, and the state is `held`.

  The redo applies a commit without the user. A forged state file could use that, but so could a forged `last`. Both are inside P-R1, already accepted.
- **K8 State and start check.**
  - **State.** Without a `pending` entry, `live == last` is `ok`, and anything else is `held`.
  - **Trusted commit.** It is `live` when `ok` and `last` when `held`.
  - **Check.** Every node and tombstone in the trusted commit is parsed (F9), and the check hook runs once over the whole tree, with no base, no refs and no values (A17, P-S24). A file that fails to parse is listed in `startCheckFailed` with its error, and the hook still runs once over the tree, with that file listed by path and no record, as at an acknowledge (W5). An entry outside L2 in the trusted commit (E4) is listed as `invalidPath { path }`, one problem each, with the parse errors in path order; the empty root tree of the first commit is allowed (MR26). A failure gives `unavailable { startCheckFailed { problems } }` (A10); a newer `v` gives `newerFormat`. A newer `v` anywhere wins over every other failure (Z30).
  - **Skipped** when there is no `last` while held.
  - **Outside commits** are not checked at start; X3 checks them.
  - **Reader.** It stops if this step ends in `unavailable`.

## Outside changes (X), PR4

- **X1 Detection** (Q20, R9).
  - **The check.** `check_live()` reads `live` (E8) and compares it with `last`. A mismatch moves the state to `held` and fires the listener.
  - **When it runs.** At start (K8), at every write (W4 step 3), before `gc` (H1), and when M3 calls it at task open (R9) or M4 calls it.
  - **Deleted ref.** If `refs/heads/live` was deleted (E8's `Absent`), the state is `held { live: none }`.
  - **Symbolic ref or other content.** A loose `refs/heads/live` that is a symbolic ref, or holds anything but a commit id, is an outside change (E8's `Foreign`) and is never followed.
  - **Unreadable outside commit.** If the outside `live` points at a missing object, a non-commit, or an object that fails the re-hash, memory stays `held`. Acknowledge is refused with `unreadable`, and revert stays.
- **X2 Diff for the card.** The acknowledge card's diff is M4's (P-S6). It is built from M1's reads: `read_tree` of `last` and of `live`, and `read_blob` (E4), under E5's caps. M1 adds no diff call.
- **X3 Acknowledge** (A4, A6, Q20). `acknowledge(shown, shown_last, inputs)` runs under the exclusive lock:
  1. **Guards.** G5's check 3, then `live` is read again (E8).
  2. **State.** Refused with `notHeld` unless the state is `held`, and with `staleAcknowledge { live }` unless `shown` equals `live`. `shown` equals `live` when both are `At` the same commit, both `Absent`, or both `Foreign`; two foreign values are not told apart (Z23). `acknowledge`, `revert` and `check_outside` also take the `last` the user was shown, and are refused with `staleAcknowledge` unless it equals the recorded `last` (both absent counts as equal) (MR13). Refused with `unreadable { what: live }` when `live` is `Absent` or `Foreign` (Z25).
  3. **Read.** The `live` tree is read under E5's caps. A cap gives `tooLarge` and a read failure gives `unreadable`; memory stays held either way.
  4. **Paths.** Any entry outside L2 refuses with `invalidPath`. The empty root tree is allowed.
  5. **Parse and check.** Every file is parsed. A `v` above 1 is returned alone, as `newerFormat`, while memory stays held. Every file that fails to parse is listed, with its error and path, in `checkFailed { problems }` beside the hook's problems, and the hook runs once over the whole tree, which lists those files with no record (Z26; W5). The check hook runs with the caller's `values`, with code-ref results gathered before the lock (what M2 does without them is M2's), and with base `last`, or no base when there is no `last`. Problems give `checkFailed { problems }`, and memory stays held (Q20).
  6. **Keep the old tip.** If `live` is not a descendant of `last`, or the ancestry test fails or times out, `last` is kept as `refs/svapna/kept/<n>`, reusing a kept ref that already points at it (R13; Z27). This step is skipped when there is no `last`.
  7. **Commit.** A commit is built whose tree is `live`'s tree and whose only parent is `live`. Its message follows C1 and C2: actor `user`, action `acknowledge`, a `Svapna-Project` line per scope that differs between `last` and `live`, no `Svapna-Node` lines, `Svapna-Acknowledged: <live>`, and `Svapna-Outside-From: <last>`. The last trailer is left out when there is no `last`.
  8. **Record `pending`.** Write `pending = { commit, base: <live> }`. A failure refuses with `io`.
  9. **Move the ref.** `update-ref --no-deref refs/heads/live <commit> <live>`. A failure is handled as in W4 step 12.
  10. **Record `last`.** Write `last = commit, pending = null`. A failure here follows S6.
- **X3a Checking without accepting** (MR12). `check_outside(shown, shown_last, inputs, deadline) -> Vec<Problem>` runs X3's steps 2 to 5 and nothing after them. It takes the lock shared, as a read does, never exclusive. It writes no object, no ref and no state, and it can be given up at its deadline without harming the reader. It returns the errors those steps return. A state that moves while it runs makes it `staleAcknowledge`. A read the hook had to give up, because the deadline passed or because G5's config rewrite stopped it, makes the call fail with that read's own error (`notNow { reason: deadline }` for the deadline), whatever the hook answered.
- **X4 Revert** (Q20). `revert(shown, shown_last)` runs under the exclusive lock:
  1. **Guards.** G5's check 3, then `live` is read again (E8).
  2. **State.** Refused with `notHeld` unless the state is `held`, with `staleAcknowledge` unless `shown` equals `live` (as X3 step 2 compares them; a revert discards whatever is there, Z23), and with `noLast` when there is no `last`. `acknowledge`, `revert` and `check_outside` also take the `last` the user was shown, and are refused with `staleAcknowledge` unless it equals the recorded `last` (both absent counts as equal) (MR13).
  3. **Keep the rejected commit.** `live` is kept as `refs/svapna/rejected/<n>`. If a rejected ref already points at that commit, it is reused. Only an `At` value is kept (Z24).
  4. **Move the ref** (Z24).
     - `At(c)`: `update-ref --no-deref refs/heads/live <last> <c>`.
     - `Absent`: the same with the zero id as the old value.
     - `Foreign` whose loose file holds a well-formed id (an unreadable object or a non-commit): the same with that id as the old value.
     - `Foreign` otherwise (a symbolic ref or other content): svapna deletes the loose file, as a file and never through a link, reads `live` again (E8), and goes on from that result. If it is now `At(last)`, nothing more is needed. If it is `At(c)` with another commit, `c` is kept as a rejected ref first.
     - A swap lost to another change gives `held { live, last }`, as an acknowledge's does (X3), and a swap that fails with `live` where it was gives git's error.

  No commit is written, and the state file doesn't change. The state returns to `ok`. Revert needs no `pending` record: a cut leaves either the old hold or `ok`.
- **X5 Kept and rejected refs** (M1-P3 settled (a)). `<n>` is one more than the largest in use in its namespace. Only names that fit L3's `<n>` rule and are below 2^31 count toward "the largest in use"; other names under these namespaces are ignored and never deleted. In both namespaces, a ref that already points at the commit is reused (Z27). M1 never deletes a kept ref. It deletes a rejected ref only in H3, when the commit can't be read whole and `gc` has failed. So every commit a task record names (N9) stays reachable for Restore and V2.5, except a rejected commit H3 dropped. After a drop, its `<n>` may be used again. Whether a later "delete forever" covers them is Q22's question (For Paril).
- **X6 Trust for V2.5** (A6).
  - The commits in the range `Svapna-Outside-From..Svapna-Acknowledged` of an acknowledge commit were not written by svapna. V2.5 ignores trailers inside that range, which may be forged.
  - An acknowledge commit with no `Svapna-Outside-From` marks its whole ancestry as outside.
  - M1 only writes the trailers that mark the range, and E6 marks those commits `outside`.

## Starting memory fresh (B), PR4

Paril chose M1-P4 (a) on 19 Dec: a "Start memory fresh" button, plus "Check again" (S7). The damaged memory is moved to a folder and never deleted.

- **B1 When it is offered.** `can_start_fresh` in `MemoryStatus` is true in two cases:
  - memory is `unavailable` for any reason except `gitMissing` and `gitTooOld`, since a new repo needs git too;
  - memory is `held` with no `last`, where there is nothing to revert to (S4).

  Otherwise `start_fresh()` is refused with `notNow { reason }`, and nothing changes. The state is judged under the lock, so a state that changed after the user saw the button counts.
- **B2 Who calls it.** Only the app, through M4 (P2.4 C1 refuses a caller inside the agent's job), after a confirmation that says all memory will be set aside. svapna never does it on its own.
- **B3 Order.** Under the exclusive lock:
  1. Check B1.
  2. Stop the reader (E1), and drop its tree cache, the `last` held in memory and the in-memory `pending` flag.
  3. Create a new folder, `memory.broken-<time>\`, in svapna home. `<time>` is `YYYYMMDDTHHMMSSZ` from the injected clock. The create fails if the name exists, and then `-2`, `-3` and so on is added.
  4. Move whichever of these exist into it, in this order: `memory.git\`, `memory.state.json`, `memory-tmp\`.
  5. Run K. With no repo and no state file, it makes a new empty memory (K4), and the state is `ok`. If K fails, the state is what K found.
- **B4 Rename only** (AG12). Each move is one rename within svapna home. svapna never opens, lists, checks or copies what it moves. An item that is a link is moved as a link, and its target isn't touched. No G5 check runs first, since a failed check may be why the user is here.
- **B5 A refused rename** (Z34). The call stops with `io { path }`, and nothing is deleted or moved back.
  - K doesn't run.
  - If nothing had moved, the state is unchanged, and the new folder is removed if it is empty. In the `held` case the reader starts again.
  - If something had moved, the state is `unavailable { ioFailed }`, so the button is still offered.
  - Calling again moves the rest, into a new folder of its own.
- **B6 A cut part-way.** The next start needs no new repair step. With the repo moved and the state file left, K3 gives `repoMissing`, or `newerFormat` when the file's `v` is above 1, and the button is offered again. With both moved, K3 makes a first start.
- **B7 Afterwards.**
  - svapna never reads, cleans up or deletes a `memory.broken-*` folder. K2 leaves it alone. It keeps its text, the same exposure as Q22.
  - A commit id from the old repo doesn't exist in the new one. A read that names a commit other than the trusted one never changes the state: a missing commit, a commit object that fails its re-hash, and anything missing or wrong below it all return `unreadable { what }` (E2, MR23). So neither a task that pinned an old commit nor a view left open on a reverted one can make memory unavailable.

## Commit messages (C), PR3

- **C1 Message.** The exact bytes are: the subject `svapna memory: <action>`, LF, a blank line, then the trailer lines, each ending in LF. No node text ever goes in a message, because a title or body could hold what the checker refuses.
- **C2 Trailers** (A18), in this order:
  - `Svapna-Actor: <user|dream|svapna>`.
  - `Svapna-Action: <init|create|edit|delete|restore|pin|relink|acknowledge|dream>`.
  - `Svapna-Dream-Run: <runId>`: on a `dream`, which only `write_run` makes, and on nothing else (V2.5 D1 MA1).
  - `Svapna-Project: <pid|user>`: one line per scope the change touches, in byte order. For an acknowledge, one line per scope that differs between `last` and `live`.
  - `Svapna-Node: <id>`: one line per id whose file under `nodes/` or `bench/` is put or removed, once each, in byte order. Roots and tombstones add no line, and an acknowledge has none.
  - `Svapna-Restore: <id>`: derived, never passed in. On a `restore`, one line for each id whose node is put and whose tombstone is removed; if there is none, one line for the single node the set puts (deep dive section 9; MR14).
  - `Svapna-Acknowledged: <commit>` and `Svapna-Outside-From: <commit>`: on an acknowledge (X3).

  `<action>` in the subject is the same word as in `Svapna-Action`.
- **C3 Format bump.** A new trailer key or action word is a format change. It is listed in the PR and in the M1 tests' golden messages.

## Housekeeping (H), PR4

- **H1 `gc`** (P-S19). `gc()` runs under the exclusive lock:
  1. **Unavailable.** If the state is `unavailable`, `gc` returns `notNow { reason }` at once, with no guard and no process (Z28).
  2. **Guards and check.** G5's check 3, then `check_live()`. Checks 1, 4 and 5 run again immediately before the `gc` process. That is what removes a planted `gc.recentObjectsHook` (MK6). Otherwise an outside force-move that svapna hasn't seen yet could leave no ref holding `last`, and `gc` could prune svapna's own history.
  3. **Refusals.** `gc` is refused with `notNow { reason }` unless the state is `ok` and the in-memory `pending` flag (S1) is clear.
  4. **Run.** The reader is stopped, then `git -c gc.writeCommitGraph=false gc --prune=2.weeks.ago` runs in Memory mode with its 60-second timeout. Reads that arrive meanwhile wait. The stop stays although `gc` succeeded with the session alive on 2.45.2 (M0-K K1.3): it costs a second a day and doesn't depend on one git version.
  5. **After.** The reader restarts. If `gc` was killed, K6's cleanup runs first. If `gc` exits with an error, memory stays `ok`, the reader restarts, and one diagnostics line holds the exit code and G10's head of stderr. Then H3's repair runs, if a rejected ref exists (MR29, MR35).

  M4 PR1 schedules it at most once a day while no task is open (P-S14). `live`, the kept refs and the rejected refs (X5) keep every trusted and every rejected commit reachable. Daily `gc` also keeps G5's walk cheap (9 files after it, 2,913 after 200 writes). No hook is needed to keep objects. Everything `gc` must keep is reachable from a ref, and objects reachable from refs under `refs/svapna/` that are not branches survive `gc --prune=now` (MK6). Commits are kept as follows:
  - Every trusted commit is an ancestor of `live`, because svapna's commits and acknowledge commits each take the current tip as parent, and `gc` runs only when `live` equals `last`.
  - An old tip off that line is under `refs/svapna/kept/<n>`.
  - A reverted commit is under `refs/svapna/rejected/<n>`.
  - A `pending` commit, which no ref names, can't exist while `gc` runs (step 3).

  Known gap, narrowed by H3 (M1-P5 (b), Paril 22 Dec): a damaged object below a rejected ref no longer stops `gc` for good. After the drop, `gc` can go on failing until the dropped commit and its files are two weeks old, since git also reads recent objects that no ref holds. These still make every `gc` fail, with memory `ok` and one line logged each time: damage below a kept ref or in `live`'s older history, which H3 never touches; a rejected commit too large to test in H3's time; and a `gc` that times out.
- **H2 Never while held or unavailable** (covered by H1's refusal).
- **H3 Repair after a failed `gc`** (M1-P5 (b); MR35). It is part of the same `gc()` call.
  1. **When.** Only when H1 step 4's process ended by itself with exit code 128, git's own fatal error. A `gc` that ended with another code, timed out, was killed, was refused, or failed a guard starts no repair. With no ref under `refs/svapna/rejected/`, there is nothing to do.
  2. **Lock.** `gc`'s exclusive lock is let go first. Steps 3 and 4 run under the lock shared, as `history` does, with G5's checks before each process. The shared lock is taken for step 3 and anew for each test, and let go between them, so a waiting write goes in between two tests (MR27) and waits for at most the one running test. Reads go on throughout, except those that queue behind such a write. Step 5 takes the lock exclusive.
  3. **What is read.** Under the shared lock, once: `live`'s id (E8), and every kept and rejected ref with its id. Only names that fit L3's `<n>` rule count. If the state isn't `ok` here, the repair ends.
  4. **The tests.** Each is one call, `git pack-objects --revs --stdout -q`, in Memory mode, with its output thrown away as it arrives and ids on stdin, one per line:
     - **Control:** `live`'s id and each kept ref's id. If it doesn't exit 0, the repair ends and no ref is dropped. Damage in trusted history is E2's and K8's to find, not this rule's.
     - **Each rejected ref,** in `<n>` order: its id, then `^<id>` for `live` and for each kept ref. So only what that ref alone holds is read. A ref whose commit is also below `live` or a kept ref gives an empty list and passes.
     - A rejected ref is **damaged** only when its call ended by itself with exit code 128, git's own fatal error, and the control passed. Any other code is logged and the ref is left alone, since a git ended from outside has another code. A call that timed out, was killed or cancelled, failed a guard, or couldn't start never counts as damage. Its ref is left alone and logged as not tested.
     - **Time.** 60 seconds for all the tests together, and each call has what is left. Refs not reached are left alone.
  5. **The drops.** Under the exclusive lock, after G5's check 3. If the state is no longer `ok`, or `pending` is set, nothing is dropped. All the drops share 50 seconds, so this hold stays within 60; a ref not reached is left for the next failed `gc`. For each damaged ref, one call: `git update-ref --no-deref -d refs/svapna/rejected/<n> <id>`, with the id the test used. git removes the name whether it is loose or in `packed-refs`, and refuses if it now holds another id. A refused or failed drop is logged, the ref is read again and logged as it is, and nothing is retried. A killed `update-ref` is followed by K6's cleanup. Kept refs and `live` are never dropped.
  6. **Once more.** If at least one ref was dropped, `gc` runs once more at once, from H1 step 1, with no second repair. Its result is what `gc()` returns. Otherwise `gc()` returns the first run's error. The second run can fail too: git also packs objects under two weeks old that no ref holds, and a cut one among them stops it. It then fails each day, with H1 step 5's line, until that file, and the dropped commit that names it, are two weeks old and git removes them. The prune age is never shortened for this, and svapna deletes no object file itself.
  7. **Crashes.** No record is written. A stop before step 5 changed nothing. Each drop stands alone, so a stop between two leaves the rest for the next failed `gc`. A stop after the drops leaves the next scheduled `gc` to succeed. A lock file left by a cut `update-ref` is K6's.
  8. **What is lost.** A dropped commit is no longer held. `gc` removes its objects once they are two weeks old, which for an older commit is the very next run. Until then the readable ones are still on disk. A task record that names it (N9) then reads as `unreadable`, as it already did for the damaged part.
  9. **Diagnostics** (D2), with no content: one line when the repair starts; one if the control fails, with the exit code and G10's head of stderr, and then none for the refs it left untested; one **before** each drop with the ref's name and commit id, and one after with the outcome; one for each ref not tested, with why; one at the end with the counts dropped, passed and not tested, and the second `gc`'s result. When the second `gc` fails after a drop, that line says housekeeping will work again once the damaged files are two weeks old.

## Policy (Y), PR3

- **Y1 Already covered.** Every L1 path is under svapna home. P2.1 R5 denies agent reads of them and makes agent writes always ask, and A1 O3 makes those writes a hard stop in Auto. No verdict-engine code changes, and A1's golden verdict files stay byte-identical.
- **Y2 Tests** (P-S25), in `crates/policy`:
  - `read_file` is denied for `memory.git\HEAD`, a node path under `memory.git`, `memory.state.json`, a file in `memory-tmp\`, and a file under `memory.broken-<time>\`.
  - `write_file` and `edit_file` to those paths ask with no Always allow offer, in Ask and Accept edits, and are hard stops in Auto.
  - These shell commands ask in every mode and are hard stops in Auto: `git -C ~/.svapna/memory.git commit ...`, `echo x > ~/.svapna/memory.state.json`, and `rm -rf ~/.svapna/memory-tmp`.

## Interfaces (I)

These are for M2, M3 and M4. `svapna-memory` depends on `svapna-store`, `svapna-policy` and the runner, never on `svapna-agent` (Q26, A17).

- **I1 Open.**
  - `MemoryRepo::open(home, runner, clock, hook, listener) -> MemoryRepo` returns at once and starts K on a worker. The listener is called once when K ends, with the first status, and then once for each change (MR16). Every other call, `status()` included, waits for K to end. It never fails: problems become `unavailable`. The threading is M1's (Z33).
  - `recheck(git?)` (S7). With a path, Memory mode and M2's resolver use that git from then on (MR17). The rest of svapna keeps its own.
- **I2 Status.**
  - `status() -> MemoryStatus { state, reason?, live: LiveRef, last?: CommitId, can_start_fresh }` (Z23; B1).
  - `on_change(listener)` fires once per state change with the new status. It is for listeners added after `open` (MR16).
- **I3 Reads.** Every read and `check_live()` takes a deadline and can be given up without harming the reader. If no answer is ready when the deadline passes, zero included, the call returns `notNow { reason: deadline }`, and the state doesn't change.
  - `trusted_commit() -> Option<CommitId>`: `live` when `ok`, `last` when `held`.
  - `read_tree(commit) -> Tree`.
  - `tree_view(commit) -> impl TreeView` (W5's view over one commit, read through E1 under E5's caps).
  - `read_node(commit, scope, id) -> NodeFile`.
  - `read_bench(commit, scope, id) -> NodeFile`.
  - `read_tombstones(commit, scope) -> Vec<Tombstone>`.
  - `read_blob(commit, path) -> CappedBytes`.
  - `history(commit, path, max) -> Vec<HistoryEntry>`, with a flag when the deadline cut it (E6).
  - `read_live() -> LiveRef` (`At`, `Absent`, `Foreign`; E8).
  - `check_live() -> MemoryStatus`.
  - `new_id(commit) -> NodeId`.
  - `new_root(scope) -> Vec<u8>`.
  - `Tombstone::for_node(node, deleted) -> Tombstone`, which M4 uses for a delete. M1 doesn't verify a digest; whether a delete's tombstone matches the node it removes is M2's check (Z32).
- **I4 Changes.**
  - `write(...) -> CommitId` (W2).
  - `acknowledge(shown: LiveRef, shown_last: Option<CommitId>, inputs: WriteInputs) -> CommitId` (X3).
  - `check_outside(shown: LiveRef, shown_last: Option<CommitId>, inputs: WriteInputs, deadline) -> Vec<Problem>` (X3a). It changes nothing.
  - `revert(shown: LiveRef, shown_last: Option<CommitId>) -> ()` (X4).
  - `start_fresh() -> ()` (B).
  - `gc() -> ()` (H1).
- **I5 Types.**
  - Format types, each parsing and serialising per F and T: `CommitId`, `NodeId`, `NodeFile`, `Tombstone`, `Kind`, `Scope`, `Author`, `Link`, `CodeRef`, `Evidence`, `Source`, `MemoryPath`.
  - Read results: `LiveRef`, `Tree` (with its unexpected entries and outline), `HistoryEntry` (with `outside` and `state`, E6).
  - Write types: `Change`, `ChangeSet`, `WriteInputs { values: RedactionValues, refs: Option<RefResults> }`, `Problem`.
  - Wire types are M4's.
- **I6 Hook.** The `CheckHook` trait and `TreeView` (W5), plus a `StubHook` for tests.
- **I7 Runner.** `GitMode::{Clone, Memory, Checkout { global_config }}` and the session form (G2), used by M2's resolver and by #187's fix.
- **I8 `MemoryReader`** (MR15). `check_live()` and I3's reads, and nothing else. It is what M3 and any code in `svapna-agent` holds. `MemoryRepo` is held only by the daemon's `MemoryHub`.

## Errors

`MemoryError` is returned by I3 and I4:

- **State:** `held { live: LiveRef, last? }`, `unavailable { reason }`, `notHeld`, `noLast`, `notNow { reason }`.
- **Races:** `staleBase { live }`, `staleAcknowledge { live: LiveRef }`.
- **Change sets:** `emptyChange`, `noChange`, `invalidChange { detail }`, `invalidPath { path }`, `notFound { path }`.
- **Files:** `notCanonical { path, offset? }`, `newerFormat { path }`, `tooLarge { path, what }`, `unreadable { what }`.
- **Checks:** `checkFailed { problems }`.
- **Lower layers:** `git(GitError)`, `io { path }`.

The mapping to protocol error codes is M4's.

## Records (D)

- **D1** M1 writes no chat or task record. The pinned commit and exposure records are M3's.
- **D2 Diagnostics** (P1.1 L5). One line each for:
  - every write, acknowledge, revert and state change;
  - every fresh start: the old state and reason, the new folder's name, and what was moved, or why no folder could be made;
  - every config rewrite (G5) or config change during a call (G6);
  - every `unreadable` from a broken object below a commit that isn't trusted: the commit id and the object id, no content (MR23);
  - every `gc`, lock cleanup and repair outcome.

  Each line gives the action, the commit ids, the state and the reason. For a `guardFailed` with `found`, it also gives the word and the path relative to `memory.git`, as an escaped string cut at 1,024 bytes. No line holds node, tombstone, diff or stderr content beyond G10's head of git's own messages.

## Not in M1

- The checks themselves: caps, the text rule, links, scope, secrets, code refs (M2).
- The code-ref resolver, staleness and when symbol checks run (M2; M0-K ruling 3 is in the plan). Only Checkout mode is here.
- The root slot, the memory tools, task pinning and exposure records (M3).
- These are M4's and M5's (P-S6): the protocol, start-up wiring and `recheck()` calls, `gc` scheduling, building change sets from app actions, setting `protected`, the acknowledge card and its diff, and the "Start memory fresh" and "Check again" buttons with the confirmation.
- Purging history and whole-commit restore. Paril decided Q22 (a) and Q23 (a) on 19 Dec, so V2.4 has neither (P-S21).
- Dream staging, the ledger, benches' movers, and scope narrowing (V2.5; R22 expects a format bump).
- Moving the project-identity probe to Checkout mode, with global config on (#187).

## Must nots

- **N1** G5's checks 1, 4 and 5 run before every process svapna starts on `memory.git`, and check 3 once per locked operation (G5). Reads through a running session are covered by E2's re-hash and by reading objects by id. No call on a checkout runs outside G8.
- **N2** No object is stored before the check hook passes (R3). The stored blobs and tree are verified against the checked bytes (W4 steps 8 and 10).
- **N3** `live` moves only by `update-ref --no-deref` with the expected old value, under the exclusive lock. The one exception is X4's removal of a foreign loose ref file (Z24).
- **N4** No reader sees a commit svapna did not write or the user did not acknowledge, except through E5's capped reads. History starts from the trusted commit.
- **N5** Nothing is ever checked out, and nothing is written into a user's repo or clone.
- **N6** No commit message or diagnostics line holds node text.
- **N7** No kept ref is deleted, and no rejected ref except by H3's repair (M1-P3; M1-P5 (b)). No set-aside memory is deleted (B7).
- **N8** A broken repo never crashes the daemon: every failure is a typed error, `held` or `unavailable`. A broken outside commit never takes away revert. Nor does it make memory unavailable, by a failed hash (MR23) or by killing the reader (MR28).

## Acceptance checks

All checks run in temporary svapna homes and fixture repos, with no model calls.

- **M1-A1 Runner move.**
  - Every existing test of the agent's git calls passes unmodified through the re-export.
  - `Clone` mode's arguments and environment are byte-identical to today's.
  - In Memory and Checkout modes, output past a cap kills the call with `outputTooLarge`. A Clone-mode call that writes more than 64 KiB of stderr, or more than 16 MiB of stdout, returns as it does today.
  - Memory and Checkout calls run with `LC_ALL=C`.
  - Memory mode starts the inner binary (G4) when present, and G9 checks that binary's version.
- **M1-A2 Guards.** Each G5 case is planted in turn and detected before any process starts, giving `unavailable { guardFailed }` with the check named, and for check 3 with what it found (G5):
  - `memory.git` as a file and as a junction;
  - `memory-tmp\` and `memory.state.json` each as a junction;
  - every P2.2 G4 item, plus `info/attributes`, `worktrees/` and `modules/`;
  - a non-empty `hooks/` and a non-empty `refs/replace/`;
  - a symbolic `HEAD` to another ref.

  Cases that don't refuse:
  - A changed `config` is replaced through a rename, not refused.
  - A `config` with another `objectformat` or an unknown extension gives `newerFormat` and is not rewritten.
  - A `config` changed during a call gives `guardFailed` afterwards.

  A planted `reference-transaction` hook never runs during a write. The M0-K K2 fixtures are reused, with the guard-off control showing the marker.
- **M1-A3 Checkout mode.**
  - Against M0-K K2's case (4) checkout, every Checkout-mode call form runs nothing planted, with `global_config: Off`.
  - K2's `ext::` plant with `GIT_NO_LAZY_FETCH` removed runs nothing, proving `GIT_ALLOW_PROTOCOL=none`. If the variable doesn't hold on Git for Windows, the per-scheme `-c` lines stand alone and the test proves them.
- **M1-A4 Version.** Git missing gives `gitMissing`, and a fake `git --version` of 2.45.1 gives `gitTooOld`. Neither makes another call.
- **M1-A5 Format.**
  - **Golden bytes** for a node with every key, a node with only required keys, a tombstone, and `new_root` for each scope.
  - **Round trip** is identity.
  - **A node at M2's largest size,** in multi-byte text, parses.
  - **Refused, each with the right error:**
    - encoding: a BOM, a CR, a literal Cc character, a file of 64 KiB plus one byte;
    - keys: a missing required key, an unknown key, a duplicate key, keys out of order, evidence keys out of order;
    - layout: a blank line (also before or between evidence tables), trailing spaces;
    - values: a TOML datetime, a timestamp with fractional seconds, a multi-line string, a `kind` outside Q5 (d);
    - `v = 2`, which gives `newerFormat` even when other rules also fail;
    - an id with `i`, `l`, `o` or `u`, `id = "root"` outside `root.md`, a `root.md` with other F10 values;
    - `model` on a user node;
    - a body starting `+++`, a body without its final LF;
    - a tombstone with an empty or repeated `reason`.
- **M1-A6 Paths.**
  - Each L2 form is accepted, and so is the empty root tree.
  - Refused: `user/nodes/x.txt`, `projects/<non-uuid>/root.md`, `Projects/...`, `user/nodes/<id>.md/` as a tree, a five-component path, a symlink entry, an executable entry, a submodule entry.
- **M1-A7 Writes.**
  - **One commit each,** with C's exact message: a create with its parent (and the scope's first root), a delete with its inbound links and tombstone, a restore with its parent and tombstone removal (with a derived `Svapna-Restore`), a restore of an older version of a live node (one `Svapna-Restore` line for that node, none for a parent; MR14), and a relink.
  - **Refused, storing nothing:** an empty set, a set that changes nothing (`noChange`), a repeated path, a removal of a missing path (`notFound`), a stale base (`staleBase`), a held or unavailable state, a hook problem, a `restore` that removes no tombstone and puts two nodes or none (`invalidChange`; MR19).
  - **A hook refusal** leaves no new object in the repo, counted before and after.
  - **A fake git** that prints a blob id other than svapna's own fails the write, and so does a written tree that differs from the candidate.
  - **Two writes at once** are serialised.
  - **Readers behind a writer.** With one long read holding the lock and a write waiting, a new read with a short deadline returns `notNow { reason: deadline }`, and one with a long deadline is answered after the write, from the new commit. A read that reads `live` inside itself completes while a write waits.
  - **Golden commit ids** hold in CI.
- **M1-A8 Crash cuts.**
  - The process is killed after each W4 step from 8 to 13. On restart K7 gives one of: `last` unchanged with stray objects, `pending` finished, or the ref update redone.
  - A simulated lost ref update (`live` at the base, `pending` recorded) is redone, not held (R10).
  - A `pending` commit that fails the probe (hook, parent or a missing object) is cleared, not applied, and memory doesn't become unavailable.
  - Step 12 timing out with the ref moved goes on to `last`. Timing out with the ref not moved returns the error with `pending` cleared.
  - A failed step 11 refuses with nothing moved.
  - A cut inside acknowledge after X3 step 8 (`pending` recorded, ref not moved) stays held, with `pending` cleared. A cut after step 9 (ref moved) is finished by K7 to `ok` (Z1).
  - Cuts between each K4 step end in either a fresh first start or the adopted first commit, never a hold or `repoMissing`.
- **M1-A9 Start-up.**
  - A fresh home with no `memory-tmp\` starts `ok`.
  - First start makes the repo, the empty first commit and the state file.
  - No repo plus a state file gives `repoMissing`, whether the file is usable or damaged. With `v = 2` it gives `newerFormat`.
  - A damaged state file with a repo whose `live` holds content gives `held` with no `last`.
  - A repo with a state file of `v: 2` gives `unavailable { newerFormat }` naming the state file; the file's bytes are unchanged; acknowledge and revert are refused with `unavailable`; `can_start_fresh` is true, and after `start_fresh()` the `v: 2` file is in `memory.broken-*` byte for byte.
  - A trusted commit holding a symlink, a file at `user/notes.txt` and a file with mode `100755` gives `startCheckFailed` with three `invalidPath` problems, and the hook ran once.
  - Stale `live.lock`, other `refs/**.lock`, `packed-refs.lock`, `packed-refs.new`, `gc.pid` and `gc.pid.lock` are removed, and a write, `pack-refs` and `gc` then succeed.
  - A `live` equal to `last` that fails the start check gives `startCheckFailed`, with parse errors listed. A newer `v` in the trusted commit gives `newerFormat`.
  - `recheck()` after the fault is removed gives `ok` without a restart. After `gitMissing`, `recheck` with a git path gives `ok` (MR17).
  - The listener given to `open` gets the first status once, when K ends, and none before it (MR16).
- **M1-A10 Outside changes.**
  - **Held.** An outside commit on `live` is `held` at start, at write and at `check_live`. Reads use `last`, and writes are refused.
  - **Stale acknowledge.** `acknowledge` with another commit gives `staleAcknowledge`. So do `acknowledge`, `revert` and `check_outside` with another `last` (MR13).
  - **Checking only.** `check_outside` returns the problems the acknowledge would, leaves no new object, ref or state, and doesn't hold up a `check_live()` made while it runs. Given up at its deadline, it leaves the reader working (MR12).
  - **Failing commit.** An outside commit that fails the hook stays held after acknowledge. `revert` then restores `last` and keeps the rejected commit under `refs/svapna/rejected/1`, and a repeated revert reuses that ref.
  - **After a revert,** a read at the rejected commit whose blob was replaced gives `unreadable`, memory stays `ok`, and one diagnostics line names the object.
  - **Passing acknowledge.** It writes the acknowledge commit with both trailers and the right `Svapna-Project` lines.
  - **Non-fast-forward.** An acknowledge keeps the old `last` under `refs/svapna/kept/1`.
  - **Broken `live`.** `live` deleted, symbolic, at a missing object, at a tampered object, or at a tag: each stays held and can be reverted.
  - **Moves while held.** A second outside move while held updates the state. `live` back at `last` gives `ok`.
  - **No `last`.** Held with no `last` reads empty, can be acknowledged with no `Svapna-Outside-From`, and refuses revert with `noLast`.
  - **History.** `history` while held lists nothing from the outside commits.
  - **Hostile commit.** M0-K K2's hostile outside commit (a huge blob, a huge commit message, a huge tree object, 50,000 files, `..` paths, files outside L2) gives `tooLarge` or the outline within E5's caps. No allocation exceeds the per-object limits, and nothing is written outside the repo.
- **M1-A11 Reads.**
  - A replaced loose object (well formed, other bytes) is caught by E2: `corruptObject` in the trusted commit, `unreadable` in an outside one.
  - A reader killed once is restarted and the read retried; killed three times in 60 seconds, it gives `readerFailed`.
  - A cut-short object below an outside commit at `live`, and below a reverted one: five reads in a row each give `unreadable`, memory stays `held` (or `ok`), revert still works, and each read starts at most two sessions (its own, and one for the retry). The same object below the trusted commit gives `corruptObject`. Two deaths on an untrusted commit followed by one on the trusted commit, inside 60 seconds, don't give `readerFailed`.
  - A request over 10 seconds restarts the reader.
  - A read and a `check_live()` given up at their deadline, during K and during `gc`, leave the reader working for the next read. With a deadline of zero, each answers at once or returns `notNow`.
  - `read_live()`: a loose ref wins over `packed-refs`; after a move followed by `pack-refs` it returns the new tip in every one of 100 runs; a sharing violation and a transient `Absent` are read again; a symbolic ref, other content and a tag give `Foreign`. A task open starts no git process.
  - A trusted object reported `missing` is retried once on a restarted session, then gives `corruptObject`.
  - `history` returns at most 200 entries and marks an acknowledged outside range `outside`. Each `state` is right, with a removed file and one oversized outside version in the same history (MR18). An entry whose commit is over E5's cap has no time and no trailers (MR20).
- **M1-A12 Housekeeping.**
  - `gc` beside 200 reads loses no read; the reader stops and restarts.
  - `gc` after a cut write leaves `fsck --strict` clean, with every kept and rejected ref reachable.
  - `gc` is refused with `notNow` while `pending`, held or unavailable, and after an unseen outside move (found by H1's `check_live()`).
  - A killed `gc`, a killed `pack-refs` and a killed `update-ref` leave no lock and no `packed-refs.new` behind, and the next `gc` succeeds.
  - With a missing blob or a missing tree below a rejected ref, each in turn: the first `gc` fails, that ref is dropped, the second `gc` succeeds and `gc()` returns `Ok`. A healthy rejected ref beside it, and every kept ref, are still there and readable. The log holds the dropped ref's name and commit id, written before the drop.
  - With a cut blob, a cut tree or a cut commit, each in turn, written less than two weeks ago: the ref is dropped, the second `gc` fails, `gc()` returns its error and memory stays `ok`. The next `gc()` fails again, drops nothing more, and leaves the damaged file's modified time as it was. With the times of all the dropped commit's own objects set back 15 days, `gc()` succeeds, the file is gone, and no repair runs after it.
  - The same cut objects written more than two weeks ago: the ref is dropped and the second `gc` succeeds.
  - The same object also below `live`, or below a kept ref: nothing is dropped, `gc()` returns the error, and memory stays `ok`.
  - A rejected ref whose commit was later accepted (it is below `live`): never dropped.
  - A test that hangs, is killed or is cancelled, and a control that hangs: nothing is dropped. A `gc` that times out starts no repair.
  - A rejected ref moved to another id between the test and the drop: not dropped. A dropped ref that was loose, and one that was only in `packed-refs`: both gone, and `read_live()` still returns `live`.
  - A stop after each drop in turn (the fake runner's steps): the next `gc()` drops the rest and succeeds. No `pending` record is ever written by the repair.
  - While a test runs, a read completes. A write that arrives during a test completes after that test and before the next one starts. No exclusive hold lasts over 60 seconds, the drops' included.
  - A test that ends with a code other than 128 drops nothing.
  - Neither new form runs a planted program or leaves a file: both against M0-K K2's planted-config fixture, no marker; `memory.git` holds no new pack after a test.
  - A `gc.recentObjectsHook` planted in `memory.git\config` is removed by G5's rewrite before `gc`, and no marker appears. No call passes `gc.recentObjectsHook`. After `gc --prune=now` in a test fixture, every commit under `refs/svapna/kept/` and `refs/svapna/rejected/` is still readable (MK6).
- **M1-A14 Write time.** A 3-file write within 2 seconds in tests, best of five; the 400 ms (Dev Drive) and 600 ms (NTFS) targets are reported, not asserted (W6).
- **M1-A13 Policy.** Y2's cases.
- **M1-A15 Starting fresh.**
  - Offered for every `unavailable` reason except `gitMissing` and `gitTooOld`, and for `held` with no `last`. Refused with `notNow` in every other state, with nothing changed.
  - The three items arrive in the new folder byte-identical, and memory is `ok` and empty. With only some of them present, those are moved.
  - `memory.git` as a junction is moved as a junction, and its target is untouched.
  - A second fresh start in the same second gets its own folder.
  - A refused rename of each item in turn gives `io`, deletes nothing, and a second call moves the rest (Z34).
  - A cut after each B3 step needs no new repair step, and every moved byte is still there. Before any move (steps 1 to 3), the next start finds the state from before the call, and an empty `memory.broken-*` folder may remain. With the repo moved and the state file left, it is `repoMissing`, or `newerFormat` when that file's `v` is above 1 (K3). With both moved, it is a first start: `ok` and empty. The button is offered again whenever the result isn't `ok`.
  - A read at an old commit gives `unreadable`, and memory stays `ok`, also when that commit's tree was cached before the fresh start. A tampered commit object, and a missing file below a commit that exists, give `unreadable` when that commit isn't trusted, and memory stays `ok`; the same faults below the trusted commit give `corruptObject`.
  - After the next start, the set-aside folder is unchanged.

## Contradictions and gaps in the sources

- **R1 against A8.** R1 says the config is rewritten before every call; A8 says compare first and rewrite only on a mismatch. G5 follows A8, as the deep dive's status line says: an A item wins. R1's "every call" now holds for checks 1, 4 and 5; check 3 runs once per locked operation (G5; M0-K ruling 2, which replaces the reviewer's earlier rejection).
- **P-S16's "optional resolver".** P-S16 also says no checkout git runs under the write lock and that write-time results are gathered first. W5 reads "resolver" as results gathered before the lock, so M1 never calls a resolver.
- **Key case.** The deep dive's node example uses snake_case. F4 uses camelCase, by svapna's other TOML files; the reviewer confirmed the example was not a decision.
- **Evidence hash.** The deep dive's example has 12 hex characters, from the dream spike. F5 takes 64 opaque hex characters and leaves what is hashed to V2.5.
- **P2.2 G4** is written for a clone's `.git` with a work tree. G5 applies its list to a bare repo and adds entries. Each addition only adds a stop.
- **"Empty first commit"** (A10) **and "the first `root.md` on top of it"** (P-S20). K4 makes the empty commit. A scope's `root.md` appears with the first create in that scope (W1).
- **Durability.** Deep dive section 15 wrote `core.fsync=committed`. R10 corrected it to `committed,reference`, and G4 follows R10.
- **Revert writes no commit.** Q20 says revert "puts `live` back". X4 moves the ref only, so no new commit has to be trusted (reviewer-confirmed). Section 10's action list has no `revert`.
- **PR count.** The plan had three M1 PRs; this spec has four, the split Fable suggested.

## For Paril

**M1-P4. Leaving the unavailable state: decided, (a)** (Paril, 19 Dec). The rules are B1 to B7 and S7. Kept here with its options:
- *Part of svapna:* the Memory View and the memory repo in svapna home.
- *Why it came up:* R12 decided that a missing, damaged or newer-format repo makes memory unavailable and that the Memory View says why. Nothing decided gives the user a way back. `recheck()` (S7) clears passing faults, but a repo that is really broken stays unavailable. There is a second stuck case: memory held with no recorded commit, where the outside content fails the check and there is nothing to revert to (S4).
- *Options:*
  - (a) A Memory View action, "Start memory fresh", behind a confirmation that says all memory will be set aside. It moves the repo, the state file and the temporary folder into a new `memory.broken-<time>\` in svapna home and starts a new empty memory. Plus a "Check again" button that calls `recheck()`.
  - (b) "Check again" only. A broken repo is repaired or removed by hand.
  - (c) Nothing in V2.4: restart the daemon, or fix the folder by hand.
  - (d) Start fresh automatically. No step for the user, but a downgrade would set newer memory aside without asking.
- *Decided: (a),* with Fable's terms (AG12, Z34): offered for every unavailable reason except missing or old git, and for held with no `last`; called only from the app; rename-only; the damaged memory is moved to a folder and never deleted.
- *Two effects:* the set-aside folder keeps its text, the same exposure as Q22, and svapna home gains one new folder name.

**Q22, decided (a)** (Paril, 19 Dec): a deleted memory's text stays in the history. A reverted outside commit also stays in the repo, under `refs/svapna/rejected/<n>`, unless it is damaged and H3 dropped it. Any later "delete forever" must cover the kept and rejected refs (Fable, M1-P3 ruling), and the `memory.broken-*` folders (B7).

## Settled by the reviewer

### Rulings on the planner's items (Fable 18 Dec; Paril may veto)

- **M1-P1 The evidence `source` list: (a).** `userTyped`, `userPasted`, `repo`, `toolOutput`, the provenance kinds architecture section 6 and N7 already name. V2.5 changes the list with its format bump (F5).
- **M1-P2 The repo's object format: (a) SHA-256, final.** M0-K showed it works end to end on Git for Windows 2.45.2, G9's minimum (L3, L4, L5, E2).
- **M1-P3 How long kept refs live: (a) keep them all in V2.4.** Q20 decided the rejected commit is kept. The purge concern is Q22's (X5, N7; the Q22 line under For Paril).

### Fable's findings (Fable 18 Dec; Paril may veto)

- **V1 Unknown `update-ref` outcome:** re-read `live` after a failed step 12; a failed `pending` write refuses (W4).
- **V2 Acknowledge's crash record:** `pending` on acknowledge; K7 redoes only when `base == last`; K7 checks the parent; revert's ref is idempotent; every `update-ref` has `--no-deref` and an old value (X3, X4, K7).
- **V3 Held with no `last`:** defined, any state file without a repo is `repoMissing`, and an interrupted first start is finished (S3, S4, K3).
- **V4 A broken outside commit stays held:** revert is kept; a deleted or symbolic `live` is handled; moves while held are tracked (E2, S4, X1).
- **V5 History from the trusted commit:** `GIT_LITERAL_PATHSPECS`; caps on every read (E5, E6, G4).
- **V6 Stored bytes equal checked bytes:** `--no-filters`, one batch call, svapna's own blob ids, the tree read back, `ignorecase = false`, extra G5 paths, `core.attributesFile`, `GIT_ATTR_NOSYSTEM`, a random temporary folder (W4, L4, G4, G5).
- **V7 Config swaps:** `gc.recentObjectsHook`, settled by MK6 as no override and G5's rewrite before `gc`, `--no-pager`, the compare after each call. K2's report lists each subcommand's process-starting keys (G4, G6).
- **V8 Killed calls:** lock cleanup after a killed call, kill-on-close jobs stated, `gc` at 60 seconds, a per-request reader limit (K6, G3, G4, G7, H1).
- **V9 The session form and N1's wording** (G2, G7, N1).
- **V10 Checkout mode's global-config parameter:** a neutral working folder (G8).
- **V11 F1 at 64 KiB** (F1).
- **V12 Bytes M1 owns:** root values and `new_root`, `new_id`, commit dates as `@<s> +0000`, the opaque evidence hash (F3, F5, F10, G4).
- **V13 `recheck()`:** S5's phrase removed (S5, S7).
- **V14 Confirmed defaults:** the runner's home and `Cancel` trait, F2's canonical form, camelCase keys, the 64-hex hash, E3's three deaths, E5's numbers, W6's six processes (K1 measures), revert writing no commit, G5's additions.
- **V15 Added acceptance checks** (M1-A5, A7 to A10, A12).
- **V16 Notes applied:** K7's redo stated as inside P-R1; acknowledge takes code-ref results gathered before the lock; `noChange`; any ancestry-test failure keeps `last` (K7, X3, W1).

### Antigravity's findings, triaged by Fable (Antigravity finding, Fable 18 Dec; Paril may veto)

- **AG1** Optional `last` in the state file, status and errors; K8 skips its check with no `last`; an acknowledge with no `last` has no `Svapna-Outside-From`, and V2.5 treats its whole ancestry as outside; a state file with no repo and `v` above 1 gives `newerFormat` (S1, S3, K3, K8, X3, X6).
- **AG2** The hook takes a `TreeView` that yields bytes and parsed records, and its base is optional (W5).
- **AG3** `history(commit, path, max)`; an `outside` mark; messages read under the commit cap (E6).
- **AG4** G5 and a fresh `live` read at the top of acknowledge and revert; first start through a renamed init folder; K7's check is a probe that never makes memory unavailable (X3, X4, K4, K7).
- **AG5** `check_live()` before `gc`; `notNow { reason }`; the in-memory `pending` flag (H1, S1).
- **AG6** A shared and exclusive repo-access lock; the config replaced by a rename; no rewrite of a newer config; the reader's start point; `git init` exempt from checks 3 to 5 with a checked template folder (W3, G5, E1, L5).
- **AG7** K2 creates `memory-tmp\`; `memory.git` a real folder (K2, G5). The check that svapna home's parent is not a reparse point was withdrawn by Z14. Its quoted `<H>` and Checkout-mode `<H>` check fell away with `NUL` (M0-K ruling 5).
- **AG8** One `--index-info` call for puts and removals; `notFound` on a missing removal; the temporary folder removed on every exit (W4, W1).
- **AG9** Fixed stdin bytes for one-shot calls; `LC_ALL=C`; output caps; a 10-second Checkout limit; the version held per runner (G2, G3, G8, G9).
- **AG10** Size caps on commit and tree objects; per-object allocation limits; the depth defined; a per-read budget; the tree's unexpected entries and outline; `read_blob`; no bench in `read_node`; `newerFormat` at acknowledge stays held (E4, E5, X3).
- **AG11** `v` read first; tombstone encoding, `digest`, `evidence` order and `reason` rules; the parser given the path; `model` refused on user nodes; no blank lines around evidence; optional `offset`; exact timestamps; trailer derivation; `write` refusing `init` and `acknowledge` (F1 to F5, T1, C2, W2).
- **AG12** Separate `kept` and `rejected` namespaces; the zero id's width (64 zeros); M1-P4's rename-only rule, in force since Paril took (a) (L3, X4, B4).
- **AG13** Restart and retry once in E3, with no corrupt-object clause; the raw ref compare with nothing peeled; `startCheckFailed` carries parse errors; `tooLarge` carries the path; the full type list (E1, E3, S3, I).
- **Rejected, then replaced:** running G5 once per locked operation. Fable first rejected it, then M0-K's guard cost brought it back: check 3 now runs once per locked operation (M0-K ruling 2).
- **Rejected:** that G3's three variables break M1-A1. P2.2 G1 already sets them on every call.

### M0-K rulings (Fable 18 Dec, on `v24-k\REPORT.md`; Paril may veto)

- **MK1 svapna reads `live` itself.** It reads the ref files under the shared lock, with retries, and the session reads by id only. No git process runs at task open. Two correctness fails drove this: the session served a stale tip after `packed-refs` was rewritten, and `rev-parse` saw a transient `missing` (E1, E2, E8, K6, X1).
- **MK2 G5's walk once per locked operation.** Also: the inner git binary for Memory mode, the write target of 400 ms on a Dev Drive and 600 ms on NTFS, `gc.writeCommitGraph=false`, and K run off the start path (G4, G5, W6, H1, K).
- **MK3 Symbol checks per open node only,** with an in-memory cache. That is M2's rule, written in the plan.
- **MK4 Protocol settings.** Per-scheme protocol overrides and `GIT_ALLOW_PROTOCOL=none` in both modes. No owner check in Checkout mode, and `refused` is gone (G4, G8, G10, M1-A3).
- **MK5 The placeholders, filled.** `NUL` as the hooks path, with G5 check 2 dropped. The guard cost settled by MK2. No ref reads through the session (MK1). 6 processes per write. SHA-256 final, with the zero id 64 zeros (G4, G5, L3, L4, E1, W6).
- **MK6 No `gc.recentObjectsHook`, and G5 before every `gc`** (follow-up check, `v24-k\REPORT.md` "Follow-up: gc.recentObjectsHook", `k1\recent_hook.py`, git 2.45.2.windows.1, E: and C:).
  - Objects reachable from non-branch refs under `refs/svapna/` survive `gc --prune=now` (case A), so M1 needs no hook.
  - A `-c` value adds to a planted hook rather than replacing it (case G).
  - An empty override still runs the planted hook and makes `gc` fail (cases E, F and H).
  - Only G5's config rewrite stops a planted hook (case C), so G5 runs before every `gc` (G4, H1, M1-A12).
  - This unblocks PR4.
- **For issue #187, noted.** The spike's K2 findings for the checkout call forms went to the issue's fix (Paril, 18 Dec).

### The test agent's questions (Fable 18 Dec, `fable-m1-testq.md`, on tests doc 062cbd3; Paril may veto)

- **Z1** A cut after acknowledge's ref move is finished by K7 to `ok`; a cut before it stays held (M1-A8).
- **Z2** A failed `last` write is finished by K7 after a restart; only an unreadable state file gives `held` (S6).
- **Z3** `missing` for `live`'s id is retried on a restarted session. Still missing: `corruptObject` if the id is `last`, else `Foreign` (E8).
- **Z4** A sharing violation on the last read returns `io`, with the state unchanged; operations refuse with `io` (E8).
- **Z5** A `packed-refs` over 1 MiB or unparseable gives `Foreign` (E8).
- **Z6** A retried read that dies again fails by its kind. Both deaths count when the read is one E3 counts; deaths on a commit that isn't trusted don't (E3, MR28).
- **Z7** E3's window is strictly less than 60 seconds from the first death (E3).
- **Z8** What E5's 64 MiB budget counts (E5).
- **Z9** The caps are for one-shot calls in Memory and Checkout modes; a session's stderr keeps its last 64 KiB (G3, G7, MR21).
- **Z10** The version is checked per binary path; Memory mode falls back to the located path (G9).
- **Z11** `notAllowed` for any other Checkout subcommand (G8, G10).
- **Z12** A `config` that is missing or isn't a regular single-link file gives `guardFailed { check: 5 }`, with nothing written (G5).
- **Z13** A lower or unreadable `repositoryformatversion` is rewritten; only a higher one is `newerFormat` (G5).
- **Z14** svapna home may be a link. This withdraws the parent check accepted from Antigravity (AG7) (K2).
- **Z15** Leftover init folders are removed without following links (K2).
- **Z16** svapna makes the template folder; if it fails its check, `guardFailed { check: "template" }` (L5).
- **Z17** A header `id` must equal the file name's stem (F3, F9).
- **Z18** `v` is found by a header scan; a `v = 1` file has it first (F1).
- **Z19** Impossible dates and times are refused (F4, F5).
- **Z20** Evidence `project` is a lowercase-UUID project id (F5).
- **Z21** Over 1,000 changes, and `write` with `init` or `acknowledge`, are `invalidChange` (W1, W2).
- **Z22** At most 6 processes; `hash-object` is skipped with no `Put` (W6).
- **Z23** `live` and `shown` are `LiveRef` values, and how they compare (I2, I4, X3, X4).
- **Z24** Revert's old value for each `LiveRef`, including removing a foreign loose file, and N3's one exception (X4, N3).
- **Z25** Acknowledge with an absent or foreign `live` is `unreadable { what: live }` (X3).
- **Z26** Acknowledge lists every parse failure beside the hook's problems; `newerFormat` alone (X3).
- **Z27** Kept and rejected numbering ignores odd names, and an existing ref at the commit is reused (X3, X5).
- **Z28** `gc` while unavailable returns `notNow` at once (H1, S5).
- **Z29** The in-memory `pending` flag clears only on a successful write (S1).
- **Z30** At K8, a newer `v` wins over every other failure (K8).
- **Z31** `config` is held open with read sharing only from the compare until the guarded process exits (G5; confirmed by M0-K follow-up 2). If git can't read it under that handle, the remaining risk goes to Paril, with housekeeping that never prunes as the alternative.
- **Z32** `Tombstone::for_node`; digest matching is M2's (I3).
- **Z33** `open` returns at once and other calls wait for K (I1).
- **Z34** Followed M1-P4, which Paril decided as (a) on 19 Dec: how "Start memory fresh" handles a refused rename (B5).
- **Z35** `history` takes a `MemoryPath`; anything else is `invalidPath` (E6).
- **Z36** `"v":1.0` in the state file is not usable (S2).
- **Z37** A sharing violation opening `config`'s handle is retried up to 3 times, 50 ms apart, then gives `guardFailed { check: 5 }` with no process started (G5; test agent's Q37, Fable 18 Dec). Since 29 Dec 2026 every look of G5 and G6 at a file or folder is tried again like this, after "access denied" and a locked part of a file (33) too, and each try reads anew (Paril, issue 349). What stays refused is logged with Windows' error code and the file's path inside `memory.git`; a path beside it isn't named.

### From the M2 and M3 review (Fable 19 Dec, `fable-m2m3.md`; Paril may veto)

- **MR1** B1 to B6 confirmed; a fresh start also drops the tree cache, the `last` held in memory and the `pending` flag (S-6; B3).
- **MR2** B7's rule on a missing commit confirmed (S-7; B7, E2). Its edge on objects below an older commit is replaced by MR23.
- **MR3** M1-A15's cut cases and B6's `newerFormat` case (S-8; test agent's Q38).
- **MR4** Every read and `check_live()` takes a deadline (Antigravity finding AG-M3-3; I3, E3, K).
- **MR5** What E5's 64 MiB budget applies to (shared note N1; E5).
- **MR6** `unreadable { what }` is M1's error. M2's problem code of the same name carries a path (S-5).
- **MR7** A read or `check_live()` whose deadline passes returns `notNow { reason: deadline }` (I3). This answers the test agent's Q39.
- **MR8** At an acknowledge, the `TreeView` lists a file that failed to parse with its path and no record (M2 tests Q3; W5).
- **MR9** The check hook runs once over the whole tree, at the start check and at an acknowledge (M2 tests Q3; K8, X3).
- **MR10** No change to F4: `to` is a `NodeId`, which holds `root`, and M2 refuses the link (M2 tests Q4; F4).
- **MR11** The start check runs the hook even when a file fails to parse (M1 tests Q40; K8, W5).

### From the M4 and M5 review (Fable 19 Dec, `fable-m4m5.md`; Paril may veto)

- **MR12** `check_outside`: what an acknowledge would be refused for, without accepting, under the shared lock (S-1; X3a, W3, I4).
- **MR13** `acknowledge`, `revert` and `check_outside` also compare the `last` the user was shown (S-2; X3, X4).
- **MR14** `Svapna-Restore` is on every restore commit, as deep dive section 9 says. `v = 1` isn't frozen yet (P-S5), so no stored data changes (S-3; C2).
- **MR15** `MemoryReader`, a handle that can only read, for M3 and the agent (S-4; I8).
- **MR16** `open` takes the listener, so no change is missed (S-5; I1, I2).
- **MR17** `recheck` can be given the git to use from then on, for memory and M2's resolver only (M4's item 2; M4-13; I1).
- **MR18** A `HistoryEntry` has a `state` (M4's item 3; E6, I5). From M4-11: a version that can't be read within E5's limits is `unreadable`, and a deadline returns the entries read so far. Fable's text puts those two in M4; M1's `history` has to allow them, and he hasn't seen that wording.

### From the test agent's questions (Fable 19 Dec, `fable-m4m5-testq.md`; Paril may veto)

- **MR19** A `restore` that removes no tombstone puts exactly one node, or it is `invalidChange`. C2's line stands as MR14 wrote it (M1 tests Q41; W2).
- **MR20** An entry whose commit can't be read has an id and a `state`, and no time or trailers (M1 tests Q42; E6).

### From the PR1 coder's questions (Fable 22 Dec, `fable-m1a.md`; Paril may veto)

- **MR21** Clone mode has no output cap. G3's caps apply to Memory and Checkout modes only, since G1 and G2 keep every existing call as it is (G3, G10, M1-A1).
- **MR22** A missing `config` is `guardFailed { check: 5 }`; it is never written again (G5).

### From the PR2 to PR4 coder's questions (Fable 22 Dec, `fable-m1cd.md` and `fable-m1d.md`; Paril may veto)

- **MR23** `corruptObject` is for a read of the trusted commit only. A broken object met while reading any other commit is `unreadable`, the state stays, and one diagnostics line records it (E2, E3, B7, D2).
- **MR24** `read_live()` verifies a commit it hasn't seen (size, then content and re-hash): two session requests, then one (E8).
- **MR25** A state file with `v` above 1 gives `newerFormat` whether or not the repo exists, and is never written over (K3, S2).
- **MR26** At the start check, each entry outside L2 in the trusted commit is an `invalidPath` problem in `startCheckFailed` (K8, L2).
- **MR27** Waiting writers go ahead of new readers, and the repo-access lock is taken once per call (W3).
- **MR28** Only deaths on the trusted commit, on svapna's own read-backs and probes, or with no read in flight count toward `readerFailed` (E3, Z6, N8).
- **MR29** A failed `gc` leaves memory `ok` and is logged. Nothing but H3's repair follows it before the next scheduled run (H1).
- **MR30** K6 also removes `packed-refs.new` (K6).
- **MR32** A check that was given up says so, with the read's own error (X3a).
- **MR33** `tree_view(commit)` gives M4 the view that W5's hook gets, over one commit and with no lock held between its reads. M4 builds M2's `new_refs` and its own change sets from it (I3, W5; M4 WR3, OC5).
- **MR35** After a `gc` that exits with an error, each rejected ref is tested, and those whose commit can't be read whole are dropped; then `gc` runs once more. Kept refs and `live` are never dropped, and a slow or cancelled test drops nothing (H3; M1-P5 (b), Paril 22 Dec).
- **MR36** `read_tree` of a commit that isn't trusted lists an unreadable file with no size; the trusted commit is unchanged (E2, E4; M4 OC1).
- **MR37** K6 also removes `gc.pid.lock` (K6).

### Carried from earlier reviews (on Paril's veto list)

| Item | Where |
|---|---|
| R1 (guards on every call; G4's whole list per P-S1) | G5 |
| R3 (check before any object is stored) | W4, N2 |
| R9 (`live` compared at task open) | X1 |
| R10 (`core.fsync=committed,reference`; redo a lost ref update) | G4, K7 |
| R11 (state file failure fails safe) | S6 |
| R12 (newer format gives unavailable) | F1, S3, K8 |
| R13 (kept ref on a non-fast-forward acknowledge) | X3 |
| R14 (pinned commit; M3's) | I3 |
| R20 (writes carry their base) | W2, W4 |
| R22 (scope narrowing needs a format bump) | Not in M1 |
| A2 (links, temporary index files, the `NUL` hooks path) | G4, G5, W4 |
| A4 (acknowledge names the commit) | X3 |
| A5 (no writes while held or unavailable) | S4, W4 |
| A6 (acknowledge writes svapna's commit; trust range) | X3, X6 |
| A7 (repair order) | K6, K7, W4 |
| A8 (compare before rewrite, under the lock) | G5 |
| A9 (reader lifecycle) | E3, H1 |
| A10 (first start, repo missing, start check) | K3, K4, K8 |
| A14 (layout, ids, root rules) | L2, F3, F10 |
| A15 (`protected` means the text) | W7, F10 |
| A16 (user-scope deletes update linking parents) | W1 |
| A17 (crate dependencies; values over the whole file) | I, K8 |
| A18 (pinned formats, identity, trailers) | F, T, C, G4 |
| P-S1 (K2 cases, capped reads, G4's whole list) | G5, E5, M1-A2, M1-A10 |
| P-S3 (re-hash on read; the task-open read starts no git process, now by E8; stale lock removal) | E1, E2, E8, K6 |
| P-S4 (runner moves first with a re-export) | G1 |
| P-S5 (`codeRefs` in A18's shape, confirmed by Q10 and Q11 on 19 Dec; `v = 1` frozen at the first release that can write a node) | F6 |
| P-S6 (the card's diff is M4's) | X2 |
| P-S7 (M4 PR1 wires start-up) | K |
| P-S8 (git missing or too old) | G9 |
| P-S12 (hardened checkout mode in M1 PR1) | G8 |
| P-S14 (the lock in `svapna-memory`; M4 schedules `gc`) | W3, H1 |
| P-S16 (the hook's inputs; no checkout git under the lock) | W3, W5 |
| P-S18 (reads serve the acknowledged commit while held) | S4 |
| P-S19 (`gc` rules; refs spelled in full) | H1, L3 |
| P-S20 (change-set writes) | W1 |
| P-S21 (Q22 and Q23 wording) | Not in M1 |
| P-S24 (redaction values per write; none at start) | W5, K8 |
| P-S25 (policy tests for the memory paths) | Y2 |
