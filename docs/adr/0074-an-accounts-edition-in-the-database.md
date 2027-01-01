# 0074. An account's edition in the database, and the agents a Bedrock bot may go to

- **Status:** Accepted
- **Date:** 2026-12-31
- **Related:** P18.56; [ADR-0067](0067-bedrock-accounts-through-a-translator.md) (the plan: the first piece of its part E1), [ADR-0071](0071-the-wire-for-bedrock-accounts.md) (the wire, and the rule it left to this part), [ADR-0015](0015-fleet-server-conventions-and-phase-6-refinements.md) (migrations), [ADR-0018](0018-microsoft-accounts-and-vault-conventions-and-phase-9-refinements.md) (the vault)

## Context
The server is to know Bedrock accounts before anybody can link one. Two things can go badly wrong: a migration that loses what hangs on an account, and an agent that's sent a Bedrock bot it can't read, which ends its stream for all its bots, over and over (ADR-0071). **Nothing here makes a Bedrock account:** the configuration, the linking and the screens come later.

## Decisions
### The database
- **E1. A column, never a new table.** Migration 22 adds `edition` to `mc_accounts` and `releasing_bots`, `'java'` for every row there is. `bots`, `account_grants` and `chat_messages` hang on an account by `ON DELETE CASCADE`, and sqlx runs a migration inside a transaction, where foreign keys can't be turned off. A rebuild of the table empties all three, and `foreign_key_check` finds nothing wrong. **So a migration is proven by comparing rows.** Seen: against the obvious rebuild, `the_edition_migration_loses_no_row` fails with every grant gone.
- **E2. The Xbox ID is in `mc_uuid`,** as `00000000-0000-0000-xxxx-xxxxxxxxxxxx`. The table wants a UUID for every Microsoft account, and only a rebuild could change that. The price is a column whose name says Java. A Java player's UUID never has that form, so one person may link both, and the same Bedrock account only once. `infra/sqlite/player.rs` alone turns one into the other. It neither writes nor reads a Java player with a UUID of that form.
- **E3. Which player an account is, is one type,** `Player`: a Java profile, an Xbox account, or an offline name. So a row can't be half of each. What doesn't agree reads as `Corrupt`, naming the column and never the value.
- **E4. A name is an `AccountName`,** a Java name or a gamertag, read by its row's edition. The API's names hold 32 characters. An app from before cuts a longer one after 16, which spoils a label and nothing else.
- **E5. The sealed sign-in has a purpose of its own, `ms_bedrock`,** in the column the Java token has. Neither opens as the other. `vault status`, `vault rotate-key` and the rotation's audit entry count Bedrock sign-ins apart, and only where there are some.
- **E6. Java's link flow and its token service refuse a Bedrock account** before Microsoft is asked.
- **E7. An audit entry says `edition` for a Bedrock account alone,** with its Xbox ID. One without it is a Java or an offline account's, as every entry so far.

### Which agent gets a Bedrock bot
- **E8. One rule, asked in two places.** `Needs` is what a bot asks of an agent, `Runs` what the agent's hello offers, kept for its stream and never stored. The placement chooses by it. `grpc/registry.rs` asks again before it sends a full reconcile, an assignment, a changed spec or a session grant.
- **E9. A missing translator is named before a missing script level:** an update alone brings only the second. A bot that waits for one says `no_translator`, "No agent with a Bedrock translator".
- **E10. The grant's fence is there before any Bedrock grant is,** so that whoever makes one can't forget it.

**Broken on purpose,** and what the tests over the real port showed (`grpc_control::bedrock`, with a reader that knows an account's two older kinds and ends its stream at a third):

| Off | What happened |
|---|---|
| The placement's fence | The registry refused every message with the bot in it, the Java bots' reconcile too. The old agent's stream lived, but its Java bots waited, so the tests fail |
| Both | The old agent was sent the Bedrock bot and ended its stream |
| The registry's fence | Nothing over the port, since the placement holds. Its own unit test fails |

## Consequences
- **Going back to 0.5.1 needs a restore.** An older server refuses a database a newer one migrated, on every host, with Bedrock or without. What happened after the backup is lost, and an account whose token Microsoft has renewed since may have to be linked again. The runbook says so first. Accepted by the orchestrator: no command takes the column back without loss.
- **The backup `update` takes is pruned like any other,** after `backup_keep` newer ones (14 days by default). Whoever wants the way back for longer copies it away.
- **A new query on accounts or bots reads the edition with the rest,** and a match on `Player` or `AccountCredential` names every case.

## Options not taken
- **A clean column for the Xbox ID and a rebuild on a connection of its own,** foreign keys off, outside sqlx's transaction: code in the start-up path for a nicer name.
- **`kind = 'bedrock'`:** the table's own check allows two kinds, so it's a rebuild again, and each older rule for a Microsoft account would have to be said twice.
- **prost in fleet-server's tests,** to read with v0.5.1's own message forms: fleet-proto's `peers` has them and holds that such an agent finds no account in a Bedrock bot. The real agent is in the stack's test.
