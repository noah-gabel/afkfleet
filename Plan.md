# Plan

One page: now, next, waiting for the maintainer, later. Only the first mate changes it, and no pull request has to. The plan as it was until 2026-12-31, with every task of Phases 0 to 19, is [archived](docs/archive/Plan-2026-12-31.md); the task numbers in code comments and older documents refer to it.

**A session that starts fresh reads:** `CLAUDE.md`, this page, `REVIEW.md`, then `gh pr list`. For Bedrock: [where each part stood](docs/archive/2026-12-31-bedrock-handover/README.md) and [ADR-0067](docs/adr/0067-bedrock-accounts-through-a-translator.md).

## Now
**The Bedrock early version** (ADR-0067): one Bedrock bot of the maintainer's own, AFK and `/sell`, through the real product; off by default, for an admin only, and only for servers the host's owner entered. Merged so far: part 0, the wire, the gate (C1), the sign-in in fleet-server (part D, first half) and the translator's image (part A). **The live view runs beside it** wherever the two share no file.

Side by side since 2026-12-31, each on a branch of its own from `main`:

| What | Branch | ADR |
|---|---|---|
| **Part E1, first pull request:** the database, and the rule that a Bedrock bot goes only to an agent with a translator | `p18/p18.56-an-accounts-edition` | 0074 |
| **Part B1:** the plugin's login; it holds the one container slot | `p18/p18.52-the-translators-plugin` | 0075 |
| **Live view, the data form** in fleet-core, which its other parts build on | `p18/p18.9-live-view-form` | 0076 |
| **Live view, the textures** from the PC's own Minecraft: a crate of its own | `p18/p18.9-textures` | 0077 |
| **The gate's two fuzz targets** (ADR-0073) | `p18/p18.55-the-gates-fuzz-targets` | - |

The plans for E1, B and D: [the Bedrock handover](docs/archive/2026-12-31-bedrock-handover/README.md).

## Next
**Bedrock,** in this order:
1. **E1's second** (the configuration, the route, the flow) and **part D's second half** ([what it inherits](docs/archive/2026-12-31-bedrock-handover/part-d-second-half.md)), side by side once E1's first is merged. Then E1's third (the app; the edition stands on every account, "Java" too).
2. **B2, the play,** after B1; then the rig's gate cases as slow tests.
3. **Part G1** (a Bedrock bot's session on the agent, with F's one rule: a kicked Bedrock bot stops; a transfer's address for the Owner and Admins), then **H1** (the runbook's section for turning the early version on). Then the maintainer's check with their own bot.

**The live view** (archived plan, P18.9; plain boxes first; watching it needs Manage):
1. **The reader** in fleet-mc and fleet-runtime, and **the renderer** in `packages/ui` (three.js), side by side once the form is merged; the desktop's part of the textures (finding the jar, the download on a click) after the crate.
2. **The way to the app** (fleet-proto, the agent's lane, the server's own socket, fleet-client, the Tauri channel): after the form and after E1's first, since both change fleet-server.
3. **Its room on the bot's page:** after the design track's D7 is decided.

**azalea's released 0.18.0 in place of our pinned commit:** a pull request of its own, not before 2027-01-07.

## Waiting for the maintainer
- **D7** (the design track): what the live view's room shows. Nothing else of the live view waits for it.
- **Before the first release that carries the translator:** make its new package on GitHub's registry public; decide on the library inside ViaProxy's jar that states no licence (#215's description).
- **After G1:** their one bot through the product onto a server that allows it: join, stand AFK, the sell menu; cross a quadrant once, and once by `/tpa`.

## Later
- **Before any friend gets Bedrock** (ADR-0067): C2 (a bound over all of an agent's gates; a relay's replies checked with the passwords the gate holds), F (the kicks), E2, G2 (**a must:** the agent remembers which server a bot had just joined when the translator died, and stops that server's bots after the second time; and the keeper ends a translator that hangs at its memory limit), H2. No takeover and no live view for a Bedrock bot in the first version.
- **After the early version, a small task:** the runbook's uninstall leaves Caddy's network and volume behind on a host that changed its proxy path.
- **P18.50,** a bot that hardly walks after some minecart rides: only after the early version, and first only the test that finds the cause.
- **The takeover** (P18.8; playing as a bot needs Manage), the rest of a server's HUD values (P18.11), the launchers (P18.12), the live view's later steps (P18.15 to P18.19), the backends that wait for the design track (P18.13, P18.22 to P18.26).
- **Phase 19, the new interface:** the design track's topics (P19.1 to P19.11) and their documents under `docs/design/`.
- **Small tasks noted along the way:**
  - the archived plan's open ones: P18.29, P18.31, P18.32, P18.34, P18.35, P18.42, P18.44, P18.46, P18.48;
  - the keeper's bound on its own sentences (branch `p18/p18.51-the-keepers-own-bound`, not proven);
  - Java 25.0.5.1 for the Paper harness and the spikes, as the translator's image has it (a security update; test-only there);
  - a fleet-mc test on real time that failed once under memory pressure (`a_selection_behind_a_text_goes_out_after_the_wait_where_the_server_never_answers`);
  - fleet-integration's loopback cases share one test CA;
  - `docs/releasing.md` should say that `fuzz/Cargo.lock` and the spikes' lock files follow a moved dependency.
