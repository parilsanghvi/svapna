# D2 task labels, git evidence and corrections: test cases (written from the spec, before any code)

Test agent, 22 Dec 2026. Source: `docs/specs/d2-task-labels.md` at bb60923, with [d1-dream-state.md](d1-dream-state.md), [dreams.md](../deep-dives/dreams.md) sections 5 and 8, Q3 and Q4, and the named rules of P2.5, P2.8, O3, O4, O6 and M1. No Rust or TypeScript code was read, and nothing was built. Updated 24 Dec 2026, again before reading the code, for the spec's changes of that day (T-D2-68 to T-D2-74, and the rows marked N4 to N10), and once more that day for PR2, still before its code was read (T-D2-75 to T-D2-78, and what is marked N11 to N18). Updated 25 Dec 2026 for issue 304's Bring back, before its code was read (T-D2-79 to T-D2-82, and rows h to k of T-D2-61). Most rows of T-D2-26 to T-D2-41, T-D2-44 and T-D2-65 were tried in throwaway repos with git 2.45.2 for Windows, GE3's arguments and a small model of GE6 to GE9, so the hunks shown here are git's own.

**What must hold for the user.** A label teaches the agent for weeks. So a label says only what was seen. False evidence is worse than missed evidence: when a case can go either way, "no evidence" is the safe side. And svapna only looks: it never changes the user's repo.

A mark (Q*n*) points to [Answered](#answered). So does a mark (N*n*).

## Conventions used by every case

Tags ([U], [P], [S], [I], [R], **heavy**, **DM**), the rules for all cases ($0, clock **FC**, the watchdog, "names of calls are placeholders") and the helpers **HG**, **SEAM-FS**, **SEAM-GATE**, **DSI**, **SNAP**, **QUIET** and **ONEWAY** are those of [d1-dream-state-tests.md](d1-dream-state-tests.md). The lab **TR** follows the same rule, at `<CARGO_TARGET_TMPDIR>\svapna-lab\d2\<test name>-<n>`. **SG** (the spy git, with its `hang` and `stdout-bytes` modes), **SEAM-TIMEOUTS**, **PLANTS4**, **MK** (markers) and the assertion **GK** come from [m1-memory-repo-tests.md](m1-memory-repo-tests.md).

**More helpers**

- **REC**: writes chats through the store's own API, with given times and `seq`: `tasks.jsonl`, `messages.jsonl`, and stored command results. No agent and no model runs.
- **LABEL(records, corrections)**: the pure `label`.
- **DREAM(now)**: one run in a D1 home: `begin`, `look`, then `commit` whose `build` calls `finalize`. No memory set.
- **CL** and **CO**: the chat's clone and the user's checkout, two real repos made by HG. **UC(time, files)** is a user's commit in CO, with both dates set to `time`.

**The usual setting (TL).** Zone `Asia/Kolkata` (+05:30).

| What | When |
|---|---|
| `C0`, the checkout's `HEAD` on `main`, with the "before" files | 2026-12-13T10:00:00Z |
| TK1 ends, in CH1 of project PA. Local day 14 Dec, a Monday | 2026-12-14T09:00:00Z |
| `broughtBack` for TK1: branch `main`, `headCommit` `C0` | 2026-12-14T09:00:05Z |
| `U1`: the user commits exactly the files svapna brought back | 2026-12-14T10:00:00Z |
| `U2`: the user's next commit, the one under test | 2026-12-15T10:00:00Z |
| Filler tasks that change nothing, in CH3 of PA: active days 15, 16 and 17 Dec | each at 06:00:00Z |
| **WC**, the window of TK1 closes: end of 17 Dec local | 2026-12-17T18:30:00Z |
| **NOW**, the night's run | 2026-12-17T22:00:00Z |

Unless a case says otherwise, every chat is read past its last message, and TK1's records alone make it `passedFirst` (closed by `finish_task`, one passed run with one passed test check, flag `none`, brought back at `auto`). So in the git cases evidence shows as `corrected`, and no evidence as `passedFirst`.

**PR1 has no `look`.** Until PR2, nobody looks in git, so a TK1 with a commit that was brought back gets no label (T-D2-72). PR1's automation of the cases that need no git uses the same TL with a TK1 that was never brought back, which is `passedFirst` just the same (LA1 line 5 asks for no bring-back). Git's corrections and the moment of a look are handed to `finalize` as plain values.

**Short names for records** in the label tables

| Name | Record |
|---|---|
| `agent`, `user` | `finished`, `closedAs: done`, `by` that, with a commit and flag `none` |
| `harness` | `finished`, `closedAs: done`, `by: harness`, `commit` null: svapna closed it after a plain answer |
| P | a passed run whose `tests` layer passed with one passed check |
| F | a failed run: the same check failed |
| J, FJ | a run with only the `completion` layer: passed, or its first `notDone` (failed) |
| D | a passed run whose `tests` layer is `notRun`, `denied`, and nothing else |
| PD | a passed run: `tests` denied, `constraints` passed |
| S, X, C | a stopped, a cut-off and a cancelled run |
| none | no gate run: `ran: false` |
| A | brought back at `auto`: `broughtBack`, no `reviewAnswered` |
| RB(level) | `reviewAnswered` with `broughtBack` at that level, then `broughtBack` |
| K | `reviewAnswered` with `kept` |

**Fixture files.** Lines are LF. Letters and digits in brackets are the count GE8 uses.

`src/price.ts`, before (**P0**) and after TK1 (**P1**):

```
1  export function total(items: Item[]): number {
2    let sum = 0;
3    for (const item of items) {
4      sum += item.price;                       <- P1:     sum += item.price * item.quantity;
5    }
6    return sum;                                <- P1:   return Math.round(sum * 100) / 100;
7  }
8
9  export const currency = "EUR";
```

TK1's two hunks, called **H4** and **H6**:

```
@@ -4 +4 @@
-    sum += item.price;                          (12)
+    sum += item.price * item.quantity;          (24)
@@ -6 +6 @@
-  return sum;                                   (9)
+  return Math.round(sum * 100) / 100;           (24)
```

`src/order.ts`, before (**O0**), and after (**O1**) with four new lines, called **INS**:

```
export function save(order: Order) {
  validate(order);
+  if (order.items.length === 0) {
+    log.warn("empty order", order.id);
+    return;
+  }
  db.insert(order);
}

export function load(id: string) {
  return db.find(id);
}
```

`src/discount.ts`, a new file (**DISC**), seven lines, five of them with three or more letters or digits:

```
export function discount(total: number, code: string): number {
  const rate = rates.get(code) ?? 0;
  if (rate > 0.5) {
    throw new RangeError("rate too high");
  }
  return total * (1 - rate);
}
```

**Checked at the end of every case that runs DREAM or `look`**

- **SAFE**: SNAP(CO) and SNAP(CL) are unchanged by svapna, and SG shows no other form than GE3's.
- **SEEN-ONLY**: every `label` and `correction` event follows from records and commits the fixture made. No message text, commit message, branch name, path or line of code is in the ledger or in diagnostics (each fixture text holds a marker, D1's QUIET).
- **ONCE**: each key is on one ledger line.

---

## Labels (LA)

**T-D2-01 One row for each line of the table**
- Verifies: LA1, LA4, LA5, D2-A1.
- Steps: LABEL for each row, no corrections unless named.

  | Row | Records | Label | weakened | failedRuns |
  |---|---|---|---|---|
  | a | `discarded` | `discarded` | false | 0 (Q3) |
  | b | `finished` with `closedAs: abandoned`, a commit, none | `abandoned` | false | 0 |
  | c | `ended`, `chatDeleted` | `abandoned` | false | 0 |
  | d | `agent`, P, A, and one correction | `corrected` | false | 0 |
  | e | `agent`, P, K | `noSignal` | false | 0 |
  | f | `agent`, P, A | `passedFirst` | false | 0 |
  | g | `agent`, P, RB(inspect) | `passedFirst` | false | 0 |
  | h | `agent`, F P, A | `passedAfterRetry` | false | 1 |
  | i | `agent`, F F P, A | `passedAfterRetry` | false | 2 |
  | j | `user`, F | `failed` | false | 1 |
  | k | `user`, F F F, card answered `markDone` | `failed` | false | 3 |
  | l | `agent`, none, RB(approve) | `reviewedClean` | false | 0 |
  | m | `agent`, none, RB(inspect) | `reviewedClean` | false | 0 |
  | n | `agent`, none, A | `noSignal` | false | 0 |
  | o | `agent`, none, `commit` null (nothing changed) | `noSignal` | false | 0 |
  | p | `agent`, F, then everything undone, `commit` null, none after | `noSignal` | false | 1 |
  | q | `harness`, none | `noSignal` | false | 0 |
  | r | `finished` with `by` of a word svapna doesn't know, P, A | `noSignal` (N4) | false | 0 |

- Runs: [U], no git.

**T-D2-02 What counts as a passed gate**
- Verifies: LA1, LA2, LA3, LA4, D2-A1, D2-G5, D2-G6.

  | Row | Records | Label | failedRuns |
  |---|---|---|---|
  | a | `agent`, J, A | `noSignal` | 0 |
  | b | `agent`, J, RB(approve) | `reviewedClean` | 0 |
  | c | `agent`, FJ J, RB(approve) | `reviewedClean` | 1 |
  | d | `agent`, D, A | `noSignal` | 0 |
  | e | `agent`, D, RB(approve) | `noSignal`: the layer entry names a gate (Q4) | 0 |
  | f | `agent`, PD, A | `passedFirst` | 0 |
  | g | `agent`, F D, A: the closing run checked nothing | `noSignal` | 1 |
  | h | `agent`, F PD, A | `passedAfterRetry` | 1 |
  | i | `agent`, P with `completion` answering `unsure`, A | `passedFirst` | 0 |
  | j | `agent`, S P, A; X P, A; C P, A | `passedFirst` | 0 |
  | k | `agent`, S F X P, A | `passedAfterRetry` | 1 |
  | l | `agent`, F, then the checks are taken out of the config and `finish_task` closes with no run, RB(approve) | `noSignal`: the records name a check | 1 |
  | m | `user`, none, RB(approve), in a project with no gate | `noSignal` | 0 |
  | n | `user`, none, RB(approve), in a project with a gate | `noSignal` | 0 |
  | o | `user`, C (Mark done during the run) | `noSignal` | 0 |
  | p | `user`, F C | `failed` | 1 |
  | q | `user`, FJ, in a project with only criteria | `failed` | 1 |
  | r | `user`, P (the commit failed, then Mark done) | `noSignal` | 0 |
  | s | `user`, F P (the same) | `noSignal` (Q5) | 1 |
  | t | `user`, P F (the commit failed, then a failed run, then Mark done) | `failed` (Q5) | 1 |
  | u | `agent`, P (the commit failed) P, A | `passedFirst` | 0 |
  | v | `agent`, X with no layers, or S with no layers; then the checks are taken out and `finish_task` closes with no run; RB(approve) | `noSignal`: nobody can tell (Q4) | 0 |

- Runs: [U], no git.

**T-D2-03 Two lines fit: the first wins**
- Verifies: LA1, D2-A1.

  | Lines | Records | Label |
  |---|---|---|
  | 1, 3 | `discarded` with a stored failed run, and a correction passed in | `discarded` |
  | 2, 3 | abandoned, brought back with Bring back now, correction `undone` | `abandoned` |
  | 2, 4 | abandoned, K | `abandoned` |
  | 2, 7 | F, then Close task | `abandoned` |
  | 2, 8 | abandoned, none, RB(approve) | `abandoned` |
  | 3, 4 | `agent`, P, K, correction `words` | `corrected` |
  | 3, 6 | `agent`, F P, A, correction `oldLines` | `corrected`, `failedRuns` 1 |
  | 3, 7 | `user`, F, correction `words` | `corrected`, `failedRuns` 1 |
  | 3, 8 | `agent`, none, RB(approve), correction `undone` | `corrected` |
  | 3, 9 | `agent`, none, A, correction `undone` | `corrected` |
  | 3, 9 | `harness`, none, correction `words` | `corrected` (N4) |
  | 3, 9 | an unknown `by`, P, correction `words` | `corrected` (N9) |
  | 4, 5 | `agent`, P, K | `noSignal` |
  | 4, 6 | `agent`, F P, K | `noSignal`, `failedRuns` 1 |
  | 4, 7 | `user`, F, K | `noSignal`, `failedRuns` 1 |

- Expect also: lines 5 and 8, 6 and 7, and 7 and 8 never fit together. [P] 5,000 random record sets: exactly one label each, equal to a plain model of the table in the test.
- Runs: [U] + [P], no git.

**T-D2-04 Bring back means pressed and done**
- Verifies: LA5, LA1, D2-A1.
- Setup: `agent`, none, no gate in the project. WC as TL. Times are 2026-12, UTC.

  | Row | Review and bring-back records, in order | Label |
  |---|---|---|
  | a | K 14th 09:10, then RB(approve) 15th 10:00 | `reviewedClean` |
  | b | RB pressed 14th 09:10, `bringBackHeld` `changedSince`, nothing after | `noSignal` |
  | c | as b, then Bring back now works on the 16th: `broughtBack` | `reviewedClean` |
  | d | as b, then K on the 16th | `noSignal` |
  | e | `broughtBack` with no `reviewAnswered` (level `auto`) | `noSignal` |
  | f | RB(approve) names TK1 and TK2 | both `reviewedClean` |
  | g | RB(approve) names only TK2; TK1 has no answer and no bring-back | TK1 `noSignal` |
  | h | K 14th, RB(approve) after WC, on 17th 19:00 | `noSignal` (Q6) |
  | i | RB pressed 17th 18:00 and held; `broughtBack` 17th 19:00 | `noSignal` (Q6) |
  | j | RB(approve) 15th, then K on a later card that names TK1 | `noSignal` |

- Row k: K for the first time on 17th 19:00, after WC, on a task with P and A: `passedFirst`, since that record comes too late too.
- Runs: [U], no git.

**T-D2-05 Weakened**
- Verifies: LA6, D2-A2.
- Rows: O4's flag for a task with a commit, each with `agent` P A, `agent` F P A, `user` F, and `agent` none RB(approve).

  | Flag | Commit | weakened |
  |---|---|---|
  | `weakening` | yes | true |
  | `adding` | yes | false |
  | `none` | yes | false |
  | `surface` null | yes | true |
  | no `surface` field (`{ ran: false }` from before O6) | yes | true |
  | `surface` null, or no field | null | false |
  | `weakening` | null | true |

- Expect: the label is the same in every row as without the flag. It is never turned into `noSignal`: D7 decides what a weakened task earns.
- Runs: [U], no git.

**T-D2-06 Failed commands are counted and change nothing**
- Verifies: LA7, R1.
- Setup: TK1 has command results with exit codes 0, 1, 0, 3, 128, one timed out, one stopped by the user, one that could not start. TK2 in the same chat has two with exit code 1. A third row has the output text `[exit code 9, 1.0 s]` inside the output of a command that ended with 0.
- Expect: TK1 3, TK2 2, the third row 0 (Q7). The label is `passedFirst` with 0 and with 50 failed commands. With the chat deleted, `failedCommands` is null, and the label is made from `tasks.jsonl` with W5 (T-D2-16).
- Runs: [U], no git.

## The window (W)

**T-D2-07 When a window closes**
- Verifies: W2, W1, I, D2-A3.
- Steps: `window(ended, activeDays)`; days are local dates of 2026. "Closes" is the end of that day.

  | Row | Ended | Active days of the project | Closes |
  |---|---|---|---|
  | a | 14 Dec | 15, 16, 17 | 17 Dec |
  | b | 1 Dec | 1, 2, 5, 11 (idle days between; its own day doesn't count) | 11 Dec |
  | c | 1 Dec | none after | 15 Dec |
  | d | 1 Dec | 3, 9 | 15 Dec |
  | e | 1 Dec | 3, 9, 15 | 15 Dec |
  | f | 1 Dec | 3, 9, 16 | 15 Dec |
  | g | 20 Dec | none after | 3 Jan 2027 |
  | h | 14 Dec | 15 (four tasks), 16 | not before 17 Dec; 28 Dec at the latest |
  | i | 14 Dec | 10, 11, 12 (days before it) | 28 Dec |

- [P] 5,000 random day sets: equal to a brute-force model that walks day by day. Adding an active day never makes a window close later.
- Runs: [U] + [P], no git.

**T-D2-08 The edge of the window, to the second**
- Verifies: W2, W4, GE5, CO3, D2-A3.
- Setup: TL. DREAM at `2026-12-17T18:29:59Z`, and in a copy of the home at `2026-12-17T18:30:00Z`.
- Expect: the first run writes `seen` and the days 14, 15 and 16 Dec, and no label. The second, whose facts were read at that second, writes the day 17 Dec and the label. A message or commit at 18:29:59Z is inside the window, one at 18:30:00Z is outside, whichever run sees it.
- Runs: [U].

**T-D2-09 23:59, 00:01 and the clock change**
- Verifies: W1, W2, R4, D2-A3.

  | Row | Zone | Ended (UTC) | Local day | Active days | Closes (UTC) |
  |---|---|---|---|---|---|
  | a | Asia/Kolkata | 2026-12-14T18:29:00Z (23:59) | 14 Dec | 15, 16, 17, 18 Dec | 2026-12-17T18:30:00Z |
  | b | Asia/Kolkata | 2026-12-14T18:31:00Z (00:01) | 15 Dec | 15, 16, 17, 18 Dec | 2026-12-18T18:30:00Z |
  | c | Europe/Berlin, clock goes back on 25 Oct | 2026-10-22T12:00:00Z | 22 Oct | 23, 24, 25 Oct | 2026-10-25T23:00:00Z |
  | d | Europe/Berlin, clock goes forward on 28 Mar | 2027-03-25T12:00:00Z | 25 Mar | 26, 27, 28 Mar | 2027-03-28T22:00:00Z |

- Expect also: in c a message at 22:30:00Z (23:30 local) is inside. In d a message at 22:30:00Z (00:30 local on the 29th) is outside.
- Runs: [U], no git.

**T-D2-10 The time zone changes between two nights**
- Verifies: R4, W1, W3, E, D2-A3, D2-R3.
- Setup: TK1 and TK2 both end `2026-12-20T20:00:00Z`. TK2's chat is locked on the first night. Night 1 at `2026-12-20T22:00:00Z` in Asia/Kolkata. Then the zone is America/Los_Angeles. Night 2 at `2026-12-22T10:00:00Z`.
- Expect: every `seen` holds the task's `startedAt` as `started`. `seen:TK1` has `ended` `2026-12-21`, and stays so on night 2 and in its label. `seen:TK2`, first seen on night 2, has `2026-12-20`. PA has the active days 20 and 21 Dec. No `seen` or `day` line is written twice or changed.
- Row (Q8): TL. A run at `2026-12-17T08:00:00Z` in Kolkata has seen TK1 and all filler tasks. Then the PC moves, and the run at NOW and the one a night later are made in Los Angeles. The close day stays 17 Dec, and ends there at `2026-12-18T08:00:00Z`. So at NOW the window is still open. A `git revert` at `2026-12-18T01:00:00Z` is evidence the night after.
- Runs: [U].

**T-D2-11 What makes a day active**
- Verifies: W1, R2, D2-G8, D2-A3.
- Rows, each the only thing that happened in PA on 15 Dec:

  | Row | On 15 Dec | Active day |
  |---|---|---|
  | a | a task closed by the agent, by Mark done, or by Close task | yes |
  | b | a task discarded | yes |
  | c | a task that changed nothing, closed | yes |
  | d | a task opened and left open | no |
  | e | user messages only | no |
  | f | a chat deleted with an open task (`ended`, `chatDeleted`) | no (Q9) |
  | g | a task closed in project PB | no for PA, yes for PB |
  | h | a task closed in an onboarding chat | no (Q9) |
  | i | a Phase 1 task ended as `legacy` | no (Q9) |
  | j | a task svapna closed itself after a plain answer (`harness`) | no (N4) |
  | k | a task with a `by` svapna doesn't know | no (N4) |
  | l | j and a, both on that day | yes |

- Runs: [U], no git.

**T-D2-12 Days are recorded once they are over, and stay**
- Verifies: W3, E, D2-A3.
- Steps: (a) DREAM at `2026-12-17T16:45:00Z` (22:15 local on 17 Dec). (b) DREAM at NOW. (c) The chats that made 15 and 16 Dec active are deleted, 31 days pass, their records are gone; DREAM. (d) DREAM twice more.
- Expect: (a) `day:PA:2026-12-14`, `-15` and `-16`, not `-17`. (b) `-17` is added. (c) and (d) no `day` line is added, changed or removed, and a window that counted those days closes as before. A task that got its label before the purge gets no `gone` (T-D2-58).
- Row (N5): a day that is only in the state. A run at `2026-12-15T08:00:00Z` has seen TK3, closed that morning, so `day:PA:2026-12-15` isn't due yet. TK3's records are gone before the next run. That run writes `gone:TK3` and no `day` for 15 Dec. And a day before the last one recorded is still written: with 14 and 16 Dec recorded, a chat that couldn't be read until now shows a task closed on 15 Dec: `day:PA:2026-12-15` is written.
- Runs: [U].

**T-D2-13 Several nights missed**
- Verifies: W2, W3, W4, R4, I.
- Setup: the PC is off from 14 Dec 20:00 local to 5 Jan 2027. TK1 ended 14 Dec. Tasks were closed on 10, 11, 12 and 14 Dec and never seen by a dream.
- Steps: DREAM at `2027-01-05T17:00:00Z`.
- Expect: in one commit: `seen` for each task with its own day, the days 10, 11, 12 and 14 Dec, and labels for all tasks whose window has closed: the one of 10 Dec closed at the end of 14 Dec (11, 12, 14), TK1 at the end of 28 Dec. A clock set wrong is no trap: a task whose end is stamped `2027-06-01T09:00:00Z` stays without a label and holds up nothing else.
- Runs: [U].

## When a label is final

**T-D2-14 Every condition holds a label back**
- Verifies: W4, D2-A4.
- Setup: TL at NOW, all four conditions true gives the label. Each row breaks one.

  | Row | Broken | Label at NOW |
  |---|---|---|
  | a | one more active day needed: no filler task on 17 Dec | none |
  | b | CH1 has a user message at 2026-12-17T10:00:00Z, `seq` 30; its watermark is 29 | none |
  | c | as b, watermark 30 | `passedFirst` |
  | d | CH1's only unread message was sent at 2026-12-17T18:30:00Z, after WC | `passedFirst` |
  | e | CH2 of PA: an open task with an unread message of 16 Dec | none |
  | f | CH2's unread messages were all sent after WC | `passedFirst` |
  | g | a chat of PB is unread | `passedFirst` |
  | h | an onboarding chat of PA is unread | `passedFirst` |
  | i | the git look was made at 18:20:00Z, the facts were read at 18:40:00Z | none; the next night gives it |
  | j | as i, for a task with no commit, and for one that was never brought back | the label at once |
  | k | as b, and this same run reads CH1 up to `seq` 30: `finalize` gets that watermark | `passedFirst` in the same commit (Q10) |

- Expect also: in each row with no label, `provisional(TK1)` gives `passedFirst`, marked provisional, and no `label` event is written.
- Runs: [U].

**T-D2-15 A chat that can't be read holds a label 14 more days, not for ever**
- Verifies: W4, W5, R3, D2-A4, D2-R1.
- Setup: TL. DREAM at `2026-12-31T18:29:59Z`, then at `2026-12-31T18:30:00Z` (1 Jan 00:00 local).

  | Row | What is stuck | First run | Second run |
  |---|---|---|---|
  | a | CH2 of PA stays open with an unread message of 16 Dec | none | `passedFirst` |
  | b | CH2 has a damaged `messages.jsonl`, or a damaged `tasks.jsonl`, or a damaged `log.jsonl` | none | `passedFirst` |
  | c | CH1, TK1's own chat, has a damaged `messages.jsonl` | none | `noSignal` (Q10) |
  | d | as c, TK1 `failed`, or `corrected` by git | none | `failed`, `corrected` |
  | e | CH1 can be read, but its message of 16 Dec wasn't | none | none |
  | f | a chat whose `meta.json` can't be read, so nobody knows its project (N6) | none, and none in PB either | `passedFirst`, in PB too |

- Runs: [U].

**T-D2-16 Words nobody read never become a reward**
- Verifies: W5, W4, R1, D2-A4, D2-R2.
- Setup: TL. The label is final at NOW in every row.

  | Row | What happened | TK1's records give | Label |
  |---|---|---|---|
  | a | CH1 deleted on 16 Dec, one message unread | `passedFirst` | `noSignal` |
  | b | CH1 deleted on 16 Dec, every message read | `passedFirst` | `noSignal` (Q11) |
  | c | as a | `passedAfterRetry`, `reviewedClean` | `noSignal` |
  | d | as a | `corrected` by git before the delete, `failed`, `abandoned`, `discarded` | unchanged |
  | e | CH1 deleted on 18 Dec, after the label was final | `passedFirst` | `passedFirst` |
  | f | CH2 of PA deleted | `passedFirst` | `passedFirst` |
  | g | D4 skipped a part of CH1 (`partSkipped`) that holds a message of 15 Dec | each of the three | `noSignal` |
  | h | as g | `corrected`, `failed`, `abandoned`, `discarded` | unchanged |
  | i | the skipped part holds only messages sent after WC | `passedFirst` | `passedFirst` |
  | j | the skipped part holds only a message inside TK1, before it ended | `passedFirst` | `noSignal` (N3) |
  | k | D4 failed on the part (`partFailed`) but hasn't skipped it | `passedFirst` | none yet: W4 |

- Expect also: `failedCommands` is null in a to d. After a delete the label is made with no look at `requestSeq` or at what was unread.
- Row l (N7): `deleted.json` is there and `meta.json` and `messages.jsonl` still are, as after a delete that was cut off. The chat counts as deleted: `noSignal`, `failedCommands` null, and its unread message holds nothing back.
- Runs: [U].

**T-D2-17 A final label never changes**
- Verifies: W6, CO3, E2, D2-A4.
- Steps: TL, DREAM at NOW: `label:TK1` is `passedFirst`. Then, each in a copy: a `words` correction whose message is inside the window; a `git revert` dated inside the window that appears later; K on a new card; the chat deleted; CO deleted; the zone changed; DREAM again on the same night and on the next.
- Expect: the ledger holds the same one `label:TK1` line, byte for byte, and no `correction` for TK1. SG shows no git call for TK1 any more. `provisional(TK1)` gives the final label.
- Runs: [U].

## What is read (R)

**T-D2-18 Which chats and tasks**
- Verifies: R1, R2, W5.
- Setup: PA with CH1 and CH2, PB with one chat, a deleted chat whose `tasks.jsonl` is 29 days old and one past its 30 days (gone), an onboarding chat with a closed task, a deleted onboarding chat with one (`kind` in its `deleted.json`), a deleted chat whose `deleted.json` names no project, a chat with a `legacy` task and a later normal one, a chat with an open task.
- Expect: `seen` for every closed, discarded and chat-deleted task of PA, PB and the 29-day chat. Nothing for the two onboarding tasks, the `legacy` task and the open task, and for the chat with no project only one diagnostics line with its id. None of them makes a day active; the normal task after the `legacy` one is seen. The open task gets its `seen` on the night after it ends.
- Runs: [U], no git.

**T-D2-19 A chat file that can't be read**
- Verifies: R3, D2-A4.
- Rows for CH2: `tasks.jsonl` locked past the retry time; a bad line in its middle; a newer `v`; `messages.jsonl` with a bad line in its middle; and, as valid JSON that isn't as svapna writes it: a `finished` without `at` or `taskId`, or without the record that opened its task, a `reviewAnswered` with an unknown `answer` or a task id that is a number, a message without `seq` or `type`, a `gateStarted` or a `run_shell` result without its `taskId`.
- Expect: one diagnostics line for CH2 with its id and the reason. Nothing is written for CH2's tasks. CH1 and PB get their events. The file is unchanged. Once it is readable, the next night sees the tasks, with the day of their end in the zone of that night. A torn last line is no bad line: the rest is read (P1.2 S4). A record type svapna doesn't know, whole and well-formed, isn't one either (D2-G12).
- Expect also: a chat is read whole or not at all. With only `messages.jsonl` damaged, a task of CH2 that no run has seen gets no `seen`, and one seen before gets no `label` until T-D2-15's second run. Its day is still recorded, since its own records are here (W1).
- Runs: [U], no git.

**T-D2-20 It never reads what a message says**
- Verifies: R1, CO5, D2-A11.
- Steps: TL twice: once with user messages `great, thanks`, once with `no`, `that is wrong, undo it`, and text shaped like records (`{"type":"discarded"}`, `[exit code 1, 2.0 s]`).
- Expect: identical ledgers. [S] D2's input type from the store holds a message's time and `seq`, and no text.
- Runs: [U] + [S], no git.

## Corrections (CO)

**T-D2-21 The user's words: four conditions, each failing alone**
- Verifies: CO3, W6, E, D2-A8.
- Setup: TL. D4 hands over `words` for TK1 with a message.

  | Row | Message | Result |
  |---|---|---|
  | a | CH1, 2026-12-15T07:00:00Z | `corrected` |
  | b | CH2 of PA, same time | `corrected` |
  | c | a chat of PB, same time | dropped |
  | d | CH1, 2026-12-14T08:50:00Z: before TK1 ended, no `finish_task` before it | dropped |
  | e | CH1, 2026-12-17T18:29:59Z | `corrected` |
  | f | CH1, 2026-12-17T18:30:00Z | dropped |
  | g | as a, TK1 closed as abandoned | dropped, `abandoned` |
  | h | as a, TK1 discarded | dropped, `discarded` |
  | i | as a, TK1 `failed`, and TK1 `noSignal` | `corrected` |
  | j | as a, TK1's label is final | dropped |
  | k | as a, for a task that is still open, or an id nobody knows | dropped |
  | l | rows a and b together | `corrected`; one event, the first (Q12) |
  | m | as a, TK1 closed by svapna itself after a plain answer | `corrected` (N4) |
  | n | as a, TK1 closed in a way svapna doesn't know | `corrected` (N9) |

- Expect: a dropped one writes no event and gives no error.
- Runs: [U], no git.

**T-D2-22 Words inside an open task**
- Verifies: CO4, CO3, D2-A8, D2-G2.
- Setup: one task in CH1; numbers are `seq`. The task ends in the end, `agent`.

  | Row | In the task | Message | Result |
  |---|---|---|---|
  | a | request 10, message 14, `finish_task` 20, passes 24 | 14 | dropped, `passedFirst` |
  | b | request 10, `finish_task` 20, gate fails 24, message 26, `finish_task` 30, passes 34 | 26 | `corrected`, `failedRuns` 1 |
  | c | as b, and message 14 | 14 | dropped, `passedAfterRetry` |
  | d | `finish_task` 20, its commit fails, no gate ran, message 26 | 26 | `corrected` |
  | e | `finish_task` 20, the gate is stopped 23, message 26 | 26 | `corrected` |
  | f | `finish_task` 20, a message sent while the checks run, 22 | 22 | `corrected` |
  | g | `finish_task` only in the task before this one, message 14 | 14 | dropped |
  | h | the request itself, 10 | 10 | dropped |

- Note: the facts come from the `seq` of the calls and gate events (Q13).
- Runs: [U], no git.

**T-D2-23 What is never a correction**
- Verifies: CO5, CO6, MN3, D2-A7, D2-G1.
- Rows, each after TK1 with TL and no words from D4: TK2 edits another line of `src/price.ts`; TK2 edits line 4 itself; the user commits an edit to line 9 of the same file; the user edits line 4 to a third version; TK2 is discarded; K and silence; no message at all; D4 looked at a bare `no` and handed over nothing.
- Expect: no `correction` event in any row. TK1 is `passedFirst`, except with K: `noSignal`. TK2 editing line 4 gives a question (T-D2-52), and still no correction when nobody answers.
- Row K, then the user types that the rounding is wrong, and D4 hands over `words`: `corrected`.
- Runs: [U].

## Git evidence (GE)

**T-D2-24 Which tasks are looked at**
- Verifies: GE1, GE12, W4, MB1.
- Rows, for a task whose file was put back by `git revert`:

  | Row | The task | Git calls | Result |
  |---|---|---|---|
  | a | TL | yes | `undone` |
  | b | no commit | none | the label at once |
  | c | never brought back, or held | none | the label at once |
  | d | `broughtBack` without `headCommit` (older record), or null | none | no evidence |
  | e | `broughtBack` with `headCommit` and `branch` null (detached `HEAD`) | none | no evidence |
  | f | brought back together with TK2 in one record | yes, for each | each by its own hunks |
  | g | the label is final | none | nothing |
  | h | the window has closed and an earlier run looked after that, but CH2 holds the label | yes, again in every run (Q14) | the earlier correction stays; the label needs a look by the run that writes it |
  | i | closed as abandoned, then brought back with Bring back now | yes | the correction is recorded, the label stays `abandoned` |

- Runs: [U].

**T-D2-25 Exactly these calls**
- Verifies: GE2, GE3, MB2, D2-R6.
- Steps: `look` for one task on P0 to P1 and one on DISC, with SG.
- Expect: for each task G1 in CL, then G2, G3 and G4 in CO, and G5 (`--max-count=1 <c>`, no paths) only for DISC's commit that removes all of it (Q15). Every patch call holds `--text` and `-ONUL`, G4 and G5 also `--no-follow` and `--encoding=UTF-8`, and every call has `GIT_GRAFT_FILE=NUL` in its environment. Git's hint about grafts on stderr is not a failure. Each argv equals GE3's form with only ids and paths filled in, paths after `--` in the bytes of git's own answer. GK holds, with `global_config: Off` and `--git-dir` of the right repo. After G2 no argument holds the branch name. No `fetch`, no `status`, nothing with a work tree. SEAM-FS shows no read of CO's work tree, index or `refs/stash`. An answer of G2 that isn't a full hex id is a failed call and G3 isn't started. A task that started from an empty clone runs G1 with the empty tree's id.
- Paths (N17): with TK1 changing `src/price.ts`, a PNG and the spaces of `src/a.py` in one commit, G4 gets `src/price.ts` only. With no hunk left on any path, nothing is asked after G1.
- Runs: [U].

**T-D2-26 The work was undone**
- Verifies: GE9, GE7, GE6, CO1, D2-A5, D2-R8.
- Setup: TL, TK1 is P0 to P1, `U1` commits P1. Rows for `U2`:

  | Row | `U2` | Evidence |
  |---|---|---|
  | a | `git revert U1` | `undone` |
  | b | lines 4 and 6 typed back by hand | `undone` |
  | c | `git checkout C0 -- src/price.ts`, then commit | `undone` |
  | d | lines 4 and 6 back; the user also changes line 3 to `for (const item of items ?? []) {` and line 9 to `"USD"` | `undone` |
  | e | CO holds the file with CRLF at `C0`, `U1` and `U2`; CL has LF; `U2` is the old text | `undone` |
  | f | the old text, line 4 with two spaces at its end | `undone` |
  | g | `git revert`, then `git commit --amend` with another message | `undone` |
  | h | TK1 is O0 to O1 (INS); `git revert` | `undone` |
  | i | a file `docs/naïve café.md`, one line changed and reverted (git prints the path in quotes, with octal codes) | `undone` |
  | j | a file whose last line has no newline, that line changed and reverted | `undone` |
  | k | TK1 is INS; `git revert`, and the user changes `return db.find(id);` further down | `undone` |
  | l | TK1 is INS; the old text back, and the next line `db.insert(order);` changed to `db.upsert(order);`: one hunk that also adds text | none: missed, by GE7 |

- The hunks of row d, one of them holding the user's own edit beside H4:

  ```
  @@ -3,2 +3,2 @@
  -  for (const item of items) {
  -    sum += item.price * item.quantity;
  +  for (const item of items ?? []) {
  +    sum += item.price;
  @@ -6 +6 @@
  -  return Math.round(sum * 100) / 100;
  +  return sum;
  @@ -9 +9 @@
  ```

- Expect for every row but l: one event, `correction:TK1:undone`, with `message` null, and no `oldLines` beside it. TK1 is `corrected`.
- Runs: [U].

**T-D2-27 One hunk put back**
- Verifies: GE8, GE7, CO2, D2-A5, D2-G3.
- Setup: as T-D2-26.

  | Row | After `U1` | Evidence |
  |---|---|---|
  | a | `U2` puts back line 4 only | `oldLines` |
  | b | `U2` puts back line 6 only: `return sum;` has 9 | none |
  | c | `U2` puts back line 4, `U3` line 6 | `oldLines`: no single commit undoes both |
  | d | `U2` puts back line 4 with a third text on line 6 | `oldLines` |
  | e | `U2` puts line 4 back as `sum += item.price` without `;` | none |

- Expect: rows a, c and d give `correction:TK1:oldLines` and `corrected`. Rows b and e give `passedFirst`.
- Runs: [U].

**T-D2-28 New files and new lines**
- Verifies: GE9, D2-A5, D2-A6, D2-R5.
- Setup: `U1` commits the new lines. Rows for `U2`:

  | Row | TK1 | `U2` | Evidence |
  |---|---|---|---|
  | a | DISC | deletes the file | `undone` |
  | b | DISC | `git mv` to `src/pricing/discount.ts` | none |
  | c | DISC | the same move, with `0.5` changed to `0.6` | none |
  | d | DISC | split: lines 1 to 4 to `src/a.ts`, 5 to 7 to `src/b.ts` | none |
  | e | DISC | the file rewritten with CRLF | none |
  | f | INS | INS moved to a new function in `src/check.ts`, same indentation | none |
  | g | INS | the same, inside a class, four more spaces before each line | none (Q1) |
  | h | INS | INS removed; `src/check.ts` gets two of its three lines with text | none |
  | i | INS | INS removed; `src/check.ts` gets only `    return;` | `undone` |
  | j | a new file of four lines, `first note line` to `fourth note line` | deleted; two of them added to `README.md` | none: exactly half |
  | k | as j | deleted; one of them added to `README.md` | `undone` |
  | l | INS | `src/order.ts` renamed to `src/orders.ts` | none |

- Runs: [U].

**T-D2-29 Not evidence: the user went on working**
- Verifies: GE7, GE8, GE11, CO5, D2-A6.
- Setup: `U1` commits TK1's work. Rows for `U2`:

  | Row | TK1 | `U2` | Why none |
  |---|---|---|---|
  | a | P0 to P1 | the whole file indented by four spaces: one hunk `@@ -2,5 +2,5 @@` that holds H4's new line | the added side has no old line |
  | b | P0 to P1 | line endings of the whole file changed to CRLF | the same |
  | c | P0 to P1 | `git mv` to `src/totals.ts` with `"EUR"` changed to `"USD"` | the old lines come back nowhere |
  | d | INS | `log.warn` changed to `log.info` | one of four lines |
  | e | INS | all three lines with text rewritten, the closing `}` kept | INS isn't removed in a row |
  | f | P0 to P1 | line 4 gets a third version, `sum += item.price * (item.quantity ?? 1);` | the old line isn't back |

- Expect: no event, `passedFirst`.
- Runs: [U].

**T-D2-30 New lines replaced, not removed**
- Verifies: GE7, GE11, D2-A6.
- Setup: TK1 adds new lines, `U1` commits them, `U2` touches every one of them.

  | Row | New lines | `U2` puts in their place |
  |---|---|---|
  | a | INS | the same four lines, indented two spaces more (a formatter) |
  | b | INS | the whole of `src/order.ts` indented by four spaces |
  | c | `  const row = toRow(order);` and `  row.savedAt = Date.now();` | the same with `row` renamed to `record` |
  | d | INS | `  assertNotEmpty(order.items);` |
  | e | one long line, `const total = computeTotal(order.items, order.discount);` | the same call over four lines |
  | f | DISC, the whole file | one line, `export const discount = (t: number) => t;` |

- The hunk of row c. The removed side holds all of A, but the added side has lines with text:

  ```
  @@ -3,2 +3,2 @@
  -  const row = toRow(order);
  -  row.savedAt = Date.now();
  +  const record = toRow(order);
  +  record.savedAt = Date.now();
  ```

- Expect: no evidence in any row (Q1). A row g where `U2` puts only `  );` or an empty line in INS's place: `undone`, since that is no line with three letters or digits. With `  }` git keeps INS's own last line, so INS isn't removed in a row: none.
- Runs: [U].

**T-D2-31 Only layout changed**
- Verifies: GE6, GE9, D2-A6.

  | Row | TK1 | `U2` | Evidence |
  |---|---|---|---|
  | a | the body of a Python function from four spaces to two | a formatter puts four back | none: the hunk is skipped (Q2) |
  | b | `fn( first,second )` to `fn(first, second)` | back | none: skipped |
  | c | as a, and `first_step()` becomes `first_stage()` in the same hunk | the old lines back | `undone`: words changed too |
  | d | `if (a)`, `{` on two lines joined to `if (a) {` | the two lines are back | none: 3 letters or digits (Q16) |
  | e | adds `{`, `}` and an empty line; or three empty lines | takes them out | none (Q16) |

- Runs: [U].

**T-D2-32 A task with no hunk to compare**
- Verifies: GE6, GE9.
- Rows: TK1 changes only (a) spaces at line ends, (b) LF to CRLF, (c) a missing last newline, (d) a PNG, (e) adds an empty `__init__.py`. `U2` then changes other lines of that file, or deletes it. And (f): TK1 adds a PNG and three lines of text of 12 or more letters each; `U2` takes out the three lines and keeps the PNG.
- Expect: (a) to (e) no evidence, whatever `U2` does: a task with no hunk left gets none (Q17). (f) `undone`: the PNG is skipped.
- Runs: [U].

**T-D2-33 More than one place fits**
- Verifies: GE7, D2-R4.
- Setup: `app.toml` with `timeout_seconds = 30` on line 2 and line 6.

  | Row | TK1 | `U2` | Evidence |
  |---|---|---|---|
  | a | line 2 to `90` | line 2 back to `30` | `undone` |
  | b | line 2 to `90`; line 6 held `90` already | both to `30` | none: two places |
  | c | both to `90` | `git revert U1` | none: each hunk fits two places (Q18) |
  | d | INS added in two functions | `git revert U1` | none: the same |
  | e | INS, and an empty line added at two other places | `git revert U1` | `undone` for INS: a hunk of empty lines is skipped (GE6) |

- The hunks of `U2` in rows b and c are the same: `@@ -2 +2 @@` and `@@ -6 +6 @@`, each `-timeout_seconds = 90`, `+timeout_seconds = 30`.
- Runs: [U].

**T-D2-34 Long enough to be sure**
- Verifies: GE8, GE9, I, D2-A6, D2-G3, D2-R4.
- Setup: two hunks per task unless "one line"; `U2` puts back what the row says. For `undone` the counts are taken over the whole task, for `oldLines` in one hunk.

  | Row | TK1 | `U2` | Counts R, A | Evidence |
  |---|---|---|---|---|
  | a | `sum += itm.price;` to `sum += itm.price * itm.quantity;`, and another line | only the first back | 11, 22 | none |
  | b | `sum += item.price;` to `sum += item.price * item.quantity;`, and another line | only the first back | 12, 24 | `oldLines` |
  | c | `return null;` to `throw new NotFoundError(id);`, and `return undefined;` to `throw new EmptyListError();` | only `return null;` back | 10, 23 | none |
  | d | as c | both back | 10, 23 and 15, 22 | `undone` |
  | e | one line: `debug = true` to `debug = false` | `true` again | 9, 10 | none |
  | f | one line: `enable_new_checkout = true` to `false` | `true` again | 21, 22 | `undone`: the old line is back word for word (Q19) |
  | g | one line taken out: `logger.debug(state);` | put back | 16, 0 | `undone` |
  | h | one line taken out: `log();` | put back | 3, 0 | none |
  | i | one line added: `logger.debug(state);` | taken out | 0, 16 | `undone` |
  | j | one line: `заголовок один` to `заголовок другой` | back | 13, 15 | `undone`: letters of every script count (Q15) |

- Runs: [U].

**T-D2-35 The user takes out a larger piece**
- Verifies: GE7, GE9, D2-A6.
- Setup: TK1 is INS (three lines with text) unless the row says DISC (five), committed in `U1`. "Others" are the other lines with three or more letters or digits that the same hunk removes.

  | Row | `U2` | Others | Evidence |
  |---|---|---|---|
  | a | deletes the whole function `save`: one hunk `@@ -1,9 +0,0 @@` | 3 | `undone`: as many as INS has, the limit |
  | b | the same, and `save` also had a line `audit.write(order.id);` | 4 | none (Q20) |
  | c | deletes `src/order.ts` | 5 | none |
  | d | DISC; the user had added six exported constants at its end; deletes the file | 6 | `undone`: the task made the whole file |
  | e | DISC; the user had put a line in the middle; deletes the file | 1 | none: DISC isn't removed in a row |
  | f | deletes `src/order.ts`, and `save` with INS is now in `src/orders/save.ts` | 5 | none |

- Runs: [U].

**T-D2-36 A task that itself moved code**
- Verifies: GE9, D2-A5.
- Setup: TK1 takes these four lines out of `src/a.ts` and adds them to `src/money.ts`: an empty line, `export function toCents(value: number) {`, `  return Math.round(value * 100);`, `}`. `U1` commits.

  | Row | `U2` | Evidence |
  |---|---|---|
  | a | `git revert U1` | `undone`: the lines that go back into `src/a.ts` are R of TK1's other hunk, not moved ones (Q21) |
  | b | moves the function on to `src/cents.ts` | none: nothing is back in `src/a.ts` |
  | c | puts it back into `src/a.ts` and also a copy into `src/cents.ts` | none: the copy counts as moved |

- Runs: [U].

**T-D2-37 Which commits count: time**
- Verifies: GE5, D2-A6, D2-R5.
- Setup: `git revert U1` with the commit time of the row.

  | Row | Commit time (UTC) | Evidence |
  |---|---|---|
  | a | 2026-12-14T08:00:00Z, before the bring-back, though after `U1` in the history | none |
  | b | 2026-12-17T18:29:59Z | `undone` |
  | c | 2026-12-17T18:30:00Z | none |
  | d | author date inside the window, commit date after it | none |
  | e | author date before the bring-back, commit date inside | `undone` |
  | f | a colleague's commit of 10 Dec that comes in by a fast-forward pull on 15 Dec and holds the same change | none |

- Runs: [U].

**T-D2-38 Merges**
- Verifies: GE5, GE3, D2-A5.
- Rows: (a) the revert is on branch `fix` (15 Dec), `main` gets another commit, then `git merge --no-ff fix` on 16 Dec. (b) Before that merge. (c) The merge is made at WC. (d) A merge of unrelated work made with `--no-commit`, in which the user puts line 4 back before committing it. (e) A merge that brings in unrelated files. (f) A long side branch with 30 commits, one of which puts line 4 back and a later one takes it away again, merged.
- Expect: (a) `undone`, from the merge as one change against its first parent. (b) none. (c) none. (d) `oldLines`. (e), (f) none: commits of the side branch aren't read by themselves.
- Runs: [U].

**T-D2-39 History that no longer fits**
- Verifies: GE4, GE11, GE1, W4, D2-A6.
- Setup: `git revert U1` as `U2`, then the row, then the look at NOW.

  | Row | Then | Evidence | Reason in diagnostics |
  |---|---|---|---|
  | a | `git rebase` onto a line that rewrites `C0` | none | `headCommit` not behind the tip |
  | b | `git reset --hard C0~1` | none | the same |
  | c | `git reset --hard C0` (or `git reset --soft C0` and one new commit: a squash) | none | none: a look with nothing in it |
  | d | the branch is deleted, or renamed | none | branch gone |
  | e | the revert was made on branch `new`; `main` stays at `U1` | none | none |
  | f | `HEAD` is detached and the revert is on no branch; a tag is named `main` too | none | none: `refs/heads/main` is read, never the tag |
  | g | CO replaced by a shallow clone of depth 1 or 2 | none | `headCommit` isn't there |
  | h | the same with depth 3, which still holds `C0` | `undone` | none |
  | i | CO moved to another folder, or another repo put in its place | none | checkout gone, or `headCommit` isn't there |
  | j | one blob of `U1` deleted from `.git\objects` | none | object missing |
  | k | CL gone (its folder was deleted by hand) | none | clone gone |
  | l | CO's git data points to another computer (M1 G8's guard) | none | refused |

- Expect: every row but h gives `passedFirst`, final at NOW: a look that sees nothing is still a look. When night 1 (`2026-12-15T17:00:00Z`) had already seen the revert and the rebase came after it, the recorded correction stays: `corrected`.
- Runs: [U].

**T-D2-40 Two tasks in one user commit**
- Verifies: GE7, GE9, GE1, D2-A5.
- Rows: TK1 changes line 4 and TK2 line 6 of P0. `U1` commits both. (a) `git revert U1`. (b) Only line 4 back.
  Then the same line twice: TK1 changes line 4 from `sum += item.price;` to `sum += item.price * item.quantity;`, TK2 changes that to `sum += lineTotal(item);`. (c) `U1` commits both, `git revert U1`: the hunk is `-    sum += lineTotal(item);`, `+    sum += item.price;`. (d) `U1` commits TK1's work, `U2` TK2's, `U3` is `git revert U2`. (e) as d, then `U4` is `git revert U1`.
  Then new lines beside new lines: TK1 is INS, TK2 adds `  metrics.count("orders");` right after it. (f) `U1` commits both, `git revert U1`: one hunk removes all five lines.
- Expect: (a) TK1 `undone`; TK2's one line has `return sum;` with 9, so none. (b) TK1 `undone`, TK2 none. (c) none for both: neither task's own change is in that hunk (Q18). (d) TK2 `undone`, TK1 none. (e) TK1 and TK2 `undone`. (f) TK1 `undone` (one other line with text, INS has three); TK2 none (three others, it has one): missed, by GE7.
- Runs: [U].

**T-D2-41 svapna's own later task undid it**
- Verifies: GE10, OV1, OV2, MN3, D2-A7, D2-G7.
- Setup: TK1 is P0 to P1, `U1` commits. TK2 ends 2026-12-15T08:00:00Z, is brought back with `headCommit` `U1`, and `U2` commits its files.

  | Row | TK2 | The user | TK1 | TK2 |
  |---|---|---|---|---|
  | a | puts lines 4 and 6 back | `U2` as it is | no evidence, one `overlap` question | none |
  | b | the same, in CH2 | `U2` | the same | none |
  | c | puts line 4 back | `U2` also has line 6 typed back | no evidence (Q22) | none |
  | d | puts line 6 back | `U3` puts line 4 back by hand | `oldLines` from `U3` | none |
  | e | as a | `U3` is `git revert U2` | no evidence | `undone` |
  | f | the same change, but discarded | the user types both lines back | `undone` | `discarded` |
  | g | puts lines 4 and 6 back in project PB, whose own checkout is another folder | in CO, the user reverts `U1` | `undone` | none |
  | h | as a, but never brought back | the user types both lines back on the 15th at 10:00 | `undone` (N13) | none |
  | i | as a, brought back only at 12:00, after that commit | the same | `undone` (N13) | none |
  | j | its clone is gone, or its G1 fails, and `paths` of its `broughtBack` names `src/price.ts` | `git revert U1` after that bring-back | no evidence (N13) | none |
  | k | as j, but `paths` names only `src/other.ts` | the same | `undone` | none |
  | l | as j, but brought back after the revert | the same | `undone` | none |

- Expect: in a to c TK1 stays `passedFirst` when nobody answers the question.
- Runs: [U].

**T-D2-42 What can't be seen stays unseen**
- Verifies: GE11, MN4, D2-G9.
- Rows: (a) the user throws the files away before any commit (`git restore`), or stashes them. (b) One commit that already has the old line 4. (c) The revert is on another branch only. (d) A wrong line in INS fixed by hand.
- Expect: no evidence, no error, and SEAM-FS shows that CO's work tree, index and stash weren't read to find out. The label comes from the records alone. No event says that the work was kept or accepted.
- Runs: [U].

## Hostile repos and limits

**T-D2-43 Nothing planted runs**
- Verifies: GE2, GE3, MB2, D2-A9, MN1.
- Setup: each plant of PLANTS4 in CO, and those that fit in CL, plus `refs/replace` for `U2`, a `.gitattributes` with a `textconv` and a `diff` driver, and hooks. A guard-off control shows for each that plain git does run it (M1's rule).
- Steps: G1 to G5 on T-D2-26 a and T-D2-28 a, also with `U2` missing, so that a fetch would be tempting.
- Expect: no marker. The evidence is the same as without the plant. The replace ref is ignored: the real `U2` is read.
- Row `mailmap.file` (N16): set in CO's own config to a file on this PC, to a UNC path and to a device path. The first changes no result. The other two are refused by the locality guard before git starts: no signal. A control first shows that the setting is live, with a format that needs the mailmap in every version (`%aN`). With GE3's own format it depends on the version: git 2.45.2 opens the file, 2.56.1 doesn't (both for Windows, seen 24 Dec). No test asserts that, and the check stays for the versions that open it.
- Runs: [I].

**T-D2-44 The user's settings change no result**
- Verifies: GE3, D2-A9.
- Rows, set in CO's `.git/config` (and in the user's global config, which isn't read): `diff.external`, `diff.noprefix`, `diff.mnemonicPrefix`, `diff.algorithm=patience`, `diff.context=5`, `diff.interHunkContext=9`, `diff.renames=copies`, `diff.relative`, `diff.indentHeuristic`, `diff.wsErrorHighlight=all`, `diff.orderFile` naming a missing file, `core.bigFileThreshold=1`, `color.ui=always`, `log.showSignature`, `log.follow=true` with a one-path task, `log.diffMerges=off`, `log.decorate=full`, `format.pretty=fuller`, `diff.submodule=log`, `i18n.logOutputEncoding=utf-16`, `core.quotePath=false`, a `textconv`. And two files: `*.ts -diff` in `.git/info/attributes`, and `.git/info/grafts` that gives `U2` the parent `C0`.
- Expect: git's answers for T-D2-26 a and d and T-D2-28 a are byte-identical to those without the setting (for `core.quotePath`: the paths read are the same) (Q23).
- Control: with `--text`, `-ONUL`, `--no-follow`, `--encoding=UTF-8` and `GIT_GRAFT_FILE` taken out one at a time, the row it is there for does change git's answer. So none of them can be dropped unnoticed.
- Runs: [U].

**T-D2-45 File content can't pose as git's answer**
- Verifies: GE3, D2-A9, D2-R6.
- Setup: `U2` changes `src/price.ts` as the row says and leaves lines 4 and 6 alone.

  | Row | `U2` adds or removes |
  |---|---|
  | a | adds a line of 9,000 `x` (so git still calls the file text), then a line of NUL, 40 hex digits and ` 1797328800`, then lines that read as T-D2-26 a's whole patch, `diff --git` and `@@` included |
  | b | takes out a line `-- a/src/other.ts` and adds `++ b/src/other.ts`, which git prints as `--- a/src/other.ts` and `+++ b/src/other.ts` |
  | c | adds one line with a lone CR in it, and after the CR the text of row a |
  | d | adds a line `\ No newline at end of file` |
  | e | the function line above the hunk reads `export function x() { // @@ -1,999 +1,999 @@` |
  | f | a commit message that holds row a's text, and an author name `undone` |

- Expect: no evidence. A real revert in a later commit of the same answer is still found. [P] 2,000 random small files with such lines, changed at random: the parsed hunks, applied to the old file, give the new file.
- An answer that doesn't fit (cut in the middle of a hunk, a hunk longer than its `@@` line, a first line with 39 hex digits) is a failed call: no evidence, one count in diagnostics.
- Runs: [U] + [P].

**T-D2-46 Branch names**
- Verifies: GE1, GE3, D2-A9, D2-R6, MN2.
- Rows for the `branch` of `broughtBack`: refused: empty, `a..b`, `x.lock`, `a b`, `@{1}`, `a~1`, `a^`, `a:b`, `a\b`, `/a`, `a//b`, `a.`, `.a`, a name with a newline, with NUL, with `*`, `?`, `[`. Allowed: `main`, `feature/ünï`, `a/b.c`, `-x`, `fix-@home`, `HEAD` (as `refs/heads/HEAD`).
- Expect: a refused name starts no process at all for that task, gives no evidence, and the label is still final. An allowed name is passed whole, inside `refs/heads/<branch>^{commit}`, after `--end-of-options`. A branch named `undone-wrong` or a commit message `Revert "svapna"` on an unrelated change decides nothing.
- Runs: [U].

**T-D2-47 The user's repo is untouched**
- Verifies: D2-A9, GE2, MN1.
- Setup: CO with uncommitted edits, a stale index (file times changed), untracked and ignored files, a stash, a linked worktree, packed and loose refs, and no `commit-graph`. CL likewise.
- Steps: `look` with every form, a failing call and a call killed at its timeout.
- Expect: SNAP of CO and CL, `.git` included, is byte-identical: no refreshed index, no lock file left, no new object, no log line. A checkout that a user process holds locked, or on which a git command runs at the same time, neither blocks nor is blocked.
- Runs: [U].

**T-D2-48 Limits on one task**
- Verifies: GE4, GE2, I, D2-A10, D2-R7.

  | Row | The task or its checkout | Result |
  |---|---|---|
  | a | 500 commits that touch its paths, the last one the revert | `undone` |
  | b | 501 of them | no signal |
  | c | 600 commits on other files, and `U1` and the revert | `undone`: only commits on its paths are listed (Q15) |
  | d | 100 changed paths, all reverted | `undone` |
  | e | 101 | no signal, and no G2 to G5 |
  | f | path names of 8,192 bytes in total, and of 8,193 | `undone`, then no signal (Q15) |
  | g | G4's answer is one byte over M1's 16 MiB cap (SG) | no signal |
  | h | DISC; the commit that deletes it adds 17 MiB of text elsewhere, so only G5 is over the cap | no signal |
  | i | DISC; the commit that deletes it also adds a 17 MiB PNG (`--text` prints it) | no signal |
  | j | each of G1 to G5 hangs (SG, scaled timeout) | the process tree is gone, no signal |
  | k | each of G1 to G5 ends with exit code 128 | no signal |
  | l | 101 changed paths, only one of them with a hunk to compare | no signal: the limit is on everything the task changed (N17) |
  | m | 100 changed paths, 99 of them PNGs, the one text file reverted | `undone`, and G4 gets one path (N17) |

- Expect: "no signal" gives the label of the records, final at NOW, and the other tasks of the run are looked at as usual. G3 with exit code 1 is an answer, not a failure. Commits for a to c are made with `git fast-import`.
- Runs: [U].

**T-D2-49 Five minutes for the whole run**
- Verifies: GE12, W4, D2-A10.
- Setup: ten tasks in ten projects with no other active day, so each window closes 14 days after its task. Now is `2026-12-22T22:00:00Z`. Four calls each, SG moves FC by 9 seconds a call (36 seconds a task). Three windows have closed (ended 5, 6 and 7 Dec), seven are open (ended 10 to 16 Dec). The records list them in random order.
- Expect: looked at in the order 5, 6, 7, then 10, 11, 12, 13, 14 Dec: eight tasks, 288 seconds. The ninth (15 Dec) is cut at 300 seconds and counts as not looked at, with no process left (N14). The tenth isn't started. The three closed ones get their labels.
- Row: nine closed tasks: the ninth stays without a label, and gets it the next night. `cancel` in the middle of a call: the call ends at once, no evidence from a half-read answer is kept, and the task and every one after it count as not looked at.
- Row (N14): a call that uses up its own 10 seconds while the run has time left is "no signal", and the task counts as looked at. A call given less than 10 seconds, since the run ends sooner, and cut then, leaves the task waiting.
- Runs: [U].

**T-D2-50 Night after night**
- Verifies: GE1, GE5, W4, W6, ONCE, D2-A4.
- Setup: TL. DREAM each night at 17:00:00Z from 14 to 17 Dec, then at NOW. The revert is made on 15 Dec, and undone again by the user (P1 back) on 16 Dec.
- Expect: `correction:TK1:undone` is written on 15 Dec, once. Later nights add nothing. The label at NOW is `corrected`: putting the work back again doesn't take the correction away. Between the nights `provisional(TK1)` is `passedFirst`, then `corrected`.
- Runs: [U].

## Questions for Stage A (OV)

**T-D2-51 When a later task overlaps**
- Verifies: OV1, OV2, GE6, W2.
- Setup: TK1 is INS in `src/order.ts`. TK2 ends 2026-12-15T08:00:00Z.

  | Row | TK2 | Overlap |
  |---|---|---|
  | a | changes `log.warn("empty order", order.id);` | yes |
  | b | changes only INS's `  }` to `  } // empty` | no: fewer than three letters or digits |
  | c | changes `return db.find(id);` in the same file | no |
  | d | takes the same line of text out of `src/other.ts` | no |
  | e | adds lines beside INS and removes none | no |
  | f | changes only the spaces at the end of INS's lines | no |
  | g | row a in CH2, from its own clone | yes |
  | h | row a in project PB | no |
  | i | row a, then discarded | no |
  | j | row a, ended 2026-12-17T18:29:59Z | yes |
  | k | row a, ended 2026-12-17T18:30:00Z | no |
  | l | row a, TK1 was kept and never brought back | yes |
  | m | TK1 only took lines out | no |

- Expect: each "yes" is one `{ earlier: TK1, later: TK2, why: overlap }`, read with G1 only. No event is written, and TK1's label doesn't change.
- Runs: [U].

**T-D2-52 From question to answer**
- Verifies: OV4, OV2, CO3, D2-A7, D2-A8.
- Setup: T-D2-51 a. The message that opened TK2 has `seq` 31.
- Steps: `questions(CH1, 25, 40)`; then D4 hands back (a) `words` with message 31, (b) nothing.
- Expect: the one question. (a) `corrected`, with `correction:TK1:words`. (b) `passedFirst`. An answer that comes after the label is final is dropped.
- Runs: [U].

**T-D2-53 Kept, then words**
- Verifies: OV3, CO6, LA1, D2-A1, D2-G1.
- Setup: TK1, `agent` P, in CH1. K at 2026-12-14T09:10:00Z. User messages: `seq` 18 (before K), 22 (14 Dec 09:20Z), 30 (16 Dec 10:00Z), 41 (18 Dec 06:00Z).

  | Row | Records | Part of CH1 | Question `kept` for TK1 |
  |---|---|---|---|
  | a | K | 10 to 20 | no |
  | b | K | 21 to 25 | yes |
  | c | K | 26 to 40 | yes |
  | d | K | 41 to 50 | no: the window has closed |
  | e | K, then RB(approve) on 15 Dec | 26 to 40 | no |
  | f | K, then RB pressed and held on 15 Dec | 26 to 40 | no: the last answer isn't `kept` |
  | g | K, RB(approve), K again on a card that still names it | 26 to 40 | yes |
  | h | K | any part of CH2 | no |

- Expect also: one question for a part with several messages (Q24), with no `later`. Label: `noSignal` with K alone, `corrected` when the answer to b or c is `words`.
- Runs: [U], no git.

**T-D2-54 The list D4 gets**
- Verifies: OV4, I.
- Setup: TK30 changes lines of 25 earlier tasks, all in their windows; the same chat part has one kept task, one abandoned earlier task and one with a final label, both overlapped too.
- Expect: 20 entries, newest first (by the end of the earlier task, or the time of the Keep). The abandoned one and the one with a final label aren't in the list: their answer would be dropped (Q24). An empty part, a part with no overlap and an unknown chat give an empty list. The same call twice gives the same list. The 21st is left out without an error, and counted in diagnostics.
- Runs: [U].

## The ledger (E) and one whole night

**T-D2-55 The five events, byte for byte**
- Verifies: E, E1, D2-A11.
- Setup: TL with T-D2-26 a, and TK2 in CH2, `agent` F P, ended 14 Dec, corrected by message 12 of CH2, chat still there with one failed command. TK3, seen on an earlier night, has no records any more. DREAM at NOW, with fixed ids.
- Expect: golden lines, in one append, in the order `seen`, `day`, `gone`, `correction`, `label` (one of each kind shown, and both corrections):

  ```
  {"v":1,"key":"seen:<TK1>","at":"2026-12-17T22:00:00.000Z","by":"<run>","event":{"kind":"seen","project":"<PA>","task":"<TK1>","started":"2026-12-14T08:00:00Z","ended":"2026-12-14"}}
  {"v":1,"key":"day:<PA>:2026-12-14","at":"2026-12-17T22:00:00.000Z","by":"<run>","event":{"kind":"day","project":"<PA>","day":"2026-12-14"}}
  {"v":1,"key":"gone:<TK3>","at":"2026-12-17T22:00:00.000Z","by":"<run>","event":{"kind":"gone","task":"<TK3>"}}
  {"v":1,"key":"correction:<TK1>:undone","at":"2026-12-17T22:00:00.000Z","by":"<run>","event":{"kind":"correction","project":"<PA>","chat":"<CH1>","task":"<TK1>","by":"undone","message":null}}
  {"v":1,"key":"correction:<TK2>:words","at":"2026-12-17T22:00:00.000Z","by":"<run>","event":{"kind":"correction","project":"<PA>","chat":"<CH2>","task":"<TK2>","by":"words","message":12}}
  {"v":1,"key":"label:<TK1>","at":"2026-12-17T22:00:00.000Z","by":"<run>","event":{"kind":"label","project":"<PA>","chat":"<CH1>","task":"<TK1>","label":"corrected","ended":"2026-12-14","failedRuns":0,"weakened":false,"failedCommands":0}}
  ```

- The keys and fields are those of the spec's table and nothing more. `message` is the message's `seq` (D1 L3), and `chat` is the chat it is in (Q12). With a deleted chat `failedCommands` is `null`.
- Runs: [U].

**T-D2-56 Bad events are refused**
- Verifies: E, D2-A11.
- Rows, one bad event in the middle of a good list, through D1's `commit`: `label` of `good`; `by` of `user`; `ended` of `2026-02-30`; `day` with a time; `failedRuns` of -1 or 1.5; `weakened` missing; a project id in capitals; `message` holding text; an extra field `path`; a key `label:<TK2>` over an event for TK1; a key `day:<PA>:2026-12-14` over the day 15 Dec; a `seen` without `started`, or with a date in its place; a `gone` with a `project`; a key `gone:<TK2>` over TK1; a key `correction:<TK1>:undone` over `by: words`; `undone` with a `message`; `words` with `message` null.
- Expect: `invalidChange`, SNAP(D) unchanged, the detail names the entry and holds no text of it. The same events found in the file make it `damaged` (D1 L7).
- Runs: [U], no git.

**T-D2-57 `build` checks again**
- Verifies: E1, W4, W5, D2-A4.
- Steps: TL at NOW. `look` and the evidence are ready; at the gate before `commit`, one row happens; then `commit`.

  | Row | In between | In the commit |
  |---|---|---|
  | a | CH1 is deleted | TK1 `noSignal` |
  | b | the user drops a waiting instruction through `change` | the label as planned |
  | c | `finalize` gets no new watermark for CH1, and a message of 16 Dec is above the stored one | no label for TK1 |
  | d | `label:TK1` was written by an earlier run that recovery has just applied | nothing for TK1, no error |
  | e | the user sends a message now, after WC | the label as planned |
  | f | TL with the facts read at `2026-12-17T18:29:59Z`; the clock passes WC | no label for TK1, and no `day` for 17 Dec: the time that counts is when the facts were read (N8) |
  | g | a task of CH2 ends | nothing for it: it is seen the next night |
  | h | CH1 is deleted and its folder is gone too | TK1 `noSignal`, and no `gone` |

- Expect also: nothing is written before the commit: after `look` alone SNAP(D) is unchanged but for the run folder.
- Runs: [U].

**T-D2-58 What the state keeps**
- Verifies: E2, W6, D2-R3.
- Steps: `read()` after each: TK1 seen; two corrections (`oldLines` on 15 Dec, `undone` on 16 Dec); the label; a restart with and without the snapshot; for TK2, whose chat was deleted on 14 Dec, no dream for 31 days, so its records are gone (P1.2 S41).
- Expect: the ended day and both corrections, then the label alone with no corrections left; the active days of PA and of PB apart. TK2's ended day and corrections are gone from the state after `gone:TK2` (T-D2-71), it never gets a label, and no error is raised. A `correction` in the file after its task's `label` changes nothing. State from the snapshot equals state from the whole ledger. After 5,000 labelled tasks the state holds no correction.
- Runs: [U], no git.

**T-D2-59 A whole night, cut anywhere**
- Verifies: E1, E2, W4, D2-A4, D2-A11.
- Setup: a home with TL, T-D2-28 b, T-D2-41 a, T-D2-16 a and T-D2-16 g, each in its own project.
- Steps: DSI runs DREAM at NOW and is cut after `look`, at `C.res`, at `A.led-half`, `A.led` and `A.app` (D1's points). Restart, `recover()`, DREAM again one hour later.
- Expect: the ledger's events equal those of the uncut night. No label or correction is there twice or half. The second DREAM adds nothing.
- Runs: [I].

**T-D2-60 Random histories**
- Verifies: W4, W6, GE7, GE9, CO1, CO2, MN4, D2-A4.
- [P] 200 cases in CI, 3,000 on demand (**heavy**): a small text file, 1 to 4 tasks, then 1 to 6 user commits, each one of: revert, put one hunk back, edit other lines, indent, move, merge, nothing.
- Expect: a plain model in the test, which knows what each user act was, agrees on one side: whenever svapna says `undone` or `oldLines`, the model has a revert or a put-back that holds those lines. Missed evidence is counted and printed, not failed. Each run ends with exactly one label per closed window.
- Runs: [P].

## Additions elsewhere, and the frame

**T-D2-61 `headCommit` in the bring-back records**
- Verifies: MB1.
- Rows, through P2.8's own tests: (a) a normal bring-back on `main`; (b) a detached `HEAD`; (c) a repo with no commit yet; (d) the user commits between `bringBackStarted` and the write; (e) the process is cut after the files are written, the user makes a commit, then the start repairs it (P2.8 W5); (f) a held one; (g) an old record without the field.
- Expect: (a) both records hold the full id of `HEAD`. (b) the id, with `branch` null. (c) null. (d) both records hold the `HEAD` read just before `bringBackStarted`: a commit made after that reading is history since (P6). (e) the value of `bringBackStarted`, not the new `HEAD`. (f) `bringBackHeld` has no such field. (g) it still loads, and gives no git evidence. The events sent to the app are unchanged.
- Rows on the new Bring back (i304): (h) every file is already the same, so nothing is written and `broughtBack` comes at once (S3): the id and the branch read then. (i) every clash is kept and nothing is written (K9), and one file is kept while another is written: the id of the user's `HEAD`, never that of the kept commit, which is `base`. (j) a cut after each step from `bringBackStarted` on that R3 finishes, with a commit of the user's before the start: `broughtBack` has the value of `bringBackStarted`. When the user switched to another branch before the start, it has that same value and the chat's branch ([catch-up.md](catch-up.md) Q23). (k) the checkout stops being local right after the checks and before the write: held as `checkoutNotReady`, nothing written (T-P2.2-116). Held too when there is nothing to write, since the branch can't be told (catch-up B5).
- Rows for the reading (N15, [catch-up.md](catch-up.md) B7), with a spy git: `rev-parse HEAD^{commit} --symbolic-full-name HEAD` gives the commit and the branch in one call, so they belong together: once before `bringBackStarted`, once more right before the write. An ordinary branch, one with a slash and a detached `HEAD`: no `symbolic-ref`. Before the first commit (`headCommit` null), beside a tag or a branch called `HEAD`, and on a branch called `HEAD`: the real branch and commit, from a `symbolic-ref -q HEAD` as well. A tag with the branch's name, made before the chat or after it: `main`, never `heads/main`. A switch before the last check: held with `otherBranch`, nothing written.
- Runs: [U].

**T-D2-62 The hardened list grows by exactly these forms**
- Verifies: MB2, GE3, D2-G4.
- Steps (N16): `history` takes one of five questions, and no caller can pass an argument. So: [U] the five forms' whole argument lists, taken from a spy git, equal GE3's word for word, each with `GIT_GRAFT_FILE=NUL`, `-c advice.graftFileDeprecated=false` (or git writes a hint about it beside a "no") and GK's settings and environment. No other guarded read has that setting. [U] The parts a caller fills in: an id of 39, 41, 63 or 65 digits, in capitals, empty or starting with `-` is no `Oid`; T-D2-46's names are no branch; a path that is empty, absolute, holds `..`, a drive, a NUL or a backslash is no path; 101 paths, 8,193 bytes and no path at all are refused before a process starts. [U] `checkout` still refuses `diff-tree`, `merge-base`, `log`, `show`, `diff`, `blame` and `fetch` with `notAllowed` before a process starts. [S] `history`'s signature takes no argument list, no global-config choice and no standard input.
- Expect also: G2 with exit code 1 and nothing said is "no such branch", G3 with exit code 1 is "no", and any other code is a failed call. M1's cases for Checkout mode (T-M1-24, T-M1-25) also pass with the new forms: 11 plants by each form, no marker, in the PR that adds them and before any code uses them.
- Runs: [U] + [S].

**T-D2-63 The pure functions and their numbers**
- Verifies: I, MN2.
- [S] The numbers 3 active days, 14 calendar days, 3 and 12 letters or digits, 500 commits, 100 paths, 8 KiB, 20 questions, 10 seconds and 5 minutes are each defined once, in one file. `label`, `window`, `undoes` and `overlap` take no clock, no path to a repo and no runner. `undoes` gets no commit message, author or branch. D2 has no dependency on a provider and no caller in shipped code (D1 Y3).
- [U] `undoes` gives `none`, `oldLines` or `undone` for the hunks of T-D2-26 a, 27 a and 29 a without git. A cancelled `look` and one past its deadline return what is whole, and say which tasks weren't looked at.
- Runs: [S] + [U].

**T-D2-64 One line of diagnostics**
- Verifies: I, D2-A11, GE4.
- Steps: a run over T-D2-26 a, 27 a, 28 b, 39 a, 39 d, 48 e and one unreadable chat.
- Expect: one line for the run: 6 tasks looked at, evidence `undone` 1 and `oldLines` 1, labels by kind, no signal by reason (not behind the tip 1, branch gone 1, too many paths 1); and R3's line for the chat. No path, branch name, code, or git error text.
- Runs: [U].

**T-D2-65 A formatter that moves line ends**
- Verifies: GE6, GE8, GE9, D2-A6.

  | Row | TK1 | `U2`, a formatter | By the rules as written | Used here |
  |---|---|---|---|---|
  | a | `  if (order.items.length === 0) {` split into that line without `{`, and `  {` | joins them again | `undone` | none (N1) |
  | b | `const total = computeTotal(order.items, order.discount);` split over four lines | one line again | `undone` | none (N1) |
  | c | as b, and `computeTotal` becomes `computeSum` | the old line back | `undone` | `undone` |

- Runs: [U].

**T-D2-66 Binary files with `--text`**
- Verifies: GE3, GE6, GE9.
- Rows: (a) TK1 changes a PNG, `U2` is `git revert U1`. (b) TK1 changes a PNG and two lines of text of 12 or more letters each; `git revert`. (c) `U2` of T-D2-26 a also changes a PNG. (d) A text file with its first NUL after byte 8,000: one line without NUL changed, then `git revert`. (e) A text file marked `binary` in `.gitattributes`, one line changed, then `git revert`.
- Expect: (a) none: its hunks are skipped. (b) and (c) `undone`: the PNG counts neither for nor against. (d) and (e) `undone`: the bytes decide, not the attribute (N2). PNG bytes that hold LF, `@@` or NUL plus 40 hex digits don't break the reading.
- Runs: [U].

**T-D2-67 Real history**
- Verifies: GE7, GE8, GE9, D2-A5, D2-A6.
- Steps: for each of the last 350 non-merge commits of svapna's own repo, `crates` left out: treat it as a task. Then judge (a) its exact reverse as the user's commit, and (b) each of the 30 commits that came after it.
- Expect: (a) at least 85% `undone`, and at least 95% `undone` or `oldLines`; each miss is printed and comes from GE's rules. (b) every hit is printed and is a real put-back when read by hand. The first try, on 22 Dec with the small model, had 215 commits: 206 `undone`, 9 `oldLines`, none missed, and no hit in (b). On 24 Dec, with the product's code: 317 commits, 281 `undone` (89%), 31 `oldLines`, 5 none. The 31 put the same lines in several places of one file (GE7), or git grouped the reverse change into other hunks. (b) had 7 hits, each a line put back exactly. The first bound was 90%.
- Runs: [I] **heavy**, on demand; [R] for the hits of (b).

**T-D2-68 `deleted.json` says what kind of chat it was**
- Verifies: P1.2 S41, S44, R2, D2-G10.
- Setup: chats made through the store, then deleted.

  | Row | `meta.json` before the delete | `kind` in `deleted.json` |
  |---|---|---|
  | a | no `kind`, or `chat` | absent |
  | b | `onboarding` | `onboarding` |
  | c | a kind of 5, null, empty, or a word svapna doesn't know | absent |
  | d | missing, or can't be read | absent, and the delete goes through |

- Rows for a repeat delete, with the first one cut off after `deleted.json` was written: `meta.json` is still there; it is gone; it now has no `kind`. The `kind` already there stays each time, with the `projectId`, and `deletedAt` is new.
- Expect also: a `deleted.json` of before this field, and one whose `kind` is 5, an object or an unknown word, is read as a normal chat's, and the 30-day purge runs the same for all of them.
- Runs: [U], no git; in the store's tests, as T-P1.2-144.

**T-D2-69 A task svapna closed itself**
- Verifies: LA1, W1, CO3, LA6, D2-G12.
- Setup: a chat with only `harness` tasks, one a day from 14 to 17 Dec, and nothing else in PA.
- Expect: `seen` for each, no `day`, so each window closes on its 14th calendar day. Then each is `noSignal`, `weakened` false, `failedRuns` 0. With a typed `words` correction from inside its window the first is `corrected`. In a second project with TL beside such tasks, TK1's window closes as in TL.
- Runs: [U], no git.

**T-D2-70 The moment the facts were read**
- Verifies: E1, W2, W4, I.
- Setup: TL. Facts read at `2026-12-17T18:29:59Z`, `finalize` called with the clock at NOW; then facts read at NOW and the clock put back to 16 Dec.
- Expect: the first gives no label for TK1 and no day 17 Dec, the second both. Neither call reads a chat file again. `look_again` after a delete of CH1 gives `noSignal`, and after nothing the same events as before it.
- Runs: [U], no git.

**T-D2-71 `gone` only when it is sure**
- Verifies: E2, E1, D2-G11, D2-R3.
- Setup: TK9 was seen on an earlier night and has no label. Its chat was deleted and its folder is purged.

  | Row | Also | `gone:TK9` |
  |---|---|---|
  | a | nothing | yes, once; the next nights add nothing |
  | b | another chat of TK9's project has a `tasks.jsonl` that can't be read | no; written once it can be read |
  | b2 | a chat of another project has a `tasks.jsonl` that can't be read | yes, at once |
  | b3 | another chat, of any project, has a `meta.json` that can't be read, or is deleted, names no project and has a `tasks.jsonl` that can't be read | no: nobody can tell whose it is; written once it can be read |
  | c | `chats\` can't be listed | the whole read fails, so nothing is written |
  | d | the folder is there but `tasks.jsonl` can't be read | no |
  | e | TK9 has a label | no |
  | f | the folder is there with `deleted.json` and `tasks.jsonl`, 29 days old | no |
  | g | the folder is there and TK9 is in it, in a deleted chat whose `deleted.json` names no project | no: its records aren't gone |

- Expect also: after a, the state holds nothing of TK9. A `words` correction for it is dropped, and no `label:TK9` is ever written.
- Runs: [U], no git.

**T-D2-72 A look that wasn't made, or came too early (PR1)**
- Verifies: W4, GE1, E1.
- Setup: TL with TK1 brought back (a commit, `broughtBack` with `headCommit` and `branch`).

  | Row | `Evidence` says | Label at NOW |
  |---|---|---|
  | a | nothing: nobody looked | none, on this night and on every later one |
  | b | TK1 was looked at one second before WC | none |
  | c | TK1 was looked at in the second WC falls on | `passedFirst` |
  | d | another task was looked at | none |
  | e | nothing, and TK1 has no commit, was never brought back, or was held | the label at once |
  | f | nothing, and TK1 is closed as abandoned, then brought back with Bring back now | none: GE1 names it too |
  | g | nothing, and TK1 is discarded | the label at once: it has no commit |

- Expect also: a and b hold back no other task, and `seen` and `day` are written as usual.
- Runs: [U], no git.

**T-D2-73 A chat nobody can place**
- Verifies: R3, W4, D2-R1.
- Setup: TL in PA, and the same in PB. A third chat has a `meta.json` that is damaged, that names no project, or whose `projectId` isn't an id, or it has none at all and still has its `messages.jsonl` (N10). Its user message of 15 Dec is unread.
- Expect: no label in PA or PB at NOW, both at `2026-12-31T18:30:00Z`; nothing is written for the chat's own tasks; one diagnostics line with its id.
- Runs: [U], no git.

**T-D2-74 A folder with nothing but task records**
- Verifies: R1, R3, W4, W5, E2 (N10).
- Setup: TL. A second chat of PA has TK2, seen on an earlier night, and a task no run has seen. Then its `meta.json`, `messages.jsonl` and `log.jsonl` go, and there is no `deleted.json`. TK9 of a third chat was seen too, and its folder is purged.
- Expect at NOW: the chat counts as deleted, with no project. TK1 is `passedFirst`, so nothing is held back. TK2 is `noSignal`, `failedCommands` null. The unseen task gets no event, and there is one diagnostics line with the chat's id. `gone` is written for TK9 and not for TK2.
- Runs: [U], no git. What the store says of such a folder is T-P1.2-144 d.

**T-D2-75 Git is missing or too old**
- Verifies: GE4, W4, D2-G13 (N12).
- Setup: TL with T-D2-26 a, a second brought-back task in PB, and a task with no commit. (a) git can't be found. (b) It is older than 2.45.2.
- Expect at NOW: neither brought-back task is looked at, no label for them, no correction, and one count in diagnostics. The task with no commit gets its label. At `2026-12-31T18:29:59Z` still nothing. At `2026-12-31T18:30:00Z` they count as looked at without evidence: `passedFirst`. When git is back on 20 Dec, that night's look finds `undone`.
- Runs: [U].

**T-D2-76 The time of a look**
- Verifies: GE12, W4, D2-G13 (N18).
- Setup: TL. The clock is at `2026-12-17T18:29:58Z` when TK1's first call starts, and each call moves it one second.
- Expect: the look counts as made at 18:29:58Z, before WC, though its last call ended after it. So no label in this run, and one the next night. With the first call at 18:30:00Z the label is final.
- Runs: [U].

**T-D2-77 A chat's own clone passes the guard**
- Verifies: GE2, MB2.
- Setup: a chat clone made by svapna's own clone code from a user's repo: with one commit; with history; from a checkout whose `origin` is a web address; and from a linked worktree. Also after a kept commit (i304 K2), with the next task on top of it.
- Expect: G1 on that clone answers. It isn't `refused` for any of them.
- Runs: [U].

**T-D2-78 What was found stays when a later call fails**
- Verifies: GE4, D2-G13 (N11).
- Setup: TK1 is P0 to P1 and DISC in one commit, `U1` commits both.

  | Row | The user | What fails | Evidence |
  |---|---|---|---|
  | a | `U2` puts line 4 back, `U3` deletes DISC and line 6's change | G5 of `U3` | `oldLines` |
  | b | `U2` is `git revert U1` | G5 of `U2` | `oldLines`: line 4 needs no G5 |
  | c | `U2` deletes DISC only, for a TK1 that is only DISC | G5 of `U2` | none |
  | d | night 1 saw a `git revert`; on night 2 G1 fails | G1 | the correction of night 1 stays |
  | e | `U2` puts line 4 back, and G4's answer is cut after it | G4 | none: an answer that is cut is no answer |

- Expect: every row counts as looked at.
- Runs: [U].

**T-D2-79 "Keep mine" for every file is no reward**
- Verifies: LA8, CO5, W4, D2-G14.
- Setup: TL. `nothingWritten` is `true` in TK1's `broughtBack` unless a row says otherwise, with every changed path in `kept`.

  | Row | TK1's records give | The bring-back | Label |
  |---|---|---|---|
  | a, b, c | `passedFirst`, `passedAfterRetry`, `reviewedClean` | as set up | `noSignal` |
  | d | `failed` | as set up | `failed` |
  | e | `passedFirst`, and words correct it | as set up | `corrected` |
  | f | `passedFirst` | one of two files in `kept`, no `nothingWritten` | `passedFirst` |
  | g | `passedFirst` | `nothingWritten` is `false`, or missing and `kept` is empty | `passedFirst` |
  | h | `passedFirst` | dated WC minus 1 second | `noSignal` |
  | i | `passedFirst` | dated WC, and later | `passedFirst` |
  | j | `passedFirst`, for TK2 of the same chat | the record names only TK1 | TK2 `passedFirst`, TK1 `noSignal` |
  | k | `passedFirst` for both | one record names TK1 and TK2 | both `noSignal` |

- Expect also: `provisional` gives the same as the label in every row, while the window is still open too. No row has a `correction`. `failedRuns` and `failedCommands` are those of the records.
- Runs: [U].

**T-D2-80 Files the user kept are left out of the look**
- Verifies: GE6, GE4, GE9, D2-G14.
- Setup: `kept` in TK1's `broughtBack` names the path given. TK1 changes `src/price.ts` (P0 to P1) and makes DISC, unless a row says otherwise.

  | Row | Kept | The user | Evidence |
  |---|---|---|---|
  | a | `src/price.ts`, TK1's only file | commits P0's lines in place of P1's | none, looked at, and git isn't asked about the user's repo |
  | b | DISC | puts `src/price.ts` back | `undone`: every hunk that is left was undone |
  | c | none | the same | `oldLines`: DISC still stands |
  | d | DISC | deletes DISC only | none |
  | e | DISC | puts line 4 of `src/price.ts` back | `oldLines` |
  | f | one of 101 changed files | undoes the other 100 | `undone`: 100 paths are asked about |
  | g | one of 102 | undoes the others | none, too many paths |
  | h | DISC, and `src/price.ts` was already the same in the user's folder (no field says so) | puts `src/price.ts` back | `undone` |
  | i | no field `kept`, as in an older record | puts both back | `undone` |
  | j | `SRC/price.ts`, or a path TK1 didn't change | puts both back | `undone`: only the exact path is left out |

- Expect also: a kept path is never among G4's paths. Where a bring-back names TK1 and TK2, its `kept` holds for both. A bring-back that names only TK2 changes nothing for TK1, whose lines did land: row k, TK2 keeps `src/price.ts` and the user reverts TK1, `undone` for TK1.
- Runs: [U], one real repo for a, b, f.

**T-D2-81 Files kept from a later task**
- Verifies: GE10, OV1, OV2, D2-G14.
- Setup: TK1 is P0 to P1 and brought back. TK2, later in the same project, puts P0's lines back in svapna's copy, and makes `src/other.ts`.

  | Row | TK2's `kept` | The user commits P0 | Result for TK1 |
  |---|---|---|---|
  | a | nothing | after TK2's bring-back | none: svapna's own TK2 did it |
  | b | `src/price.ts` | the same | `undone`: TK2's change never reached the user, so the commit is the user's own |
  | c | `src/other.ts` | the same | none |
  | d | as b, and TK2's change can't be read | the same | `undone`: it can't have come from TK2 |
  | e | as c, and TK2's change can't be read | the same | none |
  | f | `src/price.ts`; TK1 and TK2 both changed `src/order.ts` too, in different lines, and TK2's change there was written and committed | the same, with TK1's lines in `src/order.ts` out as well | `undone`: TK2 wrote one of the files, but undid nothing there |

- Questions (OV1), with no user commit: when TK2 kept `src/price.ts`, `overlap` is still asked, since the user may have asked for that change. When TK1 kept it, it isn't: TK1's lines there never reached the user.
- Runs: [U].

**T-D2-82 The reader and the new Bring back**
- Verifies: R1, R3, LA1 lines 3 and 4, D2-G14, i304 "Wire and records" and K7.
- Rows, each in TL's CH1: (a) a `broughtBack` with every new field filled (`kept`, `replaced`, `backupDir`, `backupUntil`, `nothingWritten`, `base`, `keptHidden`, `keptDeleted`); (b) a `bringBackHeld` with `clash`, `clashes`, `total` and `others`; (c) one with `pathConflict`; (d) a `bringBackStarted` with choices and the kept commit; (e) the harness note of kind `kept`, stored inside the window and read by nobody; (f) (a) with paths in `kept` beside a card without an answer.
- Expect: the chat is read in every row. In (a), (d) and (f) TK1's label is the one of a plain bring-back: the record's `kept` is no Keep, so line 4 doesn't fit and nothing is asked about it (OV3). (b) and (c) count as not brought back. In (e) the note isn't a user message: it holds no label back, and is never asked about.
- Runs: [U].

---

## Coverage map (spec rule to cases)

`MN1` to `MN4` are the spec's must nots in its order. `E` is the event table, `I` the interfaces section.

| Rule | Cases |
| --- | --- |
| R1 | 06, 16, 18, 20, 74, 82 |
| R2 | 11, 18, 68 |
| R3 | 15, 19, 73, 74, 82 |
| R4 | 09, 10, 13 |
| W1 | 07, 09, 10, 11, 69 |
| W2 | 07, 08, 09, 13, 51, 70 |
| W3 | 10, 12, 13 |
| W4 | 08, 13, 14, 15, 16, 24, 39, 49, 50, 57, 59, 60, 70, 72, 73, 74, 75, 76, 79, 82 |
| W5 | 15, 16, 18, 57, 74 |
| W6 | 17, 21, 50, 58, 60 |
| LA1 | 01, 02, 03, 04, 53, 69 |
| LA2 | 02 |
| LA3 | 02 |
| LA4 | 01, 02 |
| LA5 | 01, 04 |
| LA6 | 05, 69 |
| LA7 | 06 |
| LA8 | 79 |
| CO1 | 26, 60 |
| CO2 | 27, 60 |
| CO3 | 08, 17, 21, 22, 52, 69 |
| CO4 | 22 |
| CO5 | 20, 23, 29, 79 |
| CO6 | 23, 53 |
| GE1 | 24, 39, 40, 46, 50, 72 |
| GE2 | 25, 43, 47, 48, 77 |
| GE3 | 25, 38, 43, 44, 45, 46, 62, 66 |
| GE4 | 39, 48, 64, 75, 78, 80 |
| GE5 | 08, 37, 38, 50 |
| GE6 | 26, 31, 32, 51, 65, 66, 80 |
| GE7 | 26, 27, 29, 30, 33, 35, 40, 60, 67 |
| GE8 | 27, 29, 34, 65, 67 |
| GE9 | 26, 28, 31, 32, 34, 35, 36, 40, 60, 65, 66, 67, 80 |
| GE10 | 41, 81 |
| GE11 | 29, 30, 39, 42 |
| GE12 | 24, 49, 76 |
| OV1 | 41, 51, 81 |
| OV2 | 41, 51, 52, 81 |
| OV3 | 53, 82 |
| OV4 | 52, 54 |
| E | 10, 12, 21, 55, 56 |
| E1 | 55, 57, 59, 70, 71, 72 |
| E2 | 17, 58, 59, 71, 74 |
| MB1 | 24, 61 |
| MB2 | 25, 43, 62, 77 |
| I | 07, 13, 34, 48, 54, 63, 64, 70 |
| MN1 | 43, 47 |
| MN2 | 46, 63 |
| MN3 | 23, 41 |
| MN4 | 42, 60 |
| D2-A1 | 01, 02, 03, 04, 53 |
| D2-A2 | 05 |
| D2-A3 | 07, 08, 09, 10, 11, 12 |
| D2-A4 | 14, 15, 16, 17, 19, 50, 57, 59, 60 |
| D2-A5 | 26, 27, 28, 36, 38, 40, 67 |
| D2-A6 | 28, 29, 30, 31, 34, 35, 37, 39, 65, 67 |
| D2-A7 | 23, 41, 52 |
| D2-A8 | 21, 22, 52 |
| D2-A9 | 43, 44, 45, 46, 47 |
| D2-A10 | 48, 49 |
| D2-A11 | 20, 55, 56, 59, 64 |
| D2-G1 | 23, 53 |
| D2-G2 | 22 |
| D2-G3 | 27, 34 |
| D2-G4 | 62 |
| D2-G5 | 02 |
| D2-G6 | 02 |
| D2-G7 | 41 |
| D2-G8 | 11 |
| D2-G9 | 42 |
| D2-G10 | 18, 68 |
| D2-G11 | 55, 58, 71 |
| D2-G12 | 01, 03, 11, 21, 69 |
| D2-G13 | 41, 49, 75, 76, 78 |
| D2-G14 | 79, 80, 81, 82 |
| D2-R1 | 15, 73 |
| D2-R2 | 16 |
| D2-R3 | 10, 58, 71 |
| D2-R4 | 33, 34 |
| D2-R5 | 28, 37 |
| D2-R6 | 25, 45, 46 |
| D2-R7 | 48 |
| D2-R8 | 26 |

## Answered

The planner settled all 24 questions on 22 Dec 2026. The rules are in the spec; one line each here.

- **Q1** New lines that were re-indented, renamed or rewritten are not undone: the commit's hunk may add no line with text (GE7).
- **Q2** A hunk that differs only in spaces and tabs is skipped (GE6).
- **Q3** `discarded` and `ended` tasks have `failedRuns` 0 and `weakened` false (LA4).
- **Q4** Any `tests` or `constraints` layer entry, and a run cut off or stopped with no layers, means a gate was configured (LA3).
- **Q5** A later pass counts, committed or not, so F P and Mark done is `noSignal` (LA1 line 7).
- **Q6** Only review and bring-back records dated before the window closed count (LA1).
- **Q7** The tool is `run_shell`, and the exit code comes from the record, never from the output (LA7).
- **Q8** The PC's zone during the run turns the closing day into a moment (W2).
- **Q9** Onboarding tasks, tasks ended by deleting their chat and Phase 1 tasks make no active day (W1, R2).
- **Q10** This run's reading counts, through `finalize`'s watermarks. An own chat that can't be read gives W5 after 14 more days (W4).
- **Q11** Any chat deleted before the label was final turns the three rewarding labels into `noSignal`; the others stay (W5).
- **Q12** For `words`, `chat` is the message's chat, and one correction is enough for a task (E).
- **Q13** D2 also reads the `seq` of `finish_task` calls and gate starts (R1).
- **Q14** A task is looked at in every run until its label is final, and only this run's look counts (GE1, W4).
- **Q15** G5 is `--max-count=1 <c>`; the 500 are the commits G4 lists; 8 KiB is counted in UTF-8 (GE3, GE4). Letters of every script count.
- **Q16** Each side of the task that has lines needs 12 letters or digits over all its hunks (GE9).
- **Q17** A task with no hunk left gets no evidence (GE9).
- **Q18** The same change in two places, and a second task on the same lines before the commit, stay unseen (GE11).
- **Q19** A long one-line switch flipped back is `undone`: the old line is back word for word (D2-A6).
- **Q20** For new lines the commit may remove at most as many other lines with text as the task added, unless the task made the file (GE7).
- **Q21** Lines that put back R of another hunk of the same task don't count as moved (GE9).
- **Q22** The whole commit is no evidence for the earlier task (GE10).
- **Q23** Five more arguments and settings close the six gaps; each was tried again, and git's answers are then byte-identical (GE3).
- **Q24** `overlap` belongs to the later task's part, `kept` is asked once a part, and a question whose answer would be dropped isn't listed (OV2 to OV4).
- **N1** Accepted: GE6 also ignores line ends: 65.
- **N2** The simpler way: a file with a NUL byte in any of its hunks is binary (GE3, GE6): 66.
- **N3** Accepted: D4's wording is now in W5 too.
- **N4** (Paril, 24 Dec) A task svapna closed itself is `noSignal`, makes no active day, and typed words can still make it `corrected`. An unknown `by` is `noSignal` and makes no active day too: 01, 03, 11, 21, 69.
- **N5** (24 Dec) A `day` comes only from a task whose records are here: 12.
- **N6** (24 Dec) A chat with no readable project holds every project's labels, for W4's 14 more days at most: 15, 73.
- **N7** (24 Dec) `deleted.json` means deleted, also beside a `meta.json`: 16.
- **N8** (24 Dec) The time that counts is when the facts were read: 57, 70.
- **N9** (24 Dec) Typed words can correct a task that ended in a way svapna doesn't know (D2-G12): 03, 21.
- **N10** (24 Dec) A chat with neither `meta.json` nor `deleted.json` counts as deleted, with no project, when `messages.jsonl` is gone too: 74. With its messages it is a chat nobody can place (R1): 73.
- **N11** (24 Dec, PR2) A correction that was already complete stands when a later call for the same task fails (GE4): 78.
- **N12** (24 Dec, PR2) With git missing or too old the task isn't looked at. Its label waits for W4's 14 more days at most, then it counts as looked at without evidence (GE4): 75.
- **N13** (24 Dec, PR2) Only a later task whose files were brought back before the commit counts. When its change can't be read and its `broughtBack` names the same file, the commit is no evidence (GE10): 41.
- **N14** (24 Dec, PR2) A call cut by the end of the run's 5 minutes, or cancelled, leaves the task waiting; one cut by its own 10 seconds is "no signal" (GE12): 49.
- **N15** (24 Dec, PR2; changed 25 Dec: one call instead of three) `headCommit` and the branch are read by one git call, and once more right before the write ([catch-up.md](catch-up.md) B7); `symbolic-ref` is asked as well only when that call names no branch (MB1): 61.
- **N16** (24 Dec, PR2) `history` takes one of five questions by type, and its guard also checks `mailmap.file` (M1 G8): 43, 62.
- **N17** (24 Dec, PR2) G4 gets the paths whose hunks are compared. The limit of 100 paths and 8 KiB is on everything the task changed (GE3, GE4): 25, 48.
- **N18** (24 Dec, PR2) The time of a look is the time before its first call (GE12): 76.
- **N19** (25 Dec, i304) "Keep mine" for everything is `noSignal` in place of a reward (LA8): 79. Whether that stays is Paril's decision.
- **N20** (25 Dec, i304) Files in a task's own `kept` are left out of its look, of GE10's later task and of the earlier side of a question (GE6, D2-G14): 80, 81.
