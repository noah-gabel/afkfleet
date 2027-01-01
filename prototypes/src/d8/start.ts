// Bedrock in the fake fleet: a Bedrock bot beside the Java ones. Every Bedrock example is on a
// made-up server, Lantern Vale, which somebody in the fleet made a preset for: no real server is named beside
// a Bedrock bot. MossyFox7 is the Bedrock edition of the Microsoft account that is MossyFox too (D8-1): it
// stands AFK there, and MossyFox was linked for the same server and never started. The friend's account isn't
// linked yet: that's the task.
import { PLAIN_JOBS, planOfJobs } from "../d3/a/plan";
import { timeOfDay } from "../shared/format";
import { freshBedrock, OWN_BEDROCK, OWN_JAVA } from "../shared/world/bedrock";
import { factsAtStart } from "../shared/world/facts";
import { KNOWN, type KnownServer, LANTERN, presetIdOf } from "../shared/world/madeUp";
import type { Details, OwnPreset } from "../shared/world/presets";
import { newBot } from "../shared/world/seed";
import { pickOf } from "../shared/world/servers";
import { freshTurns } from "../shared/world/turns";
import type { Account, Bot, FleetEvent, World } from "../shared/world/types";

/** Who made the made-up servers' presets and shared them with the fleet. */
const MAKER = "kim";

function afkBot(name: string, clock: number, at: number, more: Partial<Bot>): Bot {
  const own = { ...PLAIN_JOBS, job: "afk", known: ["afk"] } as const;
  return {
    ...newBot(name, "other", clock - 2 * 3_600, at),
    address: LANTERN.address,
    turns: freshTurns({ own, plan: planOfJobs(own) }, clock),
    gives: true,
    ...more,
  };
}

const accountOf = ({ name, edition, tile }: Bot): Account => ({
  name,
  edition,
  tile,
  state: "linked",
  sharedBy: null,
  sharedWith: [],
});

/** What the person did with them: linked both yesterday, and started one two hours ago. */
function done(who: string, clock: number): readonly FleetEvent[] {
  const one = (day: number, time: string, kind: "account" | "bot", does: string, bot: string) => ({
    id: 0,
    day,
    time,
    kind,
    subject: who,
    phrase: `${does} ${bot}`,
    who,
    bot,
  });
  return [
    one(0, timeOfDay(clock - 2 * 3_600), "bot", "started", OWN_BEDROCK),
    one(1, "18:52", "account", "linked the Bedrock account", OWN_BEDROCK),
    one(1, "18:40", "account", "linked the account", OWN_JAVA),
  ];
}

/** The preset of a made-up server that Bedrock players can join: it has what a shop server's has. */
const presetOf = ({ name, address }: KnownServer, details: Details): OwnPreset => ({
  id: presetIdOf(address),
  name,
  owner: MAKER,
  server: "other",
  version: 1,
  details,
  shared: true,
  copied: null,
});

/** `world` with the made-up servers' presets, and two bots of the person's own on Lantern Vale if they have any. */
export function withBedrock(world: World): World {
  const { facts, presets, clock } = world;
  if (facts === null || presets === null) {
    return world;
  }
  // A made-up server is as its preset says.
  const details = presets.real.hugo;
  const made = KNOWN.filter(({ bedrock }) => bedrock === "joins").map((one) =>
    presetOf(one, details),
  );
  const known: World = {
    ...world,
    presets: {
      ...presets,
      real: { ...presets.real, other: details },
      own: [...presets.own, ...made],
    },
    bedrock: freshBedrock(),
  };
  if (world.bots.length === 0) {
    return known;
  }
  const { unseen: _, ...seen } = afkBot(OWN_BEDROCK, clock, world.bots.length, {
    edition: "bedrock",
    state: "online",
    balance: 2_310_000,
    stars: 87,
  });
  const twin: Bot = seen;
  const java = afkBot(OWN_JAVA, clock, world.bots.length + 1, { state: "stopped" });
  const lantern = made.find(({ id }) => id === presetIdOf(LANTERN.address));
  return {
    ...known,
    bots: [...world.bots, twin, java],
    accounts: [...world.accounts, accountOf(twin), accountOf(java)],
    events: [...world.events, ...done(world.me, clock)],
    facts: {
      ...facts,
      bots: {
        ...facts.bots,
        [twin.name]: factsAtStart(twin),
        [java.name]: factsAtStart(java),
      },
    },
    presets:
      known.presets === null || lantern === undefined
        ? known.presets
        : {
            ...known.presets,
            picks: {
              ...presets.picks,
              [twin.name]: pickOf(lantern, MAKER),
              [java.name]: pickOf(lantern, MAKER),
            },
          },
  };
}
