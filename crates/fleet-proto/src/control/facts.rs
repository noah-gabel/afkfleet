//! A bot's live facts on the wire (Plan.md P18.7; ADR-0063): the server's
//! [`WatchFacts`] and the agent's [`BotFacts`].
//!
//! - **What crosses is fleet-core's [`LiveUpdate`]:** the value each changed
//!   thing has now, and the parts that are no longer known. So an agent may
//!   merge two messages that wait into one, never drop one, and the server
//!   can hand a viewer who joins later the whole of what it was told.
//! - **Reading rebuilds it through fleet-core's constructors:** health and
//!   food within their ranges, a position and a look that are numbers, a slot
//!   that is one of the bot's own, an item's texts cleaned and bounded as
//!   fleet-core bounds them. A slot given twice, a part given twice, a slot
//!   that isn't known and holds something, a maximum health or durability of 0
//!   and a value outside its range are refused: an agent sends only what
//!   fleet-core made.
//! - **Only for an agent whose hello names a [`FACTS_LEVEL`]:** an older one
//!   ends its stream at a message it can't read, so the server never sends it
//!   a [`WatchFacts`].
//!
//! # The watch (ADR-0063, F8)
//! - **The first [`BotFacts`] after every [`WatchFacts`], the same watch
//!   again included, tells every watched part whole**
//!   ([`LiveFacts::whole`](fleet_core::live::LiveFacts::whole)): the vitals as
//!   they are; the place; the inventory's held slot and all 41 slots, each as
//!   an item, as empty or as not known. `forgotten` names a watched part
//!   instead when nothing of it is known. It forgets nothing that it then
//!   tells. It is sent even when nothing is known. One that is too heavy is
//!   split as any other. A [`WatchFacts`] of no part is answered with nothing.
//! - **`forgotten`, and a slot that isn't known, may come at any time and
//!   more than once for one watch:** a bot that isn't running yet, a session's
//!   end, a look that failed. The server takes each as what it says, never as
//!   the answer to its last watch.
//! - **A watch ends** with its stream, with the bot's `Unassign`, and with a
//!   [`WatchFacts`] of no part. It doesn't survive an `Unassign` followed by
//!   an `Assign`: the server sends it again.
//! - **A watch for a bot the agent doesn't hold is ignored,** with a `debug`
//!   line, and never ends the stream: an `Unassign` can cross it.
//! - **The server drops a [`BotFacts`] for a bot or a part it doesn't watch,
//!   or from a stream that doesn't hold the bot assigned,** and never ends
//!   the stream for it: one can be on its way when a watch ends.
//! - **The server itself forgets a bot's facts** when the stream that sent
//!   them ends, when the bot is unassigned or placed elsewhere, and when
//!   nobody watches the part any more.
//! - **At most one [`BotFacts`] for a bot in
//!   [`FASTEST`](fleet_core::live::FASTEST),** a piece of a split update
//!   included.

use std::collections::BTreeSet;

use fleet_core::id::BotId;
use fleet_core::live::{
    Food, Health, LiveItem, LivePart, LiveParts, LiveSlot, LiveUpdate, MaxHealth, Place, SlotValue,
    Vitals,
};
use fleet_core::mode::HotbarSlot;
use fleet_core::script::{Identifier, Position};

use super::screen::{item_from_wire, item_to_wire};
use crate::convert::{enum_from_wire, id_from_wire, id_to_wire};
use crate::generated as wire;
use crate::{ConvertError, Problem};

/// The level of live facts this build speaks, as an agent's hello names it.
/// 0 is an agent from before them.
pub const FACTS_LEVEL: u32 = 1;

/// The parts of a bot's facts that are watched now. It replaces what was
/// watched before; no part ends the watch. The module's docs say what an
/// agent does with one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WatchFacts {
    /// The bot.
    pub bot_id: BotId,
    /// The parts wanted now.
    pub parts: LiveParts,
}

/// What changed in a bot's facts. The module's docs say which comes first
/// after a watch, and which the server drops.
#[derive(Debug, Clone, PartialEq)]
pub struct BotFacts {
    /// The bot.
    pub bot_id: BotId,
    /// The values that changed, and the parts that are no longer known.
    pub update: LiveUpdate,
}

impl From<WatchFacts> for wire::WatchFacts {
    fn from(watch: WatchFacts) -> Self {
        Self {
            bot_id: id_to_wire(watch.bot_id),
            parts: parts_to_wire(watch.parts),
        }
    }
}

impl TryFrom<wire::WatchFacts> for WatchFacts {
    type Error = ConvertError;

    fn try_from(watch: wire::WatchFacts) -> Result<Self, ConvertError> {
        Ok(Self {
            bot_id: id_from_wire("WatchFacts.bot_id", &watch.bot_id)?,
            parts: parts_from_wire("WatchFacts.parts", &watch.parts)?,
        })
    }
}

impl From<BotFacts> for wire::BotFacts {
    fn from(facts: BotFacts) -> Self {
        let update = &facts.update;
        Self {
            bot_id: id_to_wire(facts.bot_id),
            forgotten: parts_to_wire(update.forgotten()),
            vitals: update.vitals().map(|vitals| wire::FactsVitals {
                health: vitals.health.map(Health::get),
                food: vitals.food.map(|food| u32::from(food.get())),
                max_health: vitals.max_health.map(MaxHealth::get),
            }),
            place: update.place().map(|place| wire::FactsPlace {
                x: place.position().x(),
                y: place.position().y(),
                z: place.position().z(),
                yaw: place.yaw(),
                pitch: place.pitch(),
                dimension: place.dimension().as_str().to_owned(),
            }),
            held: update.held().map(|held| u32::from(held.get())),
            slots: update
                .slots()
                .map(|(slot, value)| slot_to_wire(slot, value))
                .collect(),
        }
    }
}

impl TryFrom<wire::BotFacts> for BotFacts {
    type Error = ConvertError;

    fn try_from(facts: wire::BotFacts) -> Result<Self, ConvertError> {
        Ok(Self {
            bot_id: id_from_wire("BotFacts.bot_id", &facts.bot_id)?,
            update: update_from_wire(&facts)?,
        })
    }
}

/// Writes what one slot holds now.
fn slot_to_wire(slot: LiveSlot, value: &SlotValue) -> wire::FactsSlot {
    let (item, unknown) = match value {
        SlotValue::Item(item) => (Some(item), false),
        SlotValue::Empty => (None, false),
        SlotValue::NotKnown => (None, true),
    };
    wire::FactsSlot {
        index: u32::from(slot.get()),
        item: item.map(|item| item_to_wire(item.item())),
        max_durability: item.and_then(LiveItem::max_durability),
        unknown,
    }
}

/// Writes a set of parts, in a fixed order.
fn parts_to_wire(parts: LiveParts) -> Vec<i32> {
    parts
        .iter()
        .map(|part| {
            i32::from(match part {
                LivePart::Vitals => wire::FactsPart::Vitals,
                LivePart::Place => wire::FactsPart::Place,
                LivePart::Inventory => wire::FactsPart::Inventory,
            })
        })
        .collect()
}

/// Reads a set of parts: each a part this version knows, and none twice.
fn parts_from_wire(field: &'static str, parts: &[i32]) -> Result<LiveParts, ConvertError> {
    let mut read = LiveParts::NONE;
    for (index, number) in parts.iter().enumerate() {
        let part = match enum_from_wire(field, *number).map_err(|e| e.at(index))? {
            wire::FactsPart::Vitals => LivePart::Vitals,
            wire::FactsPart::Place => LivePart::Place,
            wire::FactsPart::Inventory => LivePart::Inventory,
            wire::FactsPart::Unspecified => {
                return Err(ConvertError::new(field, Problem::Missing).at(index));
            }
        };
        if read.contains(part) {
            return Err(ConvertError::new(field, Problem::Duplicate).at(index));
        }
        read = read.union(LiveParts::of([part]));
    }
    Ok(read)
}

/// Reads an update's values through fleet-core's constructors.
fn update_from_wire(facts: &wire::BotFacts) -> Result<LiveUpdate, ConvertError> {
    let out_of_range = |field| ConvertError::new(field, Problem::OutOfRange);
    let mut update =
        LiveUpdate::forgetting(parts_from_wire("BotFacts.forgotten", &facts.forgotten)?);
    if let Some(vitals) = &facts.vitals {
        let health = vitals
            .health
            .map(Health::try_new)
            .transpose()
            .map_err(|_| out_of_range("FactsVitals.health"))?;
        let max_health = vitals
            .max_health
            .map(MaxHealth::try_new)
            .transpose()
            .map_err(|_| out_of_range("FactsVitals.max_health"))?;
        let food = vitals
            .food
            .map(|food| {
                u8::try_from(food)
                    .ok()
                    .and_then(|food| Food::try_new(food).ok())
            })
            .map(|food| food.ok_or(out_of_range("FactsVitals.food")))
            .transpose()?;
        update = update.with_vitals(Vitals {
            health,
            max_health,
            food,
        });
    }
    if let Some(place) = &facts.place {
        update = update.with_place(place_from_wire(place)?);
    }
    if let Some(held) = facts.held {
        let held = u8::try_from(held)
            .ok()
            .and_then(|held| HotbarSlot::try_from(held).ok())
            .ok_or(out_of_range("BotFacts.held"))?;
        update = update.with_held(held);
    }
    if facts.slots.len() > LiveSlot::COUNT {
        return Err(ConvertError::new(
            "BotFacts.slots",
            Problem::TooMany {
                count: facts.slots.len(),
                max: LiveSlot::COUNT,
            },
        ));
    }
    let mut taken = BTreeSet::new();
    for (index, slot) in facts.slots.iter().enumerate() {
        let number = u16::try_from(slot.index)
            .ok()
            .and_then(|number| LiveSlot::try_new(number).ok())
            .ok_or(out_of_range("FactsSlot.index").at(index))?;
        if !taken.insert(number) {
            return Err(ConvertError::new("BotFacts.slots", Problem::DuplicateSlot).at(index));
        }
        // A slot says one of three things: fleet-core makes none that isn't
        // known and holds something.
        if slot.unknown && (slot.item.is_some() || slot.max_durability.is_some()) {
            return Err(out_of_range("FactsSlot.unknown").at(index));
        }
        // Only an item wears, and 0 uses are no maximum: fleet-core makes
        // neither, so a correct sender never sends them.
        if slot
            .max_durability
            .is_some_and(|uses| uses == 0 || slot.item.is_none())
        {
            return Err(out_of_range("FactsSlot.max_durability").at(index));
        }
        let value = match &slot.item {
            Some(item) => {
                let item = item_from_wire(item).map_err(|e| e.at(index))?;
                SlotValue::Item(LiveItem::new(item, slot.max_durability))
            }
            None if slot.unknown => SlotValue::NotKnown,
            None => SlotValue::Empty,
        };
        update = update.with_slot(number, value);
    }
    Ok(update)
}

/// Reads where a bot is: coordinates and angles that are numbers, and a
/// dimension that is an identifier.
fn place_from_wire(place: &wire::FactsPlace) -> Result<Place, ConvertError> {
    let position = Position::try_new(place.x, place.y, place.z)
        .map_err(|_| ConvertError::new("FactsPlace.position", Problem::OutOfRange))?;
    let dimension = Identifier::try_from(place.dimension.as_str())
        .map_err(|_| ConvertError::new("FactsPlace.dimension", Problem::NotAnIdentifier))?;
    Place::try_new(position, place.yaw, place.pitch, dimension)
        .map_err(|_| ConvertError::new("FactsPlace.look", Problem::OutOfRange))
}

#[cfg(test)]
mod tests {
    use core::num::NonZeroU32;

    use fleet_core::script::menu::{Item, ItemData};
    use rstest::rstest;
    use uuid::Uuid;

    use super::*;

    fn bot() -> BotId {
        BotId::try_from(Uuid::from_u128(0x0190_0000_0000_7000_8000_0000_0000_0001)).unwrap()
    }

    fn slot(index: u16) -> LiveSlot {
        LiveSlot::try_new(index).unwrap()
    }

    fn item() -> LiveItem {
        let item = Item::new(
            "minecraft:diamond_pickaxe".parse().unwrap(),
            NonZeroU32::new(1).unwrap(),
            ItemData::new(Vec::new()),
        )
        .with_durability(Some(1200))
        .named("Pick")
        .with_lore(["line"]);
        LiveItem::new(item, Some(1561))
    }

    fn update() -> LiveUpdate {
        let place = Place::try_new(
            Position::try_new(1.5, 64.0, -3.25).unwrap(),
            90.0,
            -12.5,
            "minecraft:the_nether".parse().unwrap(),
        )
        .unwrap();
        LiveUpdate::forgetting(LiveParts::of([LivePart::Inventory]))
            .with_vitals(Vitals {
                health: Some(Health::try_new(35.5).unwrap()),
                max_health: Some(MaxHealth::try_new(40.0).unwrap()),
                food: None,
            })
            .with_place(place)
            .with_held(HotbarSlot::try_from(3).unwrap())
            .with_slot(slot(9), SlotValue::Item(item()))
            .with_slot(slot(44), SlotValue::Empty)
            .with_slot(slot(45), SlotValue::NotKnown)
    }

    fn wire_facts() -> wire::BotFacts {
        BotFacts {
            bot_id: bot(),
            update: update(),
        }
        .into()
    }

    #[test]
    fn an_update_comes_back_as_it_went() {
        let read = BotFacts::try_from(wire_facts()).unwrap();
        assert_eq!(read.bot_id, bot());
        assert_eq!(read.update, update());
    }

    /// Each of a slot's three values, as the wire says it.
    #[test]
    fn a_slot_is_an_item_empty_or_not_known() {
        let slots: Vec<(u32, bool, Option<u32>, bool)> = wire_facts()
            .slots
            .iter()
            .map(|slot| {
                let item = slot.item.is_some();
                (slot.index, item, slot.max_durability, slot.unknown)
            })
            .collect();

        assert_eq!(
            slots,
            [
                (9, true, Some(1561), false),
                (44, false, None, false),
                (45, false, None, true),
            ]
        );
    }

    #[test]
    fn a_watch_comes_back_as_it_went() {
        let watch = WatchFacts {
            bot_id: bot(),
            parts: LiveParts::of([LivePart::Vitals, LivePart::Inventory]),
        };
        assert_eq!(
            WatchFacts::try_from(wire::WatchFacts::from(watch)),
            Ok(watch)
        );
    }

    #[test]
    fn a_watch_of_no_part_ends_it() {
        let watch = WatchFacts {
            bot_id: bot(),
            parts: LiveParts::NONE,
        };
        let wire = wire::WatchFacts::from(watch);
        assert_eq!(wire.parts, Vec::<i32>::new());
        assert_eq!(WatchFacts::try_from(wire), Ok(watch));
    }

    #[rstest]
    #[case::unset(vec![0], Problem::Missing)]
    #[case::unknown(vec![99], Problem::Unknown)]
    #[case::twice(vec![1, 1], Problem::Duplicate)]
    fn a_part_that_is_none_or_given_twice_is_refused(
        #[case] parts: Vec<i32>,
        #[case] problem: Problem,
    ) {
        let watch = wire::WatchFacts {
            bot_id: id_to_wire(bot()),
            parts,
        };
        let refused = WatchFacts::try_from(watch).unwrap_err();
        assert_eq!(refused.field, "WatchFacts.parts");
        assert_eq!(refused.problem, problem);
    }

    fn refused(change: impl FnOnce(&mut wire::BotFacts)) -> ConvertError {
        let mut facts = wire_facts();
        change(&mut facts);
        BotFacts::try_from(facts).unwrap_err()
    }

    #[rstest]
    #[case::negative(-0.5)]
    #[case::not_a_number(f32::NAN)]
    #[case::infinite(f32::INFINITY)]
    fn health_that_is_negative_or_no_number_is_refused(#[case] points: f32) {
        let health = refused(|facts| facts.vitals.as_mut().unwrap().health = Some(points));
        let max = refused(|facts| facts.vitals.as_mut().unwrap().max_health = Some(points));
        assert_eq!(
            health,
            ConvertError::new("FactsVitals.health", Problem::OutOfRange)
        );
        assert_eq!(
            max,
            ConvertError::new("FactsVitals.max_health", Problem::OutOfRange)
        );
    }

    #[test]
    fn a_maximum_health_of_0_is_refused() {
        let error = refused(|facts| facts.vitals.as_mut().unwrap().max_health = Some(0.0));
        assert_eq!(
            error,
            ConvertError::new("FactsVitals.max_health", Problem::OutOfRange)
        );
    }

    #[test]
    fn food_outside_its_range_is_refused() {
        let error = refused(|facts| facts.vitals.as_mut().unwrap().food = Some(21));
        assert_eq!(
            error,
            ConvertError::new("FactsVitals.food", Problem::OutOfRange)
        );
    }

    #[rstest]
    #[case::x(|place: &mut wire::FactsPlace| place.x = f64::NAN, "FactsPlace.position")]
    #[case::yaw(|place: &mut wire::FactsPlace| place.yaw = f32::INFINITY, "FactsPlace.look")]
    fn a_place_that_is_no_number_is_refused(
        #[case] change: fn(&mut wire::FactsPlace),
        #[case] field: &'static str,
    ) {
        let error = refused(|facts| change(facts.place.as_mut().unwrap()));
        assert_eq!(error, ConvertError::new(field, Problem::OutOfRange));
    }

    #[test]
    fn a_dimension_that_is_no_identifier_is_refused() {
        let error =
            refused(|facts| "Not One".clone_into(&mut facts.place.as_mut().unwrap().dimension));
        assert_eq!(
            error,
            ConvertError::new("FactsPlace.dimension", Problem::NotAnIdentifier)
        );
    }

    #[test]
    fn a_hotbar_slot_above_8_is_refused() {
        let error = refused(|facts| facts.held = Some(9));
        assert_eq!(
            error,
            ConvertError::new("BotFacts.held", Problem::OutOfRange)
        );
    }

    #[rstest]
    #[case::the_crafting_grid(4)]
    #[case::past_the_offhand(46)]
    #[case::far_out(u32::MAX)]
    fn a_slot_that_is_not_the_bots_own_is_refused(#[case] index: u32) {
        let error = refused(|facts| facts.slots.first_mut().unwrap().index = index);
        assert_eq!(
            error,
            ConvertError::new("FactsSlot.index", Problem::OutOfRange).at(0)
        );
    }

    #[test]
    fn a_slot_given_twice_is_refused() {
        let error = refused(|facts| {
            let again = facts.slots.first().unwrap().clone();
            facts.slots.push(again);
        });
        assert_eq!(
            error,
            ConvertError::new("BotFacts.slots", Problem::DuplicateSlot).at(3)
        );
    }

    #[test]
    fn more_slots_than_a_bot_has_are_refused() {
        let error = refused(|facts| {
            let one = facts.slots.first().unwrap().clone();
            facts.slots = vec![one; LiveSlot::COUNT + 1];
        });
        assert_eq!(
            error,
            ConvertError::new(
                "BotFacts.slots",
                Problem::TooMany {
                    count: LiveSlot::COUNT + 1,
                    max: LiveSlot::COUNT,
                }
            )
        );
    }

    #[test]
    fn an_empty_slot_has_no_durability() {
        let error = refused(|facts| {
            let empty = facts.slots.get_mut(1).unwrap();
            empty.max_durability = Some(5);
        });
        assert_eq!(
            error,
            ConvertError::new("FactsSlot.max_durability", Problem::OutOfRange).at(1)
        );
    }

    /// A slot says one of three things, so one that isn't known and holds
    /// something is a contradiction.
    #[rstest]
    #[case::an_item(|slot: &mut wire::FactsSlot| slot.unknown = true, 0)]
    #[case::an_item_without_a_maximum(
        |slot: &mut wire::FactsSlot| {
            slot.unknown = true;
            slot.max_durability = None;
        },
        0
    )]
    #[case::a_maximum_alone(|slot: &mut wire::FactsSlot| slot.max_durability = Some(5), 2)]
    fn a_slot_that_is_not_known_holds_nothing(
        #[case] change: fn(&mut wire::FactsSlot),
        #[case] index: usize,
    ) {
        let error = refused(|facts| change(facts.slots.get_mut(index).unwrap()));
        assert_eq!(
            error,
            ConvertError::new("FactsSlot.unknown", Problem::OutOfRange).at(index)
        );
    }

    #[test]
    fn a_maximum_durability_of_0_is_refused() {
        let error = refused(|facts| facts.slots.first_mut().unwrap().max_durability = Some(0));
        assert_eq!(
            error,
            ConvertError::new("FactsSlot.max_durability", Problem::OutOfRange).at(0)
        );
    }

    #[test]
    fn an_items_text_is_cleaned_again_when_its_read() {
        let mut facts = wire_facts();
        "Pi\u{202e}ck§c"
            .clone_into(&mut facts.slots.first_mut().unwrap().item.as_mut().unwrap().name);
        let read = BotFacts::try_from(facts).unwrap();
        let Some((_, SlotValue::Item(item))) = read.update.slots().next() else {
            panic!("an item");
        };
        assert_eq!(item.item().name().as_str(), "Pick");
    }
}
