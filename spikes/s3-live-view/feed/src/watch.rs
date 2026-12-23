//! The watcher: what a session would run on its host thread while a page is open.
//!
//! It keeps no copy of the world. azalea's chunks are the state; the watcher keeps which
//! blocks changed since the last message and reads them again when it writes the next one.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::time::{Duration, Instant};

use azalea::app::{App, AppExit, Plugin, Update};
use azalea::buf::AzBuf as _;
use azalea::core::entity_id::MinecraftEntityId;
use azalea::core::position::ChunkPos;
// The `Resource` derive names its crate as `bevy_ecs`.
use azalea::ecs as bevy_ecs;
use azalea::ecs::prelude::*;
use azalea::entity::{EntityKindComponent, LocalEntity, LookDirection, Position};
use azalea::local_player::WorldHolder;
use azalea::packet::game::ReceiveGamePacketEvent;
use azalea::protocol::packets::ProtocolPacket as _;
use azalea::protocol::packets::game::ClientboundGamePacket;
use azalea::world::{Section, World as Blocks};
use serde_json::{Value, json};

use crate::form::{self, Names, Pack};

/// The larger of the two areas: two chunks to every side, 5×5.
const RADIUS: i32 = 2;
/// How long the bot stands in the world before the snapshot is taken.
const SETTLE: Duration = Duration::from_secs(25);
/// A section with this many changed blocks is sent whole.
const WHOLE: usize = 1024;

pub struct Plan {
    pub place: String,
    pub span: Duration,
    pub out: String,
    pub watched: bool,
}

/// One stream of changes: its rate, and what it cost.
struct Stream {
    every: Duration,
    radius: i32,
    next: Instant,
    dirty: HashSet<(i32, i32, i32)>,
    /// Marked in this frame: azalea may write them only after this system ran.
    fresh: Vec<(i32, i32, i32)>,
    chunks: BTreeSet<(i32, i32)>,
    names: Names,
    sent: Vec<usize>,
    packed: Vec<usize>,
    changes: usize,
    whole: usize,
    spent: Duration,
    record: bool,
}

/// One stream of entities' positions.
struct Movers {
    every: Duration,
    next: Instant,
    last: HashMap<i32, [i16; 4]>,
    messages: usize,
    bytes: usize,
    moved: usize,
    most: usize,
    spent: Duration,
    record: bool,
}

#[derive(Resource)]
struct Watch {
    plan: Plan,
    joined: Option<Instant>,
    center: Option<ChunkPos>,
    from: [f64; 3],
    min_y: i32,
    started: Option<Instant>,
    /// The chunk packets as they came: position to packet, and to what the network carried.
    chunk_packets: HashMap<(i32, i32), (Vec<u8>, usize)>,
    /// Bytes and packets by name, in the watched time.
    packets: BTreeMap<&'static str, (usize, usize)>,
    in_area: BTreeMap<&'static str, (usize, usize)>,
    streams: Vec<Stream>,
    movers: Vec<Movers>,
    present: usize,
    /// How each chunk packet read: its sections, and what was left behind them.
    reads: BTreeMap<String, usize>,
    log: Vec<u8>,
    report: Value,
    marking: Duration,
    cpu: (u64, u64),
}

pub struct WatchPlugin(pub Plan);

impl Plugin for WatchPlugin {
    fn build(&self, app: &mut App) {
        let now = Instant::now();
        let stream = |millis, radius, record| Stream {
            every: Duration::from_millis(millis),
            radius,
            next: now,
            dirty: HashSet::new(),
            fresh: Vec::new(),
            chunks: BTreeSet::new(),
            names: Names::default(),
            sent: Vec::new(),
            packed: Vec::new(),
            changes: 0,
            whole: 0,
            spent: Duration::ZERO,
            record,
        };
        let movers = |millis, record| Movers {
            every: Duration::from_millis(millis),
            next: now,
            last: HashMap::new(),
            messages: 0,
            bytes: 0,
            moved: 0,
            most: 0,
            spent: Duration::ZERO,
            record,
        };
        app.insert_resource(Watch {
            plan: Plan {
                place: self.0.place.clone(),
                span: self.0.span,
                out: self.0.out.clone(),
                watched: self.0.watched,
            },
            joined: None,
            center: None,
            from: [0.0; 3],
            min_y: 0,
            started: None,
            chunk_packets: HashMap::new(),
            packets: BTreeMap::new(),
            in_area: BTreeMap::new(),
            streams: vec![
                stream(1000, 1, false),
                stream(1000, 2, false),
                stream(250, 1, false),
                stream(250, 2, true),
                stream(50, 1, false),
                stream(50, 2, false),
            ],
            movers: vec![movers(200, true), movers(50, false)],
            present: 0,
            reads: BTreeMap::new(),
            log: Vec::new(),
            report: json!({}),
            marking: Duration::ZERO,
            cpu: (0, 0),
        })
        .add_message::<ReceiveGamePacketEvent>()
        .add_systems(Update, (read, follow).chain());
    }
}

/// This process's CPU time in milliseconds and its memory in KiB.
fn process() -> (u64, u64) {
    let pid = sysinfo::Pid::from_u32(std::process::id());
    let Ok(mut system) = sysinfo::System::new() else {
        return Default::default();
    };
    system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
    system.process(pid).map_or((0, 0), |process| {
        (process.accumulated_cpu_time(), process.memory() / 1024)
    })
}

/// Whether azalea reads a chunk packet's sections to its last byte.
fn checked(bytes: &[u8]) -> String {
    let mut cursor = std::io::Cursor::new(bytes);
    let (mut sections, mut borders) = (0, 0);
    while (cursor.position() as usize) < bytes.len() {
        match Section::azalea_read(azalea::buf::Ctx::default(), &mut cursor) {
            Ok(section) => {
                sections += 1;
                borders += usize::from(section.biomes.bits_per_entry > 0);
            }
            Err(error) => return format!("broken after {sections} sections: {error}"),
        }
    }
    let kind = if borders > 0 { "some" } else { "none" };
    format!("{sections} sections to the last byte, {kind} with a biome border")
}

fn chunk_of(x: i32, z: i32) -> (i32, i32) {
    (x >> 4, z >> 4)
}

/// Reads the packets: which blocks they change, and what they'd cost to pass on as they are.
fn read(mut packets: MessageReader<ReceiveGamePacketEvent>, mut watch: ResMut<Watch>) {
    let watch = &mut *watch;
    for event in packets.read() {
        let packet = event.packet.as_ref();
        if let ClientboundGamePacket::LevelChunkWithLight(chunk) = packet {
            *watch
                .reads
                .entry(checked(&chunk.chunk_data.buffer))
                .or_default() += 1;
        }
        if let ClientboundGamePacket::LevelChunkWithLight(chunk) = packet
            && watch.started.is_none()
        {
            let mut bytes = Vec::new();
            let _ = packet.write(azalea::buf::Ctx::default(), &mut bytes);
            // The server compresses a packet with zlib's own default level.
            let carried = form::deflate(&bytes, 6).len();
            watch
                .chunk_packets
                .insert((chunk.x, chunk.z), (bytes, carried));
        }
        let (Some(center), true) = (watch.center, watch.started.is_some()) else {
            continue;
        };
        let begun = Instant::now();
        let mut blocks: Vec<(i32, i32, i32)> = Vec::new();
        let mut whole: Option<(i32, i32)> = None;
        match packet {
            ClientboundGamePacket::BlockUpdate(update) => {
                blocks.push((update.pos.x, update.pos.y, update.pos.z));
            }
            ClientboundGamePacket::SectionBlocksUpdate(update) => {
                let at = update.section_pos;
                blocks.extend(update.states.iter().map(|one| {
                    (
                        at.x * 16 + i32::from(one.pos.x),
                        at.y * 16 + i32::from(one.pos.y),
                        at.z * 16 + i32::from(one.pos.z),
                    )
                }));
            }
            ClientboundGamePacket::LevelChunkWithLight(chunk) => whole = Some((chunk.x, chunk.z)),
            _ => {}
        }
        let near = |(x, z): (i32, i32), radius: i32| {
            (x - center.x).abs() <= radius && (z - center.z).abs() <= radius
        };
        for stream in &mut watch.streams {
            stream.fresh.extend(
                blocks
                    .iter()
                    .copied()
                    .filter(|&(x, _, z)| near(chunk_of(x, z), stream.radius)),
            );
            stream
                .chunks
                .extend(whole.filter(|at| near(*at, stream.radius)));
        }
        watch.marking += begun.elapsed();

        // Only for the numbers: a real watcher writes no packet.
        let mut bytes = Vec::new();
        let _ = packet.write(azalea::buf::Ctx::default(), &mut bytes);
        let entry = watch.packets.entry(packet.name()).or_default();
        *entry = (entry.0 + 1, entry.1 + bytes.len());
        let here = blocks.first().map(|&(x, _, z)| chunk_of(x, z)).or(whole);
        if here.is_some_and(|at| near(at, RADIUS)) {
            let entry = watch.in_area.entry(packet.name()).or_default();
            *entry = (entry.0 + 1, entry.1 + bytes.len());
        }
    }
}

type Others = (
    &'static MinecraftEntityId,
    &'static EntityKindComponent,
    &'static Position,
    Option<&'static LookDirection>,
);

fn follow(
    mut watch: ResMut<Watch>,
    me: Query<(&WorldHolder, &Position), With<LocalEntity>>,
    others: Query<Others, Without<LocalEntity>>,
    mut exit: MessageWriter<AppExit>,
) {
    let watch = &mut *watch;
    let Ok((holder, position)) = me.single() else {
        return;
    };
    let now = Instant::now();
    let joined = *watch.joined.get_or_insert(now);
    if now.duration_since(joined) < SETTLE {
        return;
    }
    if !watch.plan.watched {
        if now.duration_since(joined) > SETTLE + watch.plan.span + Duration::from_secs(2) {
            exit.write(AppExit::Success);
        }
        return;
    }
    let shared = holder.shared.read();
    if watch.started.is_none() {
        watch.center = Some(ChunkPos::from(azalea::BlockPos::from(position)));
        watch.from = [position.x, position.y, position.z];
        watch.min_y = shared.chunks.min_y();
        snapshot(watch, &shared);
        watch.started = Some(Instant::now());
        for stream in &mut watch.streams {
            stream.next = now + stream.every;
        }
        watch.cpu = process();
        return;
    }
    let Some(center) = watch.center else { return };
    let started = watch.started.unwrap_or(now);

    let mut recorded: Vec<Vec<u8>> = Vec::new();
    for stream in &mut watch.streams {
        if now >= stream.next {
            stream.next += stream.every;
            let begun = Instant::now();
            if let Some(message) = changes(stream, &shared, center, watch.min_y) {
                let packed = form::deflate(&message, 6);
                stream.spent += begun.elapsed();
                stream.sent.push(message.len());
                stream.packed.push(packed.len());
                if stream.record {
                    recorded.push(message);
                }
            }
        }
        stream.dirty.extend(stream.fresh.drain(..));
    }
    drop(shared);

    let [ox, oy, oz] = watch.from;
    let reach = f64::from(RADIUS * 16 + 8);
    for movers in &mut watch.movers {
        if now < movers.next {
            continue;
        }
        movers.next = now + movers.every;
        let begun = Instant::now();
        let mut here = HashMap::new();
        let mut body = Vec::new();
        let mut moved = 0;
        for (id, kind, position, look) in &others {
            let (dx, dy, dz) = (position.x - ox, position.y - oy, position.z - oz);
            if dx.abs() > reach || dz.abs() > reach || dy.abs() > 128.0 {
                continue;
            }
            // 1/256 of a block, from where the bot stood at the snapshot; the yaw in 1/256 turns.
            let fixed = |value: f64| (value * 256.0) as i16;
            let yaw = look.map_or(0.0, |look| look.y_rot()) / 360.0 * 256.0;
            let at = [fixed(dx), fixed(dy), fixed(dz), (yaw as i32 & 0xff) as i16];
            here.insert(id.0, at);
            let before = movers.last.get(&id.0);
            if before == Some(&at) {
                continue;
            }
            moved += 1;
            form::var(&mut body, id.0 as u32);
            // A new one carries its kind; the rest is ten bytes or fewer.
            form::var(&mut body, before.map_or(kind.0 as u32 + 1, |_| 0));
            for part in &at[..3] {
                body.extend(part.to_le_bytes());
            }
            body.push(at[3] as u8);
        }
        let gone: Vec<i32> = movers
            .last
            .keys()
            .filter(|id| !here.contains_key(*id))
            .copied()
            .collect();
        movers.most = movers.most.max(here.len());
        movers.last = here;
        if moved == 0 && gone.is_empty() {
            movers.spent += begun.elapsed();
            continue;
        }
        let mut message = vec![3];
        form::var(&mut message, gone.len() as u32);
        for id in gone {
            form::var(&mut message, id as u32);
        }
        form::var(&mut message, moved as u32);
        message.extend(body);
        movers.spent += begun.elapsed();
        movers.messages += 1;
        movers.moved += moved;
        movers.bytes += message.len();
        if movers.record {
            recorded.push(message);
        }
    }
    let at = now.duration_since(started);
    for message in recorded {
        write_frame(&mut watch.log, at, &message);
    }
    watch.present = watch.present.max(others.iter().count());

    if at >= watch.plan.span {
        finish(watch, at);
        exit.write(AppExit::Success);
    }
}

/// A recording's frame: when, how long, and the message.
fn write_frame(log: &mut Vec<u8>, at: Duration, message: &[u8]) {
    log.extend((at.as_millis() as u32).to_le_bytes());
    log.extend((message.len() as u32).to_le_bytes());
    log.extend(message);
}

/// A block, or a section as (z, x, number from the bottom).
type At = (i32, i32, i32);

/// The next message of `stream`, or `None` if nothing changed.
fn changes(stream: &mut Stream, blocks: &Blocks, center: ChunkPos, min_y: i32) -> Option<Vec<u8>> {
    let side = 2 * stream.radius + 1;
    let index = |(x, z): (i32, i32)| {
        ((z - center.z + stream.radius) * side + x - center.x + stream.radius) as u32
    };
    let mut sections: BTreeMap<At, Vec<At>> = BTreeMap::new();
    for at in stream.dirty.drain() {
        let (x, z) = chunk_of(at.0, at.2);
        if !stream.chunks.contains(&(x, z)) {
            sections
                .entry((z, x, (at.1 - min_y) >> 4))
                .or_default()
                .push(at);
        }
    }
    let chunks = std::mem::take(&mut stream.chunks);
    if sections.is_empty() && chunks.is_empty() {
        return None;
    }
    let mut body = Vec::new();
    // Whole sections first: those of a chunk that came anew, and those with many changes.
    let mut whole: Vec<(i32, i32, i32)> = Vec::new();
    for &(x, z) in &chunks {
        if let Some(chunk) = blocks.chunks.get(&ChunkPos::new(x, z)) {
            whole.extend((0..chunk.read().sections.len()).map(|section| (z, x, section as i32)));
        }
    }
    whole.extend(
        sections
            .iter()
            .filter(|(_, list)| list.len() >= WHOLE)
            .map(|(at, _)| *at),
    );
    sections.retain(|_, list| list.len() < WHOLE);
    form::var(&mut body, whole.len() as u32);
    for (z, x, section) in whole {
        if let Some(chunk) = blocks.chunks.get(&ChunkPos::new(x, z))
            && let Some(content) = chunk.read().sections.get(section as usize)
        {
            form::var(&mut body, index((x, z)));
            body.push(section as u8);
            form::section(&mut body, &mut stream.names, content, Pack::Bytes);
            stream.whole += 1;
        }
    }
    form::var(&mut body, sections.len() as u32);
    for ((z, x, section), mut list) in sections {
        list.sort_unstable_by_key(|&(x, y, z)| (y, z, x));
        form::var(&mut body, index((x, z)));
        body.push(section as u8);
        form::var(&mut body, list.len() as u32);
        for (x, y, z) in list {
            let state = blocks
                .chunks
                .get_block_state(azalea::BlockPos::new(x, y, z))
                .unwrap_or_default();
            let place = ((y - min_y) & 15) << 8 | (z & 15) << 4 | (x & 15);
            body.extend((place as u16).to_le_bytes());
            form::var(&mut body, stream.names.index(state));
            stream.changes += 1;
        }
    }
    Some(stream.names.message(2, &body))
}

/// The first message of `radius` chunks around `center`, the sections of `window` (from the
/// bot's own, to each side) alone.
fn first(
    names: &mut Names,
    blocks: &Blocks,
    center: ChunkPos,
    radius: i32,
    window: Option<(i32, i32)>,
    pack: Pack,
) -> (Vec<u8>, usize, usize) {
    let mut body = Vec::new();
    body.push(radius as u8);
    body.extend((center.x).to_le_bytes());
    body.extend((center.z).to_le_bytes());
    body.extend((blocks.chunks.min_y() as i16).to_le_bytes());
    body.push((blocks.chunks.height() / 16) as u8);
    let (mut sections, mut missing) = (0, 0);
    for z in center.z - radius..=center.z + radius {
        for x in center.x - radius..=center.x + radius {
            let Some(chunk) = blocks.chunks.get(&ChunkPos::new(x, z)) else {
                missing += 1;
                body.push(0);
                continue;
            };
            let chunk = chunk.read();
            let kept: Vec<_> = chunk
                .sections
                .iter()
                .enumerate()
                .filter(|(index, section)| {
                    !form::is_empty(section)
                        && window
                            .is_none_or(|(middle, reach)| (*index as i32 - middle).abs() <= reach)
                })
                .collect();
            body.push(kept.len() as u8);
            for (index, section) in kept {
                body.push(index as u8);
                form::section(&mut body, names, section, pack);
                sections += 1;
            }
        }
    }
    (names.message(1, &body), sections, missing)
}

type States = Box<[azalea::block::BlockState]>;

/// The first message with every block no eye can reach (a block that hides what's behind it on
/// all six sides; past the area's edge counts as such) named `hidden`: the message, how many
/// those are, and how many blocks its sections hold.
fn masked(
    names: &mut Names,
    blocks: &Blocks,
    center: ChunkPos,
    radius: i32,
) -> (Vec<u8>, usize, usize) {
    let side = (2 * radius + 1) as usize;
    let height = (blocks.chunks.height() / 16) as usize;
    let mut opaque = form::Opaque::default();
    // Every section's states, `None` for one of air.
    let mut read: Vec<Option<States>> = Vec::new();
    let mut solid: Vec<bool> = vec![false; side * side * height * form::BLOCKS];
    for z in 0..side {
        for x in 0..side {
            let at = ChunkPos::new(center.x - radius + x as i32, center.z - radius + z as i32);
            let chunk = blocks.chunks.get(&at);
            for section in 0..height {
                let start = read.len() * form::BLOCKS;
                read.push(chunk.as_ref().and_then(|chunk| {
                    let chunk = chunk.read();
                    let section = chunk.sections.get(section)?;
                    if form::is_empty(section) {
                        return None;
                    }
                    let states = form::states(section);
                    for (slot, state) in solid[start..].iter_mut().zip(&states) {
                        *slot = opaque.of(*state);
                    }
                    Some(states)
                }));
            }
        }
    }
    let wide = side * 16;
    let at = |x: usize, y: usize, z: usize| {
        (((z >> 4) * side + (x >> 4)) * height + (y >> 4)) * form::BLOCKS
            + ((y & 15) << 8 | (z & 15) << 4 | (x & 15))
    };
    let covered = |x: usize, y: usize, z: usize| {
        (y == 0 || solid[at(x, y - 1, z)])
            && (y + 1 < height * 16 && solid[at(x, y + 1, z)])
            && (z == 0 || solid[at(x, y, z - 1)])
            && (z + 1 == wide || solid[at(x, y, z + 1)])
            && (x == 0 || solid[at(x - 1, y, z)])
            && (x + 1 == wide || solid[at(x + 1, y, z)])
    };
    let mut body = vec![radius as u8];
    body.extend(center.x.to_le_bytes());
    body.extend(center.z.to_le_bytes());
    body.extend((blocks.chunks.min_y() as i16).to_le_bytes());
    body.push(height as u8);
    let (mut hidden, mut all) = (0, 0);
    for (number, column) in read.chunks(height).enumerate() {
        let (cx, cz) = (number % side, number / side);
        body.push(column.iter().flatten().count() as u8);
        for (section, states) in column.iter().enumerate() {
            let Some(states) = states else { continue };
            body.push(section as u8);
            let seen: Vec<Option<azalea::block::BlockState>> = states
                .iter()
                .enumerate()
                .map(|(index, state)| {
                    let (x, y, z) = (index & 15, index >> 8, (index >> 4) & 15);
                    (!covered(cx * 16 + x, section * 16 + y, cz * 16 + z)).then_some(*state)
                })
                .collect();
            all += seen.len();
            hidden += seen.iter().filter(|one| one.is_none()).count();
            form::list(&mut body, names, &seen);
        }
    }
    (names.message(1, &body), hidden, all)
}

fn snapshot(watch: &mut Watch, blocks: &Blocks) {
    let Some(center) = watch.center else { return };
    let middle = (watch.from[1] as i32 - watch.min_y) >> 4;
    let mut areas = Vec::new();
    for radius in [1, 2] {
        let (mut raw, mut carried, mut sections_raw, mut count) = (0, 0, 0, 0);
        let mut joined = Vec::new();
        for (&(x, z), (bytes, packed)) in &watch.chunk_packets {
            if (x - center.x).abs() <= radius && (z - center.z).abs() <= radius {
                raw += bytes.len();
                carried += packed;
                count += 1;
                joined.extend(bytes);
            }
        }
        for z in center.z - radius..=center.z + radius {
            for x in center.x - radius..=center.x + radius {
                if let Some(chunk) = blocks.chunks.get(&ChunkPos::new(x, z)) {
                    sections_raw += chunk
                        .read()
                        .sections
                        .iter()
                        .map(|section| section.states.storage.data.len() * 8)
                        .sum::<usize>();
                }
            }
        }
        let mut forms = serde_json::Map::new();
        for (name, window, pack) in [
            ("bits", None, Pack::Bits),
            ("bytes", None, Pack::Bytes),
            ("bytes, 7 sections", Some((middle, 3)), Pack::Bytes),
            ("bits, 7 sections", Some((middle, 3)), Pack::Bits),
        ] {
            let mut names = Names::default();
            let (message, sections, missing) =
                first(&mut names, blocks, center, radius, window, pack);
            // Each step alone, the fastest and the middle of many runs.
            let time = |work: &mut dyn FnMut()| {
                let mut runs: Vec<f64> = (0..60)
                    .map(|_| {
                        let begun = Instant::now();
                        work();
                        begun.elapsed().as_secs_f64() * 1e6
                    })
                    .collect();
                runs.sort_by(f64::total_cmp);
                (runs[0].round(), runs[30].round())
            };
            let encode = time(&mut || {
                let mut names = Names::default();
                std::hint::black_box(first(&mut names, blocks, center, radius, window, pack));
            });
            let mut levels = serde_json::Map::new();
            for level in [1, 6] {
                let packed = form::deflate(&message, level);
                let spent = time(&mut || {
                    std::hint::black_box(form::deflate(&message, level));
                });
                levels.insert(
                    format!("deflate {level}"),
                    json!({ "bytes": packed.len(), "us": spent }),
                );
            }
            forms.insert(
                name.to_owned(),
                json!({
                    "bytes": message.len(), "sections": sections, "missing chunks": missing,
                    "states": names.len(), "encode us": encode, "packed": levels,
                }),
            );
        }
        let mut names = Names::default();
        let (message, hidden, all) = masked(&mut names, blocks, center, radius);
        let begun = Instant::now();
        for _ in 0..20 {
            let mut names = Names::default();
            std::hint::black_box(masked(&mut names, blocks, center, radius));
        }
        let spent = begun.elapsed().as_secs_f64() * 1e6 / 20.0;
        let mut frame = Vec::new();
        write_frame(&mut frame, Duration::ZERO, &message);
        if radius == RADIUS {
            let _ = std::fs::write(
                format!("{}/{}-masked.rec", watch.plan.out, watch.plan.place),
                &frame,
            );
        }
        let masked = json!({
            "bytes": message.len(), "states": names.len(), "encode us": spent.round(),
            "deflate 1": form::deflate(&message, 1).len(), "deflate 6": form::deflate(&message, 6).len(),
            "blocks": all, "of them hidden": hidden,
        });
        areas.push(json!({
            "masked": masked,
            "radius": radius,
            "chunk packets": { "count": count, "bytes": raw, "as carried": carried,
                "in one stream": form::deflate(&joined, 6).len() },
            "azalea's words": sections_raw,
            "forms": forms,
        }));
    }
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for z in center.z - RADIUS..=center.z + RADIUS {
        for x in center.x - RADIUS..=center.x + RADIUS {
            let Some(chunk) = blocks.chunks.get(&ChunkPos::new(x, z)) else {
                continue;
            };
            let mut of_state: HashMap<azalea::block::BlockState, usize> = HashMap::new();
            for section in chunk
                .read()
                .sections
                .iter()
                .filter(|one| !form::is_empty(one))
            {
                for index in 0..form::BLOCKS {
                    *of_state
                        .entry(section.states.get_at_index(index))
                        .or_default() += 1;
                }
            }
            for (state, count) in of_state {
                *counts.entry(form::state_name(state)).or_default() += count;
            }
        }
    }
    let _ = std::fs::write(
        format!("{}/{}.counts.json", watch.plan.out, watch.plan.place),
        serde_json::to_vec(&counts).unwrap_or_default(),
    );
    let biomes: BTreeSet<String> = (-RADIUS..=RADIUS)
        .flat_map(|x| (-RADIUS..=RADIUS).map(move |z| (x, z)))
        .filter_map(|(x, z)| {
            blocks
                .chunks
                .get(&ChunkPos::new(center.x + x, center.z + z))
        })
        .flat_map(|chunk| {
            chunk
                .read()
                .sections
                .iter()
                .map(|section| format!("{} bits", section.biomes.bits_per_entry))
                .collect::<Vec<_>>()
        })
        .collect();
    watch.report = json!({
        "place": watch.plan.place, "at": watch.from, "biome palettes": biomes, "areas": areas,
    });
    // The recording starts with the snapshot every stream of changes builds on.
    for stream in &mut watch.streams {
        let mut names = Names::default();
        let (message, ..) = first(&mut names, blocks, center, stream.radius, None, Pack::Bytes);
        stream.names = names;
        if stream.record {
            write_frame(&mut watch.log, Duration::ZERO, &message);
        }
    }
}

fn finish(watch: &mut Watch, ran: Duration) {
    let secs = ran.as_secs_f64();
    let (cpu, memory) = process();
    let round = |value: f64| (value * 10.0).round() / 10.0;
    let streams: Vec<Value> = watch
        .streams
        .iter()
        .map(|stream| {
            let bytes: usize = stream.sent.iter().sum();
            let packed: usize = stream.packed.iter().sum();
            json!({
                "radius": stream.radius,
                "messages a second": round(stream.sent.len() as f64 / secs),
                "every ms": stream.every.as_millis() as u64,
                "bytes a second": round(bytes as f64 / secs),
                "deflated a second": round(packed as f64 / secs),
                "largest message": stream.sent.iter().max(),
                "changes a second": round(stream.changes as f64 / secs),
                "whole sections": stream.whole,
                "us a second": round(stream.spent.as_secs_f64() * 1e6 / secs),
            })
        })
        .collect();
    let movers: Vec<Value> = watch
        .movers
        .iter()
        .map(|movers| {
            json!({
                "every ms": movers.every.as_millis() as u64,
                "messages": movers.messages,
                "bytes a second": round(movers.bytes as f64 / secs),
                "moved a second": round(movers.moved as f64 / secs),
                "most in the area": movers.most,
                "us a second": round(movers.spent.as_secs_f64() * 1e6 / secs),
            })
        })
        .collect();
    let per_second = |table: &BTreeMap<&'static str, (usize, usize)>| {
        let mut rows: Vec<_> = table.iter().collect();
        rows.sort_by_key(|(_, (_, bytes))| std::cmp::Reverse(*bytes));
        rows.iter()
            .map(|(name, (count, bytes))| {
                json!([
                    name,
                    round(*count as f64 / secs),
                    round(*bytes as f64 / secs)
                ])
            })
            .collect::<Vec<_>>()
    };
    if let Some(report) = watch.report.as_object_mut() {
        report.insert("seconds".into(), json!(round(secs)));
        report.insert("changes".into(), json!(streams));
        report.insert("entities".into(), json!(movers));
        report.insert("entities the bot knows".into(), json!(watch.present));
        report.insert(
            "marking us a second".into(),
            json!(round(watch.marking.as_secs_f64() * 1e6 / secs)),
        );
        report.insert(
            "packets a second [name, count, bytes]".into(),
            json!(per_second(&watch.packets)),
        );
        report.insert(
            "of them block packets in the area".into(),
            json!(per_second(&watch.in_area)),
        );
        report.insert(
            "process cpu ms a second".into(),
            json!(round((cpu - watch.cpu.0) as f64 / secs)),
        );
        report.insert("process memory KiB".into(), json!(memory));
        report.insert("chunk packets read".into(), json!(watch.reads));
    }
    let text = serde_json::to_string_pretty(&watch.report).unwrap_or_default();
    let stem = format!("{}/{}", watch.plan.out, watch.plan.place);
    let _ = std::fs::write(format!("{stem}.json"), &text);
    let _ = std::fs::write(format!("{stem}.rec"), &watch.log);
    println!("{text}");
}
