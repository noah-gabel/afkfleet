# 0065. azalea's own log lines are counted, never written, and nothing is sent while a bot isn't in the game

- **Status:** Accepted. The user decided on 2026-12-25 which of a log audit's fixes come before the next release: "Fix before the release what could put private data into a log or hides a fault; the rest comes after." What that left open is decided here under ADR-0025 and marked "decided here". **On 2026-12-26 the user decided that the log checks stay strict, with no allowed `ERROR` line** (below, "The checks that read the agent's log").
- **Date:** 2026-12-26
- **Related:** Plan.md P18.33, P18.34; [ADR-0062](0062-a-packet-azalea-cant-read.md) (the packet reader's lines: a count, no content), which this makes the rule for all of azalea; [ADR-0014](0014-fleet-agent-conventions-and-phase-5-refinements.md) (the agent's log, its field names, the demo's checks); [ADR-0011](0011-fleet-mc-and-fleet-testkit-conventions-and-phase-3-refinements.md) (the agent's filter and azalea's cap); [ADR-0020](0020-bot-operations-and-phase-11-refinements.md) (U133, the 24-hour check's log rule); [ADR-0064](0064-azaleas-pin-at-the-shadow-colours-fix-and-ring.md) (the pin the audit read).

## Context
A read of azalea's source at the pin (ADR-0064) asked one question: which of its own log lines can carry text that isn't ours into the agent's log?

- **azalea's own `warn` and `error` lines can carry a server's text, a kick's text and the bot's own chat or command, of any length, and nothing bounds how many it writes.** The agent's filter let every azalea target through at `warn` and up, except the packet reader's (ADR-0062) and azalea-registry's warnings.
- **A list of the lines to hold back doesn't last.** Two of the lines the audit found were ones nobody had named, and a new pin can bring others.
- **The bot's own chat could be among them.** A proxy that moves a player to another of its servers puts the bot into the configuration state for a moment. fleet-mc's chat send asked only whether the session had joined, so a line or a command sent in that moment was handed to azalea, which wrote the whole packet into its log at `error` and sent nothing. The session reported the line as sent. A command with a password in it would have been in the log, against "chat content is logged only at `debug`".

The details of the audit stay with the user: they say how to make azalea misbehave, and reports to azalea are the user's to write.

## Decision

### The agent writes none of azalea's lines unless a directive names their target
- **Every target that starts with `azalea` is off in the agent's log,** at every level. A bare level (`info`, `debug`, `trace`) never lifts one. Only a directive of the operator's that names an azalea target lifts it, for that target and what's under it, to the directive's level: `azalea_client=warn`, or `azalea=warn` for all of it. The packet reader's and azalea-registry's own rules are gone: this one covers them. `azalea_auth` stays at `info` above everything, as before.
- **A directive with a span or a field lifts nothing** (decided here): a cap can't be held to a span, so lifting it for one would open the target everywhere.
- **What's held back is counted, from `warn` up** (azalea-registry's from `error` up: it warns of every tag a data pack adds, at every join). A layer beside the log's counts each line by its place: the target, the level and the line number of azalea's source. **It never looks at an event's fields,** so nothing a server sent is formatted, and never at the file's path, which is the build machine's. At most 256 places are counted on their own (decided here; azalea has far fewer), the rest together.
- **The log says it at `info`: "azalea wrote lines the log holds back",** with the place and the count since the last such line. A place's first line comes at once, the next no sooner than a minute later, so a server gets at most one line a minute for each place out of the agent, whatever it sends. A task beside the agent's work writes the lines, never the layer; what's left at the agent's end is written before "the agent stopped".
- **The startup warning** speaks for any named azalea target at any level: such a target can print what servers, players and the bot itself write, of any length and as often as a server makes them.
- **It holds at the next pin without a list.** A new line of azalea's is counted like the others. `docs/releasing.md` keeps one step for a bump: read the added `warn!`, `error!`, `println!` and `eprintln!` lines between the two pins, for the two things no filter stops: a line written straight to the terminal, and a crate of azalea's whose target doesn't start with `azalea`.

### What an operator loses, and still has
- **Gone at the default:** azalea's wording for a kick, a failed connect and its own warnings.
- **Still there, with the bot's name,** in fleet's own lines: a session's end with its reason and the kick's key, a failed connect by its class, the packets azalea couldn't read by name and count (ADR-0062), a panic. A kick's text is in fleet's log at `debug`, cleaned, and in the app.
- **To see azalea's own words,** an operator names the target, and gets the startup warning.

### Nothing is sent while the bot isn't in the game state
- **`actions::in_game` is the one guard** for every way fleet-mc makes azalea send a packet: chat (a line and a command, from the app, a mode and a script), a screen's actions (a click, a button, a trade, an item's name, a close, a sign's text), the barrier a batch of shift-clicks owes at its end, a drop from the hand, a swing, a respawn and the choice of a hotbar slot, beside the attack, the swap and the slot's name, which had it. Outside the state each is refused with `NotInWorld`, the refusal the runtime, a mode and a script know already, and nothing is handed to azalea.
- **Four ways don't ask the guard and send nothing there all the same:** closing a screen behind another, a batch's paced groups, mining and entering a minecart need components azalea takes off the bot together with the game state. That rests on azalea, not on the guard: an azalea bump reads them again (`connector/sending.rs` has the cases to add).
- **The respawn is the one exception to "in the step that sends"** (decided here): it is asked in the game state and sent in azalea's next frame, so one asked right before a configuration starts is dropped by azalea there. Its packet holds no text, azalea's line about it is only counted, and the runtime asks again.
- **Chat goes out in the job that takes it,** no longer in azalea's next frame, so "sent" means it was written to the connection in the game state.
- **A chat line first waits until the server has answered the bot's last close or click, a second at most** (decided here, 2026-12-26; `menu::reply_owed`, `actions::chat`, `REPLY_PATIENCE` in `connector/session.rs`).
  - **Why:** sending at once put a command directly behind the bot's own close or click, and Paper 26.4.1 ran the command before it answered the statistics request behind them (measured on an idle server: the click's real result came back in 1 of 40 tries, the command's screen stayed the bot's in 14 of 40). The command's screen then opened before the reply, so the bot closed it too, or the click was `replaced` ([ADR-0036](0036-scripted-modes.md), R1 and its amendments). The slow suite found it: `slow_screens_on_paper` failed 6 of 6 times. The frame chat used to wait had hidden the same race, by luck: P17.19's long run lost it when the server lagged.
  - **The wait is the caller's, never the host thread's.** The job answers "held" and sends nothing; the session waits for the reply and asks the job again, which makes every check anew, the game state included. One deadline bounds it, however many replies come.
  - **After a second the line goes out all the same:** a server that never answers a statistics request must not hold a bot's chat. ADR-0036's rules for a screen that opens before the reply apply then, as before.
  - **Plain chat waits as a command does,** and behind a click as behind a close: a plugin may answer either with a screen. A bot's lines keep their order because one task delivers them one after another, each with its own wait; a script's `on_stop` message goes past that queue, as before, so it and a line waiting for the same reply can go out in either order.
  - **Not protected:** a drop, an attack, a swap of the hands, a use or a sign's answer directly before a command. Nothing tells the bot when the server has read those. A drop kept its order in every try on an idle server; the others weren't measured. A command directly behind `hotbar.select` is Plan.md P18.36: see the amendment of 2026-12-27.
  - **What a script does after a line can reach the server before it** (found in the review, read from the code, not run). `chat.send` only queues the line, and the hook goes on. A line that waits for a reply is then behind whatever the hook did next: after `menu.close(); chat.send(…); hotbar.select(1)` the server can have slot 1 before the command. Before, the line was nearly always first. No example script has that order; the scripting guide says it, and P18.36 takes it with its own case, since naming the slot before a line that waited would name the later one. (Done for a selection: see the amendment of 2026-12-27.)
  - **A line that waits while a proxy moves the bot can go out on the new server** (inferred; for a mode's line since 2026-12-28 only if the bot has the slot there that the line is meant for; the harness has no proxy): the click that moves the bot may never be answered, the line waits its second, and if the bot is in the game again by then, it is sent there, with every check made anew. Before, it went to the old server. Plan.md P18.37 takes it.
- **A script's letting go of the use button sends nothing there and still answers `ok`** (decided here): an error would leave the runner's mark that something is held, and outside the game nothing is. A step mode's release is refused like the rest: it has no such mark, and its runner skips the step.
- **Choosing a hotbar slot outside the state ended the bot's thread before;** it is a refusal now.

### The checks that read the agent's log
- **No `ERROR` line is allowed any more** in the compose test's, the demo's and the 24-hour check's reading of the agent's log. They used to allow azalea's line for a connection that a restarting server resets. **Both allowances were the user's decisions** (ADR-0014, "Connection resets"; ADR-0020, U133). That line is only counted now, so there was nothing left to allow. **The user's decision (2026-12-26): "The log checks stay strict, with no allowed ERROR line."** It replaces both allowances. `expected_restart_errors` is gone from `deploy/dev/stack-checks.json`.
- **The compose test also refuses any line of azalea's at any level,** and wants the agent's count of them to be there.

### Left for after the release (the user's decision; Plan.md P18.34)
- **A bound and a rate limit on a target an operator names.** A named target is written as before this change, unbounded. It is the operator's choice, and the startup warning says what it brings.
- **The audit's other points.** Their details are with the user.
- **Lines of other crates** in the agent's build (Bevy's, for one) pass at the operator's level. They weren't read.

## Consequences
- **Easier:** no line of azalea's reaches the log by default, known or not, so a bump can't bring a new one in unseen. The bot's chat never reaches azalea's log. A line reported as sent was sent.
- **Harder:** looking for a fault in azalea's behaviour needs a named target and a restart. The count says where azalea wrote and how often, never what.
- **Watch:** the count line is at `info`: an agent whose filter is `warn` doesn't show it. No test moves a bot into the configuration state on a real server: the harness has no proxy (P18.29), so the guards are held by tests on the session's real App. On a server that never answers a statistics request, and after one reply lost for good (P18.37), every chat line after the bot's next close waits its own second until the bot reconnects or a proxy moves it (since 2026-12-28, below), so the fifth of a burst is up to five seconds late; such a server already leaves the bot without a screen (ADR-0036). A command a script sends before `menu.close()` in one hook still goes out after the close as a rule, and then waits for its reply: the line is delivered by a task of its own, which runs once the hook's runner waits (read from the code, not run).

## Alternatives considered
- **Holding back the lines by name:** the list the next pin outruns. Two were unknown until this audit.
- **A length bound on every azalea line:** a short line still carries a server's text and the bot's chat, and a bound doesn't stop many lines.
- **Leaving the default and warning operators:** the default is what every documented configuration runs.
- **Reporting the count from inside the layer:** a line written from inside a layer goes through every layer again, and on a bot's thread it would wait for the log's lock.
- **Only refusing chat outside the game:** every other packet fleet-mc triggers meets the same moment; one guard for all is the rule azalea's own senders follow.

## Amendment (2026-12-27, changed after its review on 2026-12-28): a line and the hotbar slot in the bot's hand (P18.36)
A server runs a command with the item it has in the bot's hand: `/ah sell` lists it. **The rule: the bot never sends a line with another item in the server's hand than the one the line is meant for, and where it can't be sure, it doesn't send and says so.** Two cases send without that proof, because no wrong item can be used in them: a server that keeps no hand at all, and empty slots (both below).

**The order the bot writes in proves nothing about a command.** Read in Paper's source at 26.4.1, and measured (`tests/minecraft/slot_and_line.rs` in the slow suite, 20 tries each, a command that records the item it ran with):
- **A command goes another way through the server than the packets around it.** The network thread hands it to the server's task queue; a slot's name goes into the packet queue. At the start of a tick Paper runs the waiting tasks first, so the command overtakes the slot's name in front of it. Between two ticks it takes a packet first, so a slot's name overtakes the command in front of *it*.
- **So writing the slot's name right before the line isn't enough,** and no wait of a tick is a proof:

| How many of 20 ran with the right item | As it was | The name written right before | With the server's word |
|---|---|---|---|
| Paper, idle: a selection, then the line | 0 | 20 | 20 |
| Paper, lagging (60 ms of work a tick): the same | 0 | 0 | 20 |
| Vanilla, idle: the same | 0 | 0 | 20 |
| Paper, idle: a close, the line, then another selection | 12 | 0 | 20 |
| Vanilla, idle: the same | 12 | 16 to 20 | 20 |
| Paper, busy (45 ms of work a tick): a line, then another selection | not run | 2 | 20 |

All twenty combinations of server, load and order: 400 of 400 with the server's word. On vanilla the line is an operator's `/data modify … from entity @s SelectedItem.id`: an ordinary player has no command there that reads the hand.

**What was decided** (`menu/line.rs`; decided here under ADR-0025):
- **A line behind a selection goes out once the server has said that it read the slot's name:** the reply to a statistics request behind the name, the same reply a click and a close wait for (ADR-0036, R1). The server answers in order. The gate counts the request (`ClickGate::ask`) and knows whether the slot's name was read (`Word::Slot`).
- **A line carries the slot it's meant for** (2026-12-28; `SessionHandle::send_chat`'s second argument). For a script it's the slot its hook selected last before the line, else the one the hook saw; for a step mode the same by its tick, which reads the bot's slot as a hook does. A line whose slot isn't the bot's present one isn't sent, however long it waited in a queue. So `send; select; send` delivers both lines, each with its own slot (0 of 10 wrong on Paper and on vanilla), and a later hook's selection can't put a queued line onto another item. A line a user typed is meant for no slot and goes out with the one the bot has.
  - **The slots are compared only once the fleet selected one in this session** (third round, 2026-12-28). A lobby's plugin that puts the bot on a slot of its own a moment after the join would otherwise cost a script its first line, though it never touched the hotbar. **The price:** a script that reads `hotbar.selected`, relies on it and never selects gets no protection.
  - **In this session, not in this world:** a line may wait in the bot's queue while a proxy moves the bot. After `hotbar.select(3)` in the last world, the line would go out with the slot the next server gives, which holds another item.
- **No word within `REPLY_PATIENCE` (a second): the line isn't sent.** The caller gets `SessionError::SlotUnconfirmed`, and the script's log says "the server didn't confirm the selected hotbar slot in time". A line for another slot than the bot's, because a plugin took the selection back or the bot selected another one since, is `SessionError::AnotherSlot`: "the bot was on another hotbar slot than the message was meant for". The agent's log has one `warn` a session. **Between the agent and the server both are today's `TimedOut`,** so the app shows a user's own line as it does a bot that didn't answer. A text of its own there needs the protocol, the API and the app, and is left open. A line that waited for a close or a click alone goes out after its second, as before.
- **A line with no selection of the fleet's before it costs nothing more than before.** Only what the fleet selected in this world counts: a bot that selected nothing never asks and never waits. **Once it has selected one, every line of that world waits until the server has answered once,** also one a user types minutes later. A slot the server read once needs no second word.
- **A server that keeps no hand for the bot holds no line** (2026-12-28; `Hand::has_none`). A login lobby has no inventory, answers no statistics request, and still has to get its `/login`, also after `farm` or a script selected a slot. A world counts as one when all three hold: its server named no held slot since the bot entered it; it answered no statistics request there; and a request of the bot's stayed open there for the whole second. Then the first line waits its second and goes out, and later ones go out at once and ask for nothing. A selection behind a line waits for nothing there either. One `info` line a session says so. It ends the moment the server names a held slot or answers a request, or sent a packet nobody could read that may have been one of the two, and with the world. A Paper or a vanilla server names the held slot when a bot joins, so it's never taken for such a lobby. Before that join's login the rule doesn't hold at all (below).
- **The user's decision (2026-12-28): where a server named a held slot but doesn't answer in time, a line is still sent when the old and the new slot are both empty,** because then no wrong item can be used. Empty is by the bot's own copy of its inventory, and only where that copy is sure of both. Otherwise the rule stays: no proof, no line. As built (decided here):
  - **Every slot the server may have by then has to be empty,** so also one the bot named between the two and the server may have read: the same reason holds for it.
  - **The copy isn't sure** of a slot the server hasn't told in this world, or that an open click predicts; nor of any slot while the server hasn't said that it read the bot's last drop, swap of the hands, click or close. A server that never answers never says it, so after one of these the rule sends nothing more in that world.
  - **Nor is it sure while a line of the bot's own may be unread, where the server has answered a request in this world before** (third round). `/kit`, a selection and `/ah sell` on a server that stands still: the slots read empty, and the server fills them before it runs the second command. A lobby that names a slot and never answers still takes a second `/login`, which is what this rule is for.
- **What the server may have is a set of slots, not one** (2026-12-28; fleet-core's `ServersHand`). The bot and the server each name the slot to the other, and the words may cross: the bot names 5, the server names 3 by itself before it reads that, and then has 5, while the bot took over 3. So every name counts until a reply behind the last one says that it was read, and a slot the server may have beside the bot's is named again.
- **A selection behind a line waits until the server has read the line,** a second at most, and then goes out all the same: a line that went out can't be taken back, and a selection has always been the bot's to make. In the session, texts and selections take turns in the order they were given (`McSession::select`). In the runtime, the lines and selections of one hook, or of one tick's steps, reach the session in their order (`chat/order.rs`), since a line gets there through another task.
  - **What that costs:** the hook's runner, or the step mode's tick, waits for the lines ahead of the selection: a second each at most, eleven for plain chat that waits for its signature. The script's timers and events wait as long. A stop, the session's end and a change of the mode end that wait (the last since 2026-12-28).
- **A line behind a selection that wasn't made isn't sent,** in the same hook or the same tick's steps.
- **A dead or a sleeping bot's word counts for nothing:** Paper takes no slot's name from either (`isImmobile`), says nothing of it, and answers the request all the same. The name is sent again once the bot lives, or is awake; a reply to a question from before that proves nothing. Measured in a bed on Paper: the server kept the old slot, and the line wasn't sent until the bot was up.

**The count of replies starts anew with each game** (2026-12-28; `ClickGate::starts_anew`; a part of P18.37). The gate counts requests and replies, so a reply that never comes leaves every later one a request behind: each click then ends `unanswered`, and each screen that opens after a close is closed again. A lobby that answers nothing would have done that to the server behind it. Now the count starts at zero when the server takes the bot out of the game to configure it anew, as a proxy does with every move of a client since 1.20.2. A click that still waits has its fate then, `replaced`.
- **Why no reply to an earlier request can still come:** the connection keeps its order, so what was answered came ahead of the `StartConfiguration` packet. Behind it nothing of a game can be written: a server speaks the configuration's protocol from then on (`switchToConfig` in Paper's source at 26.4.1), and a proxy lets go of the old server and drops what it still says. Velocity does so before it sends the packet. BungeeCord sends it first and disconnects the old server right after, in the same run, so nothing of the old server comes between the two.
- **It starts there and not at the next login:** the bot is in the next game a moment before it reads the login, and what it says by then the next server may read behind it.
- **A login without a configuration starts no new count.** A proxy that moves a client so (LimboAPI with `shouldRejoin` off) still leaves lost replies behind; that stays with P18.37.

**Between the configuration's end and the next login nothing is asked** (third round, 2026-12-28; `Hand::login_due`). azalea has the bot in the game again when it reads `FinishConfiguration`; the next server's login comes only once that server has placed the player: a round trip and a tick at best, seconds where it stalls at joins. Two things went wrong in that gap (read by the review, then shown by the session's tests):
- **A real server looked like a lobby that keeps no hand:** it hadn't named a slot yet, and a request stayed open for the second. The line went out without proof, and the server runs it with the slot it saved for the player.
- **Velocity drops what the bot sends there:** it passes a client's packets on only once the next server has the player. A lost request would have left every later reply of that game a request behind.

So the gap is a state of its own, from `StartConfiguration` to `Login`:
- **A line that needs the slot waits for the login,** which wakes it: then it asks, and goes out with the server's word. If its second is over before that, it isn't sent (`SlotUnconfirmed`). It gets no second of its own behind the login: a server could hold a line for good with one configuration after another.
- **What else could ask there:** a selection behind a line asks nothing and goes out after its second, or when the login lets it ask. A click, a close and a batch of moves need an open screen: the configuration ended the server's, and the bot's own inventory doesn't open before the login (`not_in_world`). So no request of afkfleet's leaves the bot in the gap.
- **What the bot said there stays unread over the login:** a slot's name, a line, and what it did with an item. azalea itself names slot 0 there whenever it named another one last. The server says which slot it saved, and then reads that 0. So the slot it says at the login is no proof while a name of the bot's own from the gap is unread, and a line behind a selection asks for one. Behind Velocity, which dropped the name, that costs the one question.
- **A login that comes into a running game,** without a configuration before it, keeps the same names and words unread.

**How many requests can stay unanswered:**

| | In a world that answers | In one that doesn't |
|---|---|---|
| A line behind a selection | none: one request, and one more after each reply that leaves the slot unproven | one for the first line; in a lobby none after that; where the server named a slot, one for each line that waits |
| A line that isn't sent | none | the same one: nothing is asked at the deadline any more |
| A selection within a second behind a line | none: one request | one; none in a lobby once it's known as one |
| Any of the three before the next login, behind a configuration | none: nothing is asked | none: nothing is asked |

**What a login lobby says** (read in each project's source on 2026-12-28, not run). None of the four names a held slot at a join, and none reads a statistics request, so the first rule frees all of them:

| Lobby | Names a held slot at a join | Answers a statistics request |
|---|---|---|
| NanoLimbo (`bed6f192`) | no: it has no such packet | no: keep-alive is all it reads in the game |
| LimboAPI, which LimboAuth uses (`168688dc`) | no | no: it counts the bytes of a packet it doesn't know, and kicks above a limit, a reason not to ask without end |
| LOOHP's Limbo (`252b4ef6`) | no; only where a plugin of its own sets or refuses a slot | no |
| PicoLimbo (`b29acb3a`) | no | no |

**A lobby that does name a slot and answers nothing** (LOOHP's with such a plugin, or one on a server that holds statistics back) isn't freed by the first rule. There a line goes out only where the slots are empty. What would free it: a script or a mode that sends its login before it selects a slot, since nothing waits then.

**What's left:**
- **An attack, a drop, a swap or a use behind a line that waits can still reach the server before it.** Nobody waits for the line there.
- **The reply behind a line says that the server *has* the command, not that it ran.** Paper can still split the two: at a tick's start it runs only the commands that came before that moment, and then takes every packet that waits, also one that just came in. A command and the request behind it that both arrive in that moment are taken apart, and the next slot's name overtakes the command if it comes before the tick is over. Read in Paper's source, never seen: 0 wrong in 1,000 tries. It needs a round trip shorter than the rest of the tick. A selection and then a line isn't touched by it.
- **A server tells the bot that it sleeps at the end of a tick,** so for a moment the bot doesn't know, and a reply counts that shouldn't. The slot stays wrong until the bot is up and names it again. Read, not seen.
- **What the server puts into an empty slot by itself,** such as an item the bot walks over, it says at the end of the tick. A line that goes out for empty slots can meet it.
- **A plugin that changes the item in the slot,** or answers a command some ticks later by reading the hand then, isn't covered: the bot proves the slot at the command, not what a plugin does afterwards.
- **The empty slots of a real server that stalls from its very first request on:** it has answered nothing in this world, so the bot can't tell it from a lobby that never answers, and an unread `/kit` doesn't hold the line behind it back.
- **The tick between reading and telling:** the server's word behind a drop, a swap or a close says that it read it. What it changed it tells at the end of the tick, so for that long the bot's copy can call a slot empty that isn't. And after a drop the copy is the bot's own arithmetic, with the gaps `menu/hand.rs` lists.
- **A mode's line isn't sent where the server itself changed the slot** between the hook, or the tick, and the line, once the fleet selected one in the session: it was meant for the slot the mode saw. That holds for plain chat too, and the next one goes out.
- **A line right after a death, on a server that needs more than a second to answer,** isn't sent if the fleet selected a slot in that world: the server makes the player anew, so the slot has to be proven again. `/back` is such a line.
- **A line while the bot sleeps or is dead** isn't sent either as long as its slot isn't proven, a user's own among them.
- **A line in the gap before a login can be refused where the login comes late,** also in a lobby a proxy moves the bot to: the lobby is known as one only after a request stayed open for a whole second there. The next line goes out.
- **A line from before a move that's meant for the slot the next server happens to give** goes out with that server's item, and with no proof of its own: nobody selected in that world.
- **The auction lister's ten seconds count from its hook,** not from the line's sending. If the bot's chat queue holds `/ah sell` back for that long, the lister looks before the potion is gone, and collects only in the next round.
- **A line a user types right behind a change of world** goes out with the slot the new one gives, as it always did.

**Alternatives considered:**
- **Writing the slot's name right before the line,** as for an attack: 0 of 20 on vanilla.
- **Waiting a tick or two:** the bot's tick isn't the server's, and a server that lags takes as long as it likes.
- **Sending after the wait all the same,** as behind a close: the wrong item listed is gone, and a line not sent can be sent again.
- **A name of its own for "not sent for the slot"** in the API: it would reach the agent's protocol, the API and the app, never the database, which keeps no reason. An older server would drop an agent's message with a value it doesn't know. Built up to the agent only (2026-12-28).
- **Sending after the wait wherever the server has never answered:** it would let a line through on a real server so slow that its first reply is still missing. That one named a held slot at the join, which is why the rule asks for both.
- **Waiting for a line across hooks,** so that a later selection can't overtake it: it could hold a script for eleven seconds. The slot that travels with the line gives the same safety and holds nothing.
