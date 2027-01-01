//! An agent of an older release beside this release's server (Plan.md
//! P15.29, P16.15, P16.20, P17.24, P18.38, P18.47; ADR-0036, D13; ADR-0044, E3;
//! ADR-0046; ADR-0053; ADR-0058, S7; ADR-0063, F5): the server is updated
//! first, so for a while its agents are older, and a mode at a script API
//! level an agent doesn't run must never reach it, nor a question it can't
//! read.
//!
//! The chaos world's stack, with its second agent an image a release
//! published, pulled once and pinned by its index digest. This release's own
//! agent is stopped, disabled and released, so its three bots go to the old
//! agent on their step mode, and run there. Two agents stand there, each in
//! a test of its own:
//!
//! - **The last release's** (`world::LAST_RELEASE`, v0.5.0), the one a host
//!   really runs between its server's update and its agents'. It runs every
//!   script API level there is and sends its bots' live facts.
//! - **The newest one below level 3** (`world::BELOW_LEVEL_3`, v0.3.0, which
//!   runs levels 1 and 2 and knows no live facts). It was the last release's
//!   test until v0.5.0 and stays, since no later agent is below a level: it
//!   alone holds the server's level gate against a real agent, and since
//!   v0.5.1 its gate for live facts too (v0.4.1's agent, the last that knew
//!   none, was the last release's for v0.5.0 alone).
//!
//! Each agent speaks only its own release's Minecraft version, so the stack
//! runs a server for each under the one name every bot is sent to: this
//! release's version on the network this release's agent shares, and the
//! old agent's (`Released::minecraft`) on the old agent's own (ADR-0055,
//! Z6). One old server wouldn't do for v0.3.0's. It would refuse this
//! release's agent with `multiplayer.disconnect.incompatible`, a permanent
//! failure a bot keeps on its next agent (fleet-core's `LastState::sticky`),
//! so the three bots would reach the old agent Failed and never come online
//! there. v0.5.0's speaks this release's version, and has a server of its
//! own all the same: the stack is one, whichever agent stands in it.
//!
//! Then, for both:
//! - what a bot of the old agent sees is its inventory, which the old
//!   agent answers itself once the bot is placed in its world;
//! - a mode at each level the agent runs can be set, and its bot runs it
//!   there: levels 1, 2 and 3 on v0.5.0's, levels 1 and 2 on v0.3.0's.
//!
//! For v0.5.0's alone:
//! - its live facts are a question it reads: a watch of its bot is answered
//!   `watching`, and the facts come whole, the place too for whoever manages
//!   the bot (Plan.md P18.7; ADR-0063);
//! - a Bedrock bot is one it can't read (P18.56; ADR-0071, ADR-0074).
//!   Linking its account takes a person's sign-in at Microsoft, so the
//!   account is written into the database while the server is stopped. The
//!   server that comes back has Bedrock off, as every other stack does, and
//!   refuses the bot its server. Then this host allows it, by the two lines
//!   the runbook puts into `.env`, with the stack's Minecraft server on the
//!   list: the bot waits for an agent with a translator, and the old agent,
//!   on one stream from then on, runs its Java bots and hears of no other.
//!   It's the real agent's side of what fleet-server's
//!   `grpc_control::bedrock` holds with a reader of the last release's rules.
//!
//! And for v0.3.0's alone:
//! - its live facts are a question it can't read, so it's never asked: a
//!   watch of its bot is answered `agent_too_old`, with nothing known
//!   (ADR-0063, F5);
//! - a level-3 mode can't be set on one of its bots (409 `agent_too_old`,
//!   nothing changed), and a new bot on it waits for a newer agent and is
//!   never placed on the old one; what that bot sees is `offline`.
//!
//! The old agent's stream never ends meanwhile, but for those two stops of
//! the server, and its log holds no warning and no error: it refused nothing
//! it was sent, because it was sent nothing it can't read.
//!
//! `just test-slow` and `just test-stack` run both (the Stack workflow
//! nightly), beside the smoke tests; their names say so.

use std::time::Duration;

use fleet_api_types::accounts::{CreateOfflineAccountRequest, Edition};
use fleet_api_types::agents::{AgentResponse, AgentStatus};
use fleet_api_types::bots::{BotModeRequest, BotPatchRequest, BotStatusKind, UnplacedReason};
use fleet_api_types::error::ErrorCode;
use fleet_api_types::facts::{FactsPart, WatchBotRequest, WatchRequest, WatchStatus, WatchedBot};
use fleet_api_types::modes::{CreateModeRequest, ModeSteps, ModeVisibility};
use fleet_api_types::screen::BotScreenKind;
use fleet_api_types::{BoundedText, Open, PageQuery, SecretText};
use fleet_client::ClientError;
use fleet_core::account::AccountStatus;
use fleet_core::audit::{AuditAction, AuditOutcome};
use fleet_core::id::{AccountId, BotId, ModeId};
use fleet_core::mode::ModePreset;
use fleet_core::system::Clock as _;
use fleet_core::value::{Gamertag, Xuid};
use fleet_script::EXAMPLES;
use fleet_server::config::DatabaseConfig;
use fleet_server::infra::sqlite::{self, DatabaseOptions};
use fleet_server::infra::system::SystemClock;
use fleet_server::ports::accounts::{AccountCredential, McAccount};
use fleet_server::ports::audit::NewAuditEntry;
use fleet_server::ports::bots::NewBot;
use fleet_server::ports::store::Store as _;

use super::super::stack::QUICK;
use super::world::{
    BELOW_LEVEL_3, BOTS, Chaos, LAST_RELEASE, LOCAL, MINECRAFT, Released, SECOND, until,
};
use crate::slow_scripts::request;

/// The last release's stack: its project, and its networks' number.
const PROJECT: &str = "afkfleet-smoke-last-release";
const NET: u8 = 140;
/// The stack of the agent below level 3: its project, and its networks'
/// number.
const BELOW_PROJECT: &str = "afkfleet-smoke-below-level-3";
const BELOW_NET: u8 = 150;
/// A script of level 3: it names the level's one function.
const BATCH: &str = "fn on_menu_open() {\n    menu.shift_click_all(0);\n}\n";
/// A script of level 2 that stays quiet on a server that opens no screen.
const SCREENS: &str = "fn on_menu_open() {\n    menu.close();\n}\n";
/// Why a host refuses a Bedrock bot a server it doesn't list.
const NOT_LISTED: &str = "This host allows Bedrock bots only on the servers in its configuration.";
/// How long the server may take to say what a bot sees: its own bound
/// (fleet-server's `SCREEN_WAIT`).
const SCREEN_BOUND: Duration = Duration::from_secs(5);
/// How often the server is asked what one bot sees before the test gives
/// up: with the test's other read, inside the twelve reads a minute the
/// server allows one user.
const SIGHT_ASKS: u32 = 10;
/// How often a bot is watched before the test gives up on its facts. An
/// agent has a watched bot's facts on their way within a second, and the
/// test's two rounds together stay inside the sixty watches a minute the
/// server allows one user.
const FACTS_ASKS: u32 = 25;
/// The slots a bot's inventory has, 5 to 45: whole facts name each.
const SLOTS: usize = 41;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn slow_smoke_an_agent_of_the_last_release_sends_its_live_facts_and_refuses_nothing() {
    let (mut chaos, old) = beside(&LAST_RELEASE, PROJECT, NET).await;
    let level_3 = a_script(&chaos, "A batch", BATCH, 3).await;
    let level_2 = a_script(&chaos, "Screens", SCREENS, 2).await;
    let level_1 = a_scripted_mode(&chaos, "afk_farm", 1).await;
    let first = chaos.bots[0];

    // What it sees is a question the old agent reads, and answers.
    sees_its_inventory(&chaos, first).await;

    // Its live facts are one it reads too: it's asked, and sends them.
    sends_its_live_facts(&chaos, first).await;

    // A mode of every level is set, and its bot runs it on the old agent.
    for (bot, mode, what) in [
        (first, level_3, "the level-3 bot online on the old agent"),
        (
            chaos.bots[1],
            level_2,
            "the level-2 bot online on the old agent",
        ),
        (
            chaos.bots[2],
            level_1,
            "the level-1 bot online on the old agent",
        ),
    ] {
        runs_on_the_old_agent(&chaos, bot, mode, what).await;
    }

    // And still, now that its bots run scripts.
    sends_its_live_facts(&chaos, first).await;

    refused_nothing(&chaos, &old).await;

    // A Bedrock bot in the fleet, on a host that doesn't allow them.
    let bedrock = a_bedrock_bot_is_stored(&mut chaos).await;
    every_bot_back_on_the_old_agent(&chaos).await;
    is_refused_its_server(&chaos, bedrock).await;

    // The host allows them, and the old agent never hears of the bot.
    the_host_allows_bedrock(&mut chaos);
    is_sent_and_started(&chaos, bedrock).await;
    waits_for_a_translator(&chaos, bedrock).await;
    let old = every_bot_back_on_the_old_agent(&chaos).await;
    waits_for_a_translator(&chaos, bedrock).await;
    // The server goes on writing to the old agent about its own bots.
    for (bot, mode) in [
        (first, level_2),
        (chaos.bots[1], level_1),
        (chaos.bots[2], level_3),
    ] {
        runs_on_the_old_agent(&chaos, bot, mode, "a Java bot on another mode").await;
    }
    sends_its_live_facts(&chaos, first).await;
    waits_for_a_translator(&chaos, bedrock).await;
    refused_nothing(&chaos, &old).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn slow_smoke_an_agent_below_level_3_is_sent_no_level_3_and_refuses_nothing() {
    let (chaos, old) = beside(&BELOW_LEVEL_3, BELOW_PROJECT, BELOW_NET).await;
    let level_3 = a_script(&chaos, "A batch", BATCH, 3).await;
    let level_2 = a_script(&chaos, "Screens", SCREENS, 2).await;
    let level_1 = a_scripted_mode(&chaos, "afk_farm", 1).await;

    // A level-3 mode is never set on a bot the old agent runs.
    let first = chaos.bots[0];
    let before = chaos
        .shown(first)
        .await
        .expect("the server answers")
        .mode_id;
    match chaos
        .owner
        .client
        .set_bot_mode(first, &BotModeRequest { mode_id: level_3 })
        .await
    {
        Err(ClientError::Api(failure)) => {
            assert_eq!(failure.status, 409, "{failure:?}");
            assert_eq!(
                failure.code.known(),
                Some(ErrorCode::AgentTooOld),
                "{failure:?}"
            );
        }
        other => panic!("a level-3 mode was set on a bot of the old agent: {other:?}"),
    }
    assert_eq!(
        chaos
            .shown(first)
            .await
            .expect("the server answers")
            .mode_id,
        before
    );

    // What it sees is a question the old agent reads, and answers.
    sees_its_inventory(&chaos, first).await;

    // Its live facts are one it can't read, so the server never asks it.
    is_too_old_to_watch(&chaos, first).await;

    // A new bot on the level-3 mode waits for a newer agent, and the old
    // one never gets it; what it sees is that it isn't in a world.
    let waiting = a_bot_on(&chaos, "AfkBot4", level_3).await;
    until(
        &chaos.stack.compose,
        "server",
        "the level-3 bot waiting for a newer agent",
        async || {
            let shown = chaos.shown(waiting).await?;
            (shown.status.kind.known() == Some(BotStatusKind::Unplaced)
                && shown.status.why.as_ref().and_then(Open::known)
                    == Some(UnplacedReason::AgentTooOld)
                && shown.agent.is_none())
            .then_some(())
        },
    )
    .await;
    assert_eq!(seen(&chaos, waiting).await, BotScreenKind::Offline);

    // A level-2 mode and a level-1 mode are set, and their bots run them
    // on the old agent.
    for (bot, mode, what) in [
        (
            chaos.bots[1],
            level_2,
            "the level-2 bot online on the old agent",
        ),
        (
            chaos.bots[2],
            level_1,
            "the level-1 bot online on the old agent",
        ),
    ] {
        runs_on_the_old_agent(&chaos, bot, mode, what).await;
    }

    refused_nothing(&chaos, &old).await;
}

/// The stack `project` beside `released`'s agent, which says in its hello
/// that it is that release's, with every bot moved onto it; and that agent
/// as the server showed it first.
async fn beside(released: &Released, project: &'static str, net: u8) -> (Chaos, AgentResponse) {
    let mut chaos = Chaos::start_beside(released, project, net).await;
    let old = chaos.agent(SECOND, AgentStatus::Online).await;
    assert_eq!(
        old.version.as_ref().map(BoundedText::as_str),
        Some(released.version)
    );
    onto_the_old_agent(&mut chaos).await;
    (chaos, old)
}

/// Stops the server, writes a Bedrock account of the Owner's and its bot
/// into the database, and starts the server on it. The sign-in is no
/// envelope any key opens: nothing may ask for it.
async fn a_bedrock_bot_is_stored(chaos: &mut Chaos) -> BotId {
    let owner = chaos.owner.client.me().await.unwrap().id;
    let now = SystemClock.now();
    let account = McAccount {
        id: AccountId::new_v7(now, [4; 10]).unwrap(),
        owner,
        name: Gamertag::try_from("Afk Bot#4").unwrap().into(),
        created_at: now,
        credential: AccountCredential::Bedrock {
            xuid: Xuid::try_from(2_535_285_000_000_004).unwrap(),
            sign_in_envelope: vec![4; 64],
            status: AccountStatus::Active,
        },
    };
    let bot = NewBot {
        id: BotId::new_v7(now, [4; 10]).unwrap(),
        account: account.id,
        mode: ModePreset::Afk.id(),
    };
    assert_eq!(chaos.stop("server"), 0, "the server stopped cleanly");
    chaos
        .stack
        .edit_database(async |file| {
            let config = DatabaseConfig {
                path: file.to_owned(),
                backups: None,
            };
            let database = sqlite::open_migrated(&config, DatabaseOptions::default())
                .await
                .unwrap();
            let mut tx = database.write().await.unwrap();
            tx.accounts().insert(&account).await.unwrap();
            tx.bots().insert(&bot).await.unwrap();
            let entry = NewAuditEntry::new(
                now,
                AuditAction::try_from("test.account_setup").unwrap(),
                AuditOutcome::Success,
            );
            tx.commit(entry).await.unwrap();
            database.close().await;
        })
        .await;
    chaos.bring_up("server");

    let shown = chaos.owner.client.bot(bot.id).await.unwrap();
    assert_eq!(shown.account.edition.known(), Some(Edition::Bedrock));
    bot.id
}

/// Sends `bot` to the stack's Minecraft server, as its owner does.
async fn sent_to_minecraft(chaos: &Chaos, bot: BotId) -> Result<(), ClientError> {
    let patch = BotPatchRequest {
        server_address: MINECRAFT.to_owned(),
    };
    chaos.owner.client.patch_bot(bot, &patch).await.map(|_| ())
}

/// Asserts that the host, with Bedrock off, refuses the Bedrock bot `bot`
/// the server its Java bots play on.
async fn is_refused_its_server(chaos: &Chaos, bot: BotId) {
    match sent_to_minecraft(chaos, bot).await {
        Err(ClientError::Api(failure)) => {
            assert_eq!(failure.status, 422, "{failure:?}");
            let said: Vec<(&str, &str)> = failure
                .fields
                .iter()
                .map(|field| (field.path.as_str(), field.message.as_str()))
                .collect();
            assert_eq!(said, [("server_address", NOT_LISTED)], "{failure:?}");
        }
        other => panic!("a host with Bedrock off sent a Bedrock bot somewhere: {other:?}"),
    }
}

/// Allows Bedrock bots on the stack's Minecraft server alone, as the runbook
/// tells a host to: both lines into `.env`, and the server made anew, which
/// reads them.
fn the_host_allows_bedrock(chaos: &mut Chaos) {
    chaos
        .stack
        .add_to_env("AFKFLEET_SERVER__BEDROCK__ENABLED=true");
    chaos.stack.add_to_env(&format!(
        r#"AFKFLEET_SERVER__BEDROCK__SERVERS=["{MINECRAFT}"]"#
    ));
    chaos.bring_up("server");
}

/// Sends the Bedrock bot `bot` to the server the host now lists, and starts
/// it.
async fn is_sent_and_started(chaos: &Chaos, bot: BotId) {
    sent_to_minecraft(chaos, bot).await.unwrap();
    chaos.owner.client.start_bot(bot).await.unwrap();
}

/// Waits until the server that came back shows every Java bot online on the
/// old agent, as that agent reports it; the agent then, on its new stream.
async fn every_bot_back_on_the_old_agent(chaos: &Chaos) -> AgentResponse {
    let old = chaos.agent(SECOND, AgentStatus::Online).await;
    chaos.settled().await;
    old
}

/// Waits until the server says that `bot` waits for an agent with a
/// translator. A bot that's on an agent fails at once: no agent here has
/// one, and the old one would end its stream at the bot, over and over.
async fn waits_for_a_translator(chaos: &Chaos, bot: BotId) {
    until(
        &chaos.stack.compose,
        "server",
        "the Bedrock bot waiting for a translator",
        async || {
            let shown = chaos.shown(bot).await?;
            let agent = shown.agent.as_ref().map(|agent| agent.name.as_str());
            assert_eq!(agent, None, "the Bedrock bot is on an agent");
            (shown.status.kind.known() == Some(BotStatusKind::Unplaced)
                && shown.status.why.as_ref().and_then(Open::known)
                    == Some(UnplacedReason::NoTranslator))
            .then_some(())
        },
    )
    .await;
}

/// Sets `mode` on `bot`, and waits until it's online on the old agent with
/// it.
async fn runs_on_the_old_agent(chaos: &Chaos, bot: BotId, mode: ModeId, what: &str) {
    chaos
        .owner
        .client
        .set_bot_mode(bot, &BotModeRequest { mode_id: mode })
        .await
        .unwrap();
    until(&chaos.stack.compose, "server", what, async || {
        let shown = chaos.shown(bot).await?;
        (shown.mode_id == mode
            && Chaos::reported_online(&shown)
            && shown
                .agent
                .as_ref()
                .is_some_and(|agent| agent.name.as_str() == SECOND))
        .then_some(())
    })
    .await;
}

/// The old agent's stream never ended since `old` was read, it holds the
/// stack's three bots, and it refused nothing.
async fn refused_nothing(chaos: &Chaos, old: &AgentResponse) {
    let now = chaos.agent(SECOND, AgentStatus::Online).await;
    assert_eq!(
        now.connected_since, old.connected_since,
        "the old agent's stream ended"
    );
    assert_eq!(now.bots, u32::try_from(BOTS.len()).unwrap());
    its_log_holds_no_warning(chaos);
}

/// What the server says `bot` sees, within its own bound.
async fn seen(chaos: &Chaos, bot: BotId) -> BotScreenKind {
    let answer = tokio::time::timeout(SCREEN_BOUND, chaos.owner.client.bot_screen(bot))
        .await
        .expect("the server answers within its bound")
        .unwrap();
    answer.kind.known().expect("a kind this release knows")
}

/// Waits until the old agent says `bot` sees its inventory. A bot is
/// reported online once it has joined, a moment before its server has
/// placed it in the world, and until then its agent answers that it sees
/// nothing (`offline`). Only an agent that reads the question ever answers
/// `inventory`, and any other answer fails at once.
async fn sees_its_inventory(chaos: &Chaos, bot: BotId) {
    let mut asks = 0_u32;
    until(
        &chaos.stack.compose,
        "server",
        "the old agent saying its bot sees its inventory",
        async || {
            asks += 1;
            let saw = seen(chaos, bot).await;
            assert!(
                saw == BotScreenKind::Inventory
                    || (saw == BotScreenKind::Offline && asks < SIGHT_ASKS),
                "ask {asks} of {SIGHT_ASKS}: the old agent's bot sees {saw:?}"
            );
            (saw == BotScreenKind::Inventory).then_some(())
        },
    )
    .await;
}

/// The server's answer to a watch of every part of `bot`'s live facts.
async fn watched(chaos: &Chaos, bot: BotId) -> WatchedBot {
    let watch = WatchRequest {
        bots: vec![WatchBotRequest {
            bot_id: bot,
            parts: vec![FactsPart::Vitals, FactsPart::Place, FactsPart::Inventory],
        }],
    };
    let mut answer = chaos
        .owner
        .client
        .watch_facts(&watch)
        .await
        .expect("the server answers a watch");
    assert_eq!(answer.bots.len(), 1, "one bot was watched: {answer:?}");
    answer.bots.remove(0)
}

/// Watches every part of `bot`'s live facts until the old agent has sent
/// them whole. The server answers `watching` at once, with the facts as it
/// knows them: nothing before the agent's first message, so it's asked
/// again, as a page renews its watch. Only an agent that read the watch
/// ever sends a fact.
async fn sends_its_live_facts(chaos: &Chaos, bot: BotId) {
    let mut asks = 0_u32;
    until(
        &chaos.stack.compose,
        "server",
        "the old agent's live facts of its bot, whole",
        async || {
            asks += 1;
            let one = watched(chaos, bot).await;
            assert_eq!(one.status.known(), Some(WatchStatus::Watching), "{one:?}");
            let facts = &one.facts;
            let whole = facts
                .vitals
                .as_ref()
                .is_some_and(|vitals| vitals.health.is_some() && vitals.food.is_some())
                && facts.place.is_some()
                && facts.held.is_some()
                && facts.slots.len() == SLOTS;
            assert!(
                whole || asks < FACTS_ASKS,
                "ask {asks} of {FACTS_ASKS}: the old agent's bot has {facts:?}"
            );
            whole.then_some(())
        },
    )
    .await;
}

/// Watches every part of `bot`'s live facts, and asserts that the server
/// answers that its agent is too old and knows nothing. The old agent was
/// sent nothing for it: the test's end holds that it refused nothing.
async fn is_too_old_to_watch(chaos: &Chaos, bot: BotId) {
    let one = watched(chaos, bot).await;
    assert_eq!(
        one.status.known(),
        Some(WatchStatus::AgentTooOld),
        "{one:?}"
    );
    let facts = &one.facts;
    assert!(
        facts.vitals.is_none() && facts.place.is_none() && facts.held.is_none(),
        "{facts:?}"
    );
    assert!(facts.slots.is_empty(), "{facts:?}");
}

/// Stops this release's agent, as its host would be stopped for an update,
/// disables and releases it, and waits until its bots run on the old agent.
async fn onto_the_old_agent(chaos: &mut Chaos) {
    let local = chaos.agent(LOCAL, AgentStatus::Online).await;
    chaos.stop("agent");
    chaos.owner.client.disable_agent(local.id).await.unwrap();
    chaos.owner.client.release_agent(local.id).await.unwrap();
    let bots = chaos.bots.clone();
    until(
        &chaos.stack.compose,
        "server",
        "every bot online on the old agent",
        async || {
            for bot in &bots {
                let shown = chaos.shown(*bot).await?;
                let on_the_old = shown
                    .agent
                    .as_ref()
                    .is_some_and(|agent| agent.name.as_str() == SECOND);
                if !(on_the_old && Chaos::reported_online(&shown)) {
                    return None;
                }
            }
            Some(())
        },
    )
    .await;
}

/// The reference's example `id` as a scripted mode of the Owner's, which
/// the server stamps with script API level `level`.
async fn a_scripted_mode(chaos: &Chaos, id: &str, level: u8) -> ModeId {
    let example = EXAMPLES
        .iter()
        .find(|example| example.id == id)
        .expect("the reference's example");
    let mode = chaos
        .owner
        .client
        .create_mode_with_commands(&CreateModeRequest {
            name: example.title.to_owned(),
            visibility: ModeVisibility::Private,
            steps: ModeSteps(Vec::new()),
            script: Some(request(example.draft())),
        })
        .await
        .unwrap();
    assert_eq!(mode.script.map(|script| script.api), Some(level), "{id}");
    mode.id
}

/// A scripted mode of the Owner's named `name` whose script is `source`,
/// with nothing declared, which the server stamps with script API level
/// `level`.
async fn a_script(chaos: &Chaos, name: &str, source: &str, level: u8) -> ModeId {
    let example = EXAMPLES
        .iter()
        .find(|example| example.id == "afk_farm")
        .expect("the reference's example");
    let mut script = request(example.draft());
    source.clone_into(&mut script.source);
    let mode = chaos
        .owner
        .client
        .create_mode_with_commands(&CreateModeRequest {
            name: name.to_owned(),
            visibility: ModeVisibility::Private,
            steps: ModeSteps(Vec::new()),
            script: Some(script),
        })
        .await
        .unwrap();
    assert_eq!(mode.script.map(|script| script.api), Some(level), "{name}");
    mode.id
}

/// A new offline account `name` and its bot, sent to the project's
/// Minecraft server on `mode`, and started.
async fn a_bot_on(chaos: &Chaos, name: &str, mode: ModeId) -> BotId {
    let client = &chaos.owner.client;
    let account = client
        .create_offline_account(&CreateOfflineAccountRequest {
            name: SecretText::new(name.to_owned()),
        })
        .await
        .unwrap();
    let bot = client
        .bots(&PageQuery {
            before: None,
            limit: Some(100),
        })
        .await
        .unwrap()
        .items
        .into_iter()
        .find(|bot| bot.account.id == account.id)
        .expect("the account's bot is listed")
        .id;
    client
        .patch_bot(
            bot,
            &BotPatchRequest {
                server_address: MINECRAFT.to_owned(),
            },
        )
        .await
        .unwrap();
    client
        .set_bot_mode(bot, &BotModeRequest { mode_id: mode })
        .await
        .unwrap();
    client.start_bot(bot).await.unwrap();
    bot
}

/// The old agent's log, which holds no warning and no error: a message it
/// couldn't read would have ended its stream with one.
fn its_log_holds_no_warning(chaos: &Chaos) {
    let log = chaos
        .stack
        .compose
        .run(
            &["--profile", "second", "logs", "--no-color", "agent-two"],
            QUICK,
        )
        .unwrap();
    assert!(log.success, "{}", log.stderr);
    let alarming: Vec<&str> = log
        .stdout
        .lines()
        .filter(|line| line.contains("\"level\":\"WARN\"") || line.contains("\"level\":\"ERROR\""))
        .collect();
    assert_eq!(alarming, Vec::<&str>::new(), "the old agent warned");
}
