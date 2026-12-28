//! What a visit found, and how it's written down. Nothing here has a field for the account, the
//! server's name or anyone else's: a kick's words come in cleaned.

use std::{collections::BTreeMap, fmt::Write as _, time::Duration};

use crate::filter::Said;

/// The plugin's questions, read from its own lines and its own clock.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Questions {
    /// The view distance the server gave first, in chunks.
    pub distance: Option<u64>,
    /// How the questions by the view distance ended: the time an answer took, or none came.
    pub asked: Vec<Outcome>,
    /// The same for the way in reserve, `/geyser statistics`.
    pub statistics: Vec<Outcome>,
    open: Option<u64>,
    open_statistics: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Outcome {
    Answered { after: Duration },
    None,
}

impl Questions {
    /// Takes one of the plugin's lines; true if it said how a question ended.
    pub fn take(&mut self, said: Said, numbers: &[u64], nanos: Option<u64>) -> bool {
        let nanos = nanos.unwrap_or_default();
        let after = |from: u64| Outcome::Answered { after: Duration::from_nanos(nanos.saturating_sub(from)) };
        match said {
            Said::Distance => self.distance = self.distance.or_else(|| numbers.first().copied()),
            // Asked once more for want of an answer: still the same question.
            Said::Asks => self.open = self.open.or(Some(nanos)),
            Said::Answered => {
                self.asked.extend(self.open.take().map(after));
                return true;
            }
            Said::NoAnswer => {
                self.open = None;
                self.asked.push(Outcome::None);
                return true;
            }
            Said::AsksStatistics => self.open_statistics = self.open_statistics.or(Some(nanos)),
            Said::Statistics => {
                self.statistics.extend(self.open_statistics.take().map(after));
                return true;
            }
            _ => {}
        }
        false
    }

    /// Whether the server answered at all: `None` as long as it wasn't asked.
    pub fn answers(&self) -> Option<bool> {
        (!self.asked.is_empty()).then(|| self.asked.iter().any(|outcome| *outcome != Outcome::None))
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
    Shown { protocol: u32, version: String, https: bool },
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

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Menu {
    pub stacks: usize,
    pub rows: Option<u16>,
    pub steps: Vec<Step>,
    /// Whether every stack was back with the bot after the menu was closed.
    pub all_back: Option<bool>,
    /// Why the trial ended before its end.
    pub stopped: Option<&'static str>,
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
    /// How often the bot was put into another world.
    pub worlds: u32,
    /// The server told the client to go to another address.
    pub elsewhere: bool,
    pub died: bool,
    pub kicks: Vec<Kick>,
    /// Why the visit ended before its time, in the tool's own words.
    pub cut_short: Option<String>,
    pub menu: Option<Menu>,
    /// Lines of the translator that were held back, by the kind of fault in them.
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
            worlds: 0,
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
            signs.push(format!("it offers {}, a proxy's own command (a plugin could have the same)", own.join(", ")));
        }
        if self.kicks.iter().any(|kick| is_a_proxys(&kick.words)) {
            signs.push("a kick is worded as Velocity or BungeeCord words its own".into());
        }
        if self.elsewhere {
            signs.push("it sent the client on to another address".into());
        }
        let likely = !signs.is_empty();
        if self.worlds > 0 {
            signs.push(format!("the bot was put into another world {}, as a lobby does (a portal or a plugin does too)", times(self.worlds)));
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
            ("Does the server answer the plugin's question?", self.answer()),
            ("The way in reserve, `/geyser statistics`", self.reserve()),
            ("How far it shows", self.questions.distance.map_or("not seen".into(), |chunks| format!("{chunks} chunks (worked out from what Geyser says)"))),
            ("A proxy in front?", self.proxy_words()),
        ] {
            let _ = writeln!(out, "- **{what}:** {found}");
        }
        let _ = writeln!(out, "\n## Kicks\n");
        if self.kicks.is_empty() {
            let _ = writeln!(out, "No kick.");
        }
        for kick in &self.kicks {
            let words = if kick.words.is_empty() { "(without a word)" } else { &kick.words };
            let _ = writeln!(out, "- {} after the connection began: \"{words}\"", seconds(kick.after));
        }
        if let Some(menu) = &self.menu {
            menu.write(&mut out);
        }
        if !self.held.is_empty() {
            let held: Vec<String> = self.held.iter().map(|(kind, count)| format!("{count} × {kind}")).collect();
            let _ = writeln!(out, "\nWarnings and errors of the translator that weren't shown, by kind: {}.", held.join(", "));
        }
        out
    }

    fn edition(&self) -> String {
        match &self.status {
            Status::NotAsked => "not asked".into(),
            Status::None(why) => format!("no answer ({why})"),
            Status::Shown { protocol, version, https } => format!(
                "Bedrock {version}, protocol {protocol}, over {}",
                if *https { "HTTPS" } else { "plain HTTP" }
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
        let Some(joined) = self.joined else { return "never".into() };
        let died = if self.died { "; the bot died there" } else { "" };
        let stayed = self.stayed.map_or("until the visit was stopped".into(), |stayed| format!("for {} of {} s", stayed.as_secs(), self.wanted_stay.as_secs()));
        format!("after {}, {stayed}{died}", seconds(joined))
    }

    fn answer(&self) -> String {
        let asked = &self.questions.asked;
        match self.questions.answers() {
            None => "not asked: the bot didn't come that far".into(),
            Some(false) => format!("**no**, asked {}, each time for five seconds", times(asked.len())),
            Some(true) => format!("**yes**, {} of {} questions; an answer took {}", answered(asked).len(), asked.len(), took(asked)),
        }
    }

    fn reserve(&self) -> String {
        let asked = &self.questions.statistics;
        if asked.is_empty() {
            return match self.questions.answers() {
                _ if self.questions.open_statistics.is_some() => "was tried, and nothing came".into(),
                Some(false) => "not tried: the visit ended before it".into(),
                Some(true) => "not needed".into(),
                None => "not tried".into(),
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
        let rows = self.rows.map_or(String::new(), |rows| format!(", a menu of {rows} rows"));
        let _ = writeln!(out, "\n## Menu trial\n\n{} stacks{rows}. No button was pressed.\n", self.stacks);
        if !self.steps.is_empty() {
            let _ = writeln!(out, "| Step | Fate | Took |\n| --- | --- | --- |");
        }
        for step in &self.steps {
            let took = step.took.map_or("-".into(), milliseconds);
            let _ = writeln!(out, "| {} | {} | {took} |", step.what, step.fate);
        }
        if self.steps.iter().any(|step| step.fate == "rejected") {
            let _ = writeln!(out, "\n`rejected` alone is no failure: the slots didn't end as the click by itself would have left them. A menu that moves the stacks itself reads so. Go by where the stacks are.");
        }
        if let Some(why) = self.stopped {
            let _ = writeln!(out, "\nIt stopped before its end: {why}.");
        }
        let back = match self.all_back {
            Some(true) => "After the close every stack was back with the bot.",
            Some(false) => "**After the close the stacks were NOT all back with the bot.** Look into the menu and the inventory by hand.",
            None => "Whether every stack was back after the close wasn't seen.",
        };
        let _ = writeln!(out, "\n{back}");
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
    BEGIN.iter().any(|begin| words.starts_with(begin)) || (words.starts_with("Your connection to ") && words.contains(" encountered a problem"))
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
            format!("{} in the middle, {} to {}", milliseconds(middle), milliseconds(*first), milliseconds(*last))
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
            questions.asked,
            [Outcome::Answered { after: Duration::from_millis(60) }, Outcome::Answered { after: Duration::from_millis(40) }]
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
        assert_eq!(questions.asked, [Outcome::Answered { after: Duration::from_millis(1050) }]);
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
        assert_eq!(questions.asked, [Outcome::None]);
        assert_eq!(questions.statistics, [Outcome::Answered { after: Duration::from_millis(80) }]);
    }

    #[test]
    fn only_the_first_distance_is_the_servers_own() {
        let questions = taken(&[(Said::Distance, &[10], 0), (Said::Distance, &[6], 1), (Said::DistanceAgain, &[9], 2)]);
        assert_eq!(questions.distance, Some(10));
    }

    fn kicked(words: &str) -> Findings {
        let mut found = Findings::new(Duration::from_secs(120));
        found.kicks.push(Kick { after: Duration::from_secs(3), words: words.into() });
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
        found.worlds = 1;
        assert_eq!(found.proxy().0, Proxy::Maybe);
        assert_eq!(kicked("Kicked by an operator").proxy().0, Proxy::NoSign);
    }

    fn whole() -> Findings {
        let mut found = Findings::new(Duration::from_secs(120));
        found.status = Status::Shown { protocol: 2193, version: "1.26.70".into(), https: true };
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
        for part in ["yes", "60 ms", "10 chunks", "Bedrock", "1.26.70", "2193", "`/server`", "guess", "No kick"] {
            assert!(text.contains(part), "{part} is missing in:\n{text}");
        }
        assert!(!text.contains("Menu"), "{text}");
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
        ]);
        let text = found.write();
        assert!(text.contains("**no**") && text.contains("/geyser statistics") && text.contains("80 ms"), "{text}");
    }

    #[test]
    fn a_visit_stopped_in_the_world_claims_no_time_there() {
        let mut found = whole();
        found.stayed = None;
        let text = found.write();
        assert!(text.contains("until the visit was stopped") && !text.contains("0 of 120 s"), "{text}");
    }

    #[test]
    fn a_visit_that_never_joined_says_why_and_claims_nothing() {
        let mut found = Findings::new(Duration::from_secs(120));
        found.status = Status::None("refused");
        found.cut_short = Some("the server's port is closed".into());
        let text = found.write();
        assert!(text.contains("the server's port is closed") && text.contains("not asked"), "{text}");
        assert!(!text.contains("**yes**") && !text.contains("**no**"), "{text}");
        assert!(!found.write().contains("not needed"), "nothing was asked, so nothing shows that the reserve isn't needed");
    }

    #[test]
    fn a_menu_trial_lists_each_step_and_says_loudly_what_is_missing() {
        let mut found = whole();
        found.menu = Some(Menu {
            stacks: 2,
            rows: Some(4),
            steps: vec![Step { what: "2 stacks in, as one batch".into(), fate: "ok".into(), took: Some(Duration::from_millis(62)) }, Step { what: "stack 1 back".into(), fate: "rejected".into(), took: None }],
            all_back: Some(false),
            stopped: None,
        });
        let text = found.write();
        assert!(text.contains("2 stacks in, as one batch") && text.contains("62 ms") && text.contains("NOT all back"), "{text}");
        assert!(text.contains("`rejected` alone is no failure"), "{text}");
    }
}
