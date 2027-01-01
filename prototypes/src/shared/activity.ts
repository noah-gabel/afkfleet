// What a shared screen asks about what a bot does. In D1 that's the placeholder job; in D3 each option
// gives its own words and its own cards here, so the column, the overview, the bot's page and the
// Workshop show them without knowing which option is open.
import { type ComponentType, createContext, useContext } from "react";
import { jobLine, jobOf } from "./world/jobs";
import type { Bot, JobId, Person, ServerId, World } from "./world/types";
import { useWorld } from "./world/world";

/** D9: what a server's preset is to a person, in the places other screens have for it. */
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
  /** D5: on the screen of a preset that ships, the way to what it says about the server's chat. */
  ChatRules?: ComponentType<{ server: ServerId }>;
  /** Whether what the screen `name` under Servers shows is deleted: there's no going back to it then. */
  isGone: (world: World, name: string | null) => boolean;
}

/** D8: what a Bedrock account adds, in the places the decided screens have for it. */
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

/** D6: the first run and the person's own Minecraft, in the places other screens have for them. */
interface SetupParts {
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
  /** On a Member's row there: how many accounts they have, and how to let them have more. */
  PersonLimit: ComponentType<{ person: Person }>;
  /** Whether the app opens on the overview, also with a single bot: something there leads on. */
  opensHome: (world: World) => boolean;
}

export interface Activity {
  /** What the bot does, in a word or three, for its card on the overview. */
  name: (bot: Bot) => string;
  /** The same for the column's row, which has room for about nine letters; without it, `name`. */
  short?: (bot: Bot) => string;
  /** How it's going, in one line. `speed`: how many of the clock's seconds pass in a real one. */
  line: (bot: Bot, clock: number, speed: number) => string;
  /** D4: the values a bot's card shows, as the tuning panel chooses them, in the place of its balance. */
  CardValues?: ComponentType<{ bot: Bot }>;
  /** The cards on the bot's page, in place of D1's "Job" and "Quick actions". */
  Cards: ComponentType<{ bot: Bot }>;
  /** What a card on the overview can do right away, in place of D1's quick actions. */
  CardActions: ComponentType<{ bot: Bot }>;
  /** A quiet way to more about what it did, beside the timeline of its page. */
  More?: ComponentType<{ bot: Bot }>;
  /**
   * What the Workshop makes, as its first line says it, and how that reaches a friend. `Faults`: where
   * the number of a broken job is looked up.
   */
  workshop: {
    intro: string;
    row: string;
    about: string;
    Example: ComponentType;
    Faults?: ComponentType;
  };
  /** D4: the open option's page of a bot, in the place of the board every other topic has. */
  BotPage?: ComponentType<{ bot: Bot }>;
  /** D5: the open option's chat, in its room of the bot's page. */
  Chat?: ComponentType<{ bot: Bot }>;
  /** D5-9: in the chat's room the band is one row, so the chat has more lines and the balance stays in sight. */
  isBandSmallInChat?: boolean;
  /** D7: the open option's live view, in its room of the bot's page. */
  View?: ComponentType<{ bot: Bot }>;
  /** D5: what the room's name says about what came meanwhile. */
  ChatNews?: ComponentType<{ bot: Bot; isOpen: boolean }>;
  /** Only in D9: the other topics have one preset, which D3 has a switch for. */
  presets?: PresetParts;
  /** Only in D6. */
  setup?: SetupParts;
  /** Only in D8. */
  bedrock?: BedrockParts;
}

/** The open option's; null in D1. */
export const ActivityContext = createContext<Activity | null>(null);

/** The open option's words and cards; null in D1. */
export function useActivity() {
  return useContext(ActivityContext);
}

/** What `bot` does, in a word or three (`short` for the column's row), and how it's going. */
export function useDoing(bot: Bot): { name: string; short: string; line: string } {
  const activity = useActivity();
  const { world } = useWorld();
  if (activity === null) {
    const { name } = jobOf(bot.job);
    return { name, short: name, line: jobLine(bot, world.clock) };
  }
  const name = activity.name(bot);
  return {
    name,
    short: activity.short?.(bot) ?? name,
    line: activity.line(bot, world.clock, world.speed),
  };
}

/** What the button that links an account is called: D1's prototypes came before that was decided. */
export function useAddLabel(): string {
  return useActivity() === null ? "Link an account" : "Add a bot";
}
