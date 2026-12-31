# The Bedrock early version: where each part stood on 2026-12-31

The way of working changed that day: no more coder sessions in panes with briefs and reports. What those sessions had planned, started or left unfinished is kept here, so that whoever goes on doesn't start from nothing. The plan itself is [ADR-0067](../../adr/0067-bedrock-accounts-through-a-translator.md); its table "The early version" says what each part is.

**The early version:** one Bedrock bot of the maintainer's own, AFK and `/sell`, through the real product. Off by default, for an admin only, and only for servers the host's owner entered.

## The parts

| Part | State | Where |
|---|---|---|
| **0, measured first** | Passed and merged (#210) | `docs/spikes/S7.md`, "Part 0 of the plan" |
| **The wire** | Merged (#211) | ADR-0071 |
| **A, the translator's image** | Pull request #215, reviewed, green before `main` was merged in | ADR-0070 (on that branch); [what was left unfinished](part-a-handover.md) |
| **B, the plugin** | **Planned, nothing built.** Two pull requests: B1 the login (socket, failing closed, the protocol with the agent and the gate), B2 the play | [The plan](part-b-plan.md), [the answers to its questions](part-b-answers.md) |
| **C1, the gate** | Merged (#214, both halves) | ADR-0073. **Still owed:** its two fuzz targets (the bodies are in `crates/fleet-agent/tests/gate/bodies.rs`) and the rig's gate cases as slow tests, which need A and B1 |
| **D, the login in fleet-server** | First half (the sign-in) is pull request #212, reviewed twice, green, **waiting for the maintainer's check with a real account** (`just test-ms-account-bedrock`). Second half not started | ADR-0072 (on that branch); [what the second half inherits](part-d-second-half.md) |
| **E1, an account's edition** | **Planned; the first of three pull requests begun** on the branch `p18/p18.56-an-accounts-edition` (two whole commits, one work-in-progress commit that isn't green) | [The plan](part-e1-plan.md), [the answers to its questions](part-e1-answers.md), [notes collected for it](part-e1-notes.md), [where the work stopped](part-e1-handover.md) |
| **G1, a Bedrock bot's session** | Not started. Needs A, B1, C1, D and E1's first two pull requests | ADR-0073, "What G1 gets"; the lists for G1 in the plans above |
| **F's one rule, H1** | Not started | ADR-0067 |

## Branches that hold unmerged work
- `p18/p18.51-the-translators-image`: part A (#215).
- `p18/p18.51-the-keepers-own-bound`: one work-in-progress commit on top of part A, **not proven**: the keeper says each sentence that a line of Java's can set off once for each start. Its own tests pass on Windows; the image's build, the stack test and the full check never ran on it. See [part A's handover](part-a-handover.md).
- `p18/p18.54-the-bedrock-login`: part D's first half (#212).
- `p18/p18.56-an-accounts-edition`: part E1's first pull request, begun. **Its last commit isn't green and holds a throwaway schema's query files and a table rebuild that is for a test only:** read [the handover](part-e1-handover.md) before building on it.

## The maintainer's decisions that the parts still to build rest on
They are in ADR-0067, in the section "The user's decisions of 2026-12-31" (on part A's branch until #215 is merged), and in the answers files here. In short:
- The sign-in names the game's Android app; it never creates a Bedrock player; an account without one is told "Open Minecraft Bedrock once with this account, then try again."
- A packet the translator can't read, of a closed list of kinds, is dropped and counted by kind, and the count shows in the agent's log.
- Only a real transfer to another address counts as one: the bot stops like after a kick, and the admin alone sees that it was a transfer and which address it named. A move behind the same proxy must keep working, tested in the rig.
- A question the plugin holds back is asked as soon as the menu is closed; until then a script is told "not confirmed".
- The translator's memory limit must hold (proven in part A). Before any friend gets Bedrock, in C2 and G2: the agent remembers which server a bot had just joined when the translator died, and stops that server's bots after the second time.
- No friend gets Bedrock before C and F are done. No takeover and no live view for a Bedrock bot in the first version.

## The checks only the maintainer runs
1. **Now due:** `just test-ms-account-bedrock` on #212's branch, before its merge.
2. **After G1:** their one bot through the product onto a server that allows it: join, stand AFK, the sell menu; cross a quadrant once, and once by `/tpa`.
3. After F and G2, and before the release for friends: as ADR-0067 lists them.
