#!/usr/bin/env bash
# What a live view would see through the chain: one of every block state there is and a few
# entities, read from azalea's world on a direct connection and on the chain, then compared
# (S7.md, "The live view"). The rig must be up; the place stays in its world until `down --volumes`.
cd "$(dirname "$0")" || exit 1
out=${S7_OUT:-../../target/s7/out}; mkdir -p "$out"
rc() { MSYS_NO_PATHCONV=1 docker exec afkfleet-s7-paper-1 rcon "$1" 2> /dev/null; }
./target/debug/world blocks "$out/states.mcfunction"
docker cp -q "$out/states.mcfunction" afkfleet-s7-paper-1:/tmp/states
rc "gamerule random_tick_speed 0" > /dev/null; rc "gamerule spawn_mobs false" > /dev/null
rc "forceload add 2016 2016 2095 2095"; sleep 5
rc "fill 2046 -2 2046 2066 -2 2066 glass"
rc "s7 blocks /tmp/states"
# Entities on the platform, each still, some with a name as a server's shop or hologram has.
x=2047
for kind in cow sheep chicken villager zombie skeleton iron_golem wandering_trader; do
  rc "summon $kind $x.5 -1 2050.5 {NoAI:1b,Silent:1b,PersistenceRequired:1b,CustomName:\"$kind shop\",CustomNameVisible:1b}" > /dev/null; x=$((x + 2))
done
rc "summon armor_stand 2050.5 -1 2060.5 {CustomName:\"A hologram\",CustomNameVisible:1b,Invisible:1b,NoGravity:1b}" > /dev/null
rc "summon text_display 2052.5 0 2060.5 {text:\"A text display\"}" > /dev/null
rc "summon item_display 2054.5 0 2060.5 {item:{id:\"minecraft:diamond\"}}" > /dev/null
rc "summon block_display 2056.5 0 2060.5 {block_state:{Name:\"minecraft:stone\"}}" > /dev/null
rc "summon item 2058.5 -1 2062.5 {Item:{id:\"minecraft:diamond\",count:3},PickupDelay:32767,Age:-32768}" > /dev/null
rc "summon minecart 2060.5 -1 2060.5" > /dev/null
rc "summon oak_boat 2062.5 -1 2060.5" > /dev/null
rc "setblock 2064 0 2063 stone" > /dev/null; rc "summon item_frame 2064 0 2062 {Facing:2b,Item:{id:\"minecraft:map\"}}" > /dev/null
./target/debug/world dump 127.0.0.1:25580 AfkBot1 "$out/world-direct"; sleep 3
./target/debug/world dump 127.0.0.1:25581 .AfkBot1 "$out/world-chain"
paste -d'|' <(cut -d' ' -f5 "$out/states.mcfunction" | tr -d '\r') "$out/world-direct.states" "$out/world-chain.states" | awk -F'|' '
  { block = $2; sub(/\[.*/, "", block); other = $3; sub(/\[.*/, "", other); n++; blocks[block]
    if ($1 != "" && "minecraft:" $1 != $2 && $1 != $2) server++
    if ($2 == $3) same++
    else if (block == other) { props++; p[block] }
    else { wrong++; w[block " -> " other]++ } }
  END { printf "%d states of %d blocks; the direct bot reads %d otherwise than placed\n", n, length(blocks), server
    printf "through the chain: %d the same, %d the same block with other properties (%d blocks), %d another block\n", same, props, length(p), wrong
    for (k in w) print "   ", w[k], k }' | sort -k1,1 -rn > "$out/world-compare.txt"
grep -E "states of|through the chain" "$out/world-compare.txt"; grep -E "^ +[0-9]" "$out/world-compare.txt" | sort -rn | head -40
echo "--- entities, direct"; cat "$out/world-direct.entities"; echo; echo "--- entities, chain"; cat "$out/world-chain.entities"; echo
