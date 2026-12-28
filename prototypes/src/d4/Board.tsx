// Option A, "The board": everything on one page that scrolls, in two columns of cards. What answers "is it
// all right?" comes first at the left, and what it does first at the right. The live view is a narrow card
// between them and the chat, and grows once it's on.
import { TriangleAlertIcon } from "lucide-react";
import { useRef } from "react";
import { useActivity } from "../shared/activity";
import { BotTimeline, SHOWN } from "../shared/bot/BotPage";
import { Chat } from "../shared/bot/Chat";
import { LastPayout } from "../shared/bot/LastPayout";
import { isUnfinished } from "../shared/bot/state";
import { Moves } from "../shared/motion/Moves";
import { PauseUpdates, useUpdates } from "../shared/pause";
import { cx, Panel } from "../shared/ui";
import { isLost } from "../shared/world/facts";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { Health, NotOnline } from "./Health";
import { Place } from "./Place";
import { Slots } from "./Slots";
import { SlimHead, Top } from "./Top";
import { type BotTold, useNotAtWork, useTold } from "./told";
import { Values } from "./Values";
import { useView, ViewFrame, ViewSwitch } from "./View";

export function Board({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const told = useTold(bot);
  const Cards = useActivity()?.Cards;
  const updates = useUpdates(bot, (event) => event.bot === bot.name);
  const page = useRef<HTMLDivElement>(null);
  const isNew = isUnfinished(bot);
  return (
    <div ref={page} data-name="bot-page" className="@container/bot relative">
      <SlimHead bot={bot} page={page} />
      <Moves className="flex flex-col gap-cards">
        <Top key="top" bot={bot} told={told} />
        {isNew ? null : (
          <Moves key="parts" part="parts" className={COLUMNS}>
            <Moves key="has" part="has" className={COLUMN}>
              <Status bot={bot} told={told} />
              {told.isHidden ? null : (
                <Panel name="inventory" title="Inventory">
                  <Slots bot={bot} told={told} />
                </Panel>
              )}
            </Moves>
            <Moves key="does" part="does" as="fieldset" disabled={isLost(world)} className={COLUMN}>
              {Cards === undefined ? null : <Cards bot={bot} />}
            </Moves>
          </Moves>
        )}
        {isNew ? null : <ViewCard key="view" bot={bot} />}
        {isNew ? null : (
          <Moves key="said" part="said" className={COLUMNS}>
            <div key="chat" data-key="chat" className={COLUMN}>
              <Chat bot={bot} lines={updates.chat} clock={updates.clock} />
            </div>
            <Moves key="events" part="events" className={COLUMN}>
              <PauseUpdates paused={updates} className="px-1" />
              <BotTimeline bot={bot} events={updates.events.slice(0, SHOWN)} />
            </Moves>
          </Moves>
        )}
      </Moves>
    </div>
  );
}

const COLUMNS = "grid gap-cards @min-[42rem]/bot:grid-cols-2";
const COLUMN = "flex min-w-0 flex-col gap-cards";

function Status({ bot, told }: { bot: Bot; told: BotTold }) {
  const rests = useNotAtWork(bot);
  return (
    <Panel
      name="status"
      title="Status"
      aside={
        told.quiet === "offline" && !told.isHidden ? (
          <span className="text-note text-muted-foreground">Last known</span>
        ) : null
      }
    >
      {told.isHidden ? (
        <NotOnline bot={bot} told={told} />
      ) : (
        <div className="flex flex-col gap-2.5">
          {rests === null ? null : (
            <p
              data-name="not-at-work"
              className={cx(
                "flex items-start gap-1.5 tone-word",
                rests.goesOn ? "tone-info" : "tone-warning",
              )}
            >
              <TriangleAlertIcon aria-hidden className="mt-0.5 size-4 shrink-0" />
              <span>
                <span className="font-semibold">{rests.why}.</span> {rests.means}
              </span>
            </p>
          )}
          <Health bot={bot} told={told} />
          <div className="flex flex-col gap-2 rule-t pt-2.5 empty:hidden">
            <Values bot={bot} form="figures" />
            {/* A job without a payout says nothing of one, not even of an old one. */}
            {bot.turns?.plan.tasks.some((task) => task.kind === "payout") === true ? (
              <LastPayout bot={bot} />
            ) : null}
          </div>
          <Place bot={bot} told={told} />
        </div>
      )}
    </Panel>
  );
}

/** A narrow card while it's off, which is most of the time. */
function ViewCard({ bot }: { bot: Bot }) {
  const view = useView(bot);
  return (
    <section
      data-name="live-view"
      data-key="live-view"
      aria-label="Live view"
      className="flex flex-col gap-2 surface-card pad-card"
    >
      <div className="flex min-h-7 flex-wrap items-center justify-between gap-x-3">
        <ViewSwitch view={view} />
        {view.on || view.needs !== null ? null : (
          <span className="text-note text-muted-foreground">
            {view.cannot ?? "Designed later (D7)"}
          </span>
        )}
      </div>
      {view.on ? <ViewFrame on className={cx("h-72")} /> : null}
    </section>
  );
}
