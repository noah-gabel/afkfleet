// How a line of chat looks, by its kind: a colour out of the look's tokens, how much it stands out and a mark.
import {
  ArchiveIcon,
  BellIcon,
  CoinsIcon,
  DoorOpenIcon,
  GavelIcon,
  GiftIcon,
  type LucideIcon,
  MegaphoneIcon,
  MessageCircleIcon,
  ReplyIcon,
  SendIcon,
  ShoppingCartIcon,
  StarIcon,
  TriangleAlertIcon,
  UserIcon,
  UsersIcon,
  WrenchIcon,
} from "lucide-react";
import type { CSSProperties } from "react";
import { useTip } from "../frame/window";
import { cx } from "../shared/ui";
import type { ClassColour, ClassStyle, IconId, Read, Weight } from "../shared/world/chatRules";

export const ICONS: Readonly<Record<IconId, { Icon: LucideIcon; name: string }>> = {
  reply: { Icon: ReplyIcon, name: "Arrow back" },
  coins: { Icon: CoinsIcon, name: "Coins" },
  cart: { Icon: ShoppingCartIcon, name: "Cart" },
  gavel: { Icon: GavelIcon, name: "Gavel" },
  megaphone: { Icon: MegaphoneIcon, name: "Megaphone" },
  gift: { Icon: GiftIcon, name: "Gift" },
  users: { Icon: UsersIcon, name: "People" },
  chat: { Icon: MessageCircleIcon, name: "Speech bubble" },
  away: { Icon: ArchiveIcon, name: "Box" },
  bell: { Icon: BellIcon, name: "Bell" },
  star: { Icon: StarIcon, name: "Star" },
  wrench: { Icon: WrenchIcon, name: "Wrench" },
  alert: { Icon: TriangleAlertIcon, name: "Warning" },
  send: { Icon: SendIcon, name: "Paper plane" },
  user: { Icon: UserIcon, name: "Person" },
  door: { Icon: DoorOpenIcon, name: "Door" },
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
  9: "Teal",
  10: "Gold",
  11: "Indigo",
  12: "Magenta",
};

/** A look as it's drawn. */
export interface LineLook extends Omit<ClassStyle, "colour"> {
  colour: ClassColour | null;
}

/** What a line's mark means, for its tip; null where it has none. */
export function meansOf({ toBot, gives }: Pick<Read, "toBot" | "gives">): string | null {
  return toBot === "whisper"
    ? "Said to the bot in private"
    : toBot === "names"
      ? "It names the bot"
      : gives === null
        ? null
        : gives.meaning === "payment"
          ? "Read from the text. The balance above is what counts."
          : gives.name;
}

/** Puts a look's colour into the CSS variable everything of it is drawn with. */
export const inColour = (colour: LineLook["colour"]): CSSProperties =>
  ({
    "--line": colour === null ? "var(--console-muted)" : `var(--tile-${colour})`,
  }) as CSSProperties;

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

/** The badge at a line's end. `means`: its tip. */
export function LineBadge({ look, means }: { look: LineLook; means: string | null }) {
  const tip = useTip();
  return look.badge === "" ? null : (
    <span
      data-name="line-badge"
      {...(means === null ? {} : tip(means, "top"))}
      className="inline-flex h-4.5 shrink-0 items-center rounded-sm border border-(--line) px-1 font-sans text-mark whitespace-nowrap text-(--line)"
    >
      {look.badge}
    </span>
  );
}
