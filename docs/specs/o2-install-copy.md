# Spec O2: clone-time install and copied ignored files

**Status:** planner draft, reviewed by Fable 18 Dec; Paril items pending. Draft of 18 Dec 2026, base f1cf7fc on `claude/project-thread-axxeo8-o2spec` (main 9d36957 plus the O1, O3 and O4 spec commits). It cites the O1 spec as Paril decided it on 13 Dec (a9dbe86, cb7994c), the O4 spec as decided in the PR 174 review (45af4e2), and the O3 planner draft (9001539) with Paril's review answers (O3-Q2 (b), the rest (a)). The Fable reviewer settled all 13 open questions and every contradiction (listed under "Settled by the reviewer"); those rules are marked "(Fable, 18 Dec; Paril may veto)". Two items wait for Paril (O2-P1, O2-P2, under "For Paril"); their provisional defaults are marked "(pending Paril, O2-Pn)". The `O2-` prefix keeps them apart from Paril's Q1 to Q15 of 11 Dec, which plain "Qn" means here. Rules that rest on spike K2 (O0-K; not yet run) are marked "(pending K2)"; a ruling on such a rule holds only if the spike passes.

**Package:** O2 of V2.3 (issue #138), in the [package plan](../plans/v2.3-packages.md) of 11 Dec. **Decided design:** [onboarding-and-gates.md](../deep-dives/onboarding-and-gates.md) section 5, tension 11 and "Risks"; Paril's call Q8 (the install runs without a prompt; its notice line is O8's); the reviewer's settled items S2, S4, S17 and S28 (Paril, no veto, 11 Dec); [architecture.md](../architecture.md) section 2 and section 8 ("Hostile repo at clone time", "Agent code runs before review"); [auto-mode.md](../deep-dives/auto-mode.md) "Installs" and "Bad dependency". **Builds on:** P2.1 (R2 globs, R5 the built-in secret-file rules), P2.2 (T3, T5, T6, W1, W7, C1 to C6, B1, S1, S2, G1 to G9, K1 to K4, K6, D1, X1, X2, Y3, Y5, Y9), P2.3 (B, X, E, J, T, K, O, R), P2.4 C1 (the pipe caller check), P2.8 B4 (the bring-back base), A3 (S4 the starting snapshot, G1 the credential reset, D1, M1), O1 (C3, C4, C7, H5, I1, O1-Q14), O4 (M1 to M4, matching, I2's compiled lists), O7 G6 (onboarding chats).

Auto is released (`AUTO_RELEASED = true`, `crates/protocol/src/auto.rs`; Paril, 11 Dec) and A1 to A4 are merged (`PROTOCOL_VERSION` 9). So of the plan's "Needs from V2.2", only O8's notice bump still holds back O2's Auto path (PR3).

## What this package delivers

Two optional project settings take effect when svapna makes a chat's clone. First, ignored files that match the project's "ignored files to copy" list are copied from the user's checkout into the clone, such as `.env` or a plain `node_modules`. Links, junctions and nested repositories are still skipped, and the copy stops at 200 MB or 20,000 files, saying what it left out. A listed secret-named file is copied: that is what listing `.env` means. The agent still can't read it, and no commit svapna makes ever carries it. Second, the project's install command runs once in the new clone, through the same shell runner as agent commands, with no prompt, for at most 10 minutes. The chat says it is installing, and a first message waits. What the install changed becomes one `svapna install` commit, so the first task's diff and bring-back never carry install noise. Auto's list of known scripts still comes from the clone before the install. A failed or stopped install doesn't fail the clone: its tracked changes are put back and the chat goes on. Nothing from the project's settings runs or is copied while those settings wait for the user's acknowledgement.

O2 makes no model call and adds no model-facing text.

## Where it lives (L)

- **L1 Agent crate.** Two new modules in `crates/agent/src/workspace/`: one for the ignored copy (I), one for the install and its commit (J, C). `prepare.rs` calls them between its existing steps: after `copy_in`, before `baseline`, the ignored copy; after `sync_indexes`, the install.
- **L2 Reuse.** The ignored copy reuses `prepare.rs`'s `copy_file` (handle checks, lock retries, temp-then-rename), `fsops.rs`'s link checks and `walk.rs`'s way of finding links and nested repositories without going into them. The install runs through P2.3's runner (`crates/agent/src/shell/run.rs`, `run`), in a command job under the agent job (`crates/winsys/src/job.rs`, reused unchanged). The commit reuses P2.2 K1's staging, guard and `commit_tree` (`commit.rs`, `prepare.rs`); the reset reuses P2.2 D1's discard.
- **L3 Matcher** (Fable, 18 Dec; Paril may veto). Globs are matched by a pure public helper in `svapna-policy` that compiles a validated repo glob list and matches repo-relative paths with P2.1's matcher, as O4 M1 to M4 match. It is the same compiled-list type O4's constructor uses (O4 I2), made public, not a third one. No other matcher and no other case folding. A1's golden verdict files stay byte-identical.
- **L4 Daemon.** `crates/daemon/src/workspaces.rs` passes the config snapshot (F) and the chat's mode into preparation, relays the install stage on `chat.workspace`, and routes `chat.cancel` to a running install (R1). `crates/agent/src/workspace/mod.rs`'s `recover_at_start` handles an install cut off by a restart (R2).
- **L5 Store and protocol.** `crates/store/src/workspace.rs` gains the record fields of D; `crates/protocol/src/workspace.rs` gains the wire fields of P.
- **L6** No new crate, file kind, knob or method. The two settings are O1's (`install`, `copyIgnored`; O1 C3); the time limit is fixed (O1-Q14).
- **L7 The plan's line.** O2's first PR corrects the plan's O2 Touches: no `crates/agent/src/copy.rs` (it holds the run-stop copy, P1.4 L7, not file copying); add `crates/policy` (L3) and the app (PR4) (Fable, 18 Dec; Paril may veto).

## The config snapshot (F)

- **F1 One read.** After the clone is made and copy-in has finished (P2.2 W3, C1), preparation reads O1 I1's `view` for the chat's project once. The ignored copy and the install both use that snapshot. A config change after it applies to the next clone.
- **F2 Held** (S2; O1 H5; Fable, 18 Dec; Paril may veto). While the state is `changedOutside` or `unreadable`, nothing from the file is used: no ignored file is copied and no install runs, as O3 B4 runs nothing. The copy report's ignored section says `held: true` (P2), and the install result is `notRun` with reason `configHeld`, since svapna can't tell whether the held file names an install. The chat shows both (PR4). Acknowledging later doesn't run anything in that chat: the install and the copy happen only when a clone is made (deep dive 5).
- **F3 Ok.** While the state is `ok`, `current`'s `copyIgnored` and `install` are used. No file (`exists: false`, O1 C9) gives the defaults: an empty list and no install, so preparation is exactly P2.2's.
- **F4 No copy, no install.** A chat with no clone (P2.2 N1, W7) gets neither the copy nor the install. Neither does an onboarding chat's clone (O7 G6; Fable, settled under O7-Q9).
- **F5 Every clone.** The rules apply to every other clone svapna makes: at `chat.create`, at a run start for a chat that has none yet, at P2.2 W7's second attempt (a new clone, so the copy and the install run again there, R4), and after P2.2 N3's `git init`.

## Copying ignored files (I)

- **I1 When** (deep dive 5; Fable, 18 Dec; Paril may veto). After P2.2 C's copy-in and before the baseline commit (C6), within P2.2 C4's 10-minute copy limit, which the two copies share. Copied ignored files never enter the baseline commit (I6).
- **I2 Candidates.** Every file in the checkout's working tree that git ignores, by the rules P2.2 C1 honours (`.gitignore`, `info/exclude`, the user's global excludes, read as P2.2 G2 reads), and whose repo-relative path matches an entry of `copyIgnored` (I3). Tracked files are never candidates: copy-in already handles them. The checkout is only read (P2.2 M1).
- **I3 Matching** (S22; O1 C4; O4 M1 to M4). Case-insensitive, with P2.1's matcher, on normalised repo-relative paths, each path matched as a file. A pattern with no slash but a trailing one matches at any depth; one with a leading or middle slash is anchored at the clone's root. So `.env` matches every file named `.env`, and `node_modules/` or `node_modules/**` matches the files below every `node_modules` folder.
- **I4 Exclusions kept** (P2.2 C2, C3, Y3, Y5). As copy-in does, a candidate is skipped and listed when any component of its path is a link, junction or other reparse point on the checkout side or the clone side (`link`), it has more than one hard link (`hardLink`), it lies in a nested repository (`nestedRepo`), it is an online-only placeholder (`onlineOnly`), or it stays locked for 2 seconds (`locked`). The walk for candidates never goes into a link, junction or nested repository, so a pnpm-style `node_modules` of junctions yields its junctions as skips, never their targets (deep dive 5, "Cost to know").
- **I5 Listed secrets are copied** (deep dive 5, tension 11; S28; Fable, 18 Dec; Paril may veto). **This amends P2.2 C2,** which skips files whose names P2.1's secret rules match, and Fable's triage of P2.2 Open 3 (A). A candidate whose path has a secret-named component (P2.1 R5's built-in rules: `.env`, `.npmrc`, `*.pem`, `.ssh/` and the rest) is copied like any other. The amendment covers only candidates, that is ignored files matched by `copyIgnored`. A secret-named file that is untracked or modified and not ignored is still skipped by copy-in as P2.2 C2 says, even when a `copyIgnored` entry matches it, since copy-in would put it in the baseline commit.
- **I6 Ignored in the clone at copy time** (Fable, 18 Dec; Paril may veto). Before copying, svapna asks harness git in the clone (P2.2 G1, G3 to G5) whether each candidate is ignored there, with the clone's own rules. A candidate the clone would not ignore is skipped and listed (`notIgnored`). This check holds only at copy time. A `.gitignore` is a tracked file: if the install or the agent later removes the line that ignores a copied file, K1 would stage it like any non-ignored file. I12 closes that gap (pending Paril, O2-P1).
- **I7 The agent's reads.** P2.1 R5's secret-file deny still applies to the agent's reads of a copied file (deep dive 5; wake-loop "Worktrees"). Code the agent writes can still read it; that risk is S28's form line, not O2's.
- **I8 Order and caps** (S28; Fable, 18 Dec; Paril may veto; pending K2). The walk visits the checkout depth first, each folder's entries in byte order of their names, and candidates are copied one at a time in that order, so the result repeats. Before each, svapna checks the file's size from its opened handle. If copying it would take the files copied past 20,000, or the bytes copied past 200 MB (200 × 2^20 bytes, as Windows shows sizes), the copy stops there: that file and every later candidate are left out with reason `countCap` or `sizeCap`. A file that grows while it is copied, past the bytes left, has its partial copy deleted and counts as the file that hit `sizeCap`. Skipped files (I4, I6) count toward neither cap. The caps apply to the ignored copy only; P2.2's copy-in of non-ignored changes is not capped.
- **I9 Bounded walk** (Fable fix, 18 Dec; Paril may veto). After a cap stops the copy, the walk goes on only to count, for at most 10,000 more entries, then stops. So an ignored tree of a million files is never walked whole to copy 20,000. `capSkipped` (I10) counts the candidates found before the walk stopped, so it is a lower bound ("at least").
- **I10 Stops and failures** (Fable, 18 Dec; Paril may veto). When the shared copy limit passes during the ignored copy, the files already copied stay, and the walk stops; the candidates it had reached are listed under `copyStopped`. An I/O error on one candidate that isn't a skip of I4 skips that candidate with `copyStopped` and goes on. Neither fails the clone. A cancel by `chat.delete` deletes the clone as P2.2 X1 says.
- **I11 Report** (S28; P2.2 C5; Fable, 18 Dec; Paril may veto). The copy report gains an ignored section: files copied, bytes copied, `held` (F2), and the skips. Every skip of I4 and I6 is listed with its reason, and the first candidate a cap or a stop left out is listed with that reason; the rest a cap or a stop left out are only counted (`capSkipped`, at least, I9). The list holds at most 1,000 entries in walk order, then a count of the entries left out.
- **I12 Never committed** (pending Paril, O2-P1). The workspace record keeps the `copyIgnored` globs of the snapshot the copy used (D1 `copiedGlobs`; none when nothing was copied). P2.2 K1, for the install commit (C1) and for every task commit, leaves out of the tree any path that matches them and is not in the baseline commit's tree, and raises the flag `copiedPathLeftOut` on the result. **This amends P2.2 K1.** So a copied file that stops being ignored still never enters a commit, a review diff or a bring-back. P2.2 D1's discard keeps such files, and P2.2 X2 doesn't count them as uncommitted work.

## The install (J)

- **J1 When** (S4; deep dive 5). When `install` is not empty (F3), after the baseline commit and after P2.2's index sync (`sync_indexes`), as the last step of preparation. The workspace stays `preparing` while it runs, with stage `installing` (P1). It runs once per clone.
- **J2 Where** (pending Paril, O2-P2). The working folder is the clone's root, as a check's `folder` is relative to it (O1-Q1) and onboarding proposes the install for it (O7). A chat opened on a subfolder (P2.2 T3) still runs the install at the clone's root. This changes deep dive 5's "in the clone's start folder".
- **J3 Runner** (deep dive 5; S17). Through P2.3's runner, as an agent command runs: a fresh shell of the machine's kind (P2.3 B; Git Bash, else PowerShell), started suspended and placed in the agent job and then in its own command job (P2.3 J1, J2), standard input the null device (X6), output in one pipe (X7), leftovers killed when the shell exits (X11). The text run is `install` exactly (X3). When no shell is known yet, it is found once more first (P2.3 B3).
- **J4 Environment.** P2.3 E1 to E4, held keys removed (E2). In an Auto chat, A3 G1's credential reset too (U1). Held keys the caller can't read refuse the run (E2): the install result is `couldNotStart`.
- **J5 Time limit** (O1-Q14; Fable, 18 Dec; Paril may veto). A fixed 10 minutes. It is not cut to `shell.max_timeout_seconds` (P2.3 T1), as O3 C5 doesn't cut a check. Past it, P2.3 T2 kills the job, and the result is `timedOut`.
- **J6 No prompt** (deep dive 5; Q8). The install is harness-run: the permission engine doesn't judge it, the rules list doesn't apply, no judge is called, and no `permission` record or `started` marker is written. The user approved the exact text in the config.
- **J7 Agent processes.** Every process of the install is inside the agent job, so P2.4 C1's pipe caller check refuses it like any agent process: install code can't call `projectConfig.set` or any other app method.
- **J8 Outcome.** Exit code 0 is `passed` (P2.3 R1). Any other exit code is `failed`, with the exit code. A timeout is `timedOut`. A command that can't start (P2.3 X4's length, R2's launch failure, E2's unreadable keys) is `couldNotStart`. A Stop is `stopped` (R1); a restart is `cutOff` (R2). A job still not empty after P2.3 X11's 5-second wait makes the outcome `failed` with reason `jobNotEmpty`, whatever the exit code (C1).
- **J9 Output** (S17). The output goes only to the chat's `log.jsonl`, as P2.3 O3's log copy: redacted (P2.3 O4), at most 1 MB (D3). The agent gets none of it (Fable, 18 Dec; Paril may veto). The chat shows the outcome only (P1, PR4).
- **J10 A failed install doesn't fail the clone** (S4; Fable fix, 18 Dec; Paril may veto). Every outcome other than `passed` leads to C3, and the workspace becomes `ready`, with two exceptions, both fail-closed: a reset that can't finish makes the workspace `failed` (C5), and a clone whose `.git` fails P2.2 G4's checks at the commit or the reset becomes `damaged` (P2.2 S1), since svapna never trusts a tampered git dir. After C5's `failed`, P2.2 W7's second attempt makes a new clone and runs the copy and the install again (F5).
- **J11 The agent may run it.** After a failure the agent can run the install itself through `run_shell`; that run is judged like any agent command (deep dive 5: "an install it runs asks, in every mode that asks for network"), and what it changes is the task's change.

## The install commit and the reset (C)

- **C1 The tree** (pending K2). Once the install's shell has exited and its job is killed and empty (P2.3 X11), svapna runs P2.2 K1's guard (G4 checks, G5's owned files restored) and stages the clone's work tree as K1 stages it, in svapna's own index (G9), leaving out nested repositories and links (G6, G7) and I12's copied paths (pending Paril, O2-P1). Nothing the install started writes to the clone after this; spike K2 is to show it, with K1's finding for the gate. When the job is still not empty after X11's 5-second wait, no tree is taken and no install commit is made: the outcome is `failed` with `jobNotEmpty` (J8), and C3 applies (Fable fix, 18 Dec; Paril may veto).
- **C2 Pass** (Fable, 18 Dec; Paril may veto). When the install passed and the staged tree differs from the baseline commit's tree, svapna commits it on `svapna/<short>` as one commit with the message `svapna install` and the trailer `svapna-chat: <chat id>`, its only parent the baseline commit, made as P2.2 K3 says (the user's identity or the fallback, never signed, no hooks), written before the branch moves (K1). The commit holds every change K1 would take: tracked files the install changed and untracked files it made that the clone doesn't ignore. The install result lists each changed path with its status, as K4 lists them, and K6's flags. When the tree equals the baseline's, there is no install commit.
- **C3 Not passed** (Fable, 18 Dec; Paril may veto; pending K2). After `failed`, `timedOut`, `couldNotStart`, `stopped` or `cutOff`, there is no install commit. svapna puts the clone back to the baseline commit as P2.2 D1 discards a task to its start: index and work tree to the baseline's tree, `svapna/<short>` and `HEAD` at the baseline, untracked files the clone doesn't ignore removed. Ignored files the install wrote, such as a partial `node_modules`, stay, as D1 keeps ignored files. The install result lists the tracked paths the reset put back.
- **C4 Flags.** K6's flags raised at C1 to C3 (`configRestored`, `nestedRepoSkipped`, `linkSkipped`, `copiedPathLeftOut` and the rest) go on the install result, never fixed silently.
- **C5 Reset failure** (Fable, 18 Dec; Paril may veto). If C3's reset can't finish (a timeout, a lock past its retries), the workspace becomes `failed` as P2.2 W7 says, and the partial folder is deleted. This fails closed. A G4 failure is J10's `damaged`.

## Which commit is which (E)

- **E1 The first task's start** (S4; Fable, 18 Dec; Paril may veto). The install commit when there is one, else the baseline commit. **This amends P2.2 T6** ("the baseline commit for a chat's first task") and the open-record and `ensure_start_commit` paths that use it.
- **E2 The bring-back base** (S4; Fable, 18 Dec; Paril may veto). The install commit when there is one, else the baseline commit, for the first change brought back. **This amends P2.8 B4** ("the baseline commit for the first"). So bring-back never writes the install's changes into the user's checkout. A task that also changes a lockfile the install rewrote is diffed against the rewritten one, and may not apply cleanly to the checkout: that follows from S4 as decided.
- **E3 The starting snapshot stays pre-install** (S4; A3 S4, Z4). A3 S4's known-run test keeps using P2.2 T5's baseline commit, never the install commit. So in an Auto chat, a script the install wrote or changed is not known and asks with `unpinnedRun`. Ignored copies are not in the baseline either (I6), so a copied script is not known.
- **E4 Recorded commits** (Fable, 18 Dec; Paril may veto). P2.2 G4's check that recorded commits are present covers the install commit too. P2.2 X2's unbrought check uses E2's base as its reference for a chat with no task commit, so the install's own changes never count as uncommitted work. P2.2 D1's discard of a chat's first task restores the install commit's tree. The plan's O0-D line gains these amendments beside P2.2 C2.
- **E5 Diffs.** Task diffs (P2.2 K4, O4 I1) are against the task's start commit, so with E1 they never carry install changes (deep dive 5).

## Stop, restart and repair (R)

- **R1 Stop** (S17; Fable, 18 Dec; Paril may veto). `chat.cancel` for a chat whose install is running kills the install's job within one second (P2.3 K1). The install result is `stopped`, C3 resets the clone, and the workspace becomes `ready` (pending K2). It works whether or not a run is waiting on the workspace, since the install runs before any run exists: with no run, `chat.cancel` answers `{}` instead of P1.5's `notRunning`, which this amends for this case only. A run waiting on the workspace stops, as a Stop during `preparing` stops it today (P2.2 W1).
- **R2 Restart** (Fable, 18 Dec; Paril may veto; pending K2). A daemon exit kills the install with the agent job (P2.3 J3). Preparation writes the record with stage `installing`, its baseline commit and its copy report before the install starts (D1). At the next start, `recover_at_start` treats a `preparing` record with stage `installing` as an install cut off, not as a failed attempt: install result `cutOff`, C3's reset, state `ready`, `attempts` unchanged. **This amends P2.2 Y9** for that case only; a `preparing` record without the stage is still a failed attempt.
- **R3 Delete.** `chat.delete` during the install cancels preparation as P2.2 X1 does: the install's job is killed and the partial folder is deleted.
- **R4 No re-run in a clone.** Repair never runs the install again in the same clone, and a later run start doesn't either. Only a new clone (P2.2 W7's second attempt, F5) runs it again.

## Auto chats (U)

- **U1 Credential reset** (deep dive 5; A3 G1, Z5). When the chat's mode at the install's start is Auto, degraded or not (A3 D1), the install gets G1's three variables, so a private registry that needs a git login fails, and a registry token in the user's profile or a copied `.npmrc` still works. The mode is read once as the install starts; a mode change during it changes nothing.
- **U2 No judge** (Q8; Fable, 18 Dec; Paril may veto). No engine verdict, no S19 `unpinnedRun` stop and no S20 task check apply: the install is not a gate command, and no task exists yet, so O3-Q2 (b)'s every-mode S20 can't reach it. No `autoVerdict` is stored. The notice says the install runs without the judge (O8).
- **U3 Mode at creation.** A new chat's first mode is O8's (S26). Before O8 merges every new chat starts in Ask (A3 M1), so an Auto install happens only for a clone made later: P2.2 W1's clone at a run start, W7's second attempt, or N3.
- **U4 Order.** Until PR3, an install whose chat is in Auto at its start doesn't run: result `notRun` with reason `autoPending`. PR3 merges after O8's bump-and-copy PR, or in one stack with it, so no build runs a clone-time install in Auto under a notice that leaves it out (plan, "The notice before Auto paths").

## Records (D)

- **D1 Workspace record** (P2.2 B1, amended). `workspace.json` gains:
  - `stage`: `installing` while the install runs, absent otherwise; written before the install starts, with `baselineCommit` and `report` (R2);
  - `installCommit`: the install commit, absent when there is none (C2);
  - `install`: the install result (P3), absent when the snapshot's `install` was empty and the config was `ok`;
  - `copiedGlobs`: the `copyIgnored` globs of the snapshot the ignored copy used, absent when nothing was copied (I12; pending Paril, O2-P1).
  The copy report's ignored section is in `report` (P2). A record without these fields reads as before: no install commit, so E1 and E2 fall back to the baseline.
- **D2 Version** (Fable fix, 18 Dec; Paril may veto). A record that carries `installCommit` (or `copiedGlobs`) is written with `v` 2, so an older daemon that would take the baseline as the bring-back base, and write install changes into the user's checkout, fails instead with P2.2 B1's typed error. A record without them keeps `v` 1 and its bytes. **This amends P2.2 B1's `v` 1.**
- **D3 No chat record** (Fable, 18 Dec; Paril may veto). The install writes no `messages.jsonl` or `tasks.jsonl` record. It runs before any task, and its outcome lives in the workspace record.
- **D4 Log.** One `log.jsonl` record per install that started: `{ type: "install", outcome, exitCode, timedOut, stopped, leftoversStopped, shell, durationMs, configHash, output }`, with `output` P2.3 O3's log copy and `configHash` O1 H1's hash of the snapshot (F1). The command text is in no record or log line, as O3 C10 keeps it out, since commands may hold secrets (O1 R2). P2.3's redaction knows only environment values, so a secret the install prints from a copied `.env` is not redacted: that is S28's stated limit.
- **D5 Diagnostics.** One line per preparation that used a non-empty setting: chat id, outcome, ignored files and bytes copied, the cap that stopped the copy if any. Never paths of secret-named files, never the command.

## Protocol (P)

- **P1 `chat.workspace`** (P2.2 S2) gains `stage?: "installing"` while the workspace is `preparing` and the install runs, `installCommit?`, and `install?: InstallResult`. It is sent when the stage starts and when preparation ends, latest-only per chat as today.
- **P2 `CopyReport`** gains `ignored?: IgnoredCopyReport { copied, bytes, held, skipped: [CopySkip], capSkipped, more }`. `capSkipped` is a lower bound (I9); `more` counts skips left out of the 1,000-entry list (I11). `CopySkipReason` gains `sizeCap`, `countCap`, `notIgnored` and `copyStopped`. In the ignored section, `secret` never appears (I5).
- **P3 `InstallResult { outcome, reason?, exitCode?, durationMs?, changed, changedMore, reset, flags }`.** `outcome` is `passed`, `failed`, `timedOut`, `couldNotStart`, `stopped`, `cutOff` or `notRun`; `reason` is `jobNotEmpty` for `failed` (J8), and `configHeld` or `autoPending` for `notRun`. A record written between PR2 and PR3 may hold `autoPending`, so readers keep the value after PR3 (Fable fix, 18 Dec). `changed` lists C2's paths with statuses for `passed`; `reset` lists C3's restored paths otherwise; each list holds at most 1,000 paths, `changedMore` counts the rest. `flags` are `TaskFlag` values (C4).
- **P4 `TaskFlag`** gains `copiedPathLeftOut` (I12; pending Paril, O2-P1).
- **P5 `chat.cancel`** also answers `{}` and stops the install for a chat whose install is running and no run is going (R1).
- **P6 Bookkeeping.** No new method or notification, so the relay's allow-list and the latest-only keys are unchanged. Types are exported with ts-rs to `app/src/generated/` (P1.1 P2). `PROTOCOL_VERSION` goes up by one for the stack that carries these changes, the next number at merge (plan, "Order and parallel work"). The PR lists every new wire name and on-disk field (P2.4 PR1).

## PR split and order (PR)

- **PR1 Ignored copy.** F, I (with I12's K1 amendment), P2, P4, D1's `report` and `copiedGlobs`, D2, the policy matcher (L3), the P2.2 C2 amendment and L7's plan line. Needs merged: O1's PR1 (the book, I1); spike K2 passed.
- **PR2 Install.** J, C, E, R, D, P1, P3, P5, U4's `autoPending` guard. Needs merged: PR1, O1's PR1; spike K2 passed.
- **PR3 Auto.** U1 lifts U4's guard. Merges after O8's bump-and-copy PR, or in one stack with it (U4). A3 G1 is merged, so nothing else holds it.
- **PR4 App** (Fable, 18 Dec; Paril may veto). The installing line, the install's pass or fail, the held line and the ignored section of the copy report go to O9a if O9a hasn't merged by then, else to O2's own app PR after PR2. Deep dive 5 fixes only "Preparing the workspace: installing"; the other strings need Paril's approval when that PR drafts them.

## Not in O2

- The config file, its fields, caps and states (O1); the onboarding form's lines about the shell, the copied `.env` and the install (O9b; S17, S28); the notice's install line and its bump (O8; Q8).
- An install time-limit setting (O1-Q14), an install folder setting (O2-P2), a per-chat install override, or a re-run button.
- Whether orchestrator children install or copy (deep dive 5; architecture open question 3).
- A sandbox for the install (parked; architecture 8). Install code runs with the user's rights and can write anything in svapna home; O1's hold catches a changed config while the daemon runs (O8-P3 covers a restart).
- Any model-facing text: the agent is not told the install's outcome (Fable, 18 Dec; Paril may veto).
- Every screen (PR4).
- Copying anything into the user's checkout, or any change to copy-in of non-ignored files besides I5's scope note.

## Must nots

- **N1** Nothing from the config is copied or run while it is `changedOutside` or `unreadable` (F2; S2).
- **N2** No link, junction, hard-linked file or nested repository is copied or followed (I4; P2.2 M4).
- **N3** No copied ignored file enters a commit or reaches the user's checkout: at copy time by I6, and afterwards by I12 (pending Paril, O2-P1). Without I12, this holds only at copy time.
- **N4** The ignored copy never passes 20,000 files or 200 MB, and its walk never goes more than 10,000 entries past a cap (I8, I9).
- **N5** The install never gets a permission prompt or a judge call, and never runs outside the agent job (J6, J7, U2).
- **N6** A failed, stopped or cut-off install never leaves an install commit, and never fails the clone except through C5's reset failure (`failed`) or P2.2 G4 (`damaged`), both fail-closed (J10, C3, C5).
- **N7** A3 S4's starting snapshot never includes the install's changes or copied ignored files (E3).
- **N8** The install's changes never appear in a task diff or a bring-back (E1, E2, E5).
- **N9** No record, log line or diagnostic holds the install command, and the agent never sees the install's output (D4, D5, J9).
- **N10** No Auto install runs before PR3, and PR3 never merges before O8's notice bump (U4).
- **N11** Nothing is written into the user's checkout (P2.2 M1).
- **N12** No daemon that doesn't know `installCommit` reads a record that has one (D2).

## Acceptance checks

Fixture repos in temporary folders and a temporary svapna home; install commands are small bash fixture scripts with no network; junctions and links are made by `winsys` in the test; the agent loop, where used, runs on P1.3's fake provider; no model calls (plan, O2 "Tests"). Timing checks take the best of several runs with generous bounds.

- **O2-A1 Nothing set.** With no config, and with an empty `install` and `copyIgnored`, preparation equals P2.2's: no ignored file copied, no `stage`, no `install`, no install commit, `workspace.json` at `v` 1 with unchanged bytes; the first task starts at the baseline.
- **O2-A2 Ignored copy.** Globs `.env`, `node_modules/` and `.venv/**` copy an ignored `.env`, a plain npm-style `node_modules` and a venv byte for byte; an ignored file no glob matches is not copied; copied files stay ignored in the clone, are in no commit, and survive a first-task discard; the report's counts and bytes are right. A glob in another letter case (`NODE_MODULES/`) matches.
- **O2-A3 Listed secrets.** A listed ignored `.env` and `.npmrc` are copied; the agent's `read_file` of each is denied (P2.1 R5); the ignored section lists no `secret` skip. An untracked `.env` the checkout doesn't ignore is still skipped by copy-in with `secret`, even when `copyIgnored` lists it.
- **O2-A4 Exclusions.** A pnpm-style `node_modules` of junctions, a symlinked file, a hard-linked file, a nested repository, an online-only placeholder (where the test can make one) and a file locked past 2 seconds are skipped with their reasons; no file under a junction is copied; the checkout is byte-identical afterwards.
- **O2-A5 Not ignored in the clone.** A candidate the clone's rules don't ignore is skipped with `notIgnored` and appears in no commit.
- **O2-A6 Caps and the walk.** 20,001 small listed files: the first 20,000 in walk order are copied, the rest left out with `countCap`, and two runs copy the same files. A listed tree over 200 MB: the copy stops at the file that would pass it, with `sizeCap`. Skips never count toward a cap. With 100,000 listed files, the walk stops 10,000 entries past the cap and `capSkipped` is at most 10,000. The report lists at most 1,000 entries, and `more` counts the rest. Timed on C: and E: (pending K2).
- **O2-A7 Copied file un-ignored** (pending Paril, O2-P1). An install that removes `.env` from the tracked `.gitignore`: the install commit holds the `.gitignore` change and not `.env`, with `copiedPathLeftOut`. The same edit by the agent in a task: the task commit, its review diff and its bring-back hold no `.env`, and the task carries the flag. `workspace.json` holds `copiedGlobs` at `v` 2.
- **O2-A8 Install pass.** An install script that writes ignored `node_modules/x`, rewrites tracked `package-lock.json` and makes untracked, not-ignored `gen.txt`: one `svapna install` commit with the trailer, its parent the baseline, holding the lockfile and `gen.txt`; `install.changed` lists both; the first task starts at it; `workspace.json` is at `v` 2. After an agent edit, the task diff and the bring-back hold only the agent's change, and the checkout's lockfile is unchanged.
- **O2-A9 Waiting.** `chat.workspace` shows `preparing` with `stage: installing`; a message sent meanwhile waits and runs once the install ends; the fake provider gets no request before.
- **O2-A10 Install failure.** An install that rewrites the lockfile and exits 3: `failed` with exit code 3, the workspace `ready`, the lockfile put back to the baseline and listed in `reset`, ignored files kept, no install commit, the first task at the baseline. The `log.jsonl` record holds the output and the config hash and no command text.
- **O2-A11 Leftovers.** An install that exits 0 but leaves a process the job can't empty within 5 seconds (a test seam): `failed` with `jobNotEmpty`, no install commit, the reset done.
- **O2-A12 Time limit.** With a test seam's short limit, a sleeping install ends `timedOut` and the clone is ready. With `shell.max_timeout_seconds = 2`, a 5-second install passes.
- **O2-A13 Stop** (pending K2). `chat.cancel` during the install's sleep, with a message waiting: the install's tree ends within one second, `stopped`, the half-rewritten lockfile reset, `git status` clean apart from ignored files, the workspace `ready`, the run stopped. With no message waiting, `chat.cancel` answers `{}` and does the same.
- **O2-A14 Restart** (pending K2). The daemon killed during the install: at the next start, `cutOff`, the reset done, the workspace `ready`, `attempts` unchanged, and no second install runs.
- **O2-A15 Reset failure.** A reset that can't finish (a test seam): the workspace `failed`, the folder deleted; the next run start makes a new clone and runs the copy and the install again.
- **O2-A16 Held config.** With the config edited outside the app, and again `unreadable`: nothing copied, no install, `held: true`, `install.outcome` `notRun` with `configHeld`. After `projectConfig.acknowledge`, nothing runs in that chat; a new chat copies and installs.
- **O2-A17 Onboarding chat.** An onboarding chat's clone gets no ignored copy and no install, with a config that names both.
- **O2-A18 Environment and folder.** The install runs at the clone's root (`pwd`), also in a chat opened on a subfolder (pending Paril, O2-P2); a held key and `SVAPNA_HOME` in the daemon's environment are absent; with the keychain unreadable it is `couldNotStart`. In an Ask chat it has no G1 variables. Before PR3, a chat in Auto at install time gets `notRun` with `autoPending`; after PR3, the install sees G1's three variables, and a record holding `autoPending` still reads.
- **O2-A19 Agent job.** The install's grandchild is in the agent job, and a pipe call from it is refused (P2.4 C1).
- **O2-A20 Known scripts** (S4). In an Auto chat, with a fake judge that fails the test if called: a tracked script the install rewrote, committed in the install commit, asks with `unpinnedRun`; the unchanged baseline script doesn't; a copied ignored script asks.
- **O2-A21 Tamper.** An install that sets `core.fsmonitor` in `.git/config`: G5 restores it, `configRestored` is on the result, and the planted program never runs during svapna's calls. An install that writes `.git/objects/info/alternates`: the workspace becomes `damaged`.
- **O2-A22 Delete.** A chat whose only svapna commits are the baseline and the install commit, with no task, has its clone deleted by `chat.delete` (P2.2 X2 sees no uncommitted work). `chat.delete` during the install kills it and deletes the partial folder.
- **O2-A23 Wire and records.** `chat.workspace` with `stage`, `installCommit`, `install` and the ignored section matches golden JSON. A `workspace.json` without the new fields reads, and its chat's first task starts at the baseline. A `v` 2 record fails to load with P2.2 B1's typed error in a reader that knows only `v` 1. `PROTOCOL_VERSION` is one higher, and the generated TypeScript is fresh.

## Contradictions and gaps in the sources

None open. Every contradiction the draft found is settled below. Deep dive 5's "in the clone's start folder" against O1-Q1 and O7 is O2-P2.

## Settled by the reviewer (Fable, 18 Dec; on Paril's veto list)

Open questions, each settled as the planner recommended, option (a):

- **O2-Q1 Scope of the secret amendment** (I5): only ignored files matched by `copyIgnored` are copied when secret-named. The narrower reading; a non-ignored secret-named file would enter the baseline commit.
- **O2-Q2 A candidate the clone doesn't ignore** (I6): skipped with `notIgnored`. It only adds a skip; O2-P1 covers what it doesn't.
- **O2-Q3 Caps and the report** (I8 to I11): walk order, stop at the first file that would pass a cap, 1,000-entry list. Repeatable, and it bounds the record and the wire. With the bounded walk of I9 (Fable fix 4).
- **O2-Q4 The ignored copy's limit** (I1, I10): shares P2.2 C4's 10 minutes and never fails the clone. The copy is a convenience, S4's spirit applies, and the caps bound it.
- **O2-Q5 A held config** (F2): nothing from the file. The strictest reading of S2, as O3 B4.
- **O2-Q6 A failed install's tracked changes** (C3, pending K2): reset to the baseline. A half-written lockfile must not become the bring-back base.
- **O2-Q7 What the install commit holds** (C2): everything K1 would take. The only reading that keeps task diffs free of install noise.
- **O2-Q8 Stop** (R1): `chat.cancel` stops the install with or without a run. S17 says Stop cancels a running install, and the install runs before any run exists.
- **O2-Q9 A restart during the install** (R2, pending K2): the clone is kept as `cutOff`. Y9 read literally breaks S4; `stage` is one field in an existing record.
- **O2-Q10 Where the outcome lives** (D1, D3, P1): `workspace.json` and `chat.workspace`. No new event kind; deep dive 5 has the chat show only pass or fail.
- **O2-Q11 Telling the agent**: not told. A harness note would add model-facing text and a prompt change.
- **O2-Q12 The glob matcher** (L3): a public helper in `svapna-policy`, the same compiled-list type O4's constructor uses. S22 names P2.1's matcher.
- **O2-Q13 PR shape and the app** (PR): three daemon PRs plus the app work in O9a or O2's own app PR. The app strings beyond "Preparing the workspace: installing" need Paril's approval.

Other rulings:

- **200 MB** is 200 × 2^20 bytes, as Windows shows sizes (I8).
- **A reset that can't finish** makes the workspace `failed` (C5): it fails closed. N6 and J10 name it and P2.2 G4 as the two exceptions (Fable fix 2).
- **A job not empty after 5 seconds** means no tree and no install commit; the outcome is not passed and C3 applies (C1, Fable fix 3).
- **`workspace.json` goes to `v` 2** only when it carries `installCommit` (D2, Fable fix 6).
- **An onboarding chat's clone** gets no install and no copy (F4, Fable fix 7, under O7-Q9).
- **`autoPending`** stays readable after PR3 (P3, Fable fix 8).
- **Citation:** the secret-file names are P2.1 R5's built-in rules, not R4 (Fable fix 5).

Contradictions, settled:

- **P2.2 C2 and the P2.2 Open 3 triage against deep dive 5:** deep dive 5 and tension 11 (Paril, 11 Dec) are later. I5 amends C2 for ignored candidates only.
- **P2.2 T6, P2.8 B4, P2.2 D1 and X2 against S4:** S4 is later. E1, E2 and E4 stand, and the plan's O0-D line gains them.
- **P2.2 Y9:** settled by O2-Q9.
- **P2.3 T1 against the fixed 10 minutes:** O1-Q14 (Paril, 13 Dec) is later. J5 stands.
- **"Tracked changes" against "no install noise":** settled by O2-Q7.
- **A failed install's tracked changes:** settled by O2-Q6.
- **Stop with no run:** settled by O2-Q8.
- **The ignored copy's failure:** settled by O2-Q4.
- **"A reason per skipped item" against a bounded record:** settled by O2-Q3.
- **"200 MB":** 200 × 2^20 bytes.
- **A copied file the clone doesn't ignore:** settled by O2-Q2; the rest is O2-P1.
- **The plan's O2 Touches:** corrected in O2's PR (L7).
- **No app package draws the install:** the work is in decided scope and was unassigned. It goes to O9a, else O2's PR4.
- **Where "pass or fail to the chat" goes:** settled by O2-Q10.
- **The plan's "Needs from V2.2" and `AUTO_RELEASED` lines:** out of date; Paril released Auto on 11 Dec.
- **"A 10-minute default limit":** fixed, by O1-Q14.
- **O3-Q2 (b) and the install:** no task exists at install time, so S20 can't apply. U2 stands.

## For Paril

- **O2-P1. A copied secret can end up in a commit and be brought back.**
  - *Part of svapna:* the ignored-file copy (I), the task commit (P2.2 K1) and bring-back (P2.8).
  - *Why it came up:* I6 checks only at copy time that a copied file is ignored in the clone. A `.gitignore` is tracked. If the install, or later the agent, removes the line that ignores `.env`, P2.2 K1 stages "every non-ignored file", so the user's real `.env` goes into the install commit or a task commit. A task at review level `auto` is then brought back into the user's checkout with `.env` no longer ignored, and the review diff shows the secret. Before V2.3 no real secret sat in the clone, so this could not happen.
  - *Options:* (a) accept the risk: N3 says "at copy time", and the onboarding form's `.env` line (S28) says so. (b) The workspace record keeps the `copyIgnored` globs the clone was made with; K1, for the install commit and every task commit, leaves out any path that matches them and is not in the baseline commit, and flags the task. This amends P2.2 K1 and adds a record field. (c) As (a), and O6's floor gains a row: a task whose commit adds such a path is held at `approve`.
  - *Fable recommends (b):* it only removes files from commits, needs no new screen, and keeps N3 true as written. Written in as the provisional default: I12, C1, D1 `copiedGlobs`, P4, N3, O2-A7.
- **O2-P2. The install's working folder.**
  - *Part of svapna:* the clone-time install (J2).
  - *Why it came up:* deep dive 5 says the install runs "in the clone's start folder", the place of the folder the user picked for that chat (P2.2 T3). But the config is per project, O1-Q1 made a check's `folder` relative to the clone's root, and O7 runs onboarding at the clone's root, so the model proposes an install for the root. A chat opened on a subfolder would run `pnpm install` there, where it may fail or install the wrong thing.
  - *Options:* (a) the start folder, as deep dive 5 decided; (b) the clone's root, as checks use; (c) an `installFolder` config field (a new field, against O1 C7).
  - *Fable recommends (b):* it changes one decided line of deep dive 5 and makes the install agree with the checks and with onboarding. Written in as the provisional default: J2, O2-A18.
