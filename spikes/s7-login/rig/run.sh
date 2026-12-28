#!/usr/bin/env bash
# Tries the login tool against the rig, without Microsoft and without a real server. Test-only.
#   rig/run.sh up | proxied | plugin | down | all | proxy | neither | <case>...
# It starts containers, so it refuses to run unless the orchestrator's lock names this work.
# It deletes no file: each run writes into a new folder under target/s7-login-tests/, and the saved
# login (markers, no account) goes by the tool's own --forget.
cd "$(dirname "$0")/.." || exit 1
root=$(cd ../.. && pwd)
lock=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")/target/heavy-run.lock
grep -qs s7-login "$lock" || { echo "the container slot isn't ours: $lock doesn't name s7-login"; exit 3; }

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

out=$root/target/s7-login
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
  (echo 'account add bedrock'; sleep 25) | S7_ACCOUNT=$(native "$out/account") S7_HOST=$server S7_PORT=19132 \
    docker compose -f compose.yaml -f rig/tool.yaml run --rm -T --name "$translator" translator 2>&1 | grep -c S7MARK > "$here/lines.txt"
  if [ "$(cat "$here/lines.txt")" -gt 0 ]; then ok "without the filter the marker is in $(cat "$here/lines.txt") lines"; else bad "without the filter the marker shows"; fi
  "$tool" --forget; mode ok
}
# A server whose view distance doesn't follow the client.
unanswered() {
  mode ok
  rc "s7 distance 8 8" > /dev/null; visit unanswered --server "$server" --stay 40; gone
  has "$here/screen.txt" 'question\?:\*\* \*\*no\*\*' "the question wasn't answered"
  has "$here/screen.txt" 'reserve.*works' "the way in reserve works"
  rc "s7 distance 10" > /dev/null
}
# With Geyser inside the server (`rig/run.sh plugin` first): it answers, and then it refuses /geyser too.
neither() {
  mode ok; visit inside --server "$server" --stay 30; gone
  has "$here/screen.txt" 'question\?:\*\* \*\*yes\*\*, 4 of 4' "the question was answered, four times"
  rc "s7 distance 8 8" > /dev/null; rc "s7 refuse on" > /dev/null; visit neither --server "$server" --stay 40; gone
  has "$here/screen.txt" 'question\?:\*\* \*\*no\*\*' "the question wasn't answered"
  has "$here/screen.txt" 'reserve.*nothing came' "neither way works, and it says so"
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
  has "$here/screen.txt" 'It stopped before its end' "another number of stacks: the trial stops"
  hasnt "$(raw)" "the menu's command goes out" "and no menu was opened"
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

for what in "$@"; do
  case $what in
    up) memory; CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 cargo build --locked && docker compose "${plain[@]}" up -d --build --wait paper discovery geyser || exit 1 ;;
    proxied) memory; export S7_JAVA=velocity S7_KIND=-proxied; docker compose "${proxied[@]}" up -d --build --wait paper discovery velocity geyser || exit 1 ;;
    plugin) memory; docker compose "${within[@]}" up -d --build --wait --remove-orphans paper discovery || exit 1 ;;
    # This project's own containers, network and volumes, and nobody else's.
    down) for set in plain proxied; do declare -n files=$set; docker compose "${files[@]}" down --volumes --remove-orphans; done ;;
    all) login; kept; planted; refused; unanswered; menu; kick; stopped; nobody; nocode ;;
    login | kept | planted | refused | unanswered | menu | kick | stopped | nobody | nocode | proxy | neither) $what ;;
    *) echo "no $what"; exit 2 ;;
  esac
done
if [ $failed = 0 ]; then echo "all of it passed"; else echo "SOMETHING FAILED"; fi
exit $failed
