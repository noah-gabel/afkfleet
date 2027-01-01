# 0082. How a Bedrock bot's session ends, and what the bot does then

- **Status:** Accepted. Types and rules alone: no agent starts a Bedrock session yet
- **Date:** 2027-01-01
- **Related:** P18.57; [ADR-0067](0067-bedrock-accounts-through-a-translator.md) (the plan: the one rule of its part F, and G1's shared types), [ADR-0071](0071-the-wire-for-bedrock-accounts.md) (the login for one connection), [ADR-0010](0010-fleet-core-conventions-and-phase-2-refinements.md) (the lifecycle), [ADR-0062](0062-a-packet-azalea-cant-read.md) (a newer reason beside what an older peer reads); [the translator's protocol](../../translator/protocol/README.md)

## Context
A Java bot takes an unknown kick for a passing fault and comes back. The maintainer wants a Bedrock bot to stop instead: after a ban, or while they play with the same account, it would knock every few minutes. A Bedrock server can also send a player on to another address, and the translator itself can refuse a server or not be there. fleet-mc and fleet-agent build the session next, side by side, and both need these types.

## Decisions
- **B1. What an end means is for the bot's rules to say, which know its edition** (`BotRules::classify`). For a Java bot nothing changes: not a reason, not a wait, not a byte on the wire.

| How a Bedrock bot's session ended | What the bot does |
|---|---|
| A ban, the whitelist, a wrong version; a second login or a listed conflict text; a session that hung; a rejected login | As a Java bot: it stops, pauses, counts the hangs, or asks once for a fresh login |
| The server is shutting down (`multiplayer.disconnect.server_shutdown`) | Three tries, each after 5 minutes, then it stops |
| Any other kick, one without a text or one that couldn't be read | It stops at the first: `Failed`, `kicked` |
| The server sent it to another address | The same. Nothing ever connects there |
| The translator knows the server as one that bans accounts that play through it | It stops before it joins: `Failed`, `server_bans_translators`. Each Reset asks the translator once more |
| The connection was lost, or the server couldn't be reached | It comes back after a backoff |
| The attempt ended on the bot's own machine (no translator, no host thread) | It comes back after a backoff, and this is no try at a server that's restarting |

- **B2. The three tries have a count of their own in the bot's state,** beside the unreadable kicks' and the hangs'. A try that doesn't get the bot online is used up, so a server that's still away counts. A fresh login belongs to the same try. Any other end after the bot was online, a session that lasted the stable period, and a person's start begin it again. A crash of the actor keeps it.
- **B3. A Bedrock bot waits 45 s at least** between two attempts of one run. Its server may hold the lost session for that long and would take the next login for somebody else's. Two cases are still open (Consequences). It has 30 s at least to join, since the translator asks the server on the way.
- **B4. Only the Owner and Admins see where a server sent a bot** (`ViewBotTransfer`), on the bot's page and in its events. Everybody else, the bot's own owner if they're a Member, reads a kick without a text, byte for byte. The address is the server's word: checked like a typed one, and in no `Debug` output and no log line, the agent's included, since that may run on a Member's PC: the log says that there was one.
- **B5. Every new value stands beside one that an older peer reads:** `kicked` and `server_bans_translators` beside the crash loop, a transfer beside a kick without a text, and the translator's two reasons beside "another network error", so nothing says that a bot was kicked where it never was.
- **B6. What a bot logs in with is either edition's** (`GrantedSession`) in the connector's port and the credentials' port. fleet-mc refuses a Bedrock login before it starts a thread, and the runtime a login of the other edition. `HandOver` and `Entrance` in fleet-mc are all that passes between the agent's way to the translator and the session that joins through it.
- **B7. `bot.name` is the gamertag,** or empty when nobody could read one (ADR-0071, W12): never the name the bot joins the translator with.
- **B8. What only Java can do reads `not_on_bedrock` in a script,** a refusal like any other: nothing was sent. fleet-mc's part of G1 decides which actions those are.
- **B9. A Bedrock bot has no live view** in the runtime as well, and its session is never asked for one.

## Consequences
- **Going back:** a server from before this takes the stored reasons `kicked` and `server_bans_translators` for a corrupt row. Going back needs the backup anyway ([ADR-0074](0074-an-accounts-edition-in-the-database.md)).
- **A server that kicks for a short while** ("full", "idle too long") keeps its Bedrock bot out until a person resets it. That's the maintainer's choice.
- **Open: two cases don't wait the 45 s yet,** when the agent itself died and starts again, and when a person stops the bot in its wait and starts it. The bot connects at once, its server may still hold the old session and answers "already logged in", and the bot pauses as if a human played, until somebody resumes it. An agent that died has also forgotten the tries of B2 and begins with the first. The agent's part of G1 closes all of this before any release carries a Bedrock bot.
- **Open: azalea's own lines can name a transfer's address.** It writes a kick whole, with what the translator put into it. The agent holds azalea's lines back, unless its operator names azalea in `[log] filter`. The agent's part of G1 closes that as well.
- **Which kick says that a server is restarting** is the plugin's to tell (ADR-0075, L11): only the key counts here, never words.

## Options not taken
- **Following a transfer:** the server would choose what the agent dials.
- **The unreadable kicks' count for the restarts as well:** they start again for other reasons, and a Java bot has the one and never the other.
- **New values in the wire's enums:** an older peer ends its stream at one it doesn't know.
