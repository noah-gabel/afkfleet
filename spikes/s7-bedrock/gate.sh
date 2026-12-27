#!/usr/bin/env bash
# The address check outside the translator (gate/Gate.java): the bot plays through the gate; what
# the translator can still reach by itself; a server that names addresses of its choice; a server
# that isn't allowed; and a name from ViaBedrock's own list. It takes the running rig over, and
# leaves the gate's variant running. Give compose files of your own as arguments to add them.
cd "$(dirname "$0")" || exit 1
out=${S7_OUT:-../../target/s7/out}; mkdir -p "$out"
bot=./target/debug/s7-bedrock
rig="docker compose -f compose.yaml -f compose.gate.yaml"
up() { $rig up -d --wait > /dev/null 2>&1; sleep 3; }
log() { docker logs afkfleet-s7-gate-1 2>&1 | grep "s7-gate" | sort | uniq -c; }
reach() {  # from what name port
  MSYS_NO_PATHCONV=1 docker exec "$1" timeout 4 bash -c "</dev/tcp/$3/$4" > /dev/null 2>&1 && echo "  $2 reaches $3 $4" || echo "  $2 can't reach $3 $4"
}
ip() { docker inspect -f '{{(index .NetworkSettings.Networks "afkfleet-s7_rig").IPAddress}}' "afkfleet-s7-$1-1"; }
routes() { MSYS_NO_PATHCONV=1 docker exec afkfleet-s7-translator-1 sh -c 'echo "  its routes, and how many lead out of its own network: $(tail -n +2 /proc/net/route | wc -l), $(awk "\$2 == \"00000000\"" /proc/net/route | wc -l)"'; }
named() {  # what network: is an outside name found there? The translator's image, with the network's own DNS
  MSYS_NO_PATHCONV=1 docker run --rm --name afkfleet-s7-name --network "$2" --entrypoint getent afkfleet-s7-translator-amd64:test hosts example.com > /dev/null 2>&1 && echo "  $1 finds an outside name" || echo "  $1 finds no outside name"
}
# The same probes with and without the wall: one that fails either way would show nothing.
echo "=== without the gate, what the translator reaches by itself"
docker compose -f compose.yaml up -d --wait --remove-orphans > /dev/null 2>&1; sleep 3
geyser=$(ip geyser); paper=$(ip paper); routes
for to in "$geyser 19132" "$paper 25565"; do reach afkfleet-s7-translator-1 "the translator" $to; done
named "a container on an ordinary network" bridge
up
echo "=== with the gate"
geyser=$(ip geyser); paper=$(ip paper); routes
reach afkfleet-s7-translator-1 "the translator" gate 19132
for to in "$geyser 19132" "$paper 25565"; do reach afkfleet-s7-translator-1 "the translator" $to; done
named "a container on the translator's network" afkfleet-s7_inner
MSYS_NO_PATHCONV=1 docker exec afkfleet-s7-translator-1 getent hosts example.com > /dev/null && echo "  the translator finds an outside name" || echo "  the translator finds no outside name"
reach afkfleet-s7-gate-1 "the gate" "$geyser" 19132
echo "=== the bot plays through the gate"
timeout 200 $bot gate 127.0.0.1:25581 .AfkBot1 identity moves sell4 quick:cancel five latency:20 > "$out/gate-play.txt" 2>&1; grep "^S7" "$out/gate-play.txt" | cut -c1-200; log
echo "=== the server names other addresses in its answer"
export S7_HOSTILE=1; up
timeout 60 $bot gate 127.0.0.1:25581 .AfkBot1 afk:3 > "$out/gate-hostile.txt" 2>&1; grep -E "joined|class" "$out/gate-hostile.txt"; log; unset S7_HOSTILE
echo "=== the server itself isn't allowed"
export S7_ALLOW=; up
timeout 60 $bot gate 127.0.0.1:25581 .AfkBot1 afk:3 > "$out/gate-refused.txt" 2>&1; grep -E "joined|event|class" "$out/gate-refused.txt" | cut -c1-250; log; unset S7_ALLOW
echo "=== a name from ViaBedrock's list of servers"
export S7_SERVER_NAME=listed; up
timeout 60 $bot gate 127.0.0.1:25581 .AfkBot1 afk:3 > "$out/gate-listed.txt" 2>&1; grep -E "joined|event|class" "$out/gate-listed.txt" | cut -c1-250; unset S7_SERVER_NAME
up
