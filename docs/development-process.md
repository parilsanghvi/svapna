# svapna: Development Process

How Paril and Claude **build** svapna. These are rules for our workflow, not features of the harness. The harness must never force users into this process. Product decisions live in [architecture.md](architecture.md).

This document is expected to keep evolving. Change it through PRs, so git history shows how the process grew.

## Roles

- **Paril is the architect.** He researches and dictates the blueprint and boundaries.
- **Claude implements.** Claude does not make architectural, structural or system design decisions. When a design choice comes up, Claude stops and asks Paril, offering options with trade-offs where that helps.

## Flow

1. **High-level architecture first.** Agree the overall flow before building anything. That's done: see [architecture.md](architecture.md).
2. **Deep dive per component while implementing it.** Each component gets its own design session with Paril before or during implementation.

## Testing

- Tests are written by a **separate agent that knows the business use case**, never by the agent that wrote the code.
- The test agent **first writes all test cases without seeing the code**. Only then does it read the code and write the automation tests.
- The business use case or spec for a task is part of this process, written before the coding starts.
  - The planning agent drafts it, never the coding agent. After Neon, the thread's Fable reviewer checks the specs where a mistake becomes a security hole or a persisted contract (in the first slice: protocol and pipe security, on-disk storage, the permission engine and shell parser, the permission flow); an Opus reviewer at maximum effort checks the rest. The Fable reviewer sees only plans and questions that would otherwise reach Paril, never code or routine output.
  - Only the test agent fixes a wrong test. A dispute between a test and the code is settled against the spec, with the Fable reviewer as tiebreak.
- **A test agent writes to the main thread only for three things (Paril, 27 Dec 2026):** a fault it found in the product, a blocker or a question only the main thread can answer, and the end of its work. It sends faults found in one run together. Progress goes into its notes file, which the main thread reads when it needs the state.
- **Tests run once, on GitHub (Paril, 10 Dec 2026).** While building, a thread runs only the test targets it wrote or changed (`cargo test -p <crate> --test <target>`), never the whole suite, and a thread that changes a CI script runs that script's harness cases. The pre-push hook runs only fast checks (formatting, clippy, the lint and static checks). Pull request CI tests only what changed: the daemon's and agent's integration tests, including the security, permission, Auto, pipe and data-loss ones, run on a pull request only when it edits those tests or changes the crate's dependencies, and otherwise in the daily run (Paril, 24 Dec 2026). The full suite runs daily, or from the "Run workflow" button, and the performance and timing tests run only there (Paril, 22 Dec 2026). CI splits the tests across 4 GitHub machines; [ci.md](ci.md) has the details.
- **New tests pass locally before any push (Paril, 10 Dec 2026).** Run every test target the change adds or touches, whole (not filtered, so its tests run in parallel as on CI), through `scripts/ci-like.ps1`: it pins the run to 4 CPUs, 4 test threads and 4 build jobs like GitHub's Windows runner, with an empty global git config so there is no git identity. Lab folders stay on the E: Dev Drive. It can't make a folder truly case-sensitive, so a test that needs that checks the folder first and skips with a reason, and a GOLD file is never recorded in such a folder. Example: `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/ci-like.ps1 cargo test -p svapna-agent --test p2_2`.
- **After a failure, rerun only the failed tests (Paril, 27 Dec 2026).** While fixing, run the failed tests by name: `cargo test -p <crate> --test <target> -- --exact <name> <name>`, or `vitest run <file> -t <name>` in the app. When they pass, run each touched target whole, once, through `scripts/ci-like.ps1`, right before the push. Run it whole again only if the code or the tests changed after that run, or when a failure can't be tied to named tests (a crash, a hang, a test that fails only beside others).
- **UI worst cases (Paril, 23 Dec 2026).** Every UI spec names its worst cases (the longest text, the most items, the smallest window of 720x480, double-size text) and the controls that must stay visible in them. The test agent checks them in a real browser before the pull request opens, and a failure blocks it.
- Timing tests must hold on a busy shared CI runner: take the best of several timed runs, keep absolute bounds generous, and never fail on a ratio of two single samples (Paril, 9 Dec 2026, after a policy timing test failed PR 126 on a ratio of 18.1 against 15).
- svapna's own core (especially the dream pipeline) is also tested with a **golden set**: recorded or synthetic chats, each with the learnings it should produce.

## Branches (Paril, 26 Dec 2026)

- **Branch from `prelive` and open every pull request against it.** It is the default branch. Pull requests merge there on their normal checks.
- **Only CI moves `main`.** When a daily or manual full run on `prelive` passes, CI moves `main` to the commit it tested. Paril's own install of svapna is built from `main`, so it only gets tested code. Never push to `main` or open a pull request against it.

## A red full run (Paril, 24 and 26 Dec 2026)

- Merging into `prelive` goes on, Rust included. `main` waits.
- The coordinator checks the scheduled runs every day. When one is red, it posts the run to Paril with the failed tests and the pull requests merged since the last green run.
- The thread that merged the likely cause fixes it first. Its pull request names the failed tests, which passed on it locally (or says they passed locally before the fix too), and merges on the normal checks. Then it starts a full run by hand on `prelive`.
- If there is no fix the same day, the cause is reverted.
- After 2 red full nights in a row the coordinator asks Paril whether to pause other merges, and names one thread to find the cause if none is clear. Nothing pauses by itself.

## New screens (trial on the Memory page, Paril, 23 Dec 2026)

Nothing here waits for Paril. Agents filter and review; he gets what happened and a veto. Pull requests still need his approval, and what the Fable gate sends to him still goes to him.

1. **Before code.** The spec of a new screen gets a picture made with the app's own styles, in its normal and worst cases, and five lines on its job: way in, way out, clicks for the main job, unsaved input, worst case. An agent that made neither reviews both against the spec and the [look rules](ui-rules.md). The coding starts once they pass.
2. **Before the pull requests open.** An agent that didn't write the code compares the real screens with the picture, once per stack of pull requests. A mismatch is fixed. The reviewer and the coder settle a disagreement between them; if they can't, it goes to the thread's Fable reviewer as a question with both pictures.
3. **After a report.** The fix for a UI problem Paril reports also adds the look rule, worst case or check that should have caught it.

**What Paril gets,** once step 1 passes and again after step 2: the picture, what the review changed, and what was settled and why. The first comes before the code, while a veto is cheap.

**Where.** One Claude Doc per new screen holds the picture, the real screenshots beside it and both reports, and the pull request links to it. A small fix links to its before and after pictures instead. One screenshot may show several changes: each gets a border of the same colour and a number that matches the list of changes.

## The end-of-task look (Paril, 24 Dec 2026)

Three times svapna said a task was finished and Paril saw nothing. So a change to what a user sees at the end of a task counts as done only when an agent that didn't write it has said what it sees in the real app.

- **When:** a pull request that changes the chat's screens, how a task ends, Bring back, or the instructions sent to the model.
- **How:** `scripts/tests/end-look.ps1` runs fourteen endings in the real app with a scripted model, checks what must be in view, and takes a picture of each, some with a fault planted. The agent gets only the pictures and three questions with fixed answers. The script compares its answers with what really happened. A fault it doesn't notice means the look doesn't count.
- **Before the pull request opens,** once. Its text says which commit was looked at, and the result.
- The spec is [end-look.md](specs/end-look.md).

## What a feature costs (trial, Paril, 28 Dec 2026)

For the next five features with an approved plan, one row each goes into [What a feature costs](https://claude.ai/artifact/4iz7xJNbMoUPB8nQYasdiW): tokens at list price, test hours on the PC and on GitHub, and the faults found. After the fifth, Paril decides whether to keep it.

- **Each reviewer and test agent ends its final report with one line:** `Faults found in svapna: N`. It counts faults in the product or its screens, not wrong tests and not remarks on a plan or a picture. Put this in its brief.
- **The coordinator asks for the row** once the feature has merged; a thread on the PC adds it, since the logs are there. Small fixes get none.

## Fable reviewer gate

- Every thread runs its own **Fable reviewer**, which also reviews that thread's implementation plan.
- Before a question goes to Paril, the thread gives the reviewer the full context and asks it. The reviewer resolves what it can; only what it says genuinely needs Paril reaches him.
  - **The reviewer may settle by itself:** engineering defaults inside a design Paril decided, choices where one side only adds a stop or removes access, and contradictions between docs, which it resolves by Paril's latest decision.
  - **Always for Paril:** anything that changes a line he decided, adds a component, store, knob or user-visible behaviour, accepts a risk, or changes scope or order.
  - **Veto list:** every item the reviewer settles is listed for Paril, so he can veto it.
- A question that does reach Paril stands on its own: which part of svapna, why it came up, the options, and the reviewer's recommendation.
- **Neon reads first (Paril, 31 Dec 2026).** Every plan, every spec and every test method for a paid run goes to Neon first, sent by the coordinator in batches. Fable then reads it once, with Neon's findings beside it. The same goes for a later change to what it decides or tests. Its first lines say who read which version, for example `Read by: Neon 29 Dec v2, Fable 29 Dec v2`. Without a Neon entry it doesn't go to Paril and no paid run starts. If Neon can't be used, Paril hears it at once.
- Fable is expensive, so it reviews plans and specs and answers would-be-Paril questions only, never code or output. Each thread reuses one Fable session rather than starting new ones.

## Where work runs

- Build work runs **locally on Paril's PC** (the checkout at `C:\Claude\svapna`), not in cloud sessions, unless Paril asks for cloud.
- **Code that runs elevated on Paril's PC** (anything behind a UAC prompt) is reviewed line by line by an Opus reviewer at maximum effort before the prompt appears, and the thread's Fable reviewer reviews the plan for it. Every prompt is announced in the thread first, saying what it runs and why.

## Validation before commit

- Treat every AI output as untrusted. Code must pass validation against the agreed constraints before it is committed.
- That validation is **real checks in the repo**: pre-commit hooks locally and CI on every PR. The checks are set in the [first build slice](deep-dives/first-slice.md#checks): formatting and lint before each commit, clippy and the static checks before each push on what the branch changed since prelive, and tests, type, licence and generated-types checks in Windows CI.

## Code comments

- No multi-line comments, including multi-line doc comments. Code is the source of truth: at most a single-line comment, and only when the code can't say it.
