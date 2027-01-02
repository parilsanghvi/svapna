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
- The two memory tools arrived with V2.4 ([memory.md](memory.md)); V1 had none.
- Web fetch waits until a deep dive justifies it.
- Declaring memory use is an explicit tool call, so the harness records it, not the model's prose.
- MCP uses the official Rust SDK.

## Permissions

- Rules are per tool, with patterns: path globs for files, command prefixes for shell, server names for MCP. They are stored per project in svapna's home folder. **Deny beats ask beats allow.**
- **Defaults:**
  - Reads inside the chat's worktree are allowed. Reads anywhere else ask.
  - **Secret files** (`.env`, `~/.ssh`, key files, credential stores) are **denied by default, even inside the worktree**. Only the user can unblock one, in settings.
  - **Writes to svapna's data folder, permission settings and gate settings always ask the user, even in Auto**, so the agent can never loosen its own rules.
- **Modes:** svapna has an Auto mode like Claude Code's. The UI work proposes four modes: Ask, Accept edits, Plan and Auto. In Auto, an ask rule the user wrote still asks the user. Built-in default asks are decided by two fixed high-risk groups and an independent safety check. Commands that are not fully parsed, and code the agent wrote or changed, ask the user until the safety check has passed its test bar for that kind of input. Deny rules always hold, and the gate and review floor don't change. The safety check's backend has its own design.

  > Changed on 2026-12-10: Auto has no name lists and no fixed high-risk groups. Structural stops are code, a model judge decides the rest, and the user's allow rules are evidence for the judge, not a pass ([Auto mode deep dive](auto-mode.md)).

- **Allow rules and agent-written code:** outside Auto, an allow rule the user wrote runs as written, even when it runs a script the agent just created or changed. Only Auto is stricter there. The rules screen warns when a rule covers an interpreter broadly, such as `python *`.

## Shell

- **Git Bash by default on Windows, PowerShell as the fallback.** Bash elsewhere. Models write bash far more reliably, and git is already required.
- **Commands the parser can't fully parse fail closed:**
  1. They never match an allow rule. In compound commands (`&&`, pipes, substitutions) every segment is matched and the strictest result wins.
  2. Deny and always-ask-the-human checks also run on the raw text. A deny pattern or secret path anywhere in it means deny. A mention of svapna's data folder, permission settings or gate settings means the user is asked, in every mode.
  3. Anything else becomes ask. In Auto it asks the user until the safety check has passed its test bar for unparsed input; after that it goes to the check with a "not fully parsed" flag.
- The parser extracts path arguments, best effort, because the read, secret-file and data-folder defaults are path-based. If v1 has only a bash parser, every PowerShell command counts as not fully parsed.

## Worktrees

> Changed on 2026-11-29: each chat now gets a separate clone instead of a git worktree ([architecture section 2](../architecture.md), [Auto mode deep dive](auto-mode.md)). What is copied in and where it lives stay as below.

- **What is copied in:** committed and uncommitted changes, plus new files git isn't ignoring.
- **Ignored files** such as `.env` or `node_modules` are copied only if the user lists them during onboarding. The secret-file deny still applies after copying.
- **Location:** worktrees live in their own short folder, outside svapna's protected data folder. This keeps them clear of the data-folder rule and of Windows' path-length limit.
- **Dependencies:** v1 runs the project's own install command when needed. The large-repo question stays open until a real large repo shows the cost.

## Layer 1: output shape

When the model returns an unknown tool, bad JSON or arguments that fail the schema, svapna re-asks with the exact validation error, up to a retry knob (default 2). After that the task stops and the failure goes to the user. Each re-ask is logged.

## Provider interface

- **One normalised format** for messages, tool calls and streaming events.
  - Parts keep their order and each carries an opaque provider field, so provider data such as Gemini's thought signatures is sent back unchanged.
  - svapna makes its own tool call ids, because Gemini's are optional. A tool call is emitted only once its streamed arguments are complete.
- **Capability flags:** context size, tools, images.
- **Typed errors:** rate limit with retry-after, quota exhausted, transient, invalid request.
- **Usage is reported on every call.**
- **Gemini:** there's no official Rust SDK, so the provider calls the REST API directly behind the provider trait. Each role (wake, judge, each dream side) has its own model in config, so the debate can use two models. 429s back off with jitter and honour a retry delay when the error gives one. The key goes in the `x-goog-api-key` header, never the URL.

## Usage and quota

- **svapna owns the usage meter**, not the task record.
- **The quota is optional.** The user sets it per provider on the Usage page ([b6](../specs/b6-usage-and-limits.md)). If they don't, svapna never asks. It has two fields, **calls per day** and **tokens per day**, both optional; whichever is hit first counts. It starts over at midnight on the PC, for every provider.
- svapna doesn't guess a quota from errors. When the provider says the limit is reached, the task stops.
  - Gemini returns 429 for both kinds of limit. The provider reads the error body: a per-minute limit is a rate limit and backs off; a per-day limit is quota exhausted and stops the task. If it can't tell, it backs off a bounded number of times, then stops.
  - A task stopped by quota or by running out of layer-1 retries has had no gate run, so it stays open and the user can continue it in the same chat. It gets no outcome label, so it gives no reward or penalty signal.
- **Every model call gets a meter row** with provider, model, calls, tokens, a role and an owner:
  - The task owns its agent turns, layer-1 re-asks, context summaries, the separate test writer, the completion judge and the Auto safety check.
  - Orchestrator child chats are owned by the parent's task, with the child chat id kept.
  - Dream calls are owned by the dream run. The 20% cap counts those rows, per provider.
  - Meter rows have their own retention, at least as per-task totals, because the metrics outlive the chat.
- **"Model calls per task"** (a dream-effectiveness metric) counts the roles memory can influence: agent turns, re-asks, summaries, test writer and children. Judge and safety-check calls are charged to the task but shown as a separate line, so switching to Auto doesn't look like a dream regression.
- **Parallel chats** run on their own with no cap. Quota goes to whichever chat asks first, and overlapping files show up only at apply. When one task needs parallel work, the [task orchestrator](orchestrator.md) can split it across child chats once the user accepts. Its plan and merge calls count as the parent chat's usage.
- **Dreams** stay under 20% of a set quota (of each field that is set), then stop and notify the user. Nothing reserves that share: if the day's quota is gone, the dream is skipped and the morning note says why.

## Still open

Nothing in this deep dive. Noted for other work:

- **Dream and records:** whether Stage A reads orchestrator child chats as separate inputs or only through the parent.
- **Provider (from P1.3, 29 Nov):** Google's docs now label `streamGenerateContent` "legacy" and recommend a newer API. This slice keeps `streamGenerateContent` (Fable, 29 Nov); moving to the newer API is for later provider work. The label and its source are in [versions.md](../versions.md).
