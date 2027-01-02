---
paths:
  - "crates/fleet-server/**"
---

# fleet-server
Moved from `CLAUDE.md` word for word; it points here.

## The database file
- **Only `migrate` creates the database outside dev mode** (ADR-0033). `serve` and `user create-owner` open it through `cli::open_database`, which refuses a missing file unless `dev_mode` is on; every other command opens it with `sqlite::open_migrated`, which never creates or migrates. A new command that opens the database takes one of the two, never `sqlite::open`.
- **A migration never drops or rebuilds a table another one points at** (ADR-0074, E1): sqlx runs it inside a transaction, where foreign keys stay on, so the rows that hang on it by `ON DELETE CASCADE` go too, and `PRAGMA foreign_key_check` says nothing. Add a column. A migration that touches a table with rows is proven by comparing the rows of every table before and after, as `tests/account_edition` does.
- **Which player `mc_uuid` and `mc_name` mean is `infra/sqlite/player.rs`'s to say,** by the row's `edition`: a Bedrock account's Xbox ID is in `mc_uuid`. A query that reads one of them reads `edition` too. A sealed sign-in's vault purpose follows the edition as well (`ms_refresh`, `ms_bedrock`).
- **Nobody below Admin learns whether the host allows Bedrock accounts** (ADR-0074, E14), about one they still own neither. An answer that depends on `[bedrock]` asks for the role first and gives a Member the same on both hosts; `bedrock_http::no_route_tells_a_member_whether_the_host_allows_bedrock` asks every route there is. What decides about a bot's place takes the `PlacePolicy`, never the configuration.

## Writes
- **The write pool's `after_release` hook is part of the write path** (`infra/sqlite/commits.rs`): it settles the commit count, and it closes a write connection that comes back still counted as inside a transaction, which SQLite ended by itself (a full disk), so the pool opens a new one; without that, every later `BEGIN IMMEDIATE` on the pool's one connection is refused (ADR-0033). The write pool keeps no lifetime (ADR-0020, S39): sqlx would then close a connection without the hook.
- Writes go through `Store::write()`, a `WriteTx` on the one write connection. Its `commit(entry)` takes the audit entry, so nothing commits unaudited, except through `commit_unaudited(UnauditedWrite)`, whose named exemptions (`SessionTouch`, `SessionRotate`, `LoginAttemptsPurge`, the ingest's `EventBatch`, which writes only chat rows and a held bot's sticky crossing, U17) each have an ADR note, and through the retention task's own transaction, `Store::retention_batch()`, which can only delete, one table per batch, summed up in an hourly `retention.purge` entry (U20), and which only `app::retention` opens (R57); a new exemption needs the user's approval and its own note (ADR-0015, ADR-0016, ADR-0019, ADR-0020). Keep it short: no password hashing, crypto or network calls while it's open (ADR-0015).

**The gRPC port:**
- Its listener bounds each connection's age itself: 80 s, lifted only while an agent's welcomed stream lives. fleet-server's `clippy.toml` bans tonic's server-wide `max_connection_age`, its grace and `Server::timeout`, which would cut agents' streams (ADR-0019, U7).
- An agent's identity comes only from its client certificate's fingerprint and SAN, never from what it sends (ADR-0019).
- **An agent ends its stream at a message it can't read,** so a message an older release doesn't know goes only to a stream whose hello names a script API level that knows it: a scripted mode through `registry::needs`, a question what a bot sees only at level 2 (`read_screen`), a watch of a bot's live facts only at facts level 1 (`watch_facts`; ADR-0063, F5). Its bot answers the older agent's reason at once, never by waiting (ADR-0036, D13; ADR-0053, E5). **A Bedrock bot goes only to an agent whose hello says `translator`** (ADR-0071): an older agent can't read its account, and would lose its stream at it again and again. The placement chooses by it, and `registry::needs` and `runs` refuse as the second fence: for the full reconcile, an assignment, a changed spec, and a Bedrock grant.
- **A bot's live facts live in `app/live_facts.rs` alone** (ADR-0063, C1 to C8): in memory, while somebody watches. They never go over the event bus, and no line logs one. What a viewer may have of them is `Rights::may_watch`'s to say and nobody else's: a new part names its permission there. Whatever a person can send to an agent many times at once leaves room in its queue, as `watch_facts` does: a full queue ends the stream.
- **A bot's live view lives in `app/live_view/`, its socket in `http/view_socket.rs`** (ADR-0081, W9 and W10):
  - **A frame goes out only through `Judge::passes`,** asked behind the frame it's for, and nothing is awaited between it and the send. So whatever took the viewer's right away was answered after the frame was made. A new kind of frame goes the same way.
  - **Nothing waits for a viewer.** What one may take of the server has a bound in `places.rs`, `ring.rs` or `pace.rs`, and the sum at the top of `mod.rs`, which ADR-0081 and the config's docs name too, is worked out again with a new one.
  - **Its lock is taken before the registry's,** never across an await; the registry tells it things (`ViewKeeper`) only once it let go of its own.
  - **Nothing of a view goes to a stream below `VIEWS_LEVEL`,** and what such a stream says of one goes nowhere. An agent's word counts only behind a `ViewStatus` of the newest watch.
  - **Who watches is told by `OwnersLine` alone,** to the account's owner, and never about themselves. A new way to lose the right takes a name off at once: `Rights::names_watcher` decides, never the socket's end.
- **A route that takes a body and writes nothing asks again behind the body who's asking,** with `AuthUser::asks_again`, as the watch, a live view's ticket and the chat formats' preview do: first its session (`TokenService::check_socket`), then the rights as they are (`Rights::stands`), and only then it judges. `AuthUser` reads both before the body, which can come as late as the request's timeout allows. A write re-reads its acting user in its transaction anyway.
- **A question to an agent** (what a bot sees) waits on the stream that holds the bot, bounded in number per stream, and only that stream's answer settles it; the stream's end drops it, and the caller's wait has its own bound (ADR-0053, E5).

Server module layout:
```
fleet-server/src/
  main.rs  lib.rs  config.rs  metrics.rs   # metrics.rs: ServerMetrics, every series and its fixed labels (P12.4)
  cli/        # serve, migrate, healthcheck, user create-owner, vault status, vault rotate-key, vault create-key, pki init, pki server-cert, agent create-enrollment-token, agent list, agent disable, agent release, backup, database check
  app/        # services: auth, users, accounts, backup, bots, modes, server_settings, agents (connections, renewal), certificates, enrollment, audit, events, event_tickets, live_facts, live_view, retention, vault
  ports/      # repository and provider traits
  infra/      # sqlite/ (sqlx repos), crypto/ (vault, tokens, passwords), msauth/ (Microsoft's account flows over HTTP; bedrock/, a Bedrock account's), pki/ (the CA, certificates, CSRs)
  http/       # router.rs (the API's router and the metrics port's), middleware/, extractors/, handlers/<resource>.rs, error.rs, openapi.rs, ws.rs, view_socket.rs
  grpc/       # listener.rs, status.rs, enrollment.rs, control/ (gate, session, grants, outbound, renew), registry.rs, reconciler.rs (the scheduler's choice is fleet-core's placement)
```
