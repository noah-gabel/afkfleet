// The bots that go by a preset, of those the person may see: a name leads to its page. Where they have
// Manage they can put it on another bot right here, as on the bot's page.
import { useState } from "react";
import { useManages } from "../frame/rights";
import { BotTile } from "../shared/icons";
import { Moves } from "../shared/motion/Moves";
import { useShell } from "../shared/shell";
import { Button, Panel } from "../shared/ui";
import { playsThere, serverNameOf, serverOf, serverOfPreset } from "../shared/world/jobs";
import { goesBy, knownTo } from "../shared/world/known";
import { differs, type OwnPreset } from "../shared/world/presets";
import type { Bot, ServerId } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { Confirm } from "./Confirm";
import { goByOwn, goByShipped, otherCommands, presetsOf, together } from "./words";

export function WhoUses({
  server,
  preset,
  isGone = false,
}: {
  server: ServerId;
  preset: OwnPreset | null;
  /** It's deleted, so it stands on no other bot any more. */
  isGone?: boolean;
}) {
  const { world } = useWorld();
  const { name } = preset === null ? serverOf(server) : serverOfPreset(preset);
  const there = world.bots.filter((bot) =>
    preset === null ? bot.server === server : playsThere(preset, bot),
  );
  const using = preset === null ? goByShipped(world, server) : goByOwn(world, preset.id);
  // Nobody but its owner can put one on a bot that isn't shared, or that's deleted.
  const isOffered = preset !== null && !isGone && (preset.shared || preset.owner === world.me);
  return (
    <Panel name="who-uses-it" title="Who uses it">
      <p className="mb-1 text-muted-foreground">
        {preset === null
          ? `Every bot on ${name} for which nobody picked another preset. Of those you can see:`
          : !isOffered
            ? `Of the bots you can see, these ${isGone ? "keep" : "use"} it:`
            : there.length === 0
              ? `None of your bots plays on ${name}, so none can use it yet.`
              : `Your bots on ${name}:`}
      </p>
      {preset === null && using.length === 0 ? <p>None.</p> : null}
      <Moves as="ul" className="-mb-1 rule-y">
        {(isOffered ? there : using).map((bot) => (
          <Row key={bot.name} bot={bot} preset={preset} uses={using.includes(bot)} />
        ))}
      </Moves>
    </Panel>
  );
}

function Row({ bot, preset, uses }: { bot: Bot; preset: OwnPreset | null; uses: boolean }) {
  const { world, act } = useWorld();
  const { openBot } = useShell();
  const manages = useManages()(bot);
  const [asks, setAsks] = useState(false);
  const by = goesBy(world, bot);
  return (
    <li data-name="uses-it" className="flex flex-wrap items-center gap-x-3 gap-y-1.5 py-2">
      <BotTile name={bot.name} colour={bot.tile} size="sm" />
      <button
        type="button"
        onClick={() => openBot(bot.name)}
        className="rounded-sm font-mono font-semibold underline-offset-4 hover:underline"
      >
        {bot.name}
      </button>
      {preset === null ? null : (
        <span className="min-w-0 flex-1 text-note text-muted-foreground">
          {uses
            ? "uses it"
            : by.what === "none"
              ? "has none"
              : by.what === "shipped"
                ? `uses ${serverNameOf(bot)} (shipped)`
                : `uses ${by.pick.name}`}
        </span>
      )}
      {preset === null || uses || !manages ? null : (
        <Button
          data-name="use-it-here"
          variant="outline"
          size="sm"
          aria-label={`Use it on ${bot.name}`}
          aria-expanded={asks}
          onClick={() => setAsks(!asks)}
        >
          Use it
        </Button>
      )}
      {asks && preset !== null ? (
        <Confirm
          name="use-it-asks"
          yes={`Use it on ${bot.name}`}
          onNo={() => setAsks(false)}
          onYes={() => {
            setAsks(false);
            act({ type: "pick-preset", bot: bot.name, id: preset.id });
          }}
        >
          <Changes bot={bot} preset={preset} />
        </Confirm>
      ) : null}
    </li>
  );
}

/** What's different for `bot` once it goes by `preset`; null is the one of its server. */
export function Changes({ bot, preset }: { bot: Bot; preset: OwnPreset | null }) {
  const { world } = useWorld();
  const presets = presetsOf(world);
  const before = knownTo(world, bot);
  const now = preset?.details ?? knownTo({ ...world, presets: { ...presets, picks: {} } }, bot);
  const commands = otherCommands(now, before);
  const isOfAnother = preset !== null && preset.owner !== world.me;
  return (
    <>
      {commands.length > 0
        ? `From its next turn on ${bot.name} types ${together(commands)}. `
        : differs(now, before).length > 0
          ? `${bot.name} types the same commands as now, and reads some things in another way. `
          : `Nothing changes for ${bot.name} now: the values are the same. `}
      {preset === null
        ? presets.shipped[bot.server] === undefined
          ? "It goes by no preset then."
          : "It then has every new version by itself."
        : isOfAnother
          ? `${preset.owner} made it, not afkfleet. What ${preset.owner} changes later reaches ${bot.name} only when you accept it.`
          : "It's your own preset, and your own responsibility."}
    </>
  );
}
