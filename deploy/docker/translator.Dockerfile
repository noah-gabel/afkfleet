# The translator's image (ADR-0067, part A): ViaProxy's official release with
# afkfleet's plugin in it, started and read by a small program of our own, the
# keeper. A bot on Bedrock Edition talks to a server through it.
#
# Its build context is translator/ (`just images`):
#   docker build --file deploy/docker/translator.Dockerfile --tag afkfleet-translator:dev translator
#
# It builds natively on linux/arm64 and linux/amd64, as the agent's image does.
# Every input is pinned and checked before it's used: the base images by their
# multi-arch index digest, ViaProxy's jar by its SHA-256. Nothing after that
# download reaches the network, and each stage's tests fail the build.
# `just scripts-test` holds this file to it (scripts/harness-pins.mjs).

# Temurin 25.0.5.1+2, eclipse-temurin:25-jdk-noble as of 2026-12-30: the release
# after 25.0.5 that mends CVE-2026-114938 to -114940.
FROM eclipse-temurin@sha256:4b8048a40721206a8880e8cd3a6a699fb3d94be4afb5c8ff587bbd8b303149a1 AS jdk

# --- keeper: the program that starts ViaProxy and lets out none of its lines ---
# The agent's pin. No dependency, so nothing to fetch.
FROM rust:1.99.0-slim-trixie@sha256:24e632c09342c20abf8312cf4f61430a911c01ed3a5e4c02b87292b1c39c5273 AS keeper
WORKDIR /build
COPY keeper ./keeper
COPY plugin/viaproxy.yml ./plugin/viaproxy.yml
RUN --network=none cargo test --release --locked --offline --manifest-path keeper/Cargo.toml
RUN --network=none cargo build --release --locked --offline --manifest-path keeper/Cargo.toml

# --- translator: ViaProxy, our plugin, and the Java runtime they need ---
FROM jdk AS translator
# Made here: `ADD --chmod` would give a folder it makes the file's mode, which
# no one but root can enter.
WORKDIR /opt/translator
# ViaProxy 3.5.1 of 2026-12-17, the newest release and the first with Java
# Edition 26.4.1; it speaks Bedrock 1.26.70 and no other version.
ADD --chmod=644 --checksum=sha256:d2e5a69bea90e3b5d9e1c8be182070f9af22b008d1ba2ddae998bd3961be660c \
    https://github.com/ViaVersion/ViaProxy/releases/download/v3.5.1/ViaProxy-3.5.1.jar \
    ViaProxy.jar
COPY log4j2.xml viabedrock.yml NOTICES.md ./
COPY plugin /plugin
COPY protocol /protocol
# The plugin's tests get one thread in Java's shared pool, as the running image
# has with its one core. The transport needs that thread for each of a gate's
# answers: whatever waits on it fails here, on a machine with many cores too.
RUN --network=none set -eu; \
    javac --release 17 -encoding UTF-8 -cp /opt/translator/ViaProxy.jar -d /out $(find /plugin/src -name '*.java' | sort); \
    javac -encoding UTF-8 -cp /opt/translator/ViaProxy.jar:/out -d /tests $(find /plugin/test -name '*.java' | sort); \
    (cd "$(mktemp -d)" && java -XX:MarkSweepDeadRatio=0 -Djava.util.concurrent.ForkJoinPool.common.parallelism=1 \
        -Dlog4j2.configurationFile=/opt/translator/log4j2.xml \
        -cp /opt/translator/ViaProxy.jar:/out:/tests:/plugin/test afkfleet.translator.Tests /protocol); \
    cp /plugin/viaproxy.yml /out/; \
    mkdir /opt/translator/plugins; \
    jar --create --file /opt/translator/plugins/afkfleet.jar --date=2026-12-30T00:00:00Z -C /out .
# The native libraries for this machine, out of ViaProxy's jar: its transport to
# a Bedrock server, netty's two, LZ4's and the console's. Each is looked for on
# the library path first; without them here it would be unpacked into /tmp at
# the start and loaded from there, and /tmp is noexec. The jar's one other, for
# windows on a screen, is never used.
RUN --network=none set -eu; \
    case $(uname -m) in \
        x86_64) netty=x86_64; lz4=amd64; jline=x86_64 ;; \
        aarch64) netty=aarch_64; lz4=aarch64; jline=arm64 ;; \
        *) echo "no native libraries for $(uname -m)" >&2; exit 1 ;; \
    esac; \
    mkdir native /unpacked; \
    cd /unpacked; \
    jar --extract --file /opt/translator/ViaProxy.jar \
        "linux-glibc-$(uname -m)/native/libdatachannel-java.so" \
        "META-INF/native/libnetty_transport_native_epoll_$netty.so" \
        "META-INF/native/libnetty_transport_native_io_uring42_$netty.so" \
        "net/jpountz/util/linux/$lz4/liblz4-java.so" \
        "org/jline/nativ/Linux/$jline/libjlinenative.so"; \
    find . -name '*.so' -exec mv '{}' /opt/translator/native/ ';'; \
    test "$(ls /opt/translator/native | wc -l)" = 5
# A runtime with the modules that ViaProxy and its libraries name (`jdeps`) and
# the one behind jar files' own file system, instead of the whole JDK.
RUN --network=none set -eu; \
    jlink --output /runtime --compress zip-6 --strip-java-debug-attributes \
        --no-header-files --no-man-pages --add-modules \
        java.compiler,java.datatransfer,java.desktop,java.instrument,java.logging,java.management,java.naming,java.net.http,java.prefs,java.rmi,java.scripting,java.sql,java.xml,jdk.httpserver,jdk.jfr,jdk.management,jdk.unsupported,jdk.zipfs; \
    cp /opt/java/openjdk/NOTICE /runtime/

# --- rehearsed: the runtime, the native libraries and the keeper, tried out ---
FROM translator AS rehearsed
COPY --from=keeper /build/keeper/target/release/afkfleet-translator /usr/local/bin/afkfleet-translator
COPY planted /planted
RUN --network=none set -eu; \
    javac -encoding UTF-8 -cp /opt/translator/ViaProxy.jar:/out:/tests -d /planted/classes /planted/Planted.java /planted/Natives.java /planted/Rehearsal.java; \
    javac -encoding UTF-8 -cp /opt/translator/ViaProxy.jar -d /leaks /planted/Leaks.java; \
    printf 'name: leaks\nauthor: afkfleet\nversion: 0.0.0\nmain: Leaks\nmin-version: 3.5.1\n' >/leaks/viaproxy.yml; \
    jar --create --file /planted/classes/leaks.jar -C /leaks .
USER 65532:65532
RUN --network=none sh /planted/check.sh /runtime/bin/java /planted/classes

# --- runtime: glibc, libgcc and OpenSSL, no shell, the nonroot user (65532) ---
# The agent's pin.
FROM gcr.io/distroless/cc-debian13:nonroot@sha256:147226966a55b5d45e282d5c504872f2b0abcc2ef2a3a7eba44f8e175f872bdd
# The release's labels, as in agent.Dockerfile (ADR-0022, S22, R24).
ARG VERSION
ARG REVISION
ARG CREATED
LABEL org.opencontainers.image.title="afkfleet-translator" \
      org.opencontainers.image.description="The afkfleet translator: ViaProxy with afkfleet's plugin, for bots on Bedrock Edition." \
      org.opencontainers.image.source="https://github.com/noah-gabel/afkfleet" \
      org.opencontainers.image.licenses="GPL-3.0-or-later" \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.revision="${REVISION}" \
      org.opencontainers.image.created="${CREATED}"
COPY --from=rehearsed /runtime /opt/java/openjdk
COPY --from=rehearsed /opt/translator /opt/translator
# To be run, never read: Linux then gives root what the running keeper has open,
# so nothing else in the container can write into its outputs, Docker's log. The
# folders this makes get the mode too: they can be entered, not listed.
COPY --from=rehearsed --chmod=0111 /usr/local/bin/afkfleet-translator /usr/local/bin/afkfleet-translator
USER 65532:65532
EXPOSE 25568 25569
# The keeper is the first process, so it can't be ended by a signal it doesn't
# catch, and it catches none: nothing is kept here that a stop could lose.
STOPSIGNAL SIGKILL
HEALTHCHECK --interval=10s --timeout=5s --start-period=60s --start-interval=1s --retries=3 \
    CMD ["/usr/local/bin/afkfleet-translator", "healthcheck", "127.0.0.1:25568", "127.0.0.1:25569"]
ENTRYPOINT ["/usr/local/bin/afkfleet-translator"]
# ViaProxy is told of no server: our plugin dials each bot's own gate, and without
# it nobody gets anywhere.
# Java's own switches first: a bound on its heap; no core file, no report of a
# crash (it would hold pieces of memory), no counters in a file, nobody who
# attaches to it; and an end instead of a life without memory.
CMD ["run", "/opt/java/openjdk/bin/java", "-Xmx512M", \
     "-XX:-CreateCoredumpOnCrash", "-XX:+SuppressFatalErrorMessage", \
     "-XX:-UsePerfData", "-XX:+DisableAttachMechanism", "-XX:+ExitOnOutOfMemoryError", \
     "-Djava.awt.headless=true", \
     "-Djava.library.path=/opt/translator/native", \
     "-Dlibrary.jline.path=/opt/translator/native", \
     "-Dlog4j2.configurationFile=/opt/translator/log4j2.xml", \
     "-DskipUpdateCheck=true", \
     "-jar", "/opt/translator/ViaProxy.jar", "cli", \
     "--bind-address", "0.0.0.0:25568", \
     "--backend-address", "127.0.0.1:1", \
     "--backend-version", "Bedrock 1.26.70", \
     "--auth-method", "NONE"]
