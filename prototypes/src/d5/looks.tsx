// How a line of chat looks, by its class: a colour out of the look's tokens, how much it stands out, a mark
// and a badge. What's built in, a line that was said to the bot, has a look of its own over any class's.
import {
  BellIcon,
  CoinsIcon,
  GavelIcon,
  GiftIcon,
  type LucideIcon,
  MegaphoneIcon,
  MessageCircleIcon,
  ReplyIcon,
  ShoppingCartIcon,
  StarIcon,
  TriangleAlertIcon,
  UsersIcon,
  WrenchIcon,
} from "lucide-react";
import type { CSSProperties } from "react";
import type { ChatSwitches } from "../frame/chat";
import { cx } from "../shared/ui";
import type {
  ChatClass,
  ClassColour,
  ClassStyle,
  IconId,
  Read,
  Weight,
} from "../shared/world/chatRules";

export const ICONS: Readonly<Record<IconId, { Icon: LucideIcon; name: string }>> = {
  reply: { Icon: ReplyIcon, name: "Arrow back" },
  coins: { Icon: CoinsIcon, name: "Coins" },
  cart: { Icon: ShoppingCartIcon, name: "Cart" },
  gavel: { Icon: GavelIcon, name: "Gavel" },
  megaphone: { Icon: MegaphoneIcon, name: "Megaphone" },
  gift: { Icon: GiftIcon, name: "Gift" },
  users: { Icon: UsersIcon, name: "People" },
  chat: { Icon: MessageCircleIcon, name: "Speech bubble" },
  bell: { Icon: BellIcon, name: "Bell" },
  star: { Icon: StarIcon, name: "Star" },
  wrench: { Icon: WrenchIcon, name: "Wrench" },
  alert: { Icon: TriangleAlertIcon, name: "Warning" },
};

export const COLOUR_NAMES: Readonly<Record<ClassColour, string>> = {
  1: "Blue",
  2: "Pink",
  3: "Green",
  4: "Orange",
  5: "Purple",
  6: "Olive",
  7: "Red",
  8: "Grey",
};

/** A look as it's drawn. `accent`: the app's own colour, which no class can have. */
export interface LineLook extends Omit<ClassStyle, "colour"> {
  colour: ClassColour | "accent" | null;
}

/** A line nobody has a class for. */
const PLAIN: LineLook = { colour: null, weight: "plain", icon: null, badge: "" };
/** Built in on every server: it was said to the bot, or names it. */
const TO_BOT: LineLook = { colour: "accent", weight: "marked", icon: "chat", badge: "To the bot" };

/** What the tuning panel lets a class have. */
export type Allowed = Pick<ChatSwitches, "palette" | "highlight">;
export const ALL_ALLOWED: Allowed = { palette: "8", highlight: "on" };

/** `style` with what the palette has: a colour it lacks is the one before it began again. */
export function allowedLook(style: LineLook, { palette, highlight }: Allowed): LineLook {
  const { colour, weight } = style;
  return {
    ...style,
    colour:
      typeof colour === "number" ? ((((colour - 1) % Number(palette)) + 1) as ClassColour) : colour,
    weight: weight === "marked" && highlight === "off" ? "plain" : weight,
  };
}

/** How `read` looks. */
export function lookOf(read: Pick<Read, "toBot" | "gives" | "origin">, allowed: Allowed): LineLook {
  // A class of the server's says more about its line than that the bot is named in it: that's one mark more.
  return read.toBot !== null && (read.gives === null || read.origin === "player")
    ? TO_BOT
    : allowedLook(read.gives?.style ?? PLAIN, allowed);
}

/** Puts a look's colour into the CSS variable everything of it is drawn with. */
export const inColour = (colour: LineLook["colour"]): CSSProperties =>
  ({
    "--line":
      colour === null
        ? "var(--console-muted)"
        : colour === "accent"
          ? "var(--primary)"
          : `var(--tile-${colour})`,
  }) as CSSProperties;

/** The same on a card or a sheet, where what has no colour is grey. */
export const onPage = (colour: LineLook["colour"]): CSSProperties =>
  colour === null ? ({ "--line": "var(--muted-foreground)" } as CSSProperties) : inColour(colour);

/** What a line that stands out has under it. */
export const groundOf = (weight: Weight): string =>
  weight === "marked" ? "bg-[color-mix(in_oklab,var(--line)_14%,transparent)]" : "";

export function Mark({ icon, className }: { icon: IconId | null; className?: string }) {
  if (icon === null) {
    return null;
  }
  const { Icon } = ICONS[icon];
  return <Icon aria-hidden className={cx("size-3.5 text-(--line)", className)} />;
}

/** A class by its mark and its name, where classes are listed or chosen. */
export function ClassMark({ one, allowed }: { one: ChatClass; allowed: Allowed }) {
  const { colour, icon } = allowedLook(one.style, allowed);
  return (
    <span className="inline-flex min-w-0 items-center gap-1.5">
      <span
        aria-hidden="true"
        style={onPage(colour)}
        className="inline-flex size-5 shrink-0 items-center justify-center rounded-sm bg-[color-mix(in_oklab,var(--line)_14%,transparent)]"
      >
        {icon === null ? (
          <span className="size-2 rounded-full bg-(--line)" />
        ) : (
          <Mark icon={icon} />
        )}
      </span>
      <span className="min-w-0 break-words">{one.name}</span>
    </span>
  );
}

/** The badge at a line's end. */
export function LineBadge({ look }: { look: LineLook }) {
  return look.badge === "" ? null : (
    <span
      data-name="line-badge"
      className="inline-flex h-4.5 shrink-0 items-center rounded-sm border border-(--line) px-1 font-sans text-mark whitespace-nowrap text-(--line)"
    >
      {look.badge}
    </span>
  );
}
