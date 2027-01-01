#!/usr/bin/env bash
# sell.sh <direct|chain> [sell|fill|quick]: a whole sell macro by fleet-agent's own script engine, three
# rounds. `sell` moves 36 stacks with one batch into the menu that takes them itself, `fill` 27 of
# them with two left-clicks each into the one that keeps them until the button, `quick` the same with
# one batch of a stack a tick. The rig must be up.
cd "$(dirname "$0")" || exit 1
out=${S7_OUT:-../../target/s7/out}; mkdir -p "$out"
case $1 in direct) port=${S7_DIRECT:-25580} player=AfkBot1 ;; chain) port=25581 player=.AfkBot1 ;; *) echo "sell.sh <direct|chain>"; exit 2 ;; esac
what=${2:-sell}; case $what in sell) menu=cancel ;; fill|quick) menu=sell4 ;; esac # scripts/$what.rhai
rc() { MSYS_NO_PATHCONV=1 docker exec afkfleet-s7-paper-1 rcon "$1" 2> /dev/null; }
cat > "$out/$what-$1.toml" <<END
name = "s7"
[log]
format = "pretty"
filter = "info,fleet_agent=debug"
[runtime]
heartbeat_file = "$(cd "$out" && (pwd -W 2>/dev/null || pwd))/alive"
[[standalone.bots]]
username = "AfkBot1"
server = "127.0.0.1:$port"
script = { file = "$(pwd -W 2>/dev/null || pwd)/scripts/$what.rhai", messages = [{ key = "open", text = "/menu $menu", values = [] }] }
END
from=$(docker logs afkfleet-s7-paper-1 2>&1 | wc -l)
NO_COLOR=1 S7_LOG=info,fleet_agent=debug ./target/debug/s7-bedrock agent "$out/$what-$1.toml" > "$out/$what-agent-$1.txt" 2>&1 & bot=$!
# Stock for each round: at the join, and whenever the last one was sold.
rounds=0
for _ in $(seq 200); do
  sleep 0.5
  sold=$(docker logs afkfleet-s7-paper-1 2>&1 | tail -n +$((from + 1)) | grep -c "s7-sold player=$player ")
  if [ "$rounds" -le "$sold" ] && [ "$rounds" -lt 3 ] && rc list | grep -q "$player"; then sleep 1; rc "s7 stock $player COBBLESTONE" > /dev/null; rounds=$((rounds + 1)); fi
  grep -q 'Line("done")' "$out/$what-agent-$1.txt" && break
done
echo "S7 $1 the server has $(rc "s7 count $player COBBLESTONE")"
kill $bot; wait $bot 2> /dev/null
docker logs afkfleet-s7-paper-1 2>&1 | tail -n +$((from + 1)) > "$out/$what-server-$1.txt"
echo "S7 $1 the server: $(grep -c 'harness-click' "$out/$what-server-$1.txt") clicks, $(grep -c 's7-moved.* in to' "$out/$what-server-$1.txt") stacks in, $(grep -c 's7-moved.* out to' "$out/$what-server-$1.txt") back out, sold: $(grep 's7-sold' "$out/$what-server-$1.txt" | grep -oE 'count=[0-9]+' | tr '\n' ' ')"
grep -iE "script=" "$out/$what-agent-$1.txt" | sed 's/^[^ ]*T\([0-9:.]*\)Z .*script=/  \1 /' | cut -c1-200
