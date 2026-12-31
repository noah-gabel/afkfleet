// D5: what HugoSMP's shipped preset says about its chat: the classes, and which lines are of which. Lines that
// stand out are given as whole lines, those that are put away by how they begin, and a player's by where the
// name stands. Options A, B and D go by classes people can change and add to. Option C's are a closed set the
// app itself knows, each with a behaviour, so the same rules lead to those there.
import type { ChatClass, ChatRule, How, RuleSet } from "./chatRules";

const kind = (
  id: string,
  name: string,
  meaning: ChatClass["meaning"],
  colour: ChatClass["style"]["colour"],
  icon: ChatClass["style"]["icon"],
  badge: string,
  weight: ChatClass["style"]["weight"] = "plain",
): ChatClass => ({ id, name, meaning, style: { colour, weight, icon, badge } });

/**
 * The kinds of line the preset knows, in the order of their chips (D5-1). The first three are what the bot's
 * job has to do with. `players` has no rule: it's every player's line that no other kind takes.
 */
const CLASSES: readonly ChatClass[] = [
  kind("payment", "Payment", "payment", 3, "coins", "Payment"),
  kind("sale", "The bot's sale", "sale", 4, "cart", "Sale"),
  kind("reply", "The server's answer to the bot", "reply", 1, "reply", "Answer"),
  kind("private", "Private message", "private", 2, "chat", "Private"),
  kind("tpa", "TPA request", "announcement", 5, "send", "TPA"),
  kind("players", "Players' chat", "talk", 8, "user", "Players"),
  kind("clan", "Clan chat", "talk", 11, "users", "Clan"),
  kind("about", "About players", "announcement", 10, "door", "Player info", "quiet"),
  kind("auction", "Auction", "noise", 6, "gavel", "Auction", "quiet"),
  kind("announcement", "Server message", "announcement", 9, "megaphone", "Server", "quiet"),
  kind("advert", "Advert", "noise", 12, "gift", "Advert", "quiet"),
  kind("warning", "Warning", "announcement", 7, "alert", "Warning", "marked"),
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
  rule("whole", "tpa", "[TPA] {player} wants to teleport to you. /tpaccept or /tpdeny", "tpa"),
  rule("whole", "joined", "[+] {player} joined the game", "about"),
  rule("whole", "left", "[-] {player} left the game", "about"),
  rule("whole", "died", "[Death] {player} was slain by {text}", "about"),
  rule("start", "restarts", "[HugoSMP] The {any} restarts {any}", "warning", { stays: true }),
  rule("start", "shutdown", "[HugoSMP] Shutdown {any}", "warning", { stays: true }),
  rule("start", "restart", "[Server] Restart {any}", "warning", { stays: true }),
  rule("start", "auctions", "[AH] {any}", "auction"),
  rule("start", "shop-open", "[HugoSMP] The shop is open{any}", "advert"),
  rule("start", "shop-new", "[HugoSMP] New in the shop{any}", "advert"),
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
  ...CLASSES.filter(({ id }) => ["payment", "reply", "sale"].includes(id)),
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
  advert: "noise",
  clan: "players",
  private: "said",
  tpa: "announcement",
  about: "announcement",
  warning: "announcement",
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
