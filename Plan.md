# Plan

One page: now, next, waiting for the maintainer, later. Only the first mate changes it, and no pull request has to. The plan as it was until 2026-12-31, with every task of Phases 0 to 19, is [archived](docs/archive/Plan-2026-12-31.md); the task numbers in code comments and older documents refer to it.

**A session that starts fresh reads:** `CLAUDE.md`, this page, `REVIEW.md`, then `gh pr list`. For Bedrock: [where each part stood](docs/archive/2026-12-31-bedrock-handover/README.md) and [ADR-0067](docs/adr/0067-bedrock-accounts-through-a-translator.md).

## Now
**1. The repository made lighter, in five small pull requests** (the maintainer's order of 2026-12-31):
- `CLAUDE.md` under 200 lines (#216).
- `REVIEW.md` (#217).
- This page: `Plan.md` as one page, the old file archived, `docs/README.md` pointing to folders (#218).
- CI's Windows tests in three parts, under the one required check `test (windows-latest)` (#219).
- `just quick`, and the slow tests on pull requests that touch fleet-mc, the Paper harness or container files (#220). Once #215 is merged too, `translator/**` joins its paths, or its script test fails.

When all five are merged, tell the maintainer: they start a fresh session then.

**2. The Bedrock early version** (ADR-0067): one Bedrock bot of the maintainer's own, AFK and `/sell`, through the real product; off by default, for an admin only, and only for servers the host's owner entered. Merged so far: part 0, the wire, the gate (C1, both halves), and **the sign-in in fleet-server** (part D, first half; ADR-0072; the maintainer's check with a real account passed on 2026-12-31). Open:
- **#215, the translator's image** (part A; ADR-0070): reviewed; its stack and chaos jobs have to be green before the merge.

## Next
In this order, once the five are merged:
1. **Part E1's first pull request, alone, since it's a migration:** the database and the rule that a Bedrock bot goes only to an agent with a translator. Begun on `p18/p18.56-an-accounts-edition`; read [where it stopped](docs/archive/2026-12-31-bedrock-handover/part-e1-handover.md) first. Then its second (the configuration, the route, the flow) and third (the app).
2. **Part B, the plugin,** from [its plan](docs/archive/2026-12-31-bedrock-handover/part-b-plan.md): B1 the login, then B2 the play. It needs #215 merged.
3. **Part D's second half** (the vault's record, the token service, the grant): [what it inherits](docs/archive/2026-12-31-bedrock-handover/part-d-second-half.md).
4. **The gate's two leftovers** (ADR-0073): its fuzz targets (the bodies are in `crates/fleet-agent/tests/gate/bodies.rs`), and the rig's gate cases as slow tests, once A and B1 are merged.
5. **Part G1** (a Bedrock bot's session on the agent, with F's one rule: a kicked Bedrock bot stops), then **H1** (the runbook's section for turning the early version on). Then the maintainer's check with their own bot.
6. **The live view, beside Bedrock** where it shares no files (archived plan, P18.9; plain boxes first; watching it needs Manage).
7. **azalea's released 0.18.0 in place of our pinned commit:** a pull request of its own, not before 2027-01-07.

## Waiting for the maintainer
- **Merges:** the five (#216 to #220), and #215 once its checks are green.
- **Before the first release that carries the translator:** make its new package on GitHub's registry public; decide on the library inside ViaProxy's jar that states no licence (#215's description).
- **Questions put to them, each with what was assumed meanwhile:**
  - The edition's label: on Bedrock accounts only (assumed), or "Java" on every Java account too?
  - Who sees that a bot was sent to another address, and which: the Owner alone (assumed), or Admins too?
  - A translator that hangs at its memory limit: the keeper ends it itself in part G2 (assumed), or sooner?
  - The runbook's uninstall leaves Caddy's network and volume behind on a host that changed its proxy path: a small task of its own after the early version (assumed)?
- **After G1:** their one bot through the product onto a server that allows it: join, stand AFK, the sell menu; cross a quadrant once, and once by `/tpa`.

## Later
- **Before any friend gets Bedrock** (ADR-0067): C2 (a bound over all of an agent's gates; a relay's replies checked with the passwords the gate holds), F (the kicks), E2, G2 (**a must:** the agent remembers which server a bot had just joined when the translator died, and stops that server's bots after the second time), H2. No takeover and no live view for a Bedrock bot in the first version.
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
