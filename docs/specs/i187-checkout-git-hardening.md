# Spec I187: hardening the daemon's git calls in a user's checkout

**Status:** planner draft, 18 Dec 2026; Fable-reviewed 18 Dec (`fable-i187.md`), every settled fix applied, items 1 to 3 settled (see [Settled by the reviewer](#settled-by-the-reviewer)). Paril approved the fix on 18 Dec. This spec and its tests are not pushed ahead of the code: spec, tests and fix land in one PR, and until then the file stays in the scratch clone. Base: main 177eb32. Line numbers below are at that commit.

**Issue:** [#187](https://github.com/parilsanghvi/svapna/issues/187). **Builds on:** P1.2 (P1a, S24, S27, S28), P2.2 (G1, G2, G8, N1, X2, Y6, Y8, Y12, W3), O6 (bring-back: `workspace/bring.rs`, `apply.rs`, `place.rs`). **Related design:** the V2.4 plan's P-S2, P-S12 and P-K3, and the M1 spec's G8 (branch `claude/project-thread-axxeo8-v24dd`, `docs/specs/m1-memory-repo.md`). **Evidence:** M0-K K2 case (4) (`E:\svapna-scratch\v24-k\REPORT.md`, "Call forms that leave a marker"), plus a planner check on the same fixtures (git 2.45.2.windows.1, E:), recorded under [Evidence](#evidence).

## What this delivers

The daemon runs git in the user's own checkout with the checkout's config, so the user's `safe.directory`, ignore and attribute settings apply (P2.2 G2, P1.2 S28). svapna doesn't own that config. After this fix, no daemon git call in a checkout can start a program named by that config, whatever it holds: no transport, filter, textconv, pager, fsmonitor, hook or alternate-refs command. Every such call carries one shared guard set, defined once in `svapna-store`. Results for an ordinary repo don't change.

This fix doesn't detect or refuse a hostile config. A promisor remote is a normal partial clone. svapna neutralises such config, the same way M1 G8 does (A1).

## Inventory (V)

**V1 Every git process the daemon starts** is found by grepping `crates/` for `Command::new`. There are three:
- `crates/store/src/git.rs:126`, the P1.2 project probe's runner;
- `crates/agent/src/workspace/git.rs:240`, the P2.2 harness runner;
- `crates/agent/src/shell/find.rs:220`, which runs `git --exec-path` with no repo (J5), so it isn't a checkout call.

`crates/protocol/build_id.rs:77` is a build script, not the daemon.

**V2 The calls that run in a checkout.** Each is one source call site. "Today" lists the guards it already has, on top of the runner's base: an absolute path, fixed arguments, no shell, inherited `GIT_*` cleared, `GIT_TERMINAL_PROMPT=0`, `GIT_OPTIONAL_LOCKS=0`, `LC_ALL=C`, stdin closed, `--no-pager`, and the tree killed at its timeout.

Store probe runner (`Git::run`, `crates/store/src/git.rs:125`). Base: `-c core.fsmonitor=false`, `-C <folder>`, the user's system and global config. It's called from `crates/store/src/project.rs:377`.

| # | Site | Call | Purpose | Today | K2 |
|---|---|---|---|---|---|
| S1 | git.rs:230 | `rev-parse --is-bare-repository --is-inside-work-tree --is-shallow-repository --path-format=absolute --git-dir --git-common-dir` | repo shape (S26) | base only | none |
| S2 | git.rs:256 | `rev-parse --show-toplevel` | key path | base only | none |
| S3 | git.rs:263 | `worktree list --porcelain` | main worktree (S26) | base only | none |
| S4 | git.rs:287 | `rev-list --ignore-missing --max-parents=0 HEAD --branches` | root commits (S24) | base only | **marker**: starts a transport program (no `GIT_NO_LAZY_FETCH`) |

Agent runner (`Git::command`, `crates/agent/src/workspace/git.rs:239`). Base for `At::Checkout`: G1's `OVERRIDES` (`core.fsmonitor=false`, `gc.auto=0`, `maintenance.auto=false`, `core.symlinks=false`, `core.logAllRefUpdates=false`, `core.commitGraph=false`), `GIT_NO_REPLACE_OBJECTS=1`, `GIT_NO_LAZY_FETCH=1` (Y8), `-c core.excludesFile=<global excludes>` when the daemon has one (P1.4 H22), and `-C <top>` with the user's config. `At::CheckoutNeutral` adds no system or global config, the no-hooks folder and `NUL` attribute and exclude files (Y6). `At::CheckoutRepo` is the checkout's `.git` with a staging work tree svapna owns (P2.8 W1).

| # | Site | At | Call | Purpose | K2 / planner check |
|---|---|---|---|---|---|
| W1 | checks.rs:429 | Checkout | `rev-parse --is-bare-repository --is-inside-git-dir --is-inside-work-tree --path-format=absolute --git-dir --git-common-dir` | N1 probe | none |
| W2 | checks.rs:459 | Checkout | `rev-parse --show-toplevel` | top folder | none |
| W3 | checks.rs:467 | CheckoutNeutral | `rev-parse --git-dir` | trust without `safe.directory` (Y6) | none |
| W4 | checks.rs:87 | Checkout | `config -z [--path] --get-regexp <pattern>`: one site, three reads (`CHECKOUT_CONFIG`, `PATH_CONFIG`, `IDENTITY`) | Y8, N1 filters, K3 identity, line endings, O6 hooks path | none |
| W5 | checks.rs:110 | Checkout | `config --path --get <key>` | fallback when W4's path read failed (Z2.3) | none |
| W6 | checks.rs:494 | Checkout | `ls-files -u -z` | `midOperation` | none |
| W7 | checks.rs:504 | Checkout | `rev-parse --show-object-format -q --verify HEAD^{commit}` | base commit, object format | none |
| W8 | checks.rs:524 | Checkout | `symbolic-ref -q --short HEAD` | source branch | none |
| W9 | checks.rs:533 | Checkout | `ls-tree -r -z --full-tree <base>` | `submodules`, attribute files | none |
| W10 | checks.rs:273 | Checkout | `cat-file -p <base>:<attributes path>` | N1 `filters` | none |
| W11 | checks.rs:284 | Checkout | `ls-files -z --others --exclude-standard` | untracked attribute files | none |
| W12 | prepare.rs:405 | Checkout | `ls-files -z --stage` | staged gitlinks (C2, C5) | none |
| W13 | prepare.rs:720 | Checkout | `status --porcelain=v2 -z --untracked-files=all --ignore-submodules=all --no-renames` | copy-in (C1) | **marker**: runs a configured `filter.<x>.clean` or `.process` |
| W14 | prepare.rs:733 | Checkout | `rev-parse -q --verify HEAD^{commit}` | HEAD unmoved | none |
| W15 | prepare.rs:1197 | Checkout | `init --quiet` | N3, on a folder that isn't a repo, after the user said yes | not run (no repo config applies) |
| W16 | prepare.rs:215 | Clone | `fetch --quiet --no-tags --no-write-fetch-head --no-recurse-submodules --no-auto-gc -- <top> +HEAD:<branch>` | the clone's read side (W3): upload-pack runs on the checkout with its config | none |
| W17 | apply.rs:536 | Checkout, or CheckoutRepo from place.rs | `hash-object --path=<rel> -- <file>` | blob id as git would store it (G2, Q5) | **marker**: runs a configured filter |
| W18 | apply.rs:604 | Checkout | `symbolic-ref -q --short HEAD` | bring-back branch (G6), from bring.rs:486 and :614 | none |
| W19 | delete.rs:109 | Checkout | `rev-parse --git-dir` | X2 reachability | none |
| W20 | delete.rs:118 | Checkout | `cat-file -e <base>^{commit}` | X2 base present | none |
| W21 | delete.rs:131 | Checkout | `rev-list --count --branches --remotes [--not <base>]` | X2 scan size | none |
| W22 | delete.rs:155 | Checkout | `log --no-show-signature --diff-merges=off --format=commit %H` + `PATCH_DIFF` (`--no-ext-diff --no-textconv`, …) `--branches --remotes [--not <base>]`, with `-c core.quotePath=true -c diff.suppressBlankEmpty=false -c core.attributesFile=NUL` | X2 patch ids | none |
| W23 | place.rs:269 | CheckoutRepo | `apply --whitespace=nowarn -- <patch>` | O6 staging | **marker**: runs a configured filter |
| W24 | place.rs:346 | CheckoutRepo | `hash-object --stdin-paths` | O6 staged ids (Z2.7) | **marker** (same path as W17) |

**Count: 28 call sites:** 4 in the store probe and 24 in the agent runner, W16's fetch included. `patch-id` (delete.rs:171, commit.rs:870) and `--version` (checks.rs:209) run `At::Nowhere` and read no repo. Every other agent call is `At::Clone`, in a repo svapna owns (G3 to G5).

**V3 What K2 and the planner check show.** Only S4 lets a transport start today: P2.2's runner already sets `GIT_NO_LAZY_FETCH`. Four forms run a filter driver: W13, W17, W23 and W24. That plant is outside the issue's list, and N1's `filters` check is what gates it today (see H6). No form starts a pager, because stdout is a pipe. No form runs a textconv, fsmonitor, hook, alternate-refs or submodule program today. With the guard set below, no form leaves any marker.

## The guard set (G)

**Environment**, added to the runner's base:
- `GIT_NO_LAZY_FETCH=1`: a missing object is an error, never a fetch. This is the layer that stops a promisor remote's transport.
- `GIT_NO_REPLACE_OBJECTS=1`: `refs/replace/` doesn't steer what a read returns.
- `GIT_ALLOW_PROTOCOL=none`: when set, git uses this list in place of every `protocol.*` setting, so it also covers schemes nobody named (remote helpers).

**Arguments:** `--no-pager`, then these `-c` overrides:
- `core.fsmonitor=false`;
- `core.pager=cat`;
- `core.hooksPath=NUL` (M0-K K2.3: git accepts it, and no hook runs);
- `submodule.recurse=false`;
- `core.alternateRefsCommand=` (empty). An empty value may make git fail rather than fall back if a call ever advertises alternate refs. No checkout call does. A call that needs to goes to review first;
- `diff.submodule=short`, git's default, so a diff never starts a child `git diff` inside a submodule with that submodule's config; output on an ordinary repo doesn't change;
- `protocol.allow=never`;
- per scheme: `protocol.ext.allow=never`, `protocol.file.allow=never`, `protocol.ssh.allow=never`, `protocol.git.allow=never`, `protocol.http.allow=never`, `protocol.https.allow=never`. A repo's specific `protocol.<name>.allow=always` beats `protocol.allow=never` (K2.7), hence one line per scheme.

**Filter drivers,** only on calls that read working-tree file contents through attributes (W13, W17, W23, W24): for every driver the checkout's config defines, `filter.<name>.clean`, `.smudge` and `.process` are set to empty, and `.required` to `false`. The planner check confirmed that empty values stop clean and process drivers on `status`, `hash-object` and `apply`, and that `required=true` then causes no failure.

**Call flags,** where a call takes them:
- diff output: `--no-ext-diff --no-textconv` (W22 has both);
- `log`: `--no-show-signature`, so no signature program runs;
- `status`: `--ignore-submodules=all`;
- `apply`: never `--3way`, so no merge driver runs;
- `git grep` (no checkout call today; M2's): `--no-recurse-submodules --no-textconv` (P-S2).

**How each named program is neutralised:**
- transports, `core.sshCommand`, `remote.<name>.uploadpack` and remote helpers: three independent layers, namely no lazy fetch, `GIT_ALLOW_PROTOCOL=none` and the per-scheme overrides. No call fetches.
- filter: H6's blanks.
- textconv and diff commands: the call flags.
- pager: `--no-pager`, `core.pager=cat` and a piped stdout.
- fsmonitor: the override.
- hooks: `core.hooksPath=NUL`. No checkout call runs a hook anyway.
- alternate-refs command: the empty override. No call advertises alternate refs.
- `include.path`: anything it delivers loses to the command-line values.

There's no clean override that disables `core.sshCommand` itself (an empty value falls back to `ssh`), so svapna relies on no transport being reachable.

**What stays the user's.** No guard names `safe.directory`, `core.excludesFile`, `core.attributesFile`, `.git/info/exclude`, `.gitignore`, `user.*`, `core.autocrlf`, `core.eol`, `core.quotePath` or `status.*`. Status, ignore and identity reads therefore give the same results (P2.2 G2), and every override is safe on them. `git config` reads (W4, W5) carry no `-c` guard at all, so they return the user's value for every key (H5).

## Rules (H)

- **H1 Scope.** Every git process the daemon starts whose repository is a user's checkout carries the guard set:
  - every call of the store probe (S1 to S4);
  - every agent-runner call `At::Checkout`, `At::CheckoutNeutral` or `At::CheckoutRepo` (W1 to W15, W17 to W24).

  `At::Clone` and `At::Nowhere` are unchanged. A future call in a checkout gets the set by going through one of these two runners. No third runner is added.
- **H2 Environment.** `GIT_NO_LAZY_FETCH=1`, `GIT_NO_REPLACE_OBJECTS=1` and `GIT_ALLOW_PROTOCOL=none`, on top of G1's base. They're set after inherited `GIT_*` is cleared and before any call-specific variable. No call-specific variable may name one of them.
- **H3 Overrides.** `--no-pager` and G's `-c` list. They're placed after `OVERRIDES`, after `core.excludesFile` and after the call's own `-c` pairs, so a later value can't undo a guard. No call-specific `-c` (a value from `Call`) may name a guard key; I187-A7 checks this. A mode's own base may: `CheckoutNeutral` sets `core.hooksPath` to the no-hooks folder (Y6), and the guard's value after it wins. Every `filter.` key is a guard key: no call-specific value may name one.
- **H4 Discovery stays.** The probe and `At::Checkout` keep `-C <folder>` discovery, never `--git-dir`. git's ownership check and the user's `safe.directory` still decide `gitRefused` (P1.2 S28) and `safeDirectoryOnly` (P2.2 Y6). With an explicit `--git-dir`, git skips that check (M0-K K2.6).
- **H5 Config reads see the user's values.** A checkout `git config` read (W4, W5) carries H2's variables and `--no-pager`, and none of H3's `-c` overrides. It then returns the user's values for every key: for example O6's `hooks_prefix` (apply.rs:250) reads the user's `core.hooksPath` through it, and a command-line value would come back as the last value and hide theirs. A config read starts no program. Today's `OVERRIDES` already ride on config reads; that is existing behaviour and stays out of this fix.
- **H6 Filter blanks.** W13, W17, W23 and W24 also carry G's filter blanks:
  - **The names** are the `filter.<name>.(clean|smudge|process)` keys in the config the operation already read: `CheckoutInfo.config`, read by W4 in `check_folder`, which prepare (prepare.rs:1082) and bring-back (apply.rs:149) both call. No extra git process is started.
  - **Fresh names.** The names come from a config read made in the same operation (one prepare, one bring-back). They are never kept from an earlier operation or task.
  - **Exact names.** Each name is passed exactly as git prints it. Subsection names are case-sensitive, so the lower-cased set in `checks.rs` and `apply.rs` isn't used for this.
  - **How they're passed.** The blanks go through `GIT_CONFIG_COUNT` with `GIT_CONFIG_KEY_<n>` and `GIT_CONFIG_VALUE_<n>`, which carry any name exactly. A `-c` pair can't carry a name that contains `=` (planner check). With no drivers, no `GIT_CONFIG_*` variable is set. No `-c` on a content read names a `filter.` key, since a `-c` value is read after the `GIT_CONFIG_COUNT` ones and would undo a blank.
  - **A failed read stops the operation.** If the config read that supplies the names fails, no content read runs in that operation; it ends with that read's error, as a failed `check_folder` does today. An empty list is passed only when the read succeeded and found none.
  - **Crash repair too.** `bring::repair` reads the driver names first (W4's read); if that read fails, repair stops. An empty list is never passed without a successful read (Fable, 18 Dec, coder's point 2).
  - **At most 256 driver names.** With more, the content read is refused as H10's missing-names case is, and the operation stops. Names are never dropped to fit. A diagnostics line names the 256-driver refusal; the hold it causes keeps its existing reason (Fable, 18 Dec, coder's point 3).
  - **N1 stays the gate.** A checkout whose attributes name a configured driver, or `lfs`, still gets `filters`, so a legitimate filter user never reaches these calls. H6 makes sure no driver runs if N1 misses one, or if the config changes after N1 read it.
- **H7 Call flags.** These hold for every checkout call:
  - a call that prints a diff passes `--no-ext-diff --no-textconv`;
  - no call asks for signatures: no `--show-signature`, no `%G` format, no `verify-*`;
  - `apply` never takes `--3way`;
  - `status` keeps `--ignore-submodules=all`;
  - a checkout `grep`, if one is ever added, takes `--no-recurse-submodules --no-textconv`.
- **H8 One definition.**
  - **Where it lives.** The guard lives in `crates/store/src/git/checkout_guard.rs`, declared as `pub mod checkout_guard;` in `crates/store/src/git.rs`. Rust's non-`mod.rs` layout lets `git.rs` stay where it is, and M1 PR1's `git/run.rs` lands beside it (M1 G1).
  - **What it holds.** The H2 variables, the H3 overrides, H5's config-read exemption, and two functions. One adds the guard to a `std::process::Command` (with a flag for a config read). The other turns a list of driver names into H6's environment.
  - **No other copy.** No other copy of these lists exists in the code. `svapna-agent` already depends on `svapna-store`. The items carry single-line doc comments only.
  - **Complete by itself.** The guard is complete by itself; repeating a runner's base values (`--no-pager`, `core.fsmonitor=false`) is intended (Fable, 18 Dec, coder's point 4).
- **H9 Store probe.** `Git::run` (store/src/git.rs:125) applies the guard to every call, after its existing `core.fsmonitor=false`. No probe form reads file contents, so the probe gets no filter blanks. The probe's behaviour is otherwise unchanged: S24 to S28, its timeout, and its `starts()` count (still one process per call).
  - **Placement.** The guard's `-c` pairs go after `-C <folder>`, before the subcommand; the last value still wins. This keeps the probe's existing argument prefix, so `p1_2` t111 passes unmodified (Fable, 18 Dec, coder's point 1).
- **H10 Agent runner.**
  - `Git::command` (workspace/git.rs:239) applies the guard when `at` is `Checkout`, `CheckoutNeutral` or `CheckoutRepo`, in H3's order. The config-read flag is set when the first argument is `config`.
  - `Call` gains one builder for H6's driver names, used only at W13, W17, W23 and W24.
  - **Unchanged:** `At::Clone`'s and `At::Nowhere`'s arguments and environment, `OVERRIDES`, the neutral-mode variables, `starts()`, and the timeouts.
  - **Content reads must state their drivers.** A checkout call whose subcommand reads work-tree content through attributes (`status`, `hash-object`, `apply`, and any of `add`, `diff`, `checkout`, `stash` if one is ever added) must state its driver names, an empty list included. The runner refuses such a call that states none, so a new content read can't silently get the base guard without the blanks. I187-A7 checks it. The refusal is a typed `GitFail` returned before any process starts (`starts()` unchanged). It applies in all three checkout modes: `CheckoutNeutral` reads no global config, but the repo's own drivers still apply there.
  - **Never on the clone's fetch.** `GIT_ALLOW_PROTOCOL` and the protocol overrides must never reach W16's fetch, since its file transport is what makes the clone.
- **H11 The clone's read side.** W16 starts upload-pack on the checkout, with the checkout's config. svapna doesn't rely on its own `-c` overrides reaching that process. It relies on P2.2 G8's 2.45.2 minimum, whose upload-pack doesn't lazy-fetch by default and takes its pack-objects hook only from protected config. W16 is otherwise unchanged. I187-A5 checks it against the fixture.
- **H12 Older git on the probe.** The probe has no version gate (P1.2 S27, S28). A git that doesn't know `GIT_NO_LAZY_FETCH` ignores it, but `GIT_ALLOW_PROTOCOL=none` and the per-scheme overrides still stop every transport. I187-A6 shows each layer holding alone. No version gate is added.
- **H13 No other behaviour change.**
  - On a repo with no plants, every call's exit code and output are byte-identical to today's. The only exception is H2's `GIT_NO_REPLACE_OBJECTS` on the probe for a repo with replace refs (settled item 2). A second exception: with a user `diff.submodule` other than `short`, W22's output, and so its patch ids, follow `short`, as the clone side's already do (test agent's Q11, Fable 18 Dec).
  - Every existing test target passes unmodified: `p1_2`, `p2_2`, `p2_8`, O6's.
  - The M1 PR1 move stays a move: this fix changes no runner signature that M1 G1 re-exports. H10's driver-name builder on `Call` is an addition, not a change.
- **H14 Wording in public places.** Code comments, test names, commit messages and the PR state the rule ("checkout reads carry the checkout guard set") and never how a plant works. The fixture's construction lives in test code, not in prose. This spec's inventory, V3 and Evidence are not pushed ahead of the fix (Status).

## Acceptance checks (I187-A)

New test targets: `i187` in `crates/store/tests` and `i187` in `crates/agent/tests`. Each is run whole through `scripts/ci-like.ps1` before any push.

- **I187-A1 Fixture.** One builder, in shared test support, makes the fixture from the plants in M0-K K2 case (4) (`v24-k\k2\k2.py`, `plant_checkout`; `PLANTS4`):
  - the 11 plants: a promisor remote with `core.sshCommand`, an `ext::` remote URL, `remote.<name>.uploadpack` on a file URL, `submodule.recurse` with a hostile submodule, a `textconv` driver with its `.gitattributes`, `core.pager` and `pager.grep`, `core.fsmonitor`, `include.path`, `core.alternateRefsCommand` with `objects/info/alternates`, an object held only in an alternate, and a `filter.<x>.clean` driver;
  - three more for H6: a `filter.<x>.process` driver, a clean driver with `required=true`, and drivers whose names are mixed-case, contain a `.`, and contain an `=`;
  - more plants from the test questions: a smudge-only driver, `log.showSignature` with `gpg.program`, `diff.<x>.command` and `diff.external`, the repo's own `uploadpack.packObjectsHook` (shown on W16), and hooks;
  - `diff.submodule=diff` with a checked-out submodule whose config sets `diff.external`, and a history that changes the gitlink; and `status.submoduleSummary=true` with the same submodule. If the first plant's control (plain `git log -p`) never leaves its marker on 2.45.2, it is dropped with a line saying so, and the override stays. If the `status.submoduleSummary` plant leaves a marker under the guard, that is a new gap and goes back to the Fable reviewer;
  - 256 drivers, all blanked with the calls running, and 257, refused with no process started (H6's cap).

  Each program plant writes a marker that names the plant, in the lab folder. Repo `all` holds every plant. Repo `include` holds only the `include.path` plant, because it sets the same single-valued keys (`core.fsmonitor`, `core.sshCommand`) as direct plants. The three transport plants use separate promisor remotes, so each can fire on its own.
- **I187-A2 Control.** With the guard set off (plain git, the user's config, `-C`), every program plant's marker appears in at least one form. The forms are the daemon forms of A3 and A4, or K2's extra controls: plain `status`, `grep --textconv`, `rev-list --alternate-refs`, `fetch` from the promisor remote, and a console-attached `log -1` for the pager. A plant whose marker never appears fails the run, because the fixture is broken. The alternate-only object shows as present to `cat-file -e` both with the guard set and without it.
- **I187-A3 Store probe.** `ProjectStore`'s resolve on each fixture repo, and each of S1 to S4 run alone through the store runner, leaves no marker. The probe's result on `all` is recorded in the test, so a later change is visible. This is the regression test for today's S4 gap.
- **I187-A4 Agent forms.** Each of W1 to W14 and W17 to W24 runs through the agent runner against each fixture repo, in its own `At` mode, with the exact arguments the code builds, and leaves no marker. W15 (`init`) runs on an empty folder, not on a fixture, and A7 checks its guard.
  - **Capturing the arguments.** They're captured by the spy git (`crates/agent/tests/git_spy.rs`) from a flow run on a clean repo, then replayed with the fixture's paths. The list can't drift from the code.
  - **H6 forms.** W13, W17, W23 and W24 run with the driver names that `check_folder`'s config read returns for that repo.
- **I187-A5 Flows.** Against each fixture repo, none of these leaves a marker, whatever reason it stops with:
  - `check_folder`;
  - chat prepare (clone creation, W16's fetch and copy-in);
  - X2's delete scan;
  - O6's bring-back.

  W16 also runs at runner level against `all`, with N1 skipped, and leaves no marker. One assertion checks that the upload-pack child inherits `GIT_NO_LAZY_FETCH=1` from the `At::Clone` environment, as a second layer under git's defaults (H11).
- **I187-A6 Layers stand alone** (K2.7). These test-only variants of the guard each leave no transport marker on `all`:
  - without `GIT_NO_LAZY_FETCH`;
  - without `GIT_ALLOW_PROTOCOL` and the per-scheme overrides;
  - without the per-scheme overrides only;
  - with only `GIT_ALLOW_PROTOCOL=none` (no lazy-fetch variable, no protocol overrides);
  - with only the protocol overrides (no lazy-fetch variable, no `GIT_ALLOW_PROTOCOL`).

  The second variant has `GIT_NO_LAZY_FETCH` on. If `GIT_ALLOW_PROTOCOL=none` does not hold alone on Git for Windows, the per-scheme lines stand, H12's claim about unnamed schemes is dropped, and the question goes back to the Fable reviewer (the same condition as M1-A3).
- **I187-A7 Structure.** Over the spy-git logs of the `p1_2`, `p2_2`, `p2_8` and O6 flows:
  - every checkout call carries every H2 variable and every H3 override, after all other `-c` pairs;
  - `config` reads carry no H3 override;
  - every content-reading call states its driver names, and the runner refuses one that doesn't (H10);
  - W13, W17, W23 and W24 carry `GIT_CONFIG_COUNT` blanks exactly when the repo defines drivers;
  - no `Clone` or `Nowhere` call carries `GIT_ALLOW_PROTOCOL` or a protocol override;
  - no call-specific value names a guard key.
- **I187-A8 The user's settings still apply.** Each of these gives the same result as on today's code, pinned as goldens:
  - on a clean repo with a global excludes file, a repo `core.hooksPath` inside the checkout, `core.autocrlf=true` and an `info/exclude`: the status output, W11's ignore result, `hooks_prefix`, W17's blob ids and the identity read;
  - a repo trusted only through `safe.directory`: `safeDirectoryOnly`;
  - a foreign-owned repo the probe can't trust (`GIT_TEST_ASSUME_DIFFERENT_OWNER` style seam, if available, else skipped with a reason): `gitRefused`;
  - an `lfs` attributes repo: N1 `filters`;
  - a repo whose global config defines `filter.lfs.*` (what installing git-lfs does) and whose attributes use no filter: status, blob ids and the chat's mode;
  - a linked worktree (`.git` is a file) and a checkout inside another repo's submodule: the probe and W1 to W3;
  - a repo with replace refs: the guarded probe reads its true roots. If they share no id with the stored ones, the user gets S25's one-time ask for that folder; choosing the same project keeps its id and stores the union (Fable, 18 Dec, T-I187-52);
  - a user `core.attributesFile` and a global excludes file: W11 and status.
- **I187-A9 Driver names.** The mixed-case name, the name with a `.` and the name with an `=` are each blanked, and no marker appears. A repo with no drivers sends no `GIT_CONFIG_*` variable.
- **I187-A10 No regressions.** The `p1_2`, `p2_2`, `p2_8` and O6 targets pass unmodified. The perf probes' process counts are unchanged, since H6 adds no process.
- **I187-A11 Version.** The git version is recorded in the test output. CI's Windows runner uses the version P2.2 G8 records.
- **I187-A12 No third runner.** A static test lists every non-test source file that starts a process and fails on a new one, so a new git launch path is seen in review.

## Risks

- **R1 A guard breaks a legitimate setup.**
  - **Filters.** A filter that status needs is already a read-only `filters` chat (N1), so status never runs on it. A driver N1 misses (one named only in git's system attributes file, which N1 doesn't read) no longer runs under H6. Its files then look modified and are copied in their working-tree form. At bring-back, place.rs's blob-id compare fails and the change is held, never overwritten. That's the safe direction, but a confusing hold. Follow-up, outside #187: N1 could also read the system attributes file.
  - **Hooks path on config reads.** H5 exists because a `core.hooksPath` override on W4 or W5 would hide the user's hooks folder from O6's risky-path check. I187-A7 and A8 guard this.
- **R2 Project identity drift** for repos with replace refs (settled item 2). A repo with replace refs: the guarded probe reads its true roots. If they share no id with the stored ones, the user gets S25's one-time ask for that folder; choosing the same project keeps its id and stores the union (Fable, 18 Dec, T-I187-52).
- **R3 Partial clones on the probe.** With lazy fetch off, a probe that needs a missing commit gets no roots and goes path-keyed, where today it would fetch over the network inside a 10-second timeout. P2.2 already makes partial clones read-only (Y8).
- **R4 The clone's fetch breaks** if `GIT_ALLOW_PROTOCOL` or a protocol override ever reaches `At::Clone` (H10). Every chat on a git repo would then fail to get a clone. I187-A7 checks it.
- **R5 Config changes inside a call's window.** A driver added between the operation's config read and W13 isn't blanked. The window is within one operation. Writing there takes a process writing the user's `.git` while svapna's operation runs; during bring-back the task's job is gone, so that is a process outside the job, which architecture §8 already accepts. No new risk is taken.
- **R6 Merge friction with M1 PR1.** M1 PR1 moves `workspace/git.rs`, and this fix edits its `command()`. Whichever PR lands second rebases. The guard module sits where M1 G1 puts the runner.
- **R7 Upload-pack on the checkout (W16)** depends on git's own defaults, not svapna's overrides (H11). A future git that changed them would reopen this. I187-A5 is the canary.
- **R8 Confidentiality.** The repo is public. H14 keeps plant mechanics out of comments, commits and the PR.

## Contradictions and gaps in the sources

- **P-S12 and the V2.4 plan ("Not in V2.4")** assumed #187 comes after M1 PR1 and uses its checkout mode. This spec does #187 first (settled item 1).
- **M1 G8 `On`** kept the user's global config "for `safe.directory`", but also passed `--git-dir`, with which git never checks ownership (K2.6), and its allow-list didn't cover today's checkout calls. Settled (item 1): G8's `On` form is dropped. **Cross-package line, edited in the M1 spec separately:** M1's Checkout mode is for M2's resolver only, with no system or global config, and its variables and overrides are this spec's checkout guard set from `store::git::checkout_guard`, plus `GIT_LITERAL_PATHSPECS=1` and an explicit `--git-dir`. The daemon's other checkout reads keep the user's config and `-C` discovery in the agent runner's `At::Checkout` forms, which carry the same guard set. P-S12 is reworded: #187 lands first and defines the guard set; M1 PR1's Checkout mode builds on it.
- **M1 G2** says moving the probe is #187's work. This spec doesn't move the probe onto the agent runner. It gives the probe the shared guard (H9), and the runner consolidation stays M1's.
- **The issue's guard list** (`GIT_NO_LAZY_FETCH`, `GIT_NO_REPLACE_OBJECTS`, `--no-pager`, and overrides for `core.fsmonitor`, `core.pager` and `core.hooksPath`) leaves out three things K2 shows are needed: the protocol layer (K2.7), the filter blanks (K2 case 4: W13 and W17) and `submodule.recurse=false`.

## Evidence

The local spike and the planner's check that found which of today's calls needed these guards are kept off the public repo until this fix has merged.

## Settled by the reviewer

Fable, 18 Dec 2026 (`fable-i187.md`); on Paril's veto list.

1. **Where the guard lives, and the order against M1 PR1: (a).** #187 lands first, with H8's shared module in `crates/store/src/git/checkout_guard.rs`, where M1 G1 already puts the runner. P-S12 was the reviewer's own settled item, so re-settling it changes no line Paril decided. M1 G8's `On` form is dropped (see the cross-package line under Contradictions). Whichever PR lands second rebases (R6).
2. **`GIT_NO_REPLACE_OBJECTS` on the probe: (a).** The issue Paril approved lists it, and P2.2 G1 already reads checkouts this way. A repo whose replaced roots share no id with its true roots falls back to path matching and keeps its project (I187-A8).
3. **Filter blanks on content reads: (a).** H6 only adds a stop, starts no process and changes no legitimate result. Relying on N1 alone leaves a live hole; widening N1 would make more chats read-only.

Also settled by the reviewer and applied here: config reads carry no `-c` guard (H5, I187-A7); driver names are fresh per operation and the runner refuses a content read that states none (H6, H10, I187-A7); two more layer variants (I187-A6); four more user-setting cases (I187-A8); the static process-start test (I187-A12); spec and tests not pushed ahead of the fix (Status, H14).

### Test agent's questions (Fable 18 Dec, `fable-i187-testq.md`; on Paril's veto list)

- **Q1** `diff.submodule=short` added to H3's list; the five named plants and two submodule plants added to I187-A1.
- **Q3** A mode's own base may set a guard key (`CheckoutNeutral`'s no-hooks folder); the guard's value, placed last, wins (H3).
- **Q4** `filter.` keys are guard keys (H3, H6).
- **Q5** H10's refusal is a typed `GitFail` before any process starts, in all three checkout modes.
- **Q6** A failed driver-name read stops the operation (H6).
- **Q7** At most 256 driver names; more is refused, never truncated (H6).
- **Q9** The empty `core.alternateRefsCommand` is accepted, with its failure direction stated (G).
