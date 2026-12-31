import { useLayoutEffect, useRef } from "react";

/**
 * For so long after the button has become another one, in real milliseconds, a press on it does nothing: it
 * was meant for the button that stood there, which can go by itself when a game ends.
 */
const TOO_SOON = 700;

/**
 * Whether a press comes too soon after a button became what it `is`. One that comes by itself `isNew`: then
 * its first moment counts too.
 */
export function useTooSoon(is: string, isNew = false): () => boolean {
  const last = useRef({ is, at: isNew ? performance.now() : Number.NEGATIVE_INFINITY });
  useLayoutEffect(() => {
    if (last.current.is !== is) {
      last.current = { is, at: performance.now() };
    }
  }, [is]);
  return () => performance.now() - last.current.at < TOO_SOON;
}
