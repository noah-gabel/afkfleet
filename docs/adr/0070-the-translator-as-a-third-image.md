# 0070. The translator as a third image, in a cage, off by default

- **Status:** Accepted
- **Date:** 2026-12-30
- **Related:** Plan.md P18.51, P18.10; [ADR-0067](0067-bedrock-accounts-through-a-translator.md) (the plan: this is part A), [ADR-0022](0022-deployment-and-phase-12-refinements.md) (the production project and its hardening), [ADR-0047](0047-the-releases-indexes-without-annotations.md) (the release's images and their indexes), [ADR-0049](0049-the-paper-harness.md) (Java built offline in a Dockerfile); [spike S7](../spikes/S7.md)

## Context
A Bedrock bot joins through a translator: ViaProxy's official release with a plugin of our own (ADR-0067). The translator reads what a Minecraft server sends, with other people's code, in Java. Its lines hold account names, addresses and chat, its log files grow without end, and it asks its makers' servers for updates. It has to run beside the agent on a host whose owner turned it on, and nothing may change on any other host.

**No bot uses it yet.** This part builds the image, its cage and its place in the release; the plugin's new parts (B), the gate (C1) and a Bedrock bot's session (G1) come after.

## Decisions
- **A1. The image** (`deploy/docker/translator.Dockerfile`, context `translator/`) is ViaProxy's official release by its SHA-256, our plugin compiled and tested offline in the build, a Java runtime cut down with `jlink`, and the agent's own distroless base. A failing test, a missing native library or a planted line that comes out fails the build.
- **A2. The keeper is the image's first process** (`translator/keeper/`, Rust, no dependency, a crate beside the workspace with the workspace's lints). It starts Java, reads both its outputs, and prints only fixed texts and counts by kind: a line of the keeper's is a text written in the program or a number, so no line of ViaProxy's can get through it. ViaProxy's own log has one way out, to the keeper, and no file.
- **A3. It's turned on by a compose file, not by a profile:** `deploy/compose.bedrock.yaml`, named in `.env`'s `COMPOSE_FILE`, as `compose.grpc.yaml` is. ADR-0067 said "a compose profile"; a profile can turn a service on, but it can't put the agent on a second network only while it's on, and nothing may change on a host that leaves it off. The rendered configuration with it off is the same byte for byte as before, on every proxy path.
- **A4. The cage:** a network with the agent alone on it, internal, without an address of the host's, and with no name server but Docker's own, which answers for the agent's name and has nobody to ask for any other; no port of the host's; not root, a read-only root, no capabilities, no new privileges, a core limit of 1, 1 GiB of memory, 256 processes, one CPU; no mount and nothing of `.env`. Two folders can be written, `/tmp` and `/dev/shm`, both in memory, 64 MiB at most each, counted in the 1 GiB and gone with the container.
- **A4a. No file that grows** (the user's order, 2026-12-30: "Part A must turn the translator's log files off or bound them"). ViaProxy's log files are off: its log has one way out, to the keeper. Java's crash report, core file and counters file are switched off in the start line, and ViaBedrock's caches in its settings. What the keeper prints is kept by Docker in five files of 10 MB at most. The image's build fails when the translator's folder passes 256 KiB after 100,000 warnings, and the stack test when it does after 50 logins; `scripts/translator.test.mjs` holds the written bounds word for word.
- **A5. The health check** opens a connection and waits for the translator to close it. 600,000 of them (69 days at one every 10 s) left threads and memory flat.
- **A6. A translator that dies ends its container** with an error (Java's own code is passed on), and Docker starts it anew. The agent doesn't wait for a healthy translator: its Java bots don't need one. The stop signal is `SIGKILL`: nothing is kept that a stop could lose.
- **A7. The spike keeps its own copy of the plugin.** The product's is `translator/plugin/`, the same byte for byte today; part B changes only the product's. The image sets the spike's two switches to the user's decisions: no device name of ours, and stacks moved one by one.
- **A8. It goes through the release as the other two images:** built and tested per architecture, saved, loaded, pushed, merged, named by digest in `RELEASE` (`translator_image=`) and in the release's notes. A host's installed `setup.sh` ignores a line of `RELEASE` it doesn't know. Like the other two, it's neither signed nor attested.
- **A9. `just translator-check`** runs the keeper's lints and tests, in `just check`, `just ci` and CI's clippy job; `scripts/translator.test.mjs` holds the written cage word for word, the keeper's lints equal to the workspace's, and every release image in `just images` and `just image-scan`.

## Consequences
- **A third image in every release, scan and stack run,** 261 MB. Its first release makes a new package on GitHub's registry, which is private until the maintainer makes it public (`docs/releasing.md`).
- **Java in what ships:** Temurin 25.0.5.1, chosen over 25.0.5 for its security fixes; a bump of Java is read against Temurin's own release notes, not against the image scan alone.
- **ViaProxy's jar is ours to follow.** What it bundles is listed with licences in `translator/NOTICES.md`; one bundled library states no licence, and the jar is passed on unchanged. The image scan names one finding in the jar that no update mends yet; the gate fails only on findings with a fix.
- **Turning the translator on or off restarts the server and that host's agent,** as every change of `.env` does: the agent's bots leave and come back. Turned off by the runbook's two lines, its container and its network go. Compose alone would leave both: the container without `--remove-orphans`, and the network in every case, even at an uninstall, since `docker compose down` removes only what the files still name. Before going back to a release from before the translator it's turned off, or it would run on beside an agent that doesn't know it.
- **What the translator says is counts.** A fault in it is looked for in the rig, not in a host's log.
- **The agent's metrics port can be reached from the translator,** since the two share a network. It shows counts and states, never a secret; what the agent opens there for the translator is part C1's.
- **Docker doesn't restart a container that's only unhealthy.** A Java that hangs without ending stays "unhealthy" until someone restarts it; whether the keeper ends itself then is part G2's.
- **Building the arm64 image on an amd64 PC under emulation stops at one of the keeper's tests** (a program that isn't there starts "successfully" under QEMU). `just images` builds natively everywhere, and CI's arm64 job, which builds and tests the image natively, is what shows it for arm64.

## Options not taken
- **A compose profile** (A3).
- **A filter inside Java:** the runtime's and the native libraries' own lines go past it.
- **A second Java as the filter:** its memory.
- **The whole JDK as the base:** size, and a shell.
- **`distroless/java`:** a second base to follow, and not the version with the fixes.
- **Log files with a size limit:** they would hold what must not be kept.
- **The translator inside the agent's image** (ADR-0067).
