# What the interface can use

The data and the actions the app's interface can build on, with their types and limits ([ADR-0060](adr/0060-the-build-track-and-the-design-track.md); Plan.md P18.14). The build track keeps it current: every group that changes what the interface can use changes this file in the same pull request. Where it and [the design track's needs](design/needs.md) disagree about what exists, this file is right.

**How to read it:**
- **A type's name is its generated TypeScript type** in `packages/ui/src/generated/`, written by `just gen` from the Rust type of the same name in `fleet-api-types`. The interface never writes one by hand.
- **"Needs"** is the least right a person must hold on the bot's account: View, Control or Manage (Plan.md §7.3). A bot a person may not view doesn't exist for them: every route answers 404 for it, and no event names it.
- **Every text that comes from a Minecraft server** (chat, an item's name and lore, a kick's reason) is cleaned and bounded before it reaches the interface, and is shown as plain text, never as markup.
- **A value that isn't known is left out.** The interface shows a placeholder for it, never a 0. A slot of a bot's live inventory says so itself, and is shown as "Reading one slot" below says.
- **"Built"** says how far a thing is: *contract* (its types and limits are fixed and tested, nothing sends it yet), *server* (the API answers), *app* (the interface can call it).

## A bot's live facts
Health and hunger, where a bot stands, and what it carries, while a page shows them ([ADR-0063](adr/0063-a-bots-live-facts.md); Plan.md P18.7). **Built: app.** `ApiClient.watchFacts`, through the desktop command `watch_facts`; a screen uses `useLiveFacts` (below, "In the interface"). The server answers and the agents tell the facts.

### The watch
| | |
|---|---|
| **Action** | `PUT /api/v1/events/watch` with a `WatchRequest`; the answer is a `WatchResponse` |
| **Needs** | View on every bot named, and **Manage** on the one named with `place`. A bot the person can't see at all is 404 for the whole request. After that, `place` for a bot they see but don't manage is 403 for the whole request |
| **What it does** | Sets the session's whole watch: the bots named, each with its parts. A bot left out is no longer watched; `{"bots": []}` ends the watch |
| **How often** | 60 watches a minute for one person, over all their sessions. 60 is the default: whoever hosts the server can set it from 6 to 600 (`facts_watches_per_user_per_min`). Each also counts as one of the person's requests, like any other. Past either limit it's 429 with `Retry-After`; the watch before it runs on until its lease ends |
| **How many sessions** | At most 10 of a person's sessions may watch at once. One more is 429 |
| **How long it lasts** | `expires_in` seconds, at most 30. The page sends the same request again while it shows the facts (every 10 seconds is the intended pace). A watch nobody renews ends by itself |
| **Limits** | At most 256 bots. Each bot once, with one to three parts, each once. `place` or `inventory` for **at most one bot**: the one a page is open on. Breaking one is 422 at `bots`. A person may see more than 256 bots: a page watches the ones on screen |
| **A refused request** | It changes nothing: the watch before it runs on until its lease ends. **On 404** a bot it named is gone for the person, and the answer doesn't say which: read the bots list again and send the watch without the missing ones. **On 403** they don't manage the bot named with `place`: send the watch without that part |
| **One request at a time** | Wait for the answer before you send the next |
| **The answer** | Each bot in the request's order as a `WatchedBot`: its `status` and its `facts` **as they're known now, whole.** What `facts` leaves out isn't known; of the inventory it names all 41 slots, or nothing when nothing of it is known |
| **`status`** | `watching`: its facts come while it's in a world on a live agent, and from then on if it isn't yet. `agent_too_old`: its agent can't send facts and needs an update; nothing comes. A newer server may send another value: treat it as "nothing comes" |

The parts (`FactsPart`):

| Part | What it holds | Needs | Meant for |
|---|---|---|---|
| `vitals` | Health and hunger | View | Many bots at once: the overview's cards |
| `place` | Position, where the bot looks, the dimension | **Manage:** coordinates tell where a base is | The one bot a page is open on |
| `inventory` | The bot's own 41 slots and the hotbar slot in its hand | View | The one bot a page is open on |

### The facts (`BotFacts`)
| Field | Type | Says |
|---|---|---|
| `vitals.health` | number, at least 0 | Health in half hearts. It has no upper bound: a server can give a player more than ten hearts. Left out while it isn't known |
| `vitals.max_health` | number, above 0 | The most health the bot can have now, in half hearts. The `health` may be larger for a moment, when a server sends the two apart. So draw a bar against `max_health`, or against the health where that is larger; where `max_health` is left out, against 20 or the health, whichever is larger |
| `vitals.food` | integer, 0 to 20 | Hunger in half drumsticks. Left out while it isn't known |
| `place.x`, `place.y`, `place.z` | number | The bot's feet, in blocks |
| `place.yaw`, `place.pitch` | number | Where it looks, in degrees, as the server counts them |
| `place.dimension` | text, at most 128 characters | The dimension's identifier, such as `minecraft:the_nether` |
| `held` | integer, 0 to 8 | The hotbar slot in the bot's hand. Its item is slot `36 + held` |
| `slots[]` | `BotFactsSlot` | Each slot it names, as it is now: an item, empty or not known. A slot neither the answer nor a frame named isn't known, which is not the same as empty |
| `slots[].slot` | integer, 5 to 45 | 5 to 8 the armor from the head down, 9 to 35 the main rows, 36 to 44 the hotbar, 45 the offhand: the numbers a script and `GET /bots/{id}/screen` use |
| `slots[].item` | `BotScreenItem` | What the slot holds: its identifier, count, name, lore, a potion's kind, its enchantments and the uses it has left. Left out for an empty slot, and for one that isn't known |
| `slots[].max_durability` | integer, at least 1 | The uses the item has when new, for an item that wears. With the item's `durability` it says how worn it is. The `durability` may be larger than it |
| `slots[].unknown` | `true`, or left out | What the slot holds isn't known now, which is not the same as empty |
| `forgotten[]` | `FactsPart` | In an event: the parts nothing is known of any more. An answer may name the watched parts nothing is known of, which it leaves out as well |

**Reading one slot,** in this order:
1. **`unknown: true`: what it holds isn't known.**
   - The slot keeps showing what the page last showed in it: its item, or an empty slot where it was last known as empty. So nothing blinks when a bot opens a container.
   - After more than 10 seconds of not being known, it is shown slightly faded.
   - A slot is never shown as empty because it stopped being known. A slot the page never knew shows a placeholder.
2. **Else with an `item`: it holds that.**
3. **Else it's empty.**

**While the bot has a chest or another container open, its armor and its offhand are not known: show them as point 1 says, never as empty.** A server says nothing of those five slots until the container closes, and a bot that sells or stores can open one every few seconds.

**When else something isn't known,** so a page can plan for it (ADR-0063, B2 to B5):

| When | What isn't known | Until |
|---|---|---|
| The bot enters a world, respawns or changes dimension | Everything, each part by itself | The server says it again, usually within the same second |
| A proxy moves the bot to another server | Everything | The new server says it |
| The bot used the drop key before its server heard that it's ready: right after it entered a world, respawned or changed dimension, and after a proxy moved it until its next respawn (Plan.md P18.29 ends the last) | The slot it dropped from | The server says it again. For a bot that stands still, that can take hours |
| The server sent something about a slot or the health that the bot couldn't read | That slot, or all of them; the health and hunger | The server says it again. For a slot of a bot that stands still, that can take hours |
| The server moved the bot with a message the bot couldn't read | The position | The bot's next world |
| The bot clicked in a screen and the server never answered that click, or the bot closed the screen before the answer | The slots that click changed | The server says them again |
| The bot's agent has more chat waiting than its link carries | Nothing: the facts come late, and the page keeps the last ones | The chat went out |

**A count can be wrong without being marked,** in one case: the bot dropped from a stack with the drop key while the server did something else with that slot (it told the slot, the bot placed a block from it, a plugin selected another slot or made the bot a spectator). The count is then off by what was dropped until the server says the slot again (ADR-0063, the amendment of 2026-12-25). A vanilla client shows the same.

### The events
While a session watches, its events socket gets `bot_facts` frames (`EventMessage` with `bot_id` and `facts`).

- **A frame carries values, never steps:** the value each changed thing has now.
- **First the answer, then the frames.** The watch's answer is what the page shows. Frames that arrive after the request was sent are applied on top of it, in the order they come, as with everything fetched beside the events socket. After `resync`, send the watch again and take its answer.
- **`vitals`, `place`, `held` and each slot are each one value, replaced whole.** A frame with `vitals` that leaves out `food` says that food isn't known now, and a slot is read as above. What a frame doesn't name at all didn't change.
- **`forgotten` names the parts nothing is known of any more:** the bot left its world, its agent went away, or an update couldn't be kept on its way. Forget them first, then take the frame's values. A single slot that isn't known any more is named in `slots`, and the rest of the inventory stays.
- **The one `forgotten` for a reason of rights is `place`:** a person who loses Manage on the bot while they watch is sent `forgotten: ["place"]` for it at once, and no place after it. The rest of their watch goes on.
- **The server never sends `forgotten` because a watch ended or changed.** Drop what you stopped watching yourself, and ignore a frame for a bot, or a part, that your latest request doesn't name.
- **No frame names a bot the person may no longer see.** `bot_removed` ends that bot's facts.
- **How fresh:** a change is on its way within a second. A bot sends at most one message in 250 ms, a piece of a large update included, and what changes meanwhile is merged into what still waits. So a full inventory of items with long names and lore can take a few seconds to arrive.
- **After the socket reconnects,** the first `bot_facts` frames of each bot the session still watches hold everything known of the parts asked for, and the first of them names in `forgotten` the parts nothing is known of. Send the watch again after every `ready` all the same: a server that restarted knows no lease.
- **At most one frame a bot every 250 ms on a socket.** The one exception is the frame that says `place` is forgotten because the person lost Manage: it goes out at once, whenever the bot's last frame was. What changes meanwhile is merged into the next one, so a slow connection gets fewer frames with the newest values, never a backlog. An inventory too heavy for one frame comes in several: a plain one in one frame, the heaviest in 41, over about 10 seconds.
- **After `bot_removed` no `bot_facts` frame of the bot comes,** even when the person is granted it again, until the page sends a watch that names it. The same holds for a `place` after the `forgotten` that a lost right brings: once the person manages the bot again, the page gets it with a new watch. After any other `forgotten` (the bot left its world, say) the part's next values come as frames, with no new watch.
- **How large:** a frame is at most 64 KiB, so such an inventory arrives as several frames. Apply them in order: the first holds what is forgotten.

### In the interface
- **A component never sends a watch.** It calls `useLiveFacts(botId, parts)` and gets the bot's `status`, `vitals`, `place`, `held` and `slots` as the page knows them; what isn't known is `null` or not in `slots`. One watcher an app (`app/factsWatcher.ts`) sends the union of what the components on screen want, renews it every 10 seconds, sends it again after every `ready` and `resync`, and ends it when nothing is wanted.
- **`place` and `inventory` are for one bot at a time.** Where two components want them of different bots, the one that asked last gets them. Past 256 bots, the newest wants are watched.
- **Ask for `place` only where `botActions(level).place` says so.**
- **A slot** has `last` (what it last held: an item, or nothing) and `unknownSince`; `isFaded(slot, now)` says when it's shown faded. A slot the page never knew isn't in `slots`.
- **A refused watch shows nothing by itself:** the last values stay, and it's tried again at the next renewal. Once the last granted watch has run out (`leaseEnds`: `expires_in` after its request was sent), `isLastKnown(known, now)` is true, and the screen says that what it shows is the last known state, until a watch is granted again.
- **A `status` of `not_served` is the page's own:** the server answers the watch with 404 though it has the bot, so it's older than live facts. Treat it as "nothing comes".
- **Where a bot stands is in memory only,** never in the query cache or in storage, and it's dropped at the session's end, at `bot_removed`, at its `forgotten` and when the screen is left.
- **What costs the person's limit:** one open bot page sends 6 watches a minute of the 60 a person has by default, and each page opened and left sends 2.

### What it isn't for
- **A server's exact numbers.** A balance on a server's sidebar is rounded by the server; anything that needs the exact amount asks the server by command (P18.11).
- **What a bot sees in a container.** `GET /api/v1/bots/{id}/screen` reads an open chest or menu on demand.
- **The world around the bot.** The live view has a stream of its own ("A bot's live view").

## An account's edition
*Built: server (P18.53, [ADR-0071](adr/0071-the-wire-for-bedrock-accounts.md); P18.56, [ADR-0074](adr/0074-an-accounts-edition-in-the-database.md)) and today's app. An Admin or the Owner links a Bedrock account where the host allows it.*

- **`edition`** is `"java"` or `"bedrock"` (the type `Edition`; more may come, so the interface has a fallback for a value it doesn't know).
- **Where:** always on `AccountResponse`, `AccountLabel` (so on every bot's account too) and `CreatedOfflineAccountResponse`; on `LinkFlowResponse` once its state is `linked`.
- **An answer without it** comes from an older server and is a Java account's.
- **An account's `name`** has up to 32 characters, wherever an account is shown. A Bedrock account's is its gamertag, which may have spaces and a `#`; a Java name keeps its 16 characters without either. So a place that shows a name has room for 32, and never takes one apart.
- **No answer has an Xbox ID.**

**Linking one**
- **Offer Bedrock only where `GET /me` has `may_link_bedrock: true`.** That's an Admin or the Owner, on a host that allows it. Otherwise the field isn't there, for a Member always, and the screen is today's: nothing in it may tell a Member that there's such a thing.
- **Start:** `POST /accounts/link/bedrock`, without a body. The answer, the flow's states and the 429 and 503 are `POST /accounts/link`'s. 404 means that the host stopped allowing it, or that the person isn't an Admin any more.
- **New reasons of a `refused` flow, and of an account:** `no_bedrock_player` ("Open Minecraft Bedrock once with this account, then try again.") and `bedrock_banned` ("Banned from Minecraft Bedrock.").
- **Linking it again** is `POST /accounts/{id}/relink`, as for Java: 403 for a person who isn't an Admin any more, 409 while the host doesn't allow Bedrock. So hide it without `may_link_bedrock`.
- **In the app:** a command of its own, `start_bedrock_link`, a direct call since its answer holds the code. A new code for a link that ended stays a Bedrock one. `app/bedrockUntold.test.tsx` holds for every screen that nobody else learns of it: a new screen needs its row there.

**What's different for such an account**
- **It can't be shared yet:** a new grant and a raised one are 409 `conflict`. Lowering and revoking work. So the app shows who has access without the sharing form, and no level above the one somebody has.
- **Its bot's server must be on the host's list:** otherwise `PATCH /bots/{id}` is 422 at `server_address`, "This host allows Bedrock bots only on the servers in its configuration." The same for an unchanged address that's no longer on it, and for every address once the owner isn't an Admin any more. The list itself is in no answer.
- **A server address without a port means 19132** there.
- **Its bot waits for reasons of its own:** the status is `unplaced` with one of these as `why`. An app that doesn't know a value shows its fallback.

| `why` | What it means | In the app |
|---|---|---|
| `no_translator` | No live agent has a translator | "No agent with a Bedrock translator" |
| `bedrock_not_allowed` | The host doesn't allow Bedrock accounts (any more) | "Bedrock accounts not allowed" |
| `server_not_listed` | The bot's server isn't on the host's list (any more) | "Server not on the host's Bedrock list" |
| `owner_not_admin` | The account's owner isn't an Admin or the Owner any more | "Its owner isn't an Admin any more" |

- **No agent can run such a bot yet** ([ADR-0067](adr/0067-bedrock-accounts-through-a-translator.md), part G1), so none of these can be helped. Beside them the app says that no bot can play on a Bedrock account yet and that there's nothing to do; at linking and at approving one, too.

## A bot's live view
*Built: contract, app (P18.9, [ADR-0081](adr/0081-the-live-views-way-to-the-app.md)). The types and the app's command are there and tested; no server answers, no agent sends and no screen asks yet: the new interface's Live view room will.*

What a bot sees, and the map around it, as moving pictures. Watching needs Manage on the bot, as its coordinates do. The app holds one view at a time.

**The command is `live_view`,** with one `LiveViewAct` a call, and a method of `ApiClient` for each: `openLiveView(botId, takeOver)`, `nextLiveView(view)`, `askLiveViewPicture(view)` (a new picture from its beginning) and `closeLiveView(view)`. The page asks for the next message again and again, so nothing piles up behind a page that's busy: at most 8 wait in the app, and then it reads no more from the server. `nextLiveView` answers a message's bytes (an `ArrayBuffer`, inflated, for the picture's decoder) or a `LiveViewNews`:

| `news` | What it means |
|---|---|
| `opened` with `view` | The view's number, which every later act names |
| `done`, `quiet` | The act is done; nothing came for 10 s, so ask again |
| `status` with `status` | How the view stands (below) |
| `refused` with `why` | There's no view: `agent_too_old`, `machine_full`, `elsewhere` (the person has one open already; `open` with `take_over` ends that one) or `bedrock`. Any other word reads as "not right now" |
| `reconnecting` with `retry_in_secs` | The connection is down and comes back by itself. What's shown stays until the next picture |
| `window` with `shown` | The app's window went out of sight, or came back |
| `ended` with `why` | It's over and doesn't come back by itself: `closed`, `taken_over`, `not_allowed`, `too_slow`, `idle`, `signed_out` or `failed` |

- **Ask without a pause, also while the window is out of sight.** After 30 s without a `next` the view ends as `idle`: the PC slept, or the page hung. Nothing is wrong then, and the page opens it again by itself. A hidden window alone ends nothing: `window` says so, and the page closes the view itself when it has been hidden for long enough.
- **`ended` and `refused` stay:** each later `next` of that view answers the same. A newer view, a sign-out and another server each end the one before.
- **Only `openLiveView` fails with an error** (no server, no session, 403, 404, 429), and only that raises the banner. A view that loses its server says `reconnecting`, and the banner stays the live events' to raise.
- **Two reasons for an empty picture, and two sentences** (`LiveViewStatus`). `lacks: "nothing"`: what isn't there is still coming. `lacks: "unreadable"`: something the Minecraft server sent couldn't be read, and it comes back only when that server sends it again, for a bot that stands still when it connects the next time. The second can be true while a picture runs, and a new picture doesn't end it.
- **`no_picture`** says that what was shown no longer holds. The next message begins a new picture.
- **What the bot is doing** (connecting, paused, stopped) its status says, never this.

**Who watches** is told to the owner of the bot's account alone, as usernames, and never themselves: `watchers` in the answer to a watch of the facts with `place` or `inventory` (left out while nobody does), and then each change as a `bot_watchers` event, whose `watchers` replace the ones before. `[]` says that nobody watches any more. It's for one quiet line on the bot's page ("sam is watching"), at most eight names, and it's stored nowhere.

## The textures on this PC
*Built: app (P18.9, [ADR-0079](adr/0079-the-textures-on-the-persons-pc.md)). Three commands of the app's own; none asks the fleet's server, and none needs a login.*

The live view draws blocks with the pictures of the person's own Minecraft, and in plain colours without them. `ApiClient.textures()` answers a `TexturesStatus`: `minecraft` (the one version whose jar the app reads), `download_bytes` (43 MB) and `now`, which is one of:

| `now.state` | What it means | What the interface can offer |
|---|---|---|
| `not_asked` | The app has looked at nothing | The question: `changeTextures("accept")` or `changeTextures("decline")` |
| `declined` | The person said no, and nothing is kept | `accept`, when they change their mind |
| `looking` | A jar is being looked for, checked or unpacked: a second or so | Ask again |
| `downloading` with `done_bytes` | The jar comes from Mojang | Ask again for the progress; `cancel_download` |
| `ready` | The live view has its pictures | `decline` removes them |
| `failed` with `why` | The person wants them, and there are none | `download`, `choose_file`, `accept` to look again, or `decline` |

- **`why`** (`TexturesFailure`): `not_found` (no launcher the app knows has the jar), `not_the_jar` (another version, or a changed file), `unreadable`, `unreachable` (Mojang's server, whatever kept it from answering), `wrong_download`, `not_saved` (the app's own folder; behind a `decline` it means that the no couldn't be stored or the pictures not removed: nothing is used any more, and the next start asks again or finishes the no). It's about the last try; after a cancelled download it's what it was before.
- **`changeTextures` takes one of five words (`TexturesChange`) and answers the `TexturesStatus` after it,** once it's done: a download after minutes. Meanwhile `textures()` tells the progress. It doesn't reject because of a jar. A word that doesn't fit the state (a download before a yes, a second one beside the first) changes nothing and answers how things stand.
- **The download starts only on the person's click,** and the dialog is Windows' own. The interface never learns a path or a file's name, so it can't show one.
- **`texturePack({ states })`** answers an `ArrayBuffer` in the layout at the top of `crates/fleet-textures/src/pack.rs`: one record for each name, in the request's order, for at most 49,152 names of at most 256 bytes. It works in every state. While the textures aren't `ready`, every block that has a shape is an outline in a plain colour; ask again once they are. Always a direct call, never a query.
- **After an update to a new Minecraft version** the old version's pictures aren't used: the app looks for the new jar by itself at the known places, and says `not_found` when there's none.

## What existed before this file
Each area's routes, answers, rights and limits are described in [the developers' guide](development.md#running-the-server) under the heading given, and its types are in `packages/ui/src/generated/`. A row moves into a section of its own, in this file's form, when a group changes it or the design track asks about it.

| Area | The interface can | Main types | In the guide |
|---|---|---|---|
| Bots | List and read the bots a person may view, with state, reason, mode, server (Control and above) and agent (Admins); start, stop, restart, reset, resume; set the server and the mode | `BotPage`, `BotResponse`, `BotPatchRequest`, `BotModeRequest` | "Bots" |
| Chat | Read a bot's chat (View); send a line or a command (Control; Manage for a command off the allowlist) | `ChatPage`, `ChatLine`, `ChatSendRequest`, `ChatCommandRequest`, `ChatSendResponse` | "Chat" |
| What a bot sees | Read the open screen or the inventory once, on demand (View) | `BotScreenResponse` | "What a bot sees" |
| Modes | List, create, edit, copy and delete modes, step modes and scripted ones | `ModePage`, `ModeResponse`, `CreateModeRequest`, `UpdateModeRequest` | "Modes" |
| Live events | One socket per app with `bot`, `bot_removed`, `bot_died`, `bot_alert`, `chat`, `chat_sent`, `chat_failed`, `mode`, `mode_removed`, `bot_script`, `bot_script_log`, `bot_facts`, and in the contract `bot_watchers` ("A bot's live view") | `EventMessage` | "Live events" |
| Accounts and sharing | Link a Microsoft account, create an offline one, list, approve, refuse, delete, link again; share with a person at a level, change, revoke, leave | `AccountResponse`, `GrantResponse`, `GrantPage`, `ChangeGrantRequest`, `GrantCandidates` | "Linking a Microsoft account" to "Sharing" |
| The person | Profile, password, sessions, 2FA | the types of `me`, `sessions` and `mfa` | "The user's own routes", "2FA" |
| Admin | Users and roles, invites, the audit log, agents, Minecraft servers' settings | `AuditPage`, `AgentPage`, `ServerSettingsPage`, `HeldGrantPage` and the users' and invites' types | "The admins' routes", "Managing agents", "Servers' settings" |
