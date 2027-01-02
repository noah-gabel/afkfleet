import { describe, expect, it } from "vitest";
import { ACTION_KINDS } from "../features/modes/modeForm";
import type { FactsPart } from "../generated/FactsPart";
import type { TexturesChange } from "../generated/TexturesChange";
import type { TexturesStatus } from "../generated/TexturesStatus";
import type { WatchBotRequest } from "../generated/WatchBotRequest";
import type { WatchRequest } from "../generated/WatchRequest";
import type { ApiClient } from "./ApiClient";
import { ApiError } from "./ApiError";
import { FakeApiClient } from "./FakeApiClient";
import {
  CA_PEM_MAX_BYTES,
  CHAT_FORMAT_MAX_CHARS,
  CHAT_FORMATS_MAX,
  CHAT_MESSAGE_MAX_UNITS,
  CHAT_PREVIEW_LINE_MAX_CHARS,
  CODE_MAX_CHARS,
  CONFLICT_TEXT_MAX_CHARS,
  CONFLICT_TEXTS_MAX,
  MC_NAME_MAX_CHARS,
  NEW_PASSWORD_MAX_CHARS,
  PAGE_MAX,
  PASSWORD_MAX_CHARS,
  SCRIPT_CHECK_MAX_BYTES,
  SERVER_ADDRESS_MAX_CHARS,
  SERVER_SETTINGS_PAGE_MAX,
  SERVER_URL_MAX_BYTES,
  TEXTURE_STATE_MAX_BYTES,
  TEXTURE_STATES_MAX,
  TOKEN_MAX_CHARS,
  USERNAME_MAX_CHARS,
  WATCH_MAX_BOTS,
} from "./limits";
import { validated } from "./validated";

const ID = "01900000-0000-7000-8000-000000000001";
const USER = "01900000-0000-7000-8000-000000000002";

/** A fake whose every method answers, wrapped in the checks. */
function client() {
  const ok = async () => undefined as never;
  const fake = new FakeApiClient({
    setWindowTheme: ok,
    checkUpdate: ok,
    installUpdate: ok,
    appVersion: ok,
    checkScript: ok,
    convertToScript: ok,
    textures: ok,
    changeTextures: ok,
    texturePack: ok,
    serverProfile: ok,
    setServerProfile: ok,
    checkServer: ok,
    login: ok,
    loginMfa: ok,
    logout: ok,
    register: ok,
    stepUp: ok,
    mfaEnroll: ok,
    mfaConfirm: ok,
    mfaReset: ok,
    me: ok,
    changePassword: ok,
    sessions: ok,
    revokeSession: ok,
    users: ok,
    patchUser: ok,
    invites: ok,
    createInvite: ok,
    revokeInvite: ok,
    startLink: ok,
    startBedrockLink: ok,
    linkStatus: ok,
    createOfflineAccount: ok,
    accounts: ok,
    accountsAwaitingApproval: ok,
    account: ok,
    deleteAccount: ok,
    approveAccount: ok,
    refuseAccount: ok,
    relinkAccount: ok,
    accountGrants: ok,
    grantCandidates: ok,
    createGrant: ok,
    changeGrant: ok,
    revokeGrant: ok,
    openVerificationLink: ok,
    watchEvents: ok,
    watchFacts: ok,
    openLiveView: ok,
    nextLiveView: ok,
    askLiveViewPicture: ok,
    closeLiveView: ok,
    bots: ok,
    bot: ok,
    modes: ok,
    createMode: ok,
    createModeWithCommands: ok,
    updateMode: ok,
    updateModeWithCommands: ok,
    deleteMode: ok,
    patchBot: ok,
    setBotMode: ok,
    startBot: ok,
    stopBot: ok,
    restartBot: ok,
    resetBot: ok,
    resumeBot: ok,
    botChat: ok,
    sendChat: ok,
    sendCommand: ok,
    serverSettings: ok,
    createServerSettings: ok,
    updateServerSettings: ok,
    deleteServerSettings: ok,
    previewChatFormats: ok,
    audit: ok,
    agents: ok,
    disableAgent: ok,
    releaseAgent: ok,
    userGrants: ok,
    sharedAccounts: ok,
    leaveAccount: ok,
  });
  return { fake, api: validated(fake) as ApiClient };
}

/** The fields `call` was refused for, each with its message, or a failure if it passed. */
async function refused(call: Promise<unknown>): Promise<{ path: string; message: string }[]> {
  try {
    await call;
  } catch (rejection) {
    expect(rejection).toBeInstanceOf(ApiError);
    const error = (rejection as ApiError).error;
    expect(error.code).toBe("invalid_input");
    return (error.fields ?? []).map((field) => ({ path: field.path, message: field.message }));
  }
  throw new Error("the call wasn't refused");
}

/** The paths of the fields `call` was refused for, or a failure if it passed. */
async function refusedFields(call: Promise<unknown>): Promise<string[]> {
  try {
    await call;
  } catch (rejection) {
    expect(rejection).toBeInstanceOf(ApiError);
    const error = (rejection as ApiError).error;
    expect(error.code).toBe("invalid_input");
    return (error.fields ?? []).map((field) => field.path);
  }
  throw new Error("the call wasn't refused");
}

describe("validated, the admin screens' calls (ADR-0020, S89)", () => {
  const TARGET = "018bcfe5-6800-7101-8101-010101010101";

  it("passes an audit page with a target whole, of a kind this app doesn't know too", async () => {
    const { api, fake } = client();

    await api.audit(42, 10, "planet", TARGET);
    await api.audit();

    expect(fake.calls).toEqual([
      { method: "audit", args: [42, 10, "planet", TARGET] },
      { method: "audit", args: [undefined, undefined, undefined, undefined] },
    ]);
  });

  it("refuses an audit page's bad cursor, limit and half or malformed target", async () => {
    const { api } = client();

    expect(await refusedFields(api.audit(0, 0))).toEqual(["before", "limit"]);
    expect(await refusedFields(api.audit(undefined, undefined, "bot"))).toEqual(["target_id"]);
    expect(await refusedFields(api.audit(undefined, undefined, undefined, TARGET))).toEqual([
      "target_kind",
    ]);
    expect(await refusedFields(api.audit(undefined, undefined, "Not-A-Kind", TARGET))).toEqual([
      "target_kind",
    ]);
    expect(
      await refusedFields(api.audit(undefined, undefined, "bot", TARGET.toUpperCase())),
    ).toEqual(["target_id"]);
  });

  it("refuses a malformed ID on the agents' and the review's calls", async () => {
    const { api } = client();

    expect(await refusedFields(api.disableAgent("x"))).toEqual(["id"]);
    expect(await refusedFields(api.releaseAgent("x"))).toEqual(["id"]);
    expect(await refusedFields(api.leaveAccount("x"))).toEqual(["id"]);
    expect(await refusedFields(api.userGrants("x", "y", 0))).toEqual(["id", "before", "limit"]);
    expect(await refusedFields(api.sharedAccounts("x", "y", 0))).toEqual(["id", "before", "limit"]);
    expect(await refusedFields(api.agents("y", 0))).toEqual(["before", "limit"]);
  });
});

describe("validated, the updater's calls (ADR-0022, S27, U37)", () => {
  it("passes all three through: they take no input", async () => {
    const { fake, api } = client();

    await api.checkUpdate();
    await api.installUpdate();
    await api.appVersion();

    expect(fake.calls).toEqual([
      { method: "checkUpdate", args: [] },
      { method: "installUpdate", args: [] },
      { method: "appVersion", args: [] },
    ]);
  });
});

describe("validated, a script's check (ADR-0045)", () => {
  it("passes a text up to four times a script's limit, counted in UTF-8 bytes", async () => {
    const { fake, api } = client();
    const most = "é".repeat(SCRIPT_CHECK_MAX_BYTES / 2);

    await api.checkScript({ source: most });

    expect(fake.calls).toEqual([{ method: "checkScript", args: [{ source: most }] }]);
  });

  it("refuses a longer text, and any other field, before the app checks it", async () => {
    const { fake, api } = client();

    expect(
      await refusedFields(
        api.checkScript({ source: `${"é".repeat(SCRIPT_CHECK_MAX_BYTES / 2)}x` }),
      ),
    ).toEqual(["source"]);
    expect(
      await refusedFields(api.checkScript({ source: "", api: 1 } as unknown as { source: string })),
    ).toEqual([""]);
    expect(fake.calls).toEqual([]);
  });
});

/** Whether a text of any kind fits somewhere in `T`: `true`, or `boolean` for some of a union. */
type HoldsText<T> = string extends T
  ? true
  : T extends object
    ? { [Key in keyof T]: HoldsText<T[Key]> }[keyof T]
    : false;

/** Compiles only for `false`, so the type check fails where `T` can be true. */
type Never<T extends false> = T;

describe("validated, the live view's textures (ADR-0079)", () => {
  it.each<TexturesChange>(["accept", "decline", "download", "cancel_download", "choose_file"])(
    "passes the word %s on, and nothing of a file or an address with it",
    async (change) => {
      const { fake, api } = client();

      await api.textures();
      await api.changeTextures(change);

      expect(fake.calls).toEqual([
        { method: "textures", args: [] },
        { method: "changeTextures", args: [change] },
      ]);
    },
  );

  it("answers with a type no path and no file's name fits in", () => {
    const status: Never<HoldsText<TexturesStatus>> = false;
    // The check itself: one text in one of several states is found.
    const text: HoldsText<{ now: { state: "ready" } | { state: "failed"; path: string } }> = true;

    expect([status, text]).toEqual([false, true]);
  });

  it("refuses any other word", async () => {
    const { fake, api } = client();

    expect(await refusedFields(api.changeTextures("Accept" as "accept"))).toEqual(["change"]);
    expect(fake.calls).toEqual([]);
  });

  it("passes as many names as a picture has, each up to its bytes", async () => {
    const { fake, api } = client();
    const states = Array.from({ length: TEXTURE_STATES_MAX }, () => "minecraft:stone");
    states[1] = "é".repeat(TEXTURE_STATE_MAX_BYTES / 2);

    await api.texturePack({ states });

    expect(fake.calls).toEqual([{ method: "texturePack", args: [{ states }] }]);
  });

  it("refuses one name more, a longer one and any other field", async () => {
    const { fake, api } = client();
    const long = `${"é".repeat(TEXTURE_STATE_MAX_BYTES / 2)}x`;
    const many = Array.from({ length: TEXTURE_STATES_MAX + 1 }, () => "");

    expect(await refusedFields(api.texturePack({ states: many }))).toEqual(["states"]);
    expect(await refusedFields(api.texturePack({ states: ["", long] }))).toEqual(["states[1]"]);
    expect(
      await refusedFields(
        api.texturePack({ states: [], path: "x" } as unknown as { states: string[] }),
      ),
    ).toEqual([""]);
    expect(fake.calls).toEqual([]);
  });
});

describe("validated, a bot's live view (ADR-0081)", () => {
  const bot = "01900000-0000-7000-8000-00000000000b";
  const LAST_VIEW = 4_294_967_295;

  it("passes a bot and the view's number through, the first and the last one", async () => {
    const { fake, api } = client();

    await api.openLiveView(bot, true);
    await api.nextLiveView(0);
    await api.askLiveViewPicture(LAST_VIEW);
    await api.closeLiveView(LAST_VIEW);

    expect(fake.calls).toEqual([
      { method: "openLiveView", args: [bot, true] },
      { method: "nextLiveView", args: [0] },
      { method: "askLiveViewPicture", args: [LAST_VIEW] },
      { method: "closeLiveView", args: [LAST_VIEW] },
    ]);
  });

  it("refuses a bot's ID that's none, and a number that can't be a view's", async () => {
    const { fake, api } = client();

    expect(await refusedFields(api.openLiveView("../me", false))).toEqual(["bot_id"]);
    for (const none of [-1, 1.5, LAST_VIEW + 1, Number.NaN]) {
      expect(await refusedFields(api.nextLiveView(none))).toEqual(["view"]);
      expect(await refusedFields(api.askLiveViewPicture(none))).toEqual(["view"]);
      expect(await refusedFields(api.closeLiveView(none))).toEqual(["view"]);
    }
    expect(fake.calls).toEqual([]);
  });
});

describe("validated, a conversion to a script (ADR-0046)", () => {
  const jump = {
    action: { type: "jump" },
    schedule: { type: "at_start" },
    probability: 100,
  } as const;

  it("passes a step mode's steps through", async () => {
    const { fake, api } = client();

    await api.convertToScript({ steps: [jump] });

    expect(fake.calls).toEqual([{ method: "convertToScript", args: [{ steps: [jump] }] }]);
  });

  it("refuses steps the wire can't carry, and any other field, before the app converts them", async () => {
    const { fake, api } = client();

    expect(
      await refusedFields(api.convertToScript({ steps: [{ ...jump, probability: 1.5 }] })),
    ).toEqual(["steps[0].probability"]);
    expect(
      await refusedFields(
        api.convertToScript({ steps: [], name: "x" } as unknown as { steps: [] }),
      ),
    ).toEqual([""]);
    expect(fake.calls).toEqual([]);
  });
});

describe("validated, a watch of live facts (ADR-0063, F6)", () => {
  /** The `n`th bot's ID. */
  const botOf = (n: number) => `01900000-0000-7000-8000-${String(n).padStart(12, "0")}`;
  /** Bots 1 to `count`, each with its vitals. */
  const many = (count: number): WatchBotRequest[] =>
    Array.from({ length: count }, (_, n) => ({ bot_id: botOf(n + 1), parts: ["vitals"] }));

  it.each<[string, WatchBotRequest[]]>([
    ["none, which ends the watch", []],
    ["one bot with every part", [{ bot_id: ID, parts: ["vitals", "place", "inventory"] }]],
    ["as many bots as a watch takes", many(WATCH_MAX_BOTS)],
    [
      "many bots' vitals beside one bot's inventory",
      [...many(3), { bot_id: USER.replace(/2$/, "9"), parts: ["inventory"] }],
    ],
  ])("passes %s through", async (_, bots) => {
    const { fake, api } = client();

    await api.watchFacts({ bots });

    expect(fake.calls).toEqual([{ method: "watchFacts", args: [{ bots }] }]);
  });

  it.each<[string, WatchBotRequest[], string]>([
    ["more bots than a watch takes", many(WATCH_MAX_BOTS + 1), "bots"],
    ["a bot named twice", [...many(1), ...many(1)], "bots"],
    ["a bot without a part", [{ bot_id: ID, parts: [] }], "bots"],
    ["a part named twice", [{ bot_id: ID, parts: ["vitals", "vitals"] }], "bots"],
    [
      "the place and the inventory of two bots",
      [
        { bot_id: ID, parts: ["place"] },
        { bot_id: USER, parts: ["inventory"] },
      ],
      "bots",
    ],
    ["a name for an ID", [{ bot_id: "AfkBot1", parts: ["vitals"] }], "bots[0].bot_id"],
    [
      "a part the server doesn't know",
      [{ bot_id: ID, parts: ["chat" as FactsPart] }],
      "bots[0].parts[0]",
    ],
  ])("refuses %s before the call", async (_, bots, field) => {
    const { fake, api } = client();

    expect(await refusedFields(api.watchFacts({ bots }))).toEqual([field]);
    expect(fake.calls).toEqual([]);
  });

  it("refuses any other field", async () => {
    const { api } = client();
    const request = { bots: [], lease: 60 } as unknown as WatchRequest;

    expect(await refusedFields(api.watchFacts(request))).toEqual([""]);
  });
});

describe("validated, the window's theme (ADR-0020, S94)", () => {
  it.each(["light", "dark", "windows"] as const)("passes %s through", async (theme) => {
    const { fake, api } = client();

    await api.setWindowTheme(theme);

    expect(fake.calls).toEqual([{ method: "setWindowTheme", args: [theme] }]);
  });

  it("refuses anything else before the call", async () => {
    const { fake, api } = client();

    expect(await refusedFields(api.setWindowTheme("Dark" as "dark"))).toEqual(["theme"]);
    expect(fake.calls).toEqual([]);
  });
});

describe("validated", () => {
  it("passes valid inputs through unchanged", async () => {
    const { fake, api } = client();

    await api.login({ username: "AfkBot1", password: "placeholder password" });
    await api.loginMfa("123456");
    await api.sessions(ID, PAGE_MAX);
    await api.users(undefined, undefined);
    await api.patchUser(ID, { disabled: true });
    await api.setServerProfile({ url: "https://example.com" });
    await api.me();

    expect(fake.calls.map((call) => call.method)).toEqual([
      "login",
      "loginMfa",
      "sessions",
      "users",
      "patchUser",
      "setServerProfile",
      "me",
    ]);
    expect(fake.calls[0]?.args).toEqual([
      { username: "AfkBot1", password: "placeholder password" },
    ]);
  });

  it("refuses a username that breaks the server's rule, before the call", async () => {
    const { fake, api } = client();

    for (const username of ["ab", "a".repeat(USERNAME_MAX_CHARS + 1), "_bot", "bot name", "bøt"]) {
      expect(await refusedFields(api.login({ username, password: "x" }))).toEqual(["username"]);
    }
    expect(fake.calls).toEqual([]);
  });

  it("caps the login and step-up password", async () => {
    const { api } = client();
    const long = "p".repeat(PASSWORD_MAX_CHARS + 1);

    expect(await refusedFields(api.login({ username: "AfkBot1", password: long }))).toEqual([
      "password",
    ]);
    expect(await refusedFields(api.stepUp({ password: long }))).toEqual(["password"]);
  });

  it("checks a new password's length and characters", async () => {
    const { api } = client();

    for (const new_password of [
      "short",
      "n".repeat(NEW_PASSWORD_MAX_CHARS + 1),
      "has a\ttab in it ok",
    ]) {
      expect(await refusedFields(api.changePassword({ new_password }))).toEqual(["new_password"]);
    }
  });

  it("checks a registration's invite, username and password together", async () => {
    const { api } = client();

    const fields = await refusedFields(
      api.register({ invite: "i".repeat(TOKEN_MAX_CHARS + 1), username: "x", password: "short" }),
    );

    expect(fields.sort()).toEqual(["invite", "password", "username"]);
  });

  it("refuses an empty or overlong code under its own name", async () => {
    const { api } = client();

    expect(await refusedFields(api.loginMfa(""))).toEqual(["code"]);
    expect(await refusedFields(api.mfaConfirm("1".repeat(CODE_MAX_CHARS + 1)))).toEqual(["code"]);
  });

  it("refuses an ID that isn't one, and a page size out of range", async () => {
    const { api } = client();

    expect(await refusedFields(api.revokeSession("not-an-id"))).toEqual(["id"]);
    expect(await refusedFields(api.revokeInvite("01900000-0000-4000-8000-000000000001"))).toEqual([
      "id",
    ]);
    expect(await refusedFields(api.sessions("x", 0))).toEqual(["before", "limit"]);
    expect(await refusedFields(api.invites(undefined, PAGE_MAX + 1))).toEqual(["limit"]);
    expect(await refusedFields(api.users(undefined, 1.5))).toEqual(["limit"]);
  });

  it("refuses a patch without exactly one change, on the request as a whole", async () => {
    const { api } = client();

    expect(await refusedFields(api.patchUser(ID, {}))).toEqual([""]);
    expect(await refusedFields(api.patchUser(ID, { role: "admin", disabled: true }))).toEqual([""]);
  });

  it("refuses the owner role for an invite or a patch", async () => {
    const { api } = client();

    expect(await refusedFields(api.createInvite({ role: "owner" }))).toEqual(["role"]);
    expect(await refusedFields(api.patchUser(ID, { role: "owner" }))).toEqual(["role"]);
  });

  it("caps the server profile in bytes", async () => {
    const { api } = client();

    expect(
      await refusedFields(api.setServerProfile({ url: "é".repeat(SERVER_URL_MAX_BYTES / 2 + 1) })),
    ).toEqual(["url"]);
    expect(
      await refusedFields(
        api.setServerProfile({
          url: "https://example.com",
          ca_pem: "c".repeat(CA_PEM_MAX_BYTES + 1),
        }),
      ),
    ).toEqual(["ca_pem"]);
  });

  it("refuses a field the server doesn't know", async () => {
    const { api } = client();
    const request = { url: "https://example.com", insecure: true };

    expect(await refusedFields(api.setServerProfile(request))).toEqual([""]);
  });

  it("passes valid account inputs through unchanged", async () => {
    const { fake, api } = client();

    await api.startLink();
    await api.startBedrockLink();
    await api.linkStatus(ID);
    await api.createOfflineAccount({ name: "AfkBot_1" });
    await api.accounts(ID, PAGE_MAX);
    await api.accountsAwaitingApproval(undefined, undefined);
    await api.account(ID);
    await api.deleteAccount(ID);
    await api.approveAccount(ID);
    await api.refuseAccount(ID);
    await api.relinkAccount(ID);
    await api.accountGrants(ID, USER, 1);
    await api.grantCandidates(ID, "a");
    await api.grantCandidates(ID, "a_B.c-");
    await api.createGrant(ID, { username: "afkbot2", level: "control" });
    await api.changeGrant(ID, USER, { level: "manage" });
    await api.revokeGrant(ID, USER);
    await api.openVerificationLink();
    await api.watchEvents(() => undefined);

    expect(fake.calls).toHaveLength(19);
    expect(fake.calls[14]?.args).toEqual([ID, { username: "afkbot2", level: "control" }]);
  });

  it("refuses an offline name that isn't a Minecraft name, before the call", async () => {
    const { fake, api } = client();

    for (const name of ["ab", "a".repeat(MC_NAME_MAX_CHARS + 1), "Afk Bot", "Afk-Bot", "Bøt1"]) {
      expect(await refusedFields(api.createOfflineAccount({ name }))).toEqual(["name"]);
    }
    expect(fake.calls).toEqual([]);
  });

  it("checks a grant's username and level, and every ID it names", async () => {
    const { fake, api } = client();
    const owner = { username: "ab", level: "owner" } as never;

    expect((await refusedFields(api.createGrant("x", owner))).sort()).toEqual([
      "id",
      "level",
      "username",
    ]);
    expect(
      (await refusedFields(api.changeGrant(ID, "y", { level: "admin" } as never))).sort(),
    ).toEqual(["level", "user"]);
    expect(await refusedFields(api.revokeGrant("x", USER))).toEqual(["id"]);
    expect(
      await refusedFields(
        api.createGrant(ID, { username: "afkbot2", level: "view", note: 1 } as never),
      ),
    ).toEqual([""]);
    expect(fake.calls).toEqual([]);
  });

  it("passes valid bot and mode reads through unchanged", async () => {
    const { fake, api } = client();

    await api.bots(ID, PAGE_MAX);
    await api.bots(undefined, undefined);
    await api.bot(ID);
    await api.modes(ID, 1);

    expect(fake.calls.map((call) => [call.method, call.args])).toEqual([
      ["bots", [ID, PAGE_MAX]],
      ["bots", [undefined, undefined]],
      ["bot", [ID]],
      ["modes", [ID, 1]],
    ]);
  });

  it("refuses a bot or mode ID that isn't one, and a page out of range", async () => {
    const { fake, api } = client();

    expect(await refusedFields(api.bots("x", 0))).toEqual(["before", "limit"]);
    expect(await refusedFields(api.bot("x"))).toEqual(["id"]);
    expect(await refusedFields(api.modes(undefined, PAGE_MAX + 1))).toEqual(["limit"]);
    expect(fake.calls).toEqual([]);
  });

  describe("the mode writes (S82)", () => {
    const step = {
      action: { type: "look", yaw: -12.5, pitch: 0 },
      schedule: { type: "every", interval_ms: 45_000, jitter_ms: 0 },
      probability: 100,
    } as const;
    const create = { name: "Fishing", visibility: "private", steps: [step] } as const;
    const update = { version: 2, ...create };

    /** What the local check says about `request`, by path. */
    async function refusals(request: unknown): Promise<[string, string][]> {
      const { api } = client();
      try {
        await api.createMode(request as Parameters<typeof api.createMode>[0]);
      } catch (rejection) {
        return ((rejection as ApiError).error.fields ?? []).map((field) => [
          field.path,
          field.message,
        ]);
      }
      return [];
    }

    /** `create` with its one step changed by `change`. */
    const stepWith = (change: object) => ({ ...create, steps: [{ ...step, ...change }] });

    it("passes valid writes through unchanged, an action of every kind's fields", async () => {
      const { fake, api } = client();
      const steps = [
        step,
        {
          action: { type: "rotate_random", max_yaw: 30, max_pitch: 10 },
          schedule: { type: "at_start" },
          probability: 1,
        },
        { action: { type: "sneak", on: true }, schedule: { type: "on_respawn" }, probability: 255 },
        {
          action: { type: "select_hotbar_slot", slot: 8 },
          schedule: { type: "at_start" },
          probability: 0,
        },
        {
          action: { type: "send_chat", message: "/spawn" },
          schedule: { type: "at_start" },
          probability: 50,
        },
      ] as const;
      const all = { name: "Fishing", visibility: "shared", steps: [...steps] } as const;

      await api.createMode(all as never);
      await api.createModeWithCommands(create as never);
      await api.updateMode(ID, update as never);
      await api.updateModeWithCommands(ID, update as never);
      await api.deleteMode(ID);

      expect(fake.calls.map((call) => [call.method, call.args])).toEqual([
        ["createMode", [all]],
        ["createModeWithCommands", [create]],
        ["updateMode", [ID, update]],
        ["updateModeWithCommands", [ID, update]],
        ["deleteMode", [ID]],
      ]);
    });

    describe("a scripted mode's body (ADR-0044, E5)", () => {
      const script = {
        source: "fn on_join(first) {\n    keys.jump.tap();\n}\n",
        leash: 8,
        tool_guard: 2,
        block_guard: ["cobblestone"],
        messages: [
          {
            key: "pay",
            text: "/pay AfkMain {amount}",
            values: [{ name: "amount", type: "decimal", min: 1, max: 1_000_000, places: 2 }],
          },
        ],
        patterns: [
          {
            key: "balance",
            when: "reply",
            text: "Balance: {amount} coins",
            captures: [{ name: "amount", type: "amount", min: 0, max: 1e9, decimal_mark: "." }],
          },
        ],
        signs: [
          {
            key: "price",
            lines: ["{price}"],
            values: [{ name: "price", type: "integer", min: 1, max: 1_000_000 }],
          },
        ],
      } as const;
      const scripted = { name: "Balance", visibility: "private", steps: [], script } as const;

      it("passes a body through unchanged, leaving every rule to the server", async () => {
        const { fake, api } = client();
        const ruleBroken = { ...scripted, script: { ...script, leash: 0, block_guard: ["!!"] } };

        await api.createMode(scripted as never);
        await api.updateMode(ID, { version: 2, ...ruleBroken } as never);

        expect(fake.calls.map((call) => call.args)).toEqual([
          [scripted],
          [ID, { version: 2, ...ruleBroken }],
        ]);
      });

      it("refuses what the wire can't carry: a number past a byte, an unknown type or field", async () => {
        expect(await refusals({ ...scripted, script: { ...script, leash: 256 } })).toEqual([
          ["script.leash", expect.any(String)],
        ]);
        expect(
          await refusals({
            ...scripted,
            script: { ...script, patterns: [{ ...script.patterns[0], when: "sometimes" }] },
          }),
        ).toEqual([["script.patterns[0].when", expect.any(String)]]);
        expect(await refusals({ ...scripted, script: { ...script, api: 1 } })).toEqual([
          ["script", expect.any(String)],
        ]);
        // An older app's body, without `signs`: this app never sends one (Plan.md P16.15).
        const { signs: _left, ...older } = script;
        expect(await refusals({ ...scripted, script: older })).toEqual([
          ["script.signs", expect.any(String)],
        ]);
      });
    });

    it("takes every action the generated type holds", async () => {
      for (const type of ACTION_KINDS) {
        expect(await refusals(stepWith({ action: { type } }))).toEqual([]);
      }
    });

    it("leaves every rule inside the wire type to the server", async () => {
      for (const request of [
        stepWith({ probability: 0 }),
        stepWith({ probability: 101 }),
        stepWith({ probability: 255 }),
        stepWith({ action: { type: "look", yaw: 500, pitch: -500 } }),
        stepWith({ action: { type: "select_hotbar_slot", slot: 255 } }),
        stepWith({ schedule: { type: "every", interval_ms: 0, jitter_ms: 4_294_967_295 } }),
        // A field a type needs but doesn't have: the server's "is required for this type".
        stepWith({ action: { type: "look" }, schedule: { type: "every" } }),
        // A field a type doesn't take: the server's "isn't used by this type".
        stepWith({ action: { type: "jump", yaw: 1 } }),
      ]) {
        expect(await refusals(request)).toEqual([]);
      }
    });

    it.each([
      ["no chance at all", { probability: Number.NaN }, "steps[0].probability", "must be a number"],
      [
        "a part of a percent",
        { probability: 50.5 },
        "steps[0].probability",
        "must be a whole number",
      ],
      ["a chance past a byte", { probability: 256 }, "steps[0].probability", "is out of range"],
      ["a chance below zero", { probability: -1 }, "steps[0].probability", "is out of range"],
      [
        "an infinite chance",
        { probability: Number.POSITIVE_INFINITY },
        "steps[0].probability",
        "must be a number",
      ],
      [
        "an angle that isn't a number",
        { action: { type: "look", yaw: Number.NaN, pitch: 0 } },
        "steps[0].action.yaw",
        "must be a number",
      ],
      [
        "an infinite angle",
        { action: { type: "rotate_random", max_yaw: Number.POSITIVE_INFINITY, max_pitch: 0 } },
        "steps[0].action.max_yaw",
        "must be a number",
      ],
      [
        "a wait past 32 bits",
        { schedule: { type: "every", interval_ms: 4_294_967_296, jitter_ms: 0 } },
        "steps[0].schedule.interval_ms",
        "is out of range",
      ],
      [
        "a wait that isn't whole milliseconds",
        { schedule: { type: "every", interval_ms: 1_000, jitter_ms: 0.5 } },
        "steps[0].schedule.jitter_ms",
        "must be a whole number",
      ],
    ])("refuses %s at its field", async (_name, change, path, message) => {
      expect(await refusals(stepWith(change))).toEqual([[path, message]]);
    });

    it("checks the name, the steps' count and a chat line in the server's words", async () => {
      expect(await refusals({ ...create, name: "   " })).toEqual([["name", "must not be empty"]]);
      expect(await refusals({ ...create, name: "x".repeat(33) })).toEqual([
        ["name", "must be at most 32 characters"],
      ]);
      expect(await refusals({ ...create, name: ` ${"x".repeat(32)} ` })).toEqual([]);
      expect(await refusals({ ...create, steps: Array.from({ length: 33 }, () => step) })).toEqual([
        ["steps", "must hold at most 32 steps"],
      ]);
      expect(await refusals(stepWith({ action: { type: "send_chat", message: "  " } }))).toEqual([
        ["steps[0].action.message", "must not be empty"],
      ]);
    });

    it("refuses an answer's shape: an unknown field or type never reaches the server", async () => {
      const { fake, api } = client();
      const send = (request: unknown) => api.createMode(request as never);

      expect(await refusedFields(send({ ...create, unlisted_command: false }))).toEqual([""]);
      expect(
        await refusedFields(
          send(stepWith({ action: { type: "send_chat", message: "/x", arguments_hidden: true } })),
        ),
      ).toEqual(["steps[0].action"]);
      expect(await refusedFields(send(stepWith({ action: { type: "dance" } })))).toEqual([
        "steps[0].action.type",
      ]);
      expect(await refusedFields(send(stepWith({ schedule: { type: "at_dawn" } })))).toEqual([
        "steps[0].schedule.type",
      ]);
      expect(await refusedFields(send({ ...create, visibility: "secret" }))).toEqual([
        "visibility",
      ]);
      expect(fake.calls).toEqual([]);
    });

    it("refuses an edit's version and ID", async () => {
      const { fake, api } = client();

      expect(await refusedFields(api.updateMode("x", { ...update, version: 0 } as never))).toEqual([
        "id",
        "version",
      ]);
      expect(await refusedFields(api.deleteMode("x"))).toEqual(["id"]);
      expect(fake.calls).toEqual([]);
    });
  });

  it("passes the servers' settings' valid pages and writes through unchanged", async () => {
    const { fake, api } = client();
    // A character outside the BMP counts once, as the server counts it.
    const longest = "😀".repeat(CONFLICT_TEXT_MAX_CHARS);
    const most = Array.from({ length: CONFLICT_TEXTS_MAX }, (_, n) => `Text ${n}`);
    const formats = Array.from({ length: CHAT_FORMATS_MAX }, () =>
      "😀".repeat(CHAT_FORMAT_MAX_CHARS),
    );
    const create = {
      server: "mc.example.com",
      conflict_texts: [longest, "Two\nlines"],
      chat_formats: formats,
    };
    const update = {
      version: 1,
      server: "mc.example.com:25566",
      conflict_texts: most,
      chat_formats: [],
    };

    await api.serverSettings();
    await api.serverSettings(ID, SERVER_SETTINGS_PAGE_MAX);
    await api.createServerSettings(create);
    await api.updateServerSettings(ID, update);
    await api.deleteServerSettings(ID);

    expect(fake.calls.map((call) => [call.method, call.args])).toEqual([
      ["serverSettings", [undefined, undefined]],
      ["serverSettings", [ID, SERVER_SETTINGS_PAGE_MAX]],
      ["createServerSettings", [create]],
      ["updateServerSettings", [ID, update]],
      ["deleteServerSettings", [ID]],
    ]);
  });

  it("refuses a servers' settings page past 10, too long a text, too many, a version below 1 and a bad ID", async () => {
    const { fake, api } = client();
    const tooLong = "x".repeat(CONFLICT_TEXT_MAX_CHARS + 1);
    const tooMany = Array.from({ length: CONFLICT_TEXTS_MAX + 1 }, (_, n) => `Text ${n}`);

    expect(await refusedFields(api.serverSettings("x", SERVER_SETTINGS_PAGE_MAX + 1))).toEqual([
      "before",
      "limit",
    ]);
    expect(
      await refused(
        api.createServerSettings({
          server: "mc.example.com",
          conflict_texts: ["One", tooLong],
          chat_formats: [],
        }),
      ),
    ).toEqual([{ path: "conflict_texts[1]", message: "must be at most 1024 characters" }]);
    expect(
      await refused(
        api.createServerSettings({ server: "", conflict_texts: tooMany, chat_formats: [] }),
      ),
    ).toEqual([
      { path: "server", message: "must not be empty" },
      { path: "conflict_texts", message: "must hold at most 16 texts" },
    ]);
    expect(
      await refused(
        api.createServerSettings({
          server: "mc.example.com",
          conflict_texts: [],
          chat_formats: ["{sender} : ", "x".repeat(CHAT_FORMAT_MAX_CHARS + 1)],
        }),
      ),
    ).toEqual([{ path: "chat_formats[1]", message: "must be at most 64 characters" }]);
    expect(
      await refused(
        api.updateServerSettings(ID, {
          version: 1,
          server: "mc.example.com",
          conflict_texts: ["One"],
          chat_formats: Array.from({ length: CHAT_FORMATS_MAX + 1 }, () => "{sender} : "),
        }),
      ),
    ).toEqual([{ path: "chat_formats", message: "must hold at most 8 formats" }]);
    expect(
      await refusedFields(
        api.updateServerSettings("x", {
          version: 0,
          server: "mc.example.com",
          conflict_texts: ["One"],
          chat_formats: [],
        }),
      ),
    ).toEqual(["id", "version"]);
    expect(await refusedFields(api.deleteServerSettings("x"))).toEqual(["id"]);
    const unknown = {
      server: "mc.example.com",
      conflict_texts: ["One"],
      chat_formats: [],
      highlights: [],
    };
    expect(await refusedFields(api.createServerSettings(unknown))).toEqual([""]);
    expect(fake.calls).toEqual([]);
  });

  it("passes a chat formats' preview at its caps and refuses one past them (R142)", async () => {
    const { fake, api } = client();
    // A character outside the BMP counts once, as the server counts it.
    const longest = {
      chat_formats: Array.from({ length: CHAT_FORMATS_MAX }, () => "{sender} : "),
      line: "😀".repeat(CHAT_PREVIEW_LINE_MAX_CHARS),
    };

    await api.previewChatFormats(longest);

    expect(fake.calls.map((call) => [call.method, call.args])).toEqual([
      ["previewChatFormats", [longest]],
    ]);
    expect(
      await refused(
        api.previewChatFormats({
          chat_formats: ["x".repeat(CHAT_FORMAT_MAX_CHARS + 1)],
          line: "x".repeat(CHAT_PREVIEW_LINE_MAX_CHARS + 1),
        }),
      ),
    ).toEqual([
      { path: "chat_formats[0]", message: "must be at most 64 characters" },
      { path: "line", message: "must be at most 1024 characters" },
    ]);
    expect(
      await refusedFields(
        api.previewChatFormats({ chat_formats: [], line: "", extra: 1 } as never),
      ),
    ).toEqual([""]);
    expect(fake.calls).toHaveLength(1);
  });

  it("passes valid bot writes through unchanged", async () => {
    const { fake, api } = client();
    const address = "a".repeat(SERVER_ADDRESS_MAX_CHARS);

    await api.patchBot(ID, { server_address: "play.example.com:25566" });
    await api.patchBot(ID, { server_address: address });
    await api.setBotMode(ID, { mode_id: ID });
    await api.startBot(ID);
    await api.stopBot(ID);
    await api.restartBot(ID);
    await api.resetBot(ID);
    await api.resumeBot(ID);

    expect(fake.calls.map((call) => [call.method, call.args])).toEqual([
      ["patchBot", [ID, { server_address: "play.example.com:25566" }]],
      ["patchBot", [ID, { server_address: address }]],
      ["setBotMode", [ID, { mode_id: ID }]],
      ["startBot", [ID]],
      ["stopBot", [ID]],
      ["restartBot", [ID]],
      ["resetBot", [ID]],
      ["resumeBot", [ID]],
    ]);
  });

  it("refuses a bot write's bad ID, an empty or too long address and a mode that isn't an ID", async () => {
    const { fake, api } = client();

    expect(await refusedFields(api.patchBot("x", { server_address: "" }))).toEqual([
      "id",
      "server_address",
    ]);
    expect(
      await refusedFields(
        api.patchBot(ID, { server_address: "a".repeat(SERVER_ADDRESS_MAX_CHARS + 1) }),
      ),
    ).toEqual(["server_address"]);
    expect(await refusedFields(api.setBotMode(ID, { mode_id: "x" }))).toEqual(["mode_id"]);
    for (const call of [
      api.startBot("x"),
      api.stopBot("x"),
      api.restartBot("x"),
      api.resetBot("x"),
      api.resumeBot("x"),
    ]) {
      expect(await refusedFields(call)).toEqual(["id"]);
    }
    expect(fake.calls).toEqual([]);
  });

  it("passes the chat's valid pages, lines and commands through unchanged", async () => {
    const { fake, api } = client();
    const longest = "é".repeat(CHAT_MESSAGE_MAX_UNITS);
    const emoji = "😀".repeat(CHAT_MESSAGE_MAX_UNITS / 2);

    await api.botChat(ID);
    await api.botChat(ID, 1, PAGE_MAX);
    await api.sendChat(ID, { message: `  ${longest}  ` });
    await api.sendChat(ID, { message: emoji });
    await api.sendChat(ID, { message: "/spawn" });
    await api.sendCommand(ID, { message: "  /op AfkBot2" });

    expect(fake.calls.map((call) => [call.method, call.args])).toEqual([
      ["botChat", [ID, undefined, undefined]],
      ["botChat", [ID, 1, PAGE_MAX]],
      ["sendChat", [ID, { message: `  ${longest}  ` }]],
      ["sendChat", [ID, { message: emoji }]],
      ["sendChat", [ID, { message: "/spawn" }]],
      ["sendCommand", [ID, { message: "  /op AfkBot2" }]],
    ]);
  });

  it("refuses the chat's bad ID, cursor and limit, an empty or too long line, and a command without its /", async () => {
    const { fake, api } = client();

    expect(await refusedFields(api.botChat("x", 0, 0))).toEqual(["id", "before", "limit"]);
    expect(await refusedFields(api.botChat(ID, 1.5))).toEqual(["before"]);
    expect(await refused(api.sendChat("x", { message: "   " }))).toEqual([
      { path: "id", message: "must be an ID" },
      { path: "message", message: "must not be empty" },
    ]);
    expect(
      await refused(api.sendChat(ID, { message: `${"😀".repeat(CHAT_MESSAGE_MAX_UNITS / 2)}a` })),
    ).toEqual([
      { path: "message", message: "must be at most 256 characters, an emoji counting as 2" },
    ]);
    expect(await refused(api.sendCommand(ID, { message: "hello /spawn" }))).toEqual([
      { path: "message", message: "must be a command, starting with /" },
    ]);
    expect(fake.calls).toEqual([]);
  });

  it("refuses an account ID that isn't one, and a page out of range", async () => {
    const { fake, api } = client();

    for (const call of [
      api.linkStatus("x"),
      api.account("x"),
      api.deleteAccount("x"),
      api.approveAccount("x"),
      api.refuseAccount("x"),
      api.relinkAccount("x"),
    ]) {
      expect(await refusedFields(call)).toEqual(["id"]);
    }
    expect(await refusedFields(api.accounts("x", 0))).toEqual(["before", "limit"]);
    expect(await refusedFields(api.accountsAwaitingApproval(undefined, PAGE_MAX + 1))).toEqual([
      "limit",
    ]);
    expect(await refusedFields(api.grantCandidates("x", ""))).toEqual(["id", "q"]);
    expect(await refusedFields(api.grantCandidates(ID, "_a"))).toEqual(["q"]);
    expect(await refusedFields(api.grantCandidates(ID, "a b"))).toEqual(["q"]);
    expect(await refusedFields(api.grantCandidates(ID, "a".repeat(33)))).toEqual(["q"]);
    expect(await refusedFields(api.accountGrants("x", "y", 0))).toEqual(["id", "before", "limit"]);
    expect(fake.calls).toEqual([]);
  });
});
