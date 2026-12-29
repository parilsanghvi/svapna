# A finished task that couldn't be brought back says so

29 Dec 2026. Paril chose this on 29 Dec, after the review of [i340](i340-flushed-start.md) found it. A small pull request of its own, right after that one. It adds a case to P2.8 H1 and changes nothing else of it.

## The problem

When a task finishes, svapna brings its changes into the user's folder without a press. If that fails before the first file is written, because the disk is full or a backup or record can't be written, only the daemon's log says so. The task shows no line and no button, and it looks as if everything is done.

## Rules

- **HF1 Held.** When a bring-back that nobody pressed for ends with an error before the folder is touched, the task is held as `applyFailed`, with the paths of its change, or none when git can't say them. The user sees today's line for that reason, with "Bring back now". Nobody pressed when a task closed as done, by itself or by Mark done, and when the start-up repair finishes an answered card. Such a card's failed bring-back was tried again at every start; now it waits for a press, with the answer's consent kept.
- **HF2 A press answers itself.** "Bring back now" and an answer on a card get the error as their answer, as today, and nothing is held.
- **HF3 Not for a damaged or missing private copy.** Those have their own notice, and the button couldn't work.
- **HF4 If the hold can't be stored either,** the log is all there is, as today.
- **HF5 The rest stays.** The task is finished and doesn't run again. The log line stays. A second failure with the same reason and paths stores nothing new (R1.1). A later "Bring back now" that works replaces the line. As behind any held task, the next finished task waits with it (P2.8 B2).

## Acceptance

1. A full backup folder, a start record that can't be stored, and a git call that fails, each at the end of a task: one held line with the button, the folder untouched, the work in the private copy.
2. The same after a restart of the daemon and of the window.
3. "Bring back now" once the cause is gone brings everything in, and while it lasts answers with the error.
4. HF3 for a damaged copy: its notice, no held line.
5. The end-of-task look runs, because this changes what a user sees at the end of a task.

The test cases come from a separate agent before the code, as always.
