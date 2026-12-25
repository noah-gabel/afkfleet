# 0055. Minecraft 26.4.1 (planned as 26.3, then 26.4): where azalea comes from, the new nightly, and what the bump has to re-check

- **Status:** Accepted, with the bump's pull request (in work from 2026-12-17 to 2026-12-21). **The target is 26.4.1 since 2026-12-18 (the user's decision): read [that amendment](#amendment-2026-12-18-the-target-is-2641-and-azalea-is-pinned-by-commit) first, then [the one for 26.4](#amendment-2026-12-17-the-target-is-264).** It changes Z1 to Z8 where it says so; what it doesn't name stands. The rest of this ADR is the plan of 2026-12-06 for 26.3, kept as written. With the bump it supersedes [ADR-0003](0003-azalea-and-pinned-nightly.md)'s Decision
- **Date:** 2026-12-06, amended 2026-12-17 and 2026-12-18
- **Related:** Plan.md Phase 17, §5; [`docs/releasing.md`](../releasing.md#the-minecraft-version-bump) (the bump guide, "ADR-0003's procedure"); ADR-0003 (azalea 0.16.0, the nightly); ADR-0008, ADR-0011 (fleet-mc); ADR-0012 (azalea's `deny.toml` exceptions); ADR-0018 (azalea-auth only through azalea); ADR-0019, ADR-0020, ADR-0026, ADR-0036, ADR-0042, ADR-0049 to ADR-0051 (what the guide's checks come from); [ADR-0056](0056-coders-in-worktrees.md) (how the work is run)

## Amendment (2026-12-18): the target is 26.4.1, and azalea is pinned by commit
### Why
The teleport's flags were the last fault that kept azalea out ([azalea-rs/azalea#412](https://github.com/azalea-rs/azalea/issues/412), the user's report). azalea fixed them on 2026-12-18, but two commits after its `main` had moved on to Minecraft 26.4.1:

| Commit of azalea's `main` | Minecraft | Protocol | The gate |
|---|---|---|---|
| `d21a841628` (2026-12-16), the last for 26.4 | 26.4 | 778 | fails the three teleport tests |
| `a8f6735cae` (2026-12-18), "26.4.1 (#411)" | 26.4.1 | 779 | the same |
| `faa0b6dd85` (2026-12-18), "optimize registry tags" | 26.4.1 | 779 | not run |
| `d8efbb83a8` (2026-12-18), "fix RelativeMovements" | 26.4.1 | 779 | **passes** all but the version's own test, which asked for 26.4 |

No commit for 26.4 has the fix, and none will get it. A 26.4.1 client can't join a 26.4 server: the protocol's number differs. crates.io's newest release is still `0.17.0+mc26.4`. This is the case Z1 sends back to the user, a second time.

**The user's decision (2026-12-18): the target is Minecraft 26.4.1**, on azalea's commit with the fix; the test servers follow as they become available.

### What changes
- **Z1, Z2 (the pin; since 2026-12-25 it is `b6c40c3734`: [ADR-0064](0064-azaleas-pin-at-the-shadow-colours-fix-and-ring.md)):** azalea is pinned at one exact commit of azalea's own `main`, `d8efbb83a81d9acc73c1ed405291f825602c4dc1`, as Z2 says for a git source: `git` and `rev` with the full 40 hex digits and `version = "=0.17.0"`, in the workspace's manifest and `spikes/toolchain-check`'s (`fuzz/` names no azalea of its own: its lockfile holds the same commit); `azalea-language` the same, in the workspace alone. That the commit is one of `main`'s own, and not a fork's under the same address, no check can tell: it is read by hand at every bump, as the bump guide's "What a git pin changes" says (for this pin, read on 2026-12-21: GitHub's comparison shows `main` ahead of it and 0 behind). `scripts/azalea-pin.mjs` holds every manifest and lockfile to that one revision and refuses any other git source. **No fork and no patch of ours, as before.**
- **The pin is younger than 7 days.** Z2 allows that for a fix the gate demands, and this is one: the commit *is* the fix. Mojang released 26.4.1 on 2026-12-17. `simdnbt` 0.11.0, which azalea asks for and the lockfiles hold since P17.4, is of 2026-12-12: six days old at the pin, seven on 2026-12-19.
- **Back to crates.io at azalea's next release** that says 26.4.1 and passes the gate: a `deps/` pull request then, and the git source and its `deny.toml` entry go.
- **Z3 (the gate):** 26.4.1, protocol 779. Every other point as amended on 2026-12-17.
- **Z6 (the test servers):** the vanilla servers run 26.4.1. The last release's agent keeps its 26.1 server. The Paper harness still waited for a build the user's rule allows, now of 26.4.1; it moved two days later (the next point).
- **Z6 (Paper), changed on 2026-12-20** *(the user's decision)*: an `ALPHA` build is allowed while Paper has nothing else for the bots' Minecraft version, as it has for 26.4.1. The rule is now: the newest build on Paper's stable channel that is at least 7 days old, else the newest such build on its beta channel, and, while Paper has only `ALPHA` builds for the bots' Minecraft version, the newest of those. Once Paper has a beta or a stable build for that version, the harness keeps the build it has until one of them is 7 days old. The image is test-only and never ships, both jars stay pinned by SHA-256, and the harness moves to a stable build once Paper has one. **With that the harness moved to Paper 26.4.1, build 76** (`ALPHA`, 2026-12-19; ADR-0049's notes, Plan.md P17.8), and its live tests run on the bots' version.
- **Z7:** point 1 is back: `[sources] allow-git` names azalea's repository, with `required-git-spec = "rev"`. **Weakened**, in the pull request.
- **What 26.4.1 changed in the protocol,** as azalea's commit shows it: the number, a game rule's packet and a custom payload's. fleet-mc sends neither.
- **What else lies between the release 0.17.0 (`3daf59f7b1`) and the pin:** 27 commits. Those fleet-mc met, in addition to Z5's list: the world's `Registries` hold `contents` and `tags` ("optimize registry tags"; azalea keeps a server's tags now, where the release ignored that packet, and fleet-mc reads none), `holder::default::VANILLA_REGISTRIES` in place of `DEFAULT_VANILLA_SERVER_REGISTRIES`, `ItemComponentsExt` in place of `MaxStackSizeExt` with `get_component` moved into it, `CommonPlayerSpawnInfo` in `protocol::common::player_spawn_info`, `ItemStackTemplate` in `registry::item::template`, and `Menu::slot` taking `impl Into<usize>`. The commands packet's fix (`1e4162d6b6`) and the tools' block lists are in it too, which is why the gate's command tree and mining tests pass.
- **Bot threads get a 16 MiB stack, room for the deepest text azalea accepts** *(the user's decision, 2026-12-18)*: `HOST_STACK` in fleet-mc's `host.rs`, where a host thread is built. Tests read the deepest text and the deepest item azalea accepts on a host thread started through fleet-mc's own pool, so they follow the constant, and whatever starts a bot's thread uses it (`.claude/rules/rust.md`).
- **`simdnbt` comes from crates.io, by one `[patch]` entry** *(the user's decision, 2026-12-18)*. azalea's own `Cargo.toml` names `simdnbt` by git without a revision; its crates.io releases have that line stripped and take `simdnbt 0.11.0` from crates.io. With azalea from git, cargo would follow simdnbt's branch wherever it is that day, a second git source that cargo-deny rightly refuses. So the workspace, `fuzz/` and `spikes/toolchain-check` each say `[patch."https://github.com/azalea-rs/simdnbt"] simdnbt = "=0.11.0"`.
  - **Why this isn't a patch of azalea:** "no patch of azalea" is about changes of ours carried on azalea, and this carries none. It gives azalea from git exactly the simdnbt its own crates.io release uses, by crates.io's checksum, the one the lockfiles held before. The source files of simdnbt's git head and of crates.io's 0.11.0 were compared and are the same.
  - **What holds it:** `scripts/azalea-pin.mjs` allows exactly this one entry, in all three manifests, and refuses any other `[patch]` or `[replace]`, any other version of it, and any package but azalea's from git. `deny.toml` stays as strict as Z2 has it: azalea's repository alone, by `rev`.
  - **What the script holds, as of the second review round** (2026-12-20). cargo-deny's `allow-git` names a repository, never a commit, so "one commit, and nothing else from outside crates.io" rests on the script, and a reviewer got four hand-written texts past its first version. It now reads the three workspaces' root manifests, every member's manifest, the three lockfiles, and cargo's configuration files in each manifest's folder and every folder above it up to the repository's root. It refuses: azalea named other than by `workspace = true`, but in the two manifests that pin it; any other dependency that names a `git`, a `registry` or a `registry-index`, a `path` that leads to anything but a member of the three workspaces, or an azalea crate under another name; any `[patch]` or `[replace]` but the one entry; a lockfile line that isn't in the form cargo writes, by its number, so nothing hides behind a layout the script doesn't read; any package from a source other than crates.io's registry, the pinned commit for azalea's crates, or a path for a member; and `patch`, `source`, `registries`, `paths`, `include` and `unstable` in cargo's configuration. It decodes no TOML escape, so it refuses a key that has one rather than guess. **Out of its reach:** cargo's environment variables, `--config` on a command line, and configuration outside the repository.
  - **As of the third review round** (2026-12-20). A reviewer wrote an `[alias]` whose arguments hand cargo a `--config` with a git source, and the six keys above let it through. Cargo's configuration is now held by an allowlist: `[env]` alone, setting `AWS_LC_SYS_PREBUILT_NASM = "0"` and `SQLX_OFFLINE = "true"` as plain strings and nothing else, which is all the repository's file holds; every other table or key is refused, known to the script or not, and a new one is a reviewed change to the script. **The real-account check's token step moved to the pinned azalea:** `fetch-token` is a second binary of the gate crate, built from the gate's lockfile, which the script and `just deny`'s fourth pass read. The archived spike's own `fetch-token` built azalea 0.16.0 from a lockfile no check read, with the versions the fourth pass had flagged in the gate's; the spike's own nightly, added for it earlier in this phase, is gone again. The new binary prints the address and the code, never the name, the UUID, the token or an error's text, and `just gate` runs its unit tests, which reach no network. The sign-in itself was never run by a session: the user's real-account check is its first run.
  - **As of the fifth review round** (2026-12-21). A reviewer wrote a dependency the script read from one folder and cargo would build from another: with a top-level `cargo-features = ["path-bases"]`, which the pinned nightly accepts, a dependency's `base = "workspace"` joins its `path` to the workspace root's folder, and a member's `../fleet-proto` then leads outside the repository while the script, reading it from the member's folder, saw a member. cargo-deny checks no path source. The script now refuses `cargo-features` in every manifest it reads, whatever it lists, and a package's `workspace` key (it points a member at another workspace's root, whose inherited dependencies, `[patch]` and lockfile the script never reads), and it holds a dependency's entry to a list of keys, in every dependency table and every form: `version`, `features`, `default-features`, `optional`, `workspace`, `path` and `package`, and `git` and `rev` in azalea's pin alone. A key outside the list is a problem that names the manifest, the dependency and the key, so a new key is a reviewed change to the script, as a new key of cargo's configuration is since the third round. Out of its reach, and said so in its header: the files a package's own code names (a target's `path`, `build`, `#[path]`, `include!`); the script reads no Rust source.
  - **As of the sixth review round** (2026-12-21). A reviewer wrote the gate crate's workspace as an inline table, `workspace = { members = ["extra"] }`: a member cargo takes and the script never read, since it found a workspace's members under the `[workspace]` header alone, with lock entries that passed by names borrowed from another workspace. A member folder that is a link was skipped the same way, and cargo follows it. Four rounds had each found one text the script read otherwise than cargo, so it now holds a rule for the whole class: **every key path it looks for, it reads in every form TOML writes one, or refuses every form but the one it reads.** It reads in every form a workspace's `members`, `dependencies` and `package.version` and a package's `name` and `version`; it refuses in every form `[project]` (cargo's older name for `[package]`) and a `workspace` in a member's manifest; it refuses a member behind a link (a Windows junction too), a pattern's match that is no folder and a member without a manifest; and a lockfile's package without a source must be one of that lockfile's own workspace (its root, its members and the path dependencies they reach), by name, once, at the version its manifest gives. `workspace.exclude` and `default-members` stay unread: the first only takes members out, and cargo holds the second to members. The script's header carries the rule, and its tests hold each key path in each form.
  - **The gate's own lockfile is checked by cargo-deny too** (2026-12-20): `just deny` has a fourth pass, `spikes/toolchain-check`, which `just gate` and CI build and run since this phase. Its first run found four advisories in `rustls`, one in `rustls-webpki`, one in `url` and two yanked crates, all in that lockfile alone; the six crates were moved to the versions the workspace's lockfile already holds.
  - **When it goes:** with the git pin itself, at the first crates.io release of azalea that has the teleport fix and passes the gate. Then both are plain crates.io pins again.
- **Still wrong in azalea at that commit, and not part of the gate:** the swap's number (fleet-mc writes its own), a `selector` without `separator` and an `object` component in vanilla's layout (the packet is dropped), the jukebox's one slot, the lectern's 36 slots too many (found in the third review round: the server's lectern has the book alone, measured on vanilla 26.4.1, and azalea's close then copied 36 empty slots into the bot's inventory; older than the bump), the glide's missing passenger check, and its missing check for lava. One more is wrong there and held by no test: the `pattern` argument of a command tree, which azalea's `main` misreads too (the table below). No vanilla command has it, the gate leaves it out on purpose, and a plugin's command with it gets an operator's tree dropped, the outcome the threat model accepts for a tree azalea can't read; an upstream fix of it would go unseen here, so a bump reads azalea's `c_commands` for it. fleet-mc's own tests hold each of the others, so a fix upstream shows (for the glide, `riding::beside_azalea`'s `azalea_alone_starts_a_glide_for_a_passenger` and `…_for_a_bot_in_lava_whose_jump_is_down`, added in the second review round; a third, `…_for_a_bot_on_foot_in_the_air`, holds what vanilla does too and is no fault of azalea's).

## Amendment (2026-12-17): the target is 26.4
### Why
azalea's `main` moved on to 26.4 before a 26.3 commit passed the gate, which is the case Z1 sends back to the user. **The user's decision (2026-12-17): the target is Minecraft 26.4.** Their other decisions stand, with one made clearer: "no fork" means afkfleet never depends on a fork of azalea and never patches it.

| Source | State on 2026-12-17 |
|---|---|
| Minecraft's releases | 26.4 since 2026-12-08; 26.4.1 is at release candidate 4 |
| azalea on crates.io | **`0.17.0+mc26.4`, since 2026-12-13.** It's the same source as its repository's `3daf59f7b`, compared file by file |
| azalea's `main` | `d21a841628` (2026-12-16), still 26.4. Its history was rewritten that day: `d3f0ed613c`, which this ADR measured, is no longer on it |
| azalea's open pull requests | #411 "26.4.1", a draft |
| Paper | 21 builds for 26.4 (50 to 71), **all on the `ALPHA` channel** |

### What was measured again
**The teleport flags, against a vanilla 26.4 server.** A minimal azalea client and a relay that logged every frame; 31 teleports each with 0.17.0 and with `main` at `d21a841628`: 21 read right, 10 wrong, the same in both. A wrong position is corrected by the server within 11 to 77 ms; a wrong look never is; a dismount puts the bot at about twice its coordinates for a moment and loses its fall speed. The user reported it: [azalea-rs/azalea#412](https://github.com/azalea-rs/azalea/issues/412). azalea's rules ask for no AI-written contributions, so the report and any fix are the user's or upstream's, never the AI's.

**The gate on 0.17.0** (`spikes/toolchain-check`, `tests/gate.rs`; every number from vanilla 26.4's own jar or server), on Windows and in a Linux container: the version (778), the player actions azalea sends and the sign packets pass; **the three teleport tests fail, for #412, and the command tree's, for the fault below.** On `main` at `d21a841628` only the teleport tests fail. Against `d3f0ed613c` the version and the player actions fail too, so those tests can fail.

**Both packet ids and registries are right.** All 331 packet ids and all 97 built-in registries of 0.17.0 are in the order of vanilla 26.4's own data generator.

**Four more places where 0.17.0 and vanilla 26.4 differ,** each from vanilla's own code or its server's bytes:

| What | azalea 0.17.0 | Vanilla 26.4 | What follows |
|---|---|---|---|
| `ServerboundPlayerAction`, swap hands | 7 | 8; 7 is `CANCEL_USE_ITEM`, which azalea doesn't know | Only fleet-mc sends a swap: it writes that packet itself |
| `ClientboundCommands`, ten argument types with a payload (`vec2`, `vec3`, `time`, the loot and context types, `pattern`) | read without it, or with the wrong one | a payload each | An operator's command tree is dropped whole (recorded: 33,288 bytes, "Error reading packet commands"); an ordinary bot's is read right. Fixed on `main` (`1e4162d6b6`), which reads that same recording to its last byte, all 2,467 nodes. `pattern` is still wrong there; vanilla's own commands don't use it |
| The new `jukebox` screen | 1 slot of its own | 27: a chest above a jukebox | fleet-mc shows no wrong picture of it |
| Chat components: a `selector` without a separator, every `object` | not readable: the whole packet is dropped | valid | Accepted; pinned by tests |

**The nightly.** `nightly-2026-12-10` (rustc 1.102.0-nightly, `4d56d8a17`, 2026-12-09), the newest at least 7 days old, with `rustfmt`, `clippy` and `llvm-tools-preview` for the three targets. It compiles 0.17.0 on Windows and Linux.

**`cargo deny`:** what "What was measured" predicted, less the git source: the eighteen ignores match nothing, `azalea-registry` is a new parent of azalea-auth, `socks5-impl` is 0.10.3. No new advisory. After Z7's changes all three passes are green.

### What changes in the decisions
- **Z1, Z2 (the source): a release on crates.io,** at least 7 days old, that passes the gate. Then nothing of Z2's git rules is needed: `allow-git` stays empty. If no release passes, one exact commit of azalea's `main` under Z2 as written; the commit with #412's fix counts as soon as it's merged. **Until one passes, the port goes on against 0.17.0 and the pull request stays a draft.** If azalea moves on to a newer Minecraft version first, the work stops and goes back to the user.
  - `scripts/azalea-pin.mjs` (in `just scripts-test`) holds one exact release in every manifest and lockfile, and nothing from git.
  - The lockfiles were resolved with two crates published that same day; both are locked at older versions (`hmac-sha256` 1.1.15, `toml_edit` 0.25.21).
- **Z3 (the gate):** 26.4, protocol 778; the actions azalea's own systems send, and those fleet-mc sends through its enum (start 0, abort 2, stop 3, drop all 4, drop 5, release 6); the relative flags; the sign packets; **a block is mined at vanilla's speed** (added on 2026-12-17, when the live scenarios found it: azalea 0.17.0 leaves every tool's lists of blocks empty and takes a tool's missing speed for 0 where vanilla's is 1, so a bot with a tool in hand never finishes a block; azalea's `main` has it right); and **a new point: an operator's command tree is read whole.** Without it, S2 (ADR-0020) is off for a bot that is an operator: fleet-mc sees no message commands and sends `/me` unsigned. A version with #412's fix has that one too, if it comes after `1e4162d6b6`. The swap isn't part of the gate: fleet-mc writes it.
- **Z4:** `nightly-2026-12-10`.
- **Z6 (Paper):** the user's rule allows no `ALPHA` build, so **the Paper harness waits for 26.4's first build on `BETA` that is 7 days old, or a stable one.** Until then the harness and the tests that need it stay as they are and can't run against 26.4.
- **Z7:** point 1 (`allow-git`, `required-git-spec`) goes. Points 2 and 3 stand, done.
- **Z8:** azalea-auth's `auth.rs` is no longer byte for byte the same: its requests (endpoints, client ID, scope, fields, headers) are; only how it parses the answers changed. fleet-server's adapter still needs no change.

### What changes in Z5, area by area
Read again at `3daf59f7b` by one read-only reader an area. What isn't named here holds as Z5 says it.

- **Everywhere:** see P17.9 in Plan.md. The player-action enum is fixed but for the swap; `AccountTrait` lives in `azalea::protocol::account`, and its `join` gets the finished digest instead of the connection's secret (26.4's handshake is an X25519 key exchange; RSA only signs chat now).
- **Events and chat:** `f32` is the widest a decimal argument gets, so a double is shortened; an NBT byte renders as a number. A kick whose reason azalea can't read loses its class: the session ends as a closed connection. `multiplayer.disconnect.rejected` is a new kick text.
- **The connector:** the resolver's `.unwrap()` can't fail in our build (its only error path is hickory's TLS, which nothing enables). `ClientSessionServerError` has a new `Json` case. Every swing is a `ServerboundPunch` now; vanilla resets a player's idle time on it, as it did on a swing. `RUST_BACKTRACE` makes azalea print a packet error to stderr, outside the JSON log, and `AZALEA_LOG_ALL_PACKET_FIELDS` is new.
- **Commands:** the enum has all 63 types; their payloads are the fault above. An ordinary bot's tree on a vanilla server is read right.
- **Death and respawn:** holds. The Respawn handler also returns early when it can't resolve the dimension.
- **Riding:** holds. The mount's flags are read right, the dismount's wrong (#412), so `slow_riding_scenario` sees two teleports there, and stays red for that reason alone until the pin moves.
- **A scripted mode's inputs:** holds. At yaw 0 `left` moves the bot toward +x, about 4.3 blocks a second. A spear's charge is a held use too. Keys don't steer a glide, and releasing them doesn't end it. azalea's item table (1.29 MB) is parsed on a host thread, at the first item a bot holds.
- **Menus:** 26 kinds: `jukebox` is new. Every gap fleet-mc corrects is still there. **Two faults of our own, older than the bump:** a shift-click onto a partial stack is predicted too low, so its fate can read `rejected` though the items moved, against the user's rule (ADR-0052); and an item inside a container or a bundle can give different `ItemData` for the same bytes.
- **The network edge:** holds. `ClientboundAddEntityMotion` pushes the bot whichever entity it names.
- **Dependencies:** azalea turns on serde_json's `preserve_order`, so in a build that holds azalea, a `serde_json::Value` keeps its keys in the order they were written instead of sorted.

### What the port decided (2026-12-17)
Decided while fleet-mc was ported (Plan.md P17.6 to P17.18), each with its tests. The pull request lists them under **Decided myself**.

- **Chat.** A malformed template still shows its key and its siblings: fleet-mc's own rule now, because azalea 0.17.0 renders nothing there, and one bad placeholder shouldn't empty a kick reason. The five new kinds of component render nothing themselves and keep their siblings, as azalea renders them. A chat message's kind is the value azalea read through the server's own registry.
- **The player actions.** fleet-mc writes the hands' swap itself (8): azalea's number for it is 26.4's "cancel the use". A test holds azalea's wrong number, so its fix shows. fleet-mc keeps its own attack packet, which is the same bytes as azalea's now. The attack, the release and the swap are written only while the server has the bot in the game state.
- **A swing is a `ServerboundPunch`,** and a 26.4 server counts it as activity: a bot that only swings every 20 s stays online past a 1-minute idle timeout, while one that does nothing is kicked (a live test).
- **No glide.** A passenger starts none: azalea's check leaves the passenger out, so `riding/glide.rs` holds a seated bot on the ground for that one check. A script's jump key starts none either: pressed in the air, it waits for the ground, water, lava or a climbable, because releasing keys can't end a glide and the leash has no other lever. If a bot glides anyway, the leash lets go of the right button too, and says so as `LetGo::LeashGliding`.

  > Note (2026-12-21, the fifth review round; Plan.md P17.20): **a step mode's jump starts none either.** A step mode's `Jump` is azalea's own `Client::jump`, down for one game tick wherever the bot is, and nothing guarded it: a mode that jumps every 250 ms jumped again while the bot was still in the air, and with an elytra on azalea started a glide there, which no key ends and no leash follows. Under 0.16.0 a jump in the air did nothing. `riding/glide.rs` now holds azalea's glide check off for every bot whose jump is down in the air, by the rule a script's jump is held back by (`riding::in_the_air`, one function for both), judged inside the same game tick as the check, where no packet comes between. The jump itself is untouched: the server hears the key, a bot on the ground jumps, one in water or lava swims up. Red first on the real path (`GameAction::Jump` through `actions`, azalea's own systems and physics): azalea sent `StartFallFlying` and the bot glided on every tick after.
- **azalea's item table** is loaded once for the process, on a thread of its own (`fleet-mc-items`), when the first connector is made: about 25 ms in a release build, which fell on a bot's host thread at its first held item before. Every session waits for it within its connect timeout. A load that fails ends every session as crashed, with one error line. The thread ends with the load and nothing joins it: a fifth spawned task without an owner (CLAUDE.md's async rules).
- **Left and right:** azalea 0.16.0 had them swapped, 0.17.0 has them right, so a script that strafes moves the other way. fleet-mc's `clippy.toml` bans azalea's own direction setters, whose conversion loses "backward".
- **Menus.** `ItemData` is written through azalea's codec by identifier, with every map sorted at every level, so it needs no registries and is the same inside a world and outside one. A shift-click is predicted as vanilla moves it on the chests, the dispenser, the dropper, the hopper, the bot's inventory, the crafting table and a merchant (`menu/quick.rs` names its source for each); everywhere else it keeps azalea's prediction and goes out unsure, and a correction of it reads `unclear`. The jukebox's screen is a 26th kind that shows no slot and takes no click: the server sends 27 slots of its own, azalea lays out 1, so fleet-mc keeps the bot's own 36 slots itself while it's open and puts azalea's copy right each frame. Nothing says what opens that screen in vanilla, so it has no live test.
- **Riding.** In the live scenario, the checks that depend on how azalea reads a teleport's flags are kept for its end, so every other step runs first. One fast test stays red for [azalea-rs/azalea#412](https://github.com/azalea-rs/azalea/issues/412) until the pin moves: `riding::beside_azalea::the_dismounts_teleport_puts_the_bot_where_the_server_has_it`. *(It went green with the pin of 2026-12-18: the amendment above, and ADR-0026's note.)*
- **Outside fleet-mc.** An audit entry's stored details read back sorted by key in every build, and fleet-server's JSON snapshots sort their maps: azalea's `serde_json` feature made a build with azalea keep the row's order. The last release's stack runs two Minecraft servers, each on its agent's network under the one name the bots are sent to: with a 26.1 server alone, this release's agent would be refused first, and its bots would reach the old agent Failed.
- **What 26.4's server does differently for the tests:** it logs its own messages behind `System chat: `, names a predicate's kind `type`, and shows a swing with `ClientboundSwingAnimation`.

## Context
The bots speak Minecraft Java 26.1, through azalea 0.16.0 from crates.io and `nightly-2026-08-21` (ADR-0003). The user asked for the move to 26.3 (2026-12-06), planned first. The bump guide says a bump "waits for an azalea release". There is none for 26.3:

| Source | State on 2026-12-06 | Minecraft |
|---|---|---|
| Minecraft's releases | 26.3 since 2026-09-15; 26.4 is at release candidate 1 (2026-12-03) | 26.3 |
| azalea on crates.io | `0.16.0+mc26.1` (2026-03-28) is still the newest. 26.2 never got a release | 26.1 |
| azalea's `main` | `d3f0ed613c07c9dcf6046271a6b721553ac39034` (2026-11-30), 85 commits after 0.16.0 (`a253702e25`). It calls itself `0.16.0+mc26.3`: the same number as the release | 26.3 since 2026-11-19 (`4e1b325e08`) |
| azalea's open pull requests | #408 "26.4", a draft by the maintainer; #409, an outside contributor's fix for 26.3's player actions, no review yet | |
| Paper | Its API lists 26.3's builds 3 to 133 on the channel `ALPHA`, 134 to 174 on `BETA`, and 175 (2026-10-11) to 273 (2026-12-01), the newest, on `STABLE` (read on 2026-12-06; read again when the build is chosen, Z6) | 26.3 |

azalea's last two months on `main` were large: bevy 0.18 to 0.20, a new `azalea-codec` crate that every read and write now goes through, registries decoded while a packet is parsed, item types moved from `azalea-inventory` to `azalea-registry`, `PhysicsState` renamed. Most of that landed between 2026-11-19 and 2026-11-30.

## What was measured
A dry run in a throwaway folder (`target/bump-plan/`, not in git): fleet-mc's three azalea dependencies as it declares them (`default-features = false`, `online-mode`), at `d3f0ed613c`, by `rev`. Eight read-only subagents read azalea's source at both commits on GitHub, one per area; their findings are "What changes in azalea" below.

**The graph.** 381 packages; the 25 azalea crates come from the one git source, everything else from crates.io. azalea itself depends on no git source.

**`cargo deny`** with today's `deny.toml` against that graph (`cargo deny --locked --manifest-path <the dry run> check`): four kinds of error and no new advisory.

| Finding | Count | What it means |
|---|---|---|
| `source-not-allowed` | 25 | the azalea crates' git source |
| `advisory-not-detected` | 18 that azalea brought | all seventeen hickory ignores (hickory is 0.26.4 there) and the `rsa` one (rsa 0.10.0 is the fixed version: the advisory now says `patched = [">= 0.10.0"]`). The other three "not detected" are crates the dry run doesn't hold (Rhai's, testcontainers', sqlx's) |
| `rejected` (license) | 1 | `socks5-impl` 0.10.3, GPL-3.0-or-later: the exception names 0.8.7 |
| `banned` | 1 | `azalea-auth`: `azalea-registry` depends on it now and isn't in the wrapper list |

RUSTSEC-2026-0543 (chrono) is still met, so its ignore stays.

**The toolchain.**
- `nightly-2026-08-21`, today's pin, can't compile it: `error[E0635]: unknown feature 'gca_min_const_items'`, `unknown feature 'gca_const_items'` and `error[E0432]: unresolved import 'core::gca'`, in azalea-core.
- `nightly-2026-12-05` (rustc 1.102.0-nightly, `61893d563`, 2026-12-04), the newest, compiles it on Windows. Its `rustfmt`, `clippy` and `llvm-tools-preview` exist for `x86_64-pc-windows-msvc`, `x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu`.

**Two packets, on azalea's `main` at `d3f0ed613c`** (a small program in the dry run, with `Ctx::default()`):

| What | Measured | What a 26.3 server means |
|---|---|---|
| A teleport's relative flags, the int `0x001` (X) | read as `delta_z` | X is relative |
| The same, `0x007` (X, Y, Z) | read as `delta_x`, `delta_y`, `delta_z` | the position is relative |
| The same, `0x018` (both rotations: a mount's answer) | read as both rotations | the same: this one set is symmetric |
| The same, `0x100` (rotate the velocity) | read as nothing | |
| `ServerboundPlayerAction`'s actions | written as 0 to 6 in 26.1's order: abort 1, stop 2, drop all 3, drop 4, release 5, swap 6 | 26.3 put a new action at 1, so abort is 2, stop 3, drop all 4, drop 5, release 6, swap 7 (pull request #409; Minestom's 26.3 branch has the same order) |

So, **on every 26.3 commit of azalea's `main` so far:**
- a finished block is sent as an abort, so **survival mining never completes**, and **a released right button drops an item** (step modes' `hold_use` too). fleet-mc can write its own release and abort; the "stop" comes from azalea's own mining system, which only azalea can fix. #409 fixes both, and is open.
- since `b83c32db62` (2026-11-29), a refactor of the protocol's bit sets, **every teleport whose relative flags aren't the two rotations alone is applied wrongly.** 0.16.0 read bit 0 as X and passed fleet-mc's live suite on 26.1. No upstream issue names it.

## Decisions

### Z1. Where azalea comes from *(the user's decision, 2026-12-06: one exact commit of azalea's own `main`)*
ADR-0003 records that the user chose a released crate over a git revision. So this one went to the user, with three options and a recommendation.

**The user's decisions (2026-12-06):**
1. **Option B.** azalea is pinned at one exact commit of azalea's own `main`, once one passes the gate (Z3), under Z2's rules. **The port starts now:** it doesn't wait for that commit.
2. **No fork: option C is declined.** If azalea's `main` moves on to 26.4 before a 26.3 commit passes the gate, the work stops and goes back to the user, with the options there are then: 26.4, or waiting.
3. **The target stays 26.3.**

**What was put to the user:**

| | Option | What it needs | What it costs |
|---|---|---|---|
| A | Wait for a release on crates.io | Nothing now. Phase 17 would run once it exists | No date, and likely no 26.3 at all: 26.2 never got a release, eight months have passed since 0.16.0, and the maintainer's 26.4 pull request is open. Waiting most likely means going straight to 26.4. The seventeen hickory ignores and the `rsa` one stay until then |
| **B** | **Pin one exact commit of azalea's own `main`.** *Taken* | Z2's rules, and a commit that passes Z3's gate. **Today none does** | It depends on upstream merging #409 and repairing the relative flags while `main` still says 26.3. Once #408 merges, `main` is 26.4 and no 26.3 commit gets another fix |
| C | Pin one exact commit of a fork of the user's own: azalea's last 26.3 commit plus only what Z3's gate demands. *Declined* | A repository of the user's, and Z2's rules with its URL | A repository to keep, and patches of ours on a dependency, which ADR-0012 declined for hickory |

**Why B, as it was recommended:**
- **Not A.** Nothing suggests a 26.3 release, and the bump has a security side: eighteen advisory ignores go, one of them for code that runs (RUSTSEC-2026-0491), and upstream fixed several ways a server could exhaust or crash the parser (below).
- **A commit of azalea's own `main` is the smallest step away from a release:** nothing of ours sits on the dependency.
- **The port can start before a commit passes the gate.** What it changes in fleet-mc (bevy 0.20, the codec, the registries, the renames) is the same on every commit since 2026-11-29, and a later 26.4 bump needs it too. The bump's pull request merges only with a pin that passes Z3.

**What B leaves open, and who closes it.** Whether a 26.3 commit ever passes the gate is upstream's to settle: #409 has to merge, and the relative flags have to be repaired, before `main` becomes 26.4. Nothing of ours stands in for either (Z3). Reporting the relative flags upstream, as an issue on azalea's repository, is the user's own step, never the AI's.

### Z2. The pin's rules, for a git source
- **`Cargo.toml`:** `azalea = { git = "<the URL>", rev = "<the full 40 hex digits>", version = "=0.16.0", default-features = false }`, and `azalea-language` the same. `version` stays, so a commit of another azalea version fails to resolve until the pin is changed on purpose. Never `branch` or `tag`.
- **One revision everywhere:** the workspace's `Cargo.toml` and `Cargo.lock`, `fuzz/Cargo.lock` and `spikes/toolchain-check`. A new test in `scripts/` (run by `just scripts-test`) reads them and fails unless every azalea package comes from exactly that URL at exactly that revision, the revision is 40 hex digits, and no other package in either lockfile comes from git.
- **`deny.toml`:** `[sources] allow-git` names that one repository's URL; `unknown-git = "deny"` stays. `required-git-spec = "rev"` is added, so cargo-deny itself refuses a git dependency by branch or tag. **Weakened** (Z7).
- **`azalea-chat` is no longer a dependency of fleet-mc's:** azalea re-exports it as `azalea::chat` now. `azalea-language` stays (nothing re-exports it), at the same revision.
- **The age rule** (ADR-0025's, the AI's own): the commit has been on the branch for at least 7 days when the bump's pull request opens. A younger one only for a fix Z3 demands, said in the pull request.
- **The record:** this ADR's Decision gets the URL, the revision, its date, the version it calls itself, and how it was chosen. The revision is read on GitHub at that commit: docs.rs has no pages for it, so CLAUDE.md's "check it on docs.rs for the pinned version" gets "for azalea, its repository at the pinned commit".
- **The way back:** the first azalea release on crates.io the fleet moves to empties `allow-git` again and removes the script's git case.
- **What a git source can and can't do.** The revision is a hash of the content, so what's fetched can't change under the pin. It can vanish (a repository deleted, or a commit no branch holds any more): then a fresh build fails, loudly. Cargo's registry copy on crates.io can't vanish that way; that is the difference accepted here, and the threat model gets its row.

### Z3. The gate: which commit may be pinned
A commit may be pinned when all of this holds. Each point is a test the bump adds first, so the gate is run, not read:
1. It says Minecraft 26.3 (protocol 777).
2. `ServerboundPlayerAction` writes 26.3's numbers for every action fleet-mc or azalea sends (abort 2, stop 3, drop all 4, drop 5, release 6, swap 7).
3. A teleport's relative flags read as a vanilla server packs them, for X alone, for the position, for the rotations and for the velocity.
4. `ServerboundSignUpdate` and `ClientboundOpenSignEditor` have 26.3's layout, shown by the first live sign answer (Z5, menus).
5. A nightly with all three components on both targets compiles it (Z4).
6. The whole suite: `just check`, `just test-slow`, `just long-run`, `just demo-agent`.

**What fleet-mc may put right itself, and what it may not.** A packet fleet-mc sends can be written by fleet-mc (as it writes attacks and clicks today): the release, its own abort, the sign answer. A packet azalea's own systems send, or a packet azalea reads, can't be put right from outside. So points 2 (azalea's own "stop") and 3 need the commit itself to be right; no `[patch]`, no fork and no copied system stand in for them.

**If azalea's `main` moves on to 26.4 before a 26.3 commit passes** (its pull request #408 merges): the work stops, and the user decides between 26.4 and waiting (Z1). Until then the port goes on against the newest 26.3 commit, and nothing merges on a pin that fails the gate.

### Z4. The nightly
The bump guide's step 3 stands: the newest nightly whose three components exist for both targets, bisected back only on an azalea error. Added: **start at the newest that is at least 7 days old,** and take a younger one only if azalea needs it. `nightly-2026-12-05` compiles `d3f0ed613c` (measured); `nightly-2026-08-21` doesn't. The `stable` toolchain of `just stable-check` (1.99.0) and the Docker builder's base image move only if the new nightly's lints or the bumped pins need them.

### Z5. What changes in azalea, area by area
Read at `a253702e25` (0.16.0) and `d3f0ed613c` (`main`) by one subagent an area. "Holds" means the guide's claim is still true at `d3f0ed613c`. Nothing here was compiled against fleet-mc; the tasks in Plan.md do that.

**Everywhere (the compile port).**
- **bevy 0.18.1 to 0.20.1.** An observer is `On<Add<LocalEntity>>`, no longer `On<Add, LocalEntity>` (seven places). `ExecutorKind`, `set_executor_kind` and `get_executor_kind` are gone: `Schedule::set_executor(SingleThreadedExecutor::new())`, and there's no getter, so `connector::app`'s two single-threaded tests need a new way to prove it. Messages (`MessageReader`, `add_message`) and the `azalea::ecs` trick for the `Component` derive hold.
- **Every read and write takes a `Ctx`** (azalea-buf): `write(ctx, …)`, `write_raw(ctx, …)`, `azalea_read(ctx, …)`. `Ctx::default()` carries no registries, and writing a value of a data registry with it panics inside azalea (its `expect` says "ctx was expected to have \`Registries\`"). fleet-mc passes the world's registries wherever it encodes an item, and never `Ctx::default()` for one.
- **Moved or renamed:** `PhysicsState` → `ClientMovementState`; `azalea::chat` (the client's plugin) → `azalea::client_chat`, `azalea::inventory`'s plugin → `azalea::client_inventory`; `RegistryHolder` → `azalea::registry::holder::Registries`; `ItemStack`, `ItemStackData`, the components and `DataComponentPatch` → `azalea::registry::item`; `Identifier` → `azalea::Identifier`; `entity_collisions` → `azalea::physics::collision_impl`. Many old paths stay as deprecated aliases, which fail here because CI denies warnings.
- **Data registries are enums of keys now** (`ChatKind`, `DimensionKind`, `Enchantment`, each with `Other(Box<Identifier>)`), resolved against the server's own registry while the packet is parsed. `new_raw`, `protocol_id()` and `DataRegistry` are gone. `ClientboundLogin` has `entity_id` (was `player_id`) and a new `online_mode`.
- **Several `Client` calls return a result instead of panicking** (`set_crouching`, `set_direction`, `component`, `query_self`).
- **The lockfile moves three of our own pins up:** azalea asks for tokio ≥ 1.54.1, tokio-util ≥ 0.7.20 and uuid ≥ 1.29.1.

**Events and chat rendering** (ADR-0011).
- The `Event` enum: **holds**, the same 14 variants.
- `TranslatableComponent::read` is now `into_text_component`; its template rules are the same character for character, the `%0$s` panic included (an overflow, so in this workspace's release builds too: they keep overflow checks on; ADR-0011). azalea's own rendering still grows exponentially, so **fleet-mc's bounded renderer stays.**
- **`FormattedText` has five new kinds** (`Keybind`, `Score`, `Selector`, `Nbt`, `Object`). 0.16.0 failed to read a message that held one; now it arrives. fleet-mc writes nothing for the kind itself and renders its siblings, as azalea does. A kick reason whose top level is one of them has no key.
- **A malformed template:** azalea now renders nothing and loses the siblings; fleet-mc keeps showing the key and the siblings (it drops no server text). That case leaves the "same as azalea" table, with a test of its own.
- **The chat kind comes from the server's registry,** so fleet-mc's lookup by vanilla's order, and its caveat about data packs that reorder chat types, go. A kind that isn't vanilla's (`Other`) counts as chat.
- **A packet with an ID its registry lacks is dropped whole** and logged by azalea at `error` ("Error reading packet"). 0.16.0 kept such a chat line. Only a broken or hostile server sends one.
- All 25 translation keys fleet-core classifies kicks by have the same text in 26.3's table.
- **New tests:** one rendering case for each new kind, a long number as an argument, the malformed template, `Other` as chat, and a bounded parse of a deeply nested component (the new parser's cost on depth isn't known).

**The connector and the plain actions** (ADR-0008).
- `start_ecs_runner`, its return values and its loop (`GameTick` after the frame's `Update`): **hold.** The plugin lists: **hold.** `AccountTrait` and the session server's join: unchanged.
- `write_raw`: the same meaning, plus `ctx`. Batch writing exists only in azalea-protocol's async connection, which the game path doesn't use: **nothing buffers or reorders what fleet-mc writes.**
- **`Client::attack` no longer needs the workaround** (`ServerboundAttack` got its `#[var]`). **Decided: fleet-mc keeps its own attack packet in this bump,** with a new test that azalea's packet is the same bytes. azalea's `attack` acts a tick later and changes the bot's velocity and sprint as a vanilla client's does; taking it is a change of behaviour and gets a task of its own after the bump, not a line in it.
- **The resolver can panic now:** azalea ends its resolver's setup with `.unwrap()`. A failure there would poison it for the process, and every connect after it would end as a crashed session. The bump adds a test of what fleet-mc reports then, and the threat model's row.
- `AZALEA_PANIC_ON_PACKET_ERROR` is a new environment variable that makes azalea panic on an unreadable packet. The agent never sets it; the runbook says so.

**Sending chat, signing and the command tree** (ADR-0020, S2).
- **Commands still go out unsigned** (the TODO is word for word the same, now in `plugins/client_chat/handler.rs`). **S2 and the real-account check's `/me` step stand.** Plain chat is signed as before, and azalea still only signs with RSA and never decrypts.
- `ClientboundCommands`, `BrigadierNodeStub`, `NodeType` and `BrigadierParser::Message`: **hold.**
- **But azalea's list of argument types lags 26.3:** the registry has 62, the enum 57, and an unknown ID is read as the first variant, which carries no payload. If one of 26.3's five new types does carry one, the tree is misread, and either dropped (then `/me` would go out unsigned on a server that enforces signing: S2 silently off) or wrong. **New live test:** a bot made an operator, so its tree holds every command, must still publish `me`, `msg`, `tell`, `w`, `teammsg` and `tm`.

**Death, respawn and "loaded"** (ADR-0020, S22, S27).
- **Every claim of the guide's respawn check holds,** each quoted from the code: the Respawn handler removes `Dead` and `HasClientLoaded` together; nothing else removes `Dead`; only a disconnect removes `HasClientLoaded` otherwise; only `player_loaded_packet` adds it back, in `GameTick`; `add_dead` still puts `Dead` back in the Respawn's frame; every death writes `DeathEvent`.
- New: the Respawn handler now needs the bot's `MinecraftEntityId` and stops before the removal without it. A vanilla server always sends a Login first.
- **New fast test:** azalea's real Respawn and Login handlers run on a world with the bot's components (both are `pub`), so a drift shows without a container.
- Upstream issue #375 proposes that a heal removes `Dead`. If that lands, "nothing else removes `Dead`" breaks: the next bump reads it again.

**Riding and mounting** (ADR-0026; ADR-0036, D12).
- **azalea still has no riding:** `set_passengers` and `move_vehicle` are empty, `is_passenger` is hard-coded, the pick's own-vehicle branch is a TODO. **The `riding` module stays.** `riding/pick.rs` still matches azalea's `pick` line for line.
- `send_position` still decides by `LastSentPosition` and the remainder (now on `ClientMovementState`), and still compares `LastSentLookDirection` with the look alone. Its explicit `.after(PhysicsSystems)` is gone upstream; it is the last link of a chain after `send_sprinting_if_needed`. fleet-mc's own edges still force its order, and the schedule-order test still has Bevy's warning to fail on.
- `ServerboundInteract`, `ServerboundMovePlayerRot` and `LpVec3`: unchanged.
- **A teleport is answered with one packet on 26.3** (`ServerboundAcceptTeleportation` with the position and the look); the `MovePlayerPosRot` that followed it is gone. `slow_riding_scenario` counts those answers and changes with it, and so does ADR-0026's sentence.
- **The relative flags** (above): the mount's own answer is read right by luck; a dismount's or a moved minecart's may not be. Z3, point 3.
- **New tests:** the flags from raw bytes; a seated bot sends no position packet, with azalea's own movement plugin, without a container.

**A scripted mode's inputs** (ADR-0042).
- The four key fields, mining through `MiningSystems` with a block started only from `Update`, a use through `StartUseItemQueued`, `HasClientLoaded`, the default components and the six items used over time: **hold** (the six still have no `consumable` or `blocks_attacks` in 26.3's data).
- **Left and right were swapped in azalea 0.16.0** and are right now: a bot holding `left` walked right. fleet-mc's mapping was always the keyboard's, so nothing changes in code, and **every script that strafes moves the other way after the bump.** It goes into the release notes, with a live check that `left` at yaw 0 moves toward +x.
- Also changed in the tick: sprinting needs food above 6 (was 6 and above); sneaking in water sinks; a jump in the air with a usable elytra starts gliding, which the leash's key release doesn't stop. The leash's rule for a gliding bot is decided in its task.
- **A left click on air sends `ServerboundPunch`:** 26.3 has no serverbound swing. `slow_actions_scenario` watches for the swing and changes with it.
- **Player actions** (above): Z3, point 2; fleet-mc's own release and abort are written with 26.3's numbers by fleet-mc, with a byte test for each.
- The first read of a default component parses azalea's 1.2 MB item table on the host thread, once a process. It's measured (`just load`), and loaded before the first bot connects if it shows.
- azalea's new `From<DirectionStates> for WalkDirection` has a bug (backward is lost); fleet-mc doesn't use it and a rule says so.
- **New tests:** the actions' bytes; the strafe; drop, drop stack and swap doing what they name, and a release dropping nothing, live; goat horn and brush among the items used over time.

**Inventories, menus, clicks and signs** (ADR-0050, ADR-0051; not in the guide until now).
- **All of azalea's gaps that fleet-mc puts right are still there,** each read in the code: one `state_id` for every window; the cursor and `SetPlayerInventory` dropped; the three prediction gaps (a number key read as a slot of the screen, a right-clicked stack left whole, an emptied stack left at count 0); a shift-click on a result slot predicted elsewhere. **Every correction stays.** They act only where azalea left the gap, so an upstream fix later can't correct twice; new tests call azalea's `simulate_click` on each gap, so such a fix fails a test and the correction can go.
- **The menu kinds are the same 25,** with the same slots. fleet-core's `ScreenKind` doesn't change. (26.4's pull request adds a 26th, a jukebox.)
- The click, close, button, trade, rename and statistics packets and every container packet fleet-mc reads: unchanged but for the item's type. `Menu` is boxed in `Inventory`, which fleet-mc's uses don't notice.
- **The sign packets changed:** `ServerboundSignUpdate` is `pos, lines, slot` (was `pos, is_front_text, lines`), `ClientboundOpenSignEditor` has `slot: SignTextSlot`. **No test has ever sent a sign answer to a server** (the price step became an anvil). **New live test:** the harness's `harness sign`, answered through `MenuCommand::AnswerSign`, with the plugin's own record of the lines.
- **`ItemData`'s bytes change** (the component kinds' numbers shifted, enchantments are named by identifier). It's never stored and never on the wire, so only "the same item, the same bytes" must hold: the maps are sorted by identifier, and a new test decodes the same bytes twice.
- **An item with an ID its registry lacks loses its whole packet** (as chat above); the `minecraft:unknown` path for enchantments goes.
- **The barrier:** a click and the statistics request behind it still leave in order. That a 26.3 server still answers the request after everything the click brought (ADR-0036, R1) is measured again by the `menus` scenarios on both servers.

**The network edge and auth** (ADR-0018, ADR-0019, ADR-0020).
- Transfers are still ignored in both states; a resource pack is still only an event, and nothing is fetched; azalea's only HTTP is auth, certificates and the session server: **hold.** The SSRF check still covers the one address azalea dials.
- 26.2 and 26.3 added three clientbound packets (post effects, a transient block, a swing animation); azalea only logs them. Nothing widens what a server can make the client do.
- The session server's URL is still hard-coded: **holds**, so no local fake for the online-mode scenario.
- **azalea-auth's `auth.rs` is byte for byte the same.** fleet-server's adapter needs no change; the user's `just test-ms-account` confirms it, as the guide says.
- **Security fixes upstream since 0.16.0:** a packet can't inflate past its declared length; every read counts its depth and stops at 255; an entity ID of the smallest integer no longer overflows; the `unsafe` unions for components are gone; the entity index no longer leaks. `simd-json` now parses the JSON a server sends before login (a disconnect reason, a status).

### Z6. The test servers
- **Vanilla:** `VERSION: "26.3"` in `deploy/compose.dev.yaml` and `compose.dod.yaml`, and the copies the `pins` tests hold. The pinned `itzg/minecraft-server` image (Java 25) stays unless it can't start 26.3; 26.3 needs Java 25, as 26.1 did.
- **Paper** (ADR-0049): **which build** is the user's rule of 2026-12-06. The newest 26.3 build on Paper's stable channel, if that channel has one; otherwise the newest build on its beta channel that is at least 7 days old; never one of the experimental channel (`ALPHA`). A stable build is at least 7 days old too, as every new pin is: while the stable channel has none that old, the beta rule applies. The channel is read from Paper's API when the task is reached, never from memory or from this ADR's table, and the pull request names the channel and the reason. So a 26.3 whose builds never reach the stable channel doesn't block the phase. With the build go its jar and Mojang's 26.3 server jar by SHA-256, the plugin's `api-version: "26.3"`, and the plugin compiled against 26.3's paper-api with every lint an error, offline as today. The JDK image stays. If the plugin's code meets a changed API, it's ported; the harness's behaviour, which the tests' records depend on, doesn't change.
- **The agent of the last release** (`slow_smoke_an_agent_of_the_last_release_…`, v0.2.1) speaks 26.1 and must go Online in its test. **Its stack keeps a 26.1 server,** pinned beside the old agent's digest as "the Minecraft version that agent speaks", with its own line in the `pins` test. The guide gets this as a step.
- **A mixed fleet** is what that shows in small: an agent that isn't updated yet can't join a 26.3 server, and an updated one can't join a 26.1 server. The release notes and the runbook's "Bots that don't come online" say what an operator sees and that every agent is updated together.

### Z7. `deny.toml`, lints, CI and gates
**Weakened** (each also in the bump's pull request):
1. **`[sources] allow-git`** gains one URL, azalea's repository's. With it, `required-git-spec = "rev"` and the pin test.
2. **The `azalea-auth` wrapper list** gains `azalea-registry`, which depends on azalea-auth since azalea's registries read through the codec. A note in ADR-0018. No member can name azalea-auth any more than before.
3. **The license exception `socks5-impl@0.8.7`** moves to `@0.10.3` (GPL-3.0-or-later, our own license), read again at that version. `minecraft_folder_path@0.1.2` stays.

**Strengthened:**
- **Eighteen advisory ignores go:** RUSTSEC-2023-0071 (`rsa`) and all seventeen for hickory (`unused-ignored-advisory = "deny"` would fail on them anyway). ADR-0012's advisory tables are then empty; its two license exceptions remain.
- `required-git-spec = "rev"`.

**Not planned, and what happens if one seems needed:** no lint is relaxed, no `#[expect]` added, no CI job dropped or made optional, no coverage gate lowered. A new advisory in the new graph gets its own `deps/` pull request first (`.claude/rules/dependencies.md`). If the port seems to need any other weakening, it's decided with an ADR note here and listed under **Weakened**; a coder never makes that call (ADR-0056).

### Z8. Only the user
Never run or worked around by the AI or a subagent:
- **`just test-ms-account`:** the guide's step for the Microsoft adapter, after the comparison above.
- **`just test-real-account`:** a real account's join and signed chat on a 26.3 online-mode server; it holds S2's `/me` verdict.
- **`just test-managed-account`:** Phase 10's managed check, on 26.3.
- **`just dod-*`:** the 24-hour run. The guide doesn't ask for it at a bump; it's offered before the release, since azalea's log lines and its reconnect path changed under it.
- The user's own Minecraft 26.3 client on `just paper-up`, optional.
- Reporting to azalea's repository.
- Merging the pull requests, the tag, `just updater-sign`, the release.

### Z9. The records and the release
- This ADR's Decision replaces ADR-0003's (which gets "Superseded by 0055" for its Decision; its bump procedure already lives in the guide).
- **The guide** (`docs/releasing.md`) is brought up to date in the bump's pull request: where azalea may come from (Z1's outcome), Z2 and Z3 if it's git, a new bullet for menus, clicks and signs, the packets fleet-mc writes itself with their byte tests, the Paper harness, the last release's agent, azalea's log targets that `scripts/dod-log-check.mjs`, `deploy/dev/stack-checks.json` and `scripts/demo-agent.mjs` name, the paths in fleet-mc's `clippy.toml`, and every claim Z5 found changed.
- ADR-0012's table, ADR-0018's note, ADR-0026's sentence on the teleport's answer, ADR-0049's Paper version, ADR-0051's C5; the threat model's rows for azalea's dependencies and the parser; README's status line; `docs/development.md`; the runbook; `THIRD-PARTY-NOTICES.md` (the adapted `pick.rs`); Plan.md §5; `.claude/rules/`.
- **Released as v0.4.1** (v0.4.0's tag was never released: the registry failed one of its pushes, [ADR-0059](0059-a-push-the-registry-fails-is-tried-again.md)), by the guide's "Each release": what operators must run changes (servers on 26.3), and scripts strafe the other way. `updates_from` stays: a host's files and volumes are untouched.

## Consequences
- **Easier:** bots join 26.3 servers without a translation plugin; eighteen ignores and their upkeep are gone; a server's chat types and enchantments are named by the server's own registry.
- **Harder:** the dependency is no release: nobody upstream declared that commit good, so our own suite carries that weight, and Z3 exists because two real faults were found before a line was ported. Every later bump reads Z5's claims again, menus now among them.
- **Accepted:** a git source can vanish (Z2). A server can now make azalea drop a packet by naming an ID outside its own registry, logged at `error`.
- **To revisit:** at azalea's next release (back to crates.io, Z2); at 26.4, which reworks the command tree's types, adds a menu kind and rewrites the shift-click prediction (read in its open pull request).

## Alternatives considered
- **Waiting for a release on crates.io** (Z1's option A). Not taken: see Z1.
- **A fork of the user's own,** with azalea's last 26.3 commit and only what the gate demands (Z1's option C). It wouldn't depend on upstream's timing. Declined by the user (2026-12-06): no fork of azalea.
- **A `[patch]` in our workspace over the crates.io release or over `main`.** Changes of ours carried on the dependency, as a fork would carry them, but hidden in a manifest instead of a commit a reader can open, and `[patch]` doesn't reach `fuzz/` or the spike without repeating it.
- **Pinning #409's own head commit** in azalea's repository (a pull request's head can be fetched by its hash). No fork needed, but that commit lives only as long as the contributor leaves the branch alone, and it doesn't hold the relative flags' repair.
- **Pinning a commit from before 2026-11-29,** without the relative flags' fault. It still has the player actions' fault and the old sign layout, and it predates half the refactor, so a later re-pin would be a second port.
- **Doing the bump on 26.2.** azalea's `main` passed through it; no commit of it has a reason to be chosen over 26.3.
- **Taking azalea's `attack` and dropping fleet-mc's packet in the bump.** Decided against above: a behaviour change belongs in its own task.
