// The UI's API client in the desktop app (Plan.md P8.5, ADR-0017): each method invokes
// the Rust command of the same name, or the one that has its act among its words, with exactly
// the args `src-tauri/tests/ipc-contract.json` lists. Tauri's `invoke` and the factory of the
// live events' `Channel` are injected, so tests and the e2e build pass their own; this file
// imports nothing from Tauri but its types. A rejection that's a `CommandError` becomes an
// `ApiError` of it; anything else (Tauri's own refusals are plain strings) becomes `ipc`, its
// text dropped.

import type { ApiClient } from "@afkfleet/ui/api";
import { toApiError } from "@afkfleet/ui/api";
import type { AccountPage } from "@afkfleet/ui/generated/AccountPage";
import type { AccountResponse } from "@afkfleet/ui/generated/AccountResponse";
import type { AgentPage } from "@afkfleet/ui/generated/AgentPage";
import type { AgentResponse } from "@afkfleet/ui/generated/AgentResponse";
import type { AppVersion } from "@afkfleet/ui/generated/AppVersion";
import type { AuditPage } from "@afkfleet/ui/generated/AuditPage";
import type { BotCommandResponse } from "@afkfleet/ui/generated/BotCommandResponse";
import type { BotLifecycleAct } from "@afkfleet/ui/generated/BotLifecycleAct";
import type { BotModeRequest } from "@afkfleet/ui/generated/BotModeRequest";
import type { BotPage } from "@afkfleet/ui/generated/BotPage";
import type { BotPatchRequest } from "@afkfleet/ui/generated/BotPatchRequest";
import type { BotResponse } from "@afkfleet/ui/generated/BotResponse";
import type { BotRunAct } from "@afkfleet/ui/generated/BotRunAct";
import type { BotScreenResponse } from "@afkfleet/ui/generated/BotScreenResponse";
import type { ChangeGrantRequest } from "@afkfleet/ui/generated/ChangeGrantRequest";
import type { ChatCommandRequest } from "@afkfleet/ui/generated/ChatCommandRequest";
import type { ChatPage } from "@afkfleet/ui/generated/ChatPage";
import type { ChatSendRequest } from "@afkfleet/ui/generated/ChatSendRequest";
import type { ChatSendResponse } from "@afkfleet/ui/generated/ChatSendResponse";
import type { CreatedInviteResponse } from "@afkfleet/ui/generated/CreatedInviteResponse";
import type { CreatedOfflineAccountResponse } from "@afkfleet/ui/generated/CreatedOfflineAccountResponse";
import type { CreateGrantRequest } from "@afkfleet/ui/generated/CreateGrantRequest";
import type { CreateInviteRequest } from "@afkfleet/ui/generated/CreateInviteRequest";
import type { CreateModeRequest } from "@afkfleet/ui/generated/CreateModeRequest";
import type { CreateOfflineAccountRequest } from "@afkfleet/ui/generated/CreateOfflineAccountRequest";
import type { CreateServerSettingsRequest } from "@afkfleet/ui/generated/CreateServerSettingsRequest";
import type { GrantCandidates } from "@afkfleet/ui/generated/GrantCandidates";
import type { GrantPage } from "@afkfleet/ui/generated/GrantPage";
import type { GrantResponse } from "@afkfleet/ui/generated/GrantResponse";
import type { HeldGrantPage } from "@afkfleet/ui/generated/HeldGrantPage";
import type { InvitePage } from "@afkfleet/ui/generated/InvitePage";
import type { LinkFlowResponse } from "@afkfleet/ui/generated/LinkFlowResponse";
import type { LinkStartedResponse } from "@afkfleet/ui/generated/LinkStartedResponse";
import type { LiveUpdateMessage } from "@afkfleet/ui/generated/LiveUpdateMessage";
import type { LiveViewAct } from "@afkfleet/ui/generated/LiveViewAct";
import type { LiveViewNews } from "@afkfleet/ui/generated/LiveViewNews";
import type { LoginRequest } from "@afkfleet/ui/generated/LoginRequest";
import type { LoginStepResponse } from "@afkfleet/ui/generated/LoginStepResponse";
import type { LogoutResponse } from "@afkfleet/ui/generated/LogoutResponse";
import type { MeResponse } from "@afkfleet/ui/generated/MeResponse";
import type { MfaConfirmResponse } from "@afkfleet/ui/generated/MfaConfirmResponse";
import type { MfaEnrollResponse } from "@afkfleet/ui/generated/MfaEnrollResponse";
import type { ModePage } from "@afkfleet/ui/generated/ModePage";
import type { ModeResponse } from "@afkfleet/ui/generated/ModeResponse";
import type { PasswordChangeRequest } from "@afkfleet/ui/generated/PasswordChangeRequest";
import type { PreviewChatFormatsRequest } from "@afkfleet/ui/generated/PreviewChatFormatsRequest";
import type { PreviewChatFormatsResponse } from "@afkfleet/ui/generated/PreviewChatFormatsResponse";
import type { RegisterRequest } from "@afkfleet/ui/generated/RegisterRequest";
import type { RegisterResponse } from "@afkfleet/ui/generated/RegisterResponse";
import type { ScriptCheck } from "@afkfleet/ui/generated/ScriptCheck";
import type { ScriptCheckRequest } from "@afkfleet/ui/generated/ScriptCheckRequest";
import type { ScriptConversion } from "@afkfleet/ui/generated/ScriptConversion";
import type { ScriptConvertRequest } from "@afkfleet/ui/generated/ScriptConvertRequest";
import type { ServerProfileRequest } from "@afkfleet/ui/generated/ServerProfileRequest";
import type { ServerProfileResponse } from "@afkfleet/ui/generated/ServerProfileResponse";
import type { ServerProfileState } from "@afkfleet/ui/generated/ServerProfileState";
import type { ServerSettingsPage } from "@afkfleet/ui/generated/ServerSettingsPage";
import type { ServerSettingsResponse } from "@afkfleet/ui/generated/ServerSettingsResponse";
import type { SessionPage } from "@afkfleet/ui/generated/SessionPage";
import type { SetupStepResponse } from "@afkfleet/ui/generated/SetupStepResponse";
import type { StepUpRequest } from "@afkfleet/ui/generated/StepUpRequest";
import type { TexturePackRequest } from "@afkfleet/ui/generated/TexturePackRequest";
import type { TexturesChange } from "@afkfleet/ui/generated/TexturesChange";
import type { TexturesStatus } from "@afkfleet/ui/generated/TexturesStatus";
import type { UpdateCheck } from "@afkfleet/ui/generated/UpdateCheck";
import type { UpdateModeRequest } from "@afkfleet/ui/generated/UpdateModeRequest";
import type { UpdateServerSettingsRequest } from "@afkfleet/ui/generated/UpdateServerSettingsRequest";
import type { UserPage } from "@afkfleet/ui/generated/UserPage";
import type { UserPatchRequest } from "@afkfleet/ui/generated/UserPatchRequest";
import type { UserResponse } from "@afkfleet/ui/generated/UserResponse";
import type { WatchRequest } from "@afkfleet/ui/generated/WatchRequest";
import type { WatchResponse } from "@afkfleet/ui/generated/WatchResponse";
import type { WindowTheme } from "@afkfleet/ui/generated/WindowTheme";
import type { InvokeArgs } from "@tauri-apps/api/core";

/** Tauri's `invoke`, as this client uses it. */
export type Invoke = <T>(command: string, args?: InvokeArgs) => Promise<T>;

/**
 * Opens a channel whose messages go to `onMessage`, and answers the value `invoke` sends for
 * it: `@tauri-apps/api/core`'s `Channel` in the app, which needs Tauri's internals in the
 * page.
 */
export type OpenChannel = <T>(onMessage: (message: T) => void) => unknown;

/** The desktop app's API client; see the module comment. */
export class TauriApiClient implements ApiClient {
  readonly #invoke: Invoke;
  readonly #openChannel: OpenChannel;

  /**
   * A client over `invoke` and `openChannel`: `@tauri-apps/api/core`'s in the app, fakes in
   * tests.
   */
  constructor(invoke: Invoke, openChannel: OpenChannel) {
    this.#invoke = invoke;
    this.#openChannel = openChannel;
  }

  /** Invokes `command` with `args`, every rejection as an `ApiError`. */
  async #call<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
    try {
      return await this.#invoke<T>(command, args);
    } catch (rejection) {
      throw toApiError(rejection);
    }
  }

  serverProfile(): Promise<ServerProfileState> {
    return this.#call("server_profile");
  }

  setServerProfile(request: ServerProfileRequest): Promise<ServerProfileResponse> {
    return this.#call("set_server_profile", { request });
  }

  checkServer(): Promise<void> {
    return this.#call("check_server");
  }

  login(request: LoginRequest): Promise<LoginStepResponse> {
    return this.#call("login", { request });
  }

  loginMfa(code: string): Promise<void> {
    return this.#call("login_mfa", { code });
  }

  logout(): Promise<LogoutResponse> {
    return this.#call("logout");
  }

  register(request: RegisterRequest): Promise<RegisterResponse> {
    return this.#call("register", { request });
  }

  stepUp(request: StepUpRequest): Promise<void> {
    return this.#call("step_up", { request });
  }

  mfaEnroll(): Promise<MfaEnrollResponse> {
    return this.#call("mfa_enroll");
  }

  mfaConfirm(code: string): Promise<MfaConfirmResponse> {
    return this.#call("mfa_confirm", { code });
  }

  mfaReset(): Promise<SetupStepResponse> {
    return this.#call("mfa_reset");
  }

  me(): Promise<MeResponse> {
    return this.#call("me");
  }

  changePassword(request: PasswordChangeRequest): Promise<void> {
    return this.#call("change_password", { request });
  }

  sessions(before?: string, limit?: number): Promise<SessionPage> {
    return this.#call("sessions", { before, limit });
  }

  revokeSession(id: string): Promise<void> {
    return this.#call("revoke_session", { id });
  }

  users(before?: string, limit?: number): Promise<UserPage> {
    return this.#call("users", { before, limit });
  }

  patchUser(id: string, request: UserPatchRequest): Promise<UserResponse> {
    return this.#call("patch_user", { id, request });
  }

  invites(before?: string, limit?: number): Promise<InvitePage> {
    return this.#call("invites", { before, limit });
  }

  createInvite(request: CreateInviteRequest): Promise<CreatedInviteResponse> {
    return this.#call("create_invite", { request });
  }

  revokeInvite(id: string): Promise<void> {
    return this.#call("revoke_invite", { id });
  }

  startLink(): Promise<LinkStartedResponse> {
    return this.#call("start_link");
  }

  startBedrockLink(): Promise<LinkStartedResponse> {
    return this.#call("start_bedrock_link");
  }

  linkStatus(id: string): Promise<LinkFlowResponse> {
    return this.#call("link_status", { id });
  }

  createOfflineAccount(
    request: CreateOfflineAccountRequest,
  ): Promise<CreatedOfflineAccountResponse> {
    return this.#call("create_offline_account", { request });
  }

  accounts(before?: string, limit?: number): Promise<AccountPage> {
    return this.#call("accounts", { before, limit });
  }

  accountsAwaitingApproval(before?: string, limit?: number): Promise<AccountPage> {
    return this.#call("accounts_awaiting_approval", { before, limit });
  }

  bots(before?: string, limit?: number): Promise<BotPage> {
    return this.#call("bots", { before, limit });
  }

  bot(id: string): Promise<BotResponse> {
    return this.#call("bot", { id });
  }

  modes(before?: string, limit?: number): Promise<ModePage> {
    return this.#call("modes", { before, limit });
  }

  patchBot(id: string, request: BotPatchRequest): Promise<BotResponse> {
    return this.#call("patch_bot", { id, request });
  }

  setBotMode(id: string, request: BotModeRequest): Promise<BotResponse> {
    return this.#call("set_bot_mode", { id, request });
  }

  startBot(id: string): Promise<BotResponse> {
    return this.#call("set_bot_running", { id, act: "start" satisfies BotRunAct });
  }

  stopBot(id: string): Promise<BotResponse> {
    return this.#call("set_bot_running", { id, act: "stop" satisfies BotRunAct });
  }

  restartBot(id: string): Promise<BotCommandResponse> {
    return this.#call("send_bot_lifecycle", { id, act: "restart" satisfies BotLifecycleAct });
  }

  resetBot(id: string): Promise<BotCommandResponse> {
    return this.#call("send_bot_lifecycle", { id, act: "reset" satisfies BotLifecycleAct });
  }

  resumeBot(id: string): Promise<BotCommandResponse> {
    return this.#call("send_bot_lifecycle", { id, act: "resume" satisfies BotLifecycleAct });
  }

  botChat(id: string, before?: number, limit?: number): Promise<ChatPage> {
    return this.#call("bot_chat", { id, before, limit });
  }

  botScreen(id: string): Promise<BotScreenResponse> {
    return this.#call("bot_screen", { id });
  }

  sendChat(id: string, request: ChatSendRequest): Promise<ChatSendResponse> {
    return this.#call("send_chat", { id, request });
  }

  sendCommand(id: string, request: ChatCommandRequest): Promise<ChatSendResponse> {
    return this.#call("send_command", { id, request });
  }

  createMode(request: CreateModeRequest): Promise<ModeResponse> {
    return this.#call("create_mode", { request });
  }

  createModeWithCommands(request: CreateModeRequest): Promise<ModeResponse> {
    return this.#call("create_mode_with_commands", { request });
  }

  updateMode(id: string, request: UpdateModeRequest): Promise<ModeResponse> {
    return this.#call("update_mode", { id, request });
  }

  updateModeWithCommands(id: string, request: UpdateModeRequest): Promise<ModeResponse> {
    return this.#call("update_mode_with_commands", { id, request });
  }

  deleteMode(id: string): Promise<void> {
    return this.#call("delete_mode", { id });
  }

  serverSettings(before?: string, limit?: number): Promise<ServerSettingsPage> {
    return this.#call("server_settings", { before, limit });
  }

  createServerSettings(request: CreateServerSettingsRequest): Promise<ServerSettingsResponse> {
    return this.#call("create_server_settings", { request });
  }

  updateServerSettings(
    id: string,
    request: UpdateServerSettingsRequest,
  ): Promise<ServerSettingsResponse> {
    return this.#call("update_server_settings", { id, request });
  }

  deleteServerSettings(id: string): Promise<void> {
    return this.#call("delete_server_settings", { id });
  }

  previewChatFormats(request: PreviewChatFormatsRequest): Promise<PreviewChatFormatsResponse> {
    return this.#call("preview_chat_formats", { request });
  }

  audit(
    before?: number,
    limit?: number,
    targetKind?: string,
    targetId?: string,
  ): Promise<AuditPage> {
    return this.#call("audit", { before, limit, targetKind, targetId });
  }

  agents(before?: string, limit?: number): Promise<AgentPage> {
    return this.#call("agents", { before, limit });
  }

  disableAgent(id: string): Promise<AgentResponse> {
    return this.#call("disable_agent", { id });
  }

  releaseAgent(id: string): Promise<AgentResponse> {
    return this.#call("release_agent", { id });
  }

  userGrants(id: string, before?: string, limit?: number): Promise<HeldGrantPage> {
    return this.#call("user_grants", { id, before, limit });
  }

  sharedAccounts(id: string, before?: string, limit?: number): Promise<AccountPage> {
    return this.#call("shared_accounts", { id, before, limit });
  }

  leaveAccount(id: string): Promise<void> {
    return this.#call("leave_account", { id });
  }

  account(id: string): Promise<AccountResponse> {
    return this.#call("account", { id });
  }

  deleteAccount(id: string): Promise<void> {
    return this.#call("delete_account", { id });
  }

  approveAccount(id: string): Promise<AccountResponse> {
    return this.#call("approve_account", { id });
  }

  refuseAccount(id: string): Promise<void> {
    return this.#call("refuse_account", { id });
  }

  relinkAccount(id: string): Promise<LinkStartedResponse> {
    return this.#call("relink_account", { id });
  }

  accountGrants(id: string, before?: string, limit?: number): Promise<GrantPage> {
    return this.#call("account_grants", { id, before, limit });
  }

  grantCandidates(id: string, q: string): Promise<GrantCandidates> {
    return this.#call("grant_candidates", { id, q });
  }

  createGrant(id: string, request: CreateGrantRequest): Promise<GrantResponse> {
    return this.#call("create_grant", { id, request });
  }

  changeGrant(id: string, user: string, request: ChangeGrantRequest): Promise<GrantResponse> {
    return this.#call("change_grant", { id, user, request });
  }

  revokeGrant(id: string, user: string): Promise<void> {
    return this.#call("revoke_grant", { id, user });
  }

  openVerificationLink(): Promise<void> {
    return this.#call("open_verification_link");
  }

  setWindowTheme(theme: WindowTheme): Promise<void> {
    return this.#call("set_window_theme", { theme });
  }

  checkUpdate(): Promise<UpdateCheck> {
    return this.#call("check_update");
  }

  installUpdate(): Promise<void> {
    return this.#call("install_update");
  }

  checkScript(request: ScriptCheckRequest): Promise<ScriptCheck> {
    return this.#call("check_script", { request });
  }

  convertToScript(request: ScriptConvertRequest): Promise<ScriptConversion> {
    return this.#call("convert_to_script", { request });
  }

  textures(): Promise<TexturesStatus> {
    return this.#call("textures");
  }

  changeTextures(change: TexturesChange): Promise<TexturesStatus> {
    return this.#call("change_textures", { change });
  }

  // Tauri hands a command's raw answer over as an ArrayBuffer.
  texturePack(request: TexturePackRequest): Promise<ArrayBuffer> {
    return this.#call("texture_pack", { request });
  }

  appVersion(): Promise<AppVersion> {
    return this.#call("app_version");
  }

  watchFacts(request: WatchRequest): Promise<WatchResponse> {
    return this.#call("watch_facts", { request });
  }

  openLiveView(botId: string, takeOver: boolean): Promise<LiveViewNews> {
    return this.#liveView({ act: "open", bot_id: botId, take_over: takeOver });
  }

  // A message comes as an ArrayBuffer, as Tauri hands over a command's raw answer.
  nextLiveView(view: number): Promise<ArrayBuffer | LiveViewNews> {
    return this.#liveView({ act: "next", view });
  }

  async askLiveViewPicture(view: number): Promise<void> {
    await this.#liveView({ act: "picture", view });
  }

  async closeLiveView(view: number): Promise<void> {
    await this.#liveView({ act: "close", view });
  }

  #liveView<T>(act: LiveViewAct): Promise<T> {
    return this.#call("live_view", { act });
  }

  async watchEvents(onUpdate: (update: LiveUpdateMessage) => void): Promise<void> {
    // Updates reach `onUpdate` only while the call runs.
    let open = true;
    const updates = this.#openChannel<LiveUpdateMessage>((update) => {
      if (open) {
        onUpdate(update);
      }
    });
    try {
      await this.#call("watch_events", { updates });
    } finally {
      open = false;
    }
  }
}
