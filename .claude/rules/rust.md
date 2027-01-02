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

## A public signature of fleet-core or fleet-mc
**Whoever changes a public signature in fleet-core or fleet-mc also searches `spikes/` for it** (the user's rule, 2026-12-28), and mends what no longer compiles there. The spikes take both crates by path, in workspaces of their own, and no check builds them but `spikes/toolchain-check` (`just gate`): #202 changed `send_chat` and left them uncompiled on `main`, while CI stayed green.

## A Bedrock account on the wire (ADR-0071)
- **A Bedrock login is `BedrockLogin`, never a kind of `SessionCredentials`:** what takes `SessionCredentials` is Java's alone, and `GrantedSession` is the either-or.
- **A match on `BotAccount` or `GrantedSession` names every case,** without a wildcard, so a new kind of account can't be answered for by accident.
- **A server's port is `port_on(edition)`;** `port()` is Java's.
- **The wire's form is fixed** once a release carries it: the field numbers, the key as 48 bytes with the highest first, and `Hello.translator` as yes or no.

## A Bedrock account's sign-in (ADR-0072)
- **No test and no session reaches Xbox Live, PlayFab or Minecraft's Bedrock services.** The chain's fakes are in `infra/msauth/bedrock/tests.rs`; the real services are for the user's check alone, `just test-ms-account-bedrock`.
- **A host is written in `bedrock/mod.rs`,** never read from an answer.
- **PlayFab's login never asks for a new player** (`CreateAccount: false`, the user's decision).
- **A private number is drawn through `SecureRandom`,** never by `aws-lc-rs`'s own `generate`.
- **A multiplayer token becomes a login only through `SignedToken::into_login`,** and its signature isn't checked there: whoever calls it compares the Xbox ID it hands out with the account's.
- **A bot's login leaves only through `SessionTokenService::bedrock_login`,** which makes that comparison each time, also with a kept session. A new refusal of Xbox Live's or PlayFab's gets its fate in `SessionStart`, which linking an account reads too, and a row in ADR-0072's L13.

## The gate to a Bedrock server (ADR-0073)
- **What a gate reads, decides and dials is `fleet_agent::gate`,** over fleet-core alone: nothing of azalea, fleet-mc or fleet-runtime. `client.rs` asks the server, `relay.rs` carries the game, `serving.rs` runs one gate.
- **An address is judged in `gate/address.rs` and nowhere else.** Whoever dials takes a `Target`, or what `AddressRules::resolve` returns, looked up anew for each request; never an address it read or kept itself. The one exception is a `Way` over plain HTTP: the offer goes to the address that said yes to the question, which was judged at most 7 s before (K16). Whoever dials asks `route::from_here` first, which refuses the agent's own machine; for the addresses an answer names, `Judged::away_from_home` counts what it refuses.
- **Only `gate/client.rs` names reqwest's client types;** fleet-agent's `clippy.toml` bans them elsewhere, along with reqwest's unbounded body readers. Every request goes out through `send`, with the addresses judged for it: the client's resolver knows those alone. That and the client's settings (no redirect, no proxy, no second try, no kept connection) are what "it dials only what was judged" rests on: none of them changes without an ADR.
- **A `Way` and a `Replied` are made by the client alone.** An offer goes only the way the question got its yes, and whoever needs the server's address after a request takes it from the connection (`Replied`), never from a lookup.
- **A server's answer reaches the translator only as `Answer::written`.** A new line it needs becomes a typed part in `gate/answer.rs`, with its form and its bound, never a line that's passed through. The offer's lines that go on are `PASSED_ON` in `gate/offer.rs`: a translator release that needs one more adds it there.
- **How much is read, kept and dialled, and how long each wait may be, is in `Limits`,** and its test holds the defaults. How long a single value may be belongs to its form and stands beside its reader.
- **The four HTTP texts are fixed with the plugin** (K14): the tests in `gate/request.rs` hold them word for word. Whoever changes one changes both sides and the protocol's version.
- **No `Debug`, error or log line has a part of an offer, an answer or a query.** An error names the rule that broke and a count. A new type that carries one joins its module's `no_debug_…` test.
- **The translator is refused through `Serving::refuse` alone,** which stores why the gate ends before it sends the status: the status may be lost. An end without a status is stored right after its connection closed.
- **A relay's peer gets nothing but STUN until it has sent STUN itself** (K19), and one address `Limits::unanswered` of it at most, over all of the gate's relays to it: a server's answer may name a stranger. What a relay decides about a datagram is in `Flow`, apart from its sockets.
- **What must hold for any bytes is in fleet-fuzz's `gate` module:** a new rule is added there too. A test of whole gates is in `gate/over_loopback.rs`, against the servers of `gate/servers.rs`, and reaches nothing beyond loopback. It takes the limits of `servers::patient`, and sets only the one it's about, so that a machine that stands still for a while gives the same end.

## The live view's form (ADR-0076)
- **What the agent tells and the app draws is `fleet_core::live_view`,** pure. Its bytes are `message.rs`'s table and the files in `live_view/golden/`; both readers, Rust's `Viewer` and the app's own, are tested with those files. A form an older app would draw wrong raises the version byte.
- **Nobody between the agent and the app reads a message.** The server carries the deflated bytes and knows what stands beside them alone: where a picture begins and where a message ends (ADR-0081). It checks the size, and who may watch.
- **A value is read from the world when its message is made,** never kept from a packet. Whoever reads the world marks what changed, azalea's own guesses while mining too, and calls `settle` only once all of it is written there.
- **Every draft's fate is told with its ticket, `sent` or `lost`,** however late. A place is used again behind a loss, a ticket never. Whoever sends keeps the drafts' order, and behind a lost one drops every draft until one has the lost one's place again or begins a picture.
- **A reader refuses what breaks a bound or the form, never a text for its characters** (F9): it cleans an entity's name itself and takes what's left, and reads a state, a kind or a dimension it has no rule for as unknown. A new text in the form gets the same and an `odd-…` golden file.
- **Missing is never drawn, told or stored as air.** A state nobody can name is missing.
- **Only what a player could see is told** (F10): the cells a way leads to from the bot, those with open sky straight above, and the blocks beside either. Anything else is hidden: no name, no entity, no block entity and no count of it, in a message, a log or an error. Nothing else begins open space, and light leads nowhere but down, from the world's own top and never from the picture's. Whatever tells something new of a bot's surroundings asks `OpenSpace` first.
- **In doubt a block is closed,** and a roof. `Scene::is_open` never says yes to a state Paper's anti-xray calls solid, see-through or not: behind it may be a fake. `lets_sky_through` says yes only where one sees the ground from straight above. fleet-mc's lists are held against Paper's own table (`crates/fleet-mc/src/view/paper.txt`), which a new Minecraft version makes anew.
- **What a server sends in one tick is settled at once,** never in between: the true blocks behind an opening may come in the next packet. An encoder that returned nothing is asked again at the next tick.
- **fleet-mc's reader (`view.rs`, ADR-0080)** tells a block that goes only once the server's word about what's behind it is in, and reads the server's last word where azalea guessed. Whatever else keeps something of a bot for a viewer goes into its `Watch`, which a bot nobody watches doesn't have.
- **Whatever a server can make large has a bound in `caps.rs`,** with its reason. Whoever inflates stops at `MAX_INFLATED`. New data goes into the open places (`Details`) or a kind from 128 on; a server's text is cleaned and bounded before it goes there.
- **A decoded message is never logged:** its `Debug` shows where the bot stands (ADR-0063).

## The live view on the wire (ADR-0081)
- **A message is cut and joined by fleet-proto's `control/view.rs` alone** (`ViewMessage::parts`, `ViewParts`), and its module docs are the contract of both ends.
- **Whoever sends a `WatchView` or a `ViewTaken` asks the hello's `views` level first;** an older agent ends its stream at one, with every bot's. Whoever sends a `ViewPart` or a `ViewStatus` waits for a `WatchView`: an older server drops what it can't read with a `debug` line, so the view would go nowhere and nothing of it would ever be named as taken.
- **The first message of every watch is a `ViewStatus`,** also with nothing to say, and every `ViewPart` counts in `ViewTaken`, a dropped one too.
- **"Still coming" and "couldn't be read" stay two facts** up to the app: never one word for both, and a new picture doesn't end the second.
- **No `Debug`, error or log line has a byte of a view.** A wire message that carries some joins `REDACTED` in fleet-proto's `build.rs`.
- **Who watches a bot is told to the owner of its account alone,** as usernames, never stored and never about themselves (W7).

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
- **A script is compiled and run at its own API level** (ADR-0052, G1). A game object, a hook or a member comes with a level in `api/describe.rs` (`level`, `.v2()`); `api::objects(level)` and `engine::is_reserved(name, level)` say which names a script of that level has, and a newer level's names stay a script's own at an older one, so a stored script never breaks. A member of a newer level on an older object stops the script with `Misuse::NeedsLevel { level, has }`. Level 3's one name, `shift_click_all`, is found by the lexer as any word of that name, whatever stands before it (ADR-0058, S7).
- **What a script reads is a value Rhai can hold:** Rhai counts a value's map entries and text over everything nested in it, against the sandbox's 64 and 1,024 bytes. So a list the API hands out is of numbers (slot numbers), one item is one map, a slot's map keeps its lore while it fits (`turn::kept_lore`), and a helper that needs all of a server's text reads it from the hook's view, never from a map (`menu.lore_has`). The `menu_snapshot` fuzz target holds that anything a server sends is read to the end.
- **A click is judged in the hook against the screen the hook sees** (`turn/menu.rs`): a value first (`bad_value`), then the bot, the screen, the pending action, the click limit. Every action given `ok` waits for exactly one `on_click` (`HookEvent::Click`), which the instance takes before running the hook.
- **A press that waits belongs to the turn** (ADR-0052, G5's note of 2026-12-23): what a server's screen made the session let go of is pressed again by `Turn::press_again`, and a press the limiter refuses there as too soon is owed and made by `press_owed` when it's allowed. Whatever lets go of an input goes through `Turn::let_go`, `let_go_of_everything`, `release_keys` or `let_go_for_a_screen` (with `let_go_but`, which leaves what went down after a screen), so that what is owed is dropped or carried over with it; only "too soon" is ever owed, and nothing a script didn't ask for is pressed.
- **A server's screen and a script without `on_menu_open` is `turn/screens.rs`** (ADR-0061). Each opening is one let-go: the turn keeps the last opening it got over (`ScreenId::opening`, counted from 1 in every session), and one that isn't later is no news. Whoever closes a server's screen for the script notes its opening there, and whatever starts a session's count again resets it. **An opening heard late lets go only of what was down when its screen opened:** whoever sends a press to a session tells the instance where among the openings it went down (`Instance::went_down`, with `ScriptInbox::gone` read right before the send), and an input that's let go without being pressed again is released unless that's certain. The own inventory's let-go is told where the session answers (`Instance::inventory_opened`), never left to an opening the feed may drop. Whose a screen is, its kind says (`is_servers`), never window number 0, which a server's screen can have. No hook of such a script runs behind a server's screen: `Instance::run` closes it first (`close_before_a_hook`), and an event without a hook does too. A script with `on_menu_open` goes through none of it: whatever is added here asks `Instance::closes_screens` first.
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
- **An opening is never skipped for a script without `on_menu_open`** (ADR-0061): no hook of its would hear that everything was let go. One the session was too busy for, or whose close it didn't take, is kept (`ScriptRunner::kept`, one at most) and told again after `BUSY`, never sooner; a later opening takes its place, and what puts the bot somewhere new drops it. The engine's close is never a line in the script's log, however it was answered: a server decides how often one comes too late. An opening and its close that were both unread leave one `Life::MenuMissed` in the opening's place. A test of a screen that a slow session, the server and the bot may each close uses fleet-testkit's `SessionController::open_screen` (`inventory_opens` for the bot's own), which keeps what the session shows, reports and takes in step, and asserts `presses`, which says of each press whether it found the input down already; the property test in `tests/fleet/screens.rs` holds the whole rule.
- **A bot's live facts wait as one update** (`facts/told.rs`; ADR-0063), which never forgets a part of which something is known by now. Whatever tells it more goes through `Told::tell`, never through `LiveUpdate::merge` alone. The updates are pulled by whoever holds the `FactsWatch`, never put on the fleet's event channel, which may drop.

## fleet-mc and a scripted mode's inputs (ADR-0042)
- **Bot threads get a 16 MiB stack, room for the deepest text azalea accepts** (`host.rs`, `HOST_STACK`; the user's decision, ADR-0055). Whatever builds a thread that runs a bot's App uses that constant, and the `…_on_a_host_thread` tests start theirs through `McHostPool`, so they follow it.
- **No glide starts from a bot's keys:** a script's jump that goes down in the air waits for the ground (`script/tick.rs`). A passenger's jump, one in lava (which reaches azalea at once to swim the bot up) and a step mode's in the air (`GameAction::Jump`, azalea's own `Client::jump`, the on-respawn plan's too) are held off around azalea's glide check (`riding/glide.rs`). "In the air" is one rule for both, `riding::in_the_air`. Whatever else reaches azalea's jump joins that guard: the leash's one lever is releasing keys, a glide reads none, and a step mode has no leash (ADR-0055).
- **Nothing is sent outside the game state** (`actions::in_game`; ADR-0065): fleet-mc's own packets (the attack, the release, the swap) and every way it makes azalea send one (chat, a screen's actions, a batch's barrier, a drop, a swing, a respawn, the hotbar slot). A proxy that moves a bot takes it out of that state for a moment, and azalea writes a packet sent then into its log. A new way of sending asks the guard first, in the step that sends (the respawn alone is sent a frame later, ADR-0065), and `connector/sending.rs` gets its case in the state and outside it. Closing a screen behind another, a batch's paced groups, mining and entering a minecart send nothing there only because azalea takes their components away with the state: an azalea bump reads them again.
- **A kick's key comes from `events/map.rs`'s `kick_key` alone** (ADR-0066): the text's root, or the one translation among the direct parts of a root of plain words, which is how a proxy passes on the kick of the server behind it. Never a search through the text, never a part's own parts or a translation's arguments, and never its words. A new shape a proxy sends gets a case in `map.rs`'s tables, with whether it was measured or read; the rule isn't widened for it without an ADR.
- **A chat line waits for the server's reply to the bot's last close or click** (`menu::reply_owed`), at most `REPLY_PATIENCE`, on the caller's side and never on the host thread; then it goes out all the same (ADR-0065; ADR-0036, R1). A server may run a command ahead of what the bot wrote before it, so never send a text past that wait, and a new thing the server answers with a reply of its own gets the same wait.
- **A chat line behind a hotbar selection goes out only once the server said that it read the slot's name, and otherwise not at all** (`menu/line.rs`; ADR-0065's amendment of 2026-12-27). The order of two packets proves nothing about a command, on vanilla or Paper: only the reply to a statistics request behind them does (`ClickGate::ask`, `Word`).
  - **Two cases alone send without that proof,** because no wrong item can be used in them: a server that keeps no hand for the bot (a login lobby, `Hand::has_none`), and slots that are all empty for sure (`hands_are_empty`, the user's decision), which they aren't behind an unread line of the bot's own on a server that has answered before. A third needs an ADR.
  - **Nothing is asked between `StartConfiguration` and the next `Login`** (`Hand::login_due`): azalea has the bot in the game a moment before a server has placed it, and a proxy may drop a question there. Whatever sends a statistics request, or takes a server's silence for an answer, asks it first; what the bot said there stays unread over the login. The slot azalea shows from there on is its own, until the fleet selects one or the next server has named one or answered (`Hand::shows_nobodys_slot`): never compare a line with it, and never name it for one.
  - **A text carries the slot it's meant for** (`SessionHandle::send_chat`): the one its mode selected last before it, or saw. `None` is for a user's line, and where a mode knows no slot: it goes out with the one the bot has. A text with a slot of its own needs that slot's proof once the fleet selected any in the session, never before; a text for none only where the fleet selected one in that world (`Hand::needs_the_slot`).
  - **What the server may have in its hand is `ServersHand`'s to say** (fleet-core), never the last name alone: the bot's names and the server's cross. Whatever changes a hotbar slot by a packet the server doesn't answer (a drop, a swap) counts a `Word::HeldItem`.
  - **The count of replies starts anew only at `StartConfiguration`** (`ClickGate::starts_anew`), where no reply of the last game can come any more; never at a login or a respawn. At a login into a running game a request may already have reached the next server, whose reply would then be taken for a later one's.
  - **What was asked for on one server is never done on the next** (`menu/games.rs`; P18.37). A session call that may wait takes `Games::now` as it's called, before its first await, and every one of its jobs goes through `McSession::call_in`, which refuses it in another game as `NotInWorld`. A new call that waits does the same. A game begins at `StartConfiguration` and at a login that isn't due, never at a respawn, and whoever waits is woken there: for a reply by `Menus`, for a signature by `SigningPlugin`. A wait on anything else needs such a word of its own, and asks for the game before it answers anything else.
  - **What a mode does is for the game the mode saw** (P18.37, second and third round), wherever it waited on its way to the session: its lines, its hotbar selections, and every press, look, drop and use. Whoever runs a hook or a tick reads `SessionHandle::game` before it looks at the bot, never after: noted too early it costs a line, noted too late it sends one with another server's item. `chat/order.rs`'s `Meant` carries it with the slot through the chat queue to `send_chat_in`, and `mode.rs`'s `perform_for` hands it to `perform_in`.
    - **Only what lets go is for no game** (`lets_go` there, which names every action), so that it's never refused for a move. A new action of a mode decides there which it is, and one that goes on by itself after it was taken (a search, a repeated press) keeps its game with it and ends in another one, as `riding`'s `Entering` does.
    - What the script holds ends with its game: the runner tells the instance so at the first look in another one (`ScriptRunner::held_no_more`), before any hook or any pressing again.
    - A menu command names a screen or an editor, which ends with its server. `OpenInventory` names none, so the runner and the session compare the game for it; a new one that names none does the same.
    - A user's line goes through `send_chat`, for no game.
    - A type that wraps a session hands on `game`, `perform_in` and `send_chat_in`, all three (the port's doc says what each costs).
  - A new way of sending a text goes through `McSession::send_chat`, a new way of selecting a slot through `McSession::select`: they take turns there. Whatever else a server might do with the item in the hand, and takes on the command's way, gets the line's wait, never `name_before_an_action` alone.
  - In the runtime, whatever performs a hook's actions or a tick's steps keeps one `LineOrder` for them (`chat/order.rs`): the queue's task delivers a line, so without it a selection overtakes the line.
- **The agent writes none of azalea's own log lines** unless a directive names their target; from `warn` up it counts them by place, without their content (`fleet-agent`'s `telemetry/filter.rs` and `held.rs`; ADR-0065). Never an exception for a line that looks harmless. No test holds a packet or another input from a server that makes azalea write a line: made-up events with azalea's targets prove the same. A refused connection (`tests/azaleas_lines.rs`) and azalea's own reader on a packet it can't read (`unread.rs`'s tests, ADR-0062) are fine: neither says anything that isn't public.
- **`Held` on the bot is the one place that says which keys and buttons are down.** A game action only changes it; `script/tick.rs` writes azalea's key state from it each game tick. Don't call azalea's `walk`, `sprint`, `set_jumping`, `set_crouching` or `left_click_mine` for a script's input: they act a frame late, and the leash and the guards must act inside the tick.
- **The leash, the key state and the mining guards run before azalea's own systems in the same game tick,** and `connector::app`'s probe test pins it. A new system that touches what's held joins their chain in `script/mod.rs`; every system declares its place among azalea's, as for riding (ADR-0026).
- **Mining is behind three guards, each a decision of fleet-core's, applied together in `script/mouse.rs`'s `guard_mining`:** the floor (`may_mine`), the tool (`ToolGuard::allows`) and the blocks a mode lists (`BlockGuard::allows`; ADR-0042, G13). A block a guard holds back only pauses the hold; a new reason to hold a block back joins `allowed` there, so it's judged for what azalea queued, what it mines and what the crosshair is on alike.
- **Everything a snapshot holds is a registry identifier or a number** (`script/facts.rs`): never a name, lore or other text a server chose. A server's own name of a world that is no identifier becomes `minecraft:unknown`.
- **What a server can grow, has a bound:** the passengers index (512, swept), a pending world change and each let-go (one).

## Menus, clicks and signs (ADR-0036, ADR-0050)
- **fleet-core's `script::menu` decides; fleet-mc only feeds it and sends.** A `MenuAction` (a click, a button, a trade, an anvil's name) goes out only after `ClickGate::send` allowed it, on the host thread, at the moment of sending, with the screen as it is then; its barrier goes right behind it. `menu/send.rs` asks the gate first, on a copy of it, and predicts only what it let out: azalea's own prediction can panic on a slot the screen lacks. Every refusal of its own (the plan's) comes before the gate itself takes the action, so nothing is pending and no barrier counted for an action that isn't sent. Every opened screen, close, whole content, slot, cursor and barrier reply is fed to the gate, and `expire` runs every tick. **A close goes out with its barrier behind it too,** and the gate counts it (`ClickGate::send_close`); a server's opening reaches the gate only through `ClickGate::server_opened`, and one before that close's reply is closed too at the frame's end (`menu::close_too`), never reported (ADR-0036, R1, as amended in P17.19).
- **A batch of shift-clicks (`MenuAction::ShiftBatch`) is one action to the gate** (ADR-0058): one pending action, one barrier after its last move, one fate. Its first group goes out in the job that lets it out. fleet-mc keeps what's left of a batch of several groups on `Menus` and sends one group a game tick (`pace`, which declares its place before everything in the tick that reads the inventory), never two of one batch within `GROUP_INTERVAL`, each move read again before it goes. The gate counts the barrier of a batch of one group with the action, as a click's; only a batch of several groups owes one until its last group (`ClickGate::owes_batch_barrier`), and no move of a kept batch goes out unless the gate owes it. Every way a screen ends ends the batch first, with its barrier (`Menus::end_batch`); the bot's own close sends that barrier before the close. A new way for a screen to end joins them.
- **A packet azalea couldn't read is heard of in `unread.rs`, from azalea's own reader's line, and nowhere else** (ADR-0062): its name, how often and its place in the frame, never its text, whatever the log's level. What it means is decided elsewhere:
  - **For the screen:** `menu/lost.rs`'s `CHANGES` names the packets that change the open screen, the cursor or the inventory. A packet `read_packets` starts to read joins it, or the tests' `LEFT_OUT` with its reason. Never a team, a score, chat, the tab list, a title or a boss bar: a sidebar loses several a second. The gate hears of a loss in the packets' order (`ClickGate::unreadable`), and while the screen is unsure only a close goes out.
  - **For a kick:** `events/kick.rs` tells the bridge, and only a connection that closes right after becomes `DisconnectReason::KickUnread`. How many in a row is `UnreadKicks`, in `BotState`'s running states: `transition` alone changes it.
  - **For the log:** `unread/log.rs`, at most once a minute for a bot over all its sessions. A system in the App isn't in the session's span by itself: it holds the span and names it as the event's parent.
- **A sign editor is answered only through `SignDesk::answer`,** never by fleet-mc itself. A screen opening, a death or a world change ends both the screen and the editor (`ClickGate::closed`, `SignDesk::ended`), and a sign editor's opening closes the screen.
- **`ItemData` is an item's whole component patch in a canonical encoding:** the same components, the same bytes, at every level and with no registries (`menu/canon.rs`). Never compare items by a part of them.
- **Text a server chose reaches a script only as `ServerText` or `Lore`,** cleaned and bounded there; components only as identifiers and numbers.
- **fleet-mc's `menu` module (ADR-0051):**
  - A window's state ID comes only from the content and slot packets a vanilla client applies to that window; never read azalea's `Inventory.state_id`.
  - What azalea 0.17.0 leaves out of its `Inventory` (the cursor, `SetPlayerInventory`, window 0's hotbar in the open screen) is put right in `menu::read_packets`, before any system that reads the inventory. While a screen azalea lays out otherwise than the server is open (a jukebox's: 1 slot where the server sends 27; a lectern's: the book and the bot's 36 where the server sends the book alone), fleet-mc keeps the bot's own 36 slots itself and puts azalea's copy right (`menu::settle`), in a frame in which either was written and only a slot that differs, since a server chooses how large a stack is. `menu::laid_out_otherwise` and fleet-core's `ScreenKind::shows_slots` name the same kinds, and a test holds them equal over every `MenuKind`.
  - fleet-mc sends its own click, close and sign packets. A click uses azalea's `simulate_click` with the gaps `menu/send.rs` puts right; a shift-click is predicted by `menu/quick.rs` as vanilla moves it, and goes out unsure (`ClickGate::send_unsure`) on a screen it can't follow exactly. `menu/pins.rs` holds each of azalea's gaps against azalea alone: an azalea bump reads the pins that fail, then azalea's click handler and prediction, and the slow `screens` scenarios hold the result.
  - No action goes out while a fate is unread. A new menu event joins `MenuReport` in the bridge with a bound of its own, never a queue that grows with what a server sends.
  - An item's text is rendered with `render_within`, a small multiple of what fleet-core keeps.
- **The bot's own slots and the live view (ADR-0063, B2 to B7):**
  - Whatever changes a bot's own slots, or ends a screen, tells `menu/own.rs` (`OwnSlots`), with the packet it came in: a slot it wasn't told of isn't known to the live view, and at the frame's end the last word on each slot is what azalea's copy has (`OwnSlots::settle`).
  - A screen that ends while the frame's packets are read is closed in azalea's copy through `Menus`' `closing` mark, once they were all read. `close_too` and the bot's own close trigger theirs themselves, never between two packets.
  - The armor's and the offhand's slots told in window 0 behind a screen are taken too (`beside_a_screen`), which a vanilla client leaves out.
  - The held slot of the live view is the one that was named to or by the server (`held_named`), never azalea's `selected_hotbar_slot`.
  - **The bot names its hotbar slot where the server may have another** (`menu/hand.rs`, `OwnSlots::wants_named`): each game tick behind the word that its client has loaded, once. An action that uses what's in the hand and goes out at once (the attack, the swap, a drop, a release of the use button) calls `menu::name_before_an_action` first; one that's queued to the game tick goes behind the slot's name there, and `connector::app`'s tests hold each order against an azalea bump.
  - **Whether the server heard that the bot's client has loaded is `OwnSlots::server_heard_the_load`,** never azalea's `HasClientLoaded`, which outlives a configuration, a login and a respawn nobody could read.
  - **The drop key's prediction is `menu::drop_from_the_hand`,** beside `OwnSlots::predicted` on purpose: no fate ever answers a drop. It takes nothing where the server drops nothing, and where nobody knows (before the server heard of the load) the copy stays and the slot is doubted (`OwnSlots::may_have_dropped`). A script's drop goes through `script/mouse.rs`, so that a held right button doesn't read it as a use.
  - A packet that says what the live view keeps joins `live.rs`'s `TELLS` or `menu/lost.rs`, so that an unread one ends it.
  - A new order of closes and slots is first a step of `live/tests/orders.rs`.
  - What nobody knows any more is doubted (`OwnSlots::doubt`), never taken out of what was told: a script reads azalea's copies, and those are put right by what was told all the same.
  - An action that predicts slots names them to `OwnSlots::predicted`, and its fate goes to `OwnSlots::ended`. Whatever ends a container on the bot alone, without a close to the server, leaves `hidden` set: no click is believed until the server opens or closes one, or the bot sends a close.
  - What a look reads of an item has a bound a server can't raise: texts through `render_within`, enchantments through `MOST_LISTED`, and a name's length is looked at before its text is made.

## A server's sidebar (ADR-0068)
- **What a line looks like, and when it's known, is fleet-core's `Board` to say** (`hud/board.rs`), never fleet-mc's. fleet-mc's `hud` tells it the packets in their order, the unread ones in their places. A packet that tells of the scoreboard joins `hud`'s `TELLS`, with what a lost one may have changed.
- **A server's text of which a value is read goes through `hud/text.rs`,** never through `render_within`: the chat's renderer drops fonts and icons without a trace, and `1<icon>5` would read as 15.
- **What a player can't read as it's written is `Piece::Masked`, never text.** A new style or code that hides or voids text joins `Look` in fleet-mc's `hud/text.rs`, and `push` in fleet-core's for raw codes.
- **Whether a `-` is a sign has two rules in `hud/reader.rs`, and never a third:** right behind a label `Label::is_parted_by_a_dash` (a sign only behind `:` and `=`), anywhere else on a line `is_a_sign_behind`, held equal to `find_amount` over ASCII by a test.
- **A line form the coordinates rule gets wrong is a case in one of its three tables first,** and a cost or a gap in the module's header (`hud/coordinates.rs`). `Debug` of anything that holds a sidebar's lines never prints one that reads as coordinates.
- **Work that looks at everything the board keeps is done once for a packet, never for each name in it:** a server chooses how many there are.
- **A value read from a look is sent on, stored or acted on only once it stood for two looks some time apart** (a second, not a tick, for a value that's only shown): a look can fall between two packets that belong together, and a lost segment comes again only after 200 ms or more.

## The watchdog and a bot's hangs (ADR-0069)
- **A session is judged in `Watch`** (fleet-runtime's `actor/watchdog.rs`), which adds up look by look how long it stalled; one look adds 5 s at most, so a machine that stood still costs a session little, and no look is skipped. Only the time the session ticked counts against its server: a new stamp is counted there through `ticked_on`, never up to the look. A test that leaps over time is a machine that stood still; one that means a running machine steps a second at a time.
- **The tick stamp comes from azalea's tick broadcast, the world stamp from its `Event::Tick`,** which comes only while the bot is in a world. Both are taken in the session's loop, and each moves once a game tick: the slow tests count ticks by the tick stamp (`ticks_pass`). Nothing of ours is added to the App's `GameTick`.
- **Only a hung session counts as a hang** (`WatchdogTimeout`); a silent server, a dead link and a bot kept in no world are `LivenessTimeout` and never do (the user's rule, 2026-12-30). Only a deliberate start begins a bot's hangs anew, never anything a server can cause.
- **What of a bot's hangs outlives its agent is `HangNote`'s to say** (fleet-core): when they were, and never what became of the bot. An actor notes it before it reports or does anything about a new state (`HangNotes`), and whether it stops a bot is worked out where the bot starts. A new way for a bot's run to begin or end asks `HangNote` too.

## fleet-textures (ADR-0077)
- **It opens nothing:** no file, no connection, no tokio, no log line. Its callers hand it a reader, store what it returns, and call it off the async runtime.
- **Nothing of Mojang's in the repository:** no jar, picture, model or golden file made from one. Tests make their jars up with `src/made_up.rs`; a real jar is only for `examples/measure.rs`, by hand, from `target/`.
- **Only `MINECRAFT` is a jar the app reads.** `JarIdentity::made_up` is for tests and the feature `fuzzing`, which fleet-fuzz and the desktop app's tests enable and no production build has.
- **What must hold for any bytes is fleet-fuzz's `textures_jar`.** It reads a pack from the layout's text, as `src/tests/read.rs` does.
- **A new loop or buffer over what a file says takes a bound in `limits.rs`** and a case in `src/tests/bounds.rs` that breaks it by one. What grows with a file is bounded over the whole pack, never for each file alone, and the sum at the top of `limits.rs` is worked out again.
- **What's parsed and kept is counted in memory** (`kept.rs`): a new list or text in `Model` or `Blockstate` joins its `size`, and the test `everything_…_is_counted` beside it.
- **No untagged serde enum that can hold itself:** serde copies all that's inside at every level.
- **The pack's layout is the text at the top of `src/pack.rs`.** A change to it raises `VERSION`, changes the page and both golden files; `src/tests/read.rs` reads a pack from that text alone, never with the writer's constants.

## The textures on the person's PC (ADR-0079)
- **Only `textures` in the desktop crate opens a jar, a launcher's folder or a connection to Mojang,** and nothing of it happens before the person's yes. A new place for a jar is a whole file name in `textures/places.rs`, never a folder that's listed, and needs the user's word.
- **Every jar goes through `places::read` or `places::unpacked`,** which check it before anything is read from it.
- **No path, no file's name and no address** in an argument, an answer, an error, a `Debug` or a log line of it. A failure is a word in `TexturesFailure`.
- **What's under way is a `Phase`.** A new piece of work begins with `begin`, from the states it may begin in, and ends in a settled one on every way out. Work on a jar or a pack goes through `off_the_runtime`.
- **The answer is stored and read through `Files::say` and `Files::answered` alone.** Every state a stopped step can leave on the disk reads as "not asked" or a no; a new step joins the table in `files.rs`'s tests.
- **No test reaches Mojang:** `download.rs`'s tests have a server on loopback, and a test that only needs a failing download gives an address nobody listens at.

## Crate-local `clippy.toml` files
**Crate-local `clippy.toml` files** (`fleet-core`, `fleet-mc`, …) must repeat every setting of the root `clippy.toml`: the test allowances and the `disallowed-methods` bans. Clippy reads only the nearest file and doesn't merge them. `just scripts-test` fails when one is missing (`scripts/clippy-config.mjs`, ADR-0011).

## The five spawned tasks without an owner (CLAUDE.md's async rules)
- fleet-mc's host threads: their jobs belong to the thread's `JoinSet` and end with its stop signal (ADR-0011).
- fleet-mc's load of azalea's item table (`connector/items.rs`): one std thread, `fleet-mc-items`, once for the process, started with the first connector. It ends with the load and nothing joins it; a session waits for it through a watch channel, within its connect timeout, and a load that panics is a closed channel (ADR-0055).
- the bot actor's teardown task: its `JoinSet` owns it, it runs to the end because the port guarantees `disconnect()` finishes, and an aborted actor aborts it too (ADR-0013).
- fleet-client's refresh and code-step tasks: once their request may reach the server, the request, the save and the adoption run in a task of their own, so a dropped caller can't lose a rotated refresh token or orphan a session. The caller awaits its handle; it runs to the end, bounded by its request's and its store calls' timeouts (ADR-0017).
- the desktop keychain's blocking calls: a call that outlives fleet-client's 5 s store timeout runs on in its `spawn_blocking` thread until the OS returns. It holds its entry's turn (a tokio mutex per origin, shared by every store of that entry, taken before the thread starts), so the next call on that entry starts only after it ends, and a call that timed out while waiting never runs (ADR-0017).

## Architecture rules
Moved from `CLAUDE.md` word for word (2026-12-31).

**Crates and dependencies** (full table in Plan.md §4):
- `fleet-core` is pure: no IO, no tokio, no azalea. It contains domain types, the bot state machine, policies, `authorize()` and the Minecraft port traits.
- **Only `fleet-mc` may depend on `azalea`. No member depends on `azalea-auth` directly**: it enters only through azalea's own crates, and a `deny.toml` wrapper entry enforces it (ADR-0018).
- azalea code runs only on the MC host threads in `fleet-mc` (current-thread runtime + `LocalSet`). Never call azalea from a normal tokio task.
- **Only `fleet-script` may depend on `rhai`** (a `deny.toml` wrapper entry enforces it; ADR-0036). It's pure and synchronous like `fleet-core`: no IO, no tokio, no clock. Its rules are in `.claude/rules/rust.md`.

**Bot lifecycle:**
- Every lifecycle change goes through `fleet_core::bot::transition()`. Actors execute the effects it returns and never decide state themselves.
- Disconnect handling follows the core classifier. Never reconnect against a duplicate login: that means a human is playing.
- **What an end means for a bot is `BotRules::classify`'s to say, which knows the bot's edition** (ADR-0082). A Java bot's answer stays `ConflictTexts::classify`'s: a rule for a Bedrock bot never changes a Java bot's.
- **A Bedrock bot's tries at a server that restarts have a count of their own,** `Restarts` in its running states: three, 5 minutes apart. `transition()` alone changes it, and it's never the unreadable kicks' count or the hangs'.
- A scripted mode runs in its session's mode runner task, and its hooks take turns (ADR-0043). What outlives the session is in the bot's `ScriptSlot`, and every way out releases what the script held; the rules are in `.claude/rules/rust.md`.

**Ports:**
- In the runtime, ports are generic traits with `fn …(&self) -> impl Future<Output = T> + Send`.
- Server ports used as `Arc<dyn Trait>` take `#[async_trait]`. When mocking them, put `#[automock]` **above** `#[async_trait]`.

**Server layering:** `http/handlers` → `app` services → `ports` → `infra`.
- Handlers only parse input, authorize, call a service and map the result. No business logic, no SQL.
- Services own use cases, transactions and audit entries.
- Writes go through `Store::write()`, a `WriteTx` on the one write connection, whose `commit(entry)` takes the audit entry. Its few named exemptions, each with an ADR note, and the rule for a new one, are in `.claude/rules/server.md`.

**Shared types:**
- Every API DTO lives in `fleet-api-types` (serde + garde + ts-rs + utoipa). A test keeps its `OpenAPI` schemas equal to the TypeScript export.
- Never hand-write a TypeScript type that mirrors a Rust DTO.

**Config:**
- figment, with secrets only through `*_file` paths.
- Binaries stay thin: `main.rs` wires things up; logic lives in the library part.

## Rust rules
Moved from `CLAUDE.md` word for word (2026-12-31).

**Idioms**
- Edition 2024. Use iterators and `?`.
- Use newtypes for IDs and validated values ("parse, don't validate").
- Constructors are `new`, `try_new` or `TryFrom`; use a builder for more than 3 optional parameters.
- Mark pure functions that return values `#[must_use]`.
- Take `&str` / `&[T]` parameters. No `clone()` just to satisfy the borrow checker without thinking it through.

**Banned in non-test code** (the lints enforce this):
- `unwrap`, `expect`
- `panic!`, `todo!`, `unimplemented!`
- direct indexing or slicing; use `.get()`
- `as` casts that can truncate; use `TryFrom`

Don't silence lints with `#[allow]`. If an exception is truly needed, use `#[expect(lint, reason = "…")]`, listed under **Weakened** in the PR.

**The one pre-approved exception: generated code.** The prost/tonic output in `fleet-proto` is included in a dedicated module, e.g. `pub mod generated`, with a comment saying it's generated. That module may carry `#[allow(missing_docs, unreachable_pub, clippy::pedantic, …)]`. Use `#[allow]` there, not `#[expect]`, because generated code may or may not trigger each lint. Never put hand-written code in that module.

**Never:** `unsafe`, or `#![feature(...)]`. The nightly toolchain exists only because of azalea.

**Errors**
- One `thiserror` enum per module or boundary.
- Variants carry context (IDs, kinds), not free-form `String`s.
- Convert at boundaries with `From` or `map_err`.
- Internal errors never reach API clients: they get a generic message plus a `request_id`.
- `anyhow` is allowed only in `main.rs`.

**Logging (`tracing`)**
- Use structured fields (`bot_id = %id`) and a span per request or bot.
- Levels:
  - `error`: a human must act
  - `warn`: a fault was recovered
  - `info`: lifecycle events
  - `debug`: details
- Chat content is logged only at `debug`.
- The agent's JSON lines put an event's fields next to the line's own keys, and a duplicate key in one line is ambiguous (most tools keep only one value). So no field may be named `timestamp`, `level`, `target`, `message` (other than tracing's own), `span`, `spans` or `fields`, and no span field `name` (ADR-0014).

**Documentation:** every public item has a `///` doc (including `# Errors`), and every module has a `//!` header explaining its role. This is enforced:
- `missing_docs` is a workspace lint, and CI denies warnings, so an undocumented public item fails the build.
- `just check` runs `cargo doc` with warnings denied, so broken doc links fail too.

## Async & concurrency rules
Moved from `CLAUDE.md` word for word (2026-12-31).

- **Never block the runtime.** CPU-heavy work (argon2, crypto on large data) goes to `spawn_blocking`. No `std::thread::sleep`, and no blocking file IO in async code.
- **Every network or IO await has a timeout** (`tokio::time::timeout`), or a comment explaining why it doesn't need one.
- **Channels are always bounded.** No `unbounded_channel`: clippy's `disallowed-methods` bans it. The only exceptions are the two channels azalea's API forces on `fleet-mc`, each marked with an approved `#[expect]` (ADR-0011).
- **Never hold a `std::sync::Mutex` guard across `.await`.** Prefer message passing to shared locks.
- **Every spawned task has an owner** (`JoinSet` / `TaskTracker`) and a child `CancellationToken`. No fire-and-forget `tokio::spawn`. There are five approved exceptions, each owned and ended in its own way: fleet-mc's host threads, fleet-mc's one load of azalea's item table, the bot actor's teardown task, fleet-client's refresh and code-step tasks, and the desktop keychain's blocking calls (ADR-0011, ADR-0013, ADR-0017, ADR-0055; the details are in `.claude/rules/rust.md`).
- **`tokio::select!` branches must be cancel-safe**, or have a comment explaining why it's fine.
- **Overload is an explicit error.** When a queue is full or a rate limit is hit, return `QueueFull`, `RateLimited` or `429`. Never wait forever.
