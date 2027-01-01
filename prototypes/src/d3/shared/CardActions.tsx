// The one or two things a bot's card on the overview can do right away: the first of the quick actions its job has
// from who made it, and nothing else (D3-4). What runs beside a job brings no button of its own.
import { MadeButtons } from "../../d10/MadeButtons";
import { useControls, useManages } from "../../frame/rights";
import { isHere } from "../../shared/bot/state";
import { Moves } from "../../shared/motion/Moves";
import type { TaskKind } from "../../shared/world/turnTypes";
import type { Bot } from "../../shared/world/types";
import { jobInfo } from "../a/declared";
import { NowButton } from "./NowButton";
import { setupOf } from "./useSetup";
import { TASKS } from "./words";

const OFFERED: readonly (TaskKind & ("sell" | "auction" | "payout"))[] = [
  "sell",
  "auction",
  "payout",
];
/** So many fit on a card. */
const MOST = 2;

export function CardActions({ bot }: { bot: Bot }) {
  const manages = useManages()(bot);
  const controls = useControls()(bot);
  const { actions, made } = jobInfo(setupOf(bot).job);
  if (!isHere(bot) || !controls) {
    return null;
  }
  if (made !== undefined) {
    return made.actions.length === 0 ? null : (
      <MadeButtons bot={bot} made={{ ...made, actions: made.actions.slice(0, MOST) }} />
    );
  }
  const tasks = (bot.turns?.plan.tasks ?? []).filter((task) => manages || task.kind !== "payout");
  const offered = OFFERED.filter((kind) => actions.includes(kind)).flatMap(
    (kind) => tasks.find((task) => task.kind === kind) ?? [],
  );
  return offered.length === 0 ? null : (
    <Moves className="flex flex-wrap gap-2 self-start">
      {offered.slice(0, MOST).map((task) => (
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
