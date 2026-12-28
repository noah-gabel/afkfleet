#!/usr/bin/env bash
# selector.sh: can an operator's `/kick` words carry a translation (ADR-0066)? A pig whose name is
# one, named by command, and a kick that names the pig by a selector: without a proxy and behind one.
#   docker compose up -d --wait paper; bash selector.sh
#   docker compose -f compose.yaml -f compose.proxy.yaml up -d --wait velocity paper; bash selector.sh proxy
cd "$(dirname "$0")" || exit 1
out=${S7_OUT:-../../target/s7/out}; mkdir -p "$out"
bot=${S7_BOT:-./target/debug/s7-bedrock}
rc() { MSYS_NO_PATHCONV=1 docker exec afkfleet-s7-paper-1 rcon "$1" 2> /dev/null; }
file=$out/selector-${1:-alone}.txt
rc 'kill @e[type=pig]' > /dev/null
rc 'summon pig 0 -60 0 {NoAI:1b,Invulnerable:1b,PersistenceRequired:1b,CustomName:{translate:"multiplayer.disconnect.banned"}}'
timeout 60 "$bot" direct 127.0.0.1:25580 AfkBot1 afk:12 > "$file" 2>&1 &
for _ in $(seq 40); do sleep 0.5; grep -q 'joined=' "$file" && break; done; sleep 2
rc 'kick AfkBot1 Put off by @e[type=pig,limit=1]'
wait
rc 'kill @e[type=pig]' > /dev/null
grep -aE 'Got disconnect packet|Kicked|class' "$file" | cut -c1-900
