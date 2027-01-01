//! Deleting an account (Plan.md P9.6, ADR-0018): `DELETE
//! /api/v1/accounts/{id}`, through serve's own app. Manage deletes it in any
//! status and of any kind (offline ones too while `[accounts]
//! allow_offline` is off), with its grants; the Member's
//! quota slot is free again; the deletion is audited; and the service
//! re-checks everything in its transaction.

use std::sync::Arc;

use axum::http::Method;
use fleet_core::account::{AccountStatus, RefusalReason};
use fleet_core::audit::{AuditAction, AuditOutcome, AuditTarget, RecordedTarget};
use fleet_core::authz::{AuthzError, GrantLevel, Role};
use fleet_core::id::AccountId;
use fleet_server::app::accounts::{AccountService, AccountSettings, DeleteAccountError};
use fleet_server::config::{Rate, RateLimitConfig};
use fleet_server::ports::live_hints::LiveHints;
use fleet_server::ports::reconcile::{Change, Reconcile};
use fleet_server::ports::store::Store as _;
use fleet_testkit::system::{ManualClock, SeededRandom};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

use crate::support::hints::{Heard, Hinted};
use crate::support::http::{HttpSetup, Person, Seen, meta, text};
use crate::support::service::{T0, at, profile, xuid};

async fn delete(setup: &HttpSetup, by: &Person, id: AccountId) -> Seen {
    setup
        .api(Method::DELETE, &format!("/accounts/{id}"), by, None)
        .await
}

#[sqlx::test(migrations = false)]
async fn a_deletion_hints_the_reconciler_after_its_commit_and_a_refused_one_doesnt(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = HttpSetup::new(options).await;
    let member = setup.person(1, Role::Member).await;
    let stranger = setup.person(2, Role::Member).await;
    let id = setup.add_account(member.id, 3, None).await;
    let hinted = Arc::new(Hinted::default());
    let accounts = AccountService::new(
        Arc::new(ManualClock::new(at(T0))),
        Arc::new(SeededRandom::new(5)),
        Arc::new(setup.db.clone()),
        AccountSettings {
            allow_offline: false,
            max_per_member: core::num::NonZeroU32::MIN,
        },
    )
    .with_reconcile(Arc::clone(&hinted) as Arc<dyn Reconcile>);

    let refused = accounts.delete(&stranger.acting(), id).await;
    let after_the_refusal = hinted.take();
    accounts.delete(&member.acting(), id).await.unwrap();

    assert!(
        matches!(refused, Err(DeleteAccountError::Denied(_))),
        "{refused:?}"
    );
    assert_eq!(after_the_refusal, []);
    assert_eq!(hinted.take(), [Change::Store]);
}

#[sqlx::test(migrations = false)]
async fn a_deletion_tells_the_sockets_its_bot_after_its_commit_and_a_refused_one_nothing(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = HttpSetup::new(options).await;
    let member = setup.person(1, Role::Member).await;
    let stranger = setup.person(2, Role::Member).await;
    let id = setup.add_account(member.id, 3, None).await;
    let bot = setup.add_bot(id, 3).await;
    let botless = setup.add_account(member.id, 4, None).await;
    let heard = Arc::new(Heard::new(&setup.db));
    let accounts = AccountService::new(
        Arc::new(ManualClock::new(at(T0))),
        Arc::new(SeededRandom::new(5)),
        Arc::new(setup.db.clone()),
        AccountSettings {
            allow_offline: false,
            max_per_member: core::num::NonZeroU32::MIN,
        },
    )
    .with_live_hints(Arc::clone(&heard) as Arc<dyn LiveHints>);

    let refused = accounts.delete(&stranger.acting(), id).await;
    let after_the_refusal = heard.take();
    accounts.delete(&member.acting(), id).await.unwrap();
    let after_the_deletion = (heard.take(), heard.once(&[bot]));
    accounts.delete(&member.acting(), botless).await.unwrap();

    assert!(
        matches!(refused, Err(DeleteAccountError::Denied(_))),
        "{refused:?}"
    );
    assert_eq!(after_the_refusal, []);
    assert_eq!(after_the_deletion.0, after_the_deletion.1);
    assert_eq!(heard.take(), [], "an account without a bot");
}

#[sqlx::test(migrations = false)]
async fn the_owner_deletes_their_account_with_its_grants_and_it_is_audited(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = HttpSetup::new(options).await;
    let member = setup.person(1, Role::Member).await;
    let friend = setup.person(2, Role::Member).await;
    let id = setup
        .add_account(
            member.id,
            3,
            Some(AccountStatus::Refused(RefusalReason::NoProfile)),
        )
        .await;
    setup
        .add_grant(id, friend.id, GrantLevel::Control, member.id)
        .await;
    let bot = setup.add_bot(id, 3).await;

    let deleted = delete(&setup, &member, id).await;

    assert_eq!(deleted.status, 204, "{}", deleted.text);
    assert_eq!(deleted.text, "");
    assert_eq!(setup.stored(id).await, None);
    assert_eq!(setup.grant_of(id, friend.id).await, None);
    let entries = setup.entries(&AuditAction::ACCOUNT_DELETE).await;
    assert_eq!(entries.len(), 1);
    let entry = &entries[0];
    assert_eq!(entry.outcome, AuditOutcome::Success);
    assert_eq!(entry.actor, Some(member.id));
    assert_eq!(
        entry.target,
        Some(RecordedTarget::Known(AuditTarget::Account(id)))
    );
    assert_eq!(meta(entry, "owner"), Some(text(&member.id.to_string())));
    assert_eq!(meta(entry, "kind"), Some(text("microsoft")));
    assert_eq!(meta(entry, "name"), Some(text("AfkBot3")));
    assert_eq!(meta(entry, "status"), Some(text("refused")));
    assert_eq!(meta(entry, "uuid"), Some(text(&profile(3))));
    assert_eq!(meta(entry, "bot"), Some(text(&bot.to_string())));
    assert_eq!(entry.metadata.entries().len(), 6);
    assert_eq!(setup.db.bots().find(bot).await.unwrap(), None);
}

/// The entry says which game the account played and who it was there, since
/// nothing else is left of it (ADR-0074).
#[sqlx::test(migrations = false)]
async fn a_bedrock_accounts_deletion_is_recorded_with_its_edition_and_xbox_id(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = HttpSetup::new(options).await;
    let member = setup.person(1, Role::Member).await;
    let id = setup
        .add_bedrock_account(member.id, 3, "Afk Bot#1234", AccountStatus::Active)
        .await;

    let deleted = delete(&setup, &member, id).await;

    assert_eq!(deleted.status, 204, "{}", deleted.text);
    assert_eq!(setup.stored(id).await, None);
    let entries = setup.entries(&AuditAction::ACCOUNT_DELETE).await;
    assert_eq!(entries.len(), 1);
    let entry = &entries[0];
    assert_eq!(meta(entry, "owner"), Some(text(&member.id.to_string())));
    assert_eq!(meta(entry, "kind"), Some(text("microsoft")));
    assert_eq!(meta(entry, "name"), Some(text("Afk Bot#1234")));
    assert_eq!(meta(entry, "status"), Some(text("active")));
    assert_eq!(meta(entry, "edition"), Some(text("bedrock")));
    assert_eq!(meta(entry, "xuid"), Some(text(&xuid(3).to_string())));
    assert_eq!(entry.metadata.entries().len(), 6);
}

#[sqlx::test(migrations = false)]
async fn deleting_an_account_whose_bot_an_agent_runs_records_that_agent(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = HttpSetup::new(options).await;
    let member = setup.person(1, Role::Member).await;
    let id = setup.add_account(member.id, 3, None).await;
    let bot = setup.add_bot(id, 3).await;
    let agent = setup.assign_to_agent(bot, 4).await;

    let deleted = delete(&setup, &member, id).await;

    assert_eq!(deleted.status, 204, "{}", deleted.text);
    let entries = setup.entries(&AuditAction::ACCOUNT_DELETE).await;
    assert_eq!(entries.len(), 1);
    assert_eq!(meta(&entries[0], "bot"), Some(text(&bot.to_string())));
    assert_eq!(meta(&entries[0], "agent"), Some(text(&agent.to_string())));
}

#[sqlx::test(migrations = false)]
async fn an_offline_account_is_deleted_while_offline_accounts_are_off_freeing_the_slot(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    // `AccountsConfig::default()` has `allow_offline` off.
    let setup = HttpSetup::new(options).await;
    let member = setup.person(1, Role::Member).await;
    let id = setup.add_account(member.id, 2, None).await;

    let deleted = delete(&setup, &member, id).await;

    assert_eq!(deleted.status, 204, "{}", deleted.text);
    assert_eq!(setup.stored(id).await, None);
    assert_eq!(
        setup.db.accounts().count_owned_by(member.id).await.unwrap(),
        0
    );
    let entries = setup.entries(&AuditAction::ACCOUNT_DELETE).await;
    assert_eq!(meta(&entries[0], "kind"), Some(text("offline")));
    assert_eq!(meta(&entries[0], "uuid"), None);
}

#[sqlx::test(migrations = false)]
async fn manage_deletes_any_status_and_below_manage_or_unseen_it_is_refused(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = HttpSetup::new(options).await;
    let admin = setup.person(1, Role::Admin).await;
    let other_admin = setup.person(2, Role::Admin).await;
    let member = setup.person(3, Role::Member).await;
    let manager = setup.person(4, Role::Member).await;
    let controller = setup.person(5, Role::Member).await;
    let stranger = setup.person(6, Role::Member).await;
    let pending = setup
        .add_account(member.id, 7, Some(AccountStatus::Pending))
        .await;
    let active = setup
        .add_account(member.id, 8, Some(AccountStatus::Active))
        .await;
    let admins = setup.add_account(other_admin.id, 9, None).await;
    setup
        .add_grant(active, manager.id, GrantLevel::Manage, member.id)
        .await;
    setup
        .add_grant(pending, controller.id, GrantLevel::Control, member.id)
        .await;

    let refused = [
        ("a control grantee", &controller, pending, 403),
        ("a stranger", &stranger, active, 404),
        ("an admin on another admin's", &admin, admins, 404),
    ];
    for (case, by, id, status) in refused {
        let seen = delete(&setup, by, id).await;
        assert_eq!(seen.status, status, "{case}: {}", seen.text);
        assert!(setup.stored(id).await.is_some(), "{case}");
    }
    let by_admin = delete(&setup, &admin, pending).await;
    let by_manager = delete(&setup, &manager, active).await;

    assert_eq!(by_admin.status, 204, "{}", by_admin.text);
    assert_eq!(by_manager.status, 204, "{}", by_manager.text);
    assert_eq!(setup.stored(pending).await, None);
    assert_eq!(setup.stored(active).await, None);
    assert_eq!(setup.entries(&AuditAction::ACCOUNT_DELETE).await.len(), 2);
}

#[sqlx::test(migrations = false)]
async fn deleting_needs_no_step_up(_pool: SqlitePoolOptions, options: SqliteConnectOptions) {
    let setup = HttpSetup::new(options).await;
    let member = setup.person(1, Role::Member).await;
    let id = setup.add_account(member.id, 2, None).await;

    let deleted = delete(&setup, &member, id).await;

    assert_eq!(deleted.status, 204, "{}", deleted.text);
    assert!(setup.stored(id).await.is_none());
    assert_eq!(setup.entries(&AuditAction::ACCOUNT_DELETE).await.len(), 1);
}

#[sqlx::test(migrations = false)]
async fn an_unknown_account_is_404_and_a_deletion_spends_the_users_limit(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let one = Rate::per_second(core::num::NonZeroU32::MIN, core::num::NonZeroU32::MIN);
    let limits = RateLimitConfig {
        per_user: one,
        ..RateLimitConfig::default()
    };
    let setup = HttpSetup::with(
        options,
        &limits,
        fleet_server::config::AccountsConfig::default(),
    )
    .await;
    let owner = setup.person(1, Role::Owner).await;
    let unknown = AccountId::new_v7(at(T0), [99; 10]).unwrap();

    let first = delete(&setup, &owner, unknown).await;
    let second = delete(&setup, &owner, unknown).await;

    assert_eq!(first.status, 404, "{}", first.text);
    assert_eq!(second.status, 429, "{}", second.text);
    assert!(second.retry_after.is_some());
}

#[sqlx::test(migrations = false)]
async fn the_deletion_re_checks_the_actors_grant_and_session_in_its_transaction(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = HttpSetup::new(options).await;
    let member = setup.person(1, Role::Member).await;
    let manager = setup.person(2, Role::Member).await;
    let gone_session = setup.person(3, Role::Admin).await;
    let id = setup.add_account(member.id, 4, None).await;
    // The handler saw the grant; it's revoked before the service runs.
    let accounts = AccountService::new(
        Arc::new(ManualClock::new(at(T0))),
        Arc::new(SeededRandom::new(5)),
        Arc::new(setup.db.clone()),
        AccountSettings {
            allow_offline: false,
            max_per_member: core::num::NonZeroU32::MIN,
        },
    );
    setup.set_disabled(gone_session.id, true).await;

    let without_grant = accounts.delete(&manager.acting(), id).await;
    let without_session = accounts.delete(&gone_session.acting(), id).await;
    let unknown = accounts
        .delete(
            &member.acting(),
            AccountId::new_v7(at(T0), [99; 10]).unwrap(),
        )
        .await;

    assert!(
        matches!(
            without_grant,
            Err(DeleteAccountError::Denied(AuthzError::NotFound))
        ),
        "{without_grant:?}"
    );
    assert!(
        matches!(without_session, Err(DeleteAccountError::SessionGone)),
        "{without_session:?}"
    );
    assert!(
        matches!(unknown, Err(DeleteAccountError::NotFound)),
        "{unknown:?}"
    );
    assert!(setup.stored(id).await.is_some());
}
