# Plan

One page: now, next, waiting for the maintainer, later. Only the first mate changes it, and no pull request has to. The plan as it was until 2026-12-31, with every task of Phases 0 to 19, is [archived](docs/archive/Plan-2026-12-31.md); the task numbers in code comments and older documents refer to it.

**A session that starts fresh reads:** `CLAUDE.md`, this page, `REVIEW.md`, then `gh pr list`. For Bedrock: [where each part stood](docs/archive/2026-12-31-bedrock-handover/README.md) and [ADR-0067](docs/adr/0067-bedrock-accounts-through-a-translator.md).

## Now
**The Bedrock early version** (ADR-0067): one Bedrock bot of the maintainer's own, AFK and `/sell`, through the real product; off by default, for an admin only, and only for servers the host's owner entered. Merged so far: part 0, the wire, the gate (C1) with its fuzz targets, the translator's image (A) and its plugin's login (B1), the sign-in in fleet-server with a bot's login for its agent (D), and an account's edition, its link and the app's screens (E1). **The live view runs beside it** wherever the two share no file; merged of it: the data form with the hidden blocks, the textures with their way onto the PC, and the pictures.

**The new interface is built beside both** since the evening of 2027-01-01, by [docs/design/build-plan.md](docs/design/build-plan.md): 75 pull requests, numbered there. Until its number 21 a release contains today's interface alone, which gets fixes only. Bedrock and the live view go first where they need the same files.

Each on a branch of its own:

| What | Branch | ADR |
|---|---|---|
| **Part B2, the play:** menus, moves and kicks through the translator; its trial holds the one container slot | `p18/p18.52-the-play` | 0075 |
| **Part G1's first:** the shared types of a Bedrock bot's session | `p18/p18.57-a-bedrock-bots-ends` | 0082 |
| **Live view, the reader** in fleet-mc with the test on Paper (#242), then the watch in fleet-runtime | `p18/p18.9-the-reader`, `p18/p18.9-the-watch` | 0080 |
| **Live view, the wire** (#248), after the reader | `p18/p18.9-the-wire` | 0081 |
| **Live view, fleet-client and the app's command,** built on the wire | `p18/p18.9-the-view-in-the-app` | 0081 |
| **The new interface, numbers 1 to 3:** the switch, the look, windows and motion | `p19/…` | 0083 |

**What the maintainer decided on 2027-01-01:**
- **The live view never shows what a player standing there couldn't see,** with or without anti-xray (ADR-0076, F10). **No release carries it before the test on Paper is green** in modes 1 and 2, with fake holes, and the first picture fits the budget.
- **The bot's eyes are the big picture by default, the map is the small one;** the rest of its room is D7, decided.
- **While somebody watches a bot's live view, its owner sees one quiet line on the bot's page,** for example "sam is watching" (ADR-0081).
- **The live view gets no card on today's bot page.** Its room is the new interface's number 11, right after 7, so that the maintainer can watch their bots early with `just dev-app`. The friends' test of the prototype brought no new points: nothing waits for it.
- **A click that a server doesn't answer is "not confirmed",** and is never repeated automatically, above all no purchase and no sale. The plugin never sends a command to make a server answer (ADR-0075).
- **The sign-in of a Bedrock account is checked:** the maintainer's run of 2027-01-01 passed (ADR-0072).
- **The server stores a fingerprint of a linked Bedrock account's player,** encrypted in the sealed record alone; it's never in a log or the app, and it's deleted with the account (ADR-0072).

## Next
**Bedrock,** in this order:
1. **Part G1,** a Bedrock bot's session on the agent, with F's one rule (a kicked Bedrock bot stops) and a transfer's address for the Owner and Admins. Five pull requests: the shared types alone, after the live view's reader, wire and watch; then fleet-mc beside fleet-agent; then the slow tests with the gate's cases beside the app and **H1** (the runbook's section). ADR-0082. No release between the third and a green fourth.
2. **The maintainer's check** with their own bot.

**The live view's way to the app** (P18.9; watching needs Manage), ADR-0081:
1. **The wire, alone,** after the reader; never beside G1's first.
2. **The server, the agent, and fleet-client with the app's command:** they share no file, two at a time.
3. **The whole way on Paper,** which switches it on. Its room, with the owner's quiet line, is the new interface's number 11.

**The new interface,** in the order of its plan, but:
- **Number 4,** the first one with shared types, waits until no other change to them is open: the wire (#248), G1's first, and the live view's command.
- **Number 5 needs 3 and 4;** 6, 7 and then 11 follow it.

**azalea's released 0.18.0 in place of our pinned commit:** a pull request of its own, not before 2027-01-07.

**Before the next release,** small ones: the runbook's two digests of 0.5.1's images (ADR-0074), and the notes say that going back to 0.5.1 needs the backup.

## Waiting for the maintainer
- **Before the first release that carries the translator:** make its new package on GitHub's registry public; decide on the library inside ViaProxy's jar that states no licence (#215's description).
- **After G1:** their one bot through the product onto a server that allows it: join, stand AFK, the sell menu; cross a quadrant once, and once by `/tpa`. Until they say so, nothing logs in to a real server (2026-12-29).
- **At their next link of a Java account:** which app Microsoft's page names. Until then the app names none (ADR-0018).

## Later
- **Before any friend gets Bedrock** (ADR-0067): C2 (a bound over all of an agent's gates; a relay's replies checked with the passwords the gate holds), F (the kicks), E2, G2 (**a must:** the agent remembers which server a bot had just joined when the translator died, and stops that server's bots after the second time; and the keeper ends a translator that hangs at its memory limit), H2. No takeover and no live view for a Bedrock bot in the first version.
- **After the early version, a small task:** the runbook's uninstall leaves Caddy's network and volume behind on a host that changed its proxy path.
- **P18.50,** a bot that hardly walks after some minecart rides: only after the early version, and first only the test that finds the cause.
- **The takeover** (P18.8; playing as a bot needs Manage), the rest of a server's HUD values (P18.11), the launchers (P18.12), the live view's later steps (P18.15 to P18.19), the backends that wait for the design track (P18.13, P18.22 to P18.26).
- **Small tasks noted along the way:**
  - the archived plan's open ones: P18.29, P18.31, P18.32, P18.34, P18.35, P18.42, P18.44, P18.46, P18.48;
  - the keeper's bound on its own sentences (branch `p18/p18.51-the-keepers-own-bound`, not proven);
  - Java 25.0.5.1 for the Paper harness and the spikes, as the translator's image has it (a security update; test-only there);
  - a fleet-mc test on real time that failed once under memory pressure (`a_selection_behind_a_text_goes_out_after_the_wait_where_the_server_never_answers`);
  - fleet-integration's loopback cases share one test CA;
  - `docs/releasing.md` should say that `fuzz/Cargo.lock` and the spikes' lock files follow a moved dependency;
  - before the second bot of one Microsoft account starts on the same server, the app warns (D8-1); the server has to tell it first (`docs/design/needs.md`);
  - uninstalling the app leaves its folder `textures` behind;
  - `Holds::too_much` in `fleet-fuzz` allows twice the entities while a viewer is behind, which the form no longer needs;
  - two `session_tokens` tests of fleet-server fail in a worktree on Windows: their database's path gets too long.
