# 0072. A Bedrock account's sign-in in fleet-server

- **Status:** Accepted
- **Date:** 2026-12-30; the second half (L10 to L17) 2027-01-01, and the maintainer's check passed that day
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

**The maintainer's decision of 2027-01-01, in their words (L4):** "Yes, store the fingerprint of the player's ID, encrypted in the sealed record as #236 does it. It never appears in logs or the app, and it's deleted with the account."

## Decisions
- **L1. An adapter of its own, `infra/msauth/bedrock`, beside Java's.** Both use the one HTTP client, its caps and its time bounds (ADR-0018): https only, no redirect, no proxy, every answer capped, no retry. They share the OAuth calls, each with its own client ID. The port is `ports/bedrock_auth`.
- **L2. It signs in as the game's Android app** (client `0000000048183522`): the user's decision, because it's the one measured. A refresh token belongs to its client, so changing it later means that every Bedrock account signs in again. The Switch's ID exists in the code only for the user's check, to compare after a run that failed.
- **L3. PlayFab's login never makes a player** (`CreateAccount: false`): the user's decision. The libraries we read all send `true`, so a sign-in with them leaves a new player on an account that never opened the game. An account without one is a case of its own (`NoPlayer`), and the app's text for it is the user's sentence above, word for word. **If the user's check shows that an account that has played doesn't get through, the work stops there;** no switch for it is built ahead. PlayFab's answer says whether its login made a player (`NewlyCreated`). The user's check reads it, and a new one is never a pass; the server never plays as it (L13).
- **L4. Only the refresh token and the device's identity are stored** (the user's decision), sealed under a vault purpose of their own, `ms_bedrock`. The device's identity is the key that signs for it and its ID, so an account comes back from the same device. Every other token stays in memory. This replaces ADR-0067's sentence that the Xbox and PlayFab tokens and the Minecraft session are stored through the vault too: keeping less is safer, and a restart costs one refresh. Its form is L10's. **Since 2027-01-01 a third thing is stored, by the maintainer's decision of that day:** the fingerprint of the player the account was linked with (L17). It's no token and opens nothing. It's there because no bot may play as a player PlayFab just made (L3), and the one answer that says so can get lost. The decision has three conditions, and the threat model names the tests that hold them:
  - **It's stored encrypted, in the sealed record alone.** Nothing else in the database has it.
  - **It's never in a log or in the app:** no log line, error, answer or live event has it. The ID it's made from doesn't leave the sign-in's adapter.
  - **It's deleted with the account,** and overwritten in the database's file (ADR-0020, S44). A backup made before keeps the record, sealed, until the backup is deleted (ADR-0022, S4).
- **L5. `aws-lc-rs` becomes a direct dependency of fleet-server,** at the version rustls's provider already brings. It gives P-256 (the device's key, which signs two requests) and P-384 (a connection's pair). **The private numbers come from `getrandom` through the `SecureRandom` port,** never from the crate's own `generate`, which uses its own source (security rule 4; the PKI does the same, ADR-0019). The one-time number inside a signature is AWS-LC's own to draw: it ignores the source it's handed.
- **L6. The hosts are written in the code.** Minecraft has a service that names its other services' addresses; it isn't asked. No address in an answer is read, so no service can move a token elsewhere.
- **L7. The multiplayer token's signature isn't checked,** and nothing is trusted because of it: the token came over TLS from the service that makes it. What's checked before it becomes a login: it's for the key it was asked for with, its Xbox ID is one, and it ends between a minute and 30 days ahead, at the earlier of the two times the service gives. The token's own time is bounded by itself too, whatever the service says beside it, since a Bedrock server goes by that one. The token service compares the Xbox ID with the account's (L12).
- **L8. A name in the token never refuses a login.** It's read as any JSON at all, and one nobody can read leaves the login without a name, as on the wire (ADR-0071, W3). **The claims as a whole must be readable, though:** a byte that is no text, half a character or a number nobody can hold refuses the token, wherever it stands, also in a claim the server has no use for and also in the name. The server reads the claims whole before it takes anything from them; otherwise another reader could refuse what we took. A claim the login needs is there once; another one may be there twice. CI's fuzz job found that on 2026-12-31: the server skipped a claim it didn't know, with a byte in it that is no text, where the fuzz target's own reader refused the whole. The user's order: the server refuses such claims, the target isn't loosened, and the job's input stays as a test case.
- **L9. Two pull requests** (the user's decision): the sign-in and the user's check first; the sealed record, the token service and the grant after that check.

**The second half:**
- **L10. The sealed record** is a format byte (2), the device's number (32 bytes), the device's ID (16), the fingerprint of the account's player (32; L17) and the refresh token, in this order, bound to its account and to `ms_bedrock` by the vault (ADR-0018). Whatever doesn't read exactly as that is an error, never a guess: another format, a number that is no key, a token with a character none has. A new form gets a new first byte. Form 1 had no player; no release ever wrote it, so it isn't read.
- **L11. A login is made for one request and never kept.** The token service keeps the Minecraft session alone, in memory: until 10 minutes before its end, and 24 h at most, whatever its end says. The service's last about 4 h (the maintainer's check). Every login asks the service with it for a token, for a key pair of its own. So each one goes through its account's flight, which Java's sessions share with their refresh, their backoff and the pause after a 429. An account has ten logins at once and one more a minute: an agent that asked again and again would otherwise bring a 429, and with it that pause for everybody. `fresh` asks for nothing that the refused login can have come from. For both editions that's a session started after the request came, and for Bedrock also one that no login has left from yet: a request whose last step failed or came too late leaves such a session, and its fresh retry takes that step alone (L14), instead of signing in from the start until the bot's limit for fresh ones stops it.
- **L12. The token's Xbox ID is compared with the account's at every login,** also with a kept session. Another one refuses the account (`profile_mismatch`, with `security.account_profile_mismatch`), and the login never leaves.
- **L13. What becomes of each refusal:**

  | What was said | What becomes of the account |
  |---|---|
  | Microsoft refuses the refresh token | it must be linked again (`reauth_required`) |
  | Xbox Live names a reason | refused with that reason |
  | PlayFab knows no player, or deleted it (1322) | refused with `no_bedrock_player` |
  | PlayFab banned the player (1002) | refused with `bedrock_banned` |
  | PlayFab made a player, whether the way went on behind it or not | refused with `no_bedrock_player`, an `error` line, and its session isn't used |
  | PlayFab has another player for it than when it was linked (L17) | the same |
  | the token is another account's | refused with `profile_mismatch` |
  | the service no longer takes a kept session | nothing: the same request starts a new one |
  | everything else: no answer, a 5xx, a 429, a code nobody knows, a token that makes no login, a key that can't be made or sign | nothing: it backs off and is asked again |
  | the stored sign-in can't be read | nothing, and nobody is asked; an `error` line, since a human must act |

  Which of PlayFab's and Xbox Live's answers is which is decided in one place, `SessionStart`, and linking an account reads it there too (ADR-0074, E16). PlayFab's documentation says of a banned and of a deleted player to never ask again, so the server doesn't. Only a new link asks again, also after a ban that ended. **A refusal the database has no time for isn't forgotten:** it's kept in memory, and the account's next request stores it before anybody is asked. After a restart Microsoft is asked once more. It says the same of a ban and the like, and a player that was made is told by its fingerprint (L17). That opening the game once gives a deleted player a new one isn't proven. An account whose player was made stands where one without a player does, because the next request would find the player and play as it.
- **L14. The last step is only begun while there's time for it.** The caller waits 120 s. The calls take 100 s at worst, and the database may be waited for around each. So the token is asked for only while 30 s are left: 20 s for the call, and 10 s for the write behind it. Otherwise the request ends as timed out with the session kept, and the next one takes that step alone, a fresh one too (L11).
- **L15. The grant goes only to an agent whose hello named a translator,** and Microsoft isn't asked for any other. The registry checks it again as it queues the grant (ADR-0071).
- **L16. A clock that's set back locks nobody out.** A backoff, the pause after a 429, an account's allowance of logins and how long a session still counts are counted down from what was left when they were last looked at, for both editions. A moment to wait for would be hours away again.
- **L17. A bot plays only as the player its account was linked with.** PlayFab's answer to a login names the player (`PlayFabId`), which by its documentation is the ID of the very `master_player_account` that `NewlyCreated` speaks of. So a player that was made has another ID. The record holds the SHA-256 of the linked one's, and every start of a session compares it before anything else counts, in `SessionStart`, also where the way ended behind PlayFab's login. An answer without an ID, or with a text that is none, isn't understood: it's asked for again later, with an `error` line, and is never a match. So once an account is linked, no failed write, no restart and no lost answer lets a made player through.
  - **What's left is the link itself.** There's nothing to compare with yet, so `NewlyCreated` decides alone. Had PlayFab made a player and its answer got lost, the flow's own retry within its window, or the person's next link, would find that player and take it for the account's. It takes an account that never opened the game, and a PlayFab that does what it's asked not to.
  - **The game's title at PlayFab and the fingerprints stand together.** An ID holds for all titles of one namespace there. If Minecraft moved to a title outside it, every account would have another ID, and all would be refused at once as without a player, which would be wrong. Whoever changes `PLAYFAB_TITLE` says in the same change what becomes of the stored fingerprints. A test holds the two as they are.
  - **The real service names the same ID each time:** the maintainer's check compares the IDs of its two sessions, and passed on 2027-01-01.

## What the user's check settles
`just test-ms-account-bedrock` (`docs/development.md`) runs this code against the real services, once, and prints fixed texts alone. **The maintainer ran it on 2027-01-01, on `main` with both halves in it: `RESULT: PASS`,** as Android's app, every line a pass.
- **L3 holds for an account with a player:** it gets through, and PlayFab said that no player was made. **Not shown:** that one without is answered as `AccountNotFound`. PlayFab's documentation names that error; nobody has seen it for this title. The check can't know whether an account has played, so a missing player is never a pass, and its last lines say what it means for both kinds of account.
- **The same device comes back, as the same player** (L4, L17), and Microsoft gave a new refresh token at the refresh.
- **A session lasts about 4 h, and so does a token,** whose own end says the same. L11's cache and an accepted risk of the threat model rest on it.
- **One session serves several connections** (L11): a second token came from it.
- **The name in the token** (ADR-0071, W12) was of the classic form: 15 characters or fewer, letters, digits and spaces, without a `#`. That's one account's.
- **The services take a request without a `User-Agent`,** as Java's adapter sends them. The libraries we read name another program there.
- **Microsoft's page names "Minecraft for Android",** also after the sign-in. The app says so before anybody goes there.

## Consequences
- **A second client ID in the code,** and Microsoft's page names a program of Mojang's in this flow too, "Minecraft for Android", never afkfleet.
- **The time bounds:** 60 s for the five requests of a session together, 20 s for a refresh or a token. At worst 100 s for a login from nothing; L14 fits them under the 120 s of a grant.
- **A host whose clock is wrong fails at the first signed request.** Xbox Live refuses a signature whose time is off.
- **The game's version in one request is a constant** (`GAME_VERSION`), which moves with the translator's Bedrock version. Whether the service refuses an old one isn't known (`docs/releasing.md`).
- **The answers and the token have two fuzz targets** (ADR-0030), and the port joins the `msauth` coverage gate.
- **What the second half and part E1 must do:**
  - compare the token's Xbox ID with the account's (done, L12);
  - teach `vault status` and `vault rotate-key` the purpose `ms_bedrock` in the same change that lets the first Bedrock row exist: today they read every row as `ms_refresh`;
  - rebuild `mc_accounts` with care, if its `CHECK` changes: `bots` and `account_grants` point at it with `ON DELETE CASCADE`, and SQLite's `DROP TABLE` deletes the rows first while foreign keys are on.

## Options not taken
- **The Switch's client ID for both editions:** one ID for the whole server, and known to work for accounts under 18, but never measured on this path (L2). An app of our own would need Mojang's approval for Java, and nobody knows whether Bedrock takes one.
- **`CreateAccount: true`,** as every library sends it: simpler, but it changes a user's account without asking (L3).
- **Every token through the vault,** as ADR-0067 had it: more secrets at rest for one refresh less at a restart (L4).
- **A mark in the record, stored before the login and taken away once it's harmless,** in place of the player's fingerprint: one more write for every session, and every server that stops in between leaves accounts in doubt that only a new link clears (L17).
- **A new device at every start,** as one library does: each would join the devices in the user's account (L4).
- **RustCrypto's `p256` and `p384`:** two new crates beside a library that's in every build already (L5).
- **A JWT crate, or checking the token's signature against the service's published keys:** another request and another parser, for a token whose source TLS already proves (L7).
- **Asking Minecraft's service directory for the hosts,** as the game does: an answer would then decide where the next token goes (L6).
