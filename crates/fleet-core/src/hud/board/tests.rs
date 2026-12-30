//! The board's rules, bounds and doubts.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

use proptest::prelude::*;
use proptest::test_runner::TestRunner;
use rstest::rstest;

use super::super::text::Piece;
use super::super::{Label, SidebarLine, Value, ValueKind, ValueRead};
use super::*;
use crate::script::menu::ServerText;

/// The bot's own name.
const ME: &str = "AfkBot1";
/// The objective most tests show.
const HUD: &str = "hud";
/// An owner no player sees.
const UNSEEN: &str = "§a§r";

fn text(text: &str) -> HudText {
    [Piece::Text(text)].into_iter().collect()
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|&name| name.to_owned()).collect()
}

fn around(prefix: &str, suffix: &str) -> TeamLook {
    TeamLook {
        prefix: text(prefix),
        suffix: text(suffix),
        color: None,
    }
}

fn colored(color: TeamColor) -> TeamLook {
    TeamLook {
        color: Some(color),
        ..TeamLook::default()
    }
}

/// What a test tells a board, with fewer words.
trait Told {
    fn objective(&mut self, objective: &str, format: NumberFormat) -> &mut Self;
    fn shown(&mut self, slot: SidebarSlot, objective: Option<&str>) -> &mut Self;
    fn score(&mut self, objective: &str, owner: &str, score: i32) -> &mut Self;
    fn named(&mut self, owner: &str, score: i32, name: &str) -> &mut Self;
    fn reset(&mut self, owner: &str) -> &mut Self;
    fn team(&mut self, team: &str, look: TeamLook, members: &[&str]) -> &mut Self;
    fn change_team(&mut self, team: &str, look: TeamLook) -> &mut Self;
    fn join(&mut self, team: &str, members: &[&str]) -> &mut Self;
    fn leave(&mut self, team: &str, members: &[&str]) -> &mut Self;
}

impl Told for Board {
    fn objective(&mut self, objective: &str, format: NumberFormat) -> &mut Self {
        self.apply(BoardUpdate::ObjectiveAdded { objective, format });
        self
    }

    fn shown(&mut self, slot: SidebarSlot, objective: Option<&str>) -> &mut Self {
        self.apply(BoardUpdate::Slot { slot, objective });
        self
    }

    fn score(&mut self, objective: &str, owner: &str, score: i32) -> &mut Self {
        self.apply(BoardUpdate::Score {
            objective,
            owner,
            score,
            name: None,
            format: None,
        });
        self
    }

    fn named(&mut self, owner: &str, score: i32, name: &str) -> &mut Self {
        self.apply(BoardUpdate::Score {
            objective: HUD,
            owner,
            score,
            name: Some(text(name)),
            format: None,
        });
        self
    }

    fn reset(&mut self, owner: &str) -> &mut Self {
        self.apply(BoardUpdate::ScoreReset {
            owner,
            objective: Some(HUD),
        });
        self
    }

    fn team(&mut self, team: &str, look: TeamLook, members: &[&str]) -> &mut Self {
        self.apply(BoardUpdate::TeamAdded {
            team,
            look,
            members: &names(members),
        });
        self
    }

    fn change_team(&mut self, team: &str, look: TeamLook) -> &mut Self {
        self.apply(BoardUpdate::TeamChanged { team, look });
        self
    }

    fn join(&mut self, team: &str, members: &[&str]) -> &mut Self {
        self.apply(BoardUpdate::TeamJoined {
            team,
            members: &names(members),
        });
        self
    }

    fn leave(&mut self, team: &str, members: &[&str]) -> &mut Self {
        self.apply(BoardUpdate::TeamLeft {
            team,
            members: &names(members),
        });
        self
    }
}

/// A board that shows [`HUD`] to everyone, its numbers blank.
fn board() -> Board {
    let mut board = Board::default();
    board
        .objective(HUD, NumberFormat::Blank)
        .shown(SidebarSlot::Everyone, Some(HUD));
    board
}

/// The lines' texts and numbers a player reads; `?` for a line that isn't
/// known.
fn lines(board: &Board) -> Vec<String> {
    board
        .sidebar(ME)
        .lines()
        .expect("a sidebar that's known")
        .into_iter()
        .map(|line| match line {
            SidebarLine::Shown { text, number } if number.is_empty() => text.as_str().to_owned(),
            SidebarLine::Shown { text, number } => {
                format!("{} = {}", text.as_str(), number.as_str())
            }
            SidebarLine::Coordinates => "coordinates".to_owned(),
            SidebarLine::NotKnown => "?".to_owned(),
        })
        .collect()
}

/// What the board says of the amount behind `label`.
fn read(board: &Board, label: &str) -> ValueRead {
    let kind = ValueKind::Amount { mark: None };
    board
        .sidebar(ME)
        .read(&Label::try_new(label).unwrap(), kind)
}

fn amount(value: f64, text: &str) -> ValueRead {
    ValueRead::Read {
        value: Value::Amount(value),
        text: ServerText::clean(text, 64),
    }
}

#[test]
fn a_line_is_its_teams_prefix_its_name_and_its_teams_suffix() {
    let mut board = board();
    board
        .score(HUD, "§6Money 1M", 5)
        .named("line4", 4, "Stars 4")
        .team("t3", around(" \u{E101} Kills 3", " today"), &[UNSEEN])
        .score(HUD, UNSEEN, 3)
        .team("t2", around("Dea", "hs 2"), &["t"])
        .score(HUD, "t", 2)
        .team("t1", around("[", "]"), &["line1"])
        .named("line1", 1, "Clan Miners");

    assert_eq!(
        lines(&board),
        [
            "Money 1M",
            "Stars 4",
            "Kills 3 today",
            "Deaths 2",
            "[Clan Miners]"
        ]
    );
}

#[test]
fn a_score_is_drawn_as_its_entry_says_and_else_as_its_objective_does() {
    let mut board = Board::default();
    board
        .objective(HUD, NumberFormat::Fixed(text("each")))
        .shown(SidebarSlot::Everyone, Some(HUD))
        .score(HUD, "a", 5);
    for (owner, score, format) in [
        ("b", 4, NumberFormat::Plain),
        ("c", 3, NumberFormat::Blank),
        ("d", 2, NumberFormat::Fixed(text("270,30M"))),
        ("e", 1, NumberFormat::Masked),
    ] {
        board.apply(BoardUpdate::Score {
            objective: HUD,
            owner,
            score,
            name: None,
            format: Some(format),
        });
    }

    assert_eq!(
        lines(&board),
        ["a = each", "b = 4", "c", "d = 270,30M", "e = \u{25A1}"]
    );

    board.apply(BoardUpdate::ObjectiveChanged {
        objective: HUD,
        format: NumberFormat::Plain,
    });

    assert_eq!(lines(&board)[0], "a = 5");
}

#[test]
fn the_lines_are_in_the_games_order() {
    let mut board = board();
    board
        .score(HUD, "b", 1)
        .score(HUD, "C", 1)
        .score(HUD, "a", 1)
        .score(HUD, "low", -5)
        .score(HUD, "top", 9)
        .score(HUD, "#hidden", 100);

    assert_eq!(lines(&board), ["top", "a", "b", "C", "low"]);
}

#[test]
fn no_more_lines_are_shown_than_a_game_draws() {
    let mut board = board();
    for score in 0..20 {
        board.score(HUD, &format!("line {score}"), score);
    }

    let lines = lines(&board);

    assert_eq!(lines.len(), Sidebar::MAX_LINES);
    assert_eq!(lines[0], "line 19");
    assert_eq!(lines[14], "line 5");
    // A player doesn't see the sixteenth line.
    assert_eq!(read(&board, "line 4"), ValueRead::Missing);
}

#[test]
fn a_changed_line_is_the_new_one_alone() {
    let mut board = board();
    board.score(HUD, "Money 1M", 5).named("line", 4, "Stars 4");

    board
        .score(HUD, "Money 2M", 5)
        .reset("Money 1M")
        .named("line", 4, "Stars 5");

    assert_eq!(lines(&board), ["Money 2M", "Stars 5"]);
}

#[test]
fn an_owner_is_reset_in_one_objective_or_in_all() {
    let mut board = board();
    board
        .objective("other", NumberFormat::Blank)
        .score(HUD, "a", 1)
        .score("other", "a", 1);

    board.apply(BoardUpdate::ScoreReset {
        owner: "a",
        objective: Some("other"),
    });
    assert_eq!(lines(&board), ["a"]);

    board.apply(BoardUpdate::ScoreReset {
        owner: "a",
        objective: None,
    });
    assert_eq!(lines(&board), Vec::<String>::new());
}

#[test]
fn a_removed_objective_is_gone_from_where_it_was_shown() {
    let mut board = board();
    board.score(HUD, "a", 1);

    board.apply(BoardUpdate::ObjectiveRemoved { objective: HUD });
    assert_eq!(board.sidebar(ME), Sidebar::nothing());

    board.objective(HUD, NumberFormat::Blank);
    assert_eq!(board.sidebar(ME), Sidebar::nothing());
    board.shown(SidebarSlot::Everyone, Some(HUD));
    assert_eq!(lines(&board), Vec::<String>::new());
}

#[test]
fn a_sidebar_is_switched_off_and_to_another_objective() {
    let mut board = board();
    board
        .score(HUD, "a", 1)
        .objective("other", NumberFormat::Blank)
        .score("other", "b", 1);

    board.shown(SidebarSlot::Everyone, Some("other"));
    assert_eq!(lines(&board), ["b"]);

    board.shown(SidebarSlot::Everyone, None);
    assert_eq!(board.sidebar(ME), Sidebar::nothing());
    assert_eq!(read(&board, "Money"), ValueRead::Missing);
}

/// What names something the server never told of changes nothing, as in the
/// game.
#[test]
fn what_nobody_told_of_is_ignored() {
    let mut board = board();
    board
        .score(HUD, "a", 1)
        .score("nowhere", "b", 1)
        .change_team("nobody", around("x", ""))
        .join("nobody", &["a"])
        .leave("nobody", &["a"])
        .shown(SidebarSlot::Team(TeamColor::Red), Some("nowhere"));
    for update in [
        BoardUpdate::ObjectiveChanged {
            objective: "nowhere",
            format: NumberFormat::Plain,
        },
        BoardUpdate::ObjectiveRemoved {
            objective: "nowhere",
        },
        BoardUpdate::TeamRemoved { team: "nobody" },
        BoardUpdate::ScoreReset {
            owner: "b",
            objective: Some("nowhere"),
        },
    ] {
        board.apply(update);
    }

    assert_eq!(lines(&board), ["a"]);
    assert_eq!(board.dropped(), 0);
}

#[test]
fn an_owner_is_in_the_team_it_joined_last() {
    let mut board = board();
    board
        .score(HUD, "a", 1)
        .team("one", around("1", ""), &["a"])
        .team("two", around("2", ""), &[]);
    assert_eq!(lines(&board), ["1a"]);

    board.join("two", &["a"]);
    assert_eq!(lines(&board), ["2a"]);
    // It isn't in that one any more.
    board.leave("one", &["a"]);
    assert_eq!(lines(&board), ["2a"]);

    board.change_team("two", around("[", "]"));
    assert_eq!(lines(&board), ["[a]"]);

    board.leave("two", &["a"]);
    assert_eq!(lines(&board), ["a"]);
}

#[test]
fn a_removed_team_draws_nothing() {
    let mut board = board();
    board
        .score(HUD, "a", 1)
        .team("one", around("1", ""), &["a"]);

    board.apply(BoardUpdate::TeamRemoved { team: "one" });
    assert_eq!(lines(&board), ["a"]);

    // A new team of that name has none of the old one's members.
    board.team("one", around("1", ""), &[]);
    assert_eq!(lines(&board), ["a"]);
}

#[test]
fn the_sidebar_of_the_bots_team_wins() {
    let red = SidebarSlot::Team(TeamColor::Red);
    let mut board = board();
    board
        .score(HUD, "everyone's", 1)
        .objective("reds", NumberFormat::Blank)
        .score("reds", "the reds'", 1)
        .shown(red, Some("reds"));
    assert_eq!(lines(&board), ["everyone's"]);

    board.team("red", colored(TeamColor::Red), &[ME]);
    assert_eq!(lines(&board), ["the reds'"]);

    board.change_team("red", colored(TeamColor::Blue));
    assert_eq!(lines(&board), ["everyone's"]);

    board.change_team("red", colored(TeamColor::Red));
    board.shown(red, None);
    assert_eq!(lines(&board), ["everyone's"]);
}

/// A place lies on a board as it was sent, before anyone asks whether a line
/// reads as one.
#[test]
fn debugging_a_board_shows_no_text_of_the_servers() {
    let mut board = board();
    board
        .score(HUD, "Base 7531 64 -2468", 2)
        .named("one", 1, "Base 7531")
        .team("line", around("64", "-2468"), &["one"]);

    for printed in [format!("{board:?}"), format!("{board:#?}")] {
        for part in ["7531", "2468", "Base", HUD, "line"] {
            assert!(!printed.contains(part), "{printed}");
        }
        assert!(printed.contains("entries: 2"), "{printed}");
    }
}

#[test]
fn a_new_board_has_no_sidebar_and_one_not_known_says_so() {
    assert_eq!(Board::default().sidebar(ME), Sidebar::nothing());
    assert_eq!(Board::not_known().sidebar(ME), Sidebar::not_known());

    // What's told from there on is known.
    let mut board = Board::not_known();
    board
        .objective(HUD, NumberFormat::Blank)
        .score(HUD, "Money 5M", 1)
        .team("money", around("", ""), &["Money 5M"]);
    assert_eq!(read(&board, "Money"), ValueRead::NotKnown);
    board
        .shown(SidebarSlot::Everyone, Some(HUD))
        .team("mine", TeamLook::default(), &[ME]);
    assert_eq!(read(&board, "Money"), amount(5_000_000.0, "5M"));
}

/// What was lost, what the server tells after it, and what the board says of
/// the line about money then.
mod unread {
    use super::*;

    /// A board built as the user's server builds its own: a line's text is
    /// its team's prefix.
    fn by_teams() -> Board {
        let mut board = board();
        board
            .team("money", around("Money 1M", ""), &[UNSEEN])
            .score(HUD, UNSEEN, 2)
            .team("stars", around("Stars 5", ""), &["§b"])
            .score(HUD, "§b", 1);
        assert_eq!(read(&board, "Money"), amount(1_000_000.0, "1M"));
        board
    }

    /// A board whose lines are their entries' names.
    fn by_names() -> Board {
        let mut board = board();
        board
            .named("money", 2, "Money 1M")
            .named("stars", 1, "Stars 5");
        assert_eq!(read(&board, "Money"), amount(1_000_000.0, "1M"));
        board
    }

    #[rstest]
    #[case::an_objective(BoardPacket::Objective)]
    #[case::a_score(BoardPacket::Score)]
    #[case::a_reset(BoardPacket::ScoreReset)]
    #[case::a_team(BoardPacket::Team)]
    #[case::a_slot(BoardPacket::Slot)]
    fn an_unread_packet_ends_every_line_it_may_have_changed(#[case] packet: BoardPacket) {
        for mut board in [by_teams(), by_names()] {
            board.unread(packet);

            assert_eq!(read(&board, "Money"), ValueRead::NotKnown);
            // The line may be about gems by now.
            assert_eq!(read(&board, "Gems"), ValueRead::NotKnown);
        }
    }

    /// The team's text alone isn't enough: the unread packet may have put
    /// the line's owner into another team.
    #[test]
    fn a_line_is_whole_once_its_team_and_its_place_in_it_were_told_anew() {
        let mut board = by_teams();
        board.unread(BoardPacket::Team);

        board.change_team("money", around("Money 2M", ""));
        assert_eq!(read(&board, "Money"), ValueRead::NotKnown);
        board.join("money", &[UNSEEN]);
        assert_eq!(read(&board, "Money"), amount(2_000_000.0, "2M"));
        // The other line is as unsure as before, and may be any line.
        assert_eq!(read(&board, "Stars"), ValueRead::NotKnown);
        assert_eq!(read(&board, "Gems"), ValueRead::NotKnown);

        board.team("stars", around("Stars 6", ""), &["§b"]);
        assert_eq!(read(&board, "Stars"), amount(6.0, "6"));
        assert_eq!(read(&board, "Gems"), ValueRead::Missing);
    }

    #[test]
    fn an_owner_in_no_team_is_known_once_it_left_one() {
        let mut board = by_names();
        board.unread(BoardPacket::Team);

        // Only the server knows this team: its packet was the unread one.
        board.leave("unread", &["money"]);

        assert_eq!(read(&board, "Money"), amount(1_000_000.0, "1M"));
        assert_eq!(read(&board, "Stars"), ValueRead::NotKnown);
    }

    #[test]
    fn a_team_nobody_read_of_is_known_once_its_told_of() {
        let mut board = by_names();
        board.unread(BoardPacket::Team);

        board.join("unread", &["money"]);
        assert_eq!(read(&board, "Money"), ValueRead::NotKnown);
        board.change_team("unread", around("", "50"));
        assert_eq!(
            read(&board, "Money"),
            ValueRead::OwnText(ServerText::clean("1M50", 64))
        );
    }

    #[test]
    fn an_entry_is_known_once_its_told_anew_and_a_label_missing_only_on_a_new_objective() {
        let mut board = by_names();
        board.unread(BoardPacket::Score);

        board.named("money", 2, "Money 2M");
        assert_eq!(read(&board, "Money"), amount(2_000_000.0, "2M"));
        assert_eq!(read(&board, "Stars"), ValueRead::NotKnown);

        // Every line was told anew. The unread one may still be there.
        board.named("stars", 1, "Stars 6");
        assert_eq!(read(&board, "Gems"), ValueRead::NotKnown);

        board
            .objective(HUD, NumberFormat::Blank)
            .shown(SidebarSlot::Everyone, Some(HUD))
            .named("money", 2, "Money 3M");
        assert_eq!(read(&board, "Money"), amount(3_000_000.0, "3M"));
        assert_eq!(read(&board, "Gems"), ValueRead::Missing);
    }

    /// The unread packets may have removed the objective and added it again:
    /// then it has no entries, is shown nowhere and draws its scores
    /// otherwise. So all three are told anew before a line is known.
    #[rstest]
    #[case::all_three(true, true, true)]
    #[case::not_its_entry(false, true, true)]
    #[case::not_its_place(true, false, true)]
    #[case::not_its_format(true, true, false)]
    fn a_line_is_whole_once_all_of_its_objective_was_told_anew(
        #[case] entry: bool,
        #[case] place: bool,
        #[case] format: bool,
    ) {
        let mut board = by_names();
        board.unread(BoardPacket::Objective);

        if entry {
            board.named("money", 2, "Money 1M");
        }
        if place {
            board.shown(SidebarSlot::Everyone, Some(HUD));
        }
        if format {
            board.apply(BoardUpdate::ObjectiveChanged {
                objective: HUD,
                format: NumberFormat::Blank,
            });
        }

        let known = entry && place && format;
        let whole = if known {
            amount(1_000_000.0, "1M")
        } else {
            ValueRead::NotKnown
        };
        assert_eq!(read(&board, "Money"), whole);
    }

    /// An objective nobody read of has its scores and its place all the
    /// same.
    #[test]
    fn an_unread_objective_is_known_by_what_follows_it() {
        let mut board = Board::default();
        board.unread(BoardPacket::Objective);

        board.shown(SidebarSlot::Everyone, Some(HUD));
        assert_eq!(read(&board, "Money"), ValueRead::NotKnown);

        // Nobody knows how its scores are drawn.
        board.named("money", 1, "Money 1M");
        assert_eq!(read(&board, "Money"), ValueRead::NotKnown);

        board.apply(BoardUpdate::ObjectiveChanged {
            objective: HUD,
            format: NumberFormat::Blank,
        });
        assert_eq!(read(&board, "Money"), amount(1_000_000.0, "1M"));
        // Nor whether that's all of them.
        assert_eq!(read(&board, "Gems"), ValueRead::NotKnown);
    }

    /// A line that draws its number itself doesn't ask its objective.
    #[test]
    fn a_line_with_a_format_of_its_own_needs_no_objectives() {
        let mut board = Board::default();
        board.unread(BoardPacket::Objective);
        board.shown(SidebarSlot::Everyone, Some(HUD));

        board.apply(BoardUpdate::Score {
            objective: HUD,
            owner: "Money",
            score: 1,
            name: None,
            format: Some(NumberFormat::Fixed(text("270,30M"))),
        });

        assert_eq!(read(&board, "Money"), amount(270_300_000.0, "270,30M"));
    }

    #[test]
    fn what_is_shown_is_known_once_its_told_anew() {
        let mut board = by_names();
        board.unread(BoardPacket::Slot);
        assert_eq!(board.sidebar(ME), Sidebar::not_known());

        board.shown(SidebarSlot::Everyone, Some(HUD));
        assert_eq!(read(&board, "Money"), amount(1_000_000.0, "1M"));

        // In a red team, the sidebar of the reds would win.
        board.team("red", colored(TeamColor::Red), &[ME]);
        assert_eq!(board.sidebar(ME), Sidebar::not_known());
        board.shown(SidebarSlot::Team(TeamColor::Red), None);
        assert_eq!(read(&board, "Money"), amount(1_000_000.0, "1M"));
    }

    /// Where there's a second sidebar, an unread team may have been the
    /// bot's own.
    #[test]
    fn the_bots_own_team_is_known_once_its_told_anew() {
        let mut board = by_names();
        board
            .objective("reds", NumberFormat::Blank)
            .shown(SidebarSlot::Team(TeamColor::Red), Some("reds"));
        board.unread(BoardPacket::Team);
        assert_eq!(board.sidebar(ME), Sidebar::not_known());

        board.team("blue", colored(TeamColor::Blue), &[ME, "money"]);

        assert_eq!(read(&board, "Money"), amount(1_000_000.0, "1M"));
    }
}

/// A server that sends more than a board keeps.
mod bounds {
    use super::*;

    #[test]
    fn an_objectives_entries_are_bounded_and_the_rest_counted() {
        let mut board = board();
        for at in 0..Board::MAX_ENTRIES + 3 {
            board.score(HUD, &format!("owner{at}"), 0);
        }
        assert_eq!(board.dropped(), 3);

        // What's kept is still told anew, and one that's gone makes room.
        board.named("owner0", 9, "Money 1M");
        assert_eq!(read(&board, "Money"), amount(1_000_000.0, "1M"));
        board.reset("owner1").score(HUD, "one more", 0);
        assert_eq!(board.dropped(), 3);
        // The three that were dropped may be about anything.
        assert_eq!(read(&board, "Gems"), ValueRead::NotKnown);

        board
            .objective(HUD, NumberFormat::Blank)
            .shown(SidebarSlot::Everyone, Some(HUD));
        assert_eq!(read(&board, "Gems"), ValueRead::Missing);
    }

    /// The tab list's and other objectives never take a sidebar's room.
    #[test]
    fn another_objectives_entries_leave_room() {
        let mut board = board();
        board
            .objective("list", NumberFormat::Plain)
            .objective("below", NumberFormat::Plain);
        for at in 0..=Board::MAX_ENTRIES {
            board.score("list", &format!("owner{at}"), 0);
            board.score("below", &format!("owner{at}"), 0);
        }

        board.score(HUD, "Money 5", 1);

        assert_eq!(read(&board, "Money"), amount(5.0, "5"));
        assert_eq!(read(&board, "Gems"), ValueRead::Missing);
    }

    #[test]
    fn all_entries_together_are_bounded() {
        let mut board = Board::default();
        for objective in 0..5 {
            let objective = format!("objective{objective}");
            board.objective(&objective, NumberFormat::Plain);
            for at in 0..Board::MAX_ENTRIES {
                board.score(&objective, &format!("owner{at}"), 0);
            }
        }

        let all = 5 * Board::MAX_ENTRIES;
        assert_eq!(
            board.dropped(),
            u64::try_from(all - Board::MAX_ALL_ENTRIES).unwrap()
        );
        assert_eq!(board.entries, Board::MAX_ALL_ENTRIES);
    }

    #[test]
    fn objectives_are_bounded_and_one_without_room_isnt_known() {
        let mut board = board();
        for at in 0..Board::MAX_OBJECTIVES {
            board.objective(&format!("objective{at}"), NumberFormat::Blank);
        }
        assert_eq!(board.dropped(), 1);

        let last = format!("objective{}", Board::MAX_OBJECTIVES - 1);
        board.shown(SidebarSlot::Everyone, Some(&last));

        assert_eq!(board.sidebar(ME), Sidebar::not_known());
        // The first ones are as they were.
        board
            .shown(SidebarSlot::Everyone, Some(HUD))
            .score(HUD, "Money 5", 1);
        assert_eq!(read(&board, "Money"), amount(5.0, "5"));
    }

    #[test]
    fn teams_are_bounded_and_one_without_room_may_be_any_lines() {
        let mut board = board();
        board.score(HUD, "Money 5", 1);
        for at in 0..Board::MAX_TEAMS {
            board.team(&format!("team{at}"), around("", ""), &[]);
        }
        assert_eq!(board.dropped(), 0);
        assert_eq!(read(&board, "Money"), amount(5.0, "5"));

        board.team("one more", around("", "0"), &["Money 5"]);

        assert_eq!(board.dropped(), 1);
        assert_eq!(read(&board, "Money"), ValueRead::NotKnown);
    }

    /// Whose team had no room is in none once that team is gone.
    #[test]
    fn a_line_is_known_again_once_the_team_without_room_is_removed() {
        let mut board = board();
        board.score(HUD, "Money 5", 1);
        for at in 0..Board::MAX_TEAMS {
            board.team(&format!("team{at}"), around("", ""), &[]);
        }
        board.team("one more", around("", "0"), &["Money 5"]);
        assert_eq!(read(&board, "Money"), ValueRead::NotKnown);

        board.apply(BoardUpdate::TeamRemoved { team: "one more" });

        assert_eq!(read(&board, "Money"), amount(5.0, "5"));
    }

    #[test]
    fn members_are_bounded_and_one_without_room_may_be_any_owner() {
        let mut board = board();
        board
            .score(HUD, "Money 5", 1)
            .team("many", around("", ""), &[]);
        let many: Vec<String> = (0..Board::MAX_MEMBERS)
            .map(|at| format!("owner{at}"))
            .collect();
        board.apply(BoardUpdate::TeamJoined {
            team: "many",
            members: &many,
        });
        assert_eq!(board.dropped(), 0);

        // One that's a member already needs no more room.
        board.join("many", &["owner0"]);
        assert_eq!(board.dropped(), 0);
        board.join("many", &["one more"]);

        assert_eq!(board.dropped(), 1);
        assert_eq!(read(&board, "Money"), ValueRead::NotKnown);
    }

    /// A server chooses how many owners a packet names, and making room looks
    /// at every member that's kept: so it's done once for a packet, and what
    /// the packet said of its first owners isn't forgotten for its last ones.
    #[test]
    fn one_packet_makes_room_once() {
        let mut board = lacking_a_member();
        board.leave("many", &["owner1"]);
        assert_eq!(lines(&board), ["Money one5", "?"]);

        // There's room for one of the two, the one `owner1` leaves.
        board.leave("many", &["Stars 1", "another"]);

        assert_eq!(lines(&board), ["Money one5", "Stars 1"]);
    }

    /// Who is in no team is forgotten only where a packet needs the room.
    #[test]
    fn an_owner_in_no_team_stays_known_while_theres_room() {
        let mut board = lacking_a_member();
        board
            .leave("many", &["owner1", "owner2"])
            .leave("many", &["Stars 1"]);
        assert_eq!(lines(&board), ["Money one5", "Stars 1"]);

        // One takes the last room, and two need none.
        board
            .join("many", &["one more"])
            .join("many", &["owner3", "owner4"]);
        assert_eq!(lines(&board), ["Money one5", "Stars 1"]);

        board.join("many", &["one too many"]);
        assert_eq!(lines(&board), ["Money one5", "?"]);
    }

    /// A board that keeps as many members as it may, those of the line
    /// `Money 5` and of the bot among them, and lacks one more.
    fn lacking_a_member() -> Board {
        let mut board = board();
        board
            .score(HUD, "one", 2)
            .score(HUD, "Stars 1", 1)
            .team("line", around("Money ", "5"), &["one", ME])
            .team("many", around("", ""), &[]);
        let many: Vec<String> = (0..Board::MAX_MEMBERS)
            .map(|at| format!("owner{at}"))
            .collect();
        board.apply(BoardUpdate::TeamJoined {
            team: "many",
            members: &many,
        });
        assert_eq!(board.dropped(), 2);
        board
    }

    /// Such an owner is in doubt once its team is removed: nobody knows whether
    /// it's one of those that had no room.
    #[test]
    fn a_kept_owner_isnt_known_any_more_once_its_team_is_removed() {
        let mut board = lacking_a_member();
        assert_eq!(lines(&board), ["Money one5", "?"]);

        board.apply(BoardUpdate::TeamRemoved { team: "line" });

        assert_eq!(lines(&board), ["?", "?"]);
    }

    /// The doubt stays until the board begins anew, also when no team is left
    /// for an owner to be in.
    #[test]
    fn a_member_that_had_no_room_is_in_doubt_though_every_team_is_removed() {
        let mut board = lacking_a_member();
        board.apply(BoardUpdate::TeamRemoved { team: "line" });
        board.apply(BoardUpdate::TeamRemoved { team: "many" });
        assert!(board.teams.is_empty() && board.members.is_empty());

        assert_eq!(lines(&board), ["?", "?"]);
        // One that's told of again is known.
        board.team("rank", around("", ""), &["Stars 1"]);
        assert_eq!(lines(&board), ["?", "Stars 1"]);
    }

    /// Players come and go on a large server, each with a rank's team. What
    /// the board does know stays known.
    #[test]
    fn an_owner_the_board_keeps_is_known_though_it_lacks_others() {
        let mut board = lacking_a_member();
        assert_eq!(lines(&board), ["Money one5", "?"]);

        // It's still told of its changes, and so is the owner.
        board.change_team("line", around("Money: ", "7"));
        assert_eq!(lines(&board), ["Money: one7", "?"]);
        board.join("many", &["one"]);
        assert_eq!(lines(&board), ["one", "?"]);

        // One that nobody kept is known once it joins or leaves, with room.
        board.leave("many", &["owner1", "owner2"]);
        board.join("line", &["Stars 1"]);
        assert_eq!(lines(&board), ["one", "Money: Stars 17"]);
    }

    #[test]
    fn an_owner_nobody_kept_is_in_no_team_once_it_left_one() {
        let mut board = lacking_a_member();
        board.team("rank", around("", ""), &["Stars 1"]);
        assert_eq!(lines(&board), ["Money one5", "?"]);
        // Those who are kept in one make room.
        board.leave("many", &["owner1", "owner2", "owner3"]);

        board.leave("rank", &["Stars 1"]);

        assert_eq!(lines(&board), ["Money one5", "Stars 1"]);
    }

    /// A player's own team picks its sidebar.
    #[test]
    fn a_player_nobody_kept_may_be_in_any_team() {
        let mut board = lacking_a_member();
        assert_eq!(
            board.sidebar("AfkBot2"),
            board.sidebar(ME),
            "no team has one"
        );

        board
            .objective("red", NumberFormat::Blank)
            .shown(SidebarSlot::Team(TeamColor::Red), Some("red"));

        assert_eq!(board.sidebar("AfkBot2"), Sidebar::not_known());
        // Of the bot it's known, also that it's in none any more.
        assert_eq!(lines(&board), ["Money one5", "?"]);
        board.leave("line", &[ME]);
        assert_eq!(lines(&board), ["Money one5", "?"]);
    }

    #[test]
    fn a_lost_team_packet_still_puts_every_line_in_doubt() {
        let mut board = lacking_a_member();

        board.unread(BoardPacket::Team);

        assert_eq!(lines(&board), ["?", "?"]);
    }

    #[test]
    fn a_name_thats_too_long_is_dropped_and_never_cut() {
        let long = "a".repeat(Board::MAX_NAME + 1);
        let mut board = board();
        board
            .score(HUD, "Money 5", 1)
            .score(HUD, &long, 2)
            .objective(&long, NumberFormat::Blank)
            .join("nobody", &[&long]);
        assert_eq!(lines(&board), ["Money 5"]);
        assert_eq!(board.dropped(), 2);
        assert_eq!(read(&board, "Money"), amount(5.0, "5"));
        assert_eq!(read(&board, "Gems"), ValueRead::NotKnown);

        // No line kept can be that owner's, so its team is no line's.
        board.team("one", around("", ""), &[&long]);
        assert_eq!(read(&board, "Money"), amount(5.0, "5"));
        // A team is one of some line, whatever its name.
        board.team(&long, around("", "0"), &["Money 5"]);
        assert_eq!(read(&board, "Money"), ValueRead::NotKnown);

        board.shown(SidebarSlot::Everyone, Some(&long));
        assert_eq!(board.sidebar(ME), Sidebar::not_known());
    }
}

/// What a server may send, in owned values.
#[derive(Debug, Clone)]
enum Op {
    Add(u8, NumberFormat),
    Change(u8, NumberFormat),
    Remove(u8),
    Score(u8, u8, i32, Option<HudText>, Option<NumberFormat>),
    Reset(u8, Option<u8>),
    Slot(bool, Option<u8>),
    Team(u8, TeamLook, Vec<u8>),
    Look(u8, TeamLook),
    Disband(u8),
    Join(u8, Vec<u8>),
    Leave(u8, Vec<u8>),
}

fn objective(at: u8) -> String {
    format!("objective{at}")
}

fn team(at: u8) -> String {
    format!("team{at}")
}

/// The first owner is the bot itself; the others have words of their own.
fn owner(at: u8) -> String {
    match at {
        0 => ME.to_owned(),
        1 => "Money 7".to_owned(),
        2 => UNSEEN.to_owned(),
        at => format!("§{at}"),
    }
}

impl Op {
    const fn packet(&self) -> BoardPacket {
        match self {
            Self::Add(..) | Self::Change(..) | Self::Remove(..) => BoardPacket::Objective,
            Self::Score(..) => BoardPacket::Score,
            Self::Reset(..) => BoardPacket::ScoreReset,
            Self::Slot(..) => BoardPacket::Slot,
            Self::Team(..)
            | Self::Look(..)
            | Self::Disband(..)
            | Self::Join(..)
            | Self::Leave(..) => BoardPacket::Team,
        }
    }

    fn tell(&self, board: &mut Board) {
        let members = |at: &[u8]| at.iter().map(|&at| owner(at)).collect::<Vec<_>>();
        match self.clone() {
            Self::Add(at, format) => board.apply(BoardUpdate::ObjectiveAdded {
                objective: &objective(at),
                format,
            }),
            Self::Change(at, format) => board.apply(BoardUpdate::ObjectiveChanged {
                objective: &objective(at),
                format,
            }),
            Self::Remove(at) => board.apply(BoardUpdate::ObjectiveRemoved {
                objective: &objective(at),
            }),
            Self::Score(at, whose, score, name, format) => board.apply(BoardUpdate::Score {
                objective: &objective(at),
                owner: &owner(whose),
                score,
                name,
                format,
            }),
            Self::Reset(whose, at) => board.apply(BoardUpdate::ScoreReset {
                owner: &owner(whose),
                objective: at.map(objective).as_deref(),
            }),
            Self::Slot(everyone, at) => board.apply(BoardUpdate::Slot {
                slot: if everyone {
                    SidebarSlot::Everyone
                } else {
                    SidebarSlot::Team(TeamColor::Red)
                },
                objective: at.map(objective).as_deref(),
            }),
            Self::Team(at, look, who) => board.apply(BoardUpdate::TeamAdded {
                team: &team(at),
                look,
                members: &members(&who),
            }),
            Self::Look(at, look) => board.apply(BoardUpdate::TeamChanged {
                team: &team(at),
                look,
            }),
            Self::Disband(at) => board.apply(BoardUpdate::TeamRemoved { team: &team(at) }),
            Self::Join(at, who) => board.apply(BoardUpdate::TeamJoined {
                team: &team(at),
                members: &members(&who),
            }),
            Self::Leave(at, who) => board.apply(BoardUpdate::TeamLeft {
                team: &team(at),
                members: &members(&who),
            }),
        }
    }
}

/// What a server itself knows, so that it sends only what a client takes: it
/// changes and removes what there is, and nobody leaves a team they aren't
/// in.
#[derive(Debug, Default)]
struct Server {
    objectives: BTreeSet<u8>,
    teams: BTreeSet<u8>,
    team_of: BTreeMap<u8, u8>,
}

impl Server {
    /// Whether it sends `op`, and if so, what it knows then.
    fn sends(&mut self, op: &Op) -> bool {
        match op {
            Op::Add(at, _) => self.objectives.insert(*at),
            Op::Remove(at) => self.objectives.remove(at),
            Op::Change(at, _)
            | Op::Score(at, ..)
            | Op::Slot(_, Some(at))
            | Op::Reset(_, Some(at)) => self.objectives.contains(at),
            Op::Reset(_, None) | Op::Slot(_, None) => true,
            Op::Team(at, _, who) => {
                let new = self.teams.insert(*at);
                if new {
                    self.team_of.extend(who.iter().map(|&who| (who, *at)));
                }
                new
            }
            Op::Look(at, _) => self.teams.contains(at),
            Op::Disband(at) => {
                self.team_of.retain(|_, team| team != at);
                self.teams.remove(at)
            }
            Op::Join(at, who) => {
                let there = self.teams.contains(at);
                if there {
                    self.team_of.extend(who.iter().map(|&who| (who, *at)));
                }
                there
            }
            Op::Leave(at, who) => {
                let there = who.iter().all(|who| self.team_of.get(who) == Some(at));
                if there {
                    self.team_of.retain(|member, _| !who.contains(member));
                }
                there
            }
        }
    }
}

const WORDS: [&str; 8] = [
    "Money ", "Mon", "ey 5", "M", "1.234", "Stars", " ", "\u{E101}",
];

/// Parts of a line, or a whole one.
fn words() -> impl Strategy<Value = HudText> {
    let parts = proptest::collection::vec(prop::sample::select(WORDS.to_vec()), 0..3);
    let whole = prop::sample::select(vec!["Money 5M", "Money 270,30k", "Stars 12"]);
    prop_oneof![2 => parts, 1 => whole.prop_map(|line| vec![line])]
        .prop_map(|words| words.into_iter().map(Piece::Text).collect())
}

fn format() -> impl Strategy<Value = NumberFormat> {
    prop_oneof![
        3 => Just(NumberFormat::Blank),
        1 => Just(NumberFormat::Plain),
        1 => Just(NumberFormat::Masked),
        2 => words().prop_map(NumberFormat::Fixed),
    ]
}

fn look() -> impl Strategy<Value = TeamLook> {
    let color = prop::sample::select(vec![None, Some(TeamColor::Red), Some(TeamColor::Blue)]);
    (words(), words(), color).prop_map(|(prefix, suffix, color)| TeamLook {
        prefix,
        suffix,
        color,
    })
}

/// The first few most of the time, so that one line is told of again and
/// again.
fn whose() -> impl Strategy<Value = u8> {
    prop_oneof![4 => 1..5_u8, 1 => 1..=30_u8]
}

fn op() -> impl Strategy<Value = Op> {
    let who = || proptest::collection::vec(prop_oneof![1 => Just(0), 4 => whose()], 0..3);
    prop_oneof![
        2 => (0..2_u8, format()).prop_map(|(at, format)| Op::Add(at, format)),
        1 => (0..2_u8, format()).prop_map(|(at, format)| Op::Change(at, format)),
        1 => (0..2_u8).prop_map(Op::Remove),
        6 => (
            0..2_u8,
            whose(),
            -2..9_i32,
            proptest::option::of(words()),
            proptest::option::of(format()),
        )
            .prop_map(|(at, whose, score, name, format)| Op::Score(at, whose, score, name, format)),
        1 => (whose(), proptest::option::of(0..2_u8)).prop_map(|(whose, at)| Op::Reset(whose, at)),
        3 => (any::<bool>(), proptest::option::weighted(0.8, 0..2_u8))
            .prop_map(|(everyone, at)| Op::Slot(everyone, at)),
        2 => (0..3_u8, look(), who()).prop_map(|(at, look, who)| Op::Team(at, look, who)),
        3 => (0..3_u8, look()).prop_map(|(at, look)| Op::Look(at, look)),
        1 => (0..3_u8).prop_map(Op::Disband),
        3 => (0..3_u8, who()).prop_map(|(at, who)| Op::Join(at, who)),
        1 => (0..3_u8, who()).prop_map(|(at, who)| Op::Leave(at, who)),
    ]
}

/// Every line of the sidebar a player sees, the ones a game no longer draws
/// included, each with whether it's drawn.
fn every_line(board: &Board) -> Vec<(Line, bool)> {
    let Some(Shows::Objective(name)) = board.shown_to(ME) else {
        return Vec::new();
    };
    let objective = &board.objectives[name];
    let drawn = board.sidebar(ME).lines().unwrap_or_default().len();
    let mut entries: Vec<_> = objective.entries.iter().collect();
    entries.sort_by_key(|(owner, entry)| (Reverse(entry.score), owner.to_lowercase()));
    entries
        .into_iter()
        .enumerate()
        .map(|(at, (owner, entry))| (board.line(objective, owner, entry), at < drawn))
        .collect()
}

/// Why `read`, what a board that missed some of its server's packets says of
/// `label`, is wrong beside `whole`, a board that heard them all; `None` if
/// it isn't.
///
/// It says what the whole board says, or that it isn't known, with two
/// exceptions, both the rules' own. A line nobody could read may be a second
/// one with the label, or may have pushed the last line off the sidebar. Then
/// what's read is still a value the server shows there, or would below the
/// last line, and never one it showed before.
fn wrong(read: &ValueRead, whole: &Board, label: &Label, kind: ValueKind) -> Option<String> {
    let right = whole.sidebar(ME).read(label, kind);
    if *read == right || *read == ValueRead::NotKnown {
        return None;
    }
    let is_one_of_its_lines = every_line(whole).into_iter().any(|(line, is_drawn)| {
        (right == ValueRead::NotKnown || !is_drawn)
            && Sidebar::of(vec![line], true).read(label, kind) == *read
    });
    (*read == ValueRead::Missing || !is_one_of_its_lines)
        .then(|| format!("{read:?} instead of {right:?}"))
}

/// What a server tells, and how much of it the bot can't read.
type Tale = (u8, Vec<(Op, bool)>);

fn told() -> impl Strategy<Value = Tale> {
    // Up to more lines than a game draws, then whatever a server does. Losses
    // are few enough that some of what they may have changed is told again.
    (
        0..=30_u8,
        proptest::collection::vec((op(), proptest::bool::weighted(0.05)), 0..80),
    )
}

/// The packets of `told` a server sends, each with whether the bot can read
/// it: `filled` lines on a sidebar, then the rest.
fn sent((filled, rest): Tale) -> Vec<(Op, bool)> {
    let mut server = Server::default();
    let lines = (1..=filled).map(|whose| Op::Score(0, whose, i32::from(whose % 7), None, None));
    [Op::Add(0, NumberFormat::Blank), Op::Slot(true, Some(0))]
        .into_iter()
        .chain(lines)
        .map(|op| (op, false))
        .chain(rest)
        .filter(|(op, _)| server.sends(op))
        .collect()
}

/// A board that misses some of what its server tells never says of a value
/// what isn't so. And it does say something: a bot on a server full of icons
/// would be of no use if nothing were known again behind the first of them.
#[test]
fn what_was_missed_never_makes_a_read_wrong() {
    let kinds = prop::sample::select(vec![
        ValueKind::Amount { mark: None },
        ValueKind::Count,
        ValueKind::Text,
    ]);
    // In how many cases a value was read for certain behind a lost packet, and
    // in how many a label was said to be missing there. Cases and not looks:
    // what's known stays so for many looks of one case.
    let (read_behind, missing_behind) = (Cell::new(0_u32), Cell::new(0_u32));
    let config = ProptestConfig::with_source_file(file!());
    // Six of the 256 cases of a run here, 25 of CI's 1,000. Measured: a sound
    // board reads a value in 16 to 29 of 256 and in 78 to 91 of 1,000, one
    // that only ever recovers from a lost slot in 1 to 7 and in 13 to 26.
    let enough = (config.cases / 40).max(1);
    let mut runner = TestRunner::new(config);

    let outcome = runner.run(&(told(), kinds), |(told, kind)| {
        let (mut whole, mut bots) = (Board::default(), Board::default());
        let mut has_lost = false;
        let (mut has_read, mut has_missed) = (false, false);
        for (op, unread) in sent(told) {
            op.tell(&mut whole);
            if unread {
                bots.unread(op.packet());
                has_lost = true;
            } else {
                op.tell(&mut bots);
            }
            for label in ["Money", "Stars"] {
                let label = Label::try_new(label).unwrap();
                let read = bots.sidebar(ME).read(&label, kind);
                let wrong = wrong(&read, &whole, &label, kind);
                prop_assert!(wrong.is_none(), "{label:?}: {}", wrong.unwrap_or_default());
                has_read |= has_lost && matches!(read, ValueRead::Read { .. });
                has_missed |= has_lost && read == ValueRead::Missing;
            }
        }
        read_behind.set(read_behind.get() + u32::from(has_read));
        missing_behind.set(missing_behind.get() + u32::from(has_missed));
        Ok(())
    });

    if let Err(error) = outcome {
        panic!("{error}\n{runner}");
    }
    let (read, missing) = (read_behind.get(), missing_behind.get());
    assert!(
        read >= enough,
        "a value was read behind a loss in {read} cases only"
    );
    assert!(
        missing >= enough,
        "a label was missing behind a loss in {missing} cases only"
    );
}

proptest! {
    /// Whatever a server sends, in whatever order: the board stays in its
    /// bounds and answers.
    #[test]
    fn anything_a_server_sends_is_kept_in_bounds(
        told in proptest::collection::vec((op(), any::<bool>()), 0..60),
        name in ".{0,300}",
        flood in 0..700_usize,
    ) {
        let mut board = Board::default();
        for (op, unread) in told {
            if unread {
                board.unread(op.packet());
            }
            op.tell(&mut board);
        }
        board.objective(&name, NumberFormat::Plain).score(&name, &name, 1);
        for at in 0..flood {
            board
                .objective(&format!("{name}{}", at % 80), NumberFormat::Plain)
                .score(&format!("{name}{}", at % 3), &format!("{at}{name}"), 0)
                .team(&format!("{at}"), look_of(&name), &[&name, &format!("{at}")]);
        }

        prop_assert!(board.objectives.len() <= Board::MAX_OBJECTIVES);
        prop_assert!(board.entries <= Board::MAX_ALL_ENTRIES);
        prop_assert!(board.teams.len() <= Board::MAX_TEAMS);
        prop_assert!(board.members.len() <= Board::MAX_MEMBERS);
        let sidebar = board.sidebar(ME);
        prop_assert!(sidebar.lines().is_none_or(|lines| lines.len() <= Sidebar::MAX_LINES));
        let _ = sidebar.read(&Label::try_new("Money").unwrap(), ValueKind::Text);
    }
}

fn look_of(name: &str) -> TeamLook {
    around(name, name)
}
