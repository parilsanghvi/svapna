# Starting a process inside its job (issue 280): test cases

Test agent, 24 Dec 2026. Written from [i280-process-starts.md](i280-process-starts.md) (PS1 to PS12), issue 280's "Test for the fix" and P2.3 X6 to X11 and J1 to J5, before any changed source was read. Ids PS-T1 to PS-T24. Rows changed or added after reading the code say so.

## Conventions

- **Tags:** [I] integration test in `crates/winsys/tests/i280/`, [U] unit test in `crates/winsys/src/job.rs`, [S] static check of the source text, [OD] on demand (`--ignored`).
- **HELPER** = the second role of the P2.3 launch spy (`crates/winsys/tests/i280/helper.rs`), so no new test program is needed. It either starts children in a loop until it is killed, or acts as a child: it reports its arguments, environment, folder and standard streams, or sleeps, or exits with a given code.
- **SPY** = the P2.3 launch spy, which reports its jobs and every handle it holds.
- **Unique name** = the children run from a copy of the program under a name no other process has. What is left is found, counted and ended by that name only, so another program is never touched.
- **Both starters** = the case runs once through `spawn_in_job` and once through `launch`.
- A child that sleeps ends by itself after 2 minutes, so a failed test leaves nothing for long.

## A killed starter leaves nothing (PS5)

**PS-T1 Kill the starter at random moments, `spawn_in_job`**
- Covers: PS1, PS3, PS5. [I]
- Setup: HELPER starts sleeping children through `spawn_in_job` in a loop, closing each job before the next start, so it is nearly always inside a start.
- Steps: 150 times: start HELPER, wait until it says it has begun its first to fourth start (picked at random), wait a random 0 to 15 ms, end it with `TerminateProcess`. Four at a time. The random seed is printed.
- Expected: within 15 s of the last kill no process with the children's unique name exists. No start had failed before the kill (seen while writing the test: in the moment Windows is ending a process, its next start can still be refused with access denied, and that is no fault), and more starts than kills were begun (the count is printed), so the kills did land in a working loop. The whole case stays well under 60 s.

**PS-T2 The same through `launch`**
- Covers: PS1, PS2, PS3, PS5, P2.3 J3. [I]
- Setup: as PS-T1, but HELPER makes one agent job and starts each child through `launch` with the agent job and a new command job.
- Steps, expected: as PS-T1, 150 kills. With PS-T1 that is 300 kills.

**PS-T3 The test sees the old fault**
- Covers: that PS-T1 and PS-T2 can fail. [I]
- Setup: HELPER's third mode starts children the way svapna did before issue 280: created suspended, put in a kill-on-close job, resumed.
- Steps: as PS-T1, up to 150 kills, stopping early once a child is left behind.
- Expected: at least one process with the children's unique name is still there 3 s after the last kill. The test then ends them by that name and checks that they are gone.

**PS-T4 Many kills**
- Covers: PS5. [I] [OD]
- Steps: PS-T1 and PS-T2 with 1,000 kills each.
- Expected: as PS-T1.

## The jobs (PS1 to PS4)

**PS-T5 In the job from the first instruction**
- Covers: PS1, P2.3 J4. [I] Both starters.
- Setup: SPY with a step that starts a grandchild at once. 20 times.
- Expected: child and grandchild each report that they are in a job, that its innermost job kills on close and that it allows no breakaway.

**PS-T6 The command's job is inside the agent job**
- Covers: PS2, P2.3 J1, J2. [I]
- Setup: one agent job, two sleeping commands started through `launch`, each with its own command job, and a process started through `spawn_in_job` beside them.
- Expected: both commands are in the agent job, the third process is not (P2.3 J5). Closing the first command's job ends the first command and leaves the second running. Closing the agent job ends the second and leaves the third running. If the order were reversed, the second start would be refused, because a job can have only one parent.

**PS-T7 A full job refuses the start and nothing runs**
- Covers: PS4. [U], since only winsys itself can choose the job list of a `JobCommand`.
- Setup: a job limited to one process that already holds one. The start goes through the same creation call with that job in the list. Rows: a. the command's job is full, inside an agent job with room; b. the agent job is full; c. the full job alone; d. (added after reading the code) the full job can't go inside the other job of the list, because the process in it isn't in that one.
- Expected: the caller gets an error: not enough quota in a to c, access denied in d. Straight after it, every process with the child's unique name that is still listed, apart from the one that fills the job, already has an exit code. Within 10 s none of them is listed any more and the job that isn't full is empty; the test looks again every few milliseconds and goes on as soon as that holds. 1 s after the last row none has turned up. Repeating the start 50 times leaves this process's handle count about where it was, and what those starts left ends the same way. The marker file was never written, so the program ran no instruction.
- A listed process that is gone when the test opens it (error 87) counts as ended.
- The process that fills the job may have a console host beside it there, so the test checks that this process is in the job, not how many are.

**PS-T8 Nothing is created suspended or resumed**
- Covers: PS3. [S]
- Expected: no file under `crates/*/src` names `CREATE_SUSPENDED`, `ResumeThread`, `NtResumeProcess` or `AssignProcessToJobObject`, apart from test modules and comments. (`AssignProcessToJobObject` is there because a process joins its job only by being created in it.)

## What a child inherits (PS6)

**PS-T9 Only its three standard handles**
- Covers: PS6, P2.3 X10. [I] Both starters.
- Setup: this process holds, all marked inheritable: a file open for writing, both ends of a pipe, a job, and a process handle. SPY is started with standard input null and output to a pipe.
- Expected: SPY reports no other pipe, no job, no process, and not that file. The control row starts SPY with Rust's own `Command`, and there the file does show up, so the probe can see it.

**PS-T10 Two children at once don't hold each other's pipes**
- Covers: PS6, P2.3 X10. [I]
- Setup: eight threads, each starting a child with all three streams piped, at the same moment, 10 rounds. Every child waits for the end of its standard input, then exits.
- Expected: closing one child's input ends that child while the others still run, and reading its output reaches the end within 5 s.

## `JobCommand` (PS7 to PS11)

**PS-T11 The environment is svapna's own with the changes**
- Covers: PS7. [I]
- Setup: the child writes out its whole environment. The reference is the same child started with Rust's `Command` and the same changes.
- Rows: a. no change; b. `env` of a new name; c. `env` of an existing name in other case (`path` for `Path`); d. `env_remove` in other case; e. `env_remove` then `env`; f. `env` then `env_remove`; g. `envs` with three pairs, two of which differ only by case; h. an empty value; i. a value with `=`, spaces and quotes; j. non-ASCII name and value; k. `env_remove` of a name that isn't set; l. (added after reading the code) two different names that upper-casing whole words makes equal, `SVI_STRASSE` and `SVI_STRAßE`.
- Expected: in every row the child's variables equal the reference's (names compared without regard to case, values exactly). A failure names the variables that differ and never prints a value. In c there is one path variable, holding the new value.

**PS-T12 Null, piped and file streams**
- Covers: PS8, P2.3 X6. [I]
- Rows: a. nothing set: the child's input ends at once, all three streams are the null device, and `stdin`, `stdout`, `stderr` of the `JobChild` are `None`; b. all three piped: 1 MB written to the child comes back on its output, and its error text arrives on the error pipe alone; c. output and error to two files: each holds its own text; d. input from a file: the child reads the file's bytes; e. output and error to one file through a cloned handle: both texts are there.

**PS-T13 The program must be an absolute path to an executable**
- Covers: PS9. [I]
- Setup: a folder holding a copy of HELPER as `tool.exe`, and `tool.bat` and `tool.cmd` that write a marker file. The folder is also first in the command's `PATH` and is the working folder.
- Rows refused with `InvalidInput`: `tool.exe`, `tool`, `.\tool.exe`, `sub\..\tool.exe`, a path with a drive but no root (`E:tool.exe`), a path with a root but no drive (`\folder\tool.exe`), an empty program, `tool.bat` and `tool.cmd` as absolute paths, the same in capitals (`TOOL.BAT`, `tool.Cmd`), the same with the `\\?\` prefix, and with a trailing dot or space (`tool.bat.`, `tool.cmd `), which Windows opens as the same file.
- Expected: `InvalidInput`, no marker file, no process. Control: the absolute path of `tool.exe` runs, also from a folder with spaces and non-ASCII letters.

**PS-T14 A program that isn't there, or isn't a program**
- Covers: PS4, PS9. [I]
- Rows: a. an absolute path to no file: the error kind is `NotFound`; b. an `.exe` holding plain text: an error.
- Expected: an error in both, no process, and the next start works.

**PS-T15 Arguments arrive exactly**
- Covers: PS10. [I]
- Setup: HELPER asks Microsoft's C runtime for its arguments, and Rust's own reader too.
- Rows, each alone, between two plain arguments and as the last one: empty, `a b`, a tab, `a"b`, `"`, `""`, `"a b"`, `a\"b`, `a\\"b`, `C:\x y\`, `C:\x\`, `\`, `\\`, `\\"`, `a\\b`, `\\server\share name\`, non-ASCII (`héllo`, `日本語`, an emoji), `%PATH%`, `!x!`, `^`, `&`, `|`, `<`, `>`, `*`, `?.txt`, `@file`, `--flag=a b`, `'a b'`, a newline, a vertical tab, a leading and a trailing space, and 20,000 characters. Then all of them in one command.
- Expected: both readers return exactly the arguments given, in order, with none added.

**PS-T16 A NUL is refused**
- Covers: PS10. [I]
- Rows: a NUL inside the program, an argument, a variable's name, a variable's value and the working folder.
- Expected: `InvalidInput`, and nothing ran.

**PS-T17 The working folder**
- Covers: PS11. [I]
- Rows: a. a plain folder; b. the same folder with the `\\?\` prefix; c. the same with spaces and non-ASCII letters; d. none given: this process's own folder; e. a folder that isn't there; f. a folder whose name ends in a dot, given with the prefix, while the folder without the dot exists too.
- Expected: a to c: the child reports the folder without a prefix. d: this process's folder. e: an error, nothing ran. f: the same folder as with Rust's own `Command`. (First written as "never the folder without the dot"; Windows itself drops the dot at the start of any program, and PS11 doesn't speak of it.)

## `JobChild` and the job (PS12)

**PS-T18 `id`, `wait` and `try_wait`**
- Covers: PS12. [I]
- Rows: a. `id()` is the pid the child reports; b. exit codes 0, 3, 259 and 0xC0000005 come back from `wait` and from `try_wait`; c. `try_wait` gives nothing while the child runs; d. a second `wait`, and `try_wait` after `wait`, give the same code; e. `wait` on a child that reads its piped input to the end returns, since `wait` closes that input first.
- 259 is the number Windows also uses for "still running", so a child that exits with it must still count as ended.

**PS-T19 `kill`**
- Covers: PS12. [I]
- Rows: a. a sleeping child ends, and `wait` then returns a failure code; b. `kill` on a child that has exited is no error, and its own exit code stays; c. `kill` twice is no error.

**PS-T20 Dropping the child changes nothing, dropping the job ends everything**
- Covers: PS12, P2.3 J3. [I]
- Setup: a sleeping child that has started a sleeping grandchild.
- Expected: after `JobChild` is dropped both still run 500 ms later, and the drop itself took no time to speak of (under 1 s). After the job is dropped both are gone within 5 s.

**PS-T21 `wait_for_exit`**
- Covers: PS12, Z1.2. [I]
- Rows: a. the child exits before the deadline: exited; b. the deadline passes first: timed out, at or after the deadline and within 5 s of it, with the child still running; c. the caller cancels after 200 ms: cancelled, within 5 s, with the child still running; d. the child has already exited: exited at once.

## Callers

**PS-T22 Every git call is as before**
- Covers: "Unchanged". [I]
- Steps: the existing suites that record git's arguments, environment, output, exit code and time limits: `svapna-store` `p1_2` and `i187`, `svapna-agent` `p2_2` and `p2_3`.
- Setup change: their recording git was a `git.cmd` file, which PS9 refuses. A small test-only `git.exe` now stands beside it and runs it with the same arguments, streams, environment and exit code. No expected result changes.

**PS-T23 The earlier job tests, moved**
- Covers: PS1, PS4, Z1.1, Z1.2. [I]
- Steps: T-PERF-11 to 13 run on `JobCommand`. The rows about a failed assign or resume are replaced by PS-T7: those steps no longer exist.

**PS-T24 No other way to start a process**
- Covers: PS1, P2.3 X10. [S]
- Expected: in `crates/*/src`, outside test modules, only the one creation module calls `CreateProcessW` for a child, beside `process.rs`, which starts the daemon itself (P1.1 K21), and no crate but winsys uses Rust's `Command`.

## Not covered

- A power cut or a stop of Windows itself: no process outlives it.
- Microsoft doesn't say what happens if the caller dies inside the creation call. PS-T1, PS-T2 and PS-T4 check it by trying.
