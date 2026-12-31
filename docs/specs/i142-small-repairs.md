# Small repairs from the open issues (31 Dec 2026)

Read by: Neon 31 Dec v1 and v3 (v3: SR1, SR5, SR6), Fable 31 Dec v2 and v4 (v4: SR5, SR6). v4 takes in Neon's points on v3.

Paril asked on 31 Dec 2026 to solve the open issues before he tests svapna on 2 and 3 January. This spec covers the small ones: issues 156, 153, 358, the four stale text anchors of 239, and 142. Issue 142 changes rule K20 of [P1.1](p1.1-protocol.md); Paril said yes to it on 31 Dec 2026. SR1 to SR4 were merged first (PR 387), SR5 and SR6 follow. Only SR5 changes behaviour a user sees.

## SR1 A push from a linked worktree (issue 156)

**Problem.** For a hook in a linked worktree git sets `GIT_DIR` to an absolute path. `scripts/tests/static.ps1` then asks git for the repository's root from `scripts/tests` and gets that folder, and the push is refused. Any check that runs git in a temporary folder would also reach the real repository.

**Rule.** `.githooks/pre-push` clears `GIT_DIR` and `GIT_WORK_TREE` right after it has moved to the root, so its own git calls and every script it starts find the repository from their folder. `pre-commit` stays as it is: git gives it the index of the commit being made. No other variable is cleared, so settings given to the push itself (`git -c ...`) still count.

**A folder without `.git`.** If the root holds no `.git`, file or folder (a linked worktree has a file), as after `git --git-dir=... --work-tree=... push`, the hook stops there with a message, before any check. Otherwise its git calls could reach a repository around that folder.

**Acceptance.** The same commit passes the hook from a normal clone and from a linked worktree. A push with the git folder and the work tree given apart is refused, also inside another repository. A commit with a real fault is refused in both. In a linked worktree, a git command that a check runs in a temporary repository leaves the real repository's config, refs and index as they were.

## SR2 A test that writes the developer's git settings (issue 153)

**Problem.** T-P2.3-42 runs the real Git Credential Manager against a local server, and it adds a `[credential "http://127.0.0.1:<port>"]` section to the global git settings of whoever runs the test.

**Rule.** Both child runs of the test get a `GIT_CONFIG_GLOBAL` of their own, an empty file in the test's folder. svapna passes that variable on (P2.3 E2, Q17), so git and its helper use it. The test checks that the variable reaches the command. What it proves stays the same where the credential helper is set in git's system settings, as Git for Windows does it.

**Acceptance.** The developer's global git settings hold the same bytes before and after the test.

## SR3 The stray copy of the generated types (issue 358)

**Problem.** `crates/protocol/bindings` holds 349 tracked files, a copy of `app/src/generated` that ts-rs writes when the protocol tests run without `TS_RS_EXPORT_DIR`. Two of them are already out of date (`ChatDeleteParams.ts`, `MemoryAction.ts`). The issue says nothing reads the folder. Five tests do: protocol `m3` and `o7`, agent `o7` (`t_proposal`) and `task_boundary` (`handoff`), daemon `o9` (`d_records`).

**Rules.**

- Those tests read `app/src/generated`, which `gen-types.ps1` keeps equal to the Rust types. A test that compared the two copies keeps its other checks.
- The folder is deleted, and `/crates/protocol/bindings/` goes into `.gitignore`, so a plain `cargo test` can write it again without anyone committing it.
- No test, script or doc names the folder afterwards, except `.gitignore`, this spec and its test cases.

**Acceptance.** With the folder absent, the five test targets pass and `gen-types.ps1` finds nothing stale. A binding that lacks a field one of these tests asks for still fails that test.

## SR4 Four checks that prove nothing (part of issue 239)

**Problem.** `scripts/tests/ci-harness.ps1` plants a mistake and expects `static.ps1` to notice. Four of them look for text that has changed since. The harness reports the missing text and fails them, so they check nothing: 52 (a window permission), 77 (Vitest passing without tests), 16 (lint-staged) and 130 (pruning `target/debug`).

**Rule.** Each plants its mistake in today's text, and the case it names is the one that checks it today (window permissions moved to T-P1.6-96). Where it can, the anchor leaves out version numbers.

**Acceptance.** Each of the four fails `static.ps1` in the named case, and the unmodified clone passes. The slow cases of 239 are SR6.

## SR5 A key left by a crashed daemon (issue 142, approved by Paril, 31 Dec 2026)

**Problem.** A daemon creates its pipe first and writes its token a moment later (H2). After a crash the old token file is still there. A client that did not start the daemon and connects in that moment sends the old token, gets -32002 and gives up at once. K20 lets such a client wait up to 4 seconds only when the file is missing.

**Rule, replacing K20's known gap.** For a call that has not started a daemon. A call whose 10 second start window has run out keeps today's error at once.

- After the first -32002 it closes the connection, remembers the rejected token and tries again from the start, as it does for a missing file: open the pipe, check the server (C0, K18), read the token. While the file still holds the rejected token it sends nothing and waits, up to 4 seconds from the call's start. It closes the pipe before each wait and opens it again after it.
- Once the file holds another token it sends one `daemon.hello` with it. A second -32002 is the handshake error at once. So a call sends two hellos at most, and never a rejected token again.
- After the 4 seconds the error says what the last read found: the rejected token gives the handshake error, a missing file the token-file error, as K20 says today. Before any rejection, a file that can't be read for another reason is the token-file error at once, as K20 says. After a rejection it counts as unchanged, an empty file too, and is waited for inside the same 4 seconds, then is the token-file error: the daemon may be renaming the new file into place just then.
- If the daemon is gone meanwhile, the call goes on as it does today for a pipe that isn't there. A call that then starts a daemon has its own 10 second window and forgets the rejected token.

**What it costs.** A client whose token is really wrong hears so after about 4 seconds instead of at once.

**Unchanged.** A call that started the daemon keeps its 10 second window. `CallerRefused` and a version mismatch are never retried. A busy pipe keeps its own 10 second limit, so under load the wait can end after the 4 seconds. The daemon isn't changed. K20 in P1.1 says the same in short. A first read that meets the daemon's rename just then stays an error at once, as K20 has it today.

**Acceptance.** Each case counts the hellos the daemon got. A case that writes a file does so after the first rejection, not after a fixed time, so a slow start can't skip the wait.

1. The old token on disk, the new one written after the rejection: the client connects to the same daemon, with two hellos.
2. A wrong token that never changes: the handshake error, with one hello. T-P1.1-25 (a) gets the time bounds of its (b): every run takes at least 3.9 s, the best of three at most 9 s.
3. The file changes to another wrong token: the handshake error right after the second hello.
4. The file is deleted after the rejection. Written again, the client connects; never written, it is the token-file error after 4 seconds.
5. The server check fails on the second connection: no second hello (a test in the ipc crate, with a check of its own).
6. The daemon ends after the rejection: a call that may start one starts it and connects; one that may not gets the error for no daemon. The daemon that ended got one hello; the new one may get several.
7. The test holds the file locked for about 300 ms after the rejection, then writes the new token: the client connects, with two hellos. Held past the 4 seconds, it is the token-file error, not the handshake error. The same for an empty file.
8. A file that can't be read before any rejection: the token-file error at once, as today.

## SR6 The slow cases of issue 239

**Problem.** Five cases of the CI script harness fail on prelive as well as on branches, so they prove nothing: T-P1.0-99, 104, 93 and 88 in `scripts/tests/ci-modes-harness.ps1`, and 48b in `scripts/tests/ci-harness.ps1`. They carry old seeds or expect an old set of steps.

**Rule.** Each case is seeded and expects what `scripts/ci.ps1` does today. What the case is there to prove stays the same. If a case fails because `ci.ps1` really does the wrong thing, the case isn't adapted to it: SR6 stops there and the fault is reported. A case whose rule is now proved by another case is removed, with that case named.

**When they run.** By hand, as today: a thread that changes a CI script runs that script's harness cases ([development process](../development-process.md), Paril, 10 Dec 2026). SR6 adds no run on GitHub.

**Acceptance.** Every kept case, and the case named for a removed one, passes on an unchanged clone and fails on a mistake planted in `ci.ps1` against its rule. Only the test scripts change.

## Updates in a pull request of their own

Merged after Paril's test of 2 and 3 January (settled by Fable).

Dependabot's 371 and 372 become one pull request. By the version rule (the newest stable release that is a few days old, looked up again on the day): tokio 1.55.1, jsonschema 0.68.0, keyring-core 1.1.1, uuid 1.30.0, vite 8.4.6, @vitejs/plugin-react 6.4.0, typescript-eslint 8.79.0. TypeScript stays at 6.0.3, because typescript-eslint takes only versions below 6.1.0. `docs/versions.md` gets its rows. No code change is planned.

**Acceptance.** Every check of the pull request passes, and because `Cargo.lock` changes, GitHub runs every target of the crates it reaches. The app's build and tests pass on the new vite and plugin. The messages svapna shows the model for wrong tool arguments stay the same, byte for byte, for a missing field, an unknown field, a wrong type and a number out of range. If jsonschema needs a code change or changes one of those messages, it stays at 0.66.1 and gets its own issue.
