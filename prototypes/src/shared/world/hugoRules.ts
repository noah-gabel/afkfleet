// D5: what HugoSMP's shipped preset says about its chat: the classes, and which lines are of which. Lines that
// stand out are given as whole lines, those that are put away by how they begin, and a player's by where the
// name stands. Options A, B and D go by classes people can change and add to. Option C's are a closed set the
// app itself knows, each with a behaviour, so the same rules lead to those there.
import type { ChatClass, ChatRule, How, RuleSet } from "./chatRules";

const CLASSES: readonly ChatClass[] = [
  {
    id: "payment",
    name: "Payment line",
    meaning: "payment",
    style: { colour: 3, weight: "plain", icon: "coins", badge: "Payment line" },
  },
  {
    id: "reply",
    name: "The server's reply to the bot",
    meaning: "reply",
    style: { colour: 1, weight: "plain", icon: "reply", badge: "Reply" },
  },
  {
    id: "sale",
    name: "The bot's sale",
    meaning: "sale",
    style: { colour: 4, weight: "plain", icon: "cart", badge: "Sale" },
  },
  {
    id: "auction",
    name: "Auction",
    meaning: "noise",
    style: { colour: 6, weight: "quiet", icon: "gavel", badge: "Auction" },
  },
  {
    id: "announcement",
    name: "Announcement",
    meaning: "announcement",
    style: { colour: 5, weight: "quiet", icon: "megaphone", badge: "" },
  },
  {
    id: "clan",
    name: "Clan chat",
    meaning: "talk",
    style: { colour: 2, weight: "plain", icon: "users", badge: "Clan" },
  },
  {
    id: "private",
    name: "Private message",
    meaning: "private",
    style: { colour: null, weight: "plain", icon: "chat", badge: "" },
  },
];

const rule = (
  how: How,
  id: string,
  pattern: string,
  gives: string,
  more: Pick<ChatRule, "stays" | "sent"> = {},
): ChatRule => ({ id, how, pattern, gives, ...more });

const RULES: readonly ChatRule[] = [
  rule("form", "whispered", "[{sender} -> me] ", "private"),
  // The tag is the clan's own name, which its players choose: any tag can stand there.
  rule("form", "clan", "[{any}] {sender} : ", "clan"),
  rule("whole", "paid", "[Bank] You paid {player} {amount}", "payment"),
  rule("whole", "paid-you", "[Bank] {player} paid you {amount}", "payment"),
  rule("whole", "sold", "[Shop] You sold {count} {text} for {amount}", "sale"),
  rule("whole", "sending", "[Bank] Sending {amount} to {player}…", "reply"),
  rule("whole", "balance", "[Bank] You have {amount}", "reply"),
  rule("whole", "nothing", "[Shop] There's nothing to sell right now.", "reply"),
  rule("whole", "got", "[Shop] You got {count} {text} for {count} stars", "reply"),
  rule("whole", "listed", "[AH] Your {count} {text} are up for auction", "reply"),
  rule("whole", "may-not", "[Server] You may not use /{text} here.", "reply"),
  rule("start", "restarts", "[HugoSMP] The {any} restarts {any}", "announcement", { stays: true }),
  rule("start", "restart", "[Server] Restart {any}", "announcement", { stays: true }),
  rule("start", "auctions", "[AH] {any}", "auction"),
  rule("start", "announced", "[HugoSMP] {any}", "announcement"),
];

/** What options A, B and D start with. */
export const HUGO_RULES: RuleSet = { classes: CLASSES, rules: RULES };

/** Option C's closed set. */
export type KnownClass =
  | "said"
  | "payment"
  | "reply"
  | "sale"
  | "announcement"
  | "noise"
  | "players";

const known = (
  id: KnownClass,
  name: string,
  meaning: ChatClass["meaning"],
  style: ChatClass["style"],
): ChatClass => ({ id, name, meaning, style });

const KNOWN: readonly ChatClass[] = [
  known("said", "Said to the bot", "private", {
    colour: null,
    weight: "marked",
    icon: "chat",
    badge: "",
  }),
  ...CLASSES.slice(0, 3),
  known("announcement", "Announcements", "announcement", {
    colour: null,
    weight: "quiet",
    icon: "megaphone",
    badge: "",
  }),
  known("noise", "Noise", "noise", { colour: null, weight: "quiet", icon: "away", badge: "" }),
  known("players", "Players' talk", "talk", {
    colour: null,
    weight: "plain",
    icon: null,
    badge: "",
  }),
];

const LEADS_TO: Readonly<Record<string, KnownClass>> = {
  auction: "noise",
  clan: "players",
  private: "said",
};

/** What option C knows on a server without a preset: its classes, and no line of any of them yet. */
export const KNOWN_ALONE: RuleSet = { classes: KNOWN, rules: [] };

/** What option C starts with: the same rules, and its own classes. */
export const HUGO_KNOWN: RuleSet = {
  classes: KNOWN,
  rules: [
    ...RULES.map((one) => ({ ...one, gives: LEADS_TO[one.gives] ?? one.gives })),
    // What the job sends for a sale belongs to it.
    rule("whole", "sell", "/sell", "sale", { sent: true }),
  ],
};
