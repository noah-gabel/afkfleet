// The fake fleet D8 starts with: D7's, with a Bedrock bot beside the Java ones. Every Bedrock example is on a
// made-up server, Lantern Vale, which somebody in the fleet made a preset for: no real server is named beside
// a Bedrock bot. MossyFox7 is the Bedrock edition of the Microsoft account that is MossyFox too (D8-1): it
// stands AFK there, and MossyFox was linked for the same server and never started. The friend's account isn't
// linked yet: that's the task.
import { PLAIN_JOBS } from "../d3/a/plan";
import { planOf } from "../d3/start";
import { startView } from "../d7/start";
import { freshBedrock, OWN_BEDROCK, OWN_JAVA } from "../shared/world/bedrock";
import { factsAtStart } from "../shared/world/facts";
import { KNOWN, type KnownServer, LANTERN, presetIdOf } from "../shared/world/madeUp";
import type { Details, OwnPreset } from "../shared/world/presets";
import { newBot } from "../shared/world/seed";
import { pickOf } from "../shared/world/servers";
import { freshTurns } from "../shared/world/turns";
import type { Account, Bot, Persona, World } from "../shared/world/types";

/** Who made the made-up servers' presets and shared them with the fleet. */
const MAKER = "kim";

function afkBot(name: string, clock: number, at: number, more: Partial<Bot>): Bot {
  const own = { ...PLAIN_JOBS, job: "afk", known: ["afk"] } as const;
  return {
    ...newBot(name, "other", clock - 2 * 3_600, at),
    address: LANTERN.address,
    turns: freshTurns({ own, plan: planOf(own) }, clock),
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

/** `who`: the fleet's Owner, or a Member, whose accounts an admin approves. */
export function startBedrock(who: Persona): World {
  const world = startView("java");
  const { setup, facts, presets, clock } = world;
  if (setup === null || facts === null || presets === null) {
    return world;
  }
  const isMember = who === "user";
  const { unseen: _, ...seen } = afkBot(OWN_BEDROCK, clock, world.bots.length, {
    edition: "bedrock",
    state: "online",
    balance: 2_310_000,
    stars: 87,
  });
  const twin: Bot = seen;
  const java = afkBot(OWN_JAVA, clock, world.bots.length + 1, { state: "stopped" });
  // A made-up server is as its preset says.
  const details = presets.real.hugo;
  const made = KNOWN.filter(({ bedrock }) => bedrock === "joins").map((one) =>
    presetOf(one, details),
  );
  const lantern = made.find(({ id }) => id === presetIdOf(LANTERN.address));
  return {
    ...world,
    bots: [...world.bots, twin, java],
    accounts: [...world.accounts, accountOf(twin), accountOf(java)],
    people: isMember
      ? world.people.map((one) =>
          one.name === world.me
            ? { ...one, role: "Member" }
            : one.name === "sam"
              ? { ...one, role: "Owner" }
              : one,
        )
      : world.people,
    setup: { ...setup, role: isMember ? "Member" : "Owner" },
    facts: {
      ...facts,
      bots: {
        ...facts.bots,
        [twin.name]: factsAtStart(twin),
        [java.name]: factsAtStart(java),
      },
    },
    presets: {
      ...presets,
      real: { ...presets.real, other: details },
      own: [...presets.own, ...made],
      picks:
        lantern === undefined
          ? presets.picks
          : {
              ...presets.picks,
              [twin.name]: pickOf(lantern, MAKER),
              [java.name]: pickOf(lantern, MAKER),
            },
    },
    bedrock: freshBedrock(),
  };
}
