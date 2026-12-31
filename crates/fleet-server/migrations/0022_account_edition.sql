-- Which of Minecraft's two games an account plays (Plan.md P18.56; ADR-0067, ADR-0074). Never
-- edit this file once it's on main: sqlx records its checksum, and `just migrations-check`
-- refuses a change. Add a new migration instead (ADR-0015).
--
-- Every account a release before this one stored is a Java one, and stays exactly that.
--
-- A Bedrock account is a Microsoft account too, so `kind` stays what it is and every older rule
-- holds for it. Its Xbox ID is in `mc_uuid`, as the UUID `00000000-0000-0000-xxxx-xxxxxxxxxxxx`
-- whose low half is the number: `infra/sqlite/player.rs` turns one into the other, both ways. A
-- Java player's UUID has its version in the high half, so the two never meet in the unique index,
-- and one person may link both. Its gamertag is in `mc_name`, whose characters the server checks,
-- and its sealed sign-in is in `refresh_envelope`.
--
-- **A column, never a new table:** `bots`, `account_grants` and `chat_messages` hang on
-- `mc_accounts` by `ON DELETE CASCADE`. sqlx runs this file inside a transaction, where
-- `PRAGMA foreign_keys = OFF` does nothing, so dropping the old table would empty all three, and
-- `PRAGMA foreign_key_check` would find nothing wrong (`tests/account_edition` shows it).
ALTER TABLE mc_accounts ADD COLUMN edition TEXT NOT NULL DEFAULT 'java' CHECK (
    edition = 'java'
    OR (
        edition = 'bedrock'
        AND kind = 'microsoft'
        AND substr(mc_uuid, 1, 19) = '00000000-0000-0000-'
        AND length(mc_name) BETWEEN 1 AND 32
    )
);

-- The same rule on the record of a bot an agent may still run: which Minecraft account it is has
-- to be known after the account's own row is gone.
ALTER TABLE releasing_bots ADD COLUMN edition TEXT NOT NULL DEFAULT 'java' CHECK (
    edition = 'java'
    OR (
        edition = 'bedrock'
        AND kind = 'microsoft'
        AND substr(mc_uuid, 1, 19) = '00000000-0000-0000-'
        AND length(mc_name) BETWEEN 1 AND 32
    )
);
