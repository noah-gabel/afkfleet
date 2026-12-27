# Spike S7 (Plan.md P18.40): Velocity in front of the rig's server, as a network of servers runs it,
# with Floodgate on it. Test-only, never pushed. compose.proxy.yaml starts it.

# Eclipse Temurin, by the Paper harness's own pin (deploy/docker/paper.Dockerfile).
FROM eclipse-temurin@sha256:80f67fb3d6f76e2d817d98a4cc2a9cf05f054d4e6adc5e2144bde671d722e63f AS velocity
# Velocity 4.4.1 build 1, 2026-12-15, stable: the first release with Java 26.4.1.
ADD --chmod=644 --checksum=sha256:b42e65870c967e066c4ec464fcebfa115658facb676e0cce6077116b094e0b78 \
    https://fill-data.papermc.io/v1/objects/b42e65870c967e066c4ec464fcebfa115658facb676e0cce6077116b094e0b78/velocity-4.4.1-1.jar \
    /velocity.jar
# Floodgate 2.2.5 build 143, 2026-12-16: the build the rig's Paper has without a proxy. Floodgate's
# guide puts it on the proxy alone.
ADD --chown=1000:1000 --checksum=sha256:6f07bb5e0c7ba31c91cc24e7bbf83b1b6b48105fd23ac54f7b5190edd7720113 \
    https://download.geysermc.org/v2/projects/floodgate/versions/2.2.5/builds/143/downloads/velocity \
    /velocity/plugins/floodgate-velocity.jar
COPY --chown=1000:1000 floodgate.yml /velocity/plugins/floodgate/config.yml
COPY --chown=1000:1000 velocity.toml /velocity/velocity.toml
# Velocity writes its forwarding secret into /forwarding at its first start, a volume of the rig's own.
RUN --network=none mkdir -p /forwarding /velocity/plugins/bStats; \
    echo enabled=false > /velocity/plugins/bStats/config.txt; \
    chown -R 1000:1000 /velocity /forwarding
WORKDIR /velocity
USER 1000:1000
EXPOSE 25565
# The servers a player is put on in turn, at the login and after a kick: Velocity's own `try`.
ENV S7_TRY=lobby
ENTRYPOINT ["sh", "-c", "sed -i \"s/^try = .*/try = [\\\"$(echo $S7_TRY | sed 's/,/\\\", \\\"/g')\\\"]/\" velocity.toml && exec java -Xms512M -Xmx512M -jar /velocity.jar"]

# The other common way: Geyser as a plugin of the proxy's, in the build the rig runs beside it.
FROM velocity AS velocity-geyser
# Geyser 2.12.2 build 1338, 2026-12-15.
ADD --chown=1000:1000 --checksum=sha256:7c8573e1e017635e9fdd413a60ffc4512c8700a82885e7ae7568cb13bc09e395 \
    https://download.geysermc.org/v2/projects/geyser/versions/2.12.2/builds/1338/downloads/velocity \
    /velocity/plugins/Geyser-Velocity.jar
COPY --chown=1000:1000 geyser.yml /velocity/plugins/Geyser-Velocity/config.yml
COPY --from=afkfleet-s7-geyser:test --chown=1000:1000 /geyser/locales/overrides/en_us.json \
    /velocity/plugins/Geyser-Velocity/locales/overrides/en_us.json
COPY --from=afkfleet-s7-geyser:test /discovery/trust.p12 /discovery/trust.p12
ENV JAVA_TOOL_OPTIONS="-Djavax.net.ssl.trustStore=/discovery/trust.p12 -Djavax.net.ssl.trustStorePassword=s7-rig"
EXPOSE 19132

# What compose.proxy.yaml builds.
FROM velocity
