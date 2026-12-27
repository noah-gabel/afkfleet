// How the app learns which instance or profile to start (D6-18). Prism, MultiMC and ATLauncher keep each
// instance in a folder of its own, so the app lists the folders' names; it opens no file of a launcher's and
// looks at nothing else there. Where there's none to list, or the right one isn't in it, the person types the
// name, and a typo only shows in the test. The names in the prototype are made up: it looks at no real PC.
import { useEffect, useId, useRef } from "react";
import { Field, INPUT } from "../d3/shared/fields";
import { usePc } from "../frame/pc";
import { ChoiceCard, cx } from "../shared/ui";
import { botsVersion } from "../shared/world/jobs";
import type { Instance, LauncherId } from "../shared/world/setup";
import { useWorld } from "../shared/world/world";
import { instancesOf, launchersAt } from "./words";

/** The names the app can list for `launcher` on this PC; null for a launcher that has no such folders. */
export function useInstances(launcher: LauncherId | null): readonly string[] | null {
  const { world } = useWorld();
  const { has } = usePc();
  return launcher === null
    ? null
    : instancesOf(launcher, {
        has,
        isEmpty: world.setup?.noInstances === true,
        version: botsVersion(world),
      });
}

/** Whether it's said which one: "Mine isn't in the list" alone says nothing yet. */
export const isTold = (instance: Instance | null): boolean =>
  instance !== null && instance.name.trim() !== "";

export function InstanceChoice({
  launcher,
  instance,
  onChange,
}: {
  launcher: LauncherId;
  instance: Instance | null;
  onChange: (instance: Instance | null) => void;
}) {
  const { world } = useWorld();
  const about = useId();
  const typing = useRef<HTMLDivElement>(null);
  const names = useInstances(launcher);
  const version = botsVersion(world);
  const { short, named } = launchersAt(version)[launcher];
  const typed = instance?.by === "name" ? instance.name : null;
  const isTyped = typed !== null;
  // "Mine isn't in the list" was pressed: the field it brings may come under the window's edge.
  useEffect(() => {
    if (isTyped) {
      typing.current?.scrollIntoView({ block: "nearest" });
    }
  }, [isTyped]);
  // Only those two have tiles and a menu on them.
  const hasMenu = launcher === "prism" || launcher === "multimc";
  if (named === undefined) {
    return null;
  }
  const field = (
    <Field name="instance-name" label={named.label} hint={named.hint}>
      {({ id, describedBy }) => (
        <input
          id={id}
          type="text"
          spellCheck={false}
          autoComplete="off"
          placeholder={`Such as ${named.example}`}
          aria-describedby={describedBy}
          value={typed ?? ""}
          onChange={(event) => onChange({ by: "name", name: event.target.value })}
          className={cx(INPUT, "w-full")}
        />
      )}
    </Field>
  );
  if (names === null || names.length === 0) {
    return (
      <div className="flex flex-col gap-3">
        {names === null ? null : (
          <p data-name="empty-list">
            afkfleet found no instances where {short} usually keeps them. Yours were moved, or your{" "}
            {short} is a portable one. Type the name instead.
          </p>
        )}
        {field}
        {hasMenu ? <RightClick version={version} /> : null}
      </div>
    );
  }
  return (
    <div className="flex flex-col gap-3">
      <fieldset aria-describedby={about} className="flex min-w-0 flex-col gap-2">
        <legend className="sr-only">Your instances in {short}</legend>
        {names.map((name) => (
          <ChoiceCard
            key={name}
            title={name}
            chosen={instance?.by === "list" && instance.name === name}
            onChoose={() => onChange({ by: "list", name })}
          />
        ))}
        <ChoiceCard
          title="Mine isn't in the list"
          // ATLauncher asks for the name it shows, which isn't a folder's.
          about={hasMenu ? "You type its folder's name" : "You type its name"}
          chosen={typed !== null}
          onChoose={() => onChange({ by: "name", name: typed ?? "" })}
        />
      </fieldset>
      {typed === null ? null : <div ref={typing}>{field}</div>}
      <p id={about} data-name="what-was-read" className="text-note text-muted-foreground">
        afkfleet read the names of the folders in {short}'s instances folder. It opened no file, so
        one you renamed may still have its first name here.
      </p>
    </div>
  );
}

const FOLDER = "Folder";
const MENU = ["Launch", "Edit…", FOLDER, "Copy…"] as const;

/** A tile and the menu on it, as we draw them: nothing in it can be pressed. */
function RightClick({ version }: { version: string }) {
  return (
    <figure data-name="right-click-drawing" className="flex flex-col gap-1">
      <div
        role="img"
        aria-label={`The launcher's window: a click with the right button on the tile Survival ${version} opens a menu, and in it is ${FOLDER}`}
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
                entry === FOLDER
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
