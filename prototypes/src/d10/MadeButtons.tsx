// The quick actions of a job an admin made, on a bot's page: the buttons it declares, each with why it can't be
// pressed right now.
import { CheckIcon } from "lucide-react";
import { useState } from "react";
import { NowButton } from "../d3/shared/NowButton";
import { useSetup } from "../d3/shared/useSetup";
import { useManages } from "../frame/rights";
import { useAppWindow } from "../frame/window";
import { useShows } from "../shared/bot/QuickAction";
import { Become } from "../shared/motion/Become";
import { Moves } from "../shared/motion/Moves";
import { Button, cx } from "../shared/ui";
import { countOf } from "../shared/world/items";
import { isOnSpot } from "../shared/world/post";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { ACTION_ICONS } from "./icons";
import { gives } from "./parts";
import { madeValues, press, pressesOn, useShelf } from "./shelf";
import type { Action, Made, Off, Values } from "./types";
import { offWords } from "./words";

/** Ours that the engine itself runs when they're asked for. */
const ENGINE = ["payout", "eat", "stars"];

/** Whether `off` holds for `bot` now. `last`: when the button was pressed last, on the world's clock. */
function holds(off: Off, bot: Bot, values: Values, last: number | null, clock: number): boolean {
  switch (off.when) {
    case "without": {
      const is = values[off.setting];
      const names = Array.isArray(is)
        ? (is as string[])
        : typeof is === "object" && is !== null
          ? Object.keys(is)
          : is == null
            ? []
            : [`${is}`];
      return names.every((name) => countOf(bot.slots, name) === 0);
    }
    case "unset": {
      const is = values[off.setting];
      return (
        is == null ||
        is === "" ||
        (typeof is === "object" && Object.keys(is as object).length === 0)
      );
    }
    case "off-spot":
      return bot.turns?.plan.post !== undefined && !isOnSpot(bot.turns);
    case "soon":
      return last !== null && clock - last < off.seconds;
  }
}

export function MadeButtons({ bot, made }: { bot: Bot; made: Made }) {
  const manages = useManages()(bot);
  return (
    <Moves className="flex flex-wrap gap-2">
      {made.actions
        .filter((one) => manages || !gives(made, one))
        .map((one) =>
          one.runs.do === "task" && ENGINE.includes(one.runs.id) ? (
            <NowButton
              key={one.key}
              bot={bot}
              task={one.runs.id}
              label={one.label}
              icon={ACTION_ICONS[one.icon].Icon}
              name={`${one.label}, ${bot.name}`}
            />
          ) : (
            <MadeButton key={one.key} bot={bot} made={made} action={one} />
          ),
        )}
    </Moves>
  );
}

function MadeButton({ bot, made, action }: { bot: Bot; made: Made; action: Action }) {
  const { world } = useWorld();
  const { note } = useAppWindow();
  const [setup] = useSetup(bot);
  useShelf();
  const shows = useShows(world);
  const last = pressesOn(bot.name).findLast(({ key }) => key === action.key)?.at ?? null;
  const off = action.off.find((one) =>
    holds(one, bot, madeValues(setup, made.id), last, world.clock),
  );
  const isDone = last !== null && shows(last);
  return (
    <ActionButton
      action={action}
      name={`${action.label}, ${bot.name}`}
      done={isDone}
      why={off === undefined || isDone ? null : offWords(off, made)}
      onPress={(why) => (why === null ? press(bot.name, action.key, world.clock) : note(`${why}.`))}
    />
  );
}

/** A quick action's button, as it's declared. */
export function ActionButton({
  action,
  name = action.label,
  done = false,
  why = null,
  onPress,
}: {
  action: Pick<Action, "label" | "icon">;
  name?: string;
  done?: boolean;
  /** Why it can't be pressed now. */
  why?: string | null;
  onPress: (why: string | null) => void;
}) {
  const { Icon } = ACTION_ICONS[action.icon];
  const [wide] = useState(action.label);
  return (
    <Button
      data-name="quick-action"
      variant="outline"
      size="sm"
      aria-label={name}
      aria-disabled={why !== null}
      onClick={() => onPress(why)}
      className={cx(why !== null && "opacity-60", done && "border-success! tone-success tone-word")}
      style={{ minWidth: `${Math.min(wide.length, 24) * 0.3}rem` }}
    >
      <Become as={done ? "Done" : action.label}>
        {done ? <CheckIcon aria-hidden className="text-success" /> : <Icon aria-hidden />}
        {done ? "Done" : action.label === "" ? "No name yet" : action.label}
      </Become>
    </Button>
  );
}
