// Option B's chips: what each lets through. All six read the same lines, and one line can be under several.
import type { Read } from "../../shared/world/chatRules";

export const CHIPS = ["all", "bot", "replies", "payments", "players", "away"] as const;
export type ChipId = (typeof CHIPS)[number];

export const CHIP_NAMES: Readonly<Record<ChipId, string>> = {
  all: "All",
  bot: "To the bot",
  replies: "Replies",
  payments: "Payments",
  players: "Players",
  away: "Put away",
};

/** What each lets through, for many of them: "3 payment lines in the 62 lines shown". */
export const CHIP_LINES: Readonly<Record<ChipId, string>> = {
  all: "lines",
  bot: "said to the bot",
  replies: "replies to the bot",
  payments: "payment lines",
  players: "lines of players",
  away: "put away",
};

/** What's said where a chip lets nothing through. */
export const NOTHING_IN: Readonly<Record<ChipId, string>> = {
  all: "Nothing yet.",
  bot: "Nobody said anything to the bot in these lines.",
  replies: "No reply to the bot in these lines.",
  payments: "No payment line among these.",
  players: "No player's line among these.",
  away: "No line is put away yet. Press on a line to say what lines like it are.",
};

export const asChip = (chip: string): ChipId => CHIPS.find((one) => one === chip) ?? "all";

export function isUnder(chip: ChipId, { toBot, gives, writer }: Read): boolean {
  const meaning = gives?.meaning;
  switch (chip) {
    case "all":
      return true;
    case "bot":
      return toBot !== null;
    case "players":
      return writer === "named" || writer === "form";
    case "replies":
      return meaning === "reply" || meaning === "sale";
    case "payments":
      return meaning === "payment";
    case "away":
      return meaning === "noise" || meaning === "announcement";
  }
}
