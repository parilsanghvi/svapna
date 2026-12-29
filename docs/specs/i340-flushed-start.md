# A bring-back's start is on disk before the first file (issue 340)

28 Dec 2026. Paril approved the fix with the [V2 polish plan](https://claude.ai/artifact/C1UbzVjnSLMuHxktEKZkrC), call 3 (a). It amends P2.8 W1, R1 step 2 of [i304](i304-bring-back-choices.md) and P1.2 N2 (a line whose write or flush failed may be taken back), and leaves every other rule of theirs as it is.

## The problem

Before svapna writes finished work into the user's folder it stores `bringBackStarted`, but nothing puts that record on the disk before the first file is written. The files are flushed one by one. After a power cut some files can be there and the record not. The next start then finds nothing to repair (W5), and the folder keeps a mix of new and old files.

Two neighbours of it, found in the review of this spec:

- The chat's messages aren't flushed when a task finishes. With the start record on disk and "finished" lost, the finished task could run again.
- When the record that closes a start record is lost and the user has edited one of the files since, the repair undoes the whole change and moves the newer text to the backup folder.

## Rules

- **FS1 On disk first.** Before svapna writes, replaces or deletes the first path in the folder, and before the private copy's branch moves, two things are on disk, in this order: the chat's `messages.jsonl`, then `bringBackStarted` in `tasks.jsonl`.
- **FS2 A failed start.** If the messages or the start record can't be written or flushed, the start record isn't in `tasks.jsonl`, a half-written line of it included. The folder is untouched, the backup folder and svapna's own ref are gone, and the press answers with the error, as R2 says for a failure in step 1. The store says whether taking the line back worked; that is flushed too, and a failed flush there means it didn't.
- **FS3 If the line can't be taken back,** the tasks are held as `applyFailed`, which closes the start record. The press then answers with that hold, not with an error. Only if that record can't be stored either does the press answer with the error, and the backup folder and the ref stay for the next repair. That repair can't know that no file was written: it finishes a press that had no file to write, and else puts the old versions back and saves what the user changed since in `current\`, as W5 does today. No byte is lost.
- **FS4 The same for folder sync.** `append_task_flushed` is shared with `catchUpStarted` (catch-up R1), so a line whose write or flush failed is taken back there too. If it can't be, the `catchUpSkipped` stored next closes it.
- **FS5 The closing record.** The record that closes a start record (`broughtBack` or `bringBackHeld`) is flushed before the backups or svapna's ref go. The repair does the same with the record it stores. If its flush fails, the backups and the ref stay for the next start, and the bring-back is reported as it ended. Events and notes aren't flushed: the next start adds a missing one.

## What svapna must keep doing

- The backups are on disk before the start record, as today.
- When every file is already done, no start record is stored (R1), so nothing is flushed.
- At most three flushes of svapna's records for a bring-back whose start was stored, whatever the number of files.

## How it is proved

A killed process keeps what it wrote in Windows' cache, so a kill test passes without the fix. The tests must see the order of each flush itself: messages, start record, first path in the folder, closing record, backups and ref. Making a flush fail must give FS2, and making the taking back fail too must give FS3. A test seam (feature `test-support`) may report and fail these steps.

## Acceptance

1. FS1 for a change with an added, a modified and a deleted file, and for one where only the private copy's branch moves.
2. FS2 and FS3, then a daemon start after each, also when the user edited a file before that start: the folder is as the user left it, no backup is lost that a record still names, and nothing is shown as brought back. When nothing at all could be stored, FS3's last sentences hold instead.
3. FS5: the order for a success, for a hold and for a repair.
4. FS4 for a catch-up.
5. Issue 341: after a stop between `broughtBack` and the note, the next start stores the note once and drops the ref. T-i304-40 covers it; the test author says whether every row it needs is there, and adds a missing one.
