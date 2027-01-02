# What the agent and the translator say to each other, version 1

Three sides speak it: the **agent**, the **gate** it opens for a bot (ADR-0073), and the **plugin** in the translator (ADR-0075). One attempt to connect has one login, one one-time key, one gate and one gate port, and none of them is used twice.

The files beside this one are the same words as bytes. Each side's tests read them, so no side can drift alone:

| File | What it is |
|---|---|
| `login.hex` | one login message, a field a line |
| `question.http`, `question-answered.http` | the first request to the gate and its answer |
| `offer.http`, `offer-answered.http` | the second one and its answer; the offer's body isn't in the file |
| `channel.hex` | the channel's messages (E), one a line: four to the agent, then the one to the plugin |

A line of an `.http` file ends with a line feed here and with CR LF on the wire. Everything in the files is made up. The private number in `login.hex` was drawn for this file and is used nowhere else.

**Whoever changes one side changes all of them and the version.**

## The order

| # | Who | What |
|---|---|---|
| 1 | agent | gets the bot's login from the server |
| 2 | agent | opens a gate for the bot's server, which gives a port |
| 3 | agent | makes the one-time key: 32 random bytes |
| 4 | agent → plugin | hands the login over (A) and reads one byte. Anything but 0: the gate is dropped and the login forgotten |
| 5 | agent | wipes the token and the private number |
| 6 | agent → translator | connects the bot at once to port 25568, with the key's 64 lowercase hex digits as the handshake's host |
| 7 | plugin → gate | asks the question (B). The gate asks the server and names the scheme |
| 8 | plugin → gate | sends the offer (B), which carries the login's token |
| 9 | plugin | writes the login: the scheme from 7, the server's host and port from 4 |
| 10 | agent | at any end reads how the connection ended (C) and drops the gate. A new try starts at 1 |

- **One address for all of it.** The agent looks the translator's name up once for each attempt, and uses that one address for the login, for the bot's connection and for the gate. The plugin dials the address the login came from, and takes the bot's connection from no other.
- **Never write the one-time key** into a log line, an address or a span. From step 6 on it's the handshake's host.

## A. The login: agent → `translator:25569`, TCP

One message a connection, then one byte back, then the plugin closes. Numbers are big-endian.

| Field | Bytes | Rule |
|---|---|---|
| magic | 4 | `AFKT` |
| version | 1 | 1 |
| one-time key | 32 | random |
| gate port | 2 | 1 to 65535: the gate opened for this one connection |
| server port | 2 | 1 to 65535: the real server's, 19132 filled in where the bot's address names none |
| server host | 1 + n | n 1 to 253: a name in lowercase, an IPv4 address, or an IPv6 address without brackets |
| device ID | 16 | a UUID, not nil |
| private number | 48 | P-384, highest byte first, 1 to below the curve's order |
| token | 2 + n | n 1 to 16,384, visible ASCII |

- **The host is the name from the bot's address,** never an address that was found for it. The plugin never looks it up. A name may hold `a` to `z`, `0` to `9`, `-` and `.`. An IPv6 address may hold hex digits, `:` and `.`, and has to read as one.
- **Not in the message:** the gate's address (it's where the login came from), the scheme (nobody knows it yet), the gamertag and the token's end (the plugin needs neither).
- **The largest message is 16,745 bytes.** Each length is checked before anything is stored. One byte more after the token, and the message is refused.

| Answer | Meaning | What the agent does |
|---|---|---|
| 0 | taken | goes on with step 6 |
| 1 | not readable, or a field outside its rule | a fault of ours: a normal failed try |
| 2 | another version | the translator is older or newer than the agent: says so, tries slowly |
| 3 | the private number and the token don't belong together, or the token isn't one | a normal failed try, with a new login |
| 4 | full | the normal wait, then a new try |
| 5 | this one-time key or this gate port belongs to another login right now | the same as 4 |
| 6 | the server is on ViaBedrock's list of servers that ban | doesn't try again by itself: a person decides |
| closed without a byte | the time was over, or a fault | the same as 4 |

At most 8 of these connections are served at once, and 32 logins wait for their bot.

## B. The gate's HTTP: plugin → `<agent>:<gate port>`

Plain HTTP/1.1. Two requests in this order, each on a TCP connection of its own, never at the same time.

**The question** (`question.http`) has these three names in its query, in this order, and nothing else:

| Part | Form |
|---|---|
| `version` | 1 to 16 digits and dots. It's ViaBedrock's own, so it changes with a release |
| `protocol` | 1 to 6 digits, the same |
| `id` | 1 to 20 digits, new for each connection |

The gate checks the form, never today's numbers, and asks the server with the same three.

**The answer** (`question-answered.http`) is a 200 when the server said yes. `afkfleet-scheme` is `https` or `http`, in lowercase and exactly once: how the server answered the question, and how the offer will go to it. The gate writes the header itself and passes on none of the server's. **Without it, with two of them or with another value the plugin sends no offer.**

**The offer** (`offer.http`) goes to the question's `id`. It's never larger than about 24 KiB.

**Its answer** (`offer-answered.http`) is a 200 with a body that starts with `v=`.
- It has no `Content-Type`, and whoever reads it mustn't require one. One that does come mustn't name another character set than UTF-8.

**A refusal,** to either request, is a status from 400 to 599 with an empty body. The plugin makes no difference between them. The gate stores its reason before it sends the status.

**What is fixed in the four texts:** the first lines, the headers in them with their values, and `Connection: close` in exactly these words.
- **Examples only:** the version, the protocol, the `id`, the host, the scheme and the lengths.
- **Headers come in any order, and more of them may come,** in requests and in answers. So nobody compares a whole message byte for byte.
- **`Connection: close` is on every answer.** All bots' connections share one HTTP client in the translator, which would keep a connection open for the next request to the same port.
- **No TLS greeting comes.** The transport would try HTTPS first; the plugin answers that itself. A gate that's sent one reads it and closes.

## C. How the bot's connection ends

| The disconnect | It means |
|---|---|
| one of Minecraft's own keys below, with no text in it | the server put the bot off, for this reason |
| the key `afkfleet.kick` with one text | the server put the bot off, in these words: plain, at most 1,024 characters, and none if it gave none |
| the key `afkfleet.moved` with two texts, an address and a port, or with none | the server sent the bot to another address. With no texts, what it named wasn't one |
| the text `afkfleet-translator: no login` | the one-time key was unknown, used or over |
| `afkfleet-translator: not ready` | the plugin's handlers couldn't be put in |
| `afkfleet-translator: no connection` | the gate refused, or the way to the server didn't come up. The agent asks its gate for the reason |
| `afkfleet-translator: fault` | a fault in the translator |
| anything else | the translator's own words: a lost connection. **Never shown, never logged** |

- **A kick and a transfer come in every state of the connection,** from the login on, each in the form of that state.
- **A server can't write one of ours:** its words always come inside `afkfleet.kick`. Nothing of them goes along with a key of Minecraft's, not even the reason behind a ban. The only other thing of a server's is the address in `afkfleet.moved`, which has to be one.
- **Minecraft's keys** are `multiplayer.disconnect.` with `duplicate_login`, `banned`, `ip_banned`, `not_whitelisted`, `incompatible`, `unverified_username`, `server_full`, `server_shutdown`, `idling` or `kicked`. A Bedrock server names such a reason by a number, by a key of Bedrock's own or in words, and may contradict itself. `Reason` in the plugin has the table and where it comes from.
  - **`duplicate_login` comes if any of the three names it:** somebody else plays on the account, and the bot must not join again.
  - **`server_shutdown` is the only reason after which the bot may try again.** So it comes only if the server says nothing else: any other reason in the words, or words that are none of these, win over the number for it.
  - **Between the others a clear one counts** (`banned`, `ip_banned`, `not_whitelisted`, `incompatible`), then the number. The number for one that isn't clear never hides words of the server's own.
- **`afkfleet.moved` counts like a kick:** the bot stops with that reason and doesn't join again by itself. The address is a name, an IPv4 or an IPv6 address of at most 253 characters, and the port 1 to 65535. Both are a server's words: shown as text, never dialled.

## D. The times

| What | How long | Who counts |
|---|---|---|
| the login's message and its answer | 5 s | the agent and the plugin, each |
| from "taken" to the bot's connection | 10 s | the plugin |
| from opening the gate to the question | 20 s | the gate |
| the question and the offer with their answers | 7 s | the gate, from its first connection on |
| the whole way to the server | 8 s | ViaProxy |
| everything from step 2 on | 30 s | the agent |

## E. The channel `afkfleet:translator`

Plugin messages inside the bot's own Java connection, so they come in order with the game and belong to one bot. Numbers are big-endian. The first byte says which message it is.

| Direction | First byte | Then | When |
|---|---|---|---|
| to the agent | 1 | the window's kind by ViaBedrock's name (`ANVIL`), at most 32 letters | the server opened a window that isn't a chest, or a chest whose content doesn't fit it, and it was closed again |
| to the agent | 2 | 0 not known yet, 1 yes, 2 no | whether the server answers the plugin's question behind a click, at each change. After a 2 the plugin answers the bot's questions itself once no menu is open, and never before it: such an answer proves nothing of what the server has read |
| to the agent | 3 | how many entries (1 byte, 1 to 32), then for each the kind's number (1 byte) and its count since the last such message (4 bytes, stops at the largest number) | packets were dropped: at most once a minute, only the kinds that had any, and once more before an ending the plugin writes |
| to the agent | 4 | nothing | the bot is being put into another world, maybe on another server: right before the new world |
| to the plugin | 1 | clicks a tick, 1 to 36, or 0 for the default. 1 counts as 2 | before a batch |

**The kinds' numbers.** A number is never used for another kind later.

| Dropped always, unread | | Dropped because it couldn't be read | |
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

- **Of 33 to 41 none that names the bot itself is dropped:** that ends the connection.
- **The largest message is 162 bytes.** The agent drops a longer one, and one it doesn't know. The plugin does the same.
- **No text of a server's is in any message,** and no server can send one: no packet of Bedrock's becomes a plugin message.
- When a connection just breaks, the counts of its last minute are lost.
