// A number that rolls to its new value where it stands: a balance, a counter. The curve and the time are
// the look's. A value that comes while it rolls is taken from where the number is seen.
import { useEffect, useRef, useState } from "react";
import { mannerOf } from "./play";

export function Rolling({
  value,
  format,
}: {
  value: number;
  /** How the number is written, on its way too. */
  format: (value: number) => string;
}) {
  const place = useRef<HTMLSpanElement>(null);
  const [shown, setShown] = useState(value);
  const seen = useRef(value);
  useEffect(() => {
    const element = place.current;
    const from = seen.current;
    if (element === null || from === value) {
      return;
    }
    const { duration, easing, reduced } = mannerOf(element, "roll");
    const show = (next: number) => {
      seen.current = next;
      setShown(next);
    };
    if (reduced || duration === 0) {
      show(value);
      return;
    }
    // An animation of nothing: the browser works out the curve, whichever one it is.
    const clock = element.animate([], { duration, easing });
    clock.id = "roll";
    let frame = 0;
    const step = () => {
      const progress = clock.effect?.getComputedTiming().progress;
      if (progress == null) {
        show(value);
        return;
      }
      show(from + (value - from) * progress);
      frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
    return () => {
      cancelAnimationFrame(frame);
      clock.cancel();
    };
  }, [value]);
  // Its end is exact: the last step of a curve may round to something beside it.
  return <span ref={place}>{format(shown)}</span>;
}
