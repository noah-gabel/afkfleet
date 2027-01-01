# Part D, the second half: what it inherits

From the reports of the coder that built the first half (the sign-in, ADR-0072).

## For the second part

**New from the review:**
- **Compare the token's Xbox ID with the account's.** The reviewer's sentence: "The second part must not be merged without that comparison and a test of it." `into_login` only hands the ID out; a difference is `profile_mismatch`, with a `security.` entry.
- **Decide on a banned or deleted player on purpose:** PlayFab's `AccountBanned` (1002) and `AccountDeleted` (1322) are ordinary failures today. Treated as "try again later", such an account would be asked for again and again.

**As before:**
- **It stores** one sealed record in `refresh_envelope`: a format byte (1), the device's number (32 bytes), the device's ID (16), the refresh token. Vault purpose `ms_bedrock`.
- **The token service** gets `bedrock_login(account, fresh)`, sharing Java's slot, single flight, backoff and pause. The Minecraft session is cached in memory only, until 10 minutes before its end and 24 h at most, and dropped at `MultiplayerError::SessionRefused`. `fresh` never reuses it. A connection's pair and token are never cached.
- **The grant:** a Bedrock arm in `session_grants.rs`. The test `a_bedrock_bot_is_never_granted_a_java_session` changes to a Bedrock grant, and must go on asserting that Java's session is never asked for.
- **The time:** at worst about 100 s and the database's waits, under `WAIT_BOUND` (120 s) and the agent's 150 s.
- **The threat model:** the sealed record's purpose, the Xbox ID's comparison, and an accepted risk: a compromised agent can use its own bot's Bedrock login elsewhere until the token ends.

What E1 inherits is unchanged from my last report (`target/report-2.md`).

## What's left for others

- **The second part must decide what the server does when `new_player` is yes.** Nothing in the running server reads it yet. My proposal: log it at `error` and don't use the session.
- **ADR-0072 wasn't in this brief.** My texts for it:
  - At the end of L3: "PlayFab's answer says whether its login made a player (`NewlyCreated`). The user's check reads it, and a new one is never a pass."
  - In L8, in place of "otherwise two readers could see two different tokens in one text": "otherwise another reader could refuse what we took. A claim the login needs is there once; another one may be there twice."
