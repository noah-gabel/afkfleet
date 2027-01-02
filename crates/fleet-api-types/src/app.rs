//! The desktop app's IPC types (Plan.md P8.4, ADR-0017): what the app's Rust
//! side and its UI exchange through Tauri commands. None of them crosses the
//! HTTP API, so the `OpenAPI` document leaves them out; `just gen` exports
//! them with the DTOs, and the UI never hand-writes them.
//!
//! - A failed command answers a [`CommandError`]. Its [`CommandErrorCode`]
//!   is a closed set, since the app's Rust side and its UI ship in one exe;
//!   a refusal from the server is `api`, with the server's own open code in
//!   [`ApiErrorDetails`].
//! - No type here holds a token: the client keeps the access and step tokens,
//!   the keychain the refresh token. A login's answer is only the step that
//!   follows ([`LoginStepResponse`]).
//! - The server profile goes in as a [`ServerProfileRequest`] and comes back
//!   as a [`ServerProfileView`]: the origin and the custom CA's fingerprints,
//!   never the CA's text.
//! - The live events reach the UI as [`LiveUpdateMessage`]s on the
//!   `watch_events` command's channel: the server's frames, why to fetch
//!   again, and why the socket went down with its wait; never the ticket or
//!   the token the socket spent.
//! - A bot's live view is one command: the page sends a [`LiveViewAct`] and
//!   asks for the next message again and again, so that nothing waits for a
//!   page that doesn't fetch it (ADR-0081). A message comes as bytes, inflated;
//!   everything else is a [`LiveViewNews`]. Never the ticket, the token or a
//!   close code.
//! - The live view's textures have a state of a few words and two numbers
//!   ([`TexturesStatus`]). No type has a place for a path, a file's name or
//!   an address, so neither side can name one to the other (ADR-0079).

use fleet_core::live_view::caps;
use garde::Validate;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::bots::BotResponse;
use crate::error::{ErrorCode, FieldError, MESSAGE_MAX_CHARS, REQUEST_ID_MAX_CHARS};
use crate::events::EventMessage;
use crate::ids::BotId;
use crate::live_view::{LiveViewRefusal, LiveViewStatus};
use crate::modes::{ModeStepRequest, ModeSteps};
use crate::open::Open;
use crate::script::{ModeScript, SCRIPT_SOURCE_MAX_BYTES};
use crate::text::BoundedText;

/// The most bytes of [`ServerProfileRequest::url`]: far more than any origin,
/// it only bounds the work before the URL is parsed.
pub const SERVER_URL_MAX_BYTES: usize = 2048;
/// The most bytes of [`ServerProfileRequest::ca_pem`]: fleet-client's
/// `CustomCa::MAX_BYTES`, which this crate can't name; the desktop crate
/// tests that both are equal.
pub const CA_PEM_MAX_BYTES: usize = 65_536;
/// The most bytes of [`ScriptCheckRequest::source`]: four times a script's
/// own limit, so a text past that limit is still checked and told so by
/// fleet-core's rule, and the work a check does stays bounded.
pub const SCRIPT_CHECK_MAX_BYTES: usize = 4 * SCRIPT_SOURCE_MAX_BYTES;
/// The most names in [`TexturePackRequest::states`]: as many as one picture
/// of the live view can have.
pub const TEXTURE_STATES_MAX: usize = caps::MAX_NAMES;
/// The most bytes of each name in [`TexturePackRequest::states`]: the live
/// view's own bound on a block state's name.
pub const TEXTURE_STATE_MAX_BYTES: usize = caps::MAX_NAME;

/// What went wrong with a command. The app's Rust side and its UI ship
/// together, so the UI knows every code; the server's code, which can grow,
/// is in `ApiErrorDetails::code`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum CommandErrorCode {
    /// The server can't be reached.
    Unreachable,
    /// The server's certificate was refused.
    Certificate,
    /// The server didn't answer in time.
    TimedOut,
    /// The server's answer was larger than the client reads.
    TooLarge,
    /// The server's answer isn't one the client understands.
    UnexpectedResponse,
    /// The server refused the request: [`CommandError::api`] says how.
    Api,
    /// There's no session: log in.
    NoSession,
    /// The command needs a pending login or 2FA step, and there's none.
    NoPendingStep,
    /// A session is already held: log out first.
    AlreadyLoggedIn,
    /// The keychain failed.
    Store,
    /// A refresh or a code step ended without an answer.
    Interrupted,
    /// No server is set up yet.
    NoServer,
    /// An input broke a rule: [`CommandError::fields`] lists them.
    InvalidInput,
    /// The server's address can't be used: [`CommandError::fields`] says why.
    InvalidServerUrl,
    /// The custom CA can't be used: [`CommandError::fields`] says why.
    InvalidCa,
    /// The connection to the server can't be set up.
    ClientBuild,
    /// The server profile can't be saved. Only after a server switch has
    /// logged out of the old server: the old profile stays, logged out.
    ProfileSave,
    /// The new server's stored session can't be removed from the keychain.
    /// Only after a server switch has logged out of the old server: the old
    /// profile stays, logged out.
    SessionDiscard,
    /// The server's link to Microsoft's sign-in page breaks the rule the app
    /// checks it with (ADR-0018): the start's answer, its code included, is
    /// dropped.
    InvalidVerificationLink,
    /// There's no checked link to Microsoft's sign-in page to open: no link
    /// was started since the last sign-in.
    NoVerificationLink,
    /// Windows couldn't open Microsoft's sign-in page.
    VerificationLinkOpen,
    /// The app's own call didn't reach the command. Only the UI produces
    /// this code, for a refusal from Tauri itself.
    Ipc,
    /// The update's manifest or its download couldn't be fetched from
    /// GitHub: no connection, a TLS failure, a timeout or another status
    /// (ADR-0022, S27).
    UpdateUnreachable,
    /// The update's manifest can't be read: not JSON, a newer release
    /// without a Windows entry, or a version that isn't one. A release that
    /// isn't newer is no update, whatever its platforms.
    UpdateManifest,
    /// The download failed its checks: its signature, the version it was
    /// signed for, or its size. Nothing was installed, and the live events
    /// watch kept running.
    UpdateInvalid,
    /// The install failed after the live events watch stopped: the downloaded
    /// installer couldn't be written or started, or its second check failed.
    /// The UI starts its watch again on this code alone (ADR-0022, S29).
    UpdateInstall,
    /// There's no checked update to install: check again first.
    NoUpdate,
    /// An update check or install is already running.
    UpdateBusy,
    /// A script's text couldn't be checked: the check failed or waited too
    /// long for the one before it. It says nothing about the script.
    ScriptCheck,
}

impl CommandErrorCode {
    /// Every code, in declaration order.
    pub const ALL: &'static [Self] = &[
        Self::Unreachable,
        Self::Certificate,
        Self::TimedOut,
        Self::TooLarge,
        Self::UnexpectedResponse,
        Self::Api,
        Self::NoSession,
        Self::NoPendingStep,
        Self::AlreadyLoggedIn,
        Self::Store,
        Self::Interrupted,
        Self::NoServer,
        Self::InvalidInput,
        Self::InvalidServerUrl,
        Self::InvalidCa,
        Self::ClientBuild,
        Self::ProfileSave,
        Self::SessionDiscard,
        Self::InvalidVerificationLink,
        Self::NoVerificationLink,
        Self::VerificationLinkOpen,
        Self::Ipc,
        Self::UpdateUnreachable,
        Self::UpdateManifest,
        Self::UpdateInvalid,
        Self::UpdateInstall,
        Self::NoUpdate,
        Self::UpdateBusy,
        Self::ScriptCheck,
    ];

    /// The code's fixed sentence: the same for every error with this code,
    /// never runtime data.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::Unreachable => "The server can't be reached.",
            Self::Certificate => "The server's certificate isn't trusted.",
            Self::TimedOut => "The server didn't answer in time.",
            Self::TooLarge => "The server's answer is too large.",
            Self::UnexpectedResponse => "The server's answer isn't one this app understands.",
            Self::Api => "The server refused the request.",
            Self::NoSession => "You're not logged in.",
            Self::NoPendingStep => "No login or 2FA step is pending. Start again.",
            Self::AlreadyLoggedIn => "You're already logged in. Log out first.",
            Self::Store => "The Windows Credential Manager failed.",
            Self::Interrupted => "The request ended without an answer. Try again.",
            Self::NoServer => "No server is set up yet.",
            Self::InvalidInput => "Some inputs are invalid.",
            Self::InvalidServerUrl => "The server's address can't be used.",
            Self::InvalidCa => "The CA certificates can't be used.",
            Self::ClientBuild => "The connection to the server can't be set up.",
            Self::ProfileSave => "The server profile can't be saved.",
            Self::SessionDiscard => {
                "The new server's old session can't be removed from the Windows Credential Manager."
            }
            Self::InvalidVerificationLink => "The server's sign-in link isn't Microsoft's page.",
            Self::NoVerificationLink => "There's no Microsoft page to open.",
            Self::VerificationLinkOpen => "Windows couldn't open Microsoft's page.",
            Self::Ipc => "The app couldn't run the request.",
            // The updater's, as the user approved them (ADR-0022, U33).
            Self::UpdateUnreachable => "GitHub can't be reached to get the update.",
            Self::UpdateManifest => "The update information from GitHub couldn't be read.",
            Self::UpdateInvalid => "The download couldn't be verified.",
            Self::UpdateInstall => "The installer couldn't be started.",
            Self::NoUpdate => "There's no update to install. Check again.",
            Self::UpdateBusy => "An update check or install is already running.",
            Self::ScriptCheck => "The script couldn't be checked.",
        }
    }
}

/// A failed command. Nothing in it holds a token, a URL or a raw body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CommandError {
    /// What went wrong.
    pub code: CommandErrorCode,
    /// The code's fixed sentence (`CommandErrorCode::message`).
    #[ts(type = "string")]
    pub message: BoundedText<MESSAGE_MAX_CHARS>,
    /// The server's refusal; only for `api`.
    // Boxed, so every `Result<_, CommandError>` stays small.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub api: Option<Box<ApiErrorDetails>>,
    /// The broken rules of `invalid_input`, `invalid_server_url` and
    /// `invalid_ca`, each naming the rule, never the value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub fields: Option<Vec<FieldError>>,
}

impl CommandError {
    /// An error with `code`'s fixed message.
    #[must_use]
    pub fn new(code: CommandErrorCode) -> Self {
        Self {
            code,
            message: BoundedText::new(code.message()),
            api: None,
            fields: None,
        }
    }

    /// An error with `code`'s fixed message and the rules `fields` broke.
    #[must_use]
    pub fn with_fields(code: CommandErrorCode, fields: Vec<FieldError>) -> Self {
        Self {
            fields: Some(fields),
            ..Self::new(code)
        }
    }

    /// The server's refusal, as `api`.
    #[must_use]
    pub fn api(details: ApiErrorDetails) -> Self {
        Self {
            api: Some(Box::new(details)),
            ..Self::new(CommandErrorCode::Api)
        }
    }
}

/// The server's refusal: its error envelope, with the status and the wait it
/// asks for. Code that branches on `ApiErrorDetails::code` keeps a default
/// branch that shows the message and the request ID, since a newer server
/// may send a code this version doesn't know (ADR-0015).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ApiErrorDetails {
    /// The HTTP status.
    pub status: u16,
    /// The server's error code.
    #[ts(as = "ErrorCode")]
    pub code: Open<ErrorCode>,
    /// The server's message, cleaned and capped.
    #[ts(type = "string")]
    pub message: BoundedText<MESSAGE_MAX_CHARS>,
    /// The request's ID, for the server's log.
    #[ts(type = "string")]
    pub request_id: BoundedText<REQUEST_ID_MAX_CHARS>,
    /// The fields a 422 refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub fields: Option<Vec<FieldError>>,
    /// How many seconds to wait before trying again: a 429's or a 503's
    /// `Retry-After`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub retry_after_secs: Option<u32>,
}

/// The longest version an update check passes on (ADR-0022, S27): a longer
/// one in the manifest is `update_manifest`.
pub const VERSION_MAX_CHARS: usize = 64;

/// The `check_update` command's answer (Plan.md P12.5; ADR-0022, U27, S27,
/// R21): this app's version, and whether a newer signed release waits. Only
/// versions cross: never a release's notes, date or download address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum UpdateCheck {
    /// Updates are off in this build: a debug or check build, which never
    /// asks GitHub.
    Off {
        /// This app's version.
        #[ts(type = "string")]
        current: BoundedText<VERSION_MAX_CHARS>,
    },
    /// No newer release.
    UpToDate {
        /// This app's version.
        #[ts(type = "string")]
        current: BoundedText<VERSION_MAX_CHARS>,
    },
    /// A newer release: `install_update` installs exactly this one.
    Available {
        /// This app's version.
        #[ts(type = "string")]
        current: BoundedText<VERSION_MAX_CHARS>,
        /// The release's version.
        #[ts(type = "string")]
        version: BoundedText<VERSION_MAX_CHARS>,
    },
}

/// The `app_version` command's answer (Plan.md P12.5; ADR-0022, U37): the
/// installed app's own version, read from the app itself with no network
/// call, so Profile, the login screen and the start screen can always show it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AppVersion {
    /// This app's version.
    #[ts(type = "string")]
    pub version: BoundedText<VERSION_MAX_CHARS>,
}

/// The `check_script` command's input: a scripted mode's text as the
/// editor holds it (Plan.md P15.25; ADR-0045). It may be another Admin's
/// shared script, so it's untrusted: the app's Rust side only compiles it,
/// never runs it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Validate, TS)]
#[serde(deny_unknown_fields)]
pub struct ScriptCheckRequest {
    /// The script's text.
    #[garde(length(bytes, max = SCRIPT_CHECK_MAX_BYTES))]
    pub source: String,
}

/// The `check_script` command's answer: the first problem the server's own
/// check at save would find in the text, or none. The server stays the
/// judge: it checks again at save.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ScriptCheck {
    /// The problem, at `script.source` with its line and column when it has
    /// a place, worded as the server's 422 words it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub problem: Option<FieldError>,
    /// The script API level the server would stamp the text with: the
    /// lowest that runs it, from 1 to the newest; 0 with a problem (Plan.md
    /// P16.15, P17.25).
    pub level: u8,
    /// Why it needs its level, each once: none at level 1. Declared signs,
    /// which aren't in the text, need level 2 too; the editor adds them.
    pub needs: Vec<ScriptNeed>,
}

/// Why a script needs a script API level above 1: what of a newer level's
/// it uses (Plan.md P16.15, P17.25; ADR-0052, G1; ADR-0058, S7). The editor
/// says it in words beside the level, so an author knows the mode needs
/// agents that run it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ScriptNeed {
    /// `inventory` or `menu`, or a screen's hook.
    Menus,
    /// `sign` or `on_sign_open`.
    Signs,
    /// `clock`.
    Clock,
    /// `bot.name`.
    BotName,
    /// `menu.shift_click_all`: level 3's.
    ShiftClickAll,
}

impl From<fleet_script::LevelReason> for ScriptNeed {
    fn from(reason: fleet_script::LevelReason) -> Self {
        match reason {
            fleet_script::LevelReason::Menus => Self::Menus,
            fleet_script::LevelReason::Signs => Self::Signs,
            fleet_script::LevelReason::Clock => Self::Clock,
            fleet_script::LevelReason::BotName => Self::BotName,
            fleet_script::LevelReason::ShiftClickAll => Self::ShiftClickAll,
        }
    }
}

/// The `convert_to_script` command's input: a step mode's steps as the
/// mode editor holds them (Plan.md P15.27; ADR-0046). A chat step can hold
/// a password, so it's a direct call, never a cached one; the app's Rust
/// side converts it and stores nothing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Validate, TS)]
#[serde(deny_unknown_fields)]
pub struct ScriptConvertRequest {
    /// The steps, under the server's rules for a mode's steps, each broken
    /// one answered at its field as the server's 422 would be.
    #[garde(dive)]
    #[ts(as = "Vec<ModeStepRequest>")]
    pub steps: ModeSteps,
}

/// The `convert_to_script` command's answer: the script the steps make,
/// with what it does differently, or why the steps can't be one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ScriptConversion {
    /// The scripted mode's body, as the mode editor reads a mode its viewer
    /// may edit: each declared message whole. None with a `problem`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub script: Option<ModeScript>,
    /// What the script does differently, by step.
    pub notes: Vec<ConversionNote>,
    /// Why the steps can't be a script: a chat step's text a mode can't
    /// declare, at its `message`, or more timers than a script has, at
    /// `steps`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub problem: Option<FieldError>,
}

/// The textures of the person's own Minecraft, as the app has them on this PC
/// (P18.9; ADR-0079): what `textures` and `change_textures` answer. Nothing in it
/// says where a file is or was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TexturesStatus {
    /// The one Minecraft version whose client jar the app reads. The page's
    /// type takes a version's numbers alone, so that no text fits in here.
    #[ts(type = "`${number}.${number}`")]
    pub minecraft: BoundedText<VERSION_MAX_CHARS>,
    /// How many bytes the jar has, which is what a download takes.
    pub download_bytes: u32,
    /// How things stand.
    pub now: TexturesState,
}

/// What the person wants done about the textures: the `change_textures`
/// command's input, a word and nothing else. Each but `accept` and `decline`
/// needs a yes that gave no textures, and does nothing otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum TexturesChange {
    /// Yes to the app's question: look for the jar at the launchers' known
    /// places. Behind a failure it looks again.
    Accept,
    /// No: end a download, and remove what's kept.
    Decline,
    /// Download the jar from Mojang. Only ever on the person's click.
    Download,
    /// End the download. Everything is as it was before it.
    CancelDownload,
    /// Open Windows' dialog for the jar. Which file it was, the page never
    /// learns.
    ChooseFile,
}

/// How things stand with the textures. The live view draws with them only in
/// `ready`, and in plain colours otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum TexturesState {
    /// The app hasn't asked yet, and has looked at nothing.
    NotAsked,
    /// The person doesn't want them; nothing of them is kept.
    Declined,
    /// A jar is being looked for, checked or unpacked: seconds at most.
    Looking,
    /// The jar is being downloaded from Mojang, which can be cancelled.
    Downloading {
        /// How many of `download_bytes` have come.
        done_bytes: u32,
    },
    /// The textures are there.
    Ready,
    /// The person wants them, and there are none.
    Failed {
        /// Why the last try gave none.
        why: TexturesFailure,
    },
}

/// Why there are no textures. Each is about the last thing that was tried.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum TexturesFailure {
    /// No launcher the app knows has the jar on this PC.
    NotFound,
    /// What's there isn't the client jar of this version, or was changed.
    NotTheJar,
    /// The file couldn't be read.
    Unreadable,
    /// Mojang's server couldn't be reached, sent something else than the jar,
    /// or took too long.
    Unreachable,
    /// What Mojang's server sent isn't the jar the app knows.
    WrongDownload,
    /// The app couldn't write to its own folder.
    NotSaved,
}

/// The `texture_pack` command's input: the block states the live view needs
/// pictures for, as the agent named them. They come from a Minecraft server,
/// so they're untrusted: each is looked up by name and never opened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Validate, TS)]
#[serde(deny_unknown_fields)]
pub struct TexturePackRequest {
    /// The names, such as `minecraft:oak_log[axis=y]`. The pack has one record
    /// for each, in this order.
    #[garde(
        length(max = TEXTURE_STATES_MAX),
        inner(length(bytes, max = TEXTURE_STATE_MAX_BYTES))
    )]
    pub states: Vec<String>,
}

/// Something a converted step does differently in a script (ADR-0046).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ConversionNote {
    /// The step's place in the request's steps, from 0.
    pub step: u8,
    /// What's different.
    pub kind: ConversionNoteKind,
    /// The other step, for `shares_limit`: its place, from 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub other: Option<u8>,
    /// For `slower` and `shares_limit`: the shortest time between two runs
    /// in a script, in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub every_ms: Option<u32>,
}

/// What a converted step does differently. Closed: the app's Rust side and
/// its UI ship together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ConversionNoteKind {
    /// A swing is a left click: skipped while the crosshair is on an
    /// entity, which a click would hit.
    SwingSkipsEntities,
    /// It repeats no faster than `every_ms`, a script's shortest for it.
    Slower,
    /// A held right button uses again every 4 game ticks with an item that
    /// isn't used over time.
    HoldRepeats,
    /// A gap between two runs is at most 24 hours.
    GapCapped,
    /// It and step `other` share a limit: a run within `every_ms` of the
    /// other's is refused.
    SharesLimit,
}

/// What the `set_window_theme` command takes: the user's theme choice, for
/// the native title bar (ADR-0020, U85, S94). Closed: anything else is
/// refused before the command runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum WindowTheme {
    /// The light theme, whatever Windows says.
    Light,
    /// The dark theme, whatever Windows says.
    Dark,
    /// Whatever Windows says.
    Windows,
}

/// Which step follows the password.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum LoginStepKind {
    /// A code from the authenticator app, or a recovery code: `login_mfa`.
    MfaRequired,
    /// The user has no 2FA yet: `mfa_enroll`, `mfa_confirm`, then log in
    /// again.
    SetupRequired,
}

/// The `login` command's answer: the step that follows. Its token stays in
/// the app's Rust side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LoginStepResponse {
    /// What comes next.
    pub step: LoginStepKind,
    /// How many seconds the step has left: restart the login once it's out,
    /// since an expired step answers like a wrong code.
    pub expires_in: u32,
}

/// Whether a bot should run: one of the two words the `set_bot_running`
/// command takes. Any other is refused before the command runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum BotRunAct {
    /// The bot should run.
    Start,
    /// The bot should be stopped.
    Stop,
}

/// What a bot is sent: one of the three words the `send_bot_lifecycle`
/// command takes. Any other is refused before the command runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum BotLifecycleAct {
    /// Its run is restarted by its agent.
    Restart,
    /// A failed bot tries again.
    Reset,
    /// A paused bot joins again.
    Resume,
}

/// What a `send_bot_lifecycle` command did, as the server's status said
/// (ADR-0020, S73). Closed: the app's Rust side and its UI ship together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum BotCommandEffect {
    /// 202: sent to the bot's agent; its state changes when the agent
    /// reports back.
    Sent,
    /// 200: the bot runs nowhere, and its stored Paused or Failed state was
    /// cleared; no agent was involved.
    Cleared,
}

/// The `send_bot_lifecycle` command's answer: the bot as it reads after the
/// call, and what the call did (ADR-0020, S73).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct BotCommandResponse {
    /// The bot, as `GET /bots/{id}` shows it to the caller after the call.
    pub bot: BotResponse,
    /// What the call did.
    pub effect: BotCommandEffect,
}

/// The `mfa_reset` command's answer: the setup step for `mfa_enroll` and
/// `mfa_confirm` has started.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SetupStepResponse {
    /// How many seconds the setup step has left.
    pub expires_in: u32,
}

/// The `logout` command's answer. The session always ends in the app; this
/// says whether the server confirmed it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "server", rename_all = "snake_case")]
pub enum LogoutResponse {
    /// The server ended the session too, or there was none.
    Ended,
    /// The server couldn't be told: its session lives on until it expires.
    Unconfirmed {
        /// Why the server couldn't be told.
        error: CommandError,
    },
}

/// The `set_server_profile` command's input: the server's address and,
/// optionally, the CA its certificate comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Validate, TS)]
#[serde(deny_unknown_fields)]
pub struct ServerProfileRequest {
    /// The server's origin, such as `https://example.com`.
    #[garde(length(bytes, max = SERVER_URL_MAX_BYTES))]
    pub url: String,
    /// The custom CA's certificates as PEM; without it, the system's roots
    /// are trusted.
    #[garde(length(bytes, max = CA_PEM_MAX_BYTES))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ca_pem: Option<String>,
}

/// The server profile as the UI shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ServerProfileView {
    /// The server's origin, such as `https://example.com/`.
    pub url: String,
    /// The custom CA, when the profile has one; the system's roots otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub custom_ca: Option<CustomCaView>,
}

/// A profile's custom CA, as the UI shows it: never its text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CustomCaView {
    /// How many certificates it holds.
    pub certificates: u32,
    /// Each certificate's SHA-256 fingerprint over its DER, in file order,
    /// as uppercase hex pairs joined by colons, as openssl prints them.
    pub fingerprints: Vec<String>,
}

/// The `set_server_profile` command's answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "change", rename_all = "snake_case")]
pub enum ServerProfileResponse {
    /// The profile was already this one: nothing changed, and the session
    /// is kept.
    #[serde(rename = "none")]
    Unchanged {
        /// The profile.
        profile: ServerProfileView,
    },
    /// The app now uses this profile. Any session with the old server was
    /// logged out first.
    Switched {
        /// The new profile.
        profile: ServerProfileView,
        /// How the old session's logout went.
        logout: LogoutResponse,
    },
}

/// The `server_profile` command's answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ServerProfileState {
    /// No server is set up yet.
    #[serde(rename = "none")]
    NotSet,
    /// The app uses this profile.
    Set {
        /// The profile.
        profile: ServerProfileView,
    },
    /// The saved profile can't be used: set the server up again.
    Unreadable {
        /// What's wrong with it.
        reason: ProfileUnreadable,
    },
}

/// What's wrong with a saved server profile. It never repeats the file's
/// content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ProfileUnreadable {
    /// The file can't be read, or it's larger than a profile can be.
    Io,
    /// It isn't a profile's JSON.
    Json,
    /// It's from a version of the app this one doesn't know.
    Version,
    /// Its server address can't be used.
    Url,
    /// Its custom CA can't be used.
    Ca,
    /// The connection can't be set up with it.
    Client,
}

/// One update on the `watch_events` command's channel: what the live events
/// socket says next (Plan.md P11.8; ADR-0020, S59). No token and no ticket
/// is in it: the client spends both inside itself.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "update", rename_all = "snake_case")]
pub enum LiveUpdateMessage {
    /// Fetch everything shown: after every `ready`, a `resync`, or a frame
    /// that didn't read. It supersedes the events before it.
    Refetch {
        /// Why.
        reason: LiveRefetchReason,
    },
    /// An event of a kind this version knows.
    Event {
        /// The event, as the server built it for this viewer.
        // Boxed, so the other updates stay small.
        event: Box<EventMessage>,
    },
    /// The socket is down; it connects again once `retry_in_secs` passed.
    Disconnected {
        /// Why.
        disconnect: LiveDisconnect,
        /// Seconds until the next connect, rounded up: 0 for the reconnect
        /// an access token's end asks for, which no one needs to see.
        retry_in_secs: u32,
    },
}

/// Why everything is to be fetched again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum LiveRefetchReason {
    /// The socket is live: it says `ready` after every connect.
    Ready,
    /// The server says some events didn't reach this socket.
    Resync,
    /// A frame didn't read, so one may have been missed.
    Unreadable,
}

/// Why the live events socket went down.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum LiveDisconnect {
    /// The server closed it, with this code, or without one.
    Closed {
        /// The close code.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        code: Option<u16>,
    },
    /// The connection went without a close, or broke the protocol.
    Lost,
    /// No frame came in time: the server is taken for gone.
    Silent,
    /// A connect failed: its ticket's request, or its upgrade.
    NotOpened {
        /// What failed, as any command's error says it.
        error: CommandError,
    },
}

/// What the page asks of the `live_view` command (Plan.md P18.9; ADR-0081).
/// The app holds one view at a time: opening another ends it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "act", rename_all = "snake_case")]
pub enum LiveViewAct {
    /// Open a bot's view: `opened` or `refused` answers it.
    Open(LiveViewOpening),
    /// The view's next message as bytes, or what else happened. It waits a
    /// while for one, and the page asks again as soon as it has read the
    /// answer: a view nobody asks for its messages ends as `idle`. So the
    /// page goes on asking while its window is out of sight, until it closes
    /// the view itself: a hidden window alone never ends one.
    Next(LiveViewNumber),
    /// Ask for a new picture from its beginning: what came couldn't be read or
    /// drawn. `done` answers it.
    Picture(LiveViewNumber),
    /// End the view. `done` answers it, also when it had ended already.
    Close(LiveViewNumber),
}

/// Which bot's live view to open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct LiveViewOpening {
    /// The bot.
    #[ts(as = "String")]
    pub bot_id: BotId,
    /// Whether to end the view this person has open elsewhere.
    pub take_over: bool,
}

/// Which view an act is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct LiveViewNumber {
    /// The number `opened` named.
    pub view: u32,
}

/// What the `live_view` command answers where it answers no message's bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "news", rename_all = "snake_case")]
pub enum LiveViewNews {
    /// The view is open.
    Opened {
        /// Its number, which every later act names. An older view's number is
        /// never used again.
        view: u32,
    },
    /// The act is done.
    Done,
    /// Nothing happened for a while: ask again.
    Quiet,
    /// How the view stands now.
    Status {
        /// The server's own word.
        status: LiveViewStatus,
    },
    /// There's no view, or none any more, since the bot moved. A reason this
    /// version doesn't know means "not now".
    Refused {
        /// Why.
        #[ts(as = "LiveViewRefusal")]
        why: Open<LiveViewRefusal>,
    },
    /// The socket is down and comes back by itself. What is shown stays until
    /// the next picture.
    Reconnecting {
        /// Seconds until the next try, rounded up: 0 for the one an access
        /// token's end asks for, which no one needs to see.
        retry_in_secs: u32,
    },
    /// The app's window went out of sight, or came back. The view goes on
    /// either way, as long as the page goes on asking; whether and when a
    /// hidden one is closed is the page's to decide.
    Window {
        /// Whether it can be seen.
        shown: bool,
    },
    /// The view is over, and doesn't come back by itself.
    Ended {
        /// Why.
        why: LiveViewEnd,
    },
}

/// Why a live view is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum LiveViewEnd {
    /// The page closed it, or opened another.
    Closed,
    /// The same person opened a view elsewhere.
    TakenOver,
    /// The person may no longer watch this bot, or it's gone.
    NotAllowed,
    /// The connection was too slow for the view.
    TooSlow,
    /// Nobody asked for its messages for a while: the PC slept, or the page
    /// hung. Nothing is wrong, and the page opens it again by itself. The
    /// app's own word: no server sends it.
    Idle,
    /// The session ended.
    SignedOut,
    /// The app and the server didn't understand each other.
    Failed,
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use serde_json::json;

    use super::*;
    use crate::events::EventMessageKind;
    use crate::live_view::LiveViewLacks;

    #[test]
    fn a_script_check_request_takes_its_source_up_to_four_times_a_scripts_limit_and_nothing_else() {
        let at_most: ScriptCheckRequest =
            serde_json::from_value(json!({ "source": "x".repeat(SCRIPT_CHECK_MAX_BYTES) }))
                .unwrap();
        let past: ScriptCheckRequest =
            serde_json::from_value(json!({ "source": "x".repeat(SCRIPT_CHECK_MAX_BYTES + 1) }))
                .unwrap();

        assert_eq!(SCRIPT_CHECK_MAX_BYTES, 65_536);
        assert!(at_most.validate().is_ok());
        assert!(past.validate().is_err());
        assert!(
            serde_json::from_value::<ScriptCheckRequest>(json!({ "source": "", "api": 1 }))
                .is_err()
        );
    }

    #[test]
    fn a_texture_pack_request_takes_the_live_views_own_bounds_and_nothing_else() {
        let request = |count: usize, bytes: usize| TexturePackRequest {
            states: vec!["x".repeat(bytes); count],
        };

        assert_eq!((TEXTURE_STATES_MAX, TEXTURE_STATE_MAX_BYTES), (49_152, 256));
        assert!(request(TEXTURE_STATES_MAX, 1).validate().is_ok());
        assert!(request(TEXTURE_STATES_MAX + 1, 1).validate().is_err());
        assert!(request(1, TEXTURE_STATE_MAX_BYTES).validate().is_ok());
        let long = request(2, TEXTURE_STATE_MAX_BYTES + 1).validate();
        assert!(long.unwrap_err().to_string().contains("states[1]"));
        let with_a_path = json!({ "states": [], "path": "x" });
        assert!(serde_json::from_value::<TexturePackRequest>(with_a_path).is_err());
    }

    #[test]
    fn a_change_of_the_textures_is_one_of_five_words() {
        for (word, change) in [
            ("accept", TexturesChange::Accept),
            ("decline", TexturesChange::Decline),
            ("download", TexturesChange::Download),
            ("cancel_download", TexturesChange::CancelDownload),
            ("choose_file", TexturesChange::ChooseFile),
        ] {
            let read = serde_json::from_value::<TexturesChange>(json!(word)).unwrap();
            assert_eq!(read, change);
        }
        for other in [json!("Accept"), json!(true), json!({ "choose_file": "x" })] {
            assert!(serde_json::from_value::<TexturesChange>(other).is_err());
        }
    }

    #[test]
    fn an_act_on_a_bot_is_one_of_its_commands_own_words() {
        let run = |word| serde_json::from_value::<BotRunAct>(word);
        let lifecycle = |word| serde_json::from_value::<BotLifecycleAct>(word);

        assert_eq!(run(json!("start")).unwrap(), BotRunAct::Start);
        assert_eq!(run(json!("stop")).unwrap(), BotRunAct::Stop);
        for (word, act) in [
            ("restart", BotLifecycleAct::Restart),
            ("reset", BotLifecycleAct::Reset),
            ("resume", BotLifecycleAct::Resume),
        ] {
            assert_eq!(lifecycle(json!(word)).unwrap(), act);
            assert!(run(json!(word)).is_err(), "{word} is the other command's");
        }
        for other in [
            json!("Start"),
            json!("delete"),
            json!(""),
            json!(0),
            json!(null),
            json!(["start"]),
            json!({ "start": "x" }),
            json!({ "restart": { "id": "x" } }),
        ] {
            assert!(run(other.clone()).is_err(), "{other}");
            assert!(lifecycle(other.clone()).is_err(), "{other}");
        }
    }

    /// A number or a word in every place, and nothing that could hold a path,
    /// an address or a file's name.
    #[test]
    fn what_the_textures_commands_answer_is_words_of_ours_and_numbers() {
        let status = |now| TexturesStatus {
            minecraft: BoundedText::new("26.4.1"),
            download_bytes: 42,
            now,
        };
        let now = |state| serde_json::to_value(status(state)).unwrap()["now"].clone();

        assert_eq!(
            serde_json::to_value(status(TexturesState::NotAsked)).unwrap(),
            json!({ "minecraft": "26.4.1", "download_bytes": 42, "now": { "state": "not_asked" } })
        );
        assert_eq!(now(TexturesState::Declined), json!({ "state": "declined" }));
        assert_eq!(now(TexturesState::Looking), json!({ "state": "looking" }));
        assert_eq!(
            now(TexturesState::Downloading { done_bytes: 7 }),
            json!({ "state": "downloading", "done_bytes": 7 })
        );
        assert_eq!(now(TexturesState::Ready), json!({ "state": "ready" }));
        for (why, word) in [
            (TexturesFailure::NotFound, "not_found"),
            (TexturesFailure::NotTheJar, "not_the_jar"),
            (TexturesFailure::Unreadable, "unreadable"),
            (TexturesFailure::Unreachable, "unreachable"),
            (TexturesFailure::WrongDownload, "wrong_download"),
            (TexturesFailure::NotSaved, "not_saved"),
        ] {
            assert_eq!(
                now(TexturesState::Failed { why }),
                json!({ "state": "failed", "why": word })
            );
        }
    }

    #[test]
    fn every_reason_a_script_needs_its_level_is_a_need_of_the_same_name() {
        for reason in fleet_script::LevelReason::ALL {
            assert_eq!(
                serde_json::to_value(ScriptNeed::from(reason)).unwrap(),
                json!(reason.as_str())
            );
        }
    }

    #[test]
    fn a_script_checks_answer_holds_its_problem_or_leaves_it_out_and_its_level_with_why() {
        let clean = ScriptCheck {
            problem: None,
            level: 2,
            needs: vec![ScriptNeed::Menus, ScriptNeed::BotName],
        };
        let problem = ScriptCheck {
            problem: Some(FieldError::new("script.source", "nope").at_place(Some(2), Some(3))),
            level: 0,
            needs: Vec::new(),
        };

        assert_eq!(
            serde_json::to_value(&clean).unwrap(),
            json!({ "level": 2, "needs": ["menus", "bot_name"] })
        );
        assert_eq!(
            serde_json::to_value(&problem).unwrap(),
            json!({
                "problem": { "path": "script.source", "message": "nope", "line": 2, "column": 3 },
                "level": 0,
                "needs": []
            })
        );
        assert_eq!(
            serde_json::from_value::<ScriptCheck>(serde_json::to_value(&problem).unwrap()).unwrap(),
            problem
        );
    }

    const WATCHED: &str = "0190a5b0-0000-7000-8000-000000000001";

    #[test]
    fn each_act_of_a_live_view_is_tagged_and_reads_back() {
        let acts = [
            (
                LiveViewAct::Open(LiveViewOpening {
                    bot_id: serde_json::from_value(json!(WATCHED)).unwrap(),
                    take_over: true,
                }),
                json!({ "act": "open", "bot_id": WATCHED, "take_over": true }),
            ),
            (
                LiveViewAct::Next(LiveViewNumber { view: 7 }),
                json!({ "act": "next", "view": 7 }),
            ),
            (
                LiveViewAct::Picture(LiveViewNumber { view: 7 }),
                json!({ "act": "picture", "view": 7 }),
            ),
            (
                LiveViewAct::Close(LiveViewNumber { view: 7 }),
                json!({ "act": "close", "view": 7 }),
            ),
        ];

        for (act, expected) in acts {
            assert_eq!(serde_json::to_value(act).unwrap(), expected);
            let read: LiveViewAct = serde_json::from_value(expected).unwrap();
            assert_eq!(read, act);
        }
    }

    #[test]
    fn an_act_of_a_live_view_takes_nothing_else() {
        for refused in [
            json!({ "act": "open", "bot_id": WATCHED }),
            json!({ "act": "open", "bot_id": "AfkBot1", "take_over": false }),
            json!({ "act": "next" }),
            json!({ "act": "next", "view": -1 }),
            json!({ "act": "next", "view": 7, "url": "https://example.com" }),
            json!({ "act": "ticket", "view": 7 }),
        ] {
            assert!(
                serde_json::from_value::<LiveViewAct>(refused.clone()).is_err(),
                "{refused}"
            );
        }
    }

    #[test]
    fn each_news_of_a_live_view_is_tagged_and_reads_back() {
        let status = LiveViewStatus {
            no_picture: true,
            lacks: LiveViewLacks::Unreadable.into(),
        };
        let news = [
            (
                LiveViewNews::Opened { view: 7 },
                json!({ "news": "opened", "view": 7 }),
            ),
            (LiveViewNews::Done, json!({ "news": "done" })),
            (LiveViewNews::Quiet, json!({ "news": "quiet" })),
            (
                LiveViewNews::Status { status },
                json!({
                    "news": "status",
                    "status": { "no_picture": true, "lacks": "unreadable" }
                }),
            ),
            (
                LiveViewNews::Refused {
                    why: LiveViewRefusal::Elsewhere.into(),
                },
                json!({ "news": "refused", "why": "elsewhere" }),
            ),
            (
                LiveViewNews::Refused {
                    why: Open::recorded("the_moon_is_full"),
                },
                json!({ "news": "refused", "why": "the_moon_is_full" }),
            ),
            (
                LiveViewNews::Reconnecting { retry_in_secs: 3 },
                json!({ "news": "reconnecting", "retry_in_secs": 3 }),
            ),
            (
                LiveViewNews::Window { shown: false },
                json!({ "news": "window", "shown": false }),
            ),
        ];
        let ends = [
            (LiveViewEnd::Closed, "closed"),
            (LiveViewEnd::TakenOver, "taken_over"),
            (LiveViewEnd::NotAllowed, "not_allowed"),
            (LiveViewEnd::TooSlow, "too_slow"),
            (LiveViewEnd::Idle, "idle"),
            (LiveViewEnd::SignedOut, "signed_out"),
            (LiveViewEnd::Failed, "failed"),
        ]
        .map(|(why, name)| {
            (
                LiveViewNews::Ended { why },
                json!({ "news": "ended", "why": name }),
            )
        });

        for (news, expected) in news.into_iter().chain(ends) {
            assert_eq!(serde_json::to_value(&news).unwrap(), expected);
            let read: LiveViewNews = serde_json::from_value(expected).unwrap();
            assert_eq!(read, news);
        }
    }

    #[test]
    fn a_window_theme_is_one_of_three_words_and_nothing_else() {
        for (word, theme) in [
            ("light", WindowTheme::Light),
            ("dark", WindowTheme::Dark),
            ("windows", WindowTheme::Windows),
        ] {
            assert_eq!(
                serde_json::from_value::<WindowTheme>(json!(word)).unwrap(),
                theme
            );
        }
        for word in ["Dark", "system", ""] {
            assert!(serde_json::from_value::<WindowTheme>(json!(word)).is_err());
        }
    }

    #[test]
    fn a_bot_commands_answer_says_what_it_did_in_snake_case() {
        let json = json!({
            "bot": {
                "id": "018bcfe5-6800-7202-8202-020202020202",
                "account": {
                    "id": "018bcfe5-6800-7101-8101-010101010101",
                    "name": "AfkBot1",
                    "kind": "offline",
                    "edition": "java",
                    "status": "active",
                    "level": "control",
                    "leavable": true
                },
                "mode_id": "01a14202-2800-7000-8000-000000000001",
                "desired_state": "running",
                "status": { "kind": "reported", "state": "paused", "reason": "duplicate_login" }
            },
            "effect": "sent"
        });

        let answer: BotCommandResponse = serde_json::from_value(json.clone()).unwrap();

        assert_eq!(answer.effect, BotCommandEffect::Sent);
        assert_eq!(serde_json::to_value(&answer).unwrap(), json);
        assert_eq!(
            serde_json::to_value(BotCommandEffect::Cleared).unwrap(),
            json!("cleared")
        );
    }

    /// Each code's position, through an exhaustive match: a new variant
    /// doesn't compile until it's added here, and then the test below fails
    /// until it's in `ALL` too.
    fn index(code: CommandErrorCode) -> usize {
        match code {
            CommandErrorCode::Unreachable => 0,
            CommandErrorCode::Certificate => 1,
            CommandErrorCode::TimedOut => 2,
            CommandErrorCode::TooLarge => 3,
            CommandErrorCode::UnexpectedResponse => 4,
            CommandErrorCode::Api => 5,
            CommandErrorCode::NoSession => 6,
            CommandErrorCode::NoPendingStep => 7,
            CommandErrorCode::AlreadyLoggedIn => 8,
            CommandErrorCode::Store => 9,
            CommandErrorCode::Interrupted => 10,
            CommandErrorCode::NoServer => 11,
            CommandErrorCode::InvalidInput => 12,
            CommandErrorCode::InvalidServerUrl => 13,
            CommandErrorCode::InvalidCa => 14,
            CommandErrorCode::ClientBuild => 15,
            CommandErrorCode::ProfileSave => 16,
            CommandErrorCode::SessionDiscard => 17,
            CommandErrorCode::InvalidVerificationLink => 18,
            CommandErrorCode::NoVerificationLink => 19,
            CommandErrorCode::VerificationLinkOpen => 20,
            CommandErrorCode::Ipc => 21,
            CommandErrorCode::UpdateUnreachable => 22,
            CommandErrorCode::UpdateManifest => 23,
            CommandErrorCode::UpdateInvalid => 24,
            CommandErrorCode::UpdateInstall => 25,
            CommandErrorCode::NoUpdate => 26,
            CommandErrorCode::UpdateBusy => 27,
            CommandErrorCode::ScriptCheck => 28,
        }
    }

    const CODES: usize = 29;

    fn details() -> ApiErrorDetails {
        ApiErrorDetails {
            status: 429,
            code: ErrorCode::RateLimited.into(),
            message: BoundedText::new(ErrorCode::RateLimited.message()),
            request_id: BoundedText::new("01900000-0000-7000-8000-000000000009"),
            fields: None,
            retry_after_secs: Some(30),
        }
    }

    fn view() -> ServerProfileView {
        ServerProfileView {
            url: "https://example.com/".to_owned(),
            custom_ca: None,
        }
    }

    #[test]
    fn all_lists_every_code_exactly_once() {
        let mut seen = [0_u8; CODES];
        for code in CommandErrorCode::ALL {
            seen[index(*code)] += 1;
        }

        assert_eq!(CommandErrorCode::ALL.len(), CODES);
        assert_eq!(seen, [1; CODES]);
    }

    #[test]
    fn every_code_has_its_own_fixed_sentence() {
        let messages: BTreeSet<&str> = CommandErrorCode::ALL
            .iter()
            .map(|code| code.message())
            .collect();

        assert_eq!(messages.len(), CODES, "{messages:?}");
        assert!(messages.iter().all(|message| message.ends_with('.')));
    }

    #[test]
    fn the_wire_names_are_snake_case() {
        let names: Vec<_> = [
            CommandErrorCode::TimedOut,
            CommandErrorCode::UnexpectedResponse,
            CommandErrorCode::InvalidServerUrl,
            CommandErrorCode::InvalidVerificationLink,
            CommandErrorCode::NoVerificationLink,
            CommandErrorCode::VerificationLinkOpen,
            CommandErrorCode::Ipc,
        ]
        .iter()
        .map(|code| serde_json::to_value(code).unwrap())
        .collect();

        assert_eq!(
            names,
            [
                json!("timed_out"),
                json!("unexpected_response"),
                json!("invalid_server_url"),
                json!("invalid_verification_link"),
                json!("no_verification_link"),
                json!("verification_link_open"),
                json!("ipc")
            ]
        );
    }

    /// The updater's codes and their sentences, as the user approved them
    /// (ADR-0022, U33, R21): the UI shows them after its own lead-in.
    #[test]
    fn the_updaters_codes_have_their_wire_names_and_approved_sentences() {
        let codes = [
            (
                CommandErrorCode::UpdateUnreachable,
                "update_unreachable",
                "GitHub can't be reached to get the update.",
            ),
            (
                CommandErrorCode::UpdateManifest,
                "update_manifest",
                "The update information from GitHub couldn't be read.",
            ),
            (
                CommandErrorCode::UpdateInvalid,
                "update_invalid",
                "The download couldn't be verified.",
            ),
            (
                CommandErrorCode::UpdateInstall,
                "update_install",
                "The installer couldn't be started.",
            ),
            (
                CommandErrorCode::NoUpdate,
                "no_update",
                "There's no update to install. Check again.",
            ),
            (
                CommandErrorCode::UpdateBusy,
                "update_busy",
                "An update check or install is already running.",
            ),
        ];

        for (code, name, sentence) in codes {
            assert_eq!(serde_json::to_value(code).unwrap(), json!(name));
            assert_eq!(code.message(), sentence);
        }
    }

    /// An update check crosses as its state and the versions alone: never a
    /// release's notes, date or download address (ADR-0022, S27, R21).
    #[test]
    fn an_update_check_crosses_as_its_state_and_versions_alone() {
        let current = || BoundedText::new("0.1.0");

        assert_eq!(
            serde_json::to_value(UpdateCheck::Off { current: current() }).unwrap(),
            json!({ "state": "off", "current": "0.1.0" })
        );
        assert_eq!(
            serde_json::to_value(UpdateCheck::UpToDate { current: current() }).unwrap(),
            json!({ "state": "up_to_date", "current": "0.1.0" })
        );
        assert_eq!(
            serde_json::to_value(UpdateCheck::Available {
                current: current(),
                version: BoundedText::new("0.2.0"),
            })
            .unwrap(),
            json!({ "state": "available", "current": "0.1.0", "version": "0.2.0" })
        );
        assert_eq!(VERSION_MAX_CHARS, 64);
    }

    /// The app's version crosses as that one field (ADR-0022, U37).
    #[test]
    fn the_apps_version_crosses_as_its_one_field() {
        assert_eq!(
            serde_json::to_value(AppVersion {
                version: BoundedText::new("0.1.0")
            })
            .unwrap(),
            json!({ "version": "0.1.0" })
        );
    }

    #[test]
    fn an_error_without_details_has_only_its_code_and_message() {
        let error = CommandError::new(CommandErrorCode::NoServer);

        assert_eq!(
            serde_json::to_value(&error).unwrap(),
            json!({ "code": "no_server", "message": CommandErrorCode::NoServer.message() })
        );
    }

    #[test]
    fn a_refusal_carries_the_servers_details_and_leaves_out_what_it_lacks() {
        let error = CommandError::api(details());

        assert_eq!(
            serde_json::to_value(&error).unwrap(),
            json!({
                "code": "api",
                "message": CommandErrorCode::Api.message(),
                "api": {
                    "status": 429,
                    "code": "rate_limited",
                    "message": ErrorCode::RateLimited.message(),
                    "request_id": "01900000-0000-7000-8000-000000000009",
                    "retry_after_secs": 30
                }
            })
        );
    }

    #[test]
    fn an_unknown_server_code_reads_back_as_it_came() {
        let json = json!({
            "code": "api",
            "message": CommandErrorCode::Api.message(),
            "api": {
                "status": 418,
                "code": "from_a_newer_server",
                "message": "Something new.",
                "request_id": "r1"
            }
        });

        let error: CommandError = serde_json::from_value(json.clone()).unwrap();

        assert_eq!(
            error.api.as_ref().unwrap().code.as_str(),
            "from_a_newer_server"
        );
        assert_eq!(serde_json::to_value(&error).unwrap(), json);
    }

    #[test]
    fn broken_rules_are_listed_as_fields() {
        let error = CommandError::with_fields(
            CommandErrorCode::InvalidCa,
            vec![FieldError::new("ca_pem", "holds no certificate")],
        );

        assert_eq!(
            serde_json::to_value(&error).unwrap(),
            json!({
                "code": "invalid_ca",
                "message": CommandErrorCode::InvalidCa.message(),
                "fields": [{ "path": "ca_pem", "message": "holds no certificate" }]
            })
        );
    }

    #[test]
    fn the_login_step_names_the_step_and_its_lifetime() {
        let answers = [
            LoginStepResponse {
                step: LoginStepKind::MfaRequired,
                expires_in: 300,
            },
            LoginStepResponse {
                step: LoginStepKind::SetupRequired,
                expires_in: 600,
            },
        ]
        .map(|answer| serde_json::to_value(answer).unwrap());

        assert_eq!(
            answers,
            [
                json!({ "step": "mfa_required", "expires_in": 300 }),
                json!({ "step": "setup_required", "expires_in": 600 })
            ]
        );
        assert_eq!(
            serde_json::to_value(SetupStepResponse { expires_in: 600 }).unwrap(),
            json!({ "expires_in": 600 })
        );
    }

    #[test]
    fn a_logout_says_whether_the_server_confirmed_it() {
        let ended = serde_json::to_value(LogoutResponse::Ended).unwrap();
        let unconfirmed = serde_json::to_value(LogoutResponse::Unconfirmed {
            error: CommandError::new(CommandErrorCode::Unreachable),
        })
        .unwrap();

        assert_eq!(ended, json!({ "server": "ended" }));
        assert_eq!(
            unconfirmed,
            json!({
                "server": "unconfirmed",
                "error": { "code": "unreachable", "message": CommandErrorCode::Unreachable.message() }
            })
        );
        assert_eq!(
            serde_json::from_value::<LogoutResponse>(unconfirmed).unwrap(),
            LogoutResponse::Unconfirmed {
                error: CommandError::new(CommandErrorCode::Unreachable)
            }
        );
    }

    #[test]
    fn a_profile_change_says_whether_anything_changed() {
        let unchanged = ServerProfileResponse::Unchanged { profile: view() };
        let switched = ServerProfileResponse::Switched {
            profile: view(),
            logout: LogoutResponse::Ended,
        };

        assert_eq!(
            serde_json::to_value(&unchanged).unwrap(),
            json!({ "change": "none", "profile": { "url": "https://example.com/" } })
        );
        assert_eq!(
            serde_json::to_value(&switched).unwrap(),
            json!({
                "change": "switched",
                "profile": { "url": "https://example.com/" },
                "logout": { "server": "ended" }
            })
        );
    }

    #[test]
    fn the_profile_state_is_none_set_or_unreadable_with_a_reason() {
        let with_ca = ServerProfileView {
            custom_ca: Some(CustomCaView {
                certificates: 1,
                fingerprints: vec!["AB:CD".to_owned()],
            }),
            ..view()
        };
        let states = [
            ServerProfileState::NotSet,
            ServerProfileState::Set { profile: with_ca },
            ServerProfileState::Unreadable {
                reason: ProfileUnreadable::Client,
            },
        ]
        .map(|state| serde_json::to_value(state).unwrap());

        assert_eq!(
            states,
            [
                json!({ "state": "none" }),
                json!({
                    "state": "set",
                    "profile": {
                        "url": "https://example.com/",
                        "custom_ca": { "certificates": 1, "fingerprints": ["AB:CD"] }
                    }
                }),
                json!({ "state": "unreadable", "reason": "client" })
            ]
        );
    }

    #[test]
    fn a_profile_request_without_a_ca_leaves_it_out() {
        let request = ServerProfileRequest {
            url: "https://example.com".to_owned(),
            ca_pem: None,
        };

        assert_eq!(
            serde_json::to_value(&request).unwrap(),
            json!({ "url": "https://example.com" })
        );
        assert_eq!(
            serde_json::from_value::<ServerProfileRequest>(json!({ "url": "https://example.com" }))
                .unwrap(),
            request
        );
        assert!(request.validate().is_ok());
    }

    #[test]
    fn a_profile_request_with_an_unknown_field_is_refused() {
        let result = serde_json::from_value::<ServerProfileRequest>(
            json!({ "url": "https://example.com", "insecure": true }),
        );

        assert!(result.is_err());
    }

    #[test]
    fn the_url_and_the_ca_are_capped_in_bytes() {
        let at_cap = ServerProfileRequest {
            url: "a".repeat(SERVER_URL_MAX_BYTES),
            ca_pem: Some("b".repeat(CA_PEM_MAX_BYTES)),
        };
        let over = ServerProfileRequest {
            url: "é".repeat(SERVER_URL_MAX_BYTES / 2 + 1),
            ca_pem: Some("b".repeat(CA_PEM_MAX_BYTES + 1)),
        };

        let report = over.validate().unwrap_err();
        let paths: BTreeSet<String> = report.iter().map(|(path, _)| path.to_string()).collect();

        assert!(at_cap.validate().is_ok());
        assert_eq!(
            paths,
            BTreeSet::from(["ca_pem".to_owned(), "url".to_owned()])
        );
    }

    const BOT: &str = "01900000-0000-7000-8000-000000000001";

    #[test]
    fn each_live_update_is_tagged_by_what_it_is_and_reads_back() {
        let removed = EventMessage::bot_removed(serde_json::from_value(json!(BOT)).unwrap());
        let updates = [
            (
                LiveUpdateMessage::Refetch {
                    reason: LiveRefetchReason::Ready,
                },
                json!({ "update": "refetch", "reason": "ready" }),
            ),
            (
                LiveUpdateMessage::Event {
                    event: Box::new(removed),
                },
                json!({ "update": "event", "event": { "type": "bot_removed", "bot_id": BOT } }),
            ),
            (
                LiveUpdateMessage::Disconnected {
                    disconnect: LiveDisconnect::Closed { code: Some(1001) },
                    retry_in_secs: 2,
                },
                json!({
                    "update": "disconnected",
                    "disconnect": { "why": "closed", "code": 1001 },
                    "retry_in_secs": 2
                }),
            ),
        ];

        for (update, expected) in updates {
            assert_eq!(serde_json::to_value(&update).unwrap(), expected);
            let back: LiveUpdateMessage = serde_json::from_value(expected).unwrap();
            assert_eq!(back, update);
        }
        assert_eq!(
            [
                LiveRefetchReason::Ready,
                LiveRefetchReason::Resync,
                LiveRefetchReason::Unreadable
            ]
            .map(|reason| serde_json::to_value(reason).unwrap()),
            [json!("ready"), json!("resync"), json!("unreadable")]
        );
        assert_eq!(
            serde_json::from_value::<EventMessage>(json!({ "type": "bot_removed", "bot_id": BOT }))
                .unwrap()
                .kind
                .known(),
            Some(EventMessageKind::BotRemoved)
        );
    }

    #[test]
    fn each_disconnect_says_why_and_a_failed_connect_carries_its_error() {
        let disconnects = [
            (
                LiveDisconnect::Closed { code: None },
                json!({ "why": "closed" }),
            ),
            (LiveDisconnect::Lost, json!({ "why": "lost" })),
            (LiveDisconnect::Silent, json!({ "why": "silent" })),
            (
                LiveDisconnect::NotOpened {
                    error: CommandError::new(CommandErrorCode::Unreachable),
                },
                json!({
                    "why": "not_opened",
                    "error": {
                        "code": "unreachable",
                        "message": CommandErrorCode::Unreachable.message()
                    }
                }),
            ),
        ];

        for (disconnect, expected) in disconnects {
            assert_eq!(serde_json::to_value(&disconnect).unwrap(), expected);
            let back: LiveDisconnect = serde_json::from_value(expected).unwrap();
            assert_eq!(back, disconnect);
        }
    }
}
