// D5 and D7: the task to try in each option, under the prototype's bar and outside the app, so nobody takes it
// for a part of it. It can be put away, and comes back with Start over and with another option.
import { XIcon } from "lucide-react";
import { useState } from "react";

const TASKS = {
  d5: {
    task: [
      "BerryBot's chat on HugoSMP is full of the server's adverts. Did its last payout arrive? Did a player say something to it?",
      "Then make the vote adverts look like what they are, so they stop getting in the way.",
    ],
    who: "You're the fleet's Owner, or a Member with “Your right” above.",
  },
  d7: {
    task: [
      "BerryBot stands in its farm. Is anybody near it? Then play as it for a moment, leave it somewhere else, and give it back. Does it go on selling?",
    ],
    who: "You're the fleet's Owner. No game is started: what yours does is pretended, below.",
  },
  d8: {
    task: [
      "Your friend plays Bedrock. Add their account as a bot on Lantern Vale and let it sell sweet berries.",
      "Then find out two things: can it also put items into the auction house, and what must your friend do before they play on that account themselves?",
    ],
    who: "You're the fleet's Owner. Nobody signs in at Microsoft: the next account is your friend's, unless “Make it happen” says otherwise. Lantern Vale and every other server a Bedrock bot plays on here are made up.",
  },
};

export function TaskStrip({ topic }: { topic: keyof typeof TASKS }) {
  const { task, who } = TASKS[topic];
  const [isShown, setShown] = useState(true);
  return isShown ? (
    <section
      data-slot="task"
      aria-label="The task"
      className="flex shrink-0 items-start gap-3 border-t border-frame-accent bg-frame px-3 py-1.5 text-xs text-frame-foreground"
    >
      <p className="min-w-0 flex-1">
        <span className="font-semibold">The task: </span>“{task.join(" ")}”{" "}
        <span className="text-frame-muted">{who}</span>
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
