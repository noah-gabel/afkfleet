// The rig's made-up logins, with a mark in every value (run.mjs), and the search for the marks.
import {
  createHash,
  generateKeyPairSync,
  randomBytes,
  randomInt,
  randomUUID,
  sign,
} from "node:crypto";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";

const url = (value) =>
  Buffer.from(typeof value === "string" ? value : JSON.stringify(value)).toString("base64url");

/**
 * A login's client data, its token, its older chain, and the HTTP requests before it. Each value is its own, and
 * `marks` has them. Without one are the yes/no values, the tokens' `alg`, `typ` and `kid`, and the
 * envelope's AuthenticationType (rig.test.mjs holds that list): none of them says whose login it is.
 */
export function login(change = () => {}) {
  const marks = [];
  const keep = (what, value, allowed = false) => {
    marks.push({ what, value: String(value), allowed });
    return value;
  };
  const word = (what) => keep(what, `S7MARK${what}${randomBytes(9).toString("hex")}`);
  const number = (what) => keep(what, randomInt(3_000_000_000, 281_474_976_710_655));
  const encoded = (what, value) => keep(what, Buffer.from(value).toString("base64"));
  const inside = (what) =>
    encoded(what, JSON.stringify({ geometry: { default: word(`${what}Inside`) } }));
  const hex = (what, bytes) => keep(what, randomBytes(bytes).toString("hex"));

  const { publicKey, privateKey } = generateKeyPairSync("ec", { namedCurve: "secp384r1" });
  const key = keep("key", publicKey.export({ type: "spki", format: "der" }).toString("base64"));
  const token = (header, claims) => {
    const head = `${url(header)}.${url(claims)}`;
    const signature = sign("sha384", Buffer.from(head), {
      key: privateKey,
      dsaEncoding: "ieee-p1363",
    });
    return `${head}.${keep("signature", signature.toString("base64url"))}`;
  };

  const client = {
    // The two that may be shown.
    GameVersion: keep(
      "GameVersion",
      `1.26.70-S7MARKversion${randomBytes(6).toString("hex")}`,
      true,
    ),
    ServerAddress: keep(
      "ServerAddress",
      `http://s7markaddress${randomBytes(6).toString("hex")}.example.com:19132:19132`,
      true,
    ),
    // What a game sends (gophertunnel's list at 531fd12d), typed as it is there.
    AnimatedImageData: [
      {
        AnimationExpression: number("Expression"),
        Frames: keep("Frames", randomInt(1_000_000_000, 9_000_000_000) + 0.5),
        Image: encoded("Image", randomBytes(4096)),
        ImageHeight: number("ImageHeight"),
        ImageWidth: number("ImageWidth"),
        Type: number("Type"),
      },
    ],
    ArmSize: word("ArmSize"),
    CapeData: encoded("CapeData", randomBytes(8192)),
    CapeId: word("CapeId"),
    CapeImageHeight: number("CapeHeight"),
    CapeImageWidth: number("CapeWidth"),
    CapeOnClassicSkin: false,
    ClientEditorConnectionIntent: number("Intent"),
    ClientIsEditorCapable: false,
    ClientRandomId: number("ClientRandomId"),
    CompatibleWithClientSideChunkGen: true,
    CurrentInputMode: number("InputMode"),
    DefaultInputMode: number("DefaultInput"),
    DeviceId: hex("DeviceId", 16),
    DeviceModel: word("DeviceModel"),
    DeviceOS: number("DeviceOS"),
    FilterProfanity: true,
    GraphicsMode: number("GraphicsMode"),
    GuiScale: number("GuiScale"),
    IsEditorMode: false,
    IsPartyLeader: false,
    LanguageCode: word("LanguageCode"),
    MaxViewDistance: number("MaxViewDistance"),
    MemoryTier: number("MemoryTier"),
    Nonce: hex("Nonce", 8),
    OverrideSkin: false,
    PartyId: keep("PartyId", randomUUID()),
    PersonaPieces: [1, 2].map((at) => ({
      IsDefault: at === 1,
      PackId: keep("PackId", randomUUID()),
      PieceId: keep("PieceId", randomUUID()),
      PieceType: word("PieceType"),
      ProductId: word("ProductId"),
    })),
    PersonaSkin: true,
    PieceTintColors: [
      {
        Colors: [keep("Colour", `#${randomBytes(4).toString("hex")}`)],
        PieceType: word("TintType"),
      },
    ],
    PlatformOfflineId: keep("PlatformOfflineId", randomUUID()),
    PlatformOnlineId: number("PlatformOnlineId").toString(),
    PlatformType: number("PlatformType"),
    PlayFabId: hex("PlayFabId", 8).toUpperCase(),
    PremiumSkin: false,
    ProfileHash: hex("ProfileHash", 32),
    SelfSignedId: keep("SelfSignedId", randomUUID()),
    SkinAnimationData: word("SkinAnimationData"),
    SkinColor: keep("SkinColor", `#${randomBytes(4).toString("hex")}`),
    SkinData: encoded("SkinData", randomBytes(16384)),
    SkinGeometryData: inside("SkinGeometryData"),
    SkinGeometryDataEngineVersion: encoded("EngineVersion", word("EngineVersionInside")),
    SkinId: `${keep("SkinId", randomUUID())}_${word("SkinName")}`,
    SkinImageHeight: number("SkinHeight"),
    SkinImageWidth: number("SkinWidth"),
    SkinResourcePatch: inside("SkinResourcePatch"),
    ThirdPartyName: word("ThirdPartyName"),
    TrustedSkin: true,
    UIProfile: number("UIProfile"),
    // What nobody knows, nested, and with names made of somebody's name and ID.
    UnknownText: word("UnknownText"),
    UnknownNested: {
      Inner: {
        Deep: [word("Deep"), number("DeepNumber"), { Deeper: word("Deeper"), Nothing: null }],
      },
      GameVersion: word("NestedVersion"),
    },
    UnknownPeople: {},
  };
  const name = word("Name");
  const xuid = keep("Xuid", `25354${randomInt(10_000_000_000, 99_999_999_999)}`);
  client.UnknownPeople[name] = 1;
  client.UnknownPeople[xuid] = 2;
  client.UnknownPeople[keep("PersonsId", randomUUID())] = 3;

  // The two requests' heads, and lines for the offer (ByHand.java): the first two are its user and its name.
  // "close" and "v1/join" have to be as they are.
  const asked = (kind) => [
    `Host: ${word(`${kind}Host`)}.example.com:19132`,
    `USER-agent: ${word(`${kind}Agent`)}/1.0 (${word(`${kind}System`)}; x64)`,
    `Accept: application/${word(`${kind}Accept`)}`,
    `Accept-Language: ${word(`${kind}Language`)}`,
    `Connection: close, ${word(`${kind}Connection`)}`,
    `Cookie: ${word(`${kind}CookieName`)}=${word(`${kind}Cookie`)}`,
    `Authorization: Bearer ${word(`${kind}Bearer`)}`,
    `X-Unknown: ${word(`${kind}Unknown`)}`,
    `X-Unknown: ${number(`${kind}UnknownNumber`)}`,
  ];
  const web = {
    get: [
      `GET /v1/join?version=${word("QueryVersion")}&protocol=${number("QueryProtocol")}&platform=${number("QueryPlatform")}&id={id}&other=${word("QueryOther")} HTTP/1.1`,
      ...asked("Get"),
    ].join("\n"),
    post: [
      `POST /v1/join/{id}?more=${word("QueryMore")} HTTP/1.1`,
      ...asked("Post"),
      `Content-Type: application/${word("ContentType")}`,
    ].join("\n"),
    sdp: [
      `o=${word("OfferUser")}`,
      `s=${word("OfferName")}`,
      `a=tool:${word("OfferTool")}`,
      `a=x-unknown:${word("OfferUnknown")} ${number("OfferNumber")}`,
    ].join("\n"),
  };

  const time = (what, from) =>
    keep(what, Math.floor(Date.now() / 1000) + from + randomInt(1_000_000));
  const player = {
    iss: word("Issuer"),
    aud: word("Audience"),
    sub: word("Subject"),
    iat: time("Iat", -1_000_000),
    exp: time("Exp", 3600),
    cpk: key,
    xid: xuid,
    xname: name,
    mid: hex("Mid", 8),
    tid: word("Title"),
    unknown: { deep: word("TokenDeep") },
  };
  const older = {
    nbf: time("Nbf", -1_000_000),
    exp: time("OlderExp", 3600),
    identityPublicKey: key,
    extraData: {
      XUID: xuid,
      displayName: name,
      identity: keep("Identity", randomUUID()),
      titleId: number("TitleId").toString(),
    },
  };
  const parts = {
    protocol: 2259,
    clientHeader: { alg: "ES384", x5u: key },
    client,
    playerHeader: { alg: "RS256", typ: "JWT", kid: "s7-rig" },
    player,
    chain: [older, older],
    clientToken: undefined, // instead of the client data
    envelope: undefined, // instead of the envelope
    cut: 0, // bytes the packet lacks at its end
  };
  change(parts, { word, number });
  const clientToken = parts.clientToken ?? token(parts.clientHeader, parts.client);
  const envelope =
    parts.envelope ??
    JSON.stringify({
      AuthenticationType: 0,
      Certificate: JSON.stringify({
        chain: parts.chain.map((claims) => token({ alg: "ES384", x5u: key }, claims)),
      }),
      Token: token(parts.playerHeader, parts.player),
    });
  const whole = packet(parts.protocol, envelope, clientToken);
  return { packet: whole.subarray(0, whole.length - parts.cut), web, marks, name, xuid };
}

const LOGIN = 1;

function varint(value) {
  const bytes = [];
  for (; value > 0x7f; value >>>= 7) bytes.push((value & 0x7f) | 0x80);
  return Buffer.from([...bytes, value]);
}

function packet(protocol, ...parts) {
  const version = Buffer.alloc(4);
  version.writeInt32BE(protocol);
  const body = Buffer.concat(
    parts.flatMap((part) => {
      const bytes = Buffer.from(part);
      const length = Buffer.alloc(4);
      length.writeInt32LE(bytes.length);
      return [length, bytes];
    }),
  );
  return Buffer.concat([varint(LOGIN), version, varint(body.length), body]);
}

/** A login of our own translator's account, for the rig alone: another key signs it, as Microsoft's would. */
export function accountToken(old, player = {}, kid = "s7-rig") {
  const claims = JSON.parse(Buffer.from(old.split(".")[1], "base64url").toString());
  const head = `${url({ alg: "ES384", typ: "JWT", kid })}.${url({ ...claims, ...player, iss: "s7-rig" })}`;
  const { privateKey } = generateKeyPairSync("ec", { namedCurve: "secp384r1" });
  return `${head}.${sign("sha384", Buffer.from(head), { key: privateKey, dsaEncoding: "ieee-p1363" }).toString("base64url")}`;
}

const WINDOW = 8;

/** Every value as it is, encoded once more, and hashed, each cut into windows: a part of one is found too. */
function needles(marks) {
  const found = new Map();
  for (const { what, value, allowed } of marks) {
    if (allowed) continue;
    // A word's own beginning (S7MARK and the claim's name) isn't looked for in pieces: search() looks for it whole.
    const forms = [
      value.replace(/^S7MARK[A-Za-z]+(?=[0-9a-f]{18}$)/, ""),
      Buffer.from(value).toString("base64"),
      Buffer.from(value).toString("hex"),
    ];
    for (const hash of ["sha256", "sha1", "md5"]) {
      const digest = createHash(hash).update(value).digest();
      forms.push(digest.toString("hex"), digest.toString("base64"));
    }
    for (const form of forms.map((one) => one.toLowerCase())) {
      if (form.length <= WINDOW) found.set(form, what);
      for (let at = 0; at + WINDOW <= form.length; at += 3)
        found.set(form.slice(at, at + WINDOW), what);
      if (form.length > WINDOW) found.set(form.slice(-WINDOW), what);
    }
  }
  return found;
}

/** Which of the pieces stand in the text: those of the window's length by a set of the text's own pieces. */
function standing(looked, text) {
  const own = new Set();
  for (let at = 0; at + WINDOW <= text.length; at++) own.add(text.slice(at, at + WINDOW));
  return [...looked.keys()].filter((needle) =>
    needle.length === WINDOW ? own.has(needle) : text.includes(needle),
  );
}

function* files(path) {
  if (!statSync(path).isDirectory()) return yield path;
  for (const name of readdirSync(path)) yield* files(join(path, name));
}

/**
 * Looks for every mark in every file. The two allowed values are taken out first, so what is left of them, or of
 * any other mark, counts.
 * @returns what was found, as "mark in file", and how often each allowed value stood in each file
 */
export function search(marks, paths, source) {
  const looked = needles(marks);
  const control = standing(looked, source.slice(0, 300_000).toLowerCase()).length;
  if (marks.length < 60 || control < 1000)
    throw new Error(
      `the search itself is broken: ${marks.length} marks, ${control} pieces in the login itself`,
    );
  const found = new Set();
  const allowed = {};
  let bytes = 0;
  for (const file of paths.flatMap((path) => [...files(path)])) {
    let text = readFileSync(file).toString("latin1").toLowerCase();
    bytes += text.length;
    for (const { what, value } of marks.filter((mark) => mark.allowed)) {
      const parts = text.split(value.toLowerCase());
      allowed[`${what} in ${file}`] = parts.length - 1;
      text = parts.join(" ");
    }
    for (const needle of standing(looked, text)) found.add(`${looked.get(needle)} in ${file}`);
    if (text.includes("s7mark")) found.add(`a mark in ${file}`);
    if (/[0-9a-f]{32}/.test(text)) found.add(`something like a hash in ${file}`);
  }
  return { found: [...found], allowed, bytes, marks: marks.length, pieces: looked.size };
}
