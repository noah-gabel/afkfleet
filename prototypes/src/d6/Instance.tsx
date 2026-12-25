// How the app learns which instance or profile to start, without reading a launcher's instances: a shortcut
// the launcher made, or a name the person types. A typo only shows in the test. The prototype reads no file:
// a button stands for the shortcut that's dropped.
import { CheckIcon, FileInputIcon } from "lucide-react";
import { Field, INPUT } from "../d3/shared/fields";
import type { InstanceWay } from "../frame/choices";
import { cx } from "../shared/ui";
import { BOTS_VERSION, botsVersion } from "../shared/world/jobs";
import type { Instance, LauncherId } from "../shared/world/setup";
import { useWorld } from "../shared/world/world";
import { launchersAt } from "./words";

/** Which ways `launcher` has; only Prism and MultiMC have both, so there the tuning panel says. */
export function waysOf(launcher: LauncherId, way: InstanceWay): InstanceWay | null {
  const { named, shortcut } = launchersAt(BOTS_VERSION)[launcher];
  return named !== undefined && shortcut !== undefined
    ? way
    : named !== undefined
      ? "name"
      : shortcut !== undefined
        ? "shortcut"
        : null;
}

export function InstanceChoice({
  launcher,
  way,
  instance,
  onChange,
}: {
  launcher: LauncherId;
  way: InstanceWay;
  instance: Instance | null;
  onChange: (instance: Instance | null) => void;
}) {
  const { world } = useWorld();
  const version = botsVersion(world);
  const { named, shortcut } = launchersAt(version)[launcher];
  // Only those two have tiles and a menu on them.
  const hasMenu = launcher === "prism" || launcher === "multimc";
  return (
    <div className="flex flex-col gap-3">
      {hasMenu ? <RightClick version={version} pick={way === "name" ? FOLDER : SHORTCUT} /> : null}
      {way === "name" || shortcut === undefined ? null : (
        <Shortcut
          how={shortcut}
          taken={instance?.by === "shortcut" ? instance.name : null}
          onDrop={() => onChange({ by: "shortcut", name: `Survival ${version}` })}
        />
      )}
      {way === "both" ? <p className="font-semibold text-muted-foreground">Or</p> : null}
      {way === "shortcut" || named === undefined ? null : (
        <Field name="instance-name" label={named.label} hint={named.hint}>
          {({ id, describedBy }) => (
            <input
              id={id}
              type="text"
              spellCheck={false}
              autoComplete="off"
              placeholder={`Such as ${named.example}`}
              aria-describedby={describedBy}
              value={instance?.by === "name" ? instance.name : ""}
              onChange={(event) => {
                const name = event.target.value;
                onChange(name.trim() === "" ? null : { by: "name", name });
              }}
              className={cx(INPUT, "w-full")}
            />
          )}
        </Field>
      )}
    </div>
  );
}

const SHORTCUT = "Create Shortcut";
const FOLDER = "Folder";
const MENU = ["Launch", "Edit…", FOLDER, "Copy…", SHORTCUT] as const;

/** A tile and the menu on it, as we draw them: nothing in it can be pressed. */
function RightClick({ version, pick }: { version: string; pick: (typeof MENU)[number] }) {
  return (
    <figure data-name="right-click-drawing" className="flex flex-col gap-1">
      <div
        role="img"
        aria-label={`The launcher's window: a click with the right button on the tile Survival ${version} opens a menu, and in it is ${pick}`}
        className="flex items-start justify-center gap-0 surface-quiet p-3 text-xs select-none"
      >
        <span className="flex w-24 flex-col items-center gap-1.5 rounded-md border border-primary p-2 text-center">
          <span className="grid size-9 grid-cols-3 gap-0.5 rounded bg-muted p-1">
            {["a", "b", "c", "d", "e", "f", "g", "h", "i"].map((cell, at) => (
              <span
                key={cell}
                className={cx("rounded-[1px]", at % 2 === 0 ? "bg-primary" : "bg-border")}
              />
            ))}
          </span>
          Survival {version}
        </span>
        <span className="-ml-1.5 mt-7 flex w-36 flex-col rounded-md border bg-sheet py-1 shadow-sm">
          {MENU.map((entry) => (
            <span
              key={entry}
              className={cx(
                "px-2.5 py-0.5",
                entry === pick
                  ? "bg-primary font-semibold text-primary-foreground"
                  : "text-muted-foreground",
              )}
            >
              {entry}
            </span>
          ))}
        </span>
      </div>
      <figcaption className="text-note text-muted-foreground">
        A drawing. The real menu has a few more entries.
      </figcaption>
    </figure>
  );
}

function Shortcut({
  how,
  taken,
  onDrop,
}: {
  /** How the launcher makes one. */
  how: string;
  /** The shortcut's name, once it was dropped. */
  taken: string | null;
  onDrop: () => void;
}) {
  return (
    <div className="flex flex-col gap-2">
      <p>{how}</p>
      <button
        type="button"
        data-name="shortcut-drop"
        aria-label={
          taken === null
            ? "Drop the shortcut here, or press to pick it"
            : `The shortcut ${taken} is taken. Drop another one, or press to pick it`
        }
        onClick={onDrop}
        className="flex min-h-24 w-full flex-col items-center justify-center gap-1 rounded-xl border border-dashed border-input px-4 py-3 text-center motion-fade hover:bg-accent"
      >
        {taken === null ? (
          <>
            <FileInputIcon aria-hidden className="size-5 text-muted-foreground" />
            <span className="font-semibold">Drop the shortcut here, or pick it</span>
            <span className="text-note text-muted-foreground">
              Prototype: this button stands for the shortcut
            </span>
          </>
        ) : (
          <>
            <CheckIcon aria-hidden className="size-5 text-success" />
            <span className="font-semibold">{taken}</span>
            <span className="text-note text-muted-foreground">Drop another one to change it</span>
          </>
        )}
      </button>
      <p aria-live="polite" className="text-note text-muted-foreground">
        {taken === null
          ? "afkfleet only takes the instance's ID out of the shortcut. It never runs it."
          : "afkfleet has the instance's ID now. You can delete the shortcut."}
      </p>
    </div>
  );
}
