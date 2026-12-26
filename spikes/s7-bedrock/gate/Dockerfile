# Spike S7 (Plan.md P18.39): the address check, outside the translator. Test-only, never pushed.
FROM eclipse-temurin@sha256:80f67fb3d6f76e2d817d98a4cc2a9cf05f054d4e6adc5e2144bde671d722e63f
COPY Gate.java /gate/
RUN --network=none javac --add-modules jdk.httpserver -d /gate /gate/Gate.java
USER 1000:1000
ENTRYPOINT ["java", "-Xmx64M", "-cp", "/gate", "Gate"]
