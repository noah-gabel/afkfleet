// The five tasks somebody can try without help. Each starts the app anew for the person it's about, so none
// depends on what was done before. They stand outside the app, over its window.
import type { Persona } from "../shared/world/types";

export const TASK_IDS = ["1", "2", "3", "4", "5"] as const;
export type TaskId = (typeof TASK_IDS)[number];

export const isTask = (raw: string | null): raw is TaskId => TASK_IDS.some((one) => one === raw);

export interface Task {
  /** In a few words, for the button that opens it. */
  name: string;
  who: Persona;
  text: string;
  /** How they know that it's done. */
  done: string;
}

export const TASKS: Readonly<Record<TaskId, Task>> = {
  "1": {
    name: "Get in",
    who: "new",
    text: "You're robin. sam runs a fleet of Minecraft bots and sent you an invitation. Get in, and let your first bot sell sweet berries.",
    done: "your bot is online, and its job is Sell.",
  },
  "2": {
    name: "Give a job",
    who: "user",
    text: "You're kim. AfkBot1 only stands around. Let it sell its sweet berries each time it's full, and let it pay everything out to AfkMain every two days in the evening.",
    done: "its page names the next payout.",
  },
  "3": {
    name: "Read the chat",
    who: "user",
    text: "You're kim. BerryBot's chat is full of adverts. Did its last payout arrive? Did a player write to it? Then put the vote adverts away.",
    done: "you know both, and the adverts are one line.",
  },
  "4": {
    name: "Fix it",
    who: "user",
    text: "You're kim, back after a day. Some of your bots need you. Find out which ones and why, and get them going again.",
    done: "no bot says any more that it needs you.",
  },
  "5": {
    name: "Play as a bot",
    who: "user",
    text: "You're kim. Is a player near BerryBot? Play as it yourself, walk away from its farm, and give it back. Does it go on selling?",
    done: "BerryBot sells again, at its old spot.",
  },
};
