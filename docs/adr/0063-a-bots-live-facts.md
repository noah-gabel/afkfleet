# 0063. A bot's live facts: a watch, values that merge and split, and a lease

- **Status:** Accepted. The user set the feature and its limits (the build track's brief, 2026-12-23: health, hunger, inventory and position as a stream to the app, only while a page asks, only the changes, capped; View is enough) and approved the plan (Plan.md P18.6, P18.7). What that left open is decided here under ADR-0025.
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
- **An update says what each changed thing is now** (`LiveUpdate`): the vitals, the place, the held slot, and each changed slot with its item or as empty. It never says "two more", "moved one north" or "slot 12 swapped with 30".
- **The vitals, the place, the held slot and each slot are each one value, replaced whole.** Vitals that leave out the food say that food isn't known now.
- **So any hop may merge two updates into one** (`LiveUpdate::merge`: the later value of each thing wins), and nothing downstream is wrong for it, only later.
- **No hop may ever drop one.** An update holds only what changed, so nothing says a dropped value again. A hop that can't keep an update forgets the parts it named (an update with them in `forgotten`), so that whoever reads knows they're not known, until whole values come again.
- **The pieces of a split update are applied in order.** The first holds what is forgotten; applied after another piece, it would forget that one's slots.
- **Property tests hold it** for any facts and any update: applying a diff gives the newer facts, merging is applying in turn, and an update's pieces, applied in order, give what the update gives.
- **So whoever holds a bot's facts can serve a later viewer** without asking the bot: `LiveFacts::whole` is the full state as one update.
- **"Not known" is absent, never a number.** A bot that has heard no health from its server has no health, not 20 and not 0. A part that stops being known (the bot left its world, its agent went away) is named in the update's `forgotten`, which a reader applies before the update's values.
- **Health has no upper bound of 20, and a bot's maximum health travels with it.** A server gives players extra hearts through an attribute. A health cut to 20 would be a number that looks real, and one refused above 20 would show a healthy bot as unknown. So a health is any finite number of at least 0, and the vitals hold the most health the bot can have now (`max_health`), left out while the bot doesn't know it.
- **A maximum health of 0 isn't one,** since a bar is drawn against it. fleet-core's `MaxHealth` holds only a finite number above 0, the wire refuses any other, and a reader that meets one leaves the maximum out as not known. A health of 0 is real: the bot is dead.
- **The health may be larger than the maximum for a moment,** when a server sends the two apart, and nothing refuses that. So a bar is drawn against the maximum, or against the health where that is larger; where the maximum is left out, against 20 or the health, whichever is larger.
- **Health that is negative or no finite number, a maximum health that isn't above 0, food above 20 and a slot outside 5 to 45 are refused** at every boundary the value crosses, by fleet-core's constructors. **Changing a bound later needs a new facts level (F5),** since both sides refuse what is out of range.

### F3. An update is bounded by its weight
- **An item's text is a server's:** up to 64 characters of name, 16 lore lines of 128, and identifiers. A full inventory of the heaviest items is about 550 KB: more than the 128 KiB a viewer's socket buffers, and more than one bot should put into its agent's outbox at once.
- **`LiveUpdate::weight` is fleet-core's own count of an update's size,** and `split` cuts an update that is heavier than `MAX_WEIGHT` (48 KiB) into pieces that each fit: the vitals, the place and the held slot in the first, then slots in their order. One item never weighs more than a piece may.
- **The weight is never less than the bytes on the wire, whatever an update holds.** fleet-proto's tests hold that for the control plane (as a property, and with a full inventory of the lightest item, of the heaviest, and of the heaviest without lore, whose enchantments take the most bytes beside their text), so a piece of `MAX_WEIGHT` fits a message of that size.
- **JSON is larger than the wire's form,** so a `bot_facts` frame carries at most 24 KiB of weight (`FACTS_EVENT_MAX_WEIGHT`) and is at most 64 KiB (`FACTS_EVENT_MAX_BYTES`), half of what the server buffers for a socket. fleet-api-types' tests hold it with the texts and the enchantments that take the most bytes in JSON for what they weigh.
- **`live::FASTEST` (250 ms) spaces messages, not updates:** an agent sends at most one `BotFacts` for a bot in 250 ms, a piece of a split update included. What changes meanwhile is merged into what still waits. So a Minecraft server that rewrites every item's lore as fast as it can costs an agent four messages of at most 48 KiB a second for a watched bot.
- **A watched bot's change is on its way within a second.** Only what waits behind the pieces of a heavy update takes longer: one message every 250 ms.

### F4. The inventory is the bot's own 41 slots, numbered as its inventory screen numbers them
- 5 to 8 the armor, 9 to 35 the main rows, 36 to 44 the hotbar, 45 the offhand: what a script reads as `inventory.slot(n)` (ADR-0053), so a page, a script and the on-demand screen agree. The crafting grid (0 to 4) isn't part of it.
- **An item is the item a script reads** (`Item`, [ADR-0050](0050-menus-in-fleet-core.md): cleaned and bounded where it's made) **and its maximum durability,** which fleet-mc reads and drops today. Beside the uses left it says how worn a tool is. A server sets each on its own, so the uses left may be more than the maximum. **A maximum of 0 isn't one:** `LiveItem::new` keeps none for it, and the wire refuses a 0, which a correct sender never sends.
- **While a container is open, the bot's 36 slots are read from the open container,** since the bot's own window goes stale there. That is the agent's side to build (group B); the contract only numbers the slots the same in both cases.
- **A reader names only the slots it read. One it can't read is not known, never empty** (`LiveFacts::with_known_slots`; `with_inventory` is for a reader that knows all 41). A container shows the bot's 36 slots and neither its armor nor its offhand. Where those five come from while a container is open is group B's to show with its slow test.

### F5. "New enough for facts" is a field of its own in the hello
- **`Hello.facts`** is the highest facts level the agent speaks: 0 for an agent before this, 1 now. The script API level can't say it, since level 3 is released already and an agent of that release knows no facts.
- **The server sends `WatchFacts` only to an agent whose hello named a level of at least 1.** An older agent would end its stream over a message it can't read (ADR-0019); the watch's answer names such a bot `agent_too_old` instead.
- **An agent sends `BotFacts` only for a bot the server asked it to watch,** so an older server is never sent one.

### F8. The watch on the wire
Added in the review of this contract, and numbered after F7 so that no number already cited moves.

- **The first `BotFacts` after every `WatchFacts`, the same watch again included, names the watched parts in `forgotten` and holds them whole,** as far as the bot knows them. It is sent even when nothing is known. One that is too heavy is split as any other: `forgotten` is in the first piece. A `WatchFacts` of no part is answered with nothing.
- **A watch ends** with its stream, with the bot's `Unassign`, and with a `WatchFacts` of no part. It doesn't survive an `Unassign` followed by an `Assign`: the server sends it again.
- **A watch for a bot the agent doesn't hold is ignored,** with a `debug` line, and never ends the stream: an `Unassign` can cross it.
- **The server drops a `BotFacts` for a bot or a part it doesn't watch, or from a stream that doesn't hold the bot assigned,** and never ends the stream for it: one can be on its way when a watch ends.
- **The server itself forgets a bot's facts** when the stream that sent them ends, when the bot is unassigned or placed elsewhere, and when nobody watches the part any more.
- **That first `forgotten` is for the server's own copy of the facts.** A viewer is sent what differs from what it was sent before, so a watch that begins, changes or is sent again never makes a viewer forget a value that is still known (F6).

### F6. In the API: a lease on the session, the answer whole, the events on top
- **`PUT /api/v1/events/watch`** takes the session's whole watch: up to 256 bots, each with its parts, and `place` or `inventory` for at most one of them. It needs View on every bot it names; one the caller can't see is 404 for the whole request, as everywhere.
- **The watch is a lease of at most 30 seconds.** The page sends the same request again while it shows the facts. A page that goes away, an app that crashes and a session that ends all end the watch the same way: by not renewing it. Nothing has to notice that a page closed.
- **The answer holds each bot's facts as they're known now, whole,** and whether its agent can send any (`watching`, `agent_too_old`).
- **How a client reads it,** the same in `docs/ui-contract.md` and in fleet-api-types' `facts` and `events` modules:
  - **First the answer, then the frames.** The watch's answer is what the page shows. Frames that arrive after the request was sent are applied on top of it, in the order they come, as with everything fetched beside the events socket (ADR-0020). After `resync` the client sends the watch again and takes its answer.
  - **`vitals`, `place`, `held` and each slot are each one value, replaced whole.** A frame with `vitals` that leaves out `food` says that food isn't known now. What a frame doesn't name at all didn't change.
  - **`forgotten` names the parts that the bot or the server no longer knows:** the bot left its world, its agent went away, or a hop couldn't keep an update (F2). The client forgets them first and takes the frame's values after.
  - **The server never sends `forgotten` because a watch ended or changed.** A client drops what it stopped watching by itself, and ignores a frame for a bot, or a part, that its latest request doesn't name.
  - **No frame names a bot the person may no longer see.** `bot_removed` ends that bot's facts on the client.
  - **A refused request changes nothing:** the watch before it runs on until its lease ends.
  - **One request at a time:** a client waits for the answer before it sends the next.
  - **On 404** a bot it named is gone for it, and the answer doesn't say which. The client reads its bots list again and sends the watch without the missing ones.
- **The largest answer fits what a client reads of any response** (1 MiB): 255 bots' vitals and one bot's heaviest inventory. That is why the other parts are for one bot; raising it later breaks no client.
- **A `bot_facts` event reaches only the sockets of a session that watches the bot and may still see it,** checked while the socket is open as every event's rights are (ADR-0020, S32). It carries `bot_id` and `facts`.
- **Renewing has a rate-limit class of its own** (group C names it), so a page that renews every ten seconds never competes with the user's other requests.

### F7. What the contract's ports promise
- **`SessionHandle::facts(parts)`** (fleet-core) reads the named parts of what the bot knows of itself, cheaply: none of `observe`'s 729 blocks and entities. A part the bot doesn't know is absent from the answer.
- **`LiveAgents::watch_facts`** (fleet-server) sends a watch for one bot through the stream that holds it, checked and queued at once and never queued for later, as a command is: a watch dies with its stream, and the server sends it again when the bot is placed anew.
- Each new method has an arm in every implementer that does nothing yet ("inert"): the real reader, the real registry and the fakes' settings are groups B and C.

## Alternatives that lost
- **Steps instead of values** (as Minecraft's own protocol sends an inventory): smaller, but one lost or merged message leaves every later one wrong until a full state comes, and each hop here may merge.
- **Facts in the `bot` event** (`BotResponse`): every viewer of a bot would get them whether a page shows them or not, and a bot's page would be rebuilt four times a second.
- **A socket of its own for facts:** the live view gets one (P18.9), because its data is large and binary. Facts are small JSON and belong to the same pages as a bot's state; a second socket would double the tickets, the rights checks and the reconnects for nothing.
- **A watch that lasts as long as the socket:** the app's socket is open as long as the app is, while pages come and go. Every page would have to end its watch reliably, and one that didn't would keep a bot reading its facts until the app closes.
- **Polling `GET /bots/{id}/screen`:** it reads the whole screen through a round trip to the bot for each call, has no vitals and no place, and D1 wants 5 to 10 seconds for many bots at once.

## Consequences
- An agent of the last release keeps working with the new server: it's never sent a watch, and its bots read `agent_too_old`.
- The control plane's schema, the API's OpenAPI document and the generated TypeScript each gain the messages and types above; nothing existing changes its form.
- **The position is more than View shows today.** Coordinates tell where a base is, and a server's own dimension name can name the server, whose address View doesn't show. The user's brief says View is enough to watch; this records what that gives.
- `docs/ui-contract.md` begins with this (P18.14).
