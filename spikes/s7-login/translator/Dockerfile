# Spike S7, work package 1 (Plan.md P18.43): ViaProxy with the rig's plugin, for a real account.
# Built on the user's PC and never pushed. The downloads are the rig's own, by the same checksums
# (spikes/s7-bedrock/translator/Dockerfile); `rig` is that folder (compose.yaml).

FROM eclipse-temurin@sha256:80f67fb3d6f76e2d817d98a4cc2a9cf05f054d4e6adc5e2144bde671d722e63f AS jdk

FROM jdk AS plugin
# ViaProxy 3.5.1, 2026-12-17: the first with Java 26.4.1; Bedrock 1.26.70 and nothing else.
ADD --checksum=sha256:d2e5a69bea90e3b5d9e1c8be182070f9af22b008d1ba2ddae998bd3961be660c \
    https://github.com/ViaVersion/ViaProxy/releases/download/v3.5.1/ViaProxy-3.5.1.jar \
    /ViaProxy.jar
COPY --from=rig plugin/src /plugin/src
COPY --from=rig plugin/test /plugin/test
COPY src /plugin/src
COPY viaproxy.yml /out/viaproxy.yml
RUN --network=none set -eu; \
    javac --release 17 -encoding UTF-8 -cp /ViaProxy.jar -d /out $(find /plugin/src -name '*.java'); \
    javac -encoding UTF-8 -cp /ViaProxy.jar:/out -d /tests $(find /plugin/test -name '*.java'); \
    java -cp /ViaProxy.jar:/out:/tests s7.Tests; \
    jar --create --file /s7-login.jar -C /out .

FROM jdk
COPY --from=plugin --chmod=644 /ViaProxy.jar /ViaProxy.jar
COPY --from=plugin --chmod=755 /s7-login.jar /app/plugins/s7-login.jar
COPY --from=rig --chmod=644 ViaLoader/viabedrock.yml /app/viabedrock.yml
COPY --chmod=755 run.sh /run.sh
# Mounted at the start: /viaproxy in memory, /account from the PC.
RUN --network=none mkdir -p /viaproxy /account && chown 1000:1000 /viaproxy /account
USER 1000:1000
EXPOSE 25568
ENTRYPOINT ["/run.sh"]
