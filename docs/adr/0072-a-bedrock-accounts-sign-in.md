# 0072. A Bedrock account's sign-in in fleet-server

- **Status:** Accepted
- **Date:** 2026-12-30
- **Related:** Plan.md P18.54, P18.53, P18.10; [ADR-0067](0067-bedrock-accounts-through-a-translator.md) (the plan: this is the first half of its part D, and L4 changes one of its sentences), [ADR-0018](0018-microsoft-accounts-and-vault-conventions-and-phase-9-refinements.md) (Java's sign-in and the vault), [ADR-0071](0071-the-wire-for-bedrock-accounts.md) (the login on the wire), [ADR-0030](0030-fuzz-targets.md) (the fuzz targets); [spike S7](../spikes/S7.md), "The login, without a Microsoft token on the agent"

## Context
A Bedrock server takes a login whose token was made for one connection's key. Getting that token takes six requests to five services behind Microsoft's own sign-in: Xbox Live's device and sign-in services, XSTS, PlayFab, and Minecraft's authorization service twice. ADR-0067 gives all of it to fleet-server, so that no Microsoft token ever reaches an agent.

**No library in Rust does it, and Microsoft documents only parts of it.** The requests follow `MinecraftAuth`'s source at `440023fcd79e`, the way spike S7 measured with a real login. What a source can't say, only a real account can show, and only the user signs in with one. So this first half ends with a check the user runs. Nothing in the running server calls the new code before that.

**The user's decisions of 2026-12-30, in their words:**
- "Android's client: yes, stay with what's measured. Compare the Nintendo ID only if my check fails."
- "Never create a Bedrock player on an account: yes. If there is none, the app says: Open Minecraft Bedrock once with this account, then try again."
- "If my check shows that an account that has played doesn't get through, stop and tell me."
- "Storing less: yes."
- "Two pull requests: yes."

## Decisions
- **L1. An adapter of its own, `infra/msauth/bedrock`, beside Java's.** Both use the one HTTP client, its caps and its time bounds (ADR-0018): https only, no redirect, no proxy, every answer capped, no retry. They share the OAuth calls, each with its own client ID. The port is `ports/bedrock_auth`.
- **L2. It signs in as the game's Android app** (client `0000000048183522`): the user's decision, because it's the one measured. A refresh token belongs to its client, so changing it later means that every Bedrock account signs in again. The Switch's ID exists in the code only for the user's check, to compare after a run that failed.
- **L3. PlayFab's login never makes a player** (`CreateAccount: false`): the user's decision. The libraries we read all send `true`, so a sign-in with them leaves a new player on an account that never opened the game. An account without one is a case of its own (`NoPlayer`), and the app's text for it is the user's sentence above, word for word. **If the user's check shows that an account that has played doesn't get through, the work stops there;** no switch for it is built ahead. PlayFab's answer says whether its login made a player (`NewlyCreated`). The user's check reads it, and a new one is never a pass; what the server does with it is the second part's to decide.
- **L4. Only the refresh token and the device's identity are stored** (the user's decision), sealed under a vault purpose of their own, `ms_bedrock`. The device's identity is the key that signs for it and its ID, so an account comes back from the same device. Every other token stays in memory. This replaces ADR-0067's sentence that the Xbox and PlayFab tokens and the Minecraft session are stored through the vault too: keeping less is safer, and a restart costs one refresh. The storage is the second half's to build.
- **L5. `aws-lc-rs` becomes a direct dependency of fleet-server,** at the version rustls's provider already brings. It gives P-256 (the device's key, which signs two requests) and P-384 (a connection's pair). **The private numbers come from `getrandom` through the `SecureRandom` port,** never from the crate's own `generate`, which uses its own source (security rule 4; the PKI does the same, ADR-0019). The one-time number inside a signature is AWS-LC's own to draw: it ignores the source it's handed.
- **L6. The hosts are written in the code.** Minecraft has a service that names its other services' addresses; it isn't asked. No address in an answer is read, so no service can move a token elsewhere.
- **L7. The multiplayer token's signature isn't checked,** and nothing is trusted because of it: the token came over TLS from the service that makes it. What's checked before it becomes a login: it's for the key it was asked for with, its Xbox ID is one, and it ends between a minute and 30 days ahead, at the earlier of the two times the service gives. The caller must still compare the Xbox ID with the account's.
- **L8. A name in the token never refuses a login.** It's read as any JSON at all, and one nobody can read leaves the login without a name, as on the wire (ADR-0071, W3). **The claims as a whole must be readable, though:** a byte that is no text, half a character or a number nobody can hold refuses the token, wherever it stands, also in a claim the server has no use for and also in the name. The server reads the claims whole before it takes anything from them; otherwise another reader could refuse what we took. A claim the login needs is there once; another one may be there twice. CI's fuzz job found that on 2026-12-31: the server skipped a claim it didn't know, with a byte in it that is no text, where the fuzz target's own reader refused the whole. The user's order: the server refuses such claims, the target isn't loosened, and the job's input stays as a test case.
- **L9. Two pull requests** (the user's decision): the sign-in and the user's check first; the sealed record, the token service and the grant after that check.

## What the user's check settles
`just test-ms-account-bedrock` (`docs/development.md`) runs this code against the real services, once, and prints fixed texts alone.
- **Whether L3 holds:** that an account with a player gets through, and that one without is answered as `AccountNotFound`. PlayFab's documentation names that error; nobody has shown it for this title. The check can't know whether an account has played, so a missing player is never a pass, and its last lines say what it means for both kinds of account.
- **How long the session and a token last,** which the second half's cache and an accepted risk depend on.
- **The form of the name in the token** (ADR-0071, W12).
- **Whether the services take a request without a `User-Agent`,** as Java's adapter sends them. The libraries we read name another program there.

## Consequences
- **A second client ID in the code,** and Microsoft's page names a program of Mojang's in this flow too, never afkfleet.
- **The time bounds:** 60 s for the five requests of a session together, 20 s for a refresh or a token. At worst 100 s for a login from nothing, which the second half fits under the grant's 120 s.
- **A host whose clock is wrong fails at the first signed request.** Xbox Live refuses a signature whose time is off.
- **The game's version in one request is a constant** (`GAME_VERSION`), which moves with the translator's Bedrock version. Whether the service refuses an old one isn't known (`docs/releasing.md`).
- **The answers and the token have two fuzz targets** (ADR-0030), and the port joins the `msauth` coverage gate.
- **What the second half and part E1 must do:**
  - compare the token's Xbox ID with the account's;
  - teach `vault status` and `vault rotate-key` the purpose `ms_bedrock` in the same change that lets the first Bedrock row exist: today they read every row as `ms_refresh`;
  - rebuild `mc_accounts` with care, if its `CHECK` changes: `bots` and `account_grants` point at it with `ON DELETE CASCADE`, and SQLite's `DROP TABLE` deletes the rows first while foreign keys are on.

## Options not taken
- **The Switch's client ID for both editions:** one ID for the whole server, and known to work for accounts under 18, but never measured on this path (L2). An app of our own would need Mojang's approval for Java, and nobody knows whether Bedrock takes one.
- **`CreateAccount: true`,** as every library sends it: simpler, but it changes a user's account without asking (L3).
- **Every token through the vault,** as ADR-0067 had it: more secrets at rest for one refresh less at a restart (L4).
- **A new device at every start,** as one library does: each would join the devices in the user's account (L4).
- **RustCrypto's `p256` and `p384`:** two new crates beside a library that's in every build already (L5).
- **A JWT crate, or checking the token's signature against the service's published keys:** another request and another parser, for a token whose source TLS already proves (L7).
- **Asking Minecraft's service directory for the hosts,** as the game does: an answer would then decide where the next token goes (L6).
