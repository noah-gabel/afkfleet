// Holds a login of our translator's, or the baseline made of several, against the game's own form (points.json).
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { isDeepStrictEqual as same } from "node:util";

const { about: _, ...POINTS } = JSON.parse(
  readFileSync(join(import.meta.dirname, "points.json"), "utf8"),
);
export const NAMES = Object.keys(POINTS);
/** The place of a text among the kinds of Json.java. */
const STRING = 0;

/** As the listener makes it of a text (Json.feed): its kind, its length, itself, and that nothing is inside. */
export function digest(text) {
  const [bytes, head] = [Buffer.from(text), Buffer.alloc(8)];
  head.writeInt32BE(STRING);
  head.writeInt32BE(bytes.length, 4);
  return createHash("sha256").update(head).update(bytes).update(Buffer.alloc(4)).digest("hex");
}

/** What's wrong with a login at this point, in a few words, or nothing. */
export function wrong(name, login) {
  const game = POINTS[name];
  if (game.in === "request") return asked(game, login.requests[name], login);
  const ours = login[game.in][name];
  if (game.missing) return ours ? `it's there (${ours.formats.join("; ")})` : "";
  if (!ours) return "it's missing";
  if (!same([ours.types, ours.formats], [game.types, game.formats]))
    return `${ours.types.join()}: ${ours.formats.join("; ")}`;
  // The one of the two values that are shown.
  const address = login.shown[name];
  return address === undefined || /^https?:\/\/[^\s/:]+:(\d{1,5}):\1$/.test(address) ? "" : address;
}

function asked(game, request, login) {
  if (!request) return "there's no such request";
  const names = game.names.filter((name) => !game["not ours"].includes(name));
  if (!same(request.names.query, names)) return `it has ${request.names.query.join(", ")}`;
  for (const [name, formats] of Object.entries(game.formats))
    if (!same(request.query[name].formats, formats))
      return `${name}: ${request.query[name].formats.join("; ")}`;
  if (request.query.version.digest !== login.client.GameVersion.digest)
    return "its version isn't the login's";
  return request.query.protocol.digest === digest(String(game.protocol))
    ? ""
    : `its protocol isn't ${game.protocol}`;
}

/** Every place where two of them aren't the same, as its path. */
export function apart(one, other, path = "") {
  if (same(one, other)) return [];
  const whole = [one, other].every((side) => side?.constructor === Object && !("types" in side));
  if (!whole) return [path];
  return [...new Set([...Object.keys(one), ...Object.keys(other)])]
    .sort()
    .flatMap((name) => apart(one[name], other[name], path ? `${path} > ${name}` : name));
}
