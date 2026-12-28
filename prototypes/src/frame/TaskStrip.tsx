// D5: the task to try in each option, under the prototype's bar and outside the app, so nobody takes it for a
// part of it. It can be put away, and comes back with Start over and with another option.
import { XIcon } from "lucide-react";
import { useState } from "react";

const TASK = [
  "BerryBot's chat on HugoSMP is full of the server's adverts. Did its last payout arrive? Did a player say something to it?",
  "Then make the vote adverts look like what they are, so they stop getting in the way.",
];

export function TaskStrip() {
  const [isShown, setShown] = useState(true);
  return isShown ? (
    <section
      data-slot="task"
      aria-label="The task"
      className="flex shrink-0 items-start gap-3 border-t border-frame-accent bg-frame px-3 py-1.5 text-xs text-frame-foreground"
    >
      <p className="min-w-0 flex-1">
        <span className="font-semibold">The task: </span>“{TASK.join(" ")}”{" "}
        <span className="text-frame-muted">
          You're the fleet's Owner, or a Member with “Your right” above.
        </span>
      </p>
      <button
        type="button"
        aria-label="Put the task away"
        onClick={() => setShown(false)}
        className="inline-flex size-5 shrink-0 items-center justify-center rounded-md hover:bg-frame-accent"
      >
        <XIcon aria-hidden className="size-3.5" />
      </button>
    </section>
  ) : null;
}
