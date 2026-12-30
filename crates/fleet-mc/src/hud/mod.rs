//! A bot's HUD, kept on the session's host thread as the server draws it
//! (Plan.md P18.11): of now, its sidebar.
//!
//! azalea keeps no scoreboard, so fleet-mc reads the packets that tell of one
//! and hands them to fleet-core's [`Board`], in the order they came. Core
//! decides everything else: what a line looks like, what's bounded, and when a
//! line is known.
//!
//! **A look is cheap, and a packet cheaper:** a packet only changes the board,
//! and [`read`] puts the lines together when somebody looks. Looks run between
//! two frames, so a look sees one moment of the game, however many of its
//! packets a frame brought. A server that redraws a line in three packets is
//! seen between them where the network parted the three, or where the server
//! wrote them in different ticks. A caller that waits for a second look makes
//! that unlikely and never rules it out (`SessionHandle::sidebar`).
//!
//! **The board is one server's.** It begins anew where the server configures
//! the bot anew, as a proxy has it do that moves the bot, and at a login:
//! never at a respawn, over which a client keeps its scoreboard.
//!
//! **A packet azalea couldn't read** (ADR-0062) says only its name, which is
//! enough to say what it may have changed ([`Board::unread`]). That isn't
//! rare here: azalea reads no text with an icon in it (ADR-0064), and a
//! server's sidebar is where it puts them.

mod text;

use core::iter::Peekable;

use azalea::InGameState;
use azalea::app::{App, Plugin, Update};
use azalea::chat::style::ChatFormatting;
// The `Component` derive names its crate as `bevy_ecs`, which fleet-mc only
// has through azalea.
use azalea::ecs as bevy_ecs;
use azalea::ecs::component::Component;
use azalea::ecs::entity::Entity;
use azalea::ecs::lifecycle::Add;
use azalea::ecs::message::MessageReader;
use azalea::ecs::observer::On;
use azalea::ecs::query::With;
use azalea::ecs::system::{Commands, Query, Res};
use azalea::ecs::world::World;
use azalea::entity::LocalEntity;
use azalea::packet::game::ReceiveGamePacketEvent;
use azalea::player::GameProfileComponent;
use azalea::protocol::common::number_formatting;
use azalea::protocol::packets::game::c_set_display_objective::DisplaySlot;
use azalea::protocol::packets::game::c_set_objective::Method as ObjectiveMethod;
use azalea::protocol::packets::game::c_set_player_team::{Method as TeamMethod, Parameters};
use azalea::protocol::packets::game::{
    ClientboundGamePacket, ClientboundSetObjective, ClientboundSetPlayerTeam, ClientboundSetScore,
};
use fleet_core::hud::{
    Board, BoardPacket, BoardUpdate, NumberFormat, Sidebar, SidebarSlot, TeamColor, TeamLook,
};
use tracing::debug;

use self::text::{Look, hud_text};
use crate::unread::Unread;

/// On the bot: the scoreboard its server told it of.
#[derive(Component, Debug, Default)]
struct Told(Board);

/// Keeps what the server says of its scoreboard; see the
/// [module docs](self).
pub(crate) struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        // azalea registers the message too; registering it again is a
        // no-op, and it lets the plugin work on its own.
        app.add_message::<ReceiveGamePacketEvent>()
            .init_resource::<Unread>()
            .add_observer(|spawned: On<Add<LocalEntity>>, mut commands: Commands| {
                commands.entity(spawned.entity).insert(Told::default());
            })
            .add_systems(Update, read_packets);
    }
}

/// The packets that tell of a scoreboard or end one, by azalea's names, and
/// what one of that name says though nobody could read it.
const TELLS: [(&str, Lost); 7] = [
    ("login", Lost::Beginning),
    ("start_configuration", Lost::Beginning),
    ("set_objective", Lost::Packet(BoardPacket::Objective)),
    ("set_score", Lost::Packet(BoardPacket::Score)),
    ("reset_score", Lost::Packet(BoardPacket::ScoreReset)),
    ("set_display_objective", Lost::Packet(BoardPacket::Slot)),
    ("set_player_team", Lost::Packet(BoardPacket::Team)),
];

/// What a packet nobody could read says all the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lost {
    /// It changed something on the board.
    Packet(BoardPacket),
    /// Another server's board begins: its name alone says that.
    Beginning,
    /// Nothing: it may have been any packet.
    Any,
}

impl Lost {
    /// What the packet `name` may have told; one without a name may have been
    /// any. `None` if it says nothing of a scoreboard.
    fn named(name: Option<&str>) -> Option<Self> {
        let Some(name) = name else {
            return Some(Self::Any);
        };
        TELLS
            .iter()
            .find_map(|(told, lost)| (*told == name).then_some(*lost))
    }
}

/// Whether the place of an unread packet with this name matters among the
/// packets that were read; one without a name may have been any of them.
pub(crate) fn placed(name: Option<&str>) -> bool {
    Lost::named(name).is_some()
}

/// Reads the frame's packets for the bot's board, in the order they came, and
/// in their places among them the ones azalea couldn't read ([`Unread`]),
/// which are its one bot's.
fn read_packets(
    mut packets: MessageReader<ReceiveGamePacketEvent>,
    unread: Res<Unread>,
    mut bots: Query<&'static mut Told, With<LocalEntity>>,
) {
    let mut lost = unread.into_inner().places().peekable();
    for (before, received) in packets.read().enumerate() {
        read_lost(&mut lost, before, &mut bots);
        if let Ok(mut told) = bots.get_mut(received.entity) {
            told.hears(&received.packet);
        }
    }
    read_lost(&mut lost, usize::MAX, &mut bots);
}

/// The packets azalea couldn't read that came before the frame's game packet
/// `until`.
fn read_lost<'a>(
    lost: &mut Peekable<impl Iterator<Item = (usize, Option<&'a str>)>>,
    until: usize,
    bots: &mut Query<&'static mut Told, With<LocalEntity>>,
) {
    while let Some((_, name)) = lost.next_if(|(before, _)| *before <= until) {
        let Some(lost) = Lost::named(name) else {
            continue;
        };
        for mut told in &mut *bots {
            told.loses(lost);
        }
    }
}

impl Told {
    fn hears(&mut self, packet: &ClientboundGamePacket) {
        match packet {
            // Another game's, whose server hasn't said anything yet.
            ClientboundGamePacket::Login(_) | ClientboundGamePacket::StartConfiguration(_) => {
                self.0 = Board::default();
            }
            ClientboundGamePacket::SetObjective(objective) => self.apply(of_objective(objective)),
            ClientboundGamePacket::SetScore(score) => self.apply(of_score(score)),
            ClientboundGamePacket::ResetScore(reset) => self.apply(BoardUpdate::ScoreReset {
                owner: &reset.owner,
                objective: reset.objective_name.as_deref(),
            }),
            ClientboundGamePacket::SetDisplayObjective(shown) => {
                if let Some(slot) = sidebar_slot(shown.slot) {
                    let name = shown.objective_name.as_str();
                    self.apply(BoardUpdate::Slot {
                        slot,
                        // An empty name takes away what's there.
                        objective: Some(name).filter(|name| !name.is_empty()),
                    });
                }
            }
            ClientboundGamePacket::SetPlayerTeam(team) => self.apply(of_team(team)),
            _ => {}
        }
    }

    fn apply(&mut self, update: BoardUpdate<'_>) {
        let had_dropped = self.0.dropped() > 0;
        self.0.apply(update);
        if !had_dropped && self.0.dropped() > 0 {
            debug!("the server's scoreboard is larger than the bot keeps: some of it is left out");
        }
    }

    fn loses(&mut self, lost: Lost) {
        match lost {
            Lost::Packet(packet) => self.0.unread(packet),
            Lost::Beginning => self.0 = Board::default(),
            Lost::Any => self.0 = Board::not_known(),
        }
    }
}

fn of_objective(told: &ClientboundSetObjective) -> BoardUpdate<'_> {
    let objective = told.objective_name.as_str();
    match &told.method {
        ObjectiveMethod::Add { number_format, .. } => BoardUpdate::ObjectiveAdded {
            objective,
            format: number_format.as_ref().map_or_default(format_of),
        },
        ObjectiveMethod::Change { number_format, .. } => BoardUpdate::ObjectiveChanged {
            objective,
            format: number_format.as_ref().map_or_default(format_of),
        },
        ObjectiveMethod::Remove => BoardUpdate::ObjectiveRemoved { objective },
    }
}

fn of_score(told: &ClientboundSetScore) -> BoardUpdate<'_> {
    BoardUpdate::Score {
        objective: &told.objective_name,
        owner: &told.owner,
        // A signed number, which azalea reads as an unsigned one.
        score: told.score.cast_signed(),
        name: told.display.as_ref().map(hud_text),
        format: told.number_format.as_ref().map(format_of),
    }
}

fn of_team(told: &ClientboundSetPlayerTeam) -> BoardUpdate<'_> {
    let team = told.name.as_str();
    match &told.method {
        TeamMethod::Add((look, members)) => BoardUpdate::TeamAdded {
            team,
            look: look_of(look),
            members,
        },
        TeamMethod::Remove => BoardUpdate::TeamRemoved { team },
        TeamMethod::Change(look) => BoardUpdate::TeamChanged {
            team,
            look: look_of(look),
        },
        TeamMethod::Join(members) => BoardUpdate::TeamJoined { team, members },
        TeamMethod::Leave(members) => BoardUpdate::TeamLeft { team, members },
    }
}

fn look_of(told: &Parameters) -> TeamLook {
    TeamLook {
        prefix: hud_text(&told.player_prefix),
        suffix: hud_text(&told.player_suffix),
        color: told.color.and_then(team_color),
    }
}

fn format_of(told: &number_formatting::NumberFormat) -> NumberFormat {
    match told {
        number_formatting::NumberFormat::Blank => NumberFormat::Blank,
        number_formatting::NumberFormat::Styled { style } => {
            if Look::default().with(style).is_read_as_written() {
                NumberFormat::Plain
            } else {
                NumberFormat::Masked
            }
        }
        number_formatting::NumberFormat::Fixed { value } => NumberFormat::Fixed(hud_text(value)),
    }
}

/// The sidebar an objective is shown in there; `None` for a place that is
/// none.
const fn sidebar_slot(slot: DisplaySlot) -> Option<SidebarSlot> {
    Some(SidebarSlot::Team(match slot {
        DisplaySlot::List | DisplaySlot::BelowName => return None,
        DisplaySlot::Sidebar => return Some(SidebarSlot::Everyone),
        DisplaySlot::TeamBlack => TeamColor::Black,
        DisplaySlot::TeamDarkBlue => TeamColor::DarkBlue,
        DisplaySlot::TeamDarkGreen => TeamColor::DarkGreen,
        DisplaySlot::TeamDarkAqua => TeamColor::DarkAqua,
        DisplaySlot::TeamDarkRed => TeamColor::DarkRed,
        DisplaySlot::TeamDarkPurple => TeamColor::DarkPurple,
        DisplaySlot::TeamGold => TeamColor::Gold,
        DisplaySlot::TeamGray => TeamColor::Gray,
        DisplaySlot::TeamDarkGray => TeamColor::DarkGray,
        DisplaySlot::TeamBlue => TeamColor::Blue,
        DisplaySlot::TeamGreen => TeamColor::Green,
        DisplaySlot::TeamAqua => TeamColor::Aqua,
        DisplaySlot::TeamRed => TeamColor::Red,
        DisplaySlot::TeamLightPurple => TeamColor::LightPurple,
        DisplaySlot::TeamYellow => TeamColor::Yellow,
        DisplaySlot::TeamWhite => TeamColor::White,
    }))
}

/// `None` for what is a style and no colour: such a team has no sidebar of
/// its own.
const fn team_color(told: ChatFormatting) -> Option<TeamColor> {
    Some(match told {
        ChatFormatting::Black => TeamColor::Black,
        ChatFormatting::DarkBlue => TeamColor::DarkBlue,
        ChatFormatting::DarkGreen => TeamColor::DarkGreen,
        ChatFormatting::DarkAqua => TeamColor::DarkAqua,
        ChatFormatting::DarkRed => TeamColor::DarkRed,
        ChatFormatting::DarkPurple => TeamColor::DarkPurple,
        ChatFormatting::Gold => TeamColor::Gold,
        ChatFormatting::Gray => TeamColor::Gray,
        ChatFormatting::DarkGray => TeamColor::DarkGray,
        ChatFormatting::Blue => TeamColor::Blue,
        ChatFormatting::Green => TeamColor::Green,
        ChatFormatting::Aqua => TeamColor::Aqua,
        ChatFormatting::Red => TeamColor::Red,
        ChatFormatting::LightPurple => TeamColor::LightPurple,
        ChatFormatting::Yellow => TeamColor::Yellow,
        ChatFormatting::White => TeamColor::White,
        ChatFormatting::Obfuscated
        | ChatFormatting::Strikethrough
        | ChatFormatting::Bold
        | ChatFormatting::Underline
        | ChatFormatting::Italic
        | ChatFormatting::Reset => return None,
    })
}

/// The sidebar `bot` would see right now. Nothing is known of a bot that
/// isn't in a world.
#[must_use]
pub(crate) fn read(world: &World, bot: Entity) -> Sidebar {
    // While the server configures the bot anew it's in no world.
    if world.get::<InGameState>(bot).is_none() {
        return Sidebar::not_known();
    }
    // Its team picks its sidebar, and a team knows its members by name.
    match (
        world.get::<Told>(bot),
        world.get::<GameProfileComponent>(bot),
    ) {
        (Some(told), Some(profile)) => told.0.sidebar(&profile.name),
        _ => Sidebar::not_known(),
    }
}

/// What a player sees of a sidebar behind `packet`, on a board that knows
/// everything the packet names: its objective in the slot it names, with one
/// line, its owner's, in its team. On an empty board most packets change
/// nothing. `None` for one that tells of no scoreboard. Only the fuzz targets
/// ask (ADR-0030).
#[cfg(any(test, feature = "fuzzing"))]
#[must_use]
pub(crate) fn behind(packet: &ClientboundGamePacket) -> Option<Sidebar> {
    let (mut objective, mut owner, mut team) = ("objective", "owner", "team");
    let mut slot = SidebarSlot::Everyone;
    let mut is_member = true;
    match packet {
        ClientboundGamePacket::SetObjective(told) => objective = &told.objective_name,
        ClientboundGamePacket::SetScore(told) => {
            (objective, owner) = (&told.objective_name, &told.owner);
        }
        ClientboundGamePacket::ResetScore(told) => {
            objective = told.objective_name.as_deref().unwrap_or(objective);
            owner = &told.owner;
        }
        ClientboundGamePacket::SetDisplayObjective(told) => {
            if !told.objective_name.is_empty() {
                objective = &told.objective_name;
            }
            slot = sidebar_slot(told.slot).unwrap_or(slot);
        }
        ClientboundGamePacket::SetPlayerTeam(told) => {
            team = &told.name;
            let named = match &told.method {
                TeamMethod::Add((_, members))
                | TeamMethod::Join(members)
                | TeamMethod::Leave(members) => members.first(),
                TeamMethod::Remove | TeamMethod::Change(_) => None,
            };
            owner = named.map_or(owner, String::as_str);
            // Whom the packet puts into the team isn't in it yet, so that it
            // changes something. Where it names nobody, what it says of the
            // team is drawn around the owner all the same.
            is_member = named.is_none() || matches!(told.method, TeamMethod::Leave(_));
        }
        _ => return None,
    }
    let members: Vec<String> = is_member.then(|| owner.to_owned()).into_iter().collect();
    let shown = || BoardUpdate::Slot {
        slot,
        objective: Some(objective),
    };
    let line = || BoardUpdate::Score {
        objective,
        owner,
        score: 1,
        name: None,
        format: None,
    };
    let mut told = Told::default();
    for update in [
        BoardUpdate::TeamAdded {
            team,
            look: TeamLook {
                prefix: hud_text(&"Money ".into()),
                suffix: hud_text(&"".into()),
                color: match slot {
                    SidebarSlot::Team(color) => Some(color),
                    SidebarSlot::Everyone => None,
                },
            },
            members: &members,
        },
        BoardUpdate::ObjectiveAdded {
            objective,
            format: NumberFormat::Plain,
        },
        shown(),
        line(),
    ] {
        told.apply(update);
    }
    told.hears(packet);
    if matches!(packet, ClientboundGamePacket::SetObjective(_)) {
        // One that begins anew is shown nowhere and has no lines, so that its
        // format would show on none.
        told.apply(shown());
        told.apply(line());
    }
    Some(told.0.sidebar(owner))
}

#[cfg(test)]
mod tests;
