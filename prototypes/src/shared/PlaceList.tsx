// The list of places as an inner navigation, beside the screen it opened: behind option B's gear and
// under option C's Setup.
import type { ReactNode } from "react";
import { PlaceIcon } from "./PlaceIcon";
import { PlaceScreen } from "./screens/PlaceScreen";
import { type AdminPart, PLACE_NAMES, type Place, placesOf, useShell } from "./shell";
import { CountBadge } from "./ui";
import { useWorld, waitingFor } from "./world/world";

/** How many things wait in `place`, with their words. */
export function PlaceCount({ place }: { place: Place }) {
  const { world } = useWorld();
  const waiting = waitingFor(world);
  return place === "accounts" ? (
    <CountBadge count={waiting.accounts} what="needs sign-in again" />
  ) : place === "servers" ? (
    <CountBadge
      count={waiting.servers}
      what={`${waiting.servers} suggested for a preset, waiting for you`}
    />
  ) : place === "admin" ? (
    <CountBadge count={waiting.admin} what="waiting for approval" />
  ) : null;
}

export function PlaceArea({
  name,
  place,
  part,
  top,
}: {
  /** The navigation's name. */
  name: string;
  place: Place;
  part: AdminPart;
  /** What stands above the list. */
  top?: ReactNode;
}) {
  const { world } = useWorld();
  const { openPlace } = useShell();
  return (
    <div className="flex h-full min-w-0 flex-1">
      <nav
        aria-label={name}
        data-name="settings-list"
        className="flex w-40 shrink-0 flex-col gap-1 overflow-y-auto border-r p-2"
      >
        {top}
        {placesOf(world.persona).map((one) => (
          <button
            key={one}
            type="button"
            data-name={`nav-${one}`}
            aria-current={one === place ? "page" : undefined}
            onClick={() => openPlace(one)}
            className="flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-left hover:bg-accent aria-[current=page]:bg-here aria-[current=page]:font-semibold aria-[current=page]:text-chosen"
          >
            <PlaceIcon place={one} />
            <span className="flex-1">{PLACE_NAMES[one]}</span>
            <PlaceCount place={one} />
          </button>
        ))}
      </nav>
      <main key={place} className="min-w-0 flex-1 overflow-y-auto p-4">
        <div className="mx-auto max-w-3xl">
          <PlaceScreen place={place} part={part} />
        </div>
      </main>
    </div>
  );
}
