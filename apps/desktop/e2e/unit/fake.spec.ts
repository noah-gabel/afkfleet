// The fake backend against the command contract (Plan.md P8.9): it answers exactly the
// commands src-tauri/tests/ipc-contract.json lists, the ones the Rust side registers.
import { readFileSync } from "node:fs";

import type { AuditPage } from "@afkfleet/ui/generated/AuditPage";
import type { BotFacts } from "@afkfleet/ui/generated/BotFacts";
import type { BotPage } from "@afkfleet/ui/generated/BotPage";
import type { ChatPage } from "@afkfleet/ui/generated/ChatPage";
import type { LinkStartedResponse } from "@afkfleet/ui/generated/LinkStartedResponse";
import type { ModePage } from "@afkfleet/ui/generated/ModePage";
import type { ModeResponse } from "@afkfleet/ui/generated/ModeResponse";
import type { ServerSettingsResponse } from "@afkfleet/ui/generated/ServerSettingsResponse";
import type { WatchResponse } from "@afkfleet/ui/generated/WatchResponse";
import { expect, test } from "@playwright/test";

import {
  ADMIN,
  BEDROCK_NAME,
  COMMANDS,
  FakeBackend,
  MEMBER,
  NEW_USER,
  OWNER,
  PASSWORD,
} from "../fake/backend";
import { CONTAINER_OPENS, IN_A_WORLD } from "../fake/facts";

/** The built-in `farm` mode, as the server seeds it. */
const FARM = "01a14202-2800-7000-8000-000000000002";

const CONTRACT: { commands: { command: string }[] } = JSON.parse(
  readFileSync(new URL("../../src-tauri/tests/ipc-contract.json", import.meta.url), "utf8"),
);

test("answers exactly the contract's commands", () => {
  // A command with several acts has an entry for each, side by side.
  const listed = CONTRACT.commands.map((entry) => entry.command);
  expect([...COMMANDS]).toEqual(listed.filter((name, index) => name !== listed[index - 1]));
});

test("answers every one of them", () => {
  const backend = new FakeBackend();

  for (const command of COMMANDS) {
    expect(() => backend.handle(command, {}), command).not.toThrow();
  }
});

test("lists each account's bot, newest first, and the built-in modes", async () => {
  const backend = new FakeBackend();
  backend.handle("login", { request: { username: OWNER, password: PASSWORD } });
  backend.handle("login_mfa", { code: backend.code(OWNER) });
  backend.addAccount(OWNER);
  backend.addAccount(OWNER);
  backend.setBot("AfkBot2", { status: { kind: "reported", state: "online" } });

  const bots = (await backend.handle("bots", {})) as { ok: true; value: BotPage };
  const second = bots.value.items[0];
  const one = await backend.handle("bot", { id: second?.id });
  const missing = await backend.handle("bot", { id: "01900000-0000-7000-8000-0000000000ff" });
  const modes = (await backend.handle("modes", {})) as { ok: true; value: ModePage };

  expect(bots.value.items.map((bot) => bot.account.name)).toEqual(["AfkBot2", "AfkBot1"]);
  expect(second?.status).toEqual({ kind: "reported", state: "online" });
  expect(one).toEqual({ ok: true, value: second });
  expect(missing).toMatchObject({ ok: false, error: { api: { status: 404 } } });
  expect(modes.value.items.map((mode) => mode.name).sort()).toEqual(["afk", "farm", "warp"]);
});

test("links a Bedrock account only for who the host lets, and says nothing of it elsewhere", async () => {
  const backend = new FakeBackend();
  const logIn = (username: string) => {
    backend.handle("login", { request: { username, password: PASSWORD } });
    backend.handle("login_mfa", { code: backend.code(username) });
  };
  const notFound = { ok: false, error: { api: { status: 404, code: "not_found" } } };
  const may = { ok: true, value: { may_link_bedrock: true } };

  logIn(OWNER);
  const off = await backend.handle("start_bedrock_link", {});
  const meWhileOff = await backend.handle("me", {});
  backend.allowBedrock("play.example.com");
  const meWhileOn = await backend.handle("me", {});
  const started = (await backend.handle("start_bedrock_link", {})) as {
    ok: true;
    value: LinkStartedResponse;
  };
  const flow = { id: started.value.flow_id };
  await backend.handle("link_status", flow);
  const linked = await backend.handle("link_status", flow);
  backend.handle("logout", {});
  logIn(MEMBER);
  const forMember = await backend.handle("start_bedrock_link", {});
  const meAsMember = await backend.handle("me", {});

  expect(off).toMatchObject(notFound);
  expect(forMember).toEqual(off);
  expect(meWhileOn).toMatchObject(may);
  for (const me of [meWhileOff, meAsMember]) {
    expect(JSON.stringify(me)).not.toContain("bedrock");
  }
  expect(linked).toMatchObject({
    ok: true,
    value: { status: "linked", name: BEDROCK_NAME, edition: "bedrock" },
  });
});

test("keeps a Bedrock account to its host's servers and to its owner", async () => {
  const backend = new FakeBackend();
  backend.allowBedrock("play.example.com");
  const id = backend.addBedrockAccount(OWNER);
  backend.addBedrockAccount(MEMBER, { name: "Afk Bot#5678" });
  backend.handle("login", { request: { username: OWNER, password: PASSWORD } });
  backend.handle("login_mfa", { code: backend.code(OWNER) });
  const bot = backend.bot(BEDROCK_NAME).id;
  const set = (server_address: string) =>
    backend.handle("patch_bot", { id: bot, request: { server_address } });

  const listed = await set("play.example.com");
  const elsewhere = await set("mc.example.com");
  const shared = await backend.handle("create_grant", {
    id,
    request: { username: MEMBER, level: "view" },
  });
  backend.forbidBedrock();
  const againWhileOff = await backend.handle("relink_account", { id });

  expect(listed).toMatchObject({ ok: true, value: { account: { edition: "bedrock" } } });
  expect(elsewhere).toMatchObject({
    ok: false,
    error: { api: { status: 422, fields: [{ path: "server_address" }] } },
  });
  for (const refused of [shared, againWhileOff]) {
    expect(refused).toMatchObject({ ok: false, error: { api: { status: 409 } } });
  }
});

test("drives a bot: its server, its mode, and each lifecycle call", async () => {
  const backend = new FakeBackend();
  backend.handle("login", { request: { username: OWNER, password: PASSWORD } });
  backend.handle("login_mfa", { code: backend.code(OWNER) });
  backend.addAccount(OWNER);
  const id = backend.bot("AfkBot1").id;
  const address = { server_address: "127.0.0.1:25565" };

  const set = await backend.handle("patch_bot", { id, request: address });
  const farm = await backend.handle("set_bot_mode", { id, request: { mode_id: FARM } });
  const started = await backend.handle("set_bot_running", { id, act: "start" });
  backend.setBot("AfkBot1", { status: { kind: "reported", state: "online" } });
  const restarted = await backend.handle("send_bot_lifecycle", { id, act: "restart" });
  const notPaused = await backend.handle("send_bot_lifecycle", { id, act: "resume" });
  const stopped = await backend.handle("set_bot_running", { id, act: "stop" });
  backend.setBot("AfkBot1", {
    status: { kind: "unplaced", why: "stopped", state: "failed", reason: "crash_loop" },
  });
  const reset = await backend.handle("send_bot_lifecycle", { id, act: "reset" });

  expect(set).toMatchObject({ ok: true, value: { server_address: "127.0.0.1:25565" } });
  expect(farm).toMatchObject({ ok: true, value: { mode_id: FARM } });
  expect(started).toMatchObject({
    ok: true,
    value: { desired_state: "running", status: { kind: "awaiting_report" } },
  });
  expect(restarted).toMatchObject({ ok: true, value: { effect: "sent" } });
  expect(notPaused).toMatchObject({
    ok: false,
    error: { api: { status: 409, code: "bot_not_paused" } },
  });
  expect(stopped).toMatchObject({ ok: true, value: { desired_state: "stopped" } });
  expect(reset).toMatchObject({
    ok: true,
    value: { effect: "cleared", bot: { status: { kind: "unplaced", why: "stopped" } } },
  });
});

test("tells a bot's acts apart, and refuses one that isn't there", async () => {
  const backend = new FakeBackend();
  backend.handle("login", { request: { username: OWNER, password: PASSWORD } });
  backend.handle("login_mfa", { code: backend.code(OWNER) });
  backend.addAccount(OWNER);
  const id = backend.bot("AfkBot1").id;
  backend.refuseNext("set_bot_running stop", 409, "conflict");

  const started = await backend.handle("set_bot_running", { id, act: "start" });
  const stopped = await backend.handle("set_bot_running", { id, act: "stop" });
  const madeUp = await backend.handle("set_bot_running", { id, act: "restart" });

  expect(started).toMatchObject({ ok: true, value: { desired_state: "running" } });
  expect(stopped).toMatchObject({ ok: false, error: { api: { status: 409 } } });
  expect(madeUp).toMatchObject({ ok: false, error: { code: "ipc" } });
  expect(backend.timesCalled("set_bot_running start")).toBe(1);
});

test("lets only a manager choose a mode that sends a command off the allowlist", async () => {
  const backend = new FakeBackend();
  backend.handle("login", { request: { username: OWNER, password: PASSWORD } });
  backend.handle("login_mfa", { code: backend.code(OWNER) });
  backend.addAccount(OWNER);
  const id = backend.bot("AfkBot1").id;
  const modes = (await backend.handle("modes", {})) as { ok: true; value: ModePage };
  const unlisted = modes.value.items.find((mode) => mode.unlisted_command);

  const chosen = await backend.handle("set_bot_mode", { id, request: { mode_id: unlisted?.id } });

  expect(unlisted?.name).toBe("warp");
  expect(chosen).toMatchObject({ ok: true, value: { mode_id: unlisted?.id } });
});

test("refuses a Control holder that mode, and lets them choose a listed one", async () => {
  const backend = new FakeBackend();
  backend.handle("login", { request: { username: OWNER, password: PASSWORD } });
  backend.handle("login_mfa", { code: backend.code(OWNER) });
  backend.addAccount(OWNER);
  const shared = backend.bot("AfkBot1");
  const granted = await backend.handle("create_grant", {
    id: shared.account.id,
    request: { username: MEMBER, level: "control" },
  });
  backend.handle("logout", {});
  backend.handle("login", { request: { username: MEMBER, password: PASSWORD } });
  backend.handle("login_mfa", { code: backend.code(MEMBER) });
  const modes = (await backend.handle("modes", {})) as { ok: true; value: ModePage };
  const unlisted = modes.value.items.find((mode) => mode.unlisted_command);

  const refused = await backend.handle("set_bot_mode", {
    id: shared.id,
    request: { mode_id: unlisted?.id },
  });
  const listed = await backend.handle("set_bot_mode", {
    id: shared.id,
    request: { mode_id: FARM },
  });

  expect(granted).toMatchObject({ ok: true, value: { level: "control" } });
  expect(refused).toMatchObject({ ok: false, error: { api: { status: 403, code: "forbidden" } } });
  expect(listed).toMatchObject({ ok: true, value: { mode_id: FARM } });
});

test("keeps each bot's chat: lines a page at a time, a line sent online, a command through /command", async () => {
  const backend = new FakeBackend();
  backend.handle("login", { request: { username: OWNER, password: PASSWORD } });
  backend.handle("login_mfa", { code: backend.code(OWNER) });
  backend.addAccount(OWNER);
  const id = backend.bot("AfkBot1").id;
  const said = (text: string) =>
    backend.addChat("AfkBot1", {
      at: "2026-10-27T12:00:00.000Z",
      direction: "in",
      kind: "system",
      text,
      truncated: false,
      arguments_hidden: false,
      mine: false,
    });
  const lines = [said("one"), said("two"), said("three")];

  const first = (await backend.handle("bot_chat", { id, limit: 2 })) as {
    ok: true;
    value: ChatPage;
  };
  const rest = await backend.handle("bot_chat", { id, before: first.value.next, limit: 2 });
  const offline = await backend.handle("send_chat", { id, request: { message: "hello" } });
  backend.setBot("AfkBot1", { status: { kind: "reported", state: "online" } });
  backend.chatOutcome = "pending";
  const sent = await backend.handle("send_chat", { id, request: { message: " hello " } });
  const pointed = await backend.handle("send_chat", { id, request: { message: "/op AfkBot2" } });
  const command = await backend.handle("send_command", { id, request: { message: "/op AfkBot2" } });

  expect(first.value.items.map((line) => line.text)).toEqual(["three", "two"]);
  expect(first.value.next).toBe(lines[1]?.id);
  expect(rest).toEqual({ ok: true, value: { items: [lines[0]] } });
  expect(offline).toMatchObject({
    ok: false,
    error: { api: { status: 409, code: "bot_not_online" } },
  });
  expect(sent).toMatchObject({ ok: true, value: { outcome: "pending" } });
  expect(backend.lastSend?.line).toMatchObject({ kind: "user", text: "/op AfkBot2", mine: true });
  expect(pointed).toMatchObject({
    ok: false,
    error: { api: { status: 403, code: "command_needs_step_up" } },
  });
  expect(command).toMatchObject({ ok: true, value: { request_id: backend.lastSend?.request } });
});

test("keeps the servers' settings: the key, the version, and 404", async () => {
  const backend = new FakeBackend();
  backend.handle("login", { request: { username: OWNER, password: PASSWORD } });
  backend.handle("login_mfa", { code: backend.code(OWNER) });
  const request = {
    server: "MC.example.com",
    conflict_texts: ["b", "a\nlines", "b"],
    chat_formats: ["{sender} : ", "[{any}] {sender} : ", "{sender} : "],
  };

  const created = (await backend.handle("create_server_settings", { request })) as {
    ok: true;
    value: ServerSettingsResponse;
  };
  const taken = await backend.handle("create_server_settings", { request });
  const id = created.value.id;
  const edit = {
    server: "mc.example.com:25565",
    conflict_texts: [],
    chat_formats: ["<{sender}> "],
  };
  const stale = await backend.handle("update_server_settings", {
    id,
    request: { version: 2, ...edit },
  });
  const edited = await backend.handle("update_server_settings", {
    id,
    request: { version: 1, ...edit },
  });
  const listed = await backend.handle("server_settings", {});
  const removed = await backend.handle("delete_server_settings", { id });
  const gone = await backend.handle("delete_server_settings", { id });

  expect(created.value).toMatchObject({
    server: "mc.example.com:25565",
    conflict_texts: [{ lines: ["a", "lines"] }, { lines: ["b"] }],
    chat_formats: ["{sender} : ", "[{any}] {sender} : ", "{sender} : "],
    version: 1,
  });
  expect(taken).toMatchObject({
    ok: false,
    error: { api: { status: 422, fields: [{ path: "server", message: "already has settings" }] } },
  });
  expect(stale).toMatchObject({
    ok: false,
    error: { api: { status: 409, code: "server_settings_changed" } },
  });
  expect(edited).toMatchObject({
    ok: true,
    value: { version: 2, conflict_texts: [], chat_formats: ["<{sender}> "] },
  });
  expect(listed).toMatchObject({ ok: true, value: { items: [{ id, version: 2 }] } });
  expect(removed).toEqual({ ok: true });
  expect(gone).toMatchObject({ ok: false, error: { api: { status: 404 } } });
});

test("checks the cap before a taken server, as the server does", async () => {
  const backend = new FakeBackend();
  backend.handle("login", { request: { username: OWNER, password: PASSWORD } });
  backend.handle("login_mfa", { code: backend.code(OWNER) });
  for (let n = 0; n < 100; n += 1) {
    await backend.handle("create_server_settings", {
      request: { server: `mc${n}.example.com`, conflict_texts: ["a"], chat_formats: [] },
    });
  }

  const taken = await backend.handle("create_server_settings", {
    request: { server: "mc0.example.com", conflict_texts: ["a"], chat_formats: [] },
  });

  expect(taken).toMatchObject({ ok: false, error: { api: { status: 409, code: "conflict" } } });
});

test("refuses settings that hold neither a text nor a chat format", async () => {
  const backend = new FakeBackend();
  backend.handle("login", { request: { username: OWNER, password: PASSWORD } });
  backend.handle("login_mfa", { code: backend.code(OWNER) });
  const empty = { server: "mc.example.com", conflict_texts: [], chat_formats: [] };

  const refused = await backend.handle("create_server_settings", { request: empty });

  expect(refused).toMatchObject({
    ok: false,
    error: {
      api: {
        status: 422,
        fields: [
          {
            path: "conflict_texts",
            message: "must hold at least one text, unless a chat format is set",
          },
        ],
      },
    },
  });
});

test("checks an edit's cross-field rule before its lookup and version, as the server's extractor does", async () => {
  const backend = new FakeBackend();
  backend.handle("login", { request: { username: OWNER, password: PASSWORD } });
  backend.handle("login_mfa", { code: backend.code(OWNER) });
  const created = (await backend.handle("create_server_settings", {
    request: { server: "mc.example.com", conflict_texts: ["a"], chat_formats: [] },
  })) as { ok: true; value: ServerSettingsResponse };
  const empty = { server: "mc.example.com", conflict_texts: [], chat_formats: [] };

  const stale = await backend.handle("update_server_settings", {
    id: created.value.id,
    request: { version: 2, ...empty },
  });
  const unknown = await backend.handle("update_server_settings", {
    id: "01900000-0000-7000-8000-000000000999",
    request: { version: 1, ...empty },
  });

  for (const refused of [stale, unknown]) {
    expect(refused).toMatchObject({
      ok: false,
      error: { api: { status: 422, fields: [{ path: "conflict_texts" }] } },
    });
  }
});

test("tries chat formats on a line with a matcher of its own, for Admins and the Owner", async () => {
  const backend = new FakeBackend();
  backend.handle("login", { request: { username: OWNER, password: PASSWORD } });
  backend.handle("login_mfa", { code: backend.code(OWNER) });
  const formats = ["<{sender}> ", "[{any}] {sender} : ", "{{{sender}}} "];
  const tried = (line: string) =>
    backend.handle("preview_chat_formats", { request: { chat_formats: formats, line } });

  expect(await tried("[Clan] Notch : hello")).toEqual({
    ok: true,
    value: { sender: "Notch", format: 1 },
  });
  expect(await tried("{Notch} hi")).toEqual({ ok: true, value: { sender: "Notch", format: 2 } });
  expect(await tried("[x] Admin : hi")).toEqual({
    ok: true,
    value: { sender: "Admin", format: 1 },
  });
  for (const line of [
    "Server restarting soon",
    "[Clan] No : hello",
    "[Clan] Seventeen_letters : hello",
    "[Clan]Notch : hello",
    `[${"x".repeat(33)}] Notch : hello`,
    "[Cl\nan] Notch : hello",
  ])
    expect(await tried(line), line).toEqual({ ok: true, value: {} });
  expect(await tried(`[${"x".repeat(32)}] Notch : hello`)).toEqual({
    ok: true,
    value: { sender: "Notch", format: 1 },
  });
});

test("reads a bot's system lines with its server's formats at each read, so a deleted one reads none", async () => {
  const backend = new FakeBackend();
  backend.handle("login", { request: { username: OWNER, password: PASSWORD } });
  backend.handle("login_mfa", { code: backend.code(OWNER) });
  backend.addAccount(OWNER);
  backend.setBot("AfkBot1", { serverAddress: "MC.example.com:25565" });
  const id = backend.bot("AfkBot1").id;
  const said = (kind: "system" | "chat", text: string) =>
    backend.addChat("AfkBot1", {
      at: "2026-10-27T12:00:00.000Z",
      direction: "in",
      kind,
      text,
      truncated: false,
      arguments_hidden: false,
      mine: false,
      ...(kind === "chat" ? { sender: { name: "Steve" } } : {}),
    });
  said("system", "[Clan] Notch : hello");
  said("chat", "[Clan] Notch : hello");
  said("system", "Server restarting soon");
  const read = async () =>
    ((await backend.handle("bot_chat", { id })) as { ok: true; value: ChatPage }).value.items.map(
      (line) => line.parsed_sender,
    );
  const created = (await backend.handle("create_server_settings", {
    request: {
      server: "mc.example.com",
      conflict_texts: [],
      chat_formats: ["[{any}] {sender} : "],
    },
  })) as { ok: true; value: ServerSettingsResponse };

  const formatted = await read();
  await backend.handle("delete_server_settings", { id: created.value.id });
  const unformatted = await read();

  expect(formatted).toEqual([undefined, undefined, "Notch"]);
  expect(unformatted).toEqual([undefined, undefined, undefined]);
});

test("lets only Admins and the Owner try chat formats", async () => {
  const backend = new FakeBackend();
  backend.handle("login", { request: { username: MEMBER, password: PASSWORD } });
  backend.handle("login_mfa", { code: backend.code(MEMBER) });

  const tried = await backend.handle("preview_chat_formats", {
    request: { chat_formats: ["{sender} : "], line: "Notch : hi" },
  });

  expect(tried).toMatchObject({ ok: false, error: { api: { status: 403, code: "forbidden" } } });
});

test("refuses a preview's format as the server does, at the format it names", async () => {
  const backend = new FakeBackend();
  backend.handle("login", { request: { username: OWNER, password: PASSWORD } });
  backend.handle("login_mfa", { code: backend.code(OWNER) });
  const refused = (chat_formats: readonly string[]) =>
    backend.handle("preview_chat_formats", { request: { chat_formats, line: "Notch : hi" } });

  for (const [format, message] of [
    ["", "must not be empty"],
    ["x".repeat(65), "must be at most 64 characters"],
    [
      "{sender}\n: ",
      "must be one line, without control characters, formatting codes, text-direction marks or invisible characters",
    ],
    ["{Sender} : ", "can hold only {sender} and {any}; write a brace as {{ or }}"],
    ["no placeholder", "must hold {sender} exactly once"],
    ["{sender} {sender} : ", "must hold {sender} exactly once"],
    ["{sender} : {any}", "can hold {any} only before {sender}"],
    ["{any}a{any}b{any}c{sender} : ", "can hold {any} at most twice"],
    ["{any}{sender} : ", "must have text right after each {any}"],
    ["{sender}", "must have text after {sender} that doesn't start with a letter, a digit or _"],
    ["{sender}x", "must have text after {sender} that doesn't start with a letter, a digit or _"],
  ] as const) {
    expect(await refused(["{sender} : ", format])).toMatchObject({
      ok: false,
      error: {
        api: {
          status: 422,
          code: "validation_failed",
          fields: [{ path: "chat_formats[1]", message }],
        },
      },
    });
  }
  expect(await refused(Array.from({ length: 9 }, () => "{sender} : "))).toMatchObject({
    ok: false,
    error: { api: { fields: [{ path: "chat_formats", message: "must hold at most 8 formats" }] } },
  });
  expect(await refused(["{sender} : "])).toEqual({
    ok: true,
    value: { sender: "Notch", format: 0 },
  });
});

/** A signed-in backend for `who`, with its handle. */
function signedIn(who: string) {
  const backend = new FakeBackend();
  backend.handle("login", { request: { username: who, password: PASSWORD } });
  backend.handle("login_mfa", { code: backend.code(who) });
  return backend;
}

const JUMP = { action: { type: "jump" }, schedule: { type: "at_start" }, probability: 100 };
const WARP = {
  action: { type: "send_chat", message: "/warp home" },
  schedule: { type: "at_start" },
  probability: 100,
};

/** A new private mode's request. */
const newMode = (name: string, steps: readonly object[] = [JUMP]) => ({
  name,
  visibility: "private",
  steps,
});

/** The fake's answer's value, which must be one. */
function answered(outcome: unknown): ModeResponse {
  expect(outcome).toMatchObject({ ok: true });
  return (outcome as { value: ModeResponse }).value;
}

test("a mode's create answers it for its viewer, with its flags and at version 1", async () => {
  const backend = signedIn(MEMBER);

  const mode = answered(await backend.handle("create_mode", { request: newMode("Fishing") }));

  expect(mode).toMatchObject({
    name: "Fishing",
    visibility: "private",
    ownership: "mine",
    editable: true,
    deletable: true,
    visibility_editable: false,
    unlisted_command: false,
    version: 1,
  });
  expect(mode.steps[0]?.action.arguments_hidden).toBe(false);
  const listed = (await backend.handle("modes", {})) as { value: ModePage };
  expect(listed.value.items[0]?.id).toBe(mode.id);
});

test("a mode write refuses in the server's order", async () => {
  const backend = signedIn(MEMBER);
  const refused = (command: string, request: object) => backend.handle(command, { request });

  expect(await refused("create_mode", newMode("AFK"))).toMatchObject({
    error: {
      api: { status: 422, fields: [{ path: "name", message: "is a built-in mode's name" }] },
    },
  });
  expect(
    await refused("create_mode", newMode("Fishing", [{ ...JUMP, probability: 0 }])),
  ).toMatchObject({
    error: { api: { fields: [{ path: "steps[0].probability" }] } },
  });
  expect(
    await refused(
      "create_mode",
      newMode("Fishing", [{ action: { type: "look" }, schedule: JUMP.schedule, probability: 100 }]),
    ),
  ).toMatchObject({
    error: {
      api: { fields: [{ path: "steps[0].action.yaw", message: "is required for this type" }] },
    },
  });
  expect(await refused("create_mode", newMode("Fishing", [WARP, WARP]))).toMatchObject({
    error: {
      api: {
        fields: [
          { path: "steps[1]", message: "is a second chat step at start; a mode can have only one" },
        ],
      },
    },
  });
  expect(
    await refused("create_mode", { ...newMode("Fishing"), visibility: "shared" }),
  ).toMatchObject({
    error: { api: { status: 403, code: "forbidden" } },
  });
  expect(await refused("create_mode", newMode("Fishing", [WARP]))).toMatchObject({
    error: { api: { status: 403, code: "mode_needs_step_up" } },
  });
  await refused("create_mode", newMode("Fishing"));
  expect(await refused("create_mode", newMode("FISHING"))).toMatchObject({
    error: {
      api: { status: 422, fields: [{ path: "name", message: "is already another mode's name" }] },
    },
  });
});

test("a mode's owner holds at most 50", async () => {
  const backend = signedIn(MEMBER);
  for (let n = 0; n < 50; n += 1) {
    answered(await backend.handle("create_mode", { request: newMode(`Mode ${n}`) }));
  }

  expect(await backend.handle("create_mode", { request: newMode("One more") })).toMatchObject({
    error: { api: { status: 409, code: "conflict" } },
  });
});

test("a mode's edit is a no-op, stale, in use or written, and its version moves", async () => {
  const backend = signedIn(OWNER);
  const mode = answered(await backend.handle("create_mode", { request: newMode("Fishing") }));
  const edit = (request: object) =>
    backend.handle("update_mode", {
      id: mode.id,
      request: { version: 1, ...newMode("Fishing"), ...request },
    });

  expect(answered(await edit({})).version).toBe(1);
  expect(answered(await edit({ name: "Fishing 2" })).version).toBe(2);
  expect(await edit({ name: "Stale" })).toMatchObject({
    error: { api: { status: 409, code: "mode_changed" } },
  });
  // Another device's change: the version the form holds goes stale.
  backend.changeMode("Fishing 2", { name: "Elsewhere" });
  expect(await edit({ version: 2, name: "Mine" })).toMatchObject({
    error: { api: { status: 409, code: "mode_changed" } },
  });
  backend.usedByOthers("Elsewhere");
  expect(await edit({ version: 3, name: "Mine" })).toMatchObject({
    error: { api: { status: 409, code: "mode_in_use_by_others" } },
  });
  // A bot uses it, whoever's: the delete is refused on that alone, no password asked.
  expect(await backend.handle("delete_mode", { id: mode.id })).toMatchObject({
    error: { api: { status: 409, code: "mode_in_use" } },
  });
});

test("a bot on a mode keeps it from being deleted, and a command off the list needs the twin", async () => {
  const backend = signedIn(OWNER);
  backend.addAccount(OWNER);
  const bot = backend.bot("AfkBot1");
  const mode = answered(await backend.handle("create_mode", { request: newMode("Fishing") }));
  answered(await backend.handle("set_bot_mode", { id: bot.id, request: { mode_id: mode.id } }));

  expect(await backend.handle("delete_mode", { id: mode.id })).toMatchObject({
    error: { api: { status: 409, code: "mode_in_use" } },
  });
  expect(
    await backend.handle("update_mode", {
      id: mode.id,
      request: { version: 1, ...newMode("Fishing", [WARP]) },
    }),
  ).toMatchObject({ error: { api: { status: 403, code: "mode_needs_step_up" } } });
  const edited = answered(
    await backend.handle("update_mode_with_commands", {
      id: mode.id,
      request: { version: 1, ...newMode("Fishing", [WARP]) },
    }),
  );
  expect(edited.unlisted_command).toBe(true);
  answered(await backend.handle("set_bot_mode", { id: bot.id, request: { mode_id: edited.id } }));
  await backend.handle("set_bot_mode", {
    id: bot.id,
    request: { mode_id: "01a14202-2800-7000-8000-000000000001" },
  });
  expect(await backend.handle("delete_mode", { id: mode.id })).toEqual({ ok: true });
});

test("a viewer who can't edit a shared mode sees its command cut, and may not change it", async () => {
  const backend = signedIn(MEMBER);
  const listed = (await backend.handle("modes", {})) as { value: ModePage };
  const warp = listed.value.items.find((mode) => mode.name === "warp");

  expect(warp).toMatchObject({ editable: false, deletable: false, unlisted_command: true });
  expect(warp?.steps[0]?.action).toMatchObject({ message: "/warp", arguments_hidden: true });
  expect(
    await backend.handle("update_mode", {
      id: warp?.id,
      request: { version: 1, ...newMode("warp") },
    }),
  ).toMatchObject({ error: { api: { status: 403, code: "forbidden" } } });
});

test("cuts only a command with arguments, as the server's without_arguments does", async () => {
  const backend = signedIn(OWNER);
  const shared = (name: string, message: string) => ({
    name,
    visibility: "shared",
    steps: [{ ...WARP, action: { type: "send_chat", message } }],
  });
  await backend.handle("create_mode_with_commands", { request: shared("Bare", "/spawn") });
  await backend.handle("create_mode_with_commands", { request: shared("Full", "/warp home") });
  await backend.handle("create_mode_with_commands", { request: shared("Chat", "hello there") });
  await backend.handle("logout", {});
  backend.handle("login", { request: { username: MEMBER, password: PASSWORD } });
  backend.handle("login_mfa", { code: backend.code(MEMBER) });

  const { value } = (await backend.handle("modes", {})) as { value: ModePage };
  const action = (name: string) => value.items.find((mode) => mode.name === name)?.steps[0]?.action;

  expect(action("Bare")).toMatchObject({ message: "/spawn", arguments_hidden: false });
  expect(action("Full")).toMatchObject({ message: "/warp", arguments_hidden: true });
  expect(action("Chat")).toMatchObject({ message: "hello there", arguments_hidden: false });
});

test("lets only Admins and the Owner read the servers' settings", async () => {
  const backend = new FakeBackend();
  backend.handle("login", { request: { username: MEMBER, password: PASSWORD } });
  backend.handle("login_mfa", { code: backend.code(MEMBER) });

  const read = await backend.handle("server_settings", {});

  expect(read).toMatchObject({ ok: false, error: { api: { status: 403, code: "forbidden" } } });
});

test("refuses a command it doesn't know", () => {
  expect(() => new FakeBackend().handle("drop_tables", {})).toThrow();
});

test("holds a watch until a newer one starts or the session ends", async () => {
  const backend = new FakeBackend();
  const signedOut = await backend.handle("watch_events", {});
  backend.handle("login", { request: { username: OWNER, password: PASSWORD } });
  backend.handle("login_mfa", { code: backend.code(OWNER) });
  let settled = 0;
  const first = Promise.resolve(backend.handle("watch_events", {})).then((outcome) => {
    settled += 1;
    return outcome;
  });
  await Promise.resolve();

  expect(settled).toBe(0);
  const second = backend.handle("watch_events", {});
  expect(await first).toEqual({ ok: true });
  backend.handle("logout", {});
  expect(await second).toMatchObject({ ok: false, error: { code: "no_session" } });
  expect(signedOut).toMatchObject({ ok: false, error: { code: "no_session" } });
});

test("pages the audit log newest first, its unreadable rows by ID, and narrows to a target", () => {
  const backend = new FakeBackend();
  backend.handle("login", { request: { username: OWNER, password: PASSWORD } });
  backend.handle("login_mfa", { code: backend.code(OWNER) });
  const target = { kind: "bot" as const, id: "01900000-0000-7000-8000-0000000000b1" };
  const oldest = backend.addAuditEntry({ target });
  const other = backend.addAuditEntry({});
  const unreadable = backend.addUnreadableEntry();

  const first = backend.handle("audit", { limit: 2 }) as { ok: true; value: AuditPage };
  const second = backend.handle("audit", { before: first.value.next, limit: 2 }) as {
    ok: true;
    value: AuditPage;
  };
  const narrowed = backend.handle("audit", { targetKind: "bot", targetId: target.id }) as {
    ok: true;
    value: AuditPage;
  };

  expect(first.value.items.map((entry) => entry.id)).toEqual([other]);
  expect(first.value.unreadable).toEqual([unreadable]);
  expect(first.value.next).toBe(other);
  expect(second.value.items.map((entry) => entry.id)).toEqual([oldest]);
  expect(second.value.next).toBeUndefined();
  expect(narrowed.value.items.map((entry) => entry.id)).toEqual([oldest]);
  expect(narrowed.value.unreadable).toEqual([]);
});

test("disables and releases an agent as the server does", () => {
  const backend = new FakeBackend();
  backend.handle("login", { request: { username: OWNER, password: PASSWORD } });
  backend.handle("login_mfa", { code: backend.code(OWNER) });
  const agent = backend.addAgent("agent-1", { bots: 2 });

  const early = backend.handle("release_agent", { id: agent });
  const disabled = backend.handle("disable_agent", { id: agent });
  const released = backend.handle("release_agent", { id: agent });
  const missing = backend.handle("release_agent", { id: "01900000-0000-7000-8000-0000000000b2" });

  expect(early).toMatchObject({ ok: false, error: { api: { code: "agent_not_disabled" } } });
  expect(disabled).toMatchObject({
    ok: true,
    value: { enabled: false, status: "disabled", bots: 2 },
  });
  expect(released).toMatchObject({ ok: true, value: { bots: 0 } });
  expect(missing).toMatchObject({ ok: false, error: { api: { status: 404 } } });
});

/** `backend` signed in as `username`. */
function signedInAs(backend: FakeBackend, username: string) {
  backend.handle("login", { request: { username, password: PASSWORD } });
  backend.handle("login_mfa", { code: backend.code(username) });
}

test("answers the review as the server does: an unknown user first, then the matrix (S50)", () => {
  const backend = new FakeBackend();
  const owner = backend.userId(OWNER);
  const member = backend.userId(MEMBER);
  const admin = backend.addAdmin(ADMIN);
  const unknown = "01900000-0000-7000-8000-0000000000ff";
  const statusOf = (id: string) => {
    const outcomes = ["user_grants", "shared_accounts"].map((command) =>
      backend.handle(command, { id }),
    ) as { ok: boolean; error?: { api?: { status: number } } }[];
    expect(outcomes[0]).toEqual(outcomes[1]);
    return outcomes[0]?.ok === true ? "ok" : outcomes[0]?.error?.api?.status;
  };

  backend.handle("login", { request: { username: OWNER, password: PASSWORD } });
  backend.handle("login_mfa", { code: backend.code(OWNER) });
  expect([statusOf(member), statusOf(admin), statusOf(owner), statusOf(unknown)]).toEqual([
    "ok",
    "ok",
    403,
    404,
  ]);
  backend.handle("logout", {});

  backend.handle("login", { request: { username: ADMIN, password: PASSWORD } });
  backend.handle("login_mfa", { code: backend.code(ADMIN) });
  expect([statusOf(member), statusOf(admin), statusOf(owner), statusOf(unknown)]).toEqual([
    403, 403, 403, 404,
  ]);
  backend.handle("logout", {});

  backend.handle("login", { request: { username: MEMBER, password: PASSWORD } });
  backend.handle("login_mfa", { code: backend.code(MEMBER) });
  expect([statusOf(member), statusOf(admin), statusOf(owner), statusOf(unknown)]).toEqual([
    403, 404, 404, 404,
  ]);
});

test("lets a grantee leave, once", () => {
  const backend = new FakeBackend();
  const account = backend.addAccount(OWNER);
  backend.share(account, MEMBER, "view");
  signedInAs(backend, MEMBER);

  const left = backend.handle("leave_account", { id: account });
  const again = backend.handle("leave_account", { id: account });

  expect(left).toMatchObject({ ok: true });
  expect(again).toMatchObject({ ok: false, error: { api: { status: 404 } } });
});

test("refuses an account's owner and an Admin whose role gives Manage leaving (S51)", () => {
  const backend = new FakeBackend();
  const owners = backend.addAccount(MEMBER);
  backend.addAdmin(ADMIN);
  backend.share(owners, ADMIN, "view");

  signedInAs(backend, MEMBER);
  const byItsOwner = backend.handle("leave_account", { id: owners });
  backend.handle("logout", {});
  signedInAs(backend, ADMIN);
  const byAnAdmin = backend.handle("leave_account", { id: owners });

  expect(byItsOwner).toMatchObject({ ok: false, error: { api: { status: 403 } } });
  expect(byAnAdmin).toMatchObject({ ok: false, error: { api: { status: 403 } } });
});

test("says leavable where leave_account would answer, and refuses changing one's own grant", () => {
  const backend = new FakeBackend();
  const shared = backend.addAccount(OWNER);
  const own = backend.addAccount(MEMBER);
  backend.share(shared, MEMBER, "manage");
  signedInAs(backend, MEMBER);
  const leavable = (id: string) =>
    (backend.handle("account", { id }) as { value: { leavable: boolean } }).value.leavable;

  const seen = [leavable(shared), leavable(own)];
  const changed = backend.handle("change_grant", {
    id: shared,
    user: backend.userId(MEMBER),
    request: { level: "view" },
  });
  const refused = backend.handle("leave_account", { id: own });
  const left = backend.handle("leave_account", { id: shared });

  expect(seen).toEqual([true, false]);
  expect(changed).toMatchObject({ ok: false, error: { api: { status: 403 } } });
  expect(refused).toMatchObject({ ok: false, error: { api: { status: 403 } } });
  expect(left).toMatchObject({ ok: true });
});

test("says a listed grant is dormant to the Owner alone (S90)", () => {
  const backend = new FakeBackend();
  const account = backend.addAccount(MEMBER);
  const admin = backend.addAdmin(ADMIN);
  backend.share(account, ADMIN, "view");
  const dormant = (outcome: unknown) =>
    (
      outcome as { value: { items: { user: { id: string }; dormant?: boolean }[] } }
    ).value.items.find((grant) => grant.user.id === admin)?.dormant;

  signedInAs(backend, OWNER);
  const toTheOwner = dormant(backend.handle("account_grants", { id: account }));
  backend.handle("logout", {});
  signedInAs(backend, ADMIN);
  const toTheHolder = dormant(backend.handle("account_grants", { id: account }));

  expect(toTheOwner).toBe(true);
  expect(toTheHolder).toBeUndefined();
});

test("the suggestions leave out whoever can't be given a grant, as the server does", () => {
  const backend = new FakeBackend();
  const account = backend.addAccount(OWNER);
  backend.share(account, MEMBER, "view");
  const names = (outcome: unknown) =>
    (outcome as { value: { usernames: string[] } }).value.usernames;

  signedInAs(backend, OWNER);

  expect(
    names(backend.handle("grant_candidates", { id: account, q: OWNER.slice(0, 1) })),
  ).not.toContain(OWNER);
  expect(names(backend.handle("grant_candidates", { id: account, q: MEMBER }))).toEqual([]);
  expect(names(backend.handle("grant_candidates", { id: account, q: NEW_USER }))).toEqual([
    NEW_USER,
  ]);
  expect(
    names(backend.handle("grant_candidates", { id: account, q: NEW_USER.toUpperCase() })),
  ).toEqual([NEW_USER]);
});

/** A fake with the Owner's AfkBot1, in a world, and `username` signed in. */
function inAWorld(username: string, level: "view" | "control" = "view") {
  const backend = new FakeBackend();
  const account = backend.addAccount(OWNER);
  backend.share(account, MEMBER, level);
  backend.addAccount(OWNER);
  backend.setBot("AfkBot1", { live: IN_A_WORLD });
  backend.handle("login", { request: { username, password: PASSWORD } });
  backend.handle("login_mfa", { code: backend.code(username) });
  return {
    backend,
    id: backend.bot("AfkBot1").id,
    watch: (...bots: [string, string[]][]) =>
      backend.handle("watch_facts", {
        request: { bots: bots.map(([bot_id, parts]) => ({ bot_id, parts })) },
      }),
  };
}

test("answers a bot's live view as the app does without one, and its opening as the server does", async () => {
  const owner = inAWorld(OWNER);
  const member = inAWorld(MEMBER, "control");
  const open = ({ backend, id }: { backend: FakeBackend; id: string }, bot = id) =>
    backend.handle("live_view", { act: { act: "open", bot_id: bot, take_over: false } });

  expect(await open(owner)).toEqual({
    ok: true,
    value: { news: "refused", why: "agent_too_old" },
  });
  expect(await open(member)).toMatchObject({ ok: false, error: { api: { status: 403 } } });
  expect(await open(member, member.backend.bot("AfkBot2").id)).toMatchObject({
    ok: false,
    error: { api: { status: 404 } },
  });
  for (const [act, news] of [
    ["next", { news: "ended", why: "closed" }],
    ["picture", { news: "done" }],
    ["close", { news: "done" }],
  ]) {
    expect(await owner.backend.handle("live_view", { act: { act, view: 1 } })).toEqual({
      ok: true,
      value: news,
    });
  }
});

test("answers a watch of live facts with each bot's asked parts, whole", async () => {
  const { id, backend, watch } = inAWorld(OWNER);
  const other = backend.bot("AfkBot2").id;
  const { vitals, held, slots } = IN_A_WORLD.facts;

  const answer = await watch([id, ["inventory", "vitals"]], [other, ["vitals"]]);
  const ended = await watch();

  expect(answer).toEqual({
    ok: true,
    value: {
      expires_in: 30,
      bots: [
        { bot_id: id, status: "watching", facts: { vitals, held, slots } },
        { bot_id: other, status: "watching", facts: { forgotten: ["vitals"] } },
      ],
    },
  });
  expect(ended).toMatchObject({ ok: true, value: { bots: [] } });
});

test("refuses a watch as the server does: a bot nobody may see, and a place below Manage", async () => {
  const { id, backend, watch } = inAWorld(MEMBER, "control");
  const hidden = backend.bot("AfkBot2").id;

  expect(await watch([id, ["vitals"]])).toMatchObject({ ok: true });
  expect(await watch([id, ["vitals"]], [hidden, ["vitals"]])).toMatchObject({
    ok: false,
    error: { api: { status: 404 } },
  });
  expect(await watch([id, ["place"]])).toMatchObject({
    ok: false,
    error: { api: { status: 403 } },
  });
});

test("answers what an event told from then on: what it forgets first, then its values", async () => {
  const { id, backend, watch } = inAWorld(OWNER);
  const facts = async () => {
    const answer = (await watch([id, ["vitals", "place", "inventory"]])) as {
      ok: true;
      value: WatchResponse;
    };
    return answer.value.bots[0]?.facts;
  };
  const changed: BotFacts = { forgotten: ["place"], vitals: { food: 3 }, ...CONTAINER_OPENS };

  const event = backend.tellFacts("AfkBot1", changed);
  const after = await facts();
  backend.tellFacts("AfkBot1", { forgotten: ["vitals", "place", "inventory"] });

  expect(event).toEqual({
    update: "event",
    event: { type: "bot_facts", bot_id: id, facts: changed },
  });
  expect(after?.vitals).toEqual({ food: 3 });
  expect(after?.place).toBeUndefined();
  expect(after?.slots?.find((slot) => slot.slot === 5)).toEqual({ slot: 5, unknown: true });
  expect(after?.slots?.find((slot) => slot.slot === 36)).toEqual(IN_A_WORLD.facts.slots?.[31]);
  expect(await facts()).toEqual({ forgotten: ["vitals", "place", "inventory"] });
});
