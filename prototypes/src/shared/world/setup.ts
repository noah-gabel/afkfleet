// D6: the first run and the person's own Minecraft, as the fake world knows them: how far the door is, what
// a new bot still wants, what this PC is set to, and the game that's being waited for. Everything about the
// PC is made up: nothing here looks at a real one. Its times go by the world's clock, so "Fast" shortens
// every wait.
import { isOn } from "../bot/state";
import { happened, withBot } from "./change";
import { newBot, nextName } from "./seed";
import type { Bot, ServerId, World } from "./types";

export type Role = "Owner" | "Admin" | "Member";

/** What this PC has, as the prototype's bar says it. */
export type PcId =
  | "prism"
  | "official"
  | "modrinth"
  | "lunar"
  | "norisk"
  | "atlauncher"
  | "nothing";
/** A launcher the app knows, or `other`: any, by hand. */
export type LauncherId = Exclude<PcId, "nothing"> | "other";

/** What a new bot wants next. A bot that isn't new wants nothing. */
export type BotStep = "approval" | "server" | "job" | "start";

/** What comes of waiting for the person's Minecraft. */
export type End = "works" | "version" | "nothing" | "port";

/** Which instance or profile a launcher starts. */
export interface Instance {
  by: "shortcut" | "name";
  name: string;
}

/** How the person's own Minecraft is started on this PC. */
export interface MyMinecraft {
  launcher: LauncherId;
  instance: Instance | null;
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

export type DoorStep = "connect" | "sign-in" | "2fa" | "codes";

/** The pages before the app, and what's filled in on them. */
export interface Door {
  step: DoorStep;
  /** The pasted invitation. */
  text: string;
  name: string;
  password: string;
  /** The phone's six digits. */
  code: string;
}

/** The two steps that can wait. */
export type Optional = "minecraft" | "pictures";

export interface SetupWorld {
  role: Role;
  door: Door;
  /** Since when Microsoft's code is on the screen; null while none is. */
  codeSince: number | null;
  /** The account that was signed in with the last code. */
  linked: string | null;
  /** What each new bot wants next, by its name. */
  wants: Readonly<Record<string, BotStep>>;
  /** What's kept on this PC and not with the account. */
  minecraft: MyMinecraft | null;
  /** `declined`: "No, keep the drawn ones". */
  pictures: PictureSource | "declined" | null;
  game: GameRun | null;
  /** What the next game that's waited for comes to: the bar's choice, for that one time. */
  end: End;
  /** Option A: what was put off, and whether the guide was left or has ended. */
  guide: { later: readonly Optional[]; at: "on" | "left" | "over" };
  /** Option B: whether the person put the list away or asked for it. */
  list: "itself" | "away" | "asked";
  /** How often the app was opened: another number is another start of it. */
  opened: number;
}

/** The address the person's own game joins, the same every time. */
export const LOCAL_ADDRESS = "127.0.0.1:25599";
export const LOCAL_PORT = "25599";
export const ENTRY_NAME = "AfkFleet";

export const FLEET = "https://fleet.example.com";
const SILENT_FLEET = "https://old-fleet.example.com";
/** Where the installer is: the release page's place in the text. */
const RELEASES = "https://example.com/afkfleet/latest";

const CODES = { good: "afk_iv_DEMO-7Q2M", refused: "afk_iv_DEMO-OLD1" };

/** What the admin sends, word for word as the document has it. */
export const invitationText = (code: string, until: string, address = FLEET): string =>
  `You're invited to my afkfleet. 1. Install it: ${RELEASES}. Windows warns once: "More info", then "Run anyway". 2. Start it and paste this whole message. Server: ${address} · Code: ${code} (works once, until ${until})`;

/** What the bar can paste at the door. */
export type Pasted = "good" | "address" | "refused" | "silent";

export function pastedText(what: Pasted): string {
  switch (what) {
    case "address":
      return FLEET;
    case "silent":
      return invitationText(CODES.good, "31 Dec", SILENT_FLEET);
    case "refused":
      return invitationText(CODES.refused, "12 Dec");
    case "good":
      return invitationText(CODES.good, "31 Dec");
  }
}

/** What the app picks out of a pasted text. */
export interface Found {
  address: string | null;
  code: string | null;
}

export function foundIn(text: string): Found {
  // The server's address is what stands after "Server:"; in a shorter text, the one that's there.
  const all = [...text.matchAll(/https:\/\/[a-z0-9.-]+(?::\d+)?/gi)].map(([address]) =>
    address.replace(/\.$/, ""),
  );
  const named = /server:\s*(https:\/\/[a-z0-9.-]+(?::\d+)?)/i.exec(text)?.[1];
  return {
    address: named ?? (all.length === 1 ? (all[0] ?? null) : null),
    code: /afk_iv_[\w-]+/.exec(text)?.[0] ?? null,
  };
}

/** Whether nobody answers at `address`. */
export const isSilent = (address: string): boolean => address === SILENT_FLEET;

/** Whether the server refuses `code`. It doesn't say why: used, taken back, expired or not complete. */
export const isRefused = (code: string): boolean => code === CODES.refused;

/** What makes an invite's code: the prototype's own, so it can be pasted at the door. */
export const codeOf = (invite: string): string => `afk_iv_DEMO-${invite.replace("invite-", "N")}`;

const CLOSED: Door = { step: "connect", text: "", name: "", password: "", code: "" };

export const freshSetup = (role: Role, isReady: boolean): SetupWorld => ({
  role,
  door: CLOSED,
  codeSince: null,
  linked: null,
  wants: {},
  minecraft: null,
  pictures: null,
  game: null,
  end: "works",
  guide: { later: [], at: isReady ? "over" : "on" },
  list: "itself",
  opened: 0,
});

export type SetupAction =
  | { do: "door"; change: Partial<Door> }
  /** The door is behind the person: the app opens. */
  | { do: "enter" }
  /** Microsoft's code is on the screen, or gone from it. */
  | { do: "code"; shown: boolean }
  /** Where a new bot plays; `address` where that's no server the app knows. */
  | { do: "plays-on"; bot: string; server: ServerId; address: string | null }
  /** A new bot goes one step back, to say again where it plays. */
  | { do: "step-back"; bot: string }
  /** A new bot has its job, and can be started. */
  | { do: "has-job"; bot: string }
  /** It was started: from now on it's a bot like any other. */
  | { do: "started"; bot: string }
  | { do: "minecraft"; is: MyMinecraft | null }
  /** The game is started, for a bot or for the test alone. */
  | { do: "play"; bot: string | null; launcher: LauncherId }
  /** Nobody waits for it any more, or what came of it has been read. */
  | { do: "play-over" }
  | { do: "hand-back" }
  | { do: "pictures"; from: SetupWorld["pictures"] }
  | { do: "later"; what: Optional }
  | { do: "guide"; at: SetupWorld["guide"]["at"] }
  | { do: "list"; is: SetupWorld["list"] }
  | { do: "invite"; role: "Admin" | "Member"; days: number }
  /** Another PC: what belongs to one is gone, the account and its bots are as they were. */
  | { do: "other-pc" }
  /** The prototype's bar. */
  | { do: "end"; is: End }
  | { do: "signed-in" }
  | { do: "approved" }
  | { do: "reopen" };

const DAY = 24 * 3_600;

/** `world` with `change` made to what D6 knows; as it was in the other topics. */
export const withSetup = (world: World, change: Partial<SetupWorld>): World =>
  world.setup === null ? world : { ...world, setup: { ...world.setup, ...change } };

/** `wants` with the bot `name` wanting `step`, or nothing more. */
function wanting(world: World, name: string, step: BotStep | null): World {
  const { [name]: _was, ...others } = world.setup?.wants ?? {};
  return withSetup(world, { wants: step === null ? others : { ...others, [name]: step } });
}

/** The first bot of the person's own that wants `step`. */
export const botThatWants = (world: World, step: BotStep): string | null =>
  Object.entries(world.setup?.wants ?? {}).find(([, wants]) => wants === step)?.[0] ?? null;

export function setUp(world: World, action: SetupAction): World {
  const { setup } = world;
  if (setup === null) {
    return world;
  }
  switch (action.do) {
    case "door":
      return withSetup(world, { door: { ...setup.door, ...action.change } });
    case "enter":
      return entered(world, setup.door.name.toLowerCase());
    case "code":
      return withSetup(world, {
        codeSince: action.shown ? world.clock : null,
        ...(action.shown ? { linked: null } : {}),
      });
    case "signed-in":
      return setup.codeSince === null ? world : signedIn(world);
    case "approved":
      return approved(world);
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
    case "play-over":
      return withSetup(world, { game: null });
    case "hand-back":
      return handedBack(world);
    case "pictures":
      return withSetup(world, { pictures: action.from });
    case "later":
      return withSetup(world, {
        guide: { ...setup.guide, later: [...new Set([...setup.guide.later, action.what])] },
      });
    case "guide":
      return withSetup(world, { guide: { ...setup.guide, at: action.at } });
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
              expiresAt: world.clock + action.days * DAY,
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
      return withSetup(handedBack(world), {
        minecraft: null,
        pictures: null,
        game: null,
        guide: { ...setup.guide, later: [] },
      });
    case "end":
      return isAwaited(setup.game)
        ? endedAs(world, setup.game, action.is)
        : withSetup(world, { end: action.is });
    case "reopen":
      return withSetup(world, {
        opened: setup.opened + 1,
        codeSince: null,
        game: setup.game?.state === "playing" ? setup.game : null,
      });
  }
}

/** The door is behind the person, who's called `name` from now on. */
function entered(world: World, name: string): World {
  const me = name === "" ? world.me : name;
  return {
    ...withSetup(world, { door: CLOSED }),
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
  const waits = setup.role === "Member";
  const name = nextName(world);
  const bot: Bot = {
    ...newBot(name, world.playsOn, world.clock, world.bots.length),
    ...world.fresh,
    state: waits ? "approval" : "unset",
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
      waits ? "approval" : "server",
    ),
    {
      kind: "account",
      phrase: `linked the account ${name}${waits ? ", which waits for approval" : ""}`,
      bot: name,
    },
  );
}

/** An admin approves the first bot that waits for one. */
function approved(world: World): World {
  const name = botThatWants(world, "approval");
  return name === null
    ? world
    : happened(
        wanting(
          {
            ...withBot(world, name, (bot) => ({ ...bot, state: "unset", since: world.clock })),
            accounts: world.accounts.map((one) =>
              one.name === name ? { ...one, state: "linked" } : one,
            ),
          },
          name,
          "server",
        ),
        {
          kind: "account",
          phrase: `approved ${world.me}'s account ${name}`,
          bot: name,
          who: world.me === "alex" ? "sam" : "alex",
        },
      );
}

/** The person gives the bot back: its job goes on. */
function handedBack(world: World): World {
  const game = world.setup?.game;
  if (game?.state !== "playing" || game.bot === null) {
    return world;
  }
  return happened(
    withBot(withSetup(world, { game: null }), game.bot, (bot) => ({
      ...bot,
      state: "online",
      since: world.clock,
    })),
    { kind: "bot", phrase: `handed ${game.bot} back`, bot: game.bot },
  );
}

/** Whether the app itself starts the game with `launcher`; with the others the person does. */
export const isDirect = (launcher: LauncherId): boolean =>
  launcher !== "official" && launcher !== "other";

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
  if (bot !== undefined && !isOn(bot)) {
    // Somebody stopped it meanwhile: there's nobody to play as.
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
  state === "version" || state === "nothing" || state === "port" ? state : null;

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
