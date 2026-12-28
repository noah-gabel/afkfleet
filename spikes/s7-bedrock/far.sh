#!/usr/bin/env bash
# far.sh <label> <step>…: the steps with the server 0, 25, 50, 100 and 150 ms away, each way, first
# directly and then through the chain, over the gate's delay (compose.gate.yaml). It takes the
# running rig over and leaves the gate's variant running. S7_FAR="50 100" takes other distances,
# S7_WAYS=chain one way alone. Give compose files of your own in S7_COMPOSE to add them.
cd "$(dirname "$0")" || exit 1
export S7_OUT=${S7_OUT:-../../target/s7/out}; mkdir -p "$S7_OUT"
label=$1; shift
rig="docker compose -f compose.yaml -f compose.gate.yaml $S7_COMPOSE"
for far in ${S7_FAR:-0 25 50 100 150}; do
  S7_DELAY=$far $rig up -d --wait > /dev/null 2>&1; sleep 3
  for way in ${S7_WAYS:-direct chain}; do
    case $way in direct) port=25582 player=AfkBot1 ;; chain) port=25581 player=.AfkBot1 ;; esac
    file="$S7_OUT/far-$label-$way-$far.txt"
    timeout 550 ./target/debug/s7-bedrock "$label-$way-$far" 127.0.0.1:$port $player "$@" > "$file" 2>&1
    echo "=== $label, $way, $far ms each way"; grep -E "^S7|^    opening" "$file" | grep -E "round trip|fate|back out|handled|groups of|close [0-9]|command right|over$|NO |fill " | cut -d' ' -f3- | cut -c1-240
    sleep 2
  done
done
