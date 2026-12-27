#!/usr/bin/env bash
# How the server puts a bot off, on both ways in, with what fleet-core makes of it: a second login,
# a ban, the whitelist, kicks, a stop and a start. The rig must be up; it restarts the rig's Paper.
cd "$(dirname "$0")" || exit 1
out=${S7_OUT:-../../target/s7/out}; mkdir -p "$out"
bot=./target/debug/s7-bedrock
rc() { MSYS_NO_PATHCONV=1 docker exec afkfleet-s7-paper-1 rcon "$1" 2> /dev/null; }
show() {  # file what
  grep -E 'Kicked|ConnectionFailed|Disconnected|class|joined=' "$out/kick-$1.txt" | sed "s/^ *\[[^]]*\] */  $2: /" | cut -c1-260
}
online() {  # label address player file seconds; in the background until it's on
  timeout 90 $bot "$1" "$2" "$3" "afk:$5" > "$out/kick-$4.txt" 2>&1 &
  for _ in $(seq 40); do sleep 0.5; grep -q 'joined=' "$out/kick-$4.txt" && break; done; sleep 1
}
way() {  # label address player
  echo "=== $1"
  online "$1" "$2" "$3" "$1-first" 14
  timeout 60 $bot "$1" "$2" "$3" afk:4 > "$out/kick-$1-second.txt" 2>&1
  wait; show "$1-first" "the first of two logins"; show "$1-second" "the second"; sleep 2
  for how in "ban $3 no bots" "ban $3" "kick $3" "kick $3 You were too slow" "kick $3 You are banned from this server" "ban-ip $3 no bots"; do
    online "$1" "$2" "$3" "$1-case" 8
    rc "$how" > /dev/null; wait; show "$1-case" "\"${how/$3/<bot>}\" while on"
    case $how in
      ban\ *) timeout 60 $bot "$1" "$2" "$3" afk:2 > "$out/kick-$1-case.txt" 2>&1; show "$1-case" "the login after it"; rc "pardon $3" > /dev/null ;;
      ban-ip\ *) timeout 60 $bot "$1" "$2" "$3" afk:2 > "$out/kick-$1-case.txt" 2>&1; show "$1-case" "the login after it"
        for ip in $(rc "banlist ips" | grep -oE '[0-9]+(\.[0-9]+){3}' | sort -u); do rc "pardon-ip $ip" > /dev/null; done ;;
    esac
    sleep 2
  done
  rc "whitelist on" > /dev/null; timeout 60 $bot "$1" "$2" "$3" afk:2 > "$out/kick-$1-white.txt" 2>&1; rc "whitelist off" > /dev/null
  show "$1-white" "a login, not on the whitelist"
}
direct="direct 127.0.0.1:25580 AfkBot1"; chain="chain 127.0.0.1:25581 .AfkBot1"
[ "$1" = chain ] || way $direct
way $chain
echo "=== the server stops, both on"
online $direct stop-direct 14; online $chain stop-chain 14
docker compose stop paper > /dev/null 2>&1; wait
show stop-direct "direct, a stop"; show stop-chain "chain, a stop"
timeout 90 $bot $direct afk:2 > "$out/kick-away-direct.txt" 2>&1; show away-direct "direct, the server away"
timeout 90 $bot $chain afk:2 > "$out/kick-away-chain.txt" 2>&1; show away-chain "chain, the server away"
docker compose up -d --wait paper > /dev/null 2>&1
timeout 90 $bot $direct afk:2 > "$out/kick-back-direct.txt" 2>&1; show back-direct "direct, back again"
timeout 90 $bot $chain afk:2 > "$out/kick-back-chain.txt" 2>&1; show back-chain "chain, back again"
