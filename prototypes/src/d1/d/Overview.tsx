// Option D's home: one line that answers "is everything fine, and how much do we have?", then a
// card for each bot, those that need their person first, with the button that fixes it on the card.
import { PlusIcon, TriangleAlertIcon } from "lucide-react";
import type { ReactNode } from "react";
import { useActivity, useAddLabel, useDoing } from "../../shared/activity";
import { PowerButton } from "../../shared/bot/PowerButton";
import { openProblem, Problem } from "../../shared/bot/Problem";
import { QuickAction } from "../../shared/bot/QuickAction";
import { isHere, STATE, stateSince } from "../../shared/bot/state";
import { Vitals } from "../../shared/bot/Vitals";
import { money, plural } from "../../shared/format";
import { BotTile } from "../../shared/icons";
import { Moves } from "../../shared/motion/Moves";
import { Rolling } from "../../shared/motion/Rolling";
import { usePreset } from "../../shared/preset";
import { useShell } from "../../shared/shell";
import { Badge, Button, EditionMark, Empty, ScreenHead, StatusLine } from "../../shared/ui";
import { serverOf } from "../../shared/world/jobs";
import type { ActionId, Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";

export function Overview() {
  const { world } = useWorld();
  const { openLink } = useShell();
  const presetOf = usePreset();
  const addBot = useAddLabel();
  if (world.bots.length === 0) {
    return (
      <div className="flex flex-col gap-3">
        <ScreenHead title="Bots" />
        <Empty title="No bots yet" action={<Button onClick={openLink}>{addBot}</Button>}>
          Every bot plays with a Minecraft account of its own. Link one, and its bot appears here.
        </Empty>
      </div>
    );
  }
  const needy = world.bots.filter((bot) => openProblem(bot, world) !== null);
  const fine = world.bots.filter((bot) => openProblem(bot, world) === null);
  const online = world.bots.filter((bot) => bot.state === "online").length;
  const withMoney = world.bots.filter((bot) => presetOf(bot) === "on");
  const total = withMoney.reduce((sum, bot) => sum + bot.balance, 0);
  return (
    <div data-name="overview" className="@container/home flex flex-col gap-cards">
      <ScreenHead title="Bots">
        <Button data-name="add-bot" variant="outline" onClick={openLink}>
          <PlusIcon aria-hidden />
          {addBot}
        </Button>
      </ScreenHead>
      <dl
        data-name="overview-summary"
        className="flex flex-wrap items-baseline gap-x-6 gap-y-1 surface-card pad-card"
      >
        <Fact name="Online" value={`${online} of ${world.bots.length}`} />
        {withMoney.length > 0 ? (
          <Fact name="Together" value={<Rolling value={total} format={money} />} />
        ) : null}
        {needy.length > 0 ? (
          <div
            data-name="needs-you"
            className="flex items-center gap-1.5 self-center tone-warning tone-word"
          >
            <TriangleAlertIcon aria-hidden className="size-4 text-warning" />
            <dt className="sr-only">Need you</dt>
            <dd>{plural(needy.length, "bot needs", "bots need")} you</dd>
          </div>
        ) : null}
      </dl>
      <Moves
        as="ul"
        className="grid gap-cards @min-[34rem]/home:grid-cols-2 @min-[80rem]/home:grid-cols-3"
      >
        {[...needy, ...fine].map((bot) => (
          <li key={bot.name} data-key={bot.name} className="min-w-0">
            <BotCard bot={bot} />
          </li>
        ))}
      </Moves>
    </div>
  );
}

function Fact({ name, value }: { name: string; value: ReactNode }) {
  return (
    <div data-name="counter" className="flex items-baseline gap-2">
      <dt className="text-note text-muted-foreground">{name}</dt>
      <dd className="type-figure">{value}</dd>
    </div>
  );
}

/** The one or two quick actions a card offers. */
function actionsOf(bot: Bot): readonly ActionId[] {
  return bot.job === "afk" ? ["payout", "balance"] : ["sell", "payout"];
}

function BotCard({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const { openBot } = useShell();
  const { word, tone } = STATE[bot.state];
  const doing = useDoing(bot);
  const activity = useActivity();
  const needsYou = openProblem(bot, world) !== null;
  const preset = usePreset()(bot) === "on";
  return (
    <article
      data-name="bot-card"
      className="relative flex h-full flex-col gap-2.5 surface-card surface-live pad-card"
    >
      <div className="flex items-start gap-3">
        <BotTile name={bot.name} colour={bot.tile} size="md" />
        <div className="flex min-w-0 flex-1 flex-col gap-0.5">
          <div className="flex flex-wrap items-center gap-x-2 gap-y-0.5">
            <h2 className="font-mono text-base font-semibold">
              <button
                type="button"
                onClick={() => openBot(bot.name)}
                className="text-left after:absolute after:inset-0 after:rounded-xl"
              >
                {bot.name}
              </button>
            </h2>
            <EditionMark edition={bot.edition} />
            {bot.sharedBy === null ? null : <Badge>Shared</Badge>}
          </div>
          <span className="flex flex-wrap items-center gap-x-2">
            <StatusLine tone={tone}>{word}</StatusLine>
            <span className="text-note text-muted-foreground">{stateSince(bot, world.clock)}</span>
          </span>
        </div>
        <span className="relative">
          <PowerButton bot={bot} size="sm" />
        </span>
      </div>
      <p data-name="bot-doing">
        <span className="font-semibold">{doing.name}</span>
        <span className="text-muted-foreground"> · {doing.line}</span>
      </p>
      {needsYou ? (
        <div className="relative">
          <Problem bot={bot} />
        </div>
      ) : null}
      <div className="mt-auto flex flex-wrap items-end justify-between gap-x-4 gap-y-2">
        <Vitals bot={bot} short />
        {preset ? (
          <span data-name="balance" className="flex flex-col items-end">
            <span className="text-note text-muted-foreground">Balance</span>
            <span className="type-figure">
              <Rolling value={bot.balance} format={money} />
            </span>
          </span>
        ) : (
          <Badge>{serverOf(bot.server).name}</Badge>
        )}
      </div>
      {activity !== null && preset ? <activity.CardActions bot={bot} /> : null}
      {activity === null && preset && isHere(bot) ? (
        <div className="relative flex flex-wrap gap-2 self-start">
          {actionsOf(bot).map((action) => (
            <QuickAction
              key={action}
              action={action}
              target={bot.name}
              bots={[bot.name]}
              size="sm"
              ofWhat={bot.name}
            />
          ))}
        </div>
      ) : null}
    </article>
  );
}
