//! A chat line and the hotbar slot in the bot's hand, in the order they were
//! asked for (Plan.md P18.36; ADR-0065's amendment of 2026-12-27).
//!
//! **A command is run with the item the server has in the bot's hand** when it
//! runs it: `/ah sell` lists it. And the order the bot wrote its packets in
//! says nothing about a command: a server takes it on another way than the
//! packets around it. A command overtook the slot's name in front of it, and
//! the slot's name behind a command overtook that (measured 2026-12-27 on
//! vanilla and Paper 26.4.1, `slot_and_line` in the slow suite). What does say
//! it is the reply to a statistics request: the server answers in order, so it
//! has read whatever went out before the request ([`Word`]).
//!
//! - **A line behind a selection** ([`hand_for_a_line`]) goes out once the
//!   server has said that it read the slot's name. If it doesn't say so in
//!   time, or it has the bot hold another slot, the line isn't sent: nobody
//!   knows what it would do.
//! - **A selection behind a line** ([`unread_line`]) goes out once the server
//!   has said that it read the line, or after the same wait. The reply says
//!   that the command is in the server's hands, not that it ran. It runs it in
//!   the same go, and the slot's name comes a whole round trip later.
//!
//! **Only what the fleet selected in this world counts** ([`Hand::chosen`]).
//! For a bot that selected nothing, no line waits for a slot, and none asks for
//! a reply: a lobby that answers nothing still takes a login.

use core::time::Duration;

use azalea::ecs::entity::Entity;
use azalea::ecs::world::World;
use azalea::entity::inventory::Inventory;
use azalea::packet::game::SendGamePacketEvent;
use fleet_core::mode::HotbarSlot;
use fleet_core::script::menu::{ClickResult, Word};
use tokio::sync::watch;

use super::{Menus, hand, send};

/// For how many game ticks after a selection a line is meant for that slot,
/// and none other: 2 s. A plugin may take a selection back, and the server
/// then names the old slot again. By the end of this a script has seen which
/// slot it has, and a line it sends is meant for that one. A server that reads
/// the selection later than this takes it back while the line waits for its
/// word, and the line knows by then which slot it's meant for.
const FRESH_TICKS: u8 = 40;

/// What the bot's lines and its hand have to do with each other.
#[derive(Debug, Default)]
pub(super) struct Hand {
    /// The slot the fleet selected last in this world, if it selected any.
    chosen: Option<Chosen>,
    /// When the last line went out, by [`Menus`]' clock.
    line: Option<Duration>,
}

/// A slot the fleet selected.
#[derive(Debug, Clone, Copy)]
struct Chosen {
    slot: HotbarSlot,
    /// How many game ticks are left in which a line is meant for it alone.
    fresh: u8,
}

impl Hand {
    /// The bot enters a world, or the server configures it anew: what was
    /// selected before is over.
    pub(super) fn entered_a_world(&mut self) {
        *self = Self::default();
    }

    /// A game tick passed.
    pub(super) const fn tick(&mut self) {
        if let Some(chosen) = &mut self.chosen {
            chosen.fresh = chosen.fresh.saturating_sub(1);
        }
    }
}

impl Menus {
    /// The bot names `slot` to the server, whoever selected it. One the server
    /// has by its own last word is no news, unless a name before it may still
    /// be on its way.
    pub(super) fn slot_named(&mut self, slot: u16) {
        if self.gate.is_unread(Word::Slot) || !self.own.is_held(slot) {
            self.gate.said(Word::Slot);
        }
        self.own.held_named(slot);
    }

    /// The server answered a statistics request, with the bot `alive` or dead:
    /// the fate of a click, if it was a click's.
    ///
    /// Paper takes no slot's name from a dead player, and says nothing of it
    /// (`handleSetCarriedItem` at 26.4.1). So a name it answered behind while
    /// the bot was dead says nothing: nobody knows the server's slot any more,
    /// and the bot names its own again.
    pub(super) fn answered(&mut self, alive: bool) -> Option<ClickResult> {
        let was_unread = self.gate.is_unread(Word::Slot);
        let result = self.gate.barrier_answered();
        if was_unread && !alive && !self.gate.is_unread(Word::Slot) {
            self.own.held_unknown();
        }
        result
    }

    /// A chat line or a command of the bot's goes out.
    pub(super) fn line_sent(&mut self) {
        self.gate.said(Word::Line);
        self.hand.line = Some(self.clock.elapsed());
    }
}

/// What the server runs a line with that goes out now.
#[derive(Debug)]
pub(crate) enum HandForALine {
    /// The slot the bot has selected, for all the server says; `None` where
    /// the fleet selected none in this world, and it's nobody's question.
    Sure(Option<HotbarSlot>),
    /// Nobody knows yet: the server hasn't said that it read this slot's name.
    /// It was asked, and the receiver hears of its next reply.
    Unread(HotbarSlot, watch::Receiver<()>),
    /// Another slot than the line is meant for.
    Another,
}

/// What the server would run a line of `bot`'s with, on the host thread: the
/// slot's name goes out if it hasn't yet, and as long as the server hasn't
/// said that it read it, one more statistics request behind it.
///
/// `meant` is the slot the line already waited behind. If the bot holds
/// another one by now, or is in another world, the line is too late.
///
/// One request more each time a line asks: a reply that got lost leaves every
/// later one a request behind (Plan.md P18.37), and no wait makes up for it.
pub(crate) fn hand_for_a_line(
    world: &mut World,
    bot: Entity,
    meant: Option<HotbarSlot>,
) -> HandForALine {
    let chosen = world.get::<Menus>(bot).and_then(|menus| menus.hand.chosen);
    let Some(chosen) = chosen else {
        return if meant.is_none() {
            HandForALine::Sure(None)
        } else {
            HandForALine::Another
        };
    };
    let selected = selected(world, bot);
    let wanted = meant.or_else(|| (chosen.fresh > 0).then_some(chosen.slot));
    let Some(selected) = selected.filter(|selected| wanted.is_none_or(|slot| slot == *selected))
    else {
        return HandForALine::Another;
    };
    hand::name_for_a_line(world, bot);
    match ask_while_unread(world, bot, Word::Slot) {
        Some(reply) => HandForALine::Unread(selected, reply),
        None => HandForALine::Sure(Some(selected)),
    }
}

/// Whether a line of `bot`'s went out less than `within` ago that the server
/// may not have read yet, so that the name of `slot` could overtake it: then
/// the server was asked, and the receiver hears of its next reply. A slot the
/// server has already goes out in no packet, so it overtakes nothing.
pub(crate) fn unread_line(
    world: &mut World,
    bot: Entity,
    slot: HotbarSlot,
    within: Duration,
) -> Option<watch::Receiver<()>> {
    let menus = world.get::<Menus>(bot)?;
    let held = menus.own.is_held(slot.get()) && !menus.gate.is_unread(Word::Slot);
    if held && selected(world, bot) == Some(slot) {
        return None;
    }
    let age = (menus.clock.elapsed()).saturating_sub(menus.hand.line?);
    (age < within).then_some(())?;
    ask_while_unread(world, bot, Word::Line)
}

/// Notes that the fleet selected `slot` for `bot`.
pub(crate) fn selected_by_the_fleet(world: &mut World, bot: Entity, slot: HotbarSlot) {
    if let Some(mut menus) = world.get_mut::<Menus>(bot) {
        menus.hand.chosen = Some(Chosen {
            slot,
            fresh: FRESH_TICKS,
        });
    }
}

/// If the server may not have read what the bot `said`, asks for its word that
/// it has. The receiver hears of the next reply, from now on.
fn ask_while_unread(world: &mut World, bot: Entity, said: Word) -> Option<watch::Receiver<()>> {
    let mut menus = world.get_mut::<Menus>(bot)?;
    if !menus.gate.is_unread(said) {
        return None;
    }
    let reply = menus.replies.subscribe();
    if menus.gate.ask() {
        world.trigger(SendGamePacketEvent::new(bot, send::barrier()));
    }
    Some(reply)
}

/// The hotbar slot `bot` has selected, as azalea has it.
fn selected(world: &World, bot: Entity) -> Option<HotbarSlot> {
    let inventory = world.get::<Inventory>(bot)?;
    HotbarSlot::try_from(inventory.selected_hotbar_slot).ok()
}
