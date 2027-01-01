#!/usr/bin/env bash
# moves.sh <direct|chain>: a proxy moves a bot there and back while a script of fleet-agent's own engine
# goes on (scripts/moves.rhai): the six ways of it, ten times each. Then what the script read, and what the
# two servers and the proxy saw. Needs compose.proxy.yaml with `--profile second`.
cd "$(dirname "$0")" || exit 1
out=${S7_OUT:-../../target/s7/out}; mkdir -p "$out"
case $1 in direct) port=25580 player=AfkBot1 ;; chain) port=25581 player=.AfkBot1 ;; *) echo "moves.sh <direct|chain>"; exit 2 ;; esac
way=$1; each=$(sed -n 's/.*state.each = \([0-9]*\);.*/\1/p' scripts/moves.rhai)
rc() { MSYS_NO_PATHCONV=1 docker exec "afkfleet-s7-$1-1" rcon "$2" 2> /dev/null; }
rc paper "s7 next second" > /dev/null; rc second "s7 next lobby" > /dev/null
for server in paper second; do rc $server "s7 gives 5" > /dev/null; rc $server "s7 delay 0" > /dev/null; done
message() { printf '{ key = "%s", text = "%s", values = [] }' "$1" "$2"; }
cat > "$out/moves-$way.toml" <<END
name = "s7"
[log]
format = "pretty"
filter = "info,fleet_agent=debug"
[runtime]
heartbeat_file = "$(cd "$out" && (pwd -W 2>/dev/null || pwd))/alive"
[[standalone.bots]]
username = "AfkBot1"
server = "127.0.0.1:$port"
script = { file = "$(pwd -W 2>/dev/null || pwd)/scripts/moves.rhai", messages = [$(message tpa "/tpa 3000"), $(message tpa_now "/tpa 0"), $(message tpa_slow "/tpa 600 1500"), $(message cancels "/menu cancel"), $(message keeps "/menu sell4")] }
END
since=$(MSYS_NO_PATHCONV=1 docker exec afkfleet-s7-paper-1 date +%s)
agent="$out/moves-agent-$way.txt"
NO_COLOR=1 S7_LOG=info,fleet_agent=debug ./target/debug/s7-bedrock agent "$out/moves-$way.toml" > "$agent" 2>&1 & bot=$!
# The first way: the server moves the bot, which has asked for nothing and does nothing.
moved=0
for _ in $(seq 3000); do
  sleep 0.4
  asked=$(grep -c 'Line("move me")' "$agent")
  if [ "$asked" -gt "$moved" ]; then
    moved=$asked
    if rc paper list | grep -qF "$player"; then rc paper "s7 connect $player second 0" > /dev/null; else rc second "s7 connect $player lobby 0" > /dev/null; fi
  fi
  grep -q 'Line("done")' "$agent" && break
  kill -0 $bot 2> /dev/null || break
done
sleep 1; kill $bot 2> /dev/null; wait $bot 2> /dev/null
grep -o 'Line("round [^"]*")' "$agent" | sed 's/^Line("//; s/")$//' > "$out/moves-rounds-$way.txt"
echo "S7 $way the script: $(wc -l < "$out/moves-rounds-$way.txt") rounds of $((6 * each)); what it read after the way's name, and how often:"
sed 's/^round [0-9]* //; s/ | joins \([0-9]*\).*/ | joins \1/' "$out/moves-rounds-$way.txt" | sort | uniq -c
for server in paper second; do
  docker logs --since "$since" "afkfleet-s7-$server-1" 2>&1 | grep -F "player=$player " > "$out/moves-$server-$way.txt"
  awk -v server="$server" '
    function field(name,   at) { at = match($0, name "=[0-9]+"); return at ? substr($0, RSTART + length(name) + 1, RLENGTH - length(name) - 1) + 0 : 0 }
    / s7-join/ { stays++; known = 1; opened = 0; left = 0 }
    / harness-open/ { opened = 1 }
    / harness-(click|drag)/ { clicks++; if (!opened) early++ }
    / harness-drop/ { drops++; if (!opened) early++ }
    / s7-closed/ { left += field("left"); if ($0 ~ /why=DISCONNECT/) inmenu++ }
    / s7-quit/ { if (known) { all = field("own") + left; if (all == 320) whole++; else { short++; print "  NOT 320 but " all ": " $0 } } }
    END { printf "S7 %s: %d stays; %d ended with every item there (%d of them with a menu open), %d did not; %d clicks, %d drops, %d of them before the bot had opened a menu there\n", server, stays, whole, inmenu, short, clicks, drops, early }
  ' "$out/moves-$server-$way.txt"
done
proxy=$(docker logs --since "$since" afkfleet-s7-velocity-1 2>&1)
echo "S7 $way the proxy: $(grep -c "\[connected player\] $player .* has connected" <<< "$proxy") logins, $(grep -c "\[server connection\] $player -> .* has connected" <<< "$proxy") servers joined"
grep -oE 'Kicked[^)]*|Disconnected[^)]*|ConnectionFailed[^)]*' "$agent" | sort | uniq -c
