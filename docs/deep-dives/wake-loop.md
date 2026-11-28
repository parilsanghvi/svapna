# Deep dive: wake loop and provider

**Status:** decided by Paril on 2026-11-28. The design discussion is in the wake loop deep-dive doc. This file records the outcome. [architecture.md](../architecture.md) has the high-level view.

**Scope:** how svapna runs one task end to end, so it can produce real chats before anything learns from them. That covers the core language and process model, the agent loop and its context, the v1 tools, permission rules, the shell on Windows, worktree mechanics, layer 1 (output shape), and the provider interface with Gemini first.

## Stack and process

- **Core language: Rust.** svapna is a desktop app, mostly Rust: highly optimised, light on resources, and a strict language that forces good code out of LLMs. The frontend is held to the same bar.
- **UI: Tauri 2 with a strict TypeScript frontend.** The framework (SolidJS or React) is not picked yet. The UI-daemon contract's TypeScript types are generated from Rust.
- **Process model: a daemon plus the Tauri app.** A Rust daemon owns the loop, the stores and the dreams, and keeps running when the window closes. The app talks to it over local IPC: a named pipe on Windows, a local socket elsewhere.

## Agent loop

- **One agent, one tool-calling loop:** a model call, then tool calls, then results, repeated until the agent says it's done. An optional plan step sits behind the existing plan-review knob.
- The judge, the test writer and the dream roles reuse the same loop with their own context and tools.
- **Context for each call, in this order:** system prompt, root profile, pending list, project config summary, task history. Memory is reached through tools on demand. Each part has a token budget. When a chat nears the context limit, older turns are summarised in place and the full text stays in the chat store.

## v1 tools

Read file, edit file (exact string replace), write file, list and glob, search (grep), run shell command, MCP client, open memory node, and declare memory applied.

- Git runs through the shell.
- Web fetch waits until a deep dive justifies it.
- Declaring memory use is an explicit tool call, so the harness records it, not the model's prose.
- MCP uses the official Rust SDK.

## Permissions

- Rules are per tool, with patterns: path globs for files, command prefixes for shell, server names for MCP. They are stored per project in svapna's home folder. **Deny beats ask beats allow.**
- **Defaults:**
  - Reads inside the chat's worktree are allowed. Reads anywhere else ask.
  - **Secret files** (`.env`, `~/.ssh`, key files, credential stores) are **denied by default, even inside the worktree**. Only the user can unblock one, in settings.
  - **Writes to svapna's data folder, permission settings and gate settings always ask the user, even in Auto**, so the agent can never loosen its own rules.
- **Modes:** svapna has an Auto mode like Claude Code's. The UI work proposes four modes: Ask, Accept edits, Plan and Auto. In Auto, actions that would ask are decided by a built-in high-risk list plus an independent safety check. Deny rules always hold, and the gate and review floor don't change. The safety check's backend gets its own design.

## Shell

- **Git Bash by default on Windows, PowerShell as the fallback.** Bash elsewhere. Models write bash far more reliably, and git is already required.

## Worktrees

- **What is copied in:** committed and uncommitted changes, plus new files git isn't ignoring.
- **Ignored files** such as `.env` or `node_modules` are copied only if the user lists them during onboarding. The secret-file deny still applies after copying.
- **Location:** worktrees live in their own short folder, outside svapna's protected data folder. This keeps them clear of the data-folder rule and of Windows' path-length limit.
- **Dependencies:** v1 runs the project's own install command when needed. The large-repo question stays open until a real large repo shows the cost.

## Layer 1: output shape

When the model returns an unknown tool, bad JSON or arguments that fail the schema, svapna re-asks with the exact validation error, up to a retry knob (default 2). After that the task stops and the failure goes to the user. Each re-ask is logged.

## Provider interface

- **One normalised format** for messages, tool calls and streaming events.
- **Capability flags:** context size, tools, images.
- **Typed errors:** rate limit with retry-after, quota exhausted, transient, invalid request.
- **Usage is reported on every call.**
- **Gemini:** there's no official Rust SDK, so the provider calls the REST API directly behind the provider trait. Each role (wake, judge, each dream side) has its own model in config, so the debate can use two models. 429s back off with jitter and honour retry-after.

## Usage and quota

- **svapna owns the usage meter**, not the task record.
- **The quota is optional.** The user sets it per provider when adding the provider. If they don't, svapna never asks.
- svapna doesn't guess a quota from errors. When the provider says the limit is reached, the task stops.
- **Parallel chats** run on their own with no cap. Quota goes to whichever chat asks first, and overlapping files show up only at apply. When one task needs parallel work, the [task orchestrator](orchestrator.md) can split it across child chats once the user accepts. Its plan and merge calls count as the parent chat's usage.
- **Dreams** stay under 20% of a set quota, then stop and notify the user. Nothing reserves that share: if the day's quota is gone, the dream is skipped and the morning note says why.

## Still open

- **Which task pays for helper calls** that have no task of their own, such as the judge and the Auto safety check. Claude's suggestion, not yet decided: the meter tags each call with what it was for, so these calls count against the task they check.
- **Commands the parser can't fully parse.** Suggested in review: fall back to ask.
