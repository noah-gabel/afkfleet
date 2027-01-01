// The pictures a quick action's button can have, and the ten controls' own.
import {
  BoxIcon,
  CalendarClockIcon,
  CoinsIcon,
  DoorOpenIcon,
  GavelIcon,
  HandIcon,
  HashIcon,
  HomeIcon,
  ListIcon,
  type LucideIcon,
  MapPinIcon,
  MessageSquareIcon,
  PackageIcon,
  PlayIcon,
  RefreshCwIcon,
  SendIcon,
  StarIcon,
  TagsIcon,
  TimerIcon,
  ToggleRightIcon,
  Trash2Icon,
  UserIcon,
  WalletIcon,
} from "lucide-react";
import type { ControlKind } from "../d3/a/declared";
import type { ActionIcon } from "./types";

export const ACTION_ICONS: Readonly<Record<ActionIcon, { Icon: LucideIcon; name: string }>> = {
  play: { Icon: PlayIcon, name: "Go" },
  coins: { Icon: CoinsIcon, name: "Coins" },
  send: { Icon: SendIcon, name: "Send" },
  wallet: { Icon: WalletIcon, name: "Wallet" },
  gavel: { Icon: GavelIcon, name: "Auction" },
  box: { Icon: BoxIcon, name: "Box" },
  trash: { Icon: Trash2Icon, name: "Bin" },
  star: { Icon: StarIcon, name: "Star" },
  hand: { Icon: HandIcon, name: "Hand" },
  refresh: { Icon: RefreshCwIcon, name: "Again" },
  home: { Icon: HomeIcon, name: "Home" },
  door: { Icon: DoorOpenIcon, name: "Door" },
  message: { Icon: MessageSquareIcon, name: "Message" },
};

export const CONTROL_ICONS: Readonly<Record<ControlKind, LucideIcon>> = {
  item: PackageIcon,
  price: TagsIcon,
  choice: ListIcon,
  switch: ToggleRightIcon,
  duration: TimerIcon,
  time: CalendarClockIcon,
  number: HashIcon,
  amount: CoinsIcon,
  player: UserIcon,
  spot: MapPinIcon,
};
