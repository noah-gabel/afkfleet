// Which preset a bot goes by: the one that ships, one of the person's own, or one somebody shared. What the
// bot types then is said before it's taken.
import { PlusIcon } from "lucide-react";
import { useState } from "react";
import { capital } from "../shared/format";
import { Sheet } from "../shared/Sheet";
import { useShell } from "../shared/shell";
import { Button, ChoiceCard } from "../shared/ui";
import { playsThere, serverNameOf } from "../shared/world/jobs";
import { goesBy } from "../shared/world/known";
import type { OwnPreset } from "../shared/world/presets";
import { newsFor } from "../shared/world/servers";
import type { Bot, World } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { newScreen } from "./screens";
import { Changes } from "./WhoUses";
import { broughtBy, presetsOf, restsWithout, together } from "./words";

/** The presets of people that `bot` could go by, the person's own first. */
export const offeredTo = (world: World, bot: Bot): readonly OwnPreset[] =>
  presetsOf(world)
    .own.filter((one) => playsThere(one, bot) && (one.owner === world.me || one.shared))
    .toSorted((one, other) => Number(other.owner === world.me) - Number(one.owner === world.me));

export function PickSheet({ bot, onClose }: { bot: Bot; onClose: () => void }) {
  const { world, act } = useWorld();
  const { openServer } = useShell();
  const { shipped } = presetsOf(world);
  const name = serverNameOf(bot);
  const by = goesBy(world, bot);
  const now = by.what === "own" || by.what === "deleted" ? by.pick.id : null;
  const [chosen, setChosen] = useState<string | null>(now);
  const offered = offeredTo(world, bot);
  const rests = restsWithout(bot);
  const ships = shipped[bot.server];
  const preset = offered.find((one) => one.id === chosen) ?? null;
  // One that's kept in an older version can be taken as it is now.
  const catchesUp = chosen === now && newsFor(world, bot) !== null;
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
          about={`No preset ships for ${name}. ${
            rests === ""
              ? "Its job goes on, without selling or paying out."
              : `${capital(rests)} will wait.`
          }`}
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
      {/* What it goes by now stands here too, also where nobody can pick it any more. */}
      {now !== null && !offered.some((one) => one.id === now) && "pick" in by ? (
        <ChoiceCard
          title={by.pick.name}
          about={
            by.what === "deleted"
              ? `${by.pick.owner} deleted it. ${bot.name} keeps the version it has.`
              : `${by.pick.owner}'s, and not shared. ${bot.name} goes by it now.`
          }
          chosen={chosen === now}
          onChoose={() => setChosen(now)}
        />
      ) : null}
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
        <p className="text-muted-foreground">
          {now === null
            ? `Nobody has made one for ${name} yet.`
            : `There's no other one for ${name}.`}
        </p>
      ) : null}
      <Button
        data-name="new-preset"
        variant="outline"
        size="sm"
        className="self-start"
        onClick={() => openServer(newScreen(bot.server))}
      >
        <PlusIcon aria-hidden />
        New preset for {name}
      </Button>
    </Sheet>
  );
}
