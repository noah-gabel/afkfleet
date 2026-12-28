# Spike S7, work package 1: the stand-in for Microsoft (Microsoft.java). Test-only, never pushed.

# Eclipse Temurin, by the Paper harness's own pin (deploy/docker/paper.Dockerfile).
FROM eclipse-temurin@sha256:80f67fb3d6f76e2d817d98a4cc2a9cf05f054d4e6adc5e2144bde671d722e63f
COPY Microsoft.java /src/Microsoft.java
RUN --network=none set -eu; \
    javac -d /app /src/Microsoft.java; \
    mkdir /trust; chown 1000:1000 /trust
USER 1000:1000
ENTRYPOINT ["java", "-Xmx96M", "-cp", "/app", "Microsoft"]
