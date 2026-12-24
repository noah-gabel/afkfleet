// "What it does on your account": the commands a bot types because of a preset, by their names, and what it
// reads, in plain words. The note on the server's rules stands under it wherever a preset is switched on.
import { ArrowDownLeftIcon, ArrowUpRightIcon, ScaleIcon } from "lucide-react";
import { RULES_NOTE } from "../shared/world/presets";
import type { ServerId } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { presetsOf, readBy, typedBy } from "./words";

export function OnYourAccount({ server }: { server: ServerId }) {
  const { world } = useWorld();
  const { details } = presetsOf(world).servers[server];
  const reads = readBy(details);
  return (
    <div data-name="on-your-account" className="flex flex-col gap-2.5">
      <div>
        <h3 className="text-note font-semibold">
          Your bots type, when a job or a button needs it:
        </h3>
        <ul className="mt-1 flex flex-col gap-0.5">
          {typedBy(details).map(({ command, does }) => (
            <li key={command} className="flex items-start gap-2">
              <ArrowUpRightIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-primary" />
              <span>
                <span className="font-mono font-semibold">{command}</span> {does}
              </span>
            </li>
          ))}
        </ul>
      </div>
      {reads.length === 0 ? null : (
        <div>
          <h3 className="text-note font-semibold">They read:</h3>
          <ul className="mt-1 flex flex-col gap-0.5">
            {reads.map((one) => (
              <li key={one} className="flex items-start gap-2">
                <ArrowDownLeftIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-success" />
                <span>{one}</span>
              </li>
            ))}
          </ul>
        </div>
      )}
      <RulesNote />
    </div>
  );
}

/** What every preset says about its server's own rules. */
export function RulesNote() {
  return (
    <p data-name="rules-note" className="flex items-start gap-2 font-semibold">
      <ScaleIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
      {RULES_NOTE}
    </p>
  );
}
