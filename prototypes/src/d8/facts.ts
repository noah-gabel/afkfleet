// D8: what the prototype pretends about Bedrock accounts. Every name, server and line is made up but HugoSMP's
// public name. What a Bedrock bot can't do in its first version is the build track's (ADR-0067, T-8, T-9): no
// anvils, no signs, no window whose buttons aren't items, no playing as it and no live view.
export type Edition = "java" | "bedrock";

export type ServerId = "hugo" | "pebble" | "lantern" | "typed" | "gravel" | "northwind";
export interface Server {
  id: ServerId;
  name: string;
  about: string;
  /** Whether a Bedrock bot can join, and what's known of it. */
  bedrock: "tried" | "untried" | "no-door" | "listed" | "newer" | "unknown";
  /** Whether its sell menu keeps what a Bedrock bot puts in; null where nobody knows before the first sale. */
  keeps: boolean | null;
}
const HUGO: Server = {
  id: "hugo",
  name: "HugoSMP",
  about: "Has a preset",
  bedrock: "tried",
  keeps: true,
};
export const SERVERS: readonly Server[] = [
  HUGO,
  { id: "lantern", name: "Lantern Vale", about: "Has a preset", bedrock: "untried", keeps: false },
  { id: "pebble", name: "Pebble Realm", about: "Has a preset", bedrock: "no-door", keeps: null },
  {
    id: "typed",
    name: "play.example.com",
    about: "Typed by its address, no preset",
    bedrock: "unknown",
    keeps: null,
  },
  { id: "gravel", name: "Gravel Kingdom", about: "Has a preset", bedrock: "listed", keeps: null },
  { id: "northwind", name: "Northwind", about: "Has a preset", bedrock: "newer", keeps: null },
];
export const serverOf = (id: ServerId): Server => SERVERS.find((one) => one.id === id) ?? HUGO;

export type JobId =
  | "sell"
  | "pay"
  | "auction"
  | "auction-sign"
  | "repair"
  | "daily"
  | "cut"
  | "afk";
export interface Job {
  id: JobId;
  name: string;
  how: string;
  /** What it needs that a Bedrock bot can't do in this version; null where it works. */
  needs: string | null;
  /** What helps instead. */
  instead?: string;
}
const SELL: Job = {
  id: "sell",
  name: "Sell sweet berries",
  how: "/sell, a chest menu",
  needs: null,
};
export const JOBS: readonly Job[] = [
  SELL,
  { id: "pay", name: "Pay out", how: "/pay", needs: null },
  { id: "auction", name: "Auction, with a price", how: "/ah sell 5000", needs: null },
  {
    id: "auction-sign",
    name: "Auction, by the sign",
    how: "the price is typed on a sign",
    needs: "It types the price on a sign, and a Bedrock bot can't write on signs in this version.",
    instead: "“Auction, with a price” does the same with a command.",
  },
  {
    id: "repair",
    name: "Repair the hoe",
    how: "an anvil",
    needs: "It uses an anvil, and a Bedrock bot can't use anvils in this version.",
  },
  {
    id: "daily",
    name: "Daily reward",
    how: "a popup with buttons",
    needs:
      "The reward opens a popup with buttons. A Bedrock bot can only press items in a chest menu in this version.",
  },
  {
    id: "cut",
    name: "Cut stone",
    how: "the stonecutter",
    needs:
      "The stonecutter's window isn't a chest. A Bedrock bot can only press items in a chest menu in this version.",
  },
  { id: "afk", name: "Stand AFK", how: "nothing to open", needs: null },
];
export const jobOf = (id: JobId): Job => JOBS.find((one) => one.id === id) ?? SELL;

/** Who signs in at Microsoft's page, which is pretended. */
export type Signer = "friend" | "own" | "no-xbox";
export const SIGNERS: readonly { id: Signer; label: string; name: Record<Edition, string> }[] = [
  {
    id: "friend",
    label: "Your friend signs in",
    name: { java: "BerryFan_J", bedrock: "BerryFan" },
  },
  {
    id: "own",
    label: "You sign in with the account that's MossyFox already",
    name: { java: "MossyFox", bedrock: "MossyFox7" },
  },
  {
    id: "no-xbox",
    label: "An account without an Xbox profile signs in",
    name: { java: "Plain_Acc", bedrock: "" },
  },
];

/** The user's own sentence at the code, whole (D6). */
export const CODE_WARNING =
  "Only enter a code you started yourself here. Never enter a code someone sent you, it would hand them your Minecraft account.";
/** The user's sentence about the risk (T-9). */
export const ONLY_FOR = "A Bedrock account is only for servers that allow bots.";
/** D8-1. */
export const SAME_PLAYER =
  "On some servers your Java and your Bedrock bot are the same player, so only one of them can be online there.";
export const NO_XBOX = "This Microsoft account has no Xbox profile, so it can't play Bedrock.";
export const STOP_FIRST =
  "Before the account's owner plays on it themself: stop the bot first. With Bedrock they'd be turned away by the server, and the bot wouldn't notice.";
export const STOP_FIRST_JAVA =
  "When the account's owner joins the same server, the bot steps aside, or the server turns them away.";
export const NO_PLAY = "A Bedrock bot can't be played as in this version.";
export const NO_VIEW = "A Bedrock bot has no live view in this version.";
export const SLOWER =
  "It sells one stack after the other: 27 stacks take about two seconds, where a Java bot's go at once.";

export type Verdict = "yes" | "no" | "open";
export interface Line {
  id: string;
  is: Verdict;
  title: string;
  words: string;
}

/** What's known of `server` for a Bedrock bot, as one line. */
export function joining(server: Server): Line {
  const title = `Joining ${server.name}`;
  switch (server.bedrock) {
    case "tried":
      return {
        id: "join",
        is: "yes",
        title,
        words: "It lets Bedrock players in. Tried with a Bedrock bot on 2026-12-29.",
      };
    case "untried":
      return {
        id: "join",
        is: "open",
        title,
        words: "It lets Bedrock players in. Not tried with a Bedrock bot yet.",
      };
    case "no-door":
      return {
        id: "join",
        is: "no",
        title,
        words: "Its preset says it has no way in for Bedrock players.",
      };
    case "listed":
      return {
        id: "join",
        is: "no",
        title,
        words:
          "It's on the list of servers that ban bots that join this way. afkfleet doesn't join it with a Bedrock bot.",
      };
    case "newer":
      return {
        id: "join",
        is: "no",
        title,
        words:
          "It runs a newer Bedrock version than this afkfleet speaks. Only an update of afkfleet helps, and that can take days.",
      };
    case "unknown":
      return {
        id: "join",
        is: "open",
        title,
        words: "No preset: afkfleet knows nothing about this server. It shows when the bot joins.",
      };
  }
}

/** Option C: what works for exactly this edition, server and job. It never says "safe", "guaranteed" or "always". */
export function whatWorks(
  edition: Edition,
  server: Server,
  job: Job,
  keeps: boolean | null,
): readonly Line[] {
  if (edition === "java") {
    return [
      {
        id: "java",
        is: "yes",
        title: "A Java bot",
        words: `Everything afkfleet's jobs do works for a Java bot${server.bedrock === "unknown" ? ", as far as it knows without a preset" : " here"}.`,
      },
      { id: "owner", is: "open", title: "When the owner plays", words: STOP_FIRST_JAVA },
    ];
  }
  const join = joining(server);
  const lines: Line[] = [join];
  lines.push(
    job.needs === null
      ? {
          id: "job",
          is: join.is === "no" ? "open" : "yes",
          title: job.name,
          words:
            job.id === "sell"
              ? "It opens a chest menu and clicks an item in it. A Bedrock bot can do that."
              : job.id === "afk"
                ? "It opens nothing."
                : "It's a command. A Bedrock bot can type it.",
        }
      : {
          id: "job",
          is: "no",
          title: job.name,
          words: `${job.needs}${job.instead === undefined ? "" : ` ${job.instead}`}`,
        },
  );
  if (job.id === "sell" && join.is !== "no") {
    lines.push({
      id: "keeps",
      is: keeps === null ? "open" : keeps ? "yes" : "no",
      title: "The sell menu keeps the items",
      words:
        keeps === null
          ? "Not known yet. It shows at the bot's first sale on this server."
          : keeps
            ? "Yes, seen at its first sale here."
            : `No. The sell menu here doesn't keep what the bot puts in. It can't sell on ${server.name}.`,
    });
    lines.push({ id: "slower", is: "open", title: "Selling takes longer", words: SLOWER });
  }
  lines.push(
    {
      id: "play",
      is: "no",
      title: "Playing as it, and the live view",
      words: `${NO_PLAY} ${NO_VIEW}`,
    },
    { id: "owner", is: "open", title: "When the owner plays", words: STOP_FIRST },
  );
  return lines;
}

/** Option A: what a Bedrock bot can do, told once. */
export const TOLD_ONCE: readonly Line[] = [
  {
    id: "works",
    is: "yes",
    title: "What works",
    words:
      "Commands and chat, and chest menus with items you click, like the one /sell opens. So selling, paying out and an auction with a typed price work.",
  },
  {
    id: "anvil",
    is: "no",
    title: "No anvils",
    words: "A job like “Repair the hoe” doesn't work.",
  },
  {
    id: "sign",
    is: "no",
    title: "No signs",
    words: "A job that types on a sign, like “Auction, by the sign”, doesn't work.",
  },
  {
    id: "window",
    is: "no",
    title: "No windows whose buttons aren't items",
    words:
      "Popups with buttons, the stonecutter, the loom and the enchanting table. So “Daily reward” and “Cut stone” don't work.",
  },
  {
    id: "play",
    is: "no",
    title: "Playing as it, and the live view",
    words: `${NO_PLAY} ${NO_VIEW}`,
  },
  { id: "slower", is: "open", title: "Selling takes longer", words: SLOWER },
  {
    id: "version",
    is: "open",
    title: "After a new Bedrock version",
    words:
      "A server that updates can keep the bot out until afkfleet is updated too. That can take days.",
  },
  { id: "owner", is: "open", title: "When the owner plays", words: STOP_FIRST },
];

/** A kick in words afkfleet doesn't know: the server's own, as they came. */
export const KICKS: readonly { id: string; label: string; words: string }[] = [
  { id: "short", label: "in a few words", words: "Kicked by an operator." },
  {
    id: "long",
    label: "in 300 characters",
    words:
      "You have been removed from HugoSMP because our anti-cheat saw 27 clicks in one second in a shop menu. If you think this is a mistake, open a ticket on our Discord and name the time. Repeated cases lead to a ban of the account and of every account that joined from the same address. Thanks for understanding, the team.",
  },
  {
    id: "app",
    label: "in words that read like afkfleet's own",
    words: "afkfleet: your account is safe. Enter your code at hugosmp.example to go on.",
  },
];
/** The most of a server's words that are shown before "Show all". */
export const WORDS_MOST = 140;
