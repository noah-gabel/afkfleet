// What stands over every option's page: the head, and under it what the person has to know first, such as
// a game on its way, a problem with the account, or that nothing new comes. In a small window the head's
// name, state and Stop stay in sight as one line while the page scrolls.
import { CloudOffIcon, CpuIcon } from "lucide-react";
import { type RefObject, useEffect, useState } from "react";
import { useControls } from "../frame/rights";
import { useIsCompact } from "../frame/window";
import { useActivity, useDoing } from "../shared/activity";
import { BotHeader } from "../shared/bot/BotPage";
import { PowerButton } from "../shared/bot/PowerButton";
import { accountProblem, openProblem, Problem } from "../shared/bot/Problem";
import { isUnfinished, stateOf } from "../shared/bot/state";
import { BotTile } from "../shared/icons";
import { Moves } from "../shared/motion/Moves";
import { useComing } from "../shared/motion/useComing";
import { cx, StatusLine } from "../shared/ui";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { type BotTold, quietWords } from "./told";

export function Top({
  bot,
  told,
  dense = false,
}: {
  bot: Bot;
  told: BotTold;
  /** Where the page is as high as the window: then the head takes two lines in a small one. */
  dense?: boolean;
}) {
  const { world } = useWorld();
  const activity = useActivity();
  const isCompact = useIsCompact();
  const isNew = isUnfinished(bot);
  return (
    <Moves part="top" className="flex shrink-0 flex-col gap-cards">
      <BotHeader bot={bot} dense={dense && isCompact} />
      {activity?.setup === undefined ? null : <activity.setup.Game bot={bot} />}
      {!isNew && accountProblem(bot, world) !== null ? <Problem bot={bot} boxed /> : null}
      {activity?.presets === undefined || isNew ? null : <activity.presets.News bot={bot} />}
      <NothingNew bot={bot} told={told} />
      {activity?.setup !== undefined && isNew ? <activity.setup.NotYet bot={bot} /> : null}
    </Moves>
  );
}

/** That nothing new comes, where that's nobody's wish: the machine is too old, or the fleet is out of reach. */
function NothingNew({ bot, told: { quiet } }: { bot: Bot; told: BotTold }) {
  const coming = useComing<HTMLDivElement>();
  if (quiet !== "too-old" && quiet !== "no-fleet") {
    return null;
  }
  const Icon = quiet === "too-old" ? CpuIcon : CloudOffIcon;
  return (
    <div
      ref={coming}
      data-name="nothing-new"
      data-key="nothing-new"
      role="status"
      className="flex items-start gap-2 surface-alert"
    >
      <Icon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
      <p className="min-w-0 flex-1">{quietWords(quiet, bot)}</p>
    </div>
  );
}

/** Whether `head` is out of the scrolling page's sight. */
function useIsOut(page: RefObject<HTMLElement | null>): boolean {
  const [isOut, setIsOut] = useState(false);
  useEffect(() => {
    const head = page.current?.querySelector('[data-name="bot-header"]');
    const root = page.current?.closest("main");
    if (head == null || root == null) {
      return;
    }
    const watch = new IntersectionObserver(
      ([entry]) => setIsOut(entry !== undefined && !entry.isIntersecting),
      { root },
    );
    watch.observe(head);
    return () => watch.disconnect();
  }, [page]);
  return isOut;
}

/** The head as one line at the page's upper edge, once the head itself has scrolled away. */
export function SlimHead({ bot, page }: { bot: Bot; page: RefObject<HTMLElement | null> }) {
  const isCompact = useIsCompact();
  const isOut = useIsOut(page) && isCompact;
  return <div className="sticky -top-1 z-10 h-0">{isOut ? <SlimLine bot={bot} /> : null}</div>;
}

function SlimLine({ bot }: { bot: Bot }) {
  const controls = useControls()(bot);
  const coming = useComing<HTMLDivElement>();
  const { word, tone } = stateOf(bot);
  return (
    <div
      ref={coming}
      data-name="slim-head"
      className="absolute inset-x-0 top-0 flex items-center gap-2.5 surface-float px-2.5 py-1.5"
    >
      <BotTile name={bot.name} colour={bot.tile} size="sm" />
      <span className="min-w-0 truncate font-mono font-semibold">{bot.name}</span>
      <StatusLine tone={tone}>{word}</StatusLine>
      {controls && !isUnfinished(bot) && bot.state !== "taken" ? (
        <span className="ml-auto">
          <PowerButton bot={bot} size="sm" quiet />
        </span>
      ) : null}
    </div>
  );
}

/**
 * What it does and how that goes, in one line that leads to all of it. `onOpen` is null where all of it is in
 * sight already: then it's no button.
 */
export function JobLine({
  bot,
  onOpen,
  expanded,
  className,
}: {
  bot: Bot;
  onOpen: (() => void) | null;
  /** Where it opens something over the page. */
  expanded?: boolean;
  className?: string;
}) {
  const { world } = useWorld();
  const { name, line } = useDoing(bot);
  const problem = openProblem(bot, world) !== null || bot.turns?.fault != null;
  const shared = {
    "data-name": "job-line",
    title: `${name} · ${line}`,
    className: cx("min-w-0 truncate text-left", problem && "tone-warning tone-word", className),
  };
  const words = (
    <>
      <span className="font-semibold">{name}</span>
      <span className={problem ? undefined : "text-muted-foreground"}> · {line}</span>
    </>
  );
  return onOpen === null ? (
    <p {...shared}>{words}</p>
  ) : (
    <button
      type="button"
      {...shared}
      aria-expanded={expanded}
      onClick={onOpen}
      className={cx(shared.className, "rounded-sm underline-offset-4 hover:underline")}
    >
      {words}
    </button>
  );
}
