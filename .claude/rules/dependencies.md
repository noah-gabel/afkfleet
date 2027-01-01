---
paths:
  - "**/Cargo.toml"
  - "Cargo.lock"
  - "deny.toml"
  - "**/package.json"
  - "pnpm-workspace.yaml"
  - "pnpm-lock.yaml"
  - "patches/**"
---

# Crate registry: one crate per concern
Moved from `CLAUDE.md` word for word; it points here. CLAUDE.md keeps the rule: never add a dependency or swap a crate without asking the user first.

- Add dependencies only in `[workspace.dependencies]`; members use `dep.workspace = true`. Declare a crate there when the first member uses it, with the version and feature constraints from Plan.md §5. Cargo warns about unused workspace dependencies.
- **Default features in `fleet-core`:** disable them and enable only what you need. Some crates pull in IO or tokio by default (for example `backon` with its tokio sleeper). `cargo tree -p fleet-core` must show no tokio and no IO crates.
- **`fuzz/` has its own lockfile.** A dependency a member gains, another member included, belongs in `fuzz/Cargo.lock` too when fleet-fuzz reaches that member. `just check` doesn't notice; `just deny` does, whose third pass is `--locked`. So after any change to a member's `[dependencies]`: add the entry there by hand, then run `cargo metadata --locked --manifest-path fuzz/Cargo.toml` and `just deny` before pushing.
- **The gate has a lockfile too** (`spikes/toolchain-check/Cargo.lock`), with azalea's whole graph, and `just deny`'s fourth pass reads it, `--locked`. A version moved in `Cargo.lock` for an advisory in azalea's graph moves there too, by hand, with `cargo metadata --locked --manifest-path spikes/toolchain-check/Cargo.toml` after it (ADR-0055).
- Every crate inherits `license` (`GPL-3.0-or-later`) and `publish = false` from `[workspace.package]` (`license.workspace = true`, `publish.workspace = true`).
- **Container images and CI tools** (base images, Caddy, Grype, ShellCheck, the SFTP test image's package) are listed in Plan.md §5's "Tools & infrastructure", each pinned by digest or SHA-256 where it's named. The user chose Grype's and Caddy's versions as the newest release at least 7 days old (ADR-0022, U12, U13): offer that option for the next one too, with what newer releases fixed.
- **A dependency with an advisory** is handled before anything else merges (ADR-0035; ASVS 15.1.1). CI's `deny` and `ui-audit` jobs fail on a new one the day it's published, on `main` and on every pull request, and the weekly runs scan the images. It gets a pull request of its own, ahead of the work it interrupted: the fixed version, or, when none can be taken, an `ignore` for that one ID with its reason, its removal trigger and a note in the ADR that holds the others (ADR-0012, ADR-0021, ADR-0024), listed under **Weakened**. A fix may be newer than the usual minimum age. An npm advisory is ignored only in `pnpm-workspace.yaml`'s `audit.ignore`, by its GHSA ID under a comment with the reason and the removal trigger; never `--ignore-unfixable`, an audit level or `--prod` in `just ui-audit` (ADR-0041). pnpm doesn't say when an ignored ID matches nothing: re-read the list at every bump of vite, vitest or pnpm.
- **npm packages are at least 3 days old.** `pnpm-workspace.yaml` sets `minimumReleaseAge: 4320` (minutes), so pnpm refuses any younger release when it resolves, transitive ones included, and also checks the whole lockfile at every install. A fix that can't wait goes into `minimumReleaseAgeExclude`, with a comment saying why and the user's approval; nothing else goes there (ADR-0017).

**Rust crates**

| Area | Concern | Crate |
|---|---|---|
| Domain & runtime | Minecraft | `azalea` (fleet-mc only; by git at one commit, `b6c40c3734`, until its next release: ADR-0055, ADR-0064) |
| | Translations | `azalea-language` (fleet-mc only, for its bounded renderer; chat components come from `azalea::chat`) |
| | Time zones | `jiff` `=1.0.1` (fleet-script only, for `clock.local`: `std` and `tzdb-bundle-always`, so the IANA data is compiled in and never read from the system; chrono stays the time type, and `chrono-tz` is never added; ADR-0038, ADR-0052) |
| | Script engine | `rhai` `=1.27.0` (fleet-script only, by a `deny.toml` wrapper entry; `sync`, `no_module`, `no_time`, `no_custom_syntax`, never `unchecked` or `internals`; ADR-0036, ADR-0040) |
| | Textures from a client jar | `flate2` (`rust_backend` alone; fleet-client too, to inflate a live view's messages up to their bound, ADR-0081) and `png` (fleet-textures only; the zip container is read by the crate's own bounded reader, never a zip crate; ADR-0077) |
| | MS auth | fleet-server's own adapter over `reqwest`; never `azalea-auth` directly (ADR-0018) |
| | Async runtime | `tokio` |
| | Cancellation | `tokio-util` (`CancellationToken`, `TaskTracker`) |
| | Streams | `tokio-stream` (fleet-server's and fleet-agent's gRPC streams) |
| | Sink/Stream traits | `futures-util` |
| | dyn async ports | `async-trait` |
| | Retry | `backon` |
| | Rate limits | `governor` (fleet-server's HTTP limits too, behind its own middleware; no `tower_governor`, ADR-0016) |
| | Cache / single-flight | `moka` |
| Errors, config, observability | Errors | `thiserror` (libraries), `anyhow` (`main.rs` only) |
| | Serialization | `serde`, `serde_json`; `serde_path_to_error` only where fleet-server's JSON extractor reads serde's position out of axum's rejection (ADR-0031) |
| | Config | `figment` |
| | Validation | `garde` (DTOs/config); value objects use constructors in core |
| | Logging | `tracing`, `tracing-subscriber` |
| | Metrics | `metrics`, `metrics-exporter-prometheus` |
| | IDs | `uuid` v7 |
| | Time | `chrono` (UTC) |
| | CLI | `clap` |
| | Password prompt | `rpassword` |
| API, transport, persistence | HTTP | `axum` (+ws), `axum-extra`, `tower`, `tower-http` |
| | OpenAPI | `utoipa`, `utoipa-axum` |
| | DB | `sqlx` (sqlite) |
| | gRPC | `tonic`, `tonic-prost`, `prost`, `tonic-prost-build`, `protox` |
| | TLS | `rustls` (**aws-lc-rs provider only**, installed by every binary before anything connects; azalea compiles `ring` into the builds that contain fleet-mc, where nothing installs it, and `scripts/ring-check.mjs` in `just deny` keeps it out of every other member's build; ADR-0064) |
| | PKI | `rcgen` (Ed25519 keys from getrandom bytes only, never `KeyPair::generate`; ADR-0019) |
| | Certificate parsing | `x509-parser` (fleet-server; rcgen 0.14 no longer reads certificates; ADR-0019; fleet-agent, for its certificate's two dates; ADR-0027) |
| | HTTP client | `reqwest` (rustls; in fleet-agent for the gate to a Bedrock server alone, in `gate/client.rs`; ADR-0073) |
| | WS client | `tokio-tungstenite` |
| | TS types | `ts-rs` |
| Security | Password hashing | `argon2` |
| | Encryption | `chacha20poly1305` |
| | Elliptic curve keys | `aws-lc-rs` (fleet-server only: a Bedrock account's sign-in; keys from getrandom bytes only, never its `generate`; ADR-0072) |
| | Hashing | `sha2` |
| | Keyed hashing (HMAC) | `hmac` |
| | Constant-time | `subtle` |
| | Encoding | `base64` |
| | Secrets | `secrecy`, `zeroize` |
| | Secure randomness | `getrandom` |
| | Non-security randomness | `rand` |
| | 2FA | `totp-rs` |
| | QR code | `qrcodegen` (fleet-server writes the SVG itself) |
| | Password strength | `zxcvbn` |
| Desktop | Shell | `tauri` ≥ 2.11.1, `tauri-build` |
| | Plugins | `tauri-plugin-opener`, `tauri-plugin-single-instance`, `tauri-plugin-updater` |
| | Keychain | `keyring-core` + `windows-native-keyring-store` |
| | File dialog | `rfd` (Windows' own, opened by Rust alone; without default features, never `common-controls-v6`; not `tauri-plugin-dialog`, which brings `tauri-plugin-fs` and hands the path to the webview; ADR-0079) |
| Tests | Testing crates | `rstest`, `proptest`, `insta`, `mockall`, `testcontainers`, `sysinfo` (fleet-integration's load test only: its own process's CPU time and memory, ADR-0032), `sqlx` as fleet-integration's dev-dependency (the crash cases' child process only: SQLite's hooks on the server's write connection, ADR-0033), tokio `test-util`, `log` (dev only: fleet-testkit's log capture and fleet-agent's telemetry, each to prove the `log` bridge; fleet-server's one normal use is sqlx's `LevelFilter`, and its logging macros are banned there), `tempfile` (fleet-server's database tests, fleet-integration's cases), `ipnet` (dev only: fleet-server's property test of fleet-core's `IpNet`), `hyper-util` (dev only, `tokio`: fleet-server's in-memory control-plane test hands tonic's client a pipe through `rt::TokioIo`), `peak_alloc` (dev only: fleet-script's memory test, a binary of its own, counts real allocations; ADR-0040) |
| | Fuzzing | `libfuzzer-sys`, in `fuzz/` alone (its own workspace and lockfile; ADR-0030) |

**Frontend packages**

| Concern | Package |
|---|---|
| Package manager | pnpm |
| Build | `vite`, `@vitejs/plugin-react` |
| UI framework | `react` 19 (+ `@types/react`, `@types/react-dom`) |
| Language | `typescript` 7 (strict) |
| Server state | `@tanstack/react-query` |
| Routing | `@tanstack/react-router` |
| UI state | `zustand` |
| Validation | `zod` |
| Forms | `react-hook-form` + `@hookform/resolvers` |
| Styling | `tailwindcss`, `@tailwindcss/vite` |
| Components | shadcn/ui (radix-nova), copied from its registry with `cn`, `class-variance-authority` and single Radix packages (`@radix-ui/react-slot`, `@radix-ui/react-label`; never the `radix-ui` umbrella) |
| Fonts | `@fontsource-variable/geist`, `@fontsource/ibm-plex-mono` (imported in `styles.css`, never inlined; ADR-0020, U93, S111) |
| Icons | `lucide-react` |
| Toasts | `sonner` |
| Code editor | `@codemirror/state`, `@codemirror/view`, `@codemirror/language`, `@codemirror/commands`, `@codemirror/autocomplete`, `@codemirror/lint`, `@codemirror/search`, `@lezer/highlight` (the script editor in its shadow root, whose constructed stylesheet is frontend.md's one exception; never the `codemirror` package; ADR-0036, D16; ADR-0045) |
| Drag and drop | `@dnd-kit/core`, `@dnd-kit/sortable`, `@dnd-kit/utilities` (the modes' steps, on pointer events: Tauri's `dragDropEnabled` stays on, so HTML5 drag events never fire on Windows; ADR-0020, U69) |
| 3D | `three` (+ `@types/three`), pinned exactly (the live view's first-person picture; imported only in `packages/ui/src/features/live-view/eyes/`, a chunk that's loaded when the view is opened; ADR-0078) |
| Tests | `vitest`, `jsdom`, `@testing-library/react` (+ its peer `@testing-library/dom`), `@testing-library/user-event`, `msw` with `@msw/playwright` (in the Playwright process only), `@playwright/test` (the installed Edge; for the screenshot baselines, the Chromium of Playwright's own Linux image at the same version, pinned by digest in `deploy/docker/shots.Dockerfile`, ADR-0020, U97, S130), `@types/node` (`apps/desktop`'s e2e config and specs) |
| Lint & format | `@biomejs/biome` |
| Tauri bridge | `@tauri-apps/api` (`apps/desktop` only) |
| Tauri CLI | `@tauri-apps/cli` (`apps/desktop` dev only) |

## Crate registry: one crate per concern
Moved from `CLAUDE.md` (2026-12-31).

**Adding or swapping a dependency is yours to decide:** record it in this file's registry, with one line of why. It needs no ADR of its own. A new pin is at least 7 days old; a security fix may be newer, noted in the PR.
- Before using any crate API, **check it on docs.rs for the pinned version**; for azalea, while it's pinned by commit (ADR-0055, Z2), in its own repository at that commit. These crates changed recently: sqlx 0.9, tonic 0.14 (+ `tonic-prost`), rand 0.10, argon2 0.6, chacha20poly1305 0.11, sha2 0.11, reqwest 0.13, keyring v4, azalea, rhai 1.27.
- The registry's tables (every Rust crate and npm package allowed, by concern) and how to declare a dependency are in `.claude/rules/dependencies.md`.
