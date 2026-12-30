# 0069. A bot whose session hangs for the third time within an hour stops

- **Status:** Accepted. The user ordered the task on 2026-12-30 and set its two main rules themselves (U1 to U3 below); what that left open is decided here under ADR-0025
- **Date:** 2026-12-30
- **Related:** Plan.md P18.49, §6 row 6 and row 8; [ADR-0008](0008-azalea-integration.md) (§5, the watchdog and the abandoned threads), [ADR-0013](0013-fleet-runtime-conventions-and-phase-4-refinements.md) (the actor and its watchdog), [ADR-0019](0019-control-plane-conventions-and-phase-10-refinements.md) (the managed agent and its files), [ADR-0027](0027-certificate-renewal-and-phase-13-refinements.md) (how the agent replaces a file), [ADR-0062](0062-a-packet-azalea-cant-read.md) (the unread kicks' count, which this follows)

## Context
The watchdog gives up a session whose game ticks have stopped, and the bot connects again. Nothing ended that: a bot could hang and connect again without end. A session that can't be stopped leaves its thread behind, and at three such threads the agent exits and starts again, which interrupts every bot on it.

**The user's rules (2026-12-30):**
- **U1.** "The bot stops with a clear reason in the app, and I can reset it."
- **U2.** "Count only hung sessions (no tick, WatchdogTimeout). Never count a frozen server or a dead link (LivenessTimeout). Otherwise three lag spikes in an hour stop healthy bots."
- **U3.** "The agent exits at max_abandoned_threads (default 3), counted over all its bots. If several bots hang together, it restarts before any bot reaches its third hang, and a count in memory is lost. So the rule must also hold across an agent restart. Choose how, and prove it with tests: one bot that keeps hanging, and several bots that hang at the same moment."

## Decisions

### H1. The third hang within an hour fails the bot
With `FailReason::ConnectionHung` (`connection_hung` on the wire and in the API). `transition()` alone decides. The numbers are constants in fleet-core (`Hangs::MOST`, `Hangs::WINDOW`), as the unread kicks' are, not settings.

- **The bot's running states carry the times of its last hangs,** not a count with a window's start: "the third within an hour" is then exact, also across two windows. A hang counts while it's at most an hour old.
- **Only a deliberate start begins without the earlier ones:** Start after a stop, Reset, Resume. A stable session doesn't, nor does a kick, a lost connection, a backoff or an actor's restart. A server chooses when a session hangs and what happens between two hangs, so nothing it does may begin the count anew.
- Hangs and unreadable kicks are counted apart. The third hang isn't a failure for the breaker: the bot stops anyway.
- **In the app:** "Stopped responding several times within an hour: Reset to try again". The existing Reset and Start are the way back; there's no new button and no new route.

### H2. A hang is a session whose own ticks stopped
For the watchdog's timeout (`WatchdogTimeout`, 30 s by default). The tick is stamped by the App's own game tick on the session's thread, whatever the server does, also between two worlds and in the configuration state.

**Before this, the tick was stamped only while the bot was in a world,** so a bot kept between two worlds for 30 s looked hung. It no longer does.

### H3. Only the time a session ticked counts against its server
- **A server is silent** when the session ticked on for the packet timeout without a packet.
- **A bot is in no world for good** when the session ticked on for the watchdog's timeout outside any (a third stamp: when the session last ticked with the bot in a world).

Both are passing faults (`LivenessTimeout`) and never count (U2). A session that stopped ticking says nothing about its server: it ticks again, or it's a hang. So it doesn't matter which of the two timeouts is shorter, and the agent's configuration needs no rule between them.

**The review found why this is needed:** a hung thread stops both stamps, and the packet's is usually the older one. Judged by the look's own time, such a session read as a silent server first, was never counted, and still left its thread behind.

### H4. The watchdog judges a session as of the moment its look was due
After a machine stood still the stamps are old though no session hung. The late look ends nothing, and the next one, a second later, decides. A look isn't skipped for being late: it's also late when the bot's own task was busy, and a hung session must still be found.

### H5. A session that hasn't joined by the connect timeout plus the watchdog's timeout hung too
The connect timeout runs on the session's own thread, so a session that's merely slow, or whose server never answers, ends itself 30 s earlier, as a passing fault. One that passes the bot's own deadline didn't even run its own, and is given up, noted and counted like any other hang. Before this, such a bot stayed connecting until a person acted.

### H6. A managed agent keeps when its bots' last sessions hung
In `<cert_file>.hangs.json`, on the data volume it already writes its certificate to: up to three times for each bot, the one that stopped it included, and nothing else. No migration, no new message on the wire, no setting.

- **A bot's actor notes a hang before it reports it or acts on it,** and waits at most two seconds for the write. So the agent's exit at its limit of abandoned threads comes after the note (U3).
- A write is whole or absent: a temporary file, synced, renamed, as the certificate's renewal does it.
- A file that's missing, unreadable, too large or of an unknown form is one warning and no hangs. The agent starts all the same.

### H7. Whether noted hangs stop a bot is worked out where the bot starts
As of then: three within the last hour, and the server hasn't said otherwise, and the bot starts failed. With fewer it goes on from those. **What the server says of a bot goes first,** so once it has heard of the failure, the bot stays failed until a reset.

A note never says "stopped": such a word has no age, and an old one would fail a bot that has run well since (the review's finding).

### H8. The times are the host's wall clock
In UTC, in milliseconds. Within a run the clock is the start's wall clock plus the run's own monotonic time, so a jump during a run changes nothing. A run puts the last one's notes right as it starts, and writes them so: what's over is dropped, and a time in the future becomes now.

## Consequences
- A bot that keeps hanging uses at most three sessions an hour, then waits for a person.
- **Bots that hang together still end their agent at its limit of abandoned threads,** and the agent's other bots lose their connection for that moment. What changes is that each bot keeps its count, so they stop at their third hang instead of ending the agent again and again.
- A hung session is given up at most a second after its timeout; after a standstill, at most a second after its end; before it joined, at most a second after the 60 s of the defaults. A server that falls silent is found at most a second later than before.
- **A standalone agent counts only while it runs.** It has no data folder and gives its bots new IDs at each start. U3 holds for managed agents, which is what the product's hosts run.
- A bot that failed and whose server never heard of it stays failed as long as its agent runs. If the agent starts again after the oldest of the three hangs is an hour old, the bot connects again.
- A note that couldn't be written, a reset's too, is wrong for an hour at most. So is a clock that was set back.
- A hang the watchdog hadn't given up yet when the agent died isn't counted. Counting every unclean end instead would stop healthy bots.
- A bot moved to another agent starts there without hangs.
- After a standstill a session has one second to tick again. A machine that's still too slow for that, or that stands still twice in a row with no tick between, counts a hang for each online bot.
- A managed agent's shutdown can take two seconds more: the shutdown timeout plus 8 s. The compose files' 20 s still hold the 10 s default.
- `afkfleet_watchdog_trips_total` has a third kind, `world`.
- **An older server can't read the new reason,** as with `kick_unread` (ADR-0062): the server is updated before the agents, and before going back to an older server such bots are reset or stopped. An older app shows the bare value `connection_hung`.

## Rejected
- **The server stores the count:** a hang is lost when the agent dies before it reports, and it needs a wire change and a migration.
- **The server counts what agents report:** the same loss, and a second place that decides.
- **Every unclean end of an agent counts as a hang:** it would stop healthy bots.
- **A count with the window's start:** it can miss three hangs within an hour that lie across two windows.
- **A note that says "stopped":** it has no age.
- **Skipping a look that comes late:** a hung session could be kept without end.
- **A packet stall only while the last tick is a few seconds old:** a hang that starts in those seconds before the packet timeout is over would still pass for a silent server.
- **A rule between the two timeouts in the agent's configuration:** H3 makes it needless.
- **A reason of its own for a bot kept in no world:** it would change the wire, the API and the app for a case nobody has seen. The metric tells it apart.

## What was run
- **The two cases U3 asks for** (`loopback/kept_hanging.rs`), with the real server, the real stream, the real managed agent's run with its exit, and the real file; the hung session is the fake connector's, the watchdog waits 2 s, and the next process is the agent's next run from the same files:
  - one bot hangs once in each of three runs of its agent, the third time with the agent killed before the server could hear; the next run reports `connection_hung` and never connects the bot; after a Reset it's online;
  - four bots, three hang at once each time, and the agent exits at its limit three times; each stops at its own third hang.
- Both run with the two timeouts equal, as by default, and each session hangs after its last packet: with H3's rule taken out, both fail.
- A silent server three times within the hour stops nothing; mixed with hangs, only the hangs count; a machine that stood still for 30 s, 45 s and 5 h ends no session; a session that hangs before it joined is counted; a bot kept in no world is brought back without a count.
