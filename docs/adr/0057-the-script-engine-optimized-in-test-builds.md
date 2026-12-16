# 0057. The script engine is optimized in test builds, and the live cases say how long their hooks took

- **Status:** Accepted. Decided under ADR-0025, inside what ADR-0040 (a hook's time) and ADR-0054 (the live cases and the long run) decided and the user asked for on 2026-12-09
- **Date:** 2026-12-15
- **Related:** [ADR-0040](0040-fleet-script-as-built.md) (a hook's 5 ms and a second's 20 ms, its amendment); [ADR-0043](0043-the-script-runner-and-hooks-on-the-async-workers.md); [ADR-0054](0054-the-examples-live-the-long-run-and-phase-16s-check.md) (F1, F5); [ADR-0016](0016-fleet-server-auth-conventions-and-phase-7-refinements.md) (the dev profile's first optimized crates); the root `Cargo.toml`'s profile tables; `scripts/dev-profile.test.mjs`; `crates/fleet-integration/tests/integration/harness/hooks.rs`

## Context
The weekly Slow tests were red on all three scheduled runs since group F of Phase 16 merged (553d96b):
- **2026-11-30, run 46503529831:** `long_run::long_run_part::case_1_first`. The buyer's 440 clicks didn't come within 90 s; it stood at 435.
- **2026-12-07, run 47914801881:** `slow_trading::examples::slow_the_anvil_lister_never_clicks_the_trap_and_stops_with_a_line_at_every_fault`. An `on_timer` hook of the `auction_lister_anvil` template was stopped by a hook's time: `took_us` 5085 of 5,000.
- **2026-12-15, run 49455980392:** the long run's first part again. The buyer's 300 clicks didn't come within 90 s; it stood at 280. `just test-slow` had passed before it.

The user asked for each cause, from the logs and local runs, with these rules: a starter template a friend picks must not be stopped by a busy PC; a heavy template is made lighter; a stopwatch that counts the host's stalls is fixed; changing `HOOK_TIME`, `TIME_PER_SECOND` or `LONGEST_STRETCH` weakens a limit; no test is ignored, renamed or given more patience to get green.

## What was found

### The anvil lister: the hook was neither stalled nor heavy. The build was unoptimized.
- **The stopwatch counted correctly.** The stopped hook's wall time was 5,085 µs, 85 µs past the limit: a stall of the host's would show as a wall time far above what the instance counted, since each gap between two readings counts for at most `LONGEST_STRETCH`, 1 ms. An earlier hook of the same run took 1,951 µs for 505 operations, 3.9 µs an operation, where a release build takes 0.11 µs here (2,765 operations in 309 µs, below). Every hook of that run was slow, evenly.
- **The tests' build is the dev profile.** fleet-integration runs the real managed agent in-process, in the test profile: unoptimized, with the OS's stopwatch. A friend's agent is a release build.
- **Measured here** (the development PC, busy; fleet-script's own suite with the OS's stopwatch, a real 90-slot auction house, 2,000 runs of the step that reads the page, counted time; a throwaway test, not kept):

  | Script, page | Release | Dev, as the tests ran | Dev, engine optimized (this ADR) |
  |---|---|---|---|
  | Anvil lister, 4 listings (the live case's) | 154 µs | 1.6 ms (2,027 operations) | not measured |
  | Anvil lister, a full page of 45 | 309 µs (99th percentile 601 µs, most 868 µs) | 3.0 ms (2,765 operations), most 5.0 ms, **3 of 2,000 stopped** | 0.58 ms |
  | Auction lister, a full page | 296 µs | 2.9 ms, 1 of 2,000 stopped | not measured |
  | Auction scan, a full page | 203 µs | 1.9 ms, 1 of 2,000 stopped | not measured |
  | The long run's buyer | 71 to 90 µs | 0.71 to 0.81 ms (710 operations) | 0.19 ms |

  Medians unless said. In a release build nothing was stopped in 2,000 runs of any script.
- **Live, the failed case itself** (its `HOOKS` line, T2; one run of each build on this PC, 95 to 99 hooks):

  | Build | Median | Slowest hook | The most in one second |
  |---|---|---|---|
  | Dev, as the tests ran | 163 µs | 2,019 µs | 4,301 µs |
  | Dev, engine optimized (this ADR) | 46 µs | 635 µs | 1,121 µs |
  | Release, debug logs | 33 µs | 349 µs | 779 µs |

  The slowest is an `on_timer` each time, of a hook's 5,000 µs and a second's 20,000.
- **Reproduced on CI's runner, with the engine still unoptimized** (run 49518936939 on 2026-12-15, a branch with T2's lines alone): the same case failed the same way, `on_timer: the hook ran longer than one hook may`, and its `HOOKS` line said `slowest 5158 µs (on_timer) of a hook's 5000`. An earlier `on_timer` of that run took 2,447 µs for 505 operations.
- **CI's runner is about two and a half times slower than this PC in that build:** the case's slowest hook took 2,019 µs here and 5,085 and 5,158 µs there.
- **So the template is light where a friend runs it:** its heaviest hook, on a full auction house, takes 6 % of a hook's time at the median and 17 % at the worst of 2,000 runs on a PC busy with other work. It's left as written, and so are the other four.

### The long run: the rejections are its paging; the stall is most likely the same limit
- **The buyer clicking "into rejections" is the script working.** Every button of the harness answers a click with `rejected` (the server puts the item back), and the buyer's entries in the failure (slots 45 and 53, four at a time) are it paging back and forth through five pages it can't afford. Nothing was left to buy: the part keeps one affordable diamond on sale, the other player took it around click 400, and the next comes with the market's change at click 440.
- **What failed is that the clicks ended:** after the 435th click's fate, no click was asked for in 90 s. The click gate refused nothing (a refusal is an entry of the script's log, and the newest entry is that click's fate), and the harness answered every click sent.
- **A script stopped by a limit is the one state that fits,** and the failure's message couldn't show it: a stop is the bot's status, not an entry of its log, and CI's output held none of the agent's lines.
- **Measured here, the buyer sits at both limits on CI's runner in that build.** The first part's 1,656 hooks on this PC, engine unoptimized (its new `LONG` line): median 195 µs, slowest 1,896 µs, the most in one second 7,156 µs. Times the two and a half above: 4.8 ms of a hook's 5 and 18 ms of a second's 20, on a runner that also runs Paper and two bots.
- **This is not proven:** the two runs' agent lines are gone, and the run that reproduced the anvil lister's stop ended before its long run. The first long run on CI that stalls again now says it (T2).
- **Two holes in the buyer were read and ruled out for this failure** (neither matches the log): `turn()` sets no timer when a page has neither arrow, and the "open" timer isn't set again when `/ah` is accepted and no screen comes. They're the test's own script; left as they are.

## Decisions

### T1. `rhai` and `fleet-script` are built at `opt-level = 3` in the dev profile
`[profile.dev.package.rhai]` and `[profile.dev.package.fleet-script]`, beside argon2, blake2 and zxcvbn (ADR-0016), for the same reason: a test must meet the cost a friend's build has, where the test is held to a real limit. `test` inherits `dev`, and `mutants` inherits `test`.
- **Measured** (the table's last column): the anvil lister's full page takes 0.58 ms instead of 3.0 ms, the buyer 0.19 ms instead of 0.8 ms. `rhai` alone gives 1.7 ms: half of the rest is fleet-script building a screen's maps. fleet-core optimized as well gives 0.54 ms, not worth a third table.
- **What stays as it was:** debug assertions and overflow checks (an optimization level doesn't change them), every limit, every test's patience. fleet-script's library takes 6 to 8 s to build at any level.
- **`scripts/dev-profile.test.mjs`** (`just scripts-test`) holds the dev profile's optimized packages to exactly these five and the `test` and `mutants` profiles to none of their own. Red first: it failed on the missing two before the tables were added.
- **No limit is changed,** so nothing is weakened.

### T2. Every live case prints how long its hooks took, and a stalled long run says why its script stopped
`harness/hooks.rs` reads the runner's own lines from the cases' log (`a hook of the bot's script ran`, with `took_us`; `why the script stopped`):
- **A `HOOKS` line at the end of every case on the Paper harness** (`slow_trading`), and one more `LONG` line for each part of the long run: how many hooks ran, the median, the slowest and which hook, and the most in any one second, each beside its limit. nextest shows a passed `slow_trading` case's output at the run's end (`success-output = "final"`, for those cases only); the long run already runs uncaptured.
- **Nothing is asserted on them:** how long a hook takes is the machine's. They're there to be read after a weekly run, before a script comes near a limit again.
- **The long run's wait that gives up names why a script stopped,** with the runner's own error, so the next stall is told apart at once: a limit, or something else.

## Alternatives
- **Lighter templates** (the scan spread over several hooks, or over the 54 slots of the chest alone). The user's rule for a heavy template; this one isn't heavy where it ships (6 % of a hook's time), and spreading a read over hooks lets the page change between its halves, which the examples avoid on purpose.
- **Scaling the tests' stopwatch** or handing the live cases a manual one. It would hide exactly what these cases are for: the real agent against a hook's real time.
- **The slow tests in the release profile** (`--cargo-profile release`). It builds the whole workspace a second time for every run, and loses the debug assertions and overflow checks the tests run with.
- **A cargo profile of its own for the slow tests.** The same second build.
- **Raising `HOOK_TIME` or `TIME_PER_SECOND`,** or counting less of a gap (`LONGEST_STRETCH`). Each weakens a limit that held: the stopwatch was right.

## Consequences
- A dev build of fleet-script and Rhai is optimized for everyone: `just dev-agent` and the unit tests run scripts about five times faster than before, and a script that hits a time limit in a test hits one a release build would come within a factor of two of, instead of ten.
- Stepping through fleet-script in a debugger shows optimized code. Remove the table locally for that.
- If the long run stalls again, its failure says whether a limit stopped the buyer; if none did, the cause is elsewhere and this ADR's reading of the first run was wrong.
