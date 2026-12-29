// Option D's home: one line that answers "is everything fine, and how much do we have?", then a
// card for each bot, those that need their person first, with the button that fixes it on the card. While
// the person is on it, no card changes its place or its height by itself: a bot that begins to need them
// says so with a mark on its head, and a line at the top offers the new order.
import { PlusIcon, TriangleAlertIcon } from "lucide-react";
import { type ReactNode, useLayoutEffect, useRef, useState } from "react";
import { useAlternative } from "../../frame/alternatives";
import { usePageSwitches } from "../../frame/page";
import { useControls } from "../../frame/rights";
import { useIsCompact } from "../../frame/window";
import { useActivity, useAddLabel, useDoing } from "../../shared/activity";
import { useShowsEdition } from "../../shared/bot/edition";
import { PowerButton } from "../../shared/bot/PowerButton";
import { openProblem, Problem } from "../../shared/bot/Problem";
import { QuickAction } from "../../shared/bot/QuickAction";
import {
  isGone,
  isHere,
  isOnline,
  isUnfinished,
  stateOf,
  stateSince,
} from "../../shared/bot/state";
import { Vitals } from "../../shared/bot/Vitals";
import { money, plural } from "../../shared/format";
import { BotTile } from "../../shared/icons";
import { Moves } from "../../shared/motion/Moves";
import { Rolling } from "../../shared/motion/Rolling";
import { NeedsYou, OrderOffer, useOffered, useOrder, useStillness } from "../../shared/order";
import { useTextures } from "../../shared/pictures/Pixels";
import { usePreset, useReads } from "../../shared/preset";
import { useShell } from "../../shared/shell";
import { Badge, Button, cx, EditionMark, Empty, ScreenHead, StatusLine } from "../../shared/ui";
import { wasAsked } from "../../shared/world/change";
import { isLost } from "../../shared/world/facts";
import { serverNameOf } from "../../shared/world/jobs";
import type { ActionId, Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";

export function Overview() {
  const { world } = useWorld();
  const { openLink } = useShell();
  const readsOf = useReads();
  const addBot = useAddLabel();
  const { sorted, since } = useOrder(world.bots);
  const still = useStillness("overview");
  const isOffered = useOffered("overview");
  const setup = useActivity()?.setup;
  if (world.bots.length === 0) {
    return (
      <div className="flex flex-col gap-3">
        <ScreenHead title="Bots" />
        {setup === undefined ? null : <setup.Home />}
        <Empty
          title="No bots yet"
          action={
            // In D6 the card over it has it.
            setup === undefined ? (
              <Button data-name="add-first-bot" onClick={openLink}>
                {addBot}
              </Button>
            ) : null
          }
        >
          {setup === undefined
            ? "Every bot plays with a Minecraft account of its own. Link one, and its bot appears here."
            : "They show here once you've added one."}
        </Empty>
      </div>
    );
  }
  const needy = world.bots.filter((bot) => openProblem(bot, world) !== null);
  const online = world.bots.filter(isOnline).length;
  const withMoney = world.bots.filter((bot) => !isUnfinished(bot) && readsOf(bot).balance);
  const total = withMoney.reduce((sum, bot) => sum + bot.balance, 0);
  return (
    <div data-name="overview" {...still} className="@container/home flex flex-col gap-cards">
      <ScreenHead title="Bots">
        <Button data-name="add-bot" variant="outline" onClick={openLink}>
          <PlusIcon aria-hidden />
          {addBot}
        </Button>
      </ScreenHead>
      {setup === undefined ? null : <setup.Home />}
      <dl
        data-name="overview-summary"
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
        className="grid gap-cards @min-[34rem]/home:grid-cols-2 @min-[80rem]/home:grid-cols-3"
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

/** The one or two quick actions a card offers. */
function actionsOf(bot: Bot): readonly ActionId[] {
  return bot.job === "afk" ? ["payout", "balance"] : ["sell", "payout"];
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
      <div ref={box} className="relative">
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
  const activity = useActivity();
  const controls = useControls()(bot);
  const fixFirst = useAlternative("fix");
  const isCompact = useIsCompact();
  const tight = useAlternative("tight") && isCompact;
  const isUnset = activity?.setup !== undefined && isUnfinished(bot);
  const showsEdition = useShowsEdition();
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
            {showsEdition ? <EditionMark edition={bot.edition} /> : null}
            {bot.sharedBy === null ? null : (
              <Badge>{bot.byRole ? `${bot.sharedBy}'s` : "Shared"}</Badge>
            )}
          </div>
          <span className={cx("flex items-center gap-x-2", !tight && "flex-wrap")}>
            <StatusLine tone={tone}>{word}</StatusLine>
            <span className={cx("text-note text-muted-foreground", tight && "truncate")}>
              {stateSince(bot, world.clock)}
            </span>
          </span>
        </div>
        {controls && !isUnset ? (
          <span className="relative">
            <PowerButton
              bot={bot}
              size="sm"
              quiet={fixFirst}
              asks={{ isOpen: ends, toggle: () => setEnds(!ends) }}
            />
          </span>
        ) : null}
      </div>
      {activity?.setup !== undefined && ends && controls && bot.state === "taken" ? (
        <activity.setup.EndsGame bot={bot} onDone={() => setEnds(false)} />
      ) : null}
      {activity?.setup !== undefined && isUnset ? (
        <activity.setup.Next bot={bot} />
      ) : (
        <CardParts bot={bot} isNew={isNew} />
      )}
    </article>
  );
}

/** What the bot does and has, and what can be done with it right here. */
function CardParts({ bot, isNew }: { bot: Bot; isNew: boolean }) {
  const { world } = useWorld();
  const doing = useDoing(bot);
  const activity = useActivity();
  const needsYou = openProblem(bot, world) !== null;
  const preset = usePreset()(bot) === "on";
  const reads = useReads()(bot);
  const isCompact = useIsCompact();
  const tight = useAlternative("tight") && isCompact;
  const textured = useTextures();
  const page = usePageSwitches();
  return (
    <>
      {/* Two lines in any case: one that's longer for a moment would move everything under it. */}
      <p data-name="bot-doing" className="line-clamp-2 min-h-[2lh]">
        <span className="font-semibold">{doing.name}</span>
        <span className="text-muted-foreground"> · {doing.line}</span>
      </p>
      <CardProblem bot={bot} shown={needsYou && !isNew} />
      <div className="mt-auto flex flex-wrap items-end justify-between gap-x-4 gap-y-2">
        {/* A row of the game's hearts is wide, and says by itself what it is. */}
        {page?.vitals === "off" || (page?.stopped === "gone" && isGone(bot)) ? null : (
          <Vitals bot={bot} short nameless={tight && textured} />
        )}
        {activity?.CardValues !== undefined ? (
          <activity.CardValues bot={bot} />
        ) : reads.balance ? (
          <span data-name="balance" className="ml-auto flex flex-col items-end">
            <span className="text-note text-muted-foreground">Balance</span>
            <span className="type-figure">
              <Rolling value={bot.balance} own={wasAsked(world, [bot])} format={money} />
            </span>
          </span>
        ) : (
          <Badge>{serverNameOf(bot)}</Badge>
        )}
      </div>
      {activity !== null && preset ? <activity.CardActions bot={bot} /> : null}
      {activity?.setup === undefined ? null : <activity.setup.CardPlay bot={bot} />}
      {activity === null && preset && isHere(bot) ? (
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
    </>
  );
}
