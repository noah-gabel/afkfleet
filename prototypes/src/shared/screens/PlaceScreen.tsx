// The screen of a place.
import { Connection } from "../../today/Connection";
import { useActivity } from "../activity";
import type { AdminPart, Place } from "../shell";
import { Accounts } from "./Accounts";
import { Admin } from "./Admin";
import { Profile } from "./Profile";
import { Workshop } from "./Workshop";

export function PlaceScreen({
  place,
  part,
  sub,
}: {
  place: Place;
  part: AdminPart;
  /** Which of the Workshop's scripts, of the screens under Servers or of Admin's machines is open. */
  sub: string | null;
}) {
  const { presets } = useActivity();
  switch (place) {
    case "accounts":
      return <Accounts />;
    case "servers":
      return <presets.Screen screen={sub} />;
    case "workshop":
      return <Workshop script={sub} />;
    case "admin":
      return <Admin part={part} machine={sub} />;
    case "profile":
      return <Profile />;
    case "connection":
      return <Connection />;
  }
}
