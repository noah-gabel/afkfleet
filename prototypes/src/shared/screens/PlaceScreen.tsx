// The screen of a place, whichever option leads there.
import { useActivity } from "../activity";
import type { AdminPart, Place } from "../shell";
import { Accounts } from "./Accounts";
import { Admin } from "./Admin";
import { Connection, Profile } from "./Profile";
import { Servers } from "./Servers";
import { Workshop } from "./Workshop";

export function PlaceScreen({
  place,
  part,
  sub = null,
}: {
  place: Place;
  part: AdminPart;
  /** Which of the Workshop's scripts or D9's screens under Servers is open, where the shell opens them. */
  sub?: string | null;
}) {
  const presets = useActivity()?.presets;
  switch (place) {
    case "accounts":
      return <Accounts />;
    case "servers":
      return presets === undefined ? <Servers /> : <presets.Screen screen={sub} />;
    case "workshop":
      return <Workshop script={sub} />;
    case "admin":
      return <Admin part={part} />;
    case "profile":
      return <Profile />;
    case "connection":
      return <Connection />;
  }
}
