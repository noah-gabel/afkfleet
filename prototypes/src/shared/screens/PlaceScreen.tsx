// The screen of a place, whichever option leads there.
import type { AdminPart, Place } from "../shell";
import { Accounts } from "./Accounts";
import { Admin } from "./Admin";
import { Connection, Profile } from "./Profile";
import { Servers } from "./Servers";
import { Workshop } from "./Workshop";

export function PlaceScreen({ place, part }: { place: Place; part: AdminPart }) {
  switch (place) {
    case "accounts":
      return <Accounts />;
    case "servers":
      return <Servers />;
    case "workshop":
      return <Workshop />;
    case "admin":
      return <Admin part={part} />;
    case "profile":
      return <Profile />;
    case "connection":
      return <Connection />;
  }
}
