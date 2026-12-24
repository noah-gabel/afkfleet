// The fake fleet D9 starts with: D3's option A as it was decided, and what the fleet knows of each server.
// HugoSMP has a preset, Example Survival has none, and AfkBot1 plays there, so everybody has both kinds.
// In option C an admin changed one value weeks ago, so a difference is there to see from the start.
import { startActivity } from "../d3/start";
import {
  FIRST_VERSION,
  NO_DETAILS,
  type PresetOption,
  type PresetWorld,
  REAL,
  type Run,
  type ServerCopy,
} from "../shared/world/presets";
import type { Bot, ChatLine, FleetEvent, Persona, World } from "../shared/world/types";

/** What the fleet of option C says itself: another text than the preset's. */
const OWN_TEXT = "Someone joined with your account";

const NOTHING: ServerCopy = { preset: null, details: NO_DETAILS, asks: [], came: [] };

function presetsOf(option: PresetOption, bots: readonly Bot[]): PresetWorld {
  const preset = { version: FIRST_VERSION, details: REAL.hugo };
  const details = option === "c" ? { ...REAL.hugo, elsewhere: OWN_TEXT } : REAL.hugo;
  const servers = {
    hugo: { preset, details, asks: [], came: [] },
    example: NOTHING,
    creative: NOTHING,
  };
  return {
    option,
    real: REAL,
    servers,
    on: {},
    runs: Object.fromEntries(
      bots.map(({ name, server }): [string, Run] => [
        name,
        { version: servers[server].preset?.version ?? null, details: servers[server].details },
      ]),
    ),
    notices: [],
  };
}

const EXAMPLE_CHAT: readonly [string, string | null, string][] = [
  ["11:20", null, "AfkBot1 joined the game"],
  ["11:41", "Pebble", "is AfkBot1 a person"],
  ["11:42", "Fern", "it stands there every day"],
  ["12:40", "Fern", "who dug the big hole by the lake"],
  ["12:41", "Pebble", "guess"],
  ["12:42", "Fern", "please leave the lake"],
  ["13:05", null, "Fern went to sleep. Sweet dreams!"],
  ["13:20", "Pebble", "new bridge is done"],
  ["13:21", "Fern", "it looks great"],
  ["14:22", "Fern", "it's so quiet"],
];

const chat = (): readonly ChatLine[] =>
  EXAMPLE_CHAT.map(([time, from, text], at) => ({ id: at + 1, time, from, text }));

/** AfkBot1 as D9 has it: on the server without a preset, and with nothing wrong with its account. */
const moved = (bot: Bot): Bot =>
  bot.name === "AfkBot1" ? { ...bot, server: "example", stars: 0, chat: chat() } : bot;

/** What came with version 3, and which of the person's bots took it when. */
function versions(persona: Persona, option: PresetOption): readonly FleetEvent[] {
  const now = `runs with version ${FIRST_VERSION} of the HugoSMP preset now, version ${FIRST_VERSION - 1} before`;
  const event = (day: number, time: string, subject: string, phrase: string): FleetEvent => ({
    id: 0,
    day,
    time,
    kind: "preset",
    subject,
    phrase,
    who: null,
    bot: subject === "afkfleet" ? null : subject,
  });
  return [
    event(
      1,
      "06:14",
      "afkfleet",
      `was updated and brought version ${FIRST_VERSION} of the HugoSMP preset`,
    ),
    event(0, "09:42", "BerryBot", now),
    event(1, "17:20", "SpareAlt", now),
    ...(persona === "admin"
      ? [
          event(0, "10:05", "Miner_2", now),
          event(0, "07:58", "StarCollector", now),
          ...(option === "c"
            ? [
                {
                  ...event(
                    4,
                    "21:12",
                    "sam",
                    "changed HugoSMP's details: the texts for someone else's login",
                  ),
                  who: "sam",
                },
              ]
            : []),
        ]
      : []),
  ];
}

/** The world `persona` starts D9's `option` in. */
export function startPresets(persona: Persona, option: PresetOption): World {
  const world = startActivity(persona, "a");
  const bots = world.bots.map(moved);
  const events = [
    ...world.events.filter((one) => one.bot !== "AfkBot1" || one.kind !== "sale"),
    ...(persona === "new" ? [] : versions(persona, option)),
  ];
  return {
    ...world,
    bots,
    accounts: world.accounts.map((one) =>
      one.name === "AfkBot1" ? { ...one, state: "linked" } : one,
    ),
    events: events
      .toSorted((one, other) => one.day - other.day || other.time.localeCompare(one.time))
      .map((event, at) => ({ ...event, id: at + 1 })),
    presets: presetsOf(option, bots),
  };
}
