// The invitation (D6): the text an admin sends. Everything in it is made up. What the door picks out of it
// is in found.ts.
import { timeOfDay } from "../format";
import { dateOf } from "./events";

/**
 * The fleet everything here is about, one where nobody answers, and one with a certificate of its own, which
 * no PC trusts by itself.
 */
export const FLEET = "https://fleet.example.com";
const SILENT_FLEET = "https://old-fleet.example.com";
const HOME_FLEET = "https://home-fleet.example.com";
/** Where the installer is, by its full address. */
const RELEASES = "https://example.com/afkfleet/releases/latest";
const INSTALLER = "afkfleet_0.4.1_x64-setup.exe";

const CODES = { good: "afk_iv_DEMO-7Q2M", refused: "afk_iv_DEMO-OLD1" };

/** The SHA-256 fingerprint of the fleet's own certificate, and one of another certificate. */
const OWN_CA =
  "DE:40:12:34:56:78:9A:BC:DE:F0:12:34:56:78:9A:BC:DE:F0:12:34:56:78:9A:BC:DE:F0:12:34:56:78:9A:BC";
const OTHER_CA =
  "0B:AD:12:34:56:78:9A:BC:DE:F0:12:34:56:78:9A:BC:DE:F0:12:34:56:78:9A:BC:DE:F0:12:34:56:78:9A:BC";

/** A certificate file the person can choose: the fleet's, another one, or the fleet's with one more in it. */
export type CertificateFile = "same" | "other" | "more";
const IN_FILE: Readonly<Record<CertificateFile, readonly string[]>> = {
  same: [OWN_CA],
  other: [OTHER_CA],
  more: [OWN_CA, OTHER_CA],
};
/** The fingerprint of every certificate in `file`. */
export const fingerprintsOf = (file: CertificateFile): readonly string[] => IN_FILE[file];

/** How long the server lets an invite live, in the clock's seconds: 72 hours, unless its host says else. */
export const INVITE_LIVES = 72 * 3_600;

/** The same in a list, where the day and the minute say enough: `26 December, 14:32`. */
export const endsWords = (at: number): string => `${dateOf(at)}, ${timeOfDay(at)}`;

/** The exact end of an invite, with the zone: `26 Dec 2026, 14:32:00 CET`. */
export const endOf = (at: number): string => {
  const day = dateOf(at, 0, true).replace(/^\w+,? /, "");
  const seconds = String(Math.floor(at) % 60).padStart(2, "0");
  // The prototype begins on 23 December 2026: from the ninth day on it's another year.
  return `${day} ${/Dec$/.test(day) ? 2026 : 2027}, ${timeOfDay(at)}:${seconds} CET`;
};

/**
 * What the admin sends. It has what the app's text has today (the server, the code, its exact end, the
 * fingerprints of a certificate of the fleet's own), and beside that where the installer is and what to look
 * at before Windows' warning is passed.
 */
export function invitationText({
  code,
  expiresAt,
  address = FLEET,
  ownCa = false,
}: {
  code: string;
  /** On the world's clock. */
  expiresAt: number;
  address?: string;
  /** The fleet has a certificate of its own. */
  ownCa?: boolean;
}): string {
  return [
    "You're invited to afkfleet.",
    "",
    `1. Download ${INSTALLER} from the releases page: ${RELEASES}`,
    `2. Start it. Windows warns once: choose "More info" and check that it names ${INSTALLER}, then "Run anyway". Only do this for an installer from that page.`,
    "3. Paste this whole message into afkfleet.",
    "",
    `Server: ${address}`,
    `Invite code: ${code}`,
    `The code works once, until ${endOf(expiresAt)}.`,
    ...(ownCa
      ? [
          "",
          "The server uses its own certificate authority (CA). Ask me for the CA file, and check that its SHA-256 fingerprint is:",
          OWN_CA,
        ]
      : []),
  ].join("\n");
}

/** What the bar can paste at the door. */
export type Pasted =
  | "good"
  | "address"
  | "own-ca"
  | "refused"
  | "silent"
  | "home"
  | "user"
  | "path"
  | "two-addresses"
  | "two-codes";

/** The text `what` stands for, on a day the world's `clock` is at. */
export function pastedText(what: Pasted, clock: number): string {
  const good = { code: CODES.good, expiresAt: clock + INVITE_LIVES };
  switch (what) {
    case "good":
      return invitationText(good);
    case "address":
      return FLEET;
    case "own-ca":
      return invitationText({ ...good, ownCa: true });
    case "refused":
      return invitationText({ code: CODES.refused, expiresAt: clock - 11 * 24 * 3_600 });
    case "silent":
      return invitationText({ ...good, address: SILENT_FLEET });
    case "home":
      return HOME_FLEET;
    case "user":
      return invitationText({ ...good, address: `${FLEET}@evil.example` });
    case "path":
      return invitationText({ ...good, address: `${FLEET}/join` });
    case "two-addresses":
      return `${invitationText(good)}\nServer: https://evil.example`;
    case "two-codes":
      return `${invitationText(good)}\nInvite code: ${CODES.refused}`;
  }
}

/** Whether nobody answers at `address`. */
export const isSilent = (address: string): boolean => address === SILENT_FLEET;

/** Whether this PC trusts the server at `address` by what the person chose: the one with its own certificate. */
export const isTrusted = (address: string, file: CertificateFile | null): boolean =>
  address !== HOME_FLEET || (file !== null && fingerprintsOf(file).includes(OWN_CA));

/** Whether the server refuses `code`. It doesn't say why: used, taken back, expired or not complete. */
export const isRefused = (code: string): boolean => code === CODES.refused;

/** What makes an invite's code: the prototype's own, so it can be pasted at the door. */
export const codeOf = (invite: string): string => `afk_iv_DEMO-${invite.replace("invite-", "N")}`;
