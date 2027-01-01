# Spike S2: the Bedrock chain, by route A

The answer is in [docs/spikes/S2.md](../../docs/spikes/S2.md); this folder is what it was
measured with. Throwaway code (ADR-0060, T2): outside the workspace, not linted, not tested,
never part of a release.

**It doesn't build any more.** It built last with `c93686e5`, the commit before #202: since then
`SessionHandle::send_chat` takes a second argument, the slot a line is meant for, and the calls in
`src/main.rs` pass one (E0061).

- `server/`: the Paper harness (`afkfleet-paper:test`) with Floodgate, ViaVersion and
  ViaBackwards. The bots' direct way in, 127.0.0.1:25570.
- `geyser/`: Geyser beside it, as a program of its own: as a plugin it doesn't start on Paper
  26.4.1. `Discovery.java` answers, inside the rig, for the two public documents Geyser reads at
  the first login. `en_us.json` has the five chat formats Geyser would download.
- `translator/`: ViaProxy with ViaBedrock, 127.0.0.1:25571, and a plugin of ours:
  `LoginPlugin.java` gives a connection its login; `Clicks.java` is the prototype of what
  ViaBedrock leaves out of menus, on only in the second translator, 127.0.0.1:25572 (the
  `clicks` profile).
- `src/main.rs`: a bot of fleet-mc's own session code that runs the same steps on either way in.
- `kicks.sh`: how a second login, a ban, the whitelist and a stop reach the bot.

On the plain chain only one menu a session opens: ViaBedrock drops the statistics request fleet-mc
sends behind a close, so fleet-mc closes every later screen itself (ADR-0036, R1). There each menu
step is run by itself.

No account is involved: the rig's Geyser accepts a login nobody signed. That setting
(`validate-bedrock-login: false`) belongs in this rig alone. Everything listens on 127.0.0.1, and
the network is set up so that the containers can't call out (not tested).

Every download is pinned by its checksum, but **four of the five were a few hours to a day and a
half short of 7 days old** when the rig was first committed (2026-12-23), against the project's
own rule: ViaProxy 3.5.1 (2026-12-17), and ViaVersion 5.13.2, ViaBackwards 5.13.2 and Floodgate
build 143 (2026-12-16). Nothing older speaks Java 26.4.1. Geyser 2.12.2 build 1338 (2026-12-15)
was old enough.

```sh
just paper-image
(cd spikes/s2-bedrock && cargo build)
rig="docker compose -f spikes/s2-bedrock/compose.yaml --profile clicks"
$rig build
$rig up --detach --wait
bot=spikes/s2-bedrock/target/debug/s2-bedrock
steps="identity moves chat latency menus inventory chest takeout shift batch button refused"
$bot direct 127.0.0.1:25570 AfkBot1  $steps
$bot chain  127.0.0.1:25571 .AfkBot1 $steps
$bot clicks 127.0.0.1:25572 .AfkBot1 $steps
$bot chain  127.0.0.1:25571 .AfkBot1 afk:660
$bot chain  127.0.0.1:25571 x        many:10:90
bash spikes/s2-bedrock/kicks.sh
$rig down --volumes
```
