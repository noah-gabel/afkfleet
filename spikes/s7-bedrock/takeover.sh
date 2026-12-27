#!/usr/bin/env bash
# takeover.sh <direct|chain> [deep|long]: S1's own check of the takeover (spikes/s1-takeover), on
# this rig: the bot's session is taken over by a stand-in for a Java client and given back. It's
# S1's tool with takeover.patch: this rig's address, and a packet the copy writes otherwise than
# the server is shown value by value. The rig must be up.
cd "$(dirname "$0")" || exit 1
out=${S7_OUT:-../../target/s7/out}; mkdir -p "$out"
way=$1; shift
case $way in direct|chain) ;; *) echo "takeover.sh <direct|chain> [deep|long]"; exit 2 ;; esac
tool=../../target/s7/takeover-$way; mkdir -p "$tool/src"
cp ../s1-takeover/Cargo.toml ../s1-takeover/Cargo.lock "$tool/"
for file in ../s1-takeover/src/*; do cp "$file" "$tool/src/"; done
patch -s -p1 -d "$tool" < takeover.patch || exit 1
[ "$way" = chain ] || sed -i 's/"\.AfkBot1"/"AfkBot1"/; s/, 25581)/, 25580)/' "$tool/src/main.rs"
# One build folder for both: the second way builds in seconds.
CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=../../target/s7/takeover-target cargo build --manifest-path "$tool/Cargo.toml" || exit 1
timeout 500 ../../target/s7/takeover-target/debug/s1-takeover check "$@" > "$out/takeover-$way${1:+-$1}.txt" 2>&1; echo "exit $?"
grep -E "RESLICED|server |copy |✗|FAIL|checks" "$out/takeover-$way${1:+-$1}.txt" | cut -c1-600; tail -3 "$out/takeover-$way${1:+-$1}.txt"
