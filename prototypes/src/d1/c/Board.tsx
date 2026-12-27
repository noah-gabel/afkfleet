// Option C's board: the server's totals and its quick actions on top, the bots as rows under them,
// and the opened bot beside the rows. Where the window is too narrow for both, the rows and the
// totals give way to a strip of tiles over the bot's page.
import { ArrowLeftIcon, XIcon } from "lucide-react";
import { useState } from "react";
import { useTip } from "../../frame/window";
import { BotPage } from "../../shared/bot/BotPage";
import { openProblem } from "../../shared/bot/Problem";
import { QuickAction } from "../../shared/bot/QuickAction";
import { StateDot } from "../../shared/bot/StateDot";
import { STATE, stateSince } from "../../shared/bot/state";
import { money } from "../../shared/format";
import { BotTile } from "../../shared/icons";
import { Rolling } from "../../shared/motion/Rolling";
import { useShell } from "../../shared/shell";
import { Button, cx, Empty, ScreenTitle, Select, StatusLine } from "../../shared/ui";
import { wasAsked } from "../../shared/world/change";
import { ACTION_IDS, jobLine, jobOf, serverOf } from "../../shared/world/jobs";
import type { Bot, ServerId } from "../../shared/world/types";
import { hasPreset, useWorld } from "../../shared/world/world";

export function Board({
  server,
  open,
  onOpen,
}: {
  server: ServerId;
  open: string | null;
  onOpen: (name: string | null) => void;
}) {
  const { world } = useWorld();
  const { openLink } = useShell();
  const bots = world.bots.filter((bot) => bot.server === server);
  const shown = bots.find((bot) => bot.name === open);
  if (bots.length === 0) {
    return (
      <main className="min-w-0 flex-1 overflow-y-auto p-4">
        <ScreenTitle className="sr-only">Board</ScreenTitle>
        <Empty
          title={`No bots on ${serverOf(server).name} yet`}
          action={<Button onClick={openLink}>Link an account</Button>}
        >
          Every bot plays with a Minecraft account of its own. Link one, and its row appears here.
        </Empty>
      </main>
    );
  }
  const beside = shown !== undefined;
  return (
    <main data-name="board" className="flex min-w-0 flex-1 flex-col">
      <ScreenTitle className="sr-only">Board</ScreenTitle>
      <div className={cx("border-b", beside && "@max-[62rem]/app:hidden")}>
        <Totals server={server} bots={bots} />
      </div>
      {beside ? <Strip bots={bots} open={shown.name} onOpen={onOpen} /> : null}
      <div className="flex min-h-0 flex-1">
        <div
          className={cx(
            "@container/rows min-w-0 overflow-y-auto p-3",
            beside ? "w-72 shrink-0 border-r @max-[62rem]/app:hidden" : "flex-1",
          )}
        >
          <ul className="flex flex-col gap-1.5">
            {bots.map((bot) => (
              <li key={bot.name}>
                <Row bot={bot} current={bot === shown} onOpen={() => onOpen(bot.name)} />
              </li>
            ))}
          </ul>
        </div>
        {beside ? (
          <section
            key={shown.name}
            aria-label={shown.name}
            className="flex min-w-0 flex-1 flex-col gap-2 overflow-y-auto p-3"
          >
            <Button
              variant="ghost"
              size="sm"
              onClick={() => onOpen(null)}
              className="-mb-1 self-end @max-[62rem]/app:hidden"
            >
              <XIcon aria-hidden />
              Close {shown.name}
            </Button>
            <BotPage bot={shown} />
          </section>
        ) : null}
      </div>
    </main>
  );
}

const ALL = "";

function Totals({ server, bots }: { server: ServerId; bots: readonly Bot[] }) {
  const [target, setTarget] = useState(ALL);
  const online = bots.filter((bot) => bot.state === "online").map((bot) => bot.name);
  const { name, preset } = serverOf(server);
  const goesTo = online.includes(target) ? [target] : online;
  const toAll = goesTo.length !== 1 || !online.includes(target);
  // One that was never online has no balance yet.
  const total = bots.reduce((sum, bot) => sum + (bot.unseen === true ? 0 : bot.balance), 0);
  const earned = bots.reduce((sum, bot) => sum + bot.earned, 0);
  return (
    <div
      data-name="board-totals"
      className="flex flex-wrap items-center gap-x-6 gap-y-2 px-4 py-2.5"
    >
      <dl className="flex flex-wrap gap-x-6 gap-y-1">
        {preset ? (
          <>
            <Total name="Balance of all bots" value={money(total)} />
            <Total name="Earned today" value={money(earned)} />
          </>
        ) : null}
        <Total name="Online" value={`${online.length} of ${bots.length}`} />
      </dl>
      {!preset ? (
        <p className="text-muted-foreground">
          {name} has no preset, so there's no balance to add up and no quick action.
        </p>
      ) : online.length === 0 ? (
        <p className="text-muted-foreground">Quick actions need a bot that's online.</p>
      ) : (
        <fieldset
          data-name="quick-actions"
          aria-label="Quick actions"
          className="flex min-w-0 flex-wrap items-center gap-2 @min-[62rem]/app:ml-auto"
        >
          <Select
            label="For"
            value={toAll ? ALL : target}
            onChange={(event) => setTarget(event.target.value)}
          >
            <option value={ALL}>All bots</option>
            {online.map((one) => (
              <option key={one}>{one}</option>
            ))}
          </Select>
          {ACTION_IDS.map((action) => (
            <QuickAction
              key={`${action} ${toAll ? "all" : target}`}
              action={action}
              target={toAll ? `all of ${server}` : target}
              bots={goesTo}
              ofWhat={toAll ? "all bots" : target}
            />
          ))}
        </fieldset>
      )}
    </div>
  );
}

function Total({ name, value }: { name: string; value: string }) {
  return (
    <div data-name="counter">
      <dt className="text-note text-muted-foreground">{name}</dt>
      <dd className="font-mono text-base font-semibold">{value}</dd>
    </div>
  );
}

/** One bot in a line; more of it shows where the rows have the whole width. */
function Row({ bot, current, onOpen }: { bot: Bot; current: boolean; onOpen: () => void }) {
  const { world } = useWorld();
  const { word, tone } = STATE[bot.state];
  const problem = openProblem(bot, world);
  return (
    <button
      type="button"
      aria-current={current ? "true" : undefined}
      onClick={onOpen}
      data-name="board-row"
      className="flex w-full items-center gap-3 surface-choice px-3 py-2 text-left"
    >
      <BotTile name={bot.name} colour={bot.tile} />
      <span className="flex min-w-0 flex-1 flex-col @min-[40rem]/rows:w-44 @min-[40rem]/rows:flex-none">
        <span className="truncate font-mono font-semibold">{bot.name}</span>
        <StatusLine tone={tone}>{word}</StatusLine>
      </span>
      <span className="hidden min-w-0 flex-1 flex-col @min-[40rem]/rows:flex">
        <span className="truncate">
          <span className="font-semibold">{jobOf(bot.job).name}</span>
          <span className="text-muted-foreground"> · {jobLine(bot, world.clock)}</span>
        </span>
        <span
          className={cx(
            "truncate text-note",
            problem === null ? "text-muted-foreground" : "tone-warning tone-word",
          )}
        >
          {problem ?? `${word} ${stateSince(bot, world.clock)}`}
        </span>
      </span>
      {hasPreset(bot) && bot.unseen !== true ? (
        <span data-name="balance" className="shrink-0 font-mono font-semibold">
          <Rolling value={bot.balance} own={wasAsked(world, [bot])} format={money} />
        </span>
      ) : null}
    </button>
  );
}

/** The rows as tiles, over the page in a narrow window. */
function Strip({
  bots,
  open,
  onOpen,
}: {
  bots: readonly Bot[];
  open: string;
  onOpen: (name: string | null) => void;
}) {
  const tip = useTip();
  return (
    <nav
      aria-label="Bots"
      data-name="board-strip"
      className="flex shrink-0 items-center gap-2 overflow-x-auto border-b px-3 py-2 @min-[62rem]/app:hidden"
    >
      <Button data-name="all-bots" variant="ghost" size="sm" onClick={() => onOpen(null)}>
        <ArrowLeftIcon aria-hidden />
        All bots
      </Button>
      {bots.map((bot) => (
        <button
          key={bot.name}
          type="button"
          data-name="strip-tile"
          aria-label={`${bot.name}, ${STATE[bot.state].word.toLowerCase()}`}
          aria-current={bot.name === open ? "true" : undefined}
          onClick={() => onOpen(bot.name)}
          className="relative inline-flex shrink-0 rounded-lg border-2 border-transparent p-0.5 aria-[current=true]:border-primary"
          {...tip(`${bot.name}, ${STATE[bot.state].word.toLowerCase()}`, "bottom")}
        >
          <BotTile name={bot.name} colour={bot.tile} />
          <StateDot state={bot.state} />
        </button>
      ))}
    </nav>
  );
}
