// "All bots" (D1): one line that answers "is everything fine, and how much do we have?", then a
// card for each bot, those that need their person first, with the button that fixes it on the card. While
// the person is on it, no card changes its place or its height by itself: a bot that begins to need them
// says so with a mark on its head, and a line at the top offers the new order.
import { PlusIcon, TriangleAlertIcon } from "lucide-react";
import { type ReactNode, useLayoutEffect, useRef, useState } from "react";
import { useGreets } from "../d6/Welcome";
import { useControls } from "../frame/rights";
import { useActivity, useDoing } from "../shared/activity";
import { PowerButton } from "../shared/bot/PowerButton";
import { openProblem, Problem } from "../shared/bot/Problem";
import { isGone, isOnline, isUnfinished, stateOf, stateSince } from "../shared/bot/state";
import { Vitals } from "../shared/bot/Vitals";
import { money, plural } from "../shared/format";
import { BotTile } from "../shared/icons";
import { Moves } from "../shared/motion/Moves";
import { Rolling } from "../shared/motion/Rolling";
import { NeedsYou, OrderOffer, useOffered, useOrder, useStillness } from "../shared/order";
import { usePreset, useReads } from "../shared/preset";
import { useShell } from "../shared/shell";
import { Badge, Button, EditionMark, ScreenHead, StatusLine } from "../shared/ui";
import { wasAsked } from "../shared/world/change";
import { isLost } from "../shared/world/facts";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";

export function Overview() {
  const { world } = useWorld();
  const { openLink } = useShell();
  const readsOf = useReads();
  const { sorted, since } = useOrder(world.bots);
  const still = useStillness("overview");
  const isOffered = useOffered("overview");
  const { setup } = useActivity();
  const greets = useGreets();
  if (world.bots.length === 0) {
    return (
      <div className="flex flex-col gap-3">
        {greets ? null : <ScreenHead title="Bots" />}
        {/* The card has the way to the first one. */}
        <setup.Home />
      </div>
    );
  }
  const needy = world.bots.filter((bot) => openProblem(bot, world) !== null);
  const online = world.bots.filter(isOnline).length;
  const withMoney = world.bots.filter((bot) => !isUnfinished(bot) && readsOf(bot).balance);
  const total = withMoney.reduce((sum, bot) => sum + bot.balance, 0);
  return (
    <div data-name="overview" {...still} className="@container/home flex flex-col gap-cards">
      {greets ? null : (
        <ScreenHead title="Bots">
          <Button data-name="add-bot" variant="outline" onClick={openLink}>
            <PlusIcon aria-hidden />
            Add a bot
          </Button>
        </ScreenHead>
      )}
      <setup.Home />
      {/* About one bot its card says all of it. */}
      <dl
        data-name="overview-summary"
        hidden={world.bots.length === 1}
        className="flex flex-wrap items-baseline gap-x-6 gap-y-1 surface-card pad-card"
      >
        <Fact name="Online" value={`${online} of ${world.bots.length}`} />
        {withMoney.length > 0 ? (
          <Fact
            name="Together"
            value={<Rolling value={total} own={wasAsked(world, withMoney)} format={money} />}
          />
        ) : null}
        {isOffered ? (
          <OrderOffer spot="overview" className="self-center" />
        ) : needy.length > 0 ? (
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
        className="grid gap-cards @min-[34rem]/home:grid-cols-2 @min-[62rem]/home:grid-cols-3"
      >
        {sorted.map((bot) => (
          <li key={bot.name} data-key={bot.name} className="min-w-0">
            <BotCard bot={bot} isNew={since.includes(bot.name)} />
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

/**
 * A bot's problem on its card. One that's over by itself while the person is here leaves its room: the
 * cards below would move up under the pointer.
 */
function CardProblem({ bot, shown }: { bot: Bot; shown: boolean }) {
  const box = useRef<HTMLDivElement>(null);
  const height = useRef(0);
  const { isFirst } = useOrder([]);
  useLayoutEffect(() => {
    if (shown) {
      height.current = box.current?.offsetHeight ?? 0;
    }
  });
  if (shown) {
    return (
      // Its words open the page as the rest of the card does; only its button is a button of its own.
      <div ref={box} className="pointer-events-none relative [&_button]:pointer-events-auto">
        <Problem bot={bot} />
      </div>
    );
  }
  return height.current > 0 && isFirst(bot) ? (
    <p className="rule-t pt-2.5 text-muted-foreground" style={{ minHeight: height.current }}>
      It's fine again.
    </p>
  ) : null;
}

function BotCard({
  bot,
  isNew,
}: {
  bot: Bot;
  /** It needs its person only since they've been on this screen: the card keeps its height for now. */
  isNew: boolean;
}) {
  const { world } = useWorld();
  const { openBot } = useShell();
  const { word, tone } = stateOf(bot, isLost(world));
  const { setup } = useActivity();
  const controls = useControls()(bot);
  const isUnset = isUnfinished(bot);
  /** Stop was pressed while somebody plays as it: whose game that ends is said first. */
  const [ends, setEnds] = useState(false);
  return (
    <article
      data-name="bot-card"
      className="relative flex h-full flex-col gap-parts surface-card surface-live pad-card"
    >
      <div className="flex items-start gap-3">
        <span className="relative inline-flex shrink-0">
          <BotTile name={bot.name} colour={bot.tile} size="md" />
          {isNew ? <NeedsYou /> : null}
        </span>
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
            {bot.sharedBy === null ? null : (
              // In a small window the column's line says it alone.
              <Badge className="@max-[44rem]/home:hidden">
                {bot.byRole ? `${bot.sharedBy}'s` : "Shared"}
              </Badge>
            )}
          </div>
          <span className="flex flex-wrap items-center gap-x-2">
            <StatusLine tone={tone}>{word}</StatusLine>
            <span className="text-note text-muted-foreground">{stateSince(bot, world.clock)}</span>
          </span>
        </div>
        {controls && !isUnset ? (
          <span className="relative">
            <PowerButton
              bot={bot}
              size="sm"
              asks={{ isOpen: ends, toggle: () => setEnds(!ends) }}
            />
          </span>
        ) : null}
      </div>
      {ends && controls && bot.state === "taken" ? (
        <setup.EndsGame bot={bot} onDone={() => setEnds(false)} />
      ) : null}
      {isUnset ? <setup.Next bot={bot} /> : <CardParts bot={bot} isNew={isNew} />}
    </article>
  );
}

/** What the bot does and has, and what can be done with it right here. */
function CardParts({ bot, isNew }: { bot: Bot; isNew: boolean }) {
  const { world } = useWorld();
  const doing = useDoing(bot);
  const { setup, CardValues, CardActions } = useActivity();
  const needsYou = openProblem(bot, world) !== null;
  const preset = usePreset()(bot) === "on";
  return (
    <>
      {/* Two lines in any case: one that's longer for a moment would move everything under it. */}
      <p data-name="bot-doing" className="line-clamp-2 min-h-[2lh]">
        <span className="font-semibold">{doing.name}</span>
        <span className="text-muted-foreground"> · {doing.line}</span>
      </p>
      <CardProblem bot={bot} shown={needsYou && !isNew} />
      <div className="flex flex-wrap items-end justify-between gap-x-4 gap-y-2">
        {/* A stopped bot shows nothing of what it had (D4-11). */}
        {isGone(bot) ? null : <Vitals bot={bot} short nameless />}
        <CardValues bot={bot} />
      </div>
      {/* Its row is there whatever the bot does, so no card changes its height by itself. */}
      <div className="mt-auto flex min-h-7 flex-wrap items-start gap-2">
        {preset ? <CardActions bot={bot} /> : null}
        <setup.CardPlay bot={bot} />
      </div>
    </>
  );
}
