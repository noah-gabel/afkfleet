// What D7's part of the world holds: how the live view is doing, the person's own game while they play as the
// bot, what came of it, and what can be made to happen. What becomes of it is in viewing.ts.
import type { Own } from "../../d3/own";
import type { GameRun } from "./setup";
import type { BotTurns, Plan, Spot } from "./turnTypes";
import type { Bot, Edition } from "./types";

/**
 * How a game ended. `given`: the person gave the bot back, or left the game, which is the same. `not-mine`: they
 * did since it wasn't their game that had joined. `passing`, `login` and `ban`: the server kicked the bot, and
 * what the bot does next is another thing each time. `fleet`: the bot's own computer gave it back while the
 * fleet's server was out of reach. `faster`: somebody else began before the person's game had joined.
 */
export type HowOver =
  | "given"
  | "not-mine"
  | "taken"
  | "stalled"
  | "died"
  | "passing"
  | "login"
  | "ban"
  | "stopped"
  | "restarted"
  | "right"
  | "fleet"
  | "closed"
  | "updated"
  | "faster";

/** On the way from one place to another, for whoever sees it: where the bot counts as being is `turns.at`. */
export interface Walk {
  from: Spot;
  to: Spot;
  since: number;
  takes: number;
  /** It walks back to its spot by itself, and is there only at the end. */
  isHome: boolean;
}

/** What the job is in the middle of when the person's game is there: it joins once that's done. */
export type Busy = "sale" | "payout";

/** The person's game, while they play. */
export interface Play {
  since: number;
  /** Who plays: the signed-in person, or the one the bar showed before. */
  whose: string;
  /** What the job was doing: `Selling`. */
  doing: string;
  /** When it had sold last, on the world's clock. */
  soldAt: number | null;
  stalledAt: number | null;
  isDead: boolean;
  /** The app has no connection to the fleet's server since the middle of the game. */
  isLost: boolean;
}

/** What came of a game, until it has been read. */
export interface Over {
  how: HowOver;
  /** Who ended it, or began first. */
  by: string | null;
  at: number;
  /** Who played, and is told all of it. */
  whose: string;
  /** Who has read it. */
  readBy: readonly string[];
}

/** The spot its job had until somebody made another one of where it stood: "Undo" puts it back for a while. */
export interface OldSpot {
  at: number;
  own: Own;
  plan: Plan;
  away: BotTurns["away"];
  offAt: number | null;
  front: BotTurns["front"];
  isAtSpawn: boolean;
}

/** A time somebody played as the bot. `until`: null while they do. The two numbers are the chat's lines' own. */
export interface Played {
  by: string;
  since: number;
  until: number | null;
  from: number;
  to: number | null;
}

/** Names a server can send, to see that none passes for the app's own words. */
export type OddName = "words" | "long" | "crowd";

/** What the tuning panel sets that the made-up world goes by. */
export interface ViewRules {
  /** A bot that's given back away from its spot walks back by itself. */
  walks: boolean;
  /** So many minutes until a view nobody touches asks whether somebody's still there. */
  asksAfter: number;
  /** Its job has no spot. */
  isSpotless: boolean;
  /** A payout that fell due meanwhile is made as soon as the game ends, wherever the bot is. */
  paysAnywhere: boolean;
  /** Its owner is told once more when it has stood away from its spot for an hour. */
  remindsAfterAnHour: boolean;
  /** What changed in its balance and its items while somebody else played is written down. */
  tellsChanges: boolean;
  /** A Bedrock bot has no live view and can't be played as. */
  isBedrockOut: boolean;
}

export interface ViewWorld {
  /** The picture lags until then. */
  behindUntil: number | null;
  /** The machine can't send another view until then, or until the person tries again. */
  fullUntil: number | null;
  /** The person's one live view is open on another PC. */
  isElsewhere: boolean;
  /** The bot is on its way into another world. */
  changingUntil: number | null;
  /** Its machine is too old for the view. */
  isOld: boolean;
  /** The window came back from the background then. */
  backAt: number | null;
  /** Nothing comes since then, not even a sign of life. */
  silentSince: number | null;
  /** How often this PC lost the picture's drawing, and whether the last time it can't be drawn again. */
  lost: { times: number; isForGood: boolean };
  /** Since when a view is open; null while none is. */
  openSince: number | null;
  /** When somebody last touched the app, since when it asks whether they're there, and that it has stopped. */
  touchedAt: number;
  asksSince: number | null;
  isStopped: boolean;
  /** Whether Fieldmouse has gone; since when another player is near, a mob, and one nobody sees. */
  isAlone: boolean;
  playerSince: number | null;
  mobSince: number | null;
  hiddenSince: number | null;
  odd: readonly OddName[];
  walk: Walk | null;
  /** It came back to life where everybody begins, and nobody has chosen that place. */
  isAtSpawn: boolean;
  /** The person's game is at the door, and the job is in the middle of something. */
  joining: { what: Busy; since: number } | null;
  /** What the next game waits for, from the bar; and how many have joined. */
  nextWaits: Busy | null;
  joins: number;
  play: Play | null;
  over: Over | null;
  /** The last thing the person's own Minecraft showed when its game was ended from outside. */
  shows: string | null;
  /** The app is about to be closed or updated in the middle of a game, and asks first. */
  closing: "close" | "update" | null;
  /** The game somebody has here, while the bar shows the page to somebody else. */
  kept: { whose: string; game: GameRun } | null;
  /** The bot, while nobody shares it with the person any more. */
  unshared: Bot | null;
  oldSpot: OldSpot | null;
  played: readonly Played[];
  /** How many of the made-up lines of the open game have come. */
  typed: number;
  /** What it had when somebody else began to play. */
  before: Pick<Bot, "balance" | "slots"> | null;
  rules: ViewRules;
}

/** What the pretended game does. */
export type GameStep =
  | "joins"
  | "walk"
  | "fall"
  | "walk-back"
  | "lobby"
  | "empty"
  | "die"
  | "respawn"
  | "leave"
  | "stall";

/** What the bar makes happen to the view and to who plays. */
export type MadeView =
  | "mouse-goes"
  | "mouse-comes"
  | "player"
  | "hidden-player"
  | "mob"
  | "odd-words"
  | "odd-long"
  | "odd-crowd"
  | "odd-gone"
  | "behind"
  | "silent"
  | "lost"
  | "lost-for-good"
  | "untouched"
  | "full"
  | "elsewhere"
  | "old"
  | "new"
  | "changes"
  /** No machine of the fleet has a free place for it; and one has again. */
  | "no-place"
  | "a-place"
  | "background"
  | "in-a-sale"
  | "in-a-payout"
  | "faster"
  | "held"
  | "held-over"
  | "taken"
  | "passing"
  | "login"
  | "ban"
  | "payout-due"
  | "right-view"
  | "right-gone"
  | "right-back"
  | "closes"
  | "updates"
  | "version";

export type ViewAction =
  | { do: "game"; what: GameStep }
  | { do: "make"; what: MadeView }
  | { do: "give-back" }
  /** It wasn't the person's own game that joined. */
  | { do: "not-mine" }
  /** Whoever plays as it loses it to the signed-in person. */
  | { do: "take-back" }
  /** What came of the game has been read. */
  | { do: "read" }
  /** Where it stands is about to become its spot, has just become it, or was better the old one. */
  | { do: "keep-spot" }
  | { do: "new-spot" }
  | { do: "undo-spot" }
  /** The view is asked for once more: in a moment, here instead of on the other PC, or after it had stopped. */
  | { do: "try-again" }
  | { do: "use-here" }
  | { do: "watch-again" }
  /** A view opened or closed. */
  | { do: "open"; is: boolean }
  /** Somebody's there: they touched the app. */
  | { do: "touched" }
  /** The answer to whether the app may close. */
  | { do: "close"; yes: boolean }
  | { do: "rules"; rules: ViewRules }
  | { do: "edition"; edition: Edition }
  /** The bar's "Your right": the Owner, or a Member the bot is shared with. */
  | { do: "become"; isOwner: boolean };
