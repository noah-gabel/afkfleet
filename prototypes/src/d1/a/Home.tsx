// Option A's home: one large card for each bot. The whole card opens the bot, but for its buttons.
import { PlusIcon } from "lucide-react";
import { PowerButton } from "../../shared/bot/PowerButton";
import { openProblem } from "../../shared/bot/Problem";
import { QuickAction } from "../../shared/bot/QuickAction";
import { isHere, STATE, stateSince } from "../../shared/bot/state";
import { Vitals } from "../../shared/bot/Vitals";
import { money } from "../../shared/format";
import { BotTile } from "../../shared/icons";
import { Moves } from "../../shared/motion/Moves";
import { Rolling } from "../../shared/motion/Rolling";
import { useShell } from "../../shared/shell";
import { Badge, Button, EditionMark, Empty, ScreenHead, StatusLine } from "../../shared/ui";
import { wasAsked } from "../../shared/world/change";
import { jobLine, jobOf, serverOf } from "../../shared/world/jobs";
import type { ActionId, Bot } from "../../shared/world/types";
import { hasPreset, useWorld } from "../../shared/world/world";

export function Home() {
  const { world } = useWorld();
  const { openLink } = useShell();
  return (
    <div data-name="bots-home" className="@container/home flex flex-col gap-3">
      <ScreenHead title="Bots">
        {world.bots.length === 0 ? null : (
          <Button data-name="add-bot" variant="outline" onClick={openLink}>
            <PlusIcon aria-hidden />
            Link an account
          </Button>
        )}
      </ScreenHead>
      {world.bots.length === 0 ? (
        <Empty title="No bots yet" action={<Button onClick={openLink}>Link an account</Button>}>
          Every bot plays with a Minecraft account of its own. Link one, and its bot appears here.
        </Empty>
      ) : (
        <ul className="grid gap-3 @min-[42rem]/home:grid-cols-2 @min-[80rem]/home:grid-cols-3">
          {world.bots.map((bot) => (
            <li key={bot.name} className="min-w-0">
              <BotCard bot={bot} />
            </li>
          ))}
        </ul>
      )}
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
  const problem = openProblem(bot, world);
  const preset = hasPreset(bot);
  return (
    <article
      data-name="bot-card"
      className="relative flex h-full flex-col gap-3 surface-card surface-live pad-card"
    >
      <div className="flex items-start gap-3">
        <BotTile name={bot.name} colour={bot.tile} size="lg" />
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
        <span className="font-semibold">{jobOf(bot.job).name}</span>
        <span className="text-muted-foreground"> · {jobLine(bot, world.clock)}</span>
      </p>
      {problem === null ? null : <p className="text-note tone-warning tone-word">{problem}</p>}
      <div className="mt-auto flex flex-wrap items-end justify-between gap-x-4 gap-y-2">
        <Vitals bot={bot} short />
        {preset && bot.unseen !== true ? (
          <span data-name="balance" className="flex flex-col items-end">
            <span className="text-note text-muted-foreground">Balance</span>
            <span className="type-figure">
              <Rolling value={bot.balance} own={wasAsked(world, [bot])} format={money} />
            </span>
          </span>
        ) : (
          <Badge>{serverOf(bot.server).name}</Badge>
        )}
      </div>
      {preset && isHere(bot) ? (
        <Moves className="flex flex-wrap gap-2 self-start">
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
        </Moves>
      ) : null}
    </article>
  );
}
