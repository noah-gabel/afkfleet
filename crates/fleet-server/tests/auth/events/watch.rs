//! `PUT /api/v1/events/watch` (Plan.md P18.7; ADR-0063, F6): who may watch
//! what, what a watch answers, what's refused and changes nothing, and the
//! limits it spends.

use core::num::NonZeroU32;
use core::time::Duration;

use fleet_core::authz::{GrantLevel, Role};
use fleet_core::id::BotId;
use fleet_core::live::{
    LiveFacts, LiveItem, LivePart, LiveParts, LiveSlot, LiveUpdate, Place, SlotValue,
};
use fleet_core::mode::HotbarSlot;
use fleet_core::script::Position;
use fleet_core::script::menu::{Item, ItemData};
use fleet_server::app::live_facts::LEASES_PER_USER;
use fleet_server::config::{Rate, RateLimitConfig};
use serde_json::{Value, json};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

use super::super::support::{Meanwhile, Options, Person, T0, at, redacted, setup, setup_with};
use super::bots::watched;
use super::facts::{WATCH, asked, body, vitals, vitals_at};
use super::{PATIENCE, commit_anything};

const VITALS: &[&str] = &["vitals"];
const PLACE: &[&str] = &["place"];

/// A bot in a watch, with its parts.
type Named = (BotId, &'static [&'static str]);

fn parts(parts: impl IntoIterator<Item = LivePart>) -> LiveParts {
    LiveParts::of(parts)
}

/// A bot nobody made.
fn unknown() -> BotId {
    BotId::new_v7(at(T0), [0xAB; 10]).unwrap()
}

/// A place in the Nether, a sword in the hand and 32 of what a server named,
/// beside an open container: the armor and the offhand aren't known.
fn close_facts() -> LiveUpdate {
    let sword = Item::new(
        "minecraft:diamond_sword".parse().unwrap(),
        NonZeroU32::MIN,
        ItemData::new(Vec::new()),
    )
    .with_enchantments([("minecraft:sharpness", 5)]);
    let named = Item::new(
        "minecraft:paper".parse().unwrap(),
        NonZeroU32::new(32).unwrap(),
        ItemData::new(Vec::new()),
    )
    .named("Shop <b>token</b>");
    let place = Place::try_new(
        Position::try_new(-120.5, 64.0, 33.25).unwrap(),
        90.0,
        -10.0,
        "minecraft:the_nether".parse().unwrap(),
    )
    .unwrap();
    let slots = LiveSlot::all()
        .filter(|slot| (9..=44).contains(&slot.get()))
        .map(|slot| {
            let value = match slot.get() {
                36 => SlotValue::Item(LiveItem::new(sword.clone(), Some(1561))),
                37 => SlotValue::Item(LiveItem::new(named.clone(), None)),
                _ => SlotValue::Empty,
            };
            (slot, value)
        });
    LiveFacts::new()
        .with_place(place)
        .with_known_slots(HotbarSlot::try_from(0).unwrap(), slots)
        .whole(LiveParts::of([LivePart::Place, LivePart::Inventory]))
}

#[sqlx::test(migrations = false)]
async fn a_watch_needs_a_session(_pool: SqlitePoolOptions, options: SqliteConnectOptions) {
    let setup = setup(options).await;

    let seen = setup
        .request(axum::http::Method::PUT, WATCH, None, Some(body(&[])))
        .await;

    assert_eq!(seen.status, 401, "{}", seen.text);
}

#[sqlx::test(migrations = false)]
async fn a_watch_lasts_30_s_and_answers_every_bot_in_the_requests_order(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let owner = setup.person(2, "owner", Role::Member).await;
    let (_, first) = setup.bot_of(owner.id, 10).await;
    let (_, second) = setup.bot_of(owner.id, 11).await;
    let mut stream = setup.holding_facts(1, 1, &[first, second]);

    let answer = setup
        .watch(&owner, &[(second, &["vitals", "place"]), (first, VITALS)])
        .await;

    assert_eq!(answer["expires_in"], 30);
    assert_eq!(
        answer["bots"],
        json!([
            {
                "bot_id": second.to_string(),
                "status": "watching",
                "facts": { "forgotten": ["vitals", "place"] },
            },
            {
                "bot_id": first.to_string(),
                "status": "watching",
                "facts": { "forgotten": ["vitals"] },
            },
        ])
    );
    let mut asked = asked(&mut stream);
    asked.sort_unstable_by_key(|(bot, _)| *bot);
    assert_eq!(
        asked,
        [
            (first, parts([LivePart::Vitals])),
            (second, parts([LivePart::Vitals, LivePart::Place])),
        ]
    );
}

/// Whoever watches second gets the whole state from the server, of the
/// parts they name alone, and the agent isn't asked again.
#[sqlx::test(migrations = false)]
async fn a_second_viewer_is_answered_with_what_is_known_without_the_agent(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let owner = setup.person(2, "owner", Role::Member).await;
    let viewer = setup.person(3, "viewer", Role::Member).await;
    let (account, bot) = setup.bot_of(owner.id, 10).await;
    setup
        .share(account, viewer.id, GrantLevel::Manage, owner.id)
        .await;
    let mut stream = setup.holding_facts(1, 1, &[bot]);
    let every = ["vitals", "place", "inventory"].as_slice();
    setup.watch(&owner, &[(bot, every)]).await;
    setup.tell(&stream, bot, vitals(17.5));
    setup.tell(&stream, bot, close_facts());
    assert_eq!(asked(&mut stream).len(), 1);

    let whole = setup.watch(&viewer, &[(bot, every)]).await;
    let vitals_alone = setup.watch(&viewer, &[(bot, VITALS)]).await;

    insta::with_settings!({ sort_maps => true }, {
        insta::assert_json_snapshot!("watch_answer", redacted(&whole, &[(bot.to_string(), "bot")]));
    });
    assert_eq!(
        vitals_alone["bots"][0]["facts"],
        json!({ "vitals": { "health": 17.5, "food": 20 } })
    );
    assert_eq!(asked(&mut stream), [], "the agent was asked again");
}

#[sqlx::test(migrations = false)]
async fn an_empty_watch_ends_it_and_the_agent_is_asked_for_nothing(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let owner = setup.person(2, "owner", Role::Member).await;
    let (_, bot) = setup.bot_of(owner.id, 10).await;
    let mut stream = setup.holding_facts(1, 1, &[bot]);
    setup.watch(&owner, &[(bot, VITALS)]).await;

    let answer = setup.watch(&owner, &[]).await;

    assert_eq!(answer, json!({ "expires_in": 0, "bots": [] }));
    assert_eq!(
        asked(&mut stream),
        [(bot, parts([LivePart::Vitals])), (bot, LiveParts::NONE)]
    );
}

/// An agent of the last release has no level for facts in its hello: it's
/// never sent a watch, which would end its stream.
#[sqlx::test(migrations = false)]
async fn a_bot_on_an_agent_of_the_last_release_answers_agent_too_old(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let owner = setup.person(2, "owner", Role::Member).await;
    let (_, old) = setup.bot_of(owner.id, 10).await;
    let (_, nowhere) = setup.bot_of(owner.id, 11).await;
    let mut stream = setup.holding_facts(1, 0, &[old]);

    let answer = setup
        .watch(&owner, &[(old, VITALS), (nowhere, VITALS)])
        .await;

    assert_eq!(answer["bots"][0]["status"], "agent_too_old");
    assert_eq!(
        answer["bots"][0]["facts"],
        json!({ "forgotten": ["vitals"] })
    );
    assert_eq!(answer["bots"][1]["status"], "watching");
    assert_eq!(asked(&mut stream), []);
}

/// One bot the caller may not see makes the whole request 404, whether it
/// exists or not and wherever it stands; the watch before it runs on.
#[sqlx::test(migrations = false)]
async fn a_bot_the_caller_may_not_see_is_404_for_the_whole_watch_and_changes_nothing(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let owner = setup.person(2, "owner", Role::Member).await;
    let stranger = setup.person(3, "stranger", Role::Member).await;
    let (_, mine) = setup.bot_of(owner.id, 10).await;
    let (_, theirs) = setup.bot_of(stranger.id, 11).await;
    let mut stream = setup.holding_facts(1, 1, &[mine, theirs]);
    setup.watch(&owner, &[(mine, VITALS)]).await;
    setup.tell(&stream, mine, vitals(9.0));
    asked(&mut stream);

    let place = ["place"].as_slice();
    let refused = [
        setup
            .watch_as(&owner, body(&[(mine, place), (theirs, VITALS)]))
            .await,
        setup
            .watch_as(&owner, body(&[(theirs, VITALS), (mine, place)]))
            .await,
        setup
            .watch_as(&owner, body(&[(mine, place), (unknown(), VITALS)]))
            .await,
    ];

    for seen in &refused {
        assert_eq!(seen.status, 404, "{}", seen.text);
        assert_eq!(seen.code(), "not_found");
        for id in [mine, theirs, unknown()] {
            assert!(!seen.text.contains(&id.to_string()), "{}", seen.text);
        }
    }
    let same: Vec<_> = refused
        .iter()
        .map(|seen| seen.body["error"]["message"].clone())
        .collect();
    assert_eq!(same[0], same[1]);
    assert_eq!(same[0], same[2]);
    assert_eq!(asked(&mut stream), [], "the watch before it runs on");
    let still = setup.watch(&owner, &[(mine, VITALS)]).await;
    assert_eq!(still["bots"][0]["facts"]["vitals"]["health"], 9.0);
}

/// Where a bot is needs Manage, the user's decision: whoever only sees it or
/// controls it is refused with 403 for its place, and watches the rest.
#[sqlx::test(migrations = false)]
async fn a_place_needs_manage_and_the_rest_only_view(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let mut stream = setup.holding_facts(1, 1, &[watched.bot]);

    for (name, person) in watched.viewers() {
        let manages = !matches!(name, "controller" | "viewer");

        let seen = setup
            .watch_as(person, body(&[(watched.bot, &["vitals", "place"])]))
            .await;
        let asked_for = asked(&mut stream);

        if manages {
            assert_eq!(seen.status, 200, "{name}: {}", seen.text);
            let wide = parts([LivePart::Vitals, LivePart::Place]);
            assert_eq!(asked_for, [(watched.bot, wide)], "{name}");
        } else {
            assert_eq!(seen.status, 403, "{name}: {}", seen.text);
            assert_eq!(seen.code(), "forbidden", "{name}");
            assert_eq!(asked_for, [], "{name}: a refused watch was set");
            setup
                .watch(person, &[(watched.bot, &["vitals", "inventory"])])
                .await;
            asked(&mut stream);
        }
        setup.watch(person, &[]).await;
        asked(&mut stream);
    }
}

/// A bot the caller may not see is 404 whatever else the watch names, so a
/// 403 never comes for one, nor in place of one's 404. The 403 is for the
/// whole request too, and the watch before it runs on.
#[sqlx::test(migrations = false)]
async fn a_hidden_bot_is_404_before_a_place_is_403_and_neither_changes_anything(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let (bot, hidden) = (watched.bot, watched.own);
    let mut stream = setup.holding_facts(1, 1, &[bot, hidden]);
    setup.watch(&watched.viewer, &[(bot, VITALS)]).await;
    setup.tell(&stream, bot, vitals(9.0));
    asked(&mut stream);

    let watches: [(&[Named], u16); 5] = [
        (&[(bot, PLACE), (hidden, VITALS)], 404),
        (&[(hidden, VITALS), (bot, PLACE)], 404),
        (&[(bot, VITALS), (hidden, PLACE)], 404),
        (&[(hidden, PLACE)], 404),
        (&[(bot, PLACE)], 403),
    ];
    for (watch, status) in watches {
        let seen = setup.watch_as(&watched.viewer, body(watch)).await;

        assert_eq!(seen.status, status, "{watch:?}: {}", seen.text);
        assert!(!seen.text.contains(&bot.to_string()), "{}", seen.text);
        assert!(!seen.text.contains(&hidden.to_string()), "{}", seen.text);
        assert_eq!(asked(&mut stream), [], "{watch:?}");
    }
    let still = setup.watch(&watched.viewer, &[(bot, VITALS)]).await;
    assert_eq!(still["bots"][0]["facts"]["vitals"]["health"], 9.0);
    assert_eq!(asked(&mut stream), [], "the watch before it runs on");
}

/// Every bot's parts are judged, wherever it stands in the watch: a viewer's
/// own bot named beside one they only see is no way to its place, which the
/// server knows here from its owner's watch.
#[sqlx::test(migrations = false)]
async fn a_place_is_403_wherever_its_bot_stands_in_the_watch(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let (_, mine) = setup.bot_of(watched.viewer.id, 30).await;
    let (_, another) = setup.bot_of(watched.viewer.id, 31).await;
    let bot = watched.bot;
    let mut stream = setup.holding_facts(1, 1, &[bot, mine, another]);
    let wide = ["vitals", "place"].as_slice();
    setup.watch(&watched.member, &[(bot, wide)]).await;
    setup.tell(&stream, bot, vitals_at(9.0, 48_151.5));
    let known = setup.watch(&watched.member, &[(bot, wide)]).await;
    asked(&mut stream);

    let watches: [&[Named]; 4] = [
        &[(mine, VITALS), (bot, PLACE)],
        &[(bot, PLACE), (mine, VITALS)],
        &[(mine, VITALS), (another, VITALS), (bot, PLACE)],
        &[(mine, VITALS), (bot, PLACE), (another, VITALS)],
    ];
    for watch in watches {
        let seen = setup.watch_as(&watched.viewer, body(watch)).await;

        assert_eq!(seen.status, 403, "{watch:?}: {}", seen.text);
        assert_eq!(seen.code(), "forbidden");
        assert!(!seen.text.contains("48151.5"), "{}", seen.text);
        for id in [bot, mine, another] {
            assert!(!seen.text.contains(&id.to_string()), "{}", seen.text);
        }
        assert_eq!(asked(&mut stream), [], "{watch:?}: a refused watch was set");
    }
    assert_eq!(known["bots"][0]["facts"]["place"]["x"], 48_151.5);
}

/// What the owner's watch made the server know is nothing the answer to
/// another viewer's watch lets slip.
#[sqlx::test(migrations = false)]
async fn an_answer_never_holds_a_place_that_another_viewers_watch_made_known(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let stream = setup.holding_facts(1, 1, &[watched.bot]);
    let every = ["vitals", "place", "inventory"].as_slice();
    setup.watch(&watched.member, &[(watched.bot, every)]).await;
    setup.tell(&stream, watched.bot, vitals(9.0));
    setup.tell(&stream, watched.bot, close_facts());

    for person in [&watched.viewer, &watched.controller] {
        let answer = setup
            .watch(person, &[(watched.bot, &["vitals", "inventory"])])
            .await;
        let refused = setup.watch_as(person, body(&[(watched.bot, every)])).await;

        let facts = answer["bots"][0]["facts"].as_object().unwrap();
        assert_eq!(facts["vitals"]["health"], 9.0);
        assert_eq!(facts["held"], 0);
        assert!(!facts.contains_key("place"));
        assert!(!facts.contains_key("forgotten"));
        assert_eq!(refused.status, 403, "{}", refused.text);
        assert!(!refused.text.contains("nether"), "{}", refused.text);
    }
}

/// A renewal is judged on the rights as they are then, never on those the
/// watch began with: after a revoke it's 404, and the agent isn't told the
/// other viewer's watch changed.
#[sqlx::test(migrations = false)]
async fn a_renewal_after_a_revoke_is_404(_pool: SqlitePoolOptions, options: SqliteConnectOptions) {
    let setup = setup(options).await;
    let owner = setup.person(2, "owner", Role::Member).await;
    let viewer = setup.person(3, "viewer", Role::Member).await;
    let (account, bot) = setup.bot_of(owner.id, 10).await;
    setup
        .share(account, viewer.id, GrantLevel::View, owner.id)
        .await;
    let mut stream = setup.holding_facts(1, 1, &[bot]);
    setup.watch(&owner, &[(bot, VITALS)]).await;
    setup.watch(&viewer, &[(bot, VITALS)]).await;
    asked(&mut stream);
    setup.revoke(account, viewer.id).await;

    let refused = setup.watch_as(&viewer, body(&[(bot, VITALS)])).await;

    assert_eq!(refused.status, 404, "{}", refused.text);
    setup.watch(&owner, &[(bot, VITALS)]).await;
    assert_eq!(asked(&mut stream), []);
}

/// An Admin's session sends a watch of a Member's bot, and `change` lands
/// while its body is on its way, which may take the request's whole timeout:
/// the watch is judged as they are then, so it's refused like any request of
/// a session that no longer counts, and nothing the server knows is told.
async fn a_watch_of_an_admin_changed_meanwhile(
    options: SqliteConnectOptions,
    change: impl FnOnce(&Person) -> Meanwhile,
) {
    let setup = setup(options).await;
    let owner = setup.person(2, "owner", Role::Member).await;
    let admin = setup.person(3, "admin", Role::Admin).await;
    let (_, bot) = setup.bot_of(owner.id, 10).await;
    let mut stream = setup.holding_facts(1, 1, &[bot]);
    let wide = ["vitals", "place"].as_slice();
    setup.watch(&owner, &[(bot, wide)]).await;
    setup.tell(&stream, bot, vitals_at(9.0, 1.0));
    asked(&mut stream);
    let (hooked, change) = (setup.hooked.clone(), change(&admin));

    let refused = setup
        .watch_late(&admin, body(&[(bot, wide)]), async move {
            hooked.apply(change).await;
        })
        .await;

    assert_eq!(refused.status, 401, "{}", refused.text);
    assert_eq!(refused.code(), "unauthorized");
    assert_eq!(asked(&mut stream), [], "the refused watch was set");
}

#[sqlx::test(migrations = false)]
async fn a_role_lowered_while_the_body_is_on_its_way_refuses_the_watch(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    a_watch_of_an_admin_changed_meanwhile(options, |admin| {
        Meanwhile::SetRole(admin.id, Role::Member)
    })
    .await;
}

#[sqlx::test(migrations = false)]
async fn a_user_disabled_while_the_body_is_on_its_way_is_refused_the_watch(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    a_watch_of_an_admin_changed_meanwhile(options, |admin| Meanwhile::DisableUser(admin.id)).await;
}

/// A logout, the session's end from another one, or a reused refresh token:
/// each revokes the session, and the rights know nothing of it.
#[sqlx::test(migrations = false)]
async fn a_session_revoked_while_the_body_is_on_its_way_is_refused_the_watch(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    a_watch_of_an_admin_changed_meanwhile(options, |admin| Meanwhile::RevokeSession(admin.session))
        .await;
}

#[sqlx::test(migrations = false)]
async fn every_session_revoked_while_the_body_is_on_its_way_refuses_the_watch(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    a_watch_of_an_admin_changed_meanwhile(options, |admin| Meanwhile::RevokeSessions(admin.id))
        .await;
}

/// A token that runs out on the way is one the next request can't use either.
#[sqlx::test(migrations = false)]
async fn a_token_that_runs_out_while_the_body_is_on_its_way_refuses_the_watch(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let owner = setup.person(2, "owner", Role::Member).await;
    let (_, bot) = setup.bot_of(owner.id, 10).await;
    let mut stream = setup.holding_facts(1, 1, &[bot]);
    let clock = setup.clock.clone();

    let refused = setup
        .watch_late(&owner, body(&[(bot, VITALS)]), async move {
            clock.advance(Duration::from_hours(1));
        })
        .await;
    let next = setup.get("/api/v1/me", Some(&owner.token)).await;

    assert_eq!(refused.status, 401, "{}", refused.text);
    assert_eq!(next.status, 401, "{}", next.text);
    assert_eq!(asked(&mut stream), [], "the refused watch was set");
}

/// Whoever holds the token of an ended session learns nothing more, not even
/// that a bot is none they may see.
#[sqlx::test(migrations = false)]
async fn an_ended_session_is_401_before_any_bot_is_judged(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let owner = setup.person(2, "owner", Role::Member).await;
    let (hooked, session) = (setup.hooked.clone(), owner.session);

    let refused = setup
        .watch_late(&owner, body(&[(unknown(), VITALS)]), async move {
            hooked.apply(Meanwhile::RevokeSession(session)).await;
        })
        .await;

    assert_eq!(refused.status, 401, "{}", refused.text);
    assert_eq!(refused.code(), "unauthorized");
}

/// The rights the bots are judged on can be newer than the session's check:
/// an Admin made a Member in between is no Admin to them.
#[sqlx::test(migrations = false)]
async fn a_role_lowered_behind_the_sessions_check_refuses_the_watch(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let owner = setup.person(2, "owner", Role::Member).await;
    let admin = setup.person(3, "admin", Role::Admin).await;
    let (_, bot) = setup.bot_of(owner.id, 10).await;
    let mut stream = setup.holding_facts(1, 1, &[bot]);
    let wide = ["vitals", "place"].as_slice();
    setup.watch(&owner, &[(bot, wide)]).await;
    setup.tell(&stream, bot, vitals_at(9.0, 1.0));
    asked(&mut stream);
    // So the watch reads the rights again.
    commit_anything(&setup).await;
    let mut held = setup.hooked.hold_before_next_rights_read();

    let lowered = async {
        held.read(PATIENCE).await;
        let change = Meanwhile::SetRole(admin.id, Role::Member);
        setup.hooked.apply(change).await;
        held.release();
    };
    let (refused, ()) = tokio::join!(setup.watch_as(&admin, body(&[(bot, wide)])), lowered);

    assert_eq!(refused.status, 401, "{}", refused.text);
    assert_eq!(asked(&mut stream), [], "the refused watch was set");
}

/// A body the DTO's rules refuse, and one that isn't its shape.
fn refused_bodies(bot: BotId, other: BotId) -> Vec<(&'static str, Value, u16)> {
    let one = |parts: Value| json!({ "bots": [{ "bot_id": bot.to_string(), "parts": parts }] });
    let many: Vec<_> = (0..=u8::MAX)
        .map(|n| BotId::new_v7(at(T0), [n; 10]).unwrap())
        .chain([bot])
        .map(|bot| json!({ "bot_id": bot.to_string(), "parts": ["vitals"] }))
        .collect();
    vec![
        ("257 bots", json!({ "bots": many }), 422),
        ("one twice", body(&[(bot, VITALS), (bot, VITALS)]), 422),
        ("no part", one(json!([])), 422),
        ("a part twice", one(json!(["vitals", "vitals"])), 422),
        (
            "two close",
            body(&[(bot, &["place"]), (other, &["inventory"])]),
            422,
        ),
        ("a part nobody knows", one(json!(["hunger"])), 400),
        ("no bots", json!({}), 400),
        ("one field too many", json!({ "bots": [], "for": 5 }), 400),
        (
            "no ID",
            json!({ "bots": [{ "bot_id": "x", "parts": ["vitals"] }] }),
            400,
        ),
    ]
}

#[sqlx::test(migrations = false)]
async fn a_watch_that_breaks_a_rule_is_refused_and_changes_nothing(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let owner = setup.person(2, "owner", Role::Member).await;
    let (_, bot) = setup.bot_of(owner.id, 10).await;
    let (_, other) = setup.bot_of(owner.id, 11).await;
    let mut stream = setup.holding_facts(1, 1, &[bot, other]);
    setup.watch(&owner, &[(bot, &["place"])]).await;
    asked(&mut stream);

    for (case, body, status) in refused_bodies(bot, other) {
        let seen = setup.watch_as(&owner, body).await;

        assert_eq!(seen.status, status, "{case}: {}", seen.text);
        if status == 422 {
            let fields = seen.body["error"]["fields"].as_array().unwrap();
            assert_eq!(fields.len(), 1, "{case}: {}", seen.text);
            assert_eq!(fields[0]["path"], "bots", "{case}: {}", seen.text);
        }
        assert_eq!(asked(&mut stream), [], "{case}");
    }
}

/// A watch spends the limit every request of its user spends, and one of its
/// own besides (F6).
#[sqlx::test(migrations = false)]
async fn a_watch_spends_its_users_limit_and_one_of_its_own(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let count = |n| NonZeroU32::new(n).unwrap();
    let setup = setup_with(
        options,
        Options {
            limits: RateLimitConfig {
                per_user: Rate::per_minute(count(4)),
                facts_watches: Rate::per_minute(count(2)),
                ..RateLimitConfig::default()
            },
            ..Options::default()
        },
    )
    .await;
    let owner = setup.person(2, "owner", Role::Member).await;
    let other = setup.person(3, "other", Role::Member).await;

    let watches = [
        setup.watch_as(&owner, body(&[])).await,
        setup.watch_as(&owner, body(&[])).await,
        setup.watch_as(&owner, body(&[])).await,
    ];
    let reads = [
        setup.get("/api/v1/me", Some(&owner.token)).await,
        setup.get("/api/v1/me", Some(&owner.token)).await,
    ];
    let refused = setup.limits.take_refusals();
    let others = setup.watch_as(&other, body(&[])).await;

    assert_eq!(watches.each_ref().map(|seen| seen.status), [200, 200, 429]);
    assert_eq!(watches[2].code(), "rate_limited");
    assert_eq!(watches[2].headers["retry-after"], "30");
    // The watches were three of the four requests.
    assert_eq!(reads.each_ref().map(|seen| seen.status), [200, 429]);
    assert_eq!((refused.facts_watches, refused.per_user), (1, 1));
    assert_eq!(others.status, 200, "{}", others.text);
}

/// One more session of a user whose sessions that watch are at their most
/// is 429 with when the first of them ends, and none of them ends for it.
#[sqlx::test(migrations = false)]
async fn one_session_too_many_that_watches_is_429(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let owner = setup.person(2, "owner", Role::Member).await;
    let (_, bot) = setup.bot_of(owner.id, 10).await;
    let mut stream = setup.holding_facts(1, 1, &[bot]);
    let mut sessions = Vec::new();
    for _ in 0..=LEASES_PER_USER {
        let (session, token) = setup.session_of(owner.id).await;
        sessions.push(Person {
            id: owner.id,
            session,
            token,
        });
    }
    let last = sessions.pop().unwrap();
    for one in &sessions {
        setup.watch(one, &[(bot, VITALS)]).await;
    }
    assert_eq!(asked(&mut stream).len(), 1);

    let refused = setup.watch_as(&last, body(&[(bot, &["place"])])).await;

    assert_eq!(refused.status, 429, "{}", refused.text);
    assert_eq!(refused.code(), "rate_limited");
    assert_eq!(refused.headers["retry-after"], "30");
    let counted = setup.limits.take_refusals();
    assert_eq!((counted.facts_sessions, counted.facts_watches), (1, 0));
    assert_eq!(asked(&mut stream), []);
    setup.watch(&sessions[0], &[]).await;
    setup.watch(&last, &[(bot, &["place"])]).await;
}

/// Rights that can't be read refuse the watch, whatever it names.
#[sqlx::test(migrations = false)]
async fn a_watch_is_503_while_the_rights_cant_be_read(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let owner = setup.person(2, "owner", Role::Member).await;
    let (_, bot) = setup.bot_of(owner.id, 10).await;
    let mut stream = setup.holding_facts(1, 1, &[bot]);
    setup.hooked.fail_rights_reads();

    let seen = setup.watch_as(&owner, body(&[(bot, VITALS)])).await;

    assert_eq!(seen.status, 503, "{}", seen.text);
    assert_eq!(seen.code(), "busy");
    assert_eq!(asked(&mut stream), []);
}

/// Nor does a watch whose session can't be read again pass.
#[sqlx::test(migrations = false)]
async fn a_watch_is_503_while_its_session_cant_be_checked(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let owner = setup.person(2, "owner", Role::Member).await;
    let (_, bot) = setup.bot_of(owner.id, 10).await;
    let mut stream = setup.holding_facts(1, 1, &[bot]);
    setup.hooked.fail_socket_checks();

    let seen = setup.watch_as(&owner, body(&[(bot, VITALS)])).await;

    assert_eq!(seen.status, 503, "{}", seen.text);
    assert_eq!(seen.code(), "busy");
    assert_eq!(asked(&mut stream), []);
}

/// Nothing is stored and nothing of a bot changes, so nothing is audited.
#[sqlx::test(migrations = false)]
async fn a_watch_is_not_audited(_pool: SqlitePoolOptions, options: SqliteConnectOptions) {
    let setup = setup(options).await;
    let owner = setup.person(2, "owner", Role::Member).await;
    let (_, bot) = setup.bot_of(owner.id, 10).await;
    let before = setup.audit().await.len();

    let answer = setup.watch(&owner, &[(bot, VITALS)]).await;

    assert_eq!(answer["bots"][0]["bot_id"], bot.to_string());
    assert_eq!(setup.audit().await.len(), before);
}
