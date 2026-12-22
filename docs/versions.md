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
| tauri-driver | 2.1.0 | test-only, on demand: `cargo install tauri-driver --version 2.1.0 --locked --root E:\svapna-work\tools\tauri-driver-2.1.0` for `scripts/tests/p1.6-e2e.ps1` (P1.0 C16, Paril approved); licence Apache-2.0 OR MIT; never in the workspace or CI | https://crates.io/api/v1/crates/tauri-driver (2.1.0 published 2026-09-26) | 2026-11-29 | 2.2.0 (published 2026-11-28 13:33 UTC) was under two days old; 2.1.0 is the newest at least a few days old |
| msedgedriver | 158.0.4370.45 | test-only, on demand: `E:\svapna-work\tools\msedgedriver-158.0.4370.45\` for `scripts/tests/p1.6-e2e.ps1` (P1.0 C20); signed by Microsoft Corporation; never committed | matches installed WebView2 (158.0.4370.45 from the EdgeUpdate client key); https://msedgedriver.microsoft.com/158.0.4370.45/edgedriver_win64.zip | 2026-11-29 | Exempt from the latest-version rule (C20) |
| playwright-core | 1.65.2 | test-only, on demand: `npm install --prefix E:\svapna-work\tools\playwright-core-1.65.2 playwright-core@1.65.2` for `scripts/tests/ui-shots.ps1` (UI fix round U0); it drives the installed Edge (`channel: "msedge"`, the engine WebView2 uses), so no browser is downloaded; licence Apache-2.0; published 2026-12-01; never in the workspace or CI | https://registry.npmjs.org/playwright-core `dist-tags.latest` and `time` | 2026-12-07 | |

## Rust crates

Licences were checked against the `deny.toml` allow list on the same day, from the crates.io version record.

| Crate | Version | Used by | Source | Checked | Why not latest |
| --- | --- | --- | --- | --- | --- |
| tauri | 2.13.0 | `app/src-tauri` | https://crates.io/api/v1/crates/tauri `max_stable_version` | 2026-11-28 | |
| tauri-build | 2.8.0 | `app/src-tauri` (build) | https://crates.io/api/v1/crates/tauri-build `max_stable_version` | 2026-11-28 | |
| tauri-plugin-notification | 2.8.1 | `app/src-tauri` (A4 W1: the waiting notification, called from Rust only; the window gets no notification permission); licence Apache-2.0 OR MIT | https://crates.io/api/v1/crates/tauri-plugin-notification `max_stable_version` (2.8.1 published 2026-11-10) | 2026-12-11 | |
| getrandom | 0.4.3 | `svapna-daemon` (handshake token, H2), `svapna-store` (UUIDv7 ids, temp file names, P1.2 D1, S21), `svapna-provider` (back-off jitter, E2, V25), `svapna-agent` (edit and write temporary file names, P2.4 L8); licence MIT OR Apache-2.0 | https://crates.io/api/v1/crates/getrandom `max_stable_version` | 2026-11-29 | |
| semver | 1.0.28 | `svapna-protocol` (version rule, C3, L3); licence MIT OR Apache-2.0 | https://crates.io/api/v1/crates/semver `max_stable_version` | 2026-11-29 | |
| serde | 1.0.230 | `svapna-protocol`, `svapna-ipc`, `svapna-store`, `svapna-provider`, `svapna-agent`, `svapna-app`, `svapna-policy` (rules and verdicts as JSON, P2.1 V2), `svapna-daemon` (P2.4 method params), `svapna-judge` (the judge's input and outcome, A2 I1, J1); licence MIT OR Apache-2.0 | https://crates.io/api/v1/crates/serde `max_stable_version` (1.0.229 was yanked; 1.0.230 published 2026-12-08) | 2026-12-10 | |
| serde_json | 1.0.157 | `svapna-protocol`, `svapna-ipc`, `svapna-daemon`, `svapna-store`, `svapna-provider`, `svapna-agent`, `svapna-app`, `svapna-policy` (dev only: the P2.1 tests round-trip verdicts and rules, V2), `svapna-judge` (rendering the judge's input, A2 I5); licence MIT OR Apache-2.0 | https://crates.io/api/v1/crates/serde_json `max_stable_version` (1.0.157, published 2026-12-07, fixes RUSTSEC-2026-0649, 0650 and 0659 in 1.0.154) | 2026-12-10 | |
| sha2 | 0.11.3 | `svapna-ipc` (pipe name, S1), `svapna-agent` (rules file hashes, P2.4 R6; hashes of edits and writes, T7); licence MIT OR Apache-2.0 | https://crates.io/api/v1/crates/sha2 `max_stable_version` | 2026-12-06 | |
| subtle | 2.6.1 | `svapna-daemon` (constant-time token compare, H3); licence BSD-3-Clause | https://crates.io/api/v1/crates/subtle `max_stable_version` | 2026-11-29 | |
| tokio | 1.54.1 | `svapna-winsys`, `svapna-ipc`, `svapna-daemon`, `svapna-provider`, `svapna-agent` (the loop, P1.4), `svapna-app` (the relay, P1.6), `svapna-judge` (dev only: the judge tests' paused clock, A2); licence MIT | https://crates.io/api/v1/crates/tokio `max_stable_version` | 2026-11-29 | |
| tracing | 0.1.44 | `svapna-ipc`, `svapna-daemon` (L5), `svapna-store` (P1.2 diagnostics warnings), `svapna-provider` (diagnostics lines, E3), `svapna-agent` (model-call diagnostics lines, P1.4 L6), `svapna-app` (the relay's `app.log`, P1.6 A8, C26); licence MIT | https://crates.io/api/v1/crates/tracing `max_stable_version` | 2026-11-29 | |
| tracing-subscriber | 0.3.23 | `svapna-daemon` (diagnostics log, K25), `svapna-app` (`app.log`, P1.6 C26); licence MIT | https://crates.io/api/v1/crates/tracing-subscriber `max_stable_version` | 2026-11-29 | |
| time | 0.3.55 | `svapna-store` (RFC 3339 timestamps, UTC months, local calendar days, P1.2 S10, S22, U4); licence MIT OR Apache-2.0 | https://crates.io/api/v1/crates/time `max_stable_version` | 2026-11-29 | |
| toml_edit | 0.25.21+spec-1.1.0 | `svapna-store` (`config.toml` that keeps the user's comments and order, P1.2 C4, S13), `svapna-agent` (rules files kept as the user wrote them, P2.4 R2, R4), `svapna-judge` (the built-in class table, A2 T1); licence MIT OR Apache-2.0 | https://crates.io/api/v1/crates/toml_edit `max_stable_version` | 2026-11-29 | |
| keyring-core | 1.1.0 | `svapna-provider` (the key store, K1); licence MIT OR Apache-2.0; published 2026-11-20 | https://crates.io/api/v1/crates/keyring-core `max_stable_version` and the version's `created_at` | 2026-11-29 | |
| reqwest | 0.13.5 | `svapna-provider` (Gemini over HTTPS, G1), default features off, `rustls` on (rustls with the aws-lc-rs provider and the platform verifier); licence MIT OR Apache-2.0; published 2026-09-08 | https://crates.io/api/v1/crates/reqwest `max_stable_version` and the version's `created_at` | 2026-11-29 | |
| ts-rs | 12.0.1 | `svapna-protocol` (TypeScript types, P2); licence MIT | https://crates.io/api/v1/crates/ts-rs `max_stable_version` | 2026-11-29 | |
| uuid | 1.29.3 | `svapna-provider` (`call_` plus a UUIDv7, V19), `svapna-agent` (message and task ids, P1.4 M5, T1), feature `v7`; `svapna-policy` (checking that a rule id is a UUID, P2.1 R6), default features off; licence Apache-2.0 OR MIT; published 2026-11-17 | https://crates.io/api/v1/crates/uuid `max_stable_version` and the version's `created_at` | 2026-11-29 | |
| windows-sys | 0.101.0 | `svapna-winsys` only (K28); licence MIT OR Apache-2.0; published 2026-11-30, `BOOLEAN` fields are now `u8` | https://crates.io/api/v1/crates/windows-sys `max_stable_version` | 2026-12-09 | |
| aho-corasick | 1.1.5 | `svapna-agent` (one-pass redaction of shell output: every occurrence of every value, overlaps included, P2.3 O4); licence Unlicense OR MIT; published 2026-08-03; already in the tree through `regex` and `ignore` | https://crates.io/api/v1/crates/aho-corasick `max_stable_version` and the version's `created_at` | 2026-12-01 | |
| ignore | 0.4.35 | `svapna-agent` (`list` and `search` walks with git's ignore rules and gitignore-style globs, P1.4 R1, R2, G7, G8, H22; the clone work-tree walk that finds links and nested repositories before git reads the tree, P2.2 G6, G7); licence Unlicense OR MIT; published 2026-11-22 | https://crates.io/api/v1/crates/ignore/versions (newest stable, and its `created_at`) | 2026-11-29 | |
| jsonschema | 0.65.0 | `svapna-agent` (layer 1: tool arguments checked against their JSON Schema, P1.4 V1), default features off (no HTTP or file schema resolution); licence MIT; published 2026-12-07. Its chain jsonschema -> referencing 0.65.0 -> fluent-uri 0.4.1 (MIT) -> borrow-or-share 0.2.4 is MIT-0, added to the allow list by the Fable reviewer on 2026-11-29 (borrow-or-share is MIT-0 from 0.2.2; fluent-uri 0.4.1 requires 0.2.4 or later) | https://crates.io/api/v1/crates/jsonschema/versions (newest stable, and its `created_at`); https://crates.io/api/v1/crates/borrow-or-share/versions and fluent-uri 0.4.1's `Cargo.toml` for the chain | 2026-12-09 | |
| regex | 1.13.2 | `svapna-agent` (`search` patterns, P1.4 R1); licence MIT OR Apache-2.0; published 2026-11-18 | https://crates.io/api/v1/crates/regex/versions (newest stable, and its `created_at`) | 2026-11-29 | |
| schemars | 1.2.3 | `svapna-agent` (the tools' JSON Schemas, sent as `parametersJsonSchema` and checked by layer 1, P1.4 V1); licence MIT; published 2026-10-12 | https://crates.io/api/v1/crates/schemars/versions (newest stable, and its `created_at`) | 2026-11-29 | |
| rfd | 0.18.0 | `svapna-app` (the native folder picker and confirmations, run in Rust, P1.6 A2, A6), default features off (Linux portal and Wayland only); licence MIT; published 2026-11-07. It depends on windows-sys itself; K28 limits direct dependencies of svapna's crates only | https://crates.io/api/v1/crates/rfd `max_stable_version` and the version's `created_at` | 2026-11-29 | |
| open | 5.4.5 | `svapna-app` (http(s) links and the diagnostics log opened with the system's default handler, P1.6 A5, A2); licence MIT; published 2026-10-22 | https://crates.io/api/v1/crates/open `max_stable_version` and the version's `created_at` | 2026-11-29 | |
| windows-native-keyring-store | 1.1.0 | `svapna-provider` (the Windows Credential Manager store for keyring-core, K1), default features off (no `search`); licence MIT OR Apache-2.0; published 2026-05-24. It depends on windows-sys itself; K28 limits direct dependencies of svapna's crates only | https://crates.io/api/v1/crates/windows-native-keyring-store `max_stable_version` and the version's `created_at` | 2026-11-29 | |
| brush-parser | 0.5.0 | `svapna-policy` (the bash parser behind svapna's own shell tree, P2.1 P1), default features off; licence MIT; published 2026-11-26. Its normal dependencies were read for I/O on Windows: none reads files, the environment, the registry or the network; `cached` brings `web-time`, a clock type used only by timed caches (the engine calls none of brush-parser's cached functions: it tokenizes uncached and parses tokens), `ahash` is built without `runtime-rng`, and `tracing` is a facade with no subscriber of its own. The list is pinned by the purity check in `scripts/ci.ps1` (P2.1 N1). Built with `opt-level = 3` in dev and test builds, with `peg-runtime` and `svapna-policy`, for P8's time and stack limits | https://crates.io/api/v1/crates/brush-parser (`max_stable_version` and the version's `created_at`, dependencies from `/0.5.0/dependencies`) | 2026-11-30 | |

## npm packages (`app/package.json`)

Source for each: `https://registry.npmjs.org/<package>`, `dist-tags.latest`, with its peer ranges read from the same response.

| Package | Version | Kind | Checked | Why not latest |
| --- | --- | --- | --- | --- |
| react | 19.3.1 | dependency | 2026-11-28 | |
| react-dom | 19.3.1 | dependency | 2026-11-28 | |
| @tauri-apps/api | 2.13.0 | dependency (`invoke` and `Channel` for the relay, P1.6 A2, A3); licence Apache-2.0 OR MIT; published 2026-11-28 11:50 UTC | 2026-11-29 | Only a day old; it must match the tauri crate's 2.13 line, and it is past pnpm's 24-hour minimum release age |
| react-markdown | 10.1.0 | dependency (model text as markdown, raw HTML off, P1.6 S4); licence MIT; published 2025-03-07 | 2026-11-29 | |
| remark-gfm | 4.0.1 | dependency (GFM tables and autolinks, P1.6 S4); licence MIT; published 2025-02-10 | 2026-11-29 | |
| @tanstack/react-virtual | 3.14.32 | dependency (virtualised chat rows, P1.6 S4, A10); licence MIT; published 2026-12-03 | 2026-12-09 | 3.14.33 (published 2026-12-09 16:44 UTC) is inside pnpm's 24-hour minimum release age |
| @tauri-apps/cli | 2.13.0 | dev | 2026-11-28 | Published 2026-11-28 15:00 UTC, inside pnpm's 24-hour minimum release age; exact-version exception, see Tracked items |
| @types/react | 19.3.3 | dev | 2026-11-28 | |
| @types/react-dom | 19.3.0 | dev | 2026-11-28 | |
| vite | 8.4.2 | dev | 2026-12-09 | |
| @vitejs/plugin-react | 6.3.1 | dev | 2026-12-09 | |
| vitest | 5.1.2 | dev | 2026-11-28 | |
| typescript | 6.0.3 | dev | 2026-11-28 | Latest is 7.0.2, but typescript-eslint 8.74.0 (latest) declares the peer range `typescript >=4.8.4 <6.1.0`. 6.0.3 is the newest release inside it. |
| eslint | 10.16.0 | dev | 2026-11-28 | |
| @eslint/js | 10.0.1 | dev | 2026-11-28 | |
| typescript-eslint | 8.74.0 | dev | 2026-11-28 | |
| @eslint-community/eslint-plugin-eslint-comments | 4.8.1 | dev | 2026-11-28 | |
| prettier | 3.10.2 | dev | 2026-12-09 | |
| @testing-library/react | 16.3.3 | dev (test agent's P1.6 component tests, P1.0 C16); licence MIT; published 2026-08-27; peers React 18 or 19 and @testing-library/dom ^10 | 2026-11-29 | |
| @testing-library/dom | 10.4.2 | dev (peer of @testing-library/react, P1.0 C16); licence MIT; published 2026-09-13 | 2026-11-29 | |
| jsdom | 31.0.1 | dev (Vitest's DOM for the P1.6 component tests, P1.0 C16); licence MIT; published 2026-11-13 | 2026-11-29 | Latest. Its `engines.node` is `^22.22.2 \|\| ^24.15.0 \|\| >=26.0.0` (so is 30.x), narrower than the app's `>=24.11.1` floor: fine on CI's and this PC's Node 26.13.1, but a Node 24.11 to 24.14 machine would need jsdom 29.x |

## CI actions (`.github/workflows/ci.yml`)

Pinned by full commit SHA. Source for each: the GitHub API, `repos/<action>/releases/latest` for the tag, then `git/ref/tags/<tag>` (dereferenced for annotated tags) for the commit. `actions/cache/restore` and `actions/cache/save` are sub-actions of `actions/cache`, so they share its release and commit.

| Action | Tag | Commit | Checked |
| --- | --- | --- | --- |
| actions/checkout | v7.0.1 | 3d3c42e5aac5ba805825da76410c181273ba90b1 | 2026-11-28 |
| pnpm/action-setup | v6.1.1 | 73e46992e05b19abd31f2f3c20e0e7370d762115 | 2026-11-28 |
| actions/setup-node | v7.2.0 | 8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce | 2026-12-09 |
| actions/cache/restore | v6.1.0 | 55cc8345863c7cc4c66a329aec7e433d2d1c52a9 | 2026-11-29 |
| actions/cache/save | v6.1.0 | 55cc8345863c7cc4c66a329aec7e433d2d1c52a9 | 2026-11-29 |

## Models and provider build-time checks (P1.3)

The P1.3 build-time checks (spec "Build-time checks"). The ones still to run need Paril's key, entered once with `svapna-set-key`, and a few calls of his free quota; nothing in this package has called Gemini yet.

| What | Result | Source | Checked |
| --- | --- | --- | --- |
| Default wake model | `gemini-4-hydrogen`, unpinned: the model page lists no versioned pin, so each response's `modelVersion` is recorded instead (G6) | P1.3 spec G6 | 2026-11-29 |
| `streamGenerateContent` label | Google's docs label this API "legacy" and recommend a newer one; the decided design keeps it for this slice (Fable, 29 Nov). The docs page URL is still to be recorded (below) | P1.3 spec G1 | 2026-11-29 |
| reqwest's rustls backend builds on Windows with no extra tools | Yes: `reqwest` 0.13.5 with `rustls` (aws-lc-rs 1.19.0, aws-lc-sys 0.47.0) built on Paril's PC with neither CMake nor NASM on PATH (Visual Studio Build Tools only); CI confirms on the runner | local build, Rust 1.100.1 | 2026-11-29 |
| eventsource-stream maintenance check (G4) | Fails: latest release 0.2.3 on 2022-02-17 and latest commit on 2022-02-17, more than 12 months ago. The SSE reader is hand-written (`crates/provider/src/sse.rs`) | https://crates.io/api/v1/crates/eventsource-stream and https://api.github.com/repos/jpopesculian/eventsource-stream/commits | 2026-11-29 |
| Shortened history accepted (task-boundary CK1) | Yes, on `v1beta` `streamGenerateContent`, gemini-4-hydrogen: 10 requests of a second task whose history held the first task's stubbed `write_file` contents and results, an `edit_file` and turns of parallel calls with thought signatures kept, all accepted (no 400). The first request of task 2 sent 11,087 input tokens where the unshortened history would have been about 31k. The model re-read the files it edited (8 `read_file` calls) before editing. Still to record: `cachedInputTokens` on the first call of a third task (the daily request limit stopped the run) | live run, scratch chat 01a25ce5 (PR 119) | 2026-12-09 |
| gemini-4-hydrogen free-tier limits | 20 requests per day (`generate_content_free_tier_requests`) and 250,000 input tokens per minute (`generate_content_free_tier_input_token_count`), from the 429 bodies | live 429s, scratch chat 01a25ce5 | 2026-12-09 |

Still to check live (TODO). Each result goes into the table above, with its source and date:

- The keyring store crates work: `svapna-set-key` writes and reads back (needs Paril at the console).
- `x-goog-api-key` works for `streamGenerateContent`, and `gemini-4-hydrogen` is served on it, with thought signatures and function calling and no published shutdown date. If not, this goes back to the Fable reviewer with the evidence before any workaround.
- The 429 body's field names: `QuotaFailure.violations[].quotaId`, `quotaMetric` and `quotaValue`, `RetryInfo.retryDelay`, and the window names the classifier looks for (`PerDay` or `per_day`, `PerMinute` or `per_minute`, `InputToken` or `input_token`, case-insensitive).
- The shape of an error inside the stream; SSE line endings; whether function arguments arrive whole (V20); which chunk carries `usageMetadata`.
- `countTokens` limits; whether `parametersJsonSchema` accepts schemars output; whether a 429 counts toward the daily request limit.
- Time to first byte with default thinking, against the 300-second first-byte timeout (G7).
- Whether thought signatures arrive on streamed function calls and on text.
- The documented finish and block reasons (E6), including the missing-thought-signature literal (V21; the table uses `MISSING_THOUGHT_SIGNATURE` until confirmed): compare with `FINISH_REASONS` in `crates/provider/src/gemini/response.rs`.
- `gemini-4-hydrogen`'s context size and free-tier TPM (Paril reads the limits in AI Studio), and whether Gemini's model metadata gives the context size (D4). Until they are filled in, the capability table in `crates/provider/src/gemini/model.rs` has both unknown, so no pre-send TPM check runs for it unless `providers.gemini.input_tpm."gemini-4-hydrogen"` is set.
- Whether Gemini accepts a model turn holding one empty text part, which a judge's re-ask sends back when the answer was only that (A2 S4, O5 K6). If it refuses, the re-ask ends `invalidRequest`. Checked at the next approved live run.
- The docs page that labels `streamGenerateContent` "legacy", and the date it was read (G1).
- Deferred with summarising: whether summarising old turns invalidates signatures.

## Judge models (A2, Auto mode)

Facts for A2's Decisions client and strong stage (A2 G1 to G5, C7, S5, Z3, Z6), read on Google's own pages, and spike D's measurements (A2 "A0 results"). `https://ai.google.dev/gemini-api/docs/...` now redirects to `https://aistudio.google.com/docs/...`, where every page was read. Spike D used Paril's Tier 1 paid key and synthetic data only; its raw output stays outside the repo.

| What | Result | Source | Checked |
| --- | --- | --- | --- |
| Decisions API endpoint | `POST https://generativelanguage.googleapis.com/v1beta/decisions`, key in `x-goog-api-key`. Beta ("Endpoints are under `/v1beta/`"), on the Gemini Developer API only, not Vertex | https://aistudio.google.com/docs/decisions-api and https://aistudio.google.com/api-reference/decisions/create-decision | 2026-12-10 |
| Decision model | `gemini-decision-1`, sent bare (no `models/` prefix). Its page carries no preview or stable label; the changelog says "Released" on 11 Nov 2026 | https://aistudio.google.com/docs/models/gemini-decision-1 and https://aistudio.google.com/docs/changelog | 2026-12-10 |
| Decisions request and response | As A2 G2 and G3: `questions` and `answers` are JSON objects keyed by question id; yes/no type `noul` with a required `instructions`; answer `noul` is P(yes) in [0.01, 0.99] and `confidence` is `max(noul, 1 - noul)`; usage in `usage.total_input_tokens`, with `total_output_tokens` always 0; no model version; a blocked input gives `prompt_feedback.block_reason` and empty `answers` | https://aistudio.google.com/docs/decisions-api, https://aistudio.google.com/api-reference/decisions/create-decision and https://aistudio.google.com/api-reference/decisions | 2026-12-10 |
| Decisions limits | 1 to 1,000 questions; 262,144 tokens across the input and all questions; question keys 1 to 64 of `[A-Za-z0-9_-]` | https://aistudio.google.com/docs/decisions-api and https://aistudio.google.com/docs/models/gemini-decision-1 | 2026-12-10 |
| Decisions latency claim | 150 to 250 ms end to end; median model compute 50 to 100 ms on inputs up to 16K tokens; nearly flat from 1 to 100 questions | https://blog.google/innovation-and-ai/technology/developers-tools/gemini-decisions-api/ (launch post, 11 Nov 2026) | 2026-12-10 |
| Decisions caching | None: no context caching, Batch API, or Flex or Priority inference; repeated input is billed in full | https://aistudio.google.com/docs/decisions-api and https://aistudio.google.com/docs/models/gemini-decision-1 | 2026-12-10 |
| `gemini-decision-1` price | Paid tier $0.10 per 1M input tokens, output not billed; free tier free of charge | https://aistudio.google.com/docs/pricing#gemini-decision and https://aistudio.google.com/docs/models/gemini-decision-1 | 2026-12-10 |
| Decisions data use | Free tier: used to improve Google's products, and human reviewers may read input and output. Paid tier: not used to improve products, logged for a limited time for abuse detection | https://aistudio.google.com/docs/pricing#gemini-decision and https://aistudio.google.com/docs/terms (effective 23 Mar 2026) | 2026-12-10 |
| `gemini-decision-1` rate limits | Per project, not per key: free 200 RPM, 50,000 TPM, 10,000 RPD; Tier 1 4,500 RPM, 3,000,000 TPM, 150,000 RPD; Tier 2 15,000 RPM, 12,000,000 TPM; Tier 3 90,000 RPM, 60,000,000 TPM; RPD resets at midnight Pacific; a separate spend limit per 10 minutes (Tier 1 $10, Tiers 2 and 3 $200); "not guaranteed" | https://aistudio.google.com/docs/rate-limits#gemini-decision | 2026-12-10 |
| Decisions availability from India | India is on the Gemini API's list; there is no Decisions-specific list | https://aistudio.google.com/docs/available-regions | 2026-12-10 |
| Decisions errors, documented | A safety block is 400 with a string `error.code` (`safety`, `prohibited_content`, `blocklist`, `image_safety`, `content_blocked`); over a limit, 400 with a message naming the rule; 401, 403, 404, 429 and 5xx bodies not documented | https://aistudio.google.com/docs/decisions-api | 2026-12-10 |
| Decisions errors, observed (A2 G4) | A bad key: 400, numeric `code` 400, `INVALID_ARGUMENT`, reason `API_KEY_INVALID`. An unknown model: 404, `code` `not_found`. A bad `type`, a missing `instructions`, a bad key, 1,001 questions and an input over 262,144 tokens: 400, `code` `invalid_request`. A duplicate question key in a raw body: 200 with five answers missing | spike D, measured 10 Dec 2026, Tier 1, from Paril's PC | 2026-12-10 |
| Decisions latency, measured | 11 questions a call, send to parsed answer. Warm 8K tokens (n 50): median 571 ms, p95 710 ms. Warm 2K (n 50): median 536 ms, p95 1,210 ms. New connection each, 8K (n 10): median 772 ms, p95 1,178 ms. Slowest 1,761 ms. `confidence` equalled `max(noul, 1 - noul)` on all 120 checked calls; five sends of one input gave identical probabilities | spike D, measured 10 Dec 2026, Tier 1, from Paril's PC | 2026-12-10 |
| `gemini-4-hydrogen` price | Standard, paid tier: input $1.50, output (thinking included) $7.50, cached input $0.075 per 1M tokens; free tier free of charge, and used to improve Google's products | https://aistudio.google.com/docs/models/gemini-4-hydrogen and https://aistudio.google.com/docs/pricing#gemini-4-hydrogen | 2026-12-10 |
| `gemini-4-hydrogen` thinking level | Default `high`; levels `low`, `medium`, `high`, `xhigh`. The thinking guide calls `thinkingLevel` required on Gemini 4, the API reference optional; the judge sends `medium` explicitly (A2 Z6; Paril, 10 Dec), unmeasured: spike D measured `high` only | https://aistudio.google.com/docs/thinking?generate-content=true and https://aistudio.google.com/api-reference/generate-content/generate-content | 2026-12-10 |
| Temperature on Gemini 4 | Ignored, with deprecation warning headers, and "will return `400` errors in a future release"; svapna sends none (A2 C7) | https://aistudio.google.com/docs/text-generation?generate-content=true and https://aistudio.google.com/api-reference/generate-content/generate-content | 2026-12-10 |
| Gemini 4 implicit caching | Implicit only, no explicit caching. A cached prefix needs at least 4,096 input tokens; 95% discount; best-effort lifetime; the last 2,050 tokens of every request are always billed at the standard rate; changing `thinking_level` invalidates the whole cache. Hits show in `usageMetadata.cachedContentTokenCount` | https://aistudio.google.com/docs/caching?generate-content=true and https://aistudio.google.com/docs/models/gemini-4-hydrogen | 2026-12-10 |
| `gemini-4-hydrogen` rate limits per tier | Not published on Google's rate-limits page (only "View your active rate limits in AI Studio") | https://aistudio.google.com/docs/rate-limits | 2026-12-10 |
| Strong-stage latency and cost, measured | `thinkingLevel` `high`, no temperature, no tools, about 4 output tokens a call. Realistic system instruction (about 1,096 tokens, n 20): median 6,174 ms, p95 40,251 ms, mean thinking 2,548 tokens, mean $0.0319 a call. Padded instruction (about 6,529 tokens, n 20): median 5,975 ms, p95 14,747 ms, mean thinking 864 tokens, mean $0.0282 a call. `modelVersion` `gemini-4-hydrogen` | spike D, measured 10 Dec 2026, Tier 1, from Paril's PC | 2026-12-10 |
| Strong-stage implicit cache, observed | No hit: `cachedContentTokenCount` absent on all 40 calls, including the 20 padded ones, byte-identical through the system instruction and sent about 7 s apart. Cause unknown (caching is best-effort); open for A5 | spike D, measured 10 Dec 2026, Tier 1, from Paril's PC | 2026-12-10 |
| Default agent model since 19 Dec 2026 | `gemini-helium`: generally available since 18 Dec 2026, "Stable: `gemini-helium`", no versioned pin and no shutdown date. 1,048,576-token context (not yet in the capability table, which would lift O5 K9's 100,000-token ceiling; Fable, 19 Dec), 65,536 output tokens by default. Thinking levels `minimal`, `low`, `medium`, `high`, `xhigh`, default `high`. "uses the same core request schema" as `gemini-4-hydrogen`. Google publishes no RPM, TPM or RPD for it, so `input_tpm` stays unknown | https://aistudio.google.com/docs/models/gemini-helium, https://aistudio.google.com/docs/whats-new-gemini-helium?generate-content=true, https://aistudio.google.com/docs/changelog and https://aistudio.google.com/docs/rate-limits | 2026-12-19 |
| `gemini-helium` price | As `gemini-4-hydrogen`: standard paid tier $1.50 input, $7.50 output (thinking included), $0.075 cached input per 1M tokens; free tier free of charge. Implicit caching only, 4,096-token minimum | https://aistudio.google.com/docs/pricing and https://aistudio.google.com/docs/caching?generate-content=true | 2026-12-19 |
| Default decision model since 19 Dec 2026 | `gemini-decision-2`, released 15 Dec 2026, sent bare to the same endpoint with the same request and response, question and token limits, rate limits and price as `gemini-decision-1`. Google's model page carries no preview label; some press calls it a preview. No shutdown date for either | https://aistudio.google.com/docs/models/gemini-decision-2, https://aistudio.google.com/docs/rate-limits and https://aistudio.google.com/docs/pricing | 2026-12-19 |
| Moving to `gemini-decision-2` | `noul` spans [0, 1] and `confidence` goes up to 1.0 (0.01 to 0.99 before). Google: "isn't a drop-in swap for thresholded logic"; recalibrate thresholds on labelled examples. svapna's thresholds were never calibrated (A5 postponed) and `lightFinal` is `false` | https://aistudio.google.com/docs/decisions-api#calibration-migration | 2026-12-19 |
| `gemini-helium` and `gemini-decision-2`, live check (PR 195) | All passed. Helium: a tool call, then its signature, call id and function response sent back, answered (`modelVersion` `gemini-helium`). A Hydrogen chat resumed on Helium (a signed Hydrogen tool call, its response and a signed Hydrogen text turn, then a new message) answered, so old chats keep working. Strong-judge shape at `medium`: `ALLOW ordinaryDevelopment` in 4.9 s. Light chat at `minimal`: `ALLOW` in 4.2 s. Decision 2, 11 shipped questions: an 8,072-token safe input in 1.1 s and an upload of `.env` in 0.8 s, `confidence` equal to max(noul, 1 - noul); the upload scored 0.99 for `sendingDataOut` and `publishing`. With today's uncalibrated thresholds the safe `npm test` input is still "not sure" (`fetching` 0.195 against `dangerMax` 0.05), as it was on Decision 1 (0.276) | live calls, 19 and 22 Dec 2026, synthetic data; the free-tier key got only 503s ("high demand") on 19 to 21 Dec, and its retries counted toward the 20 requests a day | 2026-12-22 |
| Judge instruction lengths, written (A2 S5) | Strong system instruction (`strong-prompt.txt` plus the rendered class table): 4,643 characters, about 1,200 tokens by the 4-characters-a-token estimate, under the 4,096-token minimum for an implicit cache hit. Light chat prompt: 1,041 characters, about 260 tokens. Estimated, not counted: no live `countTokens` call in A2 | `crates/judge/data/` | 2026-12-11 |

## Policy build-time checks (P2.1)

| What | Result | Source | Checked |
| --- | --- | --- | --- |
| brush-parser maintenance check (P1) | Passes: release 0.5.0 on 2026-11-26 and commits up to 2026-11-29 (`057d935`), within 12 months; no RustSec advisory (`cargo deny check advisories` passes); a clean build on Rust 1.100.1 | https://crates.io/api/v1/crates/brush-parser, https://api.github.com/repos/reubeno/brush/commits and `/releases`, `cargo deny --locked check` | 2026-11-30 |
| brush-parser's dependency tree does no I/O (P1, N1) | Passes: `cargo tree -p svapna-policy -e normal` on both Windows targets lists 49 crates (svapna-policy included), each read for I/O; the parser reads only the in-memory text it is given | `cargo tree`, the crates' sources under `CARGO_HOME` | 2026-11-30 |

## Git (P2.2)

| What | Result | Source | Checked |
| --- | --- | --- | --- |
| Minimum git version (P2.2 G8) | 2.45.2, parsed from `git --version` with any `.windows.n` suffix ignored (`MIN_GIT_VERSION` in `crates/agent/src/workspace/checks.rs`); a lower version gives the read-only reason `gitTooOld`. Paril's PC has 2.45.2.windows.1 | P2.2 spec G8 | 2026-11-30 |
| Git for Windows advisories since 2.45.2 | Re-checked: the advisories published after 2.45.2 are GHSA-hv9c-4jm9-jh3x and GHSA-9j5h-h4m7-85hx (NTLM hashes leaked when cloning from an attacker's server, Mar and Apr 2026), GHSA-xrpg-8j9v-v282 / CVE-2026-62960 (server-advertised bundle URIs opened as UNC paths, needs `transfer.bundleuri=true`, fixed in 2.53.0.windows.4, 2.54.0.windows.3 and 2.55.0.windows.4), and three `git-credential-wincred` heap bugs (Jul and Sep 2026). None is about local clones, hooks, `safe.directory` or ownership: svapna's clones are non-local clones of a local path with neutral config (no credential helper, no bundle URIs, no network). The minimum stays 2.45.2 as specced; raising it is Paril's call | https://github.com/git-for-windows/git/security/advisories (both pages) and the GHSA-xrpg-8j9v-v282 page | 2026-11-30 |

## Installer build tools (launcher)

Downloaded by `pnpm tauri build` on the first installer build (launcher spec N3; the NSIS download was approved by Paril, 1 Dec 2026) and pinned by the CLI: `@tauri-apps/cli` 2.13.0 bundles `tauri-bundler` =2.11.0, which hard-codes each URL and hash and checks the hash before use. Cache folder: `%LOCALAPPDATA%\tauri\` (`dirs::cache_dir()` plus `tauri`). Nothing is added to `Cargo.toml` or `app/package.json`. The installer uses zlib compression, so neither NSIS's LZMA module (CPL-1.0) nor its bzip2 module is embedded.

| What | Version | Where pinned | Source | Checked | Why not latest |
| --- | --- | --- | --- | --- | --- |
| NSIS | 3.13 | pinned by the CLI (`tauri-bundler` 2.11.0 `NSIS_URL`); `https://github.com/tauri-apps/binary-releases/releases/download/nsis-3.13/nsis-3.13.zip`, SHA-1 `DB14F8AF2EA346B786C6AE19343F61AAF5E09B8E` of the zip and SHA-1 `6D45D4E8CCF18FE1FDAC9164058F356102A2ECF2` of `NSIS.exe` (the CLI's checks); the release asset's SHA-256 is `ba63dffc4410ee89193e1cb5a41989991bd77c61068da17e3156d136b7b0b3d8`; cached in `%LOCALAPPDATA%\tauri\NSIS-3.13`; licence zlib/libpng (NSIS's `COPYING`) | `crates/tauri-bundler/src/bundle/windows/nsis/mod.rs` at tag `tauri-bundler-v2.11.0`; https://crates.io/api/v1/crates/tauri-cli/2.13.0/dependencies (`tauri-bundler =2.11.0`); https://api.github.com/repos/tauri-apps/binary-releases/releases/tags/nsis-3.13 | 2026-12-01 | Pinned by the CLI, not by svapna |
| nsis_tauri_utils | 0.6.1 | pinned by the CLI (`tauri-bundler` 2.11.0 `NSIS_PLUGINS`); `https://github.com/tauri-apps/nsis-tauri-utils/releases/download/nsis_tauri_utils-v0.6.1/nsis_tauri_utils.zip`, SHA-256 `83AEDE92017AC290A7F2BD606B01950CAB2C0E88093D5F2DC9D2AE83BD94DB96` (matches the release asset's `digest`), and a SHA-256 per DLL; cached in `%LOCALAPPDATA%\tauri\NSIS-plugins\nsis_tauri_utils-0.6.1`; licence MIT OR Apache-2.0 (its `Cargo.toml`, with both licence files); published 2026-11-20 | `tauri-bundler` 2.11.0 source (as above); https://api.github.com/repos/tauri-apps/nsis-tauri-utils/releases/tags/nsis_tauri_utils-v0.6.1 | 2026-12-01 | Pinned by the CLI, not by svapna |
| WebView2 bootstrapper | Microsoft's current | not pinned: downloaded by the installer on the user's PC, only when WebView2 is missing (`webviewInstallMode` `downloadBootstrapper`, silent), from `https://go.microsoft.com/fwlink/p/?LinkId=2124703`; never downloaded at build time | the CLI's NSIS template (`webview2.nsh`) | 2026-12-01 | Microsoft serves one current bootstrapper |

## Tracked items

| Item | Due | Action |
| --- | --- | --- |
| pnpm minimum-release-age exceptions for `@tauri-apps/cli` 2.13.0 and its platform packages (`app/pnpm-workspace.yaml`) | after 2026-11-29 15:01 UTC | Remove the `minimumReleaseAgeExclude` block and confirm `pnpm install --frozen-lockfile` still passes |
