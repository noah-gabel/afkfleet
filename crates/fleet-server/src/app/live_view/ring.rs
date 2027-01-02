//! The newest messages of one bot's view ([`Ring`]), and a viewer's place
//! among them ([`Reader`]).
//!
//! Writing never waits for a reader: what has no room any more is forgotten,
//! oldest first, and whoever still needed it was overtaken. The server never
//! reads a message. All it knows is which one begins a picture, and that's the
//! only one a viewer can start at.

use core::fmt;
use std::collections::VecDeque;
use std::sync::Arc;

use fleet_proto::control::ViewMessage;

/// The most a ring weighs: four of the largest messages.
pub(super) const RING_MAX_BYTES: usize = 1024 * 1024;

/// What a message weighs beside its bytes: its place here and its allocation,
/// rounded up, so that tiny messages can't fill the memory.
pub(super) const MESSAGE_COST: usize = 128;

/// A message's bytes, as they go out. Clones share them. Its `Debug` shows how
/// many there are and never one: they say where a bot stands (ADR-0063).
#[derive(Clone, PartialEq, Eq)]
pub struct ViewBytes(Arc<[u8]>);

impl AsRef<[u8]> for ViewBytes {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

impl fmt::Debug for ViewBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ViewBytes").field(&self.0.len()).finish()
    }
}

/// One message.
struct Message {
    begins_picture: bool,
    bytes: ViewBytes,
}

impl Message {
    /// What it counts for against [`RING_MAX_BYTES`].
    fn weighs(&self) -> usize {
        self.bytes.0.len().saturating_add(MESSAGE_COST)
    }
}

/// A viewer's place: which message they get next. The messages are numbered
/// as they come, and no number is given twice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reader {
    /// The first picture that begins at this number or behind it.
    Waiting(u64),
    /// The message with this number.
    At(u64),
}

/// What there is for a viewer.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Found {
    /// Nothing yet.
    Nothing,
    /// This message, and their place behind it.
    Message(ViewBytes, Reader),
    /// What they'd get next is forgotten. They go on from here: the newest
    /// picture's beginning if it's still there, or else the next one's.
    Overtaken(Reader),
}

/// One bot's newest messages.
#[derive(Default)]
pub(super) struct Ring {
    messages: VecDeque<Message>,
    /// The first one's number.
    first: u64,
    /// What they weigh together.
    weighs: usize,
    /// The number of the newest one that began a picture, also once it's
    /// forgotten for want of room: whoever waited for it was overtaken.
    begins: Option<u64>,
}

impl Ring {
    /// The number of the next message to come.
    pub(super) fn end(&self) -> u64 {
        let held = u64::try_from(self.messages.len()).unwrap_or(u64::MAX);
        self.first.saturating_add(held)
    }

    /// Adds `message`, and forgets the oldest ones until all fit.
    pub(super) fn push(&mut self, message: ViewMessage) {
        let number = self.end();
        let message = Message {
            begins_picture: message.begins_picture(),
            bytes: ViewBytes(message.into_data().into()),
        };
        if message.begins_picture {
            self.begins = Some(number);
        }
        self.weighs = self.weighs.saturating_add(message.weighs());
        self.messages.push_back(message);
        while self.weighs > RING_MAX_BYTES {
            let Some(oldest) = self.messages.pop_front() else {
                break;
            };
            self.weighs = self.weighs.saturating_sub(oldest.weighs());
            self.first = self.first.saturating_add(1);
        }
    }

    /// Forgets every message. The numbers go on.
    pub(super) fn clear(&mut self) {
        self.first = self.end();
        self.messages.clear();
        self.weighs = 0;
        self.begins = None;
    }

    /// What there is for a viewer at `reader`.
    pub(super) fn find(&self, reader: Reader) -> Found {
        let at = match reader {
            Reader::Waiting(from) => match self.begins.filter(|begins| *begins >= from) {
                Some(begins) => begins,
                None => return Found::Nothing,
            },
            Reader::At(at) => at,
        };
        if at < self.first {
            let begins = self.begins.filter(|begins| *begins >= self.first);
            return Found::Overtaken(
                begins.map_or_else(|| Reader::Waiting(self.end()), Reader::At),
            );
        }
        at.checked_sub(self.first)
            .and_then(|behind| usize::try_from(behind).ok())
            .and_then(|behind| self.messages.get(behind))
            .map_or(Found::Nothing, |message| {
                Found::Message(message.bytes.clone(), Reader::At(at.saturating_add(1)))
            })
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    fn message(len: usize, begins_picture: bool) -> ViewMessage {
        ViewMessage::try_new(vec![7; len], begins_picture).unwrap()
    }

    /// A message that says which one it is.
    fn says(text: &str, begins_picture: bool) -> ViewMessage {
        ViewMessage::try_new(text.as_bytes().to_vec(), begins_picture).unwrap()
    }

    /// Everything there is for a viewer at `reader`, and where that leaves
    /// them.
    fn read(ring: &Ring, mut reader: Reader) -> (Vec<String>, Reader) {
        let mut texts = Vec::new();
        while let Found::Message(bytes, next) = ring.find(reader) {
            texts.push(String::from_utf8(bytes.as_ref().to_vec()).unwrap());
            reader = next;
        }
        (texts, reader)
    }

    #[test]
    fn a_viewer_starts_at_the_first_picture_that_begins_behind_them() {
        let mut ring = Ring::default();
        ring.push(says("old", true));
        ring.push(says("goes on", false));
        let joined = Reader::Waiting(ring.end());

        ring.push(says("still goes on", false));
        assert_eq!(ring.find(joined), Found::Nothing);

        ring.push(says("new", true));
        ring.push(says("and on", false));
        let (texts, reader) = read(&ring, joined);
        assert_eq!(texts, ["new", "and on"]);
        assert_eq!(ring.find(reader), Found::Nothing);

        ring.push(says("more", false));
        assert_eq!(read(&ring, reader).0, ["more"]);
    }

    /// As many messages of `len` bytes as fit, and then `more`.
    fn filled(len: usize, more: usize) -> (Ring, usize) {
        let mut ring = Ring::default();
        let fit = RING_MAX_BYTES / (len + MESSAGE_COST);
        for _ in 0..fit + more {
            ring.push(message(len, false));
        }
        (ring, fit)
    }

    #[rstest]
    #[case::one_byte(1)]
    #[case::a_part(16 * 1024)]
    #[case::exactly_a_quarter(256 * 1024 - MESSAGE_COST)]
    fn it_holds_its_bound_and_forgets_the_oldest_for_one_more(#[case] len: usize) {
        let (full, fit) = filled(len, 0);
        let (over, _) = filled(len, 1);

        assert_eq!(full.messages.len(), fit);
        assert!(full.weighs <= RING_MAX_BYTES);
        assert!(matches!(full.find(Reader::At(0)), Found::Message(..)));
        assert_eq!(over.messages.len(), fit);
        assert!(over.weighs <= RING_MAX_BYTES);
        assert!(matches!(over.find(Reader::At(0)), Found::Overtaken(_)));
        assert!(matches!(over.find(Reader::At(1)), Found::Message(..)));
    }

    #[test]
    fn an_overtaken_viewer_goes_on_at_the_newest_picture_still_there() {
        let (mut ring, _) = filled(16 * 1024, 1);
        ring.push(says("begins", true));
        ring.push(says("goes on", false));

        assert_eq!(
            ring.find(Reader::At(0)),
            Found::Overtaken(Reader::At(ring.end() - 2))
        );
        assert_eq!(
            read(&ring, Reader::At(ring.end() - 2)).0,
            ["begins", "goes on"]
        );
    }

    #[test]
    fn an_overtaken_viewer_without_a_beginning_waits_for_the_next_one() {
        let mut ring = Ring::default();
        ring.push(says("begins", true));
        while ring.first == 0 {
            ring.push(message(16 * 1024, false));
        }

        let Found::Overtaken(reader) = ring.find(Reader::At(0)) else {
            panic!("not overtaken");
        };
        assert_eq!(reader, Reader::Waiting(ring.end()));
        assert_eq!(ring.find(reader), Found::Nothing);

        ring.push(says("the next", true));
        assert_eq!(read(&ring, reader).0, ["the next"]);
    }

    /// A viewer who never read a thing must not get what was cleared, nor
    /// count as overtaken by it.
    #[test]
    fn cleared_messages_are_gone_and_no_number_comes_again() {
        let mut ring = Ring::default();
        ring.push(says("begins", true));
        ring.push(says("goes on", false));
        let end = ring.end();

        ring.clear();

        assert_eq!(ring.end(), end);
        assert_eq!(ring.find(Reader::Waiting(0)), Found::Nothing);
        assert_eq!(ring.find(Reader::At(end)), Found::Nothing);
        ring.push(says("new", true));
        assert_eq!(read(&ring, Reader::Waiting(end)).0, ["new"]);
        assert_eq!(ring.weighs, "new".len() + MESSAGE_COST);
    }

    #[test]
    fn a_message_shows_how_long_it_is_and_nothing_else() {
        let mut ring = Ring::default();
        ring.push(says("secret place", true));

        let found = format!("{:?}", ring.find(Reader::Waiting(0)));

        assert!(found.contains("ViewBytes(12)"), "{found}");
        assert!(
            !found.contains("secret") && !found.contains("115"),
            "{found}"
        );
    }
}
