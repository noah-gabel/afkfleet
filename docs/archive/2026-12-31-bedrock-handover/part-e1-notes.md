# Notes for E1's brief (P18.56), collected while the wire and D were built

Sources: `target/briefs/reports/p18-53/report-1.md`, `report-2.md`, `review-report.md`; `target/briefs/reports/p18-54/report-1.md` (D's plan).

## The rule E1 must enforce (ADR-0071)
- The server never assigns a Bedrock bot to an agent whose hello didn't say `translator`. The placement chooses by it; `registry::needs` and `runs` refuse as the second fence for the full reconcile, an assignment, **a changed spec (`UpdateBotSpec`)**, and a Bedrock grant; also the moment an agent comes back without its translator.
- The server reads `Hello.translator` and drops it today: keep it where `facts` and `script_api` are kept per stream, and log it in "an agent connected".
- A test at a stream whose hello says `false`. The run the review wants: the last release's agent against a server with one Bedrock bot and one Java bot, the rule held (the old agent keeps its Java bot) and broken on purpose (it loses its stream).
- A bot without an agent for this reason has to say why in the app.

## The database
- **Two tables tie `kind = 'microsoft'` to a Java UUID:** `mc_accounts` (`0008_mc_accounts.sql:62`) and `releasing_bots` (`0015_releasing_bots.sql:65`).
- The unique index on `mc_uuid` is what keeps an account from being linked twice; a Bedrock account needs the same on its Xbox ID, beside a Java link of the same person (the user: two accounts, two bots).
- **The CHECK can only change by rebuilding the table. `bots` and `account_grants` point at it with `ON DELETE CASCADE`, and SQLite's `DROP TABLE` deletes the rows first while foreign keys are on: done carelessly it deletes every bot and grant.** No migration here has rebuilt a table yet. A test with rows in all three tables, before and after.
- `infra/sqlite/bots.rs:1157-1168` makes `BotAccount` from the account's kind: it needs the edition; `McIdentity` needs the Xbox ID in place of a Java UUID.
- `ServerKey` always fills in port 25565: a Bedrock server without a port must use 19132, or its settings are found under the wrong server.

## The vault
- `vault status` and `vault rotate-key` read every row's envelope as `ms_refresh`: **they must learn the Bedrock purpose in the same change that lets the first Bedrock row exist,** or a Bedrock row stops a rotation.

## The API and the app
- `handlers/mod.rs` has one constant, `EDITION`: each use becomes the row's edition.
- The API's account name holds 16 characters (`MC_NAME_MAX_CHARS`), the stored name is a `McUsername`; a gamertag can have more, with spaces and `#`. `BoundedText<16>` cuts without a sign, so today's app shows the first 16 characters.
- `LinkFlowResponse.edition` stays absent beside an older server: the screen has to read that as Java itself.
- Today's linking needs a Java profile (`app/link_flows/mod.rs:33`) and stores its UUID; a Microsoft account that owns only Bedrock has neither.
- The request that chooses the edition at linking (admins only, hidden while Bedrock is off); "No Bedrock profile yet. Start Minecraft: Bedrock Edition once with this account, then link it again." if D's check shows the sign-in can tell.
- A skin head for a Bedrock account, else the drawn head (the user's wish 3).
- Audit entries name an account without its edition: decide.
- Drop `FlakyStore::read_accounts_as_bedrock` in the server's tests once a row can say Bedrock.

## For G1's brief (P18.57)
- `bot.name` of a Bedrock bot is the login's gamertag; what it is when there's none is G1's to decide: **never the Java name the bot joins the translator with** (a sell script would take its own listings for somebody else's). `docs/scripting.md` and ADR-0052 follow, with a line in the script's log. The conversion can't tell "none sent" from "didn't fit" today.
- azalea logs in to the translator with a `McUsername` (16 characters, no spaces): G1 chooses that name.
- Never hand out a login that ends within the connect timeout (`ManagedCredentials::lasts` knows Java sessions alone).
- `SessionCredentialProvider` answers `SessionCredentials`: a Bedrock bot needs its own way, or the port answers `GrantedSession`.
- Set `translator` in the hello from the agent's configuration; take the two refusals in `managed/credentials.rs` away for an agent that has one.
- Whether the keeper ends itself when Java hangs (A's report): G2.

## For B's brief (P18.52)

## For C1's brief (P18.55)
- Dial `address.port_on(Edition::Bedrock)`, never `port()`. No SRV lookup.
- The agent's metrics port (9481) can be reached from the translator's network: bound what the agent opens there.
