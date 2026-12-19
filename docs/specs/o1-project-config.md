# Spec O1: the project config store and protocol

**Status:** Fable- and Antigravity-reviewed; Paril answered every open item 18 Dec by accepting the recommendations (PR content not yet reviewed by him). Earlier: reviewed and decided by Paril, 13 Dec 2026 (base main 9d36957). All 14 open questions (`O1-Q1` to `O1-Q14`) are settled under Decisions at the end, incorporating the review tightenings below. The `O1-` prefix keeps them apart from Paril's Q1 to Q15 of 11 Dec, which plain "Qn" means here.

**Package:** O1 of V2.3 (issue #138), in the [package plan](../plans/v2.3-packages.md) of 11 Dec. **Decided design:** [onboarding-and-gates.md](../deep-dives/onboarding-and-gates.md) sections 1, 2, 5, 6 and 7; Paril's calls Q3, Q4, Q9, Q12 and Q15; the reviewer's settled items S2, S10, S12, S13, S17, S18, S21 and S22 (Paril, no veto, 11 Dec); [architecture.md](../architecture.md) sections 3 and 5. **Builds on:** P1.1 (wire conventions, generated TypeScript P2), P1.2 (layout D, ids D4, whole files R5, lock retries R6, config edits S13 and S35), P1.4 (slots C1, budgets C4, H10), P1.6 I2 (latest-only notifications), P2.1 R2 and R5 (globs; svapna home always asks), P2.4 (the rules file R2 to R7, the pipe caller check C), P2.6 L1 (the relay's allow-list), A1 O3 (a hard stop in Auto), A3 M4 and M5 (`auto/<projectId>.json` and its acknowledge method, the pattern for a per-project file).

Since 11 Dec Auto is released (`AUTO_RELEASED = true`, Paril), so the plan's line "the Auto default works in dev builds only" no longer holds. O1 stores `auto` like any other value (O1-Q10); O8 applies A3 M7 when a chat is created (S26).

## What this package delivers

Each project gets one settings file in svapna home, beside its identity file. It holds the project's checks, completion criteria, the two gate-surface lists, critical paths, the install command, ignored files to copy, and four knobs. svapna checks every value against its cap and tracks the file's hash. An edit made outside the app is held until the user acknowledges it in the app, with the changes listed field by field. A file svapna can't use never falls back to looser settings. Only the app writes the file, over the authenticated pipe, and the user's comments and unknown keys survive. The protocol gains get, set, acknowledge and a status notification. A second PR puts a short summary of the checks, criteria and critical paths into the agent's context slot, byte-identical while the config is unchanged.

O1 runs nothing from the config and decides nothing about the gate. O2 to O9 read it through the interfaces in I.

Two PRs (plan, O1): PR1 is C, H, W, P, Y and I (`svapna-store` layout paths and `list_projects` skip, `svapna-agent` `ProjectConfigBook` beside `rules.rs`, `svapna-policy` repo-glob validator and tests, `svapna-protocol`, `svapna-ipc`, `svapna-daemon`, `relay.rs`, per O1-Q13). PR2 is X (`svapna-agent` context slot). PR2 builds against O0-P's agreed text (plan, "One prompt change"). No spike comes first (plan, O1).

## The file (C)

- **C1 Where.** `projects/<projectId>.config.toml` under svapna home, beside `projects/<projectId>.json` (S2). Its path is built only from a validated project id (P1.2 D4). `list_projects` skips it and the state file (H2) without a warning. svapna writes nothing into the user's repo or clone (P1.2 N1; deep dive "What is explicitly not built").
- **C2 Format.** TOML in UTF-8, a UTF-8 BOM accepted and kept, LF or CRLF. Keys are camelCase, as in the rules file (P2.4 R2) (O1-Q1):

  ```toml
  v = 1

  defaultMode = "ask"      # ask, acceptEdits or auto
  gateRetries = 2          # 0 to 10
  escalation = "ask"       # ask or showPlan
  reviewMinimum = "auto"   # auto, approve or inspect

  criteria = """
  The result does what I asked.
  """

  testFiles = ["tests/**", "**/*_test.go"]
  checkConfig = ["jest.config.*", ".github/workflows/**"]
  criticalPaths = ["src/auth/**"]

  install = "pnpm install --frozen-lockfile"
  copyIgnored = [".env"]

  [[test]]
  name = "unit tests"
  command = "pnpm test"
  folder = "."
  timeoutMinutes = 10

  [[constraint]]
  name = "types"
  command = "pnpm tsc --noEmit"
  ```

- **C3 Fields.** A missing field takes its default; a check's `name` and `command` are required. "Characters" are Unicode scalar values, as S14 and P2.4 T4 count them. "One line" means no CR or LF. `test` and `constraint` accept either `[[test]]` / `[[constraint]]` arrays of tables or inline arrays of tables (`test = [{ ... }]`), as the rules file does (P2.4 R2).

  | Field | Type | Default | Rule |
  |---|---|---|---|
  | `v` | integer | required | Must be 1 (P2.4 R5) |
  | `test` | check tables | empty | Layer 3, run in file order (deep dive 6, 8); at most 20 (O1-Q2) |
  | `constraint` | check tables | empty | Layer 4, commands only (S5); at most 20 (O1-Q2) |
  | check `name` | string | required | 1 to 80 characters, one line, non-empty after trimming, no leading or trailing whitespace, unique across both lists (O1-Q2). Names are compared exactly, by scalar values, case-sensitively, with no normalisation: for uniqueness, and for matching in H6 and W6; `Unit` and `unit` are two checks (Z17) |
  | check `command` | string | required | 1 to 500 characters, one line, non-empty after trimming: S12's proposal rule, kept for the file (O1-Q2) |
  | check `folder` | string | `.` | 1 to 260 characters, one line, non-empty after trimming; relative to the clone's root: no drive, no leading separator, no `..` component, no `:` (O1-Q1, O1-Q2). No leading or trailing whitespace. Components split on both `/` and `\`; no empty component, and no component that ends in a space or a dot other than a folder that is exactly `.`, since Win32 strips trailing dots and spaces (Z1); `./src` and `src/.` are refused (Z16). Whether it exists is O3's check |
  | check `timeoutMinutes` | integer | 10 | 1 to 60 (S10) |
  | `criteria` | string | empty | At most 1,000 characters (S13); line breaks allowed. Toward the 1,000, each line break counts as one character, whether the file has LF or CRLF, whatever the TOML library returns (Z19). Empty or only whitespace means no criteria, so no completion judge (Q12) |
  | `testFiles` | globs | empty | Gate surface: test files (Q9) |
  | `checkConfig` | globs | empty | Gate surface: check config (Q9) |
  | `criticalPaths` | globs | empty | Deep dive 6 |
  | `copyIgnored` | globs | empty | Ignored files to copy (deep dive 5) |
  | `install` | string | empty | Empty means none; else 1 to 500 characters, one line, non-empty after trimming (O1-Q2) |
  | `defaultMode` | `ask`, `acceptEdits`, `auto` | `ask` | Q4 |
  | `gateRetries` | integer | 2 | 0 to 10 (Q4) |
  | `escalation` | `ask`, `showPlan` | `ask` | Q4 |
  | `reviewMinimum` | `auto`, `approve`, `inspect` | `auto` | Q4, Q13. That it can only raise the floor is O6's rule (S7) |

- **C4 Globs.** Each entry has 1 to 300 characters, non-empty after trimming, with no leading or trailing whitespace, and each list at most 200 entries (O1-Q2). An entry must pass `svapna-policy`'s repo-glob check (`validate_repo_glob`, built on P2.1 R2's matcher): it compiles (no empty pattern, `!` negation, unclosed `[` or `..` component), is workspace-anchored (rejecting `~`, `~/`, `~\`, and drive prefixes), has non-empty path segments (rejecting bare `/`, `\` or `/.`), has no `:` anywhere (rejecting drive-relative `C:foo`), has no UNC (`\\` or `//`) prefix (S22), and holds no control character other than tab (C5). The `..` and empty-segment checks split on both `/` and `\` (Z2). Matching them, case-insensitively with P2.1's matcher (S22), is the readers' (O2, O4, O6). A list may hold the same entry twice; it reads, and is written, as sent (Z25).
- **C5 Characters.** No field holds a control character (Unicode category Cc) other than tab, and line breaks in `criteria`, where LF and CRLF are allowed and a lone CR is refused (Z11). Bidi controls are allowed; wherever they are shown they are escaped (P2.6, S12) (O1-Q2). C5 applies to C3's fields only. An unknown key's name and value are not fields: they are never checked, the key is ignored and listed (C6), and its name is escaped where shown (O9 E1) (Z20).
- **C6 Unknown keys,** at any level including inside a check table, are ignored when read and kept when written (P2.4 R2; plan, O1). The status lists them (P4): top-level unknown keys and tables by top-level key name, and unknown keys inside check tables as `test[i].<key>` or `constraint[i].<key>` (0-based index), sorted and capped at 100 entries.
- **C7 Left out** (plan, O1): no completion-judge on/off knob (Q12); no isolation, separate test writer or plan-review field (Q15); no preferences or memory-seed field (Q3); no shell choice (the machine's shell runs the commands, P2.3 B2; the onboarding form names it, S17); no "run these checks without asking" tick (it writes rules, deep dive 7); no install time limit (O1-Q14). The one-tick default criterion "the result does what I asked" is stored as criteria text, not as a flag (Q12; O1-Q1). A key with one of these names is an unknown key (C6).
- **C8 Unusable file.** The file is `unreadable` (H4) when it is not valid TOML (a duplicate key included), not UTF-8, empty, has a missing, non-integer or other `v`, has a field of the wrong type, breaks any rule in C3 to C5, is over 1 MiB, is still locked after 2 seconds (P1.2 R6), or fails with another I/O error (such as permission denied or a directory at the path). Reading uses a bounded read (`take(1 MiB + 1)`), never an unbounded read, so an oversized file can't exhaust memory before `tooLarge` triggers. No value falls back to its default, so a typo can never loosen a setting (P2.4 R5's rule for deny and ask rules) (O1-Q3; O1-Q2 for the size). The status names the first problem (P4). The project is also `unreadable` while its state file can't be opened (H2), with `problem.kind` `locked` or `io`. A problem of the config file itself is named first.
- **C9 No file** means every default, with `exists: false`. That is "a project with no config", where O7 offers its card (deep dive 2). V1 projects start there; nothing is migrated.

## Hash and state (H)

- **H1 Hash.** The SHA-256, lowercase hex, of the file's bytes as read (P2.4 R6); `null` when there is no file, and when the bytes weren't read whole (`tooLarge`, `locked`, `io`) (Z10).
- **H2 State file** (O1-Q4). `projects/<projectId>.config.state.json`, a whole file (P1.2 R5): `{ v: 1, hash, text, at }`. `hash` and `text` are the file as svapna last wrote it (W) or the user last acknowledged it (P3): `text` is its exact content, BOM included, so the changes can be listed (S2). `at` is the RFC 3339 UTC time. Reading the state file uses a bounded read (3 MiB; Paril, 18 Dec, AGY-O1-P1); a missing, oversized, damaged or newer state file, one whose `v` is not exactly 1, one whose `text` is over 1 MiB or doesn't parse and pass C2 to C8 (Z6), one with `null` `hash`/`text`, or one whose `text` does not hash to its `hash`, counts as nothing recorded (P2.4 R6). A state file that is there but can't be opened, because it is still locked after 2 seconds (P1.2 R6) or fails with an I/O error other than not found, is not nothing recorded: the record is unknown, the project is `unreadable` (H4), and the state file is tried again at every read (H3). So a deleted config never reads as `ok` with the defaults while the record can't be seen. `hash` must be the digest in lowercase hex exactly; uppercase counts as nothing recorded. A missing or non-string `at` counts as nothing recorded; its format is not checked. Unknown extra keys are ignored (Z23). The daemon reads it when the project's config is first needed and keeps it in memory, as the rules code does. Tampering with it while the daemon is stopped is architecture section 8's same-user risk (P2.4 R6).
- **H3 Reading.** The daemon reads the config when a reader first needs it (I1), and again whenever its size or modification time has changed, or whenever its cached state is `unreadable`, so an outside edit or fix is noticed at the next read without a watcher (P2.4 R3). `projectConfig.get` (P1) always re-reads bytes unconditionally, bypassing the size/mtime cache so a same-size edit within one timestamp tick is still caught.
- **H4 States** (P2.4 R5, R6):
  - `unreadable`: C8, or a state file that can't be opened (H2). It wins over `changedOutside`.
  - `ok`: the file's hash is the recorded one, or there is no file and nothing recorded.
  - `changedOutside`: anything else. That covers an edit made outside the app, a file with nothing recorded (svapna didn't write it), and a missing file whose hash was recorded.

  A file that becomes readable again is `ok` only with the recorded hash.
- **H5 While held.** While the state is `changedOutside` or `unreadable`, no check or install command from the file runs, the gate stops on the acknowledge card, every floor is at least `approve`, and new chats start in Ask (S2). Those rules are O2's, O3's, O6's and O8's; O1 gives them the state (I1). The agent's slot keeps the acknowledged content (X1).
- **H6 Changes listed** (O1-Q5). For `changedOutside`, the status lists the changes from the recorded content to the file, field by field. Values are compared as read, defaults filled in, so writing out a default is no change; `criteria` is compared after replacing CRLF with LF and trimming, matching C3 and X2.
  - A knob, `criteria` or `install`: `changed`, with both values.
  - A glob list: one `added` or `removed` per glob. Order is ignored. Glob lists are compared as sets, so a duplicate adds no entry (Z25).
  - A check list, checks matched by name: `added` or `removed` per check; `changed` per differing `command`, `folder` or `timeoutMinutes`; and one `changed` with attribute `order` when the checks in both run in another order.

  An added or removed check lists one entry per attribute (`command`, `folder`, `timeoutMinutes`), with the value in `after` for added and `before` for removed, so an outside-added command shows on the acknowledge card. `before` and `after` are strings. For `order`, `check` is absent, and `before` and `after` are the check names joined by one LF, in run order; a name is one line (C3), so LF can't occur inside one (Z14). `order` is judged over the checks present in both lists only. `criteria` values are shown as compared. `changes` follow C3's field order. A glob list's entries are sorted by glob text (scalar-value order). Within `test`, then `constraint`, entries come: the checks of the file in file order (added and changed ones), then removed checks in the recorded content's order, then the `order` entry last (Z3, Z15).

  With nothing recorded, the file is compared with the defaults. A deleted file compares as the defaults, so its globs and checks show as `removed` and its other values as `changed` back to their defaults. An edit to comments, formatting or unknown keys alone is still `changedOutside`, with an empty list.
- **H7 Deleted or never created** (O1-Q6). Acknowledging a deleted file removes the state file (H2) and clears the in-memory record, so the project is back to "no config" (C9) with `acknowledged: null` (I1), exactly as if the file had never been made. A state file already gone counts as removed; one that can't be removed is handled as W2 handles a failed state write (Z13).
- **H8 One lock per project** (Z4). `view`, `get`, `set` and `acknowledge` run under one per-project lock, so no reader sees the gap between the config's rename and the state update. W2's and P3's re-reads hash the file's bytes every time, bypassing H3's size and time cache.

## Writes (W)

- **W1 Who.** Only `projectConfig.set` writes the file, and only the app calls it, over the authenticated pipe. P2.4 C1 refuses any caller inside the agent's job, so no agent process can reach it (P2.4 C2; deep dive 1). O7's Skip and Accept and O9a's settings page all write through it. Any other write to the file, by a person or by an agent action the user allowed (Y3), is a change outside the app (H4).
- **W2 Path.** P2.4 R4's TOML path, serialised per project: re-read the file just before writing; apply the final values; keep comments, order, unknown keys, line endings and the BOM; write a temporary file, flush it to disk and rename it over the file (P1.2 R5, R3-2; P2.4 R4 and its test-round fix). Then the state file takes the new hash and text (H2). If the state file can't be written, the record held in memory still moves and a diagnostics warning is written; after a restart the file then shows as `changedOutside`, which fails safe, as the rules code does.
- **W3 Not while held** (O1-Q7). `set` fails with -32602 `configHeld` while the state is `changedOutside`, and with `configUnreadable` while it is `unreadable`. Nothing is written, and `projectConfig.status` (P4) goes out if the pre-write re-read found a state or hash change. The settings page waits for the acknowledgement or the fix, as the rules list does (deep dive 4).
- **W4 Stale values** (O1-Q7). `set` carries `baseHash`, the hash the app's values were based on (`null` for no file). If the file's hash at the re-read is another, `set` fails with -32602 `hashMismatch` and writes nothing, and a status goes out if the re-read found a change. So neither a second window nor an outside edit is overwritten unseen.
- **W5 Validation.** Every value is checked against C3 to C5 before anything is written. A failure is -32602 `invalidConfig`, with `data.field` naming the first failing field in C3's order (O1-Q9). A value over its cap is refused, never cut or clamped. `defaultMode = "auto"` is accepted whatever Auto's availability and the project's notice (O1-Q10). After applying the edits and before writing, `set` checks that the rendered file is at most 1 MiB; over that, it writes nothing and fails with `invalidConfig` and no `field`, so a `set` of valid values can't write a file the next read calls `tooLarge` (Z5).
- **W6 What changes in the file** (O1-Q8).
  - A field whose value is unchanged keeps its bytes, whether present or absent. (`criteria` is compared with CRLF read as LF, so a Save from the app's text box doesn't rewrite a CRLF file's `criteria`; Paril, 18 Dec, AGY-O1-P1.)
  - A changed scalar is replaced in place and keeps its line's comment. A key the file lacked goes on its own line after the last top-level key line and before the first table header; in a file with no top-level key, before the first table header, after any BOM and leading comment block. Several new keys go in C2's order. The file must still parse (P1.2 S35; Z26).
  - A changed glob list is written as one new array; comments inside that array are lost.
  - Checks are matched by name within their list. A kept check keeps its table's comments and unknown keys. Tables follow the order sent (an inline array of tables is rewritten as `[[test]]` / `[[constraint]]` when changed, preserving kept checks' unknown keys). A removed check's table goes, with its comments. A renamed check is a removal and an addition.
  - A new file writes `test = []` and `constraint = []`; removing the last check leaves the same. A file with no line break is written with LF (Z12).
  - When the file already exists (`exists: true`), a `set` that changes no value writes nothing and returns the current hash. It sends no status and fires no I3 (Z7).
  - With no file (`exists: false`), `set` always writes a new file in C2's order, every field present, LF line endings, no comments — even when every field is at its default, so O7's Skip writes the config file and sets `exists: true`. A new file has C2's key order and C2's blank line between groups. `criteria` is a one-line basic string when it holds no line break, else a multi-line basic string. The exact bytes are pinned once by a golden file in PR1 (Z27).

## Protocol (P)

- **P1 `projectConfig.get { projectId }`** returns `{ status, config }`: `status` as P4, and `config` the file's values with defaults filled in, or `null` while `unreadable`. It re-reads the file's bytes first, bypassing H3's size/mtime cache so a same-size edit within one timestamp tick is always noticed.
- **P2 `projectConfig.set { projectId, baseHash, config }`** returns `{ hash }` (O1-Q9). `config` is a whole `ProjectConfig`: the final values the user sees, not a proposal id (deep dive 2). The daemon checks, in order: the project (P5), the values (W5), the state (W3), `baseHash` (W4). Then it writes (W2) and sends the status (P4).
- **P3 `projectConfig.acknowledge { projectId, hash }`** re-reads the file and records it as it is now if its hash is `hash` (`null` for no file, which removes the state file per H7), then returns `{}`. If the project is already `ok` and the current hash equals `hash`, it is an idempotent no-op returning `{}` with no redundant write or notification. While `unreadable` (including a lock or I/O read failure) it updates the snapshot, emits status if changed, and fails with -32602 `configUnreadable` (never `hashMismatch`): there is nothing valid to accept, and P2.6 R1 offers no Acknowledge button for an unreadable file (O1-Q7). Any other hash fails with -32602 `hashMismatch`, updates the snapshot and emits status if changed, and records nothing, so the user acknowledges exactly what they saw (P2.4 R7). It works whatever mode the project's chats are in, and while O3's gate waits on the acknowledge card. If the state file can't be written or removed, the record in memory moves, a diagnostics warning is written, and after a restart the file shows as `changedOutside`, as W2 says for `set` (Z13).
- **P4 `projectConfig.status { projectId, state, exists, hash, file, changes?, problem?, unknownKeys }`.**
  - `state` as H4; `exists`, whether the file is there (true for `io` when something is at the path, Z10); `hash` as H1; `file`, the file's full path, so the user can open it.
  - `changes` for `changedOutside`, as H6.
  - `problem` for `unreadable`: `{ kind, field? }`, `kind` one of `syntax`, `notUtf8`, `empty`, `version`, `wrongType`, `invalidValue`, `tooLarge`, `locked`, `io`; `field` for `wrongType` and `invalidValue` (O1-Q9). `field` uses C6's grammar (`test[i].command`, `testFiles[i]`, the bare list name for a count; the second occurrence for a duplicate name). A non-integer `v` is `version`; a missing `name` or `command` is `invalidValue`; `empty` means no bytes after a BOM. Problems are checked in this order: `locked` or `io`, `tooLarge`, `notUtf8`, `empty`, `syntax`, `version`, then C3 to C5 in C3's order (Z10). Inside C3's order the check lists read: the `test` count; then each test in file order, its attributes in the order `name`, `command`, `folder`, `timeoutMinutes`; then `constraint` the same way; then the remaining fields. A duplicate name is reported at the second occurrence's `name` (Z18). `locked` and `io` also stand for the state file (H2); a diagnostics warning names which file.
  - `unknownKeys`: the dotted paths of the keys C6 ignored (O1-Q9), formatted and capped per C6, like `rules.status`'s ignored rule ids (P2.4 R7); empty while `unreadable` (Z10).

  It goes to every connection whenever a project's state or hash changes, after a `set` included (O1-Q9), and to each new connection for every project whose known state isn't `ok` (P2.4 R7). It is latest-only per project in every bounded queue (P1.6 I2).
- **P5 Errors.** A project id that fails P1.2 D4, or that names no project file, fails with -32602 `unknownProject` and touches no file (A3 M5). New `InvalidParamsReason` values: `configHeld`, `configUnreadable`, `invalidConfig`. `hashMismatch` and `unknownProject` are reused. `InvalidParamsData` gains an optional `field`. A failed write answers -32603 and leaves the old file (P1.2 R5). After a failed write the file, the state file and the in-memory record are unchanged, no status goes out and I3 doesn't fire. The temporary file is removed; if that fails too, the leftover is ignored by every reader and by `list_projects` (Z24).
- **P6 Types,** in `svapna-protocol`, exported with ts-rs to `app/src/generated/` and covered by P1.0's freshness check (P1.1 P2): `ProjectConfig`; `ProjectCheck { name, command, folder, timeoutMinutes }`; `ReviewLevel` (`auto`, `approve`, `inspect`), which O6 reuses; `Escalation` (`ask`, `showPlan`); `ProjectConfigState`; `ProjectConfigStatusParams`; `ConfigChange { field, check?, attribute?, change, before?, after? }`, `change` being `added`, `removed` or `changed`, `before` and `after` strings (H6; Z3); `ConfigProblem`; and the params and results of P1 to P3. `defaultMode` is a `ChatMode` (A3 M1). C3's and C4's caps are constants in the same crate, for O7's proposal schema and O9's forms.
- **P7 Wire bookkeeping.** The three methods join the relay's allow-list (P2.6 L1, `app/src-tauri/src/relay.rs`), and `projectConfig.status` joins the latest-only keys (`crates/ipc/src/queue.rs`), as A3 M5 and A3 PR3 did. `PROTOCOL_VERSION` goes up by one, 9 to 10 or the next number at merge, once for the stack (plan, "Order"). The PR lists every new wire name and on-disk field (P2.4 PR1).

## The context slot (X), PR2

- **X1 Source** (O1-Q11). The summary is built from the acknowledged values (H2): the file's while `ok`, the last acknowledged content while `changedOutside` or `unreadable`, and nothing when nothing was ever written or acknowledged. So text the user hasn't accepted never reaches the model, and a hold doesn't change the prompt.
- **X2 Content and order** (S17). Values enter the slot verbatim, with no escaping: C5's "wherever they are shown" means shown to a person, and the slot's content is what the user acknowledged (X1) (Z22). Lines joined by LF, with no trailing line break, in this order. A section with no entry is left out (O1-Q12):

  ```
  Tests:
  - <name>: <command>
  Constraints:
  - <name>: <command>
  Completion criteria:
  <criteria>
  Critical paths:
  - <glob>
  ```

  Checks and globs come in file order. `<criteria>` is the text trimmed, with CRLF read as LF. Nothing else from the config enters the slot: no folder, time limit, knob, gate-surface list, install command or copy list.
- **X3 Budget and cut** (S17; P1.4 C4, H10). The summary fits `context.budget_tokens.project_config`, whose default is 2,000, the figure S17 names, by P1.3 V12's estimate (UTF-8 bytes divided by 3, rounded up). The budget covers the slot as rendered, heading and separator included: I5 takes the heading's length off the budget it cuts to (Z9). When the whole text doesn't fit, whole lines are dropped from the end, a label left with no line under it goes too, and the fixed line `[cut: more settings than fit]` is added last, all within the budget (O1-Q12). If not even one line fits, the slot is the marker alone, or empty when the marker doesn't fit. So the slot never stops a run with H10's `contextLimit`.
- **X4 Same config, same bytes** (S17). The summary is a pure function of the acknowledged values and the budget. It holds no time, hash, id or state. Comments, formatting, unknown keys and the fields X2 leaves out never change it. So the cached prompt prefix holds while the config is unchanged, across runs and daemon restarts.
- **X5 When.** The summary is read when a run starts, where the run builds its system instruction today (P1.4 C1; `crates/agent/src/run.rs`). A change applies from the next run, never in the middle of one.
- **X6 Empty.** No checks, no criteria and no critical paths give an empty summary, so the slot is left out (P1.4 C1) and every call stays byte-identical to today's.
- **X7 Heading and description** (O1-Q12). The slot's heading (today `Project config`, from `Slots::labelled` in `crates/agent/src/context.rs`) and the system prompt's text that labels the slot as project settings data are O0-P's (plan, O0-P; S17). O1 fills only the body. If O0-P's agreed text renames the heading, PR2 carries the rename and its tests pin those bytes.

## Policy (Y)

- **Y1 Already covered.** Both files are under svapna home. P2.1 R5's always-ask set covers every agent write there, by a file tool, a shell write target, a path argument or a raw token naming the home, in Ask and Accept edits, and A1 O3 makes it a hard stop in Auto (reason `alwaysAsk`, rule `builtin:svapna-home-ask`). The code checks the whole home (`in_home` and `in_or_above_home` in `crates/policy/src/judge.rs`), not a list of files, so the new paths need no verdict-engine code. Reads of both are denied (P2.1 R5), so the agent knows the config only through the slot (X). Per O1-Q13, `svapna-policy` adds one pure public helper, `validate_repo_glob(&str) -> bool`, reusing `glob.rs` with C4's repo-relative rules (no new crate dependencies; A1's golden verdict files stay byte-identical).
- **Y2 Tests** (plan, O1), in `crates/policy`, with A1's golden verdict files unchanged:
  - `write_file` and `edit_file` to `<home>\projects\<id>.config.toml` and to its state file ask with `alwaysAsk` and no Always allow offer, in Ask and in Accept edits, also with a user write allow rule covering the path. In Auto they are hard stops.
  - Shell: `echo x > ~/.svapna/projects/<id>.config.toml`, `sed -i s/a/b/` and `cp f` on that path, the same path under a non-default home, and `$SVAPNA_HOME/projects/x` ask in every mode and are hard stops in Auto.
  - `read_file` of the config and of `projects/<id>.config.state.json` are denied (`svapnaHome`).
  - Unit tests for `validate_repo_glob` covering C4's valid and invalid forms, including leading or trailing whitespace and `..` or empty segments split on `\` (Z2).
- **Y3 Writes the paths miss.** A write the user allows at that prompt, or a command that writes the file without naming it (P2.1 F4: hardening, not a guarantee), changes the file outside the app. H then holds it as `changedOutside` until it is acknowledged (S2; P2.4 C2). Whether it also flags the task (S18) is O4's, from I3 and I4.

## Readers (I)

Interfaces only; each reader's spec sets the behaviour. Per O1-Q13 (b), `ProjectConfigBook` (I1 to I3) lives in `svapna-agent` beside `rules.rs` (`crates/agent/src/project_config.rs`), reusing `svapna-policy`, `sha2` and `toml_edit` with no new crate dependencies; `svapna-store` keeps the layout paths (I4) and the `list_projects` skip.

- **I1 `view(projectId)`** reads as H3 does and returns `{ state, exists, hash, current, acknowledged }`. `current` is the file's values with defaults filled in, `null` while `unreadable`. `acknowledged` is the recorded content's values (H2), or `null` when nothing is recorded (including a project that never had a file or acknowledged a deletion, H7). While `ok` and `exists: true`, the two are equal. Which one a reader uses while the config is held is that reader's call. While the state file can't be opened (H2): `state` `unreadable`, `current` `null`, `acknowledged` `null`, `exists` and `hash` as the config file gives them (H1).
- **I2 Values** come as one `ProjectConfig` type, shared with the wire (P6), named as C3 names them. "Has criteria" means `criteria` is not empty after trimming (C3, Q12).
- **I3 Change listener.** Called after every change with `{ projectId, cause, state, hash, gateConfigChanged }`. `cause` is `set` (an app write, W), `acknowledged` (an outside change accepted, P3) or `read` (a change of state or hash that a read found, H3; O3's `outside` test needs the hash). `gateConfigChanged` is true when a `set` changed the value of `test`, `constraint`, `criteria`, `testFiles` or `checkConfig`, compared with the values it replaced, and false for every other cause (Paril, 18 Dec, O3-P1 (a); O3 W3). `get`, and the re-reads in `set` and `acknowledge`, update the snapshot and fire `read` too. On a cold start, a first load that finds `ok` sends nothing; one that finds `changedOutside` or `unreadable` sends the status and fires `read` (Z8).
- **I4 Paths.** The config and state file paths of a project (store layout), so a caller can tell an action on them from any other svapna home write.
- **I5 Summary.** X's builder: a pure function in `svapna-agent`, values and budget in, text out.

| Reader | Reads |
|---|---|
| O2 install and copy | I1's state (S2); `install`, `copyIgnored` |
| O3 gate runner | I1's state (S2's card); `test`, `constraint`, `gateRetries`, `escalation`; I3 for S18 |
| O4 surface guard | `testFiles`, `checkConfig` and the config-edit facts, all as arguments: O4 is pure and calls nothing in O1. O3 reads I3 (S18) and I4 (svapna's own gate config on the surface, S21) and passes them in (Paril, PR 174 review) |
| O5 completion judge | `criteria`, and I2's "has criteria" (Q12) |
| O6 review floor | I1's state (S2's `approve`); `criticalPaths`, `reviewMinimum` |
| O7 onboarding | I1's `exists` and state (the card); P2 for Skip and Accept; C3's command rule and C4's glob rule for the proposal schema (S12) |
| O8 new chats | I1's state (S2: Ask); `defaultMode` |
| O9a settings | P1 to P4 |

## Records (R)

- **R1** O1 writes no chat or task record. The facts S18 and deep dive section 12 need, such as a config edit while a task is open, are recorded by O3 and O4, from I1 and I3.
- **R2** Each `set` that wrote, each acknowledgement and state change writes one diagnostics line (P1.1 L5): the project id, the cause, the state, the old and new hashes. Never the config's content, since commands and criteria may hold secrets. A no-op `set` (W6) and a refused `set` write no line, unless the re-read found a state or hash change, which writes its own line (Z21).
- **R3** The state file (H2) is the only new stored data besides the config itself.

## Not in O1

- Running anything from the config: the checks, retries and escalation (O3); the install and the copy (O2).
- The surface guard (O4), the completion judge (O5), the floor and review (O6), the onboarding run and its proposal tool (O7), a new chat's mode and the notice bump (O8).
- Every screen: the settings page, the acknowledge card, the knob controls, the onboarding form (O9a, O9b).
- The slot's heading wording and its description in `system.md` (O0-P).
- The "Let the agent run these checks without asking" tick, which writes exact allow rules to the rules file (deep dive 7). The rules file and the rules list are unchanged (P2.4; O9a).
- Fields for the unbuilt knobs (Q15), a judge knob (Q12), preferences or memory seeds (Q3), per-task overrides (S8: card answers only), orchestrator fields.
- A config file inside the repo, a file watcher (H3), a migration for V1 projects (C9).

## Must nots

- **N1** No agent process writes the config through the daemon (W1); an agent's write through the file system is held (Y3).
- **N2** No invalid value falls back to a default or is clamped, on read or on `set` (C8, W5).
- **N3** No value the user hasn't acknowledged reaches the agent's slot (X1).
- **N4** The summary holds nothing that varies while the config doesn't (X4).
- **N5** `acknowledge` never records a hash other than the one the user saw (P3), and `set` never overwrites a change the app didn't show (W3, W4).
- **N6** Nothing is written into the user's repo or clone (C1).
- **N7** No log line holds the config's content (R2).

## Acceptance checks

All in a temporary svapna home; no model calls.

- **O1-A1 Paths.** The config and state paths are built only from a valid project id; an invalid id touches no file. `list_projects` skips both files with no warning.
- **O1-A2 Reading.** A file with every field reads as written (including inline check arrays). No file gives the defaults, `exists: false` and `ok`. A BOM and CRLF are accepted. Each rule of C3 to C5 broken once (one at its cap plus one, whitespace-only `name`/`command`/`install`/`folder`/glob, empty `folder`, leading/trailing whitespace on `name`, `folder` or a glob, a `folder` component `.. ` or `a.` or an empty component (`a//b`, `a\\b`), a glob `a\..\b`, a control character, a lone CR in `criteria`, a glob with `..`, `!`, `~`, `~/`, `~\`, `C:`, `C:foo`, `\\server\share` or bare `/`, duplicate check names) makes the file `unreadable` with the right `problem`. So do bad TOML, a duplicate key, a missing, non-integer or newer `v`, an empty file, non-UTF-8 bytes, 1 MiB plus one byte (via bounded read), a lock held past 2 seconds, and a directory at the config path (`io`). Each value exactly at its cap reads. Unknown keys, top-level and in a check table, are ignored and listed in C6's format and cap.
- **O1-A3 State.** A first file with nothing recorded is `changedOutside`, its changes listed against the defaults. An outside edit is `changedOutside` with H6's field-level list, including a check `order` change. A comment-only edit or CRLF-only `criteria` edit is `changedOutside` with an empty list. A deleted file with a recorded hash lists its changes back to the defaults. `unreadable` wins over `changedOutside`. A file made readable again is `ok` only with the recorded hash. A missing, oversized, damaged or newer state file, or one whose text doesn't match its hash, counts as nothing recorded. A changed size or modification time is noticed at the next read, with no watcher, and `projectConfig.get` catches a same-size edit within the same timestamp tick. A state file locked past 2 seconds, or with a directory at its path, makes the project `unreadable` (`locked`, `io`) whether the config file is present, changed or deleted; when it opens, the state is worked out as usual and one status goes out.
- **O1-A4 Acknowledge.** With the shown hash: `ok`, the state file holds the hash and text, one status goes out. Calling `acknowledge` again when already `ok` with the same hash is an idempotent no-op returning `{}`. With another hash: `hashMismatch`, nothing recorded. While `unreadable` (including locked or `io`): `configUnreadable` (never `hashMismatch`). Acknowledging a deleted file removes the state file and gives `ok`, `exists: false` and `acknowledged: null`.
- **O1-A5 Set.** A round trip keeps comments, order, unknown keys (also in a kept check's table), line endings and the BOM, and untouched lines keep their bytes. A changed scalar keeps its line's comment. A new file comes out in C2's order with every field. A `set` with all defaults on a missing file (`exists: false`) writes the file and flips `exists` to `true` (O7's Skip); a `set` that changes no value on an existing file (`exists: true`) writes nothing. Each value over its cap is refused with `invalidConfig` and its `field`; valid values that render over 1 MiB are refused with `invalidConfig` and no `field` (Z5). `set` against `acknowledge` and `set` against `view` never show a reader the gap between the rename and the state update (Z4). A no-op `set` sends no status and fires no I3 (Z7). A stale `baseHash` gives `hashMismatch`; while held, `configHeld` or `configUnreadable` (emitting status if the re-read discovered the hold); nothing is written in any of these. Two sets at once are serialised.
- **O1-A6 Wire.** `projectConfig.status` reaches every connection on a state or hash change, a new connection gets it for every known project not `ok`, and the ipc queue keeps the latest per project. An unknown or invalid project id gives `unknownProject`. The relay's allow-list holds the three methods. `PROTOCOL_VERSION` is one higher, and the generated TypeScript is fresh.
- **O1-A7 Policy.** Y2's cases, including `read_file` denial on the state file and `validate_repo_glob` unit tests.
- **O1-A8 Summary.** Golden bytes for a config with every field. The order of X2, and empty sections left out. An empty config adds no slot, and the system instruction equals today's bytes. A config whose body is over 6,000 bytes is cut at whole lines with the marker last, its estimate is at most 2,000, and the run doesn't stop with `contextLimit`. A small budget gives the marker alone or nothing. Two runs and a daemon restart with an unchanged config give identical bytes. An acknowledged edit to comments or unknown keys only leaves the bytes unchanged. A held config gives the acknowledged content. Criteria with CRLF give the same bytes as with LF.
- **O1-A9 Readers.** `view` returns `current` and `acknowledged` as I1 says in each state. The listener fires once per `set` that wrote, per acknowledgement and per state or hash change found by a read, `get` and the re-reads included; a cold start finding `ok` fires nothing (Z7, Z8).

## Contradictions and gaps in the sources

- **Auto's release.** The plan's headline ("A5 stays postponed, so the Auto default works in dev builds only") and the deep dive's "What V2.3 needs", Order ("`AUTO_RELEASED` stays false") are out of date: the code has `AUTO_RELEASED = true`, and auto-mode.md and the deep dive's own section 3 note say Paril released Auto on 11 Dec. Section 3's bullet still says "A3 M6: `dev` builds now; release builds once `AUTO_RELEASED` is true, which waits on A5". The plan's B2 and O5 line "runs in release builds while `AUTO_RELEASED` is false" is now moot.
- **The plan's O1 Touches** leaves out two files a new method and notification need, by A3's precedent: `app/src-tauri/src/relay.rs` (allow-list, P2.6 L1) and `crates/ipc/src/queue.rs` (latest-only keys, P1.6 I2). See P7.
- **"Policy tests only"** (plan, O1) can't hold if C4 checks globs with P2.1's matcher, whose `Glob` is crate-private. See O1-Q13.
- **P1.2 D6** says the daemon is the only writer under svapna home except `config.toml`. The rules file (P2.4 R2) and now this config are user-editable too, held until acknowledged. D6 needs a line.
- **P2.4 R6's text** says the rules sidecar keeps the hash and is read only at start. The code reads it at first need and also keeps each rule's display form, to list changes (R7). H2 follows the code.
- **Architecture section 3** still lists memory seeds in the project config, with no V2.3 note. The deep dive defers them (Q3; V2.4, V2.5). O1 leaves them out (C7).
- **The install's limit.** Deep dive section 5 and the plan's O2 say "a 10-minute default limit", which suggests a setting, but no decided field list has one. See O1-Q14.
- **S17's "2,000 tokens"** is P1.4 C4's default for a configurable budget, and P1.4 H10 stops a run whose slot is over its budget. X3 reads it so: the cut follows the configured budget.

## Decisions (Paril, 13 Dec)

All 14 open questions (`O1-Q1` to `O1-Q14`) are resolved and written into the spec above:

- **O1-Q1 Field names and layout** (C2, C3, C7): **(a)** flat camelCase keys as in the rules file, `[[test]]` and `[[constraint]]` tables (inline check arrays also accepted on read), `timeoutMinutes`, `folder` relative to the clone's root with `.` default, and the one-tick default criterion stored as `criteria` text.
- **O1-Q2 Caps and character rules** (C3 to C5, C8): **(a)** with review tightenings — names 1 to 80 chars, no leading/trailing whitespace, unique across both lists; at most 20 checks per layer; commands and install 1 to 500 chars, one line; `folder` 1 to 260 chars; globs 1 to 300 chars, at most 200 per list, validated by `svapna-policy::validate_repo_glob` (rejecting `~`, `~/`, `~\`, drives, `:`, UNC, bare `/`); no whitespace-only values for `name`/`command`/`install`/`folder`/globs; no control chars except tab (and line breaks in `criteria`); 1 MiB file cap enforced via bounded read.
- **O1-Q3 An invalid value** (C8): **(a)** whole file is `unreadable` (never silently loosens a setting); `ConfigProblem.kind` includes `io` for non-lock I/O errors.
- **O1-Q4 The state file** (H2): **(a)** `projects/<projectId>.config.state.json`, `{ v, hash, text, at }` read with a 2 MiB bounded read (3 MiB since AGY-O1-P1, Paril 18 Dec), checked against its hash, and skipped by `list_projects` without warning.
- **O1-Q5 What "lists the changes" means** (H6): **(a)** field by field (knobs/text with both values, `criteria` compared CRLF-normalized and trimmed; globs added/removed ignoring order; checks matched by name with attribute and `order` changes; comment-only edits list nothing while staying held).
- **O1-Q6 Deleted versus never created** (H7): **(a)** acknowledging a deleted file removes the state file and clears in-memory state, returning the project cleanly to C9 ("no config", `acknowledged: null`).
- **O1-Q7 Writes while held, and races** (W3, W4, P3): **(a)** `set` refused while `changedOutside` or `unreadable` (emitting status if the re-read discovered the hold); `acknowledge` refused while `unreadable` (including lock/`io` errors) and idempotent when already `ok` with matching hash; `set` checks `baseHash`.
- **O1-Q8 How `set` edits the file** (W6): **(a)** unchanged fields keep bytes; kept checks keep comments and unknown keys; changed glob lists rewrite whole; no-op skip applies **only when `exists: true`** so O7's Skip always writes the new all-defaults file when `exists: false`.
- **O1-Q9 Protocol details** (P2, P4, W5): **(a)** status emitted after `ok` writes too; `problem` (including `io`), `unknownKeys` (C6 dotted-path format, capped at 100), `data.field` on `invalidConfig`, and `{ hash }` on `set`.
- **O1-Q10 `defaultMode = "auto"` at `set`** (W5): **(a)** stored with no daemon-side notice check; O8 enforces A3 M7 fail-closed at chat creation (S26).
- **O1-Q11 The slot while the config is held** (X1): **(a)** last acknowledged content.
- **O1-Q12 The summary's format and heading** (X2, X3, X7): **(a)** plain lines with whole-line cutting and `[cut: more settings than fit]`; heading stays O0-P's.
- **O1-Q13 Where the code lives** (I, Y): **(b)** `ProjectConfigBook` lives in `svapna-agent` beside `rules.rs` (zero new dependencies in `svapna-store`, keeping `sha2` and `svapna-policy` out of `svapna-store`); `svapna-store` keeps layout paths and the `list_projects` skip; `svapna-policy` exposes one pure `validate_repo_glob` helper.
- **O1-Q14 An install time limit** (C7): **(a)** no field; O2 uses a fixed 10 minutes.

## Settled by the reviewer (Antigravity review, Fable 18 Dec; Paril may veto)

Antigravity's second review, triaged by Fable. Each fix stays inside Paril's decisions above.

- **Z1 `folder` components** (C3): no leading or trailing whitespace; split on `/` and `\`; no empty component or one ending in a space or dot. (Antigravity finding, Fable 18 Dec; Paril may veto)
- **Z2 Glob whitespace and separators** (C4, Y2, O1-A2). (Antigravity finding, Fable 18 Dec; Paril may veto)
- **Z3 `ConfigChange` for added and removed checks**, string values, ordering (H6, P6). (Antigravity finding, Fable 18 Dec; Paril may veto)
- **Z4 One lock per project**; W2's and P3's re-reads always hash (H8, O1-A5). (Antigravity finding, Fable 18 Dec; Paril may veto)
- **Z5 Total size at `set`** (W5). (Antigravity finding, Fable 18 Dec; Paril may veto)
- **Z6 A usable state file** (H2). (Antigravity finding, Fable 18 Dec; Paril may veto)
- **Z7 A no-op `set` sends nothing** (W6, O1-A9). (Antigravity finding, Fable 18 Dec; Paril may veto)
- **Z8 I3 `read` on hash changes too; cold start** (I3). (Antigravity finding, Fable 18 Dec; Paril may veto)
- **Z9 The heading counts in the slot's budget** (X3). (Antigravity finding, Fable 18 Dec; Paril may veto)
- **Z10 Hash, `exists`, `field` grammar and problem order** (H1, P4). (Antigravity finding, Fable 18 Dec; Paril may veto)
- **Z11 "Control character" is Cc; lone CR refused in `criteria`** (C5). (Antigravity finding, Fable 18 Dec; Paril may veto)
- **Z12 Empty check lists and line endings in a new file** (W6). (Antigravity finding, Fable 18 Dec; Paril may veto)
- **Z13 A state file that can't be written or removed** (P3, H7). (Antigravity finding, Fable 18 Dec; Paril may veto)
- **Rejected:** refuse any leading `/` in a glob: it contradicts O4 M2, where `/jest.config.js` is a valid root-anchored pattern.
- **Rejected:** refuse `~user`: `~name` is an ordinary relative name; only C4's home forms mean anything.
- **Rejected:** hash on every `view`: H3 is decided, and a stale cache is safe, since bytes changed behind the daemon are never used until a real re-read holds them.

Rulings on the test agent's spec questions (`o1-project-config-tests.md`), Fable 18 Dec:

- **Z14 `order` values are names joined by LF** (H6, P6). (test agent's question, Fable 18 Dec; Paril may veto)
- **Z15 What `order` compares, and the order of entries** (H6). (test agent's question, Fable 18 Dec; Paril may veto)
- **Z16 A `folder` component `.` only as the whole folder** (C3). (test agent's question, Fable 18 Dec; Paril may veto)
- **Z17 Check names compared exactly, case-sensitively** (C3, H6, W6). (test agent's question, Fable 18 Dec; Paril may veto)
- **Z18 The problem order inside the check lists** (P4). (test agent's question, Fable 18 Dec; Paril may veto)
- **Z19 A line break counts as one character toward `criteria`'s cap** (C3). (test agent's question, Fable 18 Dec; Paril may veto)
- **Z20 C5 covers C3's fields only, not unknown keys** (C5). (test agent's question, Fable 18 Dec; Paril may veto)
- **Z21 Diagnostics lines only for writes and found changes** (R2). (test agent's question, Fable 18 Dec; Paril may veto)
- **Z22 Slot values verbatim** (X2). (test agent's question, Fable 18 Dec; Paril may veto)
- **Z23 A usable state file's `hash` and `at`** (H2). (test agent's question, Fable 18 Dec; Paril may veto)
- **Z24 After a failed write nothing changes** (P5). (test agent's question, Fable 18 Dec; Paril may veto)
- **Z25 Duplicate globs read and write as sent, and diff as a set** (C4, H6). (test agent's question, Fable 18 Dec; Paril may veto)
- **Z26 Where a new key goes in an existing file** (W6). (test agent's question, Fable 18 Dec; Paril may veto)
- **Z27 A new file's layout, pinned by a golden file** (W6). (test agent's question, Fable 18 Dec; Paril may veto)

## Decided by Paril (18 Dec)

- **AGY-O1-P1 Two small corrections to decided lines** (H2, W6). H2's 2 MiB read cap can be too small: a 1 MiB config of quotes, backslashes and line breaks doubles when escaped as JSON, so the state file is ignored and the project shows as changed outside after every restart. W6 compares `criteria` literally, and the app's text box turns CRLF into LF, so every Save on a CRLF file rewrites `criteria`. Both fail safe. It also decides whether a `criteria` value as read holds CRLF or LF; until Paril rules, tests assert line breaks only through H6's and X2's normalised comparisons (Paril, 18 Dec, AGY-O1-P1; Fable's test-question ruling, O1 fix 6). Options: (a) raise the cap to 3 MiB and compare `criteria` with CRLF read as LF; (b) leave both. **Fable recommends (a).**
  - Decided: (a), raise the cap to 3 MiB and compare `criteria` with CRLF read as LF (H2, W6), Paril, 18 Dec (accepted the reviewer's recommendation)
