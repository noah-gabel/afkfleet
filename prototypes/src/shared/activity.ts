// What a shared screen asks about what a bot does. In D1 that's the placeholder job; in D3 each option
// gives its own words and its own cards here, so the column, the overview, the bot's page and the
// Workshop show them without knowing which option is open.
import { type ComponentType, createContext, useContext } from "react";
import { jobLine, jobOf } from "./world/jobs";
import type { Bot } from "./world/types";
import { useWorld } from "./world/world";

export interface Activity {
  /** What the bot does, in a word or three, for the column's row and a card. */
  name: (bot: Bot) => string;
  /** How it's going, in one line. */
  line: (bot: Bot, clock: number) => string;
  /** The cards on the bot's page, in place of D1's "Job" and "Quick actions". */
  Cards: ComponentType<{ bot: Bot }>;
  /** What the Workshop makes, as its first line says it, and how that reaches a friend. */
  workshop: { intro: string; row: string; about: string; Example: ComponentType };
}

/** The open option's; null in D1. */
export const ActivityContext = createContext<Activity | null>(null);

/** The open option's words and cards; null in D1. */
export function useActivity() {
  return useContext(ActivityContext);
}

/** What `bot` does, in a word or three, and how it's going. */
export function useDoing(bot: Bot): { name: string; line: string } {
  const activity = useActivity();
  const { world } = useWorld();
  return activity === null
    ? { name: jobOf(bot.job).name, line: jobLine(bot, world.clock) }
    : { name: activity.name(bot), line: activity.line(bot, world.clock) };
}

/** What the button that links an account is called: D1's prototypes came before that was decided. */
export function useAddLabel(): string {
  return useActivity() === null ? "Link an account" : "Add a bot";
}
