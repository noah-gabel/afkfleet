//! [`ClickGate`]: one click at a time, and each click's fate from what the
//! server sent before the barrier's reply (ADR-0036, M4, R1; P16.6).

use core::fmt;
use core::time::Duration;

use chrono::{DateTime, Utc};

use super::action::{MenuAction, MenuRefusal};
use super::screen::{Screen, ScreenId, WindowId};
use crate::time;

/// What became of a click, decided at the barrier's reply (ADR-0036, R1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClickFate {
    /// Nothing came for its window before the reply: the server did what
    /// was predicted.
    Ok,
    /// A correction came: the window's whole content, a slot it predicted
    /// or the cursor. The server put things back or did otherwise; a
    /// plugin's button whose click it cancels always ends here.
    Rejected,
    /// Its screen closed, or another opened, before the reply.
    Replaced,
    /// No reply came within [`ClickGate::UNANSWERED_AFTER`]. Its screen
    /// takes no further click until it's opened again.
    Unanswered,
    /// A correction came for a click on the screen's result slot
    /// ([`ScreenKind::result_slot`](super::ScreenKind::result_slot)): a
    /// trade, an anvil's result, a craft; for a button, a trade or a
    /// name, which predict no slot, so what the server sends after one is
    /// its own picture; or for a shift-click fleet-mc can't follow exactly
    /// ([`ClickGate::send_unsure`]), which may have moved its items
    /// elsewhere than predicted. Or, whatever the action was, something came
    /// that couldn't be read ([`ClickGate::unreadable`]).
    /// Taking a result is a transaction the server decides itself (it
    /// repeats a trade while the payment lasts, an anvil asks levels), so
    /// what it did may still be what was asked, once or more. Never read
    /// as [`Rejected`](Self::Rejected) (ADR-0052).
    Unclear,
}

impl ClickFate {
    /// Every fate, in a fixed order.
    pub const ALL: [Self; 5] = [
        Self::Ok,
        Self::Rejected,
        Self::Replaced,
        Self::Unanswered,
        Self::Unclear,
    ];

    /// The fate as a script reads it: `ok`, or `result.reason`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Rejected => "rejected",
            Self::Replaced => "replaced",
            Self::Unanswered => "unanswered",
            Self::Unclear => "unclear",
        }
    }
}

impl fmt::Display for ClickFate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A click's fate, with what it was: `on_click(result)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClickResult {
    /// The screen it went out onto.
    pub screen: ScreenId,
    /// The slot it clicked; `None` for a button, a trade or a name.
    pub slot: Option<u16>,
    /// What became of it.
    pub fate: ClickFate,
}

/// What the gate makes of a screen the server opened
/// ([`ClickGate::server_opened`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Opening {
    /// It's open: the screen the hooks see.
    Open(ScreenId),
    /// It came before the reply to a close the bot sent, so that close may
    /// have closed it on the server, or may not: it isn't open. fleet-mc
    /// closes it too, with a close for `window` and a barrier behind it,
    /// which the gate has counted.
    CloseToo(WindowId),
}

/// What a packet the bot couldn't read may have changed of its screens
/// ([`ClickGate::unreadable`]; ADR-0062), the lesser first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Lost {
    /// What the open screen shows, the cursor or the bot's inventory.
    Content,
    /// Which screen is open: an opening, an end of a screen, or a packet
    /// the bot can't even name.
    Opening,
}

/// What the bot says outside its screens and wants the server to have read
/// before it says the next thing ([`ClickGate::said`]; Plan.md P18.36).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Word {
    /// The hotbar slot it has selected: a chat line behind it is run with the
    /// item in the hand.
    Slot,
    /// A chat line or a command: a slot named behind it is meant for what
    /// comes after the line.
    Line,
    /// What a key of the bot's does with the item in its hand: it drops it,
    /// or swaps it with the other hand's. Until that's read, the server's
    /// slots may hold something else than the bot's.
    HeldItem,
}

/// What the bot's own close sends, in this order
/// ([`ClickGate::send_close`]): every barrier the gate counted goes out in
/// the order it counted them, or the server's replies are counted against
/// the wrong one.
#[must_use = "a barrier the gate counted must go out, in its order"]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Closing {
    /// The close ended a batch whose barrier hadn't gone out: that barrier
    /// goes out first, then the close and the close's own barrier
    /// (ADR-0058, S5).
    pub batch_barrier: bool,
}

/// The screen that's open, which clicks the bot has sent onto it, and what
/// became of them: one click at a time a bot, and each click exactly one
/// fate (ADR-0036, M4, R1; ADR-0050).
///
/// It's pure: fleet-mc feeds it what the server sends and asks it before
/// every [`MenuAction`] it sends, on the host thread, and `now` is passed
/// in (ADR-0010).
///
/// **The barrier.** fleet-mc sends a request behind every action and every
/// close that the server answers only after everything before it: R1's
/// statistics request today. Its reply is
/// [`barrier_answered`](Self::barrier_answered), whatever the request is,
/// so the barrier can change without changing this. The server answers barriers in the order
/// they were sent, so the gate counts them: a late reply to a click that
/// was already unanswered is that click's, and never answers the next. The
/// count starts anew with each game ([`starts_anew`](Self::starts_anew)).
///
/// **The bot's own close** ([`send_close`](Self::send_close)). A server's
/// close handler closes whatever screen is open, whichever window the
/// close names, and a server may open a screen before it reads a close the
/// bot sent earlier: a command read ahead of it, or a plugin. Then the bot
/// is told of a screen its own close has closed. So until the reply to the
/// barrier behind the bot's latest close, however late, a screen the
/// server opens isn't taken as open ([`server_opened`](Self::server_opened)):
/// the bot closes it too, with a barrier of its own, and has none open. In
/// whichever order the server took them, it then has none open either. A
/// close's barrier never ends in a fate and refuses nothing by itself.
///
/// **What it guarantees:**
/// - **Never two actions pending:** a second one before the first's fate
///   is [`MenuRefusal::ClickPending`], on any screen.
/// - **Every action sent gets exactly one fate:** at its barrier's reply,
///   or [`ClickFate::Unanswered`] at [`expire`](Self::expire) after
///   [`ClickGate::UNANSWERED_AFTER`], or [`ClickFate::Replaced`] at the
///   game's end ([`starts_anew`](Self::starts_anew)), never two.
/// - **After `unanswered`, its screen takes nothing** until a screen is
///   opened again: [`MenuRefusal::Unanswered`].
/// - **Nothing goes out onto a screen that's unsure:** once something the
///   server sent about the bot's screens couldn't be read
///   ([`unreadable`](Self::unreadable)), what the hook saw may be gone, so
///   every action is [`MenuRefusal::ScreenUnsure`] until the bot knows its
///   screen again. A close still goes out.
/// - **An action goes out only onto what the hook saw:** the click guard
///   ([`MenuAction::guard`]) decides it at the moment of sending.
/// - **No screen is open that the bot's own close may have closed on the
///   server:** an opening before that close's reply is
///   [`Opening::CloseToo`].
///
/// **What the bot says outside its screens** ([`Word`]; Plan.md P18.36): the
/// slot in its hand, a chat line, and an item it dropped or swapped. A server
/// may take a command and a packet from two queues, so the order they went out
/// in says nothing, and the reply to a barrier between them does.
/// [`said`](Self::said) notes a word, any barrier counted after it says that
/// it's read once it's answered ([`is_unread`](Self::is_unread)), and
/// [`ask`](Self::ask) counts one where none would go out.
///
/// **A batch of shift-clicks** ([`ShiftBatch`](super::ShiftBatch); ADR-0058)
/// is one action: one pending, one barrier, one fate. One whose moves fit
/// one group ([`ShiftBatch::fits_one_group`](super::ShiftBatch::fits_one_group))
/// is let out as a click is, its barrier counted with it. The moves of any
/// other go out over several game ticks and its barrier after the last of
/// them, so that barrier is owed ([`owes_batch_barrier`](Self::owes_batch_barrier))
/// until it goes out and is counted ([`end_batch`](Self::end_batch)), never
/// when the batch is let out. **No other barrier is counted while a
/// batch's is owed:** the bot's own close counts the batch's first and says
/// so ([`Closing`]), no other action is let out before the batch's fate,
/// and no batch is let out while a close of the bot's is unanswered, the
/// one time a server's opening would count a barrier of its own. Nor does
/// [`ask`](Self::ask) count one then. To the
/// gate every slot of the batch's screen is one it predicted, and its wait
/// for [`ClickFate::Unanswered`] starts at its barrier.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClickGate {
    /// How many screens the session has opened.
    openings: u64,
    /// The screen that's open.
    open: Option<ScreenId>,
    /// The open screen, if its last action stayed unanswered.
    stuck: Option<ScreenId>,
    /// The action whose fate isn't known yet.
    pending: Option<Pending>,
    /// How many barriers went out.
    barriers_sent: u64,
    /// How many barriers the server answered.
    barriers_answered: u64,
    /// The barrier behind the bot's latest close, while it's unanswered:
    /// until its reply, a screen the server opens isn't taken as open.
    closing: Option<u64>,
    /// What the server sent about the bot's screens and the bot couldn't
    /// read, until it came again.
    lost: Option<Lost>,
    /// How many barriers had gone out when the bot last named its hotbar
    /// slot, while none behind it is answered ([`Word::Slot`]).
    slot_unread: Option<u64>,
    /// The same for the last chat line ([`Word::Line`]).
    line_unread: Option<u64>,
    /// And for the last item it dropped or swapped ([`Word::HeldItem`]).
    item_unread: Option<u64>,
}

/// What came for a pending action's window before its barrier's reply,
/// the worst last: a replaced screen outweighs anything else, and what
/// couldn't be read a correction, since it may have been the last word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Came {
    Nothing,
    Correction,
    Unreadable,
    Replaced,
}

/// An action sent whose fate isn't known yet.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Pending {
    screen: ScreenId,
    slot: Option<u16>,
    /// The slots azalea predicted it to change.
    predicted: Vec<u16>,
    /// Whether a correction of it is [`ClickFate::Unclear`]: it clicked
    /// the screen's result slot, predicts no slot, or went out unsure.
    unclear_if_corrected: bool,
    /// Which barrier is behind it, counted from 1; `None` while the one of
    /// a batch of several groups is owed (ADR-0058, S4).
    barrier: Option<u64>,
    /// When its barrier went out; `None` while a batch's is owed.
    sent: Option<DateTime<Utc>>,
    came: Came,
}

impl ClickGate {
    /// How long an action waits for its barrier's reply before it's
    /// [`ClickFate::Unanswered`] (ADR-0036, R1).
    pub const UNANSWERED_AFTER: Duration = Duration::from_secs(5);

    /// A gate for a new session: no screen open, nothing sent.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A screen in `window` is open now, a new screen whatever was open
    /// before. An action pending on the screen before is
    /// [`ClickFate::Replaced`] at its barrier's reply.
    ///
    /// A server's opening reaches the gate through
    /// [`server_opened`](Self::server_opened), which takes it as open here
    /// unless a close the bot sent is unanswered.
    pub fn opened(&mut self, window: WindowId) -> ScreenId {
        self.gone();
        // A session opens far fewer than 2^64 screens; saturating keeps
        // the count from ever going round to an opening handed out before.
        self.openings = self.openings.saturating_add(1);
        let id = ScreenId::new(window, self.openings);
        self.open = Some(id);
        id
    }

    /// The bot opens its own inventory, as E does: a screen in window 0.
    ///
    /// # Errors
    /// [`MenuRefusal::ScreenOpen`] if a screen is open.
    pub fn open_inventory(&mut self) -> Result<ScreenId, MenuRefusal> {
        if self.open.is_some() {
            return Err(MenuRefusal::ScreenOpen);
        }
        Ok(self.opened(WindowId::INVENTORY))
    }

    /// The open screen is gone: the server closed it, a sign editor took
    /// its place, or the bot died or changed worlds. An action pending on
    /// it is [`ClickFate::Replaced`] at its barrier's reply.
    pub fn closed(&mut self) {
        self.gone();
        self.open = None;
    }

    /// The open screen is no more: whatever was pending on it is replaced,
    /// and it's stuck no longer.
    fn gone(&mut self) {
        if let Some(pending) = &mut self.pending {
            pending.came = Came::Replaced;
        }
        self.stuck = None;
    }

    /// The bot closes `seen` in the gate: [`send_close`](Self::send_close)
    /// without the barrier, which only it counts. Nothing outside the gate
    /// closes without a barrier, so this is the gate's own.
    fn close(&mut self, seen: ScreenId) -> Result<(), MenuRefusal> {
        self.is_open(seen)?;
        self.closed();
        Ok(())
    }

    /// The bot closes `seen`, the screen the hook saw, as Esc does, at
    /// `at`, and fleet-mc sends the close with a barrier behind it. A close
    /// is never pending and never gets a fate; an action pending on the
    /// screen is [`ClickFate::Replaced`] at its barrier's reply. Until the
    /// reply to this close's barrier, however late, a screen the server
    /// opens isn't taken as open ([`server_opened`](Self::server_opened)).
    ///
    /// A batch whose barrier is owed ends here: its barrier is counted
    /// first, and fleet-mc sends it before the close ([`Closing`];
    /// ADR-0058, S5).
    ///
    /// # Errors
    /// [`MenuRefusal::NoMenu`] if no screen is open, and
    /// [`MenuRefusal::ScreenChanged`] if another one is.
    pub fn send_close(
        &mut self,
        seen: ScreenId,
        at: DateTime<Utc>,
    ) -> Result<Closing, MenuRefusal> {
        self.close(seen)?;
        let batch_barrier = self.count_batch_barrier(at, None);
        self.closing = Some(self.next_barrier());
        Ok(Closing { batch_barrier })
    }

    /// The server opened a screen in `window`. It's open
    /// ([`Opening::Open`]), unless a close the bot sent is unanswered: then
    /// that close may have closed it on the server, or may not, and the
    /// bot closes it too ([`Opening::CloseToo`]). The gate counts the
    /// barrier fleet-mc sends behind that close, has no screen open, and an
    /// action pending on the screen before is [`ClickFate::Replaced`] at its
    /// barrier's reply, as at any close.
    pub fn server_opened(&mut self, window: WindowId) -> Opening {
        if self.closing.is_none() {
            let id = self.opened(window);
            // The server's own word for which screen is open, and its
            // content follows.
            self.lost = None;
            return Opening::Open(id);
        }
        self.closed();
        self.closing = Some(self.next_barrier());
        Opening::CloseToo(window)
    }

    /// Whether a close the bot sent is unanswered: a screen the server
    /// opens now isn't taken as open.
    #[must_use]
    pub const fn closing(&self) -> bool {
        self.closing.is_some()
    }

    /// Counts a barrier going out, and returns its number, from 1.
    fn next_barrier(&mut self) -> u64 {
        self.barriers_sent = self.barriers_sent.saturating_add(1);
        self.barriers_sent
    }

    /// The bot says `word` to the server: until the server has answered a
    /// barrier sent behind it, it's unread ([`is_unread`](Self::is_unread)).
    pub const fn said(&mut self, word: Word) {
        *self.unread_mut(word) = Some(self.barriers_sent);
    }

    /// Where the gate keeps how many barriers went out before `word`.
    const fn unread_mut(&mut self, word: Word) -> &mut Option<u64> {
        match word {
            Word::Slot => &mut self.slot_unread,
            Word::Line => &mut self.line_unread,
            Word::HeldItem => &mut self.item_unread,
        }
    }

    /// Whether the server may not have read the last `word` yet.
    #[must_use]
    pub const fn is_unread(&self, word: Word) -> bool {
        match word {
            Word::Slot => self.slot_unread.is_some(),
            Word::Line => self.line_unread.is_some(),
            Word::HeldItem => self.item_unread.is_some(),
        }
    }

    /// Asks the server for its word that it has read what the bot said so
    /// far: a barrier of its own is counted, and fleet-mc sends it now. Its
    /// reply is no action's fate, and no close waits for it.
    ///
    /// Returns whether it's counted: `false` while a batch's barrier is owed
    /// ([`owes_batch_barrier`](Self::owes_batch_barrier)), which goes out
    /// behind the word too.
    ///
    /// Whoever waits for the reply asks again after each reply that leaves
    /// the word unread. The replies carry no name, so after one that got
    /// lost each is taken for the one before it, for good (Plan.md P18.37):
    /// one more question makes up for it, where waiting never would.
    #[must_use = "a barrier the gate counted must go out"]
    pub fn ask(&mut self) -> bool {
        if self.owes_batch_barrier() {
            return false;
        }
        self.next_barrier();
        true
    }

    /// The server takes the bot out of the game to configure it anew, as a
    /// proxy does that moves it to another server: the count of the barriers
    /// starts anew. fleet-mc has ended the screen before
    /// ([`closed`](Self::closed)); an action whose fate isn't known is
    /// [`ClickFate::Replaced`] at once, since its reply can't come any more.
    ///
    /// **Why no reply to an earlier barrier can still come:**
    /// - **None was on its way behind it.** The connection keeps its order, so
    ///   what the server had answered came ahead of this packet; and behind it
    ///   the connection carries nothing of a game until the next one begins.
    /// - **None is written later.** A server that sent this packet handles no
    ///   packet of that game any more, and waits for the bot's word that it
    ///   left it. A proxy lets go of the old server too: Velocity before it
    ///   sends the packet, `BungeeCord` right after, in the same run. Each drops
    ///   what the bot still sends of the old game. The next server never hears
    ///   of it.
    ///
    /// **Here, and not at the next game's login:** the bot is in that game a
    /// moment before it reads the login, and what it says by then the server
    /// may read behind it. fleet-mc asks nothing in that moment: Velocity drops
    /// what comes before the next server has the bot, so a question might never
    /// be answered.
    ///
    /// So a reply that got lost costs nothing beyond its own game. A login ends
    /// no count and no word by itself: a server that sends one into a running
    /// game answers what was asked in it, and what the bot said right before
    /// it may still be on its way.
    pub fn starts_anew(&mut self) -> Option<ClickResult> {
        self.slot_unread = None;
        self.line_unread = None;
        self.item_unread = None;
        self.barriers_sent = 0;
        self.barriers_answered = 0;
        self.closing = None;
        self.pending.take().map(|pending| ClickResult {
            screen: pending.screen,
            slot: pending.slot,
            fate: ClickFate::Replaced,
        })
    }

    /// Whether `seen` is the screen that's open.
    fn is_open(&self, seen: ScreenId) -> Result<(), MenuRefusal> {
        match self.open {
            None => Err(MenuRefusal::NoMenu),
            Some(open) if open != seen => Err(MenuRefusal::ScreenChanged),
            Some(_) => Ok(()),
        }
    }

    /// The screen that's open.
    #[must_use]
    pub const fn open(&self) -> Option<ScreenId> {
        self.open
    }

    /// Whether an action's fate isn't known yet: `menu.pending`.
    #[must_use]
    pub const fn is_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Asks to send `action` onto `now`, the screen open at this moment,
    /// with the slots azalea predicts it to change; `at` is now. When it's
    /// allowed, the action is pending, and fleet-mc sends it and its
    /// barrier behind it; of a batch of several groups the first now, and
    /// the barrier behind the last ([`end_batch`](Self::end_batch)).
    ///
    /// # Errors
    /// The first of: [`MenuRefusal::NoMenu`] or
    /// [`MenuRefusal::ScreenChanged`] when the gate's open screen isn't
    /// the one the hook saw; [`MenuRefusal::ClickPending`];
    /// [`MenuRefusal::Unanswered`]; [`MenuRefusal::ScreenUnsure`]; then the
    /// click guard's ([`MenuAction::guard`]).
    pub fn send(
        &mut self,
        action: &MenuAction,
        now: Option<&Screen>,
        predicted: &[u16],
        at: DateTime<Utc>,
    ) -> Result<(), MenuRefusal> {
        self.send_as(action, now, predicted, at, true)
    }

    /// [`send`](Self::send), whose prediction is sure or not.
    fn send_as(
        &mut self,
        action: &MenuAction,
        now: Option<&Screen>,
        predicted: &[u16],
        at: DateTime<Utc>,
        sure: bool,
    ) -> Result<(), MenuRefusal> {
        let seen = action.screen();
        self.is_open(seen)?;
        if self.pending.is_some() {
            return Err(MenuRefusal::ClickPending);
        }
        if self.stuck == Some(seen) {
            return Err(MenuRefusal::Unanswered);
        }
        if self.lost.is_some() {
            return Err(MenuRefusal::ScreenUnsure);
        }
        let batch = match action {
            MenuAction::ShiftBatch(batch) => Some(batch),
            _ => None,
        };
        // While a close of the bot's is unanswered, only the bot's own
        // inventory is ever open, which takes no batch; refused all the
        // same, so a batch's barrier is never owed while a close's is out.
        if batch.is_some() && self.closing.is_some() {
            return Err(MenuRefusal::ScreenChanged);
        }
        action.guard(now)?;
        // A predicted slot the screen doesn't have can't be corrected; the
        // rest is bounded by the screen's own size. A batch's is every slot
        // of its screen: a correction of any of them before its barrier's
        // reply may be a move's (ADR-0058, S3).
        let mut predicted: Vec<u16> = if batch.is_some() {
            now.map_or_else(Vec::new, |now| (0..now.kind().slots()).collect())
        } else {
            predicted.to_vec()
        };
        predicted.retain(|slot| now.is_some_and(|now| now.slot(*slot).is_some()));
        predicted.sort_unstable();
        predicted.dedup();
        // The barrier of a batch of several groups goes out ticks later and
        // is counted then (`end_batch`); every other goes out behind the
        // action.
        let later = batch.is_some_and(|batch| !batch.fits_one_group());
        let (barrier, sent) = if later {
            (None, None)
        } else {
            (Some(self.next_barrier()), Some(at))
        };
        // A click on the screen's result slot, an action that predicts no
        // slot (a button, a trade, a name), or one sent unsure: a correction
        // of it doesn't say the trade, the name, the craft or the move
        // didn't happen (ADR-0052).
        let unclear_if_corrected = !sure
            || action
                .slot()
                .is_none_or(|slot| now.and_then(|now| now.kind().result_slot()) == Some(slot));
        self.pending = Some(Pending {
            screen: seen,
            slot: action.slot(),
            predicted,
            unclear_if_corrected,
            barrier,
            sent,
            came: Came::Nothing,
        });
        Ok(())
    }

    /// [`send`](Self::send) for an action whose prediction may not be what
    /// the server does even when the action goes through: a shift-click on
    /// a screen fleet-mc can't follow exactly. A correction of it is
    /// [`ClickFate::Unclear`], never [`ClickFate::Rejected`] (ADR-0052).
    ///
    /// # Errors
    /// As [`send`](Self::send).
    pub fn send_unsure(
        &mut self,
        action: &MenuAction,
        now: Option<&Screen>,
        predicted: &[u16],
        at: DateTime<Utc>,
    ) -> Result<(), MenuRefusal> {
        self.send_as(action, now, predicted, at, false)
    }

    /// A batch of several groups has gone out: its last move is sent, or
    /// its screen ended before it, and fleet-mc sends its barrier
    /// now. `sure` says whether every move it sent was predicted as the
    /// server does it; a correction of a batch that wasn't is
    /// [`ClickFate::Unclear`]. Its wait for
    /// [`ClickFate::Unanswered`] starts at `at` (ADR-0058, S3, S4).
    ///
    /// Returns whether the barrier is counted now, and fleet-mc sends it:
    /// `false` when no batch's barrier is owed
    /// ([`owes_batch_barrier`](Self::owes_batch_barrier): another action is
    /// pending, a batch of one group is, none is, or the bot's own close
    /// already sent the batch's).
    #[must_use = "a barrier the gate counted must go out"]
    pub fn end_batch(&mut self, at: DateTime<Utc>, sure: bool) -> bool {
        self.count_batch_barrier(at, Some(sure))
    }

    /// Whether the pending action is a batch spread over game ticks whose
    /// barrier hasn't gone out: a group of its moves goes out only while it
    /// is, since the barrier after them is counted then
    /// ([`end_batch`](Self::end_batch)).
    #[must_use]
    pub fn owes_batch_barrier(&self) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|pending| pending.barrier.is_none())
    }

    /// Counts the barrier of a batch whose barrier is owed, going out at
    /// `at`, and says whether there was one. `sure` is what fleet-mc knows
    /// of its moves; `None` when they no longer matter, as at a close.
    fn count_batch_barrier(&mut self, at: DateTime<Utc>, sure: Option<bool>) -> bool {
        if !self.owes_batch_barrier() {
            return false;
        }
        let barrier = self.next_barrier();
        if let Some(pending) = &mut self.pending {
            pending.barrier = Some(barrier);
            pending.sent = Some(at);
            pending.unclear_if_corrected |= sure == Some(false);
        }
        true
    }

    /// The server sent the whole content of `window`. If that's what the
    /// open screen shows, a content lost before it has come again
    /// ([`unreadable`](Self::unreadable)).
    pub fn content(&mut self, window: WindowId) {
        self.corrected(|pending| pending.screen.window() == window);
        let shown = self.open.map_or(WindowId::INVENTORY, ScreenId::window);
        if window == shown {
            self.lost.take_if(|lost| *lost == Lost::Content);
        }
    }

    /// The server sent slot `slot` of `window`.
    pub fn slot(&mut self, window: WindowId, slot: u16) {
        self.corrected(|pending| {
            pending.screen.window() == window && pending.predicted.binary_search(&slot).is_ok()
        });
    }

    /// The server sent the cursor's item.
    pub fn cursor(&mut self) {
        self.corrected(|_| true);
    }

    /// The server sent something about the bot's screens that couldn't be
    /// read: from now on every action is [`MenuRefusal::ScreenUnsure`], and
    /// an action still pending is [`ClickFate::Unclear`] unless its screen
    /// ends, since what was lost may have been its answer.
    ///
    /// What makes the screen sure again (the user's decision of 2026-12-23,
    /// ADR-0062):
    /// - after [`Lost::Content`], the next screen the server opens, or the
    ///   whole content of the screen that's open; while none is, that's the
    ///   bot's own inventory;
    /// - after [`Lost::Opening`], only the next screen the server opens: the
    ///   bot doesn't know which screen the server has open, so no content
    ///   says that it's the same one.
    ///
    /// Neither the bot's own inventory's opening nor the end of a screen
    /// does: they bring nothing from the server.
    pub fn unreadable(&mut self, lost: Lost) {
        self.lost = self.lost.max(Some(lost));
        if let Some(pending) = &mut self.pending {
            pending.came = pending.came.max(Came::Unreadable);
        }
    }

    /// A correction came for the pending action, if `concerns` it.
    fn corrected(&mut self, concerns: impl FnOnce(&Pending) -> bool) {
        if let Some(pending) = &mut self.pending
            && concerns(pending)
        {
            pending.came = pending.came.max(Came::Correction);
        }
    }

    /// The server answered a barrier: the oldest one not yet answered.
    /// If it's the pending action's, its fate is known; if it's the one
    /// behind the bot's latest close, a screen the server opens from now on
    /// is open. A reply when no barrier is out answers nothing.
    pub fn barrier_answered(&mut self) -> Option<ClickResult> {
        if self.barriers_answered >= self.barriers_sent {
            return None;
        }
        self.barriers_answered += 1;
        let answered = self.barriers_answered;
        // The server answers in order: by this reply, it has read the close,
        // and whatever went out before the barrier it answers.
        self.closing.take_if(|closing| *closing <= answered);
        self.slot_unread.take_if(|before| *before < answered);
        self.line_unread.take_if(|before| *before < answered);
        self.item_unread.take_if(|before| *before < answered);
        let pending = self
            .pending
            .take_if(|pending| pending.barrier == Some(answered))?;
        let fate = match pending.came {
            Came::Nothing => ClickFate::Ok,
            Came::Correction if !pending.unclear_if_corrected => ClickFate::Rejected,
            Came::Correction | Came::Unreadable => ClickFate::Unclear,
            Came::Replaced => ClickFate::Replaced,
        };
        Some(ClickResult {
            screen: pending.screen,
            slot: pending.slot,
            fate,
        })
    }

    /// At `at`, the pending action is [`ClickFate::Unanswered`] if its
    /// barrier has had no reply for [`ClickGate::UNANSWERED_AFTER`]; its
    /// screen, if it's still open, takes nothing more. A clock that went
    /// back never makes it unanswered early, and a batch whose barrier
    /// hasn't gone out waits for it (ADR-0058, S4).
    pub fn expire(&mut self, at: DateTime<Utc>) -> Option<ClickResult> {
        let pending = self.pending.take_if(|pending| {
            pending
                .sent
                .is_some_and(|sent| time::elapsed(sent, at) >= Self::UNANSWERED_AFTER)
        })?;
        if self.open == Some(pending.screen) {
            self.stuck = Some(pending.screen);
        }
        Some(ClickResult {
            screen: pending.screen,
            slot: pending.slot,
            fate: ClickFate::Unanswered,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::ChatMessage;
    use crate::script::menu::action::tests::{any_click_kind, any_item, lands_as_seen};
    use crate::script::menu::action::{
        AnvilName, ButtonPress, Click, ClickKind, PerTick, Rename, ShiftBatch, TradeChoice,
    };
    use crate::script::menu::item::tests::item;
    use crate::script::menu::{Item, ScreenKind, StateId, TradeOffer};
    use crate::time;
    use proptest::prelude::*;
    use rstest::rstest;

    fn at(ms: u64) -> DateTime<Utc> {
        time::add(
            DateTime::from_timestamp(1_700_000_000, 0).unwrap(),
            Duration::from_millis(ms),
        )
    }

    const CHEST: WindowId = WindowId::new(1);

    /// A gate with a chest open, and the chest as the hook sees it: a
    /// diamond in slot 0.
    fn open_chest() -> (ClickGate, Screen) {
        let mut gate = ClickGate::new();
        let id = gate.opened(CHEST);
        let screen = Screen::new(
            id,
            StateId::new(1),
            ScreenKind::Generic9x1,
            "Chest",
            [Some(item("diamond", 1))],
            None,
        );
        (gate, screen)
    }

    fn left(screen: &Screen, slot: u16) -> MenuAction {
        MenuAction::Click(Click::on(screen, ClickKind::Left, slot).unwrap())
    }

    /// Sends a left click on slot 0 at `ms`, predicted to change slot 0.
    fn click(gate: &mut ClickGate, screen: &Screen, ms: u64) -> Result<(), MenuRefusal> {
        gate.send(&left(screen, 0), Some(screen), &[0], at(ms))
    }

    fn fate(result: Option<ClickResult>) -> Option<ClickFate> {
        result.map(|result| result.fate)
    }

    #[test]
    fn a_click_with_nothing_before_its_reply_is_ok() {
        let (mut gate, screen) = open_chest();

        click(&mut gate, &screen, 0).unwrap();
        assert!(gate.is_pending());
        let result = gate.barrier_answered();

        assert_eq!(
            result,
            Some(ClickResult {
                screen: screen.id(),
                slot: Some(0),
                fate: ClickFate::Ok,
            })
        );
        assert!(!gate.is_pending());
    }

    #[rstest]
    #[case::the_whole_content(|gate: &mut ClickGate| gate.content(CHEST))]
    #[case::a_slot_it_predicted(|gate: &mut ClickGate| gate.slot(CHEST, 0))]
    #[case::the_cursor(|gate: &mut ClickGate| gate.cursor())]
    fn a_correction_before_the_reply_is_rejected(#[case] correction: fn(&mut ClickGate)) {
        let (mut gate, screen) = open_chest();
        click(&mut gate, &screen, 0).unwrap();

        correction(&mut gate);

        assert_eq!(fate(gate.barrier_answered()), Some(ClickFate::Rejected));
    }

    #[rstest]
    #[case::a_slot_it_didnt_predict(|gate: &mut ClickGate| gate.slot(CHEST, 5))]
    #[case::another_windows_slot(|gate: &mut ClickGate| gate.slot(WindowId::INVENTORY, 0))]
    #[case::another_windows_content(|gate: &mut ClickGate| gate.content(WindowId::INVENTORY))]
    fn what_isnt_a_correction_of_the_click_leaves_it_ok(#[case] other: fn(&mut ClickGate)) {
        let (mut gate, screen) = open_chest();
        click(&mut gate, &screen, 0).unwrap();

        other(&mut gate);

        assert_eq!(fate(gate.barrier_answered()), Some(ClickFate::Ok));
    }

    #[test]
    fn a_correction_after_the_reply_belongs_to_no_click() {
        let (mut gate, screen) = open_chest();
        click(&mut gate, &screen, 0).unwrap();
        assert_eq!(fate(gate.barrier_answered()), Some(ClickFate::Ok));

        gate.content(CHEST);
        click(&mut gate, &screen, 10).unwrap();

        assert_eq!(fate(gate.barrier_answered()), Some(ClickFate::Ok));
    }

    #[rstest]
    #[case::the_server_closed_it(|gate: &mut ClickGate| gate.closed())]
    #[case::another_screen_opened(|gate: &mut ClickGate| { gate.opened(WindowId::new(2)); })]
    #[case::the_same_window_opened_again(|gate: &mut ClickGate| { gate.opened(CHEST); })]
    #[case::closed_after_a_correction(|gate: &mut ClickGate| { gate.content(CHEST); gate.closed(); })]
    #[case::a_correction_after_the_close(|gate: &mut ClickGate| { gate.closed(); gate.cursor(); })]
    fn its_screen_gone_before_the_reply_is_replaced(#[case] gone: fn(&mut ClickGate)) {
        let (mut gate, screen) = open_chest();
        click(&mut gate, &screen, 0).unwrap();

        gone(&mut gate);

        assert_eq!(fate(gate.barrier_answered()), Some(ClickFate::Replaced));
    }

    /// A gate with `kind` open, and the screen as the hook sees it: a
    /// diamond in every slot of its own.
    fn open(kind: ScreenKind) -> (ClickGate, Screen) {
        let mut gate = ClickGate::new();
        let id = gate.opened(CHEST);
        let items = (0..kind.own_slots()).map(|_| Some(item("diamond", 1)));
        let screen = Screen::new(id, StateId::new(1), kind, "Screen", items, None);
        (gate, screen)
    }

    #[rstest]
    #[case::a_villagers_trade(ScreenKind::Merchant, 2)]
    #[case::an_anvils_result(ScreenKind::Anvil, 2)]
    #[case::a_crafting_tables_result(ScreenKind::Crafting, 0)]
    #[case::the_inventorys_crafting_result(ScreenKind::Inventory, 0)]
    #[case::a_grindstones_result(ScreenKind::Grindstone, 2)]
    #[case::a_smithing_tables_result(ScreenKind::Smithing, 3)]
    #[case::a_stonecutters_result(ScreenKind::Stonecutter, 1)]
    #[case::a_looms_result(ScreenKind::Loom, 3)]
    #[case::a_cartography_tables_result(ScreenKind::CartographyTable, 2)]
    fn a_correction_of_a_click_on_a_result_slot_is_unclear_never_rejected(
        #[case] kind: ScreenKind,
        #[case] result: u16,
    ) {
        for click in [ClickKind::Left, ClickKind::Shift] {
            let (mut gate, screen) = open(kind);
            let action = MenuAction::Click(Click::on(&screen, click, result).unwrap());
            gate.send(&action, Some(&screen), &[result], at(0)).unwrap();

            gate.content(CHEST);

            assert_eq!(fate(gate.barrier_answered()), Some(ClickFate::Unclear));
        }
        assert_eq!(kind.result_slot(), Some(result));
    }

    #[rstest]
    #[case::a_merchants_payment(ScreenKind::Merchant, 0)]
    #[case::an_anvils_input(ScreenKind::Anvil, 0)]
    #[case::a_furnaces_output(ScreenKind::Furnace, 2)]
    #[case::a_chests_slot(ScreenKind::Generic9x3, 2)]
    fn a_correction_of_any_other_slot_is_rejected(#[case] kind: ScreenKind, #[case] slot: u16) {
        let (mut gate, screen) = open(kind);
        let action = MenuAction::Click(Click::on(&screen, ClickKind::Left, slot).unwrap());
        gate.send(&action, Some(&screen), &[slot], at(0)).unwrap();

        gate.content(CHEST);

        assert_eq!(fate(gate.barrier_answered()), Some(ClickFate::Rejected));
    }

    /// A shift-click fleet-mc can't follow exactly goes out unsure: a
    /// correction of any slot it predicted, or of all of them, may still be
    /// what it did (Plan.md P17.16).
    #[rstest]
    #[case::a_slot(|gate: &mut ClickGate| gate.slot(CHEST, 2))]
    #[case::the_content(|gate: &mut ClickGate| gate.content(CHEST))]
    #[case::the_cursor(ClickGate::cursor)]
    fn a_correction_of_an_action_sent_unsure_is_unclear_never_rejected(
        #[case] corrects: fn(&mut ClickGate),
    ) {
        let (mut gate, screen) = open(ScreenKind::Furnace);
        let action = MenuAction::Click(Click::on(&screen, ClickKind::Shift, 5).unwrap());
        gate.send_unsure(&action, Some(&screen), &[2, 5], at(0))
            .unwrap();

        corrects(&mut gate);

        assert_eq!(fate(gate.barrier_answered()), Some(ClickFate::Unclear));
    }

    #[test]
    fn an_action_sent_unsure_is_ok_with_nothing_before_its_reply_and_refused_as_any() {
        let (mut gate, screen) = open(ScreenKind::Furnace);
        let action = MenuAction::Click(Click::on(&screen, ClickKind::Shift, 5).unwrap());

        gate.send_unsure(&action, Some(&screen), &[5], at(0))
            .unwrap();
        let pending = gate.send_unsure(&action, Some(&screen), &[5], at(1));
        let ok = fate(gate.barrier_answered());
        gate.closed();

        assert_eq!(pending, Err(MenuRefusal::ClickPending));
        assert_eq!(ok, Some(ClickFate::Ok));
        assert_eq!(
            gate.send_unsure(&action, Some(&screen), &[5], at(2)),
            Err(MenuRefusal::NoMenu)
        );
    }

    #[test]
    fn a_click_on_a_result_slot_that_nothing_corrects_is_ok_and_a_replaced_one_replaced() {
        let (mut gate, screen) = open(ScreenKind::Merchant);
        let action = MenuAction::Click(Click::on(&screen, ClickKind::Shift, 2).unwrap());
        gate.send(&action, Some(&screen), &[2], at(0)).unwrap();
        assert_eq!(fate(gate.barrier_answered()), Some(ClickFate::Ok));

        gate.send(&action, Some(&screen), &[2], at(10)).unwrap();
        gate.content(CHEST);
        gate.closed();
        assert_eq!(fate(gate.barrier_answered()), Some(ClickFate::Replaced));
    }

    #[test]
    fn only_the_screens_that_make_something_have_a_result_slot() {
        let with: Vec<ScreenKind> = ScreenKind::ALL
            .into_iter()
            .filter(|kind| kind.result_slot().is_some())
            .collect();

        assert_eq!(
            with,
            [
                ScreenKind::Inventory,
                ScreenKind::Anvil,
                ScreenKind::Crafting,
                ScreenKind::Grindstone,
                ScreenKind::Loom,
                ScreenKind::Merchant,
                ScreenKind::Smithing,
                ScreenKind::CartographyTable,
                ScreenKind::Stonecutter,
            ]
        );
        for kind in with {
            assert!(kind.result_slot().unwrap() < kind.own_slots(), "{kind:?}");
        }
    }

    #[test]
    fn the_bots_own_close_replaces_a_pending_click() {
        let (mut gate, screen) = open_chest();
        click(&mut gate, &screen, 0).unwrap();

        gate.close(screen.id()).unwrap();

        assert_eq!(gate.open(), None);
        assert_eq!(fate(gate.barrier_answered()), Some(ClickFate::Replaced));
    }

    #[test]
    fn a_second_click_before_the_first_ones_fate_is_click_pending() {
        let (mut gate, screen) = open_chest();
        click(&mut gate, &screen, 0).unwrap();

        assert_eq!(
            click(&mut gate, &screen, 50),
            Err(MenuRefusal::ClickPending)
        );
        // Not on another screen either.
        let other = gate.opened(WindowId::new(2));
        let other = Screen::new(other, StateId::new(1), ScreenKind::Generic9x1, "", [], None);
        assert_eq!(click(&mut gate, &other, 60), Err(MenuRefusal::ClickPending));
        // The first one's fate, then the next may go.
        assert_eq!(fate(gate.barrier_answered()), Some(ClickFate::Replaced));
        assert_eq!(click(&mut gate, &other, 70), Ok(()));
    }

    #[test]
    fn no_reply_within_five_seconds_is_unanswered() {
        let (mut gate, screen) = open_chest();
        click(&mut gate, &screen, 1000).unwrap();

        assert_eq!(gate.expire(at(5999)), None);
        let result = gate.expire(at(6000));

        assert_eq!(fate(result), Some(ClickFate::Unanswered));
        assert!(!gate.is_pending());
        assert_eq!(gate.expire(at(60_000)), None);
    }

    #[test]
    fn after_unanswered_the_screen_takes_nothing_until_it_opens_again() {
        let (mut gate, screen) = open_chest();
        click(&mut gate, &screen, 0).unwrap();
        gate.expire(at(5000)).unwrap();

        assert_eq!(
            click(&mut gate, &screen, 5100),
            Err(MenuRefusal::Unanswered)
        );
        let button = Screen::new(
            screen.id(),
            StateId::new(1),
            ScreenKind::Enchantment,
            "",
            [],
            None,
        );
        let press = MenuAction::Button(ButtonPress::on(&button, 0).unwrap());
        assert_eq!(
            gate.send(&press, Some(&button), &[], at(5200)),
            Err(MenuRefusal::Unanswered)
        );
        // Its late reply changes nothing.
        assert_eq!(gate.barrier_answered(), None);
        assert_eq!(
            click(&mut gate, &screen, 5300),
            Err(MenuRefusal::Unanswered)
        );
        // It can be closed, and the next opening takes clicks.
        gate.close(screen.id()).unwrap();
        let reopened = gate.opened(CHEST);
        let reopened = Screen::new(
            reopened,
            StateId::new(1),
            ScreenKind::Generic9x1,
            "Chest",
            [Some(item("diamond", 1))],
            None,
        );
        assert_eq!(click(&mut gate, &reopened, 5400), Ok(()));
    }

    #[test]
    fn a_late_reply_never_answers_the_next_click() {
        let (mut gate, screen) = open_chest();
        click(&mut gate, &screen, 0).unwrap();
        gate.expire(at(5000)).unwrap();
        gate.closed();
        let reopened = gate.opened(CHEST);
        let reopened = Screen::new(
            reopened,
            StateId::new(1),
            ScreenKind::Generic9x1,
            "Chest",
            [Some(item("diamond", 1))],
            None,
        );
        click(&mut gate, &reopened, 6000).unwrap();

        // The first click's reply comes late: it's the first's, not this one's.
        assert_eq!(gate.barrier_answered(), None);
        assert!(gate.is_pending());
        // This one's own reply decides it.
        assert_eq!(fate(gate.barrier_answered()), Some(ClickFate::Ok));
    }

    #[test]
    fn a_reply_nobody_asked_for_answers_nothing() {
        let (mut gate, screen) = open_chest();

        assert_eq!(gate.barrier_answered(), None);
        click(&mut gate, &screen, 0).unwrap();

        // The unasked one before didn't count for this click.
        assert_eq!(fate(gate.barrier_answered()), Some(ClickFate::Ok));
    }

    #[test]
    fn a_clock_that_went_back_never_makes_a_click_unanswered_early() {
        let (mut gate, screen) = open_chest();
        click(&mut gate, &screen, 10_000).unwrap();

        assert_eq!(gate.expire(at(0)), None);
        assert!(gate.is_pending());
    }

    #[test]
    fn the_gate_sends_only_onto_the_screen_it_has_open() {
        let (mut gate, screen) = open_chest();
        gate.closed();

        assert_eq!(click(&mut gate, &screen, 0), Err(MenuRefusal::NoMenu));
        gate.opened(WindowId::new(2));
        // The hook's screen is offered as `now`, but the gate has another open.
        assert_eq!(
            click(&mut gate, &screen, 0),
            Err(MenuRefusal::ScreenChanged)
        );
        assert!(!gate.is_pending());
    }

    #[test]
    fn the_gate_applies_the_click_guard() {
        let (mut gate, screen) = open_chest();
        let moved_on = Screen::new(
            screen.id(),
            StateId::new(2),
            ScreenKind::Generic9x1,
            "Chest",
            [Some(item("diamond", 1))],
            None,
        );

        assert_eq!(
            gate.send(&left(&screen, 0), Some(&moved_on), &[0], at(0)),
            Err(MenuRefusal::ContentChanged)
        );
        assert_eq!(
            gate.send(&left(&screen, 0), None, &[0], at(0)),
            Err(MenuRefusal::NoMenu)
        );
        assert!(!gate.is_pending());
    }

    #[test]
    fn each_opening_is_a_new_screen_even_in_the_same_window() {
        let mut gate = ClickGate::new();

        let first = gate.opened(CHEST);
        let second = gate.opened(CHEST);

        assert_ne!(first, second);
        assert_eq!(first.window(), second.window());
        assert_eq!(gate.open(), Some(second));
        assert_eq!((first.opening(), second.opening()), (1, 2));
    }

    #[test]
    fn closing_names_the_screen_the_hook_saw() {
        let mut gate = ClickGate::new();
        assert_eq!(
            gate.close(ScreenId::new(CHEST, 1)),
            Err(MenuRefusal::NoMenu)
        );
        let first = gate.opened(CHEST);
        let second = gate.opened(CHEST);

        assert_eq!(gate.close(first), Err(MenuRefusal::ScreenChanged));
        assert_eq!(gate.open(), Some(second));
        assert_eq!(gate.close(second), Ok(()));
        assert_eq!(gate.open(), None);
    }

    #[test]
    fn the_inventory_opens_only_when_no_screen_is_open() {
        let mut gate = ClickGate::new();

        let inventory = gate.open_inventory().unwrap();

        assert_eq!(inventory.window(), WindowId::INVENTORY);
        assert_eq!(gate.open(), Some(inventory));
        assert_eq!(gate.open_inventory(), Err(MenuRefusal::ScreenOpen));
        gate.opened(CHEST);
        assert_eq!(gate.open_inventory(), Err(MenuRefusal::ScreenOpen));
    }

    #[test]
    fn a_button_has_no_slot_and_a_fate_like_a_click() {
        let mut gate = ClickGate::new();
        let id = gate.opened(CHEST);
        let table = Screen::new(id, StateId::new(1), ScreenKind::Enchantment, "", [], None);
        let press = MenuAction::Button(ButtonPress::on(&table, 2).unwrap());

        gate.send(&press, Some(&table), &[], at(0)).unwrap();
        // The server changes the item it enchants: not a slot it predicted.
        gate.slot(CHEST, 0);

        assert_eq!(
            gate.barrier_answered(),
            Some(ClickResult {
                screen: id,
                slot: None,
                fate: ClickFate::Ok,
            })
        );
    }

    #[rstest]
    #[case::the_whole_content(|gate: &mut ClickGate| gate.content(CHEST))]
    #[case::the_cursor(|gate: &mut ClickGate| gate.cursor())]
    fn a_correction_of_a_button_a_trade_or_a_name_is_unclear(
        #[case] correction: fn(&mut ClickGate),
    ) {
        // They predict no slot: what the server sends after one is its own
        // picture, which says nothing of a refusal (ADR-0052; on Paper, an
        // anvil's name a plugin took came back with one).
        let mut gate = ClickGate::new();
        let id = gate.opened(CHEST);
        let table = Screen::new(id, StateId::new(1), ScreenKind::Enchantment, "", [], None);
        let press = MenuAction::Button(ButtonPress::on(&table, 2).unwrap());
        gate.send(&press, Some(&table), &[], at(0)).unwrap();

        correction(&mut gate);

        assert_eq!(fate(gate.barrier_answered()), Some(ClickFate::Unclear));
    }

    #[rstest]
    #[case::ok(ClickFate::Ok, "ok")]
    #[case::unclear(ClickFate::Unclear, "unclear")]
    #[case::rejected(ClickFate::Rejected, "rejected")]
    #[case::replaced(ClickFate::Replaced, "replaced")]
    #[case::unanswered(ClickFate::Unanswered, "unanswered")]
    fn each_fate_reads_as_the_reference_names_it(#[case] fate: ClickFate, #[case] text: &str) {
        assert_eq!(fate.as_str(), text);
        assert_eq!(fate.to_string(), text);
        assert!(ClickFate::ALL.contains(&fate));
    }

    // --- What the server sent and the bot couldn't read (ADR-0062) ---

    /// A gate with a screen of `kind` open and something of it lost.
    fn unsure(kind: ScreenKind, lost: Lost) -> (ClickGate, Screen) {
        let (mut gate, screen) = open(kind);
        gate.unreadable(lost);
        (gate, screen)
    }

    /// Makes an action on a screen.
    type Makes = fn(&Screen) -> MenuAction;

    /// One of each kind of action, on a screen that takes it.
    fn every_action() -> Vec<(ScreenKind, Makes)> {
        vec![
            (ScreenKind::Generic9x3, |screen| left(screen, 0)),
            (ScreenKind::Enchantment, |screen| {
                MenuAction::Button(ButtonPress::on(screen, 0).unwrap())
            }),
            (ScreenKind::Merchant, |screen| {
                MenuAction::Trade(TradeChoice::on(screen, 0).unwrap())
            }),
            (ScreenKind::Anvil, |screen| {
                let name =
                    AnvilName::try_from(&ChatMessage::try_from("Farm Sword").unwrap()).unwrap();
                MenuAction::Rename(Rename::on(screen, name).unwrap())
            }),
            (ScreenKind::Generic9x3, |screen| {
                MenuAction::ShiftBatch(Box::new(ShiftBatch::on(screen, 0, None).unwrap()))
            }),
        ]
    }

    /// [`open`], with a trade a merchant offers.
    fn open_for(kind: ScreenKind) -> (ClickGate, Screen) {
        let (gate, screen) = open(kind);
        let offer = TradeOffer::new(item("emerald", 1), None, item("diamond", 1), false);
        (gate, screen.with_offers([offer]))
    }

    #[rstest]
    fn nothing_goes_out_onto_a_screen_something_of_was_lost(
        #[values(Lost::Content, Lost::Opening)] lost: Lost,
    ) {
        for (kind, action) in every_action() {
            let (mut gate, screen) = open_for(kind);
            let action = action(&screen);
            assert_eq!(
                gate.clone().send(&action, Some(&screen), &[], at(0)),
                Ok(()),
                "{action:?} as it was"
            );

            gate.unreadable(lost);

            assert_eq!(
                gate.send(&action, Some(&screen), &[], at(0)),
                Err(MenuRefusal::ScreenUnsure),
                "{action:?}"
            );
            assert!(!gate.is_pending());
            assert_eq!(gate.barrier_answered(), None, "no barrier is counted");
        }
    }

    #[rstest]
    fn a_screen_something_of_was_lost_can_be_closed(
        #[values(Lost::Content, Lost::Opening)] lost: Lost,
    ) {
        let (mut gate, screen) = unsure(ScreenKind::Generic9x3, lost);

        assert_eq!(
            gate.send_close(screen.id(), at(0)),
            Ok(Closing {
                batch_barrier: false
            })
        );
        assert_eq!(gate.open(), None);
    }

    /// What the gate has open after the server's next opening, and what a
    /// click there meets.
    fn click_after(
        gate: &mut ClickGate,
        id: ScreenId,
        kind: ScreenKind,
    ) -> Result<(), MenuRefusal> {
        let screen = Screen::new(
            id,
            StateId::new(9),
            kind,
            "",
            (0..kind.own_slots()).map(|_| Some(item("diamond", 1))),
            None,
        );
        gate.send(&left(&screen, 0), Some(&screen), &[0], at(0))
    }

    /// The user's rule: a new opening ends it, whatever was lost.
    #[rstest]
    fn a_new_opening_makes_it_sure_again(#[values(Lost::Content, Lost::Opening)] lost: Lost) {
        let (mut gate, _) = unsure(ScreenKind::Generic9x3, lost);

        let Opening::Open(id) = gate.server_opened(CHEST) else {
            panic!("no close of the bot's is out");
        };

        assert_eq!(click_after(&mut gate, id, ScreenKind::Generic9x3), Ok(()));
    }

    /// The user's rule: a whole content of the same screen ends it, unless
    /// the opening itself was lost.
    #[rstest]
    #[case::the_content(Lost::Content, Ok(()))]
    #[case::the_opening(Lost::Opening, Err(MenuRefusal::ScreenUnsure))]
    fn its_whole_content_makes_it_sure_again_unless_the_opening_was_lost(
        #[case] lost: Lost,
        #[case] click: Result<(), MenuRefusal>,
    ) {
        let (mut gate, screen) = unsure(ScreenKind::Generic9x3, lost);

        gate.content(CHEST);

        assert_eq!(
            gate.send(&left(&screen, 0), Some(&screen), &[0], at(0)),
            click
        );
    }

    #[rstest]
    #[case::another_windows_content(|gate: &mut ClickGate| gate.content(WindowId::new(2)))]
    #[case::the_inventorys_content(|gate: &mut ClickGate| gate.content(WindowId::INVENTORY))]
    #[case::a_slot(|gate: &mut ClickGate| gate.slot(CHEST, 0))]
    #[case::the_cursor(|gate: &mut ClickGate| gate.cursor())]
    #[case::a_barriers_reply(|gate: &mut ClickGate| { gate.barrier_answered(); })]
    #[case::time(|gate: &mut ClickGate| { gate.expire(at(600_000)); })]
    fn nothing_less_makes_it_sure_again(#[case] came: fn(&mut ClickGate)) {
        let (mut gate, screen) = unsure(ScreenKind::Generic9x3, Lost::Content);

        came(&mut gate);

        assert_eq!(
            gate.send(&left(&screen, 0), Some(&screen), &[0], at(0)),
            Err(MenuRefusal::ScreenUnsure)
        );
    }

    /// Whichever came first: a lost opening counts for more than a lost
    /// content.
    #[rstest]
    #[case::before([Lost::Opening, Lost::Content])]
    #[case::after([Lost::Content, Lost::Opening])]
    fn a_lost_opening_outweighs_a_lost_content(#[case] lost: [Lost; 2]) {
        let (mut gate, screen) = open(ScreenKind::Generic9x3);
        for lost in lost {
            gate.unreadable(lost);
        }

        gate.content(CHEST);

        assert_eq!(
            gate.send(&left(&screen, 0), Some(&screen), &[0], at(0)),
            Err(MenuRefusal::ScreenUnsure)
        );
    }

    /// The bot's own inventory is a screen too, and opening it brings
    /// nothing from the server: what was lost before is lost there as well.
    #[rstest]
    #[case::the_content(Lost::Content, Ok(()))]
    #[case::the_opening(Lost::Opening, Err(MenuRefusal::ScreenUnsure))]
    fn the_bots_own_inventory_is_unsure_until_its_whole_content_comes(
        #[case] lost: Lost,
        #[case] after_its_content: Result<(), MenuRefusal>,
    ) {
        let mut gate = ClickGate::new();
        gate.unreadable(lost);
        let id = gate.open_inventory().unwrap();
        assert_eq!(
            click_after(&mut gate, id, ScreenKind::Inventory),
            Err(MenuRefusal::ScreenUnsure)
        );

        gate.content(WindowId::INVENTORY);

        assert_eq!(
            click_after(&mut gate, id, ScreenKind::Inventory),
            after_its_content
        );
    }

    /// With no screen open, the inventory is the one its content is of.
    #[test]
    fn the_inventorys_whole_content_counts_while_no_screen_is_open() {
        let mut gate = ClickGate::new();
        gate.unreadable(Lost::Content);
        gate.content(WindowId::INVENTORY);

        let id = gate.open_inventory().unwrap();

        assert_eq!(click_after(&mut gate, id, ScreenKind::Inventory), Ok(()));
    }

    /// A screen that ends isn't a new opening: the bot still doesn't know
    /// what the server has.
    #[rstest]
    fn the_end_of_the_screen_makes_nothing_sure_again(
        #[values(Lost::Content, Lost::Opening)] lost: Lost,
    ) {
        let (mut gate, _) = unsure(ScreenKind::Generic9x3, lost);
        gate.closed();

        let id = gate.open_inventory().unwrap();

        assert_eq!(
            click_after(&mut gate, id, ScreenKind::Inventory),
            Err(MenuRefusal::ScreenUnsure)
        );
    }

    /// An opening before the reply to the bot's own close isn't taken as
    /// open (P17.19), so it makes nothing sure.
    #[test]
    fn a_screen_closed_too_makes_nothing_sure_again() {
        let (mut gate, screen) = unsure(ScreenKind::Generic9x3, Lost::Content);
        let _ = gate.send_close(screen.id(), at(0)).unwrap();

        assert_eq!(gate.server_opened(CHEST), Opening::CloseToo(CHEST));

        let id = gate.open_inventory().unwrap();
        assert_eq!(
            click_after(&mut gate, id, ScreenKind::Inventory),
            Err(MenuRefusal::ScreenUnsure)
        );
    }

    /// Something the bot couldn't read came before the answer: it can't
    /// say what became of the click, so it says neither yes nor no.
    #[rstest]
    #[case::alone(|_: &mut ClickGate| {}, ClickFate::Unclear)]
    #[case::with_a_correction(|gate: &mut ClickGate| gate.content(CHEST), ClickFate::Unclear)]
    #[case::and_the_screen_ended(|gate: &mut ClickGate| gate.closed(), ClickFate::Replaced)]
    fn a_click_something_was_lost_before_the_answer_of_is_unclear(
        #[values(Lost::Content, Lost::Opening)] lost: Lost,
        #[values(true, false)] lost_first: bool,
        #[case] also: fn(&mut ClickGate),
        #[case] became: ClickFate,
    ) {
        let (mut gate, screen) = open_chest();
        click(&mut gate, &screen, 0).unwrap();

        if lost_first {
            gate.unreadable(lost);
            also(&mut gate);
        } else {
            also(&mut gate);
            gate.unreadable(lost);
        }

        assert_eq!(fate(gate.barrier_answered()), Some(became));
    }

    #[test]
    fn what_is_lost_after_the_answer_belongs_to_no_click() {
        let (mut gate, screen) = open_chest();
        click(&mut gate, &screen, 0).unwrap();

        let answered = gate.barrier_answered();
        gate.unreadable(Lost::Content);

        assert_eq!(fate(answered), Some(ClickFate::Ok));
    }

    /// The other reasons say more, so they come first.
    #[test]
    fn a_screen_thats_gone_and_a_click_that_waits_are_told_first() {
        let (mut gate, screen) = open_chest();
        click(&mut gate, &screen, 0).unwrap();
        gate.unreadable(Lost::Content);
        let pending = click(&mut gate, &screen, 1);
        gate.expire(at(5000)).unwrap();
        let unanswered = click(&mut gate, &screen, 5001);
        gate.closed();
        let gone = click(&mut gate, &screen, 5002);

        assert_eq!(pending, Err(MenuRefusal::ClickPending));
        assert_eq!(unanswered, Err(MenuRefusal::Unanswered));
        assert_eq!(gone, Err(MenuRefusal::NoMenu));
    }

    /// A batch spread over ticks still owes its barrier: fleet-mc ends it
    /// as at any other end, and its fate is unclear.
    #[test]
    fn a_batch_still_counts_its_barrier_after_something_was_lost() {
        let (mut gate, screen) = open_sell_chest(3);
        gate.send(&batch(&screen, Some(1)), Some(&screen), &[], at(0))
            .unwrap();

        gate.unreadable(Lost::Content);

        assert!(gate.end_batch(at(50), true));
        assert_eq!(fate(gate.barrier_answered()), Some(ClickFate::Unclear));
    }

    // --- A batch of shift-clicks (Plan.md P17.25; ADR-0058, S1 to S5) ---

    /// What the bot's own close sends when no batch's barrier is owed.
    const NO_BATCH: Closing = Closing {
        batch_barrier: false,
    };

    /// Where the bot's own slots start in a chest of three rows.
    const CHEST_PLAYER: u16 = 27;

    /// A gate with a chest of three rows open, and the chest as the hook
    /// sees it: `stacks` stacks of slime blocks in the bot's first slots.
    fn open_sell_chest(stacks: u16) -> (ClickGate, Screen) {
        let mut gate = ClickGate::new();
        let id = gate.opened(CHEST);
        let screen = sell_chest(id, stacks);
        (gate, screen)
    }

    fn sell_chest(id: ScreenId, stacks: u16) -> Screen {
        let items = (0..63).map(|slot| {
            (CHEST_PLAYER..CHEST_PLAYER + stacks)
                .contains(&slot)
                .then(|| item("slime_block", 64))
        });
        Screen::new(
            id,
            StateId::new(1),
            ScreenKind::Generic9x3,
            "Sell",
            items,
            None,
        )
    }

    /// A batch from the bot's first slot of `screen`, `per_tick` moves a
    /// tick or all at once.
    fn batch(screen: &Screen, per_tick: Option<i64>) -> MenuAction {
        let per_tick = per_tick.map(|n| PerTick::try_from(n).unwrap());
        MenuAction::ShiftBatch(Box::new(
            ShiftBatch::on(screen, CHEST_PLAYER, per_tick).unwrap(),
        ))
    }

    /// A batch that goes out in one group is let out with its barrier
    /// counted, as a click is: no call is left that could leave the moves
    /// without it (ADR-0058, S3).
    #[rstest]
    #[case::all_at_once(None)]
    #[case::as_many_a_tick_as_it_has(Some(3))]
    #[case::more_a_tick_than_it_has(Some(10))]
    fn a_batch_of_one_group_is_let_out_with_its_barrier_counted(#[case] per_tick: Option<i64>) {
        let (mut gate, screen) = open_sell_chest(3);

        gate.send(&batch(&screen, per_tick), Some(&screen), &[], at(0))
            .unwrap();

        assert!(!gate.owes_batch_barrier());
        assert!(!gate.end_batch(at(0), true), "its barrier is counted");
        assert_eq!(
            gate.barrier_answered(),
            Some(ClickResult {
                screen: screen.id(),
                slot: Some(CHEST_PLAYER),
                fate: ClickFate::Ok,
            })
        );
    }

    /// One sent unsure, as one whose move compared an item past its limit
    /// is, and one whose wait for an answer ends.
    #[test]
    fn a_batch_of_one_group_is_unsure_and_unanswered_as_a_click_is() {
        let (mut gate, screen) = open_sell_chest(3);
        gate.send_unsure(&batch(&screen, None), Some(&screen), &[], at(0))
            .unwrap();
        gate.slot(CHEST, 5);
        assert_eq!(fate(gate.barrier_answered()), Some(ClickFate::Unclear));

        gate.send(&batch(&screen, None), Some(&screen), &[], at(100))
            .unwrap();
        assert_eq!(gate.expire(at(5_099)), None);
        assert_eq!(fate(gate.expire(at(5_100))), Some(ClickFate::Unanswered));
    }

    #[test]
    fn a_batch_is_one_pending_action_whose_barrier_counts_when_it_goes_out() {
        let (mut gate, screen) = open_sell_chest(36);

        assert_eq!(
            gate.send(&batch(&screen, Some(10)), Some(&screen), &[], at(0)),
            Ok(())
        );
        assert!(gate.is_pending());
        assert!(gate.owes_batch_barrier());
        // Its moves go out over ticks; no other action goes out meanwhile,
        // and a reply nobody asked for answers nothing.
        assert_eq!(
            click(&mut gate, &screen, 50),
            Err(MenuRefusal::ClickPending)
        );
        assert_eq!(gate.barrier_answered(), None, "no barrier is out yet");
        assert!(gate.is_pending());
        assert!(gate.end_batch(at(200), true));
        assert!(!gate.owes_batch_barrier());
        assert!(!gate.end_batch(at(200), true), "one barrier a batch");

        assert_eq!(
            gate.barrier_answered(),
            Some(ClickResult {
                screen: screen.id(),
                slot: Some(CHEST_PLAYER),
                fate: ClickFate::Ok,
            })
        );
        assert!(!gate.is_pending());
    }

    #[rstest]
    #[case::a_slot_no_move_touched(|gate: &mut ClickGate| gate.slot(CHEST, 5))]
    #[case::a_bots_slot_it_didnt_move(|gate: &mut ClickGate| gate.slot(CHEST, 62))]
    #[case::the_content(|gate: &mut ClickGate| gate.content(CHEST))]
    #[case::the_cursor(ClickGate::cursor)]
    fn any_correction_of_its_window_before_the_reply_is_a_correction_of_the_batch(
        #[case] correction: fn(&mut ClickGate),
    ) {
        for between_groups in [true, false] {
            let (mut gate, screen) = open_sell_chest(3);
            gate.send(&batch(&screen, Some(1)), Some(&screen), &[], at(0))
                .unwrap();
            if between_groups {
                correction(&mut gate);
            }
            assert!(gate.end_batch(at(100), true));
            if !between_groups {
                correction(&mut gate);
            }

            assert_eq!(
                fate(gate.barrier_answered()),
                Some(ClickFate::Rejected),
                "{between_groups}"
            );
        }
    }

    #[test]
    fn another_windows_correction_isnt_the_batchs() {
        let (mut gate, screen) = open_sell_chest(3);
        gate.send(&batch(&screen, None), Some(&screen), &[], at(0))
            .unwrap();

        gate.slot(WindowId::INVENTORY, 9);
        gate.content(WindowId::new(2));

        assert_eq!(fate(gate.barrier_answered()), Some(ClickFate::Ok));
    }

    #[rstest]
    #[case::corrected(true, ClickFate::Unclear)]
    #[case::not_corrected(false, ClickFate::Ok)]
    fn a_batch_with_a_move_it_wasnt_sure_of_reads_unclear_when_corrected(
        #[case] corrected: bool,
        #[case] read: ClickFate,
    ) {
        let (mut gate, screen) = open_sell_chest(3);
        gate.send(&batch(&screen, Some(1)), Some(&screen), &[], at(0))
            .unwrap();
        if corrected {
            gate.content(CHEST);
        }

        assert!(gate.end_batch(at(100), false));

        assert_eq!(fate(gate.barrier_answered()), Some(read));
    }

    #[test]
    fn unanswered_is_counted_from_the_batchs_barrier_not_its_first_group() {
        let (mut gate, screen) = open_sell_chest(36);
        gate.send(&batch(&screen, Some(1)), Some(&screen), &[], at(0))
            .unwrap();

        // 36 groups, the first at once and one a tick after it: 1.75 s
        // before the barrier goes out.
        assert_eq!(gate.expire(at(5_000)), None, "no barrier is out yet");
        assert!(gate.end_batch(at(1_750), true));
        assert_eq!(gate.expire(at(6_749)), None);

        assert_eq!(fate(gate.expire(at(6_750))), Some(ClickFate::Unanswered));
        assert_eq!(
            click(&mut gate, &screen, 6_900),
            Err(MenuRefusal::Unanswered)
        );
    }

    #[test]
    fn the_bots_own_close_mid_batch_sends_the_batchs_barrier_first() {
        let (mut gate, screen) = open_sell_chest(36);
        gate.send(&batch(&screen, Some(10)), Some(&screen), &[], at(0))
            .unwrap();

        assert_eq!(
            gate.send_close(screen.id(), at(0)),
            Ok(Closing {
                batch_barrier: true
            })
        );
        assert!(
            !gate.end_batch(at(60), true),
            "its barrier went out before the close"
        );

        // The replies in the order the barriers went out: the batch's, then
        // the close's.
        assert_eq!(
            gate.barrier_answered(),
            Some(ClickResult {
                screen: screen.id(),
                slot: Some(CHEST_PLAYER),
                fate: ClickFate::Replaced,
            })
        );
        assert!(gate.closing());
        assert_eq!(gate.barrier_answered(), None);
        assert!(!gate.closing());
    }

    #[test]
    fn a_batch_whose_barrier_went_out_is_closed_as_a_click_is() {
        let (mut gate, screen) = open_sell_chest(3);
        gate.send(&batch(&screen, None), Some(&screen), &[], at(0))
            .unwrap();

        assert_eq!(gate.send_close(screen.id(), at(0)), Ok(NO_BATCH));
        assert_eq!(fate(gate.barrier_answered()), Some(ClickFate::Replaced));
        assert_eq!(gate.barrier_answered(), None, "the close's reply");
    }

    #[rstest]
    #[case::the_server_closed_it(|gate: &mut ClickGate| gate.closed())]
    #[case::another_screen_opened(|gate: &mut ClickGate| { let _ = gate.server_opened(WindowId::new(2)); })]
    #[case::the_same_window_opened_again(|gate: &mut ClickGate| { gate.opened(CHEST); })]
    fn a_screen_that_ends_mid_batch_replaces_it_and_its_barrier_still_goes_out(
        #[case] ends: fn(&mut ClickGate),
    ) {
        let (mut gate, screen) = open_sell_chest(36);
        gate.send(&batch(&screen, Some(10)), Some(&screen), &[], at(0))
            .unwrap();

        ends(&mut gate);

        assert!(gate.is_pending());
        assert!(gate.end_batch(at(50), true));
        assert_eq!(fate(gate.barrier_answered()), Some(ClickFate::Replaced));
    }

    #[test]
    fn only_a_batch_waits_for_its_barrier() {
        let (mut gate, screen) = open_chest();

        assert!(!gate.end_batch(at(0), true), "nothing is pending");
        click(&mut gate, &screen, 0).unwrap();
        assert!(
            !gate.end_batch(at(0), true),
            "a click's barrier went out with it"
        );
        assert_eq!(fate(gate.barrier_answered()), Some(ClickFate::Ok));
    }

    /// No screen a batch is offered on is open while a close of the bot's
    /// is unanswered; the gate refuses one all the same, so a batch's
    /// barrier is never owed while a close's barrier is out (ADR-0058, S5).
    #[test]
    fn a_batch_isnt_let_out_while_a_close_of_the_bots_is_out() {
        let mut gate = closed_by_the_bot();
        let id = gate.open_inventory().unwrap();
        let screen = sell_chest(id, 3);

        assert_eq!(
            gate.send(&batch(&screen, None), Some(&screen), &[], at(0)),
            Err(MenuRefusal::ScreenChanged)
        );
        assert!(!gate.is_pending());
    }

    // --- The bot's own close, and a screen that opens before its reply
    // (Plan.md P17.19; ADR-0036, R1) ---

    /// A second window, a screen's that a command or a plugin opens.
    const OTHER: WindowId = WindowId::new(2);

    /// A gate whose chest the bot closed: its close and the barrier behind
    /// it are sent, and no reply came yet.
    fn closed_by_the_bot() -> ClickGate {
        let (mut gate, screen) = open_chest();
        assert_eq!(gate.send_close(screen.id(), at(0)), Ok(NO_BATCH));
        gate
    }

    /// The bot's own inventory as the hook sees it: a diamond in slot 0.
    fn inventory(id: ScreenId) -> Screen {
        Screen::new(
            id,
            StateId::new(1),
            ScreenKind::Inventory,
            "",
            [Some(item("diamond", 1))],
            None,
        )
    }

    #[test]
    fn a_screen_that_opens_before_the_reply_to_the_bots_close_is_never_open() {
        let mut gate = closed_by_the_bot();

        let opening = gate.server_opened(OTHER);

        assert_eq!(opening, Opening::CloseToo(OTHER));
        assert_eq!(gate.open(), None);
        assert!(gate.closing(), "the close it sends too has a barrier");
    }

    #[test]
    fn a_screen_that_opens_after_the_reply_to_the_bots_close_is_open() {
        let mut gate = closed_by_the_bot();
        assert!(gate.closing());

        // The close's reply: no action's, so no fate.
        assert_eq!(gate.barrier_answered(), None);
        let opening = gate.server_opened(OTHER);

        assert!(!gate.closing());
        let Opening::Open(id) = opening else {
            panic!("not open: {opening:?}");
        };
        assert_eq!(id.window(), OTHER);
        assert_eq!(gate.open(), Some(id));
    }

    #[test]
    fn the_time_lasts_until_the_closes_reply_however_late_it_comes() {
        let mut gate = closed_by_the_bot();

        // Long past a click's wait: the server may still read the close.
        assert_eq!(gate.expire(at(600_000)), None);
        assert!(gate.closing());
        assert_eq!(gate.server_opened(OTHER), Opening::CloseToo(OTHER));
        // The late replies: the close's, then the one closed too.
        assert_eq!(gate.barrier_answered(), None);
        assert_eq!(gate.barrier_answered(), None);

        assert!(!gate.closing());
        assert!(matches!(gate.server_opened(OTHER), Opening::Open(_)));
    }

    #[test]
    fn a_screen_closed_too_has_a_barrier_of_its_own_and_its_reply_ends_the_time() {
        let mut gate = closed_by_the_bot();
        assert_eq!(gate.server_opened(OTHER), Opening::CloseToo(OTHER));

        // The first close's reply: the second close is still out.
        assert_eq!(gate.barrier_answered(), None);
        assert!(gate.closing());
        // Another screen before its reply: closed too, a third barrier.
        assert_eq!(gate.server_opened(CHEST), Opening::CloseToo(CHEST));
        assert_eq!(gate.barrier_answered(), None);
        assert!(gate.closing());
        assert_eq!(gate.barrier_answered(), None);
        assert!(!gate.closing());

        // Then a screen is open, and its click's own reply decides it:
        // every barrier before it was counted out and answered.
        let Opening::Open(id) = gate.server_opened(OTHER) else {
            panic!("not open");
        };
        let screen = Screen::new(
            id,
            StateId::new(1),
            ScreenKind::Generic9x1,
            "Chest",
            [Some(item("diamond", 1))],
            None,
        );
        click(&mut gate, &screen, 0).unwrap();
        assert_eq!(fate(gate.barrier_answered()), Some(ClickFate::Ok));
    }

    #[test]
    fn an_action_pending_before_the_bots_close_is_replaced_and_the_closes_reply_answers_nothing() {
        let (mut gate, screen) = open_chest();
        click(&mut gate, &screen, 0).unwrap();

        assert_eq!(gate.send_close(screen.id(), at(0)), Ok(NO_BATCH));

        assert_eq!(gate.open(), None);
        assert_eq!(fate(gate.barrier_answered()), Some(ClickFate::Replaced));
        assert!(gate.closing());
        assert_eq!(gate.barrier_answered(), None);
        assert!(!gate.closing());
    }

    #[test]
    fn an_action_pending_when_a_screen_is_closed_too_is_replaced() {
        let mut gate = closed_by_the_bot();
        // The bot opens its inventory and clicks in it while its close is out.
        let id = gate.open_inventory().unwrap();
        click(&mut gate, &inventory(id), 0).unwrap();

        assert_eq!(gate.server_opened(OTHER), Opening::CloseToo(OTHER));

        assert_eq!(gate.open(), None, "the inventory went with it");
        assert_eq!(gate.barrier_answered(), None, "the first close's reply");
        assert_eq!(fate(gate.barrier_answered()), Some(ClickFate::Replaced));
        assert_eq!(gate.barrier_answered(), None, "the second close's reply");
        assert!(!gate.closing());
    }

    #[test]
    fn two_closes_in_a_row_hold_the_time_until_the_second_ones_reply() {
        let mut gate = closed_by_the_bot();
        let inventory = gate.open_inventory().unwrap();

        assert_eq!(gate.send_close(inventory, at(0)), Ok(NO_BATCH));

        assert_eq!(gate.barrier_answered(), None);
        assert!(gate.closing(), "the second close is still out");
        assert_eq!(gate.server_opened(OTHER), Opening::CloseToo(OTHER));
        assert_eq!(gate.barrier_answered(), None);
        assert_eq!(gate.barrier_answered(), None);
        assert!(!gate.closing());
    }

    /// A server's close handler closes whatever is open, whichever window
    /// the close names: a close of the bot's own inventory can close a
    /// screen the server opened just before it read it.
    #[test]
    fn a_close_of_the_bots_own_inventory_holds_the_time_too() {
        let mut gate = ClickGate::new();
        let inventory = gate.open_inventory().unwrap();

        assert_eq!(gate.send_close(inventory, at(0)), Ok(NO_BATCH));

        assert!(gate.closing());
        assert_eq!(gate.server_opened(CHEST), Opening::CloseToo(CHEST));
    }

    #[test]
    fn a_close_out_refuses_nothing_by_itself_and_never_ends_in_a_fate() {
        let mut gate = closed_by_the_bot();

        assert_eq!(gate.expire(at(600_000)), None);
        let id = gate.open_inventory().unwrap();
        assert_eq!(click(&mut gate, &inventory(id), 600_000), Ok(()));
        assert_eq!(gate.barrier_answered(), None, "the close's reply");
        assert_eq!(
            fate(gate.barrier_answered()),
            Some(ClickFate::Ok),
            "the click's own reply"
        );
        assert_eq!(gate.send_close(id, at(0)), Ok(NO_BATCH));
        assert_eq!(gate.send_close(id, at(0)), Err(MenuRefusal::NoMenu));
    }

    #[test]
    fn the_time_lasts_through_the_end_of_a_screen_and_ends_with_the_session() {
        let mut gate = closed_by_the_bot();

        // The server's own close, a death or a world change ends a screen,
        // not a close on its way.
        gate.closed();

        assert!(gate.closing());
        assert_eq!(gate.server_opened(OTHER), Opening::CloseToo(OTHER));
        // The next session's gate has nothing out.
        let mut next = ClickGate::new();
        assert!(!next.closing());
        assert!(matches!(next.server_opened(OTHER), Opening::Open(_)));
    }

    /// What the bot sends, for the property below.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Up {
        Close,
        Barrier,
        /// A click on `window`, the click sent `n`th.
        Click(WindowId, usize),
        /// A move of a batch on `window`, the action sent `n`th.
        Move(WindowId, usize),
    }

    /// What the server sends, for the property below.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Down {
        Open(WindowId),
        Close,
        Reply,
    }

    /// One thing that happens on either side of a connection: the server
    /// reads the bot's packets in the order they came, and opens or closes
    /// a screen whenever it likes, as a command it read ahead of them or a
    /// plugin does.
    #[derive(Debug, Clone, Copy)]
    enum Race {
        ServerOpens,
        ServerCloses,
        ServerReads,
        BotReads,
        BotCloses,
        BotOpensInventory,
        BotClicks,
        /// The bot lets a batch out: three moves, all at once or one a
        /// tick.
        BotBatches {
            paced: bool,
        },
        /// The bot's game tick: a paced batch's next move, or its end.
        BotTicks,
        Wait(u64),
    }

    fn any_race() -> impl Strategy<Value = Race> {
        prop_oneof![
            Just(Race::ServerOpens),
            Just(Race::ServerCloses),
            Just(Race::ServerReads),
            Just(Race::ServerReads),
            Just(Race::BotReads),
            Just(Race::BotReads),
            Just(Race::BotCloses),
            Just(Race::BotOpensInventory),
            Just(Race::BotClicks),
            any::<bool>().prop_map(|paced| Race::BotBatches { paced }),
            Just(Race::BotTicks),
            Just(Race::BotTicks),
            (0_u64..3000).prop_map(Race::Wait),
        ]
    }

    /// A bot's gate and the server at the other end.
    #[derive(Default)]
    struct Connection {
        gate: ClickGate,
        ms: u64,
        /// The window the server has open; with none, the player's own
        /// inventory takes its clicks.
        server: Option<WindowId>,
        windows: i32,
        up: std::collections::VecDeque<Up>,
        down: std::collections::VecDeque<Down>,
        /// Each click sent: whether the server took it on its window; a
        /// batch's, whether it took every move on its window.
        landed: Vec<Option<bool>>,
        fates: Vec<ClickResult>,
        /// A paced batch going out: its screen, which action it is, and how
        /// many moves it has left.
        batch: Option<(ScreenId, usize, u8)>,
    }

    impl Connection {
        fn record(&mut self, result: Option<ClickResult>) {
            self.fates.extend(result);
        }

        fn step(&mut self, race: Race) {
            match race {
                Race::ServerOpens => {
                    self.windows += 1;
                    let window = WindowId::new(self.windows);
                    self.server = Some(window);
                    self.down.push_back(Down::Open(window));
                }
                Race::ServerCloses => {
                    if self.server.take().is_some() {
                        self.down.push_back(Down::Close);
                    }
                }
                Race::ServerReads => match self.up.pop_front() {
                    // Whichever window the close names (vanilla 26.4.1).
                    Some(Up::Close) => self.server = None,
                    Some(Up::Barrier) => self.down.push_back(Down::Reply),
                    // A click for another window is dropped without a word.
                    Some(Up::Click(window, n)) => {
                        self.landed[n] = Some(self.server.unwrap_or(WindowId::INVENTORY) == window);
                    }
                    Some(Up::Move(window, n)) => {
                        let here = self.server.unwrap_or(WindowId::INVENTORY) == window;
                        self.landed[n] = Some(self.landed[n].unwrap_or(true) && here);
                    }
                    None => {}
                },
                Race::BotReads => match self.down.pop_front() {
                    Some(Down::Open(window)) => {
                        if let Opening::CloseToo(window) = self.gate.server_opened(window) {
                            assert_ne!(window, WindowId::INVENTORY);
                            self.up.extend([Up::Close, Up::Barrier]);
                        }
                        // fleet-mc ends a batch whose screen ended at once.
                        self.end_batch();
                    }
                    Some(Down::Close) => {
                        self.gate.closed();
                        self.end_batch();
                    }
                    Some(Down::Reply) => {
                        let result = self.gate.barrier_answered();
                        self.record(result);
                    }
                    None => {}
                },
                Race::BotCloses => {
                    if let Some(open) = self.gate.open()
                        && let Ok(closing) = self.gate.send_close(open, at(self.ms))
                    {
                        if closing.batch_barrier {
                            self.up.push_back(Up::Barrier);
                        }
                        self.batch = None;
                        self.up.extend([Up::Close, Up::Barrier]);
                    }
                }
                Race::BotBatches { paced } => self.bot_batches(paced),
                Race::BotTicks => self.bot_ticks(),
                Race::BotOpensInventory => {
                    let _ = self.gate.open_inventory();
                }
                Race::BotClicks => {
                    if let Some(open) = self.gate.open() {
                        let screen = Screen::new(
                            open,
                            StateId::new(0),
                            ScreenKind::Generic9x1,
                            "",
                            [Some(item("diamond", 1))],
                            None,
                        );
                        if click(&mut self.gate, &screen, self.ms).is_ok() {
                            self.up
                                .extend([Up::Click(open.window(), self.landed.len()), Up::Barrier]);
                            self.landed.push(None);
                        }
                    }
                }
                Race::Wait(ms) => {
                    self.ms += ms;
                    let result = self.gate.expire(at(self.ms));
                    self.record(result);
                }
            }
        }

        /// The bot lets a batch of three moves out on the screen it has
        /// open, as fleet-mc does: all at once with its barrier, or the
        /// first now and the others kept for the ticks to come.
        fn bot_batches(&mut self, paced: bool) {
            let Some(open) = self.gate.open() else {
                return;
            };
            let screen = sell_chest(open, 3);
            let action = batch(&screen, paced.then_some(1));
            if self
                .gate
                .send(&action, Some(&screen), &[], at(self.ms))
                .is_err()
            {
                return;
            }
            let n = self.landed.len();
            self.landed.push(None);
            assert_eq!(self.gate.owes_batch_barrier(), paced);
            if paced {
                self.up.push_back(Up::Move(open.window(), n));
                self.batch = Some((open, n, 2));
            } else {
                self.up.extend([Up::Move(open.window(), n); 3]);
                self.up.push_back(Up::Barrier);
            }
        }

        /// A game tick of the bot's: a paced batch's next move, and its end
        /// after its last move or once its screen is no longer open.
        fn bot_ticks(&mut self) {
            let Some((screen, n, left)) = self.batch else {
                return;
            };
            if self.gate.open() == Some(screen) {
                self.up.push_back(Up::Move(screen.window(), n));
                self.batch = Some((screen, n, left - 1));
                if left > 1 {
                    return;
                }
            }
            self.end_batch();
        }

        /// A paced batch ends: its barrier goes out, which the gate counts
        /// now.
        fn end_batch(&mut self) {
            assert_eq!(self.gate.owes_batch_barrier(), self.batch.is_some());
            if self.batch.take().is_some() {
                assert!(self.gate.end_batch(at(self.ms), true));
                self.up.push_back(Up::Barrier);
            }
        }

        /// Everything on its way arrives, both ways, a batch's moves too.
        fn settle(&mut self) {
            while self.batch.is_some() || !self.up.is_empty() || !self.down.is_empty() {
                self.step(Race::BotTicks);
                self.step(Race::ServerReads);
                self.step(Race::BotReads);
            }
            self.step(Race::Wait(5000));
        }
    }

    proptest! {
        /// Whenever the server opens a screen, before the bot's close or
        /// after it, and whatever it reads of the bot's in between: once
        /// everything has arrived, the bot has open what the server has
        /// open (its own inventory being nothing to the server), and a
        /// click that came back `ok` was taken on the window it was meant
        /// for.
        #[test]
        fn once_everything_arrived_the_bot_has_open_what_the_server_has(
            races in proptest::collection::vec(any_race(), 1..80),
        ) {
            let mut connection = Connection::default();
            for race in races {
                connection.step(race);
            }
            connection.settle();

            let bots = connection
                .gate
                .open()
                .map(ScreenId::window)
                .filter(|window| *window != WindowId::INVENTORY);
            prop_assert_eq!(bots, connection.server);
            prop_assert!(!connection.gate.closing());
            prop_assert_eq!(connection.fates.len(), connection.landed.len());
            for (result, landed) in connection.fates.iter().zip(&connection.landed) {
                if result.fate == ClickFate::Ok {
                    prop_assert_eq!(*landed, Some(true), "{:?}", connection.fates);
                }
            }
        }
    }

    // --- What the bot says outside its screens (P18.36) ---

    #[rstest]
    #[case::a_slot(Word::Slot, Word::Line)]
    #[case::a_line(Word::Line, Word::Slot)]
    #[case::an_item(Word::HeldItem, Word::Slot)]
    fn a_word_is_read_at_the_reply_to_a_barrier_behind_it(#[case] word: Word, #[case] other: Word) {
        let mut gate = ClickGate::new();
        assert!(!gate.is_unread(word), "nothing was said yet");

        gate.said(word);
        let before = gate.is_unread(word);
        let asked = gate.ask();
        let waiting = gate.is_unread(word);
        let answer = gate.barrier_answered();

        assert!(before && asked && waiting);
        assert_eq!(answer, None, "it's no click's answer");
        assert!(!gate.is_unread(word));
        assert!(!gate.is_unread(other), "the other one was never said");
    }

    /// The reply to what went out before it says nothing of it.
    #[test]
    fn a_reply_to_a_barrier_before_a_word_leaves_it_unread() {
        let (mut gate, screen) = open_chest();
        let _ = gate.send_close(screen.id(), at(0)).unwrap();
        gate.said(Word::Slot);
        assert!(gate.ask());

        gate.barrier_answered();
        let after_the_closes = (gate.closing(), gate.is_unread(Word::Slot));
        gate.barrier_answered();

        assert_eq!(after_the_closes, (false, true));
        assert!(!gate.is_unread(Word::Slot));
    }

    /// Any barrier behind it does: a click's and a close's too.
    #[test]
    fn the_barrier_of_a_click_or_a_close_behind_a_word_says_that_its_read() {
        let (mut gate, screen) = open_chest();

        gate.said(Word::Slot);
        click(&mut gate, &screen, 0).unwrap();
        gate.barrier_answered();
        let behind_a_click = gate.is_unread(Word::Slot);
        gate.said(Word::Slot);
        let said_again = gate.is_unread(Word::Slot);
        let _ = gate.send_close(screen.id(), at(10)).unwrap();
        gate.barrier_answered();

        assert!(!behind_a_click);
        assert!(said_again);
        assert!(!gate.is_unread(Word::Slot));
    }

    /// A question of its own changes no click's fate and no close's wait.
    #[test]
    fn a_clicks_fate_and_a_closes_wait_keep_their_own_replies() {
        let (mut gate, screen) = open_chest();
        click(&mut gate, &screen, 0).unwrap();
        gate.said(Word::Slot);
        assert!(gate.ask());
        let _ = gate.send_close(screen.id(), at(10)).unwrap();

        let clicks = fate(gate.barrier_answered());
        let own = (fate(gate.barrier_answered()), gate.closing());
        let closes = (fate(gate.barrier_answered()), gate.closing());

        assert_eq!(clicks, Some(ClickFate::Replaced));
        assert_eq!(own, (None, true));
        assert_eq!(closes, (None, false));
    }

    /// No barrier goes out between a batch's groups: the batch's own, which
    /// is still to come, is behind the word too.
    #[test]
    fn while_a_batchs_barrier_is_owed_no_other_is_counted_and_the_batchs_answers() {
        let (mut gate, screen) = open_sell_chest(2);
        gate.send(&batch(&screen, Some(1)), Some(&screen), &[], at(0))
            .unwrap();
        assert!(gate.owes_batch_barrier());

        gate.said(Word::Slot);
        let asked = gate.ask();
        assert!(gate.end_batch(at(100), true));
        let waiting = gate.is_unread(Word::Slot);
        gate.barrier_answered();

        assert!(!asked);
        assert!(waiting);
        assert!(!gate.is_unread(Word::Slot));
    }

    /// A reply that never came (Plan.md P18.37) leaves every later one a
    /// barrier behind. One more question makes up for it.
    #[test]
    fn a_lost_reply_costs_one_more_question() {
        let (mut gate, screen) = open_chest();
        let _ = gate.send_close(screen.id(), at(0)).unwrap();
        gate.said(Word::Slot);
        assert!(gate.ask());

        // The close's reply was lost: this one is the question's.
        gate.barrier_answered();
        let after_one = gate.is_unread(Word::Slot);
        assert!(gate.ask());
        gate.barrier_answered();

        assert!(after_one);
        assert!(!gate.is_unread(Word::Slot));
    }

    /// A server that configures the bot anew: whatever was said before is over.
    #[test]
    fn nothing_said_before_a_game_is_unread_in_it() {
        let mut gate = ClickGate::new();
        gate.said(Word::Slot);
        gate.said(Word::Line);
        gate.said(Word::HeldItem);
        let words = [Word::Slot, Word::Line, Word::HeldItem];
        let before = words.map(|word| gate.is_unread(word));

        assert_eq!(gate.starts_anew(), None);

        assert_eq!(before, [true; 3]);
        assert_eq!(words.map(|word| gate.is_unread(word)), [false; 3]);
    }

    // --- Another game (P18.36, P18.37) ---

    /// Whatever the last game never answered: in the next one the first reply
    /// is the first question's, and a click reads its fate at its own.
    #[test]
    fn what_the_last_game_never_answered_costs_the_next_one_nothing() {
        let (mut gate, screen) = open_chest();
        let _ = gate.send_close(screen.id(), at(0)).unwrap();
        gate.said(Word::Slot);
        for _ in 0..3 {
            assert!(gate.ask());
        }
        gate.closed();

        let nothing = gate.starts_anew();
        let quiet = (gate.closing(), gate.is_unread(Word::Slot));
        let next = gate.server_opened(CHEST);
        let screen = match next {
            Opening::Open(id) => sell_chest(id, 1),
            Opening::CloseToo(_) => panic!("the last game's close is over"),
        };
        click(&mut gate, &screen, 10).unwrap();

        assert_eq!(nothing, None);
        assert_eq!(quiet, (false, false));
        assert_eq!(fate(gate.barrier_answered()), Some(ClickFate::Ok));
        assert_eq!(gate.barrier_answered(), None, "nobody asked for another");
    }

    /// An action that waits for the last game's reply has its fate at once:
    /// none comes any more, and its screen is gone.
    #[rstest]
    #[case::a_click(None)]
    #[case::a_batch_whose_barrier_is_owed(Some(1))]
    fn an_action_that_waits_when_the_game_ends_is_replaced(#[case] per_tick: Option<i64>) {
        let (mut gate, screen) = open_sell_chest(2);
        let action = match per_tick {
            Some(_) => batch(&screen, per_tick),
            None => left(&screen, 0),
        };
        gate.send(&action, Some(&screen), &[0], at(0)).unwrap();
        gate.closed();

        let result = gate.starts_anew();

        assert_eq!(fate(result), Some(ClickFate::Replaced));
        assert!(!gate.is_pending());
        assert!(!gate.owes_batch_barrier());
        assert_eq!(gate.expire(at(60_000)), None, "one fate, and no second");
    }

    /// What the bot sends and what comes back, for the property below.
    #[derive(Debug, Clone, Copy)]
    enum Talk {
        Say(Word),
        Ask,
        /// The server reads what the bot sent next. Its reply to a question
        /// may get lost.
        Read {
            loses_the_reply: bool,
        },
        /// The bot hears of the next reply.
        Hear,
        /// The server configures the bot anew: it reads nothing more of this
        /// game, and nothing of it is answered behind that.
        Configure,
    }

    fn any_talk() -> impl Strategy<Value = Talk> {
        prop_oneof![
            Just(Talk::Say(Word::Slot)),
            Just(Talk::Say(Word::Line)),
            Just(Talk::Say(Word::HeldItem)),
            Just(Talk::Ask),
            Just(Talk::Ask),
            prop::bool::weighted(0.1).prop_map(|loses_the_reply| Talk::Read { loses_the_reply }),
            Just(Talk::Hear),
            Just(Talk::Hear),
            prop::bool::weighted(0.2).prop_map(|configures| {
                if configures {
                    Talk::Configure
                } else {
                    Talk::Hear
                }
            }),
        ]
    }

    proptest! {
        /// Whatever is said, asked, read and lost: a word that isn't unread
        /// has been read by the server. Never the other way round.
        #[test]
        fn what_isnt_unread_the_server_has_read(
            talk in proptest::collection::vec(any_talk(), 1..60),
        ) {
            let mut gate = ClickGate::new();
            // On its way to the server: a word, or `None` for a question.
            let mut on_its_way: Vec<Option<Word>> = Vec::new();
            let mut replies = 0_u32;
            // How many replies got lost since the last configuration, and how
            // many questions wait for one.
            let mut lost = 0_u32;
            for step in talk {
                match step {
                    Talk::Say(word) => {
                        gate.said(word);
                        on_its_way.push(Some(word));
                        prop_assert!(gate.is_unread(word));
                    }
                    Talk::Ask => {
                        prop_assert!(gate.ask());
                        on_its_way.push(None);
                    }
                    Talk::Read { loses_the_reply } if !on_its_way.is_empty() => {
                        if on_its_way.remove(0).is_none() {
                            if loses_the_reply {
                                lost += 1;
                            } else {
                                replies += 1;
                            }
                        }
                    }
                    Talk::Hear if replies > 0 => {
                        replies -= 1;
                        prop_assert_eq!(gate.barrier_answered(), None);
                    }
                    Talk::Configure => {
                        prop_assert_eq!(gate.starts_anew(), None);
                        on_its_way.clear();
                        (replies, lost) = (0, 0);
                    }
                    Talk::Read { .. } | Talk::Hear => {}
                }
                for word in [Word::Slot, Word::Line, Word::HeldItem] {
                    if !gate.is_unread(word) {
                        prop_assert!(!on_its_way.contains(&Some(word)), "{:?}", word);
                    } else if lost == 0 && replies == 0 && on_its_way.is_empty() {
                        // Everything of this game was read and answered: a
                        // word can wait only for a question behind it.
                        prop_assert!(gate.ask());
                        prop_assert_eq!(gate.barrier_answered(), None);
                        prop_assert!(!gate.is_unread(word), "{:?}", word);
                    }
                }
            }
        }
    }

    /// One thing that happens in a session, for the property below.
    #[derive(Debug, Clone)]
    enum Step {
        /// The server opens a screen in window 1 or 2.
        Open(i32),
        /// The server closes the screen.
        Close,
        /// The bot closes the screen it last looked at.
        CloseSeen,
        /// The server changes the open screen: a new state, and an item.
        Update {
            state: bool,
            slot: u16,
            item: Option<Item>,
            cursor: bool,
        },
        /// A hook looks at the open screen.
        Look,
        /// The hook that looked `back` looks ago clicks.
        Click {
            back: usize,
            kind: ClickKind,
            slot: u16,
        },
        /// The server sends the whole content, a slot or the cursor.
        Correction(u8, u16),
        /// Something the server sent couldn't be read.
        Lose(Lost),
        /// The server answers a barrier.
        Reply,
        /// Time passes.
        Wait(u64),
    }

    fn any_step() -> impl Strategy<Value = Step> {
        prop_oneof![
            (1_i32..3).prop_map(Step::Open),
            Just(Step::Close),
            Just(Step::CloseSeen),
            (any::<bool>(), 0_u16..45, any_item(), any::<bool>()).prop_map(
                |(state, slot, item, cursor)| Step::Update {
                    state,
                    slot,
                    item,
                    cursor
                }
            ),
            Just(Step::Look),
            Just(Step::Look),
            (0_usize..4, any_click_kind(), 0_u16..45).prop_map(|(back, kind, slot)| Step::Click {
                back,
                kind,
                slot
            }),
            Just(Step::Click {
                back: 0,
                kind: ClickKind::Left,
                slot: 0
            }),
            (0_u8..3, 0_u16..45).prop_map(|(what, slot)| Step::Correction(what, slot)),
            prop_oneof![Just(Lost::Content), Just(Lost::Opening)].prop_map(Step::Lose),
            Just(Step::Reply),
            Just(Step::Reply),
            (0_u64..3000).prop_map(Step::Wait),
        ]
    }

    /// A session the property drives: the gate, the screen the server has
    /// open, and the screens hooks looked at.
    struct Session {
        gate: ClickGate,
        now: Option<Screen>,
        looked: Vec<Screen>,
        ms: u64,
        sent: Vec<(MenuAction, u64)>,
        fates: Vec<ClickResult>,
        stuck: Vec<ScreenId>,
        /// What was lost and hasn't come again.
        lost: Option<Lost>,
    }

    impl Session {
        fn new() -> Self {
            Self {
                gate: ClickGate::new(),
                now: None,
                looked: Vec::new(),
                ms: 0,
                sent: Vec::new(),
                fates: Vec::new(),
                stuck: Vec::new(),
                lost: None,
            }
        }

        fn record(&mut self, result: Option<ClickResult>) {
            if let Some(result) = result {
                if result.fate == ClickFate::Unanswered && self.gate.open() == Some(result.screen) {
                    self.stuck.push(result.screen);
                }
                self.fates.push(result);
            }
        }

        /// The whole content of the server's window 1 came.
        fn content(&mut self) {
            let window = WindowId::new(1);
            self.gate.content(window);
            if self.now.as_ref().map(|now| now.id().window()) == Some(window) {
                self.lost.take_if(|lost| *lost == Lost::Content);
            }
        }

        fn step(&mut self, step: Step) -> Result<(), TestCaseError> {
            match step {
                Step::Open(window) => {
                    let opening = self.gate.server_opened(WindowId::new(window));
                    let Opening::Open(id) = opening else {
                        return Err(TestCaseError::fail("no close of the bot's is out"));
                    };
                    self.lost = None;
                    self.now = Some(Screen::new(
                        id,
                        StateId::new(0),
                        ScreenKind::Generic9x1,
                        "",
                        [Some(item("diamond", 1)), Some(item("diamond", 1))],
                        None,
                    ));
                }
                Step::Close => {
                    self.gate.closed();
                    self.now = None;
                }
                Step::CloseSeen => {
                    if let Some(seen) = self.looked.last()
                        && self.gate.close(seen.id()).is_ok()
                    {
                        self.now = None;
                    }
                }
                Step::Update {
                    state,
                    slot,
                    item,
                    cursor,
                } => {
                    if let Some(now) = self.now.take() {
                        let mut items: Vec<Option<Item>> = (0..45)
                            .map(|index| now.slot(index).and_then(|slot| slot.item()).cloned())
                            .collect();
                        if let Some(at) = items.get_mut(usize::from(slot)) {
                            *at = item.clone();
                        }
                        let state = now.state().get() + u32::from(state);
                        let cursor = if cursor { item } else { now.cursor().cloned() };
                        self.now = Some(Screen::new(
                            now.id(),
                            StateId::new(state),
                            ScreenKind::Generic9x1,
                            "",
                            items,
                            cursor,
                        ));
                    }
                }
                Step::Look => {
                    if let Some(now) = &self.now {
                        self.looked.push(now.clone());
                    }
                }
                Step::Click { back, kind, slot } => {
                    let Some(seen) = self.looked.iter().rev().nth(back).cloned() else {
                        return Ok(());
                    };
                    let click = Click::on(&seen, kind, slot).unwrap();
                    let action = MenuAction::Click(click.clone());
                    let pending_before = self.gate.is_pending();
                    let verdict = self
                        .gate
                        .send(&action, self.now.as_ref(), &[slot], at(self.ms));
                    if verdict.is_ok() {
                        // Never two pending, never onto anything but what was seen,
                        // never onto a screen whose click stayed unanswered.
                        prop_assert!(!pending_before);
                        let now = self.now.as_ref().unwrap();
                        prop_assert!(lands_as_seen(&click, &seen, now));
                        prop_assert_eq!(self.gate.open(), Some(seen.id()));
                        prop_assert!(!self.stuck.contains(&seen.id()));
                        prop_assert_eq!(self.lost, None);
                        self.sent.push((action, self.ms));
                    }
                }
                Step::Lose(lost) => {
                    self.gate.unreadable(lost);
                    self.lost = self.lost.max(Some(lost));
                }
                Step::Correction(what, slot) => match what {
                    0 => self.content(),
                    1 => self.gate.slot(WindowId::new(1), slot),
                    _ => self.gate.cursor(),
                },
                Step::Reply => {
                    let result = self.gate.barrier_answered();
                    self.record(result);
                }
                Step::Wait(ms) => {
                    self.ms += ms;
                    let result = self.gate.expire(at(self.ms));
                    self.record(result);
                }
            }
            prop_assert!(self.fates.len() <= self.sent.len());
            Ok(())
        }
    }

    proptest! {
        /// Whatever the server sends and whenever, every action that goes
        /// out lands on what its hook saw, never while another is pending,
        /// never onto a screen whose click stayed unanswered, and never
        /// while something of the screen is lost; and each one gets exactly
        /// one fate, in the order they went out.
        #[test]
        fn every_click_lands_as_seen_and_gets_exactly_one_fate(
            steps in proptest::collection::vec(any_step(), 1..80),
        ) {
            let mut session = Session::new();
            for step in steps {
                session.step(step)?;
            }
            // Long enough for the last one to be unanswered at the latest.
            session.step(Step::Wait(5000))?;

            prop_assert_eq!(session.fates.len(), session.sent.len());
            prop_assert!(!session.gate.is_pending());
            for ((action, _), result) in session.sent.iter().zip(&session.fates) {
                prop_assert_eq!(result.screen, action.screen());
                prop_assert_eq!(result.slot, action.slot());
            }
        }
    }
}
