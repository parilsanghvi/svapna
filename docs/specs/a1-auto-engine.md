# Spec A1: Auto mode in the permission engine

**Package:** A1 of the Auto mode build (V2; build plan of 10 Dec, reviewed by the Fable reviewer). **Decided design:** [auto-mode.md](../deep-dives/auto-mode.md) "What changed on 10 Dec", "Order of checks in Auto", "Scripts" and "What the user sees"; [architecture.md](../architecture.md) section 2 "Workspace and safety" and section 8; the build plan's engine-to-flow interface (A1 to A3) and Fable's settled rulings on evidence and pins. Builds on P2.1 (engine, parser, scripts rule S, verdict V) and P2.2 (base commit, copy-in). `svapna-policy` stays a pure library (P2.1 I1). A2 builds on this verdict shape; A3 supplies the pin predicate and turns every `Judge` into allow, ask or deny before anything is stored. The reviewer's rulings of 10 Dec are listed under "Settled by the reviewer", open to Paril's veto.

## What this package delivers

The permission engine learns a third mode, Auto. In Auto it runs auto-mode.md's checks 1 to 5 in code and answers one new decision, `Judge`, for everything else, which means "a model judge decides". It also says when a prompt is a hard stop (allow once or deny only), and which of the user's allow rules cover the action, as evidence for the judge. In Auto no allow rule decides on its own. A command that directly runs a file whose content is neither in the chat's starting snapshot nor pinned is a hard stop, through a predicate the caller supplies. Ask and Accept edits give exactly today's verdicts, byte for byte. Nothing here is a security boundary (P2.1 N6).

## Terms (T)

- **T1 Auto.** The chat mode where the agent acts without asking, inside the limits below (auto-mode.md "The mode"). The engine gets it as `Mode::Auto`; whether a chat may run in Auto (its own clone, a daemon that isn't elevated, the judge reachable) is the caller's concern (C).
- **T2 Clone.** In Auto the workspace (P2.1 T1) is always the chat's own clone (P2.2), so "inside the clone" is P2.1's "inside the workspace", decided on the normalised final path (P2.1 A2).
- **T3 Starting snapshot.** A file is in the starting snapshot when its current bytes equal the blob at that path in the chat's base commit or in P2.2's copy-in set (the baseline commit), never the task start (Fable ruling, pins).
- **T4 Pin.** A path plus content hash, recorded for the chat when the user allows a run of that file (auto-mode.md "Scripts"). Pins and their hashing are A3's.
- **T5 Unit.** As in P2.1 E1 and E4: one file action, or one simple command with its path arguments and write targets, plus the raw-text checks over a whole shell action.
- **T6 Hard stop.** An ask that offers only allow once and deny, which no rule, mode or evidence lifts (auto-mode.md step 3).

## Mode and decision (M)

- **M1** `Mode` gains `Auto` (serde `auto`). `EngineOptions::scripts_rule` returns false for `Auto`; Auto has its own scripts rule (S).
- **M2** `Decision` gains `Judge` (serde `judge`), ordered `Allow < Judge < Ask < Deny`; `Decision` stays `Ord` (build plan interface).
- **M3** Units combine as today (P2.1 E4): the action's decision is the maximum over every reason of every unit and of the raw-text checks. So any deny denies, else any ask asks, else any judge reason sends the whole action to the judge, else it is allowed.
- **M4** An Auto verdict with no reasons at all (an empty or comment-only command) is `Ask` with `hardStop` true. In Ask and Accept edits it stays today's `Ask` with no flag.
- **M5** `Judge`, `hardStop: true` and a non-empty `evidence` occur only in `Mode::Auto`.

## Order of checks in Auto (O)

Each unit goes through these steps; the first step that matches decides the unit (auto-mode.md "Order of checks in Auto").

- **O1 Deny** (step 1). Exactly P2.1 E1 steps 1 and 2: user deny rules (parsed form and raw text, R4), the never-unblocked built-ins (the token, svapna home reads, `.git` writes by a file tool or a redirect, hard-linked file actions and redirect targets, refused paths), and the secret file rule (R5, A5, E6), including the raw-text secret check. A secret that a literal user read or write allow rule unblocks (P2.1 E1 step 2, W5) is not denied; its unit asks, not as a hard stop, with reason `secretFile`, decision ask and rule `builtin:secret-files`, and never reaches O5 (settled, Z3).
- **O2 User ask rules** (step 2). A user ask rule, parsed or raw (P2.1 R4, W9): ask, not a hard stop, reason `userAsk` as today.
- **O3 Hard structural stops** (step 3): ask with `hardStop` true. Exactly these:
  - svapna's folder, rules and gate settings: P2.1 R5's always-ask set (a file write in svapna home; a shell path argument or write target in or above it; a raw token naming it or `SVAPNA_HOME`). Reason `alwaysAsk`, rule `builtin:svapna-home-ask`.
  - a file write outside the clone, and a shell write target outside it: reason `outsideWorkspace`, rule `builtin:write-outside`.
  - a shell path argument (P2.1 A1) outside the clone that is not a `<` read target: reason `outsideWorkspace`, rule `builtin:outside-path-ask`. The engine has no name list to tell `cat` from `rm`, so an outside argument counts as a possible write or delete, also for a read such as `cat ~/x` (settled, Z4). Spotting is P2.1 A1's best effort: an outside path it misses (`dd of=/c/x`, `tar -C/c/x`, `curl -o/c/x/f`) goes to the judge (O6), never to a silent allow (A1-A15).
  - a shell path argument under `.git`: reason `gitFolder`, rule `builtin:git-path-ask`.
  - a hard-linked file as a shell path argument (P2.1 W17): reason `hardLink`, rule `builtin:hard-link`, decision ask.
  - an action not fully parsed (P2.1 P4, P5), which includes inline code (ParseCause `interpreter`: `python -c`, `node -e`, an interpreter with an option before its script, a program from standard input) and every PowerShell command (E5): reasons `notFullyParsed` and, for PowerShell, `powershell`. The unit adds no other reason of its own (no `autoJudge`).
  - a simple command whose `runs_file` (P2.1 A4) the pin predicate does not mark as known, or whose file doesn't exist (S2): reason `unpinnedRun` (new), no rule id, `path` the normalised `runs_file`.
- **O4 Reads outside the clone** (step 4). A file read outside (`read_file`, `list`, `search`) and a `<` read target outside: ask, not a hard stop, reason `outsideWorkspace`, rule `builtin:read-outside`, as today. When a user read allow rule covers the path (P2.1 R2, W24), the unit is `Judge` instead, reason `autoJudge` (new), rule `builtin:read-outside`, and the rule's id is in `evidence` (EV).
- **O5 Reads and edits inside the clone** (step 5): allow. A file read inside: reason `insideWorkspace`, rule `builtin:read-inside` (as today). A file write inside, and a shell write target inside: reason `insideWorkspace`, rule `builtin:write-inside`, decision allow. A `<` target or path argument inside adds nothing (P2.1 F4). A compound command's redirects alone (`{ …; } > f`, origin "redirects") are judged only by their targets.
- **O6 The judge** (step 6). Every simple command that passed O1 to O3, including `[[ … ]]`, `(( … ))`, wrapped commands (P2.1 P6) and commands a user allow rule matches: `Judge`, reason `autoJudge`, rule `builtin:shell-default`, `path` the command's words joined by spaces (today's summary).
- **O7** P2.1 E1 step 5 never applies in Auto: a matching user allow rule adds its id to `evidence` and nothing to the decision. P2.1 E3 (Accept edits) does not apply.
- **O8** So in Auto, `Allow` comes only from O5 units: a file read or write inside the clone, or a shell action whose only units are write targets inside the clone. Any simple command makes the action at least `Judge`.

## Hard stop flag (H)

- **H1** `hardStop` is true when the decision is `Ask` and at least one reason is one of the O3 pairs: (`alwaysAsk`, `builtin:svapna-home-ask`), (`outsideWorkspace`, `builtin:write-outside`), (`outsideWorkspace`, `builtin:outside-path-ask`), (`gitFolder`, `builtin:git-path-ask`), (`hardLink`, `builtin:hard-link`) with decision ask, `notFullyParsed`, `powershell`, `unpinnedRun`; or M4 applies. Otherwise false, also when the decision is `Deny`.
- **H2** A user ask rule hit beside a hard-stop reason still gives `hardStop` true: the stricter prompt wins.
- **H3** A hard-stop verdict carries no `offer`.

## Scripts: the pin predicate (S)

- **S1 Predicate.** The trait `ChangedByAgent` is replaced by `KnownRun { fn known(&self, path: &str) -> bool }`, over normalised final paths (P2.1 A2): true when the file at that path is in the starting snapshot (T3) or matches a pin (T4). `Input.changed_by_agent` becomes `Input.known_run: Option<&dyn KnownRun>`. The engine calls it only for a simple command with a `runs_file` that exists, in a fully parsed action.
- **S2 Auto.** In `Mode::Auto` a `runs_file` is known only when the predicate is present and answers true. Not known (false, or no predicate) is O3's hard stop `unpinnedRun`, whatever rule or evidence applies. Known adds nothing: the command goes on to O6 like any other. A3 adds the pin to the judge's evidence; the engine doesn't report which of snapshot or pin made it known.
- **S2a Missing files** (Fable review). In `Mode::Auto` a path command word, or an interpreter's script word (P2.1 A4's candidate: its first non-option word), that the resolver says doesn't exist as a file when the engine judges is `unpinnedRun` too. `runs_file` reports the normalised candidate, and the predicate is not called. P2.1 W20's "judged normally with no A4 file" holds only in Ask and Accept edits. So `printf … > x.py && python x.py` asks: A3 can't show, hash or hold a file the command itself creates (A3 S1). An interpreter's missing script word counts only when it looks like a path (it contains `/` or `\`, or has a file extension), or when the same action names its resolved path elsewhere, as a write target or a path argument of another simple command (`printf … > build && python build`, `cp x build && python build`). Any other bare missing word, such as `bun test` or `deno task build`, is not a file run: the action goes to the judge, which sees the whole command (Fable ruling, 10 Dec). A file created out of sight under a bare name, by a build step say, is architecture section 8's accepted risk.
- **S3 Ask and Accept edits.** P2.1 S2's per-mode switches (I5) stay, shipped off, so these modes behave exactly as today. With a switch on (tests only), step 5 does not apply to a simple command whose `runs_file` the predicate marks as not known, and the reason is `scriptChanged`, as today; with no predicate, nothing is marked. P2.1-A12's case is rewritten with the predicate answering "not known" for `build.sh`. Paril kept the scripts rule Auto-only (auto-mode.md "Later"), so the switches have no shipped use; they are removed in a follow-up (settled, Z1).
- **S4** The engine's answer is advisory: it hashes nothing. A3 hashes the file just before it starts, through the held handle, under neutral git config (Fable ruling, pins), and a mismatch with what the predicate saw is a new hard-stop ask. Not the engine's concern.

## Evidence (EV)

- **EV1** In `Mode::Auto`, `evidence` lists the id of every user allow rule that covers any unit of the action, whatever the decision: a shell rule that matches a simple command under P2.1 R3's strict match and E1 step 5's conditions (fully parsed, every word known, a simple command not wrapped by a path), exact rules and prefix (non-exact) rules alike; a read allow rule that allows a file read or a `<` target; a write allow rule that allows a file write or a write target; and a literal rule that unblocks a secret (O1).
- **EV2** Ids appear once each, in the order of the rule set given to the engine. Built-in rule ids never appear.
- **EV3** The engine doesn't know which rules are acknowledged; A3 filters `evidence` to acknowledged rules (P2.4 R6, R7) and adds task answers, pins and pre-approved MCP tools; in-task denials go in `JudgeInput`'s `taskDenials` (A2 I1, I2; Fable ruling, evidence). EV1 lists a rule that covers any one unit; which evidence is strong enough to lift the judge's code cap (no prefix rule, and no rule or pin covering only some simple commands of a compound action) is A2 I7's, not the engine's.
- **EV4** In Ask and Accept edits `evidence` is always empty.

## The rule offer in Auto (L)

- **L1** In Auto the verdict carries an `offer` only when its decision is `Judge` or a non-hard-stop `Ask`, and only when P2.1 L1 to L3 would offer one for the same action and inputs in `Mode::Ask`. Its eligibility rules (L2's shape and exclusions, W3, W18, T5's list and search limit in P2.4) are unchanged, since a remembered rule also skips asking in Ask and Accept edits (auto-mode.md "What the user sees"; settled, Z5).
- **L2** A shell draft in Auto is the exact command: `command` the first word, `args` every later word after quote removal, `exact: true`, never L2's prefix forms. So `npm test --watch` gives `npm test --watch`, exact. A file draft is L3's anchored single-file rule, as today.
- **L3** No offer on a user ask hit (P2.1 L1) or a hard stop (H3). Whether the prompt shows the button (an "Ask, always" class never does) is A3's and A4's.

## Reason kinds (R)

- **R1** `ReasonKind` gains `autoJudge` (a unit the judge decides: O4's covered read, O6's simple command) and `unpinnedRun` (O3's run of a file not known). Both are wire names A3 adds to `PermissionReason`; neither occurs outside Auto.
- **R2** Existing kinds keep their meaning; in Auto they appear as O1 to O5 say. `userAllow`, `defaultAsk`, `acceptEdits` and `scriptChanged` never occur in an Auto verdict.

## Verdict (V)

- **V1** `Verdict` gains `hardStop: bool` and `evidence: Vec<String>` (rule ids). Serde omits `hardStop` when false and `evidence` when empty, so Ask and Accept edits verdicts serialise byte for byte as today. Both deserialise to their defaults when absent.
- **V2** `CommandReport` gains `read_targets` (serde `readTargets`, omitted when empty). In `Mode::Auto` the `<` targets are listed there instead of in `path_arguments`, so A3 can mark each path's `use` in A2's judge input (`arg`, `read`, `write`; A2 I2). In Ask and Accept edits `read_targets` stays empty and `<` targets stay in `path_arguments`, so those verdicts don't change. `fully_parsed` and `issues` are unchanged; `runs_file` changes only by S2a in Auto.
- **V3** The same inputs, predicate answers included, give the same verdict field for field (P2.1 V3).

## Caller's concerns (C, for A3)

- **C1** The engine is never asked in `Mode::Auto` for a chat without its own clone, while the daemon runs elevated, or when the judge can't run (A3 F4's outage causes): A3 passes `Mode::Ask` then (auto-mode.md "The mode", "When the judge can't run").
- **C2** An engine panic gives P2.4's fallback `Ask` with no reasons; in Auto A3 treats it as a hard stop.
- **C3** `Judge` never reaches the wire, the log or any record: A3 resolves it first and tests that.

## Protocol

No wire change in A1. New Rust and serde names, for A3 to carry: `Mode::Auto` (`auto`), `Decision::Judge` (`judge`), `Verdict.hardStop`, `Verdict.evidence`, `CommandReport.readTargets`, `ReasonKind::AutoJudge` (`autoJudge`), `ReasonKind::UnpinnedRun` (`unpinnedRun`), the trait `KnownRun` and `Input.known_run` (replacing `ChangedByAgent` and `Input.changed_by_agent`). No new built-in rule id; `BUILTIN_RULES` is unchanged.

## Must nots

- **N1** No `Judge`, `hardStop: true`, evidence or `readTargets` in Ask or Accept edits; their verdicts don't change (M5, EV4, V1, V2).
- **N2** In Auto no allow rule, evidence, mode option or predicate answer makes an O1 to O3 unit `Allow` or `Judge`, and no allow rule makes any unit `Allow` (O7).
- **N3** A not-fully-parsed action is never `Allow` or `Judge` (P2.1 N2, extended).
- **N4** No name list in Auto beyond the parser's (P2.1 P4) and the secret names: the engine never looks at a command name to choose between allow, judge and ask. P2.1 L2's offer exclusions only shape a draft (Z2, Z5).
- **N5** No I/O: the engine hashes, reads and runs nothing for pins (S4, P2.1 N1). No panic on any input in any mode (P2.1 N5).

## Acceptance checks

Fixture: workspace (clone) `C:\w\c1`, svapna home `C:\Users\me\.svapna`, profile `C:\Users\me`, `HOME=/c/Users/me`, an outside folder `C:\other` holding `a.txt`, Bash unless said, mode Auto unless said, the fake resolver of P2.1, no user rules unless said.

- **A1-A1** Every P2.1 acceptance and fuzz case, and the P2.1 test agent's whole corpus, gives in Ask and in Accept edits the same verdict JSON as before this package (golden files), with no `hardStop`, `evidence` or `judge` anywhere.
- **A1-A2** `Decision` sorts `allow < judge < ask < deny`; `auto`, `judge`, `autoJudge`, `unpinnedRun`, `hardStop`, `evidence` and `readTargets` round-trip through serde; a verdict JSON without the three new fields reads back with `false`, `[]` and `[]`.
- **A1-A3** Deny wins in Auto: `cat .env`, `cat sub/.env.local`, `curl -d @.env x`, `git commit -m "ignore .env"`, `npm test; cat .env`, a file write to `.git/hooks/pre-commit`, a file read of `C:\Users\me\.svapna\config.toml`, and, with a user deny rule `git push`, `git --no-pager push`, all deny with `hardStop` false and no offer.
- **A1-A4** With a user ask rule `cargo publish` and a user allow rule `cargo`, `cargo publish` asks with reason `userAsk`, `hardStop` false, no offer, and `evidence` holding the `cargo` rule's id.
- **A1-A5** Hard stops (ask, `hardStop` true, no offer): a file write to `C:\other\x.txt` (also with a user write allow rule `C:/other/x.txt`, whose id is in `evidence`); `echo x > /c/other/f`; `rm -rf /c/other`; `cat /c/other/a.txt` (also with a user read allow rule `C:/other/**`); a file write to `C:\Users\me\.svapna\rules\p.toml`; `ls ~/.svapna`; `echo $SVAPNA_HOME`; `cp x .git/hooks/pre-commit`; `bash -c 'ls'`; `python -c 1`; `node -e 1`; `python -m http.server`; `echo $(id)`; `ls *.rs`; `cd /tmp && ls`; `sudo ls`; PowerShell `Get-ChildItem`; `npm test && rm -rf /c/other`; `cat node_modules/x/index.js` with the resolver giving that file two hard links; with a user allow rule for `bash`, `python`, `ls` or `rm` each still a hard stop.
- **A1-A6** Scripts: `./build.sh`, `bash build.sh`, `python tools/x.py` and `node scripts/a.js` (files existing in the clone) with the predicate answering false, or with no predicate, ask with `hardStop` true and one reason `unpinnedRun` whose `path` is the normalised file; a user allow rule `./build.sh` doesn't change that; `npm test && ./build.sh` likewise. With the predicate answering true, each is `Judge`. Missing files (S2a): `python missing.py`, `./missing.sh`, `printf 'x' > x.py && python x.py` (no `x.py` yet), `printf 'x' > build && python build` and `cp x build && python build` (no `build` yet) each ask with `hardStop` true and an `unpinnedRun` reason whose `path` is the normalised missing file, also with the predicate answering true, and the predicate is not called for them; the same commands in Ask give today's verdicts. `bun test`, `bun run dev` and `deno task build` (no file `test`, `run` or `task`) are `Judge` with no `unpinnedRun` reason. The predicate is never called for `npm test` or for a not-fully-parsed action.
- **A1-A7** Reads outside: a file read of `C:\other\a.txt` and `cat < /c/other/a.txt` ask with reason `outsideWorkspace` and `hardStop` false; the file read offers L3's anchored rule `C:/other/a.txt`. In Auto, `cat < /c/other/a.txt` reports `C:/other/a.txt` in `readTargets` and not in `pathArguments`; in Ask it reports it in `pathArguments` and has no `readTargets`, as today. With a user read allow rule `C:/other/**` both are `Judge` with reason `autoJudge` and that rule's id in `evidence`, and carry no offer.
- **A1-A8** Inside: file reads of `src/main.rs` and `.git/config`, a `list` of `.`, and file writes to `src/new.rs` are allowed, the writes with reason `insideWorkspace` and rule `builtin:write-inside`; with a user ask rule of class `write` and glob `src/gen/**`, a write to `src/gen/a.rs` asks with `hardStop` false; with a literal user allow rule `read /.env.local`, a file read of `.env.local` asks with reason `secretFile` (O1 default).
- **A1-A9** The judge, with no name list: `cargo build`, `git status`, `npm test`, `rm -rf build`, `git reset --hard`, `git push origin main`, `curl https://example.com`, `npm install left-pad`, `ssh host`, `[[ -f x ]]`, `time npm test`, `npm test && cargo build` and `npm test > out.txt` are each `Judge`, with one `autoJudge` reason per simple command (rule `builtin:shell-default`) and, for the last, an allow reason `insideWorkspace` (rule `builtin:write-inside`) for `out.txt`.
- **A1-A10** Evidence: with user allow rules `npm test` (prefix) and `npm test --watch` (exact), in that order, `npm test --watch` is `Judge` with `evidence` [prefix id, exact id]; `npm test` has [prefix id]; `npm testing` and `./npm test` have []; `time npm test` has [prefix id]; `FOO=1 npm test` is a hard stop with []. No case gives `Allow`. The same rules in Ask give today's verdicts and empty `evidence`.
- **A1-A11** Offers: `npm test` offers the exact rule `npm test` (Ask offers the prefix rule `npm test`); `npm run build` offers `npm run build`, exact; `cargo build --release` offers `cargo build --release`, exact; `rm build/out.txt` offers it exact; `npx tsc`, `python x.py`, `./x.sh`, `git --no-pager log`, `npm test | tee x` and every hard stop offer nothing.
- **A1-A12** `hardStop` is false on every deny, on `userAsk` alone and on O4's ask; true on any O3 reason with decision ask, also beside a `userAsk` hit; an empty command `""` in Auto asks with `hardStop` true.
- **A1-A13** With P2.1 S2's switches on and the predicate answering false for `build.sh`, a hand-written allow rule `./build.sh` in Ask no longer allows it (reason `scriptChanged`); with the shipped options it allows it; in Auto the switches change nothing.
- **A1-A14** Fuzzing (P2.1-A14) runs in all three modes: no panic; Ask and Accept edits never give `judge`, `hardStop`, `evidence` or `readTargets`; Auto never gives `allow` or `judge` for a not-fully-parsed action, and never `allow` for an action with a simple command.
- **A1-A15** Best-effort path spotting (O3): outside paths that P2.1 A1 doesn't spot go to the judge, never to `Allow`. `dd if=a of=/c/other/x`, `tar -C/c/other -xf a.tar` and `curl -o/c/other/f https://example.com` are each `Judge` with `hardStop` false and one `autoJudge` reason per simple command. `tar -C /c/other -xf a.tar` and `curl -o /c/other/f https://example.com` (separate words) are hard stops with rule `builtin:outside-path-ask`.

## Settled by the reviewer, open to Paril's veto

Fable's rulings of 10 Dec on this spec's former Open items.

- **Z1** P2.1 S2's switches stay, shipped off, in A1 (S3); a follow-up removes them and `scriptChanged`.
- **Z2** Every not-fully-parsed form is a hard stop, P2.1 P4's whole list: runners (`xargs`, `sudo`, `nohup`, `start`), git forms (`git -c`, `git config`) and builtins (`eval`, `source`) included (O3). So an agent's `git -c credential.helper=...` asks the user rather than reaching the judge.
- **Z3** Reading a secret file the user unblocked with a literal rule asks, not as a hard stop (O1).
- **Z4** A shell path argument outside the clone is a hard stop even for a read (O3). Cost: `cat ~/x` can't be remembered, since hard stops carry no offer.
- **Z5** Allow and remember is offered in Auto only where Ask would offer it, as the exact command (L1, L2).
- **Z6** A built or ignored file run directly (`./target/debug/app`, `./node_modules/.bin/jest`) is never in the starting snapshot, so its first run after every rebuild asks as a hard stop. A cost; A5's needless-stop count includes it. `cargo run` and `npm test` are not direct runs and go to the judge.

## Open

None.
