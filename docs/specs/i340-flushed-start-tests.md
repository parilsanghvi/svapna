# i340 a bring-back's start is on disk before the first file: test cases (written from the spec, before any code)

Test agent, 28 Dec 2026. Source: [i340-flushed-start.md](i340-flushed-start.md). Also used: [P2.8](p2.8-bring-back.md) W, [i304](i304-bring-back-choices.md) K7 and R1 to R3, [catch-up](catch-up.md) R1 to R3, [P1.2](p1.2-storage.md) R3 and N2, and their existing cases. No product code was read. "(Qn)" points to an answer at the end.

## Where a case runs

- **[U]** unit: the store crate alone, on a temporary folder.
- **[A]** agent: real git, a checkout, a private copy, the library called directly.
- **[D]** daemon: over the pipe, with the stand-in model.

No case needs the window. No case measures time.

## Fixtures

- From i304's cases: **CO** (the user's folder), **PC** (the private copy), **MIX**, **PRESS**, **NOWRITE**, **SAFE(p)**, **KEPT**, **AGREE**, SNAPWT, SNAPGIT. From P2.8's: **BROUGHT**. From catch-up's: **SKIP**, **TAKEN**, **USER**.
- **FLOG**: the ordered list a test seam (feature `test-support`) reports. Its entries: `flush messages`, `append start`, `flush start`, `folder` (the first path written, replaced or deleted in CO, a new folder or temporary file counts), `branch` (PC's branch moves), `append close`, `flush close`, `backups gone`, `ref gone`. A flush is reported once Windows has answered it, not when it is asked for.
- At `flush messages` and `flush start` the seam also copies both files, the list of backups and SNAPWT(\*), so the case can check what was really there and doesn't trust the order alone.
- **FAIL(step)** makes one step fail: `messages` (its flush), `start:k` (the first k bytes of the line are written, then an error), `start:flush` (the whole line is written, its flush fails), `back` (taking the line back), `hold` (storing the hold), `close:flush`.
- **CLEAN**: `tasks.jsonl` is byte for byte what it was before the press, NOWRITE, PC and its refs as before, no backup folder and no ref of svapna's own left, no event sent.

---

## The order (FS1, FS5)

**T-i340-01 The order of a success** [A] (FS1, FS5, acceptance 1 and 3, "at most three")

| Row | The change |
| --- | --- |
| a | one file modified, one added, one deleted |
| b | deleted files only |
| c | one added file, in two folders that don't exist yet |
| d | MIX, two "Keep mine" and two "Use svapna's" |
| e | every file kept, so only PC's branch moves |
| f | two finished tasks in one press |
| g | 60 files |

- Expected: FLOG is `flush messages`, `append start`, `flush start`, `folder`, `branch` (where PC moves), `append close`, `flush close`, then `ref gone` (where there was one). In e there is no `folder`, and `branch` comes after `flush start`.
- At `flush start`: SNAPWT(\*) is as before the press (so no new folder or temporary file yet in c), the backups are complete, the copy of `messages.jsonl` ends with its last record, T1's end included, and `bringBackStarted` is the last whole line of `tasks.jsonl`.
- Exactly three flushes of svapna's records in every row, g like a.
- Mistakes it catches: flushing the start before the messages; flushing before the last message record is written; the flush between the first and second file; making folders first; no flush when nothing is written to the folder; one flush for each file or task.

**T-i340-02 Nothing to write, nothing flushed** [A] ("What svapna must keep doing")
- Setup: every path of T1 is already done, by the automatic bring-back and by a press.
- Expected: `broughtBack`, no `bringBackStarted`, no flush in FLOG.

**T-i340-03 The order of a hold** [A] (FS5, acceptance 3)
- Rows: a. the user edits a file after the start record: `clash`. b. the write fails half way: `applyFailed`. c. PC's branch can't move: `applyFailed`.
- Expected: the folder is put back, then `append close`, `flush close`, and only then `backups gone` and `ref gone`, where they go. Three flushes. The result is the one of T-i304-22 and 39.
- Control: a hold found before the start record stores no start record, and FLOG has no `flush start`.

**T-i340-04 The order of a repair** [A] (FS5, acceptance 3)
- Setup: homes cut as T-i304-40's rows c (put back), d (finished) and j (all kept).
- Expected: `append close` and `flush close` come before `ref gone` and `backups gone`; one flush for each repaired bring-back. A second start flushes nothing.

## A failed start (FS2, FS3)

**T-i340-05 The line is taken back** [A] (FS2, acceptance 2)
- Setup: a held MIX, pressed with choices, so there are backups, a kept commit and a ref.

| Row | Fails |
| --- | --- |
| a | `messages` |
| b | `start:0` |
| c | `start:k`, k in the middle of the line |
| d | `start:k`, all but the line end |
| e | `start:flush` |

- Expected: the press answers with an error, as T-i304-38, not with `broughtBack: false`. CLEAN. In a the start record was never written.
- In the same process, without a restart: the same press works once the cause is gone, with one start record in the file and no broken line. The earlier hold was still the last record until then.
- Then, on a copy of each home, the user edits one of the files and the daemon's repair runs, twice: nothing is stored, CO is as the user left it, nothing counts as brought back.

**T-i340-06 Over the pipe** [D] (FS2, FS3)
- Rows: a. `start:flush` on a press. b. `start:flush` and `back` on a press.
- Expected: a: an error, no event on either of two connections, the chat isn't left busy, the task is still shown as held with the earlier reason. b: one `taskBringBackHeld` with `applyFailed`, and the answer `{ broughtBack: false, reason: "applyFailed" }` (Q1).
- Then a restart and a message: the message is accepted, and no `taskBroughtBack` was ever sent.

**T-i340-07 The automatic bring-back** [D] (FS2)
- Setup: T1 closes by `finish_task`, and by Mark done; `start:flush` fails.
- Expected: the task is finished and stays so after a restart, it doesn't run again, CLEAN but for T1's own end records, the daemon log has one line, and "Bring back now" brings the work in once the cause is gone.
- What is stored, sent and shown at the time is [pol0](pol0-held-when-it-fails.md)'s, the next pull request; this case leaves it alone.

**T-i340-08 The line can't be taken back, the hold is stored** [A] (FS3, FS5, acceptance 2)
- Rows: a. `start:flush` and `back`. b. `start:k`, half a line, and `back`.
- Expected: `bringBackHeld` with `applyFailed` is stored and flushed, on a line of its own that a fresh reader reads (in b it isn't glued to the half line). It is stored even when the hold before it was the same (P2.8 case 45). After its flush the backup folder and the ref go. NOWRITE; PC is untouched.
- Then the user edits a file and the repair runs, twice: nothing is stored, the edit stays in its place.
- A press afterwards works.

**T-i340-09 Nothing can be stored** [A] (FS3, acceptance 2)
- Setup: `start:flush`, `back` and `hold` all fail.
- Expected at once: an error, NOWRITE; the backup folder is complete and the ref is there, since the start record in the file names them.
- Then the repair, with storing possible again, twice; the second changes nothing:

| Row | Before the start | Expected |
| --- | --- | --- |
| a | nothing | CO as before the press; `bringBackHeld` `interrupted`; the ref goes after its flush |
| b | the user edits a file svapna was to write | the old version is back in its place, the edit is byte for byte in `current\`, `bringBackHeld` `interrupted` names it; the ref goes after its flush (Q2) |
| c | the press had kept every file | finished: `broughtBack` once with `nothingWritten`, KEPT, one note, one event; CO untouched (Q3) |
| d | the start line is only half there | nothing stored; the ref no record names is dropped; CO untouched |

**T-i340-10 Taking back touches one line only** [U] (FS2, FS4, P1.2 R3)
- Setup: `append_task_flushed` on a `tasks.jsonl` with 3 records; the same with a torn last line from an earlier crash; an empty file; no file yet. Lines of 100 bytes and of 200 KB.
- Rows: success; `start:k` for k at 0, 1, the middle, all but the line end; `start:flush`; each with `back` failing too.
- Expected: after success the record is there and a second append follows it. After a failure the three earlier records are byte for byte the same, no part of the new line is left, and the answer says that taking it back worked. The earlier torn line isn't lost: it is in the `.torn` file or still in place. With `back` failing the answer says that it didn't work, and the next plain append still gives a line that can be read.
- Taking back counts as worked only once the shorter file is flushed too (Q4).
- One row runs with no seam at all, on a real file: it succeeds. (A flush through a handle opened for reading only is refused by Windows.)

## The closing record's flush fails

**T-i340-11 The closing flush fails** [A] (FS5) (Q5)
- Rows: a. at a success. b. at a hold. c. at a repair.
- Expected: neither the backups nor the ref go. The next start ends in the same state as if it had worked: one closing record, one note, one event, the ref gone. In a the folder keeps svapna's files, also when the closing line is cut from the file before that start.

## Folder sync (FS4)

**T-i340-12 A failed start of a take** [A] (FS4, acceptance 4)

| Row | Fails | Expected |
| --- | --- | --- |
| a | `start:k`, the middle | no `catchUpStarted` in `tasks.jsonl`; SKIP(`failed`); the ref dropped |
| b | `start:flush` | the same |
| c | b and `back` | `catchUpStarted`, then `catchUpSkipped` `failed` on a readable line of its own; the ref dropped |

- Expected in all: PC and CO as before the take; the task goes on. A start afterwards repairs nothing: PC doesn't move to the dropped commit, and there is no note. The next task gives TAKEN.

## The note after a stop (issue 341)

**T-i340-13 Rows missing from T-i304-40** [A] (acceptance 5, FS5, K7)
- Setup: T-i304-40's change, cut after `broughtBack`.

| Row | Cut | Expected |
| --- | --- | --- |
| a | `broughtBack` stored, no note, no event, **the ref already gone** (a power cut lost the note, which isn't flushed) | the note and the event once |
| b | the note and the event stored, the ref still there | the ref dropped, nothing added |
| c | as h of 40, in a press where every file was kept | as h |
| d | as h of 40, with only a kept `.env` (K6) | one note, with only K6's sentence |
| e | as h of 40, in a bring-back with no kept file | the event once, no note |

- A second start changes nothing in any row.
- One row over the pipe [D]: a, then a message sent as soon as the pipe answers: the model's first request holds the note, before the message.

**Does T-i304-40 cover acceptance 5?** Partly. Its row h is the stop between `broughtBack` and the note, and expects the note and the event once and the ref dropped; row i is the stop after the note; "a second start changes nothing" covers "once". It has no row where the note is lost and the ref is gone, which FS5 makes possible because the note isn't flushed, and none for a ref left behind after the event. T-i340-13 adds these. Its [D] case, T-i304-42, starts from row d and not from h.

---

## Time

About 45 seconds of test time, about 15 seconds on the clock with 4 test threads: [U] under 1, [A] about 35 (some 35 rows of about 1 second, git mostly), [D] about 10. Nothing in the daily browser checks.

## Automation

| Cases | Where |
| --- | --- |
| 01 to 04, 11 | `crates/agent/tests/i304/n_flush.rs`, with FLOG in `flog.rs` |
| 05, 08, 09 | `crates/agent/tests/i304/o_not_started.rs` |
| 06, 07 | `crates/daemon/tests/i304/d_flush.rs` |
| 10 | `crates/store/tests/p1_2/flushed.rs` |
| 12 | `crates/agent/tests/catch_up/n_flush.rs` |
| 13 | `crates/daemon/tests/i304/c_start.rs`, with T-i304-40 h and i |

07 checks only what holds whatever the user is told: the task is finished, isn't run again, nothing is written, and the press works. What is told is in the cases of pol0.

## Existing cases that change

| Case | Change |
| --- | --- |
| T-P2.8-24 c | "durable before the spy sees `apply`" gains "after the messages". T-i340-01 proves it with FLOG; the old row can point there |
| T-i304-37 | adds that the start record and the messages are flushed before the write, and `broughtBack` before the ref goes |
| T-i304-38 c | "storing fails" becomes T-i340-05's five rows; c stays as the one plain row |
| T-i304-40 | gains T-i340-13's rows, or points to them |
| T-i304-45 | "a forced failure" includes `messages`, `start:flush` and `close:flush` |
| T-CU-42 | adds that `catchUpStarted` is flushed before anything in PC moves (catch-up R1 says so already) |
| T-CU-43 b | split: taken back; and not taken back, closed by `catchUpSkipped` |

No change: T-P2.8-29, 30 and 45, T-i304-39, 41 and 42, T-CU-44 and 45.

## Not tested

- A real power cut. FLOG and the failing steps stand in for it, as the spec says.
- That Windows and the drive keep their word after a flush.

## Answered (28 Dec 2026)

All readings stand, and the spec has them. Q2 and Q3 are settled as an exception to acceptance 2.

| | Question | Answer | Cases |
| --- | --- | --- | --- |
| Q1 | What a press answers in FS3 | The hold, `applyFailed`; an error only when the hold can't be stored either | 06, 08, 09 |
| Q2 | Nothing could be stored, then the user edits a file | The repair acts as today: the old version comes back, the edit is saved in `current\` | 09 b |
| Q3 | The same for a press that kept every file | The repair finishes it | 09 c |
| Q4 | Is taking back flushed | Yes; a failed flush there means it didn't work. "At most three" is for a bring-back whose start was stored | 01, 10 |
| Q5 | The closing record's flush fails | The backups and the ref stay for the next start; the bring-back is reported as it ended | 11 |
| Q6 | P1.2 N2 | Amended: a line whose write or flush failed may be taken back | 10 |

What an automatic bring-back that fails before writing shows (07) is settled in [pol0](pol0-held-when-it-fails.md) (Paril, 29 Dec).
