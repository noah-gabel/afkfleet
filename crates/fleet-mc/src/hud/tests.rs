//! A bot's sidebar on its App, told by packets as bytes through azalea's own
//! reader (Plan.md P18.11).

use azalea::connection::RawConnection;
use azalea::core::entity_id::MinecraftEntityId;
use azalea::core::objectives::ObjectiveCriteria;
use azalea::entity::indexing::EntityUuidIndex;
use azalea::packet::game::{DeathEvent, WorldLoadedEvent};
use azalea::protocol::packets::ConnectionProtocol;
use azalea::protocol::packets::game::c_set_player_team::{CollisionRule, NameTagVisibility};
use azalea::protocol::packets::game::{
    ClientboundResetScore, ClientboundSetDisplayObjective, ClientboundStartConfiguration,
};
use azalea::{FormattedText, chat::style::Style};
use fleet_core::hud::{Label, SidebarLine, Value, ValueKind, ValueRead};
use fleet_core::script::menu::ServerText;
use fleet_testkit::log_capture;
use rstest::rstest;

use super::*;
use crate::testing::{Written, login, mark, respawn, sent, sent_with};
use crate::unread::UnreadPlugin;

const ME: &str = "AfkBot1";

/// An App whose bot is in the game and keeps its sidebar. The server's
/// packets come as bytes: azalea's own reader reads them, or can't.
struct Scene {
    app: App,
    bot: Entity,
}

impl Scene {
    fn new() -> Self {
        let mut app = App::new();
        app.add_message::<DeathEvent>()
            .add_message::<azalea::packet::config::ReceiveConfigPacketEvent>()
            .add_message::<azalea::packet::login::ReceiveLoginPacketEvent>()
            .add_message::<WorldLoadedEvent>()
            .init_resource::<EntityUuidIndex>();
        app.add_plugins((
            azalea::connection::ConnectionPlugin,
            UnreadPlugin {
                placed: crate::connector::placed,
            },
            HudPlugin,
        ));
        // Its type is left to inference, as in the live facts' tests.
        let mut profile = GameProfileComponent(any());
        ME.clone_into(&mut profile.0.name);
        let bot = app
            .world_mut()
            .spawn((
                LocalEntity,
                profile,
                RawConnection::new_networkless(ConnectionProtocol::Game),
                InGameState,
            ))
            .id();
        app.update();
        Self { app, bot }
    }

    /// A bot that sees `lines`, top first.
    fn showing(lines: &[[ClientboundGamePacket; 2]]) -> Self {
        let mut scene = Self::new();
        scene.frame(&[added("hud", None), shows(DisplaySlot::Sidebar, "hud")]);
        for line in lines {
            scene.frame(line);
        }
        scene
    }

    /// A bot that sees one line, `Money 5M`: `line1`'s of the team `t1`.
    fn with_money() -> Self {
        Self::showing(&[money("5M")])
    }

    /// A frame that brings `packets`.
    fn frame(&mut self, packets: &[ClientboundGamePacket]) {
        self.bytes(packets.iter().map(sent));
    }

    /// A frame that brings these bytes, a packet each.
    fn bytes(&mut self, packets: impl IntoIterator<Item = Vec<u8>>) {
        self.app
            .world_mut()
            .get_mut::<RawConnection>(self.bot)
            .unwrap()
            .injected_clientbound_packets
            .extend(packets.into_iter().map(Vec::into_boxed_slice));
        self.app.update();
    }

    /// A frame of which only fleet-mc hears, for a packet azalea's own
    /// handler needs more of a session for than this App has.
    fn hears(&mut self, entity: Entity, packet: ClientboundGamePacket) {
        crate::testing::receive(&mut self.app, entity, packet);
        self.app.update();
    }

    fn sidebar(&self) -> Sidebar {
        read(self.app.world(), self.bot)
    }

    /// Each line as it's shown, its number behind a bar; `?` for one that
    /// isn't known.
    fn lines(&self) -> Vec<String> {
        lines_of(&self.sidebar())
    }

    fn money(&self) -> ValueRead {
        let money = Label::try_new("Money").unwrap();
        self.sidebar()
            .read(&money, ValueKind::Amount { mark: None })
    }
}

/// azalea's handlers and fleet-mc read only the profile's name.
fn any<T: Default>() -> T {
    T::default()
}

fn lines_of(sidebar: &Sidebar) -> Vec<String> {
    let lines = sidebar.lines().expect("the sidebar is known");
    lines.iter().map(written).collect()
}

fn written(line: &SidebarLine) -> String {
    match line {
        SidebarLine::Shown { text, number } if number.as_str().is_empty() => {
            text.as_str().to_owned()
        }
        SidebarLine::Shown { text, number } => format!("{}|{}", text.as_str(), number.as_str()),
        SidebarLine::Coordinates => "(coordinates)".to_owned(),
        SidebarLine::NotKnown => "?".to_owned(),
    }
}

/// The number a read gave for certain.
fn amount(read: &ValueRead) -> Option<f64> {
    match read {
        ValueRead::Read {
            value: Value::Amount(amount),
            ..
        } => Some(*amount),
        _ => None,
    }
}

/// Server text from its JSON form.
fn text(json: &str) -> FormattedText {
    serde_json::from_str(json).unwrap()
}

fn fixed(json: &str) -> number_formatting::NumberFormat {
    number_formatting::NumberFormat::Fixed { value: text(json) }
}

fn styled(font: Option<&str>) -> number_formatting::NumberFormat {
    let mut style = Style::new();
    style.font = font.map(str::to_owned);
    number_formatting::NumberFormat::Styled { style }
}

fn masked(obfuscated: bool, strikethrough: bool) -> number_formatting::NumberFormat {
    let mut style = Style::new();
    style.obfuscated = Some(obfuscated);
    style.strikethrough = Some(strikethrough);
    number_formatting::NumberFormat::Styled { style }
}

const BLANK: number_formatting::NumberFormat = number_formatting::NumberFormat::Blank;

fn objective(name: &str, method: ObjectiveMethod) -> ClientboundGamePacket {
    ClientboundGamePacket::SetObjective(ClientboundSetObjective {
        objective_name: name.to_owned(),
        method,
    })
}

fn added(name: &str, format: Option<number_formatting::NumberFormat>) -> ClientboundGamePacket {
    objective(
        name,
        ObjectiveMethod::Add {
            display_name: FormattedText::from("Lobby"),
            render_type: ObjectiveCriteria::Integer,
            number_format: format,
        },
    )
}

fn changed(name: &str, format: Option<number_formatting::NumberFormat>) -> ClientboundGamePacket {
    objective(
        name,
        ObjectiveMethod::Change {
            display_name: FormattedText::from("Lobby"),
            render_type: ObjectiveCriteria::Integer,
            number_format: format,
        },
    )
}

/// `objective`, shown in `slot`; an empty name shows nothing there.
fn shows(slot: DisplaySlot, objective: &str) -> ClientboundGamePacket {
    ClientboundGamePacket::SetDisplayObjective(ClientboundSetDisplayObjective {
        slot,
        objective_name: objective.to_owned(),
    })
}

fn score(
    owner: &str,
    score: i32,
    display: Option<FormattedText>,
    number_format: Option<number_formatting::NumberFormat>,
) -> ClientboundGamePacket {
    score_in("hud", owner, score, display, number_format)
}

fn score_in(
    objective: &str,
    owner: &str,
    score: i32,
    display: Option<FormattedText>,
    number_format: Option<number_formatting::NumberFormat>,
) -> ClientboundGamePacket {
    ClientboundGamePacket::SetScore(ClientboundSetScore {
        owner: owner.to_owned(),
        objective_name: objective.to_owned(),
        score: score.cast_unsigned(),
        display,
        number_format,
    })
}

fn reset(owner: &str, objective: Option<&str>) -> ClientboundGamePacket {
    ClientboundGamePacket::ResetScore(ClientboundResetScore {
        owner: owner.to_owned(),
        objective_name: objective.map(str::to_owned),
    })
}

fn team(name: &str, method: TeamMethod) -> ClientboundGamePacket {
    ClientboundGamePacket::SetPlayerTeam(ClientboundSetPlayerTeam {
        name: name.to_owned(),
        method,
    })
}

/// What a team draws around its members' names.
fn around(
    prefix: FormattedText,
    suffix: FormattedText,
    color: Option<ChatFormatting>,
) -> Parameters {
    Parameters {
        display_name: FormattedText::from("the team's own name"),
        player_prefix: prefix,
        player_suffix: suffix,
        nametag_visibility: NameTagVisibility::Always,
        collision_rule: CollisionRule::Always,
        color,
        options: 0,
    }
}

fn members(names: &[&str]) -> Vec<String> {
    names.iter().map(|&name| name.to_owned()).collect()
}

fn team_added(name: &str, prefix: &str, suffix: &str, owners: &[&str]) -> ClientboundGamePacket {
    let look = around(prefix.into(), suffix.into(), None);
    team(name, TeamMethod::Add((look, members(owners))))
}

fn team_changed(name: &str, prefix: &str) -> ClientboundGamePacket {
    team(
        name,
        TeamMethod::Change(around(prefix.into(), "".into(), None)),
    )
}

/// The line of the owner `§1`, whose team draws `Money ` and `value`.
fn money(value: &str) -> [ClientboundGamePacket; 2] {
    [
        team_added("t1", "Money ", value, &["§1"]),
        score("§1", 9, None, Some(BLANK)),
    ]
}

fn start_configuration() -> ClientboundGamePacket {
    ClientboundGamePacket::StartConfiguration(ClientboundStartConfiguration {})
}

/// `packet` cut off after its ID: azalea reads which one it is, and nothing
/// of what it says.
fn cut(packet: &ClientboundGamePacket) -> Vec<u8> {
    let mut bytes = sent(packet);
    let of_the_id = if bytes[0] & 0x80 == 0 { 1 } else { 2 };
    bytes.truncate(of_the_id);
    bytes
}

/// `packet` with a byte too many, which azalea refuses in a build with debug
/// assertions (`unread`): one that says nothing but its name can't be cut.
fn longer(packet: &ClientboundGamePacket) -> Vec<u8> {
    let mut bytes = sent(packet);
    bytes.push(0);
    bytes
}

// --- What the fuzz targets read ---

/// Each of the five reaches the board and changes what's seen there. Before
/// it, the board has the line `Money owner|1`: a team's prefix, its owner and
/// its score.
#[rstest]
#[case::an_objective(changed("money", Some(fixed(r#""5M""#))), &["Money owner|5M"])]
#[case::an_objective_begun_anew(added("money", Some(fixed(r#""5M""#))), &["Money owner|5M"])]
#[case::an_objective_removed(objective("money", ObjectiveMethod::Remove), &[])]
#[case::a_score(score_in("money", "a", 5, Some("5M".into()), Some(BLANK)), &["Money 5M"])]
#[case::a_reset(reset("a", Some("money")), &[])]
#[case::a_reset_of_every_score(reset("a", None), &[])]
#[case::a_slot(shows(DisplaySlot::Sidebar, "money"), &["Money owner|1"])]
#[case::a_slot_emptied(shows(DisplaySlot::Sidebar, ""), &[])]
#[case::a_teams_slot(shows(DisplaySlot::TeamRed, "money"), &["Money owner|1"])]
#[case::a_teams_slot_emptied(shows(DisplaySlot::TeamRed, ""), &[])]
#[case::a_team_begun(team_added("line", "Stars ", "!", &["5M"]), &["Stars 5M!|1"])]
#[case::a_team_begun_with_nobody(team_added("line", "Stars ", "!", &[]), &["Stars owner!|1"])]
#[case::a_teams_look(team_changed("line", "Stars "), &["Stars owner|1"])]
#[case::a_team_joined(team("line", TeamMethod::Join(members(&["5M"]))), &["Money 5M|1"])]
#[case::a_team_joined_by_nobody(team("line", TeamMethod::Join(Vec::new())), &["Money owner|1"])]
#[case::a_team_left(team("line", TeamMethod::Leave(members(&["5M"]))), &["5M|1"])]
#[case::a_team_removed(team("line", TeamMethod::Remove), &["owner|1"])]
fn a_packet_is_read_on_a_board_that_knows_what_it_names(
    #[case] packet: ClientboundGamePacket,
    #[case] seen: &[&str],
) {
    let sidebar = behind(&packet).expect("it tells of a scoreboard");

    assert_eq!(lines_of(&sidebar), seen);
}

#[test]
fn a_packet_that_tells_of_no_scoreboard_is_read_on_none() {
    assert_eq!(behind(&start_configuration()), None);
}

// --- What a line is made of ---

#[test]
fn a_server_that_shows_no_sidebar_shows_nothing() {
    let mut scene = Scene::new();
    assert_eq!(scene.sidebar().lines(), Some(Vec::new()));

    // One that's told of, and shown nowhere.
    scene.frame(&[added("hud", None), score("Money 5M", 1, None, None)]);

    assert_eq!(scene.sidebar().lines(), Some(Vec::new()));
    assert_eq!(scene.money(), ValueRead::Missing);
}

/// Every way a server has to build a line (`docs/spikes/S5.md`).
#[rstest]
#[case::the_owners_name(vec![score("Money 5M", 1, None, None)], "Money 5M|1")]
#[case::the_entrys_name(
    vec![score("a", 1, Some(text(r#"{"text":"Money ","extra":["5M"]}"#)), Some(BLANK))],
    "Money 5M"
)]
#[case::a_fixed_number(
    vec![score("a", 1, Some("Money".into()), Some(fixed(r#"{"text":"5","extra":["M"]}"#)))],
    "Money|5M"
)]
#[case::the_objectives_format(
    vec![changed("hud", Some(BLANK)), score("Money 5M", 1, None, None)],
    "Money 5M"
)]
#[case::a_teams_prefix_and_suffix(
    vec![team_added("t1", "Money ", "5M", &["§a§r"]), score("§a§r", 1, None, Some(BLANK))],
    "Money 5M"
)]
#[case::an_icon_in_front(
    vec![score("a", 1, Some(text(r#"{"text":"\uE123 Money 5M"}"#)), Some(BLANK))],
    "Money 5M"
)]
#[case::all_in_the_prefix(
    vec![
        team_added("t1", "  \u{E123} Money 5M  ", "", &["§0"]),
        score("§0", 1, None, Some(BLANK)),
    ],
    "Money 5M"
)]
fn a_line_is_read_however_a_server_builds_it(
    #[case] packets: Vec<ClientboundGamePacket>,
    #[case] line: &str,
) {
    let mut scene = Scene::showing(&[]);

    scene.frame(&packets);

    assert_eq!(scene.lines(), [line]);
    assert_eq!(amount(&scene.money()), Some(5e6), "{:?}", scene.money());
}

/// A server may hide what stands there, or cross out what no longer holds.
#[rstest]
#[case::by_a_code_in_the_owners_name(score("Money §k12345", 1, None, Some(BLANK)))]
#[case::by_a_code_in_a_text(score("a", 1, Some("Money §m12345".into()), Some(BLANK)))]
#[case::by_a_style(score(
    "a",
    1,
    Some(text(r#"{"text":"Money ","extra":[{"text":"00000","obfuscated":true}]}"#)),
    Some(BLANK),
))]
#[case::in_the_numbers_place(score(
    "Money",
    1,
    None,
    Some(fixed(r#"{"text":"500","strikethrough":true}"#)),
))]
fn an_amount_a_player_doesnt_read_as_written_is_the_servers_own_text(
    #[case] line: ClientboundGamePacket,
) {
    let mut scene = Scene::showing(&[]);

    scene.frame(&[line]);

    let own = ServerText::clean("□", ValueRead::MAX_CHARS);
    assert_eq!(scene.money(), ValueRead::OwnText(own));
}

/// The score is a signed number that goes over the wire as an unsigned one.
#[rstest]
#[case::below_zero(-5, None, "Kills|-5")]
#[case::the_least(i32::MIN, None, "Kills|-2147483648")]
#[case::in_a_style(7, Some(styled(None)), "Kills|7")]
#[case::in_a_font_of_the_servers(17, Some(styled(Some("example:digits"))), "Kills|□")]
#[case::obfuscated(17, Some(masked(true, false)), "Kills|□")]
#[case::struck_through(17, Some(masked(false, true)), "Kills|□")]
#[case::neither(17, Some(masked(false, false)), "Kills|17")]
fn a_score_is_shown_as_its_format_says(
    #[case] value: i32,
    #[case] format: Option<number_formatting::NumberFormat>,
    #[case] line: &str,
) {
    let mut scene = Scene::showing(&[]);

    scene.frame(&[score("Kills", value, None, format)]);

    assert_eq!(scene.lines(), [line]);
}

#[test]
fn the_highest_score_is_on_top() {
    let mut scene = Scene::showing(&[]);

    scene.frame(&[
        score("low", -3, None, Some(BLANK)),
        score("high", 12, None, Some(BLANK)),
        score("middle", 0, None, Some(BLANK)),
    ]);

    assert_eq!(scene.lines(), ["high", "middle", "low"]);
}

// --- What changes ---

#[test]
fn a_value_that_changes_is_the_new_one() {
    let mut scene = Scene::with_money();
    assert_eq!(amount(&scene.money()), Some(5e6));

    scene.frame(&[team_changed("t1", "Money 6M")]);

    assert_eq!(scene.lines(), ["Money 6M"]);
    assert_eq!(amount(&scene.money()), Some(6e6));
}

#[rstest]
#[case::its_reset(reset("§1", Some("hud")))]
#[case::a_reset_of_all(reset("§1", None))]
#[case::the_objectives_end(objective("hud", ObjectiveMethod::Remove))]
#[case::nothing_shown(shows(DisplaySlot::Sidebar, ""))]
fn a_line_that_goes_is_gone(#[case] packet: ClientboundGamePacket) {
    let mut scene = Scene::with_money();
    assert_eq!(scene.lines(), ["Money 5M"]);

    scene.frame(&[packet]);

    assert_eq!(scene.lines(), Vec::<String>::new());
    assert_eq!(scene.money(), ValueRead::Missing);
}

/// The entry stays, without what its team drew around it.
#[rstest]
#[case::the_teams_end(team("t1", TeamMethod::Remove))]
#[case::the_owner_leaves(team("t1", TeamMethod::Leave(members(&["§1"]))))]
#[case::the_owner_joins_another(team("t2", TeamMethod::Join(members(&["§1"]))))]
fn an_owner_without_its_team_shows_nothing_of_it(#[case] packet: ClientboundGamePacket) {
    let mut scene = Scene::with_money();
    scene.frame(&[team_added("t2", "", "", &[])]);

    scene.frame(&[packet]);

    assert_eq!(scene.lines(), [""]);
}

/// A team's colour picks its members' sidebar, for the bot by its name.
#[rstest]
#[case(ChatFormatting::Black, DisplaySlot::TeamBlack)]
#[case(ChatFormatting::DarkBlue, DisplaySlot::TeamDarkBlue)]
#[case(ChatFormatting::DarkGreen, DisplaySlot::TeamDarkGreen)]
#[case(ChatFormatting::DarkAqua, DisplaySlot::TeamDarkAqua)]
#[case(ChatFormatting::DarkRed, DisplaySlot::TeamDarkRed)]
#[case(ChatFormatting::DarkPurple, DisplaySlot::TeamDarkPurple)]
#[case(ChatFormatting::Gold, DisplaySlot::TeamGold)]
#[case(ChatFormatting::Gray, DisplaySlot::TeamGray)]
#[case(ChatFormatting::DarkGray, DisplaySlot::TeamDarkGray)]
#[case(ChatFormatting::Blue, DisplaySlot::TeamBlue)]
#[case(ChatFormatting::Green, DisplaySlot::TeamGreen)]
#[case(ChatFormatting::Aqua, DisplaySlot::TeamAqua)]
#[case(ChatFormatting::Red, DisplaySlot::TeamRed)]
#[case(ChatFormatting::LightPurple, DisplaySlot::TeamLightPurple)]
#[case(ChatFormatting::Yellow, DisplaySlot::TeamYellow)]
#[case(ChatFormatting::White, DisplaySlot::TeamWhite)]
fn the_sidebar_of_the_bots_team_is_the_one_it_sees(
    #[case] color: ChatFormatting,
    #[case] slot: DisplaySlot,
) {
    let mut scene = Scene::with_money();
    scene.frame(&[
        added("teams", Some(BLANK)),
        score_in("teams", "Money 7M", 1, None, None),
        shows(slot, "teams"),
    ]);
    assert_eq!(scene.lines(), ["Money 5M"], "the bot is in no team");

    let look = around("".into(), "".into(), Some(color));
    scene.frame(&[team("mine", TeamMethod::Add((look, members(&[ME]))))]);

    assert_eq!(scene.lines(), ["Money 7M"]);
}

/// No team has a sidebar for a style.
#[rstest]
#[case(ChatFormatting::Obfuscated)]
#[case(ChatFormatting::Strikethrough)]
#[case(ChatFormatting::Bold)]
#[case(ChatFormatting::Underline)]
#[case(ChatFormatting::Italic)]
#[case(ChatFormatting::Reset)]
fn a_team_without_a_colour_sees_everybodys_sidebar(#[case] color: ChatFormatting) {
    let mut scene = Scene::with_money();
    let look = around("".into(), "".into(), Some(color));

    scene.frame(&[
        added("teams", None),
        shows(DisplaySlot::TeamWhite, "teams"),
        shows(DisplaySlot::TeamBlack, "teams"),
        team("mine", TeamMethod::Add((look, members(&[ME])))),
    ]);

    assert_eq!(scene.lines(), ["Money 5M"]);
}

#[rstest]
#[case::the_tab_list(DisplaySlot::List)]
#[case::below_a_name(DisplaySlot::BelowName)]
fn another_place_for_an_objective_is_no_sidebar(#[case] slot: DisplaySlot) {
    let mut scene = Scene::with_money();

    scene.frame(&[added("other", None), shows(slot, "other")]);
    assert_eq!(scene.lines(), ["Money 5M"]);

    scene.frame(&[shows(slot, "")]);
    assert_eq!(scene.lines(), ["Money 5M"]);
}

// --- A packet azalea couldn't read ---

/// What a server sends again until the line is whole.
fn money_again() -> Vec<ClientboundGamePacket> {
    let mut packets = vec![added("hud", None), shows(DisplaySlot::Sidebar, "hud")];
    packets.push(team("t1", TeamMethod::Remove));
    packets.extend(money("6M"));
    packets
}

/// A text with an icon in it, which azalea reads as nothing (ADR-0064): the
/// packet is lost, and with it a line that may have been another one.
#[rstest]
#[case::a_teams_prefix(team_changed("other", ""), "team")]
#[case::an_entrys_name(score("other", 1, Some(mark()), None), "score")]
#[case::a_fixed_number(
    score("other", 1, None, Some(number_formatting::NumberFormat::Fixed { value: mark() })),
    "score"
)]
#[case::an_objectives_title(
    objective("other", ObjectiveMethod::Add {
        display_name: mark(),
        render_type: ObjectiveCriteria::Integer,
        number_format: None,
    }),
    "objective"
)]
fn a_lost_text_makes_every_line_unsure_until_it_is_told_again(
    #[case] packet: ClientboundGamePacket,
    #[case] of: &str,
) {
    let mut scene = Scene::with_money();
    let packet = match packet {
        ClientboundGamePacket::SetPlayerTeam(_) => {
            team("other", TeamMethod::Change(around(mark(), "".into(), None)))
        }
        packet => packet,
    };

    scene.bytes([sent_with(&packet, &Written::Sprite.nbt())]);

    let read = scene.money();
    assert_eq!(read, ValueRead::NotKnown, "{of}");
    scene.frame(&money_again());
    assert_eq!(amount(&scene.money()), Some(6e6), "{of}");
    assert_eq!(scene.lines(), ["Money 6M"], "{of}");
}

/// Every packet that tells of a sidebar, known by its name alone; what makes
/// a line whole again is core's to say.
#[rstest]
#[case::an_objective(added("x", None), money_again())]
#[case::a_score(score("x", 1, None, None), vec![score("§1", 9, None, Some(BLANK))])]
#[case::a_reset(reset("x", None), vec![score("§1", 9, None, Some(BLANK))])]
#[case::a_slot(shows(DisplaySlot::List, ""), vec![shows(DisplaySlot::Sidebar, "hud")])]
#[case::a_team(
    team("x", TeamMethod::Remove),
    vec![team_changed("t1", "Money 6M"), team("t1", TeamMethod::Join(members(&["§1"])))]
)]
fn a_packet_known_by_its_name_alone_unsettles_what_it_may_have_changed(
    #[case] packet: ClientboundGamePacket,
    #[case] again: Vec<ClientboundGamePacket>,
) {
    let mut scene = Scene::with_money();

    scene.bytes([cut(&packet)]);

    assert_eq!(scene.money(), ValueRead::NotKnown);
    scene.frame(&again);
    assert!(amount(&scene.money()).is_some(), "{:?}", scene.money());
}

/// Which objectives there are isn't known, and an empty name is still none.
#[test]
fn nothing_shown_is_known_behind_a_lost_objective() {
    let mut scene = Scene::with_money();
    scene.bytes([cut(&added("x", None))]);

    scene.frame(&[shows(DisplaySlot::Sidebar, "")]);

    assert_eq!(scene.sidebar().lines(), Some(Vec::new()));
}

/// A black shadow is what 896 of a server's 1,863 team packets had in the
/// spike's first run; azalea reads it since the pin's update (ADR-0064).
#[test]
fn a_text_with_a_dark_shadow_is_read() {
    let mut scene = Scene::with_money();
    let look = around(mark(), "".into(), None);

    scene.bytes([sent_with(
        &team("t1", TeamMethod::Change(look)),
        &Written::DarkShadow.nbt(),
    )]);

    assert_eq!(scene.lines(), ["x"]);
}

/// Its name alone says that another server's board begins, so what that one
/// tells is certain from its first word.
#[rstest]
#[case::a_login(cut(&login(MinecraftEntityId(7))))]
#[case::a_configurations_start(longer(&start_configuration()))]
fn a_beginning_nobody_could_read_is_one(#[case] packet: Vec<u8>) {
    let mut scene = Scene::with_money();
    assert_eq!(scene.lines(), ["Money 5M"]);

    scene.bytes([packet]);

    assert_eq!(scene.sidebar().lines(), Some(Vec::new()));
    assert_eq!(scene.money(), ValueRead::Missing);
    scene.frame(&money_again());
    assert_eq!(scene.lines(), ["Money 6M"]);
}

/// azalea doesn't know the packet's ID: it may have been any. Then nobody
/// knows either which team the bot is in, whose sidebar would win.
#[test]
fn a_packet_without_a_name_may_have_been_any() {
    let mut scene = Scene::with_money();

    scene.bytes([vec![0xff, 0x7f]]);

    assert_eq!(scene.sidebar(), Sidebar::not_known());
    scene.frame(&money_again());
    assert_eq!(scene.sidebar(), Sidebar::not_known());
    scene.frame(&[team_added("mine", "", "", &[ME])]);
    assert_eq!(amount(&scene.money()), Some(6e6));
}

/// A sidebar loses several a second on a server whose chat, tab list and
/// titles have icons: none of them says anything of it.
#[test]
fn a_lost_packet_of_something_else_changes_nothing() {
    let mut scene = Scene::with_money();

    scene.bytes([cut(&respawn())]);

    assert_eq!(scene.lines(), ["Money 5M"]);
}

/// What was told before a lost packet of the same frame may be old, and what
/// was told behind it isn't.
#[test]
fn a_lost_packet_has_its_place_among_a_frames_packets() {
    let lost = || cut(&score("x", 1, None, None));
    let told = || sent(&score("§1", 9, None, Some(BLANK)));
    let mut scene = Scene::with_money();

    scene.bytes([told(), lost()]);
    assert_eq!(scene.money(), ValueRead::NotKnown);

    scene.bytes([lost(), told()]);
    assert_eq!(amount(&scene.money()), Some(5e6));
}

// --- Between games ---

/// A proxy moves the bot: the last server's sidebar isn't the next one's.
#[rstest]
#[case::a_configurations_start(start_configuration())]
#[case::a_login_into_the_running_game(login(MinecraftEntityId(7)))]
fn the_next_servers_board_begins_anew(#[case] packet: ClientboundGamePacket) {
    let mut scene = Scene::with_money();
    let bot = scene.bot;
    assert_eq!(scene.lines(), ["Money 5M"]);

    scene.hears(bot, packet);

    assert_eq!(scene.sidebar().lines(), Some(Vec::new()));
    // Its own objective of the same name has none of the last one's lines.
    scene.frame(&[added("hud", None), shows(DisplaySlot::Sidebar, "hud")]);
    assert_eq!(scene.lines(), Vec::<String>::new());
}

/// A new board doubts nothing of what the last one had lost.
#[test]
fn a_lost_packet_ends_with_its_server() {
    let mut scene = Scene::with_money();
    let bot = scene.bot;
    scene.bytes([cut(&team("x", TeamMethod::Remove))]);

    scene.hears(bot, start_configuration());
    scene.frame(&money_again());

    assert_eq!(scene.lines(), ["Money 6M"]);
}

/// A vanilla client keeps its scoreboard over a death and a portal, and a
/// server doesn't tell it again.
#[test]
fn a_respawn_keeps_the_sidebar() {
    let mut scene = Scene::with_money();
    let bot = scene.bot;

    scene.hears(bot, respawn());

    assert_eq!(scene.lines(), ["Money 5M"]);
}

#[test]
fn a_bot_that_isnt_in_the_game_knows_of_no_sidebar() {
    let mut scene = Scene::with_money();
    let bot = scene.bot;

    scene
        .app
        .world_mut()
        .entity_mut(bot)
        .remove::<InGameState>();
    assert_eq!(scene.sidebar(), Sidebar::not_known());

    scene.app.world_mut().despawn(bot);
    assert_eq!(scene.sidebar(), Sidebar::not_known());
}

/// Which team is the bot's, only its name says.
#[test]
fn a_bot_without_a_name_knows_of_no_sidebar() {
    let mut scene = Scene::with_money();
    let bot = scene.bot;

    scene
        .app
        .world_mut()
        .entity_mut(bot)
        .remove::<GameProfileComponent>();

    assert_eq!(scene.sidebar(), Sidebar::not_known());
}

#[test]
fn another_entitys_packets_are_not_the_bots() {
    let mut scene = Scene::with_money();
    let other = scene.app.world_mut().spawn_empty().id();

    scene.hears(other, objective("hud", ObjectiveMethod::Remove));

    assert_eq!(scene.lines(), ["Money 5M"]);
}

// --- Bounds ---

/// A server's board is larger than the bot keeps: the log says so once, at
/// `debug`, and nothing of what the server wrote.
#[test]
fn a_board_beyond_the_bounds_is_said_once_without_a_word_of_the_servers() {
    const TARGET: &str = "fleet_mc::hud";
    log_capture::install().unwrap();
    let mut scene = Scene::with_money();
    let flood = |from: usize| -> Vec<ClientboundGamePacket> {
        (from..from + Board::MAX_ENTRIES)
            .map(|n| score(&format!("Word{n}"), 0, None, None))
            .collect()
    };

    scene.frame(&flood(0));
    scene.frame(&flood(Board::MAX_ENTRIES));

    assert_eq!(log_capture::count(TARGET, ""), 1);
    assert_eq!(log_capture::count_at(TARGET, tracing::Level::DEBUG, ""), 1);
    assert_eq!(log_capture::count(TARGET, "Word"), 0);
    // The bot's line is there still, and there may be more of them.
    assert_eq!(amount(&scene.money()), Some(5e6));
}
