//! One visit: the translator, the login, the bot, and what each of them says, written down.

use std::{
    path::Path,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use fleet_core::{
    chat::ChatMessage,
    disconnect::DisconnectReason,
    mc::{ConnectParams, MenuCommand, MinecraftConnector as _, SessionCredentials, SessionEvent, SessionEvents as _, SessionHandle as _},
    net::TargetPolicy,
    script::menu::{MenuAction, Screen, ScreenKind, Slot},
};
use fleet_mc::{AzaleaConnector, McConfig, McSession};
use tokio::{sync::mpsc, time::sleep};

use crate::{
    args::Visit,
    filter::{self, AccountName, Line, Said},
    log::Log,
    menu,
    summary::{Findings, Kick, Login, Status},
    translator::{ADDRESS, Order, Translator},
    words::Private,
};

/// Bedrock 1.26.70, the one version ViaProxy 3.5.1 speaks. A server names it its own way ("26.70").
const PROTOCOL: u32 = 2259;

/// What the tool, the translator's lines and the bot's events share.
pub struct Shared {
    pub log: Log,
    state: Mutex<State>,
}

struct State {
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
    events: Vec<(Instant, SessionEvent)>,
}

impl Shared {
    pub fn new(log: Log, visit: &Visit) -> Arc<Self> {
        Arc::new(Self {
            log,
            state: Mutex::new(State {
                found: Findings::new(visit.stay),
                private: Private { account: None, host: visit.host.clone() },
                ready: false,
                page: false,
                selected: false,
                no_account: false,
                connecting: None,
                ended: None,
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

    /// One line of the translator's, already read by the filter.
    fn take(&self, line: Line) {
        let mut state = self.state();
        let after = state.connecting.map_or(Duration::ZERO, |from| from.elapsed());
        match line {
            Line::Empty => {}
            Line::Ready => {
                state.ready = true;
                self.log.note("the translator is ready");
            }
            Line::Page { address, code } => {
                state.page = true;
                // On the screen alone: whoever has the code could log in with it for a while.
                println!("\n  Open this page in a private browser window and log in with the SPARE account:\n\n      {address}?otc={code}\n\n  If it asks for a code: {code}\n  You have five minutes.\n");
                self.log.note("Microsoft's page and the code were shown on the screen");
            }
            Line::Code(code) => {
                if !state.page {
                    println!("  Microsoft's code: {code}");
                }
            }
            Line::LoginTimedOut => state.found.login = Login::TimedOut,
            Line::LoginFailed(reason) => {
                state.found.login = Login::Failed(reason);
                self.log.note(&format!("the login failed: {}", reason.unwrap_or("for a reason that isn't on the list")));
            }
            Line::Selected(AccountName(name)) => {
                state.private.account = Some(name);
                state.selected = true;
                self.log.note("the translator has the account");
            }
            Line::NoAccount => state.no_account = true,
            Line::Status { protocol, version, https } => {
                self.log.say(&format!("The server says: Bedrock {version}, protocol {protocol}."));
                state.found.status = Status::Shown { protocol, version, https };
            }
            Line::NoStatus(why) => {
                self.log.note(&format!("no status: {why}"));
                state.found.status = Status::None(why);
            }
            Line::Commands { count, proxies } => {
                self.log.note(&format!("the server offers {count} commands; a proxy's own among them: {}", proxies.join(", ")));
                state.found.commands = Some((count, proxies));
            }
            Line::Kick(words) => {
                let words = state.private.clean(&words);
                self.log.say(&format!("The server put the bot off: \"{words}\""));
                state.found.kicks.push(Kick { after, words });
            }
            Line::Plugin { said, numbers, nanos } => {
                self.log.note(&format!("plugin: {said:?} {numbers:?} at {} ms", nanos.unwrap_or_default() / 1_000_000));
                state.found.elsewhere |= said == Said::Elsewhere;
                let _ = state.found.questions.take(said, &numbers, nanos);
            }
            Line::Held { level, fault } => {
                let kind = match (level, fault) {
                    (_, Some(fault)) => fault,
                    ("FATAL" | "ERROR", None) => "error of another kind",
                    ("WARN", None) => "warning",
                    _ => return,
                };
                self.log.note(&format!("held back: {level}, {kind}"));
                *state.found.held.entry(kind).or_insert(0) += 1;
            }
        }
    }

    fn event(&self, event: SessionEvent) {
        let mut state = self.state();
        match &event {
            // Never read, never written.
            SessionEvent::Chat(_) | SessionEvent::MenuUpdated(_) => return,
            SessionEvent::Joined => {
                let after = state.connecting.map(|from| from.elapsed());
                state.found.joined = after;
                self.log.note("the bot is in the world");
            }
            SessionEvent::WorldChanged => {
                state.found.worlds += 1;
                self.log.note("the bot is in another world");
            }
            SessionEvent::Died => {
                state.found.died = true;
                self.log.note("the bot died");
            }
            SessionEvent::Disconnected(reason) => state.ended = Some(reason.clone()),
            SessionEvent::ConnectionFailed(failure) => {
                state.ended = Some(DisconnectReason::ConnectFailed { failure: *failure });
            }
            SessionEvent::Clicked(result) => self.log.note(&format!("a click's fate: {}", result.fate)),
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
                format!("the translator couldn't connect to the server ({})", filter::fault(words).unwrap_or("a fault that isn't on the list"))
            } else if words.starts_with("Failed to fill player data") {
                "the login's tokens couldn't be renewed".into()
            } else {
                "the translator ended the connection, with words that aren't shown".into()
            }
        }
        DisconnectReason::ConnectionClosed => "the connection closed without a word".into(),
        DisconnectReason::LivenessTimeout => "the server sent nothing any more".into(),
        DisconnectReason::ConnectFailed { failure } => format!("the bot couldn't connect to the translator ({failure:?})"),
        _ => "the bot's session broke".into(),
    }
}

/// What a missing status means for the user.
fn no_status(why: &str) -> &'static str {
    match why {
        "listed" => "ViaBedrock has this server on its list of servers that ban players who join this way: don't try it with an account",
        "name" => "the server's name isn't known: check its spelling, and that it's the address Bedrock players use",
        "refused" => "the server's port is closed for this way in: ViaProxy 3.5.1 speaks only Bedrock's new transport, whose first step is TCP on the Bedrock port",
        "silent" => "the server didn't answer: ViaProxy 3.5.1 speaks only Bedrock's new transport, whose first step is TCP on the Bedrock port",
        "certificate" => "the server's certificate isn't valid for its name, and ViaProxy checks it",
        "tls" => "the server's port answers with neither HTTPS nor HTTP",
        "notfound" => "something answers on the port, but it isn't a Bedrock server with the new transport",
        _ => "the server's answer couldn't be read",
    }
}

/// The bot in the world, for the visit and the menu trial.
pub struct Bot {
    shared: Arc<Shared>,
    session: McSession,
}

impl Bot {
    pub fn log(&self, words: &str) {
        self.shared.log.note(words);
    }

    pub async fn screen(&self) -> Option<Screen> {
        self.session.observe().await.ok()?.menu.screen
    }

    /// The bot's 36 slots, as its own inventory numbers them: 9 to 44.
    pub async fn own_slots(&self) -> Option<Vec<Slot>> {
        let start = ScreenKind::Inventory.player_start();
        let slots = self.session.observe().await.ok()?.menu.inventory;
        Some(slots.slots().filter(|slot| (start..start + 36).contains(&slot.index())).cloned().collect())
    }

    /// Runs the user's command and waits for the menu it opens, and until it has stopped filling.
    pub async fn open(&self, command: &str) -> Option<Screen> {
        self.log("the menu's command goes out");
        self.session.send_chat(ChatMessage::try_from(command).ok()?).await.ok()?;
        let end = Instant::now() + Duration::from_secs(10);
        let mut last: Option<Screen> = None;
        while Instant::now() < end {
            sleep(Duration::from_millis(500)).await;
            let now = self.screen().await.filter(|screen| screen.kind() != ScreenKind::Inventory);
            if now.is_some() && now == last {
                return now;
            }
            last = now;
        }
        last
    }

    pub async fn close(&self, screen: &Screen) {
        let _ = self.session.menu(MenuCommand::Close(screen.id())).await;
    }

    /// Sends one action and waits for what became of it.
    pub async fn fate(&self, action: MenuAction) -> (String, Option<Duration>) {
        let mark = self.shared.state().events.len();
        let sent = Instant::now();
        if let Err(refused) = self.session.menu(MenuCommand::Act(action)).await {
            return (format!("not sent: {refused}"), None);
        }
        let clicked = |state: &State| state.events.iter().skip(mark).any(|(_, event)| matches!(event, SessionEvent::Clicked(_)));
        self.shared.until(Duration::from_secs(12), |state| clicked(state) || state.ended.is_some()).await;
        let state = self.shared.state();
        let fate = state.events.iter().skip(mark).find_map(|(at, event)| match event {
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

async fn order(open: &Open, order: Order) -> Result<(), String> {
    let mut open = open.lock().await;
    open.translator.as_mut().ok_or("the translator is gone")?.order(order).await.map_err(String::from)
}

/// The whole visit. An error is why it ended early, in words that may be shown.
pub async fn visit(visit: Visit, shared: Arc<Shared>, open: Open, account: Arc<Path>, kept: bool) -> Result<(), String> {
    let log = &shared.log;
    let (translator, lines) = Translator::start(&visit, &account)?;
    open.lock().await.translator = Some(translator);
    tokio::spawn(pump(Arc::clone(&shared), lines));
    log.say("The translator starts…");
    let end = Instant::now() + Duration::from_secs(90);
    while !shared.until(Duration::from_millis(500), |state| state.ready).await {
        let running = open.lock().await.translator.as_mut().is_some_and(Translator::is_running);
        if !running || Instant::now() > end {
            return Err("the translator didn't start: is its port taken by a run before this one?".into());
        }
    }

    // First the server alone: one that can't be reached this way costs no login.
    order(&open, Order::Look).await?;
    shared.until(Duration::from_secs(40), |state| state.found.status != Status::NotAsked).await;
    match shared.found(|found| found.status.clone()) {
        Status::Shown { protocol, .. } if protocol != PROTOCOL => {
            log.say("The translator speaks Bedrock 1.26.70 (protocol 2259) and nothing else: the server may refuse it for its version.");
        }
        Status::Shown { .. } => {}
        Status::None(why) => return Err(no_status(why).into()),
        Status::NotAsked => return Err("the server didn't answer in time".into()),
    }

    if kept {
        log.say("The login kept from the run before is used.");
    } else {
        order(&open, Order::AddAccount).await?;
    }
    // It waits its turn behind the login, on ViaProxy's one console thread.
    order(&open, Order::SelectAccount).await?;
    let over = |state: &State| state.selected || state.no_account || matches!(state.found.login, Login::Failed(_) | Login::TimedOut);
    shared.until(Duration::from_secs(360), over).await;
    if !shared.state().selected {
        return Err("there is no login to join with".into());
    }
    shared.found(|found| found.login = if kept { Login::Kept } else { Login::Fresh });
    log.say(if kept { "The bot joins…" } else { "Microsoft took the login. The bot joins…" });

    let bot = join(&shared, &open).await?;
    log.say(&format!("The bot is in the world, for {} s.", visit.stay.as_secs()));
    let joined = Instant::now();
    let stay = stay(&visit, &shared, &open, &bot, joined).await;
    shared.found(|found| found.stayed = Some(joined.elapsed()));
    bot.session.disconnect().await;
    stay
}

async fn pump(shared: Arc<Shared>, mut lines: mpsc::Receiver<Line>) {
    while let Some(line) = lines.recv().await {
        shared.take(line);
    }
}

async fn join(shared: &Arc<Shared>, open: &Open) -> Result<Bot, String> {
    // The translator is on 127.0.0.1, and nothing else is ever connected to.
    let connector = AzaleaConnector::new(&McConfig::default()).with_targets(TargetPolicy::Unchecked);
    let broken = |_| "the bot's side can't be set up".to_owned();
    let params = ConnectParams {
        bot_id: "018bcfe5-6800-7bab-abab-000000000007".parse().map_err(|_| broken(()))?,
        server: ADDRESS.parse().map_err(|_| broken(()))?,
        // The name on this PC's side alone: the server sees the account's.
        credentials: SessionCredentials::Offline { username: "AfkBot1".parse().map_err(|_| broken(()))? },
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
    shared.until(Duration::from_secs(75), |state| state.found.joined.is_some() || state.ended.is_some()).await;
    let bot = Bot { shared: Arc::clone(shared), session };
    alive(shared).await?;
    if shared.state().found.joined.is_none() {
        return Err("the server let the bot wait for more than a minute".into());
    }
    Ok(bot)
}

/// An error once the session is over. The server's words come by another way than the event and may
/// come after it.
async fn alive(shared: &Shared) -> Result<(), String> {
    let Some(reason) = shared.state().ended.clone() else { return Ok(()) };
    shared.until(Duration::from_secs(1), |state| !state.found.kicks.is_empty()).await;
    let state = shared.state();
    if state.found.elsewhere {
        return Err("the server sent the bot on to another address, which the tool doesn't follow".into());
    }
    Err(why(&reason, !state.found.kicks.is_empty()))
}

/// Waits until `at` after the join, or less if the session ends.
async fn wait(shared: &Shared, joined: Instant, at: Duration) -> Result<(), String> {
    let left = (joined + at).saturating_duration_since(Instant::now());
    shared.until(left, |state| state.ended.is_some()).await;
    alive(shared).await
}

/// The time in the world. The plugin asks its question by itself, two seconds after the server has
/// named its view distance; the rest is asked for here.
async fn stay(visit: &Visit, shared: &Arc<Shared>, open: &Open, bot: &Bot, joined: Instant) -> Result<(), String> {
    let at = Duration::from_secs;
    wait(shared, joined, at(5)).await?;
    order(open, Order::Commands).await?;
    wait(shared, joined, at(12)).await?;
    let answers = shared.found(|found| found.questions.answers());
    shared.log.say(match answers {
        Some(true) => "The server answers the plugin's question.",
        Some(false) => "The server does NOT answer the plugin's question: now the way in reserve, /geyser statistics.",
        None => "The plugin hasn't asked yet: the server named no view distance.",
    });
    if answers == Some(true) {
        for next in [14, 18, 22] {
            wait(shared, joined, at(next)).await?;
            order(open, Order::Ask).await?;
        }
    } else {
        order(open, Order::Ask).await?;
        wait(shared, joined, at(18)).await?;
        order(open, Order::Again).await?;
    }
    wait(shared, joined, at(26)).await?;
    if let Some(trial) = &visit.trial {
        shared.log.say("The menu trial: some stacks in, and back again. No button is pressed.");
        let menu = menu::trial(bot, trial).await;
        shared.found(|found| found.menu = Some(menu));
        alive(shared).await?;
    }
    wait(shared, joined, visit.stay).await
}
