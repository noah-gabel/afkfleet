// D5: what HugoSMP's shipped preset says about its chat: the classes, and by which start a line is of which.
// Options A and B go by classes people can change and add to. Option C's are a closed set the app itself
// knows, each with a behaviour, so the same starts lead to those there.
import type { ChatClass, ChatRule, RuleSet } from "./chatRules";

/** How long after a line of the bot's the server still answers it, in seconds. */
export const ANSWERS_FOR = 10;

const CLASSES: readonly ChatClass[] = [
  {
    id: "reply",
    name: "Reply to the bot",
    origin: "server",
    style: { colour: 1, weight: "plain", icon: "reply", badge: "Reply" },
    group: "replies",
  },
  {
    id: "money",
    name: "Money",
    origin: "server",
    style: { colour: 3, weight: "marked", icon: "coins", badge: "Money" },
    group: "money",
  },
  {
    id: "sale",
    name: "The bot's sale",
    origin: "server",
    style: { colour: 4, weight: "plain", icon: "cart", badge: "Sale" },
    group: "replies",
  },
  {
    id: "auction",
    name: "Auction",
    origin: "server",
    style: { colour: 6, weight: "quiet", icon: "gavel", badge: "Auction" },
    group: "quiet",
  },
  {
    id: "announcement",
    name: "Announcement",
    origin: "server",
    style: { colour: 5, weight: "quiet", icon: "megaphone", badge: "News" },
    group: "quiet",
  },
  {
    id: "clan",
    name: "Clan chat",
    origin: "player",
    style: { colour: 2, weight: "plain", icon: "users", badge: "Clan" },
    group: "players",
  },
];

const rule = (
  id: string,
  pattern: string,
  gives: string,
  more: Partial<ChatRule> = {},
): ChatRule => ({ id, pattern, gives, origin: "server", within: null, ...more });

const RULES: readonly ChatRule[] = [
  rule("clan", "[Clan] {sender} : ", "clan", { origin: "player" }),
  rule("paid", "[Bank] You paid {any}", "money"),
  rule("paid-you", "[Bank] {any} paid you {any}", "money"),
  rule("bank", "[Bank] {any}", "reply", { within: ANSWERS_FOR }),
  rule("sold", "[Shop] You sold {any}", "sale"),
  rule("shop", "[Shop] {any}", "reply", { within: ANSWERS_FOR }),
  rule("server", "[Server] {any}", "reply", { within: ANSWERS_FOR }),
  rule("auctions", "[AH] {any}", "auction"),
  rule("announced", "[HugoSMP] {any}", "announcement"),
];

/** What options A and B start with. */
export const HUGO_RULES: RuleSet = { classes: CLASSES, rules: RULES };

/** Option C's closed set. */
export type KnownClass = "reply" | "money" | "said" | "sale" | "announcement" | "noise" | "players";

const known = (
  id: KnownClass,
  name: string,
  origin: ChatClass["origin"],
  style: ChatClass["style"],
): ChatClass => ({ id, name, origin, style, group: null });

const KNOWN: readonly ChatClass[] = [
  known("reply", "The server's reply to the bot", "server", {
    colour: 1,
    weight: "plain",
    icon: "reply",
    badge: "Reply",
  }),
  known("money", "Money", "server", { colour: 3, weight: "marked", icon: "coins", badge: "Money" }),
  known("said", "Said to the bot", "player", {
    colour: null,
    weight: "marked",
    icon: "chat",
    badge: "",
  }),
  known("sale", "The bot's own sales", "bot", {
    colour: 4,
    weight: "plain",
    icon: "cart",
    badge: "",
  }),
  known("announcement", "Announcements", "server", {
    colour: null,
    weight: "quiet",
    icon: "megaphone",
    badge: "",
  }),
  known("noise", "Noise", "server", { colour: null, weight: "quiet", icon: "bell", badge: "" }),
  known("players", "Players' talk", "player", {
    colour: null,
    weight: "plain",
    icon: null,
    badge: "",
  }),
];

const LEADS_TO: Readonly<Record<string, KnownClass>> = { auction: "noise", clan: "players" };

/** What option C knows on a server without a preset: its classes, and no line of any of them yet. */
export const KNOWN_ALONE: RuleSet = { classes: KNOWN, rules: [] };

/** What option C starts with: the same starts, and its own classes. */
export const HUGO_KNOWN: RuleSet = {
  classes: KNOWN,
  rules: [
    ...RULES.map((one) => ({ ...one, gives: LEADS_TO[one.gives] ?? one.gives })),
    // What the job sends for a sale belongs to it.
    rule("sell", "/sell", "sale", { origin: "bot" }),
  ],
};
