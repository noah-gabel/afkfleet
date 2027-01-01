// What the first run and a person's own Minecraft give the other screens, in the places those have for it.
import type { Activity } from "../shared/activity";
import { AddBot } from "./AddBot";
import { Invites } from "./Invites";
import { HowHandled } from "./Linking";
import { NewCodes } from "./NewCodes";
import { Next, NotYet } from "./NotYet";
import { nextThing } from "./progress";
import { AtMicrosoft, RemoveAccount } from "./TakingAway";
import { ThisPc } from "./ThisPc";

export const SETUP: Omit<Activity["setup"], "Home" | "PlayAs" | "Game" | "CardPlay" | "EndsGame"> =
  {
    AddBot,
    // The card is on the overview, so that's where the app opens while it has something to say, and where the
    // guide's passage into the app ends.
    opensHome: (world) => world.setup?.welcome === "plays" || nextThing(world) !== null,
    NotYet,
    Next,
    RemoveAccount,
    AtMicrosoft,
    HowHandled,
    NewCodes,
    ThisPc,
    Invites,
  };
