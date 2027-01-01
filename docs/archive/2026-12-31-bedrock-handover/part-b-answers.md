# Part B, the plugin: the answers to its plan's questions

The plan is [part-b-plan.md](part-b-plan.md); its section 8 has the questions. Answered on 2026-12-31.

| Question | Answer |
|---|---|
| D1, the gate tells the scheme in a header | Yes (`afkfleet-scheme`; the gate does it, ADR-0073) |
| D2, one gate port for each connection, at the address the login came from | Yes |
| D13, the gate opens after the login is there | Yes; the gate is built that way |
| D14, B1's first commit brings `translator/protocol/` | Yes. The gate's tests hold the four HTTP texts of section 3a word for word until then, so those texts are fixed |
| D3, no gamertag and no end handed to the plugin | Yes |
| D4, plain TCP inside the cage | Yes, with a row in the threat model |
| D5, the server's kicks are marked, all else is the translator's own ending | Yes |
| D6, no statistics request while the bot's items lie in a menu that keeps them | Yes, with the maintainer's addition below |
| D7, one unreadable packet of a closed list of kinds is dropped instead of ending the connection | Yes, with the maintainer's addition below; a kind outside the list still ends the connection |
| D8, a transfer ends the connection and is never followed | Yes, with the maintainer's addition below |
| D9, `per_tick` counts clicks, two for each stack, at least one whole stack | Yes |
| D10 names, D11 the files outside the Java folder, D12 two pull requests | Yes |
| D15, at a move behind a proxy the agent throws away what a script asked for before it | Yes, in G1, as the plan's section 3a, G, point 4 |
| D16, what the agent logs of the dropped packets | Yes, as the plan's section 3a, G, point 3; the 10,000 a minute is checked in the rig (B2) |

## The maintainer's additions (2026-12-31)
- **Dropped packets (D7):** "count them by kind and show the count in the agent's log, so we notice if a server sends many of them." So the plugin tells the bot's agent (a message on its channel: a kind's fixed number and its count, bounded in size and in how often it comes), and part G1 logs it. A kind is a fixed name of ours, never a text of the server's.
- **A server that sends the bot elsewhere (D8):** "this means only a real transfer to another address." A real transfer counts like a kick: the bot stops with that reason and doesn't join again by itself. The plugin tells the agent the address the server named, as a bounded value treated as a server's text; the app shows it to the Owner and Admins (the maintainer, later that day, in place of "the admin alone"). **A move behind the same proxy (quadrants, world borders, `/tpa`) must keep working:** three rig tests with the real plugin (a move while standing, by `/tpa`, with a menu open), in B2. Following a transfer later, to an address on the list with a new login, isn't built and mustn't be made impossible.
- **A held-back question (D6):** "ask it as soon as the menu is closed. Until then the script is told 'not confirmed', never 'ok'."

## Two more pieces for B1
- **ViaVersion's own look for an update** can't be turned off by a settings file on ViaProxy. The plugin does it in code (a handler of `ProtocolTranslatorInitEvent` that registers a platform step calling `Via.getConfig().setCheckForUpdates(false)`), with a test in the image's build that the failed look no longer comes at a start.
- **What the plugin must do for the gate** is in the plan's section 3a and in ADR-0073: for each connection it's told the gate's port and the server's real host and port, and it reads the real scheme from the gate's first answer.
