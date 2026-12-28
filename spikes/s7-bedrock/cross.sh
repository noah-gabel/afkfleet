#!/usr/bin/env bash
# cross.sh <velocity|bungee> [near] [far] [slow] [held] [lumps]: a Java bot that a proxy moves to its
# other server and back, while it sends a line, selects a hotbar slot or has a click on its way
# (Plan.md P18.37; src/crossing.rs has the words). It takes the rig down with its volumes, starts the
# proxy, its two servers and the gate afresh, and leaves them running. S7_BOT names another build of
# the bot, S7_TRIES how often each case is tried.
cd "$(dirname "$0")" || exit 1
export S7_LOG=${S7_LOG:-error} S7_OUT=${S7_OUT:-../../target/s7/out}; mkdir -p "$S7_OUT"
bot=${S7_BOT:-./target/debug/s7-bedrock}
proxy=$1; shift
export S7_JAVA=$proxy
case $proxy in velocity) over=compose.proxy.yaml ;; bungee) over=compose.bungee.yaml ;; *) echo "which proxy?"; exit 2 ;; esac
rig="docker compose -f compose.yaml -f $over -f compose.move.yaml"
# Never a proxy that ran on over new servers: BungeeCord looks its servers' addresses up once, as it
# reads its configuration, and two new servers may have each other's.
$rig --profile second down --volumes --remove-orphans > "$S7_OUT/cross-$proxy-down.txt" 2>&1 || { tail -5 "$S7_OUT/cross-$proxy-down.txt"; exit 1; }
$rig up -d --build --wait "$proxy" paper second gate > "$S7_OUT/cross-$proxy-up.txt" 2>&1 || { tail -5 "$S7_OUT/cross-$proxy-up.txt"; exit 1; }
part() {
  local name=$1; shift
  $rig up -d --wait gate > /dev/null 2>&1; sleep 3
  local steps=() step
  for step in "$@"; do steps+=("cross:tries=${S7_TRIES:-10},$step"); done
  local file="$S7_OUT/cross-$proxy-$name.txt"
  S7_WIRE="$S7_OUT/cross-$proxy-$name-wire.txt" timeout 3000 "$bot" "$proxy-$name" 127.0.0.1:25582 AfkBot1 "${steps[@]}" > "$file" 2>&1
  echo "exit $?" >> "$file"
  echo "=== $proxy, $name"; grep -E '^S7|^ +[0-9]+ x |^exit|panicked' "$file" | cut -c1-240
  sleep 3   # Velocity takes one login each three seconds from an address
}
for what in ${@:-near far slow held lumps}; do case $what in
  # A line at every moment of a move: for the first slot, and the next server has the bot on another
  # one, or on the same; and a user's, for none.
  near) part near when={before,config,gap,login,later},kind={fresh,kept},slot=0,saved=4 \
          when={gap,login},kind={kept,late},slot=0,saved=0 when=gap,kind=kept,slot=3,saved=0 \
          when={gap,login},kind=user,slot=0,saved=4 \
          when=storm,slot=0,saved=4 when=storm,slot=3,saved=0 ;;
  # The same with the proxy 100 ms away, each way, and a click that's on its way as the move begins.
  far) S7_DELAY=100 part far when={before,gap,login},kind={fresh,kept},slot=0,saved=4 when=storm,slot=0,saved=4 \
          when=before,on=quick,kind=none,from=350,step=50 ;;
  # The next server has 700 ms or 1.5 s to do in every tick, so its login comes late.
  slow) part slow when={gap,login},kind={fresh,kept},slot=0,saved=4,busy={700,1500} when=storm,slot=0,saved=4,busy=700 ;;
  # The server before stands still: a click or a close waits for its reply as the move begins, and a
  # line behind it; or a selection behind a line.
  held) part held on=click,when=now,kind=none on={click,close},when=now,kind=user \
          on={click,close},when=now,kind=kept,slot=0,saved={4,0} on=stall,when=now,kind=hook,slot=0,saved={4,0} ;;
  # What comes from the server comes in lumps, so that a click's reply and the configuration's start
  # are read in one frame.
  lumps) S7_LUMP=400 part lumps when=before,on=quick,kind=none,from=350,step=25 ;;
esac; done
