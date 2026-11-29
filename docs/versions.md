# Pinned versions

Every toolchain, direct dependency and CI action that svapna pins, with where the number came from and when it was checked (P1.0 M12, M12a, C8). Each pin is the latest stable release on the day it was pinned, looked up live, unless the "Why not latest" column says otherwise. Manifests use caret ranges; `Cargo.lock` and `app/pnpm-lock.yaml` hold the exact versions, and CI and the hooks use `--locked` / `--frozen-lockfile`.

## Toolchains

| What | Version | Where pinned | Source | Checked | Why not latest |
| --- | --- | --- | --- | --- | --- |
| Rust (rustc, cargo, rustfmt, clippy) | 1.100.1 | `rust-toolchain.toml` | `rustup check` and https://static.rust-lang.org/dist/channel-rust-stable.toml | 2026-11-28 | |
| Rust edition | 2024 | `Cargo.toml` `[workspace.package]` | default of `cargo new` on Rust 1.100.1 | 2026-11-28 | |
| Node.js | 26.13.1 | `.github/workflows/ci.yml` (`actions/setup-node`); `app/package.json` `engines.node` is `>=24.11.1` | https://nodejs.org/dist/index.json and https://github.com/nodejs/Release `schedule.json`: newest LTS line (26, Lithium) at its latest patch; Node 27 is still alpha | 2026-11-28 | Gap (C23): CI uses 26.13.1, but Paril's PC has 24.11.1 and upgrading needs his OK, so `engines` is a floor of `>=24.11.1` until then. |
| pnpm | 12.23.0 | `app/package.json` `packageManager` | https://registry.npmjs.org/pnpm `dist-tags.latest` | 2026-11-28 | |
| cargo-deny | 0.22.2 | `.github/workflows/ci.yml` (`CARGO_DENY_VERSION`); the release binary `cargo-deny-0.22.2-x86_64-pc-windows-msvc.tar.gz`, SHA-256 `da696b3647f5a661d599807cadb13ed120e56fb421ee3ef113082c274194572c` in `scripts/tool-checksums.txt` (C24.4) | https://crates.io/api/v1/crates/cargo-deny `max_stable_version` (2026-11-28); https://api.github.com/repos/EmbarkStudios/cargo-deny/releases/latest (tag 0.22.2, commit a3bae08d718f3ae263ebaccc58672c1694101819); the checksum from the release asset's `digest` field, matching the release's own `.sha256` asset | 2026-11-29 | |
| GitHub runner image | windows-2025-vs2026 | `.github/workflows/ci.yml` `runs-on` | https://github.com/actions/runner-images README (newest named Windows x64 image) | 2026-11-28 | |

## Rust crates

Licences were checked against the `deny.toml` allow list on the same day, from the crates.io version record.

| Crate | Version | Used by | Source | Checked | Why not latest |
| --- | --- | --- | --- | --- | --- |
| tauri | 2.13.0 | `app/src-tauri` | https://crates.io/api/v1/crates/tauri `max_stable_version` | 2026-11-28 | |
| tauri-build | 2.8.0 | `app/src-tauri` (build) | https://crates.io/api/v1/crates/tauri-build `max_stable_version` | 2026-11-28 | |
| getrandom | 0.4.3 | `svapna-daemon` (handshake token, H2), `svapna-store` (UUIDv7 ids, temp file names, P1.2 D1, S21); licence MIT OR Apache-2.0 | https://crates.io/api/v1/crates/getrandom `max_stable_version` | 2026-11-29 | |
| semver | 1.0.28 | `svapna-protocol` (version rule, C3, L3); licence MIT OR Apache-2.0 | https://crates.io/api/v1/crates/semver `max_stable_version` | 2026-11-29 | |
| serde | 1.0.229 | `svapna-protocol`, `svapna-ipc`, `svapna-store`; licence MIT OR Apache-2.0 | https://crates.io/api/v1/crates/serde `max_stable_version` | 2026-11-29 | |
| serde_json | 1.0.154 | `svapna-protocol`, `svapna-ipc`, `svapna-daemon`, `svapna-store`; licence MIT OR Apache-2.0 | https://crates.io/api/v1/crates/serde_json `max_stable_version` | 2026-11-29 | |
| sha2 | 0.11.2 | `svapna-ipc` (pipe name, S1); licence MIT OR Apache-2.0 | https://crates.io/api/v1/crates/sha2 `max_stable_version` | 2026-11-29 | |
| subtle | 2.6.1 | `svapna-daemon` (constant-time token compare, H3); licence BSD-3-Clause | https://crates.io/api/v1/crates/subtle `max_stable_version` | 2026-11-29 | |
| tokio | 1.54.1 | `svapna-winsys`, `svapna-ipc`, `svapna-daemon`; licence MIT | https://crates.io/api/v1/crates/tokio `max_stable_version` | 2026-11-29 | |
| tracing | 0.1.44 | `svapna-ipc`, `svapna-daemon` (L5), `svapna-store` (P1.2 diagnostics warnings); licence MIT | https://crates.io/api/v1/crates/tracing `max_stable_version` | 2026-11-29 | |
| tracing-subscriber | 0.3.23 | `svapna-daemon` (diagnostics log, K25); licence MIT | https://crates.io/api/v1/crates/tracing-subscriber `max_stable_version` | 2026-11-29 | |
| time | 0.3.55 | `svapna-store` (RFC 3339 timestamps, UTC months, local calendar days, P1.2 S10, S22, U4); licence MIT OR Apache-2.0 | https://crates.io/api/v1/crates/time `max_stable_version` | 2026-11-29 | |
| toml_edit | 0.25.21+spec-1.1.0 | `svapna-store` (`config.toml` that keeps the user's comments and order, P1.2 C4, S13); licence MIT OR Apache-2.0 | https://crates.io/api/v1/crates/toml_edit `max_stable_version` | 2026-11-29 | |
| ts-rs | 12.0.1 | `svapna-protocol` (TypeScript types, P2); licence MIT | https://crates.io/api/v1/crates/ts-rs `max_stable_version` | 2026-11-29 | |
| windows-sys | 0.61.2 | `svapna-winsys` only (K28); licence MIT OR Apache-2.0 | https://crates.io/api/v1/crates/windows-sys `max_stable_version` | 2026-11-29 | |

## npm packages (`app/package.json`)

Source for each: `https://registry.npmjs.org/<package>`, `dist-tags.latest`, with its peer ranges read from the same response.

| Package | Version | Kind | Checked | Why not latest |
| --- | --- | --- | --- | --- |
| react | 19.3.1 | dependency | 2026-11-28 | |
| react-dom | 19.3.1 | dependency | 2026-11-28 | |
| @tauri-apps/cli | 2.13.0 | dev | 2026-11-28 | Published 2026-11-28 15:00 UTC, inside pnpm's 24-hour minimum release age; exact-version exception, see Tracked items |
| @types/react | 19.3.3 | dev | 2026-11-28 | |
| @types/react-dom | 19.3.0 | dev | 2026-11-28 | |
| vite | 8.4.0 | dev | 2026-11-28 | |
| @vitejs/plugin-react | 6.3.0 | dev | 2026-11-28 | |
| vitest | 5.1.2 | dev | 2026-11-28 | |
| typescript | 6.0.3 | dev | 2026-11-28 | Latest is 7.0.2, but typescript-eslint 8.74.0 (latest) declares the peer range `typescript >=4.8.4 <6.1.0`. 6.0.3 is the newest release inside it. |
| eslint | 10.16.0 | dev | 2026-11-28 | |
| @eslint/js | 10.0.1 | dev | 2026-11-28 | |
| typescript-eslint | 8.74.0 | dev | 2026-11-28 | |
| @eslint-community/eslint-plugin-eslint-comments | 4.8.1 | dev | 2026-11-28 | |
| prettier | 3.10.1 | dev | 2026-11-28 | |

## CI actions (`.github/workflows/ci.yml`)

Pinned by full commit SHA. Source for each: the GitHub API, `repos/<action>/releases/latest` for the tag, then `git/ref/tags/<tag>` (dereferenced for annotated tags) for the commit. `actions/cache/restore` and `actions/cache/save` are sub-actions of `actions/cache`, so they share its release and commit.

| Action | Tag | Commit | Checked |
| --- | --- | --- | --- |
| actions/checkout | v7.0.1 | 3d3c42e5aac5ba805825da76410c181273ba90b1 | 2026-11-28 |
| pnpm/action-setup | v6.1.1 | 73e46992e05b19abd31f2f3c20e0e7370d762115 | 2026-11-28 |
| actions/setup-node | v7.1.0 | 949feb2413d6458794dcd2491c4babbbce0c15c1 | 2026-11-28 |
| actions/cache/restore | v6.1.0 | 55cc8345863c7cc4c66a329aec7e433d2d1c52a9 | 2026-11-29 |
| actions/cache/save | v6.1.0 | 55cc8345863c7cc4c66a329aec7e433d2d1c52a9 | 2026-11-29 |

## Tracked items

| Item | Due | Action |
| --- | --- | --- |
| pnpm minimum-release-age exceptions for `@tauri-apps/cli` 2.13.0 and its platform packages (`app/pnpm-workspace.yaml`) | after 2026-11-29 15:01 UTC | Remove the `minimumReleaseAgeExclude` block and confirm `pnpm install --frozen-lockfile` still passes |
