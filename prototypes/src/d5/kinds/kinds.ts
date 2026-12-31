// D5, as decided (option B, D5-1 to D5-17): the kinds of a chat's lines. A kind is a look and a chip and nothing
// else: no job, script or payout asks for it (D5-7). The server's preset brings the kinds and their looks, the
// fleet's changes lie over those, and a person's own over the fleet's (D5-3). Which kind a line is of is read
// from what chatRules.ts made of it, and a person's own rules sort only what no player wrote.
import {
  type ChatClass,
  type ClassColour,
  COLOURS,
  fits,
  ICON_IDS,
  type IconId,
  inWords,
  type Read,
  type RuleSet,
  startOf,
} from "../../shared/world/chatRules";
import type { KindLook, KindLooks, KindStyle } from "../../shared/world/room";

export interface Kind {
  id: string;
  /** Its chip's name. */
  name: string;
  colour: ClassColour;
  icon: IconId;
  look: KindLook;
  /** Who made the kind: the server's preset, the fleet's admins, or the person. */
  whose: "preset" | "fleet" | "mine";
  /** The person changed how it looks for themself. */
  isMine: boolean;
  /** What it can't be made, and why; null where all four looks are open. */
  never: string | null;
}

export const LOOKS: readonly { value: KindLook; label: string }[] = [
  { value: "loud", label: "Stands out" },
  { value: "normal", label: "Normal" },
  { value: "quiet", label: "Quiet" },
  { value: "away", label: "Put away" },
];
export const LOOK_NAMES: Readonly<Record<KindLook, string>> = {
  loud: "Stands out",
  normal: "Normal",
  quiet: "Quiet",
  away: "Put away",
};

/** Known on every server, with or without a preset. */
const BUILT_IN: readonly Pick<Kind, "id" | "name" | "colour" | "icon" | "look">[] = [
  { id: "private", name: "Private", colour: 2, icon: "chat", look: "loud" },
  { id: "players", name: "Players", colour: 8, icon: "user", look: "normal" },
];

/** How the preset's kinds look before anybody changes them. */
const STARTS_AS: Readonly<Record<string, KindLook>> = {
  payment: "loud",
  private: "loud",
  warning: "loud",
  tpa: "normal",
  auction: "away",
};

/** D5-8: what putting away never hides, whatever anybody sets. */
const NEVER: Readonly<Record<string, string>> = {
  warning: "A warning can't be quiet or put away: a restart must never be missed.",
  private: "A private message can't be put away.",
};

const asColour = (value: number | null | undefined): ClassColour =>
  COLOURS.find((one) => one === value) ?? 8;
const asIcon = (value: string | null | undefined): IconId =>
  ICON_IDS.find((one) => one === value) ?? "chat";

function ofClass({
  id,
  name,
  meaning,
  style,
}: ChatClass): Omit<Kind, "whose" | "isMine" | "never"> {
  return {
    id,
    name: style.badge === "" ? name : style.badge,
    colour: asColour(style.colour),
    icon: asIcon(style.icon),
    look:
      STARTS_AS[id] ??
      (meaning === "noise"
        ? "away"
        : style.weight === "quiet"
          ? "quiet"
          : style.weight === "marked"
            ? "loud"
            : "normal"),
  };
}

/** A look that `never` allows: a warning stays in sight. */
function allowed(id: string, look: KindLook): KindLook {
  return (id === "warning" && (look === "quiet" || look === "away")) ||
    (id === "private" && look === "away")
    ? "normal"
    : look;
}

function styled<T extends Pick<Kind, "id" | "name" | "colour" | "icon" | "look">>(
  kind: T,
  change: Partial<KindStyle> | undefined,
): T {
  return change === undefined
    ? kind
    : {
        ...kind,
        name: change.name ?? kind.name,
        colour: change.colour === undefined ? kind.colour : asColour(change.colour),
        icon: change.icon === undefined ? kind.icon : asIcon(change.icon),
        look: allowed(kind.id, change.look ?? kind.look),
      };
}

/** The kinds of a server's lines as one person sees them, in the order of their chips. */
export function kindsOf(set: RuleSet, fleet: KindLooks, mine: KindLooks): readonly Kind[] {
  const preset = [
    ...set.classes.map(ofClass),
    ...BUILT_IN.filter(({ id }) => !set.classes.some((one) => one.id === id)),
  ].map((one) => ({ ...one, whose: "preset" as const }));
  const all = [
    ...preset,
    ...fleet.kinds.map((one) => ({ ...asKind(one), whose: "fleet" as const })),
    ...mine.kinds.map((one) => ({ ...asKind(one), whose: "mine" as const })),
  ];
  return all.map((one) => ({
    ...styled(styled(one, fleet.styles[one.id]), mine.styles[one.id]),
    isMine: one.whose !== "mine" && mine.styles[one.id] !== undefined,
    never: NEVER[one.id] ?? null,
  }));
}

const asKind = ({ id, name, colour, icon, look }: { id: string } & KindStyle) => ({
  id,
  name,
  colour: asColour(colour),
  icon: asIcon(icon),
  look,
});

/** The rules that sort lines for a person: their own first, then the fleet's. */
export const rulesOf = (fleet: KindLooks, mine: KindLooks): KindLooks["rules"] => [
  ...mine.rules,
  ...fleet.rules,
];

/**
 * Whether a rule of somebody's own can say which kind `read` is of. It can't for a line a player wrote, for one
 * that fits a form the preset declares as a whole, or for a warning.
 */
export const canSort = ({ writer, rule }: Read): boolean =>
  writer === "nobody" && rule?.how !== "whole" && rule?.stays !== true;

/** Why `read`'s kind can't be changed; null where it can. */
export function whyFixed(read: Read): string | null {
  if (read.writer === "bot") {
    return "The bot sent this line itself.";
  }
  if (read.writer !== "nobody") {
    return "A player wrote this line. It stays a player's line, whatever its text says.";
  }
  if (read.rule?.stays === true) {
    return "This is a warning. It stays one.";
  }
  if (read.rule?.how === "whole") {
    return "This line looks exactly like the server's own message. It stays what it is.";
  }
  return null;
}

/** The kind `read` is of, by its id; null for the bot's own lines and for what nothing sorts. */
export function kindIdOf(read: Read, rules: KindLooks["rules"]): string | null {
  if (read.writer === "bot") {
    return null;
  }
  if (read.kind === "whisper") {
    return "private";
  }
  if (read.writer !== "nobody") {
    // D5-5: a line known to be a player's is never a payment, a sale or an answer.
    return read.gives?.id ?? "players";
  }
  if (!canSort(read)) {
    return read.gives?.id ?? null;
  }
  const own = rules.find(({ pattern }) => fits("start", pattern, read.text));
  return own?.kind ?? read.gives?.id ?? null;
}

/**
 * D5-17: a filled chip means the line looks exactly like the server's own message; an outlined one, that a
 * player could have written it.
 */
export const isFilled = ({ writer, rule, gives }: Read): boolean =>
  writer === "nobody" && rule?.how === "whole" && gives !== null;

export const FILLED_MEANS = "This line looks exactly like the server's own message.";
export const OUTLINED_MEANS = "A player could have written this line.";

/** How lines like `text` begin, as a rule and in words. */
export function startFor(text: string): { pattern: string; words: string } {
  const pattern = startOf(text);
  return { pattern, words: inWords(pattern) };
}

/** A new id for a kind or a rule of `whose`. */
export const newId = (whose: string, taken: readonly { id: string }[]): string => {
  let at = taken.length + 1;
  while (taken.some(({ id }) => id === `${whose}-${at}`)) {
    at += 1;
  }
  return `${whose}-${at}`;
};
