// The fake fleet's types. They're the prototype's own and mirror nothing of the server's API.
import type { ItemIconName } from "../itemDrawings";
import type { BedrockWorld } from "./bedrock";
import type { FactsWorld } from "./facts";
import type { Life } from "./life";
import type { PresetWorld } from "./presets";
import type { ChatWorld } from "./room";
import type { SetupWorld } from "./setup";
import type { BotTurns } from "./turnTypes";
import type { ViewWorld } from "./viewing";

/** Whose eyes the prototype is seen through. */
export type Persona = "new" | "user" | "admin";
/** The Minecraft edition of an account. Every bot is on Java but where D5's tuning panel says otherwise. */
export type Edition = "java" | "bedrock";
/** `reconnecting`: kicked, and on its way back. `waiting`: it should run, but its agent is offline. */
export type BotState =
  | "online"
  | "reconnecting"
  | "starting"
  | "stopping"
  | "stopped"
  | "waiting"
  /** D6: it was started, and begins once an admin has approved its account; or an admin refused that. */
  | "approval"
  | "refused"
  /** D6: it has no server or no job yet. */
  | "unset"
  /** D6: a person plays as it. */
  | "taken";
/** What keeps a bot from being online (today/hitch.ts says it in words). */
export type Hitch =
  | "whitelist"
  | "version"
  | "multiplayer"
  | "crashes"
  | "unknown"
  | "hung"
  | "respawn"
  | "died"
  | "address"
  | "silent"
  | "sessions"
  | "blocked"
  | "owner"
  | "old-machine"
  | "machine-gone"
  | "machine-silent"
  | "no-offline"
  | "bedrock-server";
/** The jobs that come with afkfleet. */
export type ShippedJobId = "afk" | "sell" | "auction" | "click" | "mine" | "place";
/** A job and a background task that an admin made in the Workshop (D10). */
export type MadeJobId = `job:${string}`;
export type MadeTaskId = `task:${string}`;
export type JobId = ShippedJobId | MadeJobId;
export type ActionId = "sell" | "payout" | "balance";
/** `other`: D6, a server that only its typed address tells. */
export type ServerId = "hugo" | "example" | "creative" | "other";
/** A tile's colour, one of the `--tile-*` tokens. */
export type TileColour = 1 | 2 | 3 | 4 | 5 | 6;

export interface Item {
  icon: ItemIconName;
  name: string;
  count: number;
  /** What the panel under the grid adds about it. */
  about: string;
  /** D4: what somebody named it. */
  title?: string;
  /** D4: how many go into one slot, where that isn't 64. */
  stack?: number;
  enchantments?: readonly string[];
  /** D4: the lines under its name, a server's text. */
  lore?: readonly string[];
  /** D4: how many uses it has left, and how many a new one has. */
  uses?: { left: number; most: number };
}

export interface ChatLine {
  id: number;
  time: string;
  /** Null for a line of the server itself. */
  from: string | null;
  text: string;
  /** The server's lines for an hour's sales are one line: this is the last of them. */
  many?: { from: number; lines: readonly { time: string; text: string }[] };
}

export interface Bot {
  /** Its account's name, which no other bot has. */
  name: string;
  edition: Edition;
  tile: TileColour;
  server: ServerId;
  /** D6: what was typed for a server the app doesn't know. */
  address?: string | undefined;
  agent: string;
  /** Whose it is, if it isn't the person's: who shared it with them. */
  sharedBy: string | null;
  /**
   * D9: nobody shared it, the person is an Admin and it's a Member's: they manage it by their role, whatever
   * right the bar gives on what's shared.
   */
  byRole?: true;
  state: BotState;
  /** It was never online: nothing is known of what it has, and nothing is shown. */
  unseen?: true;
  /** D6: who plays as it while it's `taken`; left out where that's the person themselves. */
  playedBy?: string;
  /** D7: who plays as it "gives it back", in that topic's words. */
  gives?: true;
  /** D7: the fleet can't be reached while the person plays as it: it's given back without them. */
  isCut?: true;
  /**
   * D7: it's `stopped` by its server, and doesn't come back by itself: somebody joined with its account, or the
   * server lets it in no more.
   */
  endedBy?: "login" | "ban";
  /** Why it isn't online though it should be, in the cases that only today's app knew. */
  hitch?: Hitch | undefined;
  /** D6: it's `waiting` since no machine of the fleet has room for it, and not for its agent. */
  noRoom?: true;
  /** While starting, stopping or reconnecting: when that's done, on the world's clock. */
  settlesAt: number;
  /** Since when it's in its state, on the world's clock; negative before today. */
  since: number;
  job: JobId;
  /** When the Sell job sells next, on the world's clock. */
  nextSale: number;
  /** What it did today at its job: sold, mined, placed or clicked. */
  done: number;
  /** The part of the next one it's at, from 0 to 1. */
  part: number;
  /** What it earned today. */
  earned: number;
  balance: number;
  stars: number;
  /**
   * The clock's time when its numbers last changed because the person asked for it, by a quick action or
   * by skipping time. Only then do they count to their new value; what changes by itself is just there.
   */
  askedAt: number | null;
  health: number;
  hunger: number;
  /** The last problem, in plain words. */
  problem: string | null;
  /** The hotbar's held slot, 0 to 8. */
  held: number;
  /** The hotbar's nine slots, then the 27 above it. */
  slots: readonly (Item | null)[];
  /** Head, chest, legs, feet, offhand. */
  worn: readonly (Item | null)[];
  chat: readonly ChatLine[];
  /** D3: what it does all the time and what takes turns with it. Null in D1, where `job` says it. */
  turns: BotTurns | null;
}

export type AccountState = "linked" | "sign-in" | "approval" | "refused";

/** What somebody may do with a bot that isn't theirs: see it, control it, or manage it. */
export type Right = "view" | "control" | "manage";

/** Somebody who may use an account that isn't theirs. */
export interface Grant {
  who: string;
  may: Right;
  /** Who shared it, and on which day. */
  by?: string;
  on?: string;
}

export interface Account {
  name: string;
  edition: Edition;
  tile: TileColour;
  state: AccountState;
  sharedBy: string | null;
  sharedWith: readonly Grant[];
  /** It has no Microsoft account: a name alone. */
  isOffline?: true;
  /** The day it was last signed in. */
  linkedOn?: string;
  /** With `sign-in`: who takes it no more, where that isn't just an old sign-in. */
  refusedBy?: "xbox" | "game" | "age";
}

/** A link that waits for an admin. */
export interface Approval {
  name: string;
  edition: Edition;
  by: string;
  /** When, on the world's clock. */
  at: number;
}

export interface Server {
  id: ServerId;
  name: string;
  /** Null where the preset keeps it. */
  address: string | null;
  motd: string;
  version: string;
  preset: boolean;
}

export type EventKind =
  | "bot"
  | "job"
  | "sale"
  | "payout"
  | "connection"
  | "account"
  | "access"
  | "people"
  | "server"
  /** D9: what's known of a server changed, or what a bot runs with. */
  | "preset"
  | "agent"
  | "script"
  | "sign-in"
  /** What the server did or refused by itself to keep the fleet safe. */
  | "safety";

/** Something that happened, one plain sentence: `subject` and `phrase` together. */
export interface FleetEvent {
  id: number;
  /** 0 is today, 1 yesterday, and so on. */
  day: number;
  time: string;
  kind: EventKind;
  /** Who or what did it. */
  subject: string;
  phrase: string;
  /** The app user behind it; null for what a bot or an agent did by itself. */
  who: string | null;
  bot: string | null;
  /** How it ended, where it wasn't simply done. */
  ended?: "failed" | "denied";
  /** What's sold in an hour that isn't over: one line that goes on. `last`: when the latest was. */
  sums?: { from: number; what: string; count: number; money: number; last: number };
}

/** A quick action under way, or its result while that still shows. */
export interface Running {
  action: ActionId;
  bots: readonly string[];
  startedAt: number;
  doneAt: number;
  result: string | null;
  /** The bots of the one press that waits its turn; every further one is refused. */
  again: readonly string[] | null;
}

export interface Person {
  name: string;
  role: "Owner" | "Admin" | "Member";
  /** When they were here last, on the world's clock; null for the person themselves. */
  seenAt: number | null;
  /** The day they joined, and with whose invite; the Owner set the fleet up. */
  joined?: string;
  invitedBy?: string;
  /** They haven't set up the six digits yet. */
  hasNoCodes?: boolean;
  /** They can't sign in. */
  isOff?: boolean;
}

export interface Invite {
  id: string;
  role: "Admin" | "Member";
  by: string;
  /** On the world's clock. */
  expiresAt: number;
}

/** Everything the prototype knows. */
export interface World {
  persona: Persona;
  /** The signed-in app user. */
  me: string;
  /**
   * Seconds since the midnight before the prototype opened: a clock of its own, so every text agrees
   * with it. It goes on past the next midnight.
   */
  clock: number;
  /** How many of the clock's seconds pass in a real one. */
  speed: number;
  life: Life;
  nextId: number;
  bots: readonly Bot[];
  accounts: readonly Account[];
  approvals: readonly Approval[];
  people: readonly Person[];
  invites: readonly Invite[];
  events: readonly FleetEvent[];
  running: Readonly<Record<string, Running>>;
  /** Whether the first run is over. */
  ready: boolean;
  /** Where the person's bots play, from the first run. */
  playsOn: ServerId;
  /** The bot whose page is open: the prototype's bar acts on it. */
  open: string | null;
  /** The jobs that broke, the last one first: what an admin looks up by its number, and what it says. */
  faults: readonly { id: string; at: number; bot: string; job: string; log?: readonly string[] }[];
  /** D9: what's known of each server, and by whom; null in the other topics. */
  presets: PresetWorld | null;
  /** D6: the first run and this PC; null in the other topics. */
  setup: SetupWorld | null;
  /** D4: what's told of the bots from moment to moment; null in the other topics. */
  facts: FactsWorld | null;
  /** D5: each bot's chat, and what's known of a server's lines; null in the other topics. */
  chat: ChatWorld | null;
  /** D7: how the live view is doing, and the person's own game; null in the other topics. */
  view: ViewWorld | null;
  /** D8: Bedrock accounts beside the Java ones; null in the other topics. */
  bedrock: BedrockWorld | null;
  /** D3: what a newly linked bot has, carries and starts with. */
  fresh: Pick<Bot, "balance" | "slots" | "turns"> | null;
}
