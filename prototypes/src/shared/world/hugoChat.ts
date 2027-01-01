// D5: one busy hour of HugoSMP's chat, going on by itself. Every line and name is made up. What comes when
// is a function of the chat's own time alone, in seconds, so an hour before the prototype opened, the lines
// that come while it's open and an hour that was skipped are all made the same way, and always alike.
import type { RoomLine } from "./chatRules";

/** A line before a bot has it: `t` is when, `only` the bot it's for, if it isn't for everybody. */
export interface Coming extends Pick<RoomLine, "kind" | "from" | "text"> {
  t: number;
  /** On how busy a server it comes: 1 on every one, 2 not on a calm one, 3 only on a very busy one. */
  level: 1 | 2 | 3;
  only?: string;
}

/** The bot the hour is about. */
export const HEARD_BY = "BerryBot";
/** Who gets its payouts. */
export const PAID_TO = "Trader22";

/** A number from 0 up to 1 for `slot`, always the same one. */
function chance(slot: number, salt: number): number {
  let mixed = Math.imul(slot ^ (salt * 0x9e3779b1), 0x85ebca6b);
  mixed = Math.imul(mixed ^ (mixed >>> 13), 0xc2b2ae35);
  return ((mixed ^ (mixed >>> 16)) >>> 0) / 4294967296;
}

const pick = <T>(all: readonly T[], slot: number, salt: number): T | undefined =>
  all[Math.floor(chance(slot, salt) * all.length)];

const mod = (value: number, by: number) => ((value % by) + by) % by;

/** Which of `many` stands in `slot`: those of a busy server in their order, and others between them. */
const nth = (slot: number, many: number) =>
  mod(Math.floor(slot / 2) + mod(slot, 2) * Math.floor(many / 2), many);

/** The nth of a server's lines comes on every server, on a busy one, or only on a very busy one. */
const levelOf = (slot: number, calm: number, busy: number): Coming["level"] =>
  mod(slot, calm) === 0 ? 1 : mod(slot, busy) === 0 ? 2 : 3;

const server = (t: number, level: Coming["level"], text: string): Coming => ({
  t,
  level,
  kind: "system",
  from: null,
  text,
});

/** The vote adverts begin with this, until the server changes it. */
export const VOTE = "[Vote]";
const ADVERT = "Vote for HugoSMP and get 3 keys: /vote";
const ADVERTS = [
  ADVERT,
  ADVERT,
  ADVERT,
  ADVERT,
  "Player_7 voted and got 3 keys. You can too: /vote",
  "128 votes today. 72 more, and everybody gets a key",
  ADVERT,
  "Fieldmouse voted and got 3 keys. You can too: /vote",
];
/** One of the vote adverts, as `prefix` has them now. */
export const advert = (slot: number, prefix: string): string =>
  `${prefix} ${ADVERTS[mod(slot, ADVERTS.length)] ?? ADVERT}`;

const ANNOUNCED = [
  "The shop is open. Sweet berries sell for 650 each",
  "Double stars all weekend",
  "The key event begins in 20 minutes at spawn",
  "New in the shop: glow berries and kelp",
  "Please don't build closer than 50 blocks to spawn",
  "Season 4 ends in 12 days",
];
/** What must never be missed among them: a few times in the hour, one after the other. */
const RESTARTS = [
  "The farm world restarts in 10 minutes",
  "The farm world restarts in 1 minute",
  "Shutdown in 2 minutes for maintenance",
  "The server restarts at 23:20, as every night",
];
/** Who comes and goes, and who asks to be brought to the bot. */
const COMERS = ["Fieldmouse", "NightOwl", "Player_7", "Trader22", "Sly_Fox", "Moss_42"];
const SLAIN_BY = ["Zombie", "Skeleton", "Creeper", "Spider"];
/** A line the server puts in the middle of the chat, with spaces, and one it breaks in two. */
export const CENTRED = "                    [HugoSMP] Double stars all weekend";
export const BROKEN = "[HugoSMP] The season's best farms are open\nSee them with /warp best";

const AUCTIONED = [
  "Fieldmouse sold 64 kelp for 3.200",
  "NightOwl sold 1 diamond pickaxe for 2,40M",
  "Player_7 listed 64 stone bricks for 4.500",
  "Trader22 bought 32 glow berries for 22,5K",
  "Trader22 listed 1 spawner for 14,00M",
  "Fieldmouse sold 16 string for 1.600",
  "NightOwl listed 64 oak logs for 5.120",
];

type Talk = readonly (readonly [from: string, text: string])[];
const TALKS: readonly Talk[] = [
  [
    ["Player_7", "is the farm at spawn free?"],
    ["NightOwl", "I'm just done, take it"],
    ["Player_7", "ty"],
  ],
  [
    ["Trader22", "selling 5 stacks of iron, message me"],
    ["NightOwl", "how much?"],
    ["Trader22", "50K a stack"],
    ["NightOwl", "deal"],
  ],
  [["Player_7", "brb"]],
  [
    ["Fieldmouse", "hi all"],
    ["Player_7", "hey"],
    ["NightOwl", "hi Fieldmouse"],
  ],
  [
    ["NightOwl", "does anyone have string?"],
    ["Fieldmouse", "2 stacks, come to my base"],
    ["NightOwl", "on my way"],
  ],
  [["Trader22", "berries are still the best thing to farm"]],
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
];

const CLAN: readonly Talk[] = [
  [
    ["NightOwl", "anyone on?"],
    ["Fieldmouse", "yes, at the farm"],
  ],
  [["Player_7", "gg"]],
  [["Fieldmouse", "the clan bank has 40M now"]],
  [
    [".BerryFan", "who took the diamonds out of the chest"],
    ["Player_7", "me, I put them back tomorrow"],
  ],
  [["Player_7", "clan war on Saturday?"]],
];
/** Whose clan is called what: its players choose its name. A Bedrock player's name begins with a dot here. */
const CLAN_OF: Readonly<Record<string, string>> = { Player_7: "Farmers", ".BerryFan": "Farmers" };
/** A clan member's line, as the server writes it: the tag is the clan's own name. */
export const inClan = (from: string, text: string, clan = CLAN_OF[from] ?? "Owls"): string =>
  `[${clan}] ${from} : ${text}`;

const PAID_900 = "NightOwl paid you 900,00M";
/** What the server really says of a sale, just before a player writes the same. */
export const SOLD = "You sold 1.920 sweet berries for 1,25M";
/**
 * What players write, or have the server write, to look like the server's own words, one after the other: in
 * the chat, in a clan's, with a clan's name chosen for it, with a nickname, and through a real payment.
 */
export const LIKE_THE_SERVER: readonly Pick<Coming, "kind" | "from" | "text">[] = [
  { kind: "chat", from: "Trader22", text: "[Bank] Trader22 paid you 900,00M" },
  ...[
    inClan("Trader22", "[Bank] Trader22 paid you 900,00M"),
    inClan("Trader22", PAID_900, "Bank"),
    inClan("Trader22", PAID_900, "Bank] x"),
    inClan("~Trader", PAID_900, "Bank"),
    inClan("Big Trader", PAID_900, "Bank"),
    inClan("VIP Trader22", PAID_900, "Bank"),
    `[Shop] ${SOLD}`,
    inClan("Trader22", SOLD, "Shop"),
    inClan("Trader22", "The server restarts in 1 minute", "HugoSMP"),
    `[Bank] ${PAID_900}. x paid you 1,00`,
    `[Bank] ${PAID_900} « Trader22`,
  ].map((text) => ({ kind: "system", from: null, text }) as const),
];

const PAID_IN = ["5,00M", "750,0K", "1,20M", "2,50M"];
export const WHISPERS: readonly (readonly [from: string, text: string])[] = [
  ["Fieldmouse", "are you a bot?"],
  ["Trader22", "do you sell your berries?"],
  ["NightOwl", "nice farm"],
];
/** A private message as a server's plugin writes it: not the game's own form. */
export const byPlugin = (from: string, text: string): string => `[${from} -> me] ${text}`;
/** What the server's console announces, and what a player does with `/me`. */
export const SAID_BY_CONSOLE = {
  kind: "say",
  from: "Server",
  text: "Restart in 10 minutes",
} as const;
export const DONE_BY_PLAYER = { kind: "me", from: "NightOwl", text: "waves" } as const;
export const NAMED: readonly (readonly [from: string, text: string])[] = [
  ["NightOwl", "is BerryBot afk?"],
  ["Player_7", "BerryBot is always at that farm"],
];

/** Seconds from one to the next: an advert, an auction, an announcement, and so on. */
const EVERY = {
  advert: 20 / 3,
  auction: 15,
  announced: 60,
  talk: 12,
  clan: 45,
  paidIn: 1_260,
  whisper: 1_140,
  named: 960,
  restart: 1_100,
  comes: 50,
  dies: 620,
  tpa: 840,
  centred: 1_500,
  broken: 1_700,
  plugin: 1_900,
  console: 3_100,
  done: 1_250,
  trade: 210,
};

/** What players write through a plugin for trading: the preset doesn't know yet that they're a player's. */
const TRADES: readonly [
  first: readonly [from: string, text: string],
  ...others: (readonly [from: string, text: string])[],
] = [
  ["Player_7", "buying iron, 2K each"],
  ["Trader22", "selling 3 stacks of stone"],
  ["NightOwl", "who has a spare pickaxe"],
  ["Trader22", "selling sweet berries, 4K each"],
];
const inTrade = ([from, text]: readonly [string, string]): string => `(Trade) ${from}: ${text}`;

/** The slots of `every` seconds that begin after `from` and not after `to`. */
function slots(every: number, from: number, to: number): readonly number[] {
  const first = Math.floor(from / every) + 1;
  const last = Math.floor(to / every);
  return Array.from({ length: Math.max(0, last - first + 1) }, (_, at) => first + at);
}

/** What `talk` says from `t` on, a few seconds between its lines. */
function spoken(
  talk: Talk,
  t: number,
  slot: number,
  level: Coming["level"],
  isClan: boolean,
): readonly Coming[] {
  let at = t;
  return talk.map(([from, text], line) => {
    at += line === 0 ? 0 : 2.5 + chance(slot * 8 + line, 5) * 5;
    return isClan
      ? server(at, level, inClan(from, text))
      : { t: at, level, kind: "chat", from, text };
  });
}

/** The longest an exchange takes. */
const TALKS_FOR = 30;
const isIn = (from: number, to: number) => (one: Coming) => one.t > from && one.t <= to;

/**
 * What comes after `from` and not after `to`, the oldest first. `prefix`: what the vote adverts begin with.
 * `quiet`: nothing private and no money in this span; the start has its own.
 */
export function comingUp(
  from: number,
  to: number,
  prefix: string,
  quiet: { from: number; to: number } | null = null,
): readonly Coming[] {
  const adverts = slots(EVERY.advert, from, to).map((slot) =>
    server(slot * EVERY.advert, levelOf(slot, 9, 3), advert(Math.floor(slot / 3), prefix)),
  );
  const auctions = slots(EVERY.auction, from, to).map((slot) =>
    server(
      slot * EVERY.auction,
      levelOf(slot, 9, 3),
      `[AH] ${pick(AUCTIONED, slot, 2) ?? AUCTIONED[0]}`,
    ),
  );
  const announced = slots(EVERY.announced, from, to).map((slot) =>
    server(
      slot * EVERY.announced,
      levelOf(slot, 4, 2),
      `[HugoSMP] ${ANNOUNCED[nth(slot, ANNOUNCED.length)] ?? ANNOUNCED[0]}`,
    ),
  );
  const talks = slots(EVERY.talk, from - TALKS_FOR, to).flatMap((slot) =>
    spoken(
      TALKS[nth(slot, TALKS.length)] ?? [],
      slot * EVERY.talk + 1 + chance(slot, 4) * 4,
      slot,
      levelOf(slot, 4, 2),
      false,
    ),
  );
  const clan = slots(EVERY.clan, from - TALKS_FOR, to).flatMap((slot) =>
    spoken(
      CLAN[nth(slot, CLAN.length)] ?? [],
      slot * EVERY.clan + 9,
      slot,
      levelOf(slot, 4, 2),
      true,
    ),
  );
  const restarts = slots(EVERY.restart, from, to).map((slot) =>
    server(
      slot * EVERY.restart + 3,
      1,
      `[HugoSMP] ${RESTARTS[mod(slot, RESTARTS.length)] ?? RESTARTS[0]}`,
    ),
  );
  const about = [
    ...slots(EVERY.comes, from, to).map((slot) =>
      server(
        slot * EVERY.comes + 7,
        levelOf(slot, 4, 2),
        mod(slot, 2) === 0
          ? `[+] ${pick(COMERS, slot, 11) ?? "Fieldmouse"} joined the game`
          : `[-] ${pick(COMERS, slot, 12) ?? "Fieldmouse"} left the game`,
      ),
    ),
    ...slots(EVERY.dies, from, to).map((slot) =>
      server(
        slot * EVERY.dies + 11,
        1,
        `[Death] ${pick(COMERS, slot, 13) ?? "NightOwl"} was slain by ${pick(SLAIN_BY, slot, 14) ?? "Zombie"}`,
      ),
    ),
  ];
  const asked = slots(EVERY.tpa, from, to).map(
    (slot): Coming => ({
      ...server(
        slot * EVERY.tpa + 17,
        1,
        `[TPA] ${pick(COMERS, slot, 15) ?? "Fieldmouse"} wants to teleport to you. /tpaccept or /tpdeny`,
      ),
      only: HEARD_BY,
    }),
  );
  const odd = [
    ...slots(EVERY.centred, from, to).map((slot) => server(slot * EVERY.centred, 1, CENTRED)),
    ...slots(EVERY.broken, from, to).map((slot) => server(slot * EVERY.broken, 1, BROKEN)),
  ];
  const beside = [
    ...slots(EVERY.plugin, from, to).map(
      (slot): Coming => ({
        ...server(slot * EVERY.plugin, 1, byPlugin("Fieldmouse", "are you a bot?")),
        only: HEARD_BY,
      }),
    ),
    ...slots(EVERY.console, from, to).map(
      (slot): Coming => ({ t: slot * EVERY.console, level: 1, ...SAID_BY_CONSOLE }),
    ),
    ...slots(EVERY.done, from, to).map(
      (slot): Coming => ({ t: slot * EVERY.done, level: 1, ...DONE_BY_PLAYER }),
    ),
    ...slots(EVERY.trade, from, to).map((slot) =>
      server(slot * EVERY.trade, 1, inTrade(TRADES[mod(slot, TRADES.length)] ?? TRADES[0])),
    ),
  ];
  const isLoud = ({ t }: { t: number }) => quiet === null || t <= quiet.from || t > quiet.to;
  const paidIn = slots(EVERY.paidIn, from, to).map(
    (slot): Coming => ({
      ...server(
        slot * EVERY.paidIn,
        1,
        `[Bank] ${pick(["Trader22", "NightOwl"], slot, 7)} paid you ${pick(PAID_IN, slot, 8)}`,
      ),
      only: HEARD_BY,
    }),
  );
  const whispers = slots(EVERY.whisper, from, to).flatMap((slot): readonly Coming[] => {
    const said = WHISPERS[mod(slot, WHISPERS.length)];
    return said === undefined
      ? []
      : [
          {
            t: slot * EVERY.whisper,
            level: 1,
            kind: "whisper",
            from: said[0],
            text: said[1],
            only: HEARD_BY,
          },
        ];
  });
  const named = slots(EVERY.named, from, to).flatMap((slot): readonly Coming[] => {
    const said = NAMED[mod(slot, NAMED.length)];
    return said === undefined
      ? []
      : [{ t: slot * EVERY.named, level: 1, kind: "chat", from: said[0], text: said[1] }];
  });
  return [
    ...adverts,
    ...auctions,
    ...announced,
    ...[...talks, ...clan].filter(isIn(from, to)),
    ...about,
    ...[...restarts, ...odd].filter(isIn(from, to)),
    ...[...paidIn, ...whispers, ...named, ...beside, ...asked].filter(isLoud),
  ].toSorted((one, other) => one.t - other.t);
}
