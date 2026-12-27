// Proves what the door picks out of a pasted text: the address it shows is the address it connects to, and
// one that hides another host, has more behind it or stands there twice is refused. So is a text that's far
// too long for an invitation, before anything is looked for in it, and plain http to anywhere but this PC. It
// runs the prototype's own module (src/shared/world/found.ts), which node reads as it is.
//
//   node scripts/check-invitation.mjs
import process from "node:process";

const { foundIn, LONGEST } = await import("../src/shared/world/found.ts");

const CODE = "afk_iv_DEMO-7Q2M";
const CA = `${"AB:".repeat(31)}CD`;
/** A whole invitation with `server` in it: the releases page stands there too, with a path of its own. */
const invitation = (server, more = "") =>
  `1. Download it: https://example.com/afkfleet/releases/latest\nServer: ${server}\nInvite code: ${CODE}\n${more}`;

/** `text` with so much behind it that it has `length` characters. */
const filled = (text, length) => text.padEnd(length, "\nand so on");

/**
 * The text, the host that has to be found (null for none; with `http://` in front where that's how it's
 * reached), and a word of why it's refused.
 */
const CASES = [
  ["a whole invitation", invitation("https://fleet.example.com"), "fleet.example.com", null],
  ["an address alone", "https://fleet.example.com", "fleet.example.com", null],
  ["one without https:// in front", " fleet.example.com ", "fleet.example.com", null],
  ["one with a port", invitation("https://fleet.example.com:8443"), "fleet.example.com:8443", null],
  ["one with a last slash", "https://fleet.example.com/", "fleet.example.com", null],
  ["one at a sentence's end", "It's at https://fleet.example.com.", "fleet.example.com", null],
  ["the same one twice", "https://a.example or https://a.example", "a.example", null],
  ["capitals", "https://Fleet.Example.COM", "fleet.example.com", null],
  ["nothing", "", null, null],
  ["words alone", "hello there", null, null],
  ["a code alone", CODE, null, null],
  ["a name in front", invitation("https://fleet.example.com@evil.example"), null, "evil.example"],
  ["a name and a password", "https://a:b@evil.example", null, "evil.example"],
  ["an empty name", "https://@evil.example", null, "evil.example"],
  ["a name typed alone", "fleet.example.com@evil.example", null, "evil.example"],
  ["a backslash", "https://evil.example\\@fleet.example.com", null, "evil.example"],
  ["a path", invitation("https://fleet.example.com/join"), null, "/join"],
  ["a path typed alone", "fleet.example.com/join", null, "/join"],
  ["a question mark", "https://fleet.example.com?to=x", null, "behind"],
  ["one a question ends with", "Is it https://fleet.example.com?", "fleet.example.com", null],
  ["a fragment", "https://fleet.example.com/#x", null, "behind"],
  ["plain http", invitation("http://fleet.example.com"), null, "https://"],
  ["plain http typed alone", "http://fleet.example.com", null, "https://"],
  ["plain http to this PC", invitation("http://127.0.0.1:8080"), "http://127.0.0.1:8080", null],
  ["the same typed alone", "http://127.0.0.1:8080", "http://127.0.0.1:8080", null],
  [
    "plain http to this PC's other addresses",
    "http://127.1.2.3:8080",
    "http://127.1.2.3:8080",
    null,
  ],
  ["plain http to this PC, the newer way", "http://[::1]:8080", "http://[::1]:8080", null],
  ["plain http to this PC's name", invitation("http://localhost:8080"), null, "https://"],
  ["an old address inside a new one", "http://[::ffff:127.0.0.1]:8080", null, "https://"],
  ["an address that only begins with 127", "http://127.0.0.1.2:8080", null, "read"],
  ["https to this PC", "https://localhost:8443", "localhost:8443", null],
  ["plain http to another PC at home", "http://192.0.2.10:8080", null, "https://"],
  ["a host that begins like this PC", "http://127.0.0.1.evil.example", null, "https://"],
  ["one that begins like localhost", "http://localhost.evil.example:8080", null, "https://"],
  ["this PC in front of another", "http://127.0.0.1:8080@evil.example", null, "evil.example"],
  ["this PC and a path", "http://127.0.0.1:8080/join", null, "/join"],
  ["another scheme", "file://fleet.example.com", null, "https://"],
  ["another scheme to this PC", "ftp://127.0.0.1:8080", null, "https://"],
  [
    "a text as long as it may be",
    filled(invitation("https://fleet.example.com"), LONGEST),
    "fleet.example.com",
    null,
  ],
  [
    "one that's a character longer",
    filled(invitation("https://fleet.example.com"), LONGEST + 1),
    null,
    "too long",
  ],
  ["two servers", invitation("https://a.example", "Server: https://b.example"), null, "2 server"],
  ["two addresses", "https://a.example https://b.example", null, "2 server"],
  ["two codes", invitation("https://a.example", "Invite code: afk_iv_OTHER"), null, "2 invite"],
  ["nothing behind https://", invitation("https://"), null, "read"],
];

let failed = 0;
const check = (name, isRight, got) => {
  failed += isRight ? 0 : 1;
  process.stdout.write(`${isRight ? "ok  " : "FAIL"} ${name}${isRight ? "" : `: ${got}`}\n`);
};
for (const [name, text, host, why] of CASES) {
  const found = foundIn(text);
  const address = host === null || host.startsWith("http://") ? host : `https://${host}`;
  const isRight =
    found.host === (address?.replace(/^https?:\/\//, "") ?? null) &&
    // What's connected to is what's shown, whatever the text looked like.
    found.address === address &&
    (why === null ? found.unusable === null : (found.unusable?.what.includes(why) ?? false));
  check(name, isRight, JSON.stringify(found));
}
const foreign = foundIn("https://fl\u0435et.example.com");
check(
  "a letter of another alphabet shows as what it is",
  foreign.host?.startsWith("xn--") === true,
  JSON.stringify(foreign),
);
const whole = foundIn(invitation("https://fleet.example.com", CA));
check("the code", whole.code === CODE, whole.code);
check("the fingerprint", whole.fingerprints.join() === CA, whole.fingerprints.join());
const small = foundIn(invitation("https://fleet.example.com", `${CA.toLowerCase()}\n${CA}`));
check(
  "one in small letters is the same one",
  small.fingerprints.join() === CA,
  small.fingerprints.join(),
);
check(
  "a fingerprint that's cut off is none",
  foundIn(invitation("https://a.example", CA.slice(0, 40))).fingerprints.length === 0,
  "found one",
);
const long = foundIn(filled(invitation("https://fleet.example.com", CA), LONGEST + 1));
check(
  "nothing is taken from a text that's too long",
  long.code === null && long.fingerprints.length === 0,
  `${long.code} and ${long.fingerprints.length} fingerprints`,
);
process.stdout.write(failed === 0 ? "\nAll cases hold.\n" : `\n${failed} cases fail.\n`);
process.exit(failed === 0 ? 0 : 1);
