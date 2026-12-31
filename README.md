# svapna

An agentic AI coding harness that dreams at night to improve itself alongside its human.

## Bringing a chat's work back

Each chat on a git repo works in its own copy of the repo under `%USERPROFILE%\svwt\<short chat id>`, on the branch `svapna/<short chat id>`, with one commit per task. svapna writes nothing into your checkout, so you bring a task's work back yourself, in one of two ways. The chat header shows the copy's folder and branch.

- **Fetch and cherry-pick.** In your checkout, fetch the chat's branch from its folder, then cherry-pick each task commit you want:

  ```sh
  git fetch "C:\Users\<you>\svwt\<short chat id>" svapna/<short chat id>
  git cherry-pick <task commit>
  ```

  `git fetch` puts the branch in `FETCH_HEAD` only; no branch or remote is added to your checkout.
- **Apply a patch.** In the chat's folder, write the task commit's diff with `git show --binary <task commit> > task.patch`, then in your checkout run `git apply task.patch` (add `--3way` to merge around your own changes).

Deleting a chat deletes its copy, unless the copy holds a task commit you haven't brought back (matched by patch id against every branch in your checkout) or uncommitted changes; then the folder is kept, the answer says where, and you delete it when you're done.

## Building svapna

svapna is built on Windows. Exact versions are in [docs/versions.md](docs/versions.md).

### Prerequisites

- **Git for Windows**, which also provides the bash the git hooks run under.
- **Visual Studio Build Tools** with the "Desktop development with C++" workload and a Windows SDK.
- **rustup.** `rust-toolchain.toml` pins the Rust toolchain; rustup installs and selects it on the first `cargo` command in the repo.
- **Node.js**, at least the version in `app/package.json` `engines` (CI uses the version in docs/versions.md).
- **pnpm**, the version in `app/package.json` `packageManager`.
- **cargo-deny**, the version in docs/versions.md: `cargo install cargo-deny --version <version> --locked`.
- **Windows PowerShell 5.1**, which ships with Windows.

### Setup

From the repo root:

```sh
git config core.hooksPath .githooks
pnpm --dir app install --frozen-lockfile
```

The first line turns on the git hooks. Every hook and CI step stops with a message naming the tool if one of the prerequisites is missing.

### Build

```sh
pnpm --dir app exec vite build                              # frontend; needed before the Tauri crate compiles
cargo build --workspace --locked                            # daemon, crates and the Tauri app
pnpm --dir app exec tauri build --no-bundle -- --locked     # release app, no installer
pnpm --dir app exec tauri dev                               # run the app against the Vite dev server
```

### Checks

| When | What runs |
| --- | --- |
| Pre-commit (`.githooks/pre-commit`) | `cargo fmt --all --check` on the whole tree; Prettier and ESLint on the staged frontend files |
| Pre-push (`.githooks/pre-push`) | `scripts/ci.ps1 -Mode hook` against the merge base with `origin/prelive`: the checks the changed files need, picked as on a PR, without the app build, `pnpm audit` or `cargo deny`; pushing `main` or `prelive`, or no merge base, runs them all |
| CI (`scripts/ci.ps1`, Windows only) | all of the above on all files, plus `pnpm audit`, the npm licence check, the generated-types freshness check, `cargo deny --locked check`, `tauri build --no-bundle`, and a final clean-tree check |

Run CI locally on a clean checkout with:

```sh
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/ci.ps1
```

TypeScript types generated from Rust by ts-rs live in `app/src/generated/`. Regenerate them with:

```sh
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/gen-types.ps1
```

## Licence

svapna is source-available under the [Functional Source License 1.1 with an Apache 2.0 future licence](LICENSE.md) (`FSL-1.1-ALv2`). You may read, use, change and share it for any purpose except offering a competing commercial product or service. Each version comes under the Apache License 2.0 two years after it was made available.
