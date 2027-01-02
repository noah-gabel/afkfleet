//! A bot's live view on the wire (Plan.md P18.9; ADR-0081): the server's
//! [`WatchView`] and [`ViewTaken`], the agent's [`ViewPart`] and
//! [`ViewStatus`], and how a message of the view becomes parts and a message
//! again.
//!
//! - **What crosses are the messages of fleet-core's
//!   [`live_view`](fleet_core::live_view), deflated** (ADR-0076). The server
//!   never inflates or reads one. What it has to know stands beside the bytes:
//!   where a picture begins, where a message ends, and how the view stands.
//! - **A message travels in parts** of at most [`VIEW_PART_MAX_BYTES`]
//!   ([`ViewMessage::parts`]), and the agent has at most
//!   [`VIEW_UNTAKEN_MAX_BYTES`] on the way that the server hasn't taken, over
//!   all its bots. What was handed to the connection can't be overtaken, so
//!   this is all that a chat line, a status or a heartbeat ever waits behind.
//! - **Only for an agent whose hello names a [`VIEWS_LEVEL`]:** an older one
//!   ends its stream at a message it can't read, so the server never sends it
//!   a [`WatchView`] or a [`ViewTaken`]. And an agent sends a [`ViewPart`] or a
//!   [`ViewStatus`] only to a server that sent it a [`WatchView`]: an older
//!   server drops each with a `debug` line, as it drops whatever doesn't
//!   convert, and the stream goes on. Nobody would see the view, and since
//!   that server never sends a [`ViewTaken`], the agent would stop behind its
//!   first [`VIEW_UNTAKEN_MAX_BYTES`]. So a level 2 that says more to the
//!   server needs the server's word first that it reads it: what it can't read
//!   is lost, and the agent never learns of it.
//!
//! # The watch
//! - **[`WatchView::ask`] is the newest ask for a picture.** It rises whenever
//!   somebody needs a new one, a watch's first viewer included, and never falls
//!   for a bot while the stream lasts. A higher one asks the agent to begin a
//!   picture as soon as the view's own pace allows it; the same one again asks
//!   for nothing; none ends the watch.
//! - **The first message of every watch is a [`ViewStatus`],** also when there's
//!   nothing to say. So what the server keeps is never an older watch's for
//!   long, whatever was on its way when that one ended.
//! - **A watch ends** with its stream, with the bot's `Unassign` and with a
//!   [`WatchView`] without an ask. It doesn't survive an `Unassign` followed by
//!   an `Assign`: the server sends it again. It goes on over the bot's own
//!   reconnects.
//! - **A watch for a bot the agent doesn't hold, or for one bot more than it
//!   takes at once, is ignored** with a `debug` line, and never ends the stream.
//! - **The server drops a part or a status for a bot it doesn't watch, or from a
//!   stream that doesn't hold the bot assigned,** and never ends the stream for
//!   it: one can be on its way when a watch ends. A dropped part counts as taken
//!   all the same, or the agent would wait for ever.
//!
//! # Why there's no picture
//! [`ViewStatus`] tells two things apart that look the same to a viewer:
//! - **Still coming:** no picture, or one that isn't whole yet, and
//!   [`ViewLacks::Nothing`]. There's nothing to do but wait.
//! - **Something the Minecraft server sent couldn't be read**
//!   ([`ViewLacks::Unreadable`]; ADR-0080, R3): what's missing comes back only
//!   when that server sends it again, which for a bot that stands still is at
//!   its next connection. It can be true while a picture runs, and a new
//!   picture doesn't end it.
//!
//! # What must not reach a log
//! The bytes say where a bot stands and what's around it, to whoever inflates
//! them. So no `Debug` here prints them, and none of the generated message
//! either (ADR-0063).

use core::fmt;
use core::num::NonZeroU64;

use fleet_core::id::BotId;
use fleet_core::live_view::caps::MAX_MESSAGE;

use crate::convert::{enum_from_wire, id_from_wire, id_to_wire};
use crate::generated as wire;
use crate::{ConvertError, Problem};

/// The level of the live view this build's wire speaks, as an agent's hello
/// names it. 0 is an agent from before it, **and what every agent says until it
/// can send a view** ([`ViewSupport::NONE`]).
pub const VIEWS_LEVEL: u32 = 1;

/// The most bytes of a message one [`ViewPart`] carries. Between two parts any
/// other message goes first.
pub const VIEW_PART_MAX_BYTES: usize = 16 * 1024;

/// The most bytes of views an agent has on the way that the server hasn't
/// named as taken ([`ViewTaken`]), over all its bots: half a second on a line
/// of 1 Mbit/s.
pub const VIEW_UNTAKEN_MAX_BYTES: usize = 64 * 1024;

/// The most bytes of a whole message: fleet-core's largest, deflated.
pub const VIEW_MESSAGE_MAX_BYTES: usize = MAX_MESSAGE;

/// What an agent's hello says of the live view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewSupport {
    /// The level it can send: 0 for an agent from before the live view, whose
    /// hello has none. The server sends a [`WatchView`] or a [`ViewTaken`] only
    /// to an agent that names at least [`VIEWS_LEVEL`].
    pub level: u32,
    /// How many bots' views it sends at once, which is its machine's to say;
    /// nothing at level 0. The server never watches more of its bots.
    pub at_once: u32,
}

impl ViewSupport {
    /// An agent that sends no view.
    pub const NONE: Self = Self {
        level: 0,
        at_once: 0,
    };
}

/// An ask's number, from 1. Each stream counts its own, and a higher one is
/// newer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ViewAsk(NonZeroU64);

impl ViewAsk {
    /// A stream's first ask.
    pub const FIRST: Self = Self(NonZeroU64::MIN);

    /// Wraps an ask's number.
    #[must_use]
    pub const fn new(number: NonZeroU64) -> Self {
        Self(number)
    }

    /// Returns the number.
    #[must_use]
    pub const fn get(self) -> NonZeroU64 {
        self.0
    }

    /// The ask behind this one.
    #[must_use]
    pub const fn next(self) -> Self {
        Self(self.0.saturating_add(1))
    }
}

/// Whether a bot's view is watched, and the newest ask for a picture. The
/// module's docs say what an agent does with one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WatchView {
    /// The bot.
    pub bot_id: BotId,
    /// The newest ask; `None` when nobody watches any more.
    pub ask: Option<ViewAsk>,
}

/// A part of one message of a bot's view. Its `Debug` shows how many bytes it
/// has, never one of them.
#[derive(Clone, PartialEq, Eq)]
pub struct ViewPart {
    /// The bot.
    pub bot_id: BotId,
    /// The bytes, 1 to [`VIEW_PART_MAX_BYTES`].
    pub data: Vec<u8>,
    /// Whether a picture begins here. Such a part always begins a message too.
    pub begins_picture: bool,
    /// Whether the message ends here.
    pub ends_message: bool,
}

/// The bot, the flags and a count; never the bytes (the module's docs).
impl fmt::Debug for ViewPart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            bot_id,
            data,
            begins_picture,
            ends_message,
        } = self;
        f.debug_struct("ViewPart")
            .field("bot_id", bot_id)
            .field("bytes", &data.len())
            .field("begins_picture", begins_picture)
            .field("ends_message", ends_message)
            .finish()
    }
}

/// How a bot's view stands, whole, at this place among the bot's parts. The
/// module's docs say what each pair means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewStatus {
    /// The bot.
    pub bot_id: BotId,
    /// Whether what was told before no longer holds. There's no picture then
    /// until the next part that begins one, which ends this without a message
    /// of its own.
    pub no_picture: bool,
    /// What the view can't show. It holds until a status says otherwise.
    pub lacks: ViewLacks,
}

/// What a bot's view can't show, and why.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ViewLacks {
    /// Nothing: what isn't there yet is still coming.
    Nothing,
    /// All or a part of what's around the bot, since something the Minecraft
    /// server sent couldn't be read.
    Unreadable,
}

/// How many bytes of views the server has taken from the stream: every
/// [`ViewPart::data`] since it began, whichever bot it was about, used or
/// dropped.
///
/// It's a running count, so the newest says all that the ones before it said:
/// a server that has one waiting replaces it, and never lets them queue up. An
/// agent takes the highest it has read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct ViewTaken {
    /// The count.
    pub bytes: u64,
}

/// A whole message of a bot's view, deflated. Its `Debug` shows how many bytes
/// it has, never one of them.
#[derive(Clone, PartialEq, Eq)]
pub struct ViewMessage {
    begins_picture: bool,
    data: Vec<u8>,
}

impl ViewMessage {
    /// A message of `data`, which begins a picture or goes on with one.
    ///
    /// # Errors
    /// [`Problem::Missing`] for no bytes, [`Problem::TooLong`] for more than
    /// [`VIEW_MESSAGE_MAX_BYTES`].
    pub fn try_new(data: Vec<u8>, begins_picture: bool) -> Result<Self, ConvertError> {
        bounded(data.len(), VIEW_MESSAGE_MAX_BYTES)?;
        Ok(Self {
            begins_picture,
            data,
        })
    }

    /// Whether it begins a picture.
    #[must_use]
    pub const fn begins_picture(&self) -> bool {
        self.begins_picture
    }

    /// Its bytes.
    #[must_use]
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Its bytes, for a viewer's socket.
    #[must_use]
    pub fn into_data(self) -> Vec<u8> {
        self.data
    }

    /// The parts it travels in as `bot_id`'s, in order: every one full but the
    /// last.
    pub fn parts(&self, bot_id: BotId) -> impl ExactSizeIterator<Item = ViewPart> {
        let chunks = self.data.chunks(VIEW_PART_MAX_BYTES);
        let last = chunks.len().saturating_sub(1);
        chunks.enumerate().map(move |(n, data)| ViewPart {
            bot_id,
            data: data.to_vec(),
            begins_picture: self.begins_picture && n == 0,
            ends_message: n == last,
        })
    }
}

/// What it begins and a count; never the bytes (the module's docs).
impl fmt::Debug for ViewMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            begins_picture,
            data,
        } = self;
        f.debug_struct("ViewMessage")
            .field("begins_picture", begins_picture)
            .field("bytes", &data.len())
            .finish()
    }
}

/// One bot's parts on their way back to messages, in the order they came.
///
/// It gives out nothing until a part begins a picture: at a watch's start,
/// behind [`no_picture`](Self::no_picture), and behind a message it refused. It
/// holds one message's bytes at most.
#[derive(Debug, Default)]
pub struct ViewParts(State);

/// Where among a bot's messages the next part falls.
#[derive(Debug, Default)]
enum State {
    /// Everything is dropped until a picture begins.
    #[default]
    Waiting,
    /// The last message ended.
    Between,
    /// A message began and hasn't ended.
    Within(ViewMessage),
}

impl ViewParts {
    /// Takes the next part of this bot. Returns the message it ends.
    ///
    /// # Errors
    /// [`Problem::TooLong`] for a message of more than
    /// [`VIEW_MESSAGE_MAX_BYTES`], which no correct agent sends. It's dropped,
    /// and so is every part until one begins a picture.
    pub fn take(&mut self, part: ViewPart) -> Result<Option<ViewMessage>, ConvertError> {
        let ViewPart {
            bot_id: _,
            data,
            begins_picture,
            ends_message,
        } = part;
        let message = match core::mem::take(&mut self.0) {
            // Whatever wasn't ended before it never will be.
            _ if begins_picture => ViewMessage {
                begins_picture: true,
                data,
            },
            State::Waiting => return Ok(None),
            State::Between => ViewMessage {
                begins_picture: false,
                data,
            },
            State::Within(mut message) => {
                message.data.extend_from_slice(&data);
                message
            }
        };
        bounded(message.data.len(), VIEW_MESSAGE_MAX_BYTES)?;
        if ends_message {
            self.0 = State::Between;
            Ok(Some(message))
        } else {
            self.0 = State::Within(message);
            Ok(None)
        }
    }

    /// What was told before no longer holds: a [`ViewStatus`] without a picture
    /// came, or the watch ended.
    pub fn no_picture(&mut self) {
        self.0 = State::Waiting;
    }
}

/// Whether `len` bytes of a message are between 1 and `max`.
fn bounded(len: usize, max: usize) -> Result<(), ConvertError> {
    const FIELD: &str = "ViewPart.data";
    match len {
        0 => Err(ConvertError::new(FIELD, Problem::Missing)),
        _ if len > max => Err(ConvertError::new(FIELD, Problem::TooLong { len, max })),
        _ => Ok(()),
    }
}

impl From<WatchView> for wire::WatchView {
    fn from(watch: WatchView) -> Self {
        Self {
            bot_id: id_to_wire(watch.bot_id),
            ask: watch.ask.map_or(0, |ask| ask.get().get()),
        }
    }
}

impl TryFrom<wire::WatchView> for WatchView {
    type Error = ConvertError;

    fn try_from(watch: wire::WatchView) -> Result<Self, ConvertError> {
        Ok(Self {
            bot_id: id_from_wire("WatchView.bot_id", &watch.bot_id)?,
            ask: NonZeroU64::new(watch.ask).map(ViewAsk::new),
        })
    }
}

impl From<ViewPart> for wire::ViewPart {
    fn from(part: ViewPart) -> Self {
        Self {
            bot_id: id_to_wire(part.bot_id),
            data: part.data,
            begins_picture: part.begins_picture,
            ends_message: part.ends_message,
        }
    }
}

impl TryFrom<wire::ViewPart> for ViewPart {
    type Error = ConvertError;

    fn try_from(part: wire::ViewPart) -> Result<Self, ConvertError> {
        bounded(part.data.len(), VIEW_PART_MAX_BYTES)?;
        Ok(Self {
            bot_id: id_from_wire("ViewPart.bot_id", &part.bot_id)?,
            data: part.data,
            begins_picture: part.begins_picture,
            ends_message: part.ends_message,
        })
    }
}

impl From<ViewStatus> for wire::ViewStatus {
    fn from(status: ViewStatus) -> Self {
        Self {
            bot_id: id_to_wire(status.bot_id),
            no_picture: status.no_picture,
            lacks: match status.lacks {
                ViewLacks::Nothing => wire::ViewLacks::Nothing,
                ViewLacks::Unreadable => wire::ViewLacks::Unreadable,
            }
            .into(),
        }
    }
}

impl TryFrom<wire::ViewStatus> for ViewStatus {
    type Error = ConvertError;

    fn try_from(status: wire::ViewStatus) -> Result<Self, ConvertError> {
        const LACKS: &str = "ViewStatus.lacks";
        Ok(Self {
            bot_id: id_from_wire("ViewStatus.bot_id", &status.bot_id)?,
            no_picture: status.no_picture,
            lacks: match enum_from_wire(LACKS, status.lacks)? {
                wire::ViewLacks::Nothing => ViewLacks::Nothing,
                wire::ViewLacks::Unreadable => ViewLacks::Unreadable,
                wire::ViewLacks::Unspecified => {
                    return Err(ConvertError::new(LACKS, Problem::Missing));
                }
            },
        })
    }
}

impl From<ViewTaken> for wire::ViewTaken {
    fn from(taken: ViewTaken) -> Self {
        Self { bytes: taken.bytes }
    }
}

impl From<wire::ViewTaken> for ViewTaken {
    fn from(taken: wire::ViewTaken) -> Self {
        Self { bytes: taken.bytes }
    }
}

#[cfg(test)]
mod tests {
    use proptest::collection::vec;
    use proptest::prelude::*;
    use rstest::rstest;
    use uuid::Uuid;

    use super::*;

    fn bot() -> BotId {
        BotId::try_from(Uuid::from_u128(0x0190_0000_0000_7000_8000_0000_0000_0001)).unwrap()
    }

    fn message(len: usize, begins_picture: bool) -> ViewMessage {
        let data = (0..len).map(|n| u8::try_from(n % 251).unwrap()).collect();
        ViewMessage::try_new(data, begins_picture).unwrap()
    }

    /// `message`'s parts through `parts`; the messages that came out.
    fn through(parts: &mut ViewParts, message: &ViewMessage) -> Vec<ViewMessage> {
        message
            .parts(bot())
            .filter_map(|part| parts.take(part).unwrap())
            .collect()
    }

    #[test]
    fn a_watch_comes_back_as_it_went() {
        for ask in [
            None,
            Some(ViewAsk::FIRST),
            Some(ViewAsk::new(NonZeroU64::MAX)),
        ] {
            let watch = WatchView { bot_id: bot(), ask };

            assert_eq!(WatchView::try_from(wire::WatchView::from(watch)), Ok(watch));
        }
    }

    #[test]
    fn each_ask_is_newer_than_the_one_before_and_the_last_stays_the_last() {
        let last = ViewAsk::new(NonZeroU64::MAX);

        assert_eq!(ViewAsk::FIRST.get().get(), 1);
        assert_eq!(ViewAsk::FIRST.next().get().get(), 2);
        assert!(ViewAsk::FIRST.next() > ViewAsk::FIRST);
        assert_eq!(last.next(), last);
    }

    #[rstest]
    #[case::one_byte(1, 1)]
    #[case::one_part(VIEW_PART_MAX_BYTES, 1)]
    #[case::one_byte_more(VIEW_PART_MAX_BYTES + 1, 2)]
    #[case::the_largest(VIEW_MESSAGE_MAX_BYTES, 16)]
    fn a_message_travels_in_parts_and_comes_back_whole(
        #[case] len: usize,
        #[case] expected: usize,
        #[values(true, false)] begins_picture: bool,
    ) {
        let sent = message(len, begins_picture);
        let parts: Vec<ViewPart> = sent.parts(bot()).collect();
        let mut came = ViewParts::default();
        // A picture runs, so that a message that begins none counts.
        through(&mut came, &message(1, true));

        assert_eq!(parts.len(), expected);
        for (n, part) in parts.iter().enumerate() {
            assert_eq!(part.begins_picture, begins_picture && n == 0);
            assert_eq!(part.ends_message, n + 1 == expected);
            let full = part.data.len() == VIEW_PART_MAX_BYTES;
            assert!(full || part.ends_message, "only the last is short");
            let read = ViewPart::try_from(wire::ViewPart::from(part.clone()));
            assert_eq!(read.as_ref(), Ok(part));
        }
        assert_eq!(through(&mut came, &sent), core::slice::from_ref(&sent));
        assert_eq!(sent.clone().into_data(), sent.data());
    }

    #[rstest]
    #[case::nothing(0, Problem::Missing)]
    #[case::one_byte_too_many(
        VIEW_MESSAGE_MAX_BYTES + 1,
        Problem::TooLong { len: VIEW_MESSAGE_MAX_BYTES + 1, max: VIEW_MESSAGE_MAX_BYTES }
    )]
    fn a_message_has_1_byte_at_least_and_a_bound(#[case] len: usize, #[case] problem: Problem) {
        assert_eq!(
            ViewMessage::try_new(vec![0; len], true),
            Err(ConvertError::new("ViewPart.data", problem))
        );
    }

    #[rstest]
    #[case::nothing(0, Some(Problem::Missing))]
    #[case::one_byte(1, None)]
    #[case::full(VIEW_PART_MAX_BYTES, None)]
    #[case::one_byte_too_many(
        VIEW_PART_MAX_BYTES + 1,
        Some(Problem::TooLong { len: VIEW_PART_MAX_BYTES + 1, max: VIEW_PART_MAX_BYTES })
    )]
    fn a_part_has_1_byte_at_least_and_a_bound(
        #[case] len: usize,
        #[case] problem: Option<Problem>,
    ) {
        let read = ViewPart::try_from(wire::ViewPart {
            bot_id: id_to_wire(bot()),
            data: vec![0; len],
            begins_picture: false,
            ends_message: false,
        });

        assert_eq!(
            read.err(),
            problem.map(|problem| ConvertError::new("ViewPart.data", problem))
        );
    }

    #[rstest]
    #[case::unset(0, Problem::Missing)]
    #[case::unknown(3, Problem::Unknown)]
    fn a_status_says_what_it_lacks(#[case] lacks: i32, #[case] problem: Problem) {
        let status = wire::ViewStatus {
            bot_id: id_to_wire(bot()),
            no_picture: true,
            lacks,
        };

        assert_eq!(
            ViewStatus::try_from(status),
            Err(ConvertError::new("ViewStatus.lacks", problem))
        );
    }

    #[test]
    fn every_message_names_its_bot() {
        let problem = Problem::WrongLength { len: 0 };
        let part = wire::ViewPart {
            data: vec![1],
            ..wire::ViewPart::default()
        };

        assert_eq!(
            WatchView::try_from(wire::WatchView::default()),
            Err(ConvertError::new("WatchView.bot_id", problem))
        );
        assert_eq!(
            ViewPart::try_from(part),
            Err(ConvertError::new("ViewPart.bot_id", problem))
        );
        assert_eq!(
            ViewStatus::try_from(wire::ViewStatus::default()),
            Err(ConvertError::new("ViewStatus.bot_id", problem))
        );
    }

    /// At a watch's start parts of an older one may still come, and behind a
    /// status without a picture what comes belongs to nothing.
    #[test]
    fn nothing_comes_out_until_a_picture_begins() {
        let mut parts = ViewParts::default();
        let picture = message(20, true);
        let more = message(VIEW_PART_MAX_BYTES + 5, false);

        assert_eq!(through(&mut parts, &more), [], "the watch's start");
        assert_eq!(
            through(&mut parts, &picture),
            core::slice::from_ref(&picture)
        );
        assert_eq!(through(&mut parts, &more), core::slice::from_ref(&more));
        parts.no_picture();
        assert_eq!(through(&mut parts, &more), [], "no picture");
        assert_eq!(through(&mut parts, &picture), [picture]);
    }

    #[test]
    fn a_picture_that_begins_ends_an_unfinished_message_before_it() {
        let mut parts = ViewParts::default();
        let unfinished = message(3 * VIEW_PART_MAX_BYTES, true);
        let picture = message(VIEW_PART_MAX_BYTES + 1, true);

        for part in unfinished.parts(bot()).take(2) {
            assert_eq!(parts.take(part), Ok(None));
        }

        assert_eq!(through(&mut parts, &picture), [picture]);
    }

    /// No correct agent sends one. The server holds no more of it than the
    /// bound, and reads on where the next picture begins.
    #[test]
    fn a_message_that_never_ends_is_refused_at_the_bound() {
        let mut parts = ViewParts::default();
        let endless = |begins_picture| ViewPart {
            bot_id: bot(),
            data: vec![1; VIEW_PART_MAX_BYTES],
            begins_picture,
            ends_message: false,
        };
        let picture = message(9, true);

        assert_eq!(parts.take(endless(true)), Ok(None));
        for _ in 1..16 {
            assert_eq!(parts.take(endless(false)), Ok(None));
        }
        let past = VIEW_MESSAGE_MAX_BYTES + VIEW_PART_MAX_BYTES;
        assert_eq!(
            parts.take(endless(false)),
            Err(ConvertError::new(
                "ViewPart.data",
                Problem::TooLong {
                    len: past,
                    max: VIEW_MESSAGE_MAX_BYTES
                }
            ))
        );
        assert_eq!(through(&mut parts, &message(9, false)), [], "its rest");
        assert_eq!(through(&mut parts, &picture), [picture]);
    }

    /// What a correct agent does about one bot.
    #[derive(Debug, Clone)]
    enum Step {
        /// Sends a whole message.
        Whole(ViewMessage),
        /// Stops behind so many parts of one; what comes next begins a picture.
        Cut(ViewMessage, usize),
        /// Says that there's no picture.
        NoPicture,
    }

    fn step() -> impl Strategy<Value = Step> {
        let message = || {
            (1..=3 * VIEW_PART_MAX_BYTES, any::<bool>())
                .prop_map(|(len, begins_picture)| message(len, begins_picture))
        };
        prop_oneof![
            4 => message().prop_map(Step::Whole),
            1 => (message(), 0..3_usize).prop_map(|(message, kept)| Step::Cut(message, kept)),
            1 => Just(Step::NoPicture),
        ]
    }

    proptest! {
        /// What comes out is every message that was sent whole and belongs to a
        /// picture, and nothing else.
        #[test]
        fn what_comes_out_are_the_messages_of_a_running_picture(steps in vec(step(), 0..12)) {
            let mut parts = ViewParts::default();
            let mut came = Vec::new();
            let mut expected = Vec::new();
            let mut runs = false;
            let mut cut = false;
            for step in steps {
                match step {
                    // A correct agent goes on behind a cut with a picture alone.
                    Step::Whole(message) if !cut || message.begins_picture() => {
                        came.extend(through(&mut parts, &message));
                        runs |= message.begins_picture();
                        cut = false;
                        if runs {
                            expected.push(message);
                        }
                    }
                    Step::Cut(message, kept) if !cut || message.begins_picture() => {
                        let all = message.parts(bot()).len();
                        for part in message.parts(bot()).take(kept.min(all - 1)) {
                            runs |= part.begins_picture;
                            cut = true;
                            prop_assert_eq!(parts.take(part), Ok(None));
                        }
                    }
                    Step::Whole(_) | Step::Cut(..) => {}
                    Step::NoPicture => {
                        parts.no_picture();
                        (runs, cut) = (false, false);
                    }
                }
            }
            prop_assert_eq!(came, expected);
        }
    }
}
