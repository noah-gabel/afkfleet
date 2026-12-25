// afkfleet and the person's Minecraft finding each other (D6): the picture over the test and over the first
// "Play as". It stays while the words under it change. afkfleet's line reaches out and waits, and nothing
// moves while it waits; the game's own line comes to meet it, both ends give a little, and it's done. If
// nobody came, afkfleet's line goes back. The words say all of it too.
import { CheckIcon } from "lucide-react";
import { type RefObject, useLayoutEffect, useRef } from "react";
import { Logo } from "../shared/Brand";
import { BotHead } from "../shared/icons";
import { arrive } from "../shared/motion/acts";
import { drive } from "../shared/motion/engine";
import { FOREVER, mannerOf } from "../shared/motion/styles";
import { cx } from "../shared/ui";
import { type GameRun, gameNameOf, isAwaited } from "../shared/world/setup";
import { useWorld } from "../shared/world/world";

type Meets = "apart" | "reaches" | "waits" | "met";

const meetsOf = (game: GameRun | null): Meets =>
  game === null
    ? "apart"
    : isAwaited(game)
      ? game.state === "starting"
        ? "reaches"
        : "waits"
      : game.state === "works" || game.state === "playing"
        ? "met"
        : "apart";

/** How far afkfleet's line goes to the middle. */
const REACHES: Readonly<Record<Meets, number>> = { apart: 0, reaches: 0.35, waits: 1, met: 1 };
/** When, after the game's line set off, the two ends give, and when the tick stands, in ms. */
const ENDS_GIVE = 200;
const TICK_COMES = 260;
/** The ends' push towards each other, in pixels a millisecond. */
const PUSH = 0.16;

export function Connection({ game }: { game: GameRun | null }) {
  const { world } = useWorld();
  const meets = meetsOf(game);
  const ours = useRef<HTMLSpanElement>(null);
  const theirs = useRef<HTMLSpanElement>(null);
  const app = useRef<HTMLSpanElement>(null);
  const minecraft = useRef<HTMLSpanElement>(null);
  const tick = useRef<HTMLSpanElement>(null);
  /** How it stood last; null before it was ever seen. */
  const was = useRef<Meets | null>(null);
  useLayoutEffect(() => {
    const before = was.current;
    was.current = meets;
    const line = (bar: RefObject<HTMLElement | null>, to: number, from: number) => {
      if (bar.current === null) {
        return;
      }
      const manner = mannerOf(bar.current);
      // Opened as it is, or with less motion, it stands there. A line doesn't swing past its end.
      const isStill = before === null || manner.reduced;
      const goal = { to, spring: manner.spring("go", isStill ? 1 : 3, FOREVER) };
      drive(bar.current, { scaleX: isStill ? { ...goal, from: to } : { ...goal, from } });
    };
    line(ours, REACHES[meets], REACHES[before ?? meets]);
    line(theirs, meets === "met" ? 1 : 0, before === "met" ? 1 : 0);
    if (meets !== "met" || before === null || before === "met") {
      return;
    }
    for (const [end, way] of [
      [app.current, 1],
      [minecraft.current, -1],
    ] as const) {
      const manner = end === null ? null : mannerOf(end);
      if (end !== null && manner !== null && !manner.reduced) {
        drive(end, {
          x: { push: way * PUSH, spring: manner.spring("go", 2), wait: manner.beat(ENDS_GIVE) },
        });
      }
    }
    if (tick.current !== null) {
      arrive(tick.current, { what: "pip", wait: TICK_COMES });
    }
  }, [meets]);
  const isMet = meets === "met";
  return (
    <div
      data-name="connection"
      data-meets={meets}
      aria-hidden="true"
      className="flex items-start gap-3 surface-quiet px-4 py-3 text-note"
    >
      <span className="flex w-20 flex-col items-center gap-1.5">
        <span ref={app} data-motion="connection-app" className="inline-flex size-9">
          <Logo size={36} />
        </span>
        afkfleet
      </span>
      <span className="relative mt-4 flex h-1 flex-1">
        <span className="flex-1 overflow-hidden rounded-l-full bg-input">
          <span
            ref={ours}
            data-motion="connection-out"
            className="block h-full origin-left bg-primary"
          />
        </span>
        <span className="flex-1 overflow-hidden rounded-r-full bg-input">
          <span
            ref={theirs}
            data-motion="connection-in"
            className="block h-full origin-right bg-primary"
          />
        </span>
        {isMet ? (
          <span className="absolute -inset-y-3 left-1/2 flex -translate-x-1/2 items-center">
            <span
              ref={tick}
              data-motion="connection-done"
              className="inline-flex size-6 items-center justify-center rounded-full bg-primary text-primary-foreground"
            >
              <CheckIcon className="size-4" />
            </span>
          </span>
        ) : null}
      </span>
      <span className="flex w-20 flex-col items-center gap-1.5 whitespace-nowrap">
        <span
          ref={minecraft}
          data-motion="connection-minecraft"
          className={cx("inline-flex size-9 motion-fade", isMet ? null : "opacity-40")}
        >
          <BotHead name={gameNameOf(world)} className="size-9 rounded-md" />
        </span>
        Your Minecraft
      </span>
    </div>
  );
}
