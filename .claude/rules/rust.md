---
paths:
  - "crates/**/*.rs"
  - "apps/desktop/src-tauri/**/*.rs"
  - "**/clippy.toml"
---

# Rust details
Moved from `CLAUDE.md` word for word; it points here.

## azalea and the Microsoft flows
Under CLAUDE.md's "Only `fleet-mc` may depend on `azalea`":
- `fleet-mc` may use only `azalea::auth::sessionserver` and `azalea::auth::certs`, through azalea's re-export, to join with a server-issued Minecraft token.
- The Microsoft flows (device code, Microsoft tokens, refresh, the Minecraft session) belong to `fleet-server` alone, in its own adapter (`infra/msauth`, reqwest with its own requests; ADR-0018). `fleet-mc`'s `clippy.toml` bans azalea's Microsoft flows (ADR-0011).
- Only `infra/msauth/client.rs` names reqwest's client types, through the one builder; fleet-server's `clippy.toml` bans them elsewhere, along with reqwest's unbounded body readers (ADR-0018).

## The test-only and start-up crates
- `fleet-integration` holds only tests: the real server and the real managed agent together, in-process (P10.9's loopback suite, Phase 10's DoD check, P11.7's full flow). Nothing depends on it, and everything it uses is a dev-dependency; it isn't in `stable_crates`, since azalea comes in through fleet-agent (ADR-0019, U19, U21).
- `fleet-startup` holds only the binaries' process start-up and lifecycle code: the config loader and its errors, the `[log]` types, the log layer, the panic hook, the stop signals (`OsSignals`) and the secret-file loader (`secret_file`, which reads every `*_file` secret of both binaries with one set of rules; ADR-0016). Internally it depends only on `fleet-core`. Its filter always caps `azalea_auth`, `tungstenite` and `tokio_tungstenite` at `info` and lets panic reports through; a binary only adds rules through `FilterRules` (ADR-0015, ADR-0020).

## fleet-script and Rhai (ADR-0036, ADR-0040)
- **Only `fleet-script` names a Rhai type.** Everything else uses its own: `Program`, `Instance`, `Action`, `CompileError`, `ScriptError`. fleet-core's `script` module holds what doesn't depend on the language.
- **The pin on `rhai` is exact** (`=1.27.0`). Before using any Rhai API, read it for that version on docs.rs or at the tag in Rhai's repository; fleet-script's tests of Rhai's own behaviour (the engine's and the compiler's `rhai_…` tests, the sandbox tests) are what a bump is checked against.
- **Never weaken the sandbox without an ADR:** no `unchecked` or `internals` feature, no package beyond the eight `engine.rs` picks (Rhai's language-core package has a `sleep` that blocks the thread), no anonymous functions, no optimizer for the compiler, no limit of 0 (to Rhai, 0 is "no limit").
- **The state is looked at only through `state.rs`,** with `try_read`: Rhai's own access to a locked shared value waits 50 ms.
- **A function of the API is registered in `api.rs` and described in `api/describe.rs`;** a test holds the two equal. It returns plain data (a map, a number, a text), never a type of ours, so a script can keep it in its state.
- **The examples are the files in `crates/fleet-script/scripts/`.** The reference shows them word for word; a test holds that.
- **The reference's tables are generated** from `api/describe.rs` (a reason's meaning is its `reason_meaning`): `just gen` writes every table `docs/scripting.md` marks (`<!-- generated table: … -->`), and the suite holds them equal. Never edit a table between the marks (ADR-0046).
- **"Convert to script" is `convert.rs`:** a step mode written as the script that does what its steps do, with what it does differently as notes. Its tests run fleet-core's `ModePlan` beside the converted script (`tests/suite/convert.rs`): a new action or schedule of a step mode, or a change to a call a converted step makes, changes the converter and keeps them equal (ADR-0046).
- **A hook runs on a thread with at least 2 MiB of stack** (a runtime worker or a test's thread): the instance ends a hook at 1 MiB.
- **An instance is handed a `Stopwatch`** (fleet-core's port) and ends a hook at 5 ms and a second's hooks at 20 ms: a hook's operations don't bound its time (ADR-0040's amendment). fleet-script itself reads no clock; tests time a hook with fleet-testkit's `ManualStopwatch`, never with the OS's clock, except the three tests of the reviewer's cases, which assert why a hook stopped and never how long it took.
- **A script is compiled and run at its own API level** (ADR-0052, G1). A game object, a hook or a member comes with a level in `api/describe.rs` (`level`, `.v2()`); `api::objects(level)` and `engine::is_reserved(name, level)` say which names a script of that level has, and a newer level's names stay a script's own at an older one, so a stored script never breaks. A member of a newer level on an older object stops the script with `Misuse::NeedsLevel2`.
- **What a script reads is a value Rhai can hold:** Rhai counts a value's map entries and text over everything nested in it, against the sandbox's 64 and 1,024 bytes. So a list the API hands out is of numbers (slot numbers), one item is one map, a slot's map keeps its lore while it fits (`turn::kept_lore`), and a helper that needs all of a server's text reads it from the hook's view, never from a map (`menu.lore_has`). The `menu_snapshot` fuzz target holds that anything a server sends is read to the end.
- **A click is judged in the hook against the screen the hook sees** (`turn/menu.rs`): a value first (`bad_value`), then the bot, the screen, the pending action, the click limit. Every action given `ok` waits for exactly one `on_click` (`HookEvent::Click`), which the instance takes before running the hook.
- **The time of day is `clock.rs`:** jiff's bundled zones, the hook's own moment; never a system zone and never a clock of its own.

## fleet-runtime and a script's runner (ADR-0043)
- **A hook runs on the mode runner's task, after it took a turn** (`ScriptTurns`): at most one fewer hooks than the runtime has workers run at once, and a script keeps its turn until it has yielded once. Never run a hook, or anything else of that size, outside a turn; never hold a turn across a session call.
- **One hook a turn.** `Instance::wake` runs one due timer; the runner comes back for the next.
- **What outlives a session is in the bot's `ScriptSlot`,** which the supervisor keeps: the instance, the limiter, the chat watch. The runner reaches the instance only through `ScriptSlot::turn`, which hands it a copy of the limiter and takes the copy back, so a hook that panics costs the bot no limit; a poisoned slot is a crashed script, never an `unwrap`.
- **The actor is the one reader of a session's events.** What a script must hear goes through the session's `ScriptFeed`, which stays bounded whatever a server sends; a new kind of event joins `Life`, never a channel of its own.
- **Whoever ends a runner's task releases what it held.** The runner clears the session's `held` mark only after its own last `ReleaseAll` went through; the actor reads the mark wherever a runner's task ends.
- **A script's text is logged at `debug` only:** a log line, an error's message, a declared message as sent. An `info` line about a script names the hook, the line and a label.
- **A reply's window opens from the chat delivery's outcome,** never where the hook asks and never where the message is queued (ADR-0037, C4).
- **fleet-runtime still reads no clock of the OS's:** a hook's time comes through `FleetParts::stopwatch`. The agent's `OsStopwatch` is the one that reads it.
- **Screens, clicks and sign editors reach a script through the feed** (`Life::Menu…`, `Life::Clicked`, `Life::SignOpened`), bounded as fleet-mc's bridge bounds them (ADR-0051, C2; ADR-0052, G6). The runner performs `Action::Menu` through `SessionHandle::menu`; an action the session didn't send is queued as the script's next `on_click`, a fate that never comes ends at `FATE_PATIENCE`, and `on_menu_update` runs at most once a game tick. Every miss is a log line through `log`, never `note`: the click limit bounds them.

## fleet-mc and a scripted mode's inputs (ADR-0042)
- **Bot threads get a 16 MiB stack, room for the deepest text azalea accepts** (`host.rs`, `HOST_STACK`; the user's decision, ADR-0055). Whatever builds a thread that runs a bot's App uses that constant, and the `…_on_a_host_thread` tests start theirs through `McHostPool`, so they follow it.
- **No glide starts from a bot's keys:** a jump that goes down in the air waits for the ground (`script/tick.rs`), and a passenger's, and one in lava, which reaches azalea at once to swim the bot up, is held off around azalea's glide check (`riding/glide.rs`). The leash's one lever is releasing keys, and a glide reads none (ADR-0055).
- **fleet-mc's own packets (the attack, the release, the swap) are written only in the game state** (`actions::in_game`), as azalea's own are.
- **`Held` on the bot is the one place that says which keys and buttons are down.** A game action only changes it; `script/tick.rs` writes azalea's key state from it each game tick. Don't call azalea's `walk`, `sprint`, `set_jumping`, `set_crouching` or `left_click_mine` for a script's input: they act a frame late, and the leash and the guards must act inside the tick.
- **The leash, the key state and the mining guards run before azalea's own systems in the same game tick,** and `connector::app`'s probe test pins it. A new system that touches what's held joins their chain in `script/mod.rs`; every system declares its place among azalea's, as for riding (ADR-0026).
- **Mining is behind three guards, each a decision of fleet-core's, applied together in `script/mouse.rs`'s `guard_mining`:** the floor (`may_mine`), the tool (`ToolGuard::allows`) and the blocks a mode lists (`BlockGuard::allows`; ADR-0042, G13). A block a guard holds back only pauses the hold; a new reason to hold a block back joins `allowed` there, so it's judged for what azalea queued, what it mines and what the crosshair is on alike.
- **Everything a snapshot holds is a registry identifier or a number** (`script/facts.rs`): never a name, lore or other text a server chose. A server's own name of a world that is no identifier becomes `minecraft:unknown`.
- **What a server can grow, has a bound:** the passengers index (512, swept), a pending world change and each let-go (one).

## Menus, clicks and signs (ADR-0036, ADR-0050)
- **fleet-core's `script::menu` decides; fleet-mc only feeds it and sends.** A `MenuAction` (a click, a button, a trade, an anvil's name) goes out only after `ClickGate::send` allowed it, on the host thread, at the moment of sending, with the screen as it is then; its barrier goes right behind it. `menu/send.rs` asks the gate first, on a copy of it, and predicts only what it let out: azalea's own prediction can panic on a slot the screen lacks. Every refusal of its own (the plan's) comes before the gate itself takes the action, so nothing is pending and no barrier counted for an action that isn't sent. Every opened screen, close, whole content, slot, cursor and barrier reply is fed to the gate, and `expire` runs every tick. **A close goes out with its barrier behind it too,** and the gate counts it (`ClickGate::send_close`); a server's opening reaches the gate only through `ClickGate::server_opened`, and one before that close's reply is closed too at the frame's end (`menu::close_too`), never reported (ADR-0036, R1, as amended in P17.19).
- **A sign editor is answered only through `SignDesk::answer`,** never by fleet-mc itself. A screen opening, a death or a world change ends both the screen and the editor (`ClickGate::closed`, `SignDesk::ended`), and a sign editor's opening closes the screen.
- **`ItemData` is an item's whole component patch in a canonical encoding:** the same components, the same bytes, at every level and with no registries (`menu/canon.rs`). Never compare items by a part of them.
- **Text a server chose reaches a script only as `ServerText` or `Lore`,** cleaned and bounded there; components only as identifiers and numbers.
- **fleet-mc's `menu` module (ADR-0051):**
  - A window's state ID comes only from the content and slot packets a vanilla client applies to that window; never read azalea's `Inventory.state_id`.
  - What azalea 0.17.0 leaves out of its `Inventory` (the cursor, `SetPlayerInventory`, window 0's hotbar in the open screen) is put right in `menu::read_packets`, before any system that reads the inventory. While a screen azalea lays out otherwise than the server is open (a jukebox's: 1 slot where the server sends 27; a lectern's: the book and the bot's 36 where the server sends the book alone), fleet-mc keeps the bot's own 36 slots itself and puts azalea's copy right (`menu::settle`), in a frame in which either was written and only a slot that differs, since a server chooses how large a stack is. `menu::laid_out_otherwise` and fleet-core's `ScreenKind::shows_slots` name the same kinds, and a test holds them equal over every `MenuKind`.
  - fleet-mc sends its own click, close and sign packets. A click uses azalea's `simulate_click` with the gaps `menu/send.rs` puts right; a shift-click is predicted by `menu/quick.rs` as vanilla moves it, and goes out unsure (`ClickGate::send_unsure`) on a screen it can't follow exactly. `menu/pins.rs` holds each of azalea's gaps against azalea alone: an azalea bump reads the pins that fail, then azalea's click handler and prediction, and the slow `screens` scenarios hold the result.
  - No action goes out while a fate is unread. A new menu event joins `MenuReport` in the bridge with a bound of its own, never a queue that grows with what a server sends.
  - An item's text is rendered with `render_within`, a small multiple of what fleet-core keeps.

## Crate-local `clippy.toml` files
**Crate-local `clippy.toml` files** (`fleet-core`, `fleet-mc`, …) must repeat every setting of the root `clippy.toml`: the test allowances and the `disallowed-methods` bans. Clippy reads only the nearest file and doesn't merge them. `just scripts-test` fails when one is missing (`scripts/clippy-config.mjs`, ADR-0011).

## The five spawned tasks without an owner (CLAUDE.md's async rules)
- fleet-mc's host threads: their jobs belong to the thread's `JoinSet` and end with its stop signal (ADR-0011).
- fleet-mc's load of azalea's item table (`connector/items.rs`): one std thread, `fleet-mc-items`, once for the process, started with the first connector. It ends with the load and nothing joins it; a session waits for it through a watch channel, within its connect timeout, and a load that panics is a closed channel (ADR-0055).
- the bot actor's teardown task: its `JoinSet` owns it, it runs to the end because the port guarantees `disconnect()` finishes, and an aborted actor aborts it too (ADR-0013).
- fleet-client's refresh and code-step tasks: once their request may reach the server, the request, the save and the adoption run in a task of their own, so a dropped caller can't lose a rotated refresh token or orphan a session. The caller awaits its handle; it runs to the end, bounded by its request's and its store calls' timeouts (ADR-0017).
- the desktop keychain's blocking calls: a call that outlives fleet-client's 5 s store timeout runs on in its `spawn_blocking` thread until the OS returns. It holds its entry's turn (a tokio mutex per origin, shared by every store of that entry, taken before the thread starts), so the next call on that entry starts only after it ends, and a call that timed out while waiting never runs (ADR-0017).
