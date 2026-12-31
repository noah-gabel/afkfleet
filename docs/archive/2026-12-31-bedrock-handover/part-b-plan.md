# P18.52, the translator's plugin (part B): the plan

Read at `a237395a`, tree clean. The brief names no commit, so I couldn't compare it with one.
"Read" below means read in source, not run. Nothing was built or run for this plan.

**Section 3a is the protocol** between agent, gate and plugin. It stands alone, for G1's coder and the gate's coder. **The most urgent points are D13 and D14 in section 8,** since C1 is being built now.

**The user's three additions of 2026-12-31 are in:** the counts (2.6), a transfer and a move (2.9), the held-back question (2.2). What the agent has to do for them is in section 3a, parts C, F and G. **New to decide: D15,** a gap in the agent that the move brought up, and D16.

## 1. The plugin as it stands

2,216 lines of Java in 12 classes, 349 lines of tests (22 tests). It is the spike's code, byte for byte.

| Class | Lines | What it does | ViaBedrock classes it imports | In the product |
|---|---|---|---|---|
| `Plugin` | 108 | Switches everything on. Puts our handlers before or in place of ViaBedrock's | 3 | stays, fails closed |
| `Login` | 110 | Makes a made-up login for each connection | 3 | goes, the socket's login takes its place |
| `Current` | 230 | Says the login and the status request in today's form | 9 | stays, smaller |
| `Session` | 96 | What the plugin knows of one connection, and the queue of the bot's acts | 1 | stays |
| `Menu` | 42 | One open chest menu | 2 | stays, without the groups' fields |
| `Screens` | 351 | Opens, fills and closes a menu. Finds its real rows, adds lore and potions | 12 | stays |
| `Clicks` | 290 | Turns a Java click into a Bedrock request, reads the answer | 10 | stays, plus "taken back" |
| `Shifts` | 283 | Shift-clicks: groups, or slot to slot | 0 | half goes |
| `Answers` | 504 | The question behind each click | 7 | rewritten around one question at a time |
| `Kicks` | 70 | Gives a kick its Java key back, by a closed list | 2 | stays, marks the server's words, prints none |
| `Drops` | 95 | A drop from the hand, a click beside a menu | 14 | stays |
| `Sounds` | 37 | Drops three kinds of sound packets unread | 1 | becomes the list of all dropped kinds |

**The insides it touches.** S7 counts 22 ViaBedrock classes and eleven packets. That is out of date:
- **36 different ViaBedrock classes** by the imports. `Drops` and `Current` came after S7's count.
- **17 packet kinds:** 13 handlers wrapped or replaced, 1 registered (`ITEM_STACK_RESPONSE`), 3 dropped.
- **Private members, by reflection:**
  - ViaVersion: `AbstractProtocol.clientboundMappings` and `.serverboundMappings`
  - the transport: `HttpSignalingSettings.http()` and its field `http`, `NetherNetClientChannel.signaling`, `NetherNetHTTPClientSignaling.secure`
  - ViaBedrock: `ServerBlacklist.BLACKLISTED_HOSTS`, for the rig only
- **ViaProxy, all public:** `ViaProxyPlugin`, `EVENT_MANAGER`, `FillPlayerDataEvent`, `Proxy2ServerChannelInitializeEvent`. New: `ProtocolTranslatorInitEvent` (2.10).

**What the product drops:**
- All six switches: `S7_LOG`, `S7_LABEL`, `S7_SERVER_NAME` (with `listed`), `S7_SHIFT`, `S7_ASK`, `S7_WAIT`. The image's line `ENV S7_SHIFT=single S7_LABEL=0` goes too. The product reads no environment.
- The device name: `Login.device` and its two tests.
- The made-up token and key.
- Groups: `Shifts.together`, `naive`, `Menu.cancels/odd/groupFrom`, and the guess at the group's size from the clicks' timing.
- Several questions at once: `own`, `out`, `room`, `watch`, `owned`, `no`, `spoilt`. One idea of it stays: each question asks for a distance of its own.
- The line that prints a server's kick words. The keeper hides it today, but it shouldn't be written at all.

**What stays though only the rig meets it:** telling a self-signed login from a Microsoft one. ViaBedrock does the same by itself, and with it the rig runs the product's plugin unchanged.

## 2. Each new piece

### 2.1 The login socket
See sections 3 and 3a.

### 2.2 A question that keeps each reply with its own question
- **What it does.** The plugin remembers every view distance it asked for since the last answer, with the acts each question stands behind.
  - A new question takes a distance that is neither the bot's current one nor one still remembered.
  - A reply answers the question that asked for that distance, and all before it. Paper takes them in order.
  - A late reply to a question it gave up on counts for that question's own acts, never for a newer click.
  - A distance nobody asked for is the server's own change. The plugin then asks anew.
  - No answer for 1 s: it asks again with another distance, then at 2 s and 4 s. When no distance is free, it waits.
- **It asks again later in the same world.** After 30 s of silence it falls back to `/geyser statistics`, as today. From then on it tries the distance again: after 30 s, 1 min, 2 min, then every 5 min, only while no menu is open. It also tries when the server changes the distance by itself.
- **Where:** `Answers`, rewritten. The part that decides is a class without packets or clock (`Question`), so the tests drive it directly.
- **The agent's side:** nothing changes. The bot still gets one reply for each question.
- **A question that is held back** (D6, with the user's addition). It concerns one case: the server doesn't answer the distance, so only `/geyser statistics` is left, and the bot's items lie in a menu that keeps them. The click goes out, its question waits. **It's asked the moment the menu is closed,** whoever closes it, right behind the close.

  | When | What the script reads, in fleet-mc's own words |
  |---|---|
  | the click is out, no answer yet | `menu.pending` is true. Another click is refused: `click_pending`. Closing is allowed |
  | 5 s are over, the menu still open | `on_click`: not ok, `unanswered`. The menu takes no more clicks, only the close |
  | the menu is closed within the 5 s, then the answer comes | `on_menu_close`, then `on_click`: not ok, `replaced` |
  | the menu is closed after `unanswered`, then the answer comes | `on_menu_close`. The click has had its fate and gets no second one. The answer counts for the click and for the close, so the next menu opens as it should |

  - **None of these is `ok`, and none can become it.** Once the menu is closed, fleet-core's gate gives the click `replaced`, whatever comes after (read: `ClickGate::gone`, `barrier_answered`). The user's "not confirmed" is these two words. The script guide already says of both: "the server may have done it".
  - **The server's yes to the move itself isn't passed on as an answer.** It says the click was read, not what a plugin on the server did with it.
  - **What it's good for:** one act for each opening. A script puts its items in, closes, and looks at its inventory.
  - **Broken once:** answer the held question at the server's yes. Tests: `with items in a menu that keeps them no question goes out`, `closing the menu asks at once, and the answer counts for the click and the close`, `a held click never reads ok`.
- **What stays open:** a server that sets by itself exactly the distance asked for, while it is still busy with the click. Then an answer comes early. S7 names it, and I know no way to tell.
- **Broken once:** let a late reply answer the newest question. Test: `a reply that comes after the plugin gave up counts for its own click`.

### 2.3 A refused request taken back
- **What it does.** Today the plugin changes its own copy of the slots when it sends a request, and leaves the change when Geyser refuses. New: it notes what each touched slot held before. On a refusal it puts that back, but only where no later request or word of the server has touched the slot since.
- **Where:** `Clicks`, with a small class `Undo`.
- **The agent's side:** the bot reads `rejected`, as today, and now sees the true slots right away.
- **Broken once:** don't put the slots back. Test: `after a refused request every slot is as before it`.

### 2.4 A batch that ends where a putting down is refused
- **What it does.** A stack from slot to slot is two clicks at the server: pick up, put down. When the server shows a stack on the cursor during a batch, the second click was refused.
  - The rest of the batch isn't sent.
  - The stack goes back to its own slot, or to the bot's first free slot.
  - With no slot free it stays on the cursor, and nothing more is clicked.
  - The bot reads `rejected`.
- **Where:** `Shifts`.
- **The agent's side:** nothing new.
- **What stays open (S7, point 5):** when the server swaps the menu halfway, the stacks already on their way land in the new one. A Bedrock request doesn't name its menu.
- **Broken once:** go on with the batch. Test: `a refused putting down ends the batch and the stack goes back`.

### 2.5 The clicks a tick, told by the agent
- **What it does.** The agent says how many clicks a game tick may take before a batch's first shift-click. A stack costs two. So `per_tick` 10 is five stacks a tick, and at least one whole stack always goes.
- **Not told:** one stack a tick, the pace S7 measured. The guess from the clicks' timing goes.
- **Where:** `Shifts`, and `Tell` for the message (section 4).
- **The agent's side (G1, in fleet-mc):** one small message before the batch's first group.
- **Broken once:** ignore the number. Test: `a batch keeps to the clicks a tick it was told`.

### 2.6 Packet kinds dropped before they're read
**Dropped always,** since nothing in fleet-mc reads what comes of them:

| Kind | Why a bot has no use for it |
|---|---|
| `PLAY_SOUND`, `STOP_SOUND`, `LEVEL_SOUND_EVENT` | sounds, dropped since part 0 |
| `SPAWN_PARTICLE_EFFECT`, `LEVEL_EVENT_GENERIC` | particles |
| `PLAYER_SKIN` | other players' skins |
| `ADD_PAINTING` | paintings |

ViaBedrock itself already drops 21 more kinds unread (camera, emotes, fog, the Education Edition's).

**Not dropped, on purpose:**
- the sidebar's four kinds and the player list: P18.11 reads a server's sidebar
- `BOSS_EVENT`, `SET_TITLE` and chat: a script may read them
- `LEVEL_EVENT`: it also carries the weather
- `ANIMATE`: it also wakes the bot from a bed
- `UPDATE_ATTRIBUTES`: health and hunger

**The harmless warnings by the hundred** (teams, floating texts) stay. They come from kinds the sidebar needs.

- **Where:** `Unread`, in place of `Sounds`.
- **Counted by kind, and the agent is told** (the user's addition): a message at most once a minute, part F of section 3a. It holds for these seven kinds and for D7's nine.
- **The container's own log** gets one line for each kind and connection, at the first one. Never a line for each packet: a server could fill the log with them.
- **Broken once:** take one kind off the list. Test: `each kind on the list is dropped and nothing of it is read`. Count two kinds as one: `each kind has its own count`. Tell at every packet: `the counts are told once a minute at most, and at the end`.
- **More than the list says:** see D7, a guard for one unreadable packet.

### 2.7 A drop from the hand, a click beside a menu (part 0)
- **What it does.** It is built: `Drops` sends both itself. What is missing is proof offline.
- **New:** a drop with an empty hand, or in a state the plugin doesn't know, sends nothing, and the bot gets its slot as it really is. It never looks like a drop that worked.
- **The agent's side:** nothing.
- **Broken once:** swap the order of the two halves. Test: `the hand's half comes first and the ground's second` (exists).

### 2.8 A minecart's height (part 0)
- **What it does.** It takes 0.35 off a minecart's height before ViaBedrock reads the packet. So ViaBedrock's own copy is right too, and a bot in the cart sits where the server has it.
- **Which packets:** `ADD_ENTITY`, `MOVE_ENTITY_ABSOLUTE`, `MOVE_ENTITY_DELTA`. All three layouts read at `a85ab109`. In the last one the height is optional: without it nothing changes.
- **Which entities:** the minecart kinds alone, remembered by their number until they're gone or the world changes. fleet-mc rides nothing else (ADR-0026).
- **Where:** `Carts`, new.
- **The agent's side:** nothing.
- **Broken once:** leave out `MOVE_ENTITY_DELTA`. Test: `a cart keeps its height through every kind of move`.

### 2.9 A real transfer, and a move behind the same proxy

**How to tell them apart**

| | A real transfer | A move behind the same proxy |
|---|---|---|
| In one line | the server tells the client to dial another address | the connection stays, the world changes |
| The packet | **`TRANSFER`, and only that one:** an address, a port, a flag "reload world" | **`CHANGE_DIMENSION`:** once into another kind of world, twice in a row into the same kind |
| What comes with it | nothing. The connection is over for the server | `STOP_SOUND`, `PLAYER_ACTION` (the change is done), empty chunks, `SET_PLAYER_GAME_TYPE`, `GAME_RULES_CHANGED`, then the new chunks and `MOVE_PLAYER` |
| How I know | the packet's own description by Mojang: it sends the client to another game, or makes it "quit the world and rejoin". ViaBedrock's handler, read | Geyser's `JavaLoginTranslator` and `DimensionUtils`, read. The move itself is measured in S7 behind Velocity |
| Whose doing | a Bedrock server, a Bedrock proxy, or a Geyser with an add-on that sets the address (read) | Velocity's or BungeeCord's change of server, which Geyser turns into this |

- **The flag "reload world" changes nothing for us.** The server expects the client to leave and dial again. ViaBedrock ignores a transfer with the flag today, so the bot would stay with a server that thinks it's gone. The plugin takes both as a transfer.
- **A `/tpa` within one world** is `MOVE_PLAYER` alone. Into another world of the same server it looks like a move behind a proxy. **The two can't be told apart,** and don't have to be.
- **A Bedrock server that sends its first game packet again** is ignored by ViaBedrock, as it says the real game does (read).

**A third case, easily missed: a Java server's transfer.** When the server behind Geyser sends Java's own transfer, **Geyser without an add-on doesn't pass it on. It kicks,** with the game's text for `disconnect.transfer` and without the address (read: `JavaTransferPacketTranslator`). The bot then reads a kick, and by F's rule stops. The app can show that text, but no address, since none arrives.

**What the plugin does with a real transfer**
- It takes the place of ViaBedrock's handler, in every state. It reads the address and the port and nothing after them.
- It ends the connection with a reason of its own that carries both (part C). Nothing is dialled, ever.
- The address is put in lowercase and checked against the form of a server's host in part A. If it doesn't fit, it's left out, and the transfer still counts.
- **Broken once:** let ViaBedrock's handler have the packet. Tests: `a transfer ends the connection and names its address`, `one with the reload flag too`, `an address that isn't one is left out`, `nothing is dialled after a transfer`.

**What the plugin does at a move**
- The open menu is closed, each click on its way still gets its answer, and the question starts anew. That is there since S7.
- **New: what still waits in the plugin's own queue is thrown away.** Today it would go out to the next server.
- **New: it tells the agent** (part F, message 4), just before the new world.
- **What a script is told** of a menu that was open: `on_menu_close`, `on_click` with `replaced` for a click on its way, and `on_world_change` once. `on_menu_close` comes before `on_world_change` by the order of the packets. Where `on_click` falls I'd measure in the rig.

**A gap in the agent that this brought up (D15).** For Java bots the rule since P18.37 is: what a hook asked for on one server is never done on the next. **Over the chain that rule doesn't work today** (read, not measured; S7 says it was never tried through the chain).
- fleet-mc starts it at Java's new login or new configuration (`menu/mod.rs`). A move over the chain is a respawn to it, which does neither.
- So with `chat.send("sell"); hotbar.select(3); keys.drop.tap();` and a move in the middle, a bot could drop an item on the next server.
- The plugin can't close that alone, since the lines wait inside the agent. It can say when.
- **What stays open in any case:** something the bot sent before it heard of the move can still arrive on the next server. The same happens to a person playing.

**Following a transfer later: what it would need from the plugin.** Nothing new. The agent would take the address from the ending, hold it against the server list, fetch a new login, open a new gate and connect the bot again, and to the plugin that is an ordinary new connection with a new key. So three things have to stay true, and all three do: the ending names the address in full, a transfer can be told from a kick, and one login never serves two connections. Nothing in the plugin remembers the old server, so nothing stands in the way.

**The rig**

| | Can the rig make it? |
|---|---|
| A move behind Velocity | yes, by `/server` or by the server itself (`s7 connect`, which is there) |
| The same behind BungeeCord | yes, but its variant has no Bedrock chain yet |
| Java's transfer, which Geyser turns into a kick | yes, by the server's own `/transfer` command |
| A real transfer | not yet: it needs an add-on for Geyser of about 30 lines, in the rig alone |

**The user's three moves, with the real plugin (B2).** Each ten times, behind Velocity:
1. **While standing:** the server moves the bot, which does nothing.
2. **By `/tpa`:** a script sends the line, the rig's server waits 3 s and moves the bot to another player on the other server.
3. **With a menu open:** one that cancels, and one that keeps items with a stack in it. With and without a click on its way.

After each one: the proxy saw no second login; the bot is online; the same script goes on, with its variables; a menu opened afterwards takes a click and it reads `ok`; nothing was dropped or clicked on the new server.

**For the user's own checks of the early version:** "Cross a quadrant once, and once by /tpa. After each, the bot should still be online without a new start, and its mode still running. If it stopped instead, the app names the reason. If that is a transfer, it names the address too."

### 2.10 No look for a newer ViaVersion (B1)
From part A's coder, who tried it on a copy. I read the rest in ViaVersion at `5.13.2` and ViaProxy at `v3.5.1`.
- **What it does.** At each start ViaVersion asks its makers' server for a newer version. The plugin turns that off before it asks. ViaProxy's own look is off already, by `-DskipUpdateCheck=true`.
- **Why no settings file can.** On ViaProxy, ViaVersion takes the line `check-for-updates` out of what it read, and then reads the missing value as "on" [read, and tried by part A].
- **Where:** `Plugin`, a handler of `ProtocolTranslatorInitEvent`. It registers a step that calls `Via.getConfig().setCheckForUpdates(false)`.
- **It has to be the step, not the handler itself.** The order at a start [read]:
  1. the plugins are switched on
  2. the event: ViaVersion isn't there yet, and `Via.getConfig()` would throw
  3. ViaVersion reads its settings
  4. the registered steps run: **here it's turned off**
  5. ViaVersion looks, if it's on
  6. `ViaLoadingEvent`, the next event a plugin gets: too late
- **Nothing turns it on again.** Only a start looks. The console's `reload` would read the settings anew, but the keeper gives the console no input.
- **The agent's side:** nothing. The keeper keeps its kind "failed look for a newer ViaVersion", so a look that comes back has a name in the log.

**The test, in the image's build:** `the translator looks for no update`. Two real starts of ViaProxy with the image's own arguments, both without a network:

| | Start | What must be so |
|---|---|---|
| 1 | without our plugin and without the keeper | ViaVersion's line "Could not check for updates, check your connection." comes, within 60 s |
| 2 | the rehearsal of section 3: our plugin, the keeper | the keeper names no "failed look for a newer ViaVersion" |

- **Why start 1:** the look runs on a thread of its own, so its line could simply be late, or have a new text after a bump. Start 1 shows that the test would see it, and how long it takes.
- **Start 2 is judged at its end,** and never before twice the time that start 1 needed.
- **Start 1 has no keeper,** because the keeper ends a ViaProxy without our plugin.
- **Broken once, two ways:** leave the step out; do it in `ViaLoadingEvent`, which is too late. Both must turn start 2 red.
- **Not measured:** how fast the look fails in a build without a network. In the cage it failed at once (part A).

## 3. The login socket

### Where it listens, and who can connect
- **`0.0.0.0:25569`, TCP, in the translator's container.** The container has two interfaces: its loopback, and the cage's network `bedrock` (ADR-0070).
- **Only the agent can connect.** The network holds the agent and the translator, has no way out, and the host has no address on it (`gateway_mode_ipv4: isolated`). No port is published.
- **No TLS.** It would need a certificate handed to both containers, and whoever sits on this network already is the agent or the translator. The same goes for the Java port, which carries the bot's whole game in the clear. This gets a row in the threat model.
- **No Unix socket.** The two containers share no volume, by part A's design.

### The message
Its bytes, its answers and its times are in section 3a.
- **Time:** 5 s for the whole message. Then it closes without an answer.
- **Bounds:** 8 connections at once, 32 logins waiting. More are refused, never queued.

### The one-time key
- **Who makes it:** the agent, 32 bytes from `getrandom`, new for each connection.
- **How it travels:** raw on the socket; in the Java handshake as its 64 lowercase hex digits, as the host name. Hex has no case or punctuation that ViaProxy could change. ViaProxy cuts a `?` and keeps the rest (read).
- **What the plugin keeps:** its SHA-256, never the key.
- **How it's compared:** `MessageDigest.isEqual` against every waiting login, without stopping at a match.
- **How long it lives:** 10 s after "taken". It works once.
- **What an unknown, used or ended key costs:** that one Java connection. It's closed with a fixed text, nothing is dialled, and waiting logins aren't touched.

### One login, one connection
1. `PreConnectEvent` comes before anything is dialled. The plugin **refuses first,** and lifts the refusal only once a login is found.
2. Finding it takes it out of the waiting list in one step. Two connections with one key can't both get it.
3. The Java connection must come from the same address as the login did.
4. The login hangs on that one client connection. The server's address becomes the login's own sender with the gate's port.
5. The gate names the scheme in its first answer (3a, B). Without it no offer leaves.
6. The channel to the server gets the identity from the login. The name of the token's issuer becomes `https://authorization.franchise.minecraft-services.net/`, as ViaProxy sends it for a real account (read). The spike says `afkfleet-s7`.
7. At the Java login, ViaBedrock gets the token, the key and the device ID (`AuthData`), and the real server's name and port (`HandshakeStorage`), so its list of banning servers sees the real name.

**It fails closed in every case I found:**

| Case | What happens |
|---|---|
| The handshake asks for the server's status | refused. ViaProxy would otherwise ping the server for it |
| Our handler has a fault | the refusal stands. ViaProxy's event manager only prints a handler's fault and goes on |
| Our packet handlers can't be put in | no connection is let through. Today such a login would go out in the old form |
| The gate names no scheme, two, or another one | the question counts as failed, before the offer with the login's token leaves |
| Two logins name one gate port | the second is refused. The scheme could reach the wrong one otherwise |
| No `AuthData` at the login | refused. ViaBedrock would otherwise make up a login by itself |
| The plugin didn't load | ViaProxy runs on without it (read). So the start line's backend becomes a dead address, `127.0.0.1:1`. The health check knocks at both ports, so the container never reads as healthy |

### What is kept, and for how long

| What | Until |
|---|---|
| The one-time key's hash | claimed, or 10 s |
| Token, key, device ID, waiting | claimed, or 10 s |
| The same, on the connection | the Java login, or the connection's end |
| The transport's identity | the transport is up |
| `AuthData` with token and key | the login packet is sent. Then a stand-in takes its place |

- **The stand-in** holds the Xbox ID and the name alone, no key and no signature. It's needed because ViaBedrock writes the Xbox ID into every chat line (read).
- **A login nobody claims** is dropped after 10 s, and one is counted.
- **The honest limit.** The plugin overwrites its own byte arrays. Java's texts and numbers can't be overwritten, only let go. Until the memory is used again, token and key can still be in the process. The image writes no core file and no crash report, allows nobody to attach, and has no disk to write to (part A).

### Nothing of a login in a log line, an exception's text or a file
**How it's built:**
- **The plugin prints from a closed list.** `Say` has fixed sentences and no method that takes a text.
- **Every step that touches a login catches everything** and goes on with a fault of our own, without the first one's text or cause. The JWT library, the JSON reader and the key factory can all put parts of their input into a message.
- **ViaProxy's own endings carry exception texts to the bot** (read: `Connect failed: …` and `An unhandled error occurred …`, with every cause's message). That way runs past the keeper, straight to the agent. So the plugin replaces ViaProxy's session object by a subclass whose `kickClient` sends one of our fixed texts. ViaProxy offers an event for it.
- **ViaBedrock's own failure texts** still go through as they are. In what I read they hold no part of a login. The agent must never show or log them all the same (below).

**How the tests hold it:**
1. **Unit tests** hand in made-up logins, broken in every field, and collect all output, every exception and the answer. They look for the planted token, its three parts, the number in hex and base64, the one-time key and its hash.
2. **A rehearsal in the image's build, new.** The real ViaProxy, our plugin and the keeper run with `--network=none`. A small Java program plays the agent and the gate over loopback:
   - It hands in a planted login and joins with its key.
   - As the gate it takes the offer and checks its identity, so the login really was used.
   - Then it refuses the offer, and its refusal repeats the planted token.
   - It looks for the planted values in the text the bot got.
   - `check.sh` looks for them in what the keeper let out, and in every file under the translator's folder.
3. **The proof that it looks:** the same run once without the keeper and with a plugin that prints the login. It must be found.
4. **`Planted.java`** gets the plugin's new sentences and a planted number beside its planted token.
5. **A check over the plugin's sources:** only `Say` prints, and no fault of ours takes another one's text.

One thing I must try first when I build: whether the transport posts its offer where only a loopback exists. If it doesn't, step 2 ends at the status request, and the identity in the offer is checked in the rig instead.

## 3a. The protocol between agent, gate and plugin, version 1

This section stands alone. **G1's coder** needs A, C, D, F and G, **the gate's coder** needs B and D, and the plugin (B1) keeps all of it.

**The pairing in one line:** one attempt to connect has one login, one one-time key, one gate and one gate port, and none of them is used twice.

**One address for all of it.** G1 looks the translator's name up once for each attempt. It uses that one address for the login, for the Java connection and for the gate, which takes TCP and UDP from it alone. The plugin in turn dials the address the login came from. So the gate has to listen on the address the agent reaches the translator from, as C1 plans it.

### The order

| # | Who | What |
|---|---|---|
| 1 | the runtime | gets the login from fleet-server, as it gets a Java session today: before `connect`. One that ends within the connect timeout is refused (ADR-0071) |
| 2 | G1 | **opens the gate** for the bot's server. It gives a port, or an error of its own, and then nothing else happens |
| 3 | G1 | makes the one-time key, 32 bytes from `getrandom` |
| 4 | G1 → plugin | **hands the login over** (A) and reads one byte. Anything but 0: drop the gate, forget the login |
| 5 | G1 | wipes the token and the private number |
| 6 | G1 → translator | connects the bot at once to port 25568, with the key's 64 hex digits as the handshake's host |
| 7 | plugin → gate | **the question** (B). The gate asks the server and names the scheme |
| 8 | plugin → gate | **the offer** (B). It carries the login's token. The gate closes its TCP port after the answer |
| 9 | plugin | writes the login: the scheme from 7, the server's host and port from 4 |
| 10 | G1 | on any end, reads how the connection ended (C) and drops the gate. A new try starts at 1 |

**This differs from C1's step 0,** which opens the gate before the login is fetched (D13).

**Never write the key** into a log line, an address or a span. From step 6 on it is the handshake's host, so whatever logs a server's name must not see it.

### A. Handing the login over: agent → `translator:25569`, TCP

One message a connection, then one byte back, then the plugin closes. Numbers are big-endian.

| Field | Bytes | Rule |
|---|---|---|
| magic | 4 | `AFKT` |
| version | 1 | 1 |
| one-time key | 32 | random |
| gate port | 2 | 1 to 65535: the gate opened for this one connection |
| server port | 2 | 1 to 65535: the real server's, 19132 filled in where the bot's address names none (`port_on(Edition::Bedrock)`) |
| server host | 1 + n | n 1 to 253, the bot's own `Host` as text: a name in lowercase, an IPv4 address, or an IPv6 address **without brackets** |
| device ID | 16 | a UUID, not nil |
| private number | 48 | P-384, highest byte first, 1 to below the curve's order |
| token | 2 + n | n 1 to 16,384, visible ASCII |

- **The host is the name from the bot's address,** never the address the gate found for it. ViaBedrock's list of banning servers and the login both need the name.
- **The plugin never looks it up.** A name may hold `a` to `z`, `0` to `9`, `-` and `.`. An IPv6 address may hold hex digits, `:` and `.`, and has to read as one. A port, a scheme, a path or a bracket is refused.
- **Not in the message:** the gate's address (above), the scheme (it isn't known yet), the gamertag and the token's end (the plugin needs neither).
- **The largest message is 16,745 bytes.** Each length is checked before anything is stored. One byte more after the token, and it's refused.

| Answer | Meaning | What G1 does |
|---|---|---|
| 0 | taken | goes on with 6 |
| 1 | not readable, or a field outside its rule | a fault of ours: a normal failed try |
| 2 | another version | the translator is older or newer than the agent: say so, try slowly |
| 3 | the key and the token don't belong together, or the token isn't one | a normal failed try, with a new login |
| 4 | full | the normal wait, then a new try |
| 5 | this one-time key or this gate port belongs to another login right now | the same as 4 |
| 6 | the server is on ViaBedrock's list of servers that ban | don't try again by itself: a person decides |
| closed without a byte | the 5 s were over, or a fault | the same as 4 |

**"Belong together"** is checked without curve arithmetic of our own. The plugin signs random bytes with the private number and verifies them with the public key in the token's `cpk`.

### B. The gate's HTTP: plugin → `<agent>:<gate port>`

Plain HTTP/1.1. Two requests in this order, each on a TCP connection of its own, never at the same time.

**1. The question.** Its query has these three names in this order, and nothing else:
```
GET /v1/join?version=1.26.70&protocol=2259&id=1234567890123456789 HTTP/1.1
Host: 192.0.2.2:40001
Accept: application/json
```

| Part | Form |
|---|---|
| `version` | 1 to 16 digits and dots. ViaBedrock's own number, so it changes with each release |
| `protocol` | 1 to 6 digits, the same |
| `id` | 1 to 20 digits, new for each connection |

The gate checks the form and asks the server with the same three, in the same order. **It must not hold today's numbers,** only the form.

**The gate's answer, when the server said yes** (any 2xx):
```
HTTP/1.1 200 OK
afkfleet-scheme: https
Content-Length: 0
Connection: close
```
- **`afkfleet-scheme` is `https` or `http`,** in lowercase, exactly once: the scheme in which the server answered this question, and in which the offer will go to it.
- **The gate writes the header itself.** It passes no header of the server's on, so a server can't set it.

**2. The offer:**
```
POST /v1/join/1234567890123456789 HTTP/1.1
Host: 192.0.2.2:40001
Content-Type: application/sdp
Accept: application/sdp
Content-Length: 2214
```
- **The number is the question's `id`** [read]. The gate can refuse another one.
- **It's never larger than about 24 KiB,** with the longest token allowed (worked out from how the transport packs the token: base64 of a JSON text). C1's 32 KiB is enough.
- **The answer:** 200, `Content-Length`, `Connection: close`, and a body whose first two characters are `v=`. With anything before them the transport reads it as a refusal [read].

**A refusal, to either request:** any status from 400 to 599, with an empty body. The plugin makes no difference between them. **The gate stores its reason before it sends the status,** so that it's there when G1 asks (C).

**Three points the gate's coder would otherwise find out late:**
- **`Connection: close` on every answer.** All bots' connections share one HTTP client in the translator [read: `HttpSignalingSettings.DEFAULT` is one object]. It keeps an open connection for the next request to the same address and port. An offer sent into one that's just closing would fail, and Java doesn't send a POST again by itself [as I know Java, not tried].
- **An `Upgrade: h2c` header may come.** Java's client offers HTTP/2 over plain HTTP by default [as I know Java]. The plugin turns that off for both requests, but the gate should ignore it all the same.
- **No TLS greeting should come any more.** The transport asks over HTTPS first. The plugin answers that itself with "no TLS", and the transport goes on to plain HTTP at once [read]. So nothing hangs on how Java takes a closed greeting, which C1's plan names as unproven. The gate should still read a greeting and close: the rig's old plugin sends one, and so might a new release.

**What the plugin does with the scheme:**
- It keeps it with the connection whose gate port the question went to. All connections share one HTTP client, so the port is what tells them apart. That's why one gate port belongs to one login at a time (answer 5): from "taken" until the connection to the server stands or has failed, or the login ran out.
- **Without the header, with two, or with another value, the question counts as failed.** That is before the offer, so the login's token goes nowhere. The bot reads `fault`.
- The login then says `<scheme>://<host>:<port>:<port>`, as the real game does (S7). An IPv6 address goes in brackets there [assumed; nobody has seen the real game do it].

### C. How the bot's connection ends

| The disconnect | It means |
|---|---|
| a key of Minecraft's own | the server put the bot off, for a known reason (`Kicks`' closed list) |
| the key `afkfleet.kick` with one text | the server put the bot off, in these words |
| a plain text `afkfleet-translator: no login` | the key was unknown, used or over |
| `… not ready` | our handlers couldn't be put in: another ViaProxy than ours |
| `… no connection` | the gate refused, or the way to the server didn't come up. **G1 asks the gate for its reason.** If it has none, UDP didn't get through |
| `… fault` | a fault in the translator, a packet it can't read among them |
| **the key `afkfleet.moved`** with two texts, the address and the port, or with none | **a real transfer** (2.9). The address is a name, an IPv4 or an IPv6 address of at most 253 characters, the port 1 to 65535. With no texts, what the server named wasn't an address. **A server's text:** it's shown as text and never dialled |
| **anything else** | the translator's own words: a lost connection. **Never shown, never logged** |

A server can't write ours: its words always come inside `afkfleet.kick`.

**A transfer counts like a kick:** the bot stops with that reason and doesn't join again by itself. The key carries reason and address in one piece, so neither can get lost without the other.

### D. The times

| What | How long | Who counts |
|---|---|---|
| the login's message and its answer | 5 s | G1 and the plugin, each |
| from "taken" to the Java connection | 10 s | the plugin |
| from opening the gate to the question | 20 s | the gate. Hand-over and claim take 15 s at most, so it fits |
| the question and the offer with their answers | 7 s | the gate, from the question's first byte |
| the whole way to the server | 8 s | ViaProxy (`connect-timeout`) |
| everything from step 2 on | 30 s | the runtime's `connect_timeout` |

At the very worst 23 of the 30 s are gone when the server is reached. G1 connects right after the "taken", so in practice it's far less.

### E. Who tests what

| Side | Its double for the other side | What it holds |
|---|---|---|
| plugin | a small gate in Java that writes exactly B's answers | the two requests as written here; the scheme reaches the right connection |
| gate (C1) | a client that writes exactly B's requests, and one with `Upgrade: h2c` | the form, the header, the refusals, `Connection: close` |
| G1 | a socket that answers each byte of A | the message as bytes, the order, the wiping, the pairing |
| the rehearsal | the real plugin, a small gate | A and B together, in the image's build |
| the rig | nothing is a double | all of it, with Geyser |

**In git** it goes into `translator/protocol/`: this text as `README.md`, one login message as a file of hex digits, and B's four texts as files. All three sides' tests read the same files, so none can drift alone (D14).

### F. The channel `afkfleet:translator`

A plugin message inside the bot's own Java connection. It comes in order with the game, needs no second socket, and belongs to one bot by itself. Numbers are big-endian. The first byte says which message it is.

| Direction | First byte | Then | When |
|---|---|---|---|
| to the agent | 1 | the window's kind, by ViaBedrock's name (`ANVIL`), at most 32 letters | the server opened a window that isn't a chest, and it was closed again |
| to the agent | 2 | 0 not known yet, 1 yes, 2 no | whether the server answers the question, at each change |
| to the agent | **3** | how many entries (1 byte, 1 to 32), then for each: the kind's number (1 byte), its count since the last such message (4 bytes, stops at the largest number) | packets were dropped: at most once a minute, only the kinds that had any, and once more before an ending the plugin writes |
| to the agent | **4** | nothing | the bot is being put into another world, maybe on another server: right before the new world |
| to the plugin | 1 | clicks a tick, 1 to 36, or 0 for the default. 1 counts as 2 | before a batch |

**The kinds' numbers.** They are fixed, and a number is never used for another kind later.

| Dropped always, unread | | Dropped because it couldn't be read (D7) | |
|---|---|---|---|
| 1 | `PLAY_SOUND` | 33 | `ADD_ENTITY` |
| 2 | `STOP_SOUND` | 34 | `ADD_PLAYER` |
| 3 | `LEVEL_SOUND_EVENT` | 35 | `ADD_ITEM_ENTITY` |
| 4 | `SPAWN_PARTICLE_EFFECT` | 36 | `SET_ENTITY_DATA` |
| 5 | `LEVEL_EVENT_GENERIC` | 37 | `MOB_EQUIPMENT` |
| 6 | `PLAYER_SKIN` | 38 | `MOB_ARMOR_EQUIPMENT` |
| 7 | `ADD_PAINTING` | 39 | `ANIMATE` |
| | | 40 | `BOSS_EVENT` |
| | | 41 | `LEVEL_EVENT` |

- **The largest message is 162 bytes.** The agent drops a longer one, and one it doesn't know, and counts them.
- **No text of a server's is in any message.** The names above are ours, and only their numbers travel.
- **A server can't forge one.** No Bedrock packet becomes a Java plugin message in ViaBedrock (read), and a test goes over the whole table to hold that.
- **When a connection just breaks,** the counts of its last minute are lost.
- **A refused request gets no message.** The bot reads `rejected`, which is what a script needs. The keeper counts them.
- **An agent that doesn't read these messages loses nothing but them.** fleet-mc has no code for plugin messages today, so G1 adds it.

### G. The list for G1

1. **Read the channel** in fleet-mc, with the bound above.
2. **Add up message 3** for each session, by kind.
3. **Log it** (D16), in the agent's own names for the kinds, never a text from outside:
   - `warn`, once for each kind and session, at the first packet that couldn't be read.
   - `warn`, once for each kind and session, when one minute has more than 10,000 of a kind. The rig's lively stay had about 1,400 sounds a minute (331,500 in four hours, S7).
   - `info`, the sums by kind: once an hour if there were any, and at the session's end.
4. **At message 4 do what a new configuration does for waiting acts** (D15): whatever a hook asked for before it is refused with "the bot wasn't in a world". **Don't start the count of answers anew:** the plugin still answers each question that was out.
5. **Read `afkfleet.moved`** as a reason of its own: the bot stops, doesn't join again by itself, and the address goes on as a server's text. Who sees it, the admin alone, is E1's.
6. **Java's transfer, which Geyser turns into a kick,** stays a kick, and must not land on F's list of kicks that are tried again.

## 4. What the plugin tells the agent

**By the game itself,** as today: a click's fate (the menu's content, then the reply to the statistics request), a closed menu, a kick.

**By a small message inside the bot's own Java connection.** All of them are in section 3a, part F.

## 5. What a new release breaks

Most likely first:

| What may move | Why | What tells |
|---|---|---|
| Packet numbers and layouts, `ProtocolConstants` | each Bedrock protocol | the build; tests that write each packet our handlers read and let ViaBedrock's own type read it back |
| `Container`, `InventoryTracker`, `ChestContainer` | ViaBedrock's own menu work is an open draft (#276) | the build; the menu tests |
| `LoginPackets`, `SkinProvider`, `AuthData` | the login's form went out of date once already | a test over the claims' names: a new or missing one fails |
| The names of Java's packets (`v26_3to26_4`) | each Minecraft version | the build |
| `HttpSignalingSettings`, the transport | a snapshot version in ViaProxy 3.5.1 | the status request's tests, the rehearsal |
| ViaProxy's events, session class and `kickClient` | its next release | the build, the rehearsal |
| ViaVersion's look for an update: its setting, when it looks, the text of its failure | rarely | the build; the start without our plugin (2.10) |
| ViaVersion's two private tables | rarely | a test that puts all handlers in on the pinned jar |
| ViaBedrock leaves ViaProxy's jar | announced (ADR-0067) | the build |

- **New test, `every inside the plugin uses is where it was`:** one list of each private member and each of the 17 handlers with its state. It names what moved, instead of a stack trace.
- **What no test in the build tells:** whether Geyser and a server still behave the same. Only the rig does.
- Two private members go: with the scheme from the gate, the plugin no longer reads `signaling` and `secure`.

## 6. The tests

### In the image's build: offline, seconds
**The login**
- `a login is taken and answered with 0`; `the example message reads as written`
- `a message is refused:` magic, version, each length, a byte too many, a host with a port, a scheme or a bracket, a nil device, the number 0, the curve's order, a token with a space, a token without `cpk`, a key of another pair
- `the socket never reads past its bound`; `a slow message is cut off`; `the 33rd waiting login is refused`; `the 9th connection is refused`
- `a key works once`; `of two connections with one key, one gets the login`; `a login ends after 10 s`; `a key from another address is refused`
- `an unknown key is refused and nothing is dialled`; `a status handshake is refused`; `a fault in our handler refuses`; `without our handlers nothing is let through`; `a login without its data is refused`
- `after the login neither token nor key is on the connection`; `a chat line still has the Xbox ID`
- `ViaBedrock's list sees the server's own name`; `a server's name is never looked up`; `an IPv6 server reads as one`
- the gate: `the two requests are written as in the protocol`; `no TLS greeting reaches the gate`; `the login names the scheme the gate told`; `two at once each get their own scheme` (the answers come in the other order); `without a scheme, with two or with another one no offer leaves`; `a gate port belongs to one login at a time, and is free again after`; `a refusal of the gate ends as no connection`
- `nothing of a login is in any output, fault or ending`, for every case above

**Endings**
- `ViaProxy's own endings are our fixed texts`; `a server's words come inside our key`; `a server can't write one of our texts`
- `each known kick has its Java key` (the closed list, new as a test); `a kick prints nothing of its words`
- `a transfer ends the connection and names its address`; `one with the reload flag too`; `an address that isn't one is left out`; `nothing is dialled after a transfer`

**Play**
- the question: `a reply answers its own question`; `a late reply counts for its own click`; `silence asks again with another distance`; `no free distance waits`; `the server's own change is no answer`; `after the fallback the distance is tried again`; `a new world starts anew, and each question still gets its reply`
- clicks: one test for each kind of click with the request it becomes, and the refused ones; `after a refused request every slot is as before it`; `a slot the server changed since isn't put back`
- batches: `slot to slot, one request a stack`; `a batch keeps to the clicks a tick it was told`; `untold, one stack a tick`; `a refused putting down ends the batch and the stack goes back`; `with no slot free it stays on the cursor`; `a closed menu ends the batch`; `never two takes in one request` (no groups)
- menus: `the filler rows are left out`; `a window that isn't a chest is told and closed`
- `each kind on the list is dropped and nothing of it is read`; `every other kind keeps its handler`; `each kind has its own count`; `the counts are told once a minute at most, and at the end`; `each of the nine kinds that can't be read is dropped and counted`; `any other kind that can't be read ends the connection`
- a held question: `with items in a menu that keeps them no question goes out`; `closing the menu asks at once, and the answer counts for the click and the close`; `a held click never reads ok`
- a move: `what waits in the queue is thrown away at a move`; `each question that was out still gets its answer`; `the agent is told before the new world`
- `a cart keeps its height through every kind of move`; `nothing but a cart is moved`; `a cart that is gone is forgotten`
- the four tests for drops, plus `an empty hand drops nothing and says so`

**The whole:** the rehearsal of section 3, `the translator looks for no update` (2.10), and `every inside the plugin uses is where it was`.

The rules in section 2 and each refusal in section 3 are broken once. I'd record each red run.

### In the rig, with the container slot, last
The rig runs the product's image in place of its own translator. A small tool of the rig makes made-up logins and hands them over as G1 will.
- `gate.sh`: joining through the gate, four planted addresses refused, a listed server refused
- `hands.sh`, `sell.sh`: drops, and the sell button with every item counted
- `far.sh`: 50 and 150 ms away, a slow server, one that changes its distance, one that swaps the menu halfway
- `kicks.sh`, `world.sh`: kicks by their keys, a new world
- **new, the user's three moves** (2.9): while standing, by `/tpa`, with a menu open. `cross.sh` has no Bedrock chain today, so this is a script of its own
- **new, a real transfer** and Java's transfer, with a small add-on for the rig's Geyser
- one ride in a minecart: the bot's height is the server's
- one shortened stay with animals, instead of four hours

## 7. Files, size, and the cut

ADR-0067 says "the Java folder alone". That isn't quite enough: the image, the keeper and two tests name the spike's plugin.

| Files | What |
|---|---|
| `translator/plugin/` | the plugin, now `afkfleet.translator`, and its tests |
| `translator/protocol/` | new: section 3a as its README, the example message, the four HTTP texts |
| `deploy/docker/translator.Dockerfile` | the new names, no `ENV`, port 25569, the dead backend address, both ports in the health check, the rehearsal |
| `translator/keeper/src/` (`lines.rs`, `run.rs`, `health.rs`) | the plugin's new name and sentences, a second port to knock at |
| `translator/planted/` | the new sentences, the rehearsal, the start without our plugin (2.10) |
| `scripts/translator.test.mjs` | the start line it holds word for word; only `Say` prints |
| `docs/threat-model.md`, a new ADR, `Plan.md`, `docs/development.md`, `translator/README.md` | records |
| `spikes/s7-bedrock/` | the rig's tool for made-up logins, the switch to the product's image |

**Too big for one review. Two pull requests:**

| | Holds | About |
|---|---|---|
| **B1, the login** | the new names, the socket, failing closed, the endings and kicks, the messages' channel, the example message, the rehearsal, no look for an update (2.10), the keeper, the ADR, the threat model | 2,900 changed lines, half of them tests; 14 commits (with 2.10, the gate's part, a transfer's ending and the channel's format) |
| **B2, the play** | the question, taking back, batches and their pace, the dropped kinds, the cart, drops, groups out, then the rig | 2,450 changed lines, half of them tests; 11 commits (with the counts, the held question, the moves) |

- **B1 first.** It's what the security review needs whole, and G1 can start against it.
- The new names are a commit of their own with moves alone, so the rest reads as a diff.
- B1 alone must not ship: until B2 the plugin plays as the spike did. No agent says it has a translator before G1, so nothing can use it.

## 8. What needs deciding

**D1. The gate tells the scheme in a header.** C1's plan says the same, so this only needs your yes. The server gets one question, as from the real game, and its form stays in one place, the plugin.

**D2. One gate port for each connection, at the address the login came from.** C1's plan says the same. Your yes is enough.

**D13. The gate is opened after the login is there, not before.** Here the two plans differ. C1 opens it first, so that a wrong name costs no login. Recommended: after.
- The runtime fetches the login before it calls `connect`, and waits up to 150 s for it [read: `RuntimeConfig`]. A gate that's open waits 20 s and would be gone.
- The price: a server whose name or address is refused costs one login for each try, with the runtime's growing waits between them.
- The other way needs a new step in the runtime, before the login. If you want it, it should only judge the name, and the gate still opens later.
- **As far as I can see C1's code stays as planned.** Only its step 0 and the sentence about the login change.

**D14. Who brings `translator/protocol/`.** C1's plan leaves `translator/` alone until you say so. Recommended: B1's first commit brings it. C1's tests hold the four HTTP texts word for word from section 3a until both are merged, then they read the files.

**D3. The gamertag and the token's end aren't handed over.** Recommended: yes. The plugin needs neither.

**D4. Plain TCP inside the cage.** Recommended: yes, with a row in the threat model.

**D5. The server's kicks are marked, and all else counts as the translator's own ending.** Recommended: yes. Today the two look the same to the agent: a fault in the translator would stop the bot as a kick does, by F's rule. F and G1 would build on it.

**D6, decided, with the user's addition.** No `/geyser statistics` while the bot's items lie in a menu that keeps them. It's asked the moment the menu is closed (2.2).

**D7, decided, with the user's addition.** One packet of nine kinds that can't be read is dropped, and any other kind still ends the connection. Counted by kind, and told to the agent (3a, F).

**D8, decided, with the user's additions.** A real transfer ends the connection, names its address, and is never followed (2.9).

**D15. New: the agent's rule for a move doesn't work over the chain** (2.9, last part of "at a move"). Recommended: message 4 and point 4 of the list for G1.
- It's small on both sides, and has to be there before a script that drops or sells runs on a network with several servers.
- The other way: fleet-mc takes every respawn of a Bedrock bot that isn't after a death as a move. That needs no message, but fleet-mc would have to know the edition and guess.
- The price of both: after an ordinary portal, too, an act that was still waiting is refused. It's the safe side.

**D16. New: what the agent logs of the counts** (3a, G, point 3). Recommended: as written there. The 10,000 a minute is my number, and I'd check it in the rig.

**D9. `per_tick` counts clicks, so two for each stack.** Recommended: yes, it's what the server sees. The other way, stacks, doubles what a script's number means there.

**D10. Names.** Recommended: the package `afkfleet.translator`, as the harness has `afkfleet.harness`, and the plugin `afkfleet`.

**D11. The files outside the Java folder** in section 7. Recommended: yes. Without them the image doesn't build.

**D12. Two pull requests,** as in section 7. Recommended: yes.
