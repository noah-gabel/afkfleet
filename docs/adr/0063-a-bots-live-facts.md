# 0063. A bot's live facts: a watch, values that merge and split, and a lease

- **Status:** Accepted. The user set the feature and its limits (the build track's brief, 2026-12-23: health, hunger, inventory and position as a stream to the app, only while a page asks, only the changes, capped; View is enough) and approved the plan (Plan.md P18.6, P18.7). What that left open is decided here under ADR-0025. **Amended on 2026-12-24,** before anything of it was released: a slot can be "not known", and the position needs Manage. [The amendment](#amendment-2026-12-24-a-slot-that-isnt-known-and-who-sees-the-position) says what changed and why; the points below say what holds now.
- **Date:** 2026-12-23
- **Related:** Plan.md P18.7, P18.14; [ADR-0060](0060-the-build-track-and-the-design-track.md) (the build track); [ADR-0019](0019-control-plane-conventions-and-phase-10-refinements.md) (the control plane, its limits and its hello); [ADR-0020](0020-bot-operations-and-phase-11-refinements.md) (the live events socket, R14, R28, R29); [ADR-0053](0053-level-2-on-the-wire-in-the-app-and-what-a-bot-sees.md) (what a bot sees, on demand; an item as a script reads it); [ADR-0036](0036-scripted-modes.md) (D13, API levels); `docs/design/needs.md` (D1: vitals for all of a person's bots at once)

## Context
The app shows a bot's state, its chat and, on demand, its screen. It shows nothing of the bot itself while it plays: not its health, its hunger, where it stands or what it carries. A research pass over the code (Plan.md P18.7's note) found that only the inventory crosses the wire today, as one answer to one question (`GET /bots/{id}/screen`); health, food, position, dimension and the held slot are read in fleet-mc and dropped in fleet-runtime; and nothing can start or stop a stream for one bot at any layer.

Three things shape the answer:
- **Most bots are watched by nobody most of the time,** and a fleet has up to 1,000 on an agent. Reading and sending facts nobody looks at costs every bot something for nothing.
- **The design track's overview wants health and hunger for all of a person's bots at once,** and the position and the inventory for the one bot a page is open on.
- **Between the bot and the page are four hops that can each fall behind:** the agent's outbox, the control stream, the server's event bus and a viewer's socket. Each already has a bound and drops or merges at it.

This ADR is the contract: the types in fleet-core, the messages in `fleet-proto`, the DTOs in `fleet-api-types` and the ports. The agent's side, the server's side and the app are built on it in groups of their own (Plan.md P18.7, B to D), and each adds its own decisions below as notes.

## Decisions

### F1. A watch names bots and parts
- **Three parts:** `vitals` (health and hunger), `place` (position, where the bot looks, the dimension) and `inventory` (the bot's own 41 slots and the hotbar slot in its hand). A later part (a server's HUD values, P18.11) joins the list; a side that doesn't know a part's name refuses the message it's in, and the facts level (F5) says who knows which.
- **A watch replaces the one before it.** On the control plane `WatchFacts` names one bot and its parts, and no part ends the watch: there is no "unwatch" message to lose or to arrive out of order. In the API a request names every bot of the session's watch, and an empty list ends it.
- **Nothing is read or sent for a bot nobody watches.**

### F2. Values, never steps
- **An update says what each changed thing is now** (`LiveUpdate`): the vitals, the place, the held slot, and each changed slot with its item, as empty or as not known. It never says "two more", "moved one north" or "slot 12 swapped with 30".
- **The vitals, the place, the held slot and each slot are each one value, replaced whole.** Vitals that leave out the food say that food isn't known now.
- **"Not known" is one of a slot's three values** (`SlotValue`: an item, empty, not known). So a slot that stops being known is told alone, and no inventory is ever forgotten to say it.
- **`forgotten` is for a whole part,** when nothing of it is known any more. For the inventory that is when the held slot isn't known: a bot in a world always knows which hotbar slot it holds, so facts without it know no slot.
- **So any hop may merge two updates into one** (`LiveUpdate::merge`: the later value of each thing wins), and nothing downstream is wrong for it, only later.
- **No hop may ever drop one.** An update holds only what changed, so nothing says a dropped value again. A hop that can't keep an update forgets the parts it named (an update with them in `forgotten`), so that whoever reads knows they're not known, until whole values come again.
- **So whoever holds a bot's facts can serve a later viewer** without asking the bot: `LiveFacts::whole` is the full state as one update. It tells every part that is known with all its values, of the inventory the held slot and all 41 slots, each as an item, as empty or as not known, and names the other parts in `forgotten`. Whoever takes it in has exactly these facts, whatever they knew before.
- **The pieces of a split update are applied in order,** whatever the update holds. The first holds what is forgotten. The order matters where that names a part which a later piece tells of: applied after that piece, it would forget its slots. A merged update can be so: the bot left its world, and entered the next one before the message went out. It doesn't matter for a whole update, which forgets nothing that it tells.
- **Property tests hold it** for any facts and any update: applying a diff gives the newer facts, merging is applying in turn, an update's pieces, applied in order, give what the update gives, and a whole update's pieces give its facts in any order, over whatever was known before.
- **"Not known" is never a number and never "empty".** A bot that has heard no health from its server has no health, not 20 and not 0. A vital or a place that isn't known is absent, and a slot says so itself. A part that stops being known (the bot left its world, its agent went away) is named in the update's `forgotten`, which a reader applies before the update's values.
- **Health has no upper bound of 20, and a bot's maximum health travels with it.** A server gives players extra hearts through an attribute. A health cut to 20 would be a number that looks real, and one refused above 20 would show a healthy bot as unknown. So a health is any finite number of at least 0, and the vitals hold the most health the bot can have now (`max_health`), left out while the bot doesn't know it.
- **A maximum health of 0 isn't one,** since a bar is drawn against it. fleet-core's `MaxHealth` holds only a finite number above 0, the wire refuses any other, and a reader that meets one leaves the maximum out as not known. A health of 0 is real: the bot is dead.
- **The health may be larger than the maximum for a moment,** when a server sends the two apart, and nothing refuses that. So a bar is drawn against the maximum, or against the health where that is larger; where the maximum is left out, against 20 or the health, whichever is larger.
- **Health that is negative or no finite number, a maximum health that isn't above 0, food above 20 and a slot outside 5 to 45 are refused** at every boundary the value crosses, by fleet-core's constructors. **Changing a bound later needs a new facts level (F5),** since both sides refuse what is out of range.

### F3. An update is bounded by its weight
- **An item's text is a server's:** up to 64 characters of name, 16 lore lines of 128, and identifiers. A full inventory of the heaviest items is about 550 KB: more than the 128 KiB a viewer's socket buffers, and more than one bot should put into its agent's outbox at once.
- **`LiveUpdate::weight` is fleet-core's own count of an update's size,** and `split` cuts an update that is heavier than `MAX_WEIGHT` (48 KiB) into pieces that each fit: the vitals, the place and the held slot in the first, then slots in their order. One item never weighs more than a piece may.
- **The weight is never less than the bytes on the wire, whatever an update holds.** fleet-proto's tests hold that for the control plane (as a property, and with all 41 slots of the lightest item, of the heaviest, of the heaviest without lore, whose enchantments take the most bytes beside their text, and without an item), so a piece of `MAX_WEIGHT` fits a message of that size.
- **JSON is larger than the wire's form,** so a `bot_facts` frame carries at most 24 KiB of weight (`FACTS_EVENT_MAX_WEIGHT`) and is at most 64 KiB (`FACTS_EVENT_MAX_BYTES`), half of what the server buffers for a socket. fleet-api-types' tests hold it with the texts and the enchantments that take the most bytes in JSON for what they weigh.
- **`live::FASTEST` (250 ms) spaces messages, not updates:** an agent sends at most one `BotFacts` for a bot in 250 ms, a piece of a split update included. What changes meanwhile is merged into what still waits. So a Minecraft server that rewrites every item's lore as fast as it can costs an agent four messages of at most 48 KiB a second for a watched bot.
- **A watched bot's change is on its way within a second.** Only what waits behind the pieces of a heavy update takes longer: one message every 250 ms.

### F4. The inventory is the bot's own 41 slots, numbered as its inventory screen numbers them
- 5 to 8 the armor, 9 to 35 the main rows, 36 to 44 the hotbar, 45 the offhand: what a script reads as `inventory.slot(n)` (ADR-0053), so a page, a script and the on-demand screen agree. The crafting grid (0 to 4) isn't part of it.
- **An item is the item a script reads** (`Item`, [ADR-0050](0050-menus-in-fleet-core.md): cleaned and bounded where it's made) **and its maximum durability,** which fleet-mc reads and drops today. Beside the uses left it says how worn a tool is. A server sets each on its own, so the uses left may be more than the maximum. **A maximum of 0 isn't one:** `LiveItem::new` keeps none for it, and the wire refuses a 0, which a correct sender never sends.
- **While a container is open, the bot's 36 slots are read from the open container,** since the bot's own window goes stale there. That is the agent's side to build (group B); the contract only numbers the slots the same in both cases.
- **A reader names the held slot and only the slots it read. One it can't read is not known, never empty** (`LiveFacts::with_known_slots`; `with_inventory` is for a reader that knows all 41).
- **The armor and the offhand are not known while a container is open.** Group B measured it: a container shows the bot's 36 slots, and a vanilla server says nothing of the other five until it closes. So those five are told as not known when a container opens, and with their items when it closes, slot by slot. Nothing else of the inventory is told again for it.
- **A page keeps showing the last item it knew in such a slot.** The user's decision, 2026-12-24: *"Even with 'not known', armor and offhand would go blank for a moment at every /sell. Write into docs/ui-contract.md: the page keeps showing the last known item in such a slot, slightly faded if it stays unknown for more than 10 seconds. It never shows it as empty."* A slot the page never knew shows a placeholder. It is a rule for the interface alone: the wire and the API say "not known" at once, and hold no last item. **Read here as the last known state:** a slot that was last known as empty keeps showing as empty, since a placeholder in a bot's bare offhand at every chest would be the blink the rule is there to remove (decided here; the user's words name the item).

### F5. "New enough for facts" is a field of its own in the hello
- **`Hello.facts`** is the highest facts level the agent speaks: 0 for an agent before this, 1 now. The script API level can't say it, since level 3 is released already and an agent of that release knows no facts.
- **The server sends `WatchFacts` only to an agent whose hello named a level of at least 1.** An older agent would end its stream over a message it can't read (ADR-0019); the watch's answer names such a bot `agent_too_old` instead.
- **An agent sends `BotFacts` only for a bot the server asked it to watch,** so an older server is never sent one.

### F8. The watch on the wire
Added in the review of this contract, and numbered after F7 so that no number already cited moves.

- **The first `BotFacts` after every `WatchFacts`, the same watch again included, tells every watched part whole** (`LiveFacts::whole`): the vitals as they are; the place; the inventory's held slot and all 41 slots, each as an item, as empty or as not known. `forgotten` names a watched part instead when nothing of it is known. It forgets nothing that it then tells. It is sent even when nothing is known. One that is too heavy is split as any other. A `WatchFacts` of no part is answered with nothing.
- **`forgotten`, and a slot that isn't known, may come at any time and more than once for one watch:** a bot that isn't running yet, a session's end, a look that failed. The server takes each as what it says, never as the answer to its last watch.
- **A watch ends** with its stream, with the bot's `Unassign`, and with a `WatchFacts` of no part. It doesn't survive an `Unassign` followed by an `Assign`: the server sends it again.
- **A watch for a bot the agent doesn't hold is ignored,** with a `debug` line, and never ends the stream: an `Unassign` can cross it.
- **The server drops a `BotFacts` for a bot or a part it doesn't watch, or from a stream that doesn't hold the bot assigned,** and never ends the stream for it: one can be on its way when a watch ends.
- **The server itself forgets a bot's facts** when the stream that sent them ends, when the bot is unassigned or placed elsewhere, and when nobody watches the part any more.
- **A viewer is sent what differs from what it was sent before,** never the agent's messages as they come. So a watch that begins, changes or is sent again tells a viewer nothing it already knows, and makes it forget nothing that is still known (F6).

### F6. In the API: a lease on the session, the answer whole, the events on top
- **`PUT /api/v1/events/watch`** takes the session's whole watch: up to 256 bots, each with its parts, and `place` or `inventory` for at most one of them.
- **`vitals` and `inventory` need View on the bot, `place` needs Manage.** The user's decision, 2026-12-24: *"Confirm that `place` needs Manage in group C, not View: 403 without it, and forgotten for someone who loses Manage while watching."* In fleet-core it is a permission of its own, `ViewBotPlace`, with the rules of every other that needs Manage: the account's owner, the Owner, an Admin over a Member's account, a Manage grant.
  - **A bot the caller can't see at all is 404 for the whole request,** as everywhere. After that, `place` for a bot they see but don't manage is **403 for the whole request.**
  - **A viewer who loses Manage while they watch** (a grant lowered to View or Control, a demotion) and still may see the bot is sent `forgotten: ["place"]` for that bot at once, and no place after it. The rest of their watch goes on.
- **The watch is a lease of at most 30 seconds.** The page sends the same request again while it shows the facts. A page that goes away, an app that crashes and a session that ends all end the watch the same way: by not renewing it. Nothing has to notice that a page closed.
- **The answer holds each bot's facts as they're known now, whole,** and whether its agent can send any (`watching`, `agent_too_old`).
- **How a client reads it,** the same in `docs/ui-contract.md` and in fleet-api-types' `facts` module, which its `events` module sums up:
  - **First the answer, then the frames.** The watch's answer is what the page shows. Frames that arrive after the request was sent are applied on top of it, in the order they come, as with everything fetched beside the events socket (ADR-0020). After `resync` the client sends the watch again and takes its answer.
  - **`vitals`, `place`, `held` and each slot are each one value, replaced whole.** A frame with `vitals` that leaves out `food` says that food isn't known now. What a frame doesn't name at all didn't change.
  - **A slot it names is one of three things:** `unknown: true` is not known, never empty; else with an `item` it holds that; else it's empty.
  - **`forgotten` names the parts nothing is known of any more:** the bot left its world, its agent went away, or a hop couldn't keep an update (F2). The client forgets them first and takes the frame's values after. A single slot that isn't known any more is named in `slots`, and the rest of the inventory stays.
  - **The one `forgotten` for a reason of rights is `place`,** for a viewer who loses Manage while they watch.
  - **The server never sends `forgotten` because a watch ended or changed.** A client drops what it stopped watching by itself, and ignores a frame for a bot, or a part, that its latest request doesn't name.
  - **No frame names a bot the person may no longer see.** `bot_removed` ends that bot's facts on the client.
  - **A refused request changes nothing:** the watch before it runs on until its lease ends.
  - **One request at a time:** a client waits for the answer before it sends the next.
  - **On 404** a bot it named is gone for it, and the answer doesn't say which. The client reads its bots list again and sends the watch without the missing ones.
  - **On 403** the person doesn't manage the bot it named with `place`. The client sends the watch without that part.
- **The largest answer fits what a client reads of any response** (1 MiB): 255 bots' vitals and one bot's heaviest inventory. That is why the other parts are for one bot; raising it later breaks no client.
- **A `bot_facts` event reaches only the sockets of a session that watches the bot and may still see it,** and holds a place only while they still manage it, both checked while the socket is open as every event's rights are (ADR-0020, S32). It carries `bot_id` and `facts`.
- **Renewing has a limit of its own besides the one every request of a user spends** (group C names it). A page that renews every ten seconds uses a hundredth of the general limit, so the two together cost it nothing, and no limit is loosened for it (corrected in C's second round, 2026-12-24: the first form spent the new limit in place of the general one).

### F7. What the contract's ports promise
- **`SessionHandle::facts(parts)`** (fleet-core) reads the named parts of what the bot knows of itself, cheaply: none of `observe`'s 729 blocks and entities. A part the bot doesn't know is absent from the answer.
- **`LiveAgents::watch_facts`** (fleet-server) sends a watch for one bot through the stream that holds it, checked and queued at once and never queued for later, as a command is: a watch dies with its stream, and the server sends it again when the bot is placed anew.
- Each new method has an arm in every implementer that does nothing yet ("inert"): the real reader, the real registry and the fakes' settings are groups B and C.

### Note on C, the server's side as built (P18.7, 2026-12-24)
- **C1. A lease lives in memory, one a session,** with its time on the server's clock. A user holds at most 10, as many as the most sockets the configuration allows; one more is 429, never made room for. A sweep once a second ends the ones nobody renewed. It also asks, after every commit, for every new lease and for one that names more than before, whether the session still counts and what its user may still have, so a watch ends within a few seconds of its session. All its questions together take at most 2 seconds: while the database doesn't answer, a lease still ends by its own time. A server's restart ends every watch, and the next renewal begins it again.
- **C2. An agent is asked for the union of all leases' parts for a bot,** when that union changes, when the bot is placed anew, and when facts were lost. A renewal and a second viewer ask nothing. **A watch takes at most half the stream's queue:** one watch can name 256 bots, and a full queue ends the stream, so without this a viewer could end it. What has no room is asked at the next sweep.
- **C3. An agent's message is applied as what it says,** whenever it comes, and each viewer is owed what differs. Slots told while the held slot isn't known aren't kept: no viewer could be told of them, and they'd count as told once it comes.
- **C4. The server counts for itself how fast an agent tells facts:** one message a bot in 125 ms, 16 at once, twice an honest agent's pace. What comes faster is lost, and said so: its parts are forgotten and asked for again, at most every 5 seconds. The stream goes on, and the rest of a flood costs next to nothing.
- **C5. What a socket is owed is one merged update a bot, never a queue** and never on the bus of 1,024. It's empty while the client is up to date and never grows past the facts themselves. One frame of it goes between two waits of the socket's loop, so neither events nor facts hold the other up.
- **C6. The rights are judged at the watch, at every renewal, after every commit and at every frame.** A watch is judged behind its request's body, which can come long after the headers. Its session is read once more there, as an events socket checks its own, since the rights know users and not sessions; the rights are read behind that. Whoever was logged out, revoked, disabled or given another role meanwhile, or whose token ran out, is refused with 401 before any bot is judged. Every bot named is judged for View before any `place` is judged for Manage. **What a viewer may not have any more leaves their watch.** A lost `place` is told as forgotten on every socket of the session, at once and whatever the bot's last frame was; a bot they no longer see is told as `bot_removed` alone. Given the right again, they hear nothing of it until they watch it anew, since single changes would land on nothing. The sweep judges the same for a session without a socket, so no agent goes on being asked on behalf of someone who lost the right.
- **C7. Its limit is `[rate_limits] facts_watches_per_user_per_min`** (6 to 600, 60 by default), spent behind the general one a user and the one an address has, all before the body is read. The first form of C spent it in place of the general one; its review's round changed that.
- **C8. Memory:** 0.55 MB is the heaviest inventory (41 slots of 13.3 kB), so at most that a lease and as much again owed a socket: 11 MB for one user at the worst, of texts a hostile Minecraft server made up. A plain inventory is a few kB.

## Alternatives that lost
- **Steps instead of values** (as Minecraft's own protocol sends an inventory): smaller, but one lost or merged message leaves every later one wrong until a full state comes, and each hop here may merge.
- **A slot that stops being known said by forgetting the inventory and telling the rest again** (this contract's first form): it needs no third value. But a bot meets it at every chest it opens, and one that sells or stores every few seconds would empty and refill every viewer's inventory each time, over seconds where its items carry long lore.
- **A mark on the last piece of a whole answer,** so that the server knows when a retelling is complete: the mark must survive every merge and every split, the hop from the server to the viewer needs one again, and one lost slot still retells the whole inventory.
- **A guess by time** (what the server's side first built: whatever an answer hadn't told again 10 seconds after a watch was forgotten): its review found it wrong in three ways. Within the 10 seconds a slot that really isn't known any more stays, and another viewer's changing watch can prolong that for as long as they like; after them, one lost slot empties the page; and an answer slower than that empties it too.
- **Facts in the `bot` event** (`BotResponse`): every viewer of a bot would get them whether a page shows them or not, and a bot's page would be rebuilt four times a second.
- **A socket of its own for facts:** the live view gets one (P18.9), because its data is large and binary. Facts are small JSON and belong to the same pages as a bot's state; a second socket would double the tickets, the rights checks and the reconnects for nothing.
- **A watch that lasts as long as the socket:** the app's socket is open as long as the app is, while pages come and go. Every page would have to end its watch reliably, and one that didn't would keep a bot reading its facts until the app closes.
- **Polling `GET /bots/{id}/screen`:** it reads the whole screen through a round trip to the bot for each call, has no vitals and no place, and D1 wants 5 to 10 seconds for many bots at once.

## Consequences
- An agent of the last release keeps working with the new server: it's never sent a watch, and its bots read `agent_too_old`.
- The control plane's schema, the API's OpenAPI document and the generated TypeScript each gain the messages and types above; nothing existing changes its form.
- **View shows a bot's vitals and its inventory, never where it is.** Coordinates tell where a base is, and a server's own dimension name can name the server, whose address View doesn't show either. The user's brief said that View is enough to watch; the user changed that for `place` on 2026-12-24 (F6).
- **A watch can be refused with 403** for its `place`, so a page that shows the position asks for it only where the person manages the bot.
- `docs/ui-contract.md` begins with this (P18.14).

## Amendment (2026-12-24): a slot that isn't known, and who sees the position
The contract was merged, and nothing of it is released. The agent's side (group B) and the server's side (group C) were built on it, on branches of their own, and both met the same gap:

- **A bot doesn't know its armor and its offhand while a container is open** (measured by group B). Five slots stop being known at every chest a bot opens, and are known again when it closes.
- **The contract could say that only by forgetting the whole inventory and telling the rest again.**
- **Nothing marked the last piece of an answer told in pieces.** So the server guessed by time whether a `forgotten` begins a retelling, and the review of its side found the guess wrong in three ways ("Alternatives that lost").

**What changed** (decided under ADR-0025, agreed to by the user on 2026-12-24):
- **A slot's value is an item, empty or not known,** in fleet-core (`SlotValue`), on the wire (`FactsSlot.unknown`) and in the API (`BotFactsSlot.unknown`). Every slot is one value, replaced whole, at every hop (F2). A slot on the wire that isn't known and holds an item or a maximum durability is a contradiction, and is refused.
- **`forgotten` is for a whole part,** and an answer to a watch forgets nothing that it then tells (F2, F8). So the server needs no guess, and no rule for when an answer is complete.
- **The armor and the offhand beside an open container** are told slot by slot (F4).

**What the user added on 2026-12-24,** quoted where it holds:
- **A page keeps showing the last known item** in a slot that isn't known (F4).
- **`place` needs Manage,** no longer View (F6).

**Facts level 1 means the contract as it stands now.** No agent and no server of a release speaks it (F5), so the changes need no new level.
