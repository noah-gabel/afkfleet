// D6: the first run and the person's own Minecraft, as the fake world knows them: how far the door is, what
// a new bot still wants, what this PC is set to, and the game that's being waited for. Everything about the
// PC is made up: nothing here looks at a real one. Its times go by the world's clock, so "Fast" shortens
// every wait. An account that needs an admin's word doesn't hold anything up: its bot is set up and started
// meanwhile, and begins by itself once it's approved.
import type { SetupOption } from "../../frame/choices";
import { isOn } from "../bot/state";
import { happened, withBot } from "./change";
import { type CertificateFile, FLEET, INVITE_LIVES } from "./invitation";
import { BOTS_VERSION } from "./jobs";
import { newBot, nextName } from "./seed";
import type { Bot, ServerId, World } from "./types";

export type Role = "Owner" | "Admin" | "Member";

/** What this PC has, as the prototype's bar says it. */
export type PcId =
  | "prism"
  | "official"
  | "modrinth"
  | "curseforge"
  | "lunar"
  | "norisk"
  | "atlauncher"
  | "multimc"
  | "nothing";
/** A launcher the app knows, or `other`: any, by hand. */
export type LauncherId = Exclude<PcId, "nothing"> | "other";

/** What a new bot wants next. A bot that isn't new wants nothing. */
export type BotStep = "server" | "job" | "start";

/** What comes of waiting for the person's Minecraft; `versions`: its number stands for more than one. */
export type End = "works" | "version" | "versions" | "nothing" | "port";

/** What came of Microsoft's code in the place of an account. */
export type LinkEnd = "declined" | "expired" | "taken" | "no-java";

/** Which instance or profile a launcher starts: one from its list, or a name the person typed. */
export interface Instance {
  by: "list" | "name";
  name: string;
}

/** How the person's own Minecraft is started on this PC. */
export interface MyMinecraft {
  launcher: LauncherId;
  instance: Instance | null;
  /** The bots' version when it was set up: with another one it has to be set up again. */
  version: string;
  /** When a game last arrived this way, on the world's clock; null if none did yet. */
  workedAt: number | null;
}

/** A game that's started and waited for, or what came of it. */
export interface GameRun {
  /** Whose place the person takes with it; null for the test alone. */
  bot: string | null;
  launcher: LauncherId;
  since: number;
  /** `playing`: it has arrived, and the person has the bot. */
  state: "starting" | "waiting" | "playing" | End;
}

/** Where the game's pictures come from, once they're on. */
export type PictureSource = "found" | "download" | "file";

/** `sign-in` makes one, `log-in` uses one that's there: with `log-in-code`, or with 2FA first. */
export type DoorStep = "connect" | "sign-in" | "2fa" | "codes" | "log-in" | "log-in-code";

/** The pages before the app, and what's filled in on them. */
export interface Door {
  step: DoorStep;
  /** The new first screens: which of the two ways in was chosen; null while neither is. */
  way: "invitation" | "sign-in" | null;
  /** The pasted invitation, or an address alone. */
  text: string;
  name: string;
  password: string;
  /** The same password once more. */
  again: string;
  /** The phone's six digits. */
  code: string;
  /** The certificate file that was chosen. */
  file: CertificateFile | null;
}

/** The two steps that can wait. */
export type Optional = "minecraft" | "pictures";
/** The guide's pages after the door. Every run of it has all three. */
export type StartPage = "account" | Optional;

export interface SetupWorld {
  /** Which of D6's options this is: another one starts anew. */
  option: SetupOption;
  role: Role;
  door: Door;
  /** The person's sign-in on this fleet: `made` is one whose 2FA was never finished. */
  signIn: { is: "none" | "made" | "finished"; name: string | null };
  /** Whether the person has said that they saved their recovery codes (D6-22). */
  codes: "saved" | "unsaved";
  /** That they haven't was put off, until there's nothing else to say or until the next visit. */
  codesLater: boolean;
  /** Since when Microsoft's code is on the screen; null while none is. */
  codeSince: number | null;
  /** The account that was signed in with the last code. */
  linked: string | null;
  /** What came of the last code, where that's no account. */
  linkEnd: LinkEnd | null;
  /** The accounts that weren't the ones the person meant, and were removed at once. */
  notThese: readonly string[];
  /** How many accounts the person may link, if they're a Member. */
  limit: number;
  /** The same for the fleet's other Members, with how many they have. */
  others: Readonly<Record<string, { accounts: number; limit: number }>>;
  /** What each new bot wants next, by its name. */
  wants: Readonly<Record<string, BotStep>>;
  /** Who refused which of the person's accounts, by its bot. */
  refusedBy: Readonly<Record<string, string>>;
  /** The Minecraft version the bots play on. */
  version: string;
  /** What's kept on this PC and not with the account. */
  minecraft: MyMinecraft | null;
  /** Option D: "No thanks" to playing as a bot. */
  noThanks: boolean;
  /** `declined`: "No, keep the drawn ones". */
  pictures: PictureSource | "declined" | null;
  /** The Minecraft version they came from; null while they're off. */
  picturesVersion: string | null;
  game: GameRun | null;
  /** What the next game that's waited for comes to: the bar's choice, for that one time. */
  end: End;
  /** Whether the fleet has a certificate of its own, which an invitation then says. */
  ownCa: boolean;
  /** The bar's: the launcher's instances were moved, so there's none to list. */
  noInstances: boolean;
  /**
   * What was put off, whether the guide was left or has ended, and which of its pages is open, so the app
   * comes back to it.
   */
  guide: {
    later: readonly Optional[];
    at: "on" | "left" | "over";
    page: StartPage;
  };
  /** Option E: the passage from the guide into the app, once, and then its greeting until the next visit. */
  welcome: "to-come" | "plays" | "stands" | "over";
  /** Option E: the person has seen that their first bot is online, and how to play as it. */
  isTold: boolean;
  /** Option B: whether the person put the list away or asked for it. */
  list: "itself" | "away" | "asked";
  /** How often the app was opened: another number is another start of it. */
  opened: number;
}

/** How many accounts a Member may link by default, and the most an admin can raise that to (D6-23). */
export const FLEET_LIMIT = 10;
export const MOST_ACCOUNTS = 100;

/** The address the person's own game joins, the same every time. */
export const LOCAL_ADDRESS = "127.0.0.1:25599";
export const LOCAL_PORT = "25599";
export const ENTRY_NAME = "AfkFleet";
/** What the bots move to when the bar says so. */
const NEXT_VERSION = "26.5";

const CLOSED: Door = {
  step: "connect",
  way: null,
  text: "",
  name: "",
  password: "",
  again: "",
  code: "",
  file: null,
};

/** The app keeps the server's address, and whoever has a sign-in there is asked for that. */
const AT_SIGN_IN: Door = { ...CLOSED, step: "log-in", way: "sign-in", text: FLEET };

const NOTHING_SET: readonly Optional[] = ["minecraft", "pictures"];

/** The guide from its first page, which is how an account is handled: also on another PC (D6-9). */
const FROM_THE_START: SetupWorld["guide"] = { later: [], at: "on", page: "account" };

export const freshSetup = (role: Role, isReady: boolean, option: SetupOption): SetupWorld => ({
  option,
  role,
  door: CLOSED,
  // The Owner's sign-in is made on the server's host, before there's anyone to invite them.
  signIn: { is: isReady || role === "Owner" ? "finished" : "none", name: null },
  codes: "saved",
  codesLater: false,
  codeSince: null,
  linked: null,
  linkEnd: null,
  notThese: [],
  limit: FLEET_LIMIT,
  others: {},
  wants: {},
  refusedBy: {},
  version: BOTS_VERSION,
  minecraft: null,
  noThanks: false,
  pictures: null,
  picturesVersion: null,
  game: null,
  end: "works",
  ownCa: false,
  noInstances: false,
  guide: {
    ...FROM_THE_START,
    // Whoever had the app before the guide was never asked: the card offers it.
    ...(isReady ? { at: "over", later: option === "e" ? NOTHING_SET : [] } : {}),
  },
  welcome: isReady ? "over" : "to-come",
  isTold: isReady,
  list: "itself",
  opened: 0,
});

export type SetupAction =
  /** `wasUsed`: the invitation in it made a sign-in once already, whose 2FA was never finished. */
  | { do: "door"; change: Partial<Door>; wasUsed?: boolean }
  /** The server took the name and the password: the sign-in is there, its 2FA isn't yet. */
  | { do: "made-sign-in" }
  /** The phone's six digits were right: 2FA is on, and the recovery codes come. */
  | { do: "finished-sign-in" }
  /** The door is behind the person: the app opens. */
  | { do: "enter" }
  /** New recovery codes were made and are saved; or that's put off. */
  | { do: "codes-saved" }
  | { do: "codes-later" }
  /** Microsoft's code is on the screen, or gone from it. */
  | { do: "code"; shown: boolean }
  /** An account and its bot go; `wrong`: it was the wrong one, linked just now. */
  | { do: "remove"; bot: string; wrong?: boolean }
  /** Where a new bot plays; `address` where that's no server the app knows. */
  | { do: "plays-on"; bot: string; server: ServerId; address: string | null }
  /** A new bot goes one step back, to say again where it plays. */
  | { do: "step-back"; bot: string }
  /** A new bot has its job, and can be started. */
  | { do: "has-job"; bot: string }
  /** It was started: from now on it's a bot like any other. */
  | { do: "started"; bot: string }
  | { do: "minecraft"; is: MyMinecraft | null }
  /** Option D: the card's "No thanks". */
  | { do: "no-thanks" }
  /** The game is started, for a bot or for the test alone. */
  | { do: "play"; bot: string | null; launcher: LauncherId }
  /** Nothing arrived, and it's waited for a while longer. */
  | { do: "keep-waiting" }
  /** Nobody waits for it any more, or what came of it has been read. */
  | { do: "play-over" }
  | { do: "hand-back" }
  /** The account's owner ends somebody else's playing. */
  | { do: "take-back"; bot: string }
  | { do: "pictures"; from: SetupWorld["pictures"] }
  | { do: "later"; what: Optional }
  | { do: "guide"; at: SetupWorld["guide"]["at"] }
  /** Option E: another page of the guide. */
  | { do: "guide-page"; page: StartPage }
  /** Option E: out of the guide and into the app; what isn't done by then is for later. */
  | { do: "finish-guide"; at: "left" | "over" }
  | { do: "welcome"; is: SetupWorld["welcome"] }
  /** From the prototype's bar: out of the guide half-way, or on its last page, wherever one is. */
  | { do: "skip-guide"; to: "app" | "last-page" }
  /** Option E: the card has said that the first bot is online. */
  | { do: "told" }
  | { do: "list"; is: SetupWorld["list"] }
  /** An admin lets the Member `who` link more accounts than the fleet's others. */
  | { do: "raise-limit"; who: string; to: number }
  | { do: "invite"; role: "Admin" | "Member" }
  /** Another PC: what belongs to one is gone, the account and its bots are as they were. */
  | { do: "other-pc" }
  /** The prototype's bar. */
  | { do: "end"; is: End }
  | { do: "signed-in" }
  | { do: "link-end"; is: LinkEnd }
  | { do: "approved" }
  | { do: "refused" }
  /** The person has as many accounts as they may; and an admin lets them have more. */
  | { do: "at-limit" }
  | { do: "raised" }
  /** The fleet gets a certificate of its own, or gives it up. */
  | { do: "own-ca" }
  /** The launcher's instances lie somewhere else, or where they were again. */
  | { do: "no-instances" }
  | { do: "new-version" }
  /** Somebody else begins to play as `bot`, or hands it back. */
  | { do: "held"; bot: string; by: string | null }
  /** The sign-in is there, and its 2FA was never set up. */
  | { do: "unfinished" }
  /** The Owner's very first time: their sign-in was made on the host, and it has no 2FA yet. */
  | { do: "first-time" }
  /** afkfleet was closed on the recovery codes' page: 2FA is on, and nobody saved them. */
  | { do: "closed-on-codes" }
  | { do: "new-pc" }
  | { do: "reopen" };

/** `world` with `change` made to what D6 knows; as it was in the other topics. */
export const withSetup = (world: World, change: Partial<SetupWorld>): World =>
  world.setup === null ? world : { ...world, setup: { ...world.setup, ...change } };

/** `wants` with the bot `name` wanting `step`, or nothing more. */
function wanting(world: World, name: string, step: BotStep | null): World {
  const { [name]: _was, ...others } = world.setup?.wants ?? {};
  return withSetup(world, { wants: step === null ? others : { ...others, [name]: step } });
}

/** Whether the account of the bot `name` still needs an admin's word. */
export const isPending = (world: World, name: string): boolean =>
  world.setup !== null &&
  world.accounts.some((one) => one.name === name && one.state === "approval");

/** The person's own account that waits for an admin; null while none does. */
export const pendingOf = (world: World): string | null =>
  world.setup === null
    ? null
    : (world.accounts.find((one) => one.state === "approval" && one.sharedBy === null)?.name ??
      null);

/** How many accounts the person has linked themselves. */
export const ownAccounts = (world: World): number =>
  world.accounts.filter((one) => one.sharedBy === null).length;

/** Whether the person can't link another one. Only a Member has a limit. */
export const isAtLimit = (world: World): boolean =>
  world.setup?.role === "Member" && ownAccounts(world) >= world.setup.limit;

/** Who may approve the person's accounts: the Owner, and for a Member the admins too. */
export const approversOf = ({ people, me, setup }: World): readonly string[] =>
  people
    .filter(
      ({ name, role }) =>
        name !== me && (role === "Owner" || (role === "Admin" && setup?.role === "Member")),
    )
    .map(({ name }) => name);

/** Who approves here: the last of them, so a Member's is an admin where there's one. */
const approver = (world: World): string => approversOf(world).at(-1) ?? "sam";

/** What the person is called in their own game: another account than the bot's. */
export const gameNameOf = ({ me }: World): string =>
  `${me.charAt(0).toUpperCase()}${me.slice(1).replace(/\W/g, "_")}_2`;

/** Whether what this PC was set to is from before the bots moved to another version. */
export const isOutdated = ({ minecraft, version }: SetupWorld): boolean =>
  minecraft !== null && minecraft.version !== version;

/** The same for the game's pictures: the old ones stay in use until the new ones are here (D6-25). */
export const hasOldPictures = ({ picturesVersion, version }: SetupWorld): boolean =>
  picturesVersion !== null && picturesVersion !== version;

export function setUp(world: World, action: SetupAction): World {
  const { setup } = world;
  if (setup === null) {
    return world;
  }
  switch (action.do) {
    case "door":
      return withSetup(world, {
        door: { ...setup.door, ...action.change },
        ...(action.wasUsed === true && setup.signIn.is === "none"
          ? { signIn: { is: "made", name: null } }
          : {}),
      });
    case "made-sign-in":
      return withSetup(world, {
        signIn: { is: "made", name: setup.door.name.toLowerCase() },
        door: { ...setup.door, step: "2fa", code: "", again: "" },
      });
    case "finished-sign-in":
      return withSetup(world, {
        signIn: { ...setup.signIn, is: "finished" },
        // Until the person says that they saved them.
        codes: "unsaved",
        door: { ...setup.door, step: "codes", code: "" },
      });
    case "enter":
      return entered(
        setup.door.step === "codes" ? withSetup(world, { codes: "saved" }) : world,
        setup.door.name.toLowerCase(),
      );
    case "codes-saved":
      return happened(withSetup(world, { codes: "saved" }), {
        kind: "sign-in",
        phrase: "made new recovery codes",
        bot: null,
      });
    case "codes-later":
      return withSetup(world, { codesLater: true });
    case "code":
      return withSetup(world, {
        codeSince: action.shown ? world.clock : null,
        ...(action.shown ? { linked: null, linkEnd: null } : {}),
      });
    case "signed-in":
      return setup.codeSince === null ? world : signedIn(world);
    case "link-end":
      return withSetup(world, { codeSince: null, linkEnd: action.is });
    case "remove":
      return removed(world, action.bot, action.wrong === true);
    case "raise-limit": {
      const known = setup.others[action.who];
      return known === undefined
        ? world
        : happened(
            withSetup(world, {
              others: { ...setup.others, [action.who]: { ...known, limit: action.to } },
            }),
            {
              kind: "people",
              phrase: `set ${action.who}'s limit to ${action.to} accounts`,
              bot: null,
            },
          );
    }
    case "at-limit":
      return filledUp(world, setup);
    case "raised":
      return withSetup(world, { limit: Math.min(MOST_ACCOUNTS, setup.limit + 10) });
    case "approved":
      return approved(world);
    case "refused":
      return refused(world);
    case "plays-on":
      return wanting(
        withBot(world, action.bot, ({ address: _was, ...bot }) => ({
          ...bot,
          server: action.server,
          ...(action.address === null ? {} : { address: action.address }),
        })),
        action.bot,
        "job",
      );
    case "step-back":
      return wanting(
        withBot(world, action.bot, (bot) => ({ ...bot, state: "unset" })),
        action.bot,
        setup.wants[action.bot] === "start" ? "job" : "server",
      );
    case "started":
      return wanting(world, action.bot, null);
    case "has-job":
      return wanting(
        withBot(world, action.bot, (bot) => ({ ...bot, state: "stopped", since: world.clock })),
        action.bot,
        "start",
      );
    case "minecraft":
      return withSetup(world, { minecraft: action.is });
    case "no-thanks":
      return withSetup(world, { noThanks: true });
    case "play": {
      const game: GameRun = {
        bot: action.bot,
        launcher: action.launcher,
        since: world.clock,
        state: isDirect(action.launcher) ? "starting" : "waiting",
      };
      // The app opens its port before it starts anything.
      return setup.end === "port" ? endedAs(world, game, "port") : withSetup(world, { game });
    }
    case "keep-waiting":
      return setup.game === null
        ? world
        : withSetup(world, { game: { ...setup.game, state: "waiting", since: world.clock } });
    case "play-over":
      return withSetup(world, { game: null });
    case "hand-back":
      return handedBack(world);
    case "take-back": {
      const by = world.bots.find((bot) => bot.name === action.bot)?.playedBy;
      return by === undefined
        ? world
        : happened(letGo(world, action.bot), {
            kind: "bot",
            phrase: `took ${action.bot} back from ${by}`,
            bot: action.bot,
          });
    }
    case "held":
      return held(world, action.bot, action.by);
    case "pictures":
      return withSetup(world, {
        pictures: action.from,
        picturesVersion: action.from === null || action.from === "declined" ? null : setup.version,
      });
    case "later":
      return withSetup(world, {
        guide: { ...setup.guide, later: [...new Set([...setup.guide.later, action.what])] },
      });
    case "guide":
      return withSetup(world, { guide: { ...setup.guide, at: action.at } });
    case "guide-page":
      return withSetup(world, { guide: { ...setup.guide, page: action.page } });
    case "finish-guide":
      return withSetup(world, {
        game: null,
        guide: {
          ...setup.guide,
          at: action.at,
          later: NOTHING_SET.filter((what) => setup[what] === null),
        },
        welcome: setup.welcome === "to-come" ? "plays" : setup.welcome,
      });
    case "welcome":
      return withSetup(world, { welcome: action.is });
    case "told":
      return withSetup(world, { isTold: true });
    case "skip-guide": {
      const there = world.ready ? world : entered(world, setup.signIn.name ?? "robin");
      const isApp = action.to === "app";
      const undone = NOTHING_SET.filter((what) => setup[what] === null);
      return withSetup(there, {
        signIn: { is: "finished", name: setup.signIn.name ?? "robin" },
        codeSince: null,
        game: null,
        guide: {
          ...setup.guide,
          page: isApp ? "minecraft" : "pictures",
          at: isApp ? "left" : "on",
          // On the last page that one is being asked.
          later: isApp ? undone : undone.filter((what) => what !== "pictures"),
        },
        welcome: isApp ? "plays" : "to-come",
        opened: setup.opened + 1,
      });
    }
    case "list":
      return withSetup(world, { list: action.is });
    case "invite":
      return happened(
        {
          ...world,
          nextId: world.nextId + 1,
          invites: [
            ...world.invites,
            {
              id: `invite-${world.nextId}`,
              role: action.role,
              by: world.me,
              expiresAt: world.clock + INVITE_LIVES,
            },
          ],
        },
        {
          kind: "people",
          phrase: `invited someone as ${action.role === "Admin" ? "an Admin" : "a Member"}`,
          bot: null,
        },
      );
    case "other-pc":
      return emptyPc(world, setup);
    case "own-ca":
      return withSetup(world, { ownCa: !setup.ownCa });
    case "no-instances":
      return withSetup(world, { noInstances: !setup.noInstances });
    case "new-version":
      return happened(withSetup(world, { version: NEXT_VERSION }), {
        kind: "server",
        subject: "afkfleet",
        phrase: `moved the bots to Minecraft ${NEXT_VERSION}`,
        bot: null,
      });
    case "end":
      return isAwaited(setup.game)
        ? endedAs(world, setup.game, action.is)
        : withSetup(world, { end: action.is });
    case "unfinished":
      return withSetup(world, { signIn: { ...setup.signIn, is: "made" } });
    case "first-time":
      return withSetup(world, {
        signIn: { is: "made", name: null },
        door: CLOSED,
        opened: setup.opened + 1,
      });
    case "closed-on-codes":
      return withSetup(world, {
        signIn: { is: "finished", name: setup.signIn.name ?? "robin" },
        codes: "unsaved",
        codesLater: false,
        door: AT_SIGN_IN,
        opened: setup.opened + 1,
      });
    case "new-pc":
      return {
        ...withSetup(emptyPc(world, setup), {
          // The whole guide again, without an invitation: what belongs to the PC, and what everybody reads.
          guide: FROM_THE_START,
          welcome: "to-come",
          door: CLOSED,
          signIn: { is: setup.signIn.is, name: world.me },
          codeSince: null,
          opened: setup.opened + 1,
        }),
        ready: false,
      };
    case "reopen":
      return withSetup(world, {
        opened: setup.opened + 1,
        codeSince: null,
        codesLater: false,
        welcome: setup.welcome === "to-come" ? "to-come" : "over",
        game: setup.game?.state === "playing" ? setup.game : null,
        ...(world.ready ? {} : { door: setup.signIn.is === "none" ? CLOSED : AT_SIGN_IN }),
      });
  }
}

/** A PC that knows nothing yet. */
const emptyPc = (world: World, setup: SetupWorld): World =>
  withSetup(handedBack(world), {
    minecraft: null,
    noThanks: false,
    pictures: null,
    picturesVersion: null,
    game: null,
    guide: {
      ...setup.guide,
      // In option E the card offers what was left, and on another PC that's all of it.
      later: setup.option === "e" && setup.guide.at !== "on" ? NOTHING_SET : [],
    },
  });

/** The door is behind the person, who's called `name` from now on. */
function entered(world: World, name: string): World {
  const me = name === "" ? world.me : name;
  return {
    ...withSetup(world, { door: CLOSED, signIn: { is: "finished", name: me } }),
    ready: true,
    me,
    people: world.people.map((one) => (one.name === world.me ? { ...one, name: me } : one)),
  };
}

/** The account with the shown code is signed in: its bot stands in the column from now on. */
function signedIn(world: World): World {
  const { setup } = world;
  if (setup === null) {
    return world;
  }
  // Nobody stands above the Owner; an Admin's account waits for the Owner, as a Member's does for either.
  const waits = setup.role !== "Owner";
  const name = nextName(world, setup.notThese);
  const bot: Bot = {
    ...newBot(name, world.playsOn, world.clock, world.bots.length),
    ...world.fresh,
    state: "unset",
  };
  return happened(
    wanting(
      {
        ...withSetup(world, { codeSince: null, linked: name }),
        bots: [...world.bots, bot],
        accounts: [
          ...world.accounts,
          {
            name,
            edition: bot.edition,
            tile: bot.tile,
            state: waits ? "approval" : "linked",
            sharedBy: null,
            sharedWith: [],
          },
        ],
      },
      name,
      "server",
    ),
    {
      kind: "account",
      phrase: `linked the account ${name}${waits ? ", which waits for approval" : ""}`,
      bot: name,
    },
  );
}

/** The person with as many accounts as they may have: each of the new ones is approved and has its bot. */
function filledUp(world: World, { limit, notThese }: SetupWorld): World {
  let next = world;
  while (ownAccounts(next) < limit) {
    const name = nextName(next, notThese);
    const bot = { ...newBot(name, next.playsOn, next.clock, next.bots.length), ...next.fresh };
    next = {
      ...next,
      bots: [...next.bots, bot],
      accounts: [
        ...next.accounts,
        {
          name,
          edition: bot.edition,
          tile: bot.tile,
          state: "linked",
          sharedBy: null,
          sharedWith: [],
        },
      ],
    };
  }
  return next;
}

/** How long a bot takes to join, in real seconds. */
const JOINS = 1.5;

/** An admin approves the first account that waits: its bot begins, if its person has pressed Start. */
function approved(world: World): World {
  const name = pendingOf(world);
  if (name === null) {
    return world;
  }
  const next = happened(
    {
      ...world,
      accounts: world.accounts.map((one) =>
        one.name === name ? { ...one, state: "linked" } : one,
      ),
    },
    {
      kind: "account",
      phrase: `approved ${world.me}'s account ${name}`,
      bot: name,
      who: approver(world),
    },
  );
  return world.bots.some((bot) => bot.name === name && bot.state === "approval")
    ? happened(
        withBot(next, name, (bot) => ({
          ...bot,
          state: "starting",
          since: world.clock,
          settlesAt: world.clock + JOINS * world.speed,
        })),
        {
          kind: "bot",
          phrase: "started by itself, now that it's approved",
          bot: name,
          byItself: true,
        },
      )
    : next;
}

/** An admin refuses it: the bot stays where it is and says so, until its person takes it away. */
function refused(world: World): World {
  const name = pendingOf(world);
  if (name === null || world.setup === null) {
    return world;
  }
  const by = approver(world);
  return happened(
    withBot(
      withSetup(
        {
          ...wanting(world, name, null),
          accounts: world.accounts.map((one) =>
            one.name === name ? { ...one, state: "refused" } : one,
          ),
        },
        { refusedBy: { ...world.setup.refusedBy, [name]: by } },
      ),
      name,
      (bot) => ({ ...bot, state: "refused", since: world.clock }),
    ),
    { kind: "account", phrase: `refused ${world.me}'s account ${name}`, bot: name, who: by },
  );
}

/** The account `name` and its bot are gone. */
function removed(world: World, name: string, wrong: boolean): World {
  const { setup } = world;
  if (setup === null || !world.accounts.some((one) => one.name === name)) {
    return world;
  }
  const { [name]: _by, ...refusedBy } = setup.refusedBy;
  return happened(
    withSetup(
      {
        ...wanting(world, name, null),
        bots: world.bots.filter((bot) => bot.name !== name),
        accounts: world.accounts.filter((one) => one.name !== name),
      },
      {
        refusedBy,
        linked: setup.linked === name ? null : setup.linked,
        game: setup.game?.bot === name ? null : setup.game,
        notThese: wrong ? [...setup.notThese, name] : setup.notThese,
      },
    ),
    { kind: "account", phrase: `removed the account ${name}`, bot: null },
  );
}

/** The bot `name` with nobody playing as it: its job goes on. */
const letGo = (world: World, name: string): World =>
  withBot(world, name, ({ playedBy: _by, ...bot }) => ({
    ...bot,
    state: "online",
    since: world.clock,
  }));

/** The person gives the bot back. */
function handedBack(world: World): World {
  const game = world.setup?.game;
  if (game?.state !== "playing" || game.bot === null) {
    return world;
  }
  return happened(letGo(withSetup(world, { game: null }), game.bot), {
    kind: "bot",
    phrase: `handed ${game.bot} back`,
    bot: game.bot,
  });
}

/** Somebody else begins to play as the bot `name`; with null they hand it back. */
function held(world: World, name: string, by: string | null): World {
  const who = by ?? world.bots.find((bot) => bot.name === name)?.playedBy;
  if (who === undefined) {
    return world;
  }
  return happened(
    by === null
      ? letGo(world, name)
      : withBot(world, name, (bot) => ({
          ...bot,
          state: "taken",
          since: world.clock,
          playedBy: by,
        })),
    {
      kind: "bot",
      phrase: by === null ? `handed ${name} back` : `began to play as ${name}`,
      bot: name,
      who,
    },
  );
}

/** The person starts these themselves, and picks the saved entry in the game. */
const BY_HAND: readonly LauncherId[] = ["official", "modrinth", "curseforge", "other"];
/** Whether the app itself starts the game with `launcher`. */
export const isDirect = (launcher: LauncherId): boolean => !BY_HAND.includes(launcher);

/** In the clock's seconds: until the launcher is up, until the game has arrived, and until nobody waits. */
const STARTS = 30;
const ARRIVES = { direct: 75, byHand: 90 };
const GIVES_UP = 180;
/** How long signing in at Microsoft takes by itself, in real seconds. */
const SIGNS_IN = 7;

/** What D6's own waits come to as the clock goes on. */
export function setupTick(world: World): World {
  const { setup } = world;
  if (setup === null) {
    return world;
  }
  const next =
    setup.codeSince !== null && world.clock - setup.codeSince >= SIGNS_IN * world.speed
      ? signedIn(world)
      : world;
  const { game } = setup;
  if (!isAwaited(game)) {
    return next;
  }
  const bot = next.bots.find((one) => one.name === game.bot);
  if (bot !== undefined && (!isOn(bot) || bot.state === "taken")) {
    // Somebody stopped it meanwhile, or plays as it: there's nobody to play as.
    return withSetup(next, { game: null });
  }
  const gone = next.clock - game.since;
  const over =
    setup.end === "nothing" ? GIVES_UP : isDirect(game.launcher) ? ARRIVES.direct : ARRIVES.byHand;
  if (gone >= over) {
    return endedAs(next, game, setup.end);
  }
  return game.state === "starting" && gone >= STARTS
    ? withSetup(next, { game: { ...game, state: "waiting" } })
    : next;
}

/** Whether a game is started and hasn't come to anything yet. */
export const isAwaited = (
  game: GameRun | null,
): game is GameRun & { state: "starting" | "waiting" } =>
  game !== null && (game.state === "starting" || game.state === "waiting");

/** Why no game arrived; null while one is on its way, and once one has. */
export const failureOf = ({ state }: GameRun): Exclude<End, "works"> | null =>
  state === "version" || state === "versions" || state === "nothing" || state === "port"
    ? state
    : null;

/** The waiting for `game` ends as `end`. The time after that it works again, so "Try again" leads on. */
const endedAs = (world: World, game: GameRun, end: End): World =>
  end === "works"
    ? arrived(world, game)
    : withSetup(world, { game: { ...game, state: end }, end: "works" });

/** The game reached the app: that way is known to work now, and the person has the bot it was for. */
function arrived(world: World, game: GameRun): World {
  const known = world.setup?.minecraft ?? null;
  const next = withSetup(world, {
    end: "works",
    game: { ...game, state: game.bot === null ? "works" : "playing" },
    minecraft: {
      launcher: game.launcher,
      instance: known?.launcher === game.launcher ? known.instance : null,
      version: world.setup?.version ?? BOTS_VERSION,
      workedAt: world.clock,
    },
  });
  return game.bot === null
    ? next
    : happened(
        withBot(next, game.bot, (bot) => ({ ...bot, state: "taken", since: world.clock })),
        { kind: "bot", phrase: `began to play as ${game.bot}`, bot: game.bot },
      );
}
