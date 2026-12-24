#!/usr/bin/env bash
# How the server puts a bot off, on both ways in: a second login, a ban, the whitelist, a stop.
# From the repository, with the rig up. It stops the rig's Paper at its end.
mkdir -p target/s2-tmp
bot=spikes/s2-bedrock/target/debug/s2-bedrock
rc() { MSYS_NO_PATHCONV=1 docker exec afkfleet-s2-paper-1 rcon "$1" 2>/dev/null; }
way() {  # label address player
  echo "=== $1"
  show() { grep -E 'Kick|ConnectionFailed|Disconnected|joined=' "target/s2-tmp/kick-$1.txt" | cut -c1-230 | sed "s/^/  $1: /"; }
  timeout 60 $bot $1 $2 $3 afk:14 > target/s2-tmp/kick-first.txt 2>&1 &
  sleep 5
  timeout 60 $bot $1 $2 $3 afk:4 > target/s2-tmp/kick-second.txt 2>&1
  wait; show first; show second; sleep 2
  timeout 60 $bot $1 $2 $3 afk:9 > target/s2-tmp/kick-ban.txt 2>&1 &
  sleep 5; rc "ban $3 no bots" > /dev/null; wait; show ban
  timeout 60 $bot $1 $2 $3 afk:2 > target/s2-tmp/kick-banned.txt 2>&1; show banned
  rc "pardon $3" > /dev/null
  rc "whitelist on" > /dev/null; timeout 60 $bot $1 $2 $3 afk:2 > target/s2-tmp/kick-whitelist.txt 2>&1; show whitelist; rc "whitelist off" > /dev/null
}
way direct 127.0.0.1:25570 AfkBot1
way chain 127.0.0.1:25571 .AfkBot1
echo "=== the server stops, both on"
timeout 60 $bot direct 127.0.0.1:25570 AfkBot1 afk:14 > target/s2-tmp/kick-stopdirect.txt 2>&1 &
timeout 60 $bot chain 127.0.0.1:25571 .AfkBot1 afk:14 > target/s2-tmp/kick-stopchain.txt 2>&1 &
sleep 6; docker compose -f spikes/s2-bedrock/compose.yaml stop paper 2>&1 | tail -1; wait
for f in stopdirect stopchain; do grep -E 'Kick|ConnectionFailed|Disconnected|joined=' target/s2-tmp/kick-$f.txt | cut -c1-230 | sed "s/^/  $f: /"; done
echo "=== the chain with Paper away"
timeout 90 $bot chain 127.0.0.1:25571 .AfkBot1 afk:2 2>&1 | grep -E 'Kick|ConnectionFailed|Disconnected|joined=' | cut -c1-230
