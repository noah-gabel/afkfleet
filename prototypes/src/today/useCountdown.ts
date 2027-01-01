// Seconds that run down in real time, as a server's "try again in" does.
import { useEffect, useState } from "react";

/** From `from` down to 0; `again` begins it anew, as the next try does. */
export function useCountdown(from: number, again = false): number {
  const [left, setLeft] = useState(from);
  useEffect(() => {
    const timer = window.setInterval(
      () => setLeft((now) => (now > 1 ? now - 1 : again ? from : 0)),
      1_000,
    );
    return () => window.clearInterval(timer);
  }, [from, again]);
  return left;
}
