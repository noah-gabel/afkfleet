// node --test spikes/s7-login/claims/rig/rig.test.mjs
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";
import { merge } from "./baseline.mjs";
import { login, search } from "./login.mjs";

const claim = (digest, format = "a") => ({ types: ["string"], formats: [format], digest });
const one = (client) => ({ shown: { GameVersion: "1" }, envelope: {}, "client header": {}, client });

test("a value that changes from login to login has no digest", () => {
  const merged = merge([one({ Same: claim("1"), Drawn: claim("1", "a") }), one({ Same: claim("1"), Drawn: claim("2", "b") })]);
  assert.deepEqual(merged.client.Same, claim("1"));
  assert.deepEqual(merged.client.Drawn, { types: ["string"], formats: ["a", "b"] });
  assert.equal(merged.logins, 2);
  assert.equal(merged.sorted, false);
});

test("a baseline takes two logins, and the same claims in each", () => {
  assert.throws(() => merge([one({})]));
  assert.throws(() => merge([one({ A: claim("1") }), one({})]));
});

const made = login();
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
  const { found: marks, allowed } = found(`| ${value("GameVersion")} | ${value("ServerAddress")} |`);
  assert.deepEqual(marks, []);
  assert.deepEqual(Object.values(allowed), [1, 1]);
});

for (const what of ["DeviceModel", "DeviceId", "Xuid", "Name", "SkinData", "PartyId", "signature", "MemoryTier", "NestedVersion"]) {
  const mark = value(what);
  for (const [how, text] of Object.entries({
    whole: mark,
    "in capitals": mark.toUpperCase(),
    "a piece from its middle": mark.length > 24 ? mark.slice(-13, -1) : mark.slice(0, 11),
    "encoded once more": Buffer.from(mark).toString("base64"),
    hashed: createHash("sha256").update(mark).digest("hex"),
    "a hash's first signs": createHash("sha256").update(mark).digest("hex").slice(0, 12),
  }))
    test(`${what} is found: ${how}`, () => assert.notDeepEqual(found(`the report ${text} goes on`).found, []));
}

test("half of an allowed value is found too", () => assert.notDeepEqual(found(value("GameVersion").slice(0, 16)).found, []));
test("a hash of anything is found", () => assert.notDeepEqual(found(createHash("md5").update("x").digest("hex")).found, []));
test("a search with nothing to look for is an error", () => assert.throws(() => search([], ["."], source)));

test("the rig never names the real run's folder as a path", () => {
  for (const name of ["run.mjs", "login.mjs", "baseline.mjs"]) {
    const text = readFileSync(join(import.meta.dirname, name), "utf8").replace(/^\s*\/\/.*$/gm, "");
    assert.doesNotMatch(text, /"target",\s*"s7-claims"|target[\\/]+s7-claims(?!-)/, name);
  }
});
