# Spike S2: the Bedrock chain, by route A

The answer is in [docs/spikes/S2.md](../../docs/spikes/S2.md); this folder is what it was
measured with. Throwaway code (ADR-0060, T2): outside the workspace, not linted, not tested,
never part of a release.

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
the containers can't call out.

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
$bot chain  127.0.0.1:25571 x        many:10:60
bash spikes/s2-bedrock/kicks.sh
$rig down --volumes
```
