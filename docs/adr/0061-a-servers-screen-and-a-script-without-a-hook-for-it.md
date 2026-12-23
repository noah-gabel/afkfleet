# 0061. A server's screen and a script without a hook for it: however late it's heard, the screen is closed and the button is down

- **Status:** Accepted
- **Date:** 2026-12-23
- **Related:** [ADR-0036](0036-scripted-modes.md) (M8, a screen lets go of everything); [ADR-0043](0043-the-script-runner-and-hooks-on-the-async-workers.md) (one due thing a turn, the feed); [ADR-0051](0051-menus-in-fleet-mc.md) (C2, how fleet-mc bounds a screen's events); [ADR-0052](0052-menus-in-scripts-and-the-time-of-day.md) (G5, and its note of 2026-12-23, which owes a press that came too soon)

## Context
A script that holds a button from `on_join` and does nothing else is the commonest farm there is. It has no `on_menu_open`, and at level 1 it can't have one. When a server opens a screen, the session below lets go of every key and button, and no hook of the script's hears of it. So the engine gets over the screen for the script: it closes it and presses again what was held (ADR-0052, G5).

That rested on the runner reading the opening while the screen is still open, after `on_join`, with the session answering. Each of these broke it, for good and without a word in the log:

| | What happened | What was left |
|---|---|---|
| N1 | The screen was open when `on_join` ran; its opening was read after | The hook's own press was refused as `screen_open`. The screen was closed later, with nothing to press again: the button stayed up |
| N2 | The opening came right behind the join | The runner forgets what waits when it starts reading, this opening too: the screen stayed open |
| N3 | The session was too busy to say what the bot sees when the opening was read | The opening was skipped like any hook's: the screen stayed open |
| N4 | The screen was gone again by the time the runner looked | With no screen to close, nothing was pressed again: the button stayed up |
| N5 | The screen opened and closed before the runner read either | The feed dropped both: the button was up, and the script believed it held it |

A server that shows its rules at a join, a daily reward or a notice of a restart does any of them.

## Decision
**For a script without `on_menu_open`, whatever its level, an opening is one let-go, whenever and however it's heard: a server's screen that's open is closed, and what the script held when it opened is pressed again.** A script that defines `on_menu_open` handles its screens itself, and nothing here touches it.

### 1. An opening whose screen is gone still lets go and presses again (N4)
The session let go when the screen opened, whether it's still there or not. What was held is pressed again past the same limiter, leash and guards as ever; a press that comes too soon is owed (ADR-0052, G5).

**Each opening counts once.** `Instance::screen_opened` takes the screen's `ScreenId`, whose `opening` a session counts up from 1. The instance remembers the last one it got over, heard or closed by the engine itself; that one's opening, and any before it, is no news when it's heard later: what is down by then went down after it. A join starts the count again, as the session does.

**An opening heard late is a let-go only of what was down when that screen opened; what went down after it is untouched.** An opening can be heard long after its screen is gone, and a hook may have pressed since: at a join, a respawn or a world change, where the runner waits for the bot's placement while openings wait in the feed; behind a snapshot that was on its way; while an opening is kept (3). Taking such a press for let go, as this did at first, pressed it twice, and left a short `hold_for` down in the session for good, with the script reading it as up. So each press carries its place among the openings:
- The feed keeps the last opening whose screen is known to be gone, from every `MenuClosed` the actor hands it, read or not, and from the session's own answer to a close. The runner reads it right before it sends a press, and tells the instance once the session took it (`Instance::went_down`). That press went down after that opening and every one before it, so none of them lets go of it.
- A screen that's still open when its opening is heard needs none of this: everything is up, whenever it went down, since nothing goes down behind a screen.
- **What nobody can order is settled by a release.** The news that a screen is gone may cross a press on its way. Such a press counts as one before the opening, so it's pressed again; if it isn't at once (too soon, a `hold_for` with under 50 ms left, the leash or a guard), the input is released as well. Once the session has taken that release, it holds nothing the script believes is up. **One it doesn't take is skipped,** as every action of a script's is that the session is too busy for or doesn't answer in time, and nobody tries it again: then the input can stay down with the script reading it as up (Consequences).

**The bot's own inventory is a let-go the script asked for, so nothing is pressed after it,** gone or not. That let-go is known when the session answers `inventory.open()` (`Instance::inventory_opened`), not only from the opening: a server's screen right behind it may take that opening's place, in the feed or where it was kept, and what the script held before it asked would be pressed again after the server's.

**A screen is a server's by its kind, never by its window's number.** A server may number a screen of its own 0, as the bot's inventory is: neither azalea nor fleet-mc refuses that, and it reaches the engine as a chest. So every rule here asks for the kind (`turn/screens.rs`, `is_servers`), and the runner asks the instance whose close it was (`Instance::closed_for_it`). A screen that's gone has no kind any more and needs none, since the own inventory's let-go is known already.

### 2. No hook runs behind a server's screen (N1, N2)
**If the moment a hook is about to run in shows a server's screen, the engine closes it first, in the same turn,** and presses again what was held. The hook sees no screen (`menu.open` is `false`), its hands are free, and it may open the inventory itself. That holds for every hook, `on_stop` too, where nothing is pressed any more. An event the script has no hook for closes the screen as well: a farm that sets everything up in another hook is met by a screen at its join like any other.

**So an opening that's forgotten can't matter.** `ScriptInbox::start` clears what waits when a runner starts reading, because at a mode change it belongs to the script before. For a session's first runner that takes an opening right behind the join with it, when the actor reads both events before the runner's task runs. The join's own snapshot is taken after that, shows the screen if it's still open, and nothing was held before the join.

### 3. An opening the runner couldn't act on is kept and told again (N3)
The runner keeps the opening and tells it again after 250 ms (`BUSY`), as it does with a due wake: a session that doesn't answer is asked four times a second, never in a loop, and it's one due thing of its turn. At most one is kept. A later opening takes its place, and a respawn and a world change drop it: their hooks hold what they want there.

**A close the session didn't take is the same case.** A close is refused only when that screen isn't open any more (`no_menu`, `screen_changed`), and then nothing is left to do: a screen in its place has an opening of its own. But a session can fail to take one: it's too busy, or doesn't answer in time. The instance then hears that the screen isn't closed (`Instance::not_closed`), and its opening is kept and told again. A press the session fails meanwhile isn't struck off what the script holds, so it's pressed again with the rest. The runner logs it as a session's failure.

**The script's log never says anything of a close the script didn't ask for, however the session answered it:** too busy, too late or refused. A server decides how often one comes too late, by closing or replacing its screens while the engine's close is on its way, so a line for each would let it fill the log. The agent's own log has a late one at `debug`. A close of the script's own (`menu.close()`) that's refused is a line as ever, and so is the one at the script's end that the session didn't take: nobody tries that one again.

### 4. An unread opening and its close leave one mark (N5)
The feed replaces the opening by `Life::MenuMissed`, in its place among the other events: what came after the let-go still comes after it. The next opening drops it, so one waits at most, whatever a server sends. For a script without `on_menu_open` the runner hears it as an opening whose screen is gone; for one with the hook it does nothing, as before.

### What a script with `on_menu_open` sees
Nothing changed. At a join it finds the screen open in `on_join` and hears `on_menu_open` after (N1), or not at all when the opening came right behind the join (N2). A busy session skips its hook (N3). A screen that's gone by the time the runner looks runs the hook with `menu.open` false (N4), and one that opened and closed unread is never heard of (N5): `held` then still says what the script pressed, though the session let go of it. Such a script can read `menu.open` in a timer.

## Consequences
- A farm that holds a button is down again after any screen, within the use button's 500 ms, or 250 ms after a busy session answers. A property test takes random sessions through every order of a join, openings and closes, with a slow and a busy session, a button held until a release, until used or for a time, in `on_join` alone or in later hooks too. At the end of each, no server's screen is open, the button is down or its `hold_for` is over, `held` says the same, and no press ever found it down.
- **What the property test leaves out:** the session never goes busy between showing the bot's screen and taking the press that follows, because such a press is lost whatever is done about screens (the next point). And it has no death, no world change and no inventory of the bot's own, which have tests of their own.
- A script without `on_menu_open` never meets a server's screen in any hook. One that wants to read a server's screen in a timer defines `on_menu_open`, even an empty one.
- **What stays:** only a press that came too soon is owed. A press the session itself doesn't take, outside a kept opening, stays up and `held` says so: the script's to know, as ever. A press made again after a screen is one like any other there: if the session goes busy between showing the bot's screen and taking it, a farm's button stays up for good.
- **Cases the rules above don't cover,** each a session that's too busy or doesn't answer in time, or news that crosses a press:
  - A release the session doesn't take leaves its input down while `held` says it's up: the one after a press that may have crossed a screen, as much as the one at the end of any `hold_for`, which was skipped the same way before this decision. It ends when the session next lets go of the input (another screen or a world change, say), or when it takes the script's next press or release of it; a press that's owed is such a press.
  - A press the session didn't answer in time may go down after all, while `held` says it's up.
  - An `inventory.open()` the session didn't answer in time may have opened it. If that opening is then heard with the inventory gone, or not at all, what was held is pressed again, as after a server's screen.
  - A press that crossed the news of a screen's close, and is made again at once, is one use or attack more.
  - A click's fate that comes while the session is too busy to say what the bot sees is told as if the bot were in no world, which drops an owed press.
- **What stays below:** fleet-mc's bridge drops an opening and its close that its reader, the bot's actor, hasn't read (ADR-0051, C2), as when both come in one frame. The session let go of everything then too, and nothing above can know. That needs an event of its own in fleet-core's port.

## Alternatives considered
- **Owe the press a screen refused, and make it later.** A press refused as `screen_open` could wait as one that came too soon does. It lost: the script was told no, and may have decided something else since, so the engine would press what the script believes it isn't holding; "only `too_soon` is owed" is what keeps that from happening. It would mend one press and not the look, the hotbar slot or the vehicle the same `on_join` asked for. And the screen would still be open.
- **Don't clear the feed when a runner starts.** That would mend N2 alone, and hand a new mode's script the events of the one before it. With the close before a hook it isn't needed.
- **Wait for the session before going on (N3),** as a join does. Every other event would wait behind an opening, a death among them.
- **Tell the instance of the let-go at once, without knowing what the bot sees.** The press that follows is judged by the leash and the guards, which need the bot's facts. The opening waits for them instead; until then `held` says what it said before.
- **Ask the session which inputs are down when an opening is heard late (1).** It would be the truth without any reckoning, but the snapshot a hook is given says nothing of it: that's a change to fleet-core's port and to fleet-mc, for a question the order of openings and presses answers.
- **Release and press again whatever an opening heard late finds held (1).** The two would agree at once, at the price of one more use for every such opening, and a `hold_for` cut in two: "nothing is pressed twice" is the rule it breaks.
- **Let go of everything where the script asks for its inventory (1),** before the session answers. A session too busy to open it would then hold what the script believes is up.
- **Hand the script `on_menu_close` or a line in its log and leave the rest to it.** A level-1 script has no hook for either.
