// The fake fleet the app opens with, for each of the three people who can look at it: alex, the fleet's Owner;
// kim, a Member, whom alex lets use BerryBot and sam Miner_2; and robin, who has never been here. It's one
// fleet with everything in it: jobs, presets, the chat, the live view, and Java and Bedrock bots side by side.
import type { JobSetup } from "../d3/own";
import { startPage } from "../d4/start";
import { withChat } from "../d5/start";
import { withView } from "../d7/start";
import { withBedrock } from "../d8/start";
import { COLLECT_STARS } from "../d10/ours";
import type { NewRole } from "../frame/choices";
import { TASKS, type TaskId } from "../frame/tasks";
import { bedrockDone, OWN_BEDROCK } from "../shared/world/bedrock";
import { postHere } from "../shared/world/post";
import type { Bot, Persona, World } from "../shared/world/types";

/** What alex lets kim use. */
const SHARED = "BerryBot";

/** What alex's Member has of it: BerryBot is alex's. */
const sharedWith = (bot: Bot): Bot => (bot.name === SHARED ? { ...bot, sharedBy: "alex" } : bot);

/** alex's AfkBot1 does a job alex made in the Workshop (D10), set to something else than it begins with. */
function withMadeJob(bot: Bot): Bot {
  const { turns } = bot;
  if (bot.name !== "AfkBot1" || turns === null) {
    return bot;
  }
  const own: JobSetup = {
    ...(turns.own as JobSetup),
    job: COLLECT_STARS,
    made: { [COLLECT_STARS]: { every: 20, spot: postHere(turns, true) } },
  };
  return { ...bot, turns: { ...turns, own } };
}

/** The world `persona` opens the app in. `role`: what a new friend is on the server. */
export function startApp(persona: Persona, role: NewRole): World {
  const page = startPage(persona, role);
  const isNew = persona === "new";
  const isMember = persona === "user";
  const fleet: World = {
    ...page,
    bots: isMember ? page.bots.map(sharedWith) : isNew ? page.bots : page.bots.map(withMadeJob),
    accounts: page.accounts.map((one) =>
      isMember && one.name === SHARED ? { ...one, sharedBy: "alex", sharedWith: [] } : one,
    ),
    setup:
      page.setup === null || isNew
        ? page.setup
        : { ...page.setup, role: isMember ? "Member" : "Owner" },
  };
  return withChat(withBedrock(withView(fleet)));
}

/** What the third bot of the fourth task waits for: its last payout's answer was one its preset doesn't know. */
const IN_DOUBT = "BerryBot";
/** That answer, and what the server would have said if the preset knew it. */
const ANSWER = "Transfer to Trader22 done: 300M";
const KNOWN_ANSWER = "You paid Trader22 300,00M";

/** What went wrong while kim was away: three bots, each with something else and a way out of its own. */
function whileAway(world: World): World {
  const payout = world.bots
    .find(({ name }) => name === IN_DOUBT)
    ?.turns?.plan.tasks.find(({ kind }) => kind === "payout");
  const kicked = bedrockDone(world, { do: "kick", bot: OWN_BEDROCK, words: "short" });
  const { chat } = kicked;
  return {
    ...kicked,
    // Its timeline and its chat tell the same story as the question on its page.
    events: kicked.events.map((one) =>
      one.kind === "payout" && one.bot === IN_DOUBT && one.day === 0
        ? {
            ...one,
            phrase:
              "stopped its payouts: the server's answer to the last one wasn't one its preset knows",
          }
        : one,
    ),
    chat:
      chat === null
        ? null
        : {
            ...chat,
            rooms: {
              ...chat.rooms,
              [IN_DOUBT]: (chat.rooms[IN_DOUBT] ?? []).map((line) =>
                line.text === `[Bank] ${KNOWN_ANSWER}`
                  ? { ...line, text: `[Bank] ${ANSWER}` }
                  : line,
              ),
            },
          },
    accounts: kicked.accounts.map((one) =>
      one.name === "AfkBot1" ? { ...one, state: "sign-in" } : one,
    ),
    bots: kicked.bots.map((bot) =>
      bot.name !== IN_DOUBT || bot.turns === null || payout === undefined
        ? bot
        : {
            ...bot,
            turns: {
              ...bot.turns,
              exchanges: bot.turns.exchanges.map((one) =>
                one.kind === "paid" && one.detail === KNOWN_ANSWER
                  ? {
                      ...one,
                      kind: "unsure",
                      text: "An answer to a payout its preset doesn't know",
                      detail: ANSWER,
                    }
                  : one,
              ),
              unsure: {
                key: payout.key,
                at: world.clock - 6 * 60,
                money: 300_000_000,
                to: "Trader22",
                said: ANSWER,
                from: null,
                left: false,
              },
            },
          },
    ),
  };
}

/** The world a task begins in. */
export function startTask(task: TaskId): World {
  const world = startApp(TASKS[task].who, "member");
  return task === "4" ? whileAway(world) : world;
}
