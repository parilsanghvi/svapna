# Spec O2: clone-time install and copied ignored files

**Status:** planner draft, 18 Dec 2026, base f1cf7fc on `claude/project-thread-axxeo8-o2spec` (main 9d36957 plus the O1, O3 and O4 spec commits). It cites the O1 spec as Paril decided it on 13 Dec (a9dbe86, cb7994c), the O4 spec as decided in the PR 174 review (45af4e2), and the O3 planner draft (9001539) with Paril's review answers (O3-Q2 (b), the rest (a)). Not yet reviewed; the Fable reviewer checks it (package plan, O0-S table: "Runs repo code at clone time; copies secrets"). Planner defaults are marked "(planner default, O2-Qn)" and listed under Open questions. The `O2-` prefix keeps them apart from Paril's Q1 to Q15 of 11 Dec, which plain "Qn" means here. Rules that rest on spike K2 (O0-K; not yet run) are marked "(pending K2)".

**Package:** O2 of V2.3 (issue #138), in the [package plan](../plans/v2.3-packages.md) of 11 Dec. **Decided design:** [onboarding-and-gates.md](../deep-dives/onboarding-and-gates.md) section 5, tension 11 and "Risks"; Paril's call Q8 (the install runs without a prompt; its notice line is O8's); the reviewer's settled items S2, S4, S17 and S28 (Paril, no veto, 11 Dec); [architecture.md](../architecture.md) section 2 and section 8 ("Hostile repo at clone time", "Agent code runs before review"); [auto-mode.md](../deep-dives/auto-mode.md) "Installs" and "Bad dependency". **Builds on:** P2.1 (R2 globs, R4 secret names), P2.2 (T3, T5, T6, W1, W7, C1 to C6, B1, S1, S2, G1 to G9, K1 to K4, K6, D1, X1, X2, Y3, Y5, Y9), P2.3 (B, X, E, J, T, K, O, R), P2.4 C1 (the pipe caller check), P2.8 B4 (the bring-back base), A3 (S4 the starting snapshot, G1 the credential reset, D1, M1), O1 (C3, C4, C7, H5, I1, O1-Q14), O4 (M1 to M4, matching).

Auto is released (`AUTO_RELEASED = true`, `crates/protocol/src/auto.rs`; Paril, 11 Dec) and A1 to A4 are merged (`PROTOCOL_VERSION` 9). So of the plan's "Needs from V2.2", only O8's notice bump still holds back O2's Auto path (PR3).

## What this package delivers

Two optional project settings take effect when svapna makes a chat's clone. First, ignored files that match the project's "ignored files to copy" list are copied from the user's checkout into the clone, such as `.env` or a plain `node_modules`. Links, junctions and nested repositories are still skipped, and the copy stops at 200 MB or 20,000 files, saying what it left out. A listed secret-named file is copied: that is what listing `.env` means. The agent still can't read it. Second, the project's install command runs once in the new clone, through the same shell runner as agent commands, with no prompt, for at most 10 minutes. The chat says it is installing, and a first message waits. What the install changed in tracked files becomes one `svapna install` commit, so the first task's diff and bring-back never carry install noise. Auto's list of known scripts still comes from the clone before the install. A failed or stopped install never fails the clone: its tracked changes are put back and the chat goes on. Nothing from the project's settings runs or is copied while those settings wait for the user's acknowledgement.

O2 makes no model call and adds no model-facing text.

## Where it lives (L)

- **L1 Agent crate.** Two new modules in `crates/agent/src/workspace/`: one for the ignored copy (I), one for the install and its commit (J, C). `prepare.rs` calls them between its existing steps: after `copy_in`, before `baseline`, the ignored copy; after `sync_indexes`, the install.
- **L2 Reuse.** The ignored copy reuses `prepare.rs`'s `copy_file` (handle checks, lock retries, temp-then-rename), `fsops.rs`'s link checks and `walk.rs`'s way of finding links and nested repositories without going into them. The install runs through P2.3's runner (`crates/agent/src/shell/run.rs`, `run`), in a command job under the agent job (`crates/winsys/src/job.rs`, reused unchanged). The commit reuses P2.2 K1's staging, guard and `commit_tree` (`commit.rs`, `prepare.rs`); the reset reuses P2.2 D1's discard.
- **L3 Matcher.** Globs are matched by a pure public helper in `svapna-policy` that compiles a validated repo glob list and matches repo-relative paths with P2.1's matcher, as O4 M1 to M4 match (planner default, O2-Q12). No other matcher and no other case folding.
- **L4 Daemon.** `crates/daemon/src/workspaces.rs` passes the config snapshot (F) and the chat's mode into preparation, relays the install stage on `chat.workspace`, and routes `chat.cancel` to a running install (R1). `crates/agent/src/workspace/mod.rs`'s `recover_at_start` handles an install cut off by a restart (R2).
- **L5 Store and protocol.** `crates/store/src/workspace.rs` gains the record fields of D; `crates/protocol/src/workspace.rs` gains the wire fields of P.
- **L6** No new crate, file kind, knob or method. The two settings are O1's (`install`, `copyIgnored`; O1 C3); the time limit is fixed (O1-Q14).

## The config snapshot (F)

- **F1 One read.** After the clone is made and copy-in has finished (P2.2 W3, C1), preparation reads O1 I1's `view` for the chat's project once. The ignored copy and the install both use that snapshot. A config change after it applies to the next clone.
- **F2 Held** (S2; O1 H5). While the state is `changedOutside` or `unreadable`, nothing from the file is used: no ignored file is copied and no install runs (planner default, O2-Q5). The copy report's ignored section says `held: true` (P2), and the install result is `notRun` with reason `configHeld`, since svapna can't tell whether the held file names an install. The chat shows both (PR4). Acknowledging later doesn't run anything in that chat: the install and the copy happen only when a clone is made (deep dive 5).
- **F3 Ok.** While the state is `ok`, `current`'s `copyIgnored` and `install` are used. No file (`exists: false`, O1 C9) gives the defaults: an empty list and no install, so preparation is exactly P2.2's.
- **F4 Read-only chats.** A chat with no clone (P2.2 N1, W7) gets neither the copy nor the install.
- **F5 Every clone.** The rules apply to every clone svapna makes: at `chat.create`, at a run start for a chat that has none yet, at P2.2 W7's second attempt, and after P2.2 N3's `git init`.

## Copying ignored files (I)

- **I1 When** (deep dive 5). After P2.2 C's copy-in and before the baseline commit (C6), within P2.2 C4's 10-minute copy limit, which the two copies share (planner default, O2-Q4). Copied ignored files never enter the baseline commit (I6).
- **I2 Candidates.** Every file in the checkout's working tree that git ignores, by the rules P2.2 C1 honours (`.gitignore`, `info/exclude`, the user's global excludes, read as P2.2 G2 reads), and whose repo-relative path matches an entry of `copyIgnored` (I3). Tracked files are never candidates: copy-in already handles them. The checkout is only read (P2.2 M1).
- **I3 Matching** (S22; O1 C4; O4 M1 to M4). Case-insensitive, with P2.1's matcher, on normalised repo-relative paths, each path matched as a file. A pattern with no slash but a trailing one matches at any depth; one with a leading or middle slash is anchored at the clone's root. So `.env` matches every file named `.env`, and `node_modules/` or `node_modules/**` matches the files below every `node_modules` folder.
- **I4 Exclusions kept** (P2.2 C2, C3, Y3, Y5). As copy-in does, a candidate is skipped and listed when any component of its path is a link, junction or other reparse point on the checkout side or the clone side (`link`), it has more than one hard link (`hardLink`), it lies in a nested repository (`nestedRepo`), it is an online-only placeholder (`onlineOnly`), or it stays locked for 2 seconds (`locked`). The search for candidates never goes into a link, junction or nested repository, so a pnpm-style `node_modules` of junctions yields its junctions as skips, never their targets (deep dive 5, "Cost to know").
- **I5 Listed secrets are copied** (deep dive 5, tension 11; S28). **This amends P2.2 C2,** which skips files whose names P2.1's secret rules match, and Fable's triage of P2.2 Open 3 (A). A candidate whose path has a secret-named component (P2.1 R4: `.env`, `.npmrc`, `*.pem`, `.ssh/` and the rest) is copied like any other. The amendment covers only candidates, that is ignored files matched by `copyIgnored`. A secret-named file that is untracked or modified and not ignored is still skipped by copy-in as P2.2 C2 says, even when a `copyIgnored` entry matches it, since copy-in would put it in the baseline commit (planner default, O2-Q1).
- **I6 Ignored in the clone too** (planner default, O2-Q2). Before copying, svapna asks harness git in the clone (P2.2 G1, G3 to G5) whether each candidate is ignored there, with the clone's own rules. A candidate the clone would not ignore is skipped and listed (`notIgnored`). So no copied file can enter the baseline, the install commit or a task commit, and none can be brought back.
- **I7 The agent's reads.** P2.1 R4's secret-file deny still applies to the agent's reads of a copied file (deep dive 5; wake-loop "Worktrees"). Code the agent writes can still read it; that risk is S28's form line, not O2's.
- **I8 Caps** (S28). The candidates are copied one at a time in byte order of their repo-relative paths. Before each, svapna checks the file's size from its opened handle. If copying it would take the files copied past 20,000, or the bytes copied past 200 MB (200 × 2^20 bytes, planner default, O2-Q3), the copy stops there: that file and every later candidate are left out with reason `countCap` or `sizeCap` (planner default, O2-Q3; pending K2). A file that grows while it is copied, past the bytes left, has its partial copy deleted and counts as the file that hit `sizeCap`. Skipped files (I4, I6) count toward neither cap. The caps apply to the ignored copy only; P2.2's copy-in of non-ignored changes is not capped.
- **I9 Stops and failures** (planner default, O2-Q4). When the shared copy limit passes during the ignored copy, the files already copied stay, and every candidate left is listed under `copyStopped`. An I/O error on one candidate that isn't a skip of I4 skips that candidate with `copyStopped` and goes on. Neither fails the clone. A cancel by `chat.delete` deletes the clone as P2.2 X1 says.
- **I10 Report** (S28; P2.2 C5). The copy report gains an ignored section: files copied, bytes copied, `held` (F2), and the skips. Every skip of I4 and I6 is listed with its reason, and the first candidate a cap or a stop left out is listed with that reason; the rest a cap or a stop left out are only counted (`capSkipped`). The list holds at most 1,000 entries in path order, then a count of the entries left out (planner default, O2-Q3).
- **I11 Not committed.** Copied files stay in the clone as ignored files. P2.2 K1 never stages them, P2.2 D1's discard keeps them, and P2.2 X2 doesn't count them as uncommitted changes.

## The install (J)

- **J1 When** (S4; deep dive 5). When `install` is not empty (F3), after the baseline commit and after P2.2's index sync (`sync_indexes`), as the last step of preparation. The workspace stays `preparing` while it runs, with stage `installing` (P1). It runs once per clone.
- **J2 Where.** The working folder is the clone's start folder (P2.2 T3; P2.3 X5), which preparation has already made (P2.2 Y14 on Q24).
- **J3 Runner** (deep dive 5; S17). Through P2.3's runner, as an agent command runs: a fresh shell of the machine's kind (P2.3 B; Git Bash, else PowerShell), started suspended and placed in the agent job and then in its own command job (P2.3 J1, J2), standard input the null device (X6), output in one pipe (X7), leftovers killed when the shell exits (X11). The text run is `install` exactly (X3). When no shell is known yet, it is found once more first (P2.3 B3).
- **J4 Environment.** P2.3 E1 to E4, held keys removed (E2). In an Auto chat, A3 G1's credential reset too (U1). Held keys the caller can't read refuse the run (E2): the install result is `couldNotStart`.
- **J5 Time limit** (O1-Q14). A fixed 10 minutes. It is not cut to `shell.max_timeout_seconds` (P2.3 T1), as O3 C5 doesn't cut a check. Past it, P2.3 T2 kills the job, and the result is `timedOut`.
- **J6 No prompt** (deep dive 5; Q8). The install is harness-run: the permission engine doesn't judge it, the rules list doesn't apply, no judge is called, and no `permission` record or `started` marker is written. The user approved the exact text in the config.
- **J7 Agent processes.** Every process of the install is inside the agent job, so P2.4 C1's pipe caller check refuses it like any agent process: install code can't call `projectConfig.set` or any other app method.
- **J8 Outcome.** Exit code 0 is `passed` (P2.3 R1). Any other exit code is `failed`, with the exit code. A timeout is `timedOut`. A command that can't start (P2.3 X4's length, R2's launch failure, E2's unreadable keys) is `couldNotStart`. A Stop is `stopped` (R1); a restart is `cutOff` (R2).
- **J9 Output** (S17). The output goes only to the chat's `log.jsonl`, as P2.3 O3's log copy: redacted (P2.3 O4), at most 1 MB (D3). The agent gets none of it. The chat shows the outcome only (P1, O9).
- **J10 Failure never fails the clone** (S4). Every outcome other than `passed` leads to C3, and the workspace becomes `ready`. The only exception is P2.2 G4: if the clone's `.git` fails G4's checks at the commit or the reset, the workspace becomes `damaged` as P2.2 S1 says, since svapna never trusts a tampered git dir.
- **J11 The agent may run it.** After a failure the agent can run the install itself through `run_shell`; that run is judged like any agent command (deep dive 5: "an install it runs asks, in every mode that asks for network"), and what it changes is the task's change.

## The install commit and the reset (C)

- **C1 The tree** (pending K2). Once the install's shell has exited and its job is killed and empty (P2.3 X11), svapna runs P2.2 K1's guard (G4 checks, G5's owned files restored) and stages the clone's work tree as K1 stages it, in svapna's own index (G9), leaving out nested repositories and links (G6, G7). Nothing the install started writes to the clone after this; spike K2 is to show it, with K1's finding for the gate.
- **C2 Pass.** When the install passed and the staged tree differs from the baseline commit's tree, svapna commits it on `svapna/<short>` as one commit with the message `svapna install` and the trailer `svapna-chat: <chat id>`, its only parent the baseline commit, made as P2.2 K3 says (the user's identity or the fallback, never signed, no hooks), written before the branch moves (K1). The commit holds every change K1 would take: tracked files the install changed and untracked files it made that the clone doesn't ignore (planner default, O2-Q7). The install result lists each changed path with its status, as K4 lists them, and K6's flags. When the tree equals the baseline's, there is no install commit.
- **C3 Not passed** (planner default, O2-Q6; pending K2). After `failed`, `timedOut`, `couldNotStart`, `stopped` or `cutOff`, there is no install commit. svapna puts the clone back to the baseline commit as P2.2 D1 discards a task to its start: index and work tree to the baseline's tree, `svapna/<short>` and `HEAD` at the baseline, untracked files the clone doesn't ignore removed. Ignored files the install wrote, such as a partial `node_modules`, stay, as D1 keeps ignored files. The install result lists the tracked paths the reset put back.
- **C4 Flags.** K6's flags raised at C1 to C3 (`configRestored`, `nestedRepoSkipped`, `linkSkipped` and the rest) go on the install result, never fixed silently.
- **C5 Reset failure** (planner default, O2-Q6). If C3's reset can't finish (a timeout, a lock past its retries), the workspace becomes `failed` as P2.2 W7 says, and the partial folder is deleted. A G4 failure is J10's `damaged`.

## Which commit is which (E)

- **E1 The first task's start** (S4). The install commit when there is one, else the baseline commit. **This amends P2.2 T6** ("the baseline commit for a chat's first task") and the open-record and `ensure_start_commit` paths that use it.
- **E2 The bring-back base** (S4). The install commit when there is one, else the baseline commit, for the first change brought back. **This amends P2.8 B4** ("the baseline commit for the first"). So bring-back never writes the install's changes into the user's checkout.
- **E3 The starting snapshot stays pre-install** (S4; A3 S4, Z4). A3 S4's known-run test keeps using P2.2 T5's baseline commit, never the install commit. So in an Auto chat, a script the install wrote or changed is not known and asks with `unpinnedRun`. Ignored copies are not in the baseline either (I11), so a copied script is not known.
- **E4 Recorded commits.** P2.2 G4's check that recorded commits are present covers the install commit too. P2.2 X2's unbrought check uses E2's base as its reference for a chat with no task commit, so the install's own changes never count as uncommitted work. P2.2 D1's discard of a chat's first task restores the install commit's tree.
- **E5 Diffs.** Task diffs (P2.2 K4, O4 I1) are against the task's start commit, so with E1 they never carry install changes (deep dive 5).

## Stop, restart and repair (R)

- **R1 Stop** (S17). `chat.cancel` for a chat whose install is running kills the install's job within one second (P2.3 K1). The install result is `stopped`, C3 resets the clone, and the workspace becomes `ready` (pending K2). It works whether or not a run is waiting on the workspace (planner default, O2-Q8): with no run, `chat.cancel` answers `{}` instead of P1.5's `notRunning`. A run waiting on the workspace stops, as a Stop during `preparing` stops it today (P2.2 W1).
- **R2 Restart** (planner default, O2-Q9; pending K2). A daemon exit kills the install with the agent job (P2.3 J3). Preparation writes the record with stage `installing`, its baseline commit and its copy report before the install starts (D1). At the next start, `recover_at_start` treats a `preparing` record with stage `installing` as an install cut off, not as a failed attempt: install result `cutOff`, C3's reset, state `ready`, `attempts` unchanged. **This amends P2.2 Y9** for that case only; a `preparing` record without the stage is still a failed attempt.
- **R3 Delete.** `chat.delete` during the install cancels preparation as P2.2 X1 does: the install's job is killed and the partial folder is deleted.
- **R4 No re-run.** Repair never runs the install again, and a later run start doesn't either.

## Auto chats (U)

- **U1 Credential reset** (deep dive 5; A3 G1, Z5). When the chat's mode at the install's start is Auto, degraded or not (A3 D1), the install gets G1's three variables, so a private registry that needs a git login fails, and a registry token in the user's profile or a copied `.npmrc` still works. The mode is read once as the install starts; a mode change during it changes nothing.
- **U2 No judge** (Q8). No engine verdict, no S19 `unpinnedRun` stop and no S20 task check apply: the install is not a gate command, and no task exists yet. No `autoVerdict` is stored. The notice says the install runs without the judge (O8).
- **U3 Mode at creation.** A new chat's first mode is O8's (S26). Before O8 merges every new chat starts in Ask (A3 M1), so an Auto install happens only for a clone made later: P2.2 W1's clone at a run start, W7's second attempt, or N3.
- **U4 Order.** Until PR3, an install whose chat is in Auto at its start doesn't run: result `notRun` with reason `autoPending`. PR3 merges after O8's bump-and-copy PR, or in one stack with it, so no build runs a clone-time install in Auto under a notice that leaves it out (plan, "The notice before Auto paths").

## Records (D)

- **D1 Workspace record** (P2.2 B1, amended). `workspace.json` gains:
  - `stage`: `installing` while the install runs, absent otherwise; written before the install starts, with `baselineCommit` and `report` (R2);
  - `installCommit`: the install commit, absent when there is none (C2);
  - `install`: the install result (P3), absent when the snapshot's `install` was empty and the config was `ok`.
  The copy report's ignored section is in `report` (P2). A record without these fields reads as before: no install commit, so E1 and E2 fall back to the baseline.
- **D2 No chat record.** The install writes no `messages.jsonl` or `tasks.jsonl` record (planner default, O2-Q10). It runs before any task, and its outcome lives in the workspace record.
- **D3 Log.** One `log.jsonl` record per install that started: `{ type: "install", outcome, exitCode, timedOut, stopped, leftoversStopped, shell, durationMs, configHash, output }`, with `output` P2.3 O3's log copy and `configHash` O1 H1's hash of the snapshot (F1). The command text is in no record or log line, as O3 C10 keeps it out, since commands may hold secrets (O1 R2).
- **D4 Diagnostics.** One line per preparation that used a non-empty setting: chat id, outcome, ignored files and bytes copied, the cap that stopped the copy if any. Never paths of secret-named files, never the command.

## Protocol (P)

- **P1 `chat.workspace`** (P2.2 S2) gains `stage?: "installing"` while the workspace is `preparing` and the install runs, `installCommit?`, and `install?: InstallResult`. It is sent when the stage starts and when preparation ends, latest-only per chat as today.
- **P2 `CopyReport`** gains `ignored?: IgnoredCopyReport { copied, bytes, held, skipped: [CopySkip], capSkipped, more }`. `more` counts skips left out of the 1,000-entry list (I10). `CopySkipReason` gains `sizeCap`, `countCap`, `notIgnored` and `copyStopped`. In the ignored section, `secret` never appears (I5).
- **P3 `InstallResult { outcome, reason?, exitCode?, durationMs?, changed, changedMore, reset, flags }`.** `outcome` is `passed`, `failed`, `timedOut`, `couldNotStart`, `stopped`, `cutOff` or `notRun`; `reason` is `configHeld` or `autoPending` for `notRun`. `changed` lists C2's paths with statuses for `passed`; `reset` lists C3's restored paths otherwise; each list holds at most 1,000 paths, `changedMore` counts the rest. `flags` are `TaskFlag` values (C4). How the chat words pass or fail is O9's.
- **P4 `chat.cancel`** also answers `{}` and stops the install for a chat whose install is running and no run is going (R1).
- **P5 Bookkeeping.** No new method or notification, so the relay's allow-list and the latest-only keys are unchanged. Types are exported with ts-rs to `app/src/generated/` (P1.1 P2). `PROTOCOL_VERSION` goes up by one for the stack that carries these changes, the next number at merge (plan, "Order and parallel work"). The PR lists every new wire name and on-disk field (P2.4 PR1).

## PR split and order (PR)

- **PR1 Ignored copy.** F, I, P2, D1's `report`, the policy matcher (L3), and the P2.2 C2 amendment. Needs merged: O1's PR1 (the book, I1); spike K2 passed.
- **PR2 Install.** J, C, E, R, D, P1, P3, P4, U4's `autoPending` guard. Needs merged: PR1, O1's PR1; spike K2 passed.
- **PR3 Auto.** U1 lifts U4's guard. Merges after O8's bump-and-copy PR, or in one stack with it (U4). A3 G1 is merged, so nothing else holds it.
- **PR4 App.** The installing line, the install's pass or fail and the ignored section of the copy report are drawn by an app PR after PR2 (planner default, O2-Q13).
- The plan sizes O2 at M (one or two PRs). PR3 is a few lines; it can fold into PR2 if PR2 waits for O8 (O2-Q13).

## Not in O2

- The config file, its fields, caps and states (O1); the onboarding form's lines about the shell, the copied `.env` and the install (O9b; S17, S28); the notice's install line and its bump (O8; Q8).
- An install time-limit setting (O1-Q14), a per-chat install override, or a re-run button.
- Whether orchestrator children install or copy (deep dive 5; architecture open question 3).
- A sandbox for the install (parked; architecture 8).
- Any model-facing text: the agent is not told the install's outcome (planner default, O2-Q11).
- Every screen (PR4, O9).
- Copying anything into the user's checkout, or any change to copy-in of non-ignored files besides I5's scope note.

## Must nots

- **N1** Nothing from the config is copied or run while it is `changedOutside` or `unreadable` (F2; S2).
- **N2** No link, junction, hard-linked file or nested repository is copied or followed (I4; P2.2 M4).
- **N3** No copied ignored file enters a commit or reaches the user's checkout (I6, I11, E2).
- **N4** The ignored copy never passes 20,000 files or 200 MB (I8).
- **N5** The install never gets a permission prompt or a judge call, and never runs outside the agent job (J6, J7, U2).
- **N6** A failed, stopped or cut-off install never fails the clone and never leaves an install commit (J10, C3).
- **N7** A3 S4's starting snapshot never includes the install's changes or copied ignored files (E3).
- **N8** The install's changes never appear in a task diff or a bring-back (E1, E2, E5).
- **N9** No record, log line or diagnostic holds the install command, and the agent never sees the install's output (D3, D4, J9).
- **N10** No Auto install runs before PR3, and PR3 never merges before O8's notice bump (U4).
- **N11** Nothing is written into the user's checkout (P2.2 M1).

## Acceptance checks

Fixture repos in temporary folders and a temporary svapna home; install commands are small bash fixture scripts with no network; junctions and links are made by `winsys` in the test; the agent loop, where used, runs on P1.3's fake provider; no model calls (plan, O2 "Tests"). Timing checks take the best of several runs with generous bounds.

- **O2-A1 Nothing set.** With no config, and with an empty `install` and `copyIgnored`, preparation equals P2.2's: no ignored file copied, no `stage`, no `install`, no install commit; the first task starts at the baseline.
- **O2-A2 Ignored copy.** Globs `.env`, `node_modules/` and `.venv/**` copy an ignored `.env`, a plain npm-style `node_modules` and a venv byte for byte; an ignored file no glob matches is not copied; copied files stay ignored in the clone, are in no commit, and survive a first-task discard; the report's counts and bytes are right. A glob in another letter case (`NODE_MODULES/`) matches.
- **O2-A3 Listed secrets.** A listed ignored `.env` and `.npmrc` are copied; the agent's `read_file` of each is denied (P2.1 R4); the ignored section lists no `secret` skip. An untracked `.env` the checkout doesn't ignore is still skipped by copy-in with `secret`, even when `copyIgnored` lists it.
- **O2-A4 Exclusions.** A pnpm-style `node_modules` of junctions, a symlinked file, a hard-linked file, a nested repository, an online-only placeholder (where the test can make one) and a file locked past 2 seconds are skipped with their reasons; no file under a junction is copied; the checkout is byte-identical afterwards.
- **O2-A5 Not ignored in the clone.** A candidate the clone's rules don't ignore is skipped with `notIgnored` and appears in no commit.
- **O2-A6 Caps.** 20,001 small listed files: the first 20,000 in path order are copied, the rest left out with `countCap`. A listed tree over 200 MB: the copy stops at the file that would pass it, with `sizeCap`. Skips never count toward a cap. The report lists at most 1,000 entries, and `capSkipped` and `more` count the rest. Timed on C: and E: (pending K2).
- **O2-A7 Install pass.** An install script that writes ignored `node_modules/x`, rewrites tracked `package-lock.json` and makes untracked, not-ignored `gen.txt`: one `svapna install` commit with the trailer, its parent the baseline, holding the lockfile and `gen.txt`; `install.changed` lists both; the first task starts at it. After an agent edit, the task diff and the bring-back hold only the agent's change, and the checkout's lockfile is unchanged.
- **O2-A8 Waiting.** `chat.workspace` shows `preparing` with `stage: installing`; a message sent meanwhile waits and runs once the install ends; the fake provider gets no request before.
- **O2-A9 Install failure.** An install that rewrites the lockfile and exits 3: `failed` with exit code 3, the workspace `ready`, the lockfile put back to the baseline and listed in `reset`, ignored files kept, no install commit, the first task at the baseline. The `log.jsonl` record holds the output and the config hash and no command text.
- **O2-A10 Time limit.** With a test seam's short limit, a sleeping install ends `timedOut` and the clone is ready. With `shell.max_timeout_seconds = 2`, a 5-second install passes.
- **O2-A11 Stop** (pending K2). `chat.cancel` during the install's sleep, with a message waiting: the install's tree ends within one second, `stopped`, the half-rewritten lockfile reset, `git status` clean apart from ignored files, the workspace `ready`, the run stopped. With no message waiting, `chat.cancel` answers `{}` and does the same.
- **O2-A12 Restart** (pending K2). The daemon killed during the install: at the next start, `cutOff`, the reset done, the workspace `ready`, `attempts` unchanged, and no second install runs.
- **O2-A13 Held config.** With the config edited outside the app, and again `unreadable`: nothing copied, no install, `held: true`, `install.outcome` `notRun` with `configHeld`. After `projectConfig.acknowledge`, nothing runs in that chat; a new chat copies and installs.
- **O2-A14 Environment.** The install runs in the start folder (`pwd`); a held key and `SVAPNA_HOME` in the daemon's environment are absent; with the keychain unreadable it is `couldNotStart`. In an Ask chat it has no G1 variables. Before PR3, a chat in Auto at install time gets `notRun` with `autoPending`; after PR3, the install sees G1's three variables.
- **O2-A15 Agent job.** The install's grandchild is in the agent job, and a pipe call from it is refused (P2.4 C1).
- **O2-A16 Known scripts** (S4). In an Auto chat, with a fake judge that fails the test if called: a tracked script the install rewrote, committed in the install commit, asks with `unpinnedRun`; the unchanged baseline script doesn't; a copied ignored script asks.
- **O2-A17 Tamper.** An install that sets `core.fsmonitor` in `.git/config`: G5 restores it, `configRestored` is on the result, and the planted program never runs during svapna's calls. An install that writes `.git/objects/info/alternates`: the workspace becomes `damaged`.
- **O2-A18 Delete.** A chat whose only svapna commits are the baseline and the install commit, with no task, has its clone deleted by `chat.delete` (P2.2 X2 sees no uncommitted work). `chat.delete` during the install kills it and deletes the partial folder.
- **O2-A19 Wire and records.** `chat.workspace` with `stage`, `installCommit`, `install` and the ignored section matches golden JSON. A `workspace.json` without the new fields reads, and its chat's first task starts at the baseline. `PROTOCOL_VERSION` is one higher, and the generated TypeScript is fresh.

## Contradictions and gaps in the sources

- **P2.2 C2 and Fable's triage of P2.2 Open 3.** Both skip secret-named files. Deep dive 5 and tension 11 copy listed ones. I5 amends C2 for ignored candidates only; whether it also covers a listed file that isn't ignored is O2-Q1.
- **P2.2 T6, P2.8 B4, P2.2 D1 and X2.** All name the baseline commit as the first task's start, the first bring-back base, the first discard's target and the delete check's reference. S4 makes the install commit those. The plan's O0-D line names only P2.2 C2 for O2; E1, E2 and E4 amend the others.
- **P2.2 Y9.** A chat found `preparing` at start counts as a failed attempt and loses its folder. Read literally, a restart during a 10-minute install would throw the clone away and two restarts would leave the chat `failed`, against S4's "failure never fails the clone". R2 amends Y9 for the install stage (O2-Q9).
- **P2.3 T1 against the fixed 10 minutes.** P2.3 cuts every command to `shell.max_timeout_seconds`, which a user may set below 600 seconds. J5 skips the cut, as O3 C5 does for S10.
- **"Tracked changes"** (plan, deep dive 5) against "task diffs and bring-back never carry install noise" (deep dive 5). An untracked file the install makes, not ignored, is not a tracked change but would land in the first task's diff. C2 commits it too (O2-Q7).
- **A failed install's tracked changes.** Deep dive 5 says a failure doesn't fail the clone and that tracked changes go into the install commit, but not whether a failed install's changes are committed. The plan's K2 expects a stopped install's tracked change to be reset. C3 resets after every outcome but `passed` (O2-Q6).
- **"Stop cancels a running install"** (S17) with no run going. The install starts at `chat.create`, before any message, and P1.5's `chat.cancel` answers `notRunning` without a run (O2-Q8).
- **The ignored copy's failure.** P2.2 C4 fails the clone when copy-in passes 10 minutes; the deep dive says nothing on the ignored copy's own failure (O2-Q4).
- **"A reason per skipped item"** (plan, K2) against a bounded record: 20,001 files past a cap would put every path in `workspace.json` and on the wire. I10 lists 1,000 and counts the rest (O2-Q3).
- **"200 MB"** doesn't say decimal or binary (O2-Q3).
- **A copied file the clone doesn't ignore.** The clone mirrors the checkout's ignore rules (P2.2 W4), but nothing guarantees every rule carries over (a repo-level `core.excludesFile`, for example). I6 checks it (O2-Q2).
- **The plan's O2 Touches** lists `copy.rs`. `crates/agent/src/copy.rs` holds the run-stop copy (P1.4 L7), not file copying; O2 needs no change there. It also leaves out `crates/policy` (L3) and the app (PR4).
- **No app package draws the install.** O9a to O9c list the settings page, onboarding, the gate and review, and O8's notice; none lists the installing line, the install's outcome or the copy report's ignored section (O2-Q13).
- **Where "pass or fail to the chat" goes** isn't said: a header line or a timeline event (O2-Q10).
- **The plan's "Needs from V2.2"** ("Ask and Accept edits paths can land before A3 merges") is met: A1 to A4 are merged. The plan's headline and the deep dive's "What V2.3 needs" still say `AUTO_RELEASED` stays false, which O1 already notes is out of date.
- **"A 10-minute default limit"** (deep dive 5; plan O2) suggests a setting; O1-Q14 settled it as fixed.
- **O3-Q2 (b)** puts S20's task checks in every mode for gate checks. It doesn't reach the install, which runs before any task exists (U2).

## Open questions

For Paril, through the Fable reviewer. Each default is already written into the spec.

- **O2-Q1 Scope of the secret amendment** (I5). (a) Only ignored files matched by `copyIgnored` are copied when secret-named; an untracked or modified secret-named file the repo doesn't ignore keeps P2.2 C2's skip, even when listed. (b) Any listed file is copied, ignored or not: matches "listed secret-named files are copied" literally, but a non-ignored one enters the baseline commit and the agent's git history in the clone. **Recommend (a).**
- **O2-Q2 A candidate the clone doesn't ignore** (I6). (a) Skip it with `notIgnored`: no copied file can be committed. (b) Copy it anyway: simpler, but it then lands in the baseline or a task commit and can be brought back. **Recommend (a).** It adds one harness git call per preparation and a skip reason.
- **O2-Q3 Caps and the report** (I8, I10). (a) Copy in path order and stop at the first file that would pass a cap, the rest counted; 200 MB as 200 × 2^20 bytes; the report lists at most 1,000 skips and counts the rest. (b) Skip only the file that would pass and go on with smaller ones: fills the cap better, but which files arrive depends on sizes, and the run reads every candidate. (c) List every skip: exact, but unbounded on disk and on the wire. **Recommend (a).**
- **O2-Q4 The ignored copy's limit and failure** (I1, I9). (a) It shares P2.2 C4's 10-minute copy limit with copy-in, and neither the limit nor a file's I/O error fails the clone: the rest is listed as `copyStopped`. (b) Its own 10 minutes, failing the clone as C4 does. **Recommend (a):** the copy is a convenience, like the install, and the caps bound it.
- **O2-Q5 A held config** (F2). (a) Nothing from the file: no copy and no install, `notRun` `configHeld`; nothing runs after a later acknowledgement in that chat. (b) The acknowledged values (O1 I1) for the copy, nothing for the install. (c) The acknowledged values for both: but S2 says no install command from the file runs. **Recommend (a),** as O3 B4 does.
- **O2-Q6 A failed install's tracked changes** (C3; pending K2). (a) Reset to the baseline after every outcome but `passed`; ignored files stay; a reset that can't finish fails the clone as P2.2 W7 does (C5). (b) Commit what a failed or timed-out install left, as for a pass: the first task's diff stays clean, but a half-written lockfile becomes the agent's start and the bring-back base, and later diffs may not apply to the checkout. **Recommend (a).**
- **O2-Q7 What the install commit holds** (C2). (a) Everything P2.2 K1 would take, including untracked files the install made that the clone doesn't ignore. (b) Tracked files only, as the deep dive's words say: those new files then show in the first task's diff and its bring-back. **Recommend (a).**
- **O2-Q8 Stop** (R1). (a) `chat.cancel` stops a running install whether or not a run waits, answering `{}` with no run (amends P1.5's `notRunning` for this case); a waiting run stops too, as at `preparing` today. (b) Only through a waiting run: the user must send a message to get a Stop. (c) As (a), but a waiting run goes on once the clone is ready. **Recommend (a).**
- **O2-Q9 A restart during the install** (R2; pending K2). (a) Keep the clone: `cutOff`, reset, `ready`, no attempt counted (amends P2.2 Y9). (b) Y9 as written: a failed attempt, the folder deleted and the whole preparation, install included, run again at the next run start. **Recommend (a).** It adds a `stage` field to `workspace.json`.
- **O2-Q10 Where the outcome lives** (D1, D2, P1). (a) In `workspace.json` and on `chat.workspace`, beside the copy report, shown by the chat's workspace line. (b) A stored chat event in `messages.jsonl`, shown in the timeline: visible in history, but a new event kind with no task. **Recommend (a).**
- **O2-Q11 Telling the agent** (Not in O2). (a) The agent isn't told; the user sees the outcome and can say so. (b) A harness note on the first run after a failed install: the agent may run the install unasked, but it is model-facing text (O0-P) and a prompt change. **Recommend (a).**
- **O2-Q12 The glob matcher** (L3). (a) A pure public helper in `svapna-policy` that compiles a validated repo glob list and matches repo-relative paths, as O4 M1 to M4 match; O4 and O6 may use it too. (b) O2's own matcher in `svapna-agent`: a second matcher, against S22's "P2.1's matcher". **Recommend (a).** It adds a public function to `svapna-policy`, with A1's golden verdict files unchanged.
- **O2-Q13 PR shape and the app** (PR). (a) Three daemon PRs (copy; install; Auto after O8) and one app PR after PR2 for the installing line, the outcome and the ignored section. (b) Two daemon PRs, Auto in PR2, which then waits for O8. (c) The app lines go into O9a. **Recommend (a),** with the app PR folded into O9a if O9a hasn't merged by then.
