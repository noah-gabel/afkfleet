//! One visit: the translator, the login, the bot, and what each of them says, written down.

use std::{
    path::Path,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use fleet_core::{
    chat::ChatMessage,
    disconnect::DisconnectReason,
    mc::{
        ConnectParams, MenuCommand, MinecraftConnector as _, SessionCredentials, SessionEvent,
        SessionEvents as _, SessionHandle as _,
    },
    net::TargetPolicy,
    script::menu::{MenuAction, Screen, ScreenKind, Slot},
};
use fleet_mc::{AzaleaConnector, McConfig, McSession};
use tokio::{
    sync::mpsc,
    time::{Instant, sleep},
};

use crate::{
    args::{Trial, Visit},
    filter::{self, AccountName, Line, Said},
    log::Log,
    menu::{self, Hands},
    stay::{Act, stay},
    summary::{Findings, Kick, Login, Menu, Questions, Status},
    translator::{ADDRESS, Order, Translator},
    words::Private,
};

/// Bedrock 1.26.70, the one version ViaProxy 3.5.1 speaks. A server names it its own way ("26.70").
const PROTOCOL: u32 = 2259;

/// Said with Microsoft's code.
const ONLY: &str =
    "Enter this code only, and never one that turns up later, for example in a\n  kick's words.";
/// What lines are counted as that nothing was asked for.
const OUT_OF_TURN: &str = "line of the login's that the tool hadn't asked for";
const UNMARKED: &str = "line in the plugin's form without this run's word";

/// What the tool, the translator's lines and the bot's events share.
pub struct Shared {
    pub log: Log,
    state: Mutex<State>,
}

/// What the tool has asked ViaProxy's console for and hasn't had an answer to yet. A line of its own
/// counts only as such an answer, and each once. All of them are over before the bot joins.
struct Asked {
    /// The start: it says once that it listens.
    start: bool,
    /// A login: how it ended, its page and its code.
    login: bool,
    page: bool,
    code: bool,
    /// The saved account.
    account: bool,
}

impl Asked {
    /// Whether `line` is an answer that is still to come. Those of the plugin's have this run's word.
    fn take(&mut self, line: &Line) -> bool {
        match line {
            Line::Ready => std::mem::take(&mut self.start),
            Line::Page { .. } => std::mem::take(&mut self.page),
            Line::Code(_) => std::mem::take(&mut self.code),
            Line::LoginTimedOut | Line::LoginFailed(_) => {
                (self.page, self.code) = (false, false);
                std::mem::take(&mut self.login)
            }
            Line::Selected(_) | Line::NoAccount if self.account => {
                *self = Self {
                    start: false,
                    login: false,
                    page: false,
                    code: false,
                    account: false,
                };
                true
            }
            Line::Selected(_) | Line::NoAccount => false,
            _ => true,
        }
    }
}

struct State {
    asked: Asked,
    found: Findings,
    private: Private,
    ready: bool,
    page: bool,
    selected: bool,
    no_account: bool,
    /// When the bot began to connect.
    connecting: Option<Instant>,
    /// Why the bot's session ended.
    ended: Option<DisconnectReason>,
    /// The bot is gone, or on its way.
    left: bool,
    events: Vec<(Instant, SessionEvent)>,
}

impl Shared {
    pub fn new(log: Log, visit: &Visit) -> Arc<Self> {
        let mut found = Findings::new(visit.stay);
        found.menu = visit.trial.as_ref().map(|trial| Menu::new(trial.stacks));
        Arc::new(Self {
            log,
            state: Mutex::new(State {
                asked: Asked {
                    start: true,
                    login: false,
                    page: false,
                    code: false,
                    account: false,
                },
                found,
                private: Private {
                    account: None,
                    host: visit.host.clone(),
                },
                ready: false,
                page: false,
                selected: false,
                no_account: false,
                connecting: None,
                ended: None,
                left: false,
                events: Vec::new(),
            }),
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn found<T>(&self, with: impl FnOnce(&mut Findings) -> T) -> T {
        with(&mut self.state().found)
    }

    /// The same for what the plugin's questions have come to, or the session's end.
    pub async fn until_asked(&self, within: Duration, done: impl Fn(&Questions) -> bool) {
        self.until(within, |state| {
            state.ended.is_some() || done(&state.found.questions)
        })
        .await;
    }

    /// Waits until `done` says so, for `within` at most.
    async fn until(&self, within: Duration, done: impl Fn(&State) -> bool) -> bool {
        let end = Instant::now() + within;
        loop {
            if done(&self.state()) {
                return true;
            }
            if Instant::now() >= end {
                return false;
            }
            sleep(Duration::from_millis(20)).await;
        }
    }

    /// The bot leaves. What the plugin says of its questions from now on counts for nothing: it gives an
    /// open one up by its own timer, which runs on without the bot.
    pub fn leaves(&self) {
        self.state().left = true;
    }

    /// An order goes out to the translator: from now on its answers count.
    fn asks(&self, order: Order) {
        let asked = &mut self.state().asked;
        match order {
            Order::AddAccount => (asked.login, asked.page, asked.code) = (true, true, true),
            Order::SelectAccount => asked.account = true,
            Order::Look | Order::Ask | Order::Again | Order::Commands => {}
        }
    }

    /// One line of the translator's, already read by the filter. What comes back is for the screen alone.
    pub fn take(&self, line: Line) -> Option<String> {
        let mut state = self.state();
        let after = state
            .connecting
            .map_or(Duration::ZERO, |from| from.elapsed());
        if !state.asked.take(&line) {
            self.nobodys(&mut state, OUT_OF_TURN);
            return None;
        }
        match line {
            Line::Empty => {}
            Line::Ready => {
                state.ready = true;
                self.log.note("the translator is ready");
            }
            Line::Page { address, code } => {
                state.page = true;
                self.log
                    .note("Microsoft's page and the code are shown on the screen");
                // On the screen alone: whoever has the code could log in with it for a while.
                return Some(format!(
                    "\n  Open this page in a private browser window and log in with the SPARE account:\n\n      {address}?otc={code}\n\n  If it asks for a code: {code}\n  You have five minutes. {ONLY}\n"
                ));
            }
            Line::Code(code) => {
                return (!state.page).then(|| format!("  Microsoft's code: {code}\n  {ONLY}"));
            }
            Line::LoginTimedOut => state.found.login = Login::TimedOut,
            Line::LoginFailed(reason) => {
                state.found.login = Login::Failed(reason);
                self.log.note(&format!(
                    "the login failed: {}",
                    reason.unwrap_or("for a reason that isn't on the list")
                ));
            }
            Line::Selected(AccountName(name)) => {
                state.private.account = Some(name);
                state.selected = true;
                self.log.note("the translator has the account");
            }
            Line::NoAccount => state.no_account = true,
            Line::Status {
                protocol,
                version,
                https,
            } => {
                self.log.say(&format!(
                    "The server says: Bedrock {version}, protocol {protocol}."
                ));
                state.found.status = Status::Shown {
                    protocol,
                    version,
                    https,
                };
            }
            Line::Unnamed { https } => {
                self.log.say("The server answers, and names no version.");
                state.found.status = Status::Unnamed { https };
            }
            Line::NoStatus(why) => {
                self.log.note(&format!("no status: {why}"));
                state.found.status = Status::None(why);
            }
            Line::Commands { count, proxies } => {
                self.log.note(&format!(
                    "the server offers {count} commands; a proxy's own among them: {}",
                    proxies.join(", ")
                ));
                state.found.commands = Some((count, proxies));
            }
            Line::Kick(words) => {
                let words = state.private.clean(&words);
                self.log
                    .say(&format!("The server put the bot off: \"{words}\""));
                state.found.kicks.push(Kick { after, words });
                state.left = true;
            }
            Line::Plugin {
                said,
                numbers,
                nanos,
            } => {
                self.log.note(&format!(
                    "plugin: {said:?} {numbers:?} at {} ms",
                    nanos.unwrap_or_default() / 1_000_000
                ));
                state.found.elsewhere |= said == Said::Elsewhere;
                if !state.left {
                    state.found.questions.take(said, &numbers, nanos);
                }
            }
            Line::Warning { level, kind } => self.held(&mut state, level, kind),
            Line::Held { level, fault } => {
                let kind = match (level, fault) {
                    (_, Some(fault)) => fault,
                    ("FATAL" | "ERROR", None) => "error of another kind",
                    ("WARN", None) => "warning of another kind",
                    _ => return None,
                };
                self.held(&mut state, level, kind);
            }
            Line::Unmarked => self.nobodys(&mut state, UNMARKED),
        }
        None
    }

    /// Counts a warning or an error, whose words nobody sees.
    fn held(&self, state: &mut State, level: &str, kind: &'static str) {
        self.log.note(&format!("held back: {level}, {kind}"));
        *state.found.held.entry(kind).or_insert(0) += 1;
    }

    /// Counts a line that looks like the translator's own and can't be taken for that.
    fn nobodys(&self, state: &mut State, kind: &'static str) {
        self.log.note(&format!("held back: a {kind}"));
        *state.found.held.entry(kind).or_insert(0) += 1;
    }

    fn event(&self, event: SessionEvent) {
        let mut state = self.state();
        match &event {
            // Never read, never written.
            SessionEvent::Chat(_) | SessionEvent::MenuUpdated(_) => return,
            SessionEvent::Joined => {
                let after = state.connecting.map(|from| from.elapsed());
                state.found.joined = after;
                state.found.questions.joined = true;
                self.log.note("the bot is in the world");
            }
            SessionEvent::WorldChanged => self.log.note("the bot is in another world"),
            SessionEvent::Died => {
                state.found.died = true;
                self.log.note("the bot died");
            }
            SessionEvent::Disconnected(reason) => {
                state.ended = Some(reason.clone());
                state.left = true;
            }
            SessionEvent::ConnectionFailed(failure) => {
                state.ended = Some(DisconnectReason::ConnectFailed { failure: *failure });
                state.left = true;
            }
            SessionEvent::Clicked(result) => {
                self.log.note(&format!("a click's fate: {}", result.fate))
            }
            SessionEvent::MenuOpened(_) => self.log.note("a menu opened"),
            SessionEvent::MenuClosed(_) => self.log.note("the menu closed"),
            _ => {}
        }
        state.events.push((Instant::now(), event));
    }
}

/// Why a session ended, in the tool's words: what ViaProxy writes itself may name an address.
fn why(reason: &DisconnectReason, kicked: bool) -> String {
    if kicked {
        return "the server put the bot off (see its words below)".into();
    }
    match reason {
        DisconnectReason::Kicked(kick) => {
            let words = kick.message();
            if words.contains("blacklisted by ViaBedrock") {
                "ViaBedrock refuses this server, because it bans players who join this way".into()
            } else if words.starts_with("Connect failed") {
                format!(
                    "the translator couldn't connect to the server ({})",
                    filter::fault(words).unwrap_or("a fault that isn't on the list")
                )
            } else if words.starts_with("Failed to fill player data") {
                "the login's tokens couldn't be renewed".into()
            } else {
                "the translator ended the connection, with words that aren't shown".into()
            }
        }
        DisconnectReason::ConnectionClosed => "the connection closed without a word".into(),
        DisconnectReason::LivenessTimeout => "the server sent nothing any more".into(),
        DisconnectReason::ConnectFailed { failure } => {
            format!("the bot couldn't connect to the translator ({failure:?})")
        }
        _ => "the bot's session broke".into(),
    }
}

/// What a missing status means for the user.
fn no_status(why: &str) -> &'static str {
    match why {
        "listed" => {
            "ViaBedrock has this server on its list of servers that ban players who join this way: don't try it with an account"
        }
        "name" => {
            "the server's name isn't known: check its spelling, and that it's the address Bedrock players use"
        }
        "refused" => {
            "the server's port is closed for this way in: ViaProxy 3.5.1 speaks only Bedrock's new transport, whose first step is TCP on the Bedrock port"
        }
        "silent" => {
            "the server didn't answer: ViaProxy 3.5.1 speaks only Bedrock's new transport, whose first step is TCP on the Bedrock port"
        }
        "certificate" => {
            "the server's certificate isn't valid for its name, and ViaProxy checks it"
        }
        "tls" => "the server's port answers with neither HTTPS nor HTTP",
        "notfound" => {
            "something answers on the port, but it isn't a Bedrock server with the new transport"
        }
        _ => "the server's answer couldn't be read",
    }
}

/// The bot in the world, for the visit and the menu trial.
pub struct Bot {
    shared: Arc<Shared>,
    session: McSession,
}

impl Hands for Bot {
    fn log(&self, words: &str) {
        self.shared.log.note(words);
    }

    async fn menu(&self) -> Option<Screen> {
        self.session
            .observe()
            .await
            .ok()?
            .menu
            .screen
            .filter(|screen| screen.kind() != ScreenKind::Inventory)
    }

    async fn own_slots(&self) -> Option<Vec<Slot>> {
        let start = ScreenKind::Inventory.player_start();
        let slots = self.session.observe().await.ok()?.menu.inventory;
        Some(
            slots
                .slots()
                .filter(|slot| (start..start + 36).contains(&slot.index()))
                .cloned()
                .collect(),
        )
    }

    async fn command(&self, command: &str) {
        if let Ok(command) = ChatMessage::try_from(command) {
            let _ = self.session.send_chat(command, None).await;
        }
    }

    async fn close(&self, screen: &Screen) {
        let _ = self.session.menu(MenuCommand::Close(screen.id())).await;
    }

    fn report(&self, menu: &Menu) {
        self.shared.found(|found| found.menu = Some(menu.clone()));
    }

    async fn fate(&self, action: MenuAction) -> (String, Option<Duration>) {
        let mark = self.shared.state().events.len();
        let sent = Instant::now();
        if let Err(refused) = self.session.menu(MenuCommand::Act(action)).await {
            return (format!("not sent: {refused}"), None);
        }
        let clicked = |state: &State| {
            state
                .events
                .iter()
                .skip(mark)
                .any(|(_, event)| matches!(event, SessionEvent::Clicked(_)))
        };
        self.shared
            .until(Duration::from_secs(12), |state| {
                clicked(state) || state.ended.is_some()
            })
            .await;
        let state = self.shared.state();
        let fate = state
            .events
            .iter()
            .skip(mark)
            .find_map(|(at, event)| match event {
                SessionEvent::Clicked(result) => Some((result.fate.to_string(), Some(*at - sent))),
                _ => None,
            });
        fate.unwrap_or(("no fate".into(), None))
    }
}

/// What has to be ended whatever happens.
#[derive(Default)]
pub struct Running {
    pub translator: Option<Translator>,
    pub session: Option<McSession>,
}

pub type Open = Arc<tokio::sync::Mutex<Running>>;

async fn order(shared: &Shared, open: &Open, order: Order) -> Result<(), String> {
    let mut open = open.lock().await;
    shared.asks(order);
    open.translator
        .as_mut()
        .ok_or("the translator is gone")?
        .order(order)
        .await
        .map_err(String::from)
}

/// The whole visit. An error is why it ended early, in words that may be shown.
pub async fn visit(
    visit: Visit,
    shared: Arc<Shared>,
    open: Open,
    account: Arc<Path>,
    kept: bool,
) -> Result<(), String> {
    let log = &shared.log;
    let (translator, lines) = Translator::start(&visit, &account)?;
    open.lock().await.translator = Some(translator);
    tokio::spawn(pump(Arc::clone(&shared), lines));
    log.say("The translator starts…");
    let end = Instant::now() + Duration::from_secs(90);
    while !shared
        .until(Duration::from_millis(500), |state| state.ready)
        .await
    {
        let running = open
            .lock()
            .await
            .translator
            .as_mut()
            .is_some_and(Translator::is_running);
        if !running || Instant::now() > end {
            return Err(
                "the translator didn't start: is its port taken by a run before this one?".into(),
            );
        }
    }

    // First the server alone: one that can't be reached this way costs no login.
    order(&shared, &open, Order::Look).await?;
    shared
        .until(Duration::from_secs(40), |state| {
            state.found.status != Status::NotAsked
        })
        .await;
    match shared.found(|found| found.status.clone()) {
        Status::Shown { protocol, .. } if protocol != PROTOCOL => {
            log.say("The translator speaks Bedrock 1.26.70 (protocol 2259) and nothing else: the server may refuse it for its version.");
        }
        Status::Unnamed { .. } => log.say("The translator speaks Bedrock 1.26.70 (protocol 2259) and nothing else: whether the server does shows at the join."),
        Status::Shown { .. } => {}
        Status::None(why) => return Err(no_status(why).into()),
        Status::NotAsked => return Err("the server didn't answer in time".into()),
    }

    if kept {
        log.say("The login kept from the run before is used.");
    } else {
        order(&shared, &open, Order::AddAccount).await?;
    }
    // It waits its turn behind the login, on ViaProxy's one console thread.
    order(&shared, &open, Order::SelectAccount).await?;
    let over = |state: &State| {
        state.selected
            || state.no_account
            || matches!(state.found.login, Login::Failed(_) | Login::TimedOut)
    };
    shared.until(Duration::from_secs(360), over).await;
    if !shared.state().selected {
        return Err("there is no login to join with".into());
    }
    shared.found(|found| found.login = if kept { Login::Kept } else { Login::Fresh });
    log.say(if kept {
        "The bot joins…"
    } else {
        "Microsoft took the login. The bot joins…"
    });

    let bot = join(&shared, &open).await?;
    log.say(&format!(
        "The bot is in the world, for {} s.",
        visit.stay.as_secs()
    ));
    let joined = Instant::now();
    let stay = stay(
        &visit,
        &shared,
        joined,
        &Acts {
            shared: &shared,
            open: &open,
            bot: &bot,
        },
    )
    .await;
    shared.leaves();
    shared.found(|found| found.stayed = Some(joined.elapsed()));
    bot.session.disconnect().await;
    stay
}

/// What the stay does: it orders, and it tries the menu.
struct Acts<'a> {
    shared: &'a Shared,
    open: &'a Open,
    bot: &'a Bot,
}

impl Act for Acts<'_> {
    async fn send(&self, next: Order) -> Result<(), String> {
        order(self.shared, self.open, next).await
    }

    async fn trial(&self, wanted: &Trial) {
        menu::trial(self.bot, wanted).await;
    }
}

async fn pump(shared: Arc<Shared>, mut lines: mpsc::Receiver<Line>) {
    while let Some(line) = lines.recv().await {
        if let Some(words) = shared.take(line) {
            println!("{words}");
        }
    }
}

async fn join(shared: &Arc<Shared>, open: &Open) -> Result<Bot, String> {
    // The translator is on 127.0.0.1, and nothing else is ever connected to.
    let connector =
        AzaleaConnector::new(&McConfig::default()).with_targets(TargetPolicy::Unchecked);
    let broken = |_| "the bot's side can't be set up".to_owned();
    let params = ConnectParams {
        bot_id: "018bcfe5-6800-7bab-abab-000000000007"
            .parse()
            .map_err(|_| broken(()))?,
        server: ADDRESS.parse().map_err(|_| broken(()))?,
        // The name on this PC's side alone: the server sees the account's.
        credentials: SessionCredentials::Offline {
            username: "AfkBot1".parse().map_err(|_| broken(()))?,
        }
        .into(),
        connect_timeout: Duration::from_secs(60),
    };
    shared.state().connecting = Some(Instant::now());
    let (session, mut events) = connector.connect(params).await.map_err(|_| broken(()))?;
    open.lock().await.session = Some(session.clone());
    let to = Arc::clone(shared);
    tokio::spawn(async move {
        while let Some(event) = events.next().await {
            to.event(event);
        }
    });
    shared
        .until(Duration::from_secs(75), |state| {
            state.found.joined.is_some() || state.ended.is_some()
        })
        .await;
    let bot = Bot {
        shared: Arc::clone(shared),
        session,
    };
    alive(shared).await?;
    if shared.state().found.joined.is_none() {
        return Err("the server let the bot wait for more than a minute".into());
    }
    Ok(bot)
}

/// An error once the session is over. The server's words come by another way than the event and may
/// come after it.
pub async fn alive(shared: &Shared) -> Result<(), String> {
    let Some(reason) = shared.state().ended.clone() else {
        return Ok(());
    };
    shared
        .until(Duration::from_secs(1), |state| {
            !state.found.kicks.is_empty()
        })
        .await;
    let state = shared.state();
    if state.found.elsewhere {
        return Err(
            "the server sent the bot on to another address, which the tool doesn't follow".into(),
        );
    }
    Err(why(&reason, !state.found.kicks.is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shared(name: &str) -> Arc<Shared> {
        let out =
            std::env::temp_dir().join(format!("s7-login-test-{}-visit-{name}", std::process::id()));
        let visit = Visit {
            host: "mc.example.com".into(),
            port: 19132,
            stay: Duration::from_secs(120),
            trial: None,
            keep: false,
            label: true,
        };
        Shared::new(Log::new(&out, "test").unwrap(), &visit)
    }

    fn page(code: &str) -> Line {
        Line::Page {
            address: "https://www.microsoft.com/link".into(),
            code: code.into(),
        }
    }

    fn selected(name: &str) -> Line {
        Line::Selected(AccountName(name.into()))
    }

    /// How many lines were counted as nobody's.
    fn strange(shared: &Shared) -> u32 {
        shared.found(|found| found.held.get(OUT_OF_TURN).copied().unwrap_or_default())
    }

    #[test]
    fn a_page_is_shown_only_while_the_tool_asks_for_a_login_and_once() {
        let shared = shared("page");
        assert_eq!(shared.take(page("EARLY111")), None, "nothing was asked for");
        assert_eq!(
            shared.take(Line::Code("EARLY111".into())),
            None,
            "nothing was asked for"
        );
        shared.asks(Order::AddAccount);
        assert!(
            shared
                .take(page("OURCODE1"))
                .is_some_and(|shown| shown.contains("OURCODE1"))
        );
        assert_eq!(shared.take(page("SECOND11")), None, "a login has one page");
        assert_eq!(
            shared.take(Line::Code("OURCODE1".into())),
            None,
            "it's in the page"
        );
        shared.asks(Order::SelectAccount);
        let _ = shared.take(selected("Player"));
        assert_eq!(shared.take(page("LATER111")), None, "the login is over");
        assert_eq!(
            shared.take(Line::Code("LATER111".into())),
            None,
            "the login is over"
        );
        assert_eq!(strange(&shared), 5);
    }

    /// A code can turn up again in a kick's words, which are the server's.
    #[test]
    fn a_code_is_shown_with_the_rule_to_enter_no_other() {
        let shared = shared("rule");
        shared.asks(Order::AddAccount);
        let page = shared.take(page("OURCODE1"));
        let other = self::shared("rule-code");
        other.asks(Order::AddAccount);
        for shown in [page, other.take(Line::Code("OURCODE1".into()))] {
            let shown = shown.unwrap();
            assert!(
                shown.contains("this code only") && shown.contains("kick's words"),
                "{shown}"
            );
        }
    }

    /// The plugin gives a question up by its own timer, which runs on when the bot is gone.
    #[test]
    fn a_question_that_was_open_when_the_bot_left_isnt_counted_as_unanswered() {
        for name in ["left", "kicked", "closed"] {
            let shared = shared(name);
            shared.found(|found| found.joined = Some(Duration::ZERO));
            let says = |said, nanos| {
                let _ = shared.take(Line::Plugin {
                    said,
                    numbers: vec![9],
                    nanos: Some(nanos),
                });
            };
            says(Said::Asks, 1_000_000_000);
            says(Said::NoAnswer, 6_000_000_000);
            says(Said::Asks, 8_000_000_000);
            match name {
                "left" => shared.leaves(),
                "kicked" => drop(shared.take(Line::Kick("Bye".into()))),
                _ => shared.event(SessionEvent::Disconnected(
                    DisconnectReason::ConnectionClosed,
                )),
            }
            says(Said::NoAnswer, 13_000_000_000);
            let text = shared.found(|found| found.write());
            assert!(
                !text.contains("**no**") && text.contains("**unclear**"),
                "{name}: {text}"
            );
            assert!(text.contains("one more was still open"), "{name}: {text}");
        }
    }

    #[test]
    fn a_code_by_itself_is_shown_once_too() {
        let shared = shared("code");
        shared.asks(Order::AddAccount);
        assert!(
            shared
                .take(Line::Code("OURCODE1".into()))
                .is_some_and(|shown| shown.contains("OURCODE1"))
        );
        assert_eq!(shared.take(Line::Code("SECOND11".into())), None);
    }

    #[test]
    fn no_page_is_shown_once_the_login_has_failed() {
        for end in [Line::LoginTimedOut, Line::LoginFailed(None)] {
            let shared = shared("failed");
            shared.asks(Order::AddAccount);
            let _ = shared.take(end.clone());
            assert_eq!(shared.take(page("LATER111")), None, "{end:?}");
            assert_eq!(shared.take(Line::Code("LATER111".into())), None, "{end:?}");
        }
    }

    #[test]
    fn a_kept_login_asks_for_no_page() {
        let shared = shared("kept");
        shared.asks(Order::SelectAccount);
        assert_eq!(shared.take(page("NOTASKED")), None);
        let _ = shared.take(selected("Player"));
        assert!(shared.state().selected);
    }

    #[test]
    fn an_account_counts_only_behind_the_tools_own_order_and_once() {
        let shared = shared("selected");
        let _ = shared.take(selected("Somebody"));
        assert!(!shared.state().selected, "nothing was asked for");
        shared.asks(Order::SelectAccount);
        let _ = shared.take(selected("RealName"));
        assert!(shared.state().selected);
        let _ = shared.take(selected("Somebody"));
        let _ = shared.take(Line::Kick("Bye RealName".into()));
        assert_eq!(
            shared
                .found(|found| found.kicks.first().map(|kick| kick.words.clone()))
                .as_deref(),
            Some("Bye <account>")
        );
        assert_eq!(strange(&shared), 2);
    }

    #[test]
    fn how_a_login_ended_is_heard_only_while_one_is_asked_for() {
        let shared = shared("ended");
        let _ = shared.take(Line::LoginFailed(None));
        let _ = shared.take(Line::NoAccount);
        assert_eq!(shared.found(|found| found.login.clone()), Login::NotTried);
        assert!(!shared.state().no_account);
        shared.asks(Order::AddAccount);
        shared.asks(Order::SelectAccount);
        let _ = shared.take(selected("RealName"));
        shared.found(|found| found.login = Login::Fresh);
        for line in [
            Line::LoginFailed(Some("access_denied")),
            Line::LoginTimedOut,
            Line::NoAccount,
        ] {
            let _ = shared.take(line);
        }
        assert_eq!(shared.found(|found| found.login.clone()), Login::Fresh);
        assert!(!shared.state().no_account);
        assert_eq!(strange(&shared), 5);
    }

    #[test]
    fn warnings_are_counted_by_kind_and_nothing_of_them_is_written() {
        let shared = shared("warnings");
        let says = |level: &str, logger: &str, words: &str| {
            let line = format!("[12:00:01] [NetherNet/3/{level}] ({logger}) {words}");
            assert_eq!(shared.take(filter::read(&line, "word")), None, "{words}");
        };
        for value in [
            "Marked_Player7",
            "192.0.2.77",
            "eyJhbGciOiJFUzM4NCJ9.e30.c2ln",
        ] {
            says(
                "WARN",
                "ViaBedrock",
                &format!("Unknown ActorEvent: {value}"),
            );
        }
        for value in ["2535477777777777", "play.s7-mark.example.com"] {
            says("WARN", "ViaBedrock", &format!("Missing biome: {value}"));
            says("WARN", "ViaBedrock", &format!("Marked words: {value}"));
        }
        says("ERROR", "Marked", "Marked_Player7");
        says("INFO", "ViaBedrock", "Unknown ActorEvent: Marked_Player7");
        let held = shared.found(|found| found.held.clone());
        assert_eq!(
            held.into_iter().collect::<Vec<_>>(),
            [
                ("error of another kind", 1),
                ("unknown biome", 2),
                ("unknown event of an entity", 3),
                ("warning of another kind", 2),
            ]
        );
        let raw = std::fs::read_to_string(&shared.log.path).unwrap();
        assert!(raw.contains("held back: WARN, unknown biome"), "{raw}");
        let text = shared.found(|found| found.write()) + &raw;
        for value in ["Marked", "192.0.2.77", "eyJ", "2535477777777777", "s7-mark"] {
            assert!(!text.contains(value), "{value} in:\n{text}");
        }
    }

    #[test]
    fn a_line_without_this_runs_word_is_counted_and_nothing_else() {
        let shared = shared("unmarked");
        assert_eq!(shared.take(Line::Unmarked), None);
        assert_eq!(
            shared.found(|found| found.held.get(UNMARKED).copied()),
            Some(1)
        );
    }
}
