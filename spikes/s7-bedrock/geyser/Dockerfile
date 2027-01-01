# Spike S7 (Plan.md P18.39), from S2: the server's Geyser, standalone in front of Paper, and the stand-in
# for the two documents it reads before its first login. Test-only, never pushed.

# Eclipse Temurin, by the Paper harness's own pin (deploy/docker/paper.Dockerfile).
FROM eclipse-temurin@sha256:80f67fb3d6f76e2d817d98a4cc2a9cf05f054d4e6adc5e2144bde671d722e63f
# Geyser 2.12.2 build 1338, 2026-12-15: Java 26.3; Bedrock 26.40 to 26.70.
ADD --chmod=644 --checksum=sha256:e31ecf7deb866a053c68accb1a9cd8cf6609e0c1b01dd7c157213e9748c94ab9 \
    https://download.geysermc.org/v2/projects/geyser/versions/2.12.2/builds/1338/downloads/standalone \
    /Geyser.jar
COPY Discovery.java /discovery/Discovery.java
COPY transfers /transfers
# A certificate for the stand-in, and a trust store with it alone.
RUN --network=none set -eu; \
    javac -d /discovery /discovery/Discovery.java; \
    keytool -genkeypair -alias rig -keyalg EC -groupname secp256r1 -validity 3650 \
        -dname CN=afkfleet-s7 -ext SAN=dns:client.discovery.minecraft-services.net \
        -storetype PKCS12 -keystore /discovery/own.p12 -storepass s7-rig; \
    keytool -exportcert -alias rig -keystore /discovery/own.p12 -storepass s7-rig -file /discovery/rig.crt; \
    keytool -importcert -noprompt -alias rig -file /discovery/rig.crt \
        -storetype PKCS12 -keystore /discovery/trust.p12 -storepass s7-rig; \
    chmod 644 /discovery/*; \
    mkdir -p /geyser/extensions; \
    javac -encoding UTF-8 -cp /Geyser.jar -d /transfers /transfers/Transfers.java; \
    jar --create --file /geyser/extensions/s7-transfers.jar -C /transfers s7 -C /transfers extension.yml; \
    chown -R 1000:1000 /geyser
COPY --chown=1000:1000 config.yml /geyser/config.yml
# Geyser puts chat lines together itself, by the language file it downloads with Minecraft's own
# client. The rig has no way out, so it gets the few formats its lines need.
COPY --chown=1000:1000 en_us.json /geyser/locales/overrides/en_us.json
WORKDIR /geyser
USER 1000:1000
EXPOSE 19132
ENTRYPOINT ["java"]
CMD ["-Xmx1G", "-Djavax.net.ssl.trustStore=/discovery/trust.p12", \
     "-Djavax.net.ssl.trustStorePassword=s7-rig", "-jar", "/Geyser.jar", "--nogui"]
