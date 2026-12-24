// Where the person has been, and the way back: one step at a time through every screen they opened, never
// past the first one. As the app has it today (packages/ui's shell/hooks/useBack.ts): by the button over
// the content, by Alt+Left and by the mouse's side button. A sheet isn't a screen: while one is open there's
// no going back, and closing it adds no step.
import { type RefObject, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { Kept } from "../../shared/shell";

/** The mouse's back and forward side buttons, as `MouseEvent.button` has them. */
const SIDE_BACK = 3;
const SIDE_FORWARD = 4;

interface Step<V> {
  view: V;
  /** What the person set on that screen, for when they come back to it. */
  kept: Kept;
}

export function useBack<V>(
  first: () => V,
  {
    page,
    same,
    isGone,
  }: {
    /** What the screens are in: its heading gets the focus after a step back. */
    page: RefObject<HTMLElement | null>;
    same: (one: V, other: V) => boolean;
    /** Whether what a screen shows no longer exists. It's no step to go back to then. */
    isGone: (view: V) => boolean;
  },
) {
  const [all, setAll] = useState<readonly Step<V>[]>(() => [{ view: first(), kept: new Map() }]);
  const steps = all
    .filter(({ view }) => !isGone(view))
    // What was between two of the same is gone.
    .filter(({ view }, at, left) => {
      const before = left[at - 1];
      return before === undefined || !same(before.view, view);
    });
  const canGoBack = steps.length > 1;
  const landing = useRef(false);

  const go = useCallback(
    /** `instead`: the screen that's open is done with, and there's no going back to it. */
    (view: V, instead = false) =>
      setAll((now) => {
        const before = instead ? now.slice(0, -1) : now;
        const last = before.at(-1);
        // Opening what's open is no step.
        return last !== undefined && same(last.view, view)
          ? before
          : [...before, { view, kept: new Map() }];
      }),
    [same],
  );
  const latest = useRef({ steps, canGoBack });
  latest.current = { steps, canGoBack };
  const goBack = useCallback(() => {
    const now = latest.current;
    // Under a sheet nothing can be pressed, and the keys and the mouse do nothing either.
    if (now.canGoBack && page.current?.closest("[inert]") === null) {
      landing.current = true;
      // Two presses in one moment are two steps.
      now.steps = now.steps.slice(0, -1);
      now.canGoBack = now.steps.length > 1;
      setAll(now.steps);
    }
  }, [page]);

  const now = steps.at(-1);
  // biome-ignore lint/correctness/useExhaustiveDependencies: once the screen is there
  useLayoutEffect(() => {
    if (landing.current) {
      landing.current = false;
      page.current?.querySelector<HTMLElement>("h1[tabindex]")?.focus({ preventScroll: true });
    }
  }, [now, page]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const { altKey, ctrlKey, shiftKey, metaKey, isComposing, repeat } = event;
      if (event.key === "ArrowLeft" && altKey && !ctrlKey && !shiftKey && !metaKey) {
        // The browser would leave the prototype, or go back to an earlier link of it.
        event.preventDefault();
        if (!isComposing && !repeat) {
          goBack();
        }
      }
    };
    const onMouse = (event: MouseEvent) => {
      if (event.button === SIDE_BACK || event.button === SIDE_FORWARD) {
        event.preventDefault();
        if (event.type === "mouseup" && event.button === SIDE_BACK) {
          goBack();
        }
      }
    };
    const presses = ["mousedown", "mouseup", "auxclick"] as const;
    window.addEventListener("keydown", onKey, true);
    for (const press of presses) {
      window.addEventListener(press, onMouse, true);
    }
    return () => {
      window.removeEventListener("keydown", onKey, true);
      for (const press of presses) {
        window.removeEventListener(press, onMouse, true);
      }
    };
  }, [goBack]);

  return { step: now, go, goBack, canGoBack };
}
