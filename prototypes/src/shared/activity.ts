// What a shared screen asks the other topics for: each has its own folder, and gives its parts here, so the
// column, the overview, a bot's page and the other screens show them without reaching into those folders.
import { type ComponentType, createContext, useContext } from "react";
import type { Bot, JobId, ServerId, World } from "./world/types";
import { useWorld } from "./world/world";

/** What a server's preset is to a person, in the places other screens have for it. */
export interface PresetParts {
  /** The Servers screen, or the one under it that `screen` names. */
  Screen: ComponentType<{ screen: string | null }>;
  /** On a bot's page: which preset it goes by, and how to use another one. */
  Line: ComponentType<{ bot: Bot }>;
  /** On a bot's page: whoever made its preset changed it, and someone with Manage says whether it's taken. */
  News: ComponentType<{ bot: Bot }>;
  /** On its job, which waits: the server isn't as its preset says, and who can put that right. */
  Held: ComponentType<{ bot: Bot }>;
  /** On its job: a payout went out, and the server's answer wasn't one its preset knows. */
  Unsure: ComponentType<{ bot: Bot }>;
  /** Where a job is set: what it types on the account, and the note on the server's rules. */
  Types: ComponentType<{ bot: Bot; kind: "sell" | "auction" | "payout" | "stars" | null }>;
  /** The way to the value that has to be put right, for who can do that. */
  Fix: ComponentType<{ bot: Bot; variant: "default" | "outline" }>;
  /** What can be done for a bot that goes by no preset. */
  NoneYet: ComponentType<{ bot: Bot }>;
  /** On the screen of a preset that ships, for an admin: the way to how a player's line looks there (D5-7). */
  ChatRules: ComponentType<{ server: ServerId }>;
  /** Whether what the screen `name` under Servers shows is deleted: there's no going back to it then. */
  isGone: (world: World, name: string | null) => boolean;
}

/** What a Bedrock account adds, in the places the decided screens have for it. */
export interface BedrockParts {
  /** Under Microsoft's code: the sentence a Bedrock account comes with. */
  AtCode: ComponentType;
  /** Under "Signed in as": the second edition of one Microsoft account says its one sentence. */
  Signed: ComponentType<{ bot: Bot }>;
  /** Where a Bedrock bot's server is chosen, in the place of the step every bot has. */
  Server: ComponentType<{ bot: Bot }>;
  /** Before it's added: what's known for this account, this server and this job. */
  Works: ComponentType<{ bot: Bot }>;
  /** Why `bot` can't do `job`, or that nobody can tell; null where it can. */
  unfit: (bot: Bot, job: JobId) => { is: "not" | "unknown"; words: string } | null;
  /**
   * The jobs of `bot`'s preset that the app's own catalogue doesn't have and a Bedrock bot can't do: they stand
   * in the catalogue dimmed, each with what it needs.
   */
  alsoHas: (bot: Bot) => readonly { name: string; line: string; item: string; needs: string }[];
  /** Beside a bot's name: its edition, which opens what works for it. */
  Edition: ComponentType<{ bot: Bot }>;
}

/** The first run and the person's own Minecraft, in the places other screens have for them. */
export interface SetupParts {
  /** The sheet that takes a bot from nothing to running, or on from where it is: `bot`. */
  AddBot: ComponentType<{
    bot: string | null;
    onClose: () => void;
    /** It was started just now. */
    onStarted: (bot: string) => void;
  }>;
  /** What the overview opens with, over the bots: the greeting and the start card. */
  Home: ComponentType;
  /** On a bot's page, in the place of everything else: it waits for an admin, was refused, or isn't set up. */
  NotYet: ComponentType<{ bot: Bot }>;
  /** The same on its card. */
  Next: ComponentType<{ bot: Bot }>;
  /** On a bot's page: "Play as this bot", which turns into how far that is. */
  PlayAs: ComponentType<{ bot: Bot }>;
  /** Under it: what the person has to do meanwhile, what went wrong, or who's playing. */
  Game: ComponentType<{ bot: Bot }>;
  /** On its card: the same button, or who's playing and the way to end that. */
  CardPlay: ComponentType<{ bot: Bot }>;
  /** On an account of the person's own: what taking it away does, before it's done. */
  RemoveAccount: ComponentType<{ account: string; onNo: () => void }>;
  /** Under the accounts: how it's taken away at Microsoft too. */
  AtMicrosoft: ComponentType;
  /** Under that, also while there's no account: how one is handled, to read whenever somebody wants to. */
  HowHandled: ComponentType;
  /** In Profile, while no recovery codes are saved: the sheet that makes new ones. */
  NewCodes: ComponentType<{ onClose: () => void }>;
  /** On a bot somebody plays as, before Stop is taken: whose game that ends. */
  EndsGame: ComponentType<{ bot: Bot; onDone: () => void; what?: "stop" | "restart" }>;
  /** In Profile: what's kept on this PC. */
  ThisPc: ComponentType;
  /** In Admin: the invitations as texts to send, and how to make one. */
  Invites: ComponentType;
  /** Whether the app opens on the overview, also with a single bot: something there leads on. */
  opensHome: (world: World) => boolean;
}

export interface Activity {
  /** What the bot does, in a word or three, for its card on the overview. */
  name: (bot: Bot) => string;
  /** How it's going, in one line. `speed`: how many of the clock's seconds pass in a real one. */
  line: (bot: Bot, clock: number, speed: number) => string;
  /** What the server's preset reads, as a bot's card shows it. */
  CardValues: ComponentType<{ bot: Bot }>;
  /** In the Job room: the job, the background tasks and the quick actions. */
  Cards: ComponentType<{ bot: Bot }>;
  /** What a card on the overview can do right away. */
  CardActions: ComponentType<{ bot: Bot }>;
  /** A quiet way to more about what it did, beside the timeline of its page. */
  More: ComponentType<{ bot: Bot }>;
  /**
   * What the Workshop makes, as its first line says it, and how that reaches a friend. `Faults`: where
   * the number of a broken job is looked up.
   */
  workshop: {
    intro: string;
    row: string;
    about: string;
    Example: ComponentType;
    Faults: ComponentType;
  };
  /** A bot's page. */
  BotPage: ComponentType<{ bot: Bot }>;
  /** The chat and the live view, each in its room of that page. */
  Chat: ComponentType<{ bot: Bot }>;
  View: ComponentType<{ bot: Bot }>;
  /** What the chat's name says about what came while another room was open. */
  ChatNews: ComponentType<{ bot: Bot; isOpen: boolean }>;
  presets: PresetParts;
  setup: SetupParts;
  bedrock: BedrockParts;
}

export const ActivityContext = createContext<Activity | null>(null);

/** The topics' parts. */
export function useActivity(): Activity {
  const activity = useContext(ActivityContext);
  if (activity === null) {
    throw new Error("The app's parts are missing around this screen");
  }
  return activity;
}

/** What `bot` does, in a word or three, and how it's going. */
export function useDoing(bot: Bot): { name: string; line: string } {
  const { name, line } = useActivity();
  const { world } = useWorld();
  return { name: name(bot), line: line(bot, world.clock, world.speed) };
}
