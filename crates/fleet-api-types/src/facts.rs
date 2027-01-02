//! A bot's live facts (Plan.md P18.7; ADR-0063): its health and hunger,
//! where it stands, and what it carries, while a page of the app shows them.
//!
//! # Watching
//! `PUT /api/v1/events/watch` takes a [`WatchRequest`]: the bots this
//! session watches from now on, each with the [`FactsPart`]s a page shows.
//! - **It replaces the session's whole watch:** a bot the request leaves
//!   out is no longer watched, and an empty list ends the watch.
//! - **It's a lease.** The answer's `expires_in` says how many seconds the
//!   watch lasts, at most [`WATCH_LEASE_SECS`]; the client sends the same
//!   request again before they're over, for as long as a page shows the
//!   facts. A watch nobody renews ends by itself, so no bot reads its
//!   facts for a page that's gone.
//! - **The cheap part for many bots, the others for one:** at most
//!   [`WATCH_MAX_BOTS`] bots, and `place` or `inventory` for at most
//!   [`WATCH_MAX_CLOSE`] of them. A person may see more bots than that: a
//!   page watches the ones on screen.
//! - **`vitals` and `inventory` need View on the bot, `place` needs Manage:**
//!   coordinates tell where a base is. A bot the caller can't see at all is
//!   404 for the whole request. After that, `place` for a bot they see but
//!   don't manage is 403 for the whole request.
//! - **The answer holds the facts as they're known now,** whole
//!   ([`WatchResponse`]).
//! - **A refused request changes nothing:** the watch before it runs on until
//!   its lease ends.
//! - **One request at a time:** a client waits for the answer before it sends
//!   the next.
//! - **On 404** a bot it named is gone for it, and the answer doesn't say
//!   which. The client reads its bots list again and sends the watch without
//!   the missing ones.
//! - **On 403** the person doesn't manage the bot it named with `place`. The
//!   client sends the watch without that part.
//!
//! # The events
//! While a session watches, every events socket of it gets `bot_facts`
//! frames ([`EventMessage`](crate::events::EventMessage)), each with one
//! bot's [`BotFacts`]. **They carry values, never steps:** the value each
//! changed thing has now. So the server may merge two frames into one, and
//! never drops one unsaid: a socket that falls behind gets `resync`.
//!
//! How a client reads them (ADR-0063, F6; `docs/ui-contract.md` says the
//! same):
//! - **First the answer, then the frames.** The watch's answer is what the
//!   page shows. Frames that arrive after the request was sent are applied on
//!   top of it, in the order they come, as with everything fetched beside the
//!   events socket. After `resync` the client sends the watch again and takes
//!   its answer.
//! - **`vitals`, `place`, `held` and each slot are each one value, replaced
//!   whole.** A frame with `vitals` that leaves out `food` says that food
//!   isn't known now. What a frame doesn't name at all didn't change.
//! - **A slot it names is one of three things:** `unknown: true` is not
//!   known, never empty; else with an `item` it holds that; else it's empty.
//! - **`forgotten` names the parts nothing is known of any more:** the bot
//!   left its world, its agent went away, or an update couldn't be kept on its
//!   way. The client forgets them first and takes the frame's values after. A
//!   single slot that isn't known any more is named in `slots`, and the rest
//!   of the inventory stays.
//! - **The one `forgotten` for a reason of rights is `place`:** a viewer who
//!   loses Manage on the bot while they watch is sent `forgotten: ["place"]`
//!   for it at once, and no place after it. The rest of their watch goes on.
//! - **The server never sends `forgotten` because a watch ended or changed.**
//!   A client drops what it stopped watching by itself, and ignores a frame
//!   for a bot, or a part, that its latest request doesn't name.
//! - **No frame names a bot the person may no longer see.** `bot_removed` ends
//!   that bot's facts on the client.
//! - **What isn't known is absent,** never a 0 or a 20 that looks real; a slot
//!   that isn't known says so itself.
//!
//! # Who watches the live view
//! For the owner of the bot's account, the answer to a watch with `place` or
//! `inventory` also names who watches that bot's live view now
//! ([`WatchedBot::watchers`]), and a `bot_watchers` event each change of it
//! (ADR-0081; the [`events`](crate::events) module says who is named). Like the
//! facts, the answer comes first and the events after it. For anybody else the
//! answer leaves it out, and so it does while nobody watches.
//!
//! # The inventory
//! A bot's own slots, numbered as its inventory screen numbers them:
//! 5 to 8 the armor from the head down, 9 to 35 the main rows, 36 to 44 the
//! hotbar, 45 the offhand. `held` is the hotbar slot in the bot's hand, 0 to
//! 8, so its item is slot `36 + held`. Every item is one a script reads
//! ([`BotScreenItem`]): each text in it is a Minecraft server's, cleaned and
//! bounded by fleet-core, and shown as plain text.
//!
//! While the bot has a chest or another container open, its armor and its
//! offhand are not known: a server says nothing of them until it closes.
//! `docs/ui-contract.md` says how a page shows a slot that isn't known.

use std::collections::BTreeSet;

use fleet_core::live::{
    Food, Health, LiveItem, LivePart, LiveParts, LiveSlot, LiveUpdate, MaxHealth, SlotValue,
};
use fleet_core::mode::HotbarSlot;
use garde::Validate;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use utoipa::openapi::RefOr;
use utoipa::openapi::schema::{ObjectBuilder, Schema, Type};
use utoipa::{PartialSchema as _, ToSchema};

use crate::auth::USERNAME_MAX_CHARS;
use crate::ids::{BotId, id_schema};
use crate::int::integer_schema;
use crate::live_view::watchers_schema;
use crate::open::{Open, OpenEnum};
use crate::screen::{self, BotScreenItem, SCREEN_ID_MAX_CHARS};
use crate::text::BoundedText;

/// The most bots one session watches at once.
pub const WATCH_MAX_BOTS: usize = 256;
/// The most bots one session watches with more than their vitals: a
/// place and an inventory are for the one bot a page is open on.
pub const WATCH_MAX_CLOSE: usize = 1;
/// The longest a watch lasts without being sent again, in seconds.
pub const WATCH_LEASE_SECS: u32 = 30;
/// The heaviest [`LiveUpdate`] one `bot_facts` frame carries: the server
/// cuts a heavier one with [`LiveUpdate::split_at`] and sends the pieces in
/// order. One item never weighs more, so every piece fits.
pub const FACTS_EVENT_MAX_WEIGHT: usize = 24 * 1024;
/// The most bytes of one `bot_facts` frame: half of what the server buffers
/// for a socket before a send waits.
pub const FACTS_EVENT_MAX_BYTES: usize = 64 * 1024;
/// The most bytes of a watch's answer: what `fleet-client` reads of any
/// response.
pub const WATCH_RESPONSE_MAX_BYTES: usize = 1024 * 1024;

/// A part of a bot's live facts.
/// This union lists the values this version knows; a newer server may send
/// others, so code that branches on one always keeps a default branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum FactsPart {
    /// Health and hunger: cheap, for many bots at once.
    Vitals,
    /// Where the bot stands, where it looks and in which dimension. It needs
    /// Manage on the bot.
    Place,
    /// The bot's own slots and the hotbar slot in its hand.
    Inventory,
}

impl OpenEnum for FactsPart {
    const ALL: &'static [Self] = &[Self::Vitals, Self::Place, Self::Inventory];

    fn as_str(self) -> &'static str {
        match self {
            Self::Vitals => "vitals",
            Self::Place => "place",
            Self::Inventory => "inventory",
        }
    }
}

impl From<LivePart> for FactsPart {
    fn from(part: LivePart) -> Self {
        match part {
            LivePart::Vitals => Self::Vitals,
            LivePart::Place => Self::Place,
            LivePart::Inventory => Self::Inventory,
        }
    }
}

impl From<FactsPart> for LivePart {
    fn from(part: FactsPart) -> Self {
        match part {
            FactsPart::Vitals => Self::Vitals,
            FactsPart::Place => Self::Place,
            FactsPart::Inventory => Self::Inventory,
        }
    }
}

/// `PUT /events/watch`: the bots this session watches from now on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Validate, TS, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct WatchRequest {
    /// The bots, each once, at most 256, and at most one of them with
    /// `place` or `inventory`. `[]` ends the watch.
    #[garde(custom(valid_watch))]
    pub bots: Vec<WatchBotRequest>,
}

/// One bot of a watch, and what of it a page shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct WatchBotRequest {
    /// The bot: one the caller may see, and manage if `parts` names
    /// `place`.
    #[ts(as = "String")]
    #[schema(schema_with = id_schema)]
    pub bot_id: BotId,
    /// The parts, one to three, each once.
    pub parts: Vec<FactsPart>,
}

impl WatchRequest {
    /// The watch as fleet-core names it: each bot with its parts, in the
    /// request's order. It reads a request that passed its rules.
    #[must_use]
    pub fn watches(&self) -> Vec<(BotId, LiveParts)> {
        self.bots
            .iter()
            .map(|bot| (bot.bot_id, bot.live_parts()))
            .collect()
    }
}

impl WatchBotRequest {
    /// Its parts as fleet-core names them; one named twice is there once.
    fn live_parts(&self) -> LiveParts {
        LiveParts::of(self.parts.iter().copied().map(LivePart::from))
    }

    /// Whether it asks for more than the bot's vitals.
    fn is_close(&self) -> bool {
        let parts = self.live_parts();
        parts.contains(LivePart::Place) || parts.contains(LivePart::Inventory)
    }
}

/// The garde rule of a watch's bots. Each message names the rule, never a
/// value.
fn valid_watch<C>(bots: &[WatchBotRequest], _context: &C) -> garde::Result {
    if bots.len() > WATCH_MAX_BOTS {
        return Err(garde::Error::new("must name at most 256 bots"));
    }
    let mut named = BTreeSet::new();
    if !bots.iter().all(|bot| named.insert(bot.bot_id)) {
        return Err(garde::Error::new("must name each bot once"));
    }
    let whole = |bot: &WatchBotRequest| {
        !bot.parts.is_empty() && bot.live_parts().iter().count() == bot.parts.len()
    };
    if !bots.iter().all(whole) {
        return Err(garde::Error::new(
            "must name one to three parts for each bot, each once",
        ));
    }
    if bots.iter().filter(|bot| bot.is_close()).count() > WATCH_MAX_CLOSE {
        return Err(garde::Error::new(
            "must name `place` or `inventory` for at most 1 bot",
        ));
    }
    Ok(())
}

/// What became of one bot of a watch.
/// This union lists the values this version knows; a newer server may send
/// others, so code that branches on one always keeps a default branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum WatchStatus {
    /// It's watched: its facts come while it's in a world on a live agent,
    /// and from then on if it isn't yet.
    Watching,
    /// Its agent runs a version that can't send facts: it needs the next
    /// release. Nothing comes for this bot.
    AgentTooOld,
}

impl OpenEnum for WatchStatus {
    const ALL: &'static [Self] = &[Self::Watching, Self::AgentTooOld];

    fn as_str(self) -> &'static str {
        match self {
            Self::Watching => "watching",
            Self::AgentTooOld => "agent_too_old",
        }
    }
}

/// `PUT /events/watch`'s answer: how long the watch lasts, and each bot's
/// facts as they're known now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, ToSchema)]
pub struct WatchResponse {
    /// How many seconds the watch lasts unless it's sent again.
    #[schema(schema_with = integer_schema::<0, WATCH_LEASE_SECS>)]
    pub expires_in: u32,
    /// The request's bots, in its order.
    pub bots: Vec<WatchedBot>,
}

/// One watched bot: whether its facts come, and what is known of it now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, ToSchema)]
pub struct WatchedBot {
    /// The bot.
    #[ts(as = "String")]
    #[schema(schema_with = id_schema)]
    pub bot_id: BotId,
    /// Whether its facts come.
    #[ts(as = "WatchStatus")]
    #[schema(value_type = WatchStatus)]
    pub status: Open<WatchStatus>,
    /// The watched parts as they're known now, whole: what it leaves out
    /// isn't known. `forgotten` may name such a part too.
    pub facts: BotFacts,
    /// The usernames of who watches the bot's live view now, without the
    /// caller's own: for the owner of the bot's account alone, and only while
    /// they watch the bot with `place` or `inventory`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    #[schema(schema_with = watchers_schema, nullable = false, required = false)]
    pub watchers: Vec<BoundedText<USERNAME_MAX_CHARS>>,
}

/// A bot's live facts: in a watch's answer whole, in a `bot_facts` event
/// what changed. The module's docs say how a client reads each.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS, ToSchema)]
pub struct BotFacts {
    /// The parts nothing is known of any more. A client forgets them before
    /// it applies the rest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<FactsPart>>", optional)]
    #[schema(value_type = Vec<FactsPart>, nullable = false, required = false)]
    pub forgotten: Vec<Open<FactsPart>>,
    /// Health and hunger.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schema(nullable = false)]
    pub vitals: Option<BotVitals>,
    /// Where the bot stands and looks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schema(nullable = false)]
    pub place: Option<BotPlace>,
    /// The hotbar slot in the bot's hand, 0 to 8: its item is slot
    /// `36 + held`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schema(schema_with = integer_schema::<0, 8>, nullable = false)]
    pub held: Option<u8>,
    /// The slots it names, each as it is now.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<BotFactsSlot>>", optional)]
    #[schema(nullable = false, required = false)]
    pub slots: Vec<BotFactsSlot>,
}

/// A bot's health and hunger: one value, replaced whole. What it leaves out
/// isn't known now.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS, ToSchema)]
pub struct BotVitals {
    /// Health in half hearts, at least 0. It has no upper bound: a server
    /// can give a player more than ten hearts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schema(schema_with = health_schema, nullable = false)]
    pub health: Option<f32>,
    /// The most health the bot can have now, in half hearts, above 0. The
    /// health may be larger for a moment: a server sends the two apart. So a
    /// bar is drawn against this, or against the health where that is larger;
    /// where this is left out, against 20 or the health, whichever is larger.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schema(schema_with = max_health_schema, nullable = false)]
    pub max_health: Option<f32>,
    /// Hunger in half drumsticks, 0 to 20.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schema(schema_with = integer_schema::<0, 20>, nullable = false)]
    pub food: Option<u8>,
}

/// Where a bot stands and looks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, ToSchema)]
pub struct BotPlace {
    /// East of the world's origin, in blocks.
    #[schema(schema_with = plain_number_schema)]
    pub x: f64,
    /// Its feet's height, in blocks.
    #[schema(schema_with = plain_number_schema)]
    pub y: f64,
    /// South of the world's origin, in blocks.
    #[schema(schema_with = plain_number_schema)]
    pub z: f64,
    /// The direction it looks, in degrees, as the server counts it.
    #[schema(schema_with = plain_number_schema)]
    pub yaw: f32,
    /// How far it looks down (positive) or up, in degrees.
    #[schema(schema_with = plain_number_schema)]
    pub pitch: f32,
    /// The dimension's registry identifier: `minecraft:overworld`.
    #[ts(type = "string")]
    #[schema(schema_with = BoundedText::<SCREEN_ID_MAX_CHARS>::schema)]
    pub dimension: BoundedText<SCREEN_ID_MAX_CHARS>,
}

/// One of a bot's own slots, as it is now: not known if `unknown` is true,
/// else its `item`, else empty.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, ToSchema)]
pub struct BotFactsSlot {
    /// Its number, 5 to 45, as the bot's inventory screen numbers it.
    #[schema(schema_with = integer_schema::<5, 45>)]
    pub slot: u16,
    /// What it holds; left out when it's empty, and when it isn't known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schema(nullable = false)]
    pub item: Option<BotScreenItem>,
    /// The uses its item has when new, at least 1, for an item that wears:
    /// beside the item's `durability`, how worn it is. The `durability` may
    /// be larger than it: a server sets each on its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schema(schema_with = integer_schema::<1, { u32::MAX }>, nullable = false)]
    pub max_durability: Option<u32>,
    /// Whether what it holds isn't known now; left out unless true. It's
    /// never the same as empty: a server says nothing of a bot's armor and
    /// its offhand while a container is open.
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub unknown: bool,
}

impl From<&LiveUpdate> for BotFacts {
    fn from(update: &LiveUpdate) -> Self {
        Self {
            forgotten: update
                .forgotten()
                .iter()
                .map(|part| FactsPart::from(part).into())
                .collect(),
            vitals: update.vitals().map(|vitals| BotVitals {
                health: vitals.health.map(Health::get),
                max_health: vitals.max_health.map(MaxHealth::get),
                food: vitals.food.map(Food::get),
            }),
            place: update.place().map(|place| {
                let at = place.position();
                BotPlace {
                    x: at.x(),
                    y: at.y(),
                    z: at.z(),
                    yaw: place.yaw(),
                    pitch: place.pitch(),
                    dimension: BoundedText::new(place.dimension().as_str()),
                }
            }),
            held: update.held().map(HotbarSlot::get),
            slots: update
                .slots()
                .map(|(slot, value)| BotFactsSlot::new(slot, value))
                .collect(),
        }
    }
}

impl BotFactsSlot {
    /// What `slot` holds now.
    fn new(slot: LiveSlot, value: &SlotValue) -> Self {
        let (item, unknown) = match value {
            SlotValue::Item(item) => (Some(item), false),
            SlotValue::Empty => (None, false),
            SlotValue::NotKnown => (None, true),
        };
        Self {
            slot: slot.get(),
            item: item.map(|item| screen::item(item.item())),
            max_durability: item.and_then(LiveItem::max_durability),
            unknown,
        }
    }
}

/// Any number: a coordinate or an angle without a range of its own.
fn plain_number_schema() -> RefOr<Schema> {
    ObjectBuilder::new().schema_type(Type::Number).into()
}

/// A number of at least 0 without a maximum: fleet-core's [`Health`].
fn health_schema() -> RefOr<Schema> {
    ObjectBuilder::new()
        .schema_type(Type::Number)
        .minimum(Some(0))
        .into()
}

/// A number above 0 without a maximum: fleet-core's [`MaxHealth`].
fn max_health_schema() -> RefOr<Schema> {
    ObjectBuilder::new()
        .schema_type(Type::Number)
        .exclusive_minimum(Some(0))
        .into()
}

#[cfg(test)]
mod tests {
    use core::num::NonZeroU32;

    use fleet_core::live::{LiveFacts, Place, Vitals};
    use fleet_core::script::Position;
    use fleet_core::script::menu::{Enchantments, Item, ItemData, Lore};
    use rstest::rstest;
    use serde_json::json;

    use super::*;
    use crate::events::EventMessage;
    use crate::live_view::LIVE_VIEW_MAX_VIEWERS;

    fn id(n: u128) -> String {
        format!("0190a5b0-0000-7000-8000-{n:012x}")
    }

    fn bot(n: u128) -> BotId {
        serde_json::from_value(json!(id(n))).unwrap()
    }

    fn vitals_of(bots: usize) -> Vec<WatchBotRequest> {
        (0..bots)
            .map(|n| WatchBotRequest {
                bot_id: bot(u128::try_from(n).unwrap()),
                parts: vec![FactsPart::Vitals],
            })
            .collect()
    }

    fn close(n: u128, parts: &[FactsPart]) -> WatchBotRequest {
        WatchBotRequest {
            bot_id: bot(n),
            parts: parts.to_vec(),
        }
    }

    fn problems(request: &WatchRequest) -> Vec<(String, String)> {
        request.validate().map_or_else(
            |report| {
                report
                    .iter()
                    .map(|(path, error)| (path.to_string(), error.message().to_owned()))
                    .collect()
            },
            |()| Vec::new(),
        )
    }

    fn sword() -> Item {
        Item::new(
            "minecraft:diamond_sword".parse().unwrap(),
            NonZeroU32::new(1).unwrap(),
            ItemData::new(Vec::new()),
        )
        .with_durability(Some(1500))
        .named("Blade")
        .with_lore(["Sharp"])
        .with_enchantments([("minecraft:sharpness", 5)])
    }

    fn place() -> Place {
        Place::try_new(
            Position::try_new(10.5, 64.0, -3.25).unwrap(),
            90.0,
            -12.5,
            "minecraft:the_nether".parse().unwrap(),
        )
        .unwrap()
    }

    /// An item with the widest numbers, a potion and as many enchantments as
    /// an item keeps: its name and `lines` lines of lore are made of
    /// `fill`, and `id` names a potion and an enchantment by a number from 0
    /// to 15.
    fn laden(fill: char, lines: usize, id: impl Fn(usize) -> String) -> LiveItem {
        let text = |chars: usize| fill.to_string().repeat(chars);
        let enchantments: Vec<(String, i32)> = (0..Enchantments::MAX)
            .map(|n| (id(n), i32::from(Enchantments::MAX_LEVEL)))
            .collect();
        let named = || enchantments.iter().map(|(id, level)| (id.as_str(), *level));
        let item = Item::new(
            "minecraft:lingering_potion".parse().unwrap(),
            NonZeroU32::MAX,
            ItemData::new(Vec::new()),
        )
        .with_durability(Some(u32::MAX))
        .named(&text(Item::MAX_NAME))
        .with_lore(vec![text(Lore::MAX_LINE); lines])
        .with_potion(Some(&id(0)))
        .with_enchantments(named())
        .with_stored_enchantments(named());
        // fleet-core leaves out what it doesn't take, so what this item is
        // here for is checked, not assumed.
        assert_eq!(item.name().as_str().chars().count(), Item::MAX_NAME);
        assert_eq!(item.lore().lines().len(), lines);
        assert_eq!(item.potion().unwrap().as_str(), id(0));
        assert_eq!(item.enchantments().len(), Enchantments::MAX);
        assert_eq!(item.stored_enchantments().len(), Enchantments::MAX);
        LiveItem::new(item, Some(u32::MAX))
    }

    /// The heaviest item fleet-core makes, its texts made of `fill`: 128
    /// characters in each identifier, and every line of lore.
    fn heaviest(fill: char) -> LiveItem {
        laden(fill, Lore::MAX_LINES, |n| {
            format!("minecraft:{}{n:02}", "e".repeat(116))
        })
    }

    /// An item that takes the most bytes in JSON for what it weighs: its
    /// enchantments have the shortest identifiers, and its little text is
    /// quotes. As little lore as makes a full inventory of it more than one
    /// frame.
    fn densest() -> LiveItem {
        laden('"', 1, |n| format!("a:{n:x}"))
    }

    /// A bot's facts with every slot filled by `item`, at the widest numbers.
    fn full_of(item: &LiveItem) -> LiveFacts {
        LiveFacts::new()
            .with_vitals(Vitals {
                health: Some(Health::try_new(f32::MIN_POSITIVE).unwrap()),
                max_health: Some(MaxHealth::try_new(f32::MIN_POSITIVE).unwrap()),
                food: Some(Food::try_new(20).unwrap()),
            })
            .with_place(
                Place::try_new(
                    Position::try_new(-29_999_999.123_456_78, -2_032.123_456_789, 1e300).unwrap(),
                    -179.999_98,
                    -89.999_99,
                    format!("minecraft:{}", "d".repeat(118)).parse().unwrap(),
                )
                .unwrap(),
            )
            .with_inventory(
                HotbarSlot::LAST,
                LiveSlot::all().map(|slot| (slot, item.clone())),
            )
    }

    #[test]
    fn the_requests_refuse_unknown_fields_and_parts() {
        let top = json!({ "bots": [], "lease": 60 });
        let nested = json!({ "bots": [{ "bot_id": id(1), "parts": ["vitals"], "every": 1 }] });
        let part = json!({ "bots": [{ "bot_id": id(1), "parts": ["skin"] }] });
        let no_list = json!({});

        for refused in [top, nested, part, no_list] {
            assert!(
                serde_json::from_value::<WatchRequest>(refused.clone()).is_err(),
                "{refused}"
            );
        }
    }

    #[rstest]
    #[case::nothing_ends_the_watch(Vec::new())]
    #[case::one_bots_vitals(vitals_of(1))]
    #[case::as_many_bots_as_a_watch_takes(vitals_of(WATCH_MAX_BOTS))]
    #[case::every_part_of_one_bot(vec![close(
        1,
        &[FactsPart::Inventory, FactsPart::Vitals, FactsPart::Place],
    )])]
    #[case::one_close_bot_among_many({
        let mut bots = vitals_of(WATCH_MAX_BOTS - 1);
        bots.push(close(1000, &[FactsPart::Place]));
        bots
    })]
    fn a_watch_within_its_rules_passes(#[case] bots: Vec<WatchBotRequest>) {
        assert_eq!(problems(&WatchRequest { bots }), []);
    }

    #[rstest]
    #[case::one_bot_too_many(
        vitals_of(WATCH_MAX_BOTS + 1),
        "must name at most 256 bots"
    )]
    #[case::a_bot_twice(
        vec![close(1, &[FactsPart::Vitals]), close(2, &[FactsPart::Vitals]), close(1, &[FactsPart::Place])],
        "must name each bot once"
    )]
    #[case::a_bot_without_a_part(
        vec![close(1, &[])],
        "must name one to three parts for each bot, each once"
    )]
    #[case::a_part_twice(
        vec![close(1, &[FactsPart::Vitals, FactsPart::Vitals])],
        "must name one to three parts for each bot, each once"
    )]
    #[case::two_bots_inventories(
        vec![close(1, &[FactsPart::Inventory]), close(2, &[FactsPart::Inventory])],
        "must name `place` or `inventory` for at most 1 bot"
    )]
    #[case::one_bots_place_and_anothers_inventory(
        vec![close(1, &[FactsPart::Place]), close(2, &[FactsPart::Vitals, FactsPart::Inventory])],
        "must name `place` or `inventory` for at most 1 bot"
    )]
    fn a_watch_outside_a_rule_is_refused_by_that_rules_name(
        #[case] bots: Vec<WatchBotRequest>,
        #[case] rule: &str,
    ) {
        assert_eq!(
            problems(&WatchRequest { bots }),
            [("bots".to_owned(), rule.to_owned())]
        );
    }

    #[test]
    fn a_request_round_trips_and_names_its_watch_as_fleet_core_does() {
        let request = WatchRequest {
            bots: vec![
                close(2, &[FactsPart::Vitals]),
                close(1, &[FactsPart::Inventory, FactsPart::Vitals]),
            ],
        };
        let wire = json!({ "bots": [
            { "bot_id": id(2), "parts": ["vitals"] },
            { "bot_id": id(1), "parts": ["inventory", "vitals"] },
        ] });

        assert_eq!(serde_json::to_value(&request).unwrap(), wire);
        assert_eq!(
            serde_json::from_value::<WatchRequest>(wire).unwrap(),
            request
        );
        assert_eq!(
            request.watches(),
            [
                (bot(2), LiveParts::of([LivePart::Vitals])),
                (
                    bot(1),
                    LiveParts::of([LivePart::Vitals, LivePart::Inventory])
                ),
            ]
        );
    }

    #[test]
    fn an_update_crosses_with_each_value_it_names_and_nothing_else() {
        let update = LiveUpdate::forgetting(LiveParts::of([LivePart::Place]))
            .with_vitals(Vitals {
                health: Some(Health::try_new(35.5).unwrap()),
                max_health: Some(MaxHealth::try_new(40.0).unwrap()),
                food: None,
            })
            .with_held(HotbarSlot::LAST)
            .with_slot(
                LiveSlot::LAST,
                SlotValue::Item(LiveItem::new(sword(), Some(1561))),
            )
            .with_slot(LiveSlot::FIRST, SlotValue::Empty)
            .with_slot(LiveSlot::try_new(8).unwrap(), SlotValue::NotKnown);

        let facts = BotFacts::from(&update);

        assert_eq!(
            serde_json::to_value(&facts).unwrap(),
            json!({
                "forgotten": ["place"],
                "vitals": { "health": 35.5, "max_health": 40.0 },
                "held": 8,
                "slots": [
                    { "slot": 5 },
                    { "slot": 8, "unknown": true },
                    {
                        "slot": 45,
                        "item": {
                            "id": "minecraft:diamond_sword",
                            "count": 1,
                            "name": "Blade",
                            "lore": ["Sharp"],
                            "enchantments": [{ "id": "minecraft:sharpness", "level": 5 }],
                            "stored_enchantments": [],
                            "durability": 1500,
                        },
                        "max_durability": 1561,
                    },
                ],
            })
        );
    }

    #[test]
    fn a_place_crosses_with_its_numbers_and_its_dimension() {
        let update = LiveUpdate::default().with_place(place());

        assert_eq!(
            serde_json::to_value(BotFacts::from(&update)).unwrap(),
            json!({ "place": {
                "x": 10.5, "y": 64.0, "z": -3.25,
                "yaw": 90.0, "pitch": -12.5,
                "dimension": "minecraft:the_nether",
            } })
        );
    }

    #[test]
    fn an_update_that_says_nothing_is_an_empty_object() {
        let facts = BotFacts::from(&LiveUpdate::default());

        assert_eq!(serde_json::to_value(&facts).unwrap(), json!({}));
        assert_eq!(
            serde_json::from_value::<BotFacts>(json!({})).unwrap(),
            facts
        );
    }

    /// The bot's own slots as they're known beside an open container: the
    /// armor and the offhand aren't.
    #[test]
    fn whole_facts_name_every_slot_and_which_of_them_are_not_known() {
        let hotbar = LiveSlot::try_new(36).unwrap();
        let read = LiveSlot::all()
            .filter(|slot| (9..=44).contains(&slot.get()))
            .map(|slot| (slot, SlotValue::Empty))
            .chain([(hotbar, SlotValue::Item(LiveItem::new(sword(), None)))]);
        let known = LiveFacts::new().with_known_slots(HotbarSlot::FIRST, read);

        let facts = BotFacts::from(&known.whole(LiveParts::of([LivePart::Inventory])));

        assert_eq!(facts.forgotten, []);
        assert_eq!(facts.held, Some(0));
        assert_eq!(facts.slots.len(), LiveSlot::COUNT);
        let named = |which: fn(&BotFactsSlot) -> bool| -> Vec<u16> {
            let slots = facts.slots.iter().filter(|slot| which(slot));
            slots.map(|slot| slot.slot).collect()
        };
        assert_eq!(named(|slot| slot.item.is_some()), [36]);
        assert_eq!(named(|slot| slot.unknown), [5, 6, 7, 8, 45]);
    }

    /// A part nothing is known of is absent, and named besides.
    #[test]
    fn whole_facts_forget_the_parts_nothing_is_known_of() {
        let known = LiveFacts::new().with_place(place());

        let facts = BotFacts::from(&known.whole(LiveParts::ALL));

        assert_eq!(
            facts.forgotten,
            [FactsPart::Vitals.into(), FactsPart::Inventory.into()]
        );
        assert_eq!(facts.vitals, None);
        assert!(facts.place.is_some());
        assert_eq!(facts.held, None);
        assert_eq!(facts.slots, []);
    }

    /// A client reads a slot by `unknown` first; a server that leaves it out
    /// says that the slot is known.
    #[test]
    fn a_slot_round_trips_with_each_of_its_three_values() {
        let unknown = BotFactsSlot::new(LiveSlot::LAST, &SlotValue::NotKnown);
        let empty = BotFactsSlot::new(LiveSlot::LAST, &SlotValue::Empty);
        let item = SlotValue::Item(LiveItem::new(sword(), Some(1561)));
        let filled = BotFactsSlot::new(LiveSlot::LAST, &item);

        for (slot, says) in [(&unknown, true), (&empty, false), (&filled, false)] {
            let json = serde_json::to_value(slot).unwrap();
            assert_eq!(json.get("unknown"), says.then_some(&json!(true)), "{json}");
            assert_eq!(json.get("item").is_some(), slot == &filled, "{json}");
            assert_eq!(&serde_json::from_value::<BotFactsSlot>(json).unwrap(), slot);
        }
    }

    #[test]
    fn a_response_round_trips_and_reads_a_status_and_a_part_it_doesnt_know() {
        let response = WatchResponse {
            expires_in: WATCH_LEASE_SECS,
            bots: vec![
                WatchedBot {
                    bot_id: bot(1),
                    status: WatchStatus::Watching.into(),
                    facts: BotFacts::from(
                        &LiveFacts::new().with_place(place()).whole(LiveParts::ALL),
                    ),
                    watchers: vec![BoundedText::new("sam"), BoundedText::new("kim")],
                },
                WatchedBot {
                    bot_id: bot(2),
                    status: WatchStatus::AgentTooOld.into(),
                    facts: BotFacts::default(),
                    watchers: Vec::new(),
                },
            ],
        };
        let newer = json!({
            "expires_in": 30,
            "cost": 1,
            "bots": [{
                "bot_id": id(3),
                "status": "waiting_for_a_slot",
                "facts": { "forgotten": ["effects"], "effects": [] },
            }],
        });

        let back: WatchResponse =
            serde_json::from_value(serde_json::to_value(&response).unwrap()).unwrap();
        let read: WatchResponse = serde_json::from_value(newer).unwrap();

        assert_eq!(back, response);
        assert_eq!(read.bots[0].watchers, [], "nobody, or not the caller's own");
        assert_eq!(read.bots[0].status.known(), None);
        assert_eq!(read.bots[0].status.as_str(), "waiting_for_a_slot");
        assert_eq!(read.bots[0].facts.forgotten[0].known(), None);
    }

    /// Only the owner of the bot's account gets the names, and the answer to
    /// anybody else doesn't say that there are any.
    #[test]
    fn who_watches_the_live_view_is_left_out_where_nobody_is_named() {
        let bot = |watchers| WatchedBot {
            bot_id: bot(1),
            status: WatchStatus::Watching.into(),
            facts: BotFacts::default(),
            watchers,
        };

        let named = serde_json::to_value(bot(vec![BoundedText::new("sam")])).unwrap();
        let nobody = serde_json::to_value(bot(Vec::new())).unwrap();

        assert_eq!(named["watchers"], json!(["sam"]));
        assert_eq!(nobody.get("watchers"), None);
    }

    #[test]
    fn every_open_name_is_its_serde_name() {
        for part in FactsPart::ALL {
            assert_eq!(
                serde_json::to_value(part).unwrap(),
                json!(part.as_str()),
                "{part:?}"
            );
            assert_eq!(FactsPart::from(LivePart::from(*part)), *part);
        }
        for status in WatchStatus::ALL {
            assert_eq!(
                serde_json::to_value(status).unwrap(),
                json!(status.as_str()),
                "{status:?}"
            );
        }
    }

    /// The texts that take the most bytes in JSON for what they weigh: the
    /// widest characters, and the ones JSON writes as two.
    #[rstest]
    #[case::the_widest_characters(heaviest('\u{10FFFF}'))]
    #[case::quotes(heaviest('"'))]
    #[case::backslashes(heaviest('\\'))]
    #[case::enchantments_with_short_identifiers(densest())]
    fn every_frame_of_the_heaviest_inventory_fits_its_bound(#[case] item: LiveItem) {
        let whole = full_of(&item).whole(LiveParts::ALL);

        let pieces = whole.split_at(FACTS_EVENT_MAX_WEIGHT);

        assert!(pieces.len() > 1, "{} pieces", pieces.len());
        for piece in pieces {
            assert!(
                piece.weight() <= FACTS_EVENT_MAX_WEIGHT,
                "{}",
                piece.weight()
            );
            let frame = EventMessage::bot_facts(bot(1), BotFacts::from(&piece));
            let bytes = serde_json::to_string(&frame).unwrap().len();
            assert!(bytes <= FACTS_EVENT_MAX_BYTES, "a frame of {bytes} bytes");
        }
    }

    #[rstest]
    #[case::the_widest_characters(heaviest('\u{10FFFF}'))]
    #[case::quotes(heaviest('"'))]
    #[case::backslashes(heaviest('\\'))]
    fn the_largest_answer_fits_what_a_client_reads(#[case] item: LiveItem) {
        let close = full_of(&item);
        let far = close.only(LiveParts::of([LivePart::Vitals]));
        let mut bots = vec![WatchedBot {
            bot_id: bot(0),
            status: WatchStatus::Watching.into(),
            facts: BotFacts::from(&close.whole(LiveParts::ALL)),
            watchers: vec![
                BoundedText::new(&"\u{10FFFF}".repeat(USERNAME_MAX_CHARS));
                LIVE_VIEW_MAX_VIEWERS
            ],
        }];
        bots.extend((1..WATCH_MAX_BOTS).map(|n| WatchedBot {
            bot_id: bot(u128::try_from(n).unwrap()),
            status: WatchStatus::AgentTooOld.into(),
            facts: BotFacts::from(&far.whole(LiveParts::ALL)),
            watchers: Vec::new(),
        }));
        let response = WatchResponse {
            expires_in: WATCH_LEASE_SECS,
            bots,
        };

        let bytes = serde_json::to_string(&response).unwrap().len();

        assert!(bytes > 64 * 1024, "an answer of {bytes} bytes");
        assert!(
            bytes <= WATCH_RESPONSE_MAX_BYTES,
            "an answer of {bytes} bytes"
        );
    }
}
