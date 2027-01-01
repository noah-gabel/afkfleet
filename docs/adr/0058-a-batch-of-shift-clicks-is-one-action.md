# 0058. A batch of shift-clicks is one action: `menu.shift_click_all`

- **Status:** Accepted. The user asked for the feature and set its outline on 2026-12-21 (Plan.md P17.25); what that outline left open is decided here under ADR-0025 and marked "decided here"
- **Date:** 2026-12-21
- **Related:** Plan.md P17.25; [ADR-0036](0036-scripted-modes.md) (M3, the click guard; R1, one click in flight and its barrier; R2, the click limit; D13, API levels); [ADR-0050](0050-menus-in-fleet-core.md), [ADR-0051](0051-menus-in-fleet-mc.md), [ADR-0052](0052-menus-in-scripts-and-the-time-of-day.md) (`unclear`); [ADR-0053](0053-level-2-on-the-wire-in-the-app-and-what-a-bot-sees.md) (how a level is stamped, sent and shown)

## Context
A script that empties its inventory into a screen shift-clicks one stack a round trip: one click in flight, its barrier behind it, at most one click a game tick (R1, R2). That is two to three ticks a stack, about three seconds for a full inventory.

A person does it faster with vanilla's own gesture. **Shift + double-click** on a stack moves every stack like it: the client sends one quick-move for each matching slot in the same frame and waits for no answer in between (`AbstractContainerScreen`: for every slot of the clicked slot's container that may be picked up, holds an item and can quick-replace the stack clicked first). A server handles them in the order they come, within a tick or two; a click that carries an older state ID is still carried out, and the server sends the window's content again afterwards.

A client-side sell macro does the same, paced: a set number of stacks a game tick, one tick between the groups, and the next step only when the screen is full. The user runs one on a server whose sell plugin takes ten stacks a tick; it fills that plugin's screen in about 0.2 s. That plugin answers every click with a correction (it cancels the click and moves the items itself), so the screen, not the answer, says what happened.

## Decisions

### S1. One action, because it is one gesture
- **`menu.shift_click_all(n)` is a batch of quick-moves sent as one action:** the clicked slot first, then every other slot of the batch, each a `QUICK_MOVE` packet as a single `shift_click` sends it, then **one barrier and one fate** for all of them (R1). A server sees what a vanilla client sends on shift + double-click.
- **It counts as one click:** one entry under the click limit (R2), refused while another action's fate is still to come (`click_pending`), and nothing else goes out onto a screen until its own fate has come. R1's promise holds as it stands: never two actions pending, and every action sent gets exactly one fate.
- **`on_click(result)`** comes once, with the clicked slot.

### S2. Which slots (vanilla's rule, narrowed where a batch could surprise)
- **Vanilla's rule:** the slots of the same part of the screen as the clicked one (the screen's own slots, or the bot's 36) that hold an item of the same kind and components as the clicked stack, whatever their counts. fleet-core decides it from the screen the hook saw, and the batch carries each of those slots with what the hook saw in it.
- **Order:** the clicked slot first, then the others by slot number. Vanilla goes by slot number alone; the clicked slot is first here because the script named it.
- **At most 36 moves** (the user's bound): the clicked slot and the first 35 others. A chest of 54 slots can hold more matching stacks than that; the bot's own slots take no more than 36.
- **Only on a screen whose shift-click moves between its two parts and nowhere else** (decided here): a chest, a barrel, a dispenser, a dropper and a hopper (`generic_9x1` to `generic_9x6`, `generic_3x3`, `hopper`), which is also what a plugin builds its screens from. These are the screens fleet-mc follows a shift-click on exactly and without a result slot (ADR-0052). There a move never changes another slot of the part it takes from, so the slots chosen before the first move are the slots vanilla's loop would find one by one. On every other screen it's refused as `bad_value`: in the bot's own inventory, at a crafting table and at a merchant a shift-click also moves between the inventory and the hotbar, which are one part, so a batch would move stacks back and forth; the rest fleet-mc can't follow.
- **Nothing to move is a refusal, not an empty batch** (the user's rule): a clicked slot that holds nothing is `bad_value`, as a slot the screen doesn't have. A destination that is full is not ours to judge: the batch goes out, as a single shift-click onto a full screen does, and the server leaves the stacks where they are.
- **The comparison is the click guard's** (the whole item but its count: its ID and every component the server sent). A stack whose components compare apart is left out, so the batch holds fewer slots than vanilla's in the rare case where two different patches mean the same components, never more.

### S3. The guard and the prediction
- **The guard at the moment of sending** is a click's (M3), over every slot of the batch: the same screen, the same state and cursor, and each slot holding what the hook saw. One slot changed refuses the whole batch (`slot_changed`); nothing is sent. A batch's first moves leave in the job that ran the guard, so nothing comes between the two; a later group's slots are read again (S5).
- **Each move is predicted on the screen the one before it left,** as vanilla's client does it: move 2's packet carries the slots move 2 changes, on top of move 1's prediction. The packets of one group carry the state ID the window has when the group goes out.
- **A batch is sure only if every move of it is.** A move whose prediction compared an item past a limit makes the batch unsure, and a correction of it reads `unclear` (ADR-0052). To the gate, every slot of the screen is one the batch predicted: any correction of its window before the barrier's reply is a correction of the batch.

### S4. `per_tick`: pacing
- **`menu.shift_click_all(n, per_tick)`** sends at most `per_tick` moves a game tick, 1 to 36 (the user's range; anything else is `bad_value`). Without it the whole batch goes out at once, which is vanilla's double-click.
- **A batch that fits one group goes out in the job that sends it,** with its barrier, as a click does. **Of a batch of several groups the first goes out in that job too, and the others on the client's game ticks, one group a tick, never two groups of one batch within 50 ms of each other** (decided here; the 50 ms are in "As built"); the barrier follows the last group. 36 stacks at `per_tick` 10 are four groups, at least 150 ms from the first to the last.
- **The 50 ms are between the groups of one batch, not between two batches.** Between two batches lie the first one's fate and the click limit (S6), as between two clicks; a script that wants more time between them sets a timer.
- **What it adds:** a server or a plugin that takes a set number of clicks a tick. Vanilla has no such limit; a plugin may, and a client-side sell macro's setting for it is a number a player has already found for that server.
- **`unanswered` is counted from the barrier,** not from the first group: a batch of 36 groups would otherwise lose 1.75 of its 5 seconds, or more.
- **A batch is bounded by its groups, not by ticks:** at most 36 of them.

### S5. While a batch is spread over ticks
- **A correction doesn't stop it.** A plugin that answers every click with a correction is the case the pacing is for, and a vanilla client doesn't stop either. Before each move of a later group, the slot is read again on the screen as it is then (what was predicted, with what the server sent since): a move goes out only if its slot still holds an item like the clicked stack, and is predicted from there. A slot that doesn't is passed over.
- **A screen that closes or is replaced ends it** (the user's rule): the server's close, another screen, a sign editor, a death, a world change. Nothing more is sent but the barrier, and the fate is `replaced`, as for a click.
- **The bot's own close ends it too:** the batch's barrier goes out first, then the close and the close's barrier, so the server's replies still count in the order the gate counted them. The fate is `replaced`.
- **One barrier a batch, always:** after the last move sent, whichever way the batch ended.

### S6. The click limit (R2, amended; decided here)
- **A batch is one click, and the next click waits for its size:** after a batch of *n* moves, nothing a screen answers goes out for (*n* + 1) × 5 ms, 5 ms for each packet of it, its barrier among them, and never less than the 50 ms after any click. 36 moves are 185 ms.
- **Why:** R2 sized the limit so that no script reaches Paper's packet limiter (a kick above 500 packets a second over 7 seconds). One click a tick was 40 packets a second. A script that moved 36 stacks back and forth with every round trip would send up to 740. With the wait, batches of any size send at most 200 packets a second beside the bot's own 40 or so: half of what the limiter takes.
- **What it costs a script:** nothing it would notice. A batch's fate takes a round trip, and a paced batch is already spread over more ticks than its wait.

### S7. API level 3
- **`menu.shift_click_all` is level 3's one addition.** A script that names it is stamped level 3 at save, with its reason, as ADR-0053 stamps level 2; every other script keeps the level it had. The server sends a level-3 mode only to an agent that runs level 3, so an agent of the last release (v0.3.0, level 2) never gets one, and the app says why such a bot waits.
- **`menu` is a level-2 object and `shift_click_all` a level-3 member of it,** found by the lexer, in the text, as `bot.name` is, but as any word `shift_click_all`, whatever stands before it: a menu passed on under another name is found too. **What that costs:** a script with a function, a property or a map key of its own named `shift_click_all` is stamped level 3 at its next save, so it no longer goes to agents of the last release, and the app gives the batch as its reason; and if it also uses a level-2 object's name as its own (`let menu = 3;`), that save is refused, where it was a level-1 script before. Its stored copy keeps its level and runs on. Stamping too high never sends a call to an agent that lacks it, and the name is unlikely in a script that doesn't mean the function.
- **`Fn("shift_click_all")` and a name put together at run time are not found:** such a script is stamped at the level of the rest of it and stops where it makes the call, with the level it needs, on an agent of this release, and with "function not found" on an older one. Nothing is sent.
- **A stored script keeps its level.** One stamped level 2 that names `shift_click_all` (saved through a server from before level 3) stays at 2 and stops where it calls it, with "this needs script API level 3; this mode's is 2".

## As built (P17.25, 2026-12-21)
- **Why a group waits 50 ms by the clock, and not only for a tick** (`GROUP_INTERVAL` in fleet-mc). azalea runs its updates about 60 times a second and a game tick at the first update more than 50 ms after the last tick was due, and it moves that due time on by 50 ms, not to now (`run_schedule_loop`, read at the pinned commit). So ticks keep 20 a second on average, and two of them can be one update apart: on this project's Windows PC the gaps alternated at about 31 and 62 ms. Two groups 31 ms apart can reach a server inside one of its ticks, which is what `per_tick` is there to prevent. With the wait, a group goes out at every tick where ticks are 50 ms apart, and at about every second one where they alternate. It holds between the groups of one batch; the first group goes out in the job, whenever that runs.
- **What the Paper harness showed** (`slow_trading::batches`, five runs in a row, after the review's changes below):
  - 36 stacks at `per_tick` 10 arrived as groups of 10, 10, 10 and 6, 50 to 102 ms apart, the moves of a group within half a millisecond.
  - Paper read 36 moves that arrived within 3 ms across two of its ticks, and now and then split a group of 10 across two (1 and 9, 6 and 4). No server tick handled more than 10.
  - Every packet of every batch carried the window's current state ID, and the harness never corrected one.
- **S6, measured.** With the wait, batches of 36 back and forth as fast as the limiter allowed came to 147 to 163 moves a second, at most 1,224 in any 7 seconds, where the bound the live case asserts is 1,440. With the wait set to 0 for one run, 417 moves a second went out for 15 seconds, and Paper did not kick the bot. So S6's bound is a margin from Paper's own numbers, not a limit seen on the harness, and the live case asserts the bound (the most moves in any 7 seconds), not a kick.
- **Decided while building** (ADR-0025):
  - `per_tick` is read as every whole number of the API is (2.5 is 2); below 1, above 36 or not a number is `bad_value`.
  - A batch whose later moves were all passed over still sends its barrier, and only that.
  - A batch asked for while a close of the bot's is on its way is refused `screen_changed`: the screen is going, and nothing was sent that a barrier would be owed for.
  - Whether a slot still holds an item like the clicked stack, between two groups, is the click guard's comparison, within one read's budget a group. A group is predicted on one copy of the screen, and each slot's data is made once a group.
  - `Misuse::NeedsLevel2` became `Misuse::NeedsLevel { level, has }`, one misuse for every level.
  - The app's texts about levels name the level and no longer "this release", which stopped telling the last release's agent apart once there was a level 3.
- **After the review** (two reviewers in panes, reading only; no fault, and these changes from what they noted):
  - **A paced batch's first group goes out in the job that lets the batch out.** Before, it waited for the next game tick, where no guard ran.
  - **No batch's moves can go out without its barrier.** The gate counts the barrier of a batch of one group with the action, as a click's. Only a batch of several groups owes one until its last group (`ClickGate::owes_batch_barrier`), and fleet-mc sends no move of a kept batch the gate owes none for.
  - **S6's wait counts the barrier.** With *n* × 5 ms, batches of 10 came to 220 packets a second.
  - **The batch's game tick has a declared place** (`pace`): before azalea's systems that read the inventory in the tick, and before fleet-mc's own that read the held item. It ran there before, by a sync point Bevy adds.
  - **A slot read in an earlier hook answers for a batch as for a shift-click of it** (`screen_changed`, `slot_changed`), before what only a batch is refused for.
  - **The pacing's tests hold the menus' clock still** (fleet-core's `Stopwatch`), and the live paced case tells the groups by the three longest waits between two moves. Since 2027-01-01 the live cases read from fleet-mc's own lines how a batch was sent, and hold the arrivals only to what one pause of the machine leaves: such a pause had split a batch sent at once.
  - **The runner waits 10 s for a fate** (`FATE_PATIENCE`). A paced batch's fate comes within about 7 s of its send where game ticks run on time. Where the runner's wait ends first, the script hears `unanswered`, then `click_pending` for each action until the batch's own fate came, which is dropped.
- **This release's app with a server of the last release (v0.3.0):** the app's own check says level 3, the old server stamps the script 2 (to it the call is a member it looks up only when the line runs) and sends it to its agents, where the script stops at the call. Nothing is sent. The server is updated before the app, as for every release.
- **At the release (P17.24, 2026-12-22)** the stack test of the last release's agent moved to v0.3.0's published image, which runs level 2: `slow_smoke_an_agent_of_the_last_release_is_sent_no_level_3_and_refuses_nothing` holds S7's promise live. A level-3 mode can't be set on that agent's bot, a new bot on one waits for a newer agent, and levels 1 and 2 run there.
- **At the next release (v0.5.0, P18.38, 2026-12-26)** that test stays, as `slow_smoke_an_agent_below_level_3_is_sent_no_level_3_and_refuses_nothing`: the last release is v0.4.1 now, whose agent runs level 3, and no later agent is below a level, so v0.3.0's image alone holds S7's promise against a real agent. The last release's agent has a test of its own beside it (`slow_smoke_an_agent_of_the_last_release_is_asked_for_no_live_facts_and_refuses_nothing`): every level runs there, and it's never asked for live facts ([ADR-0063](0063-a-bots-live-facts.md), F5).
- **At v0.5.1 (P18.47, 2026-12-29)** the last release is v0.5.0, whose agent sends live facts, so its test is `slow_smoke_an_agent_of_the_last_release_sends_its_live_facts_and_refuses_nothing` now: every level runs there, and a watch of its bot is answered with its facts. v0.3.0's image holds both of the server's gates against a real agent since, the one for level 3 and the one for live facts.
- **An app of the last release (v0.3.0) with a level-3 mode** reads and saves it (the server stamps it 3 again), but shows its level-2 texts for it: its own check knows no level 3. That can't be put right in an app already released; updating the app does.

## Consequences
- **Easier:** a script fills a screen in a few ticks where it took seconds, with the packets a vanilla client sends for the same gesture.
- **Harder:** an action is no longer always one packet. fleet-mc keeps a batch between ticks, and every way a screen ends must end the batch and still send its one barrier.
- **Accepted:** on a server whose plugin corrects every click, a batch's fate is `rejected` or `unclear` whatever happened, as a click's is there; the script reads the screen. A batch's prediction can run ahead of such a server for a few ticks; the server's next packet puts the bot's picture right.
- **Unchanged:** a single click, its guard, its barrier and its fate; the screens a batch isn't offered on; levels 1 and 2.

## Alternatives considered
- **Several clicks in flight** (lifting R1 for shift-clicks): every promise of the gate is written for one pending action; a batch keeps them.
- **A higher click rate:** it would still be one round trip a stack, and it would hold for every kind of click.
- **Sending a move only where the prediction finds room:** a plugin's screen may take what ours doesn't predict, and vanilla sends them all.
- **Offering it on every screen:** see S2; widening it later is one list.
- **A new refusal reason for "nothing to move":** the reasons are a closed list that the log, the reference and the app name; `bad_value` already means "that isn't there to act on".
