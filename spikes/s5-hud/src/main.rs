//! Spike S5 (Plan.md P18.3; the answer is `docs/spikes/S5.md`): what does a server send for its
//! HUD? This joins one server, stands still for a minute, leaves, and writes two files: a raw
//! log of the scoreboard, the action bar, the boss bars, the tab list and the resource packs,
//! and a summary of it without values, names and addresses.
//!
//! It sends no chat and no command, moves nowhere, clicks nothing and never joins twice.
//! Without `--offline` it signs in with Microsoft's device code flow: the tokens stay in memory
//! until it ends, and it prints the address and the code, and of a failure only its step and
//! kind. **The user runs it so; the AI only ever runs it with `--offline`,** against the harness.

mod faults;
mod letters;
mod record;
mod repair;
mod summary;
mod text;

use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::Cursor,
    path::{Path, PathBuf},
    process::{self, Command, ExitCode},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use azalea::{
    DefaultPlugins,
    app::{App, AppExit, PluginGroup as _},
    auth::{self, AuthError, GetMicrosoftAuthTokenError, GetProfileError},
    auto_reconnect::AutoReconnectPlugin,
    auto_respawn::AutoRespawnPlugin,
    bot::DefaultBotPlugins,
    buf::Ctx,
    disconnect::DisconnectEvent,
    ecs::schedule::{Schedules, SingleThreadedExecutor},
    join::{ConnectOpts, StartJoinServerEvent},
    protocol::{
        account::Account,
        address::{ResolvedAddr, ServerAddr},
        packets::game::ClientboundGamePacket,
        read::deserialize_packet,
    },
};
use tokio::{runtime, sync::mpsc, task::LocalSet, time};
use tracing::{
    Level, Metadata, Subscriber,
    field::{Field, Visit},
    level_filters::LevelFilter,
    span,
};

use faults::{Fault, NO_SESSION, TOO_MUCH, Times, fault, why};
use record::{Ended, Log, Progress, RecordPlugin};
use repair::{first_unread, repair};

const USAGE: &str =
    "usage: s5-hud --server <host[:port]> [--seconds 60] [--offline <name>] [--out <folder>]
    --server   the server to join
    --seconds  how long to stay in the world: 60, at most 300
    --offline  join under this name without signing in (a test server in offline mode)
    --out      where the two files go: target/s5-hud at the repository's root";

const WHOLE_PACKETS: &str = "AZALEA_DO_NOT_CUT_OFF_PACKET_LOGS";
/// How long one request to Microsoft's, Xbox Live's or Minecraft's services may take.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// How long the way into the world may take, a queue or a lobby's checks included.
const JOIN_TIMEOUT: Duration = Duration::from_secs(120);
/// How long azalea's thread gets to end a session that is over, before the watch does.
const LATE: Duration = Duration::from_secs(1);
/// Room for a deeply nested text: azalea reads one by recursion (fleet-mc's `HOST_STACK`).
const STACK: usize = 16 * 1024 * 1024;

struct Args {
    server: ServerAddr,
    seconds: u64,
    offline: Option<String>,
    out: PathBuf,
}

fn args(mut args: impl Iterator<Item = String>) -> Option<Args> {
    let (mut server, mut seconds, mut offline, mut out) = (None, 60, None, None);
    while let Some(arg) = args.next() {
        let value = args
            .next()
            .filter(|value| !value.is_empty() && !value.starts_with("--"))?;
        match arg.as_str() {
            "--server" => server = Some(ServerAddr::try_from(value.as_str()).ok()?),
            "--seconds" => {
                seconds = value
                    .parse()
                    .ok()
                    .filter(|seconds| (1..=300).contains(seconds))?;
            }
            "--offline" => offline = Some(value),
            "--out" => out = Some(PathBuf::from(value)),
            _ => return None,
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2)?;
    Some(Args {
        server: server?,
        seconds,
        offline,
        out: out.unwrap_or_else(|| root.join("target").join("s5-hud")),
    })
}

fn main() -> ExitCode {
    let Some(args) = args(std::env::args().skip(1)) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    // With this set, azalea's trace line of a packet holds all of its bytes, which `Faults` needs.
    // It's read from the environment alone, so the tool starts itself once more with it.
    if std::env::var_os(WHOLE_PACKETS).is_none() {
        let again = std::env::current_exe().and_then(|tool| {
            Command::new(tool)
                .args(std::env::args_os().skip(1))
                .env(WHOLE_PACKETS, "1")
                .status()
        });
        return match again {
            Ok(status) if status.success() => ExitCode::SUCCESS,
            _ => ExitCode::FAILURE,
        };
    }
    // A panic's own words could hold a server's text or worse: only its place is printed.
    std::panic::set_hook(Box::new(|panic| {
        let place = panic.location().map_or_else(String::new, |place| {
            let file = Path::new(place.file()).file_name().unwrap_or_default();
            format!(" ({}:{})", file.to_string_lossy(), place.line())
        });
        eprintln!("s5-hud: an internal error{place}");
    }));
    tracing::subscriber::set_global_default(Faults).unwrap();

    let thread = thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || block_on(run(args)));
    match thread.unwrap().join() {
        Ok(result) if is_done(&result) => ExitCode::SUCCESS,
        _ => ExitCode::FAILURE,
    }
}

/// Runs azalea and all of the tool but its watch on this thread.
fn block_on<T>(future: impl Future<Output = T>) -> T {
    let runtime = runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    LocalSet::new().block_on(&runtime, future)
}

/// Whether the tool did all it had to; else it says why not.
fn is_done(result: &Result<(), String>) -> bool {
    if let Err(failure) = result {
        eprintln!("s5-hud: {failure}");
    }
    result.is_ok()
}

async fn run(args: Args) -> Result<(), String> {
    fs::create_dir_all(&args.out)
        .map_err(|error| format!("couldn't make the output folder: {}", error.kind()))?;
    let account = match &args.offline {
        Some(name) => Account::offline(name),
        None => sign_in().await?,
    };
    let me = account.username().to_owned();
    let address = time::timeout(REQUEST_TIMEOUT, ResolvedAddr::new(args.server.clone()))
        .await
        .ok()
        .and_then(Result::ok)
        .ok_or("the server's address couldn't be resolved")?;

    let time = utc_now();
    let raw = args.out.join(format!("raw-{time}.jsonl"));
    let file = File::create_new(&raw)
        .map_err(|error| format!("couldn't make the raw log: {}", error.kind()))?;

    println!("Joining, then standing still for {} s.", args.seconds);
    let session = Arc::new(Session {
        started: Instant::now(),
        seconds: args.seconds,
        progress: Arc::default(),
        log: Arc::new(Mutex::new(Log::new(file))),
        raw,
        summary: args.out.join(format!("summary-{time}.md")),
        me,
        host: args.server.host,
        ended: Mutex::new(false),
    });
    // The process's end is the connection's too.
    let leave = |result| process::exit(i32::from(!is_done(&result)));
    attend(app(&session), account, address, &session, leave).await
}

/// One stay on the server, which azalea's thread and the watch over it share.
struct Session {
    started: Instant,
    /// How long it stays in the world.
    seconds: u64,
    progress: Arc<Mutex<Progress>>,
    log: Arc<Mutex<Log>>,
    raw: PathBuf,
    summary: PathBuf,
    /// The account's name, and the server's as it was given.
    me: String,
    host: String,
    /// Whether one of the two threads has come to write the end. It holds this until it's written.
    ended: Mutex<bool>,
}

impl Session {
    /// Why it's over, if it is; never in the server's words.
    fn over(&self, now: Instant) -> Option<String> {
        let progress = self.progress.lock().unwrap();
        match &progress.ended {
            Some(Ended::NoConnection(kind)) => return Some(format!("couldn't connect ({kind})")),
            Some(Ended::Kicked(true)) => return Some("the server kicked it".to_owned()),
            Some(Ended::Kicked(false)) => {
                return Some("the server closed the connection".to_owned());
            }
            None => {}
        }
        let refused = |fault: &Fault| fault.packet == NO_SESSION;
        if UNREADABLE.lock().unwrap().keys().any(refused) {
            return Some("Mojang's session server refused the join".to_owned());
        }
        let (since, limit, reason) = match progress.joined {
            Some(joined) => (
                joined,
                Duration::from_secs(self.seconds),
                "it left after its time",
            ),
            None => (
                self.started,
                JOIN_TIMEOUT,
                "it didn't get into the world in time",
            ),
        };
        (now.duration_since(since) >= limit).then(|| reason.to_owned())
    }

    /// Writes the raw log's last record and the summary.
    fn write_end(&self, reason: &str) -> Result<(), String> {
        println!("The end: {reason}.");
        let unreadable = UNREADABLE.lock().unwrap().clone();
        let (_, bytes) = self.log.lock().unwrap().finish(reason, &unreadable);

        let text = fs::read_to_string(&self.raw)
            .map_err(|error| format!("couldn't read the raw log: {}", error.kind()))?;
        let records = records(&text);
        let redactor = summary::redactor(&records, &self.me, &self.host);
        for words in summary::kicks(&records, &redactor) {
            println!("Its words, redacted as in the summary: {words}");
        }
        fs::write(
            &self.summary,
            summary::write(&records, &self.me, &redactor, bytes),
        )
        .map_err(|error| format!("couldn't write the summary: {}", error.kind()))?;
        println!(
            "The summary, to read before you share it: {}",
            self.summary.display()
        );
        println!(
            "The raw log, never to be shared:          {}",
            self.raw.display()
        );
        Ok(())
    }

    /// Ends the session if azalea doesn't let its own thread end it: that one can't look at the time
    /// as long as azalea reads packets, and azalea reads until none is left. `leave` ends the
    /// process.
    fn watch(&self, leave: impl FnOnce(Result<(), String>)) {
        let reason = loop {
            thread::sleep(Duration::from_millis(50));
            if let Some(reason) = self.over(Instant::now()) {
                break reason;
            }
        };
        thread::sleep(LATE);
        let mut ended = self.ended.lock().unwrap();
        if !*ended {
            *ended = true;
            self.progress.lock().unwrap().cut = true;
            leave(self.write_end(&reason));
        }
    }
}

/// Stays and writes the end, on this thread or, if azalea holds it for too long, on the watch's.
async fn attend(
    app: App,
    account: Account,
    address: ResolvedAddr,
    session: &Arc<Session>,
    leave: impl FnOnce(Result<(), String>) + Send + 'static,
) -> Result<(), String> {
    let watched = Arc::clone(session);
    thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || watched.watch(leave))
        .unwrap();
    let reason = stay(app, account, address, session).await;
    // If the watch was first, this waits until the process has ended.
    let mut ended = session.ended.lock().unwrap();
    *ended = true;
    session.write_end(&reason)
}

/// The raw log's records. serde_json refuses a component nested deeper than 128 levels: of such a
/// line the summary only knows that it's there.
fn records(text: &str) -> Vec<serde_json::Value> {
    let lost = || serde_json::json!({ "type": "lost" });
    text.lines()
        .map(|line| serde_json::from_str(line).unwrap_or_else(|_| lost()))
        .collect()
}

/// azalea with what the tool records.
fn app(session: &Session) -> App {
    let mut app = App::new();
    app.add_plugins((
        DefaultPlugins,
        // One join, and no respawn: the tool does nothing in the world. azalea's
        // AcceptResourcePacksPlugin stays: it answers each pack as an accepting client does,
        // and downloads nothing.
        DefaultBotPlugins
            .build()
            .disable::<AutoReconnectPlugin>()
            .disable::<AutoRespawnPlugin>(),
        RecordPlugin {
            log: Arc::clone(&session.log),
            progress: Arc::clone(&session.progress),
        },
    ));
    // Every system on this thread, whose stack is large enough (as fleet-mc's sessions).
    for (_, schedule) in app.world_mut().resource_mut::<Schedules>().iter_mut() {
        schedule.set_executor(SingleThreadedExecutor::new());
    }
    app
}

/// Joins once, stays for the session's time in the world and leaves. Says why it ended.
async fn stay(mut app: App, account: Account, address: ResolvedAddr, session: &Session) -> String {
    let (ecs, start, exit) = azalea::start_ecs_runner(app.main_mut());
    start();
    let (entity_tx, mut entity_rx) = mpsc::unbounded_channel();
    ecs.write().write_message(StartJoinServerEvent {
        account,
        connect_opts: ConnectOpts {
            address,
            server_proxy: None,
            sessionserver_proxy: None,
        },
        start_join_callback_tx: Some(entity_tx),
    });
    let Some(entity) = entity_rx.recv().await else {
        return "azalea didn't start".to_owned();
    };

    let mut said = false;
    let end = loop {
        time::sleep(Duration::from_millis(50)).await;
        if let Some(reason) = session.over(Instant::now()) {
            break reason;
        }
        if !said && session.progress.lock().unwrap().joined.is_some() {
            println!("In the world.");
            said = true;
        }
    };

    // Closing the connection is how a vanilla client leaves too.
    ecs.write().write_message(DisconnectEvent {
        entity,
        reason: None,
    });
    time::sleep(Duration::from_millis(250)).await;
    ecs.write().write_message(AppExit::Success);
    let _ = time::timeout(Duration::from_secs(5), exit).await;
    end
}

/// Microsoft's device code flow with azalea-auth's default client ID, as
/// `spikes/toolchain-check`'s `fetch-token`, but nothing is written: the account and its tokens
/// live in memory until the tool ends.
async fn sign_in() -> Result<Account, String> {
    let failed = |step: &str, kind: &str| format!("the sign-in failed while {step}: {kind}");
    let client = reqwest::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .build()
        .map_err(|_| "couldn't build the HTTP client")?;
    let code = auth::get_ms_link_code(&client, None, None)
        .await
        .map_err(|error| failed("asking Microsoft for a code", microsoft_kind(&error)))?;
    println!(
        "Open {} and enter the code {} (it expires in {} s).",
        code.verification_uri, code.user_code, code.expires_in
    );
    let microsoft = auth::get_ms_auth_token(&client, code, None)
        .await
        .map_err(|error| failed("waiting for the sign-in", microsoft_kind(&error)))?;
    // azalea's own client for these requests has no timeout.
    time::timeout(
        3 * REQUEST_TIMEOUT,
        Account::with_microsoft_access_token(microsoft),
    )
    .await
    .map_err(|_| failed("getting Minecraft's token", "no answer in time"))?
    .map_err(|error| {
        failed(
            "getting Minecraft's token and the profile",
            minecraft_kind(&error),
        )
    })
}

fn microsoft_kind(error: &GetMicrosoftAuthTokenError) -> &'static str {
    match error {
        GetMicrosoftAuthTokenError::Http(_) => "an HTTP error",
        GetMicrosoftAuthTokenError::Json(_) => "an answer it couldn't read",
        GetMicrosoftAuthTokenError::Timeout => "the code expired before the sign-in",
    }
}

fn minecraft_kind(error: &AuthError) -> &'static str {
    match error {
        AuthError::GetXboxLiveAuth(_) => "Xbox Live's sign-in failed",
        AuthError::GetXboxLiveAuthToken(_) => "Xbox Live's token for Minecraft failed",
        AuthError::GetMinecraftAuthToken(_) => "Minecraft's sign-in through Xbox Live failed",
        AuthError::DoesNotOwnGame => "the account doesn't own the game",
        AuthError::GetMinecraftProfile(GetProfileError::Http(_)) => "an HTTP error at the profile",
        AuthError::GetMinecraftProfile(GetProfileError::Json(_)) => {
            "a profile it couldn't read (an account without a Minecraft profile answers so)"
        }
        AuthError::GetMicrosoftAuthToken(_)
        | AuthError::RefreshMicrosoftAuthToken(_)
        | AuthError::CheckOwnership(_) => "an error of another step",
    }
}

/// The packets azalea couldn't read, by their fault: but for the repaired ones, those are missing
/// in the log.
static UNREADABLE: Mutex<BTreeMap<Fault, Times>> = Mutex::new(BTreeMap::new());

/// The trace line of the packet azalea read last, and what it reads of the packets it couldn't
/// read once `repair` was at them: `record` takes those. In memory only.
static LAST_PACKET: Mutex<String> = Mutex::new(String::new());
static REPAIRED: Mutex<Vec<ClientboundGamePacket>> = Mutex::new(Vec::new());
/// A longer packet is no line of a HUD, and isn't looked at.
const LONGEST: usize = 64 * 1024;
/// But the tab list's holds every player with their skin: up to the protocol's own limit.
const LONGEST_TAB_LIST: usize = 8 * 1024 * 1024;
/// So much of all unreadable packets is looked at within a second, and one packet more: meant to be
/// more than a server's whole HUD and tab list at a join.
const A_SECOND: usize = 1024 * 1024;

/// How much was looked at in the second that began last. A flood of unreadable packets would hold
/// azalea's thread otherwise.
struct Budget {
    second: Option<Instant>,
    bytes: usize,
}

static BUDGET: Mutex<Budget> = Mutex::new(Budget {
    second: None,
    bytes: 0,
});

impl Budget {
    /// Whether another packet is looked at.
    fn is_open(&mut self, now: Instant) -> bool {
        let passed = |second| now.duration_since(second) >= Duration::from_secs(1);
        if self.second.is_none_or(passed) {
            *self = Self {
                second: Some(now),
                bytes: 0,
            };
        }
        self.bytes < A_SECOND
    }
}

/// The process's only `tracing` subscriber. azalea reports an unreadable packet and a refused
/// session nowhere but in its log, so this listens to those two modules' errors, keeps what
/// `faults` makes of them and prints nothing. The packet itself is only in the trace line of
/// azalea's reader, which comes right before: that one line is kept in memory until the next.
/// Everything else, azalea-auth's lines with Microsoft's answers above all, is refused before it's
/// formatted.
struct Faults;

impl Subscriber for Faults {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        match metadata.target() {
            "azalea_client::plugins::connection" | "azalea_client::plugins::login" => {
                *metadata.level() == Level::ERROR
            }
            "azalea_protocol::read" => *metadata.level() == Level::TRACE,
            _ => false,
        }
    }

    fn max_level_hint(&self) -> Option<LevelFilter> {
        Some(LevelFilter::TRACE)
    }

    fn event(&self, event: &tracing::Event<'_>) {
        struct Message(String);
        impl Visit for Message {
            fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
                if field.name() == "message" {
                    self.0 = format!("{value:?}");
                }
            }
        }
        let mut message = Message(String::new());
        event.record(&mut message);
        if *event.metadata().level() == Level::TRACE {
            *LAST_PACKET.lock().unwrap() = message.0;
            return;
        }
        if let Some(fault) = fault(&message.0) {
            let line = std::mem::take(&mut *LAST_PACKET.lock().unwrap());
            unreadable(fault, &line);
        }
    }

    fn new_span(&self, _: &span::Attributes<'_>) -> span::Id {
        span::Id::from_u64(1)
    }
    fn record(&self, _: &span::Id, _: &span::Record<'_>) {}
    fn record_follows_from(&self, _: &span::Id, _: &span::Id) {}
    fn enter(&self, _: &span::Id) {}
    fn exit(&self, _: &span::Id) {}
}

/// Counts a packet azalea couldn't read, and keeps it for the log if it can be repaired.
fn unreadable(mut fault: Fault, line: &str) {
    let read = look(&BUDGET, Instant::now(), &mut fault, line);
    let mut unreadable = UNREADABLE.lock().unwrap();
    let times = unreadable.entry(fault).or_default();
    times.seen += 1;
    times.repaired += u64::from(read.is_some());
    REPAIRED.lock().unwrap().extend(read);
}

/// Looks for the packet's fault in its trace line, and reads the packet if it can be repaired.
fn look(
    budget: &Mutex<Budget>,
    now: Instant,
    fault: &mut Fault,
    line: &str,
) -> Option<ClientboundGamePacket> {
    let longest = longest(&fault.packet);
    if longest == 0 {
        return None;
    }
    if !budget.lock().unwrap().is_open(now) {
        (fault.kind, fault.field) = (TOO_MUCH, None);
        return None;
    }
    let packet = traced(line, longest);
    budget.lock().unwrap().bytes += packet.len();
    let repaired = repair(&fault.packet, &packet);
    let read = repaired
        .as_deref()
        .and_then(|packet| deserialize_packet(Ctx::default(), &mut Cursor::new(packet)).ok());
    // At fault is what the repair was for, or what is left if that wasn't enough.
    let faulty = match &repaired {
        Some(repaired) if read.is_none() => repaired,
        _ => &packet,
    };
    if let Some(error) = first_unread(&fault.packet, faulty) {
        (fault.kind, fault.field) = why(&error);
    }
    read
}

/// The most bytes of the packet `name` that are looked at: none if `repair` has no layout of it.
fn longest(name: &str) -> usize {
    match name {
        "player_info_update" => LONGEST_TAB_LIST,
        "set_score"
        | "set_objective"
        | "set_player_team"
        | "boss_event"
        | "tab_list"
        | "set_action_bar_text"
        | "system_chat"
        | "server_data" => LONGEST,
        _ => 0,
    }
}

/// The bytes in the trace line of azalea's reader: `Reading packet with bytes: [1, 2]`. None for
/// more than `longest`.
fn traced(message: &str, longest: usize) -> Vec<u8> {
    message
        .strip_prefix("Reading packet with bytes: [")
        .and_then(|bytes| bytes.strip_suffix(']'))
        // A byte is at most five characters long here.
        .filter(|bytes| bytes.len() <= 5 * longest)
        .and_then(|bytes| bytes.split(", ").map(|byte| byte.parse().ok()).collect())
        .unwrap_or_default()
}

/// The time as `20261223T101500Z`.
fn utc_now() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let (year, month, day) = date(seconds / 86_400);
    let rest = seconds % 86_400;
    format!(
        "{year:04}{month:02}{day:02}T{:02}{:02}{:02}Z",
        rest / 3_600,
        rest / 60 % 60,
        rest % 60
    )
}

/// The date `days` after 1970-01-01 (Howard Hinnant's `civil_from_days`).
fn date(days: u64) -> (u64, u64, u64) {
    let z = days + 719_468;
    let (era, day_of_era) = (z / 146_097, z % 146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    };
    (year_of_era + era * 400 + u64::from(month <= 2), month, day)
}

#[cfg(test)]
mod tests {
    use azalea::app::First;

    use super::*;

    fn parse(line: &str) -> Option<Args> {
        args(line.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn the_command_line_has_the_defaults_the_answer_names() {
        let args = parse("--server mc.example.com").unwrap();
        assert_eq!(
            (args.server.host.as_str(), args.server.port),
            ("mc.example.com", 25565)
        );
        assert_eq!((args.seconds, args.offline), (60, None));
        assert!(args.out.ends_with("target/s5-hud"));
        assert!(
            args.out
                .ancestors()
                .nth(2)
                .unwrap()
                .join("spikes/s5-hud/Cargo.toml")
                .is_file()
        );
    }

    #[test]
    fn a_wrong_command_line_is_refused() {
        for line in [
            "",
            "--seconds 60",
            "--server a --seconds 301",
            "--server a --seconds 0",
            "--server a --offline --seconds 5",
            "--server a --offline",
            "--server a --other x",
            "--server a:b",
        ] {
            assert!(parse(line).is_none(), "{line}");
        }
    }

    /// The whole way from azalea's log to the two files. An error's text quotes what the server
    /// sent, and the packets here are made so that theirs do.
    #[test]
    fn of_an_unreadable_packet_only_words_of_the_tools_own_are_kept() {
        let quoted = b"Bob_1234 at play.example.com";
        // A key, a string that isn't UTF-8, bytes too many; a number, which is repaired.
        let mut key = b"q\x01a\x03hud\x05\x00\x01\x01\x0a\x01\x00\x1c".to_vec();
        key.extend(quoted);
        key.extend(b"\x01\x00");
        let string = [b"q\x1d".as_slice(), quoted, b"\xff"].concat();
        let mut left = b"Z\x08\x00\x02ok".to_vec();
        left.extend(quoted);
        let mut number = b"Y\x0a\x08\x00\x04text\x00\x1c".to_vec();
        number.extend(quoted);
        number.extend(b"\x03\x00\x0cshadow_color\xff\x3f\x2f\x1f\x00\x00");
        // Two in a text's parts, of which azalea's error says nothing: the number, and the number
        // in a part before one with a colour that no repair is for.
        let parts = |last: &[u8]| {
            let mut packet =
                b"Z\x0a\x08\x00\x04text\x00\x00\x09\x00\x05extra\x0a\0\0\0\x02".to_vec();
            for more in [b"\x03\x00\x0cshadow_color\xff\x3f\x2f\x1f", last] {
                packet.extend(b"\x08\x00\x04text\x00\x1c");
                packet.extend(quoted);
                packet.extend(more);
                packet.push(0);
            }
            packet.push(0);
            packet
        };
        let parts = [parts(b""), parts(b"\x08\x00\x05color\x00\x03Bob")];
        let private = [
            "Bob_1234",
            "example",
            "66, 111, 98",
            "12636385",
            "4282331",
            "0x",
        ];

        let mut quotes = 0;
        tracing::subscriber::with_default(Faults, || {
            for packet in [key, string, left, number].into_iter().chain(parts) {
                let read: Result<ClientboundGamePacket, _> =
                    deserialize_packet(Ctx::default(), &mut Cursor::new(&packet));
                let error = read.unwrap_err();
                let error = error.to_string();
                quotes += usize::from(private.iter().any(|text| error.contains(text)));
                tracing::trace!(target: "azalea_protocol::read", "Reading packet with bytes: {packet:?}");
                tracing::error!(target: "azalea_client::plugins::connection", "Error reading packet: {error}");
            }
        });
        assert_eq!(quotes, 4, "azalea's errors quote the server");

        let path = std::env::temp_dir().join(format!("s5-hud-faults-{}", std::process::id()));
        let mut log = Log::new(File::create(&path).unwrap());
        let unreadable = UNREADABLE.lock().unwrap().clone();
        log.finish("it left after its time", &unreadable);
        let raw = fs::read_to_string(&path).unwrap();
        fs::remove_file(&path).unwrap();
        let records = records(&raw);
        let redactor = summary::redactor(&records, "AfkBot1", "mc.example.org");
        let summary = summary::write(&records, "AfkBot1", &redactor, 0);

        for (file, text) in [("raw log", &raw), ("summary", &summary)] {
            for private in private {
                assert!(!text.contains(private), "{private} in the {file}: {text}");
            }
        }
        for row in [
            "| server_data | a number out of its range | shadow_color | 1 | 1 |",
            "| set_action_bar_text | a number out of its range | shadow_color | 1 | 1 |",
            "| set_action_bar_text | an unknown variant | color | 1 | 0 |",
            "| set_action_bar_text | bytes left over |  | 1 | 0 |",
            "| set_score | a string that isn't UTF-8 |  | 1 | 0 |",
            "| set_score | an unknown key |  | 1 | 0 |",
        ] {
            assert!(summary.contains(row), "{row} not in {summary}");
        }
        assert_eq!(REPAIRED.lock().unwrap().len(), 2);
    }

    /// A server can send unreadable packets without an end. A second's worth of them is looked at,
    /// and every other one is only counted.
    #[test]
    fn a_flood_of_unreadable_packets_is_only_counted() {
        // An action bar of small texts, one of them with a dark shadow: it can be repaired.
        let mut packet = b"Z\x09\x0a\0\0\x08\x01\x08\x00\x04text\x00\x01a".to_vec();
        packet.extend(b"\x03\x00\x0cshadow_color\xff\0\0\0\x00");
        packet.extend(b"\x08\x00\x04text\x00\x01a\x00".repeat(2048));
        let line = format!("Reading packet with bytes: {packet:?}");
        let budget = Mutex::new(Budget {
            second: None,
            bytes: 0,
        });
        let look = |now, name: &str| {
            let mut fault = Fault {
                packet: name.to_owned(),
                kind: "azalea's",
                field: Some("extra"),
            };
            let read = look(&budget, now, &mut fault, &line);
            (fault.kind, fault.field, read.is_some())
        };
        let start = Instant::now();
        let most = A_SECOND / packet.len() + 1;

        for second in [0, 1, 60] {
            let at = |ms: u64| start + Duration::from_millis(1000 * second + ms);
            let seen: Vec<_> = (0..200)
                .map(|ms| look(at(ms), "set_action_bar_text"))
                .collect();

            let range = ("a number out of its range", Some("shadow_color"), true);
            let counted = ("too much to look at", None, false);
            let looked_at = seen.iter().filter(|seen| **seen == range).count();
            assert!(
                (1..=most).contains(&looked_at),
                "{looked_at}, not up to {most}"
            );
            assert!(seen[looked_at..].iter().all(|seen| *seen == counted));
            // One the tool has no repair for costs nothing, and its fault is known.
            let other = look(at(999), "level_chunk_with_light");
            assert_eq!(other, ("azalea's", Some("extra"), false));
        }
    }

    #[test]
    fn a_packets_bytes_are_read_from_its_trace_line() {
        assert_eq!(
            traced("Reading packet with bytes: [113, 0, 255]", 3),
            [113, 0, 255]
        );
        for line in ["Reading packet with bytes: [113, 0]...", "[113]", ""] {
            assert!(traced(line, 3).is_empty(), "{line}");
        }
    }

    /// At a join one packet holds all players, each with a skin of more than a kilobyte.
    #[test]
    fn the_tab_lists_packet_is_read_with_hundreds_of_players_in_it() {
        let line = format!("Reading packet with bytes: {:?}", vec![200_u8; 700_000]);
        assert_eq!(traced(&line, longest("player_info_update")).len(), 700_000);
        assert!(traced(&line, longest("set_score")).is_empty());
    }

    /// A session whose files are in a folder of its own.
    fn session(name: &str) -> Session {
        let folder = std::env::temp_dir().join(format!("s5-hud-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let raw = folder.join("raw.jsonl");
        Session {
            started: Instant::now(),
            seconds: 60,
            progress: Arc::default(),
            log: Arc::new(Mutex::new(Log::new(File::create(&raw).unwrap()))),
            raw,
            summary: folder.join("summary.md"),
            me: "AfkBot1".to_owned(),
            host: "mc.example.org".to_owned(),
            ended: Mutex::new(false),
        }
    }

    #[test]
    fn a_session_is_over_after_its_time_or_when_the_server_ends_it() {
        let session = session("over");
        let after = |seconds| session.over(session.started + Duration::from_secs(seconds));
        let over = |reason: &str| Some(reason.to_owned());
        assert_eq!(after(119), None);
        assert_eq!(after(120), over("it didn't get into the world in time"));

        session.progress.lock().unwrap().joined = Some(session.started + Duration::from_secs(100));
        assert_eq!(after(159), None);
        assert_eq!(after(160), over("it left after its time"));

        session.progress.lock().unwrap().ended = Some(Ended::Kicked(true));
        assert_eq!(after(101), over("the server kicked it"));
        fs::remove_dir_all(session.raw.parent().unwrap()).unwrap();
    }

    /// azalea reads packets until none is left, and nothing else on its thread gets a turn before.
    /// Here a frame that never ends stands in for a server that never stops sending: it comes
    /// before the one that would join, so nothing is connected to.
    #[test]
    fn a_session_ends_on_time_and_has_its_summary_while_azalea_still_reads() {
        let session = Session {
            seconds: 0,
            ..session("time")
        };
        session.progress.lock().unwrap().joined = Some(session.started);
        let session = Arc::new(session);
        let (left, leaves) = std::sync::mpsc::channel();
        let azaleas = Arc::clone(&session);
        thread::Builder::new()
            .stack_size(STACK)
            .spawn(move || {
                let mut app = app(&azaleas);
                app.add_systems(First, || {
                    loop {
                        thread::park();
                    }
                });
                let address = ResolvedAddr {
                    server: ServerAddr::try_from("127.0.0.1:1").unwrap(),
                    socket: ([127, 0, 0, 1], 1).into(),
                };
                let leave = move |result| left.send(result).unwrap();
                block_on(attend(
                    app,
                    Account::offline("AfkBot1"),
                    address,
                    &azaleas,
                    leave,
                ))
            })
            .unwrap();

        let result = leaves.recv_timeout(Duration::from_secs(20));

        assert_eq!(result, Ok(Ok(())), "it's still there");
        let summary = fs::read_to_string(&session.summary).unwrap();
        assert!(summary.contains("it left after its time"), "{summary}");
        fs::remove_dir_all(session.raw.parent().unwrap()).unwrap();
    }

    /// serde_json refuses what nests too deep, and the line can hold a name.
    #[test]
    fn a_line_of_the_raw_log_that_can_not_be_read_is_known_as_lost() {
        let deep = format!(
            "{{\"type\":\"player\",\"x\":{}{}}}",
            "[".repeat(200),
            "]".repeat(200)
        );
        let records = records(&format!("{{\"type\":\"start\"}}\n{deep}\n"));
        let types: Vec<&str> = records
            .iter()
            .filter_map(|record| record["type"].as_str())
            .collect();
        assert_eq!(types, ["start", "lost"]);
    }

    #[test]
    fn a_date_is_the_calendars() {
        assert_eq!(date(0), (1970, 1, 1));
        assert_eq!(date(11_016), (2000, 2, 29));
        assert_eq!(date(20_810), (2026, 12, 23));
    }
}
