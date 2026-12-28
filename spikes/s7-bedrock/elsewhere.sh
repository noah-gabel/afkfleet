#!/usr/bin/env bash
# elsewhere.sh <name of the output>: a second login that the server behind a proxy sees (P18.41). A
# whole fleet-agent runs AfkBot1 through the first Velocity, then somebody else logs in as AfkBot1
# through the second one, stays a minute, and leaves. Who was put off, by which words, and who came back?
# It starts the containers it needs, compose.twoproxies.yaml's, and leaves them up.
cd "$(dirname "$0")" || exit 1
export COMPOSE_PATH_SEPARATOR=, COMPOSE_FILE=compose.yaml,compose.proxy.yaml,compose.twoproxies.yaml
out=${S7_OUT:-../../target/s7/out}/elsewhere-${1:-run}; mkdir -p "$out"
bot=${S7_BOT:-./target/debug/s7-bedrock}
docker compose up -d --wait velocity paper velocity2 > "$out/up.txt" 2>&1 || { echo "the rig didn't start"; exit 1; }
cat > "$out/agent.toml" <<END
name = "s7"
[log]
format = "pretty"
filter = "info,fleet_agent=debug,fleet_runtime=debug"
[runtime]
heartbeat_file = "$(cd "$out" && (pwd -W 2>/dev/null || pwd))/alive"
[[standalone.bots]]
username = "AfkBot1"
server = "127.0.0.1:25580"
mode = "afk"
END
from=$(docker logs afkfleet-s7-paper-1 2>&1 | wc -l)
NO_COLOR=1 S7_LOG=info,fleet_agent=debug,fleet_runtime=debug $bot agent "$out/agent.toml" > "$out/bot.txt" 2>&1 & first=$!
for _ in $(seq 60); do sleep 0.5; docker logs afkfleet-s7-paper-1 2>&1 | tail -n +$((from + 1)) | grep -q 'AfkBot1 joined' && break; done
sleep 5
NO_COLOR=1 timeout 120 $bot elsewhere 127.0.0.1:25583 AfkBot1 afk:60 > "$out/human.txt" 2>&1
echo "the second login ended at $(date -u +%T)" >> "$out/human.txt"
sleep 30
kill $first; wait $first 2> /dev/null
docker logs -t afkfleet-s7-paper-1 2>&1 | tail -n +$((from + 1)) > "$out/server.txt"
echo "=== the server's log"; grep -aE 'AfkBot1.*(joined|left|lost connection|logged in)' "$out/server.txt" | cut -c1-200
echo "=== the bot"; grep -aiE 'online|connecting|kick|pause|conflict|backing|disconnect' "$out/bot.txt" | cut -c1-260
echo "=== the second login"; grep -aE 'joined=|Kicked|class|afk done|ended' "$out/human.txt" | cut -c1-260
