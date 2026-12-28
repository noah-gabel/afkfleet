# 0066. A kick in a proxy's words is read for what the server said

- **Status:** Accepted. The user approved the task on 2026-12-28 (Plan.md, P18.41); what it left open is decided here under ADR-0025
- **Date:** 2026-12-28
- **Related:** Plan.md P18.41, P18.40; [spike S7](../spikes/S7.md) ("Behind a proxy": what a Velocity proxy sends, measured); [ADR-0008](0008-azalea-integration.md) (§6, the kick keys and their classes), [ADR-0010](0010-fleet-core-conventions-and-phase-2-refinements.md), [ADR-0013](0013-fleet-runtime-conventions-and-phase-4-refinements.md) (conflict texts, the owner's own list), [ADR-0062](0062-a-packet-azalea-cant-read.md) (a kick azalea can't read)

## Context
A kick is classified by its translation key, never by its words (ADR-0008, §6), and fleet-mc took that key from one place, the text's root. A server behind a proxy says the same key, but the proxy puts a sentence of its own in front: "You were kicked from lobby: …", "Unable to connect to lobby: …". The root is then that sentence, a plain text without a key, and every kick of the server's read as a passing fault:

- **A ban, an IP ban and the whitelist** never stopped the bot. It knocked again every 2.5 to 5 minutes, without end (S7).
- **A second login that the server sees** (someone logs in with the bot's account through another proxy of the same network) read as a passing fault too. So the bot came back and put the human off, against the fleet's own rule never to reconnect against a duplicate login. Measured with two Velocity proxies in front of one server: the bot was back after 9 seconds, and the human was out.

The server's key is still in the text, as one part behind the proxy's sentence.

## Decisions

### K1. A key counts in two places, and nowhere else
1. **At the text's root,** as before.
2. **In a root of plain words with exactly one translation among its direct parts:** that part's key is the kick's.

What that leaves out, on purpose:
- **A root of any other kind** (a key bind, a score, a selector, an NBT path, an object) has no key, whatever its parts are, and a root that is a translation never looks at its parts.
- **Two translations among the direct parts** are no key, the same one twice and one that isn't a valid key included: nothing says which of them the server meant.
- **A part of a part, an argument of a translation, and what a text shows or runs under the cursor** are never looked at. Neither are the words themselves.
- The direct parts beside the one translation may be anything. They're the proxy's words, before it, after it, or each a part of its own.

fleet-mc finds the key (`events/map.rs`, `kick_key`), and fleet-core goes on deciding what it means. The whole text stays the shown message.

### K2. The wrapped key means what the bare one means
While connecting and while online: a ban and the whitelist stop the bot, a second login pauses it for the human, a refused version fails it, and a key that is unknown or passing stays a passing fault. One class reads oddly behind a proxy: a wrapped `multiplayer.disconnect.unverified_username` makes the bot fetch a fresh session at once, and a second one fails it with the advice to link the account again, though there the proxy did the sign-in. No ordinary set-up is known to send it. There's no new value in the API, the protocol or the database, and nothing new in the app: the owner sees what they'd see without a proxy.

### K3. The proxy's own refusals stay passing faults
"You are already connected to this proxy!", "You are logging in too fast, try again later.", "Proxy shutting down.", "Your connection to lobby encountered a problem." and the like are the proxy's own words without a key.

"Already connected" isn't read as a second login, for two reasons. The proxy turns the newcomer away, so the bot's tries put nobody off. And after a dropped connection the proxy can still hold the bot's own old session, so the bot would pause for a human who isn't there. An owner whose network means a second login by some text puts it on the server's list of conflict texts (ADR-0013), which works on the whole message as before.

A proxy that puts the *older* session off itself (Velocity's `kick-existing-players`, which works with real accounts only, and Gate's setting of the same purpose) sends Mojang's own key at the root, and that has always been read. **A plugin that does the same in words of its own isn't read** (see "What stays unread").

## The shapes the proxies send
"Measured" is what Velocity 4.4.1 sent in spike S7's rig, with its default texts, on the direct way (P18.40, and P18.41 with the rule built); "read" is the proxy's source on 2026-12-28.

| Proxy | When | The text | The key counts | |
|---|---|---|---|---|
| Velocity 4.4.1 | the server refuses the login | `"Unable to connect to lobby: "` and one part, the server's text | yes | measured (ban, IP ban, whitelist); read, `ConnectedPlayer.java:743` |
| | the server kicks a bot that is on | `"You were kicked from lobby: "` and one part, the server's text | yes | measured (ban, IP ban, a second login through another proxy, `/kick`, the server stops); read, `ConnectedPlayer.java:734` |
| | either, and the server's text is itself unstyled words with parts | the server's words joined to the sentence, and their parts now the root's: `"You were kicked from lobby: Put off by "` and one part | yes, if one of them alone is a translation | measured (below, the detour); read, Adventure 5.2.0's `ComponentCompaction` |
| | `kick-existing-players` puts the older session off | the bare key `multiplayer.disconnect.duplicate_login` | yes, at the root | read, `VelocityServer.java:756` |
| | **an owner's own sentence with one part in another colour** (its texts are MiniMessage since 2026-01-25), say `<red>Kicked from <arg:0></red><newline><gray>Reason: <arg:1>` | `"Kicked from lobby\n"` and one part, `"Reason: "`; the server's text is a part of that part | **no** | read, not run: Adventure 5.2.0 joins a part into the one above it only where both have the same style (`ComponentCompaction.java:99`), over the finished text (`MiniMessageParser.java:191`) |
| | its own refusals | words alone | no | measured |
| Velocity before 2026-01-25 (its pull request 1108) | both of the first two | an empty root, and as its parts `"You were kicked from "`, the server's name, `": "`, the server's text | yes | read: the old texts at `7ffa43f0`, and how Adventure fills them (`TranslatableComponentRenderer`) |
| BungeeCord (`fb69b557`) | the server kicks a bot that is on | the server's text as it came, nothing in front | yes, at the root | read, `DownstreamBridge.java:663`, `TextComponent.fromArray` |
| | **the server refuses the login** | **words alone:** "Kicked whilst connecting to lobby: You are banned from this server". BungeeCord turns the server's text into a string first, so the key is gone | **no** | read, `ServerConnector.java:503` |
| | a second login at the proxy | words alone, to the newcomer: "You are already connected to this proxy!" | no | read, `InitialHandler.java:489`, `:667` |
| Waterfall (`b38e46ec`, no longer maintained) | all of these | BungeeCord's: none of its 54 patches changes the text of a kick | as BungeeCord's | read, all of them |
| Gate (`3139be0b`) | the server refuses the login | `Can't connect to server "lobby": ` and one part, the server's text | yes | read, `switch.go:411` |
| | the server kicks a bot that is on | `"The server you were on kicked you: "` and one part, the server's text | yes | read, `switch.go:402` |
| | a second login at the proxy | words alone, to the newcomer: "You are already connected to this server!" | no | read in the review of 2026-12-28 |
| ValioBungee, once RedisBungee (`4221ebb8`), a plugin that links several Velocity or BungeeCord proxies | **a second login through another proxy; `kick-when-online` is on by default** | **words alone, to the older session: "You logged in from another location!"** It puts the older session off itself, before the server behind sees the second one | **no** | read: `config.yml:75`, `VelocityPlayerDataManager.java:105`, `BungeePlayerDataManager.java:106`, `lang.yml:40` |

**An owner can change Velocity's sentences, and can hide the key by it.** As long as the sentence has one style and the server's text goes in as it is, the key is a direct part of a root of words, with words around it or not: Velocity's own texts in every language it ships are like that (the two sentences read in each), and so is a sentence in one colour, or a tag around the server's text alone (`<white><arg:1>`). A sentence that puts the server's text into a styled part together with other words, as in the table's row, sends it a level deeper, and nothing is read. Gate's two sentences are constants in its code (`switch.go:412`, `session_client_initial_login.go:601`): no owner changes those.

## Who can put a key there
**The new place gives next to nobody a power they didn't have.** Whoever writes a kick's text as components can already put any key at its root:
- **the server and its plugins,** and **the proxy and its plugins.** Each can also simply ban the bot.

Two exceptions are known, both small: staff who may kick but not ban (the roundabout way below), and, reasoned only, a plugin that puts the *name* of an item or an entity into its kick as a component ("Kicked for holding …") and so passes on what a player in creative mode wrote there. In survival a name is always plain words.

**Who writes words into a kick can't write a key:**
- **A player's name** arrives as plain text. A name that spells a key is a word.
- **An operator's `/kick` words** are plain text, one string at the root.
- **Chat** never becomes a kick.

One roundabout way exists, measured on Paper with Velocity in front and without a proxy. Minecraft puts the names of entities in place of a selector (`@e[…]`) in an operator's words, and an entity's name can be a translation if somebody gave it one by command or in creative mode. An operator who kicks the bot with such a selector gives the text a translation as a direct part. Until now such a kick was a passing fault; now it can stop or pause the bot, until someone resets or resumes it. It takes the right to kick and the right to use selectors, which Paper gives separately (`minecraft.command.selector`), and an entity named by command or in creative mode. An operator has both and can ban the bot anyway; a permission plugin can give a moderator both without `/ban`. That is staff of the server the bot is a guest on, so it's accepted.

Behind Velocity that part would be a part of a part, but Velocity joins the server's unstyled words to its own sentence, and the part moves up with them. So **"a part of a part is never looked at" is about the text as it arrives:** a proxy can lift a server's nested part to the root before that. Only the server and its plugins write such a text, so it gives nobody else a key. BungeeCord and Waterfall pass a kick on untouched while the bot is on (read, `DownstreamBridge.java:675`), so the roundabout way counts there as it does without a proxy.

**What a wrong reading costs,** either way: a bot that stops or pauses until someone resets or resumes it, or one that tries again after a wait. No reading of a kick gives anyone access to anything.

**The tests** hold both halves. `map::tests::a_kick_in_a_proxys_words_is_read_for_what_the_server_said` has each shape of the table that carries a key, the roundabout way's measured one among them, `map::tests::a_key_in_any_other_place_leaves_a_kick_passing` the styled sentence that hides it, and `kick::tests::a_kick_in_a_proxys_words_ends_the_session_as_the_servers_kick` the bytes of one in each state of the connection, through azalea's own reader. `map::tests::nothing_but_the_two_places_changes_a_kicks_class` goes through every pair of ways to hold a key elsewhere, for every key that means something, around every other key and under every kind of root. It fails when the rule takes the first of several keys, looks one level deeper, or looks under another kind of root (each tried).

**On a real proxy** (2026-12-28, `spikes/s7-bedrock/elsewhere.sh`): a whole agent ran a bot through one Velocity, and its account logged in through a second one in front of the same server. Before the rule the bot was back after 9.2 seconds and put the second login off. With it the bot paused at the kick, the second login stayed its whole minute, and the bot hadn't come back 30 seconds after it left. A ban, an IP ban and the whitelist read as such behind the proxy, while on and at the login after it; an operator's kick, a stopped server and the proxy's own refusals stayed passing faults.

## Consequences
- Behind Velocity with its own texts, or an owner's in one style, and behind Gate, a ban, an IP ban, the whitelist, a refused version and a second login that the server sees are read as what they are.
- **What stays unread:**
  - **A network whose plugin puts the older session off in words** (ValioBungee, once RedisBungee, by default: "You logged in from another location!"). The bot comes back, and the plugin then puts the human off: the harm this task was opened for, in the kind of network it was opened for. The way out is the one that existed: that exact text, with its exclamation mark, on the server's list of conflict texts (ADR-0013). How many networks run it isn't known.
  - **Velocity with an owner's sentence that styles a part around the server's text** (the table's row). A second login has the same way out, the whole message on the list of conflict texts; a ban has none, and the bot goes on knocking.
  - **BungeeCord's and Waterfall's refusal at the login.** There a banned bot goes on knocking. While the bot is on, the ban's kick is read, and that stops it; so the gap is a bot that was banned, or never whitelisted, while it was off. Reading it would mean going by words, in whatever language the proxy has.
  - **A proxy with a second server to fall back on** sends no kick at all: it moves the bot, which reads the reason in chat (S7).
  - **A plugin that builds the text anew from words,** and a server whose own plugin bans with words alone: no key, as without a proxy.
  - **Bedrock bots** (spike S7): Geyser hands on words alone, so the plugin of the spike would have to know the sentence.
- **You still can't get in while your bot is on** behind a proxy that turns the second login away: stop the bot first. And a bot that keeps knocking while you play gets in the moment your own connection drops, and then you are the one turned away (reasoned).
- A text with a server's key one level deeper isn't read, whoever put it there. Should a common proxy do that by itself, it's a decision of its own, not a search through the text.

## Options not taken
- **Searching the whole text for a key.** Any argument or nested part could then decide: an item's name, an entity's, a quoted message.
- **Knowing the proxies' sentences and reading what follows them.** They're the owner's to change, they come in many languages, and an operator's words can spell them.
- **Reading "already connected" as a second login.** See K3.
- **A class of its own for "a proxy said so",** with a long wait as for an unreadable kick (ADR-0062). The key says exactly what happened, so there is nothing to be unsure of.
