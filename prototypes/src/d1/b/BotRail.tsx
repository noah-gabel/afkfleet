// Option B, "Bot rail": the bots themselves are the navigation. A narrow rail holds one tile for each
// bot, + and a gear. The app opens on a bot and always shows one, and everything else is behind the
// gear, where the rail stays.
import { PlusIcon, SettingsIcon } from "lucide-react";
import { useMemo, useState } from "react";
import { useTip } from "../../frame/window";
import { BotPage } from "../../shared/bot/BotPage";
import { StateDot } from "../../shared/bot/StateDot";
import { STATE } from "../../shared/bot/state";
import { BotTile } from "../../shared/icons";
import { PlaceArea } from "../../shared/PlaceList";
import { LinkAccount } from "../../shared/screens/LinkAccount";
import { type AdminPart, type Place, type Shell, ShellContext } from "../../shared/shell";
import { Button, Empty, ScreenTitle } from "../../shared/ui";
import type { Bot } from "../../shared/world/types";
import { editionName, useWorld, waitingFor } from "../../shared/world/world";

export function BotRail() {
  const { world } = useWorld();
  // The bot looked at last; it stays while the gear's area is open.
  const [name, setName] = useState<string | null>(world.bots[0]?.name ?? null);
  const [behindGear, setBehindGear] = useState(false);
  const [place, setPlace] = useState<Place>("accounts");
  const [part, setPart] = useState<AdminPart>("people");
  const [linking, setLinking] = useState(false);
  const shell = useMemo<Shell>(
    () => ({
      openBot: (bot) => {
        setName(bot);
        setBehindGear(false);
      },
      openPlace: (next, nextPart = "people") => {
        setPlace(next);
        setPart(nextPart);
        setBehindGear(true);
      },
      openLink: () => setLinking(true),
    }),
    [],
  );
  const bot = world.bots.find((one) => one.name === name) ?? world.bots[0];
  return (
    <ShellContext value={shell}>
      <div className="flex h-full">
        <Rail
          shown={behindGear ? null : (bot?.name ?? null)}
          gearOpen={behindGear}
          onBot={shell.openBot}
          onGear={() => setBehindGear(true)}
          onAdd={shell.openLink}
        />
        {behindGear ? (
          <PlaceArea name="Settings" place={place} part={part} />
        ) : (
          <main key={bot?.name ?? "none"} className="min-w-0 flex-1 overflow-y-auto p-4">
            {bot === undefined ? (
              <div className="flex min-h-full flex-col justify-center">
                <ScreenTitle className="sr-only">No bots yet</ScreenTitle>
                <Empty
                  title="Your first bot"
                  action={
                    <Button size="lg" onClick={shell.openLink}>
                      Link an account
                    </Button>
                  }
                >
                  Every bot plays with a Minecraft account of its own. Link one, and it gets its
                  tile on the left.
                </Empty>
              </div>
            ) : (
              <BotPage bot={bot} />
            )}
          </main>
        )}
      </div>
      {linking ? <LinkAccount onClose={() => setLinking(false)} onLinked={shell.openBot} /> : null}
    </ShellContext>
  );
}

function Rail({
  shown,
  gearOpen,
  onBot,
  onGear,
  onAdd,
}: {
  /** The bot whose page is open. */
  shown: string | null;
  gearOpen: boolean;
  onBot: (name: string) => void;
  onGear: () => void;
  onAdd: () => void;
}) {
  const { world } = useWorld();
  const tip = useTip();
  const waiting = waitingFor(world);
  const waits = waiting.accounts + waiting.admin;
  return (
    <nav
      aria-label="Bots"
      data-name="rail"
      className="flex w-14 shrink-0 flex-col items-center border-r bg-sidebar text-sidebar-foreground"
    >
      <div className="flex min-h-0 w-full flex-1 flex-col items-center gap-2 overflow-y-auto py-3">
        {world.bots.map((bot) => (
          <RailTile
            key={bot.name}
            bot={bot}
            current={bot.name === shown}
            onOpen={() => onBot(bot.name)}
          />
        ))}
        <button
          type="button"
          data-name="add-bot"
          aria-label="Link an account"
          onClick={onAdd}
          className="inline-flex size-9 shrink-0 items-center justify-center rounded-lg border border-dashed border-input text-muted-foreground hover:bg-accent hover:text-foreground"
          {...tip("Link an account")}
        >
          <PlusIcon aria-hidden className="size-4.5" />
        </button>
      </div>
      <button
        type="button"
        aria-label={waits === 0 ? "Settings" : `Settings, ${waits} waiting for you`}
        data-name="settings-button"
        aria-current={gearOpen ? "page" : undefined}
        onClick={onGear}
        className="relative my-3 inline-flex size-9 shrink-0 items-center justify-center rounded-lg hover:bg-accent aria-[current=page]:bg-accent aria-[current=page]:text-primary"
        {...tip(waits === 0 ? "Settings" : `Settings, ${waits} waiting for you`)}
      >
        <SettingsIcon aria-hidden className="size-5" />
        {waits === 0 ? null : (
          <span
            aria-hidden="true"
            className="absolute top-0.5 right-0.5 size-2.5 rounded-full border-2 border-sidebar bg-primary"
          />
        )}
      </button>
    </nav>
  );
}

function RailTile({ bot, current, onOpen }: { bot: Bot; current: boolean; onOpen: () => void }) {
  const tip = useTip();
  const state = STATE[bot.state].word.toLowerCase();
  return (
    <span className="relative flex w-full justify-center">
      <span
        aria-hidden="true"
        className={`absolute inset-y-1 left-0 w-1 rounded-full ${current ? "bg-primary" : "invisible"}`}
      />
      <button
        type="button"
        data-name="rail-tile"
        aria-label={`${bot.name}, ${state}, ${editionName(bot.edition)}`}
        aria-current={current ? "page" : undefined}
        onClick={onOpen}
        className="relative inline-flex rounded-lg"
        {...tip(`${bot.name}, ${state}`)}
      >
        <BotTile name={bot.name} colour={bot.tile} />
        <StateDot state={bot.state} />
      </button>
    </span>
  );
}
