// "What works here" (D8-7): what's known for exactly this Bedrock account, this server and this job. A line
// never says "safe", "guaranteed" or "always". What a job needs is read from its script, or isn't known; a
// preset says only whether Bedrock players can join; and "tried" is this fleet's own record (D8-9).
import { jobInfo } from "../d3/a/declared";
import {
  cannotJoin,
  fitOf,
  jobOfBot,
  KNOWN,
  ONLY_FOR,
  SLOWER,
  STOP_FIRST,
  serverKey,
} from "../shared/world/bedrock";
import { serverNameOf } from "../shared/world/jobs";
import type { Bot, World } from "../shared/world/types";
import { NOT_PLAYED } from "../shared/world/viewing";

export type Verdict = "yes" | "no" | "open";
export interface Line {
  id: string;
  is: Verdict;
  title: string;
  words: string;
}

/** Whether a Bedrock bot of this fleet has joined `bot`'s server, and when. */
export function triedWords(world: World, bot: Pick<Bot, "server" | "address">): string {
  const on = world.bedrock?.joined[serverKey(bot)];
  return on === undefined
    ? "No Bedrock bot of this fleet has joined it yet: not tried."
    : `A Bedrock bot of this fleet last joined on ${on}.`;
}

/** The name of where `bot` plays: a server the fleet knows, or the typed address. */
export const placeOf = (bot: Bot): string =>
  bot.server === "other"
    ? (KNOWN.find((one) => one.address === bot.address)?.name ?? bot.address ?? "that server")
    : serverNameOf(bot);

function joining(world: World, bot: Bot): Line {
  const title = `Joining ${placeOf(bot)}`;
  const tried = triedWords(world, bot);
  const isTried = world.bedrock?.joined[serverKey(bot)] !== undefined;
  if (bot.server === "hugo") {
    return {
      id: "join",
      is: isTried ? "yes" : "open",
      title,
      words: `Its preset says that Bedrock players can join. ${tried}`,
    };
  }
  const known = KNOWN.find((one) => one.address === bot.address);
  const cannot = known === undefined ? null : cannotJoin(known);
  return cannot !== null
    ? { id: "join", is: "no", title, words: cannot }
    : {
        id: "join",
        is: isTried ? "yes" : "open",
        title,
        words:
          known === undefined
            ? `No preset says whether Bedrock players can join it. It shows when the bot joins. ${tried}`
            : `Its preset says that Bedrock players can join. ${tried}`,
      };
}

export function worksFor(world: World, bot: Bot): readonly Line[] {
  const job = jobOfBot(bot);
  const { name } = jobInfo(job);
  const fit = fitOf(job);
  const keeps = world.bedrock?.keeps[serverKey(bot)];
  const place = placeOf(bot);
  return [
    joining(world, bot),
    fit.is === "works"
      ? { id: "job", is: "yes", title: `Its job, ${name}`, words: fit.how }
      : fit.is === "not"
        ? { id: "job", is: "no", title: `Its job, ${name}`, words: fit.needs }
        : { id: "job", is: "open", title: `Its job, ${name}`, words: `Not known. ${fit.why}` },
    ...(job === "sell"
      ? ([
          {
            id: "keeps",
            is: keeps === undefined ? "open" : keeps ? "yes" : "no",
            title: `The sell menu on ${place} keeps the items`,
            words:
              keeps === undefined
                ? "Not known yet. It shows at the first sale."
                : keeps
                  ? "Yes, seen at a sale."
                  : `No. The menu doesn't keep what a Bedrock bot puts in, so it can't sell on ${place}.`,
          },
          { id: "slower", is: "open", title: "Selling takes longer", words: SLOWER },
        ] as const)
      : []),
    {
      id: "play",
      is: "no",
      title: "Playing as it, and the live view",
      words: `${NOT_PLAYED}, and it has no live view in this version.`,
    },
    { id: "owner", is: "open", title: "When the account's owner plays", words: STOP_FIRST },
    {
      id: "version",
      is: "open",
      title: "After a new Bedrock version",
      words:
        "A server that updates can keep the bot out until afkfleet is updated too. That can take days.",
    },
    { id: "only-for", is: "open", title: "Which servers", words: ONLY_FOR },
  ];
}
