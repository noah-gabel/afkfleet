//! The brief's nine cases, each played the same way in every variant.

use crate::arbiter::{Clicked, Leases, Rules, Style, Timers};
use crate::scripts::{self, Schedule, Spec};
use crate::sim::Sim;
use crate::{HOUR, MINUTE, Ms, SECOND};

/// One of the nine cases.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scenario {
    TwoHours,
    SafePoint,
    Hangs,
    Kicked,
    Dies,
    Clicks,
    UnaskedScreen,
    DueTogether,
    PersonPlays,
}

impl Scenario {
    pub const ALL: [Self; 9] = [
        Self::TwoHours,
        Self::SafePoint,
        Self::Hangs,
        Self::Kicked,
        Self::Dies,
        Self::Clicks,
        Self::UnaskedScreen,
        Self::DueTogether,
        Self::PersonPlays,
    ];

    /// Its number in the brief.
    #[must_use]
    pub fn number(self) -> usize {
        1 + Self::ALL.iter().position(|known| *known == self).unwrap()
    }

    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::TwoHours => "Two hours of farming, selling, paying out and eating",
            Self::SafePoint => "A task comes due while another has a screen open",
            Self::Hangs => "The server stops answering in the middle of a task",
            Self::Kicked => "The bot is kicked in the middle of a sale",
            Self::Dies => "The bot dies in the middle of a sale",
            Self::Clicks => "“Sell now” is clicked again and again",
            Self::UnaskedScreen => "The server opens a screen nobody asked for",
            Self::DueTogether => "Two tasks come due in the same moment, again and again",
            Self::PersonPlays => "You play the bot yourself for ten minutes",
        }
    }

    /// What to look for, for someone who doesn't write code.
    #[must_use]
    pub const fn about(self) -> &'static str {
        match self {
            Self::TwoHours => {
                "The farm holds its button. Every 5 minutes it's paused for a sale, every 30 for a payout, and whenever the bot is hungry for a meal. The green line under the farm shows when its button is really down."
            }
            Self::SafePoint => {
                "Sell has its menu open when Pay out comes due. Pay out waits until the sale is over; the farm isn't bothered in between."
            }
            Self::Hangs => {
                "At 1:00 Pay out asks for the balance and gets no answer. At 3:00 Sell asks for its menu and none opens. The farm goes on after both. V2 says why each one failed; V1 takes the sale that never happened for a finished one."
            }
            Self::Kicked => {
                "The sale is interrupted by a kick. The bot comes back, the farm starts, and the sale runs again from the beginning."
            }
            Self::Dies => {
                "The sale is interrupted by a death. The bot respawns, the farm starts, and the sale runs again from the beginning."
            }
            Self::Clicks => {
                "Someone clicks “Sell now” while Pay out runs, and twice more while it sells. One waits, and each further click is refused at once."
            }
            Self::UnaskedScreen => {
                "The server opens “Daily Reward” while the farm works, and again while “Check balance” waits for its answer."
            }
            Self::DueTogether => {
                "Sell and Pay out both come due every 2 minutes, at the same moment. They always run in the same order, one right after the other."
            }
            Self::PersonPlays => {
                "At 4:00 you take the bot over with your own Minecraft. Every script stands still. When you give it back, what came due meanwhile runs first, then the farm goes on."
            }
        }
    }
}

/// The four variants the brief asks for: V1 and V2, one lease and two.
#[must_use]
pub const fn variants() -> [Rules; 4] {
    [
        Rules::new(Style::LikeADisconnect, Leases::One),
        Rules::new(Style::LikeADisconnect, Leases::Two),
        Rules::new(Style::Hooks, Leases::One),
        Rules::new(Style::Hooks, Leases::Two),
    ]
}

/// A variant's short name.
#[must_use]
pub fn name(rules: Rules) -> String {
    let style = match rules.style {
        Style::LikeADisconnect => "V1",
        Style::Hooks => "V2",
    };
    let leases = match rules.leases {
        Leases::One => "one lease",
        Leases::Two => "two leases",
    };
    let timers = match (rules.style, rules.timers) {
        (Style::Hooks, Timers::AllAtOnce) => ", timers all at once",
        _ => "",
    };
    format!("{style}, {leases}{timers}")
}

/// A case as it was played.
pub struct Run {
    pub scenario: Scenario,
    pub rules: Rules,
    pub sim: Sim,
    /// The stretch a person should look at first.
    pub focus: (Ms, Ms),
    /// What the clicks were answered, in [`Scenario::Clicks`].
    pub answers: Vec<Clicked>,
}

/// `spec`, first due at `first` and then every `ms`.
#[must_use]
pub fn due(spec: Spec, first: Ms, ms: Ms) -> Spec {
    let when = Schedule::Every { ms, first };
    Spec { when, ..spec }
}

/// Plays `scenario` in the variant `rules`.
#[must_use]
pub fn play(scenario: Scenario, rules: Rules) -> Run {
    let style = rules.style;
    let farm = scripts::farm(style);
    let (sell, pay_out) = (scripts::sell(style), scripts::pay_out(style));
    let mut answers = Vec::new();
    let (mut sim, focus) = match scenario {
        Scenario::TwoHours => {
            let mut sim = Sim::new(vec![farm, sell, pay_out, scripts::eat(style)], rules);
            // A little over, so the last sale is over too.
            sim.run_to(2 * HOUR + MINUTE);
            (sim, (29 * MINUTE + 50 * SECOND, 30 * MINUTE + 20 * SECOND))
        }
        Scenario::SafePoint => {
            let pay_out = due(pay_out, 5 * MINUTE + SECOND, HOUR);
            let mut sim = Sim::new(vec![farm, sell, pay_out], rules);
            sim.run_to(6 * MINUTE);
            (sim, (5 * MINUTE - 3 * SECOND, 5 * MINUTE + 12 * SECOND))
        }
        Scenario::Hangs => {
            let tasks = [due(sell, 3 * MINUTE, HOUR), due(pay_out, MINUTE, HOUR)];
            let mut sim = Sim::new([vec![farm], tasks.to_vec()].concat(), rules);
            sim.world.silent = vec!["/balance", "/sell"];
            sim.run_to(5 * MINUTE);
            (sim, (50 * SECOND, 4 * MINUTE + 15 * SECOND))
        }
        Scenario::Kicked | Scenario::Dies => {
            let mut sim = Sim::new(vec![farm, sell], rules);
            sim.run_until("a sale with its menu open", 6 * MINUTE, |sim| {
                sim.world.counts.clicks == 2
            });
            let when = sim.world.now;
            if scenario == Scenario::Kicked {
                sim.world.kick();
            } else {
                sim.world.kill();
            }
            sim.run_for(3 * MINUTE);
            (sim, (when - 6 * SECOND, when + 35 * SECOND))
        }
        Scenario::Clicks => {
            let pay_out = due(pay_out, MINUTE, HOUR);
            let mut sim = Sim::new(vec![farm, pay_out, scripts::sell_now(style)], rules);
            let (pays, sells) = (sim.arbiter.unit("Pay out"), sim.arbiter.unit("Sell now"));
            sim.run_until("the payout", 2 * MINUTE, |sim| sim.arbiter.is_running(pays));
            let mut click = |sim: &mut Sim| {
                answers.push(sim.arbiter.click(sells, sim.world.now));
                sim.settle();
            };
            click(&mut sim);
            sim.run_until("Sell now's menu", MINUTE, |sim| {
                sim.arbiter.is_running(sells) && sim.world.screen_open()
            });
            click(&mut sim);
            sim.run_for(300);
            click(&mut sim);
            sim.run_for(MINUTE);
            (sim, (MINUTE - 3 * SECOND, MINUTE + 15 * SECOND))
        }
        Scenario::UnaskedScreen => {
            let mut sim = Sim::new(vec![farm, scripts::check_balance(style)], rules);
            sim.run_to(30 * SECOND);
            sim.world.open_unasked();
            sim.run_to(40 * SECOND);
            let checks = sim.arbiter.unit("Check balance");
            answers.push(sim.arbiter.click(checks, sim.world.now));
            sim.settle();
            sim.world.open_unasked();
            sim.run_to(MINUTE);
            (sim, (28 * SECOND, 43 * SECOND))
        }
        Scenario::DueTogether => {
            let tasks = [
                due(sell, 2 * MINUTE, 2 * MINUTE),
                due(pay_out, 2 * MINUTE, 2 * MINUTE),
            ];
            let mut sim = Sim::new([vec![farm], tasks.to_vec()].concat(), rules);
            sim.run_to(2 * HOUR + MINUTE);
            (sim, (4 * MINUTE - 3 * SECOND, 4 * MINUTE + 15 * SECOND))
        }
        Scenario::PersonPlays => {
            let pay_out = due(pay_out, 6 * MINUTE, HOUR);
            let mut sim = Sim::new(vec![farm, sell, pay_out], rules);
            sim.run_to(4 * MINUTE);
            sim.arbiter.take_over(10 * MINUTE, sim.world.now);
            sim.settle();
            sim.run_to(26 * MINUTE);
            (sim, (3 * MINUTE, 17 * MINUTE))
        }
    };
    let end = sim.world.now;
    sim.arbiter.trace.close(end);
    Run {
        scenario,
        rules,
        sim,
        focus,
        answers,
    }
}
