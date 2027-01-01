# Spec B3: the open test cases of Auto mode (161)

Read by: Neon 31 Dec 2026 v1 (8 findings, worked in), Fable 31 Dec v2 (approved with changes, worked in); this is v3. Base: prelive. Batch 3 of the v3 plan. One or two pull requests, tests and test-only code; nothing a user sees or runs changes. The cases themselves are in [a3-auto-flow-tests.md](a3-auto-flow-tests.md) and stay as they are; this file says how each gets automated, and in which order. The test agent writes it.

## What the code allows today

The daemon's judge and its end-of-task judge call Google through the same provider as the agent, and a test daemon gets a fake transport for that provider (`TestParts::transport`). So the real judge can already run in a test when no fake judge is given (`AutoSetup::judge` left out); the note "needs a seam" in the case document looks out of date. The crash stand-in runs a scripted daemon in its own process and can be killed.

## Groups

- **G1 Real judge (T-A3-76, 77, 79, 86 first bullet).** The fake transport answers by path and model: agent calls, light decisions, strong decisions. Each role gets a model name of its own in the test's config, and the transport checks the role's form of request, so a call to the wrong judge fails. The test daemon has no real key, and its transport is the only way out: a call it doesn't know fails the test. No product code. If a case turns out to need a seam, the test agent stops and says which.
- **G2 Kills (T-A3-66 [P], 80, 81, 82 [P]).** In the crash stand-in, with a real process ended from outside:
  - `afterAsked`: the daemon waits for an answer there, so it is ended once the record is on the disk; no seam.
  - `afterAnswered`, `afterAutoVerdict`: the stand-in stops right after that record is on the disk, with the store's file hook (issue 340), says so on its output, and is ended then.
  - `inJudgeCall`: the fake transport says that the judge's call has arrived, hangs, and the process is ended then.
  - The stand-in runs in a job that ends all its children with it, and files are read with full sharing.
- **G3 Races (T-A3-56, 63, 68 `link` rows; 57's hash capture and gated rewrite; 15's run-path rows).** They need a hook between checking a script and holding it. The hooks sit beside the ones in `crates/agent/src/seams.rs`, exist only under `test-support`, and each is one line at the point it names. A hook that waits gives up after 10 seconds and fails the test, so nothing hangs and no race test passes without its race.
- **G4 Shell found late (PR 162's review):** the test gives the daemon a shell search that ends when the test says so, and sees `powershellOnly` refreshed in a chat already shown.
- **G5 The rest:** latest-only queue parts of T-A3-06 and 17; T-A3-56's copy rows and the 64 MiB row; 60's tamper tries; 65's cuts, 66's one copy per blob, 69's `GIT_CONFIG_COUNT`, 87's probe. 69's `mcpNoEvidence` row waits for V2.6.

## Rules

- **S1** Every seam is behind `test-support` and absent from the release build; the check that proves this for the existing ones covers the new ones, G4's shell search included, and `test-support` is never on by default.
- **S2** A planted mistake shows that the test turns red, because this is permission code: one per group G1 to G4, and one each for 60 (tampering), 69 (`GIT_CONFIG_COUNT`) and 56 (the 64 MiB row). The pull request lists each red run, and a search shows that no planted line is left.
- **S3** No test waits for a fixed time where it can wait for a record. A kill test has generous limits (30 seconds) and the kill tests run one after another inside the `a3` target, not in a binary of their own.
- **S4** The new tests add at most 60 seconds to the `a3` target on GitHub's machine. Only heavy bulk cases (the 64 MiB row) may go to the daily run; everything that guards a permission stays with every pull request. If the 60 seconds don't hold, the time goes to the coordinator, not the test.
- **S5** A product fault found here is reported at once and fixed in a pull request of its own, with its test; what changes for a user goes to Paril.
- **S6** Each automated case leaves the "Not automated" list; the `[R]` parts and T-A3-04 are marked there as done by hand for good. Issue 161 closes when all groups are merged; V2.6's thread gets its row before that.

## Order

G1, G2, G3, G5, G4. If the build turn is short, G1 and G2 go in first, as a pull request of their own: they guard what happens after a crash and what a judged task costs.
