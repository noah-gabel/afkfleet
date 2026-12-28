#!/usr/bin/env bash
# How the server puts a bot off, on both ways in, with what fleet-core makes of it: a second login,
# a ban, the whitelist, kicks, a stop and a start. The rig must be up; it restarts the rig's Paper.
# kicks.sh proxy does it behind the proxy (compose.proxy.yaml), which it restarts too, and at the
# end with a second server to fall back on. The proxy takes one login each 3 s from an address.
# kicks.sh proxy direct leaves the Bedrock chain out: `docker compose … up -d --wait velocity paper`.
cd "$(dirname "$0")" || exit 1
out=${S7_OUT:-../../target/s7/out}; mkdir -p "$out"
bot=${S7_BOT:-./target/debug/s7-bedrock}; pause=2; only=$2
chained() { [ "$only" = direct ] || "$@"; }  # a step of the chain's
[ "$1" = proxy ] && pause=4 && export COMPOSE_PATH_SEPARATOR=, COMPOSE_FILE=compose.yaml,compose.proxy.yaml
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
  online "$1" "$2" "$3" "$1-first" 14; sleep $((pause - 2))
  timeout 60 $bot "$1" "$2" "$3" afk:4 > "$out/kick-$1-second.txt" 2>&1
  wait; show "$1-first" "the first of two logins"; show "$1-second" "the second"; sleep $pause
  for how in "ban $3 no bots" "ban $3" "kick $3" "kick $3 You were too slow" "kick $3 You are banned from this server" "ban-ip $3 no bots"; do
    online "$1" "$2" "$3" "$1-case" 8
    rc "$how" > /dev/null; wait; show "$1-case" "\"${how/$3/<bot>}\" while on"
    case $how in
      ban\ *) timeout 60 $bot "$1" "$2" "$3" afk:2 > "$out/kick-$1-case.txt" 2>&1; show "$1-case" "the login after it"; rc "pardon $3" > /dev/null ;;
      ban-ip\ *) timeout 60 $bot "$1" "$2" "$3" afk:2 > "$out/kick-$1-case.txt" 2>&1; show "$1-case" "the login after it"
        for ip in $(rc "banlist ips" | grep -oE '[0-9]+(\.[0-9]+){3}' | sort -u); do rc "pardon-ip $ip" > /dev/null; done ;;
    esac
    sleep $pause
  done
  rc "whitelist on" > /dev/null; timeout 60 $bot "$1" "$2" "$3" afk:2 > "$out/kick-$1-white.txt" 2>&1; rc "whitelist off" > /dev/null
  show "$1-white" "a login, not on the whitelist"; sleep $pause
}
direct="direct 127.0.0.1:25580 AfkBot1"; chain="chain 127.0.0.1:25581 .AfkBot1"
[ "$1" = chain ] || way $direct
chained way $chain
echo "=== the server stops, both on"
online $direct stop-direct 14; chained online $chain stop-chain 14
docker compose stop paper > /dev/null 2>&1; wait
show stop-direct "direct, a stop"; chained show stop-chain "chain, a stop"
timeout 90 $bot $direct afk:2 > "$out/kick-away-direct.txt" 2>&1; show away-direct "direct, the server away"
chained timeout 90 $bot $chain afk:2 > "$out/kick-away-chain.txt" 2>&1; chained show away-chain "chain, the server away"
docker compose up -d --wait paper > /dev/null 2>&1
timeout 90 $bot $direct afk:2 > "$out/kick-back-direct.txt" 2>&1; show back-direct "direct, back again"
chained timeout 90 $bot $chain afk:2 > "$out/kick-back-chain.txt" 2>&1; chained show back-chain "chain, back again"
[ "$1" = proxy ] || exit 0
both() {  # file what: a login each way, now
  timeout 90 $bot $direct afk:2 > "$out/kick-$1-direct.txt" 2>&1; show "$1-direct" "direct, $2"
  chained timeout 90 $bot $chain afk:2 > "$out/kick-$1-chain.txt" 2>&1; chained show "$1-chain" "chain, $2"; sleep $pause
}
echo "=== two logins at once from one address"
timeout 60 $bot direct 127.0.0.1:25580 AfkBot2 afk:4 > "$out/kick-fast-other.txt" 2>&1 & sleep 1.5
timeout 60 $bot $direct afk:2 > "$out/kick-fast.txt" 2>&1; wait; show fast "direct, the second"; sleep $pause
echo "=== the server behind the proxy dies, both on"
online $direct dead-direct 14; chained online $chain dead-chain 14
docker compose kill paper > /dev/null 2>&1; wait; show dead-direct "direct"; chained show dead-chain "chain"
docker compose up -d --wait paper > /dev/null 2>&1; sleep $pause
echo "=== the proxy stops, both on"
online $direct proxystop-direct 14; chained online $chain proxystop-chain 14
docker compose stop velocity > /dev/null 2>&1; wait; show proxystop-direct "direct"; chained show proxystop-chain "chain"
both proxyaway "the proxy away"
docker compose up -d --wait velocity > /dev/null 2>&1; both proxyback "back again"
echo "=== a second server to fall back on"; export S7_CHAT=1
S7_TRY=lobby,second docker compose --profile second up -d --wait $([ "$only" = direct ] && echo velocity paper second) > /dev/null 2>&1; sleep $pause
moved() { grep -E 'Kicked|class|joined=|WorldChanged|\] chat|Disconnected' "$out/kick-$1.txt" | sed "s/^ *\[[^]]*\] */  $2: /" | cut -c1-330; }
for how in "ban % no bots" "kick % You were too slow"; do
  for each in "$direct" "$chain"; do
    set -- $each; [ "$1$only" = chaindirect ] && continue; online $each fall-$1 8; rc "${how/\%/$3}" > /dev/null; wait; moved fall-$1 "$1, \"$how\" while on"; sleep $pause
    case $how in ban*) timeout 60 $bot $each afk:3 > "$out/kick-fall-$1.txt" 2>&1; moved fall-$1 "$1, the login after it"; rc "pardon $3" > /dev/null; sleep $pause ;; esac
  done
done
online $direct fallstop-direct 14; chained online $chain fallstop-chain 14
docker compose stop paper > /dev/null 2>&1; wait; moved fallstop-direct "direct, the first server stops"; chained moved fallstop-chain "chain, the first server stops"
docker compose up -d --wait paper > /dev/null 2>&1
