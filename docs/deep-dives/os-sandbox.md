# Deep dive: OS sandbox (Windows first)

**Status:** investigated on 2026-11-29 and **parked** by Paril. Nothing is adopted. The design discussion, with the Fable reviewer's assessments, is in the OS sandbox deep-dive doc; the three spike reports live outside the repo. This file records the outcome. [architecture.md](../architecture.md) section 8 has the risk this was meant to narrow, and [the Auto mode deep dive](auto-mode.md) has the rules that stay as they are.

**Scope:** an OS-level boundary around every process the agent's run-shell tool starts (test, build, lint and install commands included), so code the agent wrote can't use the user's rights or the network before review.

## Outcome

No tested design meets the pass bar on Windows Home without an always-running SYSTEM service, which v1 rules out. The section 8 risk stays open, and nothing in Auto is relaxed.

Pass bar, fixed before the spikes: Git Bash pipes, `cargo build`, `pnpm install`, and node and python tests against a localhost server all work; DNS is blocked offline; the user's profile and processes are unreadable.

## What the spikes found

All three ran on Paril's PC (Windows 11 Home), throwaway, and everything they added was removed and verified.

| Spike | Design | Result |
| --- | --- | --- |
| 1 | Hidden local users with a write-restricted token and a firewall rule, started through Secondary Logon (`CreateProcessWithLogonW`) | **Fails.** The sandboxed process carries the user's logon SID, so it can read the user's process memory, take the user's token and open the window station. Every fix without elevation failed. Git Bash ("couldn't create signal pipe") and `pnpm install` (store lock) also fail. DNS leaves while offline |
| 2 | Plain AppContainer, one per chat | **Fails.** Every Git Bash (MSYS) program exits 0xC0000142 at start. The node and Python install folders need admin to grant. Isolation is strong otherwise (below) |
| 3 | Plain AppContainer, commands launched without bash | **Fails.** A node child process with piped stdio hangs, so `node --test` hangs; `pnpm install` fails with EPERM on `lstat C:\`. cargo, python and git work |

## Facts worth keeping

- **AppContainer isolation holds** for the user's profile, `.ssh`, browser data, other chats' clones, the user's processes and tokens, the window station, HKCU, Credential Manager, the user's named pipes, and loopback to the user's own servers. Loopback inside one container works. Offline, TCP and DNS are blocked.
- **Cost is negligible:** a container launch with a private desktop and Job takes 27 to 69 ms, and `cmd /c exit 0` is within 1 ms of the unsandboxed time.
- **Deny entries don't bind a container.** A lock must withhold the grant instead. Withholding worked for `.git`, `.git\config` and `.git\hooks`; the container can still create new files directly inside `.git`.
- **Any design that runs as the user leaks DPAPI:** the container decrypted a blob made by the user's session.
- **Some folders grant every app container write** (on Paril's PC: six Adobe CoreSync folders and NVIDIA's Drs folder).
- **Drive roots can't be `lstat`-ed** from a container, which breaks tools that resolve real paths up to the root.
- **The MSVC linker isn't found** inside a container, because the Visual Studio instance store isn't container-readable. Setting `VCINSTALLDIR`, `PATH` and `LIB` fixes it.
- **One custom capability SID** with one read grant per toolchain folder serves every container. Grants are slow on big trees (70 s for the npm folder).

## Decided by Paril

- **No always-running SYSTEM service in v1.**
- **Section 8 no longer says a sandbox closes the Auto risk.** The risk stays open until a sandbox passes its spike.
- **Code that runs elevated on Paril's PC** gets a line-by-line review by Opus at maximum effort before the prompt, and every prompt is announced (see [the development process](../development-process.md)).
- **No partial sandbox in v1** (for example cargo, python and git only): the cover is too narrow for the machinery.
- **The sandbox is parked.** It is picked up again when any of these happens: Git for Windows or node gain AppContainer support, an always-running SYSTEM service becomes acceptable, or v1 ships.
- **The local classifier trial no longer waits for the sandbox** (see [the Auto mode deep dive](auto-mode.md)).
- If the sandbox continues, toolchains in admin-owned folders get a one-time, reviewed admin step that grants read to all app containers, as Git's installer already does. Parked with the rest.

## Settled by the reviewer; Paril moved these to v2 on 29 Nov (#41)

- **Chat clones are made without hardlinks** (`git clone --no-hardlinks`). A local clone otherwise shares object files with the user's checkout, which is shared state whether or not a sandbox exists. It costs disk and clone time.
- **Starting defaults if the work resumes:** one container per chat; one shared capability for toolchain reads, granted once in the background; the `.git` lock by withholding, including `.git` itself; MSVC variables set in the container's environment. The open point is new files directly inside `.git`.
- The hidden-user launcher through Secondary Logon is rejected. LPAC is dropped. The random-label DNS test stays inconclusive. No elevated code is written while the sandbox is parked.
