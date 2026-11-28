# Deep dive: task orchestrator

**Status:** decided by Paril on 2026-11-28. The design discussion is in the task orchestrator deep-dive doc, with an independent review. This file records the outcome. [architecture.md](../architecture.md) has the high-level view.

**Scope:** how svapna runs work in parallel. That covers parallel chats on one project (architecture open question 22) and the orchestrator that splits one task across parallel chats.

## Parallel chats

- **Parallel work is just more chats.** Users open their own chats whenever they like, with **no cap**.
- **There is no scheduler.** Chats run on their own. Quota goes to whichever chat asks first, and when the quota runs out, they stop.
- **Overlaps show up at apply.** The existing apply rule covers them: if the user's checkout changed the same files, apply stops and asks.

## The orchestrator

- **It steps in only when one task needs parallel work.** Most tasks never use it.
- **It is the chat's own agent**, not a new process or a separate agent. It reuses the one tool-calling loop with four extra tools: propose a split, start a child, read a child's result, and merge.
- "Read a child's result" returns a summary (diff stats, check results, the child's last message), not the child's transcript, so the parent's context stays small.

### When a split starts

- The agent may **propose** a split when a task is large and breaks into independent parts. The user can also ask for one directly.
- **Nothing splits without the user accepting**, in every mode, including Auto, because a split multiplies quota use.
- **No splits when a project works in place.** The split tools are offered only when isolation is set to worktrees (v1).

### How one split runs

1. **Plan.** The agent writes a split plan: each child's goal, the files or areas it owns (children own separate files), its done criteria, and a rough call estimate shown beside the remaining budget the provider has metered. The user accepts, edits or rejects it on one card.
2. **Start.** Each child is a **real chat**, nested under the parent. Its worktree branches from the parent's worktree at the split point, so every child starts from the same code.
3. **Run.** Children run at once as ordinary chats.
   - Each gets a **brief** from the orchestrator plus the root profile and pending list, not the parent's history. It still opens memory on demand.
   - The harness stamps the brief as agent-written, never user-typed, so it can't take the explicit-instruction route into memory.
   - Children inherit the parent's mode and permission rules and can never loosen them.
   - Children don't get the orchestrator's tools, so there are no nested splits in v1.
   - A child that asks the user something waits alone; its siblings carry on.
4. **Check each child.** A child's work ends with **tests and constraints only** (layers 3 and 4). Empty gate config skips the check. The child's agent retries within the policy knobs.
5. **A child out of retries** follows the project's **escalation knob**. If the knob says stop and ask, that child asks the user while its siblings carry on. The parent folds the child's work back into itself only where the knob allows more attempts. A split never gets around the user's retry limit.
6. **Merge.** The orchestrator merges the children into the parent's worktree one at a time with git.
   - It checks each child's changes against the files it owns. A child that edited files it doesn't own is flagged in review, not blocked, since a shared file such as a lockfile can be legitimate.
   - The agent resolves textual conflicts, and each resolution is shown as its own diff in review, like the test diff. A conflict in a critical path always goes to the user.
7. **Gate once.** The merged result runs the **full gate** in the parent chat: tests, constraints, completion judge, then **one human review**.
   - The review floor and the test-change guard are computed on the merged diff.
   - Children's retries, loops and resolved conflicts count as struggle signals, which can only raise the review level.
   - The result lands as the **task's one commit**, then goes through the normal apply step.

### What stays true

- The user can open any child chat and talk to it.
- Cancelling the parent stops every child. Their worktrees stay until the parent chat is cleared.
- When quota runs out, children stop like every other chat.
- The orchestrator's plan and merge calls are made in the parent chat, so they count as that chat's usage.

## Records and scoring

- **A split is one task with one record, owned by the parent chat.** One request, one commit, one review, one outcome.
- The children's declared memories, retries, model calls and check results roll up into that record. Any child retry means the task did not pass first time.
- Dreams read the child chats as part of the parent's task. The scoring rules don't change.

## Still open

- **Worktree cost times N.** A split with many children multiplies dependency installs (architecture open question 3).
- **Dependency graphs between children**, if the v1 flat fan-out (all children at once, one merge) proves too limiting.
