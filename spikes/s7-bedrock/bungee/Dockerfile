# Spike S7 (Plan.md P18.37): BungeeCord in front of the rig's servers, for a Java bot alone.
# Test-only, never pushed. compose.bungee.yaml starts it.

# Eclipse Temurin, by the Paper harness's own pin (deploy/docker/paper.Dockerfile).
FROM eclipse-temurin@sha256:80f67fb3d6f76e2d817d98a4cc2a9cf05f054d4e6adc5e2144bde671d722e63f
# BungeeCord build 2119, 2026-12-17, of commit 99e8f169: the first with Java 26.4.1. The official
# builds are the repository's releases.
ADD --chmod=644 --checksum=sha256:3c5465b7800e6be44837450d57684c2f48c9fcb8f30be168d57b9f128704bfbb \
    https://github.com/SpigotMC/BungeeCord/releases/download/build/b2119/BungeeCord.jar \
    /BungeeCord.jar
COPY --chown=1000:1000 config.yml modules.yml /bungee/
RUN --network=none chown 1000:1000 /bungee
WORKDIR /bungee
USER 1000:1000
EXPOSE 25565
ENTRYPOINT ["java", "-Xms512M", "-Xmx512M", "-jar", "/BungeeCord.jar"]
