//! The scripts in `scripts/`, each with what its mode would declare and settle beside it.

use std::sync::Arc;

use fleet_core::script::{
    CaptureDraft, CaptureKind, DecimalMark, MessageDraft, PatternDraft, Script, ScriptDraft,
    ValueDraft, ValueKind, When,
};
use fleet_script::{Program, compile};

use crate::arbiter::{Role, Style};
use crate::trace::Needs;
use crate::{MINUTE, Ms, SECOND};

/// When a script gets a turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Schedule {
    /// The main job: whenever nobody else has one.
    Always,
    /// Every so often, first at `first`. It's the arbiter's clock, not a timer of the script's.
    Every { ms: Ms, first: Ms },
    /// When the bot's food is under this.
    Hungry { under: u8 },
    /// When a person clicks its button.
    Clicked,
}

/// One script on a bot, as a person sets it up.
#[derive(Debug, Clone)]
pub struct Spec {
    pub name: &'static str,
    pub role: Role,
    pub needs: Needs,
    pub when: Schedule,
    /// How long one turn may take.
    pub limit: Ms,
    /// Whether it handles `s6:pause` and `s6:resume` itself (V2). A job that doesn't has what
    /// it held put back.
    pub knows_pauses: bool,
    /// Whether it has an `on_menu_open`. For a job that doesn't, screens are closed.
    pub knows_screens: bool,
    pub program: Arc<Program>,
}

/// The files, by variant.
macro_rules! both {
    ($name:literal) => {
        [
            include_str!(concat!("../scripts/v1/", $name, ".rhai")),
            include_str!(concat!("../scripts/v2/", $name, ".rhai")),
        ]
    };
}

pub const FARM: [&str; 2] = both!("farm");
pub const SELL: [&str; 2] = both!("sell");
pub const PAY_OUT: [&str; 2] = both!("pay_out");
pub const EAT: [&str; 2] = both!("eat");
pub const CHECK_BALANCE: [&str; 2] = both!("check_balance");
pub const BY_HAND: &str = include_str!("../scripts/by_hand.rhai");

/// The one of `files` that's written for `style`.
#[must_use]
pub const fn of(files: [&'static str; 2], style: Style) -> &'static str {
    match style {
        Style::LikeADisconnect => files[0],
        Style::Hooks => files[1],
    }
}

/// The berry farm, the main job.
#[must_use]
pub fn farm(style: Style) -> Spec {
    main_job("Berry farm", of(FARM, style), Needs::BODY)
}

/// `source` as the main job.
#[must_use]
pub fn main_job(name: &'static str, source: &str, needs: Needs) -> Spec {
    Spec {
        name,
        role: Role::Main,
        needs,
        when: Schedule::Always,
        limit: Ms::MAX / 2,
        knows_pauses: source.contains("\"s6:resume\""),
        knows_screens: source.contains("fn on_menu_open()"),
        program: program(source),
    }
}

/// `source` as a background task of at most `limit`.
#[must_use]
pub fn task(name: &'static str, source: &str, needs: Needs, when: Schedule, limit: Ms) -> Spec {
    Spec {
        name,
        role: Role::Task,
        needs,
        when,
        limit,
        knows_pauses: false,
        knows_screens: source.contains("fn on_menu_open()"),
        program: program(source),
    }
}

/// `source` as a quick action.
#[must_use]
pub fn action(name: &'static str, source: &str, needs: Needs, limit: Ms) -> Spec {
    let when = Schedule::Clicked;
    Spec {
        role: Role::Action,
        ..task(name, source, needs, when, limit)
    }
}

/// Sell every 5 minutes. A full inventory takes about half a minute to put in.
#[must_use]
pub fn sell(style: Style) -> Spec {
    let when = Schedule::Every {
        ms: 5 * MINUTE,
        first: 5 * MINUTE,
    };
    task("Sell", of(SELL, style), Needs::ALL, when, MINUTE)
}

/// Pay out every 30 minutes.
#[must_use]
pub fn pay_out(style: Style) -> Spec {
    let when = Schedule::Every {
        ms: 30 * MINUTE,
        first: 30 * MINUTE,
    };
    task(
        "Pay out",
        of(PAY_OUT, style),
        Needs::CHAT,
        when,
        30 * SECOND,
    )
}

/// Eat when food is under 10.
#[must_use]
pub fn eat(style: Style) -> Spec {
    let when = Schedule::Hungry { under: 10 };
    task("Eat", of(EAT, style), Needs::BODY, when, 30 * SECOND)
}

/// Sell now: the same script as the task.
#[must_use]
pub fn sell_now(style: Style) -> Spec {
    action("Sell now", of(SELL, style), Needs::ALL, MINUTE)
}

#[must_use]
pub fn check_balance(style: Style) -> Spec {
    let source = of(CHECK_BALANCE, style);
    action("Check balance", source, Needs::CHAT, 30 * SECOND)
}

/// The script that does it all by itself.
#[must_use]
pub fn by_hand() -> Spec {
    main_job("One script", BY_HAND, Needs::ALL)
}

/// The lines of `source` that do something: no blank ones, no comments.
#[must_use]
pub fn lines(source: &str) -> usize {
    source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("//"))
        .count()
}

/// `source` compiled by the real engine, with everything the spike's server has declared.
#[must_use]
pub fn program(source: &str) -> Arc<Program> {
    let draft = ScriptDraft {
        api: 2,
        source: source.to_owned(),
        leash: 8,
        tool_guard: 2,
        block_guard: Vec::new(),
        messages: vec![
            message("sell_menu", "/sell"),
            message("balance", "/balance"),
            message("home", "/home farm"),
            MessageDraft {
                values: vec![ValueDraft {
                    name: "amount".to_owned(),
                    kind: ValueKind::Decimal {
                        min: 1.0,
                        max: 1_000_000.0,
                        places: 2,
                    },
                }],
                ..message("pay", "/pay AfkMain {amount}")
            },
        ],
        patterns: vec![
            reply("balance", "Balance: ${amount}"),
            reply("paid", "You paid AfkMain ${amount}."),
        ],
        signs: Vec::new(),
    };
    let script = Script::try_from(draft).expect("a scripted mode's body");
    match compile(&script) {
        Ok(program) => Arc::new(program),
        Err(error) => panic!("a script doesn't compile: {error}\n{source}"),
    }
}

fn message(key: &str, text: &str) -> MessageDraft {
    MessageDraft {
        key: key.to_owned(),
        text: text.to_owned(),
        values: Vec::new(),
    }
}

/// A reply pattern with one amount in it.
fn reply(key: &str, text: &str) -> PatternDraft {
    PatternDraft {
        key: key.to_owned(),
        when: When::Reply,
        text: text.to_owned(),
        captures: vec![CaptureDraft {
            name: "amount".to_owned(),
            kind: CaptureKind::Amount {
                min: 0.0,
                max: 1_000_000_000.0,
                decimal_mark: DecimalMark::Point,
            },
        }],
    }
}
