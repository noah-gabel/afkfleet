# Spike S2 (Plan.md P18.2): the Paper harness with Floodgate, as a server with Bedrock players
# runs it. Test-only, never pushed.
#
# Geyser itself runs beside it (geyser/): as a plugin it doesn't start on Paper 26.4.1, in any
# build up to 1351 (2026-12-21). Its releases speak Java 26.3 and nothing newer, so the server
# needs ViaVersion and ViaBackwards to let it in.
FROM afkfleet-paper:test

# Floodgate 2.2.5 build 143, 2026-12-16: its "Update to 26.4", so nothing older will do.
ADD --chown=1000:1000 --checksum=sha256:139e2cf7fbe5cc58f2533c1fc560395cbf1b7cd304667c6b19537e1486c628f1 \
    https://download.geysermc.org/v2/projects/floodgate/versions/2.2.5/builds/143/downloads/spigot \
    /paper/plugins/floodgate-spigot.jar
# ViaVersion and ViaBackwards 5.13.2, 2026-12-16: the first with 26.4.1 as released.
ADD --chown=1000:1000 --checksum=sha256:89272f936bc2248a0329a35962f1d8ef56ce0fb4f1bab203ecb6145502f4dc00 \
    https://github.com/ViaVersion/ViaVersion/releases/download/5.13.2/ViaVersion-5.13.2.jar \
    /paper/plugins/ViaVersion.jar
ADD --chown=1000:1000 --checksum=sha256:5fa205c1fc9d2c87553bae9ef6f97a1519f4c17c71b5438ae58a46ac0e600dc0 \
    https://github.com/ViaVersion/ViaBackwards/releases/download/5.13.2/ViaBackwards-5.13.2.jar \
    /paper/plugins/ViaBackwards.jar

COPY --chown=1000:1000 plugins/ /paper/plugins/
