# Deep dive: project onboarding and the end-of-task gate

**Status:** decided by Paril on 11 Dec 2026. He took the Fable reviewer's recommendation on all 15 calls (Q1 to Q15, listed under "Decisions (Paril, 11 Dec)") and vetoed none of the reviewer's settled items S1 to S28. Each settled item is marked in the text "(settled by the reviewer; Paril, no veto, 11 Dec)". The draft went through two rounds with the reviewer on 10 Dec. Base: main 5f07a77. Issue #138 (V2.3). It builds on V2.2 (Auto mode, specs A1 to A4). The build and package breakdown is [docs/plans/v2.3-packages.md](../plans/v2.3-packages.md).

**Scope:** first-class projects; the onboarding session; the Auto project default; the rules list view (A4 Open 2); the optional install when a chat's clone is made; gate config, policy knobs and critical paths; validation layers 3 to 6 (tests, architectural constraints, the independent completion judge, the human review floor). It resolves N10, N12 and architecture open questions 7 and 8. Memory seeds are touched only where onboarding produces them; the memory and dream work is V2.4 and V2.5.

## Headline

- A project becomes something the user can see and set: one settings page per project, reached from its sidebar group.
- Onboarding is optional and offered once, as a card the user can skip. A capped, read-only run reads a little of the repo and drafts the project's checks; the user edits and accepts them. Skipping is fine: empty checks mean no checks.
- The gate runs when the agent says it is done: tests, then constraints, then a fresh-context completion judge, which runs only when the project has completion criteria. A failure goes back to the agent and the task stays open, within a retry limit the user sets.
- Human review sits where the work leaves svapna. The task gets its one commit when the automatic layers pass. Layer 6 decides whether that commit goes to the user's folder on its own (today's P2.8) or waits for the user's click.
- The review floor is computed in code from paths: the user's critical paths, the gate surface, and the risky paths P2.8 already knows. Diff size is never used, not even a cut diff. There is no built-in table of file names.

## What the architecture already decided

These are settled and are not reopened here.

- **Harness, not overlord** (§0). svapna never forces tests or a process on a user. Any part of the gate config can be empty (§3).
- **Onboarding writes a project config** (§3, §1 diagram) with gate config, policy knobs, critical paths and memory seeds. The config lives in svapna's own folder (§1: "project config (in svapna's own folder)"), outside every workspace (§2).
- **Policy knobs are independent, not one "mode"** (§3): retries, escalation, plan review, permissions, isolation, and an optional separate test writer that is off by default. They are project defaults a single task can override.
- **Memory seeds** are only what the user states or what is inferred in the session, and they go to the probation bench like any candidate (§3). A slow cold start is accepted (§8).
- **Gate order** (§4): 3, then 4, then 5, then 6, stopping at the first failure; then apply to the user's checkout (that explicit apply step is superseded by P2.8, see Records below). On failure the agent decides: it retries a small, cheap mistake and asks the user when it needs input. Limits come from the knobs.
- **Layer 3 runs at task end**, not after each edit. **Layer 4 runs before any commit or merge.** Both are configured per project (§4 table).
- **The completion judge is a separate agent with fresh context.** It sees only the user's original request and the final result, never the coding agent's reasoning (§4).
- **Test-change guard** (§4): a task that edits existing tests or gate config is flagged in code; the flag raises its review floor, and the review shows the test diff separately. Such a task earns no reward (§6 "Outcome-weighted reward" 3).
- **Review floor** (§4): computed in code from critical paths and blast radius (what the change touches and depends on). Diff size is deliberately not used. The agent recommends a level; struggle signals can only raise it. Only the user can loosen permissions or the floor.
- **Writes to svapna's data folder, permission settings and gate settings always ask the user in every mode (P2.1 R5), as a hard stop in Auto (A1 O3)** (§2, wake-loop "Permissions"). So the agent can never change the gate config by itself.
- **Ignored files** such as `.env` are copied into a clone only if listed at onboarding (§2, wake-loop "Worktrees").
- **Install at clone creation:** once onboarding exists, svapna runs the install command itself when it creates a chat's workspace; V1 runs none; an install the agent runs fetches from the network, so in Auto it asks (auto-mode "Protections adopted from the review"). Running the repo's install scripts before Auto decides anything is an accepted risk, and the risk notice says so from then (§8 "Hostile repo at clone time"; auto-mode "The mode").
- **Auto project default:** "No project default yet. Every chat starts in Ask. A project default arrives with onboarding" (auto-mode "The mode").
- **Rules screen:** it warns when a rule covers an interpreter broadly, such as `python *` (wake-loop "Permissions").
- **Records** (§5): a passing gate run closes the current task (P2.5; §5.1 to be amended), and the task gets a commit; the task record holds gate results and the review verdict. §1, §2 and §4's explicit apply step is superseded by P2.8 for tasks layer 6 does not hold. Only "passed first time" is a clear positive, and only when the gates checked something; empty gates give no signal (§6).
- **Orchestrator** (orchestrator.md): children run layers 3 and 4 only; a child out of retries follows the escalation knob; the merged result runs the full gate once, with one human review; the floor and test-change guard use the merged diff; a merge conflict in a critical path always goes to the user; no splits when a project works in place.
- **Metering** (wake-loop "Usage and quota"): the task owns its completion judge and separate test writer calls; judge calls are charged to the task but shown as a separate line from the roles memory can influence.
- **Context** (wake-loop "Agent loop", P1.4 C1, C4): every agent call carries a project config summary slot, budget 2,000 tokens, empty until now.
- **Gate strip** (P2.6 T1, TL8): the task divider shows only checks that ran.
- **First-class projects come later** (open question 21; first-slice "Project identity"). Identity itself is decided: a svapna id matched by root commit, last-known path as fallback, svapna writes nothing into the repo.

## Tensions in the sources

### The three the first draft named

1. **Apply after review vs automatic bring-back.** Real. Architecture §1's diagram, §2 ("After human review, an explicit 'apply to my checkout' step") and §4 ("After 6, the result is applied") put an apply step after review. P2.8 (Paril, 3 Dec) is later and brings a task closed as done back on its own, right after its commit. So automatic bring-back stands, and §1, §2 and §4 need a docs amendment. Layer 6 sits between the commit and bring-back (Q7).
2. **"Each gate run closes the current task"** (§5.1) against **"the failure goes back to the agent"** (§4) and P2.5 (30 Nov: the task stays open until `finish_task`, Mark done, Close or Discard; M1, one commit per task). Real; P2.5 is later. Only a passing run of layers 3 to 5 closes the task; a failed run leaves it open (S1; settled by the reviewer; Paril, no veto, 11 Dec). §5.1 needs a one-line amendment.
3. **The optional separate test writer** (§3) against the project rule that our development process is never built into the product. Not a contradiction: §3 made it a product knob, off by default. V2.3 does not build it (Q15).

### Contradictions the first draft did not flag

4. **A judge on an implicit criterion vs §3 and §0.** §3 says the completion criteria "can be empty; svapna doesn't force them". A judge that runs on an implicit criterion when the criteria are empty breaks that, and makes the gates never empty, which changes §6's "empty gates give no signal". Resolved by Q12: the judge runs only when the project has criteria.
5. **A cut diff raising the floor vs §4.** The first draft's D4 made a cut diff raise the floor to `approve`. That uses diff size, which §4 says is "deliberately not used". Dropped (S14; settled by the reviewer; Paril, no veto, 11 Dec).
6. **A built-in manifest, lockfile, CI, hook and agent-instruction row in the floor table.** No such table exists in any spec. It would be a new per-ecosystem name table, the kind Paril dropped on 10 Dec. Resolved by Q14: no built-in table.
7. **"Any gate retry raises `auto` to `approve`".** §4 lets struggle signals raise the floor but sets no threshold. Layer 3 runs only at task end, so a first failed run will be common, and this rule would hold most tasks. Resolved by Q14: only a second failed gate run, a judge `NOT_DONE` or `UNSURE`, or a third Auto block raises it.
8. **"A hard stop in every mode (A1 O3)".** A1 M5 says `hardStop` exists only in Auto. In Ask and Accept edits it is P2.1 R5's always-ask. Fixed in section 1.
9. **D5 cited A2 Z6 for `medium`.** Z6, as merged, pins the strong judge at `high`. Fixed in section 10: the completion judge has its own pinned level. Paril moved Auto's strong judge to `medium` at 17:25 UTC on 10 Dec, and the A2 PR carries the Z6 edit. Either way the two levels are set separately.
10. **"Children don't re-install, since they start from the parent's clone as it is".** A child clone carries no ignored files, so it has no `node_modules`, and its layer 3 would fail. The orchestrator is not built. The claim is removed (section 5).
11. **Copying listed secret-named files.** That follows §2 but amends P2.2 C2 ("not copied even when not ignored"). Section 5 says so.

## 1. First-class projects

Today a project is an id (`projects/<projectId>.json`: root commits, last-known path), a sidebar group (P1.6 T3), a rules file (P2.4 R1) and an Auto notice acknowledgement (A3 M4). The user can't see or set anything about it as a whole.

V2.3 adds:

- **A project config file,** `projects/<projectId>.config.toml`, TOML beside the identity file, with a P2.4 R6-style hash (S2; settled by the reviewer; Paril, no veto, 11 Dec). It holds gate config, knobs, critical paths, gate surface, install and copied ignored files. The rules file stays where it is.
  - An edit made outside the app is held until the user acknowledges it in the app, with the changes listed. The state file keeps the last acknowledged content so the changes can be listed.
  - While the file is `changedOutside` or `unreadable`: no check or install command from it runs, the gate stops on an acknowledge card, every floor is at least `approve`, and new chats start in Ask (S2; settled by the reviewer; Paril, no veto, 11 Dec).
- **A project settings page,** opened from the sidebar group. No rename: the display name follows the folder name (P1.6 T3) (S3; settled by the reviewer; Paril, no veto, 11 Dec). Sections: checks (gate config and gate surface), review (critical paths, review minimum), new chats (default mode, install, ignored files to copy), rules (section 4), and "Run onboarding again".
- **The project config summary** in the agent's context slot (P1.4 C1): check names and their exact commands, then the completion criteria, then the critical paths, in that order, within the 2,000-token budget, cut from the end. The slot is labelled as project settings data. It changes only when the config does, so the cached prompt prefix holds (S17; settled by the reviewer; Paril, no veto, 11 Dec).
- Writes to the config come only from app actions over the authenticated pipe (P2.4 C), like rules. An agent write there always asks in every mode (P2.1 R5), as a hard stop in Auto (A1 O3). What happens when the user allows it at that prompt is in section 7 (S18).
- **Non-git folders** keep their read-only chats. Onboarding is not offered for them until git is initialised (P2.2 N3), since there is nothing to check.

## 2. The onboarding session

A capped, read-only run drafts one proposal, then the user edits it in a form (Q1). It is offered once, as a card the user can skip (Q2).

- **When.** At the first chat in a project with no config, as a card above the composer: "Set up checks for this project?" with Set up and Skip. Skip writes an empty config and the card never returns; the settings page can run it later. V1 projects get the same card at their next new chat.
- **The draft.** Set up starts a short, read-only run in a chat marked as onboarding (S12; settled by the reviewer; Paril, no veto, 11 Dec):
  - at most 8 model calls and a 50,000-token history;
  - the first call carries a harness-built depth-2 file listing, names only, at most 300 entries, so no calls go on listing;
  - tools are read, list and search inside the clone only; reads outside the clone are denied, not asked; no shell, write, MCP or mode change;
  - it ends with one call to `propose_project_config`, offered only in an onboarding chat, never a write.
- **The proposal's fields** are exactly: check commands for layers 3 and 4, with names; gate-surface globs (test files, check config); critical-path suggestions; an install command; ignored files to copy. There is no field for knobs, the default mode, the "run without asking" tick or completion criteria. The tool's input is schema-checked: single-line commands of at most 500 characters (S12; settled by the reviewer; Paril, no veto, 11 Dec). The model never proposes completion criteria: they are free text that would sit in every agent call's system slot and in the judge prompt (S13; settled by the reviewer; Paril, no veto, 11 Dec).
- **The user decides.** The proposal opens in a form. Each item is marked "suggested by svapna", shown verbatim with control and bidi characters escaped (S12), and has its own tick. The user edits, removes or adds each item. The criteria box is the user's own, capped at 1,000 characters and never pre-filled (S13; settled by the reviewer; Paril, no veto, 11 Dec). The form also offers a one-tick default criterion, "the result does what I asked" (Q12). The knobs sit at their defaults (section 6) under "More settings" and are never filled by the model. Accept sends the final values the user sees, not a proposal id, and the daemon writes the config from them. Nothing is accepted by default.
- **What the form says.** Which shell runs the commands, Git Bash or PowerShell (S17; settled by the reviewer; Paril, no veto, 11 Dec). That a listed `.env` is within reach of any code the agent writes (S28; settled by the reviewer; Paril, no veto, 11 Dec). That gate commands run code the agent changed without a prompt (Q8). That an empty gate surface leaves only svapna's own gate config guarded.
- **No stated-preferences box in V2.3** (Q3). A box svapna then ignores would look broken. It arrives with the pending list, in V2.5 (Paril, 18 Dec; [memory.md](memory.md) Q24).
- **Auto.** If Auto is available, the form offers the default mode (section 3) and shows the Auto risk notice before Auto can be picked (§8: "Onboarding says so when it offers Auto").
- **Cost.** At most 8 calls once per project, metered to the onboarding chat; zero if skipped. No onboarding call is ever made without the user pressing Set up.

## 3. Auto project default

- A knob, **default mode for new chats:** Ask (default), Accept edits or Auto (Q4).
- Auto can be picked only when Auto is available (A3 M6: `dev` builds now; release builds once `AUTO_RELEASED` is true, which waits on A5) and the project has acknowledged the current notice (A3 M4, M5). Picking it in onboarding or settings shows the notice first, the same dialog as A4 N. (Paril released Auto on 11 Dec, so release builds offer it now.)
- **A new chat takes Auto only when A3 M7's checks pass:** availability is not `off` and the project acknowledged the current notice version. When they fail, the chat starts in Ask, as `chat.setMode` would refuse it. Lasting causes (no clone, an elevated daemon, PowerShell only) use A3 D1's degraded Auto with its indicator, not a second "start in Ask" rule (S26; settled by the reviewer; Paril, no veto, 11 Dec). While the config is `changedOutside` or `unreadable`, new chats start in Ask (S2).
- The notice gains back its clone-time install item (auto-mode "The mode", item 3; A3 M3 and A4 N2 leave it out in V1). It also gains a line that project checks and the install run without the judge, so "publishing and downloads always ask" does not cover them (Q8). Both go in one `AUTO_NOTICE_VERSION` bump, and every project sees the notice again.
- Orchestrator children keep inheriting the parent's mode (orchestrator.md), not the project default.

## 4. Rules list view (A4 Open 2)

A4 B4 notes "(evidence in Auto)" in the change lists and leaves a full list to onboarding. The list can only tighten (Q5):

- One list per project on the settings page: every user rule with its verdict (allow, ask, deny), class (read, write, shell), pattern in P2.1 R6's display form, exact or prefix, and created date. In Auto-capable builds each allow rule says "(evidence in Auto)" (A4 B2, B4).
- **Remove** any rule.
- **Add deny and ask rules** in a small form validated by P2.1 R6 and written through P2.4 R4's path, so comments and unknown keys survive. Allow rules still come only from prompts.
- The wake-loop warning on rules that cover an interpreter broadly (`python *`) shows on the row.
- A read-only "built in" section names what code always does: secret files denied, svapna's folder and gate settings always ask, outside writes ask. No class table and no command names (A4 X5).
- While the rules state is `changedOutside` or `unreadable` (P2.4 R6, R7), the list shows the P2.6 R1 line and its Acknowledge button at the top, and edits wait until it is resolved.

## 5. Optional clone-time install and copied ignored files

Both are project config, set at onboarding or in settings, empty by default.

**Ignored files to copy:** a list of globs.

- After P2.2 C's copy-in, matching ignored files are copied too, with P2.2 C2's other exclusions kept: no links or junctions, no nested repositories.
- Secret-named files listed here are copied. That is what listing `.env` means (§2), and it amends P2.2 C2 ("not copied even when not ignored"). The secret-file deny still applies to the agent's reads (wake-loop "Worktrees"). A test that reads `.env` can then work while the agent can't read it.
- The copy is capped at 200 MB and 20,000 files. The rest is skipped with a reason in the copy report. The form says that a listed `.env` is within reach of any code the agent writes (S28; settled by the reviewer; Paril, no veto, 11 Dec).
- Cost to know: pnpm's `node_modules` is made of links and junctions, so it can't be copied this way; an install is the route.

**Install command:** one command line. Off by default; when set, it runs after the baseline, tracked changes go into an `svapna install` commit, and a failure doesn't fail the clone (S4; settled by the reviewer; Paril, no veto, 11 Dec).

- It runs after the baseline commit, in the clone's start folder, through P2.3's runner and environment, in its own job object, with a 10-minute default limit. The chat shows "Preparing the workspace: installing". A first message waits, as it waits for `preparing` today (P2.2 W1). Its output goes to the log, and the chat shows only pass or fail (S17; settled by the reviewer; Paril, no veto, 11 Dec).
- Stop cancels a running install and leaves the clone ready (S17; settled by the reviewer; Paril, no veto, 11 Dec).
- It is harness-run: the permission engine doesn't judge it, because the user approved the exact text in the config. In Auto it runs with the credential helper reset like any Auto command (A3 G1), so a private registry that needs a git login fails; a registry token in the user's profile still works. While the config is `changedOutside` or `unreadable`, it doesn't run (S2).
- Tracked files the install changed (a lockfile rewrite, say) go into a second harness commit, `svapna install`. The copy report lists those files.
- **The `svapna install` commit is only the first task's start commit and the bring-back base.** A3 S4's "starting snapshot" stays P2.2 T5's baseline from before the install. Otherwise files an install script writes would count as known scripts in Auto (S4; settled by the reviewer; Paril, no veto, 11 Dec). Task diffs and bring-back still never carry install noise.
- Failure never fails the clone. The chat says the install failed, with its output in the log, and the agent can run it itself (an install it runs asks, in every mode that asks for network).
- **Orchestrator children:** whether they install is left to the orchestrator build (architecture open question 3). A child clone carries no ignored files, so it has no installed dependencies unless something puts them there (S4).

## 6. Gate config, policy knobs and critical paths

**Gate config**

- **Layer 3, tests:** a list of named commands, each with a working folder inside the clone and a time limit: 10 minutes by default, 60 at most (S10; settled by the reviewer; Paril, no veto, 11 Dec).
- **Layer 4, constraints:** the same shape. Commands only: lint, type check, licence check, a project script. No rule language and no model call in layer 4; plain-word constraints go into the layer 5 criteria (S5; settled by the reviewer; Paril, no veto, 11 Dec).
- **Layer 5, criteria:** the user's own free text, at most 1,000 characters, never proposed by the model (S13). Empty means no completion judge (Q12).
- **Gate surface:** two glob lists, test files and check config (section 7, Q9).

**Critical paths:** a glob list the user owns. The onboarding draft may suggest entries; only the user adds them. They feed the review floor (section 11) and the orchestrator's conflict rule.

**Matching.** Critical-path and gate-surface globs match case-insensitively on normalised repo-relative paths, with P2.1's matcher. Otherwise `SRC/Auth/x` slips past `src/auth/**` on Windows (S22; settled by the reviewer; Paril, no veto, 11 Dec).

**Policy knobs (open question 7, Q4).**

| Knob | Values | Default |
|---|---|---|
| Default mode | ask, acceptEdits, auto | ask |
| Gate retries | 0 to 10 | 2 |
| Escalation | ask, showPlan | ask |
| Review minimum | auto, approve, inspect (raise-only, S7) | auto |

Architecture knobs not built in V2.3: isolation (every git project gets a clone), the separate test writer, and plan review (only escalation's `showPlan` exists). They are not stored and not shown (Q15). There is no completion-judge on/off knob: the judge runs when the project has criteria (Q12).

- `showPlan` is one model call with tool calls refused, so the cached prefix holds.
- "Permissions" in §3's list is the default mode plus the rules list; it needs no separate knob.
- **No loosening knob.** The raise-only "review minimum" knob stays (S7; settled by the reviewer; Paril, no veto, 11 Dec).
- **A single task overrides the knobs only through card answers:** "Let it try again", "Mark done anyway", "Bring back" on a held review. Every override is a user click and is recorded. The agent can never loosen a knob; it can only recommend a stricter review (S8; settled by the reviewer; Paril, no veto, 11 Dec).

**How onboarding collects them:** the knobs sit at their defaults under "More settings" on the onboarding form. The model never fills them.

## 7. The end-of-task gate: when and where it runs

The flow:

1. The agent calls `finish_task` (P2.5 F). If the clone has no changes against the task's start commit, the gate doesn't run: the task closes as today with "no changes".
2. If the config is `changedOutside` or `unreadable`, the gate stops on the acknowledge card and runs nothing from the file (S2).
3. **Layers 3 and 4 run on the clone's working tree, before the commit.** Layer 4 runs "before any commit" (§4), and a failure must not leave a second commit on the branch (P2.5 M1). The status line names the running check and offers Stop. A `gateStarted` record is written first (S27).
4. **One tree, after layer 4 and before layer 5.** Once layer 4's last command has exited and its job is killed, one tree is taken. Layer 5's diff, the guard, the floor and the commit all come from that tree. Files the checks changed (snapshots, formatter fixes) are in it and are listed as "changed by checks" (S23; settled by the reviewer; Paril, no veto, 11 Dec). Layer 5 then runs on that tree, when the project has criteria.
5. **A failure** becomes `finish_task`'s result: which check failed and its output, cut to its first 4,000 and last 4,000 characters, after P2.3's redaction like any tool output (S11; settled by the reviewer; Paril, no veto, 11 Dec). The log keeps P2.3 O3's copy. **The task stays open** and the agent goes on (S1; settled by the reviewer; Paril, no veto, 11 Dec). Each failed gate run counts one retry.
6. **Retries used up:** the escalation knob acts. `ask` stops the run `waiting` with a gate card: "Checks still fail after 2 tries" with Let it try again (one more retry), Mark done anyway (the user's override), and Keep working (the user writes in the composer). `showPlan` first asks the agent for a plan with tool calls refused, then shows the same card under it.
7. **Pass:** the task commits the tree from step 4 (P2.5 C1), `taskFinished` carries the gate results instead of `checks: "noneRan"`, a `gateFinished` record is written (S27), and the divider's gate strip shows each layer that ran.
8. **Layer 6** decides what happens to the commit (section 11).

**Mark done runs no gate** (Q6). Mark done is the user's own "done", and so is Mark done anyway on the gate card. Layer 6 still applies by paths, and the override itself doesn't raise the floor. Mark done while a gate runs cancels the gate and closes as Mark done does (S17; settled by the reviewer; Paril, no veto, 11 Dec).

**Other ends.** Close task (abandoned) and Discard run no gate.

**Stop and restart (S27; settled by the reviewer; Paril, no veto, 11 Dec).** A Stop during the gate kills the running check (P2.3 K1) and leaves the task open, as a Stop during any tool does. A gate cut off by a restart or a Stop counts as no retry and leaves the task open. Repair reads `gateStarted` without `gateFinished` that way. The stored review answer is the commit point before P2.8 W1.

**Auto chats.**

- **Scripts.** In an Auto chat, a gate command whose `runs_file` is not known (A3 S1, S4) raises A3's `unpinnedRun` prompt before it runs, and the file is held while it runs (A3 S2). The gate must not get around the decided scripts stop (S19; settled by the reviewer; Paril, no veto, 11 Dec).
- **Sticky denials.** A gate command whose action key (A3 J4) has a user denial or sticky block in this task asks before running (A3 N9). On deny the layer is recorded "not run" and the floor is `approve` (S20; settled by the reviewer; Paril, no veto, 11 Dec).

**Gate commands run without a prompt in every mode** (Q8; this accepts a risk). They are commands the user wrote into the config, but they run code the agent just wrote. It matches the decided line that a user-written allow rule runs agent-changed code outside Auto (wake-loop "Permissions"). The conditions:

- S19 and S20 apply.
- §8's "agent code runs before review" risk is widened to every mode.
- The Auto notice gains a line that project checks and the install run without the judge, so "publishing and downloads always ask" does not cover them, in the same `AUTO_NOTICE_VERSION` bump as the install line (section 3).
- The onboarding form says so in one line. The form also offers "Let the agent run these checks without asking", off by default, which writes exact allow rules for each command (evidence only in Auto, A1 O7).

**Edits to the gate config while a task is open (S18; settled by the reviewer; Paril, no veto, 11 Dec).** A user edit in the app sets the weakening flag on that task (no reward) and a quiet line on its divider; it doesn't raise the floor. An agent write to the config that the user allowed at the always-ask prompt counts as the task editing gate config: weakening flag, and floor `approve`.

**Gate surface and the test-change guard (N10, Q9).**

- The gate surface is two glob lists in the project config, drafted at onboarding and owned by the user: **test files** (for example `tests/**`, `**/*_test.go`) and **check config** (runner, lint and CI config, for example `jest.config.*`, `.github/workflows/**`).
- Always on the surface: svapna's own gate config, and each gate command's `runs_file` inside the clone, such as `./scripts/test.sh` (S21; settled by the reviewer; Paril, no veto, 11 Dec).
- Globs match as section 6 says (S22).
- **Weakening, flagged:** a task that modifies, deletes or type-changes a test file that existed at its start commit; a task that adds, modifies or deletes any check-config file; a change to the gate config while the task is open (S18). A user edit in the app is flagged for reward only and does not raise the floor; an agent write the user allowed at the always-ask prompt is flagged and raises the floor to `approve`.
- **Adding, not flagged:** a task that only adds new test files. They show in the review's test section, but the floor doesn't move and reward isn't lost.
- A flagged task, unless the only cause is a user edit in the app, gets the review floor `approve` at least, its test and check-config diff shown in its own section, and the record flag that §6 uses to withhold reward.
- An empty gate surface means the guard sees only svapna's own gate config and the gate commands' own files. The onboarding form says so when the user leaves it empty.

## 8. Layer 3: tests

- Commands run one after another in config order, in the clone, through P2.3's runner, with the environment an agent command gets in the chat's current mode (including A3 G1's credential reset in Auto). Exit code 0 passes. A timeout fails, with the reason. Limits are section 6's (S10).
- In Auto chats, S19 and S20 apply before each command.
- The run stops at the first failing command, as the gate stops at the first failing layer (§4).
- The agent gets the failing command's name, exit code and a head and tail of its output (S11). The log gets the larger copy (P2.3 O3).
- Orchestrator children run layers 3 and 4 only, as decided; their retries roll up into the parent's record.

## 9. Layer 4: architectural constraints

- Mechanically the same as layer 3: named commands, run after layer 3 passes, before the commit.
- Its own label matters for the user (the divider shows "Tests passed, constraints failed") and for records.
- Rules written in plain words ("the UI layer never imports the database layer") have no command to run. They go into the layer 5 criteria, where the judge reads them (S5). Writing such a rule is what makes the judge run (Q12).

## 10. Layer 5: the independent completion judge (N12)

**It runs only when the project has criteria** (Q12). The onboarding form offers the one-tick default criterion "the result does what I asked". There is no on/off knob. It is skipped when the task changed nothing (section 7 step 1). When it runs:

- **A separate model call with fresh context,** owned by the task, with its own meter rows, shown as a separate usage line (wake-loop "Usage and quota"; A3 U2 gains a third bucket).
- **Its own role,** `completionJudge`, defaulting to `judgeStrong`'s default model at `medium` thinking, pinned and sent explicitly, outside Auto's judge hash. It has its own pinned level, set apart from Auto's strong judge (A2 Z6; see tension 9) (S15; settled by the reviewer; Paril, no veto, 11 Dec).
- **Inputs** (Q10). One call, no tools, with:
  - the user's messages in this task, typed and pasted spans both, each marked, capped at 4,000 characters each and 12,000 in all, the task's first message always kept and the middle cut first (S15; settled by the reviewer; Paril, no veto, 11 Dec);
  - the task's diff against its start commit, from section 7's one tree, taken after layer 4 (S23), capped at 24,000 Unicode scalar values with at most 6,000 per file, plus a names-and-stats list of every changed file that is always included; binary files and paths matching the secret-file rules go as names only, since the agent's read rules deny them; check-config and test changes in their own section; a cut is told to the judge, and **a cut does not move the floor** (S14; settled by the reviewer; Paril, no veto, 11 Dec);
  - the names and pass results of layers 3 and 4, without their output;
  - the project's criteria.
  
  Never: the agent's reasoning, its messages, its `finish_task` summary, tool output, memory or other tasks.
- **Rendering** follows A2 I5: compact JSON in a fixed delimiter, with `<`, `>` and `&` escaped, so text in the diff can't close the input. The fixed prompt stays byte-identical between calls for caching (A2 S5).
- **Verdict:** one line, `DONE`, `NOT_DONE <reasons>` or `UNSURE`, with one re-ask on a malformed answer, as A2 S4.
- **Judge text (S25; settled by the reviewer; Paril, no veto, 11 Dec).** Reasons are capped at 1,000 characters, returned inside `finish_task`'s result as the judge's words, stamped as model-written (never user-typed, so they can't reach memory by the instruction route), and shown as escaped plain text.
- **Block, then advise** (Q11). The first `NOT_DONE` goes back to the agent like a failed check, with the judge's reasons, and counts one retry. A second `NOT_DONE` in the task, or `UNSURE`, never loops: the task commits, the verdict shows on the review card, and the floor rises to `approve`. "A disputed verdict goes to human review, not a retry loop" (N12). At most 2 verdict calls per task, plus re-asks.
- **It can only raise, never lower.** A `DONE` changes nothing about the floor. So a judge fooled by text planted in the diff can at worst fail to raise the review.
- **When it can't run** (outage, quota, timeout): the layer is recorded as "couldn't run", the task goes on, and the floor rises to `approve`, so no unchecked result is brought back silently.

## 11. Layer 6: human review floor (open question 8)

**Where it sits** (Q7). Between the task's commit and bring-back: layers 3 to 5, then the commit, then layer 6, then bring-back. The commit is the checkpoint, and review decides whether it reaches the user's folder. There is no reject-and-roll-back: "Keep in the private copy" leaves the commit under later tasks, and a fix is a new task.

- At level `auto`, the task is brought back on its own, exactly as P2.8 does today. The divider shows what changed.
- At `approve` or `inspect`, the task is held with a review card (P2.8 B2: later tasks of the chat wait behind it). The card shows the gate strip, the judge's verdict and reasons (S25), the diff with tests and check config in their own section, files "changed by checks" (S23), and the agent's summary marked as its words. Buttons: **Bring back** and **Keep in the private copy**. To ask for changes, the user writes in the composer: that opens a new task, which counts as a correction under §5 rule 4 when it touches the same files.
- auto-mode "Review" shows manifests, lockfiles, CI, hooks and agent-instruction files separately. That section runs off the user's critical paths and gate surface plus P2.8 G7's risky list, not a built-in name table (Q14).
- **Held tasks (S24; settled by the reviewer; Paril, no veto, 11 Dec).** When earlier tasks of the chat are still held, the review card and its floor cover the whole change Bring back will write (P2.8 B4), not the last task alone. An abandoned task's "Bring back now" goes through the same card at its floor. The card's click also counts as P2.8 G7's consent, so there is no second prompt.
- At `inspect`, Bring back is enabled only after the user has opened each flagged section (critical paths, weakened tests, resolved merge conflicts, files a child didn't own). With no flagged section, the diff itself must be opened.
- When a held task waits in an unattended Auto chat, the A4 W notification fires with its fixed text.

**Levels** (Q13): `auto` (brought back on its own), `approve` (one click), `inspect` (click after opening each flagged section).

**The floor, computed in code** (Q14). Highest wins:

| Signal | Floor |
|---|---|
| A changed path matches a critical path | inspect |
| Test-change guard flag (weakening), including an allowed agent write to the gate config; a user edit in the app alone flags for reward only (S18) | approve |
| A P2.8 G7 risky path (hooks, `.vscode/tasks.json`, `.envrc`) | approve (bring-back already holds these) |
| Layer 5 said `NOT_DONE` twice, `UNSURE`, or couldn't run | approve |
| A gate layer recorded "not run" after a user denial (S20) | approve |
| The config is `changedOutside` or `unreadable` (S2) | approve |
| A struggle signal (below) | approve |
| Orchestrator: a child edited files it doesn't own, or a conflict was resolved | approve |
| None of the above | auto |

With held tasks the table is applied to the whole change Bring back will write (S24). Manifests, lockfiles, CI and agent-instruction files raise the floor only through the user's critical paths and gate surface, which onboarding suggests, and P2.8 G7's risky list (Q14).

- **Blast radius** in V2.3 is paths only: what the change touches. "What it depends on" is deferred, which narrows §4 (Q14). No reverse-reference count is recorded or used: a base-name `git grep` count is noisy (`index.ts`, `mod.rs`), and §0 says a metric is added only when justified. V2.5 can ask for it (S16; settled by the reviewer; Paril, no veto, 11 Dec).
- **The agent recommends.** `finish_task` gains an optional `review` argument (`approve` or `inspect`) with a short reason. It can only raise the floor.
- **Struggle signals raise** (Q14): a second failed gate run in the task, a judge `NOT_DONE` or `UNSURE`, or a third Auto block raises `auto` to `approve`. A single failed run does not.
- **Only the user loosens (S7).** The project's "review minimum" knob can only raise the floor for every task. The user loosens by changing their own inputs: removing a critical path, editing the gate surface, or bringing back a held task with one click.

## 12. Records

- The `finished` record's `gate` (P2.5 C3, today `{ ran: false }`) gains every gate run: per layer, each command's name, exit code, duration and timeout, or "not run" with its reason (S20); the files "changed by checks" (S23); the judge's verdict, reasons as model-written text (S25) and model; the retry count; the gate-surface flag (`weakening`, `adding` or `none`); whether test files existed at the start commit; the floor with its reasons, the agent's recommendation, the raises and the final level; and the review answer (`broughtBack`, `kept`, or `auto` for no review) with its time.
- `gateStarted` and `gateFinished` records bracket each gate run, so repair can tell a cut-off run (S27).
- **V2.3 records the facts only.** Whether pre-existing tests existed and ran, and whether the task only added tests, are recorded. The reward rule is decided in the V2.5 deep dive, with N10's suggestion as its starting point (S6; settled by the reviewer; Paril, no veto, 11 Dec).
- **No outcome label is written** while open question 5's taxonomy is open. V2.5 derives labels from the facts in code (S9; settled by the reviewer; Paril, no veto, 11 Dec).
- A task brought back at level `auto` is not an approval. Silence is neutral (§6).

## How this resolves N10, N12 and open questions 7 and 8

- **N10, the gate surface:** section 7 and Q9, with S21 and S22.
- **N10, same-task tests and reward:** V2.3 records the facts; the rule is V2.5's (S6).
- **N12, inputs:** Q10. **Block or advise:** Q11. **Default and off switch:** Q12 (runs only with criteria; no knob).
- **Open question 7, the knob set, defaults and collection:** section 6, Q4 and Q15, with S7 and S8.
- **Open question 8, levels and blast radius:** section 11, Q13 and Q14, with S16 and S24.

## What V2.3 needs from V2.2 (A1 to A4)

- **A3 M4 to M7:** the per-project notice acknowledgement, `autoAvailability`, and the checks a new chat must pass to take Auto (section 3, S26).
- **A3 M1** ("a new chat still starts in ask") is amended by the default-mode knob. **A3 M3 and A4 N2** gain back the clone-time install item and the Q8 line, in one `AUTO_NOTICE_VERSION` bump.
- **A3 D1:** degraded Auto for lasting causes, used for a new chat whose default is Auto (S26).
- **A3 S1, S2, S4:** the known-run predicate, holding, and the starting snapshot, used by S19 and by S4's baseline rule.
- **A3 J4, N9 and R2:** the action key, the rule that no sticky block or denial is skipped, and the per-task state held on the chat slot, used by S20 and by the third-block struggle signal.
- **A3 G1:** the credential reset, applied to gate and install commands in Auto chats.
- **A1 O3, O7 and A3 J2:** the config write is a hard stop in Auto; rules the onboarding form writes are evidence only in Auto, and only once acknowledged. P2.1 R5's always-ask covers the other modes.
- **A4 B2, B4 and Open 2:** "Allow and remember" naming and "(evidence in Auto)" in the new rules list.
- **A4 W:** the waiting notification, reused for a held review in an Auto chat.
- **A2:** the per-role model config and meter roles (`completionJudge` joins them), `CallRequest`'s retry and deadline (A2 C5 to C7), the I5 rendering rules, and the trait-level `FakeProvider` (A2 F2) for tests.
- **A3 U2:** the task usage split gains a completion-judge line.
- **Order:** V2.3's packages that touch modes, prompts or the notice land after A3 and A4 merge. A5 is postponed (Paril, 10 Dec), so `AUTO_RELEASED` stays false and the Auto default works only in dev builds until A5 passes. (The last sentence is superseded: Paril released Auto on 11 Dec, ahead of A5, so `AUTO_RELEASED` is true and the Auto default works in release builds too.)

**Doc and spec amendments this needs:** architecture §1 diagram, §2 and §4 (apply step superseded by P2.8), §5.1 (a passing gate run closes the task), §4 blast radius (paths only, "depends on" deferred), §8 (agent code runs before review in every mode); auto-mode "The mode" (project default; notice items) and "Review" (runs off the user's lists); P2.2 C2 (listed secret-named files are copied); P2.5 C3 (the gate record).

## Risks

- **Agent code runs unprompted in every mode** (Q8). In Ask, an edited test file runs with the user's rights at `finish_task` with no prompt. Before V2.3 that needed an allow rule or a click.
- **In Auto, gate and install commands skip the judge.** A check that fetches or publishes runs without the "always ask" classes. The notice line from Q8 says so.
- **A planted command at onboarding.** A hostile README can steer the suggested check or install command, and an accepted one runs on every task or every new chat. The only guards are verbatim display, per-item ticks and S12's schema.
- **The hostile repo at clone time** becomes real once a user sets an install command (§8). The notice and the settings line say so.
- **The gate runs in a tree the agent controls.** That includes ignored files no diff shows: a rewritten `node_modules/.bin/eslint` passes the gate, and neither the guard nor the review sees it. A weakened `scripts.test` in a manifest is caught only if the user's lists hold that manifest. No fix is proposed; this is the guard's limit.
- **The completion judge is unmeasured.** A5 is postponed and there is no eval set for this judge at all. A wrong `NOT_DONE` costs a whole agent retry loop, and a wrong `UNSURE` costs a review click. Q12 limits it to projects with criteria.
- **Judge reasons flow back to the agent.** Text in the diff can shape them. No new source reaches the agent, but the text arrives with the harness's voice (S25 limits it).
- **Copied `.env`.** Real secrets sit in the clone, where agent-written tests can read and print them. Redaction is the only guard on the output (S28's form line says so).
- **An incomplete gate surface** lets a weakened test pass unflagged. An empty surface leaves only svapna's gate config and the gate commands' own files guarded. With no built-in name table (Q14), a manifest or CI file the user didn't list raises no floor.
- **Model calls.**
  - Per project: at most 8 calls once, zero if skipped.
  - Per changed task: 0 for layers 3 and 4; on projects with criteria, 1 judge call, at most 2 plus re-asks, of roughly 8K to 12K input tokens on the strong model with thinking; 1 for `showPlan`.
  - The real spend is each failed gate run, which costs one more agent loop: up to 2 by default, plus one per "Let it try again".
  - The config summary rides on every agent call, capped at 2,000 tokens and typically a few hundred.
- **Time.** A long suite holds the chat busy at every task end, and a first message waits up to 10 minutes on an install.
- **Review fatigue.** Every task that edits an existing test is held at `approve` and earns no reward (§4, §6, decided). The struggle signal needs a second failed run, so one retry alone holds nothing. Empty gates alone never raise the floor.
- **Outside edits of the config file** could swap a check command. S2 holds them until acknowledged, runs nothing from the file meanwhile, and raises every floor.
- **Orchestrator.** Every statement about children is forward-looking; the orchestrator is not built. The child install question stays open (open question 3).

## What is explicitly not built

- Working in place, the separate test writer, and a plan-before-edit step (Q15). Plan-before-edit waits for Plan mode (#133, v3); only escalation's `showPlan` exists. Their knobs are not stored or shown.
- A completion-judge on/off knob (Q12).
- A config file inside the user's repo (`.svapna/` or similar). svapna writes nothing into the repo (first-slice "Project identity").
- Per-ecosystem detection tables in code, including a built-in manifest, lockfile and CI name table (Q14). The draft comes from the model reading the repo, and the user edits it.
- A rule language or a model call in layer 4 (S5).
- A reverse-reference count, recorded or used (S16).
- A loosening knob (S7).
- Adding or editing allow rules in the rules list (Q5).
- Typed per-task overrides in the composer; overrides are card answers only (S8).
- Outcome labels, rewards, the provisional window and scoring (V2.5; S6, S9).
- A memory-seed store, a pending list, or a free-text preferences box (V2.4, V2.5; Q3).
- A gate on Mark done, Close task or Discard (Q6).
- A sandbox for gate or install commands (parked, os-sandbox.md).
- Any statement on whether orchestrator children install (left to the orchestrator build).

## Settled by the reviewer; Paril, no veto, 11 Dec: where each sits

| Item | What | Section |
|---|---|---|
| S1 | A failed gate run leaves the task open | Tensions, 7 |
| S2 | TOML config with hash; held, runs nothing, floor `approve`, new chats in Ask while changed outside | 1, 3, 5, 7, 11 |
| S3 | Settings page from the sidebar group, no rename | 1 |
| S4 | Install option (a); baseline stays pre-install for scripts; children left open | 5 |
| S5 | Layer 4 is commands only | 6, 9 |
| S6 | Record facts; reward rule in V2.5 | 12 |
| S7 | No loosening knob; raise-only minimum | 6, 11 |
| S8 | Overrides only through card answers | 6 |
| S9 | No outcome labels | 12 |
| S10 | Check time limit 10 minutes default, 60 most | 6, 8 |
| S11 | Failure output head and tail 4,000 each, after redaction | 7, 8 |
| S12 | Onboarding run caps, tools and proposal schema | 2 |
| S13 | Model never proposes criteria; user box 1,000 characters | 2, 6 |
| S14 | Judge diff caps; a cut doesn't move the floor | Tensions, 10 |
| S15 | `completionJudge` role, `medium`, input caps | 10 |
| S16 | No reverse-reference count | 11 |
| S17 | Context slot order and label; Mark done cancels a gate; install limits and Stop; shell named | 1, 2, 5, 7 |
| S18 | User edit flags for reward only; allowed agent write flags and raises | 7, 11 |
| S19 | Unknown gate script raises `unpinnedRun` in Auto | 7, 8 |
| S20 | Sticky denials ask; deny records "not run" | 7, 8, 11 |
| S21 | Gate commands' `runs_file` always on the surface | 7 |
| S22 | Case-insensitive glob matching | 6, 7 |
| S23 | One tree, after layer 4 and before layer 5, for judge, guard, floor and commit | 7, 10, 11 |
| S24 | Held tasks: one card over the whole change | 11 |
| S25 | Judge reasons capped, model-written, escaped | 10 |
| S26 | Auto default only when A3 M7 passes; D1 for lasting causes | 3 |
| S27 | `gateStarted`, `gateFinished`; cut-off gate is no retry | 7, 12 |
| S28 | Copy caps 200 MB, 20,000 files; `.env` line on the form | 2, 5 |

## Decisions (Paril, 11 Dec)

Paril took the Fable reviewer's recommendation on every call, at 02:28 UTC on 11 Dec, and vetoed none of S1 to S28.

- **Q1. What onboarding is:** (b) a capped read-only run that drafts one proposal, then a form, with S12 and S13: at most 8 calls, once per project, only after the user presses Set up.
- **Q2. When it runs:** (b) a skippable card, offered once.
- **Q3. Stated preferences:** (c) no box in V2.3. It arrives with the pending list.
- **Q4. Knob set and defaults:** as listed. Default mode (Ask, Accept edits, Auto; default Ask; Auto only when available and the notice is acknowledged), gate retries 0 to 10 (default 2), escalation `ask` or `showPlan` (default `ask`), review minimum (raise-only, default `auto`). No judge on/off knob, since Q12 is (b).
- **Q5. Rules list:** (b') read, remove, and add deny or ask rules only; allow rules still come only from prompts.
- **Q6. Mark done and the gate:** (c) Mark done runs no gate. Layer 6 still applies by paths.
- **Q7. Where layer 6 sits:** (a) layers 3 to 5, then the commit, then layer 6, then bring-back. Level `auto` is today's P2.8.
- **Q8. Gate commands run without a prompt:** (a) no prompt in any mode, with the reviewer's conditions: S19 and S20 apply; §8's "agent code runs before review" is widened to every mode; the Auto notice gains the line that project checks and the install run without the judge, in the same `AUTO_NOTICE_VERSION` bump as the install line. This accepts a risk.
- **Q9. Gate surface:** (a) two user-owned glob lists; weakening is flagged, adding tests is not; with S21 and S22.
- **Q10. Completion judge inputs:** (a) one call, no tools: the task's user messages (pasted spans marked), the capped diff, layer 3 and 4 names and pass results, the criteria; with S14 and S15.
- **Q11. Block or advise:** (a) the first `NOT_DONE` goes back to the agent and counts a retry; a second, or `UNSURE`, goes to review at `approve`.
- **Q12. Judge default:** (b) the judge runs only when the project has criteria; the onboarding form offers a one-tick default criterion "the result does what I asked".
- **Q13. Review levels:** (a) `auto`, `approve`, `inspect`.
- **Q14. Floor rules:** blast radius by paths only, with "depends on" deferred; (a) no built-in manifest, lockfile, CI or agent-instruction table, so these count only through the user's lists and P2.8 G7's risky list; (b) the struggle signal is a second failed gate run, a judge `NOT_DONE` or `UNSURE`, or a third Auto block.
- **Q15. Scope:** yes. V2.3 builds none of working in place, the separate test writer, or plan-before-edit beyond `showPlan`. Their knobs are not stored and not shown.
