// A preset somebody of the fleet made, on a screen of its own: its owner changes it, shares it, and is told
// when the original of a copy changed. Everybody else who may see it reads it.
import { PencilIcon } from "lucide-react";
import { useState } from "react";
import { useAppWindow } from "../frame/window";
import { Moves } from "../shared/motion/Moves";
import { useShell } from "../shared/shell";
import { Badge, Button, Panel, ScreenHead } from "../shared/ui";
import { serverOf } from "../shared/world/jobs";
import type { OwnPreset } from "../shared/world/presets";
import { asTitle, changedInOriginal } from "../shared/world/servers";
import { useWorld } from "../shared/world/world";
import { Confirm } from "./Confirm";
import { Differences } from "./Differences";
import { editScreen } from "./screens";
import { Values } from "./Values";
import { VersionCheck } from "./VersionCheck";
import { WhoUses } from "./WhoUses";
import { broughtBy, ofWhom, together } from "./words";

export function OwnScreen({ preset }: { preset: OwnPreset }) {
  const { world } = useWorld();
  const { openServer } = useShell();
  const isMine = preset.owner === world.me;
  const server = serverOf(preset.server);
  const brings = broughtBy(preset.details);
  return (
    <div data-name="own-preset">
      <Moves className="flex flex-col gap-cards">
        <ScreenHead title={preset.name}>
          {isMine ? (
            <Button
              data-name="change-preset"
              variant="outline"
              onClick={() => openServer?.(editScreen(preset.id))}
            >
              <PencilIcon aria-hidden />
              Change it
            </Button>
          ) : null}
        </ScreenHead>
        <div data-key="about" className="flex flex-col gap-1">
          <p className="flex flex-wrap items-center gap-2">
            <Badge strong={isMine}>{isMine ? "Yours" : `By ${preset.owner}`}</Badge>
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
                : `${preset.owner} made it, and only ${preset.owner} can change it. It doesn't come with afkfleet.`}
            </span>
            <VersionCheck server={preset.server} />
          </p>
        </div>
        <Original preset={preset} />
        {isMine ? <Sharing preset={preset} /> : null}
        <WhoUses server={preset.server} preset={preset} />
        <Values details={preset.details} />
      </Moves>
    </div>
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
  const { note } = useAppWindow();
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
            : "Nobody else can put it on a bot. Who sees a bot that uses it sees what it brings."}
        </p>
        {asks ? (
          <Confirm
            name="share-asks"
            yes={shared ? "Stop sharing" : "Share it"}
            onNo={() => setAsks(false)}
            onYes={() => {
              setAsks(false);
              act({ type: "share-preset", id: preset.id, on: !shared });
              note(shared ? "Nobody new can pick it." : "Everyone in the fleet can pick it now.");
            }}
          >
            {shared
              ? "Nobody new can put it on a bot. Bots that use it keep what they have."
              : `Everyone in the fleet can read ${ofWhom(world, preset) === "your own" ? "your" : "the"} values and put them on their own bots.`}
          </Confirm>
        ) : null}
      </div>
    </Panel>
  );
}
