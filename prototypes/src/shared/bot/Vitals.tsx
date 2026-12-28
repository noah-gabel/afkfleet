// Health and hunger: two rows of ten with the numbers beside them. The shapes are ours, squares for
// health and circles for hunger, so the rows differ without their colours; the user's own file shows the
// game's hearts and food, laid as the game lays them. Each of the ten is two halves over an empty one,
// and every half comes and goes by itself, one after the other.
import { useLayoutEffect, useRef } from "react";
import { usePageSwitches } from "../../frame/page";
import { arrive, leaveBehind } from "../motion/acts";
import { drive } from "../motion/engine";
import { mannerOf } from "../motion/styles";
import { Pixels, useTextures, VITALS } from "../pictures/Pixels";
import { cx } from "../ui";
import { bodyOf } from "../world/facts";
import type { Bot } from "../world/types";
import { useWorld } from "../world/world";
import { isOnline } from "./state";

const PLACES = Array.from({ length: 10 }, (_, index) => index);
type Kind = "health" | "hunger";
/** An empty one, its first half, or what makes it a whole one. */
type Part = "empty" | "half" | "rest";

const NAMES: Record<Kind, string> = { health: "Health", hunger: "Hunger" };
const FILLS: Record<Kind, string> = { health: "fill-vital-health", hunger: "fill-vital-hunger" };
const PATHS: Record<Kind, Record<Exclude<Part, "empty">, string>> = {
  health: {
    half: "M5 0.5H2.5A2 2 0 0 0 0.5 2.5V7.5A2 2 0 0 0 2.5 9.5H5Z",
    rest: "M5 0.5H7.5A2 2 0 0 1 9.5 2.5V7.5A2 2 0 0 1 7.5 9.5H5Z",
  },
  hunger: {
    half: "M5 0.5A4.5 4.5 0 0 0 5 9.5Z",
    rest: "M5 0.5A4.5 4.5 0 0 1 5 9.5Z",
  },
};

function Drawn({ kind, part }: { kind: Kind; part: Part }) {
  return (
    <svg viewBox="0 0 10 10" aria-hidden="true" className="size-full">
      {part !== "empty" ? (
        <path d={PATHS[kind][part]} className={FILLS[kind]} />
      ) : kind === "health" ? (
        <rect x="0.5" y="0.5" width="9" height="9" rx="2" className="fill-muted stroke-input" />
      ) : (
        <circle cx="5" cy="5" r="4.5" className="fill-muted stroke-input" />
      )}
    </svg>
  );
}

function Textured({ kind, part }: { kind: Kind; part: Part }) {
  const names = kind === "health" ? VITALS.heart : VITALS.hunger;
  // The full heart begins with the half one, pixel by pixel: only what's beside it is laid on. The full
  // piece of food is another picture than the half one, so it's laid over all of it.
  return part === "rest" ? (
    <Pixels
      name={names.full}
      side={9}
      className={kind === "health" ? "[clip-path:inset(0_0_0_calc(var(--pixel)*5))]" : undefined}
    />
  ) : (
    <Pixels name={part === "empty" ? names.empty : names.half} side={9} />
  );
}

function Picture(props: { kind: Kind; part: Part }) {
  return useTextures() ? <Textured {...props} /> : <Drawn {...props} />;
}

/** The halves follow each other this closely, but all of them within this time. */
const ONE_BY_ONE = 26;
const ALL_WITHIN = 130;

/** One half: it comes when it's filled and is seen going when it's lost. */
function Half({
  kind,
  part,
  at,
  hidden,
  waitFor,
}: {
  kind: Kind;
  part: "half" | "rest";
  /** Which half of the twenty it is, from 1. */
  at: number;
  /** Covered by the whole one. */
  hidden: boolean;
  waitFor: (at: number) => number;
}) {
  const half = useRef<HTMLSpanElement>(null);
  const wait = useRef(waitFor);
  wait.current = waitFor;
  useLayoutEffect(() => {
    const element = half.current;
    const pip = element?.parentElement;
    if (element === null || pip == null) {
      return;
    }
    // What's there when the row comes on the page is simply there.
    if (pip.parentElement?.dataset.shown !== undefined) {
      arrive(element, { key: part, what: "pip", wait: wait.current(at) });
    }
    return () =>
      leaveBehind(element, {
        key: part,
        what: "pip",
        wait: wait.current(at),
        way: { x: 0, y: 9 },
      });
  }, [part, at]);
  return (
    <span ref={half} className={cx("absolute inset-0", hidden && "invisible")}>
      <Picture kind={kind} part={part} />
    </span>
  );
}

function Pips({ kind, value, faded }: { kind: Kind; value: number; faded: boolean }) {
  const row = useRef<HTMLSpanElement>(null);
  const change = useRef({ from: value, to: value });
  if (change.current.to !== value) {
    change.current = { from: change.current.to, to: value };
  }
  // Healing fills from the first empty half on, damage takes from the last full one back.
  const waitFor = (at: number) => {
    const { from, to } = change.current;
    const nth = to > from ? at - from - 1 : from - at;
    const step = Math.min(ONE_BY_ONE, ALL_WITHIN / Math.max(1, Math.abs(to - from)));
    return Math.max(0, nth) * step;
  };
  useLayoutEffect(() => {
    const element = row.current;
    if (element === null) {
      return;
    }
    element.dataset.shown = "";
    const { from } = change.current;
    const manner = mannerOf(element);
    if (from - value > 1 && manner.id === "2" && !manner.reduced) {
      // A hit gives the whole row a small push, and it comes to rest.
      drive(element, { y: { spring: manner.spring("room"), push: 0.12 / manner.beat(1) } });
    }
  }, [value]);
  const textured = useTextures();
  const backwards = textured && kind === "hunger";
  return (
    <span
      ref={row}
      aria-hidden="true"
      className={cx(
        "flex",
        // The game's lie one of their pixels over each other, and the food fills from the right.
        textured ? "pr-(--pixel)" : "gap-0.5",
        backwards && "flex-row-reverse pr-0 pl-(--pixel)",
        faded && "opacity-50",
      )}
    >
      {PLACES.map((place) => {
        const left = value - place * 2;
        return (
          <span
            key={place}
            className={cx(
              "relative block",
              textured ? "h-[calc(var(--pixel)*9)] w-[calc(var(--pixel)*8)]" : "size-2.5",
              backwards && "[direction:rtl]",
            )}
          >
            <span className="absolute inset-0">
              <Picture kind={kind} part="empty" />
            </span>
            {left >= 1 ? (
              <Half
                kind={kind}
                part="half"
                at={place * 2 + 1}
                hidden={textured && kind === "hunger" && left >= 2}
                waitFor={waitFor}
              />
            ) : null}
            {left >= 2 ? (
              <Half kind={kind} part="rest" at={place * 2 + 2} hidden={false} waitFor={waitFor} />
            ) : null}
          </span>
        );
      })}
    </span>
  );
}

/** How many of the twenty halves `value` fills; one that's alive has at least one. */
const halvesOf = (value: number | null, most: number): number =>
  value === null || value <= 0 ? 0 : Math.max(1, Math.round((value / most) * 20));

/** One of the two rows, with its number. */
export function VitalRow({
  kind,
  value,
  most = 20,
  short = false,
  faded = false,
  nameless = false,
}: {
  kind: Kind;
  /** Null while it isn't known, which is never a zero. */
  value: number | null;
  /** What it's counted against: always ten of them, each worth more where a server raised it. */
  most?: number;
  short?: boolean;
  faded?: boolean;
  nameless?: boolean;
}) {
  return (
    <div data-name={kind} className="flex items-center gap-2">
      <span className={nameless ? "sr-only" : "w-14 shrink-0 text-note text-muted-foreground"}>
        {NAMES[kind]}
      </span>
      <Pips kind={kind} value={halvesOf(value, most)} faded={faded} />
      {value === null ? (
        <span data-name="not-known" className="text-note whitespace-nowrap text-muted-foreground">
          not known
        </span>
      ) : (
        <span className="font-mono text-xs whitespace-nowrap">
          {value}
          <span className={short ? "sr-only" : "text-muted-foreground"}> of {most}</span>
        </span>
      )}
    </div>
  );
}

/**
 * `bot`'s health and hunger; `short` leaves out what they're counted of, and `nameless` their names,
 * which are still said. A bot that isn't online shows them faded: they're the last known. One that never
 * was has none.
 */
export function Vitals({
  bot,
  short = false,
  nameless = false,
}: {
  bot: Bot;
  short?: boolean;
  nameless?: boolean;
}) {
  const { world } = useWorld();
  const keeps = usePageSwitches()?.stopped === "last";
  const { health, hunger, most, isOld } = bodyOf(world, bot, keeps);
  const faded = !isOnline(bot) || isOld;
  return (
    <div data-name="vitals" className="flex flex-col gap-1">
      <VitalRow
        kind="health"
        value={health}
        most={most}
        short={short}
        faded={faded}
        nameless={nameless}
      />
      <VitalRow kind="hunger" value={hunger} short={short} faded={faded} nameless={nameless} />
    </div>
  );
}
