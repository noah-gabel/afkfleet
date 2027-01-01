//! A bot's live facts: what a page of the app shows of a bot while someone
//! looks (Plan.md P18.7; ADR-0063).
//!
//! - A watch names [`LiveParts`]: the cheap [`Vitals`] for many bots at
//!   once, the [`Place`] and the inventory for one open page.
//! - [`LiveFacts`] is what is known of a bot right now. A value that isn't
//!   known is absent: never a 0 or a 20 that looks like a real one. A slot of
//!   its inventory that isn't known says so itself ([`SlotValue::NotKnown`]),
//!   and is never taken for an empty one.
//! - A [`LiveUpdate`] carries **values, never steps**: the value each
//!   changed thing has now. So whoever holds a [`LiveFacts`] can hand a
//!   later viewer the full state without asking the bot.
//! - **Any hop between the bot and the page may
//!   [`merge`](LiveUpdate::merge) two updates into one, and may never drop
//!   one:** an update holds only what changed, so nothing says a dropped
//!   value again. A hop that can't keep an update forgets the parts it named
//!   (an update with them in [`forgotten`](LiveUpdate::forgotten)), so that
//!   whoever reads knows they're not known, until whole values come again.
//! - **A whole update** ([`LiveFacts::whole`]) tells every part that is known
//!   with all its values, and names the others as forgotten. So whoever takes
//!   it in has exactly these facts, whatever they knew before.
//! - An update is bounded: [`split`](LiveUpdate::split) cuts one that is
//!   heavier than [`LiveUpdate::MAX_WEIGHT`] into several that each fit.
//!   They are applied in order: the first holds what is forgotten. Only the
//!   pieces of a whole update give the same in any order.
//!
//! Every text in an item is a Minecraft server's, cleaned and bounded by
//! [`Item`] already (security rule 7).

use core::time::Duration;
use std::collections::BTreeMap;

use crate::mode::HotbarSlot;
use crate::script::menu::Item;
use crate::script::{Identifier, Position};

/// Why a live fact was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LiveError {
    /// Health below 0, or no finite number.
    #[error("health is a finite number of at least 0")]
    Health,
    /// A maximum health that isn't above 0, or no finite number.
    #[error("the maximum health is a finite number above 0")]
    MaxHealth,
    /// Food above 20.
    #[error("food is a number from 0 to 20")]
    Food,
    /// A look direction that is no number.
    #[error("a look direction is a finite number")]
    Look,
    /// A slot outside the bot's own: its armour, its 36 slots, its offhand.
    #[error("slot {index} is none of the bot's own, {first} to {last}", first = LiveSlot::FIRST.get(), last = LiveSlot::LAST.get())]
    Slot {
        /// The number that was given.
        index: u16,
    },
}

/// One part of a bot's live facts, as a watch asks for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LivePart {
    /// Health and food.
    Vitals,
    /// Where the bot is and where it looks.
    Place,
    /// Its armour, its 36 slots, its offhand and the selected hotbar slot.
    Inventory,
}

impl LivePart {
    /// Every part, in a fixed order.
    pub const ALL: [Self; 3] = [Self::Vitals, Self::Place, Self::Inventory];

    /// The part's bit in a [`LiveParts`].
    const fn bit(self) -> u8 {
        match self {
            Self::Vitals => 1,
            Self::Place => 2,
            Self::Inventory => 4,
        }
    }
}

/// A set of [`LivePart`]s.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct LiveParts(u8);

impl LiveParts {
    /// No part: what ends a watch.
    pub const NONE: Self = Self(0);
    /// Every part.
    pub const ALL: Self = Self(7);

    /// The set of these parts.
    #[must_use]
    pub fn of(parts: impl IntoIterator<Item = LivePart>) -> Self {
        Self(parts.into_iter().fold(0, |bits, part| bits | part.bit()))
    }

    /// Whether `part` is in the set.
    #[must_use]
    pub const fn contains(self, part: LivePart) -> bool {
        self.0 & part.bit() != 0
    }

    /// Whether the set holds no part.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// The parts of either set.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// The set's parts, in [`LivePart::ALL`]'s order.
    pub fn iter(self) -> impl Iterator<Item = LivePart> {
        LivePart::ALL
            .into_iter()
            .filter(move |part| self.contains(*part))
    }
}

/// A bot's health, in points of half a heart: a finite number of at least 0.
///
/// It has no upper bound. A server can give a player more hearts than ten, and
/// a health cut to 20 would be a number that looks real and isn't.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Health(f32);

impl Health {
    /// Health of `points`.
    ///
    /// # Errors
    /// [`LiveError::Health`] below 0, or for no finite number.
    pub fn try_new(points: f32) -> Result<Self, LiveError> {
        if points.is_finite() && points >= 0.0 {
            Ok(Self(points))
        } else {
            Err(LiveError::Health)
        }
    }

    /// The points, at least 0.
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }
}

/// The most health a bot can have now, in points of half a heart: a finite
/// number above 0.
///
/// A maximum of 0 isn't one: the app draws the health against it. A reader
/// that meets one leaves it out as not known.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaxHealth(f32);

impl MaxHealth {
    /// A maximum of `points`.
    ///
    /// # Errors
    /// [`LiveError::MaxHealth`] at or below 0, or for no finite number.
    pub fn try_new(points: f32) -> Result<Self, LiveError> {
        if points.is_finite() && points > 0.0 {
            Ok(Self(points))
        } else {
            Err(LiveError::MaxHealth)
        }
    }

    /// The points, above 0.
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }
}

/// A bot's food, 0 to 20.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Food(u8);

impl Food {
    /// The most food a bot has.
    pub const MAX: u8 = 20;

    /// Food of `points`.
    ///
    /// # Errors
    /// [`LiveError::Food`] above 20.
    pub const fn try_new(points: u8) -> Result<Self, LiveError> {
        if points <= Self::MAX {
            Ok(Self(points))
        } else {
            Err(LiveError::Food)
        }
    }

    /// The points, 0 to 20.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

/// A bot's health and food. Each is `None` while it isn't known: a session
/// that hasn't been told yet says so, and never a number that looks real.
/// They are one value: an update replaces all of them.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vitals {
    /// Its health.
    pub health: Option<Health>,
    /// The most health it can have now, which a server can raise and lower.
    /// The health may be larger for a moment: a server sends the two apart.
    pub max_health: Option<MaxHealth>,
    /// Its food.
    pub food: Option<Food>,
}

/// Where a bot is and where it looks.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    position: Position,
    yaw: f32,
    pitch: f32,
    dimension: Identifier,
}

impl Place {
    /// A bot at `position` in `dimension`, looking along `yaw` and `pitch`.
    ///
    /// # Errors
    /// [`LiveError::Look`] if an angle is no finite number.
    pub fn try_new(
        position: Position,
        yaw: f32,
        pitch: f32,
        dimension: Identifier,
    ) -> Result<Self, LiveError> {
        if yaw.is_finite() && pitch.is_finite() {
            Ok(Self {
                position,
                yaw,
                pitch,
                dimension,
            })
        } else {
            Err(LiveError::Look)
        }
    }

    /// Where its feet are.
    #[must_use]
    pub const fn position(&self) -> Position {
        self.position
    }

    /// Where it looks, left and right, in degrees.
    #[must_use]
    pub const fn yaw(&self) -> f32 {
        self.yaw
    }

    /// Where it looks, up (negative) and down.
    #[must_use]
    pub const fn pitch(&self) -> f32 {
        self.pitch
    }

    /// The world it's in.
    #[must_use]
    pub const fn dimension(&self) -> &Identifier {
        &self.dimension
    }
}

/// One of a bot's own slots, numbered as its inventory screen numbers them:
/// its armour 5 to 8, its 36 slots 9 to 44, its offhand 45.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LiveSlot(u16);

impl LiveSlot {
    /// The first slot: the helmet's.
    pub const FIRST: Self = Self(5);
    /// The last slot: the offhand's.
    pub const LAST: Self = Self(45);
    /// How many slots a bot has of its own.
    pub const COUNT: usize = 41;

    /// The slot numbered `index`.
    ///
    /// # Errors
    /// [`LiveError::Slot`] outside 5 to 45.
    pub const fn try_new(index: u16) -> Result<Self, LiveError> {
        if index >= Self::FIRST.0 && index <= Self::LAST.0 {
            Ok(Self(index))
        } else {
            Err(LiveError::Slot { index })
        }
    }

    /// The slot's number.
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }

    /// Every slot, in order.
    pub fn all() -> impl Iterator<Item = Self> {
        (Self::FIRST.0..=Self::LAST.0).map(Self)
    }
}

/// An item in one of a bot's slots, with what a page needs beside what a
/// script reads: the uses it has when it's new, for its durability bar.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveItem {
    item: Item,
    max_durability: Option<u32>,
}

impl LiveItem {
    /// What every item weighs beside its texts: its count, its numbers and
    /// its place in a message.
    const BASE_WEIGHT: usize = 48;
    /// What a line of lore or an enchantment weighs beside its text. The
    /// most a message spends on one is 9 bytes: an enchantment whose
    /// identifier has 128 characters and whose level is above 127.
    const PER_ENTRY: usize = 10;

    /// `item`, which has `max_durability` uses when new; `None` for an item
    /// that doesn't wear. A server can name 0 uses, which is no maximum: it's
    /// read as `None`.
    #[must_use]
    pub const fn new(item: Item, max_durability: Option<u32>) -> Self {
        Self {
            item,
            max_durability: match max_durability {
                Some(0) | None => None,
                uses => uses,
            },
        }
    }

    /// The item as a script reads it.
    #[must_use]
    pub const fn item(&self) -> &Item {
        &self.item
    }

    /// The uses it has when new, at least 1. The uses it has left may be
    /// more: a server sets each on its own.
    #[must_use]
    pub const fn max_durability(&self) -> Option<u32> {
        self.max_durability
    }

    /// An upper bound for the bytes this item takes in a message between an
    /// agent and the server: its texts' and identifiers' bytes and a fixed
    /// part for each.
    #[must_use]
    pub fn weight(&self) -> usize {
        let item = &self.item;
        let lore: usize = item
            .lore()
            .lines()
            .iter()
            .map(|line| line.as_str().len() + Self::PER_ENTRY)
            .sum();
        let enchantments: usize = item
            .enchantments()
            .iter()
            .chain(item.stored_enchantments().iter())
            .map(|(id, _)| id.as_str().len() + Self::PER_ENTRY)
            .sum();
        Self::BASE_WEIGHT
            + item.id().as_str().len()
            + item.name().as_str().len()
            + lore
            + item.potion().map_or(0, |potion| potion.as_str().len())
            + enchantments
    }
}

/// What one of a bot's slots holds, as far as it's known: one value, which an
/// update replaces whole.
///
/// **Not known is never the same as empty.** While a container is open, a
/// server says nothing of a bot's armour and its offhand, so those five are
/// not known until it closes, and nobody may show them as empty.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum SlotValue {
    /// It holds this item.
    Item(LiveItem),
    /// It holds nothing.
    Empty,
    /// What it holds isn't known now.
    #[default]
    NotKnown,
}

/// What is known of a bot right now.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LiveFacts {
    vitals: Option<Vitals>,
    place: Option<Place>,
    /// Known exactly while anything of the inventory is.
    held: Option<HotbarSlot>,
    /// The slots that are known. One that isn't has no entry, never one that
    /// holds [`SlotValue::NotKnown`]. Without `held` they count as not known:
    /// they came in a piece of an update before the one that holds it.
    slots: BTreeMap<LiveSlot, SlotValue>,
}

impl LiveFacts {
    /// Facts of a bot nothing is known of yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Its health and food, if known.
    #[must_use]
    pub const fn vitals(&self) -> Option<Vitals> {
        self.vitals
    }

    /// Where it is, if known.
    #[must_use]
    pub const fn place(&self) -> Option<&Place> {
        self.place.as_ref()
    }

    /// The selected hotbar slot, if anything of the inventory is known: facts
    /// without it know no slot. A bot knows it once the server or the bot
    /// has named it to the other (ADR-0063, B4).
    #[must_use]
    pub const fn held(&self) -> Option<HotbarSlot> {
        self.held
    }

    /// What `slot` holds: [`SlotValue::NotKnown`] for every slot while
    /// [`held`](Self::held) isn't known.
    #[must_use]
    pub fn slot(&self, slot: LiveSlot) -> &SlotValue {
        self.held
            .and_then(|_| self.slots.get(&slot))
            .unwrap_or(&SlotValue::NotKnown)
    }

    /// Whether every slot's content is known.
    #[must_use]
    pub fn inventory_is_whole(&self) -> bool {
        self.held.is_some() && self.slots.len() == LiveSlot::COUNT
    }

    /// The facts with `vitals`.
    #[must_use]
    pub const fn with_vitals(mut self, vitals: Vitals) -> Self {
        self.vitals = Some(vitals);
        self
    }

    /// The facts with `place`.
    #[must_use]
    pub fn with_place(mut self, place: Place) -> Self {
        self.place = Some(place);
        self
    }

    /// The facts with the whole inventory, from a reader that knows all 41
    /// slots: the selected hotbar slot `held` and every slot that holds
    /// something. **Every slot that isn't named becomes an empty one,** so a
    /// reader that couldn't read a slot takes
    /// [`with_known_slots`](Self::with_known_slots).
    #[must_use]
    pub fn with_inventory(
        mut self,
        held: HotbarSlot,
        filled: impl IntoIterator<Item = (LiveSlot, LiveItem)>,
    ) -> Self {
        self.held = Some(held);
        self.slots = LiveSlot::all()
            .map(|slot| (slot, SlotValue::Empty))
            .collect();
        for (slot, item) in filled {
            self.slots.insert(slot, SlotValue::Item(item));
        }
        self
    }

    /// The facts with what a reader knows of the inventory: the selected
    /// hotbar slot, without which nothing of it is known, and each slot it
    /// read, with its item or as empty. Every other slot isn't known, which is
    /// never the same as empty.
    #[must_use]
    pub fn with_known_slots(
        mut self,
        held: HotbarSlot,
        known: impl IntoIterator<Item = (LiveSlot, SlotValue)>,
    ) -> Self {
        self.held = Some(held);
        self.slots = known
            .into_iter()
            .filter(|(_, value)| *value != SlotValue::NotKnown)
            .collect();
        self
    }

    /// Only `parts` of these facts: the rest as if never known.
    #[must_use]
    pub fn only(&self, parts: LiveParts) -> Self {
        let mut only = self.clone();
        for part in LivePart::ALL {
            if !parts.contains(part) {
                only.forget(part);
            }
        }
        only
    }

    /// Whether anything of `part` is known.
    const fn knows(&self, part: LivePart) -> bool {
        match part {
            LivePart::Vitals => self.vitals.is_some(),
            LivePart::Place => self.place.is_some(),
            LivePart::Inventory => self.held.is_some(),
        }
    }

    /// Forgets `part`.
    fn forget(&mut self, part: LivePart) {
        match part {
            LivePart::Vitals => self.vitals = None,
            LivePart::Place => self.place = None,
            LivePart::Inventory => {
                self.held = None;
                self.slots.clear();
            }
        }
    }

    /// The update that turns these facts into `newer`, for `parts` alone:
    /// the value of everything that differs, and which parts are no longer
    /// known. Applying it to these facts gives `newer`'s `parts`. A slot that
    /// isn't known any more is told alone, as [`SlotValue::NotKnown`]; the
    /// inventory is forgotten only when `newer` knows nothing of it.
    #[must_use]
    pub fn diff(&self, newer: &Self, parts: LiveParts) -> LiveUpdate {
        let mut update = LiveUpdate::default();
        if parts.contains(LivePart::Vitals) {
            match newer.vitals {
                Some(vitals) if self.vitals != Some(vitals) => update.vitals = Some(vitals),
                None if self.vitals.is_some() => update.forget(LivePart::Vitals),
                Some(_) | None => {}
            }
        }
        if parts.contains(LivePart::Place) {
            match &newer.place {
                Some(place) if self.place.as_ref() != Some(place) => {
                    update.place = Some(place.clone());
                }
                None if self.place.is_some() => update.forget(LivePart::Place),
                Some(_) | None => {}
            }
        }
        if parts.contains(LivePart::Inventory) {
            self.diff_inventory(newer, &mut update);
        }
        update
    }

    /// [`diff`](Self::diff)'s part for the inventory.
    fn diff_inventory(&self, newer: &Self, update: &mut LiveUpdate) {
        if !newer.knows(LivePart::Inventory) {
            if self.knows(LivePart::Inventory) || !self.slots.is_empty() {
                update.forget(LivePart::Inventory);
            }
            return;
        }
        if newer.held != self.held {
            update.held = newer.held;
        }
        for slot in LiveSlot::all() {
            // What was told of a slot counts here even before the held slot
            // came: whoever took the same updates in has it too.
            let before = self.slots.get(&slot).unwrap_or(&SlotValue::NotKnown);
            let now = newer.slot(slot);
            if before != now {
                update.slots.insert(slot, now.clone());
            }
        }
    }

    /// `parts` whole, as one update: what a viewer who joins later is given
    /// first, and what an agent answers a watch with. A part that is known is
    /// told with all its values: of the inventory, the held slot and all 41
    /// slots, each with its item, as empty or as not known. A part nothing is
    /// known of is named in [`forgotten`](LiveUpdate::forgotten).
    ///
    /// Applying it gives exactly these facts' `parts`, whatever was known
    /// before, and so do its [`split`](LiveUpdate::split) pieces in any order.
    #[must_use]
    pub fn whole(&self, parts: LiveParts) -> LiveUpdate {
        let unknown = parts.iter().filter(|part| !self.knows(*part));
        let mut update = LiveUpdate::forgetting(LiveParts::of(unknown));
        if parts.contains(LivePart::Vitals) {
            update.vitals = self.vitals;
        }
        if parts.contains(LivePart::Place) {
            update.place.clone_from(&self.place);
        }
        if parts.contains(LivePart::Inventory) && self.knows(LivePart::Inventory) {
            update.held = self.held;
            update.slots = LiveSlot::all()
                .map(|slot| (slot, self.slot(slot).clone()))
                .collect();
        }
        update
    }

    /// Takes `update` in: first what it forgets, then its values.
    pub fn apply(&mut self, update: &LiveUpdate) {
        for part in update.forgotten.iter() {
            self.forget(part);
        }
        if let Some(vitals) = update.vitals {
            self.vitals = Some(vitals);
        }
        if let Some(place) = &update.place {
            self.place = Some(place.clone());
        }
        if let Some(held) = update.held {
            self.held = Some(held);
        }
        for (slot, value) in &update.slots {
            match value {
                SlotValue::NotKnown => self.slots.remove(slot),
                SlotValue::Item(_) | SlotValue::Empty => self.slots.insert(*slot, value.clone()),
            };
        }
    }
}

/// The values that changed, and the parts that are no longer known.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LiveUpdate {
    forgotten: LiveParts,
    vitals: Option<Vitals>,
    place: Option<Place>,
    held: Option<HotbarSlot>,
    slots: BTreeMap<LiveSlot, SlotValue>,
}

impl LiveUpdate {
    /// The heaviest update that travels as one message between an agent and
    /// the server. A single item is far lighter, so every slot fits into a
    /// message of its own. JSON takes more bytes for the same weight, so the
    /// server cuts what it sends to the app with [`split_at`](Self::split_at)
    /// and a smaller weight.
    pub const MAX_WEIGHT: usize = 48 * 1024;

    /// What an update weighs beside its items.
    const BASE_WEIGHT: usize = 160;
    /// What the vitals weigh: the health, the most of it and the food.
    const VITALS_WEIGHT: usize = 16;
    /// What a place weighs beside its dimension's name.
    const PLACE_WEIGHT: usize = 48;
    /// What the selected hotbar slot weighs.
    const HELD_WEIGHT: usize = 4;
    /// What a slot weighs beside its item.
    const SLOT_WEIGHT: usize = 8;

    /// An update that says `parts` are no longer known: the bot left its
    /// world, or its session can't tell.
    #[must_use]
    pub fn forgetting(parts: LiveParts) -> Self {
        Self {
            forgotten: parts,
            ..Self::default()
        }
    }

    /// The update with `vitals`.
    #[must_use]
    pub const fn with_vitals(mut self, vitals: Vitals) -> Self {
        self.vitals = Some(vitals);
        self
    }

    /// The update with `place`.
    #[must_use]
    pub fn with_place(mut self, place: Place) -> Self {
        self.place = Some(place);
        self
    }

    /// The update with the selected hotbar slot.
    #[must_use]
    pub const fn with_held(mut self, held: HotbarSlot) -> Self {
        self.held = Some(held);
        self
    }

    /// The update with what `slot` holds now.
    #[must_use]
    pub fn with_slot(mut self, slot: LiveSlot, value: SlotValue) -> Self {
        self.slots.insert(slot, value);
        self
    }

    /// The parts that are no longer known. They are forgotten before the
    /// update's values are taken in.
    #[must_use]
    pub const fn forgotten(&self) -> LiveParts {
        self.forgotten
    }

    /// The health and food, if they changed.
    #[must_use]
    pub const fn vitals(&self) -> Option<Vitals> {
        self.vitals
    }

    /// The place, if it changed.
    #[must_use]
    pub const fn place(&self) -> Option<&Place> {
        self.place.as_ref()
    }

    /// The selected hotbar slot, if it changed.
    #[must_use]
    pub const fn held(&self) -> Option<HotbarSlot> {
        self.held
    }

    /// The slots that changed, in order, each with what it holds now. A slot
    /// that isn't known any more is named too, as
    /// [`SlotValue::NotKnown`].
    pub fn slots(&self) -> impl Iterator<Item = (LiveSlot, &SlotValue)> {
        self.slots.iter().map(|(slot, value)| (*slot, value))
    }

    /// Whether the update says nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.forgotten.is_empty()
            && self.vitals.is_none()
            && self.place.is_none()
            && self.held.is_none()
            && self.slots.is_empty()
    }

    /// An upper bound for the bytes the update takes in a message between an
    /// agent and the server, whatever it holds.
    #[must_use]
    pub fn weight(&self) -> usize {
        let place = self.place.as_ref().map_or(0, |place| {
            Self::PLACE_WEIGHT + place.dimension().as_str().len()
        });
        let slots: usize = self.slots.values().map(Self::slot_weight).sum();
        Self::BASE_WEIGHT
            + self.vitals.map_or(0, |_| Self::VITALS_WEIGHT)
            + place
            + self.held.map_or(0, |_| Self::HELD_WEIGHT)
            + slots
    }

    /// What one slot with `value` adds to an update's weight: one that isn't
    /// known weighs what an empty one does.
    fn slot_weight(value: &SlotValue) -> usize {
        Self::SLOT_WEIGHT
            + match value {
                SlotValue::Item(item) => item.weight(),
                SlotValue::Empty | SlotValue::NotKnown => 0,
            }
    }

    /// Notes that `part` is no longer known, and drops this update's own
    /// values of it.
    fn forget(&mut self, part: LivePart) {
        self.forgotten = self.forgotten.union(LiveParts::of([part]));
        match part {
            LivePart::Vitals => self.vitals = None,
            LivePart::Place => self.place = None,
            LivePart::Inventory => {
                self.held = None;
                self.slots.clear();
            }
        }
    }

    /// Takes `later` in, as if both had been applied in turn: what `later`
    /// forgets is forgotten here too, and its values replace this one's.
    pub fn merge(&mut self, later: Self) {
        for part in later.forgotten.iter() {
            self.forget(part);
        }
        if later.vitals.is_some() {
            self.vitals = later.vitals;
        }
        if later.place.is_some() {
            self.place = later.place;
        }
        if later.held.is_some() {
            self.held = later.held;
        }
        self.slots.extend(later.slots);
    }

    /// The update as messages that each weigh at most
    /// [`MAX_WEIGHT`](Self::MAX_WEIGHT): none for an empty update, one for
    /// most. What it forgets is in the first; the slots follow in order.
    /// Applying them in turn gives what applying the update gives. The order
    /// matters where the first forgets a part that a later one tells of; in a
    /// [`whole`](LiveFacts::whole) update none does.
    #[must_use]
    pub fn split(self) -> Vec<Self> {
        self.split_at(Self::MAX_WEIGHT)
    }

    /// [`split`](Self::split) at `max` instead of
    /// [`MAX_WEIGHT`](Self::MAX_WEIGHT). A slot that alone weighs more
    /// than `max` still travels, in a message of its own.
    #[must_use]
    pub fn split_at(self, max: usize) -> Vec<Self> {
        let Self {
            forgotten,
            vitals,
            place,
            held,
            slots,
        } = self;
        let mut pieces = Vec::new();
        let mut piece = Self {
            forgotten,
            vitals,
            place,
            held,
            slots: BTreeMap::new(),
        };
        for (slot, value) in slots {
            let adds = Self::slot_weight(&value);
            if !piece.is_empty() && piece.weight().saturating_add(adds) > max {
                pieces.push(core::mem::take(&mut piece));
            }
            piece.slots.insert(slot, value);
        }
        if !piece.is_empty() {
            pieces.push(piece);
        }
        pieces
    }
}

/// The shortest time between two messages with one bot's facts: an agent
/// sends at most one in it, a piece of a [`split`](LiveUpdate::split) update
/// included. What changes meanwhile is merged into what still waits, so a
/// server that changes a bot's slots as fast as it likes costs no more.
pub const FASTEST: Duration = Duration::from_millis(250);

#[cfg(test)]
mod tests {
    use core::num::NonZeroU32;

    use proptest::prelude::*;
    use rstest::rstest;

    use super::*;
    use crate::script::menu::{Enchantments, ItemData, Lore};

    fn id(text: &str) -> Identifier {
        text.parse().unwrap()
    }

    fn item(name: &str, count: u32) -> LiveItem {
        let item = Item::new(
            id(name),
            NonZeroU32::new(count).unwrap(),
            ItemData::new(Vec::new()),
        );
        LiveItem::new(item, None)
    }

    fn slot(index: u16) -> LiveSlot {
        LiveSlot::try_new(index).unwrap()
    }

    fn holds(name: &str, count: u32) -> SlotValue {
        SlotValue::Item(item(name, count))
    }

    /// The armour and the offhand: what a server says nothing of while a
    /// container is open.
    fn worn() -> impl Iterator<Item = LiveSlot> {
        [5, 6, 7, 8, 45].map(slot).into_iter()
    }

    /// `facts` as a reader has them while a container is open: the same
    /// inventory, its armour and its offhand not known.
    fn beside_a_container(facts: &LiveFacts) -> LiveFacts {
        let worn: Vec<LiveSlot> = worn().collect();
        let read = LiveSlot::all()
            .filter(|slot| !worn.contains(slot))
            .map(|slot| (slot, facts.slot(slot).clone()));
        facts.clone().with_known_slots(facts.held().unwrap(), read)
    }

    fn vitals(health: f32, food: u8) -> Vitals {
        Vitals {
            health: Some(Health::try_new(health).unwrap()),
            max_health: Some(MaxHealth::try_new(20.0).unwrap()),
            food: Some(Food::try_new(food).unwrap()),
        }
    }

    fn place(x: f64, dimension: &str) -> Place {
        Place::try_new(
            Position::try_new(x, 64.0, -3.5).unwrap(),
            90.0,
            -12.5,
            id(dimension),
        )
        .unwrap()
    }

    fn held(index: u8) -> HotbarSlot {
        HotbarSlot::try_from(index).unwrap()
    }

    fn full() -> LiveFacts {
        LiveFacts::new()
            .with_vitals(vitals(20.0, 18))
            .with_place(place(1.5, "minecraft:overworld"))
            .with_inventory(
                held(2),
                [
                    (slot(9), item("minecraft:dirt", 64)),
                    (slot(38), item("minecraft:diamond_pickaxe", 1)),
                    (slot(45), item("minecraft:shield", 1)),
                ],
            )
    }

    #[rstest]
    #[case::below(-0.1)]
    #[case::not_a_number(f32::NAN)]
    #[case::infinite(f32::INFINITY)]
    #[case::infinite_below(f32::NEG_INFINITY)]
    fn health_that_is_negative_or_no_number_is_refused(#[case] points: f32) {
        assert_eq!(Health::try_new(points), Err(LiveError::Health));
    }

    /// A server gives players more hearts than ten.
    #[rstest]
    #[case::none_left(0.0)]
    #[case::ten_hearts(20.0)]
    #[case::twenty_hearts(40.0)]
    #[case::the_largest_number(f32::MAX)]
    fn health_of_at_least_0_is_taken_as_it_is(#[case] points: f32) {
        assert_eq!(Health::try_new(points).map(Health::get), Ok(points));
    }

    /// A bar is drawn against it, so a 0 would be divided by.
    #[rstest]
    #[case::none(0.0)]
    #[case::none_below(-0.0)]
    #[case::below(-0.1)]
    #[case::not_a_number(f32::NAN)]
    #[case::infinite(f32::INFINITY)]
    fn a_maximum_health_that_is_not_above_0_is_refused(#[case] points: f32) {
        assert_eq!(MaxHealth::try_new(points), Err(LiveError::MaxHealth));
    }

    #[rstest]
    #[case::the_smallest_number(f32::MIN_POSITIVE)]
    #[case::ten_hearts(20.0)]
    #[case::the_largest_number(f32::MAX)]
    fn a_maximum_health_above_0_is_taken_as_it_is(#[case] points: f32) {
        assert_eq!(MaxHealth::try_new(points).map(MaxHealth::get), Ok(points));
    }

    #[test]
    fn a_new_maximum_alone_changes_the_vitals() {
        let more = Vitals {
            max_health: Some(MaxHealth::try_new(40.0).unwrap()),
            ..vitals(20.0, 18)
        };

        let update = full().diff(&full().with_vitals(more), LiveParts::ALL);

        assert_eq!(update, LiveUpdate::default().with_vitals(more));
    }

    #[test]
    fn food_at_its_ends_is_taken() {
        assert_eq!(Food::try_new(0).unwrap().get(), 0);
        assert_eq!(Food::try_new(20).unwrap().get(), 20);
    }

    #[test]
    fn food_above_20_is_refused() {
        assert_eq!(Food::try_new(21), Err(LiveError::Food));
    }

    #[rstest]
    #[case::yaw(f32::NAN, 0.0)]
    #[case::pitch(0.0, f32::NEG_INFINITY)]
    fn a_look_that_is_no_number_is_refused(#[case] yaw: f32, #[case] pitch: f32) {
        let position = Position::try_new(0.0, 0.0, 0.0).unwrap();
        let made = Place::try_new(position, yaw, pitch, id("minecraft:overworld"));
        assert_eq!(made, Err(LiveError::Look));
    }

    #[rstest]
    #[case::the_crafting_grid(4)]
    #[case::past_the_offhand(46)]
    #[case::far_out(u16::MAX)]
    fn a_slot_that_is_not_the_bots_own_is_refused(#[case] index: u16) {
        assert_eq!(LiveSlot::try_new(index), Err(LiveError::Slot { index }));
    }

    #[test]
    fn a_bot_has_41_slots_of_its_own_from_5_to_45() {
        let all: Vec<u16> = LiveSlot::all().map(LiveSlot::get).collect();
        assert_eq!(all.len(), LiveSlot::COUNT);
        assert_eq!(all.first(), Some(&5));
        assert_eq!(all.last(), Some(&45));
    }

    #[test]
    fn a_set_of_parts_holds_what_was_put_in() {
        let parts = LiveParts::of([LivePart::Vitals, LivePart::Inventory]);
        assert!(parts.contains(LivePart::Vitals));
        assert!(!parts.contains(LivePart::Place));
        assert_eq!(
            parts.iter().collect::<Vec<_>>(),
            [LivePart::Vitals, LivePart::Inventory]
        );
        assert!(LiveParts::NONE.is_empty());
        assert_eq!(LiveParts::of(LivePart::ALL), LiveParts::ALL);
        assert_eq!(
            parts.union(LiveParts::of([LivePart::Place])),
            LiveParts::ALL
        );
    }

    #[test]
    fn nothing_is_known_of_a_new_bot() {
        let facts = LiveFacts::new();
        assert_eq!(facts.vitals(), None);
        assert_eq!(facts.place(), None);
        assert_eq!(facts.held(), None);
        assert_eq!(facts.slot(slot(9)), &SlotValue::NotKnown);
        assert!(!facts.inventory_is_whole());
    }

    #[test]
    fn a_whole_inventory_says_which_slots_are_empty() {
        let facts = full();
        assert!(facts.inventory_is_whole());
        assert_eq!(facts.slot(slot(10)), &SlotValue::Empty);
        assert_eq!(facts.slot(slot(9)), &holds("minecraft:dirt", 64));
    }

    /// A container shows the bot's 36 slots, and neither its armour nor its
    /// offhand.
    #[test]
    fn a_slot_nobody_read_is_not_known_and_never_empty() {
        let facts = LiveFacts::new().with_known_slots(
            held(4),
            [
                (slot(9), holds("minecraft:dirt", 64)),
                (slot(36), SlotValue::Empty),
            ],
        );

        assert_eq!(facts.slot(slot(9)), &holds("minecraft:dirt", 64));
        assert_eq!(facts.slot(slot(36)), &SlotValue::Empty);
        assert_eq!(facts.slot(LiveSlot::FIRST), &SlotValue::NotKnown);
        assert_eq!(facts.slot(LiveSlot::LAST), &SlotValue::NotKnown);
        assert_eq!(facts.held(), Some(held(4)));
        assert!(!facts.inventory_is_whole());
    }

    #[test]
    fn a_slot_a_reader_names_as_not_known_is_as_if_it_left_it_out() {
        let named = LiveFacts::new().with_known_slots(
            held(4),
            [(slot(9), SlotValue::Empty), (slot(45), SlotValue::NotKnown)],
        );
        let left_out = LiveFacts::new().with_known_slots(held(4), [(slot(9), SlotValue::Empty)]);

        assert_eq!(named, left_out);
        assert_eq!(named.slot(slot(45)), &SlotValue::NotKnown);
    }

    /// A reader that couldn't read one slot still knows which slot is held.
    #[test]
    fn an_inventory_without_a_known_slot_is_known_by_its_held_slot() {
        let facts = LiveFacts::new().with_known_slots(held(4), []);

        let whole = facts.whole(LiveParts::ALL);

        assert_eq!(whole.held(), Some(held(4)));
        assert_eq!(
            whole.slots().collect::<Vec<_>>(),
            LiveSlot::all()
                .map(|slot| (slot, &SlotValue::NotKnown))
                .collect::<Vec<_>>()
        );
        assert!(!whole.forgotten().contains(LivePart::Inventory));
    }

    #[test]
    fn the_slots_a_reader_knows_replace_what_was_known_before() {
        let facts = full().with_known_slots(held(1), [(slot(10), SlotValue::Empty)]);

        assert_eq!(facts.held(), Some(held(1)));
        assert_eq!(facts.slot(slot(10)), &SlotValue::Empty);
        assert_eq!(facts.slot(slot(9)), &SlotValue::NotKnown);
    }

    #[test]
    fn a_reader_that_knows_every_slot_knows_the_whole_inventory() {
        let known = LiveSlot::all().map(|slot| (slot, SlotValue::Empty));

        let facts = LiveFacts::new().with_known_slots(held(2), known);

        assert_eq!(facts, LiveFacts::new().with_inventory(held(2), []));
        assert!(facts.inventory_is_whole());
    }

    #[rstest]
    #[case::none(None, None)]
    #[case::none_at_all(Some(0), None)]
    #[case::one(Some(1), Some(1))]
    fn a_maximum_of_0_uses_is_no_maximum(#[case] given: Option<u32>, #[case] kept: Option<u32>) {
        let item = item("minecraft:shield", 1).item().clone();
        assert_eq!(LiveItem::new(item, given).max_durability(), kept);
    }

    #[test]
    fn the_whole_of_what_is_known_rebuilds_it() {
        let facts = full();
        let mut viewer = LiveFacts::new();
        viewer.apply(&facts.whole(LiveParts::ALL));
        assert_eq!(viewer, facts);
    }

    #[test]
    fn a_whole_update_names_the_held_slot_and_all_41_slots_each_with_its_value() {
        let facts = beside_a_container(&full());

        let whole = facts.whole(LiveParts::of([LivePart::Inventory]));

        assert!(whole.forgotten().is_empty());
        assert_eq!(whole.held(), Some(held(2)));
        let named: Vec<(LiveSlot, &SlotValue)> = whole.slots().collect();
        let expected: Vec<(LiveSlot, &SlotValue)> = LiveSlot::all()
            .map(|slot| (slot, facts.slot(slot)))
            .collect();
        assert_eq!(named, expected);
        let of = |value: &SlotValue| named.iter().filter(|(_, named)| *named == value).count();
        assert_eq!(of(&SlotValue::NotKnown), 5);
        assert_eq!(of(&SlotValue::Empty), 34);
    }

    #[test]
    fn a_whole_update_forgets_the_parts_nothing_is_known_of() {
        let facts = LiveFacts::new().with_vitals(vitals(20.0, 18));

        let whole = facts.whole(LiveParts::ALL);

        assert_eq!(
            whole,
            LiveUpdate::forgetting(LiveParts::of([LivePart::Place, LivePart::Inventory]))
                .with_vitals(vitals(20.0, 18))
        );
        assert_eq!(
            facts.whole(LiveParts::of([LivePart::Vitals])),
            LiveUpdate::default().with_vitals(vitals(20.0, 18))
        );
    }

    /// Whatever a viewer knew before: nothing has to be forgotten first.
    #[test]
    fn a_whole_update_replaces_an_inventory_it_never_forgets() {
        let now = beside_a_container(&full()).with_vitals(vitals(3.0, 1));
        let mut viewer = LiveFacts::new().with_inventory(
            held(7),
            LiveSlot::all().map(|slot| (slot, item("minecraft:stone", 1))),
        );

        let whole = now.whole(LiveParts::ALL);
        viewer.apply(&whole);

        assert!(whole.forgotten().is_empty());
        assert_eq!(viewer, now);
    }

    /// Every order of `items`.
    fn orders<T: Clone>(items: &[T]) -> Vec<Vec<T>> {
        if items.is_empty() {
            return vec![Vec::new()];
        }
        (0..items.len())
            .flat_map(|first| {
                let mut rest = items.to_vec();
                let first = rest.remove(first);
                orders(&rest).into_iter().map(move |mut order| {
                    order.insert(0, first.clone());
                    order
                })
            })
            .collect()
    }

    #[test]
    fn the_pieces_of_a_whole_update_can_be_applied_in_every_order() {
        let known = beside_a_container(&full());
        let without_a_place = LiveFacts::new()
            .with_vitals(vitals(1.0, 2))
            .with_known_slots(held(0), known.slots.clone());
        let before = [
            LiveFacts::new(),
            full(),
            full().with_inventory(held(8), [(slot(45), item("minecraft:totem", 1))]),
        ];

        for facts in [known, without_a_place] {
            let max = LiveUpdate::default().weight() + 150;
            let pieces = facts.whole(LiveParts::ALL).split_at(max);
            assert!((3..=5).contains(&pieces.len()), "{} pieces", pieces.len());
            for order in orders(&pieces) {
                for before in &before {
                    let mut viewer = before.clone();
                    for piece in &order {
                        viewer.apply(piece);
                    }
                    assert_eq!(viewer, facts, "{order:?}");
                }
            }
        }
    }

    /// A piece of a whole update can come before the one that holds the held
    /// slot.
    #[test]
    fn slots_told_before_the_held_slot_are_known_once_it_comes() {
        let slots = LiveUpdate::default().with_slot(slot(9), holds("minecraft:dirt", 64));
        let mut facts = LiveFacts::new();

        facts.apply(&slots);
        assert_eq!(facts.slot(slot(9)), &SlotValue::NotKnown);
        assert_eq!(
            facts.whole(LiveParts::ALL),
            LiveUpdate::forgetting(LiveParts::ALL)
        );
        assert_eq!(
            full().diff(&facts, LiveParts::of([LivePart::Inventory])),
            LiveUpdate::forgetting(LiveParts::of([LivePart::Inventory]))
        );

        facts.apply(&LiveUpdate::default().with_held(held(3)));
        assert_eq!(facts.slot(slot(9)), &holds("minecraft:dirt", 64));
    }

    #[test]
    fn a_slot_that_is_no_longer_known_is_told_alone() {
        let before = full();
        let after = beside_a_container(&before);

        let opened = before.diff(&after, LiveParts::ALL);
        let closed = after.diff(&before, LiveParts::ALL);

        let mut expected = LiveUpdate::default();
        for slot in worn() {
            expected = expected.with_slot(slot, SlotValue::NotKnown);
        }
        assert_eq!(opened, expected);
        let named: Vec<(u16, &SlotValue)> = closed
            .slots()
            .map(|(slot, value)| (slot.get(), value))
            .collect();
        assert_eq!(
            named,
            [
                (5, &SlotValue::Empty),
                (6, &SlotValue::Empty),
                (7, &SlotValue::Empty),
                (8, &SlotValue::Empty),
                (45, &holds("minecraft:shield", 1)),
            ]
        );
        assert!(closed.forgotten().is_empty());
        assert_eq!(closed.held(), None);
    }

    #[test]
    fn an_update_makes_a_slot_not_known() {
        let mut facts = full();

        facts.apply(&LiveUpdate::default().with_slot(slot(9), SlotValue::NotKnown));

        assert_eq!(facts.slot(slot(9)), &SlotValue::NotKnown);
        assert_eq!(facts.slot(slot(10)), &SlotValue::Empty);
        assert_eq!(facts.held(), Some(held(2)));
        assert!(!facts.inventory_is_whole());
    }

    #[test]
    fn a_diff_holds_only_what_differs() {
        let before = full();
        let after = full().with_vitals(vitals(17.5, 18)).with_inventory(
            held(2),
            [
                (slot(9), item("minecraft:dirt", 63)),
                (slot(38), item("minecraft:diamond_pickaxe", 1)),
            ],
        );

        let update = before.diff(&after, LiveParts::ALL);

        assert_eq!(update.vitals(), Some(vitals(17.5, 18)));
        assert_eq!(update.place(), None);
        assert_eq!(update.held(), None);
        let slots: Vec<(u16, &SlotValue)> = update
            .slots()
            .map(|(slot, value)| (slot.get(), value))
            .collect();
        assert_eq!(
            slots,
            [(9, &holds("minecraft:dirt", 63)), (45, &SlotValue::Empty)]
        );
        assert!(update.forgotten().is_empty());
    }

    #[test]
    fn nothing_differs_between_equal_facts() {
        assert!(full().diff(&full(), LiveParts::ALL).is_empty());
    }

    #[test]
    fn a_diff_leaves_out_the_parts_nobody_asked_for() {
        let update = LiveFacts::new().diff(&full(), LiveParts::of([LivePart::Vitals]));
        assert_eq!(update.vitals(), Some(vitals(20.0, 18)));
        assert_eq!(update.place(), None);
        assert_eq!(update.held(), None);
        assert_eq!(update.slots().count(), 0);
    }

    #[test]
    fn what_is_no_longer_known_is_forgotten() {
        let before = full();
        let after = LiveFacts::new().with_vitals(vitals(20.0, 18));

        let update = before.diff(&after, LiveParts::ALL);

        assert_eq!(
            update.forgotten(),
            LiveParts::of([LivePart::Place, LivePart::Inventory])
        );
        let mut viewer = before;
        viewer.apply(&update);
        assert_eq!(viewer, after);
    }

    #[test]
    fn an_update_forgets_before_it_sets() {
        let mut facts = full();
        let update = LiveUpdate::forgetting(LiveParts::of([LivePart::Inventory]))
            .with_held(held(7))
            .with_slot(slot(9), SlotValue::Empty);

        facts.apply(&update);

        assert_eq!(facts.held(), Some(held(7)));
        assert_eq!(facts.slot(slot(9)), &SlotValue::Empty);
        assert_eq!(facts.slot(slot(38)), &SlotValue::NotKnown);
        assert_eq!(facts.vitals(), Some(vitals(20.0, 18)));
    }

    #[test]
    fn only_some_parts_are_as_if_the_rest_was_never_known() {
        let facts = full().only(LiveParts::of([LivePart::Place]));
        assert_eq!(facts.vitals(), None);
        assert!(facts.place().is_some());
        assert_eq!(facts.held(), None);
        assert_eq!(facts.slot(slot(9)), &SlotValue::NotKnown);
    }

    #[test]
    fn a_later_update_replaces_an_earlier_ones_values() {
        let mut first = LiveUpdate::default()
            .with_vitals(vitals(10.0, 10))
            .with_slot(slot(9), holds("minecraft:dirt", 1))
            .with_slot(slot(10), holds("minecraft:stone", 2))
            .with_slot(slot(11), holds("minecraft:stone", 3))
            .with_slot(slot(12), SlotValue::NotKnown);
        let later = LiveUpdate::default()
            .with_vitals(vitals(9.0, 10))
            .with_slot(slot(9), SlotValue::Empty)
            .with_slot(slot(11), SlotValue::NotKnown)
            .with_slot(slot(12), SlotValue::Empty);

        first.merge(later);

        assert_eq!(first.vitals(), Some(vitals(9.0, 10)));
        let slots: Vec<(u16, &SlotValue)> = first
            .slots()
            .map(|(slot, value)| (slot.get(), value))
            .collect();
        assert_eq!(
            slots,
            [
                (9, &SlotValue::Empty),
                (10, &holds("minecraft:stone", 2)),
                (11, &SlotValue::NotKnown),
                (12, &SlotValue::Empty),
            ]
        );
    }

    #[test]
    fn a_later_forgetting_takes_the_earlier_values_with_it() {
        let mut first = LiveUpdate::default()
            .with_place(place(1.0, "minecraft:overworld"))
            .with_held(held(1))
            .with_slot(slot(9), holds("minecraft:dirt", 1));
        let later = LiveUpdate::forgetting(LiveParts::of([LivePart::Inventory]));

        first.merge(later);

        assert!(first.place().is_some());
        assert_eq!(first.held(), None);
        assert_eq!(first.slots().count(), 0);
        assert_eq!(first.forgotten(), LiveParts::of([LivePart::Inventory]));
    }

    #[test]
    fn an_empty_update_is_no_message() {
        assert_eq!(LiveUpdate::default().split(), []);
    }

    #[test]
    fn an_update_that_fits_is_one_message() {
        let update = LiveFacts::new().diff(&full(), LiveParts::ALL);
        assert_eq!(update.clone().split(), [update]);
    }

    #[test]
    fn a_heavy_update_is_cut_into_messages_that_each_fit() {
        let update = LiveFacts::new().diff(&full(), LiveParts::ALL);
        let one_item = item("minecraft:dirt", 64).weight();
        let max = LiveUpdate::default().weight() + one_item * 3;

        let pieces = update.clone().split_at(max);

        assert!(pieces.len() > 1, "{} pieces", pieces.len());
        for piece in &pieces {
            assert!(piece.weight() <= max, "{} > {max}", piece.weight());
        }
        let mut viewer = LiveFacts::new();
        for piece in &pieces {
            viewer.apply(piece);
        }
        assert_eq!(viewer, full());
    }

    #[test]
    fn a_slot_heavier_than_a_message_travels_alone() {
        let update = LiveUpdate::default()
            .with_slot(slot(9), holds("minecraft:dirt", 1))
            .with_slot(slot(10), SlotValue::NotKnown);

        let pieces = update.split_at(1);

        assert_eq!(
            pieces,
            [
                LiveUpdate::default().with_slot(slot(9), holds("minecraft:dirt", 1)),
                LiveUpdate::default().with_slot(slot(10), SlotValue::NotKnown),
            ]
        );
    }

    #[test]
    fn a_slot_that_is_not_known_weighs_what_an_empty_one_does() {
        let of = |value| LiveUpdate::default().with_slot(slot(9), value).weight();

        assert_eq!(of(SlotValue::NotKnown), of(SlotValue::Empty));
        assert!(of(SlotValue::Empty) > LiveUpdate::default().weight());
        assert_eq!(
            of(holds("minecraft:dirt", 1)),
            of(SlotValue::Empty) + item("minecraft:dirt", 1).weight()
        );
    }

    #[test]
    fn an_update_that_says_only_that_a_slot_is_not_known_is_a_message() {
        let update = LiveUpdate::default().with_slot(slot(45), SlotValue::NotKnown);

        assert!(!update.is_empty());
        assert_eq!(update.clone().split(), [update]);
    }

    #[test]
    fn an_item_weighs_at_least_its_texts() {
        let plain = item("minecraft:dirt", 1);
        let named = LiveItem::new(
            plain
                .item()
                .clone()
                .named("A very long name of a shovel")
                .with_lore(["line one", "line two"]),
            Some(250),
        );
        assert!(plain.weight() >= "minecraft:dirt".len());
        assert!(
            named.weight() >= plain.weight() + "A very long name of a shovel".len() + 16,
            "{} against {}",
            named.weight(),
            plain.weight()
        );
    }

    /// The heaviest item there is: its texts as long and as wide as they can
    /// be, a potion, and every enchantment an item keeps, each identifier
    /// 128 characters long and each level the highest.
    fn heaviest() -> LiveItem {
        let wide = |chars: usize| "𝕏".repeat(chars);
        let enchantments: Vec<(String, i32)> = (0..Enchantments::MAX)
            .map(|n| {
                let id = format!("minecraft:{}{n:02}", "e".repeat(116));
                (id, i32::from(Enchantments::MAX_LEVEL))
            })
            .collect();
        let named = || enchantments.iter().map(|(id, level)| (id.as_str(), *level));
        let item = Item::new(
            id("minecraft:lingering_potion"),
            NonZeroU32::MAX,
            ItemData::new(Vec::new()),
        )
        .with_durability(Some(u32::MAX))
        .named(&wide(Item::MAX_NAME))
        .with_lore(vec![wide(Lore::MAX_LINE); Lore::MAX_LINES])
        .with_potion(Some(&format!("minecraft:{}", "p".repeat(118))))
        .with_enchantments(named())
        .with_stored_enchantments(named());
        // What an item doesn't take, it leaves out: what this one is here
        // for is checked, not assumed.
        assert_eq!(item.name().as_str().len(), 4 * Item::MAX_NAME);
        assert_eq!(item.lore().lines().len(), Lore::MAX_LINES);
        assert_eq!(item.potion().map(|potion| potion.as_str().len()), Some(128));
        assert_eq!(item.enchantments().len(), Enchantments::MAX);
        assert_eq!(item.stored_enchantments().len(), Enchantments::MAX);
        LiveItem::new(item, Some(u32::MAX))
    }

    #[test]
    fn the_heaviest_item_fits_into_a_message_many_times() {
        let weight = heaviest().weight();
        assert!(weight * 3 <= LiveUpdate::MAX_WEIGHT, "{weight}");
    }

    fn item_strategy() -> impl Strategy<Value = LiveItem> {
        let names = prop::sample::select(vec![
            "minecraft:dirt",
            "minecraft:stone",
            "minecraft:diamond_sword",
        ]);
        (names, 1_u32..=64).prop_map(|(name, count)| item(name, count))
    }

    /// Any of the three values known or not.
    fn vitals_strategy() -> impl Strategy<Value = Vitals> {
        let health = prop::option::of(0.0_f32..=40.0)
            .prop_map(|points| points.map(|points| Health::try_new(points).unwrap()));
        let max_health = prop::option::of(0.5_f32..=40.0)
            .prop_map(|points| points.map(|points| MaxHealth::try_new(points).unwrap()));
        let food = prop::option::of(0_u8..=20)
            .prop_map(|points| points.map(|points| Food::try_new(points).unwrap()));
        (health, max_health, food).prop_map(|(health, max_health, food)| Vitals {
            health,
            max_health,
            food,
        })
    }

    fn place_strategy() -> impl Strategy<Value = Place> {
        (-100.0_f64..100.0).prop_map(|x| place(x, "minecraft:overworld"))
    }

    /// A slot's value: an item, empty or not known.
    fn value_strategy() -> impl Strategy<Value = SlotValue> {
        prop_oneof![
            item_strategy().prop_map(SlotValue::Item),
            Just(SlotValue::Empty),
            Just(SlotValue::NotKnown),
        ]
    }

    /// Some slots, each with any of the three values.
    fn slots_strategy() -> impl Strategy<Value = BTreeMap<LiveSlot, SlotValue>> {
        let one = ((5_u16..=45).prop_map(slot), value_strategy());
        prop::collection::vec(one, 0..12).prop_map(BTreeMap::from_iter)
    }

    /// Facts of which anything may be unknown: the inventory not at all,
    /// some of its slots or a few of them not, or wholly known, and each of
    /// the vitals known or not.
    fn facts_strategy() -> impl Strategy<Value = LiveFacts> {
        let inventory = prop_oneof![
            Just(LiveFacts::new()),
            ((0_u8..=8).prop_map(held), slots_strategy())
                .prop_map(|(selected, slots)| LiveFacts::new().with_known_slots(selected, slots)),
            ((0_u8..=8).prop_map(held), slots_strategy()).prop_map(|(selected, slots)| {
                let known = LiveSlot::all().map(|slot| {
                    let value = slots.get(&slot).cloned();
                    (slot, value.unwrap_or(SlotValue::Empty))
                });
                LiveFacts::new().with_known_slots(selected, known)
            }),
            ((0_u8..=8).prop_map(held), slots_strategy()).prop_map(|(selected, slots)| {
                let filled = slots.into_iter().filter_map(|(slot, value)| match value {
                    SlotValue::Item(item) => Some((slot, item)),
                    SlotValue::Empty | SlotValue::NotKnown => None,
                });
                LiveFacts::new().with_inventory(selected, filled)
            }),
        ];
        (
            inventory,
            prop::option::of(vitals_strategy()),
            prop::option::of(place_strategy()),
        )
            .prop_map(|(mut facts, vitals, place)| {
                facts.vitals = vitals;
                facts.place = place;
                facts
            })
    }

    /// Any update, whether a diff would make it or not: it may forget any
    /// part and name values of the same one.
    fn update_strategy() -> impl Strategy<Value = LiveUpdate> {
        (
            parts_strategy(),
            prop::option::of(vitals_strategy()),
            prop::option::of(place_strategy()),
            prop::option::of((0_u8..=8).prop_map(held)),
            slots_strategy(),
        )
            .prop_map(|(forgotten, vitals, place, held, slots)| LiveUpdate {
                forgotten,
                vitals,
                place,
                held,
                slots,
            })
    }

    /// Facts as any updates leave them: also ones that heard of slots before
    /// they heard which one is held.
    fn reached_strategy() -> impl Strategy<Value = LiveFacts> {
        (facts_strategy(), prop::option::of(update_strategy())).prop_map(|(mut facts, update)| {
            if let Some(update) = update {
                facts.apply(&update);
            }
            facts
        })
    }

    fn parts_strategy() -> impl Strategy<Value = LiveParts> {
        (0_u8..8).prop_map(|bits| {
            LiveParts::of(
                LivePart::ALL
                    .into_iter()
                    .filter(|part| bits & part.bit() != 0),
            )
        })
    }

    proptest! {
        #[test]
        fn applying_a_diff_gives_the_newer_facts_parts(
            before in reached_strategy(),
            after in facts_strategy(),
            parts in parts_strategy(),
        ) {
            let mut viewer = before.only(parts);
            viewer.apply(&before.diff(&after, parts));
            prop_assert_eq!(viewer, after.only(parts));
        }

        /// A part is forgotten only when nothing of it is known any more, so
        /// no update forgets what it then tells.
        #[test]
        fn a_diff_and_a_whole_update_forget_only_a_part_nothing_is_known_of(
            before in reached_strategy(),
            after in facts_strategy(),
            parts in parts_strategy(),
        ) {
            let known = LiveParts::of(
                [
                    (LivePart::Vitals, after.vitals().is_some()),
                    (LivePart::Place, after.place().is_some()),
                    (LivePart::Inventory, after.held().is_some()),
                ]
                .into_iter()
                .filter_map(|(part, known)| known.then_some(part)),
            );
            for part in parts.iter() {
                let whole = after.whole(parts).forgotten().contains(part);
                prop_assert_eq!(whole, !known.contains(part), "{:?}", part);
                let diff = before.diff(&after, parts).forgotten().contains(part);
                prop_assert!(!(diff && known.contains(part)), "{:?}", part);
            }
        }

        #[test]
        fn a_whole_update_gives_its_facts_whatever_was_known_and_in_any_order(
            before in reached_strategy(),
            facts in facts_strategy(),
            parts in parts_strategy(),
            max in 1_usize..2_000,
            order in prop::collection::vec(any::<u32>(), LiveSlot::COUNT + 1),
        ) {
            let pieces = facts.whole(parts).split_at(max);
            prop_assert!(pieces.len() <= order.len(), "{} pieces", pieces.len());
            let mut pieces: Vec<(u32, LiveUpdate)> = order.into_iter().zip(pieces).collect();
            pieces.sort_by_key(|(place, _)| *place);

            let mut viewer = before.clone();
            for (_, piece) in &pieces {
                viewer.apply(piece);
            }

            prop_assert_eq!(viewer.only(parts), facts.only(parts));
            let others = LiveParts::of(LivePart::ALL.into_iter().filter(|part| !parts.contains(*part)));
            prop_assert_eq!(viewer.only(others), before.only(others));
        }

        #[test]
        fn merging_two_updates_is_applying_them_in_turn(
            start in facts_strategy(),
            middle in facts_strategy(),
            end in facts_strategy(),
        ) {
            let first = start.diff(&middle, LiveParts::ALL);
            let second = middle.diff(&end, LiveParts::ALL);
            let mut in_turn = start.clone();
            in_turn.apply(&first);
            in_turn.apply(&second);

            let mut merged = first;
            merged.merge(second);
            let mut at_once = start;
            at_once.apply(&merged);

            prop_assert_eq!(&at_once, &in_turn);
            prop_assert_eq!(at_once, end);
        }

        #[test]
        fn merging_any_two_updates_is_applying_them_in_turn(
            start in reached_strategy(),
            first in update_strategy(),
            second in update_strategy(),
        ) {
            let mut in_turn = start.clone();
            in_turn.apply(&first);
            in_turn.apply(&second);

            let mut merged = first;
            merged.merge(second);
            let mut at_once = start;
            at_once.apply(&merged);

            prop_assert_eq!(at_once, in_turn);
        }

        #[test]
        fn the_pieces_of_a_diff_give_the_newer_facts(
            before in reached_strategy(),
            after in facts_strategy(),
            max in 1_usize..2_000,
        ) {
            let mut by_pieces = before.clone();
            for piece in before.diff(&after, LiveParts::ALL).split_at(max) {
                by_pieces.apply(&piece);
            }

            prop_assert_eq!(by_pieces, after);
        }

        #[test]
        fn the_pieces_of_any_update_in_turn_give_what_the_update_gives(
            before in reached_strategy(),
            update in update_strategy(),
            max in 1_usize..2_000,
        ) {
            let mut whole = before.clone();
            whole.apply(&update);

            let mut by_pieces = before;
            for (index, piece) in update.split_at(max).iter().enumerate() {
                prop_assert!(!piece.is_empty());
                prop_assert!(piece.weight() <= max || piece.slots().count() <= 1);
                prop_assert!(index == 0 || piece.forgotten().is_empty());
                by_pieces.apply(piece);
            }

            prop_assert_eq!(by_pieces, whole);
        }
    }
}
