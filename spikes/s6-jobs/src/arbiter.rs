//! The arbiter: it stands between several scripts and one bot, and says whose turn it is.
//!
//! **What it knows of a script** is what any runtime of `fleet-script` knows: what the script
//! asked for, whether a click's fate or a reply is still to come, which timers it has. Where
//! the design needs something the engine doesn't have (a pause, a resume, "I'm finished"),
//! reserved names stand in for it: `s6:run`, `s6:pause` and `s6:resume` are timers handed in,
//! `s6:done` and `s6:failed …` are log lines read back.
//!
//! **The leases aren't stored, they're read off** ([`Arbiter::owner`]): from who is running,
//! whether the main job is paused, and whether a person has the bot. So they can't disagree
//! with it.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

use fleet_core::mc::{MenuCommand, MenuView};
use fleet_core::script::menu::{ClickGate, Screen, ScreenKind, StateId, WindowId};
use fleet_core::script::{ChatWatch, HookEvent, Input, Limited, MouseButton, Observed, TimerName};
use fleet_script::{Action, Instance, Moment, Outcome, Program};
use fleet_testkit::stopwatch::ManualStopwatch;

use crate::limits::{BotLimiter, holdable};
use crate::scripts::{Schedule, Spec};
use crate::trace::{Kind, Needs, Trace};
use crate::world::{News, World};
use crate::{MINUTE, Ms, SECOND, at, ms};

/// What a pause looks like to a job's author.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Style {
    /// V1, no engine change: like a short disconnect. The resume is `on_join(false)`, and a
    /// task's turn ends when the script waits for nothing.
    LikeADisconnect,
    /// V2: `on_run`, `on_pause`, `on_resume`, and `task.done()`.
    Hooks,
}

/// How many things there are to have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Leases {
    /// One owner of everything.
    One,
    /// The body (keys, mouse, look, hotbar, screen) and the chat line, each with an owner.
    Two,
}

/// What a job's timers do while it's paused (V2; V1's start over).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Timers {
    /// They run on: what came due meanwhile runs at the resume, one right after the other.
    AllAtOnce,
    /// They stand still: each is due as much later as the pause was long.
    Shifted,
}

/// The variant, and the rules this spike found it needs. A test turns a rule off to show what
/// it's for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rules {
    pub style: Style,
    pub leases: Leases,
    pub timers: Timers,
    /// A hand-over waits until the bot's hands are past every limit, 0.5 s at most.
    pub settle: bool,
    /// A screen that opens for a main job without `on_menu_open` is a short pause: the arbiter
    /// closes it, and the job goes on once its button may go down again. The engine alone
    /// presses again at once, and gives up if that's too soon.
    pub screens_pause: bool,
    /// A task that waits for nothing after an unanswered command ends at once (V2).
    pub end_when_stuck: bool,
}

impl Rules {
    #[must_use]
    pub const fn new(style: Style, leases: Leases) -> Self {
        Self {
            style,
            leases,
            timers: Timers::Shifted,
            settle: true,
            screens_pause: true,
            end_when_stuck: true,
        }
    }
}

/// What a script is on this bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    Main,
    Task,
    Action,
}

/// Who has something of the bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    Nobody,
    Script(usize),
    Person,
}

/// How long tasks wait after a join, so the bot has its world and its job around it.
pub const AFTER_JOIN: Ms = 5 * SECOND;
/// How long a due task waits for the main job's safe point before its screen is closed for it.
pub const JOB_PATIENCE: Ms = 30 * SECOND;
/// How long a person waits for a running task before it's ended for them.
pub const PERSON_PATIENCE: Ms = 5 * SECOND;
/// How often a condition ("food under 10") may ask again.
const CONDITION_EVERY: Ms = MINUTE;

const RUN: &str = "s6:run";
const PAUSE: &str = "s6:pause";
const RESUME: &str = "s6:resume";
const DONE: &str = "s6:done";
const FAILED: &str = "s6:failed ";

/// What a task said about its turn, or what became of its script.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Said {
    Done,
    Failed(String),
    Broke(String),
}

/// How a turn ended, with a reason a person can read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ending {
    Finished,
    /// The task gave up, or its script broke.
    Failed(String),
    /// The watchdog ended it.
    Stopped(String),
    /// Something outside ended it: a kick, a death, a person. It's asked for again.
    Cut(String),
}

/// A turn that's over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnRecord {
    pub unit: usize,
    pub asked: Ms,
    pub started: Ms,
    pub ended: Ms,
    pub ending: Ending,
}

/// One hook that ran: how long on this PC, and how much work.
#[derive(Debug, Clone, Copy)]
pub struct HookTime {
    pub unit: usize,
    pub hook: &'static str,
    pub nanos: u64,
    pub operations: u64,
}

/// What a run of the arbiter counted.
#[derive(Debug, Clone, Default)]
pub struct Stats {
    pub turns: Vec<TurnRecord>,
    /// Actions a script tried with something it didn't have. **Must be 0.**
    pub foreign: u32,
    /// Releases by a script without the body: dropped, and allowed by a rule (V1's `on_join`
    /// begins with a release, whoever's it is).
    pub foreign_releases: u32,
    /// Asks that found the same task still waiting or running, and were left out.
    pub skipped: u32,
    /// What the engine refused a script: (unit, what, why) and how often.
    pub refused: BTreeMap<(usize, &'static str, &'static str), u32>,
    pub hooks: Vec<HookTime>,
    pub pauses: u32,
}

/// One script on this bot.
struct Unit {
    spec: Spec,
    /// What it needs, as the leases count it.
    needs: Needs,
    instance: Instance,
    /// Each unit has the windows it asked for: a reply goes to who asked.
    watch: ChatWatch,
    /// How far its clock is behind, by its pauses (V2 with timers that stand still).
    behind: Ms,
    ran_before: bool,
    said: Option<Said>,
    /// A command whose reply never came in this turn.
    unanswered: Option<String>,
    last_command: Option<String>,
    next_due: Option<Ms>,
}

/// A task or an action that wants its turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Ask {
    unit: usize,
    at: Ms,
}

/// A task or an action that has its turn.
#[derive(Debug, Clone, Copy)]
struct Turn {
    unit: usize,
    asked: Ms,
    started: Ms,
    begun: bool,
}

/// Where the main job is.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Job {
    /// It has what it needs of the bot.
    Active,
    /// It waits. The hotbar slot and the look it had are remembered.
    Paused { since: Ms, slot: u8, yaw: f32 },
    /// The bot isn't online.
    Away,
}

/// The person who may take the bot over with their own Minecraft.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Person {
    Elsewhere,
    Asked { at: Ms, length: Ms },
    Has { until: Ms },
}

/// What a click on a quick action's button is answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Clicked {
    /// It runs as soon as the farm is at a safe point: now, as a rule.
    Next,
    /// It waits for this one to finish.
    WaitsFor(&'static str),
    /// One of it waits already: nothing is queued.
    AlreadyWaiting,
}

pub struct Arbiter {
    pub rules: Rules,
    pub trace: Trace,
    pub stats: Stats,
    units: Vec<Unit>,
    job: Job,
    asks: Vec<Ask>,
    turns: Vec<Turn>,
    person: Person,
    limiter: BotLimiter,
    /// Nobody but the main job starts before this.
    quiet_until: Ms,
    /// Since when the main job has kept someone waiting for its safe point.
    blocked_since: Option<Ms>,
    /// When the main job gets the bot back, while the limits run out.
    resume_at: Option<Ms>,
    joined_before: bool,
}

/// What a call on an instance is.
enum Call {
    Event(HookEvent),
    Wake,
}

/// The main job is always unit 0.
pub const MAIN: usize = 0;

impl Arbiter {
    /// An arbiter for `specs`, of which the first is the main job.
    #[must_use]
    pub fn new(specs: Vec<Spec>, rules: Rules) -> Self {
        let mut lanes: Vec<String> = specs.iter().map(|spec| spec.name.to_owned()).collect();
        lanes.push("You".to_owned());
        let units: Vec<Unit> = specs
            .into_iter()
            .enumerate()
            .map(|(index, spec)| Unit {
                needs: match rules.leases {
                    Leases::One => Needs::ALL,
                    Leases::Two => spec.needs,
                },
                instance: instance(&spec.program, index),
                watch: ChatWatch::new(),
                behind: 0,
                ran_before: false,
                said: None,
                unanswered: None,
                last_command: None,
                next_due: match spec.when {
                    Schedule::Every { first, .. } => Some(first),
                    Schedule::Always | Schedule::Hungry { .. } | Schedule::Clicked => None,
                },
                spec,
            })
            .collect();
        Self {
            rules,
            trace: Trace::new(lanes),
            stats: Stats::default(),
            units,
            job: Job::Away,
            asks: Vec::new(),
            turns: Vec::new(),
            person: Person::Elsewhere,
            limiter: BotLimiter::default(),
            quiet_until: 0,
            blocked_since: None,
            resume_at: None,
            joined_before: false,
        }
    }

    // --- What a person does ----------------------------------------------------------

    /// A person clicked the button of the quick action `unit`. The answer comes at once.
    pub fn click(&mut self, unit: usize, now: Ms) -> Clicked {
        if self.waits(unit) {
            self.mark(unit, now, Kind::Refused, "Clicked again: already waiting.");
            return Clicked::AlreadyWaiting;
        }
        self.asks.push(Ask { unit, at: now });
        let ahead = self
            .turns
            .last()
            .map(|turn| self.units[turn.unit].spec.name);
        let answer = match ahead {
            Some(name) => format!("Clicked. It waits for “{name}”."),
            None => "Clicked.".to_owned(),
        };
        self.mark(unit, now, Kind::Asked, answer);
        ahead.map_or(Clicked::Next, Clicked::WaitsFor)
    }

    /// A person wants the bot for `length`.
    pub fn take_over(&mut self, length: Ms, now: Ms) {
        self.person = Person::Asked { at: now, length };
        let lane = self.units.len();
        self.trace
            .mark(lane, now, Kind::Asked, "You want to play this bot.");
    }

    // --- What a test and the page ask ------------------------------------------------

    /// Who has the body.
    #[must_use]
    pub fn body(&self) -> Owner {
        self.owner(Needs::BODY)
    }

    /// Who has the chat line.
    #[must_use]
    pub fn chat(&self) -> Owner {
        self.owner(Needs::CHAT)
    }

    fn owner(&self, what: Needs) -> Owner {
        if matches!(self.person, Person::Has { .. }) {
            return Owner::Person;
        }
        let running = self.turns.iter().map(|turn| turn.unit);
        let main = (self.job == Job::Active).then_some(MAIN);
        running
            .chain(main)
            .find(|unit| self.units[*unit].needs.meets(what))
            .map_or(Owner::Nobody, Owner::Script)
    }

    #[must_use]
    pub fn is_running(&self, unit: usize) -> bool {
        self.turns.iter().any(|turn| turn.unit == unit)
    }

    #[must_use]
    pub fn waits(&self, unit: usize) -> bool {
        self.asks.iter().any(|ask| ask.unit == unit)
    }

    /// Whether nobody but the main job has or wants the bot.
    #[must_use]
    pub fn is_calm(&self) -> bool {
        self.turns.is_empty() && self.asks.is_empty() && self.job == Job::Active
    }

    #[must_use]
    pub fn unit(&self, name: &str) -> usize {
        self.units
            .iter()
            .position(|unit| unit.spec.name == name)
            .unwrap_or_else(|| panic!("no unit is called {name}"))
    }

    #[must_use]
    pub fn unit_name(&self, unit: usize) -> &'static str {
        self.units[unit].spec.name
    }

    #[must_use]
    pub fn role(&self, unit: usize) -> Role {
        self.units[unit].spec.role
    }

    // --- Time ------------------------------------------------------------------------

    /// When the arbiter has something to do next by itself, after `now`.
    #[must_use]
    pub fn next(&self, now: Ms) -> Option<Ms> {
        let wakes = self.active().filter_map(|unit| self.wake_of(unit));
        let windows = self
            .units
            .iter()
            .filter_map(|unit| unit.watch.next_expiry())
            .map(|end| ms(end) + 1);
        let turns = self.turns.iter().map(|turn| {
            if turn.begun {
                turn.started + self.units[turn.unit].spec.limit
            } else {
                turn.started
            }
        });
        let dues = self.units.iter().filter_map(|unit| unit.next_due);
        let person = match self.person {
            Person::Elsewhere => None,
            Person::Asked { at, .. } => Some(at + PERSON_PATIENCE),
            Person::Has { until } => Some(until),
        };
        let waiting = (!self.asks.is_empty()).then_some(self.quiet_until);
        let blocked = self.blocked_since.map(|since| since + JOB_PATIENCE);
        wakes
            .chain(windows)
            .chain(turns)
            .chain(dues)
            .chain(
                [person, waiting, blocked, self.resume_at]
                    .into_iter()
                    .flatten(),
            )
            .filter(|next| *next > now)
            .min()
    }

    /// Does everything there is to do at the world's moment, one thing at a time: what the
    /// bot heard comes first, always.
    pub fn settle(&mut self, world: &mut World) {
        for _ in 0..100_000 {
            let busy = self.hears(world)
                || self.windows(world)
                || self.asks(world)
                || self.watchdog(world)
                || self.finishes(world)
                || self.hands_over(world)
                || self.begins(world)
                || self.wakes(world);
            self.trace.button(world.farming(), world.now);
            if !busy {
                return;
            }
        }
        panic!("the arbiter found no rest at {}", crate::clock(world.now));
    }

    // --- What the bot heard ----------------------------------------------------------

    fn hears(&mut self, world: &mut World) -> bool {
        let Some(news) = world.news.pop_front() else {
            return false;
        };
        let now = world.now;
        match news {
            News::Joined => {
                self.job = Job::Active;
                self.quiet_until = now + AFTER_JOIN;
                self.trace.takes(MAIN, self.units[MAIN].needs, now);
                let first = !self.joined_before;
                self.joined_before = true;
                let text = if first {
                    "The bot joined."
                } else {
                    "The bot is back."
                };
                self.mark(MAIN, now, Kind::Back, text);
                self.call(world, MAIN, Call::Event(HookEvent::Join { first }));
            }
            News::Kicked => {
                self.mark(MAIN, now, Kind::Kick, "The server kicked the bot.");
                self.cut_all(world, "the server kicked the bot");
                self.trace.gives_back(MAIN, now);
                self.job = Job::Away;
                self.resume_at = None;
                self.units[MAIN].instance.disconnected();
                self.units[MAIN].watch.clear();
            }
            News::Died => {
                self.mark(MAIN, now, Kind::Death, "The bot died.");
                self.cut_all(world, "the bot died");
                if let Job::Paused { since, .. } = self.job {
                    self.trace.takes(MAIN, self.units[MAIN].needs, now);
                    self.shift(now - since);
                }
                self.resume_at = None;
                self.job = Job::Active;
                self.call(world, MAIN, Call::Event(HookEvent::Death));
            }
            News::Respawned => {
                self.quiet_until = now + AFTER_JOIN;
                self.mark(MAIN, now, Kind::Back, "The bot lives again.");
                // V1's job lost its timers if it was paused when the bot died. The turn that was
                // cut off runs again, and its end is the job's next `on_join`.
                self.call(world, MAIN, Call::Event(HookEvent::Respawn));
            }
            News::ScreenOpened(title) => {
                let owner = self.body();
                let lane = self.lane_of(owner);
                self.mark(
                    lane,
                    now,
                    Kind::ScreenOpened,
                    format!("The screen “{title}” opened."),
                );
                match owner {
                    Owner::Script(MAIN)
                        if self.rules.screens_pause && !self.units[MAIN].spec.knows_screens =>
                    {
                        self.pauses(world);
                        world.close_screen();
                    }
                    Owner::Script(unit) => {
                        self.call(world, unit, Call::Event(HookEvent::MenuOpen));
                    }
                    // Between two owners: nobody is there to deal with it.
                    Owner::Nobody => world.close_screen(),
                    Owner::Person => {}
                }
            }
            News::ScreenChanged => {
                if let Owner::Script(unit) = self.body() {
                    self.call(world, unit, Call::Event(HookEvent::MenuUpdate));
                }
            }
            News::ScreenClosed => {
                let owner = self.body();
                self.mark(
                    self.lane_of(owner),
                    now,
                    Kind::ScreenClosed,
                    "The screen closed.",
                );
                if let Owner::Script(unit) = owner {
                    self.call(world, unit, Call::Event(HookEvent::MenuClose));
                }
            }
            News::Clicked { by, outcome } => {
                // A fate that comes after its turn is nobody's.
                if self.active().any(|unit| unit == by) {
                    self.call(world, by, Call::Event(HookEvent::Click(outcome)));
                }
            }
            News::UsedUp => {
                if let Owner::Script(unit) = self.body() {
                    self.units[unit]
                        .instance
                        .let_go([Input::Mouse(MouseButton::Right)]);
                }
            }
            News::Sent { by, send, text } => {
                self.mark(by, now, Kind::Command, format!("Typed {text}"));
                let unit = &mut self.units[by];
                unit.watch.sent(send, at(now));
                unit.last_command = Some(text);
            }
            News::Line(line) => self.line(world, &line),
        }
        true
    }

    /// The server printed `line`: it goes to whoever has the chat line.
    fn line(&mut self, world: &mut World, line: &str) {
        let owner = self.chat();
        let lane = self.lane_of(owner);
        self.mark(lane, world.now, Kind::Reply, format!("The server: {line}"));
        let Owner::Script(unit) = owner else {
            return;
        };
        let program = Arc::clone(&self.units[unit].spec.program);
        let patterns = program.script().patterns();
        let found = self.units[unit]
            .watch
            .observe(patterns, line, at(world.now));
        if let Observed::Match(found) = found {
            self.units[unit].last_command = None;
            self.call(world, unit, Call::Event(HookEvent::Chat(found)));
        }
    }

    // --- Who wants a turn ------------------------------------------------------------

    /// A schedule or a condition asks for a turn: at most one of each task waits.
    fn asks(&mut self, world: &World) -> bool {
        let now = world.now;
        for unit in 0..self.units.len() {
            let why = match self.units[unit].spec.when {
                Schedule::Every { ms, .. } => {
                    let Some(due) = self.units[unit].next_due.filter(|due| *due <= now) else {
                        continue;
                    };
                    // The next one is a whole number of periods on: none is caught up on.
                    self.units[unit].next_due = Some(due + ms * ((now - due) / ms + 1));
                    "It's due.".to_owned()
                }
                Schedule::Hungry { under } => {
                    let waited = self.units[unit].next_due.is_none_or(|due| due <= now);
                    self.units[unit].next_due.take_if(|due| *due <= now);
                    if !waited || !world.can_act() || world.food() >= under {
                        continue;
                    }
                    self.units[unit].next_due = Some(now + CONDITION_EVERY);
                    format!("Food is at {}.", world.food())
                }
                Schedule::Always | Schedule::Clicked => continue,
            };
            if self.waits(unit) || self.is_running(unit) {
                self.stats.skipped += 1;
            } else {
                self.asks.push(Ask { unit, at: now });
                self.mark(unit, now, Kind::Asked, why);
            }
            return true;
        }
        false
    }

    /// Who's next: a person's clicks first, then the tasks, each by when they asked, then by
    /// their place in the bot's list.
    fn in_order(&self) -> Vec<Ask> {
        let mut asks = self.asks.clone();
        asks.sort_by_key(|ask| {
            let task = self.units[ask.unit].spec.role != Role::Action;
            (task, ask.at, ask.unit)
        });
        asks
    }

    // --- Handing the bot over --------------------------------------------------------

    fn hands_over(&mut self, world: &mut World) -> bool {
        if !world.can_act() {
            return false;
        }
        if self.person != Person::Elsewhere {
            return self.person_first(world);
        }
        let mut taken = Needs::NONE;
        let mut job_blocks = false;
        if world.now >= self.quiet_until {
            for ask in self.in_order() {
                let needs = self.units[ask.unit].needs;
                let free = !needs.meets(taken)
                    && !self
                        .turns
                        .iter()
                        .any(|turn| self.units[turn.unit].needs.meets(needs))
                    && !(needs.body && self.job != Job::Active && world.click_pending());
                if free && self.job_yields(needs, world) {
                    self.blocked_since = None;
                    self.starts(ask, world);
                    return true;
                }
                job_blocks |= free;
                // Whoever comes later may not take what this one waits for.
                taken = taken.with(needs);
            }
        }
        if !job_blocks {
            self.blocked_since = None;
        } else if self.job_is_out_of_time(world) {
            return true;
        }
        self.resumes(world)
    }

    /// Whether the main job gives up `needs` now: it's at a safe point, or has none of it.
    fn job_yields(&self, needs: Needs, world: &World) -> bool {
        let mine = self.units[MAIN].needs.meets(needs);
        !(self.job == Job::Active && mine) || self.is_safe(MAIN, world)
    }

    /// **The safe point:** no screen open, no click whose fate is unknown, no reply window
    /// open, no command still waiting to leave.
    fn is_safe(&self, unit: usize, world: &World) -> bool {
        let state = &self.units[unit];
        !(state.needs.body && (world.screen_open() || world.click_pending()))
            && !state.instance.awaits_fate()
            && state.watch.is_idle()
            && !world.has_queued(unit)
    }

    /// The main job has kept a due task waiting for its safe point: after a while its screen
    /// is closed for it, as a server may close any screen.
    fn job_is_out_of_time(&mut self, world: &mut World) -> bool {
        let since = *self.blocked_since.get_or_insert(world.now);
        if world.now - since < JOB_PATIENCE {
            return false;
        }
        self.blocked_since = Some(world.now);
        self.mark(
            MAIN,
            world.now,
            Kind::Problem,
            "Its screen was closed for it: a task had waited 30 s for its turn.",
        );
        world.close_screen();
        self.units[MAIN].watch.clear();
        true
    }

    /// The bot is `ask.unit`'s now.
    fn starts(&mut self, ask: Ask, world: &mut World) {
        let now = world.now;
        self.asks.retain(|waiting| *waiting != ask);
        let needs = self.units[ask.unit].needs;
        if self.job == Job::Active && self.units[MAIN].needs.meets(needs) {
            self.pauses(world);
        }
        self.resume_at = None;
        let settles = self.rules.settle && needs.body;
        let started = if settles {
            self.limiter.hands_free_at(now)
        } else {
            now
        };
        self.trace.takes(ask.unit, needs, now);
        self.turns.push(Turn {
            unit: ask.unit,
            asked: ask.at,
            started,
            begun: false,
        });
    }

    /// A turn whose limits have run out begins with its first hook.
    fn begins(&mut self, world: &mut World) -> bool {
        let now = world.now;
        let Some(turn) = self
            .turns
            .iter_mut()
            .find(|turn| !turn.begun && turn.started <= now)
        else {
            return false;
        };
        turn.begun = true;
        let unit = turn.unit;
        self.mark(unit, now, Kind::Started, "Its turn begins.");
        if self.role(unit) == Role::Action {
            // A quick action remembers nothing from the last click.
            self.units[unit].instance = instance(&self.units[unit].spec.program, unit);
        }
        let first = !self.units[unit].ran_before;
        self.units[unit].ran_before = true;
        let event = match self.rules.style {
            Style::LikeADisconnect => HookEvent::Join { first },
            Style::Hooks => reserved(RUN),
        };
        self.call(world, unit, Call::Event(event));
        true
    }

    /// The main job stops for someone else.
    fn pauses(&mut self, world: &mut World) {
        let now = world.now;
        self.stats.pauses += 1;
        self.job = Job::Paused {
            since: now,
            slot: world.selected(),
            yaw: world.yaw(),
        };
        self.trace.gives_back(MAIN, now);
        self.mark(MAIN, now, Kind::Paused, "Paused: it lets go of everything.");
        match self.rules.style {
            Style::LikeADisconnect => {
                self.units[MAIN].instance.disconnected();
                self.units[MAIN].watch.clear();
            }
            Style::Hooks if self.units[MAIN].spec.knows_pauses => {
                self.call(world, MAIN, Call::Event(reserved(PAUSE)));
                self.units[MAIN].instance.let_go(holdable());
            }
            // It hears nothing. The engine still knows what it holds, and presses it again.
            Style::Hooks => {}
        }
        world.release_all();
    }

    /// The main job goes on, once nobody has or can take what it needs.
    fn resumes(&mut self, world: &mut World) -> bool {
        let now = world.now;
        let Job::Paused { since, slot, yaw } = self.job else {
            return false;
        };
        let needs = self.units[MAIN].needs;
        if self
            .turns
            .iter()
            .any(|turn| self.units[turn.unit].needs.meets(needs))
            || world.click_pending()
        {
            return false;
        }
        let ready = if self.rules.settle {
            self.limiter.hands_free_at(now)
        } else {
            now
        };
        if ready > now {
            self.resume_at = Some(ready);
            return false;
        }
        self.resume_at = None;
        self.shift(now - since);
        self.job = Job::Active;
        self.trace.takes(MAIN, needs, now);
        self.mark(MAIN, now, Kind::Resumed, "It goes on.");
        match self.rules.style {
            Style::LikeADisconnect => {
                self.call(world, MAIN, Call::Event(HookEvent::Join { first: false }));
            }
            Style::Hooks if self.units[MAIN].spec.knows_pauses => {
                self.call(world, MAIN, Call::Event(reserved(RESUME)));
            }
            Style::Hooks => self.puts_back(world, slot, yaw),
        }
        true
    }

    /// For a job without the two hooks: the slot, the look and what it held are put back.
    ///
    /// The engine already does the last part for a script without `on_menu_open` when a
    /// server's screen opens: it closes the screen and presses again what was held. So it's
    /// shown such a screen here, and the close is left out.
    fn puts_back(&mut self, world: &mut World, slot: u8, yaw: f32) {
        self.limiter.act(Limited::Hotbar, world.now);
        world.select(slot);
        if (world.yaw() - yaw).abs() > f32::EPSILON {
            self.limiter.act(Limited::LookAt, world.now);
            world.look(yaw);
        }
        let id = ClickGate::new().opened(WindowId::new(1));
        let screen = Screen::new(id, StateId::new(1), ScreenKind::Generic9x3, "", [], None);
        let menu = MenuView {
            screen: Some(screen),
            ..world.menu()
        };
        self.call_seeing(world, MAIN, Call::Event(HookEvent::MenuOpen), &menu);
    }

    /// The main job's timers stood still for `length`.
    fn shift(&mut self, length: Ms) {
        if self.rules.style == Style::Hooks && self.rules.timers == Timers::Shifted {
            self.units[MAIN].behind += length;
        }
    }

    /// A person wants the bot, or has it: nobody else starts.
    fn person_first(&mut self, world: &mut World) -> bool {
        let (now, lane) = (world.now, self.units.len());
        match self.person {
            Person::Elsewhere => false,
            Person::Has { until } if now >= until => {
                self.person = Person::Elsewhere;
                world.person = false;
                self.trace.gives_back(lane, now);
                self.trace
                    .mark(lane, now, Kind::Finished, "You gave the bot back.");
                true
            }
            Person::Has { .. } => false,
            Person::Asked { at, length } => {
                if now - at >= PERSON_PATIENCE && !self.turns.is_empty() {
                    self.cut_all(world, "you took the bot over");
                    return true;
                }
                let safe = self.job != Job::Active || self.is_safe(MAIN, world);
                if !self.turns.is_empty() || !safe || world.click_pending() {
                    return false;
                }
                if self.job == Job::Active {
                    self.pauses(world);
                }
                self.resume_at = None;
                self.person = Person::Has {
                    until: now + length,
                };
                world.person = true;
                self.trace.takes(lane, Needs::ALL, now);
                self.trace
                    .mark(lane, now, Kind::Person, "You play the bot yourself.");
                true
            }
        }
    }

    // --- How a turn ends -------------------------------------------------------------

    fn finishes(&mut self, world: &mut World) -> bool {
        for index in 0..self.turns.len() {
            let Turn { unit, begun, .. } = self.turns[index];
            if !begun {
                continue;
            }
            let state = &self.units[unit];
            let ending = match &state.said {
                Some(Said::Broke(why)) => Some(Ending::Failed(why.clone())),
                // What it did last still has to be over: a click's fate, a command's leaving.
                Some(_) if state.instance.awaits_fate() || world.has_queued(unit) => None,
                Some(Said::Failed(why)) => Some(Ending::Failed(why.clone())),
                Some(Said::Done) => Some(Ending::Finished),
                None if !self.waits_for_nothing(unit, world) => None,
                None => match (&state.unanswered, self.rules.style) {
                    (Some(why), Style::LikeADisconnect) => Some(Ending::Failed(why.clone())),
                    (Some(why), Style::Hooks) if self.rules.end_when_stuck => {
                        Some(Ending::Failed(why.clone()))
                    }
                    (None, Style::LikeADisconnect) => Some(Ending::Finished),
                    (_, Style::Hooks) => None,
                },
            };
            if let Some(ending) = ending {
                self.ends(index, ending, world);
                return true;
            }
        }
        false
    }

    /// Whether nothing is left that could call one of `unit`'s hooks again: no timer, no
    /// window, no screen, no fate, no command on its way out, nothing held.
    fn waits_for_nothing(&self, unit: usize, world: &World) -> bool {
        let state = &self.units[unit];
        self.is_safe(unit, world)
            && state.instance.timers() == 0
            && state.instance.next_wake().is_none()
            && !holdable().any(|input| state.instance.is_held(input))
    }

    /// A turn that takes longer than its limit is ended.
    fn watchdog(&mut self, world: &mut World) -> bool {
        let late = self.turns.iter().position(|turn| {
            turn.begun && world.now - turn.started >= self.units[turn.unit].spec.limit
        });
        let Some(index) = late else {
            return false;
        };
        let state = &self.units[self.turns[index].unit];
        let doing = match (world.screen_title(), &state.last_command, &state.unanswered) {
            (Some(title), _, _) if state.needs.body => {
                format!("the screen “{title}” was still open")
            }
            (_, _, Some(why)) => why.clone(),
            (_, Some(command), None) => format!("it typed {command} and nothing came back"),
            (_, None, None) => "it never said it was finished".to_owned(),
        };
        let limit = state.spec.limit / SECOND;
        self.ends(
            index,
            Ending::Stopped(format!("stopped after {limit} s: {doing}")),
            world,
        );
        true
    }

    /// Every turn ends for `why`, and is asked for again.
    fn cut_all(&mut self, world: &mut World, why: &str) {
        while !self.turns.is_empty() {
            self.ends(0, Ending::Cut(why.to_owned()), world);
        }
    }

    /// The turn is over: the screen is closed, everything is let go of, and what the script
    /// still waited for is forgotten.
    fn ends(&mut self, index: usize, ending: Ending, world: &mut World) {
        let now = world.now;
        let turn = self.turns.remove(index);
        let unit = turn.unit;
        let (kind, text) = match &ending {
            Ending::Finished => (Kind::Finished, "Finished.".to_owned()),
            Ending::Failed(why) => (Kind::Failed, format!("Failed: {why}.")),
            Ending::Stopped(why) => (Kind::Stopped, format!("It was {why}.")),
            Ending::Cut(why) => (Kind::Cut, format!("Interrupted: {why}. It runs again.")),
        };
        if self.units[unit].needs.body && world.can_act() {
            world.close_screen();
            world.release_all();
        }
        world.unqueue(unit);
        self.trace.gives_back(unit, now);
        self.mark(unit, now, kind, text);
        let anew = matches!(ending, Ending::Failed(_) | Ending::Stopped(_));
        let state = &mut self.units[unit];
        state.watch.clear();
        state.instance.disconnected();
        if anew {
            state.instance = instance(&state.spec.program, unit);
        }
        state.said = None;
        state.unanswered = None;
        state.last_command = None;
        if matches!(ending, Ending::Cut(_)) && !self.waits(unit) {
            self.asks.push(Ask { unit, at: now });
        }
        let started = turn.started.min(now);
        self.stats.turns.push(TurnRecord {
            unit,
            asked: turn.asked,
            started,
            ended: now,
            ending,
        });
    }

    // --- Running the scripts ---------------------------------------------------------

    /// The scripts that may run: the ones whose turn it is, and the main job while it's
    /// active.
    fn active(&self) -> impl Iterator<Item = usize> {
        let running = self
            .turns
            .iter()
            .filter(|turn| turn.begun)
            .map(|turn| turn.unit);
        running.chain((self.job == Job::Active).then_some(MAIN))
    }

    /// When `unit` wants to be woken, in the run's time.
    fn wake_of(&self, unit: usize) -> Option<Ms> {
        let unit = &self.units[unit];
        unit.instance.next_wake().map(|wake| ms(wake) + unit.behind)
    }

    /// Wakes one script that's due: one hook at a time, as the runtime does.
    fn wakes(&mut self, world: &mut World) -> bool {
        let due = self
            .active()
            .find(|unit| self.wake_of(*unit).is_some_and(|wake| wake <= world.now));
        let Some(unit) = due else {
            return false;
        };
        self.call(world, unit, Call::Wake);
        true
    }

    /// Reply windows that ran out.
    fn windows(&mut self, world: &World) -> bool {
        for unit in 0..self.units.len() {
            if self.units[unit].watch.expired(at(world.now)).is_empty() {
                continue;
            }
            let state = &mut self.units[unit];
            let command = state.last_command.take().unwrap_or_default();
            let why = format!("the server didn't answer {command} in time");
            state.unanswered = Some(why);
            self.mark(
                unit,
                world.now,
                Kind::Problem,
                format!("No answer to {command}."),
            );
            return true;
        }
        false
    }

    fn call(&mut self, world: &mut World, unit: usize, call: Call) {
        let menu = world.menu();
        self.call_seeing(world, unit, call, &menu);
    }

    fn call_seeing(&mut self, world: &mut World, unit: usize, call: Call, menu: &MenuView) {
        let now = world.now;
        let facts = world.facts();
        let pausing =
            matches!(&call, Call::Event(HookEvent::Timer(name)) if name.as_str() == PAUSE);
        let state = &mut self.units[unit];
        let moment = Moment {
            facts: &facts,
            now: at(now - state.behind),
            presence: world.presence(),
            leash: None,
            menu,
            name: "AfkBot1",
        };
        let mut limiter = self.limiter.seen(state.behind);
        let watch = Instant::now();
        let (hook, ran) = match &call {
            Call::Event(event) => {
                let hook = match event {
                    HookEvent::Timer(name) if name.as_str() == RUN => "on_run",
                    HookEvent::Timer(name) if name.as_str() == PAUSE => "on_pause",
                    HookEvent::Timer(name) if name.as_str() == RESUME => "on_resume",
                    _ => event.hook().name(),
                };
                (hook, state.instance.handle(event, &moment, &mut limiter))
            }
            Call::Wake => ("on_timer", state.instance.wake(&moment, &mut limiter)),
        };
        let nanos = u64::try_from(watch.elapsed().as_nanos()).unwrap_or(u64::MAX);
        self.limiter.learn(&limiter, state.behind, now);
        for refused in &ran.refused {
            let entry = (unit, refused.asked.as_str(), refused.reason.as_str());
            *self.stats.refused.entry(entry).or_default() += refused.times;
            if entry.2 == "too_soon" {
                let what = match entry.1 {
                    "press" => "press its button",
                    "look" => "turn its head",
                    "hotbar" => "change the item in its hand",
                    other => other,
                };
                let text = format!("It wanted to {what} too soon after the last time: refused.");
                self.trace.mark(unit, now, Kind::Problem, text);
            }
        }
        match &ran.outcome {
            Outcome::Ran { operations } => {
                let operations = *operations;
                self.stats.hooks.push(HookTime {
                    unit,
                    hook,
                    nanos,
                    operations,
                });
            }
            Outcome::Stopped(error) => {
                let text = format!("its script stopped: {error}");
                self.mark(unit, now, Kind::Problem, text.clone());
                self.units[unit].said = Some(Said::Broke(text));
            }
            Outcome::NotDefined | Outcome::Ended { .. } | Outcome::Over => {}
        }
        for action in ran.actions {
            self.performs(world, unit, action, pausing);
        }
    }

    /// Does what a script asked for, if it has what that takes.
    fn performs(&mut self, world: &mut World, unit: usize, action: Action, pausing: bool) {
        // A script that's being paused has no more to do than let go.
        let has = |lease: Owner| !pausing && lease == Owner::Script(unit);
        let (body, chat) = (has(self.body()), has(self.chat()));
        match action {
            Action::Log(line) => self.reads(unit, &line, world.now),
            Action::ReleaseAll | Action::ReleaseKeys | Action::Release(_) if !body => {
                // Whoever doesn't have the body holds nothing. Letting it through would let go
                // of what someone else holds.
                self.stats.foreign_releases += u32::from(!pausing);
            }
            Action::ReleaseAll => world.release_all(),
            Action::ReleaseKeys => world.release_keys(),
            Action::Release(input) => world.release(input),
            Action::Send { id, message, .. } if chat => {
                world.send(unit, id, message.as_str().to_owned());
            }
            Action::Expect {
                send,
                pattern,
                window,
            } if chat => {
                let _ = self.units[unit].watch.expect(send, pattern, window);
            }
            Action::Press { input, kind } if body => world.press(input, kind),
            Action::SelectHotbar(slot) if body => world.select(slot.get()),
            Action::LookAt { yaw, .. } if body => {
                let row = if yaw < 0.0 { "east" } else { "west" };
                self.mark(
                    unit,
                    world.now,
                    Kind::Look,
                    format!("Turns to its {row} row."),
                );
                world.look(yaw as f32);
            }
            // The fake screen of `puts_back` isn't there to close.
            Action::Menu(MenuCommand::Close(_)) if body && !world.screen_open() => {}
            Action::Menu(command) if body => world.menu_command(unit, &command),
            Action::LookTurn { .. }
            | Action::LookAtPosition(_)
            | Action::Mount(_)
            | Action::Dismount
                if body => {}
            other => {
                self.stats.foreign += 1;
                let name = format!("{other:?}");
                let name = name.split([' ', '(']).next().unwrap_or_default();
                let text = format!("It tried {name} without having the bot: left out.");
                self.mark(unit, world.now, Kind::Problem, text);
            }
        }
    }

    /// A line of a script's log: the reserved ones stand in for calls the engine doesn't have.
    fn reads(&mut self, unit: usize, line: &str, now: Ms) {
        if line == DONE {
            self.units[unit].said = Some(Said::Done);
        } else if let Some(why) = line.strip_prefix(FAILED) {
            let why = why.trim_end_matches('.').to_owned();
            self.units[unit].said = Some(Said::Failed(why));
        } else {
            self.mark(unit, now, Kind::Note, line);
        }
    }

    // --- Small things ----------------------------------------------------------------

    fn lane_of(&self, owner: Owner) -> usize {
        match owner {
            Owner::Script(unit) => unit,
            Owner::Person => self.units.len(),
            Owner::Nobody => MAIN,
        }
    }

    fn mark(&mut self, lane: usize, now: Ms, kind: Kind, text: impl Into<String>) {
        self.trace.mark(lane, now, kind, text);
    }
}

/// A new start of `program`: its own state, its own random numbers, and a stopwatch that
/// stands still, so a run is the same on every PC.
fn instance(program: &Arc<Program>, unit: usize) -> Instance {
    let seed = 7 + u64::try_from(unit).unwrap();
    Instance::new(
        Arc::clone(program),
        seed,
        Arc::new(ManualStopwatch::standing()),
    )
}

/// A reserved timer: stands in for a hook the engine doesn't have.
fn reserved(name: &str) -> HookEvent {
    HookEvent::Timer(TimerName::try_from(name).unwrap())
}
