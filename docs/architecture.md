# svapna: High-Level Architecture

> svapna (Sanskrit: "dream") is an agentic AI coding harness that dreams at night to improve itself alongside its human.

**Status:** high-level flow agreed in the architecture session of 2026-11-27/28, then revised after two rounds of independent review (decisions per finding in the review docs). Every decision here was made by Paril, the architect. Component internals are decided in per-component deep dives during implementation, each recorded under [deep-dives/](deep-dives/). Done so far: [wake loop and provider](deep-dives/wake-loop.md), [task orchestrator](deep-dives/orchestrator.md), [first build slice](deep-dives/first-slice.md), [Auto mode](deep-dives/auto-mode.md), [dreams](deep-dives/dreams.md), [onboarding and end-of-task gate](deep-dives/onboarding-and-gates.md), [OS sandbox (parked)](deep-dives/os-sandbox.md). Open questions are listed at the end.

This document covers the **harness (the product)**. How we build it is a separate document: [development-process.md](development-process.md).

---

## 0. Principles

- **Harness, not overlord.** svapna never dictates how a user builds their product. If a user doesn't want tests, the harness doesn't add them. The model may suggest them; the harness never forces them.
- **Nothing enters memory directly.** Nothing the harness learns, and nothing the user says in a chat, becomes memory without waiting on a probation bench and passing the dream pipeline. The one exception is the user editing or restoring memory themselves in the memory view.
- **Self-learning, no human approval step.** Humans are informed and can edit, restore or reject, but nothing waits for their sign-off.
- **Metrics stay local.** svapna never streams metrics out. A metric is added only when it is justified by helping the harness serve the user.
- **Learnings are model-agnostic.** They are not scoped to a model. Learnings that stop being useful decay out on their own.

## 1. End-to-end flow

```
          ┌──────────────────────── Project onboarding (once per project) ────────────────────────┐
          │ user sets: gate config, policy knobs, critical paths; stated prefs → probation bench  │
          └───────────────────────────────────────────┬────────────────────────────────────────────┘
                                                      ▼ project config (in svapna's own folder)
 ┌──────────── WAKE (one clone per chat) ────────────────────────────────────────────────────────┐
 │ Desktop UI ──chat──► Agent loop (owned by svapna) ◄── context: root profile + memory graph      │
 │                        │   ▲                              (navigated on demand)                │
 │          model call ───┘   └── [1] output-shape check        svapna meters usage              │
 │                        │                                                                       │
 │          tool action ──► [2] action safety (allow / ask / deny rules) ──► execute              │
 │                        │                                                                       │
 │          "done" ───────► end-of-task gate: [3] tests → [4] constraints → [5] completion judge  │
 │                                             → commit → [6] human review → bring-back           │
 └──────────┬──────────────────────────────┬────────────────────────────────┬────────────────────┘
            ▼ chats (primary record)       ▼ task records                   ▼ logs (linked to chat)
 ┌──────────────────────────────────────── Records ───────────────────────────────────────────────┐
 │  chat store  ·  task-record store (outcomes, gate results, memories used)  ·  log store        │
 └──────────┬─────────────────────────────────────────────────────────────────────────────────────┘
            ▼ (nightly, machine idle; pauses when the user is active)
 ┌──────────── SLEEP (dream, on a staging branch) ───────────────────────────────────────────────┐
 │ Stage A: per-chat observations (with provenance) → candidate pool                             │
 │ Stage B: debate (advocate vs skeptic) → validator → probation bench → [7] memory validation   │
 │ → integrity checker → atomic swap into memory → score ledger → morning "what I learned"       │
 └──────────┬─────────────────────────────────────────────────────────────────────────────────────┘
            ▼
       memory graph ──► feeds the next WAKE
```

## 2. Wake phase

- svapna is a **full coding agent**. It edits files and runs commands directly. It does not propose diffs for a human to apply.
- **Interface:** a desktop GUI similar to the Claude Code app.
- **Stack:** a Rust daemon owns the loop, the stores and the dreams, and keeps running when the window closes. The desktop app is Tauri 2 with a strict TypeScript frontend, talking to the daemon over local IPC. Details in [the wake loop deep dive](deep-dives/wake-loop.md).
- **svapna owns the agent loop and every tool.** The only thing that leaves the machine is model API calls (plus whatever MCP servers, connectors and commands the user's permission rules allow). In Auto mode, a model judge decides network use: publishing and every download ask, and sending local data out is blocked. Code running inside a test or build is not seen (section 8).
- **Model-agnostic:** models sit behind one provider interface from day one. The first provider is the **Gemini free-tier API**. **svapna meters usage itself** (calls, tokens), because free-tier quotas can't be queried. A quota is optional: the user sets one per provider on the Usage page (calls per day and/or tokens per day, whichever is hit first; it starts over at midnight on the PC, see [b6](specs/b6-usage-and-limits.md)), and svapna never asks. When the provider says the limit is reached, the task stops.
- **No stack restriction.** svapna is not tied to any stack.

### Workspace and safety

- **svapna's data lives in its own home folder** (like `~/.claude`): memory repo, project configs, knobs, chat, task-record and log stores. It is outside every project workspace.
  - **Accepted risk:** an agent command could still reach that folder, and other people with access to the machine can edit memory. Both are the user's decision.
- **Commands are governed by permission rules** (allow / ask / deny), the same approach Claude Code uses. Layer 2 enforces them before each action.
  - Reads inside the chat's workspace are allowed; reads elsewhere ask. Secret files (`.env`, `~/.ssh`, keys, credential stores) are denied by default, even in the workspace, and only the user can unblock one.
  - Writes to svapna's data folder, permission settings and gate settings **always ask the user, even in Auto mode**.
  - On Windows the shell is Git Bash by default, with PowerShell as the fallback.
  - **Auto mode** acts without asking, inside limits: deny rules, the user's ask rules and structural stops (svapna's folder, anything outside the clone, unparsed commands, scripts the user hasn't approved) are code and always hold. A model judge decides the rest, with the user's past approvals as evidence. Auto needs the chat's own clone. Details in [the Auto mode deep dive](deep-dives/auto-mode.md).
- **One separate clone per chat, one commit per task.** (Changed from a git worktree on 2026-11-29: a worktree shares settings, hooks, branches and stash with the user's checkout.)
  - The clone starts from the branch the user's checkout is on when the chat starts, with their uncommitted changes and new non-ignored files copied in, so the agent sees what the user sees. Ignored files (such as `.env`) are copied only if listed at onboarding.
  - Clones live in their own short folder, outside svapna's data folder. A clone has no remote pointing back at the user's checkout; svapna fetches finished work from the user's side.
  - Each finished task is a commit in the clone. That commit is the checkpoint. It covers files only: installs, migrations, pushes and writes outside the folder are not rolled back.
  - A task the orchestrator splits across child chats still lands as one commit: the children are merged into the parent's clone and the result is the task's commit ([task orchestrator](deep-dives/orchestrator.md)).
  - A task closed as done is committed in the clone; layer 6 then decides whether the commit is **brought back** onto that same branch on its own (`auto`, P2.8) or held on a review card for the user to bring back or keep in the clone (`approve` or `inspect`). If the user changed the same files meanwhile, bring-back stops and asks. This replaces the earlier explicit "apply to my checkout" step (Paril, 11 Dec).
  - Isolation is a **policy knob**. The alternative is working in place with a checkpoint commit or stash. Auto mode needs the clone; in place, a chat set to Auto behaves like Ask.
  - The clone is deleted when the chat is cleared.

## 3. Project onboarding

Each project starts with an **onboarding session** with the user. It writes a project config with:

- **Gate config:** the project's test command(s), its architectural constraint rules, and its task-completion criteria (validations 3–5). Any of these can be empty; svapna doesn't force them.
- **Policy knobs:** retries, escalation, review minimum, plan review, permissions, isolation (own clone or in place), and an **optional separate test writer** (off by default). These are **independent knobs, not a single "mode"**. They act as project defaults that a single task can override. (V2.3 builds the four knobs in open question 7; isolation, plan review beyond `showPlan`, and the separate test writer are deferred.)
- **Critical paths:** files and areas the user marks as sensitive. They feed the human review floor (section 4).
- **Memory seeds:** only what the user states in the preferences box; nothing is inferred from the session (Paril, 22 Dec; [dreams.md](deep-dives/dreams.md) S19). They come with V2.5, as the pending list does (Paril, 18 Dec; [memory.md](deep-dives/memory.md) Q24). Seeds still go to the probation bench like any other candidate. A slow cold start is accepted.

Example of a policy the knobs can express (token-restricted use): after one failed retry, stop and show the user the agent's plan so they can comment.

## 4. Validation

All seven layers ship in v1.

| # | Layer | When it runs | Built in or configured |
|---|---|---|---|
| 1 | Model output shape (known tool, valid JSON, args match schema) | Every model response | Built in, fixed |
| 2 | Action safety (permission rules: allow / ask / deny) | Before each action executes | Built in; rules set by the user |
| 3 | Tests | At task end, not after each edit | Configured per project |
| 4 | Architectural constraints | At task end, before any commit or merge | Configured per project |
| 5 | Task completion, by an **independent judge** | At task end | Criteria configured per project |
| 6 | Human review | At task end | Built in; level varies per task above a floor |
| 7 | Memory validation | Sleep phase, before a learning is stored | Built in, fixed |

- **End-of-task gate:** 3 → 4 → 5, stopping at the first failure. A passing run—or a layer 5 second `NOT_DONE`, `UNSURE`, or couldn't-run (which raises the floor to `approve` rather than looping)—commits the task; layer 6 then brings it back automatically at `auto` or holds it for review at `approve`/`inspect` (section 2, P2.8). Mark done runs no gate, and layer 6 still applies by paths (Paril, 11 Dec; [onboarding-and-gates.md](deep-dives/onboarding-and-gates.md)).
- **On failure:** the failure goes back to the agent, which decides. It retries a small, cheap mistake itself, and asks the user when it needs more input. Limits come from the policy knobs.
- **Independent completion judge (5):** a separate agent with fresh context. It sees only the user's original request and the final result, never the coding agent's reasoning.
- **Test-change guard:** any task that edits existing tests or gate config is flagged in code. The flag raises its review floor (except when the only cause is a user edit to gate config in the app, which flags for reward only), and the review shows the test diff separately.
- **Human review level:**
  - A **floor is computed in code** from the onboarding critical paths and the change's blast radius, by the paths it touches ("depends on" is deferred, Paril 11 Dec). Diff size is deliberately not used: a one-line fix can be the most important change.
  - The agent recommends a level from the task's risk, and struggle signals (retries, loops) can **only raise** it.
  - **Only the user can loosen** permissions or the floor. The agent never can.

## 5. Records

- **Think at chat level.** A **chat** is the primary record. One chat can contain many tasks, and a chat may drift across many unrelated tasks. Chats are the dream agent's main input.
- **Task boundaries live inside the chat, set by the harness:**
  1. A user request opens a task. A passing run of gate layers 3 to 5—or a layer 5 second `NOT_DONE`, `UNSURE`, or couldn't-run—closes the current task and commits it in the chat's clone; a failed layer 3 or 4 run or a first `NOT_DONE` leaves it open (P2.5; Paril, 11 Dec). Mark done and Mark done anyway close and commit without running the gate; a task with no changes closes without a gate or commit.
  2. The next request opens a new task in the same chat. The chat itself never has to close.
  3. A task's outcome label stays **provisional** for some active days.
  4. While that label is provisional, a **correction** downgrades it: the work is reverted or the old lines are put back, it is sent back at review with typed words, or the user's own words say it was wrong. A later task touching the same lines only raises the question for Stage A. A Discard is neutral. (Paril, 22 Dec; replaces v1's same-file rule; [dreams.md](deep-dives/dreams.md) Q3.)
  5. The chat shows a divider at each task boundary. Merging and splitting tasks come later if real chats show they're needed.
  6. Dreams score only tasks whose labels are final.
  7. A task the orchestrator splits across child chats is still one task with one record, owned by the parent chat. The children's retries, checks and declared memories roll up into it.
- **Named stores, each with its own retention:**
  - **Chat store:** the visible conversation.
  - **Task-record store:** the harness, not the model, records each task's start and end, outcome label, gate results, review verdict and the memories the agent declared it applied.
  - **Log store:** app events plus tool, MCP and connector calls, linked to the chat. **Logs are deleted with their chat.**
  - **Candidate pool** and **probation benches:** see section 6.
- **No learning from internal steps.** "Internal steps" means the model's **hidden reasoning (chain of thought) only**. It may be poisoned by model labs to prevent distillation, and svapna is not a distillation pipeline. Visible signals such as retries, tool failures and corrections are fair input.
- **Dream watermark:** each chat records the last message a dream processed, so a growing chat is read from where the last dream stopped, never double-counted.
- **Retention:**
  - Chats are kept under a size limit.
  - Near the limit, a background job deletes the oldest day of chats, re-checks the size, and repeats.
  - It **only deletes chats the dreams have fully processed.** Users can **pin** a chat so it is never deleted.
  - If un-dreamt plus pinned chats alone exceed the limit, the job **stops and warns the user** instead of looping.
  - Learnings keep a **snippet, hash and date** of their evidence, so they stay checkable after the chat is deleted.
- **Storage is files and folders inside svapna's home folder** (decided in the [first build slice](deep-dives/first-slice.md)): a folder per chat with append-only records. A vector store has been ruled out for memory. How the dream stores meet N9 on plain files is decided in the dream deep dive.

## 6. Sleep phase (dreams)

- The **dream agent** is internal. Users cannot change or edit it, but they can **inspect it**: every dream leaves a **trace** (observations, debate arguments, validator verdicts, score changes).
- **Trigger and process:**
  - Runs nightly during machine idle time. A missed night is caught up the next time svapna runs. The user chooses whether svapna may keep a plugged-in PC awake for it (Paril, 23 Dec; [dreams.md](deep-dives/dreams.md) section 18).
  - **One dream at a time**, held by a lock. It **pauses when the user becomes active.**
  - If the budget is over 90% used, the dream is deferred to the next cycle.
  - When the user set a quota, a dream stays under 20% of it, then stops and notifies the user. Nothing reserves that share: if the day's quota is gone, the dream is skipped and the morning note says why.
  - It is **checkpointed and resumable**, so a crash or a closed laptop never double-counts work.
- **Input:** the dream agent reads chats from their watermark. It reads tool-call logs only when it needs the detail.
- **It learns from both sides:** the human's corrections, and the AI's own mistakes, loops and wasted retries.

### Two stages

- **Stage A, per chat:** extract *observations* into the **candidate pool**. Each observation cites the messages it came from and carries a **provenance tag** for every span:
  - A **preference or instruction** must cite text the user typed. For a preference in one project, one short reply ("yes") or card answer may be a second, supporting source, stored with its question, never the only one (Paril, 22 Dec; [dreams.md](deep-dives/dreams.md) Q2).
  - Text from the repo can only support a **project pointer** (where something is and when to open it), and facts the harness recorded only an **AI failure**. Neither supports a preference or a rule ([dreams.md](deep-dives/dreams.md) S3).
- **Stage B, consolidation:** runs over the candidate pool plus existing memory.
  - Similar observations merge into one candidate learning with an evidence list.
  - **Recurrence counts distinct sources**, at most one per task and deduplicated by the cited text, so one text repeated in many chats counts once.
  - **Debate:** an **advocate** and a **skeptic** each present their best evidence for and against the candidate. The **validator** picks the winner or settles on a middle ground. The validator checks both arguments against the cited messages, and the two sides run on different models when more than one is available. It can also answer "not yet": the candidate waits for another source and isn't counted as rejected (Paril, 22 Dec; [dreams.md](deep-dives/dreams.md) section 17).
- **Probation bench:** a learning that wins sits on the bench before promotion. This applies to everything, including what the user stated.
  - The bench is a **quarantine**: benched learnings are invisible to the wake agent.
  - Bench time counts **active days in the same project**, so a weekend promotes nothing.
  - Benched items appear in the morning note with their promotion date, which gives the user a real window to reject. It is still information, not sign-off.
  - **Layer 7 is the promotion check.** It looks at evidence that arrived since benching, and confirms that the written node says what was approved, at the approved scope.
- **Explicit user instructions** (for example "always use pnpm in this repo"):
  - They skip the recurrence requirement, but not the debate or the bench.
  - The debate may narrow their scope. A rejection always appears in the morning note.
  - While they wait, they sit on a separate **pending list**, never in the memory graph. The wake agent sees them labelled "stated by the user, not yet confirmed", so svapna doesn't ignore what it was just told. V2.4 has no pending list; V2.5 brings it (Paril, 18 Dec; [memory.md](deep-dives/memory.md) Q24).
  - Only text the harness tagged as user-typed qualifies, so pasted text can't use this route. A pending instruction is shown only in the project where it was typed, until the pipeline sets its scope.
- **Loop protection:**
  - Signals a learning caused itself (for example, extra interventions because the self-assessment node said "ask earlier") can't confirm that learning.
  - When the user rejects or deletes a learning, a **tombstone** stops the next dream re-learning it from the same evidence.
  - **Silence is neutral.** A task the user accepted without comment is not approval. If git later shows the user reverted it or put the old lines back, that counts as a correction; other later edits don't ([dreams.md](deep-dives/dreams.md) Q3).
  - Contradictions that were kept side by side are resolved later by outcomes.

### Atomic dream writes

1. The dream builds its changes on a **staging branch** of the memory repo.
2. The **deterministic, zero-token integrity checker** runs there: links resolve, no orphan nodes, headers complete, size limits hold, no duplicate titles, referenced code paths exist.
3. A failed part is redone with the failure as context, **up to a cap**. After the cap, that part stays a candidate.
4. Only a passing staging branch is **swapped in atomically**, as one commit. The wake agent never reads a half-written graph.

### Output

- The user gets a **"here's what I learned yesterday" notification**, for information. They can edit a learning, reject it, or ask for a dropped one to come back.
- **User edits and restores** are the one direct write to memory:
  - An edit lands right away as its own commit and still passes the integrity checker. A task that is already running keeps the memory it started with, so the edit reaches the next task (Paril, 19 Dec; [memory.md](deep-dives/memory.md) Q15).
  - **Protected** means a dream can't rewrite the user's text. Scoring and decay still apply, but pinned and immune rules win.
  - If an edited node goes stale, or looks like the cause of a regression, the morning note tells the user and they decide.
  - A restore puts the memory back with a fresh score, resets its regression strikes, and lifts its tombstone.
  - If the user edits while a dream is mid-run, the dream rebases its staging branch on the user's commit and re-runs the checker before swapping. The user's text wins.
- Each learning is stamped with the **model and dream-logic version** that produced it.

### Human behavior and metacognition

- **Human behavior:** dreams learn *how* the user works. Stage A extracts where the user stepped in, what they corrected, when they rephrased a request, and tasks they abandoned. **A behavior is added only after it is confirmed over time.**
- **Metacognition:**
  - **Confidence per memory**, from its evidence count, recency and outcome-weighted score.
  - **Failure attribution:** each struggle is attributed to the model, the harness, the memory or the human. **Hard evidence beats LLM attribution:** git reverts or rewrites of the agent's change and explicit user corrections outrank a model's judgement.
  - **Self-assessment node:** "task types I struggle with". The wake agent reads it to ask earlier or slow down in its weak areas. Not in V2.5 (Paril, 22 Dec; [dreams.md](deep-dives/dreams.md) Q12).

### Memory lifecycle

- **Importance score.** Every memory carries a number, kept in a **separate score ledger**, not in the memory file. This keeps nightly score updates from touching every file, so one learning can be reverted cleanly.
- **What counts as used:** only memories the agent **declares it applied** in a task score. Opening a file is not use. The always-loaded root profile is scored separately.
- **Outcome-weighted reward:**
  1. At task end, the task record gets an outcome label from the gate results and the human review.
  2. **"Passed first time" is the clear positive**, and only when the gates actually checked something. Where no gate is configured, a task reviewed at `approve` or `inspect`, brought back and not corrected gives a smaller reward (Paril, 22 Dec; [dreams.md](deep-dives/dreams.md) Q4).
  3. **A task that weakened tests or gate config earns no reward**, whatever the outcome. Adding tests is fine when the gate ran ([dreams.md](deep-dives/dreams.md) Q4).
  4. Any other label (passed after retries, corrected, failed) goes through attribution, with hard evidence first. An abandoned task gives no signal (*open to Paril's veto;* [dreams.md](deep-dives/dreams.md) S31; before 22 Dec it went through attribution).
  5. **"Abandoned" is not automatically a failure.** The task may be done, requirements may have changed, or a proposed follow-up simply wasn't picked up.
  6. A memory is penalized only when attribution points at it, or when the user's correction contradicts it.
- **Decay counts active days only**, never days the user didn't use svapna. A holiday decays nothing.
- **Tiered decay.** Different kinds of memory decay at different rates; the root profile has its own, slower timer.
- **Deletion bench.** A memory whose score falls out doesn't vanish: it waits on a deletion bench first and can be rescued by use or by the user. Learnings sent there for stale code or regression stay invisible to the wake agent. One sent there for regression can only be rescued by the user; one for stale code also comes back by itself when its code is found again (Paril, 23 Dec; [dreams.md](deep-dives/dreams.md) section 18).
- **Immune memories** are exempt from time decay, but **bad outcomes still lower their score**.
  - When the user says "don't forget this", the memory has no timer. **Pinned memories are never deleted by penalties.**
  - In V2.5 only the user's pin does this; the AI marks nothing immune (Paril, 22 Dec; [dreams.md](deep-dives/dreams.md) Q7).
- **Versioning.** Memory lives in a **local git repository** inside svapna's data folder. It is never pushed. Each dream is one commit.
- **Code references.** *(Provisional.)* Learnings point at code by stable names (modules, symbols, directories), never line numbers. Each learning records the **branch and commit** where it was confirmed. Staleness is checked against that branch while it exists, and against the default branch once it is merged or deleted, so a branch switch or a long-lived feature branch doesn't look like deleted code. A stale learning goes to the deletion bench.
- **Conflicts resolve without the user:**
  1. Try to accommodate both, since most learnings don't truly conflict. Only the incoming one is worded more narrowly; a dream never changes a live memory's text (Paril, 22 Dec; [dreams.md](deep-dives/dreams.md) Q6, S28).
  2. The older one is never deleted by this step; if it was fading, it keeps fading (*open to Paril's veto;* [dreams.md](deep-dives/dreams.md) S29; before 22 Dec a fading one was deleted).
  3. If they differ by scope, the incoming one is kept to its project.
  4. Otherwise keep both, with a note telling the agent they may contradict and to use its judgement. Outcomes resolve them over time.

### Is dreaming helping?

- **Built in two steps** (Paril, 22 Dec; [dreams.md](deep-dives/dreams.md) Q11): V2.5 records these metrics for every dream and changes nothing by itself. The regression response below is built once the records show it would work.
- Three local metrics, tracked per project across memory versions: **first-pass rate**, **corrections per task**, and **model calls per task**.
- **Regression response**, when first-pass rate or corrections per task gets worse after a dream (compared against a baseline with at least the same minimum sample):
  - Nothing triggers before a **minimum sample** of **finalized** tasks in that project since the dream, for example 30 before and 20 after (waiting for provisional task labels to settle so late corrections are included). 10 tasks blamed a harmless dream about a quarter of the time in a simulation ([dreams.md](deep-dives/dreams.md) Q11).
  - Metrics are never compared across a model change, a dream-logic change, or a direct user edit to that project's memory.
  - The first response temporarily rolls back that dream's **per-project delta** on a staging branch (passing the integrity checker and stashing any later links to removed nodes): promoted learnings that were exposed in the regressed window (declared applied, opened, always-loaded, or changing navigation hints) go back to the probation bench flagged "regression suspect", and edited or deleted nodes revert to their pre-dream state for the check. Unexposed promoted learnings that were never opened or applied stay active. Protected user edits and learnings already on the deletion bench are left untouched.
  - A suspect's evidence is kept, and its score is frozen for that project while benched: no decay, and no penalty from the dream-level drop alone. While benched, Stage B matches new observations against it rather than creating a duplicate candidate.
  - **Isolation during checks:** while a project has an active recovery check or a re-admitted suspect in its watch window, new promotions for that project wait on the probation bench so concurrent dreams cannot confound the sample.
  - **Recovery check:** after benching, wait for the same minimum sample of finalized tasks in that project.
    - If the regressed metric(s) do **not** recover (or the other tracked metric worsens), the dream wasn't the cause: no strike is recorded, and suspects are cleared and return together through Layer 7 with no debate and no fresh evidence needed (any individual node failing Layer 7 drops on its own). Metric changes caused by the benching itself never count as per-learning evidence.
    - If a model change, dream-logic change, or user memory edit interrupts the recovery check, the check ends **inconclusively**: no strike is recorded, and suspects move to the fresh-evidence path below so they neither auto-clear nor stall indefinitely.
    - If the regressed metric(s) **recover**, the dream was the cause: each suspect takes a strike and enters the fresh-evidence path (or the deletion bench on Strike 2).
  - **Fresh evidence and new debate:** re-promotion needs at least one new distinct source from that project with a **source timestamp after the benching** (not merely processed later by a deferred dream). Evidence arriving during a recovery check is banked until the check finishes.
    - Suspects are queued and re-admitted **alone, one per evaluation window** (no other promotions in that project until the watch window completes its minimum sample; a model or dream-logic change ends the watch inconclusively and unblocks the queue), so a later regression points at one learning.
    - Right before a suspect's turn, it goes through a **new debate**. The skeptic receives per-learning task records with base rates (passes vs. retries, corrections and failures where declared applied, and their attribution), plus opened/always-loaded exposure and dream-level context for nodes that aren't declared applied (such as root-profile entries or retrieval hints).
    - If the **advocate wins**, the morning note announces its promotion date and Layer 7 checks the node before promotion. A **middle-ground** rewrite inherits the strike count and waits a probation window so the user sees the new wording. If the **skeptic wins**, the suspect moves to the deletion bench.
  - **Two strikes:** a learning whose **confirmed** regression triggers a second time (after a second recovery check confirms recovery) moves to the deletion bench. User restore resets its strike count to zero.
  - **Expiry and quarantined deletion bench:** a suspect with no fresh evidence after a set number of active days in the project (for example 30, starting after the recovery check concludes) moves to the deletion bench. Regression suspects on the deletion bench stay **invisible to the wake agent** — only the user can rescue them, never "rescued by use". If deleted from the deletion bench, they leave a regression tombstone so future chats cannot re-learn them as fresh 0-strike candidates.
  - **User-scoped and shared learnings:** regression benching, fresh evidence and the active-day clock apply **per project** (suppressed only in the regressed project while staying active elsewhere). On two strikes, debate loss or expiry in one project, a learning that remains healthy in other projects has its **scope narrowed** to exclude that project instead of being deleted globally.
  - **Explicit user instructions** that are suspects are suppressed from wake context during the recovery check (so the check stays valid) and listed in the morning note and Memory View as under review after a regression. The user can **confirm** (queued after any active recovery check, then re-promoted via Layer 7 as user-protected without an AI skeptic override) or **drop** (creating a normal user-rejection tombstone). If ignored, they stay suppressed and never auto-delete; the time limit does not apply.
  - **Large, clear drop:** triggers an immediate per-project rollback of that dream's entire delta (never rolling back other projects or protected user edits) and enters the same suspect/recovery flow.
  - The user's own edits are never rolled back automatically. If one looks like the cause, the morning note says so and the user decides.
  - Every benching and rollback appears in the morning note.
- A **golden set** of recorded or synthetic chats, each with the learnings it should produce, re-runs whenever the dream logic changes, as a local regression check.

## 7. Feedback into the next wake

- A **root profile is always loaded**. Everything else is **retrieved on demand**.
- Memory is a **graph of files**:
  - The root profile holds only brief entries, for example a user preference or a convention of the current project, each with a one-line summary. It covers the user and the current project only; other projects are never shown. (Paril, 19 Dec; [memory.md](deep-dives/memory.md) Q8.)
  - Each entry points to a deeper file, and so on down.
  - The agent opens deeper files only when the task needs them.
- **Every entry says when to open it,** not just what it is. For example: "frontend.md: React conventions, open when touching UI."
- **The tree evolves into a graph.** Cross-cutting learnings become shared nodes linked from many places, so they are never copied.
- **No vector store.** The agent navigates from the root profile.
- **The codebase is the source of truth.** Memory holds learnings plus pointers into the code, never documentation of the code.
- **Transparency:** each chat records which memories the agent applied, and the user can see them: a quiet line on the finished task lists them by title, and each opens in the Memory View (Paril, 19 Dec; [memory.md](deep-dives/memory.md) Q25).

## 8. Accepted risks and limits

- **Free-tier privacy:** Google's unpaid Gemini terms allow use of submitted content. Accepted while building svapna on our own code. Users bring their own API and choose their own terms.
- **Data-folder reach:** agent commands or other people on the machine can reach svapna's data folder. The user's decision. Forged files there (an acknowledgement, a config with an Auto default and a matching state file) make new chats start in Auto: at once for a project whose config the daemon hasn't read since it started, else after a restart (Paril, 18 Dec, V2.3 O8). Memory is within the same reach: a change made while the daemon runs is held until the user accepts it, but memory and its record rewritten together while the daemon is stopped are taken as svapna's own at the next start. A forged memory for all projects then reaches every project (Paril, 18 Dec; [memory.md](deep-dives/memory.md) P-R1).
- **Tool programs run with your rights (V2.6, Paril, 26 Dec):** an outside tool server that is a program on this PC can do anything the user can. svapna checks each call to it, but its file and command rules don't reach inside it.
- **Files that a tool program loads by itself (V2.6, Paril, 31 Dec):** before svapna starts a tool program again, it compares the files that the start command names with the chat's starting copy, and asks when they differ. Other files that the program loads from the copy aren't compared, so it can run code the agent changed without a question. The form where the user adds a program says so.
- **A changed list of tool servers (V2.6, Paril, 26 and 29 Dec):** a change made while svapna runs is held until the user accepts it. Other software that rewrites the list and its record together while svapna is closed can make svapna start the wrong program, and that program then gets the values saved for that server. A service's saved key never goes to another address that way.
- **Single device:** memory lives on one machine and one memory repo serves all projects.
- **Cold start:** nothing is learned in the first days, by design.
- **Agent code runs before review (every mode):** code the agent writes can run with the user's rights before they review it, for example through the project's test or build command. Such code can also use the network without a stop. The project's gate commands and its clone-time install run without a prompt in every mode, an accepted risk (Paril, 11 Dec, V2.3 Q8); the Auto notice and onboarding say so. The [OS sandbox deep dive](deep-dives/os-sandbox.md) (Windows first) found no design that contains this code without admin rights or an always-running system service, which v1 rules out, so the sandbox is parked. Until a sandbox passes its spike, this risk stays open and nothing in Auto is relaxed because of a sandbox. Approving a script approves that file, not the files it loads.
- **The judge is the only guard for some classes (Auto mode, decided 2026-12-10):** with no name lists, nothing in code catches publishing, sending data out, elevation, machine-state changes, shared systems, or logins other than git's credential manager (ssh-agent, cloud CLIs, and the git logins Auto's helper reset leaves open: `_netrc`, a password inside a URL or added by `url.<x>.insteadOf`, a URL-scoped `http.<url>.extraHeader`, and Windows sign-in, pending a loopback test). A model judge does, measured against a labelled set before ship and described as measured, never proved. It was first measured on 24 Dec (A5 "Results"). The risk notice lists these classes.
- **Auto's fallback can be forced:** when the judge can't run, Auto behaves exactly as Ask, where prefix allow rules run. The agent could burn judge quota on purpose to reach that state.
- **Hostile repo at clone time (with onboarding):** once onboarding runs the project's install when it creates a chat's clone, the repo's install scripts run without a prompt in every mode (and before Auto decides anything). The risk notice and onboarding form say so from then. V1 runs no install at clone time.

---

## Deep-dive requirements (from the round-2 review)

These findings are settled in direction but decided in their component deep dive. Each starts from the reviewer's suggestion; Paril makes the call there. Full scenarios are in the round-2 review.

| # | Component | Requirement to resolve | Starting suggestion |
|---|---|---|---|
| N6 | Scoring | A positive signal when gates are empty; what "first time" measures; whether "declared applied" is checked | Declared use refreshes the decay clock; a human approval above the lowest level counts as a check; the harness counts test runs inside the task; drop declarations for memories the agent neither opened nor was shown in the root profile (built in V2.4; [memory.md](deep-dives/memory.md) R16); track declaration rate per model |
| N7 | Records, Stage A | Provenance tags assigned by the harness at record time, not by a model; pastes; sources for project conventions; re-check after the validator | Harness stamps each message's author; pastes get their own tag from the UI paste event; conventions need a repo file on the default branch; a learning that says "run this command" needs user-typed text; code re-checks a "middle ground" claim |
| N9 | Dream | One commit point for all dream state; where the score ledger lives; how a task pins a memory version | The memory commit hash is the commit record and other stores apply against it idempotently; each task records the memory commit it started on; a running task counts as "active"; memories get stable ids |
| N10 | Validation | Define the "gate surface"; whether same-task tests count for reward | **Partly decided ([onboarding-and-gates.md](deep-dives/onboarding-and-gates.md)):** two user-owned case-insensitive glob lists (test files and check config) plus svapna's gate config and gate commands' `runs_file`; weakening is flagged, adding tests is not (Q9, S21, S22). Still open (V2.5): the reward rule; V2.3 records the facts (S6) |
| N11 | Scoring, git | Which git events count as hard evidence, the window, and the owner | Only explicit reverts and edits to the agent's lines within a short window are hard; later edits are weak; agent commits carry a task id; a git check at dream start writes late outcomes |
| N12 | Validation | The completion judge's inputs; block or advise; an off switch | **Decided ([onboarding-and-gates.md](deep-dives/onboarding-and-gates.md)):** one toolless call (`completionJudge` role) over capped user messages (typed/pasted marked), capped post-layer-4 diff, layer 3–4 pass results and criteria; first `NOT_DONE` retries, second `NOT_DONE`/`UNSURE`/couldn't-run commits and raises review floor to `approve`; runs only when criteria are non-empty, with no on/off knob (Q10–Q12, S14–S15, S25) |
| N13 | Records, dream | Keep chats with live candidates; snippet rules; pool expiry; how Stage B narrows comparisons | Code copies snippets with context; keep chats that still have candidates, or accept snippet-only checks; expire a candidate after some active days without a second source; bucket by project, scope and type before any LLM merge; a user chat delete offers to purge what came from it |
| N14 | Provider, dream | Budget unit, period and owner; the dream's share and cap; what a short-budget dream does first | **Decided (wake loop):** the quota is optional and user-set per provider, as calls per day and/or tokens per day, whichever is hit first; svapna owns the meter; dreams stay under 20% of it, with no reserved share. Still open: what the dream does first; the original suggestion was that the dream works in value order (Stage A, scoring, then debate on the most-recurring candidates) and stops cleanly; the morning note shows its cost |
| N15 | Wake safety | The two absolute claims (only the user loosens permissions; nothing enters memory directly) against the accepted data-folder risk | **Partly decided (wake loop):** writes to the data folder, permission settings and gate settings always ask the user, even in Auto. **Decided for memory (Paril, 18 Dec; [memory.md](deep-dives/memory.md) Q20):** a change to memory made outside svapna is held, not only reported. Tasks keep using the last accepted memory; the user sees the change, then accepts it, which runs the checker, or undoes it; a sign outside the Memory View says that memory is held or unavailable. The project config is held the same way (V2.3 O1) |
| N16 | Dream | Is a user rejection a block on old evidence, or standing counter-evidence? | Store a rejection as a user-typed statement against the claim; the skeptic always receives it; re-learning needs clearly more new evidence, and the morning note says "you rejected this before" |

Decided in [dreams.md](deep-dives/dreams.md) (22 Dec): N6, N7, N9, the reward rule in N10, N11, N13, the dream's order of work in N14, and N16.

## Open questions (for the deep dives)

1. **What dreams extract, and for which scope.** *Decided* (Paril, 22 Dec; [dreams.md](deep-dives/dreams.md) Q1): user preference, behavior, project convention, project pointer and AI failure; self-assessment later. Every rule needs the user's typed words. Decisions about the product being built are not learned; spending and deleting are never learned, and a habit about merging, pushing or publishing goes live only when the user accepts it in the morning note ([dreams.md](deep-dives/dreams.md) section 17).
2. **Code references and immunity for facts.** Learnings plus pointers, staleness against the default branch (section 6). *Decided* (Paril, 22 Dec; [dreams.md](deep-dives/dreams.md) Q7): no AI-set immunity in V2.5.
3. **Large-repo cost.** A clone per chat may be expensive for huge repos (disk, start time, and dependencies installed per clone). v1 runs the project's install command when needed; revisit with the first real large repo.
4. **Memory graph structure.** Node format, link types, and how a tree node becomes a shared node. *Decided* (Paril, 18 Dec; [memory.md](deep-dives/memory.md) Q2, Q4, Q7): one repository with a folder per project and one for the user; Markdown files with a TOML header; two link types, `open` and `conflicts`. A node is shared once more than one node links to it.
5. **Scoring details.** The outcome-label taxonomy, reward, penalty and decay rates per tier, bench durations, the drop threshold, the recurrence threshold, and the regression window for auto-revert. *Decided* as starting numbers (Paril, 22 Dec; [dreams.md](deep-dives/dreams.md) section 8).
6. **Storage technology** for the stores in section 5. *Decided:* files and folders in svapna's home folder (first build slice).
7. **Policy knobs.** The exact knob set, their defaults, and how the onboarding session collects them. *Decided* (Paril, 11 Dec; [onboarding-and-gates.md](deep-dives/onboarding-and-gates.md)): default mode, gate retries (default 2), escalation (`ask` or `showPlan`) and a raise-only review minimum, collected by a capped onboarding run and a form.
8. **Human review levels.** What the levels are, and how blast radius is computed. *Decided* (Paril, 11 Dec; [onboarding-and-gates.md](deep-dives/onboarding-and-gates.md)): `auto`, `approve` and `inspect`; blast radius by paths only, from the user's lists and P2.8's risky list.
9. **Desktop UI stack** and how it talks to the agent loop. *Decided:* Tauri 2 with strict TypeScript over local IPC; React (first build slice).
10. **Provider interface contract.** *Decided* in the wake loop deep dive.
11. **Deletion bench visibility.** "Rescued by use" needs a score-decayed memory to stay visible; learnings benched for stale code or regression stay invisible. Only the user rescues one benched for regression; one for stale code also returns when its code does. *Decided* ([dreams.md](deep-dives/dreams.md) S9 and section 18).
12. **Process model.** *Decided:* a Rust daemon plus the Tauri app.
13. **Retrieval misses.** How to measure them, and how to repair a bad "when to open" hint. *Decided* (Paril, 22 Dec; [dreams.md](deep-dives/dreams.md) Q6): the note tells the user; no automatic rewrite.
14. **Golden set.** A meaning-level matcher, a fake clock for bench and decay, re-runs on model changes too; it depends on the parked taxonomy. *Decided* ([dreams.md](deep-dives/dreams.md) S23).
15. **CI and model calls.** Recorded model output for CI; live golden runs locally. *Decided* ([dreams.md](deep-dives/dreams.md) Q23).
16. **Confidence against importance.** Two numbers per memory: which drives what. *Decided* ([dreams.md](deep-dives/dreams.md)): code computes confidence and shows it in the Memory View; the score alone drives decay and benching.
17. **Pinned memory with a low score.** What the score does. *Decided* (Paril, 22 Dec; [dreams.md](deep-dives/dreams.md) Q9): shown, never acted on.
18. **Root profile.** How an entry leaves the always-loaded set. *Decided* ([dreams.md](deep-dives/dreams.md) Q8, S9).
19. **Self-assessment exit.** Define "self-caused" for reward as well as for evidence. Waits with the self-assessment node ([dreams.md](deep-dives/dreams.md) Q12).
20. **Scope rule.** Evidence from one project gives project scope unless the user said otherwise. *Decided* ([dreams.md](deep-dives/dreams.md) S2): two projects, or the user's typed words saying so.
21. **Project identity.** Not by path, since clones and moved repos differ. *Decided:* a svapna id kept in its home folder, matched by the repo's root commit, with the last-known path as fallback; it asks when they disagree (first build slice). First-class projects are decided in [onboarding-and-gates.md](deep-dives/onboarding-and-gates.md) (V2.3).
22. **Parallel chats on one project.** *Decided:* allowed with no cap and no scheduler. Quota goes to whichever chat asks first, and overlapping files show up at bring-back. When one task needs parallel work, the agent can propose splitting it across child chats, and nothing splits until the user accepts ([task orchestrator](deep-dives/orchestrator.md)).
23. **Deep-dive order.** Suggested start: the wake loop and records, which don't depend on the parked taxonomy.
