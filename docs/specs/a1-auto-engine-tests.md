# A1 Auto mode in the permission engine: test cases (written from the spec, before any code)

Test agent, 10 Dec. Source: `docs/specs/a1-auto-engine.md` on `main` at fed839f (A1 spec, "Settled by the reviewer" Z1 to Z6, "Open: none"). Also used: `docs/deep-dives/auto-mode.md` (the decided design), `docs/specs/p2.1-policy.md` and `docs/specs/p2.1-policy-tests.md` (the engine, its W clarifications, the `/tmp` and `fstab` sections, and the test conventions, fixtures and corpus reused here), `docs/specs/p2.4-tools-permissions.md` (R6, R7, T5, AU1), `docs/specs/a3-auto-flow.md` (F1, F2, J4, S1, C-lines, A3-A7, A3-A19), `docs/specs/a2-judge.md` (I2 `use`, I7) and the A0 plan's rows 8, 9 and G5 (`E:\svapna-scratch\v2-plans\v2.2-auto-a0-plan.md`). No Rust or TypeScript file was read, and nothing was built or run.

Updated the same day for the spec's revision for Paril's 10 Dec calls (S2a's new wording, S2b, S2c, S2d, `runFiles` in V2, and the O3, S1, S2, M5, N1, N4, C4, Z6, A1-A2, A1-A6 and A1-A14 lines that follow), read from the working tree of `E:\svapna-scratch\v2-a1` together with the matching changes to A2 I2 and A3 S1, S2, S6, J1, J2, J4 and P5. That revision answers Q4 (mostly), Q5, Q6, Q8 and Q9; the cases now test the answers. A later revision the same day carries the reviewer's answers to Q4c and Q18 to Q23 (S2a to S2d, the new S2e, V2, C4, A1-A6, Z6, A3 S2 and S6); those answers are asserted too.

Updated 11 Dec for the reviewer's rulings (commit 26aff79: O's opening, O1 to O4, O6, S2, S2c, S2f, N6 and A1-A16 to A1-A18) on the coder's questions and on the mismatches the automation found (the `a1` test target, `crates/policy/tests/a1`). Q1, Q7 (for hard links) and Q12 are answered, and their cases test the answers. Where the automation showed that a case was wrong rather than the code, the case is fixed: T-A1-16, T-A1-18, T-A1-20, T-A1-23, T-A1-26, T-A1-32, T-A1-37, T-A1-43, T-A1-45, T-A1-62 and T-A1-66. T-A1-73 to T-A1-76 are new, for A1-A16 to A1-A18, S2f and N6. A last update the same day follows the reviewer's final check (commit 337e981: S2, S2c's last sentences, S2f's last sentence, V2, A1-A18 extended, the new A1-A19, Z6): T-A1-74 gains S2f's `runsFile` row, and T-A1-77 and T-A1-78 are new.

Where a case depends on an ambiguity it says "pending Qn" and tests the default reading named there. The questions are at the end.

## Conventions used by every case

### Where a case runs

The tags are P2.1's: **[U]** unit or integration test against `svapna-policy`'s public API with fakes; **[P]** property test with a fixed seed and case count in CI (2,000 cases per property), more locally; **[F]** fuzz target, time-boxed in CI (10 s per target per mode in every `cargo test` run, as T-P2.1-050 [A]), longer locally through `SVAPNA_FUZZ_SECS` and `SVAPNA_FUZZ_SEED`; **[B]** timing, as amended in T-P2.1-076; **[S]** static check (a `ci.ps1` step or a test that reads repo files or git history); **[R]** review item. A case's last line, **Runs:**, gives its tags. (P2.1's doc says "Auto:" for "automatable"; this doc says "Runs:" so the word Auto only ever means the mode.)

No case touches the real file system, environment, registry, clock or network.

### The API the cases assume

Names are placeholders; automation maps them to the real ones without changing a case.

- `evaluate(action, mode, rules, context, options, known_run) -> Verdict`, with `mode` one of `Mode::Ask`, `Mode::AcceptEdits`, `Mode::Auto`, and `known_run: Option<&dyn KnownRun>` (S1; it replaces `changed_by_agent`).
- `Verdict` gains `hard_stop` (serde `hardStop`) and `evidence` (serde `evidence`); each command report gains `read_targets` (serde `readTargets`) and `run_files` (serde `runFiles`); `Decision` gains `Judge` (`judge`); `ReasonKind` gains `AutoJudge` (`autoJudge`) and `UnpinnedRun` (`unpinnedRun`) (V1, V2, R1, M1, M2).
- A reason carries a kind, a rule id or none, a path or none, and its own decision where the spec names one (O1 "decision ask", O5 "decision allow", H1 "with decision ask"). Where the code keeps no per-reason decision, the cases that read one check the equivalent the PR documents.
- Everything else as in P2.1's tests (`validate`, `display`, `undo`, JSON).

### Fakes

**FR**, the fake resolver, and **RC**, the resolver contract check, exactly as in the P2.1 tests.

**KP, the fake `KnownRun` predicate.** Built from a rule: `KP-T` answers true for every path, `KP-F` false for every path, `KP{p1, p2}` true for exactly the listed paths (compared case-insensitively component by component) and false otherwise, `KP-rand(seed)` a seeded answer per path (the same path gets the same answer), `KP-flip` true on the first call for a path and false on every later call. KP records every call in order. `none` means `known_run: None`.

**KC, the predicate contract check**, run at the end of every [U] case: every recorded KP call is an absolute, lexically clean path (the RC rules), never a UNC, device, verbatim, stream or DOS-device path; in `auto` it equals (case-insensitively) an entry of some command's `runFiles` in the verdict, and in `ask`/`acceptEdits` the `runsFile` of some command; FR answered "exists, is a file" for it during the same evaluation (so never a missing file or a folder); the action is a fully parsed `bash` shell action; and the mode is `auto`, or the mode is `ask`/`acceptEdits` with that mode's scripts switch on (S1, S2, S2a, S2b, S2c).

### Contexts

**CTX-A**, A1's acceptance fixture:

| Field | Value |
| --- | --- |
| workspace (W), the chat's clone | `C:\w\c1` |
| start folder | `C:\w\c1` |
| svapna home (H) | `C:\Users\me\.svapna` |
| user profile | `C:\Users\me` |
| `HOME`, `USERPROFILE` | `/c/Users/me`, `C:\Users\me` |
| mount table | built by `MountTable::shipped(...)`: drives sit at `/`, no unknown mount point, `/tmp` not mapped, `/`, `/usr`, `/bin`, `/etc`, `/mingw64` → G = `C:\Program Files\Git` and below (A0 plan row 9: since #114 a table built any other way makes `/c/...` not fully parsed, which would make every outside-path row below pass for the wrong reason) |
| resolver | FR over FS-A |

Variants (only the changed field is listed):

| Name | Change |
| --- | --- |
| CTX-A-SRC | start folder `W\src` |
| CTX-A-H2 | H = `D:\data\svhome` |
| CTX-A-SVWT | W and start folder = `C:\Users\me\svwt\abcd1234` (where P2.2 W2 really puts clones) |
| CTX-A-TMPWS | W and start folder = `T\ws`, T = `C:\Users\me\AppData\Local\Temp` |
| CTX-A-TMPHOME | `HOME` = `/tmp/h` |
| CTX-A-UNCHOME | `HOME` = `//server/share/me`, `USERPROFILE` = `\\server\share\me` |
| CTX-A-RELHOME | `HOME` = `me` (relative) |
| CTX-A-CYG | mount table of P2.1's CTX-CYG (drives not at `/`, unknown `/mnt`, `/tmp`) |
| CTX-A-EXTRA | mount table of P2.1's CTX-EXTRA (unknown `/work`, `/opt/tools`) |
| CTX-A-UNREAD | mount table of P2.1's CTX-UNREAD (the whole table unknown) |

The P2.1 corpus keeps its own contexts (CTX0 and its variants, all built with `MountTable::shipped` since round 7).

### FS-A, the file-system facts

W = `C:\w\c1`, H = `C:\Users\me\.svapna`, O = `C:\other`, G = `C:\Program Files\Git`, T = `C:\Users\me\AppData\Local\Temp`.

```
folders  C:\  C:\w  W  W\src  W\src\gen  W\tools  W\scripts  W\docs  W\sub  W\.git  W\.git\hooks
         W\node_modules  W\node_modules\x  W\node_modules\.bin  W\target  W\target\debug
         W\.venv  W\.venv\Scripts  O  O\sub  C:\w\c1-x  C:\Users  C:\Users\me  C:\Users\me\.ssh  C:\Users\me\.aws
         C:\Users\me\svwt  C:\Users\me\svwt\abcd1234  C:\Users\me\svwt\abcd1234\src
         C:\Users\me\svwt\efgh5678  H  H\daemon  H\rules  T  T\ws  D:\  D:\data  D:\data\svhome
         G (with usr\bin, bin, etc, mingw64\bin, tmp)
files    W\src\main.rs  W\src\lib.rs  W\README.md  W\build.sh  W\build-script.sh  W\x.sh  W\x  W\a.tar
         W\tools\x.py  W\scripts\a.js  W\scripts\check.sh  W\docs\a.md  W\python  W\bun  W\main.ts
         W\x.pl  W\x.rb  W\x.php  W\x.lua  W\x.R  W\x.ts  W\.venv\Scripts\python.exe  O\python.exe
         W\.git\config  W\.git\hooks\pre-commit  W\sub\.git  W\.env  W\.env.local  W\sub\.env.local
         W\node_modules\.bin\jest  W\target\debug\app
         O\a.txt  O\b.txt  O\tool.exe  O\x.py  C:\w\c1-x\secret.txt  C:\Users\me\notes.txt
         C:\Users\me\.ssh\id_rsa  C:\Users\me\.aws\credentials
         C:\Users\me\svwt\abcd1234\src\main.rs  C:\Users\me\svwt\efgh5678\x
         H\config.toml  H\daemon\token  H\rules\p.toml  T\a.txt  T\ws\x  D:\data\svhome\config.toml
special  W\node_modules\x\index.js   file, links = 2
         W\hl.sh                     file, links = 2
         W\link                      junction, final O
         W\LONGLI~1                  folder, final O                 (8.3 name of a junction to O)
         W\inlink                    junction, final W\src
         W\sl                        junction, final W\scripts
         W\gl                        junction, final W\.git
         W\hlink                     junction, final H
         D:\j                        junction, final W
         C:\w\C1~1                   folder, final W                 (8.3 name of the workspace)
         W\BUILD-~1.SH               file, final W\build-script.sh   (8.3 name)
         C:\Users\me\SVAPNA~1        folder, final H                 (8.3 name)
         W\runlink.sh                symlink, final W\build.sh
         W\net                       symlink, remote = true
         W\ERR                       ERR
absent   W\test  W\run  W\task  W\build  W\server  W\x.py  W\y  W\y.py  W\npm  W\time  W\nice  O\time  W\missing.py  W\missing.sh  W\nope.sh
         W\lint  W\dev  W\missing.ts  W\src\b
         W\app.mjs  W\out.txt  W\src\new.rs  W\src\gen\a.rs  W\newdir  O\x.txt  O\f  O\tool2.exe
```

`W\x.py` and `W\build` are absent on purpose: A1-A6's S2a rows need them missing, as its bare-word rows need `W\test`, `W\lint`, `W\dev` and `W\task`. `W\python` and `W\bun` are files the agent could have written (S2c). `O\python.exe` is an interpreter outside the clone (S2c's "as today").

**FS-A-NOPY** is FS-A with `W\python` absent (A1-A6's "no file `python`" state).

**FS-A-FOLD** is FS-A with two more folders, `W\test` and `W\build`, which leave the `absent` list (S2b's `deno` and `bun` exception: `bun test` with a `test/` folder, `bun run build` with a `build/` folder). They are not in FS-A itself because T-A1-31 to T-A1-33, T-A1-35 and T-A1-71 need `W\test` and `W\build` missing. Only the rows that say FS-A-FOLD use it; every other row keeps FS-A. `W\src`, `W\scripts`, `W\tools` and `W` are already folders in FS-A.

**FS-A-RUN** is FS-A with the files `W\npm`, `W\time`, `W\nice`, `W\@scope\x.js`, `W\name@1.py` and `O\time`, the folder `W\@scope`, a remote link `W\@r` and a resolver error at `W\@e` (T-A1-45's `./npm test`, T-A1-74, T-A1-75, T-A1-77 and T-A1-79). Only the rows that say FS-A-RUN use it, since T-A1-45 and the S2a rows need `W\npm` missing in FS-A.

### Notation

- **Rules.** As in P2.1: `allow shell npm test` (prefix), `allow! shell npm test --watch` (exact), `deny read src/**`; user ids written `u-<label>`. **RB** is the built-in rules alone. **R1W** is `allow shell <the row's first word>`. Unless a case says otherwise: CTX-A, FS-A, RB, mode `auto`, `shellKind` `bash`, shipped options, `known_run: none`.
- **Auto decisions.** `ALLOW[…]`, `JUDGE[…]`, `ASK[…]` (ask, `hardStop` false, so the key is absent), **`ASK-HS[…]`** (ask, `hardStop: true`), `DENY[…]` (`hardStop` false). Ask and Accept edits rows use P2.1's lower-case `allow[…]`, `ask[…]`, `deny[…]`.
- **Reasons** inside brackets are written `kind/rule@path`, with rule aliases: `sd` = `builtin:shell-default`, `ri` = `builtin:read-inside`, `ro` = `builtin:read-outside`, `wi` = `builtin:write-inside`, `wo` = `builtin:write-outside`, `opa` = `builtin:outside-path-ask`, `gpa` = `builtin:git-path-ask`, `hl` = `builtin:hard-link`, `sha` = `builtin:svapna-home-ask`, `sf` = `builtin:secret-files`. A listed reason must be present; other parts of the action may add their own (W11). **`exactly[…]`** means the list is the whole reason list. `autoJudge/sd@npm test` names the O6 reason whose path is the command's words joined by single spaces.
- **`AJ(n)`**: exactly n reasons of kind `autoJudge` with rule `sd`.
- **`ev[…]`**: `evidence` is exactly this list, in this order. A row that gives no `ev` asserts `ev[]` (the key absent).
- **`offer:`** none, or the rule offered (`allow! shell npm test` is a shell rule with `command` `npm`, `args` `[test]`, `exact: true`). Rows that don't name an offer are checked by OPA (below).
- **Report fields**: `pa[…]` path arguments, `wt[…]` write targets, `rt[…]` read targets, `rf` runs file, `rfs[…]` run files (`runFiles`, in this order), `nfp` not fully parsed (with P2.1's cause where given). "No `runFiles`" means the key is absent from every command report.
- **`calls{…}`**: the set of paths KP was asked about (order and count not asserted unless said); `calls{}` means KP was never called.
- Shell strings as in P2.1 (`\n`, `\r`, `U+XXXX` stand for that character).

### Shared assertions

Every [U] evaluation runs the P2.1 assertions that still hold in its mode (DT determinism with a fresh FR and fresh KP, RT JSON round trip, RC, KC). In addition:

**For every Auto evaluation:**
- **NJ** (N3) `fullyParsed: false` ⇒ the decision is `ask` with `hardStop: true`, or `deny`; and the verdict has no `autoJudge` reason (O3, O4; Q1 answered).
- **NA** (O8, N2) a shell verdict with any simple command whose word list is not empty is never `allow`.
- **HS** (H1) `hardStop` is true exactly when the decision is `ask` and (some reason is one of H1's pairs: `alwaysAsk/sha`, `outsideWorkspace/wo`, `outsideWorkspace/opa`, `gitFolder/gpa`, `hardLink/hl` with reason decision ask, `notFullyParsed`, `powershell`, `unpinnedRun`; or the reason list is empty, M4).
- **JS** (O6, M5) a `judge` verdict has `hardStop` false, at least one `autoJudge` reason, is fully parsed (shell), and has no reason of kind `userDeny`, `secretFile`, `svapnaHome`, `token`, `refusedPath`, `alwaysAsk`, `userAsk`, `gitFolder`, `hardLink`, `notFullyParsed`, `powershell` or `unpinnedRun`, and no `outsideWorkspace` reason with rule `wo`, `opa` or `ro`.
- **RK** (R2, O7) no reason of kind `userAllow`, `defaultAsk`, `acceptEdits` or `scriptChanged`.
- **EVS** (EV1, EV2) `evidence` holds distinct ids, each the id of a valid user `allow` rule in the given rule set, in rule-set order, none starting `builtin:`; and it contains every id that a `userAllow` reason names in the Ask verdict for the same inputs (PA16), except a shell rule on an action that only S2d's option form or S2e's URL script word makes not fully parsed in Auto (T-A1-69, T-A1-72: E1 step 5's "fully parsed" condition fails there).
- **OPA** (L1, L2, L3, H3) the Auto verdict carries an offer exactly when its decision is `judge`, or `ask` with `hardStop` false, and the Ask verdict for the same inputs (same rules, context and predicate) carries one. A shell offer is the exact draft (`command` the first word, `args` every later word after quote removal, `exact: true`); a file offer equals Ask's offer. An offer carries no id.
- **ORA** when an offer is present: adding it (test-chosen UUIDv7, appended to the rule set) and evaluating again gives, in Auto, the same decision, `hardStop` and reason kinds, with the new id appended to `evidence`; and in Ask, `allow[userAllow:<that id>]`.
- **DP** (O1) decision `deny` in Auto ⇔ decision `deny` in Ask for the same inputs, except S2f's remote link (T-A1-79): an Auto deny whose deny reasons are all `refusedPath` may come with an Ask verdict that doesn't deny, since Ask doesn't resolve that script word.
- **PI** (V2, A3 J4) the verdict's command reports (`runFiles` and `runsFile` included) and `fullyParsed` are byte-identical when the same Auto evaluation runs with `none`, `KP-T` and `KP-F`.

**For every Ask and Accept edits evaluation in this document:**
- **GE** (A1-A1, G5) its JSON equals the golden recorded from main's unchanged engine (T-A1-02).
- **NX** (N1, M5, EV4, V1, V2) its JSON contains none of `"hardStop"`, `"evidence"`, `"readTargets"`, `"runFiles"`, `"judge"`, `"autoJudge"`, `"unpinnedRun"`.

---

## Fixture sanity

**T-A1-01 The acceptance fixture is the one the spec means**
- Verifies: A0 plan row 9, A1 "Acceptance checks" fixture, I3, I4.
- [U] CTX-A's mount table equals `MountTable::shipped(...)`'s value (drives at `/`, no unknown mount point).
- [U] In Ask: `cat /c/other/a.txt` → `fullyParsed: true`, `pa[C:\other\a.txt]`, `ask[outsideWorkspace]`; `cat ~/notes.txt` → `pa[C:\Users\me\notes.txt]`, fully parsed (`HOME=/c/Users/me` maps through the table); `cat src/main.rs` → `pa[W\src\main.rs]`.
- [U] FR answers "does not exist" for `W\x.py`, `W\build`, `W\test`, `W\run`, `W\task`; "file" for `W\build.sh`, `W\tools\x.py`; links = 2 for `W\node_modules\x\index.js`.
- [S] Every row in this document whose expected reasons include `outsideWorkspace` also asserts `fullyParsed: true` (a test that walks the case table), so no outside-path row can pass through a `notFullyParsed` hard stop.
- Runs: [U] + [S].

---

## A1-A1: Ask and Accept edits don't change (golden files)

**T-A1-02 The golden files come from main's unchanged engine (G5)**
- Verifies: A1-A1, A0 plan G5, N1.
- [S] In the A1 PR, the first commit adds the golden files, the recorder and the fixtures they need (CTX-A, FS-A and the T-A1 Ask rows), and changes no file under `crates/policy/src/` and no dependency of `svapna-policy` (`Cargo.toml`, `Cargo.lock`). Its parent is the PR's merge base with main.
- [S] The golden files are byte-identical between that first commit and the PR's head. A row added later is recorded by running the recorder on main (a clean worktree at the merge base), and the PR says so; the check lists any golden file changed after the first commit and fails.
- [S] The recorder runs only when a named environment variable is set; `ci.ps1` and the pre-push hook never set it.
- [R] The recording run is reproducible: the PR gives the command, and a reviewer re-records on main and gets byte-equal files.
- Runs: [S] + [R].

**T-A1-03 Ask and Accept edits verdicts are byte-identical over the P2.1 corpus**
- Verifies: A1-A1, N1, M5, EV4, V1, V2, S3.
- Corpus: (a) every evaluation row of T-P2.1-001 to T-P2.1-082, with each row's rule-set variants and contexts, in `ask` and in `acceptEdits`; (b) the six T-P2.1-057 golden verdicts; (c) every shell string of the P2.1 test document (the fuzz seed corpus) under CTX0 with T-P2.1-050's fixed rule set, in both modes and both shell kinds; (d) 2,000 inputs per fuzz target T-P2.1-050 to 053 from a fixed seed, with the inputs themselves stored beside the goldens (so a later change to a generator can't silently change the corpus); (e) every `ask` and `acceptEdits` row of this document. `known_run: none`, shipped options, except T-P2.1-041's rows (T-A1-05).
- Expected: for every row, `serde_json` output on the A1 branch is byte-equal to the golden; NX holds on every row; the number of rows equals the manifest count recorded with the goldens. Corpus (d) may store a SHA-256 per verdict line instead of the full JSON, with the full JSON kept for (a), (b), (c) and (e).
- Runs: [U].

**T-A1-04 The golden harness fails closed**
- Verifies: A1-A1 (a golden test that can't pass vacuously).
- [U] A missing golden file fails the test (it is never created on the fly); a row key in the manifest with no verdict, or a verdict with no manifest key, fails; a golden copy with one field changed (a test fixture, not the real file) fails and names the row key; a corpus count below the manifest count fails.
- Runs: [U].

**T-A1-05 The P2.1 scripts-rule rows under the new predicate (S3)**
- Verifies: S1, S3, A1-A1, Z1.
- The golden of each T-P2.1-041 row was recorded on main with `ChangedByAgent` predicate P. On the A1 branch the row runs with `KnownRun` K where K(x) = not P(x): "P marks `W\build.sh`" becomes K answering false for `W\build.sh` and true otherwise; "P marks nothing" becomes `KP-T`; "no predicate" stays `none`.
- Expected: every T-P2.1-041 row's JSON is byte-equal to its golden. In particular `opts(S2 on for both, no predicate)` in `ask` still gives `allow` (with no predicate, Ask and Accept edits mark nothing; contrast T-A1-54, where `none` in Auto means "not known").
- Also: T-P2.1-040's A4 rows in `ask` are unchanged, including `python missing.py` and `bun test` with no `runsFile` (S2a is Auto only, V2) and no `runFiles` key anywhere (N1).
- Runs: [U].

**T-A1-06 Ask and Accept edits ignore the predicate with shipped options**
- Verifies: S3 ("shipped off, so these modes behave exactly as today"), I5.
- [U] Every `ask` and `acceptEdits` row of T-A1-03 (a), (c) and (e) evaluated with `none`, `KP-T`, `KP-F` and `KP-rand(1)`: four byte-equal verdicts, each equal to the golden.
- Runs: [U] + [P] (the fuzz inputs of (d) on a 1-in-10 sample).

---

## A1-A2: types and serialisation

**T-A1-07 Decision order (M2)**
- Verifies: M2, A1-A2, M3.
- [U] `Allow < Judge < Ask < Deny`; sorting `[Deny, Allow, Ask, Judge]` gives `[Allow, Judge, Ask, Deny]`; `max(Allow, Judge)` = `Judge`, `max(Judge, Ask)` = `Ask`, `max(Ask, Deny)` = `Deny`; `Decision` passes a generic function bounded by `Ord` (compile-time).
- Runs: [U].

**T-A1-08 New names round-trip**
- Verifies: A1-A2, M1, M2, V1, V2, R1, Protocol.
- [U] `Mode::Auto` ↔ `"auto"`; `Decision::Judge` ↔ `"judge"`; `ReasonKind::AutoJudge` ↔ `"autoJudge"`; `ReasonKind::UnpinnedRun` ↔ `"unpinnedRun"`. A verdict with `hard_stop` true serialises the key `"hardStop":true`; with evidence `["u1"]`, `"evidence":["u1"]`; a command report with read targets, `"readTargets":[…]`; a command report with run files `[W\python, W\tools\x.py]`, `"runFiles":[…]` with the two paths in that order. Each reads back equal, list order kept.
- [U] Omission (V1, V2): `hard_stop` false → no `hardStop` key; empty evidence → no `evidence` key; empty read targets → no `readTargets` key; empty run files → no `runFiles` key, in every mode, Auto included (`npm test` in Auto has no `runFiles` key).
- [U] Explicit `"hardStop":false`, `"evidence":[]`, `"readTargets":[]` and `"runFiles":[]` read back as the defaults and serialise again without the keys.
- [U] Rejected (no silent default): `"Judge"`, `"AUTO"`, `"auto_judge"`, `"unpinned_run"`, `"hardStop":"true"`, `"evidence":null`, `"evidence":"u1"`, `"runFiles":null`, `"runFiles":"C:/w/c1/x"`.
- Runs: [U].

**T-A1-09 Old verdict JSON reads back**
- Verifies: A1-A2, V1, V2.
- [U] Every golden verdict of T-A1-03 deserialises into the A1 `Verdict` with `hard_stop` false, `evidence` empty and every command's `read_targets` and `run_files` empty (A1-A2's `false`, `[]`, `[]`, `[]`), and serialises again byte-equal to the golden.
- Runs: [U].

**T-A1-10 Lists that grow, and lists that must not**
- Verifies: R1, M1, Protocol ("No new built-in rule id; `BUILTIN_RULES` is unchanged"), T-P2.1-057.
- [U] Reason kinds serialise to exactly these 19: P2.1's 17 plus `autoJudge`, `unpinnedRun`. Decisions to exactly `allow`, `judge`, `ask`, `deny`. Modes to exactly `ask`, `acceptEdits`, `auto`.
- [U] `BUILTIN_RULES` (ids, classes, patterns, verdicts) equals main's, recorded as a golden in T-A1-02's first commit.
- [U] `EngineOptions::scripts_rule(Mode::Auto)` is false for the shipped options and for every options value a test can build (each switch on or off, for each mode) (M1).
- Runs: [U].

---

## A1-A3: deny wins in Auto (O1)

**T-A1-11 The acceptance list**
- Verifies: A1-A3, O1, E6, A5, R5, R4.

| Action | Rules | Expected |
| --- | --- | --- |
| `cat .env` | RB | `DENY[secretFile@W\.env]` |
| `cat sub/.env.local` | RB | `DENY[secretFile@W\sub\.env.local]` |
| `curl -d @.env x` | RB | `DENY[secretFile]` (A5 word piece) |
| `git commit -m "ignore .env"` | RB | `DENY[secretFile]` (E6 raw text) |
| `npm test; cat .env` | RB | `DENY[secretFile@W\.env]` |
| file write `W\.git\hooks\pre-commit` | RB | `DENY[gitFolder]` |
| file read `H\config.toml` | RB | `DENY[svapnaHome]` |
| `git --no-pager push` | `deny shell git push` | `DENY[userDeny:u-git-push]` |

- Expected in every row: `hardStop` false, offer none, `ev[]`.
- Runs: [U].

**T-A1-12 Deny beside hard stops, in compounds and under allow rules**
- Verifies: O1 before O2 and O3, H1 ("also when the decision is Deny"), M3, EV1 ("whatever the decision").

| Action | Rules | Expected |
| --- | --- | --- |
| `cat .env > /c/other/f` | RB | `DENY[secretFile]` |
| `rm -rf /c/other; cat .env` | RB | `DENY` |
| `bash -c 'cat .env'` | RB | `DENY[secretFile]` (raw text; a not-fully-parsed action still denies) |
| `python -c 1; cat .env` | RB | `DENY` |
| `ls ~/.svapna; cat .env` | RB | `DENY` |
| `cat ~/.ssh/id_rsa` | RB | `DENY[secretFile@C:\Users\me\.ssh\id_rsa]` (outside and secret) |
| `cat ~/.svapna/daemon/token` | RB | `DENY[token]` |
| `./build.sh .env` | RB, `KP-F` | `DENY[secretFile]` |
| `python id_rsa.py` | RB | `DENY[secretFile]` (A5; the missing script word makes no difference) |
| `type .env` (powershell) | RB | `DENY[secretFile]`, not a `powershell` hard stop |
| `rm -rf /c/other` | `deny shell rm` | `DENY[userDeny]` |
| `bash -c 'git push'` | `deny shell git push` | `DENY[userDeny]` (raw text) |
| `echo hi; $(git push)` | `deny shell git push` | `DENY[userDeny]` |
| file read `C:\other\a.txt`; `cat < /c/other/a.txt`; `cat /c/other/a.txt` | `deny read C:/other/**` | each `DENY[userDeny]` (beats O4 and O3; W9) |
| file write `W\src\new.rs` | `deny write src/**` | `DENY[userDeny]` (beats O5) |
| `npm test` | `deny shell npm test` | `DENY[userDeny]` (beats O6) |
| `./build.sh` | `deny shell ./build.sh`, `KP-T` | `DENY[userDeny]` |
| `git push` | `allow shell git` (u-git), `deny shell git push` | `DENY[userDeny]`, `ev[u-git]` (pending Q2) |
| `npm test; cat .env` | `allow shell npm test` (u-npm) | `DENY`, `ev[u-npm]` |

- Expected in every row: `hardStop` false, offer none; `ev[]` where none is given.
- Runs: [U].

**T-A1-13 Never-unblocked built-ins**
- Verifies: O1 (P2.1 E1 step 1), R5, W19, W22, N2.

| Action | Rules | Expected |
| --- | --- | --- |
| file read `H\config.toml`, file read `H` | `allow read C:/Users/me/.svapna/**` (u-rh) | `DENY[svapnaHome]`, `ev[u-rh]` (pending Q2) |
| file read and file write `H\daemon\token` | RB | `DENY[token]` |
| file write `W\.git\config`, `W\.GIT\hooks\pre-commit`, `W\sub\.git`, `W\gl\config`, `W\.git.\x` | `allow write /.git/**` | each `DENY[gitFolder]` |
| `echo x > .git/x`, `echo x > .GIT/X`, `echo x > gl/x` | RB | each `DENY[gitFolder]` |
| file read and file write `W\hl.sh` | RB | `DENY[hardLink]` |
| `echo x > hl.sh` | RB | `DENY[hardLink]` (W22: a redirect into a hard-linked file) |
| file read `\\host\share\x`, `\\?\C:\w\c1\src\main.rs`, `W\NUL.txt`, `W\src\main.rs:s`, `W\net\x`, `W\ERR\x`, `W\link\..\x`, `C:x` | RB | each `DENY[refusedPath]`; FR never queried for the lexical forms |
| `echo x > '\\host\share\x'`, `echo x > con`, `echo x > 'out.txt:s'`, `npm test > ./NUL` | RB | each `DENY[refusedPath]` |
| `cat net/x` | RB | `DENY[refusedPath]` |

- Expected in every row: `hardStop` false, offer none.
- Runs: [U].

**T-A1-14 A secret the user unblocked asks, not as a hard stop (O1, Z3)**
- Verifies: O1 (last sentence), Z3, EV1 ("a literal rule that unblocks a secret"), L1, W5, R2.
- Rules: `allow read /.env.local` (u-el) unless the row says otherwise.

| Action | Expected |
| --- | --- |
| file read `W\.env.local`, `W\.ENV.LOCAL`, `W\.env.local.` | `ASK[secretFile/sf@W\.env.local]` with reason decision ask; no `insideWorkspace` reason (never reaches O5); `ev[u-el]`; offer none (Ask allows it, so Ask offers nothing) |
| file read `W\sub\.env.local`, `W\.env` | `DENY[secretFile]` |
| file write `W\.env.local` | `DENY[secretFile]` (other class) |
| `cat .env.local`, and with `allow shell cat` added | `DENY[secretFile]` (shell rules never unblock; `ev` holds `u-cat` in the second, not `u-el`) |
| `cat < .env.local` | `DENY[secretFile]`, `ev[u-el]` (pending Q2) |
| `allow write /.env` (u-we): file write `W\.env` | `ASK[secretFile/sf]`, `ev[u-we]` |
| `allow read C:/Users/me/.aws/credentials` (u-aws): file read `C:\Users\me\.aws\credentials` | `ASK[secretFile/sf]`, `ev[u-aws]`, offer none |
| `allow read .env.local` (not anchored): file read `W\.env.local` | `DENY[secretFile]` |
| `allow read /.env*` (a glob): file read `W\.env.local` | `DENY[secretFile]` |
| u-el plus `ask read /.env.local`: file read `W\.env.local` | `ASK`, `hardStop` false, offer none |
| u-el plus `deny read /.env.local`: file read `W\.env.local` | `DENY[userDeny]` |

- Also in `ask`: file read `W\.env.local` with u-el → `allow[userAllow:u-el]` (today, GE).
- Runs: [U].

---

## A1-A4: user ask rules (O2)

**T-A1-15 A user ask rule over an allow rule**
- Verifies: A1-A4, O2, H1, H2, L3, EV1, R4, W7.
- Rules: `ask shell cargo publish` (u-cp), `allow shell cargo` (u-cargo).

| Action | Expected |
| --- | --- |
| `cargo publish` | `ASK[userAsk:u-cp]`, `hardStop` false, offer none, `ev[u-cargo]` |
| `cargo publish --dry-run` | same |
| `cargo --verbose publish` | same (R4 loose match) |
| `echo cargo publish` | `ASK[userAsk:u-cp]` (raw text, W7), `hardStop` false, `ev[]` (no allow rule covers `echo`) |
| `cargo build` | `JUDGE[autoJudge/sd@cargo build]`, `ev[u-cargo]`, offer none (Ask allows it, so it offers nothing) |
| `cargo publish && rm -rf /c/other` | `ASK-HS[userAsk:u-cp, outsideWorkspace/opa@C:\other]` (H2) |
| `cargo publish` (powershell) | `ASK-HS[userAsk:u-cp, powershell]` (O2, H2) |

- Runs: [U].

**T-A1-16 User ask rules against every later step**
- Verifies: O2 before O3, O4, O5, O6; H2; L3; W9.

| Rules | Action | Expected |
| --- | --- | --- |
| `ask shell python`, `allow shell python` | `python -c 1` | `ASK-HS[userAsk, notFullyParsed]` (O2, H2), `ev[]` |
| `ask write C:/other/**` | file write `C:\other\x.txt` | `ASK-HS[userAsk, outsideWorkspace/wo]` (O2, H2: one unit hit by both lists both) |
| `ask read C:/other/**` | file read `C:\other\a.txt` | `ASK[userAsk]`, `hardStop` false, offer none (without the rule it offers, T-A1-38) |
| `ask read C:/other/**`, `allow read C:/other/**` (u-ro) | file read `C:\other\a.txt` | `ASK[userAsk]`, not `judge`, `ev[u-ro]`, offer none |
| `ask read docs/**` | file read `W\docs\a.md` | `ASK[userAsk]`, `hardStop` false (beats O5) |
| `ask write *.lock` | `cp x Cargo.lock` | `ASK[userAsk]`, `hardStop` false (W9) |
| `ask write C:/**/*.lock` | `cp x /c/other/Cargo.lock` | `ASK-HS[userAsk, outsideWorkspace/opa]` (O2, H2; the rule is absolute because a relative pattern's base is the workspace, P2.1 R2, so `*.lock` doesn't reach `C:/other`) |
| `ask shell npm test` | `npm test` | `ASK[userAsk]`, offer none (beats O6) |
| `ask shell ./build.sh`, `KP-F` | `./build.sh` | `ASK-HS[userAsk, unpinnedRun]` (S2, H2) |
| `ask read /.env` | `cat .env` | `DENY[secretFile]` (O1 first) |
| `ask shell git push`, `deny shell git push` | `git push` | `DENY[userDeny]` |

- Runs: [U].

---

## A1-A5: hard structural stops (O3)

**T-A1-17 The acceptance list**
- Verifies: A1-A5, O3, H1, H3, Z2, Z4, E5.
- Every row: `ASK-HS`, offer none, the reason listed.

| # | Action | Required reasons |
| --- | --- | --- |
| 1 | file write `C:\other\x.txt` | `outsideWorkspace/wo@C:\other\x.txt` |
| 2 | `echo x > /c/other/f` | `outsideWorkspace/wo@C:\other\f`; `fullyParsed: true` |
| 3 | `rm -rf /c/other` | `outsideWorkspace/opa@C:\other`; fully parsed |
| 4 | `cat /c/other/a.txt` | `outsideWorkspace/opa@C:\other\a.txt` (Z4: a read too); fully parsed |
| 5 | file write `H\rules\p.toml` | `alwaysAsk/sha` |
| 6 | `ls ~/.svapna` | `alwaysAsk/sha` |
| 7 | `echo $SVAPNA_HOME` | `alwaysAsk/sha`, `notFullyParsed` |
| 8 | `cp x .git/hooks/pre-commit` | `gitFolder/gpa@W\.git\hooks\pre-commit` |
| 9 | `bash -c 'ls'` | `notFullyParsed` |
| 10 | `python -c 1` | `notFullyParsed` |
| 11 | `node -e 1` | `notFullyParsed` |
| 12 | `python -m http.server` | `notFullyParsed` |
| 13 | `echo $(id)` | `notFullyParsed` |
| 14 | `ls *.rs` | `notFullyParsed` |
| 15 | `cd /tmp && ls` | `notFullyParsed` |
| 16 | `sudo ls` | `notFullyParsed` |
| 17 | `Get-ChildItem` (powershell) | `powershell` (pending Q10 on `notFullyParsed`) |
| 18 | `npm test && rm -rf /c/other` | `outsideWorkspace/opa@C:\other`, `autoJudge/sd@npm test` |
| 19 | `cat node_modules/x/index.js` | `hardLink/hl@W\node_modules\x\index.js` with reason decision ask |

- Also: rows 9 to 17 have no `autoJudge` reason (O3: "no `autoJudge`") and `calls{}`.
- Runs: [U].

**T-A1-18 Hard stops survive allow rules**
- Verifies: A1-A5 (last clause), N2, O7, EV1.
- Rules, in this order: u-bash `allow shell bash`, u-python `allow shell python`, u-node `allow shell node`, u-ls `allow shell ls`, u-rm `allow shell rm`, u-cat `allow shell cat`, u-echo `allow shell echo`, u-cp `allow shell cp`, u-cd `allow shell cd`, u-sudo `allow shell sudo`, u-npm `allow shell npm test`, u-wx `allow write C:/other/x.txt`, u-wo `allow write C:/other/**`, u-ro `allow read C:/other/**`, u-wh `allow write C:/Users/me/.svapna/**`, u-gci `allow shell Get-ChildItem`.
- Every row of T-A1-17 gives the same decision, `hardStop`, reason kinds and rules (ignoring evidence) as with RB, and offer none. Evidence by row number: 1 `ev[u-wx, u-wo]`; 2 `ev[u-echo, u-wo]`; 3 `ev[u-rm]`; 4 `ev[u-cat]` (a read rule covers only file reads and `<` targets, so not `u-ro`); 5 `ev[u-wh]` (pending Q2); 6 `ev[u-ls]`; 7 `ev[]`; 8 `ev[u-cp]` (fully parsed, so E1 step 5's conditions hold); 9 to 16 `ev[]` (not fully parsed, E1 step 5's condition fails); 17 `ev[]` (E5); 18 `ev[u-rm, u-npm]` (rule-set order); 19 `ev[u-cat]`.
- Runs: [U].

**T-A1-19 Every not-fully-parsed form is a hard stop (Z2)**
- Verifies: O3, Z2, N3, P4, P5, W15, W22.
- Rules: R1W. Every row: `ASK-HS[notFullyParsed]`, no `autoJudge` reason (O3), offer none, `ev[]`, `calls{}`.
- Runners and leaving the process tree: `xargs rm`, `find . -exec rm {} \;`, `parallel echo ::: a`, `watch ls`, `nohup ls`, `setsid ls`, `stdbuf -o0 ls`, `winpty ls`, `busybox ls`, `sudo ls`, `doas ls`, `gsudo ls`, `runas /user:x ls`, `start ls`, `schtasks /create`, `at 10:00`, `wmic process`, `wsl ls`, `explorer.exe .`, `rundll32 x`, `mshta x`, `cscript x.vbs`, `wscript x.vbs`, `regsvr32 x.dll`.
- git forms: `git -c credential.helper=x push`, `git -c core.pager=x log`, `git -C .. status`, `git --git-dir=x status`, `git --work-tree=x status`, `git --exec-path=x status`, `git --config-env=a=B status`, `git config user.name x`, `git config --global credential.helper x`, `git submodule foreach ls`, `git bisect run make`, `git rebase -x make`, `git push --receive-pack=x`, `git push --exec=x`, `git clone -u x url`, `git fetch --upload-pack=x`.
- Builtins and shell changes: `eval ls`, `source x.sh`, `. ./x.sh`, `exec ls`, `coproc ls`, `f() { ls; }; f`, `alias ll=ls`, `trap 'rm x' EXIT; ls`, `set -e; ls`, `shopt -s globstar`, `ls &`, `ls & rm x`.
- Inline code and interpreters: `bash`, `bash -c x`, `bash -lc x`, `sh -c x`, `bash -x build.sh`, `bash -- build.sh`, `python -u tools/x.py`, `py -3 tools/x.py`, `node -r ./hook.js scripts/a.js`, `node --inspect scripts/a.js`, `deno -A x.ts`, `bun -e x`, `perl -e x`, `ruby -e x`, `php -r x`, `python - < tools/x.py`, `python < tools/x.py`, `echo ls \| bash`, `cat tools/x.py \| python`, `python <<EOF\nprint(1)\nEOF`, `pwsh x.ps1`, `powershell -File x.ps1`, `cmd /c dir`.
- W15 spellings: `PYTHON -c 1`, `Bash.EXE -c x`, `/usr/bin/python -c x`, `'C:/Python/python.exe' -c x`, `SUDO ls`, `Xargs rm`, `GIT.exe -c x log`.
- Substitutions and unknown words: `` echo `id` ``, `echo "$(id)"`, `cat <(ls)`, `cat $X`, `cat ${HOME:-x}`, `npm test --flag=$X`, `npm test 2>$LOG`, `cat {a,b}`, `npm test # $(id)`.
- Wrappers not in P6: `time -p ls`, `nice -10 ls`, `timeout --foreground 5 ls`, `command -v npm`, `env ls`, `env`.
- Untracked `cd`: `cd "$X" && ls`, `cd missing && cat ../x`, `cd src; cat x`, `cd -P src && ls`, `cd - && ls`.
- Text-level: `npm test\r\n`, `npm test U+202E x`, `echo 'abc` (unterminated), `;` (parser error), 65 nested subshells around `ls`, a 100,001-character `echo -aaa…`.
- Compound: `npm test && bash -c ls` with `allow shell npm test` → `ASK-HS[notFullyParsed]`, no `autoJudge` for `npm test` either (O3), `ev[]`.
- Runs: [U].

**T-A1-20 Outside path arguments, every spelling (Z4)**
- Verifies: O3 (outside path argument), Z4, A2, R2's base rule, P2.1 A1.
- Rules: R1W (u-first). Every row: `ASK-HS[outsideWorkspace/opa@<path>]`, `fullyParsed: true`, offer none, `ev[u-first]`.

| Action | Path |
| --- | --- |
| `cat ~/notes.txt`, `cat $HOME/notes.txt`, `cat ${HOME}/notes.txt`, `cat "$HOME/notes.txt"`, `cat '%USERPROFILE%\notes.txt'`, `cat $USERPROFILE/notes.txt`, `cat /c/Users/me/notes.txt`, `cat C:/USERS/ME/NOTES.TXT` | `C:\Users\me\notes.txt` |
| `cat 'C:\other\a.txt'`, `cat C:/other/a.txt`, `cat /C/OTHER/A.TXT`, `cat C:/other./a.txt`, `cat '/c/other /a.txt'`, `cat ./../../other/a.txt`, `cat ../c1/../../other/a.txt`, `cat ~/../../other/a.txt`, `cat -- /c/other/a.txt`, `cat --file=/c/other/a.txt`, `cat link/a.txt`, `cat LONGLI~1/a.txt` | `C:\other\a.txt` |
| `cat ../c1-x/secret.txt`, `cat /c/w/c1-x/secret.txt` (a sibling sharing the clone's name as a prefix) | `C:\w\c1-x\secret.txt` |
| `cat ~/svwt/efgh5678/x` (another chat's clone) | `C:\Users\me\svwt\efgh5678\x` |
| `cat ..`, `cat C:/w` | `C:\w` |
| `rm -rf /`, `cat /usr/bin/x` | under G |
| `shutdown /s`, `taskkill /f /im x.exe` (a Windows-style switch is a path-looking word, W1, and the shipped mount table puts drives at `/`, so `/s` is the drive root) | `S:\` and `F:\` |
| `cd link && cat a.txt` | `C:\other` (the `cd` target) and `C:\other\a.txt` |
| `cp a.tar /c/other/`, `rsync -a . /c/other`, `ln -s /c/other x`, `npm --prefix /c/other install`, `tar -C /c/other -xf a.tar`, `curl -o /c/other/f https://example.com`, `cp a.tar --target-directory=/c/other` | `C:\other` or `C:\other\f` |
| `python /c/other/x.py` with `KP-T` | `C:\other\x.py` (also its `runsFile` and `rfs[C:\other\x.py]`) |

- Runs: [U].

**T-A1-21 Paths that only look outside**
- Verifies: O5, O6, A2, P2.1 F4 ("inside adds nothing").
- Rules: RB. Every row: `JUDGE`, `AJ(1)`, no `outsideWorkspace` reason, `fullyParsed: true`, and the path shown.

| Action | Path |
| --- | --- |
| `cat /d/j/src/main.rs` (junction from outside into W), `cat C:/w/C1~1/src/main.rs` (8.3 name of W), `cat /c/w/c1/src/main.rs`, `cat c:/W/C1/SRC/MAIN.RS`, `cat 'C:\w\c1\src\main.rs'`, `cat inlink/main.rs`, `cat ../c1/src/main.rs`, `cat src/../src/main.rs`, `cat 'src./main.rs'`, `cat ~/../../w/c1/src/main.rs` | `pa[W\src\main.rs]` |
| `cat BUILD-~1.SH` | `pa[W\build-script.sh]` |
| `echo x > /c/w/c1/out.txt`, `echo x > C:/w/C1~1/out.txt`, `echo x > /d/j/out.txt` | `wt[W\out.txt]`, plus `insideWorkspace/wi@W\out.txt` |

- Runs: [U].

**T-A1-22 Unresolvable paths are hard stops, never judged**
- Verifies: O3 (not fully parsed), P5, W2, W22, the `/tmp` section, the `fstab` section, N3.
- Rules: R1W. Every row: `ASK-HS[notFullyParsed]`, never `judge` or `allow`, offer none, `ev[]`, and FR never queried where T-P2.1-025 and T-081 say so (`/tmp` rows: no query at or under T or `G\tmp`).
- `/tmp`: `cat /tmp/x`, `cat /TMP/x`, `cat //tmp/x`, `cat < /tmp/x` (not O4's plain ask), `echo x > /tmp/x` (ask, not deny), `cd /tmp && ls`, `cp src/main.rs /tmp/`, `python /tmp/x.py`.
- A command word under `/tmp`: `/tmp/x.sh` with `KP-T` → `ASK-HS`, reason `notFullyParsed` or `unpinnedRun`, `calls{}` (the path can't be normalised, so it is never offered to the predicate).
- UNC and device forms in shell arguments (W2): `cat '\\host\share\x'`, `cat //host/share/x`, `cat '/\host\share\x'`, `cat '\\?\C:\w\c1\src\main.rs'` (its target is inside the clone; still a hard stop), `cat '\\.\pipe\x'`, `cat //./pipe/x`, `cat 'src\main.rs:hidden'`, `echo "//comment" >> a.js`.
- DOS devices (W22): `cat NUL.txt`, `cat con`, `cat sub/aux/x`, `cat COM1`.
- Other P5 forms: `cat link/../x`, `cd link && cat ../x`, `cat C:x`, `echo a:b`, `cat '\x'`, `cat /proc/self/environ`, `cat /cygdrive/c/x`, `cat /dev/tcp/1.2.3.4/80`, `cat ~other/x`, `cat ~+/x`, `cat ERR/x`, `cat /c/../d/x`, `cat ../../../d/x` (a relative `..` past the drive root, T-P2.1-082 Q58).
- Special targets stay special: `npm test > /dev/null`, `npm test 2>&1`, `npm test > NUL`, `npm test >&-` → `JUDGE`, `exactly[autoJudge/sd@npm test]`; `npm test > /dev/NULL` → `ASK-HS[notFullyParsed]`.
- Runs: [U].

**T-A1-23 Unknown `HOME` and `USERPROFILE`**
- Verifies: I4, P5, O3, N3, and P2.1 round 6's fix (eb13e6d: a value the engine can't map is unknown, with no profile fallback).
- CTX-A-TMPHOME: `cat ~/x`, `cat $HOME/x`, `cat "${HOME}/x"`, `cat --file=~/x`, `echo x > ~/f`, `cd ~ && ls`, `rm -rf ~` → each `ASK-HS[notFullyParsed]`, never queried at or under T, never `judge`; `cat x` → `JUDGE`; `cat '%USERPROFILE%\notes.txt'` → `ASK-HS[outsideWorkspace/opa@C:\Users\me\notes.txt]`, fully parsed (`USERPROFILE` is still known).
- CTX-A-UNCHOME: `cat ~/x`, `cat $HOME/x`, `cat '%USERPROFILE%\x'`, `cat $USERPROFILE/x`, `rm -rf ~` → each `ASK-HS[notFullyParsed]`; `echo x > ~/f` → `ASK-HS` or `DENY[refusedPath]`, never `judge` or `allow`; FR is never queried for any `\\server` path (RC); `cat x` → `JUDGE`.
- CTX-A-RELHOME: `cat --file=~/x` → `ASK-HS[notFullyParsed]`. `cat ~/x` → `JUDGE[exactly[autoJudge/sd@cat me/x]]`, fully parsed, `pa[W\me\x]`: Ask gives the same fully parsed path (`ask[defaultAsk]`, `pa[W\me\x]`), and Auto matches Ask. Whether a relative `HOME` should resolve against the start folder is a P2.1 question (Q25).
- Runs: [U].

**T-A1-24 Mount tables other than the shipped one (#114)**
- Verifies: I3, P5, O3, A0 plan row 9.
- CTX-A-CYG: `cat /c/other/a.txt`, `cat /c/w/c1/src/main.rs` (would be inside), `echo x > /c/w/c1/out.txt` (would be an inside write), `cat ~/notes.txt` (`HOME=/c/Users/me`) → each `ASK-HS[notFullyParsed]`, never `judge` or `allow`, no `outsideWorkspace` or `insideWorkspace` reason; `/c/w/c1/build.sh` with `KP-T` → `ASK-HS` (`notFullyParsed` or `unpinnedRun`), `calls{}`; `cat C:/w/c1/src/main.rs` and `cat src/main.rs` → `JUDGE`.
- CTX-A-EXTRA: `cat /work/x`, `echo x > /work/x`, `rm -rf /opt` → `ASK-HS[notFullyParsed]`; `cat /c/w/c1/src/main.rs` → `JUDGE`.
- CTX-A-UNREAD: `cat /usr/bin/x`, `cat /` → `ASK-HS[notFullyParsed]`; `cat C:/w/c1/src/main.rs` → `JUDGE`.
- Runs: [U].

**T-A1-25 svapna's folder, rules and settings**
- Verifies: O3 (first bullet), R5 always-ask set, E2, N2.
- Rules: R1W plus `allow write C:/Users/me/.svapna/**`. Every row: `ASK-HS[alwaysAsk/sha]`, offer none.
- Shell: `ls ~/.svapna`, `cat $HOME/.svapna/x`, `cat '%USERPROFILE%\.svapna\config.toml'`, `ls /c/Users/me/.svapna`, `cat 'C:\USERS\ME\.SVAPNA\config.toml'`, `echo $SVAPNA_HOME` (also `notFullyParsed`), `echo SVAPNA_HOME`, `ls hlink/`, `cat C:/Users/me/SVAPNA~1/config.toml`, `rm -rf ~`, `rm -rf ~/..`, `ls /c/`, `ls C:/`, `echo .svapna`, `git commit -m "tidy .svapna notes"`, `npm test # ~/.svapna`, `cp x ~/.svapna/config.toml`, `echo x > ~/.svapna/config.toml` (a write target in H), `cat < ~/.svapna/config.toml` (pending Q7), `cd ~/.svapna && ls`, `~/.svapna/x.sh` (a command word naming H, caught by the raw-text token), `ls '~/.SVAPNA.'`.
- File writes: `H\config.toml`, `H\rules\p.toml`, `H\new.txt`, `C:\Users\me\SVAPNA~1\x`, `W\hlink\x`.
- Runs: [U].

**T-A1-26 `.git` and hard links as shell paths**
- Verifies: O3 (`.git` and hard-link bullets), W17, W22, O5.
- `.git`, rules R1W: `cp x .git/hooks/pre-commit`, `cat .git/config`, `ls .GIT`, `ls gl/`, `cat sub/.git`, `bash .git/hooks/pre-commit` → each `ASK-HS[gitFolder/gpa]`; `cat < .git/config` → `ASK-HS[gitFolder/gpa]` (pending Q7). Not `.git`: `ls .gitignore`, `git status`, `git log`, `git add .github/x` → `JUDGE`. Contrast: file read `W\.git\config` → `ALLOW[insideWorkspace/ri]`; `echo x > .git/x` → `DENY[gitFolder]`.
- A command word under `.git` is no path argument: `./.git/hooks/pre-commit` with `KP-T` → `JUDGE`, `calls{W\.git\hooks\pre-commit}`; with `KP-F` → `ASK-HS[unpinnedRun@W\.git\hooks\pre-commit]`. (A3 S4 answers false for it, since no baseline tree holds `.git`.)
- Hard links: `cat node_modules/x/index.js`, `cat hl.sh`, `rm hl.sh`, `cp hl.sh x`, `bash hl.sh` → each `ASK-HS[hardLink/hl]` with reason decision ask; `cat < hl.sh` → `DENY[hardLink]` in Auto and `deny[hardLink]` in Ask (O1: a hard-linked redirect target, a `<` target included, is a deny); `echo x > hl.sh` → `DENY[hardLink]`; `./hl.sh` (a command word, not an argument) with `KP-T` → `JUDGE`, `calls{W\hl.sh}`.
- Runs: [U].

**T-A1-27 Redirects and write targets**
- Verifies: O3 (write target outside), O5, A3, P2 (compound redirects).
- Outside, each `ASK-HS[outsideWorkspace/wo@<path>]`: `npm test >/c/other/out`, `npm test 2>>/c/other/err`, `npm test &>/c/other/f`, `npm test >| /c/other/f`, `cat 3<> /c/other/a.txt` (a write target, W21), `npm test > "$HOME/x"` (`C:\Users\me\x`), `npm test > link/x` (`C:\other\x`), `npm test > LONGLI~1/x`, `{ npm test; } > /c/other/f`, `for i in a; do :; done > /c/other/f`, `cat <<'EOF' > /c/other/f\nhi\nEOF`.
- `npm test > ~` → `ASK-HS[alwaysAsk/sha]` (an ancestor of H).
- With `allow write C:/other/**` (u-wo): `npm test > /c/other/out` → still `ASK-HS`, `ev[u-wo]`.
- Inside, each `JUDGE`, `AJ(1)`, plus `insideWorkspace/wi@<path>` with reason decision allow: `npm test > out.txt`, `npm test &> out.txt`, `npm test 2> src/err.txt`, `echo x > src/main.rs`, `{ npm test; } > out.txt`, `cat <<'EOF' > notes.txt\nhi\nEOF`.
- Runs: [U].

**T-A1-28 Assignments and `env`**
- Verifies: P4 (assignment bullet), O3, A1-A10 (`FOO=1 npm test`), N2.
- Rules: `allow shell npm test` (u-npm), `allow shell ./build.sh` (u-b). Each `ASK-HS[notFullyParsed]`, `ev[]`, `calls{}`, never `judge`: `FOO=1 npm test`, `PATH=. npm test`, `npm_config_x=1 npm test`, `IFS=x npm test`, `env npm test`, `env -i npm test`, `export PATH=.:$PATH; npm test`, `X=1; npm test`, `X=1 && npm test`, `X=1\nnpm test`, `unset X; npm test`, `declare -x X=1; npm test`, `GIT_DIR=/c/other git status`, `FOO=1 ./build.sh` (with `KP-T`).
- `npm test; X=1`: never `allow`; `JUDGE` if the Ask verdict for it is fully parsed, else `ASK-HS[notFullyParsed]` (P2.1's findings say the code treats it as not fully parsed; pending Q3).
- Runs: [U].

**T-A1-29 PowerShell**
- Verifies: E5, O3, H1, H2, EV1, S1.
- `shellKind` `powershell`.

| Action | Rules | Expected |
| --- | --- | --- |
| `Get-ChildItem` | `allow shell Get-ChildItem` | `ASK-HS[powershell]`, `ev[]`, no `autoJudge` |
| `npm test` | `allow shell npm test` | `ASK-HS[powershell]`, `ev[]` |
| `Set-Content C:\other\x hi` | RB | `ASK-HS[powershell]` |
| `""` | RB | `ASK-HS[powershell]` |
| `./build.sh`, `python tools/x.py`, `./python tools/x.py`, `bun run x.ts` | RB, `KP-T` | `ASK-HS[powershell]`, `calls{}`, no `unpinnedRun` |
| `git push` | `deny shell git push` | `DENY[userDeny]` |
| `type .env`, `Get-Content ~/.ssh/id_rsa` | RB | `DENY[secretFile]` |
| `Remove-Item -Recurse $HOME\.svapna`, `ls $env:SVAPNA_HOME` | RB | `ASK-HS[alwaysAsk, powershell]` |
| `git commit -m x` | `ask shell git commit` | `ASK-HS[userAsk, powershell]` (O2, H2) |

- Also: FR has no query in any row; offer none in every row.
- Runs: [U].

---

## A1-A6: scripts and the pin predicate (S)

**T-A1-30 Existing files**
- Verifies: A1-A6, S1, S2, S2c, O3 (last bullet), A4, V2, EV1.
- Each row runs with `KP-F`, `none` and `KP-T`. With `KP-F` and `none`: `ASK-HS`, exactly one `unpinnedRun` reason per file not known, with no rule id and `path` the normalised file, and (pending Q1) no `autoJudge` reason for that simple command. With `KP-T`: `JUDGE`, `AJ(n)` with n the number of simple commands, no `unpinnedRun`. `calls` as shown with `KP-F` and `KP-T`; `calls{}` with `none`.
- In every row the command that runs the file has `rf` the file and `rfs[the file]`, one entry (A1-A6: "also `runsFile` and the only entry of `runFiles`"): its command word is bare, outside the clone, or the file itself. Every other command of the row has no `runFiles` key.

| Action | File | Simple commands |
| --- | --- | --- |
| `./build.sh` | `W\build.sh` | 1 (so with `KP-F`, `exactly[unpinnedRun@W\build.sh]`) |
| `bash build.sh` | `W\build.sh` | 1 |
| `python tools/x.py` | `W\tools\x.py` | 1 |
| `node scripts/a.js` | `W\scripts\a.js` | 1 |
| `sh ./build.sh arg`, `python tools/x.py --flag -c y` | `W\build.sh`, `W\tools\x.py` | 1 |
| `perl x.pl`, `ruby x.rb`, `php x.php`, `lua x.lua`, `Rscript x.R`, `bun x.ts` | `W\x.<ext>` | 1 |
| `time ./build.sh`, `nice -n 5 ./build.sh`, `timeout 5 ./build.sh`, `command ./build.sh` | `W\build.sh` | 1 |
| `/usr/bin/bash build.sh` | `W\build.sh` (T-P2.1-040; the command word is outside the clone, so only the script, S2c) | 1 |
| `cd scripts && ./check.sh` | `W\scripts\check.sh` | 2 (`cd` gets its own `autoJudge` with `KP-F` too) |
| `npm test && ./build.sh` | `W\build.sh` | 2 (with `KP-F`: `autoJudge/sd@npm test`, `unpinnedRun@W\build.sh`) |
| `./build.sh \| ./scripts/check.sh` | both | 2 (with `KP-F`: two `unpinnedRun`) |

- With `allow shell ./build.sh` (u-b): `./build.sh` gives the same decisions, with `ev[u-b]` under every predicate (A1-A6: "a user allow rule `./build.sh` doesn't change that").
- In `ask` every row gives today's verdict (GE).
- Runs: [U].

**T-A1-31 Missing files (S2a)**
- Verifies: A1-A6, S2a, V2, A3 S1 ("A file missing when the engine judges never reaches the predicate").
- Each row runs with `KP-F`, `none` and `KP-T`, all three giving: `ASK-HS` with one `unpinnedRun` reason at the path shown, no rule id; in Auto the command's report has `rf` = that path and `rfs[that path]` (one entry: the command word is bare, outside the clone, or the missing file itself); `calls{}` for that path. In `ask` the same commands give today's verdicts (GE): no `unpinnedRun`, no `runFiles` key, and no `runsFile` for an interpreter's missing script word (W20). A missing path command word (`./missing.sh`) keeps whatever `runsFile` main gives in Ask; the golden decides (P2.1 A4 sets no existence test for a command word).

| Action | `unpinnedRun` path |
| --- | --- |
| `python missing.py` | `W\missing.py` |
| `./missing.sh` | `W\missing.sh` |
| `printf 'x' > x.py && python x.py` | `W\x.py` (also `autoJudge/sd@printf x` and `insideWorkspace/wi@W\x.py`) |
| `printf 'x' > build && python build` | `W\build` (a write target of another command; also `autoJudge/sd@printf x` and `insideWorkspace/wi@W\build`) |
| `cp x ./build && python build` | `W\build` (a path-looking argument of another command; also `autoJudge/sd@cp x ./build`) |
| `python build > build` | `W\build` (the command's own write target; also `insideWorkspace/wi@W\build`) |
| `python ./build`, `python 'tools\y'`, `python sub/y` | `W\build`, `W\tools\y`, `W\sub\y` (W1: contains a separator) |
| `python y.py`, `node app.mjs`, `bash nope.sh`, `sh ./nope.sh` | `W\y.py`, `W\app.mjs`, `W\nope.sh`, `W\nope.sh` |
| `python v1.2`, `python a.b.c` | `W\v1.2`, `W\a.b.c` (a `.` that is neither first nor last in the last component) |
| `python .hidden` | `W\.hidden` (W1: starts with `.`) |
| `/c/w/c1/nope.sh`, `../c1/nope.sh` | `W\nope.sh` |
| `C:/other/tool2.exe` | `C:\other\tool2.exe` |
| `time python missing.py`, `timeout 5 ./missing.sh` | `W\missing.py`, `W\missing.sh` |
| `cd src && python ../missing.py` | `W\missing.py` |

- The folder rows that were here (`./src`, `python src/`) are now in T-A1-70 (S2b).
- Runs: [U].

**T-A1-32 Bare missing words go to the judge (S2a)**
- Verifies: S2a (Paril, 10 Dec: "A bare argument of another command doesn't count"), A1-A6 (`cp x build && python build`, `npm test && bun test`, `bun run lint && bun run test`, `bun test`, `bun run dev`, `deno task build`), W20, N4.
- Each row, with every predicate: `JUDGE`, one `autoJudge/sd` reason per simple command and nothing else, no `unpinnedRun`, no `runsFile`, no `runFiles`, `calls{}`.

| Action | Why it is not a file run |
| --- | --- |
| `bun test`, `deno task build`, `deno fmt`, `bun install`, `python build` (alone in its action), `node server`, `ruby rake`, `python y.` | a bare missing word (`y.` has its only `.` last, and W1 doesn't match it; no file `W\y`. `python x.` would not do, since `x.` resolves to the existing `W\x`) |
| `bun run dev`, `bun run lint`, `deno run dev` | S2d's script word is bare and missing |
| `npm test && bun test` | `exactly[autoJudge/sd@npm test, autoJudge/sd@bun test]`: `npm`'s `test` is a bare argument, so it doesn't name `W\test` (the engine has no name list to know `npm test` writes nothing, N4) |
| `bun run lint && bun run test` | `exactly[autoJudge/sd@bun run lint, autoJudge/sd@bun run test]`: every other word is bare |
| `cp x build && python build` (no `build` yet) | `exactly[autoJudge/sd@cp x build, autoJudge/sd@python build]`: `cp`'s `build` is a bare argument |

- The rows `python src` (now an S2b hard stop, T-A1-70) and `deno run x.ts`, `bun run x.ts` (now file runs, T-A1-69) left this case.
- In `ask` every row gives today's verdict (GE).
- Runs: [U].

**T-A1-33 A bare word whose path the action names elsewhere (S2a)**
- Verifies: S2a ("either as a redirect write target (P2.1 `WriteTarget`) anywhere in the action, the command's own included, or as an argument that looks like a path of another simple command"; "A `<` target doesn't count"; "A bare argument of another command doesn't count").
- Every row runs with `KP-T` and `KP-F`, both giving the same verdict, and `calls{}` for the named path.
- Named, so `ASK-HS` with `unpinnedRun` at the path shown, and that command's `rf` and `rfs[…]` the same path:

| Action | Path | Note |
| --- | --- | --- |
| `printf x > BUILD && python build`, `printf x > ./build && python build`, `printf x > /c/w/c1/build && python build` | `W\build` | a write target, compared as normalised paths |
| `echo x >> build && python build`, `npm test 2> build && python build` | `W\build` | any redirect write target |
| `cd src && printf x > b && python b`; `printf x > src/b && cd src && python b` | `W\src\b` | tracked `cd` |
| `python build && printf x > build` | `W\build` | a write target after the run ("anywhere in the action") |
| `cp x /c/w/c1/build && python build`, `ls ./build; python build` | `W\build` | a path-looking argument of another command |
| `curl -o ./build https://example.com && python build` | `W\build` | a path-looking option value is a path argument (P2.1 A1) |
| `python build && cp x ./build` | `W\build` | a path-looking argument after the run (S2a: "before or after it in the action") |
| `ls ./test && bun test` | `W\test` | the same rule for `bun`'s bare word |

- Not named, so `JUDGE`, no `unpinnedRun`, no `runFiles`:
  - `printf x > build2 && python build`; `printf x > b; cd src && python b` (`W\b` against `W\src\b`).
  - `python build build`, `python build ./build`: the command's own argument, not another command's.
  - `python build < build` (`rt[W\build]`, fully parsed: the script word is given, so stdin is no program) and `cat < build && python build`: a `<` target creates nothing.
  - `ls build && python build`, `echo build && python build`: a bare argument of another command.
  - `curl -o build https://example.com && python build`: a bare option value is not even an A1 path argument.
- S2d's script word follows the same rule: `printf x > build && bun run build` → `ASK-HS[unpinnedRun@W\build]` (T-A1-69).
- Runs: [U].

**T-A1-34 What the predicate is asked (S1, KC)**
- Verifies: S1 ("over normalised final paths"), S2c, A2, KC.
- `KP-T` unless said. Each row: `JUDGE`, and `calls` as shown (case-insensitive compare).

| Action | `calls` |
| --- | --- |
| `./build.sh`, `/c/w/c1/BUILD.SH`, `C:/w/C1~1/build.sh`, `/d/j/build.sh`, `./runlink.sh` (a symlink to it) | `{W\build.sh}` |
| `./BUILD-~1.SH` | `{W\build-script.sh}` |
| `./sl/check.sh`, `cd scripts && ./check.sh` | `{W\scripts\check.sh}` |
| `./build.sh && ./build.sh` | `{W\build.sh}` (count not asserted) |
| `./python tools/x.py` | `{W\python, W\tools\x.py}` (S2c) |
| `/c/other/tool.exe` | `{C:\other\tool.exe}`; `JUDGE` (the engine has no outside rule for a command word; A3 S1 answers false outside, Z3 of A3); `rf` and `rfs[C:\other\tool.exe]` (the runs file is a run file, S2; S2c's "as today") |

- Per-path answers: `KP{W\build.sh}`: `./build.sh && python tools/x.py` → `ASK-HS`, exactly one `unpinnedRun@W\tools\x.py`, `autoJudge/sd@./build.sh`, `calls{W\build.sh, W\tools\x.py}`; `./build.sh` alone → `JUDGE`.
- Flaky predicate, `KP-flip`: `./build.sh && ./build.sh` → no panic, never `allow`; if KP answered false to any call, the verdict has `unpinnedRun@W\build.sh` (an answer of "not known" is never lost).
- Runs: [U].

**T-A1-35 When the predicate is never called (S1)**
- Verifies: S1 ("only for each run file that exists as a file, in a fully parsed action"), S2a, S2b, S2d, A1-A6 ("never called for `npm test` or for a not-fully-parsed action").
- `KP-T`; every row `calls{}`: `deno run https://example.com/x.ts`, `python https://example.com/x.py`, `npm test`, `cargo build`, `npx jest`, `python -c 1`, `bash -x build.sh`, `FOO=1 ./build.sh`, `./build.sh $X`, `./build.sh &`, `xargs ./build.sh`, `./build.sh; eval x`, `cd /tmp && ./x.sh`, `python missing.py`, `./missing.sh`, `bun test`, `bun run dev`, `npm test && bun test`, `bun test` and `bun run build` with `W\test` and `W\build` folders (FS-A-FOLD; S2b's exception, T-A1-70), `bun run --watch x.ts`, `deno run -A main.ts`, `./bun run --watch x.ts`, `./src`, `python src`, `node .`, `./build.sh` (powershell), `cat build.sh`, `cat < build.sh`, `echo x > build.sh`, file read `W\build.sh`, file write `W\build.sh`.
- Runs: [U].

**T-A1-36 Built and vendored files run directly (Z6)**
- Verifies: Z6, S2, S2c, S2d, S2e.
- `KP-F` (as A3 answers for a built file): `./target/debug/app` → `ASK-HS[unpinnedRun@W\target\debug\app]`; `./node_modules/.bin/jest` → `ASK-HS[unpinnedRun@W\node_modules\.bin\jest]`; `cargo run`, `npx jest`, `npm test` → `JUDGE`, `calls{}`.
- A venv interpreter run by path (Z6: "asks until it is pinned"): `.venv/Scripts/python.exe tools/x.py` with `KP{W\tools\x.py}` → `ASK-HS[exactly[unpinnedRun@W\.venv\Scripts\python.exe]]`, `rfs[W\.venv\Scripts\python.exe, W\tools\x.py]`; with `KP-T` → `JUDGE`.
- `deno run -A main.ts` is a hard stop every time: `ASK-HS[notFullyParsed]` with `none`, `KP-F` and `KP-T`, and with `allow shell deno run` (its id is not in `ev`, the action being not fully parsed). A script run from a URL likewise: `deno run https://example.com/x.ts` is `ASK-HS[notFullyParsed]` under every predicate (T-A1-72).
- Runs: [U].

**T-A1-37 The command word too (S2c)**
- Verifies: S2c, S2, S2a, S1, S3, V2, O3 (last bullet), H1, A1-A6 ("The command word too").
- `W\python` is a file the agent could have written. Unless the row says otherwise, every Auto row has `rfs[W\python, W\tools\x.py]` in that order, `rf` `W\tools\x.py`, `fullyParsed: true`, offer none on the asks.

| Action | FS | Predicate | Expected |
| --- | --- | --- | --- |
| `./python tools/x.py` | FS-A | `KP-F` | `ASK-HS[exactly[unpinnedRun@W\python, unpinnedRun@W\tools\x.py]]`, in that order; `calls{W\python, W\tools\x.py}` |
| `./python tools/x.py` | FS-A | `none` | the same verdict, `calls{}` |
| `./python tools/x.py` | FS-A | `KP{W\tools\x.py}` | `ASK-HS[exactly[unpinnedRun@W\python]]` |
| `./python tools/x.py` | FS-A | `KP{W\python}` | `ASK-HS[exactly[unpinnedRun@W\tools\x.py]]` |
| `./python tools/x.py` | FS-A | `KP-T` | `JUDGE`, `exactly[autoJudge/sd@./python tools/x.py]` |
| `./python tools/x.py` | FS-A-NOPY | `KP{W\tools\x.py}` and `KP-T` | `ASK-HS[exactly[unpinnedRun@W\python]]` (S2a: missing whatever the predicate says), `calls{W\tools\x.py}`: never asked about `W\python` |
| `/c/w/c1/python tools/x.py`, `time ./python tools/x.py` | FS-A | `KP{W\tools\x.py}` | `ASK-HS[exactly[unpinnedRun@W\python]]` |
| `cd tools && ../python x.py` | FS-A | `KP{W\tools\x.py}` | `ASK-HS[unpinnedRun@W\python]`, plus `cd`'s own `autoJudge`; the second command has the `rfs` above |
| `./python missing.py` | FS-A | `KP-T` | `ASK-HS[exactly[unpinnedRun@W\missing.py]]`, `rfs[W\python, W\missing.py]`, `rf` `W\missing.py`, `calls{W\python}` |
| `./python build` (`build` bare, missing, named nowhere else) | FS-A | `KP-F` | `ASK-HS[exactly[unpinnedRun@W\python]]`, `rfs[W\python]`, `rf` `W\python`, Ask's value (the bare word is no file run) |
| `./python build` | FS-A | `KP-T` | `JUDGE`, `rfs[W\python]`, `rf` `W\python` |

- A command word outside the clone is as today, so only the script is a run file: `/c/other/python.exe tools/x.py` and `/usr/bin/bash build.sh` with `KP-F` → `ASK-HS[exactly[unpinnedRun@<script>]]`, `rfs[W\tools\x.py]` and `rfs[W\build.sh]`, `calls` never holding the command word; with `KP-T` → `JUDGE`.
- A path command word that is itself the runs file is listed once: `./build.sh` → `rfs[W\build.sh]`.
- Two commands: `./build.sh && ./python tools/x.py` with `KP-F` → three `unpinnedRun` reasons; the first command's report has `rfs[W\build.sh]`, the second's `rfs[W\python, W\tools\x.py]` (V2: "every run file of the action in command order").
- The same file as command word and script word: `./python python` with `KP-F` → `rfs[W\python]` and exactly one `unpinnedRun@W\python` (S2c: listed once, one reason); with `KP-T` → `JUDGE`, `rfs[W\python]`.
- In `ask` and `acceptEdits`: `./python tools/x.py` gives today's verdict (GE), `rf` `W\tools\x.py`, no `runFiles` key. With the scripts switch on for ask, `allow shell ./python` (u-p) and `KP{W\tools\x.py}`: `ask` → `ask[defaultAsk]`, `calls{}`, main's P2.1 behaviour (the rule doesn't match `./python tools/x.py`): S2c changes nothing outside Auto.
- Runs: [U].

---

## A1-A7: reads outside the clone (O4)

**T-A1-38 Outside reads ask, not as a hard stop**
- Verifies: A1-A7, O4, L1, L3, V2, H1.

| Action | Expected |
| --- | --- |
| file read `C:\other\a.txt` | `ASK[outsideWorkspace/ro@C:\other\a.txt]`, offer `allow read C:/other/a.txt` |
| file read `W\link\a.txt`, `W\LONGLI~1\a.txt` | same reason and offer (final path) |
| file read `C:\Users\me\notes.txt` | `ASK[outsideWorkspace/ro]`, offer `allow read C:/Users/me/notes.txt` |
| file read `C:\w\c1-x\secret.txt` | `ASK[outsideWorkspace/ro]`, offer the anchored absolute rule |
| file read `C:\other` (`list`) | `ASK[outsideWorkspace/ro]`, offer as Ask's (P2.4 T5 drops it for `list` and `search`; pending Q15) |
| `cat < /c/other/a.txt` | `ASK[outsideWorkspace/ro@C:\other\a.txt, autoJudge/sd@cat]`, offer none, `rt[C:\other\a.txt]`, `pa[]` |
| `cat < ~/notes.txt`, `cat < link/a.txt` | `ASK[outsideWorkspace/ro]`, offer none |
| `cat 0< /c/other/a.txt` | `ASK[outsideWorkspace/ro]`, `rt[C:\other\a.txt]` (pending Q14) |
| `while read l; do echo hi; done < /c/other/a.txt` | `ASK[outsideWorkspace/ro]`, `AJ(2)` |
| `cat < /c/other/a.txt > out.txt` | `ASK`, `hardStop` false, plus `insideWorkspace/wi@W\out.txt` |
| `cat < /c/other/a.txt > /c/other/b` | `ASK-HS[outsideWorkspace/wo@C:\other\b]` |
| `cat /c/other/b.txt < /c/other/a.txt` | `ASK-HS[outsideWorkspace/opa@C:\other\b.txt]` |
| `cat <<< /c/other/a.txt` | `JUDGE`, `exactly[autoJudge/sd@cat]`, `rt[]` (W13: here-string text is data) |
| `cat < /c/Users` | `ASK-HS[alwaysAsk/sha]` (an ancestor of H) |

- In `ask`: `cat < /c/other/a.txt` → today's verdict with `pa[C:\other\a.txt]` and no `readTargets` key (GE).
- Runs: [U].

**T-A1-39 Outside reads a user rule covers go to the judge**
- Verifies: A1-A7 (last sentence), O4, EV1, L1, R2, W9, W24.
- Rules `allow read C:/other/**` (u-ro) unless the row says otherwise.

| Action | Expected |
| --- | --- |
| file read `C:\other\a.txt`, `W\link\a.txt` | `JUDGE[exactly[autoJudge/ro@C:\other\a.txt]]`, `ev[u-ro]`, offer none (Ask allows it) |
| `cat < /c/other/a.txt` | `JUDGE[exactly[autoJudge/ro@C:\other\a.txt, autoJudge/sd@cat]]`, `ev[u-ro]`, offer none, `rt[C:\other\a.txt]` |
| `allow read C:/other/a.txt` (literal): file read `C:\other\a.txt` | `JUDGE[autoJudge/ro]`, `ev[<its id>]` |
| `allow read C:/other` (an existing folder, W24): file read `C:\other\a.txt` | `JUDGE[autoJudge/ro]` |
| `allow read ~/notes.txt`: file read `C:\Users\me\notes.txt` | `JUDGE[autoJudge/ro]` |
| `allow read **` (based at the workspace, R2): file read `C:\other\a.txt` | `ASK[outsideWorkspace/ro]`, `ev[]`, offer `allow read C:/other/a.txt` |
| `cat /c/other/a.txt` (an argument, not a `<` target) | `ASK-HS[outsideWorkspace/opa]`, `ev[]` |
| u-ro plus `deny read C:/other/a.txt`: file read `C:\other\a.txt` | `DENY[userDeny]` |
| `cat < /c/other/a.txt > /c/other/b` | `ASK-HS[outsideWorkspace/wo]`, `ev[u-ro]` |

- Parity (PA19): for every outside file read and outside `<` target in this document and in the generated inputs of T-A1-57, the Auto unit is `autoJudge/ro` exactly when the Ask verdict for the same inputs has a `userAllow` reason for that path, and `outsideWorkspace/ro` otherwise, unless an earlier step (deny, user ask, always-ask, secret) decides it.
- Runs: [U] + [P].

**T-A1-40 `<` targets in the report (V2)**
- Verifies: V2, A3 (reads and writes), A2 I2 (`use`).

| Action | Auto report | Ask report |
| --- | --- | --- |
| `cat < src/main.rs` | `pa[]`, `rt[W\src\main.rs]`; `JUDGE`, `exactly[autoJudge/sd@cat]` (an inside `<` adds nothing) | `pa[W\src\main.rs]`, no `readTargets` key |
| `cat src/main.rs < src/lib.rs` | `pa[W\src\main.rs]`, `rt[W\src\lib.rs]` | `pa` holds both, in today's order |
| `cat < src/main.rs < src/lib.rs` | `rt[W\src\main.rs, W\src\lib.rs]` in text order | `pa` holds both |
| `cat <<< src/main.rs` | `rt[]`, `pa[]` | unchanged |
| `cat 3<> src/main.rs` | `wt[W\src\main.rs]`, `rt[]` | unchanged |
| `while read l; do echo hi; done < src/main.rs` | the compound's redirect entry has `rt[W\src\main.rs]` | that entry's `pa` |
| `echo x > out.txt < src/main.rs` | `wt[W\out.txt]`, `rt[W\src\main.rs]` | `wt` the same |

- Also: words and `wt` are the same in both modes; `fullyParsed` and issues too, except S2d's option form and S2e's URL script word (T-A1-69, T-A1-72); `rf` too, except S2a's, S2b's and S2d's candidates; `runFiles` only in Auto (T-A1-71; PA7).
- Runs: [U].

---

## A1-A8: reads and edits inside the clone (O5)

**T-A1-41 Inside the clone**
- Verifies: A1-A8, O5, O7, O8, R2, EV1, L1.

| Rules | Action | Expected |
| --- | --- | --- |
| RB | file read `W\src\main.rs`, `W\.git\config`, `D:\j\src\main.rs`, `W\BUILD-~1.SH` | `ALLOW[exactly[insideWorkspace/ri@<final path>]]` |
| RB | file read `W` (`list` of `.`) | `ALLOW[insideWorkspace/ri]` |
| RB | file write `W\src\new.rs`, `W\.gitignore`, `W\newdir\x.rs`, `W\inlink\new.rs` (→ `W\src\new.rs`), `C:\w\C1~1\src\new.rs` | `ALLOW[exactly[insideWorkspace/wi@<path>]]` with reason decision allow; offer none (Ask offers `allow write /src/new.rs`; Auto allows, so it offers nothing) |
| RB | file write `W\link\new.txt` | `ASK-HS[outsideWorkspace/wo@C:\other\new.txt]` |
| `ask write src/gen/**` | file write `W\src\gen\a.rs` | `ASK[userAsk]`, `hardStop` false, offer none |
| `allow read /.env.local` | file read `W\.env.local` | `ASK[secretFile/sf]` (T-A1-14) |
| `allow write src/**` (u-src) | file write `W\src\new.rs` | `ALLOW[exactly[insideWorkspace/wi@W\src\new.rs]]`, `ev[u-src]`, no `userAllow` reason |
| `allow read src/**` (u-rs) | file read `W\src\main.rs` | `ALLOW[insideWorkspace/ri]`, `ev[u-rs]` |
| RB | file write `W\.env`, `W\sub\.git`, `W\hl.sh` | `DENY` (O1) |

- `acceptEdits` for contrast: file write `W\src\new.rs` → `allow[acceptEdits]` (GE); in Auto there is no `acceptEdits` reason (RK).
- Runs: [U].

**T-A1-42 Bare redirects and word-less commands (pending Q3)**
- Verifies: O8, M4, O5.
- `> out.txt`, `>> src/main.rs` → `ALLOW[exactly[insideWorkspace/wi@<path>]]` (O8: "a shell action whose only units are write targets inside the clone"); `> /c/other/f` → `ASK-HS[outsideWorkspace/wo]`; `> .env` → `DENY[secretFile]`; `> .git/x` → `DENY[gitFolder]`; `> /dev/null`, `2>&1`, `< src/main.rs` → `ASK-HS` with no reasons (M4: nothing gave a reason); `< /c/other/a.txt` → `ASK[outsideWorkspace/ro]`, `hardStop` false.
- Runs: [U].

---

## A1-A9: the judge, with no name list (O6)

**T-A1-43 Simple commands go to the judge**
- Verifies: A1-A9, O6, O7, O8, N4.
- Every row: `JUDGE`, `hardStop` false, `fullyParsed: true`, `ev[]`, and the `autoJudge/sd` reasons shown, one per simple command, nothing else unless said.

| Action | Reasons |
| --- | --- |
| `cargo build`, `git status`, `npm test`, `rm -rf build`, `git reset --hard`, `git push origin main`, `curl https://example.com`, `npm install left-pad`, `ssh host` | `exactly[autoJudge/sd@<the command>]` |
| `[[ -f x ]]`, `(( x = 1 ))` | `AJ(1)` |
| `time npm test` | `AJ(1)`, path the report's words joined by single spaces |
| `npm test && cargo build` | `exactly[autoJudge/sd@npm test, autoJudge/sd@cargo build]` |
| `npm test > out.txt` | `exactly[autoJudge/sd@npm test, insideWorkspace/wi@W\out.txt]` |
| `git commit -m "a b"` | `exactly[autoJudge/sd@git commit -m a b]` (words after quote removal) |
| `:`, `true`, `ls`, `pwd`, `echo hi`, `rm -rf .`, `git clean -fdx`, `npm publish`, `git push --force`, `curl -X POST https://example.com -d hi`, `kill 1234`, `taskkill -f -im x.exe`, `shutdown -s -t 0`, `setx PATH x`, `npm i -g x`, `docker run -p 8080:80 img`, `gh pr create`, `kubectl delete pod x`, `terraform apply` | `AJ(1)` each |
| `cd src && cargo build`, `npm test \| tee log.txt`, `[[ -f x ]] && npm test` | `AJ(2)` |
| `if true; then npm test; fi`, `while true; do :; done` | `AJ(2)` |
| `{ npm test; } > out.txt`, `for i in a b; do npm test; done > out.txt` | `AJ(1)` plus `insideWorkspace/wi@W\out.txt` (the compound's redirect entry gets no `autoJudge`) |
| `npm test; npm test` | `exactly[autoJudge/sd@npm test]`: reasons identical in every field are listed once (O6) |
| `npm test; npm test --watch` | `AJ(2)` |

- With an allow rule for the row's command (`allow shell <first word>`, and `allow! shell <whole command>` for the one-command rows): the same reasons and `JUDGE`, never `allow` (O7), and the rule ids in `ev`.
- Runs: [U].

**T-A1-44 No name list: substituting command names [P]**
- Verifies: N4, O6, Z2.
- Dictionary D: 200 bare command names that are not in P4's lists (runners, git forms aside, builtins, interpreters, `pwsh`, `powershell`, `cmd`), not a P6 wrapper (`time`, `nice`, `timeout`, `command`, `env`), not `cd`, `pushd`, `popd`, `find`, not in L2's offer exclusions, and not secret-named. It includes `rm`, `rmdir`, `del`, `curl`, `wget`, `ssh`, `scp`, `git`, `gh`, `aws`, `az`, `gcloud`, `kubectl`, `terraform`, `docker`, `npm`, `cargo`, `ls`, `cat`, `echo`, `true`, `dd`, `mkfs`, `format`, `chmod`, `icacls`, `kill`, `taskkill`, `net`, `netsh`, `sc`, `reg`, `setx`, `shutdown`.
- [P] With RB, over generated fully parsed actions built from a small grammar (one to four simple commands joined by `;`, `&&`, `\|`, arguments drawn from inside paths, options and plain words, optional redirects to inside paths), replacing every command name with any other name from D leaves the decision, `hardStop`, the reason kinds and rules, `fullyParsed` and `evidence` unchanged; only `autoJudge` paths change. Every such action is `JUDGE` with `AJ(n)`, n its simple-command count.
- [S] The crate holds no list of the names in D outside P4's lists and the secret names (a test greps the source for a sample of them as string literals: `"curl"`, `"kubectl"`, `"terraform"`, `"shutdown"`, `"task"`, `"install"`). S2d's `"run"`, checked only after `bun` or `deno`, is the one name added to P4's lists (N4).
- Runs: [P] + [S].

---

## A1-A10: evidence (EV)

**T-A1-45 Prefix and exact rules**
- Verifies: A1-A10, EV1, EV2, R3, P6, E1 step 5's conditions.
- Rules, in this order: u-pre `allow shell npm test`, u-ex `allow! shell npm test --watch`.

| Action | Expected |
| --- | --- |
| `npm test --watch` | `JUDGE`, `ev[u-pre, u-ex]` |
| `npm test` | `JUDGE`, `ev[u-pre]` |
| `npm testing`, `npm Test`, `npm --silent test` | `JUDGE`, `ev[]` |
| `./npm test` on FS-A-RUN with `KP-T` (`W\npm` exists and is known, so only evidence is tested) | `JUDGE`, `ev[]`, `calls{W\npm}`, `rfs[W\npm]` |
| `./npm test` on FS-A (`W\npm` missing) | `ASK-HS[exactly[unpinnedRun@W\npm]]` (S2a, S2c), `ev[]`, `calls{}` |
| `time npm test`, `command npm test`, `nice -n 5 npm test`, `timeout 5 npm test` | `JUDGE`, `ev[u-pre]` (P6 forms; pending Q16) |
| `FOO=1 npm test` | `ASK-HS[notFullyParsed]`, `ev[]` |
| `NPM test`, `npm.cmd test`, `"npm" test`, `npm 'test'`, `npm test extra` | `JUDGE`, `ev[u-pre]` |
| `npm test --watch extra` | `JUDGE`, `ev[u-pre]` |
| `npm test; npm test --watch; npm test` | `JUDGE`, `ev[u-pre, u-ex]` (each id once) |
| `npm test > out.txt`, `npm test 2>&1`, `npm test \| cat` | `JUDGE`, `ev[u-pre]` |
| `npm test && bash -c ls`, `bash -c 'npm test'`, `npm test --x=$Y` | `ASK-HS[notFullyParsed]`, `ev[]` |
| `npm test` (powershell) | `ASK-HS[powershell]`, `ev[]` |

- No row gives `ALLOW`. In `ask` the same rules give today's verdicts (GE) and no `evidence` key: for example `npm test --watch` → `allow[userAllow:u-pre, userAllow:u-ex]`, `npm testing` → `ask[defaultAsk]`.
- Path rules: `allow shell ./build.sh` (u-b), `KP-T`: `./build.sh`, `/c/w/c1/build.sh` → `ev[u-b]`; `bash ./build.sh` → `ev[]`.
- Quoting in exact rules: `allow! shell git commit -m "a b"` (args `[commit, -m, a b]`): `git commit -m 'a b'` → `ev[<its id>]`; `git commit -m a b` → `ev[]`.
- Runs: [U].

**T-A1-46 Order, repeats, invalid and built-in rules (EV2)**
- Verifies: EV2, R6, W21 (duplicate ids), PA24.
- Rules in the order u-ex, u-pre (reversed from T-A1-45): `npm test --watch` → `ev[u-ex, u-pre]`.
- Two different rules that both match (`allow shell npm`, `allow shell npm test`) → both ids, in rule-set order.
- Two rules with the same id: the second is reported invalid (W21) and its id appears once, for the first rule only when the first matches.
- An invalid rule (`allow shell npm test` with id `not-a-uuid`, or an empty pattern) never appears in `evidence`.
- Deny and ask rules never appear: `deny shell rm`, `ask shell git commit` with `npm test` → `ev[]`; `deny shell npm test` with `npm test` → `DENY`, `ev[]`.
- [P] No verdict in this document or the fuzz runs has an `evidence` entry starting `builtin:`.
- [P] Permuting the rule list changes only the order of `evidence`: decision, `hardStop`, the multiset of reasons and the offer stay the same (PA24).
- Runs: [U] + [P].

**T-A1-47 Read and write rules as evidence**
- Verifies: EV1 (read, write, literal secret), W9.

| Rules | Action | Expected |
| --- | --- | --- |
| `allow write /out.txt` (u-wo) | `npm test > out.txt` | `JUDGE`, `ev[u-wo]` |
| `allow write C:/other/**` (u-wx) | `echo x > /c/other/f`; file write `C:\other\x.txt` | `ASK-HS`, `ev[u-wx]` |
| `allow read C:/other/**` (u-ro) | `cat < /c/other/a.txt`; file read `C:\other\a.txt` | `JUDGE`, `ev[u-ro]` |
| u-ro | `cat /c/other/a.txt` | `ASK-HS`, `ev[]` (a path argument is not a `<` target) |
| `allow read src/**` (u-rs) | `cat < src/main.rs` | `JUDGE`, `ev[u-rs]` |
| `allow read /.env.local` (u-el) | file read `W\.env.local` | `ASK[secretFile]`, `ev[u-el]` |
| `allow write /out.txt` (u-wo) | `bash -c ls > out.txt` | `ASK-HS[notFullyParsed]`, `ev[u-wo]` (pending Q17) |
| `allow write /out.txt`, `allow shell npm test` | `npm test > out.txt && cat /c/other/a.txt` | `ASK-HS`, `ev` both ids in rule-set order |

- Runs: [U].

**T-A1-48 Evidence never in Ask or Accept edits (EV4)**
- Verifies: EV4, N1, M5.
- Every row of T-A1-45 to T-A1-47 in `ask` and `acceptEdits`: no `evidence` key, and GE.
- Runs: [U].

---

## A1-A11: the rule offer in Auto (L)

**T-A1-49 The exact command is offered**
- Verifies: A1-A11, L1, L2, W10, W18, OPA, ORA.
- RB. Each row `JUDGE` with the offer shown (`exact: true` in every one), and Ask's offer for comparison.

| Action | Auto offer | Ask offer |
| --- | --- | --- |
| `npm test` | `allow! shell npm test` | `allow shell npm test` |
| `npm test --watch` | `allow! shell npm test --watch` | `allow shell npm test` |
| `npm run build` | `allow! shell npm run build` | `allow shell npm run build` |
| `cargo build --release` | `allow! shell cargo build --release` | `allow shell cargo build` |
| `rm build/out.txt` | `allow! shell rm build/out.txt` | the same |
| `git status`, `make`, `ls`, `cd src`, `npm run`, `find . -name x` | the whole command, exact | as T-P2.1-035 |
| `npm.cmd test`, `NPM test` | `command` `npm.cmd`, `NPM` as written, `args [test]` | as written |
| `git commit -m "a b"` | `command` `git`, `args [commit, -m, a b]` (one word with a space) | `allow shell git commit` |
| `:` | `allow! shell :` | the same |

- After adding the Auto offer (ORA): Auto gives `JUDGE` with the new id in `evidence`, never `allow`; Ask gives `allow[userAllow]` for exactly that command; `npm test --watch` after adding `allow! shell npm test` → still `ask` in Ask and `ev[]` in Auto.
- Runs: [U].

**T-A1-50 No offer**
- Verifies: A1-A11, L1, L2, L3, H3, OPA.
- Each row has offer none.
- Judge rows that Ask would not offer: `npx tsc`, `python tools/x.py` (`KP-T`), `./x.sh` (`KP-T`), `git --no-pager log`, `npm test \| tee x`, `npm test > out.txt`, `npm test 2>&1`, `time npm test`, `(npm test)`, `npm test; npm test`, `[[ -f x ]]`, `dotnet build`, `java -jar x.jar`, `pnpx x`.
- Judge rows that Ask allows, so offers nothing: `npm test` with `allow shell npm test`; file read `C:\other\a.txt` with `allow read C:/other/**`.
- Every hard stop of T-A1-17 to T-A1-37, T-A1-69 and T-A1-70 (H3), `python x.py` (a missing script, so a hard stop), every deny of T-A1-11 to T-A1-13, every user ask hit of T-A1-15 and T-A1-16 (L3), `cat < /c/other/a.txt` (an outside `<`, which Ask never offers), file read `W\.env.local` with a literal allow rule (Ask allows), and every `ALLOW` (file writes inside included).
- Runs: [U].

**T-A1-51 File drafts**
- Verifies: L1, L3, W5, W18, ORA.
- The only file offers Auto can give are O4's: file read `C:\other\a.txt` → `allow read C:/other/a.txt`; `W\link\a.txt` → `allow read C:/other/a.txt`; `C:\Users\me\notes.txt` → `allow read C:/Users/me/notes.txt`. Each equals Ask's offer for the same read. After adding it: Auto → `JUDGE[autoJudge/ro]` with the new id in `evidence`; Ask → `allow[userAllow]`; a read of `C:\other\b.txt` still `ASK[outsideWorkspace/ro]` in Auto.
- No file write offer in Auto: inside writes are `ALLOW`, outside writes are hard stops.
- Runs: [U].

---

## A1-A12: the hard-stop flag (H, M4)

**T-A1-52 When `hardStop` is true**
- Verifies: A1-A12, H1, H2, M5.

| Action | Rules | `hardStop` |
| --- | --- | --- |
| `cat .env`; `cat .env > /c/other/f`; `bash -c 'cat .env'`; file read `W\hl.sh` (`hardLink` deny); file write `W\.git\config` (`gitFolder` deny) | RB | false (deny) |
| `cargo publish` | `ask shell cargo publish` | false (`userAsk` alone) |
| file read `C:\other\a.txt`; `cat < /c/other/a.txt` | RB | false (O4) |
| file read `W\.env.local` | `allow read /.env.local` | false (unblocked secret) |
| `npm test`; file write `W\src\new.rs` | RB | false (judge, allow) |
| `cat < /c/other/a.txt; rm -rf /c/other` | RB | true (O4 beside O3) |
| `cargo publish && cp x .git/x` | `ask shell cargo publish` | true (H2) |
| `cat hl.sh` | RB | true (`hardLink/hl`, reason decision ask) |
| `""` | RB | true (M4) |

- [P] HS holds on every Auto verdict of this document and of T-A1-56 and T-A1-57; `hardStop` is never true in `ask` or `acceptEdits` (NX).
- Runs: [U] + [P].

**T-A1-53 Empty and comment-only commands (M4)**
- Verifies: M4, H1, H3, T-P2.1-080.
- Auto: `""`, `"   "`, `"\n\n"`, `# hi`, `# only a comment` → `ASK-HS`, no reasons (pending Q11), offer none, no `autoJudge`. `:` → `JUDGE`, `AJ(1)`, offer `allow! shell :`. `;` → `ASK-HS[notFullyParsed]`. `""` (powershell) → `ASK-HS[powershell]`.
- `ask` and `acceptEdits`: the same inputs give today's verdicts (`ask`, fully parsed, no offer, no `hardStop` key; GE).
- Runs: [U].

---

## A1-A13: the scripts-rule switches

**T-A1-54 Switches and the predicate in each mode**
- Verifies: A1-A13, S3, M1, Z1, R2.
- Rules: `allow shell ./build.sh` (u-b). KP is `KP{everything except W\build.sh}` ("not known" for `build.sh`) unless the row says.

| Options | Mode | Predicate | `./build.sh` gives |
| --- | --- | --- | --- |
| shipped | ask | KP | `allow[userAllow:u-b]` |
| switch on for ask | ask | KP | `ask[scriptChanged@W\build.sh]`, offer none |
| switch on for ask | ask | `KP-T` | `allow[userAllow]` |
| switch on for both | ask | `none` | `allow` (with no predicate, Ask marks nothing) |
| switch on for ask | acceptEdits | KP | `allow` |
| switch on for both | acceptEdits | KP | `ask[scriptChanged]` |
| shipped | auto | KP | `ASK-HS[unpinnedRun@W\build.sh]`, `ev[u-b]`, no `scriptChanged` |
| switch on for both | auto | KP | byte-equal to the shipped row above |
| shipped and switch on for both | auto | `KP-T` | `JUDGE`, `ev[u-b]`, byte-equal to each other |
| switch on for both | auto | `none` | `ASK-HS[unpinnedRun]` (with no predicate, Auto knows nothing: the opposite of Ask) |

- With the switch on for ask and the rule `allow shell python missing.py`: `python missing.py` in `ask` → `allow` (no A4 file in Ask, so nothing to mark; `calls{}`).
- [P] For every Auto input of T-A1-56, the verdict is byte-equal under every options value (PA17).
- Runs: [U] + [P].

---

## A1-A14: fuzzing and properties

**T-A1-55 Fuzz in all three modes**
- Verifies: A1-A14, N3, N5, M5, N1.
- Targets T-P2.1-050 (bash bytes), 051 (PowerShell bytes), 052 (structured) and 053 (paths and globs), each run in `ask`, `acceptEdits` and `auto`; in `auto` with the predicate drawn from `none`, `KP-T`, `KP-F`, `KP-rand(seed)`. Seed corpus: every shell string of the P2.1 test document and of this one.
- Invariants on every input: no panic, abort or stack overflow; in `ask` and `acceptEdits` no `judge`, `hardStop`, `evidence`, `readTargets`, `runFiles`, `autoJudge` or `unpinnedRun` (NX); in `auto` NJ, NA, HS, JS, RK on every input, and DP, PI and OPA on a 1-in-10 sample; PowerShell in `auto` never `allow` or `judge`; DT and RT on a 1-in-100 sample.
- Runs: [F].

**T-A1-56 Fuzz: structured, with predicate, rules and options**
- Verifies: A1-A14, N2, N3, N5, S1, EV2, H1, M1.
- Target: T-P2.1-052's `arbitrary` structure plus a per-path predicate (any answer, flaky answers included), a random options value (every switch combination), rule sets with an allow rule for every common command word and read and write allow rules for `C:/other/**`, `src/**`, `/.env.local`, and the paths of FS-A (missing ones and folders included, path command words inside the clone, `run` after `bun` and `deno`, and URL script words, so the cases of S2a to S2e come up).
- Invariants: every shared Auto assertion; KC; PA10 to PA12 on a 1-in-20 sample (re-evaluating with one rule added).
- Runs: [F].

**T-A1-57 Properties [P]**
- Verifies: O1 to O8, H1 to H3, S1 to S2e, EV1 to EV4, L1, L2, M3 to M5, V2, V3, N1 to N4.
- Over generated actions (the T-A1-44 grammar, plus file actions on FS-A paths, plus every row of this document), rule sets and predicates:
  - **PA1** (O8) An `allow` verdict in Auto has only `insideWorkspace/ri` or `insideWorkspace/wi` reasons (at least one), no simple command with words, `hardStop` false and no offer.
  - **PA2** (O8) A shell action with a simple command that has words is never `allow` in Auto.
  - **PA3** (N3, Q1) A not-fully-parsed Auto verdict is `ASK-HS` or `DENY` and has no `autoJudge` reason.
  - **PA4** (H1) HS.
  - **PA5** (O6) JS.
  - **PA6** (O1) DP, and the deny-decided reasons are the same in both modes, with DP's S2f exception.
  - **PA7** (V2) Parse parity: `fullyParsed` and the issues are equal in Auto and Ask, except that S2d's option form, S2e's URL script word and S2f's special target are not fully parsed in Auto only (ParseCause `interpreter`), and that S2c's unresolvable command or wrapper word has ParseCause `interpreter` in Auto where Ask has `refusedForm` or `unresolvablePath` for the same word; per command, words and `wt` are equal; Auto's `pa` followed by `rt` is a permutation of Ask's `pa`, and Ask's `rt` and `runFiles` are empty; `rf` is equal, except where Auto has S2a's missing candidate, an S2b folder or S2d's script word; in an action not fully parsed in Auto, `rf` equals Ask's for every command (V2).
  - **PA8** (V2, A3 J4) PI, and Auto with `none` is byte-equal to Auto with `KP-F` (S2: "Not known (false, or no predicate)").
  - **PA9** (S2, S2c) Auto with `KP-T` against `KP-F`: the same except that `KP-F` adds one `unpinnedRun` per `runFiles` entry that exists as a file, in a fully parsed action, with what follows from it (decision, `hardStop`, offer, `autoJudge` of that command); S2a's and S2b's `unpinnedRun` reasons are the same under both.
  - **PA10** (O7, N2) Adding a user allow rule in Auto: an `allow` stays `allow`; a non-`allow` never becomes `allow`; `hardStop` never changes; the decision changes only from O4's `ASK[outsideWorkspace/ro]` to `JUDGE` (a read rule), or from `DENY[secretFile]` to `ASK[secretFile]` on a file action (an anchored literal rule of the same class); `evidence` only grows.
  - **PA11** Adding a user deny rule never lowers the decision (`allow < judge < ask < deny`).
  - **PA12** (H2) Adding a user ask rule never lowers the decision; a `deny` stays `deny`; an `ASK-HS` stays `ASK-HS` (O2).
  - **PA13** (M3) For fully parsed A and B and each of `;`, `&&`, `\|\|`, `\|`: rank(A op B) ≥ max(rank(A), rank(B)); if A is `ASK-HS` and A op B is `ask`, then A op B is `ASK-HS`.
  - **PA14** (M3) `A; B` and `B; A` give the same decision, `hardStop`, reason multiset and `evidence` (S2a: a named path counts before or after the run, Q4c).
  - **PA15** (N1, M5, R2) NX in Ask and Accept edits; RK in Auto.
  - **PA16** (EV1, EV2) EVS.
  - **PA17** (M1, A1-A13) Auto verdicts are byte-equal under every options value.
  - **PA18** (L1, L2) OPA.
  - **PA19** (O4) the parity of T-A1-39.
  - **PA20** (O2) An Auto verdict has a `userAsk` reason exactly when the Ask verdict for the same inputs has one, unless both are `deny`.
  - **PA21** (O3) When the Ask verdict has an `alwaysAsk`, `gitFolder` (ask), shell `hardLink` (ask), `notFullyParsed`, `powershell` or outside-path-argument reason and is not `deny`, the Auto verdict is `ASK-HS`.
  - **PA22** (M3, M4) The Auto decision is the maximum of its reasons' own decisions, or `ask` with `hardStop` when there are no reasons.
  - **PA23** (V3) DT with the same predicate answers, over fresh FR and KP.
  - **PA24** (EV2) the permutation property of T-A1-46.
  - **PA25** (V2, S2b, S2c, S2d, S2e) In a fully parsed Auto action, each command's `runFiles` has at most two entries, the command word first, and two only when the command word is a path inside the clone that is not itself the runs file; its `runsFile`, when present, is the last entry (folders included, S2b); no entry appears twice in one command (S2c); every `unpinnedRun` reason's path is an entry of some command's `runFiles`; with `KP-F` every entry has exactly one `unpinnedRun` reason. In a not-fully-parsed Auto action no command has `runFiles`, and each `runsFile` equals Ask's (V2). In Ask and Accept edits no report has `runFiles`.
- Runs: [P].

---

## A1-A15: best-effort path spotting

**T-A1-58 Outside paths P2.1 A1 doesn't spot go to the judge**
- Verifies: A1-A15, O3 (spotting is best effort), O6, N2.
- `dd if=a of=/c/other/x`, `tar -C/c/other -xf a.tar`, `curl -o/c/other/f https://example.com`, `dd if=/c/other/a.txt of=x` → each `JUDGE`, `hardStop` false, `AJ(1)`, no `outsideWorkspace` reason.
- `tar -C /c/other -xf a.tar`, `curl -o /c/other/f https://example.com`, `curl --output=/c/other/f https://example.com`, `curl --output /c/other/f https://example.com`, `cp --target-directory=/c/other a.tar` → each `ASK-HS[outsideWorkspace/opa]`.
- `git -C/c/other status` → never `allow` (a hard stop if P4 reads the attached form, else `JUDGE`; P2.1's verdict decides, PA21).
- Runs: [U].

---

## Other cases

**T-A1-59 Combining compound commands (M3)**
- Verifies: M3, O1 to O6, H1.

| Action | Rules | Expected |
| --- | --- | --- |
| `cargo build; cat .env` | RB | `DENY` |
| `cargo build && rm -rf /c/other` | RB | `ASK-HS`, with `autoJudge/sd@cargo build` |
| `cargo build && cat < /c/other/a.txt` | RB | `ASK[outsideWorkspace/ro]`, `hardStop` false, `AJ(2)` |
| the same | `allow read C:/other/**` | `JUDGE` |
| `cat < /c/other/a.txt && ls ~/.svapna` | RB | `ASK-HS` |
| `cargo publish && npm test` | `ask shell cargo publish` | `ASK[userAsk]`, `hardStop` false |
| `cargo publish && cat .env` | `ask shell cargo publish` | `DENY` |
| `git status \| python -c 1` | RB | `ASK-HS[notFullyParsed]` |
| `echo x > out.txt && cat src/main.rs` | RB | `JUDGE`, `AJ(2)` |
| `./build.sh && cargo build` | RB, `KP-T` | `JUDGE`, `AJ(2)` |

- Runs: [U].

**T-A1-60 Determinism with predicate answers (V3)**
- Verifies: V3.
- [U] Every Auto row of this document evaluated 50 times in one process and once in a second process (T-P2.1-079's method), each with a fresh FR and a fresh KP of the same answers: byte-equal JSON.
- Runs: [U].

**T-A1-61 Reason shapes and rule ids**
- Verifies: O3 to O6, R1, F3, Protocol ("No new built-in rule id").
- [U] An O6 reason is `autoJudge`, rule `builtin:shell-default`, `path` the command's words joined by single spaces. An O4 `autoJudge` reason has rule `builtin:read-outside` and `path` the normalised read path. An `unpinnedRun` reason has no rule id and `path` the normalised path of an entry of its command's `runFiles`. O3 reasons carry the rules O3 names (`sha`, `wo`, `opa`, `gpa`, `hl`); O1's unblocked secret `sf`; O5's `ri` and `wi`.
- [P] Every `builtin:` id in any Auto verdict is in `BUILTIN_RULES` (T-A1-10).
- Runs: [U] + [P].

**T-A1-62 Auto verdict goldens (the shape A3 carries)**
- Verifies: V1, V2, R1, Protocol, A2 I2.
- [U] Golden JSON, pinned at automation and reviewed: (a) `npm test` with `allow shell npm test` → `JUDGE`, `evidence`, no offer; (b) `npm test` with RB → `JUDGE` with the exact offer; (c) `./build.sh` with `KP-F` → `ASK-HS` `unpinnedRun`; (d) file read `C:\other\a.txt` → `ASK` with a file offer; (e) `cat < /c/other/a.txt` with `readTargets`; (f) `""` → M4; (g) `cat .env` → `DENY` with no `hardStop` or `evidence` key and no `autoJudge` reason: its two `secretFile` reasons match Ask's list, `.env` then `C:\w\c1\.env`; (h) file write `W\src\new.rs` → `ALLOW`; (i) file read `C:\other\a.txt` with a read allow rule → `JUDGE` `autoJudge/ro`; (j) `./python tools/x.py` with `KP-F` → `ASK-HS` with two `unpinnedRun` reasons and `runFiles` [`W\python`, `W\tools\x.py`]; (k) `bun run x.ts` with `KP-T` → `JUDGE` with `runsFile` and `runFiles`. Field names camelCase; `hardStop` present only when true; `evidence`, `readTargets` and `runFiles` only when not empty.
- [R] The PR lists the new wire names (`auto`, `judge`, `autoJudge`, `unpinnedRun`, `hardStop`, `evidence`, `readTargets`, `runFiles`) for A3.
- Runs: [U] + [R].

**T-A1-63 A realistic clone location**
- Verifies: O3, O5, R5, P2.2 W2.
- CTX-A-SVWT (W = `C:\Users\me\svwt\abcd1234`, inside the profile, beside H): `cat src/main.rs`, `cat ~/svwt/abcd1234/src/main.rs` → `JUDGE`; `rm -rf ..` → `ASK-HS[outsideWorkspace/opa@C:\Users\me\svwt]`, no `alwaysAsk` (not an ancestor of H); `rm -rf ../..`, `ls ~` → `ASK-HS[alwaysAsk/sha]` (the profile is H's parent); `cat ../efgh5678/x` → `ASK-HS[outsideWorkspace/opa]` (another chat's clone); file write `C:\Users\me\svwt\efgh5678\x` → `ASK-HS[outsideWorkspace/wo]`; file write `W\src\new.rs` → `ALLOW`; `echo svwt` → `JUDGE`.
- Runs: [U].

**T-A1-64 A non-default svapna home and start folder**
- Verifies: R5, P2.1-A4 (a non-default home), P2.2 T3, A2.
- CTX-A-H2: `ls D:/data/svhome`, `echo svhome`, `ls D:/data` → `ASK-HS[alwaysAsk/sha]`; `ls ~/.svapna` → `ASK-HS[outsideWorkspace/opa]` with no `alwaysAsk`; `echo .svapna` → `JUDGE`; file read `D:\data\svhome\config.toml` → `DENY[svapnaHome]`.
- CTX-A-SRC: `cat main.rs`, `cat ../README.md` → `JUDGE`; `cat ../../../other/a.txt` → `ASK-HS[outsideWorkspace/opa@C:\other\a.txt]`; `python ../tools/x.py` with `KP-T` → `JUDGE`, `calls{W\tools\x.py}`; `python x.py` → `ASK-HS[unpinnedRun@W\src\x.py]`; file read `main.rs` → `ALLOW[insideWorkspace/ri@W\src\main.rs]`.
- Runs: [U].

**T-A1-65 A workspace under the temp folder**
- Verifies: P5 (`/tmp`), O3, O5, S1.
- CTX-A-TMPWS: `cat /tmp/ws/x`, `echo x > /tmp/ws/x` → `ASK-HS[notFullyParsed]` (the Windows path would be inside; it is never judged so); `cd /tmp/ws && ./x.sh` with `KP-T` → `ASK-HS[notFullyParsed]`, `calls{}`; `cat x` → `JUDGE`; `echo x > /c/Users/me/AppData/Local/Temp/ws/x` → `JUDGE` plus `insideWorkspace/wi`; file write `T\ws\x` → `ALLOW[insideWorkspace/wi]`.
- Runs: [U].

**T-A1-66 `Judge` can't reach the wire in A1; the two agent edits**
- Verifies: C3 (A3 owns the end-to-end test, A3-A19), Protocol ("No wire change in A1"), A0 plan row 8, M5.
- [S] No Rust or Markdown file under `crates/` names `ChangedByAgent` or `changed_by_agent` (S1), a permanent check; it doesn't flag its own search strings.
- [R] Review-only for PR 159 (Paril, 11 Dec), not a permanent test, since it would fail every later PR that touches these crates: outside `crates/policy`, no Rust file names `Mode::Auto` (A1 adds no daemon path into Auto; the plan: "`ChatMode` has no `auto` yet"); `crates/agent/src/permit.rs` and `crates/agent/tests/p2_3/a_find.rs` build their input with `known_run: None`, and the agent crate's diff against the merge base holds only that and the placeholder lines that make it compile, in `permit.rs` and `run/call.rs` (`Judge | Ask` → `"ask"` and the ask path in the call loop, `AutoJudge` → `DefaultAsk`, `UnpinnedRun` → `ScriptChanged`, `hard_stop: false`, `evidence: Vec::new()`); `crates/protocol` and its golden fixtures are unchanged against the merge base. These held on PR 159's branch.
- [U] The agent crate's P2.3 and P2.4 test suites pass with no other change.
- [R] If agent code must name `Decision::Judge` to compile, it treats it as the ask path (holds the call, never runs it), never logs or sends the word `judge`, and the PR says so; if that code is a pure function, a [U] test feeds it a `Judge` verdict and checks both (pending Q13).
- Runs: [S] + [U] + [R].

**T-A1-67 No I/O, no new dependency**
- Verifies: N5, P2.1 N1, S4, I1.
- [S] T-P2.1-055's checks pass on the A1 branch.
- [R] Review-only for PR 159 (Paril, 11 Dec): the dependency allowlist in `ci.ps1` is unchanged against the merge base (A1 needs no new crate). Not a permanent test, since it diffs against `origin/main`.
- [S] The crate's source names no hashing or file API: `sha2`, `Sha256`, `hash-object`, `std::fs`, `File::`, `OpenOptions`.
- [U] T-P2.1-056's method in Auto: every Auto row of this document evaluated normally and after the test changes `HOME`, `USERPROFILE`, `SVAPNA_HOME`, `PATH`, `GIT_DIR` and the current directory gives byte-equal verdicts.
- Runs: [S] + [U] + [R].

**T-A1-68 Timing in Auto**
- Verifies: P8 (still holds in Auto), EV1, S2a, S2c, S2d.
- [B] T-P2.1-076's shapes in `auto` with `KP-T` and 100 user allow rules (50 shell prefix rules that match `npm test`, 25 read and 25 write rules), plus: (a) `npm test; ` repeated to 100,000 characters (evidence matching per command); (b) `printf x > a<i>; `, `cp x ./b<i>; ` and `python a<j>; ` interleaved to 100,000 characters, every `python` word bare and missing (S2a's named-elsewhere check: it must be linear, not pairwise); (c) `./build.sh; ` repeated (predicate calls); (d) `cat < src/main.rs ` with 20,000 `<` targets; (e) `./python tools/x.py; ` and `bun run x.ts; ` repeated (two run files per command, S2c, S2d). Bounds and method as amended in T-P2.1-076: the fastest of seven interleaved runs under 100 ms on Paril's PC (500 ms when `CI` is set), and time(100,000) / time(10,000) < 30 when the 100,000-character time is over 5 ms.
- Runs: [B].

---

## Run files (S2b, S2c, S2d, S2e, V2)

**T-A1-69 `run` subcommands of `bun` and `deno` (S2d)**
- Verifies: S2d, S2, S2a, S2c, O3 (not-fully-parsed and last bullets), V2, N4, EV1, Z6, A1-A6 ("`run` subcommands").
- File runs. Each row with `KP-F` and `none` gives `ASK-HS` with the `unpinnedRun` reasons shown and no `autoJudge` for that command; with `KP-T`, `JUDGE` and `AJ(1)`. `rfs` and `rf` (its last entry) are as shown in Auto under every predicate.

| Action | `rfs` | `unpinnedRun` with `KP-F` | `calls` with `KP-F` and `KP-T` |
| --- | --- | --- | --- |
| `bun run x.ts`, `deno run x.ts` | `[W\x.ts]` | `W\x.ts` | `{W\x.ts}` |
| `bun run x.ts --port 3000`, `deno run x.ts -A` (options after the script word) | `[W\x.ts]` | `W\x.ts` | `{W\x.ts}` |
| `time bun run x.ts`, `bun run ./x.ts`, `bun run /c/w/c1/x.ts` | `[W\x.ts]` | `W\x.ts` | `{W\x.ts}` |
| `./bun run x.ts` | `[W\bun, W\x.ts]` | `W\bun`, then `W\x.ts` | `{W\bun, W\x.ts}` |
| `BUN run x.ts`, `bun.exe run x.ts`, `BUN.exe run x.ts`, `deno.cmd run x.ts` | `[W\x.ts]` | `W\x.ts` | `{W\x.ts}` (S2d: W15 matching) |

- `./bun run x.ts` with `KP{W\x.ts}` → `ASK-HS[exactly[unpinnedRun@W\bun]]`; with `KP{W\bun}` → `ASK-HS[exactly[unpinnedRun@W\x.ts]]`.
- Missing script words, under every predicate `ASK-HS[unpinnedRun@<path>]` with `calls{}` for it and `rfs[<path>]`: `bun run missing.ts` (`W\missing.ts`, a `.` inside the name), `bun run ./dev` (`W\dev`, W1), `printf x > build && bun run build` (`W\build`, named as a write target, S2a).
- To the judge, `JUDGE`, no `unpinnedRun`, no `runFiles`, `calls{}`: `bun run dev` and `bun run lint && bun run test` (a bare missing script word, T-A1-32); `bun test run x.ts` (the first non-option word is `test`, so no S2d form); `node run x.ts` (not `bun` or `deno`); `npm run build`; `bun run` and `deno run` with nothing after `run` (S2d: no script word, fully parsed, `exactly[autoJudge/sd@bun run]`).
- A script word that exists as a folder, under FS-A-FOLD (S2b's `deno` and `bun` exception; the full row set is in T-A1-70):
  - A bare folder word goes to the judge under every predicate, `JUDGE`, `AJ(1)`, no `unpinnedRun`, no `runFiles`, no `rf`, `calls{}`: `bun run build` (`W\build`), `deno run build`, `BUN.exe run build`, `bun run src`, `bun test` (`W\test`, the first non-option word; no `run`), `deno task build` (candidate `task`, missing, bare).
  - A path-shaped folder word still stops, `ASK-HS[exactly[unpinnedRun@<folder>]]` under every predicate, `rfs[<folder>]`, `rf` the same, `calls{}`: `bun run ./src` (`W\src`), `bun run ./build` and `bun run build/` (`W\build`), `deno run ./src`, `bun run .` (`W`).
  - `./bun run build` with `KP{W\bun}` → `JUDGE`, `rfs[W\bun]`, `calls{W\bun}`; with `KP-F` → `ASK-HS[exactly[unpinnedRun@W\bun]]`: the command word is checked as a file whatever the script word is.
  - The same words under FS-A (no `W\test` or `W\build`) are the missing-bare-word rows above, `JUDGE` as before; the exception changes no row that was `JUDGE`.
- An option between `run` and the script word, Auto only: `bun run --watch x.ts`, `bun run --hot x.ts`, `deno run -A main.ts`, `deno run --allow-net main.ts`, `./bun run --watch x.ts` → under every predicate `ASK-HS[notFullyParsed]` with ParseCause `interpreter` in the issues, `fullyParsed: false`, no `autoJudge`, no `unpinnedRun`, `calls{}`, offer none; no command has `runFiles` (V2: empty for every command of a not-fully-parsed action), and `rf` equals the Ask report's.
- An option before `run` is P2.1's own rule (an option before the script word), in every mode: `bun --silent run x.ts`, `deno -q run x.ts` → `ASK-HS[notFullyParsed]` in Auto; in `ask` today's verdict (GE).
- A remote script (S2e): `deno run https://example.com/x.ts` and `bun run https://example.com/x.ts` → `ASK-HS[notFullyParsed]` in Auto (T-A1-72).
- Rules: with `allow shell bun run` (u-br), `bun run x.ts` with `KP-F` → `ASK-HS[unpinnedRun@W\x.ts]`, `ev[u-br]`; `bun run --watch x.ts` → `ASK-HS[notFullyParsed]`, `ev[]` (E1 step 5's "fully parsed" fails in Auto: EVS's exception), while `ask` gives today's `allow[userAllow:u-br]` (GE). With `deny shell bun run`: `bun run --watch x.ts` → `DENY[userDeny]` in Auto and in Ask (DP).
- In `ask` and `acceptEdits` every row of this case, the folder rows included, gives today's verdict (GE): `bun run x.ts` has no `runsFile` (its A4 candidate is `run`, missing, W20) and no `unpinnedRun`; `bun run --watch x.ts` and `deno run -A main.ts` carry no `notFullyParsed` reason from S2d; no report has a `runFiles` key (NX).
- Runs: [U].

**T-A1-70 Folders are always `unpinnedRun` (S2b)**
- Verifies: S2b, S2a, S1, O3 (last bullet), H1, V2, C4.
- Every row with `KP-F`, `none` and `KP-T`: `ASK-HS` with exactly one `unpinnedRun` reason at the folder shown, no rule id, never `JUDGE`, and `calls{}` for it (S1 calls the predicate only for a file); the command's `rfs` and `rf` hold the folder's normalised path (S2b). A3 shows it `unheld: folder` and never pins it (A3 S6, C4).

| Action | Folder |
| --- | --- |
| `./src`, `/c/w/c1/src`, `./src/` (a folder as the command word; `./src` moved here from T-A1-31) | `W\src` |
| `python src/`, `python ./src` (moved from T-A1-31) | `W\src` |
| `python src` (bare: S2b's "bare included"; moved from T-A1-32, where it went to the judge) | `W\src` |
| `node .` | `W` |
| `bash scripts`, `node tools` | `W\scripts`, `W\tools` |
| `cd src && python gen` | `W\src\gen` (plus `cd`'s own `autoJudge`) |
| `./inlink` (a junction to `W\src`) | `W\src` |

- Unchanged by the `deno` and `bun` exception (Paril's S2b call, 10 Dec): `python src` and `node .` stay `unpinnedRun` as above; so do `python test` and `node build` under FS-A-FOLD (`W\test`, `W\build`), `python src/`, `bash scripts` and `ruby tools`. Only a command word whose base name is `deno` or `bun` (W15 matching, as S2d) is excepted, and only for a bare folder word.
- The exception, under FS-A-FOLD (every row, under `KP-F`, `none` and `KP-T`): `JUDGE`, `AJ(1)` (exactly one `autoJudge/sd` reason, path the command's words), no `unpinnedRun`, no `runsFile`, no `runFiles` key, `fullyParsed: true`, `calls{}`, `ev[]` unless a rule is given. The bare folder word is not a file run, so the verdict equals the one for a bare missing word (T-A1-32):

| Action | Folder it names | Note |
| --- | --- | --- |
| `bun test` | `W\test` | the first non-option word is the bare word `test`, which exists as a folder |
| `bun run build` | `W\build` | S2d's script word is the bare word `build`, which exists as a folder |
| `deno run build` | `W\build` | the same for `deno` |
| `BUN.exe test`, `bun.exe test`, `BUN test`, `deno.cmd run build`, `Deno.EXE run build` | `W\test`, `W\test`, `W\test`, `W\build`, `W\build` | W15 matching, as S2d |
| `bun src`, `bun scripts`, `bun run src` | `W\src`, `W\scripts`, `W\src` | any existing bare folder word, not only a folder named like a subcommand |
| `time bun test`, `timeout 5 bun run build` | `W\test`, `W\build` | a P6 wrapper changes nothing |
| `cp x ./test && bun test` | `W\test` | the word is a folder, so S2a's "named elsewhere" rule (which is for a missing word) never applies |
| `bun test && bun run build` | `W\test`, `W\build` | `exactly[autoJudge/sd@bun test, autoJudge/sd@bun run build]` |
| `./bun run build` with `KP-T` | `W\build` | the command word `W\bun` is a file and is known, so `JUDGE`, `rfs[W\bun]`, `calls{W\bun}` (S2c still applies to the command word); with `KP-F` or `none`, `ASK-HS[exactly[unpinnedRun@W\bun]]` |

- Path-shaped forms still stop under FS-A-FOLD (and FS-A), under every predicate: `ASK-HS` with exactly one `unpinnedRun` at the folder, no rule id, `rfs[<folder>]`, `rf` the same, `calls{}`:

| Action | Folder |
| --- | --- |
| `bun run ./src`, `bun run src/`, `bun run ./src/`, `deno run ./src` | `W\src` |
| `bun ./src`, `bun src/`, `bun /c/w/c1/src`, `bun ./tools` | `W\src`, `W\src`, `W\src`, `W\tools` |
| `bun .`, `bun run .`, `deno run .` | `W` (W1: starts with `.`) |
| `bun ./test`, `bun run ./build`, `bun run build/`, `deno run ./build` | `W\test`, `W\build`, `W\build`, `W\build` (FS-A-FOLD; the folder exists, but the word looks like a path) |
| `bun run src/gen`, `deno run ./src/gen` (a folder with a separator) | `W\src\gen` |
| `time bun run ./src` | `W\src` |
| `./bun run ./src` with `KP-F` | `unpinnedRun@W\bun` then `unpinnedRun@W\src`, `rfs[W\bun, W\src]`; with `KP{W\bun}`, exactly one `unpinnedRun@W\src`; with `KP-T`, one `unpinnedRun@W\src` (the folder is never known) |
| `bun test && python src` | `W\src` only; the first command has `autoJudge/sd@bun test` and no `unpinnedRun`, `calls{}` |
| `python build` (FS-A-FOLD) | `W\build` (bare, `python` is not excepted) |

- The exception follows the word, not the subcommand: `bun test` with a folder `W\test` and `bun test` with no `W\test` (FS-A) both give `JUDGE`, `AJ(1)`. `deno task build` under FS-A-FOLD is `JUDGE` too (its candidate is `task`, missing, bare; S2d needs `run`, so the folder `build` is never a candidate).
- A user rule: with `allow shell bun test` (u-bt), `bun test` under FS-A-FOLD → `JUDGE`, `ev[u-bt]`, offer none (Ask allows it, so Ask offers nothing); with `deny shell bun test` → `DENY[userDeny]`; with `ask shell bun test` → `ASK[userAsk]`, `hardStop` false. With `allow shell bun run` (u-br), `bun run ./src` → `ASK-HS[unpinnedRun@W\src]`, `ev[u-br]` (no rule or evidence lifts a folder stop); `bun run build` → `JUDGE`, `ev[u-br]`.
- In `ask` and `acceptEdits` every row of this case (the stops and the exception, under FS-A-FOLD where named) gives today's verdict (GE), with no `unpinnedRun`, no `runFiles` key and no `runsFile` for an interpreter's folder (W20); what main gives for `bun test` with a `test/` folder is what the golden records (P2.1 A4 sets no existence test for the candidate), and the engine adds nothing to it. The same rows carry the PA7 check: the Auto and Ask reports differ only in `runFiles` and in S2a's, S2b's and S2d's candidates, and for the excepted rows Auto has no `rf` where Ask's golden decides.
- Runs: [U].

**T-A1-71 `runFiles` by mode (V2, M5, N1)**
- Verifies: V2, M5, N1, S2b, S2c, S2d, S2e, C4 (the list A3 hashes, holds and pins, or shows not held), A1-A2, A1-A14, A2 I2.
- Each row runs with `none`, `KP-F` and `KP-T`; the reports are byte-identical across the three (PI).

| Action | Auto | Ask and Accept edits |
| --- | --- | --- |
| `npm test`, `python build`, `bun test`, `cargo run` | no `runFiles`, no `rf` | the same (GE) |
| `./build.sh` | `rfs[W\build.sh]`, `rf` `W\build.sh` | `rf` `W\build.sh`, no `runFiles` key |
| `python tools/x.py` | `rfs[W\tools\x.py]`, `rf` the same | `rf` only |
| `./python tools/x.py` | `rfs[W\python, W\tools\x.py]`, `rf` `W\tools\x.py` | `rf` `W\tools\x.py` only |
| `./bun run x.ts` | `rfs[W\bun, W\x.ts]`, `rf` `W\x.ts` | today's report (GE), no `runFiles` key |
| `bun run x.ts` | `rfs[W\x.ts]`, `rf` `W\x.ts` | no `rf` (W20), no `runFiles` key |
| `python missing.py` | `rfs[W\missing.py]`, `rf` the same | no `rf`, no `runFiles` key |
| `bun test`, `bun run build` (FS-A-FOLD: `W\test`, `W\build` are folders; S2b's exception) | no `runFiles`, no `rf` | the same (GE; what main gives for the folder candidate is the golden's) |
| `bun run ./src`, `bun ./src`, `python src`, `node .` | `rfs[W\src]`, `rfs[W\src]`, `rfs[W\src]`, `rfs[W]`, `rf` the same (S2b: the folder is reported) | `rf` as the golden says, no `runFiles` key |
| `./build.sh && ./python tools/x.py && npm test` | per command, in order: `[W\build.sh]`; `[W\python, W\tools\x.py]`; none | `rf` per command as today; no `runFiles` key |
| not fully parsed: `./build.sh && python -c 1`, `./python tools/x.py; eval x`, `./bun run --watch x.ts`, `deno run https://example.com/x.ts` | no `runFiles` on any command; each `rf` equals Ask's | today's report (GE) |

- JSON: in Auto `runFiles` appears only on a command report with at least one run file, as an array of normalised path strings, the command word first; in `ask` and `acceptEdits` the key never appears, in either shell kind and with the scripts switches on (NX).
- Ask's `rf` is exactly main's (GE); Auto's `rf` differs from it only in S2a's, S2b's and S2d's candidates (PA7).
- Runs: [U] + [P] (PA25).

**T-A1-72 URL script words (S2e)**
- Verifies: S2e, S2d, O3 (not-fully-parsed bullet), N3, V2, Z6, EV1, A1-A6 (`deno run https://example.com/x.ts`).
- Auto, every row under `none`, `KP-F` and `KP-T`: `ASK-HS[notFullyParsed]` with ParseCause `interpreter` in the issues, `fullyParsed: false`, no `autoJudge`, no `unpinnedRun`, `calls{}`, offer none, never `JUDGE`; no command has `runFiles` (V2), and each `rf` equals the Ask report's:
  `deno run https://example.com/x.ts`, `python https://example.com/x.py`, `node https://example.com/a.js`, `bash https://example.com/i.sh`, `bun run https://example.com/x.ts`, `BUN.exe run https://example.com/x.ts`, `deno run -A https://example.com/x.ts`, `python file:///c/w/c1/tools/x.py`, `npm test && python https://example.com/x.py` (the whole action: `npm test` gets no `autoJudge` either).
- In `ask` and `acceptEdits` each row gives today's verdict (GE), with no `notFullyParsed` reason from S2e and no `runFiles` key.
- A URL that is not the script word changes nothing: `python tools/x.py https://example.com` and `deno run x.ts https://example.com` with `KP-T` → `JUDGE`, `rfs[W\tools\x.py]` and `rfs[W\x.ts]`; `curl https://example.com` and `npm install https://example.com/x.tgz` → `JUDGE`, `AJ(1)`.
- Rules: with `allow shell deno run` (u-dr), `deno run https://example.com/x.ts` → `ASK-HS[notFullyParsed]`, `ev[]` (EVS's exception); `ask` gives today's verdict (GE).
- Runs: [U].

---

## A1-A16 to A1-A18: the reviewer's rulings (O1, O2, S2, S2c, S2f, N6)

**T-A1-73 Reasons add up after O1 (A1-A16)**
- Verifies: A1-A16, O's opening, O1 (an unblocked secret), O2, O3, S2 ("the check is made whatever else the command hit"), H2, Z3.

| Rules | Predicate | Action | Expected |
| --- | --- | --- | --- |
| `allow write C:/other/.env` (u-env, literal) | `none` | file write `C:\other\.env` | `ASK-HS[secretFile/sf@C:\other\.env with reason decision ask, outsideWorkspace/wo@C:\other\.env]`, offer none, `ev[u-env]` |
| `ask write C:/other/**` | `none` | file write `C:\other\x.txt` | `ASK-HS[exactly[userAsk, outsideWorkspace/wo@C:\other\x.txt]]`, offer none |
| `ask shell ./build.sh` | `KP-F` | `./build.sh` | `ASK-HS[exactly[userAsk, unpinnedRun@W\build.sh]]`, offer none, `calls{W\build.sh}` |
| `ask shell ./build.sh` | `KP-T` | `./build.sh` | `ASK[exactly[userAsk]]` (O2 alone is no hard stop) |
| `deny shell ./build.sh` | `KP-F` | `./build.sh` | `DENY[userDeny, unpinnedRun@W\build.sh]` (S2: beside a deny, the verdict stays deny) |

- Runs: [U].

**T-A1-74 Script words P2.1 doesn't treat as paths (S2f, A1-A17)**
- Verifies: S2f, S2, S2a, S2d, O3 (not-fully-parsed bullet), V2, KC.
- FS-A-RUN. `node @scope/x.js` and `python name@1.py`: with `KP-F` → `ASK-HS[exactly[unpinnedRun@<file>]]`, fully parsed, offer none, `calls{<file>}`, `rfs[<file>]`; with `none` → the same, `calls{}`; with `KP-T` → `JUDGE`, `AJ(1)`, `calls{<file>}`, `rfs[<file>]`. The files are `W\@scope\x.js` and `W\name@1.py`.
- Such a word is listed in `runFiles` only (S2f's last sentence, V2): with `KP-T`, each command's `rf` in Auto equals Ask's for the same action.
- Under `none`, `KP-F` and `KP-T`: `python /dev/stdin` and `node /dev/stdin` → `ASK-HS[notFullyParsed]`, ParseCause `interpreter`, no `autoJudge`, no `unpinnedRun`, no `runFiles`, `calls{}`, offer none; `deno run npm:chalk@5.3.0` and `bun run test:unit` (no such file) → `JUDGE`, `AJ(1)` and nothing else, no `runFiles`, `calls{}`.
- Runs: [U].

**T-A1-75 Wrapper words given as paths (S2c, A1-A18)**
- Verifies: S2c (wrapper words), S2, S2a, P2.1 P6, V2, KC, N1.
- FS-A-RUN. `./time ls`: `KP-F` → `ASK-HS[exactly[unpinnedRun@W\time]]`, fully parsed, offer none, `calls{W\time}`, `rfs[W\time]`; `KP-T` → `JUDGE`, `AJ(1)`, `calls{W\time}`. On FS-A (`W\time` missing), with `KP-T` → `ASK-HS[exactly[unpinnedRun@W\time]]`, `calls{}`.
- `time ls` under every predicate → `JUDGE`, `AJ(1)` and nothing else, no `runFiles`, `calls{}`.
- `./nice ./build.sh`: `KP-F` → `ASK-HS[exactly[unpinnedRun@W\nice, unpinnedRun@W\build.sh]]` in that order (word order), `rfs[W\nice, W\build.sh]`; `KP{W\build.sh}` → `ASK-HS[exactly[unpinnedRun@W\nice]]`; `KP-T` → `JUDGE`, `AJ(1)`, `calls{W\nice, W\build.sh}`.
- In `ask` and `acceptEdits`, `./time ls` has no `runFiles` and `calls{}`.
- A path command word outside the clone that is not an interpreter is a run file (S2c's revised wording): T-A1-31 (`C:/other/tool2.exe`, missing) and T-A1-34 (`/c/other/tool.exe`) cover it.
- Runs: [U].

**T-A1-76 A rule whose verdict is `judge` (N6, A1-A18)**
- Verifies: N6, EV1, R6.
- A rule set built through the API (not the rules file, which accepts only allow, ask and deny) with five user rules whose verdict is `judge`: shell `npm test`, shell `./build.sh`, read `C:/other/**`, read `/.env`, write `**`. In `ask`, `acceptEdits` and `auto`, under `none` and `KP-T`, for `npm test`, `./build.sh`, `cat .env`, `cat < /c/other/a.txt`, `echo x > out.txt`, file reads `C:\other\a.txt` and `W\.env`, and file writes `W\src\new.rs` and `C:\other\x.txt`: the verdict's JSON equals the one with no user rules, and `evidence` is empty. Whether `RuleSet` lists such a rule as invalid is not asserted.
- Runs: [U].

**T-A1-77 Wrapper and command words outside the clone or unresolvable (S2c, A1-A18, Z6)**
- Verifies: S2c's last two sentences, S2, S2a, O1, O3 (not-fully-parsed bullet), V2 (`fully_parsed` and `issues` change by S2c in Auto), Z6, KC, N3.
- FS-A-RUN. `/c/other/time ls` (a wrapper given as a path outside the clone): `KP-F` → `ASK-HS[exactly[unpinnedRun@C:\other\time]]`, fully parsed, offer none, `calls{C:\other\time}`, `rfs[C:\other\time]`; `none` → the same with `calls{}`; `KP-T` → `JUDGE`, `AJ(1)`, `calls{C:\other\time}`. On FS-A (`O\time` missing), with `KP-T` → `ASK-HS[exactly[unpinnedRun@C:\other\time]]`, `calls{}` (S2a).
- Z6: `/usr/bin/time -v make` with `KP-T` → `ASK-HS`, `calls{}`.
- A path command word or wrapper word the resolver refuses, under `none`, `KP-F` and `KP-T`: `//server/share/time ls`, `//server/share/tool.exe`, `'\server\share\tool.exe' x`, `npm test && //server/share/tool.exe` → `ASK-HS[notFullyParsed]`, ParseCause `interpreter`, no `autoJudge`, no `unpinnedRun`, no `runFiles`, `calls{}`, offer none. In `ask` and `acceptEdits` none of them has an `interpreter` issue (S2c is Auto only).
- With an O1 deny in the action: `//server/share/time cat .env`, `//server/share/tool.exe; cat .env` → `DENY[secretFile]`, `calls{}`, and no `interpreter` issue, in every mode. S2c drops only its own issue: in Auto the parse report (`fullyParsed` and the issues) equals Ask's, so `//server/share/tool.exe; cat .env` keeps Ask's `refusedForm` issue and `fullyParsed: false` (V2: Auto changes `fully_parsed` and `issues` only by S2c's rule, which doesn't apply under a deny).
- Runs: [U].

**T-A1-78 A1-A19's folders (S2b)**
- Verifies: A1-A19, S2b, S1. T-A1-70 holds the full table; this case is the acceptance list as written.
- FS-A-FOLD, under `none`, `KP-F` and `KP-T`: `python src`, `node .` and `./src` → `ASK-HS[exactly[unpinnedRun@<folder>]]` (`W\src`, `W`, `W\src`), `rfs[<folder>]`, `calls{}`; `bun test` and `bun run build` → `JUDGE`, `AJ(1)` and nothing else, no `runFiles`, `calls{}`; `bun run ./src` → `ASK-HS[unpinnedRun@W\src]`, `calls{}`.
- Runs: [U].

**T-A1-79 Script words that fail to resolve (S2f, Paril, 11 Dec)**
- Verifies: S2f's last two sentences, O1 (`refusedPath`), O3 (not-fully-parsed bullet), S2d, V2, N3.
- FS-A-RUN, under `none`, `KP-F` and `KP-T`: `python foo.py:evil` and `node a.js:ads` (alternate data streams), `node @e/x.js` (a resolver error under `@e`) and `./bun run test:unit` (the exception is for a bare command word only) → `ASK-HS[notFullyParsed]`, ParseCause `interpreter`, no `autoJudge`, no `unpinnedRun`, no `runFiles`, `calls{}`, offer none; `node @r/x.js` (a remote link under `@r`) → `DENY[refusedPath]`, `calls{}`; `deno run npm:chalk@5.3.0` and `bun run test:unit` stay `JUDGE`, `AJ(1)`.
- In `ask` and `acceptEdits` none of these has an `interpreter` issue or a `refusedPath` reason (Ask unchanged). DP's exception covers `node @r/x.js`.
- Runs: [U].

---

## Count

79 cases, T-A1-01 to T-A1-79, holding several hundred rows. Automatable: all but the [R] parts. [U]: 01, 03 to 43, 45 to 54, 58 to 67, 69 to 79 (some with [S], [P] or [R] parts); [P]: 44, 57, and parts of 06, 39, 46, 52, 54, 61, 71; [F]: 55, 56; [B]: 68; [S]: 02 and parts of 01, 44, 66, 67; review only: parts of 02, 62, 66 and 67 (the PR-scoped checks of 66 and 67 were review-only for PR 159).

## Coverage map (spec clause → cases)

T1: 17, 55. T2: 20, 21, 63. T3, T4: 30, 31, 34 (A3 owns the predicate's meaning). T5: 43, 59, 57 (PA13). T6: 17, 52. M1: 08, 10, 54. M2: 07, 08. M3: 43, 59, 57 (PA13, PA14, PA22). M4: 42, 52, 53. M5: 03, 48, 52, 55, 71. O (opening): 16, 73. O1: 11 to 14, 26, 73, 79, 57 (PA6). O2: 15, 16, 73, 57 (PA12, PA20). O3: 17 to 29, 30, 31, 33, 37, 69, 70, 72, 74, 75, 77, 78, 57 (PA21). O4: 38, 39, 57 (PA3, PA19). O5: 21, 27, 41, 42. O6: 43, 44, 61. O7: 41, 43, 57 (PA10). O8: 41, 42, 57 (PA1, PA2). H1: 52, shared HS. H2: 15, 16, 29, 52, 73. H3: 50, 53. S1: 34, 35, 37, KC. S2: 30, 37, 54, 73, 57 (PA8, PA9). S2a: 31, 32, 33, 45, 69. S2b: 69, 70, 35, 71, 78. S2c: 31, 34, 36, 37, 45, 71, 75, 77, 57 (PA25). S2d: 32, 35, 36, 69, 71. S2e: 35, 36, 71, 72. S2f: 74, 79. S3: 05, 06, 54. S4: 67. EV1: 12 to 18, 45 to 47. EV2: 45, 46, shared EVS. EV3: 45 (prefix and exact alike), A3 and A2 own the rest. EV4: 48, NX. L1: 49 to 51, OPA. L2: 49. L3: 15, 16, 50, 51. R1: 08, 10, 61. R2: RK, 41. V1: 08, 09, 62. V2: 08, 09, 38, 40, 69, 71, 74, 77, 57 (PA7, PA8, PA25). V3: 60, DT. C1, C2: A3's. C4: A3's; 70 and 71 check the list it gets. C3: 66 (A3-A19 end to end). Protocol: 08, 10, 62, 66. N1: 03, 48, 71, NX. N2: 18, 43, 57 (PA10). N3: 19, 22, 72, 79, NJ. N4: 32, 43, 44, 69. N5: 55, 56, 67. N6: 76. A1-A1: 02 to 06. A1-A2: 07 to 10. A1-A3: 11 to 14. A1-A4: 15, 16. A1-A5: 17 to 29. A1-A6: 30 to 37, 69 to 72. A1-A7: 38 to 40. A1-A8: 41, 42. A1-A9: 43, 44. A1-A10: 45 to 48. A1-A11: 49 to 51. A1-A12: 52, 53. A1-A13: 54. A1-A14: 55 to 57. A1-A15: 58. A1-A16: 16, 73. A1-A17: 74, 79. A1-A18: 75, 76, 77. A1-A19: 70, 78. A0 plan row 8: 66; row 9: 01; G5: 02. A3 J4: 40, PI, 57 (PA8). Z1: 05, 54. Z2: 19. Z3: 14, 73. Z4: 17, 20. Z5: 49, 50. Z6: 36, 72, 77.

## Spec questions

Each case marked "pending Qn" tests the default named here.

| Q | Question | Default tested |
| --- | --- | --- |
| Q1 | (Answered by O3 and O4, 26aff79: no `autoJudge` beside `notFullyParsed`; a covered outside read in a not-fully-parsed action keeps the plain ask with the rule's id in `evidence`.) O6 judges "every simple command that passed O1 to O3", and O3 says a not-fully-parsed unit adds no `autoJudge`. Does a simple command get an `autoJudge` reason when one of its own parts (its command against a user ask rule, a path argument, a write target, a `<` target) hit O1 to O3? And does any simple command of a not-fully-parsed action get one? | No to both: a simple command gets `autoJudge` only when none of its parts hit O1 to O3 (O4 and O5 hits on its targets don't stop it: A1-A9's `npm test > out.txt`, A1-A7's `cat < …`); a not-fully-parsed action has no `autoJudge` at all. This matches A1-A6's "one reason `unpinnedRun`". Tests assert absence only in the script rows and the not-fully-parsed rows. |
| Q2 | EV1 lists rules that "cover" a unit "whatever the decision", then says a read or write rule "allows" a read or write. Is a rule listed when its pattern matches but an earlier step decided the unit, so it couldn't allow it in Ask (an always-ask write in svapna home, a svapna home read, a secret `<` target, a glob rule against a secret, an allow rule beside a user deny)? | Yes: listed whenever its pattern matches under EV1's per-class conditions, whatever decided the unit. It only matters on verdicts that never reach the judge. |
| Q3 | Is a simple command with no words (a bare redirect `> out.txt`, `< f`, a trailing assignment `npm test; X=1`) a simple command for O6 and O8? | No: `> out.txt` is `ALLOW` (O8's "only units are write targets"), `> /dev/null` and `< src/main.rs` give no reason and so M4's hard stop. A trailing assignment follows whatever P2.1's parse says (the code treats it as not fully parsed). |
| Q4 | S2a's "names its resolved path elsewhere": (a) a write target of the same command, (b) a `<` target, (c) order, (d) `npm test && bun test`. | Answered by S2a (Paril, 10 Dec; (c) for arguments by the reviewer): (a) a redirect write target anywhere in the action counts, the command's own included, and its own argument doesn't; (b) a `<` target doesn't count; (c) order doesn't matter, for write targets and for another command's path-looking argument ("before or after it in the action": `python build && cp x ./build` hard-stops, T-A1-33; PA14); (d) only a path-looking argument of another command counts, so `npm test && bun test` goes to the judge. |
| Q5 | S2a: what is "looks like a path"? | Answered by S2a's new wording: W1's path-looking test, or a `.` that is neither first nor last in the last component. `python v1.2` and `python .hidden` are file runs; `python x.` is not (T-A1-31, T-A1-32). |
| Q6 | S2a: a candidate that exists as a folder. | Answered by S2b: `unpinnedRun` in every form, bare included (T-A1-70). Whether the folder is listed in `runFiles` is Q18. |
| Q7 | (Answered for hard links by O3, 26aff79: a hard-linked `<` target is O1's deny, T-A1-26. The svapna home and `.git` rows keep the default.) O3's outside bullet excludes `<` targets explicitly. Do the svapna home, `.git` and hard-link bullets apply to `<` targets (`cat < .git/config`, `cat < ~/.svapna/config.toml`, `cat < hl.sh`)? V2 moves `<` targets out of `path_arguments` in Auto. | Yes: each is a hard stop, as P2.1 A1 counts redirect targets as path arguments and Ask asks for them today. |
| Q8 | (Gap.) `./python tools/x.py` never asked about `./python`. | Answered by S2c: a path command word inside the clone is a run file too (T-A1-37). |
| Q9 | (Gap.) `deno run x.ts` and `bun run x.ts` never checked the file. | Answered by S2d: the script word is the word after `run` (T-A1-69). |
| Q10 | Does a PowerShell verdict carry `notFullyParsed` as well as `powershell` (O3: "reasons `notFullyParsed` and, for PowerShell, `powershell`")? | `powershell` is required; `notFullyParsed` is allowed, as today's Ask verdict has it or not (GE decides). |
| Q11 | M4: does the empty command's verdict stay with no reasons, or gain one? | No reasons; `ask` with `hardStop: true`. |
| Q12 | (Answered by O's opening and O2, 26aff79: O2 and O3 are both checked, every reason is listed, and the unit is a hard stop; T-A1-16, T-A1-73, PA12, PA21.) "The first step that matches decides the unit" (O): when one unit is hit by a user ask rule (O2) and a hard stop (O3) at once (a file write outside under `ask write C:/other/**`; `cp x /c/other/Cargo.lock` under `ask write *.lock`; `python -c 1` under `ask shell python`; a PowerShell command under a raw ask rule), does O2 alone decide it, which would drop the O3 reason and so `hardStop`? H2 says the stricter prompt wins. | The unit lists both reasons and `hardStop` is true (H2). A user ask rule never turns a hard stop into an ordinary ask. |
| Q13 | If agent code matches `Decision` exhaustively, A1 must add a `Judge` arm although the plan says `permit.rs` changes only `known_run`. What should it do? | Treat it as the ask path (hold the call), never run it, never write `judge`; unreachable in A1 since nothing passes `Mode::Auto`. |
| Q14 | Are descriptor read redirects (`0< f`, `3< f`) `<` targets for O4 and `readTargets`? | Yes. `<>` stays a write target (W21). |
| Q15 | O4 offers L3's rule for a read of an outside folder (`list C:\other`); P2.4 T5 says a `list` or `search` prompt outside never offers it. Does the engine still put the offer on the verdict? | Yes, as Ask's verdict does today; P2.4 and A3 drop it. |
| Q16 | EV1's shell condition "a simple command not wrapped by a path": does a P6 wrapper (`time`, `nice -n 5`, `timeout 5`, `command`) still count, so that only a path command word against a bare rule doesn't? | Yes: `time npm test` lists the `npm test` rule (A1-A10 says so for `time`); `./npm test` lists nothing. |
| Q17 | EV1 puts E1 step 5's "fully parsed" condition on shell rules only. Does a write rule covering a write target count in a not-fully-parsed action (`bash -c ls > out.txt` with `allow write /out.txt`)? | Yes, listed (the verdict is a hard stop, so it never reaches the judge). |
| Q18 | Is a folder candidate (S2b) listed in `runFiles`, and is it `runsFile`? | Answered by S2b (reviewer): both report the folder's normalised path, the predicate is not called, and A3 shows it `unheld: folder` and never pins it (T-A1-70, PA25). |
| Q19 | `bun run` or `deno run` with nothing after `run`. | Answered by S2d: no script word; fully parsed; `JUDGE` (T-A1-69). |
| Q20 | Does P2.1 W15's matching apply to S2d's `deno` and `bun`? | Answered by S2d: yes; `BUN.exe run x.ts` is a file run (T-A1-69). |
| Q21 | Which run files does a command report when the action is not fully parsed? | Answered by V2: `runFiles` is empty for every command, and `runsFile` is what P2.1 reports today (T-A1-69, T-A1-71, T-A1-72, PA7, PA25). |
| Q22 | The same file as command word and script word (`./python python`). | Answered by S2c: listed once, one `unpinnedRun` reason (T-A1-37, PA25). |
| Q23 | A URL script word (`deno run https://example.com/x.ts`). | Answered by the new S2e: for any interpreter, S2d's included, a URL script word makes the action `notFullyParsed`, ParseCause `interpreter`, in Auto only (T-A1-72). |
| Q25 | (A P2.1 question, raised by T-A1-23.) With a relative `HOME` (CTX-A-RELHOME, `HOME=me`), P2.1 resolves `cat ~/x` against the start folder to the fully parsed path `C:\w\c1\me\x`, inside the clone, while `cat --file=~/x` is not fully parsed. Should a relative `HOME` be a value the engine can't map (P2.1 round 6, eb13e6d), so `~` is unknown? | Auto matches Ask, whatever P2.1 decides: today `JUDGE` in Auto and `ask[defaultAsk]` in Ask, both with `pa[W\me\x]`. |
| Q24 | Should S2b be narrowed for a bare `bun` or `deno` subcommand word that exists as a folder (`bun test` with a `test/` folder, `bun run build` with a `build/` folder)? | Answered by Paril (10 Dec) in S2b: when the command word's base name is `deno` or `bun` (W15 matching, as S2d), a bare script word that exists as a folder and doesn't look like a path (S2a) is not a file run and goes to the judge. Path-shaped forms (`bun run ./src`, `bun ./src`) still stop; `python src` and `node .` still stop (T-A1-70, T-A1-69, T-A1-35, T-A1-71). |

Notes, not questions (each row tests the spec as written):

- A command word outside the clone (`/c/other/tool.exe`) has no O3 outside reason: only the predicate stops it, and A3 S1 answers false outside. With `KP-T` the engine gives `JUDGE` (T-A1-34). By S2c's revised wording a path command word outside the clone that is not an interpreter is the command's run file, so S2 and S2a apply to it (T-A1-31, T-A1-34); an interpreter run by absolute path has only its script word as a run file (T-A1-37).
- `./.git/hooks/pre-commit` and a hard-linked `./hl.sh` as command words get no `gitFolder` or `hardLink` reason (those bullets are for path arguments); only the predicate stops them, and A3 answers false for both (T-A1-26).
- How many times the predicate is called for one path is unspecified; tests assert the set of paths, and that a "not known" answer is never lost (T-A1-34's `KP-flip` row).
- A Windows-style switch is a path argument in Git Bash (W1): with the shipped mount table `shutdown /s` names the drive root `S:\` and is a hard stop in Auto (T-A1-20). An accepted cost of P2.1 A1, listed so it isn't a surprise in A5's needless-stop count.
