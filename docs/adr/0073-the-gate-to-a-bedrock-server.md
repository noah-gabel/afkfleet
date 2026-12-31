# 0073. The gate to a Bedrock server: what it reads, and which addresses it lets a bot dial

- **Status:** Accepted. Both parts of the gate are built: what it reads and decides, and what dials. No bot uses it before ADR-0067's part G1 ("What G1 gets" below)
- **Date:** 2026-12-31
- **Related:** Plan.md P18.55; [ADR-0067](0067-bedrock-accounts-through-a-translator.md) (the plan; this is its part C1), [ADR-0019](0019-control-plane-conventions-and-phase-10-refinements.md) (S46 and S69: which addresses a bot may dial, refined here), [ADR-0071](0071-the-wire-for-bedrock-accounts.md) (the login for one connection), [ADR-0030](0030-fuzz-targets.md) (the fuzz targets); [spike S7](../spikes/S7.md), "The address check"

## Context
A Bedrock bot's translator is locked in a network that leads to the agent alone (ADR-0067). So the agent dials the server for it, through a gate: the translator asks the gate, the gate asks the server, and the game then runs through ports of the gate's.

**A Bedrock server chooses the addresses the game runs over.** Its answer to a connection's offer names them, up to dozens. Whoever dials for the translator therefore dials what a stranger's server wrote down. A Java bot has one address, which its user set, and one check of it (ADR-0019, S46, S69).

**What the plan asked for (ADR-0067, C1):** one gate for one bot's one connection. It asks the server itself, checks every address in the answer against `private_targets`, limits how many addresses one answer may name, and keeps the translator's own address out of the offer.

**Who decided what.** The scope is ADR-0067's. K9 to K12 are the orchestrator's answers to the plan of this task, K13 and K14 its decisions of 2026-12-31. The rest was decided while building, under ADR-0025.

**No bot uses any of this yet.** The code is `fleet_agent::gate`, over fleet-core alone. Some of its modules only read and decide: they open no socket and write no log line. The others dial by what those decided: they ask the server, carry the game and listen for the translator.

## Decisions

### What the server's answer may do
- **K1. The answer is written anew, not filtered.** The gate reads the parts a data channel needs, each in a bounded form, and writes a text of its own with them. A filter has to know every line that does harm; a writer needs to know only the good ones. What it doesn't know ends there. An answer without a part it needs, with two values for one part, or with a value outside its form is refused whole.
- **K2. Three rules come on top of S46 and S69,** because here the server picks the addresses:
  - **A server reached on a public address may name public addresses only,** even where `private_targets` lists more. A listed network is there for a server the operator runs, not for what a stranger's server names.
  - **A name is refused and never looked up.** A lookup would be a request the server chose, and an honest server announces addresses.
  - **The agent's own address and the translator's are refused,** even when they're listed. Loopback is never one of them: on one machine both would be it, and then `private_targets` alone decides, as for Java.

  For Java bots nothing changes.
- **K3. The bounds:** an answer of 16 KiB with 32 addresses, where one more refuses all of it; at most 8 are dialled, the server's favourites first, each once. An offer of 32 KiB, a request's head of 8 KiB, 16 addresses of a server's name, 5 s for its lookup. These are in one type, `Limits`, and a test holds its defaults. How long a single value may be (a version, a connection's number, an ICE password) belongs to its form and stands beside its reader.
- **K4. One function looks the server's name up and hands out only addresses it has judged.** Whoever dials takes them from there, anew for every request. So a name that leads elsewhere between the check and the dial changes nothing. The HTTP client's own resolver looks nothing up: it hands out the addresses judged for the request that's being sent, and none to anything else. The client keeps no connection either. About an address in a name's place the client asks nobody: that one is judged where its URL is written.
- **K5. No gate without a check.** An agent whose policy checks nothing gets no gate, so a standalone agent whose configuration has `[translator]` doesn't start.

### What the server gets to see
- **K6. The offer goes on without the translator's address.** The lines that name addresses are taken out; `o=`, `c=` and `m=` are written anew, since the translator's library names its best address there too. Of the other lines only the 13 a data channel needs go on: an address in a line nobody here knows would leave with it. The login's signature covers the fingerprints alone. They and the identity stay byte for byte.
- **K7. No `Debug`, error or log line has a part of an offer, an answer or a query.** An error names the rule that broke and a count. The offer carries the bot's login, so it's a secret from the moment it's read, and its memory is wiped.

### The configuration
- **K8. `[translator]` in `agent.toml`:** `address`, a host with its port, required once the section is there, and `require_https`, `false` by default. It's read and checked, and nothing uses it yet. An agent without the section is exactly as before.

### The orchestrator's answers and decisions
- **K9. A server without TLS is asked over plain HTTP by default,** with one warning for each gate, as the game itself does (Q2). Never after a certificate that doesn't hold, a fatal TLS alert or a timeout. `require_https` refuses plain HTTP altogether. The limit: whoever can put themselves in the server's place can force plain HTTP where it isn't set ("Known limits").
- **K10. A server that names only private addresses gets an honest error and no guess** (Q3). It's the case an honest server gets into, behind NAT or in a container, so its text tells it apart: *"the server was reached on a public address, but its answer names only private ones (3): it's probably behind NAT or in a container and doesn't announce its public address, which only its owner can set"*. An answer that names nothing, and one whose addresses are refused for other reasons, have texts of their own, with how many there were of each kind.
- **K11. Two pull requests** (Q4): what reads and decides, then what dials.
- **K12. The client is `reqwest`'s,** which the agent already contained through azalea: it's fleet-agent's own dependency now, with its `rustls` feature alone (Q1). A `clippy.toml` for fleet-agent bans its client types everywhere but in the one file that has the client, which carries the one `#[expect]` (Q6). How the rig's gate cases become slow tests is still to be decided, since they need the translator's image and its plugin (Q5).
- **K13. The gate is opened once the login is there, not before.** The runtime fetches a login before it connects and may wait long for it, while an open gate waits 20 s. So a gate that doesn't open costs that attempt's login.
- **K14. The four HTTP texts between the plugin and the gate are fixed, as version 1:** the question, the reply to it, the offer, and the reply to that. The gate's tests hold them word for word until they come as files that both sides' tests read.
  - The question has exactly three parts, `version`, `protocol` and `id`, in that order. The gate knows their form and never a release's numbers.
  - A gate serves one question and then one offer, under the question's number. Anything else is refused with a status from 400 to 599 and an empty body.
  - The gate says how the server was reached in a header of its own, `afkfleet-scheme`, and passes no header of the server's on.
  - Every reply closes its connection. A TLS greeting is read to its end and gets no reply.

### What dials
- **K15. HTTPS first, and plain HTTP only at an address that showed no TLS itself:** it took the connection, and then closed it within the greeting or sent bytes that aren't TLS. Where a name leads to several addresses, each is taken for itself: that one shows no TLS says nothing of another. From outside, a server that breaks off a real greeting looks the same, and so does one that sends a TLS alert that's only a warning and closes, since rustls ignores such an alert. So the question, which holds no login, goes over plain HTTP first too, and only a server that says yes there gets the offer there. An honest server with TLS doesn't say it, and any other could have closed at once, so this costs no more than the known limit.
- **K16. The offer goes the way the question went.** Asking the server gives a `Way`, which nothing else makes, and the offer uses it up. So there is no offer without a yes, and none over plain HTTP after a yes over HTTPS. Over HTTPS the name is looked up and judged again for it, and the address that said yes comes first if the name still leads there. Over plain HTTP the offer goes to the address that said yes, which was judged at most 7 s before and stands in the URL as an address.
- **K17. Which server answered is the connection's word.** A name may lead to a listed private address and to a public one. So the addresses in an answer are judged by the peer that sent it, never by what a lookup said (K2).
- **K18. The agent's own machine is refused by any of its addresses,** not only by the one the translator sees (K2). Before every dial the system says which address the agent would send from; where that's the address to dial, it leads home. Finding out sends nothing. One that an answer names is counted, logged and named in the end's text like the address the translator sees. In a container that machine is the container: the host's addresses are the policy's to judge. Loopback is left to `private_targets`, as in K2.
- **K19. A relay for each judged address:** two UDP sockets, one that hears the translator alone, from the ports its offer named, and one that hears the judged address alone.
  - **Until that address has sent a STUN message itself,** it gets the translator's STUN messages alone and nothing of the game. A server's answer may name a stranger's public address, which can't be told from an honest one. So 32 are the most one address gets, over all the relays to its ports together, and 256 the most that eight addresses get for one join. Any STUN message opens the relay, a reply too, since a server may be one that only replies to checks.
  - It ends when either side was silent for 60 s, or after more than 128 failed reads in a row. A datagram that can't be sent is lost, as on any network, and one of more than 2,048 bytes is dropped. Linux says at the next send that the peer's port was closed for the datagram before, and then sends nothing, so that one is sent once more.
- **K20. A gate is good for one attempt, and the first fault ends it,** the server's as well as the translator's: two that ask at one gate serve neither. Why it ended is stored before the translator is sent a status, since the status itself may be lost. Where it's sent none (too slow, too many connections, gone, or the agent stops), the connection closes first and the reason follows at once.
  - It waits 20 s for the translator. From its first connection to the server's answer all may take 7 s, over 8 connections at most. Of that, one try to connect to the server may take 3 s, TLS included, and a lookup of its name 5 s: there's one for the question and one for an offer over HTTPS. The translator gives up at 8 s, so the gate's reason comes first.
  - Its port hears the translator's address alone and closes with the answer. Dropping the gate ends its one task, which owns every other, with every port.
- **K21. One HTTP client for the agent,** which follows no redirect, uses no proxy, tries nothing twice, keeps no connection and unpacks nothing. A client for each gate would read the system's certificates from disk every time. The gates share nothing else: a request carries its own judged addresses (K4), so no gate is judged by another's, and one that fails to open changes nothing for those that run.
- **K22. What an operator sees of it:** four metrics with fixed labels (the open gates, how gates ended, the refused addresses, the dropped datagrams), which only an agent that builds its gates has; one warning for a server that may not be dialled, one for an answer with addresses no bot may dial, with their number, and K9's.

## What G1 gets
A Bedrock bot's session, which opens the gate, is ADR-0067's part G1.
- **`Gates`, once, when the agent starts, and only with `[translator]` set:** building it reads the system's certificates and registers the metrics, and an agent without the section must have neither. It isn't built for a policy that checks nothing (K5), or where the HTTP client can't be.
- **`Gates::open` for each attempt, once the login is there** (K13), with the server and the translator's *address*, not its name: the one that this attempt's login and the bot's connection go to as well. It judges the server's address and asks the server nothing yet.
- **`Gate::address`** is what the plugin is told.
- **`Gate::ended` says why it's over,** as a `GateEnd`: a word for a label and a sentence for the bot's page, without a name, an address or a text of the server's (its `Debug` may have the address that was refused). When the bot's connection fails, that's the first thing to ask.
- **Dropping the `Gate` ends it,** and so does the agent's stop.

**The two fuzz targets are in** (`gate_answer`, `gate_offer`; [ADR-0030](0030-fuzz-targets.md)). **Still owed to P18.55:** the rig's gate cases as slow tests (K12).

## Known limits
- **Whoever can put themselves in the server's place can force plain HTTP** where `require_https` isn't set (K9): someone who can cut the line, but also whoever answers the lookup of the server's name, or now holds the address it leads to. They close at the greeting and say yes in plain HTTP. They don't only read the login: they are the server for that bot, and get a new login at each new try.
- **The server's key isn't remembered over plain HTTP.** Another server in its place at the next join isn't noticed.
- **A stranger's address that speaks STUN opens its own relay** with a reply (K19), as a public STUN server's would, and the bound of 32 is gone for that relay. What keeps the game from it then is ICE itself, which takes only a reply made with the password in the server's answer. So more goes there only if a hostile server and a translator that was taken over work together.
- **The eight relays may all go to addresses nobody answers at,** when a server names many: its own order decides. One the system knows no way to, such as an IPv6 address from a host without IPv6, gets no relay but uses up a place all the same.
- **A server that stays silent at the TLS greeting is never asked over plain HTTP:** that's a timeout (K9).
- **An offer's bytes in reqwest's and hyper's own buffers can't be wiped,** as ADR-0018 has it for the server's Microsoft tokens.
- **The head of a server's reply is hyper's to bound,** at 100 headers and some 400 KiB, and isn't in `Limits`. A test holds that there is a bound.
- **All bots share one translator.** One that was taken over can use another bot's gate while that is open, once.
- **There is no bound over all the gates of an agent.** That's ADR-0067's part C2.
- **On Windows the system checks a server's certificate,** and may fetch what the certificate names to do so, for up to 10 s: a request that the gate never judged. That's for development machines. On Linux, where agents run, the check reads the system's certificates and fetches nothing.

## Consequences
- **What a gate may dial can be tested without a network,** since the lookup is handed in. Every rule of K2 has a test, and so has whatever a server might send: 3,000 made-up answers and as many offers, and the same again with damaged ones.
- **What dials is tested with whole gates over loopback,** against servers of the tests' own, with TLS and without. These tests are inside the crate, since which peer answered and when the reason was stored can't be seen from outside.
- **A release of the translator that needs a new line fails until its name is added,** in the offer or in the answer. That's K1's and K6's price, and it fails closed.
- **A server that announces a name instead of an address can't be joined,** nor one that announces a private address to the world. The error says which.
- An operator who runs a Bedrock server in a listed private network reaches it as before, on every listed address it names.
- **An agent from before this section refuses a configuration that has it,** as it refuses every unknown key. The agent is updated first.
- `src/gate/` counts to the `agent-control-plane` coverage gate (90 %), since it decides what a host dials, and so does `src/http_head.rs`, which reads the bytes that hold a login.
- The metrics endpoint's bounded reader of a request's head is a module of its own now, `http_head`, which both use. What it accepts is unchanged.

## Options not taken
- **Taking the bad lines out of the server's answer:** it needs a list of everything harmful (K1).
- **Looking up the names in an answer and judging what they lead to:** a request to wherever the server likes, for a form honest servers don't use (K2).
- **Letting `private_targets` count for what a public server names:** a stranger's server could then point a bot into the operator's network (K2).
- **Trying the server's own address when it names only private ones:** a guess that may reach something else, where the error tells the owner what to set (K10).
- **Refusing plain HTTP by default:** servers without TLS exist, and the game joins them (K9).
- **One port for all gates, with a name or a key to tell them apart:** with a port for each gate, the port is the pairing, and no secret goes over the wire for it.
- **Letting the translator's network out:** the translator would dial whatever an answer names. The user ruled it out (ADR-0067).
- **Opening the gate before the login is fetched** (this task's plan): the gate could close while the login is still being waited for (K13).
- **Sending the offer over plain HTTP right after the TLS attempt failed:** a server that only broke off its greeting would get the login (K15).
- **Looking for the agent's own address after connecting:** the agent would then have connected to its own machine already (K18).
- **A reader of the server's TLS greeting in the gate,** to tell a hello that breaks off, or a warning, from no TLS at all: rustls doesn't say which it was, and a second reader of a stranger's bytes would win nothing, since only the question goes out after either (K15).
- **Judging by the newest gate's addresses in the HTTP client's resolver** (this part, before its review): what the gates share would have to be right for each of them (K21).

**Left for C2 to weigh: checking a peer's first STUN message with the passwords.** The gate has read both, the offer's and the answer's, so it could check the message's integrity (RFC 8489) before it opens a relay. That would close the limit on strangers that speak STUN: a public STUN server's reply doesn't hold, the bound of 32 stays for every stranger, and a translator that was taken over couldn't lift it with a hostile server's help, short of a forged sender. It takes HMAC-SHA1, for which the agent has no crate of its own, and one more reader of a stranger's bytes.
