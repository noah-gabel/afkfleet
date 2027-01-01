---
paths:
  - "**/tests/**"
  - "**/*.test.ts"
  - "**/*.test.tsx"
  - "**/*.test.mjs"
  - "apps/desktop/e2e/**"
  - "crates/fleet-testkit/**"
  - "crates/fleet-integration/**"
  - ".config/nextest.toml"
---

# Testing details
Moved from `CLAUDE.md` word for word; it points here. CLAUDE.md keeps the testing conventions most tasks need.

## Real-time exceptions to "never a real sleep"
- **The one exception: the five `manual_` tests that wait on Microsoft.** fleet-server's four wait Microsoft's real poll interval: the adapter's two checks and the Bedrock sign-in's (P18.54) at most 8 minutes each, the link flow's at most 4 minutes for each of its two codes, reading the flow's status every 2 s (ADR-0018). fleet-integration's Phase 10 check reads its link's status every 2 s for at most 4 minutes, then the bot every 2 s for at most 90 s until it's Online and 60 s until it's offline, beside the container's start of at most 300 s (the user's choice, ADR-0019, U22). Its steps stop at 520 s, and the whole check, teardown included, ends within 580 s of the profile's 600 s.
- **fleet-integration's one wait helper** (`Logs::until`, real time: the cases run sqlx and real TLS) wakes at every log line and re-checks in-process state at most every 100 ms, always bounded by `PATIENCE`; never a fixed delay before an assertion. Its proxy pauses 100 ms after an accept error, as serve's own port does, so a repeating error can't spin it (the user's choice, ADR-0019, U23). `Logs::within(bound)` is the same wait with a shorter bound than `PATIENCE`, for a case that tries something again, and says whether it came; the slow on-respawn case re-reads the container through RCON at each of its wakes (the user's choice, ADR-0020, U9).
- **A test's server that asks for a client certificate has a CA of its own** (fleet-agent's `TestCa::new` makes one from its seed, the process and a count): the system may give it a port that another test's agent still dials, and with a shared CA that call would be let in (P18.49; fleet-integration's loopback cases still share one, which is the known red of `loopback::outage`).
- **A fleet-integration case takes its live events socket from `World::live`,** which waits until the socket has said `ready`: the socket opens in a task of its own, and a case that acts before the server has it waits for a frame that already passed. The same holds for whatever else a case opens in a task and then waits on: wait until it listens, then act.
- **Tests over real sockets run on real time** (the Microsoft adapter against its local fakes), with short bounds and never a sleep; paused time would fire their timeouts early (ADR-0018).
- **A test over real sockets whose subject is a timeout runs on a paused clock held still** (fleet-client's `an_upgraded_connection_outlives_the_request_timeout`): its peer works on a thread of its own, and a blocking task the test holds (`spawn_blocking`, waiting on a channel, bounded by the wall clock) keeps tokio from moving the paused clock to the next timer while the runtime waits on the socket. The timeouts then see only the time the test advances, never the machine's speed (ADR-0048, W2).
- **fleet-script's three tests of a hook's time against the OS's clock** (`against_the_real_clock_…`) hand an instance a real stopwatch, to show that the time bound ends the reviewer's three scripts on a real machine. They assert why a hook stopped, never how long it took, and never sleep; every other test of a hook's time uses fleet-testkit's `ManualStopwatch` (ADR-0040's amendment).
- **The desktop keychain's tests run on real time** for the same reason: its blocking calls run on Tauri's runtime, outside the test's. Short bounds (100 ms for a call that must time out, 5 s for everything else), never a sleep (ADR-0017).

## Paused time and a script's compile
- **A test that runs a scripted mode lets paused time pass by sleeping** (`tokio::time::sleep`), never by `tokio::time::advance`. The runner compiles a script in `spawn_blocking`; tokio doesn't move paused time while a blocking task runs, so a sleep waits for the compiler and then for exactly its length, on any machine. `advance` moves the clock at once and leaves the compiler behind (fleet-runtime's `tests/fleet/scripted.rs`, ADR-0043).
- **A script's hook is timed by fleet-testkit's `ManualStopwatch`,** handed to the fleet (`FleetParts::stopwatch`): standing still unless the test moves it. The load test alone hands in the OS's clock.
- **The live cases run a script against a hook's real time** (fleet-integration's `slow_` cases and the long run: the real agent, the OS's stopwatch). So `rhai` and `fleet-script` are built at `opt-level = 3` in the dev profile, as argon2 is; `scripts/dev-profile.test.mjs` holds the tables. Unoptimized, a hook costs ten times a release build's, and CI's runners stopped a starter template at 5 ms (ADR-0057). A live case that meets a time limit is never given a higher limit, a scaled stopwatch or more patience: read its `HOOKS` line (`harness/hooks.rs`; every `slow_trading` case and every part of the long run prints one), then measure the script in a release build.

## The time limit a test
- **Every nextest profile ends a test after 10 minutes** (`slow-timeout = { period = "60s", terminate-after = 10 }` in `.config/nextest.toml`): it fails as `TIMEOUT` with its name, instead of holding the run until a CI job's own timeout. `scripts/nextest-config.test.mjs` holds the line in every profile, the long run's (`long`, P16.18) among them: a part of it that comes near the limit is split, never given a longer one. The slowest test on CI's runners took 68 s when it was set (ADR-0031, 2026-11-12); a test that comes near the limit is split or made faster, never given a longer one without measuring again.
- **It's no test's bound.** A test still bounds every wait of its own; the limit is for code that stops yielding, where no timer inside the test's process can fire.

## Doubles and fixtures
- Config tests run inside figment's `Jail` through `fleet_testkit::jail::in_jail`, which carries the workspace's one approved `#[expect(clippy::result_large_err)]`. Don't write a second helper (ADR-0015).
- Tests of what a log layer prints write into a `fleet_testkit::log_buffer::LogBuffer`. Checks that a secret never reaches a log use `fleet_testkit::log_capture` instead.
- HTTP:
  - **Handler tests:** use `tower::ServiceExt::oneshot`.
  - **Full-stack tests:** run `fleet-client` against an in-process server on `127.0.0.1:0`.

## JSON snapshots
- **A snapshot of a `serde_json::Value`** (a response body) runs inside `insta::with_settings!({ sort_maps => true }, { … })`. azalea turns on `serde_json`'s `preserve_order` in every build that holds it, so a `Value`'s key order depends on the build, never on the body (P17.6). For the same reason, code whose output a user, a stored row or the wire sees never relies on the order of a `serde_json::Map`.

## Screenshot baselines
- **Reading them before an update** (the user's choice, ADR-0020, U125): a PR that adds, changes or deletes baselines lists every one in its body by row and theme. Before `just shots-update`'s result is committed, the AI reads every new or changed PNG with its diff when there are at most 20. When more change at once, it reads both themes of one row per screen plus every new or deleted one, and lists the rest in the PR as changed but not read. It reads them itself, with no subagents, and screenshots are never uploaded as a CI artifact (`actions/upload-artifact` is approved for the release workflow alone; ADR-0022, U31).
- The tolerance is none: `threshold: 0`, no `maxDiffPixels` (S131). A row that differs between this PC and CI stops the work and goes to the user.

## Testing conventions
Moved from `CLAUDE.md` (2026-12-31).

**Where tests go**
- Unit tests: `#[cfg(test)] mod tests` at the bottom of the file.
- Component and integration tests: `crates/<crate>/tests/*.rs`.
- Slow tests (containers, real Minecraft) have names starting with `slow_`.
- Manual tests need the user's real credentials and have names starting with `manual_`. **Only the user runs them**, with `just test-real-account` (fleet-mc), `just test-ms-account` (fleet-server's Microsoft check), `just test-ms-account-bedrock` or `just test-managed-account` (fleet-integration's Phase 10 check). The AI never runs those recipes or the `manual` nextest profile, and no other profile includes them.

**How to write them**
- Names describe behavior, e.g. `login_with_wrong_password_returns_401_and_counts_attempt`.
- Arrange / Act / Assert, one behavior per test. Use `rstest` `#[case]` for tables.
- **Time:** `#[tokio::test(start_paused = true)]` plus `tokio::time::advance`. Never a real `sleep`.
  - **Never paused time with sqlx.** It runs each SQLite connection on a worker thread, so the runtime looks idle while it waits, and paused time would jump ahead and fire its timeouts early. A test that waits for a pool timeout lowers it (`DatabaseOptions`) instead (ADR-0015).
  - `governor` (rate limits) and `moka` (caches with expiry) keep their own clocks, which paused tokio time doesn't control. Inject a clock for them (governor supports custom clocks), or say in the pull request how else they're tested.
  - The approved real-time exceptions (the `manual_` tests that wait on Microsoft, fleet-integration's one wait helper, tests over real sockets, the desktop keychain's tests) are in `.claude/rules/testing.md`.
- **Randomness:** seeded `StdRng`.
- **The server's time and randomness** come through fleet-core's `Clock` and `SecureRandom` ports. Tests use fleet-testkit's `ManualClock` and `SeededRandom` (`fail_next` for a failing source) and never hard-code `SeededRandom`'s bytes or the IDs made from them; snapshots redact them (ADR-0015).
- **Property tests:** proptest's default is 256 cases. CI sets `PROPTEST_CASES=1000`.

**Doubles and fixtures**
- Fakes come from `fleet-testkit`. Use `mockall` only to assert interactions.
- DB tests use `#[sqlx::test]`, which gives each test a fresh SQLite with migrations applied.
- Config tests, log tests and HTTP tests have helpers of their own: see `.claude/rules/testing.md`.

**Assertions**
- Snapshots use `insta` with redactions for IDs and timestamps. **Never accept them blindly.** You can't use the interactive `cargo insta review`, so:
  1. Run the tests and read every `.snap.new` file.
  2. Accept with `cargo insta accept` only when the content is right.
  3. List every new or changed snapshot in the PR description. The user reviews them in the PR diff.
- Every error path of a public function has a test. Every bug fix starts with a failing regression test.

**Hard rules**
- `unwrap` and `expect` are allowed in tests, via `clippy.toml`.
- **Never delete, `#[ignore]`, or weaken a failing test to get to green.** Fix the code; a test that is itself wrong is fixed, with its reason in the pull request.
- Coverage gates: `fleet-core` ≥ 90 %, `fleet-runtime` ≥ 85 %, auth and vault modules ≥ 90 %, the Microsoft accounts' modules ≥ 90 % (`msauth`), the control plane ≥ 90 % (`control-plane`: fleet-server's `infra/pki/`, `app/enrollment.rs`, `app/agents/` and `grpc/`; ADR-0019), the agent's control plane ≥ 90 % (`agent-control-plane`: fleet-agent's `managed/`, `enroll/`, `gate/` and `http_head.rs`; ADR-0019, U20; ADR-0073), `fleet-script` ≥ 90 % (ADR-0036), `fleet-textures` ≥ 90 % (ADR-0077), `fleet-client` ≥ 90 %, the desktop crate ≥ 90 % (Windows, `just cov-desktop`), workspace ≥ 80 %.
