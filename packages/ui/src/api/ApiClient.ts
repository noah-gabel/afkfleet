// The app's API as the UI sees it (Plan.md P8.5, ADR-0017): one method per command of
// the desktop app's Rust side. The UI never knows the platform: `apps/desktop` injects a
// `TauriApiClient`, tests a `FakeApiClient`. No method takes or returns a token. Every
// method rejects with an `ApiError` (ApiError.ts).

import type { AccountPage } from "../generated/AccountPage";
import type { AccountResponse } from "../generated/AccountResponse";
import type { AgentPage } from "../generated/AgentPage";
import type { AgentResponse } from "../generated/AgentResponse";
import type { AppVersion } from "../generated/AppVersion";
import type { AuditPage } from "../generated/AuditPage";
import type { BotCommandResponse } from "../generated/BotCommandResponse";
import type { BotModeRequest } from "../generated/BotModeRequest";
import type { BotPage } from "../generated/BotPage";
import type { BotPatchRequest } from "../generated/BotPatchRequest";
import type { BotResponse } from "../generated/BotResponse";
import type { BotScreenResponse } from "../generated/BotScreenResponse";
import type { ChangeGrantRequest } from "../generated/ChangeGrantRequest";
import type { ChatCommandRequest } from "../generated/ChatCommandRequest";
import type { ChatPage } from "../generated/ChatPage";
import type { ChatSendRequest } from "../generated/ChatSendRequest";
import type { ChatSendResponse } from "../generated/ChatSendResponse";
import type { CreatedInviteResponse } from "../generated/CreatedInviteResponse";
import type { CreatedOfflineAccountResponse } from "../generated/CreatedOfflineAccountResponse";
import type { CreateGrantRequest } from "../generated/CreateGrantRequest";
import type { CreateInviteRequest } from "../generated/CreateInviteRequest";
import type { CreateModeRequest } from "../generated/CreateModeRequest";
import type { CreateOfflineAccountRequest } from "../generated/CreateOfflineAccountRequest";
import type { CreateServerSettingsRequest } from "../generated/CreateServerSettingsRequest";
import type { GrantCandidates } from "../generated/GrantCandidates";
import type { GrantPage } from "../generated/GrantPage";
import type { GrantResponse } from "../generated/GrantResponse";
import type { HeldGrantPage } from "../generated/HeldGrantPage";
import type { InvitePage } from "../generated/InvitePage";
import type { LinkFlowResponse } from "../generated/LinkFlowResponse";
import type { LinkStartedResponse } from "../generated/LinkStartedResponse";
import type { LiveUpdateMessage } from "../generated/LiveUpdateMessage";
import type { LiveViewNews } from "../generated/LiveViewNews";
import type { LoginRequest } from "../generated/LoginRequest";
import type { LoginStepResponse } from "../generated/LoginStepResponse";
import type { LogoutResponse } from "../generated/LogoutResponse";
import type { MeResponse } from "../generated/MeResponse";
import type { MfaConfirmResponse } from "../generated/MfaConfirmResponse";
import type { MfaEnrollResponse } from "../generated/MfaEnrollResponse";
import type { ModePage } from "../generated/ModePage";
import type { ModeResponse } from "../generated/ModeResponse";
import type { PasswordChangeRequest } from "../generated/PasswordChangeRequest";
import type { PreviewChatFormatsRequest } from "../generated/PreviewChatFormatsRequest";
import type { PreviewChatFormatsResponse } from "../generated/PreviewChatFormatsResponse";
import type { RegisterRequest } from "../generated/RegisterRequest";
import type { RegisterResponse } from "../generated/RegisterResponse";
import type { ScriptCheck } from "../generated/ScriptCheck";
import type { ScriptCheckRequest } from "../generated/ScriptCheckRequest";
import type { ScriptConversion } from "../generated/ScriptConversion";
import type { ScriptConvertRequest } from "../generated/ScriptConvertRequest";
import type { ServerProfileRequest } from "../generated/ServerProfileRequest";
import type { ServerProfileResponse } from "../generated/ServerProfileResponse";
import type { ServerProfileState } from "../generated/ServerProfileState";
import type { ServerSettingsPage } from "../generated/ServerSettingsPage";
import type { ServerSettingsResponse } from "../generated/ServerSettingsResponse";
import type { SessionPage } from "../generated/SessionPage";
import type { SetupStepResponse } from "../generated/SetupStepResponse";
import type { StepUpRequest } from "../generated/StepUpRequest";
import type { TexturePackRequest } from "../generated/TexturePackRequest";
import type { TexturesChange } from "../generated/TexturesChange";
import type { TexturesStatus } from "../generated/TexturesStatus";
import type { UpdateCheck } from "../generated/UpdateCheck";
import type { UpdateModeRequest } from "../generated/UpdateModeRequest";
import type { UpdateServerSettingsRequest } from "../generated/UpdateServerSettingsRequest";
import type { UserPage } from "../generated/UserPage";
import type { UserPatchRequest } from "../generated/UserPatchRequest";
import type { UserResponse } from "../generated/UserResponse";
import type { WatchRequest } from "../generated/WatchRequest";
import type { WatchResponse } from "../generated/WatchResponse";
import type { WindowTheme } from "../generated/WindowTheme";

/** The app's API; see the module comment. IDs are the server's UUID strings. */
export interface ApiClient {
  /** The current server profile, or why there's none. */
  serverProfile(): Promise<ServerProfileState>;
  /** Sets the server; any change but an identical profile logs out of the old one first. */
  setServerProfile(request: ServerProfileRequest): Promise<ServerProfileResponse>;
  /** Whether the current server can serve requests. */
  checkServer(): Promise<void>;
  /** The password step; its token stays in the app's Rust side. */
  login(request: LoginRequest): Promise<LoginStepResponse>;
  /** The code step, which starts the session. */
  loginMfa(code: string): Promise<void>;
  /** Logs out: always ends the session here; says whether the server confirmed it. */
  logout(): Promise<LogoutResponse>;
  /** An account from an invite; log in with it next. */
  register(request: RegisterRequest): Promise<RegisterResponse>;
  /** The password again, for the profile's two step-up actions (ADR-0028). */
  stepUp(request: StepUpRequest): Promise<void>;
  /** A new TOTP secret for the pending setup step. */
  mfaEnroll(): Promise<MfaEnrollResponse>;
  /** The authenticator's first code; answers the recovery codes, shown once. */
  mfaConfirm(code: string): Promise<MfaConfirmResponse>;
  /** Starts replacing the authenticator, after a step-up. */
  mfaReset(): Promise<SetupStepResponse>;
  /** The user's profile. */
  me(): Promise<MeResponse>;
  /** A new password, after a step-up. */
  changePassword(request: PasswordChangeRequest): Promise<void>;
  /** A page of the user's live sessions. */
  sessions(before?: string, limit?: number): Promise<SessionPage>;
  /** Ends another session of the user. */
  revokeSession(id: string): Promise<void>;
  /** A page of the users (Admins and the Owner). */
  users(before?: string, limit?: number): Promise<UserPage>;
  /** One change of a user: a role or `disabled`. */
  patchUser(id: string, request: UserPatchRequest): Promise<UserResponse>;
  /** A page of the invites. */
  invites(before?: string, limit?: number): Promise<InvitePage>;
  /** A new invite, whose code is answered this once. */
  createInvite(request: CreateInviteRequest): Promise<CreatedInviteResponse>;
  /** Revokes a pending invite. */
  revokeInvite(id: string): Promise<void>;
  /** Starts linking a Microsoft account; its answer carries the user code, shown this once. */
  startLink(): Promise<LinkStartedResponse>;
  /** The same for a Bedrock account, for who `me` says may link one; its answer carries the code too. */
  startBedrockLink(): Promise<LinkStartedResponse>;
  /** The state of the caller's link flow; it never carries the code. */
  linkStatus(id: string): Promise<LinkFlowResponse>;
  /** A new offline account, while the server allows them (test servers). */
  createOfflineAccount(
    request: CreateOfflineAccountRequest,
  ): Promise<CreatedOfflineAccountResponse>;
  /** A page of the accounts the caller may see. */
  accounts(before?: string, limit?: number): Promise<AccountPage>;
  /** A page of the pending links the caller may approve or refuse. */
  accountsAwaitingApproval(before?: string, limit?: number): Promise<AccountPage>;
  /** One account, as the caller sees it. */
  account(id: string): Promise<AccountResponse>;
  /** Deletes an account with its grants. */
  deleteAccount(id: string): Promise<void>;
  /** Approves a pending link. */
  approveAccount(id: string): Promise<AccountResponse>;
  /** Refuses a pending link, which deletes it. */
  refuseAccount(id: string): Promise<void>;
  /** Starts linking an account again; its answer carries the user code, shown this once. */
  relinkAccount(id: string): Promise<LinkStartedResponse>;
  /** A page of who else has access to an account (Manage). */
  accountGrants(id: string, before?: string, limit?: number): Promise<GrantPage>;
  /** Gives a user access by their exact username. */
  /** Who could be given a grant on account `id`, by what's typed so far of their name (U110). */
  grantCandidates(id: string, q: string): Promise<GrantCandidates>;
  createGrant(id: string, request: CreateGrantRequest): Promise<GrantResponse>;
  /** Changes a grant's level. */
  changeGrant(id: string, user: string, request: ChangeGrantRequest): Promise<GrantResponse>;
  /** Revokes a grant. */
  revokeGrant(id: string, user: string): Promise<void>;
  /** Opens Microsoft's sign-in page: the link the newest start answered with, checked in Rust. */
  openVerificationLink(): Promise<void>;
  /**
   * Watches the session's live events (P11.8): every update goes to `onUpdate`, in order,
   * until the watch ends. It resolves once the watch was stopped: by a newer watch, a
   * server switch, or the app's channel refusing an update (S64). It rejects with
   * `no_server` without a server, `no_session` when the session ends or there's none, and
   * `certificate` when the server's certificate is refused. No update holds a token or a
   * ticket.
   */
  watchEvents(onUpdate: (update: LiveUpdateMessage) => void): Promise<void>;
  /**
   * Sets the session's whole watch of its bots' live facts (ADR-0063; docs/ui-contract.md, "A
   * bot's live facts"), and answers each bot's facts whole, as they're known now: what changes
   * after comes as `bot_facts` events of `watchEvents`. It's a lease of at most 30 seconds. Only
   * the app's one watcher calls it (app/factsWatcher.ts), one request at a time.
   */
  watchFacts(request: WatchRequest): Promise<WatchResponse>;
  /**
   * Opens a bot's live view (ADR-0081; docs/ui-contract.md, "A bot's live view"): `opened` with
   * the number the other three name, or `refused` with why there's none now. `takeOver` ends the
   * view this person has open elsewhere. The app holds one view: opening another ends it. An
   * `ended` answers a view that something ended while it opened. These four are always direct
   * calls: where a bot stands is no thing for a query's cache.
   */
  openLiveView(botId: string, takeOver: boolean): Promise<LiveViewNews>;
  /**
   * The view's next message, inflated, for the picture's decoder, or what else happened. It waits
   * up to 10 seconds, then says `quiet`. Ask again as soon as an answer is read, also while the
   * window is out of sight, until `ended` or `refused`: after 30 seconds without a question the
   * view ends as `idle`, and opening it again is right.
   */
  nextLiveView(view: number): Promise<ArrayBuffer | LiveViewNews>;
  /** Asks for a new picture from its beginning, because what came couldn't be read or drawn. */
  askLiveViewPicture(view: number): Promise<void>;
  /** Ends the view, if it hasn't yet. */
  closeLiveView(view: number): Promise<void>;
  /** A page of the bots the caller may see, newest first (P11.9). */
  bots(before?: string, limit?: number): Promise<BotPage>;
  /** One bot, as the caller sees it. */
  bot(id: string): Promise<BotResponse>;
  /** A page of the modes the caller may see, newest first. */
  modes(before?: string, limit?: number): Promise<ModePage>;
  /** A new mode of the caller's, whose steps send no command off the allowlist (S16). */
  createMode(request: CreateModeRequest): Promise<ModeResponse>;
  /** A new mode of the caller's, whatever its steps send (S16). */
  createModeWithCommands(request: CreateModeRequest): Promise<ModeResponse>;
  /** The mode as it should be, at the version read, sending no command off the allowlist. */
  updateMode(id: string, request: UpdateModeRequest): Promise<ModeResponse>;
  /** The mode as it should be, at the version read, whatever it sends (S16). */
  updateModeWithCommands(id: string, request: UpdateModeRequest): Promise<ModeResponse>;
  /** Deletes a mode no bot uses (S16, S17). */
  deleteMode(id: string): Promise<void>;
  /** Sets the bot's server (Manage; ADR-0019, S47): the bot as it reads after. */
  patchBot(id: string, request: BotPatchRequest): Promise<BotResponse>;
  /** Sets the bot's mode (Control; Manage for a mode with `unlisted_command`, S68). */
  setBotMode(id: string, request: BotModeRequest): Promise<BotResponse>;
  /** The bot should run (Control): the bot, unplaced with why where it can't run yet. */
  startBot(id: string): Promise<BotResponse>;
  /** The bot should be stopped (Control); a paused or failed bot keeps its state (S51). */
  stopBot(id: string): Promise<BotResponse>;
  /** Restarts a running bot's run through its agent (Control): always `sent` (S73). */
  restartBot(id: string): Promise<BotCommandResponse>;
  /** Lets a failed bot try again: `sent` to its agent, or its stored state `cleared`. */
  resetBot(id: string): Promise<BotCommandResponse>;
  /** Lets a paused bot join again: `sent` to its agent, or its stored state `cleared`. */
  resumeBot(id: string): Promise<BotCommandResponse>;
  /** A page of the bot's chat, newest first, older than the line `before` (P11.3). */
  botChat(id: string, before?: number, limit?: number): Promise<ChatPage>;
  /**
   * What the bot sees, asked of its agent (Plan.md P16.20): its screen or its inventory, each slot
   * as a script names it; or why that can't be said. Each call asks the agent and spends the
   * caller's own limit, so it's read on demand.
   */
  botScreen(id: string): Promise<BotScreenResponse>;
  /**
   * Has the bot send a line (Control): plain chat or a command on the server's allowlist.
   * A manager's command off it is 403 `command_needs_step_up`, for `sendCommand` (S4). A
   * typed command may hold a password, so this is always a direct call (U34).
   */
  sendChat(id: string, request: ChatSendRequest): Promise<ChatSendResponse>;
  /** Has the bot send any command (Manage for one off the allowlist) (S8). */
  sendCommand(id: string, request: ChatCommandRequest): Promise<ChatSendResponse>;
  /** A page of the servers' settings, newest first, at most 10 (Admins and the Owner). */
  serverSettings(before?: string, limit?: number): Promise<ServerSettingsPage>;
  /** A Minecraft server's new settings (Admins and the Owner, U54). */
  createServerSettings(request: CreateServerSettingsRequest): Promise<ServerSettingsResponse>;
  /**
   * The settings as they should be from now on, at the `version` read: 409
   * `server_settings_changed` when they changed since (S77).
   */
  updateServerSettings(
    id: string,
    request: UpdateServerSettingsRequest,
  ): Promise<ServerSettingsResponse>;
  /** Deletes a server's settings. */
  deleteServerSettings(id: string): Promise<void>;
  /**
   * Which sender unsaved chat formats read from a line, and which format fitted first, counted
   * from 0; nothing is stored (Admins and the Owner, U58, R134).
   */
  previewChatFormats(request: PreviewChatFormatsRequest): Promise<PreviewChatFormatsResponse>;
  /**
   * A page of the audit log, newest first (Admins and the Owner), optionally narrowed to one
   * target's entries: its kind and ID, both or neither (ADR-0020, S89).
   */
  audit(
    before?: number,
    limit?: number,
    targetKind?: string,
    targetId?: string,
  ): Promise<AuditPage>;
  /** A page of the agents, newest first (Admins and the Owner). */
  agents(before?: string, limit?: number): Promise<AgentPage>;
  /** Disables an agent for good (Admins and the Owner). */
  disableAgent(id: string): Promise<AgentResponse>;
  /** Releases a disabled agent's bots (Admins and the Owner; ADR-0020, S49). */
  releaseAgent(id: string): Promise<AgentResponse>;
  /** A page of the grants a user holds, dormant ones included (the Owner; ADR-0020, S50). */
  userGrants(id: string, before?: string, limit?: number): Promise<HeldGrantPage>;
  /** A page of a user's accounts that a grant shares (the Owner; ADR-0020, S50). */
  sharedAccounts(id: string, before?: string, limit?: number): Promise<AccountPage>;
  /** Gives up the caller's own grant on a shared account (ADR-0020, S51). */
  leaveAccount(id: string): Promise<void>;
  /** The native window follows the theme `theme` chose (ADR-0020, U85). Reaches no server. */
  setWindowTheme(theme: WindowTheme): Promise<void>;
  /**
   * This app's version, and whether a newer signed release waits (ADR-0022, U27, S27). It asks
   * GitHub, never the server, and answers `off` in a build whose updates are off.
   */
  checkUpdate(): Promise<UpdateCheck>;
  /**
   * Installs the release the last `checkUpdate` found: the app closes, the installer shows its
   * progress, and the app starts again (ADR-0022, U27, U28, S27).
   */
  installUpdate(): Promise<void>;
  /**
   * This app's own version, read from the app itself with no network call (ADR-0022, U37): for
   * Profile's Updates section, the login screen and the start screen.
   */
  appVersion(): Promise<AppVersion>;
  /**
   * The first problem the server's check at save would find in a scripted mode's text, or none
   * (Plan.md P15.25; ADR-0045). The app's Rust side compiles it with the engine the server runs,
   * off the UI's thread, and never runs it; a check that fails rejects with `script_check`.
   */
  checkScript(request: ScriptCheckRequest): Promise<ScriptCheck>;
  /**
   * A step mode's steps as the script that does what they do, with what it does differently, or
   * why they can't be one (Plan.md P15.27; ADR-0046). The app's Rust side writes it and stores
   * nothing. A chat step can hold a password, so it's always a direct call; steps that break a
   * rule reject with `invalid_input` at their fields.
   */
  convertToScript(request: ScriptConvertRequest): Promise<ScriptConversion>;
  /**
   * How things stand with the live view's textures on this PC, a download's progress among it:
   * ask again while it's `looking` or `downloading` (P18.9; ADR-0079). The app answers it
   * without the server, as the two below. No path and no file's name ever comes along.
   */
  textures(): Promise<TexturesStatus>;
  /**
   * Does what the person asked for, and answers once it's done: a download after minutes, the
   * dialog once the file was read or the dialog closed. `TexturesChange` says what each word
   * does; `download` and `choose_file` come from the person's click alone, and only a yes that
   * gave no textures lets them do anything. It doesn't reject because of a jar: a failure is a
   * state.
   */
  changeTextures(change: TexturesChange): Promise<TexturesStatus>;
  /**
   * One record for each block state, with their faces and pictures, as raw bytes whose layout is
   * at the top of crates/fleet-textures/src/pack.rs; in plain colours while the textures aren't
   * `ready`. It can be megabytes, so it's always a direct call: never a query, which would keep
   * it in its cache.
   */
  texturePack(request: TexturePackRequest): Promise<ArrayBuffer>;
}

/** A method of the API. */
export type ApiMethod = keyof ApiClient;

/** Every method, in the order of build.rs's commands. */
export const API_METHODS = [
  "serverProfile",
  "setServerProfile",
  "checkServer",
  "login",
  "loginMfa",
  "logout",
  "register",
  "stepUp",
  "mfaEnroll",
  "mfaConfirm",
  "mfaReset",
  "me",
  "changePassword",
  "sessions",
  "revokeSession",
  "users",
  "patchUser",
  "invites",
  "createInvite",
  "revokeInvite",
  "startLink",
  "startBedrockLink",
  "linkStatus",
  "createOfflineAccount",
  "accounts",
  "accountsAwaitingApproval",
  "account",
  "deleteAccount",
  "approveAccount",
  "refuseAccount",
  "relinkAccount",
  "accountGrants",
  "grantCandidates",
  "createGrant",
  "changeGrant",
  "revokeGrant",
  "openVerificationLink",
  "watchEvents",
  "watchFacts",
  "openLiveView",
  "nextLiveView",
  "askLiveViewPicture",
  "closeLiveView",
  "bots",
  "bot",
  "modes",
  "createMode",
  "createModeWithCommands",
  "updateMode",
  "updateModeWithCommands",
  "deleteMode",
  "patchBot",
  "setBotMode",
  "startBot",
  "stopBot",
  "restartBot",
  "resetBot",
  "resumeBot",
  "botChat",
  "botScreen",
  "sendChat",
  "sendCommand",
  "serverSettings",
  "createServerSettings",
  "updateServerSettings",
  "deleteServerSettings",
  "previewChatFormats",
  "audit",
  "agents",
  "disableAgent",
  "releaseAgent",
  "userGrants",
  "sharedAccounts",
  "leaveAccount",
  "setWindowTheme",
  "checkUpdate",
  "installUpdate",
  "appVersion",
  "checkScript",
  "convertToScript",
  "textures",
  "changeTextures",
  "texturePack",
] as const satisfies readonly ApiMethod[];
