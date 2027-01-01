# 0062. A packet azalea can't read: the screen is unsure, a kick waits, and the log counts

- **Status:** Accepted. The user decided what the bot does on 2026-12-23 (their words are below); what that left open is decided here under ADR-0025 and marked "decided here"
- **Date:** 2026-12-23
- **Related:** Plan.md P18.3; [ADR-0055](0055-minecraft-26-3-and-where-azalea-comes-from.md) (azalea's pin, and no fork or patch of it); [ADR-0036](0036-scripted-modes.md) (R1, one click in flight and its barrier), [ADR-0050](0050-menus-in-fleet-core.md), [ADR-0051](0051-menus-in-fleet-mc.md) (the click gate and what feeds it), [ADR-0058](0058-a-batch-of-shift-clicks-is-one-action.md); [ADR-0010](0010-fleet-core-conventions-and-phase-2-refinements.md), [ADR-0013](0013-fleet-runtime-conventions-and-phase-4-refinements.md) (the classifier, the bot's states, its backoff); [ADR-0014](0014-fleet-agent-conventions-and-phase-5-refinements.md) (the agent's log and metrics)

> Note (2026-12-26; Plan.md P18.33, [ADR-0065](0065-azaleas-own-log-lines-are-counted-and-nothing-is-sent-outside-the-game.md)): a count without content is the rule for all of azalea's own lines now. The agent's filter has no rule of its own for the packet reader's target any more; the count per packet name described here stays as it is.

## Context
azalea, at the commit this project pins, can't read every text a server may send: some of the newer styles are beyond it. **It then drops the whole packet the text came in,** writes one line to the log, and goes on with the next packet. Nothing else in the client hears of it. A spike of the build track found it on a public server (P18.3), whose sidebar alone was 896 such packets in three minutes. Two of the losses matter:

- **A page of a menu that is dropped leaves the page before it on the bot's screen.** The bot's script goes on reading that page, and nothing told it, or the click gate, that the server had shown another.
- **A kick that is dropped looks like a connection that just closed.** The classifier gets neither its key nor its text, so a ban or a login from elsewhere counted as a passing fault, and the bot came back.

azalea's own fix for a part of it is too young for this project's seven days, and brings questions of its own. The bots need a guard whatever azalea reads: the next style it doesn't know is only a Minecraft release away.

## The user's decisions (2026-12-23)
> Option 1, own small PR, test first, with these limits:
> 1. Only packets that change the open screen, the cursor or the inventory make the screen unsure, or an unreadable packet whose name isn't known. Never team, score, chat or tab list packets: my HUD run had 896 unreadable team packets in 180 seconds, so otherwise no bot could click there at all. Add a test for exactly that.
> 2. The screen is sure again after a new opening, or after a complete content packet for the same screen that could be read. If the opening itself was lost, only a new opening counts.
> 3. A kick that couldn't be read must not stop the bot for good, or a styled "server is restarting" message would keep every bot offline. It waits 5 minutes before reconnecting, and stops after 3 such kicks in a row. The app shows "Kicked, the reason couldn't be read". A readable duplicate login still stops it at once.
> 4. azalea's error line for these packets passes our log filter, about 5 lines a second per bot there. Replace it with a count per packet name, at most once a minute, without any content.
>
> Existing scripts must keep working: a refused click is a normal refusal with its own reason.

Option 1 was: fleet-mc notices azalea's report of a packet it couldn't read and marks the open screen as unsure, so no click goes out until the screen is opened anew, and the script hears why; the same signal keeps a bot whose kick couldn't be read from reconnecting blindly.

## Decisions

### U1. fleet-mc listens to azalea's own line, where it's written (decided here)
The log line is azalea's only report: no event, no component, no counter, no hook (its reader, `read_packets`, was read at the pinned commit). So the line is the signal, taken so that a log's settings and other bots can't touch it (`fleet-mc`'s `unread` module):

- **Around azalea's reader, and only there,** the App's own thread has a `tracing` subscriber of fleet-mc's as its default. It notes the reader's lines and hands everything else on to the subscriber that was there before.
- **The right bot:** an App runs one session on a host thread of its own (ADR-0008), and its reader reads that session's connection alone. The listener belongs to the App, and nothing is shared with another bot's.
- **Whatever the log's level or filter:** the listener asks for the lines itself. A `[log]` that silences azalea, or a process without any subscriber, changes nothing.
- **Only the packet's name is kept,** a literal of azalea's own source, with how often and its place among the packets that were read. The line's text can quote what a server sent, so no more of it is formatted than the name needs.
- **Bounded:** a count for each name, and 256 places a frame. Past that every packet counts at both ends of the frame, which can only make the bot more careful.
- **A line it doesn't know counts as an unreadable packet without a name,** so an azalea that rewords its line makes the bots more careful, never less.

**How sure it is.** The tests run azalea's own reader on real bytes, so a bump that moves or rewords the line fails them. It would miss a packet that azalea dropped without a word, or read as something else without an error, and no listener could hear either. No packet dropped without a word is known at this pin. **One case of the second kind differs between the builds:** azalea checks for bytes left over behind a packet only in a build with debug assertions, and the release profile has none. So a packet that reads as something shorter than what the server sent is a line and a lost packet in the tests, and is taken as read in the shipped agent, as it was before this guard. Every unreadable text that was found ends in an error, which both builds report; no text is known that reads short.

### U2. The screen is unsure (the user's 1 and 2)
- **fleet-core's `ClickGate` decides,** as it does on every other fact about a screen; fleet-mc tells it what was lost, in the packets' order. While the screen is unsure no click, button, trade, batch or anvil name goes out. A close does.
- **The list is one constant,** `CHANGES` in `menu/lost.rs`, with what each packet takes with it. An *opening* is lost with a screen's opening, a mount's, a sign editor's, a close, a login, a respawn, and a packet without a name, which may have been any of them. *Content* is lost with a whole content, a slot, a container's data, the cursor, an inventory slot and a merchant's trades. A test holds the list against everything `menu::read_packets` reads.
- **Sure again:** after lost content, by the next opening or the next whole content of the open screen (with no screen open, of the bot's own inventory). After a lost opening, by the server's next opening alone: the gate remembers which of the two it was, and the graver one wins. **A packet's name doesn't say which window it was for,** so a whole content of the open screen also ends the doubt that a lost slot of the bot's own inventory left, the off hand's included, which no screen but the bot's own shows. This is the user's second rule to the letter; a script that then opens its own inventory may click a slot the bot never read.
- **What doesn't cure it** (decided here): the bot's own inventory opening, which no server sent; and an opening that comes before the server's answer to the bot's own close, which is closed too and never the bot's (ADR-0036, R1).
- **An action already sent** gets its one fate as ever. Its correction can't be judged any more, so it reads `unclear`. A batch still being paced ends with its barrier, as at every end of a screen (ADR-0058, S5).
- **What a script hears:** the refusal `screen_unsure`. The refusals about which screen it is and about an action still in flight come before it, so a script reads those as it did; the click guard's come after it, since what it compares may be a page that's gone. It's a value where every reason is one: a script that doesn't name it goes on as with any other refusal. It adds no name to the API, so the API's level stays (decided here). Nothing of it crosses to the server but the text of a log line. Its way on is `menu.close()` and opening the screen anew.

### U3. A kick whose reason couldn't be read (the user's 3)
- **What counts as one:** the connection closes within 10 s after a disconnect packet of the login, the configuration or the game that couldn't be read (decided here). Any better-known end wins: a kick that was read, a refused login, a crash, a timeout. A packet without a name before a close isn't one: it may have been anything.
- **A class of its own in the classifier,** `KickUnread`: 5 minutes' wait, and the third in a row fails the bot with a reason of its own, which holds it until someone resets it. `fleet_core::bot::transition` decides both; the actor carries them out. An open circuit breaker may hold a bot for longer, never shorter.
- **The numbers are constants** in fleet-core (`UnreadKicks::WAIT`, `UnreadKicks::MOST`), not settings.
- **"In a row" (decided here):** the count goes on until a session *lasted the stable period* (5 minutes unless set), which is what this project calls a successful session everywhere else, or ended in any other way, or someone started the bot. **A join alone doesn't start it again:** a human who logs in with the bot's account while it plays gets it kicked *after* it joined, every time, so a count that ended at the join would never reach three, and the bot would kick that human every five minutes for good.
- **Where it lives:** in the bot's running states, so nothing but `transition` changes it. It survives a crash of the bot's actor. It doesn't survive a restart of the agent: the bot then starts at none, so a kick is never counted twice, and a bot that failed stays failed, since the server keeps that state (ADR-0019). A standalone agent forgets such a stop at its restart, as it forgets every other one.
- **Everything the classifier knew stays as it was:** a readable duplicate login pauses the bot at once, also in the middle of such a row.

### U4. The new reason between releases (decided here)
- **The wire carries it as a flag beside the reason an older release knows:** "crash loop" for the failed bot, "connection closed" for the session's end. An older agent or server reads those, so a bot that failed stays stopped with it, and the text alone is less exact. A new enum value would have made an older agent end its stream over a state it can't read.
- **A flag beside any other reason is refused,** as every contradiction on this wire is.
- **The server's database keeps the new name,** `kick_unread`, as it keeps every reason: it's what the app shows for a bot whose agent is away, and what a bot is restored from. **A server of 0.4.1 can't read it.** Taken back to that release, it answers its bots list with an error for everyone who may see such a bot, until the bot's agent connects and reports it anew. So going back has one step more: reset every bot that shows "Kicked, the reason couldn't be read" first, as bots are switched off a mode an older release can't read. The runbook says so. Storing a name the older server knows was the other way; it would have lost the reason whenever the agent is away, which is when a person looks.
- **Over the API** both are the new value `kick_unread`. The app of this release shows "Kicked, the reason couldn't be read"; an older one shows the bare value, as for every reason it doesn't know.

### U5. The log (the user's 4)
- **The agent's filter lets no line of azalea's packet reader through,** at any level, unless a `[log] filter` directive names that target (`azalea_client::plugins::connection`) without a span. It's held as azalea-registry's is (ADR-0055), and the directive brings the lines back for a search.
- **What goes with them:** that target's few other lines: the read error of a connection that was reset, which the session's end says already and is the only one an operator met; an error when the bot's chat key couldn't be sent; and a warning that the chat key isn't there yet.
- **In their place one line of fleet-mc's for each packet name:** the bot, the name, how many since the bot's last report. The first loss is said at once, then at most once a minute for a bot, across its sessions, so that one that reconnects again and again writes no more.
- **At `info` (decided here).** `warn` is a fault to look into, and on a server with a styled sidebar this comes every minute, for good. `debug` would hide it where someone wonders why a script reads `screen_unsure`.
- **A counter,** `afkfleet_mc_unread_packets_total`, for the agent as a whole and without labels.

## Consequences
- A script on a page the bot couldn't read stops clicking and hears why. A script that only ever waits for the next page on such a menu waits for good: the reference says so, and how to give up.
- **On a server whose menus themselves hold such texts, a bot can't trade at all** until azalea reads them. That is the point: a refused click costs time, a click on another page can cost money.
- A bot kicked by a restarting server with a styled message comes back after 5 minutes, where it took seconds.
- An azalea bump reads the tests of `unread.rs`, `menu/lost.rs` and `events/kick.rs` first, beside the pins.

**What stays lost, and isn't guarded:**
- **What the packet said.** A script never sees the page, the chat line or the sidebar.
- **Chat a script waits for.** A line that couldn't be read never reaches a chat pattern, so a window for a reply runs out as if no reply had come.
- **Signs, titles, boss bars, the sidebar:** a bot shows and reads what came before.
- **What a kick was.** Up to two more joins may follow one that meant a ban or a login from elsewhere, five minutes apart.
- **A click that was already on its way** when the unreadable page came. No client can take that back; its fate reads `unclear`.
- **What was seen before the packet came.** Between the server's sending and the bot's reading lies the network, as ever.
- **A resource pack's prompt.** A bot never answers one it couldn't read, so a server that waits for the answer never lets it in: the bot just doesn't join.
- **A server that never closes the connection after an unreadable kick.** The session ends as it did before, by the liveness timeout, and counts as that end.
- **A disconnect packet lost without its name.** It isn't counted as a kick (U3): the bot comes back as after a closed connection.
- **A packet that reads short in the shipped build** (U1).

## Alternatives considered
- **A fork of azalea or a patch on it:** refused by ADR-0055, and it would fix the texts known today, not the next ones.
- **Waiting for azalea's fix:** it doesn't cover every text that was found, and the losses stay for the next one.
- **Reading the frames beside azalea,** to know each packet for certain: a second reader of the whole protocol, on every packet a bot gets.
- **Listening through the agent's own log layer:** then the log's level would decide what a bot knows, and every bot's lines would go through one place.
- **Every unreadable packet makes the screen unsure:** on a server with a styled sidebar no bot could click (the user's first limit).
- **An unreadable kick as a passing fault** (as it was) fights a human who logged in; **as a duplicate login** it keeps every bot offline after a restart with a styled message (the user's third limit).
