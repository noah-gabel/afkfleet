-- Never a migration of this server: the one that wasn't written, for the test
-- `a_rebuild_would_have_emptied_every_table_that_points_at_an_account` alone.
--
-- `mc_accounts` rebuilt the way SQLite's manual describes it for a change that `ALTER TABLE`
-- can't make: a new table, the rows copied over, the old one dropped, the new one renamed. The
-- checks of the columns are left out; nothing here depends on them.
CREATE TABLE new_mc_accounts (
    id TEXT NOT NULL PRIMARY KEY,
    owner_user_id TEXT NOT NULL REFERENCES users (id),
    kind TEXT NOT NULL,
    mc_uuid TEXT,
    mc_name TEXT NOT NULL,
    refresh_envelope BLOB,
    status TEXT NOT NULL,
    created_at TEXT NOT NULL,
    status_reason TEXT,
    edition TEXT NOT NULL DEFAULT 'java'
) STRICT;
INSERT INTO new_mc_accounts
    (id, owner_user_id, kind, mc_uuid, mc_name, refresh_envelope, status, created_at,
     status_reason)
SELECT id, owner_user_id, kind, mc_uuid, mc_name, refresh_envelope, status, created_at,
       status_reason
FROM mc_accounts;
DROP TABLE mc_accounts;
ALTER TABLE new_mc_accounts RENAME TO mc_accounts;
CREATE UNIQUE INDEX mc_accounts_mc_uuid ON mc_accounts (mc_uuid);
CREATE UNIQUE INDEX mc_accounts_offline_name ON mc_accounts (lower(mc_name))
WHERE kind = 'offline';
CREATE INDEX mc_accounts_owner_user_id ON mc_accounts (owner_user_id);
ALTER TABLE releasing_bots ADD COLUMN edition TEXT NOT NULL DEFAULT 'java';
