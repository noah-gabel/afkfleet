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
  - **Not protected:** a drop, an attack, a swap of the hands, a use or a sign's answer directly before a command. Nothing tells the bot when the server has read those. A drop kept its order in every try on an idle server; the others weren't measured. A command directly behind `hotbar.select` is Plan.md P18.36.
  - **What a script does after a line can reach the server before it** (found in the review, read from the code, not run). `chat.send` only queues the line, and the hook goes on. A line that waits for a reply is then behind whatever the hook did next: after `menu.close(); chat.send(…); hotbar.select(1)` the server can have slot 1 before the command. Before, the line was nearly always first. No example script has that order; the scripting guide says it, and P18.36 takes it with its own case, since naming the slot before a line that waited would name the later one.
  - **A line that waits while a proxy moves the bot can go out on the new server** (inferred; the harness has no proxy): the click that moves the bot may never be answered, the line waits its second, and if the bot is in the game again by then, it is sent there, with every check made anew. Before, it went to the old server. Plan.md P18.37 takes it.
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
- **Watch:** the count line is at `info`: an agent whose filter is `warn` doesn't show it. No test moves a bot into the configuration state on a real server: the harness has no proxy (P18.29), so the guards are held by tests on the session's real App. On a server that never answers a statistics request, and after one reply lost for good (P18.37), every chat line after the bot's next close waits its own second until the bot reconnects, so the fifth of a burst is up to five seconds late; such a server already leaves the bot without a screen (ADR-0036). A command a script sends before `menu.close()` in one hook still goes out after the close as a rule, and then waits for its reply: the line is delivered by a task of its own, which runs once the hook's runner waits (read from the code, not run).

## Alternatives considered
- **Holding back the lines by name:** the list the next pin outruns. Two were unknown until this audit.
- **A length bound on every azalea line:** a short line still carries a server's text and the bot's chat, and a bound doesn't stop many lines.
- **Leaving the default and warning operators:** the default is what every documented configuration runs.
- **Reporting the count from inside the layer:** a line written from inside a layer goes through every layer again, and on a bot's thread it would wait for the log's lock.
- **Only refusing chat outside the game:** every other packet fleet-mc triggers meets the same moment; one guard for all is the rule azalea's own senders follow.
