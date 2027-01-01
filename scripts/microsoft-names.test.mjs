// Where the app says which name Microsoft's page will show ("Minecraft for Android"), that name belongs to
// the client ID fleet-server signs in with, and no service tells us it. So a change of one without the other
// is red here: read the name on Microsoft's page again, and write down what it shows.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const read = (...parts) => readFileSync(path.join(ROOT, ...parts), "utf8");

/** What `pattern` finds in `text`, where it has to be there once. */
function only(text, pattern) {
  const found = [...text.matchAll(pattern)];
  assert.equal(found.length, 1, `${pattern} is there ${found.length} times`);
  return found[0][1];
}

/** The names the app says, by the edition. */
function names() {
  const texts = read("packages", "ui", "src", "features", "accounts", "texts.ts");
  const table = only(texts, /^const MICROSOFT_NAMES: [^=]+= \{\n([^}]*)\};$/gm);
  return Object.fromEntries(
    [...table.matchAll(/^ {2}(\w+): "([^"]+)",$/gm)].map(([, edition, name]) => [edition, name]),
  );
}

test("the app names only what was read on Microsoft's page", () => {
  assert.deepEqual(names(), { bedrock: "Minecraft for Android" });
});

test("a Bedrock account is signed in with the client ID that name belongs to", () => {
  const serve = read("crates", "fleet-server", "src", "cli", "serve.rs");
  const bedrock = read("crates", "fleet-server", "src", "infra", "msauth", "bedrock", "mod.rs");

  assert.equal(only(serve, /\bBedrockClient::(\w+),/g), "Android");
  assert.equal(only(bedrock, /Self::Android => "([0-9a-f]{16})",/g), "0000000048183522");
});
