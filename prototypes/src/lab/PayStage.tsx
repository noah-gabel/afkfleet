// The quick action's own button with a payout that isn't one: it runs, says what came of it, and is a
// button again. Pressed while it runs, it's taken back: that shows the motion turning around, and no
// button of the app does it.
import { type CSSProperties, useEffect, useRef, useState } from "react";
import { ActionButton } from "../shared/bot/QuickAction";
import { Moves } from "../shared/motion/Moves";
import { Button } from "../shared/ui";
import type { StageProps } from "./stage";

const STEP = 500;
const STEPS = 2;
/** How long the result stands, in steps. */
const STANDS = 3;

export function PayStage({ there, slow, onPress, onThere }: StageProps) {
  /** How many steps it has gone; null while it's a button. */
  const [step, setStep] = useState<number | null>(null);
  const finish = useRef(onThere);
  finish.current = onThere;
  useEffect(() => {
    if (!there) {
      setStep(null);
      return;
    }
    setStep(1);
    const timer = window.setInterval(() => {
      setStep((now) => (now === null ? null : now + 1));
    }, STEP * slow);
    return () => window.clearInterval(timer);
  }, [there, slow]);
  const isOver = step !== null && step > STEPS + STANDS;
  useEffect(() => {
    if (isOver) {
      finish.current(false);
    }
  }, [isOver]);
  const isDone = step !== null && step > STEPS;
  return (
    <div className="h-full" style={{ "--tick": `${STEP * slow}ms` } as CSSProperties}>
      <Moves className="flex h-full items-center justify-center gap-2 p-4">
        <ActionButton
          name="Pay out now"
          busy="Paying out…"
          progress={step === null || isDone ? null : step / STEPS}
          result={isDone ? "Paid 270,30M" : null}
          ofWhat="BerryBot"
          says="Press again to take it back"
          onPress={onPress}
        />
        <span data-key="balance" className="inline-flex">
          <Button variant="outline" onClick={onPress}>
            Check balance
          </Button>
        </span>
      </Moves>
    </div>
  );
}
