# Spike S7: Bedrock through ViaProxy, with a plugin of our own

The answer is in [docs/spikes/S7.md](../../docs/spikes/S7.md); this folder is what it was measured
with. It started as a copy of [S2's rig](../s2-bedrock/). Throwaway code (ADR-0060, T2): outside
the workspace, not linted, not tested, never part of a release.

- `server/`: the Paper harness (`afkfleet-paper:test`) with Floodgate, ViaVersion, ViaBackwards and
  a small plugin with the menus to click in (`plugin/src/s7/Menus.java`): a sell menu of four rows,
  one of six, one that cancels every click and moves the items itself, and others. The bots' direct
  way in, 127.0.0.1:25580.
- `geyser/`: Geyser beside it, as a program of its own. `Discovery.java` answers, inside the rig,
  for the two public documents Geyser reads at the first login. `en_us.json` has the texts Geyser
  would download.
- `translator/`: ViaProxy's official release with the ViaBedrock in it, 127.0.0.1:25581, and
  **the plugin** (`plugin/src/s7/`):
  - `Login.java` gives a connection its login, one that nobody signed.
  - `Screens.java` and `Menu.java` show the bot a menu as the server built it, with its own slots.
  - `Clicks.java` turns the bot's clicks into the requests a Bedrock client sends for them.
  - `Answers.java` tells the bot what became of a click or a close, from what the server sent.
  - `Kicks.java` gives a kick its meaning back.
  - `Plugin.java` and `Session.java` tie them to ViaBedrock.
- `gate/`: the address check outside the translator, whose network leads nowhere else.
- `src/main.rs`: a bot of fleet-mc's own session code that runs the same steps on either way in, or
  a whole `fleet-agent` with a script (`agent <config>`). `src/bin/world.rs` writes down azalea's
  world. Everything measured goes to `target/s7/out/`, which isn't committed.

**No account is involved:** the rig's Geyser accepts a login nobody signed. That setting
(`validate-bedrock-login: false`) belongs in this rig alone. Everything listens on 127.0.0.1, and
the containers can't call out.

Every download is pinned by its checksum, and 9 to 11 days old when it was measured (2026-12-26),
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
bash hands.sh chain; bash sell.sh chain; bash world.sh   # hands and sell also take `direct`
bash gate.sh                # the address check, with everything it has to refuse
bash kicks.sh                                            # restarts the rig's Paper
docker compose down --volumes
docker compose up -d --wait; bash linked.sh              # needs a fresh rig
docker compose down --volumes
```

The variants:
- **Geyser as a plugin in the server,** without ViaVersion:
  `docker compose -f compose.yaml -f compose.plugin.yaml up -d --build --wait`
- **The address check outside the translator:** the same with `compose.gate.yaml`. `S7_HOSTILE=1`
  plays a server that names addresses of its choice, `S7_ALLOW=` refuses the server itself.
- **arm64 under emulation:** `S7_ARCH=arm64`.
- `S7_SHIFT=single|pair|naive`: how a shift-click goes on in a menu that takes the stack back.
- `S7_SILENCE=ask|wait|assume`: what the plugin does when the server says nothing about a click.
  `assume` isn't honest: it stands in for a fate fleet-mc doesn't have.
