# Spike S7 (Plan.md P18.45): a listener for one Bedrock login. Built on the user's PC and never pushed.

# Eclipse Temurin, by the Paper harness's own pin (deploy/docker/paper.Dockerfile).
FROM eclipse-temurin@sha256:80f67fb3d6f76e2d817d98a4cc2a9cf05f054d4e6adc5e2144bde671d722e63f AS jdk

FROM jdk AS built
# Geyser 2.12.2 build 1338, 2026-12-15, as in the rig (spikes/s7-bedrock/geyser/Dockerfile): Bedrock 26.40 to
# 26.70. Its libraries alone are used: Geyser itself never starts.
ADD --chmod=644 --checksum=sha256:e31ecf7deb866a053c68accb1a9cd8cf6609e0c1b01dd7c157213e9748c94ab9 \
    https://download.geysermc.org/v2/projects/geyser/versions/2.12.2/builds/1338/downloads/standalone \
    /Geyser.jar
COPY src /src
COPY test /test
# The build fails with the reducer's tests.
RUN --network=none set -eu; \
    javac -Xlint:all -proc:none -encoding UTF-8 -cp /Geyser.jar -d /built/classes $(find /src -name '*.java'); \
    javac -Xlint:all -proc:none -encoding UTF-8 -cp /Geyser.jar:/built/classes -d /tests $(find /test -name '*.java'); \
    java -cp /Geyser.jar:/built/classes:/tests s7.claims.Tests

FROM jdk AS listener
COPY --from=built --chmod=644 /Geyser.jar /Geyser.jar
COPY --from=built /built /claims
COPY --chmod=644 log4j2.xml baseline.json /claims/
RUN --network=none mkdir /out
USER 1000:1000
WORKDIR /tmp
EXPOSE 19132/tcp 19132/udp
# No log of any library's, no dump and no report of a crash, no file with the JVM's own counters, and no way
# to look into it from outside.
ENV JDK_JAVA_OPTIONS="-Xmx384M -XX:-CreateCoredumpOnCrash -XX:+SuppressFatalErrorMessage -XX:-UsePerfData \
-XX:+DisableAttachMechanism -Dlog4j2.configurationFile=/claims/log4j2.xml"
ENTRYPOINT ["java", "-cp", "/Geyser.jar:/claims/classes", "s7.claims.Listen"]

# The rig's own programs beside it. The user's image is the one above and has none of them.
FROM built AS rigged
COPY rig/src /rig
RUN --network=none javac -Xlint:all -proc:none -encoding UTF-8 -cp /Geyser.jar:/built/classes -d /rigged $(find /rig -name '*.java')

FROM listener AS rig
COPY --from=rigged /rigged /claims/rig
ENTRYPOINT ["java", "-cp", "/Geyser.jar:/claims/classes:/claims/rig"]
