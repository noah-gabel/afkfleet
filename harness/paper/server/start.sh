#!/bin/sh
# The harness container's start (ADR-0049): a new RCON password for this
# container, which `rcon` reads back, then Paper in the foreground.
set -eu
cd /paper
password=$(od -An -tx1 -N16 /dev/urandom | tr -d ' \n')
grep -v '^rcon.password=' server.properties > server.properties.new || true
echo "rcon.password=$password" >> server.properties.new
mv server.properties.new server.properties
# For the live view's tests (Plan.md P18.9, ADR-0080): a generated world of a fixed seed
# instead of the flat one, and Paper's anti-xray `off` or in its engine mode `1` or `2`, at
# Paper's defaults. In mode 2 there's also air among the fakes, which are holes in the rock
# then, and the Nether has fakes too.
if [ -n "${HARNESS_ANTI_XRAY:-}" ]; then
    grep -v '^level-type=\|^generator-settings=' server.properties > server.properties.new
    printf 'level-type=minecraft\\:normal\nlevel-seed=18009\n' >> server.properties.new
    mv server.properties.new server.properties
    {
        echo '_version: 33'
        echo 'anticheat:'
        echo '  anti-xray:'
        case "$HARNESS_ANTI_XRAY" in
            off) echo '    enabled: false' ;;
            1 | 2)
                echo '    enabled: true'
                echo "    engine-mode: $HARNESS_ANTI_XRAY"
                echo "    update-radius: ${HARNESS_UPDATE_RADIUS:-2}"
                ;;
            *)
                echo "HARNESS_ANTI_XRAY is off, 1 or 2" >&2
                exit 1
                ;;
        esac
        if [ "$HARNESS_ANTI_XRAY" = 2 ]; then
            echo '    hidden-blocks:'
            for block in air air copper_ore deepslate_copper_ore raw_copper_block gold_ore \
                deepslate_gold_ore iron_ore deepslate_iron_ore raw_iron_block coal_ore \
                deepslate_coal_ore lapis_ore deepslate_lapis_ore mossy_cobblestone obsidian \
                diamond_ore deepslate_diamond_ore redstone_ore deepslate_redstone_ore clay \
                emerald_ore deepslate_emerald_ore nether_gold_ore nether_quartz_ore \
                ancient_debris; do
                echo "    - minecraft:$block"
            done
            echo '    replacement-blocks:'
            for block in stone oak_planks deepslate netherrack; do
                echo "    - minecraft:$block"
            done
        fi
    } > config/paper-world-defaults.yml
fi
exec java -Xms1G -Xmx1G -jar paper.jar --nogui
