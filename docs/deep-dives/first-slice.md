# Deep dive: first build slice

**Status:** decided by Paril on 2026-11-28, after three rounds of independent review and a Fable reviewer gate. The design discussion is in the first build slice design-calls doc; the build plan is in the first build slice plan doc. This file records the outcome. [architecture.md](../architecture.md) has the high-level view, and [the wake loop deep dive](wake-loop.md) the loop and provider.

**Scope:** the first code: the Rust daemon, the agent wake loop, the Gemini provider and a Tauri 2 chat UI, built in two phases. Phase 1 is a skeleton: a streaming Gemini chat over read-only tools. Phase 2 adds coding tools, permissions, worktrees and the task lifecycle.

**Out of this slice:** dreams and memory, the end-of-task gate (layers 3 to 6), Auto and Plan modes, the Auto safety check, the orchestrator, MCP, apply to checkout, first-class projects, summarising old turns, the quota field's UI.

## Repo layout

- **One Cargo workspace, a crate per boundary:** `protocol` (IPC types), `ipc` (pipe transport, shared by daemon and app), `provider` (trait, Gemini, a fake for tests), `store`, `policy` (permission engine and shell parser, pure, no I/O), `agent` (loop, tools, shell, worktrees, tasks), one small Windows crate (the only `unsafe` code), `daemon` (binary).
- **`app/`** holds Tauri 2 and the React frontend. The Tauri side is a thin relay to the daemon.
- **Lints:** `deny(unsafe_code)` everywhere except the Windows crate; clippy pedantic with warnings denied.

## Daemon and IPC

- **Protocol:** JSON-RPC 2.0, newline-delimited, over the named pipe, with a version handshake first. The UI subscribes to chat-level events, never raw provider events. Each event has a per-chat sequence number.
- **Lifecycle:** the app starts the daemon on demand; it runs until an explicit `daemon.shutdown`. The app replaces only an older daemon with no running tasks. An older app never stops a newer daemon.
- **Asks** are held by the daemon as pending state, so they survive a dropped connection. **Replay** on reconnect sends stored events from the last sequence number the UI saw, then live deltas.
- **Stop** aborts the model call and kills the running command's process tree. The worktree stays, nothing is applied, and the task stays open. A cut-off call is recorded as "interrupted by the user".
- **Restart:** tasks cut off by a daemon restart resume by themselves by default; a setting makes them wait for Enter. A stopped task never resumes on its own.
- **TypeScript types** are generated from Rust with ts-rs, checked for freshness in CI.

## Storage

- **Files and folders inside `~/.svapna` are the real storage.** One folder per chat holds append-only JSONL for messages, tasks and logs, plus a meta file. Usage has a file per provider.
- Every record carries a schema version. Whole files are written temp-file-then-rename. A torn last line is tolerated.
- **The daemon stamps** each user message's author and per-span typed or pasted tags at record time. It, not the UI, is the record of truth.
- How the dream stores meet N9 on plain files is left to the dream deep dive.

## Project identity

- A svapna-generated id kept in `~/.svapna`, matched by the repo's root commit, with the last-known path as fallback. svapna asks when they disagree. It writes nothing into the repo.
- First-class projects are a future feature.

## Provider

- **Default wake model:** `gemini-helium` (Paril, 19 Dec; was `gemini-4-hydrogen`), configurable per role, pinned to an exact version at build time.
- **The key** lives only in the OS keychain, crosses IPC once when set, and goes to Gemini in the `x-goog-api-key` header.
- The normalised format keeps part order and gives each part an opaque provider field, so Gemini's thought signatures are echoed back unchanged. svapna makes its own tool call ids. A tool call fires only once its streamed arguments are complete.

## Tools and permissions (Phase 2)

- **Tools:** read file, list and glob, search, edit file, write file, run shell. No MCP and no memory tools yet.
- **Shell:** Git Bash, found through Git for Windows' registry keys or `git --exec-path`, never `bash.exe` on PATH. Under the PowerShell fallback every command asks. Timeout 2 minutes by default, up to 10. Stdin closed. Output to the model is head plus tail, 30,000 characters.
- **Environment:** svapna's provider keys are removed. The user's other variables stay; values of secret-looking names are redacted from output before the model or the stores see it. Paril's direction: real work runs through scripts the model calls but never reads.
- **Modes:** Ask, and Accept edits, which auto-allows file edits inside the worktree. Accept edits never overrides secret-file denies or the always-ask set.
- **Always allow** is offered only for simple commands, writes the narrowest rule, and has Undo.
- **Pipe callers:** every agent command runs in a daemon-owned Windows Job Object. The daemon refuses any pipe connection from a process inside one, so agent processes can't answer asks or write rules. With the handshake token this is hardening, not a boundary against processes running as the user. The daemon warns when rule files change outside the app.

## Worktrees and tasks (Phase 2)

> Changed on 2026-11-29: Paril chose a separate clone per chat instead of `git worktree add`, with no remote pointing back at the user's checkout ([Auto mode deep dive](auto-mode.md)). The build adapts the workspace and the way work is brought back.

- **Worktree:** `git worktree add` on branch `svapna/<short chat id>` under `~/svwt/`. Uncommitted and new non-ignored files are copied in, then a "svapna baseline" commit. No ignored files are copied in this slice. With no apply yet, the user brings work back by cherry-picking task commits.
- **Non-git folders** get a read-only chat and an "initialise git here" offer when the agent first needs to edit.
- **Closing a task:** the agent's `finish_task` call or the user's Mark done. One reminder when a turn ends with changed files and no `finish_task`. Close task ends a stopped task and labels it abandoned. Discard resets to the last commit and is recorded neutrally.
- **Commits** use the user's git identity with task-id and chat-id trailers. The user's git hooks and commit signing are skipped on these checkpoint commits.

## UI

- **Phase 1:** folder picker, streaming chat with collapsed tool lines, Send that becomes Stop (plus Esc), key entry, reconnect banner, daemon-died card, status line. Markdown renders with raw HTML off, under a strict CSP and minimal Tauri capabilities.
- **Phase 2:** permission card with Always allow and Undo, the mode switch, Mark done, Close task, Discard, task dividers, "No checks ran".
- **Framework:** React, Vite, pnpm, Vitest.

## Checks

- **Pre-commit:** `cargo fmt --check`, ESLint and Prettier on staged files. **Pre-push:** clippy, `cargo test`, `tsc --noEmit`, Vitest. **CI (Windows only):** all of these plus types freshness, `cargo deny`, `pnpm audit` (fails on high and critical) and `pnpm licenses` over production dependencies, checked against the allowed licences below.
- **Faster CI (C24, 29 Nov):** `scripts/ci.ps1` stays the one entry point; with no parameters it runs everything. Pull requests run it in *changed* mode against the PR's base with a debug app build. CI does not run on pushes to main. A daily run runs *full* mode with the release build and no restored cache, and is skipped when prelive's HEAD already passed one, except for `pnpm audit` and cargo deny's advisory check, so new advisories still surface. Changed files are classified (docs, workspace-wide, Rust, frontend, cross-language, dependencies); a Rust change tests the changed crates plus their dependents, a formatting-only `.rs` or Prettier change runs only its formatter, and anything unclassified, or a diff that can't be computed, runs everything. A newer push to a PR cancels its running check. cargo-deny comes from its release binary checked against a committed SHA-256; the cargo registry, target folder and pnpm store are cached: pull requests only restore them, and only a passing daily run saves them. The job summary lists what ran, what was skipped and why, and flags changes under `.github/`.
- **Hooks** are plain scripts in `.githooks/`, enabled with `core.hooksPath`.
- **Licences allowed:** MIT, MIT-0, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, 0BSD, BSL-1.0, CC0-1.0, Unicode, MPL-2.0, CDLA-Permissive-2.0. The GPL family is denied. MIT-0 was added on 29 Nov by the Fable reviewer for P1.4: the layer 1 validator's chain jsonschema -> referencing -> fluent-uri -> borrow-or-share needs it (borrow-or-share is MIT-0 from 0.2.2, and fluent-uri 0.4.1 requires 0.2.4 or later).
- **Versions** of every toolchain, library and model are checked live when pinned, never taken from memory.
