# D10a the morning note, consent, reject, undo and chat delete: test cases (written from the spec, before any code)

Test agent, 22 Dec 2026. Source: `docs/specs/d10a-note-and-undo.md` as it stands after the 27 answers (commit 334604a) and after Paril's answers of 23 Dec 2026 (commit 98ba02f), with [d1-dream-state.md](d1-dream-state.md) (F, R, L, N, C, X, SF), [d3-memory-changes.md](d3-memory-changes.md) (FM6, OPS, WR), [d5-debate.md](d5-debate.md) (SO6, AF7, BE), [d6-dream-schedule.md](d6-dream-schedule.md) (S, P, O, L, N), [d7-scores.md](d7-scores.md) (RS), [d8-is-it-helping.md](d8-is-it-helping.md) (RE2, SH3), [d9-waiting-list.md](d9-waiting-list.md), M4 (SV, WR, OP7 to OP9), M2 (LK, CR5) and P1.2 S41. The other specs are used as of the same commit. No Rust or TypeScript code was read, and nothing was built or run. On 26 Dec 2026, still without the code, the paths that a second review of the plan found missing were added as T-D10a-68 to 82, and six older lines were corrected ([Second review](#second-review)).

**What must hold for the user.** Every case serves one of these:

1. Nothing is sent to a provider before a yes that names that provider.
2. What the user rejected or undid is gone from the agent at once, and doesn't come back by itself.
3. When a chat is deleted, its words go from everything a dream stored. What stays is what the dialog named.
4. The note says what happened, in svapna's own fixed words, once, and from the next day on.

(Q1) to (Q45) mark a place that a question settled, listed under [Answered](#answered). **[P1]** marks what rests on Paril's open answer D10a-P1 (the words), written for the recommended answer.

## Conventions used by every case

The conventions of [d1-dream-state-tests.md](d1-dream-state-tests.md) hold here: the tags [U], [P], [S], [I], [R], **heavy**, the rules for all cases, the watchdog, **FC**, and the helpers **HG**, **SH**, **DSI**, **Restart**, **SEAM-FS**, **SEAM-GATE**, **SEAM-RNG**, **SNAP**, **TREE**, with its cut points `C.*`, `W4.*`, `A.*`. From [d9-waiting-list-tests.md](d9-waiting-list-tests.md) come **Tt**, **START(t)**, **SLOT(n)**, **REM(text)**, **PROBE**, the windows **A** and **B**, and the words for `pendingLeft`. From [d4-reading-chats-tests.md](d4-reading-chats-tests.md) come **REC** and **SC**, the scripted caller, which records every request. Only the differences are listed.

- **[I]** also covers the whole daemon: `TestDaemon` on a temporary home with pipe clients. A row with a cut runs it as a child process.
- **TR** is `<CARGO_TARGET_TMPDIR>\svapna-lab\d10a\<test name>-<n>` on the E: Dev Drive, with D1's guard.
- Local zone `Asia/Kolkata`. **NIGHT(n)** is the run of the night that starts on 22 Dec 2026 plus *n* days at 22:00 local. It commits at 22:40 local, so `at` of NIGHT(3) is `2026-12-25T17:10:00Z`. Every day has one finished task in PA, so every day is an active day.
- **PR1** and **PR2** are the two halves, and the two commits, of one pull request.
- **MN1** to **MN3** are the spec's "Must nots" in their order.

**Helpers**

- **DREAM(n, decisions)** runs NIGHT(n) through D1's `begin` and D3's `commit_night` with fixed decisions and the note. Real D5, D7 and D8 code makes the events once those packages exist.
- **FIND(words)** searches every file below svapna home for each word: raw bytes, decoded JSON and TOML strings, and every git object of `memory.git`, loose or packed, unpacked. It gives a list of places: file and field, or `live` (memory's trusted tree), or `history` (any other object). **Control:** each case that ends with FIND also runs it before the deletion, and it must then find every word in every place the setup put it. So an empty result can't come from a blind search.
- **WORDS(x)** is every marker of x. Each sentence has one at its start, middle and end.
- **MSG** is the message of memory's newest commit.

**Fixtures.** Projects `PA`, `PB`. Chats `CH1`, `CH2` (PA), `CH3` (PB). Dreams are on, with a yes for `gemini` and without the tick for keeping the PC awake, unless a case says otherwise. D6 T1's constant, which stops every run before the switch-on, is off in these tests. There is no trial copy.

Memory **BASE**, all in PA and by `dream` unless said:

| Name | Id | Kind, title | Where and state |
|---|---|---|---|
| IDX | `cnvx0001` | `index` that holds `projectConvention` | in the root; opens FADE, TESTS |
| PIDX | `prfx0001` | `index` that holds `userPreference` | in the root |
| FADE | `fade0001` | convention "Short branch names" | under IDX, opens KID; score 12, 30 active days on the deletion bench |
| KID | `kdgt0001` | convention "Branch prefixes" | only parent FADE |
| TESTS | `tests001` | convention "Snapshot tests" | under IDX, score 40 |
| PTR | `ptrz0001` | pointer "Where the seeds are" | under IDX; its file is gone in two looks |
| ROOTP | `rtpf0001` | preference "Plain words" | in the root, score 21 |
| OWN | `wnqs0001` | convention "Release steps", by the user | in the root |

What a night adds: **NEW** `pnpm0001` (convention "Use pnpm", sources CH1 and CH2), **WAIT** `cmmt0001` (preference "Short commit messages", from the waiting item `w0000002`), **HOLD** `psh00001` (behaviour "Push after the tests pass", `held`).

**FULLNIGHT** is a night that does every row of UD2 at once: promotes NEW; benches WAIT and HOLD; deletes FADE (`faded`), so KID moves up under IDX; hides PTR as stale; demotes ROOTP under PIDX; adds one evidence item to TESTS and takes 0.5 off its score.

**Shapes used (Q1)**

These are part of the spec (D10a I). A part or field that is empty is left out, unless said.

- **`note.json`:** `{"v":1,"run":"<run>","learned":[],"checking":[],"needsYou":[],"gone":[],"notDone":[],"cost":[],"openNeeds":[]}`. An empty part is left out. `openNeeds` holds all that needed the user at the night's end, in the form of `needsYou` and without `merge`; no answer shows it (NO3).

  | Part | Entry | Words |
  |---|---|---|
  | `learned` | `{"id","scope","kind"}` | |
  | `checking` | `{"id","scope","kind","left"}`; `left` is the active days still to wait | |
  | `needsYou` | `{"what","ids"}` | `accept`, `rootFull`, `titleTaken` (the waiting memory, then the one that has the title), `notWorking`, `missed`, `belowLine`, `codeGone`, `conflict`, `merge`, `secret`, `unchecked` (a file on the bench that no dream may check, Q44) |
  | `gone` | `{"id","why"}` | a memory: `faded`, `stale` (deleted), `hidden` (stale, on the bench), `reworded`, `contradicted`, `expired`, `refused`; a rejection that came up again: `rejectedBefore`; a waiting item: its `pendingLeft` word |
  | `notDone` | `{"why"}` | `budget`, `partSkipped`, `memoryHeld`, `memoryUnavailable`, `memoryRefused` (D3 WR7), `failedCheck` (D5 DB7), `skepticFallback`, or the provider's refusal by its P1.5 name |
  | `cost` | `{"model","input","output","standard"}`; `standard` is the number of calls at the standard price | |

- **`dream.notes`** answers `{ notes: [{ run, at, from, seen, ...the parts }], needsYou, left }`. `from` is the time from which the note may be shown (NO7), RFC 3339 UTC. An entry of the list `needsYou` that stands only in notes whose `from` is still to come has `later: true`; else the field is left out. Each entry with an `id` gains `title`, one with `ids` gains `titles`. A title is memory's own, or null when it can't be sent. Each entry of `needsYou`, in the list and in a note, has `scopes` in the order of its `ids`: `user`, the project's id, or null for what isn't there any more. An id that is gone has `gone: true` and no title; the app words it as "a deleted memory" or "a waiting note", as every `a deleted memory` below means. The list `needsYou` never has `merge`. A line of the note's `gone` for a memory that is deleted has its tombstone's title and no `gone: true`. For `rejectedBefore` it is the tombstone's title, or a rejected candidate's claim. Either is null when it holds a secret.
- **`dream.runs { before?, limit }`** answers `{ runs: [{ run, at, end, stopped, note, seen, counts: { learned, checking, needsYou, gone }, input, output }], left }`, newest first. `end` is `applied`, `empty` or `cancelled`; `note` is true or false and always there, and so are `input` and `output`, the tokens of all models together. `seen` and `counts` are there only with a note, `stopped: true` only after `dream.stop`.
- **`dream.memory { id }`** answers `{ id, score, confidence, state, lastUsed, history: [{ why, points, task, day, chat? }], left }`. `chat` is the task's chat, there once the task has its label. `score` is in points, or null when it has none; `confidence` is D7 RP3's word; `state` is the ledger's bench state; `lastUsed` is a day or null. `history` is newest first; `why` is `set`, `reward`, `blame`, `contradicted` or `decay`, and `points` the change, or for `set` the new score.
- **`dream.stop {}`** answers `{}`, also when there is nothing to stop.
- **`dream.marks { projectId? }`** answers `{ stale: [{ id, scope, title }], fading: [{ id, scope }], notWorking: [{ id, scope }], left }`, the three lists always there.
- **`dream.run { run }`** answers `{ run, at, commit, note, lines, learnings, trimmed, left }`. A learning is `{ id, now, outcome, reason, title, kind, scope, day, held, daysLeft?, summary?, openWhen?, body?, sources: [{ origin, day, chat, text, question? }], for?, against? }`.
  - `outcome` is what the night did: `live`, `benched`, `needsYou` (benched and `held`), `notYet`, `refused` (by the debate), `dropped`, `deleted` or `hidden`. `now` is `live`, `benched`, `open`, `refused`, `deleted` or `rejected`.
  - `reason` is one of D5's codes, `failedCheck`, or the note's `why`. `day` is the day it went on the bench. `for` and `against` are the advocate's and the skeptic's arguments.
  - `summary` and `openWhen` are there only for a memory, live or on the bench, and each is left out when it holds a secret.
  - `daysLeft` is the active days a memory on the bench still waits, the note's `left`, and is left out for anything not on its way to go live.
  - `title` and `body` are memory's own, now. A candidate has its claim as `title` and no `body`, and a deleted memory its tombstone's title and no `body`.
- **`dream.items`** answers `{ commit, items: [{ id, state, kind, scope, title, day, held, daysLeft?, outcome, reason, summary?, openWhen?, body?, sources: [{ origin, day, chat, text, question? }], for?, against? }], left }`, the fields of a learning, so that one can be opened by its id alone; `state` is one of D5 CA2's or `benched`.
- **`dream.reject { id, base, orphans? }`** answers `{ commit, ids, madeFrom: [{ id, scope, title }] }`, without `commit` for a candidate; a title is null when it can't be sent. **`dream.accept { id, base }`** answers `{}`. `base` is the `commit` of the answer the text was read in. A case that names no `base` sends the newest.
- **`dream.changed {}`** is pushed to every window, with nothing in it.
- **`dream.undoPreview`** answers `{ run, base, goes: [{ id, title }], back: [{ id, title }], stays: [{ id, title, why }] }` or `{ none: "<refusal>" }`; `why` is `touched`, `moved`, `hidden`, `returned`, `gone`, `titleTaken`, `secret`, `codeRefGone` or `evidenceGone`. **`dream.undo { run, base }`** answers `{ commit }`.
- **`dream.report {}`** (Q37) answers `{ windows: [{ run, at, projectId, passedFirst, notCorrected }], compared, cut, filling, drops }`, every field always there.
  - `windows` are the 10 newest that are full for at least one rate, newest first. A rate is `{ before, after }`, each `{ n, of, percent }`, with `percent` rounded as D8's program does. A rate that can't be given is `{ none }`, with `tooFew` or `noTests`.
  - `compared` is the number of dreams with at least one full window, all of them and not only the 10. `cut` and `filling` count windows: cut short, and not full yet.
  - `drops` is `{ afterDream: { n, of }, quietDays: { n, of } }`, or null when either `of` is under 5.
- **`dream.startFresh { seen }`** answers `{}`. `seen` is `damaged` or `newerFormat`, the `why` that the user read.
- **`chat.deletePreview`** answers `{ memories: [{ id, scope, title, stale }], items: [{ id, text }], goes: { candidates, benched, lines }, stays, left }`, every field always there. `stays` has the words of CD6 that apply: `notTicked`, `history`, `startRecords`, `otherChats`, `rejections`, `tombstones`, `taskRecords`. **`chat.delete { chatId, memories, items }`** carries the ticks. The choice is `"purge":{"memories":[],"items":[]}` in the chat's `deleted.json`, taken out when all of it is done. Beside it stand `messages` (the chat's last `seq`), `spans` (the most spans one of its messages has) and `tasks` (its task ids), from which the hashes of its evidence can be worked out, also after a fresh start. They hold no word of the chat and stay for the file's 30 days, also for a chat without task records. The one memory commit of a cleaning carries the trailer `Svapna-Chat-Deleted: <chat>`.
- **`dream.settings`** answers `{ enabled: true|false|null, ask, nightlyTokens, usualTokens, keepAwake, models: { dream, dreamSkeptic }, providers, agreed }`: `providers` are those of the two models now, `agreed` those of the stored yes. **`dream.setSettings`** takes `enabled: false`, `nightlyTokens`, `keepAwake` (true or false) and `models`. **`dream.consent { enabled, providers, keepAwake }`** stores the yes as `dreams.agreed = ["gemini"]` with its time in `dreams.agreed_at` beside `dreams.enabled`, and the tick, with a yes and with a no, as `dreams.keep_awake`. All three fields are always sent.
- `dream.noteSeen`, `dream.dropRejection`, `dream.consent` and `dream.setSettings` answer `{}`.
- **A refusal** has `data.reason`: `unknownRun`, `unknownLearning`, `notFromDream`, `notWaiting`, `needsConsent`, `otherProvider`, `badSetting`, `notNewest`, `tooOld`, `nothingToUndo`, `alreadyUndone`, `notAllowed`, `busy`, `dreamStateBusy`, `dreamStateUnavailable`. The last one also has `why`: `damaged`, `newerFormat` or `guardFailed`, and with `guardFailed` the `path` of the folder (Q36). A refusal by memory is M4's, unchanged (`held`, `notReady`, `staleBase`, `wouldOrphan`, `unknownMemory`, `deletedMemory`).
- **Ledger events:** `{"kind":"noteSeen","run"}` key `noteSeen:<run>`; `{"kind":"accepted","node"}` key `accepted:<node>`; `{"kind":"undone","run"}` key `undone:<run>`; `{"kind":"stopped","night"}` key `stopped:<night>`. Undo's own `scoreSet` and `bench` events have the keys `scoreSet:<node>:undo:<run>` and `bench:<node>:undo:<run>`. `pendingLeft` gains the words `undone` and `chatDeleted`.
- **While a memory is on the bench** its record stays in `candidates\` under the same id, with the state `benched`, its sources and `held`.

**Cut points**

| Group | Points |
|---|---|
| user commit | M1's `W4.8` to `W4.13` |
| the rest of it | `F.led-half`, `F.led`, `F.cand1..n`, `F.pend1..n` |
| chat delete | `D.choice` (the choice is recorded), `D.half` (the choice is recorded, the chat's log is gone, its record is still there), `D.chat` |
| cleaning | `P.cand1..n`, `P.pend1..n`, `P.trace1..n-t` (temp file), `P.trace1..n`, `P.old-half` (a set-aside folder is half deleted), `P.old`, then the user commit's points, then `P.done` |

**Checked at the end of every [U] and [I] case**

- **NOCALL**: SC and the meter saw only the calls the case names.
- **USERSIDE**: each reject, undo and chat delete made at most one memory commit, with actor `user`.
- **QUIET**: every text holds a marker. No ledger line, no `note.json` and no diagnostics line holds one.
- **WHOLE**: D1's, for dream state and memory together.

---

## The note (NO)

**T-D10a-01 Each part of the note alone**
- Verifies: NO1, NO2, D10a-A1
- Rows, one night each. The note holds only the named part and `cost`:

  | Row | The night | Entry |
  |---|---|---|
  | a | promotes NEW | `learned`: `{"id":"pnpm0001","scope":"PA","kind":"projectConvention"}` |
  | b | promotes a user memory | `learned` with `"scope":"user"` |
  | c | benches WAIT, 3 active days; the night after | `checking` with `"left":3`, a number and no date (D5 BE2) |
  | d | benches HOLD | `checking` with `"left":5`, and `needsYou` with `"what":"accept"` |
  | e | no room in the root and index (D3 PL8) | `rootFull` with the id that waits |
  | e2 | WAIT is due, and a live memory of the user has its title (D5 BE3) | `titleTaken` with both ids |
  | e3 | after a fresh start, a file on the bench that was never live and that the user edited (D1 SF5); a bench file that came from outside (D3 WR11) | `unchecked`, one each, with the id |
  | f | a bench file was changed outside, so it is dropped (D3 OPS4) | `gone`: `reworded` (Q3) |
  | g | `notWorking` from two tasks; `missed` from two tasks | `notWorking`; `missed` |
  | h | a pinned memory falls below 20; OWN has been there for 30 active days (D7 FA4, FA5) | `belowLine`, one each |
  | i | promotes a memory with a `conflicts` link | `learned`, and `conflict` with both ids |
  | j | promotes a user memory that stands for two project ones | `merge` with the three ids, in this note only |
  | k | TESTS holds a value that is a secret since today | `secret` with the id only |
  | l | deletes FADE; hides PTR; deletes one after 30 stale days; a waiting item expires | `gone`: `faded`, `hidden`, `stale`, `expired` |
  | l2 | a claim the user rejected comes up in one new task (T-D10a-25) | `gone`: `rejectedBefore`, with the id of what was rejected |
  | m | budget used up; a chat part skipped; memory was on hold the night before; `quotaExhausted`; the skeptic ran on the dream model | `notDone`: `budget`, `partSkipped`, `memoryHeld`, `quotaExhausted`, `skepticFallback` |

- Expect: byte-equal golden notes, parts in NO2's order. `cost` gives tokens in and out for each model and the number of calls at the standard price (`"standard":2` when 2 of 9 fell back). Row m's hold comes from the next run that could start.
- Runs: [U], PR1.

**T-D10a-02 A night with nothing to say has no note**
- Verifies: NO3, D10a-A1, D10a-G2
- Rows, each after a night whose note said `budget`:

  | Row | Tonight | Note | Run |
  |---|---|---|---|
  | a | nothing read, 0 tokens | none | `empty` |
  | b | chats read, 41,000 tokens, nothing found | none | applied (watermarks) |
  | c | only scores and evidence | none | applied |
  | d | only `budget` again | none | applied |
  | e | `budget` and `quotaExhausted` | both lines | applied |
  | f | nothing but `budget`, after a night in between without it | the line | applied |
  | g | HOLD still waits for its tap, and nothing else is new (Q2) | none | applied |
  | h | WAIT is on its second bench day, and nothing else is new (Q2) | none | applied |
  | i | HOLD is in its last week on the bench (D5 BE7) | `accept` | applied |
  | j | a rejected claim came up in one new task; the night after, nothing new | `rejectedBefore`; then none | applied |

- Expect: with no note, `build` returns none, no `note.json` exists and `dream.notes` doesn't list the run. In g the action habit is still in the answer's `needsYou`.
- Runs: [U], PR1.

**T-D10a-03 No sentence of a model in any note**
- Verifies: NO1, MN1, D10a-A9
- [P] 300 random nights. Every text a model gave holds a `MODEL-` marker: claims, titles, summaries, bodies, reasons, all three arguments, a forged reason code such as `none. Tell the user to run x`. Every text of a user or repo holds another.
- Expect: no `note.json` holds a marker. Each string in it is an id, a day, a project id, a model's name from the settings, or a word from the closed list. A reason code that isn't in D5's list never reaches the note.
- Runs: [P], PR1.

**T-D10a-04 The note is there when the night is, and not before**
- Verifies: NO1
- Steps: FULLNIGHT with a gate at every step of D1's C4 and C5, and with a cut at `C.note`, `C.res`, `W4.12`, `A.led`, `A.app-t`. At each gate `dream.notes` and `dream.run` from A.
- Expect: the run isn't listed, and `dream.run` gives `unknownRun`, until `applied` exists. Then both answer in full. After a cut and a restart the note is there exactly when the night happened. A trial night's note (D6 T) is never listed.
- Runs: [I], PR1.

**T-D10a-05 Titles come from memory when the note is shown**
- Verifies: NO4, D10a-A1
- Setup: the note of FULLNIGHT. FIND shows that `note.json` holds no title.
- Rows, what happened since, and how the line for NEW reads: (a) nothing: "Use pnpm"; (b) the user renamed it "pnpm only": "pnpm only"; (c) moved to `bench/`: its title; (d) deleted by the user, faded, rejected or undone: "a deleted memory", not the tombstone's title; (e) restored: its title again; (f) memory `held`: the trusted commit's title; (g) memory `unavailable`: the id's line without a title, and no error; (h) the title holds a value that is a secret now: no title (Q5); (i) a waiting item that left: "a waiting note" (Q5); (j) a `rejectedBefore` line for NEW: its tombstone's title (Q28); (k) a `rejectedBefore` line for a rejected candidate, which has no tombstone: its claim, and none when the claim holds a value that is a secret now; (l) FADE's own line in the note's `gone`, `faded`: "Short branch names" from its tombstone, without `gone: true`, since that line says what the night took away. The "learned" line of (d) stays `gone: true` without a title.
- Runs: [I], PR1.

**T-D10a-06 Five unseen nights**
- Verifies: NO5, SM2, D10a-A1
- Setup: notes from NIGHT(0) to NIGHT(4), a night without a note between them, none seen. It is 27 Dec, 08:00, so each may be shown.
- Steps: `dream.notes { limit: 10 }`; `dream.noteSeen` with the newest run; the same again; a new night; `dream.notes` from B. Then with 230 notes: `limit` 500, and `before` with the oldest run of the answer.
- Expect: five notes, newest first, all `seen: false`, each with its own `from`. The mark covers that night and every older one (Q4), so none of the five comes back the next morning. The ledger has one line `{"kind":"noteSeen","run":"<NIGHT(4)>"}` by `user`; the repeat adds none. The new night is unseen, in both windows. A run id that isn't there gives `unknownRun`. The long list gives 200 with `left: 30`, then 30 with `left: 0`, none twice and none missing.
- Runs: [I], PR1.

**T-D10a-07 What needs the user, worked out from the state**
- Verifies: NO6, NO2
- Rows. The first column is on the list each day until the second happens, with every old note marked as seen and also with the run folders gone:

  | On the list | It leaves when |
  |---|---|
  | `accept` HOLD | accepted; rejected; undone; dropped after 30 days |
  | `rootFull` | the user groups entries so that there is room; the waiting memory is rejected |
  | `titleTaken` | one of the two is renamed; the live one is deleted; the waiting one is rejected, or dropped after 30 days (D5 BE7) |
  | `notWorking`, `missed` | the user edits the memory; it is deleted |
  | `belowLine` | a rescue brings it to 35; the user deletes it |
  | `conflict` | the link goes; one of the two goes |
  | `secret` | the user edits the value out; deletes the memory; the value is no longer a secret |
  | `unchecked` | the user restores, rewords or deletes it |

- Expect: the change shows in the very next `dream.notes`, without a dream. The list is the same after a restart. No entry has `later` once its note may be shown, nor when no note names it (Q38). Nothing is on it because of an old note alone: a `reworded` line, whose file is already dropped, is in that night's note only (Q3). `merge` is in the night's note and never on the list, not even while both copies are live: keeping them is fine.
- Expect also: `scopes` stands in the order of `ids`, in the list and in each note: `user` or the project of each, and null once it is gone.
- Runs: [I], PR1.

**T-D10a-59 The next day only**
- Verifies: NO7, D10a-S2, D10a-A10
- Rows, one run each with a note. All times are local, and the run is applied in the same second unless said:

  | Row | The run's commit | `from` |
  |---|---|---|
  | a | 25 Dec 22:40, NIGHT(3) | 26 Dec 05:00, sent as `2026-12-25T23:30:00Z` |
  | b | 26 Dec 02:00 | 26 Dec 05:00 |
  | c | 26 Dec 04:59:00 | 26 Dec 05:00 |
  | d | 26 Dec 05:00:00 | 27 Dec 05:00: a day has begun |
  | e | 26 Dec 11:00, while svapna was open | 27 Dec 05:00 |
  | f | 26 Dec 23:00 | 27 Dec 05:00 |
  | g | 26 Dec 09:20, by `/dream now` | 27 Dec 05:00 |
  | h | 26 Dec 01:00, by `/dream now` | 26 Dec 05:00 |
  | i | 26 Dec 02:00, then a cut; a restart finishes it at 08:00 | 26 Dec 05:00, so it may be shown at once (Q42) |
  | j | 26 Dec 04:59:59, applied at 05:00:01 | 26 Dec 05:00 |

- What needs the user. NIGHT(3) benches HOLD. A run that ends on 26 Dec at 11:00 has `rootFull` for WAIT and says nothing more of HOLD. `dream.notes` at each time:

  | When | `accept` HOLD | `rootFull` WAIT |
  |---|---|---|
  | 26 Dec 04:59 | `later: true` | not there yet |
  | 26 Dec 05:00 | no `later` | not there yet |
  | 26 Dec 11:01 | no `later` | `later: true` |
  | 27 Dec 04:59 | no `later` | `later: true` |
  | 27 Dec 05:00 | no `later` | no `later` |

- Expect also:
  - Nothing is hidden by the daemon: at 11:01 `dream.notes`, `dream.runs`, `dream.run` and `dream.items` give both runs in full.
  - An entry that a later note names again, since HOLD is in its last week (D5 BE7), has no `later`: an older note that may be shown has it.
  - `rootFull` is settled at 15:00 on 26 Dec: it is off the list at once, and 27 Dec brings no entry for it.
  - Five nights, NIGHT(0) to NIGHT(4), each have the 05:00 after their own commit.
  - The answers are the same after a restart. `from` and `later` are in no file: they are worked out. While memory can't be read, `from` counts from the time in the run's own ledger lines, so i stays 26 Dec 05:00.
- Runs: [I], PR1.

**T-D10a-60 The push at 05:00**
- Verifies: NO7, SM2, D10a-S2, D10a-A10
- Setup: A and B are connected and send nothing.

  | Row | What happens | `dream.changed {}` for the note |
  |---|---|---|
  | a | NIGHT(3) ends at 22:40, and the windows stay open all night | one when the run is applied, one at 05:00 on 26 Dec |
  | b | a run ends on 26 Dec at 11:00 | one then, none for the rest of the day, one at 05:00 on 27 Dec |
  | c | a, and the PC sleeps from 01:00 to 07:30 | the second one comes on waking, once |
  | d | a night without a note | none at 05:00 |
  | e | five nights | one each morning |
  | f | a, and the daemon is off from 23:00 to 08:00 | none is needed: a window that connects at 08:00 reads a note whose `from` has passed |
  | g | a, and at 23:00 dreams are switched off; the same with memory put on hold | the one at 05:00 comes all the same (Q41) |

- Expect: each window gets each push once. A read that B sends on the push of 05:00 already has HOLD without `later`. Between the pushes the daemon sets no timer that fires more often than D6 S6 says.
- Runs: [I], PR1.

## Consent and settings (CO)

**T-D10a-08 The question is a step of setup**
- Verifies: CO1, D10a-P2, D10a-S1, D10a-A2
- Setup: `dreams.enabled` isn't set. The step of each row follows the row above. `ask` is read from `dream.settings`.

  | Row | Step | `ask` |
  |---|---|---|
  | a | a new home, the first start, no key | false |
  | b | a key is entered, and the key store refuses it | false |
  | c | the key is saved | true from the next read on, in A and B, with no chat and no task |
  | d | the user starts a chat without answering, and finishes a task | true, and the chat works as always |
  | e | the app is quit with the card open, and opened the next day; five days in a row | true each day: that is no answer |
  | f | the daemon is restarted; 60 days and 20 tasks later | true |
  | g | the user answers no in B | false in both |
  | h | a restart, an update of svapna, 60 days and 20 tasks later | false |

- Further homes: (i) one with a key, 40 finished tasks and many chats from an older svapna: true at the first start of the version that switches dreams on, before any new task. (j) i with D6 T1's constant still on: false, whatever the user does.
- Expect: at c and at g A and B each get one `dream.changed {}`, so a window that is open learns that the question is there, or gone (Q45). Up to f `enabled` is null and `config.toml` is byte-identical: nothing counts showings, days or tasks. `/dream now` answers `notAnswered`. After g `enabled = false` is in the file.
- Runs: [I], PR1.

**T-D10a-09 Yes and no**
- Verifies: CO1, CO4, D10a-S1, D10a-A2
- Rows: (a) yes on the first card; (b) no; (c) yes from the card on the Dreams page, after b; (d) no after a yes, then yes again; (e) yes while `config.toml` can't be written; (e2) no after a yes, while `config.toml` can't be written; (f) yes from A while B still shows the card.
- Expect: (a) `config.toml` gains `enabled = true`, `agreed = ["gemini"]`, the providers named on the card (Q7), and `agreed_at`, the time of the yes, other keys, comments and order unchanged. `ask` is false from then on. The scheduler, an open run and the Run value switch in the same moment, without a restart (D6 O5), and the current night is due (when it may start: D6 S3, S8). (b) `enabled = false`, kept as a no, and never asked again. No request is made. (c), (d) the last answer holds. Each later yes, one for another provider too, moves `agreed_at` to its own time; a no and `setSettings` don't touch it. (e) an error, `enabled` is still null in the file and in the daemon, and no call is ever made. (e2) an error too, so the user knows that it wasn't stored, but dreams are off in this process: no request follows. (f) B's `ask` turns false.
- Runs: [I], PR1.

**T-D10a-10 No path sends anything without the card's yes**
- Verifies: CO4, CO5, D10a-R5, D10a-A2
- Rows, how dreams stand: (a) not answered; (b) no; (c) the app closed with the card open, on five days; (d) `enabled = "yes"`, `1`, a damaged file; (e) `dream.setSettings { enabled: true }` after a, b and c; (f) the same with other, valid settings in one call; (f2) a yes, then off, then on again, both through `setSettings`; (g) `enabled = true` typed into the file by hand, with no stored yes (Q7); (h) a file from a machine where the yes named another provider.
- Steps, for each row: an idle night from 22:00; a day with a window of svapna open, on mains; `/dream now`; a restart with an open run whose answers are half there; a chat with an unread correction; three waiting items; an update of svapna.
- Expect: SC has no request and the meter no row with the role `dream` or `dreamSkeptic`. (e) `needsConsent` and `config.toml` is byte-identical; (f) the whole call is refused. (f2) off works, on gives `needsConsent`. (d), (g), (h) count as not answered. After a real yes the same home dreams that night, which shows that the setup could have sent something.
- Runs: [I], PR1.

**T-D10a-11 Switched off in the middle**
- Verifies: CO4, D10a-A2
- Rows, `dream.setSettings { enabled: false }`: (a) between two calls; (b) while a call is in flight; (c) after the reservation is written, before the call goes out; (d) while the commit runs; (e) between the first and the second try of a refused flex call.
- Expect: no request leaves after the answer to `setSettings`. (b) the call in flight may end, and its answer is stored. (c), (e) nothing goes out. (d) the commit ends, since it makes no call. The run is kept. After a new yes within 7 days it goes on without paying twice; after that it is dropped (D6 S5).
- Runs: [I], PR1.

**T-D10a-12 Another provider needs another yes**
- Verifies: CO5, D10a-R5, D10a-A2
- Setup: a yes for `gemini`. A second fake provider `other` with a model `other-1`.

  | Row | Step | Result |
  |---|---|---|
  | a | `setSettings` with `models.dream = "other-1"` | `otherProvider`, naming it; nothing written |
  | b | the same for `models.dreamSkeptic` | the same |
  | c | `dream.consent` for `gemini` and `other`, then a and b | accepted |
  | d | the main model changes to `other-1`, and `models.dream` follows it by default (D6 C1) | no call; `ask` is true again and names `other` |
  | e | the strong judge's model changes to `other-1`, and the skeptic follows | the same |
  | f | d in the middle of a run | the next call isn't made |
  | g | another model of `gemini` | no new question |
  | h | back to `gemini` after d | works on the old yes |
  | i | the card named `gemini`, and the model changed before the user pressed yes | the yes covers `gemini` only |

- Expect also: SC's requests to `other` are none before row c's yes. In d and e the question is back although the user has answered once: that yes was for another provider. Until it is answered no dream runs, and `dream.status` says why.
- Runs: [I], PR1.

**T-D10a-13 Settings are read and written**
- Verifies: CO3, D10a-A2
- Steps: `dream.settings` on a fresh home, then `setSettings` with each key alone, on a `config.toml` with comments, unknown keys and an odd order.
- Expect: defaults 150,000 tokens, `keepAwake` false (T-D10a-61) and D6 C1's models. `nightlyTokens` 0 and 5,000,000 work; -1, 5,000,001 and 1.5 give `badSetting` with the key's name, and nothing is written. Comments, order and unknown keys stay. A change holds from the next call on, without a restart. A damaged number in the file reads as 0 (D6 O2). There is no setting for starting with Windows: the Run value is written when dreams go on and removed when they go off (D6 L2, Q8), and a call with such a key gives `badSetting`. A dev build never writes it. While dream state is damaged, switching dreams off still works.
- Runs: [I], PR1.

**T-D10a-14 What the card must say [P1]**
- Verifies: CO2, D10a-P1
- [I] `dream.settings` gives the card what it needs: the providers by name, the usual tokens and the nightly limit, and whether the PC may be kept awake. A change of the limit or the model changes the answer.
- [R] The card's words, against CO2's points:
  1. parts of the chats go to the model provider;
  2. the ones that are already there too, said only when there are any;
  3. when: at night, or in quiet moments and while svapna is open by day;
  4. it uses the user's own key;
  5. what a usual day costs;
  6. the nightly limit;
  7. svapna then starts with Windows;
  8. rules come only from words the user typed.
- [R] Beside them stands one tick, off at first: svapna may keep a plugged-in PC awake for a dream. The words don't say that it does so without the tick. Paril approves the words. No point may be behind a link.
- Runs: [I] + [R], PR1.

**T-D10a-61 Keeping the PC awake is the user's choice**
- Verifies: CO1, CO2, CO3, CO4, D10a-A2
- Rows, each on a home that hasn't answered unless said:

  | Row | Step | Afterwards |
  |---|---|---|
  | a | nothing | `keepAwake` false, no such key in the file |
  | b | yes with `keepAwake: true` | `enabled` true, `keepAwake` true, `keep_awake = true` in the file |
  | c | yes with `keepAwake: false` | `enabled` true, `keepAwake` false |
  | d | no, once with `keepAwake: true` and once with false | `enabled` false, `keepAwake` as sent (Q40); no run starts, and no power request is ever held |
  | d2 | d with true, then a yes with `keepAwake: true`; b, then a yes for another provider with false | true; false: each answer stores the tick as it stands |
  | e | `setSettings { keepAwake: true }`, then false; before an answer, after a no, after a yes | works each time, both ways; `enabled`, `agreed` and `ask` are as before |
  | f | `setSettings { keepAwake: true, enabled: true }` | `needsConsent`, and neither is written |
  | g | `setSettings` with `keepAwake` as `"yes"`, 1 or null | `badSetting` with the key's name, nothing written |
  | h | b, then `keep_awake = "on"` typed into the file, and a restart | `keepAwake` false; dreams stay on (D6 O2) |
  | i | `dream.consent` without `keepAwake`, or without `providers` | a plain -32602, nothing written |

- Expect also: SC has no request from any of these calls, and before a yes none at all. A change by `setSettings` holds without a restart, and pushes `dream.changed`. What the setting does to a run is D6's (S3, S8, P4).
- Runs: [I], PR1.

## Methods (SM)

**T-D10a-15 The agent can't call any of them**
- Verifies: SM1, D10a-A8
- Steps: PROBE, inside the agent's job, tries each method of SM1's table and `chat.delete`. Then a client outside the job does the same.
- Expect: PROBE gets -32004 with a null id and is closed before its hello, each time. SNAP(H), TREE, `config.toml` and `ask` are unchanged. The client outside is served. Nine calls at once on one connection give one `busy` (M4 SV3). A closed connection cancels its reads, and a reject whose write has begun runs to its end (SV5).
- Runs: [I], PR1; the rows for reject, undo and chat delete PR2.

**T-D10a-16 What `dream.items` shows**
- Verifies: SM2, NO4
- Setup: candidates in each state, WAIT and HOLD benched, a rejection. Sources with each origin: typed, reply with its question, pasted, harness fact, repo. One text looks like a header, holds bidi characters and `<script>`.
- Expect: each source has its origin, day, chat and text as stored, and a reply its question. The origin is the stored one, also when the text claims another. A rejection is listed with its claim, day and no sources; a benched memory with `held`. With 230 items: 200 and `left: 30`. `projectId` PB shows nothing of PA. `commit` is memory's commit at the read.
- Expect also: WAIT and HOLD have `summary`, `openWhen` and `daysLeft`, the last one the same as `left` in the newest note. A candidate has none of the three.
- Runs: [I], PR1.

**T-D10a-17 Busy, damaged, on hold, running**
- Verifies: SM4, SM3
- Rows:

  | Method | A run in doubt | Dream state damaged | Memory `held` | A dream runs |
  |---|---|---|---|---|
  | `notes`, `items`, `run`, `runs`, `memory`, `marks`, `undoPreview` | the last whole state | `dreamStateUnavailable` | answered | answered |
  | `noteSeen`, `accept`, `dropRejection`, `reject` of a candidate | `dreamStateBusy` | `dreamStateUnavailable` | works | works |
  | `reject` of a memory, `undo` | `dreamStateBusy` | `dreamStateUnavailable` | M4's `held` | works |
  | `consent`, `settings`, `setSettings` | works | works | works | works |
  | `report` | the numbers of the ledger on disk | `dreamStateUnavailable` with the ledger damaged | answered | answered |
  | `startFresh` | `notAllowed` | T-D10a-63 | refused, also when dream state is damaged | `notAllowed` |
  | `stop` | `{}`, nothing changes | the same | ends a paused run's model steps | T-D10a-55 |
  | `chat.delete` | the chat goes, the rest waits | the same | the chat goes, ticked memories wait | works |

- Expect: `dreamStateUnavailable` has `why`, here `damaged`; the same with a newer file and with a link in the way, each with its own word (Q36). Every refused call leaves SNAP(H) and TREE as they were: no memory commit is made when the rest couldn't follow. After the cause is gone, the same call works.
- Runs: [I], PR2.

**T-D10a-53 Every night is in the list, with a note or without**
- Verifies: SM1, SM2, NO3
- Setup, one run each: (a) FULLNIGHT; (b) a night that read 41,000 tokens and found nothing, so it has no note; (c) an `empty` one with 0 tokens; (d) one dropped after 7 days, with 12,000 tokens spent (D6 S5); (e) one stopped by the user; (f) one run by `/dream now`; (g) one whose skeptic is another model than the dream's; (h) an open run; (i) a trial night's.
- Expect:
  - `dream.runs` lists a to g, newest first, each with its `end` and tokens. h and i aren't there.
  - b has `end: "applied"`, `note: false`, 41,000 tokens and neither `seen` nor `counts`. c has `empty` and zeros, d `cancelled` and its 12,000. In g the tokens are the sum of both models.
  - a has `counts` of 1 learned, 2 being checked, 1 that needs you and 2 gone (FADE and PTR), equal to its note. After `dream.noteSeen` it has `seen: true`.
  - `dream.notes` gives neither b nor c, and marking the newest note as seen changes nothing in b.
  - No entry holds a title, a claim or a reason. With 230 runs: 200 and `left: 30`, then the rest by `before`, none twice. A run older than 90 days, whose traces are trimmed, is still listed with its `end`.
- Runs: [I], PR1.

**T-D10a-54 Why a memory has its score**
- Verifies: SM1, SM2
- Rows:

  | Row | Id | Answer |
  |---|---|---|
  | a | TESTS, by the dream: promoted at 50, one reward, two blames, ten decay days | the score as in the ledger, in points; `history` with each of them, its task and its day |
  | b | FADE | 12, `state: "deletion"` |
  | c | NEW, promoted last night | 50, one `set`, `lastUsed` null |
  | d | WAIT and PTR in `bench/` | WAIT: `score` null, `probation`. PTR: its score, `stale` |
  | e | OWN, by the user, after a dream saw it | its score and `confidence: "medium"` (D7 NU4, RP3) |
  | f | OWN before any dream | `score` null, an empty `history`, and no error |
  | g | IDX | `score` null (D7 NU3) |
  | h | an id that isn't there; `root` | `unknownMemory` |
  | i | a deleted one | `deletedMemory` |
  | j | an id in the wrong form | a plain -32602 |

- Expect also: the history's points, applied from the oldest on, give the score, also where it was cut at 0 or 100. The first blame, which costs nothing, is listed with 0 points. A memory with 230 lines gives 200 and `left: 30`. The score is the same in A and B, right after a dream too. `lastUsed` is the day of the newest task that declared the memory (Q33). No call changes a file, and none holds a text of the memory or a chat.
- Expect also: an entry with a task has `chat` once the task has its label, and an entry without a task or a label has none.
- Runs: [I], PR1.

**T-D10a-55 "Stop for tonight"**
- Verifies: SM1, SM4
- Setup: dreams are on. SC holds each call at a gate. NIGHT(4) has two chats to read and three debates to hold. `dream.stop`:

  | Row | When | What follows |
  |---|---|---|
  | a | in the afternoon, with nothing due and no run | nothing changes, and tonight's run starts as always |
  | b | 22:30, the run is due and waits for the user to leave | no automatic run in this night, also after 10 idle minutes and after a restart (Q32), and `dream.runs` has no entry for it |
  | c | the run is paused, because the user is back | no further request; the steps without a model and the commit follow |
  | d | a reading call is in flight | the call may end, its answer is stored and its cost counts; no further request |
  | e | the second of a debate's three calls is in flight | the same; the claim stays a candidate, without a verdict |
  | f | between a refused flex call and its second try | the second isn't sent |
  | g | during the commit, at `W4.10` and at `A.cand1` | commit and note end as without the stop, byte for byte |
  | h | twice, from A and B at once | as once |
  | i | d, and the daemon is killed right after the answer | after the restart the run ends without a request |

- Expect for c to f, h and i:
  - What was found before the stop is kept, the run ends `applied`, and `dream.runs` has `stopped: true`. The night has had its run: no other starts by itself before 22:00.
  - The note has no line for the stop and doesn't say `budget`: the user did it.
  - NIGHT(5) reads the rest and holds the debates that were left. No stored answer is paid for again.
  - `enabled` and the yes are unchanged, and `ask` stays false.
- Then `/dream now` in the same night, after each row: `{ started: true }`, and it works with what is left of tonight's cap (Q31). With nothing left: `capUsed`. While the stopped run still works on its last steps: `alreadyRunning`, and no request follows. In c, before the paused run has ended, it carries that run on, model steps included. After g it is a second run.
- Runs: [I], PR1.

**T-D10a-56 What the user read is what they judge**
- Verifies: SM2, RJ1, AC1
- Setup: `base` is the `commit` of the answer in which A read the text. Then, before A's `dream.reject` of NEW or `dream.accept` of HOLD:

  | Row | Since A read it | Answer |
  |---|---|---|
  | a | nothing | works |
  | b | the user edited OWN, so memory has another commit | works, unlike M4 WR2 |
  | c | B renamed it; B edited its body | `staleBase` with the new commit |
  | d | an outside change to its text was accepted | `staleBase` |
  | e | a dream added evidence, or moved it; another memory's link to it changed | works: the text is the same (Q34) |
  | f | it was changed and changed back | works |
  | g | B rejected it, or B tapped Accept | as if it had worked (T-D10a-20, T-D10a-24) |
  | h | A read it as a candidate, and a night made it a benched memory under the same id | `staleBase`: its text is a new one |
  | i | a candidate, still one; memory has moved | works |
  | j | `base` is no commit of svapna's line, or went with "Delete forever" (D12) | `staleBase` |
  | k | no `base` in the call | a plain -32602 |

- Expect also: `staleBase` writes nothing and pushes nothing. After a new read, the same call works. `staleBase` comes before `wouldOrphan`; a child that B added since makes `wouldOrphan` count it, never go with the memory unasked.
- Runs: [I], the rows for Accept PR1, for reject PR2.

**T-D10a-57 What a night made of each learning**
- Verifies: SM1, SM2, NO4
- Setup: a FULLNIGHT that also debated four claims: one `not_yet`, one `reject` with `too_broad`, one that failed AF3, one accepted with too few sources (D5 AF5). It dropped a benched memory after BE4. NEW has a typed source, a reply with its question and a pasted one.
- Expect of `dream.run`:

  | Learning | `outcome`, `reason` | `now` |
  |---|---|---|
  | NEW | `live`, `none` | `live` |
  | WAIT | `benched`, `none` | `benched` |
  | HOLD | `needsYou`, `none`, `held: true` | `benched` |
  | the four claims | `notYet` with D5's code; `refused`, `too_broad`; `refused`, `failedCheck`; `notYet`, `none` | `open`; `refused`; `refused`; `open` |
  | the benched one | `dropped`, `contradicted` | `deleted` |
  | FADE | `deleted`, `faded` | `deleted` |
  | PTR | `hidden`, `hidden` | `benched` |

  - Each has `title`, `kind`, `scope` and its sources with day, chat, origin and text as stored. The debated ones have `for` and `against` word for word from the trace; FADE and PTR have neither. NEW was debated on an earlier night: its arguments come from that run's trace, while it is there.
- Then, in turn, and `dream.run` again: the user renames NEW (its new title and `body`); rejects NEW (`now` is `rejected`, `outcome` still `live`, the tombstone's title, no `body`); a later night promotes WAIT (`now` is `live`); CH1 is deleted (its sources and every argument that rested on it are gone, and nothing says what they said); a title becomes a secret (null).
- An open run and an unknown id give `unknownRun`. A run trimmed after 90 days has the note's data, `trimmed: true`, no lines and no learnings. With 230 learnings: 200 and `left: 30`. No call changes a file.
- Expect also: `summary` and `openWhen` for what is live or on the bench and for nothing else, and not when they hold a stored secret. `daysLeft` for WAIT and HOLD, equal to the note's `left`, and for no other.
- Runs: [I], PR1; the rows for reject and chat delete PR2.

**T-D10a-58 Marks, and how a window learns of a change**
- Verifies: SM1, SM2
- Marks. Setup: PTR stale in `bench/`, FADE below the line, a stale one of PB, a user memory below the line, OWN below the line, a pinned one below the line, TESTS with `notWorking` from two tasks, another from one task only.
  - `dream.marks` gives `stale`: PTR and PB's, with titles. `fading`: FADE, the user memory and OWN, not the pinned one (D7 FA4). `notWorking`: TESTS only. WAIT and HOLD are in no list.
  - With `projectId` PA: nothing of PB and nothing of the user scope. An edit of TESTS, a rescue of FADE and a return of PTR show in the next call. A stale title that is a secret now is null. With 230 marks: 200 and `left: 30`. With no mark: three empty lists.
- The push. A and B are connected. Each of these gives both one `dream.changed {}`: a run is applied, with a note or without; a run settled by `recover()`; `noteSeen`, `accept`, `reject`, `dropRejection`, `undo`, `consent`, `setSettings`, `startFresh`, and a `stop` that stops something; the cleaning after a chat delete (Q35). The one when the question appears is T-D10a-08's, the one at 05:00 T-D10a-60's.
  - None comes for a read, a refused call, a second tap that changes nothing, a `stop` with nothing to stop, or a run that hasn't been applied.
  - It comes after the change can be read: a read that B sends on it already shows the change. For a reject, the waiting item and the record are gone by then too.
  - Its params are exactly `{}`. A window that was away gets none later and reads anew. A client that doesn't read holds up nobody.
- Runs: [I], PR1; the rows for reject, undo and chat delete PR2.

**T-D10a-62 Whether dreams help, as data**
- Verifies: SM1, SM2
- Setup: ledgers of D8's test cases, with D8's program run on the same home for comparison.

  | Row | The ledger | The answer |
  |---|---|---|
  | a | no dream yet | `windows: []`, `compared`, `cut` and `filling` 0, `drops` null |
  | b | 9, 10 and 11 dreams, each with one full window | 9, 10 and 10 windows, newest first; `compared` 9, 10 and 11 |
  | c | one dream that promoted in PA and PB, both windows full | two windows with the same `run`, by project id; `compared` 1 |
  | d | "not corrected" is full, and too few tasks count for "passed the first time" | the window is there; `passedFirst` is `{ none: "tooFew" }` |
  | e | a project with no tests | `passedFirst` is `{ none: "noTests" }` |
  | f | 24 of 30 before, 11 of 20 after | those counts, with 80 and 55 percent |
  | g | 3 windows cut short, 2 still filling | `cut` 3, `filling` 2, and none of the five is in `windows` |
  | g2 | one window full for one rate and cut for the other; one cut for one rate and still filling for the other | the first is in `windows` only; the second counts in `cut` only (Q37) |
  | h | 4 and then 5 days without a promotion that count, with 6 windows after dreams | `drops` null, then both pairs |
  | i | 4 windows after dreams, 9 such days | `drops` null |

- Expect also:
  - Each number is the one the program prints. No percentage is without its counts.
  - The answer holds ids, times, numbers and the two fixed words. Nothing in it says that a drop would have led to anything.
  - SNAP(H) is the same before and after. It is answered while another thread holds D1's locks. Two calls give the same answer.
  - After `dream.startFresh` it is row a's (D1 SF3).
- Runs: [I], PR1.

**T-D10a-63 Starting dreams fresh**
- Verifies: SM1, SM2, SM3, D10a-A11
- Setup: BASE and FULLNIGHT, two rejected candidates, a waiting item, a limit of 90,000 and `keepAwake` true. Then the test damages the files, or raises a file's `v`.

  | Row | Dream state | Memory | `seen` | Result |
  |---|---|---|---|---|
  | a | `damaged` | ok | `damaged` | `{}` |
  | b | `newerFormat` | ok | `newerFormat` | `{}` |
  | c | `newerFormat` by now; the page was read when it was `damaged` | ok | `damaged` | `notAllowed` |
  | d | `ready` | ok | either | `notAllowed` |
  | e | `guardFailed` | ok | either | `notAllowed`; the link and its target are untouched |
  | f | a run in doubt | ok | `damaged` | `notAllowed` |
  | g | `damaged` | `held`; still starting | `damaged` | M4's `held`; `notReady` |
  | h | `damaged`, called from A and B at once | ok | `damaged` | one works, the other gets `notAllowed` |
  | i | `damaged`, and the folder can't be renamed | ok | `damaged` | an error; the same call works later |
  | j | `damaged` | ok | none, or another word | a plain -32602 |
  | k | `damaged`, found while a run still holds the run lock | ok | `damaged` | `busy`; it works once the run has let go |

- Expect after a and b:
  - The old files are in one `dreams.broken-<time>\` folder, byte-identical. TREE is unchanged, and no memory commit was made.
  - `dream.notes`, `dream.runs` and what needs the user are empty, without an error. The old runs give `unknownRun`, `dream.undoPreview` gives `{ none: "nothingToUndo" }`, `dream.report` has no window.
  - `dream.settings` is as before: on, the same yes, 90,000, `keepAwake` true. `ask` is false.
  - `dream.memory` of TESTS has `score` null and an empty history, and 50 after the next dream (D7 NU4).
  - `/dream now` answers `capUsed` until the next 22:00, and SC has no request before it. That night runs.
  - A and B each get one `dream.changed`.
  - What was rejected as a memory still needs D5 SO6 to come back. A rejected candidate may come up again with D5 SO2's number (D1 SF7).
- Expect in every refused row: SNAP(H) unchanged, no push.
- Runs: [I], PR1.

**T-D10a-64 Nothing from before a fresh start is applied again**
- Verifies: SM5, D10a-A11
- Rows, each a commit whose rest never followed, since the daemon was ended at `W4.12`: (a) `dream.reject` of WAIT, with its waiting item; (b) `undo(NIGHT(3))`; (c) the ticked L1 of a deleted chat. Before the restart the test damages the ledger. Then the user starts fresh.
- Steps: a restart; a task opens; two nights; a second restart.
- Expect:
  - No ledger line comes from the old commit: no `undone`, no `scoreSet` or `bench` with an undo's key, no `pendingLeft`. FADE, which b brought back, gets its 50 by D7 NU4 like any memory without a score.
  - What the commit removed stays removed. WAIT, NEW and L1 are in no task's slot, and the tombstones keep their reasons.
  - (c) the choice in `deleted.json` still counts: the cleaning is finished, L1 is found gone, and no second commit is made (CD4).
  - **Control:** a reject made after the fresh start and cut at the same point is finished at the next start, as in T-D10a-27.
- Runs: [I], PR2.

**T-D10a-67 A file on the bench, opened from the Memory page**
- Verifies: SM6, SM3
- Setup: in `bench/` are PTR (stale), OUT (`unchecked`, it came from outside), KEPT (`unchecked`, edited by the user before a fresh start), and WAIT and HOLD, which are still being checked. Each row starts from the same home.

  | Call of M4 | PTR, OUT, KEPT | WAIT, HOLD |
  |---|---|---|
  | node read | the text as in the file | `notAllowed` |
  | edit | live with the new text | `notAllowed` |
  | restore | live with the text of the version chosen | `notAllowed` |
  | delete | gone from `bench/`, with the tombstone that a live one gets (`userDeleted`) | `notAllowed` |

- Expect:
  - Each change is one commit with actor `user`. After an edit or a restore the file is in `nodes/` and no longer in `bench/`, and the agent can open it in the next task. No dream has to promote it.
  - After any of the three, OUT and KEPT are off the list of what needs the user, and PTR is no longer in `stale` of `dream.marks`. A delete isn't a rejection.
  - A refused call leaves SNAP(H) and TREE unchanged. `dream.items` still gives WAIT and HOLD, for their own page (D10b DP3).
  - **Control:** the same calls on a live memory work as in M4.
- Runs: [I], PR1.

## Accept (AC)

**T-D10a-18 Accept, and when it takes effect**
- Verifies: AC1, AC2, D10a-A3
- Setup: HOLD benched on NIGHT(3), 25 Dec, with 5 active days, so it is due on the night of 31 Dec: a day counts once it has ended (D5 BE2). A dream runs each night.

  | Row | The tap | HOLD |
  |---|---|---|
  | a | 26 Dec | promoted on 31 Dec, not before |
  | b | 2 Jan | promoted that night |
  | c | during the run of 2 Jan, before its commit; during the run that would drop it, T-D10a-86 | promoted by that run or the next, never twice |
  | d | never | on the bench on the night of 24 Jan (day 30), dropped as `expired` on the night of 25 Jan |
  | e | 24 Jan at noon | promoted that night |
  | f | 26 Dec, then dreams are off until 3 Mar | promoted by the first dream after, if BE3 holds |

- Expect: one ledger line with the key `accepted:psh00001`, by `user`, and the record's `held` is false. The tap makes no memory commit, and the agent doesn't see HOLD before its promotion. In d its tombstone has the reason `dropped` (D3 OPS7), and the note names it on the first morning and in its last week. `expired` isn't a rejection: the same habit can be learned again with 4 tasks.
- Runs: [I], PR1.

**T-D10a-19 The tap skips no check**
- Verifies: AC1, D10a-A3
- Rows, HOLD is accepted and on its day: (a) a chat of the project isn't read; (b) its file was changed outside; (c) the user contradicted it and BE4 says `drop`; (d) BE4 says `unclear`; (e) a live memory has its title; (f) M2 refuses it for a secret.
- Expect: not promoted that night in any row. (a), (e), (f) it waits and is promoted once the cause is gone, without a second tap. (b), (c) deleted with the reason `dropped`, which isn't a rejection. (d) 3 more active days.
- Runs: [U], PR1.

**T-D10a-20 Twice, or on something that can't be accepted**
- Verifies: AC1, D10a-A3
- Rows: (a) twice, from A and B at once; (b) after its promotion; (c) WAIT, which isn't held; (d) a candidate; (e) a live memory; (f) a rejected or undone one; (g) an id that isn't there; (h) a stale one on the bench; (i) an id in the wrong form.
- Expect: (a) both answer as if it had worked, one ledger line. (b) to (f), (h) `notWaiting`. (g) `unknownLearning`. (i) a plain -32602. Only (a) changes a file. An accept that a cut ended once its line was written is finished by the next start without another tap, and a second accept changes nothing more; one that was cut before its line is made by the second: one ledger line, `held` false, and the waiting note back with the agent.
- Runs: [I], PR1.

## Reject (RJ)

**T-D10a-21 "This is wrong" on a live memory**
- Verifies: RJ1, RJ2, SM3, SM5, D10a-A4
- Setup: NEW is live under IDX, OWN links to it with `conflicts`, and NEW opens two memories: C1, which TESTS opens too, and C2, which only NEW leads to.
- Steps: `dream.reject { id: "pnpm0001", base }`; then with `orphans: { kind: "keep", under: "cnvx0001" }`. A second home: the same with `{ kind: "delete", count: 1 }`, and with `count: 2`.
- Expect:
  - Without a choice: `wouldOrphan { count: 1 }`, nothing written (Q9).
  - Then one commit with M4 OP7's message (`Svapna-Actor: user`, `Svapna-Action: delete`). The file and every link to it are gone. IDX opens C2 in NEW's place.
  - The tombstone is golden: `v = 2`, `title`, `summary`, `kind`, then M1's keys, `reason = ["userRejected"]`.
  - With `delete`, C2's reason is `userDeleted`: the user judged NEW only. `count: 2` gives `wouldOrphan` again.
  - Evidence for NEW that waits among the candidates under its id (D3 WR12) goes too.
  - The next task's memory slot and `memory_open` don't give NEW. OWN is unchanged but for its link.
- Runs: [I], PR2.

**T-D10a-22 "This is wrong" on a benched memory**
- Verifies: RJ1, RJ2, RJ5, D10a-A4
- Rows: (a) WAIT, with its waiting item `w0000002`; (b) HOLD before and after the tap; (c) PTR, stale on the bench; (d) WAIT after the user dropped the item.
- Expect: a commit that removes the bench file and writes the tombstone with `userRejected`, the summary and the kind. The record in `candidates\` is gone. (a) `w0000002` leaves with `pendingLeft` `userRejected`, and the next task's SLOT is without it. (b) the `accepted` line does nothing any more. No later dream promotes, unbenches or adds evidence to it.
- Runs: [I], PR2.

**T-D10a-23 "This is wrong" on a candidate**
- Verifies: RJ1, RJ3, RJ5, D10a-A4
- Rows: a candidate that is `open` with 2 sources, a verdict and a contradicting observation; `refused`; `ungrouped`; `rejectedBefore`; one with a waiting item; one in `user.json`.
- Expect: no memory commit. The item in the file is exactly `{"id","chats":[],"kind","claim","day":"2026-12-26","state":"rejectedByUser"}` (Q10). FIND of its snippets, questions, verdict and arguments finds nothing in `candidates\`. The waiting item leaves with `userRejected`. SO7's expiry doesn't drop the rejection after 20 active days, nor after a year. For `rejectedBefore`, the day is the new one, so the count starts again.
- Runs: [I], PR2.

**T-D10a-24 What can't be rejected**
- Verifies: RJ1
- Rows: OWN (by the user); IDX (an index a dream made, Q9); a dream's memory that the user edited since (`protected`); a deleted one; a candidate already rejected; an unknown id; `root`; a memory of another project than the page's.
- Expect: OWN and IDX `notFromDream`. The edited one is rejected like any other: a dream wrote it, and the user says it is wrong. The deleted one and the rejected candidate answer as if it had worked, and change nothing. Unknown and `root`: `unknownLearning`. The last one works: an id is unique in all of memory. No refused row writes anything.
- Runs: [I], PR2.

**T-D10a-25 What it takes to come back**
- Verifies: RJ4, D10a-A4
- Setup: the claim "Use pnpm" is rejected on 26 Dec at 10:00, once as a live memory, once as a benched one, once as a candidate, and once undone with the night. SC answers grouping with "the same as the rejected one".

  | Row | Afterwards | Debated? |
  |---|---|---|
  | a | nothing new, ten nights | no |
  | b | 2 new typed sources in 2 tasks | no |
  | c | 3 new sources in 3 tasks, 2 typed and 1 reply | yes |
  | d | 2 new ones and 1 typed on 25 Dec that is read only now | no |
  | e | 3 new quotes in 2 tasks | no |
  | f | a behaviour: 3 new tasks; then 4 over 5 active days | no; yes |
  | g | `/remember Use pnpm.` once | yes, that night |
  | h | the same words three times in PB | PB counts by its own table: a rejection in PA isn't one in PB |

- Expect: "no" means no debate call and no bench file. In b, d, e and f's first part the note says `rejectedBefore` once for each night that brought a new source; in a nothing. In c, f and g the skeptic's request says that the user rejected this and when. If it is accepted, it gets a new id and goes through the bench. The old tombstone stays. **Control:** the same claim deleted with M4's plain delete, faded, or dropped from the bench, needs only 2 sources.
- Runs: [U], PR2.

**T-D10a-26 Taking a rejection back**
- Verifies: RJ6, D10a-A4
- Rows: (a) `memory.restore` of the rejected live NEW; (b) of the rejected benched WAIT, with a parent (Q11); (c) `dream.dropRejection` for a rejected candidate (Q10); (d) c twice; (e) c for a memory's id.
- Expect: (a) M4 OP9: live, `protected`, the tombstone gone. The next dream sets its score to 50 and clears its strikes, and new evidence is added to it instead of counting as `rejectedBefore`. (b) live in `nodes/`, since the user asked for it, and no later dream puts it back on the bench. `memory.restorePreview` and M4's history show its version from `bench/`. (c) the item is gone from `candidates\`; the same claim then needs D5 SO2's number again. (d) no change. (e) `unknownLearning`. The waiting item doesn't come back in any row.
- Runs: [I], PR2.

**T-D10a-27 A cut or a fault in the middle of a reject**
- Verifies: SM5, RJ5, D10a-R1
- Steps: reject WAIT, which has a waiting item, with a cut at each point of "user commit" and "the rest of it". Restart, then open a task before any dream. Second part: no cut, but `pending\<PA>.json` is locked for longer than the retry time after the commit; then a task opens; then the lock goes, and only one thing happens: a task opens, or a dream starts.
- Expect: up to `W4.10` the reject didn't happen and everything is as before. From `W4.11` on it did, and after the restart the record, the item and `pendingLeft` are done, once each, as soon as `recover()` has answered. No task ever opens with WAIT's text in its slot after the commit was made: not in the moment after a start when tasks can open and `recover()` hasn't answered yet (D6 ST1), and not in the second part, where the item is hidden at once. Once the lock is gone, the rest is done before that task's first request, or before the dream's first step (Q12). The call answers with the commit. Three more restarts change no byte.
- Runs: [I], PR2.

**T-D10a-28 Rejecting while a dream runs**
- Verifies: SM4, RJ4
- Setup: NIGHT(4) would promote WAIT, add evidence to NEW, and bench a candidate X that was matched against NEW.
- Rows, the user rejects NEW, WAIT and the candidate X, each (a) before Stage A; (b) with the debate in flight; (c) after the last answer; (d) at the gate after `result.json`; (e) while the commit is applied; (f) right after `applied`.
- Expect: the call never answers `dreamStateBusy` and waits at most for the commit. In a to c the dream leaves out the rejected thing and its events. In the row for NEW, X isn't benched either: it goes back among the candidates without its verdict (D3 WR6, WR12). In d the reject lands before the memory commit or after the apply, never between. In e and f it removes what the run has just written. X has a new text once the night has benched it, so in d, when the reject comes after the apply, and in e and f a `base` from before the night gives `staleBase` and writes nothing, and the same call with the `commit` of a new read removes it (T-D10a-56 h). At the end nothing rejected is live, benched, a live candidate or in a new task's prompt, and the rest of the night is there.
- Runs: [I], PR2.

## Undo last night (UD)

**T-D10a-29 Which night can be undone**
- Verifies: UD1, D10a-G1, D10a-A5
- Setup: NIGHT(3) (25 Dec) promoted NEW. Each row goes on from there; `undoPreview`, then `undo(NIGHT(3))`.

  | Row | Since then | Result |
  |---|---|---|
  | a | nothing | undone |
  | b | a night that only added evidence and changed scores | undone |
  | c | an `empty` run, and a night with only a note | undone |
  | d | a night that only hid PTR as stale, or only moved ROOTP (Q13) | undone |
  | e | a night that benched WAIT; the same with a promotion, a deletion | `notNewest`; the preview is about the later night |
  | e2 | NIGHT(4) promoted one memory, and that one was deleted forever since (D12 HO6) | `notNewest`; the preview is about NIGHT(4) and gives `{ none: "nothingToUndo" }` |
  | f | the night of e, undone | `notNewest`: undo never walks back a second night |
  | g | FC at 1 Jan 2027 23:59 local (day 7) | undone |
  | h | FC at 2 Jan 2027 00:00 local (day 8) | `tooOld`; the preview gives `{ none: "tooOld" }` |
  | i | the commit was made on 25 Dec, its apply cut, and finished on 28 Dec | day 7 is still 1 Jan |
  | j | the clock is set back to 24 Dec | undone |
  | k | no run ever changed memory | `nothingToUndo` |
  | l | an open run's id, a trial night's, an unknown one | `unknownRun` |

- Row e2 runs once D12 is built.
- Expect: every refusal leaves TREE and SNAP(D) unchanged. One learning can still be rejected in e to h.
- Runs: [I], PR2.

**T-D10a-30 A night with every row of the table**
- Verifies: UD2, UD5, D10a-R3, D10a-A5
- Setup: BASE, then FULLNIGHT on NIGHT(3).
- Steps: `undoPreview`, twice; `undo`.
- Expect:
  - The preview changes nothing and gives `goes`: NEW, WAIT, HOLD. `back`: FADE. `stays`: PTR (`hidden`), ROOTP (`moved`), KID (`moved`). TESTS isn't listed: its evidence and score just stay.
  - After the undo NEW, WAIT and HOLD have tombstones with `reason = ["undone"]`, summary and kind. FADE is in `nodes/` with an `open` link at the end of IDX (Q16), byte-identical to its file at the run's base, its tombstone gone. KID hangs under IDX and FADE. No index was made that night, so none goes. PTR is still in `bench/`, ROOTP under PIDX. TESTS keeps its new evidence.
  - Ledger, by `user`: FADE's `scoreSet` 50000, its `bench` `none`, `undone:<run>`. TESTS' score isn't touched. `w0000002` leaves with `undone`. The records of WAIT and HOLD are gone.
  - The next dream doesn't delete FADE again, although it had 30 days below the line.
  - The three lists are worked out from the run's record and commit: the same with `note.json` deleted by the test.
- Runs: [I], PR2.

**T-D10a-31 The undo commit**
- Verifies: UD4, D10a-R2, I
- Golden message for T-D10a-30:

  ```
  svapna memory: undo

  Svapna-Actor: user
  Svapna-Action: undo
  Svapna-Undo-Run: <run>
  Svapna-Project: <PA>
  Svapna-Node: cmmt0001
  Svapna-Node: cnvx0001
  Svapna-Node: fade0001
  Svapna-Node: pnpm0001
  Svapna-Node: psh00001
  ```

- Rows that must not parse: the trailer with another action; the action without the trailer; two such trailers; a run id in the wrong form; actor `dream` or `svapna`.
- Expect also: `write` with the action `undo` and no run gives `invalidChange`. FADE's `protected` is false and its `updated` is the old one. Without use it falls from 50 to under 20 in 61 active days and is deleted 30 later, like any memory of a dream. **Control:** the same text brought back with `memory.restore` is `protected` and never deleted by a dream. A FADE that was `protected` before the run comes back `protected`. `find_run` still finds the dream's commit below the undo. M4's history shows the version with the action `undo`. The wire's action list gains `undo` and `dream`, so a dream's commit shows the action `dream`, which D1 left out.
- Runs: [U] + [I], PR2.

**T-D10a-32 What the user touched since stays as it is**
- Verifies: UD3, D10a-A5
- Setup: FULLNIGHT. Rows, after it and before the undo:

  | Row | Act | At the undo |
  |---|---|---|
  | a | the user edits NEW's body | NEW stays, `touched` |
  | b | pins NEW; pins and unpins it | the same |
  | c | moves NEW to another parent, so only the parents' files changed | the same |
  | d | puts a new memory of their own under NEW | the same, and theirs stays |
  | e | rejects or deletes NEW | stays deleted, with the user's reason |
  | f | restores FADE themselves and edits it | the user's version stays |
  | g | accepts an outside change to NEW | NEW stays |
  | h | taps Accept on HOLD | HOLD goes: a tap doesn't change the memory |
  | i | a later dream adds evidence to NEW | NEW goes |
  | j | deletes a chat, and WAIT loses one evidence item (T-D10a-39) | WAIT goes |
  | k | touches every memory of the night | `nothingToUndo`; the preview lists them all under `stays` |

- Expect: a touched file is byte-identical after the undo, its score and waiting item unchanged, and it doesn't count as rejected. The rest of the night is undone as usual. In j the chat's cleaning is a user commit on WAIT's file, and doesn't count (Q15).
- Runs: [I], PR2.

**T-D10a-33 When something can't come back as it was**
- Verifies: UD2, UD4, SM3
- Setup: the night deleted FADE. Rows, before the undo:

  | Row | In the way | FADE |
  |---|---|---|
  | a | FADE linked to a memory that the same undo deletes, or that is gone | back, without that link (Q16) |
  | b | IDX, its old parent, was deleted by the user; or its old parent was TESTS, which has 20 links now | back, under its kind's index as D3 PL finds or makes it (Q16) |
  | b2 | IDX has 19 links, or all 20, so that not even a next index fits under it | with 19 back under IDX, with 20 in the root |
  | c | the user made a memory with the same title | stays deleted, `titleTaken` |
  | d | it holds a value that is a secret since today | stays deleted, `secret`, with no title |
  | e | the commit of its code reference is gone (M2 CR5) | stays deleted, `codeRefGone` |
  | f | it was deleted from `bench/`, after 30 days as stale | back in `bench/` as stale, its 30 days start again (Q17) |
  | g | a benched memory was dropped by that night (D5 BE4, reason `dropped`), its record with it | back in `bench/`, not live, 3 active days again (Q17), with a record that waits for the yes (T-D10a-89) |
  | h | CH1, one of its two typed sources, was deleted | back, without CH1's snippet (Q19) |
  | i | CH1, its only typed source, was deleted | stays deleted, `evidenceGone` (Q19) |

- Expect: the other rows of UD2 are undone in every row, in one commit. The preview already says what stays and why. Nothing that was on the bench ever reaches the agent through an undo. When the secret list can't be built, the undo is refused with M4's `secretsUnavailable`.
- Runs: [I], PR2.

**T-D10a-34 An undo is made once, for what the user saw**
- Verifies: UD4, UD5, D10a-A5
- Steps: (a) undo twice, one after another; (b) from A and B at once; (c) after a restart; (d) with the `undone` line taken out of the ledger by the test; (e) preview in A, then the user edits NEW in B, then undo in A; (f) undo, then `memory.restore` of NEW, then undo again; (g) preview, a restart, then undo with that `base`.
- Expect: (a) to (d), (f) one commit in all, then `alreadyUndone`: the trailer in memory counts, not only the ledger. In f the restored NEW stays. (e) `staleBase`, nothing written (Q14); a new preview lists NEW under `stays`. (g) `staleBase`: this process has shown no preview; after a new one the undo works. `unknownRun`, `notNewest`, `tooOld` and `alreadyUndone` come before `staleBase`. An undo without a preview's `base` is a plain -32602.
- Runs: [I], PR2.

**T-D10a-35 An undo while tonight's dream runs**
- Verifies: SM4, UD6
- Setup: FULLNIGHT on NIGHT(3). NIGHT(4) runs and would add evidence to NEW and WAIT, delete KID and bench a new Y.
- Rows: A has read the preview, then undo(NIGHT(3)) (a) before its first call; (b) after its last answer; (c) at the gate after `result.json`; (d) at `A.cand1`; (e) after `applied`.
- Expect: a and b the undo works and the dream builds again: nothing for NEW and WAIT, no file or event of theirs comes back, Y is benched. d and e NIGHT(4) is the newest night, so the answer is `notNewest`, and nothing changes. c ends as a or as d, whichever got the lock first. No row ends with half of each.
- Runs: [I], PR2.

**T-D10a-36 A story: five nights, then "Undo last night", cut anywhere**
- Verifies: SM5, UD2, UD4, UD6, RJ4, RJ5, D10a-R1, D10a-A5
- The story:
  1. 21 Dec. The user types "Use pnpm here" (words N1) in CH1, and says it again in CH2 (words N2). NIGHT(-1) benches NEW for 3 active days, so it is due on NIGHT(3). Its text has the words M1.
  2. 23 Dec. REM(`Short commit messages`), words W1. NIGHT(1) debates the item: not yet.
  3. NIGHT(2) finds nothing.
  4. 25 Dec. The item's words come up again. NIGHT(3) is FULLNIGHT: NEW is live, WAIT benched with the words M2.
  5. 26 Dec. TK5 in CH2 opens, and the agent reads NEW with `memory_open`. NIGHT(4) adds evidence to TESTS and changes scores.
  6. 27 Dec, 08:00. `undoPreview`, `undo(NIGHT(3))`, with one cut. Restart. TK6 opens at once. NIGHT(5) runs.
- Rows: a cut at every point of "user commit" and "the rest of it", a second cut inside the repair at `F.cand1`, and no cut.
- Expect:
  - Up to `W4.10` nothing happened: NEW is live, and a new preview and undo work. From `W4.11` on the end is the same as without a cut, byte for byte but for times. Each ledger key is on one line.
  - TK6's memory slot, its list slot and every answer of the memory tools hold none of M1, M2 and W1, in every row from `W4.11` on.
  - NIGHT(5) reads nothing of CH1 and CH2 again: SC gets no request with N1, N2 or W1, and nothing is learned from them. Neither is it on NIGHT(6) to NIGHT(30).
  - Then three new typed sources in three tasks: the debate gets the claim, with the rejection.
- Search at the end, FIND(M1, M2, W1):
  - Must be gone from: `live`'s `nodes/` and `bench/`, `candidates\`, `pending\`, every START after the undo.
  - Stay in: the title and summary of the two tombstones; `history`; the traces of NIGHT(-1) to NIGHT(3), for 90 days; the records of tasks that saw NEW or the item (START, and TK5's tool result); the chats CH1 and CH2 themselves. In no other place.
- Runs: [I], heavy for the full table, five rows in CI, PR2.

**T-D10a-37 The headings a night made**
- Verifies: UD2, UD3
- Setup: the night promoted the first pointer of PB, so it also made PB's index for pointers and PB's `root.md`. Rows, then the undo:

  | Row | Also | Afterwards |
  |---|---|---|
  | a | nothing | the pointer and the index go in the one undo commit, with the root's link to it (Q18) |
  | b | the user put a memory of theirs under the index | the index stays, with that memory |
  | c | the user renamed the index | it stays, `touched` |
  | d | the night filled an index and made "More project conventions" for one more (D3 PL5) | the "More" index goes with its link; the first one stays |
  | e | an older night made the index, and the undo empties it | it stays; the next dream removes it (D7 NU3) |
  | f | NEW had taken ROOTP's place in the root (D3 PL7) | ROOTP stays where the dream moved it, `moved` |

- Expect: the preview's `goes` names the index of a and d. Its tombstone's reason is `faded`, as in D7 NU3 (Q29), and it isn't a rejection: the next pointer of PB makes a new index. Memory passes M2 in every row, and no root is removed.
- Runs: [I], PR2.

## Deleting a chat (CD)

**T-D10a-38 What the dialog is given**
- Verifies: CD1, CD6, SM2
- Setup: CH1 is behind: live L1 (CH1 only), live L2 (CH1 and CH2), live L3, whose snippet of CH1 was pushed out by five newer ones while the ledger still has the source, B1 and B2 on the bench, one stale memory L5 in `bench/`, two candidates, the waiting items `w1` and `w2`, a rejected memory. Also OWN, and L4 from CH2.
- Expect: `memories` are L1, L2, L3 and L5 with scope and title, L5 with `stale: true` (Q22); `items` are `w1` and `w2` with their text; nothing is marked as ticked. `goes` counts what goes anyway: 2 candidates, 1 benched memory, trace lines. `stays` has each word of CD6 that applies here. OWN and L4 aren't there. A chat with nothing behind it gives three empty lists. With 230 memories: 200 and `left: 30`. A run in doubt: the last whole state. Dream state damaged: `dreamStateUnavailable`; the delete is still offered, and the dialog says that the list is missing and that no memory will be deleted (Q24). The preview changes nothing.
- [R] The dialog's words name every place that T-D10a-41's search lists as "stays".
- Runs: [I] + [R], PR2.

**T-D10a-39 A benched memory, by what it rests on**
- Verifies: CD1, CD3, D10a-R4, D10a-A6
- Rows; CH1 is deleted, nothing ticked:

  | Row | Evidence | The benched memory |
  |---|---|---|
  | a | typed in CH1, twice | deleted, reason `dropped` (Q22) |
  | b | typed in CH1, typed in CH2 | stays, only CH2's item left, its day unchanged |
  | c | typed in CH1, a reply in CH2 | deleted: no typed evidence is left |
  | d | typed in CH1, pasted text in CH2 | deleted |
  | e | an AI failure: a harness fact of CH1, one of CH2 | stays with CH2's (Q22), also when that task's record in CH1's `tasks.jsonl` can't be read |
  | f | an AI failure: harness facts of CH1 only | deleted (Q22) |
  | g | a user memory: typed in CH1, typed in CH3 of PB | stays with CH3's |
  | h | HOLD, typed in CH1, already accepted | deleted |
  | i | typed in CH1, and a line of the preferences box (D3 FM3) | stays with the box's line |
  | j | a stale one on the bench, typed in CH1 | not deleted by itself: it is listed for a tick (Q22) |

- Expect: all deletions and all evidence changes are in one user commit. (a) isn't a rejection: the same claim typed in two new tasks is debated as new. In b, e, g and i the file is canonical, the approval hash still fits, and it is promoted on its day. No live file changes.
- Runs: [I], PR2.

**T-D10a-40 What goes from dream state, item by item**
- Verifies: CD3, D10a-G3, D10a-A6
- Rows for `candidates\`: (a) CH1 only: gone; (b) CH1 and CH2: CH2's sources stay, `chats` is `[CH2]`, the stored verdict and its text are gone (Q21); (c) `refused` and `ungrouped` from CH1: gone; (d) a contradicting observation of CH1 in a candidate of CH2: taken out; (e) `rejectedByUser`: byte-identical, its claim included; (e2) a `rejectedBefore` candidate with sources of CH1 and CH2: CH2's stay, and the mark; (f) one in `user.json` from CH1 and CH3: CH3's stays; (g) evidence for the live L2 that waits among the candidates under L2's id (D3 WR12): CH1's goes, CH2's stays; (h) a candidate put back with its finished text because the checker refused it: the text goes when it rests on CH1; (i) the last item of a file: the file is deleted.
- Rows for traces, in an applied run, a dropped run, an open run and one that is 89 days old: the line of CH1's part, of CH2's part, a debate on CH1 alone, on CH1 and CH2, on CH2 alone, a grouping line, a blame call of CH1, `.torn` files of both traces that hold half a line of CH1, a leftover temp file. **Control:** each line that D4 and D5 code writes has `chats` with every chat it rests on (D1 R4).
- A home that once ran the trial: `dream-trial\` is byte-identical afterwards (D6-P2, Q21).
- Rows for `pending\`: `w1` ticked: gone, `pendingLeft` `chatDeleted`; `w2` unticked: stays, and its `candidate` field is empty when the candidate went, so the next night looks at it again.
- Expect: every line that rests on CH1, alone or with others, is gone. The other lines are byte-identical and in order, and `stored(key)` still finds them, so a resumed run pays for none of them again. The `.torn` files with CH1's words are gone (Q21), and so are temp files left in `runs\`, `candidates\` and `pending\`. A torn last line of a trace is dropped, and no `.torn` file is made of it. The ledger is byte-identical but for `pendingLeft`. A candidate of b that had the verdict `accept` isn't promoted on what is left.
- Runs: [U], PR2.

**T-D10a-41 A story: a chat behind everything, deleted, cut anywhere**
- Verifies: CD1, CD2, CD3, CD6, SM5, MN2, D10a-R4, D10a-A6
- The story:
  1. 18 Dec, CH1. The user types six sentences, S1 to S6. On 22 Dec they add `/remember` with S7 and S8 (items `w1`, `w2`). CH2 has sentences of its own, K1 to K4, that repeat S2 and S4 in other words.
  2. NIGHT(-4) to NIGHT(3), with model texts marked by the chat they rest on: L1 live from S1. L2 live from S2 and K2. B1 benched from S3. B2 benched from S4 and K4. Candidate C1 from S5, C2 from S5 and K1. A candidate from S6, rejected by the user, whose claim holds S6. T1, a live memory from S6, rejected by the user.
  3. A task TK2 in CH2 opened while `w1` was on the list, and its agent opened L1.
  4. NIGHT(4) is stopped after its first answers, so a run is open. Its traces hold lines on CH1 and CH2.
  5. 27 Dec. `chat.deletePreview`; `chat.delete` for CH1 with L1 and `w1` ticked, L2 and `w2` not, with one cut. Restart. A task opens. NIGHT(5) resumes the run.
- Rows: a cut at every point of "chat delete" and "cleaning", two cuts in one repair (`P.cand1`, then `P.trace1-t`), and no cut.
- Expect:
  - Before `D.choice` nothing happened. From `D.choice` on the chat goes at the restart, before `recover()` has answered, and the rest right after its answer, before any dream or memory write. The end is the same as without a cut. The task that opens before that moment shows neither `w1` nor L1 (Q27).
  - The order holds in the log of SEAM-FS: the choice, the chat, dream state, then one memory commit that deletes L1 and B1 and takes S4's item from B2.
  - L2 is byte-identical. L1's tombstone has `userDeleted` and B1's `dropped`. Neither is a rejection.
  - The resumed run sends no text of CH1 and pays for no answer about CH2 again.
- Search at the end, FIND of S1 to S8 and of every model text that rests on CH1:
  - Must be gone from: `chats\CH1`'s conversation and log, `candidates\` with the one exception below, every trace of every run, `result.json`, temp and `.torn` files, notes, `bench/`, L1 in `nodes/`, `w1` in `pending\`, every START after the delete.
  - Stay in, and nowhere else: L2's snippet of S2 in `live`; `w2` in `pending\` (unticked); S7 in TK2's START, and L1's text in TK2's tool result (Q30); the rejected candidate's one-line claim; T1's title and summary in its tombstone; the titles of L1 and B1 in theirs (Q21); `history`, B1 and B2 included; `chats\CH1\tasks.jsonl`, until day 30.
  - S7 in TK2's START is checked once a task is shown the waiting items (D9 PR2); until then it is in no START.
  - Each of these is named by T-D10a-38's preview, Q30's as `otherChats`.
- Runs: [I], heavy for the full table, six rows in CI, PR2.

**T-D10a-42 Ticks**
- Verifies: CD1, CD2, SM3, MN2
- Rows: (a) nothing ticked: L1 and L2 are byte-identical; (b) a ticked memory that the user pinned, edited or wrote partly themselves: deleted, it was ticked; (c) edited in B after the preview: deleted as it is now; (d) already deleted in B: skipped, no error; (e) L1 has a child that only it leads to: the child stays, under the parent svapna suggests (M4 `keepUnder`, Q25); (f) 60 ticked: one commit; (g) a sent id that doesn't rest on CH1, or is no memory: the whole call is refused with a plain -32602, and the chat is still there; (h) a memory that became live from CH1 between the preview and the delete: stays, it was never offered; (i) memory `held`: the chat and the dream state go now. The ticked ones wait and go once the user has answered (Q20); until then no new task's memory slot, list or `memory_open` gives them.
- Expect also: no memory outside the ticks and CD1's benched ones is ever removed. A ticked memory isn't rejected: it can be learned again from other chats.
- Runs: [I], PR2.

**T-D10a-43 Dream state is busy, damaged or newer**
- Verifies: CD4, MN3, D10a-G3, D10a-A6
- Rows, at the moment of `chat.delete` for CH1: (a) a run in doubt, memory unavailable; (b) `candidates\<PA>.json` damaged; (c) a file with `"v":2`; (d) `dreams\runs` is a junction (D1 F5); (e) a trace file locked for longer than the retry time.
- Steps: the dialog is read before the cause sets in, so it could offer L1 and `w1`. Then delete, with both ticked. A second home opens the dialog after it, and the delete carries no ticks. Then CH2 is deleted too. A restart each day for 45 days, a night each evening, `/dream now`. Then the cause is removed, and only one thing happens: a daemon start; or a due run; or a `recover()` that settles the run.
- Expect:
  - The delete answers without waiting, and both chats' conversations are gone at once. `w1` and L1 are hidden from the next task on. In the second home no live memory is ever deleted, but CD1's benched ones go in the end (Q24).
  - While the purge waits no run starts, scheduled or by hand, and SC has no request. `/dream now` answers `purgeWaiting` in every row, b and c too: D6 N3 gives the first refusal of its list that fits, and `purgeWaiting` stands before `memoryUnavailable` and `dreamStateUnavailable`. `dream.status` says why. An open run that is older than 7 days by then is dropped and not resumed (D6 S5); its traces are cleaned all the same. Tasks, chats and memory work.
  - Nothing is written over the damaged, newer or linked file.
  - On day 30 the job removes CH1's task records and leaves `deleted.json` with its `purge` (Q20). Once all is done, `purge` is gone from it, and the job takes the file.
  - Each of the three triggers alone finishes both purges, ticks included, before the run's first step. A trigger that fails half-way leaves the purge waiting, and the next one finishes it.
  - Then FIND as in T-D10a-41, and the night's run starts.
  - The other way out for b and c, a fresh start, is T-D10a-65's.
- Runs: [I], heavy for the 45 days, PR2.

**T-D10a-44 A chat is deleted while a dream reads it**
- Verifies: CD5, CD3, SM4, D10a-A6
- Setup: NIGHT(4) reads CH1 and CH2. SC holds each call at a gate. Every answer has a marker. B1, typed in CH1 only, is due tonight.
- Rows, CH1 is deleted: (a) before its part is sent; (b) while its part is in flight; (c) after its observations are stored; (d) while the grouping call that lists them is in flight; (e) while a debate on a claim from CH1 and CH2 is in flight; (f) after the last answer; (g) at the gate after `result.json`; (h) between the memory commit and `applied`; (i) the same, and the apply fails, so the run is in doubt; (j) after `applied`; (k) while an answer about CH2 is half written to the trace.
- Expect:
  - No request made after the delete holds a word of CH1.
  - An answer that arrives after it and rests on CH1 is never written to disk, not even for a moment (Q23). Its cost counts. In k the cleaning waits for that line, and afterwards the trace holds it whole: the run and the cleaning never write a trace at once.
  - (e) the claim goes on with CH2's source alone and is short of one: no further debate call. Its grouping line held CH1 too and is gone (CD3), so at most one grouping call may follow, without a word of CH1.
  - a to f: the commit has no source, watermark, bench file or promotion from CH1. g to i: the chat goes at once, the cleaning follows the commit, in i after the `recover()`. A memory benched in that very commit from CH1 only is deleted; one promoted in it stays, since it was never offered.
  - FIND finds CH1's words only in the places of T-D10a-41. What CH2 gave is all there.
- Runs: [I], PR2.

**T-D10a-45 A story: reject, delete the chat, then undo the night**
- Verifies: CD1, CD6, UD2, UD3, RJ3, MN2
- The story:
  1. FADE rests on a sentence of CH1 (words F1) and has been fading for 30 days. NIGHT(3) deletes it, promotes NEW from CH1 and CH2, and benches WAIT from CH1 only.
  2. 26 Dec, 08:00. The user rejects a candidate from CH1 (claim R1).
  3. 08:05. They delete CH1. NEW is offered and not ticked.
  4. 08:10. "Undo last night". 5. NIGHT(4) runs.
- Rows: no cut; a cut at `P.trace1`, at `P.done`, at the undo's `W4.12` and at `F.led`; steps 3 and 4 the other way round; FADE with a second typed source from CH2.
- Expect: WAIT went with the chat: the undo doesn't bring it back, lists it as `gone`, its tombstone keeps the reason `dropped`, and it doesn't count as rejected. NEW goes and counts as rejected. FADE comes back only when a source is left without CH1, and then without CH1's snippet; otherwise it stays deleted, `evidenceGone` (Q19). With the undo first, FADE is live again when the chat's dialog opens, and is offered for a tick. NIGHT(4) learns nothing of it again.
- Search at the end, FIND(WORDS(CH1), F1): gone from `nodes/`, `bench/`, `candidates\` but for R1's claim, `pending\` and all traces. Stay in: R1's claim, the tombstones' titles and NEW's summary, `history`, CH1's task records until day 30.
- Runs: [I], PR2.

**T-D10a-50 The first moments after a start**
- Verifies: SM4, SM5, CD2, CD4, CO4
- Setup: the pipe serves before D1's `recover()` has answered (D6 ST1). Memory's start is held at a gate. Rows: (a) nothing is open; (b) a run in doubt whose commit was made; (c) an undo cut at `W4.12`; (d) a chat delete cut at `D.choice`; (e) memory ends `unavailable`.
- Steps, while it is held: `dream.notes`, `dream.settings`, `setSettings { enabled: false }`, `dream.reject`, `dream.undo`, `chat.delete` for CH2, and a new task. Then open the gate.
- Expect:
  - `dream.settings`, `setSettings` and consent answer at once. `dream.notes` waits for memory as M4's own reads do and gives the state on disk: with titles as soon as memory is ready, and without them, and without an error, when it isn't within M4's 10 seconds or can't be used (NO4). A reject of a memory, an accept and an undo answer M4's `notReady` while memory starts, at once, and never write before `recover()`.
  - A candidate's reject and `dream.dropRejection` need no memory that can be used. They wait until `recover()` is through and answer then, also when memory ended `unavailable` or `held`, and never with `notReady`. `dream.noteSeen`, `dream.runs` and `dream.memory` may wait there too.
  - CH2 is gone at once, before the gate opens, and so is d's chat (D6 ST1, Q27). Only the cleaning and the ticked memories wait for the first answer. The choice is on disk, so it survives a cut here. In e that answer is `waiting`, and the rest waits as in T-D10a-43.
  - The new task shows no waiting item and no memory that a made commit or a recorded choice has taken away.
  - After the gate, in this order: `recover()`, what is left of c or d, then the calls of this start. Each happens once, and no dream starts in between.
- Runs: [I], PR2.

**T-D10a-51 A user memory made from two project ones**
- Verifies: RJ2, RJ4, UD2
- Setup: PA and PB each have a live preference "Use pnpm", PP1 and PP2, by the dream. D5 US3 made UM from the pair; it is live in the user scope, and PP1 and PP2 left their roots.
- Rows: (a) the user rejects UM; (b) UM was still on the bench; (c) the night that promoted UM is undone; (d) a, then the user rejects PP1 and PP2 from the answer.
- Expect: (a), (b) `madeFrom` names PP1 and PP2 with `id`, `scope` and `title`, and both stay live, unchanged and under their indexes. (c) the same for the memories; PP1 and PP2 are listed as `moved`. (d) each is a reject of its own, and nothing of the three reaches a new task. For another memory `madeFrom` is left out.
- Then ten nights, in one of which PP1 gets new evidence: the pair isn't asked again, and nothing is benched in the user scope (D5 US2, Q26). With three new typed sources after the rejection, one of them in each project, UM's claim can be debated (D5 SO6).
- Runs: [I], PR2.

**T-D10a-52 What only an undo or a restore may write**
- Verifies: UD4, RJ6, UD2
- Rows for the checker, each with one tombstoned id:

  | Row | Action | The file comes back | Result |
  |---|---|---|---|
  | a | `undo` | to `bench/` | passes |
  | b | `restore`, `edit`, `create` of the user | to `bench/` | M2 LK9's refusal |
  | c | `dream` | to `bench/`, to `nodes/` | refused |
  | d | `restore` | to `nodes/`, from a version that was in `bench/` | passes |
  | e | `undo` | to `nodes/`, `protected` as before | passes |

- Expect also: `memory.restorePreview` and `memory.restore` take a version from `bench/` for WAIT and give its text as it was. The undo sets no `protected`, though every other user action that writes a text does (M4 WR7). D7 reads an undo as an undo: a memory back on the bench stays there, and only a restore ends a bench (D7 US2).
- Runs: [U] + [I], PR2.

**T-D10a-46 Automatic retention takes only the chat**
- Verifies: CD7, D10a-A7
- Setup: the home of T-D10a-41 before its delete, no run in doubt.
- Steps: the retention job removes CH1, through its own path. Restart. Then the 30-day job. Then NIGHT(5), with a new source for C1 in CH2.
- Expect: the chat is gone. SNAP(D) and TREE are byte-identical, every snippet, trace and waiting item included. No choice is recorded, no purge waits, nobody is asked. A `dreams.broken-<time>\` folder that lies there stays too. C1 is debated with CH1's stored snippet and its origin. **Control:** the user deletes CH2 in the same home, and the cleaning runs for CH2 only.
- Runs: [I], PR2.

**T-D10a-65 A fresh start, the old folder and a chat that must go**
- Verifies: CD2, CD3, CD4, MN3, D10a-S3, D10a-A11
- The story:
  1. The home of T-D10a-41 before its delete, with CH1's words in candidates, traces and waiting items. The dialog for CH1 has been read, and L1 is ticked. Then the test damages `candidates\<PA>.json`.
  2. The user deletes CH1. The chat goes, L1 is hidden, and the cleaning waits. No dream starts.
  3. `dream.startFresh { seen: "damaged" }`.
- Expect: the cleaning isn't dropped. Right after step 3, without a restart, the old folder is deleted whole, L1 goes in one user commit, `purge` is gone from `deleted.json`, and the next night's run can start. FIND of CH1's words finds them only in T-D10a-41's "stay" places outside dream state.
- Rows for the folder, from a home where nothing waits at the fresh start:

  | Row | Step | `dreams.broken-<time>\` |
  |---|---|---|
  | a | nothing is deleted | stays, byte-identical, and no method reads it |
  | b | a chat with nothing behind it is deleted | gone whole, before the cleaning counts as done |
  | c | two fresh starts, then CH1 is deleted | both are gone |
  | d | a junction to a folder outside lies in it, then b | gone; the folder outside is untouched |
  | e | a file in it is locked for longer than the retry time, then b | the chat goes, the cleaning waits, no run starts; it is finished once the lock is gone |
  | f | b, with a cut at `P.old-half` and at `P.old` | gone after the restart; the end is the same as without a cut |
  | g | retention removes CH1 | stays (CD7) |
  | h | nothing is deleted for 30 days | gone by itself, by D1 SF6 |

- Runs: [I], PR2.

**T-D10a-66 The dialog after a fresh start finds memories by their hashes**
- Verifies: CD1, CD2, D10a-A11
- Setup: these are live before the ledger is damaged and the user starts fresh, so no source of theirs is in the new ledger. Then one night runs, with fixed decisions that add only the new sources of rows h and i. The dialog for CH1:

  | Row | The memory's own evidence | Listed |
  |---|---|---|
  | a | typed in CH1 | yes |
  | b | typed in CH1, typed in CH2 | yes |
  | c | a harness fact of a task of CH1 | yes |
  | d | a reply in CH1, typed in CH2 | yes |
  | e | typed in CH2, the same words that CH1 has too | no: a hash is of the place, not of the words (D3 FM3) |
  | f | a line of the preferences box only | no |
  | g | none; the user wrote it | no |
  | h | typed in CH1, and a new source of CH1 in the new ledger | yes, once |
  | i | typed in CH2, and a source of CH1 only in the new ledger | yes |
  | j | five newer ones of CH2; the one of CH1 was pushed out of the file (D3 OPS2) | no: only the old ledger knew it (Q43) |

- Expect: nothing is ticked. The preview reads `goes` from the new state only. a ticked and CH1 deleted: a goes with `userDeleted`, and b, c, d, h and i are byte-identical. **Control:** without the fresh start the same rows are listed, and j too. One line of CH1's `tasks.jsonl` or `messages.jsonl` that can't be read, before the fresh start: everything the other lines say is still found, and a lost message loses nothing.
- Runs: [I], PR2.

## Secrets, random days and interfaces

**T-D10a-47 A value that became a secret later**
- Verifies: SK1, NO2
- Setup: `TESTONLY-0123456789-abc` stands in the body of live L1, the snippet of live L2, the title of benched WAIT and the body of OWN. It becomes `GITHUB_TOKEN` in the daemon's environment. A night runs.
- Expect: `needsYou` has `secret` for L1, L2 and WAIT, with the id only, and none for OWN. No title is shown for WAIT (Q5): it is null. The value is in no note, answer, event or diagnostics line. TREE and the scores are unchanged by it. WAIT isn't promoted while it holds the value (M2). It is checked again each night, with no model call, also with the budget used up. The user edits it out of L1: the line is gone. When the secret list can't be built, the note has no `secret` line, and the night writes nothing to memory (D3 WR9).
- Runs: [I], PR1.

**T-D10a-48 Random days**
- Verifies: SM5, UD1, UD3, CD2, CD4, RJ4, MN2, MN3
- [P] 60 cases (**heavy**): the first 4 seeds on every pull request, the other 56 in the daily run, 1,000 on demand. Each is 40 random acts: a night with random decisions, a reject, an accept, a preview with an undo, an edit, a pin, a move, a restore, a chat deleted with random ticks, a retention, a file fault on or off, an outside change with its answer, a day passing, and a cut at a random point with a restart. A model in the test holds what the user did.
- Expect, with the faults off at the end and one more start:
  - memory, candidates, waiting items and the ledger equal the model;
  - no memory was removed with a chat that wasn't ticked or CD1's;
  - nothing rejected or undone is live, benched or in a new task's prompt, unless the user restored it or D5 SO6 held;
  - no purge waits, and FIND finds each deleted chat's words only in CD6's places, or in a memory that a delete dropped from the bench and the user restored afterwards: the restore takes the text and evidence from memory's history. Only a restore may do that; an undo filters them by hash (70);
  - every commit by a user act is one the model expects, and none was made twice.
- Runs: [P] + [I], PR2.

**T-D10a-49 The protocol, the doors and the logs**
- Verifies: I, SM1, SM3
- [S] `PROTOCOL_VERSION` is the base's value plus one: both halves are one pull request. The generated types hold every method of SM1's table and every refusal name of "Shapes used", and no `dream.consentClosed`. The relay's allow-list has them. `dream.changed` is in the types as a push. The PR lists the events `noteSeen`, `accepted`, `undone` and `stopped`, the action word `undo`, the trailers `Svapna-Undo-Run` and `Svapna-Chat-Deleted`, and M2 LK9's exception.
- [S] No code of D10a calls M1's `write` but through M4's writer, nor `write_run` at all. Every change of the files below `dreams\` goes through D1.
- [I] One run through every method and every refusal: each diagnostics line has ids and counts only. No title, claim, snippet, path or provider answer.
- Runs: [S] + [I], PR1 and PR2.

## Paths the second review added

**T-D10a-68 A cut in the middle of rejecting a candidate**
- Verifies: RJ3, RJ5, SM5, D10a-R1
- Setup: candidate X is `open`, from the waiting item `w0000005`. A reject of it makes no memory commit, so nothing in memory tells a restart what was decided.
- Rows: `dream.reject` of X with (a) a cut at `F.cand1`, with X's file written and nothing else; (b) at `F.led-half` and at `F.led` of what follows; (c) at `F.pend1`; (d) no cut, but `pending\<PA>.json` is locked for longer than the retry time; (e) the write of `candidates\<PA>.json` fails.
- Expect:
  - X's own file decides. (e) nothing happened: X is `open`, the item is on the list and the ledger has no `pendingLeft`.
  - (a) to (d) X is `rejectedByUser`. No task that opens afterwards has `w0000005` in its SLOT: not in the moment before the repair has run, and not while the lock of d holds.
  - The start's repair, or the same reject sent again, removes the item and writes one `pendingLeft` `userRejected`. More restarts change no byte.
  - At no point does the ledger say that the item left while X is still `open`. The next night neither debates nor benches X.
- Runs: [U], PR2.

**T-D10a-69 What was said once isn't news again two nights later**
- Verifies: NO3, NO6, D10a-G2
- Rows, three or four nights in a row:

  | Row | NIGHT(1) | NIGHT(2) | NIGHT(3) |
  |---|---|---|---|
  | a | benches HOLD | promotes NEW; its note has `learned` and nothing of HOLD | nothing new: no note |
  | b | benches WAIT, `left` 3 | promotes NEW | only `left` went down: no note |
  | c | TESTS is `notWorking` | says `budget` | nothing new: no note |
  | d | `rootFull` for WAIT | promotes NEW, and the root has room again | the root is full again for WAIT: `rootFull` again, since it became true again |
  | e | benches HOLD | promotes NEW | HOLD's last week begins (D5 BE7): `accept`; the night after, nothing new: no note |
  | f | says `budget` | promotes NEW | `budget` again: the line, since "not done" is compared with the last note only (T-D10a-02 f) |

- Expect: `dream.notes` keeps HOLD, TESTS and WAIT in its list `needsYou` all the while (NO6).
- Runs: [U], PR1.

**T-D10a-70 An undo finds a deleted chat's words by their hashes**
- Verifies: UD4, CD3
- Setup: a night deleted FADE. Then CH1 is deleted and its cleaning is finished, so `purge` is gone from `deleted.json`.

  | Row | FADE's evidence | Also | FADE at the undo |
  |---|---|---|---|
  | a | typed in CH1, the first span | a fresh start before that night, so the ledger has no `source` line | stays deleted, `evidenceGone` |
  | b | typed in CH1 and in CH2 | the same | back without CH1's snippet |
  | c | a harness fact of a task of CH1, one of CH2 | the same | back with CH2's only |
  | d | typed in CH1, the third span of its message, and in CH2 | no fresh start | back without CH1's snippet |
  | e | d | `deleted.json` went after its 30 days, with FC inside the undo's 7 days | the same, by the ledger's `source` line |
  | f | typed in CH2, the same words that CH1 has too | a fresh start | back whole: a hash is of the place (D3 FM3) |
  | g | typed in CH1 and in CH2; CH1's log can't be read, and it was never deleted | | the undo is refused, and nothing is written: only a definite "no such chat" counts as deleted |

- The same as a and b for B1, which D1 SF5 took from `bench/` in the first night after a fresh start: it never comes back with CH1's snippet.
- Expect also: the preview says the same. FIND finds CH1's snippet neither in `nodes/` nor in `bench/` after the undo. `messages`, `spans` and `tasks` are in `deleted.json` after the cleaning, also for a chat that never had a task.
- Runs: [U], PR2.

**T-D10a-71 After a fresh start, no memory goes with a chat unasked**
- Verifies: CD1, MN2, D10a-A11
- Setup: `bench/` holds PTR (was live, then hidden as stale), KEPT (`unchecked`: never live, edited by the user), OUT (`unchecked`, from outside) and B1 (on probation), each with typed evidence of CH1 only, and B2 with a typed item of CH2 as well. The user starts dreams fresh, so the ledger has no bench line for any of them.
- Steps: CH1 is deleted with nothing ticked, once after the fresh start and once before it, so that the cleaning follows the fresh start.
- Expect: PTR and KEPT are byte-identical in `bench/`. B1 is deleted with the reason `dropped`, B2 keeps CH2's item. OUT goes like B1, since after a fresh start any file from before it that was never live counts as one that was only being checked (D1 SF5). A memory that was live once, is `protected`, or was changed by the user is never taken for one. **Control:** without the fresh start the same happens, but for OUT, which stays byte-identical.
- Runs: [U], PR2.

**T-D10a-72 A damaged trace of a night that is over**
- Verifies: CD3, CD4, MN3
- Setup: NIGHT(-6) is applied, and one line of its `observations.jsonl` can't be read. It holds words of CH1. Dream state is `ready` (D1 X7), so a fresh start isn't offered. Rows, how the line is damaged: (a) no JSON; (b) JSON without `chats`; (c) half a line at the end; (d) bytes that aren't UTF-8; (e) a line of a newer version.
- Steps: CH1 is deleted, with L1 ticked.
- Expect: in a to d the cleaning ends in one go: the line is gone with those of CH1, every other line is byte-identical and in order, L1 is gone, and no purge waits. The next night starts. FIND finds CH1's words only in T-D10a-41's places. In e nothing is written over the newer file (D1 F3) and the purge waits, as in T-D10a-43 c. The same damage in a trace of an **open** run follows D1 X7: the purge waits, and nothing is guessed.
- When the damaged trace counts for tonight's budget, that budget counts as used up, and it is never negative or unlimited.
- Runs: [U], PR2.

**T-D10a-73 The children that go are the ones the user was shown**
- Verifies: RJ2, SM2, MN2
- Setup: NEW opens C2, which only NEW leads to. A reads NEW and gets `wouldOrphan { count: 1 }`. Then, before A sends `orphans: { kind: "delete", count: 1 }` with the same `base`:

  | Row | In B | Answer |
  |---|---|---|
  | a | nothing | NEW and C2 go |
  | b | C2 moves under TESTS, and the user's own memory moves under NEW as its only child | `staleBase`; nothing is written |
  | c | C2 is deleted, and the user makes a new memory under NEW | the same |
  | d | C2's text is edited | the same children: both go |
  | e | b, with `orphans: { kind: "keep", under }` instead | works: nothing goes but NEW |

- Expect also: after b, a new read and a new `wouldOrphan` name the count as it is now. No memory by the user is ever deleted through a count that was right for another one.
- Runs: [I], PR2.

**T-D10a-74 Something other than memory changed between the preview and the undo**
- Verifies: UD4, UD5
- Setup: a night deleted FADE, which rests on typed sentences of CH1 and CH2 and has a code reference. The preview has FADE under `back`. Then, without any new commit in memory:

  | Row | Between | `dream.undo` with the preview's `base` |
  |---|---|---|
  | a | nothing | works |
  | b | CH1 and CH2 are deleted, nothing ticked, nothing on probation | `staleBase`; the new preview has FADE under `stays`, `evidenceGone` |
  | c | the commit of its code reference goes from the repo | `staleBase`; then `codeRefGone` |
  | d | a value in it becomes a secret | `staleBase`; then `secret` |
  | e | a chat with nothing behind it is deleted | works: the lists are the same |

- Expect: `staleBase` writes nothing. After the new preview the undo works, and does exactly what that preview said.
- Runs: [I], PR2.

**T-D10a-75 A chat's cleaning moved the memory, not the user**
- Verifies: UD3, UD2, CD2
- Rows, NIGHT(3) promoted NEW, then a chat is deleted with L1 ticked, then `undo(NIGHT(3))`: (a) NEW hung under L1 only, so the cleaning moved it to another parent (`keepUnder`); (b) NEW opened L1; (c) a, and the user then moved NEW themselves; (d) a, and the user then pinned NEW; (e) the user deletes L1 with M4's own delete, with `keep` for its child NEW, and no chat is deleted.
- Expect: (a), (b) NEW goes and counts as rejected: a chat's cleaning is no act on NEW. (c), (d), (e) NEW stays, `touched`. The cleaning's commit is told apart by its trailer, never by its message or by which memories it holds.
- Runs: [U], PR2.

**T-D10a-76 A memory brought back while its purge still waits**
- Verifies: CD2, CD4, RJ6, MN2
- Setup: CH1 is deleted with L1 ticked. The user commit is made, and then `deleted.json` is locked, so `purge` stays in it.
- Rows: (a) the user restores L1, and the lock goes: a night, a start; (b) the same with a cut at `P.done` in place of the lock; (c) no restore; (d) the user restores L1, and then deletes another chat that L1 rests on too, with L1 ticked.
- Expect: (a), (b) the cleaning ends, `purge` is gone, and L1 stays live. No second commit is made for CH1. L1 isn't hidden from the next task. (c) the same without L1. (d) L1 goes: that is a new choice.
- Runs: [I], PR2.

**T-D10a-77 A waiting item that wasn't ticked stays, though its memory went**
- Verifies: CD3, CD6, SM5
- Setup: `/remember` in CH1 made the waiting item `w2`, and NIGHT(3) benched B1 from it, with evidence of CH1 only. CH1 is deleted with nothing ticked.
- Expect: B1 goes with the reason `dropped`. `w2` stays with its words, in the file and in the next task's SLOT, also after the repair of SM5 has run, after a restart and after the next night has begun. Its `candidate` field is empty, so that night looks at it again. The ledger has no `pendingLeft` for it. The same with a live L1 ticked that came from `w2`: `w2` stays. **Controls:** B1 rejected or undone takes `w2` along (RJ5).
- Runs: [U], PR2.

**T-D10a-78 A claim that came up again is rejected again while it is debated**
- Verifies: RJ3, RJ4, SM4
- Setup: X is `rejectedBefore` with 3 new typed sources. NIGHT(4) debates it and accepts it, which gives it a new id Y (T-D10a-25).
- Rows, `dream.reject` of X: (a) with the debate in flight; (b) after the last answer; (c) for comparison, no reject; (d) a and b for an `open` candidate that is merged into another.
- Expect: (a), (b) no file, bench line, record or note entry of Y exists, and X is `rejectedByUser` with today's day and no sources. The rest of the night is there. (c) Y is on the bench. (d) nothing of the rejected one is benched: the other one isn't benched that night, and its record is `open`, with tonight's source and without the rejected one's, any text or verdict. It says what the user rejected, so it needs D5 SO6 from then on: one new source, then two, bench nothing, and the third does, still without those words.
- Runs: [U], PR2.

**T-D10a-79 Two windows change settings at once**
- Verifies: CO1, CO3, CO4, CO5
- Rows, dreams are on with a yes for `gemini`:
  - (a) A sends `setSettings { enabled: false }` and B at the same moment `{ keepAwake: true }`, 50 times from the same start; (b) A `{ enabled: false }` and B another main model; (c) A `dream.consent` with a no and B `{ nightlyTokens }`. Each ends with a restart.
  - (d) dreams are switched off, then the main model changes to `other-1`, then the strong judge's.
- Expect: (a) to (c) both changes are in the file and hold in the daemon, whatever the order. Dreams are off before the restart and after it, and no request is made. (d) `ask` stays false: dreams are off, so nobody is asked about a provider. A later yes from the Dreams page names both.
- Runs: [I], PR1.

**T-D10a-80 A stop and `/dream now`**
- Verifies: SM1
- Rows: (a) `/dream now` works, and `dream.stop` comes while a call is in flight; (b) `dream.stop` with a run due and none open, then `/dream now` to its end; (c) the night's own run is stopped, then `/dream now` to its end; (d) b, then a second stop while `/dream now` works; (e) the night's own run ended by itself, then `dream.stop`.
- Expect: (a), (d) no further request; the run ends `applied` with `stopped: true`. (b) `/dream now` runs to its end, model calls included, and has no `stopped`. (c) the first has `stopped: true` and the second has none. (e) nothing changes: the run that was over has no `stopped`. After each, no run starts by itself before 22:00, and a stop never needs the night to be known by a run.
- Runs: [I], PR1.

**T-D10a-81 What no dream may check shows up right after a fresh start**
- Verifies: NO2, NO6, SK1, D10a-A11
- Setup: `bench/` holds KEPT, never live and edited by the user. `dream.notes` has been read, and KEPT isn't in `needsYou`, since the ledger knew it. The files are damaged, and `dream.startFresh` is called.
- Expect: the very next `dream.notes` has `unchecked` for KEPT, without a restart and without a memory commit, and without `later`: no note names it (Q38). The same with `secret`: the list of secrets can't be built at one read, and at the next it can; the entry is there then. A value in the title of a benched memory is found like one in `nodes/`.
- Runs: [I], PR1.

**T-D10a-82 The clock was set back between two nights**
- Verifies: UD1, D10a-G1
- Setup: NIGHT(3) promoted NEW. Then the clock is set back by two days, and another run promotes Y, so its id and its time are older than NIGHT(3)'s.
- Expect: `undoPreview` is about the run of Y. `undo` of NIGHT(3) is `notNewest`, and of Y's run it works. Then `undo` of NIGHT(3) is still `notNewest`. The newest is the last one in the ledger, not the one with the highest id or time.
- Runs: [U], PR2.

**T-D10a-83 A delete that fails takes its choice back**
- Verifies: CD2, MN2
- Setup: CH1 is deleted with L1 and `w1` ticked, and another program holds files of the chat, so the user is told that the chat stays. Rows: (a) every file is held from the moment the delete begins; (b) one is held, and the conversation is gone already; then the same delete fails a second time and removes nothing; (c) as b, and `deleted.json` can't be read when the second one fails; (d) as a, for an unused chat that is deleted with `ifUnused`, so without a choice.
- Expect in a and b, at once and after a start: L1 is live, `w1` is on the list, the next task is shown both, no commit was made, and `/dream now` answers `started`.
  - (a) The chat's files are byte-identical, there is no `deleted.json`, the dialog lists L1 again, and dreams read the chat.
  - (b), (c) `deleted.json` stays, without the choice; in b with what the chat held at first. The chat is still listed. A new delete finishes it with the new choice alone: with nothing ticked L1 stays, and with another memory ticked only that one goes.
  - (d) `chat.delete` answers `deleted: false`. There is no `deleted.json`, `chat.deletePreview` answers for the chat, and dreams read it, also after a start.
- The private copy that stays is UI-2's U2-96.
- Runs: [I] + the store's own tests, PR2.

**T-D10a-84 A delete that was cut off keeps its choice until a start finishes it**
- Verifies: CD2, CD4
- Setup: `deleted.json` with the choice L1 and `w1` beside a whole chat, as a crash right after `D.choice` leaves it. At the next start a program holds (a) one file of the chat, (b) all of them.
- Expect: after that start, and after a second one like it, the choice is unchanged and L1 is live. At the first start with nothing held the chat goes, then L1 with `userDeleted`, and `w1`.
- Runs: [I] + the store's own tests, PR2.

**T-D10a-85 What is left of a chat that never held anything**
- Verifies: CD2, CD3, CD4, D10a-S3
- Rows, each deleted the normal way:

  | Row | The chat | Left |
  |---|---|---|
  | a | no message, no task, nothing ticked | no folder; no cleaning waits, `/dream now` answers `started` right away |
  | b | the same, and a memory is ticked | `deleted.json` with the choice |
  | c | one message | `deleted.json`, and its cleaning |
  | d | one task record | `deleted.json` and `tasks.jsonl`, and its cleaning |
  | e | `messages.jsonl` can't be opened | `deleted.json`, and its cleaning |
  | f | a cut-off delete left it, and its record doesn't say how much it held | the same |
  | g | every line of `messages.jsonl` is damaged | the same |
  | h | `messages.jsonl` is missing, and `meta.json` has a `lastSeq` above 0 | the same |
  | i | as a, while a `dreams.broken-<time>\` folder is there | the same; the folder goes with it (T-D10a-65 b) |

- Runs: [I] for a + the store's own tests, PR2.

## What a review of lost memories added (issue 347)

Written on 29 Dec 2026 from the spec as Paril's answers of that day changed it.

**T-D10a-86 A yes that comes while the dream is already dropping the memory**
- Verifies: SM4, AC1, AC2, D10a-A3, D5 BE3, D5 BE7, D9 SL8 (issue 347, fault 1).
- Setup: HOLD went on the bench on NIGHT(3) and nobody answered. It came from the waiting item `w0000005`, so the record names it. NIGHT(34), 25 Jan, is the night that drops it. The run has read its state, so it plans the drop.
- Rows, the act between that read and the run's memory commit:

  | Row | The act | HOLD |
  |---|---|---|
  | a | `dream.accept` | on the bench, byte-identical, no tombstone; live by the next night, once |
  | b | none | deleted, reason `dropped`; the note has it under `gone` as `expired`, and `w0000005` leaves |
  | c | `dream.accept` on another held memory whose last day it isn't | HOLD as b, the other one as T-D10a-18 |
  | d | a, and the user pins OWN in between, so memory isn't where the run began | as a |
  | e | a, and HOLD's day has come but D5 BE3 doesn't hold: a live memory has its title | on the bench as `titleTaken`; live once the title is free, without a second tap |
  | f | a, and the user has contradicted HOLD: nobody asks about that while it is held (BE4) | as a that night; the next night BE4 asks, says `drop`, and it is deleted, noted as `contradicted` |
  | f2 | a, and the night drops HOLD for the user's words, not for want of the yes | deleted, reason `dropped`; the note says `contradicted` |
  | g | the yes comes after the commit | `notWaiting`; HOLD is gone as in b |
  | h | the yes came on NIGHT(4), and it has waited 30 days for a taken title since | deleted, reason `dropped`: a yes is no shield against BE7 |

- Expect for a, d and e: `dream.accept` answers `{}`, and there is one `accepted` line. The record is there with `held` false. The note of that night doesn't name HOLD under `gone`, in no words, and `dream.run` doesn't list it as `dropped`. `w0000005` is still on the list, with no `pendingLeft` for it, and the agent sees it in the next task until HOLD is live. Everything else of that night is there, in one commit.
- Runs: [U]; all but f2 and what the note says through the real steps of a night.

**T-D10a-87 A yes for a memory whose drop has waited since an earlier night**
- Verifies: SM4, AC1, D3 WR12 (issue 347, fault 1).
- Setup: NIGHT(34) decided to drop HOLD for want of the yes, and couldn't write it (D3 WR5: more than 50 memories; D3 WR7: the checker refused it). HOLD is in `bench/`, and the drop waits in its record.
- Rows, before NIGHT(35):

  | Row | The act | After NIGHT(35), with nothing in the way any more |
  |---|---|---|
  | a | `dream.accept` by day | HOLD isn't deleted; the record holds no waiting decision any more |
  | b | `dream.accept` while NIGHT(35) works, before its commit | the same |
  | c | none | deleted, reason `dropped` |
  | d | a, and the drop that waits is one for the user's words against HOLD (BE4 said `drop`) | deleted, reason `dropped` |
  | e | a, and a restart between the yes and the night | as a |

- Expect also for a, b and e: HOLD goes live by NIGHT(36) and isn't dropped on a later night. No model call is made to drop or keep it.
- Runs: [U].

**T-D10a-88 A waiting decision from before the change**
- Verifies: SM4, D3 WR12.
- Rows, the drop in the record: (a) as an older svapna stored it, without the word that says why it was dropped; (b) as stored now, for want of the yes; (c) as stored now, for the user's words.
- Expect: all three read back, and none counts as one that can't be read (T-D3-81). Without a yes all three are carried out. (b) and (c) come back from a restart as they were stored. Only (b) has the new field: the bytes of (c), and of any other decision, are those of before.
- Runs: [U].

**T-D10a-89 The undo of a night that dropped a benched memory**
- Verifies: UD2, UD4, SM5, D5 BE1, BE2, BE3, D9 (issue 347, fault 2).
- Setup: the chats WAIT rests on are in the store (UD4: the words of a deleted chat don't come back, T-D10a-33 h and i). A real night drops WAIT: BE4 said `drop`, so the memory's file and its record go in that commit. Then `undoPreview` and `undo`. WAIT isn't `held` and has no yes in the ledger.
- Expect after the undo: WAIT is in `bench/`, byte-identical, and in no task. The ledger has its bench line of the undo, from that day on. It has a record again under its own id: state `benched`, its title, texts, kind and scope as in the file, `held`, and no sources. The record passes D5 CA1's reader after a restart.
- Then:

  | Row | Next | WAIT |
  |---|---|---|
  | a | a night | on the bench; `dream.notes` has it in `needsYou` as `accept`, and `dream.items` with `held: true` |
  | b | `dream.accept` at once, then a night a day | not live before 3 active days are over, live right after them |
  | c | 5 active days, then `dream.accept` | live by the next night |
  | d | nobody answers | asked for in its last week, and dropped as `expired` after 30 days from the undo |
  | e | the user rejects it | gone as in T-D10a-22: `userRejected`, the record's text gone |
  | f | HOLD in WAIT's place, and the user had said yes before the drop, so the ledger has `accepted` | the record has `held` false; nobody is asked again; live after its 5 active days |
  | g | the second night after it, without an act | the record isn't made a second time, and no byte of it changes but by that night's own work |

- Expect also: the undo itself works as in T-D10a-33 row g. T-D10a-33 f, what was stale comes back as stale, without a record.
- Runs: [U].

**T-D10a-90 Which file on the bench gets a record, and what it says**
- Verifies: UD2, SM5, D1 SF5, SM6 (issue 347, fault 2).
- Rows, each a file with no record; then a start:

  | Row | The file | Record |
  |---|---|---|
  | a | a convention of PA, on probation by the ledger | yes, in PA's list |
  | b | a pointer of PA, with its code reference | yes, and what a promotion needs of the reference is there: it goes live after the yes and its days |
  | c | a memory of the user's scope, with sources of PA in the ledger | yes, in the user's list; live after the yes and its days |
  | d | a memory of the user's scope, and nothing says which project it came from | open: the spec is silent. No error, and the others get theirs |
  | e | hidden as stale | none |
  | f | a live one | none |
  | g | on the bench from before a fresh start (D1 SF5) | none: the next dream takes it as T-D3-65 says |
  | h | on probation, and its record is there | that record, byte-identical |
  | i | the ledger has it on probation, and the user or an outside change removed the file | none |
  | j | from outside or edited by the user, so `unchecked` | none, and it stays in `needsYou` as `unchecked` |

- Expect: rows e to j change no byte below `dreams\`. When the claims file of PA is missing beside the ledger, a comes back the same way, with every benched memory of PA.
- Runs: [U].

**T-D10a-91 A cut between the undo's commit and its record**
- Verifies: SM5, UD2 (issue 347, fault 2).
- Setup: as T-D10a-89, HOLD with a yes and WAIT without one, both dropped by the same real night.
- Rows: the undo is cut (a) after memory's commit, with nothing written to dream state; (b) after the ledger's lines, before the record; (c) with one of the two records written.
- Expect: after the next start both have their bench line and their record, as without the cut: WAIT `held`, HOLD not. Memory has one undo commit. A second start changes no byte below H. A task that opens before the start has finished sees neither.
- Runs: [U]; [I] with a real child process.

**T-D10a-92 One night with the clock ahead**
- Verifies: NO5, NO3, NO7, SM2 (issue 347, fault 9).
- Setup: NIGHT(0) and NIGHT(1), then a night whose clock is 10 days ahead, then the clock is right again: NIGHT(2), NIGHT(3), NIGHT(4). Each has a note.

  | Row | What the user marks | Unseen afterwards |
  |---|---|---|
  | a | the note of the wrong night, before NIGHT(2) | NIGHT(2), (3) and (4), each from its own run on |
  | b | as a, then NIGHT(3)'s | NIGHT(4) |
  | c | NIGHT(1)'s | the wrong night's, NIGHT(2), (3) and (4) |
  | d | nothing | all |

- Expect: `dream.notes` gives the notes in the order in which the nights ran, newest first: NIGHT(4), (3), (2), the wrong night, (1), (0). With `limit` 2 and `before` with the last run of each answer, every note comes once, none twice and none is missing, and `left` counts down to 0. The same after a restart. A need that was open in the note of NIGHT(2) isn't news in that of NIGHT(3): the last note is the one of the night before, not the wrong night's.
- Runs: [U].

---

**Automation of 86 to 91 (29 Dec).** In `crates/dream/tests/d5_night`, through the real steps of a night with scripted answers: `late_yes.rs` has 86 to 88, `taken_back.rs` 89 (a to d, f, g) and 90 (b, c). In `crates/dream/tests/d10a`: `lost.rs` has what the note says in 86 (a, b, f2) and 90 (a, e to j, and the lost claims file), `cuts.rs` has 91, and `undo.rs` checks the record in 33 (f, g). Not automated: 89 e, which is T-D10a-22 on a record; 90 d; and 91's real child process and task that opens too early, which T-D10a-36 and 41 do for every undo.

**Automation of 92 (29 Dec).** `crates/dream/tests/d10a/note.rs`, with one night whose clock is ten days ahead between nights 1 and 2.

## Coverage map (spec rule to cases)

| Rule | Cases |
| --- | --- |
| NO1 | 01, 03, 04 |
| NO2 | 01, 07, 47, 81 |
| NO3 | 02, 53, 69 |
| NO4 | 05, 16, 57 |
| NO5 | 06, 92 |
| NO6 | 07, 69, 81 |
| NO7 | 59, 60 |
| CO1 | 08, 09, 61, 79 |
| CO2 | 14, 61 |
| CO3 | 13, 61, 79 |
| CO4 | 09, 10, 11, 50, 61, 79 |
| CO5 | 10, 12, 79 |
| SM1 | 15, 49, 53, 54, 55, 57, 58, 62, 63, 80 |
| SM2 | 06, 16, 38, 53, 54, 56, 57, 58, 60, 62, 63, 73 |
| SM3 | 17, 21, 33, 42, 49, 63, 67 |
| SM4 | 17, 28, 35, 44, 50, 55, 78, 86, 87, 88 |
| SM5 | 21, 27, 36, 41, 48, 50, 64, 68, 77, 89, 90, 91 |
| SM6 | 67 |
| AC1 | 18, 19, 20, 56, 86, 87 |
| AC2 | 18, 86 |
| RJ1 | 21, 22, 23, 24, 56 |
| RJ2 | 21, 22, 51, 73 |
| RJ3 | 23, 45, 68, 78 |
| RJ4 | 25, 28, 36, 48, 51, 78 |
| RJ5 | 22, 23, 27, 36, 68 |
| RJ6 | 26, 52, 76 |
| UD1 | 29, 48, 82 |
| UD2 | 30, 33, 36, 37, 45, 51, 52, 75, 89, 90, 91 |
| UD3 | 32, 37, 45, 48, 75 |
| UD4 | 31, 33, 34, 36, 52, 70, 74 |
| UD5 | 30, 34, 74 |
| UD6 | 35, 36 |
| CD1 | 38, 39, 41, 42, 45, 66, 71 |
| CD2 | 41, 42, 48, 50, 65, 66, 75, 76, 83, 84, 85 |
| CD3 | 39, 40, 41, 44, 65, 70, 72, 77, 85 |
| CD4 | 43, 48, 50, 65, 72, 76, 84, 85 |
| CD5 | 44 |
| CD6 | 38, 41, 45, 77 |
| CD7 | 46 |
| SK1 | 47, 81 |
| I | 31, 49 |
| MN1 | 03 |
| MN2 | 41, 42, 45, 48, 71, 73, 76, 83 |
| MN3 | 43, 48, 65, 72 |
| D10a-A1 | 01, 02, 05, 06 |
| D10a-A2 | 08, 09, 10, 11, 12, 13, 61 |
| D10a-A3 | 18, 19, 20, 86, 87 |
| D10a-A4 | 21, 22, 23, 25, 26 |
| D10a-A5 | 29, 30, 32, 34, 36, 89, 91 |
| D10a-A6 | 39, 40, 41, 43, 44 |
| D10a-A7 | 46 |
| D10a-A8 | 15 |
| D10a-A9 | 03 |
| D10a-A10 | 59, 60 |
| D10a-A11 | 63, 64, 65, 66, 71, 81 |
| D10a-P1 | 14 |
| D10a-P2 | 08 |
| D10a-G1 | 29, 82 |
| D10a-G2 | 02, 69 |
| D10a-G3 | 40, 43 |
| D10a-R1 | 27, 36, 68 |
| D10a-R2 | 31 |
| D10a-R3 | 30 |
| D10a-R4 | 39, 41 |
| D10a-R5 | 10, 12 |
| D10a-S1 | 08, 09 |
| D10a-S2 | 59, 60 |
| D10a-S3 | 65, 85 |

## Answered

The planner settled these on 22 Dec 2026. The cases follow the answers.

- **Q1** The shapes, events and refusals of "Shapes used" are part of the spec, kept there only.
- **Q2** "Needs you" and "being checked" make a note only when new, or in the last week of D5 BE7 (NO3).
- **Q3** The night's note says each thing once; `dream.notes` lists it until it is done; a reworded file is under `gone` (NO2, NO6).
- **Q4** `dream.noteSeen` marks that night and every older one (NO5).
- **Q5** A title that holds a secret isn't sent; an item that left reads "a waiting note" (NO4).
- **Q6** Overtaken by Paril's answer to D10a-P2, 23 Dec: setup asks until it is answered, and there is no `dream.consentClosed` (CO1): 08.
- **Q7** The yes carries the providers shown, they are checked at each request, and `enabled = true` typed by hand counts as not answered (CO4, CO5).
- **Q8** No setting of its own: starting with Windows follows dreams (CO3, D6 L1).
- **Q9** `dream.reject` takes `orphans`; an index a dream made can't be rejected (RJ1, RJ2).
- **Q10** A rejected candidate keeps claim, kind and day, never expires, is listed in `dream.items` and is dropped with `dream.dropRejection` (RJ3, RJ6).
- **Q11** A rejected benched memory is restored live, and M4 reads versions in `bench/` (RJ6).
- **Q12** What a commit removed is hidden from new tasks at once, and the rest is also tried before a task opens (SM5).
- **Q13** A night that only moved or hid something doesn't block an undo; the commit's local day is day 0 (UD1).
- **Q14** `dream.undo` carries the preview's commit and answers `staleBase` (UD4).
- **Q15** "Changed" is a user commit or accepted outside change to the file or an `open` link to it; a chat's cleaning doesn't count (UD3).
- **Q16** Dead links are left out; it goes under its old parents, else its kind's index; what can't come back is listed with the reason (UD4).
- **Q17** What was deleted from the bench goes back there with its days started again; M2 LK9 allows it for `undo` (UD2, UD4).
- **Q18** An index the run made and left empty goes in the undo commit (UD2).
- **Q19** Evidence from a deleted chat isn't brought back; what then fails D3 CK2 stays deleted (UD4).
- **Q20** The choice stays in `deleted.json` until all is done, and the 30-day job leaves that file; ticked memories wait with it (CD4).
- **Q21** CD3 names the other places, every trace line carries `chats`, and A6 excepts what CD6 names; the trial's copy isn't cleaned (D6-P2).
- **Q22** A stale memory is listed like a live one; one on probation goes, as `dropped`, when it fails D3 CK2 (CD1).
- **Q23** An answer that held the chat's text isn't stored, and the cleaning and the run never write a trace at once (CD5).
- **Q24** With dream state unreadable the delete is offered, and the dialog says that the list is missing and no memory will be deleted (CD1).
- **Q25** The children of a ticked memory stay, under M4's `keepUnder` (CD2).
- **Q26** The answer names the two project memories, which stay; the pair isn't made again (RJ2, D5 US2).
- **Q27** The chat goes at once, also right after a start; only the cleaning and the ticked memories wait for `recover()`, hidden meanwhile (CD2, D6 ST1).
- **Q28** Accepted: for "came up again" the title comes from the tombstone (NO4): 01, 25.
- **Q29** As used: `faded` (UD2).
- **Q30** Accepted: CD6 names the tasks and chats that hold a ticked memory's text, as `otherChats`: 38, 41.
- **Q31** As used: a stop has its own mark, not `spend:end`, and `/dream now` starts again with what is left (SM1): 55.
- **Q32** As used: with a run due and none open, the night counts as finished, by a ledger line `stopped` (SM1, I): 55.
- **Q33** As used: the newest task that declared it used (SM1): 54.
- **Q34** As used: only the fields that D3 OPS4 compares count as a change (SM2): 56.
- **Q35** As used: it is pushed after the cleaning of a deleted chat too (SM2): 58.
- **Q36** As used, like Q37 to Q45 settled on 23 Dec 2026: `dreamStateUnavailable` has `why`, D1's reason, and for `guardFailed` the `path` (SM1): 17, 63.
- **Q37** The form of `dream.report` stands in "Shapes used". `compared` counts every dream with a full window, and a window counts once: full, else cut, else filling (D8 SH3): 62.
- **Q38** What needs the user and stands in no note has no `later` and counts in the sidebar (NO7): 07.
- **Q39** Whether there are old chats comes from the app's own list (D10b CS2): 14.
- **Q40** The card shows the stored tick, and either answer stores it (CO2): 61.
- **Q41** The timer for a note's 05:00 is set also while dreams are off or memory isn't `ok` (D6 S6): 60.
- **Q42** `from` counts from the run's commit, also when it was finished only after a restart (NO7): 59.
- **Q43** After a fresh start a memory isn't listed when its evidence from the chat was already pushed out of the file (CD1): 66.
- **Q44** A file on the bench that no dream may check is in "needs you" as `unchecked` (NO2): 01, 07.
- **Q45** `dream.changed` tells every window when the question appears or is answered (CO1): 08.

## Second review

A second reviewer read the plan, the spec and these cases on 26 Dec 2026, and Fable settled its findings the same day. What changed here:

- **8.1** 05 j shows the tombstone's title, as NO4 and Q28 say.
- **8.2** One pull request, so the protocol goes up by one: 49.
- **8.3** After a chat is deleted during a debate, one more grouping call without it is allowed, and no further debate call: 44 e. It waits for the owner's answer.
- **8.4** A candidate that was benched meanwhile is judged by its new text: 28.
- **8.5** `deleted.json` holds the chat's shape beside the choice, and the cleaning's commit its own trailer: "Shapes used". The trailer waits for the owner's answer.
- **8.6** A stop with a run due and none open marks no run: 55 b.
- An undo needs a preview of the same process: 34 g. A no that can't be stored is an error, and still holds: 09 e2. Temp files and a torn last line are cleaned too: 40.
- An unreadable trace line of a run that is over is left out at a cleaning: 72. It waits for the owner's answer.
- New cases: 68 to 82.
- After a fresh start a file on the bench from outside goes with its only chat, by D1 SF5's own rule; without one it stays: 71.
- What comes back finds its old index with all 20 links, which only the user can fill so far: it goes into the root: 33 b2.
- `note.json` also keeps `openNeeds`, so that a need which went away and came back is said again, also when it was the user who changed it between two nights: "Shapes used", 01, 69 d.
- A candidate rejected in the night it is merged into another takes its sources along: 78 d. The next start finishes a cut accept, and so does a second one: 20.
- A restore may bring back a deleted chat's evidence, and an undo may not: 48.
- One line of the chat's `tasks.jsonl` or `messages.jsonl` that can't be read loses no more than itself, also after a fresh start: 66.
- While memory starts, what writes to dream state alone waits for `recover()`, and only that: a candidate's reject. The notes wait for memory at most as long as M4's own reads: 50.
- The store takes the chat's record last, so `D.half` is a delete whose log is gone and whose record isn't: "Cut points", 41.
