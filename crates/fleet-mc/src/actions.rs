//! Game actions with azalea (Plan.md P3.6, P3.9; ADR-0008 §8, ADR-0011).
//!
//! [`perform`] and [`respawn`] run on the session's host thread, inside one
//! synchronous job each. Several of azalea's `Client` methods panic when a
//! component is missing, which happens once the bot has left its world, so
//! every component an action needs is checked first; a missing one is
//! [`SessionError::NotInWorld`]. No ECS guard is held while a `Client` method
//! runs, since azalea's locks aren't reentrant.
//!
//! A use (`UseItem`, or `HoldUse` holding) is queued for azalea's next game
//! tick, and letting go is written at once. So letting go first cancels a
//! use that's still queued; otherwise a hold and a release in the same tick
//! would reach the server the wrong way round, and the bot would keep holding.
//!
//! fleet-mc writes two packets itself, already encoded, on the bot's
//! connection: the attack, and the swap of the two hands' items, whose
//! number azalea 0.17.0 has wrong for 26.4 (P17.11). The release of the use
//! button is written at once too.
//!
//! **Nothing goes out, and nothing is handed to azalea to send, while the
//! server doesn't have the bot in the game state** ([`in_game`]; azalea's
//! `InGameState`): that's [`SessionError::NotInWorld`]. A bot a proxy moves
//! to another server is in the configuration state for a moment. A game
//! packet fleet-mc wrote there itself would get the bot kicked (P17.15);
//! azalea drops one it's handed and writes the whole packet into its log, a
//! chat line or a command with what it says included (P18.33). Whatever new
//! packet fleet-mc sends or has azalea send asks [`in_game`] first, in the
//! step that sends it. The respawn alone is asked here and sent in azalea's
//! next frame: its packet holds no text, and the runtime asks again
//! (ADR-0065).
//!
//! A chat line is sent in the job itself ([`chat`]), not in azalea's next
//! frame, which reads the server's packets first and may take the bot out of
//! the game before it sends.
//!
//! **A chat line waits for the server to have read the bot's last close or
//! click.** A server may run a command ahead of what the bot wrote before it:
//! Paper 26.4.1 ran one between a click and the statistics request behind the
//! click (measured 2026-12-26, P18.33). The command's screen then opens before
//! that request's reply, so it's closed too, as one the bot's own close may
//! have closed (ADR-0036, R1), or the click's fate is `replaced`. So while the
//! server owes such a reply, the line is [`Chatted::Held`], and the session
//! asks again once the reply is there, or once a second has passed.
//!
//! **A chat line and a selected slot keep their order.** A command is run with
//! the item in the server's hand, and the slot's name goes another way there
//! than the command (measured 2026-12-27, P18.36). So a line behind a selection
//! waits in the same way until the server has said that it read the slot's
//! name, and isn't sent if it never says so: [`Chatted::Unsure`]. Nor is one
//! meant for another slot than the bot has, once the fleet selected one. Two
//! cases go out without that word ([`Unproven`]), since no wrong item can be
//! used in them. A selection behind a line waits until the server has read the
//! line ([`Selected::Held`]).
//!
//! The pure parts are tested here: the direction after a turn, the check for
//! non-finite angles, the attack's, the swap's, the punch's and the player
//! actions' bytes, and queuing and cancelling a use; the swap also on a
//! connection to a peer on loopback. `connector::sending` tests each way of
//! sending through the session's own handle, in the game and outside it. The
//! slow suite checks every action's effect on a real server.

use core::time::Duration;

use azalea::attack::TicksSinceLastAttack;
use azalea::buf::Ctx;
use azalea::client_chat::handler::{SendChatKindEvent, handle_send_chat_kind_event};
use azalea::client_chat::{SendChatEvent, handle_send_chat_event};
use azalea::connection::RawConnection;
use azalea::core::direction::Direction as Face;
use azalea::ecs::component::Component;
use azalea::ecs::entity::Entity;
use azalea::ecs::message::Messages;
use azalea::ecs::system::RunSystemOnce as _;
use azalea::ecs::world::World;
use azalea::entity::indexing::EntityIdIndex;
use azalea::entity::{HasClientLoaded, LookDirection};
use azalea::interact::pick::HitResultComponent;
use azalea::interact::{BlockStatePredictionHandler, StartUseItemQueued, SwingArmEvent};
use azalea::protocol::packets::ProtocolPacket as _;
use azalea::protocol::packets::game::s_interact::InteractionHand;
use azalea::protocol::packets::game::s_player_action::{
    Action as PlayerAction, ServerboundPlayerAction,
};
use azalea::protocol::packets::game::{ServerboundAttack, ServerboundGamePacket};
use azalea::respawn::PerformRespawnEvent;
use azalea::{BlockPos, Client, ClientMovementState, InGameState};
use fleet_core::mc::SessionError;
use fleet_core::mode::{GameAction, HotbarSlot};
use tokio::sync::watch;
use tracing::debug;

use crate::menu::{
    HandForALine, hand_for_a_line, hands_were_swapped, name_before_an_action, reply_owed,
    selected_by_the_fleet, unread_line,
};
use crate::script;

/// A look direction, in degrees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Direction {
    /// Turning right is positive; 0 faces south.
    pub(crate) yaw: f32,
    /// −90 is straight up, 90 straight down.
    pub(crate) pitch: f32,
}

/// The direction after turning `current` by `delta`: the yaw wrapped to
/// −180..180, the pitch clamped to −90..=90 (P3.6).
#[must_use]
pub(crate) fn turned(current: Direction, delta: Direction) -> Direction {
    Direction {
        yaw: (current.yaw + delta.yaw + 180.0).rem_euclid(360.0) - 180.0,
        pitch: (current.pitch + delta.pitch).clamp(-90.0, 90.0),
    }
}

/// Whether every angle of `action` is finite. Mode validation already
/// refuses others; the session skips them as a safety net (ADR-0010).
#[must_use]
pub(crate) fn has_finite_angles(action: &GameAction) -> bool {
    match action {
        GameAction::Look { yaw, pitch } | GameAction::Turn { yaw, pitch } => {
            yaw.is_finite() && pitch.is_finite()
        }
        GameAction::Jump
        | GameAction::Sneak { .. }
        | GameAction::SwingArm
        | GameAction::UseItem
        | GameAction::HoldUse { .. }
        | GameAction::AttackFacingEntity
        | GameAction::SelectHotbarSlot { .. }
        // A position holds only numbers.
        | GameAction::LookAtPosition(_)
        | GameAction::Press(_)
        | GameAction::Tap(_)
        | GameAction::HoldUntilUsed
        | GameAction::Release(_)
        | GameAction::ReleaseKeys
        | GameAction::ReleaseAll
        | GameAction::Mount
        | GameAction::Dismount => true,
    }
}

/// The bytes of a serverbound attack packet: the packet ID and the target's
/// entity ID, each a `VarInt`.
///
/// azalea 0.16.0 wrote the entity ID as a fixed-width integer, which 26.1
/// servers kick the bot for, so fleet-mc writes the packet itself (ADR-0008
/// §8). azalea 0.17.0's packet is the same bytes as this one, which a test
/// holds, but fleet-mc keeps its own in the 26.4 bump: azalea's attack acts
/// a tick later and changes the bot's velocity and sprint, a change of
/// behaviour with a task of its own (ADR-0055, Z5). Re-checked at every
/// azalea bump (ADR-0003).
#[must_use]
pub(crate) fn attack_packet(packet_id: u32, entity_id: i32) -> Vec<u8> {
    let mut packet = Vec::with_capacity(10);
    write_var_int(&mut packet, packet_id);
    // A VarInt of the ID's two's-complement bits, as the protocol wants it.
    write_var_int(&mut packet, u32::from_ne_bytes(entity_id.to_ne_bytes()));
    packet
}

/// The packet the vanilla client sends when the player lets go of the use
/// button: `ReleaseUseItem`, with the origin as the block, `Down` as the face
/// and 0 as the sequence number. azalea has no `Client` method for it
/// (ADR-0011).
#[must_use]
pub(crate) fn release_use_item_packet() -> ServerboundPlayerAction {
    blockless_action(PlayerAction::ReleaseUseItem)
}

/// A player action as the vanilla client sends one that names no block: the
/// origin as the block, `Down` as the face and 0 as the sequence number. A
/// release, a drop and a drop of the whole stack go out so.
#[must_use]
pub(crate) fn blockless_action(action: PlayerAction) -> ServerboundPlayerAction {
    ServerboundPlayerAction {
        action,
        pos: BlockPos::default(),
        direction: Face::Down,
        seq: 0,
    }
}

/// 26.4's number of the player action that swaps the items in the two
/// hands: vanilla's `SWAP_ITEM_WITH_OFFHAND`.
const SWAP_ITEM_WITH_OFFHAND: u32 = 8;

/// The bytes of the packet the vanilla client sends for the swap key: a
/// player action, with 26.4's number for the swap, the origin as the block,
/// `Down` as the face and 0 as the sequence number.
///
/// azalea 0.17.0 numbers its `SwapItemWithOffhand` 7, which a 26.4 server
/// reads as `CANCEL_USE_ITEM`, so fleet-mc writes the packet itself, as it
/// writes the attack. A test fails once azalea writes 26.4's number, and
/// then this can go (P17.11).
#[must_use]
pub(crate) fn swap_hands_packet() -> Vec<u8> {
    let packet_id =
        ServerboundGamePacket::PlayerAction(blockless_action(PlayerAction::SwapItemWithOffhand))
            .id();
    let mut packet = Vec::with_capacity(12);
    write_var_int(&mut packet, packet_id);
    write_var_int(&mut packet, SWAP_ITEM_WITH_OFFHAND);
    // The origin as a packed long, `Down` as the face's byte, and the
    // sequence number 0 as a VarInt.
    packet.extend_from_slice(&[0; 8]);
    packet.push(0);
    write_var_int(&mut packet, 0);
    packet
}

/// Swaps the items in the bot's two hands, as the vanilla client's swap key
/// does: [`swap_hands_packet`], written at once, behind the name of the slot
/// that's selected ([`name_before_an_action`]).
///
/// # Errors
/// [`SessionError::NotInWorld`] if the bot or its connection is gone, or
/// the server doesn't have it in the game state.
pub(crate) fn swap_hands(world: &mut World, bot: Entity) -> Result<(), SessionError> {
    name_before_an_action(world, bot);
    write_raw(world, bot, &swap_hands_packet(), "swap")?;
    hands_were_swapped(world, bot);
    Ok(())
}

/// Writes `packet`, a packet ID and its body that fleet-mc encoded itself,
/// on `bot`'s connection at once. `what` names it in the log.
///
/// # Errors
/// [`SessionError::NotInWorld`] if the bot or its connection is gone, or
/// the server doesn't have it in the game state.
fn write_raw(
    world: &mut World,
    bot: Entity,
    packet: &[u8],
    what: &'static str,
) -> Result<(), SessionError> {
    in_game(world, bot, what)?;
    let mut connection = world
        .get_mut::<RawConnection>(bot)
        .ok_or(SessionError::NotInWorld)?;
    let net = connection.net_conn().ok_or(SessionError::NotInWorld)?;
    // Bytes already written: the context only frames them.
    net.write_raw(Ctx::default(), packet).map_err(|error| {
        debug!(%error, packet = what, "a packet fleet-mc wrote itself couldn't be written");
        SessionError::NotInWorld
    })
}

/// Fails with [`SessionError::NotInWorld`] unless the server has `bot` in
/// the game state, where a game packet may go out: azalea marks it with
/// `InGameState`, and its own sending checks it too, but writes a packet it
/// drops into its log. `what` names the packet in fleet-mc's, never what's
/// in it.
///
/// # Errors
/// [`SessionError::NotInWorld`] outside the game state.
pub(crate) fn in_game(world: &World, bot: Entity, what: &'static str) -> Result<(), SessionError> {
    if world.get::<InGameState>(bot).is_some() {
        Ok(())
    } else {
        debug!(
            packet = what,
            "the bot isn't in the game state; nothing written"
        );
        Err(SessionError::NotInWorld)
    }
}

/// Queues a right-click with the main hand for azalea's next game tick.
///
/// It inserts the `StartUseItemQueued` component that azalea's
/// `start_use_item` would insert later, through its `StartUseItemEvent`, so
/// [`cancel_queued_use`] right after it finds the use (ADR-0011).
///
/// # Errors
/// [`SessionError::NotInWorld`] if the bot's entity is gone.
pub(crate) fn queue_use(world: &mut World, bot: Entity) -> Result<(), SessionError> {
    world
        .get_entity_mut(bot)
        .map_err(|_| SessionError::NotInWorld)?
        .insert(StartUseItemQueued {
            hand: InteractionHand::MainHand,
            force_block: None,
        });
    Ok(())
}

/// Removes a use that [`queue_use`] queued and azalea hasn't sent yet.
/// Nothing queued is fine.
///
/// # Errors
/// [`SessionError::NotInWorld`] if the bot's entity is gone.
pub(crate) fn cancel_queued_use(world: &mut World, bot: Entity) -> Result<(), SessionError> {
    world
        .get_entity_mut(bot)
        .map_err(|_| SessionError::NotInWorld)?
        .remove::<StartUseItemQueued>();
    Ok(())
}

/// Appends `value` as a Minecraft `VarInt`: seven bits a byte, low bits first.
fn write_var_int(buf: &mut Vec<u8>, mut value: u32) {
    loop {
        let low = u8::try_from(value & 0x7f).unwrap_or_default();
        value >>= 7;
        if value == 0 {
            buf.push(low);
            return;
        }
        buf.push(low | 0x80);
    }
}

/// Performs `action` with `client`, on the host thread.
///
/// # Errors
/// [`SessionError::NotInWorld`] if the bot has left its world: a component
/// the action needs is gone, or its connection is.
pub(crate) fn perform(client: &Client, action: GameAction) -> Result<(), SessionError> {
    match action {
        GameAction::Look { yaw, pitch } => look(client, Direction { yaw, pitch }),
        GameAction::Turn { yaw, pitch } => {
            let current = client
                .component::<LookDirection>()
                .map(|direction| Direction {
                    yaw: direction.y_rot(),
                    pitch: direction.x_rot(),
                })
                .map_err(|_| SessionError::NotInWorld)?;
            look(client, turned(current, Direction { yaw, pitch }))
        }
        // This only queues a message for the next tick, where azalea puts
        // the jump down for that one tick, wherever the bot is. In the air
        // it starts no glide: that's judged at azalea's glide check, in the
        // tick itself (`riding::glide`, P17.20).
        GameAction::Jump => {
            client.jump();
            Ok(())
        }
        // Queued for the next game tick; a release can still cancel it.
        GameAction::UseItem | GameAction::HoldUse { on: true } => {
            // azalea's use handler only sends the use for a bot with these;
            // without them the use would stay queued.
            require::<HitResultComponent>(client)?;
            require::<LookDirection>(client)?;
            require::<BlockStatePredictionHandler>(client)?;
            queue_use(&mut client.ecs.write(), client.entity)
        }
        GameAction::HoldUse { on: false } => release_use(&mut client.ecs.write(), client.entity),
        // What azalea's `set_crouching` does, whose result changes shape
        // between azalea's versions.
        GameAction::Sneak { on } => client
            .query_self::<&mut ClientMovementState, _>(|mut state| state.trying_to_crouch = on)
            .map_err(|_| SessionError::NotInWorld),
        GameAction::SwingArm => swing(&mut client.ecs.write(), client.entity),
        GameAction::SelectHotbarSlot { slot } => select(client, slot, Duration::ZERO).map(drop),
        GameAction::AttackFacingEntity => attack(&mut client.ecs.write(), client.entity),
        // A scripted mode's inputs (ADR-0036, D9 to D12).
        GameAction::Press(_)
        | GameAction::Tap(_)
        | GameAction::HoldUntilUsed
        | GameAction::Release(_)
        | GameAction::ReleaseKeys
        | GameAction::ReleaseAll
        | GameAction::LookAtPosition(_)
        | GameAction::Mount
        | GameAction::Dismount => script::perform(client, action),
    }
}

/// What became of a selection ([`select`]).
#[derive(Debug)]
pub(crate) enum Selected {
    /// The bot has the slot selected.
    Done,
    /// It hasn't yet: the server may not have read a chat line that went out
    /// before. The receiver hears of the server's next reply.
    Held(watch::Receiver<()>),
}

/// Selects the hotbar slot `slot`, on the host thread. Behind a chat line that
/// went out less than `wait` ago and that the server may not have read yet,
/// it's [`Selected::Held`]: the line is meant for the slot before (see the
/// [module docs](self)).
///
/// # Errors
/// [`SessionError::NotInWorld`] if the server doesn't have the bot in the
/// game state.
pub(crate) fn select(
    client: &Client,
    slot: HotbarSlot,
    wait: Duration,
) -> Result<Selected, SessionError> {
    {
        let mut world = client.ecs.write();
        in_game(&world, client.entity, "hotbar slot")?;
        if let Some(reply) = unread_line(&mut world, client.entity, slot, wait) {
            return Ok(Selected::Held(reply));
        }
        selected_by_the_fleet(&mut world, client.entity);
    }
    // The slot type keeps it to 0..=8; azalea panics above (ADR-0008 §8), and
    // outside the game state, where the bot has no inventory.
    client.set_selected_hotbar_slot(slot.get());
    Ok(Selected::Done)
}

/// What a text waits for before it goes out ([`chat`]).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Turn {
    /// Whether there's still time to wait.
    pub(crate) may_wait: bool,
    /// The hotbar slot the text is meant for; `None` for one that's meant for
    /// whichever the bot has. It counts once the fleet selected one in this
    /// session.
    pub(crate) meant: Option<HotbarSlot>,
    /// How long a server has for its reply: one that left a request open for
    /// so long, and never showed that it keeps a hand for the bot, keeps none.
    pub(crate) patience: Duration,
}

#[cfg(test)]
impl Turn {
    /// A text that was just asked for.
    pub(crate) const FIRST: Self = Self {
        may_wait: true,
        meant: None,
        patience: Duration::from_secs(1),
    };
}

/// Why nobody knows which item a text would be run with ([`chat`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unsure {
    /// The server hasn't said in time that it has read the slot's name.
    Unread,
    /// The bot has another slot selected than the text is meant for: a server
    /// took a selection back, or it was selected after the text was asked for.
    AnotherSlot,
}

/// Why a text goes out though nobody knows which slot the server has: it can't
/// run a command with a wrong item ([`chat`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unproven {
    /// The server keeps no hand for the bot at all, as one that only lets it
    /// log in.
    NoHand,
    /// Nothing is in any slot it may have.
    EmptyHands,
}

/// What became of a text ([`chat`]).
#[derive(Debug)]
pub(crate) enum Chatted<R> {
    /// It was written to the bot's connection; with the reason, if the server
    /// never said which slot it has.
    Sent(Option<Unproven>),
    /// It wasn't sent, for the caller's own reason.
    Refused(R),
    /// It wasn't sent: a command would be run with whatever item is in the
    /// hand.
    Unsure(Unsure),
    /// It isn't sent yet: the server hasn't said that it has read what the
    /// bot did in a screen before it, or which slot it selected.
    /// The receiver hears of the server's next reply.
    Held(watch::Receiver<()>),
}

/// Sends `text` in chat, on the host thread, or as a command if it starts
/// with a `/`, unless `refusal` has one for it: asked in the game only, so a
/// bot that isn't there hears of that first.
///
/// While the server hasn't said that it read the bot's last close or click, or
/// the name of the slot the bot selected, a text that may wait is
/// [`Chatted::Held`] and nothing is sent: the server may run a command ahead
/// of them (see the [module docs](self)). One that may not wait any more goes
/// out behind a close or a click, and is [`Chatted::Unsure`] behind a slot.
///
/// It's azalea's own way of sending, signature included, but at once:
/// azalea's `Client::chat` only queues the text for its next frame. That
/// frame reads the server's packets first, and one that takes the bot out of
/// the game would leave a text reported as sent that never was, in azalea's
/// log instead (see the [module docs](self)). So azalea's two systems that
/// send chat run here, and nothing is left for the frame.
///
/// # Errors
/// [`SessionError::NotInWorld`] if the server doesn't have the bot in the
/// game state.
pub(crate) fn chat<R>(
    client: &Client,
    text: &str,
    turn: Turn,
    refusal: impl FnOnce() -> Result<(), R>,
) -> Result<Chatted<R>, SessionError> {
    let mut world = client.ecs.write();
    in_game(&world, client.entity, "chat")?;
    if let Err(refused) = refusal() {
        return Ok(Chatted::Refused(refused));
    }
    // Asked first, so that the slot's name goes out while a close's reply is
    // still to come: one round trip for both.
    let unproven = match hand_for_a_line(&mut world, client.entity, turn) {
        HandForALine::Sure => None,
        HandForALine::Unproven(why) => Some(why),
        HandForALine::Unread(reply) => return Ok(Chatted::Held(reply)),
        HandForALine::Unsure => return Ok(Chatted::Unsure(Unsure::Unread)),
        HandForALine::Another => return Ok(Chatted::Unsure(Unsure::AnotherSlot)),
    };
    if turn.may_wait
        && let Some(reply) = reply_owed(&world, client.entity)
    {
        return Ok(Chatted::Held(reply));
    }
    world.write_message(SendChatEvent {
        entity: client.entity,
        content: text.to_owned(),
    });
    let sent = world
        .run_system_once(handle_send_chat_event)
        .and_then(|()| world.run_system_once(handle_send_chat_kind_event));
    // A system that runs once reads every message there is, and the frame's
    // own two would read them again.
    if let Some(mut lines) = world.get_resource_mut::<Messages<SendChatEvent>>() {
        lines.clear();
    }
    if let Some(mut lines) = world.get_resource_mut::<Messages<SendChatKindEvent>>() {
        lines.clear();
    }
    sent.map(|()| Chatted::Sent(unproven)).map_err(|_| {
        debug!("azalea's chat isn't there; nothing sent");
        SessionError::NotInWorld
    })
}

/// Respawns the bot after it died, on the host thread. azalea has no
/// `Client` method for it (ADR-0008 §8), and sends it in its next frame.
///
/// # Errors
/// [`SessionError::NotInWorld`] if the server doesn't have the bot in the
/// game state.
pub(crate) fn respawn(client: &Client) -> Result<(), SessionError> {
    let mut world = client.ecs.write();
    in_game(&world, client.entity, "respawn")?;
    world.write_message(PerformRespawnEvent {
        entity: client.entity,
    });
    Ok(())
}

/// Whether the bot's client has loaded, on the host thread: azalea removes
/// `HasClientLoaded` at each Respawn packet and adds it back once the client
/// has loaded, so with a removal of `Dead` since, it means the bot is back
/// (ADR-0020, S27). `Dead` itself says nothing here: azalea may put it back
/// in the Respawn's own frame.
pub(crate) fn loaded(client: &Client) -> bool {
    loaded_in(&client.ecs.read(), client.entity)
}

/// [`loaded`] for `entity` in `world`.
pub(crate) fn loaded_in(world: &World, entity: Entity) -> bool {
    world.get::<HasClientLoaded>(entity).is_some()
}

/// Fails with [`SessionError::NotInWorld`] if the bot lacks a `T`, which
/// some of azalea's `Client` methods would panic on. The read guard is
/// dropped before this returns.
fn require<T: Component>(client: &Client) -> Result<(), SessionError> {
    if client.component::<T>().is_ok() {
        Ok(())
    } else {
        Err(SessionError::NotInWorld)
    }
}

/// What azalea's `set_direction` does, whose result changes shape between
/// azalea's versions.
fn look(client: &Client, direction: Direction) -> Result<(), SessionError> {
    client
        .query_self::<&mut LookDirection, _>(|mut look| {
            look.update(LookDirection::new(direction.yaw, direction.pitch));
        })
        .map_err(|_| SessionError::NotInWorld)
}

/// Lets go of the use button. A use that's still queued never reached the
/// server, so it's cancelled; then the release is written at once, which a
/// server ignores when the bot holds nothing. So the bot ends up holding
/// nothing whatever came before, a hold queued in the same tick included
/// (ADR-0011). A slot selected right before goes ahead of it
/// ([`name_before_an_action`]).
///
/// # Errors
/// [`SessionError::NotInWorld`] if the bot or its connection is gone, or
/// the server doesn't have it in the game state.
pub(crate) fn release_use(world: &mut World, bot: Entity) -> Result<(), SessionError> {
    cancel_queued_use(world, bot)?;
    in_game(world, bot, "release")?;
    name_before_an_action(world, bot);
    let mut connection = world
        .get_mut::<RawConnection>(bot)
        .ok_or(SessionError::NotInWorld)?;
    let net = connection.net_conn().ok_or(SessionError::NotInWorld)?;
    // The packet holds no registry value, so it needs no registries.
    net.write(Ctx::default(), release_use_item_packet())
        .map_err(|error| {
            debug!(%error, "the release packet couldn't be written");
            SessionError::NotInWorld
        })
}

/// Swings the bot's arm. azalea has no `Client` method for it (ADR-0008
/// §8); its observer sends the swing as 26.4's `ServerboundPunch`, which
/// replaced the serverbound swing, once the World is next flushed: here, so
/// that it goes out in the state that was asked for.
///
/// # Errors
/// [`SessionError::NotInWorld`] if the server doesn't have the bot in the
/// game state.
pub(crate) fn swing(world: &mut World, bot: Entity) -> Result<(), SessionError> {
    in_game(world, bot, "swing")?;
    world.trigger(SwingArmEvent { entity: bot });
    world.flush();
    Ok(())
}

/// Attacks the entity the bot looks at, if one is within reach: azalea's
/// target already respects the reach (ADR-0008 §8). Nothing in reach is no
/// error, just nothing to do.
///
/// The server attacks with what it has in the bot's hand, so the selected
/// slot goes ahead ([`name_before_an_action`]). How hard it hits is another
/// matter: for one selected right before, a server counts the new item's
/// damage and its charge only from its next tick on, whoever attacks (measured
/// on vanilla and Paper 26.4.1).
///
/// # Errors
/// [`SessionError::NotInWorld`] if the bot or its connection is gone, or
/// the server doesn't have it in the game state.
pub(crate) fn attack(world: &mut World, bot: Entity) -> Result<(), SessionError> {
    let target = world
        .get::<HitResultComponent>(bot)
        .ok_or(SessionError::NotInWorld)?
        .as_entity_hit_result()
        .map(|hit| hit.entity);
    let Some(target) = target else {
        debug!("nothing to attack within reach");
        return Ok(());
    };
    let entity_id = world
        .get::<EntityIdIndex>(bot)
        .ok_or(SessionError::NotInWorld)?
        .get_by_ecs_entity(target);
    let Some(entity_id) = entity_id else {
        debug!("the target has no server-side ID yet");
        return Ok(());
    };
    let packet = attack_packet(
        ServerboundGamePacket::Attack(ServerboundAttack { entity_id }).id(),
        entity_id.0,
    );
    name_before_an_action(world, bot);
    write_raw(world, bot, &packet, "attack")?;
    // What azalea's own attack does besides the packet.
    swing(world, bot)?;
    if let Some(mut ticks) = world.get_mut::<TicksSinceLastAttack>(bot) {
        **ticks = 0;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use azalea::InGameState;
    use azalea::core::entity_id::MinecraftEntityId;
    use azalea::protocol::packets::ConnectionProtocol;
    use azalea::protocol::packets::game::ServerboundPunch;
    use azalea::protocol::write::serialize_packet;
    use fleet_core::mode::HotbarSlot;
    use rstest::rstest;

    use crate::testing::Wire;

    const fn dir(yaw: f32, pitch: f32) -> Direction {
        Direction { yaw, pitch }
    }

    #[rstest]
    #[case::plain(dir(10.0, 5.0), dir(20.0, -15.0), dir(30.0, -10.0))]
    #[case::yaw_wraps_past_180(dir(170.0, 0.0), dir(20.0, 0.0), dir(-170.0, 0.0))]
    #[case::yaw_wraps_past_minus_180(dir(-170.0, 0.0), dir(-20.0, 0.0), dir(170.0, 0.0))]
    #[case::yaw_180_is_minus_180(dir(179.5, 0.0), dir(0.5, 0.0), dir(-180.0, 0.0))]
    #[case::a_full_turn_ends_where_it_started(dir(45.0, 0.0), dir(360.0, 0.0), dir(45.0, 0.0))]
    #[case::many_turns(dir(0.0, 0.0), dir(-1090.0, 0.0), dir(-10.0, 0.0))]
    #[case::pitch_clamps_down(dir(0.0, 80.0), dir(0.0, 30.0), dir(0.0, 90.0))]
    #[case::pitch_clamps_up(dir(0.0, -80.0), dir(0.0, -30.0), dir(0.0, -90.0))]
    fn a_turn_wraps_the_yaw_and_clamps_the_pitch(
        #[case] current: Direction,
        #[case] delta: Direction,
        #[case] expected: Direction,
    ) {
        assert_eq!(turned(current, delta), expected);
    }

    #[rstest]
    #[case::look_nan_yaw(GameAction::Look { yaw: f32::NAN, pitch: 0.0 })]
    #[case::look_infinite_pitch(GameAction::Look { yaw: 0.0, pitch: f32::INFINITY })]
    #[case::turn_nan_pitch(GameAction::Turn { yaw: 0.0, pitch: f32::NAN })]
    #[case::turn_infinite_yaw(GameAction::Turn { yaw: f32::NEG_INFINITY, pitch: 0.0 })]
    fn a_non_finite_angle_is_found(#[case] action: GameAction) {
        assert!(!has_finite_angles(&action));
    }

    #[rstest]
    #[case::look(GameAction::Look { yaw: -180.0, pitch: 90.0 })]
    #[case::turn(GameAction::Turn { yaw: 1000.0, pitch: -1000.0 })]
    #[case::jump(GameAction::Jump)]
    #[case::sneak(GameAction::Sneak { on: true })]
    #[case::swing(GameAction::SwingArm)]
    #[case::use_item(GameAction::UseItem)]
    #[case::hold_use(GameAction::HoldUse { on: true })]
    #[case::attack(GameAction::AttackFacingEntity)]
    #[case::hotbar(GameAction::SelectHotbarSlot { slot: HotbarSlot::LAST })]
    fn finite_and_angle_free_actions_pass(#[case] action: GameAction) {
        assert!(has_finite_angles(&action));
    }

    /// A player action's body as azalea writes it: no packet ID.
    fn body_of(action: ServerboundPlayerAction) -> Vec<u8> {
        let mut body = Vec::new();
        ServerboundGamePacket::PlayerAction(action)
            .write(Ctx::default(), &mut body)
            .unwrap();
        body
    }

    #[test]
    fn the_release_packet_is_what_the_vanilla_client_sends() {
        let body = body_of(release_use_item_packet());

        // The action as a VarInt (6 is 26.4's `RELEASE_USE_ITEM`; 26.1's was
        // 5), the block as a packed long, the face (0 is down) and the
        // sequence number as a VarInt. Re-checked at every azalea bump
        // (ADR-0003).
        assert_eq!(body, [6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    }

    /// The player actions azalea writes, for its mining and for fleet-mc's
    /// keys that only tap, carry 26.4's numbers (vanilla's order: start 0,
    /// change direction 1, abort 2, stop 3, drop all 4, drop 5, release 6,
    /// cancel the use 7, swap 8, stab 9). Re-checked at every azalea bump
    /// (ADR-0003).
    #[rstest]
    #[case::start(PlayerAction::StartDestroyBlock, 0)]
    #[case::abort(PlayerAction::AbortDestroyBlock, 2)]
    #[case::stop(PlayerAction::StopDestroyBlock, 3)]
    #[case::drop_all(PlayerAction::DropAllItems, 4)]
    #[case::drop(PlayerAction::DropItem, 5)]
    #[case::release(PlayerAction::ReleaseUseItem, 6)]
    fn azaleas_player_actions_carry_26_4s_numbers(
        #[case] action: PlayerAction,
        #[case] number: u8,
    ) {
        let body = body_of(ServerboundPlayerAction {
            action,
            pos: BlockPos::default(),
            direction: Face::Down,
            seq: 0,
        });

        assert_eq!(body, [number, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    }

    // --- The swap, written by fleet-mc (P17.11) ---

    /// azalea's packet ID of a player action, which the swap shares.
    const PLAYER_ACTION: u8 = 41;

    /// The swap key's packet as a vanilla 26.4 client sends it: a player
    /// action with 8 (`SWAP_ITEM_WITH_OFFHAND`), the origin as the block,
    /// `Down` as the face and 0 as the sequence number.
    #[test]
    fn the_swap_packet_is_what_the_vanilla_client_sends() {
        assert_eq!(
            swap_hands_packet(),
            [PLAYER_ACTION, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
        );
    }

    /// fleet-mc's swap is azalea's own player action, the packet ID and every
    /// field the same, but for the action's number.
    #[test]
    fn the_swap_packet_is_azaleas_player_action_but_for_its_number() {
        let azaleas = serialize_packet(
            Ctx::default(),
            &ServerboundGamePacket::PlayerAction(blockless_action(
                PlayerAction::SwapItemWithOffhand,
            )),
        )
        .unwrap();
        let ours = swap_hands_packet();

        assert_eq!(azaleas.len(), ours.len());
        let differ: Vec<usize> = (0..ours.len())
            .filter(|&at| azaleas[at] != ours[at])
            .collect();
        assert_eq!(differ, [1], "only the action's number differs");
    }

    /// The guard: azalea 0.17.0 writes its swap as 7, which a 26.4 server
    /// reads as `CANCEL_USE_ITEM`. Once azalea writes 26.4's number, this
    /// fails, and fleet-mc's own swap packet can go.
    #[test]
    fn azaleas_own_swap_still_has_the_number_of_cancel_the_use() {
        let body = body_of(blockless_action(PlayerAction::SwapItemWithOffhand));

        assert_eq!(
            body.first(),
            Some(&7),
            "azalea's SwapItemWithOffhand no longer writes 7 (26.4's CANCEL_USE_ITEM): if it writes 8 now, fleet-mc's own swap packet (`actions::swap_hands_packet`) can go, and the swap key can send azalea's packet again (P17.11)"
        );
    }

    #[test]
    fn the_swap_is_written_at_once_on_the_bots_connection() {
        let (mut world, bot) = world_with_a_bot();
        let mut wire = Wire::connect(&mut world, bot);
        world.entity_mut(bot).insert(InGameState);

        assert_eq!(swap_hands(&mut world, bot), Ok(()));

        assert_eq!(wire.written(&mut world, bot), [swap_hands_packet()]);
    }

    /// While the server has the bot in the configuration state (after a
    /// login, or when it sends the bot back there), a game packet gets the
    /// bot kicked. azalea's own sending waits for `InGameState`, and so do
    /// the packets fleet-mc writes itself (P17.15).
    #[test]
    fn a_swap_outside_the_game_state_is_not_in_world_and_writes_nothing() {
        let (mut world, bot) = world_with_a_bot();
        let mut wire = Wire::connect(&mut world, bot);

        assert_eq!(swap_hands(&mut world, bot), Err(SessionError::NotInWorld));

        assert_eq!(wire.written(&mut world, bot), Vec::<Vec<u8>>::new());
    }

    /// The release's bytes, as azalea encodes them.
    fn release_bytes() -> Vec<u8> {
        serialize_packet(
            Ctx::default(),
            &ServerboundGamePacket::PlayerAction(release_use_item_packet()),
        )
        .unwrap()
        .into_vec()
    }

    #[test]
    fn a_release_cancels_a_queued_use_and_is_written_at_once() {
        let (mut world, bot) = world_with_a_bot();
        let mut wire = Wire::connect(&mut world, bot);
        world.entity_mut(bot).insert(InGameState);
        queue_use(&mut world, bot).unwrap();

        assert_eq!(release_use(&mut world, bot), Ok(()));

        assert!(world.get::<StartUseItemQueued>(bot).is_none());
        assert_eq!(wire.written(&mut world, bot), [release_bytes()]);
    }

    /// The release outside the game state writes nothing either; the use
    /// it would have ended is still cancelled.
    #[test]
    fn a_release_outside_the_game_state_is_not_in_world_and_writes_nothing() {
        let (mut world, bot) = world_with_a_bot();
        let mut wire = Wire::connect(&mut world, bot);
        queue_use(&mut world, bot).unwrap();

        assert_eq!(release_use(&mut world, bot), Err(SessionError::NotInWorld));

        assert!(world.get::<StartUseItemQueued>(bot).is_none());
        assert_eq!(wire.written(&mut world, bot), Vec::<Vec<u8>>::new());
    }

    #[test]
    fn a_release_without_a_connection_is_not_in_world() {
        let (mut world, bot) = world_with_a_bot();
        world.entity_mut(bot).insert(InGameState);

        assert_eq!(release_use(&mut world, bot), Err(SessionError::NotInWorld));
    }

    #[test]
    fn a_swap_without_a_connection_is_not_in_world() {
        let (mut world, bot) = world_with_a_bot();
        world.entity_mut(bot).insert(InGameState);
        let none = swap_hands(&mut world, bot);
        world
            .entity_mut(bot)
            .insert(RawConnection::new_networkless(ConnectionProtocol::Game));

        let networkless = swap_hands(&mut world, bot);

        assert_eq!(none, Err(SessionError::NotInWorld));
        assert_eq!(networkless, Err(SessionError::NotInWorld));
    }

    #[test]
    fn a_swap_on_a_closed_connection_is_not_in_world() {
        let (mut world, bot) = world_with_a_bot();
        let mut wire = Wire::connect(&mut world, bot);
        world.entity_mut(bot).insert(InGameState);
        wire.cut();
        // The writer task takes the next packet, fails to write it and ends.
        let _ = swap_hands(&mut world, bot);
        let until = std::time::Instant::now() + core::time::Duration::from_secs(5);
        while world
            .get_mut::<RawConnection>(bot)
            .unwrap()
            .net_conn()
            .unwrap()
            .poll_writer()
            .is_none()
        {
            assert!(
                std::time::Instant::now() < until,
                "azalea's writer task didn't end"
            );
            std::thread::yield_now();
        }

        assert_eq!(swap_hands(&mut world, bot), Err(SessionError::NotInWorld));
    }

    #[test]
    fn a_swap_by_a_bot_that_is_gone_is_not_in_world() {
        let (mut world, bot) = world_with_a_bot();
        world.despawn(bot);

        assert_eq!(swap_hands(&mut world, bot), Err(SessionError::NotInWorld));
    }

    /// A World with one entity, the bot.
    fn world_with_a_bot() -> (World, Entity) {
        let mut world = World::new();
        let bot = world.spawn_empty().id();
        (world, bot)
    }

    #[test]
    fn queuing_a_use_queues_a_main_hand_right_click() {
        let (mut world, bot) = world_with_a_bot();

        assert_eq!(queue_use(&mut world, bot), Ok(()));

        let queued = world.get::<StartUseItemQueued>(bot).unwrap();
        assert_eq!(queued.hand, InteractionHand::MainHand);
        assert_eq!(queued.force_block, None);
    }

    #[test]
    fn cancelling_removes_a_queued_use() {
        let (mut world, bot) = world_with_a_bot();
        world.entity_mut(bot).insert(StartUseItemQueued {
            hand: InteractionHand::MainHand,
            force_block: None,
        });

        assert_eq!(cancel_queued_use(&mut world, bot), Ok(()));

        assert!(world.get::<StartUseItemQueued>(bot).is_none());
    }

    #[test]
    fn cancelling_with_nothing_queued_is_fine() {
        let (mut world, bot) = world_with_a_bot();

        assert_eq!(cancel_queued_use(&mut world, bot), Ok(()));

        assert!(world.get::<StartUseItemQueued>(bot).is_none());
    }

    #[test]
    fn a_bot_whose_entity_is_gone_is_not_in_world() {
        let (mut world, bot) = world_with_a_bot();
        world.despawn(bot);

        assert_eq!(queue_use(&mut world, bot), Err(SessionError::NotInWorld));
        assert_eq!(
            cancel_queued_use(&mut world, bot),
            Err(SessionError::NotInWorld)
        );
    }

    #[rstest]
    #[case::zero(0x10, 0, &[0x10, 0x00])]
    #[case::one_byte_max(0x10, 127, &[0x10, 0x7f])]
    #[case::two_bytes(0x10, 128, &[0x10, 0x80, 0x01])]
    #[case::large(0x10, 300_000, &[0x10, 0xe0, 0xa7, 0x12])]
    #[case::negative_is_five_bytes(0x10, -1, &[0x10, 0xff, 0xff, 0xff, 0xff, 0x0f])]
    #[case::the_smallest(0x10, i32::MIN, &[0x10, 0x80, 0x80, 0x80, 0x80, 0x08])]
    #[case::the_largest(0x10, i32::MAX, &[0x10, 0xff, 0xff, 0xff, 0xff, 0x07])]
    #[case::two_byte_packet_id(300, 1, &[0xac, 0x02, 0x01])]
    fn the_attack_packet_is_two_var_ints(
        #[case] packet_id: u32,
        #[case] entity_id: i32,
        #[case] expected: &[u8],
    ) {
        assert_eq!(attack_packet(packet_id, entity_id), expected);
    }

    /// fleet-mc keeps its own attack packet in this bump (ADR-0055, Z5), and
    /// azalea 0.17.0's `ServerboundAttack` writes the same bytes now: its
    /// entity ID is a `VarInt` too. Re-checked at every azalea bump.
    #[rstest]
    #[case::zero(0)]
    #[case::one(1)]
    #[case::one_byte_max(127)]
    #[case::two_bytes(128)]
    #[case::large(300_000)]
    #[case::minus_one(-1)]
    #[case::the_smallest(i32::MIN)]
    #[case::the_largest(i32::MAX)]
    fn azaleas_attack_packet_is_the_same_bytes_as_fleet_mcs(#[case] entity_id: i32) {
        let packet = ServerboundGamePacket::Attack(ServerboundAttack {
            entity_id: MinecraftEntityId(entity_id),
        });

        let azaleas = serialize_packet(Ctx::default(), &packet).unwrap();

        assert_eq!(*azaleas, *attack_packet(packet.id(), entity_id));
    }

    /// 26.4 has no serverbound swing: a swing, an attack's swing and a left
    /// click on air are a `ServerboundPunch`, which is its packet ID (46)
    /// alone. Re-checked at every azalea bump.
    #[test]
    fn the_punch_is_its_packet_id_alone() {
        let punch = serialize_packet(
            Ctx::default(),
            &ServerboundGamePacket::Punch(ServerboundPunch),
        )
        .unwrap();

        assert_eq!(*punch, [0x2e]);
    }

    /// An App without azalea's chat sends nothing, and says so.
    #[test]
    fn chat_without_azaleas_chat_is_not_in_world() {
        let mut app = azalea::app::App::new();
        let bot = app.world_mut().spawn(InGameState).id();
        let (ecs, _start, _exit) = azalea::start_ecs_runner(app.main_mut());
        let client = Client::new(bot, ecs);

        let sent = chat(&client, "hello there", Turn::FIRST, || Ok::<(), ()>(()));

        assert!(matches!(sent, Err(SessionError::NotInWorld)), "{sent:?}");
    }
}
