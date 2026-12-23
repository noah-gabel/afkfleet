// The order of the bots, in the column and on the overview: who needs their person stands first. It changes
// by itself only while the person is elsewhere. With the pointer or the keyboard's focus on one of the two,
// everything there stays where it is, and one small line offers the new order (D2-8): no motion may change
// what's under a press.
import { ArrowUpToLineIcon, TriangleAlertIcon } from "lucide-react";
import {
  createContext,
  type FocusEvent,
  type PointerEvent,
  type ReactNode,
  useContext,
  useEffect,
  useMemo,
  useState,
} from "react";
import { useTip } from "../frame/window";
import { openProblem } from "./bot/Problem";
import { plural } from "./format";
import { cx } from "./ui";
import type { Bot, World } from "./world/types";
import { useWorld } from "./world/world";

/** The two places that show the bots in this order. */
type Spot = "column" | "overview";

interface Order {
  /** Who stands first: who needed their person when the order last changed. */
  first: ReadonlySet<string>;
  /** How many need their person now. */
  needy: number;
  /** Who needs their person since then, and stands further down for now. */
  since: readonly string[];
  /** Where the person is, if it's one of the two. */
  at: Spot | null;
  setAt: (change: (at: Spot | null) => Spot | null) => void;
  /** Takes the new order. */
  take: () => void;
}

const OrderContext = createContext<Order>({
  first: new Set(),
  needy: 0,
  since: [],
  at: null,
  setAt: () => {},
  take: () => {},
});

const needyOf = (world: World): string =>
  world.bots
    .filter((bot) => openProblem(bot, world) !== null)
    .map((bot) => bot.name)
    .join(" ");

/** Holds the order of the bots for the column and the overview inside it. */
export function OrderProvider({ children }: { children: ReactNode }) {
  const { world } = useWorld();
  const needy = needyOf(world);
  const [held, setHeld] = useState(needy);
  const [at, setAt] = useState<Spot | null>(null);
  if (at === null && held !== needy) {
    setHeld(needy);
  }
  const order = useMemo<Order>(() => {
    const first = new Set(held.split(" "));
    const names = needy.split(" ").filter((name) => name !== "");
    return {
      first,
      needy: names.length,
      since: names.filter((name) => !first.has(name)),
      at,
      setAt,
      take: () => setHeld(needy),
    };
  }, [held, needy, at]);
  return <OrderContext value={order}>{children}</OrderContext>;
}

/** `bots` in the order they stand in now, and who needs their person since it was made. */
export function useOrder(bots: readonly Bot[]) {
  const { first, since } = useContext(OrderContext);
  const isFirst = (bot: Bot) => first.has(bot.name);
  return {
    sorted: bots.toSorted((one, other) => Number(isFirst(other)) - Number(isFirst(one))),
    since,
    /** Whether `bot` stands with those that need their person, also when it no longer does. */
    isFirst,
  };
}

/** What tells that the person is on `spot`: with the pointer, or with the focus of the keyboard. */
export function useStillness(spot: Spot) {
  const { setAt } = useContext(OrderContext);
  const [pointer, setPointer] = useState(false);
  const [focus, setFocus] = useState(false);
  const isHere = pointer || focus;
  useEffect(() => {
    setAt((at) => (isHere ? spot : at === spot ? null : at));
    return () => setAt((at) => (at === spot ? null : at));
  }, [isHere, setAt, spot]);
  return {
    onPointerEnter: (event: PointerEvent) => setPointer(event.pointerType !== "touch"),
    onPointerLeave: () => setPointer(false),
    // A click focuses a button too, and that focus stays when the pointer is long gone.
    onFocus: ({ target }: FocusEvent) => setFocus(target.matches(":focus-visible")),
    onBlur: ({ currentTarget, relatedTarget }: FocusEvent) => {
      if (!(relatedTarget instanceof Node && currentTarget.contains(relatedTarget))) {
        setFocus(false);
      }
    },
  };
}

/** The mark of a bot that needs its person, on a corner of its head. */
export function NeedsYou({ className }: { className?: string }) {
  return (
    <span
      data-name="needs-you"
      className={cx(
        "absolute -top-1 -right-1 inline-flex size-4 items-center justify-center rounded-full bg-background",
        className,
      )}
    >
      <TriangleAlertIcon aria-hidden className="size-3 text-warning" />
    </span>
  );
}

/** Whether the new order is offered on `spot` now. */
export function useOffered(spot: Spot): boolean {
  const { since, at } = useContext(OrderContext);
  return at === spot && since.length > 0;
}

/** The line that offers the new order, where the person is; nothing while there's none. */
export function OrderOffer({
  spot,
  open = true,
  className,
}: {
  spot: Spot;
  /** Whether there's room for its words; without, its tip says them. */
  open?: boolean;
  className?: string;
}) {
  const { needy, take } = useContext(OrderContext);
  const tip = useTip();
  if (!useOffered(spot)) {
    return null;
  }
  const words = `${plural(needy, "bot needs", "bots need")} you: show ${
    needy === 1 ? "it" : "them"
  } first`;
  return (
    <button
      type="button"
      data-name="order-offer"
      aria-label={words}
      onClick={({ currentTarget }) => {
        const around = currentTarget.closest(`[data-name="${spot}"]`);
        take();
        // The line is gone then: the keyboard goes on from the first bot.
        requestAnimationFrame(() => {
          if (document.activeElement === document.body) {
            around
              ?.querySelector<HTMLElement>('[data-name="bot-row"], [data-name="bot-card"] button')
              ?.focus({ preventScroll: true });
          }
        });
      }}
      className={cx(
        "flex items-center gap-1.5 rounded-lg text-left tone-warning tone-word underline-offset-4 hover:underline",
        className,
      )}
      {...(open ? {} : tip(words))}
    >
      <ArrowUpToLineIcon aria-hidden className="size-4 shrink-0 text-warning" />
      {open ? <span>{words}</span> : null}
    </button>
  );
}
