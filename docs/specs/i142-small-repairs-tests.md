# Small repairs from the open issues: test cases (written from the spec, before any code)

Test agent, 31 Dec 2026. Source: [i142-small-repairs.md](i142-small-repairs.md), SR1 to SR6. Also used: [P1.1](p1.1-protocol.md) K18, K20 and H2, T-P1.1-25 of [its cases](p1.1-protocol-tests.md), T-P2.3-42 of [P2.3](p2.3-shell-tests.md). The updates section gets no cases here.

## Where a case runs

- **[H]** `scripts/tests/hook-harness.ps1`, on demand, in scratch clones, with the shims that keep cargo and pnpm from building.
- **[A]**, **[D]**, **[P]**, **[I]** a cargo test of the agent, daemon, protocol or ipc crate.
- **[S]** a static check, or a search in the tracked files.
- **[M]** `scripts/tests/ci-harness.ps1`, the mistakes it plants for `static.ps1`.

**REAL** below is the repository a case must not touch: its `config` file, every ref with its commit, HEAD, and the index file, compared before and after.

## SR1 A push from a linked worktree

**T-SR-01 The same commit passes from both places** [H]
- Setup: a scratch clone with a linked worktree beside it, one good commit, a bare remote.
- Steps: push the commit (a) from the clone, (b) from the linked worktree, to two branches.
- Expected: both pushes succeed, the static checks ran in both, and the remote has the same commit twice.
- Mistakes it catches: `GIT_DIR` left set; cleared before the move to the root, so the hook runs elsewhere.

**T-SR-02 Git folder and work tree given apart** [H]
- Steps: `git --git-dir=<g> --work-tree=<w> push`, where w holds the tracked files and no `.git`: (a) w in a plain folder, (b) w inside another repository.
- Expected: refused in both, with the hook's own message, before any check: no output of `ci.ps1` or `static.ps1`, and no build tool called. The remote has no new branch. In b the outer repository is unchanged (as REAL).
- Mistake it catches: in b, the hook checks the outer repository and lets the push through.

**T-SR-03 A real fault is still refused** [H]
- Steps: a commit with a file that is not formatted, pushed (a) from the clone, (b) from the linked worktree.
- Expected: refused in both, naming the formatting. The remote has no new branch.

**T-SR-04 A check's git calls stay in their own folder** [H]
- Setup: the linked worktree, with a check in the pushed commit that runs `git init`, `git config`, `git add` and `git commit` in a temporary folder.
- Expected: the push succeeds, the temporary repository has the commit and the setting, and REAL is unchanged, for the worktree's own index too.
- Mistake it catches: only `static.ps1` is repaired and the hook still hands `GIT_DIR` on.

**T-SR-05 Settings given to the push still count** [H]
- Steps: from the linked worktree, `git -c svapna.probe=yes push`, with the check of 04 reading `svapna.probe`.
- Expected: the check reads `yes`.
- Mistake it catches: the hook clears every `GIT_` variable.

**T-SR-06 The commit hook is unchanged** [S]
- Expected: `.githooks/pre-commit` has no line that clears a `GIT_` variable. Checked once by reading, since the commit hook's present cases stand.

## SR2 A test that writes the developer's git settings

**T-SR-07 The global git settings stay as they were** [A] (part of T-P2.3-42)
- Steps: read the bytes of the developer's global git settings (`%USERPROFILE%\.gitconfig` and the XDG file, where each exists), run both child runs of T-P2.3-42, read them again.
- Expected: the same bytes, or still no file. The test only reads them.

**T-SR-08 Each child run has its own file, and it reaches the command** [A] (part of T-P2.3-42)
- Expected: each child run starts with a `GIT_CONFIG_GLOBAL` of its own, an empty file in a folder that lives until the child has ended. The spied command sees the variable exactly once, with that path. All of T-P2.3-42's present checks stay.
- Mistake it catches: svapna drops the variable, so the test is safe only by luck.

## SR3 The stray copy of the generated types

**T-SR-09 The five readers use the app's copy** [P] [A] [D]
- Steps: with `crates/protocol/bindings` absent, run protocol `m3` and `o7`, agent `o7` and `task_boundary`, daemon `o9`.
- Expected: they pass. Each keeps every check but the comparison of the two copies.

**T-SR-10 A missing field still fails** [P] [A] [D]
- Steps: by hand, once, in a scratch copy: take one asked field out of a binding in `app/src/generated`, run the reader.
- Expected: that test fails and names the field.

**T-SR-11 Nothing names the folder** [S]
- Steps: search the tracked files for `protocol/bindings`, `protocol\bindings` and a path joined from the two parts.
- Expected: only `.gitignore`, the spec and this file. No file is tracked under the folder, and `git check-ignore` takes a file written there.

**T-SR-12 Nothing is stale** [S]
- Steps: `gen-types.ps1` with the folder absent.
- Expected: it passes, and `git status` is clean afterwards.

## SR4 Four checks that prove nothing

**T-SR-13 Each planted mistake is noticed** [M]

| Row | The mistake |
| --- | --- |
| 52 | the window gets a permission it doesn't have today |
| 77 | Vitest passes with no tests |
| 16 | lint-staged comes back |
| 130 | the prune takes `target/debug` |

- Expected: the planted text is found and changed, `static.ps1` fails, and the case named by the row is among the failed ones.

**T-SR-14 The control** [M]
- Expected: `static.ps1` passes on the clone with nothing planted.

**T-SR-15 An upgrade doesn't break the anchors** [S]
- Expected: none of the four anchors holds a version number, where the text allows it.

## SR5 A key left by a crashed daemon

Approved by Paril on 31 Dec 2026, then checked against the spec again and automated before the code was seen. Every case counts the hellos the daemon got. A file is written only after the daemon has answered the first hello with -32002. **OLD** is the rejected token, **NEW** the daemon's own. The client did not start the daemon.

[D] is `crates/daemon/tests/p1_1/connect.rs`: a real daemon and a client program, with the hellos and rejections counted in the daemon's log. [I] is `crates/ipc/tests/p1_6.rs`: a fake daemon that takes only NEW and records the token of every hello. The late-token stand-in is a daemon of the same build that writes its token 5 s after its start, or never.

A lower time bound holds in every run. An upper bound needs the best of up to three runs, so a case stops at the first run inside it.

**T-SR-16 The new token arrives** [D]
- Setup: OLD on disk. After the rejection NEW is written, as a temporary file renamed into place.
- Expected: connected to the same daemon (its PID), two hellos, one of them rejected. No daemon started.
- Auto: `t_sr_16_new_token_after_the_rejection`. The tokens of the two hellos are checked in T-SR-19 (a) and 22 (a), since the daemon never logs one.

**T-SR-17 A wrong token that never changes** [D] (is T-P1.1-25 (a))
- Steps: three runs of the client, timed around the call.
- Expected: the handshake error with one hello in each run. Every run takes at least 3.9 s, the best of three less than 9 s.
- Auto: `t25_token_problems_running_daemon`, variant a. `t68_handshake_errors` also expects one hello, and now takes about 4 s.

**T-SR-18 Another wrong token** [I]
- Setup: after the rejection the file gets a third token.
- Expected: the handshake error right after the second hello, not after the 4 s: the best run ends within 2 s of that hello. Two hellos: OLD, then the third token.
- Auto: `t_sr_18_another_wrong_token`.

**T-SR-19 The file is deleted after the rejection** [I]
- Rows: (a) NEW is written 300 ms later: connected, hellos OLD and NEW. (b) never written: the token-file error (not found). (c) OLD is written again 300 ms later: the handshake error, since the last read found the rejected token. (b) and (c): one hello, at least 3.9 s, the best run less than 9 s.
- Auto: `t_sr_19_deleted_then_written` (a), `t_sr_19_last_read_decides` (b, c).

**T-SR-20 The server check fails on the second connection** [I]
- Setup: a check that passes the first connection. On the second it writes NEW to the file, then refuses, so NEW is on disk by then in every run.
- Expected: the check's own error, two checks, one hello, and NEW is never sent.
- Auto: `t_sr_20_second_server_check_fails`.

**T-SR-21 The daemon ends after the rejection** [D, I]
- Rows: (a) [D] a call that may start a daemon starts one and connects: with the real daemon, and with the late-token stand-in, whose token arrives more than 4 s after the call began. (b) [I] one that may not gets the error for no daemon.
- The daemon that ended got one hello. A newly started one may get several inside its 10 s window, so those aren't counted.
- Auto: `t_sr_21_daemon_ends_after_the_rejection` (a), `t_sr_21_daemon_ends` (b).

**T-SR-22 The file is locked or empty after the rejection** [I]
- Rows: (a) held for about 300 ms, NEW written under the lock: connected, hellos OLD and NEW. (b) held past the 4 s: the token-file error, one hello, at least 3.9 s, the best run less than 9 s. (c) emptied, NEW written 300 ms later: connected, hellos OLD and NEW. (d) left empty past the 4 s: as (b), since an empty file counts as unreadable.
- Auto: `t_sr_22_locked_then_written` (a), `t_sr_22_locked_past_the_wait` (b), `t_sr_22_empty_then_written` (c), `t_sr_22_empty_past_the_wait` (d).

**T-SR-23 What stays as it was** [D, I]
- Rows: (a) [I] a file locked before any rejection: the token-file error at once, no hello (T-P1.1-25 (c) has the same for a folder in the file's place). (b) [I] a version mismatch, and `CallerRefused`: at once, one hello. (c) [D] a call that started the daemon keeps its 10 s window: a token after 5 s is in time. With a token that never comes, the handshake error comes when the window ends: after at least 10 s, the best run less than 13 s, so no further 4 s are added.
- "At once" is the best run under 2 s.
- Auto: `t_sr_23_unreadable_before_any_rejection` (a), `t_sr_23_never_retried` (b), `t_sr_23_start_window_unchanged` (c).

**T-SR-24 The written rule** [S]
- Expected: K20 in P1.1 holds this rule and no "Known gap".
- By reading, 31 Dec 2026: passed. K20 names the 4 s from the call's start, the server check before every read, the one hello with another token, the second -32002 as the error at once and -32002's error after the 4 s, and points to SR5 for the rest. No "Known gap" is left in P1.1.

## SR6 The slow cases of issue 239

All [H]: `ci-modes-harness.ps1` for 99, 104, 93 and 88, `ci-harness.ps1` for 48b. Each runs with `-ShimBuilds`, which now also turns `cargo check` and `cargo run` into logged no-ops: `ci.ps1` got those two steps after the shims were written, so a shimmed run compiled the daemon and the judge's evaluation for real. Only the types freshness check of 88 and 93 still compiles (the protocol crate). In 88, 93 and 99 the shims also skip the app's own tests (`Skip-ShimVitest`): they take about 4 minutes a run, prove nothing about which steps run, and one of them failed under load.

The cases stay run by hand; none runs on GitHub.

| Case | Why it failed | Repair |
| --- | --- | --- |
| T-P1.0-99 (c) | It added a second `[dependencies]` table to `crates/store/Cargo.toml`, which has one by now, and it left `static.ps1` on, which refuses the unknown crate before cargo deny. | The seed goes into the existing table, and `static.ps1` is stubbed as in (a) and (b). |
| T-P1.0-104 | The same second table. Under the shims it also failed because it builds nothing, so the shim log is empty. | The same, and an empty shim log is allowed. |
| T-P1.0-93 | It expected a full pass for a base that can't be found. Since A2 T1 such a run fails at the class table check. | For the two bases that can't be found: "running every check" with the reason, nothing skipped, and the failure at the class table check. No base at all: every step runs and passes, as before. `static.ps1` is stubbed. |
| T-P1.0-88 | It allowed no skipped step. Without a base, A2 T1's class table check is skipped. | Exactly that one step may be skipped, and the steps added since (the daemon check, the judge results check, the three browser steps) are expected too. The browser scripts and `static.ps1` are stubbed: the case is about which steps run. |
| T-P1.0-48b | The crate it added, svapna-winsys, is a dependency of the store by now, so the manifest was invalid. | It adds svapna-policy. The first step that reads the lock file, the policy purity check, must stop the run and name `--locked`. |

Mistakes planted in `scripts/ci.ps1` of a scratch clone, one per rule; each must make its case fail:

- 99: `pnpm audit` and the npm licence check left out of changed mode (rows a, b), and cargo deny no longer chosen by a changed manifest (row c).
- 104: `pnpm audit` and cargo deny left out of advisories mode.
- 93: a base that can't be found, and no base at all, no longer set the reason that selects everything.
- 88: `-Mode` defaults to `changed`.
- 48b: `cargo tree` in the policy purity check without `--locked`.
