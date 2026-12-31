#!/usr/bin/env bash
# Tries the login tool against the rig, without Microsoft and without a real server. Test-only.
#   rig/run.sh up | proxied | second | plugin | secure | down | all | proxy | lobby | neither | https | <case>...
# It starts containers, so it refuses to run unless the orchestrator's lock names this work.
# It deletes no file: each run writes into a new folder under target/s7-login-tests/, and the saved
# login (markers, no account) goes by the tool's own --forget. The rig has a folder of its own for that,
# and it doesn't start at all while there's one of a real login.
cd "$(dirname "$0")/.." || exit 1
root=$(cd ../.. && pwd)
[ -e "$root/target/s7-login/account" ] && { echo "target/s7-login/account exists, and a real login may be in it: delete it first with cargo run --locked -- --forget"; exit 5; }
lock=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")/target/heavy-run.lock
grep -qsE '^s7-(login|claims)' "$lock" || { echo "the container slot isn't ours: $lock names neither s7-login nor s7-claims"; exit 3; }

native() { cygpath -m "$1" 2> /dev/null || echo "$1"; }
memory() {  # at least 10 GB free, before anything big
  command -v pwsh > /dev/null || return 0
  for _ in $(seq 30); do
    free=$(pwsh -NoProfile -c "[math]::Floor((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory/1MB)")
    [ "$free" -ge 10 ] && return 0
    echo "only $free GB of memory free: waiting a minute"; sleep 60
  done
  echo "still too little memory"; exit 4
}

out=$root/target/s7-login-rig
results=$root/target/s7-login-tests/$(date +%Y%m%d-%H%M%S)
tool=$PWD/target/debug/s7-login; [ -e "$tool.exe" ] && tool=$tool.exe
server=play.s7-rig-server.test
player=.Marked_Player7
export S7_LOGIN_RIG; S7_LOGIN_RIG=$(native "$PWD/rig/tool.yaml")
project=afkfleet-s7-login-rig
translator=afkfleet-s7-login-translator
plain=(-p "$project" -f ../s7-bedrock/compose.yaml -f rig/server.yaml)
proxied=(-p "$project" -f ../s7-bedrock/compose.yaml -f ../s7-bedrock/compose.proxy.yaml -f rig/server.yaml -f rig/proxied.yaml)
within=("${plain[@]}" -f ../s7-bedrock/compose.plugin.yaml -f rig/plugin.yaml)
secure=("${plain[@]}" -f rig/secure.yaml)
crashes=$(cygpath "$TEMP" 2> /dev/null)/wsl-crashes
failed=0

rc() { MSYS_NO_PATHCONV=1 docker exec "$project-paper-1" rcon "$1" 2> /dev/null; }
mode() { MSYS_NO_PATHCONV=1 docker exec "$project-discovery-1" sh -c "echo $1 > /tmp/mode"; }
asked() { docker logs "$project-discovery-1" 2>&1 | grep -c "$1"; }
ok() { echo "  ok    $1"; }
bad() { echo "  FAIL  $1"; failed=1; }
check() { if [ "$2" = "$3" ]; then ok "$1"; else bad "$1 ($2, not $3)"; fi; }
has() { if grep -qE -- "$2" "$1"; then ok "$3"; else bad "$3"; fi; }
hasnt() { if grep -qE -- "$2" "$1"; then bad "$3"; else ok "$3"; fi; }
gone() { if [ -e "$out/account" ]; then bad "the login's folder is gone"; else ok "the login's folder is gone"; fi; }
ended() { check "the translator is gone" "$(docker ps -aq --filter "name=$translator")" ""; }
raw() { ls "$here"/raw-*.log; }
now() { ls -t "$out"/raw-*.log | head -1; }  # the raw log of the tool that runs
until_in() { for _ in $(seq 160); do grep -qs "$2" "$1" && break; sleep 0.25; done; }
dumps() { ls -l --time-style=full-iso "$crashes" 2> /dev/null | awk 'NR > 1 { print $5, $6, $7, $9 }'; }  # size, time and name
hold() { rc "clear $player" > /dev/null; for slot in $(seq 0 $(($2 - 1))); do rc "item replace entity $player hotbar.$slot with minecraft:$1 64" > /dev/null; done; }

begin() { name=$1; here=$results/$name; echo "== $name"; mkdir -p "$here" "$out"; before=$(ls "$out"); }
start() {  # case, then the tool's arguments: the tool runs in the background, into the case's folder
  begin "$1"; shift
  (echo yes | MSYS_NO_PATHCONV=1 "$tool" "$@" > "$here/screen.txt" 2> "$here/errors.txt"; echo "exit $?" >> "$here/screen.txt") &
}
inside() { for _ in $(seq 240); do grep -qs "The bot is in the world\|^exit" "$here/screen.txt" && break; sleep 0.5; done; sleep 1; }
take() {  # what the tool wrote in this case, beside its screen
  local file
  for file in $(ls "$out"); do
    [ -f "$out/$file" ] && ! grep -qxF "$file" <<< "$before" && cp "$out/$file" "$here/"
  done
  sed -n '/^# S7/,/^The summary/p' "$here/screen.txt" | sed 's/^/  | /'
}
finish() { wait; take; }
visit() { start "$@"; finish; }
# The saved login, taken as soon as it's whole, to look for what it holds. It stays out of the case's folder.
save() {
  for _ in $(seq 240); do [ "$(stat -c %s "$out/account/saves.json" 2> /dev/null || echo 0)" -gt 3000 ] && break; sleep 0.25; done
  cp "$out/account/saves.json" "$results/$name.saves.json"
}
secrets() {  # in the case's folder, and in every file the tool ever left beside the account's folder
  if node rig/secrets.mjs check "$(native "$results/$1.saves.json")" "$(native "$here")" $(ls -d "$out"/*.log "$out"/*.md | while read -r file; do native "$file"; done); then ok "nothing of the account in what the tool wrote"
  else bad "nothing of the account in what the tool wrote"; fi
}

# ViaProxy's whole login against the stand-in, a stay, and the login deleted at the end.
login() {
  mode ok; start login --server "$server" --stay 30; save; inside; finish; secrets login; gone; ended
  has "$here/screen.txt" 'www.microsoft.com/link\?otc=RIGCODE7' "Microsoft's page and the code are shown"
  hasnt "$(raw)" RIGCODE7 "the code is in no file"
  has "$here/screen.txt" 'question\?:\*\* \*\*yes\*\*, 4 of 4' "the question was answered, four times"
  has "$here/screen.txt" 'Bedrock [0-9.]+, protocol [0-9]+, over plain HTTP' "the version was read"
  has "$here/screen.txt" '^exit 0' "it ended well"
}
# Kept on purpose, used once more without Microsoft, and forgotten.
kept() {
  local codes
  mode ok; start kept-first --server "$server" --stay 30 --keep; save; finish; secrets kept-first; ended
  codes=$(asked oauth20_connect)
  visit kept-second --server "$server" --stay 30; secrets kept-first; gone
  has "$here/screen.txt" 'the one kept from the run before' "the kept login was used"
  check "Microsoft wasn't asked for a code again" "$(asked oauth20_connect)" "$codes"
  visit kept-third --server "$server" --stay 30 --keep
  if [ -e "$out/account/saves.json" ]; then ok "it's kept again"; else bad "it's kept again"; fi
  "$tool" --forget; gone
}
# A saved account made by the test itself, with a marker in every field that is secret, and a kick
# whose words hold the account's name, the server's, an address and an ID.
planted() {
  "$tool" --forget; mkdir -p "$out/account" "$results"
  node rig/secrets.mjs plant "$(native "$out/account")" || bad "planting"
  cp "$out/account/saves.json" "$results/planted.saves.json"
  start planted --server "$server" --stay 30; inside
  rc "kick $player Bye Marked Player7 (Marked_Player7) at $server from 192.0.2.10, see https://example.com/x?id=2535477777777777" > /dev/null
  finish; secrets planted; gone; ended
  has "$here/screen.txt" 'connection began: "Bye <account> ' "the kick came, its words cleaned"
}
# What Microsoft or Xbox answers to a login that fails, with a marker in it.
refused() {
  local how
  for how in body xbox; do
    mode "$how"; visit "refused-$how" --server "$server" --stay 30; gone; ended
    hasnt "$here/screen.txt" S7MARK "nothing of the answer on the screen"; hasnt "$(raw)" S7MARK "nor in the raw log"
    has "$here/screen.txt" 'It ended early' "it says that it ended early"
    [ "$how" = xbox ] && has "$here/screen.txt" XO_E_ACCOUNT_CREATION_REQUIRED "a known reason is named"
  done
  # The control: ViaProxy itself does write that answer, so it's the filter that holds it back.
  mode body; begin control; mkdir -p "$out/account"
  (echo 'account add bedrock'; sleep 25) | S7_WORD=0 S7_ACCOUNT=$(native "$out/account") S7_HOST=$server S7_PORT=19132 \
    docker compose -f compose.yaml -f rig/tool.yaml run --rm -T --name "$translator" translator 2>&1 | grep -c S7MARK > "$here/lines.txt"
  if [ "$(cat "$here/lines.txt")" -gt 0 ]; then ok "without the filter the marker is in $(cat "$here/lines.txt") lines"; else bad "without the filter the marker shows"; fi
  "$tool" --forget; mode ok
}
# A server whose view distance doesn't follow the client.
unanswered() {
  mode ok
  rc "s7 distance 8 8" > /dev/null; start unanswered --server "$server" --stay 40 --menu "/menu sell4"; inside; hold cobblestone 2; finish; gone
  has "$here/screen.txt" 'question\?:\*\* \*\*no\*\*' "the question wasn't answered"
  has "$here/screen.txt" 'reserve.*works' "the way in reserve works"
  has "$here/screen.txt" "It wasn't begun: the server didn't answer" "there was no menu trial"
  hasnt "$(raw)" "the menu's command goes out" "and its command didn't go out"
  rc "s7 distance 10" > /dev/null
}
# A server that shows too little to ask with.
short() {
  mode ok; rc "s7 distance 2" > /dev/null; visit short --server "$server" --stay 40; gone; rc "s7 distance 10" > /dev/null
  has "$here/screen.txt" 'question\?:\*\* \*\*not asked\*\*: the server shows the bot only 2 chunks' "it says why it couldn't ask"
}
# Into another world of the same server, which answers there or doesn't: the first world's answers aren't its.
moved() {
  local how; mode ok
  # A closed room to arrive in: each fresh rig has another Nether, and a bot that dies there stays dead.
  rc "execute in minecraft:the_nether run forceload add 0 0" > /dev/null; sleep 5
  has <(rc "execute in minecraft:the_nether run fill 4 99 4 12 104 12 minecraft:obsidian hollow") 'filled [0-9]+ block' "there's a room for the bot in the Nether"
  for how in answers silent; do
    start "moved-$how" --server "$server" --stay 70; inside; until_in "$(now)" 'Answered.*' ; sleep 20
    [ "$how" = silent ] && rc "s7 distance 8 8" > /dev/null
    # There in the first round, back in the second. Nothing can hurt it on the way.
    rc "gamemode creative $player" > /dev/null
    if [ "$how" = answers ]; then rc "execute in minecraft:the_nether run tp $player 8 100 8" > /dev/null; else rc "execute in minecraft:overworld run tp $player 0 0 0" > /dev/null; fi
    sleep 12; rc "gamemode survival $player" > /dev/null; finish; gone
    hasnt "$here/screen.txt" 'the bot died' "the bot lives"
    has "$here/screen.txt" 'World 1 of 2, which the bot was moved out of: 4 of 4' "the first world is counted by itself"
    if [ "$how" = answers ]; then has "$here/screen.txt" 'question\?:\*\* \*\*yes\*\*, 4 of 4 questions in the last of the 2 worlds' "yes for the second one, after four questions there"
    else has "$here/screen.txt" 'question\?:\*\* \*\*the worlds differ\*\*.*The last of the 2 it was in didn.t answer \(asked twice' "no yes, though the first world answered"; fi
    rc "s7 distance 10" > /dev/null
  done
}
# With Geyser inside the server (`rig/run.sh plugin` first): it answers, and then it refuses /geyser too.
neither() {
  mode ok; visit inside --server "$server" --stay 30; gone
  has "$here/screen.txt" 'question\?:\*\* \*\*yes\*\*, 4 of 4' "the question was answered, four times"
  rc "s7 distance 8 8" > /dev/null; rc "s7 refuse on" > /dev/null; visit neither --server "$server" --stay 40; gone
  has "$here/screen.txt" 'question\?:\*\* \*\*no\*\*' "the question wasn't answered"
  has "$here/screen.txt" 'reserve.*nothing had come' "neither way works, and it says so"
  rc "s7 refuse off" > /dev/null; rc "s7 distance 10" > /dev/null
}
# Stacks into a menu and back: one that lets clicks through, and one that cancels them and moves the
# stack itself. The bot's items are counted on the server.
menu() {
  local kind slot sold; mode ok; sold=$(docker logs "$project-paper-1" 2>&1 | grep -c s7-sold)
  for kind in sell4 cancel; do
    start "menu-$kind" --server "$server" --stay 60 --menu "/menu $kind" --stacks 2; inside
    rc "clear $player" > /dev/null
    for slot in 0 1; do rc "item replace entity $player hotbar.$slot with minecraft:cobblestone 64" > /dev/null; done
    rc "item replace entity $player hotbar.5 with minecraft:diamond 3" > /dev/null
    for _ in $(seq 100); do grep -qs "the menu closed" "$(ls -t "$out"/raw-*.log | head -1)" && break; sleep 0.5; done; sleep 2
    rc "s7 count $player COBBLESTONE" > "$here/server.txt"; rc "s7 count $player DIAMOND" >> "$here/server.txt"; sed 's/^/  the server: /' "$here/server.txt"
    finish; gone
    has "$here/server.txt" 'own=128 menu=0 cursor=0 ground=0' "the server has every stack with the bot"
    has "$here/server.txt" 'own=3 menu=0 cursor=0 ground=0' "the other item wasn't touched"
    has "$here/screen.txt" 'After the close every stack was back' "the summary says so"
  done
  check "nothing was sold" "$(docker logs "$project-paper-1" 2>&1 | grep -c s7-sold)" "$sold"
  start menu-wrong --server "$server" --stay 40 --menu "/menu sell4" --stacks 3; inside
  rc "clear $player" > /dev/null; rc "item replace entity $player hotbar.0 with minecraft:cobblestone 64" > /dev/null; finish; gone
  has "$here/screen.txt" "It wasn't begun: the bot must hold" "another number of stacks: the trial doesn't begin"
  hasnt "$(raw)" "the menu's command goes out" "and no menu was opened"
}
# Where the menu trial must not click, or not begin. The server's own word on the items and the screen.
menus() {
  local menu; mode ok
  # A menu that shows the very item the bot holds.
  start menus-own --server "$server" --stay 40 --menu "/menu rows3"; inside; hold paper 2; finish; gone
  has "$here/screen.txt" "It stopped before its end: the menu has an item like the bot's" "a menu with the bot's own item: it stops"
  hasnt "$(raw)" 'plugin: Request' "and nothing was clicked"
  # A menu that the server opened by itself.
  start menus-open --server "$server" --stay 40 --menu "/menu sell4"; inside; hold cobblestone 2; rc "harness open $player sell" > /dev/null; finish; gone
  has "$here/screen.txt" "It wasn't begun: a menu was already open" "a menu nobody asked for: it doesn't begin"
  hasnt "$(raw)" "the menu's command goes out" "and the command didn't go out"
  # Another menu in its place, after the first step.
  start menus-other --server "$server" --stay 45 --menu "/menu sell4"; inside; hold cobblestone 2
  until_in "$(now)" 'where they are then'; rc "harness open $player sell" > /dev/null; sleep 9
  rc "harness state $player" > "$here/server.txt"; sed 's/^/  the server: /' "$here/server.txt"; finish; gone
  has "$here/screen.txt" 'It stopped before its end: the menu closed or another one took its place' "another menu in its place: it stops"
  check "no click after the second menu opened" "$(sed '1,/a menu opened/d' "$(raw)" | sed '1,/a menu opened/d' | grep -c 'plugin: Request')" 0
  has "$here/server.txt" 'screen=none cursor=none' "and the other menu is closed"
  # One that the server opens anew at each click. Geyser uses the open one again when the title and the size
  # are the same, so a Bedrock client can't tell: nothing may be lost by that.
  start menus-again --server "$server" --stay 50 --menu "/menu again"; inside; hold cobblestone 2
  until_in "$(now)" 'the menu.s command goes out'; sleep 14
  rc "harness state $player" > "$here/server.txt"; rc "s7 count $player COBBLESTONE" >> "$here/server.txt"; sed 's/^/  the server: /' "$here/server.txt"; finish; gone
  has "$here/server.txt" 'screen=none cursor=none' "a menu that comes again and again is closed at the end"
  has "$here/server.txt" 'own=128 menu=0 cursor=0 ground=0' "the server has every stack with the bot"
}
# Clicks that reach the translator together, because it stood still for a moment. The plugin's `group` makes
# one request of two stacks of them, which is the control. The tool's own `single` never does.
groups() {
  local how; mode ok
  for how in group single; do
    export S7_SHIFT=$how; start "groups-$how" --server "$server" --stay 60 --menu "/menu cancel" --stacks 3; inside; hold cobblestone 3
    until_in "$(now)" 'a menu opened'; docker pause "$translator" > /dev/null; sleep 3; docker unpause "$translator" > /dev/null
    until_in "$(now)" 'the menu closed'; sleep 2; rc "s7 count $player COBBLESTONE" > "$here/server.txt"; sed 's/^/  the server: /' "$here/server.txt"; finish; gone; unset S7_SHIFT
    if [ "$how" = group ]; then has "$(raw)" 'plugin: Group \[2\]' "the control: two stacks in one request"
    else hasnt "$(raw)" 'plugin: Group' "no group of any size"; has "$(raw)" 'plugin: PutBack' "in a menu that cancels its clicks"; fi
    has "$here/server.txt" 'own=192 menu=0 cursor=0 ground=0' "the server has every stack with the bot"
  done
}
# The translator's Java dies at once with a login in its memory: no dump of it appears in Windows' folder.
crash() {
  local old; mode ok; old=$(dumps)
  start crash --server "$server" --stay 60; save; inside
  MSYS_NO_PATHCONV=1 docker exec "$translator" sh -c 'for at in /proc/[0-9]*; do read -r name < "$at/comm"; [ "$name" = java ] || continue; grep "Max core" "$at/limits"; echo "filter $(cat "$at/coredump_filter")"; kill -ABRT "${at#/proc/}"; done' > "$here/limits.txt"
  sed 's/^/  | /' "$here/limits.txt"; finish; secrets crash; gone; ended; sleep 5
  has "$here/limits.txt" 'Max core file size +1 +1 ' "no core dump may be made"
  has "$here/screen.txt" 'It ended early' "it says that it ended early"
  check "no new dump in $(native "$crashes")" "$(dumps)" "$old"
  # Nobody said goodbye to the server, so it holds the player for a while.
  for _ in $(seq 60); do rc list | grep -q "$player" || break; sleep 1; done
}
# The controls for that, by themselves, without any login: which of the locks holds. Each may leave a dump
# in the user's folder, so it names them and the one who runs it removes those.
dump() {
  local how old; mkdir -p "$results"
  for how in "" "--ulimit core=0" "--ulimit core=1" java; do
    old=$(dumps)
    if [ "$how" = java ]; then MSYS_NO_PATHCONV=1 docker run --rm --network none --entrypoint sh "$translator:local" -c 'echo "class W { public static void main(String[] a) throws Exception { Thread.sleep(60000); } }" > /tmp/W.java; java -XX:-CreateCoredumpOnCrash -XX:+UseSerialGC -Xmx32M /tmp/W.java & sleep 5; kill -ABRT $!; wait $!; echo "exit $?"'
    else MSYS_NO_PATHCONV=1 docker run --rm --network none $how --entrypoint sh "$translator:local" -c 'sleep 60 & sleep 1; kill -ABRT $!; wait $!; echo "exit $?"'; fi
    sleep 6; echo "== ${how:-no limit}: new dumps:"; diff <(echo "$old") <(dumps) | sed -n 's/^> /  /p'
  done | tee "$results/dump.txt"
}
kick() {
  mode ok
  start kick --server "$server" --stay 60; inside; rc "kick $player" > /dev/null; finish; gone
  has "$here/screen.txt" 'connection began: "Kicked by an operator' "the kick's words are there"
  rc "ban $player" > /dev/null; visit kick-banned --server "$server" --stay 60; rc "pardon $player" > /dev/null; gone
  has "$here/screen.txt" 'You are banned from this server' "so are a ban's, at the login"
}
# Ctrl-C, and the tool killed: then the translator ends by itself, and deletes the login.
stopped() {
  local how; mode ok
  for how in ctrl-c kill; do
    begin "stopped-$how"
    S7_ARGUMENTS="--server $server --stay 60" pwsh -NoProfile -c "Start-Process pwsh -WindowStyle Hidden -Wait -ArgumentList '-NoProfile','-File','$(native "$PWD/rig/stop.ps1")','$how','$(native "$tool")','$(native "$here/screen.txt")'"
    take; for _ in $(seq 40); do [ -z "$(docker ps -aq --filter "name=$translator")" ] && break; sleep 0.5; done; ended
    has "$here/screen.txt" "^>>> $how" "it was stopped with the bot in the world"
    if [ "$how" = ctrl-c ]; then has "$here/screen.txt" 'It ended early: you stopped it' "it says that it was stopped"; gone
    elif [ -e "$out/account/saves.json" ]; then bad "the killed tool's login is gone"; else ok "the killed tool's login is gone"; fi
  done
  "$tool" --forget; gone
}
# A name below one of ViaBedrock's own list, read out of ViaProxy itself. It's never looked up.
listed() {
  echo "x.$(docker run --rm --network none --entrypoint sh "$translator:local" -c 'mkdir /tmp/v && cd /tmp/v && jar xf /ViaProxy.jar net/raphimc/viabedrock/api/util/ServerBlacklist.class && javap -c -p net/raphimc/viabedrock/api/util/ServerBlacklist.class' \
    | grep -oE 'String [a-z0-9.-]+\.[a-z]+$' | head -1 | cut -d' ' -f2)"
}
# Servers that can't be reached this way: no login is asked for.
nobody() {
  local codes; codes=$(asked oauth20_connect)
  visit nobody-name --server nobody.s7-rig-server.test; has "$here/screen.txt" "$(reason name)" "an unknown name"; gone
  visit nobody-port --server "$server:19199"; has "$here/screen.txt" "$(reason refused)" "a closed port"; gone
  visit nobody-listed --server "$(MSYS_NO_PATHCONV=1 listed)"; has "$here/screen.txt" "$(reason listed)" "a server on ViaBedrock's list"; gone
  # Something else than a Bedrock server over HTTPS, and the same under a name its certificate hasn't.
  visit nobody-other --server multiplayer.minecraft.net:443; has "$here/screen.txt" "$(reason notfound)" "HTTPS works, and no server is behind it"; gone
  visit nobody-certificate --server wrong.s7-rig-server.test:443; has "$here/screen.txt" "$(reason certificate)" "a wrong certificate is refused"; gone
  check "and no request got through under that name" "$(docker logs "$project-discovery-1" 2>&1 | grep -c wrong.s7-rig)" 0
  check "no login was asked for" "$(asked oauth20_connect)" "$codes"
}
# A server that answers the first look with nothing in it, as Mojang's own does. The join behind it fails here.
unnamed() {
  mode ok; visit unnamed --server empty.s7-rig-server.test:443; gone; ended
  has "$here/screen.txt" 'it answers and names no version, over HTTPS' "it's taken for a server"
  has "$here/screen.txt" 'the translator couldn.t connect to the server' "and the join ends as one that failed"
  check "the first look and the join's own ask with the version and the protocol" \
    "$(docker logs "$project-discovery-1" 2>&1 | grep -cE '^GET empty\.s7-rig-server\.test(:443)?/v1/join\?version=[0-9.]+&protocol=[0-9]+&id=N 200$')" 2
}
# A visit whose login doesn't name the device ours. That nothing else is another shows in the listener's rig (claims/, `label`).
label() {
  mode ok; visit label --server "$server" --stay 30 --no-device-label; gone; ended
  has "$here/screen.txt" 'The login does NOT name its device' "it says so at its start"
  has "$here/screen.txt" 'question\?:\*\* \*\*yes\*\*, 4 of 4' "and the visit goes as any other"
}
# What the translator warned of in the last visit: each kind with its count before the world and in each five
# minutes in it. Every name is the tool's own (src/kinds.rs).
rates() {
  awk '/The bot is in the world, for/ { joined = $1 }
    $3 == "held" { kind = $0; sub(/^.*held back: /, "", kind); at = joined ? 1 + int(($1 - joined) / 300) : 0; count[kind, at]++; kinds[kind]; if (at > last) last = at }
    END { for (kind in kinds) { line = ""; sum = 0; for (at = 0; at <= last; at++) { n = count[kind, at] + 0; sum += n; line = line sprintf("%6d", n) } printf "%6d =%s  %s\n", sum, line, kind } }' "$(raw)" | sort -rn > "$here/rates.txt"
  sed 's/^/  | /' "$here/rates.txt"
}
# The translator's memory in KB, numbers alone: the container's, its processes' own, what lies in its folders in
# memory (its log among it), and Java's heap after a collection.
grows() {
  MSYS_NO_PATHCONV=1 docker exec "$translator" sh -c '
    for at in /proc/[0-9]*; do read -r name < "$at/comm" 2> /dev/null && [ "$name" = java ] && java=${at#/proc/}; done
    jcmd "$java" GC.run > /dev/null 2>&1; heap=0
    for used in $(jcmd "$java" GC.heap_info 2> /dev/null | sed -n "s/.*total.*used \([0-9]*\)K.*/\1/p"); do heap=$((heap + used)); done
    stat() { sed -n "s/^$1 //p" /sys/fs/cgroup/memory.stat; }
    echo "container $(($(cat /sys/fs/cgroup/memory.current) / 1024)) processes $(($(stat anon) / 1024)) files $(($(stat shmem) / 1024)) log $(du -sk /viaproxy/logs | cut -f1) heap $heap"'
}
# A visit as long as a user's, by itself and with a menu, to see which kinds of warnings come.
kinds() {
  mode ok; visit kinds-stay --server "$server" --stay 120; gone; ended; rates
  start kinds-menu --server "$server" --stay 120 --menu "/menu sell4" --stacks 2; inside; hold cobblestone 2; finish; gone; ended; rates
  hasnt "$here/screen.txt" 'of another kind' "every one has a name"
}
# The same with some of what a lived-in server has round the bot, which the rig's own world hasn't: animals,
# blocks that hold data, sounds and particles of the server's own, texts, and teams that come and go.
near() { rc "execute at $player run $1" > /dev/null; }
teams() { rc "team add rig$1" > /dev/null; rc "team remove rig$1" > /dev/null; }
sounds() { near "playsound rig:own.sound master @a ~ ~ ~"; near "playsound minecraft:block.bell.use master @a ~ ~ ~"; }
# Three visits, and the bot has to stay for all of each.
lively() { local visit; for visit in 1 2 3; do lively_visit "lively-$visit"; done; }
lively_visit() {
  local kind at=0; mode ok; start "$1" --server "$server" --stay 120; inside
  for kind in chest white_banner oak_sign player_head beacon spawner trial_spawner vault conduit end_gateway decorated_pot lectern campfire shelf copper_golem_statue; do
    at=$((at + 1)); near "setblock ~$((at % 5 - 2)) ~3 ~$((at / 5 + 2)) minecraft:$kind"
  done
  sleep 10
  for kind in flame dust_plume trial_omen ominous_spawning gust shriek electric_spark glow scrape wax_on; do near "particle minecraft:$kind ~ ~2 ~ 1 1 1 0 5"; done
  for kind in 1 2 3 4 5; do sounds; teams "$kind"; done
  near 'summon minecraft:armor_stand ~2 ~ ~ {CustomName:"rig",CustomNameVisible:1b,Invisible:1b}'; near 'summon minecraft:text_display ~2 ~2 ~ {text:"rig"}'
  rc 'title @a title "rig"' > /dev/null; rc 'title @a actionbar "rig"' > /dev/null; rc 'bossbar add rig:bar "rig"' > /dev/null; rc 'bossbar set rig:bar players @a' > /dev/null
  rc 'scoreboard objectives add rig dummy' > /dev/null; rc 'scoreboard objectives setdisplay sidebar rig' > /dev/null; rc 'scoreboard objectives setdisplay below_name rig' > /dev/null
  sleep 10
  for kind in wolf frog axolotl mooshroom sheep cow pig chicken cat bee panda goat fox parrot allay armadillo villager iron_golem copper_golem happy_ghast item_frame; do near "summon minecraft:$kind ~${RANDOM:0:1} ~1 ~${RANDOM:0:1}"; done
  shears_up; for _ in 1 2 3 4 5; do sleep 3; shear >> "$here/shorn.txt"; done
  finish; at_mark 'setblock ~ ~ ~ minecraft:air' > /dev/null; rc 'kill @e[type=!player]' > /dev/null; rc 'bossbar remove rig:bar' > /dev/null; rc 'scoreboard objectives remove rig' > /dev/null; gone; ended; rates
  has "$here/shorn.txt" '1b' "a dispenser shears the sheep, as a farm does"
  has "$here/screen.txt" 'for 120 of 120 s' "the bot stayed for all of it"; hasnt "$here/screen.txt" 'It ended early' "and it ended as it should"
}
# A sheep near the bot's first place, a dispenser with shears, and its wool back at once. (The animals push
# the bot about, so the place has a mark of its own; and the wolf is after the sheep.)
at_mark() { rc "execute at @e[type=minecraft:marker,tag=rig,limit=1] run $1"; }
shears_up() {
  near 'summon minecraft:marker ~4 ~ ~ {Tags:["rig"]}'; at_mark 'summon minecraft:sheep ~1 ~ ~ {NoAI:1b,Invulnerable:1b,Tags:["rig"]}' > /dev/null
  at_mark 'setblock ~ ~ ~ minecraft:dispenser[facing=east]{Items:[{Slot:0b,id:"minecraft:shears",count:1,components:{"minecraft:unbreakable":{}}}]}' > /dev/null
}
shear() {
  rc 'data modify entity @e[type=minecraft:sheep,tag=rig,limit=1] Sheared set value 0b' > /dev/null
  at_mark 'setblock ~ ~1 ~ minecraft:redstone_block' > /dev/null; sleep 0.5; at_mark 'setblock ~ ~1 ~ minecraft:air' > /dev/null
  rc 'data get entity @e[type=minecraft:sheep,tag=rig,limit=1] Sheared'
}
# Half an hour, for what a stay of many hours would pile up. Longer than a real visit may last (src/args.rs).
# `busy` has a team come and go, a sound of the server's own and a floating text that changes, again and again, so
# that warnings come about as often as at a real server (258 and 504 in two minutes).
long() { half_an_hour long; }
busy() { half_an_hour busy; }
half_an_hour() {
  local round=0 last; mode ok; start "$1" --server "$server" --stay 1800; inside; sleep 30; grows | tee "$here/memory.txt" | sed 's/^/  | /'
  [ "$1" = busy ] && near 'summon minecraft:text_display ~2 ~2 ~ {text:"rig"}'
  last=$SECONDS
  while ! grep -qs '^exit' "$here/screen.txt" && [ $((SECONDS - last)) -lt 1720 ]; do
    if [ "$1" = busy ]; then
      round=$((round + 1)); teams $((round % 9)); near "playsound rig:own.sound master @a ~ ~ ~"
      rc "data modify entity @e[type=minecraft:text_display,limit=1] text set value \"rig $round\"" > /dev/null
    else sleep 10; fi
    if [ $((SECONDS - last)) -ge $(($(wc -l < "$here/memory.txt") * 285)) ]; then grows | tee -a "$here/memory.txt" | sed 's/^/  | /'; fi
  done
  finish; rc 'kill @e[type=!player]' > /dev/null; gone; ended; rates
  has "$here/screen.txt" 'for 1800 of 1800 s' "it was in the world for all of it"
}
# With Geyser serving HTTPS (`rig/run.sh secure` first).
https() {
  mode ok; visit https --server "$server" --stay 30; gone; ended
  has "$here/screen.txt" 'Bedrock [0-9.]+, protocol [0-9]+, over HTTPS' "the first look goes over HTTPS"
  has "$here/screen.txt" 'question\?:\*\* \*\*yes\*\*, 4 of 4' "and so does a whole visit"
}
# The beginning of the words the tool has for one reason, out of its own source.
reason() { sed -n "s/^ *\"$1\" => \"\(.\{25\}\).*/\1/p" src/visit.rs; }
# The code is there and nobody enters it: ViaProxy gives up after five minutes.
nocode() {
  mode wait; visit nocode --server "$server" --stay 30; mode ok; gone; ended
  has "$here/screen.txt" 'nobody entered the code within five minutes' "it says that nobody entered the code"
}
# With a Velocity in front (`rig/run.sh proxied` first).
proxy() {
  mode ok
  visit proxy --server "$server" --stay 30; has "$here/screen.txt" 'proxy in front\?:\*\* likely, a guess' "the proxy is guessed"; gone
  start proxy-kick --server "$server" --stay 60; inside; rc "kick $player You were too slow" > /dev/null; finish; gone
  has "$here/screen.txt" 'You were kicked from' "a proxy's words for a kick"
}
# From a lobby to another server behind the Velocity (`rig/run.sh second` first), which answers or doesn't.
lobby() {
  local how; mode ok
  for how in answers silent; do
    [ "$how" = silent ] && MSYS_NO_PATHCONV=1 docker exec "$project-second-1" rcon "s7 distance 8 8" > /dev/null
    start "lobby-$how" --server "$server" --stay 70; inside; until_in "$(now)" 'Answered.*'; sleep 20; rc "kick $player To the game" > /dev/null; finish; gone
    has "$here/screen.txt" 'World 1 of 2, which the bot was moved out of: 4 of 4' "the lobby is counted by itself"
    if [ "$how" = answers ]; then has "$here/screen.txt" 'question\?:\*\* \*\*yes\*\*, 4 of 4 questions in the last of the 2 worlds' "yes for the server behind it"
    else has "$here/screen.txt" 'question\?:\*\* \*\*the worlds differ\*\*.*The last of the 2 it was in didn.t answer \(asked twice' "no yes, though the lobby answered"; fi
  done
  MSYS_NO_PATHCONV=1 docker exec "$project-second-1" rcon "s7 distance 10" > /dev/null
}

for what in "$@"; do
  case $what in
    up) memory; CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 cargo build --locked && docker compose "${plain[@]}" up -d --build --wait paper discovery geyser || exit 1 ;;
    proxied) memory; export S7_JAVA=velocity S7_KIND=-proxied; docker compose "${proxied[@]}" up -d --build --wait paper discovery velocity geyser || exit 1 ;;
    second) memory; export S7_JAVA=velocity S7_KIND=-proxied S7_TRY=lobby,second; docker compose "${proxied[@]}" up -d --build --wait paper second discovery velocity geyser || exit 1 ;;
    secure) memory; docker compose "${secure[@]}" up -d --build --wait paper discovery geyser || exit 1 ;;
    plugin) memory; docker compose "${within[@]}" up -d --build --wait --remove-orphans paper discovery || exit 1 ;;
    # This project's own containers, network and volumes, and nobody else's.
    down) for set in plain proxied; do declare -n files=$set; docker compose "${files[@]}" --profile second down --volumes --remove-orphans; done ;;
    all) login; label; kept; planted; refused; unanswered; short; moved; menu; menus; groups; kick; stopped; crash; nobody; unnamed; nocode ;;
    login | label | kept | planted | refused | unanswered | short | moved | menu | menus | groups | kick | stopped | crash | dump | nobody | unnamed | nocode | proxy | lobby | neither | https | kinds | lively | long | busy) $what ;;
    *) echo "no $what"; exit 2 ;;
  esac
done
if [ $failed = 0 ]; then echo "all of it passed"; else echo "SOMETHING FAILED"; fi
exit $failed
