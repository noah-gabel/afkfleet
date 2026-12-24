// "Set up like …": one of the person's other bots' whole setup in one step, and one step back. A bot's
// spot is left out, since two bots can't stand on it; what the bot's server can't do isn't taken over.
import { CopyIcon } from "lucide-react";
import { useState } from "react";
import { useActivity } from "../../shared/activity";
import { BotTile } from "../../shared/icons";
import { usePreset } from "../../shared/preset";
import { Sheet } from "../../shared/Sheet";
import { Button, Rows } from "../../shared/ui";
import { serverOf } from "../../shared/world/jobs";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";

export function SetUpLike({
  bot,
  summary,
  needsPreset,
  onTake,
}: {
  bot: Bot;
  /** What another bot does, in one line. */
  summary: (other: Bot) => string;
  needsPreset: (other: Bot) => boolean;
  onTake: (other: Bot) => void;
}) {
  const { world } = useWorld();
  const activity = useActivity();
  const preset = usePreset()(bot);
  const [open, setOpen] = useState(false);
  const others = world.bots.filter((one) => one.name !== bot.name && one.sharedBy === null);
  if (others.length === 0) {
    return null;
  }
  return (
    <>
      <Button data-name="set-up-like" variant="ghost" size="sm" onClick={() => setOpen(true)}>
        <CopyIcon aria-hidden />
        Set up like …
      </Button>
      {open ? (
        <Sheet
          name="set-up-like-window"
          title={`Set up ${bot.name} like …`}
          onClose={() => setOpen(false)}
        >
          <p className="text-muted-foreground">
            It then does everything the other bot does. Its spot stays its own.
          </p>
          <Rows>
            {others.map((other) => {
              const why =
                preset === "on" || !needsPreset(other)
                  ? null
                  : preset === "off"
                    ? `Needs the ${serverOf(bot.server).name} preset, which is off for you.`
                    : `Needs a preset, and ${serverOf(bot.server).name} has none.`;
              return (
                <li key={other.name}>
                  <button
                    type="button"
                    data-name="set-up-like-choice"
                    disabled={why !== null}
                    onClick={() => {
                      onTake(other);
                      setOpen(false);
                    }}
                    className="flex w-full items-center gap-3 p-3 text-left -outline-offset-2 hover:bg-accent disabled:opacity-60 disabled:hover:bg-transparent"
                  >
                    <BotTile name={other.name} colour={other.tile} />
                    <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                      <span className="font-mono font-semibold">{other.name}</span>
                      <span className="font-semibold">{activity?.name(other)}</span>
                      <span className="text-note text-muted-foreground">
                        {why ?? summary(other)}
                      </span>
                    </span>
                  </button>
                </li>
              );
            })}
          </Rows>
        </Sheet>
      ) : null}
    </>
  );
}

/** That `bot` was just set up like another one, and the way back until something else changes. */
export function SetUpLikeNote({ bot }: { bot: Bot }) {
  const { act } = useWorld();
  const from = bot.turns?.before?.from;
  return from === undefined ? null : (
    <div
      data-name="set-up-like-note"
      className="flex flex-wrap items-center gap-x-3 rounded-md bg-muted px-2.5 py-1"
    >
      <span className="min-w-0 flex-1">
        Set up like <span className="font-mono">{from}</span>.
      </span>
      <Button
        variant="link"
        size="sm"
        className="px-0!"
        onClick={() => act({ type: "set-up-back", bot: bot.name })}
      >
        Take it back
      </Button>
    </div>
  );
}
