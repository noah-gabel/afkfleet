// What people and the server itself say in the fake servers' chats: short exchanges, one after the
// other. Every name and line is made up.
import type { ServerId } from "./types";

/** A line: who says it, null for the server, and what. */
export type Said = readonly [from: string | null, text: string];

export const CHATTER: Record<ServerId, readonly (readonly Said[])[]> = {
  hugo: [
    [
      ["Player_7", "is the farm at spawn free?"],
      ["NightOwl", "I'm just done, take it"],
      ["Player_7", "ty"],
    ],
    [[null, "Trader22 found a rare star"]],
    [
      ["Trader22", "selling 5 stacks of iron, message me"],
      ["NightOwl", "how much?"],
      ["Trader22", "50K a stack"],
      ["NightOwl", "deal"],
    ],
    [["Player_7", "brb"]],
    [[null, "The shop is open. Sweet berries sell for 650 each"]],
    [
      ["Fieldmouse", "hi all"],
      ["Player_7", "hey"],
      ["NightOwl", "hi Fieldmouse"],
    ],
    [[null, "An auction ends in 10 minutes: 64 stone bricks"]],
    [
      ["NightOwl", "does anyone have string?"],
      ["Fieldmouse", "2 stacks, come to my base"],
      ["NightOwl", "on my way"],
    ],
    [["Trader22", "berries are still the best thing to farm"]],
    [[null, "NightOwl reached 1.000 stars"]],
    [
      ["Player_7", "gg"],
      ["Fieldmouse", "gg"],
    ],
    [
      ["Fieldmouse", "how do I get to the auction house?"],
      ["Trader22", "type /ah"],
      ["Fieldmouse", "found it, thanks"],
    ],
    [["NightOwl", "my inventory is full again"]],
    [[null, "Fieldmouse sold 64 kelp at auction for 3.200"]],
    [
      ["Trader22", "buying glow berries, 45K a stack"],
      ["Player_7", "I have three"],
      ["Trader22", "all of them please"],
    ],
    [["Player_7", "it's raining at my farm"]],
    [
      ["NightOwl", "who built the tower behind spawn"],
      ["Fieldmouse", "me :)"],
      ["NightOwl", "it looks good"],
    ],
    [[null, "128 players voted today. Thank you!"]],
  ],
  example: [
    [
      ["Fern", "the bridge has lamps now"],
      ["Pebble", "finally"],
    ],
    [["Pebble", "does anyone need stone? I have too much"]],
    [[null, "Moss joined the game"]],
    [
      ["Moss", "evening"],
      ["Fern", "hi Moss"],
    ],
    [
      ["Fern", "a creeper got my door"],
      ["Pebble", "again?"],
      ["Fern", "again."],
    ],
    [["Moss", "I'm at the lake if you look for me"]],
    [[null, "Pebble went to sleep. Sweet dreams!"]],
    [
      ["Moss", "is Miner_2 always here?"],
      ["Fern", "it's a bot, it digs"],
      ["Moss", "I see"],
    ],
    [["Pebble", "found the old mine"]],
    [[null, "Moss made the advancement: Diamonds!"]],
    [["Fern", "nice one Moss"]],
  ],
  creative: [[[null, "New season soon"]]],
  other: [[[null, "Welcome, everyone"]], [["Pebble", "hi all"]]],
};
