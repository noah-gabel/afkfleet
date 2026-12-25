# 0064. azalea's pin at the shadow colour's fix, and `ring` in the builds that hold azalea

- **Status:** Accepted. The user decided the four points below on 2026-12-23; what they left open is decided here under ADR-0025 and marked "decided here". **On 2026-12-25 the user allowed the merge before the commit is 7 days old,** as an exception for this one commit ("The commit", below)
- **Date:** 2026-12-25
- **Related:** Plan.md P18.21, §5; [ADR-0055](0055-minecraft-26-3-and-where-azalea-comes-from.md) (Z1 to Z3: where azalea comes from, how a git pin is held, the gate); [ADR-0062](0062-a-packet-azalea-cant-read.md) (the guard for packets azalea can't read, which stays); [ADR-0009](0009-phase-0-dependency-and-tooling-conventions.md) (one TLS provider); [ADR-0011](0011-fleet-mc-and-fleet-testkit-conventions-and-phase-3-refinements.md) (fleet-mc and azalea); [ADR-0018](0018-microsoft-accounts-and-vault-conventions-and-phase-9-refinements.md) (azalea-auth only through azalea; where fleet-server installs its provider); [ADR-0030](0030-fuzz-targets.md) (the fuzz targets); [`docs/releasing.md`](../releasing.md#the-minecraft-version-bump)

## Context
At the commit pinned since Phase 17 (`d8efbb83a8`), azalea reads a text's shadow colour as a signed number that must not be negative. A colour with any opacity above one half is negative, so the usual dark shadow was enough: **azalea dropped the whole packet the text came in.** On a public server those were 896 of 1,863 team packets in three minutes, and the sidebar's lines were in exactly those (P18.3). ADR-0062's guard keeps a bot from acting on a page it lost; it can't bring the text back. The HUD values (P18.11) need those packets.

Upstream fixed it on 2026-12-19, seven commits after it had replaced aws-lc-rs with `ring` in its own manifests. No commit has the one without the other.

**The user's decision (2026-12-23),** taking `ring` for azalea's sake, with four conditions:
1. The pin is `b6c40c3` (2026-12-19) or a later commit, but before `9199439` (2026-12-21), from which azalea's own Microsoft sign-in installs `ring`.
2. `just deny` gains a check that `ring` is only in the builds that contain fleet-mc: a wrapper entry in `deny.toml` can't say "azalea only".
3. Tests hold that every binary installs aws-lc-rs before its first connection, and that azalea's session server and chat certificate requests use it.
4. The same range rewrites azalea's `Identifier` with unsafe code, and that type reads text from servers: the packet fuzz targets run longer than usual on the new pin.

## Decision

### The commit
**azalea is pinned at `b6c40c373424ebbf5bf721a81862f6570651f5f3`,** "use proper codec for reading shadow colors", of 2026-12-19 (22:58 UTC): the fix itself. It's 7 days old from the evening of 2026-12-26.

**The user's decision (2026-12-25): this pull request may be merged before 2026-12-27,** as an exception for this one commit. The rule itself stays: a new pin is at least 7 days old (ADR-0055, Z2), and the next one waits its days. At that time the range had been read commit by commit, and the review round, the fuzz runs and the full slow suite had passed; the user's own real-account check comes before the merge.

The Minecraft version (26.4.1), azalea's version (0.17.0) and the nightly stay, and the gate passes (`just gate`).

**Read on GitHub on 2026-12-25** (08:41 UTC), as ADR-0055's Z2 asks: `main` is 19 commits ahead of it and 0 behind, so it's one of `main`'s own. The old pin was still on `main` too. The commits after it and before `9199439` were read as well; none carries something the bots need.

**What the twelve commits of the range change for afkfleet:**

| Commit | What it does | Here |
|---|---|---|
| `4cafbb0` | `Identifier` is a tagged pointer of 16 bytes that azalea counts and frees itself, in unsafe code | The fuzz targets, below |
| `2a237ee`, `590f742` | Smaller tables of the vanilla registries | Nothing |
| `c93757c` | serde_json in place of simd-json | A kick at the login is JSON: one with more than 63 texts inside each other can't be read now and counts as a kick azalea can't read (ADR-0062). simd-json and its crates are gone from the lockfiles. **azalea's item table is parsed by serde_json now:** its load took 156 ms in a debug build at the new pin (fleet-mc's `load_azaleas_item_table_on_its_own_thread`, 2026-12-25, beside other work on the same PC), of a session's 30 s to connect. In a release build it was about 25 ms at the old pin (ADR-0055); `just load` prints it for the new one |
| `d33734a` | `ring` in place of aws-lc-rs in azalea's manifests | "`ring`", below |
| `1b6ac52` | bevy's log plugin removed | Nothing: fleet-mc never ran it. Five crates fewer in the lockfiles. The same commit turns off the default features of `bevy_app` and `bevy_time`; `multi_threaded` stays on in azalea's manifest, and `connector/app.rs`'s test still holds every schedule to the App's own thread |
| `a75613c` | An icon in a text (a sprite, a player's head) is read from the fields a server sends | **Still not readable:** azalea asks for a key that says which of the two it is, which a server may leave out |
| `faccfba`, `c0431bd` | Chunks that were left are freed | A chunk the server takes back after a far move is gone from the bot's world, where it stayed before |
| `6ab5053`, `47d73a6` | A faster block search, and a clean-up | Nothing |
| `b6c40c3` | A shadow colour is read as the colour it is | **The fix:** the team's line, the chat line, the kick and the menu page arrive. The same commit refuses a text colour written as `#` and a number above `0xFFFFFF`, which azalea took before: a packet with one is a packet azalea can't read (ADR-0062) |

**What it doesn't bring: icons.** ADR-0062's guard stays needed and stays as it is. Its tests used a dark shadow as their example of a text azalea can't read; they now use an icon as a server sends one, and were seen red with the guard switched off. The tests that pinned the shadow colour's fault were made to fail by its fix, which was their job: each now holds that the packet arrives.

### `ring`
**`ring` is compiled into every build that holds azalea, and nothing runs on it.** azalea turns on rustls's `ring` feature, and cargo joins the features of one crate over a whole build. aws-lc-rs stays the only provider any binary installs, so it's the one every connection uses, azalea's own included. Nothing new was downloaded for it: `ring` 0.17.14 stood in the lockfiles already, behind features nobody turned on.

- **`deny.toml` lets `ring` in through `rustls` and `rustls-webpki` alone,** the two crates that depend on it directly. It was banned outright. That's as narrow as cargo-deny can say it and not narrow enough: every member with TLS has those two.
- **`scripts/ring-check.mjs`, which `just deny` runs last, says the rest:** `ring` is only in the builds that contain fleet-mc.
  - It works out from `cargo metadata` which members reach fleet-mc through their own dependencies. A member that starts to depend on fleet-mc needs no edit; one that gets `ring` another way fails.
  - **For every other member it asks for that member's own build** (`cargo tree --package`, normal and build dependencies, every feature, each target `deny.toml` names), as the images and the release build it. A build of the whole workspace would answer for all of them at once, since there every member's rustls has both providers.
  - `fleet-server` and the desktop app are held by name on top: they must be without `ring` whatever they come to depend on.
  - It fails too once fleet-mc's own builds hold no `ring`, since the exception in `deny.toml` is then too wide.
- **Every shipped artifact is built from one package** (`-p fleet-server`, `-p fleet-agent`, the desktop crate), which is the question the check asks. The agent's image is the only one that compiles `ring`.

### One provider, installed first
With both providers compiled in, rustls has no default of its own. Code that asks rustls for one panics when none is installed; reqwest and tonic's client fall back to aws-lc-rs, whose feature the workspace turns on for both.

- **Every binary installs aws-lc-rs before anything that could connect,** and a test for each holds it (the console's and `fetch-token`'s only as far as their source's text shows it: both are developers' tools): the agent's run and its `enroll`, the server's `serve`, the desktop app, the console (`examples/dev-bots`) and the gate crate's `fetch-token`. All but `fetch-token` did so before; it relied on rustls's own choice. Each was seen red with the install gone or too late, and with `ring` installed in its place. Three read the source of a function that no test can run: the desktop app's `main`, the console's, and `fetch-token`'s `fetch`, which goes to Microsoft.
- **How a test tells the two apart** (decided here): rustls doesn't name its providers. aws-lc-rs offers the key exchange X25519MLKEM768 and `ring` has none, so fleet-testkit's `tls` module looks for it.
- **azalea's own two requests** are made for real, against a proxy on loopback that says yes to any host, reads the TLS greeting and hangs up: the join at the session server and the chat certificate's request (`fleet-mc`'s `account::provider`). Nothing reaches Mojang. They fail when `ring` is the provider. Two limits, both in the module's doc: a session joins without a proxy, with a client azalea keeps for that, so a client built with the same calls stands in for it; and a process that installed nothing still passes, by reqwest's fallback, which is what the binaries' own tests are for.
- **Tests install it in their own setup** where a test builds a rustls configuration. One place lacked it: the enrollment tests' own server (17 tests).

### The fuzz targets
**None of the eighteen targets read a packet, or reached azalea at all:** what a server sends met them only as text, after fleet-core's own types took it. So two were added (decided here), in `fleet-fuzz`'s `minecraft` module over a `fuzzing` module in fleet-mc, which only fleet-fuzz's feature turns on:

| Target | Reads | Holds |
|---|---|---|
| `minecraft_packet` | One packet of the login, the configuration or the game, from its bytes, as azalea's connection reads it; then what a session reads of it: a kick, chat, a screen's title, items and offers, the command tree, the registries and tags | No panic, and nothing AddressSanitizer reports, on a copy whose original is gone |
| `minecraft_identifier` | Any two texts as azalea's identifiers, checked and unchecked | The namespace and the path Minecraft's rules give, through copies whose originals are gone; two compare, order and hash as what they name |

Both reach the rewritten `Identifier`, and they run under AddressSanitizer, which sees a text read after it was freed, or freed twice.

**The runs on the new pin** (2026-12-25, Windows, `just fuzz <target> <seconds>`; the usual length is 60 seconds):

| Target | For | Inputs | Found |
|---|---|---|---|
| `minecraft_packet` | 15 minutes, twice: the second time with a team's packet and the tags among its seeds | 1.5 and 1.6 million | Nothing |
| `minecraft_identifier` | 15 minutes | 7.5 million | Nothing |
| Each of the other eighteen | 60 seconds | 3,551 to 2 million | Nothing |

**What the runs can't say:** the inputs stay near the seeds' size, up to about a kilobyte, so the longest identifiers (32,767 bytes) are held by a test of `minecraft_identifier` instead. A world's chunks and entities are read as packets and not applied to a world.

### For the next update of azalea
- **From `9199439df1` (2026-12-21) on, `azalea_auth::auth()` installs `ring` itself,** with `install_default().unwrap()`: it panics in a process that has installed aws-lc-rs, and gives a process that hasn't `ring`. The bots never call it (fleet-mc's `clippy.toml` bans it), but an update past it must check that nothing else of azalea's installs a provider: at today's pin nothing in its whole source does. The last commit before it is `5088542ff2`.
- **Once azalea stops turning on `ring`,** `just deny` fails, and the exception goes with the check's list.
- **The tests of azalea's gaps** (`events/pins.rs`, `menu/pins.rs`) fail when upstream closes one, as the shadow colour's did here.
- **Where a bot names its hotbar slot** ([ADR-0063](0063-a-bots-live-facts.md), its amendment of 2026-12-25; P18.28, P18.30) rests on the order of azalea's own systems within a tick. That work reached `main` after this branch was made, on the pin before. Its tests on the session's real App (`connector/app.rs`) and the slow suite's `hand` file passed at this pin with `main` merged in, and an update runs them again before anything else.
- `account::provider` builds a client with the calls `azalea-auth/src/sessionserver.rs` makes: read them again.

## Consequences
- **Easier:** a text with a dark shadow arrives, so the sidebar, a menu page and a kick with one are read. The HUD values can be built. Every binary's provider is held by a test where it was a habit.
- **Harder:** the agent's image compiles a second crypto library, C and assembly, that nothing uses. A test that builds a rustls configuration in a workspace build must install the provider first, or it panics.
- **Watch:** `ring`'s advisories now concern the agent's build, and `just deny` reports them. Unsafe code of azalea's reads a server's text: the two targets run weekly with the others.

## Alternatives considered
- **Waiting for azalea's next release,** without `ring`: no commit has the fix without it, and upstream shows no sign of going back.
- **A patch or a fork that takes the fix alone:** ruled out by ADR-0055, whatever its size.
- **Repairing such packets in fleet-mc before azalea reads them,** as the HUD tool does: a second reader of the packet format in front of azalea's, for a fault upstream had fixed.
- **A later commit before `9199439`:** each was read; none has what the bots need, and each is younger.
- **Installing the provider lazily,** where a connection is made: it would hide a binary that forgot, and whichever came first would win.
- **`ring` as the one provider,** since azalea has it anyway: every other part of the fleet is built and tested on aws-lc-rs, whose key exchange is also the stronger one.
