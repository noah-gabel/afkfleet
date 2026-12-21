//! A bot made an operator gets the operator's whole command tree, and its
//! message commands are named from it (Plan.md P17.12; ADR-0020, S2).
//!
//! **It failed on the release 0.17.0, and was meant to.** That release
//! misread the payload of ten of 26.4's argument types, and an operator's
//! tree holds some of them (`/tp`'s position among them): the packet didn't
//! read, so azalea dropped it, and the bot kept the tree it had before.
//! azalea's commit `1e4162d6b6` ("fix commands packet") reads them, and the
//! pinned commit holds it: the gate in `spikes/toolchain-check` reads a tree
//! past every argument with a payload there. It's a test function of its
//! own, with a container of its own, so a failure hides no other scenario.
//!
//! **`say` is the command that counts.** A bot that isn't an operator has
//! `me`, `msg`, `tell`, `w`, `teammsg` and `tm` already, so a dropped tree
//! would pass without it; `say` is an operator's.
//!
//! fleet-mc keeps the message commands it names inside the session
//! (`signing::SigningPlugin`), so the scenario reads the trees azalea hands
//! the session's App, through the `fault-injection` hook, and names their
//! message commands as `command_tree` does: a root literal that reaches a
//! `message` argument through children and redirects, never through a
//! redirect to the root.

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

use azalea::app::{App, Update};
use azalea::ecs::message::MessageReader;
use azalea::packet::game::ReceiveGamePacketEvent;
use azalea::protocol::packets::game::c_commands::{ArgumentNode, CommandArgument, NodeType};
use azalea::protocol::packets::game::{ClientboundCommands, ClientboundGamePacket};
use fleet_core::id::BotId;
use fleet_core::mc::{SessionEvent, SessionHandle as _};
use fleet_core::net::TargetPolicy;
use fleet_mc::{AzaleaConnector, McConfig};
use tokio::sync::watch;

use crate::harness::{Mode, Server, bot, connect, offline, wait_for, within};

const NAME: &str = "AfkBot1";

/// What a bot that isn't an operator has already.
const EVERYONES: [&str; 6] = ["me", "msg", "teammsg", "tell", "tm", "w"];

/// The operator's message command the scenario waits for.
const OPERATORS: &str = "say";

/// The message commands of each tree the bot's App received, in order.
type Trees = Vec<BTreeSet<String>>;

/// The root's literals that reach a `message` argument, through children
/// and redirects but never through a redirect to the root: what
/// `command_tree` names. An index out of range leads nowhere.
fn message_commands(tree: &ClientboundCommands) -> BTreeSet<String> {
    let nodes = &tree.entries;
    let node = |at: u32| usize::try_from(at).ok().and_then(|at| nodes.get(at));
    let reaches_a_message = |from: u32| {
        let mut seen = HashSet::new();
        let mut next = vec![from];
        while let Some(at) = next.pop() {
            let Some(entry) = node(at).filter(|_| seen.insert(at)) else {
                continue;
            };
            if let NodeType::Argument(ArgumentNode {
                argument: CommandArgument::Message,
                ..
            }) = entry.node_type
            {
                return true;
            }
            next.extend(entry.children.iter().copied());
            next.extend(entry.redirect_node.filter(|&to| to != tree.root_index));
        }
        false
    };
    let Some(root) = node(tree.root_index) else {
        return BTreeSet::new();
    };
    root.children
        .iter()
        .filter_map(|&child| match node(child).map(|entry| &entry.node_type) {
            Some(NodeType::Literal { id }) if reaches_a_message(child) => Some(id.clone()),
            _ => None,
        })
        .collect()
}

/// An App hook that sends the message commands of every command tree
/// `tested`'s App receives on `trees`.
fn watch_trees(
    tested: BotId,
    trees: watch::Sender<Trees>,
) -> impl Fn(BotId, &mut App) + Send + Sync + 'static {
    let trees = Arc::new(trees);
    move |bot_id, app| {
        if bot_id != tested {
            return;
        }
        let trees = Arc::clone(&trees);
        app.add_systems(
            Update,
            move |mut packets: MessageReader<ReceiveGamePacketEvent>| {
                for received in packets.read() {
                    if let ClientboundGamePacket::Commands(tree) = &*received.packet {
                        let named = message_commands(tree);
                        trees.send_modify(|trees| trees.push(named));
                    }
                }
            },
        );
    }
}

/// The names of `names`, for comparing with a tree's.
fn set<const N: usize>(names: [&str; N]) -> BTreeSet<String> {
    names.into_iter().map(str::to_owned).collect()
}

/// A bot joins as no operator and gets everyone's tree; made an operator
/// through RCON, it gets the operator's tree, whose message commands are
/// everyone's and `say`. Failed on the release 0.17.0 (the module's docs).
#[tokio::test]
async fn slow_operator_command_tree_scenario() {
    let server = Server::start(Mode::Offline).await;
    let (trees_tx, mut trees) = watch::channel(Trees::new());
    let connector = AzaleaConnector::new(&McConfig::default())
        .with_targets(TargetPolicy::Unchecked)
        .with_app_hook(watch_trees(bot(1), trees_tx));
    let (session, mut events) = connect(&connector, &server, bot(1), offline(NAME)).await;
    wait_for(&mut events, "the join", |event| {
        *event == SessionEvent::Joined
    })
    .await;

    // Everyone's tree, read whole: no `say` yet.
    let first = within(
        "everyone's command tree",
        trees.wait_for(|trees| !trees.is_empty()),
    )
    .await
    .expect("the session's App is gone")
    .first()
    .cloned()
    .unwrap();
    assert!(
        set(EVERYONES).is_subset(&first),
        "everyone's tree names {first:?}"
    );
    assert!(
        !first.contains(OPERATORS),
        "everyone's tree names {first:?}"
    );

    server.rcon(&format!("op {NAME}")).await;

    // The operator's tree: the server sends it when the bot becomes one.
    let operators = within(
        "the operator's command tree (the release 0.17.0 dropped it)",
        trees.wait_for(|trees| trees.iter().any(|tree| tree.contains(OPERATORS))),
    )
    .await
    .expect("the session's App is gone")
    .iter()
    .find(|tree| tree.contains(OPERATORS))
    .cloned()
    .unwrap();
    let mut expected = set(EVERYONES);
    expected.insert(OPERATORS.to_owned());
    assert!(
        expected.is_subset(&operators),
        "the operator's tree names {operators:?}"
    );

    within("the teardown", session.disconnect()).await;
}
