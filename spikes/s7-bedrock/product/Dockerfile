# Spike S7: an agent's part around the product's own translator, with made-up logins (Agent.java). Test-only,
# never pushed. The login message itself is written by the plugin's own test helper (compose.product.yaml).
FROM eclipse-temurin@sha256:80f67fb3d6f76e2d817d98a4cc2a9cf05f054d4e6adc5e2144bde671d722e63f
COPY --from=helper Hand.java /src/
COPY Agent.java /src/
RUN --network=none javac -encoding UTF-8 -d /agent /src/Agent.java /src/Hand.java
USER 1000:1000
ENTRYPOINT ["java", "-Xmx128M", "-cp", "/agent", "afkfleet.translator.Agent"]
