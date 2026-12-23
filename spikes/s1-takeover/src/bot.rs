//! An azalea client without a socket: a [`Link`] hands it the packets it is to see and takes
//! the ones it wants to send. The bot runs this way behind the hub, and so does the stand-in
//! for a person's client behind the listener's socket.

use std::sync::Arc;

use azalea::app::{App, AppExit, PluginGroup, PreUpdate};
use azalea::auth::game_profile::GameProfile;
use azalea::auto_reconnect::AutoReconnectPlugin;
use azalea::bot::DefaultBotPlugins;
use azalea::client_inventory::{ClientsideCloseContainerEvent, LastSentSelectedHotbarSlot};
use azalea::connection::{RawConnection, read_packets};
use azalea::core::position::Vec3;
use azalea::core::tick::GameTick;
use azalea::ecs::prelude::*;
use azalea::ecs::schedule::{Schedules, SingleThreadedExecutor};
use azalea::entity::indexing::EntityUuidIndex;
use azalea::entity::inventory::Inventory;
use azalea::entity::metadata::PlayerMetadataBundle;
use azalea::entity::{Jumping, LastSentPosition, LocalEntity, LookDirection, Physics, Position};
use azalea::local_player::WorldHolder;
use azalea::movement::{LastSentInput, LastSentLookDirection};
use azalea::packet::config::SendConfigPacketEvent;
use azalea::packet::game::SendGamePacketEvent;
use azalea::packet::login::InLoginState;
use azalea::physics::client_movement::{ClientMovementState, WalkDirection};
use azalea::player::GameProfileComponent;
use azalea::protocol::account::Account;
use azalea::protocol::common::client_information::ClientInformation;
use azalea::protocol::packets::ConnectionProtocol;
use azalea::protocol::packets::game::ServerboundGamePacket;
use azalea::protocol::write::serialize_packet;
use azalea::{Client, DefaultPlugins, InConfigState, InGameState, LocalPlayerBundle, start_ecs_runner};
use azalea::buf::Ctx;
use parking_lot::RwLock;

use crate::hub::Mirror;
use crate::wire::Raw;

/// Where an azalea client's packets come from and go to.
pub trait Link: Send + Sync + 'static {
    /// The packets azalea is to deal with now. Runs on the ECS thread, before azalea's own
    /// packet handling, once a frame.
    fn pump(&self, world: &mut World, entity: Entity) -> Vec<Box<[u8]>>;
    fn bot_packet(&self, packet: &ServerboundGamePacket, raw: Raw);
    fn bot_config_packet(&self, raw: Raw);
    /// Whether the bot's own logic runs.
    fn may_act(&self) -> bool;
}

#[derive(Resource, Clone)]
struct Linked {
    entity: Entity,
    link: Arc<dyn Link>,
}

/// The bot's own logic: it walks a square of four blocks around where it was told to, so that
/// it's easy to see whether it is at work.
#[derive(Resource, Default)]
pub struct Walker {
    pub on: bool,
    pub home: Option<Vec3>,
    corner: usize,
}

/// Runs one on a thread of its own, as fleet-mc's host threads do.
pub fn spawn(name: &str, profile: GameProfile, link: Arc<dyn Link>) -> Client {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new().name(name.to_owned()).stack_size(16 << 20).spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        tokio::task::LocalSet::new().block_on(&runtime, async move {
            let (client, exit) = start(profile, link);
            tx.send(client).unwrap();
            let _ = exit.await;
        });
    }).unwrap();
    rx.recv().unwrap()
}

fn start(profile: GameProfile, link: Arc<dyn Link>) -> (Client, tokio::sync::oneshot::Receiver<AppExit>) {
    let mut app = App::new();
    app.add_plugins((
        DefaultPlugins,
        DefaultBotPlugins.build().disable::<AutoReconnectPlugin>(),
    ));
    app.init_resource::<Walker>()
        .add_systems(PreUpdate, pump.before(read_packets))
        .add_systems(GameTick, walk.before(azalea::movement::send_player_input_packet)
            .before(azalea::physics::PhysicsSystems)
            .before(azalea::interact::handle_start_use_item_queued))
        .add_observer(send_game)
        .add_observer(send_config);
    {
        let mut schedules = app.world_mut().resource_mut::<Schedules>();
        for (_, schedule) in schedules.iter_mut() {
            schedule.set_executor(SingleThreadedExecutor::new());
        }
    }
    let (ecs, run, exit) = start_ecs_runner(app.main_mut());
    let entity = {
        let mut world = ecs.write();
        let entity = world.spawn_empty().id();
        let holder = WorldHolder::new(entity, Arc::new(RwLock::new(azalea::world::World::default())));
        world.entity_mut(entity).insert((
            LocalPlayerBundle {
                raw_connection: RawConnection::new_networkless(ConnectionProtocol::Configuration),
                world_holder: holder,
                metadata: PlayerMetadataBundle::default(),
            },
            Account::offline(&profile.name),
            ClientInformation::default(),
            GameProfileComponent(profile.clone()),
            LocalEntity,
            InLoginState,
        ));
        world.resource_mut::<EntityUuidIndex>().insert(profile.uuid, entity);
        // azalea sends its brand and its settings when it leaves the login state.
        world.entity_mut(entity).remove::<InLoginState>().insert(InConfigState);
        world.insert_resource(Linked { entity, link });
        entity
    };
    run();
    (Client::new(entity, ecs), exit)
}

pub fn stop(client: &Client) {
    client.ecs.write().write_message(AppExit::Success);
}

fn pump(world: &mut World) {
    let Linked { entity, link } = world.resource::<Linked>().clone();
    let packets = link.pump(world, entity);
    if !packets.is_empty()
        && let Some(mut conn) = world.get_mut::<RawConnection>(entity)
    {
        conn.injected_clientbound_packets.extend(packets);
    }
}

fn send_game(
    event: On<SendGamePacketEvent>,
    linked: Res<Linked>,
    query: Query<&WorldHolder, With<InGameState>>,
) {
    let Ok(holder) = query.get(event.sent_by) else { return };
    let raw = serialize_packet(Ctx::new(&holder.shared.read().registries), &event.packet).unwrap();
    linked.link.bot_packet(&event.packet, Raw::from(raw));
}

fn send_config(event: On<SendConfigPacketEvent>, linked: Res<Linked>, query: Query<&WorldHolder>) {
    let holder = query.get(event.sent_by).unwrap();
    let raw = serialize_packet(Ctx::new(&holder.shared.read().registries), &event.packet).unwrap();
    linked.link.bot_config_packet(Raw::from(raw));
}

fn walk(
    linked: Res<Linked>,
    mut walker: ResMut<Walker>,
    mut query: Query<(&Position, &mut LookDirection, &mut ClientMovementState, &mut Jumping), With<InGameState>>,
) {
    let Ok((position, mut look, mut state, mut jumping)) = query.get_mut(linked.entity) else { return };
    if !linked.link.may_act() {
        // The bot lets go of its keys. The hub has told the server so already.
        state.move_direction = WalkDirection::None;
        state.trying_to_sprint = false;
        state.trying_to_crouch = false;
        **jumping = false;
        return;
    }
    let (true, Some(home)) = (walker.on, walker.home) else {
        return;
    };
    let corners = [(0., 0.), (4., 0.), (4., 4.), (0., 4.)];
    let (x, z) = corners[walker.corner % 4];
    let (dx, dz) = (home.x + x - position.x, home.z + z - position.z);
    if dx.hypot(dz) < 0.4 {
        walker.corner += 1;
        return;
    }
    *look = LookDirection::new((-dx).atan2(dz).to_degrees() as f32, 0.);
    state.move_direction = WalkDirection::Forward;
}

/// Starts or stops the square.
pub fn set_walking(client: &Client, on: bool) {
    let position = **client.component::<Position>().unwrap();
    let mut ecs = client.ecs.write();
    let mut walker = ecs.resource_mut::<Walker>();
    walker.on = on;
    walker.home = on.then_some(position);
    walker.corner = 1;
    if !on && let Some(mut state) = ecs.get_mut::<ClientMovementState>(client.entity) {
        state.move_direction = WalkDirection::None;
    }
}

/// Puts azalea's own state where the client says the bot is. What azalea believes to have sent
/// last is put right along with it, so that its next tick after the hand-back sends only what
/// has changed since the client's last word.
pub fn follow(world: &mut World, entity: Entity, mirror: &Mirror) {
    let Ok(mut entity) = world.get_entity_mut(entity) else { return };
    if entity.get::<Position>().is_none() || entity.get::<Inventory>().is_none() {
        return;
    }
    if **entity.get::<Position>().unwrap() != mirror.position {
        **entity.get_mut::<Position>().unwrap() = mirror.position;
    }
    **entity.get_mut::<LastSentPosition>().unwrap() = mirror.position;
    *entity.get_mut::<LookDirection>().unwrap() = mirror.look;
    *entity.get_mut::<LastSentLookDirection>().unwrap() =
        LastSentLookDirection { x_rot: mirror.look.x_rot(), y_rot: mirror.look.y_rot() };
    let mut physics = entity.get_mut::<Physics>().unwrap();
    physics.velocity = Vec3::ZERO;
    physics.set_old_pos(Position::new(mirror.position));
    physics.set_on_ground(mirror.on_ground);
    physics.set_last_on_ground(mirror.on_ground);
    entity.get_mut::<Inventory>().unwrap().selected_hotbar_slot = mirror.slot;
    entity.insert(LastSentSelectedHotbarSlot { slot: mirror.slot });
}

/// The bot has the session again: no window is open, no key is down.
pub fn adopt(world: &mut World, entity: Entity) {
    if world.get::<Inventory>(entity).is_some_and(|inventory| inventory.container_menu.is_some()) {
        world.trigger(ClientsideCloseContainerEvent { entity });
    }
    world.entity_mut(entity).insert(LastSentInput::default());
    if let Some(mut state) = world.get_mut::<ClientMovementState>(entity) {
        state.was_sprinting = false;
        state.position_remainder = 0;
    }
}
