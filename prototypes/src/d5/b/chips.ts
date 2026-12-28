// Option B's chips: what each lets through. All six read the same lines, and one line can be under several.
import type { Read } from "../../shared/world/chatRules";

export const CHIPS = ["all", "bot", "replies", "money", "players", "quiet"] as const;
export type ChipId = (typeof CHIPS)[number];

export const CHIP_NAMES: Readonly<Record<ChipId, string>> = {
  all: "All",
  bot: "To the bot",
  replies: "Server replies",
  money: "Money",
  players: "Players",
  quiet: "Quiet",
};

/** What's said where a chip lets nothing through. */
export const NOTHING_IN: Readonly<Record<ChipId, string>> = {
  all: "Nothing yet.",
  bot: "Nobody said anything to the bot.",
  replies: "The server hasn't answered the bot.",
  money: "No money came or went.",
  players: "No player said anything.",
  quiet: "No line is of a quiet class yet. Press on a line to say what lines like it are.",
};

export const asChip = (chip: string): ChipId => CHIPS.find((one) => one === chip) ?? "all";

export function isUnder(chip: ChipId, { toBot, gives, origin }: Read): boolean {
  switch (chip) {
    case "all":
      return true;
    case "bot":
      return toBot !== null;
    case "players":
      return origin === "player";
    default:
      return gives?.group === chip;
  }
}
