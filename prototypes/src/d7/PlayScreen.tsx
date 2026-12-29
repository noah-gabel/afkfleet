// "A screen of its own": while the person plays, the bot's page makes place for one calm screen, and after it
// for what came of it. They're in their game and look here now and then, so it says little, and large.

import { Undo2Icon } from "lucide-react";
import { useViewSwitches } from "../frame/view";
import { BotTile } from "../shared/icons";
import { Button, ScreenTitle } from "../shared/ui";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { Over } from "./Playing";
import { CHAT_MEANS, lasted, resultOf, staysWhere, walksBack } from "./words";

export function PlayScreen({ bot }: { bot: Bot }) {
  const { world, act } = useWorld();
  const { after } = useViewSwitches();
  const { view } = world;
  const play = bot.state === "taken" && bot.playedBy === undefined ? (view?.play ?? null) : null;
  const result = view === null || play !== null ? null : resultOf(bot, view);
  return (
    <div
      data-name="play-screen"
      className="mx-auto flex min-h-full max-w-lg flex-col justify-center gap-4 pb-10"
    >
      <div className="flex items-center gap-3">
        <BotTile name={bot.name} colour={bot.tile} size="lg" />
        <ScreenTitle>
          {play === null ? `You played as ${bot.name}` : `You're playing as ${bot.name}`}
        </ScreenTitle>
      </div>
      {play !== null ? (
        <>
          <p
            data-name="play-lasts"
            className="font-mono text-4xl font-semibold tracking-tight tabular-nums"
          >
            <span className="sr-only">For </span>
            {lasted(world.clock - play.since)}
          </p>
          <div className="flex flex-col gap-2">
            <p data-name="play-before">
              {before(play.doing, play.soldAt === null ? null : play.since - play.soldAt)} Its job
              waits until you give it back.
            </p>
            {play.isDead ? (
              <p data-name="play-dead" role="status" className="font-semibold">
                {bot.name} is dead. Respawn in your game; if you leave now, it comes back to life by
                itself, where everybody begins.
              </p>
            ) : null}
            {play.stalledAt === null ? null : (
              <p data-name="play-stalled" role="status" className="font-semibold">
                Your game's connection has stalled. If it doesn't come back in a few seconds,{" "}
                {bot.name} is given back by itself.
              </p>
            )}
            <p data-name="chat-notice" className="text-muted-foreground">
              {CHAT_MEANS}
            </p>
            <p className="text-muted-foreground">
              {after === "walks" ? walksBack(bot) : staysWhere(bot)} Closing your game gives it back
              too.
            </p>
          </div>
          <Button
            data-name="give-back"
            size="lg"
            className="self-start"
            onClick={() => act({ type: "view", step: { do: "give-back" } })}
          >
            <Undo2Icon aria-hidden />
            Give it back
          </Button>
        </>
      ) : result !== null ? (
        <Over bot={bot} result={result} onScreen className="surface-card p-4" />
      ) : null}
    </div>
  );
}

/** What the bot did until the person came. */
function before(doing: string, ago: number | null): string {
  const did =
    doing === "" || doing === "The job" ? "It was at its job" : `It was ${doing.toLowerCase()}`;
  return ago === null || ago < 0
    ? `${did}.`
    : `${did}; its last sale was ${lasted(ago)} before you came.`;
}
