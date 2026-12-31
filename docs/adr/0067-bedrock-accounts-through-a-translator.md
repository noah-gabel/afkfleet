# 0067. Bedrock accounts through a translator: the plan

- **Status:** Accepted. The user asked for the plan on 2026-12-29 and gave their OK on 2026-12-30 ("You have my OK for ADR-0067, with these changes"), with a new order and an early version for themselves alone; both are worked in below. **Part 0 passed on 2026-12-30** (S7, "Part 0 of the plan"), so round 1 starts, as the user decided
- **Date:** 2026-12-29
- **Related:** Plan.md P18.10, P18.39, P18.40, P18.43, P18.45; [spike S7](../spikes/S7.md) (the verdict, the work packages, the two real logins) and [spike S2](../spikes/S2.md); [ADR-0018](0018-microsoft-accounts-and-vault-conventions-and-phase-9-refinements.md) (Microsoft accounts and the vault), [ADR-0019](0019-control-plane-conventions-and-phase-10-refinements.md) (the control plane; S46, S69), [ADR-0008](0008-azalea-integration.md) and [ADR-0013](0013-fleet-runtime-conventions-and-phase-4-refinements.md) (kicks and conflict texts), [ADR-0049](0049-the-paper-harness.md) (Java code built offline in a Dockerfile), [ADR-0060](0060-the-build-track-and-the-design-track.md) (the two tracks), [ADR-0066](0066-a-kick-in-a-proxys-words.md)

## Context
A Java bot can join a Bedrock server through ViaProxy's official release with a plugin of our own (S7: "partly"). Until 2026-12-29 no real server had taken that login. Then the user compared the real game's login with the translator's, five faults in the login's form were mended in the spike's plugin, and **two real logins worked** on a server whose team allows the bot: in the world, 120 of 120 seconds, no kick, the plugin's question answered every time, and the server's four-row sell menu took and gave back two stacks (S7, "Two real logins worked").

What exists today is throwaway code under `spikes/`: a rig, a plugin of about 2,000 lines of Java, a gate of 229 lines, a login tool only the user runs. Nothing of it ships, and no check builds it.

**The user's decisions this plan rests on:**
- "Bedrock is back for the big release." (2026-12-29)
- "The shipped version doesn't send \"afkfleet bot\" as the device name either. It keeps ViaBedrock's own, as in both good runs. The server's team allowed my bot, and I don't want its anticheat to trip over the name." (2026-12-29)
- "The app says at a Bedrock account that it's only for servers that allow bots." (2026-12-29)
- "So group A was what the server refused. Group B isn't needed: don't build it." (2026-12-29)
- "slot to slot, two clicks a stack, as a Bedrock client sends it. No groups." (2026-12-27)
- "Anvils, signs and button windows stay out of the first Bedrock version." (2026-12-27), again on 2026-12-29: "no anvils, no signs, no windows with buttons in the first version"
- "No more logins to a real server until I say so." (2026-12-29) So every check against a real server or a real account below is the user's, when they say so.
- "We build nothing whose purpose is to hide from anti-cheat." (2026-12-26) It stands for everything but the device's name, which the user decided as above; the app's sentence about servers that allow bots is what says it instead.

**The user's changes of 2026-12-30, with their OK:**
- "Bedrock is one of my most important features."
- "Priority: finish the first part of balance and stars (P18.11), then Bedrock comes before the takeover and the live view. Work on those only where they share no files with Bedrock."
- "Part 0 first. Let the spike's plugin drop the packet that ends the connection, then do the stay of several hours with animals around the bot. If it fails, stop and give me the alternatives. If it passes, go on without asking me again."
- "New milestone, an early version only for me: one Bedrock bot of mine, AFK and /sell, through the real product. Do the wire, A, B, D and the smallest possible share of E and G for it. Off by default, admin only, and only for servers I entered myself."
- "After that: C, F, the rest of E and G, and H. No friend gets Bedrock before C and F are done."
- "The early version must not weaken security: no Microsoft token on the agent, and the translator stays locked in its own network. If it can't be done safely without C, say so and tell me the smallest part of C it needs."
- "No takeover and no live view for Bedrock bots in the first version."
- "No login to a real server by a session. My own checks are due when you tell me."

## What the first version is
**A Bedrock account is added like a Java account** (Microsoft's own sign-in, the tokens in the vault), carries its edition everywhere, and its bot joins a Bedrock server through a translator that runs beside the agent.

| It does | It doesn't, and the app says so |
|---|---|
| Stand AFK, walk, mine, place, eat, chat and commands, respawn | Anvils, signs, forms and every window that isn't a chest |
| Chest menus with every click's fate proven, on a server built on Paper (with or without a Velocity proxy) | A menu that keeps its items on a server that doesn't answer the plugin's question (any server not built on Paper) |
| `shift_click_all`, sent slot to slot | A true shift-click, a right-click on one item, dragging |
| A ban, the whitelist, a restart and the owner's own login understood, by a closed list | Servers on ViaBedrock's own list of servers that ban; worlds through Xbox friends or Realms |
| The login made by fleet-server, one for each connection | Any promise about a server's anti-cheat. The app says a Bedrock account is only for servers that allow bots |

**Dropping items and minecarts are in the left column since part 0** (2026-12-30): both work in the rig. A drop from the hand needs a change in the plugin, without which it's lost and nothing tells the bot; in a cart the bot believes it's 0.35 blocks higher than it is, which the plugin takes off. A click on a block out of a cart wasn't tried.

**Not in the first version, by the user's decision of 2026-12-30:** the takeover and the live view for a Bedrock bot. S7 measured that both would mostly work, but the live view shows no entity's name and some wrong colours, and nobody tried a real Minecraft client. They'd be a part of their own after the first version.

## The parts
Each part is one group: tests first, a review by a reviewer that hasn't seen it, one pull request. **Each is a reason to stop:** if its measurement or its review says no, the next one doesn't start, and you get the alternatives.

| Part | What it builds | Changes | Shown by |
|---|---|---|---|
| **0. Measured first** | Nothing that ships. First the spike's plugin drops the packets a bot has no use for ("The warnings"). Then, in the rig: a stay of several hours, with animals, players' teams, sounds and changing texts round the bot; dropping items (a key press, and a click outside a menu); a minecart (mount, ride, dismount, and a kick while riding); the sell button of a menu that keeps its items, with the stacks counted on the server | `spikes/` only; S7.md | The numbers. The translator's memory and its warnings over the hours ("The warnings", below) |
| **A. The translator as a part of the product** | A third image beside the server's and the agent's: ViaProxy's official release, pinned by its checksum and at least 7 days old, with our plugin built in offline (as the Paper harness's plugin is, ADR-0049). Not root, read-only, no capabilities, a core limit of 1, a memory limit, a health check, a restart. A network that leads to the agent alone. Its output read through a list, never shown as it is, and its own log files off or bounded. A compose profile, so a host without Bedrock bots doesn't run it | `deploy/`, the release workflow, the image scan, the Stack workflow, the runbook, third-party notices | The image's own tests in its build; a stack test that starts it and finds no way out of its network; arm64 on a real arm64 runner |
| **B. The plugin** | The spike's plugin moved into the repository's own Java folder, with tests against the pinned jar. New: the socket that takes a login under a one-time key; a question that keeps each reply with its own question, forgets one it gave up on, and asks again later in the same world; a refused request taken back; a batch that ends, or puts the stack down, where a putting down is refused; the clicks a tick told by the agent; the kinds of packets a bot has no use for dropped before the translator reads them ("The warnings"; the server's sounds are, since part 0); **from part 0:** a drop from the hand and a click beside a menu sent by the plugin itself, and the 0.35 blocks of a minecart's height taken off. Out: the code for groups, and our device name (your decisions) | The Java folder alone | The rig's cases as tests of the image's build, each rule broken once to see a test notice |
| **C. The gate, in Rust** | In fleet-agent: the agent dials the Bedrock server for the translator. It asks the server itself over HTTPS with the certificate checked, checks every address in the answer against `private_targets`, limits how many addresses one answer may name, and opens one gate for one bot's one connection | fleet-agent; the threat model; a fuzz target for the server's answer | The rig's gate cases as slow tests: four planted addresses refused, a server that isn't allowed never dialled, an answer with thousands of addresses refused |
| **D. The login** | In fleet-server: the Bedrock steps of Microsoft's sign-in (the Xbox device key and token, PlayFab's login, the two Minecraft services), the new secrets in the vault, a new key pair for each connection, and the login handed to the bot's agent over gRPC. In the agent: the login passed to the plugin's socket under a one-time key, which goes out as the host name of the Java handshake and into no address and no log | fleet-server (`msauth`, the vault), fleet-proto, fleet-agent; ADR-0018, ADR-0019 | Fakes of every service, the coverage gates of `msauth` and the control plane, and **one check only you run**, with a real account |
| **E. An account's edition** | fleet-core's type, the API, a migration, the database's account check, the agent's hello (whether it has a translator), and minimal screens: "Java" or "Bedrock" on an account and its bot, the sentence that a Bedrock account is only for servers that allow bots, what the first version leaves out, and "stop the bot first" | fleet-core, fleet-api-types, fleet-server, the app, `docs/ui-contract.md`; Plan.md §1's non-goal goes | The usual tests of a route (401, 403/404, 422, 429, the authorization matrix), the app's tests and screenshots |
| **F. The kicks, and the stop before a bot meets its own player** | For a Bedrock bot an unknown kick is not a passing fault: the bot stops and asks. Only a closed list is tried again (a restart's words, the proxy's sentences). "Already logged in" pauses the bot as a second login does, and it never knocks again by itself, except in the half minute after its own translator died, which the agent remembers. ViaBedrock's list and an address that isn't allowed stop it as Failed | fleet-core (the classifier), fleet-runtime, fleet-agent; ADR-0008, ADR-0013 | The rig's kicks as slow tests, behind the proxy too; the owner's own Bedrock login while the bot is on, and the bot's start while the owner is on |
| **G. A Bedrock bot, end to end** | The agent starts a Bedrock bot's session through the translator, watches the translator (when it dies, all its bots are told and come back once; a connection the translator ends over a packet it can't read is joined anew, as any lost one), and scripts get honest answers for what Bedrock can't do: a window that isn't a chest, a right-click on one item, a drag. `docs/scripting.md` says what differs | fleet-agent, fleet-runtime, fleet-mc, the script reference | The rig in the slow tests: the server 50 and 150 ms away, a slow one, one that changes its distance, one that swaps the menu halfway, the hostile one; a sell script with every item counted |
| **H. Upkeep, and the release** | The steps for a new ViaProxy in `docs/releasing.md`; the comparison of the real game's login with ours as a kept tool that a check builds; the runbook, the guide for friends, README, the release's notes | Documents, CI | The whole rig is green on the new release, or the bump waits |

## The early version, only for the user
A milestone of its own, by the user's decision: **one Bedrock bot of theirs, AFK and `/sell`, through the real product.** Off by default, for an admin only, and only for servers the host's owner entered.

**It can't be done safely without a part of C.** A translator that's locked in its own network reaches no server at all: something has to dial for it. The only other way is to let its network out, and then the translator dials whatever a server's answer names (S7, "The address check"). So the early version needs the gate itself, and what can wait is only what many users add to it.

| Part | In the early version | After it, before any friend gets Bedrock |
|---|---|---|
| **The wire, A, B, D** | Whole | |
| **C** | **C1, one safe gate:** the agent dials for the translator, one gate for one bot's one connection. It asks the server itself (over HTTPS with the certificate checked, where the server speaks it), checks every address in the answer against `private_targets`, limits how many addresses one answer may name, and keeps the translator's own address out of the offer. With the fuzz target for the server's answer, the rig's gate cases as slow tests, and the threat model's rows | **C2, what many users add:** a bound on gates and sockets over all of an agent's bots; a second review with a friend's hostile server in mind; the list of servers goes (E2) |
| **E** | **E1:** the edition as a type in fleet-core, on the account (a migration) and in the API's answers. Bedrock is a switch in fleet-server's configuration, off by default. While it's on, an admin alone can link a Bedrock account, and a Bedrock bot's server must be on a list in that configuration, which only the host's owner can change. The agent's hello says whether it has a translator. In the app: the edition's label on an account and its bot, the choice at linking (admins only, hidden while Bedrock is off), and the sentence that a Bedrock account is only for servers that allow bots | **E2:** every user may link a Bedrock account; any server, guarded by C and F; "stop the bot first"; what the first version leaves out, said in the app; Plan.md §1's non-goal goes |
| **F** | **One rule of it (the user's yes, 2026-12-30):** a Bedrock bot that a server kicks stops and shows the kick's text. It never knocks again by itself. A connection that's lost without a kick is joined anew, as a Java bot's is. **One exception, if it costs little:** a kick that clearly says the server is restarting; the bot waits a few minutes and tries again, 3 times at most. Otherwise that's left to the rest of F | **The rest:** the closed list of kicks that are tried again, "already logged in" as a pause, the half minute after the agent's own translator died, with and without a proxy |
| **G** | **G1:** the agent starts a Bedrock bot's session through the translator, with the login under its one-time key. The `afk` mode and a sell script run; a slow test in the rig joins one Bedrock bot, lets it stand and sell, and counts every item | **G2:** the agent watches the translator and tells its bots when it dies; honest answers for a script that asks for what Bedrock can't do; `docs/scripting.md`; the rig's hard cases (a far, a slow, a changing and a hostile server) |
| **H** | **H1:** the runbook's section for turning the early version on | **H2:** the steps for a new ViaProxy, the kept comparison tool, the guide for friends, README, the release's notes |

**Why F's one rule is in the early version** (proposed by the build track; the user: "yes. A Bedrock bot that gets kicked stops and doesn't knock again by itself. If it costs little, make one exception: when the kick clearly says the server is restarting, it waits a few minutes and tries again, 3 times at most. Otherwise leave that to part F."): without it a kick is a passing fault, as for a Java bot. The user's bot would then knock at the server every few minutes, for as long as the user plays there with the same account, or after a ban. On a server whose team allowed the bot, that's the wrong thing to leave to chance. The rule is the base F builds on anyway, and it costs a few hours.

**What the early version doesn't weaken:**
- **No Microsoft token on the agent.** D is whole in it: fleet-server does every Microsoft step, and the agent gets one login for one connection ("The login through the vault").
- **The translator stays locked in its own network,** which leads to the agent alone (A), and the agent dials for it (C1).
- **Nobody but an admin reaches it,** and it's off until the host's owner turns it on and names the servers. A friend's account can't be a Bedrock account, and a friend's bot can't use a Bedrock account, until C2 and F are merged.

**The user's wishes for an account, answered for the design track on 2026-12-30** (none delays the early version):
- **One Microsoft account may be linked once as Java and once as Bedrock:** two accounts in the app, two bots, each counting towards the limit. A Bedrock account has its own identity (the Xbox ID), its own sign-in and its own tokens in the vault. A Java account linked today stays as it is, so part D touches nothing of an existing account. On a server that links a player's Java and Bedrock accounts, a person's two bots are the same player: the second to join puts the first off, and the app says so where the second account's bot gets its server.
- **The edition is chosen at linking** (E1). An account with no Xbox profile gets its own clear message. Whether the sign-in can tell an account that doesn't own Bedrock Edition is measured in D's check with a real account.
- **A Bedrock account's bot shows the drawn head.** No public address serves a Bedrock skin by the account's ID, and the bot joins with the translator's default skin anyway.
- **After the early version** (with G2): whether the server answers the plugin's question as a live fact (yes, no, not known yet), and the name the server shows for the bot, if the bot's own tab-list entry carries it (to be measured in the rig).

## What can run side by side
At most two coders at once, and only parts that share no files (the user's rules of 2026-12-28). **The order, by the user's decision of 2026-12-30:** P18.11's first part is finished first; then Bedrock comes before the takeover and the live view, which are worked on only in a gap and only where they share no files with Bedrock.

| Round | Coder 1 | Coder 2 | Needs the container slot |
|---|---|---|---|
| 0 | **0**, the measurements | P18.11's first part, to its end | 0 |
| 1 | **A**, then **B** (the plugin is built in the image) | **The wire**, then **D**, the login | A and B |
| 2 | **C1**, one safe gate | **E1**, the edition | C1 |
| 3 | **G1**, with F's one rule | **H1**; then a gap | G1 |
| | **The early version: the user's checks** | | |
| 4 | **F**, the kicks | **E2** | F |
| 5 | **G2** (the same files as F) | **C2**, then **H2** | G2, C2 |
| 6 | The user's checks, and the release | | |

**If part 0 fails, nothing of round 1 starts:** the user gets the alternatives. If it passes, round 1 starts without another question (their decision).

## An honest time for each
These are estimates, not promises. A "working day" is a day on which the coders run and the user is there to merge. What the numbers rest on: the last groups of this track took one to three coder rounds of half a day to a day each, plus a review and a pull request, and the two with network code and a proxy (P18.36, P18.37) took three and four rounds over about two days each.

| Part | Working days | Why not less |
|---|---|---|
| 0 | 1 to 2 | A run of several hours is several hours, and the slot is taken while it runs |
| The wire | 1 | Types alone, but two parts and the app build on them |
| A | 3 to 4 | A third image goes through the release workflow, the image scan and arm64 |
| B | 3 to 5 | The plugin replaces eleven packet handlers of ViaBedrock's through a private field; each rule needs its own case in the rig |
| D | 5 to 7 | Five services' steps with fakes, new secrets in the vault, and the 90 % coverage gate |
| C1 | 4 to 5 | New network code that decides which addresses a host dials: HTTPS, a limit, a relay for the game's own traffic, a fuzz target |
| E1 | 2 to 3 | Core, API, a migration, the agent's hello and a small part of the app |
| G1, with F's one rule | 3 to 4 | Everything meets here for the first time |
| H1 | half a day to 1 | |
| **The early version** | **23 to 32 coder days; side by side, 14 to 20 working days** | The path is 0, then A and B, then C1, then G1. The user's reviews, merges and their check with a real account after D come on top |
| F, the rest | 3 to 4 | Each kick needs a rig case, with and without a proxy |
| E2 | 2 to 3 | The routes' tests for everybody, the app's texts and screenshots |
| G2 | 3 to 4 | The slow tests grow by the rig's hard cases |
| C2 | 1 to 2 | A second review of code that guards a host |
| H2 | 2 | Documents, and one more job in CI |
| **After the early version** | **11 to 15 coder days; side by side, 6 to 8 working days** | G2 changes the same files as F, so it waits for it |
| **The whole** | **34 to 47 coder days; about 21 to 30 working days** | The two rows above give 20 to 28. One to two days come on top for the early version itself: three parts are split, so three more pull requests and reviews, and a release and the user's check stand in the middle |

**What can make it longer, most likely first:** a real account that must be linked again, or a step of Microsoft's that the fakes had wrong (D); a new Bedrock version in the middle (below); minecarts or drops that don't work over ViaBedrock (part 0, which is why it's first); arm64 on a real host far slower than hoped (A).

### With four coders
The user asked how much faster four coders would be, and what would hold them back.

**On paper, about a quarter to a third faster.** With four, round 1 is A, B, C1 and the wire with D at once, and E1 follows as soon as A's coder is free: the early version in about 10 to 14 working days instead of 14 to 20. Behind it nothing is gained: F and G2 change the same files and stay a chain of 6 to 8 days. The whole would be about 16 to 22 instead of 21 to 30.

**On the PC this is built on, four would be no faster than two, and likely slower.** What holds them back, the hardest first:
1. **Memory.** The PC has 32 GB. Two coders that build Rust leave 9 to 12 GB free, and the low-memory guard ended a coder's run three times in two days with two coders or fewer. Four builds at once fit only with fewer jobs each, and then each build is slower.
2. **One container run at a time.** 0, A, B, C1, G1, F and G2 all prove themselves in the rig. In round 1 three of four coders would wait for the same slot, and a rig beside Rust builds is the memory again.
3. **Disk.** A coder's worktree builds 20 to 45 GB. About 50 GB are free, CLAUDE.md allows three coders' worktrees at most, and a new one needs 40 GB free.
4. **Shared files.** D and E1 both change fleet-server and add a migration; C1, D's agent side and G1 all change fleet-agent; nearly every part touches Plan.md, the threat model or `docs/ui-contract.md`. More coders mean more merges of `main` into waiting branches, each with a CI run.
5. **The user's own steps.** Every part is a pull request the user reads and merges, D's check with a real account is on the path, and four coders hand their work in in bunches.
6. **Reviews.** Each part gets a reviewer in a worktree of its own, on top of the coders.
7. **The chain itself.** Part 0's hours, G1 behind everything else, and G2 behind F aren't shortened by any number of coders.

**What would help instead:** a third coder for parts that build no Rust and need no slot at that moment (the app's share of E1, H's documents). That saves perhaps two or three days on the early version. More than that needs more memory, or builds on another machine.

## The stay of several hours
The longest stays so far are half an hour in the rig and two minutes on a real server. In 21 quiet minutes the translator's memory went from 609 to 717 MiB; in the busy half hour of 2026-12-29 its heap didn't grow at all, and its log files did ("The warnings"). With animals round the bot the connection ended after one to two minutes, three times of three, until the plugin drops what causes it. Part 0 runs four hours standing still with menus between, and writes down the translator's memory every ten minutes, each kind of warning with its count, every event the bot got, and whether every menu was whole. **If memory keeps growing, the plan gets a part of its own for it before A** (a restart at a quiet moment is the plain way, and it costs every Bedrock bot on that host a rejoin).

## The warnings
The user's two real runs held back 258 and 504 lines of the translator in 120 seconds. The login tool counted such lines and showed none, since a line can carry a name, an address or a service's answer. **It now names each kind** (`spikes/s7-login/src/kinds.rs`): 88 names of our own for the 213 places where ViaBedrock (`a85ab109`) logs a warning or an error, matched by a line's fixed words and never by its changing part. Measured in the rig on 2026-12-29 (S7, "What the translator's warnings are"):

- **The user's 258 and 504 can't be named from the rig.** A visit like theirs in the rig's empty world had 11 or 12. Their next run would show the names.
- **Three kinds come by the hundred once something goes on, and all three are harmless:** a team that's added or removed, a floating text that changes, and a sound of the server's own. The translator drops each and keeps nothing.
- **Half an hour at 6 warnings a second** (the user's runs had 2.2 and 4.2): the bot stayed 1800 of 1800 seconds, the rate was steady, and Java's heap ended where it began (231 MB).
- **ViaProxy's own log files grow:** 2.7 MB in that half hour, in two files, one of which is never deleted. At a real server's rate that's 50 to 100 MB a day (worked out). In the container's memory it runs out after some days. **Part A turns them off or bounds them.**
- **One fault ends the whole connection: a packet the translator can't read.** It happened in the rig, in three visits of three, after one to two minutes each. The bot has to join anew. Which packet it is goes to the user alone, not into git, until its makers have mended it (our rule for a fault in someone else's project). **For the plan it means two things:** part B drops, before the translator reads them, the kinds of packets a bot has no use for (which ones is decided there, from the rig), and part G treats such an end as a lost connection and joins anew. Other packets can have a fault of the same sort, so both are needed.
- **21 of the 88 kinds mean that the bot misses something** a script might look at, if they come at all (read from the source; only the fault above was seen): an entity or an item of the server's own kind, a block Java hasn't, a menu that isn't opened or isn't closed, a line of chat. 62 are about looks and sounds, and for 5 it isn't known.

## The login through the vault
As S7 has it ("The login, without a Microsoft token on the agent"), unchanged:
- **fleet-server does every Microsoft step.** The refresh token, the Xbox and PlayFab tokens and the "Minecraft session" never leave it. They're stored through the vault, bound to the account as the Java tokens are.
  > **Changed by [ADR-0072](0072-a-bedrock-accounts-sign-in.md), L4** (the user's decision, 2026-12-30): only the refresh token and the device's identity are stored. Every other token stays in memory.
- **The agent gets one login for one connection:** the multiplayer token and the private key of a pair made for that connection. With both, someone could join a Bedrock server as that player until the token ends, and nothing more. That's the same kind of thing as the Java session token an agent gets today, so rule 6 ("agents never receive Microsoft tokens") holds; ADR-0018 gets the Bedrock steps and ADR-0019 the new message.
- **How long the token is good for isn't in any source we read.** Your check with a real account measures it. If it's long, the agent drops the login as soon as the bot is in the world.
- **Open until that check:** whether an account linked today is enough, or has to be linked once more for Bedrock.

## The stop before a bot meets its own player
A Bedrock server tells the bot nothing when its player tries to join: it turns the newcomer away. And when the player is on and the bot starts, the bot is the one turned away, with "already logged in". Today that reads as a passing fault, so the bot would knock for ever.
- **"Already logged in" pauses the bot,** as a second login pauses a Java bot. It never tries again by itself.
- **The one exception:** when the agent's own translator died, the server still holds the bot's old session for 20 to 32 seconds and answers with the same words. The agent remembers that its translator died and lets its bots come back once, within a minute.
- **The app says "stop the bot first"** at a Bedrock account, since the player can't get in while the bot is on.
- **Where the account is linked to a Java account** and the player comes in over Java, the bot is put off, reads a second login and stays away (measured in S7). A bot that starts puts such a player off, as a Java bot does today.

## What a new Bedrock version means, each time
- **A version with the same protocol costs nothing.** The game went from 1.26.70 to 1.26.71 between the user's runs, both with protocol 2259, and the login worked.
- **A version with a new protocol** works only once ViaBedrock speaks it. Until then it depends on the server: one that still takes the older version keeps its bots, and one that doesn't turns them away at the login. The app then says that the server runs another Bedrock version, as it does for Java.
- **Then, in this order:** a ViaProxy release with the new ViaBedrock, at least 7 days old; the whole rig against it; the plugin mended where ViaBedrock's insides moved (it uses 22 of its classes, and ViaBedrock calls itself "very early"); a release of ours, with the translator's new image. **Between a server's update and that release, Bedrock bots on that server are off.** That can be days or weeks, and it isn't in our hands.
- **The login's form can go out of date again,** as it had by 2026-12-28. The comparison that found it takes you about ten minutes with the real game and the listener. Part H keeps that tool where a check builds it.
- **ViaBedrock is leaving ViaProxy's own file:** its newest code is a plugin of its own (`20f32c54`, read on 2026-12-29), so the next ViaProxy release may no longer hold it. The translator's image then pins two files where it pinned one.
- **Our own Minecraft bump is tied to it too:** the bots' Java version and the servers' Bedrock version together decide which ViaProxy we can take, and there may be none for a while. `docs/releasing.md` gets this as a step of the bump.

## The checks only you run
None of these is run by a session, and none before you say so. Each is due when the build track tells you.
1. **After D:** the Bedrock steps with a real account (as `just test-ms-account` is for Java): does a linked account get a multiplayer token, how long is it good for.
2. **The early version, after G1:** your one bot through the product itself onto a server that allows it: join, stand AFK, the sell menu with its button. And, added by the user on 2026-12-31: **cross a quadrant once, and once by `/tpa`,** to see which kind of move the server uses for Bedrock players.
3. **After F and G2:** your own login while the bot is on, and the bot's start while you're on; a drop and a minecart, if part 0 says they work.
4. **Before the release for friends:** the stay of several hours on that server.

## The user's decisions of 2026-12-31
Given while the parts were built; each is taken into the part it names.
- **Part 0 counts as passed.** Part A turns the translator's log files off or bounds them (ADR-0070, A4a).
- **The sign-in (part D):** it signs in as the game's Android app, "stay with what's measured"; the Switch's is compared only if the user's check fails. It never creates a Bedrock player on an account; if there is none, the app says: "Open Minecraft Bedrock once with this account, then try again." If the user's check shows that an account that has played doesn't get through, the work stops. Less is stored than this ADR said: the refresh token and the device's identity alone go through the vault (ADR-0072).
- **A packet the translator can't read (part B):** for a closed list of kinds whose loss a bot survives, the packet is dropped instead of ending the connection. **They're counted by kind, and the count shows in the agent's log,** "so we notice if a server sends many of them".
- **A server that sends the bot elsewhere (parts B, G1, E):** only a real transfer to another address counts. It's handled like a kick: the bot stops with that reason and doesn't join again by itself. The app shows the admin alone that it was a transfer and which address it named. **A move behind the same proxy (quadrants, world borders, `/tpa`) must keep working:** the bot stays online and its script goes on, tested in the rig with the real plugin (a move while standing, by `/tpa`, and with a menu open). Following a transfer to an address on the list, with a new login for each, may come later; it isn't built now and mustn't be made impossible.
- **A question the plugin holds back while a menu keeps the bot's items (part B)** is asked as soon as the menu is closed; until then a script is told "not confirmed", never "ok".
- **A hostile server and the translator:** fine for the early version, with only the user's servers and their bot. **The translator's memory limit must hold: if it runs out, only the translator dies, never the agent, the Java bots or the host,** proven by a test (ADR-0070, A4). **Before any friend gets Bedrock it's a must, in C2 and G2: the agent remembers which server a bot had just joined when the translator died, and stops that server's bots after the second time.**
- **A third coder** may build beside the two where it shares no files and needs no container.
- **P18.50** (the walk after a minecart ride) comes only after the early version, and first only the test that finds the cause.
- **Their answers to four open questions,** later that day:
  - **The edition's label** stands on every account: "Bedrock" and "Java" both.
  - **A real transfer** is shown, with the address it named, to the Owner and Admins; Members don't see it. This replaces "the admin alone" above.
  - **A translator that hangs at its memory limit** is ended by the keeper itself in part G2, not sooner.
  - **What the runbook's uninstall leaves behind** on a host that changed its proxy path is a small task after the early version.

## Consequences
- **A third image and a second language.** Java comes into what ships, for the plugin alone, built offline in the image's Dockerfile. A host with a Bedrock bot needs about 740 MiB more for one bot and 900 MiB for ten (S7, measured on amd64).
- **We depend on ViaProxy and ViaBedrock for good,** on their release rhythm and on insides they don't promise to keep. Both are GPL-3.0, as afkfleet is.
- **The device's name is ViaBedrock's own,** a made-up mainboard, by your decision. Nothing in the login says that a bot joins. What says it is the app's sentence at a Bedrock account, and the server's own rules.
- **The five faults of the login's form are ours to carry** until ViaProxy and ViaBedrock have them mended. Reporting them there is yours to decide and to do; the facts are in S7.
- **`just test-slow` grows by the rig.** By how much is measured in A and G, and it may need a job of its own in CI.

- **The early version ships switched off.** It reaches a host with a release like everything else, so its code is in every install; the switch, the admin's role and the list of servers are what keep it to the host's owner until C2 and F are merged.

## Options not taken
- **The early version without a gate,** with the translator's network opened to the internet: a server's answer could then point the host at its own private network (S7), and the user ruled it out.
- **Group B of the login's comparison** (saying what's true of the bot in more claims): not needed for the server to take the login, by the two runs, and you decided against it.
- **The batch in groups:** faster, and it leaves a mark no player leaves. Not built, by your decision.
- **A Bedrock library in Rust (acacia):** no translator and 700 MiB less, but a second Minecraft library beside azalea, pre-release, and built to look like a vanilla client. Plan B only, as you said.
- **The translator inside the agent's image:** one image less, but a Java runtime in every agent, and a translator that dies would take the agent's own process limits with it.
