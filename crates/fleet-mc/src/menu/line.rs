//! A chat line and the hotbar slot in the bot's hand, in the order they were
//! asked for (Plan.md P18.36; ADR-0065's amendment of 2026-12-27).
//!
//! **A command is run with the item the server has in the bot's hand** when it
//! runs it: `/ah sell` lists it. And the order the bot wrote its packets in
//! says nothing about a command: a server takes it on another way than the
//! packets around it. A command overtook the slot's name in front of it, and
//! the slot's name behind a command overtook that (measured 2026-12-27 on
//! vanilla and Paper 26.4.1, `slot_and_line` in the slow suite). What does say
//! it is the reply to a statistics request: the server answers in order, so it
//! has read whatever went out before the request ([`Word`]).
//!
//! - **A line behind a selection** ([`hand_for_a_line`]) goes out once the
//!   server has said that it read the slot's name. If it doesn't say so in
//!   time, the line isn't sent: nobody knows what it would do. Nor is one
//!   that's meant for another slot than the bot has, once the fleet selected
//!   one in this session ([`Chosen`]).
//! - **A selection behind a line** ([`unread_line`]) goes out once the server
//!   has said that it read the line, or after the same wait. The reply says
//!   that the command is in the server's hands, not that it ran. As a rule it
//!   runs it in the same go. Paper can split the two, for a command that
//!   arrives together with the request right as a tick begins: then the slot's
//!   name overtakes the command, if it comes before that tick is over. That's
//!   read in its source, and never happened in 1,000 tries.
//!
//! **Two cases send a line without that proof** ([`Unproven`]), since no wrong
//! item can be used in them:
//! - **The server keeps no hand for the bot** ([`Hand::has_none`]), as a lobby
//!   that only takes a login: it named no held slot in this world and answered
//!   nothing, not even a request that stayed open for the whole wait.
//! - **Every slot the server may have is empty for sure, and so is the bot's**
//!   ([`hands_are_empty`]; the user's decision of 2026-12-28). Not while a line
//!   of the bot's may be unread that could fill them, on a server that answers.
//!
//! **Which line needs the slot** ([`Hand::needs_the_slot`]): one that's meant
//! for a slot of its own, once the fleet selected one in this session; and any
//! other, as one a user typed, once it selected one in this world. The rest go
//! out as they are, and ask for nothing.
//!
//! **Behind a Bedrock bot's translator a reply can be the translator's own**
//! ([`translator`]): at a server that never answers, it
//! answers every question itself once no menu is open. Such a reply proves
//! nothing of what the bot said, and nothing is asked there for a line: it's as
//! if nobody answered. But that's no lobby either.
//!
//! **Between a configuration's end and the next login nothing is asked**
//! ([`Hand::login_due`]). The bot is in the game again a moment before a server
//! has placed it. A proxy may drop a question there, and the lost reply would
//! leave every later one a question behind; a server that hasn't placed the bot
//! says nothing, as a lobby that keeps no hand does. So a line that needs the
//! slot waits for the login. What the bot says there, the server may read behind
//! the login: a slot's name, azalea's own among them, and a line stay unread
//! over it.
//!
//! **The slot the bot shows after a configuration is azalea's own**
//! ([`Hand::shows_nobodys_slot`]): it gives the bot a new inventory, with the
//! first slot selected. Until the fleet selects one, or a server that has placed
//! the bot has named one or answered, a line is neither compared with it nor
//! sent for it, and the server hears no name of it. The line asks behind the
//! login, and the reply comes behind the server's own word for the slot.
//!
//! **A dead or a sleeping bot's reply proves nothing** ([`Menus::answered`]):
//! Paper takes no slot's name from either, and answers all the same.

use core::time::Duration;

use azalea::ecs::entity::Entity;
use azalea::ecs::world::World;
use azalea::entity::inventory::Inventory;
use azalea::packet::game::SendGamePacketEvent;
use azalea::protocol::packets::common::c_custom_payload::ClientboundCustomPayload;
use fleet_core::mode::HotbarSlot;
use fleet_core::script::menu::{ClickResult, ServersHand, Word};
use tokio::sync::watch;

use super::{Menus, hand, send, translator};
use crate::actions::{Turn, Unproven};

/// What the bot's lines and its hand have to do with each other, in this
/// world.
#[derive(Debug, Default)]
pub(super) struct Hand {
    /// The slots the server may have.
    server: ServersHand,
    /// What the server has shown of itself in this world.
    shown: Shown,
    /// When the bot asked for its statistics first, by [`Menus`]' clock.
    asked: Option<Duration>,
    /// Where the fleet selected a slot last.
    chosen: Chosen,
    /// Whether the server configured the bot anew and hasn't placed it in a
    /// world since. Never before the first login: a session does nothing before
    /// its bot is in a world.
    login_due: bool,
    /// When the last line went out, by [`Menus`]' clock.
    line: Option<Duration>,
    /// Whether the bot slept at the end of the last frame.
    pub(super) slept: bool,
}

/// What a server has shown of itself to the bot. A packet nobody could read
/// counts as what it may have been.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Shown {
    #[default]
    Nothing,
    /// It keeps a hand for the bot: it named a held slot.
    AHand,
    /// It answered a statistics request, so it keeps one too.
    AnAnswer,
}

/// Where the fleet selected a hotbar slot last in this session.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Chosen {
    #[default]
    Nowhere,
    /// In a world the bot has left.
    Before,
    /// In this world, or while the bot waited for its login.
    Here,
}

impl Chosen {
    /// The bot leaves the world.
    const fn left(self) -> Self {
        match self {
            Self::Nowhere => Self::Nowhere,
            Self::Before | Self::Here => Self::Before,
        }
    }
}

impl Hand {
    /// The server configures the bot anew: nothing of the last game counts. The
    /// bot is in the next one as soon as that's over, and hears of its world
    /// only once a server has placed it there.
    pub(super) fn starts_anew(&mut self) {
        *self = Self {
            chosen: self.chosen.left(),
            login_due: true,
            ..Self::default()
        };
    }

    /// The bot enters a world. Nothing its server said before counts; but what
    /// the bot did since a configuration it did in this game, and the server
    /// may read it behind the login: a slot the fleet selected, a line, and
    /// each slot the bot named ([`ServersHand::entered_a_world`]).
    pub(super) fn entered_a_world(&mut self) {
        let mut server = self.server;
        server.entered_a_world();
        let (chosen, line) = if self.login_due {
            (self.chosen, self.line)
        } else {
            (self.chosen.left(), None)
        };
        *self = Self {
            server,
            chosen,
            line,
            ..Self::default()
        };
    }

    /// The server has shown `what` of itself.
    fn shows(&mut self, what: Shown) {
        self.shown = self.shown.max(what);
    }

    /// Whether the bot waits for a login behind a configuration.
    pub(super) const fn login_due(&self) -> bool {
        self.login_due
    }

    /// Whether a line that's meant for the slot `meant` may go out only with a
    /// slot that's sure. For one with a slot of its own a selection in an earlier
    /// world counts on: its mode goes by the slot it saw in this one, and the server
    /// may put the bot on another before the line goes out. A line from before a
    /// proxy's move never comes this far: `McSession::call_in` refuses it (Plan.md
    /// P18.37).
    const fn needs_the_slot(&self, meant: Option<HotbarSlot>) -> bool {
        match self.chosen {
            Chosen::Nowhere => false,
            Chosen::Before => meant.is_some(),
            Chosen::Here => true,
        }
    }

    /// Whether nobody gave the bot the slot it shows: the fleet selected none
    /// since the bot left the last world, and no server has placed it and said
    /// anything of its hand since. A server names the slot before it answers, so
    /// from its first answer on the slot isn't azalea's own.
    fn shows_nobodys_slot(&self) -> bool {
        self.chosen != Chosen::Here && (self.login_due || self.shown == Shown::Nothing)
    }

    /// The server made the player anew after its death.
    pub(super) fn made_anew(&mut self) {
        self.server.made_anew();
    }

    /// The server sent the packet `name`, and azalea couldn't read it.
    pub(super) fn lost(&mut self, name: Option<&str>) {
        let Some(name) = name else {
            // It may have been any of them.
            self.server.unknown();
            self.shows(Shown::AnAnswer);
            self.login_due = false;
            return;
        };
        match name {
            "set_held_slot" => {
                self.server.unknown();
                self.shows(Shown::AHand);
            }
            "award_stats" => self.shows(Shown::AnAnswer),
            "login" => {
                self.server.unknown();
                self.login_due = false;
            }
            "start_configuration" | "respawn" => self.server.unknown(),
            _ => {}
        }
    }

    /// Whether the server keeps no hand for the bot, as one that only lets it
    /// log in: it showed none in this world, and it left a request of it
    /// unanswered for `patience`, at `now`.
    fn has_none(&self, now: Duration, patience: Duration) -> bool {
        let waited = |asked| now.saturating_sub(asked) >= patience;
        self.shown == Shown::Nothing && self.asked.is_some_and(waited)
    }
}

impl Menus {
    /// The server named the hotbar slot `slot`. One no hotbar has changes
    /// nothing.
    pub(super) fn servers_slot(&mut self, slot: u32) {
        self.hand.shows(Shown::AHand);
        if let Some(slot) = hotbar_slot(slot) {
            self.hand.server.server_named(slot);
            self.own.held_named(slot);
        }
    }

    /// The bot names `slot` to the server, whoever selected it.
    pub(super) fn slot_named(&mut self, slot: u16) {
        if let Some(slot) = hotbar_slot(slot) {
            self.gate.said(Word::Slot);
            self.hand.server.bot_named(slot);
            self.own.held_named(slot);
        }
    }

    /// The bot asks for its statistics.
    pub(super) fn statistics_asked(&mut self) {
        let now = self.clock.elapsed();
        self.hand.asked.get_or_insert(now);
    }

    /// The server answered a statistics request, with the bot `able` to take
    /// another slot, neither dead nor asleep: the fate of a click, if it was a
    /// click's. Of what the bot said, a translator's own reply says nothing.
    ///
    /// Paper takes no slot's name from a player that's dead or asleep, and says
    /// nothing of it (`handleSetCarriedItem` and `isImmobile` at 26.4.1). So
    /// a name it answered behind meanwhile says nothing, and the bot names its
    /// slot again. A bot that slept at the last frame's end wasn't able to
    /// either: what the server answered may be from before it woke up.
    pub(super) fn answered(&mut self, able: bool) -> Option<ClickResult> {
        if !self.server_answers {
            let said = [Word::Slot, Word::Line, Word::HeldItem];
            let unread = said.map(|word| self.gate.is_unread(word).then_some(word));
            let result = self.gate.barrier_answered();
            for word in unread.into_iter().flatten() {
                self.gate.said(word);
            }
            return result;
        }
        self.hand.shows(Shown::AnAnswer);
        let was_unread = self.gate.is_unread(Word::Slot);
        let result = self.gate.barrier_answered();
        if was_unread && !self.gate.is_unread(Word::Slot) {
            let able = able && !self.hand.slept;
            self.hand.server.read(able);
            if !able {
                self.own.held_unknown();
            }
        }
        result
    }

    /// A plugin message came. If the bot's translator says in it whether the
    /// server answers, a line or a selection that waits asks again.
    pub(super) fn told_on_a_channel(&mut self, told: &ClientboundCustomPayload) {
        if let Some(answers) = translator::server_answers(told) {
            self.server_answers = answers;
            self.replies.send_replace(());
        }
    }

    /// The frame's packets were read, and the bot `sleeps` or not. As it wakes
    /// up, a name it gave the server from its bed may have done nothing: unless
    /// the server has the slot anyway, the bot names it again.
    pub(super) fn sleeps(&mut self, sleeps: bool) {
        let woke_up = self.hand.slept && !sleeps;
        self.hand.slept = sleeps;
        if woke_up && self.gate.is_unread(Word::Slot) {
            self.hand.server.names_may_be_lost();
            self.own.held_unknown();
        }
    }

    /// A chat line or a command of the bot's goes out.
    pub(super) fn line_sent(&mut self) {
        self.gate.said(Word::Line);
        self.hand.line = Some(self.clock.elapsed());
    }

    /// Whether the server ends up with `slot` by what the two said so far.
    pub(super) fn server_ends_at(&self, slot: HotbarSlot) -> bool {
        self.hand.server.ends_at(slot)
    }

    /// Whether every slot the server may have is empty for sure, by the bot's
    /// own copy in `inventory`: then no command is run with an item, whichever
    /// of them it has. The copy says nothing for sure while the server may
    /// still have to read what the bot did with its items.
    ///
    /// Nor while it may still have to run a line of the bot's, which may fill
    /// the slots, as `/kit` does: but only where it answered a request in this
    /// world. One that never does would hold every line behind the first, and
    /// with it a login that has to be sent again.
    fn hands_are_empty(&self, inventory: &Inventory) -> bool {
        let unsettled = self.gate.is_pending()
            || self.gate.closing()
            || self.gate.is_unread(Word::HeldItem)
            || (self.hand.shown == Shown::AnAnswer && self.gate.is_unread(Word::Line));
        !unsettled
            && (self.hand.server.may_have()).is_some_and(|mut slots| {
                slots.all(|slot| self.own.is_empty_for_sure(inventory, slot))
            })
    }
}

/// What the server runs a line with that goes out now.
#[derive(Debug)]
pub(crate) enum HandForALine {
    /// The slot the bot has selected, for all the server says; or the line
    /// needs none ([`Hand::needs_the_slot`]).
    Sure,
    /// Nobody knows, and no item can be used all the same.
    Unproven(Unproven),
    /// Nobody knows yet: the server hasn't said that it read the slot's name,
    /// or which one it has. It was asked, and the receiver hears of its next
    /// reply; or no server has placed the bot, and it hears of the login.
    Unread(watch::Receiver<()>),
    /// Nobody knows, and the line's time is up.
    Unsure,
    /// Another slot than the line is meant for.
    Another,
}

/// What the server would run a line of `bot`'s with, on the host thread: the
/// slot's name goes out if it hasn't yet, and as long as the server hasn't
/// said that it read it, one more statistics request behind it. A line that
/// may not wait any more asks for nothing.
///
/// [`Turn::meant`] is the slot the line is meant for, wherever it waited
/// since: a mode's line for the one the mode saw or selected before it. If the
/// bot has another one by now, the line is too late. A line that's meant for
/// none, as one a user typed, goes with the slot the bot has. So does every
/// line of a session in which the fleet never selected a slot: whatever the
/// server puts the bot on, a mode that never touches the hotbar loses no line
/// for it. A slot selected before a proxy moved the bot counts on for a line with a
/// slot of its own (`Hand::needs_the_slot`), though the line itself is from behind
/// the move.
///
/// Before the next login nobody has the bot, and nothing is asked: the line
/// waits, and the login wakes it. Until the server has said something of the
/// bot's hand, a slot from before the move is compared with nothing, and azalea's
/// own is never named to a server that has one for the bot.
///
/// One request more each time a line that may wait asks: a reply that got lost
/// leaves every later one of the same game a request behind (Plan.md P18.37),
/// and no wait makes up for it.
pub(crate) fn hand_for_a_line(world: &mut World, bot: Entity, turn: Turn) -> HandForALine {
    let needs_the_slot =
        (world.get::<Menus>(bot)).is_some_and(|menus| menus.hand.needs_the_slot(turn.meant));
    if !needs_the_slot {
        return HandForALine::Sure;
    }
    let selected = selected(world, bot);
    let nobodys = (world.get::<Menus>(bot)).is_some_and(|menus| menus.hand.shows_nobodys_slot());
    if !nobodys {
        if turn.meant.is_some() && turn.meant != selected {
            return HandForALine::Another;
        }
        hand::name_for_a_line(world, bot);
    }
    let (Some(menus), Some(selected)) = (world.get::<Menus>(bot), selected) else {
        return HandForALine::Unsure;
    };
    if !nobodys && menus.hand.server.is(selected) {
        return HandForALine::Sure;
    }
    if menus.server_answers && (menus.hand).has_none(menus.clock.elapsed(), turn.patience) {
        return HandForALine::Unproven(Unproven::NoHand);
    }
    if turn.may_wait
        && (nobodys || menus.gate.is_unread(Word::Slot))
        && let Some(reply) = ask(world, bot)
    {
        return HandForALine::Unread(reply);
    }
    match (world.get::<Menus>(bot), world.get::<Inventory>(bot)) {
        (Some(menus), Some(inventory)) if menus.hands_are_empty(inventory) => {
            HandForALine::Unproven(Unproven::EmptyHands)
        }
        _ => HandForALine::Unsure,
    }
}

/// Whether a line of `bot`'s went out less than `within` ago that the server
/// may not have read yet, so that the name of `slot` could overtake it: then
/// the server was asked, and the receiver hears of its next reply. A slot the
/// server has already goes out in no packet, so it overtakes nothing; and
/// where the server keeps no hand, no name does anything.
pub(crate) fn unread_line(
    world: &mut World,
    bot: Entity,
    slot: HotbarSlot,
    within: Duration,
) -> Option<watch::Receiver<()>> {
    let menus = world.get::<Menus>(bot)?;
    let now = menus.clock.elapsed();
    let has_it = menus.hand.server.is(slot) && selected(world, bot) == Some(slot);
    if has_it || (menus.server_answers && menus.hand.has_none(now, within)) {
        return None;
    }
    let age = now.saturating_sub(menus.hand.line?);
    (age < within).then_some(())?;
    ask_while_unread(world, bot, Word::Line)
}

/// Notes that the fleet selected a slot for `bot`.
pub(crate) fn selected_by_the_fleet(world: &mut World, bot: Entity) {
    if let Some(mut menus) = world.get_mut::<Menus>(bot) {
        menus.hand.chosen = Chosen::Here;
    }
}

/// Notes that `bot` swapped the items in its hands: a packet fleet-mc writes
/// itself, which azalea's event for what goes out doesn't show.
pub(crate) fn hands_were_swapped(world: &mut World, bot: Entity) {
    if let Some(mut menus) = world.get_mut::<Menus>(bot) {
        menus.gate.said(Word::HeldItem);
    }
}

/// If the server may not have read what the bot `said`, asks for its word that
/// it has. The receiver hears of the next reply, from now on.
fn ask_while_unread(world: &mut World, bot: Entity, said: Word) -> Option<watch::Receiver<()>> {
    if !world.get::<Menus>(bot)?.gate.is_unread(said) {
        return None;
    }
    ask(world, bot)
}

/// Asks the server for a reply, behind all that the bot and the server said so
/// far. The receiver hears of the next one, from now on.
///
/// Behind a configuration nothing is asked before the login, which the receiver
/// hears of too: a proxy may drop what comes before the next server has the bot
/// (Velocity does), and the gate would count on for a reply that never comes.
/// Nor is a server asked that never answers, by its translator's word.
fn ask(world: &mut World, bot: Entity) -> Option<watch::Receiver<()>> {
    let mut menus = world.get_mut::<Menus>(bot)?;
    let reply = menus.replies.subscribe();
    if !menus.hand.login_due && menus.server_answers && menus.gate.ask() {
        world.trigger(SendGamePacketEvent::new(bot, send::barrier()));
    }
    Some(reply)
}

/// The hotbar slot `bot` has selected, as azalea has it.
fn selected(world: &World, bot: Entity) -> Option<HotbarSlot> {
    hotbar_slot(world.get::<Inventory>(bot)?.selected_hotbar_slot)
}

/// The hotbar slot numbered `index`, if a hotbar has one.
fn hotbar_slot(index: impl TryInto<u8>) -> Option<HotbarSlot> {
    HotbarSlot::try_from(index.try_into().ok()?).ok()
}
