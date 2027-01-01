// The head of a bot's page: who it is, how it is and where it plays, with playing as it and Stop.
import { useState } from "react";
import { useControls, useManages } from "../../frame/rights";
import { ChangeServer } from "../../today/ChangeServer";
import { useActivity } from "../activity";
import { BotTile } from "../icons";
import { Badge, cx, ScreenTitle, StatusLine } from "../ui";
import { isLost } from "../world/facts";
import { serverNameOf } from "../world/jobs";
import type { Bot } from "../world/types";
import { isNotYet } from "../world/viewing";
import { useWorld } from "../world/world";
import { PowerButton, RestartButton } from "./PowerButton";
import { isUnfinished, stateOf, stateSince } from "./state";

/** Who it is, how it is and where it plays, with playing as it and Stop. */
export function BotHeader({
  bot,
  dense = false,
}: {
  bot: Bot;
  /** In two lines, where a small window has other things to show. */
  dense?: boolean;
}) {
  const { world } = useWorld();
  const controls = useControls()(bot);
  const manages = useManages()(bot);
  const { presets, setup, bedrock } = useActivity();
  /** Stop or Restart was pressed while somebody plays as it: whose game that ends is said first. */
  const [ends, setEnds] = useState<"stop" | "restart" | null>(null);
  const asks = (what: "stop" | "restart") => ({
    isOpen: ends === what,
    toggle: () => setEnds(ends === what ? null : what),
  });
  const isNew = isUnfinished(bot);
  const { word, tone } = stateOf(bot, isLost(world));
  const since = stateSince(bot, world.clock);
  const [moving, setMoving] = useState(false);
  return (
    <header
      data-name="bot-header"
      data-key="bot-header"
      className={cx(
        "flex flex-wrap items-center gap-x-3 gap-y-2 surface-card pad-card",
        dense && "py-2!",
      )}
    >
      <BotTile name={bot.name} colour={bot.tile} size={dense ? "md" : "lg"} />
      <div
        className={cx(
          "flex min-w-0 flex-1 basis-56",
          dense ? "flex-wrap items-center gap-x-3" : "flex-col gap-0.5",
        )}
      >
        <div className="flex flex-wrap items-center gap-2">
          <ScreenTitle className={dense ? "font-mono text-lg!" : "font-mono"}>
            {bot.name}
          </ScreenTitle>
          <bedrock.Edition bot={bot} />
          {bot.sharedBy === null ? null : (
            <Badge>
              {bot.byRole
                ? `${bot.sharedBy}'s, you manage it as an Admin`
                : `Shared by ${bot.sharedBy}`}
            </Badge>
          )}
        </div>
        <div
          className={cx(
            "flex flex-wrap items-center gap-x-2 gap-y-0.5",
            // Others come and go in it, and longer words would take a line of their own by themselves.
            dense && bot.gives === true && "basis-full",
          )}
        >
          <StatusLine tone={tone}>{word}</StatusLine>
          <span className="text-muted-foreground">
            {since}
            {isNew ? null : (
              <>
                {since === "" ? "" : " · "}
                {manages && bot.state !== "taken" && !isLost(world) ? (
                  <button
                    type="button"
                    data-name="change-server-button"
                    aria-label={`${serverNameOf(bot)}: let it play somewhere else`}
                    onClick={() => setMoving(true)}
                    className="rounded-sm underline decoration-dotted underline-offset-4 hover:text-foreground"
                  >
                    {serverNameOf(bot)}
                  </button>
                ) : (
                  serverNameOf(bot)
                )}
              </>
            )}
          </span>
        </div>
        {isNew ? null : <presets.Line bot={bot} />}
      </div>
      {isNew ? null : controls ? (
        <div className="flex flex-wrap gap-2">
          {manages || isNotYet(bot) ? (
            // Where nobody can play as it, it's said there: "Manage" wouldn't help.
            <setup.PlayAs bot={bot} />
          ) : bot.state === "taken" ? null : (
            <p
              data-name="play-needs-manage"
              className="max-w-52 self-center text-note text-muted-foreground"
            >
              To play as {bot.name} you need Manage. {whoCan(bot)} can give it to you.
            </p>
          )}
          <PowerButton bot={bot} asks={asks("stop")} />
          <RestartButton bot={bot} asks={asks("restart")} />
        </div>
      ) : (
        <p data-name="only-view" className="max-w-60 text-note text-muted-foreground">
          You can see how {bot.name} is, but not control it. {whoCan(bot)} can change that.
        </p>
      )}
      {moving ? <ChangeServer bot={bot} onClose={() => setMoving(false)} /> : null}
      {ends !== null && controls && bot.state === "taken" ? (
        <setup.EndsGame key={ends} bot={bot} what={ends} onDone={() => setEnds(null)} />
      ) : null}
    </header>
  );
}

/** Who can give somebody a right on `bot`. */
const whoCan = ({ sharedBy }: Bot): string => sharedBy ?? "Its owner";
