# What the interface can use

The data and the actions the app's interface can build on, with their types and limits ([ADR-0060](adr/0060-the-build-track-and-the-design-track.md); Plan.md P18.14). The build track keeps it current: every group that changes what the interface can use changes this file in the same pull request. Where it and [the design track's needs](design/needs.md) disagree about what exists, this file is right.

**How to read it:**
- **A type's name is its generated TypeScript type** in `packages/ui/src/generated/`, written by `just gen` from the Rust type of the same name in `fleet-api-types`. The interface never writes one by hand.
- **"Needs"** is the least right a person must hold on the bot's account: View, Control or Manage (Plan.md §7.3). A bot a person may not view doesn't exist for them: every route answers 404 for it, and no event names it.
- **Every text that comes from a Minecraft server** (chat, an item's name and lore, a kick's reason) is cleaned and bounded before it reaches the interface, and is shown as plain text, never as markup.
- **A value that isn't known is left out.** The interface shows a placeholder for it, never a 0.
- **"Built"** says how far a thing is: *contract* (its types and limits are fixed and tested, nothing sends it yet), *server* (the API answers), *app* (the interface can call it).

## A bot's live facts
Health and hunger, where a bot stands, and what it carries, while a page shows them ([ADR-0063](adr/0063-a-bots-live-facts.md); Plan.md P18.7). **Built: contract.** The agent's side, the server's side and the app's command come in P18.7's groups B to D.

### The watch
| | |
|---|---|
| **Action** | `PUT /api/v1/events/watch` with a `WatchRequest`; the answer is a `WatchResponse` |
| **Needs** | View on every bot named. One the person can't see is 404 for the whole request |
| **What it does** | Sets the session's whole watch: the bots named, each with its parts. A bot left out is no longer watched; `{"bots": []}` ends the watch |
| **How long it lasts** | `expires_in` seconds, at most 30. The page sends the same request again while it shows the facts (every 10 seconds is the intended pace). A watch nobody renews ends by itself |
| **Limits** | At most 256 bots. Each bot once, with one to three parts, each once. `place` or `inventory` for **at most one bot**: the one a page is open on. Breaking one is 422 at `bots` |
| **The answer** | Each bot in the request's order as a `WatchedBot`: its `status` and its `facts` **as they're known now, whole.** What `facts` leaves out isn't known |
| **`status`** | `watching`: its facts come while it's in a world on a live agent, and from then on if it isn't yet. `agent_too_old`: its agent can't send facts and needs the next release; nothing comes. A newer server may send another value: treat it as "nothing comes" |

The parts (`FactsPart`):

| Part | What it holds | Meant for |
|---|---|---|
| `vitals` | Health and hunger | Many bots at once: the overview's cards |
| `place` | Position, where the bot looks, the dimension | The one bot a page is open on |
| `inventory` | The bot's own 41 slots and the hotbar slot in its hand | The one bot a page is open on |

### The facts (`BotFacts`)
| Field | Type | Says |
|---|---|---|
| `vitals.health` | number, 0 to 20 | Health in half hearts. Left out until the bot's server said it |
| `vitals.food` | integer, 0 to 20 | Hunger in half drumsticks. Left out until the bot's server said it |
| `place.x`, `place.y`, `place.z` | number | The bot's feet, in blocks |
| `place.yaw`, `place.pitch` | number | Where it looks, in degrees, as the server counts them |
| `place.dimension` | text, at most 128 characters | The dimension's identifier, such as `minecraft:the_nether` |
| `held` | integer, 0 to 8 | The hotbar slot in the bot's hand. Its item is slot `36 + held` |
| `slots[]` | `BotFactsSlot` | Each slot it names, as it is now |
| `slots[].slot` | integer, 5 to 45 | 5 to 8 the armor from the head down, 9 to 35 the main rows, 36 to 44 the hotbar, 45 the offhand: the numbers a script and `GET /bots/{id}/screen` use |
| `slots[].item` | `BotScreenItem` | What the slot holds: its identifier, count, name, lore, a potion's kind, its enchantments and the uses it has left. Left out for an empty slot |
| `slots[].max_durability` | integer | The uses the item has when new, for an item that wears. With the item's `durability` it says how worn it is |
| `forgotten[]` | `FactsPart` | In an event only: the parts that are no longer known |

### The events
While a session watches, its events socket gets `bot_facts` frames (`EventMessage` with `bot_id` and `facts`).

- **A frame carries values, never steps:** the value each changed thing has now. What it leaves out didn't change.
- **Reading one:** forget every part in `forgotten` first, then take each value the frame names. A slot named without an `item` is empty now.
- **A part is forgotten** when the bot leaves its world, when its agent goes away, and when the person no longer watches it or may no longer see the bot.
- **First the answer, then the events:** the watch's answer is what the page shows, and frames that arrive after the request was sent are applied on top. After `resync`, send the watch again and take its answer.
- **How fresh:** a change shows within about a second. A bot sends no more than four updates a second; what changes faster is merged.
- **How large:** a frame is at most 64 KiB, so a full inventory of items with long names and lore arrives as several frames. Each is complete in itself and they may be applied in any order.

### What it isn't for
- **A server's exact numbers.** A balance on a server's sidebar is rounded by the server; anything that needs the exact amount asks the server by command (P18.11).
- **What a bot sees in a container.** `GET /api/v1/bots/{id}/screen` reads an open chest or menu on demand.
- **The world around the bot.** The live view has a stream of its own (P18.9).

## What existed before this file
Each area's routes, answers, rights and limits are described in [the developers' guide](development.md#running-the-server) under the heading given, and its types are in `packages/ui/src/generated/`. A row moves into a section of its own, in this file's form, when a group changes it or the design track asks about it.

| Area | The interface can | Main types | In the guide |
|---|---|---|---|
| Bots | List and read the bots a person may view, with state, reason, mode, server (Control and above) and agent (Admins); start, stop, restart, reset, resume; set the server and the mode | `BotPage`, `BotResponse`, `BotPatchRequest`, `BotModeRequest` | "Bots" |
| Chat | Read a bot's chat (View); send a line or a command (Control; Manage for a command off the allowlist) | `ChatPage`, `ChatLine`, `ChatSendRequest`, `ChatCommandRequest`, `ChatSendResponse` | "Chat" |
| What a bot sees | Read the open screen or the inventory once, on demand (View) | `BotScreenResponse` | "What a bot sees" |
| Modes | List, create, edit, copy and delete modes, step modes and scripted ones | `ModePage`, `ModeResponse`, `CreateModeRequest`, `UpdateModeRequest` | "Modes" |
| Live events | One socket per app with `bot`, `bot_removed`, `bot_died`, `bot_alert`, `chat`, `chat_sent`, `chat_failed`, `mode`, `mode_removed`, `bot_script`, `bot_script_log`, and now `bot_facts` | `EventMessage` | "Live events" |
| Accounts and sharing | Link a Microsoft account, create an offline one, list, approve, refuse, delete, link again; share with a person at a level, change, revoke, leave | `AccountResponse`, `GrantResponse`, `GrantPage`, `ChangeGrantRequest`, `GrantCandidates` | "Linking a Microsoft account" to "Sharing" |
| The person | Profile, password, sessions, 2FA | the types of `me`, `sessions` and `mfa` | "The user's own routes", "2FA" |
| Admin | Users and roles, invites, the audit log, agents, Minecraft servers' settings | `AuditPage`, `AgentPage`, `ServerSettingsPage`, `HeldGrantPage` and the users' and invites' types | "The admins' routes", "Managing agents", "Servers' settings" |
