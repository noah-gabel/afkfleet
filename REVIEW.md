# REVIEW.md

What a review of a change to afkfleet looks for, and what it leaves alone. One round a pull
request: medium normally; high for logins, tokens and keys, rights, addresses we connect to,
money, what stops or starts a bot, and migrations.

## Look for, most important first
1. **Security** (`CLAUDE.md`, "Security rules"):
   - a route registered the wrong way, a handler without `authorize()`, a 403 where a
     resource the actor can't view must answer 404;
   - a secret, token, key, account name or address in a log line, an error, a panic, a URL or
     `Debug` output;
   - SQL built from a string; input trusted without validation at the boundary;
   - text from a Minecraft server shown as markup, used as a path or a command, or unbounded;
   - an address dialled that nothing judged (`private_targets`, the gate), a redirect followed;
   - a Microsoft token that could reach an agent; a certificate check turned off;
   - a lint, the CSP, a Tauri capability, a rate limit, `deny.toml` or a coverage gate made
     weaker without saying so under **Weakened**;
   - a secret, a real name, address, account or home path in git.
2. **What stops or starts a bot:** a state change outside `fleet_core::bot::transition()`, a
   reconnect against a duplicate login, a kick or a hang counted wrongly, a message sent to an
   agent that can't read it.
3. **Money and items:** a payout taken from a rounded or unconfirmed value, a click reported
   as done that the server never confirmed, items that can be lost in a menu.
4. **Data:** a migration that can lose rows (a rebuilt table that others point at), a write
   outside `Store::write()`, a missing audit entry for a state change.
5. **Faults under load and from hostile input:** anything a peer's bytes can make unbounded
   (a loop, a buffer, a channel, a wait), a network await without a timeout, blocking work on
   the runtime, a `select!` branch that isn't cancel-safe, a lock held across an await.
6. **Old and new together:** an older agent or app beside a newer server and the other way
   round; a protobuf field number reused; a DTO field an older peer refuses.
7. **Tests:** new behavior without a test; a bug fix without a test that failed before; a
   test deleted, ignored or made weaker; a snapshot that holds more than it should; a wait on
   real time that a slow machine can overrun.

## Leave alone
- What the formatter, clippy, biome, `tsc` and the docs build already hold.
- Names and wording by taste. Speak up only where a text a person reads is wrong or unclear.
- Generated files (`packages/ui/src/generated/`, `.sqlx/`, fleet-proto's generated module),
  and lock files beyond "which dependency is new".
- The code quality of `spikes/` and `prototypes/`: they're throwaway. Secrets and personal
  data matter there as everywhere.
- Refactors the change didn't ask for, and faults that were there before it, unless it makes
  them worse or they're in point 1.
- Task numbers and links in older documents.

## How to report
Most serious first. For each finding: the file and line, what goes wrong, and an input or a
sequence that shows it. Call a finding important only when the change adds or worsens a
fault in points 1 to 6. Say what you checked and found sound in a line or two.
