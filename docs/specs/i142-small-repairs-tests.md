# Small repairs from the open issues: test cases (written from the spec, before any code)

Test agent, 31 Dec 2026. Source: [i142-small-repairs.md](i142-small-repairs.md), SR1 to SR5. Also used: [P1.1](p1.1-protocol.md) K18, K20 and H2, T-P1.1-25 of [its cases](p1.1-protocol-tests.md), T-P2.3-42 of [P2.3](p2.3-shell-tests.md). The updates section gets no cases here.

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

## SR5 A key left by a crashed daemon: waits for Paril, not automated

Every case counts the hellos the daemon got. A file is written only after the daemon has rejected the first hello. **OLD** is the rejected token, **NEW** the daemon's own. The client did not start the daemon.

**T-SR-16 The new token arrives** [D] (waits for Paril)
- Setup: OLD on disk. After the rejection NEW is written, as a temporary file renamed into place.
- Expected: connected to the same daemon (its PID), two hellos: OLD, then NEW. No daemon started.

**T-SR-17 A wrong token that never changes** [D] (waits for Paril; replaces T-P1.1-25 (a))
- Steps: three runs of the client, timed around the call.
- Expected: the handshake error with one hello in each run. Every run takes at least 3.9 s, the best of three at most 9 s.

**T-SR-18 Another wrong token** [D] (waits for Paril)
- Setup: after the rejection the file gets a third token.
- Expected: the handshake error right after the second hello, not after the 4 s: the best of three runs ends within 2 s of that hello. Two hellos, none with OLD twice.

**T-SR-19 The file is deleted after the rejection** [D] (waits for Paril)
- Rows: (a) NEW is written later: connected, two hellos. (b) never written: the token-file error, at least 3.9 s from the call's start, best of three at most 9 s, one hello.

**T-SR-20 The server check fails on the second connection** [I] (waits for Paril)
- Setup: a check that passes the first connection and refuses the second. NEW is on disk by then.
- Expected: the check's own error, one hello, and NEW is never sent.

**T-SR-21 The daemon ends after the rejection** [D] (waits for Paril)
- Rows: (a) a call that may start a daemon starts one and connects, also when the new daemon's token arrives more than 4 s after the call began. (b) one that may not gets the error for no daemon.

**T-SR-22 The file is locked after the rejection** [D] (waits for Paril)
- Rows: (a) held for about 300 ms, then NEW: connected, two hellos. (b) held past the 4 s: the token-file error, one hello.

**T-SR-23 What stays as it was** [D] (waits for Paril)
- Rows: (a) a file unreadable before any rejection: the token-file error at once, no hello. (b) a version mismatch, and `CallerRefused`: at once, no second try. (c) a call that started the daemon keeps its 10 s window, and one whose window has run out gets today's error at once.

**T-SR-24 The written rule** [S] (waits for Paril)
- Expected: K20 in P1.1 holds this rule and no "Known gap".
