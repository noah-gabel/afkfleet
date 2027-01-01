//! What a visit found, and how it's written down. Nothing here has a field for the account, the
//! server's name or anyone else's: a kick's words come in cleaned.

use std::{cmp::Reverse, collections::BTreeMap, fmt::Write as _, time::Duration};

use crate::filter::Said;

/// The plugin's questions, read from its own lines and its own clock.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Questions {
    /// The view distance the server gave first, in chunks.
    pub distance: Option<u64>,
    /// The one it gave last: the questions are asked with one less, and need three or more.
    most: Option<u64>,
    /// The bot is in the world. A change of worlds before that belongs to the join.
    pub joined: bool,
    /// The worlds the bot was moved out of, and the one it's in. Behind a proxy each may be another
    /// server, so what one of them answered says nothing of the next.
    before: Vec<World>,
    pub now: World,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct World {
    /// How the questions by the view distance ended: the time an answer took, or none came.
    pub asked: Vec<Outcome>,
    /// The same for the way in reserve, `/geyser statistics`.
    pub statistics: Vec<Outcome>,
    /// Since when a question is out.
    open: Option<u64>,
    open_statistics: Option<u64>,
    begun: Option<u64>,
}

/// What the questions in one world come to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Unasked,
    /// The last one was answered.
    Yes,
    /// None was.
    No,
    /// Some were and the last one wasn't, or one is still out.
    Unclear,
}

impl World {
    pub fn answer(&self) -> Answer {
        match self.asked.last() {
            _ if self.open.is_some() => Answer::Unclear,
            None => Answer::Unasked,
            Some(Outcome::Answered { .. }) => Answer::Yes,
            Some(Outcome::None) if self.asked.iter().all(|outcome| *outcome == Outcome::None) => {
                Answer::No
            }
            Some(Outcome::None) => Answer::Unclear,
        }
    }

    /// What the summary makes of it. One question alone can be lost: a proxy may already have taken the
    /// server away from the bot, and nothing here sees that.
    fn verdict(&self) -> Answer {
        match self.answer() {
            Answer::No if self.asked.len() == 1 => Answer::Unclear,
            answer => answer,
        }
    }

    /// What the way in reserve did here, if it was tried.
    fn reserve(&self) -> String {
        match self.statistics.len() {
            0 if self.open_statistics.is_some() => {
                "; nothing had come by the way in reserve".into()
            }
            0 => String::new(),
            count => format!("; the way in reserve worked {}", times(count)),
        }
    }

    fn is_untouched(&self) -> bool {
        self.asked.is_empty()
            && self.statistics.is_empty()
            && self.open.is_none()
            && self.open_statistics.is_none()
    }

    /// How many of its questions were answered, and whether one was still out.
    fn count(&self) -> String {
        if self.asked.is_empty() {
            return if self.open.is_some() {
                "the first question was still open".into()
            } else {
                "no question was asked".into()
            };
        }
        let open = if self.open.is_some() {
            ", and one more was still open"
        } else {
            ""
        };
        format!(
            "{} of {} questions answered{open}",
            answered(&self.asked).len(),
            self.asked.len()
        )
    }
}

/// Geyser goes through a second world to get the bot into a new one of the same kind. The plugin asks
/// a second after a move, so nothing was asked in one that stood for less.
const PASSING: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Answered { after: Duration },
    None,
}

impl Questions {
    /// Takes one of the plugin's lines.
    pub fn take(&mut self, said: Said, numbers: &[u64], nanos: Option<u64>) {
        let now = &mut self.now;
        let nanos = nanos.unwrap_or_default();
        let after = |from: u64| Outcome::Answered {
            after: Duration::from_nanos(nanos.saturating_sub(from)),
        };
        match said {
            Said::World => {
                let passing = now.begun.map_or(!self.joined, |begun| {
                    Duration::from_nanos(nanos.saturating_sub(begun)) < PASSING
                });
                let left = std::mem::replace(
                    now,
                    World {
                        begun: Some(nanos),
                        ..World::default()
                    },
                );
                if !(passing && left.is_untouched()) {
                    self.before.push(left);
                }
            }
            Said::Distance => {
                now.begun = now.begun.or(Some(nanos));
                self.distance = self.distance.or_else(|| numbers.first().copied());
                self.most = numbers.first().copied();
            }
            // Asked once more for want of an answer: still the same question.
            Said::Asks => now.open = now.open.or(Some(nanos)),
            Said::Answered => now.asked.extend(now.open.take().map(after)),
            // Only for a question that is out here: the plugin's timer of one from the world before runs on.
            Said::NoAnswer => now.asked.extend(now.open.take().map(|_| Outcome::None)),
            Said::AsksStatistics => now.open_statistics = now.open_statistics.or(Some(nanos)),
            Said::Statistics => now.statistics.extend(now.open_statistics.take().map(after)),
            _ => {}
        }
    }

    /// The answer's words when the worlds don't agree. The last one may be a lobby that the game server
    /// threw the bot back to, so its answer alone is neither a yes nor a no.
    fn no_one_answer(&self) -> Option<String> {
        let last = self.now.verdict();
        let others = |answer| self.before.iter().any(|world| world.verdict() == answer);
        let words = match last {
            Answer::Yes if others(Answer::No) => "the worlds differ",
            Answer::No if others(Answer::Yes) => "the worlds differ",
            Answer::Yes if others(Answer::Unasked) || others(Answer::Unclear) => {
                "not known for every world"
            }
            _ => return None,
        };
        let found = if last == Answer::Yes {
            format!(
                "answered {} of {} questions, and that may be only a lobby the bot was put back to",
                answered(&self.now.asked).len(),
                self.now.asked.len()
            )
        } else {
            format!(
                "didn't answer (asked {}, each time for five seconds), and another one did",
                times(self.now.asked.len())
            )
        };
        Some(format!(
            "**{words}**, so go by the line for each world below. The last of the {} it was in {found}",
            self.moves() + 1
        ))
    }

    /// How often the bot was put into another world.
    pub fn moves(&self) -> usize {
        self.before.len()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Login {
    /// The tool never came to it.
    NotTried,
    Fresh,
    /// One kept from an earlier run.
    Kept,
    TimedOut,
    Failed(Option<&'static str>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    NotAsked,
    Shown {
        protocol: u32,
        version: String,
        https: bool,
    },
    /// It answers, and says nothing of itself.
    Unnamed {
        https: bool,
    },
    None(&'static str),
}

/// A kick, its words already cleaned.
#[derive(Debug, Clone, PartialEq)]
pub struct Kick {
    pub after: Duration,
    pub words: String,
}

/// One step of the menu trial.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub what: String,
    pub fate: String,
    pub took: Option<Duration>,
}

/// How far the menu trial came.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    /// Its command never went out, and why.
    NotBegun(&'static str),
    /// It's under way. At the end of a visit that means that it was cut off.
    Running,
    Stopped(&'static str),
    Whole,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Menu {
    pub stacks: usize,
    pub rows: Option<u16>,
    pub steps: Vec<Step>,
    pub how: How,
    /// Whether every stack was back with the bot after the menu was closed.
    pub all_back: Option<bool>,
}

impl Menu {
    pub const fn new(stacks: usize) -> Self {
        Self {
            stacks,
            rows: None,
            steps: Vec::new(),
            how: How::NotBegun("the visit ended before it"),
            all_back: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Findings {
    pub status: Status,
    pub login: Login,
    pub wanted_stay: Duration,
    /// How long the join took.
    pub joined: Option<Duration>,
    pub stayed: Option<Duration>,
    pub questions: Questions,
    /// How many commands the server offers, and which of a proxy's own are among them.
    pub commands: Option<(u64, Vec<&'static str>)>,
    /// The server told the client to go to another address.
    pub elsewhere: bool,
    pub died: bool,
    pub kicks: Vec<Kick>,
    /// Why the visit ended before its time, in the tool's own words.
    pub cut_short: Option<String>,
    pub menu: Option<Menu>,
    /// Lines of the translator that were held back, by their kind: a name of our own (`kinds`) or a fault's.
    pub held: BTreeMap<&'static str, u32>,
}

impl Findings {
    pub fn new(wanted_stay: Duration) -> Self {
        Self {
            status: Status::NotAsked,
            login: Login::NotTried,
            wanted_stay,
            joined: None,
            stayed: None,
            questions: Questions::default(),
            commands: None,
            elsewhere: false,
            died: false,
            kicks: Vec::new(),
            cut_short: None,
            menu: None,
            held: BTreeMap::new(),
        }
    }

    /// Whether a proxy seems to stand in front of the server, and by what. Always a guess.
    pub fn proxy(&self) -> (Proxy, Vec<String>) {
        let mut signs: Vec<String> = Vec::new();
        if let Some((_, own)) = self.commands.as_ref().filter(|(_, own)| !own.is_empty()) {
            let own: Vec<String> = own.iter().map(|name| format!("`/{name}`")).collect();
            signs.push(format!(
                "it offers {}, a proxy's own command (a plugin could have the same)",
                own.join(", ")
            ));
        }
        if self.kicks.iter().any(|kick| is_a_proxys(&kick.words)) {
            signs.push("a kick is worded as Velocity or BungeeCord words its own".into());
        }
        if self.elsewhere {
            signs.push("it sent the client on to another address".into());
        }
        let likely = !signs.is_empty();
        if self.questions.moves() > 0 {
            signs.push(format!("the bot was put into another world {}, as a lobby does (a portal or a plugin does too)", times(self.questions.moves())));
        }
        let guess = match (likely, signs.is_empty()) {
            (true, _) => Proxy::Likely,
            (false, false) => Proxy::Maybe,
            (false, true) => Proxy::NoSign,
        };
        (guess, signs)
    }

    /// The summary, as Markdown.
    pub fn write(&self) -> String {
        let mut out = String::from("# S7: one visit by a Bedrock login\n\n");
        if let Some(why) = &self.cut_short {
            let _ = writeln!(out, "**It ended early: {why}.**\n");
        }
        for (what, found) in [
            ("The server's edition and version", self.edition()),
            ("The login", self.login_words().into()),
            ("In the world", self.stay()),
            (
                "Does the server answer the plugin's question?",
                self.answer(),
            ),
            ("The way in reserve, `/geyser statistics`", self.reserve()),
            (
                "How far it shows",
                self.questions.distance.map_or("not seen".into(), |chunks| {
                    format!("{chunks} chunks (worked out from what Geyser says)")
                }),
            ),
            ("A proxy in front?", self.proxy_words()),
        ] {
            let _ = writeln!(out, "- **{what}:** {found}");
        }
        let _ = writeln!(out, "\n## Kicks\n");
        if self.kicks.is_empty() {
            let _ = writeln!(out, "No kick.");
        }
        for kick in &self.kicks {
            let words = if kick.words.is_empty() {
                "(without a word)"
            } else {
                &kick.words
            };
            let _ = writeln!(
                out,
                "- {} after the connection began: \"{words}\"",
                seconds(kick.after)
            );
        }
        if let Some(menu) = &self.menu {
            menu.write(&mut out);
        }
        if !self.held.is_empty() {
            let _ = writeln!(
                out,
                "\nWarnings and errors of the translator that weren't shown, {} in all:\n",
                self.held.values().sum::<u32>()
            );
            let mut held: Vec<_> = self.held.iter().collect();
            held.sort_by_key(|(_, count)| Reverse(**count));
            for (kind, count) in held {
                let _ = writeln!(out, "- {count} × {kind}");
            }
        }
        out
    }

    fn edition(&self) -> String {
        match &self.status {
            Status::NotAsked => "not asked".into(),
            Status::None(why) => format!("no answer ({why})"),
            Status::Unnamed { https } => {
                format!("it answers and names no version, over {}", way(*https))
            }
            Status::Shown {
                protocol,
                version,
                https,
            } => format!(
                "Bedrock {version}, protocol {protocol}, over {}",
                way(*https)
            ),
        }
    }

    fn login_words(&self) -> &'static str {
        match self.login {
            Login::NotTried => "not tried",
            Login::Fresh => "made anew with Microsoft's code",
            Login::Kept => "the one kept from the run before",
            Login::TimedOut => "nobody entered the code within five minutes",
            Login::Failed(Some(reason)) => reason,
            Login::Failed(None) => "failed, for a reason that isn't on the tool's list",
        }
    }

    fn stay(&self) -> String {
        let Some(joined) = self.joined else {
            return "never".into();
        };
        let died = if self.died {
            "; the bot died there"
        } else {
            ""
        };
        let stayed = self
            .stayed
            .map_or("until the visit was stopped".into(), |stayed| {
                format!(
                    "for {} of {} s",
                    stayed.as_secs(),
                    self.wanted_stay.as_secs()
                )
            });
        format!("after {}, {stayed}{died}", seconds(joined))
    }

    fn answer(&self) -> String {
        let (questions, now) = (&self.questions, &self.questions.now);
        let place = match questions.moves() {
            0 => String::new(),
            moves => format!(" in the last of the {} worlds it was in", moves + 1),
        };
        if let Some(words) = questions.no_one_answer() {
            return words + &self.worlds();
        }
        let words = match now.verdict() {
            Answer::Yes => {
                let alone = if answered(&now.asked).len() == 1 { ". One answer alone can be chance: a server that changes its distance by itself just then looks the same" } else { "" };
                format!("**yes**, {} of {} questions{place}; an answer took {}{alone}", answered(&now.asked).len(), now.asked.len(), took(&now.asked))
            }
            Answer::No => format!("**no**, asked {}{place}, each time for five seconds", times(now.asked.len())),
            Answer::Unclear if now.open.is_some() => format!("**unclear**: {}{place} when the visit ended", now.count()),
            Answer::Unclear if now.asked.len() == 1 => format!("**unclear**: asked only once{place}, and nothing came for five seconds. One question alone can be lost"),
            Answer::Unclear => format!("**unclear**: {}{place}, and the last one wasn't", now.count()),
            Answer::Unasked if self.joined.is_none() => "not asked: the bot never came into the world".into(),
            Answer::Unasked if questions.moves() > 0 => "**not known** for the world the visit ended in: the bot was moved there, and nothing was asked before the end".into(),
            Answer::Unasked => match questions.most {
                None => "**not asked**: the server named no view distance, and the question is one about that".into(),
                Some(chunks) if chunks < 3 => format!("**not asked**: the server shows the bot only {chunks} chunk{}, and the question needs at least 3", if chunks == 1 { "" } else { "s" }),
                Some(_) => "**not asked**: the visit ended before that".into(),
            },
        };
        words + &self.worlds()
    }

    /// The count for each world, below the answer, once there was more than one.
    fn worlds(&self) -> String {
        let (before, mut out) = (&self.questions.before, String::new());
        if before.is_empty() {
            return out;
        }
        let of = before.len() + 1;
        for (at, world) in before.iter().enumerate() {
            let _ = write!(
                out,
                "\n  - World {} of {of}, which the bot was moved out of: {}{}.",
                at + 1,
                world.count(),
                world.reserve()
            );
        }
        let _ = write!(
            out,
            "\n  - World {of} of {of}, where the visit ended: {}{}.",
            self.questions.now.count(),
            self.questions.now.reserve()
        );
        out
    }

    fn reserve(&self) -> String {
        let asked = &self.questions.now.statistics;
        if asked.is_empty() {
            return match self.questions.now.answer() {
                _ if self.questions.now.open_statistics.is_some() => {
                    "was tried, and nothing had come at the end".into()
                }
                Answer::No => "not tried: the visit ended before it".into(),
                Answer::Yes if self.questions.moves() > 0 => "not needed in the last world".into(),
                Answer::Yes => "not needed".into(),
                Answer::Unasked | Answer::Unclear => "not tried".into(),
            };
        }
        format!("works, {}; it took {}", times(asked.len()), took(asked))
    }

    fn proxy_words(&self) -> String {
        if self.joined.is_none() && self.kicks.is_empty() {
            return "not seen".into();
        }
        let (guess, signs) = self.proxy();
        let guess = match guess {
            Proxy::Likely => "likely",
            Proxy::Maybe => "possible",
            Proxy::NoSign => return "no sign of one, which proves nothing".into(),
        };
        format!("{guess}, a guess: {}", signs.join("; "))
    }
}

impl Menu {
    fn write(&self, out: &mut String) {
        let rows = self
            .rows
            .map_or(String::new(), |rows| format!(", a menu of {rows} rows"));
        if let How::NotBegun(why) = self.how {
            let _ = writeln!(
                out,
                "\n## Menu trial\n\nIt wasn't begun: {why}. Its command didn't go out, and nothing was sent to a menu."
            );
            return;
        }
        let _ = writeln!(
            out,
            "\n## Menu trial\n\n{} stacks{rows}. The tool clicked no slot that held something when the menu had opened.\n",
            self.stacks
        );
        if !self.steps.is_empty() {
            let _ = writeln!(out, "| Step | Fate | Took |\n| --- | --- | --- |");
        }
        for step in &self.steps {
            let took = step.took.map_or("-".into(), milliseconds);
            let _ = writeln!(out, "| {} | {} | {took} |", step.what, step.fate);
        }
        if self.steps.iter().any(|step| step.fate == "rejected") {
            let _ = writeln!(
                out,
                "\n`rejected` alone is no failure: the slots didn't end as the click by itself would have left them. A menu that moves the stacks itself reads so. Go by where the stacks are."
            );
        }
        match self.how {
            How::Stopped(why) => drop(writeln!(out, "\nIt stopped before its end: {why}.")),
            How::Running => drop(writeln!(
                out,
                "\n**It was cut off in the middle, and nothing was taken back.** What still lay in the menu then is sold if the menu sells on closing; most others give it back."
            )),
            How::Whole | How::NotBegun(_) => {}
        }
        let back = match self.all_back {
            Some(true) => "After the close every stack was back with the bot.",
            Some(false) => {
                "**After the close the stacks were NOT all back with the bot.** Look into the menu too."
            }
            None => "Whether every stack was back after the close wasn't seen.",
        };
        let _ = writeln!(
            out,
            "\n{back}\n\n**Look into the account's inventory yourself, whatever stands here:** this is only what the bot saw."
        );
    }
}

/// How Velocity and BungeeCord word what they say themselves (S7.md; the server's name in it differs).
fn is_a_proxys(words: &str) -> bool {
    const BEGIN: &[&str] = &[
        "You were kicked from ",
        "Unable to connect you to ",
        "Unable to connect to ",
        "You are already connected to this proxy",
        "You are logging in too fast, try again later",
        "Proxy shutting down",
        "Proxy restarting",
        "The server you were previously on went down",
        "Could not connect to a default or fallback server",
    ];
    BEGIN.iter().any(|begin| words.starts_with(begin))
        || (words.starts_with("Your connection to ") && words.contains(" encountered a problem"))
}

/// How the first step of a join went, by which the transport does the rest of it.
fn way(https: bool) -> &'static str {
    if https {
        "HTTPS"
    } else {
        "plain HTTP: what a join sends there goes unencrypted, the login's Minecraft token too"
    }
}

fn answered(outcomes: &[Outcome]) -> Vec<Duration> {
    let mut took: Vec<Duration> = outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            Outcome::Answered { after } => Some(*after),
            Outcome::None => None,
        })
        .collect();
    took.sort();
    took
}

fn took(outcomes: &[Outcome]) -> String {
    let took = answered(outcomes);
    match took.as_slice() {
        [] => "nothing that was timed".into(),
        [one] => milliseconds(*one),
        [first, .., last] => {
            let middle = took.get(took.len() / 2).copied().unwrap_or(*last);
            format!(
                "{} in the middle, {} to {}",
                milliseconds(middle),
                milliseconds(*first),
                milliseconds(*last)
            )
        }
    }
}

fn milliseconds(time: Duration) -> String {
    format!("{} ms", time.as_millis())
}

fn seconds(time: Duration) -> String {
    format!("{:.1} s", time.as_secs_f64())
}

fn times(count: impl TryInto<u64>) -> String {
    match count.try_into().unwrap_or(u64::MAX) {
        1 => "once".into(),
        2 => "twice".into(),
        more => format!("{more} times"),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Proxy {
    Likely,
    Maybe,
    NoSign,
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: u64 = 1_000_000_000;

    fn taken(lines: &[(Said, &[u64], u64)]) -> Questions {
        let mut questions = Questions::default();
        for (said, numbers, nanos) in lines {
            questions.take(*said, numbers, Some(*nanos));
        }
        questions
    }

    #[test]
    fn an_answer_is_timed_from_the_question_to_it() {
        let questions = taken(&[
            (Said::Distance, &[10], SECOND),
            (Said::Asks, &[9], 3 * SECOND),
            (Said::Answered, &[0, 0, 9], 3 * SECOND + 60_000_000),
            (Said::Asks, &[10], 9 * SECOND),
            (Said::Answered, &[0, 0, 10], 9 * SECOND + 40_000_000),
        ]);
        assert_eq!(questions.distance, Some(10));
        assert_eq!(
            questions.now.asked,
            [
                Outcome::Answered {
                    after: Duration::from_millis(60)
                },
                Outcome::Answered {
                    after: Duration::from_millis(40)
                }
            ]
        );
    }

    #[test]
    fn a_question_asked_twice_is_one_question_from_its_first_time() {
        let questions = taken(&[
            (Said::Distance, &[10], 0),
            (Said::Asks, &[9], SECOND),
            (Said::NoAnswerYet, &[9, 8], 2 * SECOND),
            (Said::Asks, &[8], 2 * SECOND),
            (Said::Answered, &[0, 0, 8], 2 * SECOND + 50_000_000),
        ]);
        assert_eq!(
            questions.now.asked,
            [Outcome::Answered {
                after: Duration::from_millis(1050)
            }]
        );
    }

    #[test]
    fn a_question_without_an_answer_is_none_and_the_way_in_reserve_is_timed_by_itself() {
        let questions = taken(&[
            (Said::Distance, &[10], 0),
            (Said::Asks, &[9], SECOND),
            (Said::NoAnswer, &[], 6 * SECOND),
            (Said::AsksStatistics, &[], 7 * SECOND),
            (Said::Statistics, &[], 7 * SECOND + 80_000_000),
            (Said::AsksStatistics, &[], 9 * SECOND),
        ]);
        assert_eq!(questions.now.asked, [Outcome::None]);
        assert_eq!(
            questions.now.statistics,
            [Outcome::Answered {
                after: Duration::from_millis(80)
            }]
        );
    }

    #[test]
    fn only_the_first_distance_is_the_servers_own() {
        let questions = taken(&[
            (Said::Distance, &[10], 0),
            (Said::Distance, &[6], 1),
            (Said::DistanceAgain, &[9], 2),
        ]);
        assert_eq!(questions.distance, Some(10));
    }

    /// Asked at `at` seconds and answered 60 ms later.
    fn answered_at(at: u64) -> [(Said, &'static [u64], u64); 2] {
        [
            (Said::Asks, &[9], at * SECOND),
            (Said::Answered, &[0, 0, 9], at * SECOND + 60_000_000),
        ]
    }

    fn found(lines: &[(Said, &[u64], u64)]) -> Findings {
        let mut found = whole();
        let mut questions = Questions {
            joined: true,
            ..Questions::default()
        };
        for (said, numbers, nanos) in lines {
            questions.take(*said, numbers, Some(*nanos));
        }
        found.questions = questions;
        found
    }

    /// The one line of the summary that answers, with the lines below it.
    fn answer(found: &Findings) -> String {
        let text = found.write();
        text.split("\n- **")
            .find(|line| line.starts_with("Does the server answer"))
            .unwrap()
            .to_owned()
    }

    #[test]
    fn a_question_still_out_at_the_end_is_no_yes() {
        let mut lines = vec![(Said::Distance, &[10][..], 0)];
        lines.extend(answered_at(1));
        lines.push((Said::Asks, &[10], 14 * SECOND));
        let text = answer(&found(&lines));
        assert!(
            !text.contains("**yes**") && text.contains("**unclear**"),
            "{text}"
        );
        assert!(
            text.contains("1 of 1") && text.contains("one more was still open"),
            "{text}"
        );
    }

    #[test]
    fn a_last_question_without_an_answer_is_no_yes() {
        let mut lines = vec![(Said::Distance, &[10][..], 0)];
        lines.extend(answered_at(1));
        lines.extend([
            (Said::Asks, &[10][..], 14 * SECOND),
            (Said::NoAnswer, &[], 44 * SECOND),
        ]);
        let text = answer(&found(&lines));
        assert!(
            !text.contains("**yes**") && text.contains("**unclear**") && text.contains("1 of 2"),
            "{text}"
        );
    }

    #[test]
    fn one_answer_alone_is_called_what_it_is() {
        let mut lines = vec![(Said::Distance, &[10][..], 0)];
        lines.extend(answered_at(1));
        let text = answer(&found(&lines));
        assert!(
            text.contains("**yes**, 1 of 1") && text.contains("chance"),
            "{text}"
        );
        lines.extend(answered_at(5));
        let text = answer(&found(&lines));
        assert!(
            text.contains("**yes**, 2 of 2") && !text.contains("chance"),
            "{text}"
        );
    }

    #[test]
    fn a_lobbys_answer_isnt_the_game_servers() {
        let mut lines = vec![(Said::Distance, &[10][..], 0)];
        for at in [1, 5, 9, 13] {
            lines.extend(answered_at(at));
        }
        lines.push((Said::World, &[], 20 * SECOND));
        // Moved, and gone before the first question there.
        let text = answer(&found(&lines));
        assert!(
            !text.contains("**yes**") && text.contains("**not known**"),
            "{text}"
        );
        assert!(
            text.contains("World 1 of 2, which the bot was moved out of: 4 of 4"),
            "{text}"
        );
        assert!(
            text.contains("World 2 of 2, where the visit ended: no question was asked"),
            "{text}"
        );
        // Moved, and no answer there.
        lines.extend([
            (Said::Asks, &[9][..], 21 * SECOND),
            (Said::NoAnswer, &[], 26 * SECOND),
        ]);
        lines.extend(unanswered_at(30));
        let text = answer(&found(&lines));
        assert!(
            text.contains("**the worlds differ**") && !text.contains("**yes**"),
            "{text}"
        );
        assert!(
            text.contains("World 1 of 2, which the bot was moved out of: 4 of 4")
                && text.contains("World 2 of 2, where the visit ended: 0 of 2"),
            "{text}"
        );
        // Moved, and answered there too.
        lines.truncate(10);
        lines.extend(answered_at(21));
        lines.extend(answered_at(25));
        let text = answer(&found(&lines));
        assert!(
            text.contains("**yes**, 2 of 2 questions in the last of the 2 worlds"),
            "{text}"
        );
    }

    /// Asked at `at` seconds, and given up after five.
    fn unanswered_at(at: u64) -> [(Said, &'static [u64], u64); 2] {
        [
            (Said::Asks, &[9], at * SECOND),
            (Said::NoAnswer, &[], (at + 5) * SECOND),
        ]
    }

    /// Behind a proxy a game server that throws the bot out often sends it back to the lobby.
    #[test]
    fn a_lobby_the_bot_was_thrown_back_to_makes_no_yes_and_no_no() {
        let mut lines = vec![(Said::Distance, &[10][..], 0)];
        lines.extend(answered_at(1));
        lines.push((Said::World, &[], 10 * SECOND));
        lines.extend(unanswered_at(11));
        lines.extend(unanswered_at(19));
        // The last world is the one that doesn't answer.
        let text = answer(&found(&lines));
        assert!(
            text.contains("**the worlds differ**") && text.contains("each world below"),
            "{text}"
        );
        assert!(
            !text.contains("**yes**") && !text.contains("**no**"),
            "{text}"
        );
        // And back in the lobby, which answers.
        lines.push((Said::World, &[], 30 * SECOND));
        lines.extend(answered_at(31));
        lines.extend(answered_at(35));
        let text = answer(&found(&lines));
        assert!(
            text.contains("**the worlds differ**") && text.contains("each world below"),
            "{text}"
        );
        assert!(
            !text.contains("**yes**") && text.contains("lobby"),
            "{text}"
        );
        assert!(
            text.contains("World 2 of 3, which the bot was moved out of: 0 of 2"),
            "{text}"
        );
    }

    #[test]
    fn a_world_that_threw_the_bot_out_before_the_first_question_makes_no_yes_either() {
        let mut lines = vec![(Said::Distance, &[10][..], 0)];
        lines.extend(answered_at(1));
        lines.push((Said::World, &[], 10 * SECOND));
        lines.push((Said::World, &[], 13 * SECOND));
        lines.extend(answered_at(14));
        let text = answer(&found(&lines));
        assert!(
            !text.contains("**yes**") && text.contains("**not known for every world**"),
            "{text}"
        );
        assert!(
            text.contains("each world below") && text.contains("lobby"),
            "{text}"
        );
    }

    /// One that the proxy had already taken away from the bot can't answer, and that isn't seen.
    #[test]
    fn one_question_alone_without_an_answer_is_unclear() {
        let mut lines = vec![(Said::Distance, &[10][..], 0)];
        lines.extend(unanswered_at(1));
        let text = answer(&found(&lines));
        assert!(
            !text.contains("**no**") && text.contains("**unclear**") && text.contains("only once"),
            "{text}"
        );
        lines.extend(unanswered_at(9));
        let text = answer(&found(&lines));
        assert!(text.contains("**no**, asked twice"), "{text}");
    }

    /// The plugin's timer of a question from the world before runs on.
    #[test]
    fn a_timer_that_runs_out_without_a_question_here_counts_for_nothing() {
        let text = answer(&found(&[
            (Said::Distance, &[10], 0),
            (Said::Asks, &[9], SECOND),
            (Said::World, &[], 2 * SECOND),
            (Said::NoAnswer, &[], 6 * SECOND),
        ]));
        assert!(
            text.contains("World 2 of 2, where the visit ended: no question was asked"),
            "{text}"
        );
    }

    #[test]
    fn a_question_the_bot_was_moved_away_from_is_named() {
        let mut lines = vec![(Said::Distance, &[10][..], 0)];
        lines.extend(answered_at(1));
        lines.extend([
            (Said::Asks, &[10][..], 5 * SECOND),
            (Said::World, &[], 6 * SECOND),
        ]);
        lines.extend(answered_at(7));
        let text = answer(&found(&lines));
        assert!(text.contains("World 1 of 2, which the bot was moved out of: 1 of 1 questions answered, and one more was still open"), "{text}");
    }

    /// Geyser goes through a second world to get the bot into a new one of the same kind.
    #[test]
    fn a_world_passed_through_within_a_second_is_none_of_its_own() {
        let mut lines = vec![(Said::Distance, &[10][..], 0)];
        lines.extend(answered_at(1));
        lines.extend([
            (Said::World, &[][..], 5 * SECOND),
            (Said::World, &[], 5 * SECOND + 200_000_000),
        ]);
        assert_eq!(found(&lines).questions.moves(), 1);
        lines.push((Said::World, &[], 8 * SECOND));
        assert_eq!(
            found(&lines).questions.moves(),
            2,
            "that one stood for a while"
        );
        // Before the join there was no world.
        assert_eq!(
            taken(&[(Said::World, &[], 0), (Said::Distance, &[10], SECOND)]).moves(),
            0
        );
        assert_eq!(found(&[(Said::World, &[], 0)]).questions.moves(), 1);
    }

    #[test]
    fn a_server_that_cant_be_asked_is_named_as_that() {
        let text = answer(&found(&[]));
        assert!(
            text.contains("**not asked**") && text.contains("named no view distance"),
            "{text}"
        );
        for chunks in [1, 2] {
            let text = answer(&found(&[(Said::Distance, &[chunks], 0)]));
            assert!(
                text.contains("**not asked**")
                    && text.contains(&format!("only {chunks} chunk"))
                    && text.contains("at least 3"),
                "{text}"
            );
        }
        let mut never = found(&[]);
        never.joined = None;
        assert!(
            answer(&never).contains("never came into the world"),
            "{}",
            answer(&never)
        );
    }

    #[test]
    fn a_server_that_says_nothing_of_itself_is_still_one() {
        let mut found = whole();
        found.status = Status::Unnamed { https: false };
        let text = found.write();
        assert!(
            text.contains("names no version") && text.contains("plain HTTP"),
            "{text}"
        );
    }

    #[test]
    fn plain_http_is_said_to_be_open() {
        let mut found = whole();
        assert!(!found.write().contains("unencrypted"));
        found.status = Status::Shown {
            protocol: 2259,
            version: "26.70".into(),
            https: false,
        };
        assert!(found.write().contains("over plain HTTP") && found.write().contains("unencrypted"));
    }

    fn kicked(words: &str) -> Findings {
        let mut found = Findings::new(Duration::from_secs(120));
        found.kicks.push(Kick {
            after: Duration::from_secs(3),
            words: words.into(),
        });
        found
    }

    #[test]
    fn a_proxys_own_words_and_commands_make_one_likely() {
        for words in [
            "You were kicked from lobby: too slow",
            "Unable to connect you to lobby. Please try again later.",
            "Unable to connect to lobby: Connection refused",
            "You are already connected to this proxy!",
            "You are logging in too fast, try again later.",
            "Proxy shutting down.",
            "Your connection to lobby encountered a problem.",
        ] {
            assert_eq!(kicked(words).proxy().0, Proxy::Likely, "{words}");
        }
        let mut found = Findings::new(Duration::ZERO);
        found.commands = Some((40, vec!["server"]));
        assert_eq!(found.proxy().0, Proxy::Likely);
    }

    #[test]
    fn another_world_alone_makes_a_proxy_possible_and_nothing_makes_none() {
        let mut found = Findings::new(Duration::ZERO);
        assert_eq!(found.proxy(), (Proxy::NoSign, Vec::new()));
        found.questions = taken(&[(Said::Distance, &[10], 0), (Said::World, &[], 5 * SECOND)]);
        assert_eq!(found.proxy().0, Proxy::Maybe);
        assert_eq!(kicked("Kicked by an operator").proxy().0, Proxy::NoSign);
    }

    fn whole() -> Findings {
        let mut found = Findings::new(Duration::from_secs(120));
        found.status = Status::Shown {
            protocol: 2193,
            version: "1.26.70".into(),
            https: true,
        };
        found.login = Login::Fresh;
        found.joined = Some(Duration::from_millis(4200));
        found.stayed = Some(Duration::from_secs(120));
        found.questions = taken(&[
            (Said::Distance, &[10], 0),
            (Said::Asks, &[9], SECOND),
            (Said::Answered, &[0, 0, 9], SECOND + 60_000_000),
        ]);
        found.commands = Some((40, vec!["server"]));
        found
    }

    #[test]
    fn the_summary_answers_each_question() {
        let text = whole().write();
        for part in [
            "yes",
            "60 ms",
            "10 chunks",
            "Bedrock",
            "1.26.70",
            "2193",
            "`/server`",
            "guess",
            "No kick",
        ] {
            assert!(text.contains(part), "{part} is missing in:\n{text}");
        }
        assert!(!text.contains("Menu"), "{text}");
    }

    #[test]
    fn the_kinds_of_warnings_stand_with_their_counts_the_most_frequent_first() {
        let mut found = whole();
        assert!(!found.write().contains("Warnings and errors"));
        found.held = [
            ("a kind", 3),
            ("b kind", 40),
            ("c kind", 3),
            ("warning of another kind", 100),
        ]
        .into();
        let text = found.write();
        assert!(
            text.contains(
                "\nWarnings and errors of the translator that weren't shown, 146 in all:\n\n- 100 × warning of another kind\n- 40 × b kind\n- 3 × a kind\n- 3 × c kind\n"
            ),
            "{text}"
        );
    }

    #[test]
    fn a_question_without_an_answer_says_what_the_way_in_reserve_did() {
        let mut found = whole();
        found.questions = taken(&[
            (Said::Distance, &[10], 0),
            (Said::Asks, &[9], SECOND),
            (Said::NoAnswer, &[], 6 * SECOND),
            (Said::AsksStatistics, &[], 7 * SECOND),
            (Said::Statistics, &[], 7 * SECOND + 80_000_000),
            (Said::Asks, &[9], 9 * SECOND),
            (Said::NoAnswer, &[], 14 * SECOND),
        ]);
        let text = found.write();
        assert!(
            text.contains("**no**")
                && text.contains("/geyser statistics")
                && text.contains("80 ms"),
            "{text}"
        );
    }

    #[test]
    fn a_visit_stopped_in_the_world_claims_no_time_there() {
        let mut found = whole();
        found.stayed = None;
        let text = found.write();
        assert!(
            text.contains("until the visit was stopped") && !text.contains("0 of 120 s"),
            "{text}"
        );
    }

    #[test]
    fn a_visit_that_never_joined_says_why_and_claims_nothing() {
        let mut found = Findings::new(Duration::from_secs(120));
        found.status = Status::None("refused");
        found.cut_short = Some("the server's port is closed".into());
        let text = found.write();
        assert!(
            text.contains("the server's port is closed") && text.contains("not asked"),
            "{text}"
        );
        assert!(
            !text.contains("**yes**") && !text.contains("**no**"),
            "{text}"
        );
        assert!(
            !found.write().contains("not needed"),
            "nothing was asked, so nothing shows that the reserve isn't needed"
        );
    }

    fn trial(how: How) -> String {
        let mut found = whole();
        let steps = vec![Step {
            what: "stack 1 in by itself".into(),
            fate: "ok".into(),
            took: None,
        }];
        found.menu = Some(Menu {
            how,
            steps,
            ..Menu::new(2)
        });
        found
            .write()
            .split_once("## Menu trial")
            .unwrap()
            .1
            .to_owned()
    }

    #[test]
    fn a_trial_that_wasnt_begun_says_so_and_claims_nothing() {
        let text = trial(How::NotBegun("a menu was already open"));
        assert!(
            text.contains("It wasn't begun: a menu was already open")
                && text.contains("nothing was sent to a menu"),
            "{text}"
        );
        assert!(
            !text.contains("After the close") && !text.contains("stack 1"),
            "{text}"
        );
    }

    #[test]
    fn a_trial_that_was_cut_off_says_what_that_can_cost() {
        let text = trial(How::Running);
        assert!(
            text.contains("cut off in the middle")
                && text.contains("sells on closing")
                && text.contains("stack 1 in by itself"),
            "{text}"
        );
    }

    #[test]
    fn whatever_a_trial_came_to_the_user_is_to_look_into_the_inventory() {
        for how in [How::Running, How::Stopped("the menu closed"), How::Whole] {
            assert!(
                trial(how).contains("Look into the account's inventory yourself"),
                "{how:?}: {}",
                trial(how)
            );
        }
    }

    #[test]
    fn a_menu_trial_lists_each_step_and_says_loudly_what_is_missing() {
        let mut found = whole();
        found.menu = Some(Menu {
            stacks: 2,
            rows: Some(4),
            steps: vec![
                Step {
                    what: "2 stacks in, as one batch".into(),
                    fate: "ok".into(),
                    took: Some(Duration::from_millis(62)),
                },
                Step {
                    what: "stack 1 back".into(),
                    fate: "rejected".into(),
                    took: None,
                },
            ],
            all_back: Some(false),
            how: How::Whole,
        });
        let text = found.write();
        assert!(
            text.contains("2 stacks in, as one batch")
                && text.contains("62 ms")
                && text.contains("NOT all back"),
            "{text}"
        );
        assert!(text.contains("`rejected` alone is no failure"), "{text}");
    }
}
