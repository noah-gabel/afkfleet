# afkfleet's documents

Every document in this folder. Start with the repository's [README](../README.md); the roadmap and the design are in [`Plan.md`](../Plan.md), at the root.

## Guides
- [Using the afkfleet app](using-the-app.md), for friends: installing the app, connecting to a server, registering with an invite, 2FA, the first bot, chat, scripted modes, updates and removing it.
- [The runbook](runbook.md), for whoever hosts afkfleet on a Linux host with Docker: installing, settings, updates, backups and restores, the keys' copy, metrics, agents on other hosts, incident response and uninstalling.
- [Releasing afkfleet](releasing.md), for the maintainer: GitHub's setup, the updater's key, each release's steps and the Minecraft version bump.
- [Scripted modes: the script reference](scripting.md), for whoever writes a mode as a script: hooks, state, the game objects, limits, converting a step mode, the inventory, a server's menus and signs, the time of day, and examples.
- [Developing afkfleet](development.md), for contributors: the architecture, a local fleet, the binaries' settings and the API, the commands, and the checks only you run with your own account.

## Security, design and checks
- [The threat model](threat-model.md): what afkfleet protects, from whom, and how, each mitigation with the tests behind it.
- [The ASVS Level 2 self-review](asvs-review.md): every Level 1 and 2 item of OWASP ASVS 5.0.0 with its verdict at v0.1.3, and the inventories it asks for: the cryptography, the logs, the ways in.
- [The design brief](design-brief.md): the desktop app's users, screens and constraints, the starting point of its design.
- [Phase 12's definition of done](dod/phase-12.md): the kit for checking a release on your own host, with a friend on another PC.

## The design track
The new UI is designed before it's built: each topic gets a document with its options, a clickable prototype, two reviews and the user's decisions.
- [The design track's decisions](design/decisions.md): every decision of the user's, with its date, its reason and what it binds.
- [What the interface can use](ui-contract.md), the build track's: the data and the actions the interface can build on, with their types and limits, kept current with every group. It begins with a bot's live facts.
- [What the approved screens need](design/needs.md), for the build track: the data and actions each approved screen needs, how fresh, and what shows while it's missing.
- [D1: structure and navigation](design/D1-structure.md): what the app is for, five options, what building and reviewing them showed, the decision (a rail of bots that opens into a list) and how it will be tested.
- [D2: the look and the motion](design/D2-look-and-motion.md): three looks and three motion styles tried in a prototype the user tuned by hand, what the reviews found, the decision (soft depth, things set down where they belong, dark first) with its measured contrast, and how it will be tested.
- [D3: what a bot does](design/D3-modes.md): the modes rethought as jobs, background tasks and quick actions; three options, what building and reviewing them showed, the user's decisions, and how it will be tested.
- [D9: server presets](design/D9-presets.md): what carries a public server's details so that a job just works there; three options, what building and reviewing them showed, the user's decisions (values in three steps, people's own presets, made by pointing at the bot's sidebar and menu) and how it will be tested.
- [D6: setup and launchers](design/D6-setup.md): the first run, from an invitation to a bot that's online and played as once; five options, what building and reviewing them showed, the user's decisions (a guide for the door and this PC, then a card; new first screens) and how it will be tested.
- [D4: the bot's page](design/D4-bot-page.md): the one screen a person opens to look after one bot; three options, what building and reviewing them showed, the user's decisions (a band that never scrolls away, then rooms; which values show; items moved under Control) and how it will be tested.
- [S6: one main job, background tasks and quick actions on one bot](design/S6-jobs-and-tasks.md): the design track's spike: each as a script of its own, with the runtime giving the bot to one at a time.

## Spikes
Each spike answers one question with throwaway code in `spikes/`, before anything is built on a guess ([ADR-0060](adr/0060-the-build-track-and-the-design-track.md), T2): yes, no or partly; the numbers; the risks; what building it takes.
- [S1: the takeover](spikes/S1.md): whether your own Minecraft client can join a running bot's session, play as the bot and hand it back, and the check you run with your own client.
- [S2: Bedrock accounts by route A](spikes/S2.md): what a bot can do through ViaProxy with ViaBedrock into a server's Geyser and Floodgate, measured against the same server without them.
- [S3: the live view](spikes/S3.md): what the blocks around a bot cost to send, whether three.js draws them inside the app as it is, and what a Minecraft client's jar gives for textures.
- [S4: the launchers](spikes/S4.md): which Minecraft launchers can be detected and started straight into a server, and the script that shows which a PC has.
- [S5: how a server sends its HUD values](spikes/S5.md): what Minecraft 26.4.1 puts on the wire for the sidebar, the action bar and the boss bars, and the tool you run once with your own account.
- [S7: Bedrock accounts with a plugin of our own](spikes/S7.md): whether a small plugin in ViaProxy closes the gaps S2 found: menus as the server built them, a proof for every click, a stack from slot to slot, a server behind a proxy, the kicks, and where the login and the address check would go.

## Decisions
Each architecture decision record (ADR) holds one decision with its context, its consequences and the alternatives it rejected; [ADR-0001](adr/0001-use-adrs.md) says why. A new one starts from [the template](adr/0000-template.md), and an accepted one is never rewritten: a later ADR supersedes it.
- [0001. Record architecture decisions](adr/0001-use-adrs.md)
- [0002. Hexagonal architecture and crate layout](adr/0002-hexagonal-architecture-and-crate-layout.md)
- [0003. azalea and a pinned nightly toolchain](adr/0003-azalea-and-pinned-nightly.md)
- [0004. One tokio task per bot, azalea on MC host threads](adr/0004-bot-actors-and-mc-host-threads.md)
- [0005. SQLite via sqlx](adr/0005-sqlite-via-sqlx.md)
- [0006. Opaque tokens instead of JWT](adr/0006-opaque-tokens-instead-of-jwt.md)
- [0007. The desktop app talks to the server only from Rust](adr/0007-tauri-rust-side-api-proxy.md)
- [0008. azalea integration](adr/0008-azalea-integration.md)
- [0009. Phase 0 dependency and tooling conventions](adr/0009-phase-0-dependency-and-tooling-conventions.md)
- [0010. fleet-core conventions and Phase 2 refinements](adr/0010-fleet-core-conventions-and-phase-2-refinements.md)
- [0011. fleet-mc and fleet-testkit conventions and Phase 3 refinements](adr/0011-fleet-mc-and-fleet-testkit-conventions-and-phase-3-refinements.md)
- [0012. azalea's advisory and license exceptions](adr/0012-azalea-advisory-and-license-exceptions.md)
- [0013. fleet-runtime conventions and Phase 4 refinements](adr/0013-fleet-runtime-conventions-and-phase-4-refinements.md)
- [0014. fleet-agent conventions and Phase 5 refinements](adr/0014-fleet-agent-conventions-and-phase-5-refinements.md)
- [0015. fleet-server conventions and Phase 6 refinements](adr/0015-fleet-server-conventions-and-phase-6-refinements.md)
- [0016. fleet-server auth conventions and Phase 7 refinements](adr/0016-fleet-server-auth-conventions-and-phase-7-refinements.md)
- [0017. fleet-client and desktop app conventions, Phase 8 refinements](adr/0017-fleet-client-and-desktop-conventions-and-phase-8-refinements.md)
- [0018. Microsoft accounts and the vault: conventions, Phase 9 refinements](adr/0018-microsoft-accounts-and-vault-conventions-and-phase-9-refinements.md)
- [0019. The control plane: conventions, Phase 10 refinements](adr/0019-control-plane-conventions-and-phase-10-refinements.md)
- [0020. Bot operations, modes and live events: Phase 11 refinements](adr/0020-bot-operations-and-phase-11-refinements.md)
- [0021. testcontainers' unmaintained tar crate](adr/0021-testcontainers-unmaintained-tar-exception.md)
- [0022. Deployment and operations: Phase 12 refinements](adr/0022-deployment-and-phase-12-refinements.md)
- [0023. Local autonomous pipeline](adr/0023-local-autonomous-pipeline.md) (superseded by 0025)
- [0024. SQLite's advisory via sqlx, zlib in the runtime image, and Caddy 2.11.9](adr/0024-sqlite-zlib-and-caddy-advisories.md)
- [0025. A simpler workflow](adr/0025-a-simpler-workflow.md)
- [0026. A bot in a minecart: fleet-mc tracks the vehicle, keeps the seat and picks from it](adr/0026-a-bot-in-a-minecart.md)
- [0027. Agents renew their certificates; Phase 13's groups and refinements](adr/0027-certificate-renewal-and-phase-13-refinements.md)
- [0028. A session is enough: the password step-up stays only for the two credential changes](adr/0028-a-session-is-enough.md)
- [0029. The authorization matrix of the HTTP API](adr/0029-the-authorization-matrix.md)
- [0030. The fuzz targets](adr/0030-fuzz-targets.md)
- [0031. Mutation testing](adr/0031-mutation-testing.md)
- [0032. The load test](adr/0032-the-load-test.md)
- [0033. Chaos tests, and a server that refuses a missing database](adr/0033-chaos-tests-and-the-missing-database.md)
- [0034. A stopgap mode action into the nearest minecart, and a right-click every 200 ms](adr/0034-a-stopgap-action-into-the-nearest-minecart.md)
- [0035. The reviews: the threat model, the dependencies, the history and ASVS Level 2](adr/0035-the-reviews-and-phase-13s-end.md)
- [0036. Scripted modes: a virtual vanilla client in Rhai, and menus after it](adr/0036-scripted-modes.md)
- [0037. Scripts read chat: system lines, by declared patterns with typed values](adr/0037-scripts-read-system-chat.md)
- [0038. `chrono` is unmaintained: ignored for now, and what would end that](adr/0038-chrono-is-unmaintained.md)
- [0039. `just tidy`: what a build leaves behind, and what is safe to remove](adr/0039-just-tidy.md)
- [0040. `fleet-script` as built: an engine an instance, a sandbox tighter than planned, and what was measured](adr/0040-fleet-script-as-built.md)
- [0041. `picomatch`'s advisory in the build tools: ignored by its one ID, and how `pnpm audit` ignores](adr/0041-picomatch-advisory-in-the-build-tools.md)
- [0042. A scripted mode's inputs in fleet-mc, as built: one place for what's held, guards before azalea's own systems, and what the live scenarios found](adr/0042-scripted-inputs-in-fleet-mc.md)
- [0043. The script runner in fleet-runtime, and a script's hooks on the async workers](adr/0043-the-script-runner-and-hooks-on-the-async-workers.md)
- [0044. Scripted modes on the wire, the server and the agent: who writes one, what's checked at save, never below an agent's level, and what an agent reports](adr/0044-scripted-modes-on-the-wire-the-server-and-the-agent.md)
- [0045. The script editor and a bot's script in the app: CodeMirror in a shadow root, one description, the app's own check, and the chat's ↑ and ↓](adr/0045-the-script-editor-and-a-bots-script-in-the-app.md)
- [0046. The stopgap's way out and Phase 15's check: a step mode converted to a script, the reference generated, and the examples and the spoofs on a real server](adr/0046-the-stopgaps-way-out-and-phase-15s-check.md)
- [0047. The release's indexes without annotations, and its push and merge rehearsed in CI](adr/0047-the-releases-indexes-without-annotations.md)
- [0048. Two tests that failed only in the coverage build: the database's own last close, and a paused clock held over real sockets](adr/0048-two-tests-that-failed-only-in-the-coverage-build.md)
- [0049. The Paper harness: Paper and a test plugin, every input pinned, the plugin built offline](adr/0049-the-paper-harness.md)
- [0050. Menus in fleet-core: a server's text, the screen's snapshot, the click guard, one click at a time, and the sign desk](adr/0050-menus-in-fleet-core.md)
- [0051. Menus in fleet-mc: each window's state, azalea's gaps put right, the guard at sending, the barrier, and the user's auction flow](adr/0051-menus-in-fleet-mc.md)
- [0052. Menus in scripts and the runtime, the time of day, and a fate that never misleads](adr/0052-menus-in-scripts-and-the-time-of-day.md)
- [0053. Level 2 on the wire, in the server and in the app, and what a bot sees](adr/0053-level-2-on-the-wire-in-the-app-and-what-a-bot-sees.md)
- [0054. The examples live on the harness, the long run, and Phase 16's check](adr/0054-the-examples-live-the-long-run-and-phase-16s-check.md)
- [0055. Minecraft 26.4.1 (planned as 26.3, then 26.4): where azalea comes from, the new nightly, and what the bump has to re-check](adr/0055-minecraft-26-3-and-where-azalea-comes-from.md) (Phase 17; supersedes ADR-0003's Decision)
- [0056. Coders, reviewers and CI investigators: sessions in Herdr panes, each in a worktree of its own](adr/0056-coders-in-worktrees.md) (proposed with Phase 17's plan)
- [0057. The script engine is optimized in test builds, and the live cases say how long their hooks took](adr/0057-the-script-engine-optimized-in-test-builds.md)
- [0058. A batch of shift-clicks is one action: `menu.shift_click_all`](adr/0058-a-batch-of-shift-clicks-is-one-action.md)
- [0059. A push the registry fails is tried again; v0.4.0 is never released](adr/0059-a-push-the-registry-fails-is-tried-again.md)
- [0060. After Phase 17: a build track and a design track, spikes before anything is built, and presets that may name public servers](adr/0060-the-build-track-and-the-design-track.md) (Phases 18 and 19; amends ADR-0056's model)
- [0061. A server's screen and a script without a hook for it: however late it's heard, the screen is closed and the button is down](adr/0061-a-servers-screen-and-a-script-without-a-hook-for-it.md) (amends ADR-0052's G5 and G6)
- [0062. A packet azalea can't read: the screen is unsure, a kick waits, and the log counts](adr/0062-a-packet-azalea-cant-read.md)
- [0063. A bot's live facts: a watch, values that merge and split, and a lease](adr/0063-a-bots-live-facts.md) (P18.7's contract: three parts, values and never steps, an update bounded by its weight, the hello's facts level, `PUT /events/watch` as a lease whose answer holds the facts whole)
- [0064. azalea's pin at the shadow colour's fix, and `ring` in the builds that hold azalea](adr/0064-azaleas-pin-at-the-shadow-colours-fix-and-ring.md) (P18.21; the pin of ADR-0055 moved, aws-lc-rs held as the one provider by tests, two fuzz targets that reach azalea)
- [0065. azalea's own log lines are counted, never written, and nothing is sent while a bot isn't in the game](adr/0065-azaleas-own-log-lines-are-counted-and-nothing-is-sent-outside-the-game.md) (P18.33; the agent's filter turned around, a count by place at most once a minute, one guard for every packet fleet-mc makes azalea send)
- [0066. A kick in a proxy's words is read for what the server said](adr/0066-a-kick-in-a-proxys-words.md) (P18.41; refines ADR-0008's §6: a kick's key counts at the text's root and as the one translation in a root of plain words, and the proxies' own refusals stay passing faults)
- [0067. Bedrock accounts through a translator: the plan](adr/0067-bedrock-accounts-through-a-translator.md) (P18.10; accepted by the user on 2026-12-30 with a new order: part 0 measured first, then an early version for the user alone, then the rest before any friend gets Bedrock; the first version's limits, the parts from the translator's image to the release, what runs side by side, a time for each, the login through the vault, the stop before a bot meets its own player, and what a new Bedrock version means each time)
- [0068. A server's sidebar on the agent: the board, when it's whole, and how a value is read](adr/0068-a-servers-sidebar-on-the-agent.md) (P18.11's first part; a value by its label with four answers, a number only where it has one reading and a player can read it as written; what a lost packet makes unsure, ADR-0062; a line that reads as coordinates is never given out)
- [0069. A bot whose session hangs for the third time within an hour stops](adr/0069-a-bot-whose-session-keeps-hanging-stops.md) (P18.49; only hung sessions count, never a silent server; the count holds across an agent's restart, in a file beside its certificate; a session that hangs before it joined counts too; a standstill of the machine costs a session 5 s of its time at most)
- [0071. The wire for Bedrock accounts: an account's edition and the login for one connection](adr/0071-the-wire-for-bedrock-accounts.md) (P18.53; ADR-0067's first step: the types and messages its later parts build on, nothing sends them yet; the rule that a Bedrock bot goes only to an agent with a translator)
- [0073. The gate to a Bedrock server: what it reads, which addresses it lets a bot dial, and how it dials](adr/0073-the-gate-to-a-bedrock-server.md) (P18.55; ADR-0067, C1: the server's answer written anew, a public server that may name no private address, the translator's address taken out of the offer, the four HTTP texts between plugin and gate, HTTPS first and plain HTTP only where a server shows no TLS, a relay for each judged address, and `[translator]` in the agent's configuration; nothing opens a gate before G1)

## Archive
- **The Bedrock early version, where each part stood on 2026-12-31** ([the overview](archive/2026-12-31-bedrock-handover/README.md)): part A's [unfinished last change](archive/2026-12-31-bedrock-handover/part-a-handover.md); part B's [plan](archive/2026-12-31-bedrock-handover/part-b-plan.md) and [answers](archive/2026-12-31-bedrock-handover/part-b-answers.md); part D's [second half](archive/2026-12-31-bedrock-handover/part-d-second-half.md); part E1's [plan](archive/2026-12-31-bedrock-handover/part-e1-plan.md), [answers](archive/2026-12-31-bedrock-handover/part-e1-answers.md), [notes](archive/2026-12-31-bedrock-handover/part-e1-notes.md) and [where its work stopped](archive/2026-12-31-bedrock-handover/part-e1-handover.md).
