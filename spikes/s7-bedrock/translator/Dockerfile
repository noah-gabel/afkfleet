# Spike S7 (Plan.md P18.39): ViaProxy with ViaBedrock, the bots' side of the Bedrock chain, and
# our own plugin in it. Test-only, never pushed.

# Eclipse Temurin, by the Paper harness's own pin (deploy/docker/paper.Dockerfile).
FROM eclipse-temurin@sha256:80f67fb3d6f76e2d817d98a4cc2a9cf05f054d4e6adc5e2144bde671d722e63f AS jdk

FROM jdk AS plugin
# ViaProxy 3.5.1, 2026-12-17: the first with Java 26.4.1; Bedrock 1.26.70 and nothing else.
ADD --checksum=sha256:d2e5a69bea90e3b5d9e1c8be182070f9af22b008d1ba2ddae998bd3961be660c \
    https://github.com/ViaVersion/ViaProxy/releases/download/v3.5.1/ViaProxy-3.5.1.jar \
    /ViaProxy.jar
COPY plugin /plugin
RUN --network=none set -eu; \
    javac --release 17 -encoding UTF-8 -cp /ViaProxy.jar -d /out $(find /plugin/src -name '*.java'); \
    javac -encoding UTF-8 -cp /ViaProxy.jar:/out -d /tests $(find /plugin/test -name '*.java'); \
    java -cp /ViaProxy.jar:/out:/tests s7.Tests; \
    cp /plugin/viaproxy.yml /out/; \
    jar --create --file /s7-bedrock.jar -C /out .

FROM jdk
RUN --network=none mkdir -p /viaproxy/plugins /viaproxy/logs && chown -R 1000:1000 /viaproxy
COPY --from=plugin --chmod=644 /ViaProxy.jar /ViaProxy.jar
COPY --from=plugin --chown=1000:1000 /s7-bedrock.jar /viaproxy/plugins/s7-bedrock.jar
COPY --chown=1000:1000 ViaLoader/ /viaproxy/ViaLoader/
WORKDIR /viaproxy
USER 1000:1000
EXPOSE 25568
ENTRYPOINT ["java", "-Xmx512M", "-DskipUpdateCheck=true", "-jar", "/ViaProxy.jar", "cli"]
CMD ["--bind-address", "0.0.0.0:25568", \
     "--backend-address", "geyser:19132", \
     "--backend-version", "Bedrock 1.26.70", \
     "--auth-method", "NONE"]
