# Spike S2: the Bedrock chain, by route A

The answer is in [docs/spikes/S2.md](../../docs/spikes/S2.md); this folder is what it was
measured with. Throwaway code (ADR-0060, T2): outside the workspace, not linted, not tested,
never part of a release.

- `server/`: the Paper harness (`afkfleet-paper:test`) with Geyser, Floodgate, ViaVersion and
  ViaBackwards.
- `translator/`: ViaProxy with ViaBedrock, and a plugin of ours that gives a connection its login.
- `src/main.rs`: a bot of fleet-mc's own session code that runs the same steps on either way in.

No account is involved: the rig's Geyser accepts a login nobody signed. Everything listens on
127.0.0.1 alone, and the containers can't call out.

```sh
just paper-image
(cd spikes/s2-bedrock && cargo build)
docker compose -f spikes/s2-bedrock/compose.yaml up --build --wait
bot=spikes/s2-bedrock/target/debug/s2-bedrock
$bot direct 127.0.0.1:25570 AfkBot1  identity moves chat latency menus chest shift batch button
$bot chain  127.0.0.1:25571 .AfkBot1 identity moves chat latency menus chest shift batch button
$bot chain  127.0.0.1:25571 .AfkBot1 afk:660
$bot chain  127.0.0.1:25571 x        many:10:60
docker compose -f spikes/s2-bedrock/compose.yaml down --volumes
```
