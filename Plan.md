# Plan

One page: now, next, waiting for the maintainer, later. Only the first mate changes it, and no pull request has to. The plan as it was until 2026-12-31, with every task of Phases 0 to 19, is [archived](docs/archive/Plan-2026-12-31.md); the task numbers in code comments and older documents refer to it.

**A session that starts fresh reads:** `CLAUDE.md`, this page, `REVIEW.md`, then `gh pr list`. For Bedrock: [where each part stood](docs/archive/2026-12-31-bedrock-handover/README.md) and [ADR-0067](docs/adr/0067-bedrock-accounts-through-a-translator.md).

## Now
**The Bedrock early version** (ADR-0067): one Bedrock bot of the maintainer's own, AFK and `/sell`, through the real product; off by default, for an admin only, and only for servers the host's owner entered. Merged so far: part 0, the wire, the gate (C1) with its fuzz targets, the sign-in in fleet-server (part D, first half), the translator's image (part A), and an account's edition in the database (E1's first). **The live view runs beside it** wherever the two share no file; merged of it: the data form and the textures' crate.

Side by side since 2027-01-01, each on a branch of its own from `main`:

| What | Branch | ADR |
|---|---|---|
| **Part B1:** the plugin's login, in its review's fixes; it holds the one container slot | `p18/p18.52-the-translators-plugin` | 0075 |
| **Part E1, second pull request:** the configuration, the route, the flow | `p18/p18.56-linking-a-bedrock-account` | 0074 |
| **Live view, hidden blocks** in the form (below) | `p18/p18.9-hidden-blocks` | 0076 |
| **Live view, the renderer** in `packages/ui`: the bot's eyes and the map | `p18/p18.9-renderer` | 0078 |
| **Live view, the textures on the PC:** finding the jar, the download on a click; and the fuzz targets for the form and the jar | `p18/p18.9-textures-on-the-pc` | 0079 |

The plans for E1, B and D: [the Bedrock handover](docs/archive/2026-12-31-bedrock-handover/README.md).

**The maintainer's two decisions of 2027-01-01 on the live view:**
- **The view never shows what a player standing there couldn't see,** with or without anti-xray. A block that no open side shows travels as one "hidden" mark, not by its name; when a block beside it goes, the newly open ones are told at once; a closed hole inside rock doesn't count as open. It's tested on the Paper server with anti-xray in modes 1 and 2, with fake holes, and the first picture fits the budget. The script reference says that blocks inside rock can be fake. **No release carries the form before all of that is green.** The mark and its rule come first; the test on Paper comes with the reader, which is the first to read a real world.
- **In the app, the bot's eyes are the big picture by default and the map is the small one.**

## Next
**Bedrock,** in this order:
1. **Part D's second half** ([what it inherits](docs/archive/2026-12-31-bedrock-handover/part-d-second-half.md)) beside E1's second, as soon as the scripted sign-in for the tests is there. Then E1's third (the app; the edition stands on every account, "Java" too).
2. **B2, the play,** after B1; then the rig's gate cases as slow tests.
3. **Part G1** (a Bedrock bot's session on the agent, with F's one rule: a kicked Bedrock bot stops; a transfer's address for the Owner and Admins), then **H1** (the runbook's section for turning the early version on). Then the maintainer's check with their own bot.

**The live view** (archived plan, P18.9; plain boxes first; watching it needs Manage):
1. **The reader** in fleet-mc and fleet-runtime, after the hidden blocks, with the test on Paper.
2. **The way to the app** (fleet-proto, the agent's lane, the server's own socket, fleet-client, the Tauri channel): after the hidden blocks and after E1's second, since both change fleet-server.
3. **Its room on the bot's page:** after the design track's D7 is decided.

**azalea's released 0.18.0 in place of our pinned commit:** a pull request of its own, not before 2027-01-07.

## Waiting for the maintainer
- **D7** (the design track): the rest of the live view's room and playing as a bot. Decided already: the bot's eyes big, the map small. Nothing else of the live view waits for it.
- **Before the first release that carries the translator:** make its new package on GitHub's registry public; decide on the library inside ViaProxy's jar that states no licence (#215's description).
- **After G1:** their one bot through the product onto a server that allows it: join, stand AFK, the sell menu; cross a quadrant once, and once by `/tpa`.

## Later
- **Before any friend gets Bedrock** (ADR-0067): C2 (a bound over all of an agent's gates; a relay's replies checked with the passwords the gate holds), F (the kicks), E2, G2 (**a must:** the agent remembers which server a bot had just joined when the translator died, and stops that server's bots after the second time; and the keeper ends a translator that hangs at its memory limit), H2. No takeover and no live view for a Bedrock bot in the first version.
- **At the next release:** the runbook's two digests of 0.5.1's images (ADR-0074); the notes say that going back to 0.5.1 needs the backup.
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
