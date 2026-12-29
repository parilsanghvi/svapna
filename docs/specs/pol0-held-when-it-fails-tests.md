# A finished task that couldn't be brought back says so: test cases (written from the spec, before any code)

Test agent, 29 Dec 2026. Source: [pol0-held-when-it-fails.md](pol0-held-when-it-fails.md). Also used: [P2.8](p2.8-bring-back.md) B1, B2, H, R1 and R2, [O6](o6-review-floor.md) A3 to A5 and R, [i304](i304-bring-back-choices.md) R2, [i340](i340-flushed-start.md), and their existing cases. No product code was read.

## Where a case runs

- **[D]** daemon: over the pipe, real git, the stand-in model.
- **[C]** app: vitest in jsdom on the fake relay.

No case measures time.

## Fixtures

- From the i304 and P2.8 cases: **CO**, **PC**, **NOWRITE**, **BROUGHT**, SNAPWT. T1 edits `src/a.txt`, adds `src/new.txt` and deletes `src/c.txt`.
- **BLOCK(cause)** makes every bring-back fail before the folder is touched, until **FREE**:
  - `backup`: a file stands where svapna makes its folder of backups;
  - `start`: the store refuses `bringBackStarted` and takes the line back (i340's seam), other records work;
  - `git`: a git call in the private copy fails, after the task's commit.
- **HF(ids)**: `tasks.jsonl` ends with one `bringBackHeld`, reason `applyFailed`, for these tasks, with the change's paths in order (empty only where the case says so); one `taskBringBackHeld` with the same fields reached both connections; NOWRITE; PC and its commits as they were; no backup folder and no ref left; one line in the daemon's log.

---

**T-POL0-01 Each cause, each way to close** [D] (HF1, HF5, acceptance 1)
- Rows: `backup`, `start` and `git`, T1 closed by `finish_task`; `backup` with Mark done.
- Expected: HF([T1]). The paths are all three, but for `git`, where they may be empty (they aren't known). T1 is finished: `taskFinished` comes before the hold, and Mark done's own answer is a success. The chat isn't left busy.
- Control: the same closes with nothing blocked give BROUGHT and no hold.
- Mistake it catches: a hold with the paths of the backups or with none, though the change was known.

**T-POL0-02 After a restart** [D] (HF5, acceptance 2)
- Setup: 01's `backup`, still blocked; the daemon is restarted twice.
- Expected: nothing is added to `tasks.jsonl` or `messages.jsonl`, and the model gets no request. A new connection gets the held event once, in the replay. Then FREE and a third restart: still held, since only a press brings it in.
- Row: the daemon ends after the hold is stored and before its event: the next start sends the event once (P2.8 R1.3).

**T-POL0-03 The press** [D] (HF2, HF5, acceptance 3)
- Setup: 01's `backup`.
- Expected: two presses while it lasts each answer with an error, and store and send nothing. After FREE a press gives BROUGHT([T1]) and the last record is `broughtBack`. A further press answers `noTaskToBringBack`.
- Row: the user edits `src/a.txt` before that press: `clash`, as for any press. The edit stays.

**T-POL0-04 The next task** [D] (HF5, P2.8 B2)
- Setup: 01's `backup`; T2 edits `src/b.txt` and closes done. a. after FREE. b. while it lasts.
- Expected: NOWRITE; T2 is held as `earlierNotBroughtBack`, as behind any held task. One press after FREE gives BROUGHT([T1, T2]).

**T-POL0-05 A press or an answer on a card holds nothing** [D] (HF2)
- Rows, each with `backup` blocked: a. T1 closed with Close task, then "Bring back now". b. T1 waits for review, then Bring back on its card.
- Expected: an error as the answer; no `bringBackHeld`, no event. a: after FREE the press works. b: goes on in 06.

**T-POL0-06 The start-up repair finishes an answered card** [D] (HF1, HF2, O6 R1)
- Setup: 05 b, still blocked; T1's change has a risky path that the card showed. Restart.
- Expected: HF([T1]) from the repair, and the daemon starts and serves the other chats. A second restart, also after FREE, stores and writes nothing. After FREE "Bring back now" gives BROUGHT([T1]) with no new card: the answer's consent still counts (O6 A5).

**T-POL0-07 A damaged or missing private copy** [D] (HF3, acceptance 4)
- Rows: after T1's commit and before its bring-back a. PC's `.git` is made untrustworthy (as O6's and P2.2's cases do it); b. PC's folder is gone.
- Expected: no `bringBackHeld` and no held event; the workspace's own state says so (`damaged`), as today. NOWRITE.

**T-POL0-08 The hold can't be stored, and only one hold** [D] (HF4, i340 FS3)
- Rows: a. `start` blocked, and the hold is refused too. b. `start` blocked and the line can't be taken back, so the bring-back itself already ended in a hold.
- Expected: a: the log line, no event, T1 finished, the daemon goes on; a press after FREE works. b: one `bringBackHeld` and one event, not two.

**T-POL0-09 What the window shows** [C] (HF1, HF5, acceptance 1 and 2)
- Setup: T1's end and `taskBringBackHeld` with `applyFailed`, live and as a replay; with three paths and with none.
- Expected: today's held line for `applyFailed`, whole and not folded into "Finished", and one enabled "Bring back now". With no paths there is no empty list. After a `taskBroughtBack` for T1 the finished line is as usual.
- An error as the press's answer shows today's line for it, and the button is on again.

---

## Time

About 20 seconds of test time, 7 on the clock: 8 daemon cases with about 14 chats and 8 restarts. The app case is under 1 second. Acceptance 5 is a run of the end-of-task look and needs no new ending.

## Automation

| Cases | Where |
| --- | --- |
| 01 to 08 | `crates/daemon/tests/i304/e_held.rs`; 05 b is the start of 06 |
| 09 | `app/src/tests/bringback.test.tsx` |

## Existing cases that change

| Case | Change |
| --- | --- |
| T-i340-07 | no longer open: with `start:flush` failing at the end of a task, HF([T1]). T-POL0-01 has it |
| T-O6-69 e; T-O6-70 | a bring-back that fails in the start-up repair is now held, so the next start doesn't try again by itself |
| T-O6-71 d | the test planted its missing bring-back with a failing one, which is now held; it cuts the records instead |
| T-PERF-02, T-PERF-125 e | a git that is too old or doesn't answer is now a hold at the end of a task; the rows that expect an error press instead |

No change: T-i304-38 (it is a press), T-P2.8-34, 54 and 59 (the words for `applyFailed`), T-P2.8-41 to 50.

## Answered (29 Dec 2026)

1. The next finished task waits as `earlierNotBroughtBack` (P2.8 B2), unchanged; the spec says so now.
2. No task closes by an approved plan; the words are gone from HF1.
3. An answered card's failed repair is held and waits for a press; it isn't tried again at each start.
4. An empty list of paths is right when git can't say them.
