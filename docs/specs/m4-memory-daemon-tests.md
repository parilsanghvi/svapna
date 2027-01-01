# M4 the daemon and protocol for the Memory View: test cases (written from the spec, before any code)

Test agent, 19 Dec. Source: `docs/specs/m4-memory-daemon.md`, first at aabfc26 and aligned to e9103e1 (Paril's answers of 19 Dec on M4-P1 to M4-P3, each (a)), on branch `claude/project-thread-axxeo8-m4spec` (worktree `E:\svapna-scratch\v2-m4`), with its "Settled by the reviewer", "Contradictions and gaps" and "For Paril". Use case: `docs/deep-dives/memory.md` (sections 7 to 12) and `docs/plans/v2.4-packages.md` (M4), at the same commit.

Contracts read:

- M1: `m1-memory-repo.md` and `m1-memory-repo-tests.md`, same worktree (conventions, fakes, fixtures).
- M2: `m2-memory-checker.md`, and the conventions of its tests doc, at c2442d4 (worktree `E:\svapna-scratch\v2-m2`).
- M3: `m3-memory-wake.md`, and the conventions of its tests doc, at d2da44f (worktree `E:\svapna-scratch\v2-m3`).
- Only the cited rules of P1.1 (W1 to W4, L5), P1.2 (D4, S26, S31, S41), P1.6 (I2, A3), P2.3 (E3), P2.4 (C1 to C3), P2.6 (L1), A3 (S6) and O1 (P5 to P7).
- Fable's review of M4 and M5 (`fable-m4m5.md`), for the reasons behind the settled items, and the rulings on this document's questions (`fable-m4m5-testq.md`). M1's MR20 is its tests' Q42.

No product code was read for behaviour. To name realistic fixtures only, I looked at existing test harness files: the folder listings of `crates/*/tests` and `app/src-tauri/tests`, `crates/daemon/tests/p1_1/support.rs`, `p1_4/support.rs`, `p2_4/h.rs` (the pipe probe), the top of `p2_4/f_caller.rs`, one test in `p1_6/info.rs`, and the function names in `app/src-tauri/tests/relay.rs`. A listing command also printed the opening doc comment of `crates/protocol/src/error.rs`. Nothing was built or run.

**Update for `reason.found` (24 Dec, Paril; issue 302).** T-M4-169 and T-M4-170 are new and follow T-M4-42. Changed: 34 (new fields, and `PROTOCOL_VERSION` 13), 41, 43, 72, 73, 123, and the shared assertion DL. Written from the spec before the code.

"TQn" names an entry in "Spec questions and rulings" at the end. All of them are ruled on, and the cases follow the rulings.

## Conventions used by every case

The conventions of `m1-memory-repo-tests.md` hold here: the $0 rule, the paused clock FC, the lab folder TR on the Dev Drive, and the helpers HG, SG, SH, SEAM-FS, SEAM-GATE, SEAM-GUARDLOG, SEAM-TIMEOUTS, SNAP, OC and MK. From M3's come SH-ANY (the stub hook that accepts every tree, at start too) and SEAM-MEMGATE; from M2's, FR (the fake runner). In this document OC(H), M1's object count, is written **OBJ(H)**, because OC is a rule group here. Only what differs or is new is written below.

### Where a case runs

| Tag | Meaning |
| --- | --- |
| **[U]** | Unit test of a pure part: the change-set builders, text normalising, the problem and error mapping, the tidy decision, wire types |
| **[P]** | Property test with a fixed, printed seed, 1,000 cases in CI unless the case says otherwise |
| **[I]** | Integration over the real pipe: `TestDaemon` in the test process with a temporary `SVAPNA_HOME`, a real `memory.git`, the scripted agent transport Tt, and pipe clients. **heavy** cases run in the on-demand set before the PR |
| **[RR]** | Rust relay tests, `app/src-tauri/tests/` |
| **[RI]** | ipc client tests, `crates/ipc/tests/` |
| **[S]** | Static check: a `ci.ps1` step, a compile-fail test, or a test that reads source or generated files |
| **[R]** | Review item in the PR |

There is no [A] tag: M4 has no UI. Every case over a real repo needs Git for Windows 2.45.2 or later. A case's last line, **Runs:**, gives its tags and the PR it ships with. Cases belong in `crates/daemon/tests/m4/`, `crates/protocol/tests/`, `crates/ipc/tests/` and `app/src-tauri/tests/`.

- **FC** starts at `T0` = `2026-12-19T10:00:00Z`. The tidy timer and every `created`, `updated` and `deleted` read FC. A method's deadline (RD5, RD6, OC1) runs on the real clock, so T-M4-28, 58, 60 and 70 hold a read and wait it out. Only T-M4-62 asserts a speed, with the spec's bound, best of three. A 60-second hang guard is not a timing assertion.
- **TR** is `<CARGO_TARGET_TMPDIR>\svapna-lab\m4\<test name>-<n>`. No case touches the real svapna home, the real `%USERPROFILE%`, the real key store or the user's git config. A chat's folder in it is an empty git repo of its own, so its private copy takes in no other lab.
- New and touched targets run whole and CI-like before any push (`scripts/ci-like.ps1`).

### The API the cases assume

Names are placeholders; automation maps them to the real ones without changing a case.

- **Pipe clients** A and B, each a connection past its handshake, and X, a raw connection. `A.call(method, params)` waits for the answer with its id; `A.start(method, params)` sends and returns a handle; `A.notes()` are the notifications received.
- **Methods** are written without the `memory.` prefix where that is clear: `graph(PA)` is `memory.graph { scope: { kind: "project", projectId: PA } }`.
- **ERR(reason, fields)** is an error with code -32011, message "Memory refused" and `data` = `{ reason, ...fields }`. **BAD** is a plain -32602 with no `reason`. **UNKP** is -32602 `unknownProject`.
- **STATUS(conn)** is the last `memory.status` the connection got. `HEAD` is the trusted commit, `LAST` and `LIVE` M1's two.
- Pure functions: `build(graph, action, now) -> Result<ChangeSet, Refusal>`, `clean(draft) -> Result<Draft, BadBody>` (NT), `to_wire(Problem) -> MemoryProblem` (ER4), `tidy_due(inputs, now) -> bool` (HK2).

### Fakes and seams new here

- **How PR1 has them.** SEAM-MEMGATE and SEAM-OUT are the hub's step hook (`MemorySeams.on_step`), the repo's own (`Seams.after_step`) and the spy git, which holds one object of a read. No M1 call can be made to return a chosen error, so an error is caused for real.
- **SEAM-MEMGATE** sits between the hub and M1's `MemoryRepo`. Per call (`open`, `check_live`, each read, `write`, `check_outside`, `acknowledge`, `revert`, `start_fresh`, `recheck`, `gc`) it can hold until released, honour the caller's deadline on FC, or return a chosen `MemoryError`. It logs each call with its arguments, deadline and time.
- **SEAM-OUT** logs, across all connections and in one order, every answer and notification as it is queued. It can hold the status publisher just before it reads M1's status, and just before it queues.
- **SEAM-ENV**, the daemon's environment as the redaction function reads it. A test changes it between calls.
- **MKS**, the in-memory key store (`MemoryKeyStore`), with an `unreadable` switch and a read counter. It holds a key of the test's own unless a case says otherwise, so the list of secrets is never empty by chance: with an empty one M2 leaves the title out of every problem.
- **SEAM-IDENT** stands in for the identity function issue #187's fix ships. It answers `thisProject`, `otherProject` or `cantTell`, can hang, and logs each call. [I] cases marked "real identity" use the real one.
- **SEAM-PATH**, the search path a newly started process would get, kept apart from the daemon's own.
- **SEAM-SIZE** pads one method's answer to a chosen size.
- **MIXLOG** merges SEAM-GUARDLOG (repo-lock acquire and release), SG's calls, SEAM-IDENT's calls and MKS's reads in one order.

### Fixtures

- **Projects.** `PA` and `PB` as in M1's tests doc, with records and fixture checkouts; `PC = c7d8e9f0-1a2b-4c3d-8e4f-5a6b7c8d9e0f`, with a folder in the tree and **no record**; `PE = e5f6a7b8-2c3d-4e5f-8a9b-0c1d2e3f4a5b`, with a record and no folder in the tree; `PZ`, a well-formed id svapna doesn't know.
- **MV**, the standard memory, written through M1's `write` with M2's real checker. Titles are plain words; each other text field holds a unique `NODE-TEXT-<n>`.

  | Name | Id | Where, kind | Links |
  | --- | --- | --- | --- |
  | root | `root` | user | open U1, U2 |
  | U1 | `k3m9q2xa` | user, `userPreference`, "Small commits" | open U3 |
  | U2 | `p8d2r7wc` | user, `userPreference`, "Plain words" | |
  | U3 | `t5v6w7y8` | user, `userPreference`, "Commit message style" | conflicts U2 |
  | root | `root` | PA | open A1, A2, U1 |
  | A1 | `b4c5d6e7` | PA, `index`, "Testing" | open A3, A4 |
  | A2 | `f8g9h0j1` | PA, `projectConvention`, "Snapshot flag", two code refs | open A3; conflicts U2 |
  | A3 | `m2n3p4q5` | PA, `projectPointer`, "Snapshot helpers" | open A1 (a cycle) |
  | A4 | `n5p6q7r8` | PA, `projectConvention`, "CI refuses snapshots" | |
  | TS | `zzzzzzzz` | PA `tombstones`, "Old advice" | |
  | root | `root` | PB | open B1, U1 |
  | B1 | `q7r8s9t0` | PB, `projectConvention`, "Release steps" | open U1 |
  | root | `root` | PC | open C1 |
  | C1 | `v3w4x5y6` | PC, `projectConvention`, "Left behind" | |

- **MO**, for deletes: MV with a project PA whose root opens H, K. H (`h1h2h3h4`, `index`) links, in order, open O1, open K2, open O2, conflicts O3. O1 (`h5h6h7h8`) opens O3 and H; O3 (`j1j2j3j4`) opens O1; O2 (`j5j6j7j8`) has no links; K (`j9k0k1k2`) opens K2; K2 (`k4k5k6k7`) has no links. Without H, exactly O1, O2 and O3 have no path from the root.
- **MR-500** and **MR-5000** from M1's tests doc. **MV-EMPTY**, M1's empty memory.
- **MX**, hostile text, written under SH-ANY: titles, summaries and bodies with bidi, zero-width and control characters, `<script>`, and a title `"}],"x":1`.
- **Outside commits**, made by HG on `live`: M1's `OC-GOOD`, `OC-BAD`, `OC-NEWER`, `OC-OUT`, `OC-REWRITE`, `OC-HOSTILE`, and those a case describes. **HELD(x)** is a daemon whose memory is held with that outside commit, noticed by `getStatus`.
- **Held with nothing accepted** (**HELD0**): a repo with content and no usable state file (M1 K3).
- **Redaction values**, synthetic and built at run time: `RV1` (24 letters and digits, variable `GITHUB_TOKEN`), `RVK` (a held key, named `svapna key`). **MARK** is each value in the encodings the canary sweep of P1.4's harness already uses.
- **Checkouts**: M2's `CO-MAIN`, `CO-DET`, `CO-EMPTY`, `CO-NOGIT` and `CO-REB`, as PA's folder where a case says so.

### Shared assertions

Every [I] case also checks:

- **AE** (ER1, ER2, ER6): every memory error is ERR with a reason from ER2 and exactly the fields its row names, or one of the three old codes; `message` is the fixed text and holds nothing from the params or memory.
- **SX** (XN5, SL3): no error, problem, status, notification or log line holds MARK, and no title that holds it is sent.
- **NL** (XN4, P-S16): MIXLOG shows no Checkout-mode git call, identity call or key-store read between an acquire of M1's lock, shared or exclusive, and its release.
- **ONE** (WR1): `live` moves by exactly one commit per successful action and by none otherwise; after a refused write OBJ(H) is unchanged.
- **PRJ** (CO2, XN8): no file under `projects\` in svapna home changes except by the case's own steps, and SNAP of every fixture checkout is unchanged.
- **DL** (LG2): diagnostics hold no id from the params, title, path, `NODE-TEXT`, or name from the secret list. The one path is in M1's own line for a guard that found something (M1 D2, T-M1-211).
- **NM**: Tt records no model request other than the case's own agent calls. M4 makes none.
- M1's **GM**, **GK**, **OUT**, **TE** and **NS** over every git call.

---

## Fixtures

**T-M4-01 The fixtures are real memory**
- Verifies: the contracts with M1 and M2.
- Steps: build MV and MO with the real checker and restart. The writes carry a `Present` result for each code reference they add (M2 CR5). Build MX with the real checker, then under SH-ANY.
- Expect: MV and MO are accepted and `ok` after the restart. MX is refused by the real checker. PC has no project record, and PE no folder in the tree.
- Runs: [I], PR1.

**T-M4-02 No network, no real home, no live call**
- Verifies: the $0 rule.
- [S] No M4 test reads a key variable, the real profile, the real key store or the real svapna home. [I] P1.4's guard transport is on in every M4 target.
- Runs: [S] + [I], PR1.

---

## Start-up (UP)

**T-M4-03 First start makes the repo, off the start path**
- Verifies: UP1, UP4, ST1 (`starting`), ST2, A10, M4-A1.
- Steps: a home with no memory. Hold M1's start steps at SEAM-GATE. Connect A; `chat.list`; `getStatus`. Release.
- Expect: A's handshake and `chat.list` answer while held. A's first status is `starting`, with no reason, no commit and all three flags false; `getStatus` returns the same at once. After the release A gets one `ok` with `commit` = M1's first commit, `canAcknowledge`, `canRevert` and `canStartFresh` false. `memory.git` and the state file exist.
- Runs: [I], PR1.

**T-M4-04 A large memory never holds up chats**
- Verifies: UP1, XN7, M4-A1 (5,000 memories).
- Steps: MR-5000, with the start check held open after its first scope; a second daemon on the same fixture with no gate. On the first: connect, `chat.list`, `chat.create`, and resume of a chat that was running when its daemon stopped.
- Expect: all four are answered while the check is still held (`getStatus` still says `starting`). On the second, the first status is `starting` or `ok`, and `ok` comes in the end. No elapsed time is asserted.
- Runs: [I] heavy, PR1.

**T-M4-05 No git, or an old one**
- Verifies: UP1, ST1 (`reason`), P-S8, M4-A1, M4-A17 (the reasons).
- Rows: no git found; SG answering 2.45.1.
- Expect: `unavailable` with `reason.kind` `gitMissing` or `gitTooOld`, no `commit`, all flags false, no `dataFolder`. `chat.list`, `chat.create` and a read-only chat's message work as they do with no memory. No Memory-mode call but the version read.
- Runs: [I], PR1.

**T-M4-06 The start check gets no values and no resolver**
- Verifies: UP1 (M2's checker as the hook), UP3, P-S24, SL1.
- Steps: start on MV with `RVK` held and `RV1` set, and with a memory whose stored summary holds `RV1` (written before it was set). The checker is the real one, since the daemon builds it itself.
- Expect: MKS is never read. The state is `ok`: with the values, the stored secret would have failed the check.
- Runs: [I], PR1.

**T-M4-07 The agent can't hold a handle that changes memory**
- Verifies: UP2, XN1, M4-1, M4-A2 (compile-fail).
- [S] Compile-fail tests in `svapna-agent`: through the type M3's runs get (`MemoryReader`), each of `write`, `acknowledge`, `revert`, `check_outside`, `start_fresh`, `gc` and `recheck` fails to compile, each in its own test. A control that calls `check_live` and `read_node` compiles.
- [S] No file in `crates/agent/src` names `MemoryRepo` or the hub, and no public function of `svapna-agent` takes or returns one.
- Runs: [S], PR1.

**T-M4-08 One repo per daemon, and no state change is missed**
- Verifies: UP2 (one `MemoryRepo`), UP4, ST2.
- Steps: (a) count SEAM-MEMGATE `open` calls over a start, ten memory reads on two connections and two tasks. (b) HG moves `live` between the end of M1's start steps and the listener's first call. (c) Memory ends its start steps before any client connects; then A connects.
- Expect: (a) one `open`. (b) `getStatus` from A gives `held`, and A gets it as a notification too. (c) A's first status is the current one, not `starting`.
- Runs: [I], PR1.

**T-M4-09 "Check again" finds a git installed after the start**
- Verifies: UP5, OP13, M1 MR17, AG-M4-12, M4-A17.
- Steps: start the daemon binary as a child with a search path that holds no git (real `locate_git`, no fake runner). Then install: put SG's layout in a folder and change only SEAM-PATH, the path a new process would get, not the child's own environment. `recheck`.
- Expect: the answer is a `MemoryStatus` with `ok`, every connection gets `ok`, and a `create` then works. The daemon's pid is unchanged. Control: with SEAM-PATH unchanged, `recheck` answers `unavailable { gitMissing }`.
- Runs: [I], PR2.

**T-M4-10 When svapna looks again, and who uses the result**
- Verifies: UP5 (only two reasons; memory and the resolver only), OP13.
- Rows: `recheck` with reason `gitMissing`; `gitTooOld`; `guardFailed`; `repoMissing`; while `held`; while `ok`. A newer git than the daemon's own is on SEAM-PATH in each.
- Expect: the afresh form of `locate_git` runs only in the first two rows. After them, Memory-mode calls and the resolver's calls start the new git; a new chat's clone, CO's project matching and every other git call start the git found at start, until the daemon starts again (SG's log names the binary). In the other rows memory keeps its git.
- Runs: [I], PR2.

**T-M4-11 Stopping**
- Verifies: UP6, ER2 (`shuttingDown`).
- Steps: with a `checkOutside` and a `checkCodeRefs` running (PR2; in PR1, a `graph` held at SEAM-MEMGATE), ask the daemon to stop and hold its close. Then send `graph`, `getStatus` and (PR2) `create`. Make every tidy condition true and move FC by 10 minutes.
- Expect: the three new calls get ERR(`shuttingDown`). The checks are cancelled and their git processes are gone. No `gc` starts. The close isn't delayed by the held calls past its normal time (FC).
- Runs: [I], PR1; the rows for checks and `create` PR2.

**T-M4-12 A write cut by the stop**
- Verifies: UP6 (last two sentences), M1 K7.
- Steps: the child daemon is stopped, then killed, with a `create` at M1's cut points `W4.9`, `W4.11` and `W4.12`. Restart each.
- Expect: memory is `ok` after each restart. At `W4.9` the new memory isn't there; at `W4.11` and `W4.12` it is there whole, parent link included. Never half of it. `history` of the new memory, where it exists, has one `create`.
- Runs: [I], PR2.

---

## Tidying (HK)

**T-M4-13 Each condition alone stops a tidy**
- Verifies: HK2, MD1, M4-8, AG-M4-16, M4-A7.
- Setup: every condition true: one write made through M1 20 minutes ago, no loop for 20 minutes, no earlier tidy, memory `ok`.
- Rows, each with one condition broken: a loop running (its tool held, which no clock limits); that loop with another queued behind it; a loop that ended 9 minutes ago; a writing or checking method in flight on the calling connection, and on another; memory `held`; memory `unavailable`; memory `starting`; no write, acknowledge or revert since the start; the last write 9 minutes ago; a tidy 23 hours ago.
- Expect: the control row calls `gc` once. Every other row makes no `gc` call at the look. An open task with no loop running does not stop it (MD1).
- [U] `tidy_due` over every combination of the conditions is true only when all hold.
- Runs: [I] + [U], PR1 (the in-flight rows use the hub's counter, and real methods in PR2).

**T-M4-14 The tidy's edges and its timer**
- Verifies: HK2 (10 minutes, 24 hours, the look's interval), M4-A7.
- Rows on FC: the last loop and the last write 9:59 and 10:00 minutes ago; the last tidy 23:59:59 and 24:00:00 hours ago. Then, with everything true, FC moved in one-minute steps for an hour.
- Expect: one second under doesn't tidy, the exact value does. The daemon looks every 10 minutes and at no other time.
- Runs: [U] + [I], PR1.

**T-M4-15 Memory not `ok` skips the look with no 24-hour wait**
- Verifies: HK2 (4th condition), HK3, M4-A7.
- Steps: everything true but memory held at one look; `revert` (in PR1, HG puts `live` back and `getStatus`); the next look at which the last change is 10 minutes old.
- Expect: no `gc` at the first; one at the later look, not 24 hours later.
- Runs: [I], PR1.

**T-M4-16 What counts as needing a tidy**
- Verifies: HK2 (the count, read before `gc` starts; `startFresh`), M4-A7.
- Steps: (a) hold `gc` at its start, queue a write through M1, release; move FC by 24 hours. (b) A tidy with no write after it; move FC by 48 hours. (c) PR2: a refused write, a write that changed nothing, then 24 hours. (d) PR2: an `acknowledge` alone; a `revert` alone. (e) PR2: three writes, then `startFresh`, then 24 hours. (f) A write, then a daemon restart, then 24 hours.
- Expect: (a) a second tidy. (b) none. (c) none. (d) a tidy each. (e) none: the count is zero. (f) none: the count is kept in this daemon's life only.
- Runs: [I], PR1; (c) to (e) PR2.

**T-M4-17 What follows a tidy that didn't run or failed**
- Verifies: HK3, LG2.
- Rows: `gc` returns `notNow` (`live` was moved just before it); `gc` returns `git(timedOut)`; `git(exit)`. `io` follows the same path and can't be caused from outside.
- Expect: after `notNow`, another call at the next look. After any other failure, none for 24 hours, then one, with no new write needed: a failure doesn't clear the count of writes. One diagnostics line per tidy, with the outcome. No connection gets a notification or an error.
- Runs: [I], PR1.

**T-M4-18 Calls that meet a tidy**
- Verifies: HK4, SV4, M4-A7 ("a read during it waits and succeeds"), M3 PN4.
- Steps: hold `gc` (real, gated before it ends). Send `history` and `getStatus` from A and a message that opens a task from B. Release after 3 s; repeat, releasing after 11 s.
- Expect: at 3 s all succeed, and the task has memory. A `graph` whose headers and tree are already in memory asks git nothing, so it may answer at once. At 11 s the two reads answer ERR(`notReady`) at 10 s and work when asked again; the task opened at 5 s as `notReady` (M3). No state changes and no reader is lost.
- Runs: [I], PR1 (the task row with M3 PR1).

**T-M4-19 A tidy removes nothing the user can restore**
- Verifies: HK1, M1 H1, N7.
- Steps: edit A4 three times, delete it, `revert` one outside change. Set every loose object's modified time 30 days back. Tidy. Then `history(A4)`, `version` at each `present` commit, `restore` of the deleted memory.
- Expect: all work, with the same bytes as before the tidy. Both `refs/svapna/` namespaces are intact.
- Runs: [I], PR2.

---

## Serving (SV)

**T-M4-20 No `memory.*` method is reachable from inside an agent's job**
- Verifies: SV1, XN1, R20, P-S18, M4-A2, P2.4 C1.
- Setup: MV, a chat in PA whose agent runs P2.4's pipe probe through `run_shell`, approved by AA.
- Rows: the probe sends a good hello, then in turn every `memory.*` method of this PR with valid params (`graph` and `node` in PR1; `create`, `delete`, `acknowledge`, `revert`, `startFresh`, `recheck`, `checkOutside` and the rest in PR2; `counts`, `chatNotices` in PR3); sends a memory request with no hello; sends 60,000 bytes of garbage first; runs as a grandchild through a second shell; runs from a background command that outlives its turn. A probe inside an O3 check is T-O3-12e's.
- Expect: in each row the first and only line is -32004 with a null id, then the pipe closes. No answer, no `memory.status`, no -32700 and no -32001: nothing was read. SEAM-MEMGATE logs no call, `live` and OBJ(H) are unchanged, and A still works. While the probe runs, A's own `graph` succeeds.
- Runs: [I], PR1; write rows PR2; count rows PR3.

**T-M4-21 No other way in**
- Verifies: SV1 ("M4 adds no other way in"), XN1 (no agent tool), Q1.
- [S] `memory.*` method names are dispatched in one place, the daemon's connection code. No tool declaration, system prompt text or tool description in `crates/agent` holds a string starting `memory.`.
- [I] The agent calls tools named `memory.create`, `memory_create` and `memory.acknowledge`: each is the unknown-tool error, whose list names no such tool; memory is unchanged.
- Runs: [S] + [I], PR1, repeated in each PR.

**T-M4-22 The relay's allow-list gains exactly this PR's methods**
- Verifies: WT5, P-S13, M4-A2, P2.6 L1.
- [RR] Each method in the spec's table for this PR and the ones before it passes the relay: 9 in PR1, 26 in PR2, all 28 in PR3. Refused: each method of a later PR; `memory.status`, `memory.gc`, `memory.write`, `memory.Graph`, `memory.graph `, `memory.`. `daemon.shutdown` and `provider.setKey` stay refused.
- [S] The difference between the relay's list and the merge base's is exactly the table's rows for this PR. The window's list gains the same rows (`cards.test.tsx`, `a4-lines.test.tsx`, and the count in `bringback.test.tsx`), and T-P1.6-173 in `scripts/tests/static.ps1` pins both.
- Runs: [RR] + [S], PR1, PR2 and PR3.

**T-M4-23 A slow memory method holds up nothing else**
- Verifies: SV2, XN7, MD3, M4-A6.
- Steps: hold `graph` in the fake runner. On the same connection: `chat.cancel` of a running loop, `chat.list`, `permission.answer`. In PR2 repeat with a `checkCodeRefs` and a `checkOutside` blocked in a git call. Run it over the pipe and through the relay.
- Expect: each is answered while the memory call is still held, and the loop stops. The memory call is answered once released.
- Runs: [I] + [RR], PR1; check rows PR2.

**T-M4-24 Answers out of order, and everything else in order**
- Verifies: SV2, P1.1 W3.
- Steps: hold `graph(PA)` and send `graph(PB)`, `node(U1)`, `getStatus`; release the first last. Then send 20 requests that aren't memory methods, mixed with memory ones.
- Expect: each request gets exactly one answer with its own id and the right content. The memory answers come in release order; the others keep the order they were sent.
- Runs: [I], PR1.

**T-M4-25 The answer before the status**
- Verifies: SV2 (first point), OP14, M4-7, WR3 step 8, M4-A11.
- Rows: `create`, `edit`, `pin`, `relink`, `group`, `delete`, `restore`, `acknowledge`, `revert`, `startFresh`, `recheck` that changes the state. In each, M1's listener is made to fire before M1's call returns, and SEAM-OUT slows the calling connection's answer.
- Expect (SEAM-OUT's one order): A's answer is queued before any `memory.status` for that change is queued on A, B or a connection that arrives meanwhile. Then every connection gets the new status.
- Runs: [I], PR2.

**T-M4-26 Eight at once, and the ninth**
- Verifies: SV3, CC5, M4-A6.
- Steps: hold 8 `graph` calls on A; send a ninth; send `cancelCheck { checkId: "x" }` on A; send `graph` on B; release one; send another on A.
- Expect: the first 8 are answered in the end. The ninth is ERR(`busy`) at once, and not queued. `cancelCheck` answers `{}` (it doesn't count). B's call isn't refused: the limit is per connection. After one finishes, the next is taken. PR2: a refused ninth `checkCodeRefs` leaves its `checkId` free.
- Runs: [I], PR1; the `checkId` row PR2.

**T-M4-27 An answer's size**
- Verifies: SV3 (4 MiB; a bug past it), LG2.
- Rows: `scopes` with 1,000 scopes whose recorded folders are long enough for an answer line of exactly 4,194,304 bytes; one byte more. Then the largest honest answers: `graph` of a project with 500 memories at M2's title limit in four-byte text and 12 links each, which M2's limit on what an open gives leaves room for; `outsideChange` with 1,000 files with 80-character titles and 100 unexpected paths of 1,024 bytes.
- Expect: the first is sent whole. The second is -32603 with one diagnostics line, and the connection goes on. Both honest answers are far under the limit and arrive.
- Runs: [I], PR1.

**T-M4-28 Every deadline**
- Verifies: SV4, OC2, OC5, CC1, CC6, ER2 (`notReady`), RD5.
- [U] Constants: reads 10 s, `outsideChange` 20 s, `checkOutside` 40 s, the whole-project check 20 s, the one-memory check 10 s, the gathering for a write 30 s.
- [I] Each method held at SEAM-MEMGATE, until its deadline is over: `getStatus`, `scopes`, `graph`, `node`, `version`, `deleted`, `outsideFile`, `deletePreview`, `restorePreview` (10 s), `outsideChange` (20 s), `checkOutside` (40 s), `head` (10 s, SEAM-IDENT hung). `counts` and `chatNotices` wait for nothing of memory's (T-M4-158), so they have the constant alone.
  The hold is a start that has not ended, which every method but `getStatus` waits for, and a tidy, which `getStatus` waits for.
- Expect: no answer before the deadline; at it, ERR(`notReady`) (for `head`, ERR(`noHead`) with the cause). Asked again after release, each works. `history` at its deadline gives what it has (T-M4-58). Every M1 read gets a deadline that ends no later than the method's own, also when a method makes several reads.
- Runs: [U] + [I], PR1; PR2's methods in PR2; PR3's constant in PR3.

**T-M4-29 A write has no deadline**
- Verifies: SV4 (last two sentences), HK4, A5 (writes during `gc`).
- Steps: hold `gc` at its process. Send `create` from A, then move FC by 59 s and release.
- Expect: no answer and no refusal meanwhile; then the commit. The same for `edit`, `delete` and `restore`: the reads a write makes for itself wait for the tidy too. `getStatus` from B at 10 s is ERR(`notReady`).
- Runs: [I], PR2.

**T-M4-30 A closed connection**
- Verifies: SV5, M4-A6, AG-M4-18.
- Rows, closing A at each point: each of PR1's nine methods before its first read; a `deleted` between two files; a `history` with some versions read, until its deadline; a `checkCodeRefs` running that nobody else waits for; a `checkOutside` running; a `create` while its code references are gathered; a `create`, an `acknowledge`, a `revert` and a `startFresh` just after M1's call began.
- Expect: every read ends as `cancelled`, the `history` too. The read is given up before its next read of M1, whether that is the commit, a folder or a memory (the reader answers B's next read). The checks' git processes are gone. The `create` in the gathering writes nothing: no M1 `write`, OBJ(H) unchanged. The last four run to their end, and B gets the new status.
- Runs: [I], PR1 (the read); the rest PR2.

**T-M4-31 Lists that were cut say so, as numbers**
- Verifies: SV6, XN9, M4-15.
- [U] Over the generated types: every field named `more` or ending `More` is a number, except `more` in the answers of `history` and `deleted`, which is true or false. None is optional. PR3: `chatNotices` has a number, and `counts`, which leaves nothing out, has none.
- [I] On MV, every such number is 0 and both booleans are false.
- Runs: [U] + [I], PR1, repeated in PR2 and PR3.

---

## Wire types (WT)

**T-M4-32 Scopes and project ids**
- Verifies: WT1, P1.2 D4, O1 P5.
- Rows for `graph`: user; PA; PE (a record, no folder); PC (a folder, no record); PZ; `PA` in capitals; `..\..\x`; the empty string; `{ kind: "project" }` with no id; `{ kind: "team" }`.
- Expect: user and PA answer. PE gives an empty graph with `commit`. PC works (T-M4-33). PZ, the capitals, `..\..\x` and the empty string are UNKP, and no file is touched for them. The last two rows are BAD.
- The same for `node`, `history`, `deleted` and, in PR2, `create`, `head`, `checkCodeRefs`, and in PR3 `counts`, with one difference: it reads no memory (CN5), so PE, PC and PZ all answer with `tasks` 0 and no items, and only the malformed ids are UNKP.
- Runs: [I], PR1; later methods with their PR.

**T-M4-33 A project with memory and no readable record**
- Verifies: WT1 (the exception), WT2 (`projectPath`), CO1, M4-12, AG-M4-11, M4-A4, M4-A8.
- Rows: PC with no record; PC with a record of a newer format; PC with a damaged record.
- Steps: `graph`, `node(C1)`, `history`; PR2: `edit` C1's body, add a code reference to it, `create` under its root, `delete` C1.
- Expect: the reads answer; every `MemoryRef` for PC has no `projectPath`. The edit, create and delete each commit. The save with a new code reference is ERR(`checkFailed`) with `codeRefNotFound`, `result` unchecked and `cause` `noCheckout`. No record is made or repaired (PRJ).
- Runs: [I], PR1 (reads), PR2 (writes).

**T-M4-34 Golden JSON, generated types and versions**
- Verifies: WT2, WT5, "Every PR", MD5.
- [U] A golden JSON file per new type and per method's params and answer, with every optional field present and absent: camelCase names, 64-character lowercase hex commits, `...Z` times, numbers for counts. Parsing each back gives the same value.
- [S] The generated TypeScript is fresh. Each closed list holds exactly its spec's names; `MemoryUncheckedCause` holds M2 GR6's eleven causes with ST's `noDefaultBranch` and `commitMissing`, thirteen in all. `PROTOCOL_VERSION` is 13: it was 11 in all of V2.4's PRs, 12 with UI batch 2, and `reason.found` makes it 13. A1's golden verdict files are byte-identical. The PR text lists its new wire names.
- `reason` in golden JSON: `guardFailed` with `check` alone; with `check`, `path` and `found`; the same with `pathCut: true`; `newerFormat` with `path` alone. An absent field is left out, never `null` or `false`. The generated union for `found` holds exactly `extra`, `link` and `shared`.
- PR3's new types: `memory.counts` and `memory.chatNotices`, params and answer, a count, and a notice with and without `reasonKind`; the closed lists are a notice's two states and `reasonKind`'s names.
- Runs: [U] + [S], PR1, PR2, PR3.

**T-M4-35 What the shapes hold and leave out**
- Verifies: WT2 (notes under the table), XN9.
- Steps: `node(A2)`, `graph(PA)`, `node(U1)` on MV; one memory with evidence and a dream author under SH-ANY.
- Expect: a link's `to` is the id alone. A `MemoryRef` for a root has `id: "root"` and no `title`; for PA it has `projectPath`, the record's `lastKnownPath`. `MemoryNode` holds every evidence field and no `immune`; `model` and `dreamLogic` are there only for the dream author. `MemoryItem` has `codeRefCount` 2 for A2, and no summary, hint or body. `kind`, `rel`, `author` and `source` are M1's names.
- Runs: [I], PR1.

**T-M4-36 Memory text goes out as stored**
- Verifies: WT3, DI (what M5 is given), OC4.
- Steps: MX as a commit in an outside range that a later, accepted commit left behind, so the real checker never sees it as `last`; `history`, then `version` of each. The same texts that the checker does take, in `graph`, `node` and `deleted`.
- Expect: every string equals the stored one, scalar value for scalar value. Nothing is escaped, cut, trimmed or marked. Each answer is one valid JSON line, also for the title `"}],"x":1` and for U+2028.
- [R] The PR says which fields are text from memory, so M5 can show each under DI1.
- Runs: [I] + [R], PR1.

**T-M4-37 Request sizes at their edge**
- Verifies: WT4, M4-A13 (with T-M4-131), OP4.
- Rows: a `create` draft whose text is 65,536 bytes and one whose text is 65,537, counted as the UTF-8 bytes, as sent, of the title, summary, hint, body, every link id and every code-reference string; each of those fields once as the one that passes the limit; in ASCII and in four-byte text; a draft over the limit only by CRLFs that NT would shorten; `group` with its three fields at both sizes; `relink` with an item of 30 and of 31 links; with 0, 1, 50 and 51 items; with one memory named twice; with two items for `root` of two scopes.
- Expect: past a limit the answer is BAD, before any read of memory (SEAM-MEMGATE logs none). At the limit the request goes on, and any refusal is M2's, with its field. Two roots of different scopes aren't a repeat.
- Runs: [I], PR2.

**T-M4-38 Malformed params**
- Verifies: ER1 (malformed params keep -32602), WT1, WT7, ER6, XN2.
- Rows: a missing `scope`; `base` of 63 characters, in capitals, and `live`; an id of 7 characters, one with `i`, and `../x`, as an `id`, a link's `to`, a `parent` and an entry; a `commit` of 63 characters in `version` and `checkCodeRefs`; an unknown `kind` and `rel`; a number for a string; `orphans` with an unknown `kind`, and `delete` with no `count`; `live` of an unknown kind; a `null` draft.
- Expect: each is BAD, with nothing read, built or written: SEAM-MEMGATE logs no call, so no badly formed value reaches M1. No message repeats a value.
- Runs: [I], PR1 (reads), PR2 (writes).

**T-M4-39 The latest status only, at every queue**
- Verifies: WT5, ST2, P1.6 I2 and A3, M4-A3.
- [I] B stops reading; 50 changes of state happen; B reads again. [RI] 50 `memory.status` notes reach a client that isn't reading, between other notes. [RR] The same with a sink that doesn't acknowledge; then a new window attaches while nothing changes.
- Expect: one queued `memory.status` at a time, holding the newest; no other note is dropped or reordered, and B's chat subscriptions live on. The new window gets the latest status at once, as it does `usage.totals`, and none when the daemon connection has had none.
- Runs: [I] + [RI] + [RR], PR1.

**T-M4-40 M2's limits reach the app**
- Verifies: WT6.
- [U] Each exported constant (SZ1's field limits, SZ2's counts) equals `svapna-memory`'s. [S] The generated TypeScript holds them.
- Runs: [U] + [S], PR1.

---

## Status (ST)

**T-M4-41 The status in every state**
- Verifies: ST1, ST4 (the reason's kind reaches the app), M1 S3, M4-15.
- Rows: `starting`; `ok`; held at a commit with a `last`; held `absent`; held `foreign`; HELD0; `unavailable` for each of M1's reasons, with a check number for `guardFailed`, a path for `newerFormat` and problems for `startCheckFailed`; `guardFailed` once by check 1 and once by check 3 with something found.
- Expect:

  | State | `commit` | `live` | `canRevert` | `canAcknowledge` | `canStartFresh` |
  | --- | --- | --- | --- | --- | --- |
  | `starting` | absent | absent | false | false | false |
  | `ok` | `live` | absent | false | false | false |
  | held, at a commit | `last` | `at` | true | true | false |
  | held, `absent` or `foreign` | `last` | that kind, no commit | true | false | false |
  | HELD0 | absent | `at` | false | true | true |
  | `unavailable`, git missing or too old | absent | absent | false | false | false |
  | `unavailable`, any other reason | absent | absent | false | false | true |

  `reason` is there only when `unavailable`, and `reason.kind` is M1's name. `startCheckFailed`'s problems have no `title`. `found` and `pathCut` are in no row but `guardFailed` with something found; which fields that reason has is T-M4-169.
- Runs: [I], PR1.

**T-M4-42 The data folder is sent only when the dialog can open**
- Verifies: ST1 (`dataFolder`), M4-A3.
- Expect: over the rows of T-M4-41, `dataFolder` is svapna home's path exactly where `canStartFresh` is true, and absent elsewhere, in `getStatus` and in the notification.
- Runs: [I], PR1.

**T-M4-169 What a guard found reaches the app**
- Verifies: ST1 (`reason.path`, `reason.found`), M1 G5 check 3, WT3.
- [I] Rows, each planted, then `recheck` from A:

  | Plant in `memory.git` | `reason` |
  | --- | --- |
  | a file at `commondir` | `kind`, `check` 3, `found` `extra`, `path` |
  | a junction at `objects/ab` | `kind`, `check` 3, `found` `link`, `path` |
  | a loose object with a second hard link | `kind`, `check` 3, `found` `shared`, `path` |
  | a junction in `memory-tmp`'s place (check 1), put there before the start, since a running svapna holds that folder; the first status has it | `kind`, `check` 1 |
  | another branch in `HEAD` (check 4) | `kind`, `check` 4 |
  | `config` deleted (check 5) | `kind`, `check` 5 |
  | an access rule that stops svapna listing `objects/ab` | `kind`, `check` 3 |

- Expect: `reason` holds exactly those fields: `path` and `found` come together or not at all, and `pathCut` is in none of these. `path` is the whole path, from the drive to the entry, and opens the planted entry. The answer, STATUS(A), STATUS(B) and the first status of a new connection are equal. `canStartFresh` is true and `dataFolder` is there in every row.
- For `newerFormat`, `path` is the file and there is no `found`. For every other kind there is neither.
- A task opened in this state: its record, `memory.chatNotices` and the chat hold `guardFailed` alone, with no path and no word.
- Runs: [I], the PR for issue 302.

**T-M4-170 A long path, and a name that isn't Unicode**
- Verifies: ST1 (`pathCut`), DI1, WT3.
- [U] Rows by the mapping alone, for each of the three words:

  | Path | `path` as sent | `pathCut` |
  | --- | --- | --- |
  | exactly 1,024 bytes | whole | absent |
  | 1,025 bytes in plain letters | its first 1,024 bytes | true |
  | 1,023 bytes, then a 2-byte, a 3-byte or a 4-byte letter | its first 1,023 bytes | true |
  | the last letter, of 3 bytes, ends at byte 1,024 exactly | whole | absent |
  | 500 letters of 3 bytes each | a whole number of letters, at most 1,024 bytes and more than 1,020 | true |
  | short, with a lone surrogate in one name | U+FFFD in its place, the rest as on disk | true |
  | short, with a real U+FFFD in its name | as on disk | absent |
  | a lone surrogate, and over 1,024 bytes once U+FFFD stands in it | at most 1,024 bytes, never inside a character | true |
  | U+202E, U+200B and a combining accent in a name | as on disk, unescaped | absent |

- [I] A junction deep under `objects` whose whole path is over 1,024 bytes, and one with a lone surrogate in its name: `recheck` answers with `found: "link"`, the path as above and `pathCut: true`, and the line is valid JSON.
- Expect: `pathCut` is `true` or absent, never `false`. The cut takes the end away, never the start.
- Runs: [U] + [I], the PR for issue 302.

**T-M4-43 Every change of state reaches every connection**
- Verifies: ST2 (first bullet), Q20, UP4, M4-A3, "status notifications on every state change".
- Steps, with A and B connected, one row per change: `starting` to `ok`; `ok` to `held` (seen by A's `getStatus`); `held` to another `live`; `held` back to `ok` when HG puts `live` back; `held` to `ok` by `acknowledge` and by `revert`; `ok` to `unavailable` by a replaced object met in a read; `ok` to `unavailable` by a guard met in a write; `unavailable` to `ok` by `recheck`; `unavailable` to `ok` by `startFresh`; one `unavailable` reason to another by `recheck`; `guardFailed` to `guardFailed` by `recheck`, once with another `found` and once with another `path` alone (M1's tests, Q44).
- Expect: after each, STATUS(A) and STATUS(B) equal M1's status. In the rows with one change each connection gets one notification, B included, with no request from B.
- Runs: [I], PR1; rows made by PR2's methods in PR2.

**T-M4-44 After every commit svapna writes, and after nothing else**
- Verifies: ST2 (first bullet, second half), WR5, M4-A8 (last sentence).
- Steps: each writing action from A, then each refused one, each that changes nothing, each read, a tidy.
- Expect: each commit gives A and B a status with the new `commit` and `state: ok`. Refused writes that don't change the state, actions that change nothing, reads and a tidy send none.
- Runs: [I], PR2.

**T-M4-45 A new connection is told, whatever the state**
- Verifies: ST2 (second bullet), AG-M4-4, M4-A3.
- Rows: a connection made while `starting`, `ok`, `held`, `unavailable`; a connection refused at the handshake; one that hasn't sent its hello.
- Expect: after its hello is answered, the first four get the current status. The last two get none.
- Runs: [I], PR1.

**T-M4-46 One publisher, never a stale status**
- Verifies: ST2 (last paragraph), AG-M4-4, M4-A3 ("the last one sent is always the current one").
- Steps: hold the publisher before it reads the status while the state goes `ok`, `held`, `ok` at a newer commit; release. Hold it after the read and before the queue, change the state, release. Repeat both while B connects, and 200 times with random pauses (fixed seed).
- Expect: the last status on every connection equals M1's status once things settle. No connection gets an older status after a newer one, the new connection's first included. No two statuses are queued at once.
- Runs: [I] + [P], PR1.

**T-M4-47 `getStatus` looks for itself**
- Verifies: ST3, R9, M1 X1, M4-A3.
- Steps: HG moves `live`; nothing happens for an hour of FC; then `getStatus` from A. Then `getStatus` while `unavailable`, and while `starting`.
- Expect: before the call no status is sent. The call answers `held` with the outside commit, and A and B each get one `held`. While `unavailable` it answers that status, not an error. While `starting` it answers at once and waits for nothing.
- Runs: [I], PR1.

---

## Reads (RD)

**T-M4-48 Which commit a read serves**
- Verifies: RD1, A5, P-S18, XN6, M4-A4 (last point).
- Rows: `ok`; held with a `last`; HELD0; each `unavailable` reason; `starting`, released at 3 s and at 11 s. Methods: `scopes`, `graph`, `node`, `history`, `version`, `deleted`; PR2 adds `deletePreview` and `restorePreview`.
- Expect: `ok` and held answer from ST1's `commit` and return it; in held, no answer holds any text, title, path or id that only the outside commit has. HELD0: `graph` is empty with no `commit`, `deleted` is empty, `scopes` lists the user scope alone, with zeros, and `node`, `history`, `version`, `deletePreview` and `restorePreview` are ERR(`unknownMemory`). `unavailable`: ERR(`unavailable`, `status`) from all. `starting`: the answer once ready, or ERR(`notReady`) at 10 s.
- Runs: [I], PR1; the previews PR2.

**T-M4-49 One read, one commit**
- Verifies: RD1 ("as it is when the read starts").
- Steps: hold `deleted(PA)` at one of its reads; delete a PA memory through M1; release. The same with an outside commit accepted meanwhile. (`graph` reads nothing once its tree and headers are in memory.)
- Expect: the answer is wholly the old commit's, with that commit as `commit`. The next `deleted` is wholly the new one's.
- Runs: [I], PR1.

**T-M4-50 `scopes`**
- Verifies: RD2, XN9.
- Steps: MV; then MV-EMPTY; then a tree with 999, 1,000 and 1,001 scopes.
- Expect: MV gives the user scope first (3 memories, 0 deleted), then PA (4, 1), PB (1, 0), PC (1, 0) by id. PE, with no folder in the tree, isn't listed. PA and PB have `projectPath`, PC none. A project with a record and no chats is listed like any other. MV-EMPTY lists the user scope with zeros. 1,000 scopes have `more` 0; 1,001 give the first 1,000 and `more` 1.
- Runs: [I], PR1.

**T-M4-51 A scope's graph**
- Verifies: RD3, A19.
- Steps: `graph(PA)`, `graph(user)` on MV.
- Expect: PA: `root` is open A1, A2, U1 in file order. `items` is A1, A2, A3, A4 by id, each once, the cycle and the shared A3 included. The root isn't an item. No deleted memory appears. The user graph has `linked` empty. With a file in PA's `bench/` (SH-ANY), it is in no list.
- Runs: [I], PR1.

**T-M4-52 Every link in the answer resolves in the answer**
- Verifies: RD3 (`linked`), M4-A4 (first point), A16.
- Steps: `graph(PA)` on MV. Then a project that links to a user memory which leads, over four more user memories and a cycle, to others.
- Expect: PA's `linked` is U1, U3 and U2: U3 through U1, and U2 through A2's `conflicts` link. No other project's memory is in it.
- [P] Over 1,000 random valid graphs, 20 projects in each of 50 memories: each `to` in `root`, `items` and `linked` is `root`-free and names an entry of `items` or `linked`; `linked` holds nothing unreachable by links from the project; the test's own walk gives the same set.
- Runs: [I] + [P], PR1.

**T-M4-53 Empty and missing scopes**
- Verifies: RD3, WT1.
- Rows: PE; the user scope of MV-EMPTY; a scope whose `root.md` has no links and no memory.
- Expect: `root`, `items` and `linked` empty, `commit` present.
- Runs: [I], PR1.

**T-M4-54 One memory in full, and what links to it**
- Verifies: RD4, A16, M4-A4 (second point).
- Steps: `node(U1)`, `node(A3)`, `node(U2)` on MV.
- Expect: U1's `linkedFrom` is the user root, PA's root, then B1 and PB's root, in that order: user first, then by project id, then by id (`q7r8s9t0` before `root`). Each has its scope, its title unless it is a root, and `rel`. U2's holds the user root's `open`, U3's `conflicts` and A2's `conflicts`. `linkedFromMore` is 0. `node` equals the stored file, field by field.
- Runs: [I], PR1.

**T-M4-55 The list of linking memories, at its cap**
- Verifies: RD4 (200), XN9.
- Rows: a user memory linked from 199, 200 and 201 memories over two projects.
- Expect: all; all with `linkedFromMore` 0; the first 200 in order with `linkedFromMore` 1.
- Runs: [I], PR1.

**T-M4-56 Memories that can't be opened**
- Verifies: RD4 (refusals), P-S23, ER2.
- Rows for `node`: `root`; an id never used; TS's id; A1's id with scope PB, and with the user scope; an id that is only in PA's `bench/`, asked in PB.
- Expect: ERR(`unknownMemory`), except TS's id in PA: ERR(`deletedMemory`). TS's id asked in PB is `unknownMemory`. An id in `bench/` asked in its own scope is opened, since V2.5 D10a SM6 (T-D10a-67).
- Runs: [I], PR1.

**T-M4-57 A memory's history**
- Verifies: RD5 (`state`, `actor`, `action`, `own`), M4-10, M4-A4 (third point).
- Steps: through the methods (in PR1, through M1's `write` with the action words): create M under P; edit M; pin M; relink M; create a sibling under P; delete the sibling; restore the sibling; delete M. `history(M)`, `history(P)`.
- Expect: M, newest first: `delete` (`removed`), `relink`, `pin`, `edit`, `create` (all `present`), each with `actor: user`, its time from FC, `outside: false` and `own: true`. P's entries for M's create and delete and for the sibling's create, delete and restore have `own: false`, and P's own create has `own: true`. `more` is false. It works for M after its delete.
- [U] The four rules of `own`, each with a commit that fits and one that doesn't, a `restore` commit whose trailer names another id included.
- Runs: [I] + [U], PR1.

**T-M4-58 History's caps, deadline and unreadable versions**
- Verifies: RD5 (200, deadline, unreadable, `at`), M4-11, M1 MR18, M1 MR20, M4-A4.
- Rows: 199, 200 and 201 versions; a read held after the 5th version until its 10 seconds are over; one held before the first version; a history whose accepted outside range holds one version of 64 KiB and one byte, one with a commit message over M1's cap, and one that doesn't parse.
- Expect: 199 and 200 whole with `more` false; 201 gives the newest 200 and `more` true. At the deadline, the 5 versions read and `more` true, not an error; with none read, ERR(`notReady`). The bad versions have `state: unreadable`; every other version is as usual. The one whose commit is over the cap has its `commit` id and no `at`, `actor`, `action` or `own`; it keeps its place in the order. The other two, whose commits were read, have `at`. Every `present` and `removed` version has `at`.
- Runs: [I], PR1.

**T-M4-59 Versions svapna didn't write**
- Verifies: RD5 (`outside`), M1 X6, M4-A4.
- Steps: HG makes two commits that edit A4, one with forged `Svapna-Actor: user` and `Svapna-Action: edit` trailers. Accept (in PR1, M1's `acknowledge`). `history(A4)`.
- Expect: both have `outside: true` and no `actor`, `action` or `own`. `present` ones open with `version`. While still held, `history(A4)` lists neither.
- Runs: [I], PR1.

**T-M4-60 Only a version the user accepted can be opened**
- Verifies: RD6, XN6, A5, M4-A4.
- Rows for `version(A4, commit)`: each `present` commit; a `removed` one; an `unreadable` one; a trusted commit that didn't touch A4; the held outside commit; a commit kept under `refs/svapna/rejected/1`; a tree's id; an id that isn't in the repo; a `present` commit of another memory; a `present` commit of the root with `id: root`. Then `history` with `id: root`, in PA and in the user scope.
- Expect: the first gives that version's whole text and the trusted `commit`. All others are ERR(`unknownVersion`), and both methods answer `root` with ERR(`unknownMemory`). No object of the held or rejected commit is asked for (the reader's request log).
- Runs: [I], PR1.

**T-M4-61 The deleted list**
- Verifies: RD7, A19, P-S23, XN9.
- Steps: tombstones with equal and different `deleted` times; 1,000 and 1,001 of them; `deleted(PA, id: TS)`, an id of a live memory, an unknown id.
- Expect: newest first, ties by id; each has `id`, `title`, `deleted`. 1,000 have `more` false; 1,001 give 1,000 and `more` true. With `id`, that entry alone, also when it is past the cap; for the other two an empty list, not an error.
- Runs: [I], PR1.

**T-M4-62 Headers come through the checker's cache**
- Verifies: RD8, MD6.
- Steps: MR-500 after its start check. `graph`, `scopes` and `node`, with the reader's blob requests counted. Then hold memory with an outside commit that changes one memory, and ask for `graph` again, so that a header of a blob that only the held commit has could be asked for.
- Expect: `graph` and `scopes` ask for no blob, and `node` only for the one body. Nothing of the held commit is read. The fallback to M1's read is not run here: the cache holds every blob of the last accepted tree, and a miss takes two writes inside one read, which no seam gives. `graph` is under 2 seconds, best of three; the 100 ms target is reported, not asserted.
- Runs: [I], PR1.

---

## An outside change (OC)

**T-M4-63 What changed**
- Verifies: OC1, Q20, P-S6, M4-A5 (first sentence).
- Steps: an outside commit on MV that adds a memory to PB, removes A4, changes A2's body, changes PA's root, changes the bodies of U1 and U3, adds a tombstone, adds a file in PA's `bench/`, and adds `README.md` at the top. `outsideChange {}`.
- Expect: `last` and `live` as M1 has them. `files` has the two user files first, then the projects' files, each part by path: one entry per path that differs and no other, with `change` and `what` right (`memory`, `root`, `deletedEntry`, `bench`), `scope` and `id` read from the path. The changed and added ones carry the title from `live`; the removed one the title from `last`; a root has no title. `unexpected` is `[{ path: "README.md", cut: false }]`. `more` and `unexpectedMore` are 0, and `capped` is absent.
- Runs: [I], PR1.

**T-M4-64 Needs a hold, looked at afresh**
- Verifies: OC (first line), XN6, ER2 (`notHeld`), OC6, OP14, SV4.
- Rows for `outsideChange` and `outsideFile`: `ok`; held, then HG puts `live` back with no `getStatus`; held on X, then HG moves `live` to Y; `unavailable`; `outsideFile` that meets a damaged file of `last` and so makes memory `unavailable`; `starting`, released into a hold, released into `ok`, and not released. PR2: the same for `checkOutside`.
- Expect: `ok` and the put-back row are ERR(`notHeld`, `status`), and the second also sends `ok` to every connection. On the moved row `outsideChange` answers for Y, never X, and every connection gets the new hold. `unavailable`: ERR(`notHeld`, `status`), not `unavailable`. `starting`: the call waits; then it answers the hold, or ERR(`notHeld`, `status`); not released, it is ERR(`notReady`) at the method's own deadline.
- Runs: [I], PR1; `checkOutside` PR2.

**T-M4-65 A thousand files and the rest**
- Verifies: OC1 (`after`, `more`), M4-4, M4-A5 (1,001 files), XN9.
- Rows: 1,000 and 1,001 changed files, 3 of them the user's; 2,500 changed files, 1,200 of them the user's. For each, `after` the first user path, the last user path, the first project path, the 500th path and the last path.
- Expect: `more` is 0, 1 and 1,500 on the first call. Following `after` with the last path of each answer reaches every file once, the user scope's first and then the projects', each by path, and the last answer has `more` 0. The first call holds every user file of the first two rows, and only user files in the third. Each `after` gives the next 1,000 files of that same order, with `more` the number still left; after a project path there is no user file. After the last path, an empty list.
- Runs: [I], PR1.

**T-M4-66 Which titles are sent**
- Verifies: OC1 (titles), M4-3, XN5, M4-A5.
- Rows, as the title of a changed file in `live`: 80 characters; 81; one with a line break (`\u000A` in the header); one with U+202E; one holding `RV1`; one holding `RVK`; a private-key marker line; a file that doesn't parse, whose `last` version has a good title; one that doesn't parse and is new.
- Expect: 80 characters is sent. The next five and the marker have no `title`, and none falls back to the one in `last`. The unparsable one has `last`'s title; the new one none. `path` is there in every row.
- [U] The rule is M2's `check_text(title, Line)`, SZ1's limit and SL's match, in one function.
- Runs: [I] + [U], PR1.

**T-M4-67 No list of secrets, no titles**
- Verifies: OC1, SL2 ("OC1 isn't refused"), M4-A5.
- Steps: MKS unreadable; `outsideChange` and `outsideFile` on HELD(OC-GOOD). Then MKS readable.
- Expect: the list is whole and has no `title` at all; the diff answers. Then titles are back in the next answer, with no restart.
- Runs: [I], PR1.

**T-M4-68 Hostile outside commits stay within the caps**
- Verifies: OC1 (`capped`), P-S1, M1 E5, M4-A5.
- Rows: 100,000 and 100,001 entries; a commit whose folders come to 68 MiB (listed files are not counted, M1 E5); a 1 GiB file outside the layout; a tree object over 8 MiB; `OC-HOSTILE`. For each: `outsideChange`, then `revert` (in PR1, M1's).
- Expect: 100,000 entries are read with no `capped`. The 100,001, 68 MiB and tree rows answer with `capped` naming that cap and only what was read: an answer, never an error. The 1 GiB file is in `unexpected`, its content is never asked for, and nothing is `capped` for it. No allocation is over M1's per-object limits (counting allocator), no answer over 4 MiB. Each can be undone.
- [U] `capped` is a generated union with one name for each of M1 E5's caps, the same names as M1's `tooLarge { what }`; a `what` with no name in it doesn't compile.
- Runs: [I] heavy + [U], PR1.

**T-M4-69 Nothing accepted yet, and no readable `live`**
- Verifies: OC1 (last bullet), OC6 (second bullet), M1 E8.
- Rows: HELD0; `live` deleted; `live` a symbolic ref; `live` at a missing object.
- Expect: HELD0: no `last`, every file `added`. The other three: `live` is `absent`, `foreign` and `foreign`, with every list empty, every count 0 and no text from the ref's content. `outsideFile` on them is ERR(`outsideUnreadable`).
- Runs: [I], PR1.

**T-M4-70 A change too slow to read**
- Verifies: OC2, M4-A5.
- Steps: hold the tree read; FC to 20 s. Then `revert` from the same view (PR2; M1's in PR1).
- Expect: ERR(`notReady`) at 20 s and not before. The undo still works, while the read is still held.
- Runs: [I], PR1.

**T-M4-71 svapna compares the trees itself**
- Verifies: OC1 ("no git diff, external diff or textconv"), P-S18.
- Setup: outside commits whose tree holds `.gitattributes` naming a diff driver, a textconv and a filter. No program is configured: a planted `config` makes memory `unavailable` first (T-M4-41).
- Steps: `outsideChange`, `outsideFile`, and in PR2 `checkOutside`.
- Expect: no git process starts beyond M1's reader. No marker. The answers are the plain bytes' differences.
- Runs: [I], PR1; `checkOutside` PR2.

**T-M4-72 One file's change**
- Verifies: OC3, MD7, A3 S6.
- Steps: `outsideFile` for an added, a removed and a changed file; a change of two far-apart lines in a 100-line body.
- Expect: the added file is all `add`, the removed all `del`. The changed one has `same`, `add` and `del` entries with 3 lines of context and a `skip` with its count between the two places. `cut`, `binary` and `lineEndingsOnly` are false. In each run of changed lines every `del` comes before every `add`. The entries equal those of A3 S6's diff function over the same texts, before its cut, and always in that order: also for a change that A3's view would cut and so show added lines first (T-A3-91).
- Runs: [I], PR1.

**T-M4-73 Every line can be reached**
- Verifies: OC3 (`skip`, 400 entries, 32 KiB), M4-4, M4-A5 (1,500 changed lines), XN9.
- Rows: (a) changes of 400, 401 and 1,500 entries; (b) texts that come to 32,768 bytes and to one more, in ASCII and with a four-byte character across the limit; (c) a 27 KB changed line after 10 KB of other changed lines; (d) a 40 KB line between short changed lines; (e) a file that was short text and is one line of 65,000 bytes in `live`: the checker accepts no file of that size, so `last` can't hold one; (f) a single entry of exactly 32,768 bytes followed by a short one; (g) `skip` past the end.
- Expect: 400 entries and 32,768 bytes come whole, `cut` false. One past either: `cut` true, and the call stops before the entry that would pass the limit. (c): the first call ends before the long line, and the next starts with it. (d): the 40 KB entry comes alone in its call, whole, and the next call goes on after it. (e): the short lines, then the long one alone in its call, whole. (f): the first call holds that entry only. (g): empty, `cut` false.
- In every row, `skip` is the number of entries received so far. Following it until `cut` is false gives every line once, in order, each whole, and in the joined calls each run of changed lines has all its removed lines before its added ones, also where a run lies across two calls or more (rows (a) and (c)): a call may end with `del` entries and the next begin with `del` or `add`, but after a run's first `add` no `del` of that run comes; no call is empty before that, so the walk always ends. No call passes 400 entries, and none passes 32 KiB unless it holds one entry.
- [P] The same over random line lengths from 0 to 65,000 bytes in files of at most 64 KiB: the joined calls equal the uncut diff.
- Runs: [I] + [P], PR1.

**T-M4-74 Binary files and line endings**
- Verifies: OC3 (`binary`, `lineEndingsOnly`), M4-A5.
- Rows: `live` not UTF-8; `last` fine and `live` with a NUL; CRLF against LF and nothing else; CRLF and one changed line; an added file with CRLF; a file that differs only in a missing last line break.
- Expect: the first two: `binary`, no entries. The third: `lineEndingsOnly`, no `add` or `del`. The fourth: the changed line only, `lineEndingsOnly` false. The fifth: false, since it is only for a changed file. The last: never shown as unchanged; either an entry or `lineEndingsOnly` says so.
- Runs: [I], PR1.

**T-M4-75 Only paths from the list**
- Verifies: OC3 (`unknownPath`), OC4, M4-A5.
- Rows for `path`: each `unexpected` path; a file that didn't change; `../memory.state.json`; `user/nodes`; `HEAD`; a path in another letter case; the empty string; a file of OC1's second thousand.
- Expect: the last one answers. Every other is ERR(`unknownPath`); no content is read for it, and SEAM-FS sees no file opened by that name.
- Runs: [I], PR1.

**T-M4-76 Odd paths**
- Verifies: OC1 (`cut`, 100), OC4, ER5, M4-A5 (last sentence), XN9.
- Rows for entries outside the layout: a path of 1,024 and of 1,025 bytes; one whose 1,024th byte is inside a three-byte character; one that isn't UTF-8; one with U+202E and a line break; a folder with a file in it, which is one entry; 100 and 101 entries. The long ones are single names, since M1 lists an unknown folder without opening it.
- Expect: 1,024 is whole with `cut` false. Past it, at most 1,024 bytes, ending on a character boundary, `cut` true. The bad bytes are U+FFFD. Control characters go out raw. 101 entries give 100 and `unexpectedMore` 1.
- Runs: [I], PR1.

**T-M4-77 What can't be read in an outside commit**
- Verifies: OC1, OC3, ER2 (`outsideUnreadable`), M1 E2, M1 E5.
- Rows: a memory file of 65,537 bytes; a blob that is missing; a blob whose bytes were replaced; a subtree that is missing; a subtree whose bytes were replaced; a subtree over 8 MiB.
- Expect: memory stays held, never `unavailable`. In the first three rows `outsideChange` lists the file among the others, with no title from it, and `outsideFile` for it is ERR(`outsideUnreadable`, `path`, `what`); the other files still open. A missing or damaged subtree makes `outsideChange` ERR(`outsideUnreadable`). The one over the cap doesn't: `outsideChange` answers with `capped` (T-M4-68). Undo works in every row, and none of the replaced bytes is in any answer.
- Runs: [I], PR1.

**T-M4-78 The change the user was shown**
- Verifies: OC6, M4-5, AG-M4-5, XN2, ER2 (`staleChange`), M4-A5, M4-A12, OP10, OP11.
- Rows for each of `outsideFile`, `checkOutside`, `acknowledge`, `revert`: `live` and `last` as shown; another `live`; another `last`; `last` left out while there is one; a `last` given on HELD0; `live` `{ absent }` while it is at a commit; not held any more.
- Expect: the first goes on. Not held: ERR(`notHeld`, `status`). All others: ERR(`staleChange`) with the current `status`. In those, nothing is read beyond `check_live()`, no key is read, no git process starts, and nothing is written. Params with no `live` are BAD.
- Runs: [I], PR1 (`outsideFile`), PR2.

**T-M4-79 What accepting would be refused for**
- Verifies: OC5, P-S18, M1 X3a, M4-A12 (the same problems).
- Rows: `OC-GOOD`; an outside commit with an orphan, a body over its cap, a secret, a file that doesn't parse and a new code reference to a missing path; one whose new code references all exist.
- Steps: `checkOutside`, then SNAP of `memory.git` and the state file, then `acknowledge`.
- Expect: none for the first and third. For the second, the same problems in the same order as `acknowledge`'s ERR(`checkFailed`). `checkOutside` leaves both SNAPs equal, sends no status and moves no state.
- Runs: [I], PR2.

**T-M4-80 The order of a check, and of an accept**
- Verifies: OC5 (1 to 6), OP10, AG-M4-2, XN4, ER2 (`outsideNewer`).
- Rows for `checkOutside` and `acknowledge`: a stale `live` with the key store unreadable; a file with `v = 2`, with the key store unreadable; 100,001 entries, the same; an entry outside the layout; a good tree with the key store unreadable; a good tree with a new reference whose symbol holds `RV1`.
- Expect: `staleChange`; ERR(`outsideNewer`, `path`); ERR(`outsideUnreadable`, `what`); ERR(`outsideUnreadable`, `path`); ERR(`secretsUnavailable`); for the check an answer with one `secret` problem, and for the accept ERR(`checkFailed`) with the same one. In the first four MKS is never read, SEAM-IDENT never asked, and no checkout call made. In the last, no git command line holds the value. Memory stays held in all.
- Runs: [I], PR2.

**T-M4-81 A check that takes long holds up nobody**
- Verifies: OC5 (no exclusive lock, 40 s), M4-2, XN7, M4-A12 (last sentence).
- Steps: hold `checkOutside` inside M1's shared read. Open a task in B; `graph` from B. Wait it out. Then ask again and `cancelCheck` it.
- Expect: the task opens with the accepted memory and no wait on FC; `graph` answers. MIXLOG shows no exclusive acquire by the check. An object that never comes is given up by M1 after two requests of 10 s (E3), which is ERR(`outsideUnreadable`, `path`); the 40 s and ERR(`notReady`) are T-M4-28's. The cancelled one is ERR(`cancelled`). The reader serves the next read.
- Runs: [I], PR2.

**T-M4-82 A check with nothing accepted yet**
- Verifies: OC5 ("With no `last`"), M2 CK6.
- Steps: HELD0 whose tree has code references to commits that have gone. `checkOutside`, `acknowledge`.
- Expect: no identity call and no checkout call. No problem for the references. The accept succeeds, and HELD0 becomes `ok`.
- Runs: [I], PR2.

---

## Writes (WR)

**T-M4-83 Refusals come in order**
- Verifies: WR3 (1 to 7), XN3, SL2, NT2.
- Steps: one `create` with everything wrong at once: malformed params, an unknown project, memory held, a stale `base`, a body that starts `+++`, a parent that doesn't exist, the key store unreadable, a new code reference in a hung checkout, and a title over its limit. Fix them one at a time, in that order.
- Expect: BAD; UNKP; ERR(`held`); ERR(`staleBase`); ERR(`badBody`); ERR(`badParent`); ERR(`secretsUnavailable`); then, after the 30 s of gathering, ERR(`checkFailed`) with both problems. Each refusal stops there: the key store is first read at the seventh, the checkout first touched at the eighth, and M1's `write` first called at the eighth.
- Runs: [I], PR2.

**T-M4-84 Two windows save at once**
- Verifies: WR2, WR3 (last paragraph), R20, M1 W4, M4-A11.
- Rows, A and B with the same `base`, both held just before M1's `write` and released together: two edits of A4; edits of A4 and A2; an edit and a delete of A4; a create and a group. Each run 50 times.
- Expect: exactly one commit and one ERR(`staleBase`) whose `commit` is the winner's. The winner's text is stored whole, and nothing of the loser's. The loser's OBJ(H) change is none. Sent again with the new base, the loser's action works or gives its own refusal (the edit of a deleted A4: ERR(`deletedMemory`)).
- Runs: [I], PR2.

**T-M4-85 One base for all memory**
- Verifies: WR2, gap 8.
- Steps: A reads PA; B saves in PB; A saves in PA with its old base. Then A with the new commit.
- Expect: ERR(`staleBase`, B's commit), nothing written; then a commit. The same for `create`, `edit`, `pin`, `relink`, `group`, `delete` and `restore`.
- Runs: [I], PR2.

**T-M4-86 Memory moves while a save is getting ready**
- Verifies: WR3 (6, 7), XN3, M1 W4.
- Steps: hold an `edit` with a new code reference in its gathering. Meanwhile: (a) B saves; (b) HG moves `live`; (c) B calls `startFresh` on memory a guard just made `unavailable`; (d) memory becomes `unavailable`. Release.
- Expect: ERR of `staleBase`; `held`; `staleBase`; `unavailable`. Nothing is written by the edit, and no result gathered for the old tree is used.
- Runs: [I], PR2.

**T-M4-87 An outside commit first seen at a save**
- Verifies: WR3, ST2, M1 X1, M4-A11.
- Steps: HG moves `live`; A, with a good `base`, sends `create`.
- Expect: ERR(`held`, `status`) with the new state; A and B each get one `held`; the outside commit is untouched.
- Runs: [I], PR2.

**T-M4-88 No write in any state but `ok`**
- Verifies: XN3, A5, WR3 step 2, OP13, OP14, ER2, M4-A11 (`starting`), OP12.
- Rows: every method in the table in each of `starting`, held with a `last`, HELD0, `unavailable { guardFailed }`, `unavailable { gitMissing }`, with otherwise good params.
- Expect:

  | Methods | `starting` | held | HELD0 | `guardFailed` | `gitMissing` |
  | --- | --- | --- | --- | --- | --- |
  | `create`, `edit`, `pin`, `relink`, `group`, `delete`, `restore` | `notReady` | `held` | `held` | `unavailable` | `unavailable` |
  | `acknowledge` | `notReady` | works | works | `notHeld` | `notHeld` |
  | `revert` | `notReady` | works | `noLast` | `notHeld` | `notHeld` |
  | `startFresh` | `notReady` | `notAllowed` | works | works | `notAllowed` |
  | `recheck` | `notReady` | works | works | works | works |

  While `starting`, every method of the table gives the one answer, whatever `live`, `last`, `seen` or `base` it carries. Every ERR with a status carries the current one. A refused call moves no ref, writes no object and changes no file.
- Runs: [I], PR2.

**T-M4-89 Writes, accepts and undos during a tidy**
- Verifies: SV4, HK4, A5, M1 W3.
- Steps: hold `gc` at its process; send each of `create`, `pin`, `recheck` and `startFresh`; then, with HG having moved `live` after `gc` began, `acknowledge` and `revert` with the right `live` and `last`. Release after FC + 30 s.
- Expect: none is refused for the tidy, and none starts before it ends. The first three then work, and `startFresh` is ERR(`notAllowed`) since memory is `ok`. The accept and the undo each work on the new hold. `fsck --strict` is clean, and the reader serves reads after.
- Runs: [I], PR2.

**T-M4-90 The answer was lost**
- Verifies: M4-A11 (last sentence), WR2.
- Steps: A sends `create`; the connection breaks after the commit and before the answer. A reconnects and sends the same request.
- Expect: ERR(`staleBase`). One new memory exists, never two. The same for `delete`, `group` and `restore`.
- Runs: [I], PR2.

**T-M4-91 What each write answers**
- Verifies: WR4, OP14, M4-15.
- Expect: `create`, `group` and `restore` `{ commit, id }`; `delete` `{ commit, ids }` with every deleted id; `edit`, `pin` and `relink` `{ commit }`; `acknowledge`, `revert`, `startFresh` and `recheck` the new `MemoryStatus`. `commit` is `live` right after, and the next `graph` returns it.
- Runs: [I], PR2.

**T-M4-92 An action that changes nothing**
- Verifies: WR5, AG-M4-15, M4-A8 (last sentence), ST2.
- Rows: `edit` with the draft as read; the same typed with CRLF and two extra line breaks at the end; `pin` to its present value; `relink` with the stored lists; `restore` of a live, protected memory's newest version with nothing changed; the first row with a stale `base`.
- Expect: the current commit, at once. No key-store read, no identity call, no M1 `write`, no status, no diagnostics beyond the method's line, and `updated` unchanged. The last row is ERR(`staleBase`). Not among these: `restore` of a live memory that isn't `protected`, at its newest version and unchanged, turns the flag on, so it is one commit. In a `relink` of three items with one changed, only that one is rewritten and gets a new `updated`.
- Runs: [I], PR2.

**T-M4-93 What svapna sets**
- Verifies: WR6, WR1, MD8, M4-17 (first note).
- Steps: at `T0` + 1 h, `create`, `edit`, `restore` of a dream's version (SH-ANY), each with a clock that moves 7 s between two readings. A `create` whose draft also holds `author`, `protected`, `created`, `id`, `model` and `immune`; the same on `edit` and `restore`.
- Expect: a new memory has a fresh id from M1's `new_id`, `author: user`, no model, logic or evidence, and `created` = `updated`. An edit keeps id, author, model, logic, evidence and `created`. Every file one action writes, parents and tombstone included, carries one time, in whole seconds. `immune` is false. The extra fields never take effect, whatever the params hold; whether the call is refused or they are ignored is the protocol's, as for every other method.
- Runs: [I], PR2.

**T-M4-94 `protected`**
- Verifies: WR7, A15, M1 W7, M4-A8.
- Rows, from an unprotected memory (SH-ANY fixture): edit of the title, summary, hint, body, code references, each alone; edit of links alone; of the pin alone; of the pin and links together; `pin`; `relink`; a child created, deleted and restored under it; `restore` of an older version. Then the same from a protected one.
- Expect: true after each of the first five and after the restore; unchanged after the others. From protected, always still true. No `root.md` is ever `protected`.
- Runs: [U] + [I], PR2.

**T-M4-95 The first memory in a scope**
- Verifies: WR8, M4-A8 ("create in an empty scope").
- Steps: `create` under `root` in PE, and in the user scope of MV-EMPTY. `restore` into a scope with no `root.md` (an outside change removed it and was accepted under SH-ANY).
- Expect: one commit each, with the memory and that scope's `root.md` from M1's `new_root`, holding one `open` link. A `parent` other than `root` in the empty scope is ERR(`badParent`).
- Runs: [I], PR2.

**T-M4-96 Links keep their places**
- Verifies: WR9, OP1, OP9.
- Steps: `create` under A1; `restore` of a deleted memory under A1; `delete` of A1's middle child.
- Expect: the new link is last. The others keep their order, their `rel` and their bytes. A removed link leaves no gap and moves nothing else.
- Runs: [U], PR2.

---

## The actions (OP)

Cases 97 to 121 check each change set twice: [U] the pure builder against a golden set, and [I] the commit through the pipe: the files, the parent commit, and M1 C1's message byte for byte.

**T-M4-97 Create**
- Verifies: OP1, Q1, WR1, M4-A8.
- Steps: `create` in PA under `root`, then under A1, with code references filled from `head`, a `conflicts` link to U2 and a pin.
- Expect: two files each: the memory and its parent, whose new `open` link is last. Action `create`, actor `user`, `Svapna-Node` for the memory and for A1, none for the root. The draft's links and pin are as sent.
- Runs: [U] + [I], PR2.

**T-M4-98 Where a memory can't go**
- Verifies: OP (the parent rule), ER2 (`badParent`), OP1, OP9.
- Rows for `parent` in `create`, `restore`, and `from` in `group`: a memory of another scope (PB's; the user's, from PA); an unknown id; a deleted id; a benched id; for `restore`, the memory itself.
- A benched id as the memory itself: `pin` and `relink` are ERR(`unknownMemory`). `edit` and `delete` work, since V2.5 D10a SM6 (T-D10a-67).
- Expect: ERR(`badParent`), nothing written. A parent already at 20 `open` links is ERR(`checkFailed`) with `tooMany`, naming the parent.
- Runs: [I], PR2.

**T-M4-99 Edit, and its action word**
- Verifies: OP2, WR6, WR7, M4-A8.
- Rows: the title alone; the pin alone; links alone, reordered, and with a `conflicts` one added; pin and links; title and pin; a code reference removed; everything.
- Expect: the words `edit`, `pin`, `relink`, `relink`, `relink`, `edit`, `edit`, `edit`, `edit`, in that order (the links row gives three). One file changed, the memory's own.
- Runs: [U] + [I], PR2.

**T-M4-100 What an edit can't do**
- Verifies: OP (`id: root`), OP2 (kind, scope), M4-9, M4-A8.
- Rows: another `kind`; `id: root`; an unknown id; a deleted id; A4's id with scope PB.
- Expect: BAD; ERR(`unknownMemory`); ERR(`unknownMemory`); ERR(`deletedMemory`); ERR(`unknownMemory`). `id: root` is `unknownMemory` for `pin`, `deletePreview`, `delete`, `restorePreview` and `restore` too.
- Runs: [I], PR2.

**T-M4-101 Pin and unpin**
- Verifies: OP3.
- Expect: one file, one line changed besides `updated`, action `pin` both ways, `protected` unchanged, history `own: true`.
- Runs: [U] + [I], PR2.

**T-M4-102 Relink across scopes**
- Verifies: OP4, Q9 (a), M4-A8.
- Steps: one request that moves A3 from A1 to A2 in another place, adds U3 to PA's root, reorders the user root and removes A2's `conflicts` link.
- Expect: one commit with those files and no others; `relink`; `Svapna-Project` lines for PA and `user`; each list exactly as sent, in order; `protected` unchanged everywhere.
- Runs: [U] + [I], PR2.

**T-M4-103 Relinks that are refused**
- Verifies: OP4, XN3, M2 LK.
- Rows: a list that leaves A4 with no way to it; a link to `root`; a link to TS; a PA link to B1; a user memory linked to A1; a `conflicts` link on a root; the same link twice; an unknown item id; a deleted one; `id: root` in PE, which has no `root.md`, with a user memory as its one link.
- Expect: the first seven ERR(`checkFailed`) with M2's code and the memory named; then ERR(`unknownMemory`), ERR(`deletedMemory`), ERR(`unknownMemory`). The last makes no `root.md`: only a scope's first memory does (WR8). Moving a link in the same request that makes the orphan reachable again passes.
- Runs: [I], PR2.

**T-M4-104 Group under a new heading**
- Verifies: OP5, Q9 add-on, AG-M4-6, M4-10, M4-A8.
- Steps: PA's root holds open E1, A1, E2, U1, E3. `group { from: root, entries: [E3, U1, E1] }`.
- Expect: one commit with two files. The new `index` memory has an empty body, the typed title, summary and hint, is `protected`, and opens E1, U1, E3 in that order. The root is new memory, A1, E2. The moved memories' files are unchanged, U1's included. Other parents keep their links, and so does a `conflicts` link from `from` to an entry. Action `create`; `own` is true for the new memory and false for `from`.
- The same with `from` A1, and in the user scope.
- Runs: [U] + [I], PR2.

**T-M4-105 A full top level can still be grouped**
- Verifies: OP5, M2 SZ6, M4-A8 ("at its byte cap").
- Steps: PA's root entries at exactly 3,600 bytes. `create` under `root`; then `group` five of them.
- Expect: ERR(`checkFailed`) with `rootTooLarge`, its `limit` and `actual`, and the root named with `id: root`; then one commit.
- Runs: [I], PR2.

**T-M4-106 Entries that can't be grouped**
- Verifies: OP5 (`badEntries`).
- Rows for `entries`: none; 1; 20; 21; one twice; an id `from` links to with `conflicts` only; one it doesn't link to; an unknown id; `root`.
- Expect: 1 and 20 pass. All others ERR(`badEntries`), nothing written.
- Runs: [I], PR2.

**T-M4-107 What a delete would do**
- Verifies: OP6, R21, WR2 (a read), XN9.
- Steps: `deletePreview` of H and K2 in MO, of U1 in MV, and of headings with 200 and 201 orphans. One during a hold.
- Expect: H: `linkedFrom` is the root and O1 (its own links only, not the orphans'), `orphans` is O1, O2, O3 by id, `keepUnder` is the root. K2: no orphans and no `keepUnder`. U1: the links from both projects and the user root. 200 orphans have `orphansMore` 0, 201 give 200 and 1. Nothing is written. While held it answers from the accepted commit.
- [P] Over random graphs with cycles, `orphans` equals the test's own walk from the root without the deleted memory, over `open` links inside the scope; `keepUnder` is never an orphan, and is the nearest `open` parent, ties by id.
- Runs: [I] + [P], PR2.

**T-M4-108 Delete one memory, in every scope that links to it**
- Verifies: OP7, A16, A14, Q22 (a), WR4, M4-A9 (first sentence), M4-A8.
- Steps: `delete` U1 in MV, with U3 kept under the user root; `delete` A4 with no `orphans`, and with an `orphans` choice it doesn't need.
- Expect: U1: one commit. The links from the user root, PA's root, PB's root and B1 are gone, in one commit with three `Svapna-Project` lines. Its tombstone is M1's `Tombstone::for_node`. `version` at its last commit still gives the text. A4 is deleted both times; the choice that isn't needed is ignored.
- Runs: [U] + [I], PR2.

**T-M4-109 Orphans need a choice, and the number must still be right**
- Verifies: OP7 (`wouldOrphan`, `count`), R21, M4-A9.
- Rows for H in MO: no `orphans`; `delete` with `count` 3; 2; 4; `count` 3 after another window added a fourth orphan and the base was refreshed; a heading with 201 orphans and `count` 200, then 201.
- Expect: the first ERR(`wouldOrphan`, `count: 3`); `count` 3 deletes; every wrong number is ERR(`wouldOrphan`) with the true one, 4 and 201 where it is so. The whole number is asked for, not the cut list's 200.
- Runs: [I], PR2.

**T-M4-110 Keep them**
- Verifies: OP7 (`keep`), WR9, AG-M4-6, M4-A9.
- Steps: delete H in MO with `keep` under `root`; under K; under the parent `keepUnder` names where that isn't the root.
- Expect: under `root`, which linked to H: O1 and O2 take H's place, in H's order, and K stays after them. Under K, which didn't: they go last. O3, which H named only with `conflicts`, gets no `open` link and is reached through O1. K2 isn't moved. O1's `open` link to H is gone. Only H is deleted and has a tombstone. The checker accepts, so nothing is orphaned.
- Runs: [U] + [I], PR2.

**T-M4-111 Delete them too**
- Verifies: OP7 (`delete`), M4-A9.
- Steps: delete H in MO with `delete`, with K also holding a `conflicts` link to O2.
- Expect: H, O1, O2 and O3 are gone, and only those. Four tombstones, one each, with one `deleted` time. K's `conflicts` link to O2 is gone and K2 is untouched. `ids` holds the four. Each can be restored on its own.
- Runs: [U] + [I], PR2.

**T-M4-112 Where kept memories can't go**
- Verifies: OP7 (`badParent`), ER2.
- Rows for `under`: H; O3; a PB memory; an unknown id; a deleted id; a benched id; a memory that would pass 20 `open` links; the root at its byte cap.
- Expect: the first six ERR(`badParent`); the last two ERR(`checkFailed`) with `tooMany` and `rootTooLarge`. Nothing is written in any.
- Runs: [I], PR2.

**T-M4-113 A delete never leaves anything unreachable**
- Verifies: OP7, M2 LK5, LK9, M4-A9 ("through a cycle too").
- Steps: [P] over random valid graphs of two scopes with cycles, shared memories and `conflicts` links, delete a random memory with `keep` under a random allowed parent, or with `delete` and the right count.
- Expect: M2's checker finds no problem other than a size cap. After `keep`, the set of memories is the old one less the deleted; after `delete`, less exactly the preview's set. No link in any scope names a deleted id. No new `open` link was a `conflicts` link's.
- Runs: [P], PR2.

**T-M4-114 A delete too large for one commit**
- Verifies: OP7 (`tooManyChanges`), M1 W1.
- Rows: PA with a heading over 498 orphans, and one more memory that links to one of them with `conflicts`; PA with a heading over 499 orphans. Either is 500 memories, the most a project may have. Both with `delete`.
- Expect: the first is 499 memories removed, 499 tombstones and 2 parents, 1,000 changes: one commit. The second is 1,001: ERR(`tooManyChanges`), nothing written. `keep` works on both.
- Runs: [I] heavy, PR2.

**T-M4-115 Deleting a memory whose title holds a secret**
- Verifies: OP7, M2 SE2, SE3, ER4, XN5.
- Steps: store a memory, then set its title's word as `RV1`. `delete` it; then `edit` the title and `delete` again.
- Expect: ERR(`checkFailed`) with `secret` on the tombstone's path, `scope` and `id` read from it, `name` `GITHUB_TOKEN`, and no `title`. Then both succeed.
- Runs: [I], PR2.

**T-M4-116 What a restore would bring back**
- Verifies: OP8, A19, Q23 (a), AG-M4-6, RD6, M4-A10.
- Rows: a live memory at an older version; the same with no `commit`; a deleted memory whose last version links to a live, a deleted, a benched and a never-seen memory, and to a user memory that was deleted; `commit` a `removed` version, the held outside commit, and one past the newest 200.
- Expect: `from` is the version used. `draft` is that version less the links to anything not in `nodes/`. `droppedLinks` lists each with its `rel`, and a `title` only where there is a tombstone. The live memory's `draft.pinned` is the present pin and `deleted` is false with no `parents`. The last three rows are ERR(`unknownVersion`). `kind` is the version's. Nothing is written.
- Runs: [I], PR2.

**T-M4-117 Where a deleted memory can go back**
- Verifies: OP8 (`parents`), M4-A10.
- Steps: a deleted memory that, at its last version, was opened by the root, by two memories at depths 3 and 1, by one since deleted, by one that linked with `conflicts` only, and by a project's memory (for a user one).
- Expect: the root first, then by distance from the root now, ties by id. The deleted one, the `conflicts` one and the other scope's aren't there. With none left the list is empty, and a `restore` under any parent the user picks works.
- Runs: [I], PR2.

**T-M4-118 Restore an older version**
- Verifies: OP9, WR7, M1 C2, M4-A8.
- Steps: `restore` A2 from its second version, unchanged; then with an edited title and one code reference removed; with a `parent`; with another `kind`.
- Expect: one file, `protected`, with `author`, model, logic, evidence and `created` from that version, and the typed text. Action `restore` and one `Svapna-Restore: <A2>`. Its place in the tree is unchanged. With a `parent`, its present one included: ERR(`badParent`). With another `kind`: BAD.
- Runs: [U] + [I], PR2.

**T-M4-119 Bring a deleted memory back**
- Verifies: OP9, Q23 (a), A19, M2 CR7, M4-A10, M4-A8.
- Steps: delete a heading with its two orphans; `restore` one of the three with a parent. With no `parent`. With an id never used. With a title now used by another memory, then changed. With a code reference whose commit has gone (CO-REB), then removed. A second `restore` of the same id with the old base, then a new one.
- Expect: one commit with the memory, the parent's new last link and the tombstone removed; the other two stay deleted. No `parent`: ERR(`badParent`). Never used: ERR(`unknownMemory`). The repeated title: ERR(`checkFailed`, `duplicateTitle` with both `ids`), then it passes. The reference: ERR(`checkFailed`, `codeRefNotFound`), then it passes. The last: `staleBase`, then, the memory being live now, ERR(`badParent`) for its `parent`.
- Runs: [U] + [I], PR2.

**T-M4-120 Accept an outside change**
- Verifies: OP10, A4, Q20, WR3 (gathering), M1 X3, M4-A12.
- Steps: HELD(OC-GOOD) with a new code reference that exists; `acknowledge` as shown. Then HELD with each of M2's refusals, one that a missing checkout causes among them.
- Expect: the new status `ok` at M1's acknowledge commit, whose tree is the outside one's; only references new against `last` were checked. Each refusal: ERR(`checkFailed`) with the problems, memory still held with the same `live` and `last`, B told nothing new, and `revert` still works.
- Runs: [I], PR2.

**T-M4-121 Undo an outside change, however broken**
- Verifies: OP11, OP14, XN3, M1 X4, M4-A12.
- Rows: `OC-GOOD`; `OC-BAD`; `OC-NEWER`; `OC-HOSTILE`; `live` absent; foreign; HELD0. Each with the key store unreadable, the project folders gone and SEAM-IDENT hung.
- Expect: `ok` at `last` in every row but HELD0, which is ERR(`noLast`, `status`). MKS, SEAM-IDENT and the checker are never called. The undone commit is kept under `refs/svapna/rejected/`. `acknowledge` of the absent and foreign rows is ERR(`outsideUnreadable`).
- Runs: [I], PR2.

**T-M4-122 Two windows and a commit put back**
- Verifies: OC6, OP10, OP11, M4-5, AG-M4-5, M4-A12.
- Steps: A and B see the hold from commit L to X. B accepts X, so L becomes L2. HG puts `live` back on X. A, whose card still says L to X, sends `revert { live: X, last: L }`, then `acknowledge` with the same.
- Expect: both ERR(`staleChange`) with the new status (`live` X, `last` L2). Nothing moves. With L2, both work.
- The same race with both windows pressing at once, 50 times: one works, and the other gets `staleChange` or `notHeld`, never a second move.
- Runs: [I], PR2.

**T-M4-123 Start memory fresh**
- Verifies: OP12, M1-P4 (a), S-6, M1 B1, M4-A17.
- Rows, with `seen` right: each reason in M1 B1; `guardFailed` where the found file changed after the app's status, first `path` alone, then `found` too (another plant and a `recheck` from B); HELD0 with no `reasonKind`. With `seen` wrong: another state; another reason; `reasonKind` left out while `unavailable`; memory recovered meanwhile. With `seen` right and memory repaired between M4's check and M1's lock (SEAM-GATE).
- Expect: the first rows give `ok` and empty memory, with the old repo in a `memory.broken-*` folder. The wrong ones give ERR(`notAllowed`) with the current `status`, M1's `start_fresh` isn't called, and nothing in svapna home is moved. The last gives ERR(`notAllowed`) from M1's own judgement. After a fresh start, `version` at an old commit is refused with none of the old text, and a write with an old `base` is ERR(`staleBase`).
- Runs: [I], PR2.

**T-M4-124 Check again**
- Verifies: OP13, M1 S7, M4-A17.
- Rows: a plant that has been removed; one still there; `startCheckFailed` as it was; held; `ok`; `starting`.
- Expect: `ok`; the same reason again; the same; held, with `live` read again; `ok`; ERR(`notReady`). Each of the first five answers with a `MemoryStatus`, and a changed state reaches every connection. No commit is written.
- Runs: [I], PR2.

---

## The text the user types (NT)

[U] cases run `clean` alone; [I] ones send the text and compare `memory.node` and the stored file after the save.

**T-M4-125 Line breaks in a body**
- Verifies: NT1, M1 F8, M4-A13.
- Rows (body in, body stored), with `¶` for LF: `a CRLF b CRLF` to `a¶b¶`; `a CR b` to `a¶b¶`; `a CR CRLF b` to `a¶¶b¶`; `a¶¶¶` to `a¶`; `a CRLF CRLF` to `a¶`; `a` to `a¶`; `a¶` the same; `¶¶a¶` the same; three line breaks to empty; a lone CR to empty; empty to empty; two spaces and `¶` the same.
- Expect: the stored bytes are exactly those, and `memory.node` returns them.
- [P] For random mixes of CR, LF and text: no CR is left; the result is empty or ends in exactly one LF; everything else is in place; cleaning twice changes nothing.
- Runs: [U] + [P] + [I], PR2.

**T-M4-126 A body that starts with `+++`**
- Verifies: NT2, ER2 (`badBody`), M4-A13.
- Rows: `+++`; `+++¶text`; `+++ CRLF text`; `+++ ` with a space after; `++++`; ` +++`; `¶+++`; `text¶+++`.
- Expect: the first three ERR(`badBody`), with nothing written and no key read. The others are stored as typed, with NT1's ending. A title `+++` is stored.
- Runs: [U] + [I], PR2.

**T-M4-127 Soft hyphens and tabs**
- Verifies: NT3, M4-A13.
- Rows: U+00AD at the start, middle and end of the title, summary, hint and body; several together; a tab in the body at the start of a line and inside it; a tab in the title, the summary and the hint; a title of soft hyphens only; a body of soft hyphens and line breaks only. Through `create`, `edit`, `restore` and `group`'s three fields.
- Expect: every U+00AD is gone. A body tab is 4 spaces wherever it stands, a one-line field's tab is one space. The title of soft hyphens is then empty: ERR(`checkFailed`, `empty`). The body is empty. The save succeeds with no message about it.
- Runs: [U] + [I], PR2.

**T-M4-128 Nothing else is changed**
- Verifies: NT4, M2 TX1, ER4 (`codePoint`, `offset`), M4-A13.
- Rows, stored as typed: spaces at both ends of a title; `e` with a combining accent beside `é`; a 79-character title with a double space; a Persian word with U+200C. Refused: U+200B, U+202E, U+0007 and a line break in a title; U+2028 in a body.
- Expect: the first are byte-identical in the file. The refused ones are ERR(`checkFailed`) with `badCharacter`, the `field`, `codePoint`, and `offset` in UTF-8 bytes of the field as cleaned: with a soft hyphen and an `é` before a U+200B, the offset is 2 plus the other bytes before it.
- Runs: [U] + [I], PR2.

**T-M4-129 Code-reference fields**
- Verifies: NT4 (last two sentences), AG-M4-13, M4-A13.
- Rows: U+00AD in `symbol`, `path` and `branch`; a tab in each; a space at the end of `symbol`.
- Expect: only the soft hyphen in `symbol` is removed, and the cleaned symbol is the one searched for. The others are ERR(`checkFailed`) with `badCharacter` (or M2's own code for a `branch`), and start no git process.
- Runs: [U] + [I], PR2.

**T-M4-130 The order of cleaning**
- Verifies: NT6, M4-A13.
- Rows: U+00AD then `+++¶x`; `+` U+00AD `++`; a tab then `+++`; `a¶` U+00AD `¶`; `a` U+00AD then CR.
- Expect: `badBody`; `badBody`; stored as 4 spaces and `+++`; `a¶`; `a¶`.
- Runs: [U], PR2.

**T-M4-131 Text too large to store**
- Verifies: ER2 (`tooLarge`), M4-9, M4-A13.
- Steps: a draft under 64 KiB of text whose file passes 65,536 bytes; a body of 3,000 and 3,001 bytes after cleaning; a body of 2,999 bytes with one tab.
- Expect: ERR(`tooLarge`) with no other field. 3,000 saves; 3,001 and the tab one are ERR(`checkFailed`, `tooLong`) with `limit` and `actual` counted after cleaning.
- Runs: [I], PR2.

**T-M4-132 One place, so every window stores the same**
- Verifies: NT5, M4-A13 (last sentence).
- Steps: save the same CRLF, tab and soft-hyphen text from A and from the relay. [S] Search `app/src` for replacements of these characters in memory drafts.
- Expect: equal bytes. After each save, `memory.node` equals the file. The app changes nothing before it sends.
- Runs: [I] + [S], PR2.

---

## The secret list (SL)

**T-M4-133 A secret in any field is refused by name**
- Verifies: SL1, M2 SE, A17, Q21 (a), M4-A14.
- Rows: `RVK` and `RV1` in a title, summary, hint, body and code-reference symbol, through `create`, `edit`, `restore` and `group`; a private-key marker in a body.
- Expect: ERR(`checkFailed`) with `secret`, the `field`, and `name` `svapna key`, `GITHUB_TOKEN` or `private key`. The problem has no `title` when the title holds it. OBJ(H) is unchanged.
- Runs: [I], PR2.

**T-M4-134 The list is built fresh each time**
- Verifies: SL1, SL3, P-S24.
- Steps, with no restart but the one named: save a memory whose body holds a word W; set a variable `X_TOKEN` to W (SEAM-ENV); edit another memory; edit the first; unset it; edit the first again. Save a key whose value is in a draft, then send the draft; delete the key, send it again; restart, send it again. Change a key's value between two saves. Change SEAM-ENV while a save gathers its code references.
- Expect: the edit of another memory passes; the edit of the first is refused; once unset it passes. The draft is refused, also once the key is deleted, since a key held in this run stays on the list (Claude C1 N5), and passes after the restart. Each save uses the values at its own step 5. MKS is read once per write, per `acknowledge`, per `checkOutside` and per `outsideChange`, and not at start, for a read, or for a write refused earlier.
- Runs: [I], PR2; the `outsideChange` row PR1.

**T-M4-135 When the key store can't be read**
- Verifies: SL2, ER2 (`secretsUnavailable`), M4-A14.
- Steps: MKS unreadable, with `RV1` still in the environment. Every method of OP1 to OP13, `checkOutside`, `outsideChange`, and each read.
- Expect: the seven writes, `acknowledge` and `checkOutside` are ERR(`secretsUnavailable`), with nothing stored and no M1 call. A shorter list is never used: a draft with `RV1` gets the same answer, not `secret`. `revert`, `startFresh`, `recheck`, `outsideChange` (no titles) and the reads work. An action that changes nothing answers as usual. Readable again, the next write works.
- Runs: [I], PR2.

**T-M4-136 The same list as a command's**
- Verifies: SL1 (one function), P2.3 E3, AG-M4-15.
- [U] For one environment (names `API_KEY`, `my_token`, `DB_PASSWORD`, `TOKENS`, `PATH`; values of 7, 8 and 40 characters, one empty) and two held keys, the memory list and a command's list hold the same names and values. [S] Both are built by the same public function of `svapna-agent`.
- Runs: [U] + [S], PR1.

**T-M4-137 No secret value leaves in an error, a log or a notification**
- Verifies: SL3, XN5, LG2, M2 NV5, M4-A14.
- Steps: run T-M4-66, 79, 115, 133 and 135 with the full log level. Add: a secret as a project folder's name met by `head`; in an outside file's path; in a branch name; in params of the wrong type; in a `checkId`.
- Expect: a sweep for MARK over every error, problem, status, notification, `daemon.log` and Tt request finds nothing. No `Debug` form of a request, draft or list shows it. The variable's name is in the problem and in no log line. What RD and OC send as memory text (the stored body, the diff) is as stored; that is the only place it appears.
- Runs: [I], PR2; PR1's methods in PR1.

**T-M4-138 A secret never reaches git's command line**
- Verifies: SL, M2 CR6, OC5.
- Steps: a `create`, an `edit` and an `acknowledge`, each with a new reference whose `symbol`, `path` or `branch` holds `RV1`, beside a clean one.
- Expect: only the clean one is looked up. No argument, stdin or environment value of any git process holds MARK. The problem is `secret` only.
- Runs: [I], PR2.

---

## The checkout (CO)

**T-M4-139 Which folder svapna looks in**
- Verifies: CO1, WT1, M2 GR2, M4-A15, CC7.
- Rows (real identity): a save with a new reference in PA whose folder is there; a project with no record; a record with no root commits; a `lastKnownPath` that is gone; that folder now holding another repo, one that is no project's and one the user said is PB's, or a repo whose config can't be read; a second clone of the same repo at that path; a user memory with none.
- Expect: the first and the second clone are looked up there. The others' references come back unchecked with `noCheckout`, `noCheckout`, `noCheckout`, `mismatched`, `notLocal`. The save is ERR(`checkFailed`) and passes with the reference removed (CC7). The last starts no identity call.
- Runs: [I], PR2.

**T-M4-140 When svapna can't tell whose folder it is**
- Verifies: CO2, M4-A15.
- Rows: SEAM-IDENT `cantTell`, or a real repo git refuses; hung past the deadline. With a save, `checkCodeRefs` and `head`.
- Expect: every reference of that project is `unchecked { gitFailed }`, and M2's resolver isn't called. `head` is ERR(`noHead`, `gitFailed`).
- Runs: [I], PR2.

**T-M4-141 Looking changes nothing**
- Verifies: CO2 (writes nothing), PRJ, M4-A15.
- Steps (real identity): the rows of T-M4-139 and `head`, with the folder moved, and reached through another spelling of its path.
- Expect: every project record, `projects\folders.json` and every `lastKnownPath` are byte-identical, no record is made, and no prompt or folder question reaches any connection. The checkouts are unchanged.
- [R] M4 calls the function issue #187's fix ships, and adds no git call form of its own.
- Runs: [I] + [R], PR2.

**T-M4-142 Once per project for each request**
- Verifies: CO3, WR3 step 6.
- Steps: an `acknowledge` with new references in PA and PB, three each; then the same request again.
- Expect: one identity call per project per request; nothing kept between requests. Both are inside the request's deadline: with PA's hung, PB's references still get an answer within the 30 s in all.
- Runs: [I], PR2.

**T-M4-143 No checkout call under memory's lock**
- Verifies: XN4, CO3, P-S16, M2 GR10, M4-A15.
- Steps: with MIXLOG on, every action with code references, `checkOutside`, `acknowledge`, both forms of `checkCodeRefs`, `head` and `outsideChange`, while another connection writes in a loop.
- Expect: NL over the whole run: no Checkout-mode git call, identity call or key-store read starts or is running between any acquire and its release, shared or exclusive. A save whose checkout hangs doesn't stop the other connection's writes.
- Runs: [I], PR2.

---

## Code references (CC)

**T-M4-144 The whole project's check**
- Verifies: CC1, CC2, M2 ST4 to ST6, M4-A16.
- Setup: PA on CO-MAIN with references of each kind: fine; path gone at the tip; commit gone; symbol in a changed file; symbol in an unchanged one; no branch; on two branches, one shared by ten references.
- Expect: M2's states as given, `stale` and `commitGone` worked out as M2 ST6 says, never by the app. `refs` by id, then `index`, with `index` the place in the memory's list. `tips` lists each branch once, and each `tip` points into it. No symbol search runs. Checking starts after `commit` is compared.
- Runs: [I], PR2.

**T-M4-145 One memory's check**
- Verifies: CC1 (`id`), P-K3, M2 ST5, M4-A16.
- Steps: the same with `id` of a memory with 10 references with symbols.
- Expect: only that memory's references, with symbols `present` or `missing`; never `notCheckedYet`. At most 10 `grep` calls.
- Runs: [I], PR2.

**T-M4-146 Checks that don't run**
- Verifies: CC1 (`staleView`), CC8, RD1, WT1.
- Rows: an older `commit`; `id` `root`, unknown, deleted; a project with no references; a memory with none; held, with `last` as `commit`; held, with the outside commit; HELD0, with no `commit` in the request, once without an `id` and once with one; `unavailable`; no `commit` in the request while there is an accepted one (TQ20).
- Expect: ERR(`staleView`, current commit); ERR(`unknownMemory`) three times; empty lists with no identity or git call, twice; an answer about the accepted memory; ERR(`staleView`); empty lists and no `commit` in the answer, twice (RD1); ERR(`unavailable`); ERR(`staleView`, current commit).
- Runs: [I], PR2.

**T-M4-147 Two windows, one check**
- Verifies: CC5, CC8, M2 ST7, M4-A16.
- Steps: A and B ask for PA's check at the same commit, held in git. A cancels. Then: both cancel; A closes its connection; B asks for one memory's check meanwhile; B asks after a write moved the commit; both ask again one after the other.
- Expect: one set of git processes for the two. A gets ERR(`cancelled`) and B its full answer. When both have gone, the process is stopped. The one-memory check and the one at another commit never share. The later request runs afresh: no answer is kept.
- Runs: [I], PR2.

**T-M4-148 Cancelling**
- Verifies: CC5, SV2 (second point), AG-M4-3, M4-A6.
- Rows: `cancelCheck` sent in the same write as its `checkCodeRefs`, 200 times; the same for `checkOutside`; a cancel after the answer; an unknown id; B cancelling A's id; a second check with a running id; that id again once the first has ended; `checkId` of 1, 64 and 65 characters, empty, with `_`, with `é`; with 8 memory methods running.
- Expect: the first two always end as ERR(`cancelled`), never as a full answer after a lost cancel. The others: `{}`; `{}`; `{}` and A's check goes on; ERR(`busy`), and the first goes on; accepted. 1 and 64 pass, and the rest are BAD, on `cancelCheck` too. The last answers `{}` at once.
- Runs: [I], PR2.

**T-M4-149 A check that runs out of time**
- Verifies: CC1 (20 s, 10 s), CC8 (each waiter's own deadline), M2 ST8.
- Steps: git hung after the first answer; FC to 20 s for a project, 10 s for a memory. B joins A's check 5 s later.
- Expect: an answer, not an error: what was found, and `unchecked { timedOut }` for the rest. A's comes at its 20 s and B's at its own.
- Runs: [I], PR2.

**T-M4-150 Only a warning, and only when asked**
- Verifies: CC3, CC4, A11, Q11 (a), M3 MO3.
- Steps: PA with stale references. Start the daemon; open a task that reads them; tidy; edit their memory's title; an hour of FC. Then one check.
- Expect: no Checkout-mode call before the check. The title's save passes with the stale references untouched. After the check, nothing on disk has changed, and the agent's slot and `memory_open` output are byte-identical to before.
- Runs: [I], PR2.

**T-M4-151 The branch and commit for a new reference**
- Verifies: CC6, Q10, Q11, M2 GR8, M4-A16.
- Rows: CO-MAIN; CO-DET; CO-EMPTY with a record that has no root commits; CO-NOGIT with such a record; a folder that is gone; another project's folder; PC; git missing; a branch name that fails M2's text rule; PZ.
- Expect: `{ branch: "main", commit }`; `{ commit }`; ERR(`noCommits`); ERR(`noHead`, `notGit`); `noHead` with `noCheckout`; with `mismatched`; with `noCheckout`; with `gitMissing`; `{ commit }` with no branch; UNKP. `head` works while memory is held.
- Runs: [I], PR2.

**T-M4-152 A save refused for a reference**
- Verifies: CC7, M2-P1 (a), M2 CR5, ER4 (`index`, `result`, `cause`).
- Rows: the path missing; the symbol missing; the commit missing; a symbol on a folder; the checkout gone; a partial clone; with the bad one third of four. The path missing once more with no key in MKS and no secret in SEAM-ENV, then with a key again.
- Expect: ERR(`checkFailed`) with `codeRefNotFound`, the memory's `id` and `title`, `index` 2 in the last row, `result`, and `cause` when unchecked. Sent again without that reference, the save works. An untouched stale reference beside it is no problem. With no secret at all the problem is the same without its `title` (M2, Errors); with a key again it has it.
- Runs: [I], PR2.

**T-M4-153 One 30-second limit for a whole save**
- Verifies: WR3 step 6, OC5, OP10, M2 GR6, SV4.
- Steps: `acknowledge` with new references in three projects; the first project's git hangs. FC moved.
- Expect: the same deadline, 30 s from the first call, reaches every project's lookup. At 30 s the references of the project whose git hangs are `unchecked { timedOut }`. A project whose folder wasn't worked out in time has `unchecked { gitFailed }` for each of its references (CO2). The answer is ERR(`checkFailed`), not `notReady`. `checkOutside` on the same change answers within its 40 s, also after 30 s of looking, with the same problems and `more` as the refusal.
- Runs: [I], PR2.

---

## Use counts and chat notices (CN)

**T-M4-154 Counts match a count by hand**
- Verifies: CN1, CN2, Q16 (a), M3 RC6, IF3, M4-A18.
- Setup: task files written record by record, with every `at` chosen. PA has 51 finished tasks with a `memory` section, spread over three chats so that no file is in time order; PB has 10, all newer; a third project has 2, newer still. One PA task is abandoned, one opened a memory twice and listed it through two opens, one shows a user memory in PA's list, one names a memory no tree holds and one a deleted memory. Between them stand a finished task with no section, a discarded task and one still open. The two oldest PA tasks have the same `at`.
- (a) Steps: `counts(PA)`, `counts(PB)`, `counts(user)`, and `counts` of a project with no chat.
- Expect: the test's own count over the records it wrote. PA counts its 50 newest; of the two oldest the one with the lower `taskId` is out. The task with no section, the discarded and the open one take no place and add nothing. PB's 10 are PB's alone. The user scope's window is the 50 newest over all projects, so the others push the oldest PA ones out. An answer can also hold ids of the other scope that these tasks used (CN1). Those aren't counts for that scope, so the numbers are checked for the asked scope's own memories only. A memory opened twice in one task counts 1. The project with no chat has `tasks` 0 and no items.
- (b) Shape: `items` is ordered by id, holds no memory with four zeros, and each item is exactly `id`, `shown`, `listed`, `opened`, `declared`. The answer is exactly `tasks` and `items`: no flag and no judgement. A memory that was deleted since, or was never in the tree, is still counted, since only records are read (CN5).
- (c) A deleted chat (CN2, RC6, P1.2 S41, S44): a PA chat with 3 finished tasks is deleted, and `tasks.jsonl` stays. `counts(PA)` and `counts(user)` are the same before and after. Then `deleted.json` loses its `projectId`, as in a chat deleted before the field existed, or holds one that isn't an id: `counts(user)` is still the same, and `counts(PA)` no longer has the 3, so the next 3 older ones take their places. With the id back they count for PA again. Once the folder is gone, neither has them.
- Runs: [I], PR3.

**T-M4-155 Counted when asked, with nothing kept**
- Verifies: CN3, P-S17, LG1, LG2.
- Steps: `counts(PA)`; append a finished task; `counts(PA)`; then put three records that can't be read (cut JSON, a newer `v`, a wrong type) between good ones in two of PA's files; `counts(PA)` and `counts(user)`.
- Expect: the second answer has the new task. SNAP of svapna home is unchanged by the calls, the logs left out. The three are skipped and every good record counted, those after a bad one included. Each of the last two calls gives one diagnostics line with the number 3, and no content, path or id; a call that skipped nothing gives none.
- Files: one of PA's two chats has a `meta.json` that can't be read, then a `tasks.jsonl` that can't be opened. The first counts as one skipped for `counts(PA)`, which leaves its tasks out; `counts(user)` needs no project, so it has them and skips nothing. The second counts as one skipped for both. The other chat's tasks are always counted.
- Runs: [I], PR3.

**T-M4-156 Notices for a chat**
- Verifies: CN4, P2 (a) with its exception, MD9, ST4, M4-A19.
- Setup: a chat with tasks opened as `ok`, `held`, `unavailable` for `guardFailed`, `gitMissing`, `gitTooOld` and `readFailed`, as `notReady`, a held one discarded, a held one abandoned, a held one finished whose `finished` record repeats its state, one still open, and one with no `memory` field. Another chat has a held task of its own.
- Expect: the held, `guardFailed` and `readFailed` ones, discarded, abandoned, finished and open ones included, each once, newest first, each with `taskId`, `state`, and `reasonKind` only when `unavailable`; `more` 0. The `ok`, git, `notReady` and field-less ones aren't there, nor is the other chat's. After a daemon restart the answer is the same. No chat event and no `chat.get` carries it.
- With real tasks: a chat whose tasks open while memory is `ok`, then held by an outside commit, then `unavailable` for a planted file that `memory.recheck` finds (M1 G5: the running reader is not checked again), lists the last two.
- [U] The generated union of `reasonKind` holds M1's reason names and `readFailed`, and nothing else.
- Runs: [I] + [U], PR3.

**T-M4-157 Notices at their cap**
- Verifies: CN4 (200), CN5, XN9, SV6.
- Rows: 200 held tasks; 201; 201 with 5 more left out as `gitMissing`; three records that can't be read among 10 held ones; a chat with no tasks; an unknown chat; a deleted chat; a malformed chat id; no chat id.
- Expect: all with `more` 0; the newest 200 with `more` 1; the same, the 5 not in `more`; the 10, with one diagnostics line that gives the number 3; an empty list with `more` 0; the last four refused with exactly the error `chat.get` gives for the same params.
- Runs: [I], PR3.

**T-M4-158 Both work whatever memory's state**
- Verifies: CN5, M4-A19, XN7.
- Rows: `starting` (held at a start step), held, HELD0, `unavailable` (`guardFailed`, `startCheckFailed`, `newerFormat`, `repoMissing`), git missing, and `ok` while a tidy holds the repo alone.
- Expect: `counts(PA)`, `counts(user)`, `chatNotices` and `counts(PZ)`, which is empty, answer the same as with `ok`, with no call on M1's repo, no git process and no wait: `starting` and the tidy are still held when they answer.
- Runs: [I], PR3.

---

## Errors (ER) and records (LG)

**T-M4-159 Every refusal of M1 and its answer**
- Verifies: ER1, ER2, ER3, MD4, M1 "Errors".
- [U] For each `MemoryError`, returned by SEAM-MEMGATE from a read, a write, `check_outside`, `acknowledge`, `revert` and `start_fresh` as it can occur: `held`, `unavailable`, `notHeld`, `noLast`, `notNow { deadline }`, `staleBase`, `staleAcknowledge`, `checkFailed`, `notFound`, and `tooLarge` map to ER2's rows, with the fields named there and no others. `tooLarge`, `unreadable` and `invalidPath` from `check_outside` or `acknowledge`, and `tooLarge` and `unreadable` of one file in OC3 or `unreadable` of a tree in OC1, are `outsideUnreadable`; `newerFormat` there is `outsideNewer`. `noChange` from a write is WR5's answer.
- [S] Every reason in ER2 has a golden, and the generated union holds exactly ER2's names.
- Runs: [U] + [S], PR1; write rows PR2.

**T-M4-160 Failures that are svapna's own**
- Verifies: ER3, AG-M4-15, LG2, ST2.
- Rows: `git` (each kind, one with stderr holding `NODE-TEXT`), `io`; `emptyChange`, `invalidChange`, `invalidPath`, `notCanonical` from a write; `git` from a write that also made memory `unavailable`.
- Expect: -32603, with no `reason`. One diagnostics line, with no stderr, path, title or value. In the last row every connection also gets the new status. The connection and the daemon go on.
- Runs: [I], PR2. PR1 has the read row `git` (exit), a `history` whose `rev-list` fails; a read meets no `io` and no other kind that can be caused from outside.

**T-M4-161 A problem on the wire**
- Verifies: ER4, AG-M4-13, M4-15, M2 Errors.
- [U] For every problem code of M2 and every parse error of M1: the named fields are there with the right names and no detail is lost: `limit`, `actual`, `index`, `what`, `ids`, `paths`, `codePoint`, `offset`, `name`, `result`, `cause`. `scope` and `id` come from the path; a root's `id` is `root`; a path outside the layout gives neither. `projectPath` is there for a project with a record.
- [U] M2's closing `moreProblems` isn't sent as a problem: its count is added to `more`.
- Runs: [U], PR1 (the start check's), PR2.

**T-M4-162 The problem list's caps**
- Verifies: ER5, XN9, AG-M4-8.
- Rows: 200 and 201 problems at an accept, parse errors among them; 3 parse errors with M2's full 100 and a `moreProblems` of 7; `duplicateTitle` with 20 and 21 ids; `duplicateId` with 20 and 21 paths; a problem path of 1,024 and 1,025 bytes, and one whose cut would split a character.
- Expect: 200 with `more` 0; the first 200 with `more` 1, M1's parse errors first. The third gives 103 problems and `more` 7. 20 ids with no `count`; 21 give 20 and `count` 21. 20 paths at most. Past 1,024 bytes the path is cut on a character boundary with `pathCut`, and `scope` and `id` were read from the whole one. The same for `startCheckFailed` in the status.
- Runs: [U] + [I], PR1 (status), PR2.

**T-M4-168 Why a new code reference was refused**
- Verifies: ER4 (`index`, `result`, `cause`), M2 CR5, M2 GR6, M2 ST, M2 Errors.
- Steps: M1's `write`, on MV with the real checker, gives A4 four new code references. All are `Present` but the third, and the problems it is refused with go through the daemon's own mapping to JSON. PR1 has no method that sends such a problem, since a start check has no base and so no new reference; over the pipe it is T-M4-152.
- Rows for the third: no `refs` at all; no entry for it; an entry under another project; `commitMissing`, `pathMissing`, `symbolOnFolder`, `symbolMissing`; `unchecked` with each of the thirteen causes. One more row has two refused references, with different results.
- Expect: exactly `code: codeRefNotFound`, A4's `path`, `scope`, `id` and `title`, `index` 2 and the `result`, with the `cause` when it is `unchecked` and only then. With no result to tell, neither `result` nor `cause` is there. With no `refs` at all, all four are refused so. Two refused references give two problems, each with its own `index` and `result`. No problem holds a reference's path, symbol or branch.
- Runs: [U] needs git, PR1.

**T-M4-163 Messages say nothing**
- Verifies: ER6, P1.1 W4, M2 Errors.
- Steps: every refusal of this document, with `NODE-TEXT` in params and memory.
- Expect: `message` is one of a fixed set, per code. No `data` field holds memory text but `title`, and `title` is absent when it fails the text rule or holds a secret.
- Runs: [I], PR1, PR2, PR3.

**T-M4-164 One line per method, and no file of its own**
- Verifies: LG1, LG2, P1.1 L5.
- Steps: every method once with success and once refused; a tidy; a refused check with three codes. PR3: `counts` of a malformed project id and `chatNotices` of an unknown chat are the refused ones.
- Expect: one line each with the method, `ok` or the reason's name, and the time taken; for the refused check the codes and their counts. DL holds. SNAP of svapna home changes only in `memory.git`, the state file, `memory-tmp`, `memory.broken-*` and the logs. No chat or task file changes.
- Runs: [I], PR1, PR2, PR3.

---

## Must nots not covered above

**T-M4-165 svapna never decides for the user**
- Verifies: XN8, XN2, B2.
- [I] A daemon left for 48 hours of FC with memory held, then with `startCheckFailed` (for a file that Windows refuses: T-M4-171), with tasks running and windows coming and going.
- Expect: no `acknowledge`, `revert`, `start_fresh`, `recheck` or `write` reaches M1, and no memory is deleted.
- [S] Each of the five is called from one place, its own method's handler. No `write` call site lacks a `base` from the request.
- Runs: [I] + [S], PR2.

**T-M4-171 svapna checks memory again by itself**
- Verifies: OP15, OP13, XN2 (issue 349).
- Setup: a daemon on FC, with a file in `memory.git` that Windows refuses, so memory is `unavailable { guardFailed }`. "Checked" means that M1's `recheck` ran.

  | Row | What happens | Checked |
  |---|---|---|
  | a | the file is refused all the time | 1 minute after the failure was seen, 5 minutes after that, 15 minutes after that, and never again in 48 hours |
  | b | the file is free again before the first check | once; memory is `ok`, and every window gets `memory.changed` |
  | c | free again after the first, and after the second check | twice; three times |
  | d | something wrong was read (a planted hook), or a junction | never |
  | e | no git, an old git, `repoMissing`, `startCheckFailed` | never |
  | f | `held` | never |
  | g | b, and an hour later the file is refused again | the count is new: after 1, 5 and 15 minutes |
  | h | a, and after the third check the user presses "Check again" while the file is free | the user's check gives `ok`; a new refusal starts a new count |
  | i | a, but before the second check a hook is planted and the file is free | the second check finds the hook, and there is no third |
  | j | the daemon stops between two checks | it ends at once |

- Expect: a check looks at everything, as "Check again" does, and looks for no other git. Nothing is accepted, reverted, written or started fresh by it (T-M4-165). In b a task that starts after the good check has memory in its wake, and a task from before it stays without.
- Runs: [I]; the times on FC.

**T-M4-166 The safety rules are M4's to state**
- Verifies: DI1 to DI7, P-S15, M4-16.
- [R] M5's spec and tests cover each of DI1 to DI7, each with a fixture from MX or an outside commit. M4 sends what they need: raw text (T-M4-36), `cut`, `binary`, `lineEndingsOnly`, `capped` and `more` (T-M4-65, 68, 73, 74, 76), an absent title rather than stand-in words (T-M4-35, 66), and closed values as generated unions (T-M4-34).
- Runs: [R], PR1.

**T-M4-167 Where it lives**
- Verifies: "Where it lives", MD2, M4's "Not in M4".
- [S] No new crate and no new config key. [R] The `build` functions take a graph, an action and a time, and nothing else. The only state the hub keeps is in memory: the tidy's times and count, running checks and method counts. No method purges history, moves a memory to another scope or searches its text. PR3 keeps no count and no notice between calls.
- Runs: [S] + [R], PR1, PR2, PR3.

---

## Count

171 cases, T-M4-01 to T-M4-171 (168 follows T-M4-162, 169 and 170 follow T-M4-42, 171 follows T-M4-165). Heavy: 04, 68, 114. [P]: 113, and parts of 46, 52, 73, 107, 125. Review only: 166, and parts of 36, 141, 167. Wall clock: 62 only.

## Coverage map (spec rule to cases)

| Rule | Cases |
| --- | --- |
| UP1 | 03, 04, 05, 06 |
| UP2 | 07, 08 |
| UP3 | 06 |
| UP4 | 03, 08, 43 |
| UP5 | 09, 10 |
| UP6 | 11, 12 |
| HK1 | 19 |
| HK2 | 13, 14, 15, 16 |
| HK3 | 15, 17 |
| HK4 | 18, 29, 89 |
| SV1 | 20, 21 |
| SV2 | 23, 24, 25, 148 |
| SV3 | 26, 27 |
| SV4 | 18, 28, 29, 89, 153, 64 |
| SV5 | 30 |
| SV6 | 31 |
| WT1 | 32, 33, 38, 53, 139, 146 |
| WT2 | 34, 35, 33 |
| WT3 | 36, 169, 170 |
| WT4 | 37 |
| WT5 | 22, 34, 39 |
| WT6 | 40 |
| WT7 | 38 |
| ST1 | 03, 05, 41, 42, 169, 170 |
| ST2 | 03, 39, 43, 44, 45, 46, 87, 160, 08, 92 |
| ST3 | 47 |
| ST4 | 41 (the reason's kind), 156 (chats); drawing is M5's |
| RD1 | 48, 49, 146 |
| RD2 | 50 |
| RD3 | 51, 52, 53 |
| RD4 | 54, 55, 56 |
| RD5 | 57, 58, 59, 28 |
| RD6 | 60, 116 |
| RD7 | 61 |
| RD8 | 62 |
| OC1 | 63, 65, 66, 67, 68, 69, 71, 76, 77 |
| OC2 | 70, 28 |
| OC3 | 72, 73, 74, 75, 77 |
| OC4 | 36, 75, 76 |
| OC5 | 79, 80, 81, 82, 28, 138 |
| OC6 | 64, 69, 78, 122 |
| WR1 | 93, 97, ONE |
| WR2 | 84, 85, 90, 107 |
| WR3 | 83, 84, 86, 87, 88, 25, 120, 142, 153 |
| WR4 | 91, 108 |
| WR5 | 92, 44 |
| WR6 | 93, 99 |
| WR7 | 94, 118, 99 |
| WR8 | 95 |
| WR9 | 96, 110 |
| OP1 | 97, 98, 96 |
| OP2 | 99, 100 |
| OP3 | 101 |
| OP4 | 102, 103, 37 |
| OP5 | 104, 105, 106 |
| OP6 | 107 |
| OP7 | 108, 109, 110, 111, 112, 113, 114, 115 |
| OP8 | 116, 117 |
| OP9 | 118, 119, 96, 98 |
| OP10 | 80, 120, 122, 78 |
| OP11 | 121, 122, 78 |
| OP12 | 123, 88 |
| OP13 | 09, 10, 124, 88 |
| OP15 | 171 |
| OP14 | 25, 91, 121, 64, 88 |
| NT1 | 125 |
| NT2 | 126, 83 |
| NT3 | 127 |
| NT4 | 128, 129 |
| NT5 | 132 |
| NT6 | 130 |
| SL1 | 06, 133, 134, 136 |
| SL2 | 67, 135, 83 |
| SL3 | 134, 137, SX |
| CO1 | 33, 139 |
| CO2 | 140, 141 |
| CO3 | 142, 143 |
| CC1 | 144, 145, 146, 149, 28 |
| CC2 | 144 |
| CC3, CC4 | 150 |
| CC5 | 147, 148, 26 |
| CC6 | 151, 28 |
| CC7 | 152, 139 |
| CC8 | 146, 147, 149 |
| CN1, CN2 | 154 |
| CN3 | 155 |
| CN4 | 156, 157 |
| CN5 | 158 |
| DI1 to DI7 | 166, 36 (drawing is M5's) |
| ER1 | 38, 159, AE |
| ER2 | 159, AE; by reason: `held` 87, 88; `unavailable` 48, 88; `notReady` 18, 28, 88; `busy` 26, 148; `shuttingDown` 11; `staleBase` 84, 85; `staleView` 146; `staleChange` 78, 122; `notHeld` 64, 78; `noLast` 88, 121; `notAllowed` 123; `unknownMemory`, `deletedMemory` 56, 100; `unknownVersion` 60, 116; `unknownPath` 75; `badParent` 98, 112; `badEntries` 106; `badBody` 126; `wouldOrphan` 109; `tooManyChanges` 114; `tooLarge` 131; `checkFailed` 103, 120, 152; `outsideUnreadable` 69, 77, 80; `outsideNewer` 80; `secretsUnavailable` 135; `noHead`, `noCommits` 151; `cancelled` 147, 148 |
| ER3 | 160, 159 |
| ER4 | 161, 168, 115, 128, 152 |
| ER5 | 162, 76 |
| ER6 | 163, AE, 38 |
| LG1 | 155, 164 |
| LG2 | 17, 164, DL, 27, 137, 155, 160 |
| XN1 | 07, 20, 21 |
| XN2 | 38, 78, 165 |
| XN3 | 83, 86, 88, 103, 121 |
| XN4 | 143, 80, NL |
| XN5 | 66, 115, 137, SX |
| XN6 | 48, 60, 64 |
| XN7 | 04, 23, 81 |
| XN8 | 165 |
| XN9 | 31, 50, 55, 61, 65, 73, 76, 107, 157, 162, 35 |
| M4-A1 | 03, 04, 05 |
| M4-A2 | 07, 20, 22 |
| M4-A3 | 39, 42, 169, 43, 45, 46, 47 |
| M4-A4 | 33, 48, 52, 54, 57, 58, 59, 60 |
| M4-A5 | 63, 65, 66, 67, 68, 70, 73, 74, 75, 76, 78 |
| M4-A6 | 23, 26, 30, 148 |
| M4-A7 | 13, 14, 15, 16, 18 |
| M4-A8 | 33, 44, 92, 94, 95, 97, 99, 100, 102, 104, 105, 108, 118, 119 |
| M4-A9 | 108, 109, 110, 111, 113 |
| M4-A10 | 116, 117, 119 |
| M4-A11 | 25, 84, 87, 88, 90 |
| M4-A12 | 78, 79, 81, 120, 121, 122 |
| M4-A13 | 125, 126, 127, 128, 129, 130, 131, 132, 37 |
| M4-A14 | 133, 135, 137 |
| M4-A15 | 139, 140, 141, 143 |
| M4-A16 | 144, 145, 147, 151 |
| M4-A17 | 09, 123, 124, 05 |
| M4-A18 | 154 |
| M4-A19 | 156, 158 |
| "Every PR" | 34 |
| M4-P1 (a), M4-P2 (a), M4-P3 (a) | 127 to 130; 108 to 114; 50 |
| MD1 to MD10 | 13; 16, 167; 23, 24; 159; 34; 62; 72; 93; 156; 14, 27, 28, 37, 55, 58, 61, 65 |
| Fable M4-1 to M4-16 | 07; 81; 66, 76; 65, 73; 78, 122; 137; 25; 13; 88, 100, 131; 57, 104; 58; 33; 08, 10; 141; 31, 41, 161; 166 |
| S-6 | 123 |
| Where it lives; Not in M4 | 167 |

Not covered here, by design: the format, storage, locks and repair (M1); the rules and the resolver's own answers (M2); the slot, the tools and how a record is written (M3); all drawing, wording and badges, DI's display rules included (M5); the identity function itself (issue #187).

## Automation

PR1 to PR3 run in `crates/daemon/tests/m4`, one file per group, with the wire's own cases in `crates/protocol/tests/m4.rs`, the relay's in `app/src-tauri/tests/relay.rs` and the window's method lists in `app/src/tests`. Build M1's spy git first when running the daemon's target alone (`-p svapna-memory --test m1_read_spy`).

| PR2 cases | File | How |
| --- | --- | --- |
| 125 to 130 | `k_typed.rs` | by the text rules alone |
| 91 to 114 | `l_actions.rs` | one table of actions, each row by the rules alone and again through the daemon |
| 107, 113 [P] | `m_orphans.rs` | by the rules, over random graphs |
| 93 to 96, 98, 116, 118, 119 | `r_restores.rs` | by the rules |
| 19, 25, 29, 30, 32, 33, 37, 38, 44, 83 to 95, 107, 115 to 119, 127 to 138 | `n_saves.rs` | the order of a save, locks, two windows, the answer before the status, a closed window, secrets |
| 11, 23, 26, 139 to 153 | `o_refs.rs` | checks and checkouts; M2's fake git stands behind the resolver, and real git answers whose folder it is |
| 10, 64, 78 to 82, 120 to 124 | `p_outside_writes.rs` | an outside change checked, accepted and undone; a fresh start; a recheck |
| 16 (c) to (e), 18, 20, 28, 30, 48 | `b_tidy.rs`, `c_serve.rs`, `f_reads.rs` | PR2's rows of PR1's cases |
| 21, 167 | `s_static.rs` | the [S] parts |

| PR3 cases | File | How |
| --- | --- | --- |
| 154 to 158 | `q_counts.rs` | chats and their records written straight to the home, asked over the pipe; 154 (c) deletes a chat with `chat.delete`; 156 has real tasks too; the log is read in a process of its own |
| 20, 30, 31, 32, 38, 164 | `c_serve.rs`, `d_wire.rs`, `i_errors.rs` | PR3's rows of PR1's cases |
| 21, 167 | `s_static.rs` | the [S] parts |
| 31, 34, 156 [U] | `crates/protocol/tests/m4.rs` | golden JSON and the generated types |
| 22 | `relay.rs`, `cards.test.tsx`, `a4-lines.test.tsx`, `bringback.test.tsx`, T-P1.6-173 | all 28 methods on both lists |
| 171 | `u_again.rs` | the real loop on the moved clock; the file is held open with no sharing |

| Issue 302's cases | File | How |
| --- | --- | --- |
| 41, 43, 169, 170 | `e_status.rs` | what a guard found, over the pipe, with odd and long names on disk; 169's task opened in this state is `q_counts.rs`'s 156 |
| 72, 73, DL | `g_outside.rs` | removed lines first, over every part of a long diff |
| 123 | `p_outside_writes.rs` | a fresh start asked with another file found |
| 34 | `crates/protocol/tests/m4.rs` | golden JSON and the closed list of words |

Not automated, with the reason:

- **10, a newer git on SEAM-PATH.** Git is looked for in the registry before the path, so a test can't put a newer one in its way. The cases check which git runs after each reason instead.
- **140 and 153, an identity call that hangs.** The same: identity runs the installed git. `cantTell` is made with a repo format git refuses, and an identity that gets no time is 153's second project.
- **151, `notGit`.** The labs lie inside a git repo of their own, so a plain folder is `mismatched` there. M2's tests cover the cause.
- **28, the limit of `counts` and `chatNotices`.** Neither waits for memory, so nothing holds them for 10 s. The constant is read in review.
- **123, memory repaired between M4's check and M1's lock.** There is no seam between the two. T-M1-161 covers M1's own judgement.

## Spec questions and rulings

Fable ruled on TQ1 to TQ20 on 19 Dec (TQ1 to TQ19 in `fable-m4m5-testq.md`), and the spec holds them. TQ5, TQ7 and TQ8 changed the default first tested here; the others confirmed it.

| TQ | Ruling | Spec | Cases |
| --- | --- | --- | --- |
| TQ1 | A `parent`, `under` or `from` that is unknown, deleted or benched is `badParent`. | OP | 98, 112 |
| TQ2 | The user scope is always listed first, with zeros when it holds nothing or nothing is accepted yet. | RD2 | 48, 50 |
| TQ3 | A badly formed memory id, commit or closed value is a plain -32602 before anything is read. | WT7 | 38 |
| TQ4 | M2's `moreProblems` is never sent as a problem. Its count is added to `more`. | ER5 | 161, 162 |
| TQ5 | **Changed.** A file that can't be read is still listed, with no title from it, and opening it is `outsideUnreadable { path, what }`. A missing or damaged tree is `outsideUnreadable`. A tree over a cap is `capped`, never an error. | OC1, OC3, ER2 | 68, 77 |
| TQ6 | `capped` is a generated union, one name for each of M1 E5's caps, as in M1's `tooLarge { what }`. | OC1 | 68 |
| TQ7 | **Changed.** A call never ends inside a line. It stops before the first entry that would pass 400 entries or 32 KiB, and an entry that alone passes 32 KiB is sent alone and whole. `skip` counts whole entries. | OC3 | 73 |
| TQ8 | **Changed** for `startFresh`. While `starting`, accept, undo, start fresh and check again are `notReady`, and the OC reads wait. While `unavailable`, the OC reads, accept and undo are `notHeld` with the status. | OC, OP14, ER2 | 64, 88 |
| TQ9 | A `parent` for a memory that still exists is `badParent`. | OP9 | 118, 119 |
| TQ10 | The 64 KiB is the UTF-8 bytes, as sent, of the title, summary, hint, body, every link id and every code-reference string. | WT4 | 37 |
| TQ11 | A body that isn't empty and has no line break at its end gets one LF. | NT1 | 125 |
| TQ12 | `id: root` in a scope with no `root.md` is `unknownMemory` in `relink`. | OP4 | 103 |
| TQ13 | `id: root` is `unknownMemory` in `history` and `version`. | RD5, RD6 | 60 |
| TQ14 | With nothing accepted yet, `commit` is left out of `checkCodeRefs` and of its answer. | CC1 | 146 |
| TQ15 | The reads a write makes for itself wait for a tidy too. | SV4 | 29, 89 |
| TQ16 | Every file the action would write is compared, with `updated` left out. A flag the action would turn on is a change. | WR5 | 92 |
| TQ17 | A failed tidy doesn't clear the count of writes. | HK3 | 17 |
| TQ18 | A field the user may not send never takes effect. M4 adds no rule of its own on refusing or ignoring it. | WR6 | 93 |
| TQ19 | `reasonKind` is one of M1's reason names or M3's `readFailed`, and the union holds both. | CN4 | 156 |
| TQ20 | A `checkCodeRefs` with no `commit` gets empty lists only while nothing is accepted. Once there is a commit, it is `staleView` with that commit. | CC1 | 146 |
| M1 Q42 | `at` is absent on a version whose commit couldn't be read, and so are `actor`, `action` and `own`. | RD5, M1 MR20 | 58 |
