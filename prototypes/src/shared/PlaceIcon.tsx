// The places' icons, the same in every option.
import {
  HammerIcon,
  KeyRoundIcon,
  LinkIcon,
  type LucideIcon,
  ServerIcon,
  ShieldIcon,
  UserRoundIcon,
} from "lucide-react";
import type { Place } from "./shell";

const ICONS: Record<Place, LucideIcon> = {
  accounts: KeyRoundIcon,
  servers: ServerIcon,
  workshop: HammerIcon,
  admin: ShieldIcon,
  profile: UserRoundIcon,
  connection: LinkIcon,
};

export function PlaceIcon({ place }: { place: Place }) {
  const Icon = ICONS[place];
  return <Icon aria-hidden className="size-4.5 shrink-0" />;
}
