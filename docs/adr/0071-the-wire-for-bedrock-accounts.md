# 0071. The wire for Bedrock accounts: an account's edition and the login for one connection

- **Status:** Accepted
- **Date:** 2026-12-30
- **Related:** Plan.md P18.53, P18.10; [ADR-0067](0067-bedrock-accounts-through-a-translator.md) (the plan: this is "the wire"), [ADR-0018](0018-microsoft-accounts-and-vault-conventions-and-phase-9-refinements.md) (accounts and the vault), [ADR-0019](0019-control-plane-conventions-and-phase-10-refinements.md) (the control plane and its messages), [ADR-0036](0036-scripted-modes.md) (D13) and [ADR-0063](0063-a-bots-live-facts.md) (F5): a message an older agent can't read; [spike S7](../spikes/S7.md), "The login, without a Microsoft token on the agent"

## Context
Four parts of ADR-0067 build on the same types and messages: the login in fleet-server (D), the gate in fleet-agent (C1), an account's edition through the API and the app (E1), and a Bedrock bot's session (G1). Two of them always run side by side. So the wire's form is fixed once, here, before anything uses it.

**This task is types alone.** Nothing sends or uses a Bedrock value. The product behaves as before, but for one new field in the API's answers, `edition`, which says `java` everywhere.

## Decisions
- **W1. An account's edition is its kind on the wire.** `BotAccount` gets a third case beside the online and the offline account (`bedrock_account_id`), and `SessionGrant` a third case beside the two sessions (`bedrock`, the message `BedrockSession`). It isn't a mark beside the online account: an older agent would skip a mark and run the bot as a Java bot. A case it doesn't know leaves it with no account and no session at all.
- **W2. A Bedrock login is a type of its own,** `fleet_core::mc::BedrockLogin`, never a kind of `SessionCredentials`, which stay Java's alone. `GrantedSession` is the either-or. So no Bedrock login can reach azalea by its type, and fleet-mc and the spikes are untouched.
- **W3. What the login holds** is S7's table: the multiplayer token, the private key of the pair made for this one connection, the device ID, the gamertag, the Xbox ID, and the time the token ends. Each part is a validated type with bounds (`MultiplayerToken`, `LoginKey`, `DeviceId`, `Gamertag`, `Xuid`). The token and the key are secrets from the moment they're parsed: never in `Debug`, an error or a log line, and wiped when dropped, as the Java session's token is. The message's own `Debug` shows only when the login ends.
- **W4. The key is the private number itself:** 48 bytes for P-384, highest byte first, checked against the curve's range. It's the shortest form, and the only one with a single spelling; the agent needs no key parser.
- **W5. `Hello.translator` is yes or no.** There is one translator, and a deployment has it or not. An agent that says nothing has none, so every released agent reads as "none".
- **W6. A server's address keeps its form.** Host and port hold a Bedrock server too; only a port left out means another one (19132, where Java's is 25565). `ServerAddress::port_on(edition)` says it, and `port()` is Java's.
- **W7. No new reason in `SessionDenied`.** The server never assigns a Bedrock bot to an agent without a translator (below), so such an agent never asks. Why a bot isn't placed is the server's to know and to show.
- **W8. The protocol's version stays 1.** Everything is an addition: new field numbers, new cases.
- **W9. This agent refuses.** It says `translator: false`, refuses a Bedrock login with a `warn` line and never keeps it, and refuses a Bedrock bot's request before it asks the server. A managed agent's refusal can be tried again (another agent may have a translator); a standalone agent's is final. Part G1 takes the refusals away for an agent that has a translator.
- **W10. fleet-server never grants a Bedrock bot a Java session.** Its request is denied before Microsoft is asked. No row can name such an account yet, so the arm logs at `error`.
- **W11. The API answers `edition`** (`"java"` or `"bedrock"`) on `AccountResponse`, `AccountLabel`, `CreatedOfflineAccountResponse`, and on `LinkFlowResponse` once it's `linked`. An answer without it, from an older server, is a Java account's. `Edition` has no default in fleet-core, so nobody gets Java by forgetting.
- **W12. A gamertag is 1 to 32 characters** for now. Which form the multiplayer token holds (the classic 15 characters, or the newer one with a number behind it) isn't confirmed; part D settles it with the first login the user makes.

## Old and new peers
| Server | Agent | What the agent gets | What follows |
|---|---|---|---|
| new | new | A Bedrock bot as an account case of its own, its login as a grant case of its own | Both sides read everything. Until G1 this agent refuses both |
| new | v0.5.1 and before | A message with a case it doesn't know: it finds no account and no session | It never takes the bot for a Java one. But it can't read the message, and an agent ends its stream at such a message |
| old | new | Nothing about Bedrock; the old server skips the hello's new field | Every account is a Java account |
| old | old | Nothing | As today |

**The rule this leaves, part E1's to enforce: the server never assigns a Bedrock bot to an agent whose hello didn't say it has a translator.** It belongs to the placement, to every message that carries a bot's spec (assign and reconcile), and to the moment an agent comes back without its translator. Without it, an older agent that was given one Bedrock bot would end its stream, connect again and get the same message again, and all its bots would lose their server over and over. Nothing in this task can send such a message.

The last release's smoke test needs nothing new: the server sends no Bedrock value, and an older agent's hello reads as before.

## Consequences
- **Every place that decides on an account's kind now answers for Bedrock,** or it doesn't compile: a match on `BotAccount` or `GrantedSession` names every case, without a wildcard.
- **Four decisions here can't be changed once a release carries them** without breaking that release's agents: the three field numbers, the key's form (W4), yes-or-no for the translator (W5) and the version staying 1 (W8).
- **What the later parts find,** each listed in the coder's report for its part: the API's account name holds 16 characters and a gamertag can have more; the stored identity is a Java UUID; a server's settings are found under port 25565 for a server without a port; the session port answers Java credentials. None changed here.
- **No test shows that the memory is wiped:** that can't be read without `unsafe`. The login's parts rest on `secrecy`, and the message's `Drop` is written as the Java session's.

## Options not taken
- **An edition field beside the online account:** an older agent skips a field it doesn't know and would run the bot as Java (W1).
- **A level for the translator** instead of yes or no: nothing to tell apart yet (W5).
- **A denial with the reason "no translator":** a reason for a request that is never made (W7).
- **PKCS#8 or PEM for the key:** several spellings of one key, and a parser on the agent (W4).
- **A new protocol version:** it would shut out every released agent for additions they can skip.
