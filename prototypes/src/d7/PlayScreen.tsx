// "A screen of its own": while the person plays, the bot's page makes place for one calm screen, and after it
// for what came of it. They're in their game and look here now and then, so it says little, and large.

import { Undo2Icon } from "lucide-react";
import { useViewSwitches } from "../frame/view";
import { BotTile } from "../shared/icons";
import { Button, ScreenTitle } from "../shared/ui";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { didBefore, JoinedAs, Over, Trouble, useResult } from "./Playing";
import { CHAT_MEANS, lasted, NOTICE_GAMES, staysWhere, walksBack } from "./words";

export function PlayScreen({ bot }: { bot: Bot }) {
  const { world, act } = useWorld();
  const { after, notice } = useViewSwitches();
  const { view } = world;
  const play = bot.state === "taken" && bot.playedBy === undefined ? (view?.play ?? null) : null;
  const result = useResult(bot);
  return (
    <div
      data-name="play-screen"
      className="mx-auto flex min-h-full max-w-lg flex-col justify-center gap-4 pb-10"
    >
      <div className="flex items-center gap-3">
        <BotTile name={bot.name} colour={bot.tile} size="lg" />
        <ScreenTitle>
          {play !== null && !play.isLost
            ? `You're playing as ${bot.name}`
            : play !== null
              ? `You were playing as ${bot.name}`
              : result?.how === "faster"
                ? `You couldn't play as ${bot.name}`
                : `You played as ${bot.name}`}
        </ScreenTitle>
      </div>
      {play?.isLost === true ? (
        <Trouble bot={bot} play={play} />
      ) : play !== null ? (
        <>
          <p
            data-name="play-lasts"
            className="font-mono text-4xl font-semibold tracking-tight tabular-nums"
          >
            <span className="sr-only">For </span>
            {lasted(world.clock - play.since)}
          </p>
          <div className="flex flex-col gap-2">
            <JoinedAs />
            <p data-name="play-before">
              {didBefore(play.doing)}
              {play.soldAt === null || play.soldAt > play.since
                ? ""
                : play.since - play.soldAt < 5
                  ? // The game waited for it.
                    "; its last sale was just before you came"
                  : `; its last sale was ${lasted(play.since - play.soldAt)} before you came`}
              . Its job waits until you give it back.
            </p>
            <Trouble bot={bot} play={play} />
            {notice === "always" || (view?.joins ?? 0) <= NOTICE_GAMES ? (
              <p data-name="chat-notice" className="text-muted-foreground">
                {CHAT_MEANS}
              </p>
            ) : null}
            {play.isDead || play.stalledAt !== null ? null : (
              <p className="text-muted-foreground">
                {after === "walks" ? walksBack(bot) : staysWhere(bot)} Closing your game gives it
                back too.
              </p>
            )}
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
