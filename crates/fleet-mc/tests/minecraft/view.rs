//! A bot's live view on a Paper server that hides its ores (Plan.md P18.9; ADR-0076, F10;
//! ADR-0080): **nothing the view tells is a fake,** held against the server's own word about the
//! true blocks, in the first picture, after mining into a cave, behind a door, after a wall that
//! the server takes away, in a fall into a cave, after a teleport, and in the Nether and back.
//!
//! - Every step notes whatever a viewer was shown around the bot at any moment, and is held
//!   against what was there before or after it. What's shown at its end is checked as a whole.
//! - **A control shows that the server does send fakes:** the same view with every block taken
//!   for open tells them by the thousand, with holes that aren't there among them.
//! - The `MEASURE` lines say how large and how late a picture is, and what the bot's thread pays.
//! - Paper's own table of what it calls solid is held against the one fleet-mc's lists are
//!   tested with (`src/view/paper.txt`).

use core::fmt;
use core::time::Duration;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Write as _;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Instant;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use fleet_core::live_view::caps::{BURST, PICTURE_EVERY};
use fleet_core::live_view::{Fate, Radius, Seen, Ticket, ViewAsk, Viewer};
use fleet_core::mc::{SessionEvent, SessionHandle as _};
use fleet_core::mode::GameAction;
use fleet_core::net::TargetPolicy;
use fleet_core::script::{BlockPosition, Input, Key, MouseButton, Position};
use fleet_mc::{AzaleaConnector, McConfig, McEvents, McSession, NothingHides};
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Metadata, Subscriber};

use crate::checks::ticks_pass;
use crate::harness::{AntiXray, Server, WITHIN, bot, connect_to, offline, wait_for, within};
use crate::relay::{Pace, Relay};

const NAME: &str = "AfkBot1";
/// Where the bot stands in the rock: see the harness's `Rock.java`. What's over the bot's head is
/// another section than the bot, and behind the first block in the east begins another chunk. So
/// the server tells of a block that goes and of what was behind it in packets of their own.
const ROOM: BlockPosition = at(605, 30, 600);
/// The same in the Nether.
const ROOM_BELOW: BlockPosition = at(605, 50, 600);
/// How far around the bot every moment is noted, in blocks.
const NEAR: i32 = 11;
/// How many ticks the server's answer to what the bot did is held back: long enough to mine a
/// block and to read all around the bot.
const UNANSWERED: usize = 40;
/// How many ticks a step is followed for once what it was for is seen.
const A_LITTLE: usize = 15;

const fn at(x: i32, y: i32, z: i32) -> BlockPosition {
    BlockPosition { x, y, z }
}

const fn beside(at: BlockPosition, x: i32, y: i32, z: i32) -> BlockPosition {
    BlockPosition {
        x: at.x + x,
        y: at.y + y,
        z: at.z + z,
    }
}

/// The block `position` is in.
fn block_at(position: Position) -> BlockPosition {
    let floor = |one: f64| format!("{:.0}", one.floor()).parse().unwrap();
    at(
        floor(position.x()),
        floor(position.y()),
        floor(position.z()),
    )
}

type Place = (i32, i32, i32);

const fn place(at: BlockPosition) -> Place {
    (at.x, at.y, at.z)
}

/// The server's word about the true blocks around the bot.
struct Truth {
    names: Vec<String>,
    /// Which of the names each block of a section has, x first, then z, then y.
    sections: HashMap<Place, Vec<u16>>,
}

impl Truth {
    fn read(text: &str) -> Self {
        let (names, sections) = text.split_once("\n\n").expect("names, then sections");
        let sections = sections.lines().map(|line| {
            let mut words = line.split(' ');
            let mut number = || words.next().unwrap().parse().unwrap();
            let place = (number(), number(), number());
            let blocks = words.flat_map(|run| {
                let (name, times) = run.split_once(':').unwrap();
                core::iter::repeat_n(name.parse().unwrap(), times.parse().unwrap())
            });
            (place, blocks.collect())
        });
        Self {
            sections: sections.collect(),
            names: names.lines().map(one_air).collect(),
        }
    }

    /// The block's name; `None` outside of what it holds.
    fn block(&self, (x, y, z): Place) -> Option<&str> {
        let section = self.sections.get(&(x >> 4, y >> 4, z >> 4))?;
        let cell = (y & 15) << 8 | (z & 15) << 4 | x & 15;
        let name = section[usize::try_from(cell).unwrap()];
        Some(&self.names[usize::from(name)])
    }
}

/// The view has one air, and a Minecraft world has three.
fn one_air(name: &str) -> String {
    match name {
        "minecraft:cave_air" | "minecraft:void_air" => "minecraft:air".to_owned(),
        name => name.to_owned(),
    }
}

/// What the bot's thread took for the view, as fleet-mc says it: how often, and how long in all
/// and at most, in microseconds, by the step's name.
type Costs = BTreeMap<String, (u64, u64, u64)>;

/// Listens for fleet-mc's own measurements alone.
struct Listener;

static COSTS: OnceLock<Arc<Mutex<Costs>>> = OnceLock::new();

#[derive(Default)]
struct Cost {
    step: String,
    micros: u64,
}

impl Visit for Cost {
    fn record_u64(&mut self, field: &Field, value: u64) {
        if field.name() == "micros" {
            self.micros = value;
        }
    }

    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        if field.name() == "step" {
            self.step = format!("{value:?}");
        }
    }
}

impl Subscriber for Listener {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.target() == "fleet_mc::view"
    }

    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }

    fn record(&self, _: &Id, _: &Record<'_>) {}

    fn record_follows_from(&self, _: &Id, _: &Id) {}

    fn event(&self, event: &Event<'_>) {
        let mut cost = Cost::default();
        event.record(&mut cost);
        let costs = COSTS.get_or_init(Arc::default);
        let mut costs = costs.lock().unwrap_or_else(PoisonError::into_inner);
        let (times, all, most) = costs.entry(cost.step).or_default();
        *times += 1;
        *all += cost.micros;
        *most = (*most).max(cost.micros);
    }

    fn enter(&self, _: &Id) {}

    fn exit(&self, _: &Id) {}
}

/// The costs since the last call.
fn costs() -> Costs {
    let costs = COSTS.get_or_init(Arc::default);
    core::mem::take(&mut costs.lock().unwrap_or_else(PoisonError::into_inner))
}

/// What `viewer` shows at `at`; `None` for what it was told nothing of.
fn shown(viewer: &Viewer, at: BlockPosition) -> Option<&str> {
    match viewer.block(at) {
        Seen::Missing | Seen::Hidden => None,
        Seen::Air => Some("minecraft:air"),
        Seen::Block(name) => Some(name.as_str()),
    }
}

/// How many bytes a message is on its way, which is what the budget counts.
fn deflated(message: &[u8]) -> usize {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(message).unwrap();
    encoder.finish().unwrap().len()
}

/// A viewer behind a session, and all it was ever shown near the bot since the step began.
struct Follower {
    number: u64,
    /// Whether the next look asks for a picture from its beginning.
    anew: bool,
    fates: Vec<(Ticket, Fate)>,
    viewer: Viewer,
    /// How many pictures have begun.
    pictures: usize,
    /// How many deflated bytes and messages it took since the step began.
    bytes: usize,
    messages: usize,
    shown: BTreeSet<(Place, String)>,
    /// The names of everybody it ever showed.
    people: BTreeSet<String>,
}

impl Follower {
    fn new(number: u64) -> Self {
        Self {
            number,
            anew: false,
            fates: Vec::new(),
            viewer: Viewer::new(),
            pictures: 0,
            bytes: 0,
            messages: 0,
            shown: BTreeSet::new(),
            people: BTreeSet::new(),
        }
    }

    /// Asks for the next message and shows it. Whether there was one.
    async fn look(&mut self, session: &McSession) -> bool {
        let ask = ViewAsk {
            watch: self.number,
            radius: Radius::Two,
            anew: core::mem::take(&mut self.anew),
            fates: core::mem::take(&mut self.fates),
        };
        let Some(draft) = within("a look", session.view(ask)).await.unwrap() else {
            return false;
        };
        self.viewer.take(draft.bytes()).unwrap();
        self.fates.push((draft.ticket(), Fate::Sent));
        self.bytes += deflated(draft.bytes());
        self.messages += 1;
        self.pictures += usize::from(draft.place() == 0);
        let people = self.viewer.entities().filter_map(|one| one.name());
        self.people.extend(people.map(str::to_owned));
        true
    }

    /// Notes what's shown around the bot at this moment.
    fn notes(&mut self) {
        let Some(bot) = self.viewer.bot() else {
            return;
        };
        let middle = block_at(bot.position());
        for x in -NEAR..=NEAR {
            for y in -NEAR..=NEAR {
                for z in -NEAR..=NEAR {
                    let at = beside(middle, x, y, z);
                    if let Some(name) = shown(&self.viewer, at) {
                        self.shown.insert((place(at), name.to_owned()));
                    }
                }
            }
        }
    }

    /// Everything it shows now that `truth` holds and that isn't so, and how many it compared.
    fn fakes_now(&self, truth: &Truth) -> (usize, Vec<String>) {
        let mut compared = 0;
        let mut fakes = Vec::new();
        for (x, y, z) in truth.sections.keys().copied() {
            for cell in 0..4096 {
                let here = (
                    (x << 4) + (cell & 15),
                    (y << 4) + (cell >> 8),
                    (z << 4) + (cell >> 4 & 15),
                );
                let Some(name) = shown(&self.viewer, at(here.0, here.1, here.2)) else {
                    continue;
                };
                compared += 1;
                if truth.block(here) != Some(name) {
                    fakes.push(format!(
                        "{here:?} is {:?}, shown as {name}",
                        truth.block(here)
                    ));
                }
            }
        }
        (compared, fakes)
    }
}

/// A bot on a server with a rock to look into.
struct Scenario {
    server: Server,
    relay: Relay,
    session: McSession,
    _events: McEvents,
    follower: Follower,
    name: &'static str,
}

async fn join(relay: &Relay, nothing_hides: bool) -> (McSession, McEvents) {
    let mut connector =
        AzaleaConnector::new(&McConfig::default()).with_targets(TargetPolicy::Unchecked);
    if nothing_hides {
        connector = connector.with_app_hook(|_, app| {
            app.insert_resource(NothingHides);
        });
    }
    let (session, mut events) =
        connect_to(&connector, relay.address().clone(), bot(1), offline(NAME)).await;
    let joined = |event: &SessionEvent| matches!(event, SessionEvent::Joined);
    wait_for(&mut events, "the join", joined).await;
    (session, events)
}

impl Scenario {
    async fn new(anti_xray: AntiXray, name: &'static str) -> Self {
        // Another test of this process may have set it, which is as good.
        let _ = tracing::subscriber::set_global_default(Listener);
        let server = Server::start_paper_with(Some(anti_xray)).await;
        for command in [
            "gamerule minecraft:random_tick_speed 0",
            "gamerule minecraft:spawn_mobs false",
            "gamerule minecraft:advance_time false",
            // Water that still flows would be somewhere else by the time the server is asked.
            // Players aren't frozen.
            "tick freeze",
        ] {
            server.rcon(command).await;
        }
        for (world, room) in [("overworld", ROOM), ("the_nether", ROOM_BELOW)] {
            let BlockPosition { x, y, z } = room;
            let command = format!("harness rock minecraft:{world} {x} {y} {z}");
            assert_eq!(server.rcon(&command).await, "rock built");
        }
        let relay = Relay::to(&server.address());
        let (session, events) = join(&relay, false).await;
        Self {
            server,
            relay,
            session,
            _events: events,
            follower: Follower::new(1),
            name,
        }
    }

    async fn rcon(&self, command: &str) -> String {
        self.server.rcon(command).await
    }

    async fn truth(&self) -> Truth {
        let answer = self.rcon(&format!("harness truth {NAME} 2")).await;
        assert!(answer.starts_with("truth "), "{answer}");
        Truth::read(&self.server.file("/paper/truth.txt").await)
    }

    /// Follows the view for so many ticks, and notes every moment of it.
    async fn follows(&mut self, ticks: usize) {
        for _ in 0..ticks {
            while self.follower.look(&self.session).await {
                self.follower.notes();
            }
            ticks_pass(&self.session, 1).await;
        }
    }

    /// Follows the view until the viewer has seen what `seen` asks for, and a little longer. How
    /// long it took.
    async fn until(&mut self, what: &str, seen: impl Fn(&Viewer) -> bool) -> Duration {
        let begun = Instant::now();
        while !seen(&self.follower.viewer) {
            assert!(begun.elapsed() < WITHIN, "{}: {what} isn't seen", self.name);
            self.follows(1).await;
        }
        let taken = begun.elapsed();
        self.follows(A_LITTLE).await;
        taken
    }

    async fn follows_for(&mut self, time: Duration) {
        let begun = Instant::now();
        while begun.elapsed() < time {
            self.follows(1).await;
        }
    }

    /// Follows the view until it's whole, in this dimension.
    async fn until_whole(&mut self, dimension: &str) -> Duration {
        self.until("a whole picture", |viewer| {
            let there = viewer.dimension().map(|one| one.name().as_str());
            viewer.is_whole() && there == Some(dimension)
        })
        .await
    }

    /// A step begins: what was shown before it is checked already.
    fn begins(&mut self) {
        self.follower.shown.clear();
        (self.follower.bytes, self.follower.messages) = (0, 0);
        costs();
    }

    /// A step has ended: nothing that was shown in it is a fake.
    async fn ends(&mut self, step: &str, before: Option<&Truth>) -> Truth {
        let after = self.truth().await;
        let mut fakes = Vec::new();
        for (place, name) in &self.follower.shown {
            let truths = [
                before.and_then(|truth| truth.block(*place)),
                after.block(*place),
            ];
            if truths.iter().any(Option::is_some) && !truths.contains(&Some(name)) {
                fakes.push(format!("{place:?} was {truths:?}, shown as {name}"));
            }
        }
        let (compared, now) = self.follower.fakes_now(&after);
        eprintln!(
            "MEASURE {}: {step}: {} bytes in {} messages; {compared} blocks shown at the end, {} \
             near the bot in it; the bot's thread: {}",
            self.name,
            self.follower.bytes,
            self.follower.messages,
            self.follower.shown.len(),
            told(&costs()),
        );
        assert!(compared > 1_000, "{}: {step}: {compared} blocks", self.name);
        assert_eq!(fakes, Vec::<String>::new(), "{}: {step}", self.name);
        assert_eq!(
            now,
            Vec::<String>::new(),
            "{}: {step}, at its end",
            self.name
        );
        after
    }

    async fn perform(&self, action: GameAction) {
        let done = within("an action", self.session.perform(action)).await;
        assert_eq!(done, Ok(()));
    }

    async fn looks_at(&self, block: BlockPosition) {
        let middle = |one: i32| f64::from(one) + 0.5;
        let point = Position::try_new(middle(block.x), middle(block.y), middle(block.z)).unwrap();
        self.perform(GameAction::LookAtPosition(point)).await;
        ticks_pass(&self.session, 2).await;
    }

    /// Brings the bot there, and waits until the picture of where it was before is past.
    async fn teleports(&mut self, world: &str, to: BlockPosition) {
        let BlockPosition { x, y, z } = to;
        let to = format!("{x}.5 {y} {z}.5 -90 0");
        self.rcon(&format!("execute in minecraft:{world} run tp {NAME} {to}"))
            .await;
        self.follows(20).await;
    }

    fn sees(&self, at: BlockPosition) -> Option<&str> {
        shown(&self.follower.viewer, at)
    }

    fn sees_a_chest(&self) -> bool {
        self.follower.viewer.block_entities().next().is_some()
    }
}

/// The costs in one line: each step's times, and its mean and most in microseconds.
fn told(costs: &Costs) -> String {
    let lines = costs.iter().map(|(step, (times, all, most))| {
        format!(
            "{step} {times} times, {} µs each, {most} µs at most",
            all / times.max(&1)
        )
    });
    lines.collect::<Vec<_>>().join("; ")
}

/// Every step on a server with this anti-xray.
async fn nothing_told_is_a_fake(anti_xray: AntiXray, name: &'static str) -> Scenario {
    let mut it = Scenario::new(anti_xray, name).await;
    the_first_picture(&mut it).await;
    the_room(&mut it).await;
    mining_into_a_cave(&mut it).await;
    a_wall_the_server_takes_away(&mut it).await;
    a_fall_into_a_cave(&mut it).await;
    the_nether_and_back(&mut it).await;
    it
}

/// The world's surface, where the bot joined.
async fn the_first_picture(it: &mut Scenario) {
    it.begins();
    let whole = it.until_whole("minecraft:overworld").await;
    let bytes = it.follower.bytes;
    eprintln!(
        "MEASURE {}: the first picture is whole after {whole:?}",
        it.name
    );
    it.ends("the first picture", None).await;
    assert!(bytes <= usize::try_from(BURST).unwrap(), "{bytes} bytes");
}

/// A room in the rock, by a teleport: nobody is told of what the closed rooms around it hold, and
/// what's behind a door counts as open.
async fn the_room(it: &mut Scenario) {
    it.begins();
    it.teleports("overworld", ROOM).await;
    it.until_whole("minecraft:overworld").await;
    it.ends("a teleport into a room in the rock", None).await;

    assert_eq!(it.sees(beside(ROOM, 1, 0, 0)), Some("minecraft:air"));
    assert_eq!(it.sees(beside(ROOM, 0, 0, 5)), Some("minecraft:air"));
    for closed in [(6, 1, 0), (-6, 1, 0), (0, -10, 0), (0, -3, 0)] {
        let closed = beside(ROOM, closed.0, closed.1, closed.2);
        assert_eq!(it.sees(closed), None, "{closed:?}");
    }
    assert!(!it.sees_a_chest());
    let people: Vec<&str> = it.follower.people.iter().map(String::as_str).collect();
    assert_eq!(people, [NAME, "Seen"]);
}

/// Through the three blocks of rock in the east: the one in the middle and all around it may be
/// fakes until the one before it goes.
///
/// At the first of them somebody asks for a new picture while the bot has mined the block and the
/// server hasn't answered: all around it is read anew then, and the bot's own world has a hole
/// there already.
async fn mining_into_a_cave(it: &mut Scenario) {
    it.rcon(&format!(
        "item replace entity {NAME} hotbar.0 with \
         minecraft:diamond_pickaxe[minecraft:enchantments={{\"minecraft:efficiency\":5}}]"
    ))
    .await;
    it.rcon(&format!("effect give {NAME} minecraft:haste 600 2 true"))
        .await;
    // A picture begins only so long after the last one.
    it.follows_for(PICTURE_EVERY).await;
    let before = it.truth().await;
    it.begins();
    let left = Input::Mouse(MouseButton::Left);
    for east in 2..=4 {
        let block = beside(ROOM, east, 1, 0);
        it.looks_at(block).await;
        if east == 2 {
            it.relay.hands_on(Pace::Not);
            let pictures = it.follower.pictures;
            it.perform(GameAction::Press(left)).await;
            it.follows(4).await;
            it.perform(GameAction::Release(left)).await;
            it.follower.anew = true;
            it.follows(UNANSWERED).await;
            assert_eq!(it.follower.pictures, pictures + 1);
            it.relay.hands_on(Pace::OneAtATime);
        } else {
            it.perform(GameAction::Press(left)).await;
        }
        it.until("a mined block's place", |viewer| {
            shown(viewer, block) == Some("minecraft:air")
        })
        .await;
        it.perform(GameAction::Release(left)).await;
    }
    it.until("the chest in the cave", |viewer| {
        viewer.block_entities().next().is_some()
    })
    .await;
    it.relay.hands_on(Pace::AtOnce);
    it.ends("mining into a cave", Some(&before)).await;

    assert_eq!(it.sees(beside(ROOM, 6, 1, 0)), Some("minecraft:air"));
    assert!(it.sees_a_chest());
    assert!(it.follower.people.contains("Deep"));
}

/// The wall in the west goes at once, without the bot's doing, and the door opens.
async fn a_wall_the_server_takes_away(it: &mut Scenario) {
    let before = it.truth().await;
    it.begins();
    it.relay.hands_on(Pace::OneAtATime);
    let BlockPosition { x, y, z } = ROOM;
    let wall = format!("{} {y} {z} {} {} {z}", x - 4, x - 2, y + 1);
    it.rcon(&format!("fill {wall} minecraft:air")).await;
    it.until("the cave behind the wall", |viewer| {
        shown(viewer, beside(ROOM, -6, 1, 0)) == Some("minecraft:air")
    })
    .await;
    it.looks_at(beside(ROOM, 0, 1, 2)).await;
    it.perform(GameAction::Tap(Input::Mouse(MouseButton::Right)))
        .await;
    it.until("the open door", |viewer| {
        let door = shown(viewer, beside(ROOM, 0, 1, 2));
        door.is_some_and(|door| door.contains("open=true"))
    })
    .await;
    it.relay.hands_on(Pace::AtOnce);
    it.ends("a wall that goes, and a door", Some(&before)).await;
}

/// The block under the bot goes, and it falls through a shaft into a cave.
async fn a_fall_into_a_cave(it: &mut Scenario) {
    it.teleports("overworld", ROOM).await;
    let before = it.truth().await;
    it.begins();
    let BlockPosition { x, y, z } = beside(ROOM, 0, -1, 0);
    it.rcon(&format!("setblock {x} {y} {z} minecraft:air"))
        .await;
    it.until("the bot in the cave below", |viewer| {
        let feet = viewer.bot().map(|bot| block_at(bot.position()));
        let corner = shown(viewer, beside(ROOM, 4, -10, 4));
        feet == Some(beside(ROOM, 0, -14, 0)) && corner == Some("minecraft:air")
    })
    .await;
    it.ends("a fall into a cave", Some(&before)).await;
}

/// Another dimension, and then a place the bot has been.
async fn the_nether_and_back(it: &mut Scenario) {
    it.begins();
    it.teleports("the_nether", ROOM_BELOW).await;
    it.until_whole("minecraft:the_nether").await;
    it.ends("the Nether", None).await;
    assert!(!it.sees_a_chest());

    it.begins();
    it.teleports("overworld", ROOM).await;
    it.until_whole("minecraft:overworld").await;
    it.ends("back from it", None).await;
}

/// What a second costs the bot's thread, standing still, walking and beside a busy farm.
async fn what_it_costs(it: &mut Scenario) {
    it.rcon("tick unfreeze").await;
    it.teleports("overworld", beside(ROOM, 0, 0, 5)).await;
    it.begins();
    it.follows(100).await;
    let standing = costs();

    it.rcon(&format!(
        "execute in minecraft:overworld run spreadplayers 0 0 0 1 false {NAME}"
    ))
    .await;
    it.follows(20).await;
    it.until_whole("minecraft:overworld").await;
    it.begins();
    for key in [Key::Forward, Key::Jump] {
        it.perform(GameAction::Press(Input::Key(key))).await;
    }
    it.follows(100).await;
    let walking = costs();
    it.perform(GameAction::ReleaseAll).await;

    let farm = at(300, 120, 300);
    let BlockPosition { x, y, z } = farm;
    let command = format!("harness farm minecraft:overworld {x} {y} {z}");
    assert_eq!(it.rcon(&command).await, "farm on");
    it.teleports("overworld", farm).await;
    it.until_whole("minecraft:overworld").await;
    it.begins();
    it.follows(100).await;
    let (bytes, beside_a_farm) = (it.follower.bytes, costs());
    assert_eq!(it.rcon("harness farm off").await, "farm off");

    for (what, costs) in [
        ("standing still", &standing),
        ("walking", &walking),
        ("beside a busy farm", &beside_a_farm),
    ] {
        eprintln!("MEASURE {}: five seconds {what}: {}", it.name, told(costs));
    }
    eprintln!(
        "MEASURE {}: five seconds beside the farm: {bytes} bytes",
        it.name
    );
}

/// The control: with every block taken for open, the view tells the fakes, and holes that
/// aren't there among them. Without it, the scenarios would say nothing.
async fn without_the_rule_the_fakes_show(it: Scenario) {
    within("disconnect", it.session.disconnect()).await;
    let (session, events) = join(&it.relay, true).await;
    let mut it = Scenario {
        session,
        _events: events,
        follower: Follower::new(2),
        ..it
    };
    it.teleports("overworld", ROOM).await;
    it.until_whole("minecraft:overworld").await;

    let (compared, fakes) = it.follower.fakes_now(&it.truth().await);
    let holes = (fakes.iter()).filter(|fake| fake.ends_with("shown as minecraft:air"));
    let holes = holes.count();
    eprintln!(
        "MEASURE {}: without the rule {} of {compared} blocks are fakes, {holes} of them holes",
        it.name,
        fakes.len()
    );
    assert!(fakes.len() > 1_000);
    assert!(holes > 100);
    within("disconnect", it.session.disconnect()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn slow_view_without_anti_xray() {
    let mut it = nothing_told_is_a_fake(AntiXray::Off, "off").await;
    what_it_costs(&mut it).await;
    within("disconnect", it.session.disconnect()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn slow_view_with_anti_xray_mode_1() {
    let it = nothing_told_is_a_fake(AntiXray::Hides, "mode 1").await;

    // What Paper calls solid, by its own table: the lists' tests read what's committed.
    let answer = it.rcon("harness solid").await;
    assert!(answer.starts_with("states "), "{answer}");
    let states = it.server.file("/paper/states.txt").await;
    let committed = include_str!("../../src/view/paper.txt");
    if states != committed {
        let new = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/paper.txt");
        std::fs::write(new, &states).unwrap();
        panic!("src/view/paper.txt isn't Paper's table: the new one is in target/paper.txt");
    }
    within("disconnect", it.session.disconnect()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn slow_view_with_anti_xray_mode_2_and_fake_holes() {
    let it = nothing_told_is_a_fake(AntiXray::Fakes, "mode 2").await;
    without_the_rule_the_fakes_show(it).await;
}
