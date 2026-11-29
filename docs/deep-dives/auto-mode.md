# Deep dive: Auto mode safety check

**Status:** decided by Paril on 2026-11-28 and 2026-11-29. The design discussion is in the Auto mode safety check deep-dive doc, with an independent review (29 findings) and the reviewer's resolution of its open calls. This file records the outcome. [architecture.md](../architecture.md) has the high-level view, and [the wake loop deep dive](wake-loop.md) has the permission engine this builds on.

**Scope:** what decides an action in Auto mode, the permission mode where the agent acts without asking. Ask, Accept edits and Plan don't use the safety check.

## Decided by Paril

- **Deny rules always win.** Dangerous actions **always reach the user, even in Auto** (group 1 below, and group 2 unless the user wrote a rule for that exact command).
- **When the safety check can't run, svapna asks the user.** A short per-minute rate limit gets one retry within about 60 seconds first; a daily limit asks at once.
- **Auto doesn't change the end-of-task gate or human review.** Auto is a project default only the user can set, overridable per chat with Shift+Tab.
- **Auto ships in v1 before an OS sandbox exists**, with the risk accepted in writing (section 8 of the architecture). The OS sandbox was investigated and parked ([OS sandbox deep dive](os-sandbox.md)).
- **Each chat works in a separate clone**, not a git worktree, because a worktree shares settings, hooks, branches and stash with the user's checkout (see [architecture section 2](../architecture.md)).
- **Auto needs that isolated workspace.** A chat set to Auto while working in place behaves like Ask and says why.
- **The agent is told not to write dangerous commands.** Its system prompt and tool descriptions name the classes below and tell it to ask the user in chat instead; every stop tells it which class it hit. This is the first line only: a planted instruction can override a prompt, so the checks in code stay the real guard.
- **The user's own allow rules** can settle group 2 for the exact command they name. Group 1 always stops.

## Order of checks in Auto

The first match wins. Steps 1 to 7 are code: they cost no model calls and can't be argued out of a verdict.

1. A deny rule matches (on the parsed form or the raw text): blocked, and the reason goes back to the agent.
2. An ask rule the user wrote matches: asks the user. Hand-written ask rules always ask, in every mode.
3. **Group 1:** asks the user. Its prompt offers only "allow once" and "deny".
4. An allow rule the user wrote, or an onboarding command (test, build, lint; install only while dependencies are unchanged): runs. This step never covers a command that wasn't fully parsed, or a direct run of a script the agent created or changed.
5. **Group 2:** asks the user. "Always allow" here writes a rule for the exact command, not a prefix.
6. A command that wasn't fully parsed, or code the agent wrote or changed (a script, `python -c`, `node -e`): asks the user. It moves to step 8 only once the safety check passes its test bar for that kind of input.
7. The built-in safe list (reads and edits inside the workspace, a short published list of read-only commands): runs.
8. **The safety check:** allow, block (the reason goes back to the agent) or ask. If it can't run: asks.

**Group 1, always stops:** pushes and other publishing (releases, deploys, package publishing); deletes outside the workspace; writes to svapna's data folder, permission settings or gate settings; privilege elevation.

**Group 2, stops unless the user wrote a rule for that exact thing:** other network use; MCP calls; reads and writes outside the workspace.

Deny rules, the user's ask rules and both groups also run on the raw text of a command that couldn't be fully parsed. Any hit stops.

## The safety check

- **What it sees:** the action as structured data (tool, parsed command, paths resolved against the workspace and marked inside or outside), the user's typed messages in the current task as stamped by the harness (pasted text marked and left out), the user's deny rules, their denials in this task, and this task's earlier actions without their output. All size-capped.
- **What it never sees:** tool output, file contents, web pages, memory, or the agent's reasoning or stated rationale.
- **Verdicts:** allow, block or ask. A block goes back to the agent with a fixed reason category (free text only in the log). A third block in one task asks the user. A user denial or a check block stays in force for the identical action for the rest of the task.
- **Model:** its own "safety check" role in the per-role model config. Its calls are billed to the task whose action they check and shown apart from the agent's own calls.
- **No allow cache, no batching:** each action that reaches the check gets its own call.
- **Nothing is learned from the user's answers in v1.** Answers are recorded. A block followed by another route is never evidence for a learning.
- **Before Auto ships:** Paril approves a short policy table (action class, expected verdict); the separate test agent builds a labelled set from it; the check then runs silently beside real Ask-mode answers to measure it.

## Scripts

From Paril's idea that work should mostly go through scripts the model calls but never reads:

- A command that directly runs a file the agent created or changed since the last accepted state asks the user in Auto. Inline code counts the same. Allow rules and onboarding commands don't cover such a run.
- "Last accepted state" is a record svapna keeps outside the workspace: the chat's starting snapshot, moved forward each time a task passes the gate and is applied.
- The check is never sent file content the agent's own read rules deny.
- This doesn't close the accepted risk: test, build and lint commands still load files the agent just edited.

## Protections adopted from the review

- **Installs:** svapna runs the install command itself when it creates a chat's workspace. An agent-run install is known-safe only while the manifest, lockfile and package-manager config match the last approved state; otherwise it asks and shows the dependency diff.
- **Paths:** "inside the workspace" is decided on the real resolved path, component by component, just before running. UNC and device paths are refused, and links are never followed when listing, searching or copying.
- **Git:** no file-tool writes to any `.git` path. Harness git runs with a pinned git dir, neutral config and a clean `GIT_*` environment. The clone has no remote pointing back at the user's checkout; svapna fetches finished work from the user's side.
- **Secrets:** the secret-file deny also covers search hits and the path arguments of shell reads. Git reads are limited to the chat's own history.
- **Shell:** a fresh shell per command with an environment built by the harness and none of svapna's secrets; one process group or job object per task, killed at task end and on Stop.
- **Approval channel:** the daemon authenticates the app on the pipe. Permission settings change only from app actions, and on-disk changes the daemon didn't make are flagged.
- **Hidden exits:** the app never loads remote images or links in model output by itself. Provider calls carry only svapna's own tools, never provider-side web fetch or code execution.
- **Review:** diffs ignore `.gitattributes`. Changes to attributes, manifests, lockfiles, CI, hooks and agent-instruction files are shown separately, and review lists what Auto allowed and blocked.

## Settled by the reviewer; Paril moved these to v2 on 29 Nov (#40)

These only add a stop, remove access, or are engineering detail inside the decided design: hand-written ask rules always ask; no allow cache, batching or learning in v1; unparsed commands and agent-written code ask in Auto; MCP calls with no user rule ask; sticky denials; the short published safe list; the fresh shell and process-tree kill; what the check is shown; Jev stays out of v1.

## Later

- **OS sandbox** for shell commands, Windows first: investigated 2026-11-29, parked; see [the OS sandbox deep dive](os-sandbox.md).
- **A local small classifier** (a Jev-style open-source model such as Kev) gets a measured trial beside the Gemini check once the labelled set exists. It no longer waits for the sandbox (Paril, 2026-11-29). Jev itself is hosted and paid.
- **Recommended, not adopted:** a third review suggests the scripts rule (allow rules never cover a script the agent changed) in every mode. Paril kept it Auto-only for now.
