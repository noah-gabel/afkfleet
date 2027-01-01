# afkfleet development commands. Keep the command table in .claude/rules/commands.md in sync.
#
# Recipes run in PowerShell 7 on Windows and in sh on Linux CI, so every line
# must work in both: one command per line, no `&&` or `||`, environment
# variables only through just's `export` or `$`-parameters (just exports both,
# so they work in pwsh and sh alike). Anything more complex goes into scripts/.

set windows-shell := ["pwsh", "-NoLogo", "-NoProfile", "-Command"]

export RUSTDOCFLAGS := "-D warnings"

# The desktop app's crate. It ships only for Windows, and on Linux it would need
# WebKitGTK and GTK3, so every workspace-wide Rust recipe leaves it out there. Windows
# covers it: clippy and test on windows-latest, and CI's tauri-build job (ADR-0017).
desktop := "afkfleet-desktop"
linux_exclude := if os() == "linux" { "--exclude " + desktop } else { "" }

# The stable toolchain for `stable-check`, and the crates it checks: every crate
# that doesn't depend on azalea or azalea-auth (the desktop crate only off Linux).
stable := "1.99.0"
stable_crates := "-p fleet-core -p fleet-script -p fleet-textures -p fleet-testkit -p fleet-runtime -p fleet-startup -p fleet-proto -p fleet-server -p fleet-api-types -p fleet-client" +(if os() == "linux" { "" } else { " -p " + desktop })

# The release's image labels (ADR-0022, S22, R24): the release workflow sets them for the whole
# image job, so `just images` and `just test-stack`'s own build make the same image; empty here.
release_version := env_var_or_default("AFKFLEET_IMAGE_VERSION", "")
release_revision := env_var_or_default("AFKFLEET_IMAGE_REVISION", "")
release_created := env_var_or_default("AFKFLEET_IMAGE_CREATED", "")

# The throwaway database `cargo sqlx prepare` checks queries against. Absolute,
# because rustc runs the query macros in the workspace root, not in the crate.
sqlx_db := "sqlite:" + justfile_directory() / "target" / "sqlx-prepare.db"

# List all recipes.
default:
    @just --list

# Formatting, lints, docs, tests, frontend checks and the e2e suite: run before a task is done.
check: fmt-check clippy docs test doctest db-check gen-check testkit-check tauri-check translator-check scripts-test ui-check e2e

# Everything CI runs.
ci: fmt-check clippy docs test-ci db-check migrations-check gen-check testkit-check tauri-check translator-check scripts-test sh-check release-images-check cov cov-desktop deny stable-check gate ui-check ui-audit e2e

# scripts/quick.mjs looks at what changed against origin/main (committed or not) and runs fmt's
# lines, biome (or ui-check, when the frontend changed), the scripts' tests, and clippy and
# nextest, with `clippy`'s flags and `test`'s profile, for the crates that changed and those
# that depend on them (the graph from `cargo metadata`). A manifest, lockfile, toolchain, lint
# or nextest file means every crate. `just quick --plan` prints the crates and the commands and
# runs nothing. CI and `check` do the rest; the slow tests run on GitHub.
# The fast check while you work: format, then clippy and the tests of the crates a change reaches.
quick *args:
    node scripts/quick.mjs {{ linux_exclude }} {{ args }}

# Run nextest for the workspace, or for one crate: `just test fleet-core`.
test crate="":
    cargo nextest run {{ if crate == "" { "--workspace " + linux_exclude } else { "-p " + crate } }}

# They need fleet-mc's test-only `fault-injection` feature (ADR-0011). The server
# image is pulled and the agent's image built first, so neither eats into a timed
# test; AFKFLEET_E2E_IMAGE_BUILT tells the compose e2e test that the image is
# this source's (ADR-0014). `images` builds the three production images for the stack's
# smoke tests, which AFKFLEET_SMOKE_IMAGES_BUILT tells (ADR-0022, S19), and `paper-image`
# the Paper harness the menu tests start (ADR-0049). A failure doesn't end the run:
# every test has its own containers, and one fault shouldn't hide the others.
# Slow tests: containers and a real Minecraft server (needs Docker), one at a time.
test-slow $AFKFLEET_E2E_IMAGE_BUILT="1" $AFKFLEET_SMOKE_IMAGES_BUILT="1": images paper-image
    docker compose --file deploy/compose.dev.yaml pull minecraft
    docker compose --file deploy/compose.dev.yaml build agent
    cargo nextest run --workspace {{ linux_exclude }} --profile slow --no-fail-fast --no-tests=warn --features fleet-mc/fault-injection

# The user's real-account check (ADR-0011): a real token from
# secrets/p1.8-account.txt joins a local online-mode container (needs Docker).
# It needs the user's real credentials, so only the user runs it; the AI never
# does. Create the file right before with the gate crate's fetch-token, from the
# repository's root: cargo run --locked --manifest-path
# spikes/toolchain-check/Cargo.toml --bin fetch-token (docs/development.md).
test-real-account:
    cargo nextest run -p fleet-mc --profile manual

# The user's Microsoft check (ADR-0018): the Microsoft adapter, and the link flow
# through serve's own routes, against the user's own account. The adapter's checks
# stay in memory; the link flow's database is a temporary folder, deleted at every
# end and sealed with a vault key drawn for the run and kept in memory. It prints a link and a code to enter, the deadline,
# then pass or FAIL per step, never a token, a name or a UUID. It needs the user's
# real account, so only the user runs it; the AI never does. `filter` picks one of
# its three tests (`account_check`, `declined_link` or `link_flow`); without it, all
# run in turn. A Bedrock account's check has a recipe of its own.
test-ms-account *filter:
    cargo nextest run -p fleet-server --profile manual --no-capture -E "not test(manual_bedrock_)" {{ filter }}

# The user's Bedrock account check (P18.54): one sign-in at Microsoft with the user's
# own account, then Xbox Live, PlayFab and Minecraft's services up to the token a bot
# would log in to a Bedrock server with. Everything stays in memory, and it joins no
# server. It prints a link and a code to enter, then fixed texts: pass or FAIL, yes or
# no, a range or a rounded time, never a token, a key, the name or the Xbox ID; its last
# lines are the RESULT. It needs the user's real account, so only the user runs it; the
# AI never does. It signs in as the game's Android app. Only if that run says FAILED,
# `nintendo` signs in once as the Switch's, to compare.
test-ms-account-bedrock $AFKFLEET_BEDROCK_CLIENT="android":
    cargo nextest run -p fleet-server --profile manual --no-capture manual_bedrock_sign_in

# The user's Phase 10 check (ADR-0019, S73): in managed mode, a bot with the user's
# own Microsoft account goes Online on a local online-mode Minecraft container
# through the API, and offline through stop (needs Docker). The server and the agent
# run in-process; the database, the PKI and the agent's identity live in a temporary
# folder, deleted at every end, sealed with a vault key drawn for the run and kept in
# memory. It prints a link and a code to enter, then pass or FAIL per step, never a
# token, a name or a UUID. It needs the user's real account, so only the user runs
# it; the AI never does. The image is pulled first, so the pull never eats into the
# timed run.
test-managed-account:
    docker compose --file deploy/compose.dev.yaml pull minecraft
    cargo nextest run -p fleet-integration --profile manual --no-capture manual_managed_bot_goes_online_and_offline

# Coverage, checked against the gates from Plan.md §8.
cov:
    cargo llvm-cov nextest --workspace {{ linux_exclude }} --no-report
    cargo llvm-cov report --summary-only
    cargo llvm-cov report --json --output-path target/coverage.json
    node scripts/coverage-gates.mjs target/coverage.json

# The desktop crate is measured on Windows only, since Linux never builds it (ADR-0017).
# `--no-rustc-wrapper` instruments through RUSTFLAGS: cargo-llvm-cov 0.9.1's rustc wrapper
# leaves the lib's unit-test binary uninstrumented on Windows (no profiler runtime, no
# .profraw), so the in-crate tests wouldn't count (ADR-0017).
# Coverage of the desktop crate (Windows), checked against its gate.
[windows]
cov-desktop:
    cargo llvm-cov nextest -p afkfleet-desktop --no-rustc-wrapper --no-report
    cargo llvm-cov report -p afkfleet-desktop --summary-only
    cargo llvm-cov report -p afkfleet-desktop --json --output-path target/coverage-desktop.json
    node scripts/coverage-gates.mjs --report desktop target/coverage-desktop.json

# Coverage of the desktop crate: measured on Windows only (ADR-0017).
[linux]
cov-desktop:
    @echo "The desktop crate is measured on Windows only: CI runs just cov-desktop in its tauri-build job (ADR-0017)."

# Four passes with the same deny.toml (ADR-0017): the workspace without the desktop
# crate on every target in deny.toml, then the desktop crate alone on Windows, the only
# platform it ships for. Its Linux GTK3 stack is never built or shipped. A new desktop
# target joins the second pass. The third is fuzz/, the cargo-fuzz crate with its own
# lockfile (ADR-0030): its graph holds no dev-dependency, so some ignores match nothing.
# The fourth is spikes/toolchain-check, the gate `just gate` and CI's gate job build and
# run (ADR-0055, Z3), with its own lockfile: its graph is azalea's alone, so some ignores
# match nothing there either.
# Each pass is `--locked`: a lockfile that isn't up to date fails here instead of being
# rewritten unseen, so what was checked is what's committed (fuzz/Cargo.lock still named
# the previous version after a bump; ADR-0035).
# Then scripts/ring-check.mjs, which says what deny.toml can't: `ring` is only in the builds
# that contain fleet-mc, never in the server's or the desktop app's (ADR-0064).
# cargo-deny: advisories, licenses, bans and sources; refuses a stale lockfile.
deny:
    cargo deny --locked --exclude {{ desktop }} check
    cargo deny --locked --manifest-path apps/desktop/src-tauri/Cargo.toml --target x86_64-pc-windows-msvc check -A advisory-not-detected
    cargo deny --locked --manifest-path fuzz/Cargo.toml check -A advisory-not-detected
    cargo deny --locked --manifest-path spikes/toolchain-check/Cargo.toml check -A advisory-not-detected
    node scripts/ring-check.mjs

# Format Rust and frontend code.
fmt:
    cargo fmt --all
    cargo fmt --manifest-path translator/keeper/Cargo.toml
    pnpm exec biome format --write .

# Each run exports into a fresh folder in target/gen/, and only files ts-rs generated
# are ever deleted from packages/ui/src/generated/ (ADR-0015). The gRPC code isn't
# exported or committed: fleet-proto's build script generates it at every build, and a
# snapshot test pins the wire schema it comes from (ADR-0019).
# Export the API's TypeScript types (fleet-api-types) to packages/ui/src/generated/, and
# write the script reference's tables from fleet-script's description of the API
# (docs/scripting.md's marked tables, ADR-0046).
gen:
    cargo run -p fleet-api-types --example typescript -- write packages/ui/src/generated
    cargo run -p fleet-script --example reference -- write docs/scripting.md

# Prepare sqlx's offline query data in crates/fleet-server/.sqlx/ (needs sqlx-cli 0.9.0).
# Run it after changing a query or adding a migration; every build reads that data
# (SQLX_OFFLINE in .cargo/config.toml), and `-- --all-targets` covers the tests' queries.
[working-directory('crates/fleet-server')]
db-prepare $DATABASE_URL=sqlx_db: _sqlx-db
    cargo sqlx prepare -- --all-targets

# Fail if crates/fleet-server/.sqlx/ is missing or differs from a query (the sqlx-offline job).
[working-directory('crates/fleet-server')]
db-check $DATABASE_URL=sqlx_db: _sqlx-db
    cargo sqlx prepare --check -- --all-targets

# Rebuild the throwaway database prepare checks queries against from the migrations.
# Node creates target/ first, which a cold CI cache doesn't have yet.
[working-directory('crates/fleet-server')]
_sqlx-db $DATABASE_URL=sqlx_db:
    node -e "require('node:fs').mkdirSync(process.argv[1], { recursive: true })" "{{ justfile_directory() / 'target' }}"
    cargo sqlx database reset -y

# Fail if packages/ui/src/generated/ isn't exactly a fresh export, or a table of the script
# reference isn't what the description writes (the ts-types-fresh job).
gen-check:
    cargo run -p fleet-api-types --example typescript -- check packages/ui/src/generated
    cargo run -p fleet-script --example reference -- check docs/scripting.md

# Fail if a migration that exists on main was modified, deleted or renamed: merged
# migrations are never edited (ADR-0015). Needs an up-to-date origin/main; CI fetches it.
migrations-check:
    git diff --exit-code --diff-filter=a --name-only origin/main HEAD -- crates/fleet-server/migrations/

# Start the local offline-mode Minecraft server and wait until it's healthy (needs Docker).
mc-up:
    docker compose --file deploy/compose.dev.yaml up --detach --wait --wait-timeout 300 minecraft

# Build the agent's image and start the local server and the agent (deploy/dev/agent.compose.toml) in Docker, then wait until both are healthy.
stack-up:
    docker compose --file deploy/compose.dev.yaml up --build --detach --wait --wait-timeout 300

# Stop the local stack (the server and the agent) and delete the server's world.
mc-down:
    docker compose --file deploy/compose.dev.yaml down --volumes

# The Paper harness (Plan.md P16.1, ADR-0049): its Dockerfile's pins checked first, then
# Paper 26.4.1 and the test plugin, every input pinned and the plugin built offline.
# Build the Paper harness's image as afkfleet-paper:test (needs Docker; test-only).
paper-image:
    node scripts/harness-pins.mjs
    docker build --file deploy/docker/paper.Dockerfile --tag afkfleet-paper:test harness/paper

# For a person's own client: offline mode on 127.0.0.1:25567 alone (deploy/compose.paper.yaml).
# Start the Paper harness for your own client and wait until it's healthy (needs Docker).
paper-up: paper-image
    docker compose --file deploy/compose.paper.yaml up --detach --wait --wait-timeout 300

# Stop the Paper harness and delete its world.
paper-down:
    docker compose --file deploy/compose.paper.yaml down --volumes

# Sum up the clicks the Paper harness logged: how many, the shortest gap, the most in a tick and a second.
paper-clicks:
    node scripts/paper-clicks.mjs

# The Dockerfiles build natively for this machine. The server's and the agent's share their
# chef and planner stages, so the second build reuses those layers (ADR-0022, S13); the
# translator's context is translator/ alone (ADR-0067). Nothing is pushed.
# Build the server's, the agent's and the translator's images as afkfleet-server:dev, afkfleet-agent:dev and afkfleet-translator:dev (needs Docker).
images:
    docker build --file deploy/docker/server.Dockerfile --tag afkfleet-server:dev --build-arg "VERSION={{ release_version }}" --build-arg "REVISION={{ release_revision }}" --build-arg "CREATED={{ release_created }}" .
    docker build --file deploy/docker/agent.Dockerfile --tag afkfleet-agent:dev --build-arg "VERSION={{ release_version }}" --build-arg "REVISION={{ release_revision }}" --build-arg "CREATED={{ release_created }}" .
    docker build --file deploy/docker/translator.Dockerfile --tag afkfleet-translator:dev --build-arg "VERSION={{ release_version }}" --build-arg "REVISION={{ release_revision }}" --build-arg "CREATED={{ release_created }}" translator

# The images are built first, so no build eats into a timed test, and
# AFKFLEET_SMOKE_IMAGES_BUILT tells the tests they're this source's. Every project
# is the tests' own (afkfleet-smoke-*, afkfleet-sftp-test); nothing else is touched.
# CI's Stack workflow sets AFKFLEET_SMOKE_SETUP=host to run deploy/setup.sh itself.
# The stack's smoke tests and the SFTP account's test (needs Docker; ADR-0022, S15, S19).
test-stack $AFKFLEET_SMOKE_IMAGES_BUILT="1": images
    cargo nextest run -p fleet-integration --profile slow -E "test(/slow_(smoke|sftp|ops)_/)"

# The weekly audit's image scan (ADR-0022, U12, U13): each image saved to a file Grype reads,
# so Grype never talks to Docker: afkfleet's three, and Caddy's pinned one, which
# deploy/compose.caddy.yaml and the probe run (fleet-server's tests/compose.rs keeps this
# pin equal to theirs). The first pass lists every finding into target/image-scan/, for the
# job's summary; the second fails on a HIGH or CRITICAL one that a newer package fixes,
# which a digest bump can take in. Needs `just images` first and Grype on PATH (CI
# installs v0.121.0 by its SHA-256).
# Scan the three images and Caddy's with Grype (needs Docker and Grype).
image-scan:
    node -e "require('node:fs').mkdirSync('target/image-scan', { recursive: true })"
    docker pull caddy:2.11.9-alpine@sha256:0bbb055bda6793c999bde78b1b5ce3e89f829fb031af2cf50056ea1246559fee
    docker save --output target/image-scan/server.tar afkfleet-server:dev
    docker save --output target/image-scan/agent.tar afkfleet-agent:dev
    docker save --output target/image-scan/translator.tar afkfleet-translator:dev
    docker save --output target/image-scan/caddy.tar caddy:2.11.9-alpine@sha256:0bbb055bda6793c999bde78b1b5ce3e89f829fb031af2cf50056ea1246559fee
    grype docker-archive:target/image-scan/server.tar --output table --file target/image-scan/server.txt
    grype docker-archive:target/image-scan/agent.tar --output table --file target/image-scan/agent.txt
    grype docker-archive:target/image-scan/translator.tar --output table --file target/image-scan/translator.txt
    grype docker-archive:target/image-scan/caddy.tar --output table --file target/image-scan/caddy.txt
    grype docker-archive:target/image-scan/server.tar --only-fixed --fail-on high
    grype docker-archive:target/image-scan/agent.tar --only-fixed --fail-on high
    grype docker-archive:target/image-scan/translator.tar --only-fixed --fail-on high
    grype docker-archive:target/image-scan/caddy.tar --only-fixed --fail-on high

# The release workflow's push and merge (scripts/release.mjs), run unchanged on tiny stand-in
# images against a registry of the run's own on 127.0.0.1, sent there in GHCR's place
# (ADR-0047). Linux alone: Docker Desktop's daemon can't reach that registry. Part of `ci` and
# CI's release-images job, on the release's merge runner; not of `check`.
# Rehearse the release's push and merge against a local registry (needs Docker, on Linux).
release-images-check:
    node scripts/release-images-check.mjs

# The scripts an operator runs on the host are POSIX sh, as dash and busybox run them
# (ADR-0022, S18, U15). Part of `ci` and CI's frontend job, which installs ShellCheck
# 0.11.0 by its SHA-256; not of `check`, since this PC has no ShellCheck.
# Check the host's shell scripts with ShellCheck (needs ShellCheck).
sh-check:
    shellcheck --shell=sh deploy/setup.sh deploy/files.sh deploy/host/sftp-backups.sh translator/planted/check.sh translator/planted/copied.sh

# The database path, the vault key's path and the PKI's four paths must be absolute, which
# a committed config can't hold for every machine, so the recipe passes them:
# target/dev-server/afkfleet.db, target/dev-server/vault-key-1 and target/dev-server/pki/
# by default, or the absolute paths given. The server refuses a missing folder, so Node
# creates it first, and the vault key when it's missing (never overwritten, never
# printed; ADR-0016), then the PKI with `pki init` when its files are missing, for
# localhost, 127.0.0.1 and ::1 (never overwritten; ADR-0019). Never read the key files.
# With the PKI, [grpc] is on: the agents' port listens on 127.0.0.1:7443.
# No exit message: on Windows, Ctrl+C reaches just and PowerShell too, so just would
# call a clean stop a failure. The server logs its own errors and exit code.
# Run the server with deploy/dev/server.toml (dev mode), a database, a vault key and a PKI in target/dev-server/.
[no-exit-message]
dev-server $AFKFLEET_SERVER__DATABASE__PATH=(justfile_directory() / "target" / "dev-server" / "afkfleet.db") $AFKFLEET_SERVER__VAULT__MASTER_KEY_FILES__1=(justfile_directory() / "target" / "dev-server" / "vault-key-1") $AFKFLEET_SERVER__GRPC__CA_CERT_FILE=(justfile_directory() / "target" / "dev-server" / "pki" / "ca.crt") $AFKFLEET_SERVER__GRPC__CA_KEY_FILE=(justfile_directory() / "target" / "dev-server" / "pki" / "ca.key") $AFKFLEET_SERVER__GRPC__SERVER_CERT_FILE=(justfile_directory() / "target" / "dev-server" / "pki" / "server.crt") $AFKFLEET_SERVER__GRPC__SERVER_KEY_FILE=(justfile_directory() / "target" / "dev-server" / "pki" / "server.key"):
    node -e "require('node:fs').mkdirSync(require('node:path').dirname(process.argv[1]), { recursive: true })" "{{ AFKFLEET_SERVER__DATABASE__PATH }}"
    node scripts/dev-vault-key.mjs "{{ AFKFLEET_SERVER__VAULT__MASTER_KEY_FILES__1 }}"
    node scripts/dev-pki.mjs deploy/dev/server.toml "{{ AFKFLEET_SERVER__GRPC__CA_CERT_FILE }}" "{{ AFKFLEET_SERVER__GRPC__CA_KEY_FILE }}" "{{ AFKFLEET_SERVER__GRPC__SERVER_CERT_FILE }}" "{{ AFKFLEET_SERVER__GRPC__SERVER_KEY_FILE }}"
    cargo run -p fleet-server --bin afkfleet-server -- serve --config deploy/dev/server.toml

# An enrollment token from the server's host (ADR-0019, U3), for dev-server's database and
# PKI (the same paths): the bundle alone on stdout, so `$bundle = just dev-enrollment-token`
# takes it whole; its expiry and the CA's fingerprint on stderr. It never creates or
# migrates the database, and works while dev-server runs. Never print or paste the bundle
# anywhere else: it's a secret for 15 minutes.
# No exit message: the command prints its own error line and exit code.
# Create an enrollment token in dev-server's database and print its bundle.
[no-exit-message]
dev-enrollment-token $AFKFLEET_SERVER__DATABASE__PATH=(justfile_directory() / "target" / "dev-server" / "afkfleet.db") $AFKFLEET_SERVER__VAULT__MASTER_KEY_FILES__1=(justfile_directory() / "target" / "dev-server" / "vault-key-1") $AFKFLEET_SERVER__GRPC__CA_CERT_FILE=(justfile_directory() / "target" / "dev-server" / "pki" / "ca.crt") $AFKFLEET_SERVER__GRPC__CA_KEY_FILE=(justfile_directory() / "target" / "dev-server" / "pki" / "ca.key") $AFKFLEET_SERVER__GRPC__SERVER_CERT_FILE=(justfile_directory() / "target" / "dev-server" / "pki" / "server.crt") $AFKFLEET_SERVER__GRPC__SERVER_KEY_FILE=(justfile_directory() / "target" / "dev-server" / "pki" / "server.key"):
    cargo run --quiet -p fleet-server --bin afkfleet-server -- agent create-enrollment-token --config deploy/dev/server.toml

# Enrolls a dev agent with dev-server, its bundle piped in: `$bundle | just dev-enroll`.
# deploy/dev/agent.managed.toml dials 127.0.0.1:7443 and pins dev-server's CA; the agent's
# key and certificate go into `dir` (target/dev-agent by default, created when missing),
# owner-only, and are never replaced: enrolling again needs another folder, or the old
# files moved away (ADR-0019, S18). Never open agent.key.
# One line on purpose: every recipe line gets just's stdin, so an earlier line could take
# the bundle. scripts/dev-enroll.mjs creates the folder and runs the agent's enroll on its
# own stdin, stdout and stderr.
# No exit message: the command prints its own lines and exit code.
# Enroll a dev agent with dev-server, its bundle on stdin.
[no-exit-message]
dev-enroll dir=(justfile_directory() / "target" / "dev-agent") $AFKFLEET_AGENT__CONTROL_PLANE__CA_CERT_FILE=(justfile_directory() / "target" / "dev-server" / "pki" / "ca.crt") $AFKFLEET_AGENT__CONTROL_PLANE__CERT_FILE=(dir / "agent.crt") $AFKFLEET_AGENT__CONTROL_PLANE__KEY_FILE=(dir / "agent.key"):
    node scripts/dev-enroll.mjs deploy/dev/agent.managed.toml "{{ dir }}"

# No exit message: on Windows, Ctrl+C reaches just and PowerShell too, so just
# would call a clean stop a failure. The agent logs its own errors and exit code.
# The identity is the one `dev-enroll` left in `dir` (target/dev-agent by default), with
# dev-server's CA; its heartbeat file goes into `dir` too (ADR-0019, S71). Its bots dial
# only public addresses and 127.0.0.1.
# Run a managed agent with deploy/dev/agent.managed.toml against dev-server's control plane.
[no-exit-message]
dev-managed-agent dir=(justfile_directory() / "target" / "dev-agent") $AFKFLEET_AGENT__CONTROL_PLANE__CA_CERT_FILE=(justfile_directory() / "target" / "dev-server" / "pki" / "ca.crt") $AFKFLEET_AGENT__CONTROL_PLANE__CERT_FILE=(dir / "agent.crt") $AFKFLEET_AGENT__CONTROL_PLANE__KEY_FILE=(dir / "agent.key") $AFKFLEET_AGENT__RUNTIME__HEARTBEAT_FILE=(dir / "agent.alive"):
    cargo run -p fleet-agent --bin afkfleet-agent -- run --config deploy/dev/agent.managed.toml

# No exit message: the console prints its own errors, and on Windows Ctrl+C reaches just
# and PowerShell too. It needs a terminal, so the AI never runs it.
# The password and the 2FA code are typed hidden, never an argument (ADR-0019,
# S71); a user without 2FA sets it up in `just dev-app` first. `server` is dev-server's API.
# A console for dev-server's bot, mode and admin endpoints: bots, bot, offline, server, mode,
# start, stop, chat, command, history, modes, new-mode, edit-mode, delete-mode, events, users,
# audit, agents, release, held, shared, leave, servers, new-server, edit-server, delete-server,
# preview-formats, quit. `events` runs over fleet-client's own
# socket, so it works over https too and never sees a ticket or a token (ADR-0020, R80).
[no-exit-message]
dev-bots username server="http://127.0.0.1:8080":
    cargo run --quiet -p fleet-client --example dev-bots -- "{{ username }}" "{{ server }}"

# The dev database's Owner, through `user create-owner` with the password typed twice
# at the terminal. It passes the same paths as dev-server: the dev config's validation
# needs the vault key's path too, though create-owner never reads the key (ADR-0016).
# No exit message: the command prints its own error line and exit code.
# Create the Owner `username` in dev-server's database.
[no-exit-message]
dev-owner username $AFKFLEET_SERVER__DATABASE__PATH=(justfile_directory() / "target" / "dev-server" / "afkfleet.db") $AFKFLEET_SERVER__VAULT__MASTER_KEY_FILES__1=(justfile_directory() / "target" / "dev-server" / "vault-key-1"):
    node -e "require('node:fs').mkdirSync(require('node:path').dirname(process.argv[1]), { recursive: true })" "{{ AFKFLEET_SERVER__DATABASE__PATH }}"
    cargo run -p fleet-server --bin afkfleet-server -- user create-owner --config deploy/dev/server.toml --username "{{ username }}"

# `agent list` on dev-server's database: every agent with its ID, name, state (enabled,
# expired or disabled), capacity, version, last sign of life, certificate expiry and
# enrollment, tab-separated after a header. It passes the same paths as dev-server (the dev
# config's validation needs the vault key's path; nothing reads the key), never creates or
# migrates the database, and works while dev-server runs (ADR-0019). No exit message: the
# command prints its own error line and exit code.
# List dev-server's agents.
[no-exit-message]
dev-agents $AFKFLEET_SERVER__DATABASE__PATH=(justfile_directory() / "target" / "dev-server" / "afkfleet.db") $AFKFLEET_SERVER__VAULT__MASTER_KEY_FILES__1=(justfile_directory() / "target" / "dev-server" / "vault-key-1"):
    cargo run --quiet -p fleet-server --bin afkfleet-server -- agent list --config deploy/dev/server.toml

# `agent disable --id id` on dev-server's database: the agent is disabled for good, every
# certificate it holds revoked and its name free for a new enrollment; a running dev-server
# ends its stream within 10 s (ADR-0019, U8). The same paths as dev-agents. No exit message:
# the command prints its own result, error line and exit code.
# Disable dev-server's agent `id` for good.
[no-exit-message]
dev-disable-agent id $AFKFLEET_SERVER__DATABASE__PATH=(justfile_directory() / "target" / "dev-server" / "afkfleet.db") $AFKFLEET_SERVER__VAULT__MASTER_KEY_FILES__1=(justfile_directory() / "target" / "dev-server" / "vault-key-1"):
    cargo run --quiet -p fleet-server --bin afkfleet-server -- agent disable --config deploy/dev/server.toml --id "{{ id }}"

# `agent release --id id` on dev-server's database: every bot of the disabled agent `id`, and
# every record of a bot it may still run, is cleared, so a running dev-server places the bots
# on other agents within 30 s. Refused while the agent is enabled. Only once its host and its
# bots are stopped (ADR-0019, S32). The same paths as dev-agents. No exit message: the command
# prints its own result, error line and exit code.
# Release dev-server's disabled agent `id`'s bots.
[no-exit-message]
dev-release-agent id $AFKFLEET_SERVER__DATABASE__PATH=(justfile_directory() / "target" / "dev-server" / "afkfleet.db") $AFKFLEET_SERVER__VAULT__MASTER_KEY_FILES__1=(justfile_directory() / "target" / "dev-server" / "vault-key-1"):
    cargo run --quiet -p fleet-server --bin afkfleet-server -- agent release --config deploy/dev/server.toml --id "{{ id }}"

# One backup of dev-server's database into target/dev-server/backups/, which it creates
# (ADR-0022, S5): `afkfleet-server backup` with dev-server's paths, beside a running
# dev-server or not. It prints the backup's path; the backups hold the dev database, and
# the older ones past the 14 kept are removed. No exit message: the command prints its own.
# Take one backup of dev-server's database.
[no-exit-message]
dev-backup $AFKFLEET_SERVER__DATABASE__PATH=(justfile_directory() / "target" / "dev-server" / "afkfleet.db") $AFKFLEET_SERVER__VAULT__MASTER_KEY_FILES__1=(justfile_directory() / "target" / "dev-server" / "vault-key-1") $AFKFLEET_SERVER__DATABASE__BACKUP_DIR=(justfile_directory() / "target" / "dev-server" / "backups"):
    node -e "require('node:fs').mkdirSync(process.argv[1], { recursive: true })" "{{ AFKFLEET_SERVER__DATABASE__BACKUP_DIR }}"
    cargo run --quiet -p fleet-server --bin afkfleet-server -- backup --config deploy/dev/server.toml

# `vault status` on dev-server's database with its key 1: what each key ID seals, read from
# the envelopes' headers. It reads no key file and never creates or migrates the database
# (ADR-0018). No exit message: the command prints its own report, error line and exit code
# (3 when a secret names a key that isn't configured).
# Show what dev-server's vault keys seal.
[no-exit-message]
dev-vault-status $AFKFLEET_SERVER__DATABASE__PATH=(justfile_directory() / "target" / "dev-server" / "afkfleet.db") $AFKFLEET_SERVER__VAULT__MASTER_KEY_FILES__1=(justfile_directory() / "target" / "dev-server" / "vault-key-1"):
    cargo run -p fleet-server --bin afkfleet-server -- vault status --config deploy/dev/server.toml

# The rotation check on a copy (Phase 9's DoD; ADR-0018). Stop dev-server first: the copy
# is refused while dev-server's database has a -wal file, and when target/dev-server/rotation/
# exists (nothing is ever deleted or overwritten). Then a second dev key, vault-key-2, is
# created when it's missing (never overwritten, never printed; never read it), and
# `vault rotate-key` re-encrypts the copy's secrets under it, with keys 1 and 2 configured.
# The paths are dev-server's database, the copy, and the two key files.
# Copy dev-server's database and rotate the copy's vault key to a new key 2.
[no-exit-message]
dev-rotate-key source=(justfile_directory() / "target" / "dev-server" / "afkfleet.db") $AFKFLEET_SERVER__DATABASE__PATH=(justfile_directory() / "target" / "dev-server" / "rotation" / "afkfleet.db") $AFKFLEET_SERVER__VAULT__MASTER_KEY_FILES__1=(justfile_directory() / "target" / "dev-server" / "vault-key-1") $AFKFLEET_SERVER__VAULT__MASTER_KEY_FILES__2=(justfile_directory() / "target" / "dev-server" / "vault-key-2") $AFKFLEET_SERVER__VAULT__ACTIVE_KEY_ID="2":
    node scripts/dev-rotation.mjs copy "{{ source }}" "{{ AFKFLEET_SERVER__DATABASE__PATH }}"
    node scripts/dev-vault-key.mjs "{{ AFKFLEET_SERVER__VAULT__MASTER_KEY_FILES__2 }}"
    cargo run -p fleet-server --bin afkfleet-server -- vault rotate-key --config deploy/dev/server.toml

# The rotated copy, served with key 2 only, so logging in with 2FA proves the secrets open
# without key 1. It refuses to start without the copy, since serve would create an empty
# database. No exit message, as for dev-server. Don't run it beside dev-server: both use
# 127.0.0.1:8080.
# Run the server on dev-rotate-key's copy with key 2 only.
[no-exit-message]
dev-server-rotated $AFKFLEET_SERVER__DATABASE__PATH=(justfile_directory() / "target" / "dev-server" / "rotation" / "afkfleet.db") $AFKFLEET_SERVER__VAULT__MASTER_KEY_FILES__2=(justfile_directory() / "target" / "dev-server" / "vault-key-2") $AFKFLEET_SERVER__VAULT__ACTIVE_KEY_ID="2":
    node scripts/dev-rotation.mjs check "{{ AFKFLEET_SERVER__DATABASE__PATH }}"
    cargo run -p fleet-server --bin afkfleet-server -- serve --config deploy/dev/server.toml

# No exit message: on Windows, Ctrl+C reaches just and PowerShell too, so just
# would call a clean stop a failure. The agent logs its own errors and exit code.
# Run the agent with deploy/dev/agent.toml: three bots against `just mc-up`'s server.
[no-exit-message]
dev-agent:
    cargo run -p fleet-agent --bin afkfleet-agent -- run --config deploy/dev/agent.toml

# No exit message: the script prints its own verdict and errors, and on Windows
# Ctrl+C reaches just and PowerShell too. Its exit code: 0 PASS, 1 FAIL, 2 not judged.
# The DoD demo: the compose agent's bots for `minutes` with one server restart, then a summary and a verdict.
[no-exit-message]
demo-agent minutes="60":
    node scripts/demo-agent.mjs --minutes {{ minutes }}

# No exit message: on Windows, Ctrl+C reaches just and PowerShell too, so just would
# call a clean stop a failure. `just dev-app next` opens the new interface in place of today's
# (docs/design/build-plan.md, ADR-0083): the same app with another page, which nothing that ships
# holds. Changing from one to the other compiles the app's own crate again.
# Run the desktop app in development mode: Vite's dev server and the app, with hot reload.
[no-exit-message]
dev-app interface="today":
    node scripts/dev-app.mjs "{{ interface }}"

# The release exe lands in target/release/; `just app-build --debug` builds a debug exe
# with the embedded frontend and the release CSP, plus devtools, in target/debug/.
# Build the desktop app's exe (no installer): the frontend, then the Rust side.
app-build *args:
    pnpm --filter @afkfleet/desktop tauri build {{ args }}

# The NSIS installer, target/release/bundle/nsis/afkfleet_X.Y.Z_x64-setup.exe: built with no
# signing key (it refuses one in the environment) and no updater signature, then its SHA-256 and
# name printed as SHA256SUMS lists them (ADR-0022, S22, U1, U31). Beside the exe it installs the
# licence notices of everything in the app (scripts/notices.mjs, which needs cargo-about) and our
# licence. The AI builds it and never runs it; signing it for the updater is the maintainer's step
# on their own PC (docs/releasing.md).
app-installer:
    node scripts/app-installer.mjs

# The user only; the AI never runs it. Signs a release's installer for the updater on the
# maintainer's PC: the key by its path, outside the repository; the password typed hidden and
# handed to the CLI in its environment alone; the signature bound to the version. Prints only the
# signature file's path, latest.json beside it, in target/updater-sign/v<version>/ (ADR-0022,
# S24, U1; docs/releasing.md).
updater-sign key installer sha256 version:
    node scripts/updater-sign.mjs "{{ key }}" "{{ installer }}" "{{ sha256 }}" "{{ version }}"

# The user only; the AI never runs it. Rehearses an update on this PC with a throwaway key: two
# debug installers of "afkfleet rehearsal" (an identifier and a product of their own, so they never
# touch the installed afkfleet), 0.0.2 signed and served on loopback until Ctrl+C, and the steps
# printed (ADR-0022, R20).
update-rehearsal:
    node scripts/update-rehearsal.mjs

# The debug exe the AI launches, under its own identifier from its very first launch, so it can
# never reach the user's running app, its single-instance lock, its profile or its Credential
# Manager entries (ADR-0020, U87). The config's path is absolute, as the CLI may change folders.
# Every debug build writes the same exe in target/debug/, and `just test` rewrites it under the
# real identifier, so the second line copies this one to target/app-check/afkfleet-check.exe, the
# only file the AI launches, and refuses any other identifier (S99).
app-build-check:
    pnpm --filter @afkfleet/desktop tauri build --debug --no-bundle --config "{{ justfile_directory() }}/apps/desktop/src-tauri/tauri.check.conf.json"
    node scripts/app-check.mjs

# Render the desktop app's icon.ico from apps/desktop/src-tauri/icons/ at every Windows size (needs pnpm install).
icons:
    node scripts/icons.mjs

# --- The definition of done's checks with a real account (ADR-0020, U1, U33, U50-U52, S72, S134, S135) ---
# Phase 11's first check and M's 24-hour run. THE USER ONLY: the AI never runs a dod-*
# recipe, and never reads, lists or prints anything in target/dod-run/, which holds the
# user's real account, sealed, next to the vault key that opens it, the PKI and the agent's
# identity, and the 24-hour run's logs. Every path is a parameter under target/dod-run/;
# every binary is a release build (`--release`, so a long run's exes never block debug
# builds) logging at info, so no chat text is printed or kept (chat is logged only at
# debug). Their own ports, so they run beside the
# dev stack: HTTP 127.0.0.1:8090, gRPC 127.0.0.1:7453, Minecraft 127.0.0.1:25566. Nothing
# secret is ever an argument: dod-owner asks for the password hidden, and dod-enroll reads
# the bundle from stdin. The steps are docs/development.md's "The DoD's first check" and
# "The DoD's 24-hour run".

# The user only: start the DoD checks' online-mode Minecraft server and wait until it's healthy (needs Docker).
dod-mc-up:
    docker compose --file deploy/compose.dod.yaml up --detach --wait --wait-timeout 300 minecraft

# The user only: remove the DoD checks' Minecraft server with its world, which holds the player's name.
dod-mc-down:
    docker compose --file deploy/compose.dod.yaml down --volumes

# Exactly what dod-server, dod-owner, dod-enrollment-token, dod-enroll and dod-agent run, so
# none of them builds while an enrollment token's 15 minutes run (PR #78's review). It touches
# nothing in target/dod-run/; the first builds take minutes, and cargo shows its progress.
# The user only: build the DoD checks' release server and agent before the stack starts.
dod-build:
    cargo build --release -p fleet-server --bin afkfleet-server
    cargo build --release -p fleet-agent --bin afkfleet-agent

# As dev-server, with deploy/dod/server.toml: Node creates the folder, the vault key when
# it's missing (never overwritten, never printed) and the PKI with `pki init` when its files
# are missing, for localhost, 127.0.0.1 and ::1 (never overwritten). Then `migrate` creates
# the database when it's missing: this server isn't in dev mode, so serve refuses to start
# without the file (ADR-0033). [grpc] is on, on
# 127.0.0.1:7453. It logs JSON at info through scripts/dod-log.mjs, which keeps each start's
# lines in `logs` for just dod-log-check and shows them readable in the terminal (S134, U132).
# No exit message: on Windows, Ctrl+C reaches just and PowerShell too.
# The user only: run the DoD checks' server with deploy/dod/server.toml, its database, vault key, PKI and logs in target/dod-run/.
[no-exit-message]
dod-server logs=(justfile_directory() / "target" / "dod-run" / "logs") $AFKFLEET_SERVER__DATABASE__PATH=(justfile_directory() / "target" / "dod-run" / "afkfleet.db") $AFKFLEET_SERVER__VAULT__MASTER_KEY_FILES__1=(justfile_directory() / "target" / "dod-run" / "vault-key-1") $AFKFLEET_SERVER__GRPC__CA_CERT_FILE=(justfile_directory() / "target" / "dod-run" / "pki" / "ca.crt") $AFKFLEET_SERVER__GRPC__CA_KEY_FILE=(justfile_directory() / "target" / "dod-run" / "pki" / "ca.key") $AFKFLEET_SERVER__GRPC__SERVER_CERT_FILE=(justfile_directory() / "target" / "dod-run" / "pki" / "server.crt") $AFKFLEET_SERVER__GRPC__SERVER_KEY_FILE=(justfile_directory() / "target" / "dod-run" / "pki" / "server.key") $AFKFLEET_SERVER__LOG__FILTER="info" $AFKFLEET_SERVER__LOG__FORMAT="json":
    node -e "require('node:fs').mkdirSync(require('node:path').dirname(process.argv[1]), { recursive: true })" "{{ AFKFLEET_SERVER__DATABASE__PATH }}"
    node scripts/dev-vault-key.mjs "{{ AFKFLEET_SERVER__VAULT__MASTER_KEY_FILES__1 }}"
    node scripts/dev-pki.mjs --release deploy/dod/server.toml "{{ AFKFLEET_SERVER__GRPC__CA_CERT_FILE }}" "{{ AFKFLEET_SERVER__GRPC__CA_KEY_FILE }}" "{{ AFKFLEET_SERVER__GRPC__SERVER_CERT_FILE }}" "{{ AFKFLEET_SERVER__GRPC__SERVER_KEY_FILE }}"
    cargo run --release -p fleet-server --bin afkfleet-server -- migrate --config deploy/dod/server.toml
    node scripts/dod-log.mjs "{{ logs }}" server cargo run --release -p fleet-server --bin afkfleet-server -- serve --config deploy/dod/server.toml

# `user create-owner` with the password typed twice at the terminal, hidden; never an
# argument. The same six paths as dod-server: deploy/dod/server.toml sets [grpc] bind, so
# its validation needs them all, though create-owner reads no key (R126). No exit message:
# the command prints its own error line and exit code.
# The user only: create the Owner `username` in the DoD checks' database.
[no-exit-message]
dod-owner username $AFKFLEET_SERVER__DATABASE__PATH=(justfile_directory() / "target" / "dod-run" / "afkfleet.db") $AFKFLEET_SERVER__VAULT__MASTER_KEY_FILES__1=(justfile_directory() / "target" / "dod-run" / "vault-key-1") $AFKFLEET_SERVER__GRPC__CA_CERT_FILE=(justfile_directory() / "target" / "dod-run" / "pki" / "ca.crt") $AFKFLEET_SERVER__GRPC__CA_KEY_FILE=(justfile_directory() / "target" / "dod-run" / "pki" / "ca.key") $AFKFLEET_SERVER__GRPC__SERVER_CERT_FILE=(justfile_directory() / "target" / "dod-run" / "pki" / "server.crt") $AFKFLEET_SERVER__GRPC__SERVER_KEY_FILE=(justfile_directory() / "target" / "dod-run" / "pki" / "server.key") $AFKFLEET_SERVER__LOG__FILTER="info":
    node -e "require('node:fs').mkdirSync(require('node:path').dirname(process.argv[1]), { recursive: true })" "{{ AFKFLEET_SERVER__DATABASE__PATH }}"
    cargo run --release -p fleet-server --bin afkfleet-server -- user create-owner --config deploy/dod/server.toml --username "{{ username }}"

# The bundle alone on stdout, so `$bundle = just dod-enrollment-token` takes it whole; its
# expiry and the CA's fingerprint on stderr, with cargo's progress (not quiet: run dod-build
# first, so no build waits while the token's 15 minutes run). Never print or paste the bundle anywhere else:
# it's a secret for 15 minutes. The same six paths as dod-server (R126). No exit message:
# the command prints its own error line and exit code.
# The user only: create an enrollment token in the DoD checks' database and print its bundle.
[no-exit-message]
dod-enrollment-token $AFKFLEET_SERVER__DATABASE__PATH=(justfile_directory() / "target" / "dod-run" / "afkfleet.db") $AFKFLEET_SERVER__VAULT__MASTER_KEY_FILES__1=(justfile_directory() / "target" / "dod-run" / "vault-key-1") $AFKFLEET_SERVER__GRPC__CA_CERT_FILE=(justfile_directory() / "target" / "dod-run" / "pki" / "ca.crt") $AFKFLEET_SERVER__GRPC__CA_KEY_FILE=(justfile_directory() / "target" / "dod-run" / "pki" / "ca.key") $AFKFLEET_SERVER__GRPC__SERVER_CERT_FILE=(justfile_directory() / "target" / "dod-run" / "pki" / "server.crt") $AFKFLEET_SERVER__GRPC__SERVER_KEY_FILE=(justfile_directory() / "target" / "dod-run" / "pki" / "server.key") $AFKFLEET_SERVER__LOG__FILTER="info":
    cargo run --release -p fleet-server --bin afkfleet-server -- agent create-enrollment-token --config deploy/dod/server.toml

# `$bundle | just dod-enroll`: deploy/dod/agent.toml dials 127.0.0.1:7453 and pins
# dod-server's CA; the key and certificate go into `dir`, owner-only, and are never
# replaced. One line on purpose: every recipe line gets just's stdin, so an earlier line
# could take the bundle. No exit message: the command prints its own lines and exit code.
# The user only: enroll the DoD checks' agent with dod-server, its bundle on stdin.
[no-exit-message]
dod-enroll dir=(justfile_directory() / "target" / "dod-run" / "agent") $AFKFLEET_AGENT__CONTROL_PLANE__CA_CERT_FILE=(justfile_directory() / "target" / "dod-run" / "pki" / "ca.crt") $AFKFLEET_AGENT__CONTROL_PLANE__CERT_FILE=(dir / "agent.crt") $AFKFLEET_AGENT__CONTROL_PLANE__KEY_FILE=(dir / "agent.key") $AFKFLEET_AGENT__LOG__FILTER="info":
    node scripts/dev-enroll.mjs --release deploy/dod/agent.toml "{{ dir }}"

# The identity dod-enroll left, with dod-server's CA; its heartbeat file, which dod-clean
# checks, goes into `dir` too. Its bot dials only 127.0.0.1 (dod-mc-up's server), never a
# public address (U50): the recipe exports public_targets false itself, as the log filter,
# so a variable in the shell can't flip it (PR #78's review). It logs JSON at info through
# scripts/dod-log.mjs into `logs`, as dod-server does (S134, U132). No exit message: on
# Windows, Ctrl+C reaches just and PowerShell too.
# The user only: run the DoD checks' agent with deploy/dod/agent.toml against dod-server, its logs in target/dod-run/logs/.
[no-exit-message]
dod-agent dir=(justfile_directory() / "target" / "dod-run" / "agent") logs=(justfile_directory() / "target" / "dod-run" / "logs") $AFKFLEET_AGENT__CONTROL_PLANE__CA_CERT_FILE=(justfile_directory() / "target" / "dod-run" / "pki" / "ca.crt") $AFKFLEET_AGENT__CONTROL_PLANE__CERT_FILE=(dir / "agent.crt") $AFKFLEET_AGENT__CONTROL_PLANE__KEY_FILE=(dir / "agent.key") $AFKFLEET_AGENT__RUNTIME__HEARTBEAT_FILE=(dir / "agent.alive") $AFKFLEET_AGENT__CONTROL_PLANE__PUBLIC_TARGETS="false" $AFKFLEET_AGENT__LOG__FILTER="info" $AFKFLEET_AGENT__LOG__FORMAT="json":
    node scripts/dod-log.mjs "{{ logs }}" agent cargo run --release -p fleet-agent --bin afkfleet-agent -- run --config deploy/dod/agent.toml

# app-build first (the release exe), then the exe itself: a GUI app, so the recipe returns
# once it starts (R125). Close every other afkfleet window first: a second start only
# brings the first forward.
# The user only: build and start the release app for the DoD checks' server.
dod-app: app-build
    @echo "Enter http://127.0.0.1:8090 as the server's address in the app."
    target/release/afkfleet-desktop.exe

# The 24-hour run's verdict from the files scripts/dod-log.mjs left in `dir` (S135): it prints
# only counts, afkfleet's own fixed messages, bot numbers and times from the first session,
# never a value, a name or a path, then PASS or FAIL with the reasons. Run it once dod-agent
# and dod-server are stopped, before dod-clean, which deletes the logs. No exit message: the
# script prints its own lines.
# The user only: check the DoD's 24-hour run by its logs in target/dod-run/logs/.
[no-exit-message]
dod-log-check dir=(justfile_directory() / "target" / "dod-run" / "logs"):
    node scripts/dod-log-check.mjs "{{ dir }}"

# Only this repository's target/dod-run; it refuses while dod-server or dod-agent runs, or
# a link in the way, each saying what to do, and never touches Docker (U52). No exit
# message: the script prints its own lines.
# The user only: delete target/dod-run/ once the DoD is finished (after unlinking the account in the app).
[no-exit-message]
dod-clean dir=(justfile_directory() / "target" / "dod-run"):
    node scripts/dod-clean.mjs "{{ dir }}"

# Frontend unit and component tests (Vitest), in every package that has them.
ui-test:
    pnpm -r --if-present run test

# The shipped bundles are built as they ship (the desktop app's frontend, packages/ui's web
# entry) into target/e2e/, then the two interfaces' e2e bundles; the guard checks that neither the
# e2e build nor the new interface reached what ships (scripts/e2e-bundle-guard.mjs), then Playwright runs the specs in the installed
# Edge under the release CSP, its pages answered from the e2e bundles on disk inside the
# browser's routing, with no server (Plan.md P8.9, ADR-0017). Edge must be installed; nothing
# is downloaded.
# End-to-end tests (Playwright, Edge) against the e2e build.
e2e:
    pnpm --filter @afkfleet/desktop exec vite build --outDir ../../target/e2e/shipped-desktop --emptyOutDir
    pnpm --filter @afkfleet/ui exec vite build --outDir ../../target/e2e/shipped-ui --emptyOutDir
    pnpm --filter @afkfleet/desktop run e2e:build
    node scripts/e2e-bundle-guard.mjs
    pnpm --filter @afkfleet/desktop exec playwright test

# The screenshot baselines (ADR-0020, U97, U125, S130): the theme sweep's rows in Playwright's
# pinned Linux image, built from deploy/docker/shots.Dockerfile with no network, so this PC and
# CI make the same pixels. Outside `check` and `ci`, as `test-slow` is; the Screenshots workflow
# runs it (U118). A failed shot leaves its expected, actual and diff images in target/shots/results/.
# Compare the screenshot baselines in Playwright's pinned Linux image (needs Docker).
shots:
    node scripts/shots.mjs compare

# Write the screenshot baselines that changed or are missing (needs Docker); read each changed PNG
# before committing it (.claude/rules/testing.md).
shots-update:
    node scripts/shots.mjs update

# --- Building blocks of `check` and `ci` (CI runs them as separate jobs) ---

# Check Rust formatting.
fmt-check:
    cargo fmt --all --check

# Clippy with all workspace lints, warnings denied.
clippy:
    cargo clippy --workspace {{ linux_exclude }} --all-targets --all-features -- -D warnings

# Build the docs with warnings denied (RUSTDOCFLAGS above).
docs:
    cargo doc --no-deps --workspace {{ linux_exclude }}

# The desktop crate stays out of every doctest run, on Windows too: tauri-build links the
# VC++ runtime statically by putting a stub msvcrt.lib in its build output, and cargo
# hands every build script's link paths to every doctest, which then can't link. It has
# no doctests (ADR-0017).
# Doctests; nextest doesn't run them.
doctest:
    cargo test --workspace --exclude {{ desktop }} --doc

# Doctests leave the desktop crate out everywhere (see `doctest`).
# Tests with the CI profile (JUnit, no retries), then doctests.
test-ci:
    cargo nextest run --workspace {{ linux_exclude }} --profile ci
    cargo test --workspace --exclude {{ desktop }} --doc

# CI runs the Windows tests in three parts, side by side (ci.yml's test-windows job). nextest's
# `slice:` takes every third test of the whole list, after the profile's filter, so parts 1, 2
# and 3 together run each test of test-ci's first line exactly once. The doctests aren't
# nextest's: the first part runs `doctest` beside its own. scripts/ci-windows-parts.test.mjs
# holds this line, the parts and the required check together.
# One of the three parts of test-ci's tests: `just test-ci-part 2`.
test-ci-part part:
    cargo nextest run --workspace {{ linux_exclude }} --profile ci --partition slice:{{ part }}/3

# `spikes/toolchain-check` is no member of the workspace, so nothing else builds it. A
# pin that fails here isn't merged (ADR-0055, Z3). The second line runs the unit tests of
# the crate's fetch-token, the real-account check's token step: they reach no network.
# The gate an azalea version passes: the packets and the numbers only azalea can get right.
gate:
    cargo test --locked --manifest-path spikes/toolchain-check/Cargo.toml --test gate
    cargo test --locked --manifest-path spikes/toolchain-check/Cargo.toml --bin fetch-token

# The workspace crates that must also build on stable Rust.
stable-check:
    cargo +{{ stable }} check {{ stable_crates }} --all-targets

# No workspace member may depend on fleet-testkit outside its dev-dependencies,
# because its SeededRandom isn't secure (ADR-0015). Cargo resolves the dependency
# graph; the script fails on any other dependent and on output it can't read.
testkit-check:
    node scripts/testkit-check.mjs

# translator/keeper is no member of the workspace: it has no dependency, so the translator's
# image builds and tests it offline from translator/ alone (ADR-0067). The image's build runs
# its tests too, on Linux; the plugin's and the whole translator's run nowhere else.
# The translator's keeper: formatting, clippy, docs and its tests.
translator-check:
    cargo fmt --manifest-path translator/keeper/Cargo.toml --check
    cargo clippy --locked --manifest-path translator/keeper/Cargo.toml --all-targets -- -D warnings
    cargo doc --locked --manifest-path translator/keeper/Cargo.toml --no-deps
    cargo test --locked --manifest-path translator/keeper/Cargo.toml

# The desktop app's hardening (Plan.md P8.3, ADR-0017): the CSP, withGlobalTauri, the
# capabilities, the command manifest and tauri's features (through `cargo tree`, which
# needs only the dependency graph, so it runs on Linux too). Changing any of them means
# changing scripts/tauri-hardening.mjs too, deliberately.
# Fail if the desktop app's hardening changed.
tauri-check:
    node scripts/tauri-hardening.mjs

# The targets are fuzz/fuzz_targets/, their bodies crates/fleet-fuzz, whose tests hold
# every target's properties in `check` without a fuzzer (ADR-0030). The seeds are written
# first, only ever adding `seed-<n>` files to fuzz/corpus/; scripts/fuzz.mjs then runs
# cargo-fuzz, on Windows with MSVC's AddressSanitizer runtime on the target's PATH.
# Fuzz one target, or all of them, each for some seconds: `just fuzz chat_sender 300` (needs cargo-fuzz 0.13.2).
fuzz target="all" seconds="60":
    cargo run -p fleet-fuzz --example seeds -- fuzz/corpus
    node scripts/fuzz.mjs {{ target }} {{ seconds }}

# The `load_` tests: fleet-integration's 200 bots on one managed agent with 20 Members'
# live events sockets (P13.4), its 200 scripted bots on runtimes of one, two and four
# workers (P15.19, ADR-0043), and fleet-mc's cost of a snapshot on the host thread; all
# in-process on the fake connector, measured and printed as `LOAD` lines. No other profile
# runs them, and nothing runs beside them.
# The load tests (P13.4, P15.19): print their reports.
load:
    cargo nextest run -p fleet-integration -p fleet-mc --profile load --no-capture

# fleet-integration's `long_` tests (Plan.md P16.18, ADR-0054): a buyer script on the real
# managed agent clicks thousands of times against the Paper harness, in parts of its own, each
# under the 10-minute limit, beside a second player who buys first, while the listings change,
# screens open unasked, the server freezes past a fate's 5 s and the bot is kicked. Each part
# prints its counts as `LONG` lines (clicks, fates, picks, buys, every miss with its reason) and
# fails on a double buy, a silent miss or a click onto another screen, all counted from the
# harness's own records. No other profile runs them; the harness's image is built first.
# The long run against the Paper harness (P16.18): print its counts (needs Docker).
long-run: paper-image
    cargo nextest run -p fleet-integration --profile long --no-capture

# fleet-integration's `chaos_` tests (P13.5, ADR-0033): the production compose project from
# the images, with a Minecraft server and real bots in it, and Docker's own faults: kills
# and stops of the server, the agent and the Minecraft server, a partition between the agent
# and the server, the database's and the backups' volumes filled (capped tmpfs volumes,
# never Docker's disk), a lost data volume, and the translator out of memory inside its own
# limit (ADR-0067). One stack at a time, each under a project name of its own
# (`afkfleet-chaos-*`), removed with its volumes at its end. No other profile runs them. The
# exact kill points (a renewal, a backup, a retention run, an ingest batch, a refresh) need
# no Docker and run in `check`: fleet-integration's `crash` module.
# The chaos tests (P13.5): kills, a partition, a full disk or memory on the real images (needs Docker).
chaos $AFKFLEET_SMOKE_IMAGES_BUILT="1": images
    docker compose --file deploy/compose.dev.yaml pull minecraft
    cargo nextest run -p fleet-integration --profile chaos --no-fail-fast

# The scopes are `core` (all of fleet-core) and `auth-vault` (the auth and vault coverage
# gates' files outside it); `.cargo/mutants.toml` holds the mutants left out, each with
# why. scripts/mutants.mjs runs every shard in a git worktree of HEAD under
# target/mutants/, never in the working tree, and refuses uncommitted changes (ADR-0031).
# It takes hours, so it's outside `check` and `ci`.
# Mutation tests of the last commit, in shards at once: `just mutants core` (needs cargo-mutants 27.1.0).
mutants scope="all" shards="4":
    node scripts/mutants.mjs {{ scope }} {{ shards }}

# The runs keep a worktree a shard with its build, about 10 GB each, and their reports.
# scripts/mutants-clean.mjs removes exactly those worktrees, through git, and then
# target/mutants; it refuses a link there and any other worktree inside, and touches
# nothing else in target/ (ADR-0031).
# Remove the mutation runs' worktrees and target/mutants. Not while `just mutants` runs.
mutants-clean:
    node scripts/mutants-clean.mjs

# Cargo never removes what it built, and one group of work filled 120 GB of target/debug
# (ADR-0039). scripts/tidy.mjs removes what the next build writes again: every profile's
# incremental data and this workspace's own crates' build units, in target/, in
# cargo-llvm-cov's folder and in fuzz/target/; the coverage data and reports; and the
# mutation runs' trees, through mutants-clean's script. Every dependency's build stays. It
# never enters target/dod-run or target/dev-server and never removes target/ as a whole.
# `just tidy --dry-run` only measures. Not while a build runs.
# Free the disk space builds leave behind; run it at the start of every group of work.
tidy *args:
    node scripts/tidy.mjs {{ args }}

# Tests for the scripts in scripts/.
scripts-test:
    node --test "scripts/*.test.mjs"

# Biome, then each package's typecheck and tests.
ui-check:
    pnpm exec biome ci .
    pnpm -r --if-present run typecheck
    pnpm -r --if-present run test

# Known vulnerabilities in npm dependencies.
ui-audit:
    pnpm audit

