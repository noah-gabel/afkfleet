# Spike S2 (Plan.md P18.2): the Paper harness with Geyser and Floodgate, as a server with
# Bedrock players runs them. Test-only, never pushed.
#
# Geyser's releases speak Java 26.3 and nothing newer (2026-12-23; its 26.4 work is open), so
# on Paper 26.4.1 it needs ViaVersion and ViaBackwards beside it.
FROM afkfleet-paper:test

# Geyser 2.12.2 build 1338, 2026-12-15: Java 26.3; Bedrock 26.40 to 26.70.
ADD --chown=1000:1000 --checksum=sha256:d9fc8d9a4af0e06727bead3e86cead1c4f9375e5ddfa022008e1bce2e0a55b5b \
    https://download.geysermc.org/v2/projects/geyser/versions/2.12.2/builds/1338/downloads/spigot \
    /paper/plugins/Geyser-Spigot.jar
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
# Four plugins more than the harness, so twice its heap.
RUN --network=none sed -i 's/-Xmx1G/-Xmx2G/' /paper/start.sh
