//! A bot's live facts, read on the session's host thread (Plan.md P18.7;
//! ADR-0063): what a page of the app shows of a bot while someone looks.
//!
//! **A look is cheap:** only the parts that were asked for, 41 slots at most,
//! and none of what a script's snapshot reads around the bot
//! (`script::observe`: 729 blocks and every entity nearby). It runs up to
//! some times a second for each watched bot.
//!
//! **What isn't known is absent, never a number that looks real:**
//!
//! - **Health, its maximum and food** are the server's words ([`Told`]).
//!   azalea starts a bot with 1 health and 20 food, starts its health again
//!   at each world, and keeps no maximum at all, so none of that is read.
//! - **The place** is known from the server's teleport into the world on
//!   ([`Placement`]), as a script's snapshot is.
//! - **The slots** are read where the server last told each
//!   (`menu::own_slots`): with a container open, window 0 is stale.
//! - **From a configuration's start to the next server's word** nothing is:
//!   a proxy that moves the bot has its connection configured anew, and
//!   azalea puts it back into the game, with its defaults, before that
//!   server has said anything. So what the last one said ends at the start.
//! - **What a packet azalea couldn't read may have changed** isn't known
//!   either (ADR-0062), and such a packet says only its name ([`Told::lost`]).
//!
//! Every value a server chose that no bot can have (a health that is no
//! number, 21 food, a maximum of 0) is left out by itself.

use core::iter::Peekable;

use azalea::InGameState;
use azalea::app::{App, Plugin, Update};
// The `Component` derive names its crate as `bevy_ecs`, which fleet-mc only
// has through azalea.
use azalea::core::attribute_modifier_operation::AttributeModifierOperation;
use azalea::core::entity_id::MinecraftEntityId;
use azalea::ecs as bevy_ecs;
use azalea::ecs::component::Component;
use azalea::ecs::entity::Entity;
use azalea::ecs::lifecycle::Add;
use azalea::ecs::message::MessageReader;
use azalea::ecs::observer::On;
use azalea::ecs::query::With;
use azalea::ecs::system::{Commands, Query, Res};
use azalea::ecs::world::World;
use azalea::entity::{LocalEntity, LookDirection, Position};
use azalea::packet::game::ReceiveGamePacketEvent;
use azalea::protocol::packets::game::c_update_attributes::AttributeSnapshot;
use azalea::protocol::packets::game::{ClientboundGamePacket, ClientboundSetHealth};
use azalea::registry::builtin::Attribute;
use azalea::world::WorldName;
use fleet_core::live::{Food, Health, LiveFacts, LivePart, LiveParts, MaxHealth, Place, Vitals};

use crate::script::{Arriving, Placement, feet, identifier};
use crate::unread::Unread;

/// A player's maximum health where nothing changed it.
const PLAYERS_MAX_HEALTH: f64 = 20.0;
/// The bit of a respawn's `data_to_keep` that keeps every attribute as it
/// was; without it only their bases stay.
const KEEPS_ATTRIBUTES: u8 = 1;

/// On the bot: its health, the most of it and its food, as the server said
/// them since the bot entered its world. A server that configures the bot
/// anew ends what was said, as a login does.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct Told {
    health: Option<Health>,
    food: Option<Food>,
    /// The maximum's base and what its modifiers make of it, as the server
    /// last said them, or a player's; `None` if nobody knows what it said.
    base: Option<f64>,
    most: Option<f64>,
    /// Whether the server spoke of the bot's attributes since it entered its
    /// world. **It names an attribute only if it isn't at its default,** so
    /// from then on a maximum it left out is a player's 20, or the base a
    /// respawn kept. Measured on vanilla and Paper 26.4.1: a bot of ten
    /// hearts never hears of its maximum.
    attributes: bool,
    /// Whether a packet that may have moved the bot couldn't be read since it
    /// entered its world: azalea has it where it was before. A later teleport
    /// may count from where it is, so only another world ends this.
    moved_unread: bool,
}

/// Whether the packet `name`, `None` for one nobody could name, may have moved the bot: then
/// nobody knows where it is until it comes into another world.
pub(crate) fn may_have_moved(name: Option<&str>) -> bool {
    matches!(
        name,
        None | Some("login" | "start_configuration" | "respawn" | "player_position")
    )
}

impl Default for Told {
    fn default() -> Self {
        Self {
            health: None,
            food: None,
            base: Some(PLAYERS_MAX_HEALTH),
            most: Some(PLAYERS_MAX_HEALTH),
            attributes: false,
            moved_unread: false,
        }
    }
}

impl Told {
    /// A respawn, or another world of the same server: the health and the
    /// food are told again, and the attributes stay as a vanilla client keeps
    /// them. A server that doesn't have it keep them makes the player anew
    /// and tells them.
    fn respawned(&mut self, data_to_keep: u8) {
        self.health = None;
        self.food = None;
        self.moved_unread = false;
        if data_to_keep & KEEPS_ATTRIBUTES == 0 {
            self.most = self.base;
            self.attributes = false;
        }
    }

    /// The server sent the packet `name`, and azalea couldn't read it: what
    /// it may have said isn't known, nor what was known before it.
    fn lost(&mut self, name: Option<&str>) {
        match name {
            Some("set_health") => {
                self.health = None;
                self.food = None;
            }
            // Of any entity, so of the bot too.
            Some("update_attributes") => {
                self.base = None;
                self.most = None;
            }
            Some("login" | "start_configuration") => *self = Self::default(),
            // Whether it kept the maximum's modifiers, nobody knows. A
            // maximum without any is the same either way.
            Some("respawn") => {
                self.respawned(KEEPS_ATTRIBUTES);
                self.attributes = false;
                self.most = (self.most.zip(self.base))
                    .and_then(|(most, base)| most.total_cmp(&base).is_eq().then_some(most));
            }
            // Any of them.
            None => {
                *self = Self {
                    base: None,
                    most: None,
                    ..Self::default()
                };
            }
            Some(_) => {}
        }
        self.moved_unread |= may_have_moved(name);
    }

    fn told_health(&mut self, told: &ClientboundSetHealth) {
        self.health = Health::try_new(told.health).ok();
        self.food = u8::try_from(told.food)
            .ok()
            .and_then(|food| Food::try_new(food).ok());
    }

    fn told_attributes(&mut self, values: &[AttributeSnapshot]) {
        self.attributes = true;
        for value in values {
            if value.attribute == Attribute::MaxHealth {
                self.base = Some(value.base);
                self.most = Some(with_modifiers(value));
            }
        }
    }

    /// The vitals, or `None` while nothing of them is known.
    fn vitals(&self) -> Option<Vitals> {
        let vitals = Vitals {
            health: self.health,
            max_health: (self.most.filter(|_| self.attributes))
                .and_then(|most| MaxHealth::try_new(rounded(most)).ok()),
            food: self.food,
        };
        (vitals != Vitals::default()).then_some(vitals)
    }
}

/// What an attribute's modifiers make of its base, as vanilla reckons it:
/// first what's added, then the multiples of the base with it, then each
/// multiple of the whole.
fn with_modifiers(told: &AttributeSnapshot) -> f64 {
    let amounts = |operation: AttributeModifierOperation| {
        told.modifiers
            .iter()
            .filter(move |modifier| modifier.operation == operation)
            .map(|modifier| modifier.amount)
    };
    let base = told.base + amounts(AttributeModifierOperation::AddValue).sum::<f64>();
    let multiples = amounts(AttributeModifierOperation::AddMultipliedBase).sum::<f64>();
    amounts(AttributeModifierOperation::AddMultipliedTotal)
        .fold(base + base * multiples, |whole, amount| {
            whole * (1.0 + amount)
        })
}

/// The `f32` closest to `value`; infinite if it's larger than any.
fn rounded(value: f64) -> f32 {
    // Rust converts between the two only with `as`; the shortest text that
    // names an `f64` is read as the `f32` closest to it.
    format!("{value:e}").parse().unwrap_or(f32::NAN)
}

/// Keeps what the server says of the bot's health and its maximum; see the
/// [module docs](self).
pub(crate) struct LivePlugin;

impl Plugin for LivePlugin {
    fn build(&self, app: &mut App) {
        // azalea registers the message too; registering it again is a
        // no-op, and it lets the plugin work on its own.
        app.add_message::<ReceiveGamePacketEvent>()
            .init_resource::<Unread>()
            .add_observer(|spawned: On<Add<LocalEntity>>, mut commands: Commands| {
                commands.entity(spawned.entity).insert(Told::default());
            })
            .add_systems(Update, read_packets);
    }
}

/// The packets that say what [`Told`] keeps, or end it, by azalea's names.
const TELLS: [&str; 6] = [
    "login",
    "respawn",
    "start_configuration",
    "set_health",
    "update_attributes",
    "player_position",
];

/// Whether the place of an unread packet with this name matters among the
/// packets that were read; one without a name may have been any of them.
pub(crate) fn placed(name: Option<&str>) -> bool {
    name.is_none_or(|name| TELLS.contains(&name))
}

/// What [`read_packets`] reads and writes of a bot.
type Bots = (&'static mut Told, Option<&'static MinecraftEntityId>);

/// Reads the frame's packets for the bot's vitals, in the order they came,
/// and in their places among them the ones azalea couldn't read
/// ([`Unread`]), which are its one bot's.
fn read_packets(
    mut packets: MessageReader<ReceiveGamePacketEvent>,
    unread: Res<Unread>,
    mut bots: Query<Bots, With<LocalEntity>>,
) {
    let mut lost = unread.into_inner().places().peekable();
    for (before, received) in packets.read().enumerate() {
        read_lost(&mut lost, before, &mut bots);
        let Ok((mut told, id)) = bots.get_mut(received.entity) else {
            continue;
        };
        match &*received.packet {
            ClientboundGamePacket::Login(_) | ClientboundGamePacket::StartConfiguration(_) => {
                *told = Told::default();
            }
            ClientboundGamePacket::Respawn(respawn) => told.respawned(respawn.data_to_keep),
            ClientboundGamePacket::SetHealth(health) => told.told_health(health),
            ClientboundGamePacket::UpdateAttributes(attributes)
                if id == Some(&attributes.entity_id) =>
            {
                told.told_attributes(&attributes.values);
            }
            _ => {}
        }
    }
    read_lost(&mut lost, usize::MAX, &mut bots);
}

/// The packets azalea couldn't read that came before the frame's game packet
/// `until`.
fn read_lost<'a>(
    lost: &mut Peekable<impl Iterator<Item = (usize, Option<&'a str>)>>,
    until: usize,
    bots: &mut Query<Bots, With<LocalEntity>>,
) {
    while let Some((_, name)) = lost.next_if(|(before, _)| *before <= until) {
        for (mut told, _) in &mut *bots {
            told.lost(name);
        }
    }
}

/// What is known of `parts` of `bot` right now. A bot that isn't in a world
/// knows nothing.
#[must_use]
pub(crate) fn read(world: &World, bot: Entity, parts: LiveParts) -> LiveFacts {
    let mut facts = LiveFacts::new();
    // While the server configures the bot anew it's in no world.
    if world.get::<InGameState>(bot).is_none() {
        return facts;
    }
    if parts.contains(LivePart::Vitals)
        && let Some(vitals) = world.get::<Told>(bot).and_then(Told::vitals)
    {
        facts = facts.with_vitals(vitals);
    }
    if parts.contains(LivePart::Place)
        && let Some(place) = place(world, bot)
    {
        facts = facts.with_place(place);
    }
    if parts.contains(LivePart::Inventory)
        && let Some(known) = crate::menu::own_slots(world, bot)
    {
        facts = facts.with_known_slots(known.held, known.slots);
    }
    facts
}

/// Where the bot is and where it looks, once the server has placed it.
fn place(world: &World, bot: Entity) -> Option<Place> {
    let (position, look) = standing(world, bot)?;
    let dimension = identifier(&world.get::<WorldName>(bot)?.to_string());
    Place::try_new(position, look.y_rot(), look.x_rot(), dimension).ok()
}

/// The bot's feet and its look, while they're known: once the server has placed it in a world,
/// and as long as nobody missed a word about that.
pub(crate) fn standing(
    world: &World,
    bot: Entity,
) -> Option<(fleet_core::script::Position, LookDirection)> {
    // While the server configures the bot anew it's in no world.
    world.get::<InGameState>(bot)?;
    if world.get::<Placement>(bot)?.arriving != Arriving::Placed
        || world.get::<Told>(bot)?.moved_unread
    {
        return None;
    }
    let position = feet(world.get::<Position>(bot)?)?;
    Some((position, *world.get::<LookDirection>(bot)?))
}

#[cfg(test)]
mod tests;
