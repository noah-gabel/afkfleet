// The screen of a place, whichever option leads there.
import type { AdminPart, Place } from "../shell";
import { Accounts } from "./Accounts";
import { Admin } from "./Admin";
import { Connection, Profile } from "./Profile";
import { Servers } from "./Servers";
import { Workshop } from "./Workshop";

export function PlaceScreen({
  place,
  part,
  script = null,
}: {
  place: Place;
  part: AdminPart;
  /** Which of the Workshop's scripts is open, where the shell opens them. */
  script?: string | null;
}) {
  switch (place) {
    case "accounts":
      return <Accounts />;
    case "servers":
      return <Servers />;
    case "workshop":
      return <Workshop script={script} />;
    case "admin":
      return <Admin part={part} />;
    case "profile":
      return <Profile />;
    case "connection":
      return <Connection />;
  }
}
