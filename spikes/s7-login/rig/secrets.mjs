// The secrets' test (run.sh): a saved account with a marker in every secret field, and a search for
// what an account holds in everything the tool wrote. It needs no account.
//   node secrets.mjs plant <folder>                 writes saves.json with markers into the folder
//   node secrets.mjs check <saves.json> <path>...   fails if anything of it stands in one of the paths
import { createHash, generateKeyPairSync, randomBytes, sign } from "node:crypto";
import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const mark = (what) => `S7MARK${what}${randomBytes(24).toString("hex")}`;
const url = (value) =>
  Buffer.from(typeof value === "string" ? value : JSON.stringify(value)).toString("base64url");
const NAME = "Marked Player7";
const XUID = "2535477777777777";

function jwt(claims, key) {
  const head = `${url({ alg: "ES384", typ: "JWT" })}.${url(claims)}`;
  return `${head}.${sign("sha384", Buffer.from(head), { key, dsaEncoding: "ieee-p1363" }).toString("base64url")}`;
}

/** The fields ViaProxy 3.5.1 saves for a Bedrock account (BedrockAuthManager.toJson), none expired. */
function plant(folder) {
  const pair = (namedCurve) => {
    const { publicKey, privateKey } = generateKeyPairSync("ec", { namedCurve });
    return {
      privateKey,
      saved: {
        algorithm: "EC",
        publicKey: publicKey.export({ type: "spki", format: "der" }).toString("base64"),
        privateKey: privateKey.export({ type: "pkcs8", format: "der" }).toString("base64"),
      },
    };
  };
  const [device, session] = [pair("prime256v1"), pair("secp384r1")];
  const expireTimeMs = Date.now() + 12 * 3600_000;
  const now = Math.floor(Date.now() / 1000);
  const xsts = (what) => ({
    _saveVersion: 1,
    expireTimeMs,
    token: mark(what),
    userHash: mark("hash"),
  });
  const chain = () =>
    jwt(
      {
        iat: now,
        exp: now + 43200,
        secret: mark("chain"),
        extraData: { displayName: NAME, XUID, identity: crypto.randomUUID() },
      },
      session.privateKey,
    );
  const account = {
    _saveVersion: 1,
    msaApplicationConfig: {
      _saveVersion: 1,
      clientId: "0000000048183522",
      scope: "service::user.auth.xboxlive.com::MBI_SSL",
      environment: "LIVE",
    },
    deviceType: "Android",
    deviceKeyPair: device.saved,
    deviceId: crypto.randomUUID(),
    sessionKeyPair: session.saved,
    msaToken: {
      _saveVersion: 1,
      expireTimeMs,
      accessToken: mark("access"),
      refreshToken: mark("refresh"),
    },
    xblDeviceToken: {
      _saveVersion: 1,
      expireTimeMs,
      token: mark("devicetoken"),
      deviceId: mark("device"),
    },
    xblUserToken: xsts("usertoken"),
    xblTitleToken: {
      _saveVersion: 1,
      expireTimeMs,
      token: mark("titletoken"),
      titleId: mark("title"),
    },
    bedrockXstsToken: xsts("bedrock"),
    playFabXstsToken: xsts("playfab"),
    realmsXstsToken: xsts("realms"),
    xboxLiveXstsToken: xsts("xboxlive"),
    playFabToken: {
      _saveVersion: 2,
      entityToken: {
        _saveVersion: 1,
        expireTimeMs,
        token: mark("entity"),
        entityId: mark("entityid"),
        entityType: "title_player_account",
      },
      playFabId: mark("playfabid"),
      sessionTicket: mark("ticket"),
    },
    minecraftSession: {
      _saveVersion: 1,
      expireTimeMs,
      authorizationHeader: `MCToken ${mark("session")}`,
    },
    // Signed by the session's own key: the rig's Geyser takes that, and no real server does.
    minecraftMultiplayerToken: {
      _saveVersion: 1,
      expireTimeMs,
      token: jwt(
        {
          iss: "self",
          aud: "api://auth-minecraft-services/multiplayer",
          sub: mark("sub"),
          iat: now,
          exp: now + 43200,
          cpk: session.saved.publicKey,
          xid: XUID,
          xname: NAME,
          mid: mark("mid"),
        },
        session.privateKey,
      ),
    },
    minecraftCertificateChain: { _saveVersion: 1, mojangJwt: chain(), identityJwt: chain() },
    accountType: "net.raphimc.viaproxy.saves.impl.accounts.BedrockAccount",
  };
  writeFileSync(join(folder, "saves.json"), JSON.stringify({ accountsV4: [account] }));
  // The tool takes a login only if it was kept on purpose (src/account.rs).
  writeFileSync(join(folder, "kept"), "planted by rig/secrets.mjs\n");
}

/** What everybody may know: the login library's constants, the same for every account. */
const PUBLIC = new Set([
  "clientId",
  "scope",
  "environment",
  "deviceType",
  "algorithm",
  "entityType",
  "accountType",
  "redirectUri",
]);

function* leaves(value, name = "") {
  if (typeof value === "string") {
    if (!PUBLIC.has(name) && value.length >= 6) yield [name, value];
    const parts = value.split(".");
    if (parts.length === 3 && parts[0].startsWith("eyJ")) {
      yield* leaves(JSON.parse(Buffer.from(parts[1], "base64url").toString()), name);
    }
  } else if (value && typeof value === "object") {
    for (const [key, inner] of Object.entries(value))
      yield* leaves(inner, Array.isArray(value) ? name : key);
  }
}

function* files(path) {
  if (!statSync(path).isDirectory()) return yield path;
  for (const name of readdirSync(path)) yield* files(join(path, name));
}

/** A long value whole and in pieces: one that was cut or broken over two lines is found too. */
function pieces(value) {
  if (value.length <= 24) return [value];
  const found = [];
  for (let at = 0; at + 16 <= value.length; at += 8) found.push(value.slice(at, at + 16));
  return found;
}

function check(saves, paths) {
  const saved = [...leaves(JSON.parse(readFileSync(saves, "utf8")))].filter(
    ([, value]) => !/^(self|api:|https:)/.test(value),
  );
  const names = [
    NAME,
    NAME.replace(" ", "_"),
    NAME.replace(" ", ""),
    "S7MARK",
    "s7-rig-server",
  ].map((name) => ["a name", name]);
  const needles = [...saved, ...names].flatMap(([name, value]) =>
    pieces(value).map((piece) => [name, piece.toLowerCase()]),
  );
  // Without this a check that looks for nothing, or reads nothing, would pass.
  const own = readFileSync(saves, "utf8").toLowerCase();
  const control = needles.filter(([, piece]) => own.includes(piece)).length;
  if (saved.length < 25 || control < 100)
    throw new Error(
      `the check itself is broken: ${saved.length} values, ${control} pieces in the file itself`,
    );
  let [seen, bytes, bad] = [0, 0, 0];
  for (const file of paths.flatMap((path) => [...files(path)])) {
    // The one place for the server's name: the question before the visit, which repeats what was typed.
    const text = readFileSync(file)
      .toString("latin1")
      .replace(/^This joins play\.s7-rig-server\.test(:\d+)? ONCE /m, "")
      .toLowerCase();
    seen++;
    bytes += text.length;
    for (const [name, piece] of needles) {
      if (text.includes(piece)) {
        bad++;
        console.log(
          `  FOUND ${name} (${createHash("sha256").update(piece).digest("hex").slice(0, 8)}) in ${file}`,
        );
      }
    }
  }
  console.log(
    `  ${saved.length} values of the account, ${needles.length} pieces, looked for in ${seen} files (${bytes} bytes): ${bad} found`,
  );
  if (!seen || bad) process.exit(1);
}

const [what, first, ...rest] = process.argv.slice(2);
if (what === "plant" && existsSync(first)) plant(first);
else if (what === "check" && rest.length) check(first, rest);
else throw new Error("plant <folder> | check <saves.json> <path>...");
