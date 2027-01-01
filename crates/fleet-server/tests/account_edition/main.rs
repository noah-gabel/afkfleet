//! What migration 22 does to a database of the releases before it (Plan.md
//! P18.56; ADR-0074): every account keeps its row and everything that points
//! at it, and becomes a Java one. Every release from v0.1.0 to v0.5.1 left
//! the same schema, version 21, so there is one shape to come from.
//!
//! **Why rows are compared, not only the schema:** a rebuild of
//! `mc_accounts`, the way most changes of a table's rules go, empties every
//! table that points at it with `ON DELETE CASCADE` (the bots, the grants
//! and the chat), and `PRAGMA foreign_key_check` finds nothing wrong
//! afterwards. The last test here shows it, on the server's own SQLite.
// Integration tests are test code, but clippy only applies the test allowances
// of clippy.toml (unwrap, panic, …) inside `#[cfg(test)]`; without this, the
// helper functions below would count as library code.
#![cfg(test)]

#[path = "../tables/mod.rs"]
mod tables;

use std::collections::BTreeMap;
use std::path::Path;

use fleet_server::infra::sqlite::{DatabaseOptions, MIGRATOR, PoolRole, connect_options};
use sqlx::SqlitePool;
use sqlx::migrate::Migrator;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tables::{Ids, TABLES, dump, dump_the_others, fill};

/// The version every release before this one left.
const BEFORE: i64 = 21;
/// The migration these tests are about. A later one has tests of its own.
const EDITION: i64 = 22;

/// Where the migration that wasn't written lies; its file says why.
const REBUILD: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/account_edition/rebuild");

const WHEN: &str = "2027-01-15T08:00:00.000Z";
/// A valid Argon2id PHC string (not a real hash).
const PHC: &str = "$argon2id$v=19$m=19456,t=2,p=1$c2FsdHNhbHQ$aGFzaGhhc2g";
const AFK: &str = "01a14202-2800-7000-8000-000000000001";

/// Every account a release could have stored: its kind, its UUID, its status
/// and that one's reason.
const ACCOUNTS: [(&str, Option<&str>, &str, Option<&str>); 7] = [
    (
        "microsoft",
        Some("069a79f4-44e9-4726-a5be-fca90e38aa01"),
        "active",
        None,
    ),
    (
        "microsoft",
        Some("069a79f4-44e9-4726-a5be-fca90e38aa02"),
        "pending",
        None,
    ),
    (
        "microsoft",
        Some("069a79f4-44e9-4726-a5be-fca90e38aa03"),
        "reauth_required",
        None,
    ),
    (
        "microsoft",
        Some("069a79f4-44e9-4726-a5be-fca90e38aa04"),
        "refused",
        Some("xbox_banned"),
    ),
    // Not one Mojang gives out; a row may hold any but the nil one.
    (
        "microsoft",
        Some("ffffffff-ffff-ffff-ffff-ffffffffffff"),
        "active",
        None,
    ),
    ("offline", None, "active", None),
    ("offline", None, "active", None),
];

/// The ID of row `n` of the kind `of`.
fn id(of: u8, n: usize) -> String {
    format!("018bcfe5-68{of:02}-7bab-abab-{n:012}")
}

const USERS: u8 = 0;
const AGENTS: u8 = 1;
const ACCOUNT_IDS: u8 = 2;
const BOTS: u8 = 3;

/// The write pool's settings for `options`, without migrating.
async fn raw_pool(options: SqliteConnectOptions) -> SqlitePool {
    SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(connect_options(
            options,
            PoolRole::Write,
            &DatabaseOptions::default(),
        ))
        .await
        .unwrap()
}

/// A database of the last release, with rows in every table: three users, two
/// agents, every account of [`ACCOUNTS`] with its bot, a grant, a chat line
/// and an open release record, and a row of each other table.
async fn last_release(options: SqliteConnectOptions) -> SqlitePool {
    let pool = raw_pool(options).await;
    MIGRATOR.run_to(BEFORE, &pool).await.unwrap();
    for n in 0..3 {
        let (user, name) = (id(USERS, n), format!("user{n}"));
        let role = if n == 0 { "owner" } else { "member" };
        sqlx::query!(
            "INSERT INTO users (id, username, password_hash, role, disabled, created_at, password_changed_at)
             VALUES (?1, ?2, ?3, ?4, 0, ?5, ?5)",
            user,
            name,
            PHC,
            role,
            WHEN
        )
        .execute(&pool)
        .await
        .unwrap();
    }
    for n in 0..2 {
        let (agent, name) = (id(AGENTS, n), format!("agent-{n}"));
        sqlx::query!(
            "INSERT INTO agents (id, name, enabled, created_at) VALUES (?1, ?2, 1, ?3)",
            agent,
            name,
            WHEN
        )
        .execute(&pool)
        .await
        .unwrap();
    }
    for n in 0..ACCOUNTS.len() {
        account(&pool, n).await;
    }
    fill(
        &pool,
        &Ids {
            owner: id(USERS, 0),
            friend: id(USERS, 1),
            account: id(ACCOUNT_IDS, 0),
            one: id(AGENTS, 0),
            two: id(AGENTS, 1),
            held: id(BOTS, 0),
        },
    )
    .await;
    let owner = id(USERS, 0);
    sqlx::query!(
        "INSERT INTO audit_log (at, actor_user_id, action, outcome) VALUES (?1, ?2, 'test.setup', 'success')",
        WHEN,
        owner
    )
    .execute(&pool)
    .await
    .unwrap();
    pool
}

/// Account `n` of [`ACCOUNTS`] with everything that points at it.
async fn account(pool: &SqlitePool, n: usize) {
    let (kind, uuid, status, reason) = ACCOUNTS[n];
    let (account, bot, name) = (id(ACCOUNT_IDS, n), id(BOTS, n), format!("AfkBot{n}"));
    let (owner, friend, agent) = (id(USERS, 0), id(USERS, 2), id(AGENTS, n % 2));
    let envelope = uuid.map(|_| vec![u8::try_from(n).unwrap(); 61 + n]);
    sqlx::query!(
        "INSERT INTO mc_accounts
             (id, owner_user_id, kind, mc_uuid, mc_name, refresh_envelope, status, status_reason, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        account,
        owner,
        kind,
        uuid,
        name,
        envelope,
        status,
        reason,
        WHEN
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query!(
        "INSERT INTO bots
             (id, account_id, server_address, mode_id, desired_state, agent_id, last_state, last_state_at)
         VALUES (?1, ?2, 'mc.example.com', ?3, 'running', ?4, 'online', ?5)",
        bot,
        account,
        AFK,
        agent,
        WHEN
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query!(
        "INSERT INTO account_grants (account_id, user_id, level, granted_by, granted_at)
         VALUES (?1, ?2, 'control', ?3, ?4)",
        account,
        friend,
        owner,
        WHEN
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query!(
        "INSERT INTO chat_messages (bot_id, direction, kind, text, truncated, at)
         VALUES (?1, 'in', 'system', 'a message', 0, ?2)",
        bot,
        WHEN
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query!(
        "INSERT INTO releasing_bots (bot_id, agent_id, account_id, kind, mc_uuid, mc_name, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        bot,
        agent,
        account,
        kind,
        uuid,
        name,
        WHEN
    )
    .execute(pool)
    .await
    .unwrap();
}

/// Every row of every table, over the columns version 21 has: whole but for
/// the two tables that get a new one, which are read column by column.
async fn everything(pool: &SqlitePool) -> BTreeMap<&'static str, Vec<String>> {
    macro_rules! rows {
        ($query:literal) => {
            sqlx::query!($query)
                .fetch_all(pool)
                .await
                .unwrap()
                .iter()
                .map(|row| format!("{row:?}"))
                .collect::<Vec<_>>()
        };
    }
    let mut tables = dump_the_others(pool).await;
    tables.insert(
        "mc_accounts",
        rows!(
            "SELECT rowid, id, owner_user_id, kind, mc_uuid, mc_name, refresh_envelope, status,
                    created_at, status_reason
             FROM mc_accounts ORDER BY rowid"
        ),
    );
    tables.insert(
        "releasing_bots",
        rows!(
            "SELECT rowid, bot_id, agent_id, account_id, kind, mc_uuid, mc_name, created_at
             FROM releasing_bots ORDER BY rowid"
        ),
    );
    tables
}

/// The SQL of every table, index and trigger, by its name.
async fn schema(pool: &SqlitePool) -> BTreeMap<String, Option<String>> {
    sqlx::query!(r#"SELECT name AS "name!", sql FROM sqlite_schema ORDER BY name"#)
        .fetch_all(pool)
        .await
        .unwrap()
        .into_iter()
        .map(|row| (row.name, row.sql))
        .collect()
}

#[sqlx::test(migrations = false)]
async fn the_edition_migration_loses_no_row(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let pool = last_release(options).await;
    let before = everything(&pool).await;
    assert_eq!(before.keys().copied().collect::<Vec<_>>(), TABLES);
    for (table, rows) in &before {
        assert!(!rows.is_empty(), "no row of {table} to lose");
    }

    MIGRATOR.run_to(EDITION, &pool).await.unwrap();

    let after = everything(&pool).await;
    for (table, rows) in &before {
        assert_eq!(after.get(table), Some(rows), "{table}");
    }
    assert_eq!(after.len(), before.len());
    let whole = dump(&pool).await;
    for table in ["mc_accounts", "releasing_bots"] {
        for row in &whole[table] {
            assert!(row.contains(r#"edition: "java""#), "{table}: {row}");
        }
    }
}

#[sqlx::test(migrations = false)]
async fn the_schema_changes_in_two_tables_only(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let pool = raw_pool(options).await;
    MIGRATOR.run_to(BEFORE, &pool).await.unwrap();
    let before = schema(&pool).await;

    MIGRATOR.run_to(EDITION, &pool).await.unwrap();

    let after = schema(&pool).await;
    assert_eq!(
        before.keys().collect::<Vec<_>>(),
        after.keys().collect::<Vec<_>>(),
        "nothing comes and nothing goes"
    );
    let changed: Vec<&str> = before
        .iter()
        .filter(|(name, sql)| after.get(*name) != Some(*sql))
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(changed, ["mc_accounts", "releasing_bots"]);
    let added: Vec<String> = changed
        .iter()
        .map(|&table| {
            let (old, new) = (
                before[table].as_deref().unwrap(),
                after[table].as_deref().unwrap(),
            );
            let same = old
                .char_indices()
                .zip(new.chars())
                .find(|((_, old), new)| old != new)
                .map_or(old.len(), |((at, _), _)| at);
            let (head, tail) = old.split_at(same);
            new.strip_prefix(head)
                .and_then(|rest| rest.strip_suffix(tail))
                .unwrap_or_else(|| panic!("a rule {table} had is gone: {new}"))
                .to_owned()
        })
        .collect();
    assert_eq!(added[0], added[1], "the same rule for the same shape");
    insta::assert_snapshot!(added[0]);
}

/// Why migration 22 adds a column and rebuilds nothing. sqlx runs a migration
/// inside a transaction, where `PRAGMA foreign_keys = OFF` does nothing, so
/// dropping the old table deletes its rows, and with them everything that
/// points at an account.
#[sqlx::test(migrations = false)]
async fn a_rebuild_would_have_emptied_every_table_that_points_at_an_account(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let pool = last_release(options).await;
    let before = everything(&pool).await;

    let mut rebuild = Migrator::new(Path::new(REBUILD)).await.unwrap();
    // The versions before it are the server's, not of its folder.
    rebuild.set_ignore_missing(true);
    rebuild.run(&pool).await.unwrap();

    let after = everything(&pool).await;
    let emptied: Vec<&str> = after
        .iter()
        .filter(|(_, rows)| rows.is_empty())
        .map(|(&table, _)| table)
        .collect();
    assert_eq!(emptied, ["account_grants", "bots", "chat_messages"]);
    assert_eq!(after["mc_accounts"], before["mc_accounts"]);
    let broken =
        sqlx::query_scalar!(r#"SELECT count(*) AS "count!: i64" FROM pragma_foreign_key_check"#)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(broken, 0, "SQLite's own check doesn't notice");
}
