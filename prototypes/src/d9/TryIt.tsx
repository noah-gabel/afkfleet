// Option C, "Try it": an admin has one of the fleet's bots open the server's sell menu, and sees what the
// bot sees: the menu's title, its slots, the button it would press, and the lines at the side of the
// game's screen. It opens the menu and closes it again; nothing is sold.
import { useState } from "react";
import { useTip } from "../frame/window";
import { SLOTS } from "../shared/bot/Inventory";
import { plural, timeOfDay } from "../shared/format";
import { ItemIcon } from "../shared/icons";
import { useComing } from "../shared/motion/useComing";
import { Button, cx, Panel, Select } from "../shared/ui";
import { itemLook } from "../shared/world/items";
import { serverOf } from "../shared/world/jobs";
import type { Details } from "../shared/world/presets";
import type { ServerId } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { fitOf, type Seen, seenBy, TRIED } from "./seen";
import { botsOn, presetsOf } from "./words";

/** How long opening the menu takes, in real seconds. */
const TAKES = 1.5;

export function TryIt({
  server,
  draft,
  seen,
  onSeen,
  onUse,
}: {
  server: ServerId;
  /** The values as they're filled in now, saved or not. */
  draft: Details;
  seen: Seen | null;
  onSeen: (seen: Seen) => void;
  /** Takes something the bot saw into the form. */
  onUse: (values: Partial<Details>) => void;
}) {
  const { world, act } = useWorld();
  const { name } = serverOf(server);
  const bots = botsOn(world, server);
  const online = bots.filter((bot) => bot.state === "online");
  const [chosen, setChosen] = useState<string | null>(seen?.bot ?? null);
  const bot = online.find((one) => one.name === chosen) ?? online[0];
  const [asked, setAsked] = useState<{ bot: string; command: string; at: number } | null>(null);
  if (asked !== null && world.clock >= asked.at + TAKES * world.speed) {
    const by = bots.find((one) => one.name === asked.bot);
    setAsked(null);
    if (by !== undefined) {
      onSeen(seenBy(by, presetsOf(world).real[server], asked.command, world.clock));
    }
  }
  const why = draft.sell === "" ? "First fill in the command that opens the sell menu." : null;
  return (
    <Panel name="try-it" title="Try it">
      <div className="flex flex-col gap-3">
        {bot === undefined ? (
          <p className="text-muted-foreground">
            {bots.length === 0
              ? `No bot of yours plays on ${name}. One that does can show whether the values fit.`
              : `Start a bot on ${name}: it shows whether the values fit.`}
          </p>
        ) : (
          <>
            <div className="flex flex-wrap items-center gap-2">
              <Select
                label="With"
                value={bot.name}
                onChange={(event) => setChosen(event.target.value)}
              >
                {online.map((one) => (
                  <option key={one.name}>{one.name}</option>
                ))}
              </Select>
              <Button
                data-name="open-sell-menu"
                variant="outline"
                aria-disabled={why !== null || asked !== null}
                className={cx((why !== null || asked !== null) && "opacity-60")}
                onClick={() => {
                  if (why === null && asked === null) {
                    setAsked({ bot: bot.name, command: draft.sell, at: world.clock });
                    act({ type: "tried", server, bot: bot.name });
                  }
                }}
              >
                Open the sell menu now
              </Button>
            </div>
            <output className="text-note text-muted-foreground">
              {asked === null
                ? (why ?? "It opens the menu and closes it again. Nothing is sold.")
                : `${asked.bot} types ${asked.command}…`}
            </output>
          </>
        )}
        {seen === null ? null : <WhatItSaw key={seen.at} seen={seen} draft={draft} onUse={onUse} />}
      </div>
    </Panel>
  );
}

function WhatItSaw({
  seen,
  draft,
  onUse,
}: {
  seen: Seen;
  draft: Details;
  onUse: (values: Partial<Details>) => void;
}) {
  const coming = useComing<HTMLDivElement>();
  const fits = TRIED.map((key) => fitOf(key, draft, seen)?.fits ?? null);
  const wrong = fits.filter((one) => one === false).length;
  const right = fits.filter((one) => one === true).length;
  return (
    <div ref={coming} data-name="what-it-saw" className="relative flex flex-col gap-3 rule-t pt-3">
      <p>
        <span className="font-semibold">What {seen.bot} saw</span>
        <span className="text-muted-foreground"> at {timeOfDay(seen.at)}: </span>
        <span
          data-name="verdict"
          role="status"
          className={cx(
            "font-semibold",
            wrong > 0 ? "tone-warning tone-word" : right > 0 ? "tone-success tone-word" : null,
          )}
        >
          {wrong > 0
            ? `${plural(wrong, "value doesn't", "values don't")} fit`
            : `${plural(right, "value fits", "values fit")}`}
        </span>
      </p>
      {seen.menu === null ? (
        <p className="surface-quiet p-3">
          No menu opened. The server said: “Unknown command”, to{" "}
          <span className="font-mono">{seen.command}</span>.
        </p>
      ) : (
        <Menu menu={seen.menu} presses={draft.button} onPress={(button) => onUse({ button })} />
      )}
      <dl data-name="seen-lines" className="flex flex-col gap-0.5 surface-quiet px-3 py-2">
        {seen.lines.map(({ label, value }) => (
          <div key={label} className="flex justify-between gap-3">
            <dt>{label}</dt>
            <dd className="font-mono text-xs leading-5">{value}</dd>
          </div>
        ))}
      </dl>

      <p className="text-note text-muted-foreground">
        Not tried: the server's answer to a sale, the other commands, and the texts for someone
        else's login. Those would take a real sale, a payment, or a login.
      </p>
    </div>
  );
}

/** What a button of the menu looks like: some item, as servers do it. */
const LOOKS: Readonly<Record<string, string>> = { Back: "Arrow", Close: "Redstone" };

/** The menu's title and slots, as the game shows them. The button it would press has the frame. */
function Menu({
  menu: { title, slots },
  presses,
  onPress,
}: {
  menu: NonNullable<Seen["menu"]>;
  /** The button's name as it's filled in. */
  presses: string;
  onPress: (button: string) => void;
}) {
  const tip = useTip();
  return (
    <div data-name="seen-menu" className="@container flex max-w-[26rem] flex-col gap-1.5">
      <p className="font-semibold">{title}</p>
      <div className={SLOTS}>
        {slots.map((button, at) => {
          const key = `slot ${at}`;
          return button === null ? (
            <span
              key={key}
              data-name="item-slot"
              className="relative block aspect-square surface-slot-empty"
            />
          ) : (
            <button
              key={key}
              type="button"
              data-name="menu-button"
              aria-label={`The button ${button}${button === presses ? ", which it presses" : ": use it to sell"}`}
              aria-pressed={button === presses}
              onClick={() => onPress(button)}
              {...tip(button, "top")}
              className="relative flex aspect-square items-center justify-center surface-slot motion-fade hover:bg-accent aria-pressed:border-2 aria-pressed:border-primary"
            >
              <ItemIcon item={itemLook(LOOKS[button] ?? "Emerald")} className="size-3/5" />
            </button>
          );
        })}
      </div>
      <p className="text-note text-muted-foreground">
        {slots.includes(presses)
          ? `It would press “${presses}”, the one with the frame.`
          : "It finds no button to press. Press the one that sells, to use it."}
      </p>
    </div>
  );
}
