// A person's own switch for a server's preset, with the question under it: before it's on, what it does on
// their account; before it's off, what they no longer see. It asks where the switch is, never in a sheet
// (D2-7), and nothing changes before the answer.
import { type ReactNode, useRef, useState } from "react";
import { useComing } from "../shared/motion/useComing";
import { useSwitchOf } from "../shared/preset";
import { Button, Switch } from "../shared/ui";
import { serverOf } from "../shared/world/jobs";
import type { ServerId } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { OnYourAccount } from "./Account";
import { botsOn, broughtBy, presetsOf, together } from "./words";

/** The switch, and what it asks, for a screen to put where it has room. */
export function usePresetToggle(server: ServerId): {
  on: boolean;
  control: ReactNode;
  question: ReactNode;
} {
  const { on, setOn } = useSwitchOf()(server);
  const [asking, setAsking] = useState(false);
  const box = useRef<HTMLSpanElement>(null);
  const answer = (next: boolean) => {
    setOn(next);
    setAsking(false);
    // The button that was pressed is gone: the keyboard goes on from the switch.
    box.current?.querySelector("button")?.focus({ preventScroll: true });
  };
  return {
    on,
    control: (
      <span ref={box} className="inline-flex">
        <Switch
          label={`${serverOf(server).name} preset`}
          on={on}
          aria-expanded={asking}
          onChange={() => setAsking(!asking)}
        />
      </span>
    ),
    question: asking ? (
      <Question key={String(on)} server={server} on={on} onAnswer={answer} />
    ) : null,
  };
}

function Question({
  server,
  on,
  onAnswer,
}: {
  server: ServerId;
  on: boolean;
  /** Whether it's on from now on. */
  onAnswer: (on: boolean) => void;
}) {
  const { world } = useWorld();
  const coming = useComing<HTMLDivElement>();
  const { name } = serverOf(server);
  const brings = together(broughtBy(presetsOf(world).servers[server].details));
  const bots = botsOn(world, server);
  return (
    <div
      ref={coming}
      data-name={on ? "switch-off" : "switch-on"}
      className="relative flex flex-col gap-3 surface-quiet p-3"
    >
      {on ? (
        <p>
          You no longer see {brings} on {name}.{" "}
          {bots.length === 0
            ? "It changes nothing for anybody else."
            : `${together(bots.map((bot) => bot.name))} ${bots.length === 1 ? "goes" : "go"} on with what ${bots.length === 1 ? "it does" : "they do"}.`}
        </p>
      ) : (
        <OnYourAccount server={server} />
      )}
      <div className="flex flex-wrap gap-2">
        <Button
          data-name={on ? "switch-it-off" : "switch-it-on"}
          variant={on ? "outline" : "default"}
          onClick={() => onAnswer(!on)}
        >
          {on ? "Switch it off" : "Switch it on"}
        </Button>
        <Button variant="ghost" onClick={() => onAnswer(on)}>
          {on ? "Keep it on" : "Not now"}
        </Button>
      </div>
    </div>
  );
}
