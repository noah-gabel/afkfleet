// Option E's rail (D6): four stages and not a list of steps: joining, your account, this PC, ready. The pages
// inside a stage are only counted, and quietly: the line under its mark fills with them. The one stage that
// can be left has its way out at the rail's foot. In a window too narrow for a rail the same stands in one
// line over the page.
import { CheckIcon } from "lucide-react";
import { createContext, type ReactNode, useContext, useLayoutEffect, useRef } from "react";
import { arrive } from "../shared/motion/acts";
import { drive } from "../shared/motion/engine";
import { FOREVER, mannerOf } from "../shared/motion/styles";
import { cx } from "../shared/ui";
import { useWorld } from "../shared/world/world";

export type StageId = "joining" | "account" | "this-pc" | "ready";

const TITLES: Readonly<Record<StageId, string>> = {
  joining: "Joining",
  account: "Your account",
  "this-pc": "This PC",
  ready: "Ready",
};

/**
 * What one page of the guide leaves to the next, which is put on the page anew: how far each stage's line was,
 * so it goes on from there, and where the card stood, which the app's window grows out of.
 */
export interface Passage {
  fills: Partial<Record<StageId, number>>;
  card: DOMRect | null;
}
export const PassageContext = createContext<Passage | null>(null);

/** Where one is: the stage, and the page in it. */
interface Here {
  stage: StageId;
  page: number;
  of: number;
}

/** This guide's stages: whoever has read how the account is handled doesn't get it again on another PC. */
function useStages(): readonly StageId[] {
  const { world } = useWorld();
  return world.setup?.guide.pages.includes("account") === false
    ? ["joining", "this-pc", "ready"]
    : ["joining", "account", "this-pc", "ready"];
}

/** What stands under a stage's title. */
function useNotes() {
  const { world } = useWorld();
  const later = world.setup?.guide.later ?? [];
  return (stage: StageId, { stage: at, page, of }: Here, isDone: boolean): string | null =>
    stage === at
      ? of > 1
        ? `${page} of ${of}`
        : null
      : isDone && stage === "this-pc" && later.length > 0
        ? later.length > 1
          ? "Later"
          : "One for later"
        : null;
}

export function Stages({ brand, leave, ...here }: Here & { brand: ReactNode; leave?: ReactNode }) {
  const stages = useStages();
  const noteOf = useNotes();
  const index = stages.indexOf(here.stage);
  return (
    <nav
      aria-label="The setup's stages"
      data-name="guide-rail"
      className="hidden w-48 shrink-0 flex-col gap-6 pt-5 @min-[40rem]/page:flex"
    >
      {brand}
      <ol className="flex flex-col">
        {stages.map((stage, nth) => {
          const isDone = nth < index;
          const note = noteOf(stage, here, isDone);
          return (
            <li
              key={stage}
              data-name="guide-stage"
              data-stage-id={stage}
              aria-current={nth === index ? "step" : undefined}
              className="group/stage relative flex h-16 gap-2.5 text-muted-foreground aria-[current=step]:text-foreground"
            >
              <Mark stage={stage} is={isDone ? "done" : nth === index ? "now" : "next"} />
              <span className="flex flex-col">
                <span className="leading-5 group-aria-[current=step]/stage:font-semibold">
                  {TITLES[stage]}
                  {isDone ? <span className="sr-only">, done</span> : null}
                </span>
                {note === null ? null : (
                  <span data-name="stage-note" className="text-note text-muted-foreground">
                    {note}
                  </span>
                )}
              </span>
              {nth === stages.length - 1 ? null : (
                <Line
                  stage={stage}
                  fill={isDone ? 1 : nth === index ? (here.page - 1) / here.of : 0}
                />
              )}
            </li>
          );
        })}
      </ol>
      {leave}
    </nav>
  );
}

/** The stage's mark. Its tick comes once the line under it is full. */
function Mark({ stage, is }: { stage: StageId; is: "done" | "now" | "next" }) {
  const passage = useContext(PassageContext);
  const box = useRef<HTMLSpanElement>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the line says it first, and is read before it's written
  useLayoutEffect(() => {
    if (box.current !== null && is === "done" && (passage?.fills[stage] ?? 1) < 1) {
      arrive(box.current, { what: "pip", wait: TICK_AFTER });
    }
  }, []);
  return (
    <span ref={box} data-motion="stage-done" className="inline-flex h-5">
      <StopMark is={is} />
    </span>
  );
}

/** The line fills first, then the mark over it gets its tick. */
const TICK_AFTER = 120;

/** From a stage's mark to the next one's, as full as the stage is far. */
function Line({ stage, fill }: { stage: StageId; fill: number }) {
  const passage = useContext(PassageContext);
  const bar = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    const element = bar.current;
    if (element === null) {
      return;
    }
    const manner = mannerOf(element);
    const before = manner.reduced ? fill : (passage?.fills[stage] ?? fill);
    if (passage !== null) {
      passage.fills[stage] = fill;
    }
    // A line is read by its length: it doesn't swing past it.
    const spring = manner.spring("room", 2, FOREVER);
    drive(element, { scaleY: { from: before, to: fill, spring } });
  }, [passage, stage, fill]);
  return (
    <span
      aria-hidden="true"
      className="absolute top-6 bottom-1 left-[9px] w-0.5 overflow-hidden rounded-full bg-muted"
    >
      <span ref={bar} data-motion="stage-line" className="block h-full origin-top bg-primary" />
    </span>
  );
}

/** The same in one line, where the window has no room for the rail. */
export function StageHere({ leave, ...here }: Here & { leave?: ReactNode }) {
  const note = useNotes()(here.stage, here, false);
  return (
    <div
      data-name="stage-here"
      className="flex min-h-7 items-center justify-between gap-3 text-note text-muted-foreground @min-[40rem]/page:hidden"
    >
      <span>
        {TITLES[here.stage]}
        {note === null ? null : `, ${note}`}
      </span>
      {leave}
    </div>
  );
}

/** Where a step is: a tick, a ring filled for the one that's open, or an empty ring. */
export function StopMark({ is }: { is: "done" | "now" | "next" | "later" }) {
  return (
    <span
      aria-hidden="true"
      className={cx(
        "inline-flex size-5 shrink-0 items-center justify-center rounded-full border",
        is === "done"
          ? "border-success text-success"
          : is === "now"
            ? "border-primary"
            : "border-input",
      )}
    >
      {is === "done" ? (
        <CheckIcon className="size-3" />
      ) : is === "now" ? (
        <span className="size-2 rounded-full bg-primary" />
      ) : null}
    </span>
  );
}
