//! [`Board`]: the scoreboard a server told the bot of, and the sidebar a
//! player sees of it.

use core::cmp::Reverse;
use core::fmt;
use std::collections::BTreeMap;

use super::Sidebar;
use super::sidebar::{Line, Number};
use super::text::{HudText, Piece};

/// What a server tells of its scoreboard, one packet as one update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoardUpdate<'a> {
    /// A new objective. One of the same name before it is gone, with its
    /// scores.
    ObjectiveAdded {
        /// Its name, which a player never sees.
        objective: &'a str,
        /// How its scores are drawn where an entry doesn't say.
        format: NumberFormat,
    },
    /// An objective's title or format is another one now.
    ObjectiveChanged {
        /// The objective's name.
        objective: &'a str,
        /// How its scores are drawn from now on.
        format: NumberFormat,
    },
    /// An objective is gone, with its scores and from where it was shown.
    ObjectiveRemoved {
        /// The objective's name.
        objective: &'a str,
    },
    /// An entry of an objective, new or as it is from now on.
    Score {
        /// The objective's name.
        objective: &'a str,
        /// Whose score it is: the entry's identity, and its text where
        /// nothing else is.
        owner: &'a str,
        /// The score. The highest is on top.
        score: i32,
        /// What's drawn in place of the owner.
        name: Option<HudText>,
        /// How the score is drawn, if not as the objective says.
        format: Option<NumberFormat>,
    },
    /// An owner's entry is gone.
    ScoreReset {
        /// Whose.
        owner: &'a str,
        /// From which objective; from all of them if `None`.
        objective: Option<&'a str>,
    },
    /// What a sidebar shows from now on.
    Slot {
        /// Which sidebar.
        slot: SidebarSlot,
        /// The objective; nothing if `None`.
        objective: Option<&'a str>,
    },
    /// A new team, with its first members.
    TeamAdded {
        /// Its name, which a player never sees.
        team: &'a str,
        /// What it draws around its members.
        look: TeamLook,
        /// Its members, players and other owners alike.
        members: &'a [String],
    },
    /// A team draws something else around its members now.
    TeamChanged {
        /// The team's name.
        team: &'a str,
        /// What it draws from now on.
        look: TeamLook,
    },
    /// A team is gone; its members are in none.
    TeamRemoved {
        /// The team's name.
        team: &'a str,
    },
    /// Owners join a team, and leave the one they were in.
    TeamJoined {
        /// The team's name.
        team: &'a str,
        /// Who joins.
        members: &'a [String],
    },
    /// Owners leave a team.
    TeamLeft {
        /// The team's name.
        team: &'a str,
        /// Who leaves.
        members: &'a [String],
    },
}

/// The packets a board is told by, for one that nobody could read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BoardPacket {
    /// An objective's: added, changed or removed.
    Objective,
    /// A score's.
    Score,
    /// A score's reset.
    ScoreReset,
    /// What's shown where.
    Slot,
    /// A team's: added, changed, removed, joined or left.
    Team,
}

/// How a score is drawn at its line's end.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum NumberFormat {
    /// The score itself, in the game's letters.
    #[default]
    Plain,
    /// The score itself, in letters a player doesn't read it by
    /// ([`Piece::Masked`]).
    Masked,
    /// Nothing.
    Blank,
    /// This text in the score's place.
    Fixed(HudText),
}

/// What a team draws around its members' names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TeamLook {
    /// In front of the name.
    pub prefix: HudText,
    /// Behind it.
    pub suffix: HudText,
    /// The team's colour, which picks its members' sidebar.
    pub color: Option<TeamColor>,
}

/// Which sidebar an objective is shown in. A server has other places for one
/// (the tab list, below a player's name), which no sidebar shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SidebarSlot {
    /// Everybody's.
    Everyone,
    /// The one for players in a team of this colour, which wins over
    /// everybody's.
    Team(TeamColor),
}

/// A team's colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TeamColor {
    /// `black`.
    Black,
    /// `dark_blue`.
    DarkBlue,
    /// `dark_green`.
    DarkGreen,
    /// `dark_aqua`.
    DarkAqua,
    /// `dark_red`.
    DarkRed,
    /// `dark_purple`.
    DarkPurple,
    /// `gold`.
    Gold,
    /// `gray`.
    Gray,
    /// `dark_gray`.
    DarkGray,
    /// `blue`.
    Blue,
    /// `green`.
    Green,
    /// `aqua`.
    Aqua,
    /// `red`.
    Red,
    /// `light_purple`.
    LightPurple,
    /// `yellow`.
    Yellow,
    /// `white`.
    White,
}

impl TeamColor {
    /// Every colour a team can have.
    pub const ALL: [Self; 16] = [
        Self::Black,
        Self::DarkBlue,
        Self::DarkGreen,
        Self::DarkAqua,
        Self::DarkRed,
        Self::DarkPurple,
        Self::Gold,
        Self::Gray,
        Self::DarkGray,
        Self::Blue,
        Self::Green,
        Self::Aqua,
        Self::Red,
        Self::LightPurple,
        Self::Yellow,
        Self::White,
    ];
}

/// A name that's kept: at most [`Board::MAX_NAME`] bytes.
type Name = Box<str>;

/// When the board was told something, counted in packets from 1. 0 is what
/// holds from the start: nothing is there.
type Moment = u64;

/// When a packet of each kind was last lost; 0 if none ever was.
#[derive(Debug, Clone, Copy, Default)]
struct Lost {
    objective: Moment,
    score: Moment,
    reset: Moment,
    slot: Moment,
    team: Moment,
}

/// Whether what was told at `told` still holds, though the last packet that
/// may have changed it was `lost`.
const fn holds(told: Moment, lost: Moment) -> bool {
    lost == 0 || told > lost
}

#[derive(Debug, Clone)]
struct Objective {
    /// How its scores are drawn; `None` where nobody could read it.
    format: Option<NumberFormat>,
    /// When its format was told.
    told: Moment,
    /// When it was added, with no entries then. `None` where nobody could
    /// read that.
    added: Option<Moment>,
    /// Whether an entry was dropped.
    lacks_entries: bool,
    entries: BTreeMap<Name, Entry>,
}

#[derive(Debug, Clone)]
struct Entry {
    score: i32,
    name: Option<HudText>,
    format: Option<NumberFormat>,
    told: Moment,
}

/// What a sidebar shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
enum Shows {
    #[default]
    Nothing,
    Objective(Name),
    /// An objective whose name is too long to be kept.
    Nameless,
}

#[derive(Debug, Clone, Default)]
struct Slot {
    shows: Shows,
    told: Moment,
}

#[derive(Debug, Clone)]
struct Team {
    look: TeamLook,
    told: Moment,
}

/// Which team an owner is in.
#[derive(Debug, Clone, PartialEq, Eq)]
enum MemberOf {
    /// None: it left the last one.
    None,
    Team(Name),
    /// A team whose name is too long to be kept.
    Nameless,
}

impl MemberOf {
    fn team(name: &str) -> Self {
        if name.len() <= Board::MAX_NAME {
            Self::Team(name.into())
        } else {
            Self::Nameless
        }
    }
}

#[derive(Debug, Clone)]
struct Member {
    of: MemberOf,
    told: Moment,
}

/// The scoreboard as a server told it, and the sidebar a player sees of it.
///
/// **Bounded:** a server chooses how much it tells, and every constant here
/// is a bound. What goes beyond one is dropped and [counted](Board::dropped),
/// never kept in place of something else, and the lines it may belong to
/// aren't known. Of a member without room that's the lines of every owner the
/// board has no record of; one it has a record of stays known. That lasts
/// until the board begins anew, also when no packet was lost and every team is
/// gone: a server that puts 4,097 owners into a team and removes it again may
/// leave a line unknown that no team draws around. It errs on the safe side,
/// and few servers have so many.
///
/// **A packet nobody could read** ([`unread`](Board::unread)) says only which
/// kind it was. So the board notes when it was told each thing, and a line is
/// known again once everything it's made of was told after the last lost
/// packet that may have changed it:
///
/// | Lost | What it may have changed | Told again by |
/// |---|---|---|
/// | a team's | what every team draws, and which team every owner is in | the team added or changed, **and** the owner joining, or leaving into none |
/// | a score's, a reset | every entry | the entry's score |
/// | an objective's | every entry, every format, what every slot shows | the entry's score, the objective added or changed (for a line without a format of its own), the slot |
/// | a slot's | what every slot shows | the slot |
///
/// The bot's own team counts where it picks the sidebar. A label is missing
/// for certain only while every line is known and the objective was added
/// after the last lost packet that may have added an entry to it.
///
/// **One thing it doesn't doubt:** an entry nobody could read may have been a
/// new one on top, and then a game that draws fifteen lines no longer draws
/// the last of them here. That line is still the server's own, as it has it
/// now, so its value is given out as any other.
///
/// Its [`Debug`](fmt::Debug) says how much it keeps and none of the server's
/// texts: a place may be among them.
#[derive(Clone, Default)]
pub struct Board {
    /// When the board was last told something.
    now: Moment,
    lost: Lost,
    objectives: BTreeMap<Name, Objective>,
    /// Whether the server may have an objective the board hasn't.
    lacks_objectives: bool,
    /// How many entries all objectives have.
    entries: usize,
    slots: BTreeMap<SidebarSlot, Slot>,
    teams: BTreeMap<Name, Team>,
    /// Whether the server may have a team the board hasn't.
    lacks_teams: bool,
    /// Whether an owner without a record here may be in a team all the same:
    /// one had no room. It's never taken back, not even once every team is
    /// removed: only a new board begins without it.
    lacks_members: bool,
    /// Who is in a team; and who is in none, where that isn't what having no
    /// record says.
    members: BTreeMap<Name, Member>,
    dropped: u64,
}

impl fmt::Debug for Board {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Board")
            .field("objectives", &self.objectives.len())
            .field("entries", &self.entries)
            .field("teams", &self.teams.len())
            .field("members", &self.members.len())
            .field("dropped", &self.dropped)
            .finish_non_exhaustive()
    }
}

impl Board {
    /// The most objectives kept.
    pub const MAX_OBJECTIVES: usize = 64;
    /// The most entries kept of one objective.
    pub const MAX_ENTRIES: usize = 512;
    /// The most entries kept in all.
    pub const MAX_ALL_ENTRIES: usize = 2_048;
    /// The most teams kept.
    pub const MAX_TEAMS: usize = 1_024;
    /// The most team members kept, over all teams.
    pub const MAX_MEMBERS: usize = 4_096;
    /// The longest name kept of an objective, a team or an owner, in bytes.
    /// It's an identity, so a longer one is dropped and never cut.
    pub const MAX_NAME: usize = 256;

    /// A board of which nobody can say what's on it.
    #[must_use]
    pub fn not_known() -> Self {
        let mut board = Self::default();
        for packet in [
            BoardPacket::Objective,
            BoardPacket::Score,
            BoardPacket::ScoreReset,
            BoardPacket::Slot,
            BoardPacket::Team,
        ] {
            board.unread(packet);
        }
        board
    }

    /// Takes what the server told.
    ///
    /// What names an objective or a team the server never told of changes
    /// nothing, as in the game, unless the board may just not know of it.
    pub fn apply(&mut self, update: BoardUpdate<'_>) {
        self.now = self.now.saturating_add(1);
        match update {
            BoardUpdate::ObjectiveAdded { objective, format } => {
                self.remove_objective(objective);
                let added = Some(self.now);
                if !self.insert_objective(objective, Some(format), added) {
                    self.lacks_objectives = true;
                }
            }
            BoardUpdate::ObjectiveChanged { objective, format } => {
                let now = self.now;
                if let Some(known) = self.objectives.get_mut(objective) {
                    known.format = Some(format);
                    known.told = now;
                } else if self.lacks_objectives {
                    self.insert_objective(objective, Some(format), None);
                }
            }
            BoardUpdate::ObjectiveRemoved { objective } => self.remove_objective(objective),
            BoardUpdate::Score {
                objective,
                owner,
                score,
                name,
                format,
            } => {
                let entry = Entry {
                    score,
                    name,
                    format,
                    told: self.now,
                };
                self.tell_entry(objective, owner, entry);
            }
            BoardUpdate::ScoreReset { owner, objective } => self.reset_entry(owner, objective),
            BoardUpdate::Slot { slot, objective } => {
                let shows = self.what_shows(objective);
                let told = self.now;
                self.slots.insert(slot, Slot { shows, told });
            }
            BoardUpdate::TeamAdded {
                team,
                look,
                members,
            } => {
                if !self.look(team, look) {
                    self.lacks_teams = true;
                }
                self.put_in_team(team, members);
            }
            BoardUpdate::TeamChanged { team, look } => {
                if self.has_team(team) {
                    self.look(team, look);
                }
            }
            BoardUpdate::TeamRemoved { team } => {
                // Nobody is in a team there never was.
                if self.teams.remove(team).is_some() || self.lacks_teams {
                    self.members.retain(
                        |_, member| !matches!(&member.of, MemberOf::Team(of) if **of == *team),
                    );
                }
            }
            BoardUpdate::TeamJoined { team, members } => {
                if self.has_team(team) {
                    self.put_in_team(team, members);
                }
            }
            BoardUpdate::TeamLeft { team, members } => {
                if self.has_team(team) {
                    self.take_out_of_team(team, members);
                }
            }
        }
    }

    /// Notes that a packet of the server's couldn't be read.
    pub fn unread(&mut self, packet: BoardPacket) {
        self.now = self.now.saturating_add(1);
        match packet {
            BoardPacket::Objective => {
                self.lost.objective = self.now;
                self.lacks_objectives = true;
            }
            BoardPacket::Score => self.lost.score = self.now,
            BoardPacket::ScoreReset => self.lost.reset = self.now,
            BoardPacket::Slot => self.lost.slot = self.now,
            BoardPacket::Team => self.doubt_teams(),
        }
    }

    /// How many things the server told of were dropped, because the board
    /// had no more room for them.
    #[must_use]
    pub const fn dropped(&self) -> u64 {
        self.dropped
    }

    /// The sidebar the player `me` sees now, but for a last line that a lost
    /// packet may have pushed off it (see the [type](Board)).
    #[must_use]
    pub fn sidebar(&self, me: &str) -> Sidebar {
        let name = match self.shown_to(me) {
            None | Some(Shows::Nameless) => return Sidebar::not_known(),
            Some(Shows::Nothing) => return Sidebar::nothing(),
            Some(Shows::Objective(name)) => name,
        };
        let Some(objective) = self.objectives.get(name) else {
            return Sidebar::not_known();
        };
        let mut entries: Vec<(&Name, &Entry)> = objective.entries.iter().collect();
        entries.sort_by_cached_key(|(owner, entry)| (Reverse(entry.score), owner.to_lowercase()));
        let lines = entries
            .into_iter()
            .take(Sidebar::MAX_LINES)
            .map(|(owner, entry)| self.line(objective, owner, entry))
            .collect();
        let complete = !objective.lacks_entries
            && objective
                .added
                .is_some_and(|added| holds(added, self.lost.any_entry()));
        Sidebar::of(lines, complete)
    }

    /// The objective `name` with no entries, unless there's no room for it.
    fn insert_objective(
        &mut self,
        name: &str,
        format: Option<NumberFormat>,
        added: Option<Moment>,
    ) -> bool {
        let has_room = self.objectives.len() < Self::MAX_OBJECTIVES && name.len() <= Self::MAX_NAME;
        if has_room {
            let objective = Objective {
                format,
                told: self.now,
                added,
                lacks_entries: false,
                entries: BTreeMap::new(),
            };
            self.objectives.insert(name.into(), objective);
        } else {
            self.drop_one();
        }
        has_room
    }

    fn remove_objective(&mut self, name: &str) {
        if let Some(objective) = self.objectives.remove(name) {
            self.entries = self.entries.saturating_sub(objective.entries.len());
        }
        for slot in self.slots.values_mut() {
            if matches!(&slot.shows, Shows::Objective(shown) if **shown == *name) {
                slot.shows = Shows::Nothing;
            }
        }
    }

    fn tell_entry(&mut self, objective: &str, owner: &str, entry: Entry) {
        // The game keeps such an entry and never draws it.
        if owner.starts_with('#') {
            return;
        }
        if !self.objectives.contains_key(objective) && self.lacks_objectives {
            self.insert_objective(objective, None, None);
        }
        let Some(objective) = self.objectives.get_mut(objective) else {
            return;
        };
        if let Some(known) = objective.entries.get_mut(owner) {
            *known = entry;
        } else if objective.entries.len() < Self::MAX_ENTRIES
            && self.entries < Self::MAX_ALL_ENTRIES
            && owner.len() <= Self::MAX_NAME
        {
            objective.entries.insert(owner.into(), entry);
            self.entries += 1;
        } else {
            objective.lacks_entries = true;
            self.drop_one();
        }
    }

    fn reset_entry(&mut self, owner: &str, objective: Option<&str>) {
        let removed = self
            .objectives
            .iter_mut()
            .filter(|(name, _)| objective.is_none_or(|objective| name.as_ref() == objective))
            .filter_map(|(_, objective)| objective.entries.remove(owner))
            .count();
        self.entries = self.entries.saturating_sub(removed);
    }

    /// What a slot shows that the server put `objective` into.
    fn what_shows(&self, objective: Option<&str>) -> Shows {
        match objective {
            Some(name) if self.objectives.contains_key(name) => Shows::Objective(name.into()),
            Some(name) if self.lacks_objectives && name.len() <= Self::MAX_NAME => {
                Shows::Objective(name.into())
            }
            Some(_) if self.lacks_objectives => Shows::Nameless,
            Some(_) | None => Shows::Nothing,
        }
    }

    /// Whether `team` is one, as far as the board can say.
    fn has_team(&self, team: &str) -> bool {
        self.lacks_teams || self.teams.contains_key(team)
    }

    /// Gives `team` its look, unless there's no room for it.
    fn look(&mut self, team: &str, look: TeamLook) -> bool {
        let told = self.now;
        if let Some(known) = self.teams.get_mut(team) {
            *known = Team { look, told };
            return true;
        }
        let has_room = self.teams.len() < Self::MAX_TEAMS && team.len() <= Self::MAX_NAME;
        if has_room {
            self.teams.insert(team.into(), Team { look, told });
        } else {
            self.drop_one();
        }
        has_room
    }

    fn put_in_team(&mut self, team: &str, members: &[String]) {
        let of = MemberOf::team(team);
        self.make_room_for(members);
        for owner in members {
            if !self.set_member(owner, of.clone()) {
                // From here on nobody can say whether an owner without a
                // record is in a team. One with a record is where it says.
                self.lacks_members = true;
            }
        }
    }

    fn take_out_of_team(&mut self, team: &str, members: &[String]) {
        let of = MemberOf::team(team);
        // Whether having no record would say that it's in none.
        let has_doubt = self.lost.team > 0 || self.lacks_members;
        if has_doubt {
            self.make_room_for(members);
        }
        for owner in members {
            let was_in_it = match self.members.get(owner.as_str()) {
                Some(member) if holds(member.told, self.lost.team) => member.of == of,
                // Nobody knew which one it was in: it was this one.
                _ => has_doubt,
            };
            if was_in_it && has_doubt {
                // Without room for it, its team is as unknown as before.
                self.set_member(owner, MemberOf::None);
            } else if was_in_it {
                self.members.remove(owner.as_str());
            }
        }
    }

    /// Notes whose member `owner` is, unless there's no room for it.
    fn set_member(&mut self, owner: &str, of: MemberOf) -> bool {
        let member = Member { of, told: self.now };
        if let Some(known) = self.members.get_mut(owner) {
            *known = member;
            return true;
        }
        if owner.len() > Self::MAX_NAME {
            // No entry is kept of an owner with such a name, and no player
            // has one: nothing is less known without it.
            self.drop_one();
            return true;
        }
        let has_room = self.members.len() < Self::MAX_MEMBERS;
        if has_room {
            self.members.insert(owner.into(), member);
        } else {
            self.drop_one();
        }
        has_room
    }

    /// Makes what room there can be for those of `members` without a record:
    /// once for a packet, never for each it names. A server chooses how many
    /// that are, and this looks at every member that's kept.
    fn make_room_for(&mut self, members: &[String]) {
        let room = Self::MAX_MEMBERS.saturating_sub(self.members.len());
        let is_new = |owner: &&String| !self.members.contains_key(owner.as_str());
        if members.iter().filter(is_new).nth(room).is_some() {
            self.forget_the_teamless();
        }
    }

    /// Forgets who is in no team, of which there are only some while an owner
    /// without a record is in doubt: then they are as well.
    fn forget_the_teamless(&mut self) {
        self.members.retain(|_, member| member.of != MemberOf::None);
    }

    /// From now on nobody knows what the teams are like and who is in them.
    fn doubt_teams(&mut self) {
        self.lost.team = self.now;
        self.lacks_teams = true;
        self.forget_the_teamless();
    }

    const fn drop_one(&mut self) {
        self.dropped = self.dropped.saturating_add(1);
    }

    /// What the sidebar shows that `me` sees; `None` where nobody can say.
    fn shown_to(&self, me: &str) -> Option<&Shows> {
        let (look, is_current) = self.look_around(me);
        let teams = match look.and_then(|look| look.color) {
            Some(color) if is_current => self.shown_in(SidebarSlot::Team(color))?,
            None if is_current => &Shows::Nothing,
            // Whatever the bot's colour is, no team has a sidebar.
            _ => TeamColor::ALL
                .into_iter()
                .all(|color| self.shown_in(SidebarSlot::Team(color)) == Some(&Shows::Nothing))
                .then_some(&Shows::Nothing)?,
        };
        if *teams == Shows::Nothing {
            self.shown_in(SidebarSlot::Everyone)
        } else {
            Some(teams)
        }
    }

    /// What `slot` shows; `None` where nobody can say.
    fn shown_in(&self, slot: SidebarSlot) -> Option<&Shows> {
        let Some(Slot { shows, told }) = self.slots.get(&slot) else {
            return holds(0, self.lost.slot).then_some(&Shows::Nothing);
        };
        // An objective that's removed is shown nowhere any more.
        let lost = if *shows == Shows::Nothing {
            self.lost.slot
        } else {
            self.lost.slot.max(self.lost.objective)
        };
        holds(*told, lost).then_some(shows)
    }

    /// What's drawn around `owner`, if anything, and whether that's how the
    /// server has it now.
    fn look_around(&self, owner: &str) -> (Option<&TeamLook>, bool) {
        let Some(member) = self.members.get(owner) else {
            return (None, holds(0, self.lost.team) && !self.lacks_members);
        };
        let is_current = holds(member.told, self.lost.team);
        match &member.of {
            MemberOf::None => (None, is_current),
            MemberOf::Nameless => (None, false),
            MemberOf::Team(team) => match self.teams.get(team) {
                Some(team) => {
                    let is_current = is_current && holds(team.told, self.lost.team);
                    (Some(&team.look), is_current)
                }
                None => (None, false),
            },
        }
    }

    /// The line of `owner`'s `entry` in `objective`.
    fn line(&self, objective: &Objective, owner: &str, entry: &Entry) -> Line {
        let (look, is_look_current) = self.look_around(owner);
        let (format, is_format_current) = match (&entry.format, &objective.format) {
            (Some(own), _) => (own, true),
            (None, Some(format)) => (format, holds(objective.told, self.lost.objective)),
            (None, None) => (&NumberFormat::Blank, false),
        };
        let number = match format {
            NumberFormat::Blank => Number::Blank,
            NumberFormat::Fixed(text) => Number::Fixed(text.clone()),
            NumberFormat::Plain => Number::Score(one(Piece::Text(&entry.score.to_string()))),
            NumberFormat::Masked => Number::Score(one(Piece::Masked(&entry.score.to_string()))),
        };
        let owners;
        let name = if let Some(name) = &entry.name {
            name
        } else {
            owners = one(Piece::Text(owner));
            &owners
        };
        let mut text = String::new();
        let mut goes_on = false;
        let parts = [
            look.map(|look| &look.prefix),
            Some(name),
            look.map(|look| &look.suffix),
        ];
        for part in parts.into_iter().flatten() {
            text.push_str(part.as_str());
            goes_on = part.is_cut();
            if goes_on {
                // What follows isn't right behind this any more.
                break;
            }
        }
        Line {
            text,
            goes_on,
            number,
            current: holds(entry.told, self.lost.any_entry())
                && is_look_current
                && is_format_current,
        }
    }
}

impl Lost {
    /// When a packet was last lost that may have changed, added or removed
    /// an entry.
    fn any_entry(self) -> Moment {
        self.score.max(self.reset).max(self.objective)
    }
}

/// A text of one piece.
fn one(piece: Piece<'_>) -> HudText {
    [piece].into_iter().collect()
}

#[cfg(test)]
mod tests;
