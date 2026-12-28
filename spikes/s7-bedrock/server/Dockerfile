# Spike S7 (Plan.md P18.39): the Paper harness with Floodgate and the spike's own menus, as a
# server with Bedrock players runs it. Test-only, never pushed.
#
# Geyser runs beside it (geyser/) in its last build before Java 26.4, so this server needs
# ViaVersion and ViaBackwards to let it in. `paper-geyser` is the other way, Geyser as a plugin.
FROM afkfleet-paper:test AS plugin
COPY plugin /plugin
RUN --network=none set -eu; \
    mkdir /tmp/out; \
    javac --release 25 -encoding UTF-8 -cp "$(find /paper/libraries -name '*.jar' | tr '\n' ':')" \
        -d /tmp/out $(find /plugin/src -name '*.java'); \
    cp /plugin/plugin.yml /tmp/out/; \
    jar --create --file /tmp/s7-menus.jar -C /tmp/out .

FROM afkfleet-paper:test AS paper
COPY --from=plugin --chown=1000:1000 /tmp/s7-menus.jar /paper/plugins/s7-menus.jar

# Floodgate 2.2.5 build 143, 2026-12-16: its "Update to 26.4", so nothing older will do.
ADD --chown=1000:1000 --checksum=sha256:139e2cf7fbe5cc58f2533c1fc560395cbf1b7cd304667c6b19537e1486c628f1 \
    https://download.geysermc.org/v2/projects/floodgate/versions/2.2.5/builds/143/downloads/spigot \
    /paper/plugins/floodgate-spigot.jar
# Floodgate's own store for linked accounts, build 138: the newest one there is.
ADD --chown=1000:1000 --checksum=sha256:df4ae91e452f7124f11b97d625357b00b13208c056e68c5473e1599b1e443317 \
    https://download.geysermc.org/v2/projects/floodgatedb/versions/2.2.5/builds/138/downloads/sqlite \
    /paper/plugins/floodgate/floodgate-sqlite-database.jar
# ViaVersion and ViaBackwards 5.13.2, 2026-12-16: the first with 26.4.1 as released.
ADD --chown=1000:1000 --checksum=sha256:89272f936bc2248a0329a35962f1d8ef56ce0fb4f1bab203ecb6145502f4dc00 \
    https://github.com/ViaVersion/ViaVersion/releases/download/5.13.2/ViaVersion-5.13.2.jar \
    /paper/plugins/ViaVersion.jar
ADD --chown=1000:1000 --checksum=sha256:5fa205c1fc9d2c87553bae9ef6f97a1519f4c17c71b5438ae58a46ac0e600dc0 \
    https://github.com/ViaVersion/ViaBackwards/releases/download/5.13.2/ViaBackwards-5.13.2.jar \
    /paper/plugins/ViaBackwards.jar

COPY --chown=1000:1000 plugins/ /paper/plugins/

# The other way real servers run it: Geyser as a plugin in the server itself, in its first build
# line for Java 26.4, so without ViaVersion. compose.plugin.yaml starts it.
FROM paper AS paper-geyser
RUN rm /paper/plugins/ViaVersion.jar /paper/plugins/ViaBackwards.jar
# Geyser 2.13.0 build 1357, 2026-12-26: built the day this was measured, against the 7-day rule: test only.
ADD --chown=1000:1000 --checksum=sha256:ecbb216ab4148f45eff170108ee27f39f1f419381776b3484217e860fd87e947 \
    https://download.geysermc.org/v2/projects/geyser/versions/2.13.0/builds/1357/downloads/spigot \
    /paper/plugins/Geyser-Spigot.jar
COPY --chown=1000:1000 geyser-plugin.yml /paper/plugins/Geyser-Spigot/config.yml
COPY --from=afkfleet-s7-geyser:test --chown=1000:1000 /geyser/locales/overrides/en_us.json \
    /paper/plugins/Geyser-Spigot/locales/overrides/en_us.json
COPY --from=afkfleet-s7-geyser:test /discovery/trust.p12 /discovery/trust.p12
ENV JAVA_TOOL_OPTIONS="-Djavax.net.ssl.trustStore=/discovery/trust.p12 -Djavax.net.ssl.trustStorePassword=s7-rig"
EXPOSE 19132

# Behind Velocity (compose.proxy.yaml): it takes its players from the proxy, and Floodgate is there.
FROM paper AS paper-proxied
RUN rm -r /paper/plugins/floodgate-spigot.jar /paper/plugins/floodgate
COPY --chown=1000:1000 proxied/paper-global.yml /paper/config/paper-global.yml
COPY proxied/start.sh /start-proxied.sh
ENTRYPOINT ["sh", "/start-proxied.sh"]

# What compose.yaml builds.
FROM paper
