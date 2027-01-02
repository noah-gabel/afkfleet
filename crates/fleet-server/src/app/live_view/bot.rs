//! One bot's view while somebody watches ([`Watched`]): its messages, its
//! viewers and what each was told, and whether its agent owes a new picture.
//!
//! Nothing here asks an agent or sends a frame: [`super`] does.
//!
//! - **What a viewer is sent next** ([`Watched::make`]) is worked out when
//!   they can take it, never before: a status when what they were told of the
//!   view isn't so any more, or else the message at their place. So statuses
//!   can't pile up for a slow viewer, and the newest one counts.
//! - **Without a picture every viewer waits** for the next beginning, and was
//!   told so: when they join, when they were overtaken with no beginning left
//!   to go on at, and all of them once what was told no longer holds.

use core::time::Duration;
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use fleet_api_types::live_view::{LIVE_VIEW_ASKS_A_MINUTE, LiveViewClose};
use fleet_proto::control::{ViewLacks, ViewPart, ViewParts, ViewStatus};
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

use super::pace::{Bytes, Moment, Window};
use super::places::Holder;
use super::ring::{Found, MESSAGE_COST, Reader, Ring, ViewBytes};
use crate::ports::live_view::ViewSource;

/// How often a viewer may be overtaken within [`OVERTAKEN_WITHIN`]. The next
/// time ends their view: each time may cost everybody else a new picture.
pub(super) const OVERTAKEN_MOST: usize = 2;

/// See [`OVERTAKEN_MOST`].
pub(super) const OVERTAKEN_WITHIN: Duration = Duration::from_mins(5);

/// How a view stands, as a status frame tells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Standing {
    /// What was shown before no longer holds, and nothing takes its place yet.
    pub no_picture: bool,
    /// What the view can't show.
    pub lacks: ViewLacks,
}

/// What a viewer is sent next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Frame {
    /// How the view stands.
    Stands(Standing),
    /// A message, as its agent sent it.
    Message(ViewBytes),
}

/// What a viewer's socket and the service tell each other beside the lock.
#[derive(Debug, Default)]
pub(super) struct Signal {
    /// There may be a frame.
    pub(super) woken: Notify,
    /// Cancelled once the service ended the view.
    pub(super) over: CancellationToken,
    /// Why, set before.
    pub(super) why: OnceLock<LiveViewClose>,
}

impl Signal {
    /// The service ends the view for `why`; only the first reason counts.
    fn end(&self, why: LiveViewClose) {
        self.why.get_or_init(|| why);
        self.over.cancel();
    }
}

/// One open view.
pub(super) struct Viewer {
    pub(super) holder: Holder,
    pub(super) signal: Arc<Signal>,
    reader: Reader,
    /// What the frames sent so far tell of the view; nothing yet before the
    /// first.
    told: Option<Standing>,
    overtaken: Window,
    asks: Window,
}

/// Whether a new picture is needed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Picture {
    /// No: whoever watches has one.
    #[default]
    Enough,
    /// Somebody needs one, and its agent hasn't been asked.
    Needed,
    /// Its agent was asked, and the next beginning is for whoever waits by
    /// then.
    Asked,
}

/// The watch a bot's stream was sent.
struct Watch {
    source: ViewSource,
    /// Whether its first status came. Whatever comes before belongs to an
    /// older watch (ADR-0081).
    greeted: bool,
}

/// One watched bot.
pub(super) struct Watched {
    viewers: BTreeMap<u64, Viewer>,
    watch: Option<Watch>,
    /// The stream last asked for a picture, and when.
    asked: Option<(ViewSource, Moment)>,
    picture: Picture,
    parts: ViewParts,
    ring: Ring,
    lacks: ViewLacks,
    pace: Bytes,
    /// Whether messages are missing behind the last one, so that only a
    /// beginning can follow.
    torn: bool,
}

/// What came of a part or a status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Taken {
    /// It was used, or dropped as one may be.
    Fine,
    /// It came too fast, or can't be a part of any message: what it belongs to
    /// is lost, and everybody waits for a new picture.
    Torn,
}

impl Watched {
    /// Nobody watches yet.
    pub(super) fn new() -> Self {
        Self {
            viewers: BTreeMap::new(),
            watch: None,
            asked: None,
            picture: Picture::Enough,
            parts: ViewParts::default(),
            ring: Ring::default(),
            lacks: ViewLacks::Nothing,
            pace: Bytes::default(),
            torn: false,
        }
    }

    /// Whether anybody watches.
    pub(super) fn is_watched(&self) -> bool {
        !self.viewers.is_empty()
    }

    /// The stream that has a watch, if one has.
    pub(super) fn source(&self) -> Option<ViewSource> {
        self.watch.as_ref().map(|watch| watch.source)
    }

    /// When `source` was last asked for a picture, if it was the last one
    /// asked.
    pub(super) fn asked(&self, source: ViewSource) -> Option<Moment> {
        self.asked
            .filter(|(asked, _)| *asked == source)
            .map(|(_, at)| at)
    }

    /// When any stream was last asked.
    pub(super) fn last_asked(&self) -> Option<Moment> {
        self.asked.map(|(_, at)| at)
    }

    /// Whether its agent is to be asked for a picture.
    pub(super) fn needs_picture(&self) -> bool {
        self.picture == Picture::Needed
    }

    /// Somebody can't go on without a new picture.
    fn need_picture(&mut self) {
        if self.picture == Picture::Enough {
            self.picture = Picture::Needed;
        }
    }

    /// `holder` watches as viewer `number`, from the next picture on.
    pub(super) fn join(&mut self, number: u64, holder: Holder) -> Arc<Signal> {
        let signal = Arc::new(Signal::default());
        self.viewers.insert(
            number,
            Viewer {
                holder,
                signal: Arc::clone(&signal),
                reader: Reader::Waiting(self.ring.end()),
                told: None,
                overtaken: Window::new(OVERTAKEN_MOST, OVERTAKEN_WITHIN),
                asks: Window::new(
                    usize::try_from(LIVE_VIEW_ASKS_A_MINUTE).unwrap_or(0),
                    Duration::from_mins(1),
                ),
            },
        );
        self.need_picture();
        signal
    }

    /// Viewer `number`, if their view isn't over.
    pub(super) fn viewer(&self, number: u64) -> Option<&Viewer> {
        self.viewers.get(&number)
    }

    /// Takes viewer `number` off, without a word to their socket.
    pub(super) fn leave(&mut self, number: u64) -> Option<Viewer> {
        self.viewers.remove(&number)
    }

    /// Ends viewer `number`'s view for `why`, and returns whose it was.
    pub(super) fn end(&mut self, number: u64, why: LiveViewClose) -> Option<Holder> {
        let viewer = self.viewers.remove(&number)?;
        viewer.signal.end(why);
        Some(viewer.holder)
    }

    /// Every viewer's number.
    pub(super) fn numbers(&self) -> Vec<u64> {
        self.viewers.keys().copied().collect()
    }

    /// Viewer `number` asks for a new picture, which counts a few times a
    /// minute: whether it did.
    pub(super) fn ask(&mut self, number: u64, now: Moment) -> bool {
        let heard = self
            .viewers
            .get_mut(&number)
            .is_some_and(|viewer| viewer.asks.admit(now));
        if heard {
            self.need_picture();
        }
        heard
    }

    /// `source` has a watch now, and was asked for a picture at `now`.
    pub(super) fn sent(&mut self, source: ViewSource, now: Moment) {
        self.picture = Picture::Asked;
        self.asked = Some((source, now));
        if self.source() != Some(source) {
            self.watch = Some(Watch {
                source,
                greeted: false,
            });
        }
    }

    /// Nothing watches any more where it did: the stream ended, the bot went
    /// elsewhere, or its agent heard that nobody does. What was told no longer
    /// holds.
    pub(super) fn unwatched(&mut self) {
        if self.watch.take().is_none() {
            return;
        }
        self.lacks = ViewLacks::Nothing;
        self.torn = false;
        if self.is_watched() {
            self.picture = Picture::Needed;
        } else {
            self.picture = Picture::Enough;
        }
        self.no_picture();
    }

    /// Forgets every message, and everybody waits for the next beginning.
    fn no_picture(&mut self) {
        self.parts.no_picture();
        self.ring.clear();
        let from = self.ring.end();
        for viewer in self.viewers.values_mut() {
            viewer.reader = Reader::Waiting(from);
        }
        self.wake();
    }

    /// Everybody may have a frame.
    fn wake(&self) {
        for viewer in self.viewers.values() {
            viewer.signal.woken.notify_one();
        }
    }

    /// Something is missing behind the last message: nobody can go on with
    /// what follows. While that's so already it costs next to nothing, however
    /// often a flood comes here.
    fn tear(&mut self) -> Taken {
        // The beginning that was asked for may be what was lost, and a message
        // that lacks a part is none, each time.
        self.picture = Picture::Needed;
        self.parts.no_picture();
        if self.torn {
            return Taken::Fine;
        }
        self.torn = true;
        self.no_picture();
        Taken::Torn
    }

    /// Takes `part`, which `source` sent at `now`.
    pub(super) fn part(&mut self, source: ViewSource, part: ViewPart, now: Moment) -> Taken {
        // One can be on its way when a watch ends or begins.
        if !self
            .watch
            .as_ref()
            .is_some_and(|watch| watch.source == source && watch.greeted)
        {
            return Taken::Fine;
        }
        let weighs = part.data.len().saturating_add(MESSAGE_COST);
        if !self.pace.admit(weighs, now) {
            return self.tear();
        }
        match self.parts.take(part) {
            Ok(None) => {}
            Ok(Some(message)) => {
                if message.begins_picture() {
                    self.torn = false;
                    self.picture = Picture::Enough;
                }
                self.ring.push(message);
                self.wake();
            }
            Err(_) => return self.tear(),
        }
        Taken::Fine
    }

    /// Takes `status`, which `source` sent at `now`.
    pub(super) fn status(&mut self, source: ViewSource, status: ViewStatus, now: Moment) -> Taken {
        let Some(watch) = self.watch.as_mut().filter(|watch| watch.source == source) else {
            return Taken::Fine;
        };
        watch.greeted = true;
        if !self.pace.admit(MESSAGE_COST, now) {
            return self.tear();
        }
        let lacked = core::mem::replace(&mut self.lacks, status.lacks);
        if status.no_picture {
            self.no_picture();
        } else if lacked != status.lacks {
            self.wake();
        }
        Taken::Fine
    }

    /// What viewer `number` is sent next, if there's anything: taken off their
    /// place, as if it had been sent.
    ///
    /// # Errors
    /// Why their view ends: it did already, or they were overtaken once too
    /// often. That doesn't take them off.
    pub(super) fn make(
        &mut self,
        number: u64,
        now: Moment,
    ) -> Result<Option<Frame>, LiveViewClose> {
        let Some(viewer) = self.viewers.get_mut(&number) else {
            return Ok(None);
        };
        let mut found = self.ring.find(viewer.reader);
        if let Found::Overtaken(from) = found {
            if !viewer.overtaken.admit(now) {
                return Err(LiveViewClose::TooSlow);
            }
            viewer.reader = from;
            found = self.ring.find(from);
            if matches!(from, Reader::Waiting(_)) && self.picture == Picture::Enough {
                self.picture = Picture::Needed;
            }
        }
        let stands = Standing {
            no_picture: matches!(viewer.reader, Reader::Waiting(_)),
            lacks: self.lacks,
        };
        // Whoever was told that there's no picture is shown one without
        // another word: its beginning ends that.
        if viewer.told != Some(stands) {
            viewer.told = Some(stands);
            return Ok(Some(Frame::Stands(stands)));
        }
        let Found::Message(bytes, next) = found else {
            return Ok(None);
        };
        viewer.reader = next;
        viewer.told = Some(Standing {
            no_picture: false,
            ..stands
        });
        Ok(Some(Frame::Message(bytes)))
    }
}

#[cfg(test)]
mod tests {
    use core::num::NonZeroU64;

    use fleet_core::id::{AgentId, BotId, SessionId, UserId};
    use fleet_proto::control::{VIEW_MESSAGE_MAX_BYTES, VIEW_PART_MAX_BYTES, ViewSupport};
    use rstest::rstest;

    use super::*;

    const WAITS: Standing = Standing {
        no_picture: true,
        lacks: ViewLacks::Nothing,
    };

    fn bot() -> BotId {
        BotId::new_v7(chrono::DateTime::UNIX_EPOCH, [1; 10]).unwrap()
    }

    fn holder(n: u8) -> Holder {
        Holder {
            user: UserId::new_v7(chrono::DateTime::UNIX_EPOCH, [n; 10]).unwrap(),
            session: SessionId::new_v7(chrono::DateTime::UNIX_EPOCH, [n; 10]).unwrap(),
            bot: bot(),
        }
    }

    fn source(placement: u64) -> ViewSource {
        ViewSource {
            agent: AgentId::new_v7(chrono::DateTime::UNIX_EPOCH, [1; 10]).unwrap(),
            generation: NonZeroU64::MIN.get(),
            placement,
            support: ViewSupport {
                level: 1,
                at_once: 4,
            },
        }
    }

    fn at(secs: u64) -> Moment {
        Moment::default().after(Duration::from_secs(secs))
    }

    fn status(no_picture: bool, lacks: ViewLacks) -> ViewStatus {
        ViewStatus {
            bot_id: bot(),
            no_picture,
            lacks,
        }
    }

    /// A whole message that says `text`.
    fn says(text: &str, begins_picture: bool) -> ViewPart {
        ViewPart {
            bot_id: bot(),
            data: text.as_bytes().to_vec(),
            begins_picture,
            ends_message: true,
        }
    }

    /// A bot with `viewers` viewers, whose stream has a watch and said its
    /// first status.
    fn watched(viewers: u8) -> Watched {
        let mut watched = Watched::new();
        for number in 1..=viewers {
            watched.join(number.into(), holder(number));
        }
        assert!(watched.needs_picture());
        watched.sent(source(1), at(0));
        assert_eq!(
            watched.status(source(1), status(true, ViewLacks::Nothing), at(0)),
            Taken::Fine
        );
        watched
    }

    /// Everything there is for viewer `number`, as text.
    fn frames(watched: &mut Watched, number: u64, now: Moment) -> Vec<String> {
        let mut frames = Vec::new();
        while let Some(frame) = watched.make(number, now).unwrap() {
            frames.push(match frame {
                Frame::Stands(stands) => format!("{stands:?}"),
                Frame::Message(bytes) => String::from_utf8(bytes.as_ref().to_vec()).unwrap(),
            });
        }
        frames
    }

    fn stands(no_picture: bool, lacks: ViewLacks) -> String {
        format!("{:?}", Standing { no_picture, lacks })
    }

    #[test]
    fn the_first_frame_is_a_status_and_then_the_picture_runs() {
        let mut watched = watched(1);
        for part in [says("one", true), says("two", false)] {
            watched.part(source(1), part, at(0));
        }

        let all = frames(&mut watched, 1, at(0));

        assert_eq!(
            all,
            [stands(true, ViewLacks::Nothing).as_str(), "one", "two"]
        );
        assert!(!watched.needs_picture());
        watched.part(source(1), says("three", false), at(0));
        assert_eq!(frames(&mut watched, 1, at(0)), ["three"]);
    }

    /// A joiner gets nothing of the picture that runs, and everybody goes on
    /// with the one that begins for them.
    #[test]
    fn whoever_joins_waits_for_a_picture_of_their_own() {
        let mut watched = watched(1);
        watched.part(source(1), says("old", true), at(0));
        frames(&mut watched, 1, at(0));

        watched.join(2, holder(2));
        watched.part(source(1), says("goes on", false), at(1));
        assert!(watched.needs_picture());
        assert_eq!(frames(&mut watched, 1, at(1)), ["goes on"]);
        assert_eq!(
            frames(&mut watched, 2, at(1)),
            [stands(true, ViewLacks::Nothing)]
        );

        watched.sent(source(1), at(1));
        watched.part(source(1), says("new", true), at(2));
        assert_eq!(frames(&mut watched, 1, at(2)), ["new"]);
        assert_eq!(frames(&mut watched, 2, at(2)), ["new"]);
        assert!(!watched.needs_picture());
    }

    #[test]
    fn a_status_is_told_when_it_changes_and_the_newest_counts() {
        use ViewLacks::{Nothing, Unreadable};
        let mut watched = watched(1);
        watched.part(source(1), says("one", true), at(0));
        frames(&mut watched, 1, at(0));

        watched.status(source(1), status(false, Nothing), at(0));
        assert_eq!(frames(&mut watched, 1, at(0)), [""; 0], "as it was told");
        watched.status(source(1), status(false, Unreadable), at(0));
        watched.part(source(1), says("two", false), at(0));
        assert_eq!(
            frames(&mut watched, 1, at(0)),
            [stands(false, Unreadable).as_str(), "two"]
        );

        // Nothing told before holds any more: "three" is never sent.
        watched.part(source(1), says("three", false), at(0));
        watched.status(source(1), status(true, Unreadable), at(0));
        watched.status(source(1), status(true, Nothing), at(0));
        watched.part(source(1), says("lost", false), at(0));
        assert_eq!(frames(&mut watched, 1, at(0)), [stands(true, Nothing)]);
        watched.part(source(1), says("four", true), at(0));
        assert_eq!(frames(&mut watched, 1, at(0)), ["four"]);
    }

    /// What was on its way when an older watch ended isn't the new one's.
    #[test]
    fn nothing_counts_before_a_watchs_first_status_or_from_another_stream() {
        let mut watched = Watched::new();
        watched.join(1, holder(1));
        watched.sent(source(2), at(0));
        watched.part(source(2), says("early", true), at(0));
        watched.status(source(1), status(false, ViewLacks::Unreadable), at(0));
        watched.part(source(1), says("elsewhere", true), at(0));

        assert_eq!(frames(&mut watched, 1, at(0)), [format!("{WAITS:?}")]);

        watched.status(source(2), status(true, ViewLacks::Nothing), at(0));
        watched.part(source(2), says("its own", true), at(0));
        assert_eq!(frames(&mut watched, 1, at(0)), ["its own"]);
    }

    /// The watch's parts of `len` bytes that come until one is too fast.
    fn flood(watched: &mut Watched, len: usize, now: Moment) -> usize {
        let part = || ViewPart {
            data: vec![7; len],
            ..says("", false)
        };
        (0..100_000)
            .take_while(|_| watched.part(source(1), part(), now) == Taken::Fine)
            .count()
    }

    #[rstest]
    #[case::whole_parts(VIEW_PART_MAX_BYTES, 63)]
    #[case::single_bytes(1, 8_127)]
    fn a_stream_that_tells_too_much_loses_its_picture_and_is_asked_for_a_new_one(
        #[case] len: usize,
        #[case] fit: usize,
    ) {
        let mut watched = watched(1);
        watched.part(source(1), says("one", true), at(0));
        frames(&mut watched, 1, at(0));

        // The bound is of bytes, each part's cost among them.
        let taken = flood(&mut watched, len, at(0));
        assert!(taken.abs_diff(fit) <= 2, "{taken}");

        assert!(watched.needs_picture());
        assert_eq!(frames(&mut watched, 1, at(0)), [format!("{WAITS:?}")]);
        // The rest of the flood does nothing, however long it lasts.
        assert_eq!(flood(&mut watched, len, at(0)), 100_000);
        assert_eq!(frames(&mut watched, 1, at(0)), [""; 0]);

        // And nothing follows but a beginning.
        watched.sent(source(1), at(1));
        watched.part(source(1), says("goes on", false), at(10));
        assert_eq!(frames(&mut watched, 1, at(10)), [""; 0]);
        watched.part(source(1), says("new", true), at(10));
        assert_eq!(frames(&mut watched, 1, at(10)), ["new"]);
    }

    /// The beginning that was asked for can be what was lost: then it's asked
    /// for again, or nobody would ever get one.
    #[test]
    fn a_lost_beginning_is_asked_for_again() {
        let mut watched = watched(1);
        assert!(!watched.needs_picture(), "asked for already");

        flood(&mut watched, VIEW_PART_MAX_BYTES, at(0));

        assert!(watched.needs_picture());
    }

    /// The same where the view was torn before: nothing else would ever ask.
    #[test]
    fn a_beginning_lost_in_a_torn_view_is_asked_for_again() {
        let mut watched = watched(1);
        flood(&mut watched, 1, at(0));
        watched.sent(source(1), at(0));
        assert!(!watched.needs_picture());

        let begins = ViewPart {
            data: vec![7; VIEW_PART_MAX_BYTES],
            ..says("", true)
        };
        watched.part(source(1), begins, at(0));

        assert!(watched.needs_picture());
    }

    /// A message whose middle came too fast would be no whole zlib stream.
    #[test]
    fn a_message_that_lacks_a_part_goes_nowhere_in_a_torn_view_either() {
        let mut watched = watched(1);
        flood(&mut watched, 1, at(0));
        frames(&mut watched, 1, at(0));
        watched.sent(source(1), at(0));
        let part = |len, begins_picture, ends_message| ViewPart {
            data: vec![b'x'; len],
            ends_message,
            ..says("", begins_picture)
        };
        // Room for one whole part and a small one.
        let soon = at(0).after(Duration::from_millis(130));

        watched.part(source(1), part(VIEW_PART_MAX_BYTES, true, false), soon);
        watched.part(source(1), part(VIEW_PART_MAX_BYTES, false, false), soon);
        watched.part(source(1), part(1, false, true), soon);

        assert_eq!(frames(&mut watched, 1, soon), [""; 0]);
        assert!(watched.needs_picture());
        watched.part(source(1), says("whole", true), at(10));
        assert_eq!(frames(&mut watched, 1, at(10)), ["whole"]);
    }

    #[test]
    fn a_message_over_the_bound_is_lost_whole() {
        let mut watched = watched(1);
        let mut part = says("", true);
        part.data = vec![7; VIEW_PART_MAX_BYTES];
        part.ends_message = false;
        let fit = VIEW_MESSAGE_MAX_BYTES / VIEW_PART_MAX_BYTES;
        for _ in 0..fit {
            assert_eq!(watched.part(source(1), part.clone(), at(0)), Taken::Fine);
            part.begins_picture = false;
        }

        assert_eq!(watched.part(source(1), part, at(0)), Taken::Torn);
        assert!(watched.needs_picture());
    }

    /// Fills the ring behind a viewer who reads nothing.
    fn overtake(watched: &mut Watched, begins: bool, now: &mut Moment) {
        for n in 0..70 {
            let mut part = says("", begins && n == 69);
            part.data = vec![b'x'; VIEW_PART_MAX_BYTES];
            // Slowly enough for the agent's own bound.
            *now = now.after(Duration::from_millis(200));
            assert_eq!(watched.part(source(1), part, *now), Taken::Fine);
        }
    }

    #[test]
    fn the_third_time_within_five_minutes_ends_a_slow_viewers_view() {
        let mut watched = watched(2);
        let mut now = at(0);
        watched.part(source(1), says("one", true), now);
        frames(&mut watched, 1, now);

        for _ in 0..OVERTAKEN_MOST {
            overtake(&mut watched, true, &mut now);
            let all = frames(&mut watched, 1, now);
            assert_eq!(all.len(), 1, "the newest beginning, and no status");
            assert!(!watched.needs_picture(), "it was there already");
        }
        overtake(&mut watched, true, &mut now);

        assert_eq!(watched.make(1, now), Err(LiveViewClose::TooSlow));
    }

    #[test]
    fn overtakings_five_minutes_apart_end_nothing() {
        let mut watched = watched(1);
        let mut now = at(0);
        watched.part(source(1), says("one", true), now);
        frames(&mut watched, 1, now);

        for _ in 0..6 {
            overtake(&mut watched, true, &mut now);
            assert_eq!(frames(&mut watched, 1, now).len(), 1, "it goes on");
            now = now.after(OVERTAKEN_WITHIN / 2);
        }
    }

    #[test]
    fn an_overtaken_viewer_without_a_beginning_is_told_and_gets_a_new_one() {
        let mut watched = watched(1);
        let mut now = at(0);
        watched.part(source(1), says("one", true), now);
        frames(&mut watched, 1, now);

        overtake(&mut watched, false, &mut now);

        assert!(!watched.needs_picture(), "nobody looked yet");
        assert_eq!(frames(&mut watched, 1, now), [format!("{WAITS:?}")]);
        assert!(watched.needs_picture());
    }

    /// A viewer who was so slow that the picture they waited for came and went.
    #[test]
    fn a_viewer_whose_beginning_was_overtaken_gets_a_new_one() {
        let mut watched = watched(1);
        let mut now = at(0);
        watched.part(source(1), says("one", true), now);

        overtake(&mut watched, false, &mut now);

        assert_eq!(frames(&mut watched, 1, now), [format!("{WAITS:?}")]);
        assert!(watched.needs_picture());
        watched.sent(source(1), now);
        watched.part(source(1), says("two", true), now);
        assert_eq!(frames(&mut watched, 1, now), ["two"]);
    }

    #[test]
    fn six_asks_a_minute_are_heard_and_one_more_does_nothing() {
        let mut watched = watched(1);
        watched.part(source(1), says("one", true), at(0));

        for n in 0..u64::from(LIVE_VIEW_ASKS_A_MINUTE) {
            assert!(!watched.needs_picture());
            watched.ask(1, at(n));
            assert!(watched.needs_picture(), "ask {n}");
            watched.part(source(1), says("new", true), at(n));
        }

        watched.ask(1, at(59));
        assert!(!watched.needs_picture(), "one too many");
        watched.ask(1, at(60));
        assert!(watched.needs_picture(), "the first one is a minute ago");
    }

    /// A bot that comes to another stream tells nothing of the last one's.
    #[test]
    fn a_stream_that_ends_takes_its_picture_along() {
        let mut watched = watched(1);
        watched.status(source(1), status(true, ViewLacks::Unreadable), at(0));
        watched.part(source(1), says("one", true), at(0));
        watched.part(source(1), says("two", false), at(0));
        let _ = watched.make(1, at(0));
        let _ = watched.make(1, at(0));

        watched.unwatched();

        assert_eq!(watched.source(), None);
        assert!(watched.needs_picture());
        assert_eq!(frames(&mut watched, 1, at(0)), [format!("{WAITS:?}")]);
        assert_eq!(watched.asked(source(1)), Some(at(0)));
        assert_eq!(watched.asked(source(2)), None);
    }

    #[test]
    fn an_ended_view_says_why_once() {
        let mut watched = Watched::new();
        let signal = watched.join(1, holder(1));

        assert_eq!(watched.end(1, LiveViewClose::TakenOver), Some(holder(1)));
        assert_eq!(watched.end(1, LiveViewClose::TooSlow), None);

        assert!(signal.over.is_cancelled());
        assert_eq!(signal.why.get(), Some(&LiveViewClose::TakenOver));
        assert!(!watched.is_watched());
    }
}
