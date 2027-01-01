# 0075. The translator's plugin: a bot's login, and who gets through

- **Status:** Accepted. Built and tried in the image's build and in the spike's rig; no agent speaks it before ADR-0067's part G1. Amended the same day with the play, L13 to L18
- **Date:** 2027-01-01
- **Related:** task P18.52; [ADR-0067](0067-bedrock-accounts-through-a-translator.md) (the plan; this is its part B), [ADR-0070](0070-the-translator-as-a-third-image.md) (the image and its cage), [ADR-0071](0071-the-wire-for-bedrock-accounts.md) (the login for one connection), [ADR-0073](0073-the-gate-to-a-bedrock-server.md) (the gate); [the protocol](../../translator/protocol/README.md)

## Context
A Bedrock bot joins through ViaProxy, which has no idea of our accounts: it joins one server with one account of its own, or with one it makes up. The plugin has to give each connection the login that fleet-server made for it, for the server that bot is meant for, and to nobody else. And ViaProxy goes on when a plugin fails: it writes the fault down and lets the bot through.

## Decisions
- **L1. The agent hands each login over before the bot connects,** over a TCP port of the plugin's own (25569): the token, its private number, the device ID, the server's name and the gate's port, under a one-time key of 32 random bytes. The bot then names that key as its server's host. One login is for one connection: it works once, from the address it came from, for 10 seconds. The plugin keeps the key's SHA-256 and compares it in constant time.
- **L2. It fails closed.** Every step refuses first and lifts its refusal last. Without a login nothing is dialled: ViaProxy's own server is `127.0.0.1:1`, a status request is refused, and ViaBedrock's made-up login can't happen. A plugin that didn't load leaves its port closed, and the health check needs both.
- **L3. The plugin dials the login's own gate and nothing else.** The gate names the scheme (`https` or `http`) that the server answered; without exactly one of the two, no offer leaves. ViaProxy's transport has one HTTP client for all bots, so no two logins may name one gate port at a time.
- **L4. No words of anybody else's.** The plugin prints a closed list of sentences, which the keeper knows. A fault of ours never carries another one's text. ViaProxy ends a failed connection with the fault's own words, which can name anything the fault knew of; the plugin puts one of four fixed texts in their place. A server's words reach the agent only inside the key `afkfleet.kick`, so no server can write one of ours, and at most 1,024 characters of them: one too long for a packet would end as a fault of ours. The only other thing of a server's is an address (L12), which has to be one.
- **L5. The login goes as soon as it's used.** The offer's identity goes when the connection stands, the token and the key right after the login packet. ViaBedrock names the account's number in each line of chat, so a stand-in with that number and the name stays, without a key.
- **L6. The plugin answers the server's handshake itself** and reads nothing of it: this transport is encrypted already.
- **L7. The plugin and the agent talk over a channel in the bot's own connection,** `afkfleet:translator`: numbers and names of ours, never a server's text.
- **L8. ViaVersion's check for an update is off:** the plugin turns it off before ViaVersion looks, and the image's build tries it.
- **L9. A batch from a server is at most 10 MiB unpacked,** and whole, or the connection ends. The largest measured in the rig was 336,329 bytes, at a login; no Bedrock Dedicated Server and no large resource pack was measured.
- **L10. The protocol is a folder of files** (`translator/protocol/`) that the tests of all three sides can read. Whoever changes one side changes all of them and the version.

- **L11. A kick has Java's key where the server names a reason that fleet-core knows:** by Bedrock's number, by a key of Bedrock's own or in words. Somebody else's login counts if any of the three names it, and inside a proxy's sentence too. That's wider than ADR-0066 is for Java, because only words are left here, and a bot that waits without need harms nobody. Where other reasons contradict each other, the one that stops the bot counts, as the user decided for Bedrock kicks (ADR-0067, F).
- **L12. A transfer ends the connection in every state,** from the login on, and the agent is told the address. ViaBedrock hears one only once the bot is in a world. Before that the bot would hear nothing and come back again and again.

### The play (the amendment)
What G1 builds on. How each of it works is in the code, and nothing of it is hard to change later.

- **L13. What the agent reads of a menu is the server's word, or the menu closes.** After any word of the server's it's that word, and on top of it only what was clicked later and has no answer yet. What Geyser refuses or never answers is taken back. As on a Java server, each content and each changed slot has a new number: a click made before the bot had heard what it was told of that slot gets the whole content before its answer, never an `ok`. Behind a menu's close the bot may be told its own inventory once more, as what came for the closed menu never reached it. A content that doesn't fit its window closes the menu. An inventory of the bot's own that doesn't fit, or a packet of a menu that can't be read, ends the connection.
- **L14. A click's answer is its own.** The plugin asks the server behind each click with a view distance of that click's alone, so a late reply never counts for a newer one. A server that doesn't answer it is asked with a command of Geyser's instead. That command would close the menu, so while the bot's items lie in one that keeps them, the question waits for the close. The agent's own rules then make `unanswered` and `replaced` of such a click, and never `ok`.
- **L15. A batch ends where a stack can't be put down.** The stack goes back to its slot, or to the first free one; with none free it stays on the cursor. The agent reads `rejected`. A stack costs two clicks, and the agent says before a batch how many fit in a tick (the channel's one message to the plugin); without it, it's one stack a tick.
- **L16. A move behind the same proxy is told, not hidden.** The plugin says it right before the new world comes, throws away what still waited for the old server, and answers every question that was asked. What waits in the agent is the agent's: from that message on it must not send it. **A transfer is another thing:** it ends the connection (L12).
- **L17. What a bot has no use for is dropped unread,** seven kinds of packets (sounds, particles, skins, paintings). Nine more kinds may be left out one at a time where one can't be read. Any other that can't ends the connection. All are counted, and the agent is told once a minute at most.
- **L18. A drop goes only from the slot and of the item that the bot had in its hand as it pressed the key.** Otherwise nothing is dropped, and the bot is told what it holds.

## Consequences
- **An `ok` can be a guess in two cases:** where a server by itself sets exactly the view distance that was just asked for while it's busy with the click, and where one that doesn't answer by distance corrects a click twice, the second time after the next click went out. If it then refuses that click, the agent hears so from the slot's change alone. So a script judges a step by what the menu shows next, as the script guide says.
- **A request of Bedrock's doesn't name its menu.** Where the server swaps one menu for another in the middle of a batch, the stacks already on their way land in the new one, and the bot is shown them there.
- **Words can name a reason that isn't one.** An operator's kick in exactly Mojang's or Bedrock's words for a ban reads as a ban. The reason behind a real ban isn't passed on, because it's a server's words.
- **Plain TCP between the agent and the translator.** Whoever sits on their network is one of the two (ADR-0070, A4), and the bot's game crosses it in the clear anyway.
- **Freed isn't wiped.** The plugin overwrites its own bytes. Java's texts and numbers, and the network's buffers, can only be let go: until that memory is used again, a login can still be found in it. The image writes no core file and no crash report and lets nobody attach (ADR-0070).
- **The plugin reaches into three programs that aren't ours,** partly into private members. A test names each of them, so a new ViaProxy fails the build where something moved.
- **The image's build plays it all:** the unit tests beside a real ViaProxy and a real server side of the transport, a search through Java's whole memory after a login, and a rehearsal of the image's own start with made-up logins, which are looked for in what came out and in every file.

## Options not taken
- **The login in the bot's own handshake or in a plugin message:** the handshake is too short for a token, and ViaProxy dials before it reads anything behind it.
- **A file or a Unix socket:** the two containers share no volume, and a file would outlive its use.
- **TLS on the login's port:** a certificate for both containers, against nobody who isn't in one of them already.
- **ViaProxy's own accounts file:** it holds a refresh token, and one account for all bots.
