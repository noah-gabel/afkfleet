// What the door picks out of a pasted text (D6): the server's address, the invite code and the fingerprints
// of a certificate of the fleet's own. The address is taken whole and read by the rules the app has for one,
// so the host that's shown is the host that's connected to. It imports nothing, so
// scripts/check-invitation.mjs can run it as it is.

/** Why a pasted text can't be used: what's wrong with it, and what to do, in two sentences. */
export interface Unusable {
  what: string;
  tries: string;
}

/** What the app picks out of a pasted text. */
export interface Found {
  /** The server's address, its origin alone; null while there's none that can be used. */
  address: string | null;
  /** The same as it's shown: what's connected to, and nothing else. */
  host: string | null;
  code: string | null;
  /** The fingerprints of the fleet's own certificate. */
  fingerprints: readonly string[];
  unusable: Unusable | null;
}

/**
 * How many characters a pasted text may have. An invitation has about 900, and one with ten fingerprints and
 * a few words around it stays far below this; anything longer isn't one, so nothing is looked for in it.
 */
export const LONGEST = 8_000;

const ASK = "Ask the person who sent it, another way than this message.";

const distinct = (all: readonly string[]): readonly string[] => [...new Set(all)];

/** `text` without the marks a sentence puts behind an address. */
const bare = (text: string): string => text.replace(/[.,;:!?)\]>"'”»]+$/, "");

/** What stands in `text` where a server's address may stand. */
function addressesIn(text: string): readonly string[] {
  // What's named so is the server's; the releases page stands in the same message.
  const named = [...text.matchAll(/\bserver:\s*(\S+)/gi)].map(([, one]) => bare(one ?? ""));
  if (named.length > 0) {
    return distinct(named);
  }
  const links = [...text.matchAll(/[a-z][a-z0-9+.-]*:\/\/\S+/gi)].map(([one]) => bare(one));
  if (links.length > 0) {
    return distinct(links);
  }
  // An address alone, as a person types it.
  const only = text.trim();
  return /^[^\s@/]+\.[^\s]+$/.test(only) && !only.startsWith("afk_iv_")
    ? [`https://${bare(only)}`]
    : [];
}

/**
 * Whether `hostname` is this PC by its address, 127.x.x.x or [::1]: what's sent to a server on it never
 * leaves it, so it may be plain http. Never by a name, `localhost` too, since a name can be made to
 * lead elsewhere. It's the rule of the app's own client (fleet-client's `url.rs`).
 */
const isThisPc = (hostname: string): boolean =>
  hostname === "[::1]" || /^127(?:\.\d{1,3}){3}$/.test(hostname);

/**
 * `address` by the rules of a server's address: https, or plain http to this PC, no name in front, and
 * nothing behind the host.
 */
function readAddress(address: string): { url: URL } | { unusable: Unusable } {
  const url = URL.canParse(address) ? new URL(address) : null;
  if (url === null || url.host === "") {
    return {
      unusable: { what: "The server's address in it can't be read.", tries: ASK },
    };
  }
  if (url.username !== "" || url.password !== "" || /^[a-z]+:\/\/[^/?#]*@/i.test(address)) {
    return {
      unusable: {
        what: `This address isn't what it looks like: it leads to ${url.host}, whatever stands before the @.`,
        tries: `Don't use it. ${ASK}`,
      },
    };
  }
  const isPlainHere = url.protocol === "http:" && isThisPc(url.hostname);
  if (url.protocol !== "https:" && !isPlainHere) {
    return {
      unusable: { what: "A server's address begins with https://. This one doesn't.", tries: ASK },
    };
  }
  if (url.pathname !== "/" || url.search !== "" || url.hash !== "" || /[?#]/.test(address)) {
    return {
      unusable: {
        what: `There's more behind the server's name: ${url.host}${url.pathname}${url.search}${url.hash}. A fleet's address ends with its name.`,
        tries: ASK,
      },
    };
  }
  return { url };
}

const NOTHING: Found = {
  address: null,
  host: null,
  code: null,
  fingerprints: [],
  unusable: null,
};

export function foundIn(text: string): Found {
  if (text.length > LONGEST) {
    return {
      ...NOTHING,
      unusable: {
        what: "This text is too long for an invitation.",
        tries: "Paste only the message your admin sent, from its first line to its last.",
      },
    };
  }
  const codes = distinct(text.match(/afk_iv_[\w-]+/g) ?? []);
  const found: Found = {
    ...NOTHING,
    // In capitals, as a file's are shown, so that they can be compared.
    fingerprints: distinct(
      (text.match(/\b(?:[0-9a-f]{2}:){31}[0-9a-f]{2}\b/gi) ?? []).map((one) => one.toUpperCase()),
    ),
  };
  const addresses = addressesIn(text);
  const [address, ...others] = addresses;
  if (others.length > 0) {
    return {
      ...found,
      unusable: {
        what: `There are ${addresses.length} server addresses in it. An invitation has one.`,
        tries: ASK,
      },
    };
  }
  const read = address === undefined ? null : readAddress(address);
  if (read !== null && "unusable" in read) {
    return { ...found, unusable: read.unusable };
  }
  if (codes.length > 1) {
    return {
      ...found,
      unusable: {
        what: `There are ${codes.length} invite codes in it. An invitation has one.`,
        tries: ASK,
      },
    };
  }
  return {
    ...found,
    code: codes[0] ?? null,
    ...(read === null ? {} : { address: read.url.origin, host: read.url.host }),
  };
}
