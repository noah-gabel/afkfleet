// The fake fleet D8 starts with: D7's, with a Bedrock bot beside the Java ones. MossyFox7 is the Bedrock
// edition of the Microsoft account that is MossyFox too (D8-1): it stands AFK on HugoSMP, and MossyFox was
// linked and never started. The friend's account isn't linked yet: that's the task.
import { PLAIN_JOBS } from "../d3/a/plan";
import { planOf } from "../d3/start";
import { startView } from "../d7/start";
import { freshBedrock, OWN_BEDROCK, OWN_JAVA } from "../shared/world/bedrock";
import { factsAtStart } from "../shared/world/facts";
import { newBot } from "../shared/world/seed";
import { freshTurns } from "../shared/world/turns";
import type { Account, Bot, Persona, World } from "../shared/world/types";

function afkBot(name: string, clock: number, at: number, more: Partial<Bot>): Bot {
  const own = { ...PLAIN_JOBS, job: "afk", known: ["afk"] } as const;
  return {
    ...newBot(name, "hugo", clock - 2 * 3_600, at),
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

/** `who`: the fleet's Owner, or a Member, whose accounts an admin approves. */
export function startBedrock(who: Persona): World {
  const world = startView("java");
  const { setup, facts, clock } = world;
  if (setup === null || facts === null) {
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
    bedrock: freshBedrock(),
  };
}
