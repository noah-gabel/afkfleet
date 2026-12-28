// Fetches the textures for the user's own file (`pnpm mine`) out of Mojang's client jar.
//
//   node scripts/mojang.mjs
//
// The jar comes from Mojang's own server and from nowhere else: no launcher's folder is opened or looked
// for. The version manifest names the version's file with its hash, and that file names the jar with its
// hash and size; both are checked before anything is used. The jar, and what's read from it, stay in
// target/mojang/, which git ignores: the script asks git first and writes nowhere else. In git there are
// only the textures' names (src/shared/pictures/names.json).
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import { crc32, inflateRawSync } from "node:zlib";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const FOLDER = join(ROOT, "target", "mojang");
const NAMES = JSON.parse(readFileSync(join(ROOT, "src/shared/pictures/names.json"), "utf8"));

const MANIFEST = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const HOSTS = new Set(["piston-meta.mojang.com", "piston-data.mojang.com"]);
const MIB = 2 ** 20;
/** No answer may be larger than this, whatever it says about itself. */
const MOST = { manifest: 4 * MIB, version: 1 * MIB, jar: 100 * MIB, entries: 100_000 };
/** A texture is a small picture: neither its bytes nor its sides may be more. */
const MOST_BYTES = 64 * 1024;
const MOST_SIDE = 16;
/** The game's letters and the screen of a chest are whole sheets of pictures: only these two, and as large. */
const SHEETS = { font: 128, chest: 256 };

const sha1 = (bytes) => createHash("sha1").update(bytes).digest("hex");
const refuse = (why) => {
  throw new Error(why);
};

/** Fails unless git ignores `path`: nothing of Mojang's may ever be committed. */
function mustBeIgnored(path) {
  try {
    execFileSync("git", ["check-ignore", "--quiet", path], { cwd: ROOT });
  } catch {
    refuse(`git doesn't ignore ${path}, so nothing is written there`);
  }
}

/** The bytes at `url`, one of Mojang's own two servers', at most `most` of them. */
async function get(url, most) {
  const { protocol, hostname } = new URL(url);
  if (protocol !== "https:" || !HOSTS.has(hostname)) {
    refuse(`not one of Mojang's servers: ${hostname}`);
  }
  const answer = await fetch(url, {
    // Says nothing about who asks or what for.
    headers: { "user-agent": "node" },
    redirect: "error",
    signal: AbortSignal.timeout(180_000),
  });
  if (!answer.ok || answer.body === null) {
    refuse(`${url} answered ${answer.status}`);
  }
  const parts = [];
  let size = 0;
  for await (const part of answer.body) {
    size += part.length;
    if (size > most) {
      refuse(`${url} is larger than ${most} bytes`);
    }
    parts.push(part);
  }
  return Buffer.concat(parts);
}

/** The jar of `version`, from the folder if it's there and still whole, or from Mojang. */
async function jarOf(version) {
  const file = join(FOLDER, `client-${version}.jar`);
  const record = join(FOLDER, `client-${version}.json`);
  if (existsSync(file) && existsSync(record)) {
    const { sha1: hash, size } = JSON.parse(readFileSync(record, "utf8"));
    const jar = readFileSync(file);
    if (jar.length === size && sha1(jar) === hash) {
      return { jar, hash, size, from: "the folder, checked again" };
    }
  }
  const manifest = JSON.parse((await get(MANIFEST, MOST.manifest)).toString("utf8"));
  const listed = manifest.versions.find((one) => one.id === version);
  if (listed === undefined) {
    refuse(`the manifest doesn't know ${version}`);
  }
  const about = await get(listed.url, MOST.version);
  if (sha1(about) !== listed.sha1) {
    refuse(`the file about ${version} isn't the one the manifest names`);
  }
  const { client } = JSON.parse(about.toString("utf8")).downloads;
  if (!Number.isInteger(client.size) || client.size <= 0 || client.size > MOST.jar) {
    refuse(`the jar's size makes no sense: ${client.size}`);
  }
  const jar = await get(client.url, client.size);
  if (jar.length !== client.size || sha1(jar) !== client.sha1) {
    refuse("the jar isn't the one the manifest names");
  }
  mustBeIgnored(file);
  writeFileSync(file, jar);
  writeFileSync(record, JSON.stringify({ sha1: client.sha1, size: client.size }));
  return { jar, hash: client.sha1, size: client.size, from: client.url };
}

/** Where each file in the zip `jar` lies. */
function listOf(jar) {
  let end = jar.length - 22;
  while (end >= 0 && jar.readUInt32LE(end) !== 0x06054b50) {
    end -= 1;
  }
  if (end < 0) {
    refuse("the jar is no zip");
  }
  const count = jar.readUInt16LE(end + 10);
  if (count > MOST.entries) {
    refuse(`the jar has ${count} files`);
  }
  const files = new Map();
  let at = jar.readUInt32LE(end + 16);
  for (let left = count; left > 0; left -= 1) {
    if (jar.readUInt32LE(at) !== 0x02014b50) {
      refuse("the jar's list of files is broken");
    }
    const length = jar.readUInt16LE(at + 28);
    files.set(jar.toString("utf8", at + 46, at + 46 + length), {
      method: jar.readUInt16LE(at + 10),
      crc: jar.readUInt32LE(at + 16),
      packed: jar.readUInt32LE(at + 20),
      size: jar.readUInt32LE(at + 24),
      header: jar.readUInt32LE(at + 42),
    });
    at += 46 + length + jar.readUInt16LE(at + 30) + jar.readUInt16LE(at + 32);
  }
  return files;
}

/** One picture out of `jar`: its bytes as they are, once its sizes and its checksum are right. */
function textureOf(jar, files, name, side, most = MOST_SIDE) {
  const file = files.get(`assets/minecraft/textures/${name}.png`);
  if (file === undefined) {
    refuse(`the jar has no texture ${name}`);
  }
  if (file.size > MOST_BYTES || file.packed > MOST_BYTES) {
    refuse(`${name} is too large`);
  }
  const start =
    file.header + 30 + jar.readUInt16LE(file.header + 26) + jar.readUInt16LE(file.header + 28);
  const packed = jar.subarray(start, start + file.packed);
  const bytes =
    file.method === 8 ? inflateRawSync(packed, { maxOutputLength: MOST_BYTES }) : packed;
  if (bytes.length !== file.size || crc32(bytes) !== file.crc) {
    refuse(`${name} is damaged`);
  }
  const isPicture = bytes.toString("latin1", 1, 4) === "PNG" && bytes.length > 24;
  const [width, height] = isPicture ? [bytes.readUInt32BE(16), bytes.readUInt32BE(20)] : [0, 0];
  if (width !== side || height !== side || side > most) {
    refuse(`${name} is ${width} × ${height}, not ${side} × ${side}`);
  }
  return bytes;
}

mustBeIgnored(join(FOLDER, "textures.json"));
mkdirSync(FOLDER, { recursive: true });
const { jar, hash, size, from } = await jarOf(NAMES.version);
const files = listOf(jar);
const textures = {};
for (const name of new Set([...Object.values(NAMES.items), ...Object.values(NAMES.blocks)])) {
  textures[name] = textureOf(jar, files, name, 16).toString("base64");
}
for (const kind of Object.values(NAMES.vitals)) {
  for (const name of Object.values(kind)) {
    textures[name] = textureOf(jar, files, name, 9).toString("base64");
  }
}
for (const [what, side] of Object.entries(SHEETS)) {
  const name = NAMES.screens[what];
  textures[name] = textureOf(jar, files, name, side, side).toString("base64");
}
writeFileSync(join(FOLDER, "textures.json"), JSON.stringify(textures));
process.stdout.write(
  `client ${NAMES.version}: ${size} bytes, sha1 ${hash}, from ${from}\n` +
    `${Object.keys(textures).length} textures of ${files.size} files read into target/mojang/textures.json\n`,
);
