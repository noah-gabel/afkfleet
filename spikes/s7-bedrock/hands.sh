#!/usr/bin/env bash
# hands.sh <direct|chain>: a real script, run by fleet-agent's own fleet and script engine, mines a
# block, picks it up, places one and eats; then what the server recorded. The rig must be up.
cd "$(dirname "$0")" || exit 1
out=${S7_OUT:-../../target/s7/out}; mkdir -p "$out"
case $1 in direct) port=25580 player=AfkBot1 ;; chain) port=25581 player=.AfkBot1 ;; *) echo "hands.sh <direct|chain>"; exit 2 ;; esac
rc() { MSYS_NO_PATHCONV=1 docker exec afkfleet-s7-paper-1 rcon "$1"; }
script=$(pwd -W 2>/dev/null || pwd)/scripts/hands.rhai
cat > "$out/agent-$1.toml" <<END
name = "s7"
[log]
format = "pretty"
filter = "info,fleet_agent=debug"
[runtime]
heartbeat_file = "$(cd "$out" && (pwd -W 2>/dev/null || pwd))/alive"
[[standalone.bots]]
username = "AfkBot1"
server = "127.0.0.1:$port"
script = { file = "$script" }
END
# The place: the bot looks south at a stone, with a floor before it. A first login puts it there.
./target/debug/s7-bedrock "$1" 127.0.0.1:$port $player afk:18 > "$out/hands-place-$1.txt" 2>&1 &
sleep 6
rc "clear $player" > /dev/null
rc "fill -2 -60 -2 3 -57 6 minecraft:air" > /dev/null
rc "setblock 0 -59 2 minecraft:stone" > /dev/null
rc "gamemode survival $player" > /dev/null
rc "gamerule spawn_mobs false" > /dev/null
rc "difficulty easy" > /dev/null
rc "kill @e[type=!player]" > /dev/null
rc "tp $player 0.5 -60 0.5 0 0" > /dev/null
rc "item replace entity $player hotbar.0 with minecraft:iron_pickaxe" > /dev/null
rc "item replace entity $player hotbar.1 with minecraft:bread 5" > /dev/null
rc "item replace entity $player hotbar.2 with minecraft:dirt 5" > /dev/null
rc "effect give $player minecraft:hunger 4 255 true" > /dev/null
sleep 4
echo "S7 $1 before: $(rc "data get entity $player foodLevel") $(rc "data get entity $player Pos") $(rc "harness state $player")"
wait
from=$(docker logs afkfleet-s7-paper-1 2>&1 | wc -l)
NO_COLOR=1 S7_LOG=info,fleet_agent=debug ./target/debug/s7-bedrock agent "$out/agent-$1.toml" > "$out/hands-agent-$1.txt" 2>&1 & bot=$!
for _ in $(seq 60); do sleep 1; grep -q 'done' "$out/hands-agent-$1.txt" && break; done
sleep 1
echo "S7 $1 after: $(rc "data get entity $player foodLevel") $(rc "data get entity $player Pos")"
echo "S7 $1 the server has $(rc "harness state $player")"
for x in -1 0 1; do for z in 1 2 3; do rc "execute if block $x -60 $z minecraft:dirt run say S7 $1 dirt at $x -60 $z" > /dev/null; done; done
echo "S7 $1 the stone is $(rc 'execute if block 0 -59 2 minecraft:stone')"
sleep 1; kill $bot; wait $bot 2> /dev/null
docker logs afkfleet-s7-paper-1 2>&1 | tail -n +$((from + 1)) > "$out/hands-server-$1.txt"
grep -E "s7-|dirt at|harness-consume" "$out/hands-server-$1.txt" | sed 's/.*INFO\]: *//' | cut -c1-200
sed 's/\x1b\[[0-9;]*m//g' "$out/hands-agent-$1.txt" | grep -iE "script" | sed 's/^[^ ]*T\([0-9:.]*\)Z .*script reported/\1/; s/bot_id=[^ ]*//' | cut -c1-240
