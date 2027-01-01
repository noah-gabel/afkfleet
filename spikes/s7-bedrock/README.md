# Spike S7: Bedrock through ViaProxy, with a plugin of our own

The answer is in [docs/spikes/S7.md](../../docs/spikes/S7.md); this folder is what it was measured
with. It started as a copy of [S2's rig](../s2-bedrock/). Throwaway code (ADR-0060, T2): outside
the workspace, not linted, never part of a release, and without tests but for three of the plugin's files.

- `server/`: the Paper harness (`afkfleet-paper:test`) with Floodgate, ViaVersion, ViaBackwards and
  a small plugin with the menus to click in (`plugin/src/s7/Menus.java`): a sell menu of four rows,
  one of six, one that cancels every click and moves the items itself, one that stops cancelling
  halfway, one that puts another menu in its place, and others; a server that stands still in every
  click, in one, or in a close; and one that fixes how far its players see (`rcon "s7 distance 10
  5"`). The bots' direct way in, 127.0.0.1:25580.
- `geyser/`: Geyser beside it, as a program of its own. `Discovery.java` answers, inside the rig,
  for the two public documents Geyser reads at the first login. `en_us.json` has the texts Geyser
  would download.
- `translator/`: ViaProxy's official release with the ViaBedrock in it, 127.0.0.1:25581, and
  **the plugin** (`plugin/src/s7/`):
  - `Login.java` gives a connection its login, one that nobody signed.
  - `Current.java` puts right what ViaBedrock's login and the status request before it have in an outdated form.
  - `Sounds.java` leaves out the server's sounds: a bot has no use for them. The tests of these three
    (`plugin/test/`) run while the image is built.
  - `Screens.java` and `Menu.java` show the bot a menu as the server built it, with its own slots.
  - `Clicks.java` turns the bot's clicks into the requests a Bedrock client sends for them.
  - `Shifts.java` does the same for its shift-clicks, one or a whole batch.
  - `Answers.java` tells the bot what became of a click or a close, once the server has answered.
  - `Kicks.java` gives a kick its meaning back.
  - `Plugin.java` and `Session.java` tie them to ViaBedrock.
- `proxy/`: Velocity between Geyser and Paper, for the variants with a proxy: with Floodgate, or
  with Geyser on it too.
- `gate/`: the address check outside the translator, whose network leads nowhere else. It also
  plays a server further away: `S7_DELAY` milliseconds each way.
- `product/`: an agent's part around **the product's own translator** (P18.52), with made-up logins:
  `Agent.java` makes a login for each bot that connects, opens a gate that only passes on, hands the
  login over and connects the bot with its one-time key.
- `src/main.rs`: a bot of fleet-mc's own session code that runs the same steps on either way in, or
  a whole `fleet-agent` with a script (`agent <config>`). `src/bin/world.rs` writes down azalea's
  world. Everything measured goes to `target/s7/out/`, or where `S7_OUT` says, and isn't committed.
- `takeover.sh` and `takeover.patch`: [S1's tool](../s1-takeover/) on this rig.

**No account is involved:** the rig's Geyser accepts a login nobody signed. That setting
(`validate-bedrock-login: false`) belongs in this rig alone. Everything listens on 127.0.0.1, and
the containers can't call out.

Every download is pinned by its checksum, and 9 to 12 days old when it was measured (2026-12-26/27),
but for Geyser 2.13.0 build 1357 of the second variant below: that one was built the same day.

```sh
just paper-image
cd spikes/s7-bedrock
CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 cargo build
docker compose up -d --build --wait
bot=target/debug/s7-bedrock
$bot direct 127.0.0.1:25580 AfkBot1  sell4 six sell quick:cancel quick:later five again cannot respawn
$bot chain  127.0.0.1:25581 .AfkBot1 sell4 six sell quick:cancel quick:later five again cannot respawn
$bot chain  127.0.0.1:25581 .AfkBot1 slow:1500 times:200 load:10:60
$bot chain  127.0.0.1:25581 .AfkBot1 closing:700 behind:700 resend:resend resend:resendlater
bash hands.sh chain; bash sell.sh chain                  # both also take `direct`
$bot chain  127.0.0.1:25581 .AfkBot1 fill:27/wait fill:36/wait fill:27/shift1 hand:20 hand:20/50
bash sell.sh chain fill; bash sell.sh chain quick        # the same menu, by a real script
bash far.sh far quick:cancel closing:700                 # both ways, from 0 to 150 ms away
bash takeover.sh chain                                   # and direct
bash gate.sh                # the address check, with everything it has to refuse
bash kicks.sh                                            # restarts the rig's Paper
docker compose down --volumes
docker compose up -d --wait; bash linked.sh              # needs a fresh rig
docker compose down --volumes
docker compose up -d --wait; bash world.sh               # so does this one
docker compose down --volumes
```

The variants:
- **Geyser as a plugin in the server,** without ViaVersion:
  `docker compose -f compose.yaml -f compose.plugin.yaml up -d --build --wait`
- **The product's translator** (`afkfleet-translator:dev`, from `just images`) in the place of the
  rig's: the same with `compose.product.yaml`, alone or over `compose.proxy.yaml`. It has the
  product's bounds and stands on the servers' network; the address check is the agent's, so there's none here.
  What only it does, over `compose.proxy.yaml` with `--profile second` (P18.52):
  ```sh
  bash moves.sh chain                    # a script goes on while the proxy moves its bot: six ways, ten times each
  $bot chain 127.0.0.1:25581 .AfkBot1 tick:10 quick:cancel noise:5/60   # a batch's pace; packets dropped unread
  $bot chain 127.0.0.1:25581 .AfkBot1 second:5                          # a click in one menu opens another
  $bot chain 127.0.0.1:25581 .AfkBot1 transfer:mc.example.com           # ends its session, as the next one does
  $bot chain 127.0.0.1:25581 .AfkBot1 transfer:plain.example.com        # the same without an add-on: Geyser kicks
  ```
  With the server far away: `S7_COMPOSE="-f compose.product.yaml -f compose.productfar.yaml" bash far.sh product quick:cancel`.
  The rig's Geyser has an add-on of its own for the transfer (`geyser/transfers/`). The servers' `/tpa <ms>`
  asks the proxy for a move as a network's own does, `s7 gives` and the lines `s7-join`, `s7-closed` and
  `s7-quit` say where a player's stacks are.
- **The address check outside the translator:** the same with `compose.gate.yaml`. `S7_HOSTILE=1`
  plays a server that names addresses of its choice, `S7_ALLOW=` refuses the server itself.
- **Behind a proxy:** the same with `compose.proxy.yaml`. The bots' direct way in is Velocity then,
  and Paper has no way in of its own. Velocity makes the secret it shares with Paper at the first
  start, in a volume. A second server behind it comes with `--profile second`:
  ```sh
  docker compose -f compose.yaml -f compose.proxy.yaml --profile second up -d --build --wait
  $bot chain 127.0.0.1:25581 .AfkBot1 move:none move:open/4 move:click/6/flip   # /server, there and back
  bash kicks.sh proxy                    # needs both files' images, and starts the second one itself
  S7_JAVA=velocity S7_COMPOSE="-f compose.proxy.yaml" bash far.sh proxy fill:27/wait fill:36/wait
  ```
  The proxy takes one login each three seconds from an address, so wait between two runs.
- **Behind a proxy, for a Java bot alone** (P18.41), without the Bedrock chain:
  ```sh
  docker compose -f compose.yaml -f compose.proxy.yaml up -d --wait velocity paper
  bash kicks.sh proxy direct             # every kick, on the direct way
  bash selector.sh proxy                 # an operator's words with a selector in them
  bash elsewhere.sh now                  # a second Velocity in front of the same server (compose.twoproxies.yaml,
                                         # which it starts): the account logs in there while the bot is on
  ```
  `S7_BOT` names another build of the bot, to hold a fix against the code before it.
- **While a proxy moves a Java bot** (P18.37), behind Velocity or behind BungeeCord
  (`bungee/`, `compose.bungee.yaml`; no Bedrock chain). `cross.sh` takes the rig down with its volumes,
  starts the proxy, its two servers and the gate between the bot and the proxy (`compose.move.yaml`,
  127.0.0.1:25582) afresh, and moves the bot there and back, ten times a case:
  ```sh
  bash cross.sh velocity                 # near far slow held lumps; or only the parts it's given
  bash cross.sh bungee
  docker compose -f compose.yaml -f compose.bungee.yaml -f compose.move.yaml down --volumes
  ```
  - **Always afresh,** since BungeeCord looks its servers' addresses up once, as it reads its
    configuration: servers made anew behind a running one may have each other's, and it moves the bot
    to the server it's on.
  - **What it plays:** a line, a selection and a click at every moment of a move, with the next
    server's hotbar on the line's slot or on another one; what a hook asks for that saw the last
    server; the proxy 100 ms away; a next server that's busy; a last server that stands still.
    `src/crossing.rs` has a case's words.
  - **How it knows which server ran a line, and with what:** the servers' command `/hand <id>` logs the
    slot and the item it met, and the two servers have other items in the same slots (`s7 hotbar`,
    `s7 saves`). `s7 connect <player> <server> <ms>` asks the proxy for a move as a plugin does.
  - `S7_TRIES` says how often each case is tried, `S7_BOT` and `S7_OUT` as above.
  - The gate's `S7_LUMP` holds what comes from the server back for that many milliseconds and passes it
    on in one piece.
- **Geyser as a plugin of the proxy:** `compose.proxygeyser.yaml` behind those two.
- **A run that goes on without the shell that started it** (P18.10, part 0): `stay.sh` with
  `compose.stay.yaml`. The bot and what measures the translator are containers of the rig's then, the
  translator runs with the limits and switches a build would give it, and nothing is published. All of
  it writes into a folder of its own under `target/s7-stay/`.
  ```sh
  bash stay.sh build                     # the bot for Linux, in Docker's own Rust image
  bash stay.sh start stay:10/2 2         # ten minutes, a menu and a measurement every two
  bash stay.sh start stay:240/10 10      # four hours
  bash stay.sh look                      # how it's going: safe at any time
  bash stay.sh start "drops press:gate press:open press:flow press:back cart" 5   # cart last: it ends its session
  S7_WAY="direct paper:25565 AfkBot1" bash stay.sh start "drops cart" 5           # the same without the translator
  bash stay.sh down
  ```
  - **`stay`:** the bot stands in a pen among a farm's animals, with teams that come and go, sounds and
    a text that changes, and every few minutes puts two stacks into the menu that keeps them and takes
    them back. `stay.txt` has a line a menu, `translator.txt` the memory, the threads, the log files and
    each kind of warning, `answers.txt` how long each of the plugin's questions waited, `events.txt`
    what the bot got.
  - **`drops`, `cart`, `press`** (`src/farm.rs`): items on the ground, a minecart, and the sell button.
    `drops.txt`, `cart.txt` and `press.txt` have the server's word and the bot's for each case. Over the
    translator the bot thinks it sits 0.35 blocks higher in a cart than it does, so those lines say FAIL.
  - **`silent`**, `silent:leave`, `silent:back` (`src/farm.rs`): a server that never answers the plugin's question behind a click.
    `docker exec afkfleet-s7-paper-1 rcon "s7 distance 4 4"` makes this one so, before the bot joins: it
    then sends everyone its own distance, whatever a client asks for. A batch in the menu that keeps its
    items isn't confirmed there; the step says what the bot and the server have then, 20 s later and
    after the close, with room for the stack in the inventory and with none.
- **arm64 under emulation:** `S7_ARCH=arm64`.
- `S7_SHIFT=group|single|naive`: how a batch goes on in a menu that cancels its clicks: in the bot's
  own groups, one click after the other's answer, or without looking at what the menu does.
- `S7_ASK=distance|statistics`: what the spike's own plugin asks the server with. `statistics` plays a
  server that doesn't answer the other question. The product's plugin knows only the distance
  (ADR-0075, L14).
- `S7_WAIT=answer|none`: whether the plugin holds a click back until the one before it is answered.
  `fill:27/flow` sends one a tick without waiting, `fill:27/wait` waits for each.
