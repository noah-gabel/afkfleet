// The one or two things a bot's card on the overview can do right away, the same in every option: what
// the bot is already set up to sell, list or pay out.
import { useControls, useManages } from "../../frame/rights";
import { isHere } from "../../shared/bot/state";
import { Moves } from "../../shared/motion/Moves";
import type { TaskKind } from "../../shared/world/turnTypes";
import type { Bot } from "../../shared/world/types";
import { NowButton } from "./NowButton";
import { TASKS } from "./words";

const OFFERED: readonly TaskKind[] = ["sell", "auction", "payout"];

export function CardActions({ bot }: { bot: Bot }) {
  const manages = useManages()(bot);
  const controls = useControls()(bot);
  const tasks = (bot.turns?.plan.tasks ?? []).filter((task) => manages || task.kind !== "payout");
  const offered = OFFERED.flatMap((kind) => tasks.find((task) => task.kind === kind) ?? []);
  return offered.length === 0 || !isHere(bot) || !controls ? null : (
    <Moves className="flex flex-wrap gap-2 self-start">
      {offered.slice(0, 2).map((task) => (
        <NowButton
          key={task.key}
          bot={bot}
          task={task.key}
          label={TASKS[task.kind].now}
          name={`${TASKS[task.kind].now}, ${bot.name}`}
        />
      ))}
    </Moves>
  );
}
