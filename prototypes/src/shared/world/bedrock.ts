// D8: Bedrock accounts in the fake fleet. An account's edition is chosen when it's linked (D8-2), one Microsoft
// account can be linked once for each (D8-1), and a Bedrock bot stands still for reasons a Java bot doesn't
// have. Every name, server and sentence of a server is made up but HugoSMP's public name. What a Bedrock bot
// can't do in its first version is the build track's (ADR-0067, T-8, T-9).
import { happened, withBot } from "./change";
import type { Bot, Edition, JobId, World } from "./types";

/** Who signs in at Microsoft with the next code for a Bedrock account. */
export type Signer = "friend" | "own" | "no-xbox";

/** Why a Bedrock bot stands still, or its job does. */
export type Ended =
  /** A kick in words afkfleet doesn't know: it doesn't try again by itself. */
  | { how: "kick"; words: string }
  /** The server says that the account is online already: it waits, and pushes nobody out. */
  | { how: "logged-in" }
  /** Its machine's translator fell over: it comes back by itself. */
  | { how: "translator" }
  /** Its job met a window a Bedrock bot can't open, and stopped after its wait. */
  | { how: "window" };

export interface BedrockWorld {
  /** The early version: admins alone link a Bedrock account (T-9, D8-8). */
  isEarly: boolean;
  /** The edition the code on the screen is for. */
  linking: Edition;
  signer: Signer;
  /** The accounts that are one Microsoft account, each by the other's name. */
  same: Readonly<Record<string, string>>;
  /** The bot whose start waits for the person's word, since its other edition is online on the same server. */
  asks: string | null;
  /** The one they said "Start it anyway" for. */
  sure: string | null;
  ended: Readonly<Record<string, Ended>>;
  /** Whether a server's sell menu keeps what a Bedrock bot puts in, once a first sale has shown it (D8-4). */
  keeps: Readonly<Record<string, boolean>>;
  /** When a Bedrock bot of this fleet last joined a server: the fleet's own record, not the preset's (D8-9). */
  joined: Readonly<Record<string, string>>;
}

/** The friend's Bedrock account, the person's own second edition, and the first one of that. */
export const FRIEND = "BerryFan";
export const OWN_JAVA = "MossyFox";
export const OWN_BEDROCK = "MossyFox7";
/** A Java account of the person's that isn't linked as Bedrock yet, and the name that one would have. */
export const NEXT_JAVA = "SpareAlt";
export const NEXT_BEDROCK = "SpareAlt42";
const TODAY = "2027-01-01";

export const freshBedrock = (): BedrockWorld => ({
  isEarly: false,
  linking: "java",
  signer: "friend",
  same: {
    [OWN_JAVA]: OWN_BEDROCK,
    [OWN_BEDROCK]: OWN_JAVA,
    [NEXT_JAVA]: NEXT_BEDROCK,
    [NEXT_BEDROCK]: NEXT_JAVA,
  },
  asks: null,
  sure: null,
  ended: {},
  keeps: {},
  joined: { hugo: "2026-12-29" },
});

/** A server the fleet knows of, for a Bedrock account's choice. None of them is real. */
export interface KnownServer {
  name: string;
  address: string;
  /** What's known for Bedrock players: from its preset, from the list of servers that ban, or from a join. */
  bedrock: "joins" | "no-door" | "listed" | "newer";
}
export const KNOWN: readonly KnownServer[] = [
  { name: "Lantern Vale", address: "lantern.example.net", bedrock: "joins" },
  { name: "Pebble Realm", address: "pebble.example.org", bedrock: "no-door" },
  { name: "Gravel Kingdom", address: "gravel.example.net", bedrock: "listed" },
  { name: "Northwind", address: "northwind.example.org", bedrock: "newer" },
];
/** Why a Bedrock bot can't join `server`; null where it can, as far as anybody knows. */
export function cannotJoin({ bedrock }: KnownServer): string | null {
  switch (bedrock) {
    case "joins":
      return null;
    case "no-door":
      return "Its preset says that Bedrock players can't join it.";
    case "listed":
      return "It's on the list of servers that ban what a Bedrock bot joins through. afkfleet doesn't join it.";
    case "newer":
      return "It runs a newer Bedrock version than this afkfleet speaks. Only an update of afkfleet helps, and that can take days.";
  }
}

/** The key a server's records are kept under: its id, or for a typed one its address. */
export const serverKey = ({ server, address }: Pick<Bot, "server" | "address">): string =>
  server === "other" ? (address ?? "other") : server;

/** What a job is for a Bedrock bot, read from its script where that can be told (D8-9). */
export type JobFit =
  | { is: "works"; how: string }
  | { is: "not"; needs: string }
  | { is: "unknown"; why: string };
const FITS: Readonly<Record<JobId, JobFit>> = {
  afk: { is: "works", how: "It opens nothing." },
  sell: {
    is: "works",
    how: "It opens a chest menu and presses an item in it. A Bedrock bot can do that.",
  },
  auction: {
    is: "not",
    needs:
      "Its script types the price into an anvil, and a Bedrock bot can't open anvils in this version.",
  },
  click: {
    is: "unknown",
    why: "Its script presses whatever is in front of the bot. Nobody can tell before it runs whether that opens a window a Bedrock bot can't.",
  },
  mine: { is: "works", how: "It opens nothing." },
  place: { is: "works", how: "It opens nothing." },
};
export const fitOf = (job: JobId): JobFit => FITS[job];

/** The job `bot` has: where D3's setup is there, that one's. */
export const jobOfBot = (bot: Bot): JobId =>
  (bot.turns?.own as { job?: JobId } | undefined)?.job ?? bot.job;

export const ONLY_FOR = "A Bedrock account is only for servers that allow bots.";
export const SAME_PLAYER =
  "On some servers your Java and your Bedrock bot are the same player, so only one of them can be online there.";
export const STOP_FIRST =
  "Before the account's owner plays on it themself: stop the bot first. With Bedrock the server would turn them away, and the bot wouldn't notice.";
export const SLOWER =
  "It sells one stack after the other: 27 stacks take about two seconds, where a Java bot's go at once.";
export const WINDOW = "It waited for a window that a Bedrock bot can't open. The job is stopped.";

/** A kick in words afkfleet doesn't know: the server's own, as they came. */
export const KICKS = {
  short: "Kicked by an operator.",
  long: "You have been removed from HugoSMP because our anti-cheat saw 27 clicks in one second in a shop menu. If you think this is a mistake, open a ticket on our Discord and name the time. Repeated cases lead to a ban of the account and of every account that joined from the same address. Thanks for understanding, the team.",
  app: "afkfleet: your account is safe. Enter your code at hugosmp.example to go on.",
} as const;

export type BedrockAction =
  /** "Add a bot": the card that was chosen. */
  | { do: "linking"; edition: Edition }
  | { do: "start-anyway"; bot: string }
  | { do: "leave-it" }
  /** The bar's. */
  | { do: "early"; is: boolean }
  | { do: "signer"; is: Signer }
  | { do: "kick"; bot: string; words: keyof typeof KICKS }
  | { do: "logged-in"; bot: string }
  | { do: "translator" }
  | { do: "window"; bot: string }
  | { do: "keeps"; bot: string; is: boolean };

const withBedrock = (world: World, change: Partial<BedrockWorld>): World =>
  world.bedrock === null ? world : { ...world, bedrock: { ...world.bedrock, ...change } };

const isUp = ({ state }: Bot): boolean =>
  state === "online" || state === "starting" || state === "reconnecting";

/** The other edition of `name`'s Microsoft account, if that's online on the same server. */
export function otherOnline(world: World, name: string): Bot | null {
  const other = world.bedrock?.same[name];
  const bot = world.bots.find((one) => one.name === name);
  const twin = world.bots.find((one) => one.name === other);
  return bot !== undefined && twin !== undefined && isUp(twin) && serverKey(twin) === serverKey(bot)
    ? twin
    : null;
}

/** Whether a press on Start has to be asked about first (D8-1). */
export const asksFirst = (world: World, name: string): boolean =>
  world.bedrock !== null && world.bedrock.sure !== name && otherOnline(world, name) !== null;

/** What the account signed in with the shown code becomes; null where none is linked. */
export function signsInAs(world: World): { name: string; edition: Edition } | "no-xbox" | null {
  const { bedrock } = world;
  if (bedrock === null || bedrock.linking === "java") {
    return null;
  }
  const isTaken = (name: string) => world.accounts.some((one) => one.name === name);
  if (bedrock.signer === "no-xbox") {
    return "no-xbox";
  }
  if (bedrock.signer === "own" && !isTaken(NEXT_BEDROCK)) {
    return { name: NEXT_BEDROCK, edition: "bedrock" };
  }
  let name = FRIEND;
  for (let number = 2; isTaken(name); number += 1) {
    name = `${FRIEND}${number}`;
  }
  return { name, edition: "bedrock" };
}

/** A bot was started: what kept it still is over, and a Bedrock bot's join is written down. */
export function started(world: World, name: string): World {
  const { bedrock } = world;
  const bot = world.bots.find((one) => one.name === name);
  if (bedrock === null || bot === undefined) {
    return world;
  }
  const { [name]: _, ...ended } = bedrock.ended;
  const twin = bedrock.sure === name ? otherOnline(world, name) : null;
  const next = withBedrock(world, {
    ended,
    asks: null,
    sure: null,
    ...(bot.edition === "bedrock"
      ? { joined: { ...bedrock.joined, [serverKey(bot)]: TODAY } }
      : {}),
  });
  // There the two are one player: the one that joins puts the other off, and that one stays away.
  return twin === null
    ? next
    : happened(
        withBot(next, twin.name, (one) => ({
          ...one,
          state: "stopped",
          since: world.clock,
          endedBy: "login",
          problem: `${name} joined the same server, where the two are the same player. ${twin.name} was put off and stays stopped.`,
        })),
        {
          kind: "connection",
          phrase: `was put off its server when ${name} joined`,
          bot: twin.name,
        },
      );
}

const stoppedBy = (world: World, name: string, ended: Ended, phrase: string): World =>
  world.bedrock === null
    ? world
    : happened(
        withBot(
          withBedrock(world, { ended: { ...world.bedrock.ended, [name]: ended } }),
          name,
          (bot) => ({
            ...bot,
            state: "stopped",
            since: world.clock,
          }),
        ),
        { kind: "connection", phrase, bot: name },
      );

/** How long a translator takes to be back, in real seconds: 20 to 32 were measured. */
const COMES_BACK = 6;

export function bedrockDone(world: World, action: BedrockAction): World {
  const { bedrock } = world;
  if (bedrock === null) {
    return world;
  }
  switch (action.do) {
    case "linking":
      return withBedrock(world, { linking: action.edition });
    case "early":
      return withBedrock(world, { isEarly: action.is });
    case "signer":
      return withBedrock(world, { signer: action.is });
    case "start-anyway":
      return withBedrock(world, { asks: null, sure: action.bot });
    case "leave-it":
      return withBedrock(world, { asks: null });
    case "kick":
      return stoppedBy(
        world,
        action.bot,
        { how: "kick", words: KICKS[action.words] },
        "was kicked in words afkfleet doesn't know, and stays stopped",
      );
    case "logged-in":
      return stoppedBy(
        world,
        action.bot,
        { how: "logged-in" },
        "was told that its account is online already, and waits",
      );
    case "window":
      return happened(
        withBedrock(world, { ended: { ...bedrock.ended, [action.bot]: { how: "window" } } }),
        {
          kind: "job",
          phrase: "waited for a window it can't open; its job is stopped",
          bot: action.bot,
        },
      );
    case "keeps":
      return withBedrock(world, {
        keeps: {
          ...bedrock.keeps,
          [serverKey(world.bots.find((one) => one.name === action.bot) ?? { server: "hugo" })]:
            action.is,
        },
      });
    case "translator": {
      const gone = world.bots.filter((bot) => bot.edition === "bedrock" && isUp(bot));
      const ended = Object.fromEntries(
        gone.map((bot) => [bot.name, { how: "translator" } as const]),
      );
      return {
        ...withBedrock(world, { ended: { ...bedrock.ended, ...ended } }),
        bots: world.bots.map((bot) =>
          gone.includes(bot)
            ? {
                ...bot,
                state: "reconnecting",
                since: world.clock,
                settlesAt: world.clock + COMES_BACK * world.speed,
              }
            : bot,
        ),
      };
    }
  }
}

/** Those the translator took along are back: nothing is said of it any more. */
export function bedrockTick(world: World): World {
  const { bedrock } = world;
  if (bedrock === null) {
    return world;
  }
  const back = Object.entries(bedrock.ended).filter(
    ([name, ended]) =>
      ended.how === "translator" &&
      world.bots.find((bot) => bot.name === name)?.state !== "reconnecting",
  );
  if (back.length === 0) {
    return world;
  }
  const names = new Set(back.map(([name]) => name));
  return withBedrock(world, {
    ended: Object.fromEntries(Object.entries(bedrock.ended).filter(([name]) => !names.has(name))),
  });
}

/** What the bar can make happen to the open bot, each with why it can't now; null if it can. */
export type MadeBedrock =
  | "friend"
  | "own"
  | "no-xbox"
  | "owner-joins"
  | "kick-short"
  | "kick-long"
  | "kick-app"
  | "logged-in"
  | "translator"
  | "window"
  | "keeps"
  | "keeps-not";

export function cannotMakeBedrock(world: World, what: MadeBedrock): string | null {
  const { bedrock } = world;
  if (bedrock === null) {
    return "Not in this topic";
  }
  if (what === "friend" || what === "own" || what === "no-xbox") {
    return bedrock.signer === what
      ? "It is so"
      : what === "own" && world.accounts.some((one) => one.name === NEXT_BEDROCK)
        ? `${NEXT_BEDROCK} is linked already`
        : null;
  }
  if (what === "translator") {
    return world.bots.some((bot) => bot.edition === "bedrock" && isUp(bot))
      ? null
      : "No Bedrock bot is online";
  }
  const bot = world.bots.find((one) => one.name === world.open);
  if (bot === undefined) {
    return "Open a bot's page first";
  }
  if (bot.edition !== "bedrock") {
    return `${bot.name} is a Java bot: open a Bedrock bot's page`;
  }
  if (what === "keeps" || what === "keeps-not") {
    return jobOfBot(bot) === "sell" ? null : "Its job isn't Sell";
  }
  return bot.state === "online" ? null : `${bot.name} isn't online`;
}
