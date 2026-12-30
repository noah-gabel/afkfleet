#!/usr/bin/env bash
# A run inside the rig's own containers, which goes on without the shell that started it (Plan.md P18.10,
# part 0). It says no more than how it's going when it's asked.
#   stay.sh build                     # the bot for Linux, into target/s7-stay/app
#   stay.sh start stay:240/10 10      # a step of src/main.rs, or more of them, and how often it's measured
#   stay.sh look                      # the last run, and whether its containers run
#   stay.sh down
# It starts containers, so it refuses to while the orchestrator's lock doesn't name this work.
cd "$(dirname "$0")" || exit 1
export MSYS_NO_PATHCONV=1
native() { cygpath -m "$1" 2> /dev/null || echo "$1"; }
root=$(cd ../.. && pwd); all=$root/target/s7-stay; mkdir -p "$all/app"
lock=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")/target/heavy-run.lock
export S7_APP S7_RUN S7_STEPS S7_EVERY; S7_APP=$(native "$all/app"); S7_RUN=$(cat "$all/last" 2> /dev/null || echo "$S7_APP")
rig() { docker compose -f compose.yaml -f compose.stay.yaml "$@"; }
ready() {
  grep -qsE '^s7-(login|claims)' "$lock" || { echo "the container slot isn't ours: $lock"; exit 3; }
  command -v pwsh > /dev/null || return 0
  free=$(pwsh -NoProfile -c "[math]::Floor((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory/1MB)")
  [ "$free" -ge 10 ] || { echo "only $free GB of memory free"; exit 4; }
}
case $1 in
  build)
    ready
    docker run --rm --name afkfleet-s7-linux --cpus 4 --mount "type=bind,src=$(native "$root"),dst=/src,readonly" --mount "type=bind,src=$S7_APP,dst=/app" \
      --mount type=volume,src=afkfleet-s7-linux-cargo,dst=/usr/local/cargo/registry --mount type=volume,src=afkfleet-s7-linux-git,dst=/usr/local/cargo/git \
      --mount type=volume,src=afkfleet-s7-linux-rustup,dst=/usr/local/rustup --mount type=volume,src=afkfleet-s7-linux-target,dst=/target \
      -e CARGO_TARGET_DIR=/target -e CARGO_BUILD_JOBS=4 -e CARGO_INCREMENTAL=0 -w /src/spikes/s7-bedrock \
      rust@sha256:59037199c44290f2befcdd58dcc540164763fc296950255aaefeef096a1866b0 \
      sh -c 'cargo build --locked && cp /target/debug/s7-bedrock /app/' ;;
  start)
    ready
    bash stay.sh down > /dev/null 2>&1
    S7_RUN=$(native "$all/$(date +%Y%m%d-%H%M%S)"); mkdir -p "$S7_RUN/logs" "$S7_RUN/server"; echo "$S7_RUN" > "$all/last"
    S7_STEPS=${2:?a step}; S7_EVERY=${3:-10}
    rig up -d --build --wait translator && rig up -d bot measure && echo "it runs, and writes into $S7_RUN" ;;
  look)
    rig ps -a --format '{{.Service}} {{.Status}}'
    for file in stay.txt translator.txt world.txt; do echo "== $file"; tail -n "${2:-12}" "$S7_RUN/$file" 2> /dev/null; done ;;
  down)
    # The translator's own log is in a volume that goes with the rig.
    [ -e "$S7_RUN/logs/latest.log" ] || rig cp translator:/viaproxy/logs/. "$S7_RUN/logs/" > /dev/null 2>&1
    rig down --volumes --remove-orphans ;;
  *) echo "stay.sh build | start <steps> <every> | look | down"; exit 2 ;;
esac
