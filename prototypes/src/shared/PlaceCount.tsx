// How many things wait for the person in a place, beside its name in the column.
import type { Place } from "./shell";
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
