// The motion lab: six moments as rows and the three styles as columns, each cell a small live stage made
// of the app's own parts, so the same moment can be watched in all three beside each other. A press on a
// cell that's still moving turns it around. The look, the tuning panel's speed and spring and its
// "Reduce motion" count here as they do in the app.
import { PlayIcon, Undo2Icon } from "lucide-react";
import { type ComponentType, useCallback, useEffect, useRef, useState } from "react";
import { DESIGNED_SLOT } from "../frame/AppWindow";
import type { LookId } from "../frame/looks";
import { inRange, moving, type Tuning, tuned } from "../frame/tuning";
import { type MovesId, STYLES } from "../shared/motion/styles";
import { Button, cx } from "../shared/ui";
import { HeartsStage } from "./HeartsStage";
import { ListStage } from "./ListStage";
import { PayStage } from "./PayStage";
import { SheetStage } from "./SheetStage";
import { MoveStage, PickUpStage } from "./SlotStages";
import type { StageProps } from "./stage";

const COLUMNS: readonly MovesId[] = ["1", "2", "3"];
const SLOW = 5;

interface Moment {
  /** What its cells are called: `lab-sheet-1` and so on. */
  id: string;
  title: string;
  says: string;
  Stage: ComponentType<StageProps>;
  /** How high its stages are. */
  height: string;
  /** How long it stays before it goes back, once it's there. */
  hold: number;
}
const MOMENTS: readonly Moment[] = [
  {
    id: "sheet",
    title: "A sheet opens and closes",
    says: "Out of its button and back into it.",
    Stage: SheetStage,
    height: "h-64",
    hold: 1_100,
  },
  {
    id: "pickup",
    title: "An item arrives in a slot",
    says: "The bot picked it up. Going back, it's sold.",
    Stage: PickUpStage,
    height: "h-40",
    hold: 1_000,
  },
  {
    id: "move",
    title: "An item moves between slots",
    says: "Or take one with the mouse and put it down elsewhere, also in full swing.",
    Stage: MoveStage,
    height: "h-40",
    hold: 1_000,
  },
  {
    id: "hearts",
    title: "Hearts and hunger change",
    says: "Three and a half hearts lost at once, then healed.",
    Stage: HeartsStage,
    height: "h-28",
    hold: 1_200,
  },
  {
    id: "pay",
    title: "“Pay out now” runs in its button",
    says: "Progress, result, and the button again. A press while it runs takes it back.",
    Stage: PayStage,
    height: "h-24",
    // It goes on by itself.
    hold: 3_400,
  },
  {
    id: "list",
    title: "A line is added, one is removed",
    says: "The others make room, and close up.",
    Stage: ListStage,
    height: "h-60",
    hold: 1_200,
  },
];

export function MotionLab({
  look,
  moves,
  tuning,
  slow,
  onSlow,
}: {
  look: LookId;
  moves: MovesId;
  tuning: Tuning;
  slow: number;
  onSlow: (slow: number) => void;
}) {
  return (
    <div data-slot={DESIGNED_SLOT} data-look={look} className="flex min-h-0 min-w-full flex-1">
      <main
        data-slot="app-window"
        data-name="motion-lab"
        {...tuned(look, moves, tuning, slow)}
        data-density="roomy"
        className="@container/app relative flex-1 overflow-auto bg-background p-6 text-sm text-foreground"
      >
        <div className="mx-auto flex max-w-[90rem] min-w-[60rem] flex-col gap-6">
          <header className="flex flex-wrap items-end justify-between gap-x-6 gap-y-2">
            <div>
              <h1 className="type-title">Motion lab</h1>
              <p className="text-muted-foreground">
                The same moment in three styles. Press a moving cell again and it turns around.
              </p>
            </div>
            <label className="flex items-center gap-2">
              <input
                type="checkbox"
                checked={slow !== 1}
                onChange={(event) => onSlow(event.target.checked ? SLOW : 1)}
                className="size-4 accent-primary"
              />
              Everything slow, 5×
            </label>
          </header>
          <div className="grid grid-cols-3 gap-4">
            {COLUMNS.map((style) => (
              <div key={style} data-name={`lab-style-${style}`}>
                <h2 className="type-section">
                  {style} · {STYLES[style].name}
                </h2>
                <p className="text-note text-muted-foreground">{STYLES[style].about}</p>
              </div>
            ))}
          </div>
          {MOMENTS.map((moment) => (
            <Row
              key={moment.id}
              moment={moment}
              look={look}
              moves={moves}
              tuning={tuning}
              slow={slow}
            />
          ))}
        </div>
      </main>
    </div>
  );
}

type There = Record<MovesId, boolean>;
const NOWHERE: There = { "1": false, "2": false, "3": false };

function Row({
  moment,
  look,
  moves,
  tuning,
  slow: allSlow,
}: {
  moment: Moment;
  look: LookId;
  moves: MovesId;
  tuning: Tuning;
  slow: number;
}) {
  const { id, title, says, Stage, hold } = moment;
  const [there, setThere] = useState<There>(NOWHERE);
  const [loops, setLoops] = useState(false);
  const [rowSlow, setRowSlow] = useState(false);
  const slow = rowSlow ? SLOW : allSlow;
  // Its longest motion and then some, and the time it's looked at.
  const stay = (400 * tuning.speed + hold * 0.6) * slow + hold * 0.4;

  const set = useCallback((which: readonly MovesId[], to: boolean) => {
    setThere((now) => ({ ...now, ...Object.fromEntries(which.map((one) => [one, to])) }));
  }, []);
  /** What each does at a press: there, or back if it's there or on its way. */
  const press = (style: MovesId) => set([style], !there[style]);
  const pressAll = () => set(COLUMNS, !COLUMNS.some((style) => there[style]));

  // Each goes back by itself after a while.
  const timers = useRef(new Map<MovesId, number>());
  useEffect(() => {
    for (const style of COLUMNS) {
      const running = timers.current.get(style);
      if (there[style] && running === undefined) {
        timers.current.set(
          style,
          window.setTimeout(() => {
            timers.current.delete(style);
            set([style], false);
          }, stay),
        );
      } else if (!there[style] && running !== undefined) {
        window.clearTimeout(running);
        timers.current.delete(style);
      }
    }
  }, [there, set, stay]);
  useEffect(() => {
    const { current } = timers;
    return () => {
      for (const timer of current.values()) {
        window.clearTimeout(timer);
      }
      current.clear();
    };
  }, []);
  // Looping, all three set off together once all are back.
  const isIdle = COLUMNS.every((style) => !there[style]);
  useEffect(() => {
    if (!loops || !isIdle) {
      return;
    }
    const timer = window.setTimeout(() => set(COLUMNS, true), 700 * slow * tuning.speed);
    return () => window.clearTimeout(timer);
  }, [loops, isIdle, set, slow, tuning.speed]);

  return (
    <section data-name={`lab-row-${id}`} aria-label={title} className="flex flex-col gap-2">
      <div className="flex flex-wrap items-center gap-x-4 gap-y-1">
        <h2 className="type-section">{title}</h2>
        <p className="mr-auto text-note text-muted-foreground">{says}</p>
        <Tick label="Loop" on={loops} onChange={setLoops} />
        <Tick label="Slow, 5×" on={rowSlow} onChange={setRowSlow} />
        <Button size="sm" aria-label={`Play all three: ${title}`} onClick={pressAll}>
          <PlayIcon aria-hidden />
          Play
        </Button>
      </div>
      <div className="grid grid-cols-3 gap-4">
        {COLUMNS.map((style) => {
          // The panel's bounce is the open style's: what was added to that one is added to each.
          const bounce = inRange(
            "bounce",
            STYLES[style].bounce + tuning.bounce - STYLES[moves].bounce,
          );
          const name = `lab-${id}-${style}`;
          return (
            <div key={style} className="flex min-w-0 flex-col gap-1.5">
              <div
                data-name={name}
                data-stage={style}
                {...moving(look, style, { ...tuning, bounce }, slow)}
                className={cx(
                  "relative overflow-hidden rounded-xl border bg-background",
                  moment.height,
                )}
              >
                <Stage
                  name={name}
                  there={there[style]}
                  slow={slow}
                  onPress={() => press(style)}
                  onThere={(to) => set([style], to)}
                />
              </div>
              <div className="flex items-center justify-between gap-2">
                <span className="font-mono text-xs text-muted-foreground">{name}</span>
                <Button
                  variant="outline"
                  size="sm"
                  data-name={`${name}-play`}
                  aria-label={`Play ${name}`}
                  onClick={() => press(style)}
                >
                  {there[style] ? <Undo2Icon aria-hidden /> : <PlayIcon aria-hidden />}
                  <span className="w-9 text-left">{there[style] ? "Back" : "Play"}</span>
                </Button>
              </div>
            </div>
          );
        })}
      </div>
    </section>
  );
}

function Tick({
  label,
  on,
  onChange,
}: {
  label: string;
  on: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <label className={cx("flex items-center gap-1.5 text-note")}>
      <input
        type="checkbox"
        checked={on}
        onChange={(event) => onChange(event.target.checked)}
        className="size-3.5 accent-primary"
      />
      {label}
    </label>
  );
}
