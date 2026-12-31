waiting for the go to build

# P18.56, part E1: an account's edition. The plan

**In short**
- **No table is rebuilt.** One migration adds a column to two tables. No row is copied and nothing is dropped, so no bot and no grant can go. I tried both ways in memory: the rebuild deleted every bot and grant, the new column none.
- **It's still the first migration since v0.1.0.** Going back to v0.5.1 needs the backup's restore from then on.
- **Three pull requests.** The first (database, agents' rule, vault commands) needs only what's on `main`. It can start now and doesn't wait for #212 or the user's check.
- **A Member can't notice Bedrock.** Every answer a Member gets is the same with the switch on or off.
- **Until part D's second half exists, nobody can start a Bedrock link in a real server.** The whole flow is built and tested with a stand-in for one function.

**Read at:** `dded4533` (branch of #212). I changed no file but this one, and built nothing.

**What I ran besides reading:** SQLite in memory from Python (3.50.4), with this repository's 21 migration files, and the public documentation of SQLite and sqlx. The server brings its own SQLite (`libsqlite3-sys` 0.37.0); the tests below repeat the result there.

---

## 1. The database

### What an account needs
| Fact | Where it goes |
|---|---|
| Edition | New column `edition`, `'java'` or `'bedrock'`, not null, `'java'` for every row that exists |
| Xbox ID | In `mc_uuid`, as the UUID `00000000-0000-0000-xxxx-xxxxxxxxxxxx`: the high half is zero, the low half is the Xbox ID |
| Name | `mc_name`, as today. 1 to 32 characters for a Bedrock row; the characters are `Gamertag`'s to check, in Rust |
| The sign-in's record | `refresh_envelope`, as today (over 45 bytes, no upper bound). Its content is part D's |
| Kind | Stays `microsoft`. It is one |

**Why the Xbox ID goes into `mc_uuid`:** the table says `kind = 'microsoft'` needs an `mc_uuid`. That rule can only change by a rebuild. The form fits the column's own check, so no rule changes. The price is a column whose name says Java. The migration's comment says so, and one function in `infra/sqlite` turns one into the other, both ways.

### One Microsoft account, two accounts
- Java's UUIDs from Mojang are random (version 4), so their high half is never zero. The two links of one person never meet in the unique index `mc_accounts_mc_uuid`.
- The same Bedrock account a second time does meet there, and answers `taken`, as Java does.
- In the code the identity is its own type: `McIdentity::Bedrock(Xuid)` beside today's. A person's Java and Bedrock bot are never the same player to the "wait until the old bot is gone" rule.

### The migration, `0022_account_edition.sql`
Two statements, the same column on both tables that copy this shape:

```sql
ALTER TABLE mc_accounts ADD COLUMN edition TEXT NOT NULL DEFAULT 'java' CHECK (
    edition = 'java'
    OR (
        edition = 'bedrock'
        AND kind = 'microsoft'
        AND substr(mc_uuid, 1, 19) = '00000000-0000-0000-'
        AND length(mc_name) BETWEEN 1 AND 32
    )
);
ALTER TABLE releasing_bots ADD COLUMN edition …the same…;
```

Step by step:
1. `update` takes its backup before anything, as today.
2. sqlx starts a transaction and runs both statements. SQLite checks the new rule against every row that exists. Each is `'java'`, so none can fail and stop the server's start.
3. sqlx notes version 22 and commits. If anything fails, nothing has changed.

`bots`, `account_grants` and `chat_messages` aren't touched. They only point at the account's ID.

**What I saw in memory** (2 accounts, 2 grants, 2 bots, 2 chat lines, 2 releasing rows):

| Way | Accounts | Grants | Bots | Chat |
|---|---|---|---|---|
| New column | 2 | 2 | 2 | 2 |
| Rebuild, as sqlx runs a migration | 2 | **0** | **0** | **0** |
| Rebuild, `PRAGMA foreign_keys=OFF` inside the migration | 2 | **0** | **0** | **0** |
| Rebuild, `PRAGMA defer_foreign_keys=ON` | 2 | **0** | **0** | **0** |
| Rebuild, foreign keys off before the transaction | 2 | 2 | 2 | 2 |

- `foreign_key_check` was empty in every case, so **that check alone wouldn't notice the loss.** The proof has to compare rows.
- The rebuild that works needs a connection of its own with foreign keys off, outside sqlx's transaction, and makes the three indexes anew. That's code in the start-up path. I don't recommend it.
- The new rule also refused, in memory: a Bedrock row with a Java UUID, an offline Bedrock row, an unknown edition, a name of 33 characters, and the same Xbox ID twice.

### What proves that nothing is lost
**There is exactly one earlier shape.** v0.1.0 and v0.5.1 have the same 21 migrations (`git diff` between the tags is empty).

- `the_edition_migration_loses_no_row`: a database at version 21 with rows in **all 18 tables** (`tests/tables` has the list, the filler and the dump already): Microsoft accounts pending, active and refused, offline ones, a bot and a grant on each, chat, releasing rows. Dump all, migrate, dump again. Equal, but for `edition = 'java'`.
- `the_schema_changes_in_two_tables_only`: every other table, index and trigger has the same text as before.
- `a_bedrock_row_needs_an_xbox_id_and_a_kind` and the other refusals above.
- `one_person_links_java_and_bedrock`, `the_same_bedrock_account_links_once`.
- `every_xbox_id_comes_back_from_the_column` (a property test), and a Bedrock row with a Java UUID or a zero ID reads as `Corrupt`.
- The migration snapshot (`tests/migrations.rs`) gains one line.

Red first: the row test runs once against a rebuild written in the obvious way, and I record that it fails.

### Going back to the last release
- **v0.5.1 refuses the database:** "a newer server migrated it". That's so for every host, also one that never turns Bedrock on.
- **The way back is the restore of the backup `update` took.** What happened after it is lost (bots, modes, accounts linked since). An account whose refresh token Microsoft has renewed since may have to be linked again.
- The runbook says at every release so far that going back needs no restore. This release's part must say the opposite, with the steps. That text belongs to the release, and I'd write it in this group so it isn't forgotten.
- **A way without loss exists,** but I'd not build it unless you want it: delete the Bedrock accounts, drop the two columns, delete migration 22's line. In memory the schema was then exactly the old one. I haven't tried v0.5.1 on such a file. (Question 2.)

### In the code
- `AccountCredential::Bedrock { xuid, record, status }` beside `Microsoft` and `Offline`. Java's token service takes `Microsoft` apart by name, so **the type itself keeps a Bedrock record away from Java's refresh.**
- A name type that is a `McUsername` or a `Gamertag`, for lists, audit entries and answers.
- `infra/sqlite/bots.rs` makes `BotAccount::Bedrock` for such a row.

---

## 2. The rule for an agent without a translator

### Where the fact is kept
`Hello.translator` is read today and dropped. It joins `script_api` everywhere that goes: the accepted hello, the stream in the registry, the view the reconciler plans with, the port the bots' service asks. The line "an agent connected" gets `translator = true/false`. It's kept per stream, never in the database: an agent that comes back says it anew.

### One type for both rules
In fleet-core's `placement`:
- `Needs { script_api: Option<ScriptApiLevel>, translator: bool }`: what a bot asks for.
- `Runs { script_api: u32, translator: bool }`: what an agent offers.
- One function says whether it fits, and which part is missing. Placement, registry and the shown reason all ask it.

### First fence: the placement
| Case | What happens |
|---|---|
| A Bedrock bot waits | It goes to the first agent with room **and** a translator |
| An agent comes back without its translator, and lists the bot | The bot is left out of what the server sends it. The agent stops a bot it isn't given. The assignment is cleared once it's gone, as for a too old agent today |
| The same, and the agent doesn't list the bot | The assignment is cleared |
| A bot is already held on such a stream | It's unassigned. An unassign carries no account, so any agent can read it |
| No agent has a translator | The bot waits |

New reasons, stable names: `UnassignReason::NoTranslator` and `UndeliveredWhy::NoTranslator`.

**In E1 every Bedrock bot waits:** our own agent says `false` until part G1.

### Second fence: the registry
- `needs(message)` answers a `Needs`. For the full reconcile it's everything its bots need together; for an assignment and a changed spec, that one bot's.
- **A Bedrock grant needs a translator too.** `answer_session` doesn't ask `runs` today; it will, inside the same lock as its other checks. A refused grant is wiped, as today.
- `runs` answers `AgentTooOld` as today, or the new `SendError::NoTranslator`. Both are logged as `error`: it means the first fence failed.
- Matches on `BotAccount` and `GrantedSession` name every case, without a wildcard.

### What a person sees
A new reason a bot isn't placed, `no_translator`: "No agent with a Bedrock translator". It's chosen from all live agents:
1. One of them runs everything the bot needs, or none is live: "No agent with room yet", as today.
2. None has a translator: the new reason.
3. Otherwise: "Waiting for an updated agent", as today.

### The tests
- Placement (pure): the five cases above, and two agents of which only the second has a translator.
- Registry: `a_bedrock_bot_never_goes_to_a_stream_without_a_translator`, once for each: reconcile, assignment, changed spec, grant. Java's go through unchanged.
- Server over real streams: `an_agent_back_without_its_translator_loses_the_bedrock_bot_and_keeps_its_stream`, `a_bedrock_bot_says_why_it_waits`.
- **The reviewer's case, fast:** an agent that reads with the last release's message forms (they exist in `fleet-proto/tests/protocol/peers.rs`) and ends its stream at an account it can't read. One Bedrock bot, one Java bot. It keeps its stream and its Java bot.
- **The reviewer's case, real:** a published agent image beside this server, in the stack test that runs the last release's agent today. That test pins v0.5.0's image; I'd leave it, since v0.5.1's agent has the same messages (nothing in `fleet-proto` changed between the two), or move it to v0.5.1 if you want the last one. The Bedrock row is written into the stack's database while the server is stopped. At the end: the Java bot is held, the stream never ended, no warning in the agent's log.
- **Broken on purpose, twice, and written down:** the first fence off (the second one holds, the stream lives); both off (the old agent loses its stream).

---

## 3. The configuration

```toml
[bedrock]
enabled = false
servers = []        # ["play.example.com", "mc.example.com:19133", "192.0.2.10"]
```
In the host's `.env`: `AFKFLEET_SERVER__BEDROCK__ENABLED=true` and `AFKFLEET_SERVER__BEDROCK__SERVERS=["play.example.com"]`.

- **An entry** is what a bot's server address is today: a host name or an IP address, with or without a port. No port means 19132. At most 64. A wrong entry stops the start and names itself.
- **The match** is exact: same host (capitals don't count), same port, after filling in 19132 on both sides. No subdomains, no DNS look-up. A name and its IP address are two entries.
- **Who can change it:** whoever can write the host's files. No route reads it or writes it. It's read once, at the start.
- **Checked in two places:** when a Bedrock bot's server is set, and each time the server decides whether a bot may run or get a login. So taking a server off the list, or turning the switch off, stops its bots at the next start.
- **On with an empty list** starts, with a warning: no Bedrock bot can run. **Off with Bedrock accounts in the database** starts, with a warning, as for offline accounts today.
- **A Java bot isn't touched by the list,** also on a server that's on it.

**Its place in the code:** one `PlacePolicy { allow_offline, bedrock }` in place of the `allow_offline` flag that travels to the reconciler, the grants, the bots' service and the accounts' service. Nobody can then forget the second one.

### What each route answers while it's off
| Route | Answer |
|---|---|
| Start a Bedrock link | 404, for everybody |
| `/me` | No new field, for everybody |
| Everything else | As today |

- **For a Member, on and off are the same everywhere.** A test asks every route as a Member with the switch off and on and compares the answers.
- The new route is always registered, so its 404 or 405 says nothing about the switch. (The code itself is public on GitHub, so a Member can always know that afkfleet has such a thing. They can't learn whether this host uses it.)
- **A host that leaves it off** behaves as before. Two things differ, and neither is in an answer or on a screen: the migration, and `translator = false` in the log line "an agent connected". `vault status` prints what it prints today.
- A test like the one for offline accounts holds that no file under `deploy/` turns it on.

**The port elsewhere:** a server's own settings (kick texts, chat formats) are found by address and port, and Java's port is filled in today. A Bedrock bot's are looked up under 19132. An admin who writes settings for a Bedrock server types `play.example.com:19132`.

---

## 4. Linking a Bedrock account

### The route
**`POST /api/v1/accounts/link/bedrock`, no body.** The flow's state is read through today's route, `GET /accounts/link/{flow_id}`.

Not a field in today's request: today's route takes no body, and an older server would ignore the field and **link a Java account**. A new route gets a 405 there, and nothing happens.

### Who may call it
- **"Admin" here is the roles Admin and Owner.** A Member gets the 404 of a route that's off, word for word.
- A new permission, `LinkBedrockAccount`, so the matrix shows it. It's asked again when the account is stored. (A demotion ends the user's sessions, which ends a running flow already.)
- An Admin's link waits for the Owner's approval, the Owner's is active at once: today's rule.
- **Linking again** follows the account's edition. It needs today's right on the account **and** the new permission. While Bedrock is off: 409.

### The flow
States and bounds are today's: one flow per person, the daily count, 5 minutes to finish after Microsoft's yes.
1. Microsoft's code, through `BedrockAuthProvider::start_device_flow` and `poll`.
2. A new device: `BedrockKeys::device()`, once for the flow, also over retries.
3. `bedrock_session(access, device)`.
4. `login_pair()`, `multiplayer_token(session, public key)`, `into_login`. **Only this tells the account's Xbox ID and gamertag.** The login itself is thrown away at once. No server is contacted.
5. The record is sealed, then the account and its bot are stored with their audit entry in one transaction.

### What each failure becomes
| What happened | State | What the person reads |
|---|---|---|
| No Bedrock player | `refused`, new reason `no_bedrock_player` | **"Open Minecraft Bedrock once with this account, then try again."** |
| Xbox refuses (banned, no Xbox profile, country, age, child, other) | `refused`, today's `xbox_*` | Today's texts |
| Linked already as Bedrock | `taken` | Today's |
| Declined, or the code ran out | `declined`, `expired` | Today's |
| Linking again with another Bedrock account | `refused`, `profile_mismatch`, with the security audit entry | Today's |
| A service is down, slow or limits us | Tried again for up to 5 minutes, then `failed` | "Link failed." |
| Minecraft refuses the session at step 4 | One new session, then `failed` | "Link failed." |
| An answer nobody knows, a token that doesn't fit, a key that can't be made | `failed`, `error` in the log with step and code | "Link failed." |
| PlayFab says it made a new player, though we never ask for one | `failed`, `error` in the log, nothing stored | "Link failed." |
| No readable gamertag | `failed`, `error` in the log, nothing stored | "Link failed." (Question 8) |

An unknown refusal never becomes "no player". Whether the sign-in can really tell a missing player is what the user's check shows. If it can't, the first row stays unused and I say so.

### Where it stops for now
**The one thing missing is the function that seals the record.** E1 defines it as a small port in a file of its own, `ports/bedrock_record.rs`:

```rust
fn seal(&self, account: AccountId, device: &BedrockDevice, refresh: &RefreshToken)
    -> Result<Vec<u8>, VaultError>;
```
- Part D's second half implements it, with its format (format byte, device number, device ID, refresh token) and its opening counterpart, in files of its own.
- **Stub:** in the tests, a sealer that uses the real vault with the real purpose `ms_bedrock` and a made-up content. So the flow is tested down to the stored row.
- **In the real server, no sealer is wired:** `serve` passes none. The route then answers as if Bedrock were off, `/me` stays silent, and a warning at the start says so if the switch is on. No sign-in starts whose result would be thrown away, and no Bedrock row can exist.
- **The line that joins the two** is one line in `cli/serve.rs`, in whichever pull request comes second.

### Quota, audit, limits
- **Quota:** it counts towards the same limit, as a second account. The limit binds Members only today, so it can't bind anybody here yet. It's counted all the same.
- **Audit:** `account.link` and `account.relink` as today, with `edition: "bedrock"`, the gamertag as `name` and `xuid` in place of `uuid`. Java's entries stay as they are: no edition means Java, as in the API.
- **Rate limit:** `Standard`, as today's link, and the same count of links a day.

### Two holes this closes
- **Sharing:** a grant would show a Bedrock account to a Member. E1 refuses every grant on one (409), until E2.
- **A demoted Admin:** their Bedrock account stays, but its bot stops: it runs only while its owner is an Admin or the Owner. They can still see and delete it.

### The tests
- Route: 401; Member 404 on and off, same body; Admin and Owner 404 while off; 429; the second start replaces the first. **No 422:** the route takes no body, as today's link.
- A bot's server: 422 for a Bedrock bot and a server not on the list, for each way of writing the address; allowed on the list; Java unaffected. A Member's answer never changes.
- The route-coverage test, and rows in the authorization matrix: off, on, link again, a grant on a Bedrock account.
- Flow: each row of the table above, over a scripted sign-in; a demotion before the end; nothing secret in any log line.
- `one_microsoft_account_links_once_as_java_and_once_as_bedrock`: two accounts, two bots, two in the count.

---

## 5. The API and the UI contract

| Change | An older app beside it | A newer app beside an older server |
|---|---|---|
| `POST /accounts/link/bedrock` | Never calls it | Never shows the choice: `/me` doesn't say so |
| `/me`: `may_link_bedrock: true`, sent only to an Admin or Owner while it's on, otherwise absent | Ignores it | Absent: no choice |
| `edition: "bedrock"` in accounts, labels and a finished flow (the field exists since P18.53) | v0.5.1 doesn't read it | Absent means Java |
| **An account's name: up to 32 characters** in `AccountResponse`, `AccountLabel`, `LinkFlowResponse`. An offline account's stays at 16 | Cuts it after 16 without a sign | Nothing |
| `RefusalReason`: `no_bedrock_player` | "Refused (no_bedrock_player)." | Nothing |
| `UnplacedReason`: `no_translator`, `bedrock_not_allowed`, `server_not_listed`, `owner_not_admin` | Shows the word as it came | Nothing |

- Only an Admin or the Owner can meet the last four in E1.
- **The Xbox ID is in no answer.** Nothing in the app shows a Java UUID either. It's in the audit entry alone.
- 422 for a server that isn't on the list is a field error on `server_address`: "This host allows Bedrock bots only on the servers in its configuration." Older apps show such a text already.
- `just gen` writes the TypeScript, the OpenAPI file changes with it, and the snapshots of `/me` and the accounts are read.

### Lines for `docs/ui-contract.md`
In place of "Not yet" under "An account's edition":
- `edition` is `java` or `bedrock` on every account, account label and finished link. Absent means Java.
- A Bedrock account's name is a gamertag: 1 to 32 characters, with spaces and `#`.
- `may_link_bedrock` in `/me`: only then offer Bedrock at linking. Absent for a Member, always.
- Start: `POST /accounts/link/bedrock`. The flow is Java's.
- New end of a link: `no_bedrock_player`, with the user's sentence. New reasons why a bot waits: the four above.
- A Bedrock account can't be shared yet (409).

### A real transfer: where it would go (not built here)
- **The fact:** a new disconnect reason in fleet-core with the address, brought by parts B and G1. The bot stops as after a kick.
- **The API:** the bot's last disconnect gets the kind `transferred` and a field `transfer_to`. The address is text from a server: cleaned, at most as long as a server address, shown as plain text, never a link and never dialled.
- **Who sees it:** the Owner. Anybody else who may see the bot reads an ordinary kick without a text. Today that answer is built without knowing who asks; the place that changes is where a bot's status is built in `handlers/bots.rs`.
- **The app:** in the "Last disconnect" line: "Sent to another server: play.example.com:19132".
- It isn't nearly free: a new reason goes through fleet-core, the wire, the database and the app, and nothing can produce it before G1. So G1 should carry it whole.

---

## 6. The app, minimal

**The label.** A line "Edition: Bedrock" on an account's card and page, and on its bot's card and page. **Only Bedrock ones get it in E1.** A Java account stays as it is, so a host without Bedrock sees no change and a Member sees no word of it. The design track's rule (always "Java" or "Bedrock") comes with the new interface. (Question 6.)

**The choice at linking.** Two options above "Get a code", Java chosen first. Only when `/me` says so. Without it the screen is today's.

**Hidden while off or for a Member:** the choice, and "Link again" on a Bedrock account. On a Bedrock account the "Share" part is hidden too, for everybody.

**The head:** the app shows no player's head anywhere today, so there's nothing to draw in E1. The drawn head comes with the new interface. ADR-0067 found no public source for a Bedrock skin.

**Takeover and live view:** neither exists yet. When they're built, they ask the edition.

### The texts
| Where | Text |
|---|---|
| The fact on card and page | "Edition" / "Bedrock" |
| The choice | "Edition": "Java", "Bedrock" |
| Link screen, Bedrock chosen | "Get a code, enter it on Microsoft's page, and sign in with the account you play Minecraft Bedrock with." |
| Under it, and on the account's page | "A Bedrock account is only for servers that allow bots." |
| No player | "Open Minecraft Bedrock once with this account, then try again." |
| Bot waits, no translator | "No agent with a Bedrock translator" |
| Bot waits, switched off | "Bedrock accounts not allowed" |
| Bot waits, server not on the list | "Server not on the host's Bedrock list" |
| Bot waits, owner demoted | "Its owner isn't an Admin any more" |
| Start refused | "Bedrock accounts not allowed." |

The warning about codes from other people stays above both. In E1 no friend can start this, so only an Admin and the Owner read these texts.

### Pictures and stories
- **New screenshots, each light and dark:** the link screen with the choice; the end without a player; a Bedrock account's page; a Bedrock bot's page while it waits; the accounts with one of each. About 10 pictures.
- **Today's 296 stay as they are** if only Bedrock is labelled. With "Java" everywhere, up to 92 of them change (those with accounts, bots or home in their name).
- **Stories:** link a Bedrock account to its end; the missing player; the choice isn't there for a Member and while off; a server that isn't on the list. The e2e fake backend learns the edition and the new route.
- **One new command in the desktop app,** with every list it belongs in (permissions, hardening script, IPC contract, the count a test pins). It's a direct call, never a cached query: its answer holds the code.

---

## 7. What reads every account as Java today

All of this goes into the **first** pull request, before a Bedrock row can exist.

| Who | Today | Then |
|---|---|---|
| `vault rotate-key` | Opens each envelope as a Java refresh token. **One Bedrock row would stop the whole rotation** | A third record, `SealedRecord::BedrockSignIn`, with the purpose `ms_bedrock`, chosen by the row's edition |
| `vault status` | Counts it as a refresh token. Reads headers only, so it wouldn't fail | Counts it apart. The words "Bedrock sign-ins" appear only when there are some |
| Each list of accounts and bots | A name that isn't a Java name fails the **whole** list | Reads the name by the edition |
| The reconciler's facts, the record of a bot being released | Java or offline | Three kinds |
| Java's token service, a link's end, linking again | Take a Microsoft account | The new case isn't one: refused before anything is asked of Microsoft. Held by tests |
| Grants, the users' account lists, audit entries | A Java name | Either name |
| The API's constant `EDITION` (6 places) | Always Java | The row's |

- `database check`, the backup and retention don't look at an account's kind.
- **The purpose has to be the same in both parts.** So E1 adds `ms_bedrock` to the vault, and part D uses it.
- Tests: a rotation over a TOTP secret, a Java token and a Bedrock record; a Bedrock envelope that's opened as a Java one fails; every list with one row of each kind. The tests' trick that reads accounts as Bedrock (`read_accounts_as_bedrock`) goes away.

---

## 8. What it shares with part D's second half

| File | E1 | Part D, second half |
|---|---|---|
| `ports/vault.rs`, `infra/crypto/vault.rs`, `ports/envelopes.rs`, `infra/sqlite/envelopes.rs`, `app/vault.rs`, `cli/vault.rs` | **All of it** | Only uses it |
| `ports/accounts.rs`, `infra/sqlite/accounts.rs` | **All of it,** with reading and replacing a Bedrock record | Only uses it |
| `grpc/registry.rs` | The fence | One type in the answer to a session request |
| `app/agents/session_grants.rs` | The policy it hands to `placeable` | The Bedrock arm |
| `app/session_tokens/` | One test | **All of it** |
| The record's format | The port, one file | **The implementation, in files of its own** |
| `cli/serve.rs` | The configuration | The token service, and the joining line |
| `metrics.rs` | Nothing | The label `bedrock` |
| A scripted Bedrock sign-in for tests | A file of its own in `tests/accounts/support/` | Uses it |

**The cut:**
1. E1's first pull request is merged first. It holds everything both need. It depends only on `main`.
2. Then the two run side by side: E1's second one (configuration, route, flow) and part D's second half. They meet in the two files marked above, a few lines each, and in `cli/serve.rs`.
3. The scripted sign-in is E1's first commit of the second pull request. You merge that commit into the other branch, or part D writes it if it starts first. Tell me which.

**If part D's second half starts before my first one is merged,** it can begin with the record's format and the token service's steps. It has to wait for the stored account.

---

## 9. Files, size and pull requests

### First: the database and the agents' rule
About **2,800 lines, 8 commits**, two thirds of it tests. From `main`. 🔴 test first.
- fleet-core: `placement.rs`, `bot/shown.rs`, the account and identity types, `value/server_key.rs`
- fleet-server: `migrations/0022`, `.sqlx/`, `infra/sqlite/{accounts,bots,envelopes,grants,store}.rs`, `ports/{accounts,bots,envelopes,vault,live_agents,grants}.rs`, `infra/crypto/vault.rs`, `app/vault.rs`, `cli/vault.rs`, `grpc/{registry,reconciler}.rs`, `grpc/control/session.rs`, `app/bots/mod.rs`, `http/handlers/{mod,accounts,users,bots}.rs`
- fleet-api-types: the name's length, `no_translator`; `just gen`
- the app: only the text for `no_translator`
- fleet-integration: the last release's agent
- an ADR (the next free number; 0070 is missing here, so I take 0073 unless you say otherwise), the threat model, `docs/development.md`, Plan.md
- **Needs the container slot** for the case with the published agent.

Nobody sees anything of it. It stands alone: every account is a Java one.

### Second: the configuration, the route, the flow
About **3,000 lines, 9 commits.** Needs #212 on `main`.
- `config/`, `PlacePolicy` with its places and about 20 test constructors, `app/bots/settings.rs`, `app/link_flows/`, `ports/bedrock_record.rs`, `app/grants.rs`, `http/router.rs`, `http/handlers/{accounts,me,bots}.rs`, `authz/`, the matrix, `deploy/env.example`, the runbook, `docs/ui-contract.md`
- fleet-client's call belongs here, so that its tests run against the server
- It touches `deploy/`, so CI runs the stack. **The container slot** only if I should run that here too.

It stands alone: with no sealer wired, the route is off everywhere.

### Third: the app
About **1,300 lines and 10 pictures, 5 commits.**
- `packages/ui/src/features/{accounts,bots}`, `api/`, `apps/desktop/src-tauri/` (one command), `apps/desktop/e2e/`
- **Needs the container slot:** `just shots`, and `just shots-update` for the new pictures. I read every one.

It can be built beside part D's second half, since they share no file.

**The sizes are estimates,** taken from P18.53 (2,657 lines added) and the size of today's link flow and its tests (about 5,000 lines).

**Weakened:** nothing planned. **New dependencies:** none. After changing public signatures in fleet-core I search `spikes/` for them.

---

## 10. What I need decided

1. **The migration without a rebuild, with the Xbox ID in `mc_uuid`?** I recommend yes. The other way is a clean column of its own and a rebuild that has to run outside sqlx's transaction.
2. **Going back to v0.5.1 needs the restore. Is that enough?** I recommend yes, with the runbook saying it first. The lossless way would be a maintenance command of its own.
3. **A route of its own instead of a field?** I recommend yes: beside an older server a field would link a Java account.
4. **A Member gets 404 also while Bedrock is on?** I recommend yes. A 403 would tell them.
5. **How the app learns that it's on:** the field in `/me`, for an Admin and the Owner only. I recommend that. The list of servers itself isn't shown to anybody.
6. **The label only on Bedrock accounts, or "Java" too?** I recommend only Bedrock in E1, because of "nothing may tell a Member" and "exactly as before". The other reading of ADR-0067 shows both, and changes up to 92 pictures. **This is a wish of the user's (T-7), so perhaps theirs to say.**
7. **No sharing of a Bedrock account, and a demoted Admin's Bedrock bot stops, until E2?** I recommend both. Without them a friend gets Bedrock before C and F.
8. **A sign-in without a readable gamertag: refuse the link?** I recommend yes for now: an account without a name can't be told apart in the list. The user's check shows what form the name has. If it's often missing, I'd store "Bedrock account" and correct it at the next login instead.
9. **A server that isn't on the list: 422 at the address field?** I recommend yes. Today's apps show it in the right place.
10. **On with an empty list: start with a warning?** I recommend yes. Refusing to start would take the Java bots down over a Bedrock setting.
11. **The audit entry holds the Xbox ID and "bedrock"?** I recommend yes, as Java's holds the UUID. Java's entries stay unchanged.
12. **Who sees a transfer and its address: the Owner alone, or Admins too?** I recommend the Owner alone ("to me as the admin only"). Widening it later is easy. **The user's to say.**
13. **Who writes the scripted sign-in for the tests,** if part D's second half starts first (section 8)?

**Left for E2, as ADR-0067 has it:** Bedrock for everybody, any server, "stop the bot first", what the first version leaves out, and the hint that a person's Java and Bedrock bot are one player on a server that links the two.

---

## For the record
- **Refused commands:** none.
- **What the user typed here:** nothing about the work. A few times a line came without a tag that asked me to say in a few words what I was doing; I answered in a line.
- **State of the worktree:** `git status` is empty, still at `dded4533`. This file is under `target/`, which git ignores.
- **Not checked:** whether v0.5.1 opens a database whose columns were taken back; the SQLite version inside the server's build; how the stack test can best write the Bedrock row (I read its code, I didn't run it).
