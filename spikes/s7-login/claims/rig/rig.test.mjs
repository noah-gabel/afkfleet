// node --test spikes/s7-login/claims/rig/rig.test.mjs
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve, sep } from "node:path";
import { after, test } from "node:test";
import { merge } from "./baseline.mjs";
import { login, search } from "./login.mjs";
import { apart, digest, NAMES, wrong } from "./points.mjs";
import { inside } from "./real.mjs";
import { rewritten } from "./relay.mjs";

const claim = (digest, format = "a") => ({ types: ["string"], formats: [format], digest });
const one = (client, requests = {}) => ({
  shown: { GameVersion: "1" },
  envelope: {},
  "client header": {},
  client,
  names: { client: Object.keys(client) },
  requests,
});
const asked = (header, names = Object.keys(header)) => ({
  "GET /v1/join": {
    names: { query: [], header: names, body: [] },
    line: {},
    query: {},
    header,
    body: {},
  },
});

test("a value that changes from login to login has no digest", () => {
  const merged = merge([
    one({ Same: claim("1"), Drawn: claim("1", "a") }),
    one({ Same: claim("1"), Drawn: claim("2", "b") }),
  ]);
  assert.deepEqual(merged.client.Same, claim("1"));
  assert.deepEqual(merged.client.Drawn, { types: ["string"], formats: ["a", "b"] });
  assert.equal(merged.logins, 2);
  assert.equal(merged.sorted, false);
});

test("a baseline takes two logins, and the same claims in each", () => {
  assert.throws(() => merge([one({})]));
  assert.throws(() => merge([one({ A: claim("1") }), one({})]));
});

test("a request's fields are put together the same way, and what has no digest gets none", () => {
  const { digest, ...own } = claim("x");
  const merged = merge([
    one({}, asked({ host: own, agent: claim("1"), drawn: claim("1") })),
    one({}, asked({ host: own, agent: claim("1"), drawn: claim("2") })),
  ]);
  assert.deepEqual(merged.requests["GET /v1/join"].header, {
    agent: claim("1"),
    drawn: own,
    host: own,
  });
  assert.deepEqual(merged.requests["GET /v1/join"].names.header, ["host", "agent", "drawn"]);
});

test("a baseline takes requests alone that are the same each time", () => {
  assert.throws(() => merge([one({}, asked({})), one({})]), /the same requests/);
  assert.throws(() => merge([one({}), one({}, asked({}))]), /the same requests/);
  assert.throws(() =>
    merge([
      one({}, asked({ a: claim("1"), b: claim("1") })),
      one({}, asked({ a: claim("1"), b: claim("1") }, ["b", "a"])),
    ]),
  );
});

const line = (address, port) => `a=candidate:1 1 UDP 2114977791 ${address} ${port} typ host\r\n`;
const answer = (body) =>
  Buffer.from(`HTTP/1.1 200 OK\r\ncontent-length: ${body.length}\r\n\r\n${body}`);
const VIA = { address: "192.0.2.20", port: 25584 };

test("the relay leaves itself as the one way to the listener", () => {
  const { answers, rest } = rewritten(
    answer(`v=0\r\n${line("172.16.0.1", 19132)}${line("10.0.0.2", 19132)}a=end-of-candidates\r\n`),
    "172.16.0.1",
    VIA,
  );
  assert.equal(
    answers.toString(),
    answer(`v=0\r\n${line("192.0.2.20", 25584)}a=end-of-candidates\r\n`).toString(),
  );
  assert.equal(rest.length, 0);
});

test("without the address in the answer no way is left", () => {
  assert.equal(
    rewritten(answer(line("10.0.0.2", 19132)), "172.16.0.1", VIA).answers.toString(),
    answer("").toString(),
  );
});

test("answers come in pieces and several at once", () => {
  const two = Buffer.concat([answer("one"), answer("two")]);
  const first = rewritten(two.subarray(0, answer("one").length + 10), "172.16.0.1", VIA);
  assert.equal(first.answers.toString(), answer("one").toString());
  assert.equal(
    rewritten(
      Buffer.concat([first.rest, two.subarray(answer("one").length + 10)]),
      "172.16.0.1",
      VIA,
    ).answers.toString(),
    answer("two").toString(),
  );
});

/** Every value in there, by the names that lead to it. */
const leaves = (value, path) =>
  value !== null && typeof value === "object"
    ? Object.entries(value).flatMap(([name, one]) =>
        leaves(one, Array.isArray(value) ? path : [...path, name]),
      )
    : [{ path: path.join("."), value }];

test("every value of a made-up login has a mark, but the few that say nothing of whose it is", () => {
  let parts;
  const { marks } = login((made) => (parts = made));
  const { clientHeader, client, playerHeader, player, chain } = parts;
  delete client.UnknownPeople; // there it's the names that have one
  const without = leaves({ clientHeader, client, playerHeader, player, chain }, []).filter(
    ({ value }) =>
      !marks.some((mark) => String(value).toLowerCase().includes(mark.value.toLowerCase())),
  );
  assert.deepEqual(
    without
      .filter(({ value }) => typeof value !== "boolean" && value !== null)
      .map(({ path }) => path),
    ["clientHeader.alg", "playerHeader.alg", "playerHeader.typ", "playerHeader.kid"],
  );
});

const made = login();

test("every header and field of the two requests has a mark of its own", () => {
  const values = made.marks.map((mark) => mark.value);
  for (const [name, text] of Object.entries(made.web)) {
    const lines = text.split("\n");
    for (const line of lines.slice(name === "sdp" ? 0 : 1))
      assert.ok(
        values.some((value) => line.includes(value)),
        `${name}: ${line}`,
      );
    if (name !== "sdp")
      for (const field of lines[0].match(/[?&]\w+=[^& ]+/g))
        assert.ok(field.endsWith("={id}") || values.some((value) => field.endsWith(value)), field);
  }
  assert.equal(new Set(values).size, values.length);
});

const source = made.packet.toString("latin1") + made.marks.map((mark) => mark.value).join("\n");
const TEMP = mkdtempSync(join(tmpdir(), "s7-marks-"));
after(() => rmSync(TEMP, { recursive: true, maxRetries: 5 }));
function found(text) {
  const file = join(TEMP, "report");
  writeFileSync(file, text);
  return search(made.marks, [file], source);
}
const value = (what) => made.marks.find((mark) => mark.what === what).value;

test("the two values may stand there, and are counted", () => {
  const { found: marks, allowed } = found(
    `| ${value("GameVersion")} | ${value("ServerAddress")} |`,
  );
  assert.deepEqual(marks, []);
  assert.deepEqual(Object.values(allowed), [1, 1]);
});

for (const what of [
  "DeviceModel",
  "GetAgent",
  "PostUnknownNumber",
  "QueryVersion",
  "OfferUser",
  "DeviceId",
  "Xuid",
  "Name",
  "SkinData",
  "PartyId",
  "signature",
  "MemoryTier",
  "NestedVersion",
]) {
  const mark = value(what);
  for (const [how, text] of Object.entries({
    whole: mark,
    "in capitals": mark.toUpperCase(),
    "a piece from its middle": mark.length > 24 ? mark.slice(-13, -1) : mark.slice(0, 11),
    "encoded once more": Buffer.from(mark).toString("base64"),
    hashed: createHash("sha256").update(mark).digest("hex"),
    "a hash's first signs": createHash("sha256").update(mark).digest("hex").slice(0, 12),
  }))
    test(`${what} is found: ${how}`, () =>
      assert.notDeepEqual(found(`the report ${text} goes on`).found, []));
}

test("half of an allowed value is found too", () =>
  assert.notDeepEqual(found(value("GameVersion").slice(0, 16)).found, []));
test("a hash of anything is found", () =>
  assert.notDeepEqual(found(createHash("md5").update("x").digest("hex")).found, []));
test("a search with nothing to look for is an error", () =>
  assert.throws(() => search([], ["."], source)));

const BASELINE = JSON.parse(readFileSync(join(import.meta.dirname, "../baseline.json"), "utf8"));
for (const name of NAMES)
  test(`our login's ${name} has the game's form`, () => assert.equal(wrong(name, BASELINE), ""));

// before.json is the baseline as it was with the listener of today and the plugin before the six points.
// These tests compare two files, not the plugin: after a change of the plugin, run the rig's `compared`
// (`run.mjs image compared`), which holds the plugin's own login and requests against the baseline.
const BEFORE = JSON.parse(readFileSync(join(import.meta.dirname, "before.json"), "utf8"));
test("beside the six points nothing of our login is another than before", () => {
  assert.deepEqual(apart(BEFORE, BASELINE), [
    "client > IsEditorMode",
    "client > SelfSignedId",
    "client > ServerAddress",
    "envelope > Certificate",
    "names > client",
    "names > envelope",
    "requests > GET /v1/join > names > query",
    "requests > GET /v1/join > query > protocol",
    "requests > GET /v1/join > query > version",
    "shown > ServerAddress",
  ]);
});
test("the claims stand in the order they had", () => {
  const { client, envelope } = BEFORE.names;
  assert.deepEqual(
    BASELINE.names.client,
    client.filter((name) => name !== "IsEditorMode"),
  );
  assert.deepEqual(
    BASELINE.names.envelope,
    envelope.filter((name) => name !== "Certificate"),
  );
});
test("our login doesn't say what the game doesn't, and names the bot", () => {
  for (const name of [
    "PlayFabId",
    "PartyId",
    "IsPartyLeader",
    "Nonce",
    "ThirdPartyNameOnly",
    "PlatformUserId",
  ])
    assert.ok(!(name in BASELINE.client), name);
  assert.equal(BASELINE.client.ProfileHash.digest, digest(""));
  assert.equal(BASELINE.client.DeviceModel.digest, digest("afkfleet bot"));
  assert.ok(!("platform" in BASELINE.requests["GET /v1/join"].query));
});
test("what's apart is found at any depth", () => {
  const one = { a: { types: ["string"], digest: "1" }, b: [1, 2], c: { d: { types: [] } } };
  assert.deepEqual(apart(one, structuredClone(one)), []);
  assert.deepEqual(apart(one, { a: { types: ["string"] }, b: [2, 1], c: {} }), ["a", "b", "c > d"]);
});

test("the rig's real run writes into the rig's own folder alone", () => {
  const target = resolve(import.meta.dirname, "../../../../target");
  const ours = join(target, "s7-claims-tests");
  assert.equal(inside(join(ours, "one", "real")), join(ours, "one", "real"));
  for (const folder of [
    undefined,
    "",
    ".",
    target,
    ours,
    `${ours}-2`,
    join(ours, "..", "s7-claims"),
    [ours, "one", "..", "..", "s7-claims"].join(sep),
    tmpdir(),
  ])
    assert.throws(() => inside(folder), /isn't a folder of the rig's/, folder);
});

test("the rig never names the real run's folder as a path", () => {
  for (const name of ["run.mjs", "login.mjs", "baseline.mjs", "real.mjs", "relay.mjs"]) {
    const text = readFileSync(join(import.meta.dirname, name), "utf8").replace(/^\s*\/\/.*$/gm, "");
    assert.doesNotMatch(text, /"target",\s*"s7-claims"|target[\\/]+s7-claims(?!-)/, name);
  }
});
