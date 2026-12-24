// What a bot's own screens say of the preset it goes by: which one and how to use another, that its owner
// changed it, that the job waits since the server isn't as the preset says, and that a payout's answer wasn't
// one it knows. Everybody reads the same sentences; only who can do something about it gets the button.
import { ChevronRightIcon, PlusIcon, TriangleAlertIcon } from "lucide-react";
import { type ReactNode, useState } from "react";
import { whenOf } from "../d3/a/Fault";
import { useControls, useManages } from "../frame/rights";
import { useAppWindow } from "../frame/window";
import { heldWords, whoFixes } from "../shared/bot/Problem";
import { amount } from "../shared/format";
import { Moves } from "../shared/motion/Moves";
import { Sheet } from "../shared/Sheet";
import { useShell } from "../shared/shell";
import { Button, ChoiceCard, Panel } from "../shared/ui";
import { serverOf } from "../shared/world/jobs";
import { differs, type OwnPreset } from "../shared/world/presets";
import { fixerOf, newsFor } from "../shared/world/servers";
import type { Bot, World } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { CopyOut } from "./CopyOut";
import { Differences } from "./Differences";
import { editScreen, newScreen, ownScreen, shippedScreen } from "./screens";
import { Changes } from "./WhoUses";
import { broughtBy, ofWhom, presetsOf, together } from "./words";

/** The preset somebody picked for `bot`. */
const pickedFor = (world: World, bot: Bot): OwnPreset | undefined => {
  const { picks, own } = presetsOf(world);
  return own.find((one) => one.id === picks[bot.name]?.id);
};

/** Whether `bot` still goes by an older version of the preset picked for it. */
const isOlder = (world: World, bot: Bot): boolean => {
  const pick = presetsOf(world).picks[bot.name];
  const preset = pickedFor(world, bot);
  return (
    pick !== undefined && preset !== undefined && differs(preset.details, pick.details).length > 0
  );
};

/** The presets of people that `bot` could go by, the person's own first. */
const offeredTo = (world: World, bot: Bot): readonly OwnPreset[] =>
  presetsOf(world)
    .own.filter((one) => one.server === bot.server && (one.owner === world.me || one.shared))
    .toSorted((one, other) => Number(other.owner === world.me) - Number(one.owner === world.me));

/** On a bot's page: which preset it goes by; with Manage also the way to another one. */
export function PresetLine({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const { openServer } = useShell();
  const manages = useManages()(bot);
  const [choosing, setChoosing] = useState(false);
  const picked = pickedFor(world, bot);
  const ships = presetsOf(world).shipped[bot.server] !== undefined;
  const { name } = serverOf(bot.server);
  const link = (label: string, screen: string) => (
    <button
      type="button"
      data-name="bot-preset"
      onClick={() => openServer?.(screen)}
      className="flex items-center gap-0.5 rounded-sm text-left underline-offset-4 hover:text-foreground hover:underline"
    >
      {label}
      <ChevronRightIcon aria-hidden className="size-3.5" />
    </button>
  );
  return (
    <div className="flex flex-wrap items-center gap-x-3 text-note text-muted-foreground">
      {picked !== undefined ? (
        link(
          `Preset: ${picked.name} (${picked.owner === world.me ? "yours" : `by ${picked.owner}`}${isOlder(world, bot) ? ", an older version" : ""})`,
          ownScreen(picked.id),
        )
      ) : ships ? (
        link(`Preset: ${name} (shipped)`, shippedScreen(bot.server))
      ) : (
        <span data-name="bot-preset">Preset: none</span>
      )}
      {manages ? (
        <Button
          data-name="use-another"
          variant="link"
          size="sm"
          className="h-auto px-0!"
          onClick={() => setChoosing(true)}
        >
          {picked === undefined && !ships ? "Use one" : "Use another"}
        </Button>
      ) : null}
      {choosing ? <PickSheet bot={bot} onClose={() => setChoosing(false)} /> : null}
    </div>
  );
}

/** Which preset the bot goes by. What it types then is said before it's taken. */
function PickSheet({ bot, onClose }: { bot: Bot; onClose: () => void }) {
  const { world, act } = useWorld();
  const { openServer } = useShell();
  const { note } = useAppWindow();
  const { shipped } = presetsOf(world);
  const { name } = serverOf(bot.server);
  const now = pickedFor(world, bot)?.id ?? null;
  const [chosen, setChosen] = useState<string | null>(now);
  const offered = offeredTo(world, bot);
  const ships = shipped[bot.server];
  const preset = offered.find((one) => one.id === chosen) ?? null;
  // One that's kept in an older version can be taken as it is now.
  const catchesUp = chosen === now && isOlder(world, bot);
  const label = preset?.name ?? (ships === undefined ? "no preset" : `${name} (shipped)`);
  return (
    <Sheet
      name="pick-preset"
      title={`${bot.name}'s preset`}
      onClose={onClose}
      {...(chosen === now && !catchesUp
        ? {}
        : {
            footer: (
              <div data-name="pick-means" className="flex flex-col gap-2.5">
                <p>
                  <Changes bot={bot} preset={preset} />
                </p>
                <Button
                  data-name="use-this"
                  className="self-start"
                  onClick={() => {
                    act({ type: "pick-preset", bot: bot.name, id: chosen });
                    note(`${bot.name} goes by ${label} now.`);
                    onClose();
                  }}
                >
                  {catchesUp ? "Take the new version" : `Use it on ${bot.name}`}
                </Button>
              </div>
            ),
          })}
    >
      <p className="text-muted-foreground">
        What {bot.name} types on {name}, and how it reads the answers.
      </p>
      {ships === undefined ? (
        <ChoiceCard
          title="None"
          about={`No preset ships for ${name}. Its job goes on, without selling or paying out.`}
          chosen={chosen === null}
          onChoose={() => setChosen(null)}
        />
      ) : (
        <ChoiceCard
          title={`${name} (shipped)`}
          about={`Comes with afkfleet, and new versions with it. Brings ${together(broughtBy(ships.details))}.`}
          chosen={chosen === null}
          onChoose={() => setChosen(null)}
        />
      )}
      {offered.map((one) => (
        <ChoiceCard
          key={one.id}
          title={one.name}
          about={`${one.owner === world.me ? "Yours" : `Shared by ${one.owner}`}. Brings ${together(broughtBy(one.details))}.`}
          chosen={chosen === one.id}
          onChoose={() => setChosen(one.id)}
        />
      ))}
      {offered.length === 0 ? (
        <p className="text-muted-foreground">Nobody has made one for {name} yet.</p>
      ) : null}
      <Button
        data-name="new-preset"
        variant="outline"
        size="sm"
        className="self-start"
        onClick={() => openServer?.(newScreen(bot.server))}
      >
        <PlusIcon aria-hidden />
        New preset for {name}
      </Button>
    </Sheet>
  );
}

/** The owner of the bot's preset changed it. The bot keeps the old one until someone with Manage accepts. */
export function PresetNews({ bot }: { bot: Bot }) {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  const manages = useManages()(bot);
  const news = newsFor(world, bot);
  const pick = presetsOf(world).picks[bot.name];
  if (news === null || pick === undefined || !manages) {
    return null;
  }
  const { preset, keys } = news;
  return (
    <Panel name="preset-changed" title={`${preset.owner}'s preset has changed`}>
      <p className="text-muted-foreground">
        {bot.name} goes by the old version of “{preset.name}” until you accept.
      </p>
      <Moves as="ul" className="rule-y">
        {keys.map((key) => (
          <li key={key} className="py-2.5">
            <Differences
              of={key}
              one={{ label: "Now", value: pick.details[key] }}
              other={{ label: "New", value: preset.details[key] }}
            />
          </li>
        ))}
      </Moves>
      <div className="flex flex-wrap gap-2">
        <Button
          data-name="accept-change"
          size="sm"
          onClick={() => {
            act({ type: "answer-change", bot: bot.name, takes: true });
            note(`${bot.name} goes by the new version from its next turn on.`);
          }}
        >
          Accept
        </Button>
        <Button
          data-name="keep-old"
          variant="outline"
          size="sm"
          onClick={() => {
            act({ type: "answer-change", bot: bot.name, takes: false });
            note(`${bot.name} keeps the old version. You're asked again after the next change.`);
          }}
        >
          Keep the old one
        </Button>
      </div>
    </Panel>
  );
}

function Alert({ name, children }: { name: string; children: ReactNode }) {
  return (
    <div data-name={name} role="status" className="flex items-start gap-2 surface-alert">
      <TriangleAlertIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
      <div className="flex min-w-0 flex-1 flex-col gap-2">{children}</div>
    </div>
  );
}

/** On its job: the server isn't as its preset says. It waits, and goes on by itself once that fits again. */
export function HeldJob({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const held = bot.turns?.held;
  const words = heldWords(bot, world);
  if (held == null || words === null || bot.state !== "online") {
    return null;
  }
  const fixer = fixerOf(world, bot, held.misfit.key);
  const { name } = serverOf(bot.server);
  return (
    <Alert name="held-job">
      <p>
        <span className="font-semibold">{words}</span> The job waits, and goes on by itself once
        that's put right. {whoFixes(bot, world)}
      </p>
      <div className="flex flex-wrap items-center gap-2">
        {fixer.who === "me" ? (
          <PutItRight bot={bot} variant="default" />
        ) : (
          <CopyOut
            name="tell-who-fixes"
            label="Copy what to tell them"
            text={`${bot.name} on ${name}: ${words} ${whenOf(held.at)}`}
          />
        )}
      </div>
    </Alert>
  );
}

/** Leads to the value that has to be put right, for who can do that. */
export function PutItRight({ bot, variant }: { bot: Bot; variant: "default" | "outline" }) {
  const { world } = useWorld();
  const { openServer } = useShell();
  const key = bot.turns?.held?.misfit.key;
  const fixer = key === undefined ? null : fixerOf(world, bot, key);
  if (key === undefined || fixer === null || fixer.who !== "me" || !("preset" in fixer)) {
    return null;
  }
  const { preset } = fixer;
  return (
    <Button
      data-name="put-it-right"
      variant={variant}
      size="sm"
      onClick={() =>
        openServer?.(
          "own" in preset ? editScreen(preset.own, key) : shippedScreen(preset.server, key),
        )
      }
    >
      Put it right
    </Button>
  );
}

/** A payout went out, and nobody knows whether it arrived. It's never sent again by itself. */
export function UnsurePayout({ bot }: { bot: Bot }) {
  const { world, act } = useWorld();
  const { openServer } = useShell();
  const manages = useManages()(bot);
  const controls = useControls()(bot);
  const unsure = bot.turns?.unsure;
  if (unsure == null) {
    return null;
  }
  const { name } = serverOf(bot.server);
  const fixer = fixerOf(world, bot, "paid");
  const again =
    fixer.who === "me"
      ? "The next one stops here too, until the preset knows this answer."
      : fixer.who === "admin"
        ? "The next one stops here too, until an admin adds this answer to the preset."
        : `The next one stops here too, until ${fixer.who} adds this answer to the preset.`;
  const answer = (arrived: boolean) => act({ type: "payout-answered", bot: bot.name, arrived });
  return (
    <Alert name="unsure-payout">
      <p>
        <span className="font-semibold">
          It paid, but the server's answer wasn't one this preset knows. It won't pay again until{" "}
          {manages ? "you say" : "someone with Manage says"} so.
        </span>{" "}
        {unsure.left ? "It's left stopped. " : ""}The rest of its job goes on.
      </p>
      {manages ? (
        <>
          <p data-name="unsure-said" className="text-note text-muted-foreground">
            {whenOf(unsure.at)}: {amount(unsure.money)} to{" "}
            <span className="font-mono">{unsure.to}</span>. {name} said: “{unsure.said}”
          </p>
          <div className="flex flex-wrap items-center gap-2">
            <Button data-name="it-arrived" size="sm" onClick={() => answer(true)}>
              It arrived: go on
            </Button>
            {unsure.left ? null : (
              <Button
                data-name="leave-stopped"
                variant="outline"
                size="sm"
                onClick={() => answer(false)}
              >
                Leave it stopped
              </Button>
            )}
            {fixer.who === "me" && "preset" in fixer ? (
              <Button
                data-name="add-the-answer"
                variant="link"
                size="sm"
                onClick={() =>
                  openServer?.(
                    "own" in fixer.preset
                      ? editScreen(fixer.preset.own, "paid")
                      : shippedScreen(fixer.preset.server, "paid"),
                  )
                }
              >
                Add this answer to the preset
              </Button>
            ) : (
              <CopyOut
                name="tell-who-fixes"
                label="Copy what to tell them"
                text={`${name} answers a payout in other words now: “${unsure.said}”`}
              />
            )}
          </div>
          <p className="text-note text-muted-foreground">{again}</p>
        </>
      ) : controls ? (
        <p className="text-note text-muted-foreground">
          Only someone with Manage sees who was paid, and can say whether it arrived.
        </p>
      ) : null}
    </Alert>
  );
}

/** What can be done for a bot that goes by no preset. */
export function NoneYet({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const { openServer } = useShell();
  const manages = useManages()(bot);
  const [choosing, setChoosing] = useState(false);
  const offered = offeredTo(world, bot);
  const { name } = serverOf(bot.server);
  if (!manages) {
    return <p className="text-muted-foreground">Someone with Manage can put one on {bot.name}.</p>;
  }
  return (
    <div className="flex flex-wrap gap-2">
      {offered.length === 0 ? null : (
        <Button
          data-name="use-a-preset"
          variant="outline"
          size="sm"
          onClick={() => setChoosing(true)}
        >
          Use {offered.length === 1 && offered[0] !== undefined ? ofWhom(world, offered[0]) : "one"}
        </Button>
      )}
      <Button
        data-name="new-preset"
        variant="outline"
        size="sm"
        onClick={() => openServer?.(newScreen(bot.server))}
      >
        <PlusIcon aria-hidden />
        New preset for {name}
      </Button>
      {choosing ? <PickSheet bot={bot} onClose={() => setChoosing(false)} /> : null}
    </div>
  );
}
