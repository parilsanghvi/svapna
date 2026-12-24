# Starting a process inside its job (issue 280)

24 Dec 2026. Paril approved option 1 of [issue 280](https://github.com/parilsanghvi/svapna/issues/280) on 23 Dec: a process is put in its jobs as Windows creates it. It amends P2.3 J1 and perf-speed Z1.1 and leaves every other rule of theirs as it is.

## The problem

svapna started a process suspended, then put it in a kill-on-close job, then resumed it. If svapna was killed between the first two steps, the process stayed behind, suspended, in no job, until the PC restarted.

## Rules

- **PS1 In the job from the start.** Both starters, `launch` (the agent's commands) and `spawn_in_job` (svapna's own git calls), give Windows the list of jobs when they create the process. There is no moment when the process exists outside its jobs.
- **PS2 Order.** For an agent command the list is the agent job, then the command's own job, so the nesting of P2.3 J1 is unchanged. `spawn_in_job` uses one new job.
- **PS3 No suspended state.** The process is not created suspended, and nothing resumes it.
- **PS4 A failed start leaves nothing.** If the process can't be put in a job, the caller gets the error and Windows ends the process before the program runs an instruction. When the caller gets the error the process already has its exit code, but Windows may go on listing it for a moment while it goes away (up to 0.4 s in 13,500 measured starts, most of them on a busy PC).
- **PS5 A killed svapna leaves nothing.** Whenever svapna is killed, at any moment of a start, no process it started is left once its handles are closed.
- **PS6 What a child inherits.** Exactly its three standard handles, for both starters (P2.3 X10 said so for `launch`; `spawn_in_job` now does the same).

## The interface of `spawn_in_job`

Rust's own `Command` can't take a job list in stable Rust, so `svapna_winsys::command` has its own small type.

- **PS7** `JobCommand::new(program)`, with `arg`, `args`, `env`, `envs`, `env_remove`, `current_dir`, `stdin`, `stdout` and `stderr`, all as on `Command`. The child gets svapna's own environment with those changes; variable names match without regard to case, one letter for one letter, as Windows matches them.
- **PS8** `Stdio` is `Null` (the default for all three), `Piped` or `File(File)`.
- **PS9** The program must be an absolute path to an executable. Anything else is refused with `InvalidInput`: a relative path or a bare name (nothing is searched for), and a `.bat` or `.cmd` file (trailing dots and spaces ignored, as Windows ignores them), whose arguments `cmd.exe` would read by other rules. svapna's git is always an absolute path to `git.exe`.
- **PS10** A program built with Microsoft's C runtime reads back exactly the arguments given: empty ones, spaces, tabs, quotes and trailing backslashes included. A NUL in the program, an argument, a variable or the folder is refused with `InvalidInput`.
- **PS11** A working folder in `\\?\` form is given without that prefix when it names the same folder, since Windows doesn't take the prefix there.
- **PS12** `spawn_in_job(&command)` returns `(JobChild, KillOnCloseJob)`. `JobChild` has `id()`, `wait()` (closes standard input first), `try_wait()`, `kill()` (no error for a process that has exited) and the parent's pipe ends in `stdin`, `stdout` and `stderr`. Dropping it neither ends nor waits for the process; dropping the job ends it with everything it started. `wait_for_exit(&child, deadline, cancelled)` works as before (Z1.2).

## Unchanged

P2.3 X6, X7, X9, X11, J2 to J5; P1.2 S33; every git call's arguments and environment; the process-start lock (X10).
