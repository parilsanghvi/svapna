# Small repairs from the open issues (31 Dec 2026)

Paril asked on 31 Dec 2026 to solve the open issues before he tests svapna on 2 and 3 January. This spec covers the small ones: issues 156, 153, 358, the four stale text anchors of 239, and 142. Issue 142 changes rule K20 of [P1.1](p1.1-protocol.md), so SR5 is built only after Paril's yes. Everything else changes no behaviour a user sees.

## SR1 A push from a linked worktree (issue 156)

**Problem.** For a hook in a linked worktree git sets `GIT_DIR` to an absolute path. `scripts/tests/static.ps1` then asks git for the repository's root from `scripts/tests` and gets that folder, and the push is refused. Any check that runs git in a temporary folder would also reach the real repository.

**Rule.** `.githooks/pre-push` clears `GIT_DIR` and `GIT_WORK_TREE` right after it has moved to the root, so its own git calls and every script it starts find the repository from their folder. `pre-commit` stays as it is: git gives it the index of the commit being made. No other variable is cleared, so settings given to the push itself (`git -c ...`) still count.

**Accepted.** A repository whose work tree has no `.git` at its root (`git --git-dir=... --work-tree=... push`) is refused by the hook. Nobody works on svapna that way.

**Acceptance.** The same commit passes the hook from a normal clone and from a linked worktree. A commit with a real fault is refused in both. In a linked worktree, a git command that a check runs in a temporary repository leaves the real repository's config, refs and index as they were.

## SR2 A test that writes the developer's git settings (issue 153)

**Problem.** T-P2.3-42 runs the real Git Credential Manager against a local server, and it adds a `[credential "http://127.0.0.1:<port>"]` section to the global git settings of whoever runs the test.

**Rule.** Both child runs of the test get a `GIT_CONFIG_GLOBAL` of their own, an empty file in the test's folder. svapna passes that variable on (P2.3 E2, Q17), so git and its helper use it. What the test proves stays the same: the system's credential helper is still called.

**Acceptance.** The developer's global git settings hold the same bytes before and after the test.

## SR3 The stray copy of the generated types (issue 358)

**Problem.** `crates/protocol/bindings` holds 349 tracked files, a copy of `app/src/generated` that ts-rs writes when the protocol tests run without `TS_RS_EXPORT_DIR`. Two of them are already out of date (`ChatDeleteParams.ts`, `MemoryAction.ts`). The issue says nothing reads the folder. Five tests do: protocol `m3` and `o7`, agent `o7` (`t_proposal`) and `task_boundary` (`handoff`), daemon `o9` (`d_records`).

**Rules.**

- Those tests read `app/src/generated`, which `gen-types.ps1` keeps equal to the Rust types. A test that compared the two copies keeps its other checks.
- The folder is deleted, and `/crates/protocol/bindings/` goes into `.gitignore`, so a plain `cargo test` can write it again without anyone committing it.
- No test, script or doc names the folder afterwards, except `.gitignore`, this spec and its test cases.

**Acceptance.** With the folder absent, the five test targets pass and `gen-types.ps1` finds nothing stale. A binding that lacks a field one of these tests asks for still fails that test.

## SR4 Four checks that prove nothing (part of issue 239)

**Problem.** `scripts/tests/ci-harness.ps1` plants a mistake and expects `static.ps1` to notice. Four of them look for text that has changed since, so nothing is planted: 52 (a window permission), 77 (Vitest passing without tests), 16 (lint-staged) and 130 (pruning `target/debug`).

**Rule.** Each plants its mistake in today's text, and the case it names is the one that checks it today (window permissions moved to T-P1.6-96). Where it can, the anchor leaves out version numbers.

**Acceptance.** Each of the four fails `static.ps1` in the named case, and the unmodified clone passes. The slow cases of 239 (99, 104, 93 and 88) stay open.

## SR5 A key left by a crashed daemon (issue 142, waits for Paril)

**Problem.** A daemon creates its pipe first and writes its token a moment later (H2). After a crash the old token file is still there. A client that did not start the daemon and connects in that moment sends the old token, gets -32002 and gives up at once. K20 lets such a client wait up to 4 seconds only when the file is missing.

**Rule, replacing K20's known gap.** When a call that did not start the daemon gets -32002, it closes the connection and re-reads the token file until the file holds another token than the one it sent, for up to 4 seconds from the call's start. Then it connects again: the server check (C0, K18) comes before the token, as always, and it sends one `daemon.hello` with the new token. A file that is missing meanwhile is waited for as K20 says; one that can't be read for another reason is the typed error at once. If the token hasn't changed after the 4 seconds, the call fails with the handshake error it gives today. A rejected token is never sent twice.

**What it costs.** A client whose token is really wrong hears so after about 4 seconds instead of at once.

**Unchanged.** A call that started the daemon keeps its 10 second window. `CallerRefused` and a version mismatch are never retried. The daemon isn't changed.

**Acceptance.**

1. The old token on disk, the new one written 1.5 s after the call's start: the client connects to the same daemon.
2. A wrong token that never changes: the handshake error after about 4 seconds, with exactly one hello in the log. This changes T-P1.1-25 (a).
3. The token changes to another wrong one: two hellos at most, and the error within the same 4 seconds.
4. The file is deleted after the rejection, then written: the client connects.
5. The pipe belongs to someone else after the rejection: the token isn't sent.

## Updates in a pull request of their own

Dependabot's 371 and 372 become one pull request. By the version rule (the newest stable release that is a few days old, looked up again on the day): tokio 1.55.1, jsonschema 0.68.0, keyring-core 1.1.1, uuid 1.30.0, vite 8.4.6, @vitejs/plugin-react 6.4.0, typescript-eslint 8.79.0. TypeScript stays at 6.0.3, because typescript-eslint takes only versions below 6.1.0. `docs/versions.md` gets its rows. No code change is planned; if jsonschema's two new versions need one, or change a message the model sees, jsonschema stays at 0.66.1 and gets its own issue.
