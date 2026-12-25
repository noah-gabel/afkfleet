//! Which of the server's packets azalea couldn't read (ADR-0062).
//!
//! azalea drops a packet it can't read and goes on with the next. It says so
//! in one place only, an `error` line of its reader's
//! (`azalea::connection::read_packets`): no event, no component, no counter.
//! So fleet-mc listens to that line, there and nowhere else.
//!
//! - **How:** around azalea's reader, and only there, the App's own thread
//!   gets a `tracing` subscriber of fleet-mc's ([`Listener`]) as its default.
//!   It takes note of the reader's lines and hands everything else on, as it
//!   is, to the subscriber that was there before. When the reader is done,
//!   that one is back.
//! - **Whose:** an App runs one session, on a thread of its own, and its
//!   reader reads that session's connection alone. The listener belongs to
//!   the App, so a line can only be its own bot's.
//! - **Whatever the log's level:** the listener asks for these lines itself.
//!   An agent whose `[log]` lets nothing of azalea through, or a process with
//!   no subscriber at all, changes nothing here.
//! - **What's kept:** the packet's name as azalea declares it, how often, and
//!   where it stood among the packets that were read. Never the line: its
//!   text can hold what the server sent, and no more of it is formatted than
//!   the name needs.
//! - **Where it stood:** the reader traces each packet it read, which the
//!   listener counts. A screen's packets mean something else in another
//!   order, so the places are exact or, where that count doesn't fit what
//!   the session got, at both ends of the frame.
//! - **Bounded** whatever a server sends: a count per name, and
//!   [`MOST_PLACES`] places a frame.
//!
//! A name is missing (`None`) when azalea couldn't tell which packet it was:
//! an ID it doesn't know, an empty packet, a frame it couldn't split or
//! decompress. **A line of the reader's that isn't one of those known here
//! counts as such a packet too,** so a changed azalea makes a bot more
//! careful, never less. The connection's end isn't one.
//!
//! [`log`] says how many packets were lost, by name, in place of azalea's
//! line for each.
//!
//! What it rests on is held by the tests below with azalea's own reader and
//! real bytes: an azalea bump that moves or rewords the line fails them.

mod log;

use core::cell::RefCell;
use core::fmt::{self, Write as _};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use azalea::app::{App, Plugin, PreUpdate};
use azalea::connection::read_packets;
use azalea::ecs as bevy_ecs;
use azalea::ecs::message::MessageReader;
use azalea::ecs::resource::Resource;
use azalea::ecs::schedule::IntoScheduleConfigs as _;
use azalea::ecs::system::{NonSendMarker, Res, ResMut};
use azalea::packet::game::ReceiveGamePacketEvent;
use tracing::dispatcher::{self, DefaultGuard, Dispatch};
use tracing::field::{Field, Visit};
use tracing::level_filters::LevelFilter;
use tracing::subscriber::Interest;
use tracing::{Event, Level, Metadata, Subscriber, span};

pub(crate) use self::log::{UnreadLog, UnreadLogPlugin};

/// The target of the lines of azalea's packet reader, which writes one at
/// `error` for every packet it couldn't read. fleet-mc counts those packets
/// itself ([`AzaleaConnector::unread_packets`], and a line of its own at most
/// once a minute for each bot), so a program's log can leave the target out
/// (ADR-0062).
///
/// [`AzaleaConnector::unread_packets`]: crate::AzaleaConnector::unread_packets
pub const PACKET_READER_TARGET: &str = "azalea_client::plugins::connection";

/// The most places kept of one frame. A frame with more has each packet at
/// both its ends.
const MOST_PLACES: usize = 256;

/// The most names counted at once, more than azalea declares packets; any
/// more would be counted without a name.
const MOST_NAMES: usize = 256;

/// The name of a packet, or `None` when azalea couldn't tell which it was.
type Name = Option<Box<str>>;

/// What azalea couldn't read in this frame: set in `PreUpdate`, right after
/// its reader.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Unread {
    /// The packets whose place matters, in the order they came: how many of
    /// the session's game packets of the frame came before, and the name.
    places: Vec<(usize, Name)>,
    /// How many of each name.
    counts: Vec<(Name, u32)>,
}

impl Unread {
    /// The packets whose place matters, in the order they came, each with
    /// how many of the frame's game packets were read before it.
    pub(crate) fn places(&self) -> impl Iterator<Item = (usize, Option<&str>)> {
        self.places
            .iter()
            .map(|(before, name)| (*before, name.as_deref()))
    }

    /// How many packets of each name.
    pub(crate) fn counts(&self) -> impl Iterator<Item = (Option<&str>, u32)> {
        self.counts
            .iter()
            .map(|(name, count)| (name.as_deref(), *count))
    }
}

/// Hears of the packets azalea can't read, as [`Unread`]; see the
/// [module docs](self).
pub(crate) struct UnreadPlugin {
    /// Whether the place of a packet with this name matters.
    pub(crate) placed: fn(Option<&str>) -> bool,
}

impl Plugin for UnreadPlugin {
    fn build(&self, app: &mut App) {
        // azalea registers the message too; registering it again is a no-op,
        // and it lets the plugin work on its own.
        app.add_message::<ReceiveGamePacketEvent>()
            .init_resource::<Unread>()
            .insert_resource(Ear {
                hearing: Arc::default(),
                placed: self.placed,
                listener: None,
            })
            .add_systems(
                PreUpdate,
                (listen.before(read_packets), heard.after(read_packets)),
            );
    }
}

/// The App's listener, and what it noted.
#[derive(Resource)]
struct Ear {
    hearing: Arc<Mutex<Hearing>>,
    placed: fn(Option<&str>) -> bool,
    /// Made at the first frame, before the log that the thread has then.
    listener: Option<Dispatch>,
}

impl Ear {
    fn hearing(&self) -> MutexGuard<'_, Hearing> {
        self.hearing.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

thread_local! {
    /// Puts the thread's own log back when it's dropped: held from
    /// [`listen`] to [`heard`], on the one thread that runs the App.
    static LISTENING: RefCell<Option<DefaultGuard>> = const { RefCell::new(None) };
}

/// Starts to listen, right before azalea's reader runs.
fn listen(_on_the_apps_thread: NonSendMarker, mut ear: ResMut<Ear>) {
    // A reader that panicked left its guard behind: the log it puts back is
    // the one the listener below stands before.
    drop(LISTENING.take());
    *ear.hearing() = Hearing::default();
    let Ear {
        hearing,
        placed,
        listener,
    } = &mut *ear;
    let listener = listener.get_or_insert_with(|| {
        Dispatch::new(Listener {
            log: dispatcher::get_default(Clone::clone),
            hearing: Arc::clone(hearing),
            placed: *placed,
        })
    });
    LISTENING.set(Some(dispatcher::set_default(listener)));
}

/// Ends it, right after azalea's reader ran, and keeps what was heard.
fn heard(
    _on_the_apps_thread: NonSendMarker,
    ear: Res<Ear>,
    mut unread: ResMut<Unread>,
    mut packets: MessageReader<ReceiveGamePacketEvent>,
) {
    drop(LISTENING.take());
    let game = packets.len();
    packets.clear();
    *unread = core::mem::take(&mut *ear.into_inner().hearing()).unread(game);
}

/// The `tracing` subscriber that stands before the thread's own while
/// azalea's reader runs: it notes the reader's lines, and everything else
/// goes on as it came.
struct Listener {
    /// The subscriber that was there.
    log: Dispatch,
    hearing: Arc<Mutex<Hearing>>,
    placed: fn(Option<&str>) -> bool,
}

impl Listener {
    /// Whether a line is one of the reader's this listens to: what it
    /// couldn't read, and what it did.
    fn notes(metadata: &Metadata<'_>) -> bool {
        metadata.target() == PACKET_READER_TARGET
            && metadata.is_event()
            && matches!(*metadata.level(), Level::ERROR | Level::TRACE)
    }

    fn note(&self, event: &Event<'_>) {
        if *event.metadata().level() == Level::ERROR {
            let mut start = Start::default();
            event.record(&mut start);
            if let Line::Lost(name) = line(&start.0) {
                self.hearing().lost(name, (self.placed)(name));
            }
        } else {
            let mut prefix = Prefix::of(READ);
            event.record(&mut prefix);
            if prefix.found {
                let mut hearing = self.hearing();
                hearing.read = hearing.read.saturating_add(1);
            }
        }
    }

    fn hearing(&self) -> MutexGuard<'_, Hearing> {
        self.hearing.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// `current_span` stays the trait's own answer, "unknown", since `tracing`
/// doesn't name its type: only `Span::current()` asks for it, which azalea's
/// reader never calls. The span an event or a new span is in is the log's own
/// to know.
impl Subscriber for Listener {
    /// The log says for itself, as one of the process's subscribers, what it
    /// wants of every callsite, so the listener only answers for its own.
    fn register_callsite(&self, metadata: &'static Metadata<'static>) -> Interest {
        if Self::notes(metadata) {
            Interest::always()
        } else {
            Interest::never()
        }
    }

    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        Self::notes(metadata) || self.log.enabled(metadata)
    }

    fn max_level_hint(&self) -> Option<LevelFilter> {
        Some(LevelFilter::TRACE)
    }

    fn event(&self, event: &Event<'_>) {
        let metadata = event.metadata();
        if Self::notes(metadata) {
            self.note(event);
            // It came because the listener asked for it.
            if !self.log.enabled(metadata) {
                return;
            }
        }
        self.log.event(event);
    }

    fn new_span(&self, attributes: &span::Attributes<'_>) -> span::Id {
        self.log.new_span(attributes)
    }

    fn record(&self, span: &span::Id, values: &span::Record<'_>) {
        self.log.record(span, values);
    }

    fn record_follows_from(&self, span: &span::Id, follows: &span::Id) {
        self.log.record_follows_from(span, follows);
    }

    fn enter(&self, span: &span::Id) {
        self.log.enter(span);
    }

    fn exit(&self, span: &span::Id) {
        self.log.exit(span);
    }

    fn clone_span(&self, span: &span::Id) -> span::Id {
        self.log.clone_span(span)
    }

    fn try_close(&self, span: span::Id) -> bool {
        self.log.try_close(span)
    }
}

/// What a line of azalea's reader says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line<'a> {
    /// A packet was lost: its name, if the line gives one.
    Lost(Option<&'a str>),
    /// Nothing about a packet.
    Else,
}

/// How the reader's trace of a packet it read starts.
const READ: &str = "Packet: ";

/// Reads the start of an `error` line of azalea's reader.
fn line(text: &str) -> Line<'_> {
    // The connection's end, which the session hears of itself, and a key
    // the bot couldn't send.
    if text.starts_with("Error reading packet from Client: IoError")
        || text.starts_with("Error sending key packet")
    {
        return Line::Else;
    }
    let error = text
        .strip_prefix("Error reading packet: ")
        .or_else(|| text.strip_prefix("Error reading injected packet: "));
    Line::Lost(error.and_then(|error| {
        // azalea looks for bytes left over behind a packet only in a build
        // with debug assertions: the tests hear that line, the shipped
        // agent never does (ADR-0062, U1).
        let named = error
            .strip_prefix("Error reading packet ")
            .or_else(|| error.strip_prefix("Leftover data after reading packet "))?;
        let end = named.find(|c: char| !matches!(c, 'a'..='z' | '0'..='9' | '_'))?;
        named.get(..end).filter(|name| !name.is_empty())
    }))
}

/// What the listener noted in one run of azalea's reader.
#[derive(Debug, Default)]
struct Hearing {
    /// How many packets were read, of any phase.
    read: usize,
    places: Vec<(usize, Name)>,
    counts: Vec<(Name, u32)>,
    /// Whether a place didn't fit.
    crowded: bool,
}

impl Hearing {
    /// A packet was lost here. `placed` says whether its place matters.
    fn lost(&mut self, name: Option<&str>, placed: bool) {
        add(&mut self.counts, name, 1);
        if !placed {
            return;
        }
        // Two of a name with nothing read between them are one place.
        let known = (self.places.iter().rev())
            .take_while(|(before, _)| *before == self.read)
            .any(|(_, lost)| lost.as_deref() == name);
        if known {
            return;
        }
        // Past the bound only that a name was lost at all is kept.
        self.crowded |= self.places.len() >= MOST_PLACES;
        if !self.crowded || !self.places.iter().any(|(_, lost)| lost.as_deref() == name) {
            self.places.push((self.read, name.map(Into::into)));
        }
    }

    /// What the frame lost, for a session that got `game` game packets in
    /// it: the places as they were noted, if every packet read was one of
    /// those, and both ends of the frame if not.
    fn unread(self, game: usize) -> Unread {
        let places = if self.read == game && !self.crowded {
            self.places
        } else {
            let mut names: Vec<Name> = Vec::new();
            for (_, name) in self.places {
                if !names.contains(&name) {
                    names.push(name);
                }
            }
            let first = names.iter().cloned().map(|name| (0, name));
            let last = names.iter().cloned().map(|name| (usize::MAX, name));
            first.chain(last).collect()
        };
        Unread {
            places,
            counts: self.counts,
        }
    }
}

/// Counts `more` packets of `name`, past [`MOST_NAMES`] without one.
fn add(counts: &mut Vec<(Name, u32)>, name: Option<&str>, more: u32) {
    if let Some((_, count)) = (counts.iter_mut()).find(|(counted, _)| counted.as_deref() == name) {
        *count = count.saturating_add(more);
    } else if name.is_none() || counts.len() < MOST_NAMES {
        counts.push((name.map(Into::into), more));
    } else {
        add(counts, None, more);
    }
}

/// The start of a line's text: no more than its bound is ever formatted.
#[derive(Debug, Default)]
struct Start(String);

impl Start {
    /// Room for the longest line up to and with a packet's name.
    const MOST: usize = 128;
}

impl fmt::Write for Start {
    fn write_str(&mut self, part: &str) -> fmt::Result {
        let room = Self::MOST.saturating_sub(self.0.len());
        let fits = part.get(..part.floor_char_boundary(room)).unwrap_or("");
        self.0.push_str(fits);
        if fits.len() == part.len() {
            Ok(())
        } else {
            Err(fmt::Error)
        }
    }
}

impl Visit for Start {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        if field.name() == "message" {
            // An error only says that the bound was reached.
            let _ = write!(self, "{value:?}");
        }
    }
}

/// Whether a line's text starts with a prefix: no more of it is formatted
/// than that.
#[derive(Debug)]
struct Prefix {
    /// What's left of the prefix to find.
    left: &'static str,
    found: bool,
}

impl Prefix {
    const fn of(prefix: &'static str) -> Self {
        Self {
            left: prefix,
            found: false,
        }
    }
}

impl fmt::Write for Prefix {
    fn write_str(&mut self, part: &str) -> fmt::Result {
        if part.starts_with(self.left) {
            self.found = true;
            return Err(fmt::Error);
        }
        self.left = self.left.strip_prefix(part).ok_or(fmt::Error)?;
        Ok(())
    }
}

impl Visit for Prefix {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        if field.name() == "message" {
            // An error only says that there's no more to know.
            let _ = write!(self, "{value:?}");
        }
    }
}

#[cfg(test)]
mod tests {
    use core::time::Duration;
    use std::time::Instant;

    use azalea::connection::{ConnectionPlugin, RawConnection};
    use azalea::ecs::entity::Entity;
    use azalea::packet::PacketPlugin;
    use azalea::protocol::packets::ConnectionProtocol;
    use azalea::protocol::packets::game::c_set_player_team::{
        self, CollisionRule, NameTagVisibility, Parameters,
    };
    use azalea::protocol::packets::game::{
        ClientboundContainerSetContent, ClientboundGamePacket, ClientboundOpenScreen,
        ClientboundSetPlayerTeam, ClientboundSystemChat,
    };
    use azalea::registry::builtin::{ItemKind, MenuKind};
    use azalea::registry::item::{ItemStack, components};
    use rstest::rstest;

    use super::*;
    use crate::testing::{Wire, Written, mark, sent_with};

    /// A line of chat, which azalea reads and which needs nothing of the
    /// bot.
    fn read() -> Vec<u8> {
        sent_with(&chat(), &Written::Plain.nbt())
    }

    fn chat() -> ClientboundGamePacket {
        ClientboundGamePacket::SystemChat(ClientboundSystemChat {
            content: mark(),
            overlay: false,
        })
    }

    fn opening() -> ClientboundGamePacket {
        ClientboundGamePacket::OpenScreen(ClientboundOpenScreen {
            container_id: 1,
            menu_type: MenuKind::Generic9x3,
            title: mark(),
        })
    }

    fn content() -> ClientboundGamePacket {
        ClientboundGamePacket::ContainerSetContent(ClientboundContainerSetContent {
            container_id: 1,
            state_id: 1,
            items: vec![
                ItemStack::new(ItemKind::Diamond, 1)
                    .with_component(components::CustomName { name: mark() }),
            ],
            carried_item: ItemStack::Empty,
        })
    }

    pub(super) fn team() -> ClientboundGamePacket {
        ClientboundGamePacket::SetPlayerTeam(ClientboundSetPlayerTeam {
            name: "hud".into(),
            method: c_set_player_team::Method::Change(Parameters {
                display_name: mark(),
                options: 0,
                nametag_visibility: NameTagVisibility::Always,
                collision_rule: CollisionRule::Always,
                color: None,
                player_prefix: "".into(),
                player_suffix: "".into(),
            }),
        })
    }

    /// `packet` with a text azalea can't read.
    pub(super) fn unread(packet: &ClientboundGamePacket) -> Vec<u8> {
        sent_with(packet, &Written::Sprite.nbt())
    }

    /// A packet whose ID azalea doesn't know.
    const NO_SUCH_ID: [u8; 2] = [0xff, 0x7f];

    /// Every packet but a team's has a place.
    fn placed(name: Option<&str>) -> bool {
        name != Some("set_player_team")
    }

    /// An App with azalea's own reader and the plugin, and a bot whose
    /// packets the test hands azalea as bytes.
    pub(super) struct Reader {
        pub(super) app: App,
        bot: Entity,
    }

    impl Reader {
        pub(super) fn new() -> Self {
            Self::in_phase(ConnectionProtocol::Game)
        }

        fn in_phase(phase: ConnectionProtocol) -> Self {
            let mut app = App::new();
            app.add_plugins((PacketPlugin, ConnectionPlugin, UnreadPlugin { placed }));
            let bot = app
                .world_mut()
                .spawn(RawConnection::new_networkless(phase))
                .id();
            Self { app, bot }
        }

        /// A frame in which the server's `packets` came.
        pub(super) fn frame(&mut self, packets: impl IntoIterator<Item = Vec<u8>>) -> Unread {
            self.app
                .world_mut()
                .get_mut::<RawConnection>(self.bot)
                .unwrap()
                .injected_clientbound_packets
                .extend(packets.into_iter().map(Vec::into_boxed_slice));
            self.app.update();
            self.unread()
        }

        fn unread(&self) -> Unread {
            self.app.world().resource::<Unread>().clone()
        }
    }

    /// A packet's name as [`Unread`] keeps it.
    fn boxed(name: &str) -> Box<str> {
        name.into()
    }

    // --- What is heard, with azalea's own reader ---

    #[rstest]
    #[case::an_opening(opening(), "open_screen")]
    #[case::a_content(content(), "container_set_content")]
    #[case::a_team(team(), "set_player_team")]
    fn a_packet_azalea_cant_read_is_heard_by_its_name(
        #[case] packet: ClientboundGamePacket,
        #[case] name: &str,
    ) {
        let mut reader = Reader::new();

        let heard = reader.frame([unread(&packet)]);

        assert_eq!(heard.counts, [(Some(boxed(name)), 1)]);
    }

    #[test]
    fn a_kick_at_the_login_is_heard_by_its_name() {
        let mut reader = Reader::in_phase(ConnectionProtocol::Login);
        // The login's kick is the state's first packet, and its text is JSON.
        let reason = r#"{"sprite":"minecraft:block/stone"}"#;
        let mut bytes = vec![0, u8::try_from(reason.len()).unwrap()];
        bytes.extend_from_slice(reason.as_bytes());

        let heard = reader.frame([bytes]);

        assert_eq!(heard.counts, [(Some(boxed("login_disconnect")), 1)]);
    }

    #[rstest]
    #[case::an_id_it_doesnt_know(NO_SUCH_ID.to_vec())]
    #[case::nothing(Vec::new())]
    fn a_packet_azalea_cant_even_tell_is_heard_without_a_name(#[case] bytes: Vec<u8>) {
        let mut reader = Reader::new();

        let heard = reader.frame([bytes]);

        assert_eq!(heard.counts, [(None, 1)]);
        assert_eq!(heard.places, [(0, None)]);
    }

    /// What azalea lost most of on a server with a sidebar, until the pinned
    /// commit (ADR-0064).
    #[test]
    fn a_text_with_a_dark_shadow_loses_no_packet() {
        let mut reader = Reader::new();

        let heard = reader
            .frame([team(), chat()].map(|packet| sent_with(&packet, &Written::DarkShadow.nbt())));

        assert_eq!(heard, Unread::default());
    }

    #[test]
    fn a_frame_that_was_read_whole_leaves_nothing() {
        let mut reader = Reader::new();
        reader.frame([unread(&opening())]);

        let heard = reader.frame([read(), read()]);

        assert_eq!(heard, Unread::default());
    }

    #[test]
    fn each_packets_place_among_the_ones_that_were_read_is_kept() {
        let mut reader = Reader::new();

        let heard = reader.frame([
            unread(&opening()),
            read(),
            unread(&content()),
            unread(&content()),
            read(),
            read(),
            unread(&content()),
            unread(&opening()),
        ]);

        assert_eq!(
            heard.places,
            [
                (0, Some(boxed("open_screen"))),
                (1, Some(boxed("container_set_content"))),
                (3, Some(boxed("container_set_content"))),
                (3, Some(boxed("open_screen"))),
            ]
        );
        assert_eq!(
            heard.counts,
            [
                (Some(boxed("open_screen")), 2),
                (Some(boxed("container_set_content")), 3)
            ]
        );
    }

    /// The same over a socket, with azalea's own framing.
    #[test]
    fn what_comes_over_the_connection_is_heard_as_well() {
        let mut reader = Reader::new();
        let mut wire = Wire::connect(reader.app.world_mut(), reader.bot);
        wire.send(&[read(), unread(&content())]);

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut heard = Unread::default();
        while heard == Unread::default() && Instant::now() < deadline {
            reader.app.update();
            heard = reader.unread();
        }

        assert_eq!(heard.counts, [(Some(boxed("container_set_content")), 1)]);
    }

    #[test]
    fn the_connections_end_is_no_packet() {
        let mut reader = Reader::new();
        let mut wire = Wire::connect(reader.app.world_mut(), reader.bot);
        wire.hang_up();

        let deadline = Instant::now() + Duration::from_secs(5);
        let alive = |reader: &Reader| {
            let world = reader.app.world();
            world.get::<RawConnection>(reader.bot).unwrap().is_alive()
        };
        while alive(&reader) && Instant::now() < deadline {
            reader.app.update();
            assert_eq!(reader.unread(), Unread::default());
        }

        assert!(!alive(&reader), "azalea saw the end within the bound");
    }

    // --- The line ---

    #[rstest]
    #[case::read(
        "Error reading packet: Error reading packet open_screen (id 57): no",
        Line::Lost(Some("open_screen"))
    )]
    #[case::left_over(
        "Error reading packet: Leftover data after reading packet login: [1, 2]",
        Line::Lost(Some("login"))
    )]
    #[case::injected(
        "Error reading injected packet: Error reading packet sound (id 1): no",
        Line::Lost(Some("sound"))
    )]
    #[case::unknown_id(
        "Error reading packet: Unknown packet id 300 in state game",
        Line::Lost(None)
    )]
    #[case::no_id("Error reading packet: Couldn't read packet id", Line::Lost(None))]
    #[case::cut_in_the_name(
        "Error reading packet: Error reading packet open_scr",
        Line::Lost(None)
    )]
    #[case::no_name(
        "Error reading packet: Error reading packet  (id 1): no",
        Line::Lost(None)
    )]
    #[case::decompress(
        "Error reading packet from Client: Decompress { source: ",
        Line::Lost(None)
    )]
    #[case::frame(
        "Error reading packet from Client: FrameSplitter { source: ",
        Line::Lost(None)
    )]
    #[case::not_known_here("The packet reader gave up", Line::Lost(None))]
    #[case::the_connections_end("Error reading packet from Client: IoError { source: ", Line::Else)]
    #[case::a_key("Error sending key packet: WrongState", Line::Else)]
    fn a_line_of_the_readers_says_which_packet_was_lost(
        #[case] text: &str,
        #[case] says: Line<'_>,
    ) {
        assert_eq!(line(text), says);
    }

    // --- Whatever the log lets through ---

    /// A subscriber nothing gets through.
    struct Silent;

    impl Subscriber for Silent {
        fn register_callsite(&self, _: &'static Metadata<'static>) -> Interest {
            Interest::never()
        }
        fn enabled(&self, _: &Metadata<'_>) -> bool {
            false
        }
        fn max_level_hint(&self) -> Option<LevelFilter> {
            Some(LevelFilter::OFF)
        }
        fn new_span(&self, _: &span::Attributes<'_>) -> span::Id {
            span::Id::from_u64(1)
        }
        fn record(&self, _: &span::Id, _: &span::Record<'_>) {}
        fn record_follows_from(&self, _: &span::Id, _: &span::Id) {}
        fn event(&self, _: &Event<'_>) {
            panic!("an event got through");
        }
        fn enter(&self, _: &span::Id) {}
        fn exit(&self, _: &span::Id) {}
    }

    /// The log's filter decides what an operator reads, never what the bot
    /// knows.
    #[test]
    fn a_log_that_lets_nothing_through_changes_nothing() {
        tracing::subscriber::set_global_default(Silent).unwrap();
        let mut reader = Reader::new();

        let first = reader.frame([read(), unread(&opening())]);
        let second = reader.frame([unread(&content())]);

        assert_eq!(first.places, [(1, Some(boxed("open_screen")))]);
        assert_eq!(second.counts, [(Some(boxed("container_set_content")), 1)]);
    }

    /// Notes the target and the level of every event that reaches it, of
    /// those it asks for: errors, and a target of the test's own.
    #[derive(Debug, Default, Clone)]
    struct Noting(Arc<Mutex<Vec<(String, Level)>>>);

    impl Noting {
        fn wants(metadata: &Metadata<'_>) -> bool {
            *metadata.level() == Level::ERROR || metadata.target() == "a_test"
        }
    }

    impl Subscriber for Noting {
        fn enabled(&self, metadata: &Metadata<'_>) -> bool {
            Self::wants(metadata)
        }
        fn new_span(&self, _: &span::Attributes<'_>) -> span::Id {
            span::Id::from_u64(1)
        }
        fn record(&self, _: &span::Id, _: &span::Record<'_>) {}
        fn record_follows_from(&self, _: &span::Id, _: &span::Id) {}
        fn event(&self, event: &Event<'_>) {
            let metadata = event.metadata();
            assert!(Self::wants(metadata), "{metadata:?} wasn't asked for");
            self.0
                .lock()
                .unwrap()
                .push((metadata.target().to_owned(), *metadata.level()));
        }
        fn enter(&self, _: &span::Id) {}
        fn exit(&self, _: &span::Id) {}
    }

    /// The listener stands before the log for the reader's run only, and
    /// hands on what isn't its own: the log gets what it asks for, and
    /// nothing it doesn't.
    #[test]
    fn the_log_gets_what_it_asks_for_and_nothing_else() {
        let log = Noting::default();
        let subscriber = Dispatch::new(log.clone());
        let (heard, after) = dispatcher::with_default(&subscriber, || {
            let mut reader = Reader::new();
            let heard = reader.frame([read(), unread(&opening()), read()]);
            tracing::trace!(target: "a_test", "after the frame");
            (heard, dispatcher::get_default(Dispatch::is::<Noting>))
        });

        assert_eq!(heard.places, [(1, Some(boxed("open_screen")))]);
        assert!(after, "the log is the thread's own again");
        assert_eq!(
            *log.0.lock().unwrap(),
            [
                (PACKET_READER_TARGET.to_owned(), Level::ERROR),
                ("a_test".to_owned(), Level::TRACE)
            ]
        );
    }

    // --- Whose it is ---

    /// Two sessions' Apps, their frames one after the other on one thread
    /// and at once on two: each hears of its own packets only.
    #[test]
    fn a_bot_hears_of_its_own_packets_only() {
        let mut first = Reader::new();
        let mut second = Reader::new();
        let one = first.frame([unread(&opening())]);
        let other = second.frame([read()]);

        let apart = std::thread::scope(|scope| {
            let frames = |packet: ClientboundGamePacket| {
                scope.spawn(move || {
                    let mut reader = Reader::new();
                    let mut counted = 0;
                    for _ in 0..100 {
                        for (name, count) in reader.frame([unread(&packet), read()]).counts() {
                            assert_eq!(name, Some(name_of(&packet)));
                            counted += count;
                        }
                    }
                    counted
                })
            };
            [frames(opening()), frames(team())].map(|thread| thread.join().unwrap())
        });

        assert_eq!(one.counts, [(Some(boxed("open_screen")), 1)]);
        assert_eq!(other, Unread::default());
        assert_eq!(apart, [100, 100]);
    }

    fn name_of(packet: &ClientboundGamePacket) -> &'static str {
        match packet {
            ClientboundGamePacket::OpenScreen(_) => "open_screen",
            _ => "set_player_team",
        }
    }

    // --- Bounded ---

    #[test]
    fn a_flood_of_a_packet_without_a_place_is_one_count() {
        let mut reader = Reader::new();
        let flood = (0..5_000).flat_map(|_| [unread(&team()), read()]);

        let heard = reader.frame(flood);

        assert_eq!(heard.counts, [(Some(boxed("set_player_team")), 5_000)]);
        assert_eq!(heard.places, []);
    }

    /// More places than are kept: each packet stands at both ends of the
    /// frame, so whatever was read in it comes after one of them and before
    /// another.
    #[test]
    fn more_places_than_are_kept_are_both_ends_of_the_frame() {
        let mut hearing = Hearing::default();
        for _ in 0..10_000 {
            hearing.lost(Some("container_set_content"), true);
            hearing.lost(Some("open_screen"), true);
            hearing.read += 1;
        }
        assert!(hearing.places.len() <= MOST_PLACES);

        let heard = hearing.unread(10_000);

        assert_eq!(heard.places, both_ends());
        assert_eq!(
            heard.counts,
            [
                (Some(boxed("container_set_content")), 10_000),
                (Some(boxed("open_screen")), 10_000)
            ]
        );
    }

    /// However many places came before it, a name is never left out.
    #[test]
    fn a_name_that_first_comes_past_the_bound_has_its_places_too() {
        let mut hearing = Hearing::default();
        for _ in 0..=MOST_PLACES {
            hearing.lost(Some("container_set_content"), true);
            hearing.read += 1;
        }
        hearing.lost(Some("open_screen"), true);

        let heard = hearing.unread(MOST_PLACES + 1);

        assert_eq!(heard.places, both_ends());
    }

    /// A frame of the login's last packets and the game's first: the
    /// listener can't tell the one from the other, so the session's own
    /// count doesn't fit.
    #[test]
    fn places_that_dont_fit_what_the_session_got_are_both_ends_of_the_frame() {
        let mut hearing = Hearing {
            read: 2,
            ..Hearing::default()
        };
        hearing.lost(Some("container_set_content"), true);
        hearing.lost(Some("open_screen"), true);

        let heard = hearing.unread(1);

        assert_eq!(heard.places, both_ends());
    }

    fn both_ends() -> [(usize, Name); 4] {
        [
            (0, Some(boxed("container_set_content"))),
            (0, Some(boxed("open_screen"))),
            (usize::MAX, Some(boxed("container_set_content"))),
            (usize::MAX, Some(boxed("open_screen"))),
        ]
    }

    #[test]
    fn more_names_than_are_counted_are_counted_without_one() {
        let mut hearing = Hearing::default();
        for name in 0..MOST_NAMES + 10 {
            hearing.lost(Some(&format!("packet_{name}")), false);
        }

        let heard = hearing.unread(0);

        assert_eq!(heard.counts.len(), MOST_NAMES + 1);
        assert_eq!(heard.counts.last(), Some(&(None, 10)));
    }

    /// A text that never ends is formatted no further than the bound.
    #[test]
    fn no_more_of_a_line_is_formatted_than_its_name_needs() {
        struct Endless;
        impl fmt::Display for Endless {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                loop {
                    f.write_str("é")?;
                }
            }
        }
        let mut start = Start::default();

        assert!(write!(start, "x{Endless}").is_err());

        assert_eq!(start.0.len(), Start::MOST - 1, "a char isn't cut");
    }
}
