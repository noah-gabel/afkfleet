// The fake fleet the app opens with, for each of the three people who can look at it: alex, the fleet's Owner;
// kim, a Member, whom alex lets use BerryBot and sam Miner_2; and robin, who has never been here. It's one
// fleet with everything in it: jobs, presets, the chat, the live view, and Java and Bedrock bots side by side.
import { startPage } from "../d4/start";
import { withChat } from "../d5/start";
import { withView } from "../d7/start";
import { withBedrock } from "../d8/start";
import type { NewRole } from "../frame/choices";
import { TASKS, type TaskId } from "../frame/tasks";
import type { Bot, Persona, World } from "../shared/world/types";

/** What alex lets kim use. */
const SHARED = "BerryBot";

/** What alex's Member has of it: BerryBot is alex's. */
const sharedWith = (bot: Bot): Bot => (bot.name === SHARED ? { ...bot, sharedBy: "alex" } : bot);

/** The world `persona` opens the app in. `role`: what a new friend is on the server. */
export function startApp(persona: Persona, role: NewRole): World {
  const page = startPage(persona, role);
  const isNew = persona === "new";
  const isMember = persona === "user";
  const fleet: World = {
    ...page,
    bots: isMember ? page.bots.map(sharedWith) : page.bots,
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

/** The world a task begins in. */
export function startTask(task: TaskId): World {
  return startApp(TASKS[task].who, "member");
}
