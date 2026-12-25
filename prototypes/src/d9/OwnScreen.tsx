// A preset somebody of the fleet made, on a screen of its own: its owner changes it, shares it, and is told
// when the original of a copy changed. They can delete it too (D9-10). Everybody else who may see it reads it,
// also what a bot still has of one that's deleted.
import { PencilIcon, Trash2Icon } from "lucide-react";
import { useState } from "react";
import { useAppWindow } from "../frame/window";
import { Moves } from "../shared/motion/Moves";
import { useShell } from "../shared/shell";
import { Badge, Button, Panel, ScreenHead } from "../shared/ui";
import { serverOf } from "../shared/world/jobs";
import type { DetailKey, OwnPreset } from "../shared/world/presets";
import { asTitle, changedInOriginal, losesIt } from "../shared/world/servers";
import { useWorld } from "../shared/world/world";
import { Confirm } from "./Confirm";
import { Differences } from "./Differences";
import { SuggestedReplies } from "./SuggestedReplies";
import { editScreen, LIST } from "./screens";
import { Values } from "./Values";
import { VersionCheck } from "./VersionCheck";
import { WhoUses } from "./WhoUses";
import { broughtBy, ofWhom, presetsOf, restsWithout, together } from "./words";

export function OwnScreen({
  preset,
  isGone,
  focus,
}: {
  preset: OwnPreset;
  /** Its owner deleted it: this is what a bot here still has of it. */
  isGone: boolean;
  /** The value the person came for. */
  focus: DetailKey | null;
}) {
  const { world } = useWorld();
  const { openServer } = useShell();
  const [deletes, setDeletes] = useState(false);
  const isMine = preset.owner === world.me;
  const server = serverOf(preset.server);
  const brings = broughtBy(preset.details);
  return (
    <div data-name="own-preset">
      <Moves className="flex flex-col gap-cards">
        <ScreenHead title={preset.name}>
          {isMine ? (
            <div className="flex flex-wrap gap-2">
              <Button
                data-name="change-preset"
                variant="outline"
                onClick={() => openServer?.(editScreen(preset.id))}
              >
                <PencilIcon aria-hidden />
                Change it
              </Button>
              <Button
                data-name="delete-preset"
                variant="outline"
                aria-expanded={deletes}
                onClick={() => setDeletes(!deletes)}
              >
                <Trash2Icon aria-hidden />
                Delete
              </Button>
            </div>
          ) : null}
        </ScreenHead>
        {deletes ? <Deleting key="deletes" preset={preset} onNo={() => setDeletes(false)} /> : null}
        <div data-key="about" className="flex flex-col gap-1">
          <p className="flex flex-wrap items-center gap-2">
            <Badge strong={isMine}>
              {isMine ? "Yours" : isGone ? `Deleted by ${preset.owner}` : `By ${preset.owner}`}
            </Badge>
            <span>
              {brings.length === 0
                ? `For ${server.name}. Nothing is filled in yet.`
                : `For ${server.name}: ${together(brings)}.`}
            </span>
          </p>
          <p className="flex flex-wrap gap-x-3 text-note text-muted-foreground">
            <span>
              {isMine
                ? "The commands in it are your own responsibility: your bots type them."
                : isGone
                  ? `${preset.owner} deleted it, so nobody can change it any more. This is what a bot here still has of it.`
                  : `${preset.owner} made it, and only ${preset.owner} can change it. It doesn't come with afkfleet.`}
            </span>
            <VersionCheck server={preset.server} />
          </p>
        </div>
        <Original preset={preset} />
        {isMine ? <Sharing preset={preset} /> : null}
        <WhoUses server={preset.server} preset={preset} isGone={isGone} />
        <Values
          details={preset.details}
          focus={focus}
          extra={(key) =>
            key === "paid" ? <SuggestedReplies preset={{ own: preset.id }} /> : null
          }
        />
      </Moves>
    </div>
  );
}

/** Before the delete: what it means for each bot, by name where it's the person's own doing. */
function Deleting({ preset, onNo }: { preset: OwnPreset; onNo: () => void }) {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  const { openServer } = useShell();
  const { name } = serverOf(preset.server);
  const mine = losesIt(world, preset);
  const names = mine.map((bot) => bot.name);
  const hasShipped = presetsOf(world).shipped[preset.server] !== undefined;
  return (
    <Confirm
      name="delete-asks"
      yes="Delete it"
      onNo={onNo}
      onYes={() => {
        act({ type: "delete-preset", id: preset.id });
        note(`“${preset.name}” is deleted.`);
        openServer?.(LIST, true);
      }}
    >
      {mine.length === 0
        ? "You've put it on no bot. "
        : hasShipped
          ? `${together(names)} ${names.length === 1 ? "goes" : "go"} back to the ${name} preset. `
          : mine
              .map((bot) => {
                const rests = restsWithout(bot);
                return rests === ""
                  ? `${bot.name} goes by no preset then: this server has none. `
                  : `${bot.name}: ${rests} will wait: this server has no preset. `;
              })
              .join("")}
      {preset.shared ? "Other people's bots keep the version they accepted. " : ""}A deleted preset
      can't be brought back.
    </Confirm>
  );
}

/** The preset this is a copy of has changed: its owner takes over what they want, value by value. */
function Original({ preset }: { preset: OwnPreset }) {
  const { world, act } = useWorld();
  const changed = preset.owner === world.me ? changedInOriginal(world, preset) : null;
  if (changed === null) {
    return null;
  }
  const { name } = serverOf(preset.server);
  return (
    <Panel name="original-changed" title={`The ${name} preset has changed`}>
      <p className="mb-1 text-muted-foreground">
        Your copy doesn't change by itself. Take over what you want.
      </p>
      <Moves as="ul" className="-mb-1 rule-y">
        {changed.keys.map((key) => (
          <li key={key} data-name="original-value" className="flex flex-col gap-2 py-2.5">
            <Differences
              of={key}
              one={{ label: "Yours", value: preset.details[key] }}
              other={{ label: `${name} now`, value: changed.now[key] }}
            />
            <div className="flex flex-wrap gap-2">
              <Button
                data-name="take-over-value"
                variant="outline"
                size="sm"
                aria-label={`Take it over: ${asTitle(key)}`}
                onClick={() => act({ type: "take-over", id: preset.id, key, takes: true })}
              >
                Take it over
              </Button>
              <Button
                data-name="leave-mine"
                variant="ghost"
                size="sm"
                aria-label={`Leave mine: ${asTitle(key)}`}
                onClick={() => act({ type: "take-over", id: preset.id, key, takes: false })}
              >
                Leave mine
              </Button>
            </div>
          </li>
        ))}
      </Moves>
    </Panel>
  );
}

function Sharing({ preset }: { preset: OwnPreset }) {
  const { world, act } = useWorld();
  const [asks, setAsks] = useState(false);
  const { shared } = preset;
  return (
    <Panel
      name="sharing"
      title={shared ? "Shared with the fleet" : "Only you see it"}
      aside={
        <Button
          data-name="share"
          variant="outline"
          size="sm"
          aria-expanded={asks}
          onClick={() => setAsks(!asks)}
        >
          {shared ? "Stop sharing" : "Share with the fleet"}
        </Button>
      }
    >
      <div className="flex flex-col gap-2.5">
        <p className="text-muted-foreground">
          {shared
            ? "Everyone in the fleet can put it on a bot they manage. When you change it, their bots keep the old one until they accept."
            : "Nobody else can put it on a bot. Everyone who may see a bot that uses it sees its name. What's in it, only people who manage that bot see."}
        </p>
        {asks ? (
          <Confirm
            name="share-asks"
            yes={shared ? "Stop sharing" : "Share it"}
            onNo={() => setAsks(false)}
            onYes={() => {
              setAsks(false);
              act({ type: "share-preset", id: preset.id, on: !shared });
            }}
          >
            {shared
              ? "Nobody new can put it on a bot. Bots that use it keep what they have, and only people who manage one of them still see what's in it."
              : `Everyone in the fleet can read ${ofWhom(world, preset) === "your own" ? "your" : "the"} values and put them on their own bots.`}
          </Confirm>
        ) : null}
      </div>
    </Panel>
  );
}
